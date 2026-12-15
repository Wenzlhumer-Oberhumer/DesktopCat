//! Design tokens (#11): the single source for colors shared by the egui dialogs
//! and the tiny-skia desktop cards/bubbles, so both worlds look like one app.

pub type Rgb = (u8, u8, u8);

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
