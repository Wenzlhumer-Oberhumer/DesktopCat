//! The album of the year (8.0): every page is a little scene that plays once and then stays.
//! Pure drawing from the year, a page number and that page's own clock, so the album on the
//! desktop and the exported pictures are the same thing. No clips in here: the GPU has none.

use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use chrono::{Datelike, NaiveDate};
use tiny_skia::{Color, Pixmap, Transform};

use crate::dialogs::{bi, is_en};
use crate::game::review::{Chapter, Fact, Year};
use crate::gfx::text::{measure_text, wrap_text, FontStyle};
use crate::gfx::{Brush, Canvas, CurvePath, Pen, RectF};
use crate::windows::furniture_art::{alpha, col, Art, INK};
use crate::windows::village_art::who;

pub const W: f32 = 960.0;
pub const H: f32 = 600.0;
/// Page clock at which everything has arrived: exports and reduced motion show this moment.
pub const DONE: f32 = 40.0;

const PAPER: u32 = 0xfff8ea;
const ROSE: u32 = 0xe8698c;
const GOLD: u32 = 0xf2c14e;
const PLUM: u32 = 0x4a3560;
const SOFT: u32 = 0x8a7590;
const TINTS: [u32; 6] = [0xf08aa6, 0x7fbfe8, 0xf5b95f, 0x86c98a, 0xb59ae6, 0xf39a72];

pub struct Album {
    pub year: Year,
    pub chapters: Vec<Chapter>,
    /// Up to six pictures of the year, already small.
    pub photos: Vec<Pixmap>,
}

// ---------- time ----------

fn line_in(t: f32, start: f32, dur: f32) -> f32 {
    ((t - start) / dur).clamp(0.0, 1.0)
}

fn ease(t: f32, start: f32, dur: f32) -> f32 {
    let p = line_in(t, start, dur);
    p * p * (3.0 - 2.0 * p)
}

/// Shoots a little over the mark and settles.
fn pop(t: f32, start: f32, dur: f32) -> f32 {
    let p = line_in(t, start, dur);
    if p <= 0.0 {
        return 0.0;
    }
    let q = p - 1.0;
    1.0 + 2.7 * q * q * q + 1.7 * q * q
}

/// Falls and bounces.
fn drop_in(t: f32, start: f32, dur: f32) -> f32 {
    let p = line_in(t, start, dur);
    if p < 0.6 { (p / 0.6).powi(2) } else { 1.0 - 0.09 * ((p - 0.6) / 0.4 * PI).sin() }
}

/// A steady pseudo-random number for item `i`.
fn dice(i: usize, salt: u32) -> f32 {
    let mut x = (i as u32 + 1).wrapping_mul(2_654_435_761) ^ salt.wrapping_mul(97_531);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x & 0xffff) as f32 / 65_535.0
}

/// How long page `ch` plays before the album turns it.
pub fn seconds(ch: &Chapter, album: &Album) -> f32 {
    match ch {
        Chapter::Cover => 7.0,
        Chapter::Days => 11.0,
        Chapter::Photos => 5.0 + album.photos.len() as f32 * 1.1,
        Chapter::Moments(f) | Chapter::Village(f) | Chapter::Lights(f) => 6.5 + f.len() as f32 * 1.0,
        Chapter::Stars(_) => 10.0,
        Chapter::Letter => letter_seconds(&album.year) + 6.0,
        _ => 9.0,
    }
}

pub fn name(ch: &Chapter) -> &'static str {
    match ch {
        Chapter::Cover => bi("Umschlag", "Cover"),
        Chapter::Portrait => bi("Das bin ich", "This is me"),
        Chapter::Days => bi("Unsere Tage", "Our days"),
        Chapter::Months => bi("Durch die Monate", "Through the months"),
        Chapter::Moments(_) => bi("Kleine Momente", "Little moments"),
        Chapter::Village(_) => bi("Drüben im Dorf", "Over in the village"),
        Chapter::Lights(_) => bi("Lichter und Träume", "Lights and dreams"),
        Chapter::Photos => bi("Festgehalten", "Captured"),
        Chapter::Mail => bi("Post von Freunden", "Mail from friends"),
        Chapter::Family => bi("Alle zusammen", "All together"),
        Chapter::Stars(_) => bi("Unser Sternbild", "Our constellation"),
        Chapter::Letter => bi("Ein Brief für dich", "A letter for you"),
    }
}

// ---------- small tools ----------

fn fade(n: u32, a: f32) -> Color {
    alpha(n, (a.clamp(0.0, 1.0) * 255.0) as u8)
}

/// One centred line, made smaller until it fits into `max`.
fn say(c: &mut Canvas, style: FontStyle, px: f32, text: &str, cx: f32, y: f32, max: f32, color: Color) {
    if color.alpha() < 0.01 {
        return;
    }
    let (w, _) = measure_text(style, px, text);
    let px = if w > max { px * max / w } else { px };
    let (w, _) = measure_text(style, px, text);
    c.draw_text_baseline(style, px, text, cx - w / 2.0, y, color);
}

fn zoomed(c: &mut Canvas, x: f32, y: f32, k: f32, deg: f32, f: impl FnOnce(&mut Canvas)) {
    if k < 0.01 {
        return;
    }
    c.save();
    c.translate(x, y);
    c.rotate_deg(deg);
    c.scale(k, k);
    f(c);
    c.restore();
}

fn heart(a: &mut Art, x: f32, y: f32, r: f32, color: Color) {
    let mut p = CurvePath::from_point(x, y + r);
    p.cubic_to(x - r * 1.6, y - r * 0.2, x - r * 0.7, y - r * 1.25, x, y - r * 0.4);
    p.cubic_to(x + r * 0.7, y - r * 1.25, x + r * 1.6, y - r * 0.2, x, y + r);
    p.close();
    a.c.draw_path(&p, Some(&Brush::Solid(color)), None);
}

fn paw(c: &mut Canvas, x: f32, y: f32, r: f32, deg: f32, color: Color) {
    c.save();
    c.translate(x, y);
    c.rotate_deg(deg);
    let b = Brush::Solid(color);
    c.draw_ellipse_center(0.0, r * 0.35, r * 0.62, r * 0.5, Some(&b), None);
    for (dx, dy) in [(-0.68, -0.2), (-0.25, -0.62), (0.25, -0.62), (0.68, -0.2)] {
        c.draw_ellipse_center(dx * r, dy * r, r * 0.21, r * 0.27, Some(&b), None);
    }
    c.restore();
}

fn gradient(c: &mut Canvas, top: u32, low: u32) {
    let b = Brush::Linear { x0: 0.0, y0: 0.0, x1: 0.0, y1: H, stops: vec![(0.0, col(top)), (1.0, col(low))] };
    c.draw_rounded_rect(RectF::new(0.0, 0.0, W, H), 14.0, 14.0, Some(&b), None);
}

fn paper(c: &mut Canvas) {
    gradient(c, PAPER, 0xfbeed8);
    for i in 0..60 {
        let (x, y) = (dice(i, 3) * W, dice(i, 4) * H);
        c.draw_ellipse_center(x, y, 1.2, 0.8, Some(&Brush::Solid(alpha(0xb89a72, 40))), None);
    }
}

/// The page's title: the letters come one after another and leave a brush stroke behind.
fn title(c: &mut Canvas, text: &str, t: f32, ink: u32, stroke: u32) {
    let px = 38.0;
    let (w, _) = measure_text(FontStyle::Black, px, text);
    let x0 = (W - w) / 2.0;
    let p = ease(t, 0.5, 0.9);
    if p > 0.0 {
        let y = 86.0;
        let mut path = CurvePath::from_point(x0 - 12.0, y);
        let end = x0 - 12.0 + (w + 24.0) * p;
        path.quad_to((x0 + end) / 2.0, y - 7.0, end, y + 2.0);
        c.draw_path(&path, None, Some(Pen::round(alpha(stroke, 150), 9.0)));
    }
    if t > 1.3 {
        // Settled: one picture instead of twenty.
        c.draw_text_baseline(FontStyle::Black, px, text, x0, 78.0, col(ink));
        return;
    }
    let mut x = x0;
    for (i, ch) in text.chars().enumerate() {
        let s = ch.to_string();
        let k = ease(t, 0.15 + i as f32 * 0.035, 0.35);
        if k > 0.0 && ch != ' ' {
            c.draw_text_baseline(FontStyle::Black, px, &s, x, 78.0 + (1.0 - k) * 24.0, fade(ink, k));
        }
        x += measure_text(FontStyle::Black, px, &text.chars().take(i + 1).collect::<String>()).0 - (x - x0);
    }
}

fn cloud(a: &mut Art, x: f32, y: f32, s: f32, al: u8) {
    let b = Brush::Solid(alpha(0xffffff, al));
    for (dx, dy, r) in [(-30.0, 4.0, 18.0), (-8.0, -8.0, 25.0), (18.0, -2.0, 21.0), (36.0, 6.0, 14.0), (0.0, 8.0, 24.0)] {
        a.c.draw_ellipse_center(x + dx * s, y + dy * s, r * s, r * s * 0.8, Some(&b), None);
    }
}

