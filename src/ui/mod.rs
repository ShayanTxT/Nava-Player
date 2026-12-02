pub mod d2d;
pub mod icons;
pub mod layout;

use crate::audio::analyzer::SpectrumAnalyzer;
use crate::audio::dsp::{preset_bands, PRESET_KEYS};
use crate::audio::{enumerate_output_devices, AudioNotify, PlayerEngine};
use crate::config::{Config, PlaylistStore, RepeatMode, SortMode};
use crate::i18n::Tr;
use crate::library::art_cache::ArtCache;
use crate::library::tags::{extract_lyrics, is_audio_path, norm_key, read_track_metadata, LyricsData, Track};
use crate::library::{
    build_album_groups, build_artist_groups, load_cached_map, save_cached_map, sort_tracks,
    start_scan, GroupItem, ScanEvent, ScanHandle,
};
use crate::theme::{self, Theme};
use crate::windows_ext::dialogs::{
    pick_folder, pick_m3u_open, pick_m3u_save, prompt_text_dialog, reveal_in_explorer,
};
use crate::windows_ext::smtc::{
    SmtcController, SMTC_CMD_NEXT, SMTC_CMD_PAUSE, SMTC_CMD_PLAY, SMTC_CMD_PREV, SMTC_CMD_STOP,
    WM_APP_SMTC,
};
use crate::windows_ext::taskbar::{enable_dark_titlebar, TaskbarController, ThumbAction};
use crate::windows_ext::tray::{
    create_vinyl_hicon, TrayManager, TRAY_CMD_NEXT, TRAY_CMD_PLAY_PAUSE, TRAY_CMD_PREV,
    TRAY_CMD_QUIT, TRAY_CMD_SHOW, WM_APP_TRAY,
};
use crate::windows_ext::{autostart, get_process_memory_mb, trim_working_set};
use d2d::D2dContext;
use layout::{pt_in_rect, render_ui, HitRect, HitTarget, LibraryTab, RightPanelMode, UiSnapshot};
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Gdi::{
    CreateFontW, CreateSolidBrush, DeleteObject, InvalidateRect, SetBkColor, SetTextColor,
    DEFAULT_CHARSET, DEFAULT_PITCH, FF_DONTCARE, FONT_CLIP_PRECISION, FONT_OUTPUT_PRECISION,
    FONT_QUALITY, FW_NORMAL, HBRUSH, HDC, HFONT,
};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::EM_SETCUEBANNER;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, SetFocus, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_F,
    VK_LEFT, VK_M, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_MEDIA_STOP,
    VK_O, VK_Q, VK_R, VK_RETURN, VK_RIGHT, VK_S, VK_SPACE, VK_UP, VK_L, VK_E,
};
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DispatchMessageW, GetClientRect, GetCursorPos, GetMessageW, GetWindowLongPtrW,
    GetWindowRect, KillTimer, LoadCursorW, MessageBoxW, MoveWindow, PostMessageW, PostQuitMessage,
    RegisterClassExW, SendMessageW, SetForegroundWindow, SetTimer, SetWindowLongPtrW,
    SetWindowPos, SetWindowTextW, ShowWindow, TrackPopupMenuEx, TranslateMessage, HICON,
    HWND_NOTOPMOST, HWND_TOPMOST, ICON_BIG, ICON_SMALL, IDC_ARROW, MB_ICONINFORMATION, MB_OK,
    MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, SIZE_MINIMIZED, SWP_NOMOVE,
    SWP_NOSIZE, SW_HIDE, SW_RESTORE, SW_SHOW, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    WM_APPCOMMAND, WM_CLOSE, WM_COMMAND, WM_COPYDATA, WM_CTLCOLOREDIT, WM_DESTROY,
    WM_DPICHANGED, WM_DROPFILES, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_KEYDOWN, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT,
    WM_RBUTTONUP, WM_SETICON, WM_SETFONT, WM_SIZE, WM_TIMER, WNDCLASSEXW, WS_CHILD,
    WS_CLIPCHILDREN, WS_EX_ACCEPTFILES, WS_EX_RTLREADING, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
    ES_AUTOHSCROLL, ES_LEFT, ES_RIGHT, GWLP_USERDATA, MINMAXINFO,
};

pub const WM_APP_SCAN: u32 = 0x8000 + 30;
pub const WM_APP_ART: u32 = 0x8000 + 31;
pub const WM_APP_AUDIO: u32 = 0x8000 + 32;
pub const WM_APP_SMOKETEST_STEP: u32 = 0x8000 + 33;

const TIMER_ANIM: usize = 1;
const TIMER_SLOW: usize = 2;

const APPCOMMAND_MEDIA_NEXTTRACK: u32 = 11;
const APPCOMMAND_MEDIA_PREVIOUSTRACK: u32 = 12;
const APPCOMMAND_MEDIA_STOP: u32 = 13;
const APPCOMMAND_MEDIA_PLAY_PAUSE: u32 = 14;
const APPCOMMAND_MEDIA_PLAY: u32 = 46;
const APPCOMMAND_MEDIA_PAUSE: u32 = 47;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DragMode {
    None,
    Seek,
    Volume,
    Scrollbar { grab_offset: f32 },
    EqPreamp,
    EqBand(usize),
    Crossfade,
}

pub struct AppState {
    pub hwnd: HWND,
    pub search_hwnd: HWND,
    pub search_font: HFONT,
    pub edit_brush: HBRUSH,
    pub win_icon: Option<HICON>,
    pub cfg: Config,
    pub playlists: PlaylistStore,
    pub theme: Theme,
    pub d2d: D2dContext,
    pub engine: PlayerEngine,
    pub art_cache: ArtCache,
    pub analyzer: SpectrumAnalyzer,
    pub tray: Option<TrayManager>,
    pub taskbar: Option<TaskbarController>,
    pub smtc: Option<SmtcController>,

    pub tracks: Vec<Track>,
    pub visible_indices: Vec<usize>,
    pub albums: Vec<GroupItem>,
    pub artists: Vec<GroupItem>,
    pub tab: LibraryTab,
    pub right_mode: RightPanelMode,
    pub drill_title: Option<String>,
    pub drill_indices: Option<Vec<usize>>,
    pub active_playlist_idx: Option<usize>,

    pub search_query: String,
    pub search_rect: D2D_RECT_F,
    pub last_search_px: (i32, i32, i32, i32),
    pub list_viewport: D2D_RECT_F,
    pub seek_rect: D2D_RECT_F,
    pub volume_rect: D2D_RECT_F,
    pub eq_preamp_rect: D2D_RECT_F,
    pub eq_band_rects: [D2D_RECT_F; 10],
    pub crossfade_rect: D2D_RECT_F,

    pub scroll_y: f32,
    pub max_scroll_y: f32,
    pub hits: Vec<HitRect>,
    pub hover_target: HitTarget,
    pub seek_hover_frac: Option<f32>,
    pub drag_mode: DragMode,

    pub scan_rx: mpsc::Receiver<ScanEvent>,
    pub scan_tx: mpsc::Sender<ScanEvent>,
    pub active_scan: Option<ScanHandle>,
    pub scanning: bool,
    pub scan_count: usize,

    pub status_banner: Option<(String, Instant)>,
    pub ram_mb: f64,
    pub spin_angle: f32,
    pub eq_phase: f32,
    pub anim_timer_on: bool,
    pub is_visible: bool,
    pub quitting: bool,
    pub current_lyrics: Option<LyricsData>,
    pub sleep_deadline: Option<Instant>,
    pub sleep_after_track: bool,
    pub saved_full_size: (i32, i32),
}

impl AppState {
    pub fn wakeup_fn(hwnd: HWND) -> Arc<dyn Fn() + Send + Sync> {
        let raw = hwnd.0 as isize;
        Arc::new(move || unsafe {
            let _ = PostMessageW(Some(HWND(raw as *mut _)), WM_APP_AUDIO, WPARAM(0), LPARAM(0));
        })
    }

    pub fn dpi(&self) -> f32 {
        unsafe {
            let d = GetDpiForWindow(self.hwnd);
            if d == 0 { 96.0 } else { d as f32 }
        }
    }

    pub fn apply_dsp_config(&self) {
        self.engine.dsp().set_volume(self.cfg.volume);
        self.engine.dsp().set_muted(self.cfg.muted);
        self.engine.dsp().set_eq(
            self.cfg.eq_enabled,
            self.cfg.eq_preamp_db,
            &self.cfg.eq_bands_db,
        );
        self.engine.dsp().set_speed(self.cfg.playback_speed);
        self.engine.set_crossfade_secs(self.cfg.crossfade_secs);
        self.engine.dsp().set_replay_gain(
            self.cfg.replay_gain,
            self.engine.current_track.as_ref().and_then(|t| t.replay_gain_db),
        );
    }

    pub fn set_status(&mut self, msg: impl Into<String>, secs: u64) {
        self.status_banner = Some((msg.into(), Instant::now() + Duration::from_secs(secs)));
        self.invalidate();
    }

    pub fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    pub fn sync_anim_timer(&mut self) {
        let need = self.is_visible
            && (self.engine.is_playing()
                || self.analyzer.bars.iter().any(|&b| b > 0.01));
        unsafe {
            if need && !self.anim_timer_on {
                let _ = SetTimer(Some(self.hwnd), TIMER_ANIM, 33, None);
                self.anim_timer_on = true;
            } else if !need && self.anim_timer_on {
                let _ = KillTimer(Some(self.hwnd), TIMER_ANIM);
                self.anim_timer_on = false;
            }
        }
    }

    pub fn rebuild_groups(&mut self) {
        let ua = Tr::get(&self.cfg.lang, "unknown_album");
        let uar = Tr::get(&self.cfg.lang, "unknown_artist");
        self.albums = build_album_groups(&self.tracks, ua, uar);
        self.artists = build_artist_groups(&self.tracks, uar);
        self.rebuild_visible();
    }

    pub fn rebuild_visible(&mut self) {
        let q = self.search_query.trim().to_ascii_lowercase();
        let base_indices: Vec<usize> = if let Some(ref d) = self.drill_indices {
            d.clone()
        } else if let Some(pl_idx) = self.active_playlist_idx {
            if let Some(pl) = self.playlists.playlists.get(pl_idx) {
                pl.track_keys
                    .iter()
                    .filter_map(|k| self.tracks.iter().position(|t| &t.key == k))
                    .collect()
            } else {
                Vec::new()
            }
        } else if self.tab == LibraryTab::Favorites {
            self.tracks
                .iter()
                .enumerate()
                .filter(|(_, t)| self.cfg.favorites.contains(&t.key))
                .map(|(i, _)| i)
                .collect()
        } else {
            (0..self.tracks.len()).collect()
        };

        self.visible_indices = if q.is_empty() {
            base_indices
        } else {
            base_indices
                .into_iter()
                .filter(|&i| {
                    let t = &self.tracks[i];
                    t.display_title().to_ascii_lowercase().contains(&q)
                        || t.artist.to_ascii_lowercase().contains(&q)
                        || t.album.to_ascii_lowercase().contains(&q)
                        || t.file_name.to_ascii_lowercase().contains(&q)
                })
                .collect()
        };
        self.scroll_y = self.scroll_y.clamp(0.0, self.max_scroll_y.max(0.0));
    }

    pub fn start_library_scan(&mut self, clear_first: bool) {
        if let Some(prev) = self.active_scan.take() {
            prev.cancel();
        }
        if self.cfg.folders.is_empty() {
            if clear_first {
                self.tracks.clear();
                self.rebuild_groups();
                self.invalidate();
            }
            return;
        }
        if clear_first {
            self.tracks.clear();
            self.rebuild_groups();
        }
        self.scanning = true;
        self.scan_count = 0;
        let tx = self.scan_tx.clone();
        let hwnd_raw = self.hwnd.0 as isize;
        let handle = start_scan(self.cfg.folders.clone(), self.cfg.recursive, move |ev| {
            let _ = tx.send(ev);
            unsafe {
                let _ = PostMessageW(Some(HWND(hwnd_raw as *mut _)), WM_APP_SCAN, WPARAM(0), LPARAM(0));
            }
        });
        self.active_scan = Some(handle);
        self.invalidate();
    }

