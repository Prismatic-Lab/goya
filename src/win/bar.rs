//! The floating bar: always on top, never activated (WS_EX_NOACTIVATE + MA_NOACTIVATE), so the window the user is
//! typing in keeps the focus. Since 0.1.1 it has one control: the mic pill ("بزنید و بگویید"), which also shows the
//! live text. Drag it by the grip on the left (or by the pill itself, once the pointer moves). Right-click = menu.
//! Geometry and the click logic are in crate::barlayout (unit-tested).
use super::app;
use super::gfx::{argb, Painter, Text, FONT_ICON, FONT_UI};
use crate::barlayout::{self, Outcome, Part, Press, R};
use crate::settings::UNSET;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const T_ANIM: usize = 1;

#[derive(Default)]
pub struct Bar {
    pub hwnd: HWND,
    hover: Option<Part>,
    press: Press,
    press_pt: POINT,
    press_win: POINT,
    phase: f32,
    tracking: bool,
}

fn rect(r: &R) -> RECT {
    RECT { left: r.x as i32, top: r.y as i32, right: (r.x + r.w) as i32, bottom: (r.y + r.h) as i32 }
}

fn scale() -> f32 {
    super::sys::dpi_scale(app().bar.hwnd)
}

fn hit(x: i32, y: i32) -> Option<Part> {
    barlayout::hit(x, y, scale())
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
        // Not WS_EX_LAYERED / WS_EX_TRANSPARENT: the whole rect must take mouse input.
        let h = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            w!("GoyaBar"),
            w!("گویا"),
            WS_POPUP,
            x,
            y,
            320,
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
                self.log_geometry();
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

    /// Sizes the window for the DPI and keeps it on screen. `default_pos`: bottom centre of the work area.
    fn place(&mut self, default_pos: bool) {
        unsafe {
            let (w, h) = barlayout::size(scale());
            let mut wr = RECT::default();
            let _ = GetWindowRect(self.hwnd, &mut wr);
            let (mut x, mut y) = (wr.left, wr.top);
            let wa = work_area(POINT { x: wr.left + 10, y: wr.top + 10 });
            if default_pos {
                x = (wa.left + wa.right) / 2 - w / 2;
                y = wa.bottom - h - (24.0 * scale()) as i32;
            }
            x = x.clamp(wa.left, (wa.right - w).max(wa.left));
            y = y.clamp(wa.top, (wa.bottom - h).max(wa.top));
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);
        }
    }

    /// Writes where the mic is on screen to the log (used by the click smoke test).
    fn log_geometry(&self) {
        let mut wr = RECT::default();
        unsafe {
            let _ = GetWindowRect(self.hwnd, &mut wr);
        }
        let s = scale();
        let (cx, cy) = barlayout::mic_rect(s).center();
        super::log(&format!(
            "bar geometry: window={},{},{},{} scale={s} mic_client={cx},{cy} mic_screen={},{}",
            wr.left, wr.top, wr.right, wr.bottom, wr.left + cx, wr.top + cy
        ));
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

fn paint(hdc: HDC, cw: i32, ch: i32) {
    let a = app();
    let s = scale();
    let bar = &a.bar;
    let mut p = Painter::new(hdc);
    p.rrect(0.0, 0.0, cw as f32, ch as f32, 0.0, argb(0x1C1A27));
    let (status, kind) = a.bar_status();
    let accent = match kind {
        1 => 0xE5484D,
        2 | 4 => 0xD9822B,
        3 => 0x5B5570,
        _ => 0x7B5CF0,
    };
    let level = f32::from_bits(a.level.load(std::sync::atomic::Ordering::Relaxed));
    for (part, r) in barlayout::layout(s).iter() {
        match part {
            Part::Grip => {
                for i in 0..3 {
                    for j in 0..2 {
                        p.ellipse(r.x + (6.0 + j as f32 * 5.0) * s, r.y + r.h / 2.0 + (i as f32 - 1.0) * 6.0 * s, 1.6 * s, argb(0x5B5570));
                    }
                }
            }
            Part::Mic => {
                let hov = bar.hover == Some(Part::Mic);
                let prs = bar.press.part() == Some(Part::Mic) && !bar.press.dragging();
                let c = if (hov || prs) && kind != 1 { brighten(accent) } else { accent };
                p.rrect(r.x, r.y, r.w, r.h, r.h / 2.0, argb(c));
                let icx = r.x + 20.0 * s;
                let icy = r.y + r.h / 2.0;
                if a.listening {
                    let rad = 11.0 * s * (1.0 + 0.55 * level) + 1.5 * s * bar.phase.sin();
                    p.ellipse(icx, icy, rad, 0x55FFFFFF);
                }
                let ir = R { x: icx - 12.0 * s, y: r.y, w: 24.0 * s, h: r.h };
                p.text(Text { s: "\u{E720}".into(), r: rect(&ir), face: FONT_ICON, px: (15.0 * s) as i32, bold: false, color: 0xFFFFFF, rtl: false, tail: false });
                let tr = R { x: r.x + 36.0 * s, y: r.y, w: r.w - 46.0 * s, h: r.h };
                p.text(Text { s: status.clone(), r: rect(&tr), face: FONT_UI, px: (13.0 * s) as i32, bold: kind != 1, color: 0xFFFFFF, rtl: true, tail: kind == 1 });
            }
        }
    }
    p.finish();
}

fn brighten(c: u32) -> u32 {
    let f = |v: u32| (v + (255 - v) / 6).min(255);
    (f(c >> 16 & 255) << 16) | (f(c >> 8 & 255) << 8) | f(c & 255)
}

fn lp_xy(lp: LPARAM) -> (i32, i32) {
    ((lp.0 & 0xFFFF) as i16 as i32, ((lp.0 >> 16) & 0xFFFF) as i16 as i32)
}

unsafe extern "system" fn bar_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if !super::has_app() || app().bar.hwnd != h {
        return DefWindowProcW(h, m, wp, lp);
    }
    match m {
        // never activate, but do deliver the click (MA_NOACTIVATEANDEAT would swallow it)
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => LRESULT(HTCLIENT as isize),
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
            if wp.0 == T_ANIM {
                let b = &mut app().bar;
                b.phase += 0.35;
                b.redraw();
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = lp_xy(lp);
            let part = hit(x, y);
            let b = &mut app().bar;
            b.press.press(part);
            let _ = GetCursorPos(&mut b.press_pt);
            let mut wr = RECT::default();
            let _ = GetWindowRect(h, &mut wr);
            b.press_win = POINT { x: wr.left, y: wr.top };
            super::log(&format!("bar mouse down at {x},{y} part={part:?}"));
            SetCapture(h);
            app().bar.redraw();
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = lp_xy(lp);
            let th = (5.0 * scale()) as i32;
            let b = &mut app().bar;
            if !b.tracking {
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                b.tracking = true;
            }
            if b.press.is_down() {
                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                let (dx, dy) = (pt.x - b.press_pt.x, pt.y - b.press_pt.y);
                if b.press.moved(dx, dy, th) {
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
            // Decide first: ReleaseCapture sends WM_CAPTURECHANGED right away, which cancels the press.
            // (0.1.0 released the capture first, so no click on the bar ever registered.)
            let outcome = app().bar.press.release(hit(x, y));
            let _ = ReleaseCapture();
            super::log(&format!("bar mouse up at {x},{y} outcome={outcome:?}"));
            match outcome {
                Outcome::Click(Part::Mic) => {
                    super::log("bar click: mic -> toggle listening");
                    app().toggle_listening();
                    let fg = GetForegroundWindow();
                    super::log(&format!("bar click handled; listening={} bar_is_foreground={}", app().listening, fg == h));
                }
                Outcome::Moved => {
                    let b = &mut app().bar;
                    b.place(false);
                    b.save_pos();
                    b.log_geometry();
                }
                _ => {}
            }
            app().bar.redraw();
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            let b = &mut app().bar;
            if b.press.is_down() && HWND(lp.0 as *mut _) != h {
                b.press.cancel();
                b.redraw();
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
            let _ = ScreenToClient(h, &mut pt);
            let c = if hit(pt.x, pt.y) == Some(Part::Mic) { IDC_HAND } else { IDC_SIZEALL };
            SetCursor(LoadCursorW(HINSTANCE::default(), c).unwrap_or_default());
            LRESULT(1)
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => {
            app().bar.place(false);
            app().bar.redraw();
            app().bar.log_geometry();
            LRESULT(0)
        }
        WM_CLOSE => {
            app().show_bar(false);
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
