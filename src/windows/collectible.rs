//! Seasonal mini-game (#8): every few minutes a seasonal collectible floats somewhere
//! on the desktop (egg, firefly, golden leaf, snowball, …). Click it before it drifts away
//! for treats; the per-season count is kept as a collection.

use std::time::{Duration, Instant};

use rand::Rng;
use tiny_skia::{Color, Pixmap};

use crate::gfx::layered_window::{primary_monitor, CursorShape, LayeredWindow, WinEvent, WinEventKind};
use crate::gfx::{Brush, Canvas, Pen};
use crate::season_world::ActiveTheme;

const S: i32 = 56;
const LIFETIME: Duration = Duration::from_secs(14);
// ponytail: fixed spawn cadence; make it a setting if people find it too often/rare.
const EVERY: Duration = Duration::from_secs(4 * 60);

pub fn item_for(theme: ActiveTheme) -> (&'static str, &'static str, &'static str) {
    // (id, German, English)
    match theme {
        ActiveTheme::Spring => ("egg", "Osterei", "Easter egg"),
        ActiveTheme::Summer => ("firefly", "Glühwürmchen", "Firefly"),
        ActiveTheme::Autumn => ("leaf", "Goldenes Blatt", "Golden leaf"),
        ActiveTheme::Halloween => ("pumpkin", "Leuchtkürbis", "Glowing pumpkin"),
        ActiveTheme::Winter => ("snowball", "Glitzer-Schneeball", "Sparkly snowball"),
        ActiveTheme::NewYear => ("spark", "Wunschfunke", "Wish spark"),
        ActiveTheme::StarryNight => ("star", "Sternschnuppe", "Shooting star"),
    }
}

pub struct Collectible {
    win: LayeredWindow,
    theme: ActiveTheme,
    x: f32,
    y: f32,
    vx: f32,
    born: Option<Instant>,
    next_spawn: Instant,
}

impl Collectible {
    pub fn new() -> Self {
        let win = LayeredWindow::new("DesktopCatCollectible", true, false, true);
        win.set_cursor(CursorShape::Hand);
        Self {
            win,
            theme: ActiveTheme::Winter,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            born: None,
            next_spawn: Instant::now() + Duration::from_secs(90),
        }
    }

    /// Returns Some(theme) when the user caught it.
    pub fn win_id(&self) -> isize {
        self.win.id()
    }

    pub fn handle_event(&mut self, ev: &WinEvent) -> Option<ActiveTheme> {
        if ev.hwnd != self.win.id() || self.born.is_none() {
            return None;
        }
        if let WinEventKind::LeftDown { .. } = ev.kind {
            self.born = None;
            self.win.hide();
            self.next_spawn = Instant::now() + EVERY;
            return Some(self.theme);
        }
        None
    }

