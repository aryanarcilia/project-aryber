# Technical Reference

## Stack

| Layer | Technology | Version (package.json / Cargo.toml) |
|---|---|---|
| Desktop shell | Tauri | `tauri` 2.12.7, `tauri-build` 2.7.6, `@tauri-apps/cli` 2.12.6, `@tauri-apps/api` 2.12.5 |
| Tauri plugins | dialog, fs, opener | Rust 2.8.4 / 2.7.1 / 2.7.3 · JS 2.8.4 / 2.7.1 / 2.7.3 |
| Frontend | React + TypeScript | React ^19.1, TypeScript ~5.8 |
| UI library | Ant Design (dark algorithm) | antd ^6.4, @ant-design/icons ^6.2 |
| Build tool | Vite + @vitejs/plugin-react | Vite ^7.0 (needs Node ≥ 20.19) |
| Lint / hooks | ESLint 10 flat config, typescript-eslint, secretlint, Husky 9 | — |
| Package manager | yarn 1.x | `yarn.lock` tracked; no `package-lock.json` |
| Backend | Rust 2021 edition, crate `aryber`, lib `tauri_app_lib` | MSRV 1.77.2 |
| IPC | Tauri `invoke()` commands + `emit()` events | — |

Tauri 3.0 is published only as alpha (`next` dist-tag / `3.0.0-alpha.*` crates). The project deliberately tracks the latest **stable 2.x**.

## Project structure

```
project-aryber/                     (product: Aryber)
├── src/                            Frontend (React + TypeScript)
│   ├── config/index.ts             SubscriptionTier, FeatureFlags, AppConfig, TIER_FEATURES, DEFAULT_CONFIG
│   ├── hooks/useAppConfig.ts       Returns AppConfig — EXTENSION POINT for a server subscription check
│   ├── utils/size.ts               parseSize() (du string → bytes) + formatBytes() (bytes → "1.2 GB")
│   ├── components/
│   │   ├── atoms/
│   │   │   ├── CategoryBadge.tsx   Ant Tag coloured per metadata category (CATEGORY_COLORS)
│   │   │   └── FileTypeBadge.tsx   Ant Tag + icon per file type (CONFIG)
│   │   ├── molecules/
│   │   │   ├── FieldRow.tsx        One field: checkbox/lock + key + multi-line copyable value
│   │   │   ├── CategoryGroup.tsx   Group of FieldRows; header click toggles all removable fields
│   │   │   └── PatternEditor.tsx   Scan-pattern chips (closable Tag) + inline "add" Input
│   │   └── organisms/
│   │       ├── DropZone.tsx        Multi-file drop/pick; Tauri drag-drop listener registered once
│   │       ├── FileList.tsx        Inspector left panel — files with status icon + selection badge
│   │       ├── MetadataPanel.tsx   CategoryGroups for the active file; empty state
│   │       ├── ActionToolbar.tsx   Inspector: Select all / Clear / Refetch / Delete Props + save-mode modal
│   │       └── ScanResultsList.tsx Cleaner: virtual sortable Table + sort toolbar
│   ├── pages/
│   │   ├── InspectorPage.tsx       FileEntry[] state, activeId, per-file selection, load/refetch/remove
│   │   └── CleanerPage.tsx         Phase state machine, size queue, selection, delete flow, summary bar
│   ├── types/index.ts              MetadataField, MetadataResult, RemoveRequest, FileStatus, FileEntry,
│   │                               PageKey, CleanerFoundItem, DeleteResultItem, NavItem
│   ├── App.tsx                     ConfigProvider (dark theme tokens) + Sider layout + NAV_ITEMS / PAGES
│   ├── App.css                     Full-height layout, BEM-style component classes
│   └── main.tsx                    React root (StrictMode), antd reset.css
│
├── src-tauri/                      Backend (Rust)
│   ├── src/
│   │   ├── main.rs                 Entry point → tauri_app_lib::run()
│   │   ├── lib.rs                  Builder: plugins (opener, dialog, fs) + invoke_handler
│   │   ├── cleaner.rs              scan_directory, get_item_size, delete_items, get_default_patterns
│   │   ├── limits.rs               Per-format max file size (IMAGE, PDF, MP4, WEBM, OFFICE)
│   │   └── metadata/
│   │       ├── mod.rs              preflight_fs(), detect_format(), check_size(), guard_output_path(), dispatch
│   │       ├── types.rs            MetadataField, MetadataResult, RemoveRequest (serde)
│   │       ├── image.rs            JPEG/PNG/WebP: kamadak-exif + img-parts; enrich_exif_value()
│   │       ├── pdf.rs              lopdf Info dictionary read / key removal
│   │       ├── video.rs            MP4/MOV: mp4 crate read + byte-patch removal; WebM/MKV: matroska read-only
│   │       └── office.rs           DOCX/XLSX/PPTX: ZIP + string XML; ZIP-bomb + ZIP-slip guards
│   ├── capabilities/default.json   Window "main": core, opener, dialog (open/save), fs (read/write/read-dir,
│   │                               scope: home, downloads, desktop, documents — recursive)
│   ├── tauri.conf.json             App + window + bundle config (see below)
│   ├── Cargo.toml / Cargo.lock
│   └── icons/                      App icons incl. icon.icns
│
├── scripts/cleanup.sh              Bash TUI: interactive scan-and-delete (no GUI)
├── .husky/pre-push                 Runs `yarn run check`
├── eslint.config.js, .secretlintrc.json, vite.config.ts, tsconfig*.json
└── docs/
    ├── requirements/README.md      User guide (markdown)
    ├── human/index.html            Styled HTML user + dev reference
    └── ai/                         This folder: concept.md, features.md, technical.md
```

