use tiny_skia::Color;

use crate::gfx::{hex, rgba, Brush, Canvas, CurvePath, RectF};
use crate::sprites::effects::{draw_effects, draw_eye, draw_laptop, draw_shadow, pen};
use crate::sprites::patterns::{draw_mark, Mark};
use crate::sprites::{mark_head, Pose};

// ======================================================================================
//  9) Pip (animal_penguin)
// ======================================================================================

fn pingu_foot(c: &mut Canvas<'_>, cx: f32, cy: f32) {
    c.save();
    c.translate(cx, cy);
    c.draw_ellipse(
        RectF::new(-9.0, -5.0, 18.0, 10.0),
        Some(&Brush::Solid(hex("#FF9F43"))),
        Some(pen(hex("#12171E"), 2.0)),
    );
    let tp = pen(hex("#EE5A24"), 1.4);
    c.draw_line(-4.0, 0.0, -6.0, 4.0, tp);
    c.draw_line(0.0, 1.0, 0.0, 5.0, tp);
    c.draw_line(4.0, 0.0, 6.0, 4.0, tp);
    c.restore();
}

fn pingu_wing(c: &mut Canvas<'_>, cx: f32, cy: f32, rot: f32) {
    c.save();
    c.translate(cx, cy);
    c.rotate_deg(rot);
    let mut wing = CurvePath::from_point(-6.0, -8.0);
    wing.quad_to(-10.0, 12.0, -2.0, 22.0);
    wing.quad_to(8.0, 12.0, 6.0, -8.0);
    wing.close();
    c.draw_path(
        &wing,
        Some(&Brush::Solid(hex("#222831"))),
        Some(pen(hex("#12171E"), 2.2)),
    );
    c.draw_ellipse(
        RectF::new(-3.0, 2.0, 6.0, 12.0),
        Some(&Brush::Solid(hex("#354152"))),
        None,
    );
    c.restore();
}

fn draw_pingu_head(c: &mut Canvas<'_>, pose: &mut Pose) {
    let dark = hex("#222831");
    let light = hex("#354152");
    let out = hex("#12171E");

    c.save();
    c.translate(80.0 + pose.head_dx, 76.0 + pose.head_dy + 37.0);
    c.rotate_deg(pose.head_rot);
    c.translate(0.0, -37.0);
    mark_head(c, pose, 80.0, 76.0);

    let grad = Brush::Radial {
        cx: -10.0,
        cy: -20.0,
        r: 72.0,
        stops: vec![(0.0, light), (1.0, dark)],
    };
    c.draw_ellipse(RectF::new(-44.0, -36.0, 88.0, 72.0), Some(&grad), Some(pen(out, 2.6)));

    let mut mask = CurvePath::new();
    mask.add_ellipse(RectF::new(-32.0, -10.0, 30.0, 36.0));
    mask.add_ellipse(RectF::new(2.0, -10.0, 30.0, 36.0));
    mask.add_ellipse(RectF::new(-16.0, 4.0, 32.0, 24.0));
    c.draw_path(&mask, Some(&Brush::Solid(Color::WHITE)), None);

    if pose.blush > 0.0 {
        let a = (pose.blush.clamp(0.0, 1.0) * 150.0) as u8;
        for s in [-1.0f32, 1.0] {
            c.draw_ellipse(
                RectF::new(s * 25.0 - 7.0, 10.0, 14.0, 9.0),
                Some(&Brush::Solid(rgba(255, 121, 121, a))),
                None,
            );
        }
    }

    for s in [-1i32, 1] {
        draw_eye(c, s as f32 * 16.0, 4.0, pose.eyes, pose.look, s, 0.0);
    }

    c.draw_polygon(
        &[(-7.0, 11.0), (7.0, 11.0), (0.0, 22.0)],
        Some(&Brush::Solid(hex("#FF9F43"))),
        Some(pen(out, 1.8)),
    );
    c.draw_polygon(
        &[(-4.0, 11.0), (4.0, 11.0), (0.0, 16.0)],
        Some(&Brush::Solid(hex("#EE5A24"))),
        None,
    );
    c.draw_ellipse_center(
        -1.5,
        12.5,
        1.6,
        1.3,
        Some(&Brush::Solid(rgba(255, 255, 255, 180))),
        None,
    );
    c.restore();
}

