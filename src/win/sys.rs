//! Small Windows helpers: icons, common controls, autostart (HKCU Run), hotkey names, opening URLs.
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn init_common_controls() {
    let ic = INITCOMMONCONTROLSEX {
        dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_STANDARD_CLASSES | ICC_PROGRESS_CLASS | ICC_HOTKEY_CLASS | ICC_WIN95_CLASSES,
    };
    unsafe {
        let _ = InitCommonControlsEx(&ic);
    }
}

fn icon(hinst: HINSTANCE, id: u16, size: i32) -> HICON {
    unsafe {
        LoadImageW(hinst, PCWSTR(id as usize as *const u16), IMAGE_ICON, size, size, LR_DEFAULTCOLOR | LR_SHARED)
            .map(|h| HICON(h.0))
            .unwrap_or_default()
    }
}
pub fn app_icon(hinst: HINSTANCE, size: i32) -> HICON {
    icon(hinst, 1, size)
}
pub fn rec_icon(hinst: HINSTANCE, size: i32) -> HICON {
    icon(hinst, 2, size)
}

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE: PCWSTR = w!("Goya");

pub fn autostart_enabled() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE, RRF_RT_REG_SZ, None, None, None) == ERROR_SUCCESS }
}

pub fn set_autostart(on: bool) {
    unsafe {
        let mut k = HKEY::default();
        if RegCreateKeyExW(HKEY_CURRENT_USER, RUN_KEY, 0, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut k, None) != ERROR_SUCCESS {
            return;
        }
        if on {
            let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            let v: Vec<u16> = format!("\"{exe}\" --autostart").encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2);
            let _ = RegSetValueExW(k, RUN_VALUE, 0, REG_SZ, Some(bytes));
        } else {
            let _ = RegDeleteValueW(k, RUN_VALUE);
        }
        let _ = RegCloseKey(k);
    }
}

/// "Ctrl+Alt+Space"
pub fn hotkey_label(mods: u32, vk: u32) -> String {
    let mut s = String::new();
    if mods & MOD_CONTROL.0 != 0 {
        s += "Ctrl+";
    }
    if mods & MOD_ALT.0 != 0 {
        s += "Alt+";
    }
    if mods & MOD_SHIFT.0 != 0 {
        s += "Shift+";
    }
    if mods & MOD_WIN.0 != 0 {
        s += "Win+";
    }
    let name = match vk {
        0x20 => "Space".to_string(),
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk).unwrap().to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        _ => unsafe {
            let sc = MapVirtualKeyW(vk, MAPVK_VK_TO_VSC);
            let mut buf = [0u16; 64];
            let n = GetKeyNameTextW((sc << 16) as i32, &mut buf);
            if n > 0 { String::from_utf16_lossy(&buf[..n as usize]) } else { format!("0x{vk:02X}") }
        },
    };
    s + &name
}

/// HKM_GETHOTKEY flags <-> RegisterHotKey modifiers
pub fn hkf_to_mod(f: u32) -> u32 {
    let mut m = 0;
    if f & HOTKEYF_SHIFT as u32 != 0 {
        m |= MOD_SHIFT.0;
    }
    if f & HOTKEYF_CONTROL as u32 != 0 {
        m |= MOD_CONTROL.0;
    }
    if f & HOTKEYF_ALT as u32 != 0 {
        m |= MOD_ALT.0;
    }
    m
}
pub fn mod_to_hkf(m: u32) -> u32 {
    let mut f = 0;
    if m & MOD_SHIFT.0 != 0 {
        f |= HOTKEYF_SHIFT as u32;
    }
    if m & MOD_CONTROL.0 != 0 {
        f |= HOTKEYF_CONTROL as u32;
    }
    if m & MOD_ALT.0 != 0 {
        f |= HOTKEYF_ALT as u32;
    }
    f
}

pub fn open_url(u: &str) {
    unsafe {
        ShellExecuteW(HWND::default(), w!("open"), &windows::core::HSTRING::from(u), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

pub fn dpi_scale(h: HWND) -> f32 {
    let d = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(h) };
    if d == 0 { 1.0 } else { d as f32 / 96.0 }
}
