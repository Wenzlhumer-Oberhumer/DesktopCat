//! Pictures of the village (8.0): the map, every place, the train ride, the festivals and
//! Kylie's dreams. Pure drawing from a clock and a little state, no rules in here.
//! The places stand on the desktop: the wallpaper is their sky, the season world brings the
//! weather, and Kylie is never painted into them because the real one walks around there.

use std::f32::consts::{PI, TAU};

use tiny_skia::{Color, Pixmap};

use crate::game::village::{self, REGULARS};
use crate::gfx::{Brush, Canvas, CurvePath, Pen, RectF};
use crate::season_world::ActiveTheme;
use crate::windows::furniture;
use crate::windows::furniture_art::{alpha, col, Art};
use crate::windows::house::{draw_fall, draw_heaven, draw_sky, ground_rgb, Fall, Sky};

pub const W: f32 = 720.0;
pub const H: f32 = 250.0;
/// Dreams are small.
pub const DW: f32 = 220.0;
pub const DH: f32 = 150.0;

/// Light, weather and clock of a picture.
#[derive(Clone)]
pub(crate) struct Air {
    pub t: f32,
    pub theme: ActiveTheme,
    pub fall: Fall,
    pub sky: Sky,
    pub worn: String,
    /// How far the picture goes on to the left and right of its 720 units, to fill the screen.
    pub ext: f32,
    /// The lighthouse has its lamp back (end of the story's second season).
    pub lit: bool,
}

impl Air {
    /// Left end and width of everything that reaches from edge to edge.
    fn span(&self) -> (f32, f32) {
        (-self.ext, W + 2.0 * self.ext)
    }
}

/// Where the places are on the map; same order as `PLACES`.
pub const PLACES: [(&str, (&str, &str), (f32, f32)); 9] = [
    ("post", ("Post", "Post"), (196.0, 128.0)),
    ("market", ("Markt", "Market"), (402.0, 198.0)),
    ("garden", ("Garten", "Garden"), (92.0, 200.0)),
    ("beach", ("Strand", "Beach"), (612.0, 208.0)),
    ("kitchen", ("Küche", "Kitchen"), (246.0, 198.0)),
    ("cafe", ("Café", "Café"), (330.0, 124.0)),
    ("station", ("Bahnhof", "Station"), (66.0, 126.0)),
    ("fair", ("Jahrmarkt", "Fair"), (478.0, 128.0)),
    ("band", ("Bandprobe", "Band"), (634.0, 130.0)),
];

/// Haze and far trees over the wallpaper down to `horizon`, land below.
fn land(c: &mut Canvas, air: &Air, horizon: f32) {
    let (x0, w) = air.span();
    haze(c, air, horizon + 12.0);
    for j in -2..=2 {
        let x = 340.0 + j as f32 * 246.0;
        let y = horizon - if j % 2 == 0 { 14.0 } else { 6.0 };
        c.draw_ellipse_center(x, y + 23.0, 174.0, 53.0, Some(&Brush::Solid(alpha(if air.sky.night() { 0x383960 } else { 0x749e99 }, 102))), None);
        if air.sky.night() {
            for dx in [0.0, 5.0, 18.0] {
                c.draw_ellipse_center(x + dx, y - 22.0, 1.6, 1.4, Some(&Brush::Solid(alpha(0xffdf96, 188))), None);
            }
        }
    }
    let ground = ground_rgb(air.theme);
    let (r, g, b) = ground;
    let night = air.sky.night();
    c.draw_ellipse_center(x0 + w * 0.5, horizon + 36.0, w * 0.7, 50.0, Some(&Brush::Solid(Color::from_rgba8(r, g, b, 255))), None);
    let crown = match air.theme {
        ActiveTheme::Winter | ActiveTheme::NewYear => 0xe2ecf6,
        ActiveTheme::Autumn | ActiveTheme::Halloween => 0xde803c,
        ActiveTheme::Spring => 0xf6bace,
        _ => 0x50a05a,
    };
    let mut a = Art::new(c);
    a.edge = None;
    for i in (x0 / 97.0) as i32 - 1..((x0 + w) / 97.0) as i32 + 1 {
        let (x, up) = (37.0 + i as f32 * 97.0 + ((i * 31) % 23) as f32, (i.rem_euclid(3)) as f32 * 5.0);
        let y = horizon + 4.0;
        a.rect(x - 2.5, y - 24.0 - up, 5.0, 24.0 + up, 1.0, 0x78543c);
        a.oval(x, y - 30.0 - up, 15.0, 14.0, crown);
        a.oval(x - 8.0, y - 23.0 - up, 10.0, 9.0, crown);
        a.oval(x + 8.0, y - 23.0 - up, 10.0, 9.0, crown);
    }
    let k = |v: u8, f: f32| (v as f32 * f) as u8;
    let near = Color::from_rgba8(k(r, 0.88), k(g, 0.9), k(b, 0.86), 255);
    c.draw_rect(
        RectF::new(x0, horizon, w, H - horizon),
        Some(&Brush::Linear { x0: 0.0, y0: horizon, x1: 0.0, y1: H, stops: vec![(0.0, Color::from_rgba8(r, g, b, 255)), (1.0, near)] }),
        None,
    );
    // Tufts, so wide land isn't empty.
    let mut a = Art::new(c);
    for i in 0..(w / 41.0) as i32 {
        let (x, y) = (x0 + i as f32 * 41.0 + ((i * 53) % 37) as f32, horizon + 16.0 + ((i * 71) % 100) as f32);
        if y < H - 8.0 {
            for d in [-3.0, 0.0, 3.0] {
                a.c.draw_line(x, y, x + d, y - 6.0, Pen::round(Color::from_rgba8(k(r, 0.72), k(g, 0.8), k(b, 0.7), 255), 1.4));
            }
        }
    }
    a = Art::new(a.c);
    if night {
        a.c.draw_rect(RectF::new(x0, horizon - 40.0, w, 100.0), Some(&Brush::Linear { x0: 0.0, y0: horizon - 40.0, x1: 0.0, y1: horizon + 60.0, stops: vec![(0.0, alpha(0x161c3e, 0)), (0.5, alpha(0x161c3e, 90)), (1.0, alpha(0x161c3e, 110))] }), None);
        a.c.draw_rect(RectF::new(x0, horizon + 60.0, w, H - horizon - 60.0), Some(&Brush::Solid(alpha(0x161c3e, 110))), None);
    }
}

/// The colour of this hour's sky, fading out into the wallpaper above.
fn haze(c: &mut Canvas, air: &Air, horizon: f32) {
    let (x0, w) = air.span();
    let (_, low) = air.sky.colors(matches!(air.fall, Fall::Rain | Fall::Snow));
    let tint = |a: u8| Color::from_rgba8(low.0, low.1, low.2, a);
    c.draw_rect(
        RectF::new(x0, 0.0, w, horizon),
        Some(&Brush::Linear { x0: 0.0, y0: 0.0, x1: 0.0, y1: horizon, stops: vec![(0.0, tint(0)), (0.35, tint(70)), (0.8, tint(210)), (1.0, tint(245))] }),
        None,
    );
}

/// An inside room: wall, floor, a beam on top and a baseboard.
fn inside(c: &mut Canvas, air: &Air, wall: u32, floor: u32) {
    let (x0, w) = air.span();
    let mut a = Art::new(c);
    a.edge = None;
    a.rect(x0, 0.0, w, H, 0.0, wall);
    for i in (x0 / 48.0).floor() as i32..((x0 + w) / 48.0).ceil() as i32 {
        a.c.draw_rect(RectF::new(i as f32 * 48.0, 0.0, 22.0, 178.0), Some(&Brush::Solid(alpha(0xffffff, 26))), None);
    }
    a.rect(x0, 178.0, w, 72.0, 0.0, floor);
    a.rect(x0, 172.0, w, 8.0, 0.0, 0xfff6e8);
    for y in [196.0, 214.0, 232.0] {
        a.line(x0, y, x0 + w, y, 1.0, 0x8a5a3c);
    }
    a.rect(x0, 0.0, w, 7.0, 0.0, 0x8a5a3c);
}

/// What a window shows: the real sky and weather.
fn view(air: &Air, w: f32, h: f32) -> Pixmap {
    let mut pm = Pixmap::new(w as u32 * 2, h as u32 * 2).expect("fixed size");
    let mut c = Canvas::new(&mut pm);
    c.scale(2.0, 2.0);
    draw_sky(&mut c, w, h, air.theme, air.fall, &air.sky, air.t);
    draw_fall(&mut c, w, h, air.fall, air.t);
    drop(c);
    pm
}

/// Someone standing on `floor` with the middle at `x`.
pub(crate) fn who(c: &mut Canvas, id: &str, worn: &str, x: f32, floor: f32, size: f32, t: f32) {
    thread_local! {
        /// The village crowd at eight pictures a second, however fast the scene runs.
        static CROWD: std::cell::RefCell<std::collections::HashMap<(String, u32), (i32, Pixmap)>> = Default::default();
    }
    let px = (size * c.transform.sx.abs().max(1.0)) as u32;
    let tick = (t * 8.0) as i32;
    CROWD.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() > 40 {
            m.clear();
        }
        let slot = m.entry((format!("{id}|{worn}|{}", (x * 0.1) as i32), px)).or_insert_with(|| (tick - 1, Pixmap::new(1, 1).expect("1x1")));
        if slot.0 != tick {
            *slot = (tick, crate::sprites::render_preview(px, id, worn, t));
        }
        // The feet are a little above the lower edge of the picture.
        c.draw_pixmap_at(&slot.1, x - size / 2.0, floor - size * 0.93, size, size, 1.0);
    });
}

fn kylie(c: &mut Canvas, air: &Air, x: f32, floor: f32, size: f32) {
    who(c, "cat_mochi", &air.worn, x, floor, size, air.t);
}

fn window(a: &mut Art, x: f32, y: f32, w: f32, h: f32, night: bool) {
    a.rect(x, y, w, h, 2.0, if night { 0xffdc8a } else { 0xbfe0f2 });
    if night {
        a.glow(x + w / 2.0, y + h / 2.0, w * 1.5, 0xffd070, 110);
    }
}

#[allow(clippy::too_many_arguments)]
fn cottage(a: &mut Art, x: f32, base: f32, w: f32, h: f32, wall: u32, roof: u32, night: bool, t: f32) {
    for i in 0..3 {
        let p = (t * 0.25 + i as f32 / 3.0 + x * 0.01).fract();
        a.c.draw_ellipse_center(x + w * 0.27 + (p * 6.0).sin() * 3.0, base - h - h * 0.42 - p * 26.0, 3.0 + p * 5.0, 3.0 + p * 4.0, Some(&Brush::Solid(alpha(0xffffff, (110.0 * (1.0 - p)) as u8))), None);
    }
    a.rect(x + w * 0.2, base - h * 1.42, w * 0.13, h * 0.4, 1.0, 0x9b593d);
    a.rect(x - w / 2.0, base - h, w, h, 2.0, wall);
    a.poly(&[(x - w * 0.6, base - h + 2.0), (x, base - h * 1.55), (x + w * 0.6, base - h + 2.0)], roof);
    a.rect(x - w * 0.12, base - h * 0.55, w * 0.24, h * 0.55, 4.0, 0x8a5a3c);
    window(a, x - w * 0.4, base - h * 0.72, w * 0.2, h * 0.34, night);
    window(a, x + w * 0.2, base - h * 0.72, w * 0.2, h * 0.34, night);
}

fn wheel(a: &mut Art, x: f32, y: f32, r: f32, t: f32, night: bool) {
    a.line(x, y, x - r * 0.6, y + r * 1.25, 4.0, 0x8d8a99);
    a.line(x, y, x + r * 0.6, y + r * 1.25, 4.0, 0x8d8a99);
    a.c.draw_ellipse_center(x, y, r, r, None, Some(Pen::round(col(0xe2616a), 3.0)));
    a.c.draw_ellipse_center(x, y, r * 0.72, r * 0.72, None, Some(Pen::round(col(0xf5c542), 1.6)));
    for i in 0..8 {
        let p = t * 0.22 + i as f32 * TAU / 8.0;
        let (gx, gy) = (x + p.cos() * r, y + p.sin() * r);
        a.line(x, y, gx, gy, 1.4, 0xd8d4e0);
        if night {
            a.glow(gx, gy, r * 0.4, 0xffe08a, 150);
        }
        a.rect(gx - r * 0.13, gy, r * 0.26, r * 0.22, 2.0, [0xf5c542, 0x5aa7dc, 0x7cc68a, 0xc08ae0][i % 4]);
    }
    a.oval(x, y, r * 0.1, r * 0.1, 0xf5c542);
}

