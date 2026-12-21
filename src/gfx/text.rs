use fontdue::{Font, FontSettings};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock};
use tiny_skia::{Color, IntSize, Mask, Pixmap, PixmapPaint, Transform};
use unicode_segmentation::UnicodeSegmentation;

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

// fontdue rasterizes outlines (including the monochrome outlines of Segoe UI
// Emoji), but doesn't apply OpenType substitutions itself. Index only the
// ligatures whose first character is directly addressable in this font.
struct EmojiFont {
    font: Font,
    ligatures: HashMap<Vec<u16>, u16>,
    bytes: Vec<u8>,
    colors: Mutex<HashMap<(u16, u32, bool), Option<Arc<Pixmap>>>>,
}

// Segoe UI Emoji ships flat COLR v0 layers alongside its newer v1 gradients.
// Select the backward-compatible layers in our private buffer. The installed
// font stays untouched. A v1-only glyph falls back to its ordinary outline.
fn select_flat_palette(bytes: &mut [u8]) {
    let Ok(face) = ttf_parser::RawFace::parse(bytes, 0) else {
        return;
    };
    let tag = ttf_parser::Tag::from_bytes(b"COLR");
    let Some(table) = face.table_records.into_iter().find(|r| r.tag == tag) else {
        return;
    };
    if face
        .table(tag)
        .is_some_and(|data| data.starts_with(&[0, 1]))
    {
        bytes[table.offset as usize + 1] = 0;
    }
}

#[derive(Default)]
struct Outline(tiny_skia::PathBuilder);

impl ttf_parser::OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.quad_to(x1, y1, x, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.cubic_to(x1, y1, x2, y2, x, y);
    }
    fn close(&mut self) {
        self.0.close();
    }
}

#[derive(Default)]
struct Layers {
    current: Option<ttf_parser::GlyphId>,
    paints: Vec<(ttf_parser::GlyphId, ttf_parser::RgbaColor)>,
}

// Only called with a simple COLR table, which emits outline/solid paint pairs.
impl ttf_parser::colr::Painter<'_> for Layers {
    fn outline_glyph(&mut self, id: ttf_parser::GlyphId) {
        self.current = Some(id);
    }
    fn paint(&mut self, paint: ttf_parser::colr::Paint<'_>) {
        if let (Some(id), ttf_parser::colr::Paint::Solid(color)) = (self.current.take(), paint) {
            self.paints.push((id, color));
        }
    }
    fn push_clip(&mut self) {}
    fn push_clip_box(&mut self, _: ttf_parser::colr::ClipBox) {}
    fn pop_clip(&mut self) {}
    fn push_layer(&mut self, _: ttf_parser::colr::CompositeMode) {}
    fn pop_layer(&mut self) {}
    fn push_transform(&mut self, _: ttf_parser::Transform) {}
    fn pop_transform(&mut self) {}
}

impl EmojiFont {
    fn render_color(&self, id: u16, px: f32, light_text: bool) -> Option<Pixmap> {
        let face = ttf_parser::Face::parse(&self.bytes, 0).ok()?;
        if !face.tables().colr?.is_simple() {
            return None;
        }
        let glyph = ttf_parser::GlyphId(id);
        let mut layers = Layers::default();
        face.paint_color_glyph(
            glyph,
            0,
            ttf_parser::RgbaColor::new(0, 0, 0, 255),
            &mut layers,
        )?;
        let scale = px / face.units_per_em() as f32;
        let w = (face.glyph_hor_advance(glyph)? as f32 * scale).ceil() as u32;
        let mut pm = Pixmap::new(w, (px * 1.5).ceil() as u32)?;
        let xf = Transform::from_row(scale, 0.0, 0.0, -scale, 0.0, px.round());
        let mut paint = tiny_skia::Paint::default();
        for (layer, color) in layers.paints {
            let mut outline = Outline::default();
            face.outline_glyph(layer, &mut outline)?;
            paint.set_color_rgba8(color.red, color.green, color.blue, color.alpha);
            pm.fill_path(
                &outline.0.finish()?,
                &paint,
                tiny_skia::FillRule::Winding,
                xf,
                None,
            );
        }
        // Dark ink like the paw print can disappear on a dark card. Lift
        // almost entirely dark motifs only, preserving outlines in other art.
        let mut coverage = 0u32;
        let mut bright = 0;
        for p in pm.pixels() {
            let a = p.alpha() as u32;
            coverage += a;
            if 3 * p.red() as u32 + 6 * p.green() as u32 + p.blue() as u32 > 5 * a {
                bright += a;
            }
        }
        if light_text && bright * 10 < coverage {
            for p in pm.pixels_mut() {
                let a = p.alpha();
                let lift = |v: u8| v.saturating_add(a / 4).min(a);
                *p = tiny_skia::PremultipliedColorU8::from_rgba(
                    lift(p.red()),
                    lift(p.green()),
                    lift(p.blue()),
                    a,
                )?;
            }
        }
        (coverage > 0).then_some(pm)
    }

