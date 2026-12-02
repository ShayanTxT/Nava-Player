use crate::i18n::Tr;
use crate::theme::Theme;
use windows::core::HSTRING;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteDC, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIIF_INFO, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    SetForegroundWindow, TrackPopupMenuEx, HICON, ICONINFO, MF_DISABLED, MF_GRAYED, MF_SEPARATOR,
    MF_STRING, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON,
};

pub const WM_APP_TRAY: u32 = 0x8000 + 20;

pub const TRAY_CMD_SHOW: u32 = 1001;
pub const TRAY_CMD_PLAY_PAUSE: u32 = 1002;
pub const TRAY_CMD_PREV: u32 = 1003;
pub const TRAY_CMD_NEXT: u32 = 1004;
pub const TRAY_CMD_QUIT: u32 = 1005;

pub struct TrayManager {
    hwnd: HWND,
    added: bool,
    hicon: Option<HICON>,
}

impl TrayManager {
    pub fn new(hwnd: HWND, theme: Theme) -> Self {
        let mut mgr = Self {
            hwnd,
            added: false,
            hicon: None,
        };
        mgr.init(theme);
        mgr
    }

    fn init(&mut self, theme: Theme) {
        self.hicon = create_vinyl_hicon(32, theme);
        unsafe {
            let mut nid = NOTIFYICONDATAW::default();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_TIP | if self.hicon.is_some() { NIF_ICON } else { Default::default() };
            nid.uCallbackMessage = WM_APP_TRAY;
            if let Some(ic) = self.hicon {
                nid.hIcon = ic;
            }
            copy_wide_fixed(&mut nid.szTip, "Nava Player");
            self.added = Shell_NotifyIconW(NIM_ADD, &nid).as_bool();
        }
    }

    pub fn update_theme(&mut self, theme: Theme) {
        if !self.added {
            return;
        }
        let new_icon = create_vinyl_hicon(32, theme);
        unsafe {
            if let Some(old) = self.hicon.take() {
                let _ = DestroyIcon(old);
            }
            self.hicon = new_icon;
            if let Some(ic) = self.hicon {
                let mut nid = NOTIFYICONDATAW::default();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = self.hwnd;
                nid.uID = 1;
                nid.uFlags = NIF_ICON;
                nid.hIcon = ic;
                let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
            }
        }
    }

