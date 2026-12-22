use tiny_skia::Color;

use crate::gfx::{crescent_moon_path, hex, rgb, rgba, Brush, Canvas, CurvePath, RectF};
use crate::sprites::effects::{
    black_fur, draw_effects, draw_eye, draw_laptop, draw_paw, draw_shadow, mouth, nose, orange,
    outline, pen, pink, stripe, tabby, whisker, white_fur, white_shade,
};
use crate::sprites::patterns::{draw_mark, Mark};
use crate::sprites::{mark_head, Pose, FLOOR};

// ======================================================================================
//  1) Katze Kylie (cat_mochi)
// ======================================================================================

fn draw_mochi_tail(c: &mut Canvas<'_>, pose: &mut Pose) {
    let mut path = if pose.tail_curl {
        let mut p = CurvePath::from_point(54.0, 140.0);
        p.cubic_to(36.0, 150.0, 100.0, 153.0, 116.0, 142.0);
        p
    } else {
        let a = pose.tail;
        let mut p = CurvePath::from_point(58.0, 132.0);
        p.cubic_to(
            24.0,
            140.0,
            6.0 - 8.0 * a,
            104.0,
            26.0 - 13.0 * a,
            72.0 - 8.0 * a.abs(),
        );
        p
    };
    let _ = &mut path;
    pose.tail_path = Some(path.clone());
    c.draw_path(&path, None, Some(pen(outline(), 14.5)));
    c.draw_path(&path, None, Some(pen(tabby(), 10.5)));

    for frac in [0.24f32, 0.40, 0.56, 0.72, 0.86] {
        let ((px, py), angle) = path.point_and_angle_at_percent(frac);
        c.save();
        c.translate(px, py);
        c.rotate_deg(-angle + 90.0);
        c.draw_line(-4.5, 0.0, 4.5, 0.0, pen(stripe(), 3.2));
        c.restore();
    }

    let (ex, ey) = path.point_at_percent(1.0);
    c.draw_ellipse_center(
        ex,
        ey,
        5.4,
        5.4,
        Some(&Brush::Solid(stripe())),
        Some(pen(outline(), 2.0)),
    );
}

fn draw_mochi_ear(c: &mut Canvas<'_>, sign: f32, rot: f32) {
    let bx = sign * 30.0;
    let by = -22.0;
    c.save();
    c.translate(bx, by);
    c.rotate_deg(rot);
    c.translate(-bx, -by);

    let mut outer = CurvePath::from_point(sign * 43.0, -11.0);
    outer.quad_to(sign * 42.0, -34.0, sign * 38.5, -49.0);
    outer.quad_to(sign * 37.0, -52.0, sign * 34.5, -48.0);
    outer.quad_to(sign * 20.0, -41.0, sign * 9.0, -31.0);
    outer.close();

    let mut inner = CurvePath::from_point(sign * 37.0, -17.0);
    inner.quad_to(sign * 36.5, -31.0, sign * 35.0, -40.5);
    inner.quad_to(sign * 33.5, -42.5, sign * 32.0, -39.5);
    inner.quad_to(sign * 23.0, -35.0, sign * 17.0, -29.0);
    inner.close();

    let ear_col = if sign < 0.0 { orange() } else { tabby() };
    c.draw_path(&outer, Some(&Brush::Solid(ear_col)), Some(pen(outline(), 2.6)));
    c.draw_path(&inner, Some(&Brush::Solid(pink())), None);
    c.draw_polygon(
        &[
            (sign * 26.0, -24.0),
            (sign * 33.0, -33.0),
            (sign * 28.0, -20.0),
        ],
        Some(&Brush::Solid(white_fur())),
        None,
    );
    c.restore();
}

