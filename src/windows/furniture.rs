//! Room furniture (#7): draggable desktop items.
//! Legacy treat-shop purchases live in cfg "room.items" ("kind:x:y,…", frozen as the ownership list);
//! what is placed where lives in each pet's house (see `windows::house`).

use std::time::{Duration, Instant};

use tiny_skia::{Color, Pixmap};

use crate::gfx::layered_window::{monitor_for_point, CursorShape, LayeredWindow, WinEvent, WinEventKind};
use crate::gfx::{Brush, Canvas, Pen, RectF};

pub const W: i32 = 96;
pub const H: i32 = 120;

/// (id, German name, English name, price in treats)
pub const CATALOG: &[(&str, &str, &str, i64)] = &[
    ("scratch_post", "🪵 Kratzbaum", "🪵 Scratching post", 40),
    ("plant", "🪴 Zimmerpflanze", "🪴 House plant", 20),
    ("toy_box", "🧸 Spielzeugkiste", "🧸 Toy box", 30),
    ("lamp", "💡 Stehlampe", "💡 Floor lamp", 25),
];

/// The saved position always refers to the original 96 × 120 box, anchored at its feet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Transform {
    pub degrees: i16,
    pub percent: u16,
}

impl Default for Transform {
    fn default() -> Self {
        Self { degrees: 0, percent: 100 }
    }
}

impl Transform {
    pub fn new(degrees: i64, percent: i64) -> Self {
        Self { degrees: degrees.clamp(-180, 180) as i16, percent: percent.clamp(50, 180) as u16 }
    }

    pub fn size(self, dpi: f32) -> (i32, i32) {
        let k = dpi * self.percent as f32 / 100.0;
        let (s, c) = (self.degrees as f32).to_radians().sin_cos();
        let side = |w: i32, h: i32| ((c.abs() * w as f32 + s.abs() * h as f32) * k).round() as i32;
        (side(W, H), side(H, W))
    }
}

pub struct Furniture {
    pub transform: Transform,
    pub kind: String,
    pub profile: String,
    /// The room it stands in (index into `house::ROOMS`).
    pub room: usize,
    pub win: LayeredWindow,
    pub x: i32,
    pub y: i32,
    drag: Option<(i32, i32)>,
    /// Pointer went down here and has not moved (a click, not a drag).
    press: Option<(i32, i32)>,
    dirty: bool,
    /// Set on a click without dragging; the app takes it (Porto, press).
    pub clicked: bool,
    /// Porto's bark switch, drawn on the toy.
    pub on: bool,
    /// Porto keeps Milla's letter (SF18 "behalten"): a paper corner in his mouth.
    pub letter: bool,
    /// Since when it is settling after being put down.
    landed: Option<Instant>,
    drawn: Instant,
    born: Instant,
    /// Size on this monitor, like Kylie's. x/y stay those of the plain box; it grows from its feet.
    k: f32,
}

/// How far a light thing leans in the draught of the room, in degrees; 0 stands still.
fn sway(kind: &str) -> f32 {
    match kind {
        "f_ballons" => 3.2,
        "plant" | "home:plant" | "t02_blumentopf" | "g05_vase" => 1.6,
        "m_halloween" | "m_spring" | "m_autumn" => 1.0,
        _ => 0.0,
    }
}

/// Width and height of a thing `t` seconds after it touched the floor: flat, tall, still.
fn settle(t: f32) -> (f32, f32) {
    let k = 0.16 * (-7.0 * t).exp() * (t * 17.0).cos();
    // Never wider than at rest: rugs already fill their window.
    ((1.0 + k * 0.6).min(1.0), 1.0 - k)
}

impl Furniture {
    pub fn new(kind: &str, x: i32, y: i32, topmost: bool, profile: String) -> Self {
        let mut win = LayeredWindow::new("DesktopCatFurniture", topmost, false, true);
        win.set_cursor(CursorShape::Hand);
        win.show();
        Self { kind: kind.to_string(), transform: Transform::default(), profile, room: 0, win, x, y, drag: None, press: None, dirty: true, clicked: false, on: false, letter: false, landed: Some(Instant::now()), drawn: Instant::now(), born: Instant::now(), k: 1.0 }
    }

    pub fn set_transform(&mut self, transform: Transform) {
        self.dirty |= self.transform != transform;
        self.transform = transform;
    }

