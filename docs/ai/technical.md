# Technical Reference

## Stack

| Layer | Technology |
|---|---|
| Desktop shell | Tauri v2 |
| Frontend | React 18 + TypeScript + Vite |
| UI library | Ant Design v5 (dark algorithm) |
| Package manager | yarn (yarn.lock tracked; no package-lock.json) |
| Backend | Rust (Tauri lib crate) |
| IPC | Tauri `invoke()` commands |

## Project structure

```
check-file-metadata/              (product: Aryber)
├── src/                          Frontend (React + TypeScript)
│   ├── config/
│   │   └── index.ts              SubscriptionTier, FeatureFlags, TIER_FEATURES, DEFAULT_CONFIG
│   ├── hooks/
│   │   └── useAppConfig.ts       Returns AppConfig — EXTENSION POINT for server subscription check
│   ├── utils/
│   │   └── size.ts               parseSize() + formatBytes() — shared between CleanerPage and ScanResultsList
│   ├── components/
│   │   ├── atoms/
│   │   │   ├── CategoryBadge.tsx   Ant Tag with color per metadata category
│   │   │   └── FileTypeBadge.tsx   Ant Tag + icon per file type
│   │   ├── molecules/
│   │   │   ├── FieldRow.tsx        Single field: checkbox + key + multi-line copyable value
│   │   │   ├── CategoryGroup.tsx   Collapsible group of FieldRows + toggle-all header
│   │   │   └── PatternEditor.tsx   Editable scan-pattern tag list (add/remove chip UI)
│   │   └── organisms/
│   │       ├── DropZone.tsx        Multi-file drop/pick; listener registered once via ref pattern
│   │       ├── FileList.tsx        Left panel — list of loaded files with status icons
│   │       ├── MetadataPanel.tsx   All CategoryGroups for the active file
│   │       ├── ActionToolbar.tsx   Inspector: select-all, clear, save-new, overwrite buttons
│   │       └── ScanResultsList.tsx Cleaner: virtual sortable table + sort toolbar
│   ├── pages/
│   │   ├── InspectorPage.tsx       Multi-file state: FileEntry[], activeId, per-file selection
│   │   └── CleanerPage.tsx         Scan state machine, size queue, selection, delete flow
│   ├── types/
│   │   └── index.ts                MetadataField, MetadataResult, RemoveRequest, FileEntry,
│   │                               CleanerFoundItem, DeleteResultItem, PageKey, NavItem
│   ├── App.tsx                     ConfigProvider (dark theme) + Ant Sider layout + PAGES/NAV_ITEMS maps
│   ├── App.css                     Full-screen layout, BEM-style component classes
│   └── main.tsx                    React root mount, antd reset.css import
│
├── src-tauri/                    Backend (Rust)
│   ├── src/
│   │   ├── lib.rs                  Tauri builder, plugin init, invoke_handler
│   │   ├── main.rs                 Entry point (calls lib::run)
│   │   ├── limits.rs               Per-format file size constants (IMAGE, PDF, MP4, WEBM, OFFICE)
│   │   └── metadata/
│   │       ├── mod.rs              preflight_fs(), detect_format(), check_size(), dispatch
│   │       ├── types.rs            MetadataField, MetadataResult, RemoveRequest (serde)
│   │       ├── image.rs            JPEG/PNG/WebP/HEIC: kamadak-exif + img-parts + enrich_exif_value()
│   │       ├── pdf.rs              PDF: lopdf Info dict read/write
│   │       ├── video.rs            MP4/MOV: mp4 crate; WebM/MKV: matroska crate
│   │       └── office.rs           DOCX/XLSX/PPTX: ZIP + XML; ZIP bomb + ZIP Slip guards
│   ├── Cargo.toml
│   ├── tauri.conf.json             Window: maximized:true, 1280×800, minWidth:900
│   └── capabilities/default.json  Permissions: dialog, fs (read/write), core
│
├── scripts/
│   ├── cleanup.sh                  Bash TUI: interactive scan-and-delete (no GUI required)
│   └── calc-size.sh                Bash: folder size summary sorted largest-first
│
└── docs/
    ├── human/index.html            Styled HTML reference for human readers
    └── ai/                         Markdown reference for AI tools (this folder)
        ├── concept.md
        ├── features.md
        └── technical.md
```

