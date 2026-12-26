pub mod layered_window;
pub mod text;

use std::f32::consts::PI;
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint, Path,
    PathBuilder, Pixmap, PixmapPaint, Point, RadialGradient, Rect, SpreadMode, Stroke, Transform,
};

use text::FontStyle;

#[derive(Debug, Clone, Copy)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn center(self) -> (f32, f32) {
        (self.x + self.w * 0.5, self.y + self.h * 0.5)
    }

    pub fn adjusted(self, dx1: f32, dy1: f32, dx2: f32, dy2: f32) -> Self {
        Self {
            x: self.x + dx1,
            y: self.y + dy1,
            w: (self.w - dx1 + dx2).max(0.0),
            h: (self.h - dy1 + dy2).max(0.0),
        }
    }
}

pub fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color::from_rgba8(r, g, b, a)
}

pub fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba8(r, g, b, 255)
}

pub fn hex(s: &str) -> Color {
    let s = s.trim_start_matches('#');
    if s.len() == 6 {
        let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(0);
        let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(0);
        let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(0);
        return Color::from_rgba8(r, g, b, 255);
    }
    if s.len() == 8 {
        let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(0);
        let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(0);
        let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(0);
        let a = u8::from_str_radix(&s[6..8], 16).unwrap_or(255);
        return Color::from_rgba8(r, g, b, a);
    }
    Color::BLACK
}

#[derive(Debug, Clone)]
pub enum Brush {
    Solid(Color),
    Linear {
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        stops: Vec<(f32, Color)>,
    },
    Radial {
        cx: f32,
        cy: f32,
        r: f32,
        stops: Vec<(f32, Color)>,
    },
}

