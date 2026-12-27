use std::f32::consts::{PI, TAU};
use std::time::{Duration, Instant};

use rand::Rng;
use tiny_skia::{Color, Pixmap};

use chrono::Timelike;
use crate::gfx::layered_window::{LayeredWindow, MonitorRect, Presenter};
use std::sync::mpsc::{sync_channel, SyncSender, TrySendError};
use crate::gfx::{Brush, Canvas, CurvePath, Pen, RectF};
use crate::season_world::surfaces::{SurfaceTracker, WindowLedge, BIN_PX};
use crate::season_world::ActiveTheme;
use crate::season_world::snow::{SnowProfile, SnowTransition};
use crate::weather::LiveWeatherKind;

/// Runtime toggles for Saison-Welt 2.0 overlay FX.
#[derive(Debug, Clone, Copy)]
pub struct OverlayFx {
    pub mouse_wind: bool,
    pub paw_prints: bool,
    pub live_weather_fx: bool,
    pub live_weather: LiveWeatherKind,
    pub day_night_lights: bool,
    pub reduced_motion: bool,
}

impl Default for OverlayFx {
    fn default() -> Self {
        Self {
            mouse_wind: true,
            paw_prints: true,
            live_weather_fx: true,
            live_weather: LiveWeatherKind::None,
            day_night_lights: false,
            reduced_motion: false,
        }
    }
}

/// Pure helper: string lights shine all day unless `day_night_lights` limits them to 18:00–06:59.
pub fn lights_active_for_hour(day_night_lights: bool, hour: u32) -> bool {
    !day_night_lights || hour >= 18 || hour < 7
}

/// Pure helper: ambient snow/rain/storm precipitation only draws when falling particles are enabled.
pub fn precipitation_allowed(particles_enabled: bool, density: f32) -> bool {
    particles_enabled && density > 0.0
}

/// Returns monitor indices matching `filter` ("all", "primary", "secondary", or 1-based CSV like "1,3").
pub fn filter_monitor_indices(monitors: &[MonitorRect], filter: &str) -> Vec<usize> {
    let f = filter.trim().to_ascii_lowercase();
    if f.is_empty() || f == "all" {
        return (0..monitors.len()).collect();
    }
    if f == "primary" {
        return monitors
            .iter()
            .enumerate()
            .filter(|(_, m)| m.is_primary)
            .map(|(i, _)| i)
            .collect();
    }
    if f == "secondary" {
        return monitors
            .iter()
            .enumerate()
            .filter(|(_, m)| !m.is_primary)
            .map(|(i, _)| i)
            .collect();
    }
    let picked: Vec<usize> = f
        .split([',', ';', ' '])
        .filter_map(|tok| tok.trim().parse::<usize>().ok())
        .filter_map(|one_based| one_based.checked_sub(1))
        .filter(|&idx| idx < monitors.len())
        .collect();
    if picked.is_empty() {
        (0..monitors.len()).collect()
    } else {
        picked
    }
}

#[derive(Debug, Clone)]
pub struct PawPrint {
    pub x: f32,
    pub y: f32,
    pub facing_right: bool,
    pub age: f32,
    pub max_age: f32,
    pub theme: ActiveTheme,
}

#[derive(Debug, Clone)]
struct RainDrop {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    len: f32,
}

#[derive(Debug, Clone)]
struct RainSplash {
    x: f32,
    y: f32,
    age: f32,
    max_age: f32,
}

#[derive(Debug, Clone)]
struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    size: f32,
    rot: f32,
    vrot: f32,
    depth: u8, // 0 = bokeh bg, 1 = mid crisp, 2 = spray/spark/shooting-star
    life: f32,
    max_life: f32,
    hue: u8,
    wind_vx: f32,
    wind_vy: f32,
}

#[derive(Debug, Clone)]
struct FireworkRocket {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    target_y: f32,
    col: Color,
    trail: Vec<(f32, f32)>,
}

#[derive(Debug, Clone)]
struct FireworkBurst {
    x: f32,
    y: f32,
    life: f32,
    max_life: f32,
    col: Color,
    col2: Color,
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
    dpi_scale: f32,
}

/// Everything one monitor needs to draw a frame, owned so it can cross to the render thread.
struct Frame {
    mon: MonitorRect,
    theme: ActiveTheme,
    snow: SnowProfile,
    ledges_enabled: bool,
    lights_enabled: bool,
    particles_enabled: bool,
    ledges: Vec<WindowLedge>,
    particles: Vec<Particle>,
    rockets: Vec<FireworkRocket>,
    fireworks: Vec<FireworkBurst>,
    patrol: Option<PatrolClearer>,
    paw_prints: Vec<PawPrint>,
    rain_drops: Vec<RainDrop>,
    rain_splashes: Vec<RainSplash>,
    lightning_alpha: f32,
    live_weather: LiveWeatherKind,
    show_sunbeams: bool,
    phase: f32,
}

struct MonitorOverlay {
    mon: MonitorRect,
    win: LayeredWindow,
    /// GPU (DirectComposition) window; rebuilt as a CPU window if the GPU path fails.
    composited: bool,
    /// Depth-1 queue to this monitor's render thread; a full queue = worker busy → skip frame.
    tx: SyncSender<Frame>,
}

fn spawn_render_worker(mut presenter: Presenter, composited: bool) -> SyncSender<Frame> {
    let (tx, rx) = sync_channel::<Frame>(1);
    std::thread::spawn(move || {
        let mut pm: Option<Pixmap> = None;
        let mut gpu: Option<crate::gfx::d2d::GpuTarget> = None;
        let mut gpu_failed = !composited;
        // Ends when the MonitorOverlay (and its sender) is dropped.
        // DESKTOPCAT_PROFILE=1 logs the average frame cost every 300 frames (#17 measurement).
        let profile = std::env::var("DESKTOPCAT_PROFILE").is_ok();
        let (mut n, mut total) = (0u32, std::time::Duration::ZERO);
        while let Ok(f) = rx.recv() {
            let t0 = Instant::now();
            if !gpu_failed && gpu.is_none() {
                let (_, _, w, h) = f.mon.full;
                gpu = crate::gfx::d2d::GpuTarget::new(presenter.hwnd(), w.max(1) as u32, h.max(1) as u32);
                if gpu.is_none() {
                    gpu_failed = true;
                    fail_gpu("init");
                }
            }
            if gpu_failed && composited {
                continue; // window is being rebuilt as a CPU window by the main thread
            }
            if !render_monitor_overlay(&mut pm, &mut gpu, &mut presenter, &f) {
                gpu_failed = true;
                fail_gpu("frame");
            }
            if profile {
                total += t0.elapsed();
                n += 1;
                if n == 300 {
                    crate::app::log_line(&format!(
                        "PROFILE overlay {}x{}: {:.2} ms/frame (render+present)",
                        f.mon.full.2,
                        f.mon.full.3,
                        total.as_secs_f64() * 1000.0 / n as f64
                    ));
                    (n, total) = (0, std::time::Duration::ZERO);
                }
            }
        }
    });
    tx
}

/// Turns GPU rendering off for this session; `sync_monitors` then rebuilds CPU windows.
pub(crate) fn fail_gpu(stage: &str) {
    crate::app::log_line(&format!("GPU overlay {stage} failed, falling back to CPU rendering"));
    crate::gfx::GPU_ENABLED.store(false, std::sync::atomic::Ordering::Relaxed);
}

pub struct OverlayRenderer {
    transition: SnowTransition,
    windows: Vec<MonitorOverlay>,
    always_on_top: bool,
    particles: Vec<Particle>,
    rockets: Vec<FireworkRocket>,
    fireworks: Vec<FireworkBurst>,
    patrol: Option<PatrolClearer>,
    patrol_cooldown: f32,
    light_phase: f32,
    pub fx: OverlayFx,
    prev_cursor: Option<(i32, i32)>,
    paw_prints: Vec<PawPrint>,
    rain_drops: Vec<RainDrop>,
    rain_splashes: Vec<RainSplash>,
    lightning_alpha: f32,
    lightning_cooldown: f32,
    last_tick: Instant,
    last_render: Instant,
    /// Set when a tracked window moved: repaint this frame instead of waiting for the 30 FPS slot.
    pub force_render: bool,
}

impl OverlayRenderer {
    pub fn new(always_on_top: bool, snow: SnowProfile) -> Self {
        Self {
            transition: SnowTransition::new(snow),
            windows: Vec::new(),
            always_on_top,
            particles: Vec::with_capacity(260),
            rockets: Vec::new(),
            fireworks: Vec::new(),
            patrol: None,
            patrol_cooldown: 8.0,
            light_phase: 0.0,
            fx: OverlayFx::default(),
            prev_cursor: None,
            paw_prints: Vec::with_capacity(48),
            rain_drops: Vec::new(),
            rain_splashes: Vec::new(),
            lightning_alpha: 0.0,
            lightning_cooldown: 14.0,
            last_tick: Instant::now(),
            last_render: crate::ago(Duration::from_secs(1)),
            force_render: false,
        }
    }

    pub fn stamp_paw_print(&mut self, x: f32, y: f32, facing_right: bool, theme: ActiveTheme) {
        if !self.fx.paw_prints {
            return;
        }
        if self.paw_prints.len() >= 48 {
            self.paw_prints.remove(0);
        }
        self.paw_prints.push(PawPrint {
            x,
            y,
            facing_right,
            age: 0.0,
            max_age: 8.0,
            theme,
        });
    }

    pub fn hwnds(&self) -> Vec<isize> {
        self.windows.iter().map(|m| m.win.id()).collect()
    }

    pub fn is_primary(&self, index: usize) -> bool {
        self.windows.get(index).map_or(true, |w| w.mon.is_primary)
    }

    pub fn reset_particles(&mut self) {
        self.particles.clear();
        self.rockets.clear();
        self.fireworks.clear();
        self.patrol = None;
    }

    /// Immediately clears falling ambient particles & rockets while keeping
    /// patrol clearers, string lights, and ledge visuals alive.
    pub fn clear_ambient_particles(&mut self) {
        self.particles.retain(|p| p.depth == 2);
        self.rockets.clear();
    }

    pub fn set_topmost(&mut self, topmost: bool) {
        self.always_on_top = topmost;
        for w in &self.windows {
            w.win.set_topmost(topmost);
        }
    }

    /// Keep the snow layer beneath the pet so piles never cover it.
    pub fn place_below(&self, above: isize) {
        for w in &self.windows {
            w.win.place_below(above);
        }
    }

    pub fn hide(&mut self) {
        for w in &mut self.windows {
            w.win.hide();
        }
    }

    fn sync_monitors(&mut self, monitors: &[MonitorRect], fullscreen_monitors: &[usize]) {
        let gpu = crate::gfx::gpu_wanted();
        let same = self.windows.len() == monitors.len()
            && self.windows.iter().all(|o| o.composited == gpu)
            && self
                .windows
                .iter()
                .zip(monitors.iter())
                .all(|(o, m)| o.mon.full == m.full);
        if !same {
            self.windows.clear();
            for (idx, mon) in monitors.iter().enumerate() {
                let mut win = if gpu {
                    LayeredWindow::new_composited("DesktopCatSeasonOverlay", self.always_on_top)
                } else {
                    LayeredWindow::new("DesktopCatSeasonOverlay", self.always_on_top, true, true)
                };
                if !fullscreen_monitors.contains(&idx) {
                    win.show();
                }
                let tx = spawn_render_worker(win.presenter(), gpu);
                self.windows.push(MonitorOverlay { mon: *mon, win, composited: gpu, tx });
            }
        } else {
            for (idx, o) in self.windows.iter_mut().enumerate() {
                o.mon = monitors[idx];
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
            Color::from_rgba8(255, 218, 88, 255),
            Color::from_rgba8(102, 224, 255, 255),
            Color::from_rgba8(168, 255, 134, 255),
            Color::from_rgba8(216, 148, 255, 255),
        ];
        let mut rng = rand::thread_rng();
        let i1 = rng.gen_range(0..cols.len());
        let i2 = (i1 + rng.gen_range(1..cols.len())) % cols.len();
        let col = cols[i1];
        let col2 = cols[i2];
        let by = y - 60.0;
        self.fireworks.push(FireworkBurst {
            x,
            y: by,
            life: 0.0,
            max_life: 1.35,
            col,
            col2,
        });
        for i in 0..28 {
            let a = (i as f32 / 28.0) * TAU + rng.gen_range(-0.08..0.08);
            let sp = if i % 2 == 0 {
                rng.gen_range(120.0..235.0)
            } else {
                rng.gen_range(55.0..120.0)
            };
            self.particles.push(Particle {
                x,
                y: by,
                vx: a.cos() * sp,
                vy: a.sin() * sp,
                size: rng.gen_range(2.6..4.8),
                rot: 0.0,
                vrot: 0.0,
                depth: 2,
                life: 0.0,
                max_life: rng.gen_range(0.85..1.45),
                hue: i as u8 % 4,
                wind_vx: 0.0,
                wind_vy: 0.0,
            });
        }
    }

    fn launch_rocket(&mut self, m: &MonitorRect, rng: &mut impl Rng) {
        let cols = [
            Color::from_rgba8(255, 218, 88, 255),
            Color::from_rgba8(255, 118, 178, 255),
            Color::from_rgba8(102, 224, 255, 255),
            Color::from_rgba8(178, 255, 138, 255),
        ];
        let s = m.dpi_scale();
        let pad = (120.0 * s) as i32;
        let x_hi = (m.full.2 - pad).max(pad + 40);
        let sx = (m.full.0 + rng.gen_range(pad..x_hi)) as f32;
        let sy = (m.work.1 + m.work.3) as f32;
        let target_y = m.full.1 as f32 + rng.gen_range((m.full.3 as f32 * 0.16)..(m.full.3 as f32 * 0.48));
        self.rockets.push(FireworkRocket {
            x: sx,
            y: sy,
            vx: rng.gen_range(-42.0..42.0) * s,
            vy: -rng.gen_range(440.0..620.0) * s,
            target_y,
            col: cols[rng.gen_range(0..cols.len())],
            trail: Vec::with_capacity(14),
        });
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
                    self.launch_rocket(m, &mut rng);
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
                let sa = visible_fill(a);
                let sb = visible_fill(b);
                sa.partial_cmp(&sb).unwrap_or(std::cmp::Ordering::Equal)
            });

