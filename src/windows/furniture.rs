//! Room furniture (#7): draggable desktop items.
//! Legacy treat-shop purchases live in cfg "room.items" ("kind:x:y,…", frozen as the ownership list);
//! what is placed where lives in each pet's house (see `windows::house`).

use tiny_skia::{Color, Pixmap};

use crate::gfx::layered_window::{monitor_for_point, CursorShape, LayeredWindow, WinEvent, WinEventKind};
use crate::gfx::{Brush, Canvas, Pen, RectF};

pub const W: i32 = 96;
pub const H: i32 = 120;

/// (id, German name, English name, price in treats)
pub const CATALOG: &[(&str, &str, &str, i64)] = &[
    ("scratch_post", "🪵 Kratzbaum", "🪵 Scratching post", 40),
    ("plant", "🪴 Zimmerpflanze", "🪴 House plant", 20),
    ("toy_box", "🧸 Spielzeugkiste", "🧸 Toy box", 30),
    ("lamp", "💡 Stehlampe", "💡 Floor lamp", 25),
];

pub struct Furniture {
    pub kind: String,
    pub win: LayeredWindow,
    pub x: i32,
    pub y: i32,
    drag: Option<(i32, i32)>,
    /// Pointer went down here and has not moved (a click, not a drag).
    press: Option<(i32, i32)>,
    dirty: bool,
    /// Set on a click without dragging; the app takes it (Porto, press).
    pub clicked: bool,
    /// Porto's bark switch, drawn on the toy.
    pub on: bool,
    /// Porto keeps Milla's letter (SF18 "behalten"): a paper corner in his mouth.
    pub letter: bool,
}

impl Furniture {
    pub fn new(kind: &str, x: i32, y: i32, topmost: bool) -> Self {
        let mut win = LayeredWindow::new("DesktopCatFurniture", topmost, false, true);
        win.set_cursor(CursorShape::Hand);
        win.show();
        Self { kind: kind.to_string(), win, x, y, drag: None, press: None, dirty: true, clicked: false, on: false, letter: false }
    }

    pub fn set_on(&mut self, on: bool) {
        self.dirty |= self.on != on;
        self.on = on;
    }

    /// Default spot: on the taskbar floor of the primary monitor, spread out by index.
    pub fn default_pos(index: usize) -> (i32, i32) {
        let mon = crate::gfx::layered_window::primary_monitor();
        (mon.work.0 + 220 + index as i32 * 110, mon.work.1 + mon.work.3 - H)
    }

    /// Returns true when a drag ended (caller persists positions).
    pub fn handle_event(&mut self, ev: &WinEvent) -> bool {
        if ev.hwnd != self.win.id() {
            return false;
        }
        match ev.kind {
            WinEventKind::LeftDown { gx, gy, .. } => {
                self.drag = Some((gx - self.x, gy - self.y));
                self.press = Some((gx, gy));
                self.win.set_capture(true);
                self.win.set_cursor(CursorShape::ClosedHand);
            }
            WinEventKind::MouseMove { gx, gy, .. } => {
                if let Some((ox, oy)) = self.drag {
                    if self.press.is_some_and(|(px, py)| (gx - px).abs() + (gy - py).abs() <= 3) {
                        return false; // still a click
                    }
                    self.press = None;
                    self.x = gx - ox;
                    self.y = gy - oy;
                    self.dirty = true;
                }
            }
            WinEventKind::LeftUp { .. } if self.drag.is_some() => {
                self.drag = None;
                self.win.set_capture(false);
                self.win.set_cursor(CursorShape::Hand);
                if self.press.take().is_some() {
                    self.clicked = true;
                    return false;
                }
                // Snap to the floor like the bed does.
                let mon = monitor_for_point(self.x + W / 2, self.y + H / 2);
                let floor = mon.work.1 + mon.work.3 - H;
                if (self.y - floor).abs() < 40 {
                    self.y = floor;
                }
                self.dirty = true;
                return true;
            }
            _ => {}
        }
        false
    }

    pub fn tick(&mut self) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        let Some(mut pm) = Pixmap::new(W as u32, H as u32) else { return };
        draw_kind(&mut Canvas::new(&mut pm), &self.kind, self.on, self.letter);
        self.win.present(&pm, self.x, self.y, 1.0);
    }
}

