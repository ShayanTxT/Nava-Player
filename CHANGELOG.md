# Changelog

All notable changes to Nava Player are documented here.
Format follows [Keep a Changelog](https://keepachangelog.com/); versions follow [SemVer](https://semver.org/).

## [2.0.0] — 2026-12-02

Complete native **Rust** remaster replacing the Python + PySide6 v1.0.0 architecture, reducing standalone executable size and active memory footprint by an order of magnitude while adding pro-grade audio DSP, synced lyrics, gapless/crossfade playback, playlists, and deep Windows integration.

### Added
- **Native Rust + Direct2D / DirectWrite UI** (`src/ui/`): Software-rasterized Per-Monitor V2 HiDPI rendering, crisp procedural vector icons, responsive Mini-Player (`Ctrl+M`), full English LTR & Persian RTL layout mirroring, and automated `--shots` PNG showcase rendering.
- **WASAPI + Symphonia + MediaFoundation Audio Engine** (`src/audio/`): Lock-free 1 MB SPSC sample ring buffer, live audio device enumeration/switching, true gapless track pre-opening, smooth configurable crossfade (`0s`–`12s`), and `IMFSourceReader` Windows codec fallback (`Opus`, `WMA`, and system codecs).
- **10-Band Equalizer & Audio DSP** (`src/audio/dsp.rs`): Zero-allocation RBJ biquad filters (`31.25 Hz`–`16 kHz`), Preamp slider, 7 presets (`Flat`, `Warm Cozy`, `Bass Boost`, `Vocal Clarity`, `Electronic`, `Acoustic`, `Late Night`), playback speed (`0.5x`–`2.0x`), ReplayGain tag normalization, soft peak limiter, and smooth sleep-timer fade-out.
- **36-Bar Real-Time FFT Spectrum Visualizer** (`src/audio/analyzer.rs`): 1024-point Hann-windowed `rustfft` spectrum with peak-hold bars.
- **Synced & Embedded Lyrics** (`src/library/tags.rs`): Supports sidecar `.lrc` files and embedded lyrics tags with real-time active-line highlight and click-to-seek.
- **Multi-Folder Persistent Library** (`src/library/`): Incremental delta scanner backed by `library_v2.bin` binary cache and bounded `96x96`/`480x480` disk cover-art cache (`art_cache/`), plus **Tracks**, **Albums**, **Artists**, **Favorites**, **Playlists** (with `.m3u` import/export), **Queue** (`Play next`, `Add to queue`), and 7 sort modes.
- **6 Built-In Themes** (`src/theme.rs`): Coffee & Caramel, Midnight Forest, Indigo Night, Warm Sunset, Obsidian Gold, and Nord Mist (plus dynamic theme-tinted tray vinyl icon).
- **Windows Shell Integration** (`src/windows_ext/`): `SystemMediaTransportControls` (SMTC lock-screen / media overlay with album art), `ITaskbarList3` progress & thumbnail transport buttons, DWM dark titlebar & rounded corners, single-instance `WM_COPYDATA` folder/file forwarding, and native COM folder/file pickers.

### Changed
- **Dramatically Lower Resource Footprint**:
  - Standalone `Nava.exe` shrunk from ~50+ MB (PyInstaller) down to **`5.57 MiB`** (`5,843,456` bytes) with zero external runtime dependencies.
  - Memory usage dropped from `152.6 MB` Working Set (`89.7 MB` Private) in v1.0.0 idle to **`13.21 MB`** WS (`2.80 MB` Private) in `--diagnose`, **`54.2 MB`** WS (`26.3 MB` Private) during active playback, and **`1.6 MB`** Working Set in background tray playback.
- **Backward-Compatible Settings Migration**: Automatically migrates v1.0.0 `folder` into multi-folder `folders` in `%APPDATA%\NavaPlayer\config.json`.
- **Toolchain & CI**: Switched `build.bat` and `.github/workflows/build-windows-exe.yml` from Python/PyInstaller to Rust (`cargo test` + `cargo build --release`).

### Removed
- Removed Python runtime, PySide6/Qt dependencies, and legacy `nava/`, `tools/`, `main.py`, `Nava.spec`, `requirements.txt`, and `screenshots/03-menu-en.png`.

## [1.0.0] — 2026-10-14

First public release. 🎉

### Added
- Folder-based music library: pick a folder (or drag & drop it) and Nava scans every audio file,
  optionally including subfolders. Scanning runs on a worker thread and streams results, so the UI never freezes.
- Metadata, duration and album art via [mutagen](https://mutagen.readthedocs.io/):
  embedded artwork (ID3 / FLAC / MP4 / WMA / Vorbis) and `cover.jpg` / `folder.jpg` fallbacks.
- Playback engine on QtMultimedia: play/pause, next/previous, click-to-seek bar with hover time preview,
  volume + mute, shuffle, and repeat off / all / one.
- **Background playback**: closing the window hides it to the system tray; the tray menu has
  play/pause, next, previous, show/hide and quit. `Ctrl+Q` still quits for real.
- Cozy, modern UI with four themes: Coffee & Caramel, Midnight Forest, Indigo Night, Warm Sunset.
- Bilingual interface — **English (default)** and **Persian** with a full right-to-left layout.
- Custom-painted track list with rounded rows, hover states, album thumbnails and an animated "equalizer" for the playing track.
- Round cover widget with a spinning-vinyl fallback for tracks without artwork; responsive layout for compact windows.
- Search, shortcuts (`Space`, `← →`, `↑ ↓`, `Ctrl+O/F/S/R/Q`, `Esc`) and hardware media keys.
- "Run at Windows startup" toggle, "Always on top", and a dark Windows title bar.
- `--diagnose` (audio device report + decode test) and `--smoketest` (end-to-end playback check) command-line switches.
- PyInstaller spec (`Nava.spec`), one-click `build.bat`, multi-size `nava.ico` generator,
  screenshot tooling and a GitHub Actions workflow that builds `Nava.exe` on Windows runners.

[2.0.0]: https://github.com/ShayanTxT/Nava-Player/compare/v1.0.0...v2.0.0
[1.0.0]: https://github.com/ShayanTxT/Nava-Player/releases/tag/v1.0.0