/// Lights on poles; in the open air something has to hold them.
fn garland(a: &mut Art, air: &Air, y: f32, colors: &[u32], glow: bool) {
    let (t, step) = (air.t, 26.0);
    let (x0, w) = air.span();
    for i in (x0 / 120.0) as i32..=((x0 + w) / 120.0) as i32 {
        if i % 2 == 0 {
            a.rect(i as f32 * 120.0 - 2.0, y - 5.0, 4.0, 118.0, 2.0, 0x8a5a3c);
        }
    }
    for i in (x0 / step) as i32 - 1..((x0 + w) / step) as i32 + 1 {
        let x = i as f32 * step;
        let sag = |x: f32| y + (x / 120.0 * PI).sin().abs() * 16.0;
        a.line(x, sag(x), x + step, sag(x + step), 1.2, 0x7a6a70);
        let n = colors[i.rem_euclid(colors.len() as i32) as usize];
        if glow {
            a.glow(x, sag(x) + 6.0, 13.0, n, (120.0 + 60.0 * (t * 2.0 + i as f32).sin()) as u8);
        }
        a.oval(x, sag(x) + 6.0, 4.0, 5.0, n);
    }
}

/// `hover`: the place under the pointer or with the keyboard focus. `news`: something is waiting there.
pub(crate) fn map(c: &mut Canvas, air: &Air, hover: Option<usize>, news: &[bool; 9], decorated: bool) {
    let night = air.sky.night();
    land(c, air, 92.0);
    let mut a = Art::new(c);
    a.edge = None;
    let (x0, w) = air.span();
    let path = if matches!(air.fall, Fall::Snow) { 0xdfe4ee } else { 0xe6cfa2 };
    a.blob((0.0, 142.0), &[(240.0, 126.0, 420.0, 142.0), (600.0, 152.0, 720.0, 134.0), (720.0, 142.0, 720.0, 146.0), (600.0, 164.0, 420.0, 154.0), (240.0, 138.0, 0.0, 156.0)], path);
    a.poly(&[(312.0, 142.0), (338.0, 142.0), (346.0, 214.0), (300.0, 214.0)], path);
    // A branch of the riverside walk curves from the bridge to the letter slot.
    a.blob((166.0, 202.0), &[(214.0, 194.0, 309.0, 201.0), (416.0, 196.0, 504.0, 204.0),
        (424.0, 217.0, 312.0, 214.0), (188.0, 217.0, 166.0, 202.0)], path);
    a.poly(&[(166.0, 207.0), (177.0, 139.0), (190.0, 127.0), (208.0, 127.0), (194.0, 148.0), (183.0, 207.0)], path);
    for i in 0..15 {
        a.oval(180.0 + i as f32 * 21.0, 206.0 + (i % 3) as f32, 4.0, 1.1, 0xbcab95);
    }
    // River with the bridge home to the desktop.
    let water = if night { 0x35507e } else { 0x7cc0e4 };
    a.rect(x0, 146.0, -x0, 9.0, 0.0, path);
    a.rect(W, 135.0, -x0, 10.0, 0.0, path);
    a.rect(x0, 222.0, -x0, 28.0, 0.0, water);
    a.rect(W, 201.0, -x0, 49.0, 0.0, water);
    a.blob((0.0, 222.0), &[(180.0, 206.0, 360.0, 216.0), (520.0, 226.0, 560.0, 214.0), (650.0, 206.0, 720.0, 200.0), (720.0, 250.0, 720.0, 250.0), (360.0, 250.0, 0.0, 250.0)], water);
    a.blob((520.0, 222.0), &[(560.0, 196.0, 640.0, 194.0), (700.0, 186.0, 720.0, 190.0), (720.0, 206.0, 720.0, 210.0), (640.0, 210.0, 520.0, 222.0)], 0xf2dba4);
    for i in 0..(w / 80.0) as i32 {
        let x = x0 + (i as f32 * 83.0 + air.t * 9.0) % w;
        a.c.draw_line(x, 223.0 + (i % 3) as f32 * 5.0, x + 22.0, 223.0 + (i % 3) as f32 * 5.0, Pen::round(alpha(0xffffff, 110), 1.6));
    }
    // The near bank: here the real Kylie walks.
    let (r, g, b) = ground_rgb(air.theme);
    a.c.draw_rect(RectF::new(x0, 238.0, w, 12.0), Some(&Brush::Solid(Color::from_rgba8(r, g, b, 255))), None);
    let mut a = Art::new(a.c);
    a.poly(&[(298.0, 212.0), (348.0, 212.0), (362.0, 250.0), (284.0, 250.0)], 0xb98250);
    for i in 0..4 {
        a.line(296.0 - i as f32 * 3.4, 218.0 + i as f32 * 9.0, 350.0 + i as f32 * 3.4, 218.0 + i as f32 * 9.0, 1.4, 0x8a5a3c);
    }
    if decorated {
        // Its poles stand behind the houses.
        a.edge = Some(Pen::round(alpha(0x958da0, 145), 0.8));
        garland(&mut a, air, 58.0, &[0xffd75e, 0xf28a8a, 0x8fd3f5, 0x9be0a4], night);
    }
    let mut a = Art::new(a.c);
    // Far out behind the hills, where the sea is.
    lighthouse(&mut a, air, 688.0, 99.0, 0.72);
    // Back row.
    let (sx, sy) = PLACES[6].2;
    a.rect(sx - 60.0, sy + 6.0, 122.0, 6.0, 1.0, 0x7a7685);
    cottage(&mut a, sx, sy, 58.0, 34.0, 0xf4e2c0, 0xb5433f, night, air.t);
    a.oval(sx, sy - 40.0, 7.0, 7.0, 0xfff6e4);
    a.line(sx, sy - 40.0, sx, sy - 44.0, 1.4, 0x44292f);
    a.line(sx, sy - 40.0, sx + 3.0, sy - 38.0, 1.4, 0x44292f);
    let (x, y) = PLACES[0].2;
    cottage(&mut a, x, y, 54.0, 34.0, 0xf6c84c, 0x4f7ea8, night, air.t);
    a.rect(x + 30.0, y - 23.0, 18.0, 23.0, 4.0, 0xc8594b);
    a.rect(x + 32.0, y - 18.0, 14.0, 4.0, 1.0, 0x44292f);
    a.poly(&[(x + 33.0,y - 16.0),(x + 44.0,y - 16.0),(x + 42.0,y - 9.0),(x + 31.0,y - 9.0)],0xfff3cf);
    let (x, y) = PLACES[5].2;
    cottage(&mut a, x, y, 62.0, 36.0, 0xe9c6cf, 0x7d5aa0, night, air.t);
    for i in 0..5 {
        a.rect(x - 32.0 + i as f32 * 13.0, y - 37.0, 13.0, 8.0, 3.0, if i % 2 == 0 { 0xe2616a } else { 0xfff6e8 });
    }
    for mid in [x - 18.0, x + 18.0] {
        a.oval(mid, y - 20.0, 9.6, 9.6, if night { 0xffcd78 } else { 0xcce6eb });
        a.line(mid - 6.0, y - 19.0, mid - 1.0, y - 24.0, 2.4, 0xfff7f1);
        a.line(mid - 4.0, y - 15.0, mid + 3.0, y - 22.0, 1.2, 0xfff7f1);
    }
    a.oval(x + 42.0, y - 2.0, 9.0, 3.0, 0xb98250);
    let (x, y) = PLACES[7].2;
    wheel(&mut a, x, y - 46.0, 38.0, air.t, night);
    a.poly(&[(x + 28.0, y), (x + 34.0, y - 22.0), (x + 54.0, y - 38.0), (x + 74.0, y - 22.0), (x + 80.0, y)], 0xf5c542);
    a.poly(&[(x + 44.0, y), (x + 47.0, y - 24.0), (x + 54.0, y - 38.0), (x + 61.0, y - 24.0), (x + 64.0, y)], 0xe2616a);
    let (x, y) = PLACES[8].2;
    a.rect(x - 38.0, y - 8.0, 76.0, 10.0, 2.0, 0x8a5a3c);
    a.blob((x - 38.0, y - 8.0), &[(x - 38.0, y - 62.0, x, y - 62.0), (x + 38.0, y - 62.0, x + 38.0, y - 8.0)], 0x5b4a8a);
    a.blob((x - 26.0, y - 8.0), &[(x - 26.0, y - 48.0, x, y - 48.0), (x + 26.0, y - 48.0, x + 26.0, y - 8.0)], 0x7d6cb4);
    a.oval(x, y - 16.0, 8.0, 7.0, 0xe2616a);
    // Front row.
    let (x, y) = PLACES[2].2;
    for r in 0..2 {
        for i in 0..4 {
            let (bx, by) = (x - 58.0 + i as f32 * 30.0, y - 26.0 + r as f32 * 16.0);
            a.oval(bx + 12.0, by + 6.0, 13.0, 6.0, 0x8a5a3c);
            a.dot(bx + 8.0, by + 1.0, 4.0, 0x63a85c);
            a.dot(bx + 15.0, by, 4.5, [0xe2616a, 0xf0843c, 0x7cc68a, 0xf5c542][(i + r) % 4]);
        }
    }
    for i in 0..11 {
        a.rect(x - 70.0 + i as f32 * 13.0, y + 2.0, 5.0, 14.0, 2.0, 0xfff6e8);
    }
    let (x, y) = PLACES[4].2;
    cottage(&mut a, x, y, 64.0, 40.0, 0xf7e9d2, 0xc4703c, night, air.t);
    a.rect(x - 32.0, y - 14.0, 24.0, 4.0, 1.0, 0x85482a);
    for dx in [-26.0, -15.0] {
        a.rect(x + dx - 4.0, y - 20.0, 8.0, 6.0, 1.0, 0xe48a5c);
        a.oval(x + dx - 2.0, y - 23.0, 2.4, 4.5, 0x488553);
        a.oval(x + dx + 2.0, y - 22.0, 2.5, 3.0, 0x80b653);
    }
    let (x, y) = PLACES[1].2;
    for (dx, n) in [(-34.0, 0xe2616au32), (22.0, 0x4f9b6d)] {
        a.rect(x + dx - 20.0, y - 18.0, 42.0, 18.0, 2.0, 0xb98250);
        for i in 0..4 {
            a.oval(x + dx - 13.0 + i as f32 * 9.0, y - 19.0, 4.4, 4.0, [0xf0843c, 0xe2616a, 0x7cc68a, 0xf5c542][i % 4]);
        }
        for i in 0..5 {
            a.rect(x + dx - 24.0 + i as f32 * 10.0, y - 46.0, 10.0, 12.0, 3.0, if i % 2 == 0 { n } else { 0xfff6e8 });
        }
        a.line(x + dx - 20.0, y - 35.0, x + dx - 20.0, y - 2.0, 2.4, 0x8a5a3c);
        a.line(x + dx + 22.0, y - 35.0, x + dx + 22.0, y - 2.0, 2.4, 0x8a5a3c);
    }
    let (x, y) = PLACES[3].2;
    a.line(x + 8.0, y + 2.0, x + 8.0, y - 34.0, 3.0, 0xb98250);
    for i in 0..4 {
        let k = i as f32 / 4.0;
        a.poly(&[(x + 8.0, y - 44.0), (x - 22.0 + 60.0 * k, y - 26.0), (x - 22.0 + 60.0 * (k + 0.25), y - 26.0)], if i % 2 == 0 { 0x54b3c8 } else { 0xfff6e8 });
    }
    a.rect(x - 34.0, y - 4.0, 26.0, 5.0, 2.0, 0xe2616a);
    // Two regulars share the same route. A pear goes to the kitchen and comes back as cake.
    for (guest, delay) in [(0, 0.0), (2, 3.4)] {
        let t = (air.t + delay).rem_euclid(39.0);
        let x = if t < 9.0 { 498.0 - t * 9.0 }
            else if t < 18.0 { 417.0 - (t - 9.0) * 18.0 }
            else if t < 21.0 { 255.0 }
            else if t < 27.0 { 255.0 + (t - 21.0) * 12.0 }
            else if t < 30.0 { 327.0 }
            else { 327.0 + (t - 30.0) * 19.0 };
        let y = (if guest == 0 { 205.0 } else { 212.0 }) - if (18.0..21.0).contains(&t) || (27.0..30.0).contains(&t) { 0.0 } else { (t * 5.0).sin().abs() * 1.7 };
        who(a.c, REGULARS[guest].look, "", x, y, 25.0, air.t + delay);
        if (9.0..18.0).contains(&t) {
            a.oval(x - 9.0, y - 7.0, 3.2, 4.1, 0xdee46d);
            a.line(x - 9.0, y - 11.0, x - 8.0, y - 13.0, 1.0, 0x408655);
        } else if (21.0..30.0).contains(&t) {
            a.rect(x + 6.0, y - 10.0, 8.0, 5.0, 1.0, 0xffcf83);
            a.dot(x + 10.0, y - 12.0, 1.9, 0xdf505b);
        }
    }
    for (i, (_, _, (x, y))) in PLACES.iter().enumerate() {
        let mut a = Art::new(a.c);
        if hover == Some(i) {
            a.line(*x - 22.0, *y + 3.0, *x + 22.0, *y + 3.0, 2.0, 0xffeda4);
        }
        if news[i] {
            let hop = (air.t * 3.0 + i as f32).sin() * 3.0;
            if i == 6 || i == 0 {
                let (l, top) = (*x + 20.0, *y - 65.0 + hop);
                a.rect(l, top, 20.0, 14.0, 2.0, 0xfff6df);
                a.poly(&[(l, top), (l + 10.0, top + 8.0), (l + 20.0, top)], 0xffdfae);
                a.dot(l + 10.0, top + 8.0, 2.3, 0xb64050);
                continue;
            }
            a.oval(*x + 30.0, *y - 58.0 + hop, 8.0, 8.0, 0xe2616a);
            a.c.draw_text_upright(crate::gfx::text::FontStyle::Bold, 11.0, RectF::new(*x + 22.0, *y - 66.0 + hop, 16.0, 16.0), "!", col(0xffffff));
        }
    }
}

