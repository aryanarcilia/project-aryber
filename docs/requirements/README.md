# Aryber — User Guide

A macOS desktop app for inspecting and stripping file metadata, and for cleaning build artifacts and caches out of project folders. Built with **Tauri 2 + React + TypeScript**; everything runs locally.
It also ships a Bash TUI (`scripts/cleanup.sh`) for doing the cleanup from a terminal.

---

## Overview

| Tool | Type | Description |
|---|---|---|
| **File Metadata Inspector** | Desktop app page | Drop media/document files to read and strip embedded metadata |
| **Cleaner** | Overview and Cleaner | Scan Mac data or a project folder, review matches and move selections to Trash |
| **Display** | Desktop app page | Turn off the MacBook screen while an external display is active and resume after unlock |
| **Fan Control** | Desktop app page | Inspect sensors and save fan curves. Hardware control requires the local fan helper |
| `scripts/cleanup.sh` | Bash CLI | Interactive terminal UI for the same scan-and-delete workflow |

---

## Desktop app

### Requirements

- macOS 10.15 or later (Intel or Apple Silicon)
- Xcode Command Line Tools (`xcode-select --install`)
- Rust stable ≥ 1.88 (`rustup`)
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

Open **Overview** to scan your Mac, scan a project folder or inspect files. Use the button at the top left to show or hide sidebar labels. Switching tools keeps the current files, scan results and selections.

**Activity** lists the last 100 inspections, saves, scans and cleanups in this session. Clear it at any time. Closing the app discards the activity list. Use **Settings** to toggle interface animations.

### Appearance

By default, Aryber follows the macOS appearance, including scheduled changes. Use the sun or moon in the top right to switch between **Light** and **Dark**. The choice is saved on this Mac. Choose **Settings → Appearance → System** to follow macOS again.

---

## File Metadata Inspector

Drop one or more files to see every metadata field they carry, then strip the ones you choose.

### Supported files

Format is detected from the file's content (magic bytes), not its name.

| Type | Extensions | What you can see | What you can remove |
|---|---|---|---|
| Images | jpg, jpeg, png, webp | All EXIF tags (camera, GPS, dates, exposure…); JPEG segments (JFIF, EXIF/XMP, ICC, IPTC, Adobe, comment) | EXIF (all-or-nothing), JPEG IPTC and comment segments |
| HEIC | heic, heif | Read-only EXIF when available | — |
| PDF | pdf | Every Info entry (Author, Creator, Producer, Title, dates…), plus PDF version and page count (read-only) | Any Info entry |
| Video | mp4, mov, m4v | Duration, creation / modification time, Title / Year / Summary tags, tracks | Creation/modification time, tags |
| Video | webm, mkv | Duration, title, date, muxing/writing app, tracks | Not supported yet |
| Office | docx, xlsx, pptx (+ docm, xlsm, pptm) | Creator, last modified by, revision, dates, title, subject, keywords, company, manager, app version, page/word counts | Core properties, Application, Company, Manager |

If a file's content doesn't match its extension, an **Extension Mismatch** warning appears at the top of the list.

### Workflow

1. **Add files**: drag files onto the window, or click the drop zone to pick them
   - Up to **10 files** in total (free tier). Over the limit you get a warning and only the files that fit are added.
   - Files already in the list are skipped with an info message
2. **Pick a file** in the left list. Icons: spinner = loading, red ! = error, green ✓ = ready, plus an orange badge with the number of fields you've selected.
3. **Review metadata**: fields are grouped by category
   - ☑ removable fields have a checkbox
   - 🔒 locked fields (duration, page count, etc.) can't be removed
   - Click a category header to select or deselect every removable field in it
   - Values can be copied
4. **Select fields**: tick them individually, or use **Select all** / **Clear**
5. **Remove fields**: opens a dialog asking how to save
   - **Create new file** (default): writes `filename_cleaned.ext` next to the original
   - **Overwrite original file**: rewrites the source file. This can't be undone.
6. **Verify**: the app reloads the saved file so you can see the fields are gone

> **Images:** EXIF is stored as one block. Removing *any* EXIF field removes *all* of them (camera, GPS, date taken…). The dialog warns you about this. Image pixels are never changed.

