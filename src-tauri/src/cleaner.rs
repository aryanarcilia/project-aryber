use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{ipc::Channel, State};

#[derive(Serialize, Clone)]
pub struct FoundItem {
    id: usize,
    path: String,
    relative_path: String,
    item_type: &'static str,
    size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteResultItem {
    pub path: String,
    pub success: bool,
    pub note: Option<String>,
}

// ── Default patterns (mirrors cleanup.sh) ────────────────────────────────

pub fn default_patterns() -> Vec<String> {
    vec![
        "node_modules".into(),
        ".DS_Store".into(),
        "build".into(),
        "dist".into(),
        ".cache".into(),
        ".gradle".into(),
        ".dart_tool".into(),
        "__pycache__".into(),
        ".pytest_cache".into(),
        ".next".into(),
        ".nuxt".into(),
        ".parcel-cache".into(),
        "vendor".into(),
        "Pods".into(),
        ".idea".into(),
        ".flutter-plugins".into(),
        ".flutter-plugins-dependencies".into(),
        "*.log".into(),
        "*.tmp".into(),
    ]
}

// ── Pattern matching ──────────────────────────────────────────────────────

fn matches_pattern(name: &str, pattern: &str) -> bool {
    if let Some(suffix) = pattern.strip_prefix('*') {
        name.ends_with(suffix)
    } else {
        name == pattern
    }
}

// Directories we never recurse into (to avoid duplicates deep inside them).
const PRUNE_DIRS: &[&str] = &["node_modules", ".git"];

#[derive(Deserialize, Debug, Default)]
pub struct Scope {
    only: bool,
    includes: Vec<PathBuf>,
    excludes: Vec<PathBuf>,
}

fn root_dir(path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute() || path.is_symlink() || !path.is_dir() {
        return Err("Choose a directory, not a symbolic link.".into());
    }
    path.canonicalize().map_err(|e| e.to_string())
}

fn check_branch(root: &Path, branch: &Path) -> Result<(), String> {
    if branch.as_os_str().is_empty() {
        return Err("Empty folder rule".into());
    }
    let mut dir = root.to_owned();
    for part in branch.components() {
        let Component::Normal(name) = part else {
            return Err("Invalid folder rule".into());
        };
        // Require the exact on-disk spelling, including on case-insensitive APFS.
        if !fs::read_dir(&dir)
            .map_err(|e| e.to_string())?
            .flatten()
            .any(|e| e.file_name() == name)
        {
            return Err(format!("Folder changed: {}", branch.display()));
        }
        dir.push(name);
        if dir.is_symlink() || !dir.is_dir() || (dir != root.join(branch) && prune(&dir)) {
            return Err(format!("Unavailable folder: {}", branch.display()));
        }
    }
    Ok(())
}

fn prune(path: &Path) -> bool {
    path.file_name()
        .and_then(|v| v.to_str())
        .is_some_and(|s| PRUNE_DIRS.contains(&s))
}

impl Scope {
    fn starts(&self, root: &Path) -> Result<Vec<PathBuf>, String> {
        for p in self.includes.iter().chain(&self.excludes) {
            check_branch(root, p)?;
        }
        if !self.only {
            return Ok(vec![PathBuf::new()]);
        }
        let mut entries = self.includes.clone();
        entries.sort();
        let mut starts: Vec<PathBuf> = vec![];
        for p in entries {
            if prune(&p) {
                return Err("Cannot scan inside .git or node_modules".into());
            }
            if !self.excluded(&p) && !starts.iter().any(|s| p.starts_with(s)) {
                starts.push(p);
            }
        }
        if starts.is_empty() {
            return Err("Select at least one available folder".into());
        }
        Ok(starts)
    }

    fn excluded(&self, path: &Path) -> bool {
        self.excludes.iter().any(|e| path.starts_with(e))
    }

