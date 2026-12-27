# Aryber

> macOS desktop app for Mac and project cleanup and file metadata inspection — built with Tauri 2 + React 19 + TypeScript. Everything runs locally; no network access.

## Features

- **File Metadata Inspector** — drop up to 10 images, videos, PDFs or Office documents, see their hidden metadata grouped by category, and strip the fields you select (save a `_cleaned` copy or overwrite the original)
- **Cleaner** — choose **Scan my Mac** on Overview or **Scan a folder** for project patterns and exclusions. Search, sort, select in the list or size map, and review every item before moving it to Trash. [See coverage and permissions](docs/requirements/README.md#cleaner).
- **`scripts/cleanup.sh`** — a separate terminal workflow for project folders that deletes permanently

## Requirements (macOS)

| Tool | Version | Install |
|---|---|---|
| macOS | 10.15 Catalina or later | — |
| Xcode Command Line Tools | latest | `xcode-select --install` |
| Rust | stable, ≥ 1.77.2 | `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \| sh` |
| Node.js | ≥ 20.19 (required by Vite 7) | `brew install node` |
| Yarn | 1.x (`yarn.lock` is tracked) | `npm i -g yarn` |

The Tauri CLI is a dev dependency (`@tauri-apps/cli`), so you do **not** need `cargo install tauri-cli`.

## Quick start

```bash
yarn install
yarn mac:dev          # Vite dev server + native window with hot reload
```

## Build for macOS

```bash
yarn mac:build        # release .app + .dmg for this Mac's CPU
```

Output lands in `src-tauri/target/release/bundle/`:

- `macos/Aryber.app`
- `dmg/Aryber_0.1.0_<arch>.dmg`

### All macOS scripts

| Script | What it does |
|---|---|
| `yarn mac:dev` | Run the app in development mode |
| `yarn mac:build` | Release build for the host architecture → `.app` + `.dmg` (`--ci`: headless DMG, no Finder scripting) |
| `yarn mac:build:app` | Release `.app` only, no DMG |
| `yarn mac:build:dmg-styled` | Like `mac:build`, but lets Finder lay out the DMG window (icon positions). Needs Terminal/VS Code to have **Automation → Finder** permission; otherwise it fails with `AppleEvent timed out (-1712)` |
| `yarn mac:build:debug` | Debug `.app` with devtools enabled, faster compile |
| `yarn mac:setup` | Install both macOS Rust targets (needed once for the cross-arch builds below) |
| `yarn mac:build:intel` | Release build for Intel (`x86_64-apple-darwin`) |
| `yarn mac:build:arm` | Release build for Apple Silicon (`aarch64-apple-darwin`) |
| `yarn mac:build:universal` | One universal binary that runs on both Intel and Apple Silicon |

Cross-arch builds put their bundles in `src-tauri/target/<target-triple>/release/bundle/`.

### Signing

The app is **ad-hoc signed** (`bundle.macOS.signingIdentity: "-"` in `tauri.conf.json`). That is enough to run it on the machine that built it. On another Mac, Gatekeeper will block the first launch: right-click → **Open**, or run `xattr -dr com.apple.quarantine /Applications/Aryber.app`.

For public distribution, set `APPLE_SIGNING_IDENTITY` (a Developer ID certificate) plus `APPLE_ID` / `APPLE_PASSWORD` / `APPLE_TEAM_ID` for notarization before `yarn mac:build`. Tauri uses the env vars over the config value.

## Other scripts

| Script | What it does |
|---|---|
| `yarn dev` / `yarn build` | Frontend only (Vite dev server / `tsc` + `vite build`) |
| `yarn check` | `yarn audit` + `tsc --noEmit` + ESLint + secretlint (runs on `git push` via Husky) |
| `cd src-tauri && cargo check` | Fast Rust type check |

## Tech stack

| Layer | Technology |
|---|---|
| Desktop shell | Tauri 2.12 (Rust) — plugins: dialog, fs, opener |
| UI | React 19 + TypeScript 5.8 + Ant Design 6 (system, light and dark appearance) |
| Build tool | Vite 7 |
| Metadata parsing | `kamadak-exif`, `img-parts`, `c2pa` (offline), `lopdf`, `mp4`, `matroska`, `zip` |
| CLI tool | Bash 3.2+ (macOS default) |

## Docs

| File | Audience |
|---|---|
| [docs/requirements/README.md](docs/requirements/README.md) | User guide — every feature, workflow and control |
| [docs/human/index.html](docs/human/index.html) | The same, as a styled single-page reference (open in a browser) |
| [docs/ai/concept.md](docs/ai/concept.md) | Product concept, user flows, scope |
| [docs/ai/features.md](docs/ai/features.md) | Per-feature behaviour as implemented |
| [docs/ai/technical.md](docs/ai/technical.md) | Architecture, IPC commands, types, build, extension guides |

## Recommended IDE

VS Code + [Tauri extension](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)
