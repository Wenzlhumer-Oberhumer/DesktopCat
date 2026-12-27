//! A toy that looks like a desktop icon. It is Kylie's own: real icons are never touched.

use std::time::Instant;

use tiny_skia::{Color, Pixmap};

use crate::gfx::layered_window::{monitor_for_point, CursorShape, LayeredWindow, WinEvent, WinEventKind};
use crate::gfx::{Brush, Canvas, Pen, RectF};

pub const SIZE: i32 = 64;

pub struct ToyIcon {
    win: LayeredWindow,
    pub on: bool,
    pub x: f32,
    pub y: f32,
    vy: f32,
    drag: Option<(i32, i32)>,
    last: Instant,
    shown: Option<(i32, i32)>,
}

impl ToyIcon {
    pub fn new(topmost: bool) -> Self {
        let win = LayeredWindow::new("DesktopCatToy", topmost, false, true);
        win.set_cursor(CursorShape::Hand);
        Self { win, on: false, x: 0.0, y: 0.0, vy: 0.0, drag: None, last: Instant::now(), shown: None }
    }

    pub fn put(&mut self, x: f32, y: f32) {
        (self.on, self.x, self.y, self.vy, self.last) = (true, x, y, 0.0, Instant::now());
    }

    pub fn hide(&mut self) {
        self.on = false;
        self.drag = None;
        self.shown = None;
        self.win.hide();
    }

    /// Off screen for now (fullscreen, everything hidden) but still in play.
    pub fn set_covered(&mut self, covered: bool) {
        if covered && self.shown.take().is_some() {
            self.drag = None;
            self.win.set_capture(false);
            self.win.hide();
        }
    }

    pub fn held(&self) -> bool {
        self.drag.is_some()
    }

    pub fn resting(&self) -> bool {
        self.on && self.drag.is_none() && self.vy == 0.0
    }

    fn bounds(&self) -> (f32, f32, f32) {
        let m = monitor_for_point(self.x as i32 + SIZE / 2, self.y as i32 + SIZE / 2).work;
        (m.0 as f32, (m.0 + m.2 - SIZE) as f32, (m.1 + m.3 - SIZE) as f32)
    }

    /// Moves it along the floor; false at the screen edge.
    pub fn shove(&mut self, dx: f32) -> bool {
        let (a, b, _) = self.bounds();
        let x = (self.x + dx).clamp(a, b.max(a));
        let moved = x != self.x;
        self.x = x;
        moved
    }

    pub fn tick(&mut self) {
        let dt = self.last.elapsed().as_secs_f32().clamp(0.001, 0.06);
        self.last = Instant::now();
        if !self.on {
            return;
        }
        if self.drag.is_none() {
            let floor = self.bounds().2;
            if self.y < floor {
                self.vy += 1800.0 * dt;
                self.y += self.vy * dt;
            }
            if self.y >= floor {
                (self.y, self.vy) = (floor, 0.0);
            }
        }
        let at = (self.x.round() as i32, self.y.round() as i32);
        if self.shown != Some(at) {
            let Some(mut pm) = Pixmap::new(SIZE as u32, SIZE as u32) else { return };
            draw(&mut Canvas::new(&mut pm));
            self.win.show();
            self.win.present(&pm, at.0, at.1, 1.0);
            self.shown = Some(at);
        }
    }

    /// True when the player put it away (right click).
    pub fn win_id(&self) -> isize {
        self.win.id()
    }

    pub fn handle_event(&mut self, ev: &WinEvent) -> bool {
        if !self.on || ev.hwnd != self.win.id() {
            return false;
        }
        match ev.kind {
            WinEventKind::LeftDown { gx, gy, .. } => {
                self.drag = Some((gx - self.x as i32, gy - self.y as i32));
                self.win.set_capture(true);
            }
            WinEventKind::MouseMove { gx, gy, .. } => {
                if let Some((dx, dy)) = self.drag {
                    (self.x, self.y) = ((gx - dx) as f32, (gy - dy) as f32);
                }
            }
            WinEventKind::LeftUp { .. } => {
                self.drag = None;
                self.vy = 0.0;
                self.win.set_capture(false);
                self.shove(0.0);
            }
            WinEventKind::RightUp { .. } => {
                self.hide();
                return true;
            }
            _ => {}
        }
        false
    }
}

/// A folder with a fish on it.
pub fn draw(c: &mut Canvas) {
    let rgb = |r, g, b| Brush::Solid(Color::from_rgba8(r, g, b, 255));
    let line = |w| Pen::round(Color::from_rgba8(88, 62, 40, 235), w);
    c.draw_rounded_rect(RectF::new(7.0, 11.0, 24.0, 14.0), 4.0, 4.0, Some(&rgb(232, 168, 74)), Some(line(1.6)));
    c.draw_rounded_rect(RectF::new(7.0, 17.0, 50.0, 40.0), 6.0, 6.0, Some(&rgb(250, 200, 104)), Some(line(1.8)));
    c.draw_rounded_rect(RectF::new(11.0, 21.0, 42.0, 5.0), 2.5, 2.5, Some(&Brush::Solid(Color::from_rgba8(255, 236, 190, 200))), None);
    let fish = rgb(110, 158, 196);
    c.draw_line(43.0, 34.0, 48.0, 30.0, Pen::round(Color::from_rgba8(110, 158, 196, 255), 5.0));
    c.draw_line(43.0, 44.0, 48.0, 48.0, Pen::round(Color::from_rgba8(110, 158, 196, 255), 5.0));
    c.draw_ellipse_center(30.0, 39.0, 14.0, 8.0, Some(&fish), Some(line(1.4)));
    c.draw_ellipse_center(22.0, 37.0, 1.8, 1.8, Some(&rgb(40, 34, 40)), None);
}
