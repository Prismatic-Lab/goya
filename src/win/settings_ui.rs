//! The settings window (also the model manager and first-run download screen): Persian, right-to-left
//! (WS_EX_LAYOUTRTL), standard controls in Vazirmatn.
use super::gfx::{self, font, FONT_UI};
use super::{app, fa_digits, mb, sys};
use crate::catalog;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const ID_LIST: i32 = 201;
const ID_USE: i32 = 202;
const ID_DELETE: i32 = 203;
const ID_CANCEL: i32 = 204;
const ID_PROGRESS: i32 = 205;
const ID_STATUS: i32 = 206;
const ID_HOTKEY: i32 = 210;
const ID_HOTKEY_SET: i32 = 211;
const ID_LIVE: i32 = 212;
const ID_PUNCT: i32 = 213;
const ID_LOWCPU: i32 = 214;
const ID_AUTOSTART: i32 = 215;
const ID_MICPRIV: i32 = 216;
const ID_SHOWBAR: i32 = 217;
const ID_TEST: i32 = 218;
const ID_CLOSE: i32 = 219;
const ID_LISTEN: i32 = 220;

fn item(id: i32) -> HWND {
    unsafe { GetDlgItem(app().settings_hwnd, id).unwrap_or_default() }
}

pub fn open() {
    let a = app();
    unsafe {
        if !a.settings_hwnd.is_invalid() {
            let _ = ShowWindow(a.settings_hwnd, SW_SHOWNORMAL);
            let _ = SetForegroundWindow(a.settings_hwnd);
            refresh();
            return;
        }
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc_),
            hInstance: a.hinst,
            hCursor: LoadCursorW(HINSTANCE::default(), IDC_ARROW).unwrap_or_default(),
            hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH((windows::Win32::Graphics::Gdi::COLOR_BTNFACE.0 + 1) as usize as *mut _),
            lpszClassName: w!("GoyaSettings"),
            hIcon: sys::app_icon(a.hinst, 32),
            hIconSm: sys::app_icon(a.hinst, 16),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let h = CreateWindowExW(
            WS_EX_LAYOUTRTL | WS_EX_CONTROLPARENT,
            w!("GoyaSettings"),
            w!("گویا — تنظیمات و مدل‌ها"),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            600,
            760,
            HWND::default(),
            HMENU::default(),
            a.hinst,
            None,
        )
        .unwrap_or_default();
        a.settings_hwnd = h;
        build(h);
        let _ = ShowWindow(h, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(h);
        refresh();
    }
}

unsafe fn ctl(parent: HWND, class: PCWSTR, text: &str, style: u32, x: f32, y: f32, w: f32, h: f32, id: i32, s: f32, f: windows::Win32::Graphics::Gdi::HFONT) -> HWND {
    let c = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        class,
        &gfx::hstr(text),
        WINDOW_STYLE(style) | WS_CHILD | WS_VISIBLE,
        (x * s) as i32,
        (y * s) as i32,
        (w * s) as i32,
        (h * s) as i32,
        parent,
        HMENU(id as isize as *mut _),
        app().hinst,
        None,
    )
    .unwrap_or_default();
    SendMessageW(c, WM_SETFONT, WPARAM(f.0 as usize), LPARAM(1));
    c
}

