//! Lightweight desktop minigames: Soap Bubble Popping and Snowball Throw & Catch.

use std::time::{Duration, Instant};

use rand::Rng;
use tiny_skia::{Color, Pixmap};

use crate::gfx::layered_window::{primary_monitor, LayeredWindow, WinEvent, WinEventKind};
use crate::gfx::{Brush, Canvas, Pen};

struct Bubble {
    win: LayeredWindow,
    x: f32,
    y: f32,
    vy: f32,
    wobble_phase: f32,
    radius: f32,
    hue: u8,
    pop_timer: Option<f32>,
}

fn draw_bubble(size: u32, hue: u8, popping: Option<f32>) -> Option<Pixmap> {
    let mut pm = Pixmap::new(size, size)?;
    let c0 = size as f32 * 0.5;
    let r = c0 - 5.0;
    let mut c = Canvas::new(&mut pm);
    if let Some(t) = popping {
        let p = (t / 0.22).clamp(0.0, 1.0);
        let alpha = ((1.0 - p) * 230.0) as u8;
        let pen = Pen::round(Color::from_rgba8(220, 245, 255, alpha), 2.2);
        for i in 0..8 {
            let a = (i as f32) * std::f32::consts::TAU / 8.0;
            let r0 = r * (0.4 + p * 0.45);
            let r1 = r * (0.65 + p * 0.45);
            c.draw_line(
                c0 + a.cos() * r0,
                c0 + a.sin() * r0,
                c0 + a.cos() * r1,
                c0 + a.sin() * r1,
                pen.clone(),
            );
        }
        return Some(pm);
    }
    let (cr, cg, cb) = match hue % 4 {
        0 => (160, 225, 255),
        1 => (255, 190, 235),
        2 => (180, 255, 225),
        _ => (220, 200, 255),
    };
    c.draw_ellipse_center(
        c0,
        c0,
        r,
        r,
        Some(&Brush::Solid(Color::from_rgba8(cr, cg, cb, 72))),
        Some(Pen::round(Color::from_rgba8(cr, cg, cb, 215), 2.2)),
    );
    // Iridescent sheen
    c.draw_ellipse_center(
        c0 - r * 0.34,
        c0 - r * 0.34,
        r * 0.24,
        r * 0.14,
        Some(&Brush::Solid(Color::from_rgba8(255, 255, 255, 210))),
        None,
    );
    c.draw_ellipse_center(
        c0 + r * 0.36,
        c0 + r * 0.30,
        r * 0.10,
        r * 0.08,
        Some(&Brush::Solid(Color::from_rgba8(255, 255, 255, 145))),
        None,
    );
    Some(pm)
}

pub struct BubbleGame {
    bubbles: Vec<Bubble>,
    ends_at: Option<Instant>,
    spawn_cd: f32,
    last_tick: Instant,
    always_on_top: bool,
    pub popped_this_round: u32,
}

impl BubbleGame {
    pub fn new(always_on_top: bool) -> Self {
        Self {
            bubbles: Vec::new(),
            ends_at: None,
            spawn_cd: 0.0,
            last_tick: Instant::now(),
            always_on_top,
            popped_this_round: 0,
        }
    }

    pub fn win_ids(&self) -> Vec<isize> {
        self.bubbles.iter().filter(|b| b.pop_timer.is_none()).map(|b| b.win.id()).collect()
    }

    pub fn is_active(&self) -> bool {
        self.ends_at.is_some() || !self.bubbles.is_empty()
    }

    pub fn start(&mut self) {
        self.bubbles.clear();
        self.popped_this_round = 0;
        self.ends_at = Some(Instant::now() + Duration::from_secs(30));
        self.spawn_cd = 0.0;
        self.last_tick = Instant::now();
        for _ in 0..5 {
            self.spawn_bubble();
        }
    }

    pub fn stop(&mut self) {
        self.ends_at = None;
        self.bubbles.clear();
    }

    fn spawn_bubble(&mut self) {
        let mon = primary_monitor();
        let s = mon.dpi_scale();
        let mut rng = rand::thread_rng();
        let radius = rng.gen_range(28.0..42.0) * s;
        let x = mon.work.0 as f32 + rng.gen_range(60.0..(mon.work.2 as f32 - 80.0).max(80.0));
        let y = (mon.work.1 + mon.work.3) as f32 - radius;
        let mut win = LayeredWindow::new("DesktopCatBubble", self.always_on_top, false, true);
        win.show();
        self.bubbles.push(Bubble {
            win,
            x,
            y,
            vy: -rng.gen_range(48.0..92.0) * s,
            wobble_phase: rng.gen_range(0.0..std::f32::consts::TAU),
            radius,
            hue: rng.gen_range(0..4),
            pop_timer: None,
        });
    }

    /// Returns number of bubbles popped by this event.
    pub fn handle_event(&mut self, ev: &WinEvent) -> u32 {
        if !matches!(ev.kind, WinEventKind::LeftDown { .. }) {
            return 0;
        }
        let mut popped = 0;
        for b in &mut self.bubbles {
            if b.win.id() == ev.hwnd && b.pop_timer.is_none() {
                b.pop_timer = Some(0.0);
                popped += 1;
                self.popped_this_round += 1;
            }
        }
        popped
    }

