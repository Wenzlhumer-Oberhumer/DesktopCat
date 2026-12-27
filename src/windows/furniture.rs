//! Room furniture (#7): draggable desktop items.
//! Legacy treat-shop purchases live in cfg "room.items" ("kind:x:y,…", frozen as the ownership list);
//! what is placed where lives in each pet's house (see `windows::house`).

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

pub struct Furniture {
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
}

impl Furniture {
    pub fn new(kind: &str, x: i32, y: i32, topmost: bool, profile: String) -> Self {
        let mut win = LayeredWindow::new("DesktopCatFurniture", topmost, false, true);
        win.set_cursor(CursorShape::Hand);
        win.show();
        Self { kind: kind.to_string(), profile, room: 0, win, x, y, drag: None, press: None, dirty: true, clicked: false, on: false, letter: false }
    }

    pub fn set_on(&mut self, on: bool) {
        self.dirty |= self.on != on;
        self.on = on;
    }

    /// Default spot: on the taskbar floor of the primary monitor, spread out by index.
    pub fn default_pos(index: usize) -> (i32, i32) {
        let mon = crate::gfx::layered_window::primary_monitor();
        let slots = ((mon.work.2 - 220) / 110).max(1);
        let x = 220 + (index as i32 % slots) * 110;
        let y = H * (1 + index as i32 / slots);
        (mon.work.0 + x.min((mon.work.2 - W).max(0)), mon.work.1 + (mon.work.3 - y).max(0))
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
                return true;
            }
            _ => {}
        }
        false
    }

    pub fn tick(&mut self) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        let pm = render(&self.kind, self.on, self.letter);
        self.win.present(&pm, self.x, self.y, 1.0);
    }
}