    pub fn load_cached_tracks_immediately(&mut self) {
        if self.cfg.folders.is_empty() {
            return;
        }
        let cached = load_cached_map();
        if cached.is_empty() {
            return;
        }
        let roots: Vec<String> = self
            .cfg
            .folders
            .iter()
            .map(|f| norm_key(f))
            .collect();
        let mut loaded: Vec<Track> = cached
            .into_values()
            .filter(|t| roots.iter().any(|r| t.key.starts_with(r)))
            .collect();
        if !loaded.is_empty() {
            sort_tracks(
                &mut loaded,
                self.cfg.sort_mode,
                self.cfg.sort_desc,
                &self.cfg.play_counts,
            );
            self.tracks = loaded;
            self.rebuild_groups();
            self.restore_last_track_selection();
        }
    }

    fn restore_last_track_selection(&mut self) {
        if self.engine.current_track.is_some() {
            return;
        }
        if let Some(ref lp) = self.cfg.last_track_path {
            let key = norm_key(lp);
            if let Some(idx) = self.tracks.iter().position(|t| t.key == key) {
                self.engine.set_queue(self.tracks.clone(), idx, false);
                if let Some(ref tr) = self.engine.current_track {
                    self.current_lyrics = extract_lyrics(Path::new(&tr.path));
                }
            }
        }
    }

    pub fn play_visible_row(&mut self, vis_idx: usize) {
        let Some(&lib_idx) = self.visible_indices.get(vis_idx) else {
            return;
        };
        let queue: Vec<Track> = self
            .visible_indices
            .iter()
            .filter_map(|&i| self.tracks.get(i).cloned())
            .collect();
        if queue.is_empty() {
            return;
        }
        let start = self
            .visible_indices
            .iter()
            .position(|&i| i == lib_idx)
            .unwrap_or(0);
        self.engine.set_queue(queue, start, true);
        self.on_track_activated();
    }

    pub fn on_track_activated(&mut self) {
        if let Some(ref tr) = self.engine.current_track {
            self.cfg.last_track_path = Some(tr.path.clone());
            self.cfg.record_play(&tr.key);
            self.current_lyrics = extract_lyrics(Path::new(&tr.path));
            let title = tr.display_title().to_string();
            let artist = tr
                .display_artist(Tr::get(&self.cfg.lang, "unknown_artist"))
                .to_string();
            let album = tr.album.clone();
            let cover_bytes = self.art_cache.get_hero_bytes_for_smtc(&tr.path);

            if let Some(ref smtc) = self.smtc {
                smtc.update_metadata(&title, &artist, &album, cover_bytes.as_deref());
                smtc.set_playback_status(self.engine.is_playing(), true);
                smtc.update_timeline(self.engine.position_ms(), self.engine.duration_ms());
            }
            if let Some(ref tray) = self.tray {
                tray.update_tooltip(&format!("Nava — {title}"));
            }
        } else {
            self.current_lyrics = None;
            if let Some(ref smtc) = self.smtc {
                smtc.set_playback_status(false, false);
            }
        }
        if let Some(ref mut tb) = self.taskbar {
            tb.ensure_buttons(self.engine.is_playing());
            tb.set_progress(
                self.engine.position_ms(),
                self.engine.duration_ms(),
                self.engine.is_playing(),
                self.engine.current_track.is_some(),
            );
        }
        self.sync_anim_timer();
        self.invalidate();
    }

    pub fn sync_playback_ui_state(&mut self) {
        let playing = self.engine.is_playing();
        if let Some(ref smtc) = self.smtc {
            smtc.set_playback_status(playing, self.engine.current_track.is_some());
        }
        if let Some(ref mut tb) = self.taskbar {
            tb.ensure_buttons(playing);
            tb.set_progress(
                self.engine.position_ms(),
                self.engine.duration_ms(),
                playing,
                self.engine.current_track.is_some(),
            );
        }
        self.sync_anim_timer();
        self.invalidate();
    }

    pub fn apply_theme(&mut self, theme: Theme) {
        self.theme = theme;
        self.cfg.theme = theme.key.to_string();
        self.cfg.save();
        unsafe {
            if !self.edit_brush.is_invalid() {
                let _ = DeleteObject(self.edit_brush.into());
            }
            self.edit_brush = CreateSolidBrush(COLORREF(theme.panel2.colorref()));
            if let Some(old_ic) = self.win_icon.take() {
                let _ = DestroyIcon(old_ic);
            }
            self.win_icon = create_vinyl_hicon(64, theme);
            if let Some(ic) = self.win_icon {
                SendMessageW(self.hwnd, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(ic.0 as isize)));
                SendMessageW(self.hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(ic.0 as isize)));
            }
        }
        if let Some(ref mut tray) = self.tray {
            tray.update_theme(theme);
        }
        self.d2d.clear_bitmaps();
        self.invalidate();
        unsafe {
            let _ = InvalidateRect(Some(self.search_hwnd), None, true);
        }
    }

    pub fn set_language(&mut self, lang: &str) {
        self.cfg.lang = if lang == "fa" { "fa" } else { "en" }.to_string();
        self.cfg.save();
        let rtl = self.cfg.lang == "fa";
        unsafe {
            let _ = SetWindowTextW(
                self.hwnd,
                &HSTRING::from(Tr::get(&self.cfg.lang, "window_title")),
            );
            let banner = HSTRING::from(Tr::get(&self.cfg.lang, "search_placeholder"));
            SendMessageW(self.search_hwnd, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(banner.as_ptr() as isize)));
            let style = windows::Win32::UI::WindowsAndMessaging::GetWindowLongW(self.search_hwnd, windows::Win32::UI::WindowsAndMessaging::GWL_STYLE);
            let new_style = (style & !(ES_LEFT | ES_RIGHT)) | if rtl { ES_RIGHT } else { ES_LEFT };
            windows::Win32::UI::WindowsAndMessaging::SetWindowLongW(self.search_hwnd, windows::Win32::UI::WindowsAndMessaging::GWL_STYLE, new_style);
            let ex = windows::Win32::UI::WindowsAndMessaging::GetWindowLongW(self.search_hwnd, windows::Win32::UI::WindowsAndMessaging::GWL_EXSTYLE);
            let new_ex = if rtl { ex | WS_EX_RTLREADING.0 as i32 } else { ex & !(WS_EX_RTLREADING.0 as i32) };
            windows::Win32::UI::WindowsAndMessaging::SetWindowLongW(self.search_hwnd, windows::Win32::UI::WindowsAndMessaging::GWL_EXSTYLE, new_ex);
        }
        self.rebuild_groups();
        self.invalidate();
    }

    pub fn set_always_on_top(&mut self, enabled: bool) {
        self.cfg.always_on_top = enabled;
        self.cfg.save();
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(if enabled { HWND_TOPMOST } else { HWND_NOTOPMOST }),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE,
            );
        }
        self.invalidate();
    }

    pub fn toggle_mini_mode(&mut self) {
        let dpi_scale = self.dpi() / 96.0;
        let mut wr = RECT::default();
        unsafe {
            let _ = GetWindowRect(self.hwnd, &mut wr);
        }
        if !self.cfg.mini_mode {
            self.saved_full_size = (wr.right - wr.left, wr.bottom - wr.top);
            self.cfg.mini_mode = true;
            let mw = (470.0 * dpi_scale).round() as i32;
            let mh = (186.0 * dpi_scale).round() as i32;
            unsafe {
                let _ = ShowWindow(self.search_hwnd, SW_HIDE);
                let _ = SetWindowPos(self.hwnd, None, wr.left, wr.top, mw, mh, windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER);
            }
        } else {
            self.cfg.mini_mode = false;
            let (fw, fh) = self.saved_full_size;
            let fw = fw.max((920.0 * dpi_scale) as i32);
            let fh = fh.max((600.0 * dpi_scale) as i32);
            unsafe {
                let _ = ShowWindow(self.search_hwnd, SW_SHOW);
                let _ = SetWindowPos(self.hwnd, None, wr.left, wr.top, fw, fh, windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER);
            }
        }
        self.cfg.save();
        self.invalidate();
    }

    pub fn hide_to_tray(&mut self) {
        self.is_visible = false;
        self.sync_anim_timer();
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
        // Release GPU render target & decoded image caches to drop working set below ~10 MB!
        self.d2d.release_target();
        self.art_cache.trim_memory();
        trim_working_set();

        if !self.cfg.tray_hint_shown {
            self.cfg.tray_hint_shown = true;
            self.cfg.save();
            if let Some(ref tray) = self.tray {
                tray.show_balloon(
                    Tr::get(&self.cfg.lang, "app_name"),
                    Tr::get(&self.cfg.lang, "tray_hint"),
                );
            }
        }
    }

    pub fn show_from_tray(&mut self) {
        self.is_visible = true;
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
        let (_ws, priv_b) = get_process_memory_mb();
        self.ram_mb = priv_b;
        self.sync_anim_timer();
        self.invalidate();
    }

    pub fn toggle_visibility(&mut self) {
        if self.is_visible {
            self.hide_to_tray();
        } else {
            self.show_from_tray();
        }
    }

    pub fn save_window_geometry(&mut self) {
        if self.cfg.mini_mode {
            return;
        }
        let mut r = RECT::default();
        unsafe {
            if GetWindowRect(self.hwnd, &mut r).is_ok() {
                let w = r.right - r.left;
                let h = r.bottom - r.top;
                if w >= 700 && h >= 480 {
                    self.cfg.window_x = Some(r.left);
                    self.cfg.window_y = Some(r.top);
                    self.cfg.window_w = w;
                    self.cfg.window_h = h;
                }
            }
        }
    }

    pub fn quit_app(&mut self) {
        self.quitting = true;
        self.save_window_geometry();
        self.cfg.last_position_ms = self.engine.position_ms();
        self.cfg.save();
        if let Some(scan) = self.active_scan.take() {
            scan.cancel();
        }
        self.engine.stop();
        self.tray = None;
        unsafe {
            PostQuitMessage(0);
        }
    }

    #[allow(dead_code)]
    pub fn add_folder_dialog(&mut self) {
        let initial = self.cfg.folders.first().map(|s| s.as_str());
        if let Some(folder) = pick_folder(self.hwnd, Tr::get(&self.cfg.lang, "choose_folder"), initial) {
            if !self.cfg.folders.iter().any(|f| f.eq_ignore_ascii_case(&folder)) {
                self.cfg.folders.push(folder.clone());
                self.cfg.folder = self.cfg.folders[0].clone();
                self.cfg.save();
                self.start_library_scan(false);
            }
        }
    }

    pub fn handle_dropped_paths(&mut self, paths: Vec<PathBuf>) {
        let dirs: Vec<String> = paths
            .iter()
            .filter(|p| p.is_dir())
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        let files: Vec<PathBuf> = paths
            .into_iter()
            .filter(|p| p.is_file() && is_audio_path(p))
            .collect();

        if !dirs.is_empty() {
            for d in dirs {
                if !self.cfg.folders.iter().any(|f| f.eq_ignore_ascii_case(&d)) {
                    self.cfg.folders.push(d);
                }
            }
            self.cfg.normalize();
            self.cfg.save();
            self.start_library_scan(false);
        } else if !files.is_empty() {
            let mut added_tracks = Vec::new();
            for f in files {
                let tr = read_track_metadata(&f);
                if !self.tracks.iter().any(|old| old.key == tr.key) {
                    self.tracks.push(tr.clone());
                }
                added_tracks.push(tr);
            }
            sort_tracks(
                &mut self.tracks,
                self.cfg.sort_mode,
                self.cfg.sort_desc,
                &self.cfg.play_counts,
            );
            self.rebuild_groups();
            if let Some(first) = added_tracks.first() {
                if let Some(idx) = self.tracks.iter().position(|t| t.key == first.key) {
                    self.engine.set_queue(self.tracks.clone(), idx, true);
                    self.on_track_activated();
                }
            }
        }
    }

    pub fn render(&mut self) {
        if !self.is_visible {
            return;
        }
        let mut rc = RECT::default();
        unsafe {
            if GetClientRect(self.hwnd, &mut rc).is_err() {
                return;
            }
        }
        let px_w = (rc.right - rc.left).max(1) as u32;
        let px_h = (rc.bottom - rc.top).max(1) as u32;
        let dpi = self.dpi();
        let dip_w = px_w as f32 * 96.0 / dpi;
        let dip_h = px_h as f32 * 96.0 / dpi;

        if let Some((_, exp)) = self.status_banner {
            if Instant::now() >= exp {
                self.status_banner = None;
            }
        }

        let Ok(rt) = self.d2d.ensure_hwnd_target(self.hwnd, px_w, px_h, dpi) else {
            return;
        };

        let queue_vec: Vec<Track> = self.engine.up_next.iter().cloned().collect();
        let status_ref = self.status_banner.as_ref().map(|(s, _)| s.as_str());
        let sleep_rem = self
            .sleep_deadline
            .map(|d| d.saturating_duration_since(Instant::now()).as_secs());

        unsafe {
            rt.BeginDraw();
            let mut snap = UiSnapshot {
                w: dip_w,
                h: dip_h,
                theme: self.theme,
                lang: &self.cfg.lang,
                cfg: &self.cfg,
                tab: self.tab,
                right_mode: self.right_mode,
                tracks: &self.tracks,
                visible_indices: &self.visible_indices,
                queue_tracks: &queue_vec,
                albums: &self.albums,
                artists: &self.artists,
                playlists: &self.playlists.playlists,
                drill_title: self.drill_title.as_deref(),
                active_playlist_idx: self.active_playlist_idx,
                current_track: self.engine.current_track.as_ref(),
                is_playing: self.engine.is_playing(),
                pos_ms: self.engine.position_ms(),
                dur_ms: self.engine.duration_ms(),
                search_rect_out: &mut self.search_rect,
                has_search_text: !self.search_query.is_empty(),
                draw_search_placeholder: false,
                scanning: self.scanning,
                scan_count: self.scan_count,
                status_banner: status_ref,
                ram_mb: self.ram_mb,
                scroll_y: self.scroll_y,
                max_scroll_y: &mut self.max_scroll_y,
                list_viewport_out: &mut self.list_viewport,
                seek_rect_out: &mut self.seek_rect,
                volume_rect_out: &mut self.volume_rect,
                eq_preamp_rect_out: &mut self.eq_preamp_rect,
                eq_band_rects_out: &mut self.eq_band_rects,
                crossfade_rect_out: &mut self.crossfade_rect,
                spin_angle: self.spin_angle,
                eq_phase: self.eq_phase,
                spectrum: &self.analyzer.bars,
                peaks: &self.analyzer.peaks,
                level_rms: self.analyzer.level_rms,
                lyrics: self.current_lyrics.as_ref(),
                sleep_remaining_secs: sleep_rem,
                sleep_after_track: self.sleep_after_track,
                hover_target: &self.hover_target,
                seek_hover_frac: self.seek_hover_frac,
                art_cache: &self.art_cache,
                hits: &mut self.hits,
            };
            render_ui(&mut self.d2d, &rt, &mut snap);
            if rt.EndDraw(None, None).is_err() {
                self.d2d.release_target();
            }
        }

        // Sync child EDIT control bounds cleanly without spamming MoveWindow
        if !self.cfg.mini_mode {
            let scale = dpi / 96.0;
            let ex = (self.search_rect.left * scale).round() as i32;
            let ey = (self.search_rect.top * scale).round() as i32;
            let ew = ((self.search_rect.right - self.search_rect.left) * scale).round().max(20.0) as i32;
            let eh = ((self.search_rect.bottom - self.search_rect.top) * scale).round().max(16.0) as i32;
            let tuple = (ex, ey, ew, eh);
            if tuple != self.last_search_px {
                self.last_search_px = tuple;
                unsafe {
                    let _ = MoveWindow(self.search_hwnd, ex, ey, ew, eh, true);
                }
            }
        }
    }

    #[allow(dead_code)]
    pub fn render_snapshot_png(&mut self, out_png: &Path, w: u32, h: u32) -> Result<(), String> {
        let dip_w = w as f32;
        let dip_h = h as f32;
        let queue_vec: Vec<Track> = self.engine.up_next.iter().cloned().collect();
        let status_ref = self.status_banner.as_ref().map(|(s, _)| s.as_str());
        let sleep_rem = self
            .sleep_deadline
            .map(|d| d.saturating_duration_since(Instant::now()).as_secs());

        // Borrow fields cleanly outside closure
        let cfg = &self.cfg;
        let theme = self.theme;
        let tab = self.tab;
        let right_mode = self.right_mode;
        let tracks = &self.tracks;
        let visible_indices = &self.visible_indices;
        let albums = &self.albums;
        let artists = &self.artists;
        let playlists = &self.playlists.playlists;
        let drill_title = self.drill_title.as_deref();
        let active_playlist_idx = self.active_playlist_idx;
        let current_track = self.engine.current_track.as_ref();
        let is_playing = self.engine.is_playing();
        let pos_ms = self.engine.position_ms();
        let dur_ms = self.engine.duration_ms();
        let has_search_text = !self.search_query.is_empty();
        let scanning = self.scanning;
        let scan_count = self.scan_count;
        let ram_mb = self.ram_mb;
        let scroll_y = self.scroll_y;
        let spin_angle = self.spin_angle;
        let eq_phase = self.eq_phase;
        let spectrum = &self.analyzer.bars;
        let peaks = &self.analyzer.peaks;
        let level_rms = self.analyzer.level_rms;
        let lyrics = self.current_lyrics.as_ref();
        let sleep_after_track = self.sleep_after_track;
        let hover_target = &self.hover_target;
        let art_cache = &self.art_cache;

        let mut dummy_search = D2D_RECT_F::default();
        let mut dummy_max_scroll = 0.0;
        let mut dummy_vp = D2D_RECT_F::default();
        let mut dummy_seek = D2D_RECT_F::default();
        let mut dummy_vol = D2D_RECT_F::default();
        let mut dummy_pre = D2D_RECT_F::default();
        let mut dummy_bands = [D2D_RECT_F::default(); 10];
        let mut dummy_cf = D2D_RECT_F::default();
        let mut dummy_hits = Vec::new();

        self.d2d.create_wic_target_and_render(w, h, 96.0, out_png, |d2d, rt| {
            let mut snap = UiSnapshot {
                w: dip_w,
                h: dip_h,
                theme,
                lang: &cfg.lang,
                cfg,
                tab,
                right_mode,
                tracks,
                visible_indices,
                queue_tracks: &queue_vec,
                albums,
                artists,
                playlists,
                drill_title,
                active_playlist_idx,
                current_track,
                is_playing,
                pos_ms,
                dur_ms,
                search_rect_out: &mut dummy_search,
                has_search_text,
                draw_search_placeholder: true,
                scanning,
                scan_count,
                status_banner: status_ref,
                ram_mb,
                scroll_y,
                max_scroll_y: &mut dummy_max_scroll,
                list_viewport_out: &mut dummy_vp,
                seek_rect_out: &mut dummy_seek,
                volume_rect_out: &mut dummy_vol,
                eq_preamp_rect_out: &mut dummy_pre,
                eq_band_rects_out: &mut dummy_bands,
                crossfade_rect_out: &mut dummy_cf,
                spin_angle,
                eq_phase,
                spectrum,
                peaks,
                level_rms,
                lyrics,
                sleep_remaining_secs: sleep_rem,
                sleep_after_track,
                hover_target,
                seek_hover_frac: None,
                art_cache,
                hits: &mut dummy_hits,
            };
            render_ui(d2d, rt, &mut snap);
        })
    }
}

