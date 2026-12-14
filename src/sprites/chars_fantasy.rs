use std::f32::consts::PI;
use tiny_skia::Color;

use crate::gfx::{hex, rgba, Brush, Canvas, CurvePath, RectF};
use crate::sprites::effects::{draw_effects, draw_eye, draw_laptop, draw_shadow, heart_path, pen};
use crate::sprites::{mark_head, Pose};

pub fn spooky_float(pose: &Pose) -> f32 {
    (pose.t * 3.5).sin() * 6.5
}

// ======================================================================================
//  5) Drago (fantasy_drago)
// ======================================================================================

fn drago_paw(c: &mut Canvas<'_>, cx: f32, cy: f32, rot: f32) {
    let out = hex("#0E6251");
    c.save();
    c.translate(cx, cy);
    c.rotate_deg(rot);
    c.draw_ellipse(
        RectF::new(-8.5, -6.5, 17.0, 13.0),
        Some(&Brush::Solid(hex("#1ABC9C"))),
        Some(pen(out, 2.2)),
    );
    let horn = Brush::Solid(hex("#F1C40F"));
    for dx in [-4.2f32, 0.0, 4.2] {
        c.draw_polygon(
            &[(dx - 1.5, -3.5), (dx + 1.5, -3.5), (dx, -7.0)],
            Some(&horn),
            None,
        );
    }
    c.restore();
}

fn draw_drago_head(c: &mut Canvas<'_>, pose: &mut Pose) {
    let green = hex("#1ABC9C");
    let light = hex("#2ECC71");
    let out = hex("#0E6251");
    let belly = hex("#FFEAA7");
    let horn_col = hex("#F1C40F");

    c.save();
    c.translate(80.0 + pose.head_dx, 76.0 + pose.head_dy + 37.0);
    c.rotate_deg(pose.head_rot);
    c.translate(0.0, -37.0);
    mark_head(c, pose, 80.0, 76.0);

    for sign in [-1.0f32, 1.0] {
        let mut horn = CurvePath::from_point(sign * 26.0, -26.0);
        horn.quad_to(sign * 36.0, -56.0, sign * 46.0, -48.0);
        horn.quad_to(sign * 36.0, -38.0, sign * 22.0, -22.0);
        c.draw_path(&horn, Some(&Brush::Solid(horn_col)), Some(pen(out, 2.2)));
    }

    let grad = Brush::Radial {
        cx: -12.0,
        cy: -20.0,
        r: 72.0,
        stops: vec![(0.0, light), (1.0, green)],
    };
    c.draw_ellipse(RectF::new(-46.0, -37.0, 92.0, 74.0), Some(&grad), Some(pen(out, 2.6)));
    c.draw_ellipse(RectF::new(-16.0, 7.0, 32.0, 20.0), Some(&Brush::Solid(belly)), None);
    c.draw_ellipse_center(-5.0, 11.0, 1.8, 1.8, Some(&Brush::Solid(out)), None);
    c.draw_ellipse_center(5.0, 11.0, 1.8, 1.8, Some(&Brush::Solid(out)), None);

    if pose.blush > 0.0 {
        let a = (pose.blush.clamp(0.0, 1.0) * 150.0) as u8;
        for s in [-1.0f32, 1.0] {
            c.draw_ellipse(
                RectF::new(s * 31.0 - 8.5, 11.0, 17.0, 10.0),
                Some(&Brush::Solid(rgba(255, 118, 117, a))),
                None,
            );
        }
    }

    for s in [-1i32, 1] {
        let (cx, cy) = (s as f32 * 19.0, 4.0);
        if matches!(pose.eyes, "open" | "wide" | "work") {
            c.draw_ellipse(RectF::new(cx - 8.5, cy - 10.0, 17.0, 20.0), Some(&Brush::Solid(hex("#E67E22"))), None);
            c.draw_ellipse(RectF::new(cx - 7.0, cy - 8.5, 14.0, 17.0), Some(&Brush::Solid(hex("#F1C40F"))), None);
            c.draw_ellipse(RectF::new(cx - 3.0, cy - 9.0, 6.0, 18.0), Some(&Brush::Solid(hex("#2C3E50"))), None);
            c.draw_ellipse_center(cx - 2.5, cy - 4.0, 3.2, 3.2, Some(&Brush::Solid(Color::WHITE)), None);
        } else {
            draw_eye(c, cx, cy, pose.eyes, pose.look, s, 0.0);
        }
    }

    if pose.mouth == "w" || pose.mouth == "smile" {
        c.draw_arc_qt(RectF::new(-7.0, 15.0, 14.0, 8.0), 180 * 16, 180 * 16, pen(out, 2.0));
        c.draw_polygon(&[(-4.0, 15.0), (-1.0, 15.0), (-2.5, 18.0)], Some(&Brush::Solid(Color::WHITE)), None);
        c.draw_polygon(&[(1.0, 15.0), (4.0, 15.0), (2.5, 18.0)], Some(&Brush::Solid(Color::WHITE)), None);
    } else {
        c.draw_ellipse_center(0.0, 19.0, 3.5, 4.0, None, Some(pen(out, 2.0)));
    }
    c.restore();
}

