<div align="center">

<img src="screenshots/00-icon.png" width="110" alt="Nava Player icon" />

# Nava Player v2.0

**Ultra-lightweight, native Rust offline music player for Windows 10/11**  
*Bilingual English & Persian (فارسی RTL) · Direct2D · WASAPI · 10-Band EQ · Synced Lyrics*

[English](README.md) · [فارسی (Persian)](README.fa.md) · [**Download Nava.exe (v2.0.0)**](https://github.com/ShayanTxT/Nava-Player/releases/download/v2.0.0/Nava.exe) · [Releases](https://github.com/ShayanTxT/Nava-Player/releases/latest) · [Changelog](CHANGELOG.md) · [Build Guide](HOWTO-build-exe.md)

[![Download Nava.exe](https://img.shields.io/badge/Download-Nava.exe%20v2.0.0%20(5.58%20MiB)-d2803f?style=for-the-badge)](https://github.com/ShayanTxT/Nava-Player/releases/download/v2.0.0/Nava.exe)
[![License: MIT](https://img.shields.io/badge/License-MIT-e8a87c.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011%20x64-d2803f.svg)](#)
[![Built with Rust](https://img.shields.io/badge/Built%20with-Rust%20%2B%20Win32%20%2B%20Direct2D-e8a87c.svg)](Cargo.toml)

</div>

---

**Nava Player v2.0** is a ground-up native **Rust** remaster of Nava Player — built directly on Win32, Direct2D, DirectWrite, WASAPI, Symphonia, and MediaFoundation with **no Chromium, no Electron, no Qt, and no Python runtime**.

Compared to v1.0.0 (Python + PySide6), Nava v2.0 delivers a full DSP equalizer, real-time FFT spectrum visualizer, synced `.lrc` lyrics, gapless & crossfade playback, multi-folder library indexing, playlists, Windows SMTC & taskbar controls — inside a single **`5.57 MiB`** `Nava.exe` that shrinks to **`1.6 MB`** working set in the system tray.

---

## Performance & Footprint (v1.0.0 vs v2.0.0)

Measured on Windows 11 x64 using Nava's built-in `--diagnose` and `--smoketest` harnesses:

| Metric | v1.0.0 (Python + PySide6) | v2.0.0 (Native Rust) | Improvement |
| --- | --- | --- | --- |
| Standalone `Nava.exe` size | ~50+ MB (PyInstaller bundle) | **`5.57 MiB`** (`5,843,456` bytes) | **~9× smaller** |
| Startup / `--diagnose` memory | `152.6 MB` Working Set (`89.7 MB` Private) | **`13.21 MB`** Working Set (`2.80 MB` Private) | **~11× less WS / ~32× less Private** |
| Active playback (GUI + WASAPI + D2D + FFT) | `152.6 MB`+ idle | **`54.2 MB`** Working Set (`26.3 MB` Private) | **~3× less active RAM** |
| Background tray playback (audio running) | Heavy Qt resident process | **`1.6 MB`** Working Set (`26.3 MB` Private) | **Instant trim on minimize to tray** |
| Cold startup time | Multi-second Python unpack | **Instant native launch** | **Immediate** |

---

## Screenshots

| Playing View (Coffee & Caramel — EN) | 10-Band Equalizer & DSP |
| :---: | :---: |
| ![Playing View](screenshots/01-playing-en.png) | ![Equalizer View](screenshots/03-equalizer-en.png) |
| **Midnight Forest Theme** | **Full Persian RTL Layout (فارسی)** |
| ![Midnight Forest](screenshots/02-theme-forest-en.png) | ![Persian UI](screenshots/04-persian-ui.png) |
| **Clean Welcome / Empty State** | **Compact / Mini-Player Friendly Layout** |
| ![Empty State](screenshots/05-empty-state-en.png) | ![Compact Mode](screenshots/06-compact-en.png) |

---

## Key Features

### Pure Native Audio Engine & DSP
- **WASAPI Playback via `cpal`**: Lock-free 1 MB SPSC audio ring buffer and live output device switching.
- **Broad Format Support**: Pure Rust **Symphonia** decoders plus Windows **MediaFoundation** (`IMFSourceReader`) fallback:
  `MP3`, `M4A`, `M4B`, `MP4`, `AAC`, `FLAC`, `WAV`, `OGG` / `OGA`, `Opus`, `WMA`, `AIFF`, `APE`, `WavPack (.wv)`, `MKA`.
- **Gapless Playback & Crossfade**: Pre-opens the next track seamlessly for zero-gap transitions, or mixes smooth crossfades from `0s` to `12s`.
- **10-Band RBJ Biquad Equalizer**: Interactive `31 Hz` – `16 kHz` bands + Preamp + 7 built-in presets (`Flat`, `Warm Cozy`, `Bass Boost`, `Vocal Clarity`, `Electronic`, `Acoustic`, `Late Night`).
- **Playback Speed, ReplayGain & Sleep Timer**: Variable playback speed (`0.5x` – `2.0x`), automatic Track/Album ReplayGain normalization, soft limiter, and smooth-fade sleep timer.
- **36-Bar Real-Time Spectrum Analyzer**: 1024-point Hann-windowed `rustfft` visualizer with smooth peak-hold indicators.

### Fast Library, Lyrics & Queue Management
- **Multi-Folder Persistent Index**: Instant startup using `%LOCALAPPDATA%\NavaPlayer\library_v2.bin` with async incremental delta scanning (`mtime` + `size`).
- **Bounded Cover-Art Cache**: Extracts embedded artwork or folder images (`cover.jpg`, `folder.jpg`, etc.) into `%LOCALAPPDATA%\NavaPlayer\art_cache\` (`96x96` thumbnails & `480x480` hero artwork) with tight LRU memory bounds.
- **Rich Browsing Tabs**: Switch effortlessly between **Tracks**, **Albums**, **Artists**, **Favorites**, **Playlists**, and live **Queue**.
- **Playlists & M3U Support**: Create, rename/delete playlists, reorder/add via context menu (`Play next`, `Add to queue`, `Add to playlist`), and import/export `.m3u` files.
- **Synced & Embedded Lyrics**: Automatically loads sidecar `.lrc` files or embedded lyrics tags, highlights the active line in real time, and supports click-to-seek.
- **Instant Search & 7 Sort Modes**: Filter tracks, artists, and albums live (`Ctrl+F`), and sort by **Folder & Album**, **Title**, **Artist**, **Album**, **Duration**, **Most played**, or **File modified**.

### Crafted UI & Deep Windows Integration
- **Direct2D + DirectWrite Rendering**: Software rasterized Direct2D for crisp Per-Monitor V2 HiDPI text/vector art without bloating GPU driver RAM.
- **6 Curated Themes**: `Coffee & Caramel`, `Midnight Forest`, `Indigo Night`, `Warm Sunset`, `Obsidian Gold`, and `Nord Mist`.
- **Bilingual English & Persian (فارسی)**: One-click toggle switching language labels and mirroring the entire layout cleanly for RTL.
- **Compact Mini-Player (`Ctrl+M`)**: Always-on-top mini bar with cover art, seek bar, transport controls, and track info.
- **Windows Native Shell**:
  - **System Tray** with dynamic theme-tinted vinyl icon and quick playback menu.
  - **SMTC (`SystemMediaTransportControls`)**: Shows track metadata, album art, and play/pause/next/prev controls on the Windows lock screen and media flyout.
  - **Taskbar Progress & Thumbnail Toolbar (`ITaskbarList3`)**: Playback progress bar and Prev/Play-Pause/Next buttons directly on taskbar hover.
  - **Global Media Keys & Single-Instance**: Hardware media keys (`Play/Pause`, `Next`, `Prev`, `Stop`) plus forwarding double-clicked folders/audio files to the running window via `WM_COPYDATA`.
  - **Auto-Start Option**: Toggle launching with Windows via `HKCU` Registry.

---

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Space` | Play / Pause |
| `Left` / `Right` | Seek backward / forward 5 seconds |
| `Up` / `Down` | Volume +4% / -4% |
| `Ctrl+O` | Add music folder |
| `Ctrl+F` | Focus search box |
| `Ctrl+S` | Toggle Shuffle |
| `Ctrl+R` | Cycle Repeat mode (Off / All / One) |
| `Ctrl+E` | Open Equalizer & DSP panel |
| `Ctrl+L` | Open Lyrics panel |
| `Ctrl+M` | Toggle Mini-Player mode |
| `Ctrl+Q` | Quit Nava Player |
| `Esc` | Clear search / hide to tray |
| Media Keys | Play/Pause, Next, Previous, Stop (global) |

---

## CLI Options & Diagnostics

```bat
Nava.exe                              :: Launch Nava Player (or bring existing instance to front)
Nava.exe "D:\Music"                   :: Add/open a folder or play an audio file immediately
Nava.exe --autostart                  :: Start according to autostart visibility preference
Nava.exe --minimized | --tray         :: Start hidden in the system tray
Nava.exe --diagnose                   :: List WASAPI devices, verify WAV decoding, print RAM usage
Nava.exe --smoketest "D:\Music"       :: Run automated scan, playback & tray-trim verification
Nava.exe --shots screenshots [dir]    :: Render UI showcase screenshots headlessly
```

---

## Configuration & Cache Locations

Nava v2.0 automatically preserves your v1.0 `folder` setting when upgrading:

- **Config**: `%APPDATA%\NavaPlayer\config.json`
- **Playlists**: `%APPDATA%\NavaPlayer\playlists.json`
- **Library Cache**: `%LOCALAPPDATA%\NavaPlayer\library_v2.bin`
- **Cover Art Cache**: `%LOCALAPPDATA%\NavaPlayer\art_cache\`

---

## Building from Source

Install [Rust](https://rustup.rs/) + Visual Studio C++ Build Tools, then run:

```bat
build.bat
```

Or manually with Cargo:

```powershell
cargo test --locked
cargo build --release --locked
.\target\release\Nava.exe --diagnose
```

See [HOWTO-build-exe.md](HOWTO-build-exe.md) for detailed instructions and GitHub Actions release builds.

---

## Project Layout

```text
Nava-Player/
├── Cargo.toml                 # Crate dependencies & LTO/stripped release profile
├── Cargo.lock                 # Reproducible dependency lockfile
├── build.rs & app.manifest    # Embeds nava.ico, version 2.0.0.0 & PerMonitorV2 HiDPI manifest
├── build.bat                  # One-click test, build & dist\Nava.exe packaging script
├── assets/diag-tone.wav       # Built-in reference test tone for --diagnose & --smoketest
├── screenshots/               # Showcase screenshots rendered via --shots
└── src/
    ├── main.rs                # Entry point, single-instance IPC, --diagnose/--smoketest/--shots
    ├── config.rs              # Settings & playlists persistence (v1 -> v2 migration)
    ├── theme.rs               # 6 curated color themes
    ├── i18n.rs                # English & Persian translations + formatting
    ├── audio/
    │   ├── mod.rs             # cpal WASAPI engine, 1 MB SPSC ring buffer, gapless & crossfade
    │   ├── decoder.rs         # Symphonia + MediaFoundation fallback + speed/rate resampler
    │   ├── dsp.rs             # Lock-free 10-band RBJ biquad EQ, ReplayGain, limiter & presets
    │   └── analyzer.rs        # 1024-pt Hann-windowed rustfft 36-bar spectrum analyzer
    ├── library/
    │   ├── mod.rs             # bincode library index, async delta scanner, sorting & grouping
    │   ├── tags.rs            # lofty metadata, ReplayGain tags, .lrc & embedded lyrics parser
    │   └── art_cache.rs       # Disk & bounded-LRU cover art thumbnail/hero cache
    ├── windows_ext/
    │   ├── mod.rs             # Registry/file Explorer helpers, Win32 dark titlebar & RAM stats
    │   ├── autostart.rs       # HKCU Run key auto-start toggle
    │   ├── dialogs.rs         # Native COM folder/file dialogs & modal input dialog
    │   ├── tray.rs            # Theme-tinted vinyl HICON system tray & context menu
    │   ├── taskbar.rs         # ITaskbarList3 progress bar & thumbnail transport buttons
    │   └── smtc.rs            # WinRT SystemMediaTransportControls integration
    └── ui/
        ├── mod.rs             # Win32 event loop, search EDIT, global hotkeys, drag-and-drop
        ├── d2d.rs             # Direct2D / DirectWrite / WIC software renderer
        ├── icons.rs           # Crisp procedural vector icons
        └── layout.rs          # Responsive LTR/RTL layout engine (Full & Mini-Player)
```

---

## License

Released under the [MIT License](LICENSE).
