//! The floating bar: always on top, never activated (WS_EX_NOACTIVATE + MA_NOACTIVATE), so the window the user is
//! typing in keeps the focus. Two modes like the Android keyboard: collapsed (one thin bar) and expanded (language
//! chip, status line, punctuation row that follows the language, big mic, space, backspace, enter).
use super::gfx::{self, argb, Painter, Text, FONT_ICON, FONT_UI};
use super::{app, Key};
use crate::catalog;
use crate::settings::UNSET;
use crate::text::{ROW_EN, ROW_FA};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Btn {
    Grip,
    Expand,
    Collapse,
    Mic,
    Enter,
    Back,
    Hide,
    Chip,
    Settings,
    Space,
    Punct(usize),
}

const T_ANIM: usize = 1;
const T_REPEAT: usize = 2;

#[derive(Default)]
pub struct Bar {
    pub hwnd: HWND,
    hover: Option<Btn>,
    pressed: Option<Btn>,
    down: bool,
    dragging: bool,
    press_pt: POINT,
    press_win: POINT,
    phase: f32,
    tracking: bool,
}

#[derive(Clone, Copy)]
struct R {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
impl R {
    fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
    fn rect(&self) -> RECT {
        RECT { left: self.x as i32, top: self.y as i32, right: (self.x + self.w) as i32, bottom: (self.y + self.h) as i32 }
    }
}

fn expanded() -> bool {
    app().cfg.mode == "expanded"
}

/// Size in DIPs.
fn dims(exp: bool) -> (f32, f32) {
    if exp { (410.0, 176.0) } else { (340.0, 48.0) }
}

struct Layout {
    items: Vec<(Btn, R)>,
    status: Option<R>,
}

fn layout(exp: bool, s: f32) -> Layout {
    let (w, _) = dims(exp);
    let r = |x: f32, y: f32, ww: f32, hh: f32| R { x: x * s, y: y * s, w: ww * s, h: hh * s };
    let mut items = Vec::new();
    if !exp {
        let y = 7.0;
        let h = 34.0;
        items.push((Btn::Grip, r(0.0, 0.0, 16.0, 48.0)));
        items.push((Btn::Expand, r(16.0, y, 34.0, h)));
        let hide_x = w - 7.0 - 30.0;
        let back_x = hide_x - 4.0 - 40.0;
        let enter_x = back_x - 4.0 - 40.0;
        items.push((Btn::Hide, r(hide_x, y, 30.0, h)));
        items.push((Btn::Back, r(back_x, y, 40.0, h)));
        items.push((Btn::Enter, r(enter_x, y, 40.0, h)));
        items.push((Btn::Mic, r(56.0, y, enter_x - 6.0 - 56.0, h)));
        Layout { items, status: None }
    } else {
        let y = 7.0;
        let h = 30.0;
        items.push((Btn::Grip, r(0.0, 0.0, 16.0, 44.0)));
        items.push((Btn::Chip, r(16.0, y, 72.0, h)));
        let hide_x = w - 7.0 - 30.0;
        let col_x = hide_x - 4.0 - 30.0;
        let set_x = col_x - 4.0 - 30.0;
        items.push((Btn::Hide, r(hide_x, y, 30.0, h)));
        items.push((Btn::Collapse, r(col_x, y, 30.0, h)));
        items.push((Btn::Settings, r(set_x, y, 30.0, h)));
        let status = r(96.0, y, set_x - 8.0 - 96.0, h);
        // punctuation row
        let (px0, px1, gap) = (10.0, w - 10.0, 5.0);
        let kw = (px1 - px0 - gap * 6.0) / 7.0;
        for i in 0..7 {
            items.push((Btn::Punct(i), r(px0 + i as f32 * (kw + gap), 44.0, kw, 40.0)));
        }
        // bottom row: space | mic | backspace enter
        let mid = w / 2.0;
        let d = 72.0;
        items.push((Btn::Mic, r(mid - d / 2.0, 92.0, d, d)));
        items.push((Btn::Space, r(10.0, 103.0, mid - d / 2.0 - 10.0 - 10.0, 50.0)));
        let rx = mid + d / 2.0 + 10.0;
        let bw = (w - 10.0 - rx - 6.0) / 2.0;
        items.push((Btn::Back, r(rx, 103.0, bw, 50.0)));
        items.push((Btn::Enter, r(rx + bw + 6.0, 103.0, bw, 50.0)));
        Layout { items, status: Some(status) }
    }
}

fn scale() -> f32 {
    super::sys::dpi_scale(app().bar.hwnd)
}

fn hit(x: i32, y: i32) -> Option<Btn> {
    let l = layout(expanded(), scale());
    l.items.iter().find(|(_, r)| r.contains(x as f32, y as f32)).map(|(b, _)| *b)
}

fn work_area(pt: POINT) -> RECT {
    unsafe {
        let m = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut mi);
        mi.rcWork
    }
}