pub fn run_gui(mut cfg: Config, start_hidden: bool, extra_arg: Option<String>, smoketest_dir: Option<String>) -> i32 {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap();
        let class_name = HSTRING::from("NavaPlayerV2Window");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: windows::Win32::UI::WindowsAndMessaging::CS_DBLCLKS,
            lpfnWndProc: Some(wndproc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let ex_style = WS_EX_ACCEPTFILES;
        let win_x = cfg.window_x.unwrap_or(140);
        let win_y = cfg.window_y.unwrap_or(90);
        let win_w = if cfg.mini_mode { 470 } else { cfg.window_w };
        let win_h = if cfg.mini_mode { 186 } else { cfg.window_h };

        if let Some(arg) = extra_arg {
            let p = PathBuf::from(&arg);
            if p.is_dir() && !cfg.folders.iter().any(|f| f.eq_ignore_ascii_case(&arg)) {
                cfg.folders.insert(0, arg.clone());
                cfg.normalize();
            }
        }
        if let Some(ref sm_dir) = smoketest_dir {
            cfg.folders = vec![sm_dir.clone()];
            cfg.normalize();
        }

        let hwnd = CreateWindowExW(
            ex_style,
            &class_name,
            &HSTRING::from(Tr::get(&cfg.lang, "window_title")),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            win_x,
            win_y,
            win_w,
            win_h,
            None,
            None,
            Some(hinst.into()),
            None,
        )
        .expect("CreateWindowExW failed");

        DragAcceptFiles(hwnd, true);
        enable_dark_titlebar(hwnd, true);
        if cfg.always_on_top {
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        }

        let rtl = cfg.lang == "fa";
        let search_font = CreateFontW(
            -14,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            FONT_OUTPUT_PRECISION(0),
            FONT_CLIP_PRECISION(0),
            FONT_QUALITY(5),
            DEFAULT_PITCH.0 as u32 | FF_DONTCARE.0 as u32,
            PCWSTR(HSTRING::from("Segoe UI").as_ptr()),
        );
        let search_hwnd = CreateWindowExW(
            if rtl { WS_EX_RTLREADING } else { Default::default() },
            &HSTRING::from("EDIT"),
            &HSTRING::from(""),
            WS_CHILD
                | if cfg.mini_mode { Default::default() } else { WS_VISIBLE }
                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                    (ES_AUTOHSCROLL as u32) | if rtl { ES_RIGHT as u32 } else { ES_LEFT as u32 },
                ),
            10,
            10,
            120,
            24,
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(2001 as *mut _)),
            Some(hinst.into()),
            None,
        )
        .expect("Create search EDIT failed");
        SendMessageW(
            search_hwnd,
            WM_SETFONT,
            Some(WPARAM(search_font.0 as usize)),
            Some(LPARAM(1)),
        );
        let banner = HSTRING::from(Tr::get(&cfg.lang, "search_placeholder"));
        SendMessageW(
            search_hwnd,
            EM_SETCUEBANNER,
            Some(WPARAM(1)),
            Some(LPARAM(banner.as_ptr() as isize)),
        );

        let theme = theme::by_key(&cfg.theme);
        let edit_brush = CreateSolidBrush(COLORREF(theme.panel2.colorref()));
        let win_icon = create_vinyl_hicon(64, theme);
        if let Some(ic) = win_icon {
            SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(ic.0 as isize)));
            SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(ic.0 as isize)));
        }

        let d2d = D2dContext::new().expect("Direct2D initialization failed");
        let wakeup = AppState::wakeup_fn(hwnd);
        let engine = PlayerEngine::new(cfg.output_device.as_deref(), wakeup);
        let hwnd_art = hwnd.0 as isize;
        let art_cache = ArtCache::new(move |_path, _hero| {
            let _ = PostMessageW(Some(HWND(hwnd_art as *mut _)), WM_APP_ART, WPARAM(0), LPARAM(0));
        });

        let (scan_tx, scan_rx) = mpsc::channel();
        let tray = Some(TrayManager::new(hwnd, theme));
        let taskbar = Some(TaskbarController::new(hwnd));
        let smtc = Some(SmtcController::new(hwnd));
        let playlists = PlaylistStore::load();
        let (_ws, priv_b) = get_process_memory_mb();

        let state = Rc::new(RefCell::new(AppState {
            hwnd,
            search_hwnd,
            search_font,
            edit_brush,
            win_icon,
            saved_full_size: (cfg.window_w, cfg.window_h),
            cfg,
            playlists,
            theme,
            d2d,
            engine,
            art_cache,
            analyzer: SpectrumAnalyzer::new(),
            tray,
            taskbar,
            smtc,
            tracks: Vec::new(),
            visible_indices: Vec::new(),
            albums: Vec::new(),
            artists: Vec::new(),
            tab: LibraryTab::Tracks,
            right_mode: RightPanelMode::NowPlaying,
            drill_title: None,
            drill_indices: None,
            active_playlist_idx: None,
            search_query: String::new(),
            search_rect: D2D_RECT_F::default(),
            last_search_px: (0, 0, 0, 0),
            list_viewport: D2D_RECT_F::default(),
            seek_rect: D2D_RECT_F::default(),
            volume_rect: D2D_RECT_F::default(),
            eq_preamp_rect: D2D_RECT_F::default(),
            eq_band_rects: [D2D_RECT_F::default(); 10],
            crossfade_rect: D2D_RECT_F::default(),
            scroll_y: 0.0,
            max_scroll_y: 0.0,
            hits: Vec::with_capacity(64),
            hover_target: HitTarget::None,
            seek_hover_frac: None,
            drag_mode: DragMode::None,
            scan_rx,
            scan_tx,
            active_scan: None,
            scanning: false,
            scan_count: 0,
            status_banner: None,
            ram_mb: priv_b,
            spin_angle: 0.0,
            eq_phase: 0.0,
            anim_timer_on: false,
            is_visible: !start_hidden,
            quitting: false,
            current_lyrics: None,
            sleep_deadline: None,
            sleep_after_track: false,
        }));

        {
            let mut st = state.borrow_mut();
            st.apply_dsp_config();
            let shuf = st.cfg.shuffle;
            let rep = st.cfg.repeat;
            st.engine.set_shuffle(shuf);
            st.engine.set_repeat(rep);
            st.load_cached_tracks_immediately();
            st.start_library_scan(false);
        }

        let ptr = Rc::into_raw(Rc::clone(&state));
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);

        let _ = SetTimer(Some(hwnd), TIMER_SLOW, 1000, None);
        if !start_hidden {
            let _ = ShowWindow(hwnd, SW_SHOW);
            state.borrow_mut().on_track_activated();
        } else {
            state.borrow_mut().hide_to_tray();
        }

        if let Some(_sm) = smoketest_dir {
            run_smoketest_sequence(hwnd);
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            // Intercept global shortcuts cleanly even if child EDIT has focus
            if msg.message == WM_KEYDOWN && msg.hwnd != hwnd {
                let ctrl = (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
                let vk = msg.wParam.0 as u16;
                if ctrl || vk == VK_ESCAPE.0 || vk == VK_RETURN.0 {
                    if vk == VK_RETURN.0 && msg.hwnd == search_hwnd {
                        let mut st = state.borrow_mut();
                        if !st.visible_indices.is_empty() {
                            st.play_visible_row(0);
                        }
                        continue;
                    } else if vk == VK_ESCAPE.0 && msg.hwnd == search_hwnd {
                        let mut st = state.borrow_mut();
                        if !st.search_query.is_empty() {
                            let _ = SetWindowTextW(search_hwnd, &HSTRING::from(""));
                            st.search_query.clear();
                            st.rebuild_visible();
                            st.invalidate();
                        } else {
                            let _ = SetFocus(Some(hwnd));
                        }
                        continue;
                    } else if ctrl {
                        let _ = PostMessageW(Some(hwnd), WM_KEYDOWN, msg.wParam, msg.lParam);
                        continue;
                    }
                }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        // Clean up Rc stored in GWLP_USERDATA
        let raw_ptr = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *const RefCell<AppState>;
        if !raw_ptr.is_null() {
            drop(Rc::from_raw(raw_ptr));
        }
        0
    }
}

fn run_smoketest_sequence(hwnd: HWND) {
    let raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(600));
        unsafe {
            let _ = PostMessageW(Some(HWND(raw as *mut _)), WM_APP_SMOKETEST_STEP, WPARAM(1), LPARAM(0));
        }
        std::thread::sleep(Duration::from_millis(750));
        unsafe {
            let _ = PostMessageW(Some(HWND(raw as *mut _)), WM_APP_SMOKETEST_STEP, WPARAM(2), LPARAM(0));
        }
        std::thread::sleep(Duration::from_millis(500));
        unsafe {
            let _ = PostMessageW(Some(HWND(raw as *mut _)), WM_APP_SMOKETEST_STEP, WPARAM(3), LPARAM(0));
        }
    });
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<AppState>;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state_cell = &*ptr;

    // Handle TaskbarButtonCreated dynamic registered message
    {
        let tb_msg = state_cell
            .try_borrow()
            .ok()
            .and_then(|s| s.taskbar.as_ref().map(|t| t.wm_taskbar_created))
            .unwrap_or(0);
        if tb_msg != 0 && msg == tb_msg {
            if let Ok(mut st) = state_cell.try_borrow_mut() {
                let playing = st.engine.is_playing();
                if let Some(ref mut tb) = st.taskbar {
                    tb.on_taskbar_created(playing);
                }
            }
            return LRESULT(0);
        }
    }

    match msg {
        WM_ERASEBKGND => return LRESULT(1),
        WM_GETMINMAXINFO => {
            let mmi = &mut *(lparam.0 as *mut MINMAXINFO);
            if let Ok(st) = state_cell.try_borrow() {
                let scale = st.dpi() / 96.0;
                if st.cfg.mini_mode {
                    mmi.ptMinTrackSize.x = (380.0 * scale) as i32;
                    mmi.ptMinTrackSize.y = (160.0 * scale) as i32;
                } else {
                    mmi.ptMinTrackSize.x = (820.0 * scale) as i32;
                    mmi.ptMinTrackSize.y = (540.0 * scale) as i32;
                }
            }
            return LRESULT(0);
        }
        WM_PAINT => {
            let mut ps = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
            windows::Win32::Graphics::Gdi::BeginPaint(hwnd, &mut ps);
            if let Ok(mut st) = state_cell.try_borrow_mut() {
                st.render();
            }
            let _ = windows::Win32::Graphics::Gdi::EndPaint(hwnd, &ps);
            return LRESULT(0);
        }
        WM_SIZE => {
            let kind = wparam.0 as u32;
            if let Ok(mut st) = state_cell.try_borrow_mut() {
                if kind == SIZE_MINIMIZED {
                    st.d2d.release_target();
                    st.sync_anim_timer();
                } else {
                    st.invalidate();
                }
            }
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let r = &*(lparam.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                None,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER
                    | windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE,
            );
            if let Ok(st) = state_cell.try_borrow() {
                st.invalidate();
            }
            return LRESULT(0);
        }
        WM_CTLCOLOREDIT => {
            if let Ok(st) = state_cell.try_borrow() {
                let hdc = HDC(wparam.0 as *mut _);
                SetTextColor(hdc, COLORREF(st.theme.text.colorref()));
                SetBkColor(hdc, COLORREF(st.theme.panel2.colorref()));
                return LRESULT(st.edit_brush.0 as isize);
            }
        }
        WM_COMMAND => {
            let code = ((wparam.0 >> 16) & 0xFFFF) as u16;
            let id = (wparam.0 & 0xFFFF) as u16;
            if id == 2001 && code == 0x0300 {
                // EN_CHANGE on search EDIT
                if let Ok(mut st) = state_cell.try_borrow_mut() {
                    let len = windows::Win32::UI::WindowsAndMessaging::GetWindowTextLengthW(st.search_hwnd);
                    let mut buf = vec![0u16; (len + 1) as usize];
                    windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(st.search_hwnd, &mut buf);
                    st.search_query = String::from_utf16_lossy(&buf[..len as usize]);
                    st.scroll_y = 0.0;
                    st.rebuild_visible();
                    st.invalidate();
                }
                return LRESULT(0);
            }
            if let Some(act) = TaskbarController::handle_wm_command(wparam) {
                if let Ok(mut st) = state_cell.try_borrow_mut() {
                    match act {
                        ThumbAction::Prev => {
                            st.engine.prev();
                            st.on_track_activated();
                        }
                        ThumbAction::PlayPause => {
                            st.engine.toggle();
                            st.sync_playback_ui_state();
                        }
                        ThumbAction::Next => {
                            st.engine.next(false);
                            st.on_track_activated();
                        }
                    }
                }
                return LRESULT(0);
            }
        }
        WM_APP_TRAY => {
            let mouse_msg = (lparam.0 & 0xFFFF) as u32;
            if mouse_msg == WM_LBUTTONDBLCLK || mouse_msg == WM_LBUTTONDOWN {
                state_cell.borrow_mut().toggle_visibility();
            } else if mouse_msg == WM_RBUTTONUP {
                let action = {
                    let st = state_cell.borrow();
                    let np = st.engine.current_track.as_ref().map(|t| t.display_title().to_string());
                    st.tray.as_ref().and_then(|t| {
                        t.show_context_menu(
                            &st.cfg.lang,
                            st.is_visible,
                            st.engine.is_playing(),
                            np.as_deref(),
                        )
                    })
                };
                if let Some(cmd) = action {
                    let mut st = state_cell.borrow_mut();
                    match cmd {
                        TRAY_CMD_SHOW => st.toggle_visibility(),
                        TRAY_CMD_PLAY_PAUSE => {
                            st.engine.toggle();
                            st.sync_playback_ui_state();
                        }
                        TRAY_CMD_PREV => {
                            st.engine.prev();
                            st.on_track_activated();
                        }
                        TRAY_CMD_NEXT => {
                            st.engine.next(false);
                            st.on_track_activated();
                        }
                        TRAY_CMD_QUIT => st.quit_app(),
                        _ => {}
                    }
                }
            }
            return LRESULT(0);
        }
        WM_APP_SMTC => {
            let mut st = state_cell.borrow_mut();
            match wparam.0 {
                SMTC_CMD_PLAY => {
                    if !st.engine.is_playing() {
                        st.engine.toggle();
                        st.sync_playback_ui_state();
                    }
                }
                SMTC_CMD_PAUSE => {
                    if st.engine.is_playing() {
                        st.engine.pause();
                        st.sync_playback_ui_state();
                    }
                }
                SMTC_CMD_NEXT => {
                    st.engine.next(false);
                    st.on_track_activated();
                }
                SMTC_CMD_PREV => {
                    st.engine.prev();
                    st.on_track_activated();
                }
                SMTC_CMD_STOP => {
                    st.engine.stop();
                    st.sync_playback_ui_state();
                }
                _ => {}
            }
            return LRESULT(0);
        }
        WM_APPCOMMAND => {
            let cmd = ((lparam.0 >> 16) & 0x0FFF) as u32;
            let mut st = state_cell.borrow_mut();
            match cmd {
                APPCOMMAND_MEDIA_PLAY_PAUSE => {
                    st.engine.toggle();
                    st.sync_playback_ui_state();
                    return LRESULT(1);
                }
                APPCOMMAND_MEDIA_PLAY => {
                    if !st.engine.is_playing() {
                        st.engine.toggle();
                        st.sync_playback_ui_state();
                    }
                    return LRESULT(1);
                }
                APPCOMMAND_MEDIA_PAUSE => {
                    st.engine.pause();
                    st.sync_playback_ui_state();
                    return LRESULT(1);
                }
                APPCOMMAND_MEDIA_NEXTTRACK => {
                    st.engine.next(false);
                    st.on_track_activated();
                    return LRESULT(1);
                }
                APPCOMMAND_MEDIA_PREVIOUSTRACK => {
                    st.engine.prev();
                    st.on_track_activated();
                    return LRESULT(1);
                }
                APPCOMMAND_MEDIA_STOP => {
                    st.engine.stop();
                    st.sync_playback_ui_state();
                    return LRESULT(1);
                }
                _ => {}
            }
        }
        WM_APP_ART => {
            if let Ok(st) = state_cell.try_borrow() {
                st.invalidate();
            }
            return LRESULT(0);
        }
        WM_APP_SCAN => {
            let Ok(mut st) = state_cell.try_borrow_mut() else {
                return LRESULT(0);
            };
            let mut events = Vec::new();
            while let Ok(ev) = st.scan_rx.try_recv() {
                events.push(ev);
            }
            let mut finished = false;
            for ev in events {
                match ev {
                    ScanEvent::Batch(batch) => {
                        let existing: HashSet<String> =
                            st.tracks.iter().map(|t| t.key.clone()).collect();
                        for t in batch {
                            if !existing.contains(&t.key) {
                                st.tracks.push(t);
                            }
                            st.scan_count += 1;
                        }
                    }
                    ScanEvent::Finished(_total) => {
                        finished = true;
                    }
                }
            }
            if finished {
                st.scanning = false;
                let sm = st.cfg.sort_mode;
                let sd = st.cfg.sort_desc;
                let pc = st.cfg.play_counts.clone();
                sort_tracks(&mut st.tracks, sm, sd, &pc);
                save_cached_map(&st.tracks);
                st.rebuild_groups();
                st.restore_last_track_selection();
            } else {
                st.rebuild_visible();
            }
            st.invalidate();
            return LRESULT(0);
        }
        WM_APP_AUDIO => {
            let Ok(mut st) = state_cell.try_borrow_mut() else {
                return LRESULT(0);
            };
            let notifs = st.engine.poll_notifications();
            for n in notifs {
                match n {
                    AudioNotify::AutoAdvanced { new_duration_ms, pre_rolled_frames } => {
                        st.engine.errors_in_a_row = 0;
                        if st.sleep_after_track {
                            st.sleep_after_track = false;
                            st.engine.stop();
                            st.sync_playback_ui_state();
                            st.set_status("Sleep timer paused playback", 4);
                        } else {
                            st.engine.advance_state_after_auto(new_duration_ms, pre_rolled_frames);
                            st.on_track_activated();
                        }
                    }
                    AudioNotify::TrackFinished => {
                        st.engine.errors_in_a_row = 0;
                        if st.sleep_after_track {
                            st.sleep_after_track = false;
                            st.engine.stop();
                            st.sync_playback_ui_state();
                            st.set_status("Sleep timer paused playback", 4);
                        } else if st.engine.next(true) {
                            st.on_track_activated();
                        } else {
                            st.sync_playback_ui_state();
                        }
                    }
                    AudioNotify::Error(err) => {
                        st.engine.errors_in_a_row += 1;
                        st.set_status(format!("Decode notice: {err}"), 4);
                        if st.engine.errors_in_a_row < 4 {
                            if st.engine.next(true) {
                                st.on_track_activated();
                            }
                        } else {
                            st.sync_playback_ui_state();
                        }
                    }
                }
            }
            return LRESULT(0);
        }
        WM_TIMER => {
            let tid = wparam.0;
            let Ok(mut st) = state_cell.try_borrow_mut() else {
                return LRESULT(0);
            };
            if tid == TIMER_ANIM {
                let playing = st.engine.is_playing();
                if playing {
                    st.spin_angle = (st.spin_angle + 1.1) % 360.0;
                    st.eq_phase += 0.35;
                }
                let vis_on = st.cfg.visualizer_enabled;
                if vis_on {
                    let tap_ptr = st.engine.tap() as *const crate::audio::analyzer::AudioTap;
                    st.analyzer.update(&*tap_ptr, playing);
                }
                st.sync_anim_timer();
                st.invalidate();
            } else if tid == TIMER_SLOW {
                let (_ws, priv_b) = get_process_memory_mb();
                st.ram_mb = priv_b;

                // Sleep timer countdown + smooth 5-second fade-out
                if let Some(dl) = st.sleep_deadline {
                    let now = Instant::now();
                    if now >= dl {
                        st.sleep_deadline = None;
                        st.engine.dsp().set_sleep_fade(1.0);
                        st.engine.pause();
                        st.sync_playback_ui_state();
                    } else {
                        let rem = dl.duration_since(now).as_secs_f32();
                        if rem < 5.0 {
                            st.engine.dsp().set_sleep_fade((rem / 5.0).clamp(0.0, 1.0));
                        }
                    }
                }

                let playing = st.engine.is_playing();
                let pos = st.engine.position_ms();
                let dur = st.engine.duration_ms();
                let has_t = st.engine.current_track.is_some();
                if let Some(ref smtc) = st.smtc {
                    if playing {
                        smtc.update_timeline(pos, dur);
                    }
                }
                if st.is_visible {
                    if let Some(ref tb) = st.taskbar {
                        tb.set_progress(pos, dur, playing, has_t);
                    }
                }
            }
            return LRESULT(0);
        }
        WM_DROPFILES => {
            let hdrop = HDROP(wparam.0 as *mut _);
            let count = DragQueryFileW(hdrop, u32::MAX, None);
            let mut paths = Vec::new();
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, None);
                let mut buf = vec![0u16; (len + 1) as usize];
                DragQueryFileW(hdrop, i, Some(&mut buf));
                let s = String::from_utf16_lossy(&buf[..len as usize]);
                if !s.is_empty() {
                    paths.push(PathBuf::from(s));
                }
            }
            DragFinish(hdrop);
            state_cell.borrow_mut().handle_dropped_paths(paths);
            return LRESULT(0);
        }
        WM_COPYDATA => {
            let cds = &*(lparam.0 as *const COPYDATASTRUCT);
            if cds.dwData == 0x4E415641 && !cds.lpData.is_null() && cds.cbData > 0 {
                let slice = std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize);
                if let Ok(path_str) = std::str::from_utf8(slice) {
                    let mut st = state_cell.borrow_mut();
                    st.show_from_tray();
                    let p = PathBuf::from(path_str.trim());
                    if p.exists() {
                        st.handle_dropped_paths(vec![p]);
                    }
                }
            }
            return LRESULT(1);
        }
        WM_MOUSEMOVE => {
            let mut st = state_cell.borrow_mut();
            let scale = st.dpi() / 96.0;
            let x = (lparam.0 & 0xFFFF) as i16 as f32 / scale;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / scale;

            match st.drag_mode {
                DragMode::Seek => {
                    apply_seek_from_x(&mut st, x);
                    return LRESULT(0);
                }
                DragMode::Volume => {
                    apply_volume_from_x(&mut st, x);
                    return LRESULT(0);
                }
                DragMode::Scrollbar { grab_offset } => {
                    let vp_h = (st.list_viewport.bottom - st.list_viewport.top).max(1.0);
                    let frac = ((y - st.list_viewport.top - grab_offset) / vp_h).clamp(0.0, 1.0);
                    st.scroll_y = (frac * st.max_scroll_y).clamp(0.0, st.max_scroll_y);
                    st.invalidate();
                    return LRESULT(0);
                }
                DragMode::EqPreamp => {
                    let r = st.eq_preamp_rect;
                    let db = db_from_slider_y(r, y);
                    st.cfg.eq_preamp_db = db;
                    st.apply_dsp_config();
                    st.invalidate();
                    return LRESULT(0);
                }
                DragMode::EqBand(idx) => {
                    let r = st.eq_band_rects[idx];
                    let db = db_from_slider_y(r, y);
                    st.cfg.eq_bands_db[idx] = db;
                    st.cfg.eq_preset = "custom".to_string();
                    st.cfg.eq_enabled = true;
                    st.apply_dsp_config();
                    st.invalidate();
                    return LRESULT(0);
                }
                DragMode::Crossfade => {
                    let r = st.crossfade_rect;
                    let frac = ((x - r.left) / (r.right - r.left).max(1.0)).clamp(0.0, 1.0);
                    st.cfg.crossfade_secs = (frac * 8.0 * 2.0).round() / 2.0;
                    st.engine.set_crossfade_secs(st.cfg.crossfade_secs);
                    st.invalidate();
                    return LRESULT(0);
                }
                DragMode::None => {}
            }

            let old_hover = st.hover_target.clone();
            let old_hf = st.seek_hover_frac;
            let mut new_hover = HitTarget::None;
            for h in st.hits.iter().rev() {
                if pt_in_rect(x, y, h.rect) {
                    new_hover = h.target.clone();
                    break;
                }
            }
            st.seek_hover_frac = if new_hover == HitTarget::SeekBar {
                let r = st.seek_rect;
                let raw = ((x - r.left) / (r.right - r.left).max(1.0)).clamp(0.0, 1.0);
                Some(if st.cfg.lang == "fa" && !st.cfg.mini_mode { 1.0 - raw } else { raw })
            } else {
                None
            };
            st.hover_target = new_hover;
            if old_hover != st.hover_target || old_hf != st.seek_hover_frac {
                st.invalidate();
            }
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let deferred = {
                let mut st = state_cell.borrow_mut();
                let _ = SetFocus(Some(hwnd));
                let scale = st.dpi() / 96.0;
                let x = (lparam.0 & 0xFFFF) as i16 as f32 / scale;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / scale;

                let mut hit = HitTarget::None;
                let mut hit_rect = D2D_RECT_F::default();
                for h in st.hits.iter().rev() {
                    if pt_in_rect(x, y, h.rect) {
                        hit = h.target.clone();
                        hit_rect = h.rect;
                        break;
                    }
                }

                match hit {
                    HitTarget::SeekBar => {
                        st.drag_mode = DragMode::Seek;
                        SetCapture(hwnd);
                        apply_seek_from_x(&mut st, x);
                        DeferredModal::None
                    }
                    HitTarget::VolumeBar => {
                        st.drag_mode = DragMode::Volume;
                        SetCapture(hwnd);
                        apply_volume_from_x(&mut st, x);
                        DeferredModal::None
                    }
                    HitTarget::ScrollbarThumb => {
                        st.drag_mode = DragMode::Scrollbar {
                            grab_offset: (y - hit_rect.top).max(0.0),
                        };
                        SetCapture(hwnd);
                        DeferredModal::None
                    }
                    HitTarget::ScrollbarTrack => {
                        let vp_h = (st.list_viewport.bottom - st.list_viewport.top).max(1.0);
                        let frac = ((y - st.list_viewport.top) / vp_h).clamp(0.0, 1.0);
                        st.scroll_y = (frac * st.max_scroll_y).clamp(0.0, st.max_scroll_y);
                        st.invalidate();
                        DeferredModal::None
                    }
                    HitTarget::EqPreamp => {
                        st.drag_mode = DragMode::EqPreamp;
                        SetCapture(hwnd);
                        st.cfg.eq_preamp_db = db_from_slider_y(hit_rect, y);
                        st.apply_dsp_config();
                        st.invalidate();
                        DeferredModal::None
                    }
                    HitTarget::EqBand(idx) => {
                        st.drag_mode = DragMode::EqBand(idx);
                        SetCapture(hwnd);
                        st.cfg.eq_bands_db[idx] = db_from_slider_y(hit_rect, y);
                        st.cfg.eq_preset = "custom".to_string();
                        st.cfg.eq_enabled = true;
                        st.apply_dsp_config();
                        st.invalidate();
                        DeferredModal::None
                    }
                    HitTarget::CrossfadeSlider => {
                        st.drag_mode = DragMode::Crossfade;
                        SetCapture(hwnd);
                        let frac = ((x - hit_rect.left) / (hit_rect.right - hit_rect.left).max(1.0)).clamp(0.0, 1.0);
                        st.cfg.crossfade_secs = (frac * 8.0 * 2.0).round() / 2.0;
                        st.engine.set_crossfade_secs(st.cfg.crossfade_secs);
                        st.invalidate();
                        DeferredModal::None
                    }
                    other => handle_hit_click(&mut st, other, hit_rect),
                }
            };
            run_deferred_modal(state_cell, deferred);
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let mut st = state_cell.borrow_mut();
            if st.drag_mode != DragMode::None {
                let _ = ReleaseCapture();
                st.drag_mode = DragMode::None;
                st.cfg.save();
            }
            return LRESULT(0);
        }
        WM_RBUTTONUP => {
            let scale = state_cell.borrow().dpi() / 96.0;
            let x = (lparam.0 & 0xFFFF) as i16 as f32 / scale;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / scale;
            let hit = {
                let st = state_cell.borrow();
                st.hits
                    .iter()
                    .rev()
                    .find(|h| pt_in_rect(x, y, h.rect))
                    .map(|h| h.target.clone())
                    .unwrap_or(HitTarget::None)
            };
            if let HitTarget::TrackRow(vis_idx) | HitTarget::TrackHeart(vis_idx) = hit {
                show_track_context_menu(state_cell, vis_idx);
            }
            return LRESULT(0);
        }
        WM_MBUTTONDOWN => {
            let mut st = state_cell.borrow_mut();
            st.engine.toggle();
            st.sync_playback_ui_state();
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as f32 / 120.0;
            let mut pt = POINT {
                x: (lparam.0 & 0xFFFF) as i16 as i32,
                y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
            };
            let _ = windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut pt);
            let mut st = state_cell.borrow_mut();
            let scale = st.dpi() / 96.0;
            let x = pt.x as f32 / scale;
            let y = pt.y as f32 / scale;

            if pt_in_rect(x, y, st.list_viewport) {
                st.scroll_y = (st.scroll_y - delta * 52.0).clamp(0.0, st.max_scroll_y);
                st.invalidate();
            } else if pt_in_rect(x, y, st.volume_rect) {
                let nv = (st.cfg.volume as f32 + delta * 5.0).round().clamp(0.0, 100.0) as u8;
                st.cfg.volume = nv;
                st.cfg.muted = false;
                st.apply_dsp_config();
                st.cfg.save();
                st.invalidate();
            }
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let ctrl = (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
            let vk = wparam.0 as u16;
            let mut st = state_cell.borrow_mut();

            if vk == VK_SPACE.0 {
                st.engine.toggle();
                st.sync_playback_ui_state();
            } else if vk == VK_RIGHT.0 {
                let pos = st.engine.position_ms();
                st.engine.seek_ms(pos.saturating_add(5000));
                st.invalidate();
            } else if vk == VK_LEFT.0 {
                let pos = st.engine.position_ms();
                st.engine.seek_ms(pos.saturating_sub(5000));
                st.invalidate();
            } else if vk == VK_UP.0 {
                st.cfg.volume = (st.cfg.volume + 4).min(100);
                st.cfg.muted = false;
                st.apply_dsp_config();
                st.cfg.save();
                st.invalidate();
            } else if vk == VK_DOWN.0 {
                st.cfg.volume = st.cfg.volume.saturating_sub(4);
                st.apply_dsp_config();
                st.cfg.save();
                st.invalidate();
            } else if vk == VK_MEDIA_PLAY_PAUSE.0 {
                st.engine.toggle();
                st.sync_playback_ui_state();
            } else if vk == VK_MEDIA_NEXT_TRACK.0 {
                st.engine.next(false);
                st.on_track_activated();
            } else if vk == VK_MEDIA_PREV_TRACK.0 {
                st.engine.prev();
                st.on_track_activated();
            } else if vk == VK_MEDIA_STOP.0 {
                st.engine.stop();
                st.sync_playback_ui_state();
            } else if vk == VK_ESCAPE.0 {
                if !st.search_query.is_empty() {
                    let _ = SetWindowTextW(st.search_hwnd, &HSTRING::from(""));
                    st.search_query.clear();
                    st.rebuild_visible();
                    st.invalidate();
                } else {
                    st.hide_to_tray();
                }
            } else if ctrl && vk == VK_F.0 {
                if st.cfg.mini_mode {
                    st.toggle_mini_mode();
                }
                let _ = SetFocus(Some(st.search_hwnd));
            } else if ctrl && vk == VK_O.0 {
                drop(st);
                run_deferred_modal(state_cell, DeferredModal::AddFolder);
                return LRESULT(0);
            } else if ctrl && vk == VK_S.0 {
                let ns = !st.cfg.shuffle;
                st.cfg.shuffle = ns;
                st.engine.set_shuffle(ns);
                st.cfg.save();
                st.invalidate();
            } else if ctrl && vk == VK_R.0 {
                let nr = st.cfg.repeat.cycle();
                st.cfg.repeat = nr;
                st.engine.set_repeat(nr);
                st.cfg.save();
                st.invalidate();
            } else if ctrl && vk == VK_E.0 {
                st.right_mode = if st.right_mode == RightPanelMode::Equalizer {
                    RightPanelMode::NowPlaying
                } else {
                    RightPanelMode::Equalizer
                };
                st.invalidate();
            } else if ctrl && vk == VK_L.0 {
                st.right_mode = if st.right_mode == RightPanelMode::Lyrics {
                    RightPanelMode::NowPlaying
                } else {
                    RightPanelMode::Lyrics
                };
                st.invalidate();
            } else if ctrl && vk == VK_M.0 {
                st.toggle_mini_mode();
            } else if ctrl && vk == VK_Q.0 {
                st.quit_app();
            }
            return LRESULT(0);
        }
        WM_APP_SMOKETEST_STEP => {
            let step = wparam.0;
            match step {
                1 => {
                    let mut st = state_cell.borrow_mut();
                    println!("[smoketest] scanned tracks: {}", st.tracks.len());
                    if st.tracks.is_empty() {
                        println!("[smoketest] FAIL: no tracks scanned");
                        std::process::exit(1);
                    }
                    st.cfg.repeat = RepeatMode::One;
                    st.engine.set_repeat(RepeatMode::One);
                    st.play_visible_row(0);
                    let title = st.engine.current_track.as_ref().map(|t| t.display_title().to_string()).unwrap_or_default();
                    println!("[smoketest] playing: {title}");
                }
                2 => {
                    let mut st = state_cell.borrow_mut();
                    let pos = st.engine.position_ms();
                    let dur = st.engine.duration_ms();
                    let (ws, priv_b) = get_process_memory_mb();
                    println!(
                        "[smoketest] playing={} pos={}ms dur={}ms active_ws={:.1}MB private={:.1}MB",
                        st.engine.is_playing(),
                        pos,
                        dur,
                        ws,
                        priv_b
                    );
                    if pos < 250 {
                        println!("[smoketest] FAIL: playback position did not advance");
                        std::process::exit(1);
                    }
                    st.hide_to_tray();
                }
                3 => {
                    let mut st = state_cell.borrow_mut();
                    let hidden = !st.is_visible;
                    let still_playing = st.engine.is_playing();
                    let (ws, priv_b) = get_process_memory_mb();
                    println!(
                        "[smoketest] tray_mode: hidden={} still_playing={} tray_ws={:.1}MB private={:.1}MB",
                        hidden, still_playing, ws, priv_b
                    );
                    if !(hidden && still_playing) {
                        println!("[smoketest] RESULT: FAILED");
                        std::process::exit(1);
                    }
                    println!("[smoketest] RESULT: OK");
                    st.quit_app();
                }
                _ => {}
            }
            return LRESULT(0);
        }
        WM_CLOSE => {
            let mut st = state_cell.borrow_mut();
            if !st.quitting && st.cfg.minimize_to_tray && st.tray.is_some() {
                st.hide_to_tray();
                return LRESULT(0);
            }
            st.quit_app();
            return LRESULT(0);
        }
        WM_DESTROY => {
            let mut st = state_cell.borrow_mut();
            if !st.edit_brush.is_invalid() {
                let _ = DeleteObject(st.edit_brush.into());
            }
            let _ = DeleteObject(st.search_font.into());
            if let Some(ic) = st.win_icon.take() {
                let _ = DestroyIcon(ic);
            }
            let _ = KillTimer(Some(hwnd), TIMER_ANIM);
            let _ = KillTimer(Some(hwnd), TIMER_SLOW);
            return LRESULT(0);
        }
        _ => {}
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn db_from_slider_y(r: D2D_RECT_F, y: f32) -> f32 {
    let top = r.top + 4.0;
    let h = (r.bottom - r.top - 8.0).max(10.0);
    let norm = (1.0 - (y - top) / h).clamp(0.0, 1.0);
    ((norm * 24.0 - 12.0) * 2.0).round() / 2.0
}

