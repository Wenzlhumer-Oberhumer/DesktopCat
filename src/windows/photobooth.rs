use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use chrono::Local;
use rand::Rng;
use tiny_skia::{Color, Pixmap};

use crate::gfx::layered_window::{
    capture_screen_bgra, clipboard_set_pixmap_white, monitor_for_point, LayeredWindow, MonitorRect,
};
use crate::gfx::text::FontStyle;
use crate::gfx::{Brush, Canvas, Pen, RectF};

pub struct PhotoFlashOverlay {
    win: LayeredWindow,
    started_at: Option<Instant>,
    bounds: (i32, i32, i32, i32),
}

impl PhotoFlashOverlay {
    pub fn new() -> Self {
        let win = LayeredWindow::new("DesktopCatPhotoFlash", true, true, true);
        Self {
            win,
            started_at: None,
            bounds: (0, 0, 1920, 1080),
        }
    }

    pub fn trigger(&mut self, crop: (i32, i32, i32, i32)) {
        self.bounds = crop;
        self.started_at = Some(Instant::now());
        self.win.show();
        self.tick();
    }

    pub fn tick(&mut self) {
        let Some(start) = self.started_at else {
            return;
        };
        let elapsed = start.elapsed().as_secs_f32();
        if elapsed >= 0.38 {
            self.started_at = None;
            self.win.hide();
            return;
        }
        let alpha = (0.85 * (1.0 - elapsed / 0.38)).clamp(0.0, 0.85);
        let (x, y, w, h) = self.bounds;
        if let Some(mut pm) = Pixmap::new(w.max(16) as u32, h.max(16) as u32) {
            pm.fill(Color::WHITE);
            self.win.present(&pm, x, y, alpha);
        }
    }
}

pub fn compute_photo_crop(
    pet_x: i32,
    pet_y: i32,
    pet_w: i32,
    pet_h: i32,
    mon: &MonitorRect,
) -> (i32, i32, i32, i32) {
    let (mx, my, mw, mh) = mon.full;
    let target_w = 620.min(mw.max(240));
    let target_h = 460.min(mh.max(200));
    let cx = pet_x + pet_w / 2;
    let cy = pet_y + pet_h / 2 - (pet_h / 8);

    let min_x = mx;
    let max_x = (mx + mw - target_w).max(min_x);
    let min_y = my;
    let max_y = (my + mh - target_h).max(min_y);

    let rx = (cx - target_w / 2).clamp(min_x, max_x);
    let ry = (cy - target_h / 2).clamp(min_y, max_y);
    (rx, ry, target_w, target_h)
}

pub fn compose_polaroid(
    src_pm: &Pixmap,
    caption: &str,
    date_str: &str,
    tilt_deg: f32,
) -> Option<Pixmap> {
    let photo_w = 900.0_f32;
    let aspect = (src_pm.height().max(1) as f32) / (src_pm.width().max(1) as f32);
    let photo_h = (photo_w * aspect).round().clamp(360.0, 900.0);

    let side_pad = 36.0;
    let top_pad = 36.0;
    let bot_pad = 132.0;
    let card_w = photo_w + side_pad * 2.0;
    let card_h = photo_h + top_pad + bot_pad;

    let canvas_margin = 96.0;
    let out_w = (card_w + canvas_margin * 2.0).ceil() as u32;
    let out_h = (card_h + canvas_margin * 2.0).ceil() as u32;
    let mut out = Pixmap::new(out_w, out_h)?;

    let mut c = Canvas::new(&mut out);
    let cx = out_w as f32 * 0.5;
    let cy = out_h as f32 * 0.5;

    c.save();
    c.translate(cx, cy);
    c.rotate_deg(tilt_deg.clamp(-6.0, 6.0));
    c.translate(-card_w * 0.5, -card_h * 0.5);

    for i in (1..=6).rev() {
        let spread = i as f32 * 5.5;
        let alpha = (34 - i * 4).max(6) as u8;
        c.draw_rounded_rect(
            RectF::new(
                -spread * 0.4,
                -spread * 0.25 + i as f32 * 3.0,
                card_w + spread * 0.8,
                card_h + spread * 0.7,
            ),
            6.0,
            6.0,
            Some(&Brush::Solid(Color::from_rgba8(12, 14, 20, alpha))),
            None,
        );
    }

    c.draw_rounded_rect(
        RectF::new(0.0, 0.0, card_w, card_h),
        4.0,
        4.0,
        Some(&Brush::Solid(Color::from_rgba8(252, 250, 245, 255))),
        Some(Pen::round(Color::from_rgba8(224, 218, 206, 255), 1.5)),
    );

    c.draw_pixmap_at(src_pm, side_pad, top_pad, photo_w, photo_h, 1.0);

    c.draw_rect(
        RectF::new(side_pad, top_pad, photo_w, photo_h),
        None,
        Some(Pen::round(Color::from_rgba8(205, 198, 186, 210), 1.5)),
    );

    c.draw_text_baseline(
        FontStyle::Print,
        32.0,
        caption,
        side_pad + 6.0,
        top_pad + photo_h + 62.0,
        Color::from_rgba8(54, 50, 48, 255),
    );
    c.draw_text_baseline(
        FontStyle::Print,
        20.0,
        date_str,
        side_pad + 6.0,
        top_pad + photo_h + 100.0,
        Color::from_rgba8(130, 122, 114, 255),
    );

    c.restore();
    Some(out)
}

pub fn save_polaroid(
    pet_x: i32,
    pet_y: i32,
    pet_w: i32,
    pet_h: i32,
    caption: &str,
    pictures_dir: &Path,
) -> Option<(PathBuf, (i32, i32, i32, i32))> {
    let mon = monitor_for_point(pet_x + pet_w / 2, pet_y + pet_h / 2);
    let crop = compute_photo_crop(pet_x, pet_y, pet_w, pet_h, &mon);
    let cap_pm = capture_screen_bgra(crop.0, crop.1, crop.2, crop.3)?;

    let now = Local::now();
    let date_str = now.format("%d.%m.%Y  %H:%M").to_string();
    let file_name = now.format("Foto_%Y-%m-%d_%H-%M-%S.png").to_string();
    let tilt = rand::thread_rng().gen_range(-4.0_f32..=4.0_f32);

    let polaroid = compose_polaroid(&cap_pm, caption, &date_str, tilt)?;

    let _ = std::fs::create_dir_all(pictures_dir);
    let out_path = pictures_dir.join(file_name);
    polaroid.save_png(&out_path).ok()?;
    let _ = clipboard_set_pixmap_white(&polaroid);
    let _ = Duration::from_millis(1);
    Some((out_path, crop))
}
