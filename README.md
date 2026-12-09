<p align="center">
  <img src="assets/banner.png" alt="YT-DLP & FFmpeg GUI Studio Banner" width="100%">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0-blue.svg" alt="License: GPL 3.0">
  <img src="https://img.shields.io/badge/Rust-2021-orange?logo=rust" alt="Rust">
  <img src="https://img.shields.io/badge/UI-eframe%20%2F%20egui-38bdf8" alt="eframe / egui">
  <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-0078D6" alt="Platform: Windows | Linux">
</p>

<h1 align="center">YT-DLP & FFmpeg GUI Studio (<code>yt-mpeg-gui</code>)</h1>

<p align="center">
  <b>Cross-Platform Native Rust Desktop Media Downloader and Processor for Windows and Linux.</b><br>
  DOWNLOAD. EXTRACT. CONVERT. UPDATE.
</p>

---

## Key Features

- **Pure Native Rust Desktop UI (`eframe`/`egui`)**: Single lightweight executable with zero Python, Node, or WebView runtime overhead and three selectable dark accent themes (`Dark Cyan`, `Dark Purple`, `Dark Emerald`).
- **Unified & Individual Update System**:
  - **yt-dlp** (`yt-dlp/yt-dlp` GitHub Releases) with SHA-256 verification via `SHA2-256SUMS`.
  - **FFmpeg & FFprobe** (`yt-dlp/FFmpeg-Builds` GitHub Releases) with checksum verification and manifest-backed build date tracking.
  - **Self-Updating App Binary** (`hazynyx/yt-mpeg-gui` GitHub Releases) with semantic version checks, archive checksum verification, and safe in-place replacement for Windows and Linux.
  - Update each component independently or click **Update All Outdated** at once.
  - Engines are stored persistently in `~/.yt-mpeg-gui/bin/` (single source of truth, or override with a custom FFmpeg path in Settings).
- **Universal Media Downloader**: Supports YouTube, TikTok, Instagram, X/Twitter, Reddit, Twitch, Vimeo, Facebook, and 1000+ extractors supported by `yt-dlp`.
- **Media Inspection & Playlist Control**: Live thumbnail preview, uploader, duration, view count, deduplicated detected resolutions, and explicit **Single Video vs. Entire Playlist** selection.
- **Video & Audio Modes**:
  - **Video**: `Best`, `2160p`, `1440p`, `1080p`, `720p`, `480p`, `360p` into `MP4`, `MKV`, `WEBM`, `AVI`, or `MOV`.
  - **Audio Extraction**: `MP3`, `M4A (AAC)`, `FLAC`, `WAV`, `OPUS`, `AAC` at `320k`, `256k`, `192k`, or `128k`.
- **Live Pause, Resume & Cancel**: Process-tree suspension and resumption (`SuspendThread`/`ResumeThread` on Windows, `SIGSTOP`/`SIGCONT` on Linux) plus `--continue` support.
- **Batch Queue Manager**: Multi-line bulk URL importer, unique task-ID tracking (duplicate URLs supported cleanly), item reordering, retry, pause/resume/cancel, and "continue queue on error" control.
- **Subtitles, Metadata & SponsorBlock**: Embed thumbnails, metadata tags, chapter markers, subtitles (manual or auto-generated, embedded or external `.srt`/`.vtt`), and granular SponsorBlock category removal.
- **Authentication, Network & Diagnostics**: Browser cookie extraction (`chrome`, `firefox`, `edge`, `brave`, `opera`, `vivaldi`), custom `cookies.txt`, rate limiting, concurrent fragments, proxy support, extra `yt-dlp` arguments, 200-entry persistent history (`~/.yt-mpeg-gui/history.json`), and a filterable live log console with export.

---

## Pre-Built Releases (Windows & Linux)

Download the slim platform package from [GitHub Releases](https://github.com/hazynyx/yt-mpeg-gui/releases):

- **Windows (`x86_64`)**: `yt-mpeg-gui-windows-x86_64.zip` -> extract and run `yt-mpeg-gui.exe`.
- **Linux (`x86_64`)**: `yt-mpeg-gui-linux-x86_64.tar.gz` -> extract and run `./yt-mpeg-gui`.

On first launch, open **Updates / About** (or click the top-bar status badges) to install `yt-dlp` and `FFmpeg` directly into `~/.yt-mpeg-gui/bin/`.

---

## Building from Source

### Prerequisites

- Rust toolchain (`rustc` / `cargo` 1.80+ recommended)
- **Linux additional system packages** (Ubuntu/Debian):
  ```bash
  sudo apt-get install -y libgtk-3-dev libxkbcommon-dev libwayland-dev \
    libegl1-mesa-dev libgl1-mesa-dev libxcb-shape0-dev libxcb-xfixes0-dev \
    libfontconfig1-dev libx11-dev libxi-dev libxcursor-dev libxrandr-dev pkg-config
  ```

### Build & Run

```bash
git clone https://github.com/hazynyx/yt-mpeg-gui.git
cd yt-mpeg-gui

# Run tests (includes zero-emoji policy verification)
cargo test --all-targets

# Build release binary
cargo build --release

# Launch
cargo run --release
```

---

## Project Structure

```text
yt-mpeg-gui/
├── assets/                   # Embedded app icon, logo, and banner
├── src/
│   ├── main.rs               # Native eframe entry point
│   ├── app.rs                # Main application state, navigation, and event loop
│   ├── config.rs             # Backwards-compatible config.json, history.json, and manifest
│   ├── paths.rs              # Cross-platform binary locator (~/.yt-mpeg-gui/bin/) & OS openers
│   ├── process_ctrl.rs       # Cross-platform child process pause/resume/termination
│   ├── ytdlp.rs              # Argument builder, metadata JSON parser, and download worker
│   ├── updater.rs            # GitHub release checker, SHA-256 verifier, and self-updater
│   ├── theme.rs              # Dark Cyan, Dark Purple, and Dark Emerald theme palettes
│   ├── icons.rs              # Crisp egui vector icon renderer and asset decoder
│   └── ui/
│       ├── mod.rs            # Shared widgets and formatting helpers
│       ├── downloader.rs     # Downloader tab
│       ├── queue.rs          # Batch Queue tab
│       ├── history.rs        # Download History tab
│       ├── settings.rs       # Settings tab
│       ├── logs.rs           # Live Diagnostics Console tab
│       └── updater.rs        # Unified Updates & About tab
├── tests/
│   └── zero_emoji.rs         # Automated check enforcing zero emojis across source & docs
├── .github/workflows/
│   ├── ci.yml                # Automated formatting, clippy, and tests on Windows & Linux
│   └── release.yml           # Automated Windows & Linux release packaging and checksums
├── build.rs                  # Windows executable icon resource embedding
├── Cargo.toml
├── Cargo.lock
└── LICENSE                   # GNU GPL-3.0 License
```

---

## License & Third-Party Notices

This project is open-source software licensed under the **GNU General Public License v3.0 (GPL-3.0)**. See [LICENSE](LICENSE) for full terms.

- **FFmpeg**: Core FFmpeg is LGPL v2.1+; the GPL builds fetched from `yt-dlp/FFmpeg-Builds` are distributed under **GNU GPL v3.0**. FFmpeg is a trademark of Fabrice Bellard ([ffmpeg.org](https://ffmpeg.org)).
- **yt-dlp**: Dedicated to the public domain under **The Unlicense** ([github.com/yt-dlp/yt-dlp](https://github.com/yt-dlp/yt-dlp)).
- **eframe / egui**: Dual-licensed under **MIT / Apache-2.0**.