pub fn draw_fantasy_drago(c: &mut Canvas<'_>, pose: &mut Pose) {
    let green = hex("#1ABC9C");
    let out = hex("#0E6251");
    let belly = hex("#FFEAA7");
    let horn = hex("#F1C40F");
    let wing_col = hex("#A3E4D7");

    draw_shadow(c, pose, 0.0, 74.0);
    c.save();
    c.translate(pose.dx, pose.dy);
    let (px, py) = pose.pivot;
    c.translate(px, py);
    c.rotate_deg(pose.rot);
    c.scale(pose.sx, pose.sy);
    c.translate(-px, -py);

    let wing_flap = (pose.t * 10.0).sin() * 12.0;
    for (sign, wx) in [(-1.0f32, 46.0f32), (1.0, 114.0)] {
        c.save();
        c.translate(wx, 92.0);
        c.rotate_deg(sign * (25.0 + wing_flap));
        let mut wing = CurvePath::from_point(0.0, 0.0);
        wing.cubic_to(sign * 20.0, -28.0, sign * 36.0, -20.0, sign * 34.0, 0.0);
        wing.cubic_to(sign * 24.0, 8.0, sign * 14.0, 6.0, 0.0, 0.0);
        c.draw_path(&wing, Some(&Brush::Solid(wing_col)), Some(pen(out, 2.2)));
        c.draw_line(0.0, 0.0, sign * 28.0, -20.0, pen(out, 1.8));
        c.restore();
    }

    let a = pose.tail;
    let mut tail = CurvePath::from_point(58.0, 132.0);
    tail.cubic_to(24.0, 140.0, 6.0 - 8.0 * a, 104.0, 24.0 - 13.0 * a, 76.0);
    pose.tail_path = Some(tail.clone());
    c.draw_path(&tail, None, Some(pen(out, 14.5)));
    c.draw_path(&tail, None, Some(pen(green, 10.5)));
    let (tx, ty) = tail.point_at_percent(1.0);
    c.draw_polygon(
        &[(tx, ty - 9.0), (tx - 9.0, ty + 6.0), (tx + 9.0, ty + 6.0)],
        Some(&Brush::Solid(horn)),
        Some(pen(out, 2.0)),
    );

    c.draw_ellipse(RectF::new(47.0, 100.0, 66.0, 47.5), Some(&Brush::Solid(green)), Some(pen(out, 2.6)));
    c.draw_ellipse(RectF::new(61.0, 114.0, 38.0, 30.0), Some(&Brush::Solid(belly)), None);
    let sp = pen(hex("#E67E22"), 1.8);
    c.draw_line(69.0, 122.0, 91.0, 122.0, sp);
    c.draw_line(68.0, 129.0, 92.0, 129.0, sp);
    c.draw_line(72.0, 136.0, 88.0, 136.0, sp);

    if !pose.laptop {
        if pose.paws_up {
            drago_paw(c, 44.0, 100.0, -35.0);
            drago_paw(c, 116.0, 100.0, 35.0);
        } else {
            drago_paw(c, 65.0, 143.0 - pose.paw_l, 0.0);
            drago_paw(c, 95.0, 143.0 - pose.paw_r, 0.0);
        }
    }

    draw_drago_head(c, pose);
    draw_laptop(c, pose, drago_paw);
    c.restore();
    draw_effects(c, pose);
}