## Configuration — `src-tauri/tauri.conf.json`

| Key | Value | Notes |
|---|---|---|
| `productName` / `identifier` | `Aryber` / `com.phucle.aryber` | Bundle name is `Aryber.app` |
| `build.beforeDevCommand` | `yarn dev` | Vite on fixed port 1420 (`strictPort`) |
| `build.beforeBuildCommand` | `yarn build` | `tsc && vite build` → `../dist` |
| `app.windows[0]` | 1280×800, `maximized: true`, `minWidth: 900`, `minHeight: 600` | Window label defaults to `main` (matches capability) |
| `app.security.csp` | `null` | No CSP set |
| `bundle.targets` | `all` | On macOS = `app` + `dmg`; scripts pass `--bundles` explicitly |
| `bundle.macOS.minimumSystemVersion` | `10.15` | Written to `LSMinimumSystemVersion` |
| `bundle.macOS.signingIdentity` | `-` | Ad-hoc signing; overridden by `APPLE_SIGNING_IDENTITY` env var |
| `plugins.fs.requireLiteralLeadingDot` | `false` | Lets fs scopes match dot-files |

## Dev & build commands

```bash
yarn install               # JS deps (yarn.lock)
yarn mac:dev               # = tauri dev — Vite dev server + native window, hot reload
yarn build                 # frontend only (tsc + vite build)
cd src-tauri && cargo check  # Rust type check only
yarn check                 # yarn audit + tsc --noEmit + eslint + secretlint (pre-push hook)

yarn mac:build             # release .app + .dmg for host arch (--ci) → src-tauri/target/release/bundle/
yarn mac:build:app         # release .app only
yarn mac:build:dmg-styled  # app + DMG with Finder AppleScript layout (needs Automation→Finder permission)
yarn mac:build:debug       # debug .app (devtools on)
yarn mac:setup             # rustup target add x86_64-apple-darwin aarch64-apple-darwin
yarn mac:build:intel       # --target x86_64-apple-darwin
yarn mac:build:arm         # --target aarch64-apple-darwin
yarn mac:build:universal   # --target universal-apple-darwin (needs both targets)
```

All DMG scripts except `mac:build:dmg-styled` pass `--ci`, which makes `bundle_dmg.sh` skip the Finder AppleScript step. Without it, a shell lacking Automation permission fails with `Finder got an error: AppleEvent timed out (-1712)`. Note `--bundles dmg` alone deletes the intermediate `.app`; request `app,dmg` to keep both.

`yarn tauri <cmd>` still forwards any Tauri CLI command (e.g. `yarn tauri icon`, `yarn tauri info`).

## Tauri commands (IPC)

All commands are registered in `lib.rs` → `tauri::generate_handler![…]`.

### Inspector

#### `read_metadata(path: String) → Result<MetadataResult, String>`
Pipeline: `preflight_fs()` (reject symlinks / non-regular files, get size) → `detect_format()` (first 12 bytes) → `check_size()` (per-format limit from `limits.rs`) → compute extension-mismatch warning → dispatch to format module → prepend `Extension Mismatch` field (category `Warning`, not removable) if needed. Unknown formats return an error listing supported formats.

#### `remove_metadata_fields(req: RemoveRequest) → Result<String, String>`
Same preflight / detect / size pipeline. Output path is `<parent>/<stem>_cleaned.<ext>` unless `overwrite` is true, in which case it's the source path and `guard_output_path()` rejects system prefixes (`/etc/`, `/bin/`, `/sbin/`, `/usr/bin/`, `/usr/sbin/`, `/lib/`, `/usr/lib/`, `/system/`, `/windows/`, `/winnt/`). Returns the output path.

