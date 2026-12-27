//! Cute pastel draggable desktop sticky notes backed by the SQLite `notes` table.

use tiny_skia::{Color, Pixmap};

use crate::gfx::layered_window::{monitor_for_point, on_a_screen, primary_monitor, LayeredWindow, WinEvent, WinEventKind};
use crate::gfx::text::{wrap_text, FontStyle};
use crate::gfx::{Brush, Canvas, Pen, RectF};
use crate::memory_store::{MemoryStore, StickyNote};

const NOTE_W: i32 = 210;
const NOTE_H: i32 = 156;
const COLORS: [&str; 4] = ["yellow", "pink", "mint", "sky"];

fn palette_for(name: &str) -> (Color, Color) {
    match name {
        "pink" => (Color::from_rgba8(255, 216, 232, 248), Color::from_rgba8(232, 162, 194, 255)),
        "mint" => (Color::from_rgba8(212, 245, 226, 248), Color::from_rgba8(142, 206, 170, 255)),
        "sky" => (Color::from_rgba8(214, 238, 255, 248), Color::from_rgba8(142, 194, 232, 255)),
        _ => (Color::from_rgba8(255, 244, 184, 248), Color::from_rgba8(226, 204, 114, 255)),
    }
}

fn next_color(cur: &str) -> &'static str {
    let idx = COLORS.iter().position(|c| *c == cur).unwrap_or(0);
    COLORS[(idx + 1) % COLORS.len()]
}

/// Text size on the screen the note hangs on.
fn scale(note: &StickyNote) -> f32 {
    monitor_for_point(note.x + NOTE_W / 2, note.y + NOTE_H / 2).text_scale()
}

fn render_note(note: &StickyNote) -> Option<Pixmap> {
    let k = scale(note);
    let mut pm = Pixmap::new((NOTE_W as f32 * k).ceil() as u32, (NOTE_H as f32 * k).ceil() as u32)?;
    let (bg, border) = palette_for(&note.color);
    let mut c = Canvas::new(&mut pm);
    c.scale(k, k);
    c.draw_rounded_rect(
        RectF::new(2.0, 2.0, (NOTE_W - 4) as f32, (NOTE_H - 4) as f32),
        12.0,
        12.0,
        Some(&Brush::Solid(bg)),
        Some(Pen::round(border, 1.8)),
    );
    // Top tape/header band
    c.draw_rounded_rect(
        RectF::new(2.0, 2.0, (NOTE_W - 4) as f32, 28.0),
        10.0,
        10.0,
        Some(&Brush::Solid(border)),
        None,
    );
    // Paw stamp on left of header
    let paw = Brush::Solid(Color::from_rgba8(90, 68, 52, 185));
    c.draw_ellipse_center(18.0, 18.0, 4.2, 3.0, Some(&paw), None);
    for (dx, dy) in [(-4.0, -4.5), (0.0, -5.8), (4.0, -4.5)] {
        c.draw_ellipse_center(18.0 + dx, 18.0 + dy, 1.7, 1.7, Some(&paw), None);
    }
    // Control glyph buttons: color (x=136), done (x=162), delete (x=186)
    let ink = Color::from_rgba8(58, 48, 40, 235);
    c.draw_text_baseline(FontStyle::Bold, 13.0, "●", 136.0, 20.0, ink);
    c.draw_text_baseline(FontStyle::Bold, 13.0, "✓", 162.0, 20.0, ink);
    c.draw_text_baseline(FontStyle::Bold, 14.0, "×", 186.0, 20.0, ink);

    let body = if note.text.trim().is_empty() {
        "..."
    } else {
        note.text.trim()
    };
    let lines = wrap_text(FontStyle::Regular, 13.5, body, (NOTE_W - 28) as f32);
    for (i, line) in lines.iter().take(6).enumerate() {
        c.draw_text_baseline(FontStyle::Regular, 13.5, line, 14.0, 52.0 + i as f32 * 18.0, ink);
    }
    Some(pm)
}

struct NoteCard {
    data: StickyNote,
    win: LayeredWindow,
    dragging: Option<(i32, i32)>,
}

