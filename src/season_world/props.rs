use std::time::{Duration, Instant};

use rand::Rng;
use tiny_skia::{Color, Pixmap};

use crate::gfx::layered_window::{
    all_monitors, monitor_for_point, primary_monitor, CursorShape, LayeredWindow, MonitorRect,
    WinEvent, WinEventKind,
};
use crate::gfx::text::FontStyle;
use crate::gfx::{Brush, Canvas, CurvePath, Pen, RectF};
use crate::season_world::surfaces::WindowLedge;
use crate::season_world::SeasonWorldEvent;

pub const PROP_W: i32 = 96;
pub const PROP_H: i32 = 108;
pub const MAX_PROPS: usize = 4;
const LEDGE_SNAP_DIST: i32 = 42;
const PROP_FOOT_PAD: i32 = 8;

pub fn prop_dims(scale: f32) -> (i32, i32) {
    let s = scale.clamp(0.75, 2.5);
    (
        ((PROP_W as f32) * s).round() as i32,
        ((PROP_H as f32) * s).round() as i32,
    )
}

fn prop_foot_pad(scale: f32) -> i32 {
    ((PROP_FOOT_PAD as f32) * scale.clamp(0.75, 2.5)).round() as i32
}

/// Finds the nearest visible window top edge (`ledge.rect.1`) within `42px * scale` of `prop_y + ph`
/// where the prop's horizontal center lies inside one of `ledge.visible_spans`.
/// Returns the snapped `prop.y` so the prop's base rests neatly on top of the window edge.
pub fn snap_prop_to_ledges_scaled(
    prop_x: i32,
    prop_y: i32,
    scale: f32,
    ledges: &[WindowLedge],
) -> Option<i32> {
    let (pw, ph) = prop_dims(scale);
    let foot = prop_foot_pad(scale);
    let snap_dist = ((LEDGE_SNAP_DIST as f32) * scale.clamp(1.0, 2.5)).round() as i32;
    let prop_cx = prop_x + pw / 2;
    let prop_bottom = prop_y + ph;
    let mut best: Option<(i32, i32)> = None; // (dist, ledge_y)

    for ledge in ledges {
        let ledge_y = ledge.rect.1;
        let dist = (ledge_y - prop_bottom).abs();
        if dist > snap_dist {
            continue;
        }
        let in_span = ledge
            .visible_spans
            .iter()
            .any(|&(sa, sb)| prop_cx >= sa && prop_cx <= sb);
        if !in_span {
            continue;
        }
        if best.map(|(bd, _)| dist < bd).unwrap_or(true) {
            best = Some((dist, ledge_y));
        }
    }

    best.map(|(_, ledge_y)| ledge_y - ph + foot)
}

/// Finds the nearest visible window top edge (`ledge.rect.1`) within `42px` of `prop_y + PROP_H`
/// where the prop's horizontal center lies inside one of `ledge.visible_spans`.
/// Returns the snapped `prop.y` so the prop's base rests neatly on top of the window edge.
pub fn snap_prop_to_ledges(prop_x: i32, prop_y: i32, ledges: &[WindowLedge]) -> Option<i32> {
    snap_prop_to_ledges_scaled(prop_x, prop_y, 1.0, ledges)
}