    pub fn set_on(&mut self, on: bool) {
        self.dirty |= self.on != on;
        self.on = on;
    }

    /// Default spot: on the taskbar floor of the primary monitor, spread out by index.
    pub fn default_pos(index: usize) -> (i32, i32) {
        let mon = crate::gfx::layered_window::primary_monitor();
        let step = |n: f32| (n * mon.dpi_scale()).round() as i32;
        let slots = ((mon.work.2 - step(220.0)) / step(110.0)).max(1);
        let x = step(220.0) + (index as i32 % slots) * step(110.0);
        let y = H + step(H as f32) * (index as i32 / slots);
        (mon.work.0 + x.min((mon.work.2 - W).max(0)), mon.work.1 + (mon.work.3 - y).max(0))
    }

    /// Upper edge as drawn.
    pub fn top(&self) -> i32 {
        self.y + H - self.transform.size(self.k).1
    }

    /// Returns true when a drag ended (caller persists positions).
    pub fn handle_event(&mut self, ev: &WinEvent) -> bool {
        if ev.hwnd != self.win.id() {
            return false;
        }
        match ev.kind {
            WinEventKind::LeftDown { gx, gy, .. } => {
                self.drag = Some((gx - self.x, gy - self.y));
                self.press = Some((gx, gy));
                self.win.set_capture(true);
                self.win.set_cursor(CursorShape::ClosedHand);
            }
            WinEventKind::MouseMove { gx, gy, .. } => {
                if let Some((ox, oy)) = self.drag {
                    if still_click(self.press, gx, gy) {
                        return false; // still a click
                    }
                    self.press = None;
                    self.x = gx - ox;
                    self.y = gy - oy;
                    self.dirty = true;
                }
            }
            WinEventKind::LeftUp { .. } if self.drag.is_some() => {
                self.drag = None;
                self.win.set_capture(false);
                self.win.set_cursor(CursorShape::Hand);
                if self.press.take().is_some() {
                    self.clicked = true;
                    return false;
                }
                // Snap to the floor like the bed does.
                let mon = monitor_for_point(self.x + W / 2, self.y + H / 2);
                let floor = mon.work.1 + mon.work.3 - H;
                if (self.y - floor).abs() < 40 {
                    self.y = floor;
                }
                self.dirty = true;
                self.landed = Some(Instant::now());
                return true;
            }
            _ => {}
        }
        false
    }

    pub fn tick(&mut self) {
        let k = monitor_for_point(self.x + W / 2, self.y + H / 2).dpi_scale();
        self.dirty |= k != self.k;
        self.k = k;
        let still = crate::theme::reduced_motion();
        let since = self.landed.map(|l| l.elapsed().as_secs_f32()).filter(|t| *t < 0.7 && !still);
        if since.is_none() && self.landed.take().is_some() {
            self.dirty = true; // the last picture stands straight
        }
        let lean = if still || crate::power::eco() { 0.0 } else { sway(&self.kind) };
        let moving = since.is_some() || lean > 0.0 && self.drawn.elapsed() >= Duration::from_millis(70);
        if !std::mem::take(&mut self.dirty) && !moving {
            return;
        }
        self.drawn = Instant::now();
        let t = self.born.elapsed().as_secs_f32();
        let angle = lean * ((t * 0.9).sin() * 0.7 + (t * 2.1 + 1.0).sin() * 0.3);
        let pm = render_moved(&self.kind, self.on, self.letter, angle, since.map_or((1.0, 1.0), settle), k, self.transform);
        let (x, y) = (self.x - (pm.width() as i32 - W) / 2, self.top());
        self.win.present(&pm, x, y, 1.0);
    }
}

pub fn render(kind: &str, on: bool, letter: bool) -> Pixmap {
    render_transformed(kind, on, letter, Transform::default())
}

pub fn render_transformed(kind: &str, on: bool, letter: bool, transform: Transform) -> Pixmap {
    render_moved(kind, on, letter, 0.0, (1.0, 1.0), 1.0, transform)
}

/// Where a box of `size` at `at` starts when it is `k` times as large: same feet, same middle.
pub fn grown(at: (i32, i32), size: (i32, i32), k: f32) -> (i32, i32) {
    let more = |n: i32| (n as f32 * k).round() as i32 - n;
    (at.0 - more(size.0) / 2, at.1 - more(size.1))
}