impl From<Color> for Brush {
    fn from(c: Color) -> Self {
        Self::Solid(c)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Pen {
    pub color: Color,
    pub width: f32,
    pub round: bool,
}

impl Pen {
    pub const fn round(color: Color, width: f32) -> Self {
        Self {
            color,
            width,
            round: true,
        }
    }

    pub const fn square(color: Color, width: f32) -> Self {
        Self {
            color,
            width,
            round: false,
        }
    }
}

#[derive(Debug, Clone)]
pub enum PathSeg {
    Move(f32, f32),
    Line(f32, f32),
    Quad(f32, f32, f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Close,
}

#[derive(Debug, Clone, Default)]
pub struct CurvePath {
    pub segs: Vec<PathSeg>,
    cur: (f32, f32),
    start: (f32, f32),
}

impl CurvePath {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_point(x: f32, y: f32) -> Self {
        let mut p = Self::new();
        p.move_to(x, y);
        p
    }

    pub fn move_to(&mut self, x: f32, y: f32) {
        self.segs.push(PathSeg::Move(x, y));
        self.cur = (x, y);
        self.start = (x, y);
    }

    pub fn line_to(&mut self, x: f32, y: f32) {
        if self.segs.is_empty() {
            self.move_to(x, y);
        } else {
            self.segs.push(PathSeg::Line(x, y));
            self.cur = (x, y);
        }
    }

    pub fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.segs.push(PathSeg::Quad(cx, cy, x, y));
        self.cur = (x, y);
    }

    pub fn cubic_to(&mut self, c1x: f32, c1y: f32, c2x: f32, c2y: f32, x: f32, y: f32) {
        self.segs.push(PathSeg::Cubic(c1x, c1y, c2x, c2y, x, y));
        self.cur = (x, y);
    }

    pub fn close(&mut self) {
        self.segs.push(PathSeg::Close);
        self.cur = self.start;
    }

    pub fn add_ellipse(&mut self, r: RectF) {
        let cx = r.x + r.w * 0.5;
        let cy = r.y + r.h * 0.5;
        let rx = r.w * 0.5;
        let ry = r.h * 0.5;
        const K: f32 = 0.55228475;
        let kx = rx * K;
        let ky = ry * K;
        self.move_to(cx + rx, cy);
        self.cubic_to(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry);
        self.cubic_to(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy);
        self.cubic_to(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry);
        self.cubic_to(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy);
        self.close();
    }

    pub fn add_rounded_rect(&mut self, r: RectF, rx_in: f32, ry_in: f32) {
        let rx = rx_in.min(r.w * 0.5).max(0.0);
        let ry = ry_in.min(r.h * 0.5).max(0.0);
        if rx <= 0.01 || ry <= 0.01 {
            self.move_to(r.x, r.y);
            self.line_to(r.x + r.w, r.y);
            self.line_to(r.x + r.w, r.y + r.h);
            self.line_to(r.x, r.y + r.h);
            self.close();
            return;
        }
        const K: f32 = 0.55228475;
        let kx = rx * K;
        let ky = ry * K;
        self.move_to(r.x + rx, r.y);
        self.line_to(r.x + r.w - rx, r.y);
        self.cubic_to(
            r.x + r.w - rx + kx,
            r.y,
            r.x + r.w,
            r.y + ry - ky,
            r.x + r.w,
            r.y + ry,
        );
        self.line_to(r.x + r.w, r.y + r.h - ry);
        self.cubic_to(
            r.x + r.w,
            r.y + r.h - ry + ky,
            r.x + r.w - rx + kx,
            r.y + r.h,
            r.x + r.w - rx,
            r.y + r.h,
        );
        self.line_to(r.x + rx, r.y + r.h);
        self.cubic_to(
            r.x + rx - kx,
            r.y + r.h,
            r.x,
            r.y + r.h - ry + ky,
            r.x,
            r.y + r.h - ry,
        );
        self.line_to(r.x, r.y + ry);
        self.cubic_to(r.x, r.y + ry - ky, r.x + rx - kx, r.y, r.x + rx, r.y);
        self.close();
    }

    pub fn add_polygon(&mut self, pts: &[(f32, f32)], close: bool) {
        if pts.is_empty() {
            return;
        }
        self.move_to(pts[0].0, pts[0].1);
        for &(x, y) in &pts[1..] {
            self.line_to(x, y);
        }
        if close {
            self.close();
        }
    }

    /// Qt-compatible `arcTo(rect, start_deg, sweep_deg)`:
    /// `0 deg = +X`, positive = CCW in Y-down screen coords (`+90 deg` = UP).
    /// Connects current point to arc start with `line_to` (or `move_to` if empty).
    pub fn arc_to_qt(&mut self, r: RectF, start_deg: f32, sweep_deg: f32, connect_with_line: bool) {
        let cx = r.x + r.w * 0.5;
        let cy = r.y + r.h * 0.5;
        let rx = r.w * 0.5;
        let ry = r.h * 0.5;
        if rx <= 0.0 || ry <= 0.0 || sweep_deg.abs() < 1e-4 {
            return;
        }
        let steps = ((sweep_deg.abs() / 45.0).ceil() as usize).max(1);
        let d_deg = sweep_deg / steps as f32;
        let pt_at = |deg: f32| -> (f32, f32) {
            let rad = deg.to_radians();
            (cx + rx * rad.cos(), cy - ry * rad.sin())
        };
        let s0 = pt_at(start_deg);
        if connect_with_line && !self.segs.is_empty() {
            self.line_to(s0.0, s0.1);
        } else {
            self.move_to(s0.0, s0.1);
        }

        for i in 0..steps {
            let a0 = start_deg + i as f32 * d_deg;
            let a1 = a0 + d_deg;
            let rad0 = a0.to_radians();
            let rad1 = a1.to_radians();
            let delta = rad1 - rad0;
            let alpha = (4.0 / 3.0) * (delta / 4.0).tan();
            let (cos0, sin0) = (rad0.cos(), rad0.sin());
            let (cos1, sin1) = (rad1.cos(), rad1.sin());
            // Derivative of (cos a, -sin a) w.r.t a is (-sin a, -cos a)
            let p1x = cx + rx * (cos0 - alpha * sin0);
            let p1y = cy - ry * (sin0 + alpha * cos0);
            let p2x = cx + rx * (cos1 + alpha * sin1);
            let p2y = cy - ry * (sin1 - alpha * cos1);
            let p3x = cx + rx * cos1;
            let p3y = cy - ry * sin1;
            self.cubic_to(p1x, p1y, p2x, p2y, p3x, p3y);
        }
    }

    pub fn to_skia(&self) -> Option<Path> {
        let mut pb = PathBuilder::new();
        for seg in &self.segs {
            match *seg {
                PathSeg::Move(x, y) => pb.move_to(x, y),
                PathSeg::Line(x, y) => pb.line_to(x, y),
                PathSeg::Quad(cx, cy, x, y) => pb.quad_to(cx, cy, x, y),
                PathSeg::Cubic(c1x, c1y, c2x, c2y, x, y) => pb.cubic_to(c1x, c1y, c2x, c2y, x, y),
                PathSeg::Close => pb.close(),
            }
        }
        pb.finish()
    }

    fn sample_polyline(&self) -> Vec<(f32, f32)> {
        let mut pts = Vec::new();
        let mut cur = (0.0f32, 0.0f32);
        let mut start = (0.0f32, 0.0f32);
        for seg in &self.segs {
            match *seg {
                PathSeg::Move(x, y) => {
                    cur = (x, y);
                    start = cur;
                    pts.push(cur);
                }
                PathSeg::Line(x, y) => {
                    cur = (x, y);
                    pts.push(cur);
                }
                PathSeg::Quad(cx, cy, x, y) => {
                    let steps = 24;
                    let (x0, y0) = cur;
                    for i in 1..=steps {
                        let t = i as f32 / steps as f32;
                        let u = 1.0 - t;
                        pts.push((
                            u * u * x0 + 2.0 * u * t * cx + t * t * x,
                            u * u * y0 + 2.0 * u * t * cy + t * t * y,
                        ));
                    }
                    cur = (x, y);
                }
                PathSeg::Cubic(c1x, c1y, c2x, c2y, x, y) => {
                    let steps = 32;
                    let (x0, y0) = cur;
                    for i in 1..=steps {
                        let t = i as f32 / steps as f32;
                        let u = 1.0 - t;
                        pts.push((
                            u * u * u * x0
                                + 3.0 * u * u * t * c1x
                                + 3.0 * u * t * t * c2x
                                + t * t * t * x,
                            u * u * u * y0
                                + 3.0 * u * u * t * c1y
                                + 3.0 * u * t * t * c2y
                                + t * t * t * y,
                        ));
                    }
                    cur = (x, y);
                }
                PathSeg::Close => {
                    cur = start;
                    pts.push(cur);
                }
            }
        }
        pts
    }

    pub fn point_and_angle_at_percent(&self, frac: f32) -> ((f32, f32), f32) {
        let pts = self.sample_polyline();
        if pts.len() < 2 {
            let p = pts.first().copied().unwrap_or((0.0, 0.0));
            return (p, 0.0);
        }
        let mut cum = Vec::with_capacity(pts.len());
        cum.push(0.0f32);
        let mut total = 0.0f32;
        for w in pts.windows(2) {
            let d = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
            total += d;
            cum.push(total);
        }
        if total <= 1e-6 {
            return (pts[0], 0.0);
        }
        let target = frac.clamp(0.0, 1.0) * total;
        let idx = cum
            .binary_search_by(|v| v.partial_cmp(&target).unwrap_or(std::cmp::Ordering::Equal))
            .unwrap_or_else(|i| i.saturating_sub(1))
            .min(pts.len() - 2);
        let seg_len = (cum[idx + 1] - cum[idx]).max(1e-6);
        let local = ((target - cum[idx]) / seg_len).clamp(0.0, 1.0);
        let (x0, y0) = pts[idx];
        let (x1, y1) = pts[idx + 1];
        let px = x0 + (x1 - x0) * local;
        let py = y0 + (y1 - y0) * local;
        let angle_ccw = (-(y1 - y0)).atan2(x1 - x0).to_degrees();
        ((px, py), angle_ccw)
    }

    pub fn point_at_percent(&self, frac: f32) -> (f32, f32) {
        self.point_and_angle_at_percent(frac).0
    }

    pub fn angle_at_percent(&self, frac: f32) -> f32 {
        self.point_and_angle_at_percent(frac).1
    }
}

/// Analytic crescent path: circle `(cx1, cy1, r1)` minus circle `(cx2, cy2, r2)`.
pub fn crescent_moon_path(cx1: f32, cy1: f32, r1: f32, cx2: f32, cy2: f32, r2: f32) -> CurvePath {
    let dx = cx2 - cx1;
    let dy = cy2 - cy1;
    let d = dx.hypot(dy);
    if d <= 1e-4 || d >= r1 + r2 || d <= (r1 - r2).abs() {
        let mut p = CurvePath::new();
        p.add_ellipse(RectF::new(cx1 - r1, cy1 - r1, r1 * 2.0, r1 * 2.0));
        return p;
    }
    let a = (r1 * r1 - r2 * r2 + d * d) / (2.0 * d);
    let h = (r1 * r1 - a * a).max(0.0).sqrt();
    let mx = cx1 + a * dx / d;
    let my = cy1 + a * dy / d;
    let ix1 = mx + h * (-dy / d);
    let iy1 = my + h * (dx / d);
    let ix2 = mx - h * (-dy / d);
    let iy2 = my - h * (dx / d);

    // Qt angles (CCW in Y-down) from center 1 and center 2
    let qt_ang = |cx: f32, cy: f32, px: f32, py: f32| -> f32 {
        (-(py - cy)).atan2(px - cx).to_degrees()
    };
    let a1_start = qt_ang(cx1, cy1, ix1, iy1);
    let a1_end = qt_ang(cx1, cy1, ix2, iy2);
    let mut sweep1 = (a1_end - a1_start).rem_euclid(360.0);
    // Ensure outer arc goes AWAY from center 2 (the side opposite dx,dy)
    let mid1_deg = a1_start + sweep1 * 0.5;
    let mid1_x = cx1 + r1 * mid1_deg.to_radians().cos();
    let mid1_y = cy1 - r1 * mid1_deg.to_radians().sin();
    if (mid1_x - cx2).hypot(mid1_y - cy2) < r2 {
        sweep1 -= 360.0;
    }

    let a2_start = qt_ang(cx2, cy2, ix2, iy2);
    let a2_end = qt_ang(cx2, cy2, ix1, iy1);
    let mut sweep2 = (a2_end - a2_start).rem_euclid(360.0);
    let mid2_deg = a2_start + sweep2 * 0.5;
    let mid2_x = cx2 + r2 * mid2_deg.to_radians().cos();
    let mid2_y = cy2 - r2 * mid2_deg.to_radians().sin();
    if (mid2_x - cx1).hypot(mid2_y - cy1) > r1 {
        sweep2 -= 360.0;
    }

    let mut path = CurvePath::new();
    path.arc_to_qt(
        RectF::new(cx1 - r1, cy1 - r1, r1 * 2.0, r1 * 2.0),
        a1_start,
        sweep1,
        false,
    );
    path.arc_to_qt(
        RectF::new(cx2 - r2, cy2 - r2, r2 * 2.0, r2 * 2.0),
        a2_start,
        sweep2,
        true,
    );
    path.close();
    path
}

pub struct Canvas<'a> {
    pub pixmap: &'a mut Pixmap,
    /// When set, path draws go to Direct2D instead of `pixmap` (clips are CPU-only).
    #[cfg(target_os = "windows")]
    gpu: Option<&'a d2d::GpuTarget>,
    stack: Vec<(Transform, Option<Mask>)>,
    pub transform: Transform,
    clip: Option<Mask>,
}

impl<'a> Canvas<'a> {
    pub fn new(pixmap: &'a mut Pixmap) -> Self {
        Self {
            pixmap,
            #[cfg(target_os = "windows")]
            gpu: None,
            stack: Vec::new(),
            transform: Transform::identity(),
            clip: None,
        }
    }

