# 🧹 StorageTool

A cross-platform desktop app (macOS) for managing disk space and inspecting file metadata. Built with **Tauri + React + TypeScript**.
Also ships a standalone Bash CLI toolkit for headless/scripted workflows.

---

## Overview

| Tool | Type | Description |
|---|---|---|
| **Cleaner** (GUI) | Desktop app tab | Scan a directory for junk, review results, and bulk-delete |
| **Inspector** (GUI) | Desktop app tab | Drop media/document files to read and strip embedded metadata |
| `cleanup.sh` | Bash CLI | Interactive TUI for the same scan-and-delete workflow |
| `calc-size.sh` | Bash CLI | Quick folder-size summary, sorted largest-first |

---

## GUI — Desktop App

### Requirements

- macOS (Apple Silicon or Intel)
- Node.js ≥ 18 & Yarn
- Rust + Tauri CLI (`cargo install tauri-cli`)

### Run locally

```bash
yarn install
yarn tauri dev
```

### Build

```bash
yarn tauri build
```

---

## GUI — Cleaner Tab

Scan a folder for common junk (build artifacts, caches, IDE files, logs, etc.), review the results with live size loading, and permanently delete everything in one click.

### Workflow

1. **Pick directory** — click the directory bar to open a native folder picker
2. **Edit patterns** — add/remove scan patterns before scanning (persistent across sessions)
3. **Scan** — click **Scan**; results stream in live as they are found
4. **Review** — results appear in a sortable table with async disk sizes loading in the background
5. **Select** — check/uncheck individual rows, or use **Select all** / **Clear**
6. **Delete** — click **Delete N items** → confirm in the modal → items are permanently removed

### Scan Patterns (defaults)

| Pattern | Targets |
|---|---|
| `node_modules` | JS/Node.js dependencies |
| `.DS_Store` | macOS metadata files |
| `build/`, `dist/` | Build output directories |
| `.cache/` | General cache directories |
| `.gradle/` | Android / Gradle build cache |
| `.dart_tool/` | Flutter/Dart tool directory |
| `__pycache__/` | Python bytecode cache |
| `.pytest_cache/` | Python test cache |
| `.next/` | Next.js build output |
| `.nuxt/` | Nuxt.js build output |
| `.parcel-cache/` | Parcel bundler cache |
| `vendor/` | PHP / Go dependencies |
| `Pods/` | iOS CocoaPods dependencies |
| `.idea/` | JetBrains IDE settings |
| `.flutter-plugins` | Flutter plugin files |
| `*.log` | Log files |
| `*.tmp` | Temporary files |

Patterns are fully editable in the UI. Changes are saved per session.

### Results Table — Sorting

The results table supports sorting by any column. Sorting can be changed in two ways:

**Sort toolbar** (strip above the table):
- **Dropdown** — quick-sort presets:
  - `Size ↓ (largest)` — largest items first (most useful for cleanup decisions)
  - `Size ↑ (smallest)` — smallest items first
  - `Path A→Z` / `Path Z→A` — alphabetical by relative path
  - `Type` — directories before files
- **Asc ↑ / Desc ↓ buttons** — flip the current sort direction

**Column headers** — click any column header (Type, Path, Size) to sort by that column; click again to reverse. The active sort column is always indicated by an arrow.

> Items whose size is still loading sort to the bottom until their size is known.

### Storage Summary Bar

A summary strip is displayed between the toolbar and the results table whenever a scan has produced results:

| Field | Description |
|---|---|
| **Total found** | Sum of all discovered item sizes (items still loading are excluded) |
| **Selected to delete** | Sum of sizes for currently checked items only |
| **+N loading…** | Shown when N items are still awaiting their `du` size result |

The "Selected to delete" value turns **red** as soon as any items are selected.

---

## GUI — Inspector Tab

Drop one or more media or document files to read all embedded metadata fields and selectively remove them.

### Supported file types

Any file type supported by the underlying `exiftool`-compatible Rust backend (common: JPEG, PNG, MP4, MOV, PDF, etc.).

### Workflow

1. **Drop files** — drag files onto the drop zone, or click to open a file picker
   - Up to **N files per batch** (configurable; default enforced with a warning toast)
   - Duplicate paths are silently skipped with an info toast
2. **Browse** — click files in the left sidebar to switch the active file
3. **Review metadata** — fields are grouped by category (e.g., EXIF, IPTC, XMP, File)
   - `removable` fields are shown with checkboxes
   - Non-removable / system fields are shown read-only
