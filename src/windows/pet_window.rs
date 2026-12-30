use std::collections::VecDeque;
use std::time::{Duration, Instant};

use chrono::Timelike;
use rand::Rng;
use tiny_skia::Pixmap;

use crate::gfx::layered_window::{
    all_monitors, cursor_pos, double_click_time_ms, monitor_for_point, primary_monitor,
    virtual_screen_rect, CursorShape, LayeredWindow, MonitorRect, WinEvent, WinEventKind,
};
use crate::gfx::Canvas;
use crate::sprites::{
    compute_pose, draw_character, PoseContext, SpriteLibrary, BASE, FLOOR, PAD,
};
use crate::windows::WindowAction;

pub(crate) mod feelings;
use feelings::{Character, Feeling};

pub const GRAVITY: f32 = 2300.0;
pub const THROW_MAX: f32 = 3200.0;
pub const AIR_DRAG: f32 = 0.35;
pub const WALL_BOUNCE: f32 = 0.72;
pub const CEIL_BOUNCE: f32 = 0.60;
pub const FLOOR_BOUNCE: f32 = 0.38;
pub const FLOOR_FRICTION: f32 = 0.75;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PetState {
    Idle,
    WalkRight,
    WalkLeft,
    Dragged,
    Falling,
    Working,
    Success,
    Sleep,
    Sad,
    Dance,
    Cool,
    Push,
    Eat,
    Drink,
    Play,
    Yawn,
    /// Trick "Sitz".
    Sit,
}

impl PetState {
    pub fn as_sprite_state(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::WalkRight => "walk_right",
            Self::WalkLeft => "walk_left",
            Self::Dragged => "dragged",
            Self::Falling => "falling",
            Self::Working => "working",
            Self::Success => "success",
            Self::Sleep => "sleep",
            Self::Sad => "sad",
            Self::Dance => "dance",
            Self::Cool => "cool",
            Self::Push => "push",
            Self::Eat => "eat",
            Self::Drink => "drink",
            Self::Play => "play",
            Self::Yawn => "yawn",
            Self::Sit => "sit",
        }
    }

    pub fn is_moving(self) -> bool {
        matches!(
            self,
            Self::WalkRight | Self::WalkLeft | Self::Dragged | Self::Falling
        )
    }

    pub fn is_active_anim(self) -> bool {
        !matches!(self, Self::Idle | Self::Sleep)
    }
}

/// Who stands next to the main pet. `id` is the pets row, or `GUEST` for a visitor from another PC.
pub struct Companion {
    pub id: i64,
    pub species: String,
    pub stage_k: f32,
    pub egg: Option<f32>,
    pub(crate) character: Character,
}
pub const GUEST: i64 = -1;

#[derive(Debug, Clone)]
pub struct PetPhysics {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub scale: f32,
    pub monitor_dpi_scale: f32,
    pub facing: i8,
    pub state: PetState,
    pub anim_t: f32,
    pub wander_timer: f32,
    pub wander_target: Option<(f32, f32, bool)>,
    pub state_timer: f32,
    pub pet_meter: f32,
    pub last_pet_at: Option<Instant>,
    pub pet_hearts_until: Option<Instant>,
    pub pet_wave_until: Option<Instant>,
    pub pet_tilt_sign: f32,
    pub landing_squash_t: f32,
    pub landing_squash_amp: f32,
    pub care_avg: f32,
    pub sleep_override: bool,
    pub working_until: Option<Instant>,
    pub bed_dock: Option<(i32, i32)>,
    /// Length of the current timed reaction (for one-shot poses like a yawn).
    pub reaction_len: f32,
    /// Life-stage drawing scale (shown / target); 1.0 for adults.
    pub stage_k: f32,
    pub stage_target: f32,
    /// Some(progress through the egg stage) while the pet is still an egg.
    pub egg: Option<f32>,
    /// Kylie is visiting a friend: her little suitcase holds her place and speaks for her.
    pub away: bool,
    /// Learned character, -1 (very lazy) to 1 (very playful): less or more walking and napping.
    pub lively: f32,
    character: Character,
    expression: Option<(Feeling, f32)>,
    /// Low energy in the life sim: yawns more often.
    pub tired: bool,
    /// cfg ui.reduced_motion: the egg stands still.
    pub reduced_motion: bool,
    /// Window top she stands on or falls towards: (feet y, left end, right end) on screen.
    pub floor: Option<(f32, f32, f32)>,
    /// The app moves her itself (hiding, a prank): no gravity, no wandering.
    pub hold: bool,
}

impl PetPhysics {
    fn needs_fast_frames(&self, now: Instant) -> bool {
        self.state.is_active_anim()
            || (!self.reduced_motion && self.expression.is_some_and(|(_, since)| self.anim_t - since < 5.0))
            || self.stage_k != self.stage_target
            || (self.egg.is_some() && !self.reduced_motion && self.anim_t % 7.0 < 0.9)
            || self.pet_hearts_until.is_some_and(|until| now < until)
            || self.pet_wave_until.is_some_and(|until| now < until)
            || self.landing_squash_t > 0.001
    }

    pub fn new(x: f32, y: f32, scale: f32) -> Self {
        let mut rng = rand::thread_rng();
        Self {
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            scale: scale.clamp(0.5, 3.0),
            monitor_dpi_scale: 1.0,
            facing: 1,
            state: PetState::Idle,
            anim_t: 0.0,
            wander_timer: rng.gen_range(8.0..18.0),
            wander_target: None,
            state_timer: 0.0,
            pet_meter: 0.0,
            last_pet_at: None,
            pet_hearts_until: None,
            pet_wave_until: None,
            pet_tilt_sign: 1.0,
            landing_squash_t: 0.0,
            landing_squash_amp: 0.0,
            care_avg: 100.0,
            sleep_override: false,
            working_until: None,
            bed_dock: None,
            reaction_len: 0.0,
            stage_k: 1.0,
            stage_target: 1.0,
            egg: None,
            away: false,
            lively: 0.0,
            character: Character::default(),
            expression: None,
            tired: false,
            reduced_motion: false,
            floor: None,
            hold: false,
        }
    }