/// Leaning and squashed around the spot where it stands.
fn render_moved(kind: &str, on: bool, letter: bool, angle: f32, (sx, sy): (f32, f32), dpi: f32, transform: Transform) -> Pixmap {
    let (w, h) = transform.size(dpi);
    let k = dpi * transform.percent as f32 / 100.0;
    let mut pm = Pixmap::new(w as u32, h as u32).unwrap();
    let mut c = Canvas::new(&mut pm);
    if transform.degrees != 0 {
        c.translate(w as f32 * 0.5, h as f32 * 0.5);
        c.rotate_deg(transform.degrees as f32);
        c.translate(-W as f32 * 0.5 * k, -H as f32 * 0.5 * k);
    }
    c.scale(k, k);
    if angle != 0.0 || (sx, sy) != (1.0, 1.0) {
        c.translate(48.0, 114.0);
        c.rotate_deg(angle);
        c.scale(sx, sy);
        c.translate(-48.0, -114.0);
    }
    draw_kind(&mut c, kind, on, letter);
    pm
}

/// Readable silhouettes and a distinct resting/used pose even with motion and sound disabled.
fn story_drawing(c: &mut Canvas, kind: &str, on: bool) {
    let ink = Color::from_rgba8(68, 41, 47, 235);
    let edge = Pen::round(ink, 1.4);
    let cream = 0xffefcb;
    let gold = 0xffc15b;
    let red = 0xd64b53;
    let wood = 0x9b593d;
    let color = |n: u32| Color::from_rgba8((n >> 16) as u8, (n >> 8) as u8, n as u8, 255);
    let rect = |c: &mut Canvas, x, y, w, h, r, col| {
        c.draw_rounded_rect(RectF::new(x, y, w, h), r, r, Some(&Brush::Solid(color(col))), Some(edge));
    };
    let oval = |c: &mut Canvas, x, y, w, h, col| {
        c.draw_ellipse_center(x, y, w, h, Some(&Brush::Solid(color(col))), Some(edge));
    };
    let line = |c: &mut Canvas, x, y, x1, y1, width, col| c.draw_line(x, y, x1, y1, Pen::round(color(col), width));
    let star = |c: &mut Canvas, x: f32, y: f32| {
        c.draw_polygon(&[(x,y-9.), (x+2.,y-2.), (x+9.,y), (x+2.,y+2.), (x,y+9.), (x-2.,y+2.), (x-9.,y), (x-2.,y-2.)],
            Some(&Brush::Solid(color(0xffed94))), Some(Pen::round(color(0xfaa534), 1.0)));
    };
    match kind {
        "fruehstueckstisch" => {
            for x in [18., 68.] {
                rect(c, x, 79., 10., 35., 3., wood);
                line(c, x+3., 90., x+3., 109., 2., 0xd78d53);
            }
            rect(c, 5., 69., 86., 17., 5., 0xd98752);
            rect(c, 30., 67., 36., 27., 4., cream);
            for x in [35., 43., 51., 59.] { line(c, x, 69., x, 91., 3., 0xeb8170); }
            for y in [76., 84.] { line(c, 32., y, 64., y, 2., red); }
            for (x, col) in [(23., 0x89c6bd), (72., 0xf49b8f)] {
                oval(c, x, 68., 14., 3., cream);
                if on || x < 30. {
                    oval(c, x+8., 59., 6., 5., cream);
                    rect(c, x-9., 53., 17., 14., 5., col);
                    oval(c, x-0.5, 54., 8., 2., wood);
                    if on { line(c, x, 47., x+2., 40., 2., cream); }
                }
            }
            oval(c, 47., 62., 10., 6., gold);
            for x in [42., 47., 52.] { line(c, x, 58., x+2., 61., 1.5, cream); }
        }
        "lieferkorb" => {
            c.draw_ellipse_center(48., 77., 24., 30., None, Some(Pen::round(ink, 9.)));
            c.draw_ellipse_center(48., 77., 24., 30., None, Some(Pen::round(color(0xd99050), 6.)));
            rect(c, 17., 78., 62., 35., 11., 0xc48143);
            for y in [91., 99., 107.] {
                for x in [23., 37., 51., 65.] { line(c, x, y, x+8., y, 4., 0xedae61); }
            }
            if on {
                rect(c, 22., 63., 39., 21., 3., 0x9cdad2);
                rect(c, 35., 57., 37., 26., 2., cream);
                line(c, 36., 59., 54., 71., 1.3, wood);
                line(c, 54., 71., 71., 59., 1.3, wood);
                oval(c, 54., 71., 4., 4., red);
            } else {
                rect(c, 17., 71., 62., 12., 6., 0xe7a25b);
            }
            rect(c, 12., 78., 72., 8., 4., 0xf2bb6a);
            rect(c, 43., 79., 10., 14., 3., wood);
            oval(c, 48., 87., 2., 2., gold);
        }
        "leuchtende_fensterbank" => {
            rect(c, 17., 34., 62., 76., 7., wood);
            rect(c, 23., 40., 50., 63., 3., if on { 0x655994 } else { 0x354570 });
            for (x, y) in [(29., 48.), (36., 60.), (57., 53.), (63., 88.), (32., 83.)] {
                c.draw_ellipse_center(x, y, 1.3, 1.3, Some(&Brush::Solid(color(cream))), None);
            }
            rect(c, 45., 39., 6., 65., 2., 0xd89357);
            rect(c, 22., 68., 52., 6., 2., 0xd89357);
            if on {
                c.draw_ellipse_center(49., 84., 36., 33., Some(&Brush::Solid(Color::from_rgba8(255,196,86,75))), None);
                star(c, 62., 53.);
                oval(c, 39., 84., 3., 6., gold);
            }
            rect(c, 33., 89., 12., 16., 3., if on { gold } else { cream });
            rect(c, 8., 104., 80., 10., 4., 0xeeb370);
        }
        "t02_taktgeber" | "t02_blumentopf" => {
            if kind == "t02_taktgeber" {
                c.draw_polygon(&[(21., 87.),(27., 43.),(40., 43.),(50., 89.)], Some(&Brush::Solid(color(wood))), Some(edge));
                rect(c, 30., 48., 7., 33., 2., cream);
                let dx = if on { 23. } else { 0. };
                line(c, 33., 80., 33.+dx, 37., 3., 0x553749);
                oval(c, 33.+dx, 37., 5., 5., gold);
                if on { star(c, 70., 54.); }
            } else {
                line(c, 32., 84., 37., 45., 4., 0x417850);
                oval(c, 26., 66., 9., 4., 0x72ad65);
                oval(c, 44., 60., 10., 5., 0x97c86b);
                if on {
                    for i in 0..8 {
                        let a = i as f32 * std::f32::consts::FRAC_PI_4;
                        oval(c, 37.+a.cos()*10., 42.+a.sin()*10., 5., 5., 0xfff9eb);
                    }
                    oval(c, 37., 42., 6., 6., gold);
                } else { oval(c, 37., 42., 7., 10., cream); }
            }
            // Luna's old concert shoe, ribbon and detached heel stitched back in place.
            rect(c, 18., 93., 11., 19., 2., wood);
            rect(c, 15., 78., 34., 21., 7., 0x714673);
            rect(c, 39., 90., 44., 22., 10., 0x914f80);
            line(c, 21., 83., 42., 83., 3., 0xc47baa);
            line(c, 47., 108., 77., 108., 2., gold);
            oval(c, 49., 90., 8., 5., red);
            oval(c, 64., 90., 8., 5., red);
            oval(c, 56., 91., 4., 4., gold);
        }
        "t09_nachrichtenschal" | "t09_neunte_naht" => {
            for x in [16., 71.] { rect(c, x, 87., 9., 27., 2., wood); }
            rect(c, 8., 59., 80., 22., 5., 0xd69356);
            rect(c, 5., 82., 86., 12., 4., 0xac693f);
            rect(c, 11., 71., 74., 17., 7., 0x992d46);
            rect(c, 25., 77., 46., 28., 4., red);
            for x in (29..70).step_by(5) { line(c, x as f32, 102., x as f32-1., 109., 2., red); }
            if kind == "t09_nachrichtenschal" {
                for i in 0..8 {
                    let x = 14. + i as f32 * 9.;
                    let y = if on { 60. + (i % 2) as f32 * 6. } else { 74. };
                    rect(c, x, y, 6., 10., 1., if i % 2 == 0 { cream } else { 0x97d1ce });
                    line(c, x+2., y+5., x+4., y+5., 1., wood);
                }
                if on { rect(c, 34., 85., 28., 12., 2., cream); }
            } else {
                for i in 0..8 {
                    let x = 17.+i as f32*8.;
                    line(c, x, 75., x+4., 81., 2., cream);
                }
                for x in (29..65).step_by(6) { line(c, x as f32, 93., x as f32+3., 89., 2., if on { gold } else { 0xa82a44 }); }
                if on { star(c, 65., 91.); }
            }
        }
        "g20_matte" => {
            let y = if on { 90. } else { 98. };
            rect(c, 8., y, 80., 16., 6., 0x965336);
            rect(c, 13., y+3., 70., 10., 4., gold);
            for x in [36.,48.,60.] { line(c, x-2., y+9., x+2., y+6., 2., wood); }
        }
        _ => unreachable!(),
    }
}

