use chrono::Datelike;
use std::collections::HashSet;
use std::f32::consts::PI;
use tiny_skia::{Color, Transform};

use crate::accessories::{
    allowed_accessories, BACK_SLOT_PRIORITY, BODY_SLOT_PRIORITY, EYES_SLOT_PRIORITY,
    HEAD_SLOT_PRIORITY, HELD_SLOT_PRIORITY, NECK_SLOT_PRIORITY, TAIL_SLOT_PRIORITY,
};
use crate::gfx::text::FontStyle;
use crate::gfx::{hex, rgba, Brush, Canvas, CurvePath, RectF};
use crate::sprites::chars_fantasy::spooky_float;
use crate::sprites::effects::{heart_path, pen, star_path};
use crate::sprites::{get_character_info, Anchors, Pose, FLOOR};

fn draw_acc_cloud(c: &mut Canvas<'_>, pose: &Pose, layer: &str) {
    let t = pose.t;
    let bob = (t * 3.5).sin() * 3.0;
    let cy = 138.0 + bob;
    let cx = 80.0 + pose.dx * 0.3;

    c.save();
    if layer == "under" || layer == "all" {
        c.draw_ellipse(
            RectF::new(cx - 54.0, cy + 2.0, 108.0, 22.0),
            Some(&Brush::Solid(hex("#B8D0EE"))),
            None,
        );
        let puffs = [
            RectF::new(cx - 58.0, cy - 22.0, 38.0, 30.0),
            RectF::new(cx - 44.0, cy - 32.0, 42.0, 36.0),
            RectF::new(cx - 24.0, cy - 38.0, 48.0, 40.0),
            RectF::new(cx + 2.0, cy - 32.0, 42.0, 36.0),
            RectF::new(cx + 20.0, cy - 22.0, 38.0, 30.0),
            RectF::new(cx - 50.0, cy - 8.0, 100.0, 26.0),
        ];
        // Outer contour without interior seams: stroke first, then fill white
        let op = pen(hex("#A8C5E8"), 2.2);
        for r in puffs {
            c.draw_ellipse(r, None, Some(op));
        }
        for r in puffs {
            c.draw_ellipse(r, Some(&Brush::Solid(Color::WHITE)), None);
        }
    }

    if layer == "over" || layer == "all" {
        let front = [
            RectF::new(cx - 46.0, cy - 4.0, 38.0, 22.0),
            RectF::new(cx + 8.0, cy - 4.0, 38.0, 22.0),
            RectF::new(cx - 30.0, cy - 6.0, 60.0, 26.0),
        ];
        let op = pen(hex("#A8C5E8"), 2.2);
        for r in front {
            c.draw_ellipse(r, None, Some(op));
        }
        for r in front {
            c.draw_ellipse(r, Some(&Brush::Solid(Color::WHITE)), None);
        }

        c.draw_ellipse_center(cx - 8.5, cy + 3.0, 2.0, 2.7, Some(&Brush::Solid(hex("#242A36"))), None);
        c.draw_ellipse_center(cx + 8.5, cy + 3.0, 2.0, 2.7, Some(&Brush::Solid(hex("#242A36"))), None);
        c.draw_ellipse_center(cx - 9.2, cy + 2.2, 0.8, 0.8, Some(&Brush::Solid(Color::WHITE)), None);
        c.draw_ellipse_center(cx + 7.8, cy + 2.2, 0.8, 0.8, Some(&Brush::Solid(Color::WHITE)), None);
        let bl = Brush::Solid(rgba(255, 143, 177, 180));
        c.draw_ellipse_center(cx - 15.5, cy + 5.5, 3.5, 2.2, Some(&bl), None);
        c.draw_ellipse_center(cx + 15.5, cy + 5.5, 3.5, 2.2, Some(&bl), None);
        c.draw_arc_qt(
            RectF::new(cx - 5.0, cy + 2.5, 10.0, 6.5),
            200 * 16,
            140 * 16,
            pen(hex("#242A36"), 1.8),
        );
    }
    c.restore();
}

fn draw_acc_hacker_glasses(c: &mut Canvas<'_>, pose: &Pose, a: &Anchors) {
    let (ex, ey) = a.eyes;
    let dx = a.eye_dx;
    let gs = a.glass_s;
    let (gw, gh) = (24.0 * gs, 14.0 * gs);
    let t = pose.t;

    c.save();
    for s in [-1.0f32, 1.0] {
        let gx = ex + s * dx;
        let rect = RectF::new(gx - gw / 2.0, ey - gh / 2.0, gw, gh);
        c.draw_rounded_rect(
            rect.adjusted(-2.0, -2.0, 2.0, 2.0),
            3.0,
            3.0,
            Some(&Brush::Solid(rgba(57, 255, 20, 60))),
            None,
        );
        c.draw_rounded_rect(
            rect,
            2.0,
            2.0,
            Some(&Brush::Solid(hex("#071209"))),
            Some(pen(hex("#0D1A10"), 2.2)),
        );
        let grad = Brush::Linear {
            x0: gx,
            y0: ey - gh / 2.0,
            x1: gx,
            y1: ey + gh / 2.0,
            stops: vec![(0.0, hex("#145A18")), (1.0, hex("#39FF14"))],
        };
        c.draw_rounded_rect(rect.adjusted(2.0, 2.0, -2.0, -2.0), 1.5, 1.5, Some(&grad), None);
        c.draw_line(
            gx - gw / 2.0 + 4.0,
            ey - gh / 2.0 + 3.0,
            gx + gw / 2.0 - 4.0,
            ey - gh / 2.0 + 3.0,
            pen(rgba(255, 255, 255, 180), 1.2),
        );
    }

    let fp = pen(hex("#0D1A10"), 2.2);
    c.draw_line(ex - dx + gw / 2.0, ey - 2.0, ex + dx - gw / 2.0, ey - 2.0, fp);
    c.draw_line(ex - dx - gw / 2.0, ey - 2.0, ex - dx - gw / 2.0 - 12.0 * gs, ey - 5.0, fp);
    c.draw_line(ex + dx + gw / 2.0, ey - 2.0, ex + dx + gw / 2.0 + 12.0 * gs, ey - 5.0, fp);

    let symbols = ["01", "</>", "10", "{ }", "0"];
    for (i, sym) in symbols.iter().enumerate() {
        let age = (t * 0.7 + i as f32 * 0.22) % 1.0;
        let px = ex + (i as f32 - 2.0) * 16.0 + (t * 3.0 + i as f32).sin() * 3.0;
        let py = ey - 10.0 - age * 30.0;
        let alpha = (240.0 * (PI * age).sin()).clamp(0.0, 255.0) as u8;
        c.draw_text_upright(
            FontStyle::Bold,
            10.5,
            RectF::new(px - 16.0, py - 11.0, 32.0, 14.0),
            sym,
            rgba(57, 255, 20, alpha),
        );
    }
    c.restore();
}

fn draw_acc_sunglasses(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (ex, ey) = a.eyes;
    let dx = a.eye_dx;
    let gs = a.glass_s;
    let (gw, gh) = (26.0 * gs, 17.0 * gs);

    c.save();
    for s in [-1.0f32, 1.0] {
        let gx = ex + s * dx;
        let grad = Brush::Linear {
            x0: gx,
            y0: ey - gh / 2.0,
            x1: gx,
            y1: ey + gh / 2.0,
            stops: vec![(0.0, hex("#1A1C23")), (1.0, hex("#363B48"))],
        };
        c.draw_polygon(
            &[
                (gx - gw / 2.0, ey - gh / 2.0),
                (gx + gw / 2.0, ey - gh / 2.0),
                (gx + gw / 2.0 - 2.0, ey + gh / 2.0),
                (gx - gw / 2.0 + 2.0, ey + gh / 2.0),
            ],
            Some(&grad),
            Some(pen(hex("#0F1014"), 2.4)),
        );
        c.draw_line(
            gx - gw / 2.0 + 5.0,
            ey - 2.0,
            gx + gw / 2.0 - 5.0,
            ey - 2.0,
            pen(rgba(255, 255, 255, 140), 1.6),
        );
    }
    let gp = pen(hex("#FFD24D"), 2.4);
    c.draw_line(ex - dx + gw / 2.0, ey - gh / 2.0 + 2.0, ex + dx - gw / 2.0, ey - gh / 2.0 + 2.0, gp);
    c.draw_line(ex - dx - gw / 2.0, ey - gh / 2.0 + 2.0, ex - dx - gw / 2.0 - 12.0 * gs, ey - gh / 2.0 - 1.0, gp);
    c.draw_line(ex + dx + gw / 2.0, ey - gh / 2.0 + 2.0, ex + dx + gw / 2.0 + 12.0 * gs, ey - gh / 2.0 - 1.0, gp);
    c.restore();
}

fn draw_acc_new_year(c: &mut Canvas<'_>, pose: &Pose, a: &Anchors) {
    let (ex, ey) = a.eyes;
    let dx = a.eye_dx;
    let t = pose.t;
    c.save();
    let year = format!("{:04}", chrono::Local::now().year());
    let (left, right) = if c.is_flipped() {
        (&year[2..], &year[..2])
    } else {
        (&year[..2], &year[2..])
    };
    c.draw_text_upright(
        FontStyle::Black,
        14.5,
        RectF::new(ex - dx - 16.0, ey - 12.0, 32.0, 24.0),
        left,
        hex("#9A6E00"),
    );
    c.draw_text_upright(
        FontStyle::Black,
        14.5,
        RectF::new(ex + dx - 16.0, ey - 12.0, 32.0, 24.0),
        right,
        hex("#9A6E00"),
    );
    c.draw_line(ex - dx + 14.0, ey - 2.0, ex + dx - 14.0, ey - 2.0, pen(hex("#FFD700"), 3.0));
    let ph = (t * 2.0) % 1.0;
    c.draw_path(
        &star_path(ex - dx - 12.0, ey - 10.0, 4.0 * (ph * PI).sin()),
        Some(&Brush::Solid(hex("#FFF4A3"))),
        Some(pen(Color::WHITE, 1.0)),
    );
    c.draw_path(
        &star_path(ex + dx + 12.0, ey - 10.0, 4.0 * (ph * PI).cos()),
        Some(&Brush::Solid(hex("#FFF4A3"))),
        Some(pen(Color::WHITE, 1.0)),
    );
    c.restore();
}