    pub fn current_squash(&self) -> f32 {
        if self.landing_squash_t <= 0.001 || self.landing_squash_amp <= 0.01 {
            return 0.0;
        }
        let u = (0.45 - self.landing_squash_t).max(0.0);
        let damped = (u * std::f32::consts::PI * 5.2).cos() * (-u * 6.5).exp();
        (self.landing_squash_amp * damped).clamp(-0.35, 1.0)
    }

    pub fn effective_scale_for(mon: &MonitorRect, scale: f32) -> f32 {
        (scale * mon.dpi_scale()).clamp(0.5, 4.0)
    }

    pub fn effective_scale(&self) -> f32 {
        (self.scale * self.monitor_dpi_scale).clamp(0.5, 4.0)
    }

    pub fn window_size(&self) -> i32 {
        ((BASE + PAD * 2.0) * self.effective_scale())
            .round()
            .max(48.0) as i32
    }

    pub fn head_anchor(&self) -> (i32, i32) {
        let eff = self.effective_scale();
        let w = self.window_size();
        // Head top (48 in base coords) scaled around the feet; exactly 48 at stage_k == 1.
        let head = if self.stage_k == 1.0 { 48.0 } else { PAD + FLOOR - (PAD + FLOOR - 48.0) * self.stage_k };
        (
            self.x.round() as i32 + w / 2,
            self.y.round() as i32 + (head * eff).round() as i32,
        )
    }

    /// New life stage from the game. `snap` skips the ~2 s grow animation (first load, reduced motion).
    pub fn set_stage(&mut self, k: f32, egg: Option<f32>, snap: bool) {
        self.stage_target = k;
        self.egg = egg;
        if snap {
            self.stage_k = k;
        }
    }

    /// An egg or a suitcase: nothing here can walk, hide or do tricks.
    pub fn still(&self) -> bool {
        self.egg.is_some() || self.away
    }

    /// Moves the shown size towards the stage size over about 2 s; returns true while animating.
    pub fn step_stage(&mut self, dt: f32) -> bool {
        let d = self.stage_target - self.stage_k;
        if d == 0.0 {
            return false;
        }
        // Ease-out: ~90 % of the way after 1 s, settled after about 2 s. Snaps exactly onto the target.
        self.stage_k = if d.abs() < 0.002 { self.stage_target } else { self.stage_k + d * (dt * 2.5).min(1.0) };
        true
    }

    pub fn ground_y(mon: &MonitorRect, scale: f32) -> f32 {
        let eff = Self::effective_scale_for(mon, scale);
        (mon.work.1 + mon.work.3) as f32 - (FLOOR + PAD) * eff
    }

    fn ground_y_with_dpi(mon: &MonitorRect, scale: f32, dpi_scale: f32) -> f32 {
        let eff = (scale * dpi_scale).clamp(0.5, 4.0);
        (mon.work.1 + mon.work.3) as f32 - (FLOOR + PAD) * eff
    }

    pub fn x_bounds(
        monitors: &[MonitorRect],
        cur_mon: &MonitorRect,
        multi_monitor: bool,
        scale: f32,
    ) -> (f32, f32) {
        let eff = Self::effective_scale_for(cur_mon, scale);
        let w = (BASE + PAD * 2.0) * eff;
        let pad_s = PAD * eff;
        if multi_monitor && monitors.len() > 1 {
            let (vx, _, vw, _) = virtual_screen_rect();
            let left = vx as f32 - pad_s;
            let right = (vx + vw) as f32 - w + pad_s;
            (left, right.max(left))
        } else {
            let left = cur_mon.work.0 as f32 - pad_s;
            let right = (cur_mon.work.0 + cur_mon.work.2) as f32 - w + pad_s;
            (left, right.max(left))
        }
    }

    pub fn look_offset(&self, cur_x: i32, cur_y: i32) -> (f32, f32) {
        let eff = self.effective_scale();
        let cx = self.x + self.window_size() as f32 * 0.5;
        let hy = self.y + 100.0 * eff;
        let denom = (260.0 * eff).max(40.0);
        let mut lx = ((cur_x as f32 - cx) / denom).clamp(-1.0, 1.0);
        if self.facing < 0 {
            lx = -lx;
        }
        let ly = ((cur_y as f32 - hy) / denom).clamp(-1.0, 1.0);
        (lx, ly)
    }

    pub fn ear_droop(&self) -> f32 {
        if self.care_avg >= 40.0 {
            0.0
        } else {
            ((40.0 - self.care_avg) / 40.0).clamp(0.0, 1.0)
        }
    }

    pub fn step_falling(
        &mut self,
        dt: f32,
        x_min: f32,
        x_max: f32,
        top_y: f32,
        ground_y: f32,
    ) -> bool {
        let mut bounced = false;
        self.landing_squash_t = (self.landing_squash_t - dt).max(0.0);
        let drag = (1.0 - AIR_DRAG * dt).max(0.0);
        self.vx *= drag;
        self.vy = (self.vy + GRAVITY * dt).min(THROW_MAX);
        self.vx = self.vx.clamp(-THROW_MAX, THROW_MAX);

        self.x += self.vx * dt;
        self.y += self.vy * dt;

        if self.x < x_min {
            self.x = x_min;
            self.vx = self.vx.abs() * WALL_BOUNCE;
            bounced = true;
        } else if self.x > x_max {
            self.x = x_max;
            self.vx = -self.vx.abs() * WALL_BOUNCE;
            bounced = true;
        }

        if self.y < top_y {
            self.y = top_y;
            self.vy = self.vy.abs() * CEIL_BOUNCE;
            bounced = true;
        }

        if self.y >= ground_y {
            self.y = ground_y;
            let impact = self.vy.abs();
            if impact > 260.0 {
                self.vy = -impact * FLOOR_BOUNCE;
                self.vx *= FLOOR_FRICTION;
                self.landing_squash_amp = (impact / 1100.0).clamp(0.35, 1.0);
                self.landing_squash_t = 0.45;
                bounced = true;
            } else {
                self.vx = 0.0;
                self.vy = 0.0;
                self.state = PetState::Idle;
                self.state_timer = 0.0;
                self.landing_squash_amp = (impact / 380.0).clamp(0.28, 0.78);
                self.landing_squash_t = 0.45;
            }
        }

        if self.vx.abs() > 40.0 {
            self.facing = if self.vx >= 0.0 { 1 } else { -1 };
        }
        bounced
    }

