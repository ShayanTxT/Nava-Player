# How to Build the Standalone `Nava.exe` (v2.0.0)

[English](HOWTO-build-exe.md) · [فارسی](HOWTO-build-exe.fa.md)

**Nava Player v2.0** compiles to a single standalone Windows x64 executable (**`5.57 MiB`** `Nava.exe`) with **zero external runtime dependencies** — no Python, no Qt DLLs, and no installer needed.

---

## Option A — Download Pre-Built `Nava.exe` from GitHub Actions / Releases (No Tools Needed)

1. Push a commit or tag (`v*`, e.g. `v2.0.0`), or open the repository's **Actions** tab on GitHub and run **Build Windows EXE** manually via **Run workflow**.
2. Wait for the `windows-latest` job (`cargo test --locked` + `cargo build --release --locked`) to finish.
3. Download **`Nava.exe`** directly from [**Releases**](https://github.com/ShayanTxT/Nava-Player/releases/latest) (on tag builds) or from the workflow run's **Artifacts** (`Nava.exe`).

---

## Option B — One-Click Local Build with `build.bat`

### Prerequisites
1. **Rust Toolchain** (`x86_64-pc-windows-msvc`): Install from [https://rustup.rs/](https://rustup.rs/).
2. **Microsoft Visual Studio C++ Build Tools** (Desktop development with C++ + Windows 10/11 SDK) — `rustup-init.exe` prompts to install this automatically if missing.

### Steps
1. Open the `Nava-Player` folder and run **`build.bat`** (double-click or run in terminal).
2. `build.bat` will:
   - `[1/3]` Run unit tests (`cargo test`)
   - `[2/3]` Build the optimized binary (`cargo build --release`)
   - `[3/3]` Package the output to **`dist\Nava.exe`**

---

## Option C — Manual Cargo Build & Verification

Run from inside `Nava-Player`:

```powershell
# 1. Run all unit tests (respecting Cargo.lock)
cargo test --locked

# 2. Build LTO-optimized, symbol-stripped release binary
cargo build --release --locked

# 3. Verify audio devices, reference WAV decode & baseline memory footprint
.\target\release\Nava.exe --diagnose

# 4. Run full automated GUI + WASAPI + tray-trim smoketest against a music folder
.\target\release\Nava.exe --smoketest assets
```

> **Note:** `Nava.exe` uses `#![windows_subsystem = "windows"]` so no console window flashes on double-click. When running CLI checks from PowerShell, append `| Out-Host` if needed to ensure stdout waits cleanly (or run from `cmd.exe`).

---

## How Binary Packaging Works

- **`build.rs`**: Compiles `nava.ico` and version metadata (`2.0.0.0`) via `winresource` and embeds `app.manifest` (enabling Common Controls v6 + Per-Monitor V2 HiDPI awareness).
- **`Cargo.toml` `[profile.release]`**: Uses `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `panic = "abort"`, and `strip = "symbols"` to keep `Nava.exe` at ~`5.57 MiB`.
- **Single-file portability**: Copy `dist\Nava.exe` or `target\release\Nava.exe` anywhere on Windows 10/11 and run it directly. Settings and library caches are stored separately in `%APPDATA%\NavaPlayer\` and `%LOCALAPPDATA%\NavaPlayer\`.