## Tauri commands (IPC)

### Inspector commands

#### `read_metadata(path: String) → MetadataResult`
Pipeline: `preflight_fs()` → `detect_format()` (magic bytes) → `check_size()` (per-format limit) → dispatch to format module → optional `Extension Mismatch` warning field prepended.

#### `remove_metadata_fields(req: RemoveRequest) → String`
Same pipeline as read. After format dispatch, writes to `<stem>_cleaned.<ext>` or overwrites original. Returns output path. Overwrite path goes through `guard_output_path()` to reject system dirs.

### Cleaner commands

#### `scan_directory(path: String, patterns: Vec<String>) → ()`
Recursively walks `path` and emits Tauri events for each match:
- **`cleaner:found`** — emitted per match: `{ path: String, relative_path: String, item_type: String }` where `item_type` is `"dir"` or `"file"`
- **`cleaner:complete`** — emitted once at the end with the total count

Skip logic: directories named `node_modules` or `.git` are not traversed internally (only emitted if they match a pattern at the top level).

#### `get_item_size(path: String) → String`
Runs `du -sh <path>` and returns the first column (e.g. `"245M"`, `"8.0K"`). Called concurrently from the frontend (concurrency cap: 6).

#### `delete_items(paths: Vec<String>) → Vec<DeleteResultItem>`
Deletes each path (file or directory) permanently. Returns per-path results.

## Data types (shared Rust ↔ TypeScript)

### Inspector types

```typescript
interface MetadataField {
  key: string;       // display name, also used as the removal key
  value: string;     // always a string (formatted + enriched by Rust)
  category: string;  // "EXIF/0" | "GPS" | "PDF Info" | "Tags" | "Track" | "Warning" | ...
  removable: boolean;
}

interface MetadataResult {
  file_path: string;
  file_type: string; // "Image" | "Image (HEIC)" | "PDF" | "Video" | "Video (WebM)" | "Office"
  fields: MetadataField[];
}

interface RemoveRequest {
  file_path: string;
  keys: string[];    // MetadataField.key values to remove
  overwrite: boolean;
}

// Frontend-only
interface FileEntry {
  id: string;              // stable React key (random slug)
  path: string;
  name: string;            // basename of path
  status: "loading" | "ready" | "error";
  result: MetadataResult | null;
  selected: Set<string>;   // keys selected for removal on this file
  error?: string;
}
```

### Cleaner types

```typescript
// Emitted by cleaner:found event; extended with UI fields in CleanerPage
interface CleanerFoundItem {
  id: string;              // stable React key (auto-increment uid)
  path: string;            // absolute path
  relative_path: string;   // path relative to scanned root
  item_type: "dir" | "file";
  size: string | null;     // null = still loading; "245M", "8.0K", etc. once known
  selected: boolean;       // whether the row is checked for deletion
}

interface DeleteResultItem {
  path: string;
  success: boolean;
  note?: string;           // error message if success === false
}
```

## Subscription / feature config

```typescript
// src/config/index.ts
type SubscriptionTier = "free" | "pro" | "team";

interface FeatureFlags {
  maxFilesPerBatch: number;
  batchRemoveAll: boolean;
  // future: cloudSync, exportReport, scheduledScan, ...
}

const TIER_FEATURES: Record<SubscriptionTier, FeatureFlags> = {
  free:  { maxFilesPerBatch: 10,  batchRemoveAll: false },
  pro:   { maxFilesPerBatch: 50,  batchRemoveAll: true  },
  team:  { maxFilesPerBatch: 200, batchRemoveAll: true  },
};
```

```typescript
// src/hooks/useAppConfig.ts  ← EXTENSION POINT
// Replace the localStorage stub with a server fetch:
//   const res = await fetch("https://api.aryber.com/v1/subscription", { headers: { Authorization } });
//   const { tier } = await res.json();
//   setConfig({ tier, features: TIER_FEATURES[tier] });
```