pub fn create(hinst: HINSTANCE) {
    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(bar_proc),
            hInstance: hinst,
            hCursor: LoadCursorW(HINSTANCE::default(), IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("GoyaBar"),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let a = app();
        let (x, y) = if a.cfg.bar_x != UNSET { (a.cfg.bar_x, a.cfg.bar_y) } else { (100, 100) };
        let h = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            w!("GoyaBar"),
            w!("گویا"),
            WS_POPUP,
            x,
            y,
            300,
            48,
            HWND::default(),
            HMENU::default(),
            hinst,
            None,
        )
        .unwrap_or_default();
        a.bar.hwnd = h;
        let pref = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &pref as *const _ as *const _, 4);
        a.bar.place(a.cfg.bar_x == UNSET);
    }
}

impl Bar {
    pub fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }

    pub fn show(&mut self, show: bool) {
        unsafe {
            if show {
                self.place(false);
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            } else {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }

    pub fn redraw(&self) {
        unsafe {
            let _ = InvalidateRect(self.hwnd, None, false);
        }
    }

    pub fn set_anim(&mut self, on: bool) {
        unsafe {
            if on {
                SetTimer(self.hwnd, T_ANIM, 40, None);
            } else {
                let _ = KillTimer(self.hwnd, T_ANIM);
            }
        }
        self.redraw();
    }

    /// Sizes the window for the mode and DPI and keeps it on screen. `default_pos`: bottom centre of the work area.
    fn place(&mut self, default_pos: bool) {
        unsafe {
            let s = scale();
            let (w, h) = dims(expanded());
            let (w, h) = ((w * s) as i32, (h * s) as i32);
            let mut wr = RECT::default();
            let _ = GetWindowRect(self.hwnd, &mut wr);
            let (mut x, mut y) = (wr.left, wr.top);
            let wa = work_area(POINT { x: wr.left + 10, y: wr.top + 10 });
            if default_pos {
                x = (wa.left + wa.right) / 2 - w / 2;
                y = wa.bottom - h - (24.0 * s) as i32;
            }
            x = x.clamp(wa.left, (wa.right - w).max(wa.left));
            y = y.clamp(wa.top, (wa.bottom - h).max(wa.top));
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);
        }
    }

    /// Mode changed: resize keeping the bottom edge where it was.
    pub fn relayout(&mut self, keep_bottom: bool) {
        unsafe {
            let mut wr = RECT::default();
            let _ = GetWindowRect(self.hwnd, &mut wr);
            let s = scale();
            let (_, h) = dims(expanded());
            let h = (h * s) as i32;
            let y = if keep_bottom { wr.bottom - h } else { wr.top };
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, wr.left, y, wr.right - wr.left, h, SWP_NOACTIVATE);
            self.place(false);
            self.save_pos();
        }
        self.redraw();
    }

    fn save_pos(&self) {
        let mut wr = RECT::default();
        unsafe {
            let _ = GetWindowRect(self.hwnd, &mut wr);
        }
        let a = app();
        a.cfg.bar_x = wr.left;
        a.cfg.bar_y = wr.top;
        a.save();
    }
}

fn icon_text(p: &mut Painter, glyph: &str, r: &R, px: f32, color: u32) {
    p.text(Text { s: glyph.into(), r: r.rect(), face: FONT_ICON, px: px as i32, bold: false, color, rtl: false, tail: false });
}