/// One furniture piece in its 96×120 box (also used for `home:*` shop items).
fn draw_kind(c: &mut Canvas, kind: &str, on: bool, letter: bool) {
    let rgb = |r, g, b| Color::from_rgba8(r, g, b, 255);
    let solid = |r, g, b| Brush::Solid(rgb(r, g, b));
    let outline = Pen::round(Color::from_rgba8(60, 40, 40, 200), 1.4);
    // floor shadow
    c.draw_ellipse_center(48.0, 114.0, 34.0, 5.0, Some(&Brush::Solid(Color::from_rgba8(10, 12, 18, 80))), None);
    match kind {
        "scratch_post" | "home:tree" => {
            c.draw_rounded_rect(RectF::new(16.0, 104.0, 64.0, 12.0), 4.0, 4.0, Some(&solid(196, 160, 120)), Some(outline.clone()));
            c.draw_rounded_rect(RectF::new(40.0, 30.0, 16.0, 76.0), 3.0, 3.0, Some(&solid(222, 196, 150)), Some(outline.clone()));
            for i in 0..7 {
                let y = 36.0 + i as f32 * 10.0;
                c.draw_line(40.0, y, 56.0, y + 4.0, Pen::round(rgb(176, 140, 96), 1.2));
            }
            c.draw_rounded_rect(RectF::new(22.0, 20.0, 52.0, 12.0), 5.0, 5.0, Some(&solid(240, 150, 170)), Some(outline));
            c.draw_ellipse_center(70.0, 40.0, 5.0, 5.0, Some(&solid(255, 210, 90)), None); // dangling ball
            c.draw_line(70.0, 32.0, 70.0, 35.0, Pen::round(rgb(120, 90, 60), 1.0));
        }
        "plant" | "home:plant" => {
            c.draw_rounded_rect(RectF::new(30.0, 84.0, 36.0, 30.0), 6.0, 6.0, Some(&solid(214, 120, 90)), Some(outline.clone()));
            for (cx, cy, rx, ry) in [(48.0, 50.0, 14.0, 26.0), (32.0, 62.0, 12.0, 18.0), (64.0, 60.0, 12.0, 20.0)] {
                c.draw_ellipse_center(cx, cy, rx, ry, Some(&solid(96, 176, 110)), Some(Pen::round(rgb(52, 120, 70), 1.2)));
            }
        }
        "home:bed" => {
            c.draw_ellipse_center(48.0, 100.0, 40.0, 14.0, Some(&solid(170, 120, 150)), Some(outline.clone()));
            c.draw_ellipse_center(48.0, 96.0, 32.0, 9.0, Some(&solid(250, 220, 230)), None);
            c.draw_ellipse_center(30.0, 92.0, 10.0, 5.0, Some(&solid(255, 245, 250)), None); // pillow
        }
        "home:rug" => {
            c.draw_ellipse_center(48.0, 110.0, 44.0, 8.0, Some(&solid(196, 120, 96)), Some(outline.clone()));
            c.draw_ellipse_center(48.0, 110.0, 32.0, 5.0, None, Some(Pen::round(rgb(240, 200, 150), 1.5)));
        }
        "toy_box" => {
            c.draw_rounded_rect(RectF::new(12.0, 70.0, 72.0, 44.0), 6.0, 6.0, Some(&solid(120, 170, 230)), Some(outline.clone()));
            c.draw_rounded_rect(RectF::new(8.0, 64.0, 80.0, 10.0), 4.0, 4.0, Some(&solid(90, 140, 205)), Some(outline.clone()));
            c.draw_ellipse_center(30.0, 60.0, 9.0, 9.0, Some(&solid(255, 120, 140)), None); // yarn
            c.draw_ellipse_center(62.0, 58.0, 7.0, 9.0, Some(&solid(250, 220, 120)), None); // mouse toy
            c.draw_ellipse_center(48.0, 92.0, 8.0, 8.0, Some(&solid(255, 235, 140)), None); // star sticker
        }
        "handtuch" => {
            // A folded towel: three soft layers with a stripe.
            for (i, col) in [(244, 236, 220), (232, 222, 204), (244, 236, 220)].iter().enumerate() {
                let y = 98.0 - i as f32 * 9.0;
                c.draw_rounded_rect(RectF::new(20.0, y, 56.0, 12.0), 5.0, 5.0, Some(&solid(col.0, col.1, col.2)), Some(outline.clone()));
            }
            c.draw_line(24.0, 85.0, 72.0, 85.0, Pen::round(rgb(120, 170, 220), 2.0));
        }
        "posttuer" => {
            // The little yellow door with knob and the silver star (one point broken off).
            c.draw_rounded_rect(RectF::new(28.0, 50.0, 40.0, 64.0), 18.0, 18.0, Some(&solid(246, 200, 64)), Some(outline.clone()));
            c.draw_rounded_rect(RectF::new(34.0, 58.0, 28.0, 50.0), 13.0, 13.0, None, Some(Pen::round(rgb(206, 156, 40), 1.4)));
            c.draw_ellipse_center(58.0, 86.0, 2.6, 2.6, Some(&solid(120, 84, 30)), None);
            c.draw_ellipse_center(48.0, 68.0, 4.0, 4.0, Some(&solid(214, 220, 232)), Some(Pen::round(rgb(150, 156, 170), 0.8)));
            c.draw_rounded_rect(RectF::new(36.0, 106.0, 24.0, 5.0), 1.0, 1.0, Some(&solid(252, 248, 238)), Some(outline.clone()));
        }
        "porto" => {
            // Porto, the toy dog: body, head, ear, wheel feet; the switch on his side shows the bark.
            c.draw_rounded_rect(RectF::new(22.0, 76.0, 44.0, 24.0), 10.0, 10.0, Some(&solid(196, 140, 92)), Some(outline.clone()));
            c.draw_ellipse_center(70.0, 70.0, 14.0, 12.0, Some(&solid(206, 152, 102)), Some(outline.clone()));
            c.draw_ellipse_center(64.0, 64.0, 5.0, 9.0, Some(&solid(140, 92, 60)), None);
            c.draw_ellipse_center(75.0, 68.0, 1.8, 1.8, Some(&solid(40, 30, 26)), None);
            c.draw_ellipse_center(83.0, 73.0, 2.4, 2.0, Some(&solid(40, 30, 26)), None);
            for x in [30.0, 58.0] {
                c.draw_ellipse_center(x, 104.0, 6.0, 6.0, Some(&solid(80, 80, 92)), None);
            }
            c.draw_line(22.0, 80.0, 12.0, 72.0, Pen::round(rgb(140, 92, 60), 3.0));
            let (sw, sy) = if on { (rgb(110, 190, 120), 84.0) } else { (rgb(150, 150, 160), 90.0) };
            c.draw_rounded_rect(RectF::new(38.0, 82.0, 10.0, 12.0), 3.0, 3.0, Some(&solid(240, 236, 228)), Some(outline.clone()));
            c.draw_rounded_rect(RectF::new(40.0, sy, 6.0, 4.0), 1.5, 1.5, Some(&Brush::Solid(sw)), None);
            if letter {
                c.draw_rounded_rect(RectF::new(80.0, 75.0, 9.0, 6.0), 1.0, 1.0, Some(&solid(252, 248, 238)), Some(outline.clone()));
            }
            if on {
                c.draw_line(88.0, 64.0, 93.0, 60.0, Pen::round(rgb(90, 90, 100), 1.5));
                c.draw_line(89.0, 70.0, 94.0, 70.0, Pen::round(rgb(90, 90, 100), 1.5));
            }
        }
        "presse" => {
            // A small hand press: base, platen, screw and the wheel on top.
            c.draw_rounded_rect(RectF::new(14.0, 100.0, 68.0, 14.0), 3.0, 3.0, Some(&solid(92, 70, 52)), Some(outline.clone()));
            c.draw_rounded_rect(RectF::new(22.0, 50.0, 8.0, 52.0), 2.0, 2.0, Some(&solid(70, 70, 82)), Some(outline.clone()));
            c.draw_rounded_rect(RectF::new(66.0, 50.0, 8.0, 52.0), 2.0, 2.0, Some(&solid(70, 70, 82)), Some(outline.clone()));
            c.draw_rounded_rect(RectF::new(18.0, 44.0, 60.0, 10.0), 2.0, 2.0, Some(&solid(80, 80, 94)), Some(outline.clone()));
            c.draw_line(48.0, 30.0, 48.0, 78.0, Pen::round(rgb(150, 150, 164), 3.0));
            c.draw_rounded_rect(RectF::new(30.0, 78.0, 36.0, 8.0), 2.0, 2.0, Some(&solid(110, 110, 124)), Some(outline.clone()));
            c.draw_rounded_rect(RectF::new(32.0, 92.0, 32.0, 8.0), 1.0, 1.0, Some(&solid(252, 248, 238)), Some(outline.clone()));
            c.draw_ellipse_center(48.0, 26.0, 16.0, 5.0, None, Some(Pen::round(rgb(196, 70, 60), 2.5)));
        }
        _ => {
            // lamp, "home:lamp" and anything unknown
            c.draw_rounded_rect(RectF::new(28.0, 108.0, 40.0, 8.0), 3.0, 3.0, Some(&solid(80, 80, 92)), Some(outline.clone()));
            c.draw_line(48.0, 40.0, 48.0, 108.0, Pen::round(rgb(80, 80, 92), 3.0));
            c.draw_ellipse_center(48.0, 34.0, 30.0, 26.0, Some(&Brush::Solid(Color::from_rgba8(255, 230, 150, 60))), None); // glow
            c.draw_rounded_rect(RectF::new(26.0, 14.0, 44.0, 28.0), 8.0, 8.0, Some(&solid(255, 214, 140)), Some(outline));
        }
    }
}

pub fn parse_items(raw: &str) -> Vec<(String, Option<(i32, i32)>)> {
    raw.split(',')
        .filter(|s| !s.trim().is_empty())
        .map(|s| {
            let mut p = s.trim().split(':');
            let kind = p.next().unwrap_or("").to_string();
            let pos = match (p.next().and_then(|v| v.parse().ok()), p.next().and_then(|v| v.parse().ok())) {
                (Some(x), Some(y)) => Some((x, y)),
                _ => None,
            };
            (kind, pos)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_items_with_and_without_pos() {
        let v = super::parse_items("plant:10:20, lamp");
        assert_eq!(v, vec![("plant".into(), Some((10, 20))), ("lamp".into(), None)]);
    }
}