fn draw_acc_party_hat(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (hx, hy) = a.head_top;
    let (w, h) = (26.0, 36.0);
    c.save();
    let mut cone = CurvePath::new();
    cone.add_polygon(&[(hx - w / 2.0, hy), (hx, hy - h), (hx + w / 2.0, hy)], true);
    c.draw_path(&cone, Some(&Brush::Solid(hex("#FF5252"))), Some(pen(hex("#8E1A34"), 2.2)));

    c.save();
    c.set_clip_path(&cone);
    for (i, col_hex) in ["#FFD93D", "#4D96FF", "#6BCB77", "#FF6B6B"].iter().enumerate() {
        let sy = hy - 6.0 - i as f32 * 8.0;
        c.draw_rect(RectF::new(hx - w, sy, w * 2.0, 4.5), Some(&Brush::Solid(hex(col_hex))), None);
    }
    c.restore();

    c.draw_path(&cone, None, Some(pen(hex("#8E1A34"), 2.0)));
    c.draw_ellipse_center(hx, hy - h, 5.0, 5.0, Some(&Brush::Solid(hex("#FFEAA7"))), Some(pen(hex("#C79500"), 1.6)));
    c.restore();
}

fn draw_acc_nightcap(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (hx, hy) = a.head_top;
    c.save();
    let mut cap = CurvePath::from_point(hx - 14.0, hy);
    cap.cubic_to(hx - 12.0, hy - 26.0, hx + 8.0, hy - 32.0, hx + 28.0, hy - 16.0);
    cap.cubic_to(hx + 36.0, hy - 6.0, hx + 30.0, hy + 4.0, hx + 26.0, hy + 8.0);
    cap.cubic_to(hx + 18.0, hy - 6.0, hx + 6.0, hy - 18.0, hx + 14.0, hy);
    cap.close();
    c.draw_path(&cap, Some(&Brush::Solid(hex("#3A539B"))), Some(pen(hex("#1B2A4A"), 2.2)));
    c.draw_ellipse_center(hx + 2.0, hy - 16.0, 2.2, 2.2, Some(&Brush::Solid(hex("#FFD32A"))), None);
    c.draw_ellipse_center(hx + 16.0, hy - 18.0, 1.8, 1.8, Some(&Brush::Solid(hex("#FFD32A"))), None);
    c.draw_ellipse_center(hx + 26.0, hy + 8.0, 5.5, 5.5, Some(&Brush::Solid(Color::WHITE)), Some(pen(hex("#B8C6DC"), 1.6)));
    c.draw_rounded_rect(RectF::new(hx - 16.0, hy - 4.0, 32.0, 8.0), 4.0, 4.0, Some(&Brush::Solid(Color::WHITE)), Some(pen(hex("#9BA8BA"), 2.0)));
    c.restore();
}

fn draw_acc_pumpkin_hat(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (hx, hy) = a.head_top;
    c.save();
    let op = pen(hex("#6E2C00"), 2.0);
    c.draw_ellipse(RectF::new(hx - 15.0, hy - 18.0, 30.0, 20.0), Some(&Brush::Solid(hex("#E67E22"))), Some(op));
    c.draw_ellipse(RectF::new(hx - 11.0, hy - 18.0, 22.0, 20.0), Some(&Brush::Solid(hex("#D35400"))), Some(op));
    c.draw_ellipse(RectF::new(hx - 6.0, hy - 18.0, 12.0, 20.0), Some(&Brush::Solid(hex("#E67E22"))), Some(op));
    c.draw_rect(RectF::new(hx - 2.0, hy - 23.0, 4.0, 6.0), Some(&Brush::Solid(hex("#27AE60"))), Some(pen(hex("#1E8449"), 1.8)));
    c.draw_ellipse(RectF::new(hx + 2.0, hy - 23.0, 5.0, 3.0), Some(&Brush::Solid(hex("#27AE60"))), Some(pen(hex("#1E8449"), 1.8)));
    let face = Brush::Solid(hex("#3E1F07"));
    c.draw_polygon(&[(hx - 6.0, hy - 10.0), (hx - 3.0, hy - 10.0), (hx - 4.5, hy - 13.0)], Some(&face), None);
    c.draw_polygon(&[(hx + 3.0, hy - 10.0), (hx + 6.0, hy - 10.0), (hx + 4.5, hy - 13.0)], Some(&face), None);
    c.draw_polygon(&[(hx - 4.0, hy - 6.0), (hx + 4.0, hy - 6.0), (hx, hy - 3.0)], Some(&face), None);
    c.restore();
}

fn draw_acc_santa_hat(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (hx, hy) = a.head_top;
    c.save();
    let mut hat = CurvePath::from_point(hx - 14.0, hy);
    hat.cubic_to(hx - 10.0, hy - 28.0, hx + 10.0, hy - 30.0, hx + 26.0, hy - 14.0);
    hat.cubic_to(hx + 32.0, hy - 6.0, hx + 28.0, hy + 2.0, hx + 24.0, hy + 6.0);
    hat.cubic_to(hx + 16.0, hy - 8.0, hx + 6.0, hy - 16.0, hx + 14.0, hy);
    hat.close();
    c.draw_path(&hat, Some(&Brush::Solid(hex("#C0392B"))), Some(pen(hex("#781E1E"), 2.2)));
    c.draw_ellipse_center(hx + 24.0, hy + 6.0, 5.5, 5.5, Some(&Brush::Solid(Color::WHITE)), Some(pen(hex("#BDC3C7"), 1.8)));
    c.draw_rounded_rect(RectF::new(hx - 16.0, hy - 4.0, 32.0, 9.0), 4.5, 4.5, Some(&Brush::Solid(Color::WHITE)), Some(pen(hex("#BDC3C7"), 2.0)));
    c.restore();
}

fn draw_acc_beanie(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (hx, hy) = a.head_top;
    c.save();
    c.draw_ellipse(RectF::new(hx - 15.0, hy - 20.0, 30.0, 24.0), Some(&Brush::Solid(hex("#1ABC9C"))), Some(pen(hex("#166557"), 2.2)));
    c.draw_ellipse_center(hx, hy - 20.0, 5.2, 5.2, Some(&Brush::Solid(hex("#A3E4D7"))), Some(pen(hex("#0E6251"), 1.8)));
    let op = pen(hex("#166557"), 2.0);
    c.draw_rounded_rect(RectF::new(hx - 17.0, hy - 6.0, 34.0, 10.0), 3.5, 3.5, Some(&Brush::Solid(hex("#16A085"))), Some(op));
    for ox in [-10.0f32, -5.0, 0.0, 5.0, 10.0] {
        c.draw_line(hx + ox, hy - 5.0, hx + ox, hy + 3.0, op);
    }
    c.restore();
}

fn draw_acc_crown(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (hx, hy) = a.head_top;
    c.save();
    let grad = Brush::Linear {
        x0: hx,
        y0: hy - 20.0,
        x1: hx,
        y1: hy,
        stops: vec![(0.0, hex("#FFE066")), (1.0, hex("#F39C12"))],
    };
    c.draw_polygon(
        &[
            (hx - 15.0, hy),
            (hx - 17.0, hy - 16.0),
            (hx - 8.0, hy - 8.0),
            (hx, hy - 20.0),
            (hx + 8.0, hy - 8.0),
            (hx + 17.0, hy - 16.0),
            (hx + 15.0, hy),
        ],
        Some(&grad),
        Some(pen(hex("#8E5A00"), 2.0)),
    );
    c.draw_ellipse_center(hx, hy - 9.0, 2.8, 2.8, Some(&Brush::Solid(hex("#E74C3C"))), None);
    c.draw_ellipse_center(hx - 10.0, hy - 5.0, 2.2, 2.2, Some(&Brush::Solid(hex("#2ECC71"))), None);
    c.draw_ellipse_center(hx + 10.0, hy - 5.0, 2.2, 2.2, Some(&Brush::Solid(hex("#2ECC71"))), None);
    c.restore();
}

fn draw_acc_scarf(c: &mut Canvas<'_>, pose: &Pose, a: &Anchors) {
    let (nx, ny) = a.neck;
    let sway = (pose.t * 3.5).sin() * 3.0;
    c.save();
    let op = pen(hex("#781E1E"), 2.2);
    let fill = Brush::Solid(hex("#C0392B"));
    let mut band = CurvePath::from_point(nx - 22.0, ny - 6.0);
    band.quad_to(nx, ny + 8.0, nx + 22.0, ny - 6.0);
    band.quad_to(nx, ny + 16.0, nx - 22.0, ny - 6.0);
    c.draw_path(&band, Some(&fill), Some(op));

    let mut tail = CurvePath::from_point(nx + 8.0, ny + 4.0);
    tail.quad_to(nx + 16.0, ny + 14.0, nx + 14.0 + sway, ny + 26.0);
    tail.line_to(nx + 22.0 + sway, ny + 25.0);
    tail.quad_to(nx + 22.0, ny + 12.0, nx + 14.0, ny + 2.0);
    tail.close();
    c.draw_path(&tail, Some(&fill), Some(op));
    let fp = pen(hex("#E74C3C"), 1.8);
    for fx in [-2.0f32, 2.0, 6.0] {
        c.draw_line(nx + 16.0 + fx + sway, ny + 25.0, nx + 17.0 + fx + sway, ny + 29.0, fp);
    }
    c.restore();
}