        if let Some(ledge) = best {
            let mut rng = rand::thread_rng();
            let dir = if rng.gen_bool(0.5) { 1.0 } else { -1.0 };
            let x0 = ledge.rect.0 as f32;
            let x1 = (ledge.rect.0 + ledge.rect.2) as f32;
            let cx = (x0 + x1) * 0.5;
            let cy = ledge.rect.1 as f32;
            let dpi_scale = monitors
                .iter()
                .find(|m| point_in_rect(cx, cy, m.full))
                .map(|m| m.dpi_scale())
                .unwrap_or(1.0);
            self.patrol = Some(PatrolClearer {
                hwnd: ledge.hwnd,
                x: if dir > 0.0 { x0 } else { x1 },
                y: cy,
                x_min: x0 - 24.0 * dpi_scale,
                x_max: x1 + 24.0 * dpi_scale,
                dir,
                speed: 140.0 * dpi_scale,
                dpi_scale,
            });
        } else if let Some(m) = monitors
            .iter()
            .enumerate()
            .find(|(idx, _)| !fullscreen_monitors.contains(idx))
            .map(|(_, m)| m)
        {
            let dpi_scale = m.dpi_scale();
            self.patrol = Some(PatrolClearer {
                hwnd: 0,
                x: m.work.0 as f32,
                y: (m.work.1 + m.work.3) as f32,
                x_min: m.work.0 as f32,
                x_max: (m.work.0 + m.work.2) as f32,
                dir: 1.0,
                speed: 155.0 * dpi_scale,
                dpi_scale,
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        theme: ActiveTheme,
        profile: SnowProfile,
        particles_enabled: bool,
        ledges_enabled: bool,
        lights_enabled: bool,
        patrol_enabled: bool,
        surfaces: &mut SurfaceTracker,
        monitors: &[MonitorRect],
        fullscreen_monitors: &[usize],
    ) {
        let now = Instant::now();
        let dt = now
            .duration_since(self.last_tick)
            .as_secs_f32()
            .clamp(0.001, 0.06);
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

        // Purge particles, rockets, fireworks, and patrol on fullscreen monitors
        if !fs_rects.is_empty() {
            self.particles
                .retain(|p| !fs_rects.iter().any(|&r| point_in_rect(p.x, p.y, r)));
            self.rockets
                .retain(|rk| !fs_rects.iter().any(|&r| point_in_rect(rk.x, rk.y, r)));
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
            self.rockets.clear();
            self.fireworks.clear();
            self.patrol = None;
            return;
        }

        self.light_phase += dt * 1.5;

        // One profile drives the ambient particles of every season.
        let winter = theme == ActiveTheme::Winter;
        let snow = self.transition.step(profile, dt);
        let mult = snow.density / 100.0;
        let precip_ok = precipitation_allowed(particles_enabled, snow.density);
        if ledges_enabled {
            for ledge in &mut surfaces.ledges {
                snow.advance_bank(ledge, dt, winter && precip_ok);
            }
        }
        let target_count = if particles_enabled {
            let base = match theme {
                ActiveTheme::StarryNight => 88.0,
                ActiveTheme::Summer => 64.0,
                ActiveTheme::Spring => 105.0,
                _ => 115.0,
            };
            (base * mult * crate::power::share()).round() as usize
        } else {
            0
        };

        let mut rng = rand::thread_rng();
        // Maintain ambient particles ONLY across non-fullscreen monitors when enabled
        if particles_enabled {
            let active_ambient = self.particles.iter().filter(|p| p.depth < 2).count();
            if active_ambient > target_count {
                let mut excess = active_ambient - target_count;
                self.particles.retain(|p| {
                    if p.depth < 2 && excess > 0 {
                        excess -= 1;
                        false
                    } else {
                        true
                    }
                });
            }
            if active_ambient < target_count {
                let spawn_n = (target_count - active_ambient).min(6);
                for _ in 0..spawn_n {
                    let mon = active_monitors[rng.gen_range(0..active_monitors.len())];
                    self.particles.push(spawn_particle(theme, mon, &mut rng));
                }
            }
        } else {
            // Keep only transient patrol spray/firework sparks when ambient falling animations are disabled
            self.particles.retain(|p| p.depth == 2);
            self.rockets.clear();
        }

        // Periodic patrol clearer (stays alive even when falling animations are disabled!)
        if patrol_enabled || self.patrol.is_some() {
            if let Some(mut pat) = self.patrol.take() {
                pat.x += pat.dir * pat.speed * snow.plow_speed / 100.0 * dt;
                let s = pat.dpi_scale;
                if pat.hwnd != 0 {
                    if let Some(l) = surfaces.ledges.iter_mut().find(|l| l.hwnd == pat.hwnd) {
                        pat.y = l.rect.1 as f32;
                        pat.x_min = l.rect.0 as f32 - 24.0 * s;
                        pat.x_max = (l.rect.0 + l.rect.2) as f32 + 24.0 * s;
                        let cleared = l.clear_span(pat.x - 22.0 * s, pat.x + 22.0 * s);
                        if cleared > 0.03 {
                            for _ in 0..4 {
                                self.particles.push(Particle {
                                    x: pat.x + pat.dir * 16.0 * s,
                                    y: pat.y - 6.0 * s,
                                    vx: (pat.dir * rng.gen_range(58.0..155.0)
                                        + rng.gen_range(-28.0..28.0))
                                        * s,
                                    vy: rng.gen_range(-185.0..-78.0) * s,
                                    size: rng.gen_range(2.6..5.4),
                                    rot: rng.gen_range(0.0..360.0),
                                    vrot: rng.gen_range(-6.0..6.0),
                                    depth: 2,
                                    life: 0.0,
                                    max_life: 0.72,
                                    hue: rng.gen_range(0..4),
                                    wind_vx: 0.0,
                                    wind_vy: 0.0,
                                });
                            }
                        }
                    }
                }
                let in_fs = fs_rects.iter().any(|&r| point_in_rect(pat.x, pat.y, r));
                if !in_fs && pat.x >= pat.x_min - 12.0 * s && pat.x <= pat.x_max + 12.0 * s {
                    self.patrol = Some(pat);
                } else {
                    self.patrol_cooldown = 6.0;
                }
            } else {
                // Snow piles up over time; the plow only comes once a ledge is really full.
                self.patrol_cooldown -= dt;
                if ledges_enabled && self.patrol_cooldown <= 0.0 && needs_plow(&surfaces.ledges, snow.plow_at / 100.0) {
                    self.spawn_patrol(surfaces, monitors, fullscreen_monitors);
                    self.patrol_cooldown = 6.0;
                }
            }
        } else {
            self.patrol = None;
        }

        // New Year ascending firework rockets
        if particles_enabled
            && theme == ActiveTheme::NewYear
            && self.rockets.len() < 4
            && rng.gen::<f32>() < dt * 0.62 * mult
        {
            let m = active_monitors[rng.gen_range(0..active_monitors.len())];
            self.launch_rocket(m, &mut rng);
        }

        // Advance ascending rockets & burst at apex
        let mut newly_burst: Vec<(f32, f32)> = Vec::new();
        for rk in &mut self.rockets {
            rk.trail.push((rk.x, rk.y));
            if rk.trail.len() > 14 {
                rk.trail.remove(0);
            }
            rk.x += rk.vx * dt;
            rk.y += rk.vy * dt;
            rk.vy += 120.0 * dt;
            if rk.y <= rk.target_y || rk.vy >= -40.0 {
                newly_burst.push((rk.x, rk.y + 60.0));
            }
        }
        self.rockets.retain(|rk| rk.y > rk.target_y && rk.vy < -40.0);
        for (bx, by) in newly_burst {
            self.burst_fireworks_at(bx, by);
        }

        // Advance firework starbursts
        for fw in &mut self.fireworks {
            fw.life += dt;
        }
        self.fireworks.retain(|fw| {
            fw.life < fw.max_life && !fs_rects.iter().any(|&r| point_in_rect(fw.x, fw.y, r))
        });

        // Mouse-wind physics: fast cursor sweeps gently push nearby ambient particles.
        let cursor_impulse = if self.fx.mouse_wind && !self.fx.reduced_motion {
            let (cx, cy) = crate::gfx::layered_window::cursor_pos();
            let prev = self.prev_cursor.replace((cx, cy));
            prev.map(|(px, py)| {
                let dvx = ((cx - px) as f32 / dt).clamp(-900.0, 900.0);
                let dvy = ((cy - py) as f32 / dt).clamp(-900.0, 900.0);
                (cx as f32, cy as f32, dvx, dvy)
            })
        } else {
            self.prev_cursor = None;
            None
        };

        // Advance fading paw prints.
        for pp in &mut self.paw_prints {
            pp.age += dt;
        }
        self.paw_prints.retain(|pp| pp.age < pp.max_age);

        // Live real-time weather FX (rain + ledge splashes + soft storm lightning glow).
        // Precipitation respects the user's "particles off / snow off" setting across updates.
        let active_weather = if self.fx.live_weather_fx {
            match self.fx.live_weather {
                LiveWeatherKind::Rain | LiveWeatherKind::Storm | LiveWeatherKind::Snow if !precip_ok => {
                    LiveWeatherKind::None
                }
                other => other,
            }
        } else {
            LiveWeatherKind::None
        };
        if matches!(active_weather, LiveWeatherKind::Rain | LiveWeatherKind::Storm) {
            let want_drops = (if active_weather == LiveWeatherKind::Storm { 95.0 } else { 60.0 } * crate::power::share()) as usize;
            if self.rain_drops.len() < want_drops {
                let spawn = (want_drops - self.rain_drops.len()).min(8);
                for _ in 0..spawn {
                    let m = active_monitors[rng.gen_range(0..active_monitors.len())];
                    let s = m.dpi_scale();
                    self.rain_drops.push(RainDrop {
                        x: m.full.0 as f32 + rng.gen_range(-40.0..m.full.2 as f32 + 40.0),
                        y: m.full.1 as f32 - rng.gen_range(10.0..80.0),
                        vx: if active_weather == LiveWeatherKind::Storm { -160.0 * s } else { -85.0 * s },
                        vy: rng.gen_range(520.0..760.0) * s,
                        len: rng.gen_range(14.0..26.0) * s,
                    });
                }
            }
            let mut new_splashes = Vec::new();
            for d in &mut self.rain_drops {
                let prev_y = d.y;
                d.x += d.vx * dt;
                d.y += d.vy * dt;
                if !fs_rects.iter().any(|&r| point_in_rect(d.x, d.y, r)) {
                    for l in &surfaces.ledges {
                        let top = l.rect.1 as f32;
                        if prev_y <= top + 2.0 && d.y >= top - 2.0
                            && l.visible_spans.iter().any(|&(sa, sb)| d.x >= sa as f32 && d.x <= sb as f32)
                        {
                            if self.rain_splashes.len() + new_splashes.len() < 40 {
                                new_splashes.push(RainSplash { x: d.x, y: top, age: 0.0, max_age: 0.36 });
                            }
                            d.y = 1.0e9;
                            break;
                        }
                    }
                }
            }
            self.rain_splashes.extend(new_splashes);
            self.rain_drops.retain(|d| {
                !fs_rects.iter().any(|&r| point_in_rect(d.x, d.y, r))
                    && active_monitors.iter().any(|m| d.y <= (m.full.1 + m.full.3) as f32 + 40.0)
            });
            if active_weather == LiveWeatherKind::Storm && !self.fx.reduced_motion {
                self.lightning_cooldown -= dt;
                if self.lightning_cooldown <= 0.0 {
                    self.lightning_alpha = 0.14;
                    self.lightning_cooldown = rng.gen_range(12.0..24.0);
                }
            }
        } else {
            self.rain_drops.clear();
        }
        for sp in &mut self.rain_splashes {
            sp.age += dt;
        }
        self.rain_splashes.retain(|sp| sp.age < sp.max_age);
        self.lightning_alpha = (self.lightning_alpha - dt * 0.45).max(0.0);

        // Advance particles + segment-crossing ledge accumulation
        let dep_amount = snow.deposit_amount();
        let wind_decay = (-dt * 2.5).exp();
        for p in &mut self.particles {
            let flake = p.depth < 2;
            let speed = if flake { snow.speed / 100.0 } else { 1.0 };
            p.life += dt * speed;
            let prev_y = p.y;
            if let Some((cx, cy, dvx, dvy)) = cursor_impulse.filter(|_| flake) {
                let dx = p.x - cx;
                let dy = p.y - cy;
                let d2 = dx * dx + dy * dy;
                let r = 160.0;
                if d2 < r * r && (dvx.abs() + dvy.abs()) > 80.0 {
                    let w = 1.0 - d2.sqrt() / r;
                    p.wind_vx = (p.wind_vx + dvx * w * 0.16).clamp(-240.0, 240.0);
                    p.wind_vy = (p.wind_vy + dvy * w * 0.10).clamp(-180.0, 180.0);
                }
            }
            p.wind_vx *= wind_decay;
            p.wind_vy *= wind_decay;
            if p.depth == 2 && theme != ActiveTheme::StarryNight {
                p.vy += 320.0 * dt;
            } else if matches!(
                theme,
                ActiveTheme::Spring | ActiveTheme::Autumn | ActiveTheme::Winter
            ) {
                p.vx += ((self.light_phase * 0.9 + p.y * 0.014).sin()) * 24.0 * dt;
            } else if theme == ActiveTheme::Summer && p.depth == 1 {
                p.vx += ((self.light_phase * 1.4 + p.rot).cos()) * 18.0 * dt;
            }
            let wind = if flake {
                snow.wind * (1.0 + 0.25 * (self.light_phase * 1.8 + p.y * 0.003).sin())
            } else { 0.0 };
            p.x += (p.vx + wind + p.wind_vx) * dt;
            p.y += (p.vy * speed + p.wind_vy) * dt;
            p.rot += p.vrot * dt;

            if ledges_enabled
                && p.depth == 1
                && p.vy > 0.0
                && !fs_rects.iter().any(|&r| point_in_rect(p.x, p.y, r))
            {
                for l in &mut surfaces.ledges {
                    let top = l.rect.1 as f32;
                    // Segment crossing check so fast flakes reliably land on both windows & taskbars!
                    if prev_y <= top + 2.0 && p.y >= top - 2.0 {
                        let visible = l
                            .visible_spans
                            .iter()
                            .any(|&(sa, sb)| p.x >= sa as f32 && p.x <= sb as f32);
                        if visible {
                            // Winter bank growth runs on its own clock above.
                            if !winter {
                                l.deposit(p.x, dep_amount);
                            }
                            p.life = p.max_life;
                            break;
                        }
                    }
                }
            }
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
                p.x >= m.full.0 as f32 - 90.0
                    && p.x <= (m.full.0 + m.full.2) as f32 + 90.0
                    && p.y >= m.full.1 as f32 - 90.0
                    && p.y <= (m.full.1 + m.full.3) as f32 + 70.0
            })
        });