fn draw_mochi_head(c: &mut Canvas<'_>, pose: &mut Pose) {
    c.save();
    c.translate(80.0 + pose.head_dx, 76.0 + pose.head_dy + 37.0);
    c.rotate_deg(pose.head_rot);
    c.translate(0.0, -37.0);
    mark_head(c, pose, 80.0, 76.0);

    draw_mochi_ear(c, -1.0, pose.ear_l);
    draw_mochi_ear(c, 1.0, pose.ear_r);

    let head_rect = RectF::new(-46.0, -37.0, 92.0, 74.0);
    let mut head_path = CurvePath::new();
    head_path.add_ellipse(head_rect);

    c.draw_path(
        &head_path,
        Some(&Brush::Solid(white_fur())),
        Some(pen(outline(), 2.6)),
    );

    c.save();
    c.set_clip_path(&head_path);
    c.draw_ellipse(
        RectF::new(-48.0, -38.0, 44.0, 52.0),
        Some(&Brush::Solid(orange())),
        None,
    );
    c.draw_ellipse(
        RectF::new(-8.0, -40.0, 56.0, 54.0),
        Some(&Brush::Solid(tabby())),
        None,
    );
    let sp = pen(stripe(), 2.4);
    c.draw_line(4.0, -35.0, 2.0, -22.0, sp);
    c.draw_line(12.0, -34.0, 9.0, -21.0, sp);
    c.draw_line(20.0, -31.0, 16.0, -20.0, sp);
    c.draw_line(32.0, -4.0, 43.0, -8.0, sp);
    c.draw_line(34.0, 3.0, 44.0, 1.0, sp);

    c.draw_ellipse(
        RectF::new(-3.5, -30.0, 7.0, 8.0),
        Some(&Brush::Solid(orange())),
        None,
    );
    c.draw_ellipse(
        RectF::new(-6.0, -22.0, 12.0, 30.0),
        Some(&Brush::Solid(white_fur())),
        None,
    );
    c.draw_ellipse(
        RectF::new(-20.0, 3.0, 40.0, 24.0),
        Some(&Brush::Solid(white_fur())),
        None,
    );
    c.restore();

    c.draw_ellipse(head_rect, None, Some(pen(outline(), 2.6)));

    if pose.blush > 0.0 {
        let a = (pose.blush.clamp(0.0, 1.0) * 140.0) as u8;
        let b = Brush::Solid(rgba(255, 118, 150, a));
        for s in [-1.0f32, 1.0] {
            c.draw_ellipse(RectF::new(s * 31.0 - 8.5, 10.5, 17.0, 10.0), Some(&b), None);
        }
    }

    let wp = pen(whisker(), 1.6);
    for s in [-1.0f32, 1.0] {
        for (y0, x1, y1, cdy) in [
            (13.0, 54.0, 8.0, 1.2),
            (18.0, 56.0, 18.0, 2.0),
            (23.0, 53.0, 28.0, 2.8),
        ] {
            let mut wpath = CurvePath::from_point(s * 41.0, y0);
            wpath.quad_to(s * (41.0 + x1) * 0.5, (y0 + y1) * 0.5 + cdy, s * x1, y1);
            c.draw_path(&wpath, None, Some(wp));
        }
    }

    for s in [-1i32, 1] {
        draw_eye(c, s as f32 * 19.0, 4.0, pose.eyes, pose.look, s, pose.blink_amount);
    }

    if pose.glasses {
        let lens = Brush::Solid(rgba(190, 225, 255, 70));
        let gp = pen(hex("#5B6C9D"), 2.4);
        for s in [-1.0f32, 1.0] {
            c.draw_ellipse_center(s * 19.0, 4.0, 14.5, 14.5, Some(&lens), Some(gp));
        }
        c.draw_line(-4.6, 2.0, 4.6, 2.0, gp);
        c.draw_line(-33.3, 0.0, -45.0, -3.0, gp);
        c.draw_line(33.3, 0.0, 45.0, -3.0, gp);
    }

    if pose.sunglasses {
        c.save();
        let sg_grad = Brush::Linear {
            x0: 0.0,
            y0: -6.0,
            x1: 0.0,
            y1: 16.0,
            stops: vec![(0.0, hex("#1D1F26")), (1.0, hex("#363B48"))],
        };
        for s in [-1.0f32, 1.0] {
            c.draw_polygon(
                &[
                    (s * 7.0, -2.0),
                    (s * 33.0, -2.0),
                    (s * 31.0, 14.0),
                    (s * 10.0, 15.0),
                ],
                Some(&sg_grad),
                Some(pen(hex("#18191D"), 2.6)),
            );
            c.draw_line(
                s * 14.0,
                2.0,
                s * 25.0,
                2.0,
                pen(rgba(255, 255, 255, 130), 1.8),
            );
        }
        c.draw_line(-8.0, 1.0, 8.0, 1.0, pen(hex("#FFD24D"), 2.4));
        c.draw_line(-33.0, 1.0, -44.0, -3.0, pen(hex("#FFD24D"), 2.0));
        c.draw_line(33.0, 1.0, 44.0, -3.0, pen(hex("#FFD24D"), 2.0));
        c.restore();
    }

    c.draw_polygon(
        &[(-3.6, 8.6), (3.6, 8.6), (0.0, 12.6)],
        Some(&Brush::Solid(nose())),
        None,
    );

    match pose.mouth {
        "w" => {
            let mp = pen(outline(), 1.9);
            c.draw_line(0.0, 12.8, 0.0, 14.4, mp);
            c.draw_arc_qt(RectF::new(-8.0, 11.6, 8.0, 6.4), 180 * 16, 180 * 16, mp);
            c.draw_arc_qt(RectF::new(0.0, 11.6, 8.0, 6.4), 180 * 16, 180 * 16, mp);
        }
        "smile" => {
            let mut mpath = CurvePath::from_point(-7.5, 13.6);
            mpath.cubic_to(-6.0, 23.5, 6.0, 23.5, 7.5, 13.6);
            mpath.close();
            c.draw_path(&mpath, Some(&Brush::Solid(mouth())), Some(pen(outline(), 1.8)));
            c.draw_ellipse_center(0.0, 19.6, 3.6, 2.4, Some(&Brush::Solid(pink())), None);
        }
        "o" => {
            c.draw_ellipse_center(
                0.0,
                18.0,
                3.3,
                4.4,
                Some(&Brush::Solid(mouth())),
                Some(pen(outline(), 1.7)),
            );
        }
        "sad" => {
            let mp = pen(outline(), 1.9);
            c.draw_line(0.0, 12.8, 0.0, 15.0, mp);
            c.draw_arc_qt(RectF::new(-5.5, 16.5, 11.0, 7.0), 0, 180 * 16, mp);
        }
        "yawn" => {
            let o = pose.mouth_open.max(0.3);
            c.draw_ellipse_center(0.0, 18.5 + 2.0 * o, 4.5 + 2.5 * o, 4.0 + 5.0 * o, Some(&Brush::Solid(mouth())), Some(pen(outline(), 1.8)));
            c.draw_ellipse_center(0.0, 21.0 + 5.0 * o, 3.0 + 1.5 * o, 1.8 + 1.4 * o, Some(&Brush::Solid(pink())), None);
        }
        _ => {}
    }

    if let Some(tear) = pose.tear {
        let ph = (tear * 0.9) % 1.0;
        let alpha = (235.0 * (1.0 - ph * 0.6)) as u8;
        c.draw_ellipse(
            RectF::new(-22.5, 14.0 + ph * 10.0, 7.0, 9.0),
            Some(&Brush::Solid(rgba(140, 205, 255, alpha))),
            None,
        );
    }
    if pose.sweat {
        let mut drop = CurvePath::from_point(40.0, -22.0);
        drop.cubic_to(34.0, -14.0, 35.0, -8.0, 40.0, -8.0);
        drop.cubic_to(45.0, -8.0, 46.0, -14.0, 40.0, -22.0);
        c.draw_path(
            &drop,
            Some(&Brush::Solid(rgba(170, 220, 255, 230))),
            Some(pen(hex("#6FB7F0"), 1.2)),
        );
    }
    c.restore();
}