    pub fn step_autonomous(
        &mut self,
        dt: f32,
        x_min: f32,
        x_max: f32,
        ground_y: f32,
        allow_wander: bool,
        hour: u32,
    ) {
        self.anim_t += dt;
        self.landing_squash_t = (self.landing_squash_t - dt).max(0.0);
        self.pet_meter = (self.pet_meter - dt * 22.0).max(0.0);

        if let Some(until) = self.working_until {
            if Instant::now() >= until {
                self.working_until = None;
                if matches!(self.state, PetState::Working | PetState::Success) {
                    self.state = PetState::Idle;
                }
            }
        }

        match self.state {
            PetState::Dragged | PetState::Working | PetState::Falling => return,
            PetState::Eat => {
                self.state_timer -= dt;
                if self.state_timer <= 0.0 {
                    // A sip of water after eating, sometimes.
                    if rand::thread_rng().gen::<f32>() < 0.35 {
                        self.set_reaction(PetState::Drink, 2.0);
                    } else {
                        self.state = PetState::Idle;
                    }
                }
                return;
            }
            PetState::Success
            | PetState::Dance
            | PetState::Cool
            | PetState::Push
            | PetState::Sad
            | PetState::Drink
            | PetState::Play
            | PetState::Yawn
            | PetState::Sit => {
                self.state_timer -= dt;
                if self.state_timer <= 0.0 {
                    self.state = PetState::Idle;
                }
                return;
            }
            PetState::Sleep => {
                if !self.sleep_override {
                    self.state_timer -= dt;
                    if self.state_timer <= 0.0 {
                        self.state = PetState::Idle;
                    }
                }
                return;
            }
            PetState::WalkLeft | PetState::WalkRight => {
                if let Some((tx, ty, go_to_bed)) = self.wander_target {
                    let dx = tx - self.x;
                    let dy = ty - self.y;
                    let dist = (dx * dx + dy * dy).sqrt();
                    let speed = 115.0 * self.effective_scale() * self.pace();
                    if dist <= speed * dt + 4.0 {
                        self.x = tx.clamp(x_min, x_max);
                        self.y = ty;
                        self.wander_target = None;
                        if go_to_bed {
                            let mut rng = rand::thread_rng();
                            self.state = PetState::Sleep;
                            self.state_timer = rng.gen_range(120.0..240.0);
                        } else {
                            self.state = PetState::Idle;
                        }
                    } else {
                        self.x = (self.x + (dx / dist) * speed * dt).clamp(x_min, x_max);
                        self.y += (dy / dist) * speed * dt;
                        self.facing = if dx >= 0.0 { 1 } else { -1 };
                        self.state = if self.facing >= 0 {
                            PetState::WalkRight
                        } else {
                            PetState::WalkLeft
                        };
                    }
                } else {
                    self.state = PetState::Idle;
                }
                return;
            }
            PetState::Idle => {
                let near_bed = self
                    .bed_dock
                    .map(|(bx, by)| {
                        (self.x - bx as f32).abs() < 40.0 && (self.y - by as f32).abs() < 40.0
                    })
                    .unwrap_or(false);
                if !near_bed && (self.y - ground_y).abs() > 2.0 {
                    self.state = PetState::Falling;
                    self.vy = 0.0;
                    return;
                }
            }
        }

        // An egg does not walk around.
        if !allow_wander || self.still() {
            return;
        }

        self.wander_timer -= dt;
        if self.wander_timer <= 0.0 {
            let mut rng = rand::thread_rng();
            self.wander_timer = rng.gen_range(15.0..32.0) * (1.0 - 0.3 * self.lively);
            let night = !(7..22).contains(&hour);
            if (night || self.tired) && rng.gen::<f32>() < 0.25 {
                self.set_reaction(PetState::Yawn, 1.8);
                return;
            }
            let has_bed = self.bed_dock.is_some();
            let sleep_prob = match (night, has_bed) {
                (false, true) => 0.40,
                (false, false) => 0.28,
                (true, true) => 0.70,
                (true, false) => 0.60,
            };

            if rng.gen::<f32>() < sleep_prob * (1.0 - 0.35 * self.lively) {
                if let Some((bx, by)) = self.bed_dock {
                    let zone = 250.0 * self.effective_scale();
                    if (self.x - bx as f32).abs() <= zone && (self.y - by as f32).abs() <= 400.0 {
                        self.wander_target = Some((bx as f32, by as f32, true));
                        self.state = if bx as f32 >= self.x {
                            PetState::WalkRight
                        } else {
                            PetState::WalkLeft
                        };
                        return;
                    }
                }
                let nest = self.character.resting_x(x_min, x_max);
                if self.character.id != 0 && self.floor.is_none()
                    && (24.0..450.0 * self.effective_scale()).contains(&(nest - self.x).abs()) {
                    self.wander_target = Some((nest, ground_y, true));
                    self.state = if nest >= self.x { PetState::WalkRight } else { PetState::WalkLeft };
                    return;
                }
                self.state = PetState::Sleep;
                self.state_timer = rng.gen_range(120.0..240.0);
                return;
            }

            if (x_max - x_min) > 80.0 {
                let eff = self.effective_scale();
                let delta = rng.gen_range(120.0..380.0)
                    * eff
                    * if rng.gen_bool(0.5) { 1.0 } else { -1.0 };
                let tx = (self.x + delta).clamp(x_min, x_max);
                if (tx - self.x).abs() > 24.0 {
                    self.wander_target = Some((tx, ground_y, false));
                    self.state = if tx >= self.x {
                        PetState::WalkRight
                    } else {
                        PetState::WalkLeft
                    };
                }
            }
        }
    }

