//! Drawing: GDI+ for anti-aliased shapes, GDI DrawTextW (Uniscribe: Persian shaping, RTL) for text, double buffered.
use std::collections::HashMap;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{COLORREF, RECT, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::GdiPlus::*;

pub const FONT_UI: &str = "Vazirmatn";
pub const FONT_ICON: &str = "Segoe MDL2 Assets";

pub fn startup() {
    let mut tok = 0usize;
    let inp = GdiplusStartupInput { GdiplusVersion: 1, ..Default::default() };
    unsafe {
        GdiplusStartup(&mut tok, &inp, std::ptr::null_mut());
    }
}

/// Registers the bundled Vazirmatn (private to this process).
pub fn load_fonts() -> bool {
    let mut ok = true;
    for data in [&include_bytes!("../../res/Vazirmatn-Regular.ttf")[..], &include_bytes!("../../res/Vazirmatn-Bold.ttf")[..]] {
        let mut n = 0u32;
        let h = unsafe { AddFontMemResourceEx(data.as_ptr() as *const _, data.len() as u32, None, &mut n) };
        ok &= !h.is_invalid();
    }
    ok
}

thread_local! {
    static FONTS: std::cell::RefCell<HashMap<(String, i32, bool), isize>> = std::cell::RefCell::new(HashMap::new());
}

/// A cached font; `px` is the em height in pixels.
pub fn font(face: &str, px: i32, bold: bool) -> HFONT {
    FONTS.with(|f| {
        let mut f = f.borrow_mut();
        let key = (face.to_string(), px, bold);
        if let Some(h) = f.get(&key) {
            return HFONT(*h as *mut _);
        }
        let mut lf = LOGFONTW {
            lfHeight: -px,
            lfWeight: if bold { 700 } else { 400 },
            lfCharSet: DEFAULT_CHARSET,
            lfQuality: CLEARTYPE_QUALITY,
            ..Default::default()
        };
        for (i, c) in face.encode_utf16().take(31).enumerate() {
            lf.lfFaceName[i] = c;
        }
        let h = unsafe { CreateFontIndirectW(&lf) };
        f.insert(key, h.0 as isize);
        h
    })
}

pub fn argb(rgb: u32) -> u32 {
    0xFF00_0000 | rgb
}
fn colorref(rgb: u32) -> COLORREF {
    COLORREF(((rgb & 0xFF) << 16) | (rgb & 0xFF00) | ((rgb >> 16) & 0xFF))
}

pub struct Text {
    pub s: String,
    pub r: RECT,
    pub face: &'static str,
    pub px: i32,
    pub bold: bool,
    pub color: u32,
    pub rtl: bool,
    /// cut from the start (show the end) when too long
    pub tail: bool,
}

pub struct Painter {
    pub hdc: HDC,
    g: *mut GpGraphics,
    texts: Vec<Text>,
}

impl Painter {
    pub fn new(hdc: HDC) -> Painter {
        let mut g = std::ptr::null_mut();
        unsafe {
            GdipCreateFromHDC(hdc, &mut g);
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
        }
        Painter { hdc, g, texts: Vec::new() }
    }

    fn rpath(x: f32, y: f32, w: f32, h: f32, r: f32) -> *mut GpPath {
        unsafe {
            let mut p = std::ptr::null_mut();
            GdipCreatePath(FillModeAlternate, &mut p);
            let d = (2.0 * r).min(w).min(h);
            if d <= 0.5 {
                GdipAddPathRectangle(p, x, y, w, h);
                return p;
            }
            GdipAddPathArc(p, x, y, d, d, 180.0, 90.0);
            GdipAddPathArc(p, x + w - d, y, d, d, 270.0, 90.0);
            GdipAddPathArc(p, x + w - d, y + h - d, d, d, 0.0, 90.0);
            GdipAddPathArc(p, x, y + h - d, d, d, 90.0, 90.0);
            GdipClosePathFigure(p);
            p
        }
    }

    /// Outline of a rounded rectangle, the stroke inside the given box.
    pub fn rrect_stroke(&self, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, color: u32) {
        unsafe {
            let hw = width / 2.0;
            let p = Self::rpath(x + hw, y + hw, w - width, h - width, (r - hw).max(0.0));
            let mut pen = std::ptr::null_mut();
            GdipCreatePen1(color, width, UnitPixel, &mut pen);
            GdipDrawPath(self.g, pen, p);
            GdipDeletePen(pen);
            GdipDeletePath(p);
        }
    }

    pub fn rrect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: u32) {
        unsafe {
            let p = Self::rpath(x, y, w, h, r);
            let mut b = std::ptr::null_mut();
            GdipCreateSolidFill(color, &mut b);
            GdipFillPath(self.g, b as *mut GpBrush, p);
            GdipDeleteBrush(b as *mut GpBrush);
            GdipDeletePath(p);
        }
    }

    pub fn ellipse(&self, cx: f32, cy: f32, r: f32, color: u32) {
        unsafe {
            let mut b = std::ptr::null_mut();
            GdipCreateSolidFill(color, &mut b);
            GdipFillEllipse(self.g, b as *mut GpBrush, cx - r, cy - r, 2.0 * r, 2.0 * r);
            GdipDeleteBrush(b as *mut GpBrush);
        }
    }

    pub fn ring(&self, cx: f32, cy: f32, r: f32, width: f32, color: u32) {
        unsafe {
            let mut p = std::ptr::null_mut();
            GdipCreatePen1(color, width, UnitPixel, &mut p);
            GdipDrawEllipse(self.g, p, cx - r, cy - r, 2.0 * r, 2.0 * r);
            GdipDeletePen(p);
        }
    }

    pub fn text(&mut self, t: Text) {
        self.texts.push(t);
    }

    /// Ends the shapes, then draws the queued text with GDI.
    pub fn finish(mut self) {
        unsafe {
            GdipDeleteGraphics(self.g);
            self.g = std::ptr::null_mut();
            SetBkMode(self.hdc, TRANSPARENT);
            for t in self.texts.drain(..) {
                let old = SelectObject(self.hdc, font(t.face, t.px, t.bold));
                SetTextColor(self.hdc, colorref(t.color));
                let mut s: Vec<u16> = t.s.encode_utf16().collect();
                let maxw = t.r.right - t.r.left;
                if t.tail {
                    s = fit_tail(self.hdc, s, maxw);
                }
                let mut r = t.r;
                let mut fl = DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
                if t.rtl {
                    fl |= DT_RTLREADING;
                }
                if !t.tail {
                    fl |= DT_END_ELLIPSIS;
                }
                DrawTextW(self.hdc, &mut s, &mut r, fl);
                SelectObject(self.hdc, old);
            }
        }
    }
}

