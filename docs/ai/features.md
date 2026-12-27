# Features

Behaviour as implemented in the current code. Where the code and an earlier spec disagree, this file follows the code.

---

## App shell

- **Product name**: Aryber (sidebar brand "Aryber · FILE TOOLS")
- **Pages** (`NAV_ITEMS` in `App.tsx`):

| Key | Nav label | Header description |
|---|---|---|
| `inspector` (default) | File Metadata Inspector | Read and strip hidden metadata from images, video, PDF and Office files |
| `cleaner` | Project Cleaner | Scan and remove build artifacts, caches and junk from project directories |

- **Layout**: Ant Design `Sider` (220 px, collapses to 60 px via a toggle at the bottom; collapsed items show a tooltip) + page header + `Content`
- **Theme**: `theme.darkAlgorithm` with custom tokens (`colorBgBase #0f1117`, `colorPrimary #3b82f6`, `borderRadius 8`, system font)
- **Page state**: both pages are created once in the `PAGES` map, but only the active one is rendered. Switching pages unmounts the other, so its state is lost.
- **Toasts**: `message.useMessage()` (Inspector)
- **Atomic design**: atoms → molecules → organisms → pages

---

## Inspector — File loading

| Method | How it works |
|---|---|
| Drag & drop | `getCurrentWebview().onDragDropEvent()` gives real OS paths. Listener registered once (ref + `cancelled` flag); drop zone gets `drop-zone--dragging` while hovering. |
| File picker | Click the drop zone → `@tauri-apps/plugin-dialog` `open({ multiple: true })`, no extension filter. Ignored while files are loading. |

- **Limit**: `maxFilesPerBatch` (free tier: 10). Total across the session, not per drop.
- **Deduplication**: paths already loaded are skipped → info toast "N file(s) already loaded — skipped."
- **Over limit**: warning toast "Limit reached…" or "Only N file(s) added — limit is X."
- **Success**: "N file(s) added." toast
- **Parallel loading**: every new file gets its own `read_metadata` call
- **First file auto-activates** when the list was empty before the drop
- **Drop zone states**: empty (big inbox icon, "Up to N files · Images · PDF · Video · Office docs") → loading spinner "Reading metadata…" → compact bar "N files loaded · Drop or click to add more (limit: N)"

---

## Inspector — File list (left panel)

- One row per file: status icon, file name (tooltip = full path), `FileTypeBadge`, error text if failed, × button
- Status icons: spinner (loading) · red exclamation (error) · green check (ready) · green check with blue count badge when fields are selected
- × removes the file from the session only (never touches disk); if it was active, the first remaining file becomes active

---

## Inspector — Format detection

Done in Rust from the first 12 bytes (magic bytes), not the extension.

| Format | Magic bytes |
|---|---|
| JPEG | `FF D8 FF` |
| PNG | `89 50 4E 47 0D 0A 1A 0A` |
| WebP | `RIFF` … `WEBP` at bytes 8–11 |
| PDF | `%PDF` |
| Office (ZIP) | `PK 03 04` |
| WebM / MKV | `1A 45 DF A3` (EBML) |
| HEIC | `ftyp` at 4–7 + brand `heic` / `heis` / `mif1` |
| MP4 / MOV | `ftyp` at 4–7 (any other brand), or `moov` / `mdat` / `wide` / `free` at 4–7 |

Anything else → error: *"Cannot detect file format from content (extension: .xyz). Supported: JPEG, PNG, WebP, HEIC, PDF, MP4/MOV, WebM/MKV, DOCX/XLSX/PPTX"*.

If the detected format and the extension disagree, an **Extension Mismatch** field (category `Warning`, locked) is shown first. Accepted extensions: jpg/jpeg, png, webp, pdf, mp4/mov/m4v, webm/mkv, docx/docm/xlsx/xlsm/pptx/pptm.

> Caveat: the image module chooses its parser by **extension**, so a mismatched image (e.g. a JPEG named `.png`) fails to parse instead of showing the warning.

---

## Inspector — File size limits

Defined in `src-tauri/src/limits.rs`, checked after detection.

| Format | Limit | Reason |
|---|---|---|
| Images (JPEG/PNG/WebP/HEIC) | 2 GB | Whole file read into memory |
| PDF | 2 GB | lopdf loads the full document |
| MP4 / MOV | none (`u64::MAX`) | Reading parses box headers only |
| WebM / MKV | 50 GB | matroska streams but may buffer |
| Office | 2 GB | ZIP central directory loaded |