    pub fn set_reaction(&mut self, state: PetState, secs: f32) {
        self.wander_target = None;
        self.state = state;
        self.state_timer = secs.max(0.5);
        self.reaction_len = self.state_timer;
    }

    pub fn set_sleep_override(&mut self, sleep: bool) {
        self.sleep_override = sleep;
        if sleep {
            self.wander_target = None;
            self.state = PetState::Sleep;
            self.state_timer = 3600.0;
        } else if self.state == PetState::Sleep {
            self.state = PetState::Idle;
        }
    }

    pub fn set_working(&mut self, secs: f32) {
        self.state = PetState::Working;
        self.working_until = Some(Instant::now() + Duration::from_secs_f32(secs));
    }

    pub fn register_pet_motion(&mut self, dist_px: f32) -> bool {
        let clamped = dist_px.clamp(2.0, 60.0);
        self.pet_meter += clamped;
        let now = Instant::now();
        if self.pet_meter > 85.0 {
            let cooldown_ok = self
                .last_pet_at
                .map(|t| now.duration_since(t).as_secs_f32() >= 3.5)
                .unwrap_or(true);
            if cooldown_ok {
                self.pet_meter = 0.0;
                self.last_pet_at = Some(now);
                self.pet_hearts_until = Some(now + Duration::from_secs_f32(2.6));
                if !self.reduced_motion && rand::thread_rng().gen_bool(0.65) {
                    self.pet_wave_until = Some(now + Duration::from_secs_f32(1.45));
                }
                return true;
            }
        }
        false
    }

    fn lean_into_hand(&mut self, hand_x: i32) {
        // The entire sprite is mirrored when facing left. Keep the lean in
        // local coordinates so the top of her head always meets the hand.
        let half = self.window_size() as f32 * 0.5;
        let side = ((hand_x as f32 - self.x - half) / (half * 0.36)).clamp(-1.0, 1.0);
        self.pet_tilt_sign = if self.reduced_motion { 0.0 } else if self.facing < 0 { -side } else { side };
    }
}

pub struct PetWindow {
    pub win: LayeredWindow,
    pub physics: PetPhysics,
    pub sprites: SpriteLibrary,
    pub character_id: String,
    pub worn: Vec<String>,
    pub auto_worn: Vec<String>,
    pub always_on_top: bool,
    pub multi_monitor: bool,
    pub ghost_mode: bool,
    pub opacity: f32,
    pub visible_enabled: bool,
    pub fullscreen_hidden: bool,
    pub speaking: bool,
    dragging: bool,
    drag_offset: (i32, i32),
    drag_moved: bool,
    last_hover_pos: Option<(i32, i32)>,
    vel_samples: VecDeque<(Instant, i32, i32)>,
    pending_single_click: Option<Instant>,
    /// This click only found her in hide and seek: no chat box.
    pub skip_click: bool,
    /// Mouse direction changes during this drag (shaking), and the last turning point.
    shakes: (u32, i32, i32, Instant),
    drawn_at: (i32, i32),
    last_render: Instant,
    last_tick: Instant,
    /// Last life-sim refresh (stage, energy, adopted pets); None until the first one.
    pub game_refresh: Option<Instant>,
    /// Adopted pets shown as companions next to this (main) pet: species, stage scale, egg progress.
    pub adopted: Vec<Companion>,
    /// The pets row Kylie is cross with right now.
    pub cross_with: Option<i64>,
    pub(crate) bond_revision: u64,
}

impl PetWindow {
    pub fn new(
        character_id: &str,
        scale: f32,
        opacity: f32,
        always_on_top: bool,
        multi_monitor: bool,
        ghost_mode: bool,
        saved_pos: Option<(i32, i32)>,
        sprites: SpriteLibrary,
    ) -> Self {
        let mon = match saved_pos {
            Some((sx, sy)) => monitor_for_point(sx, sy),
            None => primary_monitor(),
        };
        let clamped_scale = scale.clamp(0.5, 3.0);
        let eff_scale = PetPhysics::effective_scale_for(&mon, clamped_scale);
        let size = ((BASE + PAD * 2.0) * eff_scale).round() as i32;
        let margin = (60.0 * mon.dpi_scale()).round() as i32;
        let default_x = mon.work.0 + mon.work.2 - size - margin;
        let default_y = PetPhysics::ground_y(&mon, clamped_scale).round() as i32;
        let (sx, sy) = saved_pos.unwrap_or((default_x, default_y));

        let mut win = LayeredWindow::new("DesktopCatPet", always_on_top, ghost_mode, true);
        win.set_cursor(CursorShape::Hand);
        win.show();

        let mut physics = PetPhysics::new(sx as f32, sy as f32, clamped_scale);
        physics.monitor_dpi_scale = mon.dpi_scale();

        Self {
            win,
            physics,
            sprites,
            character_id: character_id.to_string(),
            worn: Vec::new(),
            auto_worn: Vec::new(),
            always_on_top,
            multi_monitor,
            ghost_mode,
            opacity: opacity.clamp(0.3, 1.0),
            visible_enabled: true,
            fullscreen_hidden: false,
            speaking: false,
            dragging: false,
            drag_offset: (0, 0),
            drag_moved: false,
            last_hover_pos: None,
            vel_samples: VecDeque::with_capacity(12),
            pending_single_click: None,
            skip_click: false,
            shakes: (0, 0, 0, Instant::now()),
            drawn_at: (0, 0),
            last_render: crate::ago(Duration::from_secs(1)),
            last_tick: Instant::now(),
            game_refresh: None,
            adopted: Vec::new(),
            cross_with: None,
            bond_revision: 0,
        }
    }

