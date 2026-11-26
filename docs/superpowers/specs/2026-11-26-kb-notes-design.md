# KB-Notes Design

**Date:** 2026-11-26  
**Platform:** Windows desktop  
**UI framework:** rust-glass 0.2.0  
**Backend:** Rust

## Purpose

KB-Notes is a fast, local-first notebook with a calm, minimal interface. It uses native Liquid Glass controls for navigation and actions while keeping the writing area spacious and distraction-free.

## Scope

Version 1 includes:

- Create, edit, search, pin, archive, restore, and delete notes.
- Plain-text note titles and bodies.
- Light and dark themes.
- Debounced autosave and explicit save.
- Local JSON persistence.
- Keyboard shortcuts and accessible built-in controls.

Version 1 excludes accounts, cloud synchronization, folders, notebooks, tags, reminders, Markdown preview, and rich-text formatting.

## User Experience

The default window is 1120 by 760 points with an 860 by 620 minimum. A warm neutral background and soft green/lavender gradient provide visual depth for glass refraction without distracting from note content.

The left sidebar is a floating glass panel containing the KB-Notes wordmark, a prominent new-note action, a search field, and All, Pinned, and Archived views. Below the search field, a scrollable note list shows each note's title, short body preview, updated date, and pinned state.

The main area contains the editor. Its floating glass header exposes save status, theme switching, pinning, archiving, and deletion. The title uses a larger text field and the body uses a multiline editor. Empty states explain how to create or restore a note. Deletion uses a confirmation alert.

## Interaction

- `Ctrl+N` creates and selects a new note.
- `Ctrl+K` focuses search.
- `Ctrl+S` saves immediately and shows confirmation.
- Editing updates the selected note and schedules an autosave.
- Search matches note titles and bodies case-insensitively.
- Pinned notes appear before unpinned notes, ordered by most recently updated.
- Archive removes a note from All and Pinned while retaining it in Archived.
- Restore returns an archived note to All.
- Delete permanently removes the selected note after confirmation.
- Theme choice persists with the notes.

## Data Model

A note contains a stable string ID, title, body, created timestamp, updated timestamp, pinned flag, and archived flag.

The persisted document contains a schema version, theme preference, and note array. Timestamps use Unix milliseconds so they serialize consistently. IDs are generated from a timestamp plus a process-local monotonic counter, avoiding an additional UUID dependency.

## Persistence

Notes are stored at `%APPDATA%\KB-Notes\notes.json`. Writes serialize to a temporary file in the same directory, flush it, and atomically replace the destination. The parent directory is created when needed.

At startup:

- A missing file means an empty notebook.
- A valid file is loaded and schema-checked.
- A corrupt file is preserved as `notes.corrupt-<timestamp>.json`, then replaced with an empty notebook after the UI reports the recovery.
- Persistence failures leave the in-memory note intact, surface an error status, and allow retry.

## Architecture

- `src/model.rs`: note and notebook types, ordering, search, and note mutations.
- `src/storage.rs`: Windows application-data path resolution, JSON serialization, atomic writes, load recovery, and storage tests.
- `src/app.rs`: application state, autosave orchestration, keyboard shortcuts, and theme management.
- `src/ui.rs`: rust-glass layout and widgets, including sidebar, note list, editor, toolbar, overlays, and empty states.
- `src/main.rs`: window options and application startup.

The UI renders from application state each frame and returns user intents to the state layer. Storage is synchronous because local JSON writes are small; saves are debounced to avoid excessive disk activity.

## Error Handling

User-facing failures are non-blocking and appear in the editor status area or a toast. The app never discards unsaved in-memory content because a disk write failed. Startup recovery preserves corrupt input rather than silently deleting it.

## Testing

- Unit tests cover creation, mutation, search, ordering, archive/restore, and theme serialization.
- Storage tests use isolated temporary directories and cover missing, valid, corrupt, and atomic-write behavior.
- Application tests cover save-state transitions and keyboard command mapping where practical without a window.
- The rust-glass UI is smoke-tested with a release build and, when a compatible GPU is available, a headless render.
- Final checks run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `cargo build --release`.

## Visual Direction

The interface uses generous spacing, restrained typography, soft rounded panels, and a single green accent. Glass is reserved for the sidebar, note-list container, editor toolbar, and overlays. The editor itself remains a quiet paper-like surface. Dark mode uses charcoal surfaces, soft white text, and the same accent.

## Implementation Strategy

Use native Rust subagents for independent work. The parent agent owns the shared manifest and final integration. One subagent implements and tests the model/storage backend. Another implements the rust-glass UI against the agreed interfaces. The parent integrates both, resolves API mismatches, runs verification, and fixes any defects.
