pub mod desktop_theme;
pub mod overlay;
pub mod props;
pub mod snow;
pub mod stories;
pub mod surfaces;

use std::time::{Duration, Instant};

use chrono::{Datelike, Local, NaiveDate};
use serde_json::Value;

use crate::gfx::layered_window::{all_monitors, fullscreen_monitor_indices, WinEvent};
use overlay::OverlayRenderer;
use props::{PropKind, PropManager};
use surfaces::SurfaceTracker;

#[derive(Debug, Clone)]
pub struct SeasonWorldConfig {
    pub mode: String,
    pub theme: String,
    /// One particle profile for all seasons (Season Hub, menu presets, chat).
    pub snow: snow::SnowProfile,
    pub particles: bool,
    pub window_ledges: bool,
    pub string_lights: bool,
    pub patrol_clearer: bool,
    pub interactive_props: bool,
    pub desktop_wallpaper: bool,
    pub windows_colors: bool,
    /// Master switch for overlay effects (snow, lights, props…), independent of wallpaper/colors.
    pub effects: bool,
    pub live_weather_fx: bool,
    pub day_night_lights: bool,
    pub mouse_wind: bool,
    pub paw_prints: bool,
    pub monitors: String,
    pub app_blacklist: String,
}

impl SeasonWorldConfig {
    pub fn from_config_value(v: &Value) -> Self {
        let sw = v.get("season_world").and_then(|x| x.as_object());
        let get_str = |k: &str, def: &str| -> String {
            sw.and_then(|o| o.get(k))
                .and_then(|x| x.as_str())
                .unwrap_or(def)
                .to_string()
        };
        let get_bool = |k: &str, def: bool| -> bool {
            sw.and_then(|o| o.get(k)).and_then(|x| x.as_bool()).unwrap_or(def)
        };
        Self {
            mode: get_str("mode", "cat_and_world"),
            theme: get_str("theme", "auto"),
            snow: snow::SnowProfile::read(
                sw.and_then(|o| o.get("snow")),
                Intensity::from_str(&get_str("intensity", "normal")),
            ),
            particles: get_bool("particles", true),
            window_ledges: get_bool("snow_pileup", true),
            string_lights: get_bool("window_lights", true),
            patrol_clearer: get_bool("patrol_events", true),
            interactive_props: get_bool("interactive_props", true),
            desktop_wallpaper: get_bool("desktop_wallpaper", false),
            windows_colors: get_bool("windows_colors", false),
            effects: get_bool("effects", true),
            live_weather_fx: get_bool("live_weather_fx", true),
            day_night_lights: get_bool("day_night_lights", false),
            mouse_wind: get_bool("mouse_wind", true),
            paw_prints: get_bool("paw_prints", true),
            monitors: get_str("monitors", "all"),
            app_blacklist: get_str("app_blacklist", ""),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldMode {
    CatAndWorld,
    WorldOnly,
    CatOnly,
}

impl WorldMode {
    pub fn from_str(s: &str) -> Self {
        match s {
            "world_only" => Self::WorldOnly,
            "cat_only" => Self::CatOnly,
            _ => Self::CatAndWorld,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::CatAndWorld => "cat_and_world",
            Self::WorldOnly => "world_only",
            Self::CatOnly => "cat_only",
        }
    }

    pub fn shows_cat(self) -> bool {
        matches!(self, Self::CatAndWorld | Self::CatOnly)
    }

    pub fn shows_world(self) -> bool {
        matches!(self, Self::CatAndWorld | Self::WorldOnly)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeasonTheme {
    Auto,
    Winter,
    Spring,
    Summer,
    Autumn,
    Halloween,
    NewYear,
    StarryNight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActiveTheme {
    Winter,
    Spring,
    Summer,
    Autumn,
    Halloween,
    NewYear,
    StarryNight,
}

impl SeasonTheme {
    pub fn from_str(s: &str) -> Self {
        match s {
            "winter" => Self::Winter,
            "spring" => Self::Spring,
            "summer" => Self::Summer,
            "autumn" => Self::Autumn,
            "halloween" => Self::Halloween,
            "new_year" => Self::NewYear,
            "starry_night" => Self::StarryNight,
            _ => Self::Auto,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Winter => "winter",
            Self::Spring => "spring",
            Self::Summer => "summer",
            Self::Autumn => "autumn",
            Self::Halloween => "halloween",
            Self::NewYear => "new_year",
            Self::StarryNight => "starry_night",
        }
    }

    pub fn resolve_for_date(self, date: NaiveDate) -> ActiveTheme {
        match self {
            Self::Winter => ActiveTheme::Winter,
            Self::Spring => ActiveTheme::Spring,
            Self::Summer => ActiveTheme::Summer,
            Self::Autumn => ActiveTheme::Autumn,
            Self::Halloween => ActiveTheme::Halloween,
            Self::NewYear => ActiveTheme::NewYear,
            Self::StarryNight => ActiveTheme::StarryNight,
            Self::Auto => {
                let m = date.month();
                let d = date.day();
                if (m == 12 && d >= 30) || (m == 1 && d <= 2) {
                    ActiveTheme::NewYear
                } else if (m == 10 && d >= 24) || (m == 11 && d <= 2) {
                    ActiveTheme::Halloween
                } else if m == 12 || m <= 2 {
                    ActiveTheme::Winter
                } else if (3..=5).contains(&m) {
                    ActiveTheme::Spring
                } else if (6..=8).contains(&m) {
                    ActiveTheme::Summer
                } else {
                    ActiveTheme::Autumn
                }
            }
        }
    }

    pub fn resolve_now(self) -> ActiveTheme {
        self.resolve_for_date(Local::now().date_naive())
    }
}

impl ActiveTheme {
    pub fn prop_kind(self) -> PropKind {
        match self {
            Self::Winter => PropKind::Snowman,
            Self::Spring => PropKind::SakuraBonsai,
            Self::Summer => PropKind::Sandcastle,
            Self::Autumn => PropKind::PumpkinLantern,
            Self::Halloween => PropKind::JackOLanternTotem,
            Self::NewYear => PropKind::FireworkLauncher,
            Self::StarryNight => PropKind::StarWishJar,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intensity {
    Low,
    Medium,
    High,
}

impl Intensity {
    pub fn from_str(s: &str) -> Self {
        match s {
            "low" => Self::Low,
            "high" => Self::High,
            _ => Self::Medium, // handles "normal" and "medium"
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "normal",
            Self::High => "high",
        }
    }

    pub fn scale_factor(self) -> f32 {
        match self {
            Self::Low => 0.55,
            Self::Medium => 1.0,
            Self::High => 1.65,
        }
    }
}

#[derive(Debug, Clone)]
pub enum SeasonWorldEvent {
    PropCompleted(PropKind),
    FireworkLaunched,
    WishJarActivated,
    PatrolClearerSpawned(ActiveTheme),
    /// Player scooped snow off a window/taskbar edge. `progress` = scoops toward the next snowball (0..SCOOPS_PER_BALL); `spawned` = a snowball prop was just made.
    SnowScooped { progress: u32, spawned: bool, x: i32, y: i32 },
    /// A full ball was let go right on a started snowman.
    SnowballAdded,
}

pub const SCOOPS_PER_BALL: u32 = 3;
/// ponytail: tuning knob — about 300px of medium snow fills a ball.
const ROLL_GAIN: f32 = 0.06;
const BIN_PX_I: i32 = 8; // matches surfaces::BIN_PX

fn ball_radius(size: f32, s: f32) -> f32 {
    (8.0 + 24.0 * size.min(1.0)) * s
}

/// Draws the rolling ball centered on the cursor; `fill` 0..1 tints it bluish until it's big enough.
fn draw_snowball(win: &mut crate::gfx::layered_window::LayeredWindow, cx: i32, cy: i32, r: f32, fill: f32) {
    use crate::gfx::{Brush, Canvas, Pen};
    use tiny_skia::{Color, Pixmap};
    let d = (r * 2.0 + 8.0).ceil() as u32;
    let Some(mut pm) = Pixmap::new(d, d) else { return };
    let c0 = d as f32 / 2.0;
    let mut c = Canvas::new(&mut pm);
    let done = fill >= 1.0;
    let rim = if done { Color::from_rgba8(120, 200, 140, 255) } else { Color::from_rgba8(150, 185, 220, 255) };
    c.draw_ellipse_center(c0, c0, r, r, Some(&Brush::Solid(Color::from_rgba8(250, 252, 255, 245))), Some(Pen::round(rim, 2.0)));
    c.draw_ellipse_center(c0 - r * 0.35, c0 - r * 0.35, r * 0.25, r * 0.25, Some(&Brush::Solid(Color::from_rgba8(215, 235, 255, 255))), None);
    win.show();
    win.present(&pm, cx - c0 as i32, cy - c0 as i32, 1.0);
}

pub struct SeasonWorldEngine {
    pub mode: WorldMode,
    pub theme_setting: SeasonTheme,
    pub active_theme: ActiveTheme,
    snow: snow::SnowProfile,
    pub particles_enabled: bool,
    pub ledges_enabled: bool,
    pub lights_enabled: bool,
    pub patrol_enabled: bool,
    pub props_enabled: bool,
    pub always_on_top: bool,
    pub paused_fullscreen: bool,
    /// Pet is indoors (WP7): weather stays outside, so particles/ledges/props pause like on fullscreen.
    indoors: bool,
    fullscreen_monitors: Vec<usize>,
    last_fs_check: Instant,
    pub surfaces: SurfaceTracker,
    pub overlay: OverlayRenderer,
    pub props: PropManager,
    starter_spawned: bool,
    lmb_was_down: bool,
    effects_enabled: bool,
    pub monitor_filter: String,
    /// Snowball being rolled with the mouse: (size 0..=1+, click-through window that draws it).
    rolling: Option<(f32, crate::gfx::layered_window::LayeredWindow)>,
    /// Size of the last unfinished ball: the next roll continues with it.
    kept_ball: f32,
}

impl SeasonWorldEngine {
    pub fn new(cfg: &SeasonWorldConfig, always_on_top: bool) -> Self {
        let mode = WorldMode::from_str(&cfg.mode);
        let theme_setting = SeasonTheme::from_str(&cfg.theme);
        let active_theme = theme_setting.resolve_now();
        let mut engine = Self {
            mode,
            theme_setting,
            active_theme,
            snow: cfg.snow,
            particles_enabled: cfg.particles,
            ledges_enabled: cfg.window_ledges,
            lights_enabled: cfg.string_lights,
            patrol_enabled: cfg.patrol_clearer,
            props_enabled: cfg.interactive_props,
            always_on_top,
            paused_fullscreen: false,
            indoors: false,
            fullscreen_monitors: Vec::new(),
            last_fs_check: crate::ago(Duration::from_secs(1)),
            surfaces: SurfaceTracker::new(),
            overlay: OverlayRenderer::new(always_on_top, cfg.snow),
            props: PropManager::new(always_on_top),
            starter_spawned: false,
            lmb_was_down: false,
            effects_enabled: cfg.effects,
            monitor_filter: cfg.monitors.clone(),
            rolling: None,
            kept_ball: 0.0,
        };
        engine.surfaces.app_blacklist = surfaces::parse_app_blacklist(&cfg.app_blacklist);
        engine.overlay.fx.mouse_wind = cfg.mouse_wind;
        engine.overlay.fx.paw_prints = cfg.paw_prints;
        engine.overlay.fx.live_weather_fx = cfg.live_weather_fx;
        engine.overlay.fx.day_night_lights = cfg.day_night_lights;
        if engine.effects_visible() && engine.props_enabled {
            engine.props.spawn_starter(engine.active_theme.prop_kind());
            engine.starter_spawned = true;
        }
        engine
    }

    pub fn apply_config(&mut self, cfg: &SeasonWorldConfig, always_on_top: bool) {
        self.mode = WorldMode::from_str(&cfg.mode);
        self.effects_enabled = cfg.effects;
        self.theme_setting = SeasonTheme::from_str(&cfg.theme);
        self.refresh_theme();
        self.snow = cfg.snow;
        self.particles_enabled = cfg.particles;
        if !self.particles_enabled {
            self.overlay.clear_ambient_particles();
        }
        self.ledges_enabled = cfg.window_ledges;
        self.lights_enabled = cfg.string_lights;
        self.patrol_enabled = cfg.patrol_clearer;
        self.props_enabled = cfg.interactive_props;
        self.monitor_filter = cfg.monitors.clone();
        self.surfaces.app_blacklist = surfaces::parse_app_blacklist(&cfg.app_blacklist);
        self.overlay.fx.mouse_wind = cfg.mouse_wind;
        self.overlay.fx.paw_prints = cfg.paw_prints;
        self.overlay.fx.live_weather_fx = cfg.live_weather_fx;
        self.overlay.fx.day_night_lights = cfg.day_night_lights;
        self.always_on_top = always_on_top;
        self.overlay.set_topmost(always_on_top);
        self.props.set_topmost(always_on_top);
        if !self.effects_visible() || self.paused() {
            self.rolling = None;
            self.props.aim_ball(PropKind::Snowman, None);
            self.overlay.hide();
            self.props.hide_all();
        } else if !self.props_enabled {
            self.props.hide_all();
        } else {
            if !self.starter_spawned && self.props.is_empty() {
                self.props.spawn_starter(self.active_theme.prop_kind());
                self.starter_spawned = true;
            }
            self.props.show_all();
        }
    }

    /// Overlay/props are drawn only when the mode shows the world AND effects are on.
    pub fn effects_visible(&self) -> bool {
        self.mode.shows_world() && self.effects_enabled
    }

    pub fn own_hwnds(&self) -> Vec<isize> {
        let mut ids = self.overlay.hwnds();
        ids.extend(self.props.hwnds());
        ids
    }

    pub fn fullscreen_monitors(&self) -> &[usize] {
        &self.fullscreen_monitors
    }

    pub fn collectible_visible(&self) -> bool {
        self.effects_visible() && !self.paused() && !self.fullscreen_monitors.iter().any(|&i| {
            self.overlay.is_primary(i)
        })
    }

    fn paused(&self) -> bool {
        self.paused_fullscreen || self.indoors
    }

    /// Indoors pause, kept apart from the fullscreen flag so the two never undo each other.
    pub fn set_indoors(&mut self, on: bool) {
        if self.indoors != on {
            self.indoors = on;
            self.set_fullscreen_paused(self.paused_fullscreen);
        }
    }

    pub fn set_fullscreen_paused(&mut self, paused: bool) {
        self.paused_fullscreen = paused;
        if self.paused() || !self.effects_visible() {
            self.overlay.hide();
            self.props.hide_all();
        } else if self.props_enabled {
            self.props.show_all();
        }
    }

    pub fn refresh_theme(&mut self) {
        let next = self.theme_setting.resolve_now();
        if next != self.active_theme {
            self.active_theme = next;
            self.rolling = None;
            self.props.aim_ball(PropKind::Snowman, None);
            self.kept_ball = 0.0;
            self.surfaces.clear_all_heights();
            self.overlay.reset_particles();
            self.props.sync_starter_theme(next.prop_kind());
        }
    }

    pub fn trigger_special_event(&mut self) -> SeasonWorldEvent {
        self.refresh_theme();
        if !self.effects_visible() || self.paused() {
            return SeasonWorldEvent::PatrolClearerSpawned(self.active_theme);
        }
        let monitors = all_monitors();
        self.overlay.trigger_event(
            self.active_theme,
            &self.surfaces,
            &monitors,
            &self.fullscreen_monitors,
        );
        SeasonWorldEvent::PatrolClearerSpawned(self.active_theme)
    }

    pub fn spawn_prop(&mut self) {
        if self.paused() || !self.effects_visible() || !self.props_enabled {
            return;
        }
        let kind = self.active_theme.prop_kind();
        self.props.spawn(kind);
    }

    /// Cached here so the 60 FPS loop never touches cfg; the overlay eases into the change.
    pub fn set_snow(&mut self, profile: snow::SnowProfile) {
        self.snow = profile;
    }

    pub fn set_live_weather(&mut self, kind: crate::weather::LiveWeatherKind, reduced_motion: bool) {
        self.overlay.fx.live_weather = kind;
        self.overlay.fx.reduced_motion = reduced_motion;
    }

    pub fn stamp_paw_print(&mut self, x: f32, y: f32, facing_right: bool) {
        self.overlay.stamp_paw_print(x, y, facing_right, self.active_theme);
    }

    pub fn clear_ledges(&mut self) {
        self.surfaces.clear_all_heights();
    }

    pub fn handle_event(&mut self, ev: &WinEvent, events: &mut Vec<SeasonWorldEvent>) {
        if !self.effects_visible() || !self.props_enabled || self.paused() {
            return;
        }
        if let Some(ev_out) = self.props.handle_event(ev, &self.surfaces.ledges) {
            if matches!(ev_out, SeasonWorldEvent::FireworkLaunched) {
                self.overlay.burst_fireworks_at(
                    ev_out_x_hint(&self.props, ev.hwnd),
                    ev_out_y_hint(&self.props, ev.hwnd),
                );
            }
            events.push(ev_out);
        }
    }

    /// The overlay is click-through, so scooping polls the global mouse button instead of
    /// window messages. A left-click within the snow band on top of a window/taskbar edge
    /// scoops that snow; every SCOOPS_PER_BALL scoops spawn a snowball at the cursor.
    /// Snowball rolling: press on snowy edge, hold and drag along snowy ledges — the ball
    /// picks up snow and grows. Release a full ball (100%) on a started snowman to add it, or
    /// anywhere else to drop it; 3 balls make a snowman. An unfinished ball is kept.
    fn poll_snow_scoop(&mut self, events: &mut Vec<SeasonWorldEvent>) {
        let down = left_button_down();
        let was = std::mem::replace(&mut self.lmb_was_down, down);
        let (cx, cy) = crate::gfx::layered_window::cursor_pos();
        let s = crate::gfx::layered_window::monitor_for_point(cx, cy).dpi_scale();

        if down && !was && self.rolling.is_none() && self.snow_near(cx, cy, s) {
            let win = crate::gfx::layered_window::LayeredWindow::new("DesktopCatSnowball", true, true, true);
            self.rolling = Some((std::mem::take(&mut self.kept_ball), win));
        }
        let Some((size, _)) = self.rolling.as_ref() else { return };
        let mut size = *size;

        if down {
            let r = ball_radius(size, s);
            let got = self.collect_snow(cx, cy, r, s);
            if got > 0.0 {
                size += got * ROLL_GAIN;
                self.overlay.force_render = true;
            }
            if let Some((sz, win)) = self.rolling.as_mut() {
                *sz = size;
                draw_snowball(win, cx, cy, ball_radius(size, s), size.min(1.0));
            }
            self.props.aim_ball(PropKind::Snowman, (size >= 1.0).then_some((cx, cy)));
            return;
        }

        // Released.
        let Some((size, mut win)) = self.rolling.take() else { return };
        win.hide();
        let done = size >= 1.0;
        if done {
            match self.props.add_ball_at(PropKind::Snowman, cx, cy) {
                Some(true) => return events.push(SeasonWorldEvent::PropCompleted(PropKind::Snowman)),
                Some(false) => return events.push(SeasonWorldEvent::SnowballAdded),
                None => self.props.spawn_at(PropKind::Snowman, cx, cy),
            }
        } else {
            self.kept_ball = size;
        }
        events.push(SeasonWorldEvent::SnowScooped {
            progress: (size.min(1.0) * 100.0) as u32,
            spawned: done,
            x: cx,
            y: cy,
        });
    }

    /// Is there snow on a ledge right under the cursor?
    fn snow_near(&self, cx: i32, cy: i32, s: f32) -> bool {
        self.surfaces.ledges.iter().any(|l| {
            let top = l.rect.1 as f32;
            let fy = cy as f32;
            if fy < top - 62.0 * s || fy > top + 2.0 * s || !l.visible_spans.iter().any(|&(a, b)| cx >= a && cx <= b) {
                return false;
            }
            let bin = ((cx - l.rect.0) / BIN_PX_I).max(0) as usize;
            l.heightfield.iter().skip(bin.saturating_sub(3)).take(7).any(|h| *h > 0.08)
        })
    }

    fn collect_snow(&mut self, cx: i32, cy: i32, r: f32, s: f32) -> f32 {
        let fy = cy as f32;
        let mut got = 0.0;
        for l in &mut self.surfaces.ledges {
            let top = l.rect.1 as f32;
            if fy < top - 62.0 * s - r || fy > top + 12.0 * s + r {
                continue;
            }
            if !l.visible_spans.iter().any(|&(a, b)| cx >= a && cx <= b) {
                continue;
            }
            got += l.clear_span(cx as f32 - r, cx as f32 + r);
        }
        got
    }

    pub fn tick(&mut self, extra_ignore_hwnds: &[isize], events: &mut Vec<SeasonWorldEvent>) {
        let mut ignore = self.own_hwnds();
        ignore.extend_from_slice(extra_ignore_hwnds);

        // Always keep per-monitor fullscreen detection fresh (~200ms cadence)
        // even in CatOnly mode so app.rs can query `fullscreen_monitors()` reliably.
        if self.last_fs_check.elapsed() >= Duration::from_millis(200) {
            self.last_fs_check = Instant::now();
            self.fullscreen_monitors = fullscreen_monitor_indices(&ignore);
        }

        if !self.effects_visible() || self.paused() {
            self.rolling = None;
            self.props.aim_ball(PropKind::Snowman, None);
            self.overlay.hide();
            self.props.hide_all();
            return;
        }

        let monitors = all_monitors();
        let allowed = overlay::filter_monitor_indices(&monitors, &self.monitor_filter);
        let mut effective_excluded = self.fullscreen_monitors.clone();
        for idx in 0..monitors.len() {
            if !allowed.contains(&idx) && !effective_excluded.contains(&idx) {
                effective_excluded.push(idx);
            }
        }
        let excluded_rects: Vec<(i32, i32, i32, i32)> = effective_excluded
            .iter()
            .filter_map(|&idx| monitors.get(idx).map(|m| m.full))
            .collect();

        self.surfaces.seed_new = self.particles_enabled && self.snow.growth > 0.0 && self.snow.density > 0.0;
        self.surfaces.maybe_scan(&ignore, &excluded_rects);
        if self.surfaces.track_positions() {
            self.overlay.force_render = true;
        }
        if self.props_enabled && self.ledges_enabled && self.active_theme == ActiveTheme::Winter {
            self.poll_snow_scoop(events);
        } else {
            self.rolling = None;
            self.props.aim_ball(PropKind::Snowman, None);
        }

        self.overlay.tick(
            self.active_theme,
            self.snow,
            self.particles_enabled,
            self.ledges_enabled,
            self.lights_enabled,
            self.patrol_enabled,
            &mut self.surfaces,
            &monitors,
            &effective_excluded,
        );

        if self.props_enabled {
            self.props.tick(&effective_excluded, events);
        } else {
            self.props.hide_all();
        }
    }
}

fn ev_out_x_hint(props: &PropManager, hwnd: isize) -> f32 {
    props.prop_center(hwnd).map(|(x, _)| x as f32).unwrap_or(600.0)
}

fn ev_out_y_hint(props: &PropManager, hwnd: isize) -> f32 {
    props.prop_center(hwnd).map(|(_, y)| y as f32).unwrap_or(400.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn season_theme_auto_resolves_dates_and_events() {
        assert_eq!(
            SeasonTheme::Auto.resolve_for_date(NaiveDate::from_ymd_opt(2026, 12, 14).unwrap()),
            ActiveTheme::Winter
        );
        assert_eq!(
            SeasonTheme::Auto.resolve_for_date(NaiveDate::from_ymd_opt(2026, 12, 31).unwrap()),
            ActiveTheme::NewYear
        );
        assert_eq!(
            SeasonTheme::Auto.resolve_for_date(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()),
            ActiveTheme::NewYear
        );
        assert_eq!(
            SeasonTheme::Auto.resolve_for_date(NaiveDate::from_ymd_opt(2026, 10, 31).unwrap()),
            ActiveTheme::Halloween
        );
        assert_eq!(
            SeasonTheme::Auto.resolve_for_date(NaiveDate::from_ymd_opt(2026, 4, 10).unwrap()),
            ActiveTheme::Spring
        );
        assert_eq!(
            SeasonTheme::Auto.resolve_for_date(NaiveDate::from_ymd_opt(2026, 7, 15).unwrap()),
            ActiveTheme::Summer
        );
        assert_eq!(
            SeasonTheme::Auto.resolve_for_date(NaiveDate::from_ymd_opt(2026, 9, 25).unwrap()),
            ActiveTheme::Autumn
        );
    }

    #[test]
    fn occlusion_clipping_splits_and_trims_spans() {
        let spans = surfaces::subtract_occlusion(100, 700, 200, 18, &[(300, 150, 150, 200)]);
        assert_eq!(spans, vec![(100, 300), (450, 700)]);

        let full_cov = surfaces::subtract_occlusion(100, 400, 200, 18, &[(50, 100, 400, 200)]);
        assert!(full_cov.is_empty());
    }

    #[test]
    fn snowball_grows_with_collected_snow_and_caps() {
        // ~300px of half-full snow (37 bins * 0.5) should fill one ball.
        let size = 37.0 * 0.5 * super::ROLL_GAIN;
        assert!(size >= 1.0);
        assert!(super::ball_radius(0.0, 1.0) < super::ball_radius(0.5, 1.0));
        assert_eq!(super::ball_radius(5.0, 1.0), super::ball_radius(1.0, 1.0));
    }

    #[test]
    fn heightfield_accumulates_and_clears_under_plow() {
        let mut ledge = surfaces::WindowLedge::new(1, (100, 200, 160, 80), false);
        assert_eq!(ledge.heightfield.len(), 20);
        ledge.deposit(140.0, 0.8);
        assert!(ledge.heightfield[5] > 0.0);
        let sprays = ledge.clear_span(120.0, 180.0);
        assert!(sprays > 0.1);
        assert_eq!(ledge.heightfield[5], 0.0);
    }

    #[test]
    fn prop_three_stage_stacking_completes() {
        let mut p = props::PropData::new(1, PropKind::Snowman, 100, 500);
        assert_eq!(p.stage, 1);
        assert!(!p.can_merge_stage(&props::PropData::new(2, PropKind::Sandcastle, 100, 500)));
        let other = props::PropData::new(2, PropKind::Snowman, 110, 505);
        assert!(p.can_merge_stage(&other));
        assert!(!p.advance_merge()); // stage 2
        assert_eq!(p.stage, 2);
        assert!(p.advance_merge()); // stage 3 complete!
        assert_eq!(p.stage, 3);
        assert!(!p.can_merge_stage(&other));
    }

    #[test]
    fn rect_covers_monitor_detects_fullscreen_and_rejects_maximized() {
        use crate::gfx::layered_window::rect_covers_monitor;

        let mon0 = (0, 0, 1920, 1080);
        let mon1 = (1920, 0, 2560, 1440);

        // Exact fullscreen
        assert!(rect_covers_monitor((0, 0, 1920, 1080), mon0));
        // Borderless fullscreen with 2px inset
        assert!(rect_covers_monitor((2, 2, 1916, 1076), mon0));
        // Borderless fullscreen with 4px inset (boundary)
        assert!(rect_covers_monitor((4, 4, 1912, 1072), mon0));
        // Slightly oversized / multi-monitor spanning fullscreen
        assert!(rect_covers_monitor((-8, -8, 1936, 1096), mon0));
        // Secondary monitor exact fullscreen
        assert!(rect_covers_monitor((1920, 0, 2560, 1440), mon1));
        assert!(!rect_covers_monitor((1920, 0, 2560, 1440), mon0));

        // Maximized window with 40px or 48px taskbar is NOT fullscreen
        assert!(!rect_covers_monitor((0, 0, 1920, 1040), mon0));
        assert!(!rect_covers_monitor((0, 0, 1920, 1032), mon0));
        // Maximized with top/left taskbar is NOT fullscreen
        assert!(!rect_covers_monitor((0, 40, 1920, 1040), mon0));
        assert!(!rect_covers_monitor((64, 0, 1856, 1080), mon0));

        // Normal small window is NOT fullscreen
        assert!(!rect_covers_monitor((120, 80, 1024, 768), mon0));
        // Zero/degenerate rects are NOT fullscreen
        assert!(!rect_covers_monitor((0, 0, 0, 1080), mon0));
        assert!(!rect_covers_monitor((0, 0, 1920, 1080), (0, 0, 0, 0)));
    }

    #[test]
    fn surface_tracker_prunes_ledges_on_fullscreen_monitors() {
        let mut tracker = surfaces::SurfaceTracker::new();
        tracker
            .ledges
            .push(surfaces::WindowLedge::new(10, (100, 200, 600, 400), false));
        tracker
            .ledges
            .push(surfaces::WindowLedge::new(20, (2100, 250, 500, 300), false));

        // Mark monitor 0 (0, 0, 1920, 1080) as fullscreen
        tracker.prune_excluded(&[(0, 0, 1920, 1080)]);
        assert_eq!(tracker.ledges.len(), 1);
        assert_eq!(tracker.ledges[0].hwnd, 20);
    }

    #[test]
    fn day_night_monitor_filter_and_blacklist_helpers() {
        use crate::gfx::layered_window::MonitorRect;
        assert!(overlay::lights_active_for_hour(false, 12));
        assert!(!overlay::lights_active_for_hour(true, 12));
        assert!(overlay::lights_active_for_hour(true, 19));
        assert!(overlay::lights_active_for_hour(true, 3));

        let mons = vec![
            MonitorRect { full: (0, 0, 1920, 1080), work: (0, 0, 1920, 1040), is_primary: true },
            MonitorRect { full: (1920, 0, 2560, 1440), work: (1920, 0, 2560, 1400), is_primary: false },
        ];
        assert_eq!(overlay::filter_monitor_indices(&mons, "all"), vec![0, 1]);
        assert_eq!(overlay::filter_monitor_indices(&mons, "primary"), vec![0]);
        assert_eq!(overlay::filter_monitor_indices(&mons, "secondary"), vec![1]);
        assert_eq!(overlay::filter_monitor_indices(&mons, "2"), vec![1]);

        assert_eq!(
            surfaces::parse_app_blacklist("OBS64.exe, blender ; vlc.EXE\n"),
            vec!["obs64", "blender", "vlc"]
        );
    }

    #[test]
    fn snow_off_suppresses_bank_growth_and_precipitation() {
        let mut ledge = surfaces::WindowLedge::new(1, (0, 200, 320, 40), false);
        ledge.visible_spans = vec![(0, 320)];
        let off = snow::SnowProfile::preset("off").unwrap();
        off.advance_bank(&mut ledge, 60.0, false);
        assert!(ledge.heightfield.iter().all(|&h| h == 0.0));
        assert!(!overlay::precipitation_allowed(false, 100.0));
        assert!(!overlay::precipitation_allowed(true, 0.0));
        assert!(overlay::precipitation_allowed(true, 55.0));
    }
}


#[cfg(target_os = "windows")]
fn left_button_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 }
}

#[cfg(not(target_os = "windows"))]
fn left_button_down() -> bool {
    false
}
