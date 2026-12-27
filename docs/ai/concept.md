# Concept

## What Aryber is

**Aryber** is a macOS desktop application (Tauri 2 + React 19, Rust backend) that bundles small file tools. It currently ships two features, shown in the sidebar as **File Metadata Inspector** and **Cleaner**:

### 1. File Metadata Inspector

Lets users:

1. Load up to 10 files at once (images, video, PDF, or Office documents)
2. See all hidden metadata embedded in each file, grouped by category
3. Select individual fields to remove per file
4. Save a cleaned copy (`<name>_cleaned.<ext>`) or overwrite the original

### 2. Cleaner (storage cleanup)

From Overview, scan Mac data locations or a project folder with custom patterns and scope. Review results in a searchable list and size map, then confirm a move to Trash.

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
Mac or project scan → Filter and select → Review → Move to Trash → Summary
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
- Both modes stream batches and allocated sizes from Rust into one sortable list and interactive size map.
- Only older tool caches and diagnostic logs can start selected in Mac scans. Project scans start unchecked.
- Review includes selections outside active filters. A confirmed selection uses snapshot IDs and moves to macOS Trash.

---

## Subscription model (future)

The app is designed to support a server-side subscription check. Feature limits (e.g. max files per batch) are gated by `SubscriptionTier` (`free` / `pro` / `team`). The `useAppConfig` hook is the single extension point — swap the `localStorage` stub for an API call when the server is ready.

---

## Scope boundaries

- Inspector reads and removes metadata only —  video frames, or document text
- Cleaner moves whole files/directories to Trash — it does **not** modify file contents
- No network access in current version — everything runs locally (Check SynthID only opens the user's browser; the app uploads nothing)
- Inspector multi-file: up to 10 per batch on free tier
- WebM/MKV: metadata is read but removal is not yet supported (requires full EBML rewrite)
- HEIC: EXIF, C2PA provenance and XMP are read; removal is not supported yet
- Platform: macOS is the target (Cleaner uses macOS Trash); builds for Intel, Apple Silicon and universal