pub fn render(kind: &str, on: bool, letter: bool) -> Pixmap {
    let mut pm = Pixmap::new(W as u32, H as u32).unwrap();
    draw_kind(&mut Canvas::new(&mut pm), kind, on, letter);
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
    if super::furniture_art::draw(c, kind, on) {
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
        // ponytail: decoration rewards borrow the nearest existing drawing (signs, cones and the
        // ticket pocket fall back to the lamp below); give them their own once someone draws them.
        "scratch_post" | "home:tree" => {
            c.draw_rounded_rect(RectF::new(16.0, 104.0, 64.0, 12.0), 4.0, 4.0, Some(&solid(196, 160, 120)), Some(outline.clone()));
            c.draw_rounded_rect(RectF::new(40.0, 30.0, 16.0, 76.0), 3.0, 3.0, Some(&solid(222, 196, 150)), Some(outline.clone()));
            for i in 0..7 {
                let y = 36.0 + i as f32 * 10.0;
                c.draw_line(40.0, y, 56.0, y + 4.0, Pen::round(rgb(176, 140, 96), 1.2));
            }
            c.draw_rounded_rect(RectF::new(22.0, 20.0, 52.0, 12.0), 5.0, 5.0, Some(&solid(240, 150, 170)), Some(outline));
            c.draw_ellipse_center(70.0, 40.0, 5.0, 5.0, Some(&solid(255, 210, 90)), None); // dangling ball
            c.draw_line(70.0, 32.0, 70.0, 35.0, Pen::round(rgb(120, 90, 60), 1.0));
        }
        "plant" | "home:plant" => {
            c.draw_rounded_rect(RectF::new(30.0, 84.0, 36.0, 30.0), 6.0, 6.0, Some(&solid(214, 120, 90)), Some(outline.clone()));
            for (cx, cy, rx, ry) in [(48.0, 50.0, 14.0, 26.0), (32.0, 62.0, 12.0, 18.0), (64.0, 60.0, 12.0, 20.0)] {
                c.draw_ellipse_center(cx, cy, rx, ry, Some(&solid(96, 176, 110)), Some(Pen::round(rgb(52, 120, 70), 1.2)));
            }
        }
        "home:bed" => {
            c.draw_ellipse_center(48.0, 100.0, 40.0, 14.0, Some(&solid(170, 120, 150)), Some(outline.clone()));
            c.draw_ellipse_center(48.0, 96.0, 32.0, 9.0, Some(&solid(250, 220, 230)), None);
            c.draw_ellipse_center(30.0, 92.0, 10.0, 5.0, Some(&solid(255, 245, 250)), None); // pillow
        }
        "home:rug" => {
            c.draw_ellipse_center(48.0, 110.0, 44.0, 8.0, Some(&solid(196, 120, 96)), Some(outline.clone()));
            c.draw_ellipse_center(48.0, 110.0, 32.0, 5.0, None, Some(Pen::round(rgb(240, 200, 150), 1.5)));
        }
        "toy_box" => {
            c.draw_rounded_rect(RectF::new(12.0, 70.0, 72.0, 44.0), 6.0, 6.0, Some(&solid(120, 170, 230)), Some(outline.clone()));
            c.draw_rounded_rect(RectF::new(8.0, 64.0, 80.0, 10.0), 4.0, 4.0, Some(&solid(90, 140, 205)), Some(outline.clone()));
            c.draw_ellipse_center(30.0, 60.0, 9.0, 9.0, Some(&solid(255, 120, 140)), None); // yarn
            c.draw_ellipse_center(62.0, 58.0, 7.0, 9.0, Some(&solid(250, 220, 120)), None); // mouse toy
            c.draw_ellipse_center(48.0, 92.0, 8.0, 8.0, Some(&solid(255, 235, 140)), None); // star sticker
        }
        "handtuch" => {
            // A folded towel: three soft layers with a stripe.
            for (i, col) in [(244, 236, 220), (232, 222, 204), (244, 236, 220)].iter().enumerate() {
                let y = 98.0 - i as f32 * 9.0;
                c.draw_rounded_rect(RectF::new(20.0, y, 56.0, 12.0), 5.0, 5.0, Some(&solid(col.0, col.1, col.2)), Some(outline.clone()));
            }
            c.draw_line(24.0, 85.0, 72.0, 85.0, Pen::round(rgb(120, 170, 220), 2.0));
        }
        "posttuer" => {
            // The little yellow door with knob and the silver star (one point broken off).
            c.draw_rounded_rect(RectF::new(28.0, 50.0, 40.0, 64.0), 18.0, 18.0, Some(&solid(246, 200, 64)), Some(outline.clone()));
            c.draw_rounded_rect(RectF::new(34.0, 58.0, 28.0, 50.0), 13.0, 13.0, None, Some(Pen::round(rgb(206, 156, 40), 1.4)));
            c.draw_ellipse_center(58.0, 86.0, 2.6, 2.6, Some(&solid(120, 84, 30)), None);
            c.draw_ellipse_center(48.0, 68.0, 4.0, 4.0, Some(&solid(214, 220, 232)), Some(Pen::round(rgb(150, 156, 170), 0.8)));
            c.draw_rounded_rect(RectF::new(36.0, 106.0, 24.0, 5.0), 1.0, 1.0, Some(&solid(252, 248, 238)), Some(outline.clone()));
        }
        "porto" => {
            // Porto, the toy dog: body, head, ear, wheel feet; the switch on his side shows the bark.
            c.draw_rounded_rect(RectF::new(22.0, 76.0, 44.0, 24.0), 10.0, 10.0, Some(&solid(196, 140, 92)), Some(outline.clone()));
            c.draw_ellipse_center(70.0, 70.0, 14.0, 12.0, Some(&solid(206, 152, 102)), Some(outline.clone()));
            c.draw_ellipse_center(64.0, 64.0, 5.0, 9.0, Some(&solid(140, 92, 60)), None);
            c.draw_ellipse_center(75.0, 68.0, 1.8, 1.8, Some(&solid(40, 30, 26)), None);
            c.draw_ellipse_center(83.0, 73.0, 2.4, 2.0, Some(&solid(40, 30, 26)), None);
            for x in [30.0, 58.0] {
                c.draw_ellipse_center(x, 104.0, 6.0, 6.0, Some(&solid(80, 80, 92)), None);
            }
            c.draw_line(22.0, 80.0, 12.0, 72.0, Pen::round(rgb(140, 92, 60), 3.0));
            let (sw, sy) = if on { (rgb(110, 190, 120), 84.0) } else { (rgb(150, 150, 160), 90.0) };
            c.draw_rounded_rect(RectF::new(38.0, 82.0, 10.0, 12.0), 3.0, 3.0, Some(&solid(240, 236, 228)), Some(outline.clone()));
            c.draw_rounded_rect(RectF::new(40.0, sy, 6.0, 4.0), 1.5, 1.5, Some(&Brush::Solid(sw)), None);
            if letter {
                c.draw_rounded_rect(RectF::new(80.0, 75.0, 9.0, 6.0), 1.0, 1.0, Some(&solid(252, 248, 238)), Some(outline.clone()));
            }
            if on {
                c.draw_line(88.0, 64.0, 93.0, 60.0, Pen::round(rgb(90, 90, 100), 1.5));
                c.draw_line(89.0, 70.0, 94.0, 70.0, Pen::round(rgb(90, 90, 100), 1.5));
            }
        }
        "presse" => {
            // A small hand press: base, platen, screw and the wheel on top.
            c.draw_rounded_rect(RectF::new(14.0, 100.0, 68.0, 14.0), 3.0, 3.0, Some(&solid(92, 70, 52)), Some(outline.clone()));
            c.draw_rounded_rect(RectF::new(22.0, 50.0, 8.0, 52.0), 2.0, 2.0, Some(&solid(70, 70, 82)), Some(outline.clone()));
            c.draw_rounded_rect(RectF::new(66.0, 50.0, 8.0, 52.0), 2.0, 2.0, Some(&solid(70, 70, 82)), Some(outline.clone()));
            c.draw_rounded_rect(RectF::new(18.0, 44.0, 60.0, 10.0), 2.0, 2.0, Some(&solid(80, 80, 94)), Some(outline.clone()));
            c.draw_line(48.0, 30.0, 48.0, 78.0, Pen::round(rgb(150, 150, 164), 3.0));
            c.draw_rounded_rect(RectF::new(30.0, 78.0, 36.0, 8.0), 2.0, 2.0, Some(&solid(110, 110, 124)), Some(outline.clone()));
            c.draw_rounded_rect(RectF::new(32.0, 92.0, 32.0, 8.0), 1.0, 1.0, Some(&solid(252, 248, 238)), Some(outline.clone()));
            c.draw_ellipse_center(48.0, 26.0, 16.0, 5.0, None, Some(Pen::round(rgb(196, 70, 60), 2.5)));
        }
        _ => {
            // lamp, "home:lamp" and anything unknown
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