    fn color(&self, id: u16, px: f32, light_text: bool) -> Option<Arc<Pixmap>> {
        if px > 128.0 {
            return None;
        }
        let mut cache = self.colors.lock().ok()?;
        let key = (id, px.to_bits(), light_text);
        if let Some(cached) = cache.get(&key) {
            return cached.clone();
        }
        if cache.len() >= 96 {
            cache.clear();
        }
        let result = self.render_color(id, px, light_text).map(Arc::new);
        cache.insert(key, result.clone());
        result
    }
}

fn emoji_font() -> Option<&'static EmojiFont> {
    static EMOJI: OnceLock<Option<EmojiFont>> = OnceLock::new();
    EMOJI
        .get_or_init(|| {
            let mut bytes = std::fs::read(r"C:\Windows\Fonts\seguiemj.ttf").ok()?;
            select_flat_palette(&mut bytes);
            let font = Font::from_bytes(bytes.as_slice(), FontSettings::default()).ok()?;
            let mut ligatures = HashMap::new();
            let face = ttf_parser::Face::parse(&bytes, 0).ok()?;
            if let Some(gsub) = face.tables().gsub {
                use ttf_parser::gsub::SubstitutionSubtable;
                for lookup in gsub.lookups {
                    for sub in lookup.subtables.into_iter::<SubstitutionSubtable>() {
                        let SubstitutionSubtable::Ligature(table) = sub else {
                            continue;
                        };
                        for id in font.chars().values() {
                            let Some(i) = table.coverage.get(ttf_parser::GlyphId(id.get())) else {
                                continue;
                            };
                            let Some(set) = table.ligature_sets.get(i) else {
                                continue;
                            };
                            for lig in set {
                                let mut ids = vec![id.get()];
                                ids.extend(lig.components.into_iter().map(|g| g.0));
                                ligatures.entry(ids).or_insert(lig.glyph.0);
                            }
                        }
                    }
                }
            }
            Some(EmojiFont {
                font,
                ligatures,
                bytes,
                colors: Mutex::default(),
            })
        })
        .as_ref()
}

fn symbol_font() -> Option<&'static Font> {
    static SYMBOL: OnceLock<Option<Font>> = OnceLock::new();
    SYMBOL
        .get_or_init(|| load_font_bytes(&[r"C:\Windows\Fonts\seguisym.ttf"]))
        .as_ref()
}

pub(crate) fn is_selector(ch: char) -> bool {
    matches!(ch, '\u{fe00}'..='\u{fe0f}' | '\u{e0100}'..='\u{e01ef}')
}

pub(crate) fn is_modifier(ch: char) -> bool {
    matches!(ch, '\u{200d}' | '\u{20e3}' | '\u{1f3fb}'..='\u{1f3ff}' | '\u{e0020}'..='\u{e007f}')
}

// Measurement, wrapping and drawing must choose the very same glyph indices.
fn cluster_glyphs(
    primary: &Font,
    cluster: &str,
    emoji: fn() -> Option<&'static EmojiFont>,
    mut emit: impl FnMut(&Font, u16),
) {
    let joined = cluster.chars().any(is_modifier);
    if let Some(em) = joined.then(emoji).flatten() {
        let ids: Vec<_> = cluster
            .chars()
            .filter(|&c| !is_selector(c))
            .map(|c| em.font.lookup_glyph_index(c))
            .collect();
        if let Some(&id) = em.ligatures.get(&ids) {
            emit(&em.font, id);
            return;
        }
    }
    for ch in cluster.chars() {
        if is_selector(ch) || is_modifier(ch) || matches!(ch, '\u{200b}' | '\u{200c}' | '\u{feff}')
        {
            continue;
        }
        if let '\u{1f1e6}'..='\u{1f1ff}' = ch {
            // Windows doesn't provide country flags. Show their two-letter code.
            let letter = (b'A' + (ch as u32 - 0x1f1e6) as u8) as char;
            emit(primary, primary.lookup_glyph_index(letter));
        } else if let Some(font) = Some(primary)
            .filter(|f| f.has_glyph(ch))
            .or_else(|| emoji().map(|em| &em.font).filter(|f| f.has_glyph(ch)))
            .or_else(|| symbol_font().filter(|f| f.has_glyph(ch)))
        {
            emit(font, font.lookup_glyph_index(ch));
        } else {
            let fallback = if ch == '❄' { '*' } else { '?' };
            emit(
                &fonts().regular,
                fonts().regular.lookup_glyph_index(fallback),
            );
        }
        // Older fonts may lack a joined emoji. Keep its base, e.g. 🐈 for 🐈‍⬛.
        if joined {
            break;
        }
    }
}

