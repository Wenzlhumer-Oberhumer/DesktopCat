use std::time::{Duration, Instant};

use rand::Rng;
use tiny_skia::{Color, Pixmap};

use crate::gfx::layered_window::{LayeredWindow, MonitorRect};
use crate::gfx::{Brush, Canvas, CurvePath, Pen, RectF};
use crate::season_world::surfaces::{SurfaceTracker, BIN_PX};
use crate::season_world::{ActiveTheme, Intensity};

#[derive(Debug, Clone)]
struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    size: f32,
    rot: f32,
    vrot: f32,
    depth: u8, // 0 = bokeh bg, 1 = mid crisp, 2 = spray/spark
    life: f32,
    max_life: f32,
    hue: u8,
}

#[derive(Debug, Clone)]
struct FireworkBurst {
    x: f32,
    y: f32,
    life: f32,
    max_life: f32,
    col: Color,
}

#[derive(Debug, Clone)]
struct PatrolClearer {
    hwnd: isize,
    x: f32,
    y: f32,
    x_min: f32,
    x_max: f32,
    dir: f32, // +1.0 or -1.0
    speed: f32,
}

struct MonitorOverlay {
    mon: MonitorRect,
    win: LayeredWindow,
}

pub struct OverlayRenderer {
    windows: Vec<MonitorOverlay>,
    always_on_top: bool,
    particles: Vec<Particle>,
    fireworks: Vec<FireworkBurst>,
    patrol: Option<PatrolClearer>,
    patrol_cooldown: f32,
    light_phase: f32,
    last_tick: Instant,
    last_render: Instant,
}

impl OverlayRenderer {
    pub fn new(always_on_top: bool) -> Self {
        Self {
            windows: Vec::new(),
            always_on_top,
            particles: Vec::with_capacity(240),
            fireworks: Vec::new(),
            patrol: None,
            patrol_cooldown: 8.0,
            light_phase: 0.0,
            last_tick: Instant::now(),
            last_render: Instant::now() - Duration::from_secs(1),
        }
    }

    pub fn hwnds(&self) -> Vec<isize> {
        self.windows.iter().map(|m| m.win.id()).collect()
    }

    pub fn reset_particles(&mut self) {
        self.particles.clear();
        self.fireworks.clear();
        self.patrol = None;
    }

    pub fn set_topmost(&mut self, topmost: bool) {
        self.always_on_top = topmost;
        for w in &self.windows {
            w.win.set_topmost(topmost);
        }
    }

    pub fn hide(&mut self) {
        for w in &mut self.windows {
            w.win.hide();
        }
    }

    fn sync_monitors(&mut self, monitors: &[MonitorRect], fullscreen_monitors: &[usize]) {
        let same = self.windows.len() == monitors.len()
            && self
                .windows
                .iter()
                .zip(monitors.iter())
                .all(|(o, m)| o.mon.full == m.full);
        if !same {
            self.windows.clear();
            for (idx, mon) in monitors.iter().enumerate() {
                let mut win = LayeredWindow::new("DesktopCatSeasonOverlay", self.always_on_top, true, true);
                if !fullscreen_monitors.contains(&idx) {
                    win.show();
                }
                self.windows.push(MonitorOverlay { mon: *mon, win });
            }
        } else {
            for (idx, o) in self.windows.iter_mut().enumerate() {
                if fullscreen_monitors.contains(&idx) {
                    o.win.hide();
                } else {
                    o.win.show();
                }
            }
        }
    }

    pub fn burst_fireworks_at(&mut self, x: f32, y: f32) {
        let cols = [
            Color::from_rgba8(255, 118, 178, 255),
            Color::from_rgba8(255, 218, 96, 255),
            Color::from_rgba8(116, 224, 255, 255),
            Color::from_rgba8(178, 255, 138, 255),
        ];
        let mut rng = rand::thread_rng();
        let col = cols[rng.gen_range(0..cols.len())];
        self.fireworks.push(FireworkBurst {
            x,
            y: y - 90.0,
            life: 0.0,
            max_life: 1.25,
            col,
        });
        for i in 0..24 {
            let a = (i as f32 / 24.0) * std::f32::consts::TAU;
            let sp = rng.gen_range(80.0..210.0);
            self.particles.push(Particle {
                x,
                y: y - 90.0,
                vx: a.cos() * sp,
                vy: a.sin() * sp,
                size: rng.gen_range(2.5..4.5),
                rot: 0.0,
                vrot: 0.0,
                depth: 2,
                life: 0.0,
                max_life: rng.gen_range(0.8..1.35),
                hue: i as u8 % 4,
            });
        }
    }

    pub fn trigger_event(
        &mut self,
        theme: ActiveTheme,
        surfaces: &SurfaceTracker,
        monitors: &[MonitorRect],
        fullscreen_monitors: &[usize],
    ) {
        self.spawn_patrol(surfaces, monitors, fullscreen_monitors);
        let active_mon = monitors
            .iter()
            .enumerate()
            .find(|(idx, _)| !fullscreen_monitors.contains(idx))
            .map(|(_, m)| m);
        if let Some(m) = active_mon {
            if theme == ActiveTheme::NewYear {
                let mut rng = rand::thread_rng();
                for _ in 0..3 {
                    let fx = (m.full.0 + rng.gen_range(160..(m.full.2 - 160).max(200))) as f32;
                    let fy = (m.full.1 + rng.gen_range(180..420)) as f32;
                    self.burst_fireworks_at(fx, fy);
                }
            }
        }
    }