pub fn draw_animal_penguin(c: &mut Canvas<'_>, pose: &mut Pose) {
    let dark = hex("#222831");
    let out = hex("#12171E");
    let scarf = hex("#EE5253");

    draw_shadow(c, pose, 0.0, 74.0);
    c.save();
    c.translate(pose.dx, pose.dy);
    let (px, py) = pose.pivot;
    c.translate(px, py);
    c.rotate_deg(pose.rot);
    c.scale(pose.sx, pose.sy);
    c.translate(-px, -py);

    pingu_foot(c, 65.0, 146.0 - pose.paw_l);
    pingu_foot(c, 95.0, 146.0 - pose.paw_r);

    c.draw_ellipse(RectF::new(46.0, 96.0, 68.0, 52.0), Some(&Brush::Solid(dark)), Some(pen(out, 2.6)));
    c.draw_ellipse(RectF::new(58.0, 106.0, 44.0, 38.0), Some(&Brush::Solid(Color::WHITE)), None);

    let wf = (pose.t * 12.0).sin() * 22.0;
    if !pose.laptop {
        if pose.paws_up {
            pingu_wing(c, 42.0, 110.0, -55.0 + wf);
            pingu_wing(c, 118.0, 110.0, 55.0 - wf);
        } else {
            pingu_wing(c, 46.0, 118.0, -12.0 + if pose.paw_l > 1.0 { wf } else { 0.0 });
            pingu_wing(c, 114.0, 118.0, 12.0 - if pose.paw_r > 1.0 { wf } else { 0.0 });
        }
    }

    let mut spath = CurvePath::from_point(52.0, 102.0);
    spath.quad_to(80.0, 122.0, 108.0, 102.0);
    c.draw_path(&spath, None, Some(pen(out, 9.0)));
    c.draw_path(&spath, None, Some(pen(scarf, 6.2)));

    let sway = (pose.t * 6.0).sin() * 5.0;
    let mut ts = CurvePath::from_point(92.0, 114.0);
    ts.quad_to(102.0, 126.0, 100.0 + sway, 138.0);
    ts.line_to(107.0 + sway, 137.0);
    ts.quad_to(107.0, 124.0, 96.0, 112.0);
    ts.close();
    c.draw_path(&ts, Some(&Brush::Solid(scarf)), Some(pen(out, 1.8)));

    let fp = pen(hex("#FF7675"), 2.0);
    c.draw_line(100.0 + sway, 138.0, 101.0 + sway, 142.0, fp);
    c.draw_line(104.0 + sway, 138.0, 105.0 + sway, 142.0, fp);
    c.draw_line(107.0 + sway, 137.0, 108.0 + sway, 141.0, fp);

    draw_pingu_head(c, pose);
    draw_laptop(c, pose, pingu_wing);
    c.restore();
    draw_effects(c, pose);
}

// ======================================================================================
//  10 & 17) Mimi & Kakao (animal_bunny / animal_cocoa_bunny)
// ======================================================================================