// ======================================================================================
//  6) Byte (fantasy_byte)
// ======================================================================================

fn byte_paw(c: &mut Canvas<'_>, cx: f32, cy: f32, rot: f32) {
    c.save();
    c.translate(cx, cy);
    c.rotate_deg(rot);
    c.draw_rounded_rect(
        RectF::new(-7.5, -6.5, 15.0, 13.0),
        4.0,
        4.0,
        Some(&Brush::Solid(hex("#D8DEE9"))),
        Some(pen(hex("#3B4252"), 2.0)),
    );
    c.draw_ellipse_center(0.0, 0.0, 2.5, 2.5, Some(&Brush::Solid(hex("#00F2FE"))), None);
    c.restore();
}

fn draw_byte_head(c: &mut Canvas<'_>, pose: &mut Pose) {
    let metal = hex("#ECEFF4");
    let cyan = hex("#00F2FE");
    let mag = hex("#FF007F");
    let out = hex("#3B4252");

    c.save();
    c.translate(80.0 + pose.head_dx, 76.0 + pose.head_dy + 37.0);
    c.rotate_deg(pose.head_rot);
    c.translate(0.0, -37.0);
    mark_head(c, pose, 80.0, 76.0);

    c.draw_line(0.0, -36.0, 0.0, -52.0, pen(out, 2.5));
    let pulse = 0.5 + 0.5 * (pose.t * 6.0).sin();
    c.draw_ellipse_center(
        0.0,
        -54.0,
        5.5 + pulse * 1.5,
        5.5 + pulse * 1.5,
        Some(&Brush::Solid(rgba(0, 242, 254, (180.0 + 75.0 * pulse) as u8))),
        None,
    );
    c.draw_ellipse_center(-1.0, -55.0, 1.8, 1.8, Some(&Brush::Solid(Color::WHITE)), None);

    for sign in [-1.0f32, 1.0] {
        c.draw_rounded_rect(
            RectF::new(sign * 48.0 - 4.0, -14.0, 8.0, 24.0),
            3.0,
            3.0,
            Some(&Brush::Solid(hex("#D8DEE9"))),
            Some(pen(out, 2.2)),
        );
        c.draw_rounded_rect(
            RectF::new(sign * 48.0 - 2.0, -9.0, 4.0, 14.0),
            2.0,
            2.0,
            Some(&Brush::Solid(cyan)),
            None,
        );
    }

    c.draw_rounded_rect(
        RectF::new(-46.0, -36.0, 92.0, 72.0),
        16.0,
        16.0,
        Some(&Brush::Solid(metal)),
        Some(pen(out, 2.6)),
    );
    c.draw_rounded_rect(
        RectF::new(-37.0, -22.0, 74.0, 46.0),
        10.0,
        10.0,
        Some(&Brush::Solid(hex("#1E272C"))),
        Some(pen(hex("#1A1D24"), 2.2)),
    );
    c.draw_polygon(
        &[(-34.0, -19.0), (-12.0, -19.0), (-24.0, 21.0), (-34.0, 21.0)],
        Some(&Brush::Solid(rgba(255, 255, 255, 30))),
        None,
    );

    let eye_col = if pose.eyes == "heart" || pose.blush > 0.8 {
        mag
    } else {
        cyan
    };
    let ep = pen(eye_col, 2.8);
    for s in [-1.0f32, 1.0] {
        let (cx, cy) = (s * 18.0, 0.0);
        match pose.eyes {
            "happy" | "smile" => {
                c.draw_arc_qt(RectF::new(cx - 7.0, cy - 6.0, 14.0, 12.0), 0, 180 * 16, ep);
            }
            "blink" => {
                c.draw_line(cx - 7.0, cy, cx + 7.0, cy, ep);
            }
            "wide" => {
                c.draw_ellipse_center(cx, cy, 7.0, 7.0, None, Some(ep));
            }
            "work" => {
                c.draw_rect(RectF::new(cx - 6.0, cy - 6.0, 12.0, 12.0), None, Some(ep));
                c.draw_line(cx - 3.0, cy, cx + 3.0, cy, ep);
            }
            "heart" => {
                c.draw_path(&heart_path(cx, cy - 2.0, 3.8), Some(&Brush::Solid(mag)), None);
            }
            _ => {
                c.draw_rounded_rect(
                    RectF::new(cx - 7.0, cy - 6.0, 14.0, 12.0),
                    3.0,
                    3.0,
                    Some(&Brush::Solid(eye_col)),
                    None,
                );
                c.draw_ellipse_center(
                    cx - 2.0,
                    cy - 2.0,
                    2.0,
                    2.0,
                    Some(&Brush::Solid(rgba(255, 255, 255, 220))),
                    None,
                );
            }
        }
    }

    let a = (150.0 * pose.blush.clamp(0.2, 1.0)) as u8;
    for s in [-1.0f32, 1.0] {
        c.draw_rect(
            RectF::new(s * 27.0 - 4.0, 14.0, 8.0, 3.0),
            Some(&Brush::Solid(rgba(0, 242, 254, a))),
            None,
        );
    }
    c.restore();
}