    fn can_delete(&self, path: &Path) -> bool {
        !path.as_os_str().is_empty()
            && (!self.only
                || self
                    .includes
                    .iter()
                    .any(|p| path.starts_with(p) && p != path))
            && !self
                .excludes
                .iter()
                .any(|p| path.starts_with(p) || p.starts_with(path))
    }
}

#[derive(Default)]
pub struct Cleaner {
    scan: Mutex<Option<Job>>,
    search: Mutex<Option<Job>>,
}

struct Job {
    id: String,
    cancel: Arc<AtomicBool>,
    completed: Option<Snapshot>,
}

fn start(slot: &Mutex<Option<Job>>, id: String) -> Arc<AtomicBool> {
    let cancel = Arc::new(AtomicBool::new(false));
    let job = Job {
        id,
        cancel: cancel.clone(),
        completed: None,
    };
    if let Some(old) = slot.lock().unwrap().replace(job) {
        old.cancel.store(true, Ordering::Relaxed);
    }
    cancel
}

#[tauri::command]
pub fn cancel_job(state: State<Cleaner>, id: String) {
    for slot in [&state.scan, &state.search] {
        let mut active = slot.lock().unwrap();
        if active.as_ref().is_some_and(|j| j.id == id) {
            active.take().unwrap().cancel.store(true, Ordering::Relaxed);
        }
    }
}

#[derive(Serialize, Clone)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Folders {
    Batch { paths: Vec<String> },
    Done { skipped: usize, truncated: bool },
}