pub fn draw_animal_bunny(c: &mut Canvas<'_>, pose: &mut Pose, palette: (&str, &str, &str), mark: Mark) {
    draw_shadow(c, pose, 0.0, 76.0);
    c.save();
    c.translate(pose.dx, pose.dy);
    let (px, py) = pose.pivot;
    c.translate(px, py);
    c.rotate_deg(pose.rot);
    c.scale(pose.sx, pose.sy);
    c.translate(-px, -py);

    let out = hex(palette.0);
    let white = hex(palette.1);
    let pink = hex(palette.2);

    c.draw_ellipse_center(48.0, 126.0, 9.0, 9.0, Some(&Brush::Solid(white)), Some(pen(out, 2.0)));
    c.draw_ellipse(RectF::new(62.0, 142.0 - pose.paw_l, 16.0, 10.0), Some(&Brush::Solid(white)), Some(pen(out, 2.0)));
    c.draw_ellipse(RectF::new(86.0, 142.0 - pose.paw_r, 16.0, 10.0), Some(&Brush::Solid(white)), Some(pen(out, 2.0)));
    c.draw_ellipse(RectF::new(52.0, 92.0, 58.0, 52.0), Some(&Brush::Solid(white)), Some(pen(out, 2.4)));
    draw_mark(c, mark, RectF::new(52.0, 92.0, 58.0, 52.0), false, pen(out, 2.4));

    c.save();
    c.translate(88.0, 120.0);
    c.rotate_deg(-20.0);
    let gp = pen(hex("#2E7D32"), 1.8);
    c.draw_line(0.0, 0.0, 5.0, -9.0, gp);
    c.draw_line(0.0, 0.0, 0.0, -11.0, gp);
    c.draw_line(0.0, 0.0, -5.0, -8.0, gp);
    let mut carrot = CurvePath::from_point(-4.0, 0.0);
    carrot.line_to(4.0, 0.0);
    carrot.line_to(0.0, 16.0);
    carrot.close();
    c.draw_path(&carrot, Some(&Brush::Solid(hex("#FF7043"))), Some(pen(out, 1.6)));
    c.restore();

    c.draw_ellipse_center(72.0, 118.0, 6.5, 5.5, Some(&Brush::Solid(white)), Some(pen(out, 1.6)));
    c.draw_ellipse_center(88.0, 118.0, 6.5, 5.5, Some(&Brush::Solid(white)), Some(pen(out, 1.6)));

    c.save();
    c.translate(pose.head_dx, pose.head_dy);
    mark_head(c, pose, 0.0, 0.0);
    c.draw_ellipse(RectF::new(54.0, 52.0, 54.0, 48.0), Some(&Brush::Solid(white)), Some(pen(out, 2.2)));
    draw_mark(c, mark, RectF::new(54.0, 52.0, 54.0, 48.0), true, pen(out, 2.2));

    let sway = (pose.t * 3.5).sin() * 4.0;
    for (ox, side) in [(56.0f32, -1.0f32), (104.0, 1.0)] {
        c.save();
        c.translate(ox, 60.0);
        c.rotate_deg(side * (18.0 + sway));
        c.draw_rounded_rect(RectF::new(-6.0, 0.0, 12.0, 42.0), 6.0, 6.0, Some(&Brush::Solid(white)), Some(pen(out, 2.2)));
        c.draw_rounded_rect(RectF::new(-3.5, 6.0, 7.0, 30.0), 3.5, 3.5, Some(&Brush::Solid(pink)), None);
        c.restore();
    }

    if matches!(pose.eyes, "blink" | "sleep" | "closed") {
        let ep = pen(out, 2.2);
        c.draw_line(65.0, 74.0, 73.0, 74.0, ep);
        c.draw_line(87.0, 74.0, 95.0, 74.0, ep);
    } else if pose.eyes == "happy" {
        let ep = pen(hex("#2B1B17"), 2.2);
        c.draw_arc_qt(RectF::new(64.0, 70.0, 10.0, 8.0), 0, 180 * 16, ep);
        c.draw_arc_qt(RectF::new(86.0, 70.0, 10.0, 8.0), 0, 180 * 16, ep);
    } else {
        let dark = Brush::Solid(hex("#2B1B17"));
        c.draw_ellipse_center(69.0, 73.0, 4.2, 4.8, Some(&dark), None);
        c.draw_ellipse_center(91.0, 73.0, 4.2, 4.8, Some(&dark), None);
        c.draw_ellipse_center(67.5, 71.5, 1.6, 1.6, Some(&Brush::Solid(Color::WHITE)), None);
        c.draw_ellipse_center(89.5, 71.5, 1.6, 1.6, Some(&Brush::Solid(Color::WHITE)), None);
    }

    c.draw_ellipse_center(80.0, 78.0, 2.8, 2.2, Some(&Brush::Solid(pink)), None);
    let mp = pen(out, 1.6);
    c.draw_line(80.0, 80.0, 80.0, 83.0, mp);
    c.draw_arc_qt(RectF::new(74.0, 80.0, 6.0, 5.0), 0, -180 * 16, mp);
    c.draw_arc_qt(RectF::new(80.0, 80.0, 6.0, 5.0), 0, -180 * 16, mp);

    let bl = Brush::Solid(rgba(255, 160, 180, 120));
    c.draw_ellipse_center(63.0, 79.0, 4.5, 3.0, Some(&bl), None);
    c.draw_ellipse_center(97.0, 79.0, 4.5, 3.0, Some(&bl), None);
    c.restore();

    c.restore();
    draw_effects(c, pose);
}

// ======================================================================================
//  11 & 16) Kitsune & Flocke (animal_fox / animal_arctic_fox)
// ======================================================================================