fn apply_seek_from_x(st: &mut AppState, x: f32) {
    let r = st.seek_rect;
    let raw = ((x - r.left) / (r.right - r.left).max(1.0)).clamp(0.0, 1.0);
    let frac = if st.cfg.lang == "fa" && !st.cfg.mini_mode {
        1.0 - raw
    } else {
        raw
    };
    let dur = st.engine.duration_ms();
    if dur > 0 {
        st.engine.seek_ms((dur as f32 * frac) as u64);
        st.invalidate();
    }
}

fn apply_volume_from_x(st: &mut AppState, x: f32) {
    let r = st.volume_rect;
    let frac = ((x - r.left) / (r.right - r.left).max(1.0)).clamp(0.0, 1.0);
    st.cfg.volume = (frac * 100.0).round() as u8;
    st.cfg.muted = false;
    st.apply_dsp_config();
    st.invalidate();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeferredModal {
    None,
    AddFolder,
    MainMenu,
    SortMenu,
    SleepMenu,
    NewPlaylist,
    ImportM3u,
    ExportPlaylist(usize),
}

fn handle_hit_click(st: &mut AppState, hit: HitTarget, _rect: D2D_RECT_F) -> DeferredModal {
    match hit {
        HitTarget::HeaderFolder | HitTarget::EmptyChooseFolder => return DeferredModal::AddFolder,
        HitTarget::HeaderRescan => st.start_library_scan(true),
        HitTarget::HeaderTheme => {
            let next = theme::next_theme(st.theme.key);
            st.apply_theme(next);
            st.set_status(format!("{}: {}", Tr::get(&st.cfg.lang, "theme"), next.name(&st.cfg.lang)), 2);
        }
        HitTarget::HeaderEq => {
            st.right_mode = if st.right_mode == RightPanelMode::Equalizer {
                RightPanelMode::NowPlaying
            } else {
                RightPanelMode::Equalizer
            };
            st.invalidate();
        }
        HitTarget::HeaderLyrics => {
            st.right_mode = if st.right_mode == RightPanelMode::Lyrics {
                RightPanelMode::NowPlaying
            } else {
                RightPanelMode::Lyrics
            };
            st.invalidate();
        }
        HitTarget::HeaderMini | HitTarget::MiniExpand => st.toggle_mini_mode(),
        HitTarget::HeaderPin => {
            let en = !st.cfg.always_on_top;
            st.set_always_on_top(en);
        }
        HitTarget::HeaderMenu => return DeferredModal::MainMenu,
        HitTarget::Tab(tab) => {
            st.tab = tab;
            st.drill_title = None;
            st.drill_indices = None;
            st.active_playlist_idx = None;
            st.scroll_y = 0.0;
            st.rebuild_visible();
            st.invalidate();
        }
        HitTarget::SearchClear => {
            unsafe {
                let _ = SetWindowTextW(st.search_hwnd, &HSTRING::from(""));
            }
            st.search_query.clear();
            st.rebuild_visible();
            st.invalidate();
        }
        HitTarget::SortButton => return DeferredModal::SortMenu,
        HitTarget::BackDrill => {
            st.drill_title = None;
            st.drill_indices = None;
            st.active_playlist_idx = None;
            st.scroll_y = 0.0;
            st.rebuild_visible();
            st.invalidate();
        }
        HitTarget::PlayDrillAll => {
            if !st.visible_indices.is_empty() {
                st.play_visible_row(0);
            }
        }
        HitTarget::NewPlaylist => return DeferredModal::NewPlaylist,
        HitTarget::ImportM3u => return DeferredModal::ImportM3u,
        HitTarget::TrackRow(vis_i) => st.play_visible_row(vis_i),
        HitTarget::TrackHeart(vis_i) => {
            if let Some(&lib_i) = st.visible_indices.get(vis_i) {
                let key = st.tracks[lib_i].key.clone();
                if st.cfg.favorites.contains(&key) {
                    st.cfg.favorites.remove(&key);
                } else {
                    st.cfg.favorites.insert(key);
                }
                st.cfg.save();
                if st.tab == LibraryTab::Favorites {
                    st.rebuild_visible();
                }
                st.invalidate();
            }
        }
        HitTarget::GroupCard(idx) => {
            let grp = if st.tab == LibraryTab::Albums {
                st.albums.get(idx).cloned()
            } else {
                st.artists.get(idx).cloned()
            };
            if let Some(g) = grp {
                st.drill_title = Some(g.name);
                st.drill_indices = Some(g.track_indices);
                st.scroll_y = 0.0;
                st.rebuild_visible();
                st.invalidate();
            }
        }
        HitTarget::PlaylistRow(idx) => {
            if let Some(pl) = st.playlists.playlists.get(idx) {
                st.drill_title = Some(pl.name.clone());
                st.active_playlist_idx = Some(idx);
                st.scroll_y = 0.0;
                st.rebuild_visible();
                st.invalidate();
            }
        }
        HitTarget::PlaylistPlay(idx) => {
            if let Some(pl) = st.playlists.playlists.get(idx) {
                let queue: Vec<Track> = pl
                    .track_keys
                    .iter()
                    .filter_map(|k| st.tracks.iter().find(|t| &t.key == k).cloned())
                    .collect();
                if !queue.is_empty() {
                    st.engine.set_queue(queue, 0, true);
                    st.on_track_activated();
                }
            }
        }
        HitTarget::PlaylistExport(idx) => return DeferredModal::ExportPlaylist(idx),
        HitTarget::PlaylistDelete(idx) => {
            st.playlists.delete(idx);
            st.invalidate();
        }
        HitTarget::ClearQueue => {
            st.engine.clear_up_next();
            st.invalidate();
        }
        HitTarget::RightMode(m) => {
            st.right_mode = m;
            st.invalidate();
        }
        HitTarget::NowHeart => {
            if let Some(ref tr) = st.engine.current_track {
                let k = tr.key.clone();
                if st.cfg.favorites.contains(&k) {
                    st.cfg.favorites.remove(&k);
                } else {
                    st.cfg.favorites.insert(k);
                }
                st.cfg.save();
                if st.tab == LibraryTab::Favorites {
                    st.rebuild_visible();
                }
                st.invalidate();
            }
        }
        HitTarget::NowSpeed => {
            let speeds = [1.0_f32, 1.25, 1.5, 2.0, 0.75];
            let cur_i = speeds
                .iter()
                .position(|&s| (s - st.cfg.playback_speed).abs() < 0.03)
                .unwrap_or(0);
            st.cfg.playback_speed = speeds[(cur_i + 1) % speeds.len()];
            st.apply_dsp_config();
            st.cfg.save();
            st.invalidate();
        }
        HitTarget::NowSleep => return DeferredModal::SleepMenu,
        HitTarget::Shuffle => {
            st.cfg.shuffle = !st.cfg.shuffle;
            st.engine.set_shuffle(st.cfg.shuffle);
            st.cfg.save();
            st.invalidate();
        }
        HitTarget::Prev => {
            st.engine.prev();
            st.on_track_activated();
        }
        HitTarget::PlayPause => {
            st.engine.toggle();
            st.sync_playback_ui_state();
        }
        HitTarget::Next => {
            st.engine.next(false);
            st.on_track_activated();
        }
        HitTarget::Repeat => {
            st.cfg.repeat = st.cfg.repeat.cycle();
            st.engine.set_repeat(st.cfg.repeat);
            st.cfg.save();
            st.invalidate();
        }
        HitTarget::Mute => {
            st.cfg.muted = !st.cfg.muted;
            st.apply_dsp_config();
            st.cfg.save();
            st.invalidate();
        }
        HitTarget::EqToggle => {
            st.cfg.eq_enabled = !st.cfg.eq_enabled;
            st.apply_dsp_config();
            st.cfg.save();
            st.invalidate();
        }
        HitTarget::EqReset => {
            st.cfg.eq_preset = "flat".to_string();
            st.cfg.eq_preamp_db = 0.0;
            st.cfg.eq_bands_db = [0.0; 10];
            st.apply_dsp_config();
            st.cfg.save();
            st.invalidate();
        }
        HitTarget::EqPreset(idx) => {
            if let Some(&key) = PRESET_KEYS.get(idx) {
                st.cfg.eq_preset = key.to_string();
                st.cfg.eq_bands_db = preset_bands(key);
                st.cfg.eq_enabled = key != "flat";
                st.apply_dsp_config();
                st.cfg.save();
                st.invalidate();
            }
        }
        HitTarget::SpeedChip(idx) => {
            let speeds = [0.75_f32, 1.0, 1.25, 1.5];
            if let Some(&sp) = speeds.get(idx) {
                st.cfg.playback_speed = sp;
                st.apply_dsp_config();
                st.cfg.save();
                st.invalidate();
            }
        }
        HitTarget::ReplayGainToggle => {
            st.cfg.replay_gain = !st.cfg.replay_gain;
            st.apply_dsp_config();
            st.cfg.save();
            st.invalidate();
        }
        HitTarget::LyricLine(idx) => {
            if let Some(ref lyr) = st.current_lyrics {
                if let Some(line) = lyr.lines.get(idx) {
                    if let Some(ms) = line.time_ms {
                        st.engine.seek_ms(ms);
                        st.invalidate();
                    }
                }
            }
        }
        _ => {}
    }
    DeferredModal::None
}

fn run_deferred_modal(state_cell: &RefCell<AppState>, modal: DeferredModal) {
    match modal {
        DeferredModal::None => {}
        DeferredModal::AddFolder => {
            let (hwnd, title, init) = {
                let st = state_cell.borrow();
                (
                    st.hwnd,
                    Tr::get(&st.cfg.lang, "choose_folder").to_string(),
                    st.cfg.folders.first().cloned(),
                )
            };
            if let Some(folder) = pick_folder(hwnd, &title, init.as_deref()) {
                let mut st = state_cell.borrow_mut();
                if !st.cfg.folders.iter().any(|f| f.eq_ignore_ascii_case(&folder)) {
                    st.cfg.folders.push(folder);
                    st.cfg.normalize();
                    st.cfg.save();
                    st.start_library_scan(false);
                }
            }
        }
        DeferredModal::MainMenu => show_main_menu(state_cell),
        DeferredModal::SortMenu => show_sort_menu(state_cell),
        DeferredModal::SleepMenu => show_sleep_menu(state_cell),
        DeferredModal::NewPlaylist => {
            let (hwnd, title, prompt, rtl, bg, bg2, fg) = {
                let st = state_cell.borrow();
                (
                    st.hwnd,
                    Tr::get(&st.cfg.lang, "new_playlist").to_string(),
                    Tr::get(&st.cfg.lang, "new_playlist_prompt").to_string(),
                    st.cfg.lang == "fa",
                    st.theme.panel.colorref(),
                    st.theme.panel2.colorref(),
                    st.theme.text.colorref(),
                )
            };
            if let Some(name) = prompt_text_dialog(hwnd, &title, &prompt, "", "OK", "Cancel", rtl, bg, bg2, fg) {
                let mut st = state_cell.borrow_mut();
                st.playlists.create(name);
                st.invalidate();
            }
        }
        DeferredModal::ImportM3u => {
            let (hwnd, title) = {
                let st = state_cell.borrow();
                (st.hwnd, Tr::get(&st.cfg.lang, "import_m3u").to_string())
            };
            if let Some(path) = pick_m3u_open(hwnd, &title) {
                if let Ok(content) = std::fs::read_to_string(&path) {
                    let mut st = state_cell.borrow_mut();
                    let name = Path::new(&path)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Imported")
                        .to_string();
                    let pl_idx = st.playlists.create(name);
                    let base_dir = Path::new(&path).parent().unwrap_or_else(|| Path::new("."));
                    for line in content.lines() {
                        let line = line.trim();
                        if line.is_empty() || line.starts_with('#') {
                            continue;
                        }
                        let p = PathBuf::from(line);
                        let resolved = if p.is_absolute() { p } else { base_dir.join(p) };
                        let key = norm_key(&resolved.to_string_lossy());
                        if !st.tracks.iter().any(|t| t.key == key) && resolved.is_file() {
                            st.tracks.push(read_track_metadata(&resolved));
                        }
                        st.playlists.add_track(pl_idx, &key);
                    }
                    st.rebuild_groups();
                    st.invalidate();
                }
            }
        }
        DeferredModal::ExportPlaylist(idx) => {
            let info = {
                let st = state_cell.borrow();
                st.playlists.playlists.get(idx).map(|pl| {
                    let def = format!("{}.m3u8", pl.name);
                    let paths: Vec<String> = pl
                        .track_keys
                        .iter()
                        .filter_map(|k| st.tracks.iter().find(|t| &t.key == k).map(|t| t.path.clone()))
                        .collect();
                    (st.hwnd, Tr::get(&st.cfg.lang, "export_m3u").to_string(), def, paths)
                })
            };
            if let Some((hwnd, title, def, paths)) = info {
                if let Some(dest) = pick_m3u_save(hwnd, &title, &def) {
                    let mut st = state_cell.borrow_mut();
                    let _ = st.playlists.export_m3u(idx, Path::new(&dest), &paths);
                    st.set_status("Playlist exported", 3);
                }
            }
        }
    }
}

fn show_main_menu(state_cell: &RefCell<AppState>) {
    let devs = enumerate_output_devices();
    let (hwnd, lang, folders, recursive, theme_key, output_dev, vis_on, rg_on, mini, top, tray_close) = {
        let st = state_cell.borrow();
        (
            st.hwnd,
            st.cfg.lang.clone(),
            st.cfg.folders.clone(),
            st.cfg.recursive,
            st.theme.key,
            st.cfg.output_device.clone(),
            st.cfg.visualizer_enabled,
            st.cfg.replay_gain,
            st.cfg.mini_mode,
            st.cfg.always_on_top,
            st.cfg.minimize_to_tray,
        )
    };
    let auto_on = autostart::is_enabled();

    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let lang = lang.as_str();

        let _ = AppendMenuW(menu, MF_STRING, 1, &HSTRING::from(Tr::get(lang, "choose_folder")));
        let _ = AppendMenuW(menu, MF_STRING, 2, &HSTRING::from(Tr::get(lang, "rescan")));

        if !folders.is_empty() {
            if let Ok(sub_f) = CreatePopupMenu() {
                for (i, f) in folders.iter().enumerate() {
                    let lbl = format!("✕ {f}");
                    let _ = AppendMenuW(sub_f, MF_STRING, 100 + i, &HSTRING::from(lbl));
                }
                let _ = AppendMenuW(
                    menu,
                    MF_POPUP,
                    sub_f.0 as usize,
                    &HSTRING::from(Tr::get(lang, "manage_folders")),
                );
            }
        }

        let _ = AppendMenuW(
            menu,
            MF_STRING | if recursive { MF_CHECKED } else { MF_UNCHECKED },
            3,
            &HSTRING::from(Tr::get(lang, "include_subfolders")),
        );
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

        if let Ok(sub_t) = CreatePopupMenu() {
            for (i, t) in theme::THEMES.iter().enumerate() {
                let _ = AppendMenuW(
                    sub_t,
                    MF_STRING | if t.key == theme_key { MF_CHECKED } else { MF_UNCHECKED },
                    200 + i,
                    &HSTRING::from(t.name(lang)),
                );
            }
            let _ = AppendMenuW(menu, MF_POPUP, sub_t.0 as usize, &HSTRING::from(Tr::get(lang, "theme")));
        }

        if let Ok(sub_l) = CreatePopupMenu() {
            let _ = AppendMenuW(
                sub_l,
                MF_STRING | if lang == "en" { MF_CHECKED } else { MF_UNCHECKED },
                301,
                &HSTRING::from("English"),
            );
            let _ = AppendMenuW(
                sub_l,
                MF_STRING | if lang == "fa" { MF_CHECKED } else { MF_UNCHECKED },
                302,
                &HSTRING::from("فارسی"),
            );
            let _ = AppendMenuW(menu, MF_POPUP, sub_l.0 as usize, &HSTRING::from(Tr::get(lang, "language")));
        }

        if let Ok(sub_d) = CreatePopupMenu() {
            let _ = AppendMenuW(
                sub_d,
                MF_STRING | if output_dev.is_none() { MF_CHECKED } else { MF_UNCHECKED },
                400,
                &HSTRING::from(Tr::get(lang, "default_device")),
            );
            for (i, (name, _)) in devs.iter().enumerate() {
                let _ = AppendMenuW(
                    sub_d,
                    MF_STRING | if output_dev.as_deref() == Some(name.as_str()) { MF_CHECKED } else { MF_UNCHECKED },
                    401 + i,
                    &HSTRING::from(name),
                );
            }
            let _ = AppendMenuW(menu, MF_POPUP, sub_d.0 as usize, &HSTRING::from(Tr::get(lang, "output_device")));
        }

        let _ = AppendMenuW(
            menu,
            MF_STRING | if vis_on { MF_CHECKED } else { MF_UNCHECKED },
            4,
            &HSTRING::from(Tr::get(lang, "visualizer")),
        );
        let _ = AppendMenuW(
            menu,
            MF_STRING | if rg_on { MF_CHECKED } else { MF_UNCHECKED },
            5,
            &HSTRING::from(Tr::get(lang, "replay_gain")),
        );
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(
            menu,
            MF_STRING | if mini { MF_CHECKED } else { MF_UNCHECKED },
            6,
            &HSTRING::from(Tr::get(lang, "mini_player")),
        );
        let _ = AppendMenuW(
            menu,
            MF_STRING | if top { MF_CHECKED } else { MF_UNCHECKED },
            7,
            &HSTRING::from(Tr::get(lang, "always_on_top")),
        );
        let _ = AppendMenuW(
            menu,
            MF_STRING | if tray_close { MF_CHECKED } else { MF_UNCHECKED },
            8,
            &HSTRING::from(Tr::get(lang, "close_to_tray")),
        );
        let _ = AppendMenuW(
            menu,
            MF_STRING | if auto_on { MF_CHECKED } else { MF_UNCHECKED },
            9,
            &HSTRING::from(Tr::get(lang, "autostart")),
        );
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, 10, &HSTRING::from(Tr::get(lang, "about")));
        let _ = AppendMenuW(menu, MF_STRING, 11, &HSTRING::from(Tr::get(lang, "quit")));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let cmd = TrackPopupMenuEx(
            menu,
            (TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_LEFTALIGN).0,
            pt.x,
            pt.y,
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
        let id = cmd.0 as usize;

        if id == 1 {
            run_deferred_modal(state_cell, DeferredModal::AddFolder);
            return;
        }
        if id == 10 {
            let (ws, priv_b) = get_process_memory_mb();
            let msg = if lang == "fa" {
                format!(
                    "نوا — نسخه ۲.۰.۰ (بومی Rust + Direct2D + WASAPI)\n\n\
                     مصرف رم فعلی: {:.1} MB (Private: {:.1} MB)\n\
                     اکولایزر ۱۰ بانده · پخش Gapless & Crossfade\n\
                     پشتیبانی کامل RTL فارسی · مدیا سنتر ویندوز ۱۱ (SMTC)\n\n\
                     ساخته‌شده توسط ShayanTxT",
                    ws, priv_b
                )
            } else {
                format!(
                    "Nava Player v2.0.0 — Native Rust + Direct2D + WASAPI\n\n\
                     Current RAM: {:.1} MB (Private: {:.1} MB)\n\
                     10-Band EQ · Gapless & Crossfade · Synced .lrc Lyrics\n\
                     Windows 11 SMTC & Taskbar Integration · Full Persian RTL\n\n\
                     Built by ShayanTxT",
                    ws, priv_b
                )
            };
            let _ = MessageBoxW(
                Some(hwnd),
                &HSTRING::from(msg),
                &HSTRING::from(Tr::get(lang, "about")),
                MB_OK | MB_ICONINFORMATION,
            );
            return;
        }

        let mut st = state_cell.borrow_mut();
        match id {
            2 => st.start_library_scan(true),
            3 => {
                st.cfg.recursive = !st.cfg.recursive;
                st.cfg.save();
                st.start_library_scan(true);
            }
            4 => {
                st.cfg.visualizer_enabled = !st.cfg.visualizer_enabled;
                st.cfg.save();
                st.invalidate();
            }
            5 => {
                st.cfg.replay_gain = !st.cfg.replay_gain;
                st.apply_dsp_config();
                st.cfg.save();
                st.invalidate();
            }
            6 => st.toggle_mini_mode(),
            7 => {
                let v = !st.cfg.always_on_top;
                st.set_always_on_top(v);
            }
            8 => {
                st.cfg.minimize_to_tray = !st.cfg.minimize_to_tray;
                st.cfg.save();
            }
            9 => {
                let target = !auto_on;
                if autostart::set_enabled(target) {
                    st.cfg.autostart = target;
                    st.cfg.save();
                }
            }
            11 => st.quit_app(),
            100..=199 => {
                let idx = id - 100;
                if idx < st.cfg.folders.len() {
                    st.cfg.folders.remove(idx);
                    st.cfg.normalize();
                    st.cfg.save();
                    st.start_library_scan(true);
                }
            }
            200..=299 => {
                if let Some(&t) = theme::THEMES.get(id - 200) {
                    st.apply_theme(t);
                }
            }
            301 => st.set_language("en"),
            302 => st.set_language("fa"),
            400 => {
                st.cfg.output_device = None;
                st.cfg.save();
                let wake = AppState::wakeup_fn(st.hwnd);
                st.engine.set_output_device(None, wake);
                st.apply_dsp_config();
            }
            401..=499 => {
                if let Some((name, _)) = devs.get(id - 401) {
                    st.cfg.output_device = Some(name.clone());
                    st.cfg.save();
                    let wake = AppState::wakeup_fn(st.hwnd);
                    st.engine.set_output_device(Some(name.as_str()), wake);
                    st.apply_dsp_config();
                }
            }
            _ => {}
        }
    }
}

