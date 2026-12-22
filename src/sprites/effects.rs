use std::f32::consts::PI;
use tiny_skia::Color;

use crate::gfx::text::FontStyle;
use crate::gfx::{hex, rgb, rgba, Brush, Canvas, CurvePath, Pen, RectF};
use crate::sprites::{Pose, FLOOR};

pub fn outline() -> Color {
    hex("#3B2A22")
}
pub fn white_fur() -> Color {
    hex("#FBF8F3")
}
pub fn white_shade() -> Color {
    hex("#E9E2D8")
}
pub fn orange() -> Color {
    hex("#D9893F")
}
pub fn black_fur() -> Color {
    hex("#2A211C")
}
pub fn tabby() -> Color {
    hex("#7A6553")
}
pub fn stripe() -> Color {
    hex("#2B2119")
}
pub fn pink() -> Color {
    hex("#F2B8BC")
}
pub fn nose() -> Color {
    hex("#E99AA3")
}
pub fn mouth() -> Color {
    hex("#B5606C")
}
pub fn eye_iris() -> Color {
    hex("#C4C25A")
}
pub fn eye_iris_dk() -> Color {
    hex("#8FA046")
}
pub fn eye_pupil() -> Color {
    hex("#1E1A16")
}
pub fn whisker() -> Color {
    rgba(255, 255, 255, 210)
}
pub fn gold() -> Color {
    hex("#FFD84D")
}

pub fn pen(c: Color, w: f32) -> Pen {
    Pen::round(c, w)
}

pub fn heart_path(cx: f32, cy: f32, s: f32) -> CurvePath {
    let mut p = CurvePath::from_point(cx, cy + s);
    p.cubic_to(cx - 2.1 * s, cy - 0.15 * s, cx - 0.95 * s, cy - 1.5 * s, cx, cy - 0.45 * s);
    p.cubic_to(cx + 0.95 * s, cy - 1.5 * s, cx + 2.1 * s, cy - 0.15 * s, cx, cy + s);
    p
}

pub fn star_path(cx: f32, cy: f32, r: f32) -> CurvePath {
    let mut pts = Vec::with_capacity(8);
    for i in 0..8 {
        let ang = i as f32 * PI / 4.0 - PI / 2.0;
        let rad = if i % 2 == 0 { r } else { r * 0.36 };
        pts.push((cx + ang.cos() * rad, cy + ang.sin() * rad));
    }
    let mut p = CurvePath::new();
    p.add_polygon(&pts, true);
    p
}

pub fn draw_paw(c: &mut Canvas<'_>, cx: f32, cy: f32, rot: f32) {
    c.save();
    c.translate(cx, cy);
    c.rotate_deg(rot);
    c.draw_ellipse(
        RectF::new(-8.5, -6.5, 17.0, 13.0),
        Some(&Brush::Solid(white_fur())),
        Some(pen(outline(), 2.2)),
    );
    c.draw_ellipse(
        RectF::new(-3.0, -0.5, 6.0, 4.5),
        Some(&Brush::Solid(pink())),
        None,
    );
    for dx in [-4.2f32, 0.0, 4.2] {
        let y = if dx == 0.0 { -4.2 } else { -3.6 };
        c.draw_ellipse(
            RectF::new(dx - 1.1, y, 2.2, 2.2),
            Some(&Brush::Solid(pink())),
            None,
        );
    }
    c.restore();
}