### Cleaner (`cleaner.rs`)

#### `scan_directory(path: String, patterns: Vec<String>) → Result<(), String>` (async)
1. Errors if `path` is not a directory.
2. Walks the tree recursively **to completion**, collecting matches into a `Vec`.
3. Sorts + dedups, then emits **`cleaner:found`** `{ path, relative_path, item_type: "dir"|"file" }` per match (skipping any that vanished), then **`cleaner:complete`** with the count.

So results arrive in a burst after the walk, not incrementally during it. Matching rules:
- Pattern `*suffix` → name ends with `suffix`; otherwise exact name match.
- Symlinks are skipped (never matched, never followed).
- A matched directory is not descended into.
- Unmatched `node_modules` / `.git` directories are not descended into (`PRUNE_DIRS`).
- Unreadable directories are silently skipped.

#### `get_item_size(path: String) → String` (async)
Runs `du -sh <path>` and returns the first whitespace-delimited token (`"245M"`, `"8.0K"`), or `"?"` on failure. Frontend calls it with a concurrency cap of 6.

#### `delete_items(paths: Vec<String>) → Vec<DeleteResultItem>` (async)
Per path: refuse symlinks (`success: false`); missing paths count as success with note `"Already removed"`; directories → `remove_dir_all`, files → `remove_file`. Permanent — no Trash.

#### `get_default_patterns() → Vec<String>`
Returns the Rust default pattern list. **Currently unused by the UI**: `CleanerPage.tsx` keeps its own `DEFAULT_PATTERNS` copy (and `cleanup.sh` a third copy). Keep all three in sync, or switch the page to call this command.

## Data types (shared Rust ↔ TypeScript)

### Inspector

```typescript
interface MetadataField {
  key: string;       // display name, also the removal key
  value: string;     // pre-formatted by Rust
  category: string;  // "EXIF/0" | "EXIF/1" | "Segment" | "PDF Info" | "File" | "Video"
                     // | "Tags" | "Encoder" | "Track" | "Core Properties" | "App Properties" | "Warning" | ...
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
type FileStatus = "loading" | "ready" | "error";
interface FileEntry {
  id: string;              // Math.random() slug, stable React key
  path: string;
  name: string;            // basename
  status: FileStatus;
  result: MetadataResult | null;
  selected: Set<string>;   // keys selected for removal on this file
  error?: string;
}
```

### Cleaner

```typescript
interface CleanerFoundItem {
  id: string;              // auto-increment uid
  path: string;            // absolute
  relative_path: string;   // relative to scanned root
  item_type: "dir" | "file";
  size: string | null;     // null while du runs; "245M" / "?" once known
  selected: boolean;       // new items default to true (pre-selected)
}

interface DeleteResultItem {
  path: string;
  success: boolean;
  note?: string;           // Rust Option<String>; error text or "Already removed"
}
```

### Navigation

```typescript
type PageKey = "inspector" | "cleaner";
interface NavItem { key: PageKey; label: string; icon: React.ReactNode; description: string; }
```

## Subscription / feature config

```typescript
// src/config/index.ts
type SubscriptionTier = "free" | "pro" | "team";
interface FeatureFlags { maxFilesPerBatch: number; batchRemoveAll: boolean; }
interface AppConfig { tier: SubscriptionTier; features: FeatureFlags; }

const TIER_FEATURES = {
  free: { maxFilesPerBatch: 10,  batchRemoveAll: false },
  pro:  { maxFilesPerBatch: 50,  batchRemoveAll: true  },
  team: { maxFilesPerBatch: 200, batchRemoveAll: true  },
};
const DEFAULT_CONFIG: AppConfig = { tier: "free", features: TIER_FEATURES.free };
```

`useAppConfig()` reads `localStorage["aryber_tier"]` once (lazy `useState`) and falls back to free. Only `maxFilesPerBatch` is consumed by the UI today; `batchRemoveAll` has no UI. Replace the body with a server fetch when subscriptions go live.

## File size limits (`limits.rs`)

Applied after format detection.

```rust
pub const IMAGE:  FormatLimits = FormatLimits { max_bytes: 2 * 1024 * 1024 * 1024,  label: "image" };
pub const PDF:    FormatLimits = FormatLimits { max_bytes: 2 * 1024 * 1024 * 1024,  label: "PDF" };
pub const MP4:    FormatLimits = FormatLimits { max_bytes: u64::MAX,                label: "MP4/MOV video" };
pub const WEBM:   FormatLimits = FormatLimits { max_bytes: 50 * 1024 * 1024 * 1024, label: "WebM/MKV video" };
pub const OFFICE: FormatLimits = FormatLimits { max_bytes: 2 * 1024 * 1024 * 1024,  label: "Office document" };
```