    pub fn tick(&mut self, theme: ActiveTheme, enabled: bool) {
        if theme != self.theme {
            self.theme = theme;
            self.born = None;
            self.win.hide();
            self.next_spawn = Instant::now() + Duration::from_secs(30);
        }
        if !enabled {
            if self.born.take().is_some() {
                self.win.hide();
            }
            return;
        }
        let Some(born) = self.born else {
            if Instant::now() >= self.next_spawn {
                let mon = primary_monitor();
                let mut rng = rand::thread_rng();
                self.theme = theme;
                self.x = (mon.work.0 + rng.gen_range(80..(mon.work.2 - 80).max(81))) as f32;
                self.y = (mon.work.1 + rng.gen_range(80..(mon.work.3 / 2).max(81))) as f32;
                let center = mon.work.0 + mon.work.2 / 2;
                let dir = if self.x < center as f32 { 1.0 } else { -1.0 };
                self.vx = dir * rng.gen_range(0.08..0.3);
                self.born = Some(Instant::now());
                self.win.show();
            }
            return;
        };
        let age = born.elapsed();
        if age >= LIFETIME {
            self.born = None;
            self.win.hide();
            self.next_spawn = Instant::now() + EVERY;
            return;
        }
        let t = age.as_secs_f32();
        self.x += self.vx;
        let bob = (t * 2.4).sin() * 6.0;
        let fade = ((LIFETIME.as_secs_f32() - t) / 2.0).clamp(0.0, 1.0); // fade out in the last 2s
        let Some(mut pm) = Pixmap::new(S as u32, S as u32) else { return };
        let mut c = Canvas::new(&mut pm);
        let a = |v: u8| (v as f32 * fade) as u8;
        let glow = Brush::Solid(Color::from_rgba8(255, 240, 160, a((70.0 + 40.0 * (t * 5.0).sin()) as u8)));
        c.draw_ellipse_center(28.0, 28.0, 24.0, 24.0, Some(&glow), None);
        let pen = Pen::round(Color::from_rgba8(60, 50, 50, a(200)), 1.4);
        let fill = |r, g, b| Brush::Solid(Color::from_rgba8(r, g, b, a(255)));
        match item_for(self.theme).0 {
            "egg" => {
                c.draw_ellipse_center(28.0, 30.0, 12.0, 16.0, Some(&fill(150, 210, 255)), Some(pen));
                c.draw_line(17.0, 28.0, 39.0, 28.0, Pen::round(Color::from_rgba8(255, 140, 180, a(255)), 2.5));
                c.draw_line(18.0, 35.0, 38.0, 35.0, Pen::round(Color::from_rgba8(255, 220, 110, a(255)), 2.5));
            }
            "firefly" => {
                c.draw_ellipse_center(28.0, 30.0, 7.0, 9.0, Some(&fill(90, 80, 60)), None);
                c.draw_ellipse_center(28.0, 36.0, 6.0, 5.0, Some(&fill(255, 250, 140)), None);
                c.draw_ellipse_center(21.0, 24.0, 6.0, 4.0, Some(&fill(220, 235, 255)), None);
                c.draw_ellipse_center(35.0, 24.0, 6.0, 4.0, Some(&fill(220, 235, 255)), None);
            }
            "leaf" => {
                c.draw_ellipse_center(28.0, 28.0, 10.0, 16.0, Some(&fill(240, 180, 50)), Some(pen));
                c.draw_line(28.0, 14.0, 28.0, 46.0, Pen::round(Color::from_rgba8(170, 110, 30, a(255)), 1.4));
            }
            "pumpkin" => {
                c.draw_line(28.0, 15.0, 32.0, 9.0, Pen::round(Color::from_rgba8(78, 136, 74, a(255)), 4.0));
                for x in [20.0, 36.0, 28.0] {
                    c.draw_ellipse_center(x, 29.0, 10.0, 14.0, Some(&fill(248, 129, 36)), Some(pen.clone()));
                }
                for x in [22.0, 34.0] {
                    c.draw_ellipse_center(x, 26.0, 3.0, 4.0, Some(&fill(255, 247, 146)), None);
                }
            }
            "spark" => {
                for i in 0..8 {
                    let (dy, dx) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                    c.draw_line(28.0 + dx * 7.0, 28.0 + dy * 7.0, 28.0 + dx * 17.0, 28.0 + dy * 17.0,
                        Pen::round(Color::from_rgba8(255, 116, 73, a(255)), 3.0));
                }
                c.draw_ellipse_center(28.0, 28.0, 6.0, 6.0, Some(&fill(255, 241, 130)), Some(pen));
            }
            "snowball" => {
                c.draw_ellipse_center(28.0, 28.0, 13.0, 13.0, Some(&fill(250, 252, 255)), Some(Pen::round(Color::from_rgba8(160, 190, 220, a(255)), 1.4)));
                c.draw_ellipse_center(24.0, 24.0, 3.0, 3.0, Some(&fill(190, 230, 255)), None);
            }
            _ => {
                c.draw_ellipse_center(28.0, 28.0, 9.0, 9.0, Some(&fill(255, 230, 120)), None);
                c.draw_line(10.0, 46.0, 22.0, 34.0, Pen::round(Color::from_rgba8(255, 240, 190, a(160)), 3.0));
            }
        }
        self.win.present(&pm, self.x as i32, (self.y + bob) as i32, 1.0);
    }
}