pub fn draw_cat(c: &mut Canvas<'_>, pose: &mut Pose) {
    if pose.shadow > 0.02 {
        let w = 74.0 * (0.75 + 0.25 * pose.shadow);
        c.draw_ellipse(
            RectF::new(80.0 - w / 2.0, FLOOR - 4.5, w, 8.5),
            Some(&Brush::Solid(rgba(60, 30, 20, (48.0 * pose.shadow) as u8))),
            None,
        );
    }

    c.save();
    c.translate(pose.dx, pose.dy);
    let (px, py) = pose.pivot;
    c.translate(px, py);
    c.rotate_deg(pose.rot);
    c.scale(pose.sx, pose.sy);
    c.translate(-px, -py);

    if !pose.tail_curl {
        draw_mochi_tail(c, pose);
    }

    let body_rect = RectF::new(47.0, 100.0, 66.0, 47.5);
    let mut body_path = CurvePath::new();
    body_path.add_ellipse(body_rect);

    c.save();
    c.draw_path(
        &body_path,
        Some(&Brush::Solid(white_fur())),
        Some(pen(outline(), 2.6)),
    );
    c.set_clip_path(&body_path);
    c.draw_ellipse(
        RectF::new(44.0, 96.0, 32.0, 28.0),
        Some(&Brush::Solid(black_fur())),
        None,
    );
    c.draw_ellipse(
        RectF::new(55.0, 94.0, 26.0, 24.0),
        Some(&Brush::Solid(black_fur())),
        None,
    );
    let sp = pen(stripe(), 1.4);
    c.draw_line(53.0, 99.0, 49.0, 108.0, sp);
    c.draw_line(59.0, 97.0, 56.0, 109.0, sp);
    c.draw_line(65.0, 98.0, 63.0, 107.0, sp);

    c.draw_ellipse(
        RectF::new(75.0, 97.0, 34.0, 28.0),
        Some(&Brush::Solid(orange())),
        None,
    );
    c.draw_ellipse(
        RectF::new(86.0, 104.0, 24.0, 22.0),
        Some(&Brush::Solid(orange())),
        None,
    );
    c.draw_ellipse(
        RectF::new(56.0, 116.0, 48.0, 34.0),
        Some(&Brush::Solid(white_fur())),
        None,
    );
    c.draw_ellipse(
        RectF::new(64.0, 130.0, 32.0, 16.0),
        Some(&Brush::Solid(white_shade())),
        None,
    );
    c.restore();

    c.draw_path(&body_path, None, Some(pen(outline(), 2.6)));

    if pose.tail_curl {
        draw_mochi_tail(c, pose);
    }

    if !pose.laptop {
        if pose.wave_angle.is_some() || pose.groom_phase != 0.0 {
            draw_paw(c, 65.0, 143.0, 0.0);
        } else if pose.paws_up {
            draw_paw(c, 44.0, 100.0, -35.0);
            draw_paw(c, 116.0, 100.0, 35.0);
        } else {
            draw_paw(c, 65.0 + pose.paw_lx, 143.0 - pose.paw_l, -pose.paw_lx * 0.8);
            draw_paw(c, 95.0 + pose.paw_rx, 143.0 - pose.paw_r, -pose.paw_rx * 0.8);
        }
    }

    draw_mochi_head(c, pose);

    if !pose.laptop {
        if let Some(wa) = pose.wave_angle {
            draw_paw(c, 122.0, 86.0, wa);
        } else if pose.groom_phase != 0.0 {
            draw_paw(
                c,
                110.0,
                92.0 - pose.groom_phase.abs() * 10.0,
                -25.0 + pose.groom_phase * 18.0,
            );
        }
    }

    if pose.laptop {
        c.draw_rounded_rect(
            RectF::new(47.0, 113.0, 66.0, 29.0),
            6.0,
            6.0,
            Some(&Brush::Solid(hex("#D8DDE6"))),
            Some(pen(outline(), 2.4)),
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
            Some(pen(outline(), 2.2)),
        );
        let up_l = pose.typing.sin().max(0.0) * 4.0;
        let up_r = (-pose.typing.sin()).max(0.0) * 4.0;
        draw_paw(c, 66.0, 112.0 - up_l, 0.0);
        draw_paw(c, 94.0, 112.0 - up_r, 0.0);
    }

    c.restore();
    draw_effects(c, pose);
}

// ======================================================================================
//  2) Katze Luna (cat_luna)
// ======================================================================================

fn luna_paw(c: &mut Canvas<'_>, k: &CatColors, cx: f32, cy: f32, rot: f32) {
    c.save();
    c.translate(cx, cy);
    c.rotate_deg(rot);
    c.draw_ellipse(
        RectF::new(-8.5, -6.5, 17.0, 13.0),
        Some(&Brush::Solid(k.white)),
        Some(pen(k.out, 2.2)),
    );
    let pad = Brush::Solid(hex("#FDA7DF"));
    c.draw_ellipse(RectF::new(-3.0, -0.5, 6.0, 4.5), Some(&pad), None);
    for dx in [-4.2f32, 0.0, 4.2] {
        let y = if dx == 0.0 { -4.2 } else { -3.6 };
        c.draw_ellipse(RectF::new(dx - 1.1, y, 2.2, 2.2), Some(&pad), None);
    }
    c.restore();
}

