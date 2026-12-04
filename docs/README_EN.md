# AudioBook Downloader (Rust + Rune)

A native GPU-rendered desktop tool built with **Rust + Rune** for searching, previewing, and downloading authorized audiobook content across multiple platforms, featuring a frameless **macOS Liquid Glass** interface.

[中文 README](../README.md) · [v0.0.2 Release Notes (中文)](../Release/更新内容_v0.0.2.md)

> Use this project only where you have lawful authorization. Copyright belongs to the respective rights holders.

## Features

- **Frameless Liquid Glass UI**: Native frameless window with Windows-style top-right controls (`─` / `□` / `✕`), translucent frosted-glass cards with specular rims, embedded **Leon Sans** variable font, and a borderless bottom player bar with live audio equalizer bars.
- **Fluid Motion**: Spring-gliding navigation pill, `blur_replace` page transitions, odometer-style rolling KPI counters, card scale transitions, and tactile press feedback.
- **Custom Dynamic & Static Wallpapers**: 4 built-in animated ambient wallpapers (Dark & Light variants) plus custom local image (`PNG` / `JPG` / `WebP`) and looping video (`MP4` / `MOV` / `WebM`) wallpapers with adjustable dim veil.
- **Overview Dashboard**: Local audiobook library scanner, download metrics, and per-platform task breakdown.
- **LRTS**: Web / WeChat Mini-Program / Mobile App auth modes, album & anchor search, paginated chapter loading (50 per page or load all), native preview, and resumable batch download (selected / range / all).
- **Ximalaya**: Album URL or ID parsing, built-in `get_sound_crypt_link` audio decryption, preview, and batch download.
- **Qidian**: Book search, chapter loading, audio preview, and standalone Cookie authentication.
- **Caching & Audio Conversion**: Persistent search/album cache with forced refresh, automatic per-album folders, built-in FFmpeg M4A/M4B/AAC → MP3 batch converter, logs, and copyright disclaimer.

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

# Clean previous builds and build the Windows installer (setup.exe only)
python build\packaging\build_all.py
```

The installer is written to `Release/AudioBook Downloader-v0.0.2-setup.exe` with both **Simplified Chinese** and **English** UI languages, automatically following the OS display language by default.

## Authentication & Secrets

- Cookies, tokens, device identifiers, signatures, and temporary audio URLs are sensitive data. Never commit them to Git.
- Keep local credentials in `config/lrts_app_auth.json` (ignored by `.gitignore`).

## License & Disclaimer

Follow each platform's terms of service and applicable copyright laws. The project does not guarantee third-party API availability and is not responsible for how users download, store, share, or use content.
