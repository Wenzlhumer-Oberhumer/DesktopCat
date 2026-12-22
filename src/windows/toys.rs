use std::collections::VecDeque;
use std::time::{Duration, Instant};

use rand::Rng;
use tiny_skia::{Color, Pixmap};

use crate::gfx::layered_window::{
    monitor_for_point, primary_monitor, CursorShape, LayeredWindow, WinEvent, WinEventKind,
};
use crate::gfx::{Brush, Canvas, CurvePath, Pen};
use crate::windows::WindowAction;

pub const YARN_SIZE: i32 = 50;
pub const YARN_GRAVITY: f32 = 850.0;
pub const YARN_BOUNCE: f32 = 0.65;

pub struct YarnBallWindow {
    pub win: LayeredWindow,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub angle: f32,
    pub visible_enabled: bool,
    dragging: bool,
    drag_offset: (i32, i32),
    vel_samples: VecDeque<(Instant, i32, i32)>,
    last_kick_at: Option<Instant>,
    last_tick: Instant,
    last_render: Instant,
    dirty: bool,
}

impl YarnBallWindow {
    pub fn new(always_on_top: bool) -> Self {
        let mon = primary_monitor();
        let x = (mon.work.0 + mon.work.2 / 2 - YARN_SIZE / 2) as f32;
        let y = (mon.work.1 + mon.work.3 - YARN_SIZE - 8) as f32;
        let win = LayeredWindow::new("DesktopCatYarn", always_on_top, false, true);
        win.set_cursor(CursorShape::Hand);
        Self {
            win,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            angle: 0.0,
            visible_enabled: false,
            dragging: false,
            drag_offset: (0, 0),
            vel_samples: VecDeque::with_capacity(8),
            last_kick_at: None,
            last_tick: Instant::now(),
            last_render: crate::ago(Duration::from_secs(1)),
            dirty: true,
        }
    }

    pub fn spawn_near(&mut self, cat_x: f32, cat_y: f32, cat_w: i32) {
        let mon = monitor_for_point(cat_x.round() as i32, cat_y.round() as i32);
        let min_x = (mon.work.0 + 16) as f32;
        let max_x = (mon.work.0 + mon.work.2 - YARN_SIZE - 16).max(mon.work.0 + 16) as f32;
        let min_y = (mon.work.1 + 16) as f32;
        let max_y = (mon.work.1 + mon.work.3 - YARN_SIZE - 8).max(mon.work.1 + 16) as f32;
        self.visible_enabled = true;
        self.x = (cat_x + cat_w as f32 * 0.5 + 80.0).clamp(min_x, max_x);
        self.y = (cat_y - 40.0).clamp(min_y, max_y);
        self.vx = if self.x > cat_x + cat_w as f32 * 0.5 { -145.0 } else { 145.0 };
        self.vy = -180.0;
        self.dirty = true;
        self.win.show();
        self.render();
    }

    pub fn hide(&mut self) {
        self.visible_enabled = false;
        self.win.hide();
    }

    pub fn set_topmost(&mut self, topmost: bool) {
        self.win.set_topmost(topmost);
    }

    /// Kylie carries it in her mouth (centre x, y).
    pub fn carry(&mut self, x: f32, y: f32) {
        (self.x, self.y, self.vx, self.vy) = (x, y, 0.0, 0.0);
        self.last_kick_at = Some(Instant::now()); // no kick while it is in her mouth
        self.dirty = true;
    }

    /// The ball hangs from the cursor (its velocity is zero then, but it is not at rest).
    pub fn is_held(&self) -> bool {
        self.dragging
    }