    pub fn set_visible(&mut self, show: bool) {
        self.visible_enabled = show;
        if show && !self.fullscreen_hidden {
            self.win.show();
            self.render();
        } else {
            self.win.hide();
        }
    }

    /// Immediately hides or restores the pet for fullscreen protection without
    /// mutating the user's `visible_enabled` preference.
    pub fn set_fullscreen_hidden(&mut self, hidden: bool) {
        if self.fullscreen_hidden == hidden {
            return;
        }
        self.fullscreen_hidden = hidden;
        if hidden {
            self.dragging = false;
            self.win.set_capture(false);
            self.win.hide();
        } else if self.visible_enabled {
            self.win.show();
            self.render();
        }
    }

    /// Updates automatic weather/seasonal accessories merged onto the rendered pose
    /// without mutating the user's configured `self.worn` list.
    pub fn set_weather_accessories(&mut self, auto_worn: Vec<String>) {
        if self.auto_worn != auto_worn {
            self.auto_worn = auto_worn;
            if self.visible_enabled && !self.fullscreen_hidden {
                self.render();
            }
        }
    }

    pub fn effective_worn(&self) -> Vec<String> {
        let mut merged = self.worn.clone();
        for acc in &self.auto_worn {
            if !merged.contains(acc) {
                merged.push(acc.clone());
            }
        }
        merged
    }

    pub fn set_topmost(&mut self, topmost: bool) {
        self.always_on_top = topmost;
        self.win.set_topmost(topmost);
    }

    pub fn set_ghost_mode(&mut self, ghost: bool) {
        self.ghost_mode = ghost;
        self.win.set_click_through(ghost);
    }

    pub fn handle_event(&mut self, ev: &WinEvent, actions: &mut Vec<WindowAction>) {
        if ev.hwnd != self.win.id() {
            return;
        }
        match ev.kind {
            WinEventKind::LeftDown { gx, gy, .. } => {
                self.dragging = true;
                self.drag_moved = false;
                self.drag_offset = (
                    gx - self.physics.x.round() as i32,
                    gy - self.physics.y.round() as i32,
                );
                self.vel_samples.clear();
                self.vel_samples.push_back((Instant::now(), gx, gy));
                self.shakes = (0, 0, gx, Instant::now());
                self.win.set_capture(true);
                self.win.set_cursor(CursorShape::ClosedHand);
                self.physics.state = PetState::Dragged;
                self.physics.wander_target = None;
                self.physics.vx = 0.0;
                self.physics.vy = 0.0;
            }
            WinEventKind::MouseMove { gx, gy, .. } => {
                if self.dragging {
                    let nx = gx - self.drag_offset.0;
                    let ny = gy - self.drag_offset.1;
                    if (nx as f32 - self.physics.x).abs() > 3.0
                        || (ny as f32 - self.physics.y).abs() > 3.0
                    {
                        self.drag_moved = true;
                    }
                    self.physics.x = nx as f32;
                    self.physics.y = ny as f32;
                    if shaken(&mut self.shakes, gx) {
                        actions.push(WindowAction::Shaken);
                    }
                    let now = Instant::now();
                    self.vel_samples.push_back((now, gx, gy));
                    while self.vel_samples.len() > 8 {
                        self.vel_samples.pop_front();
                    }
                } else {
                    if let Some((lx, ly)) = self.last_hover_pos {
                        let dx = (gx - lx) as f32;
                        let dy = (gy - ly) as f32;
                        let d = (dx * dx + dy * dy).sqrt();
                        if d >= 2.0 && self.physics.register_pet_motion(d) {
                            self.physics.lean_into_hand(gx);
                            actions.push(WindowAction::Petted);
                        }
                    }
                    self.last_hover_pos = Some((gx, gy));
                }
            }
            WinEventKind::MouseLeave => {
                self.last_hover_pos = None;
            }
            WinEventKind::LeftUp { .. } => {
                if self.dragging {
                    self.dragging = false;
                    self.win.set_capture(false);
                    self.win.set_cursor(CursorShape::Hand);
                    let found = std::mem::take(&mut self.skip_click);
                    if self.drag_moved {
                        let (vx, vy) = self.compute_release_velocity();
                        self.physics.vx = vx;
                        self.physics.vy = vy;
                        if vx.hypot(vy) > 2400.0 {
                            actions.push(WindowAction::Thrown);
                        }
                        let half = self.physics.window_size() / 2;
                        let mon = monitor_for_point(
                            self.physics.x.round() as i32 + half,
                            self.physics.y.round() as i32 + half,
                        );
                        self.physics.monitor_dpi_scale = mon.dpi_scale();
                        let gy = PetPhysics::ground_y(&mon, self.physics.scale);
                        if self.physics.y < gy - 4.0 || vx.abs() > 80.0 || vy.abs() > 80.0 {
                            self.physics.state = PetState::Falling;
                        } else {
                            self.physics.y = gy;
                            self.physics.state = PetState::Idle;
                        }
                        actions.push(WindowAction::MovedCat(
                            self.physics.x.round() as i32,
                            self.physics.y.round() as i32,
                        ));
                    } else {
                        self.physics.state = PetState::Idle;
                        self.pending_single_click = (!found).then(Instant::now);
                    }
                }
            }
            WinEventKind::LeftDoubleClick { .. } => {
                self.pending_single_click = None;
                self.dragging = false;
                self.win.set_capture(false);
                self.physics.set_reaction(PetState::Dance, 2.8);
                actions.push(WindowAction::DoubleClickedCat);
            }
            WinEventKind::RightUp { gx, gy, .. } => {
                actions.push(WindowAction::OpenContextMenu {
                    screen_x: gx,
                    screen_y: gy,
                });
            }
            WinEventKind::Wheel {
                delta, ctrl, shift, ..
            } => {
                if ctrl || shift {
                    let step = if delta > 0 { 0.05 } else { -0.05 };
                    let half = self.physics.window_size() / 2;
                    let m = monitor_for_point(
                        self.physics.x.round() as i32 + half,
                        self.physics.y.round() as i32 + half,
                    );
                    self.physics.monitor_dpi_scale = m.dpi_scale();
                    let old_ground = PetPhysics::ground_y(&m, self.physics.scale);
                    let was_grounded = (self.physics.y - old_ground).abs() < 6.0;
                    self.physics.scale = (self.physics.scale + step).clamp(0.5, 3.0);
                    if was_grounded {
                        self.physics.y = PetPhysics::ground_y(&m, self.physics.scale);
                    }
                    actions.push(WindowAction::ScaleChanged(self.physics.scale));
                }
            }
            _ => {}
        }
    }

