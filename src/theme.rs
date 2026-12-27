//! Design tokens (#11): the single source for colors shared by the egui dialogs
//! and the tiny-skia desktop cards/bubbles, so both worlds look like one app.
//!
//! "Gemütlich-Premium" (WP12): a dark and a light palette plus an accent token. The active
//! palette lives in two atomics (dark flag + accent rgb), so any thread can read it per call
//! without locks. `sync(cfg)` resolves cfg `ui.theme` / `ui.accent` (and the Windows defaults)
//! into those atomics. Before the first sync: system light/dark with the classic pink accent.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;

pub type Rgb = (u8, u8, u8);

// Classic dark tokens, still used directly by the floating desktop cards/bubbles.
pub const BG: Rgb = (33, 35, 42);
pub const PANEL: Rgb = (45, 48, 57);
pub const ACCENT: Rgb = (255, 143, 177);
pub const TEXT: Rgb = (242, 244, 248);
pub const MUTED: Rgb = (168, 174, 190);
pub const OK: Rgb = (110, 224, 160);
pub const WARN: Rgb = (255, 196, 107);
pub const ERR: Rgb = (255, 120, 130);
pub const BORDER: Rgb = (82, 86, 98);
pub const INPUT: Rgb = (26, 28, 32);

/// Corner radius used by cards, buttons and dialogs alike.
pub const RADIUS: f32 = 14.0;

/// Text drawn on accent fills (dialogs hardcode this dark ink on accent buttons/pills).
pub const ON_ACCENT: Rgb = (24, 24, 30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub dark: bool,
    pub bg: Rgb,
    pub panel: Rgb,
    pub hover: Rgb,
    pub accent: Rgb,
    pub text: Rgb,
    pub muted: Rgb,
    pub ok: Rgb,
    pub warn: Rgb,
    pub err: Rgb,
    pub border: Rgb,
    pub input: Rgb,
}

pub const DARK: Palette = Palette {
    dark: true,
    bg: BG,
    panel: PANEL,
    hover: (58, 62, 74),
    accent: ACCENT,
    text: TEXT,
    muted: MUTED,
    ok: OK,
    warn: WARN,
    err: ERR,
    border: BORDER,
    input: INPUT,
};

/// Warm cream "paper" look; status colours are deeper so they read on the light panel.
pub const LIGHT: Palette = Palette {
    dark: false,
    bg: (247, 241, 235),
    panel: (255, 252, 248),
    hover: (241, 232, 224),
    accent: ACCENT,
    text: (52, 42, 46),
    muted: (110, 98, 102),
    ok: (30, 125, 78),
    warn: (158, 92, 0),
    err: (190, 46, 62),
    border: (226, 214, 206),
    input: (243, 237, 231),
};

pub const PRESETS: &[(&str, &str, Rgb)] = &[
    ("Rose", "Rose", ACCENT),
    ("Pfirsich", "Peach", (255, 170, 130)),
    ("Lavendel", "Lavender", (182, 152, 240)),
    ("Minze", "Mint", (110, 210, 170)),
    ("Himmel", "Sky", (120, 180, 250)),
    ("Honig", "Honey", (245, 190, 80)),
];

// ---- colour maths (WCAG 2.x) ----