pub(crate) fn tracks(c: &mut Canvas, n: u8) {
    let mut a = Art::new(c);
    a.edge = None;
    a.rect(174.0, 144.0, 20.0, 6.0, 1.0, 0x99624d);
    for j in 0..n {
        let scale = if j == 0 { 1.0 } else { 0.62 };
        for i in 0..3 {
            let x = 183.0 - i as f32 * 2.0 + j as f32 * 9.0;
            let y = 155.0 + i as f32 * 8.0;
            a.oval(x, y, 2.8 * scale, 2.0 * scale, 0x526576);
            for dx in [-2.4, 0.0, 2.4] {
                a.dot(x + dx * scale, y - 3.2 * scale, 0.94 * scale, 0x526576);
            }
        }
    }
}

pub(crate) fn market(c: &mut Canvas, air: &Air) {
    let night = air.sky.night();
    land(c, air, 120.0);
    let mut a = Art::new(c);
    cottage(&mut a, 640.0, 156.0, 90.0, 54.0, 0xe9c6cf, 0x7d5aa0, night, air.t);
    cottage(&mut a, 60.0, 150.0, 84.0, 50.0, 0xf7e9d2, 0x4f7ea8, night, air.t);
    who(a.c, REGULARS[3].look, "", 236.0, 182.0, 92.0, air.t);
    who(a.c, REGULARS[1].look, "", 500.0, 182.0, 92.0, air.t + 1.7);
    let mut a = Art::new(a.c);
    for (x, n, goods) in [(236.0, 0xe2616au32, [0xf4e2c0u32, 0xfff6e4, 0xf5c542, 0xf0cf83]), (500.0, 0x4f9b6d, [0x7cc68a, 0xfffaf0, 0xf5b942, 0x9bcf8a])] {
        a.rect(x - 98.0, 176.0, 196.0, 46.0, 4.0, 0xb98250);
        for i in 0..4 {
            let cx = x - 74.0 + i as f32 * 49.0;
            a.rect(cx - 20.0, 170.0, 40.0, 20.0, 3.0, 0xd6a468);
            for j in 0..3 {
                a.oval(cx - 11.0 + j as f32 * 11.0, 170.0, 7.0, 6.5, goods[i]);
            }
        }
        for s in [-92.0, 88.0] {
            a.rect(x + s, 62.0, 5.0, 116.0, 2.0, 0x8a5a3c);
        }
        for i in 0..8 {
            a.rect(x - 104.0 + i as f32 * 26.0, 48.0, 26.0, 34.0, 8.0, if i % 2 == 0 { n } else { 0xfff6e8 });
        }
        a.rect(x - 106.0, 44.0, 212.0, 10.0, 3.0, 0x8a5a3c);
    }
    
}

pub fn fish_color(id: &str) -> (u32, u32) {
    match id {
        "fish:perch" => (0x9fc96a, 0x4f7a3c),
        "fish:blossom" => (0xffb7cf, 0xf08fae),
        "fish:sun" => (0xffc94a, 0xe8954a),
        "fish:leaf" => (0xd98a4a, 0x9b4f2c),
        "fish:ice" => (0xcdeaf7, 0x8fc4e0),
        "fish:moon" => (0xe6e2f7, 0xa79ad0),
        "fish:star" => (0x6a5fb0, 0xffe08a),
        _ => (0xc3cfdb, 0x8ea2b5),
    }
}

/// Swims to the right.
pub(crate) fn fish(a: &mut Art, x: f32, y: f32, s: f32, (body, fin): (u32, u32), t: f32) {
    let wag = (t * 6.0).sin() * s * 0.14;
    a.poly(&[(x - s * 0.7, y), (x - s * 1.25, y - s * 0.42 + wag), (x - s * 1.1, y + wag * 0.5), (x - s * 1.25, y + s * 0.42 + wag)], fin);
    a.poly(&[(x - s * 0.2, y - s * 0.38), (x + s * 0.1, y - s * 0.72), (x + s * 0.3, y - s * 0.36)], fin);
    a.oval(x, y, s * 0.82, s * 0.46, body);
    for i in 0..3 {
        a.dot(x - s * 0.34 + i as f32 * s * 0.24, y + s * 0.06, s * 0.06, fin);
    }
    a.oval(x + s * 0.46, y - s * 0.08, s * 0.11, s * 0.11, 0xffffff);
    a.dot(x + s * 0.48, y - s * 0.08, s * 0.06, 0x2a1f28);
}

