//! The settings window (also the model manager and first-run download screen).
//!
//! Since 0.1.3 it is custom drawn in the Android app's Material 3 look: purple tonal palette (light and dark,
//! following the Windows app theme), cards, pill buttons, switches, an owner-drawn model list, Vazirmatn.
//! Persian right-to-left: the layout is mirrored by hand (no WS_EX_LAYOUTRTL, so GDI+ and double buffering draw
//! in plain screen coordinates). Coordinates below are in DIPs (96 dpi), scaled per monitor (WM_DPICHANGED).
//! Real child windows remain for everything focusable (buttons, switches, list, test box, hotkey box), so Tab,
//! Space, arrow keys and screen readers keep working; owner-draw (WM_DRAWITEM) only changes how they look.
use super::gfx::{self, argb, font, Painter, FONT_ICON, FONT_UI};
use super::{app, fa_digits, mb, sys};
use crate::catalog;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

const ID_LIST: i32 = 201;
const ID_USE: i32 = 202;
const ID_DELETE: i32 = 203;
const ID_CANCEL: i32 = 204;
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

// ---------- palette (Material 3 baseline, purple seed #6750A4, like the Android app) ----------
#[derive(Clone, Copy)]
struct Theme {
    bg: u32,
    card: u32,
    field: u32,
    track: u32,
    primary: u32,
    on_primary: u32,
    pc: u32,
    on_pc: u32,
    sc: u32,
    on_sc: u32,
    text: u32,
    muted: u32,
    outline: u32,
    outline_v: u32,
    error: u32,
    ok: u32,
}
const LIGHT: Theme = Theme {
    bg: 0xFEF7FF,
    card: 0xF3EDF7,
    field: 0xFEF7FF,
    track: 0xE6E0E9,
    primary: 0x6750A4,
    on_primary: 0xFFFFFF,
    pc: 0xEADDFF,
    on_pc: 0x21005D,
    sc: 0xE8DEF8,
    on_sc: 0x1D192B,
    text: 0x1D1B20,
    muted: 0x49454F,
    outline: 0x79747E,
    outline_v: 0xCAC4D0,
    error: 0xB3261E,
    ok: 0x2E7D32,
};
const DARK: Theme = Theme {
    bg: 0x141218,
    card: 0x211F26,
    field: 0x2B2930,
    track: 0x36343B,
    primary: 0xD0BCFF,
    on_primary: 0x381E72,
    pc: 0x4F378B,
    on_pc: 0xEADDFF,
    sc: 0x4A4458,
    on_sc: 0xE8DEF8,
    text: 0xE6E0E9,
    muted: 0xCAC4D0,
    outline: 0x938F99,
    outline_v: 0x49454F,
    error: 0xF2B8B5,
    ok: 0x81C995,
};

/// `a` blended towards `b` by `t` (0..1).
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| -> u32 {
        let x = ((a >> s) & 0xFF) as f32;
        let y = ((b >> s) & 0xFF) as f32;
        ((x + (y - x) * t).round() as u32).min(255) << s
    };
    ch(16) | ch(8) | ch(0)
}
/// A color with an alpha (state layers).
fn alpha(rgb: u32, a: f32) -> u32 {
    (((a * 255.0).round() as u32) << 24) | (rgb & 0xFF_FFFF)
}

// ---------- layout (DIP; physical x grows to the right, the content reads right to left) ----------
const CW: f32 = 884.0; // client width
const CH: f32 = 656.0; // client height
// right column (models) 450..860, left column (settings, test) 24..434
const MODELS_CARD: [f32; 4] = [450.0, 138.0, 860.0, 584.0];
const SETTINGS_CARD: [f32; 4] = [24.0, 138.0, 434.0, 442.0];
const TEST_CARD: [f32; 4] = [24.0, 484.0, 434.0, 584.0];
const PROGRESS: [f32; 4] = [466.0, 478.0, 844.0, 484.0];
const STATUS: [f32; 4] = [466.0, 490.0, 844.0, 516.0];
const LIST_ITEM_H: f32 = 52.0;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Filled,
    Tonal,
    Text,
    Toggle,
    List,
    Edit,
    Hotkey,
}

struct Def {
    id: i32,
    kind: Kind,
    r: [f32; 4],
    text: &'static str,
    sub: &'static str,
    on_card: bool,
}

const DEFS: &[Def] = &[
    Def { id: ID_LIST, kind: Kind::List, r: [462.0, 150.0, 848.0, 150.0 + 6.0 * LIST_ITEM_H], text: "", sub: "", on_card: true },
    Def { id: ID_USE, kind: Kind::Filled, r: [684.0, 528.0, 844.0, 568.0], text: "دانلود و استفاده", sub: "", on_card: true },
    Def { id: ID_DELETE, kind: Kind::Tonal, r: [584.0, 528.0, 676.0, 568.0], text: "حذف", sub: "", on_card: true },
    Def { id: ID_CANCEL, kind: Kind::Text, r: [466.0, 528.0, 576.0, 568.0], text: "توقف دانلود", sub: "", on_card: true },
    Def { id: ID_HOTKEY, kind: Kind::Hotkey, r: [114.0, 161.0, 240.0, 183.0], text: "", sub: "", on_card: true },
    Def { id: ID_HOTKEY_SET, kind: Kind::Tonal, r: [40.0, 154.0, 96.0, 190.0], text: "ثبت", sub: "", on_card: true },
    Def { id: ID_PUNCT, kind: Kind::Toggle, r: [32.0, 212.0, 426.0, 268.0], text: "نقطه‌گذاری خودکار", sub: "«،» و «.» و «؟» را خودش می‌گذارد", on_card: true },
    Def { id: ID_LIVE, kind: Kind::Toggle, r: [32.0, 268.0, 426.0, 324.0], text: "تایپ زنده (آزمایشی)", sub: "متن موقت هم تایپ و بعد با پاک‌کردن اصلاح می‌شود", on_card: true },
    Def { id: ID_LOWCPU, kind: Kind::Toggle, r: [32.0, 324.0, 426.0, 380.0], text: "کم‌مصرف", sub: "برای کامپیوترهای ضعیف؛ کمی کندتر", on_card: true },
    Def { id: ID_AUTOSTART, kind: Kind::Toggle, r: [32.0, 380.0, 426.0, 436.0], text: "اجرا با شروع ویندوز", sub: "گویا با ورود به ویندوز خودکار باز شود", on_card: true },
    Def { id: ID_TEST, kind: Kind::Edit, r: [190.0, 508.0, 408.0, 560.0], text: "", sub: "", on_card: true },
    Def { id: ID_LISTEN, kind: Kind::Filled, r: [40.0, 500.0, 170.0, 540.0], text: "شروع شنیدن", sub: "", on_card: true },
    Def { id: ID_MICPRIV, kind: Kind::Text, r: [676.0, 602.0, 860.0, 640.0], text: "تنظیمات میکروفون ویندوز", sub: "", on_card: false },
    Def { id: ID_SHOWBAR, kind: Kind::Text, r: [536.0, 602.0, 668.0, 640.0], text: "نمایش نوار گویا", sub: "", on_card: false },
    Def { id: ID_CLOSE, kind: Kind::Tonal, r: [24.0, 602.0, 124.0, 640.0], text: "بستن", sub: "", on_card: false },
];