fn monitor_index_for_point(x: i32, y: i32, monitors: &[MonitorRect]) -> Option<usize> {
    if monitors.is_empty() {
        return None;
    }
    for (idx, m) in monitors.iter().enumerate() {
        if x >= m.full.0
            && x < m.full.0 + m.full.2
            && y >= m.full.1
            && y < m.full.1 + m.full.3
        {
            return Some(idx);
        }
    }
    monitors
        .iter()
        .enumerate()
        .min_by_key(|(_, m)| {
            let cx = (m.full.0 + m.full.2 / 2) as i64;
            let cy = (m.full.1 + m.full.3 / 2) as i64;
            let dx = x as i64 - cx;
            let dy = y as i64 - cy;
            dx * dx + dy * dy
        })
        .map(|(i, _)| i)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropKind {
    Snowman,
    SakuraBonsai,
    Sandcastle,
    PumpkinLantern,
    JackOLanternTotem,
    FireworkLauncher,
    StarWishJar,
}

impl PropKind {
    pub fn is_stackable(self) -> bool {
        !matches!(self, Self::FireworkLauncher | Self::StarWishJar)
    }
}

#[derive(Debug, Clone)]
pub struct PropData {
    pub id: u64,
    pub kind: PropKind,
    pub x: i32,
    pub y: i32,
    pub stage: u8, // 1..=3 for stackables
    pub pulse: f32,
}

impl PropData {
    pub fn new(id: u64, kind: PropKind, x: i32, y: i32) -> Self {
        Self {
            id,
            kind,
            x,
            y,
            stage: 1,
            pulse: 0.0,
        }
    }

    pub fn can_merge_stage(&self, other: &Self) -> bool {
        self.can_merge_stage_scaled(other, 1.0)
    }

    pub fn can_merge_stage_scaled(&self, other: &Self, scale: f32) -> bool {
        let tol = (68.0 * scale.clamp(1.0, 2.5)).round() as i32;
        self.id != other.id
            && self.kind == other.kind
            && self.kind.is_stackable()
            && self.stage + other.stage <= 3
            && (self.x - other.x).abs() <= tol
            && (self.y - other.y).abs() <= tol
    }

    fn accepts_ball(&self, kind: PropKind, (w, h): (i32, i32), pad: i32, x: i32, y: i32) -> bool {
        self.kind == kind
            && kind.is_stackable()
            && self.stage < 3
            && (self.x - pad..=self.x + w + pad).contains(&x)
            && (self.y - pad..=self.y + h + pad).contains(&y)
    }

    /// Advances stage by 1 (capped at 3). Returns `true` when reaching final stage 3.
    pub fn advance_merge(&mut self) -> bool {
        if self.stage < 3 {
            self.stage += 1;
        }
        self.stage == 3
    }
}

struct PropInstance {
    data: PropData,
    win: LayeredWindow,
    pm: Option<Pixmap>,
    scale: f32,
    is_starter: bool,
    dragging: bool,
    drag_offset: (i32, i32),
    moved_in_drag: bool,
    hidden_for_fullscreen: bool,
    dirty: bool,
}

pub struct PropManager {
    props: Vec<PropInstance>,
    next_id: u64,
    always_on_top: bool,
    last_render: Instant,
    anim_phase: f32,
    /// Unfinished prop under a full rolling snowball, highlighted as the drop target.
    ball_target: Option<u64>,
}

impl PropManager {
    pub fn new(always_on_top: bool) -> Self {
        Self {
            props: Vec::new(),
            next_id: 1,
            always_on_top,
            last_render: crate::ago(Duration::from_secs(1)),
            anim_phase: 0.0,
            ball_target: None,
        }
    }

    /// Marks (and returns) the unfinished stack under the cursor that a loose piece would join.
    pub fn aim_ball(&mut self, kind: PropKind, at: Option<(i32, i32)>) -> bool {
        let next = at.and_then(|(x, y)| {
            self.props.iter().find(|p| {
                let (w, h) = prop_dims(p.scale);
                let pad = (24.0 * p.scale) as i32;
                !p.hidden_for_fullscreen && p.data.accepts_ball(kind, (w, h), pad, x, y)
            }).map(|p| p.data.id)
        });
        if next != self.ball_target {
            self.ball_target = next;
            for p in &mut self.props {
                p.dirty = true;
            }
        }
        next.is_some()
    }

    /// Puts a loose piece straight onto the stack under the cursor. `Some(true)` = stack finished.
    pub fn add_ball_at(&mut self, kind: PropKind, x: i32, y: i32) -> Option<bool> {
        self.aim_ball(kind, Some((x, y)));
        let id = self.ball_target.take()?;
        let p = self.props.iter_mut().find(|p| p.data.id == id)?;
        p.is_starter = false;
        p.data.pulse = 1.0;
        p.dirty = true;
        Some(p.data.advance_merge())
    }

    pub fn hwnds(&self) -> Vec<isize> {
        self.props.iter().map(|p| p.win.id()).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.props.is_empty()
    }

    pub fn prop_center(&self, hwnd: isize) -> Option<(i32, i32)> {
        self.props.iter().find(|p| p.win.id() == hwnd).map(|p| {
            let (pw, ph) = prop_dims(p.scale);
            (p.data.x + pw / 2, p.data.y + ph / 2)
        })
    }

    pub fn sync_starter_theme(&mut self, kind: PropKind) {
        for p in &mut self.props {
            if p.is_starter {
                p.data.kind = kind;
                p.data.stage = if kind.is_stackable() { 2 } else { 1 };
                p.data.pulse = 0.6;
                p.dirty = true;
            }
        }
    }

    pub fn spawn_starter(&mut self, kind: PropKind) {
        if !self.props.is_empty() {
            return;
        }
        let mon = primary_monitor();
        let scale = mon.dpi_scale();
        let (pw, ph) = prop_dims(scale);
        let foot = prop_foot_pad(scale);
        let x = mon.work.0 + ((mon.work.2 as f32 * 0.22).round() as i32).min((mon.work.2 - pw - 40).max(20));
        let y = mon.work.1 + mon.work.3 - ph + foot - 2;
        let id = self.next_id;
        self.next_id += 1;
        let mut win = LayeredWindow::new("DesktopCatSeasonProp", self.always_on_top, false, true);
        win.set_cursor(CursorShape::Hand);
        win.show();
        let mut data = PropData::new(id, kind, x, y);
        if kind.is_stackable() {
            data.stage = 2;
        }
        self.props.push(PropInstance {
            data,
            win,
            pm: None,
            scale,
            is_starter: true,
            dragging: false,
            drag_offset: (0, 0),
            moved_in_drag: false,
            hidden_for_fullscreen: false,
            dirty: true,
        });
    }

    pub fn set_topmost(&mut self, topmost: bool) {
        self.always_on_top = topmost;
        for p in &self.props {
            p.win.set_topmost(topmost);
        }
    }

    pub fn hide_all(&mut self) {
        for p in &mut self.props {
            p.win.hide();
        }
    }

    pub fn show_all(&mut self) {
        for p in &mut self.props {
            if !p.hidden_for_fullscreen {
                p.win.show();
                p.dirty = true;
            }
        }
    }

    /// Spawns a prop centred at a screen point (e.g. where snow was scooped), dropped onto
    /// the work-area floor of that monitor so it lands somewhere it can be dragged from.
    pub fn spawn_at(&mut self, kind: PropKind, x: i32, _y: i32) {
        self.spawn(kind);
        let mon = monitor_for_point(x, _y);
        if let Some(p) = self.props.last_mut() {
            p.scale = mon.dpi_scale();
            let (pw, ph) = prop_dims(p.scale);
            p.data.x = (x - pw / 2).clamp(mon.work.0, mon.work.0 + mon.work.2 - pw);
            p.data.y = mon.work.1 + mon.work.3 - ph + prop_foot_pad(p.scale) - 2;
            p.data.pulse = 1.0;
            p.dirty = true;
        }
    }

    pub fn spawn(&mut self, kind: PropKind) {
        if self.props.len() >= MAX_PROPS {
            self.props.remove(0);
        }
        let mon = primary_monitor();
        let scale = mon.dpi_scale();
        let (pw, ph) = prop_dims(scale);
        let foot = prop_foot_pad(scale);
        let mut rng = rand::thread_rng();
        let pad = (80.0 * scale).round() as i32;
        let x_lo = mon.work.0 + pad;
        let x_hi = (mon.work.0 + mon.work.2 - pw - pad).max(x_lo + 10);
        let x = rng.gen_range(x_lo..x_hi);
        let y = mon.work.1 + mon.work.3 - ph + foot - 2;
        let id = self.next_id;
        self.next_id += 1;
        let mut win = LayeredWindow::new("DesktopCatSeasonProp", self.always_on_top, false, true);
        win.set_cursor(CursorShape::Hand);
        win.show();
        self.props.push(PropInstance {
            data: PropData::new(id, kind, x, y),
            win,
            pm: None,
            scale,
            is_starter: false,
            dragging: false,
            drag_offset: (0, 0),
            moved_in_drag: false,
            hidden_for_fullscreen: false,
            dirty: true,
        });
    }

    pub fn handle_event(
        &mut self,
        ev: &WinEvent,
        ledges: &[WindowLedge],
    ) -> Option<SeasonWorldEvent> {
        let idx = self.props.iter().position(|p| p.win.id() == ev.hwnd)?;
        if self.props[idx].hidden_for_fullscreen {
            return None;
        }
        match ev.kind {
            WinEventKind::LeftDown { gx, gy, .. } => {
                let kind;
                let stackable;
                {
                    let p = &mut self.props[idx];
                    p.dragging = true;
                    p.moved_in_drag = false;
                    p.drag_offset = (gx - p.data.x, gy - p.data.y);
                    p.win.set_capture(true);
                    p.win.set_cursor(CursorShape::ClosedHand);
                    kind = p.data.kind;
                    stackable = kind.is_stackable() && p.data.stage < 3;
                }
                if stackable {
                    for (i, other) in self.props.iter_mut().enumerate() {
                        if i != idx && other.data.kind == kind && other.data.stage < 3 {
                            other.dirty = true;
                        }
                    }
                }
            }
            WinEventKind::MouseMove { gx, gy, .. } => {
                let mut moved_kind = None;
                {
                    let p = &mut self.props[idx];
                    if p.dragging {
                        let nx = gx - p.drag_offset.0;
                        let ny = gy - p.drag_offset.1;
                        if (nx - p.data.x).abs() > 3 || (ny - p.data.y).abs() > 3 {
                            p.moved_in_drag = true;
                            p.is_starter = false;
                        }
                        p.data.x = nx;
                        p.data.y = ny;
                        let (pw, ph) = prop_dims(p.scale);
                        let mon_scale = monitor_for_point(nx + pw / 2, ny + ph / 2).dpi_scale();
                        if (mon_scale - p.scale).abs() > 0.02 {
                            p.scale = mon_scale;
                        }
                        p.dirty = true;
                        if p.data.kind.is_stackable() && p.data.stage < 3 {
                            moved_kind = Some(p.data.kind);
                        }
                    }
                }
                if let Some(kind) = moved_kind {
                    for (i, other) in self.props.iter_mut().enumerate() {
                        if i != idx && other.data.kind == kind && other.data.stage < 3 {
                            other.dirty = true;
                        }
                    }
                }
            }
            WinEventKind::LeftUp { .. } => {
                let was_moved;
                {
                    let p = &mut self.props[idx];
                    if !p.dragging {
                        return None;
                    }
                    p.dragging = false;
                    was_moved = p.moved_in_drag;
                    p.win.set_capture(false);
                    p.win.set_cursor(CursorShape::Hand);
                    if let Some(snapped_y) = snap_prop_to_ledges_scaled(p.data.x, p.data.y, p.scale, ledges) {
                        p.data.y = snapped_y;
                    } else {
                        let (pw, ph) = prop_dims(p.scale);
                        let mon = monitor_for_point(p.data.x + pw / 2, p.data.y + ph / 2);
                        p.scale = mon.dpi_scale();
                        let (_, ph2) = prop_dims(p.scale);
                        let foot2 = prop_foot_pad(p.scale);
                        let floor_y = mon.work.1 + mon.work.3 - ph2 + foot2 - 2;
                        let floor_snap = (38.0 * p.scale).round() as i32;
                        if (p.data.y - floor_y).abs() < floor_snap {
                            p.data.y = floor_y;
                        } else if (p.data.y + ph2 - foot2) > mon.work.1 + mon.work.3 {
                            p.data.y = floor_y;
                        }
                    }
                    p.dirty = true;
                }
                // Clear drag-merge highlights on all props
                for other in &mut self.props {
                    other.dirty = true;
                }

                if was_moved {
                    // Check 3-stage stacking merge onto another prop
                    let dragged_data = self.props[idx].data.clone();
                    let dragged_scale = self.props[idx].scale;
                    if let Some(target_idx) = self.props.iter().position(|other| {
                        other
                            .data
                            .can_merge_stage_scaled(&dragged_data, dragged_scale.max(other.scale))
                    }) {
                        // A 2-ball stack dropped on a ball makes a full snowman (stages add up).
                        let mut completed = false;
                        for _ in 0..dragged_data.stage {
                            completed = self.props[target_idx].data.advance_merge();
                        }
                        self.props[target_idx].data.pulse = 1.0;
                        self.props[target_idx].is_starter = false;
                        self.props[target_idx].dirty = true;
                        let target_kind = self.props[target_idx].data.kind;
                        self.props.remove(idx);
                        if completed {
                            return Some(SeasonWorldEvent::PropCompleted(target_kind));
                        }
                    }
                } else {
                    // Simple click: activate FireworkLauncher or StarWishJar!
                    let p = &mut self.props[idx];
                    match p.data.kind {
                        PropKind::FireworkLauncher => {
                            p.data.pulse = 1.0;
                            p.dirty = true;
                            return Some(SeasonWorldEvent::FireworkLaunched);
                        }
                        PropKind::StarWishJar => {
                            p.data.pulse = 1.0;
                            p.dirty = true;
                            return Some(SeasonWorldEvent::WishJarActivated);
                        }
                        _ => {}
                    }
                }
            }
            WinEventKind::RightUp { .. } | WinEventKind::LeftDoubleClick { .. } => {
                self.props.remove(idx);
            }
            _ => {}
        }
        None
    }

    pub fn tick(&mut self, fullscreen_monitors: &[usize], _events: &mut Vec<SeasonWorldEvent>) {
        if self.props.is_empty() {
            return;
        }

        // Immediate per-monitor fullscreen hiding (never throttled by render interval)
        let monitors = all_monitors();
        for p in &mut self.props {
            let (pw, ph) = prop_dims(p.scale);
            let cx = p.data.x + pw / 2;
            let cy = p.data.y + ph / 2;
            let mon_idx = monitor_index_for_point(cx, cy, &monitors);
            if let Some(idx) = mon_idx {
                if let Some(m) = monitors.get(idx) {
                    let s = m.dpi_scale();
                    if (s - p.scale).abs() > 0.02 {
                        p.scale = s;
                        p.dirty = true;
                    }
                }
            }
            let on_fullscreen = mon_idx
                .map(|m_idx| fullscreen_monitors.contains(&m_idx))
                .unwrap_or(false);
            if on_fullscreen {
                if !p.hidden_for_fullscreen {
                    p.hidden_for_fullscreen = true;
                    p.dragging = false;
                    p.win.set_capture(false);
                    p.win.hide();
                }
            } else if p.hidden_for_fullscreen {
                p.hidden_for_fullscreen = false;
                p.win.show();
                p.dirty = true;
            }
        }

        let now = Instant::now();
        let dt = now
            .duration_since(self.last_render)
            .as_secs_f32()
            .clamp(0.001, 0.1);
        let repaint = now.duration_since(self.last_render) >= Duration::from_millis(45);
        if !repaint {
            return;
        }
        self.last_render = now;
        self.anim_phase = (self.anim_phase + dt * 3.2) % std::f32::consts::TAU;

        let dragged_prop = self
            .props
            .iter()
            .find(|p| p.dragging && p.data.kind.is_stackable() && p.data.stage < 3)
            .map(|p| (p.data.clone(), p.scale));

        let phase = self.anim_phase;
        for p in &mut self.props {
            if p.hidden_for_fullscreen {
                continue;
            }
            if p.data.pulse > 0.0 {
                p.data.pulse = (p.data.pulse - dt * 1.4).max(0.0);
                p.dirty = true;
            }
            let merge_hint = if self.ball_target == Some(p.data.id) {
                1.0
            } else if let Some((ref dragged, dragged_scale)) = dragged_prop {
                if dragged.id != p.data.id
                    && dragged.kind == p.data.kind
                    && p.data.kind.is_stackable()
                    && p.data.stage < 3
                {
                    if p.data.can_merge_stage_scaled(dragged, dragged_scale.max(p.scale)) {
                        1.0
                    } else {
                        0.55
                    }
                } else {
                    0.0
                }
            } else {
                0.0
            };
            if merge_hint > 0.0 {
                p.dirty = true;
            }
            // Gently animate ambient props
            if matches!(
                p.data.kind,
                PropKind::JackOLanternTotem
                    | PropKind::PumpkinLantern
                    | PropKind::StarWishJar
                    | PropKind::FireworkLauncher
            ) {
                p.dirty = true;
            }
            if p.dirty {
                p.dirty = false;
                render_prop(&mut p.win, &mut p.pm, p.scale, &p.data, merge_hint, phase);
            }
        }
    }
}

fn render_prop(
    win: &mut LayeredWindow,
    pm_cache: &mut Option<Pixmap>,
    scale: f32,
    d: &PropData,
    merge_hint: f32,
    anim_phase: f32,
) {
    let s = scale.clamp(0.75, 2.5);
    let (pw, ph) = prop_dims(s);
    let need_alloc = pm_cache
        .as_ref()
        .map(|p| p.width() != pw as u32 || p.height() != ph as u32)
        .unwrap_or(true);
    if need_alloc {
        *pm_cache = Pixmap::new(pw as u32, ph as u32);
    }
    let Some(pm) = pm_cache.as_mut() else {
        return;
    };
    pm.data_mut().fill(0);
    let mut c = Canvas::new(pm);
    c.scale(s, s);
    let cx = PROP_W as f32 * 0.5;
    let floor_y = PROP_H as f32 - PROP_FOOT_PAD as f32;

    // Ground shadow
    c.draw_ellipse_center(
        cx,
        floor_y,
        30.0,
        6.0,
        Some(&Brush::Solid(Color::from_rgba8(10, 14, 22, 85))),
        None,
    );

    // Subtle glowing drag-merge target ring when another stackable prop of the same kind is dragged
    if merge_hint > 0.05 {
        let wave = 0.5 + 0.5 * (anim_phase * 2.0).sin();
        let ready = merge_hint >= 0.9;
        let ring_r = if ready { 36.0 + wave * 3.0 } else { 32.0 + wave * 2.5 };
        let glow_alpha = if ready {
            (110.0 + wave * 55.0) as u8
        } else {
            (55.0 + wave * 35.0) as u8
        };
        let (r, g, b) = if ready { (255, 224, 118) } else { (148, 226, 255) };
        c.draw_ellipse_center(
            cx,
            floor_y - 34.0,
            ring_r,
            ring_r,
            Some(&Brush::Radial {
                cx,
                cy: floor_y - 34.0,
                r: ring_r,
                stops: vec![
                    (0.55, Color::from_rgba8(r, g, b, 0)),
                    (0.86, Color::from_rgba8(r, g, b, glow_alpha)),
                    (1.0, Color::from_rgba8(r, g, b, 0)),
                ],
            }),
            Some(Pen::round(
                Color::from_rgba8(r, g, b, if ready { 235 } else { 155 }),
                if ready { 2.4 } else { 1.6 },
            )),
        );
    }

    if d.pulse > 0.05 {
        c.draw_ellipse_center(
            cx,
            floor_y - 38.0,
            40.0,
            40.0,
            Some(&Brush::Radial {
                cx,
                cy: floor_y - 38.0,
                r: 40.0,
                stops: vec![
                    (0.0, Color::from_rgba8(255, 232, 140, (d.pulse * 120.0) as u8)),
                    (1.0, Color::from_rgba8(255, 232, 140, 0)),
                ],
            }),
            None,
        );
    }

    match d.kind {
        PropKind::Snowman => draw_snowman(&mut c, cx, floor_y, d.stage),
        PropKind::SakuraBonsai => draw_sakura_bonsai(&mut c, cx, floor_y, d.stage),
        PropKind::Sandcastle => draw_sandcastle(&mut c, cx, floor_y, d.stage),
        PropKind::PumpkinLantern => draw_pumpkin_lantern(&mut c, cx, floor_y, d.stage, anim_phase),
        PropKind::JackOLanternTotem => {
            draw_jackolantern_totem(&mut c, cx, floor_y, d.stage, anim_phase)
        }
        PropKind::FireworkLauncher => draw_firework_launcher(&mut c, cx, floor_y, anim_phase),
        PropKind::StarWishJar => draw_star_wish_jar(&mut c, cx, floor_y, d.pulse, anim_phase),
    }

    if d.kind.is_stackable() && d.stage < 3 {
        let badge_bg = if merge_hint >= 0.9 {
            Color::from_rgba8(232, 168, 44, 235)
        } else {
            Color::from_rgba8(32, 36, 46, 200)
        };
        let badge_fg = if merge_hint >= 0.9 {
            Color::from_rgba8(26, 24, 30, 255)
        } else {
            Color::from_rgba8(245, 246, 252, 235)
        };
        c.draw_rounded_rect(
            RectF::new(cx - 13.0, 4.0, 26.0, 15.0),
            6.0,
            6.0,
            Some(&Brush::Solid(badge_bg)),
            None,
        );
        c.draw_text_baseline(
            FontStyle::Bold,
            10.5,
            &format!("{}/3", d.stage),
            cx - 8.5,
            15.0,
            badge_fg,
        );
    }

    win.present(pm, d.x, d.y, 1.0);
}

fn draw_snowball(c: &mut Canvas, cx: f32, cy: f32, r: f32) {
    let b = Brush::Radial {
        cx: cx - r * 0.3,
        cy: cy - r * 0.3,
        r: r * 1.25,
        stops: vec![
            (0.0, Color::from_rgba8(255, 255, 255, 255)),
            (0.75, Color::from_rgba8(232, 242, 252, 255)),
            (1.0, Color::from_rgba8(192, 214, 236, 255)),
        ],
    };
    c.draw_ellipse_center(
        cx,
        cy,
        r,
        r * 0.94,
        Some(&b),
        Some(Pen::round(Color::from_rgba8(165, 192, 222, 220), 1.3)),
    );
}

fn draw_snowman(c: &mut Canvas, cx: f32, floor_y: f32, stage: u8) {
    draw_snowball(c, cx, floor_y - 18.0, 22.0);
    if stage >= 2 {
        draw_snowball(c, cx, floor_y - 44.0, 16.5);
        // Twig arms with tiny forked twigs
        let wood = Pen::round(Color::from_rgba8(108, 72, 46, 255), 2.0);
        let twig = Pen::round(Color::from_rgba8(108, 72, 46, 255), 1.4);
        c.draw_line(cx - 15.0, floor_y - 46.0, cx - 32.0, floor_y - 54.0, wood);
        c.draw_line(cx - 25.0, floor_y - 51.0, cx - 29.0, floor_y - 59.0, twig);
        c.draw_line(cx + 15.0, floor_y - 46.0, cx + 32.0, floor_y - 54.0, wood);
        c.draw_line(cx + 25.0, floor_y - 51.0, cx + 29.0, floor_y - 59.0, twig);

        // Coal belly buttons
        let coal = Brush::Solid(Color::from_rgba8(34, 38, 46, 255));
        c.draw_ellipse_center(cx, floor_y - 47.0, 2.0, 2.0, Some(&coal), None);
        c.draw_ellipse_center(cx, floor_y - 39.0, 2.0, 2.0, Some(&coal), None);

        // Scarf + fluttering scarf tails
        let scarf_red = Color::from_rgba8(226, 68, 86, 255);
        let scarf_dark = Color::from_rgba8(184, 46, 66, 255);
        let scarf_stripe = Color::from_rgba8(255, 226, 152, 240);
        c.draw_polygon(
            &[
                (cx + 6.0, floor_y - 54.0),
                (cx + 13.0, floor_y - 54.0),
                (cx + 18.0, floor_y - 39.0),
                (cx + 11.0, floor_y - 37.0),
            ],
            Some(&Brush::Solid(scarf_dark)),
            None,
        );
        c.draw_polygon(
            &[
                (cx + 4.0, floor_y - 54.0),
                (cx + 10.5, floor_y - 54.0),
                (cx + 12.5, floor_y - 36.0),
                (cx + 6.0, floor_y - 36.0),
            ],
            Some(&Brush::Solid(scarf_red)),
            None,
        );
        c.draw_line(
            cx + 6.5,
            floor_y - 40.5,
            cx + 12.0,
            floor_y - 40.5,
            Pen::round(scarf_stripe, 1.5),
        );
        c.draw_rounded_rect(
            RectF::new(cx - 13.0, floor_y - 59.0, 26.0, 6.0),
            3.0,
            3.0,
            Some(&Brush::Solid(scarf_red)),
            Some(Pen::round(scarf_dark, 0.9)),
        );
    }
    if stage >= 3 {
        draw_snowball(c, cx, floor_y - 66.0, 12.5);
        // Top hat + subtle shine
        c.draw_rounded_rect(
            RectF::new(cx - 15.0, floor_y - 80.0, 30.0, 4.0),
            2.0,
            2.0,
            Some(&Brush::Solid(Color::from_rgba8(38, 42, 52, 255))),
            None,
        );
        c.draw_rounded_rect(
            RectF::new(cx - 10.0, floor_y - 94.0, 20.0, 15.0),
            3.0,
            3.0,
            Some(&Brush::Solid(Color::from_rgba8(44, 48, 60, 255))),
            None,
        );
        c.draw_rect(
            RectF::new(cx - 7.5, floor_y - 92.0, 3.0, 9.0),
            Some(&Brush::Solid(Color::from_rgba8(255, 255, 255, 36))),
            None,
        );
        c.draw_rect(
            RectF::new(cx - 10.0, floor_y - 83.0, 20.0, 3.0),
            Some(&Brush::Solid(Color::from_rgba8(226, 68, 86, 255))),
            None,
        );
        // Rosy winter cheeks
        let blush = Brush::Solid(Color::from_rgba8(255, 148, 174, 115));
        c.draw_ellipse_center(cx - 6.8, floor_y - 65.5, 2.6, 1.6, Some(&blush), None);
        c.draw_ellipse_center(cx + 6.8, floor_y - 65.5, 2.6, 1.6, Some(&blush), None);

        // Coal eyes with tiny sparkle + smile dots + carrot nose with shine
        let coal = Brush::Solid(Color::from_rgba8(28, 30, 36, 255));
        let gleam = Brush::Solid(Color::from_rgba8(255, 255, 255, 230));
        c.draw_ellipse_center(cx - 4.0, floor_y - 69.0, 1.8, 1.8, Some(&coal), None);
        c.draw_ellipse_center(cx + 4.0, floor_y - 69.0, 1.8, 1.8, Some(&coal), None);
        c.draw_ellipse_center(cx - 4.5, floor_y - 69.6, 0.6, 0.6, Some(&gleam), None);
        c.draw_ellipse_center(cx + 3.5, floor_y - 69.6, 0.6, 0.6, Some(&gleam), None);
        for &(sx, sy) in &[
            (cx - 4.2, floor_y - 61.5),
            (cx - 1.8, floor_y - 60.4),
            (cx + 1.2, floor_y - 60.4),
            (cx + 3.8, floor_y - 61.5),
        ] {
            c.draw_ellipse_center(sx, sy, 0.85, 0.85, Some(&coal), None);
        }
        c.draw_polygon(
            &[
                (cx, floor_y - 66.4),
                (cx + 10.0, floor_y - 64.5),
                (cx, floor_y - 62.6),
            ],
            Some(&Brush::Solid(Color::from_rgba8(245, 134, 42, 255))),
            Some(Pen::round(Color::from_rgba8(198, 92, 22, 200), 0.7)),
        );
        // Carrot nose highlight streak
        c.draw_line(
            cx + 1.2,
            floor_y - 65.5,
            cx + 6.5,
            floor_y - 64.7,
            Pen::round(Color::from_rgba8(255, 214, 150, 220), 1.1),
        );
    }
}

fn draw_sakura_bonsai(c: &mut Canvas, cx: f32, floor_y: f32, stage: u8) {
    // Ceramic pot + rim highlight
    c.draw_rounded_rect(
        RectF::new(cx - 22.0, floor_y - 18.0, 44.0, 16.0),
        4.0,
        4.0,
        Some(&Brush::Solid(Color::from_rgba8(72, 92, 118, 255))),
        Some(Pen::round(Color::from_rgba8(48, 62, 82, 255), 1.4)),
    );
    c.draw_rounded_rect(
        RectF::new(cx - 24.0, floor_y - 21.0, 48.0, 5.0),
        2.5,
        2.5,
        Some(&Brush::Solid(Color::from_rgba8(92, 116, 146, 255))),
        Some(Pen::round(Color::from_rgba8(48, 62, 82, 220), 1.0)),
    );
    // Mossy spring soil rim
    c.draw_ellipse_center(
        cx,
        floor_y - 20.5,
        20.0,
        3.6,
        Some(&Brush::Solid(Color::from_rgba8(102, 168, 76, 255))),
        None,
    );
    if stage >= 1 {
        let trunk = Pen::round(
            Color::from_rgba8(102, 70, 56, 255),
            if stage == 1 { 3.0 } else { 5.0 },
        );
        c.draw_line(cx, floor_y - 18.0, cx - 4.0, floor_y - 44.0, trunk);
    }
    if stage >= 2 {
        let branch = Pen::round(Color::from_rgba8(102, 70, 56, 255), 3.2);
        c.draw_line(cx - 3.0, floor_y - 36.0, cx + 16.0, floor_y - 52.0, branch);
        c.draw_line(cx - 4.0, floor_y - 44.0, cx - 18.0, floor_y - 58.0, branch);
    }
    let clusters: &[(f32, f32, f32)] = match stage {
        1 => &[(cx - 3.0, floor_y - 46.0, 9.0)],
        2 => &[
            (cx - 16.0, floor_y - 58.0, 13.0),
            (cx + 15.0, floor_y - 53.0, 12.0),
        ],
        _ => &[
            (cx - 18.0, floor_y - 60.0, 16.0),
            (cx + 16.0, floor_y - 56.0, 15.0),
            (cx, floor_y - 72.0, 18.0),
            (cx - 4.0, floor_y - 55.0, 14.0),
        ],
    };
    for &(bx, by, br) in clusters {
        c.draw_ellipse_center(
            bx,
            by,
            br,
            br * 0.78,
            Some(&Brush::Radial {
                cx: bx - 3.0,
                cy: by - 3.0,
                r: br,
                stops: vec![
                    (0.0, Color::from_rgba8(255, 224, 236, 255)),
                    (1.0, Color::from_rgba8(242, 138, 178, 255)),
                ],
            }),
            None,
        );
        // Tiny blossom sparkle accents
        c.draw_ellipse_center(
            bx - br * 0.28,
            by - br * 0.22,
            2.1,
            2.1,
            Some(&Brush::Solid(Color::from_rgba8(255, 245, 250, 220))),
            None,
        );
    }
}

fn draw_sandcastle(c: &mut Canvas, cx: f32, floor_y: f32, stage: u8) {
    let sand = Brush::Linear {
        x0: cx - 30.0,
        y0: floor_y - 50.0,
        x1: cx + 30.0,
        y1: floor_y,
        stops: vec![
            (0.0, Color::from_rgba8(244, 210, 142, 255)),
            (1.0, Color::from_rgba8(206, 164, 96, 255)),
        ],
    };
    let pen = Pen::round(Color::from_rgba8(168, 126, 68, 255), 1.3);
    c.draw_rounded_rect(
        RectF::new(cx - 28.0, floor_y - 24.0, 56.0, 22.0),
        4.0,
        4.0,
        Some(&sand),
        Some(pen),
    );
    // Cute arched castle doorway
    c.draw_rounded_rect(
        RectF::new(cx - 6.0, floor_y - 15.0, 12.0, 13.0),
        5.0,
        5.0,
        Some(&Brush::Solid(Color::from_rgba8(122, 86, 46, 230))),
        None,
    );
    // Tiny coral starfish & pink seashell beside the castle
    let sf_x = cx - 22.0;
    let sf_y = floor_y - 3.5;
    c.draw_ellipse_center(
        sf_x,
        sf_y,
        4.2,
        2.8,
        Some(&Brush::Solid(Color::from_rgba8(248, 114, 96, 255))),
        None,
    );
    c.draw_ellipse_center(
        cx + 21.0,
        floor_y - 3.2,
        4.0,
        3.0,
        Some(&Brush::Solid(Color::from_rgba8(255, 198, 214, 255))),
        Some(Pen::round(Color::from_rgba8(216, 136, 162, 200), 0.8)),
    );
    if stage >= 2 {
        c.draw_rounded_rect(
            RectF::new(cx - 12.0, floor_y - 54.0, 24.0, 34.0),
            2.0,
            2.0,
            Some(&sand),
            Some(pen),
        );
        // Tower battlements
        for dx in [-11.0_f32, -3.0, 5.0] {
            c.draw_rect(
                RectF::new(cx + dx, floor_y - 58.0, 6.0, 5.0),
                Some(&sand),
                Some(pen),
            );
        }
    }
    if stage >= 3 {
        c.draw_rounded_rect(
            RectF::new(cx - 27.0, floor_y - 44.0, 14.0, 24.0),
            2.0,
            2.0,
            Some(&sand),
            Some(pen),
        );
        c.draw_rounded_rect(
            RectF::new(cx + 13.0, floor_y - 44.0, 14.0, 24.0),
            2.0,
            2.0,
            Some(&sand),
            Some(pen),
        );
        // Red flag
        c.draw_line(
            cx,
            floor_y - 58.0,
            cx,
            floor_y - 76.0,
            Pen::round(Color::from_rgba8(110, 82, 54, 255), 1.8),
        );
        c.draw_polygon(
            &[
                (cx, floor_y - 76.0),
                (cx + 14.0, floor_y - 71.0),
                (cx, floor_y - 66.0),
            ],
            Some(&Brush::Solid(Color::from_rgba8(232, 72, 72, 255))),
            None,
        );
    }
}

fn draw_pumpkin(
    c: &mut Canvas,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    glow: bool,
    anim_phase: f32,
) {
    let flicker = 0.85 + 0.15 * (anim_phase * 2.7 + cy * 0.1).sin();
    if glow {
        let aura_r = rx * 1.65;
        let aura_a = (88.0 * flicker).clamp(40.0, 115.0) as u8;
        c.draw_ellipse_center(
            cx,
            cy,
            aura_r,
            ry * 1.55,
            Some(&Brush::Radial {
                cx,
                cy,
                r: aura_r,
                stops: vec![
                    (0.0, Color::from_rgba8(255, 198, 72, aura_a)),
                    (0.6, Color::from_rgba8(255, 140, 32, aura_a / 2)),
                    (1.0, Color::from_rgba8(255, 120, 20, 0)),
                ],
            }),
            None,
        );
    }
    c.draw_line(
        cx,
        cy - ry + 2.0,
        cx + 3.0,
        cy - ry - 6.0,
        Pen::round(Color::from_rgba8(88, 128, 56, 255), 3.0),
    );
    let b = Brush::Radial {
        cx: cx - rx * 0.25,
        cy: cy - ry * 0.25,
        r: rx * 1.2,
        stops: vec![
            (0.0, Color::from_rgba8(255, 174, 68, 255)),
            (1.0, Color::from_rgba8(212, 92, 24, 255)),
        ],
    };
    c.draw_ellipse_center(
        cx,
        cy,
        rx,
        ry,
        Some(&b),
        Some(Pen::round(Color::from_rgba8(146, 58, 14, 255), 1.3)),
    );
    // Subtle vertical pumpkin rib lines
    let rib = Pen::round(Color::from_rgba8(168, 70, 18, 90), 1.0);
    c.draw_ellipse_center(cx, cy, rx * 0.52, ry * 0.96, None, Some(rib));
    if glow {
        let glow_g = (224.0 + 30.0 * flicker).min(255.0) as u8;
        let g = Brush::Solid(Color::from_rgba8(255, glow_g, 118, 255));
        c.draw_polygon(
            &[
                (cx - rx * 0.45, cy - 2.0),
                (cx - rx * 0.2, cy - 7.0),
                (cx - rx * 0.1, cy - 2.0),
            ],
            Some(&g),
            None,
        );
        c.draw_polygon(
            &[
                (cx + rx * 0.1, cy - 2.0),
                (cx + rx * 0.2, cy - 7.0),
                (cx + rx * 0.45, cy - 2.0),
            ],
            Some(&g),
            None,
        );
        c.draw_rounded_rect(
            RectF::new(cx - rx * 0.35, cy + 3.0, rx * 0.7, 4.0),
            2.0,
            2.0,
            Some(&g),
            None,
        );
    }
}

fn draw_pumpkin_lantern(c: &mut Canvas, cx: f32, floor_y: f32, stage: u8, anim_phase: f32) {
    draw_pumpkin(c, cx, floor_y - 16.0, 21.0, 15.0, stage >= 2, anim_phase);
    if stage >= 2 {
        draw_pumpkin(c, cx - 18.0, floor_y - 11.0, 12.0, 9.5, false, anim_phase);
    }
    if stage >= 3 {
        draw_pumpkin(c, cx + 18.0, floor_y - 11.0, 12.0, 9.5, true, anim_phase);
    }
}

fn draw_jackolantern_totem(c: &mut Canvas, cx: f32, floor_y: f32, stage: u8, anim_phase: f32) {
    draw_pumpkin(c, cx, floor_y - 17.0, 22.0, 16.0, true, anim_phase);
    if stage >= 2 {
        draw_pumpkin(c, cx, floor_y - 44.0, 17.0, 13.0, true, anim_phase + 0.9);
    }
    if stage >= 3 {
        draw_pumpkin(c, cx, floor_y - 66.0, 13.0, 10.5, true, anim_phase + 1.8);
    }
}

fn draw_firework_launcher(c: &mut Canvas, cx: f32, floor_y: f32, anim_phase: f32) {
    // Wooden crate with golden corner trim + angled rockets + fizzing sparks
    c.draw_rounded_rect(
        RectF::new(cx - 21.0, floor_y - 26.0, 42.0, 24.0),
        3.5,
        3.5,
        Some(&Brush::Linear {
            x0: cx - 21.0,
            y0: floor_y - 26.0,
            x1: cx + 21.0,
            y1: floor_y,
            stops: vec![
                (0.0, Color::from_rgba8(164, 108, 64, 255)),
                (1.0, Color::from_rgba8(116, 72, 38, 255)),
            ],
        }),
        Some(Pen::round(Color::from_rgba8(82, 48, 24, 255), 1.4)),
    );
    // Gold crate band
    c.draw_rect(
        RectF::new(cx - 20.0, floor_y - 16.0, 40.0, 4.0),
        Some(&Brush::Solid(Color::from_rgba8(248, 206, 84, 235))),
        None,
    );
    for (idx, (dx, col)) in [
        (-9.0, Color::from_rgba8(244, 78, 148, 255)),
        (0.0, Color::from_rgba8(255, 212, 72, 255)),
        (9.0, Color::from_rgba8(92, 206, 255, 255)),
    ]
    .iter()
    .enumerate()
    {
        c.draw_rect(
            RectF::new(cx + dx - 3.2, floor_y - 55.0, 6.4, 29.0),
            Some(&Brush::Solid(*col)),
            Some(Pen::round(Color::from_rgba8(54, 42, 62, 160), 0.7)),
        );
        // Festive white diagonal stripe
        c.draw_line(
            cx + dx - 2.6,
            floor_y - 44.0,
            cx + dx + 2.6,
            floor_y - 38.0,
            Pen::round(Color::from_rgba8(255, 250, 236, 220), 1.6),
        );
        c.draw_polygon(
            &[
                (cx + dx - 5.2, floor_y - 55.0),
                (cx + dx, floor_y - 66.0),
                (cx + dx + 5.2, floor_y - 55.0),
            ],
            Some(&Brush::Solid(Color::from_rgba8(255, 244, 206, 255))),
            Some(Pen::round(Color::from_rgba8(216, 168, 62, 200), 0.7)),
        );
        // Sparkling tip shimmer
        let sp = 0.4 + 0.6 * (anim_phase * 4.5 + idx as f32 * 2.1).sin().abs();
        let tip_x = cx + dx;
        let tip_y = floor_y - 68.0;
        let spark_col = Color::from_rgba8(255, 236, 130, (sp * 235.0) as u8);
        c.draw_line(tip_x - 3.5 * sp, tip_y, tip_x + 3.5 * sp, tip_y, Pen::round(spark_col, 1.2));
        c.draw_line(tip_x, tip_y - 3.5 * sp, tip_x, tip_y + 3.5 * sp, Pen::round(spark_col, 1.2));
    }
}

fn draw_star_wish_jar(c: &mut Canvas, cx: f32, floor_y: f32, pulse: f32, anim_phase: f32) {
    let mut jar = CurvePath::new();
    jar.add_rounded_rect(RectF::new(cx - 18.0, floor_y - 46.0, 36.0, 44.0), 8.0, 8.0);
    c.draw_path(
        &jar,
        Some(&Brush::Linear {
            x0: cx - 18.0,
            y0: floor_y - 46.0,
            x1: cx + 18.0,
            y1: floor_y,
            stops: vec![
                (0.0, Color::from_rgba8(90, 130, 190, 145)),
                (1.0, Color::from_rgba8(48, 74, 132, 185)),
            ],
        }),
        Some(Pen::round(Color::from_rgba8(190, 224, 255, 210), 1.5)),
    );
    // Glass specular highlight
    c.draw_line(
        cx - 12.0,
        floor_y - 40.0,
        cx - 12.0,
        floor_y - 12.0,
        Pen::round(Color::from_rgba8(230, 244, 255, 110), 2.0),
    );
    // Cork lid
    c.draw_rounded_rect(
        RectF::new(cx - 12.0, floor_y - 54.0, 24.0, 9.0),
        2.5,
        2.5,
        Some(&Brush::Solid(Color::from_rgba8(178, 128, 84, 255))),
        None,
    );
    // Glowing 4-point stars inside jar with gentle twinkle
    for (idx, &(sx, sy, sr)) in [
        (cx - 6.0, floor_y - 16.0, 5.2),
        (cx + 6.5, floor_y - 25.0, 4.6),
        (cx - 1.5, floor_y - 35.0, 4.2),
        (cx + 3.0, floor_y - 13.0, 3.0),
    ]
    .iter()
    .enumerate()
    {
        let tw = 0.55 + 0.45 * (anim_phase * 2.4 + idx as f32 * 1.4).sin();
        let ga = (175.0 + tw * 55.0 + pulse * 45.0).min(255.0) as u8;
        c.draw_ellipse_center(
            sx,
            sy,
            sr * 1.7,
            sr * 1.7,
            Some(&Brush::Radial {
                cx: sx,
                cy: sy,
                r: sr * 1.7,
                stops: vec![
                    (0.0, Color::from_rgba8(255, 240, 148, (ga as f32 * 0.6) as u8)),
                    (1.0, Color::from_rgba8(255, 224, 100, 0)),
                ],
            }),
            None,
        );
        let pts = [
            (sx, sy - sr),
            (sx + sr * 0.28, sy - sr * 0.28),
            (sx + sr, sy),
            (sx + sr * 0.28, sy + sr * 0.28),
            (sx, sy + sr),
            (sx - sr * 0.28, sy + sr * 0.28),
            (sx - sr, sy),
            (sx - sr * 0.28, sy - sr * 0.28),
        ];
        c.draw_polygon(
            &pts,
            Some(&Brush::Solid(Color::from_rgba8(255, 244, 162, ga))),
            None,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snap_prop_to_visible_window_ledge() {
        let mut ledge = WindowLedge::new(10, (200, 300, 500, 400), false);
        ledge.visible_spans = vec![(200, 420), (540, 700)];

        // Drop prop with center x = 300 (inside [200, 420]) and bottom = 290 (within 42px of y=300)
        let prop_x = 300 - PROP_W / 2;
        let prop_y = 290 - PROP_H;
        let snapped = snap_prop_to_ledges(prop_x, prop_y, &[ledge.clone()]);
        assert_eq!(snapped, Some(300 - PROP_H + PROP_FOOT_PAD));

        // Drop over occluded gap x = 480 -> must NOT snap
        let gap_x = 480 - PROP_W / 2;
        assert_eq!(snap_prop_to_ledges(gap_x, prop_y, &[ledge.clone()]), None);

        // Drop too far vertically (bottom = 240, dist = 60 > 42) -> must NOT snap
        let far_y = 240 - PROP_H;
        assert_eq!(snap_prop_to_ledges(prop_x, far_y, &[ledge]), None);
    }

    #[test]
    fn full_ball_joins_only_an_unfinished_stack_under_the_cursor() {
        let mut d = PropData::new(1, PropKind::Snowman, 100, 100);
        let hit = |d: &PropData, kind, x, y| d.accepts_ball(kind, (PROP_W, PROP_H), 24, x, y);
        assert!(hit(&d, PropKind::Snowman, 100 + PROP_W / 2, 110));
        assert!(!hit(&d, PropKind::Snowman, 100 + PROP_W + 60, 110));
        assert!(!hit(&d, PropKind::StarWishJar, 110, 110));
        assert!(!d.advance_merge() && d.advance_merge());
        assert!(!hit(&d, PropKind::Snowman, 110, 110), "a finished snowman takes no more balls");
    }

    #[test]
    fn snap_prop_picks_closest_ledge() {
        let l1 = WindowLedge::new(1, (100, 300, 600, 300), false);
        let l2 = WindowLedge::new(2, (100, 325, 600, 300), false);
        let prop_x = 250 - PROP_W / 2;
        let prop_y = 320 - PROP_H; // closer to 325 (5px) than 300 (20px)
        assert_eq!(
            snap_prop_to_ledges(prop_x, prop_y, &[l1, l2]),
            Some(325 - PROP_H + PROP_FOOT_PAD)
        );
    }

    #[test]
    fn monitor_index_lookup_handles_multi_monitor() {
        let mons = vec![
            MonitorRect {
                full: (0, 0, 1920, 1080),
                work: (0, 0, 1920, 1040),
                is_primary: true,
            },
            MonitorRect {
                full: (1920, 0, 2560, 1440),
                work: (1920, 0, 2560, 1400),
                is_primary: false,
            },
        ];
        assert_eq!(monitor_index_for_point(500, 500, &mons), Some(0));
        assert_eq!(monitor_index_for_point(2400, 700, &mons), Some(1));
        // Slightly off-screen clamps to nearest monitor
        assert_eq!(monitor_index_for_point(-20, 500, &mons), Some(0));
    }
}