fn draw_acc_bandana(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (nx, ny) = a.neck;
    c.save();
    c.draw_polygon(
        &[(nx - 20.0, ny - 4.0), (nx + 20.0, ny - 4.0), (nx, ny + 14.0)],
        Some(&Brush::Solid(hex("#E74C3C"))),
        Some(pen(hex("#801515"), 2.0)),
    );
    let dot = Brush::Solid(Color::WHITE);
    c.draw_ellipse_center(nx, ny + 2.0, 1.6, 1.6, Some(&dot), None);
    c.draw_ellipse_center(nx - 8.0, ny + 1.0, 1.4, 1.4, Some(&dot), None);
    c.draw_ellipse_center(nx + 8.0, ny + 1.0, 1.4, 1.4, Some(&dot), None);
    c.draw_ellipse_center(nx, ny + 7.0, 1.4, 1.4, Some(&dot), None);
    c.restore();
}

fn draw_acc_bow(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (nx, ny) = a.neck;
    c.save();
    let op = pen(hex("#9E2A5B"), 2.0);
    let fill = Brush::Solid(hex("#FF6B8B"));
    for s in [-1.0f32, 1.0] {
        let mut lp = CurvePath::from_point(nx, ny);
        lp.cubic_to(nx + s * 14.0, ny - 10.0, nx + s * 18.0, ny + 6.0, nx, ny);
        c.draw_path(&lp, Some(&fill), Some(op));
    }
    c.draw_line(nx - 1.0, ny + 2.0, nx - 6.0, ny + 12.0, op);
    c.draw_line(nx + 1.0, ny + 2.0, nx + 6.0, ny + 12.0, op);
    c.draw_ellipse_center(nx, ny, 3.4, 3.4, Some(&Brush::Solid(hex("#FF477E"))), None);
    c.restore();
}

fn draw_acc_umbrella(c: &mut Canvas<'_>, pose: &Pose, a: &Anchors) {
    let (px, py) = a.paw_r;
    let t = pose.t;
    c.save();
    let sp = pen(hex("#57606F"), 2.2);
    c.draw_arc_qt(RectF::new(px - 3.0, py - 2.0, 6.0, 8.0), 0, 180 * 16, sp);
    let (tx, ty) = (px + 15.0, py - 44.0);
    c.draw_line(px, py, tx, ty, sp);
    c.draw_line(tx, ty, tx + 1.0, ty - 6.0, sp);

    let mut canopy = CurvePath::from_point(tx - 22.0, ty + 12.0);
    canopy.cubic_to(tx - 18.0, ty - 12.0, tx + 18.0, ty - 12.0, tx + 22.0, ty + 12.0);
    canopy.quad_to(tx + 11.0, ty + 8.0, tx, ty + 11.0);
    canopy.quad_to(tx - 11.0, ty + 8.0, tx - 22.0, ty + 12.0);
    canopy.close();
    c.draw_path(&canopy, Some(&Brush::Solid(hex("#FFDA79"))), Some(pen(hex("#D98000"), 2.2)));

    let drop = Brush::Solid(hex("#70A1FF"));
    for i in 0..3 {
        let age = (t * 2.2 + i as f32 * 0.35) % 1.0;
        let dx = tx - 24.0 + i as f32 * 18.0;
        let dy = ty - 20.0 + age * 55.0;
        c.draw_ellipse(RectF::new(dx, dy, 2.0, 3.5), Some(&drop), None);
    }
    c.restore();
}

fn draw_acc_fan(c: &mut Canvas<'_>, pose: &Pose, a: &Anchors) {
    let (px, py) = a.paw_r;
    let flap = (pose.t * 8.0).sin() * 6.0;
    c.save();
    c.translate(px, py);
    c.rotate_deg(15.0 + flap);
    let mut fp = CurvePath::from_point(0.0, 0.0);
    fp.line_to(-18.0, -26.0);
    fp.arc_to_qt(RectF::new(-28.0, -48.0, 56.0, 36.0), 140.0, -100.0, true);
    fp.close();
    c.draw_path(&fp, Some(&Brush::Solid(hex("#FFB8B8"))), Some(pen(hex("#B33939"), 2.0)));
    let rp = pen(hex("#803030"), 1.4);
    for ang_deg in [-35.0f32, -15.0, 5.0, 25.0] {
        let rad = (ang_deg - 90.0).to_radians();
        c.draw_line(0.0, 0.0, rad.cos() * 26.0, rad.sin() * 26.0, rp);
    }
    c.restore();
}

fn draw_acc_knitted_cardigan(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (x, y) = a.neck;
    let hem = (y + 33.0).min(FLOOR - 4.0);
    let mut coat = CurvePath::from_point(x - 21.0, y - 2.0);
    coat.line_to(x - 27.0, y + 12.0);
    coat.line_to(x - 19.0, y + 17.0);
    coat.line_to(x - 19.0, hem);
    coat.quad_to(x, hem + 4.0, x + 19.0, hem);
    coat.line_to(x + 19.0, y + 17.0);
    coat.line_to(x + 27.0, y + 12.0);
    coat.line_to(x + 21.0, y - 2.0);
    coat.line_to(x + 10.0, y - 5.0);
    coat.line_to(x, y + 8.0);
    coat.line_to(x - 10.0, y - 5.0);
    coat.close();
    c.draw_path(&coat, Some(&Brush::Solid(hex("#91AA8F"))), Some(pen(hex("#4E6658"), 1.8)));

    let rib = pen(hex("#E8E2C8"), 2.8);
    c.draw_line(x - 10.0, y - 5.0, x, y + 8.0, rib);
    c.draw_line(x + 10.0, y - 5.0, x, y + 8.0, rib);
    c.draw_line(x, y + 8.0, x, hem, rib);
    c.draw_line(x - 17.0, hem - 2.0, x + 17.0, hem - 2.0, rib);

    let st = pen(hex("#B6C7AA"), 1.0);
    for col in [-13.0f32, -7.0, 7.0, 13.0] {
        let mut row = (y + 13.0) as i32;
        while row < (hem - 4.0) as i32 {
            let rf = row as f32;
            c.draw_line(x + col - 2.0, rf - 2.0, x + col, rf, st);
            c.draw_line(x + col, rf, x + col + 2.0, rf - 2.0, st);
            row += 6;
        }
    }
    for by in [y + 14.0, y + 23.0] {
        if by < hem - 3.0 {
            c.draw_ellipse_center(x, by, 1.8, 1.8, Some(&Brush::Solid(hex("#C49B65"))), Some(pen(hex("#79583B"), 0.8)));
        }
    }
}

fn draw_acc_earmuffs(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (x, y) = a.eyes;
    let top = a.head_top.1;
    let spread = a.eye_dx + 9.0;
    let mut band = CurvePath::from_point(x - spread, y - 2.0);
    band.cubic_to(x - spread - 3.0, top - 9.0, x + spread + 3.0, top - 9.0, x + spread, y - 2.0);
    c.draw_path(&band, None, Some(pen(hex("#9A647E"), 4.5)));
    for side in [-1.0f32, 1.0] {
        c.draw_ellipse_center(
            x + side * spread,
            y - 1.0,
            7.0,
            10.0,
            Some(&Brush::Solid(hex("#E6B7C9"))),
            Some(pen(hex("#9A647E"), 1.6)),
        );
        c.draw_arc_qt(
            RectF::new(x + side * spread - 4.0, y - 7.0, 8.0, 12.0),
            70 * 16,
            160 * 16,
            pen(hex("#FBE3EB"), 1.3),
        );
    }
}

fn draw_acc_cozy_scarf(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (x, y) = a.neck;
    let op = pen(hex("#77678F"), 1.6);
    let lav = Brush::Solid(hex("#BCA9D4"));
    c.draw_rounded_rect(RectF::new(x + 6.0, y + 2.0, 13.0, 28.0), 3.0, 3.0, Some(&lav), Some(op));
    let sp = pen(hex("#F8EAD9"), 2.8);
    for sy in [y + 12.0, y + 23.0] {
        c.draw_line(x + 8.0, sy, x + 17.0, sy, sp);
    }
    for fx in [x + 8.0, x + 12.0, x + 16.0] {
        c.draw_line(fx, y + 29.0, fx, y + 34.0, op);
    }
    c.draw_rounded_rect(RectF::new(x - 23.0, y - 5.0, 46.0, 12.0), 5.0, 5.0, Some(&lav), Some(op));
    c.draw_line(x - 17.0, y - 1.0, x + 17.0, y - 1.0, pen(hex("#E4D4ED"), 1.3));
}

fn draw_acc_flower_crown(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (hx, hy) = a.head_top;
    let w = a.crown_w;
    let mut band = CurvePath::from_point(hx - w, hy + 9.0);
    band.quad_to(hx, hy - 10.0, hx + w, hy + 9.0);
    c.draw_path(&band, None, Some(pen(hex("#3F7D4E"), 5.6)));
    c.draw_path(&band, None, Some(pen(hex("#74C77F"), 3.2)));
    let cols = ["#FF8FB1", "#FFFFFF", "#FFD93D", "#B79CFF", "#FF8FB1"];
    for (i, col_hex) in cols.iter().enumerate() {
        let (px, py) = band.point_at_percent(0.08 + i as f32 * 0.21);
        let op = pen(hex("#8A4B6B"), 1.0);
        let fill = Brush::Solid(hex(col_hex));
        for k in 0..5 {
            let ang = k as f32 * 2.0 * PI / 5.0 - PI / 2.0;
            c.draw_ellipse_center(px + ang.cos() * 3.1, py + ang.sin() * 3.1, 2.3, 2.3, Some(&fill), Some(op));
        }
        let center_col = if i != 2 { hex("#FFB020") } else { hex("#E67E22") };
        c.draw_ellipse_center(px, py, 1.9, 1.9, Some(&Brush::Solid(center_col)), None);
    }
}

fn draw_note(c: &mut Canvas<'_>, x: f32, y: f32, col: Color, s: f32) {
    c.draw_ellipse_center(x, y, 2.6 * s, 2.0 * s, Some(&Brush::Solid(col)), None);
    let p = pen(col, 1.4 * s);
    c.draw_line(x + 2.3 * s, y, x + 2.3 * s, y - 8.0 * s, p);
    c.draw_line(x + 2.3 * s, y - 8.0 * s, x + 6.0 * s, y - 5.5 * s, p);
}

