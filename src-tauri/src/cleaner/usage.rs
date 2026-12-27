// A single local lsof pass covers open descriptors, working directories and mapped
// executables. Only matches from this scan are returned to the webview.
use super::{Identity, Snapshot};
use serde::Serialize;
use std::{
    collections::HashMap,
    io::{self, Read},
    path::Path,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

#[derive(Serialize, Debug)]
pub struct Owner {
    pub pid: u32,
    pub name: String,
    pub example: String,
}

pub type Usage = HashMap<usize, Vec<Owner>>;

fn collect(stop: &AtomicBool) -> io::Result<Vec<u8>> {
    // Never pass filenames to a shell or spawn one command per match.
    let mut child = Command::new("/usr/sbin/lsof")
        .args(["-nP", "-l", "+c", "0", "-F0pcfnDi"])
        .current_dir("/")
        .env("LC_ALL", "en_US.UTF-8")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let stdout = child.stdout.take().unwrap();
    const LIMIT: u64 = 96 * 1024 * 1024;
    let reader = thread::spawn(move || {
        let mut data = vec![];
        stdout.take(LIMIT).read_to_end(&mut data)?;
        Ok::<_, io::Error>(data)
    });
    let start = Instant::now();
    loop {
        if stop.load(Ordering::Relaxed) || start.elapsed() > Duration::from_secs(15) {
            // Only terminate the lsof child created above.
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::other("Process check interrupted or timed out."));
        }
        if let Some(status) = child.try_wait()? {
            let data = reader
                .join()
                .map_err(|_| io::Error::other("Process reader stopped."))??;
            if !status.success()
                || data.len() as u64 >= LIMIT
                || !data.starts_with(b"p")
                || !data.ends_with(b"\0\n")
            {
                return Err(io::Error::other("Incomplete process information."));
            }
            return Ok(data);
        }
        thread::sleep(Duration::from_millis(25));
    }
}

pub(super) fn check(scan: &Snapshot, stop: &AtomicBool) -> Result<Usage, String> {
    if scan.entries.is_empty() {
        return Ok(Usage::new());
    }
    let data = collect(stop).map_err(|e| format!("Could not check open files. {e}"))?;
    Ok(matches(scan, &data))
}

fn matches(scan: &Snapshot, data: &[u8]) -> Usage {
    let mut paths = HashMap::new();
    let mut keys: HashMap<Identity, Vec<usize>> = HashMap::new();
    for (id, item) in scan.entries.iter().enumerate() {
        paths.insert(item.path.as_path(), id);
        keys.entry(item.key).or_default().push(id);
    }
    let mut result = Usage::new();
    let mut pid = 0;
    let mut command = "";
    let mut app = None;
    // -F0 terminates fields with NUL and each process/file record with a newline.
    let text = String::from_utf8_lossy(data);
    for row in text.split("\0\n") {
        let mut fields = row.split('\0');
        let Some(first) = fields.next() else {
            continue;
        };
        if let Some(number) = first.strip_prefix('p') {
            pid = number.parse().unwrap_or_default();
            command = fields
                .find_map(|s| s.strip_prefix('c'))
                .unwrap_or("Process");
            app = None;
            continue;
        }
        if pid == 0 || !first.starts_with('f') {
            continue;
        }
        let (mut device, mut inode, mut file) = (None, None, "");
        for field in fields {
            if let Some(value) = field.strip_prefix("D0x") {
                device = u64::from_str_radix(value, 16).ok();
            } else if let Some(value) = field.strip_prefix('i') {
                inode = value.parse::<u64>().ok();
            } else if let Some(value) = field.strip_prefix('n') {
                file = value;
            }
        }
        if !file.starts_with('/') {
            continue;
        }
        if first == "ftxt" && app.is_none() {
            if let Some((prefix, _)) = file.split_once(".app/Contents/MacOS/") {
                app = prefix.rsplit('/').next();
            }
        }
        let mut record = |id: usize, example: &str| {
            let owners = result.entry(id).or_default();
            if owners.last().is_some_and(|o| o.pid == pid) {
                return;
            }
            let name = match app {
                Some(label) if label != command => format!("{label} ({command})"),
                _ => command.to_owned(),
            };
            owners.push(Owner {
                pid,
                name,
                example: example.to_owned(),
            });
        };
        // Device and inode also catch hard links and alternate spellings of a file.
        if let (Some(dev), Some(ino)) = (device, inode) {
            if let Some(ids) = keys.get(&Identity(dev, ino)) {
                for &id in ids {
                    record(id, "");
                }
            }
        }
        let path = Path::new(
            file.strip_prefix("/System/Volumes/Data")
                .filter(|suffix| suffix.starts_with('/'))
                .unwrap_or(file),
        );
        let Ok(relative) = path.strip_prefix(&scan.root) else {
            continue;
        };
        // Component boundaries matter: e.g. "dist-old" must not mark "dist".
        for parent in relative.ancestors() {
            if let Some(&id) = paths.get(parent) {
                if parent == relative || scan.entries[id].dir {
                    let example = relative.strip_prefix(parent).unwrap().to_string_lossy();
                    record(id, &example);
                }
                break;
            }
        }
    }
    result
}

