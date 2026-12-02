#![windows_subsystem = "windows"]

mod audio;
mod config;
mod i18n;
mod library;
mod theme;
mod ui;
mod windows_ext;

use crate::audio::analyzer::NUM_BARS;
use crate::audio::{decode_diag_wav, enumerate_output_devices};
use crate::config::Config;
use crate::i18n::Tr;
use crate::library::art_cache::ArtCache;
use crate::library::tags::{read_track_metadata, Track};
use crate::library::{build_album_groups, build_artist_groups, sort_tracks};
use crate::ui::d2d::D2dContext;
use crate::ui::layout::{render_ui, HitTarget, LibraryTab, RightPanelMode, UiSnapshot};
use crate::ui::run_gui;
use crate::windows_ext::get_process_memory_mb;
use std::path::{Path, PathBuf};
use windows::core::HSTRING;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SendMessageW, WM_COPYDATA};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let is_cli = args.iter().any(|a| {
        matches!(
            a.as_str(),
            "--diagnose" | "--smoketest" | "--shots" | "--help" | "-h"
        )
    });
    if is_cli {
        unsafe {
            use windows::Win32::System::Console::{GetStdHandle, STD_OUTPUT_HANDLE};
            let h = GetStdHandle(STD_OUTPUT_HANDLE).unwrap_or_default();
            if h.is_invalid() || h.0.is_null() {
                let _ = AttachConsole(ATTACH_PARENT_PROCESS);
            }
        }
    }

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from("Nava.MusicPlayer.2"));
    }

    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "Nava Player v2.0.0\n\
             Usage:\n\
               Nava.exe                 Launch Nava Player\n\
               Nava.exe \"D:\\Music\"     Open folder or audio file\n\
               Nava.exe --autostart     Start minimized in system tray\n\
               Nava.exe --diagnose      Print audio devices, decode check, and memory usage\n\
               Nava.exe --smoketest <dir>  Automated playback + tray RAM test\n\
               Nava.exe --shots <out_dir> [music_dir]  Render showcase screenshots"
        );
        return;
    }

    if args.iter().any(|a| a == "--diagnose") {
        std::process::exit(run_diagnose());
    }

    if let Some(pos) = args.iter().position(|a| a == "--shots") {
        let out_dir = args
            .get(pos + 1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("screenshots"));
        let music_dir = args.get(pos + 2).map(PathBuf::from);
        std::process::exit(run_shots(&out_dir, music_dir.as_deref()));
    }

    let mut start_hidden = false;
    let mut smoketest_dir: Option<String> = None;
    let mut extra_arg: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--autostart" => {
                let cfg = Config::load();
                start_hidden = !cfg.start_visible;
            }
            "--minimized" | "--tray" => start_hidden = true,
            "--smoketest" => {
                if let Some(next) = args.get(i + 1) {
                    smoketest_dir = Some(next.clone());
                    i += 1;
                }
            }
            other if !other.starts_with('-') => {
                extra_arg = Some(other.to_string());
            }
            _ => {}
        }
        i += 1;
    }

    // Single-instance check (skipped during --smoketest)
    let _instance_mutex = if smoketest_dir.is_none() {
        unsafe {
            let mutex = CreateMutexW(None, false, &HSTRING::from("Local\\NavaPlayer_SingleInstance_v2"));
            if windows::Win32::Foundation::GetLastError()
                == windows::Win32::Foundation::ERROR_ALREADY_EXISTS
            {
                if let Ok(existing) = FindWindowW(
                    &HSTRING::from("NavaPlayerV2Window"),
                    windows::core::PCWSTR::null(),
                ) {
                    if !existing.0.is_null() {
                        let msg_str = extra_arg.as_deref().unwrap_or("");
                        let bytes = msg_str.as_bytes();
                        let cds = COPYDATASTRUCT {
                            dwData: 0x4E415641,
                            cbData: bytes.len() as u32,
                            lpData: bytes.as_ptr() as *mut _,
                        };
                        SendMessageW(
                            existing,
                            WM_COPYDATA,
                            Some(WPARAM(0)),
                            Some(LPARAM(&cds as *const _ as isize)),
                        );
                        return;
                    }
                }
            }
            mutex.ok()
        }
    } else {
        None
    };

    let cfg = Config::load();
    let code = run_gui(cfg, start_hidden, extra_arg, smoketest_dir);
    std::process::exit(code);
}

