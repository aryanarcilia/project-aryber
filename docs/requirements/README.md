# Aryber — User Guide

A macOS desktop app for inspecting and stripping file metadata, and for cleaning build artifacts and caches out of project folders. Built with **Tauri 2 + React + TypeScript**; everything runs locally.
It also ships a Bash TUI (`scripts/cleanup.sh`) for doing the cleanup from a terminal.

---

## Overview

| Tool | Type | Description |
|---|---|---|
| **File Metadata Inspector** | Desktop app page | Drop media/document files to read and strip embedded metadata |
| **Project Cleaner** | Desktop app page | Scan a directory for junk, review results with sizes, bulk-delete |
| `scripts/cleanup.sh` | Bash CLI | Interactive terminal UI for the same scan-and-delete workflow |

---

## Desktop app

### Requirements

- macOS 10.15 or later (Intel or Apple Silicon)
- Xcode Command Line Tools (`xcode-select --install`)
- Rust stable ≥ 1.77.2 (`rustup`)
- Node.js ≥ 20.19 and Yarn 1.x

The Tauri CLI comes from `node_modules` (`@tauri-apps/cli`); no global install needed.

### Run locally

```bash
yarn install
yarn mac:dev
```

### Build

```bash
yarn mac:build              # .app + .dmg for this Mac → src-tauri/target/release/bundle/
yarn mac:build:app          # .app only
yarn mac:setup              # once: add Intel + Apple Silicon Rust targets
yarn mac:build:universal    # one binary for Intel + Apple Silicon
yarn mac:build:intel        # Intel only
yarn mac:build:arm          # Apple Silicon only
```

Builds are ad-hoc signed. On a different Mac, open it the first time with right-click → **Open** (or `xattr -dr com.apple.quarantine Aryber.app`).

### Navigation

The left sidebar lists the two pages. The button at the bottom collapses it to icons only. The Inspector is shown at launch. Switching pages resets the other page.

---

## File Metadata Inspector

Drop one or more files to see every metadata field they carry, then strip the ones you choose.

### Supported files

Format is detected from the file's content (magic bytes), not its name.

| Type | Extensions | What you can see | What you can remove |
|---|---|---|---|
| Images | jpg, jpeg, png, webp | All EXIF tags (camera, GPS, dates, exposure…); JPEG segments (JFIF, EXIF/XMP, ICC, IPTC, Adobe, comment) | EXIF (all-or-nothing), JPEG IPTC and comment segments |
| HEIC | heic, heif | Detected only, no fields yet | — |
| PDF | pdf | Every Info entry (Author, Creator, Producer, Title, dates…), plus PDF version and page count (read-only) | Any Info entry |
| Video | mp4, mov, m4v | Duration, creation / modification time, Title / Year / Summary tags, tracks | Creation/modification time, tags |
| Video | webm, mkv | Duration, title, date, muxing/writing app, tracks | Not supported yet |
| Office | docx, xlsx, pptx (+ docm, xlsm, pptm) | Creator, last modified by, revision, dates, title, subject, keywords, company, manager, app version, page/word counts | Core properties, Application, Company, Manager |

If a file's content doesn't match its extension, an **Extension Mismatch** warning appears at the top of the list.

### Workflow

1. **Add files**: drag files onto the window, or click the drop zone to pick them
   - Up to **10 files** in total (free tier). Over the limit you get a warning and only the files that fit are added.
   - Files already in the list are skipped with an info message
2. **Pick a file** in the left list. Icons: spinner = loading, red ! = error, green ✓ = ready, plus a blue badge with the number of fields you've selected.
3. **Review metadata**: fields are grouped by category
   - ☑ removable fields have a checkbox
   - 🔒 locked fields (duration, page count, etc.) can't be removed
   - Click a category header to select or deselect every removable field in it
   - Values can be copied
4. **Select fields**: tick them individually, or use **Select all** / **Clear**
5. **Delete Props**: opens a dialog asking how to save
   - **Create new file** (default): writes `filename_cleaned.ext` next to the original
   - **Override original file**: rewrites the source file. This can't be undone.
6. **Verify**: the app reloads the saved file so you can see the fields are gone

> **Images:** EXIF is stored as one block. Removing *any* EXIF field removes *all* of them (camera, GPS, date taken…). The dialog warns you about this. Image pixels are never changed.

### Toolbar

| Control | Description |
|---|---|
| N / M selected | Fields selected vs. removable fields |
| Select all | Select every removable field in the active file |
| Clear | Deselect everything |
| Refetch | Re-read the file from disk |
| Delete Props | Open the save dialog (needs at least one field selected) |

The × on a file row only removes it from the list. The file on disk is untouched.

---

## Project Cleaner

Scan a folder for common junk (build output, dependency folders, caches, IDE files, logs), check the sizes, and delete what you don't need.

### Workflow

1. **Pick directory**: click the directory bar to open a folder picker
2. **Edit patterns**: remove a chip with ×, or click **+** and type a name (`.cache`) or a suffix pattern (`*.log`). Changes last until you restart the app or switch pages.
3. **Scan**: results appear once the folder walk finishes. Sizes then load in the background, up to 6 at a time.
4. **Review**: everything found starts **selected**. Uncheck what you want to keep, or use **Select all** / **Clear**.
5. **Delete N items** → confirm **Delete permanently**
6. **Summary**: shows how many items were deleted and any failures with the reason. **Rescan** runs the same scan again; **Close** resets.