    pub fn handle_event(&mut self, ev: &WinEvent) {
        if ev.hwnd != self.win.id() {
            return;
        }
        match ev.kind {
            WinEventKind::LeftDown { gx, gy, .. } => {
                self.dragging = true;
                self.drag_offset = (gx - self.x.round() as i32, gy - self.y.round() as i32);
                self.vel_samples.clear();
                self.vel_samples.push_back((Instant::now(), gx, gy));
                self.vx = 0.0;
                self.vy = 0.0;
                self.win.set_capture(true);
                self.win.set_cursor(CursorShape::ClosedHand);
            }
            WinEventKind::MouseMove { gx, gy, .. } => {
                if self.dragging {
                    self.x = (gx - self.drag_offset.0) as f32;
                    self.y = (gy - self.drag_offset.1) as f32;
                    self.dirty = true;
                    self.vel_samples.push_back((Instant::now(), gx, gy));
                    while self.vel_samples.len() > 8 {
                        self.vel_samples.pop_front();
                    }
                }
            }
            WinEventKind::LeftUp { .. } => {
                if self.dragging {
                    self.dragging = false;
                    self.win.set_capture(false);
                    self.win.set_cursor(CursorShape::Hand);
                    let now = Instant::now();
                    let old = self
                        .vel_samples
                        .iter()
                        .find(|(t, _, _)| now.duration_since(*t).as_secs_f32() <= 0.14)
                        .or_else(|| self.vel_samples.front());
                    if let (Some((t0, x0, y0)), Some((t1, x1, y1))) = (old, self.vel_samples.back())
                    {
                        let dt = t1.duration_since(*t0).as_secs_f32();
                        if dt > 0.008 && now.duration_since(*t1).as_secs_f32() <= 0.12 {
                            self.vx = ((x1 - x0) as f32 / dt).clamp(-1400.0, 1400.0);
                            self.vy = ((y1 - y0) as f32 / dt).clamp(-1400.0, 1400.0);
                        }
                    }
                    self.dirty = true;
                }
            }
            WinEventKind::RightUp { .. } => {
                self.hide();
            }
            _ => {}
        }
    }

    pub fn tick(
        &mut self,
        pet_center_x: f32,
        pet_floor_y: f32,
        pet_scale: f32,
        actions: &mut Vec<WindowAction>,
    ) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32().clamp(0.001, 0.06);
        self.last_tick = now;

        if !self.visible_enabled {
            return;
        }

        if !self.dragging {
            let mon = monitor_for_point(self.x.round() as i32, self.y.round() as i32);
            let min_x = mon.work.0 as f32;
            let max_x = (mon.work.0 + mon.work.2 - YARN_SIZE) as f32;
            let min_y = mon.work.1 as f32;
            let floor_y = (mon.work.1 + mon.work.3 - YARN_SIZE - 4) as f32;

            self.vy += YARN_GRAVITY * dt;
            self.vx *= (1.0 - 0.18 * dt).max(0.0);
            self.x += self.vx * dt;
            self.y += self.vy * dt;
            self.angle += self.vx * dt * 0.045;

            if self.x < min_x {
                self.x = min_x;
                self.vx = self.vx.abs() * YARN_BOUNCE;
            } else if self.x > max_x {
                self.x = max_x;
                self.vx = -self.vx.abs() * YARN_BOUNCE;
            }

            if self.y < min_y {
                self.y = min_y;
                self.vy = self.vy.abs() * YARN_BOUNCE;
            }

            if self.y >= floor_y {
                self.y = floor_y;
                if self.vy.abs() > 70.0 {
                    self.vy = -self.vy.abs() * YARN_BOUNCE;
                } else {
                    self.vy = 0.0;
                }
                self.vx *= (1.0 - 2.4 * dt).max(0.0);
                if self.vx.abs() < 4.5 && self.vy == 0.0 {
                    self.vx = 0.0;
                }
            }

            if self.vx.abs() > 0.1 || self.vy.abs() > 0.1 {
                self.dirty = true;
            }

            let cx = self.x + YARN_SIZE as f32 * 0.5;
            let cy = self.y + YARN_SIZE as f32 * 0.5;
            let dx = cx - pet_center_x;
            let dy = cy - (pet_floor_y - 32.0 * pet_scale);
            let hit_r = 46.0 * pet_scale;
            if (dx * dx + dy * dy).sqrt() <= hit_r {
                let cooldown_ok = self
                    .last_kick_at
                    .map(|t| now.duration_since(t).as_secs_f32() >= 0.9)
                    .unwrap_or(true);
                if cooldown_ok {
                    self.last_kick_at = Some(now);
                    let dir = if dx >= 0.0 { 1.0 } else { -1.0 };
                    self.vx = 320.0 * dir;
                    self.vy = -250.0;
                    self.dirty = true;
                    actions.push(WindowAction::YarnKicked);
                }
            }
        }

