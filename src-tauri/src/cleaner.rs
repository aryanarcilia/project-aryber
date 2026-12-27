pub mod capcut;
pub mod mac;
mod usage;
use mac::MacPlan;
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
    category: &'static str,
    suggested: bool,
    modified: i64,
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
        "*.xcarchive".into(),
        "target".into(),
        ".build".into(),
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
    completed: Option<Arc<Snapshot>>,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Identity(u64, u64);

fn identity(meta: &fs::Metadata) -> Identity {
    Identity(meta.dev(), meta.ino())
}

struct Candidate {
    path: PathBuf,
    key: Identity,
    dir: bool,
    changed: (i64, i64),
    measurement: Option<Measurement>,
    category: &'static str,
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
    Found {
        items: Vec<FoundItem>,
    },
    Measured {
        sizes: Vec<(usize, Option<u64>, bool)>,
    },
    Scanning {
        visited: usize,
        skipped: usize,
    },
    Walked {
        skipped: usize,
    },
    Done,
}

#[derive(Debug, PartialEq)]
struct Measurement {
    bytes: u64,
    newest: i64,
    contains_project: bool,
    entries: u64,
    changed: (i64, i64),
}

fn stale(modified: i64) -> bool {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    modified > 0 && modified < now.as_secs() as i64 - 30 * 86400
}

fn disk_usage(path: &Path, stop: &AtomicBool) -> io::Result<Measurement> {
    let mut seen = HashSet::new();
    let mut stack = vec![path.to_owned()];
    let device = path.symlink_metadata()?.dev();
    let mut usage = Measurement {
        bytes: 0,
        newest: 0,
        contains_project: false,
        entries: 0,
        changed: (0, 0),
    };
    let mut count = |m: &fs::Metadata| -> io::Result<()> {
        if m.dev() != device {
            return Err(io::Error::other("Nested volume"));
        }
        usage.bytes += m.blocks() * 512;
        usage.entries += 1;
        usage.newest = usage.newest.max(m.mtime());
        usage.changed = usage.changed.max((m.ctime(), m.ctime_nsec()));
        Ok(())
    };
    while let Some(dir) = stack.pop() {
        if stop.load(Ordering::Relaxed) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let m = dir.symlink_metadata()?;
        if !m.is_dir() {
            return Err(io::Error::other("Directory changed"));
        }
        count(&m)?;
        for entry in fs::read_dir(dir)? {
            if stop.load(Ordering::Relaxed) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let entry = entry?;
            let m = entry.metadata()?;
            if m.is_dir() && capcut::backup_folder(&entry.path()) {
                return Err(io::Error::other("Contains a protected CapCut backup"));
            }
            if m.is_dir()
                && entry.file_name().to_str().is_some_and(|name| {
                    name == ".git" || name.ends_with(".xcarchive") || name.ends_with(".app")
                })
            {
                usage.contains_project = true;
            }
            if m.is_dir() {
                if m.dev() != device {
                    return Err(io::Error::other("Nested volume"));
                }
                stack.push(entry.path());
            } else if m.nlink() == 1 || seen.insert((m.dev(), m.ino())) {
                count(&m)?;
            }
        }
    }
    Ok(usage)
}

struct Options {
    mac: Option<MacPlan>,
    large_bytes: Option<u64>,
    patterns: Vec<String>,
}

impl Options {
    fn folder(patterns: Vec<String>, large_bytes: Option<u64>) -> Result<Self, String> {
        if (patterns.is_empty() && large_bytes.is_none())
            || patterns
                .iter()
                .any(|p| p.trim().is_empty() || p == "*" || p.contains('/'))
        {
            return Err("Choose valid patterns".into());
        }
        Ok(Self {
            mac: None,
            large_bytes,
            patterns,
        })
    }
}