#[tauri::command]
pub async fn browse_folders(
    state: State<'_, Cleaner>,
    id: String,
    root: PathBuf,
    parent: PathBuf,
    query: String,
    channel: Channel<Folders>,
) -> Result<(), String> {
    let stop = start(&state.search, id);
    tauri::async_runtime::spawn_blocking(move || {
        let root = root_dir(&root)?;
        if !parent.as_os_str().is_empty() {
            check_branch(&root, &parent)?;
            if prune(&parent) {
                return Err("Cannot browse this folder".to_string());
            }
        }
        let mut dirs = vec![parent];
        let mut paths = Vec::new();
        let query = query.trim().to_lowercase();
        let mut skipped = 0;
        let mut count = 0;
        let mut last = Instant::now();
        'walk: while let Some(dir) = dirs.pop() {
            if stop.load(Ordering::Relaxed) {
                return Ok(());
            }
            let Ok(list) = fs::read_dir(root.join(&dir)) else {
                skipped += 1;
                continue;
            };
            for entry in list {
                if stop.load(Ordering::Relaxed) {
                    return Ok(());
                }
                let Ok(entry) = entry else {
                    skipped += 1;
                    continue;
                };
                if !entry.file_type().is_ok_and(|f| f.is_dir()) {
                    continue;
                }
                let path = dir.join(entry.file_name());
                let Some(name) = path.to_str() else {
                    skipped += 1;
                    continue;
                };
                if query.is_empty() || name.to_lowercase().contains(&query) {
                    paths.push(name.to_owned());
                    count += 1;
                    if !query.is_empty() && count == 500 {
                        break 'walk;
                    }
                }
                if !query.is_empty() && !prune(&path) {
                    dirs.push(path);
                }
                if paths.len() >= 100
                    || (!paths.is_empty() && last.elapsed() >= Duration::from_millis(60))
                {
                    channel
                        .send(Folders::Batch {
                            paths: std::mem::take(&mut paths),
                        })
                        .map_err(|e| e.to_string())?;
                    last = Instant::now();
                }
            }
        }
        if !paths.is_empty() {
            channel
                .send(Folders::Batch { paths })
                .map_err(|e| e.to_string())?;
        }
        channel
            .send(Folders::Done {
                skipped,
                truncated: !query.is_empty() && count >= 500,
            })
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Identity(u64, u64);

fn identity(meta: &fs::Metadata) -> Identity {
    Identity(meta.dev(), meta.ino())
}

struct Candidate {
    path: PathBuf,
    key: Identity,
    dir: bool,
    changed: (i64, i64),
}

struct Snapshot {
    root: PathBuf,
    key: Identity,
    scope: Scope,
    entries: Vec<Candidate>,
}

#[derive(Serialize, Clone)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Progress {
    Found { items: Vec<FoundItem> },
    Measured { sizes: Vec<(usize, Option<u64>)> },
    Walked { skipped: usize },
    Done,
}

fn disk_usage(path: &Path, stop: &AtomicBool) -> io::Result<u64> {
    let mut seen = HashSet::new();
    let mut stack = vec![path.to_owned()];
    let mut bytes = 0;
    while let Some(dir) = stack.pop() {
        let m = dir.symlink_metadata()?;
        if !m.is_dir() {
            return Err(io::Error::other("Directory changed"));
        }
        bytes += m.blocks() * 512;
        for entry in fs::read_dir(dir)? {
            if stop.load(Ordering::Relaxed) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let entry = entry?;
            let m = entry.metadata()?;
            if m.is_dir() {
                stack.push(entry.path());
            } else if m.nlink() == 1 || seen.insert((m.dev(), m.ino())) {
                bytes += m.blocks() * 512;
            }
        }
    }
    Ok(bytes)
}

fn walk(
    root: PathBuf,
    scope: Scope,
    patterns: Vec<String>,
    stop: &AtomicBool,
    mut send: impl FnMut(Progress) -> Result<(), String>,
) -> Result<Snapshot, String> {
    if patterns.is_empty()
        || patterns
            .iter()
            .any(|p| p.trim().is_empty() || p == "*" || p.contains('/'))
    {
        return Err("Choose valid patterns".into());
    }
    let root = root_dir(&root)?;
    let mut dirs = scope.starts(&root)?;
    let mut scan = Snapshot {
        key: identity(&fs::metadata(&root).map_err(|e| e.to_string())?),
        root,
        scope,
        entries: vec![],
    };
    let mut skipped = 0;
    let mut items = vec![];
    let mut last = Instant::now();
    while let Some(dir) = dirs.pop() {
        if stop.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let full = scan.root.join(&dir);
        if full.is_symlink() {
            skipped += 1;
            continue;
        }
        let Ok(entries) = fs::read_dir(full) else {
            skipped += 1;
            continue;
        };
        for entry in entries {
            if stop.load(Ordering::Relaxed) {
                return Err("Cancelled".into());
            }
            if !items.is_empty()
                && (items.len() >= 100 || last.elapsed() >= Duration::from_millis(50))
            {
                send(Progress::Found {
                    items: std::mem::take(&mut items),
                })?;
                last = Instant::now();
            }
            let Ok(e) = entry else {
                skipped += 1;
                continue;
            };
            let Ok(name) = e.file_name().into_string() else {
                skipped += 1;
                continue;
            };
            let rel = dir.join(&name);
            if scan.scope.excluded(&rel) {
                continue;
            }
            let Ok(kind) = e.file_type() else {
                skipped += 1;
                continue;
            };
            if !kind.is_file() && !kind.is_dir() {
                continue;
            }
            if patterns.iter().any(|p| matches_pattern(&name, p)) && scan.scope.can_delete(&rel) {
                let Ok(m) = e.metadata() else {
                    skipped += 1;
                    continue;
                };
                if m.file_type() != kind {
                    skipped += 1;
                    continue;
                }
                items.push(FoundItem {
                    id: scan.entries.len(),
                    path: e.path().display().to_string(),
                    relative_path: rel.display().to_string(),
                    item_type: if kind.is_dir() { "dir" } else { "file" },
                    size: kind.is_file().then_some(m.blocks() * 512),
                });
                scan.entries.push(Candidate {
                    path: rel,
                    key: identity(&m),
                    dir: kind.is_dir(),
                    changed: (m.ctime(), m.ctime_nsec()),
                });
            } else if kind.is_dir() && !prune(&rel) {
                dirs.push(rel);
            }
        }
    }
    if !items.is_empty() {
        send(Progress::Found { items })?;
    }
    send(Progress::Walked { skipped })?;
    let mut sizes = vec![];
    for (id, item) in scan.entries.iter().enumerate().filter(|(_, e)| e.dir) {
        if stop.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        sizes.push((id, disk_usage(&scan.root.join(&item.path), stop).ok()));
        if sizes.len() >= 64 || last.elapsed() >= Duration::from_millis(80) {
            send(Progress::Measured {
                sizes: std::mem::take(&mut sizes),
            })?;
            last = Instant::now();
        }
    }
    if !sizes.is_empty() {
        send(Progress::Measured { sizes })?;
    }
    Ok(scan)
}

#[tauri::command]
pub async fn scan_directory(
    state: State<'_, Cleaner>,
    id: String,
    root: PathBuf,
    scope: Scope,
    patterns: Vec<String>,
    channel: Channel<Progress>,
) -> Result<(), String> {
    let stop = start(&state.scan, id.clone());
    let stream = channel.clone();
    let scan = tauri::async_runtime::spawn_blocking(move || {
        walk(root, scope, patterns, &stop, |p| {
            stream.send(p).map_err(|e| e.to_string())
        })
    })
    .await
    .map_err(|e| e.to_string())??;
    let mut current = state.scan.lock().unwrap();
    if let Some(job) = current.as_mut().filter(|j| j.id == id) {
        job.completed = Some(scan);
        channel.send(Progress::Done).map_err(|e| e.to_string())?;
    }
    Ok(())
}

// Anchor deletion at open directory descriptors. Never resolve a replacement symlink.
use rustix::fs::{openat, statat, unlinkat, AtFlags, Dir, FileType, Mode, OFlags};
use std::os::fd::OwnedFd;

fn open_dir(parent: &OwnedFd, name: &std::ffi::OsStr) -> io::Result<OwnedFd> {
    Ok(openat(
        parent,
        name,
        OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::RDONLY,
        Mode::empty(),
    )?)
}

fn remove_tree(
    parent: &OwnedFd,
    name: &std::ffi::OsStr,
    expected: Identity,
    dir: bool,
) -> io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let verify = || -> io::Result<()> {
        let stat = statat(parent, name, AtFlags::SYMLINK_NOFOLLOW)?;
        if Identity(stat.st_dev as u64, stat.st_ino as u64) != expected
            || (FileType::from_raw_mode(stat.st_mode) == FileType::Directory) != dir
        {
            return Err(io::Error::other("Item changed. Scan again."));
        }
        Ok(())
    };
    verify()?;
    if dir {
        let fd = open_dir(parent, name)?;
        let current = rustix::fs::fstat(&fd)?;
        if Identity(current.st_dev as u64, current.st_ino as u64) != expected {
            return Err(io::Error::other("Folder changed"));
        }
        for entry in Dir::read_from(&fd)? {
            let entry = entry?;
            let child = entry.file_name().to_bytes();
            if child == b"." || child == b".." {
                continue;
            }
            let child = std::ffi::OsStr::from_bytes(child);
            let stat = statat(&fd, child, AtFlags::SYMLINK_NOFOLLOW)?;
            let key = Identity(stat.st_dev as u64, stat.st_ino as u64);
            if key.0 != expected.0 {
                return Err(io::Error::other("Cannot remove another volume"));
            }
            remove_tree(
                &fd,
                child,
                key,
                FileType::from_raw_mode(stat.st_mode) == FileType::Directory,
            )?;
        }
        verify()?;
    }
    Ok(unlinkat(
        parent,
        name,
        if dir {
            AtFlags::REMOVEDIR
        } else {
            AtFlags::empty()
        },
    )?)
}