    #[cfg(target_os = "windows")]
    pub fn new_gpu(dummy: &'a mut Pixmap, gpu: &'a d2d::GpuTarget) -> Self {
        let mut c = Self::new(dummy);
        c.gpu = Some(gpu);
        c
    }

    pub fn save(&mut self) {
        self.stack.push((self.transform, self.clip.clone()));
    }

    pub fn restore(&mut self) {
        if let Some((xf, cl)) = self.stack.pop() {
            self.transform = xf;
            self.clip = cl;
        }
    }

    pub fn translate(&mut self, dx: f32, dy: f32) {
        self.transform = self.transform.pre_translate(dx, dy);
    }

    pub fn rotate_deg(&mut self, deg: f32) {
        self.transform = self.transform.pre_concat(Transform::from_rotate(deg));
    }

    pub fn scale(&mut self, sx: f32, sy: f32) {
        self.transform = self.transform.pre_scale(sx, sy);
    }

    pub fn set_transform(&mut self, xf: Transform, combine: bool) {
        if combine {
            self.transform = self.transform.pre_concat(xf);
        } else {
            self.transform = xf;
        }
    }

    pub fn is_flipped(&self) -> bool {
        let m = self.transform;
        m.sx * m.sy - m.kx * m.ky < 0.0
    }

