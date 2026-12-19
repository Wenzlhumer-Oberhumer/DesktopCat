use fontdue::{Font, FontSettings};
use std::sync::OnceLock;
use tiny_skia::{Color, IntSize, Mask, Pixmap, PixmapPaint, Transform};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontStyle {
    Regular,
    Bold,
    Black,
    Print,
    Icon,
}

pub struct FontManager {
    regular: Font,
    bold: Font,
    black: Font,
    print: Font,
    icon: Font,
}

fn load_font_bytes(candidates: &[&str]) -> Option<Font> {
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            if let Ok(font) = Font::from_bytes(bytes, FontSettings::default()) {
                return Some(font);
            }
        }
    }
    None
}

impl FontManager {
    fn load() -> Self {
        let regular = load_font_bytes(&[
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\arial.ttf",
        ])
        .unwrap_or_else(|| {
            // Fallback minimal font from epaint_default_fonts or panic-free empty?
            // Windows always has segoeui.ttf or arial.ttf; embed nothing extra unless needed
            Font::from_bytes(&[][..], FontSettings::default()).unwrap()
        });
        let bold = load_font_bytes(&[
            r"C:\Windows\Fonts\segoeuib.ttf",
            r"C:\Windows\Fonts\arialbd.ttf",
        ])
        .unwrap_or_else(|| regular.clone());
        let black = load_font_bytes(&[
            r"C:\Windows\Fonts\seguibl.ttf",
            r"C:\Windows\Fonts\segoeuib.ttf",
        ])
        .unwrap_or_else(|| bold.clone());
        let print = load_font_bytes(&[
            r"C:\Windows\Fonts\segoepr.ttf",
            r"C:\Windows\Fonts\segoeprb.ttf",
            r"C:\Windows\Fonts\segoeui.ttf",
        ])
        .unwrap_or_else(|| regular.clone());
        let icon = load_font_bytes(&[
            r"C:\Windows\Fonts\SegoeIcons.ttf",
            r"C:\Windows\Fonts\segmdl2.ttf",
        ])
        .unwrap_or_else(|| regular.clone());
        Self {
            regular,
            bold,
            black,
            print,
            icon,
        }
    }

    pub fn font(&self, style: FontStyle) -> &Font {
        match style {
            FontStyle::Regular => &self.regular,
            FontStyle::Bold => &self.bold,
            FontStyle::Black => &self.black,
            FontStyle::Print => &self.print,
            FontStyle::Icon => &self.icon,
        }
    }
}

pub fn fonts() -> &'static FontManager {
    static FM: OnceLock<FontManager> = OnceLock::new();
    FM.get_or_init(FontManager::load)
}

pub fn measure_text(style: FontStyle, px: f32, text: &str) -> (f32, f32) {
    let font = fonts().font(style);
    let mut width = 0.0f32;
    let line_metrics = font.horizontal_line_metrics(px);
    let height = line_metrics
        .map(|m| m.ascent - m.descent)
        .unwrap_or(px * 1.25);
    for ch in text.chars() {
        let (metrics, _) = font.rasterize(ch, px);
        width += metrics.advance_width;
    }
    (width, height)
}