fn show_sort_menu(state_cell: &RefCell<AppState>) {
    let (hwnd, lang, cur_mode, cur_desc) = {
        let st = state_cell.borrow();
        (st.hwnd, st.cfg.lang.clone(), st.cfg.sort_mode, st.cfg.sort_desc)
    };
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let lang = lang.as_str();
        for (i, &mode) in SortMode::ALL.iter().enumerate() {
            let lbl = match mode {
                SortMode::FolderAlbum => Tr::get(lang, "sort_folder"),
                SortMode::Title => Tr::get(lang, "sort_title"),
                SortMode::Artist => Tr::get(lang, "sort_artist"),
                SortMode::Album => Tr::get(lang, "sort_album"),
                SortMode::Duration => Tr::get(lang, "sort_duration"),
                SortMode::PlayCount => Tr::get(lang, "sort_plays"),
                SortMode::DateModified => Tr::get(lang, "sort_recent"),
            };
            let _ = AppendMenuW(
                menu,
                MF_STRING | if cur_mode == mode { MF_CHECKED } else { MF_UNCHECKED },
                10 + i,
                &HSTRING::from(lbl),
            );
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let desc_lbl = if lang == "fa" { "نزولی (معکوس)" } else { "Descending" };
        let _ = AppendMenuW(
            menu,
            MF_STRING | if cur_desc { MF_CHECKED } else { MF_UNCHECKED },
            99,
            &HSTRING::from(desc_lbl),
        );

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let cmd = TrackPopupMenuEx(
            menu,
            (TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_LEFTALIGN).0,
            pt.x,
            pt.y,
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
        let id = cmd.0 as usize;
        let mut st = state_cell.borrow_mut();
        if id == 99 {
            st.cfg.sort_desc = !st.cfg.sort_desc;
        } else if (10..20).contains(&id) {
            if let Some(&mode) = SortMode::ALL.get(id - 10) {
                st.cfg.sort_mode = mode;
            }
        } else {
            return;
        }
        st.cfg.save();
        let sm = st.cfg.sort_mode;
        let sd = st.cfg.sort_desc;
        let pc = st.cfg.play_counts.clone();
        sort_tracks(&mut st.tracks, sm, sd, &pc);
        st.rebuild_groups();
        st.invalidate();
    }
}

fn show_sleep_menu(state_cell: &RefCell<AppState>) {
    let (hwnd, lang) = {
        let st = state_cell.borrow();
        (st.hwnd, st.cfg.lang.clone())
    };
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let lang = lang.as_str();
        let _ = AppendMenuW(menu, MF_STRING, 1, &HSTRING::from(Tr::get(lang, "sleep_off")));
        let _ = AppendMenuW(menu, MF_STRING, 2, &HSTRING::from(Tr::get(lang, "sleep_after_track")));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        for mins in [15u64, 30, 45, 60, 90] {
            let lbl = if lang == "fa" {
                format!("{mins} دقیقه")
            } else {
                format!("{mins} minutes")
            };
            let _ = AppendMenuW(menu, MF_STRING, (100 + mins) as usize, &HSTRING::from(lbl));
        }

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let cmd = TrackPopupMenuEx(
            menu,
            (TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_LEFTALIGN).0,
            pt.x,
            pt.y,
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
        let mut st = state_cell.borrow_mut();
        match cmd.0 as u64 {
            1 => {
                st.sleep_deadline = None;
                st.sleep_after_track = false;
                st.engine.dsp().set_sleep_fade(1.0);
            }
            2 => {
                st.sleep_deadline = None;
                st.sleep_after_track = true;
            }
            m @ 115..=190 => {
                let mins = m - 100;
                st.sleep_after_track = false;
                st.sleep_deadline = Some(Instant::now() + Duration::from_secs(mins * 60));
            }
            _ => {}
        }
        st.invalidate();
    }
}

fn show_track_context_menu(state_cell: &RefCell<AppState>, vis_idx: usize) {
    let (hwnd, lang, track, playlists, active_pl, is_fav) = {
        let st = state_cell.borrow();
        let Some(&lib_idx) = st.visible_indices.get(vis_idx) else {
            return;
        };
        let tr = st.tracks[lib_idx].clone();
        let fav = st.cfg.favorites.contains(&tr.key);
        (
            st.hwnd,
            st.cfg.lang.clone(),
            tr,
            st.playlists.playlists.clone(),
            st.active_playlist_idx,
            fav,
        )
    };

    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let _ = AppendMenuW(menu, MF_STRING, 1, &HSTRING::from(Tr::get(&lang, "play_now")));
        let _ = AppendMenuW(menu, MF_STRING, 2, &HSTRING::from(Tr::get(&lang, "play_next")));
        let _ = AppendMenuW(menu, MF_STRING, 3, &HSTRING::from(Tr::get(&lang, "add_to_queue")));
        let _ = AppendMenuW(
            menu,
            MF_STRING | if is_fav { MF_CHECKED } else { MF_UNCHECKED },
            4,
            &HSTRING::from(Tr::get(&lang, "favorite")),
        );

        if let Ok(sub_pl) = CreatePopupMenu() {
            for (i, pl) in playlists.iter().enumerate() {
                let _ = AppendMenuW(sub_pl, MF_STRING, 200 + i, &HSTRING::from(&pl.name));
            }
            let _ = AppendMenuW(sub_pl, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(sub_pl, MF_STRING, 199, &HSTRING::from(Tr::get(&lang, "new_playlist")));
            let _ = AppendMenuW(
                menu,
                MF_POPUP,
                sub_pl.0 as usize,
                &HSTRING::from(Tr::get(&lang, "add_to_playlist")),
            );
        }

        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, 5, &HSTRING::from(Tr::get(&lang, "open_in_explorer")));
        let _ = AppendMenuW(menu, MF_STRING, 6, &HSTRING::from(Tr::get(&lang, "remove_from_list")));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let cmd = TrackPopupMenuEx(
            menu,
            (TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_LEFTALIGN).0,
            pt.x,
            pt.y,
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
        let id = cmd.0 as usize;
        if id == 199 {
            let (title, prompt, rtl, bg, bg2, fg) = {
                let st = state_cell.borrow();
                (
                    Tr::get(&st.cfg.lang, "new_playlist").to_string(),
                    Tr::get(&st.cfg.lang, "new_playlist_prompt").to_string(),
                    st.cfg.lang == "fa",
                    st.theme.panel.colorref(),
                    st.theme.panel2.colorref(),
                    st.theme.text.colorref(),
                )
            };
            if let Some(name) = prompt_text_dialog(hwnd, &title, &prompt, "", "OK", "Cancel", rtl, bg, bg2, fg) {
                let mut st = state_cell.borrow_mut();
                let idx = st.playlists.create(name);
                st.playlists.add_track(idx, &track.key);
            }
            return;
        }
        let mut st = state_cell.borrow_mut();
        match id {
            1 => st.play_visible_row(vis_idx),
            2 => {
                st.engine.play_next_queued(track);
                st.invalidate();
            }
            3 => {
                st.engine.add_to_queue(track);
                st.invalidate();
            }
            4 => {
                if st.cfg.favorites.contains(&track.key) {
                    st.cfg.favorites.remove(&track.key);
                } else {
                    st.cfg.favorites.insert(track.key);
                }
                st.cfg.save();
                st.rebuild_visible();
                st.invalidate();
            }
            5 => reveal_in_explorer(&track.path),
            6 => {
                if let Some(pl_i) = active_pl {
                    st.playlists.remove_track(pl_i, &track.key);
                    st.rebuild_visible();
                } else if let Some(pos) = st.tracks.iter().position(|t| t.key == track.key) {
                    st.tracks.remove(pos);
                    st.art_cache.invalidate(&track.path);
                    st.rebuild_groups();
                }
                st.invalidate();
            }
            200..=299 => {
                st.playlists.add_track(id - 200, &track.key);
            }
            _ => {}
        }
    }
}