fn draw_acc_headphones(c: &mut Canvas<'_>, pose: &Pose, a: &Anchors) {
    let (ex, ey) = a.eyes;
    let top = a.head_top.1;
    let spread = a.muff_dx.unwrap_or(a.eye_dx + 9.0);
    let cy = a.muff_y.unwrap_or(ey - 2.0);
    let t = pose.t;
    let mut band = CurvePath::from_point(ex - spread, cy - 2.0);
    band.cubic_to(ex - spread - 2.0, top - 9.0, ex + spread + 2.0, top - 9.0, ex + spread, cy - 2.0);
    c.draw_path(&band, None, Some(pen(hex("#2F3A4A"), 5.2)));
    c.draw_path(&band, None, Some(pen(hex("#5B6B82"), 2.4)));
    for side in [-1.0f32, 1.0] {
        let r = RectF::new(ex + side * spread - 5.5, cy - 9.0, 11.0, 17.0);
        c.draw_rounded_rect(r, 5.0, 5.0, Some(&Brush::Solid(hex("#7FE0C3"))), Some(pen(hex("#2F3A4A"), 1.8)));
        let (rcx, rcy) = r.center();
        c.draw_ellipse_center(rcx, rcy, 2.6, 4.2, Some(&Brush::Solid(hex("#B6F2DF"))), None);
    }
    for i in 0..2 {
        let age = (t * 0.6 + i as f32 * 0.5) % 1.0;
        let al = (230.0 * (PI * age).sin()).clamp(0.0, 255.0) as u8;
        let sgn = if i == 1 { 1.0 } else { -1.0 };
        draw_note(
            c,
            ex + (spread - 2.0 + age * 5.0) * sgn + (t * 3.0 + i as f32).sin() * 1.5,
            top - 4.0 - age * 12.0,
            rgba(255, 143, 177, al),
            0.9,
        );
    }
}

fn draw_acc_tail_bow(c: &mut Canvas<'_>, pose: &Pose, a: &Anchors) {
    let Some(ref path) = pose.tail_path else { return };
    let (px, py) = path.point_at_percent(a.tail_bow_at);
    c.translate(px, py);
    c.scale(1.4, 1.4);
    let op = pen(hex("#9E2A5B"), 1.6);
    let fill = Brush::Solid(hex("#FF6B8B"));
    for s in [-1.0f32, 1.0] {
        let mut lp = CurvePath::from_point(0.0, 0.0);
        lp.cubic_to(s * 9.0, -8.0, s * 12.0, 5.0, 0.0, 0.0);
        c.draw_path(&lp, Some(&fill), Some(op));
    }
    c.draw_ellipse_center(0.0, 0.0, 2.6, 2.6, Some(&Brush::Solid(hex("#FF477E"))), None);
}

fn draw_acc_bell_collar(c: &mut Canvas<'_>, pose: &Pose, a: &Anchors) {
    let (nx, ny) = a.neck;
    let w = a.neck_w;
    let t = pose.t;
    let mut band = CurvePath::from_point(nx - w, ny - 7.0);
    band.quad_to(nx, ny + 12.0, nx + w, ny - 7.0);
    c.draw_path(&band, None, Some(pen(hex("#8E2740"), 6.4)));
    c.draw_path(&band, None, Some(pen(hex("#E8546F"), 4.0)));
    c.save();
    c.translate(nx, ny + 5.5);
    c.rotate_deg((t * 6.0 + pose.bell * 4.0).sin() * 9.0);
    c.draw_ellipse_center(0.0, 4.5, 5.4, 5.4, Some(&Brush::Solid(hex("#FFD24D"))), Some(pen(hex("#A66F00"), 1.4)));
    c.draw_line(-4.5, 3.4, 4.5, 3.4, pen(hex("#A66F00"), 1.2));
    c.draw_ellipse_center(0.0, 7.4, 1.3, 1.3, Some(&Brush::Solid(hex("#7A4E00"))), None);
    c.restore();
}

fn draw_acc_mini_backpack_back(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (bx, by) = a.back;
    let op = pen(hex("#7A4A22"), 2.0);
    c.draw_rounded_rect(RectF::new(bx - 17.0, by - 17.0, 24.0, 32.0), 8.0, 8.0, Some(&Brush::Solid(hex("#E39A4E"))), Some(op));
    c.draw_rounded_rect(RectF::new(bx - 14.0, by - 3.0, 15.0, 13.0), 4.0, 4.0, Some(&Brush::Solid(hex("#F2B877"))), Some(op));
    c.draw_line(bx - 11.0, by + 1.0, bx - 3.0, by + 1.0, pen(hex("#7A4A22"), 1.6));
}

fn draw_acc_mini_backpack(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (nx, ny) = a.neck;
    let (bx, by) = a.back;
    let mut strap = CurvePath::from_point(nx - 14.0, ny - 5.0);
    strap.quad_to(nx - 22.0, ny + 6.0, bx + 3.0, by - 4.0);
    c.draw_path(&strap, None, Some(pen(hex("#7A4A22"), 5.0)));
    c.draw_path(&strap, None, Some(pen(hex("#F2B877"), 2.6)));
}

fn draw_acc_strawberry_hat(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (hx, hy) = a.head_top;
    let mut berry = CurvePath::from_point(hx - 16.0, hy + 3.0);
    berry.cubic_to(hx - 19.0, hy - 14.0, hx - 8.0, hy - 22.0, hx, hy - 22.0);
    berry.cubic_to(hx + 8.0, hy - 22.0, hx + 19.0, hy - 14.0, hx + 16.0, hy + 3.0);
    berry.quad_to(hx, hy + 8.0, hx - 16.0, hy + 3.0);
    c.draw_path(&berry, Some(&Brush::Solid(hex("#F0475B"))), Some(pen(hex("#9C1C2E"), 2.2)));
    let seed = Brush::Solid(hex("#FFE7A3"));
    for (sx, sy) in [(-8.0f32, -6.0f32), (0.0, -12.0), (8.0, -6.0), (-4.0, 0.0), (5.0, 0.0), (-11.0, 0.0), (11.0, 0.0)] {
        c.draw_ellipse_center(hx + sx, hy + sy, 1.1, 1.6, Some(&seed), None);
    }
    let lp = pen(hex("#2E7D45"), 1.6);
    let lf = Brush::Solid(hex("#4FB86A"));
    for ang in [-60.0f32, -25.0, 25.0, 60.0] {
        c.save();
        c.translate(hx, hy - 21.0);
        c.rotate_deg(ang);
        let mut leaf = CurvePath::from_point(0.0, 0.0);
        leaf.quad_to(-4.5, -5.5, 0.0, -9.0);
        leaf.quad_to(4.5, -5.5, 0.0, 0.0);
        c.draw_path(&leaf, Some(&lf), Some(lp));
        c.restore();
    }
}

fn draw_acc_heart_glasses(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (ex, ey) = a.eyes;
    let dx = a.eye_dx;
    let gs = a.glass_s;
    let op = pen(hex("#B0305F"), 1.8);
    let fill = Brush::Solid(hex("#FF6B94"));
    for s in [-1.0f32, 1.0] {
        c.draw_path(&heart_path(ex + s * dx, ey - 1.5 * gs, 7.6 * gs), Some(&fill), Some(op));
    }
    c.draw_line(ex - dx + 8.0 * gs, ey - 3.0 * gs, ex + dx - 8.0 * gs, ey - 3.0 * gs, pen(hex("#B0305F"), 2.0 * gs));
    let gl = Brush::Solid(rgba(255, 255, 255, 190));
    for s in [-1.0f32, 1.0] {
        c.draw_ellipse_center(ex + s * dx - 4.2 * gs, ey - 6.0 * gs, 1.7 * gs, 1.3 * gs, Some(&gl), None);
    }
}

fn draw_acc_bat_wings(c: &mut Canvas<'_>, pose: &Pose, a: &Anchors) {
    let (nx, ny_base) = a.neck;
    let ny = ny_base + a.wing_dy;
    let spread = a.wing_dx;
    let flap = (pose.t * 5.0).sin() * 7.0;
    let op = pen(hex("#2A1740"), 2.0);
    let fill = Brush::Solid(hex("#5B3A8C"));
    let rp = pen(hex("#2A1740"), 1.2);
    for s in [-1.0f32, 1.0] {
        c.save();
        c.translate(nx + s * spread, ny);
        c.rotate_deg(s * flap);
        let mut w = CurvePath::from_point(0.0, 0.0);
        w.cubic_to(s * 10.0, -22.0, s * 30.0, -34.0, s * 44.0, -26.0);
        w.quad_to(s * 38.0, -17.0, s * 41.0, -9.0);
        w.quad_to(s * 33.0, -12.0, s * 30.0, -3.0);
        w.quad_to(s * 24.0, -9.0, s * 18.0, 2.0);
        w.quad_to(s * 10.0, -2.0, 0.0, 6.0);
        w.close();
        c.draw_path(&w, Some(&fill), Some(op));
        c.draw_line(0.0, 0.0, s * 41.0, -26.0, rp);
        c.draw_line(0.0, 0.0, s * 30.0, -3.0, rp);
        c.restore();
    }
}