        if self.dirty && now.duration_since(self.last_render) >= Duration::from_millis(24) {
            self.dirty = false;
            self.last_render = now;
            self.render();
        }
    }

    pub fn render(&mut self) {
        if !self.visible_enabled {
            return;
        }
        let Some(mut pm) = Pixmap::new(YARN_SIZE as u32, YARN_SIZE as u32) else {
            return;
        };
        let mut c = Canvas::new(&mut pm);
        let cx = YARN_SIZE as f32 * 0.5;
        let cy = YARN_SIZE as f32 * 0.5;

        c.draw_ellipse_center(
            cx,
            45.0,
            15.0,
            4.0,
            Some(&Brush::Solid(Color::from_rgba8(10, 12, 18, 80))),
            None,
        );

        let mut strand = CurvePath::new();
        strand.move_to(cx + 12.0, cy + 12.0);
        strand.cubic_to(cx + 22.0, cy + 16.0, cx + 18.0, cy + 23.0, cx + 23.0, cy + 21.0);
        c.draw_path(
            &strand,
            None,
            Some(Pen::round(Color::from_rgba8(232, 92, 146, 255), 2.4)),
        );

        c.save();
        c.translate(cx, cy);
        c.rotate_deg(self.angle.to_degrees());

        let ball = Brush::Radial {
            cx: -5.0,
            cy: -5.0,
            r: 18.0,
            stops: vec![
                (0.0, Color::from_rgba8(255, 168, 204, 255)),
                (0.55, Color::from_rgba8(242, 108, 162, 255)),
                (1.0, Color::from_rgba8(186, 62, 114, 255)),
            ],
        };
        c.draw_ellipse_center(
            0.0,
            0.0,
            16.5,
            16.5,
            Some(&ball),
            Some(Pen::round(Color::from_rgba8(136, 40, 82, 240), 1.4)),
        );

        let thread_pen = Pen::round(Color::from_rgba8(255, 206, 226, 175), 1.3);
        let thread_dark = Pen::round(Color::from_rgba8(168, 52, 98, 160), 1.2);
        for &rot in &[-40.0_f32, 15.0, 68.0] {
            c.save();
            c.rotate_deg(rot);
            c.draw_ellipse_center(0.0, -2.0, 14.0, 5.5, None, Some(thread_pen));
            c.draw_ellipse_center(0.0, 3.0, 14.5, 4.5, None, Some(thread_dark));
            c.restore();
        }
        c.restore();

        self.win
            .present(&pm, self.x.round() as i32, self.y.round() as i32, 1.0);
    }
}

pub const LASER_SIZE: i32 = 32;

pub struct LaserPointerWindow {
    pub win: LayeredWindow,
    pub x: f32,
    pub y: f32,
    pub active: bool,
    target_x: f32,
    target_y: f32,
    vx: f32,
    vy: f32,
    started_at: Instant,
    next_retarget_at: Instant,
    duration: Duration,
    phase: f32,
    work_bounds: (f32, f32, f32, f32),
    last_pounce: Option<Instant>,
    last_tick: Instant,
    last_render: Instant,
}

impl LaserPointerWindow {
    pub fn new(always_on_top: bool) -> Self {
        let win = LayeredWindow::new("DesktopCatLaser", always_on_top, true, true);
        let now = Instant::now();
        Self {
            win,
            x: 0.0,
            y: 0.0,
            active: false,
            target_x: 0.0,
            target_y: 0.0,
            vx: 0.0,
            vy: 0.0,
            started_at: now,
            next_retarget_at: now,
            duration: Duration::from_secs(25),
            phase: 0.0,
            work_bounds: (0.0, 0.0, 1920.0, 1080.0),
            last_pounce: None,
            last_tick: now,
            last_render: crate::ago(Duration::from_secs(1)),
        }
    }

    fn pick_next_target(&mut self, avoid_x: f32) {
        let (x0, y0, x1, y1) = self.work_bounds;
        let span_x = (x1 - x0).max(120.0);
        let min_sep = (span_x * 0.28).clamp(180.0, 420.0);
        let mut rng = rand::thread_rng();
        let mut best_x = rng.gen_range(x0..=x1);
        for _ in 0..8 {
            let cand = rng.gen_range(x0..=x1);
            if (cand - avoid_x).abs() >= min_sep {
                best_x = cand;
                break;
            }
            if (cand - avoid_x).abs() > (best_x - avoid_x).abs() {
                best_x = cand;
            }
        }
        let floor_band = (y1 - y0).clamp(16.0, 48.0);
        self.target_x = best_x;
        self.target_y = y1 - rng.gen_range(4.0..floor_band);
        self.next_retarget_at =
            Instant::now() + Duration::from_secs_f32(rng.gen_range(2.2..3.6));
    }

    pub fn start(&mut self, cat_x: f32, cat_y: f32) {
        let mon = monitor_for_point(cat_x.round() as i32, cat_y.round() as i32);
        self.work_bounds = (
            (mon.work.0 + 48) as f32,
            (mon.work.1 + mon.work.3 / 2) as f32,
            (mon.work.0 + mon.work.2 - 72).max(mon.work.0 + 168) as f32,
            (mon.work.1 + mon.work.3 - 44) as f32,
        );
        self.phase = rand::thread_rng().gen_range(0.0..std::f32::consts::TAU);
        let mid_x = (self.work_bounds.0 + self.work_bounds.2) * 0.5;
        let offset = if cat_x > mid_x { -200.0 } else { 200.0 };
        self.x = (cat_x + offset).clamp(self.work_bounds.0, self.work_bounds.2);
        self.y = (self.work_bounds.3 - 10.0).clamp(self.work_bounds.1, self.work_bounds.3);
        self.vx = 0.0;
        self.vy = 0.0;
        self.pick_next_target(cat_x);
        self.active = true;
        self.started_at = Instant::now();
        self.last_pounce = None;
        self.last_tick = Instant::now();
        self.win.show();
        self.render();
    }

