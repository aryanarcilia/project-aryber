// Keep CapCut's editable documents out of general cleanup. Only whole drafts and
// individual SmartCrop renders can be reviewed here, never their shared parents.
use super::{disk_usage, identity, mac, usage, Candidate, DeleteResultItem, Scope, Snapshot};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
    process::Command,
    sync::atomic::AtomicBool,
};
use tauri_plugin_dialog::DialogExt;
use walkdir::WalkDir;

const DRAFTS: &str = "Projects/com.lveditor.draft";
const SMART: &str = "Cache/SmartCrop";
const BACKUP: &str = "Aryber CapCut Backup ";
const RESCAN: &str = "CapCut data changed. Scan again before continuing.";
static SLOT: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);

pub(super) fn library() -> io::Result<PathBuf> {
    Ok(std::env::home_dir()
        .ok_or_else(|| io::Error::other("Home folder unavailable"))?
        .canonicalize()?
        .join("Movies/CapCut/User Data"))
}

pub(super) fn backup_folder(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with(BACKUP))
}

#[derive(Serialize, Default)]
struct Item {
    path: PathBuf,
    name: String,
    group: String,
    revision: Option<u32>,
    kind: &'static str,
    bytes: u64,
    modified: i64,
    stamp: String,
    missing: BTreeSet<PathBuf>,
    external: BTreeSet<PathBuf>,
    required: BTreeSet<String>,
    issue: Option<String>,
    owners: Vec<usage::Owner>,
}

#[derive(Serialize)]
pub struct Report {
    items: Vec<Item>,
    running: bool,
    skipped: usize,
}

#[derive(Deserialize)]
pub struct Pick {
    path: PathBuf,
    stamp: String,
}

fn version(name: &str) -> (&str, Option<u32>) {
    if let Some((base, suffix)) = name.rsplit_once("-r") {
        if !base.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()) {
            if let Ok(n) = suffix.parse() {
                return (base, Some(n));
            }
        }
    }
    (name, None)
}

#[derive(Deserialize, Default)]
struct Media {
    #[serde(default, alias = "file_Path")]
    path: Option<String>,
}
#[derive(Deserialize, Default)]
struct Materials {
    #[serde(default)]
    videos: Option<Vec<Media>>,
    #[serde(default)]
    audios: Option<Vec<Media>>,
    #[serde(default)]
    images: Option<Vec<Media>>,
}
#[derive(Deserialize)]
struct Draft {
    materials: Materials,
}
#[derive(Deserialize)]
struct Index {
    draft_materials: Vec<Bucket>,
}
#[derive(Deserialize)]
struct Bucket {
    value: Option<Vec<Media>>,
}

fn resolve(folder: &Path, raw: &str) -> Option<PathBuf> {
    if raw.is_empty() || raw.contains("://") {
        return None;
    }
    let path = if raw.starts_with("##_draftpath_placeholder_") {
        raw.split_once("_##/")?.1
    } else {
        raw
    };
    let path = folder.join(path);
    let mut clean = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                clean.pop();
            }
            _ => clean.push(part),
        }
    }
    Some(
        clean
            .strip_prefix("/System/Volumes/Data")
            .map(|p| Path::new("/").join(p))
            .unwrap_or(clean),
    )
}

fn read_links(folder: &Path, file: &Path, paths: &mut BTreeSet<PathBuf>) -> io::Result<()> {
    let meta = file.symlink_metadata()?;
    if !meta.is_file() || meta.len() > 64 * 1024 * 1024 {
        return Err(io::Error::other("Unsupported draft metadata"));
    }
    let data = fs::read(file)?;
    let mut add = |m: Media| {
        if let Some(p) = m.path.as_deref().and_then(|s| resolve(folder, s)) {
            paths.insert(p);
        }
    };
    if file.ends_with("draft_meta_info.json") {
        let index: Index = serde_json::from_slice(&data)?;
        for bucket in index.draft_materials {
            bucket.value.into_iter().flatten().for_each(&mut add);
        }
    } else {
        let m = serde_json::from_slice::<Draft>(&data)?.materials;
        for list in [m.videos, m.audios, m.images] {
            list.into_iter().flatten().for_each(&mut add);
        }
    }
    Ok(())
}

