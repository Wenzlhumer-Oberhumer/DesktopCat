//! Fur patterns and the drawing of the player's own animals. Kylie's drawing never comes here.

use super::chars_animals::{draw_animal_bunny, draw_animal_fox};
use super::chars_cats_dogs::{draw_cat_body, draw_dog_body, CatColors, DogColors};
use super::custom::CustomChar;
use super::effects::{heart_path, pen};
use super::Pose;
use crate::gfx::{hex, Brush, Canvas, CurvePath, Pen, RectF};
use tiny_skia::Color;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pattern {
    Stripes,
    Spots,
    Patch,
    Hearts,
}

/// `None` for every built-in animal: nothing is drawn, the picture stays bit-identical.
pub type Mark = Option<(Pattern, Color)>;

/// Draws the pattern inside the ellipse `r` (a head or a body), then its outline again.
pub fn draw_mark(c: &mut Canvas<'_>, mark: Mark, r: RectF, head: bool, outline: Pen) {
    let Some((kind, color)) = mark else { return };
    let mut shape = CurvePath::new();
    shape.add_ellipse(r);
    let fill = Brush::Solid(color);
    // Positions are given on a unit square over the ellipse, sizes relative to its width.
    let at = |x: f32, y: f32| (r.x + r.w * x, r.y + r.h * y);
    let s = r.w / 92.0;
    c.save();
    c.set_clip_path(&shape);
    match (kind, head) {
        (Pattern::Stripes, true) => {
            let p = pen(color, 4.4 * s);
            for (x0, y0, x1, y1) in [(0.5, -0.02, 0.5, 0.2), (0.39, 0.0, 0.42, 0.17), (0.61, 0.0, 0.58, 0.17), (0.0, 0.58, 0.13, 0.62), (0.0, 0.72, 0.12, 0.73), (1.0, 0.58, 0.87, 0.62), (1.0, 0.72, 0.88, 0.73)] {
                let (a, b) = (at(x0, y0), at(x1, y1));
                c.draw_line(a.0, a.1, b.0, b.1, p);
            }
        }
        (Pattern::Stripes, false) => {
            let p = pen(color, 5.6 * s);
            for y in [0.3, 0.5, 0.7] {
                for (x0, x1) in [(-0.02, 0.2), (1.02, 0.8)] {
                    let (a, b) = (at(x0, y - 0.05), at(x1, y + 0.03));
                    c.draw_line(a.0, a.1, b.0, b.1, p);
                }
            }
        }
        (Pattern::Spots, _) => {
            let spots: &[(f32, f32, f32)] = if head {
                &[(0.5, 0.1, 5.0), (0.33, 0.17, 3.6), (0.68, 0.16, 4.2), (0.08, 0.62, 3.8), (0.92, 0.6, 4.4), (0.15, 0.8, 2.8), (0.86, 0.79, 3.0)]
            } else {
                &[(0.1, 0.45, 6.4), (0.9, 0.4, 6.0), (0.17, 0.75, 5.0), (0.85, 0.7, 5.6), (0.24, 0.2, 4.6), (0.75, 0.18, 4.2)]
            };
            for &(x, y, d) in spots {
                let (x, y) = at(x, y);
                c.draw_ellipse_center(x, y, d * s * 1.15, d * s, Some(&fill), None);
            }
        }
        (Pattern::Patch, true) => {
            let (x, y) = at(0.77, 0.4);
            c.draw_ellipse_center(x, y, 21.0 * s, 24.0 * s, Some(&fill), None);
        }
        (Pattern::Patch, false) => {
            for (x, y, rx, ry) in [(0.08, 0.4, 20.0, 24.0), (0.95, 0.78, 16.0, 14.0)] {
                let (x, y) = at(x, y);
                c.draw_ellipse_center(x, y, rx * s, ry * s, Some(&fill), None);
            }
        }
        (Pattern::Hearts, _) => {
            let hearts: &[(f32, f32, f32)] = if head { &[(0.5, 0.12, 4.6), (0.1, 0.68, 3.4), (0.9, 0.68, 3.4)] } else { &[(0.12, 0.45, 5.4), (0.88, 0.45, 5.4), (0.2, 0.75, 4.2), (0.8, 0.75, 4.2)] };
            for &(x, y, d) in hearts {
                let (x, y) = at(x, y);
                c.draw_path(&heart_path(x, y, d * s), Some(&fill), None);
            }
        }
    }
    c.restore();
    c.draw_ellipse(r, None, Some(outline));
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    let f = |x: f32, y: f32| (x + (y - x) * t).clamp(0.0, 1.0);
    Color::from_rgba(f(a.red(), b.red()), f(a.green(), b.green()), f(a.blue(), b.blue()), 1.0).unwrap_or(a)
}

pub(super) fn draw_own(c: &mut Canvas<'_>, pose: &mut Pose, own: &CustomChar) {
    let k = |i: usize| own.colors.get(i).map_or("#888888", String::as_str);
    let kind = match own.pattern.as_str() {
        "stripes" => Some(Pattern::Stripes),
        "spots" => Some(Pattern::Spots),
        "patch" => Some(Pattern::Patch),
        "hearts" => Some(Pattern::Hearts),
        _ => None,
    };
    let mark: Mark = kind.map(|p| (p, hex(&own.pattern_color)));
    let fur = hex(k(1));
    match own.base.as_str() {
        "cat" => {
            let eye = hex(k(3));
            let colors = CatColors {
                black: fur,
                light: mix(fur, Color::WHITE, 0.14),
                out: hex(k(0)),
                white: hex(k(2)),
                ear: mix(fur, hex("#FF9DB5"), 0.6),
                eye: (mix(eye, Color::BLACK, 0.35), eye),
                ribbon: hex(k(4)),
                mark,
            };
            draw_cat_body(c, pose, &colors)
        }
        "dog" => draw_dog_body(c, pose, &DogColors { fur, light: mix(fur, Color::WHITE, 0.2), out: hex(k(0)), cream: hex(k(2)), bandana: hex(k(3)), mark }),
        "bunny" => draw_animal_bunny(c, pose, (k(0), k(1), k(2)), mark),
        _ => draw_animal_fox(c, pose, (k(0), k(1), k(2), k(3), k(4)), mark),
    }
}