fn paint(hdc: HDC, cw: i32, ch: i32) {
    let a = app();
    let s = scale();
    let exp = expanded();
    let l = layout(exp, s);
    let bar = &a.bar;
    let mut p = Painter::new(hdc);
    p.rrect(0.0, 0.0, cw as f32, ch as f32, 0.0, argb(0x1C1A27));
    let (status, kind) = a.bar_status();
    let accent = match kind {
        1 => 0xE5484D,
        2 => 0xD9822B,
        3 => 0x5B5570,
        _ => 0x7B5CF0,
    };
    let level = f32::from_bits(a.level.load(std::sync::atomic::Ordering::Relaxed));
    let arabic = a.row_arabic();
    for (b, r) in &l.items {
        let hov = bar.hover == Some(*b);
        let prs = bar.pressed == Some(*b) && bar.down && !bar.dragging;
        let key_bg = argb(if prs { 0x4C4570 } else if hov { 0x3A3552 } else { 0x2C2840 });
        match b {
            Btn::Grip => {
                for i in 0..3 {
                    for j in 0..2 {
                        p.ellipse(r.x + (6.0 + j as f32 * 5.0) * s, r.y + r.h / 2.0 + (i as f32 - 1.0) * 6.0 * s, 1.6 * s, argb(0x5B5570));
                    }
                }
            }
            Btn::Mic if !exp => {
                let c = if hov && kind != 1 { brighten(accent) } else { accent };
                p.rrect(r.x, r.y, r.w, r.h, r.h / 2.0, argb(c));
                let icx = r.x + 20.0 * s;
                let icy = r.y + r.h / 2.0;
                if a.listening {
                    let rad = 11.0 * s * (1.0 + 0.55 * level) + 1.5 * s * bar.phase.sin();
                    p.ellipse(icx, icy, rad, 0x55FFFFFF);
                }
                icon_text(&mut p, "\u{E720}", &R { x: icx - 12.0 * s, y: r.y, w: 24.0 * s, h: r.h }, 15.0 * s, 0xFFFFFF);
                let tr = R { x: r.x + 36.0 * s, y: r.y, w: r.w - 46.0 * s, h: r.h };
                p.text(Text { s: status.clone(), r: tr.rect(), face: FONT_UI, px: (13.0 * s) as i32, bold: kind != 1, color: 0xFFFFFF, rtl: true, tail: kind == 1 });
            }
            Btn::Mic => {
                let cx = r.x + r.w / 2.0;
                let cy = r.y + r.h / 2.0;
                let rad = r.w / 2.0 - 4.0 * s;
                if a.listening {
                    let pr = rad + 3.0 * s + level * 9.0 * s + 1.5 * s * bar.phase.sin();
                    p.ellipse(cx, cy, pr, 0x55E5484D);
                }
                let c = if hov && kind != 1 { brighten(accent) } else { accent };
                p.ellipse(cx, cy, rad, argb(c));
                icon_text(&mut p, "\u{E720}", r, 24.0 * s, 0xFFFFFF);
            }
            Btn::Chip => {
                p.rrect(r.x, r.y, r.w, r.h, r.h / 2.0, key_bg);
                let label = catalog::lang_chip(&a.cfg.lang);
                p.text(Text { s: format!("{label} ▾"), r: r.rect(), face: FONT_UI, px: (13.0 * s) as i32, bold: true, color: 0xE9E4FF, rtl: true, tail: false });
            }
            Btn::Punct(i) => {
                p.rrect(r.x, r.y, r.w, r.h, 8.0 * s, key_bg);
                let mark = if arabic { ROW_FA[6 - i] } else { ROW_EN[*i] };
                p.text(Text { s: mark.into(), r: r.rect(), face: FONT_UI, px: (19.0 * s) as i32, bold: true, color: 0xFFFFFF, rtl: arabic, tail: false });
            }
            Btn::Space => {
                p.rrect(r.x, r.y, r.w, r.h, 8.0 * s, key_bg);
                p.text(Text { s: "فاصله".into(), r: r.rect(), face: FONT_UI, px: (13.0 * s) as i32, bold: false, color: 0x9A93B5, rtl: true, tail: false });
            }
            other => {
                p.rrect(r.x, r.y, r.w, r.h, 8.0 * s, key_bg);
                let g = match other {
                    Btn::Expand => "\u{E70E}",
                    Btn::Collapse => "\u{E70D}",
                    Btn::Enter => "\u{E751}",
                    Btn::Back => "\u{E750}",
                    Btn::Hide => "\u{E921}",
                    Btn::Settings => "\u{E713}",
                    _ => "",
                };
                icon_text(&mut p, g, r, 14.0 * s, 0xFFFFFF);
            }
        }
    }
    if let Some(sr) = l.status {
        let color = match kind {
            1 => 0xFFFFFF,
            2 => 0xF2B36B,
            _ => 0xBDB5DA,
        };
        p.text(Text { s: status, r: sr.rect(), face: FONT_UI, px: (13.0 * s) as i32, bold: false, color, rtl: true, tail: true });
    }
    p.finish();
}

fn brighten(c: u32) -> u32 {
    let f = |v: u32| (v + (255 - v) / 6).min(255);
    (f(c >> 16 & 255) << 16) | (f(c >> 8 & 255) << 8) | f(c & 255)
}

