use std::time::{Duration, Instant};

use tiny_skia::{Color, Pixmap};

use crate::gfx::layered_window::{
    monitor_for_point, primary_monitor, CursorShape, LayeredWindow, WinEvent, WinEventKind,
};
use crate::gfx::{Brush, Canvas, Pen, RectF};
use crate::sprites::{FLOOR, PAD};
use crate::windows::WindowAction;

pub const BED_W: i32 = 140;
pub const BED_H: i32 = 90;

pub struct BedWindow {
    pub win: LayeredWindow,
    pub x: i32,
    pub y: i32,
    pub visible_enabled: bool,
    pub hunger: f32,
    dragging: bool,
    drag_offset: (i32, i32),
    /// Cursor at LeftDown until the pointer really moves: a click (or double-click to feed)
    /// with a little jitter is no cushion move.
    press: Option<(i32, i32)>,
    last_render: Instant,
    needs_redraw: bool,
}

/// The bed as large as Kylie on this monitor; x/y stay those of the plain box.
pub fn bed_scale(x: i32, y: i32) -> f32 {
    monitor_for_point(x + BED_W / 2, y + BED_H / 2).dpi_scale()
}

impl BedWindow {
    pub fn new(saved_pos: Option<(i32, i32)>, visible: bool, always_on_top: bool) -> Self {
        let mon = primary_monitor();
        let default_x = mon.work.0 + 44;
        let default_y = mon.work.1 + mon.work.3 - BED_H - 4;
        let (x, y) = saved_pos.unwrap_or((default_x, default_y));
        let mut win = LayeredWindow::new("DesktopCatBed", always_on_top, false, true);
        win.set_cursor(CursorShape::Hand);
        if visible {
            win.show();
        }
        Self {
            win,
            x,
            y,
            visible_enabled: visible,
            hunger: 100.0,
            dragging: false,
            drag_offset: (0, 0),
            press: None,
            last_render: crate::ago(Duration::from_secs(5)),
            needs_redraw: true,
        }
    }

    /// `scale` is Kylie's size, `k` the bed's.
    pub fn dock_position_for(x: i32, y: i32, scale: f32, k: f32) -> (i32, i32) {
        (
            x + 70 - (104.0 * scale).round() as i32,
            y + BED_H - (7.0 * k).round() as i32 - ((FLOOR + PAD) * scale).round() as i32,
        )
    }

    pub fn dock_position(&self, scale: f32) -> (i32, i32) {
        let k = bed_scale(self.x, self.y);
        Self::dock_position_for(self.x, self.y, (scale * k).clamp(0.5, 4.0), k)
    }

    pub fn set_visible(&mut self, show: bool) {
        self.visible_enabled = show;
        self.needs_redraw = true;
        if show {
            self.win.show();
        } else {
            self.win.hide();
        }
    }

    pub fn set_topmost(&mut self, topmost: bool) {
        self.win.set_topmost(topmost);
    }

    pub fn set_hunger(&mut self, hunger: f32) {
        let was_empty = self.hunger < 40.0;
        let now_empty = hunger < 40.0;
        self.hunger = hunger;
        if was_empty != now_empty {
            self.needs_redraw = true;
        }
    }

    pub fn handle_event(&mut self, ev: &WinEvent, actions: &mut Vec<WindowAction>) {
        if ev.hwnd != self.win.id() {
            return;
        }
        match ev.kind {
            WinEventKind::LeftDown { gx, gy, .. } => {
                self.dragging = true;
                self.drag_offset = (gx - self.x, gy - self.y);
                self.press = Some((gx, gy));
                self.win.set_capture(true);
                self.win.set_cursor(CursorShape::ClosedHand);
            }
            WinEventKind::MouseMove { gx, gy, .. } => {
                if self.dragging {
                    if crate::windows::furniture::still_click(self.press, gx, gy) {
                        return;
                    }
                    self.press = None;
                    self.x = gx - self.drag_offset.0;
                    self.y = gy - self.drag_offset.1;
                    self.needs_redraw = true;
                }
            }
            WinEventKind::LeftUp { .. } => {
                if self.dragging {
                    self.dragging = false;
                    self.win.set_capture(false);
                    self.win.set_cursor(CursorShape::Hand);
                    // Only a real drag saves (and fires cushion_moved); a plain click never does.
                    if self.press.take().is_none() {
                        let mon = monitor_for_point(self.x + BED_W / 2, self.y + BED_H / 2);
                        let floor_y = mon.work.1 + mon.work.3 - BED_H - 4;
                        if (self.y - floor_y).abs() < 36 {
                            self.y = floor_y;
                        }
                        self.needs_redraw = true;
                        actions.push(WindowAction::SaveBedPos(self.x, self.y));
                    }
                }
            }
            WinEventKind::LeftDoubleClick { .. } | WinEventKind::RightUp { .. } | WinEventKind::KeyDown { vk: 0x0D | 0x20, .. } => {
                actions.push(WindowAction::ClickedBed);
            }
            _ => {}
        }
    }