        // Render overlays every frame (~60 FPS, ~20 in eco mode) (ONLY non-fullscreen monitors, reusing persistent Pixmaps!)
        if !self.force_render && now.duration_since(self.last_render) < crate::power::snow_gap() {
            return;
        }
        self.force_render = false;
        self.last_render = now;

        let hour = chrono::Local::now().hour();
        let draw_lights = lights_enabled && lights_active_for_hour(self.fx.day_night_lights, hour);
        let show_sunbeams = self.fx.live_weather_fx
            && self.fx.live_weather == LiveWeatherKind::Sunny
            && (7..=18).contains(&hour);
        let frame_weather = if self.fx.live_weather_fx { active_weather } else { LiveWeatherKind::None };
        for (idx, ov) in self.windows.iter_mut().enumerate() {
            if fullscreen_monitors.contains(&idx) {
                ov.win.hide();
                continue;
            }
            let frame = Frame {
                mon: ov.mon,
                theme,
                snow,
                ledges_enabled,
                lights_enabled: draw_lights,
                particles_enabled,
                ledges: surfaces.ledges.clone(),
                particles: self.particles.clone(),
                rockets: self.rockets.clone(),
                fireworks: self.fireworks.clone(),
                patrol: self.patrol.clone(),
                paw_prints: self.paw_prints.clone(),
                rain_drops: self.rain_drops.clone(),
                rain_splashes: self.rain_splashes.clone(),
                lightning_alpha: self.lightning_alpha,
                live_weather: frame_weather,
                show_sunbeams,
                phase: self.light_phase,
            };
            // ponytail: drop the frame if the worker is still drawing the last one (keeps main loop at 60 FPS).
            match ov.tx.try_send(frame) {
                Ok(()) | Err(TrySendError::Full(_)) => {}
                Err(TrySendError::Disconnected(_)) => {}
            }
        }
    }
}

/// A ledge is "too full" when its average snow height passes PLOW_FILL.
pub const PLOW_FILL: f32 = 0.7;

fn visible_fill(l: &WindowLedge) -> f32 {
    let mut total = 0.0;
    let mut count = 0;
    for (i, &height) in l.heightfield.iter().enumerate() {
        let x = l.rect.0 + i as i32 * BIN_PX + BIN_PX / 2;
        if l.visible_spans.iter().any(|&(a, b)| a <= x && x < b) {
            total += height;
            count += 1;
        }
    }
    total / count.max(1) as f32
}

fn needs_plow(ledges: &[WindowLedge], threshold: f32) -> bool {
    ledges.iter().any(|l| visible_fill(l) >= threshold)
}

fn point_in_rect(x: f32, y: f32, r: (i32, i32, i32, i32)) -> bool {
    x >= r.0 as f32 && x < (r.0 + r.2) as f32 && y >= r.1 as f32 && y < (r.1 + r.3) as f32
}

/// Deterministic fast hash in `[0.0, 1.0)` for flicker-free per-bin organic details.
fn hash01(seed: i32) -> f32 {
    let mut x = (seed as u32).wrapping_mul(0x9E3779B9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x85EBCA6B);
    x ^= x >> 13;
    (x & 0xFFFF) as f32 / 65535.0
}