    fn compute_release_velocity(&self) -> (f32, f32) {
        if self.vel_samples.len() < 2 {
            return (0.0, 0.0);
        }
        let now = Instant::now();
        let old = self
            .vel_samples
            .iter()
            .find(|(t, _, _)| now.duration_since(*t).as_secs_f32() <= 0.14)
            .or_else(|| self.vel_samples.front());
        let latest = self.vel_samples.back();
        if let (Some((t0, x0, y0)), Some((t1, x1, y1))) = (old, latest) {
            let dt = t1.duration_since(*t0).as_secs_f32();
            if dt > 0.008 {
                let vx = ((x1 - x0) as f32 / dt).clamp(-THROW_MAX, THROW_MAX);
                let vy = ((y1 - y0) as f32 / dt).clamp(-THROW_MAX, THROW_MAX);
                return (vx, vy);
            }
        }
        (0.0, 0.0)
    }

    pub(crate) fn animating(&self, now: Instant) -> bool {
        self.visible_enabled && !self.fullscreen_hidden
            && (self.dragging || self.speaking || self.physics.needs_fast_frames(now))
    }

    pub fn tick(&mut self, allow_wander: bool, actions: &mut Vec<WindowAction>) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32().clamp(0.001, 0.08);
        self.last_tick = now;

        if let Some(clicked_at) = self.pending_single_click {
            if now.duration_since(clicked_at).as_millis() as u64 >= double_click_time_ms() {
                self.pending_single_click = None;
                actions.push(WindowAction::ClickedCat);
            }
        }

        if !self.visible_enabled || self.fullscreen_hidden {
            return;
        }

        // Single-screen movement only needs the work area under this pet.
        let monitors = if self.multi_monitor { all_monitors() } else { Vec::new() };
        let half = self.physics.window_size() / 2;
        let cur_mon = monitor_for_point(
            self.physics.x.round() as i32 + half,
            self.physics.y.round() as i32 + half,
        );

        // Smoothly track the current monitor's DPI scale (e.g. 1.0 on 1080p <-> 1.72 on 4K)
        let target_dpi = cur_mon.dpi_scale();
        if (self.physics.monitor_dpi_scale - target_dpi).abs() > 0.002 {
            let old_size = self.physics.window_size() as f32;
            let old_ground = PetPhysics::ground_y_with_dpi(
                &cur_mon,
                self.physics.scale,
                self.physics.monitor_dpi_scale,
            );
            let was_grounded = !self.dragging
                && self.physics.state != PetState::Falling
                && (self.physics.y - old_ground).abs() < 6.0;
            let blend = (dt * 12.0).clamp(0.15, 1.0);
            self.physics.monitor_dpi_scale +=
                (target_dpi - self.physics.monitor_dpi_scale) * blend;
            if (self.physics.monitor_dpi_scale - target_dpi).abs() <= 0.003 {
                self.physics.monitor_dpi_scale = target_dpi;
            }
            let new_size = self.physics.window_size() as f32;
            let delta_half = (new_size - old_size) * 0.5;
            self.physics.x -= delta_half;
            if self.dragging {
                self.drag_offset.0 += delta_half.round() as i32;
                self.drag_offset.1 += delta_half.round() as i32;
            } else if was_grounded {
                self.physics.y = PetPhysics::ground_y_with_dpi(
                    &cur_mon,
                    self.physics.scale,
                    self.physics.monitor_dpi_scale,
                );
            }
        }

        let (mut x_min, mut x_max) =
            PetPhysics::x_bounds(&monitors, &cur_mon, self.multi_monitor, self.physics.scale);
        let mut gy = PetPhysics::ground_y_with_dpi(
            &cur_mon,
            self.physics.scale,
            self.physics.monitor_dpi_scale,
        );
        let top_y = cur_mon.work.1 as f32 - PAD * self.physics.effective_scale();

        if let Some((feet, a, b)) = self.physics.floor {
            gy = feet - (FLOOR + PAD) * self.physics.effective_scale();
            if self.physics.state != PetState::Falling {
                let half = self.physics.window_size() as f32 * 0.5;
                (x_min, x_max) = (a - half, (b - half).max(a - half));
            }
        }

        if self.physics.hold {
            self.physics.anim_t += dt;
        } else if self.physics.state == PetState::Falling {
            self.physics.anim_t += dt;
            self.physics.step_falling(dt, x_min, x_max, top_y, gy);
        } else {
            let hour = chrono::Local::now().hour();
            self.physics
                .step_autonomous(dt, x_min, x_max, gy, allow_wander, hour);
        }