pub fn draw_animal_fox(
    c: &mut Canvas<'_>,
    pose: &mut Pose,
    palette: (&str, &str, &str, &str, &str),
    mark: Mark,
) {
    draw_shadow(c, pose, 0.0, 80.0);
    c.save();
    c.translate(pose.dx, pose.dy);
    let (px, py) = pose.pivot;
    c.translate(px, py);
    c.rotate_deg(pose.rot);
    c.scale(pose.sx, pose.sy);
    c.translate(-px, -py);

    let out = hex(palette.0);
    let fur = hex(palette.1);
    let white = hex(palette.2);
    let dark = hex(palette.3);
    let eye_col = hex(palette.4);

    let tw = (pose.t * 3.0).sin() * 6.0;
    let mut tail_path = CurvePath::from_point(58.0, 124.0);
    tail_path.cubic_to(20.0, 130.0, 15.0 + tw, 80.0, 35.0 + tw, 62.0);
    pose.tail_path = Some(tail_path.clone());
    tail_path.cubic_to(52.0 + tw, 70.0, 48.0, 110.0, 68.0, 126.0);
    tail_path.close();
    c.draw_path(&tail_path, Some(&Brush::Solid(fur)), Some(pen(out, 2.4)));
    c.draw_ellipse_center(35.0 + tw, 64.0, 9.0, 9.0, Some(&Brush::Solid(white)), None);

    c.draw_ellipse(RectF::new(64.0, 142.0 - pose.paw_l, 14.0, 9.0), Some(&Brush::Solid(dark)), Some(pen(out, 2.0)));
    c.draw_ellipse(RectF::new(88.0, 142.0 - pose.paw_r, 14.0, 9.0), Some(&Brush::Solid(dark)), Some(pen(out, 2.0)));

    c.draw_ellipse(RectF::new(54.0, 94.0, 54.0, 50.0), Some(&Brush::Solid(fur)), Some(pen(out, 2.4)));
    draw_mark(c, mark, RectF::new(54.0, 94.0, 54.0, 50.0), false, pen(out, 2.4));
    c.draw_ellipse(RectF::new(62.0, 102.0, 36.0, 34.0), Some(&Brush::Solid(white)), None);

    c.save();
    c.translate(pose.head_dx, pose.head_dy);
    mark_head(c, pose, 0.0, 0.0);
    for ox in [62.0f32, 98.0] {
        let mut ear = CurvePath::from_point(ox - 10.0, 60.0);
        ear.line_to(ox, 32.0);
        ear.line_to(ox + 10.0, 60.0);
        ear.close();
        c.draw_path(&ear, Some(&Brush::Solid(dark)), Some(pen(out, 2.2)));
        let mut ein = CurvePath::from_point(ox - 5.0, 58.0);
        ein.line_to(ox, 40.0);
        ein.line_to(ox + 5.0, 58.0);
        ein.close();
        c.draw_path(&ein, Some(&Brush::Solid(hex("#FFA8BA"))), None);
    }

    c.draw_ellipse(RectF::new(54.0, 54.0, 52.0, 46.0), Some(&Brush::Solid(fur)), Some(pen(out, 2.4)));
    draw_mark(c, mark, RectF::new(54.0, 54.0, 52.0, 46.0), true, pen(out, 2.4));
    c.draw_ellipse(RectF::new(52.0, 70.0, 24.0, 26.0), Some(&Brush::Solid(white)), None);
    c.draw_ellipse(RectF::new(84.0, 70.0, 24.0, 26.0), Some(&Brush::Solid(white)), None);
    c.draw_ellipse(RectF::new(68.0, 76.0, 24.0, 20.0), Some(&Brush::Solid(white)), None);

    if matches!(pose.eyes, "blink" | "sleep" | "closed") {
        let ep = pen(out, 2.2);
        c.draw_line(63.0, 73.0, 71.0, 73.0, ep);
        c.draw_line(89.0, 73.0, 97.0, 73.0, ep);
    } else if pose.eyes == "happy" {
        let ep = pen(out, 2.2);
        c.draw_arc_qt(RectF::new(62.0, 70.0, 10.0, 7.0), 0, 180 * 16, ep);
        c.draw_arc_qt(RectF::new(88.0, 70.0, 10.0, 7.0), 0, 180 * 16, ep);
    } else {
        c.draw_ellipse_center(67.0, 72.0, 3.8, 4.4, Some(&Brush::Solid(eye_col)), None);
        c.draw_ellipse_center(93.0, 72.0, 3.8, 4.4, Some(&Brush::Solid(eye_col)), None);
        let pupil = Brush::Solid(hex("#1F1610"));
        c.draw_ellipse_center(67.0, 72.0, 2.2, 2.6, Some(&pupil), None);
        c.draw_ellipse_center(93.0, 72.0, 2.2, 2.6, Some(&pupil), None);
        c.draw_ellipse_center(66.0, 70.5, 1.4, 1.4, Some(&Brush::Solid(Color::WHITE)), None);
        c.draw_ellipse_center(92.0, 70.5, 1.4, 1.4, Some(&Brush::Solid(Color::WHITE)), None);
    }
    c.draw_ellipse_center(80.0, 85.0, 3.2, 2.4, Some(&Brush::Solid(dark)), None);
    c.restore();

    c.restore();
    draw_effects(c, pose);
}