fn spawn_particle(theme: ActiveTheme, mon: &MonitorRect, rng: &mut impl Rng) -> Particle {
    let (mx, my, mw, mh) = mon.full;
    let s = mon.dpi_scale();
    let x = mx as f32 + rng.gen_range(0.0..mw.max(100) as f32);
    let depth = if rng.gen::<f32>() < 0.28 { 0 } else { 1 };
    let hue = rng.gen_range(0..4);
    match theme {
        ActiveTheme::Winter => Particle {
            x,
            y: my as f32 - rng.gen_range(4.0..42.0),
            vx: rng.gen_range(-20.0..20.0) * s,
            vy: if depth == 0 {
                rng.gen_range(28.0..52.0) * s
            } else {
                rng.gen_range(48.0..98.0) * s
            },
            size: if depth == 0 {
                rng.gen_range(6.2..13.5)
            } else {
                rng.gen_range(3.8..7.4)
            },
            rot: rng.gen_range(0.0..360.0),
            vrot: rng.gen_range(-42.0..42.0),
            depth,
            life: 0.0,
            max_life: 20.0,
            hue,
            wind_vx: 0.0,
            wind_vy: 0.0,
        },
        ActiveTheme::Spring => {
            // 18% fluttering colorful butterflies (hue = 3), 82% tumbling 5-petal sakura blossoms & pollen
            let is_butterfly = depth == 1 && rng.gen::<f32>() < 0.16;
            Particle {
                x: if is_butterfly {
                    mx as f32 - 16.0
                } else {
                    x
                },
                y: if is_butterfly {
                    my as f32 + rng.gen_range(60.0..(mh.max(160) as f32 * 0.72))
                } else {
                    my as f32 - rng.gen_range(4.0..32.0)
                },
                vx: if is_butterfly {
                    rng.gen_range(58.0..108.0) * s
                } else {
                    rng.gen_range(12.0..46.0) * s
                },
                vy: if is_butterfly {
                    rng.gen_range(-16.0..18.0) * s
                } else {
                    rng.gen_range(36.0..74.0) * s
                },
                size: if is_butterfly {
                    rng.gen_range(6.5..9.5)
                } else if depth == 0 {
                    rng.gen_range(6.5..12.0)
                } else {
                    rng.gen_range(5.0..8.6)
                },
                rot: rng.gen_range(0.0..360.0),
                vrot: if is_butterfly {
                    rng.gen_range(8.0..13.0)
                } else {
                    rng.gen_range(-85.0..85.0)
                },
                depth,
                life: 0.0,
                max_life: 18.0,
                hue: if is_butterfly { 3 } else { rng.gen_range(0..3) },
                wind_vx: 0.0,
                wind_vy: 0.0,
            }
        }
        ActiveTheme::Summer => Particle {
            x,
            y: (my + mh) as f32 - rng.gen_range(20.0..mh.max(100) as f32 * 0.72),
            vx: rng.gen_range(-20.0..20.0) * s,
            vy: rng.gen_range(-34.0..-10.0) * s,
            size: if depth == 0 {
                rng.gen_range(8.0..16.0)
            } else {
                rng.gen_range(2.4..4.2)
            },
            rot: rng.gen_range(0.0..TAU),
            vrot: rng.gen_range(2.0..4.8),
            depth,
            life: 0.0,
            max_life: rng.gen_range(5.5..9.5),
            hue,
            wind_vx: 0.0,
            wind_vy: 0.0,
        },
        ActiveTheme::Autumn => Particle {
            x,
            y: my as f32 - rng.gen_range(4.0..30.0),
            vx: rng.gen_range(18.0..58.0) * s,
            vy: rng.gen_range(44.0..86.0) * s,
            size: if depth == 0 {
                rng.gen_range(7.0..13.0)
            } else {
                rng.gen_range(6.4..10.4)
            },
            rot: rng.gen_range(0.0..360.0),
            vrot: rng.gen_range(-115.0..115.0),
            depth,
            life: 0.0,
            max_life: 17.0,
            hue,
            wind_vx: 0.0,
            wind_vy: 0.0,
        },
        ActiveTheme::Halloween => {
            let is_bat = hue == 0 && depth == 1;
            Particle {
                x: if is_bat { mx as f32 - 22.0 } else { x },
                y: if is_bat {
                    my as f32 + rng.gen_range(40.0..mh.max(120) as f32 * 0.52)
                } else {
                    (my + mh) as f32 - 14.0
                },
                vx: if is_bat {
                    rng.gen_range(78.0..145.0) * s
                } else {
                    rng.gen_range(-18.0..18.0) * s
                },
                vy: if is_bat {
                    rng.gen_range(-16.0..18.0) * s
                } else {
                    rng.gen_range(-62.0..-24.0) * s
                },
                size: if is_bat {
                    rng.gen_range(7.5..11.5)
                } else {
                    rng.gen_range(3.6..7.8)
                },
                rot: rng.gen_range(0.0..TAU),
                vrot: 4.0,
                depth,
                life: 0.0,
                max_life: rng.gen_range(6.5..12.0),
                hue,
                wind_vx: 0.0,
                wind_vy: 0.0,
            }
        }
        ActiveTheme::NewYear => Particle {
            x,
            y: my as f32 - rng.gen_range(4.0..30.0),
            vx: rng.gen_range(-26.0..26.0) * s,
            vy: rng.gen_range(52.0..98.0) * s,
            size: rng.gen_range(3.8..7.0),
            rot: rng.gen_range(0.0..360.0),
            vrot: rng.gen_range(-170.0..170.0),
            depth: 1,
            life: 0.0,
            max_life: 15.0,
            hue,
            wind_vx: 0.0,
            wind_vy: 0.0,
        },
        ActiveTheme::StarryNight => {
            let shooting = rng.gen::<f32>() < 0.055;
            Particle {
                x,
                y: my as f32 + rng.gen_range(12.0..mh.max(120) as f32 * 0.72),
                vx: if shooting {
                    rng.gen_range(380.0..580.0) * s
                } else {
                    0.0
                },
                vy: if shooting {
                    rng.gen_range(150.0..260.0) * s
                } else {
                    0.0
                },
                size: if shooting {
                    4.6
                } else {
                    rng.gen_range(2.6..6.2)
                },
                rot: if shooting { 1.0 } else { 0.0 },
                vrot: rng.gen_range(1.6..3.8),
                depth: if shooting { 2 } else { 0 },
                life: 0.0,
                max_life: if shooting {
                    1.15
                } else {
                    rng.gen_range(3.5..8.0)
                },
                hue,
                wind_vx: 0.0,
                wind_vy: 0.0,
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
/// Returns false only when the GPU path failed.
fn render_monitor_overlay(
    pm_slot: &mut Option<Pixmap>,
    gpu: &mut Option<crate::gfx::d2d::GpuTarget>,
    presenter: &mut Presenter,
    f: &Frame,
) -> bool {
    let (mx, my, mw, mh) = f.mon.full;
    if mw <= 0 || mh <= 0 {
        return true;
    }
    // GPU path (#17): Direct2D draws into a DirectComposition swapchain; nothing is copied back.
    if let Some(g) = gpu.as_mut() {
        if presenter.present_gpu(g, mw, mh, mx, my, |c| draw_scene(c, f)) {
            return true;
        }
        *gpu = None;
        return false;
    }
    let need_alloc = pm_slot
        .as_ref()
        .map(|p| p.width() != mw as u32 || p.height() != mh as u32)
        .unwrap_or(true);
    if need_alloc {
        *pm_slot = Pixmap::new(mw as u32, mh as u32);
    }
    let Some(pm) = pm_slot.as_mut() else {
        return true;
    };
    pm.data_mut().fill(0);
    draw_scene(&mut Canvas::new(pm), f);
    presenter.present(pm, mx, my, 1.0);
    true
}

fn draw_scene(c: &mut Canvas, f: &Frame) {
    let Frame {
        mon,
        theme,
        snow,
        ledges_enabled,
        lights_enabled,
        particles_enabled,
        ref ledges,
        ref particles,
        ref rockets,
        ref fireworks,
        ref patrol,
        ref paw_prints,
        ref rain_drops,
        ref rain_splashes,
        lightning_alpha,
        live_weather,
        show_sunbeams,
        phase,
    } = *f;
    let patrol = patrol.as_ref();
    let (mx, my, mw, mh) = mon.full;
    let _ = (mw, mh);
    let s = mon.dpi_scale();
    let ox = mx as f32;
    let oy = my as f32;
    let mwf = mw as f32;
    let mhf = mh as f32;

    // 1. Layer 1: Window-top string lights / seasonal garlands (clamped inside monitor!)
    if lights_enabled {
        let min_span_w = 120.0 * s;
        for ledge in ledges {
            if ledge.is_taskbar {
                continue;
            }
            let raw_y = ledge.rect.1 as f32 - oy;
            if raw_y < -28.0 * s || raw_y > mhf + 16.0 * s {
                continue;
            }
            let ly = raw_y.clamp(0.0, (mhf - 14.0 * s).max(0.0));
            for &(sa, sb) in &ledge.visible_spans {
                let x0 = (sa as f32 - ox).clamp(0.0, mwf);
                let x1 = (sb as f32 - ox).clamp(0.0, mwf);
                if x1 - x0 < min_span_w {
                    continue;
                }
                draw_string_lights(c, theme, x0, x1, ly, s, phase, ledge.hwnd);
            }
        }
    }

    // 2. Layer 2: Heightfield ledges (snowbanks / grass+flowers / beach+waves / autumn leaves / mist / confetti / aurora)
    if ledges_enabled {
        for ledge in ledges {
            let ly = ledge.rect.1 as f32 - oy;
            if ly < -36.0 * s || ly > mhf + 32.0 * s {
                continue;
            }
            draw_heightfield_ledge(c, theme, ledge, ox, oy, mwf, mhf, s, phase, snow);
        }
    }

    // 3. Layer 3: Patrol Clearer (Snowplow, Crab, Hedgehog, Ghost, Butterfly, Drone, Comet)
    if let Some(pat) = patrol {
        let px = pat.x - ox;
        let py = pat.y - oy;
        if px >= -80.0 * s && px <= mwf + 80.0 * s && py >= -60.0 * s && py <= mhf + 60.0 * s {
            draw_patrol_clearer(c, theme, px, py, pat.dir, s, phase);
        }
    }

    // 4. Layer 4: Multi-depth ambient particles + ascending rockets + multi-ring fireworks
    for rk in rockets {
        let rx = rk.x - ox;
        let ry = rk.y - oy;
        if rx < -40.0 * s || rx > mwf + 40.0 * s || ry < -40.0 * s || ry > mhf + 40.0 * s {
            continue;
        }
        draw_firework_rocket(c, rk, ox, oy, s);
    }

    for fw in fireworks {
        let fx = fw.x - ox;
        let fy = fw.y - oy;
        if fx < -160.0 * s || fx > mwf + 160.0 * s || fy < -160.0 * s || fy > mhf + 160.0 * s {
            continue;
        }
        draw_firework_burst(c, fw, fx, fy, s);
    }

    for p in particles {
        if !particles_enabled && p.depth < 2 {
            continue;
        }
        let px = p.x - ox;
        let py = p.y - oy;
        if px < -36.0 * s || px > mwf + 36.0 * s || py < -36.0 * s || py > mhf + 36.0 * s {
            continue;
        }
        let scale = if p.depth < 2 { s * snow.size / 100.0 } else { s };
        draw_particle(c, theme, p, px, py, scale, phase);
    }

    // 5. Layer 5: Fading pet paw prints stamped along snowbanks / ledges
    for pp in paw_prints {
        let px = pp.x - ox;
        let py = pp.y - oy;
        if px < -24.0 * s || px > mwf + 24.0 * s || py < -24.0 * s || py > mhf + 24.0 * s {
            continue;
        }
        let alpha = ((1.0 - pp.age / pp.max_age).clamp(0.0, 1.0) * 185.0) as u8;
        let col = match pp.theme {
            ActiveTheme::Winter | ActiveTheme::StarryNight => Color::from_rgba8(140, 175, 220, alpha),
            ActiveTheme::Summer => Color::from_rgba8(190, 152, 102, alpha),
            ActiveTheme::Autumn => Color::from_rgba8(140, 82, 42, alpha),
            _ => Color::from_rgba8(215, 160, 185, alpha),
        };
        let b = Brush::Solid(col);
        c.draw_ellipse_center(px, py - 2.0 * s, 3.8 * s, 2.6 * s, Some(&b), None);
        let dir = if pp.facing_right { 1.0 } else { -1.0 };
        for (dx, dy) in [(3.2, -5.8), (0.2, -6.8), (-2.6, -5.6)] {
            c.draw_ellipse_center(px + dx * dir * s, py + dy * s, 1.5 * s, 1.5 * s, Some(&b), None);
        }
    }

    // 6. Layer 6: Live weather desktop FX (sunbeams, rain, splashes, soft storm glow)
    if show_sunbeams {
        let beam_col = Color::from_rgba8(255, 236, 170, 22);
        let b = Brush::Solid(beam_col);
        for i in 0..3 {
            let x0 = mwf * (0.62 + i as f32 * 0.12);
            let w = (48.0 + i as f32 * 18.0) * s;
            let mut p = CurvePath::new();
            p.move_to(x0, 0.0);
            p.line_to(x0 + w, 0.0);
            p.line_to(x0 + w - 220.0 * s, mhf * 0.65);
            p.line_to(x0 - 220.0 * s, mhf * 0.65);
            p.close();
            c.draw_path(&p, Some(&b), None);
        }
    }
    if matches!(live_weather, LiveWeatherKind::Rain | LiveWeatherKind::Storm) {
        let drop_pen = Pen::round(Color::from_rgba8(186, 220, 255, 130), 1.3 * s);
        for d in rain_drops {
            let dx = d.x - ox;
            let dy = d.y - oy;
            if dx < -40.0 * s || dx > mwf + 40.0 * s || dy < -40.0 * s || dy > mhf + 40.0 * s {
                continue;
            }
            let norm = (d.vx * d.vx + d.vy * d.vy).sqrt().max(1.0);
            let ex = dx - d.vx / norm * d.len;
            let ey = dy - d.vy / norm * d.len;
            c.draw_line(dx, dy, ex, ey, drop_pen.clone());
        }
        for sp in rain_splashes {
            let sx = sp.x - ox;
            let sy = sp.y - oy;
            if sx < -20.0 * s || sx > mwf + 20.0 * s || sy < -20.0 * s || sy > mhf + 20.0 * s {
                continue;
            }
            let t = (sp.age / sp.max_age).clamp(0.0, 1.0);
            let pen = Pen::round(Color::from_rgba8(210, 232, 255, ((1.0 - t) * 150.0) as u8), 1.1 * s);
            c.draw_ellipse_center(sx, sy, (2.0 + t * 9.0) * s, (1.0 + t * 2.5) * s, None, Some(pen));
        }
        if lightning_alpha > 0.005 {
            let a = (lightning_alpha.clamp(0.0, 0.16) * 255.0) as u8;
            c.draw_rect(RectF::new(0.0, 0.0, mwf, mhf * 0.35), Some(&Brush::Solid(Color::from_rgba8(230, 240, 255, a))), None);
        }
    }
    if live_weather == LiveWeatherKind::Snow && theme != ActiveTheme::Winter {
        let flake_b = Brush::Solid(Color::from_rgba8(245, 250, 255, 195));
        for i in 0..28i32 {
            let fx_base = hash01(i * 37 + 11);
            let fy_off = hash01(i * 91 + 7);
            let spd = 0.06 + hash01(i * 53 + 3) * 0.08;
            let x = ((fx_base + (phase * 0.08 + i as f32).sin() * 0.025).rem_euclid(1.0)) * mwf;
            let y = ((fy_off + phase * spd).rem_euclid(1.0)) * mhf;
            let r = (2.0 + hash01(i * 19 + 5) * 2.2) * s;
            c.draw_ellipse_center(x, y, r, r, Some(&flake_b), None);
        }
    }

}

#[allow(clippy::too_many_arguments)]
fn draw_string_lights(
    c: &mut Canvas,
    theme: ActiveTheme,
    x0: f32,
    x1: f32,
    y: f32,
    s: f32,
    phase: f32,
    hwnd: isize,
) {
    let span_w = x1 - x0;
    let spacing = 42.0 * s;
    let count = (span_w / spacing).floor().max(1.0) as i32;
    let step = span_w / count as f32;
    let top_y = y + 1.5 * s;
    let sag_y = y + 10.5 * s;

    // Halloween corner cobwebs on window span edges!
    if theme == ActiveTheme::Halloween && span_w >= 140.0 * s {
        draw_corner_cobweb(c, x0, y, 1.0, 26.0 * s);
        draw_corner_cobweb(c, x1, y, -1.0, 26.0 * s);
    }

    // Draped catenary wire
    let wire_col = match theme {
        ActiveTheme::Spring => Color::from_rgba8(72, 134, 62, 215),
        ActiveTheme::Summer => Color::from_rgba8(236, 224, 198, 200),
        ActiveTheme::Autumn => Color::from_rgba8(112, 68, 36, 215),
        ActiveTheme::Halloween => Color::from_rgba8(44, 34, 58, 210),
        ActiveTheme::StarryNight => Color::from_rgba8(148, 178, 226, 175),
        _ => Color::from_rgba8(42, 48, 58, 205),
    };
    let mut wire = CurvePath::new();
    for i in 0..count {
        let sx = x0 + i as f32 * step;
        let ex = sx + step;
        let mx = (sx + ex) * 0.5;
        wire.move_to(sx, top_y);
        wire.quad_to(mx, sag_y, ex, top_y);
    }
    c.draw_path(&wire, None, Some(Pen::round(wire_col, 1.45 * s)));

    let seed_off = ((hwnd & 0xFF) as f32) * 0.13;

    match theme {
        ActiveTheme::Spring => {
            // Delicate green blossom vine with tiny leaves & 5-petal pastel sakura blossoms
            for i in 0..count {
                let bx = x0 + (i as f32 + 0.5) * step;
                let by = y + 6.2 * s;
                // Tiny vine leaves flanking the blossom
                let leaf_col = Color::from_rgba8(98, 168, 78, 225);
                c.draw_ellipse_center(bx - 6.0 * s, by - 1.5 * s, 3.6 * s, 1.8 * s, Some(&Brush::Solid(leaf_col)), None);
                c.draw_ellipse_center(bx + 6.0 * s, by - 1.5 * s, 3.6 * s, 1.8 * s, Some(&Brush::Solid(leaf_col)), None);
                let fill = if i % 2 == 0 {
                    Color::from_rgba8(255, 186, 216, 245)
                } else {
                    Color::from_rgba8(255, 228, 240, 245)
                };
                draw_mini_flower(c, bx, by + 1.8 * s, 4.8 * s, fill, Color::from_rgba8(255, 222, 118, 245));
            }
        }
        ActiveTheme::Summer => {
            // Colorful beach pennant bunting alternating with warm glowing summer lanterns!
            let flag_cols = [
                Color::from_rgba8(255, 108, 102, 238),
                Color::from_rgba8(64, 208, 228, 238),
                Color::from_rgba8(255, 212, 74, 238),
                Color::from_rgba8(116, 226, 164, 238),
            ];
            for i in 0..count {
                let sx = x0 + i as f32 * step;
                let bx = sx + step * 0.5;
                let by = y + 6.0 * s;
                if i % 3 == 1 {
                    // Warm glowing summer paper lantern
                    let glow = 0.78 + 0.22 * (phase * 1.1 + i as f32 * 0.8 + seed_off).sin();
                    let r_halo = 11.0 * s;
                    c.draw_ellipse_center(
                        bx,
                        by + 3.5 * s,
                        r_halo,
                        r_halo,
                        Some(&Brush::Radial {
                            cx: bx,
                            cy: by + 3.5 * s,
                            r: r_halo,
                            stops: vec![
                                (0.0, Color::from_rgba8(255, 214, 96, (95.0 * glow) as u8)),
                                (1.0, Color::from_rgba8(255, 188, 64, 0)),
                            ],
                        }),
                        None,
                    );
                    c.draw_ellipse_center(
                        bx,
                        by + 3.5 * s,
                        4.8 * s,
                        5.2 * s,
                        Some(&Brush::Solid(Color::from_rgba8(255, 216, 106, 248))),
                        Some(Pen::round(Color::from_rgba8(224, 146, 48, 200), 0.8 * s)),
                    );
                } else {
                    // Triangular festive beach pennant
                    let fcol = flag_cols[(i as usize) % flag_cols.len()];
                    let hw = (step * 0.26).min(11.0 * s);
                    c.draw_polygon(
                        &[
                            (bx - hw, by - 1.5 * s),
                            (bx + hw, by - 1.5 * s),
                            (bx, by + 10.5 * s),
                        ],
                        Some(&Brush::Solid(fcol)),
                        Some(Pen::round(Color::from_rgba8(255, 252, 244, 160), 0.7 * s)),
                    );
                }
            }
        }
        ActiveTheme::Autumn => {
            // Warm amber paper lanterns + tiny crimson berries & gold autumn leaves
            for i in 0..count {
                let bx = x0 + (i as f32 + 0.5) * step;
                let by = y + 6.5 * s;
                let glow = 0.75 + 0.25 * (phase * 1.05 + i as f32 * 0.9 + seed_off).sin();
                if i % 2 == 0 {
                    let r_halo = 12.0 * s;
                    c.draw_ellipse_center(
                        bx,
                        by + 2.5 * s,
                        r_halo,
                        r_halo,
                        Some(&Brush::Radial {
                            cx: bx,
                            cy: by + 2.5 * s,
                            r: r_halo,
                            stops: vec![
                                (0.0, Color::from_rgba8(255, 182, 72, (112.0 * glow) as u8)),
                                (1.0, Color::from_rgba8(255, 134, 34, 0)),
                            ],
                        }),
                        None,
                    );
                    c.draw_rounded_rect(
                        RectF::new(bx - 3.6 * s, by - 1.2 * s, 7.2 * s, 8.2 * s),
                        3.0 * s,
                        3.0 * s,
                        Some(&Brush::Solid(Color::from_rgba8(255, 188, 76, 250))),
                        Some(Pen::round(Color::from_rgba8(186, 86, 26, 210), 0.85 * s)),
                    );
                } else {
                    // Crimson berry cluster + tiny golden leaf
                    let berry = Brush::Solid(Color::from_rgba8(208, 46, 46, 245));
                    c.draw_ellipse_center(bx - 2.2 * s, by + 1.5 * s, 2.2 * s, 2.2 * s, Some(&berry), None);
                    c.draw_ellipse_center(bx + 2.2 * s, by + 1.5 * s, 2.2 * s, 2.2 * s, Some(&berry), None);
                    c.draw_ellipse_center(bx, by + 4.0 * s, 2.3 * s, 2.3 * s, Some(&berry), None);
                }
            }
        }
        ActiveTheme::Halloween => {
            // Flickering orange mini-pumpkin lanterns & spooky violet bulbs
            for i in 0..count {
                let bx = x0 + (i as f32 + 0.5) * step;
                let by = y + 7.2 * s;
                let flicker = 0.68 + 0.32 * (phase * 1.9 + i as f32 * 1.3 + seed_off).sin();
                let is_pumpkin = i % 2 == 0;
                let (r, g, b) = if is_pumpkin { (255, 140, 28) } else { (186, 98, 255) };
                let r_halo = 11.5 * s;
                c.draw_ellipse_center(
                    bx,
                    by,
                    r_halo,
                    r_halo,
                    Some(&Brush::Radial {
                        cx: bx,
                        cy: by,
                        r: r_halo,
                        stops: vec![
                            (0.0, Color::from_rgba8(r, g, b, (118.0 * flicker) as u8)),
                            (1.0, Color::from_rgba8(r, g, b, 0)),
                        ],
                    }),
                    None,
                );
                // Socket
                c.draw_rect(
                    RectF::new(bx - 1.8 * s, by - 5.2 * s, 3.6 * s, 2.4 * s),
                    Some(&Brush::Solid(Color::from_rgba8(32, 26, 42, 235))),
                    None,
                );
                if is_pumpkin {
                    c.draw_ellipse_center(
                        bx,
                        by + 0.5 * s,
                        4.8 * s,
                        3.8 * s,
                        Some(&Brush::Solid(Color::from_rgba8(255, 138, 28, 252))),
                        Some(Pen::round(Color::from_rgba8(152, 62, 12, 200), 0.7 * s)),
                    );
                    // Tiny glowing eyes
                    let ey = Brush::Solid(Color::from_rgba8(255, 240, 140, 250));
                    c.draw_ellipse_center(bx - 1.6 * s, by, 0.9 * s, 0.9 * s, Some(&ey), None);
                    c.draw_ellipse_center(bx + 1.6 * s, by, 0.9 * s, 0.9 * s, Some(&ey), None);
                } else {
                    c.draw_ellipse_center(
                        bx,
                        by + 0.8 * s,
                        3.4 * s,
                        4.5 * s,
                        Some(&Brush::Solid(Color::from_rgba8(198, 124, 255, (235.0 * flicker).min(255.0) as u8))),
                        None,
                    );
                }
            }
        }
        ActiveTheme::StarryNight => {
            // Delicate starlight garlands with glowing 4-point stars
            for i in 0..count {
                let bx = x0 + (i as f32 + 0.5) * step;
                let by = y + 7.5 * s;
                let tw = 0.65 + 0.35 * (phase * 1.4 + i as f32 * 1.1 + seed_off).sin();
                let (r, g, b) = if i % 2 == 0 { (255, 240, 162) } else { (186, 228, 255) };
                let r_halo = 10.5 * s;
                c.draw_ellipse_center(
                    bx,
                    by,
                    r_halo,
                    r_halo,
                    Some(&Brush::Radial {
                        cx: bx,
                        cy: by,
                        r: r_halo,
                        stops: vec![
                            (0.0, Color::from_rgba8(r, g, b, (105.0 * tw) as u8)),
                            (1.0, Color::from_rgba8(r, g, b, 0)),
                        ],
                    }),
                    None,
                );
                draw_four_point_star(
                    c,
                    bx,
                    by,
                    4.8 * s,
                    Color::from_rgba8(r, g, b, (215.0 + 40.0 * tw).min(255.0) as u8),
                );
            }
        }
        ActiveTheme::Winter | ActiveTheme::NewYear => {
            // Crisp warm glowing fairy string lights with tiny dark sockets, radial halos & teardrop bulbs
            let palette: &[(u8, u8, u8)] = if theme == ActiveTheme::Winter {
                &[
                    (255, 218, 108), // warm fairy gold
                    (126, 210, 255), // winter sky blue
                    (255, 118, 134), // festive berry red
                    (146, 240, 168), // evergreen mint
                ]
            } else {
                &[
                    (255, 224, 104), // champagne gold
                    (255, 138, 204), // rose fizz
                    (124, 228, 255), // diamond cyan
                    (255, 244, 198), // warm ivory
                ]
            };

            for i in 0..count {
                let bx = x0 + (i as f32 + 0.5) * step;
                let by = y + 7.2 * s;
                let (r, g, b) = palette[(i as usize) % palette.len()];
                let glow = 0.72 + 0.28 * (phase * 1.15 + i as f32 * 0.85 + seed_off).sin();

                // Soft warm radial halo
                let r_halo = 11.5 * s;
                c.draw_ellipse_center(
                    bx,
                    by + 1.0 * s,
                    r_halo,
                    r_halo,
                    Some(&Brush::Radial {
                        cx: bx,
                        cy: by + 1.0 * s,
                        r: r_halo,
                        stops: vec![
                            (0.0, Color::from_rgba8(r, g, b, (118.0 * glow) as u8)),
                            (0.5, Color::from_rgba8(r, g, b, (46.0 * glow) as u8)),
                            (1.0, Color::from_rgba8(r, g, b, 0)),
                        ],
                    }),
                    None,
                );
                // Tiny dark bulb socket neatly attached to catenary wire
                c.draw_rounded_rect(
                    RectF::new(bx - 1.9 * s, by - 4.4 * s, 3.8 * s, 2.7 * s),
                    0.8 * s,
                    0.8 * s,
                    Some(&Brush::Solid(Color::from_rgba8(34, 40, 48, 240))),
                    None,
                );
                // Teardrop glass bulb
                let mut bulb = CurvePath::new();
                bulb.move_to(bx - 1.8 * s, by - 1.8 * s);
                bulb.quad_to(bx - 4.2 * s, by + 2.4 * s, bx, by + 5.2 * s);
                bulb.quad_to(bx + 4.2 * s, by + 2.4 * s, bx + 1.8 * s, by - 1.8 * s);
                bulb.close();
                c.draw_path(
                    &bulb,
                    Some(&Brush::Solid(Color::from_rgba8(
                        r,
                        g,
                        b,
                        (215.0 + 40.0 * glow).min(255.0) as u8,
                    ))),
                    None,
                );
                // Bright inner filament highlight
                c.draw_ellipse_center(
                    bx - 0.8 * s,
                    by + 0.6 * s,
                    1.1 * s,
                    1.6 * s,
                    Some(&Brush::Solid(Color::from_rgba8(255, 255, 252, (210.0 * glow) as u8))),
                    None,
                );
            }
        }
    }
}

fn draw_corner_cobweb(c: &mut Canvas, cx: f32, cy: f32, dir_x: f32, rad: f32) {
    let pen = Pen::round(Color::from_rgba8(226, 224, 248, 125), 0.9);
    let mut web = CurvePath::new();
    for k in 0..5 {
        let ang = (k as f32 / 4.0) * (PI * 0.5);
        web.move_to(cx, cy);
        web.line_to(cx + dir_x * ang.cos() * rad, cy + ang.sin() * rad);
    }
    for ring in [0.35_f32, 0.65, 0.92] {
        let r = rad * ring;
        for k in 0..4 {
            let a0 = (k as f32 / 4.0) * (PI * 0.5);
            let a1 = ((k + 1) as f32 / 4.0) * (PI * 0.5);
            let x0 = cx + dir_x * a0.cos() * r;
            let y0 = cy + a0.sin() * r;
            let x1 = cx + dir_x * a1.cos() * r;
            let y1 = cy + a1.sin() * r;
            let mx = (x0 + x1) * 0.5 - dir_x * (r * 0.08);
            let my = (y0 + y1) * 0.5 - (r * 0.08);
            web.move_to(x0, y0);
            web.quad_to(mx, my, x1, y1);
        }
    }
    c.draw_path(&web, None, Some(pen));
}

#[allow(clippy::too_many_arguments)]
fn draw_heightfield_ledge(
    c: &mut Canvas,
    theme: ActiveTheme,
    ledge: &WindowLedge,
    ox: f32,
    oy: f32,
    mwf: f32,
    _mhf: f32,
    s: f32,
    phase: f32,
    snow: SnowProfile,
) {
    let base_y = ledge.rect.1 as f32 - oy;
    let max_h = match theme {
        ActiveTheme::Winter => snow.bank_height(ledge.is_taskbar) * s,
        ActiveTheme::Spring | ActiveTheme::Summer | ActiveTheme::Autumn => {
            if ledge.is_taskbar {
                20.0 * s
            } else {
                14.5 * s
            }
        }
        _ => {
            if ledge.is_taskbar {
                17.0 * s
            } else {
                12.5 * s
            }
        }
    };

    for &(sa, sb) in &ledge.visible_spans {
        let b0 = (((sa - ledge.rect.0) / BIN_PX).max(0)) as usize;
        let b1 = (((sb - ledge.rect.0) / BIN_PX).min(ledge.heightfield.len() as i32)) as usize;
        if b1 <= b0 + 1 {
            continue;
        }
        let x_start = (ledge.rect.0 + (b0 as i32) * BIN_PX) as f32 - ox;
        let x_end = (ledge.rect.0 + (b1 as i32) * BIN_PX) as f32 - ox;
        if x_end < -8.0 || x_start > mwf + 8.0 {
            continue;
        }

        // Baseline organic visibility for ambient themes (Spring grass, Summer waves, Halloween mist, Starry aurora)
        // while still responding to snowplow clearing (cleared bins drop to 0!).
        let has_any = ledge.heightfield[b0..b1].iter().any(|&v| v > 0.03);
        if !has_any {
            continue;
        }

        // Build smooth Bezier crest contour
        let mut pts: Vec<(f32, f32)> = Vec::with_capacity((b1 - b0) + 2);
        pts.push((x_start, base_y + 1.5 * s));
        for b in b0..b1 {
            let bx = (ledge.rect.0 + (b as i32) * BIN_PX) as f32 - ox + BIN_PX as f32 * 0.5;
            let mut h_norm = ledge.heightfield[b];
            if h_norm > 0.02 {
                match theme {
                    ActiveTheme::Summer => {
                        // Gently undulating ocean wave modulation
                        let wave = 0.16 * (phase * 1.9 + bx * 0.032).sin();
                        h_norm = (h_norm + wave).clamp(0.05, 1.15);
                    }
                    ActiveTheme::Halloween => {
                        let drift = 0.18 * (phase * 1.2 + bx * 0.022).sin();
                        h_norm = (h_norm + drift).clamp(0.05, 1.15);
                    }
                    ActiveTheme::StarryNight => {
                        let shimmer = 0.15 * (phase * 1.4 + bx * 0.018).sin();
                        h_norm = (h_norm + shimmer).clamp(0.05, 1.15);
                    }
                    _ => {}
                }
            }
            pts.push((bx, base_y - h_norm * max_h));
        }
        pts.push((x_end, base_y + 1.5 * s));

        let mut fill_path = CurvePath::new();
        let mut rim_path = CurvePath::new();
        fill_path.move_to(x_start, base_y + 2.0 * s);
        fill_path.line_to(pts[0].0, pts[0].1);
        rim_path.move_to(pts[0].0, pts[0].1 + 0.6 * s);

        for i in 1..pts.len() - 1 {
            let (px, py) = pts[i];
            let (nx, ny) = pts[i + 1];
            let mx = (px + nx) * 0.5;
            let my = (py + ny) * 0.5;
            fill_path.quad_to(px, py, mx, my);
            rim_path.quad_to(px, py + 0.6 * s, mx, my + 0.6 * s);
        }
        if let Some(&(lx, ly)) = pts.last() {
            fill_path.line_to(lx, ly);
            rim_path.line_to(lx, ly + 0.6 * s);
        }
        fill_path.line_to(x_end, base_y + 2.0 * s);
        fill_path.close();

        match theme {
            ActiveTheme::Winter => {
                // Lush billowing white/ice-blue snowbanks + bright crest highlight + icicles + sparkles
                c.draw_path(
                    &fill_path,
                    Some(&Brush::Linear {
                        x0: 0.0,
                        y0: base_y - max_h,
                        x1: 0.0,
                        y1: base_y + 2.0 * s,
                        stops: vec![
                            (0.0, Color::from_rgba8(255, 255, 255, 252)),
                            (0.55, Color::from_rgba8(230, 244, 255, 246)),
                            (1.0, Color::from_rgba8(168, 206, 242, 242)),
                        ],
                    }),
                    None,
                );
                c.draw_path(
                    &rim_path,
                    None,
                    Some(Pen::round(Color::from_rgba8(255, 255, 255, 240), 1.7 * s)),
                );
                c.draw_line(
                    x_start + 2.0 * s,
                    base_y + 1.6 * s,
                    x_end - 2.0 * s,
                    base_y + 1.6 * s,
                    Pen::round(Color::from_rgba8(128, 178, 226, 155), 1.5 * s),
                );
                // Delicate translucent icicles hanging under window-top snowbanks & crest glints
                let step_bins = (5.0 * s).round().max(4.0) as usize;
                for b in (b0 + 1..b1.saturating_sub(1)).step_by(step_bins) {
                    let h = ledge.heightfield[b];
                    if h < 0.16 {
                        continue;
                    }
                    let bx = (ledge.rect.0 + (b as i32) * BIN_PX) as f32 - ox + BIN_PX as f32 * 0.5;
                    let r0 = hash01(ledge.hwnd as i32 ^ (b as i32 * 37));
                    if !ledge.is_taskbar && r0 > 0.35 {
                        let ic_len = (7.0 + r0 * 11.0) * s * h.min(1.0);
                        let ic_w = (2.2 + r0 * 1.6) * s;
                        c.draw_polygon(
                            &[
                                (bx - ic_w * 0.5, base_y + 1.2 * s),
                                (bx + ic_w * 0.5, base_y + 1.2 * s),
                                (bx, base_y + 1.2 * s + ic_len),
                            ],
                            Some(&Brush::Linear {
                                x0: bx,
                                y0: base_y,
                                x1: bx,
                                y1: base_y + ic_len,
                                stops: vec![
                                    (0.0, Color::from_rgba8(226, 246, 255, 210)),
                                    (1.0, Color::from_rgba8(168, 222, 255, 110)),
                                ],
                            }),
                            None,
                        );
                    }
                    // Subtle twinkling snow glint on crest
                    let tw = (phase * 2.1 + b as f32 * 1.7).sin();
                    if tw > 0.72 {
                        let gy = base_y - h * max_h * 0.72;
                        draw_four_point_star(
                            c,
                            bx,
                            gy,
                            3.0 * s * ((tw - 0.72) / 0.28),
                            Color::from_rgba8(255, 255, 255, 235),
                        );
                    }
                }
            }
            ActiveTheme::Spring => {
                // Lush mossy green grass strip + swaying pastel tulips, white daisies & pink cherry blossoms!
                c.draw_path(
                    &fill_path,
                    Some(&Brush::Linear {
                        x0: 0.0,
                        y0: base_y - max_h,
                        x1: 0.0,
                        y1: base_y + 2.0 * s,
                        stops: vec![
                            (0.0, Color::from_rgba8(136, 212, 92, 244)),
                            (0.55, Color::from_rgba8(92, 174, 72, 242)),
                            (1.0, Color::from_rgba8(58, 128, 52, 240)),
                        ],
                    }),
                    None,
                );
                c.draw_path(
                    &rim_path,
                    None,
                    Some(Pen::round(Color::from_rgba8(184, 242, 134, 195), 1.3 * s)),
                );
                let step_bins = (4.0 * s).round().max(4.0) as usize;
                for b in (b0 + 1..b1.saturating_sub(1)).step_by(step_bins) {
                    let h = ledge.heightfield[b];
                    if h < 0.14 {
                        continue;
                    }
                    let bx = (ledge.rect.0 + (b as i32) * BIN_PX) as f32 - ox + BIN_PX as f32 * 0.5;
                    let gy = base_y - h * max_h * 0.78;
                    let r0 = hash01((ledge.hwnd as i32) ^ (b as i32 * 53));
                    let sway = (phase * 1.7 + bx * 0.03).sin() * 2.2 * s;
                    let stem_h = (6.0 + r0 * 7.5) * s;
                    // Stem
                    c.draw_line(
                        bx,
                        gy + 2.0 * s,
                        bx + sway,
                        gy - stem_h,
                        Pen::round(Color::from_rgba8(68, 148, 56, 235), 1.3 * s),
                    );
                    let fx = bx + sway;
                    let fy = gy - stem_h;
                    if r0 < 0.36 {
                        // Pastel tulip cup
                        let tcol = if (b % 3) == 0 {
                            Color::from_rgba8(255, 126, 168, 250)
                        } else if (b % 3) == 1 {
                            Color::from_rgba8(255, 218, 96, 250)
                        } else {
                            Color::from_rgba8(198, 152, 255, 250)
                        };
                        c.draw_ellipse_center(fx, fy, 3.6 * s, 4.4 * s, Some(&Brush::Solid(tcol)), None);
                        c.draw_polygon(
                            &[
                                (fx - 3.6 * s, fy - 2.0 * s),
                                (fx - 1.5 * s, fy - 5.2 * s),
                                (fx, fy - 2.2 * s),
                                (fx + 1.5 * s, fy - 5.2 * s),
                                (fx + 3.6 * s, fy - 2.0 * s),
                            ],
                            Some(&Brush::Solid(tcol)),
                            None,
                        );
                    } else if r0 < 0.7 {
                        // White daisy with sunny center
                        draw_mini_flower(
                            c,
                            fx,
                            fy,
                            4.2 * s,
                            Color::from_rgba8(255, 252, 246, 248),
                            Color::from_rgba8(255, 208, 62, 255),
                        );
                    } else {
                        // Pink cherry blossom
                        draw_mini_flower(
                            c,
                            fx,
                            fy,
                            4.6 * s,
                            Color::from_rgba8(255, 186, 218, 248),
                            Color::from_rgba8(255, 234, 148, 255),
                        );
                    }
                }
            }
            ActiveTheme::Summer => {
                // Animated turquoise ocean waves + frothy white seafoam behind warm golden beach sand + coral shells & starfish!
                // 1) Rolling turquoise ocean wave ribbon behind the sand
                let mut wave_path = CurvePath::new();
                let mut foam_path = CurvePath::new();
                wave_path.move_to(x_start, base_y + 2.0 * s);
                for (idx, &(px, py)) in pts.iter().enumerate() {
                    let lift = (4.5 + 3.2 * (phase * 2.2 + px * 0.045).sin()) * s;
                    let wy = py - lift;
                    if idx == 0 {
                        wave_path.line_to(px, wy);
                        foam_path.move_to(px, wy);
                    } else {
                        wave_path.line_to(px, wy);
                        foam_path.line_to(px, wy);
                    }
                }
                wave_path.line_to(x_end, base_y + 2.0 * s);
                wave_path.close();
                c.draw_path(
                    &wave_path,
                    Some(&Brush::Linear {
                        x0: 0.0,
                        y0: base_y - max_h - 8.0 * s,
                        x1: 0.0,
                        y1: base_y + 2.0 * s,
                        stops: vec![
                            (0.0, Color::from_rgba8(72, 224, 238, 215)),
                            (0.6, Color::from_rgba8(28, 176, 212, 210)),
                            (1.0, Color::from_rgba8(18, 134, 182, 195)),
                        ],
                    }),
                    None,
                );
                // Frothy white seafoam crest
                c.draw_path(
                    &foam_path,
                    None,
                    Some(Pen::round(Color::from_rgba8(244, 254, 255, 220), 2.1 * s)),
                );

                // 2) Warm golden beach sand foreground mound
                c.draw_path(
                    &fill_path,
                    Some(&Brush::Linear {
                        x0: 0.0,
                        y0: base_y - max_h,
                        x1: 0.0,
                        y1: base_y + 2.0 * s,
                        stops: vec![
                            (0.0, Color::from_rgba8(255, 236, 174, 248)),
                            (0.58, Color::from_rgba8(242, 208, 128, 245)),
                            (1.0, Color::from_rgba8(214, 170, 92, 242)),
                        ],
                    }),
                    None,
                );
                c.draw_path(
                    &rim_path,
                    None,
                    Some(Pen::round(Color::from_rgba8(255, 248, 216, 195), 1.3 * s)),
                );

                // 3) Tiny pink shells & coral starfish resting on the golden sand
                let step_bins = (7.0 * s).round().max(6.0) as usize;
                for b in (b0 + 1..b1.saturating_sub(1)).step_by(step_bins) {
                    let h = ledge.heightfield[b];
                    if h < 0.16 {
                        continue;
                    }
                    let bx = (ledge.rect.0 + (b as i32) * BIN_PX) as f32 - ox + BIN_PX as f32 * 0.5;
                    let sy = base_y - h * max_h * 0.45;
                    let r0 = hash01((ledge.hwnd as i32) ^ (b as i32 * 71));
                    if r0 > 0.55 {
                        // Tiny coral starfish
                        draw_four_point_star(
                            c,
                            bx,
                            sy,
                            4.2 * s,
                            Color::from_rgba8(250, 108, 92, 245),
                        );
                    } else if r0 > 0.22 {
                        // Pastel pink seashell
                        c.draw_ellipse_center(
                            bx,
                            sy,
                            3.6 * s,
                            2.5 * s,
                            Some(&Brush::Solid(Color::from_rgba8(255, 206, 222, 245))),
                            Some(Pen::round(Color::from_rgba8(214, 134, 162, 180), 0.7 * s)),
                        );
                    }
                }
            }
            ActiveTheme::Autumn => {
                // Thick multi-toned autumn leaf drifts + cute red/white toadstool mushrooms & acorns!
                c.draw_path(
                    &fill_path,
                    Some(&Brush::Linear {
                        x0: 0.0,
                        y0: base_y - max_h,
                        x1: 0.0,
                        y1: base_y + 2.0 * s,
                        stops: vec![
                            (0.0, Color::from_rgba8(248, 162, 54, 246)),
                            (0.48, Color::from_rgba8(218, 92, 36, 244)),
                            (1.0, Color::from_rgba8(152, 52, 26, 240)),
                        ],
                    }),
                    None,
                );
                c.draw_path(
                    &rim_path,
                    None,
                    Some(Pen::round(Color::from_rgba8(255, 212, 118, 185), 1.4 * s)),
                );
                let step_bins = (5.0 * s).round().max(5.0) as usize;
                for b in (b0 + 1..b1.saturating_sub(1)).step_by(step_bins) {
                    let h = ledge.heightfield[b];
                    if h < 0.16 {
                        continue;
                    }
                    let bx = (ledge.rect.0 + (b as i32) * BIN_PX) as f32 - ox + BIN_PX as f32 * 0.5;
                    let gy = base_y - h * max_h * 0.72;
                    let r0 = hash01((ledge.hwnd as i32) ^ (b as i32 * 43));
                    if r0 > 0.62 {
                        // Cute red & white toadstool mushroom!
                        c.draw_rounded_rect(
                            RectF::new(bx - 1.8 * s, gy - 4.2 * s, 3.6 * s, 6.2 * s),
                            1.2 * s,
                            1.2 * s,
                            Some(&Brush::Solid(Color::from_rgba8(246, 236, 218, 250))),
                            None,
                        );
                        c.draw_ellipse_center(
                            bx,
                            gy - 5.2 * s,
                            5.4 * s,
                            3.6 * s,
                            Some(&Brush::Solid(Color::from_rgba8(224, 46, 46, 252))),
                            None,
                        );
                        let dot = Brush::Solid(Color::from_rgba8(255, 250, 244, 245));
                        c.draw_ellipse_center(bx - 2.0 * s, gy - 6.0 * s, 1.0 * s, 1.0 * s, Some(&dot), None);
                        c.draw_ellipse_center(bx + 1.8 * s, gy - 5.6 * s, 0.9 * s, 0.9 * s, Some(&dot), None);
                        c.draw_ellipse_center(bx, gy - 4.2 * s, 0.8 * s, 0.8 * s, Some(&dot), None);
                    } else if r0 > 0.30 {
                        // Tiny glossy acorn
                        c.draw_ellipse_center(
                            bx,
                            gy - 1.2 * s,
                            2.8 * s,
                            3.3 * s,
                            Some(&Brush::Solid(Color::from_rgba8(168, 104, 48, 250))),
                            None,
                        );
                        c.draw_ellipse_center(
                            bx,
                            gy - 3.6 * s,
                            3.4 * s,
                            1.8 * s,
                            Some(&Brush::Solid(Color::from_rgba8(98, 58, 28, 250))),
                            None,
                        );
                    }
                }
            }
            ActiveTheme::Halloween => {
                // Rolling purple & eerie emerald spooky mist
                c.draw_path(
                    &fill_path,
                    Some(&Brush::Linear {
                        x0: 0.0,
                        y0: base_y - max_h,
                        x1: 0.0,
                        y1: base_y + 2.0 * s,
                        stops: vec![
                            (0.0, Color::from_rgba8(116, 234, 168, 175)),
                            (0.45, Color::from_rgba8(146, 86, 224, 212)),
                            (1.0, Color::from_rgba8(62, 32, 118, 228)),
                        ],
                    }),
                    None,
                );
                c.draw_path(
                    &rim_path,
                    None,
                    Some(Pen::round(Color::from_rgba8(152, 255, 198, 145), 1.6 * s)),
                );
            }
            ActiveTheme::NewYear => {
                // Shimmering gold/pink/cyan confetti drifts with metallic glints!
                c.draw_path(
                    &fill_path,
                    Some(&Brush::Linear {
                        x0: 0.0,
                        y0: base_y - max_h,
                        x1: 0.0,
                        y1: base_y + 2.0 * s,
                        stops: vec![
                            (0.0, Color::from_rgba8(255, 228, 114, 238)),
                            (0.52, Color::from_rgba8(248, 146, 186, 234)),
                            (1.0, Color::from_rgba8(118, 206, 248, 230)),
                        ],
                    }),
                    None,
                );
                c.draw_path(
                    &rim_path,
                    None,
                    Some(Pen::round(Color::from_rgba8(255, 252, 218, 210), 1.4 * s)),
                );
                let step_bins = (4.0 * s).round().max(4.0) as usize;
                let cols = [
                    Color::from_rgba8(255, 226, 82, 250),
                    Color::from_rgba8(255, 108, 186, 250),
                    Color::from_rgba8(98, 228, 255, 250),
                    Color::from_rgba8(255, 255, 255, 245),
                ];
                for b in (b0..b1).step_by(step_bins) {
                    let h = ledge.heightfield[b];
                    if h < 0.12 {
                        continue;
                    }
                    let bx = (ledge.rect.0 + (b as i32) * BIN_PX) as f32 - ox + BIN_PX as f32 * 0.5;
                    let cy = base_y - h * max_h * 0.55;
                    c.draw_rect(
                        RectF::new(bx - 2.2 * s, cy - 1.2 * s, 4.4 * s, 2.4 * s),
                        Some(&Brush::Solid(cols[b % cols.len()])),
                        None,
                    );
                }
            }
            ActiveTheme::StarryNight => {
                // Soft aurora teal / violet stardust glow ribbon with tiny star glints
                c.draw_path(
                    &fill_path,
                    Some(&Brush::Linear {
                        x0: 0.0,
                        y0: base_y - max_h,
                        x1: 0.0,
                        y1: base_y + 2.0 * s,
                        stops: vec![
                            (0.0, Color::from_rgba8(116, 242, 224, 188)),
                            (0.52, Color::from_rgba8(138, 146, 246, 198)),
                            (1.0, Color::from_rgba8(74, 62, 168, 210)),
                        ],
                    }),
                    None,
                );
                c.draw_path(
                    &rim_path,
                    None,
                    Some(Pen::round(Color::from_rgba8(186, 255, 246, 185), 1.5 * s)),
                );
                let step_bins = (5.0 * s).round().max(5.0) as usize;
                for b in (b0..b1).step_by(step_bins) {
                    let h = ledge.heightfield[b];
                    if h < 0.14 {
                        continue;
                    }
                    let tw = 0.5 + 0.5 * (phase * 2.3 + b as f32 * 1.1).sin();
                    if tw > 0.55 {
                        let bx = (ledge.rect.0 + (b as i32) * BIN_PX) as f32 - ox + BIN_PX as f32 * 0.5;
                        let cy = base_y - h * max_h * 0.6;
                        draw_four_point_star(
                            c,
                            bx,
                            cy,
                            3.0 * s * tw,
                            Color::from_rgba8(240, 252, 255, (235.0 * tw) as u8),
                        );
                    }
                }
            }
        }
    }
}

fn draw_mini_flower(c: &mut Canvas, cx: f32, cy: f32, r: f32, petal_col: Color, center_col: Color) {
    for i in 0..5 {
        let a = (i as f32) * (TAU / 5.0);
        let px = cx + a.cos() * r * 0.58;
        let py = cy + a.sin() * r * 0.58;
        c.draw_ellipse_center(px, py, r * 0.44, r * 0.44, Some(&Brush::Solid(petal_col)), None);
    }
    c.draw_ellipse_center(cx, cy, r * 0.34, r * 0.34, Some(&Brush::Solid(center_col)), None);
}

fn draw_four_point_star(c: &mut Canvas, cx: f32, cy: f32, r: f32, col: Color) {
    let ir = r * 0.26;
    let pts = [
        (cx, cy - r),
        (cx + ir, cy - ir),
        (cx + r, cy),
        (cx + ir, cy + ir),
        (cx, cy + r),
        (cx - ir, cy + ir),
        (cx - r, cy),
        (cx - ir, cy - ir),
    ];
    c.draw_polygon(&pts, Some(&Brush::Solid(col)), None);
}

fn draw_firework_rocket(c: &mut Canvas, rk: &FireworkRocket, ox: f32, oy: f32, s: f32) {
    let n = rk.trail.len();
    for (i, &(tx, ty)) in rk.trail.iter().enumerate() {
        let frac = (i + 1) as f32 / (n.max(1) as f32);
        let rx = tx - ox;
        let ry = ty - oy;
        let rad = (1.2 + 2.4 * frac) * s;
        c.draw_ellipse_center(
            rx,
            ry,
            rad,
            rad,
            Some(&Brush::Solid(Color::from_rgba8(
                255,
                226,
                122,
                (195.0 * frac) as u8,
            ))),
            None,
        );
    }
    let hx = rk.x - ox;
    let hy = rk.y - oy;
    c.draw_ellipse_center(
        hx,
        hy,
        7.5 * s,
        7.5 * s,
        Some(&Brush::Radial {
            cx: hx,
            cy: hy,
            r: 7.5 * s,
            stops: vec![
                (0.0, Color::from_rgba8(255, 250, 210, 220)),
                (1.0, Color::from_rgba8(255, 200, 72, 0)),
            ],
        }),
        None,
    );
    c.draw_ellipse_center(
        hx,
        hy,
        2.6 * s,
        2.6 * s,
        Some(&Brush::Solid(rk.col)),
        None,
    );
}

fn draw_firework_burst(c: &mut Canvas, fw: &FireworkBurst, fx: f32, fy: f32, s: f32) {
    let frac = (fw.life / fw.max_life).clamp(0.0, 1.0);
    let ease = 1.0 - (1.0 - frac).powi(2);
    let r_outer = ease * 112.0 * s;
    let r_inner = ease * 64.0 * s;
    let alpha = ((1.0 - frac).powf(0.8) * 230.0) as u8;

    let col1 = Color::from_rgba8(
        (fw.col.red() * 255.0) as u8,
        (fw.col.green() * 255.0) as u8,
        (fw.col.blue() * 255.0) as u8,
        alpha,
    );
    let col2 = Color::from_rgba8(
        (fw.col2.red() * 255.0) as u8,
        (fw.col2.green() * 255.0) as u8,
        (fw.col2.blue() * 255.0) as u8,
        (alpha as f32 * 0.85) as u8,
    );

    // Soft central flash early in burst
    if frac < 0.35 {
        let flash_a = ((1.0 - frac / 0.35) * 145.0) as u8;
        let fr = (38.0 * s * (0.4 + frac * 1.8)).max(6.0);
        c.draw_ellipse_center(
            fx,
            fy,
            fr,
            fr,
            Some(&Brush::Radial {
                cx: fx,
                cy: fy,
                r: fr,
                stops: vec![
                    (0.0, Color::from_rgba8(255, 250, 224, flash_a)),
                    (1.0, Color::from_rgba8(255, 220, 120, 0)),
                ],
            }),
            None,
        );
    }

    // Outer & inner starburst rays
    for i in 0..16 {
        let ang = (i as f32 / 16.0) * TAU;
        let (ca, sa) = (ang.cos(), ang.sin());
        let r0 = r_outer * 0.58;
        c.draw_line(
            fx + ca * r0,
            fy + sa * r0,
            fx + ca * r_outer,
            fy + sa * r_outer,
            Pen::round(col1, 2.2 * s),
        );
        c.draw_ellipse_center(
            fx + ca * r_outer,
            fy + sa * r_outer,
            2.4 * s,
            2.4 * s,
            Some(&Brush::Solid(Color::from_rgba8(255, 252, 232, alpha))),
            None,
        );
    }
    for i in 0..12 {
        let ang = (i as f32 / 12.0) * TAU + 0.25;
        let (ca, sa) = (ang.cos(), ang.sin());
        let r0 = r_inner * 0.45;
        c.draw_line(
            fx + ca * r0,
            fy + sa * r0,
            fx + ca * r_inner,
            fy + sa * r_inner,
            Pen::round(col2, 1.8 * s),
        );
    }
    // Delicate outer shockwave ring
    c.draw_ellipse_center(
        fx,
        fy,
        r_outer * 0.94,
        r_outer * 0.94,
        None,
        Some(Pen::round(
            Color::from_rgba8(
                (fw.col.red() * 255.0) as u8,
                (fw.col.green() * 255.0) as u8,
                (fw.col.blue() * 255.0) as u8,
                alpha / 3,
            ),
            1.4 * s,
        )),
    );
}

fn draw_patrol_clearer(
    c: &mut Canvas,
    theme: ActiveTheme,
    px: f32,
    py: f32,
    dir: f32,
    s: f32,
    phase: f32,
) {
    c.save();
    c.translate(px, py);
    c.scale(if dir < 0.0 { -s } else { s }, s);

    match theme {
        ActiveTheme::Winter => {
            // Detailed Yellow Snowplow with warm headlight beam, flashing amber roof beacon & angled steel blade!
            // Warm headlight cone ahead of plow
            c.draw_polygon(
                &[(11.0, -11.0), (54.0, -22.0), (54.0, 0.0), (11.0, -7.0)],
                Some(&Brush::Linear {
                    x0: 11.0,
                    y0: -10.0,
                    x1: 54.0,
                    y1: -10.0,
                    stops: vec![
                        (0.0, Color::from_rgba8(255, 242, 168, 125)),
                        (1.0, Color::from_rgba8(255, 242, 168, 0)),
                    ],
                }),
                None,
            );
            // Chassis body
            c.draw_rounded_rect(
                RectF::new(-21.0, -17.0, 34.0, 13.0),
                3.2,
                3.2,
                Some(&Brush::Linear {
                    x0: 0.0,
                    y0: -17.0,
                    x1: 0.0,
                    y1: -4.0,
                    stops: vec![
                        (0.0, Color::from_rgba8(255, 214, 52, 255)),
                        (1.0, Color::from_rgba8(226, 166, 18, 255)),
                    ],
                }),
                Some(Pen::round(Color::from_rgba8(136, 92, 10, 255), 1.3)),
            );
            // Hazard stripe on side
            c.draw_rect(
                RectF::new(-18.0, -10.0, 26.0, 3.0),
                Some(&Brush::Solid(Color::from_rgba8(48, 44, 40, 210))),
                None,
            );
            // Cab + sky-blue windshield
            c.draw_rounded_rect(
                RectF::new(-8.0, -26.0, 17.0, 10.5),
                2.8,
                2.8,
                Some(&Brush::Solid(Color::from_rgba8(255, 218, 66, 255))),
                Some(Pen::round(Color::from_rgba8(146, 102, 12, 235), 1.1)),
            );
            c.draw_rounded_rect(
                RectF::new(-1.0, -24.0, 8.0, 6.2),
                1.5,
                1.5,
                Some(&Brush::Solid(Color::from_rgba8(146, 216, 252, 255))),
                None,
            );
            // Flashing amber roof beacon with glow halo
            let flash = 0.45 + 0.55 * (phase * 7.5).sin().max(0.0);
            c.draw_ellipse_center(
                0.0,
                -28.5,
                9.0 * flash,
                9.0 * flash,
                Some(&Brush::Radial {
                    cx: 0.0,
                    cy: -28.5,
                    r: 9.0 * flash,
                    stops: vec![
                        (0.0, Color::from_rgba8(255, 166, 36, (165.0 * flash) as u8)),
                        (1.0, Color::from_rgba8(255, 136, 28, 0)),
                    ],
                }),
                None,
            );
            c.draw_ellipse_center(
                0.0,
                -28.5,
                2.8,
                2.8,
                Some(&Brush::Solid(Color::from_rgba8(
                    255,
                    148,
                    24,
                    (145.0 + 110.0 * flash) as u8,
                ))),
                None,
            );
            // Headlight lens
            c.draw_ellipse_center(
                12.5,
                -9.5,
                2.2,
                2.2,
                Some(&Brush::Solid(Color::from_rgba8(255, 248, 198, 255))),
                None,
            );
            // Angled curved front steel plow blade + pushed snow edge
            c.draw_polygon(
                &[(13.0, -16.0), (24.0, -1.0), (15.5, -1.0)],
                Some(&Brush::Linear {
                    x0: 13.0,
                    y0: -16.0,
                    x1: 24.0,
                    y1: -1.0,
                    stops: vec![
                        (0.0, Color::from_rgba8(210, 220, 234, 255)),
                        (1.0, Color::from_rgba8(142, 154, 170, 255)),
                    ],
                }),
                Some(Pen::round(Color::from_rgba8(72, 82, 96, 255), 1.2)),
            );
            // Chunky tires + rims
            let wheel = Brush::Solid(Color::from_rgba8(32, 36, 42, 255));
            let rim = Brush::Solid(Color::from_rgba8(186, 194, 206, 255));
            for wx in [-12.5_f32, 5.5] {
                c.draw_ellipse_center(wx, -4.0, 4.8, 4.8, Some(&wheel), None);
                c.draw_ellipse_center(wx, -4.0, 2.0, 2.0, Some(&rim), None);
            }
        }
        ActiveTheme::Spring => {
            // Ornate Spring Butterfly / Breeze Sweeper
            let flap = 0.55 + 0.45 * (phase * 10.0).sin().abs();
            let wing_top = Brush::Radial {
                cx: -2.0,
                cy: -18.0,
                r: 14.0,
                stops: vec![
                    (0.0, Color::from_rgba8(255, 224, 242, 250)),
                    (0.65, Color::from_rgba8(255, 146, 198, 245)),
                    (1.0, Color::from_rgba8(218, 96, 162, 240)),
                ],
            };
            c.draw_ellipse_center(-4.0, -16.0 - 5.0 * flap, 11.0, 7.5 * flap, Some(&wing_top), None);
            c.draw_ellipse_center(-9.0, -11.0, 7.0, 5.2 * flap, Some(&Brush::Solid(Color::from_rgba8(255, 204, 134, 240))), None);
            // Body + antennae
            c.draw_ellipse_center(1.0, -13.0, 7.5, 2.6, Some(&Brush::Solid(Color::from_rgba8(82, 56, 72, 255))), None);
            c.draw_line(7.0, -14.0, 12.0, -19.0, Pen::round(Color::from_rgba8(82, 56, 72, 235), 1.1));
            c.draw_line(7.0, -12.5, 12.5, -15.0, Pen::round(Color::from_rgba8(82, 56, 72, 235), 1.1));
        }
        ActiveTheme::Summer => {
            // Scuttling Red Beach Crab with animated snapping claws & eyestalks!
            let scuttle = (phase * 12.0).sin() * 2.2;
            let leg_pen = Pen::round(Color::from_rgba8(204, 58, 42, 255), 1.8);
            for i in 0..3 {
                let lx = -9.0 + i as f32 * 4.5;
                let dy = if i % 2 == 0 { scuttle } else { -scuttle };
                c.draw_line(lx, -5.0, lx - 4.0, -1.0 + dy * 0.4, leg_pen);
                c.draw_line(-lx, -5.0, -lx + 4.0, -1.0 - dy * 0.4, leg_pen);
            }
            // Animated raised claws
            let claw_lift = (phase * 6.5).sin().abs() * 3.5;
            c.draw_ellipse_center(
                13.5,
                -15.0 - claw_lift,
                5.0,
                4.0,
                Some(&Brush::Solid(Color::from_rgba8(244, 82, 58, 255))),
                Some(Pen::round(Color::from_rgba8(176, 44, 30, 230), 1.0)),
            );
            c.draw_ellipse_center(
                -13.5,
                -14.0 + claw_lift * 0.5,
                4.5,
                3.6,
                Some(&Brush::Solid(Color::from_rgba8(244, 82, 58, 255))),
                None,
            );
            // Shell body
            c.draw_ellipse_center(
                0.0,
                -9.0,
                13.5,
                8.5,
                Some(&Brush::Radial {
                    cx: -3.0,
                    cy: -11.0,
                    r: 14.0,
                    stops: vec![
                        (0.0, Color::from_rgba8(255, 118, 86, 255)),
                        (1.0, Color::from_rgba8(216, 56, 42, 255)),
                    ],
                }),
                Some(Pen::round(Color::from_rgba8(162, 38, 28, 220), 1.1)),
            );
            // Stalk eyes
            for ex in [-5.0_f32, 5.0] {
                c.draw_line(ex, -16.0, ex, -20.5, leg_pen);
                c.draw_ellipse_center(ex, -21.5, 2.5, 2.5, Some(&Brush::Solid(Color::WHITE)), None);
                c.draw_ellipse_center(ex + 0.6, -21.5, 1.3, 1.3, Some(&Brush::Solid(Color::BLACK)), None);
            }
        }
        ActiveTheme::Autumn => {
            // Cute Hedgehog with spiky quills, beige snout & tiny shuffling paws!
            let bob = (phase * 9.0).sin().abs() * 1.4;
            // Spiky quill silhouette
            let quill_col = Color::from_rgba8(116, 72, 42, 255);
            for i in 0..6 {
                let a = PI * 0.92 + (i as f32 / 5.0) * (PI * 0.72);
                let qx = -3.0 + a.cos() * 16.5;
                let qy = -9.5 - bob + a.sin() * 12.5;
                c.draw_line(-3.0, -9.5 - bob, qx, qy, Pen::round(quill_col, 3.0));
            }
            c.draw_ellipse_center(
                -3.0,
                -9.5 - bob,
                14.5,
                10.0,
                Some(&Brush::Solid(Color::from_rgba8(136, 86, 52, 255))),
                None,
            );
            // Warm beige face & snout
            c.draw_ellipse_center(
                8.5,
                -7.2 - bob,
                7.2,
                5.8,
                Some(&Brush::Solid(Color::from_rgba8(232, 194, 152, 255))),
                None,
            );
            // Ear, eye, twitching nose
            c.draw_ellipse_center(5.5, -13.2 - bob, 2.5, 2.8, Some(&Brush::Solid(Color::from_rgba8(212, 168, 126, 255))), None);
            c.draw_ellipse_center(9.8, -8.5 - bob, 1.4, 1.4, Some(&Brush::Solid(Color::BLACK)), None);
            c.draw_ellipse_center(15.2, -7.2 - bob, 2.0, 1.8, Some(&Brush::Solid(Color::from_rgba8(42, 30, 26, 255))), None);
            // Tiny paws
            let paw = Brush::Solid(Color::from_rgba8(186, 138, 102, 255));
            c.draw_ellipse_center(-7.0, -1.6, 2.6, 1.8, Some(&paw), None);
            c.draw_ellipse_center(5.0, -1.6, 2.6, 1.8, Some(&paw), None);
        }
        ActiveTheme::Halloween => {
            // Friendly Little Broom-Ghost sweeping spooky mist!
            let float_y = (phase * 4.5).sin() * 3.0;
            // Witch broom beneath ghost
            c.draw_line(
                -18.0,
                -5.0 + float_y,
                16.0,
                -8.0 + float_y,
                Pen::round(Color::from_rgba8(138, 86, 46, 255), 2.4),
            );
            c.draw_polygon(
                &[
                    (-15.0, -5.0 + float_y),
                    (-26.0, -11.0 + float_y),
                    (-26.0, 0.5 + float_y),
                ],
                Some(&Brush::Solid(Color::from_rgba8(218, 174, 82, 255))),
                None,
            );
            // Translucent cute ghost body
            c.draw_ellipse_center(
                0.0,
                -17.0 + float_y,
                11.0,
                12.0,
                Some(&Brush::Solid(Color::from_rgba8(244, 240, 255, 232))),
                Some(Pen::round(Color::from_rgba8(188, 172, 236, 180), 1.0)),
            );
            // Cute eyes + rosy glow
            c.draw_ellipse_center(3.5, -18.5 + float_y, 1.8, 2.4, Some(&Brush::Solid(Color::from_rgba8(44, 30, 68, 255))), None);
            c.draw_ellipse_center(8.0, -18.5 + float_y, 1.5, 2.1, Some(&Brush::Solid(Color::from_rgba8(44, 30, 68, 255))), None);
        }
        ActiveTheme::NewYear => {
            // Sleek Sparkler Drone emitting star sparkler arcs
            let hover = (phase * 5.5).sin() * 2.5;
            c.draw_ellipse_center(
                0.0,
                -14.0 + hover,
                12.5,
                6.0,
                Some(&Brush::Solid(Color::from_rgba8(255, 214, 88, 250))),
                Some(Pen::round(Color::from_rgba8(182, 134, 32, 240), 1.2)),
            );
            c.draw_ellipse_center(
                2.0,
                -15.5 + hover,
                5.0,
                3.2,
                Some(&Brush::Solid(Color::from_rgba8(122, 230, 255, 250))),
                None,
            );
            draw_four_point_star(
                c,
                -15.0,
                -12.0 + hover,
                6.5,
                Color::from_rgba8(255, 242, 146, 245),
            );
        }
        ActiveTheme::StarryNight => {
            // Shooting-Star Comet Sweeper with glowing cyan/gold ribbon tail!
            c.draw_polygon(
                &[(6.0, -14.0), (-36.0, -21.0), (-26.0, -14.0), (-36.0, -7.0)],
                Some(&Brush::Linear {
                    x0: 6.0,
                    y0: -14.0,
                    x1: -36.0,
                    y1: -14.0,
                    stops: vec![
                        (0.0, Color::from_rgba8(146, 236, 255, 220)),
                        (1.0, Color::from_rgba8(124, 118, 248, 0)),
                    ],
                }),
                None,
            );
            draw_four_point_star(c, 6.0, -14.0, 9.5, Color::from_rgba8(255, 246, 174, 255));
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
    s: f32,
    phase: f32,
) {
    let fade = if p.depth == 2 {
        (1.0 - p.life / p.max_life).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let ps = p.size * s;

    if p.depth == 0 && theme != ActiveTheme::StarryNight {
        let (r, g, b, a0) = match theme {
            ActiveTheme::Winter => (246, 252, 255, (112.0 * fade) as u8),
            ActiveTheme::Spring => (255, 212, 168, (105.0 * fade) as u8), // sunlit spring pollen bokeh
            ActiveTheme::Summer => {
                let pulse = (0.4 + 0.6 * (0.5 + 0.5 * (phase * p.vrot + p.rot).sin())) * fade;
                (255, 226, 108, (125.0 * pulse) as u8)
            }
            ActiveTheme::Autumn => (248, 164, 72, (98.0 * fade) as u8),
            ActiveTheme::Halloween => (178, 118, 255, (108.0 * fade) as u8),
            _ => (255, 226, 134, (104.0 * fade) as u8),
        };
        c.draw_ellipse_center(
            px,
            py,
            ps,
            ps,
            Some(&Brush::Radial {
                cx: px,
                cy: py,
                r: ps,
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
                let alpha = (238.0 * fade) as u8;
                c.draw_ellipse_center(
                    px,
                    py,
                    ps * 0.72,
                    ps * 0.72,
                    Some(&Brush::Solid(Color::from_rgba8(248, 253, 255, alpha))),
                    None,
                );
                return;
            }
            // Crisp rotating 6-arm crystal star / dendrite snowflake
            let r = ps;
            c.save();
            c.translate(px, py);
            c.rotate_deg(p.rot);

            let mut crystal = CurvePath::new();
            let show_branches = p.size >= 4.2;
            for arm in 0..6 {
                let ang = (arm as f32) * (PI / 3.0);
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
            c.draw_path(
                &crystal,
                None,
                Some(Pen::round(
                    Color::from_rgba8(178, 220, 252, (128.0 * fade) as u8),
                    1.85 * s,
                )),
            );
            c.draw_path(
                &crystal,
                None,
                Some(Pen::round(
                    Color::from_rgba8(252, 254, 255, (242.0 * fade) as u8),
                    1.05 * s,
                )),
            );
            c.draw_ellipse_center(
                0.0,
                0.0,
                (r * 0.2).max(1.1 * s),
                (r * 0.2).max(1.1 * s),
                Some(&Brush::Solid(Color::from_rgba8(255, 255, 255, (248.0 * fade) as u8))),
                None,
            );
            c.restore();
        }
        ActiveTheme::Spring => {
            if p.hue == 3 && p.depth == 1 {
                // Colorful fluttering butterfly!
                let flap = 0.35 + 0.65 * (phase * p.vrot + p.rot).sin().abs();
                let wcol = match ((p.rot as i32).abs()) % 3 {
                    0 => Color::from_rgba8(255, 168, 214, 240),
                    1 => Color::from_rgba8(152, 212, 255, 240),
                    _ => Color::from_rgba8(255, 224, 128, 240),
                };
                c.draw_ellipse_center(px - ps * 0.32, py - ps * 0.35 * flap, ps * 0.62, ps * 0.48 * flap, Some(&Brush::Solid(wcol)), None);
                c.draw_ellipse_center(px + ps * 0.32, py - ps * 0.35 * flap, ps * 0.62, ps * 0.48 * flap, Some(&Brush::Solid(wcol)), None);
                c.draw_ellipse_center(px, py, ps * 0.14, ps * 0.42, Some(&Brush::Solid(Color::from_rgba8(78, 56, 72, 240))), None);
                return;
            }
            // 5-petal sakura blossom with golden stamen center
            let r = ps;
            c.save();
            c.translate(px, py);
            c.rotate_deg(p.rot);
            let fill_col = match p.hue % 3 {
                0 => Color::from_rgba8(255, 186, 216, (235.0 * fade) as u8),
                1 => Color::from_rgba8(255, 222, 236, (230.0 * fade) as u8),
                _ => Color::from_rgba8(250, 166, 202, (232.0 * fade) as u8),
            };
            let outline_col = Color::from_rgba8(226, 128, 168, (140.0 * fade) as u8);
            let mut flower = CurvePath::new();
            for i in 0..5 {
                let ang = (i as f32) * (TAU / 5.0);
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
                Some(Pen::round(outline_col, 0.7 * s)),
            );
            c.draw_ellipse_center(
                0.0,
                0.0,
                (r * 0.22).max(1.2 * s),
                (r * 0.22).max(1.2 * s),
                Some(&Brush::Solid(Color::from_rgba8(255, 224, 128, (240.0 * fade) as u8))),
                None,
            );
            c.restore();
        }
        ActiveTheme::Summer => {
            // Glowing golden firefly with soft radial halo + warm core
            let pulse = (0.35 + 0.65 * (0.5 + 0.5 * (phase * p.vrot + p.rot).sin())) * fade;
            let glow_r = ps * 3.5;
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
                        (0.0, Color::from_rgba8(255, 246, 154, (168.0 * pulse) as u8)),
                        (0.45, Color::from_rgba8(255, 210, 68, (74.0 * pulse) as u8)),
                        (1.0, Color::from_rgba8(255, 192, 42, 0)),
                    ],
                }),
                None,
            );
            c.draw_ellipse_center(
                px,
                py,
                ps * 0.85,
                ps * 0.85,
                Some(&Brush::Solid(Color::from_rgba8(
                    255,
                    252,
                    218,
                    (248.0 * pulse) as u8,
                ))),
                None,
            );
        }
        ActiveTheme::Autumn => {
            // Angled maple / autumn leaf silhouette with crisp leaf veins
            let r = ps;
            c.save();
            c.translate(px, py);
            c.rotate_deg(p.rot);
            let col = match p.hue % 4 {
                0 => Color::from_rgba8(234, 94, 38, (238.0 * fade) as u8),
                1 => Color::from_rgba8(246, 168, 42, (238.0 * fade) as u8),
                2 => Color::from_rgba8(202, 54, 42, (238.0 * fade) as u8),
                _ => Color::from_rgba8(222, 118, 34, (238.0 * fade) as u8),
            };
            let edge_col = Color::from_rgba8(126, 44, 18, (150.0 * fade) as u8);
            let vein_col = Color::from_rgba8(108, 38, 16, (170.0 * fade) as u8);

            let mut veins = CurvePath::new();
            if p.hue % 2 == 0 {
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
                    Some(Pen::round(edge_col, 0.7 * s)),
                );
                veins.move_to(0.0, r * 0.95);
                veins.line_to(0.0, -r * 0.72);
                veins.move_to(0.0, r * 0.18);
                veins.line_to(-r * 0.62, -r * 0.12);
                veins.move_to(0.0, r * 0.18);
                veins.line_to(r * 0.62, -r * 0.12);
            } else {
                let mut leaf = CurvePath::new();
                leaf.move_to(0.0, r * 0.68);
                leaf.quad_to(-r * 0.78, 0.0, 0.0, -r * 0.95);
                leaf.quad_to(r * 0.78, 0.0, 0.0, r * 0.68);
                leaf.close();
                c.draw_path(
                    &leaf,
                    Some(&Brush::Solid(col)),
                    Some(Pen::round(edge_col, 0.7 * s)),
                );
                veins.move_to(0.0, r * 0.96);
                veins.line_to(0.0, -r * 0.74);
                veins.move_to(0.0, r * 0.12);
                veins.line_to(-r * 0.34, -r * 0.18);
                veins.move_to(0.0, r * 0.12);
                veins.line_to(r * 0.34, -r * 0.18);
            }
            c.draw_path(&veins, None, Some(Pen::round(vein_col, 0.85 * s)));
            c.restore();
        }
        ActiveTheme::Halloween => {
            if p.hue == 0 && p.depth == 1 {
                // Swooping bat silhouette with animated flapping wings!
                let flap = (phase * 13.0 + p.rot).sin() * (ps * 0.55);
                let bw = ps * 1.05;
                c.draw_polygon(
                    &[
                        (px - bw, py - flap),
                        (px - bw * 0.45, py + ps * 0.18),
                        (px, py - ps * 0.25),
                        (px + bw * 0.45, py + ps * 0.18),
                        (px + bw, py - flap),
                        (px + bw * 0.45, py - ps * 0.15 - flap * 0.4),
                        (px, py + ps * 0.28),
                        (px - bw * 0.45, py - ps * 0.15 - flap * 0.4),
                    ],
                    Some(&Brush::Solid(Color::from_rgba8(30, 22, 44, 232))),
                    None,
                );
            } else {
                // Rising glowing Halloween embers
                let ember_r = ps * 0.65;
                c.draw_ellipse_center(
                    px,
                    py,
                    ember_r * 2.2,
                    ember_r * 2.2,
                    Some(&Brush::Radial {
                        cx: px,
                        cy: py,
                        r: ember_r * 2.2,
                        stops: vec![
                            (0.0, Color::from_rgba8(255, 148, 38, (145.0 * fade) as u8)),
                            (1.0, Color::from_rgba8(255, 92, 18, 0)),
                        ],
                    }),
                    None,
                );
                c.draw_ellipse_center(
                    px,
                    py,
                    ember_r,
                    ember_r,
                    Some(&Brush::Solid(Color::from_rgba8(255, 188, 72, (220.0 * fade) as u8))),
                    None,
                );
            }
        }
        ActiveTheme::NewYear => {
            let col = match p.hue % 4 {
                0 => Color::from_rgba8(255, 222, 82, (242.0 * fade) as u8),
                1 => Color::from_rgba8(255, 108, 182, (242.0 * fade) as u8),
                2 => Color::from_rgba8(98, 222, 255, (242.0 * fade) as u8),
                _ => Color::from_rgba8(172, 255, 136, (242.0 * fade) as u8),
            };
            if p.depth == 2 {
                // Shimmering firework burst spark
                c.draw_ellipse_center(px, py, ps * 0.62, ps * 0.62, Some(&Brush::Solid(col)), None);
            } else {
                // Tumbling festive confetti ribbon
                c.save();
                c.translate(px, py);
                c.rotate_deg(p.rot);
                c.draw_rect(
                    RectF::new(-ps * 0.55, -ps * 0.25, ps * 1.1, ps * 0.5),
                    Some(&Brush::Solid(col)),
                    None,
                );
                c.restore();
            }
        }
        ActiveTheme::StarryNight => {
            if p.depth == 2 {
                // Diagonal shooting star with luminous tapering tail
                let tx = px - p.vx * 0.065;
                let ty = py - p.vy * 0.065;
                c.draw_line(
                    px,
                    py,
                    tx,
                    ty,
                    Pen::round(Color::from_rgba8(186, 232, 255, (215.0 * fade) as u8), 2.8 * s),
                );
                c.draw_line(
                    px,
                    py,
                    px - p.vx * 0.032,
                    py - p.vy * 0.032,
                    Pen::round(Color::from_rgba8(255, 252, 224, (248.0 * fade) as u8), 1.6 * s),
                );
                draw_four_point_star(
                    c,
                    px,
                    py,
                    4.2 * s * fade,
                    Color::from_rgba8(255, 254, 238, (250.0 * fade) as u8),
                );
            } else {
                // Twinkling 4-point diamond star with soft celestial halo
                let twinkle = (0.35 + 0.65 * (phase * p.vrot + p.x * 0.01).sin().abs()) * fade;
                let alpha = (twinkle * 240.0) as u8;
                let (r, g, b) = match p.hue % 3 {
                    0 => (246, 250, 255),
                    1 => (255, 240, 178),
                    _ => (186, 228, 255),
                };
                c.draw_ellipse_center(
                    px,
                    py,
                    ps * 1.6,
                    ps * 1.6,
                    Some(&Brush::Radial {
                        cx: px,
                        cy: py,
                        r: ps * 1.6,
                        stops: vec![
                            (0.0, Color::from_rgba8(r, g, b, alpha / 2)),
                            (1.0, Color::from_rgba8(r, g, b, 0)),
                        ],
                    }),
                    None,
                );
                draw_four_point_star(c, px, py, ps, Color::from_rgba8(r, g, b, alpha));
            }
        }
    }
}

#[cfg(test)]
mod plow_tests {
    use super::*;

    #[test]
    fn plow_only_when_a_ledge_is_full() {
        let mut l = WindowLedge::new(1, (0, 100, 400, 300), false);
        l.heightfield.fill(0.3);
        assert!(!needs_plow(std::slice::from_ref(&l), PLOW_FILL));
        assert!(needs_plow(std::slice::from_ref(&l), 0.2));
        l.heightfield.fill(0.8);
        assert!(needs_plow(std::slice::from_ref(&l), PLOW_FILL));
        l.clear_span(0.0, 400.0);
        assert!(!needs_plow(std::slice::from_ref(&l), PLOW_FILL));
    }
}