fn def(id: i32) -> Option<&'static Def> {
    DEFS.iter().find(|d| d.id == id)
}

/// The painted field (rounded box) around the hotkey and test boxes.
fn field_of(d: &Def) -> [f32; 4] {
    match d.kind {
        Kind::Hotkey => [d.r[0] - 10.0, 154.0, d.r[2] + 10.0, 190.0],
        _ => [d.r[0] - 10.0, d.r[1] - 8.0, d.r[2] + 10.0, d.r[3] + 8.0],
    }
}

// ---------- window state ----------
struct Ui {
    s: f32,
    t: Theme,
    dark: bool,
    hover: HWND,
    hover_item: i32,
    edit_focus: bool,
    autostart: bool,
    lines: Vec<String>,
    bg_brush: HBRUSH,
    card_brush: HBRUSH,
    field_brush: HBRUSH,
}

static mut UI: *mut Ui = std::ptr::null_mut();
fn ui() -> &'static mut Ui {
    unsafe {
        if UI.is_null() {
            UI = Box::into_raw(Box::new(Ui {
                s: 1.0,
                t: LIGHT,
                dark: false,
                hover: HWND::default(),
                hover_item: -1,
                edit_focus: false,
                autostart: false,
                lines: Vec::new(),
                bg_brush: HBRUSH::default(),
                card_brush: HBRUSH::default(),
                field_brush: HBRUSH::default(),
            }));
        }
        &mut *UI
    }
}

fn px(v: f32) -> i32 {
    (v * ui().s).round() as i32
}
fn pxf(v: f32) -> f32 {
    v * ui().s
}
fn rect(r: [f32; 4]) -> RECT {
    RECT { left: px(r[0]), top: px(r[1]), right: px(r[2]), bottom: px(r[3]) }
}

fn item(id: i32) -> HWND {
    unsafe { GetDlgItem(app().settings_hwnd, id).unwrap_or_default() }
}

/// Windows "app mode" (Settings → Personalization → Colors).
fn system_dark() -> bool {
    let mut v = 1u32;
    let mut n = 4u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut u32 as *mut _),
            Some(&mut n),
        ) == ERROR_SUCCESS
            && v == 0
    }
}

const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_CLIPCHILDREN.0);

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
            hbrBackground: HBRUSH::default(),
            lpszClassName: w!("GoyaSettings"),
            hIcon: sys::app_icon(a.hinst, 32),
            hIconSm: sys::app_icon(a.hinst, 16),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let h = CreateWindowExW(
            WS_EX_CONTROLPARENT,
            w!("GoyaSettings"),
            w!("گویا — تنظیمات و مدل‌ها"),
            STYLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            900,
            700,
            HWND::default(),
            HMENU::default(),
            a.hinst,
            None,
        )
        .unwrap_or_default();
        a.settings_hwnd = h;
        let u = ui();
        u.s = sys::dpi_scale(h);
        u.hover = HWND::default();
        u.hover_item = -1;
        u.lines.clear();
        apply_theme(h);
        build(h);
        apply_theme(h);
        size_and_center(h, true);
        // no focus rings until the keyboard is used (Tab clears this through IsDialogMessage)
        SendMessageW(h, WM_CHANGEUISTATE, WPARAM(((UISF_HIDEFOCUS | UISF_HIDEACCEL) << 16) as usize | UIS_SET as usize), LPARAM(0));
        let _ = ShowWindow(h, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(h);
        refresh();
    }
}

/// Sizes the window for the client area at the current scale; optionally centers it on its monitor.
unsafe fn size_and_center(h: HWND, center: bool) {
    let u = ui();
    let dpi = (u.s * 96.0).round() as u32;
    let mut rc = RECT { left: 0, top: 0, right: px(CW), bottom: px(CH) };
    let _ = AdjustWindowRectExForDpi(&mut rc, STYLE, false, WS_EX_CONTROLPARENT, dpi);
    let (w, hh) = (rc.right - rc.left, rc.bottom - rc.top);
    if center {
        let mon = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            let wa = mi.rcWork;
            let x = wa.left + ((wa.right - wa.left - w) / 2).max(0);
            let y = wa.top + ((wa.bottom - wa.top - hh) / 2).max(0);
            let _ = SetWindowPos(h, HWND::default(), x, y, w, hh, SWP_NOZORDER | SWP_NOACTIVATE);
            return;
        }
    }
    let _ = SetWindowPos(h, HWND::default(), 0, 0, w, hh, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
}

