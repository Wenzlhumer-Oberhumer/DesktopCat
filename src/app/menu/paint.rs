//! Renderer for the animated popup menu: header (portrait or back arrow),
//! rows with icon glyph, label, toggle pill or chevron. Logical units, scaled at draw.
use super::items::{Item, Target};
use crate::gfx::text::FontStyle;
use crate::gfx::{rgba, Brush, Canvas, Pen, RectF};
use crate::theme;
use tiny_skia::Pixmap;

pub const WIDTH: f32 = 272.0;
const PAD: f32 = 8.0;
const HEADER: f32 = 58.0;
const ROW: f32 = 36.0;

pub fn height(n: usize) -> f32 {
    HEADER + PAD + n as f32 * ROW + PAD
}

fn row_rect(i: usize) -> RectF {
    RectF::new(PAD, HEADER + PAD + i as f32 * ROW, WIDTH - 2.0 * PAD, ROW)
}

fn c((r, g, b): theme::Rgb, a: u8) -> tiny_skia::Color {
    rgba(r, g, b, a)
}

/// Menu colours follow the dialogs' theme (light/dark + accent).
pub fn draw(rows: &[Item], title: &str, portrait: &Pixmap, is_root: bool, scale: f32) -> Pixmap {
    theme::refresh_system();
    draw_with(&theme::palette(), rows, title, portrait, is_root, scale)
}

fn draw_with(p: &theme::Palette, rows: &[Item], title: &str, portrait: &Pixmap, is_root: bool, scale: f32) -> Pixmap {
    let h = height(rows.len());
    let mut pm = crate::gfx::new_pixmap((WIDTH * scale).ceil() as u32, (h * scale).ceil() as u32);
    let mut cv = Canvas::new(&mut pm);
    cv.scale(scale, scale);
    let panel = RectF::new(0.5, 0.5, WIDTH - 1.0, h - 1.0);
    cv.draw_rounded_rect(
        panel,
        theme::RADIUS,
        theme::RADIUS,
        Some(&Brush::Linear {
            x0: 0.0, y0: 0.0, x1: 0.0, y1: h,
            stops: vec![(0.0, c(p.panel, 250)), (1.0, c(p.bg, 250))],
        }),
        Some(Pen::round(c(p.border, 200), 1.0)),
    );
    // Header: soft accent glow + portrait (root) or back arrow (sub page).
    cv.draw_rounded_rect(
        RectF::new(4.0, 4.0, WIDTH - 8.0, HEADER - 4.0),
        theme::RADIUS - 3.0,
        theme::RADIUS - 3.0,
        Some(&Brush::Linear {
            x0: 0.0, y0: 0.0, x1: WIDTH, y1: 0.0,
            stops: vec![(0.0, c(p.accent, 70)), (1.0, c(p.accent, 8))],
        }),
        None,
    );
    let tx = if is_root {
        cv.draw_ellipse(RectF::new(12.0, 9.0, 42.0, 42.0), Some(&Brush::Solid(c(p.bg, 200))), None);
        cv.draw_pixmap_at(portrait, 12.0, 9.0, 42.0, 42.0, 1.0);
        64.0
    } else {
        cv.draw_text_upright(FontStyle::Icon, 16.0, RectF::new(12.0, 9.0, 36.0, 42.0), "\u{E72B}", c(p.text, 255));
        52.0
    };
    cv.draw_text_baseline(FontStyle::Bold, 16.0, title, tx, 36.0, c(p.text, 255));
    cv.draw_line(14.0, HEADER + 2.0, WIDTH - 14.0, HEADER + 2.0, Pen::round(c(p.border, 140), 1.0));

    for (i, it) in rows.iter().enumerate() {
        let r = row_rect(i);
        let danger = matches!(it.target, Target::Run(super::tray::MenuCmd::Quit));
        let fg = if danger { c(p.err, 255) } else { c(p.text, 255) };
        let icon = if danger { fg } else { c(p.accent, 255) };
        cv.draw_text_upright(FontStyle::Icon, 15.0, RectF::new(r.x + 4.0, r.y, 30.0, r.h), &it.symbol.to_string(), icon);
        cv.draw_text_baseline(FontStyle::Regular, 14.0, it.label, r.x + 40.0, r.y + r.h * 0.5 + 5.0, fg);
        match (it.check, it.target) {
            (Some(on), _) => {
                let pill = RectF::new(r.x + r.w - 42.0, r.y + 10.0, 32.0, 16.0);
                cv.draw_rounded_rect(pill, 8.0, 8.0,
                    Some(&Brush::Solid(if on { c(p.accent, 255) } else { c(p.input, 255) })),
                    Some(Pen::round(c(p.border, 255), 1.0)));
                let kx = if on { pill.x + pill.w - 14.0 } else { pill.x + 2.0 };
                let knob = if p.dark { p.text } else { (255, 255, 255) };
                cv.draw_ellipse(RectF::new(kx, pill.y + 2.0, 12.0, 12.0), Some(&Brush::Solid(c(knob, 255))), Some(Pen::round(c(p.border, 255), 1.0)));
            }
            (None, Target::Go(_)) => {
                cv.draw_text_upright(FontStyle::Icon, 10.0, RectF::new(r.x + r.w - 28.0, r.y, 20.0, r.h), "\u{E76C}", c(p.muted, 255));
            }
            _ => {}
        }
    }
    drop(cv);
    pm
}