/// What happens at the end of the line.
#[derive(Clone, Copy, PartialEq)]
pub enum Line {
    In,
    Waiting,
    Bite,
    /// Pulled out this many seconds ago.
    Up(&'static str, f32),
}

/// "Are you awake?" Short, short, long, then a pause: how bright it is at `t`.
fn blink(t: f32) -> f32 {
    let t = t % 6.0;
    [(0.0, 0.4), (0.9, 1.3), (1.8, 3.0)].iter().map(|(a, b)| ((t - a) / 0.12).min((b - t) / 0.12).clamp(0.0, 1.0)).fold(0.0, f32::max)
}

/// Without its lamp it only mirrors a light from the sea; with it, the beam goes round.
fn lighthouse(a: &mut Art, air: &Air, x: f32, base: f32, s: f32) {
    let night = air.sky.night();
    let on = if air.lit { 1.0 } else { blink(air.t) };
    let top = base - 46.0 * s;
    if air.lit {
        let turn = (air.t * 0.5).cos();
        for side in [-1.0, 1.0] {
            if turn.abs() < 0.04 {
                continue; // it points straight at us or away
            }
            let far = x + side * turn * 210.0 * s;
            let mut p = CurvePath::from_point(x, top - 1.0 * s);
            p.quad_to((x + far) / 2.0, top - 6.0 * s, far, top - 15.0 * s);
            p.quad_to(far, top, far, top + 13.0 * s);
            p.quad_to((x + far) / 2.0, top + 4.0 * s, x, top - 1.0 * s);
            a.c.draw_path(&p, Some(&Brush::Linear { x0: x, y0: top, x1: far, y1: top, stops: vec![(0.0, alpha(0xffeeb0, if night { 150 } else { 70 })), (1.0, alpha(0xffeeb0, 0))] }), None);
        }
    }
    a.poly(&[(x - 10.0 * s, base), (x - 6.0 * s, base - 42.0 * s), (x + 6.0 * s, base - 42.0 * s), (x + 10.0 * s, base)], 0xfff6e8);
    a.rect(x - 8.0 * s, base - 28.0 * s, 16.0 * s, 10.0 * s, 0.0, 0xe2616a);
    a.rect(x - 7.0 * s, base - 52.0 * s, 14.0 * s, 11.0 * s, 2.0, if on > 0.5 { 0xffe08a } else { 0x8a93a2 });
    a.poly(&[(x - 9.0 * s, base - 52.0 * s), (x, base - 60.0 * s), (x + 9.0 * s, base - 52.0 * s)], 0xb5433f);
    if on > 0.0 {
        a.glow(x, top, (if night { 56.0 } else { 34.0 }) * s, 0xffe6a0, (on * if night { 170.0 } else { 120.0 }) as u8);
    }
}

/// The lantern room at the top of the lighthouse: glass all round, the sea below, the great lens.
/// `spot`: the light from outside wanders over the floor.
pub(crate) fn tower(c: &mut Canvas, air: &Air, spot: bool) {
    let night = air.sky.night();
    let (x0, w) = air.span();
    haze(c, air, 118.0);
    let mut a = Art::new(c);
    a.edge = None;
    let (far, near) = if night { (0x2c4470, 0x3d5c8e) } else { (0x5fb2dc, 0x8fd2ec) };
    a.c.draw_rect(RectF::new(x0, 116.0, w, 70.0), Some(&Brush::Linear { x0: 0.0, y0: 116.0, x1: 0.0, y1: 186.0, stops: vec![(0.0, col(far)), (1.0, col(near))] }), None);
    for i in 0..(w / 60.0) as i32 {
        let x = x0 + (i as f32 * 67.0 + air.t * (4.0 + (i % 3) as f32 * 2.0)) % w;
        let y = 126.0 + (i * 17 % 48) as f32;
        a.c.draw_line(x, y, x + 16.0, y, Pen::round(alpha(0xffffff, 90), 1.4));
    }
    // The little boat, far out.
    let (bx, by) = (596.0, 122.0 + (air.t * 1.1).sin());
    a.poly(&[(bx - 9.0, by), (bx + 9.0, by), (bx + 5.0, by + 5.0), (bx - 5.0, by + 5.0)], 0x8a5a3c);
    let on = blink(air.t);
    if on > 0.0 {
        a.glow(bx, by - 5.0, 22.0, 0xffe6a0, (on * 220.0) as u8);
        a.dot(bx, by - 5.0, 2.2, 0xfff6d8);
    }
    let mut a = Art::new(a.c);
    // Window frames, parapet and floor.
    let mut x = ((x0 / 120.0).floor() - 1.0) * 120.0;
    while x < x0 + w {
        a.rect(x + 56.0, 0.0, 8.0, 178.0, 2.0, 0xb5433f);
        x += 120.0;
    }
    a.rect(x0 - 4.0, 0.0, w + 8.0, 10.0, 2.0, 0xb5433f);
    a.rect(x0 - 4.0, 172.0, w + 8.0, 34.0, 3.0, 0xfff6e8);
    a.rect(x0 - 4.0, 168.0, w + 8.0, 8.0, 3.0, 0xb5433f);
    a.rect(x0 - 4.0, 204.0, w + 8.0, 50.0, 0.0, 0xb98a63);
    a.edge = None;
    for i in 0..(w / 72.0) as i32 + 1 {
        let x = x0 + i as f32 * 72.0;
        a.line(x, 206.0, x - 18.0, 250.0, 1.2, 0x9a6f4c);
    }
    // The table with the watch book.
    let mut a = Art::new(a.c);
    a.rect(20.0, 188.0, 78.0, 7.0, 2.0, 0x8a5a3c);
    a.rect(28.0, 194.0, 6.0, 38.0, 1.0, 0x8a5a3c);
    a.rect(84.0, 194.0, 6.0, 38.0, 1.0, 0x8a5a3c);
    a.poly(&[(36.0, 188.0), (40.0, 178.0), (59.0, 181.0), (78.0, 178.0), (82.0, 188.0)], 0xfffaf0);
    a.line(59.0, 181.0, 59.0, 188.0, 1.4, 0x8a5a3c);
    // The lens: rings of glass round the place for the lamp.
    let (lx, ly) = (368.0, 118.0);
    a.rect(lx - 34.0, 184.0, 68.0, 44.0, 6.0, 0x5d6470);
    a.rect(lx - 46.0, 176.0, 92.0, 12.0, 4.0, 0xe0b04a);
    if air.lit {
        a.glow(lx, ly, 150.0 + (air.t * 0.9).sin() * 8.0, 0xffe6a0, 200);
    }
    for (r, n) in [(58.0, 0xa9d6e6u32), (46.0, 0xc4e6f0), (34.0, 0xdaf1f6), (21.0, 0xeefafc)] {
        a.oval(lx, ly, r * 0.86, r, n);
    }
    if air.lit {
        a.dot(lx, ly, 13.0, 0xffd75e);
        a.glow(lx, ly, 46.0, 0xfff6d0, 255);
    } else {
        a.rect(lx - 7.0, ly + 10.0, 14.0, 5.0, 2.0, 0x5d6470);
        if on > 0.0 {
            a.glow(lx + 14.0, ly - 12.0, 34.0, 0xffe6a0, (on * 160.0) as u8);
        }
    }
    a.rect(lx - 46.0, 52.0, 92.0, 9.0, 4.0, 0xe0b04a);
    if spot && on > 0.0 {
        let p = (air.t * 0.35).sin();
        a.c.draw_ellipse_center(250.0 + p * 90.0, 232.0, 26.0, 8.0, Some(&Brush::Solid(alpha(0xfff0b0, (on * 210.0) as u8))), None);
    }
}

/// Three dots over whoever is talking.
pub(crate) fn talking(c: &mut Canvas, x: f32, top: f32, t: f32) {
    let mut a = Art::new(c);
    a.poly(&[(x - 5.0, top - 8.0), (x + 5.0, top - 8.0), (x - 2.0, top + 1.0)], 0xfffaf0);
    a.rect(x - 17.0, top - 25.0, 34.0, 18.0, 9.0, 0xfffaf0);
    for i in 0..3 {
        a.dot(x - 9.0 + i as f32 * 9.0, top - 16.0 - (t * 5.0 - i as f32 * 0.9).sin().max(0.0) * 3.0, 2.4, 0x7a4630);
    }
}

pub(crate) fn beach(c: &mut Canvas, air: &Air, line: Line) {
    let night = air.sky.night();
    let (x0, w) = air.span();
    haze(c, air, 97.0);
    let mut a = Art::new(c);
    a.edge = None;
    let (far, near) = if night { (0x2c4470, 0x3d5c8e) } else { (0x5fb2dc, 0x8fd2ec) };
    a.c.draw_rect(RectF::new(x0, 96.0, w, 154.0), Some(&Brush::Linear { x0: 0.0, y0: 96.0, x1: 0.0, y1: 230.0, stops: vec![(0.0, col(far)), (1.0, col(near))] }), None);
    // The lighthouse far out. Its lamp stands beside Mrs Mist's bed until the story brings it back.
    a.blob((560.0, 100.0), &[(600.0, 82.0, 640.0, 86.0), (690.0, 84.0, 700.0, 100.0), (640.0, 104.0, 560.0, 100.0)], if night { 0x2a3352 } else { 0x9a9486 });
    let mut a = Art::new(a.c);
    lighthouse(&mut a, air, 640.0, 88.0, 1.0);
    for row in 0..6 {
        let y = 112.0 + row as f32 * 20.0;
        for i in 0..(w / 105.0) as i32 {
            let x = x0 + ((i as f32 * 118.0 + row as f32 * 47.0 + air.t * (6.0 + row as f32 * 3.0)) % (w + 60.0)) - 40.0;
            let mut p = CurvePath::from_point(x, y);
            p.quad_to(x + 9.0, y - 5.0 - row as f32 * 0.6, x + 18.0, y);
            p.quad_to(x + 27.0, y + 4.0, x + 36.0, y);
            a.c.draw_path(&p, None, Some(Pen::round(alpha(0xffffff, 90), 1.8)));
        }
    }
    // Sand, a wave running up and down on it, and the pier.
    let run = (air.t * 0.7).sin() * 10.0;
    a.edge = None;
    a.rect(x0, 206.0, -x0 + 1.0, 44.0, 0.0, 0xf2dba4);
    a.c.draw_line(x0, 204.0 - run * 0.4, 0.0, 204.0 - run * 0.4, Pen::round(alpha(0xffffff, 200), 5.0));
    a.blob((0.0, 206.0), &[(150.0, 188.0, 300.0, 232.0), (330.0, 244.0, 340.0, 250.0), (170.0, 250.0, 0.0, 250.0)], 0xf2dba4);
    let mut p = CurvePath::from_point(0.0, 204.0 - run * 0.4);
    p.quad_to(160.0 + run, 186.0, 306.0 + run, 230.0);
    a.c.draw_path(&p, None, Some(Pen::round(alpha(0xffffff, 200), 5.0)));
    let mut a = Art::new(a.c);
    for x in [150.0, 240.0, 330.0] {
        a.rect(x, 186.0, 9.0, 52.0, 2.0, 0x8a5a3c);
    }
    a.rect(60.0, 176.0, 310.0, 13.0, 3.0, 0xb98250);
    for x in (84..370).step_by(26) {
        a.line(x as f32, 177.0, x as f32, 188.0, 1.2, 0x8a5a3c);
    }
    a.star(56.0, 226.0, 9.0, 0xf0a05a);
    a.rect(100.0, 150.0, 30.0, 27.0, 5.0, 0x5e7fae);
    a.line(104.0, 150.0, 126.0, 150.0, 2.0, 0x35507e);
    let mut a = Art::new(a.c);
    let bob = (air.t * 2.2).sin() * 2.5;
    let tip = (416.0, if matches!(line, Line::Bite) { 98.0 + (air.t * 30.0).sin() * 3.0 } else { 88.0 });
    a.line(352.0, 150.0, tip.0, tip.1, 3.0, 0x7a4630);
    match line {
        Line::In => a.line(tip.0, tip.1, tip.0, tip.1 + 26.0, 1.0, 0xf6f2ea),
        Line::Waiting | Line::Bite => {
            let deep = if line == Line::Bite { 7.0 + (air.t * 14.0).sin() * 4.0 } else { bob };
            let (x, y) = (508.0, 176.0 + deep);
            let mut p = CurvePath::from_point(tip.0, tip.1);
            p.quad_to(470.0, 122.0, x, y - 9.0);
            a.c.draw_path(&p, None, Some(Pen::round(alpha(0xffffff, 200), 1.1)));
            for r in 0..2 {
                let q = (air.t * if line == Line::Bite { 1.6 } else { 0.5 } + r as f32 * 0.5).fract();
                a.c.draw_ellipse_center(x, 180.0, 8.0 + q * 30.0, 2.0 + q * 8.0, None, Some(Pen::round(alpha(0xffffff, (190.0 * (1.0 - q)) as u8), 1.4)));
            }
            a.oval(x, y - 2.0, 5.0, 7.0, 0xe2616a);
            a.oval(x, y + 2.0, 4.6, 3.6, 0xfffaf0);
            if line == Line::Bite {
                a.c.draw_text_upright(crate::gfx::text::FontStyle::Black, 34.0, RectF::new(x - 20.0, 112.0, 40.0, 40.0), "!", col(0xfff0a8));
            }
        }
        Line::Up(id, age) => {
            // It leaps out of the water, swings towards her and shows itself.
            let k = (age / 0.9).min(1.0);
            let (x, y) = (508.0 - 60.0 * k, 176.0 - 78.0 * (k * PI * 0.62).sin());
            a.line(tip.0, tip.1, x, y - 12.0, 1.0, 0xf6f2ea);
            for i in 0..7 {
                let (dx, up) = ((i as f32 - 3.0) * 11.0 * k, (k * PI).sin() * (26.0 + (i % 3) as f32 * 9.0));
                if k < 1.0 {
                    a.dot(508.0 + dx, 178.0 - up, 2.6, 0xe8f7ff);
                }
            }
            match id {
                "find:shell" => a.blob((x, y + 14.0), &[(x - 26.0, y + 8.0, x - 16.0, y - 8.0), (x, y - 20.0, x + 16.0, y - 8.0), (x + 26.0, y + 8.0, x, y + 14.0)], 0xffc9b5),
                "find:boot" => a.poly(&[(x - 8.0, y - 16.0), (x + 7.0, y - 16.0), (x + 7.0, y + 4.0), (x + 22.0, y + 8.0), (x + 22.0, y + 16.0), (x - 8.0, y + 16.0)], 0x7a4630),
                "find:bottle" => {
                    a.rect(x - 8.0, y - 8.0, 16.0, 28.0, 6.0, 0x9fd8c4);
                    a.rect(x - 4.0, y - 18.0, 8.0, 11.0, 2.0, 0xb98250);
                    a.rect(x - 3.0, y, 7.0, 14.0, 1.0, 0xfff6e4);
                }
                id => fish(&mut a, x, y, 24.0, fish_color(id), air.t),
            }
        }
    }
    
}

pub fn bed_center(i: usize) -> (f32, f32) {
    (76.0 + i as f32 * 114.0, 206.0)
}

/// One plant, `p` from seed (0) to ripe (1).
fn plant(a: &mut Art, crop: usize, x: f32, y: f32, p: f32, t: f32) {
    let sway = (t * 1.4 + x).sin() * 1.6 * p;
    if p < 0.12 {
        a.dot(x, y - 2.0, 2.4, 0xe9d9a8);
        return;
    }
    let ripe = p >= 1.0;
    let g = 0.35 + 0.65 * p;
    let leaf = |a: &mut Art, dx: f32, dy: f32, r: f32, n: u32| a.oval(x + dx * g + sway, y - dy * g, r * g, r * 0.6 * g, n);
    match crop {
        1 => {
            for d in [-9.0, 0.0, 9.0] {
                a.line(x, y, x + d * g + sway, y - 26.0 * g, 2.4, 0x5fa866);
                leaf(a, d, 28.0, 6.0, 0x7cbf73);
            }
            if ripe {
                a.poly(&[(x - 8.0, y - 5.0), (x + 8.0, y - 5.0), (x, y + 13.0)], 0xf0843c);
            }
        }
        2 => {
            a.line(x, y, x + sway, y - 46.0 * g, 3.0, 0x5fa866);
            for (dx, dy) in [(-11.0, 18.0), (11.0, 24.0), (-9.0, 36.0), (6.0, 46.0)] {
                leaf(a, dx, dy, 9.0, 0x6fb868);
            }
            if p > 0.7 {
                for (dx, dy) in [(-13.0, 12.0), (13.0, 17.0), (-4.0, 28.0)] {
                    a.oval(x + dx + sway, y - dy * g, 6.0, 6.0, if ripe { 0xe2513f } else { 0xc9d96a });
                }
            }
        }
        3 => {
            for (dx, dy) in [(-13.0, 8.0), (13.0, 8.0), (0.0, 14.0)] {
                leaf(a, dx, dy, 11.0, 0x63b267);
            }
            if p > 0.5 && !ripe {
                a.flower(x + sway, y - 17.0 * g, 3.4, 0xffffff, 0xffd75e);
            }
            if ripe {
                for (dx, dy) in [(-14.0, 1.0), (0.0, 4.0), (14.0, 1.0)] {
                    a.blob((x + dx, y - dy + 9.0), &[(x + dx - 11.0, y - dy, x + dx - 5.0, y - dy - 4.0), (x + dx, y - dy - 7.0, x + dx + 5.0, y - dy - 4.0), (x + dx + 11.0, y - dy, x + dx, y - dy + 9.0)], 0xe8404f);
                }
            }
        }
        4 => {
            for (dx, dy) in [(-12.0, 12.0), (12.0, 14.0), (0.0, 24.0), (-6.0, 20.0)] {
                leaf(a, dx, dy, 9.0, 0x5a9a58);
            }
            if p > 0.5 {
                a.flower(x + sway, y - 31.0 * g, 3.0, 0xe6dcf7, 0xffd75e);
            }
            if ripe {
                for dx in [-13.0, 1.0, 14.0] {
                    a.oval(x + dx, y + 4.0, 8.0, 6.0, 0xd9b27a);
                }
            }
        }
        5 => {
            for (dx, dy) in [(-20.0, 6.0), (20.0, 8.0), (-8.0, 14.0)] {
                leaf(a, dx, dy, 11.0, 0x5fa866);
            }
            if p > 0.45 {
                let r = 8.0 + 13.0 * ((p - 0.45) / 0.55);
                let n = if ripe { 0xf0843c } else { 0xc6b84e };
                a.oval(x, y - r * 0.6, r, r * 0.8, n);
                a.c.draw_ellipse_center(x, y - r * 0.6, r * 0.45, r * 0.8, None, Some(Pen::round(alpha(0x9b4f2c, 160), 1.4)));
                a.line(x, y - r * 1.4, x + 3.0, y - r * 1.4 - 5.0, 3.0, 0x5a7a3c);
            }
        }
        _ => {
            for (i, d) in [-10.0f32, -4.0, 4.0, 10.0].iter().enumerate() {
                let up = 24.0 + (i % 2) as f32 * 8.0;
                a.line(x + d * 0.4, y, x + d * g + sway, y - up * g, 2.2, 0x5a9a58);
                leaf(a, *d, up * 0.6, 7.0, 0x8fd0a4);
                if p > 0.7 {
                    a.dot(x + d * g + sway, y - up * g - 2.0, 3.6, 0xb79ae0);
                }
            }
        }
    }
    if ripe {
        let k = (t * 1.1 + x * 0.1).fract();
        a.edge = None;
        a.star(x + 20.0, y - 34.0 - k * 8.0, 5.0 * (k * PI).sin(), 0xfff2b0);
        a.star(x - 20.0, y - 22.0 - k * 6.0, 4.0 * ((k + 0.3).fract() * PI).sin(), 0xfff2b0);
        a.outline();
    }
}

/// Beds as (crop, progress, watered). `rain` waters the picture for a moment after a click.
pub(crate) fn garden(c: &mut Canvas, air: &Air, beds: &[Option<(usize, f32, bool)>], rain: Option<usize>) {
    let night = air.sky.night();
    land(c, air, 112.0);
    let mut a = Art::new(c);
    cottage(&mut a, 628.0, 150.0, 96.0, 52.0, 0xf7e9d2, 0xc4703c, night, air.t);
    let (x0, w) = air.span();
    for x in ((x0 as i32 / 22) * 22..560).step_by(22) {
        a.rect(x as f32, 122.0, 9.0, 34.0, 3.0, 0xfff6e8);
    }
    a.rect(x0, 131.0, 562.0 - x0, 6.0, 2.0, 0xfff6e8);
    a.rect(690.0, 131.0, w, 6.0, 2.0, 0xfff6e8);
    for x in (692..(W - x0) as i32).step_by(22) {
        a.rect(x as f32, 122.0, 9.0, 34.0, 3.0, 0xfff6e8);
    }
    // The scarecrow does nothing all day. He likes it.
    let pm = furniture::render("m_autumn", false, false);
    a.c.draw_pixmap_at(&pm, 474.0, 74.0, 78.0, 97.0, 1.0);
    let mut a = Art::new(a.c);
    for (i, b) in beds.iter().enumerate() {
        a = Art::new(a.c);
        let (x, y) = bed_center(i);
        a.rect(x - 50.0, y - 6.0, 100.0, 36.0, 8.0, 0xa06a42);
        a.oval(x, y + 4.0, 43.0, 12.0, if b.is_some_and(|b| b.2) { 0x5f3d2a } else { 0x7d5136 });
        match b {
            Some((crop, p, _)) => plant(&mut a, *crop, x, y + 3.0, *p, air.t),
            None => {
                for d in [-24.0, 0.0, 24.0] {
                    a.line(x + d - 7.0, y + 4.0, x + d + 7.0, y + 4.0, 1.6, 0x5f3d2a);
                }
            }
        }
        if rain == Some(i) {
            for j in 0..12 {
                let k = (air.t * 2.2 + j as f32 * 0.17).fract();
                a.line(x - 34.0 + j as f32 * 6.2, y - 70.0 + k * 66.0, x - 35.0 + j as f32 * 6.2, y - 62.0 + k * 66.0, 2.0, 0x8fd2ec);
            }
        }
    }
    
}

/// `stir`: seconds since something was put on the stove.
pub(crate) fn kitchen(c: &mut Canvas, air: &Air, stir: Option<f32>) {
    inside(c, air, 0xf3e2c4, 0xc79a6c);
    let mut a = Art::new(c);
    // Shelf, jars and pans.
    a.rect(60.0, 78.0, 230.0, 8.0, 2.0, 0xb07c54);
    for (i, n) in [0xe2616au32, 0xf5c542, 0x7cc68a, 0xfff0d8, 0x5aa7dc, 0xe8954a].iter().enumerate() {
        a.rect(74.0 + i as f32 * 35.0, 48.0, 25.0, 30.0, 5.0, *n);
        a.rect(77.0 + i as f32 * 35.0, 42.0, 19.0, 8.0, 2.0, 0x8f5a36);
    }
    // Window with the real sky.
    let out = view(air, 96.0, 74.0);
    a.rect(566.0, 32.0, 112.0, 90.0, 6.0, 0xb07c54);
    a.c.draw_pixmap_at(&out, 574.0, 40.0, 96.0, 74.0, 1.0);
    a.line(622.0, 40.0, 622.0, 114.0, 3.0, 0xb07c54);
    // Counter with the stove in the middle.
    a.rect(24.0, 146.0, 676.0, 12.0, 4.0, 0xb07c54);
    a.rect(34.0, 158.0, 656.0, 62.0, 4.0, 0xdfe8dc);
    for i in 0..6 {
        let x = 44.0 + i as f32 * 108.0;
        if i == 3 {
            a.rect(x, 162.0, 98.0, 54.0, 5.0, 0x5d6470);
            a.rect(x + 14.0, 176.0, 70.0, 32.0, 4.0, if stir.is_some() { 0xffb35a } else { 0x8a93a2 });
            if stir.is_some() {
                a.glow(x + 49.0, 192.0, 60.0, 0xffa040, 120);
            }
        } else {
            a.rect(x, 164.0, 98.0, 50.0, 4.0, 0xcbdac8);
            a.oval(x + 49.0, 174.0, 7.0, 2.4, 0x8f5a36);
        }
    }
    let (px, wob) = (417.0, stir.map_or(0.0, |s| (s * 22.0).sin() * 1.6));
    a.rect(px - 38.0, 108.0 + wob, 76.0, 38.0, 9.0, 0xe2616a);
    a.rect(px - 48.0, 116.0 + wob, 12.0, 8.0, 3.0, 0x4d4a5c);
    a.rect(px + 36.0, 116.0 + wob, 12.0, 8.0, 3.0, 0x4d4a5c);
    a.rect(px - 42.0, 103.0 + wob - stir.map_or(0.0, |s| (s * 9.0).sin().abs() * 6.0), 84.0, 8.0, 3.0, 0xf6efe2);
    let steam = if stir.is_some() { 6 } else { 3 };
    for i in 0..steam {
        let p = (air.t * 0.4 + i as f32 / steam as f32).fract();
        a.c.draw_ellipse_center(px - 14.0 + i as f32 * 6.0 + (p * 7.0).sin() * 5.0, 100.0 - p * 58.0, 5.0 + p * 9.0, 5.0 + p * 7.0, Some(&Brush::Solid(alpha(0xffffff, (130.0 * (1.0 - p)) as u8))), None);
    }
    for (i, n) in [0xf0843cu32, 0x7cc68a, 0xe2616a].iter().enumerate() {
        a.oval(560.0 + i as f32 * 26.0, 140.0, 11.0, 10.0, *n);
    }
    a.rect(140.0, 134.0, 76.0, 12.0, 4.0, 0xd6a468);
}

/// Up to two guests as (look, served).
pub(crate) fn cafe(c: &mut Canvas, air: &Air, guests: &[(&str, bool)]) {
    inside(c, air, 0xe7c9c2, 0xb98a63);
    let mut a = Art::new(c);
    let out = view(air, 190.0, 92.0);
    a.rect(264.0, 24.0, 206.0, 108.0, 8.0, 0x8a5a3c);
    a.c.draw_pixmap_at(&out, 272.0, 32.0, 190.0, 92.0, 1.0);
    a.line(367.0, 32.0, 367.0, 124.0, 3.0, 0x8a5a3c);
    for (x, w) in [(120.0, 90.0), (612.0, 90.0)] {
        a.line(x, 0.0, x, 34.0, 2.0, 0x5b4a45);
        a.glow(x, 60.0, w, 0xffd98a, 120);
        a.poly(&[(x - 12.0, 34.0), (x + 12.0, 34.0), (x + 26.0, 54.0), (x - 26.0, 54.0)], 0x4f7ea8);
    }
    a.rect(20.0, 66.0, 60.0, 72.0, 4.0, 0x3a4a44);
    for (y, w) in [(82.0, 40.0), (94.0, 30.0), (106.0, 36.0), (118.0, 24.0)] {
        a.line(30.0, y, 30.0 + w, y, 2.0, 0xe9e4da);
    }
    for (i, (look, _)) in guests.iter().enumerate() {
        who(a.c, look, "", [180.0, 556.0][i % 2], 214.0, 124.0, air.t + i as f32 * 1.3);
    }
    let mut a = Art::new(a.c);
    for (i, x) in [180.0f32, 556.0].iter().enumerate() {
        a.rect(x - 5.0, 206.0, 10.0, 36.0, 2.0, 0x8a5a3c);
        // Granny Thistle's socks for chair legs.
        for d in [-54.0, 48.0] {
            a.rect(x + d, 208.0, 6.0, 36.0, 2.0, 0x8a5a3c);
            a.rect(x + d - 1.0, 235.0, 8.0, 10.0, 3.0, if d < 0.0 { 0xe2616a } else { 0x7cc68a });
        }
        a.oval(*x, 206.0, 76.0, 13.0, 0xd6a468);
        if let Some((_, served)) = guests.get(i) {
            a.oval(*x, 202.0, 24.0, 6.0, 0xffffff);
            if *served {
                a.blob((x - 15.0, 201.0), &[(x - 13.0, 184.0, *x, 184.0), (x + 13.0, 184.0, x + 15.0, 201.0)], 0xf2c14e);
                for j in 0..3 {
                    let p = (air.t * 0.35 + j as f32 / 3.0).fract();
                    let (hx, hy, r) = (x + 34.0 + (p * 5.0).sin() * 6.0 + j as f32 * 7.0, 150.0 - p * 60.0, 5.0 * (1.0 - p * 0.4));
                    a.edge = None;
                    a.dot(hx - r * 0.5, hy, r * 0.7, 0xf08fae);
                    a.dot(hx + r * 0.5, hy, r * 0.7, 0xf08fae);
                    a.poly(&[(hx - r * 1.1, hy + r * 0.2), (hx + r * 1.1, hy + r * 0.2), (hx, hy + r * 1.5)], 0xf08fae);
                    a = Art::new(a.c);
                }
            }
            a.rect(x + 34.0, 190.0, 15.0, 13.0, 4.0, 0x7db7dd);
        }
    }
}

fn train(a: &mut Art, x: f32, y: f32, t: f32, moving: bool) {
    let shake = if moving { (t * 22.0).sin() * 0.8 } else { 0.0 };
    for i in 0..5 {
        let p = (t * if moving { 0.7 } else { 0.25 } + i as f32 / 5.0).fract();
        a.c.draw_ellipse_center(x + 98.0 - p * if moving { 90.0 } else { 16.0 }, y - 74.0 - p * 34.0, 6.0 + p * 13.0, 5.0 + p * 10.0, Some(&Brush::Solid(alpha(0xffffff, (170.0 * (1.0 - p)) as u8))), None);
    }
    for i in 0..2 {
        let wx = x - 250.0 + i as f32 * 130.0;
        a.rect(wx, y - 58.0 + shake, 122.0, 46.0, 7.0, [0x4f9b6d, 0xe8b04a][i]);
        for j in 0..3 {
            a.rect(wx + 10.0 + j as f32 * 37.0, y - 50.0 + shake, 28.0, 20.0, 4.0, 0xffe6a8);
        }
        a.rect(wx - 3.0, y - 62.0 + shake, 128.0, 7.0, 3.0, 0xfff6e4);
        a.rect(wx + 120.0, y - 20.0, 12.0, 5.0, 1.0, 0x4d4a5c);
    }
    a.rect(x + 12.0, y - 52.0 + shake, 104.0, 38.0, 12.0, 0xb5433f);
    a.rect(x + 10.0, y - 76.0 + shake, 46.0, 62.0, 6.0, 0xd9503f);
    a.rect(x + 18.0, y - 68.0 + shake, 28.0, 22.0, 4.0, 0xffe6a8);
    a.rect(x + 4.0, y - 82.0 + shake, 58.0, 8.0, 3.0, 0x4d4a5c);
    a.poly(&[(x + 88.0, y - 50.0 + shake), (x + 84.0, y - 74.0 + shake), (x + 110.0, y - 74.0 + shake), (x + 106.0, y - 50.0 + shake)], 0x4d4a5c);
    a.oval(x + 116.0, y - 34.0 + shake, 7.0, 7.0, 0xffe08a);
    a.poly(&[(x + 112.0, y - 14.0), (x + 134.0, y), (x + 104.0, y)], 0x4d4a5c);
    for wx in [-228.0, -152.0, -98.0, -22.0, 26.0, 60.0, 92.0] {
        a.oval(x + wx, y - 6.0, 11.0, 11.0, 0x4d4a5c);
        let p = if moving { t * 9.0 } else { 0.0 };
        a.line(x + wx - p.cos() * 7.0, y - 6.0 - p.sin() * 7.0, x + wx + p.cos() * 7.0, y - 6.0 + p.sin() * 7.0, 2.0, 0xd8d4e0);
    }
}

fn rails(a: &mut Art, air: &Air, y: f32) {
    let (x0, w) = air.span();
    let mut x = x0;
    while x < x0 + w {
        a.rect(x, y + 3.0, 16.0, 7.0, 1.0, 0x7a5236);
        x += 26.0;
    }
    a.line(x0, y + 2.0, x0 + w, y + 2.0, 3.0, 0x8d8a99);
}

pub(crate) fn station(c: &mut Canvas, air: &Air, waiting: bool) {
    let night = air.sky.night();
    land(c, air, 116.0);
    let mut a = Art::new(c);
    cottage(&mut a, 566.0, 176.0, 150.0, 82.0, 0xf4e2c0, 0xb5433f, night, air.t);
    a.oval(566.0, 86.0, 15.0, 15.0, 0xfff6e4);
    let now = air.sky.hour;
    for (turn, len, w) in [(now / 12.0, 7.0, 2.6), (now.fract(), 11.0, 1.8)] {
        let p = turn * TAU - PI / 2.0;
        a.line(566.0, 86.0, 566.0 + p.cos() * len, 86.0 + p.sin() * len, w, 0x44292f);
    }
    rails(&mut a, air, 206.0);
    if waiting {
        train(&mut a, 300.0, 208.0, air.t, false);
    }
    let (x0, w) = air.span();
    a.rect(x0 - 4.0, 220.0, w + 8.0, 34.0, 3.0, 0xcbbfae);
    a.rect(x0 - 4.0, 220.0, w + 8.0, 5.0, 1.0, 0xf5c542);
    let pm = furniture::render("t13_haltestellenschild", false, false);
    a.c.draw_pixmap_at(&pm, 640.0, 128.0, 82.0, 102.0, 1.0);
    who(a.c, REGULARS[4].look, "", 494.0, 240.0, 86.0, air.t + 0.8);
    
}

/// The view from the train. `p` runs from 0 (leaving) to 1 (home again).
pub(crate) fn ride(c: &mut Canvas, air: &Air, stop: usize, p: f32) {
    let north = stop == 4;
    let sky = Sky { hour: if north { 23.0 } else { 7.6 + p * 11.0 }, month: 6, moon: 0.3 };
    let theme = if north { ActiveTheme::Winter } else { ActiveTheme::Summer };
    draw_heaven(c, W, 150.0, theme, Fall::None, &sky, air.t);
    // Fast in the middle, slow at both ends.
    let run = (p - (p * TAU).sin() / TAU) * 5200.0;
    let mut a = Art::new(c);
    a.edge = None;
    let wrap = |i: usize, gap: f32, n: usize, k: f32| (i as f32 * gap - run * k).rem_euclid(gap * n as f32) - gap;
    let ground = [0x8fd2ec, 0x9bc46a, 0x5f9a58, 0xb9b6c4, 0xf2f6ff, 0xf0cf83][stop.min(5)];
    a.rect(0.0, 138.0, W, H, 0.0, ground);
    match stop {
        0 => {
            for i in 0..9 {
                let x = wrap(i, 110.0, 9, 0.25);
                a.c.draw_line(x, 152.0 + (i % 4) as f32 * 11.0, x + 34.0, 152.0 + (i % 4) as f32 * 11.0, Pen::round(alpha(0xffffff, 150), 2.4));
            }
            for i in 0..4 {
                let (x, y) = (wrap(i, 260.0, 4, 0.18), 150.0 + (air.t + i as f32).sin() * 2.0);
                a.poly(&[(x, y), (x + 46.0, y), (x + 36.0, y + 12.0), (x + 9.0, y + 12.0)], 0xb5433f);
                a.poly(&[(x + 22.0, y - 3.0), (x + 22.0, y - 40.0), (x + 46.0, y - 6.0)], 0xffffff);
                a.poly(&[(x + 18.0, y - 3.0), (x + 18.0, y - 32.0), (x + 2.0, y - 6.0)], 0xfff0d8);
            }
        }
        1 => {
            for i in 0..5 {
                let (x, h) = (wrap(i, 230.0, 5, 0.12), 86.0 + (i % 3) as f32 * 20.0);
                a.poly(&[(x - 60.0, 146.0), (x + 60.0, 146.0 - h), (x + 180.0, 146.0)], 0x8f8fb4);
                a.poly(&[(x + 38.0, 146.0 - h * 0.82), (x + 60.0, 146.0 - h), (x + 82.0, 146.0 - h * 0.82), (x + 68.0, 146.0 - h * 0.74), (x + 58.0, 146.0 - h * 0.8), (x + 48.0, 146.0 - h * 0.74)], 0xffffff);
            }
            for i in 0..8 {
                let x = wrap(i, 130.0, 8, 0.45);
                a.poly(&[(x, 172.0), (x + 15.0, 118.0), (x + 30.0, 172.0)], 0x4f8a5c);
            }
        }
        2 => {
            for (k, n, h, y) in [(0.2, 0x4f8a5cu32, 70.0, 150.0), (0.42, 0x3f774c, 96.0, 176.0)] {
                for i in 0..14 {
                    let x = wrap(i, 66.0, 14, k);
                    a.rect(x + 13.0, y - 12.0, 7.0, 20.0, 1.0, 0x7a4630);
                    a.poly(&[(x - 8.0, y - 8.0), (x + 16.0, y - h), (x + 40.0, y - 8.0)], n);
                    a.poly(&[(x - 2.0, y - h * 0.45), (x + 16.0, y - h - 12.0), (x + 34.0, y - h * 0.45)], n);
                }
            }
            for i in 0..5 {
                let x = wrap(i, 210.0, 5, 0.8);
                a.oval(x, 196.0, 13.0, 8.0, 0xd9503f);
                a.rect(x - 4.0, 197.0, 8.0, 13.0, 3.0, 0xfff0d8);
            }
        }
        3 => {
            for (k, n, y) in [(0.1, 0x9aa0c0u32, 146.0), (0.28, 0x6f769c, 168.0)] {
                for i in 0..13 {
                    let (x, h) = (wrap(i, 78.0, 13, k), 50.0 + ((i * 37) % 60) as f32);
                    a.rect(x, y - h, 62.0, h + 30.0, 2.0, n);
                    for w in 0..6 {
                        a.rect(x + 9.0 + (w % 3) as f32 * 17.0, y - h + 10.0 + (w / 3) as f32 * 20.0, 9.0, 11.0, 1.0, if (w + i) % 3 == 0 { 0xfff0b0 } else { 0xc7d3ea });
                    }
                }
            }
        }
        4 => {
            for (i, n) in [0x7ff0c0u32, 0x6fd3f0, 0xc49af2].iter().enumerate() {
                let y = 34.0 + i as f32 * 17.0;
                let mut path = CurvePath::from_point(-20.0, y);
                for s in 0..6 {
                    let x = s as f32 * 130.0;
                    let up = (air.t * 0.6 + s as f32 + i as f32).sin() * 20.0;
                    path.quad_to(x + 45.0, y - 16.0 + up, x + 110.0, y + up * 0.4);
                }
                a.c.draw_path(&path, None, Some(Pen::round(alpha(*n, 80), 20.0)));
                a.c.draw_path(&path, None, Some(Pen::round(alpha(*n, 130), 7.0)));
            }
            for i in 0..8 {
                let x = wrap(i, 130.0, 8, 0.3);
                a.poly(&[(x, 168.0), (x + 18.0, 112.0), (x + 36.0, 168.0)], 0x4a6a86);
                a.poly(&[(x + 9.0, 140.0), (x + 18.0, 110.0), (x + 27.0, 140.0)], 0xf2f6ff);
            }
        }
        _ => {
            for i in 0..6 {
                let x = wrap(i, 190.0, 6, 0.15);
                a.oval(x + 80.0, 150.0, 130.0, 26.0, 0xe6bd6c);
            }
            for i in 0..6 {
                let x = wrap(i, 180.0, 6, 0.45);
                a.rect(x, 126.0, 13.0, 52.0, 6.0, 0x5fa866);
                a.rect(x - 14.0, 138.0, 9.0, 20.0, 4.0, 0x5fa866);
                a.rect(x - 9.0, 151.0, 12.0, 8.0, 3.0, 0x5fa866);
                a.rect(x + 18.0, 132.0, 9.0, 18.0, 4.0, 0x5fa866);
                a.rect(x + 10.0, 144.0, 12.0, 8.0, 3.0, 0x5fa866);
            }
        }
    }
    // Poles rush past in front.
    for i in 0..4 {
        let x = wrap(i, 330.0, 4, 1.0);
        a.rect(x, 20.0, 7.0, 210.0, 2.0, 0x7a5236);
        a.rect(x - 15.0, 32.0, 37.0, 5.0, 2.0, 0x7a5236);
    }
    // Inside: window frame, sill and Kylie with her nose at the glass.
    let mut a = Art::new(a.c);
    let wood = 0x8f5a36;
    // The wagon goes on to both sides: panels, seats and little lamps.
    let (x0, _) = air.span();
    for (x, w) in [(x0 - 4.0, -x0), (W + 4.0, -x0 + 4.0)] {
        if w > 4.0 {
            a.rect(x, 0.0, w, H, 0.0, 0xb98a63);
            for i in 0..(w / 60.0) as i32 {
                a.rect(x + 8.0 + i as f32 * 60.0, 26.0, 46.0, 104.0, 5.0, 0xc79a6c);
                a.rect(x + 6.0 + i as f32 * 60.0, 150.0, 52.0, 76.0, 12.0, 0xb5433f);
                a.glow(x + 31.0 + i as f32 * 60.0, 40.0, 26.0, 0xffe0a0, 120);
            }
        }
    }
    a.rect(x0 - 6.0, -6.0, W - 2.0 * x0 + 12.0, 24.0, 2.0, wood);
    a.rect(-6.0, 206.0, W + 12.0, 50.0, 2.0, wood);
    for x in [-6.0, 348.0, 698.0] {
        a.rect(x, 6.0, 26.0, 214.0, 2.0, wood);
    }
    a.rect(-6.0, 200.0, W + 12.0, 11.0, 3.0, 0xc79a6c);
    for x in [20.0, 372.0] {
        a.rect(x, 14.0, 30.0, 122.0, 8.0, 0xb5433f);
        a.rect(x + 296.0, 14.0, 30.0, 122.0, 8.0, 0xb5433f);
    }
    a.rect(470.0, 178.0, 62.0, 24.0, 4.0, 0xd6a468);
    a.oval(488.0, 178.0, 10.0, 8.0, 0xf0843c);
    a.oval(510.0, 178.0, 10.0, 8.0, 0xe2616a);
}

pub(crate) fn fair(c: &mut Canvas, air: &Air) {
    let night = air.sky.night();
    land(c, air, 128.0);
    let mut a = Art::new(c);
    wheel(&mut a, 560.0, 104.0, 84.0, air.t, night);
    for (x, n) in [(110.0, 0xe2616au32), (270.0, 0x5aa7dc)] {
        a.poly(&[(x - 64.0, 200.0), (x - 54.0, 140.0), (x, 78.0), (x + 54.0, 140.0), (x + 64.0, 200.0)], 0xfff6e8);
        for s in [-1.0, 1.0] {
            a.poly(&[(x + s * 64.0, 200.0), (x + s * 54.0, 140.0), (x, 78.0), (x + s * 27.0, 140.0), (x + s * 32.0, 200.0)], n);
        }
        a.poly(&[(x - 18.0, 200.0), (x, 146.0), (x + 18.0, 200.0)], 0x5b3440);
        let f = (air.t * 3.0 + x).sin() * 3.0;
        a.line(x, 78.0, x, 58.0, 2.0, 0x8a5a3c);
        a.poly(&[(x, 58.0), (x + 20.0, 62.0 + f), (x, 68.0)], 0xf5c542);
    }
    garland(&mut a, air, 24.0, &[0xffd75e, 0xf28a8a, 0x8fd3f5, 0x9be0a4], night);
    for (kind, x) in [("f_ballons", 356.0), ("f_teddy", 430.0)] {
        a.c.draw_pixmap_at(&furniture::render(kind, false, false), x, 112.0, 80.0, 100.0, 1.0);
    }
    who(a.c, REGULARS[2].look, "", 190.0, 240.0, 92.0, air.t + 0.4);
    
}

/// Throwing at cans: `aim` from -1 to 1; `thrown` = (seconds since the throw, where it lands).
pub(crate) fn cans(c: &mut Canvas, air: &Air, aim: f32, thrown: Option<(f32, f32)>) {
    inside(c, air, 0xd98a7a, 0x8a5a3c);
    let mut a = Art::new(c);
    let (x0, w) = air.span();
    for i in (x0 / 48.0).floor() as i32..((x0 + w) / 48.0).ceil() as i32 {
        a.rect(i as f32 * 48.0, 0.0, 48.0, 26.0, 8.0, if i % 2 == 0 { 0xe2616a } else { 0xfff6e8 });
    }
    a.rect(230.0, 158.0, 260.0, 12.0, 3.0, 0xd6a468);
    let hit = thrown.map(|(age, off)| ((age - 0.45).max(0.0), village::cans_hit(off)));
    // Six cans: three, two, one. The upper ones fall first.
    let mut n = 0;
    for (row, count) in [(2usize, 1usize), (1, 2), (0, 3)] {
        for i in 0..count {
            let (x, y) = (360.0 + (i as f32 - (count as f32 - 1.0) / 2.0) * 46.0, 158.0 - 42.0 * row as f32);
            let down = hit.filter(|(_, k)| n < *k).map_or(0.0, |h| h.0);
            let side = if (n + i) % 2 == 0 { 1.0 } else { -1.0 };
            a.c.save();
            a.c.translate(x + side * down * 130.0, y - 20.0 - down * 90.0 + down * down * 420.0);
            a.c.rotate_deg(side * down * 420.0);
            a.rect(-19.0, -20.0, 38.0, 40.0, 5.0, [0x5aa7dc, 0xf5c542, 0x7cc68a][n % 3]);
            a.rect(-19.0, -7.0, 38.0, 13.0, 0.0, 0xfff6e8);
            a.dot(0.0, -0.5, 4.0, 0xe2616a);
            a.c.restore();
            n += 1;
        }
    }
    let x = 360.0 + aim * 210.0;
    match thrown {
        None => {
            // A swinging mark shows where the ball would go.
            a.c.draw_ellipse_center(x, 118.0, 19.0, 19.0, None, Some(Pen::round(col(0xfff0a8), 4.0)));
            a.line(x - 27.0, 118.0, x + 27.0, 118.0, 2.0, 0xfff0a8);
            a.line(x, 91.0, x, 145.0, 2.0, 0xfff0a8);
            a.oval(150.0, 206.0, 13.0, 13.0, 0xe2616a);
        }
        Some((age, off)) => {
            let k = (age / 0.45).min(1.0);
            let (bx, by) = (150.0 + (360.0 + off * 210.0 - 150.0) * k, 206.0 - 88.0 * k - (k * PI).sin() * 66.0);
            if age < 1.1 {
                a.oval(bx, by + (age - 0.45).max(0.0) * 170.0, 13.0 - 3.0 * k, 13.0 - 3.0 * k, 0xe2616a);
            }
        }
    }
}

/// Shell game: `at` = place (0..=2, in between while moving) and dip of each cup, `lift` = how far the
/// cups are raised, the ball lies under cup `ball`.
pub(crate) fn cups(c: &mut Canvas, air: &Air, at: [(f32, f32); 3], lift: [f32; 3], ball: usize) {
    inside(c, air, 0x8c7ab8, 0x6e4c38);
    let mut a = Art::new(c);
    let (x0, w) = air.span();
    for i in (x0 / 48.0).floor() as i32..((x0 + w) / 48.0).ceil() as i32 {
        a.rect(i as f32 * 48.0, 0.0, 48.0, 26.0, 8.0, if i % 2 == 0 { 0x5b4a8a } else { 0xf5c542 });
    }
    a.rect(190.0, 186.0, 470.0, 18.0, 6.0, 0xb5433f);
    a.rect(214.0, 204.0, 422.0, 46.0, 2.0, 0x8f3632);
    who(a.c, REGULARS[4].look, "", 425.0, 186.0, 112.0, air.t);
    let mut a = Art::new(a.c);
    let x_of = |p: f32| 285.0 + p * 140.0;
    if lift.iter().any(|l| *l > 0.02) {
        a.oval(x_of(at[ball].0), 175.0, 11.0, 11.0, 0xe2616a);
        a.dot(x_of(at[ball].0) - 3.0, 171.0, 3.0, 0xffffff);
    }
    for i in 0..3 {
        // Cups on the move pass in front of or behind each other.
        let y = 186.0 - lift[i] * 46.0 + at[i].1 * 12.0;
        let x = x_of(at[i].0);
        a.poly(&[(x - 24.0, y - 58.0), (x + 24.0, y - 58.0), (x + 34.0, y), (x - 34.0, y)], 0xf5c542);
        a.rect(x - 37.0, y - 9.0, 74.0, 10.0, 4.0, 0xe8954a);
        a.star(x, y - 34.0, 11.0, 0xfff6e4);
    }
}

/// The rehearsal. `step` = the beat that sounds right now and which of the four play.
pub(crate) fn band(c: &mut Canvas, air: &Air, step: Option<(usize, [bool; 4])>) {
    inside(c, air, 0x6a5a96, 0x8a5a3c);
    let mut a = Art::new(c);
    for (x, n) in [(140.0, 0xf5c542u32), (360.0, 0xf08fae), (580.0, 0x8fd3f5)] {
        let sway = (air.t * 0.7 + x).sin() * 26.0;
        a.c.draw_polygon(&[(x - 8.0, 0.0), (x + 8.0, 0.0), (x + 70.0 + sway, 220.0), (x - 70.0 + sway, 220.0)], Some(&Brush::Solid(alpha(n, 46))), None);
        a.rect(x - 14.0, -4.0, 28.0, 18.0, 4.0, 0x3a3348);
    }
    a.rect(60.0, 214.0, 600.0, 14.0, 3.0, 0xb98250);
    let on = |i: usize| step.is_some_and(|s| s.1[i]);
    let up = |i: usize| if on(i) { 9.0 } else { 0.0 };
    // Drum, bass, melody, bells: Kylie, Mr Button, Mrs Mist, June.
    who(a.c, REGULARS[1].look, "", 270.0, 216.0 - up(1), 118.0, air.t + 0.6);
    who(a.c, REGULARS[0].look, "", 440.0, 216.0 - up(2), 118.0, air.t + 1.1);
    who(a.c, REGULARS[2].look, "", 590.0, 216.0 - up(3), 110.0, air.t + 1.9);
    let mut a = Art::new(a.c);
    a.oval(150.0, 200.0, 32.0, 28.0, 0xe2616a);
    a.oval(150.0, 200.0, 24.0, 21.0, 0xfff6e8);
    a.star(150.0, 200.0, if on(0) { 15.0 } else { 9.0 }, 0xf5c542);
    a.oval(302.0, 196.0, 17.0, 22.0, 0xc4703c);
    a.oval(302.0, 176.0, 12.0, 15.0, 0xc4703c);
    a.line(302.0, 178.0, 302.0, 118.0, 5.0, 0x5b3440);
    a.oval(302.0, 192.0, 5.0, 5.0, 0x44292f);
    a.rect(462.0, 178.0, 64.0, 18.0, 3.0, 0xfff6e8);
    for i in 0..5 {
        a.rect(469.0 + i as f32 * 11.0, 178.0, 5.0, 10.0, 1.0, 0x44292f);
    }
    a.line(478.0, 196.0, 466.0, 214.0, 3.0, 0x44292f);
    a.line(510.0, 196.0, 522.0, 214.0, 3.0, 0x44292f);
    for i in 0..3 {
        a.poly(&[(610.0 + i as f32 * 20.0, 182.0), (605.0 + i as f32 * 20.0, 198.0), (623.0 + i as f32 * 20.0, 198.0), (618.0 + i as f32 * 20.0, 182.0)], 0xf5c542);
    }
    for (i, x) in [150.0f32, 302.0, 494.0, 640.0].iter().enumerate() {
        if on(i) {
            let k = (air.t * 1.7 + i as f32 * 0.31).fract();
            let (nx, ny) = (x + (k * 6.0).sin() * 9.0, 120.0 - k * 70.0);
            a.oval(nx, ny, 5.0, 4.0, 0xffffff);
            a.line(nx + 4.4, ny, nx + 4.4, ny - 16.0, 2.0, 0xffffff);
        }
    }
}

/// A festival evening: everybody is there.
pub(crate) fn feast(c: &mut Canvas, air: &Air, which: usize) {
    let f = &village::FEASTS[which.min(5)];
    let (theme, fall, month) = match f.event {
        "spring" => (ActiveTheme::Spring, Fall::Petals, 5),
        "summer" => (ActiveTheme::Summer, Fall::None, 7),
        "autumn" => (ActiveTheme::Autumn, Fall::Leaves, 10),
        "halloween" => (ActiveTheme::Halloween, Fall::Leaves, 10),
        _ => (ActiveTheme::Winter, Fall::Snow, 12),
    };
    let hour = if f.event == "spring" { 15.0 } else { 21.6 };
    let sky = Sky { hour, month, moon: 0.45 };
    let air = &Air { t: air.t, theme, fall, sky, worn: air.worn.clone(), ext: air.ext, lit: air.lit };
    let (x0, w) = air.span();
    land(c, air, 128.0);
    let night = sky.night();
    let mut a = Art::new(c);
    cottage(&mut a, 80.0, 168.0, 104.0, 60.0, 0xf6c84c, 0x4f7ea8, night, air.t);
    cottage(&mut a, 640.0, 168.0, 104.0, 60.0, 0xe9c6cf, 0x7d5aa0, night, air.t);
    if f.event == "new_year" {
        a.edge = None;
        for i in 0..5 {
            let life = (air.t * 0.32 + i as f32 * 0.21).fract();
            let (x, y) = (x0 + w * (0.1 + 0.2 * i as f32), 40.0 + ((i * 47) % 50) as f32);
            for s in 0..14 {
                let p = s as f32 * TAU / 14.0;
                let r = 58.0 * life.powf(0.5);
                a.c.draw_ellipse_center(x + p.cos() * r, y + p.sin() * r + life * life * 16.0, 4.4 * (1.0 - life), 4.4 * (1.0 - life), Some(&Brush::Solid(col([0xffd75e, 0xf28a8a, 0x8fd3f5, 0x9be0a4, 0xc9a6ee][i]))), None);
            }
        }
        a = Art::new(a.c);
    }
    let colors: &[u32] = match f.event {
        "spring" => &[0xffc4d8, 0xfff3f7, 0xffe08a],
        "halloween" => &[0xf0843c, 0xb79ae0],
        "autumn" => &[0xf0843c, 0xf5c542, 0xc4502c],
        _ => &[0xffd75e, 0xf28a8a, 0x8fd3f5, 0x9be0a4],
    };
    garland(&mut a, air, 22.0, colors, night);
    let pm = furniture::render(f.memento, false, false);
    a.c.draw_pixmap_at(&pm, 336.0, 62.0, 128.0, 160.0, 1.0);
    if night {
        a.glow(400.0, 170.0, 190.0, 0xffcf7a, 80);
    }
    // Everyone hops in their own time.
    for (i, r) in REGULARS.iter().enumerate() {
        let x = [52.0, 122.0, 194.0, 514.0, 592.0, 664.0][i];
        let hop = (air.t * 3.4 + i as f32 * 1.3).sin().max(0.0) * 9.0;
        who(a.c, r.look, "", x, 232.0 - hop, 84.0, air.t + i as f32);
    }
    draw_fall(a.c, W, H, fall, air.t);
}

/// A remembered dream, large above her on a quiet night.
pub(crate) fn dream_night(c: &mut Canvas, air: &Air, id: Option<&'static str>) {
    let night = Air { sky: Sky { hour: 23.5, ..air.sky }, ..air.clone() };
    land(c, &night, 150.0);
    let mut a = Art::new(c);
    let (x0, w) = air.span();
    for i in 0..(w / 30.0) as i32 {
        let k = (air.t * 0.12 + i as f32 * 0.37).fract();
        a.glow(x0 + i as f32 * 30.0, 210.0 - k * 60.0, 5.0, 0xfff0a0, ((k * PI).sin() * 200.0) as u8);
    }
    let Some(id) = id else { return };
    let mut pm = Pixmap::new(DW as u32 * 3, DH as u32 * 3).expect("fixed size");
    let mut pc = Canvas::new(&mut pm);
    pc.scale(3.0, 3.0);
    dream(&mut pc, id, air.t);
    drop(pc);
    a.c.draw_pixmap_at(&pm, 360.0 - DW * 0.5, 2.0 + (air.t * 0.8).sin() * 2.0, DW, DH, 1.0);
}

/// A dream in its bubble. The corners stay clear, so it can float above her on the desktop.
pub(crate) fn dream(c: &mut Canvas, id: &str, t: f32) {
    let (cx, cy) = (DW / 2.0, DH / 2.0);
    let mut a = Art::new(c);
    a.edge = None;
    // Slowly breathing cloud, then the picture in the middle of it.
    for i in 0..14 {
        let p = i as f32 * TAU / 14.0;
        let r = 21.0 + (t * 0.9 + i as f32 * 1.9).sin() * 2.0;
        a.c.draw_ellipse_center(cx + p.cos() * 86.0, cy + p.sin() * 52.0, r, r * 0.95, Some(&Brush::Solid(alpha(0xffffff, 240))), None);
    }
    a.oval(cx, cy, 92.0, 58.0, 0xffffff);
    let mut clip = CurvePath::new();
    clip.add_ellipse(RectF::new(cx - 86.0, cy - 53.0, 172.0, 106.0));
    a.c.save();
    a.c.set_clip_path(&clip);
    let night = !matches!(id, "garden" | "kitchen" | "sheep");
    let (top, low) = match id {
        "you" => (0xffd9b8, 0xffeedd),
        _ if night => (0x2a2f63, 0x6a62a8),
        _ => (0xa9d8f5, 0xf5ecff),
    };
    a.c.draw_rect(RectF::new(0.0, 0.0, DW, DH), Some(&Brush::Linear { x0: 0.0, y0: 20.0, x1: 0.0, y1: DH - 20.0, stops: vec![(0.0, col(top)), (1.0, col(low))] }), None);
    if night && id != "you" {
        for i in 0..16 {
            let (x, y) = (30.0 + ((i * 53) % 160) as f32, 26.0 + ((i * 31) % 70) as f32);
            a.dot(x, y, 0.8 + 0.8 * (t * 1.5 + i as f32).sin().abs(), 0xfff6d0);
        }
    }
    a = Art::new(a.c);
    let cloud = |a: &mut Art, x: f32, y: f32, s: f32| {
        a.edge = None;
        for (dx, dy, r) in [(-14.0, 2.0, 10.0), (0.0, -4.0, 14.0), (15.0, 2.0, 11.0), (0.0, 5.0, 12.0)] {
            a.oval(x + dx * s, y + dy * s, r * s, r * 0.8 * s, 0xfffaff);
        }
        a.outline();
    };
    let air = Air { t, theme: ActiveTheme::StarryNight, fall: Fall::None, sky: Sky { hour: 0.0, month: 6, moon: 0.5 }, worn: String::new(), ext: 0.0, lit: false };
    match id {
        "fish" => {
            for i in 0..5 {
                let s = 10.0 + (i % 3) as f32 * 4.0;
                let x = (i as f32 * 53.0 + t * (13.0 + i as f32 * 2.0)) % 230.0 - 5.0;
                fish(&mut a, x, 42.0 + i as f32 * 15.0 + (t * 1.6 + i as f32).sin() * 5.0, s, fish_color(["fish:sun", "fish:blossom", "fish:moon", "fish:silver", "fish:star"][i]), t);
            }
            cloud(&mut a, 62.0, 112.0, 1.4);
            cloud(&mut a, 160.0, 116.0, 1.6);
            kylie(a.c, &air, 110.0, 122.0 + (t * 1.2).sin() * 2.0, 50.0);
        }
        "train" => {
            a.oval(158.0, 48.0, 19.0, 19.0, 0xfff0c0);
            for (x, y, r) in [(152.0, 43.0, 4.0), (164.0, 54.0, 3.0)] { a.dot(x, y, r, 0xf0d99a); }
            // Rails climb to the moon; the train goes round and round on them.
            let mut p = CurvePath::from_point(20.0, 118.0);
            p.quad_to(110.0, 122.0, 150.0, 60.0);
            a.c.draw_path(&p, None, Some(Pen::round(col(0xd8d4f2), 3.0)));
            let k = (t * 0.09).fract();
            for i in 0..3 {
                let ((x, y), _) = p.point_and_angle_at_percent((k - i as f32 * 0.13).rem_euclid(1.0));
                a.rect(x - 9.0, y - 15.0, 18.0, 13.0, 4.0, [0xd9503f, 0xf5c542, 0x7cc68a][i]);
                a.rect(x - 5.0, y - 12.0, 9.0, 6.0, 2.0, 0xfff0b0);
            }
            cloud(&mut a, 58.0, 122.0, 1.5);
        }
        "garden" => {
            a.rect(0.0, 104.0, DW, 50.0, 0.0, 0x8fce7a);
            for (x, h, i) in [(58.0, 66.0, 0), (112.0, 84.0, 1), (166.0, 60.0, 2)] {
                let sway = (t + i as f32).sin() * 2.0;
                for d in [-10.0, 0.0, 10.0] { a.line(x, 110.0 - h, x + d + sway, 94.0 - h, 4.0, 0x5fa866); }
                a.blob((x - 18.0, 112.0 - h), &[(x, 100.0 - h, x + 18.0, 112.0 - h), (x + 16.0, 120.0, x, 126.0), (x - 16.0, 120.0, x - 18.0, 112.0 - h)], 0xf0843c);
                a.rect(x - 7.0, 98.0, 14.0, 18.0, 6.0, 0x8a4a2c);
                a.oval(x, 86.0, 5.0, 5.0, 0xfff0b0);
            }
            kylie(a.c, &air, 86.0, 126.0, 42.0);
        }
        "kitchen" => {
            for i in 0..8 {
                let (x, y) = (34.0 + (i * 47 % 156) as f32, (i as f32 * 37.0 + t * 22.0) % 130.0);
                a.oval(x, y, 13.0, 5.0 + (t * 2.0 + i as f32).sin().abs() * 3.0, 0xe9ae5e);
                a.oval(x, y - 1.6, 9.0, 3.0, 0xf7d08a);
                a.rect(x - 3.0, y - 4.5, 6.0, 4.0, 1.0, 0xfff3a8);
            }
            kylie(a.c, &air, 110.0, 126.0, 62.0);
        }
        "stage" => {
            for x in [70.0, 150.0] {
                a.c.draw_polygon(&[(x, 14.0), (110.0 + 26.0, 112.0), (110.0 - 26.0, 112.0)], Some(&Brush::Solid(alpha(0xfff0b0, 60))), None);
            }
            a.rect(56.0, 100.0, 108.0, 12.0, 3.0, 0xb5673f);
            kylie(a.c, &air, 110.0, 103.0 - (t * 4.0).sin().abs() * 5.0, 56.0);
            let mut a = Art::new(a.c);
            for i in 0..7 {
                a.star(40.0 + i as f32 * 23.0, 121.0 - (t * 5.0 + i as f32).sin().abs() * 4.0, 7.0, 0xffe08a);
            }
        }
        "wool" => {
            let (x, y) = (146.0, 54.0);
            a.oval(x, y, 23.0, 23.0, 0xf5b8c8);
            for i in 0..5 {
                a.c.draw_arc_qt(RectF::new(x - 21.0 + i as f32 * 2.0, y - 18.0 + i as f32 * 3.0, 42.0 - i as f32 * 4.0, 32.0), ((t * 12.0) as i32 + i * 40) * 16, 130 * 16, Pen::round(col(0xe08aa4), 2.0));
            }
            let sway = (t * 1.3).sin() * 8.0;
            let mut p = CurvePath::from_point(x - 16.0, y + 16.0);
            p.cubic_to(112.0, 84.0, 100.0 + sway, 74.0, 92.0 + sway, 96.0);
            a.c.draw_path(&p, None, Some(Pen::round(col(0xf5b8c8), 2.4)));
            kylie(a.c, &air, 78.0, 124.0 - (t * 2.6).sin().abs() * 6.0, 58.0);
        }
        "sheep" => {
            a.rect(0.0, 100.0, DW, 60.0, 0.0, 0x9ed68a);
            for x in [100.0, 122.0] { a.rect(x, 82.0, 5.0, 26.0, 2.0, 0xb98250); }
            for y in [88.0, 97.0] { a.rect(92.0, y, 44.0, 4.0, 1.0, 0xb98250); }
            for i in 0..3 {
                let k = (t * 0.16 + i as f32 / 3.0).fract();
                let (x, up) = (10.0 + k * 200.0, ((k - 0.33) / 0.34).clamp(0.0, 1.0));
                let y = 100.0 - (up * PI).sin() * 34.0;
                for d in [-6.0, 5.0] { a.line(x + d, y + 4.0, x + d, y + 12.0, 3.0, 0x5b4a45); }
                cloud(&mut a, x, y, 0.7);
                a.oval(x + 14.0, y - 3.0, 5.5, 5.0, 0x5b4a45);
                a.dot(x + 16.0, y - 4.0, 1.2, 0xffffff);
            }
        }
        _ => {
            // Just a hand, petting.
            a.glow(110.0, 76.0, 74.0, 0xffffff, 150);
            kylie(a.c, &air, 104.0, 126.0, 78.0);
            let mut a = Art::new(a.c);
            let x = 106.0 + (t * 1.5).sin() * 13.0;
            a.rect(x + 14.0, 32.0, 62.0, 19.0, 9.0, 0x8fb4dc);
            a.oval(x + 10.0, 44.0, 17.0, 11.0, 0xf6cfae);
            for i in 0..4 { a.oval(x - 5.0 + i as f32 * 6.0, 52.0 + (i % 2) as f32, 4.0, 7.0, 0xf6cfae); }
            for i in 0..3 {
                let k = (t * 0.3 + i as f32 / 3.0).fract();
                a.dot(56.0 + i as f32 * 6.0, 78.0 - k * 34.0, 3.4 * (1.0 - k), 0xf08fae);
                a.dot(60.0 + i as f32 * 6.0, 78.0 - k * 34.0, 3.4 * (1.0 - k), 0xf08fae);
            }
        }
    }
    c.restore();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every picture draws at every hour and in every state, and moves (or stands still on request).
    #[test]
    fn all_places_can_be_drawn() {
        let dir = std::env::var("DESKTOPCAT_SHEET").ok();
        let air = |t: f32, hour: f32| Air { t, theme: ActiveTheme::Summer, fall: Fall::None, sky: Sky { hour, month: 7, moon: 0.2 }, worn: String::new(), ext: 160.0, lit: hour > 23.0 };
        let beds: Vec<_> = (0..6).map(|i| Some((i, [0.05, 1.0, 1.0, 1.0, 0.6, 1.0][i], i % 2 == 0))).collect();
        let draw = |name: &str, f: &dyn Fn(&mut Canvas)| {
            let mut pm = Pixmap::new(W as u32 + 320, H as u32).unwrap();
            // A wallpaper to stand on; the places leave their sky to it.
            pm.fill(col(0x5f7f9c));
            let mut c = Canvas::new(&mut pm);
            c.translate(160.0, 0.0);
            f(&mut c);
            drop(c);
            if let Some(d) = &dir {
                std::fs::write(format!("{d}/v_{name}.png"), pm.encode_png().unwrap()).unwrap();
            }
            pm.data().to_vec()
        };
        let (day, eve) = (air(2.0, 13.0), air(2.4, 22.5));
        let mut seen = std::collections::HashSet::new();
        for (name, pic) in [
            ("map", draw("map", &|c| map(c, &day, Some(1), &[true, false, false, false, false, true, false, false, false], true))),
            ("map_night", draw("map_night", &|c| map(c, &eve, None, &[false; 9], true))),
            ("market", draw("market", &|c| market(c, &day))),
            ("beach", draw("beach", &|c| beach(c, &day, Line::Waiting))),
            ("beach_bite", draw("beach_bite", &|c| beach(c, &eve, Line::Bite))),
            ("beach_up", draw("beach_up", &|c| beach(c, &day, Line::Up("fish:sun", 2.0)))),
            ("tower", draw("tower", &|c| tower(c, &day, true))),
            ("tower_lit", draw("tower_lit", &|c| tower(c, &air(2.0, 23.5), false))),
            ("beach_lit", draw("beach_lit", &|c| beach(c, &air(2.0, 23.5), Line::In))),
            ("talking", draw("talking", &|c| talking(c, 300.0, 120.0, 1.0))),
            ("beach_in", draw("beach_in", &|c| beach(c, &day, Line::In))),
            ("garden", draw("garden", &|c| garden(c, &day, &beds, Some(2)))),
            ("kitchen", draw("kitchen", &|c| kitchen(c, &day, Some(1.0)))),
            ("cafe", draw("cafe", &|c| cafe(c, &day, &[(REGULARS[0].look, true), (REGULARS[1].look, false)]))),
            ("station", draw("station", &|c| station(c, &day, true))),
            ("fair", draw("fair", &|c| fair(c, &eve))),
            ("cans", draw("cans", &|c| cans(c, &day, 0.3, None))),
            ("cans_hit", draw("cans_hit", &|c| cans(c, &day, 0.0, Some((0.7, 0.05))))),
            ("cups", draw("cups", &|c| cups(c, &day, [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)], [1.0, 0.0, 0.0], 0))),
            ("band", draw("band", &|c| band(c, &day, Some((0, [true, false, true, true]))))),
        ] {
            assert!(seen.insert(pic), "{name}");
        }
        draw("dream_night", &|c| dream_night(c, &eve, Some("train")));
        for s in 0..6 {
            assert!(seen.insert(draw(&format!("ride{s}"), &|c| ride(c, &day, s, 0.4))));
            assert!(seen.insert(draw(&format!("feast{s}"), &|c| feast(c, &day, s))));
        }
        let mut dreams = std::collections::HashSet::new();
        for d in &village::DREAMS {
            for t in [0.5, 3.0] {
                let mut pm = Pixmap::new(DW as u32, DH as u32).unwrap();
                dream(&mut Canvas::new(&mut pm), d.id, t);
                assert_eq!(pm.pixel(0, 0).unwrap().alpha(), 0, "corners stay clear");
                if let Some(dir) = &dir {
                    std::fs::write(format!("{dir}/d_{}.png", d.id), pm.encode_png().unwrap()).unwrap();
                }
                assert!(dreams.insert(pm.data().to_vec()), "{} moves", d.id);
            }
        }
    }
}
