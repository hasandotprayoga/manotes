# MaNotes

A fast, private notes app for macOS, built with [Tauri 2](https://tauri.app) (Rust) and Vue 3.

## Features

- Notion-style block editor: `/` commands, selection toolbar, drag handles, toggles, callouts, to-do lists, code blocks
- Folders, pinned notes, instant full-text search (SQLite FTS5)
- Floating sticky notes that stay on top and sync with the main window
- Private notes encrypted with AES-256-GCM; unlock with Touch ID (Mac password fallback) or an optional PIN
- Light, dark or system theme; collapsible sidebar and note list

## Development

```sh
pnpm install
pnpm tauri dev      # run in development
pnpm tauri build    # build MaNotes.app and a .dmg
```

Notes live in `~/Library/Application Support/app.manotes.desktop/manotes.db`.

## Keyboard shortcuts

| Shortcut | Action |
|---|---|
| ⌘N | New note |
| ⇧⌘N | New sticky note |
| ⌘F | Search |
| ⌘\ / ⇧⌘\ | Toggle sidebar / note list |
| ⌘K | Add a link to the selection |
