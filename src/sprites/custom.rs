//! Animal editor: the player's own animals. One of four bodies (never Kylie's), free colours, a
//! pattern and what it wears. The whole look lives in the character id
//! (`custom~cat~RRGGBB.….~stripes~RRGGBB~bow.beanie`), so every adopted pet, companion window and
//! portrait can look different. Plain `custom` is the older single character from the settings.
//! Share codes: `DCAT2:` + the same fields; `DCAT1:fox:#…,#…` from 6.x still works.

use crate::accessories::is_accessory_allowed;
use std::sync::RwLock;

pub const BASES: [(&str, &str, &str); 4] = [("cat", "🐱 Katze", "🐱 Cat"), ("dog", "🐶 Hund", "🐶 Dog"), ("fox", "🦊 Fuchs", "🦊 Fox"), ("bunny", "🐰 Hase", "🐰 Bunny")];
pub const PATTERNS: [(&str, &str, &str); 5] = [("none", "Ohne", "None"), ("stripes", "Streifen", "Stripes"), ("spots", "Tupfen", "Spots"), ("patch", "Flecken", "Patches"), ("hearts", "Herzen", "Hearts")];
pub const MAX_WORN: usize = 4;

#[derive(Debug, Clone, PartialEq)]
pub struct CustomChar {
    pub base: String,
    /// `#RRGGBB`, in the order of `labels`.
    pub colors: Vec<String>,
    pub pattern: String,
    pub pattern_color: String,
    pub worn: Vec<String>,
}

impl Default for CustomChar {
    fn default() -> Self {
        Self::preset("fox")
    }
}

/// The built-in body a custom id is drawn on; every other id is returned unchanged.
pub fn body_id(char_id: &str) -> &str {
    let current;
    let base = if char_id == "custom" {
        current = current_base();
        current
    } else if let Some(rest) = char_id.strip_prefix("custom~") {
        rest.split('~').next().unwrap_or("")
    } else {
        return char_id;
    };
    match base {
        "cat" => "cat_luna",
        "dog" => "dog_shiba",
        "bunny" => "animal_bunny",
        _ => "animal_fox",
    }
}

fn base_id(base: &str) -> &'static str {
    BASES.iter().find(|b| b.0 == base).map_or("fox", |b| b.0)
}

fn hex6(s: &str) -> Option<String> {
    let s = s.trim().trim_start_matches('#');
    (s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| format!("#{}", s.to_uppercase()))
}

impl CustomChar {
    pub fn preset(base: &str) -> Self {
        let base = base_id(base);
        let (colors, pattern_color): (&[&str], &str) = match base {
            "cat" => (&["#5A4636", "#F2D7B6", "#FFFDF8", "#4C9BE8", "#E879A8"], "#C98F5A"),
            "dog" => (&["#5B4334", "#C9A27C", "#FFF7EC", "#5AA9A0"], "#8A6244"),
            "bunny" => (&["#403028", "#C9B6F2", "#FFA8BA"], "#9C84D9"),
            _ => (&["#2D1808", "#7FB8E6", "#FFFDF8", "#21140E", "#E879A8"], "#4F86B8"),
        };
        Self { base: base.into(), colors: colors.iter().map(|s| s.to_string()).collect(), pattern: "none".into(), pattern_color: pattern_color.into(), worn: Vec::new() }
    }

    pub fn labels(&self) -> &'static [(&'static str, &'static str)] {
        match self.base.as_str() {
            "cat" => &[("Umriss", "Outline"), ("Fell", "Fur"), ("Bauch", "Belly"), ("Augen", "Eyes"), ("Halsband", "Collar")],
            "dog" => &[("Umriss", "Outline"), ("Fell", "Fur"), ("Bauch", "Belly"), ("Halstuch", "Bandana")],
            "bunny" => &[("Umriss", "Outline"), ("Fell", "Fur"), ("Ohren innen", "Inner ears")],
            _ => &[("Umriss", "Outline"), ("Fell", "Fur"), ("Bauch", "Belly"), ("Dunkel", "Dark"), ("Akzent", "Accent")],
        }
    }

    fn fields(&self, sep: char) -> String {
        let colors: Vec<&str> = self.colors.iter().map(|c| c.trim_start_matches('#')).collect();
        [self.base.as_str(), &colors.join("."), &self.pattern, self.pattern_color.trim_start_matches('#'), &self.worn.join(".")].join(&sep.to_string())
    }

    /// The character id of this look. No commas: companion lists are comma-separated.
    pub fn id(&self) -> String {
        format!("custom~{}", self.fields('~'))
    }

    pub fn to_code(&self) -> String {
        format!("DCAT2:{}", self.fields(':'))
    }

    /// Strict: anything unknown makes the whole look invalid (codes come from other people).
    fn from_fields(s: &str, sep: char) -> Option<Self> {
        let f: Vec<&str> = s.split(sep).collect();
        let [base, colors, pattern, pattern_color, worn] = f[..] else { return None };
        let base = BASES.iter().find(|b| b.0 == base)?.0;
        let pattern = PATTERNS.iter().find(|p| p.0 == pattern)?.0;
        let colors = colors.split('.').map(hex6).collect::<Option<Vec<_>>>()?;
        let worn: Vec<String> = worn.split('.').filter(|w| !w.is_empty()).map(str::to_string).collect();
        let out = Self { base: base.into(), colors, pattern: pattern.into(), pattern_color: hex6(pattern_color)?, worn };
        let body = body_id(&format!("custom~{base}")).to_string();
        (out.colors.len() == out.labels().len() && out.worn.len() <= MAX_WORN && out.worn.iter().all(|w| is_accessory_allowed(&body, w))).then_some(out)
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::from_fields(id.strip_prefix("custom~")?, '~')
    }

    pub fn from_code(code: &str) -> Option<Self> {
        let code = code.trim();
        if let Some(rest) = code.strip_prefix("DCAT2:") {
            return Self::from_fields(rest, ':');
        }
        let (base, colors) = code.strip_prefix("DCAT1:")?.split_once(':')?;
        if !matches!(base, "fox" | "bunny") {
            return None;
        }
        let colors = colors.split(',').map(hex6).collect::<Option<Vec<_>>>()?;
        let out = Self { colors, ..Self::preset(base) };
        (out.colors.len() == out.labels().len()).then_some(out)
    }
}