fn dependencies(item: &mut Item) {
    let mut paths = BTreeSet::new();
    let mut main = false;
    for entry in WalkDir::new(&item.path)
        .follow_root_links(false)
        .same_file_system(true)
    {
        let Ok(entry) = entry else {
            item.issue = Some("Incomplete folder".into());
            continue;
        };
        let p = entry.path();
        if entry.file_type().is_symlink() {
            item.issue = Some("Contains a symbolic link".into());
        }
        if !p.ends_with("draft_info.json")
            && !p.ends_with("draft_content.json")
            && !p.ends_with("draft_meta_info.json")
        {
            continue;
        }
        if p.parent() == Some(&item.path) && !p.ends_with("draft_meta_info.json") {
            main = true;
        }
        if read_links(&item.path, p, &mut paths).is_err() {
            item.issue = Some("Unreadable draft metadata".into());
        }
    }
    if !main {
        item.issue = Some("Unknown draft format".into());
    }
    for p in paths {
        if !p.is_file() {
            item.missing.insert(p.clone());
        }
        if !p.starts_with(&item.path) {
            item.external.insert(p);
        }
    }
}

fn mark_links(items: &mut [Item]) {
    let mut links = HashMap::<PathBuf, BTreeSet<String>>::new();
    for source in items.iter() {
        for file in &source.external {
            for p in file.ancestors() {
                links
                    .entry(p.to_owned())
                    .or_default()
                    .insert(source.name.clone());
            }
        }
    }
    for item in items {
        item.required = links.remove(&item.path).unwrap_or_default();
    }
}

fn running() -> bool {
    Command::new("/usr/bin/pgrep")
        .args(["-x", "CapCut"])
        .output()
        .map_or(true, |o| o.status.code() != Some(1))
}

fn inspect(root: &Path, full: bool) -> Result<(Report, Snapshot), String> {
    let m = root.symlink_metadata().map_err(|_| {
        "Unable to read ~/Movies/CapCut/User Data. Check the CapCut location and disk access."
    })?;
    if !m.is_dir() || root.canonicalize().as_deref().ok() != Some(root) {
        return Err("Unsupported CapCut library location.".into());
    }
    let mut scan = Snapshot {
        root: root.to_owned(),
        key: identity(&m),
        scope: Scope::default(),
        entries: vec![],
    };
    let mut items = vec![];
    let mut skipped = 0;
    let stop = AtomicBool::new(false);
    for (sub, kind) in [
        (DRAFTS, "draft"),
        (SMART, "render"),
        ("Projects", "support"),
        ("Cache", "cache"),
    ] {
        if !full && matches!(kind, "support" | "cache") {
            continue;
        }
        let dir = root.join(sub);
        if !dir.try_exists().map_err(|e| e.to_string())? {
            continue;
        }
        if dir.canonicalize().as_ref().ok() != Some(&dir) {
            return Err("Linked library folders are unsupported.".into());
        }
        for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
            let e = entry.map_err(|e| e.to_string())?;
            let path = e.path();
            let name = e
                .file_name()
                .into_string()
                .map_err(|_| "Unsupported filename")?;
            if path == root.join(SMART) || path == root.join(DRAFTS) || name.starts_with('.') {
                continue;
            }
            let m = e.metadata().map_err(|e| e.to_string())?;
            if m.dev() != scan.key.0 || m.is_symlink() {
                skipped += 1;
                continue;
            }
            if kind == "draft" && !m.is_dir() {
                continue;
            }
            if kind == "render"
                && (!m.is_file()
                    || !matches!(
                        path.extension()
                            .and_then(|x| x.to_str())
                            .unwrap_or("")
                            .to_ascii_lowercase()
                            .as_str(),
                        "mov" | "mp4"
                    ))
            {
                continue;
            }
            let measure = if m.is_dir() {
                match disk_usage(&path, &stop) {
                    Ok(n) => Some(n),
                    Err(_) => {
                        skipped += 1;
                        continue;
                    }
                }
            } else {
                None
            };
            let bytes = measure.as_ref().map_or(m.blocks() * 512, |u| u.bytes);
            if bytes == 0 && matches!(kind, "support" | "cache") {
                continue;
            }
            let (base, revision) = version(&name);
            let mut item = Item {
                group: base.to_owned(),
                revision,
                kind,
                bytes,
                modified: measure.as_ref().map_or(m.mtime(), |u| u.newest),
                stamp: format!(
                    "{}:{}:{}:{}:{measure:?}",
                    m.dev(),
                    m.ino(),
                    m.ctime(),
                    m.ctime_nsec()
                ),
                path: path.clone(),
                name,
                ..Default::default()
            };
            if kind == "draft" {
                dependencies(&mut item);
            }
            if !m.is_dir() && m.nlink() > 1 {
                item.issue = Some("Shared file".into());
            }
            scan.entries.push(Candidate {
                path: path.strip_prefix(root).unwrap().to_owned(),
                key: identity(&m),
                dir: m.is_dir(),
                changed: (m.ctime(), m.ctime_nsec()),
                measurement: measure,
                category: "CapCut",
            });
            items.push(item);
        }
    }
    mark_links(&mut items);
    for (id, owners) in usage::check(&scan, &stop)? {
        items[id].owners = owners;
    }
    Ok((
        Report {
            items,
            skipped,
            running: running(),
        },
        scan,
    ))
}

