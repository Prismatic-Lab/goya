//! Geometry and click logic of the floating bar, kept free of Windows calls so it is unit-tested on any host.
//!
//! The bar (since 0.1.1) is one row: a grip on the left (the empty area you drag the bar by) and the mic pill, which
//! also shows the live text. Sizes are in DIPs; `scale` is the window's DPI / 96 (1.0 at 100 %, 1.5 at 150 %).
//! Client coordinates from WM_LBUTTONDOWN/UP are physical pixels (the app is per-monitor-v2 DPI aware), so every
//! rect is scaled before hit-testing.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    /// the empty strip on the left: drag the bar from here
    Grip,
    /// the mic / speak pill ("بزنید و بگویید"): click toggles listening
    Mic,
}

/// Bar size in DIPs.
pub const BAR_W: f32 = 320.0;
pub const BAR_H: f32 = 48.0;
const GRIP_W: f32 = 18.0;
const PAD: f32 = 7.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl R {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
    pub fn center(&self) -> (i32, i32) {
        ((self.x + self.w / 2.0) as i32, (self.y + self.h / 2.0) as i32)
    }
}

/// Window size in physical pixels.
pub fn size(scale: f32) -> (i32, i32) {
    ((BAR_W * scale).round() as i32, (BAR_H * scale).round() as i32)
}

/// The parts and their rects in physical client pixels.
pub fn layout(scale: f32) -> [(Part, R); 2] {
    let r = |x: f32, y: f32, w: f32, h: f32| R { x: x * scale, y: y * scale, w: w * scale, h: h * scale };
    [
        (Part::Grip, r(0.0, 0.0, GRIP_W, BAR_H)),
        (Part::Mic, r(GRIP_W, PAD, BAR_W - GRIP_W - PAD, BAR_H - 2.0 * PAD)),
    ]
}

pub fn mic_rect(scale: f32) -> R {
    layout(scale)[1].1
}

/// Which part is under a client point (physical pixels). None: the bar's margin (also a drag area).
pub fn hit(x: i32, y: i32, scale: f32) -> Option<Part> {
    layout(scale).iter().find(|(_, r)| r.contains(x as f32, y as f32)).map(|(p, _)| *p)
}

/// What a finished press did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Nothing,
    Click(Part),
    /// the bar was dragged: save its position
    Moved,
}

/// One left-button press on the bar: down -> (moves) -> up. The outcome is decided in `release`, which the window
/// procedure must call BEFORE ReleaseCapture: ReleaseCapture sends WM_CAPTURECHANGED synchronously, and that
/// message cancels the press (0.1.0 bug: it ran first, so every click was lost).
#[derive(Default, Debug)]
pub struct Press {
    down: bool,
    part: Option<Part>,
    dragging: bool,
}

impl Press {
    pub fn press(&mut self, part: Option<Part>) {
        self.down = true;
        self.part = part;
        self.dragging = false;
    }

    pub fn is_down(&self) -> bool {
        self.down
    }
    pub fn dragging(&self) -> bool {
        self.dragging
    }
    pub fn part(&self) -> Option<Part> {
        if self.down { self.part } else { None }
    }

    /// Pointer moved by (dx, dy) screen pixels since the press; true while the bar should follow the pointer.
    /// Any press can become a drag (grip, margin or mic) once it moves past `threshold`.
    pub fn moved(&mut self, dx: i32, dy: i32, threshold: i32) -> bool {
        if self.down && !self.dragging && (dx.abs() > threshold || dy.abs() > threshold) {
            self.dragging = true;
        }
        self.down && self.dragging
    }

    /// Button released over `part_now`. Ends the press.
    pub fn release(&mut self, part_now: Option<Part>) -> Outcome {
        let was = std::mem::take(self);
        if !was.down {
            return Outcome::Nothing;
        }
        if was.dragging {
            return Outcome::Moved;
        }
        match (was.part, part_now) {
            (Some(Part::Mic), Some(Part::Mic)) => Outcome::Click(Part::Mic),
            _ => Outcome::Nothing,
        }
    }

    /// Capture lost to another window (e.g. a menu or a system dialog) during the press: forget it.
    pub fn cancel(&mut self) {
        *self = Press::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mic_hit_at_100_and_150_percent() {
        for scale in [1.0f32, 1.25, 1.5, 2.0] {
            let m = mic_rect(scale);
            let (cx, cy) = m.center();
            assert_eq!(hit(cx, cy, scale), Some(Part::Mic), "centre at {scale}");
            // the label area near the right end of the pill
            assert_eq!(hit((m.x + m.w - 4.0) as i32, cy, scale), Some(Part::Mic), "right end at {scale}");
            assert_eq!(hit((5.0 * scale) as i32, cy, scale), Some(Part::Grip), "grip at {scale}");
            assert_eq!(hit(cx, 1, scale), None, "top margin at {scale}");
            let (w, h) = size(scale);
            assert!(m.x + m.w <= w as f32 && m.y + m.h <= h as f32, "mic inside the window at {scale}");
        }
        // a point that is on the mic at 150 % (physical px) but would be outside an unscaled 100 % layout
        let p150 = mic_rect(1.5);
        let x = (p150.x + p150.w - 3.0) as i32;
        assert_eq!(hit(x, 36, 1.5), Some(Part::Mic));
        assert_eq!(hit(x, 36, 1.0), None);
        assert_eq!(size(1.5), (480, 72));
    }

    #[test]
    fn click_on_mic() {
        let mut p = Press::default();
        let (cx, cy) = mic_rect(1.5).center();
        p.press(hit(cx, cy, 1.5));
        assert!(!p.moved(2, 1, 7));
        assert_eq!(p.release(hit(cx + 2, cy + 1, 1.5)), Outcome::Click(Part::Mic));
        assert!(!p.is_down());
    }

    #[test]
    fn release_before_capture_change() {
        // the order the window procedure uses: release (decides) then ReleaseCapture -> WM_CAPTURECHANGED -> cancel
        let mut p = Press::default();
        p.press(Some(Part::Mic));
        let o = p.release(Some(Part::Mic));
        p.cancel();
        assert_eq!(o, Outcome::Click(Part::Mic));
        // the 0.1.0 order (capture change first) loses the click: documents the bug
        let mut p = Press::default();
        p.press(Some(Part::Mic));
        p.cancel();
        assert_eq!(p.release(Some(Part::Mic)), Outcome::Nothing);
    }

    #[test]
    fn drags_and_misses() {
        let mut p = Press::default();
        p.press(Some(Part::Grip));
        assert_eq!(p.release(Some(Part::Grip)), Outcome::Nothing);
        p.press(Some(Part::Mic));
        assert!(p.moved(20, 0, 7));
        assert_eq!(p.release(Some(Part::Mic)), Outcome::Moved);
        p.press(None);
        assert!(p.moved(0, -9, 7));
        assert_eq!(p.release(None), Outcome::Moved);
        // pressed on the mic, released off it: no click
        p.press(Some(Part::Mic));
        assert_eq!(p.release(Some(Part::Grip)), Outcome::Nothing);
        assert_eq!(p.release(Some(Part::Mic)), Outcome::Nothing);
    }
}
