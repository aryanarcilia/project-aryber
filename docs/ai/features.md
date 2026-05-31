# Features

---

## Inspector — File loading

| Method | How it works |
|---|---|
| Drag & drop | `getCurrentWebview().onDragDropEvent()` — Tauri gives real OS paths. Listener registered once via `useRef` pattern to avoid duplicate-fire bug. |
| File picker | `@tauri-apps/plugin-dialog` open dialog, no extension filter (format detected by magic bytes) |

- **Multi-file**: up to `maxFilesPerBatch` files per session (default: 10 for free tier)
- **Deduplication**: paths already in the list are silently skipped with an info toast
- **Parallel loading**: all dropped files load their metadata concurrently
- **No extension filter**: any file accepted; format detected by magic bytes in Rust

---

## Inspector — Format detection

Detection is done by reading the first 12 bytes of the file (magic bytes), not the extension. Extension is only used as a fallback for truly unknown formats.

| Format | Magic bytes |
|---|---|
| JPEG | `FF D8 FF` |
| PNG | `89 50 4E 47 0D 0A 1A 0A` |
| WebP | `RIFF....WEBP` |
| PDF | `%PDF` |
| Office (ZIP) | `PK\x03\x04` |
| WebM / MKV | `1A 45 DF A3` (EBML) |
| MP4 / MOV | `????ftyp` (ISOM box) |
| HEIC | `????ftyp` + brand `heic`/`heis`/`mif1` |

If extension and magic bytes disagree, an `Extension Mismatch` warning field is shown (removable: false).

---

## Inspector — File size limits (per format)

Defined in `src-tauri/src/limits.rs`. Change values there to adjust.

| Format | Limit | Reason |
|---|---|---|
| Images (JPEG/PNG/WebP/HEIC) | 2 GB | Entire file read into memory |
| PDF | 2 GB | lopdf loads full object table |
| MP4 / MOV | No limit (`u64::MAX`) | Only box headers read — frames never loaded |
| WebM / MKV | 50 GB | matroska streams but may buffer |
| Office (DOCX/XLSX/PPTX) | 2 GB | ZIP central directory loaded |

---

## Inspector — Metadata reading (per format)

### Images (JPG, PNG, WebP, HEIC)
- Rust crates: `kamadak-exif` (EXIF fields), `img-parts` (segment enumeration)
- Categories: `EXIF/0` (image IFD), `EXIF/1` (EXIF IFD), `EXIF/2` (GPS IFD), `Segment` (JPEG APP markers)
- Fields: camera make/model, GPS lat/lon, datetime, ISO, shutter speed, focal length, color space, orientation
- EXIF values are enriched by `enrich_exif_value()` in `image.rs` for human readability:
  - `ColorSpace = uncalibrated` → `"Uncalibrated / Wide-gamut (e.g. Display P3, Adobe RGB — see ICC profile)"`
  - `ExposureProgram`, `MeteringMode` raw strings → labeled names

### PDF
- Rust crate: `lopdf`
- Category: `PDF Info`
- Fields: Author, Creator, Producer, Title, Subject, Keywords, CreationDate, ModDate
- Locked fields: PDF Version, Page Count

### Video — MP4 / MOV / M4V
- Rust crate: `mp4` v0.14
- Categories: `Video` (movie header), `Tags` (iTunes ilst via `Metadata` trait), `Track`, `File` (file size)
- Fields: Duration, Creation Time, Modification Time, Title, Year, Summary, per-track type/codec/resolution/fps
- Graceful degradation: non-standard MP4 structures return a `Parse Warning` field instead of crashing

### Video — WebM / MKV
- Rust crate: `matroska` v0.30
- Categories: `Video`, `Tags` (Encoder info), `Track`
- Fields: Duration, Title, Date UTC, Muxing App, Writing App, per-track type + codec + language
- **Removal not supported** — returns a clear error pointing to `mkvpropedit`

### Office (DOCX, XLSX, PPTX and macro variants)
- Implementation: raw ZIP parsing + string XML manipulation (no heavy Office libs)
- Categories: `Core Properties` (docProps/core.xml), `App Properties` (docProps/app.xml)
- Core fields: Creator, Last Modified By, Revision, Created, Modified, Title, Subject, Description, Keywords, Category
- App fields: Application, Company, Manager (AppVersion, Pages, Words are locked)

---

## Inspector — Security

| Threat | Mitigation |
|---|---|
| ZIP Bomb | `read_entry_limited()` in `office.rs` — checks `entry.size()` before alloc, caps at 10 MB per entry |
| ZIP Slip | `safe_entry_name()` in `office.rs` — rejects absolute paths and `..` components |
| Symlink attack | `preflight_fs()` in `mod.rs` — uses `symlink_metadata()`, rejects if `is_symlink()` |
| File size DoS | `check_size()` in `mod.rs` — per-format limits from `limits.rs` applied after format detection |
| System path overwrite | `guard_output_path()` in `mod.rs` — rejects writes to `/etc/`, `/bin/`, `/system/`, etc. |
| Code execution | Not possible — no `Command::new()`, no shell eval, no PDF JS execution, no Office macro execution |

---

## Inspector — Metadata display

- Fields grouped by category; category header click toggles the whole group
- Each field row: checkbox | key | value
- Values: multi-line, `wordBreak: "break-all"`, `whiteSpace: "pre-wrap"`, copyable via Ant Design `Typography.Text`
- Locked fields: 🔒 icon, 55% opacity, not clickable

---

## Inspector — Metadata removal

| Option | Behavior |
|---|---|
| Save as new file | Writes `<stem>_cleaned.<ext>` in same directory |
| Overwrite original | Writes back to source path — `Popconfirm` required |

