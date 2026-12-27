# Concept

## What Aryber is

**Aryber** is a macOS desktop application (Tauri 2 + React 19, Rust backend) that bundles small file tools. It currently ships two features, shown in the sidebar as **File Metadata Inspector** and **Project Cleaner**:

### 1. File Metadata Inspector

Lets users:

1. Load up to 10 files at once (images, video, PDF, or Office documents)
2. See all hidden metadata embedded in each file, grouped by category
3. Select individual fields to remove per file
4. Save a cleaned copy (`<name>_cleaned.<ext>`) or overwrite the original

### 2. Project Cleaner (storage cleanup)

Lets users:

1. Pick a root directory to scan
2. Define patterns (e.g. `node_modules`, `build`, `.cache`) to search for
3. See all matching files and folders, with disk sizes filling in as `du` finishes for each one
4. Sort and select which items to delete (everything found starts selected)
5. Permanently delete selected items with a confirmation step

---

## Why it exists

**Inspector** — Files carry hidden data that users often do not know about:
- Photos contain GPS coordinates, camera model, shooting time (EXIF), color profile
- PDFs reveal the author's name, company, software used, creation date
- Videos embed creation timestamps, title tags, encoder info
- Office documents expose author, revision count, manager name, company

**Cleaner** — Developer machines accumulate gigabytes of build artifacts, caches and dependency directories:
- `node_modules` directories from abandoned JS projects
- `build/`, `dist/`, `.cache/`, `.gradle/`, `__pycache__/`, `.next/`, `Pods/`, etc.
- Identifying and removing these manually is tedious

Aryber gives users full visibility and control — entirely locally, no cloud, no network.

---

## Core user flows

### Inspector
```
Drop files (up to 10) → Select file from list → View metadata by category → Check fields to remove → Delete Props → choose "Create new file" or "Override original" → auto-reload to verify
```

### Cleaner
```
Pick directory → Edit patterns → Scan → Review results (sort/select) → Delete → Confirm → Summary (Rescan / Close)
```

---

## User mental model

### Inspector
- Every file has **fields** (key-value pairs) grouped into **categories**
- Fields are either **removable** (checkbox) or **locked** (structural, e.g. page count, duration)
- The user selects fields per file, then chooses: save a new cleaned file OR overwrite the original
- For images, EXIF is one binary block: removing any EXIF field removes all of them (the UI warns about this)
- After saving, the app reloads the output file so the user can verify removal
- Duplicate files dropped are skipped (deduplication by path) with an info toast

### Cleaner
- A **scan** finds all filesystem entries matching configured patterns (exact name, or `*suffix`)
- The Rust walk completes first, then all matches are emitted to the UI as events
- Each found item gets its disk size asynchronously via `du -sh` (up to 6 concurrent)
- Results appear in a **virtual table** (handles thousands of rows)
- The user can **sort** by Type, Path, or Size (ascending/descending) at any time
- A **storage summary bar** shows total found vs. selected-to-delete in real time
- Deletion is permanent (no Trash) — a confirmation modal is required
- Symlinks are never matched, followed or deleted

---

## Subscription model (future)

The app is designed to support a server-side subscription check. Feature limits (e.g. max files per batch) are gated by `SubscriptionTier` (`free` / `pro` / `team`). The `useAppConfig` hook is the single extension point — swap the `localStorage` stub for an API call when the server is ready.

---

## Scope boundaries

- Inspector reads and removes metadata only —  video frames, or document text
- Cleaner deletes whole files/directories — it does **not** modify file contents
- No network access in current version — everything runs locally (Check SynthID only opens the user's browser; the app uploads nothing)
- Inspector multi-file: up to 10 per batch on free tier
- WebM/MKV: metadata is read but removal is not yet supported (requires full EBML rewrite)
- HEIC: EXIF, C2PA provenance and XMP are read; removal is not supported yet
- Platform: macOS is the target (Cleaner sizes use `du`); builds for Intel, Apple Silicon and universal
