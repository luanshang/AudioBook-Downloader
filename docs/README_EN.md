# AudioBook Downloader

A Windows audiobook manager built with Rust and CPUI. Playback uses Windows Media.

[中文 README](../README.md) · [Download Latest Release](https://github.com/luanshang/AudioBook-Downloader/releases/latest) · [All Releases & Changelogs](https://github.com/luanshang/AudioBook-Downloader/releases) · [Reqable Capture Skill](SKILL.md)

> Use this project only where you have lawful authorization. Copyright belongs to the respective rights holders.

[v0.1.4 release notes (Chinese)](../v0.1.4.md) · Smoother shelf scrolling, material controls and mouse navigation.

## Previous release preview

The screenshots and feature list describe earlier installers. The CPUI build supports spine, grid and list views, animated gradients and image backgrounds. Book tilts, video backgrounds and native blur still differ from the previous release.

### 1. 3D Realistic Bookshelf · Hover Pull-Out, Local Import & Custom Spines
> Switch between Realistic 3D, Cover Grid, and List views; 60fps hover pull-out, drag-and-drop reordering, 5 per-book poses, and one-click local audiobook folder import.

![3D Realistic Bookshelf Preview](../assets/nomo-img-09143658896d5ef5183195dc.png)

### 2. Multi-Platform Search, Tracklist & Floating Playlist Drawer
> Album cover thumbnails, auto-wrapping titles, sortable Index/Duration headers, draggable column widths, `Shift + Mouse Wheel` horizontal scroll, WSOLA `0.5x ~ 3.0x` pitch-preserving player, and floating Playlist drawer.

![Search, Tracklist and Floating Playlist Preview](../assets/nomo-img-f2dfa8b66c06c0b5994db285.png)

### 3. Batch Download Quality Selector & Encrypted Audio Auto-Downgrade
> Confirm default quality (Standard / HD / Ultra with estimated sizes) before full-album downloads, paired with automatic encrypted-audio fallback and configurable anti-throttle delays.

![Batch Download Quality Selector Preview](../assets/nomo-img-658a5fbd7f838d303fa3932d.png)

## Download & Install

Download the latest bilingual Windows installer (`AudioBook Downloader-v*-setup.exe`) from **[GitHub Releases (Latest)](https://github.com/luanshang/AudioBook-Downloader/releases/latest)**:

- Supports **Simplified Chinese** and **English**; both installer language and Light/Dark appearance follow Windows system settings by default.
- Installed builds store configuration, bookshelf data, cover cache, and logs in `%LOCALAPPDATA%\AudioBook Downloader\` with no administrator privileges required.

## Features

- **True-Transparency iOS Liquid Glass & Minimalist Hairline UI**:
  - Frameless native window with OS-level transparency (default 20% Liquid Glass opacity, frameless transparent logo, OS Light/Dark theme auto-following; switchable between **iOS Liquid Glass** and **Acrylic** with 6 accent presets).
  - Unified `1.65px` minimalist hairline vector icons, high-density antialiased 1080p corners, embedded **Leon Sans** variable font, borderless bottom player bar, and copyable toast notifications.
- **3D Realistic Bookshelf, Local Import & Safe Removal**:
  - Switch between **3D Realistic Bookshelf**, **Cover Grid**, and **List** views; 60fps hover pull-out, drag-and-drop reordering, and 5 per-book poses (Upright, Flat, Lean Left, Lean Right, Display).
  - Click **Import** in the Bookshelf to load local audiobook folders (`mp3/m4a/m4b/aac/flac/wav/ogg/opus/wma`) with natural episode sorting and automatic cover detection, then click any book to play immediately.
  - Removing a book opens a confirmation dialog asking whether to also delete local downloaded files, preventing accidental deletion.
  - Draggable translucent book editor supporting custom cover/spine URLs or local files, 8 realistic spine styles, and independent spine width, cover width, and book height controls.
- **Visual Login Config (Smart Parse) & Built-in Illustrated Guide**:
  - Quick **Login Config** button directly above **User Guide** in the left sidebar: paste raw HTTP requests, cURL commands, JSON, or Cookies into **Smart Parse** to automatically decode `%3D`, map aliases, and populate labeled key-value fields (e.g., `ClientVersion（客户端版本）`), then click **Save** to replace `config/lrts_app_auth.json` or `config/settings.json` immediately.
  - Built-in collapsible Markdown guide center with inline screenshot previews, one-click copyable prompts/code blocks, step-by-step **Manual Sniffing (MuMu Emulator + Reqable)** and **AI-Assisted Sniffing (Prompts / Reqable MCP)** tutorials, and a 7-step interactive onboarding tour.
- **Native Audio Player, Floating Playlist & WSOLA Speed**:
  - Real-time WSOLA time-stretching (`0.5x ~ 3.0x`) keeping voice pitch natural; remembers playback speed and per-track progress for both online and local audiobooks, with automatic next-episode playback.
  - Bottom player bar includes a **Playlist** button opening a floating glass queue drawer.
- **System-Wide Global Hotkeys & Mouse Side Buttons**:
  - Native Windows global hotkeys (**Global Play/Pause**, **Global Previous**, **Global Next**) that work even when minimized or in the background—left **unset by default** for conflict-free customization under *Settings → Shortcuts*.
  - Customizable in-app shortcuts and mouse side-button navigation (Back / Forward).
- **Custom Wallpapers & FFmpeg Batch Conversion**:
  - 4 built-in animated ambient wallpapers plus custom local image (`PNG`/`JPG`/`WebP`) and looping video (`MP4`/`MOV`/`WebM`) wallpapers, and a built-in FFmpeg M4A/M4B/AAC → MP3 batch converter.

## Requirements

- Windows 10/11 (64-bit)
- Rust toolchain (Edition 2024)
- Local CPUI checkout at `../../第三方库/Rust/cpui` including cpui-test. Run `cargo fetch` before building offline.
- Inno Setup 6 or 7 (`ISCC.exe`) for building the Windows installer
- Optional `ffmpeg.exe` for audio conversion (place in `assets/`, system `PATH`, or auto-download in **Settings → Environment**)

## Build, Test & Packaging

```powershell
# Run in development
cargo run

# Run unit tests and CPUI interaction tests
cargo test --offline

# Build release binary
cargo build --release --offline

# Build the bilingual Windows installer (preserves older versions in Release/)
python build\packaging\build_all.py --offline
```

The installers are written to `Release/AudioBook Downloader_v0.1.4-Lite-Setup.exe` and `Release/AudioBook Downloader_v0.1.4-Full-FFmpeg_<ver>-Setup.exe` (`Release/` is gitignored; official binaries are published on [GitHub Releases](https://github.com/luanshang/AudioBook-Downloader/releases/latest)).

## Authentication & Secrets

- Cookies, `token`, `imei`, `lrid`, `duId`, `sc`, `shield_token`, and raw packet captures are sensitive credentials. Never commit them to Git.
- Local credentials (`config/lrts_app_auth.json`, `config/settings.json`) and local raw capture samples (`docs/guide/原始请求+响应示例/`) are excluded by `.gitignore`.

## License & Disclaimer

Follow each platform's terms of service and applicable copyright laws. The project does not guarantee third-party API availability and is not responsible for how users download, store, share, or use content.