pub fn draw_fantasy_byte(c: &mut Canvas<'_>, pose: &mut Pose) {
    let metal = hex("#ECEFF4");
    let cyan = hex("#00F2FE");
    let out = hex("#3B4252");

    draw_shadow(c, pose, 0.0, 74.0);
    c.save();
    c.translate(pose.dx, pose.dy);
    let (px, py) = pose.pivot;
    c.translate(px, py);
    c.rotate_deg(pose.rot);
    c.scale(pose.sx, pose.sy);
    c.translate(-px, -py);

    let hp = 0.5 + 0.5 * (pose.t * 8.0).sin();
    c.draw_ellipse(
        RectF::new(64.0, 144.0, 32.0, 7.0),
        Some(&Brush::Solid(rgba(0, 242, 254, (80.0 + 70.0 * hp) as u8))),
        None,
    );
    c.draw_rounded_rect(
        RectF::new(50.0, 101.0, 60.0, 45.0),
        14.0,
        14.0,
        Some(&Brush::Solid(metal)),
        Some(pen(out, 2.6)),
    );
    c.draw_line(58.0, 114.0, 102.0, 114.0, pen(cyan, 2.0));
    c.draw_ellipse_center(80.0, 128.0, 5.5, 5.5, Some(&Brush::Solid(hex("#2ED573"))), None);
    c.draw_ellipse_center(79.0, 126.5, 1.8, 1.8, Some(&Brush::Solid(Color::WHITE)), None);

    if !pose.laptop {
        if pose.paws_up {
            byte_paw(c, 44.0, 100.0, -35.0);
            byte_paw(c, 116.0, 100.0, 35.0);
        } else {
            byte_paw(c, 65.0, 143.0 - pose.paw_l, 0.0);
            byte_paw(c, 95.0, 143.0 - pose.paw_r, 0.0);
        }
    }

    draw_byte_head(c, pose);
    draw_laptop(c, pose, byte_paw);
    c.restore();
    draw_effects(c, pose);
}

// ======================================================================================
//  7) Spooky (fantasy_spooky)
// ======================================================================================

fn spooky_hand(c: &mut Canvas<'_>, cx: f32, cy: f32, rot: f32) {
    c.save();
    c.translate(cx, cy);
    c.rotate_deg(rot);
    c.draw_ellipse(
        RectF::new(-7.0, -6.0, 14.0, 12.0),
        Some(&Brush::Solid(rgba(220, 225, 255, 220))),
        Some(pen(hex("#5352ED"), 2.0)),
    );
    c.restore();
}

