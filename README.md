# 🧹 StorageTool

> macOS desktop app for disk cleanup and file metadata inspection — built with Tauri + React + TypeScript.

## Features

- **Cleaner** — scan a folder for junk (node_modules, build dirs, caches, etc.), sort & review results with live disk sizes, then bulk-delete
- **Inspector** — drop media/document files to read all embedded metadata and strip selected fields (EXIF, IPTC, XMP, …)
- **CLI scripts** — `cleanup.sh` (interactive TUI) and `calc-size.sh` (folder size summary) for headless use

## Quick start

```bash
yarn install
yarn tauri dev
```

## Docs

See [`docs/requirements/README.md`](docs/requirements/README.md) for full feature documentation.

## Tech stack

| Layer | Technology |
|---|---|
| UI | React 18 + TypeScript + Ant Design |
| Desktop shell | Tauri v2 (Rust) |
| Build tool | Vite |
| CLI tools | Bash 3.2+ |

## Recommended IDE

VS Code + [Tauri extension](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)