    pub fn tick(&mut self) {
        if !self.visible_enabled {
            return;
        }
        if !self.needs_redraw && self.last_render.elapsed() < Duration::from_secs(2) {
            return;
        }
        self.needs_redraw = false;
        self.last_render = Instant::now();
        self.render();
    }

    pub fn render(&mut self) {
        if !self.visible_enabled {
            return;
        }
        let k = bed_scale(self.x, self.y);
        let (x, y) = crate::windows::furniture::grown((self.x, self.y), (BED_W, BED_H), k);
        self.win.present(&picture(self.hunger, k), x, y, 1.0);
    }
}

pub(crate) fn picture(hunger: f32, k: f32) -> Pixmap {
        let mut pm = Pixmap::new((BED_W as f32 * k).round() as u32, (BED_H as f32 * k).round() as u32).unwrap();
        let mut c = Canvas::new(&mut pm);
        c.scale(k, k);

        c.draw_ellipse_center(
            70.0,
            78.0,
            56.0,
            10.0,
            Some(&Brush::Solid(Color::from_rgba8(10, 12, 18, 85))),
            None,
        );

        let rim = Brush::Linear {
            x0: 14.0,
            y0: 42.0,
            x1: 114.0,
            y1: 83.0,
            stops: vec![
                (0.0, Color::from_rgba8(245, 168, 178, 255)),
                (1.0, Color::from_rgba8(212, 120, 138, 255)),
            ],
        };
        c.draw_ellipse_center(
            64.0,
            62.0,
            50.0,
            21.0,
            Some(&rim),
            Some(Pen::round(Color::from_rgba8(68, 41, 47, 235), 1.6)),
        );
        // Stitches along the padded rim.
        for i in 0..22 {
            let a = i as f32 / 22.0 * std::f32::consts::TAU;
            let at = |a: f32| (64.0 + a.cos() * 44.6, 62.0 + a.sin() * 17.6);
            let ((x0, y0), (x1, y1)) = (at(a), at(a + 0.13));
            c.draw_line(x0, y0, x1, y1, Pen::round(Color::from_rgba8(255, 220, 226, 210), 1.3));
        }

        let cush = Brush::Radial {
            cx: 60.0,
            cy: 56.0,
            r: 40.0,
            stops: vec![
                (0.0, Color::from_rgba8(255, 250, 240, 255)),
                (1.0, Color::from_rgba8(240, 224, 206, 255)),
            ],
        };
        c.draw_ellipse_center(64.0, 60.0, 39.0, 14.5, Some(&cush), Some(Pen::round(Color::from_rgba8(178, 104, 118, 200), 1.2)));
        // A paw print pressed into the cushion.
        let paw = Brush::Solid(Color::from_rgba8(232, 170, 160, 150));
        c.draw_ellipse_center(64.0, 63.0, 7.0, 3.6, Some(&paw), None);
        for (x, y) in [(54.5, 59.0), (60.5, 56.6), (67.5, 56.6), (73.5, 59.0)] {
            c.draw_ellipse_center(x, y, 2.9, 1.8, Some(&paw), None);
        }

        let h_col = Brush::Solid(Color::from_rgba8(255, 232, 238, 230));
        c.draw_ellipse_center(62.0, 74.0, 2.6, 2.6, Some(&h_col), None);
        c.draw_ellipse_center(66.0, 74.0, 2.6, 2.6, Some(&h_col), None);

        let bx = 119.0;
        let by = 71.0;
        let bowl = Brush::Linear {
            x0: bx - 13.0,
            y0: by,
            x1: bx + 13.0,
            y1: by + 12.0,
            stops: vec![
                (0.0, Color::from_rgba8(130, 198, 232, 255)),
                (1.0, Color::from_rgba8(82, 146, 186, 255)),
            ],
        };
        c.draw_rounded_rect(
            RectF::new(bx - 13.0, by, 26.0, 12.0),
            5.0,
            5.0,
            Some(&bowl),
            Some(Pen::round(Color::from_rgba8(68, 41, 47, 235), 1.4)),
        );
        c.draw_ellipse_center(
            bx,
            by + 1.0,
            11.0,
            4.0,
            Some(&Brush::Solid(Color::from_rgba8(56, 72, 86, 255))),
            None,
        );

        if hunger >= 40.0 {
            let kib = Brush::Solid(Color::from_rgba8(168, 108, 64, 255));
            for (dx, dy) in [(-4.0, 0.5), (0.0, -0.5), (4.0, 0.5), (-2.0, 1.5), (2.5, 1.5)] {
                c.draw_ellipse_center(bx + dx, by + dy, 2.1, 2.1, Some(&kib), None);
            }
        } else {
            c.draw_line(
                bx - 6.0,
                by + 1.0,
                bx + 6.0,
                by + 1.0,
                Pen::round(Color::from_rgba8(190, 210, 225, 110), 1.0),
            );
        }

        pm
}
