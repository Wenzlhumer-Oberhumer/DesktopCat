//! Own drawings (8.0): the twelve story decorations that used to borrow another picture, and the
//! keepsakes from the village (train souvenirs, fair prizes, festival mementos).
//! Everything fits the 96×120 box; the floor is at y = 114.

use tiny_skia::Color;

use crate::gfx::{Brush, Canvas, CurvePath, Pen, RectF};

pub(crate) fn col(n: u32) -> Color {
    Color::from_rgba8((n >> 16) as u8, (n >> 8) as u8, n as u8, 255)
}

pub(crate) fn alpha(n: u32, a: u8) -> Color {
    Color::from_rgba8((n >> 16) as u8, (n >> 8) as u8, n as u8, a)
}

pub(crate) const INK: u32 = 0x44292f;

/// Short names for outlined shapes; a drawing here is a list of them.
pub(crate) struct Art<'c, 'p> {
    pub c: &'c mut Canvas<'p>,
    pub edge: Option<Pen>,
}

impl<'c, 'p> Art<'c, 'p> {
    pub fn new(c: &'c mut Canvas<'p>) -> Self {
        let mut a = Self { c, edge: None };
        a.outline();
        a
    }
    /// Outlines on again after `edge = None`.
    pub fn outline(&mut self) {
        self.edge = Some(Pen::round(alpha(INK, 235), 1.4));
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, n: u32) {
        self.c.draw_rounded_rect(RectF::new(x, y, w, h), r, r, Some(&Brush::Solid(col(n))), self.edge);
    }
    pub fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, n: u32) {
        self.c.draw_ellipse_center(x, y, rx, ry, Some(&Brush::Solid(col(n))), self.edge);
    }
    pub fn poly(&mut self, pts: &[(f32, f32)], n: u32) {
        self.c.draw_polygon(pts, Some(&Brush::Solid(col(n))), self.edge);
    }
    pub fn line(&mut self, x: f32, y: f32, x1: f32, y1: f32, w: f32, n: u32) {
        self.c.draw_line(x, y, x1, y1, Pen::round(col(n), w));
    }
    /// A spot without an outline.
    pub fn dot(&mut self, x: f32, y: f32, r: f32, n: u32) {
        self.c.draw_ellipse_center(x, y, r, r, Some(&Brush::Solid(col(n))), None);
    }
    pub fn glow(&mut self, x: f32, y: f32, r: f32, n: u32, a: u8) {
        let b = Brush::Radial { cx: x, cy: y, r, stops: vec![(0.0, alpha(n, a)), (1.0, alpha(n, 0))] };
        self.c.draw_ellipse_center(x, y, r, r, Some(&b), None);
    }
    /// Closed curve through quads: start, then (control, end) pairs.
    pub fn blob(&mut self, start: (f32, f32), quads: &[(f32, f32, f32, f32)], n: u32) {
        let mut p = CurvePath::from_point(start.0, start.1);
        for q in quads {
            p.quad_to(q.0, q.1, q.2, q.3);
        }
        p.close();
        self.c.draw_path(&p, Some(&Brush::Solid(col(n))), self.edge);
    }
    pub fn star(&mut self, x: f32, y: f32, r: f32, n: u32) {
        let k = r * 0.24;
        self.poly(&[(x, y - r), (x + k, y - k), (x + r, y), (x + k, y + k), (x, y + r), (x - k, y + k), (x - r, y), (x - k, y - k)], n);
    }
    pub fn flower(&mut self, x: f32, y: f32, r: f32, petals: u32, heart: u32) {
        for i in 0..5 {
            let a = i as f32 * std::f32::consts::TAU / 5.0 - 1.57;
            self.dot(x + a.cos() * r, y + a.sin() * r, r * 0.72, petals);
        }
        self.dot(x, y, r * 0.6, heart);
    }
}

/// Train souvenirs, fair prizes and festival mementos: (id, German, English).
pub const VILLAGE_PIECES: [(&str, &str, &str); 16] = [
    ("s_muschel", "🐚 Muschellampe vom Meer", "🐚 Shell lamp from the sea"),
    ("s_kuckuck", "🕰 Kuckucksuhr aus den Bergen", "🕰 Cuckoo clock from the mountains"),
    ("s_pilz", "🍄 Pilzhocker aus dem Wald", "🍄 Mushroom stool from the forest"),
    ("s_tram", "🚋 Kleine Straßenbahn aus der Stadt", "🚋 Little tram from the city"),
    ("s_nordlicht", "🌌 Nordlicht im Glas", "🌌 Northern lights in a jar"),
    ("s_kaktus", "🌵 Kaktus mit Sonnenhut", "🌵 Cactus with a sun hat"),
    ("f_teddy", "🧸 Teddy vom Jahrmarkt", "🧸 Teddy from the fair"),
    ("f_ballons", "🎈 Ballontraube", "🎈 Bunch of balloons"),
    ("f_orgel", "🎶 Drehorgel", "🎶 Barrel organ"),
    ("f_karussell", "🎠 Karussellpferd", "🎠 Carousel horse"),
    ("m_spring", "🌸 Blütenbogen", "🌸 Blossom arch"),
    ("m_summer", "⛱ Liegestuhl", "⛱ Deck chair"),
    ("m_autumn", "🌾 Vogelscheuche Heinz", "🌾 Heinz the scarecrow"),
    ("m_halloween", "🏮 Laterne mit Mond", "🏮 Moon lantern"),
    ("m_winter", "🎄 Lichterbaum", "🎄 Tree of lights"),
    ("m_new_year", "🐷 Glücksschwein", "🐷 Lucky pig"),
];