// ======================================================================================
//  12) Pao (animal_panda)
// ======================================================================================

pub fn draw_animal_panda(c: &mut Canvas<'_>, pose: &mut Pose) {
    draw_shadow(c, pose, 0.0, 82.0);
    c.save();
    c.translate(pose.dx, pose.dy);
    let (px, py) = pose.pivot;
    c.translate(px, py);
    c.rotate_deg(pose.rot);
    c.scale(pose.sx, pose.sy);
    c.translate(-px, -py);

    let out = hex("#28160E");
    let rust = hex("#BF360C");
    let dark = hex("#261C14");
    let white = hex("#FFFDF8");

    let sw = (pose.t * 2.8).sin() * 5.0;
    let mut tail = CurvePath::from_point(58.0, 126.0);
    tail.cubic_to(25.0, 134.0, 12.0 + sw, 94.0, 28.0 + sw, 78.0);
    pose.tail_path = Some(tail.clone());
    tail.cubic_to(42.0 + sw, 84.0, 44.0, 114.0, 68.0, 128.0);
    tail.close();
    c.draw_path(&tail, Some(&Brush::Solid(rust)), Some(pen(out, 2.4)));
    c.draw_line(20.0 + sw, 102.0, 36.0 + sw, 100.0, pen(dark, 3.2));
    c.draw_line(22.0 + sw, 116.0, 45.0, 114.0, pen(dark, 3.2));

    c.draw_ellipse(RectF::new(64.0, 142.0 - pose.paw_l, 14.0, 9.0), Some(&Brush::Solid(dark)), Some(pen(out, 2.0)));
    c.draw_ellipse(RectF::new(88.0, 142.0 - pose.paw_r, 14.0, 9.0), Some(&Brush::Solid(dark)), Some(pen(out, 2.0)));

    c.draw_ellipse(RectF::new(54.0, 92.0, 54.0, 52.0), Some(&Brush::Solid(rust)), Some(pen(out, 2.4)));

    c.save();
    c.translate(pose.head_dx, pose.head_dy);
    mark_head(c, pose, 0.0, 0.0);
    for (ox, side) in [(60.0f32, -1.0f32), (100.0, 1.0)] {
        c.draw_ellipse_center(ox, 52.0, 9.0, 9.0, Some(&Brush::Solid(dark)), Some(pen(out, 2.0)));
        c.draw_ellipse_center(ox + side * 1.5, 52.0, 5.5, 5.5, Some(&Brush::Solid(white)), None);
    }

    c.draw_ellipse(RectF::new(52.0, 54.0, 56.0, 48.0), Some(&Brush::Solid(rust)), Some(pen(out, 2.4)));
    c.draw_ellipse(RectF::new(54.0, 72.0, 20.0, 22.0), Some(&Brush::Solid(white)), None);
    c.draw_ellipse(RectF::new(86.0, 72.0, 20.0, 22.0), Some(&Brush::Solid(white)), None);
    c.draw_ellipse(RectF::new(70.0, 78.0, 20.0, 16.0), Some(&Brush::Solid(white)), None);
    c.draw_ellipse_center(68.0, 64.0, 2.8, 2.8, Some(&Brush::Solid(white)), None);
    c.draw_ellipse_center(92.0, 64.0, 2.8, 2.8, Some(&Brush::Solid(white)), None);

    if pose.eyes == "happy" {
        let ep = pen(out, 2.2);
        c.draw_arc_qt(RectF::new(64.0, 70.0, 9.0, 7.0), 0, 180 * 16, ep);
        c.draw_arc_qt(RectF::new(87.0, 70.0, 9.0, 7.0), 0, 180 * 16, ep);
    } else {
        let ec = Brush::Solid(hex("#24140E"));
        c.draw_ellipse_center(68.0, 73.0, 3.8, 4.2, Some(&ec), None);
        c.draw_ellipse_center(92.0, 73.0, 3.8, 4.2, Some(&ec), None);
        c.draw_ellipse_center(67.0, 71.5, 1.5, 1.5, Some(&Brush::Solid(Color::WHITE)), None);
        c.draw_ellipse_center(91.0, 71.5, 1.5, 1.5, Some(&Brush::Solid(Color::WHITE)), None);
    }
    c.draw_ellipse_center(80.0, 83.0, 3.0, 2.2, Some(&Brush::Solid(dark)), None);
    c.restore();

    c.restore();
    draw_effects(c, pose);
}