fn twinkle(c: &mut Canvas, n: usize, t: f32, bottom: f32) {
    for i in 0..n {
        let (x, y) = (dice(i, 7) * W, dice(i, 8) * bottom);
        let a = 0.35 + 0.65 * (t * (0.8 + dice(i, 9)) + i as f32).sin().abs();
        let r = 0.8 + dice(i, 10) * 1.4;
        c.draw_ellipse_center(x, y, r, r, Some(&Brush::Solid(fade(0xfff6d8, a))), None);
    }
}

fn date(d: NaiveDate) -> String {
    const DE: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
    if is_en() { d.format("%B %-d, %Y").to_string() } else { format!("{}. {} {}", d.day(), DE[d.month0() as usize], d.year()) }
}

fn month(i: usize) -> &'static str {
    let m = [("Jan", "Jan"), ("Feb", "Feb"), ("Mär", "Mar"), ("Apr", "Apr"), ("Mai", "May"), ("Jun", "Jun"), ("Jul", "Jul"), ("Aug", "Aug"), ("Sep", "Sep"), ("Okt", "Oct"), ("Nov", "Nov"), ("Dez", "Dec")][i];
    bi(m.0, m.1)
}

// ---------- pages ----------

fn cover(c: &mut Canvas, al: &Album, t: f32) {
    gradient(c, 0x8a3558, 0x53234a);
    // Cloth.
    for i in 0..48 {
        c.draw_line(i as f32 * 20.0 + 6.0, 4.0, i as f32 * 20.0 + 6.0, H - 4.0, Pen::round(alpha(0xffffff, 7), 1.0));
    }
    c.draw_rounded_rect(RectF::new(0.0, 0.0, 58.0, H), 14.0, 14.0, Some(&Brush::Solid(alpha(0x2a0f2a, 70))), None);
    c.draw_line(58.0, 0.0, 58.0, H, Pen::round(alpha(GOLD, 120), 1.5));
    // The gold frame draws itself.
    let r = RectF::new(84.0, 28.0, W - 112.0, H - 56.0);
    let corners = [(r.x, r.y), (r.x + r.w, r.y), (r.x + r.w, r.y + r.h), (r.x, r.y + r.h), (r.x, r.y)];
    let mut left = ease(t, 0.3, 1.8) * 2.0 * (r.w + r.h);
    for w in corners.windows(2) {
        let len = (w[1].0 - w[0].0).abs() + (w[1].1 - w[0].1).abs();
        let p = (left / len).clamp(0.0, 1.0);
        if p > 0.0 {
            c.draw_line(w[0].0, w[0].1, w[0].0 + (w[1].0 - w[0].0) * p, w[0].1 + (w[1].1 - w[0].1) * p, Pen::round(col(GOLD), 3.0));
        }
        left -= len;
    }
    for (i, p) in corners[..4].iter().enumerate() {
        zoomed(c, p.0, p.1, pop(t, 0.5 + i as f32 * 0.45, 0.5), 0.0, |c| {
            let mut a = Art::new(c);
            a.edge = None;
            a.dot(0.0, 0.0, 13.0, 0x6b2b52);
            heart(&mut a, 0.0, 0.0, 9.0, col(GOLD));
        });
    }
    let cx = 520.0;
    // Her picture in a golden ring.
    zoomed(c, cx, 178.0, pop(t, 0.9, 0.8), 0.0, |c| {
        let mut a = Art::new(c);
        a.edge = None;
        a.glow(0.0, 0.0, 150.0, GOLD, 80);
        a.dot(0.0, 0.0, 100.0, GOLD);
        a.dot(0.0, 0.0, 92.0, 0xffe9d2);
        a.dot(0.0, 0.0, 86.0, 0xffd7dc);
        who(a.c, &al.year.species, &al.year.worn, 0.0, 70.0, 158.0, t);
        // Three small stars go round.
        for i in 0..3 {
            let w = t * 0.5 + i as f32 * TAU / 3.0;
            a.star(w.cos() * 112.0, w.sin() * 112.0, 9.0, 0xfff0b8);
        }
    });
    let k = ease(t, 1.5, 0.7);
    say(c, FontStyle::Bold, 30.0, bi("Unser Jahr mit", "Our year with"), cx, 340.0 + (1.0 - k) * 16.0, 600.0, fade(0xffe9c8, k));
    let k = pop(t, 1.9, 0.7);
    zoomed(c, cx, 392.0, k, 0.0, |c| say(c, FontStyle::Black, 62.0, &al.year.name, 0.0, 16.0, 640.0, col(0xfff6e4)));
    // The year rolls in like a counter.
    for (i, d) in format!("{:04}", al.year.year).bytes().enumerate() {
        let p = ease(t, 2.3 + i as f32 * 0.22, 1.1);
        if p <= 0.0 {
            continue;
        }
        let x = cx + (i as f32 - 1.5) * 58.0;
        let mut a = Art::new(c);
        a.edge = Some(Pen::round(col(GOLD), 2.0));
        a.rect(x - 25.0, 446.0, 50.0, 70.0, 9.0, 0x3c1838);
        let end = (d - b'0') as f32;
        let at = end - (1.0 - p) * 7.0;
        for n in [at.floor(), at.floor() + 1.0] {
            let off = n - at;
            let s = ((n as i32).rem_euclid(10)).to_string();
            say(c, FontStyle::Black, 44.0, &s, x, 497.0 + off * 40.0, 50.0, fade(GOLD, 1.0 - off.abs() * 1.6));
        }
    }
    for i in 0..26 {
        let p = (t * (0.05 + dice(i, 1) * 0.05) + dice(i, 2)).fract();
        let a = (p * PI).sin() * line_in(t, 1.0, 1.0) * (0.4 + 0.6 * (t * 2.0 + i as f32).sin().abs());
        let r = 1.5 + dice(i, 5) * 2.0;
        c.draw_ellipse_center(80.0 + dice(i, 6) * 850.0 + (t + i as f32).sin() * 10.0, H - 20.0 - p * (H - 40.0), r, r, Some(&Brush::Solid(fade(0xffe9a8, a))), None);
    }
}

fn portrait(c: &mut Canvas, al: &Album, t: f32) {
    paper(c);
    title(c, name(&Chapter::Portrait), t, PLUM, 0xffc6d4);
    let y = &al.year;
    // The frame swings on its nail and comes to rest.
    let swing = (t * 3.2).sin() * 9.0 * (-t * 0.55).exp() * line_in(t, 0.4, 0.3);
    zoomed(c, 270.0, 136.0, pop(t, 0.3, 0.6), swing, |c| {
        let mut a = Art::new(c);
        a.line(0.0, 0.0, -90.0, 46.0, 2.5, 0x9a7a5a);
        a.line(0.0, 0.0, 90.0, 46.0, 2.5, 0x9a7a5a);
        a.oval(0.0, 0.0, 5.0, 5.0, GOLD);
        a.rect(-150.0, 44.0, 300.0, 330.0, 16.0, 0xc98b4e);
        a.rect(-132.0, 62.0, 264.0, 294.0, 8.0, 0xffe3e8);
        a.edge = None;
        a.glow(0.0, 190.0, 125.0, 0xffffff, 190);
        for i in 0..5 {
            let p = (t * 0.12 + i as f32 * 0.2).fract();
            heart(&mut a, -100.0 + i as f32 * 50.0 + (t + i as f32).sin() * 6.0, 330.0 - p * 240.0, 7.0, fade(ROSE, (p * PI).sin() * 0.45));
        }
        who(a.c, &y.species, &y.worn, 0.0, 340.0, 236.0, t);
    });
    let mut lines: Vec<(String, String)> = vec![(bi("Name", "Name").into(), y.name.clone())];
    if let Some(d) = y.since {
        lines.push((bi("Zusammen seit", "Together since").into(), date(d)));
    }
    lines.push((bi("Bisher seid ihr", "So far you are").into(), crate::fun::get_level_name(y.level.max(1)).into()));
    lines.push((bi("Lieblingsplatz", "Favourite place").into(), bi("genau hier", "right here").into()));
    let step = 380.0 / lines.len() as f32;
    for (i, (k, v)) in lines.iter().enumerate() {
        let s = 1.0 + i as f32 * 0.7;
        let (p, top) = (ease(t, s, 0.5), 150.0 + i as f32 * step);
        let x = 480.0 + (1.0 - p) * 40.0;
        c.draw_text_baseline(FontStyle::Bold, 17.0, k, x, top + 16.0, fade(SOFT, p));
        let (w, _) = measure_text(FontStyle::Black, 32.0, v);
        c.draw_text_baseline(FontStyle::Black, 32.0 * (400.0 / w).min(1.0), v, x, top + 52.0, fade(PLUM, p));
        let l = ease(t, s + 0.3, 0.7);
        if l > 0.0 {
            c.draw_line(480.0, top + 66.0, 480.0 + 400.0 * l, top + 66.0, Pen::round(alpha(TINTS[i % 6], 170), 3.0));
        }
    }
    // Paw prints walk across the lower edge.
    for i in 0..15 {
        let k = ease(t, 2.0 + i as f32 * 0.22, 0.25);
        paw(c, 60.0 + i as f32 * 60.0, 560.0 + if i % 2 == 0 { -8.0 } else { 8.0 }, 11.0, 80.0, fade(ROSE, k * 0.4));
    }
}