fn draw_acc_teacup(c: &mut Canvas<'_>, pose: &Pose, a: &Anchors) {
    let (px, py_base) = a.paw_r;
    let py = py_base - pose.paw_r;
    let t = pose.t;
    let op = pen(hex("#5B7BA3"), 1.8);
    c.draw_ellipse(RectF::new(px - 12.0, py - 3.0, 24.0, 7.0), Some(&Brush::Solid(Color::WHITE)), Some(op));
    let mut cup = CurvePath::from_point(px - 8.0, py - 15.0);
    cup.line_to(px + 8.0, py - 15.0);
    cup.quad_to(px + 8.0, py - 1.0, px, py - 1.0);
    cup.quad_to(px - 8.0, py - 1.0, px - 8.0, py - 15.0);
    c.draw_path(&cup, Some(&Brush::Solid(Color::WHITE)), Some(op));
    c.draw_arc_qt(RectF::new(px + 5.0, py - 13.0, 8.0, 8.0), -80 * 16, 170 * 16, op);
    c.draw_rect(RectF::new(px - 7.4, py - 10.0, 14.8, 2.4), Some(&Brush::Solid(hex("#9DC3E6"))), None);
    c.draw_ellipse(RectF::new(px - 7.5, py - 16.5, 15.0, 3.4), Some(&Brush::Solid(hex("#C98B5B"))), None);
    for i in 0..2 {
        let age = (t * 0.9 + i as f32 * 0.5) % 1.0;
        let al = (200.0 * (PI * age).sin()).clamp(0.0, 255.0) as u8;
        let sx = px - 3.0 + i as f32 * 6.0 + (t * 3.0 + i as f32 * 2.0).sin() * 1.5;
        let sy = py - 19.0 - age * 12.0;
        let mut steam = CurvePath::from_point(sx, sy + 5.0);
        steam.quad_to(sx + 3.0, sy + 2.5, sx, sy);
        c.draw_path(&steam, None, Some(pen(rgba(255, 255, 255, al), 1.6)));
    }
}

fn draw_acc_wizard_hat(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (hx, hy) = a.head_top;
    let mut cone = CurvePath::from_point(hx - 14.0, hy + 1.0);
    cone.cubic_to(hx - 10.0, hy - 14.0, hx - 4.0, hy - 26.0, hx + 10.0, hy - 38.0);
    cone.cubic_to(hx + 14.0, hy - 25.0, hx + 13.0, hy - 12.0, hx + 14.0, hy + 1.0);
    cone.close();
    let op = pen(hex("#241A5E"), 2.2);
    c.draw_path(&cone, Some(&Brush::Solid(hex("#4B3FB5"))), Some(op));
    let star_fill = Brush::Solid(hex("#FFD93D"));
    let star_pen = pen(hex("#B58900"), 1.0);
    c.draw_path(&star_path(hx - 1.0, hy - 14.0, 3.8), Some(&star_fill), Some(star_pen));
    c.draw_path(&star_path(hx + 6.0, hy - 24.0, 2.6), Some(&star_fill), Some(star_pen));
    c.draw_ellipse(RectF::new(hx - 21.0, hy - 3.0, 42.0, 8.0), Some(&Brush::Solid(hex("#3A2F96"))), Some(op));
    c.draw_rect(RectF::new(hx - 13.0, hy - 4.0, 26.0, 3.0), Some(&star_fill), None);
}