// ======================================================================================
//  13) Hamsti (animal_hamster)
// ======================================================================================

pub fn draw_animal_hamster(c: &mut Canvas<'_>, pose: &mut Pose) {
    draw_shadow(c, pose, 0.0, 86.0);
    c.save();
    c.translate(pose.dx, pose.dy);
    let (px, py) = pose.pivot;
    c.translate(px, py);
    c.rotate_deg(pose.rot);
    c.scale(pose.sx, pose.sy);
    c.translate(-px, -py);
    mark_head(c, pose, 0.0, 0.0);

    let out = hex("#3E2723");
    let gold = hex("#FFA000");
    let cream = hex("#FFF8E1");
    let pink = hex("#FF80AB");

    c.draw_ellipse(RectF::new(62.0, 144.0 - pose.paw_l, 14.0, 7.0), Some(&Brush::Solid(pink)), Some(pen(out, 1.8)));
    c.draw_ellipse(RectF::new(88.0, 144.0 - pose.paw_r, 14.0, 7.0), Some(&Brush::Solid(pink)), Some(pen(out, 1.8)));
    c.draw_ellipse(RectF::new(46.0, 76.0, 72.0, 70.0), Some(&Brush::Solid(gold)), Some(pen(out, 2.4)));
    c.draw_ellipse(RectF::new(58.0, 92.0, 48.0, 50.0), Some(&Brush::Solid(cream)), None);

    c.draw_ellipse(RectF::new(42.0, 82.0, 26.0, 26.0), Some(&Brush::Solid(gold)), Some(pen(out, 2.0)));
    c.draw_ellipse(RectF::new(96.0, 82.0, 26.0, 26.0), Some(&Brush::Solid(gold)), Some(pen(out, 2.0)));
    c.draw_ellipse(RectF::new(44.0, 84.0, 22.0, 22.0), Some(&Brush::Solid(cream)), None);
    c.draw_ellipse(RectF::new(98.0, 84.0, 22.0, 22.0), Some(&Brush::Solid(cream)), None);

    c.save();
    c.translate(80.0, 114.0);
    let mut seed = CurvePath::from_point(0.0, -7.0);
    seed.quad_to(5.0, 0.0, 0.0, 7.0);
    seed.quad_to(-5.0, 0.0, 0.0, -7.0);
    c.draw_path(&seed, Some(&Brush::Solid(hex("#4E342E"))), Some(pen(out, 1.6)));
    c.draw_line(0.0, -5.0, 0.0, 5.0, pen(hex("#D7CCC8"), 1.2));
    c.restore();

    c.draw_ellipse_center(74.0, 114.0, 4.5, 4.0, Some(&Brush::Solid(pink)), Some(pen(out, 1.8)));
    c.draw_ellipse_center(86.0, 114.0, 4.5, 4.0, Some(&Brush::Solid(pink)), Some(pen(out, 1.8)));

    for ox in [58.0f32, 102.0] {
        c.draw_ellipse_center(ox, 68.0, 7.0, 7.0, Some(&Brush::Solid(gold)), Some(pen(out, 2.0)));
        c.draw_ellipse_center(ox, 68.0, 4.2, 4.2, Some(&Brush::Solid(pink)), Some(pen(out, 2.0)));
    }

    if pose.eyes == "happy" {
        let ep = pen(out, 2.2);
        c.draw_arc_qt(RectF::new(64.0, 76.0, 9.0, 7.0), 0, 180 * 16, ep);
        c.draw_arc_qt(RectF::new(87.0, 76.0, 9.0, 7.0), 0, 180 * 16, ep);
    } else {
        let ec = Brush::Solid(hex("#21140E"));
        c.draw_ellipse_center(68.0, 78.0, 4.0, 4.5, Some(&ec), None);
        c.draw_ellipse_center(92.0, 78.0, 4.0, 4.5, Some(&ec), None);
        c.draw_ellipse_center(67.0, 76.5, 1.6, 1.6, Some(&Brush::Solid(Color::WHITE)), None);
        c.draw_ellipse_center(91.0, 76.5, 1.6, 1.6, Some(&Brush::Solid(Color::WHITE)), None);
    }
    c.draw_ellipse_center(80.0, 84.0, 2.6, 2.0, Some(&Brush::Solid(pink)), None);
    c.restore();
    draw_effects(c, pose);
}