fn days(c: &mut Canvas, al: &Album, t: f32) {
    paper(c);
    title(c, name(&Chapter::Days), t, PLUM, 0xffd98a);
    let y = &al.year;
    let (x0, y0, sx, sy) = (112.0, 124.0, 25.8, 29.6);
    let spot = |d: NaiveDate| (x0 + d.day0() as f32 * sx, y0 + d.month0() as f32 * sy);
    let first = NaiveDate::from_ymd_opt(y.year, 1, 1).unwrap_or(y.until);
    let all = y.until.ordinal() as f32;
    // A little sun runs through the year and lights the days.
    let head = ease(t, 1.0, 5.6) * all;
    let mut lit = 0;
    for m in 0..12 {
        let k = ease(t, 0.3 + m as f32 * 0.05, 0.4);
        c.draw_text_baseline(FontStyle::Bold, 15.0, month(m), 60.0, y0 + m as f32 * sy + 5.0, fade(SOFT, k));
    }
    let faint = ease(t, 0.4, 0.8);
    let mut d = first;
    while d.year() == y.year {
        let (x, yy) = spot(d);
        let i = d.ordinal0() as f32;
        if y.days.contains(&d) && head > i {
            lit += 1;
            let age = (head - i) / (all / 5.6).max(1.0);
            let k = if t >= 7.0 { 1.0 } else { pop(age, 0.0, 0.35) };
            let tint = TINTS[(d.month0() / 2) as usize % 6];
            let mut a = Art::new(c);
            a.edge = None;
            if age < 0.4 && t < 7.0 {
                a.glow(x, yy, 20.0, tint, (150.0 * (1.0 - age / 0.4)) as u8);
            }
            heart(&mut a, x, yy, 8.6 * k, col(tint));
        } else {
            let a = if d <= y.until { 0.3 } else { 0.13 };
            c.draw_ellipse_center(x, yy, 3.4, 3.4, Some(&Brush::Solid(fade(0xb89a8a, a * faint))), None);
        }
        d = match d.succ_opt() {
            Some(n) => n,
            None => break,
        };
    }
    if head > 0.0 && t < 6.7 {
        if let Some(now) = NaiveDate::from_yo_opt(y.year, (head as u32).clamp(1, y.until.ordinal())) {
            let (x, yy) = spot(now);
            let mut a = Art::new(c);
            a.edge = None;
            a.glow(x, yy, 34.0, 0xffd45e, 200);
            a.star(x, yy, 13.0 + (t * 14.0).sin() * 2.0, 0xffc93e);
        }
    }
    let k = pop(t, 1.0, 0.5);
    let n = lit.to_string();
    zoomed(c, W / 2.0, 520.0, k, 0.0, |c| {
        let word = if lit == 1 { bi("Tag zusammen", "day together") } else { bi("Tage zusammen", "days together") };
        let (a, _) = measure_text(FontStyle::Black, 56.0, &n);
        let (b, _) = measure_text(FontStyle::Bold, 26.0, word);
        let x = -(a + 14.0 + b) / 2.0;
        c.draw_text_baseline(FontStyle::Black, 56.0, &n, x, 16.0, col(ROSE));
        c.draw_text_baseline(FontStyle::Bold, 26.0, word, x + a + 14.0, 14.0, col(PLUM));
    });
    if let Some((from, len)) = y.longest_row().filter(|r| r.1 > 2) {
        let k = ease(t, 7.0, 0.8);
        if k > 0.0 {
            // A ribbon under the longest row.
            let mut d = from;
            for _ in 0..len {
                let (x, yy) = spot(d);
                c.draw_line(x - sx / 2.0, yy + 11.5, x - sx / 2.0 + sx * k, yy + 11.5, Pen::round(alpha(GOLD, 230), 3.0));
                d = d.succ_opt().unwrap_or(d);
            }
            let s = if is_en() { format!("Longest streak: {len} days in a row") } else { format!("Längste Reihe: {len} Tage am Stück") };
            say(c, FontStyle::Bold, 18.0, &s, W / 2.0, 570.0, 700.0, fade(SOFT, k));
        }
    }
}

fn months(c: &mut Canvas, al: &Album, t: f32) {
    // One long meadow: snow on both ends, summer in the middle.
    let sky = Brush::Linear { x0: 0.0, y0: 0.0, x1: W, y1: 0.0, stops: vec![(0.0, col(0xcfe2f5)), (0.25, col(0xd8f0ee)), (0.5, col(0xaee0fb)), (0.75, col(0xfde3c0)), (1.0, col(0xc6d4ee))] };
    c.draw_rounded_rect(RectF::new(0.0, 0.0, W, H), 14.0, 14.0, Some(&sky), None);
    let mut a = Art::new(c);
    a.edge = None;
    // The sun wanders once over the page.
    let p = ease(t, 0.0, 7.0);
    let (sx, sy) = (60.0 + p * 840.0, 210.0 - (p * PI).sin() * 120.0);
    a.glow(sx, sy, 90.0, 0xfff0a8, 220);
    a.dot(sx, sy, 27.0, 0xffdc6a);
    for i in 0..4 {
        cloud(&mut a, (dice(i, 21) * W + t * (6.0 + i as f32 * 3.0)) % (W - 120.0) + 60.0, 130.0 + dice(i, 22) * 80.0, 0.7 + dice(i, 23) * 0.5, 170);
    }
    let land = Brush::Linear { x0: 0.0, y0: 0.0, x1: W, y1: 0.0, stops: vec![(0.0, col(0xf2f7fd)), (0.17, col(0xe4f0e0)), (0.3, col(0xa9d88c)), (0.6, col(0x84c46e)), (0.75, col(0xd9b45f)), (0.88, col(0xc9a27a)), (1.0, col(0xf0f5fc))] };
    let mut hill = CurvePath::from_point(0.0, 470.0);
    hill.cubic_to(240.0, 430.0, 420.0, 500.0, 640.0, 462.0);
    hill.cubic_to(780.0, 440.0, 880.0, 470.0, W, 458.0);
    hill.line_to(W, H - 14.0);
    hill.quad_to(W, H, W - 14.0, H);
    hill.line_to(14.0, H);
    hill.quad_to(0.0, H, 0.0, H - 14.0);
    hill.close();
    a.c.draw_path(&hill, Some(&land), None);
    title(a.c, name(&Chapter::Months), t, PLUM, 0xffffff);
    let m = al.year.months();
    let top = (*m.iter().max().unwrap_or(&1)).max(1) as f32;
    let best = al.year.best_month();
    for (i, n) in m.iter().enumerate() {
        let x = 74.0 + i as f32 * 73.8;
        let ground = 500.0 + (i % 2) as f32 * 14.0;
        let mut a = Art::new(c);
        if *n > 0 {
            let start = 0.8 + i as f32 * 0.42;
            let grow = ease(t, start, 1.0);
            let h = (60.0 + 205.0 * *n as f32 / top) * grow;
            let sway = (t * 1.3 + i as f32 * 0.7).sin() * 5.0 * grow;
            if grow > 0.0 {
                let mut stem = CurvePath::from_point(x, ground);
                stem.quad_to(x + 4.0, ground - h * 0.5, x + sway, ground - h);
                a.c.draw_path(&stem, None, Some(Pen::round(col(0x4f9b52), 5.0)));
                let l = grow * 13.0;
                a.blob((x + 2.0, ground - h * 0.35), &[(x + l, ground - h * 0.35 - l * 1.3, x + l * 1.9, ground - h * 0.35 - l * 0.5), (x + l, ground - h * 0.35 + l * 0.3, x + 2.0, ground - h * 0.35)], 0x6dbb62);
            }
            zoomed(a.c, x + sway, ground - h, pop(t, start + 0.7, 0.6), sway * 1.5, |c| {
                let mut a = Art::new(c);
                a.outline();
                let petals = TINTS[(i / 2) % 6];
                for j in 0..7 {
                    let w = j as f32 * TAU / 7.0;
                    a.oval(w.cos() * 17.0, w.sin() * 17.0, 11.0, 11.0, petals);
                }
                a.oval(0.0, 0.0, 15.0, 15.0, 0xfff0b0);
                say(a.c, FontStyle::Black, 16.0, &n.to_string(), 0.0, 6.0, 28.0, col(PLUM));
                if best == Some(i) {
                    a.poly(&[(-15.0, -30.0), (-17.0, -48.0), (-7.0, -39.0), (0.0, -52.0), (7.0, -39.0), (17.0, -48.0), (15.0, -30.0)], GOLD);
                }
            });
        } else {
            a.edge = None;
            a.dot(x, ground - 3.0, 5.0, 0xc9b79a);
        }
        say(c, FontStyle::Bold, 16.0, month(i), x, ground + 24.0, 70.0, fade(PLUM, ease(t, 0.4 + i as f32 * 0.05, 0.4)));
    }
    if let Some(b) = best {
        const DE: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
        const EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
        let s = if is_en() { format!("{} was our month", EN[b]) } else { format!("Der {} war unser Monat", DE[b]) };
        say(c, FontStyle::Bold, 20.0, &s, W / 2.0, 574.0, 800.0, fade(PLUM, ease(t, 6.6, 0.7)));
    }
    // A bee from flower to flower.
    let (bx, by) = (((t * 62.0) % (W + 120.0)) - 60.0, 330.0 + (t * 2.1).sin() * 46.0);
    if bx > 12.0 && bx < W - 12.0 {
        let mut a = Art::new(c);
        a.oval(bx - 2.0, by - 8.0 + (t * 40.0).sin() * 2.0, 5.0, 7.0, 0xe8f4ff);
        a.oval(bx, by, 9.0, 6.5, 0xffce4a);
        a.line(bx - 2.0, by - 5.0, bx - 2.0, by + 5.0, 2.4, 0x3c2c3c);
        a.line(bx + 3.0, by - 5.0, bx + 3.0, by + 5.0, 2.4, 0x3c2c3c);
    }
}