Error: *"File is too large (X MB) for a <label>. Maximum is Y MB."*

---

## Inspector — Metadata read (per format)

### Images — JPEG, PNG, WebP (`file_type: "Image"`)
- `img-parts` extracts the raw EXIF block; `kamadak-exif` parses it
- Every EXIF tag → one field, category `EXIF/<ifd>` (`EXIF/0` = primary image incl. Exif and GPS sub-IFD tags, `EXIF/1` = thumbnail), **all removable**
- JPEG only: APP/COM segments listed in category `Segment` with value "N bytes" (skips image-structure markers: SOI, EOI, SOS, DQT, DRI, all SOFn incl. progressive SOF2, DHT, DAC; skips names already present). Removable: `APP1 (EXIF/XMP)`, `APP13 (IPTC)`, `COM (Comment)`. Locked: `APP0 (JFIF)`, `APP2 (ICC Profile)`, `APP14 (Adobe)`, others (`Segment 0xNN`).
- C2PA / Content Credentials: JPEG APP11 segments starting with `JP` (JUMBF), PNG `caBX` chunks, WebP `C2PA` chunks are merged into one field `C2PA Manifest` (category `C2PA`, removable). Value shows total bytes, block count and a best-effort signer hint (known names found in the raw bytes; signatures are not validated). JUMBF APP11 segments are not repeated in the `Segment` list.
- Provenance (`metadata/provenance.rs`, official `c2pa` crate 0.90, offline — no HTTP features, rust-native crypto): read-only rows in category `C2PA`:
  - `C2PA Summary`: verdict (AI-generated = IPTC `trainedAlgorithmic*`; synthetic non-AI = other algorithmic/synthetic types) · layer count · signature state (trusted / valid / intact-but-untrusted / failed)
  - `C2PA Validation issues`: validation status codes, if any
  - Per layer, newest first, numbered so `[1]` is the original: `[n] Generator`, `Signed by`, `Signed at`, `Actions`, `Source type`, `Ingredients`. The chain follows `parentOf` ingredients from the active manifest
  - `C2PA Remote manifest`: file only references an online manifest (XMP `dcterms:provenance`); it is not fetched
- XMP: an uncompressed `<x:xmpmeta>` packet found anywhere in the file → `XMP Packet` (removable for JPEG/PNG/WebP) plus read-only `XMP:*` rows: CreatorTool, CreateDate, ModifyDate, DigitalSourceType, dcterms:provenance, DocumentID, OriginalDocumentID, Credit, Creator, History (`stEvt:action (softwareAgent)` steps)
- SynthID (`provenance::synthid_hint`): **inference from metadata only**, pixels are never analysed. Row `SynthID` in category `AI Watermark` when C2PA/XMP values declare AI content (`trainedAlgorithmic*`, "Google AI", "AI generated"): "Likely present" if a SynthID vendor is named (Google/Gemini/Imagen, OpenAI/ChatGPT/DALL·E/Sora), otherwise "Unknown". No row when metadata has no AI signal; that is not evidence of absence
- HEIC/HEIF: EXIF read via `kamadak-exif` `read_from_container` (read-only); C2PA and XMP rows as above
- Readability rewrites via `enrich_exif_value()`: `ColorSpace` (uncalibrated → wide-gamut note), `MeteringMode`, `ExposureProgram`

### HEIC (`file_type: "Image (HEIC)"`)
- EXIF, C2PA provenance and XMP are read (all read-only). Removal returns an error.

### PDF (`file_type: "PDF"`)
- `lopdf`. Every key of the trailer `/Info` dictionary → field in `PDF Info` (removable). Typically Title, Author, Subject, Keywords, Creator, Producer, CreationDate, ModDate.
- Locked, category `File`: `PDF Version`, `Page Count`

### Video — MP4 / MOV / M4V (`file_type: "Video"`)
- `mp4` crate `read_header` (streams box headers through a `BufReader`)
- `File`: File Size (locked)
- `Video`: Duration (locked), Creation Time, Modification Time (removable)
- `Tags`: Title, Year, Summary (removable, if present)
- `Track`: `Track N` = track type / media type, `Track N Resolution` = `WxH @ fps` for video tracks (locked)
- Parse failure → `Parse Warning` + `File Size` (both locked) instead of an error