`Format::Unknown` uses `IMAGE` as a conservative default.

## How to add a new file format

1. Add a magic-bytes rule to `detect_format()` in [src-tauri/src/metadata/mod.rs](../../src-tauri/src/metadata/mod.rs)
2. Add a `Format::Xyz` variant, a `size_limit()` arm, and a constant in [limits.rs](../../src-tauri/src/limits.rs)
3. Add an extension-mismatch arm in `read_metadata()`
4. Add crate(s) to [src-tauri/Cargo.toml](../../src-tauri/Cargo.toml)
5. Create `src-tauri/src/metadata/<format>.rs` with
   - `pub fn read_<format>_metadata(path: &Path) -> Result<Vec<MetadataField>>`
   - `pub fn remove_<format>_fields(path: &Path, keys: &[String], out_path: &Path) -> Result<()>`
6. Add dispatch arms in `read_metadata()` and `remove_fields()` in `mod.rs`; update the "Supported:" error text
7. Add a colour to `CATEGORY_COLORS` in [CategoryBadge.tsx](../../src/components/atoms/CategoryBadge.tsx) and an entry to `CONFIG` in [FileTypeBadge.tsx](../../src/components/atoms/FileTypeBadge.tsx)

## How to add a new page / feature

1. Add the key to `PageKey` in [src/types/index.ts](../../src/types/index.ts)
2. Create `src/pages/<Name>Page.tsx`
3. Add entries to `NAV_ITEMS` and `PAGES` in [src/App.tsx](../../src/App.tsx)
4. New Rust commands: add to `generate_handler![]` in [lib.rs](../../src-tauri/src/lib.rs); new plugin permissions go in [capabilities/default.json](../../src-tauri/capabilities/default.json)
5. (Optional) add a flag to `FeatureFlags` in [src/config/index.ts](../../src/config/index.ts)

## Drag & drop — listener pattern

WebView HTML drag events don't expose OS paths; use `getCurrentWebview().onDragDropEvent()`. Register once (`[]` deps) and read the latest callback from a ref. A `cancelled` flag handles React StrictMode's double mount, where cleanup can run before the `unlisten` promise resolves.

```typescript
const onFilesRef = useRef(onFiles);
useEffect(() => { onFilesRef.current = onFiles; }, [onFiles]);

useEffect(() => {
  let unlisten: (() => void) | undefined;
  let cancelled = false;
  getCurrentWebview().onDragDropEvent((event) => {
    if (event.payload.type === "drop") onFilesRef.current(event.payload.paths ?? []);
  }).then((fn) => { if (cancelled) fn(); else unlisten = fn; });
  return () => { cancelled = true; unlisten?.(); };
}, []);
```

Event types: `"enter"` / `"over"` (add `drop-zone--dragging` class), `"leave"`, `"drop"` (has `paths`).

## StrictMode-safe toasts (InspectorPage)

`loadPaths` computes dedup / limit results from `filesRef` (a mirror of `files` state) **before** calling `setFiles`, so `messageApi` toasts never fire inside a state updater (StrictMode runs updaters twice in dev → duplicate toasts).

## EXIF ColorSpace "uncalibrated"

EXIF `ColorSpace` defines only `1 = sRGB` and `65535 = Uncalibrated`. Wide-gamut images (iPhone Display P3, Adobe RGB) use `65535` and carry the real profile in the APP2 ICC segment. `enrich_exif_value()` in `image.rs` rewrites it to a readable label (also `MeteringMode`, `ExposureProgram`).

## Known technical gaps

| Area | Gap |
|---|---|
| `image.rs` | Picks the parser by **extension**, not detected format. A JPEG renamed `.png` is detected as JPEG but parsed as PNG → error. HEIC/HEIF falls through to "no EXIF" (empty field list); removal bails `Unsupported image format`. |
| `video.rs` | `remove_video_fields` reads the **whole** MP4 into memory (`std::fs::read`) even though `limits::MP4` is unlimited. Removal on very large videos can exhaust RAM. |
| `video.rs` | `mvhd` / `ilst` patching scans for the first matching FourCC bytes anywhere in the file, not by walking the box tree. |
| `image.rs` | PNG `tEXt`/`iTXt`/`zTXt` removal code exists but read never emits those fields, so it's unreachable from the UI. |
| Cleaner | Default pattern list duplicated in `cleaner.rs`, `CleanerPage.tsx`, `cleanup.sh`. Patterns are not persisted between app launches. |
| Cleaner | `get_item_size` shells out to `du` (macOS/Linux only). |
| Config | `csp: null` — no Content-Security-Policy. |
