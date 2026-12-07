# AudioBook Downloader (Rust + Rune)

A native GPU-rendered desktop tool built with **Rust + Rune** for searching, previewing, and downloading authorized audiobook content across multiple platforms, featuring a frameless **macOS Liquid Glass** interface.

[中文 README](../README.md) · [Download Latest Release](https://github.com/luanshang/AudioBook-Downloader/releases/latest) · [All Releases & Changelogs](https://github.com/luanshang/AudioBook-Downloader/releases)

> Use this project only where you have lawful authorization. Copyright belongs to the respective rights holders.

## Download & Install

Download the latest bilingual Windows installer (`AudioBook Downloader-v*-setup.exe`) from **[GitHub Releases (Latest)](https://github.com/luanshang/AudioBook-Downloader/releases/latest)**. The installer supports both **Simplified Chinese** and **English**, automatically following the OS display language by default.

- Installed builds store configuration, bookshelf data, and logs in `%LOCALAPPDATA%\AudioBook Downloader\` so no administrator privileges are required at runtime.

## Features

- **Frameless Liquid Glass UI**: Native frameless window with a frosted-glass Windows caption control capsule, translucent cards with specular rims, embedded **Leon Sans** variable font, borderless bottom player bar with live equalizer bars, and auto-dismissing copyable toast notifications.
- **Native Audio Player with Pitch-Preserving Speed (WSOLA)**: Built-in real-time WSOLA time-stretching (`0.5x ~ 3.0x`) that keeps voice pitch natural across all speeds; automatically remembers playback speed and per-track playback progress across restarts.
- **Cross-Platform Bookshelf & Overview Dashboard**: Bookmark albums from LRTS, Ximalaya, and Qidian into a unified Bookshelf; view local audiobook library scans, download stats, and per-platform task breakdowns in Overview.
- **Custom Dynamic & Static Wallpapers**: Configured under *Settings → Wallpaper & Appearance*, with 4 built-in animated ambient wallpapers (Dark & Light) plus custom local image (`PNG` / `JPG` / `WebP`) and looping video (`MP4` / `MOV` / `WebM`) wallpapers.
- **LRTS**: WeChat Mini-Program (default) and Mobile App auth modes, cached/fresh search, incremental track updates (*Update Tracks*) and full refresh (*Refetch All*) without legacy 60-track truncation, native preview, and resumable batch downloads.
- **Ximalaya**: Album URL or ID parsing, built-in `get_sound_crypt_link` audio decryption, preview, and batch download.
- **Qidian**: Book search, chapter loading, audio preview, and standalone Cookie authentication.
- **Audio Conversion & Utilities**: Automatic per-album folders, built-in FFmpeg M4A/M4B/AAC → MP3 batch converter, runtime log viewer, and copyright disclaimer.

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

# Run unit tests and Rune headless UI tests
cargo test

# Build release binary
cargo build --release

# Build the bilingual Windows installer (preserves older versions in Release/)
python build\packaging\build_all.py
```

The installer is written to `Release/AudioBook Downloader-v0.0.4-setup.exe` (`Release/` is gitignored; official binaries are published on [GitHub Releases](https://github.com/luanshang/AudioBook-Downloader/releases/latest)).

## Authentication & Secrets

- Cookies, tokens, device identifiers, signatures, and temporary audio URLs are sensitive data. Never commit them to Git.
- Keep local credentials in `config/lrts_app_auth.json` (ignored by `.gitignore`).

## License & Disclaimer

Follow each platform's terms of service and applicable copyright laws. The project does not guarantee third-party API availability and is not responsible for how users download, store, share, or use content.
