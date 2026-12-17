# MaNotes

A fast, private notes app for macOS, built with [Tauri 2](https://tauri.app) (Rust) and Vue 3.

## Features

- Notion-style block editor: `/` commands, selection toolbar, drag handles, toggles, callouts, to-do lists, code blocks
- Folders, pinned notes, instant full-text search (SQLite FTS5)
- Floating sticky notes that stay on top and sync with the main window
- Private notes encrypted with AES-256-GCM; unlock with Touch ID (Mac password fallback) or an optional PIN
- Light, dark or system theme; collapsible sidebar and note list

## Install

Download `MaNotes_<version>_aarch64.dmg` from [Releases](https://github.com/hasandotprayoga/manotes/releases/latest), open it and drag **MaNotes** to Applications. Requires macOS 12+ on Apple Silicon.

The app is not signed with an Apple Developer ID yet, so macOS blocks the first launch. Either right-click the app → **Open**, or run:

```sh
xattr -dr com.apple.quarantine /Applications/MaNotes.app
```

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