fn cluster_width(font: &Font, px: f32, cluster: &str) -> f32 {
    let mut width = 0.0;
    cluster_glyphs(font, cluster, emoji_font, |face, id| {
        width += face.metrics_indexed(id, px).advance_width;
    });
    width
}

pub fn measure_text(style: FontStyle, px: f32, text: &str) -> (f32, f32) {
    let font = fonts().font(style);
    let line_metrics = font.horizontal_line_metrics(px);
    let height = line_metrics
        .map(|m| m.ascent - m.descent)
        .unwrap_or(px * 1.25);
    let width = text
        .graphemes(true)
        .map(|g| cluster_width(font, px, g))
        .sum();
    (width, height)
}

// Keep source offsets for the typewriter. Soft breaks in long words and runs
// of emoji don't consume an extra character, unlike a space or newline.
pub(crate) fn wrap_ranges(
    style: FontStyle,
    px: f32,
    text: &str,
    max_width: f32,
) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let font = fonts().font(style);
    let (mut start, mut word) = (0, 0);
    let (mut width, mut word_width) = (0.0, 0.0);
    for (i, cluster) in text.grapheme_indices(true) {
        let end = i + cluster.len();
        if matches!(cluster, "\n" | "\r\n") {
            lines.push(start..i);
            start = end;
            word = end;
            width = 0.0;
            word_width = 0.0;
            continue;
        }
        let advance = cluster_width(font, px, cluster);
        if cluster.trim().is_empty() {
            if start == i {
                start = end;
            } else {
                width += advance;
            }
            word = end;
            word_width = 0.0;
            continue;
        }
        if width + advance > max_width && word > start {
            lines.push(start..word);
            start = word;
            width = word_width;
        }
        if width + advance > max_width && i > start {
            lines.push(start..i);
            start = i;
            word = i;
            width = 0.0;
            word_width = 0.0;
        }
        width += advance;
        word_width += advance;
    }
    lines.push(start..text.len());
    lines
}

pub fn wrap_text(style: FontStyle, px: f32, text: &str, max_width: f32) -> Vec<String> {
    wrap_ranges(style, px, text, max_width)
        .into_iter()
        .map(|range| text[range].trim_end().to_owned())
        .collect()
}