impl Snapshot {
    fn delete(&self, item: &Candidate) -> io::Result<()> {
        let changed = || io::Error::other("Folder or file changed. Scan again.");
        if !self.scope.can_delete(&item.path) {
            return Err(changed());
        }
        let file = fs::File::open(&self.root)?;
        if identity(&file.metadata()?) != self.key || self.root.canonicalize()? != self.root {
            return Err(changed());
        }
        let mut fd: OwnedFd = file.into();
        for part in item.path.parent().ok_or_else(changed)?.iter() {
            fd = open_dir(&fd, part)?;
        }
        let m = self.root.join(&item.path).symlink_metadata()?;
        if identity(&m) != item.key || m.is_symlink() || item.changed != (m.ctime(), m.ctime_nsec())
        {
            return Err(changed());
        }
        remove_tree(
            &fd,
            item.path.file_name().ok_or_else(changed)?,
            item.key,
            item.dir,
        )
    }
}

#[tauri::command]
pub async fn delete_items(
    state: State<'_, Cleaner>,
    id: String,
    item_ids: Vec<usize>,
) -> Result<Vec<DeleteResultItem>, String> {
    let scan = state
        .scan
        .lock()
        .unwrap()
        .as_mut()
        .filter(|j| j.id == id)
        .and_then(|j| j.completed.take())
        .ok_or("Scan expired. Scan again.")?;
    if item_ids.iter().any(|i| *i >= scan.entries.len()) {
        return Err("Invalid selection".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        item_ids
            .into_iter()
            .map(|index| {
                let item = &scan.entries[index];
                let result = scan.delete(item);
                DeleteResultItem {
                    path: scan.root.join(&item.path).display().to_string(),
                    success: result.is_ok(),
                    note: result.err().map(|e| e.to_string()),
                }
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_default_patterns() -> Vec<String> {
    default_patterns()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn protected_descendants_and_sibling_prefixes() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for dir in [
            "a/build/keep",
            "a/build/keep-old",
            "a/cache/dist",
            "a/.git",
            "b/build",
        ] {
            fs::create_dir_all(root.join(dir)).unwrap();
            fs::write(root.join(dir).join("a.log"), "ok").unwrap();
        }
        symlink(root.join("b"), root.join("a/link")).unwrap();
        symlink(root.join("b"), root.join("a/cache/dist/link")).unwrap();
        let scope = Scope {
            only: true,
            includes: vec!["a".into(), "a/cache".into()],
            excludes: vec!["a/build/keep".into()],
        };
        let mut events = vec![];
        let scan = walk(
            root.into(),
            scope,
            default_patterns(),
            &AtomicBool::new(false),
            |event| {
                events.push(event);
                Ok(())
            },
        )
        .unwrap();
        assert!(matches!(events.first(), Some(Progress::Found { .. })));
        assert_eq!(scan.entries.len(), 2);
        for entry in &scan.entries {
            scan.delete(entry).unwrap();
        }
        for path in ["a/build/keep/a.log", "a/.git/a.log", "b/build/a.log"] {
            assert!(root.join(path).exists());
        }
        for path in ["a/cache/dist", "a/build/keep-old/a.log"] {
            assert!(!root.join(path).exists());
        }
    }

    #[test]
    fn reject_escape_replacement_and_cancel() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir_all(root.join("a/build")).unwrap();
        let scan = walk(
            root.into(),
            Scope::default(),
            default_patterns(),
            &AtomicBool::new(false),
            |_| Ok(()),
        )
        .unwrap();
        fs::rename(root.join("a"), root.join("b")).unwrap();
        symlink(root.join("b"), root.join("a")).unwrap();
        assert!(scan.delete(&scan.entries[0]).is_err());
        assert!(root.join("b/build").exists());
        for path in ["a", "../", "/tmp", "b/../b", ""] {
            assert!(check_branch(root, Path::new(path)).is_err());
        }
        assert!(walk(
            root.into(),
            Scope::default(),
            default_patterns(),
            &AtomicBool::new(true),
            |_| Ok(())
        )
        .is_err());
        assert!(walk(
            root.into(),
            Scope::default(),
            vec!["*".into()],
            &AtomicBool::new(false),
            |_| Ok(())
        )
        .is_err());
    }
}

#[cfg(test)]
mod metrics {
    use super::*;

    #[test]
    fn directory_usage_counts_hard_links_once_and_does_not_follow_links() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("build");
        fs::create_dir(&dir).unwrap();
        let file = dir.join("data");
        fs::write(&file, vec![2u8; 16384]).unwrap();
        fs::hard_link(&file, dir.join("hard")).unwrap();
        let link = dir.join("link");
        std::os::unix::fs::symlink(tmp.path(), &link).unwrap();
        let expected = [&dir, &file, &link]
            .iter()
            .map(|p| p.symlink_metadata().unwrap().blocks() * 512)
            .sum::<u64>();
        assert_eq!(disk_usage(&dir, &AtomicBool::new(false)).unwrap(), expected);
    }

    #[test]
    #[ignore = "creates 100,000 temporary files for a local scan benchmark"]
    fn benchmark_batch_latency() {
        let tmp = tempfile::tempdir().unwrap();
        for group in 0..100 {
            let folder = tmp.path().join(group.to_string());
            fs::create_dir(&folder).unwrap();
            for n in 0..1000 {
                let ext = if n % 20 == 0 { "log" } else { "txt" };
                fs::File::create(folder.join(format!("{n}.{ext}"))).unwrap();
            }
        }
        let start = Instant::now();
        let mut first = None;
        let mut batches = 0;
        let scan = walk(
            tmp.path().into(),
            Scope::default(),
            default_patterns(),
            &AtomicBool::new(false),
            |event| {
                if let Progress::Found { items } = event {
                    first.get_or_insert_with(|| start.elapsed());
                    batches += 1;
                    assert!(items.len() <= 100);
                }
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(scan.entries.len(), 5000);
        println!(
            "Cleaner backend: first batch {:?}, total {:?}, {} batches",
            first.unwrap(),
            start.elapsed(),
            batches
        );
    }
}
