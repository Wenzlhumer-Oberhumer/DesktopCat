//! The desktop without a mouse: Ctrl+Alt+N walks from thing to thing. A ring shows where the
//! keyboard is; arrows push the thing, Enter clicks it. The keys become the same window events
//! the mouse sends, so every thing keeps its one way of reacting.

use super::*;
use crate::gfx::layered_window::{focus_window, LayeredWindow, WinEvent, WinEventKind};
use crate::season_world::surfaces::window_bounds as window_rect;
use crate::gfx::text::{measure_text, FontStyle};
use crate::gfx::{Brush, Canvas, Pen, RectF};
use tiny_skia::{Color, Pixmap};

pub(super) struct Thing {
    pub id: isize,
    pub name: String,
    /// A card that reads the keyboard itself: it only needs the focus.
    pub reads_keys: bool,
}

pub(super) struct Hand {
    ring: LayeredWindow,
    at: Option<isize>,
    name: String,
    shown: Option<(i32, i32, i32, i32)>,
}

const STEP: i32 = 24;

/// What the mouse would have sent. `rect` is the thing on the screen.
fn as_mouse(id: isize, rect: (i32, i32, i32, i32), vk: u16, shift: bool) -> Vec<WinEvent> {
    let (x, y) = (rect.2 / 2, rect.3 / 2);
    let (gx, gy) = (rect.0 + x, rect.1 + y);
    let ev = |kind| WinEvent { hwnd: id, kind };
    let down = ev(WinEventKind::LeftDown { x, y, gx, gy });
    let step = if shift { 6 } else { STEP };
    let (dx, dy) = match vk {
        0x25 => (-step, 0),
        0x26 => (0, -step),
        0x27 => (step, 0),
        0x28 => (0, step),
        0x0D | 0x20 => return vec![down, ev(WinEventKind::LeftUp { x, y, gx, gy }), ev(WinEventKind::KeyDown { vk, ctrl: false, shift })],
        0x5D => return vec![ev(WinEventKind::RightUp { x, y, gx, gy })],
        _ => return vec![ev(WinEventKind::KeyDown { vk, ctrl: false, shift })],
    };
    let (gx, gy) = (gx + dx, gy + dy);
    let moved = |left_down| WinEventKind::MouseMove { x: x + dx, y: y + dy, gx, gy, left_down };
    vec![down, ev(moved(true)), ev(moved(true)), ev(WinEventKind::LeftUp { x: x + dx, y: y + dy, gx, gy })]
}

impl Hand {
    pub fn new() -> Self {
        Self { ring: LayeredWindow::new("DesktopCatKeyboard", true, true, false), at: None, name: String::new(), shown: None }
    }

    pub fn next(&mut self, things: Vec<Thing>, back: bool) {
        let live: Vec<Thing> = things.into_iter().filter(|t| window_rect(t.id).is_some()).collect();
        let Some(n) = std::num::NonZeroUsize::new(live.len()) else { return self.hide() };
        let i = match live.iter().position(|t| Some(t.id) == self.at) {
            Some(i) if back => (i + n.get() - 1) % n,
            Some(i) => (i + 1) % n,
            None => 0,
        };
        let t = &live[i];
        self.at = Some(t.id);
        self.name = t.name.clone();
        self.shown = None;
        if t.reads_keys {
            self.ring.hide();
            focus_window(t.id);
        } else {
            self.place();
            self.ring.show();
            self.ring.force_foreground();
        }
    }

    pub fn hide(&mut self) {
        self.at = None;
        self.shown = None;
        self.ring.hide();
    }

    /// Turns keys on the ring into events for the thing. Some(back): the player wants the next one.
    pub fn translate(&mut self, events: &mut Vec<WinEvent>) -> Option<bool> {
        let mine = self.ring.id();
        let mut next = None;
        let mut out = Vec::new();
        for ev in events.iter().filter(|e| e.hwnd == mine) {
            match ev.kind {
                WinEventKind::KillFocus if self.ring.is_visible() => self.hide(),
                WinEventKind::KeyDown { vk: 0x1B, .. } => self.hide(),
                WinEventKind::KeyDown { vk: 0x09, shift, .. } => next = Some(shift),
                WinEventKind::KeyDown { vk, shift, .. } => {
                    if let Some((id, rect)) = self.at.and_then(|id| Some((id, window_rect(id)?))) {
                        out.extend(as_mouse(id, rect, vk, shift));
                    }
                }
                _ => {}
            }
        }
        events.extend(out);
        next
    }

    /// Follows the thing; goes away with it.
    pub fn tick(&mut self) {
        if self.ring.is_visible() {
            self.place();
        }
    }