fn lin(c: u8) -> f64 {
    let c = c as f64 / 255.0;
    if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

pub fn luminance((r, g, b): Rgb) -> f64 {
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

/// Nudge `fg` toward white or black (whichever moves away from `bg`) until it reaches `min` contrast.
pub fn ensure_contrast(fg: Rgb, bg: Rgb, min: f64) -> Rgb {
    let toward = if luminance(bg) > 0.4 { (0, 0, 0) } else { (255, 255, 255) };
    let mut c = fg;
    for _ in 0..25 {
        if contrast(c, bg) >= min {
            break;
        }
        c = mix(c, toward, 0.08);
    }
    c
}

/// The accent serves two roles: a fill under dark ink (needs 4.5:1 against `ON_ACCENT`) and, on the
/// light theme, a heading/label colour on the panel (needs 3:1, WCAG large/bold text).
/// ponytail: one accent for both roles keeps every dialog's hardcoded dark-on-accent ink legible;
/// accent-as-text is only held to 3:1, so it is meant for bold/large text.
pub fn fit_accent(accent: Rgb, p: &Palette) -> Rgb {
    let ok = |c: Rgb| contrast(c, ON_ACCENT) >= 4.5 && (p.dark || contrast(c, p.panel) >= 3.0);
    let mut c = accent;
    for _ in 0..60 {
        if ok(c) {
            return c;
        }
        // too dark for the ink → lighten; otherwise too light for the light panel → darken
        c = if contrast(c, ON_ACCENT) < 4.5 { mix(c, (255, 255, 255), 0.04) } else { mix(c, (0, 0, 0), 0.04) };
    }
    c
}

impl Palette {
    pub fn resolve(dark: bool, accent: Rgb) -> Palette {
        let mut p = if dark { DARK } else { LIGHT };
        p.accent = fit_accent(accent, &p);
        p
    }

    /// Good, careful and bad as blue, yellow and wine red: apart in hue *and* brightness for
    /// red-green and blue-yellow colour blindness (`states_stay_apart_for_every_eye`).
    pub fn colorblind(self) -> Palette {
        let (ok, warn, err) = if self.dark {
            ((96, 172, 255), (255, 226, 92), (255, 122, 150))
        } else {
            ((0, 84, 190), (132, 88, 0), (128, 0, 48))
        };
        Palette { ok, warn, err, ..self }
    }
}

/// "#rrggbb" / "rrggbb" or a preset name (German or English, any case). "windows" is handled by `sync`.
pub fn parse_accent(s: &str) -> Option<Rgb> {
    let s = s.trim();
    if let Some((_, _, c)) = PRESETS.iter().find(|(de, en, _)| de.eq_ignore_ascii_case(s) || en.eq_ignore_ascii_case(s)) {
        return Some(*c);
    }
    let hex = s.strip_prefix('#').unwrap_or(s);
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some((byte(0)?, byte(2)?, byte(4)?))
}

pub fn to_hex((r, g, b): Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// DWM `AccentColor` is stored as 0xAABBGGRR.
pub fn abgr_to_rgb(v: u32) -> Rgb {
    (v as u8, (v >> 8) as u8, (v >> 16) as u8)
}

// ---- active state ----

static DARK_MODE: AtomicBool = AtomicBool::new(true);
static ACCENT_RGB: AtomicU32 = AtomicU32::new(pack(ACCENT));
static REDUCED: AtomicBool = AtomicBool::new(false);
static COLORBLIND: AtomicBool = AtomicBool::new(false);
/// Text size in percent (cfg `ui.scale`), for the cards and bubbles on the desktop.
static TEXT_PCT: AtomicU32 = AtomicU32::new(100);
static GENERATION: AtomicU32 = AtomicU32::new(0);
/// Last registry poll (unix ms) — Windows theme/accent/animation settings are re-read at most every ~1 s.
static LAST_POLL: AtomicU64 = AtomicU64::new(0);
static PREFS: Mutex<(String, String, bool)> = Mutex::new((String::new(), String::new(), false));

const fn pack((r, g, b): Rgb) -> u32 {
    (r as u32) << 16 | (g as u32) << 8 | b as u32
}

/// The active palette (cheap: two atomic loads; the accent is stored already fitted).
pub fn palette() -> Palette {
    let a = ACCENT_RGB.load(Ordering::Relaxed);
    let mut p = if DARK_MODE.load(Ordering::Relaxed) { DARK } else { LIGHT };
    p.accent = ((a >> 16) as u8, (a >> 8) as u8, a as u8);
    if COLORBLIND.load(Ordering::Relaxed) { p.colorblind() } else { p }
}

/// How large the player wants to read, 0.9 to 2.0.
pub fn text_scale() -> f32 {
    TEXT_PCT.load(Ordering::Relaxed) as f32 / 100.0
}

/// Bumped whenever the resolved palette or motion setting changes (dialogs re-style on change).
pub fn generation() -> u32 {
    GENERATION.load(Ordering::Relaxed)
}

/// The Windows accent colour (DWM `AccentColor`), if readable.
pub fn windows_accent() -> Option<Rgb> {
    sys::accent_color()
}

#[cfg(test)]
thread_local! {
    static REDUCED_FOR_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Keep headless accessibility tests isolated from concurrent animation tests.
#[cfg(test)]
pub(crate) fn force_reduced_motion() -> impl Drop {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            REDUCED_FOR_TEST.set(self.0);
        }
    }
    Restore(REDUCED_FOR_TEST.replace(true))
}

/// cfg `ui.reduced_motion` OR Windows "Show animations" (SPI_GETCLIENTAREAANIMATION) off.
pub fn reduced_motion() -> bool {
    #[cfg(test)]
    if REDUCED_FOR_TEST.get() {
        return true;
    }
    REDUCED.load(Ordering::Relaxed)
}

/// Read cfg `ui.theme` ("system"|"light"|"dark"), `ui.accent` ("windows"|"#rrggbb"|preset) and
/// `ui.reduced_motion`, then resolve. Returns true when something visible changed.
pub fn sync(cfg: &crate::config::Config) -> bool {
    let pct = (cfg.get_f64("ui.scale", 1.0) * 100.0).round().clamp(90.0, 200.0) as u32;
    let cb = cfg.get_bool("ui.colorblind", false);
    if (TEXT_PCT.swap(pct, Ordering::Relaxed) != pct) | (COLORBLIND.swap(cb, Ordering::Relaxed) != cb) {
        GENERATION.fetch_add(1, Ordering::Relaxed);
    }
    let prefs = (
        cfg.get_str("ui.theme", "system"),
        cfg.get_str("ui.accent", "Rose"),
        cfg.get_bool("ui.reduced_motion", false),
    );
    let changed_prefs = {
        let mut g = PREFS.lock().unwrap_or_else(|e| e.into_inner());
        let c = *g != prefs;
        *g = prefs;
        c
    };
    if changed_prefs {
        LAST_POLL.store(0, Ordering::Relaxed);
    }
    refresh_system()
}

/// Re-resolve with the last synced prefs, polling Windows at most once a second (no cfg needed:
/// the popup menu calls this). Returns true when something visible changed.
pub fn refresh_system() -> bool {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let last = LAST_POLL.load(Ordering::Relaxed);
    if last != 0 && now.saturating_sub(last) < 1000 {
        return false;
    }
    LAST_POLL.store(now.max(1), Ordering::Relaxed);
    let (theme, accent, reduced_cfg) = PREFS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let dark = match theme.as_str() {
        "light" => false,
        "dark" => true,
        _ => !sys::apps_use_light_theme().unwrap_or(false),
    };
    let accent = match accent.as_str() {
        "windows" => sys::accent_color().unwrap_or(ACCENT),
        s => parse_accent(s).unwrap_or(ACCENT),
    };
    let accent = Palette::resolve(dark, accent).accent;
    let reduced = reduced_cfg || !sys::animations_enabled();
    let changed = DARK_MODE.swap(dark, Ordering::Relaxed) != dark
        | (ACCENT_RGB.swap(pack(accent), Ordering::Relaxed) != pack(accent))
        | (REDUCED.swap(reduced, Ordering::Relaxed) != reduced);
    if changed {
        GENERATION.fetch_add(1, Ordering::Relaxed);
    }
    changed
}

#[cfg(target_os = "windows")]
mod sys {
    use super::Rgb;
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};

    fn dword(sub: windows::core::PCWSTR, name: windows::core::PCWSTR) -> Option<u32> {
        let mut v: u32 = 0;
        let mut size = 4u32;
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, sub, name, RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut _), Some(&mut size)) };
        r.is_ok().then_some(v)
    }

    pub fn apps_use_light_theme() -> Option<bool> {
        dword(w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), w!("AppsUseLightTheme")).map(|v| v != 0)
    }

    pub fn accent_color() -> Option<Rgb> {
        dword(w!(r"Software\Microsoft\Windows\DWM"), w!("AccentColor")).map(super::abgr_to_rgb)
    }

    pub fn animations_enabled() -> bool {
        let mut on = windows::Win32::Foundation::BOOL(1);
        let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
        ok.is_err() || on.as_bool()
    }
}

