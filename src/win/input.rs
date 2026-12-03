//! Typing into the focused window with SendInput. Since 0.1.2:
//! - text only as KEYEVENTF_UNICODE (UTF-16 units: Persian, ZWNJ and emoji need no keyboard layout); control
//!   characters (newline, tab) become a space, so no Enter/Tab is ever sent;
//! - the only virtual key Goya can send is Backspace, and only for the experimental live-typing correction;
//! - Goya never injects modifier keys (0.1.1 injected key-ups for held Ctrl/Alt/Shift/Win, and a lone Alt/Win
//!   key-up opens the menu bar / the Start menu). Instead typing waits until they are physically released
//!   (`modifiers_down`), and each slice re-checks that nothing is held and the foreground window is unchanged.
//! Whether there is an editable target at all is decided before every batch by crate::gate (win::target).
use crate::gate::MODIFIER_VKS;
use crate::text::Act;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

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

fn back(up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: VK_BACK, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: 0 },
        },
    }
}

/// Names of the modifier keys (and `extra_vk`, the hotkey's own key) that are down right now.
pub fn modifiers_down(extra_vk: u32) -> Vec<&'static str> {
    let mut v = Vec::new();
    for (k, name) in MODIFIER_VKS {
        if unsafe { GetAsyncKeyState(k as i32) } as u16 & 0x8000 != 0 {
            v.push(name);
        }
    }
    if extra_vk != 0 && unsafe { GetAsyncKeyState(extra_vk as i32) } as u16 & 0x8000 != 0 {
        v.push("hotkey key");
    }
    v
}

/// The characters Goya may type: everything printable; control characters become a space.
pub fn sanitize(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// One keystroke unit: a character (1-2 UTF-16 units, down+up each) or a backspace.
enum Unit {
    Char(char),
    Back,
}

/// Types `acts` into `fg`. Returns the number of characters (of Text acts) that were typed; stops early, without
/// sending the rest, when the foreground window changes, a modifier key goes down, or SendInput is refused
/// (UIPI: an elevated window). `complete` tells whether everything went.
pub struct Sent {
    pub chars: usize,
    pub complete: bool,
    pub why: &'static str,
}

pub fn type_acts(acts: &[Act], fg: HWND, extra_vk: u32) -> Sent {
    let mut units = Vec::new();
    for a in acts {
        match a {
            Act::Back(n) => units.extend((0..*n).map(|_| Unit::Back)),
            Act::Text(s) => units.extend(sanitize(s).chars().map(Unit::Char)),
        }
    }
    let mut chars = 0;
    // small slices (32 keystrokes): the checks run often and one sentence is never a single huge burst
    for slice in units.chunks(32) {
        if unsafe { GetForegroundWindow() } != fg {
            return Sent { chars, complete: false, why: "foreground changed" };
        }
        if !modifiers_down(extra_vk).is_empty() {
            return Sent { chars, complete: false, why: "modifier pressed" };
        }
        let mut v = Vec::with_capacity(slice.len() * 4);
        let mut n_chars = 0;
        for u in slice {
            match u {
                Unit::Back => {
                    v.push(back(false));
                    v.push(back(true));
                }
                Unit::Char(c) => {
                    let mut b = [0u16; 2];
                    for w in c.encode_utf16(&mut b) {
                        v.push(uni(*w, false));
                        v.push(uni(*w, true));
                    }
                    n_chars += 1;
                }
            }
        }
        let sent = unsafe { SendInput(&v, std::mem::size_of::<INPUT>() as i32) };
        if sent as usize != v.len() {
            return Sent { chars, complete: false, why: "SendInput refused (elevated window?)" };
        }
        chars += n_chars;
    }
    Sent { chars, complete: true, why: "" }
}