/// The look behind a custom id (`custom` = the one from the settings).
pub fn look(char_id: &str) -> CustomChar {
    if char_id == "custom" {
        return current();
    }
    // A saved pet keeps its body and colours even if a piece it wears is not allowed any more.
    CustomChar::from_id(char_id).or_else(|| CustomChar::from_id(&format!("{}~", char_id.rsplit_once('~')?.0))).unwrap_or_default()
}

/// Is this an id we can draw: one of the built-in animals or a valid own one?
pub fn known(char_id: &str) -> bool {
    crate::sprites::CHARACTERS.iter().any(|c| c.id == char_id) || CustomChar::from_id(char_id).is_some()
}

static CURRENT: RwLock<Option<CustomChar>> = RwLock::new(None);

pub fn set_current(c: CustomChar) {
    *CURRENT.write().unwrap() = Some(c);
}

pub fn current() -> CustomChar {
    CURRENT.read().unwrap().clone().unwrap_or_default()
}

fn current_base() -> &'static str {
    base_id(CURRENT.read().unwrap().as_ref().map_or("fox", |c| c.base.as_str()))
}

pub fn load_from_cfg(cfg: &crate::config::Config) {
    if let Some(c) = CustomChar::from_code(&cfg.get_str("custom_char.code", "")) {
        set_current(c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Canvas;
    use crate::sprites::{draw_character, Pose};

    fn draw(id: &str) -> tiny_skia::Pixmap {
        let mut pm = tiny_skia::Pixmap::new(208, 208).unwrap();
        let mut c = Canvas::new(&mut pm);
        c.translate(24.0, 24.0);
        draw_character(&mut c, &mut Pose::default(), id);
        drop(c);
        pm
    }

    #[test]
    fn codes_and_ids_roundtrip_and_reject_junk() {
        for (base, ..) in BASES {
            let c = CustomChar { pattern: "hearts".into(), worn: vec!["beanie".into(), "teacup".into()], ..CustomChar::preset(base) };
            assert_eq!(CustomChar::from_code(&c.to_code()), Some(c.clone()), "{base}");
            assert_eq!(CustomChar::from_id(&c.id()), Some(c.clone()));
            assert!(!c.id().contains(','));
            assert!(known(&c.id()));
        }
        // 6.x codes keep working.
        let old = CustomChar::from_code("DCAT1:bunny:#403028,#c9b6f2,#FFA8BA").unwrap();
        assert_eq!((old.base.as_str(), old.colors[1].as_str(), old.pattern.as_str()), ("bunny", "#C9B6F2", "none"));
        for bad in [
            "DCAT1:fox:#123456", "DCAT1:dragon:#123456,#123456,#123456", "DCAT1:bunny:#12345Z,#123456,#123456", "DCAT1:cat:#123456",
            "DCAT2:kylie:123456.123456.123456:none:123456:", "DCAT2:bunny:123456.123456.123456:glitter:123456:",
            "DCAT2:bunny:123456.123456.123456:none:123456:crown_of_doom", "DCAT2:dog:123456.123456.123456.123456:none:123456:tail_bow",
            "DCAT2:bunny:123456.123456.123456:none:123456", "DCAT2:bunny:123456.123456.12345é:none:123456:", "",
        ] {
            assert!(CustomChar::from_code(bad).is_none(), "{bad}");
        }
        let dog = CustomChar { worn: vec!["bow".into()], ..CustomChar::preset("dog") };
        assert_eq!((known(&dog.id()), look(&dog.id())), (false, CustomChar::preset("dog")), "a pet never turns into a fox");
        assert!(!known("custom~cat") && !known("cat_nobody") && known("cat_mochi"));
    }

    #[test]
    fn every_choice_is_visible_and_nobody_can_become_kylie() {
        let kylie = draw("cat_mochi");
        for (base, ..) in BASES {
            let plain = CustomChar::preset(base);
            let img = draw(&plain.id());
            assert_ne!(img.data(), kylie.data());
            for (pattern, ..) in &PATTERNS[1..] {
                assert_ne!(draw(&CustomChar { pattern: pattern.to_string(), ..plain.clone() }.id()).data(), img.data(), "{base} {pattern}");
            }
            for i in 0..plain.colors.len() {
                let mut c = plain.clone();
                c.colors[i] = "#12FF34".into();
                assert_ne!(draw(&c.id()).data(), img.data(), "{base} colour {i}");
            }
            assert_ne!(draw(&CustomChar { worn: vec!["beanie".into()], ..plain.clone() }.id()).data(), img.data(), "{base} beanie");
        }
    }
}
