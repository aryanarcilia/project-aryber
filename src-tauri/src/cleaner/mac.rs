// Mac scans start at data locations, never the read-only OS or a second APFS view of the same data.
use std::{
    ffi::{c_char, CStr, CString},
    fs, io,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

extern "C" {
    fn aryber_scan_volumes() -> *mut c_char;
    fn aryber_trash(path: *const c_char) -> *mut c_char;
    fn aryber_disk_settings() -> bool;
    fn aryber_free(value: *mut c_char);
}

// Swift transfers ownership of its strdup buffer, including on an error.
unsafe fn take_string(ptr: *mut c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let value = CStr::from_ptr(ptr).to_string_lossy().into_owned();
    aryber_free(ptr);
    Some(value)
}

pub(super) fn trash(path: &Path) -> io::Result<()> {
    let path = CString::new(path.as_os_str().as_bytes())?;
    match unsafe { take_string(aryber_trash(path.as_ptr())) } {
        None => Ok(()),
        Some(message) => Err(io::Error::other(message)),
    }
}

#[tauri::command]
pub fn open_disk_settings() -> Result<(), String> {
    if unsafe { aryber_disk_settings() } {
        Ok(())
    } else {
        Err("Open System Settings → Privacy & Security → Full Disk Access.".into())
    }
}

pub(super) struct MacPlan {
    pub home: PathBuf,
    pub starts: Vec<PathBuf>,
}

impl MacPlan {
    pub fn new(volumes: bool) -> Result<Self, String> {
        let home = std::env::home_dir()
            .ok_or("Home folder unavailable")?
            .canonicalize()
            .map_err(|e| e.to_string())?;
        let mut starts = vec![home.clone(), PathBuf::from("/Users/Shared")];
        // Include custom top-level data directories on the startup disk.
        for entry in fs::read_dir("/").map_err(|e| e.to_string())?.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.')
                || matches!(
                    &*name,
                    "Applications"
                        | "Library"
                        | "Network"
                        | "System"
                        | "Users"
                        | "Volumes"
                        | "bin"
                        | "cores"
                        | "dev"
                        | "etc"
                        | "home"
                        | "opt"
                        | "private"
                        | "sbin"
                        | "tmp"
                        | "usr"
                        | "var"
                )
            {
                continue;
            }
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                starts.push(entry.path());
            }
        }
        if volumes {
            let json =
                unsafe { take_string(aryber_scan_volumes()) }.ok_or("Cannot list local disks")?;
            let disks: Vec<PathBuf> = serde_json::from_str(&json).map_err(|e| e.to_string())?;
            for disk in disks {
                if disk.parent() == Some(Path::new("/Volumes"))
                    && !disk.is_symlink()
                    && !disk.join("Backups.backupdb").exists()
                    && !disk.join(".com.apple.timemachine.donotpresent").exists()
                {
                    starts.push(disk);
                }
            }
        }
        starts.sort();
        let mut roots: Vec<PathBuf> = Vec::new();
        for dir in starts {
            if dir != Path::new("/") && !roots.iter().any(|p| dir.starts_with(p)) {
                roots.push(dir);
            }
        }
        let starts = roots
            .iter()
            .map(|p| p.strip_prefix("/").unwrap().to_owned())
            .collect();
        Ok(Self { home, starts })
    }

    pub fn skip(&self, dir: &Path, name: &str) -> bool {
        if matches!(
            name,
            ".git"
                | ".hg"
                | ".svn"
                | ".Trash"
                | ".Trashes"
                | ".Spotlight-V100"
                | ".fseventsd"
                | ".DocumentRevisions-V100"
                | ".TemporaryItems"
                | "Backups.backupdb"
                | ".ssh"
                | ".gnupg"
                | ".aws"
                | ".kube"
                | ".rustup"
                | ".nvm"
                | ".vscode"
                | "System Volume Information"
                | "$RECYCLE.BIN"
        ) {
            return true;
        }
        if let Some((_, ext)) = name.rsplit_once('.') {
            if matches!(
                ext.to_ascii_lowercase().as_str(),
                "app"
                    | "bundle"
                    | "framework"
                    | "plugin"
                    | "photoslibrary"
                    | "photolibrary"
                    | "musiclibrary"
                    | "imovielibrary"
                    | "fcpbundle"
                    | "sparsebundle"
                    | "backupbundle"
                    | "backup"
                    | "pvm"
                    | "vmwarevm"
                    | "utm"
                    | "xcodeproj"
                    | "xcworkspace"
                    | "keychain-db"
                    | "kext"
            ) {
                return true;
            }
        }
        if dir.parent() == Some(Path::new("/Volumes"))
            && matches!(
                name,
                "Applications"
                    | "Library"
                    | "System"
                    | "private"
                    | "usr"
                    | "Volumes"
                    | "Users"
                    | "bin"
                    | "sbin"
                    | "dev"
            )
        {
            return true;
        }
        match dir.strip_prefix(&self.home).ok().and_then(Path::to_str) {
            Some("Library") => !matches!(name, "Caches" | "Developer" | "Logs"),
            Some("Library/Developer") => name != "Xcode",
            Some("Library/Developer/Xcode") => !matches!(name, "Archives" | "DerivedData"),
            Some(".gradle") => name != "caches",
            Some(".npm") => name != "_cacache",
            Some(".cargo") => name != "registry",
            Some(".cargo/registry") => name != "cache",
            Some(".android") => name != "cache",
            Some("") => matches!(name, "Applications" | ".docker" | ".config" | ".local"),
            _ => false,
        }
    }

    pub fn classify(
        &self,
        dir: &Path,
        name: &str,
        is_dir: bool,
        large: bool,
    ) -> Option<&'static str> {
        let parent = dir.strip_prefix(&self.home).ok().and_then(Path::to_str);
        if is_dir {
            if name.ends_with(".xcarchive") {
                return Some(ARCHIVES);
            }
            match (parent, name) {
                (Some("Library/Developer/Xcode/DerivedData"), _) => {
                    return Some("Xcode DerivedData")
                }
                (Some("Library/Caches"), _) | (Some(".cache"), _) => return Some("App caches"),
                (Some(".gradle"), "caches")
                | (Some(".npm"), "_cacache")
                | (Some(".android" | ".cargo/registry"), "cache") => return Some(TOOL_CACHE),
                (Some(""), ".gradle" | ".cache" | ".npm" | ".android" | ".cargo") => return None,
                _ => {}
            }
            match name {
                "Pods" | "node_modules" => Some("Dependencies"),
                "vendor" if dir.join("composer.json").is_file() || dir.join("go.mod").is_file() => {
                    Some("Dependencies")
                }
                "target" if dir.join("Cargo.toml").is_file() || dir.join("pom.xml").is_file() => {
                    Some("Build outputs")
                }
                "build"
                    if dir.join("build.gradle").is_file()
                        || dir.join("build.gradle.kts").is_file() =>
                {
                    Some("Android & Gradle")
                }
                "dist" | "build" | ".next" | ".nuxt" | ".output" | ".dart_tool" | ".cxx" => {
                    Some("Build outputs")
                }
                ".build" if dir.join("Package.swift").is_file() => Some("Build outputs"),
                "__pycache__" | ".pytest_cache" | ".parcel-cache" | ".turbo" | ".ruff_cache"
                | ".mypy_cache" => Some(TOOL_CACHE),
                ".gradle" | ".cache" => Some("Project caches"),
                _ => None,
            }
        } else {
            let ext = name
                .rsplit_once('.')
                .map(|(_, ext)| ext.to_ascii_lowercase());
            if parent == Some("Downloads")
                && matches!(ext.as_deref(), Some("dmg" | "pkg" | "xip" | "iso"))
            {
                return Some("Installers");
            }
            if dir
                .strip_prefix(&self.home)
                .is_ok_and(|p| p.starts_with("Library/Logs"))
                && matches!(ext.as_deref(), Some("log" | "ips" | "crash"))
            {
                return Some(LOGS);
            }
            if matches!(ext.as_deref(), Some("tmp" | "log" | "temp")) {
                return Some("Temporary & logs");
            }
            large.then_some("Large files")
        }
    }
}

pub(super) const TOOL_CACHE: &str = "Tool caches";
pub(super) const LOGS: &str = "Diagnostic logs";
pub(super) const ARCHIVES: &str = "Xcode archives";

#[tauri::command]
pub fn startup_storage() -> Result<(u64, u64), String> {
    let disk = rustix::fs::statvfs("/").map_err(|e| e.to_string())?;
    Ok((disk.f_bavail * disk.f_frsize, disk.f_blocks * disk.f_frsize))
}