/// Icon, counting number and word in the middle of (0, 0).
fn fact(c: &mut Canvas, f: &Fact, p: f32, max: f32, ink: u32, soft: u32) {
    // Counts up from one: a zero would be a lie, even for a moment.
    let n = ((f.n as f32 * p).round() as i64).max(1);
    say(c, FontStyle::Bold, 32.0, f.icon, 0.0, -20.0, max, col(0xffffff));
    say(c, FontStyle::Black, 34.0, &n.to_string(), 0.0, 18.0, max, fade(ink, p * 6.0));
    let lines = wrap_text(FontStyle::Bold, 15.0, f.label, max);
    for (i, l) in lines.iter().take(2).enumerate() {
        say(c, FontStyle::Bold, 15.0, l, 0.0, 38.0 + i as f32 * 17.0, max, col(soft));
    }
}

fn moments(c: &mut Canvas, al: &Album, facts: &[Fact], t: f32) {
    gradient(c, 0x9fd6f5, 0xfdf0dc);
    let mut a = Art::new(c);
    a.edge = None;
    a.glow(820.0, 110.0, 130.0, 0xfff4b8, 220);
    for i in 0..7 {
        cloud(&mut a, (dice(i, 31) * W + t * (5.0 + dice(i, 32) * 10.0)) % (W - 130.0) + 65.0, 120.0 + dice(i, 33) * 420.0, 0.8 + dice(i, 34) * 0.8, 150);
    }
    title(a.c, name(&Chapter::Moments(vec![])), t, PLUM, 0xffffff);
    let n = facts.len() as f32;
    for (i, f) in facts.iter().enumerate() {
        let s = 0.7 + i as f32 * 0.55;
        let up = 1.0 - (1.0 - line_in(t, s, 2.6)).powi(3);
        let gap = (W - 60.0) / n;
        let x = 30.0 + gap * (i as f32 + 0.5) + (t * 0.7 + i as f32 * 1.7).sin() * 7.0;
        let y = (if n > 3.0 && i % 2 == 1 { 336.0 } else { 252.0 }) + (1.0 - up) * 560.0 + (t * 0.9 + i as f32).sin() * 7.0;
        // Balloons come from below the page, so they fade in where the paper begins.
        if y > H - 60.0 || up <= 0.0 {
            continue;
        }
        let r = (gap * 0.48).min(84.0);
        zoomed(c, x, y, r / 84.0, (t * 0.8 + i as f32).sin() * 2.0, |c| {
            let mut a = Art::new(c);
            let tint = TINTS[i % 6];
            for (dx, ex) in [(-52.0, -17.0), (52.0, 17.0), (-20.0, -8.0), (20.0, 8.0)] {
                a.line(dx, 62.0, ex, 118.0, 1.8, 0x8a6a4c);
            }
            a.blob((0.0, -90.0), &[(88.0, -92.0, 86.0, -6.0), (84.0, 48.0, 26.0, 86.0), (0.0, 92.0, -26.0, 86.0), (-84.0, 48.0, -86.0, -6.0), (-88.0, -92.0, 0.0, -90.0)], tint);
            a.edge = None;
            let mut stripe = CurvePath::from_point(0.0, -89.0);
            stripe.quad_to(52.0, -60.0, 48.0, 0.0);
            stripe.quad_to(44.0, 56.0, 14.0, 87.0);
            stripe.line_to(-14.0, 87.0);
            stripe.quad_to(-44.0, 56.0, -48.0, 0.0);
            stripe.quad_to(-52.0, -60.0, 0.0, -89.0);
            stripe.close();
            a.c.draw_path(&stripe, Some(&Brush::Solid(alpha(0xffffff, 205))), None);
            a.outline();
            a.rect(-20.0, 116.0, 40.0, 27.0, 6.0, 0xc08a52);
            a.line(-19.0, 125.0, 19.0, 125.0, 1.5, 0x8a5a34);
            if i == 0 {
                a.edge = None;
                who(a.c, &al.year.species, "", 0.0, 128.0, 50.0, t);
                a.outline();
                a.rect(-20.0, 124.0, 40.0, 19.0, 6.0, 0xc08a52);
            }
            fact(a.c, f, ease(t, s + 1.0, 1.6), 90.0, PLUM, 0x6a5672);
        });
    }
}

fn village(c: &mut Canvas, facts: &[Fact], t: f32) {
    gradient(c, 0xbfe4f7, 0xfff0d6);
    let gone = 1.0 - (1.0 - line_in(t, 0.4, 4.2)).powi(3);
    let way = gone * 900.0;
    let mut a = Art::new(c);
    a.edge = None;
    for i in 0..5 {
        cloud(&mut a, 60.0 + (dice(i, 41) * 840.0 - way * 0.08 + t * 3.0).rem_euclid(840.0), 118.0 + dice(i, 42) * 60.0, 0.8, 200);
    }
    // Hills far away, houses closer, both slower than the rails.
    for i in 0..9 {
        let x = (i as f32 * 150.0 - way * 0.16).rem_euclid(1350.0) - 150.0;
        let (l, r) = (x.max(0.0), (x + 260.0).min(W));
        if r - l > 40.0 {
            a.blob((l, 400.0), &[((l + r) / 2.0, 400.0 - (r - l) * 0.5, r, 400.0)], if i % 2 == 0 { 0xa8d6a4 } else { 0x97cb9a });
        }
    }
    a.rect(0.0, 398.0, W, 188.0, 0.0, 0x8ecb7c);
    a.rect(0.0, 540.0, W, 60.0, 14.0, 0x7dbb6c);
    for i in 0..7 {
        let x = (i as f32 * 190.0 - way * 0.45).rem_euclid(1330.0) - 140.0;
        if (30.0..W - 100.0).contains(&x) {
            a.outline();
            if i % 3 == 0 {
                a.rect(x + 22.0, 380.0, 8.0, 34.0, 2.0, 0x8a5a3c);
                a.oval(x + 26.0, 364.0, 24.0, 26.0, 0x5fae5e);
            } else {
                a.rect(x, 366.0, 62.0, 48.0, 3.0, [0xf6e2c0, 0xf3c9d2, 0xf6e2c0][i % 3]);
                a.poly(&[(x - 7.0, 368.0), (x + 31.0, 336.0), (x + 69.0, 368.0)], [0xc9573f, 0x4f7fb0, 0x7a5a9a][i % 3]);
                a.rect(x + 25.0, 390.0, 13.0, 24.0, 2.0, 0x8a5a3c);
            }
        }
    }
    title(a.c, name(&Chapter::Village(vec![])), t, PLUM, 0xffffff);
    let y = 520.0;
    let mut a = Art::new(c);
    a.edge = None;
    let mut x = -(way * 1.0).rem_euclid(28.0);
    while x < W {
        let (l, r) = (x.max(0.0), (x + 15.0).min(W));
        if r > l {
            a.rect(l, y + 5.0, r - l, 9.0, 1.0, 0x8a6244);
        }
        x += 28.0;
    }
    a.rect(0.0, y + 2.0, W, 4.0, 1.0, 0x8b8a9c);
    // The train comes in from the left, one wagon for every number.
    let n = facts.len() as f32;
    let wagon = ((W - 210.0) / n).min(190.0);
    let len = 150.0 + n * wagon;
    let stop = (W + len) / 2.0;
    let front = -40.0 + (stop + 40.0) * gone;
    let moving = gone < 0.995;
    let shake = if moving { (t * 24.0).sin() * 1.2 } else { 0.0 };
    // Drawn only while it is wholly on the page; the page edge can't cut it.
    for (i, f) in facts.iter().enumerate() {
        let x = front - 150.0 - (i as f32 + 1.0) * wagon;
        let k = line_in(x, -wagon * 0.2, wagon * 0.3);
        if k <= 0.0 {
            continue;
        }
        let w = wagon - 14.0;
        let mut a = Art::new(c);
        a.rect(x + w - 2.0, y - 28.0, 18.0, 6.0, 1.0, 0x4d4a5c);
        a.rect(x.max(0.0), y - 168.0 + shake, w, 150.0, 12.0, TINTS[(i + 1) % 6]);
        a.rect(x.max(0.0) - 4.0, y - 178.0 + shake, w + 8.0, 13.0, 6.0, 0xfff6e4);
        a.rect(x.max(0.0) + 9.0, y - 156.0 + shake, w - 18.0, 112.0, 9.0, 0xfffaf0);
        a.c.save();
        a.c.translate(x.max(0.0) + w / 2.0, y - 102.0 + shake);
        fact(a.c, f, ease(t, 2.6 + i as f32 * 0.5, 1.4), w - 24.0, PLUM, 0x6a5672);
        a.c.restore();
        for wx in [w * 0.22, w * 0.78] {
            a.oval(x + wx, y - 8.0, 13.0, 13.0, 0x4d4a5c);
            let p = front / 13.0;
            a.line(x + wx - p.cos() * 9.0, y - 8.0 - p.sin() * 9.0, x + wx + p.cos() * 9.0, y - 8.0 + p.sin() * 9.0, 2.2, 0xd8d4e0);
        }
    }
    let ex = front - 142.0;
    if ex > -10.0 {
        let mut a = Art::new(c);
        a.edge = None;
        for i in 0..7 {
            let p = (t * if moving { 0.8 } else { 0.22 } + i as f32 / 7.0).fract();
            let sx = ex + 98.0 - p * if moving { 120.0 } else { 14.0 };
            if sx > 20.0 {
                a.c.draw_ellipse_center(sx, y - 128.0 - p * 60.0, 8.0 + p * 18.0, 7.0 + p * 14.0, Some(&Brush::Solid(fade(0xffffff, 0.75 * (1.0 - p)))), None);
            }
        }
        a.c.save();
        a.c.translate(ex, y);
        a.c.scale(1.2, 1.55);
        a.c.translate(0.0, shake * 0.6);
        a.outline();
        a.rect(12.0, -52.0, 96.0, 40.0, 12.0, 0xb5433f);
        a.rect(6.0, -84.0, 48.0, 72.0, 6.0, 0xd9503f);
        a.rect(14.0, -76.0, 32.0, 26.0, 4.0, 0xffe6a8);
        a.rect(0.0, -92.0, 60.0, 9.0, 3.0, 0x4d4a5c);
        a.poly(&[(80.0, -50.0), (75.0, -78.0), (104.0, -78.0), (99.0, -50.0)], 0x4d4a5c);
        a.oval(109.0, -34.0, 7.0, 6.0, 0xffe08a);
        a.c.restore();
        for wx in [28.0, 66.0, 108.0] {
            a.oval(ex + wx, y - 9.0, 15.0, 15.0, 0x4d4a5c);
            let p = front / 15.0;
            a.line(ex + wx - p.cos() * 10.0, y - 9.0 - p.sin() * 10.0, ex + wx + p.cos() * 10.0, y - 9.0 + p.sin() * 10.0, 2.4, 0xd8d4e0);
        }
    }
}