### Toolbar

| Control | Description |
|---|---|
| N / M selected | Fields selected vs. removable fields |
| Select all | Select every removable field in the active file |
| Clear | Deselect everything |
| Refetch | Re-read the file from disk |
| Remove fields | Open the save dialog (needs at least one field selected) |

The × on a file row only removes it from the list. The file on disk is untouched.

---

## Cleaner

Start from **Overview** or **Cleaner**. Both entry points use one scan and one selection. Returning to Overview during a scan lets you reopen it without starting over.

### Scan my Mac

**Scan my Mac** needs no folder picker. Use **Scan options** beside the buttons to change the large-file threshold (100 MB by default) or exclude connected drives. The ring shows startup disk capacity only.

For broader access, click **Full Disk Access** before scanning, enable the installed Aryber app in **System Settings → Privacy & Security → Full Disk Access**, and reopen the app if prompted. This is optional. [macOS controls file access](https://support.apple.com/guide/security/secddd1d86a6/web) and can ask for additional permissions. The scan runs with your account's privileges and reports entries it could not access.

- Scans your home, shared and custom data folders, plus visible writable local volumes by default. It skips the OS, other local accounts, apps, common backup and media libraries, Git internals, symbolic links and most private Library data.
- Checks Downloads for installers, plus files over the threshold, temporary files, logs, app and developer caches, Xcode DerivedData and archives, Pods, Android/Gradle builds, JavaScript dependencies and outputs, Swift and Rust build products.
- Only diagnostic logs below the size threshold and recognized tool caches older than 30 days are preselected. A recent file inside a cache disqualifies it. Review suggestions before removing anything. Keep [archives of distributed builds](https://developer.apple.com/documentation/xcode/building-your-app-to-include-debugging-information) for their crash symbols. Check [Pods](https://guides.cocoapods.org/using/using-cocoapods.html) for local changes. Removing dependencies and [Gradle caches](https://docs.gradle.org/current/userguide/directory_layout.html) can require new downloads or builds.

### Scan a folder

1. Click **Scan a folder** and **Choose folder**. Enable **Include large files** to combine the threshold with project patterns.
2. In **Scan scope**, keep **All folders** and exclude branches, or use **Only selected** to start from specific subfolders. Exclusions protect descendants even if their parent matches. **Use scope** keeps your choices until you change roots.
3. In **Edit patterns**, filter or select tags, remove them, or paste names and suffixes. Use **Undo**, **Clear all** or **Restore defaults** as needed. Pattern edits last for the current session.
4. Click **Run scan**. Folder matches start unchecked. **Stop** cancels either scan.

### Check for open files

Both scan modes check for open files and working directories. Click **In use** to see affected matches. A lock in the list or size map opens the process details, including names, process IDs and a sample path inside the folder when available. Search also accepts an app name or PID.

The lock excludes a match from suggestions, bulk selection and Trash. Finish the work or close the app yourself, then click **Check again**. This refreshes process information without repeating the disk scan. Released items remain unchecked. Rescan if the files changed.

Aryber checks again at cleanup and periodically during longer batches. Newly detected matches are skipped and listed in the summary. Process visibility depends on macOS permissions and files can open between checks. If the check fails, cleanup pauses. Aryber never quits an app to release a file.

### Review and clean

1. Filter by category or path and sort by size, path, category, type or modification date. Use the Finder icon to check the original. Toggle items in the list or size map. The map highlights the nine largest matches in view and groups the rest.
2. **Select visible** adds just the filtered matches. **Clear all** also clears hidden selections. **Suggested** restores the initial recommendations. A locked item could not be measured completely and cannot be selected.
3. **Review** lists every selected path, including hidden matches. Uncheck or recheck items here. Close related applications and confirm **Move to Trash** only when ready. Folders include all contents. Changed or inaccessible items may be skipped. Inspect failures and **Rescan** as needed.
4. Recover items from Trash before emptying it. [Storage is reclaimed after emptying Trash](https://support.apple.com/en-us/102624). Allocated sizes are estimates because disks may share blocks. The desktop app never empties Trash. The standalone CLI still deletes permanently.

### How folder matching works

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
| `build`, `dist`, `target`, `.build` | Build output |
| `*.xcarchive` | Xcode archives |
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

### Results and storage

- Sort the list by **Size**, **Path** or **Type**. Use the arrow to reverse direction. The largest items appear first by default.
- The size map displays up to nine individual matches and groups the rest. Larger bubbles represent larger items, with a minimum size to keep small items clickable. Click a bubble to toggle its checkbox. Hover to see the full path and size.
- Choose **List view** or click the grouped bubble to give the list the full window width. **Size map** restores the split view.
- **Total found** includes all measured sizes. The bar shows how much of that total is selected. The bottom bar shows the number selected and their known size. Pending or unavailable sizes are excluded.
- Use the back arrow to pick another folder or edit patterns. The refresh button rescans the current folder.

---

## Menu bar

The Aryber icon in the macOS menu bar stays available when you close the Aryber window. The CPU temperature and the speed of the fastest fan appear beside it and refresh about every two seconds. Open the menu for CPU and GPU temperatures and each fan’s speed and mode. Turn off **Show Temperature and Fan Speed** to keep only the icon. **Open Aryber** shows the previous page. **Open Fan Control** opens Aryber’s fan settings. The menu also includes the built-in display switch, **Keep Off After Unlock**, **Display Settings** and **Quit Aryber**.

## Open at login

An app installed in Applications opens at login by default and stays in the menu bar with its window hidden. Turn this off with **Open at Login** in the menu bar or **Settings**. Aryber restores the last applied fan curve, the built-in display choice, the page you had open and the sidebar. The display turns off again only if **Keep off after unlock** is on, the 15-second test has succeeded and an external display has been active for five seconds. Turning the display back on yourself cancels this. Inspected files, scan results and edited patterns are not kept.

## Display

Quit standalone DisplayOff before using Aryber to switch displays. Connect an external display and use **Test for 15 seconds**. After the built-in display turns back on successfully, turn it off again for normal use. **Keep off after unlock** is enabled by default. Aryber waits for an active unlocked session and a stable external display before switching back. Reconnecting a dock can take a few seconds.

Use **Turn back on** or choose **Turn On Built-in Display** from the menu bar for recovery. While macOS is switching displays, Aryber disables repeated requests and continues processing window events. Disconnecting the external display or quitting Aryber also triggers recovery. This feature depends on private macOS display APIs and may be unavailable on some releases.

## Fan Control

**Per fan** gives each fan its own section with live RPM and a separate saved profile. **All fans** uses the range shared by all fans. Choose **CPU °C**, **GPU °C** or **CPU %** and select a temperature sensor when available. Drag the two handles on each bar to set the input range and RPM limits, or enter exact values. Expand **All sensors** to review individual temperature readings. The preview interpolates between the endpoints and clamps values outside the range. **Save curve** stores this profile locally for the selected fan group. It does not activate control. The experimental helper supports one active profile at a time.

A build from `yarn mac:build:app` supports monitoring and preview. To enable control on your own Mac, quit Aryber and run `./scripts/install-local.sh`. It builds Aryber, copies it to Applications and installs an experimental fan helper after asking for your password. No Apple certificate is needed. It supports Intel MacBookPro16,2 on macOS 13 or newer. The helper only accepts the exact build it was installed with, so run the script again after each rebuild. Use `./scripts/install-local.sh --uninstall` to remove the helper. See the [native component notes](../../src-tauri/native/README.md). **Apply** requires an approved helper, live sensors and automatic fan modes. Return the current fan utility to automatic and quit it before attempting control. **System Auto** releases fans acquired by Aryber. Opening a conflicting fan utility, sleeping, or losing sensor data can end a session. After you apply a curve, Aryber restores it when the app opens or the Mac wakes, once the readings have been stable for five seconds. Choose **System Auto** to stop restoring it. A curve that ended because of heat or missing readings is not reapplied until the next launch or wake.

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
├── pages/          InspectorPage.tsx, CleanerPage.tsx, HardwarePage.tsx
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
├── cleaner.rs      browse_folders, scan_directory, cancel_job, trash_items, get_default_patterns
├── hardware.rs     Swift bridge to display control and sensors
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
| Rust | stable ≥ 1.88 |
| Tauri | 2.12 (stable) |