After save, the output file is automatically reloaded for verification.

### Removal implementation per format
- **Images**: `img-parts` removes EXIF/IPTC/comment segments from JPEG/PNG/WebP
- **PDF**: `lopdf` removes keys from the Info dictionary
- **MP4/MOV**: binary patch — zero `mvhd` timestamps, replace `ilst` box with `free` box
- **Office**: repack ZIP with patched core.xml / app.xml (fields cleared to empty string)
- **WebM/MKV**: not supported — error returned

---

## Inspector — Known limitations

- WebM/MKV: read-only metadata (no removal)
- HEIC: read-only metadata (HEIF container removal not implemented)
- XMP in images: detected as an APP1 segment but individual XMP tags not parsed
- MP4 crate v0.14 rejects some non-standard MOV files — graceful warning shown
- Batch remove across all loaded files not yet wired to UI (config flag exists, UI not built)

---

## Cleaner — Scan

**Tauri command**: `scan_directory(path: String, patterns: Vec<String>)`

- Recursively walks the given directory using the Rust backend
- Emits a `cleaner:found` event for every match (path, relative_path, item_type)
- Emits `cleaner:complete` (with total count) when the walk is finished
- `node_modules` and `.git` directories are never traversed inside — only their top-level occurrence is emitted

Default patterns (editable in UI):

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

---

## Cleaner — Size loading

**Tauri command**: `get_item_size(path: String) → String`

- Calls `du -sh` on the given path and returns the human-readable size string (e.g. `"245M"`, `"8.0K"`)
- Called concurrently from the frontend with a concurrency cap of **6** (`SIZE_CONCURRENCY`)
- Items whose size is not yet loaded show a `<Spin>` spinner in the Size column
- Items still loading sort to the **bottom** of the Size column

---

## Cleaner — Results table & sorting

Component: `ScanResultsList.tsx`

- Ant Design `<Table virtual>` — handles thousands of rows without DOM bloat
- Three sortable columns: **Type** (dir/file), **Path** (relative), **Size** (parsed bytes)
- Sort is **controlled** — `sortState: { columnKey, order }` drives `sortOrder` on each column

### Sort toolbar (strip above the table)

| Control | Description |
|---|---|
| **Dropdown** | Quick-sort preset selector — see presets below |
| **↑ Asc button** | Set order to ascending for the current column |
| **↓ Desc button** | Set order to descending for the current column |

**Quick-sort presets**:

| Label | columnKey | order |
|---|---|---|
| Size ↓ (largest) | size | descend |
| Size ↑ (smallest) | size | ascend |
| Path A→Z | path | ascend |
| Path Z→A | path | descend |
| Type | type | ascend |

Clicking a **column header** also updates `sortState` — the toolbar stays in sync.

---

## Cleaner — Storage summary bar

Displayed between the action toolbar and the results table whenever `showToolbar` is true.

| Field | Computed from | Display color |
|---|---|---|
| **Total found** | Sum of `parseSize(item.size)` for all items where size is known | `#e2e8f0` (near-white) |
| **Selected to delete** | Sum of `parseSize(item.size)` for items where `selected === true` | `#ef4444` (red) when > 0, `#64748b` when 0 |
| **+N loading…** | Count of items where `parseSize(item.size) < 0` | `#64748b` (muted grey) |

Size parsing and formatting is handled by `src/utils/size.ts`:
- `parseSize(size: string | null) → number` — converts `"245M"` → bytes; returns `-1` for unknown
- `formatBytes(bytes: number) → string` — converts bytes → `"1.2 GB"`, `"245 MB"`, etc.

---

## Cleaner — Deletion

**Tauri command**: `delete_items(paths: Vec<String>) → Vec<DeleteResultItem>`

- Deletes all given paths (files or directories) permanently — **no Trash**
- Returns per-path results: `{ path, success, note? }`
- Frontend shows a confirmation modal before calling this command
- After deletion, `DeleteResultItem[]` is stored and a summary screen is shown with success/failure counts

---

## Cleaner — Phase state machine

```
idle → scanning → ready → deleting → done
                 ↑_______↓ (reset)
```

| Phase | UI shown |
|---|---|
| `idle` | Config panel only |
| `scanning` | Config + spinner (if 0 results) or config + live table |
| `ready` | Config + toolbar + summary bar + table |
| `deleting` | Config + full-screen spinner |
| `done` | Config + result summary with rescan / close buttons |

---

## Cleaner — Pattern editor

Component: `PatternEditor.tsx` (molecule)

- Renders scan patterns as Ant Design `<Tag>` chips with a ✕ to remove
- Inline input to add new patterns
- Changes passed up via `onChange` callback — patterns are managed in `CleanerPage` state

---

## UI architecture (shared)

- **App name**: Aryber (product) / File Metadata Inspector + Storage Cleaner (features)
- **Layout**: Ant Design `Sider` (collapsible, 220px → 60px) + `Content`
- **Theme**: Ant Design dark algorithm + custom tokens
- **Atomic design**: atoms → molecules → organisms → pages
- **Page routing**: `PAGES` map in `App.tsx` keyed by `PageKey` union type
- **Sidebar nav**: `NAV_ITEMS` array in `App.tsx` — add entries to extend
- **Toasts**: `antd message` API
- **Overwrite guard**: `Popconfirm`

---

## Subscription / feature flags

Defined in `src/config/index.ts`. The `useAppConfig` hook is the extension point.

| Tier | maxFilesPerBatch | batchRemoveAll |
|---|---|---|
| free | 10 | false |
| pro | 50 | true |
| team | 200 | true |

To activate a tier locally (for testing): `localStorage.setItem("aryber_tier", "pro")`.
