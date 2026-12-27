//! A small card floating on the desktop: text and buttons, for mouse and keyboard. What it shows
//! is a plain list of rows, so whoever owns it can build and test that without a window.

use tiny_skia::{Color, Pixmap};

use crate::gfx::layered_window::{monitor_for_point, CursorShape, LayeredWindow, WinEvent, WinEventKind};
use crate::gfx::text::{measure_text, wrap_text, FontStyle};
use crate::gfx::{Brush, Canvas, Pen, RectF};
use crate::windows::floating_card::{accent_pink, draw_card_chrome, input_bg, input_border, place_floating_card, text_muted, text_white, ButtonRect, ARROW_H, CARD_M};

pub const WIDTH: f32 = 440.0;
const PAD: f32 = 16.0;
const HEAD: f32 = 42.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    Plain,
    Accent,
    /// Chosen or switched on.
    On,
    /// Shown but not possible right now.
    Off,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Btn<A> {
    pub text: String,
    pub look: Look,
    pub act: A,
}

impl<A> Btn<A> {
    pub fn new(text: impl Into<String>, act: A) -> Self {
        Self { text: text.into(), look: Look::Plain, act }
    }
    pub fn accent(mut self) -> Self {
        self.look = Look::Accent;
        self
    }
    pub fn on(mut self, on: bool) -> Self {
        if on {
            self.look = Look::On;
        }
        self
    }
    pub fn enabled(mut self, yes: bool) -> Self {
        if !yes {
            self.look = Look::Off;
        }
        self
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Row<A> {
    Title(String),
    Text(String),
    Small(String),
    /// Side by side, wrapping.
    Buttons(Vec<Btn<A>>),
    /// A label on the left, its buttons on the right.
    Line(String, Vec<Btn<A>>),
    /// Equal squares: columns, height.
    Grid(usize, f32, Vec<Btn<A>>),
}

struct Placed<A> {
    at: ButtonRect,
    look: Look,
    act: A,
}

pub struct DeskCard<A> {
    win: Option<LayeredWindow>,
    title: String,
    rows: Vec<Row<A>>,
    back: bool,
    spots: Vec<Placed<A>>,
    body: Option<Pixmap>,
    body_h: f32,
    view_h: f32,
    scroll: f32,
    focus: Option<usize>,
    hover: Option<usize>,
    k: f32,
    anchor: (i32, i32),
    /// Moved by hand: distance from the place it would have.
    moved: (i32, i32),
    drag: Option<((i32, i32), (i32, i32), bool)>,
    back_btn: ButtonRect,
    close_btn: ButtonRect,
    pub topmost: bool,
    /// Keys that press a button wherever the focus is.
    pub keys: Vec<(u16, A)>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum CardEvent<A> {
    Act(A),
    Back,
    Close,
}

impl<A: Clone + PartialEq> DeskCard<A> {
    pub fn new(topmost: bool) -> Self {
        let zero = ButtonRect::new(0.0, 0.0, 0.0, 0.0);
        Self { win: None, title: String::new(), rows: vec![], back: false, spots: vec![], body: None, body_h: 0.0, view_h: 0.0, scroll: 0.0, focus: None, hover: None, k: 1.0, anchor: (0, 0), moved: (0, 0), drag: None, back_btn: zero, close_btn: zero, topmost, keys: vec![] }
    }

    pub fn win_id(&self) -> Option<isize> {
        self.win.as_ref().map(LayeredWindow::id)
    }

    pub fn is_open(&self) -> bool {
        self.win.as_ref().is_some_and(|w| w.is_visible())
    }

    pub fn hide(&mut self) {
        if let Some(w) = &mut self.win {
            w.hide();
        }
        (self.scroll, self.focus, self.hover, self.drag) = (0.0, None, None, None);
        self.rows.clear();
    }

    /// Gives it the keyboard. Only after the player asked for the card.
    pub fn take_focus(&self) {
        if let Some(w) = &self.win {
            w.force_foreground();
        }
    }

    /// A different page: starts at the top again.
    pub fn turn_page(&mut self) {
        (self.scroll, self.focus, self.hover) = (0.0, None, None);
    }

    /// Shows these rows; does nothing when they are already there.
    pub fn show(&mut self, title: &str, back: bool, rows: Vec<Row<A>>, anchor: (i32, i32)) {
        let open = self.is_open();
        if open && self.title == title && self.rows == rows && self.anchor == anchor && self.back == back {
            return;
        }
        (self.title, self.rows, self.anchor, self.back) = (title.into(), rows, anchor, back);
        self.k = monitor_for_point(anchor.0, anchor.1).text_scale();
        self.layout();
        self.render();
        if !open {
            if let Some(w) = &mut self.win {
                w.show();
            }
        }
    }

    fn layout(&mut self) {
        let k = self.k;
        let (spots, h) = lay_out(&self.rows, None);
        self.spots = spots;
        self.body_h = h;
        self.body = Pixmap::new(((WIDTH - CARD_M * 2.0) * k) as u32, (h * k).ceil().max(1.0) as u32);
        self.focus = self.focus.filter(|f| *f < self.spots.len());
        self.hover = self.hover.filter(|f| *f < self.spots.len());
    }

    fn render(&mut self) {
        let k = self.k;
        let work = monitor_for_point(self.anchor.0, self.anchor.1).work;
        let frame = CARD_M * 2.0 + ARROW_H + HEAD + 10.0;
        // Below the card the place itself stays in sight.
        let room = ((self.anchor.1 - work.1) as f32 / k).max(work.3 as f32 / k * 0.45) - 10.0;
        self.view_h = self.body_h.min((room - frame).max(120.0));
        self.scroll = self.scroll.clamp(0.0, self.body_h - self.view_h);
        let card_h = self.view_h + frame;
        let (pw, ph) = ((WIDTH * k).round() as i32, (card_h * k).round() as i32);
        let mut at = place_floating_card(self.anchor.0, self.anchor.1, pw, ph, work, true);
        at.win_x = (at.win_x + self.moved.0).clamp(work.0 - pw / 2, work.0 + work.2 - pw / 2);
        at.win_y = (at.win_y + self.moved.1).clamp(work.1 - 10, work.1 + work.3 - 60);
        let Some(mut pm) = Pixmap::new(pw as u32, ph as u32) else { return };
        let arrow = self.moved == (0, 0);
        let body = draw_card_chrome(&mut pm, WIDTH, card_h, at.arrow_on_top, at.arrow_local_x / k, arrow);
        let mut c = Canvas::new(&mut pm);
        c.scale(k, k);
        let mut x = body.x + PAD;
        if self.back {
            self.back_btn = ButtonRect::new(body.x + 10.0, body.y + 8.0, 28.0, 26.0);
            chip(&mut c, self.back_btn, "‹", 20.0);
            x += 28.0;
        } else {
            self.back_btn = ButtonRect::new(0.0, 0.0, 0.0, 0.0);
        }
        c.draw_text_baseline(FontStyle::Bold, 16.0, &self.title, x, body.y + 27.0, text_white());
        self.close_btn = ButtonRect::new(body.x + body.w - 38.0, body.y + 8.0, 28.0, 26.0);
        chip(&mut c, self.close_btn, "×", 17.0);
        if let Some(b) = &mut self.body {
            b.fill(Color::TRANSPARENT);
            let mut bc = Canvas::new(b);
            bc.scale(k, k);
            lay_out(&self.rows, Some((&mut bc, self.focus, self.hover)));
            // Only the visible part of the list.
            let top = (self.scroll * k) as u32;
            let h = ((self.view_h * k) as u32).min(b.height().saturating_sub(top));
            if let Some(part) = tiny_skia::IntRect::from_xywh(0, top as i32, b.width(), h.max(1)).and_then(|r| b.as_ref().clone_rect(r)) {
                c.draw_pixmap_at(&part, body.x, body.y + HEAD, part.width() as f32 / k, part.height() as f32 / k, 1.0);
            }
            if self.body_h > self.view_h + 1.0 {
                let track = self.view_h - 8.0;
                let len = (track * self.view_h / self.body_h).max(24.0);
                let y = body.y + HEAD + 4.0 + (track - len) * self.scroll / (self.body_h - self.view_h);
                c.draw_rounded_rect(RectF::new(body.x + body.w - 8.0, y, 4.0, len), 2.0, 2.0, Some(&Brush::Solid(text_muted())), None);
            }
        }
        let topmost = self.topmost;
        let win = self.win.get_or_insert_with(|| {
            let w = LayeredWindow::new("DesktopCatCard", topmost, false, false);
            w.set_cursor(CursorShape::Arrow);
            w
        });
        win.present(&pm, at.win_x, at.win_y, 1.0);
    }

    fn spot_at(&self, x: f32, y: f32) -> Option<usize> {
        let top = CARD_M + if self.on_top() { ARROW_H } else { 0.0 } + HEAD;
        if y < top || y > top + self.view_h {
            return None;
        }
        self.spots.iter().position(|s| s.look != Look::Off && s.at.contains(x - CARD_M, y - top + self.scroll))
    }

    fn on_top(&self) -> bool {
        // The head sits lower when the arrow points up.
        self.close_btn.y > CARD_M + 9.0
    }

    fn move_focus(&mut self, by: isize) {
        let live: Vec<usize> = (0..self.spots.len()).filter(|i| self.spots[*i].look != Look::Off).collect();
        if live.is_empty() {
            return;
        }
        let at = self.focus.and_then(|f| live.iter().position(|l| *l == f));
        let next = match at {
            Some(i) => (i as isize + by).rem_euclid(live.len() as isize) as usize,
            None if by > 0 => 0,
            None => live.len() - 1,
        };
        let b = self.spots[live[next]].at;
        self.focus = Some(live[next]);
        if b.y < self.scroll {
            self.scroll = b.y - 6.0;
        } else if b.y + b.h > self.scroll + self.view_h {
            self.scroll = b.y + b.h - self.view_h + 6.0;
        }
        self.render();
    }

    pub fn handle_event(&mut self, ev: &WinEvent) -> Option<CardEvent<A>> {
        if !self.is_open() || self.win.as_ref().is_none_or(|w| w.id() != ev.hwnd) {
            return None;
        }
        let k = self.k;
        match ev.kind {
            WinEventKind::MouseMove { x, y, gx, gy, .. } => {
                if let Some((from, start, dragging)) = &mut self.drag {
                    let (dx, dy) = (gx - from.0, gy - from.1);
                    if *dragging || dx.abs() + dy.abs() > 6 {
                        *dragging = true;
                        self.moved = (start.0 + dx, start.1 + dy);
                        self.render();
                    }
                    return None;
                }
                let hover = self.spot_at(x as f32 / k, y as f32 / k);
                if hover != self.hover {
                    self.hover = hover;
                    if let Some(w) = &self.win {
                        w.set_cursor(if hover.is_some() { CursorShape::Hand } else { CursorShape::Arrow });
                    }
                    self.render();
                }
            }
            WinEventKind::MouseLeave if self.hover.take().is_some() => self.render(),
            WinEventKind::LeftDown { x, y, gx, gy } => {
                self.take_focus();
                if self.spot_at(x as f32 / k, y as f32 / k).is_none() {
                    self.drag = Some(((gx, gy), self.moved, false));
                    if let Some(w) = &self.win {
                        w.set_capture(true);
                    }
                }
            }
            WinEventKind::LeftUp { x, y, .. } => {
                if let Some((_, _, dragged)) = self.drag.take() {
                    if let Some(w) = &self.win {
                        w.set_capture(false);
                    }
                    if dragged {
                        return None;
                    }
                }
                let (lx, ly) = (x as f32 / k, y as f32 / k);
                if self.close_btn.contains(lx, ly) {
                    return Some(CardEvent::Close);
                }
                if self.back && self.back_btn.contains(lx, ly) {
                    return Some(CardEvent::Back);
                }
                return self.spot_at(lx, ly).map(|i| CardEvent::Act(self.spots[i].act.clone()));
            }
            WinEventKind::Wheel { delta, .. } => {
                let old = self.scroll;
                self.scroll = (self.scroll - delta as f32 * 0.5).clamp(0.0, (self.body_h - self.view_h).max(0.0));
                if old != self.scroll {
                    self.render();
                }
            }
            // A chosen button keeps the space bar.
            WinEventKind::KeyDown { vk, .. } if self.keys.iter().any(|k| k.0 == vk) && !(vk == 0x20 && self.focus.is_some()) => {
                return self.keys.iter().find(|k| k.0 == vk).map(|k| CardEvent::Act(k.1.clone()));
            }
            WinEventKind::KeyDown { vk, shift, .. } => match vk {
                0x1B => return Some(if self.back { CardEvent::Back } else { CardEvent::Close }),
                0x09 => self.move_focus(if shift { -1 } else { 1 }),
                0x27 | 0x28 => self.move_focus(1),
                0x25 | 0x26 => self.move_focus(-1),
                0x0D | 0x20 => return self.focus.and_then(|f| self.spots.get(f)).filter(|s| s.look != Look::Off).map(|s| CardEvent::Act(s.act.clone())),
                _ => {}
            },
            _ => {}
        }
        None
    }

    /// Card as a picture, for tests and previews.
    #[cfg(test)]
    pub fn picture(title: &str, rows: &[Row<A>]) -> Pixmap {
        let (_, h) = lay_out(rows, None);
        let full = h + CARD_M * 2.0 + HEAD + 10.0;
        let mut pm = Pixmap::new(WIDTH as u32, full as u32).unwrap();
        let body = draw_card_chrome(&mut pm, WIDTH, full, false, 200.0, false);
        let mut c = Canvas::new(&mut pm);
        c.draw_text_baseline(FontStyle::Bold, 16.0, title, body.x + PAD, body.y + 27.0, text_white());
        c.translate(body.x, body.y + HEAD);
        lay_out(rows, Some((&mut c, None, None)));
        pm
    }
}

fn chip(c: &mut Canvas, b: ButtonRect, text: &str, px: f32) {
    c.draw_rounded_rect(b.rect(), 8.0, 8.0, Some(&Brush::Solid(input_bg())), Some(Pen::round(input_border(), 1.0)));
    c.draw_text_upright(FontStyle::Bold, px, b.rect(), text, text_white());
}

fn button<A>(c: &mut Canvas, b: &Btn<A>, at: ButtonRect, focus: bool, hover: bool, px: f32) {
    let faded = |c: Color, a: f32| Color::from_rgba(c.red(), c.green(), c.blue(), c.alpha() * a).unwrap_or(c);
    let (fill, ink) = match b.look {
        Look::Accent | Look::On => (accent_pink(), Color::from_rgba8(24, 24, 30, 255)),
        Look::Plain => (input_bg(), text_white()),
        Look::Off => (faded(input_bg(), 0.4), faded(text_muted(), 0.7)),
    };
    c.draw_rounded_rect(at.rect(), 9.0, 9.0, Some(&Brush::Solid(fill)), Some(Pen::round(if hover { accent_pink() } else { input_border() }, if hover { 1.8 } else { 1.0 })));
    if focus {
        let r = at.rect();
        c.draw_rounded_rect(RectF::new(r.x - 2.5, r.y - 2.5, r.w + 5.0, r.h + 5.0), 11.0, 11.0, None, Some(Pen::round(text_white(), 2.0)));
    }
    c.draw_text_upright(if b.look == Look::Accent { FontStyle::Bold } else { FontStyle::Regular }, px, at.rect(), &b.text, ink);
}

/// Places every row and, with a canvas, draws it. Returns the buttons and the height used.
fn lay_out<A: Clone>(rows: &[Row<A>], mut draw: Option<(&mut Canvas, Option<usize>, Option<usize>)>) -> (Vec<Placed<A>>, f32) {
    let w = WIDTH - CARD_M * 2.0 - PAD * 2.0;
    let (mut y, mut out) = (4.0, Vec::new());
    let mut put = |b: &Btn<A>, at: ButtonRect, px: f32, draw: &mut Option<(&mut Canvas, Option<usize>, Option<usize>)>| {
        if let Some((c, focus, hover)) = draw {
            button(c, b, at, *focus == Some(out.len()), *hover == Some(out.len()), px);
        }
        out.push(Placed { at, look: b.look, act: b.act.clone() });
    };
    let words = |text: &str, style, px: f32, col: Color, x: f32, w: f32, y: f32, draw: &mut Option<(&mut Canvas, Option<usize>, Option<usize>)>| {
        let lines = wrap_text(style, px, text, w);
        if let Some((c, ..)) = draw {
            for (i, l) in lines.iter().enumerate() {
                c.draw_text_baseline(style, px, l, x, y + px + i as f32 * px * 1.42, col);
            }
        }
        lines.len().max(1) as f32 * px * 1.42
    };
    let wide = |b: &Btn<A>| (measure_text(FontStyle::Bold, 13.0, &b.text).0 + 24.0).clamp(36.0, w);
    for row in rows {
        match row {
            Row::Title(t) => {
                y += 6.0;
                y += words(t, FontStyle::Bold, 14.5, accent_pink(), PAD, w, y, &mut draw) + 5.0;
            }
            Row::Text(t) => y += words(t, FontStyle::Regular, 14.0, text_white(), PAD, w, y, &mut draw) + 6.0,
            Row::Small(t) => y += words(t, FontStyle::Regular, 12.5, text_muted(), PAD, w, y, &mut draw) + 6.0,
            Row::Buttons(bs) => {
                let mut x = 0.0;
                for b in bs {
                    let bw = wide(b);
                    if x > 0.0 && x + bw > w {
                        (x, y) = (0.0, y + 38.0);
                    }
                    put(b, ButtonRect::new(PAD + x, y, bw, 32.0), 13.0, &mut draw);
                    x += bw + 7.0;
                }
                y += 40.0;
            }
            Row::Line(t, bs) => {
                let right: f32 = bs.iter().map(|b| wide(b) + 6.0).sum();
                let h = words(t, FontStyle::Regular, 13.5, text_white(), PAD, (w - right - 4.0).max(90.0), y + 5.0, &mut draw);
                let mut x = PAD + w - right + 6.0;
                for b in bs {
                    put(b, ButtonRect::new(x, y, wide(b), 28.0), 13.0, &mut draw);
                    x += wide(b) + 6.0;
                }
                y += h.max(24.0) + 10.0;
            }
            Row::Grid(cols, h, bs) => {
                let bw = (w - 6.0 * (*cols as f32 - 1.0)) / *cols as f32;
                for (i, b) in bs.iter().enumerate() {
                    let at = ButtonRect::new(PAD + (i % cols) as f32 * (bw + 6.0), y + (i / cols) as f32 * (h + 6.0), bw, *h);
                    put(b, at, if *h > 44.0 { 26.0 } else { 13.0 }, &mut draw);
                }
                y += bs.len().div_ceil(*cols) as f32 * (h + 6.0) + 3.0;
            }
        }
    }
    (out, y + 6.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_never_overlap_and_stay_inside() {
        let rows = vec![
            Row::Title("Garten".into()),
            Row::Buttons((0..9).map(|i| Btn::new(format!("Knopf {i}"), i)).collect()),
            Row::Line("Ein sehr langer Text, der auf keinen Fall in eine einzige Zeile passt, wirklich nicht".into(), vec![Btn::new("Kochen", 20), Btn::new("5×", 21)]),
            Row::Grid(4, 60.0, (30..42).map(|i| Btn::new("x", i)).collect()),
        ];
        let (spots, h) = lay_out(&rows, None);
        assert_eq!(spots.len(), 9 + 2 + 12);
        for (i, a) in spots.iter().enumerate() {
            assert!(a.at.x >= 0.0 && a.at.x + a.at.w <= WIDTH - CARD_M * 2.0 && a.at.y + a.at.h <= h);
            for b in &spots[..i] {
                assert!(a.at.x >= b.at.x + b.at.w || b.at.x >= a.at.x + a.at.w || a.at.y >= b.at.y + b.at.h || b.at.y >= a.at.y + a.at.h, "{:?} {:?}", a.at, b.at);
            }
        }
    }
}
