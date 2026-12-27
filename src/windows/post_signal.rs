//! The quiet "new post" signal: a tiny yellow door with an envelope peeking out, standing next
//! to Kylie's bed (that is where the post lives). Never blocks, never moves, never steals focus;
//! a click opens the post. Keyboard users get the same via "✉ Post" in the pet/tray menu.

use tiny_skia::{Color, Pixmap};

use crate::gfx::layered_window::{CursorShape, LayeredWindow, WinEvent, WinEventKind};
use crate::gfx::{Brush, Canvas, Pen, RectF};

const W: i32 = 30;
const H: i32 = 34;

pub struct PostSignal {
    win: LayeredWindow,
    at: Option<(i32, i32)>,
    /// Post is waiting (refreshed every few seconds by the app).
    pub news: bool,
}

impl PostSignal {
    /// `topmost` like the bed it stands beside.
    pub fn new(topmost: bool) -> Self {
        let win = LayeredWindow::new("DesktopCatPost", topmost, false, true);
        win.set_cursor(CursorShape::Hand);
        Self { win, at: None, news: false }
    }

    /// `at`: bottom-left anchor (beside the bed, on its floor line); None hides it.
    pub fn set(&mut self, at: Option<(i32, i32)>) {
        if at == self.at {
            return;
        }
        self.at = at;
        let Some((x, y)) = at else {
            self.win.hide();
            return;
        };
        let k = crate::gfx::layered_window::monitor_for_point(x, y - H).dpi_scale();
        let Some(mut pm) = Pixmap::new((W as f32 * k).round() as u32, (H as f32 * k).round() as u32) else { return };
        let mut c = Canvas::new(&mut pm);
        c.scale(k, k);
        draw(&mut c);
        self.win.present(&pm, x, y - pm.height() as i32, 1.0);
        self.win.show();
    }

    /// True when the door was clicked.
    pub fn win_id(&self) -> isize {
        self.win.id()
    }

    pub fn handle_event(&self, ev: &WinEvent) -> bool {
        self.at.is_some() && ev.hwnd == self.win.id() && matches!(ev.kind, WinEventKind::LeftUp { .. })
    }
}

fn draw(c: &mut Canvas) {
    let rgb = |r, g, b| Color::from_rgba8(r, g, b, 255);
    let outline = Pen::round(Color::from_rgba8(70, 50, 30, 220), 1.2);
    // Yellow door with a round top, a knob and the silver star.
    c.draw_rounded_rect(RectF::new(4.0, 6.0, 18.0, 27.0), 8.0, 8.0, Some(&Brush::Solid(rgb(246, 200, 64))), Some(outline.clone()));
    c.draw_ellipse_center(18.0, 21.0, 1.6, 1.6, Some(&Brush::Solid(rgb(120, 84, 30))), None);
    c.draw_ellipse_center(13.0, 12.0, 2.0, 2.0, Some(&Brush::Solid(rgb(214, 220, 232))), None);
    // Envelope peeking out from under the door.
    c.draw_rounded_rect(RectF::new(12.0, 24.0, 16.0, 10.0), 1.5, 1.5, Some(&Brush::Solid(rgb(252, 248, 238))), Some(outline.clone()));
    c.draw_line(12.5, 24.5, 20.0, 29.5, outline.clone());
    c.draw_line(27.5, 24.5, 20.0, 29.5, outline);
}