pub fn draw_fantasy_spooky(c: &mut Canvas<'_>, pose: &mut Pose) {
    let out = hex("#5352ED");
    let float_y = spooky_float(pose);
    draw_shadow(c, pose, float_y + 8.0, 64.0);

    c.save();
    c.translate(pose.dx, pose.dy + float_y);
    let (px, py) = pose.pivot;
    c.translate(px, py);
    c.rotate_deg(pose.rot * 0.7);
    c.scale(pose.sx, pose.sy);
    c.translate(-px, -py);

    c.save();
    c.translate(pose.head_dx, pose.head_dy);
    mark_head(c, pose, 0.0, 0.0);
    c.restore();

    for (i, (r, g, b)) in [(112u8, 161u8, 255u8), (255, 118, 117)].iter().enumerate() {
        let w_ang = pose.t * 2.2 + i as f32 * PI;
        let wx = 80.0 + w_ang.cos() * 48.0;
        let wy = 96.0 + w_ang.sin() * 22.0;
        c.draw_ellipse_center(wx, wy, 6.5, 6.5, Some(&Brush::Solid(rgba(*r, *g, *b, 140))), None);
        c.draw_ellipse_center(wx - 1.0, wy - 1.0, 2.2, 2.2, Some(&Brush::Solid(Color::WHITE)), None);
    }

    let mut body = CurvePath::from_point(44.0, 88.0);
    body.cubic_to(42.0, 42.0, 118.0, 42.0, 116.0, 88.0);
    body.cubic_to(116.0, 118.0, 118.0, 136.0, 114.0, 142.0);
    let wave = (pose.t * 5.0).sin() * 3.5;
    body.quad_to(102.0, 138.0 + wave, 92.0, 144.0);
    body.quad_to(80.0, 137.0 - wave, 68.0, 144.0);
    body.quad_to(56.0, 138.0 + wave, 46.0, 142.0);
    body.cubic_to(42.0, 136.0, 44.0, 118.0, 44.0, 88.0);

    let grad = Brush::Linear {
        x0: 80.0,
        y0: 40.0,
        x1: 80.0,
        y1: 146.0,
        stops: vec![
            (0.0, rgba(235, 238, 255, 240)),
            (0.5, rgba(184, 181, 255, 235)),
            (1.0, rgba(112, 161, 255, 220)),
        ],
    };
    c.draw_path(&body, Some(&grad), Some(pen(out, 2.6)));

    if !pose.laptop {
        if pose.paws_up {
            spooky_hand(c, 42.0, 98.0, -25.0);
            spooky_hand(c, 118.0, 98.0, 25.0);
        } else {
            spooky_hand(c, 50.0, 118.0 + (pose.t * 4.0).sin() * 3.0, 0.0);
            spooky_hand(c, 110.0, 118.0 - (pose.t * 4.0).sin() * 3.0, 0.0);
        }
    }

    c.save();
    c.translate(87.0, 55.0);
    c.rotate_deg(18.0);
    let mut hat = CurvePath::from_point(-16.0, 0.0);
    hat.line_to(16.0, 0.0);
    hat.quad_to(4.0, -14.0, 0.0, -28.0);
    hat.quad_to(-6.0, -14.0, -16.0, 0.0);
    c.draw_path(&hat, Some(&Brush::Solid(out)), Some(pen(out, 2.0)));
    c.draw_line(-12.0, -2.0, 12.0, -2.0, pen(hex("#FFD32A"), 1.8));
    c.restore();

    for s in [-1i32, 1] {
        let cx = 80.0 + s as f32 * 18.0 + pose.head_dx;
        let cy = 82.0 + pose.head_dy;
        draw_eye(c, cx, cy, pose.eyes, pose.look, s, 0.0);
    }

    if pose.blush > 0.0 {
        let a = (pose.blush.clamp(0.0, 1.0) * 160.0) as u8;
        for s in [-1.0f32, 1.0] {
            c.draw_ellipse_center(
                80.0 + s * 27.0 + pose.head_dx,
                90.0 + pose.head_dy,
                6.5,
                4.5,
                Some(&Brush::Solid(rgba(255, 118, 117, a))),
                None,
            );
        }
    }

    let mp = pen(out, 2.0);
    let mx = 80.0 + pose.head_dx;
    let my = 92.0 + pose.head_dy;
    if pose.mouth == "smile" {
        c.draw_arc_qt(RectF::new(mx - 6.0, my - 3.0, 12.0, 9.0), 180 * 16, 180 * 16, mp);
    } else if pose.mouth == "o" {
        c.draw_ellipse_center(mx, my + 3.0, 3.0, 4.0, None, Some(mp));
    } else {
        c.draw_arc_qt(RectF::new(mx - 7.0, my - 2.0, 7.0, 5.0), 180 * 16, 180 * 16, mp);
        c.draw_arc_qt(RectF::new(mx, my - 2.0, 7.0, 5.0), 180 * 16, 180 * 16, mp);
    }

    draw_laptop(c, pose, spooky_hand);
    c.restore();
    draw_effects(c, pose);
}