## File size limits

Defined in `src-tauri/src/limits.rs`. Applied after format detection so MP4 (header-only) gets a much higher limit than images (fully buffered).

```rust
pub const MP4:   FormatLimits = FormatLimits { max_bytes: u64::MAX, label: "MP4/MOV video" };
pub const IMAGE: FormatLimits = FormatLimits { max_bytes: 2 * 1024 * 1024 * 1024, label: "image" };
pub const PDF:   FormatLimits = FormatLimits { max_bytes: 2 * 1024 * 1024 * 1024, label: "PDF" };
pub const WEBM:  FormatLimits = FormatLimits { max_bytes: 50 * 1024 * 1024 * 1024, label: "WebM/MKV video" };
pub const OFFICE:FormatLimits = FormatLimits { max_bytes: 2 * 1024 * 1024 * 1024, label: "Office document" };
```

## How to add a new file format

1. Add magic bytes rule to `detect_format()` in [src-tauri/src/metadata/mod.rs](../../src-tauri/src/metadata/mod.rs)
2. Add a `Format::Xyz` variant and `size_limit()` arm (point to a constant in `limits.rs`)
3. Add Rust crate(s) to [src-tauri/Cargo.toml](../../src-tauri/Cargo.toml)
4. Create `src-tauri/src/metadata/<format>.rs` with:
   - `pub fn read_<format>_metadata(path: &Path) -> Result<Vec<MetadataField>>`
   - `pub fn remove_<format>_fields(path: &Path, keys: &[String], out_path: &Path) -> Result<()>`
5. Add dispatch arms in both `read_metadata()` and `remove_fields()` in `mod.rs`
6. Add a color entry in `CATEGORY_COLORS` in [src/components/atoms/CategoryBadge.tsx](../../src/components/atoms/CategoryBadge.tsx)
7. Add an icon entry in `CONFIG` in [src/components/atoms/FileTypeBadge.tsx](../../src/components/atoms/FileTypeBadge.tsx)

## How to add a new page / feature

1. Add the page key to `PageKey` in [src/types/index.ts](../../src/types/index.ts)
2. Create `src/pages/<Name>Page.tsx`
3. Add to `PAGES` map and `NAV_ITEMS` array in [src/App.tsx](../../src/App.tsx)
4. (Optional) add a feature flag to `FeatureFlags` in [src/config/index.ts](../../src/config/index.ts)

## Drag & drop — listener pattern

The Tauri WebView's HTML drag events don't expose OS file paths. Use `onDragDropEvent` instead.

**Critical**: register the listener with `[]` deps (once), not `[onFiles]`. The `onFiles` callback changes reference on every parent render — re-registering the listener caused duplicate file entries.

```typescript
// Keep latest callback in a ref — never stale, never re-registers
const onFilesRef = useRef(onFiles);
useEffect(() => { onFilesRef.current = onFiles; }, [onFiles]);

useEffect(() => {
  let unlisten: (() => void) | undefined;
  getCurrentWebview().onDragDropEvent((event) => {
    if (event.payload.type === "drop") {
      onFilesRef.current((event.payload as { paths: string[] }).paths ?? []);
    }
  }).then(fn => { unlisten = fn; });
  return () => { unlisten?.(); };
}, []); // ← empty: register exactly once
```

Event types: `"enter"` (has `paths`), `"over"` (no `paths`), `"drop"` (has `paths`), `"leave"`.

## EXIF ColorSpace — "uncalibrated" explained

EXIF `ColorSpace` only defines two values: `1 = sRGB`, `65535 = Uncalibrated`. Modern images (iPhone Display P3, AdobeRGB, etc.) are tagged `65535` because the actual profile is stored in the ICC APP2 segment, not the EXIF tag. The app enriches this to a human-readable label via `enrich_exif_value()` in `image.rs`.

## Dev commands

```bash
yarn tauri dev        # start dev server + Tauri window (hot reload)
yarn build            # frontend build only (tsc + vite)
cargo check           # Rust type check only (run from src-tauri/)
yarn tauri build      # full production build + app bundle
```