    fn place(&mut self) {
        let Some(rect) = self.at.and_then(window_rect) else { return self.hide() };
        if self.shown == Some(rect) {
            return;
        }
        self.shown = Some(rect);
        let mon = crate::gfx::layered_window::monitor_for_point(rect.0 + rect.2 / 2, rect.1 + rect.3 / 2);
        let k = mon.text_scale();
        let hint = crate::dialogs::bi("Pfeile: schieben · Enter: benutzen · Tab: weiter · Esc", "Arrows: move · Enter: use · Tab: next · Esc");
        let wide = measure_text(FontStyle::Bold, 13.0, &self.name).0.max(measure_text(FontStyle::Regular, 11.5, hint).0) + 24.0;
        let (rw, rh) = (rect.2 as f32 / k + 12.0, rect.3 as f32 / k + 12.0);
        let (w, h) = (wide.max(rw), rh + 48.0);
        let Some(mut pm) = Pixmap::new((w * k).ceil() as u32, (h * k).ceil() as u32) else { return };
        let below = (rect.1 - mon.full.1) as f32 / k < 56.0;
        let (label_y, ring_y) = if below { (rh + 4.0, 0.0) } else { (0.0, 48.0) };
        let accent = crate::windows::floating_card::accent_pink();
        // At the screen's edge the name moves inwards; the ring stays around the thing.
        let mid = rect.0 + rect.2 / 2 - pm.width() as i32 / 2;
        let x = inside(mid, pm.width() as i32, mon.full);
        let mut c = Canvas::new(&mut pm);
        c.scale(k, k);
        let ring = RectF::new((w - rw) / 2.0 + (mid - x) as f32 / k + 2.5, ring_y + 2.5, rw - 5.0, rh - 5.0);
        // Dark under bright: visible on any wallpaper.
        c.draw_rounded_rect(ring, 12.0, 12.0, None, Some(Pen::round(Color::from_rgba8(20, 18, 24, 220), 5.0)));
        c.draw_rounded_rect(ring, 12.0, 12.0, None, Some(Pen::round(accent, 2.6)));
        let pill = RectF::new((w - wide) / 2.0 + 1.0, label_y + 1.0, wide - 2.0, 42.0);
        c.draw_rounded_rect(pill, 10.0, 10.0, Some(&Brush::Solid(crate::windows::floating_card::bg_top())), Some(Pen::round(accent, 1.4)));
        c.draw_text_baseline(FontStyle::Bold, 13.0, &self.name, pill.x + 11.0, pill.y + 17.0, crate::windows::floating_card::text_white());
        c.draw_text_baseline(FontStyle::Regular, 11.5, hint, pill.x + 11.0, pill.y + 34.0, crate::windows::floating_card::text_muted());
        let y = rect.1 - ((ring_y + 6.0) * k) as i32;
        self.ring.present(&pm, x, y, 1.0);
    }
}

/// `x` for something `w` wide so that it is fully on the screen.
fn inside(x: i32, w: i32, screen: (i32, i32, i32, i32)) -> i32 {
    x.min(screen.0 + screen.2 - w).max(screen.0)
}

impl App {
    /// Everything on the desktop that reacts to a click or can be moved.
    pub(super) fn things(&self) -> Vec<Thing> {
        use crate::dialogs::bi;
        let mut v = Vec::new();
        let mut add = |id: isize, name: String, reads_keys: bool| v.push(Thing { id, name, reads_keys });
        for id in [Some(self.update_prompt.win.id()), Some(self.icard.win.id()), self.village.card_id(), self.review.card_id()].into_iter().flatten() {
            add(id, String::new(), true);
        }
        if !self.seasons_only && self.season_world.mode.shows_cat() {
            let pet = &self.pet;
            add(pet.win.id(), self.cfg.get_str("pet.name", "Kylie"), false);
            add(self.post_signal.win_id(), bi("Post", "Post").into(), false);
            for (id, text) in self.sticky_notes.titles() {
                add(id, format!("{text} · {}", bi("Enter: erledigt, C: Farbe, Entf: weg", "Enter: done, C: colour, Del: remove")), false);
            }
            for f in &self.room {
                add(f.win.id(), crate::windows::house::label(&f.kind), false);
            }
            add(self.bed.win.id(), bi("Körbchen", "Bed").into(), false);
            add(self.yarn.win.id(), bi("Wollknäuel", "Yarn").into(), false);
            add(self.play.toy.win_id(), bi("Spielzeug", "Toy").into(), false);
            add(self.snowball.win_id(), bi("Schneeball", "Snowball").into(), false);
            for id in self.bubbles.win_ids() {
                add(id, bi("Seifenblase", "Bubble").into(), false);
            }
            for c in &self.companions {
                add(c.win.id(), bi("Begleiter", "Companion").into(), false);
            }
        }
        add(self.collectible.win_id(), bi("Fundstück", "Find").into(), false);
        for id in self.season_world.props.hwnds() {
            add(id, bi("Saison-Objekt", "Season object").into(), false);
        }
        v
    }
}

#[cfg(test)]
#[test]
fn keys_do_what_the_mouse_does() {
    let r = (100, 200, 96, 120);
    let kinds = |vk| as_mouse(7, r, vk, false).into_iter().map(|e| e.kind).collect::<Vec<_>>();
    assert!(matches!(kinds(0x27)[..], [WinEventKind::LeftDown { gx: 148, .. }, WinEventKind::MouseMove { left_down: true, .. }, _, WinEventKind::LeftUp { gx: 172, gy: 260, .. }]));
    assert!(matches!(kinds(0x0D)[..], [WinEventKind::LeftDown { .. }, WinEventKind::LeftUp { gx: 148, gy: 260, .. }, WinEventKind::KeyDown { .. }]));
    assert!(matches!(kinds(0x2E)[..], [WinEventKind::KeyDown { vk: 0x2E, .. }]));
    assert_eq!([-90, 300, 1800].map(|x| inside(x, 280, (0, 0, 1920, 1080))), [0, 300, 1640]);
    // Furniture really moves by one step and is not "clicked" by it.
    let mut f = crate::windows::furniture::Furniture::new("lamp", 100, 200, false, "main".into());
    let id = f.win.id();
    let ended = as_mouse(id, r, 0x27, false).iter().map(|e| f.handle_event(e)).last();
    assert_eq!((ended, f.x, f.clicked), (Some(true), 100 + STEP, false));
    for e in as_mouse(id, r, 0x0D, false) {
        f.handle_event(&e);
    }
    assert!(f.clicked);
}