fn width(hdc: HDC, s: &[u16]) -> i32 {
    let mut sz = SIZE::default();
    unsafe {
        let _ = GetTextExtentPoint32W(hdc, s, &mut sz);
    }
    sz.cx
}

fn fit_tail(hdc: HDC, s: Vec<u16>, maxw: i32) -> Vec<u16> {
    if width(hdc, &s) <= maxw {
        return s;
    }
    let mut start = 0;
    let ell: Vec<u16> = "…".encode_utf16().collect();
    while start < s.len() {
        start += 1;
        let mut t = ell.clone();
        t.extend_from_slice(&s[start..]);
        if width(hdc, &t) <= maxw {
            return t;
        }
    }
    Vec::new()
}

/// Draws one string with GDI (Uniscribe shaping; `flags` = DT_*).
pub fn draw_text(hdc: HDC, s: &str, r: RECT, face: &str, px: i32, bold: bool, color: u32, flags: DRAW_TEXT_FORMAT) {
    unsafe {
        SetBkMode(hdc, TRANSPARENT);
        let old = SelectObject(hdc, font(face, px, bold));
        SetTextColor(hdc, colorref(color));
        let mut v: Vec<u16> = s.encode_utf16().collect();
        let mut r = r;
        DrawTextW(hdc, &mut v, &mut r, flags | DT_NOPREFIX);
        SelectObject(hdc, old);
    }
}

/// Width in pixels of a single line.
pub fn text_width(hdc: HDC, s: &str, face: &str, px: i32, bold: bool) -> i32 {
    unsafe {
        let old = SelectObject(hdc, font(face, px, bold));
        let w = width(hdc, &s.encode_utf16().collect::<Vec<u16>>());
        SelectObject(hdc, old);
        w
    }
}

/// COLORREF for an 0xRRGGBB color.
pub fn cref(rgb: u32) -> COLORREF {
    colorref(rgb)
}

pub fn hstr(s: &str) -> HSTRING {
    HSTRING::from(s)
}
pub fn pcw(h: &HSTRING) -> PCWSTR {
    PCWSTR(h.as_ptr())
}
