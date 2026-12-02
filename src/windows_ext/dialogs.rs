use std::path::Path;
use std::process::Command;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, CreateSolidBrush, DeleteObject, SetBkColor, SetTextColor,
    DEFAULT_CHARSET, DEFAULT_PITCH, FF_DONTCARE, FONT_CLIP_PRECISION, FONT_OUTPUT_PRECISION,
    FONT_QUALITY, FW_NORMAL, FW_SEMIBOLD, HDC, HFONT,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FileOpenDialog, FileSaveDialog, IFileOpenDialog, IFileSaveDialog, SHCreateItemFromParsingName,
    FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, IShellItem,
    SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetClientRect, GetMessageW, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, MoveWindow, PostMessageW, RegisterClassW, SendMessageW,
    SetWindowLongPtrW, SetWindowTextW, ShowWindow, TranslateMessage, BM_CLICK, BS_DEFPUSHBUTTON,
    BS_PUSHBUTTON, CS_HREDRAW, CS_VREDRAW, ES_AUTOHSCROLL, ES_LEFT, ES_RIGHT, GWLP_USERDATA,
    IDCANCEL, IDOK, MSG, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_CTLCOLORBTN,
    WM_CTLCOLORDLG, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DESTROY, WM_KEYDOWN, WM_SETFONT,
    WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_DLGMODALFRAME, WS_EX_LAYOUTRTL,
    WS_EX_RTLREADING, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

use windows::Win32::UI::Controls::EM_SETSEL;

pub fn pick_folder(owner: HWND, title: &str, initial: Option<&str>) -> Option<String> {
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let mut opts = dialog.GetOptions().ok()?;
        opts |= FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
        let _ = dialog.SetOptions(opts);
        let t = HSTRING::from(title);
        let _ = dialog.SetTitle(&t);

        if let Some(init) = initial {
            if !init.is_empty() && Path::new(init).is_dir() {
                let w = HSTRING::from(init);
                if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&w, None) {
                    let _ = dialog.SetFolder(&item);
                }
            }
        }

        if dialog.Show(Some(owner)).is_err() {
            return None;
        }
        let item = dialog.GetResult().ok()?;
        let psz = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let result = psz.to_string().ok();
        CoTaskMemFree(Some(psz.0 as *const _));
        result
    }
}

pub fn pick_m3u_open(owner: HWND, title: &str) -> Option<String> {
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let mut opts = dialog.GetOptions().ok()?;
        opts |= FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
        let _ = dialog.SetOptions(opts);
        let t = HSTRING::from(title);
        let _ = dialog.SetTitle(&t);
        let name = HSTRING::from("Playlists (*.m3u;*.m3u8)");
        let spec = HSTRING::from("*.m3u;*.m3u8");
        let filters = [COMDLG_FILTERSPEC {
            pszName: PCWSTR(name.as_ptr()),
            pszSpec: PCWSTR(spec.as_ptr()),
        }];
        let _ = dialog.SetFileTypes(&filters);
        if dialog.Show(Some(owner)).is_err() {
            return None;
        }
        let item = dialog.GetResult().ok()?;
        let psz = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let result = psz.to_string().ok();
        CoTaskMemFree(Some(psz.0 as *const _));
        result
    }
}

pub fn pick_m3u_save(owner: HWND, title: &str, default_name: &str) -> Option<String> {
    unsafe {
        let dialog: IFileSaveDialog =
            CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let mut opts = dialog.GetOptions().ok()?;
        opts |= FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT;
        let _ = dialog.SetOptions(opts);
        let t = HSTRING::from(title);
        let _ = dialog.SetTitle(&t);
        let fname = HSTRING::from(default_name);
        let _ = dialog.SetFileName(&fname);
        let ext = HSTRING::from("m3u8");
        let _ = dialog.SetDefaultExtension(&ext);
        let name = HSTRING::from("M3U8 Playlist (*.m3u8)");
        let spec = HSTRING::from("*.m3u8");
        let filters = [COMDLG_FILTERSPEC {
            pszName: PCWSTR(name.as_ptr()),
            pszSpec: PCWSTR(spec.as_ptr()),
        }];
        let _ = dialog.SetFileTypes(&filters);
        if dialog.Show(Some(owner)).is_err() {
            return None;
        }
        let item = dialog.GetResult().ok()?;
        let psz = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let result = psz.to_string().ok();
        CoTaskMemFree(Some(psz.0 as *const _));
        result
    }
}

