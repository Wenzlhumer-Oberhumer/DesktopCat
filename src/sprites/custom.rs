//! Character editor (#26): one user-made character ("custom") built on the bunny or fox
//! body with free colors. Shareable as a short code: `DCAT1:fox:#2D1808,#E65100,#FFFDF8,#21140E,#D97706`.

use std::sync::RwLock;

#[derive(Debug, Clone, PartialEq)]
pub struct CustomChar {
    pub base: String,        // "fox" | "bunny"
    pub colors: Vec<String>, // fox: outline, fur, belly, dark, accent; bunny: outline, fur, inner ear
}

impl Default for CustomChar {
    fn default() -> Self {
        Self::preset("fox")
    }
}

impl CustomChar {
    pub fn preset(base: &str) -> Self {
        let colors: &[&str] = if base == "bunny" {
            &["#403028", "#C9B6F2", "#FFA8BA"]
        } else {
            &["#2D1808", "#7FB8E6", "#FFFDF8", "#21140E", "#E879A8"]
        };
        Self { base: if base == "bunny" { "bunny" } else { "fox" }.into(), colors: colors.iter().map(|s| s.to_string()).collect() }
    }

    pub fn labels(&self) -> &'static [(&'static str, &'static str)] {
        if self.base == "bunny" {
            &[("Umriss", "Outline"), ("Fell", "Fur"), ("Ohren innen", "Inner ears")]
        } else {
            &[("Umriss", "Outline"), ("Fell", "Fur"), ("Bauch", "Belly"), ("Dunkel", "Dark"), ("Akzent", "Accent")]
        }
    }

    pub fn to_code(&self) -> String {
        format!("DCAT1:{}:{}", self.base, self.colors.join(","))
    }

    /// Parses a share code; rejects anything that isn't exactly the expected hex colors.
    pub fn from_code(code: &str) -> Option<Self> {
        let mut p = code.trim().splitn(3, ':');
        if p.next()? != "DCAT1" {
            return None;
        }
        let base = p.next()?;
        let want = match base {
            "fox" => 5,
            "bunny" => 3,
            _ => return None,
        };
        let colors: Vec<String> = p.next()?.split(',').map(|c| c.trim().to_uppercase()).collect();
        let ok = colors.len() == want
            && colors.iter().all(|c| c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|h| h.is_ascii_hexdigit()));
        ok.then(|| Self { base: base.into(), colors })
    }
}

static CURRENT: RwLock<Option<CustomChar>> = RwLock::new(None);

pub fn set_current(c: CustomChar) {
    *CURRENT.write().unwrap() = Some(c);
}

pub fn current() -> CustomChar {
    CURRENT.read().unwrap().clone().unwrap_or_default()
}

pub fn load_from_cfg(cfg: &crate::config::Config) {
    if let Some(c) = CustomChar::from_code(&cfg.get_str("custom_char.code", "")) {
        set_current(c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn share_code_roundtrips_and_rejects_junk() {
        let c = CustomChar::preset("bunny");
        assert_eq!(CustomChar::from_code(&c.to_code()), Some(c));
        assert!(CustomChar::from_code("DCAT1:fox:#123456").is_none());
        assert!(CustomChar::from_code("DCAT1:dragon:#123456,#123456,#123456").is_none());
        assert!(CustomChar::from_code("DCAT1:bunny:#12345Z,#123456,#123456").is_none());
    }
}