fn click(b: Btn) {
    let a = app();
    match b {
        Btn::Expand => a.set_mode(true),
        Btn::Collapse => a.set_mode(false),
        Btn::Mic => a.toggle_listening(),
        Btn::Enter => a.key(Key::Enter),
        Btn::Space => a.key(Key::Space),
        Btn::Punct(i) => {
            let m = if a.row_arabic() { ROW_FA[6 - i] } else { ROW_EN[i] };
            a.key(Key::Punct(m.to_string()));
        }
        Btn::Hide => a.show_bar(false),
        Btn::Chip => a.cycle_lang(),
        Btn::Settings => super::settings_ui::open(),
        Btn::Back | Btn::Grip => {}
    }
}

fn lp_xy(lp: LPARAM) -> (i32, i32) {
    ((lp.0 & 0xFFFF) as i16 as i32, ((lp.0 >> 16) & 0xFFFF) as i16 as i32)
}

unsafe extern "system" fn bar_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if !super::has_app() || app().bar.hwnd != h {
        return DefWindowProcW(h, m, wp, lp);
    }
    match m {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(h, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(h, &mut rc);
            let mem = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, rc.right, rc.bottom);
            let old = SelectObject(mem, bmp);
            paint(mem, rc.right, rc.bottom);
            let _ = BitBlt(hdc, 0, 0, rc.right, rc.bottom, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old);
            let _ = DeleteObject(bmp);
            let _ = DeleteDC(mem);
            let _ = EndPaint(h, &ps);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_TIMER => {
            let a = app();
            if wp.0 == T_ANIM {
                a.bar.phase += 0.35;
                a.bar.redraw();
            } else if wp.0 == T_REPEAT {
                if a.bar.down && a.bar.pressed == Some(Btn::Back) {
                    a.key(Key::Back);
                    SetTimer(h, T_REPEAT, 55, None);
                } else {
                    let _ = KillTimer(h, T_REPEAT);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = lp_xy(lp);
            let b = &mut app().bar;
            b.down = true;
            b.dragging = false;
            b.pressed = hit(x, y);
            let _ = GetCursorPos(&mut b.press_pt);
            let mut wr = RECT::default();
            let _ = GetWindowRect(h, &mut wr);
            b.press_win = POINT { x: wr.left, y: wr.top };
            SetCapture(h);
            if b.pressed == Some(Btn::Back) {
                app().key(Key::Back);
                SetTimer(h, T_REPEAT, 420, None);
            }
            app().bar.redraw();
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = lp_xy(lp);
            let b = &mut app().bar;
            if !b.tracking {
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                b.tracking = true;
            }
            if b.down {
                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                let (dx, dy) = (pt.x - b.press_pt.x, pt.y - b.press_pt.y);
                let draggable = matches!(b.pressed, None | Some(Btn::Grip) | Some(Btn::Mic) | Some(Btn::Space));
                let th = (5.0 * scale()) as i32;
                if !b.dragging && draggable && (dx.abs() > th || dy.abs() > th) {
                    b.dragging = true;
                }
                if b.dragging {
                    let _ = SetWindowPos(h, HWND_TOPMOST, b.press_win.x + dx, b.press_win.y + dy, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
                }
            } else {
                let nh = hit(x, y);
                if nh != b.hover {
                    b.hover = nh;
                    b.redraw();
                }
            }
            LRESULT(0)
        }
        0x02A3 /* WM_MOUSELEAVE */ => {
            let b = &mut app().bar;
            b.tracking = false;
            b.hover = None;
            b.redraw();
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = lp_xy(lp);
            let _ = ReleaseCapture();
            let _ = KillTimer(h, T_REPEAT);
            let b = &mut app().bar;
            let was_drag = b.dragging;
            let pressed = b.pressed;
            b.down = false;
            b.dragging = false;
            b.pressed = None;
            if was_drag {
                b.place(false);
                b.save_pos();
            } else if let Some(p) = pressed {
                if hit(x, y) == Some(p) && p != Btn::Back {
                    click(p);
                }
            }
            app().bar.redraw();
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            let b = &mut app().bar;
            if b.down && HWND(lp.0 as *mut _) != h {
                b.down = false;
                b.dragging = false;
                b.pressed = None;
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            app().show_menu();
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = windows::Win32::Graphics::Gdi::ScreenToClient(h, &mut pt);
            let c = if hit(pt.x, pt.y) == Some(Btn::Grip) { IDC_SIZEALL } else { IDC_ARROW };
            SetCursor(LoadCursorW(HINSTANCE::default(), c).unwrap_or_default());
            LRESULT(1)
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => {
            app().bar.place(false);
            app().bar.redraw();
            LRESULT(0)
        }
        WM_CLOSE => {
            app().show_bar(false);
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

#[allow(dead_code)]
fn _unused() {
    let _ = gfx::FONT_UI;
    let _ = VK_BACK;
}