// ======================================================================================
//  14) Roki (animal_raccoon)
// ======================================================================================

pub fn draw_animal_raccoon(c: &mut Canvas<'_>, pose: &mut Pose) {
    draw_shadow(c, pose, 0.0, 80.0);
    c.save();
    c.translate(pose.dx, pose.dy);
    let (px, py) = pose.pivot;
    c.translate(px, py);
    c.rotate_deg(pose.rot);
    c.scale(pose.sx, pose.sy);
    c.translate(-px, -py);

    let out = hex("#1E293B");
    let gray = hex("#64748B");
    let mask = hex("#0F172A");
    let white = hex("#F8FAFC");

    let sw = (pose.t * 3.0).sin() * 5.0;
    let mut tail = CurvePath::from_point(58.0, 126.0);
    tail.cubic_to(24.0, 134.0, 14.0 + sw, 96.0, 30.0 + sw, 80.0);
    pose.tail_path = Some(tail.clone());
    tail.cubic_to(44.0 + sw, 86.0, 46.0, 116.0, 68.0, 128.0);
    tail.close();
    c.draw_path(&tail, Some(&Brush::Solid(gray)), Some(pen(out, 2.4)));
    c.draw_line(22.0 + sw, 104.0, 38.0 + sw, 102.0, pen(mask, 3.2));
    c.draw_line(24.0 + sw, 118.0, 48.0, 116.0, pen(mask, 3.2));

    c.draw_ellipse(RectF::new(64.0, 142.0 - pose.paw_l, 14.0, 9.0), Some(&Brush::Solid(mask)), Some(pen(out, 2.0)));
    c.draw_ellipse(RectF::new(88.0, 142.0 - pose.paw_r, 14.0, 9.0), Some(&Brush::Solid(mask)), Some(pen(out, 2.0)));
    c.draw_ellipse(RectF::new(54.0, 92.0, 54.0, 52.0), Some(&Brush::Solid(gray)), Some(pen(out, 2.4)));

    c.save();
    c.translate(pose.head_dx, pose.head_dy);
    mark_head(c, pose, 0.0, 0.0);
    for ox in [60.0f32, 100.0] {
        c.draw_ellipse_center(ox, 52.0, 8.5, 8.5, Some(&Brush::Solid(gray)), Some(pen(out, 2.0)));
        c.draw_ellipse_center(ox, 50.0, 4.0, 4.0, Some(&Brush::Solid(white)), Some(pen(out, 2.0)));
    }
    c.draw_ellipse(RectF::new(52.0, 54.0, 56.0, 48.0), Some(&Brush::Solid(gray)), Some(pen(out, 2.4)));
    c.draw_rounded_rect(RectF::new(56.0, 68.0, 48.0, 14.0), 7.0, 7.0, Some(&Brush::Solid(mask)), None);
    c.draw_ellipse(RectF::new(68.0, 77.0, 24.0, 18.0), Some(&Brush::Solid(white)), None);

    if pose.eyes == "happy" {
        let ep = pen(Color::WHITE, 2.2);
        c.draw_arc_qt(RectF::new(64.0, 70.0, 9.0, 7.0), 0, 180 * 16, ep);
        c.draw_arc_qt(RectF::new(87.0, 70.0, 9.0, 7.0), 0, 180 * 16, ep);
    } else {
        c.draw_ellipse_center(68.0, 74.0, 3.8, 4.4, Some(&Brush::Solid(Color::WHITE)), None);
        c.draw_ellipse_center(92.0, 74.0, 3.8, 4.4, Some(&Brush::Solid(Color::WHITE)), None);
        c.draw_ellipse_center(68.0, 74.0, 2.2, 2.4, Some(&Brush::Solid(mask)), None);
        c.draw_ellipse_center(92.0, 74.0, 2.2, 2.4, Some(&Brush::Solid(mask)), None);
        c.draw_ellipse_center(67.0, 72.5, 1.2, 1.2, Some(&Brush::Solid(Color::WHITE)), None);
        c.draw_ellipse_center(91.0, 72.5, 1.2, 1.2, Some(&Brush::Solid(Color::WHITE)), None);
    }
    c.draw_ellipse_center(80.0, 83.0, 3.2, 2.2, Some(&Brush::Solid(mask)), None);
    c.restore();

    c.restore();
    draw_effects(c, pose);
}