    pub fn set_clip_path(&mut self, path: &CurvePath) {
        let Some(sk_path) = path.to_skia() else { return };
        let Some(mut mask) = Mask::new(self.pixmap.width(), self.pixmap.height()) else {
            return;
        };
        mask.fill_path(&sk_path, FillRule::Winding, true, self.transform);
        self.clip = Some(mask);
    }

    fn make_paint<'b>(&self, brush: &'b Brush) -> Paint<'b> {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        match brush {
            Brush::Solid(c) => paint.set_color(*c),
            Brush::Linear { x0, y0, x1, y1, stops } => {
                let gstops: Vec<GradientStop> = stops
                    .iter()
                    .map(|&(p, c)| GradientStop::new(p, c))
                    .collect();
                if let Some(sh) = LinearGradient::new(
                    Point::from_xy(*x0, *y0),
                    Point::from_xy(*x1, *y1),
                    gstops,
                    SpreadMode::Pad,
                    Transform::identity(),
                ) {
                    paint.shader = sh;
                }
            }
            Brush::Radial { cx, cy, r, stops } => {
                let gstops: Vec<GradientStop> = stops
                    .iter()
                    .map(|&(p, c)| GradientStop::new(p, c))
                    .collect();
                if let Some(sh) = RadialGradient::new(
                    Point::from_xy(*cx, *cy),
                    Point::from_xy(*cx, *cy),
                    (*r).max(0.01),
                    gstops,
                    SpreadMode::Pad,
                    Transform::identity(),
                ) {
                    paint.shader = sh;
                }
            }
        }
        paint
    }

    pub fn draw_skia_path(&mut self, path: &Path, brush: Option<&Brush>, pen: Option<Pen>) {
        #[cfg(target_os = "windows")]
        if let Some(g) = self.gpu {
            g.draw_path(path, brush, pen, self.transform);
            return;
        }
        if let Some(b) = brush {
            let paint = self.make_paint(b);
            self.pixmap.fill_path(
                path,
                &paint,
                FillRule::Winding,
                self.transform,
                self.clip.as_ref(),
            );
        }
        if let Some(p) = pen {
            let mut paint = Paint::default();
            paint.anti_alias = true;
            paint.set_color(p.color);
            let mut stroke = Stroke {
                width: p.width,
                ..Default::default()
            };
            if p.round {
                stroke.line_cap = LineCap::Round;
                stroke.line_join = LineJoin::Round;
            } else {
                stroke.line_cap = LineCap::Square;
                stroke.line_join = LineJoin::Bevel;
            }
            self.pixmap
                .stroke_path(path, &paint, &stroke, self.transform, self.clip.as_ref());
        }
    }

    pub fn draw_path(&mut self, path: &CurvePath, brush: Option<&Brush>, pen: Option<Pen>) {
        if let Some(sk) = path.to_skia() {
            self.draw_skia_path(&sk, brush, pen);
        }
    }

    pub fn draw_ellipse(&mut self, rect: RectF, brush: Option<&Brush>, pen: Option<Pen>) {
        #[cfg(target_os = "windows")]
        if let Some(g) = self.gpu {
            g.ellipse(rect, brush, pen, self.transform);
            return;
        }
        let mut p = CurvePath::new();
        p.add_ellipse(rect);
        self.draw_path(&p, brush, pen);
    }

    pub fn draw_ellipse_center(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, brush: Option<&Brush>, pen: Option<Pen>) {
        self.draw_ellipse(RectF::new(cx - rx, cy - ry, rx * 2.0, ry * 2.0), brush, pen);
    }

    pub fn draw_rect(&mut self, rect: RectF, brush: Option<&Brush>, pen: Option<Pen>) {
        #[cfg(target_os = "windows")]
        if let Some(g) = self.gpu {
            g.rounded_rect(rect, 0.0, 0.0, brush, pen, self.transform);
            return;
        }
        if let Some(r) = Rect::from_xywh(rect.x, rect.y, rect.w.max(0.01), rect.h.max(0.01)) {
            let sk = PathBuilder::from_rect(r);
            self.draw_skia_path(&sk, brush, pen);
        }
    }

    pub fn draw_rounded_rect(&mut self, rect: RectF, rx: f32, ry: f32, brush: Option<&Brush>, pen: Option<Pen>) {
        #[cfg(target_os = "windows")]
        if let Some(g) = self.gpu {
            g.rounded_rect(rect, rx, ry, brush, pen, self.transform);
            return;
        }
        let mut p = CurvePath::new();
        p.add_rounded_rect(rect, rx, ry);
        self.draw_path(&p, brush, pen);
    }

    pub fn draw_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, pen: Pen) {
        #[cfg(target_os = "windows")]
        if let Some(g) = self.gpu {
            g.line(x0, y0, x1, y1, pen, self.transform);
            return;
        }
        let mut pb = PathBuilder::new();
        pb.move_to(x0, y0);
        pb.line_to(x1, y1);
        if let Some(sk) = pb.finish() {
            self.draw_skia_path(&sk, None, Some(pen));
        }
    }

    pub fn draw_polygon(&mut self, pts: &[(f32, f32)], brush: Option<&Brush>, pen: Option<Pen>) {
        let mut p = CurvePath::new();
        p.add_polygon(pts, true);
        self.draw_path(&p, brush, pen);
    }

    pub fn draw_arc_qt(&mut self, rect: RectF, start16: i32, span16: i32, pen: Pen) {
        let mut p = CurvePath::new();
        p.arc_to_qt(rect, start16 as f32 / 16.0, span16 as f32 / 16.0, false);
        self.draw_path(&p, None, Some(pen));
    }

    /// A picture under any transform, on the CPU or the GPU.
    fn blit(&mut self, src: &Pixmap, xf: Transform, opacity: f32) {
        #[cfg(target_os = "windows")]
        if let Some(g) = self.gpu {
            return g.picture(src, opacity, xf);
        }
        let paint = PixmapPaint { opacity, quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
        self.pixmap.draw_pixmap(0, 0, src.as_ref(), &paint, xf, self.clip.as_ref());
    }

    /// Text comes at twice its size; under a bigger zoom it is set bigger, so it stays sharp.
    fn text(&mut self, style: FontStyle, px: f32, text: &str, color: Color, place: impl FnOnce(f32, f32, f32) -> (f32, f32)) {
        let zoom = (self.transform.sx.hypot(self.transform.ky) / 2.0).max(1.0);
        let Some((pm, base)) = text::render_text_pixmap(style, px * zoom, text, color) else { return };
        let k = 0.5 / zoom;
        let (x, y) = place(pm.width() as f32 * k, pm.height() as f32 * k, base / zoom);
        let xf = self.transform.pre_translate(x, y).pre_scale(k, k);
        self.blit(&pm, xf, 1.0);
    }

    pub fn draw_text_baseline(&mut self, style: FontStyle, px: f32, text: &str, x: f32, y: f32, color: Color) {
        self.text(style, px, text, color, |_, _, base| (x, y - base));
    }

    pub fn draw_text_upright(&mut self, style: FontStyle, px: f32, rect: RectF, text: &str, color: Color) {
        let flipped = self.is_flipped();
        if flipped {
            let (cx, cy) = rect.center();
            self.save();
            self.translate(cx, cy);
            self.scale(-1.0, 1.0);
            self.translate(-cx, -cy);
        }
        self.text(style, px, text, color, |w, h, _| (rect.x + (rect.w - w) * 0.5, rect.y + (rect.h - h) * 0.5));
        if flipped {
            self.restore();
        }
    }

    pub fn draw_pixmap_at(&mut self, src: &Pixmap, x: f32, y: f32, w: f32, h: f32, alpha: f32) {
        let xf = self.transform.pre_translate(x, y).pre_scale(w / src.width().max(1) as f32, h / src.height().max(1) as f32);
        self.blit(src, xf, alpha.clamp(0.0, 1.0));
    }
}

pub fn new_pixmap(w: u32, h: u32) -> Pixmap {
    Pixmap::new(w.max(1), h.max(1)).expect("pixmap allocation")
}

pub fn angle_sin(deg: f32) -> f32 {
    (deg * PI / 180.0).sin()
}

#[cfg(target_os = "windows")]
pub mod d2d;

#[cfg(not(target_os = "windows"))]
pub mod d2d {
    pub struct GpuTarget;
    impl GpuTarget {
        pub fn new(_hwnd: isize, _w: u32, _h: u32) -> Option<Self> {
            None
        }
    }
}

/// GPU overlay rendering on/off (cfg "gfx.gpu", default on); read by the render workers.
pub static GPU_ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// True when overlays should use the GPU path: enabled in settings, a hardware D3D11
/// device exists, and no GPU failure happened this session.
pub fn gpu_wanted() -> bool {
    #[cfg(target_os = "windows")]
    return GPU_ENABLED.load(std::sync::atomic::Ordering::Relaxed) && d2d::hardware_available();
    #[cfg(not(target_os = "windows"))]
    false
}