        let growing = self.physics.step_stage(dt);
        let min_frame = if self.animating(now)
            || growing
            // Riding on a dragged window or moved by a game: follow without lag.
            || self.drawn_at != (self.physics.x.round() as i32, self.physics.y.round() as i32)
        {
            Duration::from_millis(if self.physics.floor.is_some() { 16 } else { 28 })
        } else {
            crate::power::resting_pet_gap(self.physics.state == PetState::Sleep)
        };
        if now.duration_since(self.last_render) < min_frame {
            return;
        }
        self.last_render = now;
        self.render();
    }

    pub fn render(&mut self) {
        if !self.visible_enabled || self.fullscreen_hidden {
            return;
        }
        let sz = self.physics.window_size().max(48) as u32;
        let Some(mut pm) = Pixmap::new(sz, sz) else {
            return;
        };

        let now = Instant::now();
        let (cx, cy) = cursor_pos();
        let look = self.physics.look_offset(cx, cy);
        let state_str = self.physics.state.as_sprite_state();

        let hearts_age = self.physics.pet_hearts_until.and_then(|u| {
            if now < u {
                Some(2.6 - u.duration_since(now).as_secs_f32())
            } else {
                None
            }
        });
        let petting_glow = if hearts_age.is_some() { 0.85 } else { 0.0 };

        let wave_angle = self.physics.pet_wave_until.and_then(|u| {
            if now < u {
                let rem = u.duration_since(now).as_secs_f32();
                let env = (rem / 0.25).min(1.0) * ((1.45 - rem) / 0.18).clamp(0.0, 1.0);
                Some((self.physics.anim_t * 14.0).sin() * 24.0 * env)
            } else {
                None
            }
        });

        let squash = self.physics.current_squash();

        // One-shot 7.0 poses need the time since they started; the classic ones keep anim_t.
        let age = match self.physics.state {
            PetState::Eat | PetState::Drink | PetState::Play | PetState::Yawn => {
                self.physics.reaction_len - self.physics.state_timer
            }
            _ => self.physics.anim_t,
        };
        // Match paw cadence to the distance covered, keeping the simulation clock unchanged.
        let walking = matches!(self.physics.state, PetState::WalkLeft | PetState::WalkRight);
        let ctx = PoseContext {
            key: state_str,
            t: self.physics.anim_t * if walking { self.physics.pace() } else { 1.0 },
            age,
            look,
            hop: 0.0,
            squash,
            hearts_age,
            happy: matches!(self.physics.state, PetState::Success | PetState::Dance),
            speaking: self.speaking,
            wave_angle,
            petting_glow,
        };

        let mut pose = compute_pose(&ctx);
        self.physics.express(&mut pose, hearts_age.is_some(), self.speaking);
        pose.accessories = self.effective_worn();
        if let Some(age) = hearts_age {
            let env = ((age / 2.6).clamp(0.0, 1.0) * std::f32::consts::PI).sin();
            pose.head_rot += env * 8.5 * self.physics.pet_tilt_sign;
        }
        let droop = self.physics.ear_droop();
        pose.ear_l -= droop * 8.0;
        pose.ear_r += droop * 8.0;

        let eff = self.physics.effective_scale();
        let mut c = Canvas::new(&mut pm);
        c.scale(eff, eff);
        c.translate(PAD, PAD);
        // The egg has its own size; everything else grows with the stage.
        if !self.physics.still() {
            crate::sprites::apply_stage_scale(&mut c, self.physics.stage_k);
        }

        let alpha = if self.ghost_mode {
            0.55
        } else {
            self.opacity
        };

        if self.physics.away {
            let t = if self.physics.reduced_motion { 0.0 } else { self.physics.anim_t };
            crate::sprites::effects::draw_suitcase(&mut c, t);
        } else if let Some(pct) = self.physics.egg {
            let t = if self.physics.reduced_motion { 0.0 } else { self.physics.anim_t };
            crate::sprites::effects::draw_egg(&mut c, t, &self.character_id, pct);
        } else if self.sprites.usable() {
            let (anim_opt, flip, _) = self.sprites.get(state_str);
            if let Some(anim) = anim_opt {
                let frame = anim.frame_at(self.physics.anim_t * 1000.0);
                let do_flip = (self.physics.facing < 0) ^ flip;
                if do_flip {
                    c.save();
                    c.translate(BASE, 0.0);
                    c.scale(-1.0, 1.0);
                    c.draw_pixmap_at(frame, 0.0, 0.0, BASE, BASE, 1.0);
                    c.restore();
                } else {
                    c.draw_pixmap_at(frame, 0.0, 0.0, BASE, BASE, 1.0);
                }
            }
        } else if self.physics.facing < 0 {
            c.save();
            c.translate(BASE, 0.0);
            c.scale(-1.0, 1.0);
            draw_character(&mut c, &mut pose, &self.character_id);
            c.restore();
        } else {
            draw_character(&mut c, &mut pose, &self.character_id);
        }

        self.win.present(
            &pm,
            self.physics.x.round() as i32,
            self.physics.y.round() as i32,
            alpha,
        );
        self.drawn_at = (self.physics.x.round() as i32, self.physics.y.round() as i32);
    }
}