fn lights(c: &mut Canvas, al: &Album, facts: &[Fact], t: f32) {
    gradient(c, 0x1b1f4a, 0x6a4a86);
    twinkle(c, 90, t, 470.0);
    let mut a = Art::new(c);
    a.edge = None;
    // Fireworks behind the lanterns.
    for i in 0..5 {
        let cycle = 3.4 + i as f32 * 0.35;
        let p = ((t - 0.6 - i as f32 * 0.8).max(0.0) / cycle).fract();
        let round = ((t - 0.6 - i as f32 * 0.8).max(0.0) / cycle) as usize;
        let (x, y) = (120.0 + dice(i + round * 5, 51) * 720.0, 130.0 + dice(i + round * 5, 52) * 120.0);
        let tint = TINTS[(i + round) % 6];
        if t < 0.7 + i as f32 * 0.8 {
            continue;
        }
        if p < 0.3 {
            let q = p / 0.3;
            a.c.draw_line(x, 520.0 - q * (520.0 - y), x, 540.0 - q * (520.0 - y), Pen::round(fade(0xffe9b0, 0.9), 2.5));
        } else {
            let q = (p - 0.3) / 0.7;
            let r = 125.0 * (1.0 - (1.0 - q).powi(3));
            let al = (1.0 - q).powf(0.8);
            for j in 0..18 {
                let w = j as f32 * TAU / 18.0;
                let k = if j % 2 == 0 { 1.0 } else { 0.62 };
                let (px, py) = (x + w.cos() * r * k, y + w.sin() * r * k + q * q * 26.0);
                a.c.draw_ellipse_center(px, py, 4.2 - q * 2.0, 4.2 - q * 2.0, Some(&Brush::Solid(fade(if j % 2 == 0 { tint } else { 0xfff2c0 }, al))), None);
            }
        }
    }
    a.rect(0.0, 520.0, W, 80.0, 14.0, 0x2b2350);
    title(a.c, name(&Chapter::Lights(vec![])), t, 0xfff2d8, 0xe8698c);
    let n = facts.len() as f32;
    for (i, f) in facts.iter().enumerate() {
        let s = 0.8 + i as f32 * 0.7;
        let up = 1.0 - (1.0 - line_in(t, s, 2.8)).powi(3);
        if up <= 0.0 {
            continue;
        }
        let gap = 780.0 / n;
        let x = 90.0 + gap * (i as f32 + 0.5) + (t * 0.6 + i as f32 * 2.0).sin() * 9.0;
        let y = 290.0 + if i % 2 == 1 { 46.0 } else { 0.0 } + (1.0 - up) * 240.0 + (t * 0.8 + i as f32 * 1.3).sin() * 8.0;
        zoomed(c, x, y, 0.35 + 0.65 * up, (t * 0.7 + i as f32).sin() * 2.5, |c| {
            let mut a = Art::new(c);
            a.edge = None;
            a.glow(0.0, 0.0, 150.0, 0xffb75a, (120.0 + 30.0 * (t * 5.0 + i as f32).sin()) as u8);
            a.outline();
            a.blob((-60.0, -72.0), &[(0.0, -90.0, 60.0, -72.0), (84.0, 0.0, 52.0, 74.0), (0.0, 86.0, -52.0, 74.0), (-84.0, 0.0, -60.0, -72.0)], 0xffdf9c);
            a.edge = None;
            a.glow(0.0, 30.0, 70.0, 0xffffff, 170);
            a.outline();
            a.rect(-46.0, 72.0, 92.0, 9.0, 4.0, 0xc9573f);
            a.rect(-54.0, -82.0, 108.0, 9.0, 4.0, 0xc9573f);
            fact(a.c, f, ease(t, s + 1.2, 1.3), 104.0, 0x6a2f3c, 0x7a4a3c);
        });
    }
    who(c, &al.year.species, &al.year.worn, 480.0, 566.0, 104.0, t);
    // Upturned face lit by the fireworks: a soft shine over the hill.
    let mut a = Art::new(c);
    a.edge = None;
    a.glow(480.0, 510.0, 160.0, 0xffcf8a, (24.0 + 16.0 * (t * 2.0).sin()) as u8);
}