/// Light/dark palette, brushes, the title bar (dark mode + caption color on Windows 11), themed scrollbars.
unsafe fn apply_theme(h: HWND) {
    let u = ui();
    u.dark = system_dark();
    u.t = if u.dark { DARK } else { LIGHT };
    for b in [u.bg_brush, u.card_brush, u.field_brush] {
        if !b.is_invalid() {
            let _ = DeleteObject(b);
        }
    }
    u.bg_brush = CreateSolidBrush(gfx::cref(u.t.bg));
    u.card_brush = CreateSolidBrush(gfx::cref(u.t.card));
    u.field_brush = CreateSolidBrush(gfx::cref(u.t.field));
    let dark = BOOL::from(u.dark);
    let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as *const _, 4);
    let cap = gfx::cref(u.t.bg);
    let _ = DwmSetWindowAttribute(h, DWMWA_CAPTION_COLOR, &cap as *const _ as *const _, 4);
    let txt = gfx::cref(u.t.text);
    let _ = DwmSetWindowAttribute(h, DWMWA_TEXT_COLOR, &txt as *const _ as *const _, 4);
    let theme = if u.dark { w!("DarkMode_Explorer") } else { w!("Explorer") };
    for id in [ID_LIST, ID_TEST] {
        let c = GetDlgItem(h, id).unwrap_or_default();
        if !c.is_invalid() {
            let _ = SetWindowTheme(c, theme, PCWSTR::null());
        }
    }
    let _ = RedrawWindow(h, None, HRGN::default(), RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_FRAME);
}

unsafe fn build(h: HWND) {
    for d in DEFS {
        let (class, style, ex): (PCWSTR, u32, u32) = match d.kind {
            Kind::Filled | Kind::Tonal | Kind::Text | Kind::Toggle => (w!("BUTTON"), BS_OWNERDRAW as u32 | WS_TABSTOP.0, 0),
            Kind::List => (
                w!("LISTBOX"),
                (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT | LBS_OWNERDRAWFIXED | LBS_HASSTRINGS) as u32 | WS_VSCROLL.0 | WS_TABSTOP.0,
                0,
            ),
            Kind::Edit => (w!("EDIT"), (ES_MULTILINE | ES_AUTOVSCROLL | ES_RIGHT) as u32 | WS_TABSTOP.0, WS_EX_RTLREADING.0),
            Kind::Hotkey => (HOTKEY_CLASSW, WS_TABSTOP.0, 0),
        };
        let r = rect(d.r);
        let c = CreateWindowExW(
            WINDOW_EX_STYLE(ex),
            class,
            &gfx::hstr(d.text),
            WINDOW_STYLE(style) | WS_CHILD | WS_VISIBLE,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            h,
            HMENU(d.id as isize as *mut _),
            app().hinst,
            None,
        )
        .unwrap_or_default();
        if matches!(d.kind, Kind::Filled | Kind::Tonal | Kind::Text | Kind::Toggle | Kind::List) {
            let _ = SetWindowSubclass(c, Some(sub_proc), d.id as usize, 0);
        }
        if d.kind == Kind::List {
            for e in catalog::MODELS.iter() {
                let t = gfx::hstr(e.title);
                SendMessageW(c, LB_ADDSTRING, WPARAM(0), LPARAM(t.as_ptr() as isize));
            }
        }
    }
    set_fonts(h);
}