/// Counts quick left-right turns of a held pet; true once per shake of six turns within 2 s.
fn shaken((turns, dir, pivot, since): &mut (u32, i32, i32, Instant), x: i32) -> bool {
    let d = x - *pivot;
    if d.signum() == *dir {
        *pivot = x; // still going the same way: the turning point moves along
    } else if d.abs() >= 45 {
        (*dir, *pivot) = (d.signum(), x);
        if since.elapsed() > Duration::from_secs(2) {
            (*turns, *since) = (0, Instant::now());
        }
        *turns += 1;
        if *turns == 6 {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eco_petting_leans_toward_the_hand_in_either_direction() {
        let mut p = PetPhysics::new(0.0, 0.0, 1.0);
        let center = p.window_size() / 2;
        for facing in [-1, 1] {
            p.facing = facing;
            p.lean_into_hand(center + 50);
            assert_eq!(p.pet_tilt_sign, facing as f32);
            p.lean_into_hand(center - 50);
            assert_eq!(p.pet_tilt_sign, -facing as f32);
        }
        p.reduced_motion = true;
        assert!(!p.register_pet_motion(60.0));
        assert!(p.register_pet_motion(60.0));
        p.lean_into_hand(center + 50);
        assert_eq!(p.pet_tilt_sign, 0.0);
        assert!(p.pet_hearts_until.is_some() && p.pet_wave_until.is_none());
    }

    #[test]
    fn eco_preserves_interactions_and_walk_speed() {
        let now = Instant::now();
        let mut p = PetPhysics::new(0.0, 100.0, 1.0);
        assert!(!p.needs_fast_frames(now));
        p.state = PetState::Sleep;
        assert!(!p.needs_fast_frames(now));
        p.pet_hearts_until = Some(now + Duration::from_secs(1));
        assert!(p.needs_fast_frames(now));
        assert!(!p.needs_fast_frames(now + Duration::from_secs(2)));
        p.pet_hearts_until = None;
        p.state = PetState::Idle;
        p.egg = Some(0.5);
        assert!(p.needs_fast_frames(now));
        p.reduced_motion = true;
        assert!(!p.needs_fast_frames(now));
        p.egg = None;
        p.reduced_motion = false;
        p.stage_k = 0.6;
        assert!(p.needs_fast_frames(now));
        p.stage_k = 1.0;
        p.state = PetState::WalkRight;
        p.wander_target = Some((900.0, 100.0, false));
        assert!(p.needs_fast_frames(now));
        for hz in [20, 30, 60] {
            let mut walker = p.clone();
            for _ in 0..hz * 2 {
                walker.step_autonomous(1.0 / hz as f32, 0.0, 1000.0, 100.0, false, 12);
            }
            assert!((walker.x - 230.0).abs() < 0.01);
        }
    }

    #[test]
    fn shaking_needs_quick_turns_not_a_long_drag() {
        let start = || (0, 0, 500, Instant::now());
        let mut s = start();
        assert!((500..1500).step_by(10).all(|x| !shaken(&mut s, x)), "a straight drag is no shake");
        let mut s = start();
        let hits = (0..8).filter(|i| shaken(&mut s, if i % 2 == 0 { 600 } else { 500 })).count();
        assert_eq!(hits, 1, "one shake counts once");
        let mut s = start();
        assert!((0..20).all(|i| !shaken(&mut s, 500 + i % 2 * 20)), "a trembling hand is no shake");
    }


    #[test]
    fn falling_landing_triggers_and_decays_squash() {
        let mut p = PetPhysics::new(200.0, 102.0, 1.0);
        p.state = PetState::Falling;
        p.vy = 100.0;
        // Drop onto ground at y = 110 (impact vy = 100 + 2300*0.05 = 215 <= 260 -> settles)
        p.step_falling(0.05, 0.0, 1000.0, 0.0, 110.0);
        assert_eq!(p.state, PetState::Idle);
        assert!(p.landing_squash_t > 0.4);
        assert!(p.current_squash() > 0.2);

        // Advance time until squash settles to 0
        for _ in 0..20 {
            p.step_autonomous(0.03, 0.0, 1000.0, 110.0, false, 12);
        }
        assert_eq!(p.landing_squash_t, 0.0);
        assert_eq!(p.current_squash(), 0.0);
    }

    #[test]
    fn pet_auto_scales_on_4k_monitor_and_preserves_1080p_size() {
        let mon_1080 = MonitorRect {
            full: (0, 0, 1920, 1080),
            work: (0, 0, 1920, 1040),
            is_primary: true,
        };
        let mon_4k = MonitorRect {
            full: (1920, 0, 3840, 2160),
            work: (1920, 0, 3840, 2100),
            is_primary: false,
        };

        let mut p1080 = PetPhysics::new(400.0, 200.0, 1.0);
        p1080.monitor_dpi_scale = mon_1080.dpi_scale();
        assert_eq!(p1080.window_size(), 208);
        assert_eq!(PetPhysics::ground_y(&mon_1080, 1.0), 1040.0 - 172.0);

        let mut p4k = PetPhysics::new(2400.0, 400.0, 1.0);
        p4k.monitor_dpi_scale = mon_4k.dpi_scale();
        // 208 * 1.72 = 357.76 -> 358px on 4K at user scale 1.0
        assert_eq!(p4k.window_size(), 358);
        assert!((p4k.effective_scale() - 1.72).abs() < 1e-3);
        let gy_4k = PetPhysics::ground_y(&mon_4k, 1.0);
        assert!((gy_4k - (2100.0 - 172.0 * 1.72)).abs() < 0.05);

        // Head anchor scales with effective_scale
        let (hx, hy) = p4k.head_anchor();
        assert_eq!(hx, 2400 + 358 / 2);
        assert_eq!(hy, 400 + (48.0 * 1.72_f32).round() as i32);

        // User scale up to 3.0 is allowed and clamped at effective_scale <= 4.0
        let mut p_big = PetPhysics::new(2400.0, 400.0, 3.0);
        p_big.monitor_dpi_scale = mon_4k.dpi_scale();
        assert_eq!(p_big.scale, 3.0);
        assert_eq!(p_big.effective_scale(), 4.0);
    }

    #[test]
    fn stage_size_eases_in_and_lands_exactly() {
        let mut p = PetPhysics::new(0.0, 0.0, 1.0);
        let head_adult = p.head_anchor();
        p.set_stage(0.5, None, true);
        assert_eq!(p.stage_k, 0.5);
        assert!(p.head_anchor().1 > head_adult.1, "baby head sits lower");
        p.set_stage(1.0, None, false);
        let mut frames = 0;
        while p.step_stage(0.033) {
            frames += 1;
            assert!(frames < 200, "never settles");
        }
        assert_eq!(p.stage_k, 1.0);
        assert_eq!(p.head_anchor(), head_adult);
        assert!(frames > 20, "grows gradually, not in one jump");
    }

    #[test]
    fn eating_ends_in_idle_or_a_drink() {
        let mut p = PetPhysics::new(0.0, 0.0, 1.0);
        p.set_reaction(PetState::Eat, 0.5);
        p.step_autonomous(0.6, 0.0, 1000.0, 0.0, false, 12);
        assert!(matches!(p.state, PetState::Idle | PetState::Drink));
    }

}