fn validate(report: &Report, picks: Vec<Pick>, trash: bool) -> Result<Vec<usize>, String> {
    if picks.is_empty() || picks.len() > report.items.len() {
        return Err("Select items first.".into());
    }
    let mut ids = HashSet::new();
    for pick in picks {
        let i = report
            .items
            .iter()
            .position(|x| x.path == pick.path && x.stamp == pick.stamp)
            .ok_or(RESCAN)?;
        let item = &report.items[i];
        if !ids.insert(i) || !matches!(item.kind, "draft" | "render") {
            return Err("Protected item.".into());
        }
        if !item.owners.is_empty() {
            return Err(usage::reason(&item.owners));
        }
        if trash
            && (item.issue.is_some()
                || !item.required.is_empty()
                || !item.missing.is_empty()
                || report.skipped != 0)
        {
            return Err(format!(
                "{} has dependencies or an incomplete scan. Review it in CapCut.",
                item.name
            ));
        }
    }
    Ok(ids.into_iter().collect())
}

#[tauri::command]
pub async fn capcut_scan() -> Result<Report, String> {
    let _permit = SLOT
        .try_acquire()
        .map_err(|_| "Another CapCut task is running.")?;
    tauri::async_runtime::spawn_blocking(|| {
        Ok(inspect(&library().map_err(|e| e.to_string())?, true)?.0)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn capcut_trash(picks: Vec<Pick>) -> Result<Vec<DeleteResultItem>, String> {
    let _permit = SLOT
        .try_acquire()
        .map_err(|_| "Another CapCut task is running.")?;
    tauri::async_runtime::spawn_blocking(move || {
        let (report, scan) = inspect(&library().map_err(|e| e.to_string())?, false)?;
        if report.running {
            return Err("Quit CapCut before cleanup.".into());
        }
        let ids = validate(&report, picks, true)?;
        Ok(scan.move_selection(ids, |path| {
            if running() {
                return Err(io::Error::other("CapCut is running."));
            }
            mac::trash(path)
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn capcut_preview(path: PathBuf) -> Result<(), String> {
    let smart = library().map_err(|e| e.to_string())?.join(SMART);
    if path.parent() != Some(&smart)
        || path.canonicalize().as_ref().ok() != Some(&path)
        || !path.is_file()
        || !matches!(
            path.extension()
                .and_then(|x| x.to_str())
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str(),
            "mov" | "mp4"
        )
    {
        return Err("Select a SmartCrop video.".into());
    }
    std::thread::spawn(move || {
        let _ = Command::new("/usr/bin/qlmanage")
            .arg("-p")
            .arg(path)
            .output();
    });
    Ok(())
}

fn digest(path: &Path) -> io::Result<Vec<u8>> {
    let mut h = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut h)?;
    Ok(h.finalize().to_vec())
}

// Compare within one version group only. Avoid reading tens of GB on every scan.
fn repeated(paths: &[PathBuf]) -> io::Result<u64> {
    let mut lengths = HashMap::<u64, Vec<PathBuf>>::new();
    let mut seen = HashSet::new();
    for draft in paths {
        let media = draft.join("media");
        if !media.try_exists()? {
            continue;
        }
        for entry in WalkDir::new(&media)
            .follow_root_links(false)
            .same_file_system(true)
        {
            let e = entry?;
            if !e.file_type().is_file() {
                continue;
            }
            let m = e.metadata()?;
            if m.len() > 0 && seen.insert(identity(&m)) {
                lengths.entry(m.len()).or_default().push(e.into_path());
            }
        }
    }
    let mut bytes = 0;
    for (len, paths) in lengths {
        if paths.len() < 2 {
            continue;
        }
        let mut hashes = HashSet::new();
        for p in paths {
            if !hashes.insert(digest(&p)?) {
                bytes += len;
            }
        }
    }
    Ok(bytes)
}

#[tauri::command]
pub async fn capcut_compare(group: String) -> Result<u64, String> {
    let _permit = SLOT
        .try_acquire()
        .map_err(|_| "Another CapCut task is running.")?;
    tauri::async_runtime::spawn_blocking(move || {
        let root = library()?.join(DRAFTS);
        if root.canonicalize()? != root {
            return Err(io::Error::other(RESCAN));
        }
        let mut paths = vec![];
        for entry in fs::read_dir(root)? {
            let e = entry?;
            if e.file_type()?.is_dir() && version(&e.file_name().to_string_lossy()).0 == group {
                paths.push(e.path());
            }
        }
        repeated(&paths)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

fn copy_checked(from: &Path, to: &Path) -> io::Result<()> {
    if !from.symlink_metadata()?.is_file() || from.canonicalize()? != from {
        return Err(io::Error::other("Unsupported link or special file"));
    }
    fs::create_dir_all(to.parent().unwrap())?;
    let mut output = fs::File::create_new(to)?;
    let mut input = fs::File::open(from)?;
    io::copy(&mut input, &mut output)?;
    output.sync_all()?;
    if digest(from)? != digest(to)? {
        return Err(io::Error::other("Backup verification failed"));
    }
    Ok(())
}

fn backup(items: &[&Item], dest: &Path, external: &BTreeSet<PathBuf>) -> io::Result<PathBuf> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let dir = dest.join(format!("{BACKUP}{now} incomplete"));
    fs::create_dir(&dir)?;
    for item in items {
        for entry in WalkDir::new(&item.path).follow_root_links(false) {
            let entry = entry?;
            let mut out = dir.join(item.kind).join(&item.name);
            if entry.path() != item.path {
                out.push(entry.path().strip_prefix(&item.path).unwrap());
            }
            if entry.file_type().is_dir() {
                fs::create_dir_all(out)?;
            } else {
                copy_checked(entry.path(), &out)?;
            }
        }
    }
    for file in external {
        let rel = file
            .strip_prefix("/")
            .map_err(|_| io::Error::other("Expected an absolute media path"))?;
        if rel.components().any(|c| !matches!(c, Component::Normal(_))) {
            return Err(io::Error::other("Invalid media path"));
        }
        copy_checked(file, &dir.join("sources").join(rel))?;
    }
    let manifest:Vec<_>=items.iter().map(|x|serde_json::json!({"original":x.path,"folder":x.kind,"external":x.external,"missing":x.missing,"warning":x.issue})).collect();
    fs::write(
        dir.join("restore.json"),
        serde_json::to_vec_pretty(&serde_json::json!({"items":manifest,"copiedSources":external}))?,
    )?;
    let complete = dest.join(format!("{BACKUP}{now}"));
    fs::rename(&dir, &complete)?;
    Ok(complete)
}

#[tauri::command]
pub async fn capcut_backup(
    app: tauri::AppHandle,
    picks: Vec<Pick>,
    sources: BTreeSet<PathBuf>,
) -> Result<Option<PathBuf>, String> {
    let _permit = SLOT
        .try_acquire()
        .map_err(|_| "Another CapCut task is running.")?;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(folder) = app
            .dialog()
            .file()
            .set_title("Choose a backup folder outside CapCut")
            .blocking_pick_folder()
        else {
            return Ok(None);
        };
        let dest = folder
            .into_path()
            .map_err(|e| e.to_string())?
            .canonicalize()
            .map_err(|e| e.to_string())?;
        let root = library().map_err(|e| e.to_string())?;
        if dest.starts_with(&root) {
            return Err("Choose a folder outside CapCut.".into());
        }
        let (report, _) = inspect(&root, false)?;
        if report.running {
            return Err("Quit CapCut before backing up.".into());
        }
        let ids = validate(&report, picks, false)?;
        let items: Vec<_> = ids.iter().map(|&i| &report.items[i]).collect();
        if sources
            .iter()
            .any(|p| !items.iter().any(|i| i.external.contains(p)) || !media_file(p))
        {
            return Err("External source list changed. Scan again.".into());
        }
        backup(&items, &dest, &sources)
            .map(Some)
            .map_err(|e| format!("Backup incomplete. Keep the originals. {e}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn media_file(p: &Path) -> bool {
    matches!(
        p.extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "mp4"
            | "mov"
            | "m4v"
            | "mkv"
            | "webm"
            | "wav"
            | "mp3"
            | "m4a"
            | "aac"
            | "flac"
            | "aif"
            | "aiff"
            | "jpg"
            | "jpeg"
            | "png"
            | "webp"
            | "heic"
            | "gif"
            | "srt"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_and_dependencies() {
        assert_eq!(version("film-r12"), ("film", Some(12)));
        assert_eq!(version("film-rush"), ("film-rush", None));
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let old = root.join(DRAFTS).join("film-r2");
        let new = root.join(DRAFTS).join("film-r10");
        let render = root.join(SMART).join("clip.mov");
        fs::create_dir_all(render.parent().unwrap()).unwrap();
        fs::write(&render, "clip").unwrap();
        for p in [&old, &new] {
            fs::create_dir_all(p.join("media")).unwrap();
            fs::write(p.join("media/song.wav"), "sound").unwrap();
        }
        let data = serde_json::json!({"materials":{"videos":[{"path":render},{"path":old.join("media/song.wav")}],
            "audios":[{"path":"##_draftpath_placeholder_X_##/media/song.wav"},{"path":"./missing.wav"}]}});
        fs::write(new.join("draft_info.json"), data.to_string()).unwrap();
        fs::write(old.join("draft_info.json"), "unreadable").unwrap();
        let mut items: Vec<_> = [&old, &new, &render]
            .iter()
            .map(|p| Item {
                path: p.to_path_buf(),
                name: p.file_name().unwrap().to_str().unwrap().into(),
                kind: "draft",
                ..Default::default()
            })
            .collect();
        dependencies(&mut items[0]);
        dependencies(&mut items[1]);
        mark_links(&mut items);
        assert!(items[0].issue.is_some());
        assert!(items[0].required.contains("film-r10"));
        assert!(items[2].required.contains("film-r10"));
        assert_eq!(items[1].missing, BTreeSet::from([new.join("missing.wav")]));
        assert_eq!(repeated(&[old.clone(), new.clone()]).unwrap(), 5);
        let report = Report {
            items,
            running: false,
            skipped: 0,
        };
        for p in [old, new, render] {
            assert!(validate(
                &report,
                vec![Pick {
                    path: p,
                    stamp: String::new()
                }],
                true
            )
            .is_err());
        }
    }

    #[test]
    fn backup_checks_bytes_and_rejects_links() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().canonicalize().unwrap();
        let draft = root.join("video-r1");
        fs::create_dir(&draft).unwrap();
        fs::write(draft.join("draft_info.json"), "data").unwrap();
        let item = Item {
            path: draft.clone(),
            name: "video-r1".into(),
            kind: "draft",
            ..Default::default()
        };
        let external = root.join("sound.wav");
        fs::write(&external, "sound").unwrap();
        let dir = backup(&[&item], &root, &BTreeSet::from([external.clone()])).unwrap();
        assert!(backup_folder(&dir));
        assert!(disk_usage(&root, &AtomicBool::new(false)).is_err());
        assert_eq!(
            fs::read(dir.join("draft/video-r1/draft_info.json")).unwrap(),
            b"data"
        );
        assert_eq!(
            fs::read(
                dir.join("sources")
                    .join(external.strip_prefix("/").unwrap())
            )
            .unwrap(),
            b"sound"
        );
        std::os::unix::fs::symlink(&external, draft.join("link")).unwrap();
        assert!(copy_checked(&draft.join("link"), &root.join("copy")).is_err());
    }

    #[test]
    #[ignore = "read-only smoke test against the local CapCut library"]
    fn local_library() {
        let (report, _) = inspect(&library().unwrap(), true).unwrap();
        for kind in ["draft", "render", "cache", "support"] {
            let items: Vec<_> = report.items.iter().filter(|i| i.kind == kind).collect();
            println!(
                "{kind} {} items {} bytes, {} unreadable, {} missing, {} referenced, {} in use",
                items.len(),
                items.iter().map(|i| i.bytes).sum::<u64>(),
                items.iter().filter(|i| i.issue.is_some()).count(),
                items.iter().filter(|i| !i.missing.is_empty()).count(),
                items.iter().filter(|i| !i.required.is_empty()).count(),
                items.iter().filter(|i| !i.owners.is_empty()).count()
            );
        }
        println!("skipped {}, running {}", report.skipped, report.running);
        if let Ok(group) = std::env::var("ARYBER_CHECK_GROUP") {
            for i in report.items.iter().filter(|i| i.group == group) {
                println!(
                    "{:?} {} bytes, refs {}, missing {}, issue {:?}, external {}",
                    i.revision,
                    i.bytes,
                    i.required.len(),
                    i.missing.len(),
                    i.issue,
                    i.external.len()
                );
            }
        }
    }
}