fn draw_luna_eye(c: &mut Canvas<'_>, k: &CatColors, cx: f32, cy: f32, mode: &str, look: (f32, f32), side: i32) {
    let (top, bot, out) = (k.eye.0, k.eye.1, k.out);
    let (lx, ly) = look;
    match mode {
        "open" | "wide" | "sad" | "work" => {
            let (rx, ry) = if mode == "wide" {
                (9.6, 11.8)
            } else if mode == "work" {
                (8.4, 8.6)
            } else {
                (8.4, 10.4)
            };
            let ex = cx + lx * 2.6;
            let ey = cy + ly * 2.4;
            let grad = Brush::Linear {
                x0: ex,
                y0: ey - ry,
                x1: ex,
                y1: ey + ry,
                stops: vec![(0.0, top), (1.0, bot)],
            };
            c.draw_ellipse(RectF::new(ex - rx, ey - ry, rx * 2.0, ry * 2.0), Some(&grad), None);
            let big = if mode != "wide" { 3.6 } else { 4.2 };
            c.draw_ellipse_center(
                ex - 2.7 + lx * 0.8,
                ey - ry * 0.38,
                big,
                big,
                Some(&Brush::Solid(Color::WHITE)),
                None,
            );
            c.draw_ellipse_center(
                ex + 3.2 + lx * 0.4,
                ey + ry * 0.36,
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
                    pen(out, 2.4),
                );
            }
        }
        "blink" => {
            c.draw_ellipse(RectF::new(cx - 8.4, cy + 2.5, 16.8, 3.0), Some(&Brush::Solid(top)), None);
        }
        "sleep" => {
            c.draw_arc_qt(RectF::new(cx - 8.0, cy - 6.0, 16.0, 11.0), 180 * 16, 180 * 16, pen(top, 2.9));
        }
        "happy" => {
            c.draw_arc_qt(RectF::new(cx - 8.0, cy - 4.0, 16.0, 13.0), 0, 180 * 16, pen(bot, 3.1));
        }
        "heart" => {
            c.draw_path(
                &crate::sprites::effects::heart_path(cx, cy - 1.5, 4.2),
                Some(&Brush::Solid(bot)),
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

fn draw_luna_head(c: &mut Canvas<'_>, pose: &mut Pose, k: &CatColors) {
    let CatColors { black, light, out, white, .. } = *k;

    c.save();
    c.translate(80.0 + pose.head_dx, 76.0 + pose.head_dy + 37.0);
    c.rotate_deg(pose.head_rot);
    c.translate(0.0, -37.0);
    mark_head(c, pose, 80.0, 76.0);

    for (sign, rot) in [(-1.0f32, pose.ear_l), (1.0, pose.ear_r)] {
        let (bx, by) = (sign * 30.0, -22.0);
        c.save();
        c.translate(bx, by);
        c.rotate_deg(rot);
        c.translate(-bx, -by);
        c.draw_polygon(
            &[(sign * 43.0, -11.0), (sign * 38.0, -51.0), (sign * 9.0, -31.0)],
            Some(&Brush::Solid(black)),
            Some(pen(out, 2.6)),
        );
        c.draw_polygon(
            &[(sign * 37.0, -17.0), (sign * 34.5, -42.0), (sign * 17.0, -29.0)],
            Some(&Brush::Solid(k.ear)),
            None,
        );
        c.restore();
    }

    let grad = Brush::Radial {
        cx: -12.0,
        cy: -20.0,
        r: 72.0,
        stops: vec![(0.0, light), (1.0, black)],
    };
    c.draw_ellipse(
        RectF::new(-46.0, -37.0, 92.0, 74.0),
        Some(&grad),
        Some(pen(out, 2.6)),
    );
    draw_mark(c, k.mark, RectF::new(-46.0, -37.0, 92.0, 74.0), true, pen(out, 2.6));
    c.draw_ellipse(RectF::new(-14.0, 7.0, 28.0, 18.0), Some(&Brush::Solid(white)), None);

    if pose.blush > 0.0 {
        let a = (pose.blush.clamp(0.0, 1.0) * 140.0) as u8;
        for s in [-1.0f32, 1.0] {
            c.draw_ellipse(
                RectF::new(s * 31.0 - 8.5, 10.5, 17.0, 10.0),
                Some(&Brush::Solid(rgba(255, 110, 160, a))),
                None,
            );
        }
    }

    let wp = pen(rgba(180, 190, 205, 160), 1.5);
    for s in [-1.0f32, 1.0] {
        for (y0, x1, y1) in [(13.0, 54.0, 8.0), (18.0, 56.0, 18.0), (23.0, 53.0, 28.0)] {
            c.draw_line(s * 41.0, y0, s * x1, y1, wp);
        }
    }

    for s in [-1i32, 1] {
        draw_luna_eye(c, k, s as f32 * 19.0, 4.0, pose.eyes, pose.look, s);
    }

    if pose.glasses {
        let gp = pen(hex("#9BA4B5"), 2.4);
        let lens = Brush::Solid(rgba(190, 225, 255, 70));
        for s in [-1.0f32, 1.0] {
            c.draw_ellipse_center(s * 19.0, 4.0, 14.5, 14.5, Some(&lens), Some(gp));
        }
        c.draw_line(-4.6, 2.0, 4.6, 2.0, gp);
        c.draw_line(-33.3, 0.0, -45.0, -3.0, gp);
        c.draw_line(33.3, 0.0, 45.0, -3.0, gp);
    }

    if pose.sunglasses {
        c.save();
        let sg_grad = Brush::Linear {
            x0: 0.0,
            y0: -6.0,
            x1: 0.0,
            y1: 16.0,
            stops: vec![(0.0, hex("#1D1F26")), (1.0, hex("#363B48"))],
        };
        for s in [-1.0f32, 1.0] {
            c.draw_polygon(
                &[
                    (s * 7.0, -2.0),
                    (s * 33.0, -2.0),
                    (s * 31.0, 14.0),
                    (s * 10.0, 15.0),
                ],
                Some(&sg_grad),
                Some(pen(Color::BLACK, 2.6)),
            );
            c.draw_line(
                s * 14.0,
                2.0,
                s * 25.0,
                2.0,
                pen(rgba(255, 255, 255, 130), 1.8),
            );
        }
        c.draw_line(-8.0, 1.0, 8.0, 1.0, pen(hex("#DFE6E9"), 2.4));
        c.draw_line(-33.0, 1.0, -44.0, -3.0, pen(hex("#DFE6E9"), 2.0));
        c.draw_line(33.0, 1.0, 44.0, -3.0, pen(hex("#DFE6E9"), 2.0));
        c.restore();
    }

    c.draw_polygon(
        &[(-3.4, 8.6), (3.4, 8.6), (0.0, 12.6)],
        Some(&Brush::Solid(hex("#E84393"))),
        None,
    );

    match pose.mouth {
        "w" => {
            let mp = pen(out, 1.9);
            c.draw_line(0.0, 12.8, 0.0, 14.4, mp);
            c.draw_arc_qt(RectF::new(-8.0, 11.6, 8.0, 6.4), 180 * 16, 180 * 16, mp);
            c.draw_arc_qt(RectF::new(0.0, 11.6, 8.0, 6.4), 180 * 16, 180 * 16, mp);
        }
        "smile" => {
            let mut mpath = CurvePath::from_point(-7.5, 13.6);
            mpath.cubic_to(-6.0, 23.5, 6.0, 23.5, 7.5, 13.6);
            mpath.close();
            c.draw_path(&mpath, Some(&Brush::Solid(mouth())), Some(pen(out, 1.8)));
        }
        "o" => {
            c.draw_ellipse_center(0.0, 18.0, 3.3, 4.4, Some(&Brush::Solid(mouth())), Some(pen(out, 1.7)));
        }
        "sad" => {
            let mp = pen(out, 1.9);
            c.draw_line(0.0, 12.8, 0.0, 15.0, mp);
            c.draw_arc_qt(RectF::new(-5.5, 16.5, 11.0, 7.0), 0, 180 * 16, mp);
        }
        "yawn" => {
            let o = pose.mouth_open.max(0.3);
            c.draw_ellipse_center(0.0, 18.5 + 2.0 * o, 4.5 + 2.5 * o, 4.0 + 5.0 * o, Some(&Brush::Solid(mouth())), Some(pen(out, 1.8)));
            c.draw_ellipse_center(0.0, 21.0 + 5.0 * o, 3.0 + 1.5 * o, 1.8 + 1.4 * o, Some(&Brush::Solid(pink())), None);
        }
        _ => {}
    }
    c.restore();
}

/// Everything that can differ on this cat's body; Luna's own colours or an own animal's.
#[derive(Clone, Copy)]
pub struct CatColors {
    pub black: Color,
    pub light: Color,
    pub out: Color,
    pub white: Color,
    pub ear: Color,
    pub eye: (Color, Color),
    pub ribbon: Color,
    pub mark: Mark,
}

pub fn draw_cat_luna(c: &mut Canvas<'_>, pose: &mut Pose) {
    let luna = CatColors {
        black: hex("#22242D"),
        light: hex("#363A48"),
        out: hex("#121318"),
        white: hex("#F8F9FA"),
        ear: hex("#484B5B"),
        eye: (hex("#10AC84"), hex("#2ED573")),
        ribbon: hex("#6C5CE7"),
        mark: None,
    };
    draw_cat_body(c, pose, &luna);
}

pub fn draw_cat_body(c: &mut Canvas<'_>, pose: &mut Pose, k: &CatColors) {
    let CatColors { black, out, white, ribbon, .. } = *k;
    let moon_col = hex("#E0F2FE");

    draw_shadow(c, pose, 0.0, 74.0);
    c.save();
    c.translate(pose.dx, pose.dy);
    let (px, py) = pose.pivot;
    c.translate(px, py);
    c.rotate_deg(pose.rot);
    c.scale(pose.sx, pose.sy);
    c.translate(-px, -py);

    if !pose.tail_curl {
        let a = pose.tail;
        let mut path = CurvePath::from_point(58.0, 132.0);
        path.cubic_to(
            24.0,
            140.0,
            6.0 - 8.0 * a,
            104.0,
            26.0 - 13.0 * a,
            72.0 - 8.0 * a.abs(),
        );
        pose.tail_path = Some(path.clone());
        c.draw_path(&path, None, Some(pen(out, 14.5)));
        c.draw_path(&path, None, Some(pen(black, 10.5)));
        let (ex, ey) = path.point_at_percent(1.0);
        c.draw_ellipse_center(ex, ey, 5.6, 5.6, Some(&Brush::Solid(white)), Some(pen(out, 2.2)));
    }

    c.draw_ellipse(
        RectF::new(47.0, 100.0, 66.0, 47.5),
        Some(&Brush::Solid(black)),
        Some(pen(out, 2.6)),
    );
    draw_mark(c, k.mark, RectF::new(47.0, 100.0, 66.0, 47.5), false, pen(out, 2.6));
    let mut tux = CurvePath::from_point(66.0, 105.0);
    tux.line_to(94.0, 105.0);
    tux.quad_to(92.0, 135.0, 80.0, 142.0);
    tux.quad_to(68.0, 135.0, 66.0, 105.0);
    c.draw_path(&tux, Some(&Brush::Solid(white)), None);

    if !pose.laptop {
        if pose.paws_up {
            luna_paw(c, k, 44.0, 100.0, -35.0);
            luna_paw(c, k, 116.0, 100.0, 35.0);
        } else {
            luna_paw(c, k, 65.0, 143.0 - pose.paw_l, 0.0);
            luna_paw(c, k, 95.0, 143.0 - pose.paw_r, 0.0);
        }
    }

    let mut collar = CurvePath::from_point(53.0, 107.0);
    collar.quad_to(80.0, 129.0, 107.0, 107.0);
    c.draw_path(&collar, None, Some(pen(out, 8.0)));
    c.draw_path(&collar, None, Some(pen(ribbon, 5.0)));

    let bx = 80.0 + pose.bell;
    let crescent = crescent_moon_path(bx, 123.5, 5.5, bx + 1.25, 121.75, 4.75);
    c.draw_path(&crescent, Some(&Brush::Solid(moon_col)), Some(pen(out, 1.4)));

    draw_luna_head(c, pose, k);
    draw_laptop(c, pose, |c, x, y, r| luna_paw(c, k, x, y, r));
    c.restore();
    draw_effects(c, pose);
}

// ======================================================================================
//  3) Hund Hachi (dog_shiba)
// ======================================================================================

fn shiba_paw(c: &mut Canvas<'_>, k: &DogColors, cx: f32, cy: f32, rot: f32) {
    let DogColors { out, cream, .. } = *k;
    c.save();
    c.translate(cx, cy);
    c.rotate_deg(rot);
    c.draw_ellipse(RectF::new(-8.5, -6.5, 17.0, 13.0), Some(&Brush::Solid(cream)), Some(pen(out, 2.2)));
    let pad = Brush::Solid(hex("#FFAAA6"));
    c.draw_ellipse(RectF::new(-3.0, -0.5, 6.0, 4.5), Some(&pad), None);
    for dx in [-4.2f32, 0.0, 4.2] {
        let y = if dx == 0.0 { -4.2 } else { -3.6 };
        c.draw_ellipse(RectF::new(dx - 1.1, y, 2.2, 2.2), Some(&pad), None);
    }
    c.restore();
}

fn draw_shiba_head(c: &mut Canvas<'_>, pose: &mut Pose, k: &DogColors) {
    let DogColors { fur, light, out, cream, .. } = *k;

    c.save();
    c.translate(80.0 + pose.head_dx, 76.0 + pose.head_dy + 37.0);
    c.rotate_deg(pose.head_rot);
    c.translate(0.0, -37.0);
    mark_head(c, pose, 80.0, 76.0);

    for (sign, rot) in [(-1.0f32, pose.ear_l), (1.0, pose.ear_r)] {
        let (bx, by) = (sign * 28.0, -24.0);
        c.save();
        c.translate(bx, by);
        c.rotate_deg(rot);
        c.translate(-bx, -by);
        c.draw_polygon(
            &[(sign * 42.0, -9.0), (sign * 35.0, -49.0), (sign * 11.0, -30.0)],
            Some(&Brush::Solid(fur)),
            Some(pen(out, 2.6)),
        );
        c.draw_polygon(
            &[(sign * 36.0, -15.0), (sign * 32.0, -41.0), (sign * 18.0, -28.0)],
            Some(&Brush::Solid(cream)),
            None,
        );
        c.restore();
    }

    let grad = Brush::Radial {
        cx: -12.0,
        cy: -20.0,
        r: 72.0,
        stops: vec![(0.0, light), (1.0, fur)],
    };
    c.draw_ellipse(RectF::new(-47.0, -37.0, 94.0, 75.0), Some(&grad), Some(pen(out, 2.6)));
    draw_mark(c, k.mark, RectF::new(-47.0, -37.0, 94.0, 75.0), true, pen(out, 2.6));

    for s in [-1.0f32, 1.0] {
        c.draw_ellipse(RectF::new(s * 25.0 - 14.0, 2.0, 28.0, 25.0), Some(&Brush::Solid(cream)), None);
    }
    c.draw_ellipse(RectF::new(-17.0, 5.0, 34.0, 23.0), Some(&Brush::Solid(cream)), None);
    for s in [-1.0f32, 1.0] {
        c.draw_ellipse_center(s * 18.0, -13.0, 4.2, 4.2, Some(&Brush::Solid(cream)), None);
    }

    if pose.blush > 0.0 {
        let a = (pose.blush.clamp(0.0, 1.0) * 150.0) as u8;
        for s in [-1.0f32, 1.0] {
            c.draw_ellipse(
                RectF::new(s * 31.0 - 8.5, 12.0, 17.0, 9.0),
                Some(&Brush::Solid(rgba(255, 120, 130, a))),
                None,
            );
        }
    }

    for s in [-1i32, 1] {
        draw_eye(c, s as f32 * 19.0, 4.0, pose.eyes, pose.look, s, 0.0);
    }

    if pose.sunglasses {
        c.save();
        for s in [-1.0f32, 1.0] {
            c.draw_polygon(
                &[
                    (s * 7.0, -2.0),
                    (s * 33.0, -2.0),
                    (s * 31.0, 14.0),
                    (s * 10.0, 15.0),
                ],
                Some(&Brush::Solid(hex("#242730"))),
                Some(pen(hex("#18191D"), 2.6)),
            );
        }
        c.draw_line(-8.0, 1.0, 8.0, 1.0, pen(hex("#FFD24D"), 2.4));
        c.restore();
    }

    c.draw_polygon(
        &[(-4.2, 8.5), (4.2, 8.5), (0.0, 13.5)],
        Some(&Brush::Solid(hex("#261C14"))),
        None,
    );

    let mp = pen(out, 2.0);
    c.draw_line(0.0, 13.5, 0.0, 15.5, mp);
    c.draw_arc_qt(RectF::new(-9.0, 12.5, 9.0, 7.0), 180 * 16, 180 * 16, mp);
    c.draw_arc_qt(RectF::new(0.0, 12.5, 9.0, 7.0), 180 * 16, 180 * 16, mp);

    if pose.mouth == "smile" || pose.blush > 0.8 {
        c.draw_rounded_rect(
            RectF::new(-4.0, 18.5, 8.0, 8.0),
            4.0,
            4.0,
            Some(&Brush::Solid(hex("#FF6B8B"))),
            None,
        );
    }
    c.restore();
}

/// Hachi's own colours or an own animal's.
#[derive(Clone, Copy)]
pub struct DogColors {
    pub fur: Color,
    pub light: Color,
    pub out: Color,
    pub cream: Color,
    pub bandana: Color,
    pub mark: Mark,
}

pub fn draw_dog_shiba(c: &mut Canvas<'_>, pose: &mut Pose) {
    let hachi = DogColors { fur: hex("#E59850"), light: hex("#F8B878"), out: hex("#6B3E26"), cream: hex("#FFF5EB"), bandana: hex("#EB4D4B"), mark: None };
    draw_dog_body(c, pose, &hachi);
}

pub fn draw_dog_body(c: &mut Canvas<'_>, pose: &mut Pose, k: &DogColors) {
    let DogColors { fur, out, cream, bandana, .. } = *k;

    draw_shadow(c, pose, 0.0, 74.0);
    c.save();
    c.translate(pose.dx, pose.dy);
    let (px, py) = pose.pivot;
    c.translate(px, py);
    c.rotate_deg(pose.rot);
    c.scale(pose.sx, pose.sy);
    c.translate(-px, -py);

    let tail_rot = pose.tail * 15.0;
    c.save();
    c.translate(46.0, 118.0);
    c.rotate_deg(tail_rot);
    let mut curl = CurvePath::from_point(0.0, 0.0);
    curl.cubic_to(-18.0, -12.0, -22.0, -32.0, -4.0, -40.0);
    curl.cubic_to(14.0, -46.0, 24.0, -26.0, 8.0, -14.0);
    c.draw_path(&curl, None, Some(pen(out, 14.0)));
    c.draw_path(&curl, None, Some(pen(fur, 10.0)));
    c.draw_path(&curl, None, Some(pen(cream, 6.0)));
    c.restore();

    c.draw_ellipse(
        RectF::new(47.0, 100.0, 66.0, 47.5),
        Some(&Brush::Solid(fur)),
        Some(pen(out, 2.6)),
    );
    draw_mark(c, k.mark, RectF::new(47.0, 100.0, 66.0, 47.5), false, pen(out, 2.6));
    c.draw_ellipse(RectF::new(60.0, 113.0, 40.0, 31.0), Some(&Brush::Solid(cream)), None);

    if !pose.laptop {
        if pose.paws_up {
            shiba_paw(c, k, 44.0, 100.0, -35.0);
            shiba_paw(c, k, 116.0, 100.0, 35.0);
        } else {
            shiba_paw(c, k, 65.0, 143.0 - pose.paw_l, 0.0);
            shiba_paw(c, k, 95.0, 143.0 - pose.paw_r, 0.0);
        }
    }

    let mut band = CurvePath::from_point(52.0, 106.0);
    band.quad_to(80.0, 126.0, 108.0, 106.0);
    c.draw_path(&band, None, Some(pen(out, 8.5)));
    c.draw_path(&band, None, Some(pen(bandana, 5.5)));
    c.draw_polygon(
        &[(74.0, 122.0), (86.0, 122.0), (80.0, 133.0)],
        Some(&Brush::Solid(bandana)),
        Some(pen(out, 1.8)),
    );
    c.draw_ellipse_center(80.0, 125.0, 2.2, 2.2, Some(&Brush::Solid(cream)), None);

    draw_shiba_head(c, pose, k);
    draw_laptop(c, pose, |c, x, y, r| shiba_paw(c, k, x, y, r));
    c.restore();
    draw_effects(c, pose);
}

// ======================================================================================
//  4) Hund Balu (dog_balu)
// ======================================================================================

fn balu_paw(c: &mut Canvas<'_>, cx: f32, cy: f32, rot: f32) {
    let out = hex("#6D4322");
    let cream = hex("#FFF8EE");
    c.save();
    c.translate(cx, cy);
    c.rotate_deg(rot);
    c.draw_ellipse(RectF::new(-8.5, -6.5, 17.0, 13.0), Some(&Brush::Solid(cream)), Some(pen(out, 2.2)));
    let pad = Brush::Solid(hex("#FFAAA6"));
    c.draw_ellipse(RectF::new(-3.0, -0.5, 6.0, 4.5), Some(&pad), None);
    for dx in [-4.2f32, 0.0, 4.2] {
        let y = if dx == 0.0 { -4.2 } else { -3.6 };
        c.draw_ellipse(RectF::new(dx - 1.1, y, 2.2, 2.2), Some(&pad), None);
    }
    c.restore();
}

fn draw_balu_head(c: &mut Canvas<'_>, pose: &mut Pose) {
    let fur = hex("#F5C77E");
    let light = hex("#FFDE9E");
    let out = hex("#6D4322");
    let cream = hex("#FFF8EE");

    c.save();
    c.translate(80.0 + pose.head_dx, 76.0 + pose.head_dy + 37.0);
    c.rotate_deg(pose.head_rot);
    c.translate(0.0, -37.0);
    mark_head(c, pose, 80.0, 76.0);

    let grad = Brush::Radial {
        cx: -12.0,
        cy: -20.0,
        r: 72.0,
        stops: vec![(0.0, light), (1.0, fur)],
    };
    c.draw_ellipse(RectF::new(-46.0, -37.0, 92.0, 74.0), Some(&grad), Some(pen(out, 2.6)));

    for (sign, rot) in [(-1.0f32, pose.ear_l), (1.0, pose.ear_r)] {
        let (bx, by) = (sign * 35.0, -12.0);
        c.save();
        c.translate(bx, by);
        c.rotate_deg(rot * 1.3);
        c.translate(-bx, -by);
        let mut ear = CurvePath::from_point(sign * 28.0, -20.0);
        ear.cubic_to(sign * 54.0, -14.0, sign * 56.0, 24.0, sign * 36.0, 28.0);
        ear.cubic_to(sign * 22.0, 26.0, sign * 24.0, 0.0, sign * 28.0, -20.0);
        c.draw_path(&ear, Some(&Brush::Solid(fur)), Some(pen(out, 2.6)));
        c.draw_ellipse(
            RectF::new(sign * 38.0 - 6.0, 2.0, 12.0, 18.0),
            Some(&Brush::Solid(hex("#E8B168"))),
            None,
        );
        c.restore();
    }

    c.draw_ellipse(RectF::new(-18.0, 5.0, 36.0, 22.0), Some(&Brush::Solid(cream)), None);

    if pose.blush > 0.0 {
        let a = (pose.blush.clamp(0.0, 1.0) * 150.0) as u8;
        for s in [-1.0f32, 1.0] {
            c.draw_ellipse(
                RectF::new(s * 31.0 - 8.5, 11.0, 17.0, 10.0),
                Some(&Brush::Solid(rgba(255, 130, 140, a))),
                None,
            );
        }
    }

    for s in [-1i32, 1] {
        draw_eye(c, s as f32 * 19.0, 4.0, pose.eyes, pose.look, s, 0.0);
    }

    c.draw_ellipse(
        RectF::new(-4.5, 8.0, 9.0, 7.0),
        Some(&Brush::Solid(hex("#382314"))),
        None,
    );
    c.draw_ellipse_center(
        -1.5,
        9.5,
        1.6,
        1.3,
        Some(&Brush::Solid(rgba(255, 255, 255, 180))),
        None,
    );

    let mp = pen(out, 2.0);
    c.draw_line(0.0, 15.0, 0.0, 17.0, mp);
    c.draw_arc_qt(RectF::new(-8.5, 14.0, 8.5, 6.5), 180 * 16, 180 * 16, mp);
    c.draw_arc_qt(RectF::new(0.0, 14.0, 8.5, 6.5), 180 * 16, 180 * 16, mp);

    c.draw_rounded_rect(
        RectF::new(-3.8, 19.0, 7.6, 7.5),
        3.8,
        3.8,
        Some(&Brush::Solid(hex("#FF6B8B"))),
        None,
    );
    c.restore();
}

pub fn draw_dog_balu(c: &mut Canvas<'_>, pose: &mut Pose) {
    let fur = hex("#F5C77E");
    let out = hex("#6D4322");
    let cream = hex("#FFF8EE");
    let collar_col = hex("#2BCBBA");

    draw_shadow(c, pose, 0.0, 74.0);
    c.save();
    c.translate(pose.dx, pose.dy);
    let (px, py) = pose.pivot;
    c.translate(px, py);
    c.rotate_deg(pose.rot);
    c.scale(pose.sx, pose.sy);
    c.translate(-px, -py);

    let wag = if pose.tail == 0.0 {
        (pose.t * 16.0).sin() * 0.9
    } else {
        pose.tail
    };
    let mut tail_path = CurvePath::from_point(56.0, 134.0);
    tail_path.cubic_to(26.0, 142.0, 12.0 - 10.0 * wag, 108.0, 20.0 - 14.0 * wag, 84.0);
    pose.tail_path = Some(tail_path.clone());
    c.draw_path(&tail_path, None, Some(pen(out, 14.0)));
    c.draw_path(&tail_path, None, Some(pen(fur, 10.0)));
    let (tx, ty) = tail_path.point_at_percent(1.0);
    c.draw_ellipse_center(tx, ty, 5.5, 5.5, Some(&Brush::Solid(cream)), Some(pen(out, 2.0)));

    c.draw_ellipse(
        RectF::new(47.0, 100.0, 66.0, 47.5),
        Some(&Brush::Solid(fur)),
        Some(pen(out, 2.6)),
    );
    c.draw_ellipse(RectF::new(61.0, 114.0, 38.0, 30.0), Some(&Brush::Solid(cream)), None);

    if !pose.laptop {
        if pose.paws_up {
            balu_paw(c, 44.0, 100.0, -35.0);
            balu_paw(c, 116.0, 100.0, 35.0);
        } else {
            balu_paw(c, 65.0, 143.0 - pose.paw_l, 0.0);
            balu_paw(c, 95.0, 143.0 - pose.paw_r, 0.0);
        }
    }

    let mut collar = CurvePath::from_point(53.0, 107.0);
    collar.quad_to(80.0, 129.0, 107.0, 107.0);
    c.draw_path(&collar, None, Some(pen(out, 8.2)));
    c.draw_path(&collar, None, Some(pen(collar_col, 5.0)));
    let bx = 80.0 + pose.bell;
    c.draw_ellipse_center(bx, 122.0, 5.5, 5.5, Some(&Brush::Solid(hex("#FFD32A"))), Some(pen(out, 1.8)));
    c.draw_ellipse_center(bx, 122.0, 1.8, 1.8, Some(&Brush::Solid(hex("#6D4322"))), None);

    draw_balu_head(c, pose);
    draw_laptop(c, pose, balu_paw);
    c.restore();
    draw_effects(c, pose);
}