    fn spawn_patrol(
        &mut self,
        surfaces: &SurfaceTracker,
        monitors: &[MonitorRect],
        fullscreen_monitors: &[usize],
    ) {
        let fs_rects: Vec<(i32, i32, i32, i32)> = fullscreen_monitors
            .iter()
            .filter_map(|&idx| monitors.get(idx).map(|m| m.full))
            .collect();

        // Prefer tallest visible snowbank/ledge on a non-fullscreen monitor
        let best = surfaces
            .ledges
            .iter()
            .filter(|l| {
                if l.visible_spans.is_empty() {
                    return false;
                }
                let cx = (l.rect.0 + l.rect.2 / 2) as f32;
                let cy = l.rect.1 as f32;
                !fs_rects.iter().any(|&r| point_in_rect(cx, cy, r))
            })
            .max_by(|a, b| {
                let sa: f32 = a.heightfield.iter().sum();
                let sb: f32 = b.heightfield.iter().sum();
                sa.partial_cmp(&sb).unwrap_or(std::cmp::Ordering::Equal)
            });

        if let Some(ledge) = best {
            let mut rng = rand::thread_rng();
            let dir = if rng.gen_bool(0.5) { 1.0 } else { -1.0 };
            let x0 = ledge.rect.0 as f32;
            let x1 = (ledge.rect.0 + ledge.rect.2) as f32;
            self.patrol = Some(PatrolClearer {
                hwnd: ledge.hwnd,
                x: if dir > 0.0 { x0 } else { x1 },
                y: ledge.rect.1 as f32,
                x_min: x0 - 20.0,
                x_max: x1 + 20.0,
                dir,
                speed: 135.0,
            });
        } else if let Some(m) = monitors
            .iter()
            .enumerate()
            .find(|(idx, _)| !fullscreen_monitors.contains(idx))
            .map(|(_, m)| m)
        {
            self.patrol = Some(PatrolClearer {
                hwnd: 0,
                x: m.work.0 as f32,
                y: (m.work.1 + m.work.3) as f32,
                x_min: m.work.0 as f32,
                x_max: (m.work.0 + m.work.2) as f32,
                dir: 1.0,
                speed: 150.0,
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        theme: ActiveTheme,
        intensity: Intensity,
        particles_enabled: bool,
        ledges_enabled: bool,
        lights_enabled: bool,
        patrol_enabled: bool,
        surfaces: &mut SurfaceTracker,
        monitors: &[MonitorRect],
        fullscreen_monitors: &[usize],
    ) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32().clamp(0.001, 0.06);
        self.last_tick = now;

        // Immediately hide any monitor overlay that is currently fullscreen
        self.sync_monitors(monitors, fullscreen_monitors);

        let fs_rects: Vec<(i32, i32, i32, i32)> = fullscreen_monitors
            .iter()
            .filter_map(|&idx| monitors.get(idx).map(|m| m.full))
            .collect();
        let active_monitors: Vec<&MonitorRect> = monitors
            .iter()
            .enumerate()
            .filter(|(idx, _)| !fullscreen_monitors.contains(idx))
            .map(|(_, m)| m)
            .collect();

        // Purge particles, fireworks, and patrol on fullscreen monitors so zero stale snow lingers
        if !fs_rects.is_empty() {
            self.particles
                .retain(|p| !fs_rects.iter().any(|&r| point_in_rect(p.x, p.y, r)));
            self.fireworks
                .retain(|fw| !fs_rects.iter().any(|&r| point_in_rect(fw.x, fw.y, r)));
            if let Some(ref pat) = self.patrol {
                if fs_rects.iter().any(|&r| point_in_rect(pat.x, pat.y, r)) {
                    self.patrol = None;
                }
            }
        }

        if active_monitors.is_empty() {
            self.particles.clear();
            self.fireworks.clear();
            self.patrol = None;
            return;
        }

        self.light_phase += dt * 1.6;

        let mult = intensity.scale_factor();
        let target_count = if particles_enabled {
            let base = match theme {
                ActiveTheme::StarryNight => 85.0,
                ActiveTheme::Summer => 55.0,
                _ => 115.0,
            };
            (base * mult).round() as usize
        } else {
            0
        };

        let mut rng = rand::thread_rng();
        // Maintain ambient particles ONLY across non-fullscreen monitors
        let active_ambient = self.particles.iter().filter(|p| p.depth < 2).count();
        if active_ambient < target_count {
            let spawn_n = (target_count - active_ambient).min(6);
            for _ in 0..spawn_n {
                let mon = active_monitors[rng.gen_range(0..active_monitors.len())];
                self.particles.push(spawn_particle(theme, mon, &mut rng));
            }
        }

        // Periodic patrol clearer (only on non-fullscreen monitors)
        if patrol_enabled {
            if let Some(mut pat) = self.patrol.take() {
                pat.x += pat.dir * pat.speed * dt;
                // Keep synced to window top if window moved
                if pat.hwnd != 0 {
                    if let Some(l) = surfaces.ledges.iter_mut().find(|l| l.hwnd == pat.hwnd) {
                        pat.y = l.rect.1 as f32;
                        pat.x_min = l.rect.0 as f32 - 20.0;
                        pat.x_max = (l.rect.0 + l.rect.2) as f32 + 20.0;
                        let cleared = l.clear_span(pat.x - 18.0, pat.x + 18.0);
                        if cleared > 0.04 {
                            for _ in 0..3 {
                                self.particles.push(Particle {
                                    x: pat.x + pat.dir * 12.0,
                                    y: pat.y - 6.0,
                                    vx: pat.dir * rng.gen_range(50.0..130.0)
                                        + rng.gen_range(-25.0..25.0),
                                    vy: rng.gen_range(-160.0..-70.0),
                                    size: rng.gen_range(2.5..5.0),
                                    rot: 0.0,
                                    vrot: rng.gen_range(-4.0..4.0),
                                    depth: 2,
                                    life: 0.0,
                                    max_life: 0.65,
                                    hue: 0,
                                });
                            }
                        }
                    }
                }
                let in_fs = fs_rects.iter().any(|&r| point_in_rect(pat.x, pat.y, r));
                if !in_fs && pat.x >= pat.x_min - 10.0 && pat.x <= pat.x_max + 10.0 {
                    self.patrol = Some(pat);
                } else {
                    self.patrol_cooldown = rng.gen_range(22.0..40.0);
                }
            } else {
                self.patrol_cooldown -= dt;
                if self.patrol_cooldown <= 0.0 {
                    self.spawn_patrol(surfaces, monitors, fullscreen_monitors);
                    self.patrol_cooldown = rng.gen_range(24.0..42.0);
                }
            }
        } else {
            self.patrol = None;
        }

        // Gentle NewYear ambient fireworks (only on non-fullscreen monitors)
        if particles_enabled && theme == ActiveTheme::NewYear && rng.gen::<f32>() < dt * 0.42 * mult {
            let m = active_monitors[rng.gen_range(0..active_monitors.len())];
            let fx = (m.full.0 + rng.gen_range(120..(m.full.2 - 120).max(160))) as f32;
            let fy = (m.full.1 + rng.gen_range(150..(m.full.3 / 2).max(200))) as f32;
            self.burst_fireworks_at(fx, fy);
        }

        // Advance fireworks
        for fw in &mut self.fireworks {
            fw.life += dt;
        }
        self.fireworks.retain(|fw| {
            fw.life < fw.max_life && !fs_rects.iter().any(|&r| point_in_rect(fw.x, fw.y, r))
        });

        // Advance particles + deposit onto window heightfields (skipping fullscreen monitors)
        let dep_amount = 0.085 * mult;
        for p in &mut self.particles {
            p.life += dt;
            if p.depth == 2 {
                p.vy += 320.0 * dt;
            } else if matches!(theme, ActiveTheme::Spring | ActiveTheme::Autumn | ActiveTheme::Winter) {
                p.vx += ((self.light_phase * 0.9 + p.y * 0.015).sin()) * 22.0 * dt;
            }
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.rot += p.vrot * dt;

            if ledges_enabled
                && p.depth == 1
                && p.vy > 0.0
                && !fs_rects.iter().any(|&r| point_in_rect(p.x, p.y, r))
            {
                for l in &mut surfaces.ledges {
                    let top = l.rect.1 as f32;
                    if (p.y - top).abs() <= 4.0 {
                        let visible = l
                            .visible_spans
                            .iter()
                            .any(|&(sa, sb)| p.x >= sa as f32 && p.x <= sb as f32);
                        if visible {
                            l.deposit(p.x, dep_amount);
                            p.life = p.max_life;
                            break;
                        }
                    }
                }
            }
        }

        // Slow natural melt/decay on ledges so snowbanks stay balanced
        for l in &mut surfaces.ledges {
            l.decay(dt * 0.008);
        }

        // Remove expired, fullscreen-monitor, or out-of-bounds particles
        self.particles.retain(|p| {
            if p.life >= p.max_life {
                return false;
            }
            if fs_rects.iter().any(|&r| point_in_rect(p.x, p.y, r)) {
                return false;
            }
            active_monitors.iter().any(|m| {
                p.x >= m.full.0 as f32 - 80.0
                    && p.x <= (m.full.0 + m.full.2) as f32 + 80.0
                    && p.y >= m.full.1 as f32 - 80.0
                    && p.y <= (m.full.1 + m.full.3) as f32 + 60.0
            })
        });

        // Render overlays at ~30 FPS (ONLY non-fullscreen monitors!)
        if now.duration_since(self.last_render) < Duration::from_millis(33) {
            return;
        }
        self.last_render = now;

        for (idx, ov) in self.windows.iter_mut().enumerate() {
            if fullscreen_monitors.contains(&idx) {
                ov.win.hide();
                continue;
            }
            render_monitor_overlay(
                ov,
                theme,
                ledges_enabled,
                lights_enabled,
                particles_enabled,
                surfaces,
                &self.particles,
                &self.fireworks,
                self.patrol.as_ref(),
                self.light_phase,
            );
        }
    }
}

fn point_in_rect(x: f32, y: f32, r: (i32, i32, i32, i32)) -> bool {
    x >= r.0 as f32 && x < (r.0 + r.2) as f32 && y >= r.1 as f32 && y < (r.1 + r.3) as f32
}

fn spawn_particle(theme: ActiveTheme, mon: &MonitorRect, rng: &mut impl Rng) -> Particle {
    let (mx, my, mw, mh) = mon.full;
    let x = mx as f32 + rng.gen_range(0.0..mw.max(100) as f32);
    let depth = if rng.gen::<f32>() < 0.28 { 0 } else { 1 };
    let hue = rng.gen_range(0..4);
    match theme {
        ActiveTheme::Winter => Particle {
            x,
            y: my as f32 - rng.gen_range(4.0..40.0),
            vx: rng.gen_range(-18.0..18.0),
            vy: if depth == 0 {
                rng.gen_range(28.0..52.0)
            } else {
                rng.gen_range(45.0..95.0)
            },
            size: if depth == 0 {
                rng.gen_range(6.0..13.5)
            } else {
                rng.gen_range(3.6..7.2)
            },
            rot: rng.gen_range(0.0..360.0),
            vrot: rng.gen_range(-42.0..42.0),
            depth,
            life: 0.0,
            max_life: 18.0,
            hue,
        },
        ActiveTheme::Spring => Particle {
            x,
            y: my as f32 - rng.gen_range(4.0..30.0),
            vx: rng.gen_range(12.0..48.0),
            vy: rng.gen_range(36.0..74.0),
            size: if depth == 0 {
                rng.gen_range(6.5..12.0)
            } else {
                rng.gen_range(4.8..8.2)
            },
            rot: rng.gen_range(0.0..360.0),
            vrot: rng.gen_range(-85.0..85.0),
            depth,
            life: 0.0,
            max_life: 16.0,
            hue,
        },
        ActiveTheme::Summer => Particle {
            x,
            y: (my + mh) as f32 - rng.gen_range(20.0..mh.max(100) as f32 * 0.65),
            vx: rng.gen_range(-18.0..18.0),
            vy: rng.gen_range(-34.0..-10.0),
            size: if depth == 0 {
                rng.gen_range(7.0..14.0)
            } else {
                rng.gen_range(2.2..3.8)
            },
            rot: rng.gen_range(0.0..6.28),
            vrot: rng.gen_range(2.0..4.8),
            depth,
            life: 0.0,
            max_life: rng.gen_range(5.0..9.0),
            hue,
        },
        ActiveTheme::Autumn => Particle {
            x,
            y: my as f32 - rng.gen_range(4.0..30.0),
            vx: rng.gen_range(16.0..55.0),
            vy: rng.gen_range(42.0..84.0),
            size: if depth == 0 {
                rng.gen_range(7.0..12.5)
            } else {
                rng.gen_range(6.0..9.8)
            },
            rot: rng.gen_range(0.0..360.0),
            vrot: rng.gen_range(-110.0..110.0),
            depth,
            life: 0.0,
            max_life: 15.0,
            hue,
        },
        ActiveTheme::Halloween => Particle {
            x: if hue == 0 {
                mx as f32 - 20.0
            } else {
                x
            },
            y: if hue == 0 {
                my as f32 + rng.gen_range(40.0..mh.max(120) as f32 * 0.5)
            } else {
                (my + mh) as f32 - 12.0
            },
            vx: if hue == 0 {
                rng.gen_range(70.0..135.0)
            } else {
                rng.gen_range(-16.0..16.0)
            },
            vy: if hue == 0 {
                rng.gen_range(-14.0..18.0)
            } else {
                rng.gen_range(-58.0..-24.0)
            },
            size: rng.gen_range(4.0..8.5),
            rot: rng.gen_range(0.0..6.28),
            vrot: 4.0,
            depth,
            life: 0.0,
            max_life: rng.gen_range(6.0..11.0),
            hue,
        },
        ActiveTheme::NewYear => Particle {
            x,
            y: my as f32 - rng.gen_range(4.0..30.0),
            vx: rng.gen_range(-24.0..24.0),
            vy: rng.gen_range(52.0..96.0),
            size: rng.gen_range(3.5..6.5),
            rot: rng.gen_range(0.0..360.0),
            vrot: rng.gen_range(-160.0..160.0),
            depth: 1,
            life: 0.0,
            max_life: 13.0,
            hue,
        },
        ActiveTheme::StarryNight => {
            let shooting = rng.gen::<f32>() < 0.04;
            Particle {
                x,
                y: my as f32 + rng.gen_range(12.0..mh.max(120) as f32 * 0.72),
                vx: if shooting { rng.gen_range(360.0..540.0) } else { 0.0 },
                vy: if shooting { rng.gen_range(140.0..240.0) } else { 0.0 },
                size: if shooting { 4.2 } else { rng.gen_range(2.2..5.5) },
                rot: if shooting { 1.0 } else { 0.0 },
                vrot: rng.gen_range(1.6..3.8),
                depth: if shooting { 2 } else { 0 },
                life: 0.0,
                max_life: if shooting { 1.1 } else { rng.gen_range(3.5..8.0) },
                hue,
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_monitor_overlay(
    ov: &mut MonitorOverlay,
    theme: ActiveTheme,
    ledges_enabled: bool,
    lights_enabled: bool,
    particles_enabled: bool,
    surfaces: &SurfaceTracker,
    particles: &[Particle],
    fireworks: &[FireworkBurst],
    patrol: Option<&PatrolClearer>,
    phase: f32,
) {
    let (mx, my, mw, mh) = ov.mon.full;
    if mw <= 0 || mh <= 0 {
        return;
    }
    let Some(mut pm) = Pixmap::new(mw as u32, mh as u32) else {
        return;
    };
    let mut c = Canvas::new(&mut pm);
    let ox = mx as f32;
    let oy = my as f32;

    // 1. Layer 1: Window-top string lights / seasonal garlands
    if lights_enabled {
        for ledge in &surfaces.ledges {
            if ledge.is_taskbar {
                continue;
            }
            let ly = ledge.rect.1 as f32 - oy;
            if ly < -20.0 || ly > mh as f32 + 20.0 {
                continue;
            }
            for &(sa, sb) in &ledge.visible_spans {
                draw_string_lights(
                    &mut c,
                    theme,
                    sa as f32 - ox,
                    sb as f32 - ox,
                    ly,
                    phase,
                );
            }
        }
    }

    // 2. Layer 2: Heightfield ledges (snowbanks / petals / sand / leaves)
    if ledges_enabled {
        for ledge in &surfaces.ledges {
            let ly = ledge.rect.1 as f32 - oy;
            if ly < -24.0 || ly > mh as f32 + 24.0 {
                continue;
            }
            draw_heightfield_ledge(&mut c, theme, ledge, ox, oy);
        }
    }

    // 3. Layer 3: Patrol Clearer (e.g. Yellow Snowplow)
    if let Some(pat) = patrol {
        let px = pat.x - ox;
        let py = pat.y - oy;
        if px >= -60.0 && px <= mw as f32 + 60.0 && py >= -40.0 && py <= mh as f32 + 40.0 {
            draw_patrol_clearer(&mut c, theme, px, py, pat.dir, phase);
        }
    }

    // 4. Layer 4: Multi-depth ambient particles + fireworks
    if particles_enabled {
        for fw in fireworks {
            let fx = fw.x - ox;
            let fy = fw.y - oy;
            let frac = (fw.life / fw.max_life).clamp(0.0, 1.0);
            let r = frac * 95.0;
            let alpha = ((1.0 - frac) * 180.0) as u8;
            let ring_col = Color::from_rgba8(
                (fw.col.red() * 255.0) as u8,
                (fw.col.green() * 255.0) as u8,
                (fw.col.blue() * 255.0) as u8,
                alpha,
            );
            c.draw_ellipse_center(fx, fy, r, r, None, Some(Pen::round(ring_col, 2.0)));
        }

        for p in particles {
            let px = p.x - ox;
            let py = p.y - oy;
            if px < -24.0 || px > mw as f32 + 24.0 || py < -24.0 || py > mh as f32 + 24.0 {
                continue;
            }
            draw_particle(&mut c, theme, p, px, py, phase);
        }
    }

    ov.win.present(&pm, mx, my, 1.0);
}

fn draw_string_lights(
    c: &mut Canvas,
    theme: ActiveTheme,
    x0: f32,
    x1: f32,
    y: f32,
    phase: f32,
) {
    if x1 - x0 < 36.0 {
        return;
    }
    let spacing = 36.0_f32;
    let count = ((x1 - x0) / spacing).floor() as i32;
    if count <= 0 {
        return;
    }
    let step = (x1 - x0) / count as f32;
    let wire_col = match theme {
        ActiveTheme::Spring => Color::from_rgba8(98, 128, 72, 180),
        ActiveTheme::Autumn => Color::from_rgba8(116, 74, 42, 185),
        _ => Color::from_rgba8(48, 54, 62, 180),
    };
    let mut wire = CurvePath::new();
    for i in 0..count {
        let sx = x0 + i as f32 * step;
        let ex = sx + step;
        let mx = (sx + ex) * 0.5;
        wire.move_to(sx, y + 1.0);
        wire.quad_to(mx, y + 8.0, ex, y + 1.0);
    }
    c.draw_path(&wire, None, Some(Pen::round(wire_col, 1.3)));

    let palette: &[Color] = match theme {
        ActiveTheme::Winter => &[
            Color::from_rgba8(255, 224, 130, 255),
            Color::from_rgba8(136, 214, 255, 255),
            Color::from_rgba8(255, 132, 150, 255),
            Color::from_rgba8(164, 244, 178, 255),
        ],
        ActiveTheme::Spring => &[
            Color::from_rgba8(255, 188, 214, 255),
            Color::from_rgba8(255, 224, 236, 255),
        ],
        ActiveTheme::Summer => &[
            Color::from_rgba8(255, 212, 74, 255),
            Color::from_rgba8(88, 212, 236, 255),
            Color::from_rgba8(255, 118, 108, 255),
        ],
        ActiveTheme::Autumn => &[
            Color::from_rgba8(242, 134, 48, 255),
            Color::from_rgba8(216, 68, 44, 255),
            Color::from_rgba8(242, 194, 58, 255),
        ],
        ActiveTheme::Halloween => &[
            Color::from_rgba8(255, 136, 28, 255),
            Color::from_rgba8(178, 92, 248, 255),
        ],
        ActiveTheme::NewYear => &[
            Color::from_rgba8(255, 224, 102, 255),
            Color::from_rgba8(255, 128, 198, 255),
            Color::from_rgba8(130, 230, 255, 255),
        ],
        ActiveTheme::StarryNight => &[
            Color::from_rgba8(224, 240, 255, 255),
            Color::from_rgba8(255, 236, 150, 255),
        ],
    };

    for i in 0..count {
        let bx = x0 + (i as f32 + 0.5) * step;
        let by = y + 6.5;
        let col = palette[(i as usize) % palette.len()];
        let twinkle = 0.65 + 0.35 * (phase * 1.4 + i as f32 * 0.9).sin();
        let ga = (twinkle * 95.0) as u8;
        let r = (col.red() * 255.0) as u8;
        let g = (col.green() * 255.0) as u8;
        let b = (col.blue() * 255.0) as u8;
        c.draw_ellipse_center(
            bx,
            by,
            9.5,
            9.5,
            Some(&Brush::Radial {
                cx: bx,
                cy: by,
                r: 9.5,
                stops: vec![
                    (0.0, Color::from_rgba8(r, g, b, ga)),
                    (1.0, Color::from_rgba8(r, g, b, 0)),
                ],
            }),
            None,
        );
        c.draw_ellipse_center(
            bx,
            by,
            3.2,
            4.2,
            Some(&Brush::Solid(Color::from_rgba8(r, g, b, (twinkle * 255.0) as u8))),
            None,
        );
    }
}

fn draw_heightfield_ledge(
    c: &mut Canvas,
    theme: ActiveTheme,
    ledge: &crate::season_world::surfaces::WindowLedge,
    ox: f32,
    oy: f32,
) {
    let base_y = ledge.rect.1 as f32 - oy;
    let max_h = match theme {
        ActiveTheme::Winter => 18.0,
        ActiveTheme::Summer | ActiveTheme::Autumn | ActiveTheme::Spring => 13.0,
        _ => 10.0,
    };
    let (top_col, mid_col, bot_col, rim_col) = match theme {
        ActiveTheme::Winter => (
            Color::from_rgba8(254, 255, 255, 250),
            Color::from_rgba8(232, 244, 254, 244),
            Color::from_rgba8(172, 206, 238, 238),
            Color::from_rgba8(255, 255, 255, 232),
        ),
        ActiveTheme::Spring => (
            Color::from_rgba8(255, 224, 238, 235),
            Color::from_rgba8(252, 196, 220, 228),
            Color::from_rgba8(236, 152, 188, 222),
            Color::from_rgba8(255, 244, 250, 175),
        ),
        ActiveTheme::Summer => (
            Color::from_rgba8(252, 234, 182, 235),
            Color::from_rgba8(240, 212, 144, 228),
            Color::from_rgba8(216, 178, 104, 222),
            Color::from_rgba8(255, 248, 218, 155),
        ),
        ActiveTheme::Autumn => (
            Color::from_rgba8(246, 152, 66, 238),
            Color::from_rgba8(224, 114, 46, 232),
            Color::from_rgba8(176, 68, 30, 226),
            Color::from_rgba8(255, 214, 148, 150),
        ),
        ActiveTheme::Halloween => (
            Color::from_rgba8(168, 122, 234, 215),
            Color::from_rgba8(130, 84, 198, 210),
            Color::from_rgba8(88, 52, 154, 202),
            Color::from_rgba8(224, 196, 255, 140),
        ),
        ActiveTheme::NewYear => (
            Color::from_rgba8(255, 232, 138, 230),
            Color::from_rgba8(246, 184, 156, 224),
            Color::from_rgba8(228, 122, 182, 218),
            Color::from_rgba8(255, 250, 215, 165),
        ),
        ActiveTheme::StarryNight => (
            Color::from_rgba8(226, 240, 255, 220),
            Color::from_rgba8(186, 212, 248, 214),
            Color::from_rgba8(138, 174, 234, 206),
            Color::from_rgba8(245, 252, 255, 170),
        ),
    };

    for &(sa, sb) in &ledge.visible_spans {
        let b0 = (((sa - ledge.rect.0) / BIN_PX).max(0)) as usize;
        let b1 = (((sb - ledge.rect.0) / BIN_PX).min(ledge.heightfield.len() as i32)) as usize;
        if b1 <= b0 + 1 {
            continue;
        }
        let has_any = ledge.heightfield[b0..b1].iter().any(|&v| v > 0.04);
        if !has_any {
            continue;
        }

        let x_start = (ledge.rect.0 + (b0 as i32) * BIN_PX) as f32 - ox;
        let x_end = (ledge.rect.0 + (b1 as i32) * BIN_PX) as f32 - ox;

        // Collect crest points for smooth quadratic Bezier snowbank contour
        let mut pts: Vec<(f32, f32)> = Vec::with_capacity((b1 - b0) + 2);
        pts.push((x_start, base_y + 1.5));
        for b in b0..b1 {
            let bx = (ledge.rect.0 + (b as i32) * BIN_PX) as f32 - ox + BIN_PX as f32 * 0.5;
            let h = ledge.heightfield[b] * max_h;
            pts.push((bx, base_y - h));
        }
        pts.push((x_end, base_y + 1.5));

        let mut fill_path = CurvePath::new();
        let mut rim_path = CurvePath::new();
        fill_path.move_to(x_start, base_y + 2.0);
        fill_path.line_to(pts[0].0, pts[0].1);
        rim_path.move_to(pts[0].0, pts[0].1 + 0.6);

        for i in 1..pts.len() - 1 {
            let (px, py) = pts[i];
            let (nx, ny) = pts[i + 1];
            let mx = (px + nx) * 0.5;
            let my = (py + ny) * 0.5;
            fill_path.quad_to(px, py, mx, my);
            rim_path.quad_to(px, py + 0.6, mx, my + 0.6);
        }
        if let Some(&(lx, ly)) = pts.last() {
            fill_path.line_to(lx, ly);
            rim_path.line_to(lx, ly + 0.6);
        }
        fill_path.line_to(x_end, base_y + 2.0);
        fill_path.close();

        c.draw_path(
            &fill_path,
            Some(&Brush::Linear {
                x0: 0.0,
                y0: base_y - max_h,
                x1: 0.0,
                y1: base_y + 2.0,
                stops: vec![(0.0, top_col), (0.58, mid_col), (1.0, bot_col)],
            }),
            None,
        );

        // Top specular rim along snowbank crest
        c.draw_path(&rim_path, None, Some(Pen::round(rim_col, 1.45)));

        // Subtle icy bottom tint line on Winter snowbanks
        if theme == ActiveTheme::Winter {
            c.draw_line(
                x_start + 2.0,
                base_y + 1.5,
                x_end - 2.0,
                base_y + 1.5,
                Pen::round(Color::from_rgba8(138, 182, 224, 135), 1.4),
            );
        }
    }
}

fn draw_patrol_clearer(
    c: &mut Canvas,
    theme: ActiveTheme,
    px: f32,
    py: f32,
    dir: f32,
    phase: f32,
) {
    c.save();
    c.translate(px, py);
    if dir < 0.0 {
        c.scale(-1.0, 1.0);
    }

    match theme {
        ActiveTheme::Winter => {
            // Yellow Snowplow matching YouTube Short!
            c.draw_rounded_rect(
                RectF::new(-18.0, -16.0, 30.0, 12.0),
                3.0,
                3.0,
                Some(&Brush::Solid(Color::from_rgba8(248, 198, 36, 255))),
                Some(Pen::round(Color::from_rgba8(146, 102, 12, 255), 1.2)),
            );
            // Cab
            c.draw_rounded_rect(
                RectF::new(-6.0, -24.0, 14.0, 9.0),
                2.5,
                2.5,
                Some(&Brush::Solid(Color::from_rgba8(252, 214, 62, 255))),
                None,
            );
            c.draw_rect(
                RectF::new(0.0, -22.0, 6.0, 5.0),
                Some(&Brush::Solid(Color::from_rgba8(136, 208, 245, 255))),
                None,
            );
            // Flashing amber roof beacon
            let flash = if (phase * 6.0).sin() > 0.0 { 255 } else { 110 };
            c.draw_ellipse_center(
                0.0,
                -26.0,
                2.6,
                2.6,
                Some(&Brush::Solid(Color::from_rgba8(255, 136, 28, flash))),
                None,
            );
            // Angled front plow blade
            c.draw_polygon(
                &[(12.0, -13.0), (20.0, -1.0), (14.0, -1.0)],
                Some(&Brush::Solid(Color::from_rgba8(186, 196, 212, 255))),
                Some(Pen::round(Color::from_rgba8(78, 86, 98, 255), 1.1)),
            );
            // Wheels
            let wheel = Brush::Solid(Color::from_rgba8(34, 38, 44, 255));
            c.draw_ellipse_center(-11.0, -3.5, 4.0, 4.0, Some(&wheel), None);
            c.draw_ellipse_center(5.0, -3.5, 4.0, 4.0, Some(&wheel), None);
        }
        ActiveTheme::Summer => {
            // Beach crab
            c.draw_ellipse_center(
                0.0,
                -9.0,
                12.0,
                8.0,
                Some(&Brush::Solid(Color::from_rgba8(236, 78, 56, 255))),
                None,
            );
            c.draw_ellipse_center(
                -5.0,
                -18.0,
                2.2,
                2.2,
                Some(&Brush::Solid(Color::BLACK)),
                None,
            );
            c.draw_ellipse_center(
                5.0,
                -18.0,
                2.2,
                2.2,
                Some(&Brush::Solid(Color::BLACK)),
                None,
            );
        }
        ActiveTheme::Autumn => {
            // Cute Hedgehog
            c.draw_ellipse_center(
                -2.0,
                -9.0,
                14.0,
                9.5,
                Some(&Brush::Solid(Color::from_rgba8(136, 86, 52, 255))),
                None,
            );
            c.draw_ellipse_center(
                8.0,
                -7.0,
                6.0,
                5.5,
                Some(&Brush::Solid(Color::from_rgba8(224, 186, 146, 255))),
                None,
            );
            c.draw_ellipse_center(
                13.5,
                -7.0,
                1.8,
                1.8,
                Some(&Brush::Solid(Color::BLACK)),
                None,
            );
        }
        ActiveTheme::Halloween => {
            // Friendly ghost sweeper
            c.draw_ellipse_center(
                0.0,
                -14.0,
                11.0,
                12.0,
                Some(&Brush::Solid(Color::from_rgba8(244, 240, 255, 225))),
                None,
            );
            c.draw_ellipse_center(
                3.0,
                -16.0,
                1.8,
                2.2,
                Some(&Brush::Solid(Color::from_rgba8(48, 36, 76, 255))),
                None,
            );
        }
        _ => {
            // Glowing Butterfly / Sparkler Drone / Comet clearer
            let col = match theme {
                ActiveTheme::Spring => Color::from_rgba8(255, 168, 212, 245),
                ActiveTheme::NewYear => Color::from_rgba8(255, 216, 98, 245),
                _ => Color::from_rgba8(146, 216, 255, 245),
            };
            c.draw_ellipse_center(0.0, -11.0, 10.0, 7.0, Some(&Brush::Solid(col)), None);
        }
    }

    c.restore();
}

fn draw_particle(
    c: &mut Canvas,
    theme: ActiveTheme,
    p: &Particle,
    px: f32,
    py: f32,
    phase: f32,
) {
    let fade = if p.depth == 2 {
        (1.0 - p.life / p.max_life).clamp(0.0, 1.0)
    } else {
        1.0
    };
    if p.depth == 0 && theme != ActiveTheme::StarryNight {
        let (r, g, b, a0) = match theme {
            ActiveTheme::Winter => (246, 252, 255, (112.0 * fade) as u8),
            ActiveTheme::Spring => (255, 200, 226, (105.0 * fade) as u8),
            ActiveTheme::Summer => {
                let pulse = (0.4 + 0.6 * (0.5 + 0.5 * (phase * p.vrot + p.rot).sin())) * fade;
                (255, 226, 108, (118.0 * pulse) as u8)
            }
            ActiveTheme::Autumn => (248, 164, 72, (98.0 * fade) as u8),
            ActiveTheme::Halloween => (178, 118, 255, (102.0 * fade) as u8),
            _ => (255, 226, 134, (104.0 * fade) as u8),
        };
        c.draw_ellipse_center(
            px,
            py,
            p.size,
            p.size,
            Some(&Brush::Radial {
                cx: px,
                cy: py,
                r: p.size,
                stops: vec![
                    (0.0, Color::from_rgba8(r, g, b, a0)),
                    (0.55, Color::from_rgba8(r, g, b, a0 / 2)),
                    (1.0, Color::from_rgba8(r, g, b, 0)),
                ],
            }),
            None,
        );
        return;
    }

    match theme {
        ActiveTheme::Winter => {
            if p.depth == 2 {
                // Crisp snowplow spray sparkle
                let alpha = (230.0 * fade) as u8;
                c.draw_ellipse_center(
                    px,
                    py,
                    p.size * 0.72,
                    p.size * 0.72,
                    Some(&Brush::Solid(Color::from_rgba8(248, 252, 255, alpha))),
                    None,
                );
                return;
            }
            // Crisp rotating 6-arm crystal star / dendrite snowflake
            let r = p.size;
            c.save();
            c.translate(px, py);
            c.rotate_deg(p.rot);

            let mut crystal = CurvePath::new();
            let show_branches = r >= 4.2;
            for arm in 0..6 {
                let ang = (arm as f32) * (std::f32::consts::PI / 3.0);
                let (ca, sa) = (ang.cos(), ang.sin());
                crystal.move_to(0.0, 0.0);
                crystal.line_to(ca * r, sa * r);
                if show_branches {
                    let bx = ca * r * 0.56;
                    let by = sa * r * 0.56;
                    let blen = r * 0.34;
                    let a_l = ang + 0.72;
                    let a_r = ang - 0.72;
                    crystal.move_to(bx, by);
                    crystal.line_to(bx + a_l.cos() * blen, by + a_l.sin() * blen);
                    crystal.move_to(bx, by);
                    crystal.line_to(bx + a_r.cos() * blen, by + a_r.sin() * blen);
                }
            }
            // Subtle icy halo for legibility on light backgrounds + bright white crystal core
            c.draw_path(
                &crystal,
                None,
                Some(Pen::round(
                    Color::from_rgba8(178, 220, 252, (125.0 * fade) as u8),
                    1.85,
                )),
            );
            c.draw_path(
                &crystal,
                None,
                Some(Pen::round(
                    Color::from_rgba8(252, 254, 255, (238.0 * fade) as u8),
                    1.0,
                )),
            );
            // Tiny center ice sparkle
            c.draw_ellipse_center(
                0.0,
                0.0,
                (r * 0.2).max(1.0),
                (r * 0.2).max(1.0),
                Some(&Brush::Solid(Color::from_rgba8(255, 255, 255, (245.0 * fade) as u8))),
                None,
            );
            c.restore();
        }
        ActiveTheme::Spring => {
            // 5-petal sakura blossom with golden stamen center
            let r = p.size;
            c.save();
            c.translate(px, py);
            c.rotate_deg(p.rot);
            let fill_col = match p.hue % 3 {
                0 => Color::from_rgba8(255, 186, 216, (230.0 * fade) as u8),
                1 => Color::from_rgba8(255, 218, 234, (226.0 * fade) as u8),
                _ => Color::from_rgba8(250, 166, 202, (228.0 * fade) as u8),
            };
            let outline_col = Color::from_rgba8(226, 128, 168, (135.0 * fade) as u8);
            let mut flower = CurvePath::new();
            for i in 0..5 {
                let ang = (i as f32) * (std::f32::consts::TAU / 5.0);
                let a_l = ang - 0.42;
                let a_r = ang + 0.42;
                let a_tl = ang - 0.16;
                let a_tr = ang + 0.16;
                flower.move_to(0.0, 0.0);
                flower.quad_to(
                    a_l.cos() * r * 0.78,
                    a_l.sin() * r * 0.78,
                    a_tl.cos() * r,
                    a_tl.sin() * r,
                );
                // Subtle cherry-blossom tip notch
                flower.line_to(ang.cos() * r * 0.84, ang.sin() * r * 0.84);
                flower.line_to(a_tr.cos() * r, a_tr.sin() * r);
                flower.quad_to(
                    a_r.cos() * r * 0.78,
                    a_r.sin() * r * 0.78,
                    0.0,
                    0.0,
                );
                flower.close();
            }
            c.draw_path(
                &flower,
                Some(&Brush::Solid(fill_col)),
                Some(Pen::round(outline_col, 0.65)),
            );
            // Warm sakura stamen center
            c.draw_ellipse_center(
                0.0,
                0.0,
                (r * 0.22).max(1.1),
                (r * 0.22).max(1.1),
                Some(&Brush::Solid(Color::from_rgba8(255, 224, 128, (235.0 * fade) as u8))),
                None,
            );
            c.restore();
        }
        ActiveTheme::Summer => {
            // Firefly with soft radial golden glow + bright warm core
            let pulse = (0.35 + 0.65 * (0.5 + 0.5 * (phase * p.vrot + p.rot).sin())) * fade;
            let glow_r = p.size * 3.4;
            c.draw_ellipse_center(
                px,
                py,
                glow_r,
                glow_r,
                Some(&Brush::Radial {
                    cx: px,
                    cy: py,
                    r: glow_r,
                    stops: vec![
                        (0.0, Color::from_rgba8(255, 244, 148, (158.0 * pulse) as u8)),
                        (0.42, Color::from_rgba8(255, 210, 68, (68.0 * pulse) as u8)),
                        (1.0, Color::from_rgba8(255, 192, 42, 0)),
                    ],
                }),
                None,
            );
            c.draw_ellipse_center(
                px,
                py,
                p.size * 0.85,
                p.size * 0.85,
                Some(&Brush::Solid(Color::from_rgba8(
                    255,
                    252,
                    214,
                    (245.0 * pulse) as u8,
                ))),
                None,
            );
        }
        ActiveTheme::Autumn => {
            // Angled maple / autumn leaf silhouette with crisp center vein
            let r = p.size;
            c.save();
            c.translate(px, py);
            c.rotate_deg(p.rot);
            let col = match p.hue % 4 {
                0 => Color::from_rgba8(232, 92, 38, (232.0 * fade) as u8),
                1 => Color::from_rgba8(244, 164, 42, (232.0 * fade) as u8),
                2 => Color::from_rgba8(198, 56, 44, (232.0 * fade) as u8),
                _ => Color::from_rgba8(218, 114, 34, (232.0 * fade) as u8),
            };
            let edge_col = Color::from_rgba8(126, 44, 18, (145.0 * fade) as u8);
            let vein_col = Color::from_rgba8(108, 38, 16, (165.0 * fade) as u8);

            let mut veins = CurvePath::new();
            if p.hue % 2 == 0 {
                // 5-lobe maple leaf silhouette
                let pts = [
                    (0.0, r * 0.55),
                    (-r * 0.72, r * 0.36),
                    (-r * 0.32, r * 0.08),
                    (-r * 0.96, -r * 0.18),
                    (-r * 0.36, -r * 0.30),
                    (0.0, -r),
                    (r * 0.36, -r * 0.30),
                    (r * 0.96, -r * 0.18),
                    (r * 0.32, r * 0.08),
                    (r * 0.72, r * 0.36),
                ];
                c.draw_polygon(
                    &pts,
                    Some(&Brush::Solid(col)),
                    Some(Pen::round(edge_col, 0.7)),
                );
                // Stem + center vein + two side veins
                veins.move_to(0.0, r * 0.95);
                veins.line_to(0.0, -r * 0.72);
                veins.move_to(0.0, r * 0.18);
                veins.line_to(-r * 0.62, -r * 0.12);
                veins.move_to(0.0, r * 0.18);
                veins.line_to(r * 0.62, -r * 0.12);
            } else {
                // Tapered autumn leaf silhouette
                let mut leaf = CurvePath::new();
                leaf.move_to(0.0, r * 0.68);
                leaf.quad_to(-r * 0.78, 0.0, 0.0, -r * 0.95);
                leaf.quad_to(r * 0.78, 0.0, 0.0, r * 0.68);
                leaf.close();
                c.draw_path(
                    &leaf,
                    Some(&Brush::Solid(col)),
                    Some(Pen::round(edge_col, 0.7)),
                );
                veins.move_to(0.0, r * 0.96);
                veins.line_to(0.0, -r * 0.74);
                veins.move_to(0.0, r * 0.12);
                veins.line_to(-r * 0.34, -r * 0.18);
                veins.move_to(0.0, r * 0.12);
                veins.line_to(r * 0.34, -r * 0.18);
            }
            c.draw_path(&veins, None, Some(Pen::round(vein_col, 0.85)));
            c.restore();
        }
        ActiveTheme::Halloween => {
            if p.hue == 0 && p.depth == 1 {
                // Little bat silhouette
                let flap = (phase * 12.0 + p.rot).sin() * 4.0;
                c.draw_polygon(
                    &[
                        (px - 7.0, py - flap),
                        (px, py + 2.0),
                        (px + 7.0, py - flap),
                        (px, py - 2.0),
                    ],
                    Some(&Brush::Solid(Color::from_rgba8(32, 24, 42, 220))),
                    None,
                );
            } else {
                c.draw_ellipse_center(
                    px,
                    py,
                    p.size * 0.6,
                    p.size * 0.6,
                    Some(&Brush::Solid(Color::from_rgba8(255, 138, 36, (185.0 * fade) as u8))),
                    None,
                );
            }
        }
        ActiveTheme::NewYear => {
            let col = match p.hue % 4 {
                0 => Color::from_rgba8(255, 218, 78, (235.0 * fade) as u8),
                1 => Color::from_rgba8(255, 108, 178, (235.0 * fade) as u8),
                2 => Color::from_rgba8(98, 218, 255, (235.0 * fade) as u8),
                _ => Color::from_rgba8(168, 255, 132, (235.0 * fade) as u8),
            };
            c.save();
            c.translate(px, py);
            c.rotate_deg(p.rot);
            c.draw_rect(
                RectF::new(-p.size * 0.5, -p.size * 0.25, p.size, p.size * 0.5),
                Some(&Brush::Solid(col)),
                None,
            );
            c.restore();
        }
        ActiveTheme::StarryNight => {
            if p.depth == 2 {
                // Shooting star tail
                c.draw_line(
                    px,
                    py,
                    px - p.vx * 0.05,
                    py - p.vy * 0.05,
                    Pen::round(Color::from_rgba8(210, 238, 255, (235.0 * fade) as u8), 2.4),
                );
            } else {
                let twinkle = (0.35 + 0.65 * (phase * p.vrot + p.x * 0.01).sin().abs()) * fade;
                let alpha = (twinkle * 230.0) as u8;
                let col = Color::from_rgba8(245, 248, 255, alpha);
                c.draw_line(px - p.size, py, px + p.size, py, Pen::round(col, 1.3));
                c.draw_line(px, py - p.size, px, py + p.size, Pen::round(col, 1.3));
            }
        }
    }
}