fn walk(
    root: PathBuf,
    scope: Scope,
    options: Options,
    stop: &AtomicBool,
    mut send: impl FnMut(Progress) -> Result<(), String>,
) -> Result<Snapshot, String> {
    let root = root_dir(&root)?;
    let dirs = match &options.mac {
        Some(plan) => plan.starts.clone(),
        None => scope.starts(&root)?,
    };
    // Do not implicitly cross mount points (including nested network shares).
    let mut dirs: Vec<_> = dirs.into_iter().map(|path| (path, None)).collect();
    let mut scan = Snapshot {
        key: identity(&fs::metadata(&root).map_err(|e| e.to_string())?),
        root,
        scope,
        entries: vec![],
    };
    let protected = options
        .mac
        .as_ref()
        .map(|plan| plan.home.join("Movies/CapCut/User Data"))
        .or_else(|| capcut::library().ok());
    if scan.root.ancestors().any(capcut::backup_folder)
        || protected
            .as_ref()
            .is_some_and(|base| scan.root.starts_with(base))
    {
        return Err("Use CapCut on Overview to review projects. Backups are protected.".into());
    }
    let mut visited = 0;
    let mut heartbeat = Instant::now();
    let mut skipped = 0;
    let mut items = vec![];
    let mut last = Instant::now();
    while let Some((dir, parent_device)) = dirs.pop() {
        if stop.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let full = scan.root.join(&dir);
        if protected.as_ref().is_some_and(|p| full.starts_with(p))
            || dir.ancestors().any(capcut::backup_folder)
        {
            skipped += 1;
            continue;
        }
        let Ok(metadata) = full.symlink_metadata() else {
            skipped += 1;
            continue;
        };
        if !metadata.is_dir() || parent_device.is_some_and(|dev| dev != metadata.dev()) {
            skipped += 1;
            continue;
        }
        let Ok(entries) = fs::read_dir(&full) else {
            skipped += 1;
            continue;
        };
        for entry in entries {
            if stop.load(Ordering::Relaxed) {
                return Err("Cancelled".into());
            }
            visited += 1;
            if visited % 256 == 0 && heartbeat.elapsed() >= Duration::from_millis(350) {
                send(Progress::Scanning { visited, skipped })?;
                heartbeat = Instant::now();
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
            if options
                .mac
                .as_ref()
                .is_some_and(|plan| plan.skip(&full, &name))
            {
                continue;
            }
            let matched = options.patterns.iter().any(|p| matches_pattern(&name, p));
            if options.mac.is_none() && !matched && (kind.is_dir() || options.large_bytes.is_none())
            {
                if kind.is_dir() && !prune(&rel) {
                    dirs.push((rel, Some(metadata.dev())));
                }
                continue;
            }
            let Ok(m) = e.metadata() else {
                skipped += 1;
                continue;
            };
            if m.file_type() != kind || m.dev() != metadata.dev() {
                skipped += 1;
                continue;
            }
            let bytes = m.blocks() * 512;
            let large = kind.is_file() && options.large_bytes.is_some_and(|min| bytes >= min);
            let category = match &options.mac {
                Some(plan) => plan.classify(&full, &name, kind.is_dir(), large),
                None if name.ends_with(".xcarchive") && matched => Some(mac::ARCHIVES),
                None if matched => Some("Project patterns"),
                None if large => Some("Large files"),
                None => None,
            };
            // CapCut requires dependency checks, even for large videos and temporary files.
            if kind.is_dir()
                && (protected.as_ref() == Some(&e.path()) || capcut::backup_folder(&e.path()))
            {
                continue;
            }
            if let Some(category) = category.filter(|_| {
                scan.scope.can_delete(&rel)
                    && !protected.as_ref().is_some_and(|p| p.starts_with(e.path()))
            }) {
                let path = e.path().display().to_string();
                items.push(FoundItem {
                    id: scan.entries.len(),
                    relative_path: if options.mac.is_some() {
                        path.clone()
                    } else {
                        rel.display().to_string()
                    },
                    path,
                    category,
                    suggested: category == mac::LOGS && !large && stale(m.mtime()),
                    modified: m.mtime(),
                    item_type: if kind.is_dir() { "dir" } else { "file" },
                    size: kind.is_file().then_some(bytes),
                });
                scan.entries.push(Candidate {
                    path: rel,
                    key: identity(&m),
                    dir: kind.is_dir(),
                    changed: (m.ctime(), m.ctime_nsec()),
                    measurement: None,
                    category,
                });
            } else if kind.is_dir() && !prune(&rel) {
                dirs.push((rel, Some(metadata.dev())));
            }
        }
    }
    if !items.is_empty() {
        send(Progress::Found { items })?;
    }
    send(Progress::Walked { skipped })?;
    let mut sizes = vec![];
    for (id, item) in scan.entries.iter_mut().enumerate().filter(|(_, e)| e.dir) {
        if stop.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        item.measurement = disk_usage(&scan.root.join(&item.path), stop).ok();
        let suggested = item.category == mac::TOOL_CACHE
            && item
                .measurement
                .as_ref()
                .is_some_and(|m| !m.contains_project && stale(m.newest));
        sizes.push((id, item.measurement.as_ref().map(|m| m.bytes), suggested));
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

#[derive(Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum ScanRequest {
    Mac {
        volumes: bool,
        threshold: u64,
    },
    Folder {
        root: PathBuf,
        scope: Scope,
        patterns: Vec<String>,
        threshold: Option<u64>,
    },
}

#[tauri::command]
pub async fn scan_directory(
    state: State<'_, Cleaner>,
    id: String,
    request: ScanRequest,
    channel: Channel<Progress>,
) -> Result<(), String> {
    let stop = start(&state.scan, id.clone());
    let stream = channel.clone();
    let scan = tauri::async_runtime::spawn_blocking(move || {
        let bytes = |mb: u64| mb.clamp(1, 1024 * 1024) * 1024 * 1024;
        let (root, scope, options) = match request {
            ScanRequest::Mac { volumes, threshold } => (
                PathBuf::from("/"),
                Scope::default(),
                Options {
                    mac: Some(MacPlan::new(volumes)?),
                    patterns: vec![],
                    large_bytes: Some(bytes(threshold)),
                },
            ),
            ScanRequest::Folder {
                root,
                scope,
                patterns,
                threshold,
            } => (
                root,
                scope,
                Options::folder(patterns, threshold.map(bytes))?,
            ),
        };
        walk(root, scope, options, &stop, |p| {
            stream.send(p).map_err(|e| e.to_string())
        })
    })
    .await
    .map_err(|e| e.to_string())??;
    let mut current = state.scan.lock().unwrap();
    if let Some(job) = current.as_mut().filter(|j| j.id == id) {
        job.completed = Some(Arc::new(scan));
        channel.send(Progress::Done).map_err(|e| e.to_string())?;
    }
    Ok(())
}

// Verify every parent with NOFOLLOW before handing the original path to macOS Trash.
use rustix::fs::{openat, Mode, OFlags};
use std::os::fd::OwnedFd;

fn open_dir(parent: &OwnedFd, name: &std::ffi::OsStr) -> io::Result<OwnedFd> {
    Ok(openat(
        parent,
        name,
        OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::RDONLY,
        Mode::empty(),
    )?)
}

impl Snapshot {
    fn trash(
        &self,
        item: &Candidate,
        before_move: impl FnOnce() -> io::Result<()>,
        move_item: impl FnOnce(&Path) -> io::Result<()>,
    ) -> io::Result<()> {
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
        let path = self.root.join(&item.path);
        let verify = || -> io::Result<()> {
            let m = path.symlink_metadata()?;
            if identity(&m) != item.key
                || m.is_symlink()
                || m.is_dir() != item.dir
                || item.changed != (m.ctime(), m.ctime_nsec())
                || path.canonicalize()? != path
            {
                return Err(changed());
            }
            Ok(())
        };
        verify()?;
        if item.dir {
            let original = item.measurement.as_ref().ok_or_else(changed)?;
            if &disk_usage(&path, &AtomicBool::new(false))? != original {
                return Err(changed());
            }
        }
        before_move()?;
        verify()?;
        move_item(&path)
    }

    fn move_selection(
        &self,
        ids: Vec<usize>,
        move_item: impl Fn(&Path) -> io::Result<()>,
    ) -> Vec<DeleteResultItem> {
        // Check again after review. Refresh during long cleanups without launching
        // a separate process for every single item.
        let mut usage = usage::check(self, &AtomicBool::new(false));
        let mut checked = Instant::now();
        ids.into_iter()
            .map(|index| {
                let item = &self.entries[index];
                let reason = |usage: &Result<usage::Usage, String>| match usage {
                    Ok(map) => map.get(&index).map(|owners| usage::reason(owners)),
                    Err(error) => Some(error.clone()),
                };
                let result = if let Some(note) = reason(&usage) {
                    Err(io::Error::other(note))
                } else {
                    self.trash(
                        item,
                        || {
                            if checked.elapsed() >= Duration::from_secs(4) {
                                usage = usage::check(self, &AtomicBool::new(false));
                                checked = Instant::now();
                                if let Some(note) = reason(&usage) {
                                    return Err(io::Error::other(note));
                                }
                            }
                            Ok(())
                        },
                        &move_item,
                    )
                };
                DeleteResultItem {
                    path: self.root.join(&item.path).display().to_string(),
                    success: result.is_ok(),
                    note: result.err().map(|e| e.to_string()),
                }
            })
            .collect()
    }
}

#[tauri::command]
pub async fn check_usage(state: State<'_, Cleaner>, id: String) -> Result<usage::Usage, String> {
    let (scan, cancel) = {
        let current = state.scan.lock().unwrap();
        let job = current
            .as_ref()
            .filter(|job| job.id == id)
            .ok_or("Scan expired. Scan again.")?;
        (
            job.completed.clone().ok_or("Scan is unavailable.")?,
            job.cancel.clone(),
        )
    };
    tauri::async_runtime::spawn_blocking(move || usage::check(&scan, &cancel))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn trash_items(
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
    tauri::async_runtime::spawn_blocking(move || scan.move_selection(item_ids, mac::trash))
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
            Options::folder(default_patterns(), None).unwrap(),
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
            scan.trash(
                entry,
                || Ok(()),
                |path| fs::rename(path, root.join(format!("trash-{}", entry.key.1))),
            )
            .unwrap();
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
            Options::folder(default_patterns(), None).unwrap(),
            &AtomicBool::new(false),
            |_| Ok(()),
        )
        .unwrap();
        fs::rename(root.join("a"), root.join("b")).unwrap();
        symlink(root.join("b"), root.join("a")).unwrap();
        assert!(scan
            .trash(
                &scan.entries[0],
                || Ok(()),
                |_| panic!("must reject symlink")
            )
            .is_err());
        assert!(root.join("b/build").exists());
        for path in ["a", "../", "/tmp", "b/../b", ""] {
            assert!(check_branch(root, Path::new(path)).is_err());
        }
        assert!(walk(
            root.into(),
            Scope::default(),
            Options::folder(default_patterns(), None).unwrap(),
            &AtomicBool::new(true),
            |_| Ok(())
        )
        .is_err());
        assert!(Options::folder(vec!["*".into()], None).is_err());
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
        assert_eq!(
            disk_usage(&dir, &AtomicBool::new(false)).unwrap().bytes,
            expected
        );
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
            Options::folder(default_patterns(), None).unwrap(),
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

#[cfg(test)]
mod merged_tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::time::SystemTime;

    #[test]
    fn mac_data_only_matches_once_and_suggests_only_old_caches_and_logs() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let home = root.join("Users/test");
        for dir in [
            "Library/Developer/Xcode/Archives/2026-12-21/Release.xcarchive/dist",
            "Library/Developer/Xcode/DerivedData/Demo/Build",
            "Library/Caches/com.example.editor",
            "Library/Logs",
            "Downloads",
            "project/ios/Pods/build",
            "project/android/app/build",
            "project/dist",
            "project/node_modules/react/dist",
            "project/.pytest_cache",
            "project/__pycache__",
            "project/.turbo/.git",
            "project/.git/dist",
            ".Trash/project/build",
            "Library/Mail/dist",
            "Downloads/Thing.app/dist",
            "Pictures/Album.photoslibrary/build",
            ".gradle/caches",
            ".ssh/build",
        ] {
            fs::create_dir_all(home.join(dir)).unwrap();
        }
        fs::create_dir_all(root.join("Volumes/External/repo/target")).unwrap();
        fs::write(root.join("Volumes/External/repo/Cargo.toml"), b"test").unwrap();
        fs::write(home.join("project/android/app/build.gradle.kts"), b"test").unwrap();
        fs::write(home.join("Downloads/large.bin"), vec![1u8; 1024 * 1024]).unwrap();
        fs::write(home.join("Downloads/small.bin"), b"no").unwrap();
        fs::write(home.join("Downloads/setup.dmg"), b"image").unwrap();
        fs::write(home.join("Library/Logs/old.log"), b"log").unwrap();
        fs::write(home.join("project/.pytest_cache/new"), b"fresh").unwrap();
        symlink(home.join("project"), home.join("alias")).unwrap();
        let old = SystemTime::now() - Duration::from_secs(45 * 86400);
        for path in [
            "Library/Logs/old.log",
            "project/__pycache__",
            "project/.turbo/.git",
            "project/.turbo",
            "project/.pytest_cache",
            "project/dist",
        ] {
            fs::File::open(home.join(path))
                .unwrap()
                .set_modified(old)
                .unwrap();
        }
        let plan = MacPlan {
            home,
            starts: vec!["Users/test".into(), "Volumes/External".into()],
        };
        let mut items = Vec::new();
        let scan = walk(
            root,
            Scope::default(),
            Options {
                mac: Some(plan),
                large_bytes: Some(128 * 1024),
                patterns: vec![],
            },
            &AtomicBool::new(false),
            |event| {
                match event {
                    Progress::Found { items: batch } => items.extend(batch),
                    Progress::Measured { sizes } => {
                        for (id, size, suggested) in sizes {
                            items[id].size = size;
                            items[id].suggested = suggested;
                        }
                    }
                    _ => {}
                }
                Ok(())
            },
        )
        .unwrap();
        for (suffix, category) in [
            ("Release.xcarchive", mac::ARCHIVES),
            ("DerivedData/Demo", "Xcode DerivedData"),
            ("com.example.editor", "App caches"),
            ("large.bin", "Large files"),
            ("setup.dmg", "Installers"),
            ("app/build", "Android & Gradle"),
            ("ios/Pods", "Dependencies"),
            ("project/dist", "Build outputs"),
            ("node_modules", "Dependencies"),
            ("repo/target", "Build outputs"),
            (".gradle/caches", mac::TOOL_CACHE),
            ("old.log", mac::LOGS),
            ("__pycache__", mac::TOOL_CACHE),
            (".pytest_cache", mac::TOOL_CACHE),
            (".turbo", mac::TOOL_CACHE),
        ] {
            let item = items
                .iter()
                .find(|i| i.path.ends_with(suffix))
                .unwrap_or_else(|| panic!("missing {suffix}"));
            assert_eq!(item.category, category);
            assert_eq!(item.suggested, matches!(suffix, "old.log" | "__pycache__"));
            assert!(item.size.is_some());
        }
        assert_eq!(scan.entries.len(), 15);
    }

    #[test]
    fn folder_large_files_obey_scope_and_modified_items_are_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for file in ["build/deeper/a", "keep/large", "movie"] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, vec![42u8; 32768]).unwrap();
        }
        let scan = walk(
            root.into(),
            Scope {
                excludes: vec!["keep".into()],
                ..Scope::default()
            },
            Options::folder(default_patterns(), Some(4096)).unwrap(),
            &AtomicBool::new(false),
            |_| Ok(()),
        )
        .unwrap();
        assert_eq!(scan.entries.len(), 2);
        fs::write(root.join("build/deeper/new"), b"changed").unwrap();
        fs::write(root.join("movie"), b"changed").unwrap();
        for entry in &scan.entries {
            assert!(scan
                .trash(entry, || Ok(()), |_| panic!("unexpected trash"))
                .is_err());
        }
    }

    #[test]
    fn storage_and_request_shapes() {
        let (free, capacity) = mac::startup_storage().unwrap();
        assert!(capacity > 0 && free <= capacity);
        let request =
            serde_json::from_str::<ScanRequest>(r#"{"mode":"mac","threshold":100,"volumes":true}"#)
                .unwrap();
        assert!(matches!(
            request,
            ScanRequest::Mac {
                volumes: true,
                threshold: 100
            }
        ));
        assert!(serde_json::from_str::<ScanRequest>(r#"{"mode":"folder","root":"/demo","scope":{"only":false,"includes":[],"excludes":[]},"threshold":null,"patterns":["dist"]}"#).is_ok());
    }
}