#[cfg(not(target_os = "windows"))]
mod sys {
    pub fn apps_use_light_theme() -> Option<bool> { None }
    pub fn accent_color() -> Option<super::Rgb> { None }
    pub fn animations_enabled() -> bool { true }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_accents() -> Vec<Rgb> {
        let mut v: Vec<Rgb> = PRESETS.iter().map(|p| p.2).collect();
        // typical Windows accents (dark blue, dark green, black-ish, near white, saturated red)
        v.extend([(0, 120, 215), (16, 124, 16), (20, 20, 20), (250, 250, 250), (232, 17, 35), (0, 99, 177)]);
        v
    }

    #[test]
    fn palettes_are_legible() {
        for p in [DARK, LIGHT, DARK.colorblind(), LIGHT.colorblind()] {
            assert!(contrast(p.muted, p.panel) >= 4.5, "muted on panel {:?}: {:.2}", p.dark, contrast(p.muted, p.panel));
            assert!(contrast(p.muted, p.bg) >= 4.5, "muted on bg {:?}", p.dark);
            assert!(contrast(p.text, p.panel) >= 7.0, "text on panel {:?}", p.dark);
            assert!(contrast(p.text, p.bg) >= 7.0, "text on bg {:?}", p.dark);
            for c in [p.ok, p.warn, p.err] {
                assert!(contrast(c, p.panel) >= 4.5, "status {c:?} on panel {:?}: {:.2}", p.dark, contrast(c, p.panel));
            }
        }
    }