pub fn reveal_in_explorer(path: &str) {
    let p = Path::new(path);
    if p.is_dir() {
        let _ = Command::new("explorer.exe").arg(path).spawn();
    } else {
        let norm = path.replace('/', "\\");
        let _ = Command::new("explorer.exe")
            .args(["/select,", &norm])
            .spawn();
    }
}

struct PromptState {
    edit: HWND,
    result: Option<String>,
    done: bool,
    font: HFONT,
    bg_brush: windows::Win32::Graphics::Gdi::HBRUSH,
    edit_brush: windows::Win32::Graphics::Gdi::HBRUSH,
    bg_color: u32,
    edit_color: u32,
    text_color: u32,
}

pub fn prompt_text_dialog(
    owner: HWND,
    title: &str,
    prompt: &str,
    initial: &str,
    ok_label: &str,
    cancel_label: &str,
    rtl: bool,
    bg_color: u32,
    edit_color: u32,
    text_color: u32,
) -> Option<String> {
    unsafe {
        let class_name = HSTRING::from("NavaPromptDlgClass");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(prompt_wndproc),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let mut owner_rc = RECT::default();
        let _ = GetWindowRect(owner, &mut owner_rc);
        let dlg_w = 390;
        let dlg_h = 178;
        let x = owner_rc.left + ((owner_rc.right - owner_rc.left) - dlg_w) / 2;
        let y = owner_rc.top + ((owner_rc.bottom - owner_rc.top) - dlg_h) / 2;

        let font = CreateFontW(
            -15,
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
        let _bold_font = CreateFontW(
            -15,
            0,
            0,
            0,
            FW_SEMIBOLD.0 as i32,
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

        let state = Box::new(PromptState {
            edit: HWND::default(),
            result: None,
            done: false,
            font,
            bg_brush: CreateSolidBrush(windows::Win32::Foundation::COLORREF(bg_color)),
            edit_brush: CreateSolidBrush(windows::Win32::Foundation::COLORREF(edit_color)),
            bg_color,
            edit_color,
            text_color,
        });

        let ex_style = WS_EX_DLGMODALFRAME | if rtl { WS_EX_LAYOUTRTL } else { Default::default() };
        let title_h = HSTRING::from(title);
        let hwnd = CreateWindowExW(
            ex_style,
            &class_name,
            &title_h,
            WS_POPUP | WS_CAPTION | WS_SYSMENU,
            x,
            y,
            dlg_w,
            dlg_h,
            Some(owner),
            None,
            None,
            None,
        )
        .ok()?;

        crate::windows_ext::taskbar::enable_dark_titlebar(hwnd, true);
        let state_ptr = Box::into_raw(state);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

        let mut cr = RECT::default();
        let _ = GetClientRect(hwnd, &mut cr);
        let cw = cr.right - cr.left;

        let lbl = CreateWindowExW(
            Default::default(),
            &HSTRING::from("STATIC"),
            &HSTRING::from(prompt),
            WS_CHILD | WS_VISIBLE,
            18,
            16,
            cw - 36,
            22,
            Some(hwnd),
            None,
            None,
            None,
        )
        .ok();
        if let Some(l) = lbl {
            SendMessageW(l, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        }

        let edit_ex = if rtl { WS_EX_RTLREADING } else { Default::default() };
        let edit_align = if rtl { ES_RIGHT } else { ES_LEFT };
        let edit = CreateWindowExW(
            edit_ex,
            &HSTRING::from("EDIT"),
            &HSTRING::from(initial),
            WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32 | edit_align as u32),
            18,
            46,
            cw - 36,
            30,
            Some(hwnd),
            None,
            None,
            None,
        )
        .ok();
        if let Some(ed) = edit {
            SendMessageW(ed, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
            SendMessageW(ed, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
            (*state_ptr).edit = ed;
        }

        let btn_ok = CreateWindowExW(
            Default::default(),
            &HSTRING::from("BUTTON"),
            &HSTRING::from(ok_label),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_DEFPUSHBUTTON as u32),
            cw - 196,
            92,
            84,
            32,
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(IDOK.0 as *mut _)),
            None,
            None,
        )
        .ok();
        if let Some(b) = btn_ok {
            SendMessageW(b, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        }

        let btn_cancel = CreateWindowExW(
            Default::default(),
            &HSTRING::from("BUTTON"),
            &HSTRING::from(cancel_label),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_PUSHBUTTON as u32),
            cw - 102,
            92,
            84,
            32,
            Some(hwnd),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(IDCANCEL.0 as *mut _)),
            None,
            None,
        )
        .ok();
        if let Some(b) = btn_cancel {
            SendMessageW(b, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        }

        let _ = EnableWindow(owner, false);
        let _ = ShowWindow(hwnd, SW_SHOW);
        if let Some(ed) = edit {
            let _ = SetFocus(Some(ed));
        }

        let mut msg = MSG::default();
        while !(*state_ptr).done && GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_KEYDOWN {
                let vk = msg.wParam.0 as u16;
                if vk == 0x0D {
                    // Enter
                    if let Some(b) = btn_ok {
                        SendMessageW(b, BM_CLICK, None, None);
                    }
                    continue;
                } else if vk == 0x1B {
                    // Escape
                    let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                    continue;
                }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = EnableWindow(owner, true);
        let _ = DestroyWindow(hwnd);

        let boxed = Box::from_raw(state_ptr);
        let _ = DeleteObject(boxed.font.into());
        let _ = DeleteObject(_bold_font.into());
        let _ = DeleteObject(boxed.bg_brush.into());
        let _ = DeleteObject(boxed.edit_brush.into());
        let _ = MoveWindow(owner, owner_rc.left, owner_rc.top, owner_rc.right - owner_rc.left, owner_rc.bottom - owner_rc.top, false);
        let _ = SetWindowTextW(owner, &HSTRING::from(crate::i18n::Tr::get(if rtl { "fa" } else { "en" }, "window_title")));
        boxed.result
    }
}

unsafe extern "system" fn prompt_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PromptState;
    if !ptr.is_null() {
        let st = &mut *ptr;
        match msg {
            WM_CREATE => {}
            WM_CTLCOLORDLG | WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
                let hdc = HDC(wparam.0 as *mut _);
                SetTextColor(hdc, windows::Win32::Foundation::COLORREF(st.text_color));
                SetBkColor(hdc, windows::Win32::Foundation::COLORREF(st.bg_color));
                return LRESULT(st.bg_brush.0 as isize);
            }
            WM_CTLCOLOREDIT => {
                let hdc = HDC(wparam.0 as *mut _);
                SetTextColor(hdc, windows::Win32::Foundation::COLORREF(st.text_color));
                SetBkColor(hdc, windows::Win32::Foundation::COLORREF(st.edit_color));
                return LRESULT(st.edit_brush.0 as isize);
            }
            WM_COMMAND => {
                let id = (wparam.0 & 0xFFFF) as i32;
                if id == IDOK.0 {
                    let len = GetWindowTextLengthW(st.edit);
                    let mut buf = vec![0u16; (len + 1) as usize];
                    GetWindowTextW(st.edit, &mut buf);
                    let text = String::from_utf16_lossy(&buf[..len as usize]).trim().to_string();
                    if !text.is_empty() {
                        st.result = Some(text);
                    }
                    st.done = true;
                    return LRESULT(0);
                } else if id == IDCANCEL.0 {
                    st.result = None;
                    st.done = true;
                    return LRESULT(0);
                }
            }
            WM_CLOSE | WM_DESTROY => {
                st.done = true;
                return LRESULT(0);
            }
            _ => {}
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