fn photos(c: &mut Canvas, al: &Album, t: f32) {
    // A cork board.
    gradient(c, 0xd9a86c, 0xc08a50);
    for i in 0..170 {
        let r = 1.5 + dice(i, 63) * 2.5;
        c.draw_ellipse_center(dice(i, 61) * W, dice(i, 62) * H, r, r * 0.7, Some(&Brush::Solid(alpha(if i % 2 == 0 { 0x8f5f30 } else { 0xf0cb94 }, 90))), None);
    }
    title(c, name(&Chapter::Photos), t, 0x4a2c18, 0xffe9c4);
    let n = al.photos.len();
    let spots: &[(f32, f32)] = match n {
        0 | 1 => &[(480.0, 335.0)],
        2 => &[(290.0, 335.0), (670.0, 335.0)],
        3 => &[(190.0, 330.0), (480.0, 345.0), (770.0, 330.0)],
        4 => &[(150.0, 325.0), (370.0, 350.0), (590.0, 325.0), (810.0, 350.0)],
        _ => &[(170.0, 235.0), (480.0, 225.0), (790.0, 235.0), (170.0, 455.0), (480.0, 465.0), (790.0, 455.0)],
    };
    let (mw, mh): (f32, f32) = match n { 0 | 1 => (460.0, 400.0), 2 => (330.0, 380.0), 3 => (270.0, 350.0), 4 => (208.0, 300.0), _ => (260.0, 200.0) };
    for (i, (pm, at)) in al.photos.iter().zip(spots).enumerate() {
        let s = 0.7 + i as f32 * 0.9;
        let p = line_in(t, s, 0.55);
        if p <= 0.0 {
            continue;
        }
        let k = (mw / pm.width() as f32).min(mh / pm.height() as f32);
        let (w, h) = (pm.width() as f32 * k, pm.height() as f32 * k);
        let rest = (dice(i, 64) - 0.5) * 10.0 + (t * 0.9 + i as f32 * 1.9).sin() * 0.8;
        // Thrown onto the board: big and turned at first, then flat.
        let q = 1.0 - (1.0 - p).powi(3);
        zoomed(c, at.0, at.1 - (1.0 - q) * 30.0, 1.0 + (1.0 - q) * 0.7, rest + (1.0 - q) * 28.0, |c| {
            let o = 5.0 + (1.0 - q) * 26.0;
            c.draw_rounded_rect(RectF::new(-w / 2.0 - 7.0 + o, -h / 2.0 - 7.0 + o, w + 14.0, h + 14.0), 5.0, 5.0, Some(&Brush::Solid(fade(0x3c2010, 0.28 * q))), None);
            c.draw_rounded_rect(RectF::new(-w / 2.0 - 7.0, -h / 2.0 - 7.0, w + 14.0, h + 14.0), 4.0, 4.0, Some(&Brush::Solid(fade(0xfffdf6, q))), None);
            c.draw_pixmap_at(pm, -w / 2.0, -h / 2.0, w, h, q);
            // A shine runs over a fresh photo.
            let g = line_in(t, s + 0.5, 0.7);
            if g > 0.0 && g < 1.0 {
                let x = -w / 2.0 + g * w;
                c.draw_line(x, -h / 2.0 + 4.0, x, h / 2.0 - 4.0, Pen::square(fade(0xffffff, 0.35 * (g * PI).sin()), 16.0));
            }
            let pin = pop(t, s + 0.5, 0.35);
            if pin > 0.0 {
                let mut a = Art::new(c);
                a.oval(0.0, -h / 2.0 + 2.0, 8.0 * pin, 8.0 * pin, TINTS[i % 6]);
                a.edge = None;
                a.dot(-2.5, -h / 2.0 - 0.5, 2.4 * pin, 0xffffff);
            }
        });
    }
    let all = al.year.photos.len();
    if all > n {
        let s = if is_en() { format!("and {} more in your album", all - n) } else { format!("und {} weitere in deinem Album", all - n) };
        say(c, FontStyle::Bold, 18.0, &s, W / 2.0, 584.0, 700.0, fade(0x4a2c18, ease(t, 1.5 + n as f32 * 0.9, 0.6)));
    }
}

fn mail(c: &mut Canvas, al: &Album, t: f32) {
    paper(c);
    title(c, name(&Chapter::Mail), t, PLUM, 0xb8dcf2);
    let hosts = &al.year.hosts;
    let shown = hosts.len().min(4);
    let gap = 820.0 / shown as f32;
    let size = (gap / 270.0).min(1.45);
    for (i, h) in hosts.iter().take(shown).enumerate() {
        let s = 0.7 + i as f32 * 0.9;
        let fly = 1.0 - (1.0 - line_in(t, s, 0.9)).powi(3);
        if fly <= 0.0 {
            continue;
        }
        let x = 70.0 + gap * (i as f32 + 0.5);
        let y = 300.0 + if i % 2 == 1 { 26.0 } else { -10.0 } - (1.0 - fly) * 160.0;
        // Turns over once on the way: picture side, then the written side.
        let turn = line_in(t, s + 0.9, 0.8);
        let side = (turn * PI).cos();
        c.save();
        c.translate(x, y);
        c.rotate_deg((dice(i, 71) - 0.5) * 9.0 + (1.0 - fly) * -30.0);
        c.scale(size * side.abs().max(0.02), size);
        let mut a = Art::new(c);
        a.edge = None;
        a.c.draw_rounded_rect(RectF::new(-114.0, -76.0, 240.0, 166.0), 8.0, 8.0, Some(&Brush::Solid(alpha(0x5a4030, 40))), None);
        a.outline();
        a.rect(-120.0, -82.0, 240.0, 164.0, 8.0, 0xfffdf6);
        if side > 0.0 {
            a.edge = None;
            a.rect(-110.0, -72.0, 220.0, 144.0, 4.0, 0x9fd6f5);
            a.dot(70.0, -36.0, 17.0, 0xffe08a);
            a.rect(-110.0, 30.0, 220.0, 42.0, 4.0, 0x8ecb7c);
            a.outline();
            a.rect(-50.0, -10.0, 60.0, 46.0, 3.0, 0xf6e2c0);
            a.poly(&[(-58.0, -8.0), (-20.0, -40.0), (18.0, -8.0)], TINTS[i % 6]);
        } else {
            a.line(6.0, -60.0, 6.0, 60.0, 1.5, 0xcdbfae);
            for l in 0..4 {
                a.line(-104.0, -34.0 + l as f32 * 24.0, -16.0 - (l * 13 % 30) as f32, -34.0 + l as f32 * 24.0, 2.0, 0xcbb9d6);
            }
            a.rect(70.0, -70.0, 38.0, 46.0, 2.0, TINTS[(i + 2) % 6]);
            paw(a.c, 89.0, -46.0, 13.0, 0.0, col(0xfff8ea));
            say(a.c, FontStyle::Print, 13.0, bi("Liebe Grüße von", "With love from"), 62.0, 10.0, 104.0, col(SOFT));
            say(a.c, FontStyle::Black, 25.0, h, 62.0, 42.0, 104.0, col(PLUM));
            let st = line_in(t, s + 1.8, 0.25);
            if st > 0.0 {
                // The stamp comes down.
                let k = 1.0 + (1.0 - st) * 1.4;
                let pen = Pen::round(fade(0x9a3f5a, st * 0.75), 3.0);
                a.c.draw_ellipse_center(52.0, -46.0, 25.0 * k, 25.0 * k, None, Some(pen));
                a.c.draw_ellipse_center(52.0, -46.0, 17.0 * k, 17.0 * k, None, Some(pen));
            }
        }
        c.restore();
    }
    let n = hosts.len();
    let word = if n == 1 { bi("Postkarte kam an", "postcard arrived") } else { bi("Postkarten kamen an", "postcards arrived") };
    let k = pop(t, 1.8 + shown as f32 * 0.9, 0.5);
    zoomed(c, W / 2.0, 508.0, k, 0.0, |c| say(c, FontStyle::Black, 30.0, &format!("{n} {word}"), 0.0, 10.0, 800.0, col(ROSE)));
    // A paper plane circles over the page.
    let w = t * 0.55;
    let (x, y) = (480.0 + w.cos() * 390.0, 330.0 + (w * 2.0).sin() * 200.0);
    let deg = ((w * 2.0).cos() * 2.0 * 200.0).atan2(-w.sin() * 390.0).to_degrees();
    zoomed(c, x, y, ease(t, 0.5, 0.6), deg, |c| {
        let mut a = Art::new(c);
        a.poly(&[(22.0, 0.0), (-16.0, -13.0), (-8.0, 0.0), (-16.0, 13.0)], 0xffffff);
        a.line(22.0, 0.0, -8.0, 0.0, 1.4, 0x9a8aa8);
    });
}

fn family(c: &mut Canvas, al: &Album, t: f32) {
    gradient(c, 0xffe7c8, 0xffd0d6);
    let mut a = Art::new(c);
    a.edge = None;
    // Bunting across the page.
    for i in 0..19 {
        let k = pop(t, 0.2 + i as f32 * 0.05, 0.4);
        let x = 30.0 + i as f32 * 50.0;
        let y = 126.0 + ((i as f32 / 18.0) * PI).sin() * 36.0 + (t * 1.6 + i as f32 * 0.6).sin() * 2.0;
        a.poly(&[(x - 17.0 * k, y), (x + 17.0 * k, y), (x, y + 32.0 * k)], TINTS[i % 6]);
        if i > 0 {
            let px = x - 50.0;
            let py = 126.0 + (((i - 1) as f32 / 18.0) * PI).sin() * 36.0 + (t * 1.6 + (i - 1) as f32 * 0.6).sin() * 2.0;
            a.line(px, py, x, y, 2.0, 0x9a6a5a);
        }
    }
    a.rect(0.0, 470.0, W, 116.0, 0.0, 0xe7b487);
    a.rect(0.0, 540.0, W, 60.0, 14.0, 0xe7b487);
    for i in 0..8 {
        a.line(i as f32 * 128.0 + 30.0, 474.0, i as f32 * 128.0 - 0.0, H - 6.0, 1.5, 0xcf9a6c);
    }
    title(a.c, name(&Chapter::Family), t, PLUM, 0xffffff);
    let who_all: Vec<_> = al.year.family.iter().take(8).collect();
    let n = who_all.len() as f32;
    let gap = 860.0 / n;
    let size = (gap * 1.15).min(230.0);
    for (i, (nm, sp)) in who_all.iter().enumerate() {
        let s = 0.7 + i as f32 * 0.45;
        let p = line_in(t, s, 0.9);
        if p <= 0.0 {
            continue;
        }
        let x = 50.0 + gap * (i as f32 + 0.5);
        // Two hops up into the picture, then a small one now and then.
        let hop = (p * TAU).sin().abs() * 60.0 * (1.0 - p) + ((t * 0.9 + i as f32 * 1.3).sin() - 0.93).max(0.0) * 260.0;
        let from = if i as f32 + 0.5 < n / 2.0 { -1.0 } else { 1.0 };
        let floor = 520.0;
        let xx = (x + from * (1.0 - p) * 120.0).clamp(size * 0.4, W - size * 0.4);
        c.draw_ellipse_center(xx, floor + 3.0, size * 0.3 * (1.0 - hop / 220.0), 9.0, Some(&Brush::Solid(alpha(0x7a4a34, 60))), None);
        who(c, sp, if i == 0 { &al.year.worn } else { "" }, xx, floor - hop, size * (0.5 + 0.5 * p), t + i as f32 * 0.37);
        let k = ease(t, s + 0.9, 0.4);
        say(c, FontStyle::Black, 22.0, nm, x, 560.0, gap - 10.0, fade(PLUM, k));
    }
    let more = al.year.family.len().saturating_sub(8);
    if more > 0 {
        say(c, FontStyle::Bold, 16.0, &if is_en() { format!("and {more} more") } else { format!("und {more} weitere") }, W / 2.0, 586.0, 400.0, col(SOFT));
    }
}