pub fn wrap_text(style: FontStyle, px: f32, text: &str, max_width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for raw_line in text.split('\n') {
        if raw_line.trim().is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut cur = String::new();
        for word in raw_line.split_whitespace() {
            let cand = if cur.is_empty() {
                word.to_string()
            } else {
                format!("{cur} {word}")
            };
            let (w, _) = measure_text(style, px, &cand);
            if w <= max_width || cur.is_empty() {
                cur = cand;
            } else {
                lines.push(cur);
                cur = word.to_string();
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn render_text_pixmap(style: FontStyle, px: f32, text: &str, color: Color) -> Option<(Pixmap, f32)> {
    if text.is_empty() || color.alpha() <= 0.001 {
        return None;
    }
    let font = fonts().font(style);
    let scale = 2.0f32; // 2x supersampling for crisp subpixel transform rendering
    let spx = (px * scale).max(6.0);
    let lm = font.horizontal_line_metrics(spx);
    let ascent = lm.map(|m| m.ascent).unwrap_or(spx * 0.8);
    let descent = lm.map(|m| m.descent).unwrap_or(-spx * 0.2);

    let mut glyphs = Vec::new();
    let mut cursor_x = 0.0f32;
    let mut min_y = 0i32;
    let mut max_y = (ascent - descent).ceil() as i32;
    for ch in text.chars() {
        let (metrics, bitmap) = font.rasterize(ch, spx);
        let gx = cursor_x.round() as i32 + metrics.xmin;
        let gy = ascent.round() as i32 - metrics.height as i32 - metrics.ymin;
        min_y = min_y.min(gy);
        max_y = max_y.max(gy + metrics.height as i32);
        cursor_x += metrics.advance_width;
        glyphs.push((gx, gy, metrics, bitmap));
    }

    let w = (cursor_x.ceil() as i32 + 4).max(1) as u32;
    let h = (max_y - min_y + 4).max(1) as u32;
    let size = IntSize::from_wh(w, h)?;
    let mut pm = Pixmap::new(size.width(), size.height())?;

    let cr = (color.red() * 255.0).round() as u8;
    let cg = (color.green() * 255.0).round() as u8;
    let cb = (color.blue() * 255.0).round() as u8;
    let ca = color.alpha();

    let pixels = pm.pixels_mut();
    for (gx, gy, metrics, bitmap) in glyphs {
        let oy = gy - min_y;
        for row in 0..metrics.height {
            let py = oy + row as i32;
            if py < 0 || py >= h as i32 {
                continue;
            }
            for col in 0..metrics.width {
                let px_i = gx + col as i32;
                if px_i < 0 || px_i >= w as i32 {
                    continue;
                }
                let cov = bitmap[row * metrics.width + col] as f32 / 255.0;
                if cov <= 0.001 {
                    continue;
                }
                let idx = py as usize * w as usize + px_i as usize;
                let a = (cov * ca).clamp(0.0, 1.0);
                let dst = pixels[idx];
                let inv = 1.0 - a;
                let sr = (cr as f32 * a).round() as u8;
                let sg = (cg as f32 * a).round() as u8;
                let sb = (cb as f32 * a).round() as u8;
                let sa = (a * 255.0).round() as u8;
                let nr = sr.saturating_add((dst.red() as f32 * inv).round() as u8);
                let ng = sg.saturating_add((dst.green() as f32 * inv).round() as u8);
                let nb = sb.saturating_add((dst.blue() as f32 * inv).round() as u8);
                let na = sa.saturating_add((dst.alpha() as f32 * inv).round() as u8);
                if let Some(p) = tiny_skia::PremultipliedColorU8::from_rgba(nr, ng, nb, na) {
                    pixels[idx] = p;
                }
            }
        }
    }

    let baseline_in_pm = (ascent.round() as i32 - min_y) as f32 / scale;
    Some((pm, baseline_in_pm))
}

pub fn draw_text_baseline(
    dst: &mut Pixmap,
    transform: Transform,
    clip: Option<&Mask>,
    style: FontStyle,
    px: f32,
    text: &str,
    x: f32,
    baseline_y: f32,
    color: Color,
) {
    let Some((pm, baseline_off)) = render_text_pixmap(style, px, text, color) else {
        return;
    };
    let xf = transform
        .pre_translate(x, baseline_y - baseline_off)
        .pre_scale(0.5, 0.5);
    let paint = PixmapPaint {
        quality: tiny_skia::FilterQuality::Bilinear,
        ..Default::default()
    };
    dst.draw_pixmap(0, 0, pm.as_ref(), &paint, xf, clip);
}

pub fn draw_text_centered(
    dst: &mut Pixmap,
    transform: Transform,
    clip: Option<&Mask>,
    style: FontStyle,
    px: f32,
    text: &str,
    rx: f32,
    ry: f32,
    rw: f32,
    rh: f32,
    color: Color,
) {
    let Some((pm, _)) = render_text_pixmap(style, px, text, color) else {
        return;
    };
    let lw = pm.width() as f32 * 0.5;
    let lh = pm.height() as f32 * 0.5;
    let tx = rx + (rw - lw) * 0.5;
    let ty = ry + (rh - lh) * 0.5;
    let xf = transform.pre_translate(tx, ty).pre_scale(0.5, 0.5);
    let paint = PixmapPaint {
        quality: tiny_skia::FilterQuality::Bilinear,
        ..Default::default()
    };
    dst.draw_pixmap(0, 0, pm.as_ref(), &paint, xf, clip);
}