### Video — WebM / MKV (`file_type: "Video (WebM)"`)
- `matroska` crate
- `Video`: Duration (locked) · `Tags`: Title, Date (UTC) · `Encoder`: Muxing App, Writing App · `Track`: `Track <uid> (<lang>)` (locked)
- Fields are marked removable, but removal always errors (suggests `mkvpropedit` from mkvtoolnix)

### Office — DOCX/DOCM, XLSX/XLSM, PPTX/PPTM (`file_type: "Office"`)
- ZIP + string XML parsing of `docProps/core.xml` and `docProps/app.xml`
- `Core Properties` (removable): Creator, Last Modified By, Revision, Created, Modified, Title, Subject, Description, Keywords, Category, Content Status
- `App Properties`: Application, Company, Manager (removable); App Version, Pages, Words, Characters, Doc Security (locked)

---

## Inspector — Metadata display

- `MetadataPanel` groups fields by `category` in insertion order
- `CategoryGroup` header: coloured `CategoryBadge` + field count + "Click to select/deselect all" hint (only if the group has removable fields). Clicking the header toggles all removable fields in the group.
- `FieldRow`: checkbox (or 🔒 for locked fields) | key | value. Values wrap (`pre-wrap`, `break-all`) and are copyable. Locked rows are dimmed and not clickable.
- Empty field list → "No metadata found" (image-specific text mentions EXIF was removed and suggests Refetch)

---

## Inspector — Action toolbar & removal

Toolbar (`ActionToolbar.tsx`), shown when the active file is ready:

| Control | Behaviour |
|---|---|
| "N / M selected" | Selected vs. removable count |
| Select all | Selects every removable field of the active file |
| Clear | Clears the selection |
| Refetch | Re-reads metadata from disk, resets the selection, "Metadata refreshed." toast |
| Check SynthID | Images only. Confirm modal (warns the file will be uploaded to Google) → `revealItemInDir(path)` + `openUrl(SYNTHID_CHECK_URL)` (config, currently deepmind.google/synthid). The app itself sends nothing; the user uploads manually |
| **Delete Props** (danger) | Opens the save-mode modal; disabled with no selection or while saving |

Modal "Delete N selected properties":

| Option | Behaviour |
|---|---|
| **Create new file** (default) | Writes `<stem>_cleaned.<ext>` next to the original |
| **Override original file** | Writes back to the source path (red warning text: cannot be undone) |