/// Outline of a cat's head, and the lines that join the points.
const CAT: [(f32, f32); 14] = [(330.0, 170.0), (400.0, 250.0), (480.0, 238.0), (560.0, 250.0), (630.0, 170.0), (640.0, 320.0), (590.0, 420.0), (480.0, 460.0), (370.0, 420.0), (320.0, 320.0), (420.0, 330.0), (540.0, 330.0), (465.0, 375.0), (495.0, 375.0)];
const JOINS: [(usize, usize); 11] = [(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6), (6, 7), (7, 8), (8, 9), (9, 0), (12, 13)];

fn stars(c: &mut Canvas, n: i64, t: f32) {
    gradient(c, 0x0f1436, 0x3a2c66);
    twinkle(c, 130, t, H - 20.0);
    title(c, name(&Chapter::Stars(0)), t, 0xfff2d8, 0x6a5ab0);
    let lit = (n.max(0) as usize).min(CAT.len());
    let mut a = Art::new(c);
    a.edge = None;
    for (i, (from, to)) in JOINS.iter().enumerate() {
        let k = ease(t, 4.2 + i as f32 * 0.22, 0.5);
        let (p, q) = (CAT[*from], CAT[*to]);
        let bright = *from < lit && *to < lit;
        if k > 0.0 {
            a.c.draw_line(p.0, p.1, p.0 + (q.0 - p.0) * k, p.1 + (q.1 - p.1) * k, Pen::round(fade(0xcfd8ff, if bright { 0.75 } else { 0.22 }), if bright { 2.4 } else { 1.4 }));
        }
    }
    for (i, (x, y)) in CAT.iter().enumerate() {
        if i < lit {
            // Falls from the sky into its place.
            let s = 0.9 + i as f32 * 0.22;
            let p = drop_in(t, s, 0.7);
            if t < s {
                continue;
            }
            let (sx, sy) = (x + (1.0 - p) * 160.0, y - (1.0 - p) * 150.0);
            if p < 0.98 && t < s + 0.42 {
                a.c.draw_line(sx, sy, sx + 34.0, sy - 32.0, Pen::round(fade(0xfff2c0, 0.6), 2.5));
            }
            a.glow(sx, sy, 34.0, 0xffe49a, (120.0 + 50.0 * (t * 2.4 + i as f32).sin()) as u8);
            a.star(sx, sy, 15.0 + (t * 3.0 + i as f32).sin() * 1.5, 0xffeeb0);
        } else {
            let k = ease(t, 3.6, 0.8);
            a.c.draw_ellipse_center(*x, *y, 3.0, 3.0, Some(&Brush::Solid(fade(0xb8c0ea, 0.45 * k))), None);
        }
    }
    let k = pop(t, 6.4, 0.6);
    let word = if n == 1 { bi("Erfolg leuchtet am Himmel", "achievement shines in the sky") } else { bi("Erfolge leuchten am Himmel", "achievements shine in the sky") };
    zoomed(c, W / 2.0, 532.0, k, 0.0, |c| say(c, FontStyle::Black, 28.0, &format!("{n} {word}"), 0.0, 8.0, 820.0, col(0xfff2d8)));
    if lit < CAT.len() {
        say(c, FontStyle::Bold, 16.0, bi("Der Rest wartet auf ein anderes Jahr.", "The rest is waiting for another year."), W / 2.0, 572.0, 700.0, fade(0xb8b4e0, ease(t, 7.4, 0.8)));
    }
}

const PACE: f32 = 34.0;

fn letter_seconds(y: &Year) -> f32 {
    1.2 + y.letter().iter().map(|p| p.chars().count() as f32 / PACE + 0.35).sum::<f32>()
}

fn letter(c: &mut Canvas, al: &Album, t: f32) {
    gradient(c, 0xf6d9c4, 0xe9b9b4);
    let y = &al.year;
    let up = pop(t, 0.1, 0.7);
    zoomed(c, W / 2.0, H / 2.0, up, 0.0, |c| {
        c.translate(-W / 2.0, -H / 2.0);
        c.draw_rounded_rect(RectF::new(126.0, 36.0, 720.0, 540.0), 6.0, 6.0, Some(&Brush::Solid(alpha(0x7a3a3a, 50))), None);
        let mut a = Art::new(c);
        a.edge = Some(Pen::round(alpha(INK, 60), 1.0));
        a.rect(120.0, 28.0, 720.0, 540.0, 5.0, 0xfffdf4);
        for i in 0..14 {
            a.c.draw_line(160.0, 104.0 + i as f32 * 32.0, 800.0, 104.0 + i as f32 * 32.0, Pen::round(alpha(0x9ab8d8, 70), 1.0));
        }
        a.c.draw_line(182.0, 30.0, 182.0, 566.0, Pen::round(alpha(ROSE, 80), 1.4));
    });
    if up < 0.9 {
        return;
    }
    // Written letter by letter.
    let mut left = ((t - 1.2).max(0.0) * PACE) as usize;
    let mut row = 0;
    let px = 23.0;
    'text: for (i, p) in y.letter().iter().enumerate() {
        for l in wrap_text(FontStyle::Print, px, p, 600.0) {
            let n = l.chars().count();
            let s: String = l.chars().take(left).collect();
            let base = 98.0 + row as f32 * 32.0;
            if !s.is_empty() {
                c.draw_text_baseline(FontStyle::Print, if i == 0 { 25.0 } else { px }, &s, 200.0, base, col(0x3c3458));
            }
            if n > left {
                let (w, _) = measure_text(FontStyle::Print, px, &s);
                paw(c, 206.0 + w, base - 6.0, 7.0, 20.0, col(ROSE));
                break 'text;
            }
            left -= n;
            row += 1;
        }
        let pause = (PACE * 0.35) as usize;
        if left < pause {
            break;
        }
        left -= pause;
    }
    let end = letter_seconds(y);
    let k = ease(t, end, 0.7);
    c.draw_text_baseline(FontStyle::Print, 22.0, bi("Deine", "Yours,"), 470.0, 522.0, fade(0x3c3458, k));
    let (w, _) = measure_text(FontStyle::Print, 22.0, bi("Deine", "Yours,"));
    c.draw_text_baseline(FontStyle::Black, 34.0, &y.name, 478.0 + w, 524.0, fade(ROSE, k));
    // Signed with a paw: it comes down hard, and hearts jump out.
    let s = end + 0.8;
    let p = line_in(t, s, 0.22);
    if p > 0.0 {
        paw(c, 752.0, 508.0, 30.0 * (1.0 + (1.0 - p) * 1.6), -14.0, fade(0xc9486a, p));
        for i in 0..12 {
            let q = line_in(t, s + 0.2 + dice(i, 81) * 0.3, 2.2);
            if q > 0.0 && q < 1.0 {
                let w = -PI * (0.15 + 0.7 * dice(i, 82));
                let r = 170.0 * (1.0 - (1.0 - q).powi(2));
                let mut a = Art::new(c);
                heart(&mut a, 752.0 + w.cos() * r, 508.0 + w.sin() * r + q * q * 60.0, 6.0 + dice(i, 83) * 6.0, fade(TINTS[i % 6], 1.0 - q));
            }
        }
    }
    who(c, &y.species, &y.worn, 90.0, 572.0, 150.0 * pop(t, 0.6, 0.6).max(0.01), t);
}