pub(super) fn reason(owners: &[Owner]) -> String {
    let names = owners
        .iter()
        .map(|o| format!("{} (PID {})", o.name, o.pid))
        .collect::<Vec<_>>();
    format!(
        "In use by {}. Close the app or finish its work, then rescan.",
        names.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaner::{walk, Options, Scope};
    use std::fs;
    fn fixture(root: &Path) -> Snapshot {
        walk(
            root.into(),
            Scope::default(),
            Options::folder(vec!["dist".into(), "*.log".into()], None).unwrap(),
            &AtomicBool::new(false),
            |_| Ok(()),
        )
        .unwrap()
    }

    #[test]
    fn nested_paths_aliases_and_multiple_owners() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir(tmp.path().join("dist")).unwrap();
        let scan = fixture(tmp.path());
        let root = scan.root.display();
        let data = format!("p11\0cnode\0\nf1\0n{root}/dist-old/keep\0\np22\0cEditor Helper\0\nftxt\0n/Applications/My Editor.app/Contents/MacOS/helper\0\nf2\0n{root}/dist/a/b.txt\0\nf3\0n{root}/dist/other\0\np33\0czsh\0\nfcwd\0n/System/Volumes/Data{root}/dist\0\n");
        let usage = matches(&scan, data.as_bytes());
        assert_eq!(usage[&0].len(), 2);
        assert_eq!(usage[&0][0].name, "My Editor (Editor Helper)");
        assert_eq!(usage[&0][0].example, "a/b.txt");
        assert_eq!(usage[&0][1].pid, 33);
    }

    #[test]
    fn live_open_close_and_late_use_before_trash() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("dự án/dist/nested");
        fs::create_dir_all(&dir).unwrap();
        let nested = dir.join("in use.bin");
        let log = tmp.path().join("work.log");
        fs::write(&nested, b"one").unwrap();
        fs::write(&log, b"two").unwrap();
        let idle = tmp.path().join("idle.log");
        fs::write(&idle, b"available").unwrap();
        let scan = fixture(tmp.path());
        let stop = AtomicBool::new(false);
        assert!(check(&scan, &stop).unwrap().is_empty());
        let open = [
            fs::File::open(&nested).unwrap(),
            fs::File::open(&log).unwrap(),
        ];
        let active = check(&scan, &stop).unwrap();
        assert_eq!(active.len(), 2);
        assert!(active
            .values()
            .all(|list| list.iter().any(|o| o.pid == std::process::id())));
        let results = scan.move_selection(vec![0, 1, 2], |path| {
            assert_eq!(path, idle.canonicalize().unwrap());
            fs::rename(path, tmp.path().join("moved"))
        });
        assert_eq!(results.iter().filter(|r| r.success).count(), 1);
        assert_eq!(
            results
                .iter()
                .filter(|r| r.note.as_ref().is_some_and(|note| note.contains("PID")))
                .count(),
            2
        );
        assert!(log.exists() && nested.exists() && !idle.exists());
        drop(open);
        assert!(check(&scan, &stop).unwrap().is_empty());
    }
}
