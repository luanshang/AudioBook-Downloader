# AudioBook Downloader (Rust + Rune)

A native GPU-rendered desktop tool built with **Rust + Rune** for searching, previewing, and downloading authorized audiobook content across multiple platforms, featuring a frameless **iOS Liquid Glass** aesthetic and minimalist hairline vector icons.

[中文 README](../README.md) · [Download Latest Release](https://github.com/luanshang/AudioBook-Downloader/releases/latest) · [All Releases & Changelogs](https://github.com/luanshang/AudioBook-Downloader/releases) · [Reqable Capture Skill](SKILL.md)

> Use this project only where you have lawful authorization. Copyright belongs to the respective rights holders.

## Download & Install

Download the latest bilingual Windows installer (`AudioBook Downloader-v*-setup.exe`) from **[GitHub Releases (Latest)](https://github.com/luanshang/AudioBook-Downloader/releases/latest)**. The installer supports both **Simplified Chinese** and **English**, automatically following the OS display language by default.

- Installed builds store configuration, bookshelf data, cover cache, and logs in `%LOCALAPPDATA%\AudioBook Downloader\` so no administrator privileges are required at runtime.

## Features

- **True-Transparency iOS Liquid Glass & Minimalist Hairline UI**:
  - Frameless native window with OS-level transparency (default 20% Liquid Glass opacity; switchable between **iOS Liquid Glass** and **Acrylic** materials with customizable blur, opacity, and 6 accent presets including Graphite).
  - Floating frosted sidebar with borderless merged content area, unified `1.65px` minimalist hairline vector icons, high-density antialiased 1080p corners, embedded **Leon Sans** variable font, borderless bottom player bar, and auto-dismissing selectable toast notifications.
- **3D Realistic Bookshelf & Custom Spine Styling**:
  - Switch between **3D Realistic Bookshelf**, **Cover Grid**, and **List** views; hover pull-out animation, drag-and-drop book reordering, and per-book poses (Upright, Flat, Lean Left, Lean Right, Display).
  - Draggable translucent book editor supporting custom cover/spine URLs or local files, 8 realistic spine styles, and independent spine width, cover width, and book height controls.
- **Built-in Guide Center & Visual Login Config with Smart Parse**:
  - Home page puts **User Guide** first for one-click access; collapsible tree navigation (all expanded by default) with an inline Markdown & screenshot renderer, one-click copyable code/prompt blocks, and an interactive 7-step onboarding tour.
  - Step-by-step **Manual Sniffing (MuMu Emulator + Reqable)** and **AI-Assisted Sniffing (Prompts / Reqable MCP)** guides for all three platforms.
  - Built-in **Login Config** modal directly in the Guide page: paste raw HTTP requests, cURL commands, JSON, or Cookies into **Smart Parse** to automatically decode `%3D`, map aliases, and populate labeled key-value fields (e.g., `ClientVersion（客户端版本）`), then click **Save** to replace the target JSON keys in `config/lrts_app_auth.json` or `config/settings.json` immediately.
- **Native Audio Player with Pitch-Preserving Speed (WSOLA)**:
  - Real-time WSOLA time-stretching (`0.5x ~ 3.0x`) that keeps voice pitch natural; automatically remembers playback speed and per-track progress across restarts, with automatic next-episode playback.
- **Sortable & Resizable Track Tables + Custom Shortcuts**:
  - Album cover thumbnails and auto-wrapping titles in search results; interactive **Index / Duration** ascending/descending column sorting, draggable column width handles, and `Shift + Mouse Wheel` / horizontal scrollbar support.
  - Customizable keyboard shortcuts and mouse side-button bindings (defaults to Back/Forward navigation on mouse side buttons).
- **Multi-Platform Support, Auto-Downgrade & Batch Downloads**:
  - **LRTS**: Mobile App and WeChat Mini-Program modes, cached/fresh search, incremental *Update Tracks* and full *Refetch All*, default quality prompt before batch download, configurable download delay, and automatic fallback when encrypted audio is returned.
  - **Ximalaya**: Album URL or ID parsing, album cover display, built-in `get_sound_crypt_link` decryption, preview, and batch download.
  - **Qidian**: Book search, cover thumbnails, chapter loading, audio preview, and standalone Cookie authentication.
- **Custom Wallpapers & FFmpeg Batch Conversion**:
  - 4 built-in animated ambient wallpapers (Dark & Light) plus custom local image (`PNG`/`JPG`/`WebP`) and looping video (`MP4`/`MOV`/`WebM`) wallpapers.
  - Automatic per-album download folders and built-in FFmpeg M4A/M4B/AAC → MP3 batch converter with bitrate & speed controls.

## Requirements

- Windows 10/11 (64-bit)
- Rust toolchain (Edition 2024)
- Vendored Rune framework in `third_party/rune/` (self-contained inside the repository)
- Inno Setup 6 or 7 (`ISCC.exe`) for building the Windows installer
- Optional `ffmpeg.exe` for audio conversion (place in `assets/`, `app/resources/`, or `PATH`)

## Build, Test & Packaging

```powershell
# Run in development
cargo run

# Run unit tests and Rune headless UI tests (13 tests)
cargo test --offline

# Build release binary
cargo build --release --offline

# Build the bilingual Windows installer (preserves older versions in Release/)
python build\packaging\build_all.py --offline
```

The installer is written to `Release/AudioBook Downloader-v0.0.6-setup.exe` (`Release/` is gitignored; official binaries are published on [GitHub Releases](https://github.com/luanshang/AudioBook-Downloader/releases/latest)).

## Authentication & Secrets

- Cookies, `token`, `imei`, `lrid`, `duId`, `sc`, `shield_token`, and raw packet captures are sensitive credentials. Never commit them to Git.
- Local credentials (`config/lrts_app_auth.json`, `config/settings.json`) and local raw capture samples (`docs/guide/原始请求+响应示例/`) are excluded by `.gitignore`.

## License & Disclaimer

Follow each platform's terms of service and applicable copyright laws. The project does not guarantee third-party API availability and is not responsible for how users download, store, share, or use content.
