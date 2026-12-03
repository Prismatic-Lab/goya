//! Fills crate::gate::Probe for the window that would receive Goya's keystrokes: the foreground window (class,
//! process), the focus/caret of its thread (GetGUIThreadInfo) and the focused element from UI Automation.
//! UI Automation runs on its own MTA thread with a timeout, so a hung target app can never freeze Goya's UI thread
//! (and UIA is never asked about Goya's own windows from Goya's UI thread).
use crate::gate::{self, Probe, Uia, Verdict};
use std::sync::mpsc::{channel, sync_channel, Sender, SyncSender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{Interface, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn class_of(h: HWND) -> String {
    if h.is_invalid() {
        return String::new();
    }
    let mut b = [0u16; 256];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

fn exe_of(pid: u32) -> String {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        if r.is_err() {
            return String::new();
        }
        let full = String::from_utf16_lossy(&b[..n as usize]);
        full.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase()
    }
}

type Reply = SyncSender<Option<Uia>>;

fn worker() -> &'static Mutex<Sender<Reply>> {
    static W: OnceLock<Mutex<Sender<Reply>>> = OnceLock::new();
    W.get_or_init(|| {
        let (tx, rx) = channel::<Reply>();
        std::thread::Builder::new()
            .name("goya-uia".into())
            .spawn(move || unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let ua: Option<IUIAutomation> = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
                    .or_else(|_| CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER))
                    .ok();
                if let Some(u2) = ua.as_ref().and_then(|u| u.cast::<IUIAutomation2>().ok()) {
                    let _ = u2.SetConnectionTimeout(1000);
                    let _ = u2.SetTransactionTimeout(1000);
                }
                for reply in rx {
                    let r = ua.as_ref().and_then(|u| focused(u));
                    let _ = reply.send(r);
                }
            })
            .ok();
        Mutex::new(tx)
    })
}

unsafe fn focused(ua: &IUIAutomation) -> Option<Uia> {
    let e = ua.GetFocusedElement().ok()?;
    let control_type = e.CurrentControlType().ok()?.0;
    let value_readonly = e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).ok().map(|v| v.CurrentIsReadOnly().map(|b| b.as_bool()).unwrap_or(true));
    let text_pattern = e.GetCurrentPattern(UIA_TextPatternId).map(|p| !p.as_raw().is_null()).unwrap_or(false);
    Some(Uia {
        control_type,
        class: e.CurrentClassName().map(|s| s.to_string()).unwrap_or_default(),
        framework: e.CurrentFrameworkId().map(|s| s.to_string()).unwrap_or_default(),
        enabled: e.CurrentIsEnabled().map(|b| b.as_bool()).unwrap_or(true),
        focusable: e.CurrentIsKeyboardFocusable().map(|b| b.as_bool()).unwrap_or(false),
        has_focus: e.CurrentHasKeyboardFocus().map(|b| b.as_bool()).unwrap_or(false),
        value_readonly,
        text_pattern,
    })
}

/// The focused element per UI Automation, or None (no answer within `timeout`).
fn uia_focused(timeout: Duration) -> Option<Uia> {
    let (tx, rx) = sync_channel(1);
    worker().lock().ok()?.send(tx).ok()?;
    rx.recv_timeout(timeout).ok().flatten()
}

/// What would receive keystrokes right now.
pub struct Target {
    pub fg: HWND,
    /// the focused child window (GetGUIThreadInfo), for keeping Goya's typing history per text field window
    pub focus: HWND,
    pub probe: Probe,
    pub verdict: Verdict,
    pub ms: u128,
}

impl Target {
    /// Identity of the text field for the spacing/live-typing history.
    pub fn key(&self) -> u64 {
        (self.fg.0 as u64).rotate_left(32) ^ self.focus.0 as u64
    }
}

fn probe_once() -> (Probe, HWND, HWND) {
    let mut p = Probe::default();
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_invalid() {
            return (p, fg, HWND::default());
        }
        p.has_fg = true;
        p.fg_class = class_of(fg);
        let mut pid = 0u32;
        let tid = GetWindowThreadProcessId(fg, Some(&mut pid));
        p.fg_exe = exe_of(pid);
        p.own = pid == GetCurrentProcessId();
        let mut gi = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let mut focus = HWND::default();
        if GetGUIThreadInfo(tid, &mut gi).is_ok() {
            focus = gi.hwndFocus;
            p.focus_class = class_of(gi.hwndFocus);
            p.caret = !gi.hwndCaret.is_invalid() || (gi.flags & GUI_CARETBLINKING).0 != 0;
        }
        if p.own {
            // Goya's own windows: only the settings test box (a writable EDIT) counts; UIA is not asked
            let style = GetWindowLongW(focus, GWL_STYLE) as u32;
            p.own_test_box = p.focus_class.eq_ignore_ascii_case("Edit") && style & 0x0800 /* ES_READONLY */ == 0;
        } else {
            p.uia = uia_focused(Duration::from_millis(1500));
        }
        (p, fg, focus)
    }
}

/// Probes and decides (asking a browser once more if its accessibility tree was not ready).
pub fn check() -> Target {
    let t0 = Instant::now();
    let (mut probe, mut fg, mut focus) = probe_once();
    let mut verdict = gate::decide(&probe);
    if gate::worth_retry(&probe, verdict) {
        std::thread::sleep(Duration::from_millis(300));
        (probe, fg, focus) = probe_once();
        verdict = gate::decide(&probe);
    }
    Target { fg, focus, probe, verdict, ms: t0.elapsed().as_millis() }
}

/// Puts `s` on the clipboard as Unicode text.
pub fn copy_to_clipboard(owner: HWND, s: &str) -> bool {
    use windows::Win32::System::DataExchange::*;
    use windows::Win32::System::Memory::*;
    let w: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut opened = false;
        for _ in 0..10 {
            if OpenClipboard(owner).is_ok() {
                opened = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if !opened {
            return false;
        }
        let _ = EmptyClipboard();
        let mut ok = false;
        if let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2) {
            let p = GlobalLock(h) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
                let _ = GlobalUnlock(h);
                ok = SetClipboardData(13 /* CF_UNICODETEXT */, HANDLE(h.0)).is_ok();
                if !ok {
                    let _ = GlobalFree(h);
                }
            }
        }
        let _ = CloseClipboard();
        ok
    }
}