pub fn draw_eye(
    c: &mut Canvas<'_>,
    cx: f32,
    cy: f32,
    mode: &str,
    look: (f32, f32),
    side: i32,
    blink_amount: f32,
) {
    let (lx, ly) = look;
    match mode {
        "open" | "wide" | "sad" | "work" => {
            let (rx, mut ry) = if mode == "wide" {
                (9.6, 11.8)
            } else if mode == "work" {
                (8.4, 8.6)
            } else {
                (8.4, 10.4)
            };
            if blink_amount > 0.02 {
                ry = (ry * (1.0 - 0.85 * blink_amount)).max(1.8);
            }
            let ex = cx + lx * 1.8;
            let ey = cy + ly * 1.6;
            let grad = Brush::Linear {
                x0: ex,
                y0: ey - ry,
                x1: ex,
                y1: ey + ry,
                stops: vec![(0.0, eye_iris()), (1.0, eye_iris_dk())],
            };
            c.draw_ellipse(
                RectF::new(ex - rx, ey - ry, rx * 2.0, ry * 2.0),
                Some(&grad),
                Some(pen(outline(), 1.4)),
            );
            let prx = rx * 0.68;
            let pry = ry * 0.72;
            c.draw_ellipse(
                RectF::new(
                    ex - prx + lx * 1.4,
                    ey - pry + ly * 1.2,
                    prx * 2.0,
                    pry * 2.0,
                ),
                Some(&Brush::Solid(eye_pupil())),
                None,
            );
            let big = if mode != "wide" { 3.6 } else { 4.2 };
            c.draw_ellipse_center(
                ex - 2.7 + lx * 1.4,
                ey - ry * 0.38 + ly * 1.2,
                big,
                big,
                Some(&Brush::Solid(Color::WHITE)),
                None,
            );
            c.draw_ellipse_center(
                ex + 3.2 + lx * 0.7,
                ey + ry * 0.36 + ly * 0.6,
                1.8,
                1.8,
                Some(&Brush::Solid(Color::WHITE)),
                None,
            );
            if mode == "sad" {
                let inner = -side as f32;
                c.draw_line(
                    ex + inner * -9.0,
                    ey - 12.5,
                    ex + inner * 7.5,
                    ey - 17.0,
                    pen(outline(), 2.4),
                );
            }
        }
        "blink" => {
            c.draw_ellipse(
                RectF::new(cx - 8.4, cy + 2.5, 16.8, 3.0),
                Some(&Brush::Solid(eye_pupil())),
                None,
            );
        }
        "sleep" => {
            c.draw_arc_qt(
                RectF::new(cx - 8.0, cy - 6.0, 16.0, 11.0),
                180 * 16,
                180 * 16,
                pen(outline(), 2.9),
            );
        }
        "happy" => {
            c.draw_arc_qt(
                RectF::new(cx - 8.0, cy - 4.0, 16.0, 13.0),
                0,
                180 * 16,
                pen(outline(), 3.1),
            );
        }
        "heart" => {
            c.draw_path(
                &heart_path(cx, cy - 1.5, 4.2),
                Some(&Brush::Solid(hex("#FF4D79"))),
                None,
            );
            c.draw_ellipse_center(
                cx - 1.6,
                cy - 3.2,
                1.4,
                1.4,
                Some(&Brush::Solid(rgba(255, 255, 255, 210))),
                None,
            );
        }
        _ => {}
    }
}

pub fn draw_shadow(c: &mut Canvas<'_>, pose: &Pose, hover_offset: f32, width: f32) {
    if pose.shadow > 0.02 {
        let mut alpha = (48.0 * pose.shadow) as f32;
        if hover_offset > 0.0 {
            alpha *= (1.0 - hover_offset / 30.0).max(0.2);
        }
        let w = width * (0.75 + 0.25 * pose.shadow);
        c.draw_ellipse(
            RectF::new(80.0 - w / 2.0, FLOOR - 4.5, w, 8.5),
            Some(&Brush::Solid(rgba(50, 25, 20, alpha.clamp(0.0, 255.0) as u8))),
            None,
        );
    }
}

