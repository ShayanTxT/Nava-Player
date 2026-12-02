use windows::core::{PCWSTR, HSTRING};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE,
    REG_SZ,
};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP_VALUE: &str = "NavaPlayer";

pub fn is_enabled() -> bool {
    unsafe {
        let subkey = HSTRING::from(RUN_KEY);
        let value = HSTRING::from(APP_VALUE);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &subkey, Some(0), KEY_READ, &mut hkey).is_err() {
            return false;
        }
        let mut size = 0u32;
        let ok = RegQueryValueExW(hkey, &value, None, None, None, Some(&mut size)).is_ok();
        let _ = RegCloseKey(hkey);
        ok
    }
}

pub fn set_enabled(enabled: bool) -> bool {
    unsafe {
        let subkey = HSTRING::from(RUN_KEY);
        let value = HSTRING::from(APP_VALUE);
        let mut hkey = HKEY::default();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &subkey,
            Some(0),
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .is_err()
        {
            return false;
        }

        let res = if enabled {
            let exe = std::env::current_exe()
                .map(|p| format!("\"{}\" --autostart", p.to_string_lossy()))
                .unwrap_or_default();
            let wide: Vec<u16> = exe.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
            RegSetValueExW(hkey, &value, Some(0), REG_SZ, Some(bytes)).is_ok()
        } else {
            let err = RegDeleteValueW(hkey, &value);
            err.is_ok() || err.0 == 2 // ERROR_FILE_NOT_FOUND
        };
        let _ = RegCloseKey(hkey);
        res
    }
}