pub struct StickyNotesManager {
    cards: Vec<NoteCard>,
    always_on_top: bool,
}

impl StickyNotesManager {
    pub fn new(always_on_top: bool) -> Self {
        Self {
            cards: Vec::new(),
            always_on_top,
        }
    }

    pub fn reload(&mut self, store: &MemoryStore) {
        self.cards.clear();
        for note in store.list_notes().into_iter().filter(|n| !n.done) {
            let mut win = LayeredWindow::new("DesktopCatStickyNote", self.always_on_top, false, true);
            win.show();
            let mut note = note;
            if !on_a_screen(note.x + NOTE_W / 2, note.y + 20) {
                // Its screen is gone: hang it where it can be seen (saved only when it is moved).
                let work = primary_monitor().work;
                let n = self.cards.len() as i32;
                (note.x, note.y) = (work.0 + 60 + n * 26, work.1 + 60 + n * 26);
            }
            if let Some(pm) = render_note(&note) {
                win.present(&pm, note.x, note.y, 1.0);
            }
            self.cards.push(NoteCard {
                data: note,
                win,
                dragging: None,
            });
        }
    }

    /// Window and first words of every note, for the keyboard.
    pub fn titles(&self) -> Vec<(isize, String)> {
        self.cards.iter().map(|c| (c.win.id(), c.data.text.trim().chars().take(24).collect())).collect()
    }

    pub fn hwnds(&self) -> Vec<isize> {
        self.cards.iter().map(|c| c.win.id()).collect()
    }

    pub fn hide_all(&mut self) {
        for c in &mut self.cards {
            c.win.hide();
        }
    }

    pub fn handle_event(&mut self, ev: &WinEvent, store: &MemoryStore) {
        let mut changed = false;
        for card in &mut self.cards {
            if card.win.id() != ev.hwnd {
                continue;
            }
            match ev.kind {
                WinEventKind::KeyDown { vk: 0x43, .. } => {
                    card.data.color = next_color(&card.data.color).to_string();
                    store.update_note(&card.data);
                    if let Some(pm) = render_note(&card.data) {
                        card.win.present(&pm, card.data.x, card.data.y, 1.0);
                    }
                }
                WinEventKind::KeyDown { vk: 0x0D, .. } => {
                    card.data.done = true;
                    store.update_note(&card.data);
                    changed = true;
                    break;
                }
                WinEventKind::KeyDown { vk: 0x2E, .. } => {
                    store.delete_note(card.data.id);
                    changed = true;
                    break;
                }
                WinEventKind::LeftDown { x, y, gx, gy } => {
                    let k = scale(&card.data);
                    let (x, y) = ((x as f32 / k) as i32, (y as f32 / k) as i32);
                    if y < 30 {
                        if (128..154).contains(&x) {
                            card.data.color = next_color(&card.data.color).to_string();
                            store.update_note(&card.data);
                            if let Some(pm) = render_note(&card.data) {
                                card.win.present(&pm, card.data.x, card.data.y, 1.0);
                            }
                            return;
                        }
                        if (154..180).contains(&x) {
                            card.data.done = true;
                            store.update_note(&card.data);
                            changed = true;
                            break;
                        }
                        if x >= 180 {
                            store.delete_note(card.data.id);
                            changed = true;
                            break;
                        }
                    }
                    card.dragging = Some((gx - card.data.x, gy - card.data.y));
                }
                WinEventKind::MouseMove { gx, gy, left_down: true, .. } => {
                    if let Some((ox, oy)) = card.dragging {
                        card.data.x = gx - ox;
                        card.data.y = gy - oy;
                        if let Some(pm) = render_note(&card.data) {
                            card.win.present(&pm, card.data.x, card.data.y, 1.0);
                        }
                    }
                }
                WinEventKind::LeftUp { .. } => {
                    if card.dragging.take().is_some() {
                        store.update_note(&card.data);
                    }
                }
                _ => {}
            }
        }
        if changed {
            self.reload(store);
        }
    }
}