4. **Select fields to remove** — click individual checkboxes, or use **Select all** / **Clear** in the toolbar; clicking a category header toggles all removable fields in that category
5. **Remove** — choose **Overwrite** (replace original) or **Save copy** (write a new file alongside the original)
6. **Verify** — the app automatically reloads the saved file so you can confirm fields were removed

### Toolbar actions

| Action | Description |
|---|---|
| Select all | Mark all removable fields in the active file |
| Clear | Deselect all fields |
| Refresh | Re-read metadata from disk for the active file |
| Remove (overwrite) | Strip selected fields and overwrite the original file |
| Remove (save copy) | Strip selected fields and save as a new file |

---

## CLI — `cleanup.sh`

Interactive terminal TUI for the same scan-and-delete workflow, with no GUI dependencies.

### Usage

```bash
# Scan current directory
./cleanup.sh

# Scan a specific directory
./cleanup.sh ~/Projects
./cleanup.sh /Volumes/PLExt/Projects
```

### Controls

| Key | Action |
|---|---|
| `↑` / `↓` | Move cursor up / down |
| `j` / `k` | Move cursor down / up (vim-style) |
| `Space` | Toggle select / deselect (auto-advances cursor) |
| `A` | Select all items |
| `D` | Deselect all items |
| `Enter` | Delete selected items (asks for confirmation) |
| `R` | Re-scan the directory |
| `Q` or `Esc` | Quit |

### How it works

1. **Phase 1 — Find**: Scans for all matching patterns with a live spinner
2. **Phase 2 — Size**: Calculates disk size of each found item with a progress bar
3. **Select**: Use arrow keys + Space to mark items for deletion
4. **Delete**: Press `Enter` → confirm with `y` → items are removed

> `node_modules` and `.git` directories are never searched *inside* — only top-level instances are listed to avoid duplicate entries.

### Example output

```
  Storage Cleanup  |  /Users/me/Projects
  ↑↓ move   (space) select   (a) all   (d) none   (enter) delete   (r) rescan   (q) quit
────────────────────────────────────────────────────────────────────────────────────
   [*]  DIR  node_modules    my-app              245MB
 > [ ]  DIR  node_modules    another-app          89MB
   [*]  DIR  build           web-project          12MB
   [ ] FILE  .DS_Store       docs                  8KB
────────────────────────────────────────────────────────────────────────────────────
  Selected: 2 / 4 items
```

---

## CLI — `calc-size.sh`

Quickly shows the size of every subfolder in a directory, sorted largest to smallest.

### Usage

```bash
./calc-size.sh
./calc-size.sh ~/Projects
```

### Example output

```
Folder sizes in: /Users/me/Projects
==================================================
2.1G       my-app
845M       another-app
120M       web-project
--------------------------------------------------
Total: 3.1G
```

---

## Architecture (GUI)

```
src/
├── pages/
│   ├── CleanerPage.tsx       # Cleaner tab — scan, select, delete
│   └── InspectorPage.tsx     # Inspector tab — metadata read & strip
├── components/
│   ├── organisms/
│   │   ├── ScanResultsList   # Sortable virtual table + sort toolbar
│   │   ├── ActionToolbar     # Inspector toolbar (select/remove actions)
│   │   ├── DropZone          # File drop target for Inspector
│   │   ├── FileList          # Inspector sidebar file list
│   │   └── MetadataPanel     # Categorised metadata field viewer
│   ├── molecules/
│   │   ├── PatternEditor     # Editable scan-pattern tag list
│   │   ├── CategoryGroup     # Metadata field group with toggle header
│   │   └── FieldRow          # Single metadata field row with checkbox
│   └── atoms/                # Low-level reusable UI primitives
├── utils/
│   └── size.ts               # parseSize (du string → bytes), formatBytes
├── hooks/
│   └── useAppConfig.ts       # Feature flags / runtime config
└── types/
    └── index.ts              # Shared TypeScript types
src-tauri/                    # Rust backend (Tauri commands)
scripts/
├── cleanup.sh
└── calc-size.sh
```

---

## Compatibility

| Layer | Requirement |
|---|---|
| macOS | 12 Monterey or later |
| Bash scripts | bash 3.2+ (macOS default) — no `declare -A`, no `mapfile` |
| Node.js | ≥ 18 |
| Rust | stable (latest) |