    /// Advances the game. Returns `Some(total_popped)` when a 30s round finishes.
    pub fn tick(&mut self) -> Option<u32> {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32().clamp(0.001, 0.08);
        self.last_tick = now;

        let active_round = if let Some(end) = self.ends_at {
            if now >= end {
                self.ends_at = None;
                false
            } else {
                true
            }
        } else {
            return None;
        };

        if active_round {
            self.spawn_cd -= dt;
            if self.spawn_cd <= 0.0 && self.bubbles.len() < 10 {
                self.spawn_bubble();
                self.spawn_cd = 0.75;
            }
        }

        let mon = primary_monitor();
        for b in &mut self.bubbles {
            if let Some(ref mut t) = b.pop_timer {
                *t += dt;
            } else {
                b.wobble_phase += dt * 2.4;
                b.y += b.vy * dt;
                b.x += b.wobble_phase.sin() * 26.0 * dt;
            }
            let sz = (b.radius * 2.0 + 10.0).ceil() as u32;
            if let Some(pm) = draw_bubble(sz, b.hue, b.pop_timer) {
                b.win.present(&pm, (b.x - b.radius) as i32, (b.y - b.radius) as i32, 1.0);
            }
        }
        self.bubbles.retain(|b| {
            let expired = b.pop_timer.is_some_and(|t| t >= 0.22);
            let offscreen = b.y + b.radius < (mon.work.1 - 40) as f32;
            !(expired || offscreen)
        });

        if !active_round {
            let score = self.popped_this_round;
            self.bubbles.clear();
            Some(score)
        } else {
            None
        }
    }
}

pub struct SnowballGame {
    win: LayeredWindow,
    pub active: bool,
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    last_tick: Instant,
    caught_cd: f32,
}

impl SnowballGame {
    pub fn new(always_on_top: bool) -> Self {
        Self {
            win: LayeredWindow::new("DesktopCatMinigameSnowball", always_on_top, false, true),
            active: false,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            last_tick: Instant::now(),
            caught_cd: 0.0,
        }
    }

    pub fn spawn_near(&mut self, px: f32, py: f32) {
        self.active = true;
        self.x = px + 90.0;
        self.y = (py - 120.0).max(40.0);
        self.vx = 280.0;
        self.vy = -260.0;
        self.caught_cd = 0.8;
        self.last_tick = Instant::now();
        self.win.show();
    }

    pub fn win_id(&self) -> isize {
        self.win.id()
    }

    pub fn hide(&mut self) {
        self.active = false;
        self.win.hide();
    }

    pub fn handle_event(&mut self, ev: &WinEvent) {
        if !self.active || ev.hwnd != self.win.id() {
            return;
        }
        if matches!(ev.kind, WinEventKind::LeftDown { .. }) {
            let mut rng = rand::thread_rng();
            self.vx = if rng.gen_bool(0.5) { 1.0 } else { -1.0 } * rng.gen_range(260.0..520.0);
            self.vy = -rng.gen_range(340.0..540.0);
            self.caught_cd = 0.35;
        }
    }

    /// Steps physics; returns `true` when the pet catches the snowball.
    pub fn tick(&mut self, pet_cx: f32, pet_cy: f32, pet_radius: f32) -> bool {
        if !self.active {
            return false;
        }
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32().clamp(0.001, 0.06);
        self.last_tick = now;
        self.caught_cd = (self.caught_cd - dt).max(0.0);

        let mon = primary_monitor();
        let s = mon.dpi_scale();
        let r = 20.0 * s;
        self.vy += 880.0 * dt;
        self.x += self.vx * dt;
        self.y += self.vy * dt;

        let min_x = mon.work.0 as f32 + r;
        let max_x = (mon.work.0 + mon.work.2) as f32 - r;
        let floor_y = (mon.work.1 + mon.work.3) as f32 - r;
        if self.x < min_x {
            self.x = min_x;
            self.vx = self.vx.abs() * 0.78;
        } else if self.x > max_x {
            self.x = max_x;
            self.vx = -self.vx.abs() * 0.78;
        }
        if self.y > floor_y {
            self.y = floor_y;
            self.vy = -self.vy.abs() * 0.62;
            self.vx *= 0.88;
        }

        let sz = (r * 2.0 + 10.0).ceil() as u32;
        if let Some(mut pm) = Pixmap::new(sz, sz) {
            let c0 = sz as f32 * 0.5;
            let mut c = Canvas::new(&mut pm);
            c.draw_ellipse_center(
                c0,
                c0,
                r,
                r,
                Some(&Brush::Solid(Color::from_rgba8(248, 252, 255, 250))),
                Some(Pen::round(Color::from_rgba8(148, 190, 228, 255), 2.2)),
            );
            c.draw_ellipse_center(
                c0 - r * 0.3,
                c0 - r * 0.3,
                r * 0.28,
                r * 0.20,
                Some(&Brush::Solid(Color::from_rgba8(215, 236, 255, 255))),
                None,
            );
            self.win.present(&pm, (self.x - c0) as i32, (self.y - c0) as i32, 1.0);
        }

        if self.caught_cd <= 0.0 {
            let dx = self.x - pet_cx;
            let dy = self.y - pet_cy;
            if dx * dx + dy * dy <= (pet_radius + r) * (pet_radius + r) {
                self.caught_cd = 1.4;
                let mut rng = rand::thread_rng();
                self.vx = if pet_cx < self.x { 1.0 } else { -1.0 } * rng.gen_range(260.0..460.0);
                self.vy = -rng.gen_range(300.0..440.0);
                return true;
            }
        }
        false
    }
}