fn run_diagnose() -> i32 {
    println!("Nava Player v2.0.0 — Native Rust Diagnostics");
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    println!("  exe: {exe}");

    let devs = enumerate_output_devices();
    println!("  audio outputs: {}", devs.len());
    for (name, is_def) in &devs {
        println!("    - {name} | default: {is_def}");
    }

    let diag_bytes = include_bytes!("../assets/diag-tone.wav");
    match decode_diag_wav(diag_bytes) {
        Ok((sr, frames, dur)) => {
            println!("  decode test (embedded diag-tone.wav): OK ({sr} Hz, {frames} frames, {dur} ms)");
        }
        Err(e) => {
            println!("  decode test: FAILED ({e})");
            return 1;
        }
    }

    let (ws, priv_b) = get_process_memory_mb();
    println!("  process memory: working_set={ws:.2} MB | private={priv_b:.2} MB");
    0
}

fn run_shots(out_dir: &Path, music_dir: Option<&Path>) -> i32 {
    let _ = std::fs::create_dir_all(out_dir);
    let mut d2d = match D2dContext::new() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("D2D error: {e}");
            return 1;
        }
    };

    let mut tracks: Vec<Track> = Vec::new();
    if let Some(dir) = music_dir {
        if dir.is_dir() {
            if let Ok(rd) = std::fs::read_dir(dir) {
                for ent in rd.flatten() {
                    let p = ent.path();
                    if p.is_file() && crate::library::tags::is_audio_path(&p) {
                        tracks.push(read_track_metadata(&p));
                    }
                }
            }
        }
    }
    if tracks.is_empty() {
        // Generate rich realistic demo metadata if no folder passed
        let samples = [
            ("Shabe Aram", "Nava Studio", "Night Album", 205_000, "FLAC", 940, 44100),
            ("Koochehaye Barani", "Nava Studio", "Night Album", 232_000, "FLAC", 912, 44100),
            ("Morning Brew", "The Cozy Tapes", "Album Two", 184_000, "MP3", 320, 44100),
            ("Paper Lanterns", "The Cozy Tapes", "Album Two", 168_000, "M4A", 256, 48000),
            ("Midnight Rain", "Lofi Echo", "After Hours", 214_000, "OPUS", 192, 48000),
            ("Velvet Sunset", "Sina R.", "Golden Dusk", 246_000, "FLAC", 1010, 48000),
            ("Whispering Pines", "Nava Studio", "Winter Cabin", 193_000, "MP3", 320, 44100),
        ];
        for (i, (title, artist, album, dur, ext, br, sr)) in samples.iter().enumerate() {
            tracks.push(Track {
                path: format!("C:\\Music\\{title}.{ext}"),
                key: format!("c:\\music\\{title}.{ext}").to_ascii_lowercase(),
                file_name: title.to_string(),
                title: title.to_string(),
                artist: artist.to_string(),
                album_artist: artist.to_string(),
                album: album.to_string(),
                genre: "Ambient".to_string(),
                track_no: (i + 1) as u32,
                disc_no: 1,
                year: 2026,
                duration_ms: *dur,
                bitrate_kbps: *br,
                sample_rate: *sr,
                ext: ext.to_string(),
                replay_gain_db: None,
                mtime_secs: 0,
                size_bytes: 0,
                art_key: None,
            });
        }
    }

    let mut cfg = Config::default();
    cfg.folders = vec!["D:\\Music".to_string()];
    cfg.favorites.insert(tracks[0].key.clone());
    cfg.favorites.insert(tracks[2].key.clone());
    cfg.eq_preset = "cozy".to_string();
    cfg.eq_enabled = true;
    cfg.eq_bands_db = crate::audio::dsp::preset_bands("cozy");
    sort_tracks(&mut tracks, cfg.sort_mode, false, &cfg.play_counts);

    let art_cache = ArtCache::new(|_, _| {});
    let mut bars = [0.0_f32; NUM_BARS];
    let mut peaks = [0.0_f32; NUM_BARS];
    for i in 0..NUM_BARS {
        let v = (0.25 + 0.65 * ((i as f32 * 0.28).sin().abs() * (1.0 - i as f32 / 55.0))).clamp(0.08, 0.95);
        bars[i] = v;
        peaks[i] = (v + 0.08).min(0.98);
    }

    let render_shot = |d2d: &mut D2dContext,
                       file: &str,
                       w: u32,
                       h: u32,
                       theme_key: &str,
                       lang: &str,
                       tab: LibraryTab,
                       right_mode: RightPanelMode,
                       mini: bool,
                       empty: bool| {
        let mut c = cfg.clone();
        c.lang = lang.to_string();
        c.theme = theme_key.to_string();
        c.mini_mode = mini;
        let t = theme::by_key(theme_key);
        let tr_slice: &[Track] = if empty { &[] } else { &tracks };
        let vis: Vec<usize> = (0..tr_slice.len()).collect();
        let albums = build_album_groups(tr_slice, Tr::get(lang, "unknown_album"), Tr::get(lang, "unknown_artist"));
        let artists = build_artist_groups(tr_slice, Tr::get(lang, "unknown_artist"));
        let cur = if empty { None } else { tr_slice.get(1).or_else(|| tr_slice.first()) };
        let mut s_rect = D2D_RECT_F::default();
        let mut max_sc = 0.0;
        let mut vp = D2D_RECT_F::default();
        let mut seek_r = D2D_RECT_F::default();
        let mut vol_r = D2D_RECT_F::default();
        let mut pre_r = D2D_RECT_F::default();
        let mut band_r = [D2D_RECT_F::default(); 10];
        let mut cf_r = D2D_RECT_F::default();
        let mut hits = Vec::new();

        let zeros = [0.0_f32; NUM_BARS];
        let out = out_dir.join(file);
        let res = d2d.create_wic_target_and_render(w, h, 96.0, &out, |ctx, rt| {
            let mut snap = UiSnapshot {
                w: w as f32,
                h: h as f32,
                theme: t,
                lang,
                cfg: &c,
                tab,
                right_mode,
                tracks: tr_slice,
                visible_indices: &vis,
                queue_tracks: &[],
                albums: &albums,
                artists: &artists,
                playlists: &[],
                drill_title: None,
                active_playlist_idx: None,
                current_track: cur,
                is_playing: !empty,
                pos_ms: if empty { 0 } else { 88_000 },
                dur_ms: if empty { 0 } else { 232_000 },
                search_rect_out: &mut s_rect,
                has_search_text: false,
                draw_search_placeholder: true,
                scanning: false,
                scan_count: tr_slice.len(),
                status_banner: None,
                ram_mb: 26.6,
                scroll_y: 0.0,
                max_scroll_y: &mut max_sc,
                list_viewport_out: &mut vp,
                seek_rect_out: &mut seek_r,
                volume_rect_out: &mut vol_r,
                eq_preamp_rect_out: &mut pre_r,
                eq_band_rects_out: &mut band_r,
                crossfade_rect_out: &mut cf_r,
                spin_angle: 38.0,
                eq_phase: 1.4,
                spectrum: if empty { &zeros } else { &bars },
                peaks: if empty { &zeros } else { &peaks },
                level_rms: if empty { 0.0 } else { 0.45 },
                lyrics: None,
                sleep_remaining_secs: None,
                sleep_after_track: false,
                hover_target: &HitTarget::None,
                seek_hover_frac: None,
                art_cache: &art_cache,
                hits: &mut hits,
            };
            render_ui(ctx, rt, &mut snap);
        });
        println!("[shot] {file} -> {:?}", res);
    };

    render_shot(&mut d2d, "01-playing-en.png", 1180, 760, "coffee", "en", LibraryTab::Tracks, RightPanelMode::NowPlaying, false, false);
    render_shot(&mut d2d, "02-theme-forest-en.png", 1180, 760, "forest", "en", LibraryTab::Tracks, RightPanelMode::NowPlaying, false, false);
    render_shot(&mut d2d, "03-equalizer-en.png", 1180, 760, "obsidian", "en", LibraryTab::Albums, RightPanelMode::Equalizer, false, false);
    render_shot(&mut d2d, "04-persian-ui.png", 1180, 760, "coffee", "fa", LibraryTab::Tracks, RightPanelMode::NowPlaying, false, false);
    render_shot(&mut d2d, "05-empty-state-en.png", 1180, 760, "indigo", "en", LibraryTab::Tracks, RightPanelMode::NowPlaying, false, true);
    render_shot(&mut d2d, "06-compact-en.png", 470, 186, "coffee", "en", LibraryTab::Tracks, RightPanelMode::NowPlaying, true, false);
    0
}