unsafe fn build(h: HWND) {
    let s = sys::dpi_scale(h);
    // client size 580 x 720 DIP
    let mut rc = RECT { left: 0, top: 0, right: (580.0 * s) as i32, bottom: (722.0 * s) as i32 };
    let _ = AdjustWindowRectEx(&mut rc, WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX, false, WS_EX_LAYOUTRTL);
    let _ = SetWindowPos(h, HWND::default(), 0, 0, rc.right - rc.left, rc.bottom - rc.top, SWP_NOMOVE | SWP_NOZORDER);
    let f = font(FONT_UI, (13.0 * s) as i32, false);
    let fb = font(FONT_UI, (17.0 * s) as i32, true);
    let st = w!("STATIC");
    let bt = w!("BUTTON");
    let ss = 0u32; // SS_LEFT
    let bs = (BS_PUSHBUTTON as u32) | WS_TABSTOP.0;
    let cb = (BS_AUTOCHECKBOX as u32) | WS_TABSTOP.0;
    let gb = BS_GROUPBOX as u32;
    ctl(h, st, "گویا — تایپ صوتی آفلاین برای ویندوز", ss, 16.0, 10.0, 548.0, 30.0, -1, s, fb);
    ctl(h, st, "همه‌چیز روی همین کامپیوتر پردازش می‌شود؛ صدای شما جایی فرستاده نمی‌شود. در هر برنامه‌ای مکان‌نما را بگذارید و میکروفون نوار گویا یا میانبر را بزنید.", ss, 16.0, 40.0, 548.0, 40.0, -1, s, f);

    ctl(h, bt, "مدل گفتار (یک بار دانلود می‌شود؛ به‌روزرسانی برنامه دوباره دانلودش نمی‌کند)", gb, 10.0, 84.0, 560.0, 250.0, -1, s, f);
    ctl(h, w!("LISTBOX"), "", (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32 | WS_VSCROLL.0 | WS_BORDER.0 | WS_TABSTOP.0, 22.0, 110.0, 536.0, 128.0, ID_LIST, s, f);
    ctl(h, bt, "دانلود و استفاده", bs, 22.0, 244.0, 150.0, 30.0, ID_USE, s, f);
    ctl(h, bt, "حذف مدل", bs, 180.0, 244.0, 100.0, 30.0, ID_DELETE, s, f);
    ctl(h, bt, "توقف دانلود", bs, 288.0, 244.0, 110.0, 30.0, ID_CANCEL, s, f);
    ctl(h, PROGRESS_CLASSW, "", 0, 22.0, 282.0, 536.0, 14.0, ID_PROGRESS, s, f);
    ctl(h, st, "", ss | 0x4000 /* SS_ENDELLIPSIS */, 22.0, 300.0, 536.0, 26.0, ID_STATUS, s, f);

    ctl(h, bt, "تنظیمات", gb, 10.0, 342.0, 560.0, 222.0, -1, s, f);
    ctl(h, st, "میانبر شروع/توقف شنیدن:", ss, 22.0, 370.0, 170.0, 24.0, -1, s, f);
    let hk = ctl(h, HOTKEY_CLASSW, "", WS_TABSTOP.0 | WS_BORDER.0, 196.0, 366.0, 200.0, 28.0, ID_HOTKEY, s, f);
    // the hotkey control shows key names in English: keep it left-to-right inside the RTL window
    let ex = GetWindowLongPtrW(hk, GWL_EXSTYLE);
    SetWindowLongPtrW(hk, GWL_EXSTYLE, ex & !(WS_EX_LAYOUTRTL.0 as isize));
    ctl(h, bt, "ثبت میانبر", bs, 404.0, 366.0, 110.0, 28.0, ID_HOTKEY_SET, s, f);
    ctl(h, bt, "تایپ زنده: متن موقت هم تایپ و بعد با پاک‌کردن اصلاح شود (آزمایشی)", cb, 22.0, 402.0, 536.0, 26.0, ID_LIVE, s, f);
    ctl(h, bt, "نقطه‌گذاری خودکار (، . ؟)", cb, 22.0, 430.0, 536.0, 26.0, ID_PUNCT, s, f);
    ctl(h, bt, "کم‌مصرف (برای کامپیوترهای ضعیف)", cb, 22.0, 458.0, 536.0, 26.0, ID_LOWCPU, s, f);
    ctl(h, bt, "اجرا با شروع ویندوز", cb, 22.0, 486.0, 536.0, 26.0, ID_AUTOSTART, s, f);
    ctl(h, bt, "تنظیمات میکروفون ویندوز", bs, 22.0, 520.0, 190.0, 30.0, ID_MICPRIV, s, f);
    ctl(h, bt, "نمایش نوار گویا", bs, 220.0, 520.0, 150.0, 30.0, ID_SHOWBAR, s, f);

    ctl(h, bt, "آزمایش: اینجا کلیک کنید و بگویید", gb, 10.0, 572.0, 560.0, 100.0, -1, s, f);
    ctl(h, w!("EDIT"), "", (ES_MULTILINE | ES_AUTOVSCROLL | ES_RIGHT) as u32 | WS_VSCROLL.0 | WS_BORDER.0 | WS_TABSTOP.0, 22.0, 596.0, 420.0, 66.0, ID_TEST, s, f);
    ctl(h, bt, "شروع / توقف", bs, 450.0, 596.0, 108.0, 30.0, ID_LISTEN, s, f);

    ctl(h, st, &format!("نسخهٔ {} · موتور tinyasr (GPL-3.0) · فونت وزیرمتن", fa_digits(env!("CARGO_PKG_VERSION"))), ss, 16.0, 686.0, 420.0, 24.0, -1, s, f);
    ctl(h, bt, "بستن", bs, 470.0, 682.0, 100.0, 30.0, ID_CLOSE, s, f);
    SendMessageW(item(ID_PROGRESS), PBM_SETRANGE32, WPARAM(0), LPARAM(1000));
}

fn model_line(e: &catalog::Entry) -> String {
    let a = app();
    let mut state = String::new();
    if a.model_ready(e.id) || a.store.is_ready(e) {
        state = if a.cfg.model == e.id { "✓ فعال".into() } else { "نصب‌شده".into() };
    } else if let Some(d) = &a.dl {
        let s = d.state.lock().unwrap();
        if s.id == e.id {
            state = "در حال دانلود…".into();
        }
    }
    if state.is_empty() {
        let p = a.store.partial_bytes(e);
        if p > 0 {
            state = fa_digits(&format!("نیمه‌کاره {}٪", p * 100 / e.gz_size));
        }
    }
    let size = format!("{} مگابایت", mb(e.gz_size));
    if state.is_empty() {
        format!("{} ({}) — {}", e.title, e.id, size)
    } else {
        format!("{} ({}) — {} — {}", e.title, e.id, size, state)
    }
}

fn selected() -> Option<catalog::Entry> {
    let i = unsafe { SendMessageW(item(ID_LIST), LB_GETCURSEL, WPARAM(0), LPARAM(0)).0 };
    if i < 0 { None } else { catalog::MODELS.get(i as usize).copied() }
}

fn set_check(id: i32, on: bool) {
    unsafe {
        SendMessageW(item(id), BM_SETCHECK, WPARAM(if on { 1 } else { 0 }), LPARAM(0));
    }
}
fn checked(id: i32) -> bool {
    unsafe { SendMessageW(item(id), BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1 }
}
fn set_text(id: i32, s: &str) {
    unsafe {
        let _ = SetWindowTextW(item(id), &gfx::hstr(s));
    }
}

/// Updates the window from the app state (cheap; called on every change and download tick).
pub fn refresh() {
    let a = app();
    let h = a.settings_hwnd;
    if h.is_invalid() {
        return;
    }
    unsafe {
        let list = item(ID_LIST);
        let sel = SendMessageW(list, LB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
        let count = SendMessageW(list, LB_GETCOUNT, WPARAM(0), LPARAM(0)).0;
        for (i, e) in catalog::MODELS.iter().enumerate() {
            let t = gfx::hstr(&model_line(e));
            if (i as isize) < count {
                // replace only when changed (avoids flicker)
                let n = SendMessageW(list, LB_GETTEXTLEN, WPARAM(i), LPARAM(0)).0.max(0) as usize;
                let mut buf = vec![0u16; n + 1];
                SendMessageW(list, LB_GETTEXT, WPARAM(i), LPARAM(buf.as_mut_ptr() as isize));
                if String::from_utf16_lossy(&buf[..n]) != t.to_string_lossy() {
                    SendMessageW(list, LB_DELETESTRING, WPARAM(i), LPARAM(0));
                    SendMessageW(list, LB_INSERTSTRING, WPARAM(i), LPARAM(t.as_ptr() as isize));
                }
            } else {
                SendMessageW(list, LB_ADDSTRING, WPARAM(0), LPARAM(t.as_ptr() as isize));
            }
        }
        let sel = if sel >= 0 { sel as usize } else { catalog::MODELS.iter().position(|e| e.id == a.cfg.model).unwrap_or(0) };
        SendMessageW(list, LB_SETCURSEL, WPARAM(sel), LPARAM(0));

        // download progress / status
        let mut status = a.status.clone();
        let mut prog = 0usize;
        if let Some(d) = &a.dl {
            let s = d.state.lock().unwrap();
            let title = catalog::find(&s.id).map(|e| e.title).unwrap_or("");
            prog = if s.total > 0 { (s.done * 1000 / s.total) as usize } else { 0 };
            status = if s.file == "vad" {
                fa_digits(&format!("دانلود تشخیص صدا (Silero VAD): {} از {} مگابایت", mb(s.done), mb(s.total)))
            } else {
                fa_digits(&format!("دانلود «{title}»: {} از {} مگابایت ({}٪)", mb(s.done), mb(s.total), prog / 10))
            };
        } else if status.is_empty() {
            status = if a.loading {
                "در حال بارگذاری مدل…".into()
            } else if a.loaded.is_some() {
                format!("آماده است. میانبر: {}", a.hotkey_label())
            } else if !a.model_ready(&a.cfg.model) {
                "مدل هنوز دانلود نشده است".into()
            } else {
                String::new()
            };
            if a.model_ready(&a.cfg.model) {
                prog = 1000;
            }
        }
        SendMessageW(item(ID_PROGRESS), PBM_SETPOS, WPARAM(prog), LPARAM(0));
        set_text(ID_STATUS, &status);
        let downloading = a.dl.is_some();
        let _ = windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(item(ID_CANCEL), downloading);
        let sel_e = selected();
        let sel_active = sel_e.map(|e| e.id == a.cfg.model).unwrap_or(false);
        let sel_ready = sel_e.map(|e| a.store.is_ready(&e)).unwrap_or(false);
        set_text(ID_USE, if sel_ready { "استفاده از این مدل" } else { "دانلود و استفاده" });
        let _ = windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(item(ID_USE), !downloading && !(sel_active && sel_ready && a.loaded.is_some()));
        let _ = windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(item(ID_DELETE), !downloading && !sel_active && (sel_ready || sel_e.map(|e| a.store.partial_bytes(&e) > 0).unwrap_or(false)));

        SendMessageW(item(ID_HOTKEY), HKM_SETHOTKEY, WPARAM((a.cfg.hotkey_vk | (sys::mod_to_hkf(a.cfg.hotkey_mods) << 8)) as usize), LPARAM(0));
        set_check(ID_LIVE, a.cfg.live_typing);
        set_check(ID_PUNCT, a.cfg.punctuation);
        set_check(ID_LOWCPU, a.cfg.low_cpu);
        set_check(ID_AUTOSTART, sys::autostart_enabled());
        set_text(ID_LISTEN, if a.listening { "توقف" } else { "شروع شنیدن" });
    }
}

fn command(id: i32, code: u32) {
    let a = app();
    match id {
        ID_LIST if code == LBN_SELCHANGE => refresh(),
        ID_LIST if code == LBN_DBLCLK => {
            if let Some(e) = selected() {
                a.use_model(e.id);
            }
        }
        ID_USE => {
            if let Some(e) = selected() {
                a.use_model(e.id);
            }
        }
        ID_DELETE => {
            if let Some(e) = selected() {
                if e.id != a.cfg.model {
                    a.store.delete(&e);
                    a.status = format!("«{}» حذف شد", e.title);
                }
            }
            refresh();
        }
        ID_CANCEL => a.cancel_download(),
        ID_HOTKEY_SET => unsafe {
            let v = SendMessageW(item(ID_HOTKEY), HKM_GETHOTKEY, WPARAM(0), LPARAM(0)).0 as u32;
            let (vk, f) = (v & 0xFF, (v >> 8) & 0xFF);
            let mods = sys::hkf_to_mod(f);
            if vk == 0 || mods == 0 {
                a.status = "میانبر باید دست‌کم یک کلید Ctrl یا Alt داشته باشد".into();
            } else {
                let (om, ov) = (a.cfg.hotkey_mods, a.cfg.hotkey_vk);
                a.cfg.hotkey_mods = mods;
                a.cfg.hotkey_vk = vk;
                if a.register_hotkey() {
                    a.status = format!("میانبر تازه: {}", a.hotkey_label());
                    a.save();
                } else {
                    let bad = a.hotkey_label();
                    a.cfg.hotkey_mods = om;
                    a.cfg.hotkey_vk = ov;
                    a.register_hotkey();
                    a.status = format!("{bad} را برنامهٔ دیگری گرفته است؛ میانبر قبلی ماند");
                }
            }
            a.bar.redraw();
            refresh();
        },
        ID_LIVE => {
            a.cfg.live_typing = checked(ID_LIVE);
            a.save();
        }
        ID_PUNCT => {
            a.cfg.punctuation = checked(ID_PUNCT);
            a.save();
        }
        ID_LOWCPU => {
            a.cfg.low_cpu = checked(ID_LOWCPU);
            a.save();
        }
        ID_AUTOSTART => sys::set_autostart(checked(ID_AUTOSTART)),
        ID_MICPRIV => sys::open_url("ms-settings:privacy-microphone"),
        ID_SHOWBAR => a.show_bar(true),
        ID_LISTEN => unsafe {
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(item(ID_TEST));
            a.toggle_listening();
            refresh();
        },
        ID_CLOSE => unsafe {
            let _ = DestroyWindow(a.settings_hwnd);
        },
        _ => {}
    }
}

unsafe extern "system" fn proc_(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_COMMAND if super::has_app() && app().settings_hwnd == h => {
            command((wp.0 & 0xFFFF) as i32, ((wp.0 >> 16) & 0xFFFF) as u32);
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(h);
            LRESULT(0)
        }
        WM_DESTROY => {
            if super::has_app() {
                app().settings_hwnd = HWND::default();
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