    pub fn update_tooltip(&self, tip: &str) {
        if !self.added {
            return;
        }
        unsafe {
            let mut nid = NOTIFYICONDATAW::default();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_TIP;
            copy_wide_fixed(&mut nid.szTip, tip);
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    pub fn show_balloon(&self, title: &str, body: &str) {
        if !self.added {
            return;
        }
        unsafe {
            let mut nid = NOTIFYICONDATAW::default();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_INFO;
            nid.dwInfoFlags = NIIF_INFO;
            copy_wide_fixed(&mut nid.szInfoTitle, title);
            copy_wide_fixed(&mut nid.szInfo, body);
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    pub fn show_context_menu(
        &self,
        lang: &str,
        is_visible: bool,
        is_playing: bool,
        now_playing: Option<&str>,
    ) -> Option<u32> {
        unsafe {
            let menu = CreatePopupMenu().ok()?;
            let show_lbl = if is_visible {
                Tr::get(lang, "hide_window")
            } else {
                Tr::get(lang, "show_window")
            };
            let _ = AppendMenuW(menu, MF_STRING, TRAY_CMD_SHOW as usize, &HSTRING::from(show_lbl));

            let np_lbl = match now_playing {
                Some(t) if !t.is_empty() => format!("♫ {t}"),
                _ => Tr::get(lang, "nothing_playing").to_string(),
            };
            let _ = AppendMenuW(
                menu,
                MF_STRING | MF_DISABLED | MF_GRAYED,
                0,
                &HSTRING::from(np_lbl),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

            let play_lbl = if is_playing {
                Tr::get(lang, "pause")
            } else {
                Tr::get(lang, "play")
            };
            let _ = AppendMenuW(menu, MF_STRING, TRAY_CMD_PLAY_PAUSE as usize, &HSTRING::from(play_lbl));
            let _ = AppendMenuW(menu, MF_STRING, TRAY_CMD_PREV as usize, &HSTRING::from(Tr::get(lang, "prev")));
            let _ = AppendMenuW(menu, MF_STRING, TRAY_CMD_NEXT as usize, &HSTRING::from(Tr::get(lang, "next")));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, TRAY_CMD_QUIT as usize, &HSTRING::from(Tr::get(lang, "quit")));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenuEx(
                menu,
                (TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_LEFTALIGN | TPM_BOTTOMALIGN).0,
                pt.x,
                pt.y,
                self.hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
            if cmd.0 > 0 {
                Some(cmd.0 as u32)
            } else {
                None
            }
        }
    }
}

impl Drop for TrayManager {
    fn drop(&mut self) {
        unsafe {
            if self.added {
                let mut nid = NOTIFYICONDATAW::default();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = self.hwnd;
                nid.uID = 1;
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                self.added = false;
            }
            if let Some(ic) = self.hicon.take() {
                let _ = DestroyIcon(ic);
            }
        }
    }
}

fn copy_wide_fixed(dst: &mut [u16], text: &str) {
    dst.fill(0);
    let max_chars = dst.len().saturating_sub(1);
    for (i, ch) in text.encode_utf16().take(max_chars).enumerate() {
        dst[i] = ch;
    }
}

/// Generates a crisp anti-aliased vinyl + music note HICON matching the active theme.
pub fn create_vinyl_hicon(size: i32, theme: Theme) -> Option<HICON> {
    let mut pixels = vec![0u32; (size * size) as usize];
    let s = size as f32;
    let cx = s * 0.5;
    let cy = s * 0.5;
    let r = s * 0.46;

    for py in 0..size {
        for px in 0..size {
            let x = px as f32 + 0.5 - cx;
            let y = py as f32 + 0.5 - cy;
            let dist = (x * x + y * y).sqrt();
            let cov = (r - dist + 0.6).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let t = ((px as f32 + py as f32) / (2.0 * s)).clamp(0.0, 1.0);
            let mut red = theme.accent.r as f32 * (1.0 - t) + theme.accent2.r as f32 * t;
            let mut grn = theme.accent.g as f32 * (1.0 - t) + theme.accent2.g as f32 * t;
            let mut blu = theme.accent.b as f32 * (1.0 - t) + theme.accent2.b as f32 * t;

            // Subtle vinyl grooves
            let norm_d = dist / r;
            if (norm_d - 0.78).abs() < 0.025 || (norm_d - 0.64).abs() < 0.025 {
                red *= 0.78;
                grn *= 0.78;
                blu *= 0.78;
            }

            // Music note glyph in center
            let nx = x / r;
            let ny = y / r;
            let in_beam = nx >= -0.22 && nx <= 0.42 && ny >= -0.45 && ny <= -0.24;
            let in_stem1 = nx >= -0.22 && nx <= -0.09 && ny >= -0.30 && ny <= 0.28;
            let in_stem2 = nx >= 0.29 && nx <= 0.42 && ny >= -0.40 && ny <= 0.16;
            let d_head1 = ((nx + 0.24) * (nx + 0.24) / 0.04 + (ny - 0.30) * (ny - 0.30) / 0.026) <= 1.0;
            let d_head2 = ((nx - 0.25) * (nx - 0.25) / 0.04 + (ny - 0.18) * (ny - 0.18) / 0.026) <= 1.0;
            if in_beam || in_stem1 || in_stem2 || d_head1 || d_head2 {
                red = theme.on_accent.r as f32;
                grn = theme.on_accent.g as f32;
                blu = theme.on_accent.b as f32;
            }

            let a = (cov * 255.0) as u32;
            let r_u = ((red as u32 * a) / 255).min(255);
            let g_u = ((grn as u32 * a) / 255).min(255);
            let b_u = ((blu as u32 * a) / 255).min(255);
            pixels[(py * size + px) as usize] = (a << 24) | (r_u << 16) | (g_u << 8) | b_u;
        }
    }

    bgra_pixels_to_hicon(size, size, &pixels)
}

pub fn bgra_pixels_to_hicon(w: i32, h: i32, pixels: &[u32]) -> Option<HICON> {
    unsafe {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let hbm_color = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        if !bits.is_null() {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u32, (w * h) as usize);
        }
        let hbm_mask = CreateBitmap(w, h, 1, 1, None);
        let ii = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let icon = CreateIconIndirect(&ii).ok();
        let _ = DeleteObject(hbm_color.into());
        let _ = DeleteObject(hbm_mask.into());
        let _ = DeleteDC(Default::default());
        icon
    }
}
