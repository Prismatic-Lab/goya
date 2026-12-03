//! Typing into the focused window with SendInput: text as KEYEVENTF_UNICODE (UTF-16 units, so Persian, ZWNJ and
//! emoji need no keyboard layout), editing keys as virtual keys.
use windows::Win32::UI::Input::KeyboardAndMouse::*;

fn uni(u: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0),
                wScan: u,
                dwFlags: if up { KEYEVENTF_UNICODE | KEYEVENTF_KEYUP } else { KEYEVENTF_UNICODE },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn vk(k: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: k, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: 0 },
        },
    }
}

fn send(v: &[INPUT]) -> bool {
    if v.is_empty() {
        return true;
    }
    // in slices, so a long sentence is not one huge burst
    let mut ok = true;
    for c in v.chunks(128) {
        let n = unsafe { SendInput(c, std::mem::size_of::<INPUT>() as i32) };
        ok &= n as usize == c.len();
    }
    ok
}

/// Modifier keys still held from the hotkey (Ctrl+Alt) would turn typed text into shortcuts: release them first.
fn release_modifiers(v: &mut Vec<INPUT>) {
    for k in [VK_LCONTROL, VK_RCONTROL, VK_LMENU, VK_RMENU, VK_LSHIFT, VK_RSHIFT, VK_LWIN, VK_RWIN] {
        if unsafe { GetAsyncKeyState(k.0 as i32) } as u16 & 0x8000 != 0 {
            v.push(vk(k, true));
        }
    }
}

pub fn text(s: &str) -> bool {
    let mut v = Vec::new();
    release_modifiers(&mut v);
    for ch in s.chars() {
        if ch == '\n' {
            v.push(vk(VK_RETURN, false));
            v.push(vk(VK_RETURN, true));
            continue;
        }
        let mut b = [0u16; 2];
        for u in ch.encode_utf16(&mut b) {
            v.push(uni(*u, false));
            v.push(uni(*u, true));
        }
    }
    send(&v)
}

pub fn key(k: VIRTUAL_KEY, times: usize) -> bool {
    let mut v = Vec::new();
    release_modifiers(&mut v);
    for _ in 0..times {
        v.push(vk(k, false));
        v.push(vk(k, true));
    }
    send(&v)
}

pub fn backspace(n: usize) -> bool {
    key(VK_BACK, n)
}

pub fn enter() -> bool {
    key(VK_RETURN, 1)
}
