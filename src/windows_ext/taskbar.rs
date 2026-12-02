use crate::windows_ext::tray::bgra_pixels_to_hicon;
use windows::core::{GUID, HSTRING};
use windows::Win32::Foundation::{HWND, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{
    ITaskbarList3, TaskbarList, TBPF_INDETERMINATE, TBPF_NOPROGRESS, TBPF_NORMAL, TBPF_PAUSED,
    THBF_ENABLED, THBN_CLICKED, THB_FLAGS, THB_ICON, THB_TOOLTIP, THUMBBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, RegisterWindowMessageW, HICON,
};

const ID_THUMB_PREV: u32 = 1;
const ID_THUMB_PLAY: u32 = 2;
const ID_THUMB_NEXT: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThumbAction {
    Prev,
    PlayPause,
    Next,
}

pub fn enable_dark_titlebar(hwnd: HWND, dark: bool) {
    unsafe {
        let val: i32 = if dark { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &val as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const _,
            std::mem::size_of_val(&corner) as u32,
        );
    }
}

pub struct TaskbarController {
    hwnd: HWND,
    pub wm_taskbar_created: u32,
    tbl: Option<ITaskbarList3>,
    buttons_added: bool,
    icon_prev: Option<HICON>,
    icon_play: Option<HICON>,
    icon_pause: Option<HICON>,
    icon_next: Option<HICON>,
}

impl TaskbarController {
    pub fn new(hwnd: HWND) -> Self {
        let wm_taskbar_created =
            unsafe { RegisterWindowMessageW(&HSTRING::from("TaskbarButtonCreated")) };
        let tbl: Option<ITaskbarList3> = unsafe {
            let clsid: GUID = TaskbarList;
            let obj: Result<ITaskbarList3, _> = CoCreateInstance(&clsid, None, CLSCTX_INPROC_SERVER);
            match obj {
                Ok(t) => {
                    let _ = t.HrInit();
                    Some(t)
                }
                Err(_) => None,
            }
        };

        let icon_prev = make_glyph_icon(GlyphKind::Prev);
        let icon_play = make_glyph_icon(GlyphKind::Play);
        let icon_pause = make_glyph_icon(GlyphKind::Pause);
        let icon_next = make_glyph_icon(GlyphKind::Next);

        Self {
            hwnd,
            wm_taskbar_created,
            tbl,
            buttons_added: false,
            icon_prev,
            icon_play,
            icon_pause,
            icon_next,
        }
    }

    pub fn ensure_buttons(&mut self, playing: bool) {
        let Some(ref tbl) = self.tbl else { return };
        let mut buttons = self.build_buttons(playing);
        unsafe {
            if !self.buttons_added {
                if tbl.ThumbBarAddButtons(self.hwnd, &buttons).is_ok() {
                    self.buttons_added = true;
                }
            } else {
                let _ = tbl.ThumbBarUpdateButtons(self.hwnd, &mut buttons);
            }
        }
    }

    pub fn on_taskbar_created(&mut self, playing: bool) {
        self.buttons_added = false;
        self.ensure_buttons(playing);
    }

    pub fn set_progress(&self, pos_ms: u64, dur_ms: u64, playing: bool, has_track: bool) {
        let Some(ref tbl) = self.tbl else { return };
        unsafe {
            if !has_track {
                let _ = tbl.SetProgressState(self.hwnd, TBPF_NOPROGRESS);
                return;
            }
            if dur_ms == 0 {
                let _ = tbl.SetProgressState(self.hwnd, TBPF_INDETERMINATE);
                return;
            }
            let _ = tbl.SetProgressState(
                self.hwnd,
                if playing { TBPF_NORMAL } else { TBPF_PAUSED },
            );
            let _ = tbl.SetProgressValue(self.hwnd, pos_ms.min(dur_ms), dur_ms);
        }
    }

    pub fn handle_wm_command(wparam: WPARAM) -> Option<ThumbAction> {
        let hi = ((wparam.0 >> 16) & 0xFFFF) as u32;
        let lo = (wparam.0 & 0xFFFF) as u32;
        if hi == THBN_CLICKED {
            match lo {
                ID_THUMB_PREV => Some(ThumbAction::Prev),
                ID_THUMB_PLAY => Some(ThumbAction::PlayPause),
                ID_THUMB_NEXT => Some(ThumbAction::Next),
                _ => None,
            }
        } else {
            None
        }
    }

    fn build_buttons(&self, playing: bool) -> [THUMBBUTTON; 3] {
        let mut b0 = THUMBBUTTON::default();
        b0.dwMask = THB_ICON | THB_TOOLTIP | THB_FLAGS;
        b0.iId = ID_THUMB_PREV;
        b0.hIcon = self.icon_prev.unwrap_or_default();
        b0.dwFlags = THBF_ENABLED;
        copy_tip(&mut b0.szTip, "Previous");

        let mut b1 = THUMBBUTTON::default();
        b1.dwMask = THB_ICON | THB_TOOLTIP | THB_FLAGS;
        b1.iId = ID_THUMB_PLAY;
        b1.hIcon = if playing {
            self.icon_pause.unwrap_or_default()
        } else {
            self.icon_play.unwrap_or_default()
        };
        b1.dwFlags = THBF_ENABLED;
        copy_tip(&mut b1.szTip, if playing { "Pause" } else { "Play" });

        let mut b2 = THUMBBUTTON::default();
        b2.dwMask = THB_ICON | THB_TOOLTIP | THB_FLAGS;
        b2.iId = ID_THUMB_NEXT;
        b2.hIcon = self.icon_next.unwrap_or_default();
        b2.dwFlags = THBF_ENABLED;
        copy_tip(&mut b2.szTip, "Next");

        [b0, b1, b2]
    }
}

impl Drop for TaskbarController {
    fn drop(&mut self) {
        unsafe {
            for ic in [
                self.icon_prev.take(),
                self.icon_play.take(),
                self.icon_pause.take(),
                self.icon_next.take(),
            ]
            .into_iter()
            .flatten()
            {
                let _ = DestroyIcon(ic);
            }
        }
    }
}

fn copy_tip(dst: &mut [u16; 260], s: &str) {
    dst.fill(0);
    for (i, ch) in s.encode_utf16().take(259).enumerate() {
        dst[i] = ch;
    }
}

enum GlyphKind {
    Prev,
    Play,
    Pause,
    Next,
}

fn make_glyph_icon(kind: GlyphKind) -> Option<HICON> {
    let sz = 20i32;
    let mut px = vec![0u32; (sz * sz) as usize];
    for y in 0..sz {
        for x in 0..sz {
            let u = (x as f32 + 0.5) / sz as f32;
            let v = (y as f32 + 0.5) / sz as f32;
            let inside = match kind {
                GlyphKind::Play => {
                    u >= 0.28 && u <= 0.78 && {
                        let t = (u - 0.28) / 0.50;
                        let half = 0.34 * (1.0 - t);
                        (v - 0.5).abs() <= half
                    }
                }
                GlyphKind::Pause => {
                    ((u >= 0.24 && u <= 0.41) || (u >= 0.59 && u <= 0.76))
                        && v >= 0.20
                        && v <= 0.80
                }
                GlyphKind::Next => {
                    let tri = u >= 0.18 && u <= 0.62 && {
                        let t = (u - 0.18) / 0.44;
                        let half = 0.29 * (1.0 - t);
                        (v - 0.5).abs() <= half
                    };
                    let bar = u >= 0.68 && u <= 0.80 && v >= 0.22 && v <= 0.78;
                    tri || bar
                }
                GlyphKind::Prev => {
                    let tri = u >= 0.38 && u <= 0.82 && {
                        let t = (0.82 - u) / 0.44;
                        let half = 0.29 * (1.0 - t);
                        (v - 0.5).abs() <= half
                    };
                    let bar = u >= 0.20 && u <= 0.32 && v >= 0.22 && v <= 0.78;
                    tri || bar
                }
            };
            if inside {
                px[(y * sz + x) as usize] = 0xFFF4ECE4;
            }
        }
    }
    bgra_pixels_to_hicon(sz, sz, &px)
}