/// Draws `kind` if it is one of ours; false leaves it to `furniture::draw_kind`.
pub(crate) fn draw(c: &mut Canvas, kind: &str, on: bool, letter: bool) -> bool {
    let mut a = Art::new(c);
    match kind {
        // ---------- shop and treat shop (redrawn for 8.3) ----------
        "home:bed" => {
            a.rect(8., 66., 80., 38., 16., 0xb56a86);
            a.rect(14., 71., 68., 26., 11., 0xd58aa2);
            for x in [30., 48., 66.] { a.dot(x, 80., 1.8, 0xb56a86); }
            a.rect(18., 78., 34., 17., 8., 0xfffaf0);
            a.line(24., 83., 38., 83., 2., 0xffffff);
            a.blob((6., 104.), &[(8., 90., 24., 91.), (48., 84., 72., 91.), (88., 90., 90., 104.), (48., 110., 6., 104.)], 0xf7c9d4);
            a.edge = None;
            for (x, y) in [(24., 99.), (42., 96.), (60., 99.), (76., 97.)] { a.star(x, y, 4., 0xfff3c9); }
            a.outline();
            a.rect(5., 101., 86., 9., 4.5, 0xc47a94);
            for x in [12., 76.] { a.rect(x, 108., 8., 6., 2., 0x9b593d); }
        }
        "lamp" | "home:lamp" => {
            if on { a.glow(48., 36., 46., 0xffdf8c, 190); }
            a.oval(48., 110., 18., 4.5, 0x9b593d);
            a.edge = None;
            a.line(48., 42., 48., 108., 5.6, INK);
            a.line(48., 42., 48., 108., 3., 0xd8a454);
            a.outline();
            a.oval(48., 84., 3.6, 3.6, 0xd8a454);
            a.poly(&[(34., 12.), (62., 12.), (74., 44.), (22., 44.)], if on { 0xffd98f } else { 0xba96ad });
            a.edge = None;
            a.poly(&[(38., 15.), (45., 15.), (41., 41.), (29., 41.)], if on { 0xfff0c2 } else { 0xd9bfd1 });
            a.outline();
            a.rect(32., 9., 32., 5., 2.5, 0xf0a860);
            a.rect(20., 41., 56., 6., 3., 0xf0a860);
            for i in 0..7 { a.dot(25. + i as f32 * 7.7, 49.5, 1.8, 0xe08a4a); }
            a.line(60., 48., 60., 58., 1.2, 0x9b593d);
            a.dot(60., 60., 2.4, 0xd64b53);
        }
        "plant" | "home:plant" => {
            // A monstera: five leaves with a rib and notches.
            for (x, y) in [(28., 50.), (68., 46.), (48., 34.), (20., 70.), (76., 68.)] { a.line(48., 88., x, y, 3., 0x417850); }
            for (x, y, r, n) in [(20., 68., 13., 0x5da06a), (76., 66., 13., 0x5da06a), (28., 46., 15., 0x72b87c), (68., 42., 15., 0x72b87c), (48., 27., 16., 0x8acb8d)] {
                a.blob((x, y + r), &[(x - r * 1.5, y + r * 0.3, x - r * 0.75, y - r * 0.6), (x - r * 0.3, y - r * 1.2, x, y - r * 0.7), (x + r * 0.3, y - r * 1.2, x + r * 0.75, y - r * 0.6), (x + r * 1.5, y + r * 0.3, x, y + r)], n);
                a.line(x, y + r * 0.8, x, y - r * 0.35, 1.3, 0x417850);
                for side in [-1., 1.] { a.line(x, y + r * 0.3, x + side * r * 0.55, y - r * 0.15, 1.1, 0x417850); }
            }
            a.poly(&[(30., 88.), (66., 88.), (61., 113.), (35., 113.)], 0xd9785a);
            a.rect(27., 82., 42., 9., 3., 0xe99474);
            // The pot smiles a little.
            a.dot(42., 100., 1.5, INK);
            a.dot(54., 100., 1.5, INK);
            a.line(46., 103., 48., 104.4, 1.3, INK);
            a.line(48., 104.4, 50., 103., 1.3, INK);
            if on {
                for (x, y) in [(52., 38.), (60., 33.), (68., 38.), (65., 47.), (55., 47.)] {
                    a.dot(x, y, 5.5, 0xffa4aa);
                }
                a.dot(60., 41., 5., 0xffdf80);
            }
        }
        "home:rug" => {
            for i in 0..9 {
                let y = 104. + (i as f32 - 4.).abs() * 0.6;
                a.line(6., y + 1., 2., y + 2.2, 1.4, 0xf3dcb4);
                a.line(90., y + 1., 94., y + 2.2, 1.4, 0xf3dcb4);
            }
            a.oval(48., 107., 43., 9., 0xb95d52);
            a.edge = None;
            a.oval(48., 107., 38., 7.2, 0xf3dcb4);
            a.oval(48., 107., 35.5, 6.2, 0x4f8f8c);
            for i in 0..8 {
                let t = i as f32 * std::f32::consts::FRAC_PI_4;
                a.oval(48. + t.cos() * 27., 107. + t.sin() * 4.4, 3., 1.3, 0xf0a860);
            }
            a.oval(48., 107., 15., 3.6, 0xf3dcb4);
            a.oval(48., 107.6, 5., 1.6, 0xb95d52);
            for x in [41., 46., 50., 55.] { a.oval(x, 105.6, 1.7, 0.8, 0xb95d52); }
        }
        "scratch_post" | "home:tree" => {
            a.rect(10., 105., 76., 9., 4., 0x9b593d);
            for (x, top) in [(26., 34.), (62., 62.)] {
                a.rect(x, top, 13., 106. - top, 3., 0xe3c08c);
                let mut y = top + 6.;
                while y < 103. { a.line(x + 1.5, y, x + 11.5, y + 2.6, 1.5, 0xb88a54); y += 5.2; }
            }
            // Cave on the right, lookout with a bowl of cushion on the left.
            a.rect(48., 66., 40., 30., 9., 0x7fb3b0);
            a.blob((58., 96.), &[(57., 77., 68., 76.), (79., 77., 78., 96.)], 0x3c3040);
            a.dot(64.5, 87., 2., 0xe6dd6a);
            a.dot(71.5, 87., 2., 0xe6dd6a);
            a.rect(46., 60., 44., 8., 4., 0xf3dcb4);
            a.rect(8., 28., 50., 9., 4.5, 0xe8899c);
            a.blob((10., 29.), &[(12., 18., 24., 22.), (33., 26., 44., 22.), (55., 18., 57., 29.)], 0xffd3dc);
            a.line(56., 36., 56., 47., 1.2, 0x7a5a3c);
            a.oval(56., 51., 4.6, 4.6, 0xffc15b);
            a.line(53.4, 49.6, 58.4, 52.6, 1.1, 0xd88a34);
        }
        "toy_box" => {
            if !on {
                a.oval(30., 56., 12., 12., 0xef7f97);
                for d in [-5., 0., 5.] { a.line(22., 56. + d, 38., 52. + d, 1.3, 0xffc4d1); }
            }
            a.blob((52., 66.), &[(50., 46., 63., 45.), (77., 46., 76., 66.)], 0xb9b3c4);
            for x in [55., 70.] { a.oval(x, 48., 4.4, 4.4, 0xe8c4d0); }
            a.dot(60., 55., 1.4, INK);
            a.dot(67., 55., 1.4, INK);
            a.oval(63.5, 59., 1.6, 1.3, 0xef7f97);
            a.rect(11., 70., 74., 43., 5., 0xc98a56);
            for y in [84., 98.] { a.line(14., y, 82., y, 1.4, 0xa5683e); }
            a.rect(8., 63., 80., 11., 4., 0xe2a870);
            a.line(13., 66.4, 82., 66.4, 1.8, 0xf6cf9c);
            a.oval(48., 93., 12., 12., 0xfff3dc);
            a.edge = None;
            a.oval(48., 96., 4.6, 3.8, 0xe08a4a);
            for (x, y) in [(41.6, 91.6), (45.8, 88.4), (50.4, 88.4), (54.4, 91.6)] { a.oval(x, y, 1.9, 2.3, 0xe08a4a); }
            if on {
                a.outline();
                a.oval(17., 103., 12., 12., 0xef7f97);
                for d in [-5., 0., 5.] { a.line(9., 103. + d, 25., 99. + d, 1.3, 0xffc4d1); }
            }
        }
        "handtuch" => {
            // Folded in thirds, one corner always a little crooked.
            for (y, n) in [(101., 0xf1e6d2), (90., 0xfffaf0), (79., 0xf8eedc)] {
                a.rect(18., y, 60., 12., 5.5, n);
                a.line(24., y + 3., 66., y + 3., 1.3, 0xffffff);
                a.line(72., y + 3., 72., y + 9., 1.2, 0xd8c8ac);
            }
            a.rect(30., 78., 9., 13.4, 2., 0x7db4dc);
            a.rect(42., 78., 4., 13.4, 1.5, 0x7db4dc);
            a.poly(&[(66., 79.), (79., 81.), (76., 90.)], 0xfffaf0);
        }
        "posttuer" => {
            // The little yellow door with knob and the silver star (one point broken off).
            a.blob((22., 114.), &[(22., 42., 48., 42.), (74., 42., 74., 114.)], 0x9b593d);
            a.blob((27., 114.), &[(27., 48., 48., 48.), (69., 48., 69., 114.)], 0xf8cc48);
            for x in [37., 48., 59.] { a.line(x, 60. + (x - 48.).abs() * 0.5, x, 111., 1.2, 0xd8a02c); }
            a.edge = None;
            a.blob((31., 100.), &[(31., 56., 44., 52.), (35., 62., 34., 100.)], 0xffe48a);
            a.outline();
            a.edge = Some(Pen::round(col(0x8a90a0), 1.));
            a.poly(&[(48., 57.), (50., 63.), (56., 64.), (51.5, 68.), (53., 74.), (48., 70.5), (43., 74.), (44.5, 68.), (42., 65.4), (46., 63.)], 0xdfe5f0);
            a.outline();
            a.oval(61., 86., 3., 3., 0xd8a454);
            a.rect(38., 90., 17., 6., 2., 0x9b593d);
            a.line(41., 93., 52., 93., 1.6, 0x3c2a2c);
            a.rect(18., 110., 60., 5., 2., 0xc98a56);
        }
        "presse" => {
            // A small hand press: base, platen, screw and the wheel on top.
            a.rect(10., 100., 76., 14., 4., 0x9b593d);
            a.line(15., 103.6, 80., 103.6, 1.6, 0xc98a56);
            for x in [20., 65.] {
                a.rect(x, 46., 11., 56., 3., 0x59607a);
                a.line(x + 3., 51., x + 3., 97., 1.6, 0x8791b0);
            }
            a.rect(15., 40., 66., 12., 4., 0x6b7492);
            a.oval(48., 46., 4.4, 4.4, 0xd8a454);
            a.edge = None;
            a.line(48., 24., 48., 74., 5.4, INK);
            a.line(48., 24., 48., 74., 3., 0xb8bccb);
            for y in [56., 61., 66., 71.] { a.line(46.4, y, 49.6, y + 1.8, 1., 0x59607a); }
            a.outline();
            a.rect(31., 74., 34., 9., 3., 0x59607a);
            a.rect(33., 92., 30., 9., 1.5, 0xfffaf0);
            a.dot(43., 96.6, 2.2, 0xd64b53);
            a.line(48., 95.4, 58., 95.4, 1.2, 0x8a7a74);
            a.line(48., 98., 55., 98., 1.2, 0x8a7a74);
            a.oval(48., 24., 21., 6., 0xd64b53);
            a.edge = None;
            a.oval(48., 24., 14.5, 3.2, 0x8f2f3a);
            a.line(34., 24., 62., 24., 2.2, 0xd64b53);
            a.outline();
            a.oval(48., 23., 4., 2.6, 0xd8a454);
            a.oval(68., 20., 3.6, 3.6, 0x9b593d);
        }
        "porto" => {
            // Porto, the toy dog: wheels, a stitched side and the switch that lets him bark.
            a.edge = None;
            a.line(20., 82., 9., 70., 7., INK);
            a.line(20., 82., 9., 70., 4.4, 0xc98a56);
            a.outline();
            a.rect(17., 74., 52., 27., 13., 0xc98a56);
            a.edge = None;
            a.oval(40., 95., 18., 4.6, 0xeec99a);
            for i in 0..5 { a.line(24. + i as f32 * 2.6, 78.4, 25. + i as f32 * 2.6, 81.6, 1.1, 0x8a5636); }
            a.outline();
            for x in [28., 60.] { a.oval(x, 105., 8.4, 8.4, 0xd64b53); a.oval(x, 105., 3., 3., 0xffe0a0); }
            a.oval(70., 66., 16.5, 14.5, 0xc98a56);
            a.oval(80., 71., 9.4, 6.8, 0xeec99a);
            a.oval(88., 68., 3., 2.5, 0x3c2a2c);
            a.blob((61., 55.), &[(50., 58., 52., 76.), (60., 82., 66., 60.)], 0x8a5636);
            a.dot(74., 62., 2.3, 0x3c2a2c);
            a.dot(74.8, 61.2, 0.8, 0xffffff);
            a.rect(56., 78., 16., 5.4, 2.4, 0x4f8f8c);
            a.oval(64., 84.6, 2.8, 2.8, 0xffc15b);
            a.rect(36., 80., 11., 13., 3., 0xfffaf0);
            if on { a.rect(38., 82., 7., 4.6, 1.6, 0x6ebe78) } else { a.rect(38., 86.6, 7., 4.6, 1.6, 0x9696a0) }
            if letter { a.rect(80., 74., 12., 8., 1., 0xfffaf0); a.line(83., 77.6, 89., 77.6, 1., 0x8a7a74); }
            if on { for (x, y, x1, y1) in [(89., 58., 93.5, 53.), (91., 63., 95., 61.)] { a.line(x, y, x1, y1, 2., 0xffc15b); } }
        }
        // ---------- story decorations ----------
        "t01_decke" => {
            // Spread out, all four corners held down.
            a.poly(&[(10., 96.), (86., 96.), (92., 113.), (4., 113.)], 0xb5776a);
            for (x0, x1) in [(29., 26.), (48., 48.), (67., 70.)] { a.line(x0, 97., x1, 112., 3., 0xf0c98f); }
            a.line(8., 104., 89., 104., 2.5, 0xf0c98f);
            for x in (7..92).step_by(7) { a.line(x as f32, 113., x as f32, 117., 2., 0xf0c98f); }
            for (x, y) in [(13., 98.), (83., 98.), (9., 110.), (87., 110.)] { a.oval(x, y, 4.5, 3., 0xfffaf0); }
        }
        "t01_deckenburg" => {
            // Four small bumps in the walls and one very proud tail.
            a.blob((76., 100.), &[(94., 88., 88., 66.), (84., 58., 80., 68.), (84., 84., 70., 94.)], 0xe8954a);
            a.line(82., 72., 87., 70., 2.5, 0x5b4034);
            a.line(80., 82., 86., 82., 2.5, 0x5b4034);
            a.blob((6., 113.), &[(10., 66., 30., 50.), (48., 38., 62., 50.), (84., 66., 84., 113.)], 0xb5776a);
            for (x, y) in [(20., 84.), (34., 60.), (60., 62.), (72., 86.)] { a.oval(x, y, 6., 5., 0xc78a7b); }
            a.blob((36., 113.), &[(36., 82., 46., 80.), (57., 82., 57., 113.)], 0x4a2f33);
            a.dot(43., 98., 2.2, 0xd8e06a);
            a.dot(51., 98., 2.2, 0xd8e06a);
            a.line(12., 104., 32., 104., 2.5, 0xf0c98f);
            a.line(61., 104., 82., 104., 2.5, 0xf0c98f);
        }
        "t04_helferhuetchen" => {
            for (x, k) in [(20., 0.8f32), (74., 0.8), (47., 1.1)] {
                a.rect(x - 15. * k, 113. - 6. * k, 30. * k, 6. * k, 2., 0xd86a2c);
                a.poly(&[(x - 11. * k, 108. - 1. * k), (x - 3. * k, 108. - 42. * k), (x + 3. * k, 108. - 42. * k), (x + 11. * k, 108. - 1. * k)], 0xf0843c);
                a.poly(&[(x - 8.4 * k, 108. - 14. * k), (x - 6. * k, 108. - 26. * k), (x + 6. * k, 108. - 26. * k), (x + 8.4 * k, 108. - 14. * k)], 0xfff6e4);
            }
            a.line(47., 61., 47., 40., 2., 0x9b593d);
            a.poly(&[(48., 40.), (66., 46.), (48., 52.)], 0x7cc6a0);
        }
        "t04_picknickdecke" => {
            a.poly(&[(12., 92.), (84., 92.), (94., 113.), (2., 113.)], 0xfff3ea);
            for i in 0..4 {
                let x = 17. + i as f32 * 18.;
                a.poly(&[(x, 92.5), (x + 9., 92.5), (x + 9. + (x - 43.) * 0.24, 112.5), (x + (x - 48.) * 0.24, 112.5)], 0xe2616a);
            }
            a.line(8., 103., 88., 103., 5., 0xe2616a);
            a.rect(50., 72., 32., 24., 5., 0xc48143);
            a.c.draw_arc_qt(RectF::new(54., 56., 24., 34.), 0, 180 * 16, Pen::round(col(0x8a5630), 3.));
            for y in [80., 87.] { a.line(54., y, 78., y, 2.5, 0xedae61); }
            a.oval(28., 97., 13., 4., 0xffffff);
            a.blob((18., 95.), &[(20., 84., 28., 84.), (37., 84., 38., 95.)], 0xf2c14e);
            a.dot(26., 90., 1.6, 0xffffff);
            a.dot(32., 91., 1.6, 0xffffff);
        }
        "t10_topf" => {
            // Upside down; the flower shows when someone looks underneath.
            if on {
                a.line(30., 112., 24., 96., 3., 0x5a9a58);
                a.flower(23., 92., 5.5, 0xffb7cf, 0xffd75e);
            }
            let (dx, dy) = if on { (6., -5.) } else { (0., 0.) };
            a.poly(&[(34. + dx, 66. + dy), (64. + dx, 66. + dy), (74. + dx, 104. + dy * 0.4), (24. + dx, 104. + dy)], 0xd2785a);
            a.rect(20. + dx, 101. + dy * 0.7, 58., 11., 3., 0xe08e6c);
            a.oval(49. + dx, 66. + dy, 15., 4., 0xb86248);
            a.oval(49. + dx, 66. + dy, 3.5, 1.6, 0x5b3430);
            for (x, y) in [(40., 78.), (58., 84.), (46., 92.)] { a.dot(x + dx, y + dy, 2.2, 0xf3b093); }
        }
        "t12_toepfe" => {
            let up = if on { 9. } else { 0. };
            for (x, w, h, n, lid) in [(6., 42., 34., 0x7f8fb0u32, up), (50., 38., 26., 0xd9865a, up * 0.4)] {
                a.rect(x - 4., 113. - h * 0.75, 7., 8., 3., 0x4d4a5c);
                a.rect(x + w - 3., 113. - h * 0.75, 7., 8., 3., 0x4d4a5c);
                a.rect(x, 113. - h, w, h, 7., n);
                a.rect(x - 2., 108. - h - lid, w + 4., 7., 3., 0xe9e4da);
                a.oval(x + w / 2., 105. - h - lid, 4., 3.5, 0x4d4a5c);
            }
            a.line(24., 46., 58., 38., 3.5, 0xc99a63);
            a.oval(22., 47., 6., 4., 0xe0b985);
            if on {
                for (x, y) in [(68., 54.), (82., 62.)] {
                    a.dot(x, y, 3.6, 0x5b4a8a);
                    a.line(x + 3., y, x + 3., y - 12., 2., 0x5b4a8a);
                }
            }
        }
        "t13_fahrkartentasche" => {
            a.line(22., 62., 46., 22., 4., 0x7a4630);
            a.line(74., 62., 50., 22., 4., 0x7a4630);
            a.oval(48., 21., 5., 5., 0xe9c15c);
            for (x, y, n) in [(26., 50., 0xf7e3a8u32), (42., 45., 0xaadbd2), (56., 51., 0xf5b8b0)] {
                a.rect(x, y, 16., 26., 2., n);
                a.line(x + 3., y + 6., x + 12., y + 6., 1.6, 0x7a5a58);
                a.line(x + 3., y + 10., x + 9., y + 10., 1.6, 0x7a5a58);
            }
            a.rect(16., 62., 64., 50., 10., 0xa9633f);
            a.blob((16., 66.), &[(18., 90., 48., 92.), (78., 90., 80., 66.)], 0xc47b50);
            a.rect(42., 84., 12., 12., 4., 0xe9c15c);
            a.dot(48., 90., 2., 0x6d3f2a);
        }
        "t13_haltestellenschild" => {
            a.rect(32., 107., 32., 7., 3., 0x6a6674);
            a.rect(45., 44., 6., 65., 2., 0x8d8a99);
            a.oval(48., 30., 21., 21., 0xf5c542);
            a.oval(48., 30., 16., 16., 0x4f9b6d);
            a.rect(39., 22., 18., 14., 3., 0xfff6e4);
            a.rect(41., 24., 6., 6., 1., 0x7db7dd);
            a.rect(49., 24., 6., 6., 1., 0x7db7dd);
            a.dot(43., 37., 2., 0xfff6e4);
            a.dot(53., 37., 2., 0xfff6e4);
            a.rect(33., 58., 30., 20., 2., 0xfff6e4);
            for y in [63., 68., 73.] { a.line(37., y, 58., y, 1.4, 0x8d7f86); }
        }
        "g05_vase" => {
            // Cup twelve, turned over: a single bud grows through the gap.
            a.line(48., 74., 48., 40., 3., 0x5a9a58);
            a.oval(40., 58., 8., 3.6, 0x7cbf73);
            a.oval(56., 52., 8., 3.6, 0x7cbf73);
            a.blob((41., 38.), &[(38., 24., 48., 18.), (58., 24., 55., 38.), (48., 45., 41., 38.)], 0xf08fae);
            a.line(48., 22., 48., 36., 1.6, 0xd86a8e);
            a.c.draw_ellipse_center(73., 92., 9., 9., None, Some(Pen::round(col(0x44292f), 7.)));
            a.c.draw_ellipse_center(73., 92., 9., 9., None, Some(Pen::round(col(0xf6efe2), 4.5)));
            a.poly(&[(32., 74.), (64., 74.), (72., 108.), (24., 108.)], 0xf6efe2);
            a.rect(21., 105., 54., 8., 4., 0xffffff);
            a.oval(48., 74., 16., 4., 0xe2d6c4);
            a.oval(48., 74., 5., 2., 0x5b4a45);
            a.c.draw_text_upright(crate::gfx::text::FontStyle::Bold, 15., RectF::new(30., 82., 36., 18.), "12", col(0x4c7fae));
        }
        "g06_teppich" => {
            a.oval(48., 106., 45., 10., 0x5e7fae);
            a.oval(48., 106., 37., 7.6, 0xf4e6cb);
            for i in 0..14 {
                let t = i as f32 * std::f32::consts::TAU / 14.;
                a.dot(48. + t.cos() * 41., 106. + t.sin() * 8.8, 1.5, 0xf5c96b);
            }
            a.flower(48., 106., 4., 0xe0707f, 0xf5c96b);
            for x in [27., 69.] {
                a.flower(x, 106., 2.8, 0xf3a3b0, 0xf5c96b);
                a.line(x - 7., 107., x - 4., 106., 1.6, 0x6fa56a);
                a.line(x + 7., 107., x + 4., 106., 1.6, 0x6fa56a);
            }
        }
        "g11_korb" => {
            a.blob((10., 86.), &[(10., 54., 48., 52.), (86., 54., 86., 86.)], 0xb9753c);
            for i in 0..5 { a.line(20. + i as f32 * 14., 64. - (2. - (i as f32 - 2.).abs()) * 4., 20. + i as f32 * 14., 84., 3., 0xdfa05a); }
            a.oval(48., 88., 38., 11., 0x7a4a2c);
            a.oval(48., 87., 33., 9., 0xe58a95);
            a.line(36., 85., 40., 88., 1.6, 0xb9596a);
            a.line(60., 85., 56., 88., 1.6, 0xb9596a);
            a.dot(48., 88., 2.4, 0xb9596a);
            a.blob((10., 88.), &[(14., 113., 32., 113.), (48., 114., 64., 113.), (82., 113., 86., 88.), (48., 108., 10., 88.)], 0xc98646);
            for (y, d) in [(101., 10.), (107., 16.)] { a.line(10. + d, y, 86. - d, y, 3., 0xecb46c); }
        }
        "g19_tuerschild" => {
            // On its own little easel, signed with a paw.
            a.line(30., 113., 42., 40., 4., 0x8a5a3c);
            a.line(66., 113., 54., 40., 4., 0x8a5a3c);
            a.line(20., 58., 48., 28., 2., 0x6d5a50);
            a.line(76., 58., 48., 28., 2., 0x6d5a50);
            a.oval(48., 27., 3., 3., 0xe9c15c);
            a.rect(12., 54., 72., 38., 9., 0xf6c84c);
            a.rect(17., 59., 62., 28., 6., 0xfff3d6);
            a.c.draw_text_upright(crate::gfx::text::FontStyle::Bold, 14., RectF::new(18., 60., 46., 26.), "Kylie", col(0x7a4630));
            a.oval(69., 78., 5., 4., 0xe8954a);
            for (x, y) in [(63., 72.), (69., 70.), (75., 72.)] { a.dot(x, y, 2.2, 0xe8954a); }
        }
        // ---------- train souvenirs ----------
        "s_muschel" => {
            a.glow(48., 74., 44., 0xffd9a0, 130);
            a.rect(32., 104., 32., 9., 4., 0xc99a63);
            a.blob((48., 102.), &[(6., 94., 12., 62.), (24., 38., 48., 40.), (72., 38., 84., 62.), (90., 94., 48., 102.)], 0xffc9b5);
            for (x, y) in [(18., 62.), (31., 48.), (48., 43.), (65., 48.), (78., 62.)] { a.line(48., 98., x, y, 2.2, 0xf09a86); }
            a.oval(48., 99., 9., 6., 0xf09a86);
            a.dot(48., 72., 6., 0xfff6dc);
        }
        "s_kuckuck" => {
            for (x, y) in [(40., 108.), (56., 102.)] {
                a.line(x, 82., x, y - 6., 1.4, 0x6d5a50);
                a.oval(x, y, 3.6, 6.5, 0x7a5230);
            }
            a.rect(22., 42., 52., 42., 4., 0x8f5a36);
            a.poly(&[(10., 46.), (48., 12.), (86., 46.), (78., 50.), (48., 25.), (18., 50.)], 0x5d8a4c);
            a.oval(48., 66., 14., 14., 0xfff3d6);
            a.line(48., 66., 48., 57., 2., 0x44292f);
            a.line(48., 66., 55., 69., 2., 0x44292f);
            a.rect(40., 34., 16., 15., 2., 0x5a3a26);
            a.oval(48., 42., 6., 5., 0xf2b441);
            a.poly(&[(53., 41.), (61., 43.), (53., 45.)], 0xe06a3c);
            a.dot(49., 40., 1.2, 0x44292f);
            a.flower(27., 78., 2.4, 0xf08fae, 0xffd75e);
            a.flower(69., 78., 2.4, 0xf08fae, 0xffd75e);
        }
        "s_pilz" => {
            a.blob((36., 78.), &[(34., 100., 30., 113.), (48., 117., 66., 113.), (62., 100., 60., 78.)], 0xfff0d8);
            a.blob((6., 80.), &[(12., 44., 48., 42.), (84., 44., 90., 80.), (48., 92., 6., 80.)], 0xd9503f);
            for (x, y, r) in [(26., 66., 5.5), (48., 54., 6.5), (70., 66., 5.), (38., 76., 3.5), (60., 77., 4.)] { a.dot(x, y, r, 0xfff6e8); }
            a.dot(43., 98., 1.8, 0x44292f);
            a.dot(54., 98., 1.8, 0x44292f);
            a.line(46., 103., 51., 103., 1.6, 0x44292f);
        }
        "s_tram" => {
            a.rect(4., 108., 88., 5., 2., 0x7a7685);
            a.line(48., 60., 38., 44., 2., 0x6a6674);
            a.line(30., 44., 48., 44., 2.5, 0x6a6674);
            a.rect(10., 60., 76., 44., 9., 0xd9503f);
            a.rect(10., 84., 76., 12., 1., 0xfff0d8);
            for x in [17., 35., 53., 71.] { a.rect(x - 1., 66., 13., 15., 3., if x == 53. { 0xffe08a } else { 0xbfe0f2 }); }
            for x in [26., 70.] {
                a.oval(x, 105., 7., 7., 0x4d4a5c);
                a.dot(x, 105., 2.4, 0xd8d4e0);
            }
            a.dot(83., 99., 2.6, 0xffe08a);
        }
        "s_nordlicht" => {
            a.glow(48., 78., 46., 0x7ff0c0, 120);
            a.rect(20., 50., 56., 62., 14., 0x232a56);
            for (i, n) in [0x7ff0c0u32, 0x6fd3f0, 0xc49af2].iter().enumerate() {
                let y = 64. + i as f32 * 9.;
                let mut p = CurvePath::from_point(24., y + 8.);
                p.cubic_to(38., y - 14., 52., y + 18., 72., y - 2.);
                a.c.draw_path(&p, None, Some(Pen::round(alpha(*n, 190), 6.)));
            }
            for (x, y) in [(30., 58.), (44., 62.), (64., 56.), (68., 90.), (28., 88.)] { a.dot(x, y, 1.3, 0xffffff); }
            a.poly(&[(22., 104.), (36., 92.), (46., 101.), (58., 90.), (74., 104.), (72., 110.), (24., 110.)], 0xf2f6ff);
            a.rect(28., 40., 40., 12., 4., 0xb98a5a);
            a.c.draw_line(27., 60., 27., 84., Pen::round(Color::from_rgba8(255, 255, 255, 120), 3.));
        }
        "s_kaktus" => {
            a.rect(32., 50., 32., 48., 15., 0x5fa866);
            a.rect(14., 62., 14., 24., 7., 0x5fa866);
            a.rect(20., 78., 16., 9., 4., 0x5fa866);
            a.rect(68., 56., 14., 22., 7., 0x5fa866);
            a.rect(60., 70., 16., 9., 4., 0x5fa866);
            for (x, y) in [(40., 62.), (56., 66.), (44., 90.), (58., 88.), (21., 70.), (75., 64.)] { a.line(x - 2., y, x + 2., y, 1.4, 0xe9f6d8); }
            a.dot(42., 74., 2., 0x2f4632);
            a.dot(54., 74., 2., 0x2f4632);
            a.line(45., 80., 51., 80., 1.8, 0x2f4632);
            a.oval(48., 50., 27., 6., 0xf0cf83);
            a.blob((33., 49.), &[(34., 32., 48., 32.), (62., 32., 63., 49.)], 0xf0cf83);
            a.line(35., 46., 61., 46., 4., 0xe2616a);
            a.poly(&[(28., 92.), (68., 92.), (62., 113.), (34., 113.)], 0xd2785a);
        }
        // ---------- fair prizes ----------
        "f_teddy" => {
            for x in [27., 69.] { a.oval(x, 106., 13., 8., 0xb98250); a.oval(x, 106., 6., 4.5, 0xe9c79c); }
            a.oval(48., 90., 23., 22., 0xb98250);
            a.oval(48., 93., 13., 13., 0xe9c79c);
            for x in [26., 70.] { a.oval(x, 84., 7., 11., 0xb98250); }
            for x in [30., 66.] { a.oval(x, 38., 9., 9., 0xb98250); a.oval(x, 39., 4.5, 4.5, 0xe9c79c); }
            a.oval(48., 54., 23., 20., 0xb98250);
            a.oval(48., 61., 10., 8., 0xe9c79c);
            a.oval(48., 57., 3.6, 2.6, 0x44292f);
            a.dot(39., 51., 2.4, 0x44292f);
            a.dot(57., 51., 2.4, 0x44292f);
            a.poly(&[(48., 75.), (36., 69.), (36., 82.)], 0xe2616a);
            a.poly(&[(48., 75.), (60., 69.), (60., 82.)], 0xe2616a);
            a.oval(48., 75., 3.6, 3.6, 0xf5c96b);
        }
        "f_ballons" => {
            let all = [(28., 34., 0xe2616au32), (68., 32., 0x5aa7dc), (48., 22., 0xf5c542), (36., 56., 0x7cc68a), (62., 56., 0xc08ae0)];
            for (x, y, _) in all { a.line(x, y + 15., 48., 100., 1.3, 0x8d7f86); }
            for (x, y, n) in all {
                a.poly(&[(x - 3., y + 19.), (x + 3., y + 19.), (x, y + 14.)], n);
                a.oval(x, y, 13., 16., n);
                a.c.draw_ellipse_center(x - 4., y - 6., 3., 5., Some(&Brush::Solid(Color::from_rgba8(255, 255, 255, 120))), None);
            }
            a.rect(36., 98., 24., 15., 4., 0xb98250);
            a.line(36., 105., 60., 105., 3., 0xe2616a);
        }
        "f_orgel" => {
            a.rect(20., 44., 56., 14., 4., 0xe9c15c);
            for i in 0..6 { a.rect(24. + i as f32 * 8.4, 22. + (i as f32 - 2.5).abs() * 4., 6., 26., 3., 0xf5dc9a); }
            a.rect(14., 56., 62., 40., 5., 0xb5433f);
            a.rect(21., 63., 48., 26., 3., 0xf7e3c0);
            a.flower(33., 76., 4., 0x5e7fae, 0xf5c96b);
            a.flower(57., 76., 4., 0x5e7fae, 0xf5c96b);
            a.star(45., 76., 7., 0xe9c15c);
            a.line(76., 76., 86., 76., 3., 0x6a6674);
            a.line(86., 76., 86., 66., 3., 0x6a6674);
            a.oval(86., 64., 3.6, 3.6, 0x7a4630);
            for x in [26., 64.] {
                a.oval(x, 104., 9., 9., 0x8f5a36);
                a.dot(x, 104., 3., 0xe9c15c);
            }
        }
        "f_karussell" => {
            a.rect(20., 106., 56., 8., 4., 0xe58a95);
            a.rect(46., 8., 5., 100., 2., 0xe9c15c);
            for i in 0..8 { a.line(46., 14. + i as f32 * 12., 51., 18. + i as f32 * 12., 1.6, 0xb8862e); }
            for (x, x1) in [(32., 26.), (40., 44.), (60., 56.), (66., 74.)] { a.line(x, 80., x1, 98., 6., 0xe6d8c4); }
            a.blob((14., 76.), &[(4., 84., 8., 96.), (18., 92., 20., 78.)], 0xc08ae0);
            a.oval(46., 72., 27., 14., 0xfffaf0);
            a.blob((56., 70.), &[(58., 50., 70., 40.), (82., 40., 88., 54.), (86., 60., 78., 57.), (76., 66., 72., 76.)], 0xfffaf0);
            a.blob((58., 62.), &[(52., 46., 68., 36.), (66., 46., 68., 52.), (64., 58., 64., 66.)], 0xc08ae0);
            a.dot(77., 49., 2., 0x44292f);
            a.blob((36., 60.), &[(48., 54., 58., 60.), (58., 76., 47., 78.), (36., 76., 36., 60.)], 0xe2616a);
            a.line(38., 72., 56., 72., 2.4, 0xf5c96b);
        }
        // ---------- festival mementos ----------
        "m_spring" => {
            for x in [16., 80.] { a.line(x, 113., x, 58., 5., 0x8a5a3c); }
            a.c.draw_arc_qt(RectF::new(16., 26., 64., 66.), 0, 180 * 16, Pen::round(col(0x8a5a3c), 5.));
            for i in 0..15 {
                let t = std::f32::consts::PI * i as f32 / 14.;
                let (x, y) = (48. - t.cos() * 32., 59. - t.sin() * 32.);
                a.dot(x + 3., y + 4., 5., 0x7cbf73);
                a.flower(x, y, 4.2, if i % 2 == 0 { 0xffc4d8 } else { 0xfff3f7 }, 0xffd75e);
            }
            for (x, y) in [(16., 74.), (80., 74.), (16., 92.), (80., 90.)] { a.flower(x, y, 3.6, 0xffc4d8, 0xffd75e); }
        }
        "m_summer" => {
            a.line(18., 113., 66., 52., 4., 0xb98250);
            a.line(76., 113., 34., 82., 4., 0xb98250);
            a.line(24., 100., 84., 46., 4., 0xb98250);
            a.poly(&[(18., 96.), (30., 105.), (88., 50.), (78., 40.)], 0xfff6e4);
            for i in 0..4 {
                let t = i as f32 * 0.27;
                let (x, y) = (18. + 60. * t, 96. - 56. * t);
                a.poly(&[(x, y), (x + 8., y - 7.5), (x + 19., y + 1.5), (x + 12., y + 9.)], 0x54b3c8);
            }
            a.oval(22., 76., 5., 9., 0xf7a14a);
            a.line(24., 67., 28., 58., 1.8, 0xe2616a);
            a.rect(16., 84., 13., 4., 2., 0xb98250);
        }
        "m_autumn" => {
            a.line(48., 113., 48., 50., 5., 0x8a5a3c);
            a.line(12., 62., 84., 62., 5., 0x8a5a3c);
            a.poly(&[(20., 54.), (76., 54.), (74., 70.), (62., 70.), (64., 98.), (32., 98.), (34., 70.), (22., 70.)], 0x5e7fae);
            a.rect(37., 78., 11., 11., 1., 0xe2a04a);
            a.line(39., 80., 46., 87., 1.4, 0x8a4a2c);
            for x in [14., 82.] { for d in [-4., 0., 4.] { a.line(x, 62., x + (x - 48.) * 0.12, 62. + d * 1.6, 2., 0xf0cf83); } }
            for x in (34..64).step_by(5) { a.line(x as f32, 98., x as f32, 104., 2., 0xf0cf83); }
            a.oval(48., 38., 15., 14., 0xf0cf83);
            a.dot(42., 37., 2.2, 0x44292f);
            a.dot(54., 37., 2.2, 0x44292f);
            a.poly(&[(47., 40.), (58., 42.), (47., 44.)], 0xf0843c);
            a.line(43., 47., 52., 48., 1.6, 0x44292f);
            a.oval(48., 26., 25., 5., 0x8f5a36);
            a.poly(&[(34., 25.), (42., 6.), (56., 8.), (62., 25.)], 0x8f5a36);
            a.line(36., 22., 61., 22., 4., 0xe2616a);
        }
        "m_halloween" => {
            a.glow(56., 62., 42., 0xffc65a, 130);
            a.line(22., 113., 22., 20., 5., 0x7a4630);
            a.line(22., 22., 56., 22., 4., 0x7a4630);
            a.line(56., 22., 56., 36., 1.6, 0x6a6674);
            a.oval(56., 62., 25., 27., 0xe8743a);
            for (x, rx) in [(56., 9.), (56., 18.)] { a.c.draw_ellipse_center(x, 62., rx, 27., None, Some(Pen::round(col(0xb9522a), 1.6))); }
            a.rect(45., 32., 22., 6., 2., 0x4d3a4c);
            a.rect(45., 86., 22., 6., 2., 0x4d3a4c);
            // The moon: a full circle with a bite out of it.
            a.dot(56., 62., 13., 0xffe9a0);
            a.dot(62., 58., 11., 0xe8743a);
            a.line(56., 92., 56., 102., 2., 0xffc65a);
            a.rect(12., 107., 20., 7., 3., 0x7a4630);
        }
        "m_winter" => {
            a.glow(48., 66., 46., 0xffe6a0, 90);
            a.rect(42., 100., 12., 13., 2., 0x8a5a3c);
            for (y, w) in [(104., 38.), (80., 30.), (58., 22.)] { a.poly(&[(48. - w, y), (48., y - 42.), (48. + w, y)], 0x3f8a5c); }
            for (i, (x, y)) in [(48., 32.), (40., 50.), (55., 54.), (32., 70.), (48., 72.), (64., 74.), (24., 96.), (40., 94.), (56., 97.), (72., 95.)].iter().enumerate() {
                a.glow(*x, *y, 6., 0xfff0b0, 160);
                a.dot(*x, *y, 2.8, [0xffd75e, 0xf28a8a, 0x8fd3f5][i % 3]);
            }
            a.star(48., 15., 11., 0xffd75e);
        }
        "m_new_year" => {
            for x in [28., 40., 58., 70.] { a.rect(x - 4., 100., 9., 13., 3., 0xe88fa4); }
            a.c.draw_arc_qt(RectF::new(4., 72., 14., 14.), 0, 300 * 16, Pen::round(col(0xe88fa4), 3.));
            a.oval(46., 84., 33., 23., 0xf6b2c0);
            a.poly(&[(60., 62.), (66., 48.), (74., 62.)], 0xe88fa4);
            a.oval(70., 78., 17., 16., 0xf6b2c0);
            a.oval(80., 81., 7., 6., 0xe88fa4);
            a.dot(78., 81., 1.4, 0x7a3a4c);
            a.dot(83., 81., 1.4, 0x7a3a4c);
            a.dot(68., 74., 2.2, 0x44292f);
            a.rect(34., 60., 20., 4., 2., 0x7a3a4c);
            a.line(40., 56., 40., 40., 2.4, 0x5a9a58);
            for (dx, dy) in [(-5., -4.), (5., -4.), (-5., 5.), (5., 5.)] { a.dot(40. + dx, 36. + dy, 5.4, 0x63b267); }
            a.dot(40., 36.5, 1.6, 0xe9f6d8);
            a.oval(34., 86., 6., 6., 0xf5c96b);
        }
        _ => return false,
    }
    true
}