/// Page `i` of the album, `t` seconds after it was opened.
pub fn page(c: &mut Canvas, al: &Album, i: usize, t: f32) {
    let Some(ch) = al.chapters.get(i) else { return };
    match ch {
        Chapter::Cover => cover(c, al, t),
        Chapter::Portrait => portrait(c, al, t),
        Chapter::Days => days(c, al, t),
        Chapter::Months => months(c, al, t),
        Chapter::Moments(f) => moments(c, al, f, t),
        Chapter::Village(f) => village(c, f, t),
        Chapter::Lights(f) => lights(c, al, f, t),
        Chapter::Photos => photos(c, al, t),
        Chapter::Mail => mail(c, al, t),
        Chapter::Family => family(c, al, t),
        Chapter::Stars(n) => stars(c, *n, t),
        Chapter::Letter => letter(c, al, t),
    }
    if i > 0 {
        // The fold near the spine.
        c.draw_rect(RectF::new(0.0, 14.0, 34.0, H - 28.0), Some(&Brush::Linear { x0: 0.0, y0: 0.0, x1: 34.0, y1: 0.0, stops: vec![(0.0, alpha(0x3a2030, 70)), (1.0, alpha(0x3a2030, 0))] }), None);
    }
}

/// What the album shows right now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub page: usize,
    pub t: f32,
    /// The page being turned: which one lies on top, its clock, and how far it is lifted (0 flat, 1 gone).
    pub turn: Option<(usize, f32, f32)>,
}

/// The whole album lying on (0, 0)…(W, H) with its cover boards and the page that turns.
pub fn book(c: &mut Canvas, al: &Album, v: View) {
    let mut a = Art::new(c);
    a.edge = None;
    for i in 0..5 {
        let g = 8.0 + i as f32 * 7.0;
        a.c.draw_rounded_rect(RectF::new(-g, -g + 14.0, W + 2.0 * g, H + 2.0 * g), 22.0, 22.0, Some(&Brush::Solid(alpha(0x0c0618, 20))), None);
    }
    a.rect(-14.0, -12.0, W + 26.0, H + 24.0, 18.0, 0x53234a);
    // What is left of the album: thin pages on the right.
    let rest = al.chapters.len().saturating_sub(v.page + 1).min(8);
    for i in (0..rest).rev() {
        let d = 1.0 + i as f32 * 1.1;
        a.rect(4.0, 1.0 + d * 0.4, W - 4.0 + d, H - 2.0, 12.0, if i % 2 == 0 { 0xe8d9c0 } else { 0xfff4e0 });
    }
    page(c, al, v.page, v.t);
    if let Some((old, t, p)) = v.turn {
        let w = p * PI;
        let (k, lift) = (w.cos(), w.sin());
        // The shadow it throws on the page below.
        c.draw_rounded_rect(RectF::new(0.0, 0.0, W, H), 14.0, 14.0, Some(&Brush::Solid(fade(0x140a20, 0.35 * (1.0 - p)))), None);
        c.save();
        // The free edge rises towards the player.
        c.set_transform(Transform::from_row(k.abs().max(0.004), -lift * 0.10, 0.0, 1.0, 0.0, 0.0), true);
        if k > 0.0 {
            page(c, al, old, t);
            c.draw_rounded_rect(RectF::new(0.0, 0.0, W, H), 14.0, 14.0, Some(&Brush::Linear { x0: 0.0, y0: 0.0, x1: W, y1: 0.0, stops: vec![(0.0, fade(0x140a20, 0.1 * lift)), (0.7, fade(0xffffff, 0.25 * lift)), (1.0, fade(0x140a20, 0.45 * lift))] }), None);
        } else {
            // Its back falls to the left and is gone.
            c.scale(-1.0, 1.0);
            let al = 1.0 - line_in(p, 0.62, 0.38);
            c.draw_rounded_rect(RectF::new(0.0, 0.0, W, H), 14.0, 14.0, Some(&Brush::Solid(fade(0xf3e4cc, al))), None);
        }
        c.restore();
    }
    // Rings hold it together.
    let mut a = Art::new(c);
    for i in 0..4 {
        let y = 90.0 + i as f32 * 140.0;
        a.rect(-20.0, y - 6.0, 34.0, 12.0, 6.0, 0xd9b45f);
    }
}

/// The night behind the album, `(0, 0, w, h)` in pixels.
pub fn backdrop(c: &mut Canvas, w: f32, h: f32, vis: f32, t: f32, unit: f32) {
    let b = Brush::Radial { cx: w / 2.0, cy: h * 0.45, r: w * 0.62, stops: vec![(0.0, fade(0x3a2458, 0.62 * vis)), (0.6, fade(0x1c1238, 0.74 * vis)), (1.0, fade(0x0c0820, 0.86 * vis))] };
    c.draw_rect(RectF::new(0.0, 0.0, w, h), Some(&b), None);
    for i in 0..46 {
        let p = (t * (0.012 + dice(i, 91) * 0.02) + dice(i, 92)).fract();
        let a = (p * PI).sin() * vis * (0.25 + 0.5 * (t * 1.3 + i as f32 * 1.7).sin().abs());
        let r = (1.2 + dice(i, 93) * 2.4) * unit;
        c.draw_ellipse_center(dice(i, 94) * w + (t * 0.4 + i as f32).sin() * 18.0 * unit, h - p * h, r, r, Some(&Brush::Solid(fade(if i % 3 == 0 { 0xffc6d4 } else { 0xffe6a8 }, a))), None);
    }
}

/// One finished page as a picture.
pub fn picture(al: &Album, i: usize, t: f32, scale: f32) -> Option<Pixmap> {
    let mut pm = Pixmap::new((W * scale) as u32, (H * scale) as u32)?;
    let mut c = Canvas::new(&mut pm);
    c.scale(scale, scale);
    page(&mut c, al, i, t);
    drop(c);
    Some(pm)
}

/// Up to six photos spread over the year, small and safe to draw. Broken ones are skipped.
pub fn load_photos(paths: &[std::path::PathBuf]) -> Vec<Pixmap> {
    let step = (paths.len() as f32 / 6.0).max(1.0);
    let mut out = Vec::new();
    // ponytail: a broken file costs its place, the others still show.
    for i in 0..6 {
        let Some(p) = paths.get((i as f32 * step) as usize) else { break };
        let read = || {
            let mut r = image::ImageReader::open(p).ok()?.with_guessed_format().ok()?;
            let mut lim = image::Limits::default();
            (lim.max_image_width, lim.max_image_height) = (Some(8192), Some(8192));
            r.limits(lim);
            let img = r.decode().ok()?.thumbnail(900, 760).to_rgba8();
            let mut pm = Pixmap::new(img.width(), img.height())?;
            for (d, s) in pm.pixels_mut().iter_mut().zip(img.pixels()) {
                *d = tiny_skia::ColorU8::from_rgba(s[0], s[1], s[2], s[3]).premultiply();
            }
            Some(pm)
        };
        out.extend(read());
    }
    out
}

impl Album {
    pub fn new(year: Year) -> Arc<Self> {
        let photos = load_photos(&year.photos);
        let mut chapters = year.chapters();
        if photos.is_empty() {
            chapters.retain(|c| *c != Chapter::Photos);
        }
        Arc::new(Self { year, chapters, photos })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::review::tests::{at, rich};

    #[test]
    fn every_page_plays_and_fits() {
        let (store, dirs) = rich("review_art");
        let mut y = crate::game::review::read(&store, &dirs, &crate::game::pets(&store), "Flo", "", 2026, at(2026, 12, 23));
        y.family.extend([("Luna".to_string(), "cat_luna".to_string()), ("Pip".into(), "fox".into()), ("Momo".into(), "bunny".into())]);
        let al = Album::new(y);
        assert_eq!((al.photos.len(), al.chapters.len()), (4, 12));
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/qa-native");
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..al.chapters.len() {
            let full = seconds(&al.chapters[i], &al);
            assert!((5.0..45.0).contains(&full));
            let mut last = None;
            for (j, f) in [0.12, 0.3, 0.55, 1.0].iter().enumerate() {
                let pm = picture(&al, i, full * f, 0.6).unwrap();
                pm.save_png(dir.join(format!("review_{i:02}_{j}.png"))).unwrap();
                assert!(last.as_ref() != Some(&pm.data().to_vec()), "page {i} stands still");
                last = Some(pm.data().to_vec());
            }
            // Nothing hangs over the edge: the round corners stay empty.
            let pm = picture(&al, i, DONE, 1.0).unwrap();
            for (x, y) in [(0, 0), (959, 0), (0, 599), (959, 599)] {
                assert!(pm.pixel(x, y).unwrap().alpha() < 60, "page {i} reaches over its corner {x},{y}");
            }
        }
        for (j, p) in [0.2, 0.45, 0.7].iter().enumerate() {
            let mut pm = Pixmap::new(800, 460).unwrap();
            let mut c = Canvas::new(&mut pm);
            backdrop(&mut c, 800.0, 460.0, 1.0, 3.0, 1.0);
            c.translate(140.0, 50.0);
            c.scale(0.56, 0.56);
            book(&mut c, &al, View { page: 1, t: 0.4, turn: Some((0, 7.0, *p)) });
            drop(c);
            pm.save_png(dir.join(format!("review_turn_{j}.png"))).unwrap();
        }
    }
}
