# Changelog

All notable changes to `yt-mpeg-gui` are documented in this file.

## [2.0.2] - 2026-12-12

### UI & Layout Fixes
- Rebuilt the Downloader middle section so `3. Download Options` sits side-by-side to the right of `2. Link Information` on desktop widths (`>= 780px`), falling back cleanly to stacked layout on narrower windows.
- Dynamically synchronized `2. Link Information` and `3. Download Options` card heights and tightened internal spacing so options and progress cards fit without clipping.
- Fixed the bottom status bar `Total Progress:` bar collapsing into a circle and truncated long status messages so progress remains visible.

### Download Engine & Standalone Fixes
- Fixed a Windows non-UTF-8 (`CP_ACP` / `cp932`) stdout/stderr pipe bug where fullwidth characters in `yt-dlp` output caused line reading to abort and crash downloads with `[Errno 22] Invalid argument`.
- Added rotating persistent file logging to `~/.yt-mpeg-gui/yt-mpeg-gui.log` and improved `yt-dlp` error summary reporting.
- Improved JavaScript runtime detection (`deno`, `node`, `bun`, `qjs`) across `~/.yt-mpeg-gui/bin/`, the application directory, current working directory, `PATH`, and common Windows/Unix install and shim locations.
- Auto-selected `custom_file` when manually entering a `cookies.txt` path in Settings and added missing-cookie warnings.
- Statically linked the Windows MSVC CRT (`+crt-static`) across Windows MSVC targets so release executables remain standalone without requiring `VCRUNTIME140.dll`.

## [2.0.1] - 2026-12-09

### Bug Fixes
- Restored real-time `yt-dlp` progress streaming (`--progress --no-quiet --no-simulate`) and switched metadata capture to JSON-encoded fields so titles containing `|` parse accurately.
- Skipped `--embed-thumbnail` with a warning on incompatible containers (`webm`, `avi`, `wav`, `aac`) to prevent post-processing failures.
- Enabled immediate process-tree termination on Cancel and prevented Batch Queue tasks from starting between items while paused.
- Fixed Linux self-update relaunch path handling when replacing a running executable and enforced strict SHA-256 verification against published checksum manifests.
- Synced embed checkboxes on Settings save, cleared stale thumbnails on History re-download, prevented Paste/Enter from re-triggering Analyze during active downloads, and wrapped long row labels in Queue, History, and Updates views.

## [2.0.0] - 2026-12-09

### Major Changes
- Rebuilt the entire application from Python/PyQt6 to a pure native Rust desktop application using `eframe` / `egui`.
- Added cross-platform **Windows (`x86_64`)** and **Linux (`x86_64`)** slim standalone releases with SHA-256 `checksums.txt`.
- Rebuilt the unified updater with independent check/update/reinstall controls for `yt-dlp`, `FFmpeg`, and the `yt-mpeg-gui` application itself, plus **Update All Outdated**.
- Added three selectable dark themes (`Dark Cyan`, `Dark Purple`, `Dark Emerald`), crisp custom vector icons, and enforced a zero-emoji policy across the entire app, tests, and documentation.
- Preserved backwards compatibility with existing `~/.yt-mpeg-gui/config.json`, `~/.yt-mpeg-gui/history.json`, and `~/.yt-mpeg-gui/bin/` layouts while adding playlist vs. single-video selection and unique task-ID batch queue tracking.

## [1.0.1] - 2026-08-28
- Hotfix for legacy Python/PyQt6 startup crash (`libshiboken` object deletion during initial update check).

## [1.0.0] - 2026-08-21
- Initial standalone Windows Python/PyQt6 release.