/// One furniture piece in its 96×120 box (also used for `home:*` shop items).
fn draw_kind(c: &mut Canvas, kind: &str, on: bool, letter: bool) {
    let rgb = |r, g, b| Color::from_rgba8(r, g, b, 255);
    let solid = |r, g, b| Brush::Solid(rgb(r, g, b));
    let outline = Pen::round(Color::from_rgba8(60, 40, 40, 200), 1.4);
    // floor shadow
    c.draw_ellipse_center(48.0, 114.0, 34.0, 5.0, Some(&Brush::Solid(Color::from_rgba8(10, 12, 18, 80))), None);
    if super::furniture_art::draw(c, kind, on, letter) {
        return;
    }
    if let Some((_, pic)) = crate::mods::item(kind) {
        // Fits the box, stands on the floor.
        let k = (96.0 / pic.width() as f32).min(118.0 / pic.height() as f32);
        let (w, h) = (pic.width() as f32 * k, pic.height() as f32 * k);
        c.draw_pixmap_at(pic, 48.0 - w / 2.0, 118.0 - h, w, h, 1.0);
        return;
    }
    match kind {
        "fruehstueckstisch" | "lieferkorb" | "leuchtende_fensterbank" | "t02_taktgeber" |
        "t02_blumentopf" | "t09_nachrichtenschal" | "t09_neunte_naht" | "g20_matte" => story_drawing(c, kind, on),
        // The result of a shared visit; stands beside the pets until the guest leaves.
        "visit:tea" => {
            c.draw_rounded_rect(RectF::new(8.0, 98.0, 80.0, 9.0), 4.0, 4.0, Some(&solid(196, 140, 92)), Some(outline));
            c.draw_line(50.0, 82.0, 62.0, 74.0, Pen::round(rgb(222, 120, 110), 5.0)); // spout
            c.draw_ellipse_center(40.0, 84.0, 15.0, 13.0, Some(&solid(222, 120, 110)), Some(outline));
            c.draw_ellipse_center(40.0, 70.0, 3.0, 3.0, Some(&solid(255, 224, 150)), Some(outline));
            for x in [16.0, 76.0] {
                c.draw_rounded_rect(RectF::new(x - 7.0, 86.0, 14.0, 12.0), 4.0, 4.0, Some(&solid(255, 246, 228)), Some(outline));
                let steam = Pen::round(Color::from_rgba8(255, 255, 255, 210), 2.4);
                c.draw_line(x - 2.0, 82.0, x + 2.0, 76.0, steam);
                c.draw_line(x + 2.0, 76.0, x - 2.0, 70.0, steam);
            }
        }
        "visit:globe" => {
            c.draw_ellipse_center(48.0, 70.0, 30.0, 30.0, Some(&solid(176, 214, 242)), Some(outline));
            c.draw_ellipse_center(48.0, 92.0, 22.0, 7.0, Some(&solid(250, 252, 255)), None);
            c.draw_polygon(&[(48.0, 52.0), (60.0, 88.0), (36.0, 88.0)], Some(&solid(84, 150, 104)), Some(outline));
            for (x, y) in [(28.0, 62.0), (36.0, 50.0), (58.0, 54.0), (68.0, 66.0), (64.0, 80.0), (30.0, 78.0), (48.0, 46.0)] {
                c.draw_ellipse_center(x, y, 2.0, 2.0, Some(&solid(255, 255, 255)), None);
            }
            c.draw_rounded_rect(RectF::new(24.0, 97.0, 48.0, 15.0), 5.0, 5.0, Some(&solid(150, 96, 66)), Some(outline));
        }
        "visit:ball" => {
            c.draw_ellipse_center(48.0, 110.0, 34.0, 5.0, Some(&Brush::Solid(Color::from_rgba8(60, 40, 30, 45))), None);
            let wool = Pen::round(rgb(214, 92, 128), 3.0);
            c.draw_line(66.0, 104.0, 82.0, 110.0, wool.clone());
            c.draw_line(82.0, 110.0, 92.0, 106.0, wool);
            c.draw_ellipse_center(46.0, 86.0, 25.0, 25.0, Some(&solid(240, 128, 160)), Some(outline));
            for (x, y) in [(-14.0, 16.0), (-4.0, 21.0), (8.0, 21.0)] {
                c.draw_line(46.0 + x, 86.0 - y, 46.0 - x * 0.4 + 12.0, 86.0 + y * 0.8, Pen::round(rgb(255, 188, 208), 2.4));
                c.draw_line(46.0 - y, 86.0 + x * 0.6, 46.0 + y * 0.9, 86.0 - x * 0.5 + 4.0, Pen::round(rgb(214, 92, 128), 2.0));
            }
        }
        "visit:nap" => {
            c.draw_ellipse_center(48.0, 104.0, 42.0, 13.0, Some(&solid(126, 150, 206)), Some(outline.clone()));
            c.draw_ellipse_center(48.0, 98.0, 34.0, 9.0, Some(&solid(178, 198, 240)), None);
            c.draw_rounded_rect(RectF::new(14.0, 82.0, 30.0, 16.0), 7.0, 7.0, Some(&solid(255, 246, 228)), Some(outline));
            for (x, y, s) in [(56.0, 74.0, 7.0), (68.0, 58.0, 9.0), (80.0, 38.0, 11.0)] {
                let p = Pen::round(rgb(126, 150, 206), 2.6);
                c.draw_line(x, y, x + s, y, p.clone());
                c.draw_line(x + s, y, x, y + s, p.clone());
                c.draw_line(x, y + s, x + s, y + s, p);
            }
        }
        _ => {
            // Anything unknown: a plain lamp.
            c.draw_rounded_rect(RectF::new(28.0, 108.0, 40.0, 8.0), 3.0, 3.0, Some(&solid(80, 80, 92)), Some(outline.clone()));
            c.draw_line(48.0, 40.0, 48.0, 108.0, Pen::round(rgb(80, 80, 92), 3.0));
            c.draw_ellipse_center(48.0, 34.0, 30.0, 26.0, Some(&Brush::Solid(Color::from_rgba8(255, 230, 150, 60))), None); // glow
            c.draw_rounded_rect(RectF::new(26.0, 14.0, 44.0, 28.0), 8.0, 8.0, Some(&solid(255, 214, 140)), Some(outline));
        }
    }
}