pub fn draw_laptop(
    c: &mut Canvas<'_>,
    pose: &Pose,
    paw_fn: impl Fn(&mut Canvas<'_>, f32, f32, f32),
) {
    if !pose.laptop {
        return;
    }
    c.draw_rounded_rect(
        RectF::new(47.0, 113.0, 66.0, 29.0),
        6.0,
        6.0,
        Some(&Brush::Solid(hex("#D8DDE6"))),
        Some(pen(hex("#4A4E5A"), 2.4)),
    );
    let glow = 0.5 + 0.5 * (pose.typing * 0.35).sin();
    c.draw_ellipse_center(
        80.0,
        128.0,
        5.2,
        5.2,
        Some(&Brush::Solid(rgb(
            255,
            (150.0 + 60.0 * glow) as u8,
            (185.0 + 40.0 * glow) as u8,
        ))),
        None,
    );
    c.draw_rounded_rect(
        RectF::new(41.0, 141.0, 78.0, 7.0),
        3.5,
        3.5,
        Some(&Brush::Solid(hex("#B7BECB"))),
        Some(pen(hex("#4A4E5A"), 2.2)),
    );
    let up_l = pose.typing.sin().max(0.0) * 4.0;
    let up_r = (-pose.typing.sin()).max(0.0) * 4.0;
    paw_fn(c, 66.0, 112.0 - up_l, 0.0);
    paw_fn(c, 94.0, 112.0 - up_r, 0.0);
}

pub fn draw_effects(c: &mut Canvas<'_>, pose: &Pose) {
    if let Some(t_z) = pose.zzz {
        for i in 0..3 {
            let age = (t_z * 0.45 + i as f32 / 3.0) % 1.0;
            let x = 112.0 + age * 16.0 + i as f32 * 3.0;
            let y = 50.0 - age * 36.0;
            let size = 9.0 + age * 9.0;
            let alpha = (255.0 * (PI * age).sin()).clamp(0.0, 255.0) as u8;
            let txt = if i == 0 { "z" } else { "Z" };
            c.draw_text_baseline(FontStyle::Bold, size, txt, x, y, rgba(138, 180, 255, alpha));
        }
    }

    if let Some(t_d) = pose.dots {
        let p = pen(rgb(150, 110, 95), 1.8);
        let b = Brush::Solid(rgba(255, 255, 255, 240));
        c.draw_ellipse_center(110.0, 36.0, 2.6, 2.6, Some(&b), Some(p));
        c.draw_ellipse_center(116.0, 30.0, 3.8, 3.8, Some(&b), Some(p));
        c.draw_rounded_rect(RectF::new(112.0, 2.0, 44.0, 24.0), 11.0, 11.0, Some(&b), Some(p));
        for i in 0..3 {
            let pulse = (t_d * 4.2 - i as f32 * 0.9).sin().max(0.0);
            let r = 2.3 + 1.7 * pulse;
            c.draw_ellipse_center(
                124.0 + i as f32 * 10.0,
                14.0 - pulse * 2.0,
                r,
                r,
                Some(&Brush::Solid(rgb(255, 140, 175))),
                None,
            );
        }
    }

    if let Some(t_s) = pose.sparkles {
        for i in 0..5 {
            let ang = t_s * 1.8 + i as f32 * std::f32::consts::TAU / 5.0;
            let rad = 56.0 + 6.0 * (t_s * 5.0 + i as f32).sin();
            let cx = 80.0 + ang.cos() * rad;
            let cy = 70.0 + ang.sin() * rad * 0.7;
            let r = 4.0 + 3.0 * (0.5 + 0.5 * (t_s * 7.0 + i as f32 * 1.7).sin());
            c.draw_path(
                &star_path(cx, cy, r),
                Some(&Brush::Solid(gold())),
                Some(pen(hex("#FFF6C2"), 1.2)),
            );
        }
    }

    if let Some(t_c) = pose.confetti {
        let cols = [
            (255, 92, 138),
            (255, 209, 102),
            (56, 217, 169),
            (77, 171, 247),
            (167, 125, 255),
            (255, 146, 43),
        ];
        for i in 0..12 {
            let age = (t_c * 0.75 + i as f32 * 0.083) % 1.0;
            let cx = 80.0 + (t_c * 2.8 + i as f32 * 1.7).sin() * 55.0 + (i as f32 - 5.5) * 8.0;
            let cy = 25.0 + age * 85.0;
            let rot = (t_c * 220.0 + i as f32 * 45.0) % 360.0;
            let (r, g, b) = cols[i % cols.len()];
            let alpha = (240.0 * (PI * age).sin()).clamp(0.0, 255.0) as u8;
            c.save();
            c.translate(cx, cy);
            c.rotate_deg(rot);
            c.draw_rect(
                RectF::new(-3.5, -2.0, 7.0, 4.0),
                Some(&Brush::Solid(rgba(r, g, b, alpha))),
                None,
            );
            c.restore();
        }
    }

    if let Some(age) = pose.hearts {
        for (i, ox) in [-16.0f32, 4.0, 22.0].iter().enumerate() {
            let a = (age * 1.25 - i as f32 * 0.12).clamp(0.0, 1.0);
            if a <= 0.0 || a >= 1.0 {
                continue;
            }
            let cx = 80.0 + ox + (a * 6.0 + i as f32).sin() * 4.0;
            let cy = 38.0 - a * 30.0;
            let alpha = (255.0 * (1.0 - a * a)).clamp(0.0, 255.0) as u8;
            c.draw_path(
                &heart_path(cx, cy, 4.8 + 2.5 * (1.0 - a)),
                Some(&Brush::Solid(rgba(255, 107, 148, alpha))),
                None,
            );
        }
    }

    if let Some(t_note) = pose.music_notes {
        let cols = [(255, 92, 138), (167, 125, 255), (56, 217, 169), (255, 209, 102)];
        for i in 0..4 {
            let age = (t_note * 0.7 + i as f32 * 0.25) % 1.0;
            let x = 80.0 + (t_note * 2.5 + i as f32 * 1.6).sin() * 36.0 + (i as f32 - 1.5) * 12.0;
            let y = 52.0 - age * 52.0;
            let alpha = (255.0 * (PI * age).sin()).clamp(0.0, 255.0) as u8;
            let (r, g, b) = cols[i % cols.len()];
            let col = rgba(r, g, b, alpha);
            c.save();
            c.translate(x, y);
            c.scale(0.85, 0.85);
            if i % 2 == 0 {
                c.rotate_deg(-15.0);
                c.draw_ellipse_center(0.0, 0.0, 3.8, 2.8, Some(&Brush::Solid(col)), None);
                c.rotate_deg(15.0);
                c.draw_line(2.4, -1.0, 2.4, -13.0, Pen::square(col, 1.8));
                let mut flag = CurvePath::from_point(2.4, -13.0);
                flag.cubic_to(7.0, -11.0, 8.0, -7.0, 6.0, -4.0);
                c.draw_path(&flag, None, Some(Pen::square(col, 1.8)));
            } else {
                for (ox, oy) in [(-5.0f32, 1.5f32), (5.0, 0.0)] {
                    c.save();
                    c.translate(ox, oy);
                    c.rotate_deg(-15.0);
                    c.draw_ellipse_center(0.0, 0.0, 3.2, 2.4, Some(&Brush::Solid(col)), None);
                    c.restore();
                }
                c.draw_line(-3.2, 0.0, -3.2, -11.0, Pen::square(col, 1.8));
                c.draw_line(6.8, -1.5, 6.8, -12.5, Pen::square(col, 1.8));
                c.draw_line(-3.2, -11.0, 6.8, -12.5, Pen::square(col, 2.6));
            }
            c.restore();
        }
    }

    if let Some(t_g) = pose.glint {
        let ph = (t_g * 1.6) % 1.0;
        if ph < 0.6 {
            let gs = (ph / 0.6 * PI).sin();
            c.draw_path(
                &star_path(112.0, 60.0, 5.5 * gs),
                Some(&Brush::Solid(hex("#FFF4A3"))),
                Some(pen(Color::WHITE, 1.2)),
            );
        }
    }

    if pose.push_power > 0.1 {
        c.save();
        let lp = pen(rgba(140, 190, 255, 210), 2.2);
        for (ox, oy, l) in [(122.0, 106.0, 16.0), (128.0, 115.0, 22.0), (123.0, 125.0, 14.0)] {
            c.draw_line(ox, oy, ox + l, oy, lp);
        }
        let dust = Brush::Solid(rgba(220, 210, 195, 150));
        c.draw_ellipse_center(46.0, FLOOR - 5.0, 7.0, 5.0, Some(&dust), None);
        c.draw_ellipse_center(38.0, FLOOR - 3.0, 5.0, 4.0, Some(&dust), None);
        c.restore();
    }

    if let Some(t_w) = pose.water {
        c.save();
        c.draw_rounded_rect(
            RectF::new(60.0, 137.0, 40.0, 11.0),
            5.0,
            5.0,
            Some(&Brush::Solid(hex("#D6ECFF"))),
            Some(pen(hex("#5A90C0"), 1.8)),
        );
        c.draw_rounded_rect(
            RectF::new(63.0, 139.0, 34.0, 6.0),
            3.0,
            3.0,
            Some(&Brush::Solid(rgba(59, 158, 255, 230))),
            None,
        );
        for i in 0..3 {
            let age = (t_w * 1.6 + i as f32 * 0.33) % 1.0;
            let cx = 70.0 + i as f32 * 10.0 + (age * 5.5 + i as f32).sin() * 3.0;
            let cy = 135.0 - age * 26.0;
            let alpha = (230.0 * (PI * age).sin()).clamp(0.0, 255.0) as u8;
            c.draw_ellipse_center(
                cx,
                cy,
                2.2 * (1.0 - age * 0.3),
                2.8 * (1.0 - age * 0.3),
                Some(&Brush::Solid(rgba(60, 175, 255, alpha))),
                None,
            );
        }
        c.restore();
    }

    if let Some(t_cr) = pose.crumbs {
        c.save();
        let cols = [(255, 169, 77), (255, 212, 59), (247, 103, 7)];
        for i in 0..5 {
            let age = (t_cr * 1.8 + i as f32 * 0.2) % 1.0;
            let cx = 80.0 + (i as f32 * 1.3).cos() * (14.0 + age * 8.0);
            let cy = 105.0 + (i as f32 * 1.5).sin() * (8.0 + age * 6.0);
            let (r, g, b) = cols[i % cols.len()];
            let alpha = (240.0 * (PI * age).sin()).clamp(0.0, 255.0) as u8;
            let rad = 1.6 + 0.8 * (1.0 - age);
            c.draw_ellipse_center(cx, cy, rad, rad, Some(&Brush::Solid(rgba(r, g, b, alpha))), None);
        }
        c.restore();
    }

    if let Some(t_b) = pose.bubbles {
        c.save();
        let cols = [(165, 243, 252), (244, 114, 182), (221, 214, 254), (186, 230, 253)];
        for i in 0..7 {
            let age = (t_b * 1.4 + i as f32 * 0.14) % 1.0;
            let cx = 80.0 + (t_b * 2.2 + i as f32 * 1.8).sin() * 48.0 + (i as f32 - 3.0) * 10.0;
            let cy = 135.0 - age * 85.0;
            let alpha = (220.0 * (PI * age).sin()).clamp(0.0, 255.0) as u8;
            let (r, g, b) = cols[i % cols.len()];
            let rad = 3.5 + 2.5 * (age * PI).sin();
            c.draw_ellipse_center(
                cx,
                cy,
                rad,
                rad,
                Some(&Brush::Solid(rgba(r, g, b, (alpha as f32 * 0.35) as u8))),
                Some(pen(rgba(r, g, b, alpha), 1.4)),
            );
            c.draw_ellipse_center(
                cx - rad * 0.35,
                cy - rad * 0.35,
                rad * 0.3,
                rad * 0.3,
                Some(&Brush::Solid(rgba(255, 255, 255, (alpha as f32 * 0.8) as u8))),
                None,
            );
        }
        c.restore();
    }
}

/// Kylie's suitcase with a paw sticker and a note; it holds her place while she visits a friend.
pub fn draw_suitcase(c: &mut Canvas<'_>, t: f32) {
    let line = hex("#6B4A3A");
    c.draw_ellipse_center(80.0, FLOOR - 1.0, 40.0, 6.0, Some(&Brush::Solid(rgba(60, 40, 30, 45))), None);
    c.draw_rounded_rect(RectF::new(66.0, 78.0, 28.0, 18.0), 7.0, 7.0, None, Some(pen(line, 5.0)));
    c.draw_rounded_rect(RectF::new(44.0, 90.0, 72.0, 54.0), 10.0, 10.0, Some(&Brush::Solid(hex("#E9A15B"))), Some(pen(line, 2.6)));
    for x in [54.0, 98.0] {
        c.draw_rect(RectF::new(x, 91.5, 8.0, 51.0), Some(&Brush::Solid(hex("#B8703A"))), None);
        c.draw_rounded_rect(RectF::new(x - 1.0, 104.0, 10.0, 8.0), 2.0, 2.0, Some(&Brush::Solid(hex("#FFE08A"))), Some(pen(line, 1.4)));
        c.draw_ellipse_center(x + 4.0, 145.0, 4.0, 3.0, Some(&Brush::Solid(line)), None);
    }
    // Paw sticker.
    c.draw_ellipse_center(80.0, 121.0, 12.0, 12.0, Some(&Brush::Solid(hex("#FFF6E6"))), Some(pen(line, 1.4)));
    let paw = Brush::Solid(hex("#E879A8"));
    c.draw_ellipse_center(80.0, 124.0, 5.0, 4.0, Some(&paw), None);
    for (x, y) in [(73.5, 118.5), (80.0, 115.0), (86.5, 118.5)] {
        c.draw_ellipse_center(x, y, 2.3, 2.5, Some(&paw), None);
    }
    // The note on the handle sways a little.
    c.save();
    c.translate(96.0, 82.0);
    c.rotate_deg(12.0 + (t * 1.6).sin() * 5.0);
    c.draw_rounded_rect(RectF::new(0.0, 0.0, 30.0, 22.0), 3.0, 3.0, Some(&Brush::Solid(hex("#FFFDF5"))), Some(pen(line, 1.8)));
    c.draw_path(&heart_path(15.0, 10.0, 5.0), Some(&Brush::Solid(hex("#FF6B8B"))), None);
    c.draw_line(8.0, 18.0, 22.0, 18.0, pen(hex("#C9B8A6"), 1.4));
    c.restore();
}

/// Egg stage: a pastel egg with the species' spots that wobbles gently and cracks near hatching.
/// `pct` is the progress through the egg stage (0..1); drawn in 160x160 base coordinates.
pub fn draw_egg(c: &mut Canvas<'_>, t: f32, char_id: &str, pct: f32) {
    let spot = hex(&crate::sprites::main_color(char_id));
    c.draw_ellipse_center(80.0, FLOOR - 1.0, 30.0, 6.0, Some(&Brush::Solid(rgba(60, 40, 30, 45))), None);
    c.save();
    // Soft rocking, plus a little shiver every 7 s (more eager the closer it is to hatching).
    let ph = t % 7.0;
    let shiver = if ph < 0.9 { (t * 21.0).sin() * (3.0 + 5.0 * pct) * (1.0 - ph / 0.9) } else { 0.0 };
    c.translate(80.0, FLOOR - 2.0);
    c.rotate_deg((t * 2.3).sin() * 3.0 + shiver);
    let (w, h) = (31.0, 82.0);
    let mut egg = CurvePath::from_point(0.0, 0.0);
    egg.cubic_to(-w * 1.1, 0.0, -w, -h * 0.75, 0.0, -h);
    egg.cubic_to(w, -h * 0.75, w * 1.1, 0.0, 0.0, 0.0);
    egg.close();
    let shell = Brush::Linear { x0: 0.0, y0: -h, x1: 0.0, y1: 0.0, stops: vec![(0.0, hex("#FFFBF2")), (1.0, hex("#FBE3D3"))] };
    c.draw_path(&egg, Some(&shell), Some(pen(hex("#B89C86"), 2.0)));
    let spot_col = Color::from_rgba(spot.red(), spot.green(), spot.blue(), 0.75).unwrap_or(spot);
    for (x, y, rx, ry) in [(-12.0, -22.0, 7.0, 5.0), (11.0, -40.0, 6.0, 5.0), (-7.0, -60.0, 5.0, 4.0), (14.0, -15.0, 4.0, 3.0), (-16.0, -45.0, 4.0, 3.5)] {
        c.draw_ellipse_center(x, y, rx, ry, Some(&Brush::Solid(spot_col)), None);
    }
    c.draw_ellipse_center(-10.0, -62.0, 4.0, 7.0, Some(&Brush::Solid(rgba(255, 255, 255, 170))), None);
    if pct > 0.7 {
        // Zigzag crack that grows over the last 30 % of the stage.
        let n = (((pct - 0.7) / 0.3) * 6.0).ceil().clamp(1.0, 6.0) as usize;
        let mut crack = CurvePath::from_point(-22.0, -44.0);
        for i in 1..=n {
            crack.line_to(-22.0 + i as f32 * 7.4, if i % 2 == 1 { -50.0 } else { -42.0 });
        }
        c.draw_path(&crack, None, Some(pen(hex("#8A6E5A"), 1.8)));
    }
    c.restore();
}
