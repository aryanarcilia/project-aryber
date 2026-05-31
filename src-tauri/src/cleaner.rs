use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};

// ── Public types (serialised over IPC) ───────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct FoundItem {
    pub path: String,
    pub relative_path: String,
    pub item_type: String, // "dir" | "file"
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

// ── Recursive scan ────────────────────────────────────────────────────────

fn scan_recursive(
    current: &Path,
    root: &Path,
    patterns: &[String],
    found: &mut Vec<PathBuf>,
) {
    let entries = match std::fs::read_dir(current) {
        Ok(e) => e,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let entry_path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();

        // Symlinks: never follow for deletion safety
        if entry_path.is_symlink() {
            continue;
        }

        let is_match = patterns.iter().any(|p| matches_pattern(&name_str, p));

        if is_match {
            found.push(entry_path.clone());
            // Don't recurse into a matched directory (avoids sub-matches)
            continue;
        }

        if entry_path.is_dir() {
            let is_prune = PRUNE_DIRS.iter().any(|&p| name_str == p);
            if !is_prune {
                scan_recursive(&entry_path, root, patterns, found);
            }
        }
    }
}

// ── Tauri commands ────────────────────────────────────────────────────────

/// Scan a directory for matching patterns. Found items are streamed via
/// the `cleaner:found` event. `cleaner:complete` fires when the scan ends.
#[tauri::command]
pub async fn scan_directory(
    app: AppHandle,
    path: String,
    patterns: Vec<String>,
) -> Result<(), String> {
    let target = PathBuf::from(&path);
    if !target.is_dir() {
        return Err(format!("Not a directory: {}", path));
    }

    let mut found: Vec<PathBuf> = Vec::new();
    scan_recursive(&target, &target, &patterns, &mut found);

    // Deduplicate and sort for stable ordering
    found.sort();
    found.dedup();

    let count = found.len();

    for item_path in &found {
        // Skip items that no longer exist (race condition during scan)
        if !item_path.exists() {
            continue;
        }
        let relative = item_path
            .strip_prefix(&target)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| item_path.to_string_lossy().to_string());

        let item_type = if item_path.is_dir() { "dir" } else { "file" };

        let item = FoundItem {
            path: item_path.to_string_lossy().to_string(),
            relative_path: relative,
            item_type: item_type.to_string(),
        };

        app.emit("cleaner:found", &item).ok();
    }

    app.emit("cleaner:complete", count).ok();
    Ok(())
}

/// Returns the human-readable disk size of a single path (e.g. "245M", "8K").
/// Uses `du -sh` on macOS/Linux.
#[tauri::command]
pub async fn get_item_size(path: String) -> String {
    let output = std::process::Command::new("du")
        .args(["-sh", &path])
        .output();

    match output {
        Ok(o) => {
            let stdout = String::from_utf8_lossy(&o.stdout);
            stdout
                .split_whitespace()
                .next()
                .unwrap_or("?")
                .to_string()
        }
        Err(_) => "?".to_string(),
    }
}

/// Deletes each path (file or directory). Returns a result per path.
#[tauri::command]
pub async fn delete_items(paths: Vec<String>) -> Vec<DeleteResultItem> {
    paths
        .iter()
        .map(|path| {
            let p = Path::new(path);

            // Safety: refuse symlinks
            if p.is_symlink() {
                return DeleteResultItem {
                    path: path.clone(),
                    success: false,
                    note: Some("Symlinks are not deleted for safety.".into()),
                };
            }

            if !p.exists() {
                return DeleteResultItem {
                    path: path.clone(),
                    success: true,
                    note: Some("Already removed".into()),
                };
            }

            let result = if p.is_dir() {
                std::fs::remove_dir_all(p)
            } else {
                std::fs::remove_file(p)
            };

            match result {
                Ok(_) => DeleteResultItem {
                    path: path.clone(),
                    success: true,
                    note: None,
                },
                Err(e) => DeleteResultItem {
                    path: path.clone(),
                    success: false,
                    note: Some(e.to_string()),
                },
            }
        })
        .collect()
}

/// Returns the default scan patterns.
#[tauri::command]
pub fn get_default_patterns() -> Vec<String> {
    default_patterns()
}