// ======================================================================================
//  8) Lotti (fantasy_axolotl)
// ======================================================================================

fn axolotl_paw(c: &mut Canvas<'_>, cx: f32, cy: f32, rot: f32) {
    c.save();
    c.translate(cx, cy);
    c.rotate_deg(rot);
    c.draw_ellipse(
        RectF::new(-8.5, -6.5, 17.0, 13.0),
        Some(&Brush::Solid(hex("#FFADC6"))),
        Some(pen(hex("#9E2A5B"), 2.2)),
    );
    let light = Brush::Solid(hex("#FFA1C5"));
    for dx in [-4.5f32, -1.5, 1.5, 4.5] {
        c.draw_ellipse(RectF::new(dx - 1.2, -4.5, 2.4, 2.4), Some(&light), None);
    }
    c.restore();
}

fn draw_axolotl_head(c: &mut Canvas<'_>, pose: &mut Pose) {
    let pink = hex("#FFADC6");
    let light = hex("#FFDCE8");
    let out = hex("#9E2A5B");
    let gill = hex("#FF3377");
    let gill_l = hex("#FFA1C5");

    c.save();
    c.translate(80.0 + pose.head_dx, 76.0 + pose.head_dy + 37.0);
    c.rotate_deg(pose.head_rot);
    c.translate(0.0, -37.0);
    mark_head(c, pose, 80.0, 76.0);

    for sign in [-1.0f32, 1.0] {
        let ear_rot = (if sign < 0.0 { pose.ear_l } else { pose.ear_r }) * 1.2;
        let wiggle = (pose.t * 8.0).sin() * 4.0;
        let gills = [
            (-32.0 + ear_rot + wiggle, 28.0f32, -18.0f32),
            (ear_rot * 0.8, 32.0, -6.0),
            (28.0 + ear_rot * 0.6 - wiggle, 26.0, 6.0),
        ];
        for (base_ang, length, y_off) in gills {
            c.save();
            c.translate(sign * 36.0, y_off);
            c.rotate_deg(sign * base_ang);
            let mut stem = CurvePath::from_point(0.0, 0.0);
            stem.cubic_to(sign * (length * 0.5), -4.0, sign * (length * 0.8), -1.0, sign * length, 0.0);
            c.draw_path(&stem, None, Some(pen(out, 4.2)));
            c.draw_path(&stem, None, Some(pen(gill, 2.8)));
            for frac in [0.35f32, 0.65, 0.95] {
                let fx = sign * length * frac;
                c.draw_ellipse_center(fx, -3.2, 2.2, 3.2, Some(&Brush::Solid(gill_l)), None);
                c.draw_ellipse_center(fx, 3.2, 2.2, 3.2, Some(&Brush::Solid(gill_l)), None);
            }
            c.draw_ellipse_center(sign * length, 0.0, 1.8, 1.8, Some(&Brush::Solid(Color::WHITE)), None);
            c.restore();
        }
    }

    let grad = Brush::Radial {
        cx: -10.0,
        cy: -18.0,
        r: 75.0,
        stops: vec![(0.0, light), (1.0, pink)],
    };
    c.draw_ellipse(RectF::new(-48.0, -36.0, 96.0, 72.0), Some(&grad), Some(pen(out, 2.6)));

    if pose.blush > 0.0 {
        let a = (pose.blush.clamp(0.3, 1.0) * 165.0) as u8;
        for s in [-1.0f32, 1.0] {
            c.draw_ellipse(
                RectF::new(s * 32.0 - 9.0, 8.0, 18.0, 11.0),
                Some(&Brush::Solid(rgba(255, 99, 146, a))),
                None,
            );
        }
    }

    for s in [-1i32, 1] {
        let (cx, cy) = (s as f32 * 21.0, 2.0);
        if matches!(pose.eyes, "open" | "wide" | "work") {
            c.draw_ellipse(RectF::new(cx - 7.0, cy - 8.0, 14.0, 16.0), Some(&Brush::Solid(hex("#2C1820"))), None);
            c.draw_ellipse_center(cx - 2.2, cy - 3.5, 3.2, 3.2, Some(&Brush::Solid(Color::WHITE)), None);
            c.draw_ellipse_center(cx + 2.5, cy + 2.0, 1.8, 1.8, Some(&Brush::Solid(Color::WHITE)), None);
        } else {
            draw_eye(c, cx, cy, pose.eyes, pose.look, s, 0.0);
        }
    }

    let mp = pen(out, 2.0);
    if pose.mouth == "o" {
        c.draw_ellipse_center(0.0, 16.0, 3.5, 4.2, None, Some(mp));
    } else if pose.mouth == "sad" {
        c.draw_arc_qt(RectF::new(-8.0, 16.0, 16.0, 8.0), 0, 180 * 16, mp);
    } else {
        let mut smile = CurvePath::from_point(-10.0, 14.0);
        smile.quad_to(0.0, 20.0, 10.0, 14.0);
        c.draw_path(&smile, None, Some(mp));
        c.draw_line(-11.0, 13.0, -9.0, 15.0, mp);
        c.draw_line(11.0, 13.0, 9.0, 15.0, mp);
    }
    c.restore();
}