fn render_text_pixmap(
    style: FontStyle,
    px: f32,
    text: &str,
    color: Color,
) -> Option<(Pixmap, f32)> {
    if text.is_empty() || color.alpha() <= 0.001 {
        return None;
    }
    let font = fonts().font(style);
    let scale = 2.0f32; // 2x supersampling for crisp subpixel transform rendering
    let spx = (px * scale).max(6.0);
    let lm = font.horizontal_line_metrics(spx);
    let ascent = lm.map(|m| m.ascent).unwrap_or(spx * 0.8);
    let descent = lm.map(|m| m.descent).unwrap_or(-spx * 0.2);

    let mut bitmaps = Vec::new();
    let mut colored = Vec::new();
    let mut cursor_x = 0.0f32;
    let mut min_y = 0i32;
    let mut max_y = (ascent - descent).ceil() as i32;
    for cluster in text.graphemes(true) {
        cluster_glyphs(font, cluster, emoji_font, |face, id| {
            if !std::ptr::eq(font, face) && !cluster.contains('\u{fe0e}') {
                if let Some(pm) = emoji_font()
                    .filter(|e| std::ptr::eq(&e.font, face))
                    .and_then(|e| e.color(id, spx, color.green() > 0.55))
                {
                    colored.push((cursor_x.round() as i32, pm));
                    cursor_x += face.metrics_indexed(id, spx).advance_width;
                    return;
                }
            }
            let (metrics, bitmap) = face.rasterize_indexed(id, spx);
            let gx = cursor_x.round() as i32 + metrics.xmin;
            let gy = ascent.round() as i32 - metrics.height as i32 - metrics.ymin;
            min_y = min_y.min(gy);
            max_y = max_y.max(gy + metrics.height as i32);
            cursor_x += metrics.advance_width;
            bitmaps.push((gx, gy, metrics, bitmap));
        });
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
    for (gx, gy, metrics, bitmap) in bitmaps {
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

    let paint = PixmapPaint {
        opacity: ca,
        ..Default::default()
    };
    let top = ascent.round() as i32 - min_y - spx.round() as i32;
    for (x, emoji) in colored {
        pm.draw_pixmap(
            x,
            top,
            emoji.as_ref().as_ref(),
            &paint,
            Transform::identity(),
            None,
        );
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

/// Every emoji cluster the game's own sources can show, for glyph coverage tests.
#[cfg(all(test, windows))]
pub(crate) fn source_emoji() -> std::collections::BTreeSet<String> {
    fn walk(dir: &std::path::Path, out: &mut std::collections::BTreeSet<String>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let src = std::fs::read_to_string(&path).unwrap();
                out.extend(
                    src.graphemes(true)
                        .filter(|g| {
                            g.contains('\u{fe0f}')
                                || matches!(g.chars().next(), Some('\u{2190}'..='\u{2bff}' | '\u{1f000}'..='\u{1faff}'))
                        })
                        .map(str::to_owned),
                );
            }
        }
    }
    let mut out = Default::default();
    walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut out);
    out
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn snowball_hint_and_pet_emoji_use_real_outlines() {
        let primary = &fonts().regular;
        for cluster in ["❄️", "🐱", "🐈‍⬛", "🐾", "⛄", "👍🏽", "👩‍💻"] {
            let mut count = 0;
            cluster_glyphs(primary, cluster, emoji_font, |face, id| {
                assert_ne!(id, 0, "{cluster}");
                let (_, bitmap) = face.rasterize_indexed(id, 28.0);
                assert!(bitmap.iter().any(|&v| v > 0), "{cluster}");
                count += 1;
            });
            assert_eq!(count, 1, "{cluster}");
        }
        let draw = |s| {
            render_text_pixmap(FontStyle::Regular, 14.0, s, Color::WHITE)
                .unwrap()
                .0
        };
        let snow = draw("❄️");
        assert_eq!(snow.data(), draw("❄").data());
        assert_ne!(snow.data(), draw("?").data());
        assert_eq!(
            measure_text(FontStyle::Regular, 14.0, "\u{fe0f}\u{200d}").0,
            0.0
        );
    }

    #[test]
    fn color_layers_are_cached_and_respect_text_opacity() {
        let Some(em) = emoji_font() else { return };
        let id = em.font.lookup_glyph_index('🐱');
        let face = ttf_parser::Face::parse(&em.bytes, 0).unwrap();
        if !face.is_color_glyph(ttf_parser::GlyphId(id)) {
            return;
        }
        let cached = em.color(id, 28.0, true).unwrap();
        assert!(Arc::ptr_eq(&cached, &em.color(id, 28.0, true).unwrap()));
        let text = render_text_pixmap(
            FontStyle::Regular,
            14.0,
            "🐱",
            Color::from_rgba8(255, 255, 255, 128),
        )
        .unwrap()
        .0;
        assert!(text.pixels().iter().any(|p| p.red() != p.blue()));
        assert!(text.pixels().iter().all(|p| p.alpha() <= 129));
    }

    #[test]
    fn symbol_fallback_without_emoji_font() {
        let mut ids = Vec::new();
        cluster_glyphs(&fonts().regular, "❄️", || None, |_, id| ids.push(id));
        assert_eq!(ids.len(), 1);
        assert_ne!(ids[0], 0);
        if let Some(font) = symbol_font().filter(|f| f.has_glyph('❄')) {
            assert_eq!(ids[0], font.lookup_glyph_index('❄'));
        }
    }

    #[test]
    fn wrap_preserves_whole_graphemes_and_word_breaks() {
        let style = FontStyle::Regular;
        assert_eq!(wrap_text(style, 14.0, "❄️🐈‍⬛👍🏽", 1.0), ["❄️", "🐈‍⬛", "👍🏽"]);
        let text =
            "❄️ Ball erst 24%, Maus gedrückt halten und länger über verschneite Kanten rollen!";
        let lines = wrap_text(style, 14.0, text, 266.0);
        assert_eq!(lines.join(" "), text);
        assert!(lines
            .iter()
            .all(|line| measure_text(style, 14.0, line).0 <= 266.0));
    }

    #[test]
    fn every_source_emoji_has_a_real_glyph() {
        let primary = &fonts().regular;
        let fallback = ['?', '*'].map(|c| primary.lookup_glyph_index(c));
        let all = source_emoji();
        assert!(all.len() > 100, "{}", all.len());
        let missing: Vec<_> = all
            .iter()
            .filter(|cluster| {
                let mut bad = false;
                cluster_glyphs(primary, cluster, emoji_font, |face, id| {
                    bad |= id == 0
                        || (std::ptr::eq(face, primary) && fallback.contains(&id))
                        || face.rasterize_indexed(id, 28.0).1.iter().all(|&v| v == 0);
                });
                bad
            })
            .collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
}