pub fn highlight(frame: &mut Pixmap, rows: &[Item], target: Target, scale: f32) {
    let Some(i) = rows.iter().position(|r| r.target == target) else { return };
    let r = row_rect(i);
    let p = theme::palette();
    let mut cv = Canvas::new(frame);
    cv.scale(scale, scale);
    cv.draw_rounded_rect(r, 9.0, 9.0, Some(&Brush::Solid(c(p.accent, 46))), Some(Pen::round(c(p.accent, 120), 1.0)));
    cv.draw_rounded_rect(RectF::new(r.x + 1.0, r.y + 9.0, 3.0, r.h - 18.0), 1.5, 1.5, Some(&Brush::Solid(c(p.accent, 255))), None);
}

pub fn hit(rows: &[Item], x: f32, y: f32, root: bool) -> Option<Target> {
    if !(0.0..WIDTH).contains(&x) {
        return None;
    }
    if y < HEADER {
        return (!root).then_some(Target::Back);
    }
    let i = ((y - HEADER - PAD) / ROW).floor();
    (i >= 0.0).then(|| rows.get(i as usize).map(|r| r.target)).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hit_maps_rows_and_header() {
        let rows = vec![];
        assert_eq!(hit(&rows, 10.0, 10.0, false), Some(Target::Back));
        assert_eq!(hit(&rows, 10.0, 10.0, true), None);
        assert_eq!(hit(&rows, 10.0, HEADER + PAD + 1.0, true), None);
    }

    #[test]
    fn menu_follows_light_and_dark_palette() {
        let rows = vec![
            Item { label: "Chat", symbol: '\u{E8BD}', target: Target::Go(super::super::items::Page::Care), check: None },
            Item { label: "Toggle", symbol: '\u{E7FC}', target: Target::Close, check: Some(true) },
        ];
        let portrait = crate::gfx::new_pixmap(42, 42);
        let mid = |pm: &Pixmap| pm.pixel(WIDTH as u32 / 2, (HEADER + PAD + ROW * 2.0 + 4.0) as u32).unwrap();
        let dark = draw_with(&theme::Palette::resolve(true, theme::ACCENT), &rows, "Kylie", &portrait, true, 1.0);
        let light = draw_with(&theme::Palette::resolve(false, theme::ACCENT), &rows, "Kylie", &portrait, true, 1.0);
        assert!(mid(&dark).red() < 80, "dark menu body should be dark");
        assert!(mid(&light).red() > 200, "light menu body should be light");
        if let Ok(dir) = std::env::var("MENU_PNG_DIR") {
            dark.save_png(format!("{dir}/menu_dark.png")).unwrap();
            light.save_png(format!("{dir}/menu_light.png")).unwrap();
        }
    }
}
