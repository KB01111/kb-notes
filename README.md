# KB-Notes

A calm, local-first note-taking app for Windows, built with Rust and rust-glass Liquid Glass UI.

## Features

- Create and edit plain-text notes
- Search titles and note content
- Pin, archive, restore, and delete notes
- Automatic local saving with `Ctrl+S`
- Light and dark themes
- Native Windows Liquid Glass interface

## Run

Requirements: Windows 10/11, a DirectX 12 or Vulkan GPU and driver, and Rust 1.90 or newer.

```powershell
cargo run --release
```

The executable is written to `target\release\kb-notes.exe`.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+N` | New note |
| `Ctrl+K` | Focus search |
| `Ctrl+S` | Save now |
| `Escape` | Close the active delete confirmation |

## Storage

Notes are stored locally at `%APPDATA%\KB-Notes\notes.json`. Writes are atomic. If the file is damaged, KB-Notes preserves it as `notes.corrupt-<timestamp>.json` and starts with an empty notebook while showing a recovery message.

## Development

```powershell
rtk cargo fmt --check
rtk cargo clippy --all-targets -- -D warnings
rtk cargo test
rtk cargo build --release
```

The library is split into model, storage, application-state, and UI modules so core behavior can be tested without opening a window.

## Privacy

KB-Notes has no accounts, analytics, network services, or cloud synchronization. Note content stays on the local machine.