/// Pointer jitter of up to 3 px after a press is still a click, not a drag.
pub(crate) fn still_click(press: Option<(i32, i32)>, gx: i32, gy: i32) -> bool {
    press.is_some_and(|(px, py)| (gx - px).abs() + (gy - py).abs() <= 3)
}

pub fn parse_items(raw: &str) -> Vec<(String, Option<(i32, i32)>)> {
    raw.split(',')
        .filter(|s| !s.trim().is_empty())
        .map(|s| {
            let mut p = s.trim().split(':');
            let kind = p.next().unwrap_or("").to_string();
            let pos = match (p.next().and_then(|v| v.parse().ok()), p.next().and_then(|v| v.parse().ok())) {
                (Some(x), Some(y)) => Some((x, y)),
                _ => None,
            };
            (kind, pos)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn transformed_art_keeps_original_scale_and_has_distinct_interactions() {
        use super::{render, render_transformed, Transform, H, W};
        assert_eq!(Transform::new(900, 0), Transform { degrees: 180, percent: 50 });
        assert_eq!(Transform::new(-900, 500), Transform { degrees: -180, percent: 180 });
        for id in ["plant", "home:plant", "lamp", "home:lamp", "toy_box"] {
            let original = render(id, false, false);
            assert_ne!(original.data(), render(id, true, false).data(), "{id}");
            let turn = Transform::new(90, 150);
            let pm = render_transformed(id, false, false, turn);
            assert_eq!((pm.width(), pm.height()), ((H * 3 / 2) as u32, (W * 3 / 2) as u32));
            let ink = |p: &tiny_skia::Pixmap| p.pixels().iter().map(|px| px.alpha() as f32).sum::<f32>();
            assert!((2.1..2.4).contains(&(ink(&pm) / ink(&original))), "{id}");
        }
    }

    #[test]
    fn every_piece_has_its_own_picture() {
        use crate::windows::{furniture_art::VILLAGE_PIECES, house::{STORY_DECOR, STORY_PIECES}};
        let mut ids: Vec<&str> = STORY_PIECES.iter().chain(&STORY_DECOR).chain(&VILLAGE_PIECES).map(|p| p.0).collect();
        // The treat shop and the shop sell the same post, plant and lamp; each pair shares one picture on purpose.
        ids.extend(["home:bed", "home:plant", "home:lamp", "home:rug", "home:tree", "toy_box"]);
        let mut seen = std::collections::HashMap::new();
        for id in &ids {
            let pm = super::render(id, false, false);
            if let Ok(dir) = std::env::var("DESKTOPCAT_SHEET") {
                let _ = std::fs::write(format!("{dir}/{}.png", id.replace(':', "_")), pm.encode_png().unwrap());
            }
            if let Some(twin) = seen.insert(pm.data().to_vec(), *id) {
                panic!("{id} and {twin} share a picture");
            }
        }
    }

    /// Leaning and squashed pieces stay inside their window, or an edge would be cut off.
    #[test]
    fn moving_furniture_is_not_cut_off() {
        let dir = std::env::var("DESKTOPCAT_SHEET").ok();
        if let Some(dir) = &dir {
            for (n, hunger) in [("bed_full", 80.0), ("bed_empty", 10.0)] {
                let _ = std::fs::write(format!("{dir}/{n}.png"), crate::windows::bed_window::picture(hunger, 1.36).encode_png().unwrap());
            }
        }
        let rim = |pm: &tiny_skia::Pixmap| {
            let (w, h) = (pm.width(), pm.height());
            pm.pixels().iter().enumerate().filter(|(i, p)| {
                let (x, y) = (*i as u32 % w, *i as u32 / w);
                p.alpha() > 200 && (x == 0 || y == 0 || x == w - 1 || y == h - 1)
            }).count()
        };
        for id in ["f_ballons", "home:plant", "t02_blumentopf", "g05_vase", "m_halloween", "m_spring", "m_autumn", "home:rug", "home:tree", "s_tram"] {
            let still = rim(&super::render(id, false, false));
            for (n, angle, size) in [("l", -super::sway(id), (1.0, 1.0)), ("r", super::sway(id), (1.0, 1.0)), ("flat", 0.0, super::settle(0.0)), ("tall", 0.0, super::settle(0.18))] {
                let pm = super::render_moved(id, false, false, angle, size, 1.0, Default::default());
                if let Some(dir) = &dir {
                    let _ = std::fs::write(format!("{dir}/move_{}_{n}.png", id.replace(':', "_")), pm.encode_png().unwrap());
                }
                assert!(rim(&pm) <= still, "{id} {n}: {} pixels at the edge, {still} at rest", rim(&pm));
            }
        }
    }

    #[test]
    fn it_settles_and_stands_still() {
        assert!(super::settle(0.0).1 < 0.9 && super::settle(0.18).1 > 1.0);
        let (w, h) = super::settle(0.7);
        assert!((w - 1.0).abs() < 0.002 && (h - 1.0).abs() < 0.002, "no jump at the end");
    }

    #[test]
    fn small_jitter_is_still_a_click() {
        assert!(super::still_click(Some((100, 100)), 101, 102));
        assert!(!super::still_click(Some((100, 100)), 102, 102));
        assert!(!super::still_click(None, 100, 100), "a drag never turns back into a click");
    }

    #[test]
    fn parses_items_with_and_without_pos() {
        let v = super::parse_items("plant:10:20, lamp");
        assert_eq!(v, vec![("plant".into(), Some((10, 20))), ("lamp".into(), None)]);
    }
}