    /// How a colour-blind eye sees it (Machado 2009, full strength).
    fn seen(c: Rgb, m: [[f64; 3]; 3]) -> [f64; 3] {
        let v = [lin(c.0), lin(c.1), lin(c.2)];
        m.map(|r| (r[0] * v[0] + r[1] * v[1] + r[2] * v[2]).clamp(0.0, 1.0).powf(1.0 / 2.4))
    }

    #[test]
    fn states_stay_apart_for_every_eye() {
        let eyes = [
            [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]], // protan
            [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]], // deutan
            [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]], // tritan
        ];
        let closest = |p: Palette| {
            let mut min = f64::MAX;
            for m in eyes {
                for (a, b) in [(p.ok, p.warn), (p.ok, p.err), (p.warn, p.err)] {
                    let (a, b) = (seen(a, m), seen(b, m));
                    min = min.min((0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt());
                }
            }
            min
        };
        for p in [DARK, LIGHT] {
            let (cb, normal) = (closest(p.colorblind()), closest(p));
            assert!(cb > 0.2 && cb > normal, "dark={}: {cb:.3} (normal {normal:.3})", p.dark);
        }
    }

    #[test]
    fn every_accent_fits_both_themes() {
        for a in all_accents() {
            for dark in [true, false] {
                let p = Palette::resolve(dark, a);
                assert!(contrast(p.accent, ON_ACCENT) >= 4.5, "{a:?} dark={dark}: ink {:.2}", contrast(p.accent, ON_ACCENT));
                assert!(contrast(p.accent, p.panel) >= 3.0, "{a:?} dark={dark}: on panel {:.2}", contrast(p.accent, p.panel));
            }
        }
        // the classic pink is untouched on dark
        assert_eq!(Palette::resolve(true, ACCENT).accent, ACCENT);
    }

    #[test]
    fn ensure_contrast_reaches_target() {
        assert!(contrast(ensure_contrast(LIGHT.ok, (30, 54, 42), 4.5), (30, 54, 42)) >= 4.5);
        assert!(contrast(ensure_contrast(DARK.ok, LIGHT.panel, 4.5), LIGHT.panel) >= 4.5);
    }

    #[test]
    fn accent_parsing() {
        assert_eq!(parse_accent("#ff8fb1"), Some(ACCENT));
        assert_eq!(parse_accent("FF8FB1"), Some(ACCENT));
        assert_eq!(parse_accent("minze"), Some((110, 210, 170)));
        assert_eq!(parse_accent("Lavender"), Some((182, 152, 240)));
        assert_eq!(parse_accent(" Honig "), Some((245, 190, 80)));
        assert_eq!(parse_accent("#12345"), None);
        assert_eq!(parse_accent("#gg0000"), None);
        assert_eq!(parse_accent("#ää00"), None);
        assert_eq!(parse_accent("windows"), None);
        assert_eq!(to_hex((1, 171, 255)), "#01abff");
        assert_eq!(parse_accent(&to_hex((1, 171, 255))), Some((1, 171, 255)));
    }

    #[test]
    fn dwm_accent_is_abgr() {
        // 0xFFD77800 = alpha FF, blue D7, green 78, red 00 → Windows default blue (0,120,215)
        assert_eq!(abgr_to_rgb(0xFFD7_7800), (0, 120, 215));
    }
}