- Image files show an extra warning: **removing any EXIF field strips the whole EXIF block** (img-parts can't edit individual tags), so camera, GPS, date etc. all go. Pixels are untouched.
- After a successful save: toast "Saved: <name>", the entry's path/name switch to the output file, and metadata is reloaded from it so the user can verify.
- Errors show in a closable `Alert` above the split view.

### Removal implementation per format

| Format | How |
|---|---|
| JPEG | Any EXIF key or `APP1` → `set_exif(None)`; `APP13 (IPTC)` → drop 0xED segments; `COM (Comment)` → drop 0xFE segments; `C2PA Manifest` → drop APP11 JUMBF segments; `XMP Packet` → drop APP1 segments with the XMP namespace prefix |
| PNG / WebP | Any EXIF key → `set_exif(None)`; `C2PA Manifest` → drop PNG `caBX` / WebP `C2PA` chunks; `XMP Packet` → drop PNG `iTXt` `XML:com.adobe.xmp` / WebP `XMP ` chunk |
| HEIC | Error "Unsupported image format" |
| PDF | Remove the selected keys from `/Info`, `doc.save()` |
| MP4 / MOV | Whole file read into memory, then byte patches: Creation/Modification Time → zero the first `mvhd` timestamps; Title/Year/Summary → rename the first `ilst` box to `free` and zero its payload |
| Office | Repack the ZIP with the selected XML tags emptied in core.xml / app.xml |
| WebM / MKV | Error (not supported) |

---

## Inspector — Security

| Threat | Mitigation |
|---|---|
| ZIP bomb | `read_entry_limited()` (office.rs): reject entries whose declared size is > 10 MB, re-check after reading |
| ZIP slip | `safe_entry_name()` (office.rs): reject absolute paths and `..` components |
| Symlink | `preflight_fs()` (mod.rs): `symlink_metadata()`; symlinks and non-regular files rejected |
| Resource exhaustion | `check_size()` with per-format limits |
| System path overwrite | `guard_output_path()` (mod.rs): blocks overwrite under `/etc/`, `/bin/`, `/sbin/`, `/usr/bin/`, `/usr/sbin/`, `/lib/`, `/usr/lib/`, `/system/`, `/windows/`, `/winnt/` |
| Code execution | Metadata code never spawns processes or evaluates content; no PDF JS, no Office macros. (The Cleaner's `get_item_size` runs `du` with the path as an argument, not via a shell.) |

---

## Cleaner — Configuration panel

- **Directory bar**: click to open a native folder picker (`open({ directory: true })`). Placeholder "Click to choose a directory to scan…"
- **Scan** button: disabled without a directory or while scanning/deleting; shows "Scanning…" with a spinner
- **Reset** button (ready / done phases): clears results, back to idle
- **Scan patterns** (`PatternEditor`): closable chips. `*`-prefixed patterns are blue with tooltip *Files ending in "…"*; others have tooltip *Directories/files named "…"*. "+" chip opens an inline input (placeholder "e.g. .cache or *.log"); Enter or blur adds it, ignoring empty strings and duplicates. Patterns are held in page state and reset to defaults when the app restarts or the page is switched.

Default patterns (`DEFAULT_PATTERNS` in `CleanerPage.tsx`, mirrored in `cleaner.rs` and `cleanup.sh`):

| Pattern | Targets |
|---|---|
| `node_modules` | JS/Node.js dependencies |
| `.DS_Store` | macOS Finder metadata |
| `build`, `dist` | Build output |
| `.cache` | General caches |
| `.gradle` | Gradle build cache |
| `.dart_tool` | Dart/Flutter tool dir |
| `__pycache__`, `.pytest_cache` | Python caches |
| `.next`, `.nuxt`, `.parcel-cache` | JS framework / bundler caches |
| `vendor` | PHP / Go dependencies |
| `Pods` | CocoaPods |
| `.idea` | JetBrains settings |
| `.flutter-plugins`, `.flutter-plugins-dependencies` | Flutter plugin files |
| `*.log`, `*.tmp` | Log and temp files |

---

## Cleaner — Scan

**Command**: `scan_directory(path, patterns)`

- Rust walks the whole tree first, then emits `cleaner:found` for each match (sorted by path), then `cleaner:complete`. The table fills in one burst after the walk; a big spinner ("Scanning directory…") shows until the first item arrives.
- Matching: exact file/dir name, or `*suffix` = ends-with. Matched directories aren't descended into. Unmatched `node_modules` / `.git` aren't descended into. Symlinks are ignored.
- **Every found item starts selected** (`selected: true`).
- If the command errors (e.g. not a directory), listeners are removed and the phase returns to `idle`.

---

## Cleaner — Size loading

**Command**: `get_item_size(path) → String` (`du -sh`, first token, `"?"` on failure)

- Each `cleaner:found` pushes the path onto a queue; up to **6** (`SIZE_CONCURRENCY`) `du` calls run at once
- Rows show a small spinner in the Size column until their size arrives
- `parseSize()` turns `"245M"` into bytes (K/M/G/T = 1024ⁿ); `null`/`"?"`/unparseable → `-1`

---

## Cleaner — Results table & sorting

`ScanResultsList.tsx` — Ant Design `<Table virtual>` with row selection, no pagination, height measured with a `ResizeObserver`.

| Column | Sort |
|---|---|
| Type (folder / file icon) | `item_type` string compare |
| Path (`relative_path`, ellipsis, tooltip = absolute path) | `localeCompare` |
| Size (monospace, amber) | `parseSize()` difference |

- Controlled sort state, **default Path ascending**
- Header clicks update the state (clicking to "no sort" is ignored, so a column always stays sorted)
- Items whose size isn't known yet have value `-1`: they sort **last when descending, first when ascending**

Sort toolbar above the table:

| Control | Description |
|---|---|
| "Sort by:" dropdown | Presets below; shows "Custom" if the current state isn't a preset; suffix icon reflects direction |
| ↑ / ↓ buttons | Set ascending / descending on the current column (active one highlighted) |

| Preset | Column | Order |
|---|---|---|
| Size ↓ (largest) | size | descend |
| Size ↑ (smallest) | size | ascend |
| Path A→Z | path | ascend |
| Path Z→A | path | descend |
| Type | type | ascend |

---

## Cleaner — Action toolbar & storage summary

Shown in the `scanning` and `ready` phases whenever there are items.

Toolbar: "Found" badge with count · "N selected" · **Select all** / **Clear** (disabled while scanning) · **Delete N items** (danger; disabled with no selection or while scanning).

Summary bar:

| Field | Computed from | Colour |
|---|---|---|
| Total found | Sum of known sizes | `#e2e8f0` |
| Selected to delete | Sum of known sizes of selected items | `#ef4444` when > 0, else `#64748b` |
| +N loading… | Count of items with unknown size (`parseSize < 0`, includes `"?"`) | `#64748b` italic |

`formatBytes()` renders bytes as "1.2 GB" / "245 MB" (one decimal under 10), or "—" for 0.

---

## Cleaner — Deletion

**Command**: `delete_items(paths) → DeleteResultItem[]`

1. **Delete N items** opens a modal: "Delete N items?" + warning "…will be permanently removed from disk. This cannot be undone."
2. **Delete permanently** → phase `deleting` (spinner "Deleting N items…")
3. Rust deletes each path: symlinks refused; missing = success ("Already removed"); dirs `remove_dir_all`, files `remove_file`. **No Trash.**
4. Phase `done`: `Result` screen. "Cleanup complete" (green check) or "Cleanup finished with errors" (amber), "✓ N items deleted" / "✗ N failed", plus one error `Alert` per failure (`<basename>: <note>`)
5. **Rescan** re-runs the scan with the same directory + patterns; **Close** resets to idle
6. If the invoke itself throws, the phase returns to `ready`

---

## Cleaner — Phase state machine

```
idle ──Scan──▶ scanning ──cleaner:complete──▶ ready ──Delete permanently──▶ deleting ──▶ done
  ▲               │ (error)                     │                                        │
  └───────────────┘◀──────────── Reset ─────────┘◀──────────── Close ────────────────────┘
                                                 done ──Rescan──▶ scanning
```

| Phase | UI |
|---|---|
| `idle` | Config panel |
| `scanning` | Config + spinner (0 items) or toolbar + summary + table |
| `ready` | Config + toolbar + summary + table |
| `deleting` | Config + spinner |
| `done` | Config + result summary |

---

## CLI — `scripts/cleanup.sh`

Bash 3.2-compatible TUI with the same default patterns. Usage `./scripts/cleanup.sh [dir]` (default `.`).

1. `find` each pattern (pruning `node_modules`/`.git`) with a spinner
2. `du -sh` each match with a progress bar
3. Alternate-screen list: `↑`/`↓` or `j`/`k` move, PgUp/PgDn/Home/End, Space toggles + advances, `a` all, `d` none, Enter delete (asks `y/N`), `r` rescan, `q`/Esc quit
4. Deletion uses `rm -rf`; prints `[OK]` / `[!!]` / `[--]` per item, then rescans

---

## Subscription / feature flags

Defined in `src/config/index.ts`; read through `useAppConfig()`.

| Tier | maxFilesPerBatch | batchRemoveAll |
|---|---|---|
| free | 10 | false |
| pro | 50 | true |
| team | 200 | true |

Local testing: `localStorage.setItem("aryber_tier", "pro")`, then reload. `batchRemoveAll` isn't wired to any UI yet.

---

## Known limitations

- HEIC: read-only (EXIF, C2PA, XMP); removal errors
- WebM/MKV: read-only
- Image EXIF removal is all-or-nothing; XMP inside APP1 is not parsed into fields (only provenance-relevant XMP properties are shown; compressed PNG `iTXt` XMP is not found)
- No offline SynthID detection exists (no public decoder or API as of 2026-11); the `SynthID` row is a metadata inference.
- C2PA removal only drops the embedded manifest. Invisible pixel watermarks (e.g. SynthID) are out of scope, and removing `C2PA Manifest` alone leaves the XMP `dcterms:provenance` link to an online copy (remove `XMP Packet` too); soft-binding lookups can still identify the image
- Image parser keyed on extension: mis-named images fail instead of showing the mismatch warning
- MP4 removal loads the whole file into RAM; `mp4` crate v0.14 rejects some non-standard MOVs (warning shown on read)
- Cleaner scan results arrive after the walk finishes, not live
- Scan patterns aren't persisted between launches
- Cleaner size uses `du` (macOS/Linux)
- No batch "remove across all files" UI