// ======================================================================================
//  15) Kero (animal_frog)
// ======================================================================================

pub fn draw_animal_frog(c: &mut Canvas<'_>, pose: &mut Pose) {
    draw_shadow(c, pose, 0.0, 74.0);
    c.save();
    c.translate(pose.dx, pose.dy);
    let (px, py) = pose.pivot;
    c.translate(px, py);
    c.rotate_deg(pose.rot);
    c.scale(pose.sx, pose.sy);
    c.translate(-px, -py);

    let out = hex("#14532D");
    let green = hex("#22C55E");
    let belly = hex("#ECFCCB");

    for (bx, paw) in [(58.0f32, pose.paw_l), (92.0, pose.paw_r)] {
        let b = Brush::Solid(green);
        let p = pen(out, 1.8);
        c.draw_rounded_rect(RectF::new(bx, 142.0 - paw, 18.0, 8.0), 4.0, 4.0, Some(&b), Some(p));
        c.draw_ellipse_center(bx - 1.0, 144.0 - paw, 2.4, 2.4, Some(&b), Some(p));
        c.draw_ellipse_center(bx + 9.0, 147.0 - paw, 2.4, 2.4, Some(&b), Some(p));
        c.draw_ellipse_center(bx + 19.0, 144.0 - paw, 2.4, 2.4, Some(&b), Some(p));
    }

    c.draw_ellipse(RectF::new(52.0, 90.0, 56.0, 52.0), Some(&Brush::Solid(green)), Some(pen(out, 2.4)));
    c.draw_ellipse(RectF::new(62.0, 100.0, 36.0, 40.0), Some(&Brush::Solid(belly)), None);

    c.save();
    c.translate(pose.head_dx, pose.head_dy);
    mark_head(c, pose, 0.0, 0.0);
    for ox in [62.0f32, 98.0] {
        c.draw_ellipse_center(ox, 56.0, 11.0, 11.0, Some(&Brush::Solid(green)), Some(pen(out, 2.2)));
        c.draw_ellipse_center(ox, 56.0, 7.5, 7.5, Some(&Brush::Solid(hex("#FACC15"))), Some(pen(out, 2.2)));
        c.draw_rounded_rect(
            RectF::new(ox - 5.0, 54.0, 10.0, 4.0),
            2.0,
            2.0,
            Some(&Brush::Solid(hex("#0F172A"))),
            Some(pen(out, 2.2)),
        );
        c.draw_ellipse_center(ox - 2.0, 53.0, 1.8, 1.8, Some(&Brush::Solid(Color::WHITE)), None);
    }

    c.draw_ellipse(RectF::new(50.0, 60.0, 60.0, 42.0), Some(&Brush::Solid(green)), Some(pen(out, 2.4)));
    let mut smile = CurvePath::from_point(58.0, 82.0);
    smile.quad_to(80.0, 92.0, 102.0, 82.0);
    c.draw_path(&smile, None, Some(pen(out, 2.0)));

    let bl = Brush::Solid(rgba(255, 120, 160, 140));
    c.draw_ellipse_center(58.0, 84.0, 4.5, 3.0, Some(&bl), None);
    c.draw_ellipse_center(102.0, 84.0, 4.5, 3.0, Some(&bl), None);
    c.restore();

    c.restore();
    draw_effects(c, pose);
}