fn hsv_color(h: f32, s: f32, v: f32, alpha: u8) -> Color {
    let h6 = (h.rem_euclid(1.0)) * 6.0;
    let i = h6.floor() as i32;
    let f = h6 - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    let (r, g, b) = match i % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    rgba((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, alpha)
}

fn draw_acc_chef_hat(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (hx, hy) = a.head_top;
    c.save();
    let op = pen(hex("#AEB9C8"), 1.9);
    let white = Brush::Solid(hex("#FFFFFF"));
    let shade = Brush::Solid(hex("#EDF1F7"));
    let puffs = [
        (-12.0f32, -22.0f32, 9.5f32),
        (12.0, -22.0, 9.5),
        (0.0, -29.0, 11.0),
        (-16.0, -13.0, 8.0),
        (16.0, -13.0, 8.0),
    ];
    // outlines first, fills second -> clean silhouette without inner seams
    for (dx, dy, r) in puffs {
        c.draw_ellipse_center(hx + dx, hy + dy, r, r * 0.95, None, Some(op));
    }
    let body = RectF::new(hx - 15.0, hy - 16.0, 30.0, 18.0);
    c.draw_rounded_rect(body, 3.0, 3.0, None, Some(op));
    for (dx, dy, r) in puffs {
        c.draw_ellipse_center(hx + dx, hy + dy, r, r * 0.95, Some(&white), None);
    }
    c.draw_rounded_rect(body, 3.0, 3.0, Some(&white), None);
    let pl = pen(hex("#D3DAE5"), 1.3);
    for ox in [-9.0f32, -3.0, 3.0, 9.0] {
        c.draw_line(hx + ox, hy - 14.0, hx + ox * 1.12, hy - 2.0, pl);
    }
    c.draw_arc_qt(RectF::new(hx - 11.0, hy - 33.0, 10.0, 8.0), 40 * 16, 110 * 16, pen(hex("#E5EAF2"), 1.3));
    c.draw_rounded_rect(RectF::new(hx - 17.0, hy - 5.0, 34.0, 9.0), 3.5, 3.5, Some(&shade), Some(op));
    c.draw_line(hx - 13.0, hy - 1.0, hx + 13.0, hy - 1.0, pen(hex("#C5CEDB"), 1.1));
    c.restore();
}

fn draw_acc_pirate_hat(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (hx, hy) = a.head_top;
    c.save();
    let mut hat = CurvePath::from_point(hx - 27.0, hy + 3.0);
    hat.quad_to(hx - 27.0, hy - 12.0, hx - 13.0, hy - 16.0);
    hat.quad_to(hx, hy - 27.0, hx + 13.0, hy - 16.0);
    hat.quad_to(hx + 27.0, hy - 12.0, hx + 27.0, hy + 3.0);
    hat.quad_to(hx, hy + 9.0, hx - 27.0, hy + 3.0);
    hat.close();
    let grad = Brush::Linear {
        x0: hx,
        y0: hy - 26.0,
        x1: hx,
        y1: hy + 8.0,
        stops: vec![(0.0, hex("#3A3F4E")), (1.0, hex("#171A22"))],
    };
    c.draw_path(&hat, Some(&grad), Some(pen(hex("#0A0B0F"), 2.2)));
    // gold trim along the upper edge
    let mut trim = CurvePath::from_point(hx - 27.0, hy + 3.0);
    trim.quad_to(hx - 27.0, hy - 12.0, hx - 13.0, hy - 16.0);
    trim.quad_to(hx, hy - 27.0, hx + 13.0, hy - 16.0);
    trim.quad_to(hx + 27.0, hy - 12.0, hx + 27.0, hy + 3.0);
    c.draw_path(&trim, None, Some(pen(hex("#F2B632"), 2.1)));
    // fold crease + underside shadow
    c.draw_arc_qt(RectF::new(hx - 20.0, hy - 6.0, 40.0, 12.0), 190 * 16, 160 * 16, pen(hex("#0A0B0F"), 1.4));
    // skull emblem
    c.draw_ellipse_center(hx, hy - 11.5, 4.3, 3.9, Some(&Brush::Solid(hex("#F4F1E8"))), Some(pen(hex("#8C8576"), 0.9)));
    c.draw_rect(RectF::new(hx - 2.2, hy - 9.0, 4.4, 3.0), Some(&Brush::Solid(hex("#F4F1E8"))), None);
    let dark = Brush::Solid(hex("#15161C"));
    c.draw_ellipse_center(hx - 1.7, hy - 11.6, 1.1, 1.3, Some(&dark), None);
    c.draw_ellipse_center(hx + 1.7, hy - 11.6, 1.1, 1.3, Some(&dark), None);
    let bone = pen(hex("#F4F1E8"), 1.4);
    c.draw_line(hx - 6.0, hy - 6.0, hx + 6.0, hy - 3.2, bone);
    c.draw_line(hx + 6.0, hy - 6.0, hx - 6.0, hy - 3.2, bone);
    // brass button at the left fold
    c.draw_ellipse_center(hx - 20.0, hy - 6.5, 2.0, 2.0, Some(&Brush::Solid(hex("#FFD24D"))), Some(pen(hex("#9A6E00"), 0.9)));
    c.restore();
}

fn draw_acc_witch_hat(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (hx, hy) = a.head_top;
    c.save();
    let mut cone = CurvePath::from_point(hx - 13.0, hy + 1.0);
    cone.cubic_to(hx - 10.0, hy - 14.0, hx - 4.0, hy - 24.0, hx + 6.0, hy - 32.0);
    cone.quad_to(hx + 14.0, hy - 37.0, hx + 20.0, hy - 30.0);
    cone.quad_to(hx + 12.0, hy - 31.0, hx + 10.0, hy - 22.0);
    cone.cubic_to(hx + 12.0, hy - 14.0, hx + 13.0, hy - 6.0, hx + 14.0, hy + 1.0);
    cone.close();
    let op = pen(hex("#1E0F3D"), 2.2);
    let grad = Brush::Linear {
        x0: hx - 12.0,
        y0: hy,
        x1: hx + 14.0,
        y1: hy - 30.0,
        stops: vec![(0.0, hex("#3A1F6B")), (1.0, hex("#6A41B0"))],
    };
    c.draw_path(&cone, Some(&grad), Some(op));
    // brim
    c.draw_ellipse(RectF::new(hx - 24.0, hy - 4.0, 48.0, 10.0), Some(&Brush::Solid(hex("#2C1760"))), Some(op));
    // band
    c.draw_polygon(
        &[(hx - 13.5, hy - 0.5), (hx + 13.5, hy - 0.5), (hx + 12.5, hy - 7.0), (hx - 12.0, hy - 7.0)],
        Some(&Brush::Solid(hex("#1B0E38"))),
        Some(pen(hex("#0F0722"), 1.2)),
    );
    // gold buckle
    c.draw_rounded_rect(RectF::new(hx - 4.5, hy - 7.6, 9.0, 8.0), 1.6, 1.6, None, Some(pen(hex("#FFD24D"), 2.0)));
    c.draw_rect(RectF::new(hx - 1.2, hy - 5.6, 2.4, 4.0), Some(&Brush::Solid(hex("#FFD24D"))), None);
    // stars
    let sf = Brush::Solid(hex("#FFE066"));
    let sp = pen(hex("#B58900"), 0.8);
    c.draw_path(&star_path(hx - 2.0, hy - 15.0, 3.2), Some(&sf), Some(sp));
    c.draw_path(&star_path(hx + 6.5, hy - 24.0, 2.2), Some(&sf), Some(sp));
    c.draw_ellipse_center(hx - 6.0, hy - 9.5, 1.0, 1.0, Some(&sf), None);
    c.restore();
}

fn draw_acc_gamer_headset(c: &mut Canvas<'_>, pose: &Pose, a: &Anchors) {
    let (ex, ey) = a.eyes;
    let top = a.head_top.1;
    let spread = a.muff_dx.unwrap_or(a.eye_dx + 9.0);
    let cy = a.muff_y.unwrap_or(ey - 2.0);
    let t = pose.t;
    let hue = (t * 0.30) % 1.0;
    let dark = hex("#20232F");

    let mut band = CurvePath::from_point(ex - spread, cy - 2.0);
    band.cubic_to(ex - spread - 2.0, top - 9.0, ex + spread + 2.0, top - 9.0, ex + spread, cy - 2.0);
    c.draw_path(&band, None, Some(pen(dark, 5.4)));
    c.draw_path(&band, None, Some(pen(hsv_color(hue, 0.85, 1.0, 255), 2.0)));

    // neon cat ears riding the band
    for (i, (frac, side)) in [(0.22f32, -1.0f32), (0.78, 1.0)].iter().enumerate() {
        let (px, py) = band.point_at_percent(*frac);
        let neon = hsv_color(hue + 0.18 * i as f32 + 0.15, 0.9, 1.0, 255);
        c.draw_polygon(
            &[(px - 7.0, py + 2.5), (px + 7.0, py + 2.5), (px + side * 3.5, py - 13.0)],
            Some(&Brush::Solid(dark)),
            Some(pen(neon, 1.9)),
        );
        c.draw_polygon(
            &[(px - 3.5, py + 1.5), (px + 3.5, py + 1.5), (px + side * 2.0, py - 6.5)],
            Some(&Brush::Solid(hsv_color(hue + 0.5, 0.55, 1.0, 190))),
            None,
        );
    }

    for (i, side) in [-1.0f32, 1.0].iter().enumerate() {
        let neon = hsv_color(hue + 0.33 * i as f32, 0.9, 1.0, 255);
        let cx = ex + side * spread;
        // soft glow
        c.draw_ellipse_center(
            cx,
            cy - 0.5,
            12.0,
            14.0,
            Some(&Brush::Radial {
                cx,
                cy: cy - 0.5,
                r: 14.0,
                stops: vec![(0.0, hsv_color(hue + 0.33 * i as f32, 0.9, 1.0, 110)), (1.0, hsv_color(hue, 0.9, 1.0, 0))],
            }),
            None,
        );
        let r = RectF::new(cx - 5.8, cy - 9.5, 11.6, 18.0);
        c.draw_rounded_rect(r, 5.0, 5.0, Some(&Brush::Solid(dark)), Some(pen(neon, 1.8)));
        c.draw_ellipse_center(cx, cy - 0.5, 2.6, 4.6, Some(&Brush::Solid(neon)), None);
        c.draw_ellipse_center(cx - 0.8, cy - 2.0, 0.9, 1.4, Some(&Brush::Solid(rgba(255, 255, 255, 200))), None);
    }
    // boom mic on the left cup
    let mx = ex - spread;
    let mut boom = CurvePath::from_point(mx - 1.0, cy + 8.0);
    boom.quad_to(mx + 1.0, cy + 19.0, mx + 11.0, cy + 18.0);
    c.draw_path(&boom, None, Some(pen(dark, 2.6)));
    c.draw_ellipse_center(mx + 12.0, cy + 18.0, 3.0, 2.4, Some(&Brush::Solid(hsv_color(hue + 0.5, 0.9, 1.0, 255))), Some(pen(dark, 1.0)));
}

fn draw_acc_halo(c: &mut Canvas<'_>, pose: &Pose, a: &Anchors) {
    let (hx, hy) = a.head_top;
    let t = pose.t;
    let cy = hy - 12.0 + (t * 2.2).sin() * 1.6;
    c.save();
    c.draw_ellipse_center(
        hx,
        cy,
        24.0,
        11.0,
        Some(&Brush::Radial {
            cx: hx,
            cy,
            r: 24.0,
            stops: vec![(0.0, rgba(255, 231, 122, 120)), (1.0, rgba(255, 231, 122, 0))],
        }),
        None,
    );
    c.draw_ellipse_center(hx, cy, 15.0, 5.2, None, Some(pen(hex("#C98A00"), 5.2)));
    c.draw_ellipse_center(hx, cy, 15.0, 5.2, None, Some(pen(hex("#FFD84A"), 3.4)));
    c.draw_arc_qt(RectF::new(hx - 14.0, cy - 4.6, 28.0, 9.2), 15 * 16, 150 * 16, pen(hex("#FFF7C2"), 1.3));
    for i in 0..2 {
        let ph = ((t * 0.9 + i as f32 * 0.5) % 1.0 * PI).sin().max(0.0);
        let sx = hx + if i == 0 { -17.0 } else { 17.0 };
        c.draw_path(
            &star_path(sx, cy - 6.0 - i as f32 * 2.0, 3.0 * ph),
            Some(&Brush::Solid(hex("#FFF4A3"))),
            None,
        );
    }
    c.restore();
}

fn draw_acc_flower_lei(c: &mut Canvas<'_>, pose: &Pose, a: &Anchors) {
    let (nx, ny) = a.neck;
    let w = a.neck_w + 3.0;
    let sway = (pose.t * 2.0).sin() * 0.8;
    let mut band = CurvePath::from_point(nx - w, ny - 6.0);
    band.quad_to(nx + sway, ny + 18.0, nx + w, ny - 6.0);
    c.draw_path(&band, None, Some(pen(hex("#2E7D45"), 3.8)));
    c.draw_path(&band, None, Some(pen(hex("#4FB86A"), 1.8)));
    let cols = ["#FF6B8B", "#FFD93D", "#FF9F43", "#FFFFFF", "#B79CFF", "#FF6B8B", "#FFD93D", "#FF9F43", "#FFFFFF"];
    let op = pen(hex("#8A3B5C"), 0.8);
    for (i, col_hex) in cols.iter().enumerate() {
        let frac = 0.05 + i as f32 * (0.90 / (cols.len() - 1) as f32);
        let (px, py) = band.point_at_percent(frac);
        let big = i == cols.len() / 2;
        let pr = if big { 3.6 } else { 2.7 };
        let fill = Brush::Solid(hex(col_hex));
        for k in 0..5 {
            let ang = k as f32 * 2.0 * PI / 5.0 - PI / 2.0 + i as f32 * 0.4;
            c.draw_ellipse_center(px + ang.cos() * pr, py + ang.sin() * pr, pr * 0.85, pr * 0.85, Some(&fill), Some(op));
        }
        c.draw_ellipse_center(px, py, pr * 0.55, pr * 0.55, Some(&Brush::Solid(hex(if i % 2 == 0 { "#FFB020" } else { "#E67E22" }))), None);
    }
}

fn draw_acc_hoodie(c: &mut Canvas<'_>, _pose: &Pose, a: &Anchors) {
    let (x, y) = a.neck;
    let hem = (y + 34.0).min(FLOOR - 4.0);
    let op = pen(hex("#7C67AD"), 1.9);
    // hood bunched behind the neck
    c.draw_ellipse(RectF::new(x - 24.0, y - 4.0, 48.0, 15.0), Some(&Brush::Solid(hex("#A38FCF"))), Some(op));
    let mut coat = CurvePath::from_point(x - 20.0, y - 2.0);
    coat.line_to(x - 30.0, y + 14.0);
    coat.line_to(x - 22.0, y + 20.0);
    coat.line_to(x - 22.0, hem);
    coat.quad_to(x, hem + 5.0, x + 22.0, hem);
    coat.line_to(x + 22.0, y + 20.0);
    coat.line_to(x + 30.0, y + 14.0);
    coat.line_to(x + 20.0, y - 2.0);
    coat.quad_to(x, y + 10.0, x - 20.0, y - 2.0);
    coat.close();
    let grad = Brush::Linear {
        x0: x,
        y0: y,
        x1: x,
        y1: hem,
        stops: vec![(0.0, hex("#D8C8F2")), (1.0, hex("#BBA6E6"))],
    };
    c.draw_path(&coat, Some(&grad), Some(op));
    // hood rim around neckline
    let mut rim = CurvePath::from_point(x - 20.0, y - 2.0);
    rim.quad_to(x, y + 10.0, x + 20.0, y - 2.0);
    c.draw_path(&rim, None, Some(pen(hex("#9C86CC"), 3.4)));
    // drawstrings
    let sp = pen(hex("#FFFFFF"), 1.7);
    c.draw_line(x - 6.0, y + 6.0, x - 7.0, y + 20.0, sp);
    c.draw_line(x + 6.0, y + 6.0, x + 7.0, y + 20.0, sp);
    for sx in [-7.0f32, 7.0] {
        c.draw_ellipse_center(sx + x, y + 21.0, 1.6, 2.0, Some(&Brush::Solid(hex("#FFFFFF"))), Some(pen(hex("#9C86CC"), 0.8)));
    }
    // kangaroo pocket
    c.draw_polygon(
        &[(x - 14.0, y + 24.0), (x + 14.0, y + 24.0), (x + 17.0, hem - 6.0), (x - 17.0, hem - 6.0)],
        Some(&Brush::Solid(hex("#C9B7EE"))),
        Some(pen(hex("#9C86CC"), 1.4)),
    );
    c.draw_line(x - 12.0, y + 25.5, x - 15.0, hem - 8.0, pen(hex("#9C86CC"), 0.8));
    // ribbed hem
    c.draw_line(x - 20.0, hem - 2.0, x + 20.0, hem - 2.0, pen(hex("#A38FCF"), 3.0));
}

fn draw_acc_raincoat(c: &mut Canvas<'_>, pose: &Pose, a: &Anchors) {
    let (x, y) = a.neck;
    let hem = (y + 31.0).min(FLOOR - 3.0);
    let sway = (pose.t * 2.4).sin() * 1.0;
    let op = pen(hex("#B8860B"), 1.9);
    let mut coat = CurvePath::from_point(x - 17.0, y - 3.0);
    coat.quad_to(x - 29.0, y + 10.0, x - 35.0 - sway, hem);
    coat.quad_to(x, hem + 6.0, x + 35.0 + sway, hem);
    coat.quad_to(x + 29.0, y + 10.0, x + 17.0, y - 3.0);
    coat.quad_to(x, y + 9.0, x - 17.0, y - 3.0);
    coat.close();
    let grad = Brush::Linear {
        x0: x - 30.0,
        y0: y,
        x1: x + 30.0,
        y1: hem,
        stops: vec![(0.0, hex("#FFE35C")), (1.0, hex("#F5B800"))],
    };
    c.draw_path(&coat, Some(&grad), Some(op));
    // hood ring around the neck
    let mut hood = CurvePath::from_point(x - 17.0, y - 3.0);
    hood.quad_to(x, y + 9.0, x + 17.0, y - 3.0);
    c.draw_path(&hood, None, Some(pen(hex("#D79A00"), 4.2)));
    c.draw_path(&hood, None, Some(pen(hex("#FFD93D"), 2.2)));
    // folds
    let fp = pen(hex("#E0A200"), 1.2);
    c.draw_line(x - 10.0, y + 10.0, x - 18.0, hem - 2.0, fp);
    c.draw_line(x + 10.0, y + 10.0, x + 18.0, hem - 2.0, fp);
    // reflective hem stripe
    c.draw_line(x - 30.0 - sway * 0.8, hem - 5.0, x + 30.0 + sway * 0.8, hem - 5.0, pen(hex("#FFF6C4"), 2.2));
    // buttons
    for by in [y + 12.0, y + 21.0] {
        c.draw_ellipse_center(x, by, 1.9, 1.9, Some(&Brush::Solid(hex("#E74C3C"))), Some(pen(hex("#8E1E14"), 0.8)));
    }
    // shiny highlight
    c.draw_line(x - 22.0, y + 8.0, x - 27.0, y + 18.0, pen(rgba(255, 255, 255, 150), 1.6));
}

fn draw_acc_cape_back(c: &mut Canvas<'_>, pose: &Pose, a: &Anchors) {
    let (nx, ny) = a.neck;
    let t = pose.t;
    let w1 = (t * 3.0).sin() * 2.6;
    let w2 = (t * 3.0 + 1.6).sin() * 2.2;
    let hem = FLOOR - 3.0;
    let mut cape = CurvePath::from_point(nx - 13.0, ny - 5.0);
    cape.cubic_to(nx - 30.0, ny + 4.0, nx - 41.0, hem - 20.0, nx - 38.0 + w1, hem);
    cape.quad_to(nx - 19.0, hem + 6.0 - w2, nx, hem + 2.0);
    cape.quad_to(nx + 19.0, hem + 6.0 + w2, nx + 38.0 + w1, hem);
    cape.cubic_to(nx + 41.0, hem - 20.0, nx + 30.0, ny + 4.0, nx + 13.0, ny - 5.0);
    cape.quad_to(nx, ny + 3.0, nx - 13.0, ny - 5.0);
    cape.close();
    let grad = Brush::Linear {
        x0: nx,
        y0: ny - 4.0,
        x1: nx,
        y1: hem + 4.0,
        stops: vec![(0.0, hex("#E0314B")), (1.0, hex("#8A1128"))],
    };
    c.draw_path(&cape, Some(&grad), Some(pen(hex("#5C0A1B"), 2.0)));
    // inner folds
    let fp = pen(rgba(90, 8, 24, 150), 1.4);
    c.draw_line(nx - 14.0, ny + 12.0, nx - 24.0 + w1 * 0.4, hem - 3.0, fp);
    c.draw_line(nx + 14.0, ny + 12.0, nx + 24.0 + w1 * 0.4, hem - 3.0, fp);
    // golden hem trim
    let mut trim = CurvePath::from_point(nx - 38.0 + w1, hem - 1.0);
    trim.quad_to(nx - 19.0, hem + 5.0 - w2, nx, hem + 1.0);
    trim.quad_to(nx + 19.0, hem + 5.0 + w2, nx + 38.0 + w1, hem - 1.0);
    c.draw_path(&trim, None, Some(pen(hex("#F5C542"), 2.6)));
    // gold collar clasp peeking from behind the neck
    c.draw_ellipse_center(nx - 14.0, ny - 3.0, 2.8, 2.8, Some(&Brush::Solid(hex("#FFD24D"))), Some(pen(hex("#9A6E00"), 0.9)));
    c.draw_ellipse_center(nx + 14.0, ny - 3.0, 2.8, 2.8, Some(&Brush::Solid(hex("#FFD24D"))), Some(pen(hex("#9A6E00"), 0.9)));
}

fn draw_acc_angel_wings(c: &mut Canvas<'_>, pose: &Pose, a: &Anchors) {
    let (nx, ny_base) = a.neck;
    let ny = ny_base + a.wing_dy;
    let spread = a.wing_dx;
    let flap = (pose.t * 2.6).sin() * 5.0;
    let outer = pen(hex("#BFD0E8"), 1.2);
    let white = Brush::Solid(hex("#FFFFFF"));
    let cream = Brush::Solid(hex("#F6F9FF"));
    for s in [-1.0f32, 1.0] {
        c.save();
        c.translate(nx + s * spread, ny);
        // soft heavenly glow
        c.draw_ellipse_center(
            s * 20.0,
            -20.0,
            32.0,
            32.0,
            Some(&Brush::Radial {
                cx: s * 20.0,
                cy: -20.0,
                r: 32.0,
                stops: vec![(0.0, rgba(255, 244, 190, 120)), (1.0, rgba(255, 244, 190, 0))],
            }),
            None,
        );
        c.rotate_deg(s * flap);
        // long primaries then shorter coverts layered on top
        for (ang, len) in [(78.0f32, 26.0f32), (62.0, 33.0), (46.0, 39.0), (30.0, 42.0), (14.0, 38.0)] {
            c.save();
            c.rotate_deg(s * ang);
            let mut f = CurvePath::from_point(0.0, 0.0);
            f.quad_to(5.5, -len * 0.55, 0.0, -len);
            f.quad_to(-5.5, -len * 0.55, 0.0, 0.0);
            c.draw_path(&f, Some(&white), Some(outer));
            c.restore();
        }
        for (ang, len) in [(72.0f32, 17.0f32), (52.0, 22.0), (32.0, 25.0), (14.0, 22.0)] {
            c.save();
            c.rotate_deg(s * ang);
            let mut f = CurvePath::from_point(0.0, 0.0);
            f.quad_to(4.5, -len * 0.55, 0.0, -len);
            f.quad_to(-4.5, -len * 0.55, 0.0, 0.0);
            c.draw_path(&f, Some(&cream), Some(pen(hex("#D3DFF0"), 1.0)));
            c.restore();
        }
        c.restore();
    }
}

fn draw_acc_boba_tea(c: &mut Canvas<'_>, pose: &Pose, a: &Anchors) {
    let (px, py_base) = a.paw_r;
    let py = py_base - pose.paw_r;
    let t = pose.t;
    let op = pen(hex("#B9788F"), 1.6);
    // straw (behind lid)
    let sw = (t * 2.0).sin() * 0.6;
    c.draw_line(px + 1.0, py - 21.0, px + 6.0 + sw, py - 36.0, pen(hex("#FF7FA6"), 3.0));
    c.draw_line(px + 1.5, py - 22.0, px + 6.0 + sw, py - 34.0, pen(rgba(255, 255, 255, 170), 1.0));
    // cup body (tapered)
    let cup = [(px - 8.5, py - 21.0), (px + 8.5, py - 21.0), (px + 6.0, py - 1.0), (px - 6.0, py - 1.0)];
    c.draw_polygon(&cup, Some(&Brush::Solid(hex("#F3DDBF"))), Some(op));
    // tea liquid tint
    c.draw_polygon(
        &[(px - 7.9, py - 15.0), (px + 7.9, py - 15.0), (px + 6.0, py - 1.6), (px - 6.0, py - 1.6)],
        Some(&Brush::Solid(hex("#D9AE80"))),
        None,
    );
    // tapioca pearls
    let pearl = Brush::Solid(hex("#3A2418"));
    for (ox, oy) in [(-3.6f32, -4.0f32), (0.0, -3.2), (3.6, -4.0), (-1.8, -6.6), (1.9, -6.8), (-4.4, -7.6), (4.3, -7.4)] {
        c.draw_ellipse_center(px + ox, py + oy, 1.7, 1.7, Some(&pearl), None);
        c.draw_ellipse_center(px + ox - 0.5, py + oy - 0.6, 0.5, 0.5, Some(&Brush::Solid(rgba(255, 255, 255, 170))), None);
    }
    // kawaii face
    let dk = Brush::Solid(hex("#4B2F2F"));
    c.draw_ellipse_center(px - 2.6, py - 11.0, 0.9, 1.1, Some(&dk), None);
    c.draw_ellipse_center(px + 2.6, py - 11.0, 0.9, 1.1, Some(&dk), None);
    c.draw_arc_qt(RectF::new(px - 1.6, py - 11.0, 3.2, 2.6), 200 * 16, 140 * 16, pen(hex("#4B2F2F"), 0.9));
    // dome lid
    c.draw_arc_qt(RectF::new(px - 9.0, py - 26.0, 18.0, 11.0), 0, 180 * 16, pen(hex("#B9788F"), 1.6));
    c.draw_ellipse(RectF::new(px - 9.5, py - 23.0, 19.0, 4.6), Some(&Brush::Solid(rgba(255, 240, 246, 235))), Some(op));
    c.draw_line(px - 5.0, py - 24.5, px - 2.0, py - 24.5, pen(rgba(255, 255, 255, 200), 1.1));
}

fn draw_acc_lantern(c: &mut Canvas<'_>, pose: &Pose, a: &Anchors) {
    let (px, py_base) = a.paw_r;
    let py = py_base - pose.paw_r;
    let t = pose.t;
    let flick = 0.82 + 0.18 * (t * 7.3).sin() * (t * 2.9).cos();
    let sway = (t * 1.8).sin() * 1.2;
    let dark = hex("#5B3A12");
    c.save();
    c.translate(sway * 0.4, 0.0);
    // warm glow
    c.draw_ellipse_center(
        px,
        py - 14.0,
        36.0,
        36.0,
        Some(&Brush::Radial {
            cx: px,
            cy: py - 14.0,
            r: 36.0,
            stops: vec![(0.0, rgba(255, 214, 102, (130.0 * flick) as u8)), (1.0, rgba(255, 190, 70, 0))],
        }),
        None,
    );
    // carry handle
    c.draw_arc_qt(RectF::new(px - 5.5, py - 36.0, 11.0, 14.0), 0, 180 * 16, pen(dark, 1.8));
    // top cap
    c.draw_polygon(
        &[(px - 8.0, py - 23.0), (px + 8.0, py - 23.0), (px + 5.5, py - 28.0), (px - 5.5, py - 28.0)],
        Some(&Brush::Solid(hex("#8A5A1E"))),
        Some(pen(dark, 1.4)),
    );
    // glass body
    let grad = Brush::Linear {
        x0: px,
        y0: py - 23.0,
        x1: px,
        y1: py - 4.0,
        stops: vec![(0.0, hex("#FFF1B8")), (1.0, hex("#FFB43A"))],
    };
    c.draw_rounded_rect(RectF::new(px - 8.0, py - 23.0, 16.0, 19.0), 4.0, 4.0, Some(&grad), Some(pen(dark, 1.6)));
    // flame
    c.draw_ellipse_center(px, py - 13.0, 2.8 * flick, 5.0 * flick, Some(&Brush::Solid(hex("#FFFBE3"))), None);
    c.draw_ellipse_center(px, py - 11.5, 1.5, 2.6 * flick, Some(&Brush::Solid(hex("#FFC93D"))), None);
    // frame bars
    let fp = pen(rgba(91, 58, 18, 200), 1.1);
    c.draw_line(px - 3.0, py - 23.0, px - 3.0, py - 4.0, fp);
    c.draw_line(px + 3.0, py - 23.0, px + 3.0, py - 4.0, fp);
    // base + tassel
    c.draw_rounded_rect(RectF::new(px - 8.5, py - 5.0, 17.0, 4.0), 1.8, 1.8, Some(&Brush::Solid(hex("#8A5A1E"))), Some(pen(dark, 1.2)));
    c.draw_line(px, py - 1.0, px, py + 3.0, pen(hex("#D64545"), 1.4));
    c.draw_ellipse_center(px, py + 4.5, 1.7, 2.2, Some(&Brush::Solid(hex("#D64545"))), None);
    c.restore();
}

fn dispatch_acc(c: &mut Canvas<'_>, name: &str, pose: &Pose, a: &Anchors) {
    match name {
        "chef_hat" => draw_acc_chef_hat(c, pose, a),
        "pirate_hat" => draw_acc_pirate_hat(c, pose, a),
        "witch_hat" => draw_acc_witch_hat(c, pose, a),
        "gamer_headset" => draw_acc_gamer_headset(c, pose, a),
        "halo" => draw_acc_halo(c, pose, a),
        "flower_lei" => draw_acc_flower_lei(c, pose, a),
        "hoodie" => draw_acc_hoodie(c, pose, a),
        "raincoat" => draw_acc_raincoat(c, pose, a),
        "cape" => draw_acc_cape_back(c, pose, a),
        "angel_wings" => draw_acc_angel_wings(c, pose, a),
        "boba_tea" => draw_acc_boba_tea(c, pose, a),
        "lantern" => draw_acc_lantern(c, pose, a),
        "hacker_glasses" => draw_acc_hacker_glasses(c, pose, a),
        "party_hat" => draw_acc_party_hat(c, pose, a),
        "nightcap" => draw_acc_nightcap(c, pose, a),
        "earmuffs" => draw_acc_earmuffs(c, pose, a),
        "pumpkin_hat" => draw_acc_pumpkin_hat(c, pose, a),
        "santa_hat" => draw_acc_santa_hat(c, pose, a),
        "new_year" => draw_acc_new_year(c, pose, a),
        "umbrella" => draw_acc_umbrella(c, pose, a),
        "sunglasses" => draw_acc_sunglasses(c, pose, a),
        "scarf" => draw_acc_scarf(c, pose, a),
        "beanie" => draw_acc_beanie(c, pose, a),
        "crown" => draw_acc_crown(c, pose, a),
        "bow" => draw_acc_bow(c, pose, a),
        "bandana" => draw_acc_bandana(c, pose, a),
        "fan" => draw_acc_fan(c, pose, a),
        "knitted_cardigan" => draw_acc_knitted_cardigan(c, pose, a),
        "cozy_scarf" => draw_acc_cozy_scarf(c, pose, a),
        "flower_crown" => draw_acc_flower_crown(c, pose, a),
        "headphones" => draw_acc_headphones(c, pose, a),
        "tail_bow" => draw_acc_tail_bow(c, pose, a),
        "bell_collar" => draw_acc_bell_collar(c, pose, a),
        "mini_backpack_back" => draw_acc_mini_backpack_back(c, pose, a),
        "mini_backpack" => draw_acc_mini_backpack(c, pose, a),
        "strawberry_hat" => draw_acc_strawberry_hat(c, pose, a),
        "heart_glasses" => draw_acc_heart_glasses(c, pose, a),
        "bat_wings" => draw_acc_bat_wings(c, pose, a),
        "teacup" => draw_acc_teacup(c, pose, a),
        "wizard_hat" => draw_acc_wizard_hat(c, pose, a),
        _ => {}
    }
}

fn body_xform(pose: &Pose, char_id: &str) -> Transform {
    let spooky = char_id == "fantasy_spooky";
    let float_y = if spooky { spooky_float(pose) } else { 0.0 };
    let rot = pose.rot * if spooky { 0.7 } else { 1.0 };
    let (px, py) = pose.pivot;
    Transform::identity()
        .pre_translate(pose.dx, pose.dy + float_y)
        .pre_translate(px, py)
        .pre_concat(Transform::from_rotate(rot))
        .pre_scale(pose.sx, pose.sy)
        .pre_translate(-px, -py)
}

fn draw_in(
    c: &mut Canvas<'_>,
    xf: Transform,
    absolute: bool,
    name: &str,
    pose: &Pose,
    anchors: &Anchors,
    scale_at: Option<((f32, f32), f32)>,
) {
    c.save();
    c.set_transform(xf, !absolute);
    if let Some(((sx, sy), k)) = scale_at {
        if (k - 1.0).abs() > 1e-4 {
            c.translate(sx, sy);
            c.scale(k, k);
            c.translate(-sx, -sy);
        }
    }
    dispatch_acc(c, name, pose, anchors);
    c.restore();
}

fn pick<'a>(accs: &HashSet<&str>, priority: &'a [&'a str]) -> Option<&'a str> {
    priority.iter().copied().find(|a| accs.contains(a))
}

pub fn draw_accessories(c: &mut Canvas<'_>, pose: &Pose, char_id: &str, layer: &str) {
    let allow: HashSet<&str> = allowed_accessories(char_id).into_iter().collect();
    let accs: HashSet<&str> = pose
        .accessories
        .iter()
        .map(|s| s.as_str())
        .filter(|a| allow.contains(a))
        .collect();
    if accs.is_empty() {
        return;
    }

    let info = get_character_info(char_id);
    let anchors = &info.anchors;
    let body = body_xform(pose, char_id);

    if layer == "under" || layer == "all" {
        if accs.contains("cloud") {
            draw_acc_cloud(c, pose, "under");
        }
        if let Some(back) = pick(&accs, BACK_SLOT_PRIORITY) {
            let name = if back == "mini_backpack" {
                "mini_backpack_back"
            } else {
                back
            };
            draw_in(c, body, false, name, pose, anchors, None);
        }
    }

    if layer == "over" || layer == "all" {
        if accs.contains("cloud") {
            draw_acc_cloud(c, pose, "over");
        }
        if pick(&accs, BACK_SLOT_PRIORITY) == Some("mini_backpack") {
            draw_in(c, body, false, "mini_backpack", pose, anchors, None);
        }
        let head_abs = pose.head_xform.is_some();
        let head = pose.head_xform.unwrap_or(body);
        if let Some(hat) = pick(&accs, HEAD_SLOT_PRIORITY) {
            draw_in(
                c,
                head,
                head_abs,
                hat,
                pose,
                anchors,
                Some((anchors.head_top, anchors.hat_s)),
            );
        }
        if let Some(eyes) = pick(&accs, EYES_SLOT_PRIORITY) {
            draw_in(c, head, head_abs, eyes, pose, anchors, None);
        }
        for slot in [BODY_SLOT_PRIORITY, NECK_SLOT_PRIORITY] {
            if let Some(name) = pick(&accs, slot) {
                draw_in(c, body, false, name, pose, anchors, None);
            }
        }
        if pose.tail_path.is_some() && pick(&accs, TAIL_SLOT_PRIORITY).is_some() {
            draw_in(c, body, false, "tail_bow", pose, anchors, None);
        }
        if let Some(held) = pick(&accs, HELD_SLOT_PRIORITY) {
            draw_in(c, body, false, held, pose, anchors, None);
        }
    }
}