pub fn draw_fantasy_axolotl(c: &mut Canvas<'_>, pose: &mut Pose) {
    let pink = hex("#FFADC6");
    let out = hex("#9E2A5B");
    let belly = hex("#FFF0F5");
    let fin_col = rgba(255, 140, 185, 160);

    draw_shadow(c, pose, 0.0, 74.0);
    c.save();
    c.translate(pose.dx, pose.dy);
    let (px, py) = pose.pivot;
    c.translate(px, py);
    c.rotate_deg(pose.rot);
    c.scale(pose.sx, pose.sy);
    c.translate(-px, -py);

    let wag = if pose.tail == 0.0 {
        (pose.t * 14.0).sin() * 0.8
    } else {
        pose.tail
    };
    let mut fin = CurvePath::from_point(54.0, 132.0);
    fin.cubic_to(24.0, 144.0, 10.0 - 12.0 * wag, 112.0, 18.0 - 16.0 * wag, 84.0);
    pose.tail_path = Some(fin.clone());
    fin.cubic_to(32.0 - 10.0 * wag, 88.0, 42.0, 118.0, 58.0, 126.0);
    c.draw_path(&fin, Some(&Brush::Solid(fin_col)), Some(pen(out, 2.0)));

    c.draw_ellipse(RectF::new(47.0, 100.0, 66.0, 47.5), Some(&Brush::Solid(pink)), Some(pen(out, 2.6)));
    c.draw_ellipse(RectF::new(60.0, 113.0, 40.0, 31.0), Some(&Brush::Solid(belly)), None);

    if !pose.laptop {
        if pose.paws_up {
            axolotl_paw(c, 44.0, 100.0, -35.0);
            axolotl_paw(c, 116.0, 100.0, 35.0);
        } else {
            axolotl_paw(c, 65.0, 143.0 - pose.paw_l, 0.0);
            axolotl_paw(c, 95.0, 143.0 - pose.paw_r, 0.0);
        }
    }

    let mut collar = CurvePath::from_point(53.0, 107.0);
    collar.quad_to(80.0, 129.0, 107.0, 107.0);
    c.draw_path(&collar, None, Some(pen(out, 7.5)));
    c.draw_path(&collar, None, Some(pen(hex("#FF70A6"), 4.5)));
    let bx = 80.0 + pose.bell;
    c.draw_path(
        &heart_path(bx, 121.0, 4.2),
        Some(&Brush::Solid(hex("#FFD700"))),
        Some(pen(out, 1.6)),
    );

    draw_axolotl_head(c, pose);
    draw_laptop(c, pose, axolotl_paw);
    c.restore();
    draw_effects(c, pose);
}