    pub fn stop(&mut self) {
        if self.active {
            self.active = false;
            self.vx = 0.0;
            self.vy = 0.0;
            self.win.hide();
        }
    }

    pub fn set_topmost(&mut self, topmost: bool) {
        self.win.set_topmost(topmost);
    }

    pub fn tick(
        &mut self,
        pet_center_x: f32,
        pet_center_y: f32,
        pet_scale: f32,
        actions: &mut Vec<WindowAction>,
    ) -> Option<f32> {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32().clamp(0.001, 0.05);
        self.last_tick = now;

        if !self.active {
            return None;
        }
        if now.duration_since(self.started_at) >= self.duration {
            self.stop();
            actions.push(WindowAction::LaserFinished);
            return None;
        }

        // Smoothly retarget periodically or once we settle near the current target
        let dist_to_target = ((self.target_x - self.x).powi(2) + (self.target_y - self.y).powi(2)).sqrt();
        if now >= self.next_retarget_at && dist_to_target < 32.0 {
            self.pick_next_target(pet_center_x);
        }

        // Critically-damped spring motion toward (target_x, target_y) with capped speed
        // so the laser zips smoothly without teleporting or causing cat direction jitter
        self.phase = (self.phase + dt * 4.5) % std::f32::consts::TAU;
        let shimmer_x = (self.phase * 1.3).sin() * 2.4;
        let shimmer_y = (self.phase * 1.9).cos() * 1.8;

        let stiffness = 14.0;
        let damping = 7.2;
        let ax = (self.target_x + shimmer_x - self.x) * stiffness - self.vx * damping;
        let ay = (self.target_y + shimmer_y - self.y) * stiffness - self.vy * damping;
        self.vx = (self.vx + ax * dt).clamp(-440.0, 440.0);
        self.vy = (self.vy + ay * dt).clamp(-260.0, 260.0);
        self.x = (self.x + self.vx * dt).clamp(self.work_bounds.0, self.work_bounds.2);
        self.y = (self.y + self.vy * dt).clamp(self.work_bounds.1, self.work_bounds.3);

        let dot_cx = self.x + LASER_SIZE as f32 * 0.5;
        let dot_cy = self.y + LASER_SIZE as f32 * 0.5;
        let dist = ((dot_cx - pet_center_x).powi(2) + (dot_cy - pet_center_y).powi(2)).sqrt();
        if dist <= 38.0 * pet_scale {
            let cooldown_ok = self
                .last_pounce
                .map(|t| now.duration_since(t).as_secs_f32() >= 2.0)
                .unwrap_or(true);
            if cooldown_ok {
                self.last_pounce = Some(now);
                // Smoothly pick a far target instead of teleporting self.x
                self.pick_next_target(pet_center_x);
                actions.push(WindowAction::LaserPounced);
            }
        }

        if now.duration_since(self.last_render) >= Duration::from_millis(20) {
            self.last_render = now;
            self.render();
        }
        Some(dot_cx)
    }

    pub fn render(&mut self) {
        if !self.active {
            return;
        }
        let Some(mut pm) = Pixmap::new(LASER_SIZE as u32, LASER_SIZE as u32) else {
            return;
        };
        let mut c = Canvas::new(&mut pm);
        let half = LASER_SIZE as f32 * 0.5;
        c.draw_ellipse_center(
            half,
            half,
            15.0,
            15.0,
            Some(&Brush::Radial {
                cx: half,
                cy: half,
                r: 15.0,
                stops: vec![
                    (0.0, Color::from_rgba8(255, 64, 64, 230)),
                    (0.45, Color::from_rgba8(255, 24, 24, 140)),
                    (1.0, Color::from_rgba8(255, 0, 0, 0)),
                ],
            }),
            None,
        );
        c.draw_ellipse_center(
            half,
            half,
            4.2,
            4.2,
            Some(&Brush::Solid(Color::from_rgba8(255, 228, 228, 255))),
            None,
        );
        self.win
            .present(&pm, self.x.round() as i32, self.y.round() as i32, 1.0);
    }
}