/// Fonts of the native children (owner-drawn ones pick their fonts while drawing).
unsafe fn set_fonts(h: HWND) {
    let f = font(FONT_UI, px(14.0), false);
    for d in DEFS {
        let c = GetDlgItem(h, d.id).unwrap_or_default();
        SendMessageW(c, WM_SETFONT, WPARAM(f.0 as usize), LPARAM(1));
        if d.kind == Kind::Edit {
            SendMessageW(c, EM_SETMARGINS, WPARAM((EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize), LPARAM(0));
        }
    }
}

/// Re-places the children after a DPI change.
unsafe fn relayout(h: HWND) {
    for d in DEFS {
        let c = GetDlgItem(h, d.id).unwrap_or_default();
        let r = rect(d.r);
        let _ = SetWindowPos(c, HWND::default(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
    }
    SendMessageW(item(ID_LIST), LB_SETITEMHEIGHT, WPARAM(0), LPARAM(px(LIST_ITEM_H) as isize));
    set_fonts(h);
}

// ---------- model list state ----------
enum MState {
    Active,
    Installed,
    Downloading(u64),
    Partial(u64),
    None,
}

fn mstate(e: &catalog::Entry) -> MState {
    let a = app();
    if a.model_ready(e.id) || a.store.is_ready(e) {
        return if a.cfg.model == e.id { MState::Active } else { MState::Installed };
    }
    if let Some(d) = &a.dl {
        let s = d.state.lock().unwrap();
        if s.id == e.id {
            let pct = if s.file != "vad" && s.total > 0 { s.done * 100 / s.total } else { 0 };
            return MState::Downloading(pct);
        }
    }
    let p = a.store.partial_bytes(e);
    if p > 0 {
        return MState::Partial(p * 100 / e.gz_size);
    }
    MState::None
}

/// The chip text of a model's state ("" = none); also used to notice changes.
fn state_label(st: &MState) -> String {
    match st {
        MState::Active => "فعال".into(),
        MState::Installed => "نصب‌شده".into(),
        MState::Downloading(p) => fa_digits(&format!("دانلود {p}٪")),
        MState::Partial(p) => fa_digits(&format!("نیمه‌کاره {p}٪")),
        MState::None => String::new(),
    }
}

fn selected() -> Option<catalog::Entry> {
    let i = unsafe { SendMessageW(item(ID_LIST), LB_GETCURSEL, WPARAM(0), LPARAM(0)).0 };
    if i < 0 { None } else { catalog::MODELS.get(i as usize).copied() }
}

fn set_text(id: i32, s: &str) {
    unsafe {
        let c = item(id);
        let mut buf = [0u16; 256];
        let n = GetWindowTextW(c, &mut buf).max(0) as usize;
        if String::from_utf16_lossy(&buf[..n]) != s {
            let _ = SetWindowTextW(c, &gfx::hstr(s));
            let _ = InvalidateRect(c, None, false);
        }
    }
}

fn status_text() -> (String, usize) {
    let a = app();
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
    } else {
        if status.is_empty() {
            status = if a.loading {
                "در حال بارگذاری مدل…".into()
            } else if a.loaded.is_some() {
                format!("آماده است. میانبر: {}", a.hotkey_label())
            } else if !a.model_ready(&a.cfg.model) {
                "مدل هنوز دانلود نشده است".into()
            } else {
                String::new()
            };
        }
        if a.model_ready(&a.cfg.model) {
            prog = 1000;
        }
    }
    (status, prog)
}

/// Updates the window from the app state (cheap; called on every change and download tick).
pub fn refresh() {
    let a = app();
    let h = a.settings_hwnd;
    if h.is_invalid() {
        return;
    }
    let u = ui();
    unsafe {
        let list = item(ID_LIST);
        if list.is_invalid() {
            return;
        }
        // redraw only the model rows whose state changed (no flicker)
        u.lines.resize(catalog::MODELS.len(), String::from("\u{1}"));
        for (i, e) in catalog::MODELS.iter().enumerate() {
            let l = state_label(&mstate(e));
            if u.lines[i] != l {
                u.lines[i] = l;
                let mut r = RECT::default();
                SendMessageW(list, LB_GETITEMRECT, WPARAM(i), LPARAM(&mut r as *mut _ as isize));
                let _ = InvalidateRect(list, Some(&r), false);
            }
        }
        let sel = SendMessageW(list, LB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
        if sel < 0 {
            let i = catalog::MODELS.iter().position(|e| e.id == a.cfg.model).unwrap_or(0);
            SendMessageW(list, LB_SETCURSEL, WPARAM(i), LPARAM(0));
        }

        let downloading = a.dl.is_some();
        let _ = EnableWindow(item(ID_CANCEL), downloading);
        let sel_e = selected();
        let sel_active = sel_e.map(|e| e.id == a.cfg.model).unwrap_or(false);
        let sel_ready = sel_e.map(|e| a.store.is_ready(&e)).unwrap_or(false);
        set_text(ID_USE, if sel_ready { "استفاده از این مدل" } else { "دانلود و استفاده" });
        let _ = EnableWindow(item(ID_USE), !downloading && !(sel_active && sel_ready && a.loaded.is_some()));
        let _ = EnableWindow(item(ID_DELETE), !downloading && !sel_active && (sel_ready || sel_e.map(|e| a.store.partial_bytes(&e) > 0).unwrap_or(false)));

        let hk = item(ID_HOTKEY);
        if GetFocus() != hk {
            SendMessageW(hk, HKM_SETHOTKEY, WPARAM((a.cfg.hotkey_vk | (sys::mod_to_hkf(a.cfg.hotkey_mods) << 8)) as usize), LPARAM(0));
        }
        let auto = sys::autostart_enabled();
        if auto != u.autostart {
            u.autostart = auto;
            let _ = InvalidateRect(item(ID_AUTOSTART), None, false);
        }
        for id in [ID_LIVE, ID_PUNCT, ID_LOWCPU] {
            let _ = InvalidateRect(item(id), None, false);
        }
        set_text(ID_LISTEN, if a.listening { "توقف" } else { "شروع شنیدن" });
        let _ = InvalidateRect(item(ID_LISTEN), None, false);
        // header chip, progress, status, hotkey hint: painted by the window itself
        let _ = InvalidateRect(h, None, false);
    }
}

fn toggle_on(id: i32) -> bool {
    let a = app();
    match id {
        ID_LIVE => a.cfg.live_typing,
        ID_PUNCT => a.cfg.punctuation,
        ID_LOWCPU => a.cfg.low_cpu,
        ID_AUTOSTART => ui().autostart,
        _ => false,
    }
}

fn command(id: i32, code: u32) {
    let a = app();
    let clicked = code == BN_CLICKED;
    match id {
        ID_LIST if code == LBN_SELCHANGE => refresh(),
        ID_LIST if code == LBN_DBLCLK => {
            if let Some(e) = selected() {
                a.use_model(e.id);
            }
        }
        ID_TEST if code == EN_SETFOCUS || code == EN_KILLFOCUS => unsafe {
            ui().edit_focus = code == EN_SETFOCUS;
            let r = rect(field_of(def(ID_TEST).unwrap()));
            let r = RECT { left: r.left - 4, top: r.top - 4, right: r.right + 4, bottom: r.bottom + 4 };
            let _ = InvalidateRect(a.settings_hwnd, Some(&r), false);
        },
        ID_USE if clicked => {
            if let Some(e) = selected() {
                a.use_model(e.id);
            }
        }
        ID_DELETE if clicked => {
            if let Some(e) = selected() {
                if e.id != a.cfg.model {
                    a.store.delete(&e);
                    a.status = format!("«{}» حذف شد", e.title);
                }
            }
            refresh();
        }
        ID_CANCEL if clicked => a.cancel_download(),
        ID_HOTKEY_SET if clicked => unsafe {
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
        ID_LIVE if clicked => {
            a.cfg.live_typing = !a.cfg.live_typing;
            a.save();
            refresh();
        }
        ID_PUNCT if clicked => {
            a.cfg.punctuation = !a.cfg.punctuation;
            a.save();
            refresh();
        }
        ID_LOWCPU if clicked => {
            a.cfg.low_cpu = !a.cfg.low_cpu;
            a.save();
            refresh();
        }
        ID_AUTOSTART if clicked => {
            sys::set_autostart(!sys::autostart_enabled());
            refresh();
        }
        ID_MICPRIV if clicked => sys::open_url("ms-settings:privacy-microphone"),
        ID_SHOWBAR if clicked => a.show_bar(true),
        ID_LISTEN if clicked => unsafe {
            let _ = SetFocus(item(ID_TEST));
            a.toggle_listening();
            refresh();
        },
        ID_CLOSE if clicked => unsafe {
            let _ = DestroyWindow(a.settings_hwnd);
        },
        _ => {}
    }
}

// ---------- drawing ----------
const RTL: DRAW_TEXT_FORMAT = DRAW_TEXT_FORMAT(DT_RIGHT.0 | DT_RTLREADING.0 | DT_SINGLELINE.0 | DT_VCENTER.0 | DT_END_ELLIPSIS.0);
const CENTER: DRAW_TEXT_FORMAT = DRAW_TEXT_FORMAT(DT_CENTER.0 | DT_RTLREADING.0 | DT_SINGLELINE.0 | DT_VCENTER.0 | DT_END_ELLIPSIS.0);
const LEFT: DRAW_TEXT_FORMAT = DRAW_TEXT_FORMAT(DT_LEFT.0 | DT_RTLREADING.0 | DT_SINGLELINE.0 | DT_VCENTER.0 | DT_END_ELLIPSIS.0);

fn text(hdc: HDC, s: &str, r: [f32; 4], size: f32, bold: bool, color: u32, fl: DRAW_TEXT_FORMAT) {
    gfx::draw_text(hdc, s, rect(r), FONT_UI, px(size), bold, color, fl);
}
fn glyph(hdc: HDC, g: &str, r: [f32; 4], size: f32, color: u32) {
    gfx::draw_text(hdc, g, rect(r), FONT_ICON, px(size), false, color, CENTER);
}
fn rr(p: &Painter, r: [f32; 4], radius: f32, color: u32) {
    p.rrect(pxf(r[0]), pxf(r[1]), pxf(r[2] - r[0]), pxf(r[3] - r[1]), pxf(radius), color);
}
fn rr_stroke(p: &Painter, r: [f32; 4], radius: f32, width: f32, color: u32) {
    p.rrect_stroke(pxf(r[0]), pxf(r[1]), pxf(r[2] - r[0]), pxf(r[3] - r[1]), pxf(radius), pxf(width).max(1.0), color);
}

/// Double-buffered drawing of `w` x `h` pixels into `dst` at (x, y).
unsafe fn buffered(dst: HDC, x: i32, y: i32, w: i32, h: i32, f: impl FnOnce(HDC)) {
    if w <= 0 || h <= 0 {
        return;
    }
    let mem = CreateCompatibleDC(dst);
    let bmp = CreateCompatibleBitmap(dst, w, h);
    let old = SelectObject(mem, bmp);
    f(mem);
    let _ = BitBlt(dst, x, y, w, h, mem, 0, 0, SRCCOPY);
    SelectObject(mem, old);
    let _ = DeleteObject(bmp);
    let _ = DeleteDC(mem);
}

/// Header chip: what Goya is doing right now.
fn chip_state() -> (&'static str, u32) {
    let a = app();
    let t = ui().t;
    if a.listening {
        ("در حال شنیدن", t.error)
    } else if a.dl.is_some() {
        ("در حال دانلود", t.primary)
    } else if a.loading {
        ("در حال بارگذاری", t.outline)
    } else if a.loaded.is_some() {
        ("آماده", t.ok)
    } else {
        ("مدل آماده نیست", t.outline)
    }
}

unsafe fn paint_window(hdc: HDC, w: i32, h: i32) {
    let u = ui();
    let t = u.t;
    let a = app();
    let full = RECT { left: 0, top: 0, right: w, bottom: h };
    FillRect(hdc, &full, u.bg_brush);
    let (status, prog) = status_text();
    let (chip, dot) = chip_state();
    let chip_w = gfx::text_width(hdc, chip, FONT_UI, px(13.0), true) as f32 / u.s + 40.0;
    {
        let p = Painter::new(hdc);
        // header: logo + state chip
        p.ellipse(pxf(836.0), pxf(50.0), pxf(26.0), argb(t.primary));
        rr(&p, [24.0, 30.0, 24.0 + chip_w, 62.0], 16.0, argb(t.sc));
        p.ellipse(pxf(24.0 + chip_w - 18.0), pxf(46.0), pxf(4.5), argb(dot));
        // cards
        for c in [MODELS_CARD, SETTINGS_CARD, TEST_CARD] {
            rr(&p, c, 20.0, argb(t.card));
        }
        // download progress (fills from the right)
        rr(&p, PROGRESS, 3.0, argb(t.sc));
        if prog > 0 {
            let wdt = (PROGRESS[2] - PROGRESS[0]) * prog.min(1000) as f32 / 1000.0;
            rr(&p, [PROGRESS[2] - wdt, PROGRESS[1], PROGRESS[2], PROGRESS[3]], 3.0, argb(t.primary));
        }
        // divider under the hotkey row
        rr(&p, [40.0, 204.0, 418.0, 205.0], 0.0, argb(t.outline_v));
        // fields
        let hk = field_of(def(ID_HOTKEY).unwrap());
        rr(&p, hk, 10.0, argb(t.field));
        rr_stroke(&p, hk, 10.0, 1.0, argb(t.outline_v));
        let te = field_of(def(ID_TEST).unwrap());
        rr(&p, te, 12.0, argb(t.field));
        if u.edit_focus {
            rr_stroke(&p, te, 12.0, 2.0, argb(t.primary));
        } else {
            rr_stroke(&p, te, 12.0, 1.0, argb(t.outline_v));
        }
        p.finish();
    }
    // texts
    glyph(hdc, "\u{E720}", [810.0, 24.0, 862.0, 76.0], 22.0, t.on_primary);
    text(hdc, "گویا", [300.0, 18.0, 798.0, 54.0], 26.0, true, t.text, RTL);
    text(hdc, "تایپ صوتی آفلاین برای ویندوز — همه‌چیز روی همین کامپیوتر پردازش می‌شود و صدای شما جایی فرستاده نمی‌شود.", [24.0, 56.0, 798.0, 78.0], 13.0, false, t.muted, RTL);
    text(hdc, "در هر برنامه‌ای مکان‌نما را در یک کادر متن بگذارید و میکروفون نوار گویا یا میانبر را بزنید.", [24.0, 78.0, 798.0, 100.0], 13.0, false, t.muted, RTL);
    text(hdc, chip, [24.0, 30.0, 24.0 + chip_w - 28.0, 62.0], 13.0, true, t.on_sc, LEFT);
    // section titles
    text(hdc, "مدل گفتار", [450.0, 110.0, 856.0, 134.0], 15.0, true, t.primary, RTL);
    text(hdc, "فقط یک بار دانلود می‌شود", [454.0, 110.0, 700.0, 134.0], 12.0, false, t.muted, LEFT);
    text(hdc, "میانبر و تایپ", [24.0, 110.0, 430.0, 134.0], 15.0, true, t.primary, RTL);
    text(hdc, "آزمایش", [24.0, 456.0, 430.0, 480.0], 15.0, true, t.primary, RTL);
    text(hdc, "اینجا کلیک کنید و بگویید", [28.0, 456.0, 300.0, 480.0], 12.0, false, t.muted, LEFT);
    // hotkey row
    text(hdc, "میانبر شروع/توقف", [252.0, 150.0, 418.0, 172.0], 14.0, true, t.text, RTL);
    text(hdc, "کلیدها را در کادر بزنید", [252.0, 172.0, 418.0, 192.0], 12.0, false, t.muted, RTL);
    // status
    let sc = if a.dl.is_some() { t.primary } else { t.muted };
    text(hdc, &status, STATUS, 13.0, false, sc, RTL);
    // under the listen button: the shortcut
    text(hdc, &a.hotkey_label(), [40.0, 544.0, 170.0, 568.0], 12.0, false, t.muted, CENTER);
    // footer
    let ver = format!("نسخهٔ {} · موتور tinyasr (GPL-3.0) · فونت وزیرمتن", fa_digits(env!("CARGO_PKG_VERSION")));
    text(hdc, &ver, [132.0, 602.0, 528.0, 640.0], 12.0, false, t.muted, CENTER);
}

unsafe fn draw_button(dis: &DRAWITEMSTRUCT) {
    let id = dis.CtlID as i32;
    let Some(d) = def(id) else { return };
    let u = ui();
    let t = u.t;
    let w = dis.rcItem.right - dis.rcItem.left;
    let h = dis.rcItem.bottom - dis.rcItem.top;
    let disabled = dis.itemState.0 & ODS_DISABLED.0 != 0;
    let pressed = dis.itemState.0 & ODS_SELECTED.0 != 0;
    let focus = dis.itemState.0 & ODS_FOCUS.0 != 0 && dis.itemState.0 & ODS_NOFOCUSRECT.0 == 0;
    let hover = u.hover == dis.hwndItem && !disabled;
    let bg = if d.on_card { t.card } else { t.bg };
    let mut buf = [0u16; 256];
    let n = GetWindowTextW(dis.hwndItem, &mut buf).max(0) as usize;
    let label = String::from_utf16_lossy(&buf[..n]);
    let s = u.s;
    buffered(dis.hDC, dis.rcItem.left, dis.rcItem.top, w, h, |hdc| {
        let br = CreateSolidBrush(gfx::cref(bg));
        FillRect(hdc, &RECT { left: 0, top: 0, right: w, bottom: h }, br);
        let _ = DeleteObject(br);
        let (wf, hf) = (w as f32, h as f32);
        let layer = if pressed { 0.12 } else if hover { 0.08 } else { 0.0 };
        let p = Painter::new(hdc);
        let mut fg;
        if d.kind == Kind::Toggle {
            let on = toggle_on(id);
            if layer > 0.0 {
                p.rrect(0.0, 0.0, wf, hf, 12.0 * s, alpha(t.text, layer * 0.6));
            }
            // switch, 52 x 32, on the left; the thumb sits on the left when on (mirrored for RTL like Android)
            let (tx, ty, tw, th) = (8.0 * s, (hf - 32.0 * s) / 2.0, 52.0 * s, 32.0 * s);
            if on {
                p.rrect(tx, ty, tw, th, th / 2.0, argb(t.primary));
                let r = if pressed { 14.0 } else { 12.0 } * s;
                p.ellipse(tx + 16.0 * s, ty + th / 2.0, r, argb(t.on_primary));
            } else {
                p.rrect(tx, ty, tw, th, th / 2.0, argb(t.track));
                p.rrect_stroke(tx, ty, tw, th, th / 2.0, (2.0 * s).max(1.0), argb(t.outline));
                let r = if pressed { 14.0 } else if hover { 10.0 } else { 8.0 } * s;
                p.ellipse(tx + tw - 16.0 * s, ty + th / 2.0, r, argb(t.outline));
            }
            if focus {
                p.rrect_stroke(1.0, 1.0, wf - 2.0, hf - 2.0, 12.0 * s, (2.0 * s).max(1.0), argb(t.primary));
            }
            p.finish();
            let x0 = 72.0 * s;
            let mid = hf / 2.0;
            let r1 = RECT { left: x0 as i32, top: (mid - 22.0 * s) as i32, right: (wf - 8.0 * s) as i32, bottom: (mid + 1.0 * s) as i32 };
            let r2 = RECT { left: x0 as i32, top: (mid + 1.0 * s) as i32, right: (wf - 8.0 * s) as i32, bottom: (mid + 21.0 * s) as i32 };
            gfx::draw_text(hdc, d.text, r1, FONT_UI, (14.0 * s).round() as i32, true, t.text, RTL);
            gfx::draw_text(hdc, d.sub, r2, FONT_UI, (12.0 * s).round() as i32, false, t.muted, RTL);
            return;
        }
        let radius = hf / 2.0;
        match d.kind {
            Kind::Filled => {
                if disabled {
                    p.rrect(0.0, 0.0, wf, hf, radius, argb(mix(bg, t.text, 0.12)));
                    fg = mix(bg, t.text, 0.38);
                } else {
                    p.rrect(0.0, 0.0, wf, hf, radius, argb(t.primary));
                    if layer > 0.0 {
                        p.rrect(0.0, 0.0, wf, hf, radius, alpha(t.on_primary, layer));
                    }
                    fg = t.on_primary;
                }
            }
            Kind::Tonal => {
                if disabled {
                    p.rrect(0.0, 0.0, wf, hf, radius, argb(mix(bg, t.text, 0.12)));
                    fg = mix(bg, t.text, 0.38);
                } else {
                    p.rrect(0.0, 0.0, wf, hf, radius, argb(t.sc));
                    if layer > 0.0 {
                        p.rrect(0.0, 0.0, wf, hf, radius, alpha(t.on_sc, layer));
                    }
                    fg = t.on_sc;
                }
            }
            _ => {
                fg = if disabled { mix(bg, t.text, 0.38) } else { t.primary };
                if layer > 0.0 {
                    p.rrect(0.0, 0.0, wf, hf, radius, alpha(t.primary, layer));
                }
            }
        }
        if focus {
            let o = (2.0 * s).max(1.0);
            p.rrect_stroke(0.0, 0.0, wf, hf, radius, o, argb(if d.kind == Kind::Filled { t.on_sc } else { t.primary }));
            if d.kind == Kind::Filled && !disabled {
                fg = t.on_primary;
            }
        }
        p.finish();
        let g = match id {
            ID_LISTEN => Some(if app().listening { "\u{E71A}" } else { "\u{E720}" }),
            ID_MICPRIV => Some("\u{E8B8}"),
            _ => None,
        };
        let fpx = (14.0 * s).round() as i32;
        match g {
            Some(g) => {
                // [text][gap][icon] centered; the icon on the right (reading start)
                let tw = gfx::text_width(hdc, &label, FONT_UI, fpx, true);
                let gw = (18.0 * s) as i32;
                let gap = (8.0 * s) as i32;
                let total = tw + gap + gw;
                let x = ((w - total) / 2).max(0);
                gfx::draw_text(hdc, &label, RECT { left: x, top: 0, right: x + tw + 2, bottom: h }, FONT_UI, fpx, true, fg, CENTER);
                gfx::draw_text(hdc, g, RECT { left: x + tw + gap, top: 0, right: x + total, bottom: h }, FONT_ICON, (16.0 * s).round() as i32, false, fg, CENTER);
            }
            None => gfx::draw_text(hdc, &label, RECT { left: 0, top: 0, right: w, bottom: h }, FONT_UI, fpx, true, fg, CENTER),
        }
    });
}

unsafe fn draw_list_item(dis: &DRAWITEMSTRUCT) {
    let u = ui();
    let t = u.t;
    let s = u.s;
    let w = dis.rcItem.right - dis.rcItem.left;
    let h = dis.rcItem.bottom - dis.rcItem.top;
    let idx = dis.itemID as i32;
    let e = if idx >= 0 { catalog::MODELS.get(idx as usize).copied() } else { None };
    let selected = dis.itemState.0 & ODS_SELECTED.0 != 0;
    let focus = dis.itemState.0 & ODS_FOCUS.0 != 0 && dis.itemState.0 & ODS_NOFOCUSRECT.0 == 0 && GetFocus() == dis.hwndItem;
    let hover = u.hover_item == idx;
    buffered(dis.hDC, dis.rcItem.left, dis.rcItem.top, w, h, |hdc| {
        FillRect(hdc, &RECT { left: 0, top: 0, right: w, bottom: h }, u.card_brush);
        let Some(e) = e else { return };
        let st = mstate(&e);
        let chip = state_label(&st);
        let (wf, hf) = (w as f32, h as f32);
        let m = 3.0 * s;
        let p = Painter::new(hdc);
        if selected {
            p.rrect(m, m, wf - 2.0 * m, hf - 2.0 * m, 14.0 * s, argb(t.sc));
        } else if hover {
            p.rrect(m, m, wf - 2.0 * m, hf - 2.0 * m, 14.0 * s, alpha(t.text, 0.05));
        }
        if focus {
            p.rrect_stroke(m, m, wf - 2.0 * m, hf - 2.0 * m, 14.0 * s, (1.5 * s).max(1.0), argb(t.primary));
        }
        // radio mark on the right
        let cx = wf - 24.0 * s;
        let cy = hf / 2.0;
        let active = matches!(st, MState::Active);
        p.ring(cx, cy, 9.0 * s, (2.0 * s).max(1.0), argb(if active { t.primary } else { t.outline }));
        if active {
            p.ellipse(cx, cy, 5.0 * s, argb(t.primary));
        }
        // state chip on the left
        let cpx = (12.0 * s).round() as i32;
        let mut chip_rect = RECT::default();
        if !chip.is_empty() {
            let cw = gfx::text_width(hdc, &chip, FONT_UI, cpx, true) as f32 + 22.0 * s;
            let (x, y, ch) = (12.0 * s, (hf - 26.0 * s) / 2.0, 26.0 * s);
            match st {
                MState::Active => p.rrect(x, y, cw, ch, ch / 2.0, argb(t.primary)),
                MState::Downloading(_) => p.rrect(x, y, cw, ch, ch / 2.0, argb(t.pc)),
                _ => p.rrect_stroke(x, y, cw, ch, ch / 2.0, (1.0 * s).max(1.0), argb(t.outline)),
            }
            chip_rect = RECT { left: x as i32, top: y as i32, right: (x + cw) as i32, bottom: (y + ch) as i32 };
        }
        p.finish();
        if !chip.is_empty() {
            let c = match st {
                MState::Active => t.on_primary,
                MState::Downloading(_) => t.on_pc,
                _ => t.muted,
            };
            gfx::draw_text(hdc, &chip, chip_rect, FONT_UI, cpx, true, c, CENTER);
        } else {
            let r = RECT { left: (12.0 * s) as i32, top: 0, right: (40.0 * s) as i32, bottom: h };
            gfx::draw_text(hdc, "\u{E896}", r, FONT_ICON, (15.0 * s).round() as i32, false, t.muted, CENTER);
        }
        let right = (wf - 44.0 * s) as i32;
        let left = (chip_rect.right.max((40.0 * s) as i32) as f32 + 10.0 * s) as i32;
        let title_c = if selected { t.on_sc } else { t.text };
        gfx::draw_text(hdc, e.title, RECT { left, top: (cy - 21.0 * s) as i32, right, bottom: (cy + 1.0 * s) as i32 }, FONT_UI, (14.0 * s).round() as i32, true, title_c, RTL);
        let sub = format!("{} · {} مگابایت", e.id, mb(e.gz_size));
        gfx::draw_text(hdc, &sub, RECT { left, top: (cy + 1.0 * s) as i32, right, bottom: (cy + 20.0 * s) as i32 }, FONT_UI, (12.0 * s).round() as i32, false, t.muted, RTL);
    });
}

fn invalidate_item(list: HWND, i: i32) {
    if i < 0 {
        return;
    }
    unsafe {
        let mut r = RECT::default();
        if SendMessageW(list, LB_GETITEMRECT, WPARAM(i as usize), LPARAM(&mut r as *mut _ as isize)).0 != -1 {
            let _ = InvalidateRect(list, Some(&r), false);
        }
    }
}

/// Hover tracking for the owner-drawn buttons and the model list.
unsafe extern "system" fn sub_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, id: usize, _data: usize) -> LRESULT {
    let u = ui();
    match m {
        WM_MOUSEMOVE => {
            let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut tme);
            if id as i32 == ID_LIST {
                let r = SendMessageW(h, LB_ITEMFROMPOINT, WPARAM(0), lp).0 as u32;
                let i = if r >> 16 != 0 { -1 } else { (r & 0xFFFF) as i32 };
                if i != u.hover_item {
                    let old = u.hover_item;
                    u.hover_item = i;
                    invalidate_item(h, old);
                    invalidate_item(h, i);
                }
            } else if u.hover != h {
                let old = u.hover;
                u.hover = h;
                if !old.is_invalid() {
                    let _ = InvalidateRect(old, None, false);
                }
                let _ = InvalidateRect(h, None, false);
            }
        }
        WM_MOUSELEAVE => {
            if id as i32 == ID_LIST {
                let old = u.hover_item;
                u.hover_item = -1;
                invalidate_item(h, old);
            } else if u.hover == h {
                u.hover = HWND::default();
                let _ = InvalidateRect(h, None, false);
            }
        }
        // a fast second click is a click too (owner-draw buttons would report BN_DOUBLECLICKED instead)
        WM_LBUTTONDBLCLK if id as i32 != ID_LIST => return DefSubclassProc(h, WM_LBUTTONDOWN, wp, lp),
        WM_ERASEBKGND if id as i32 != ID_LIST => return LRESULT(1),
        _ => {}
    }
    DefSubclassProc(h, m, wp, lp)
}

unsafe extern "system" fn proc_(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_COMMAND if super::has_app() && app().settings_hwnd == h => {
            command((wp.0 & 0xFFFF) as i32, ((wp.0 >> 16) & 0xFFFF) as u32);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(h, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(h, &mut rc);
            if super::has_app() {
                buffered(hdc, 0, 0, rc.right, rc.bottom, |mem| paint_window(mem, rc.right, rc.bottom));
            }
            let _ = EndPaint(h, &ps);
            LRESULT(0)
        }
        WM_MEASUREITEM => {
            let mi = &mut *(lp.0 as *mut MEASUREITEMSTRUCT);
            mi.itemHeight = px(LIST_ITEM_H) as u32;
            LRESULT(1)
        }
        WM_DRAWITEM if super::has_app() => {
            let dis = &*(lp.0 as *const DRAWITEMSTRUCT);
            if dis.CtlType == ODT_LISTBOX {
                draw_list_item(dis);
            } else if dis.CtlType == ODT_BUTTON {
                draw_button(dis);
            }
            LRESULT(1)
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let u = ui();
            let hdc = HDC(wp.0 as *mut _);
            SetTextColor(hdc, gfx::cref(u.t.text));
            SetBkColor(hdc, gfx::cref(u.t.field));
            LRESULT(u.field_brush.0 as isize)
        }
        WM_CTLCOLORLISTBOX => {
            let u = ui();
            let hdc = HDC(wp.0 as *mut _);
            SetTextColor(hdc, gfx::cref(u.t.text));
            SetBkColor(hdc, gfx::cref(u.t.card));
            LRESULT(u.card_brush.0 as isize)
        }
        WM_CTLCOLORBTN => LRESULT(ui().card_brush.0 as isize),
        WM_DPICHANGED => {
            ui().s = ((wp.0 >> 16) & 0xFFFF) as f32 / 96.0;
            let r = &*(lp.0 as *const RECT);
            let _ = SetWindowPos(h, HWND::default(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            size_and_center(h, false);
            relayout(h);
            let _ = RedrawWindow(h, None, HRGN::default(), RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
            LRESULT(0)
        }
        WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE => {
            if ui().dark != system_dark() {
                apply_theme(h);
            }
            DefWindowProcW(h, m, wp, lp)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(h);
            LRESULT(0)
        }
        WM_DESTROY => {
            if super::has_app() {
                app().settings_hwnd = HWND::default();
            }
            ui().hover = HWND::default();
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