> **Deletion is permanent**: items don't go to the Trash.

### How matching works

- A plain pattern matches files or folders with exactly that name (`node_modules`, `.DS_Store`)
- A `*` pattern matches names ending with the rest (`*.log` → `server.log`)
- Once a folder matches, nothing inside it is listed separately
- Unmatched `node_modules` and `.git` folders are skipped, never searched inside
- Symbolic links are ignored and never deleted

### Default patterns

| Pattern | Targets |
|---|---|
| `node_modules` | JS/Node.js dependencies |
| `.DS_Store` | macOS Finder metadata |
| `build`, `dist` | Build output |
| `.cache` | General caches |
| `.gradle` | Android / Gradle build cache |
| `.dart_tool` | Flutter/Dart tool directory |
| `__pycache__`, `.pytest_cache` | Python caches |
| `.next`, `.nuxt` | Next.js / Nuxt build output |
| `.parcel-cache` | Parcel bundler cache |
| `vendor` | PHP / Go dependencies |
| `Pods` | iOS CocoaPods dependencies |
| `.idea` | JetBrains IDE settings |
| `.flutter-plugins`, `.flutter-plugins-dependencies` | Flutter plugin files |
| `*.log`, `*.tmp` | Log and temporary files |

### Sorting

**Sort toolbar** (above the table):
- **Sort by** dropdown presets: `Size ↓ (largest)`, `Size ↑ (smallest)`, `Path A→Z`, `Path Z→A`, `Type`. It shows "Custom" if you've picked something else via the headers.
- **↑ / ↓ buttons** switch the current column between ascending and descending

**Column headers**: click Type, Path or Size to sort by it; click again to reverse.

The default sort is Path A→Z. Items whose size is still loading go to the bottom when sorting largest-first and to the top when sorting smallest-first.

### Storage summary

Shown above the table whenever there are results:

| Field | Description |
|---|---|
| **Total found** | Sum of all sizes known so far |
| **Selected to delete** | Sum of sizes of checked items, red when above zero |
| **+N loading…** | Items still waiting for their size (or whose size couldn't be read) |

---

## CLI — `scripts/cleanup.sh`

The same scan-and-delete workflow in the terminal, no GUI required. Uses the same default patterns.

### Usage

```bash
./scripts/cleanup.sh              # current directory
./scripts/cleanup.sh ~/Projects   # a specific directory
```

### Controls

| Key | Action |
|---|---|
| `↑` / `↓` or `k` / `j` | Move cursor |
| `PgUp` / `PgDn`, `Home` / `End` | Jump |
| `Space` | Toggle selection (cursor moves down) |
| `a` | Select all |
| `d` | Deselect all |
| `Enter` | Delete selected (asks `y/N`) |
| `r` | Rescan |
| `q` or `Esc` | Quit |

### How it works

1. **Find**: searches each pattern with a spinner (never inside `node_modules` / `.git`)
2. **Size**: runs `du -sh` on each match with a progress bar
3. **Select** with the keys above
4. **Delete**: `Enter` → `y`. Each item reports `[OK]`, `[!!]` (permission denied, try sudo) or `[--]` (already gone), then the directory is rescanned.

### Example

```
  Storage Cleanup  |  /Users/me/Projects
  ↑↓ move   (space) select   (a) all   (d) none   (enter) delete   (r) rescan   (q) quit
────────────────────────────────────────────────────────────────────────────────────
   [*]  DIR  my-app/node_modules                                   245M
 > [ ]  DIR  another-app/node_modules                               89M
   [*]  DIR  web-project/build                                      12M
   [ ] FILE  docs/.DS_Store                                        8.0K
────────────────────────────────────────────────────────────────────────────────────
  Selected: 2 / 4 items
```

---

## Architecture (summary)

```
src/
├── pages/          InspectorPage.tsx, CleanerPage.tsx
├── components/
│   ├── organisms/  DropZone, FileList, MetadataPanel, ActionToolbar, ScanResultsList
│   ├── molecules/  FieldRow, CategoryGroup, PatternEditor
│   └── atoms/      CategoryBadge, FileTypeBadge
├── config/         Subscription tiers + feature flags
├── hooks/          useAppConfig
├── utils/          size.ts (parseSize, formatBytes)
└── types/          Shared TypeScript types
src-tauri/src/
├── lib.rs          Tauri builder + command registration
├── cleaner.rs      scan_directory, get_item_size, delete_items, get_default_patterns
├── limits.rs       Per-format size limits
└── metadata/       image, pdf, video, office readers/removers + format detection
scripts/cleanup.sh  Bash TUI
```

Full developer reference: [docs/ai/technical.md](../ai/technical.md).

---

## Compatibility

| Layer | Requirement |
|---|---|
| macOS | 10.15 Catalina or later; Intel and Apple Silicon (universal build available) |
| Bash script | bash 3.2+ (macOS default): no `declare -A`, no `mapfile` |
| Node.js | ≥ 20.19 |
| Rust | stable ≥ 1.77.2 |
| Tauri | 2.12 (stable) |
