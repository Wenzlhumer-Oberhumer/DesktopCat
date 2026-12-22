//! Kylie explores the desktop (8.0): she jumps onto real window tops, walks and sleeps there,
//! rides along while the window moves and falls gently when it closes, shrinks or gets covered.
//! Windows are only read (position and stacking), never changed.

use std::time::{Duration, Instant};

use rand::Rng;

use crate::gfx::layered_window::monitor_for_point;
use crate::season_world::surfaces::{window_rect, windows_now, Shelf};
use crate::sprites::{FLOOR, PAD};
use crate::windows::pet_window::{PetPhysics, PetState, AIR_DRAG, GRAVITY};

/// How far from a window's edge her middle must stay to count as standing on it.
const EDGE: i32 = 18;

pub(super) struct Explore {
    shelves: Vec<Shelf>,
    scanned: Instant,
    on: Option<Shelf>,
    /// Window she just hopped off: not landed on again during that fall.
    skip: Option<isize>,
    next: Instant,
}

impl Explore {
    pub fn new() -> Self {
        Self {
            shelves: Vec::new(),
            scanned: crate::ago(Duration::from_secs(5)),
            on: None,
            skip: None,
            next: Instant::now() + Duration::from_secs(45),
        }
    }

    pub fn is_up(&self) -> bool {
        self.on.is_some()
    }

    /// Forgets the window; she drops from wherever she is.
    pub fn leave(&mut self, p: &mut PetPhysics) {
        if self.on.take().is_some() | p.floor.take().is_some() && p.state != PetState::Dragged {
            p.wander_target = None;
            p.vx = 0.0;
            p.vy = 0.0;
            p.state = PetState::Falling;
        }
    }

    /// Before the pet's own tick. `wander`: she may decide to jump by herself.
    pub fn tick(&mut self, p: &mut PetPhysics, enabled: bool, wander: bool) {
        if p.hold {
            // A game or prank moves her; it also decides how that ends.
            self.on = None;
            p.floor = None;
            return;
        }
        if !enabled || p.egg.is_some() {
            return self.leave(p);
        }
        if p.state == PetState::Dragged {
            self.on = None;
            p.floor = None;
            return;
        }
        let now = Instant::now();
        let falling = p.state == PetState::Falling;
        let jump = !falling && wander && !p.sleep_override && !p.reduced_motion
            && p.state == PetState::Idle && now >= self.next;
        if (falling || self.on.is_some() || jump) && self.scanned.elapsed() >= Duration::from_millis(300) {
            self.scanned = now;
            self.shelves = windows_now();
            if let Some(on) = &mut self.on {
                match self.shelves.iter().find(|s| s.hwnd == on.hwnd) {
                    // Only the free parts of the edge; the position is followed below.
                    Some(s) if s.rect == on.rect => on.spans = s.spans.clone(),
                    Some(_) => {}
                    None => return self.leave(p),
                }
            }
        }
        if falling {
            self.on = if p.vy < 0.0 { None } else { landing(&self.shelves, p, self.skip) };
        } else {
            self.skip = None;
            if let Some(on) = &mut self.on {
                let Some(rect) = window_rect(on.hwnd) else { return self.leave(p) };
                ride(on, rect, p);
                if !stands(on, p) || !room_above(on.rect.1, p) {
                    return self.leave(p);
                }
                p.y = on.rect.1 as f32 - feet(p);
            } else if p.sleep_override && p.state == PetState::Idle {
                p.set_sleep_override(true); // a nap goes on after a fall
            }
        }
        p.floor = self.on.as_ref().map(|s| {
            let (a, b) = span_at(s, middle(p)).unwrap_or((s.rect.0, s.rect.0 + s.rect.2));
            (s.rect.1 as f32, (a + EDGE) as f32, (b - EDGE) as f32)
        });
        if jump {
            self.hop(p, now);
        }
    }

    fn hop(&mut self, p: &mut PetPhysics, now: Instant) {
        let mut rng = rand::thread_rng();
        self.next = now + Duration::from_secs(rng.gen_range(70..200));
        let up = self.on.as_ref().map(|s| s.hwnd);
        let goals: Vec<(f32, f32)> = self.shelves.iter()
            .filter(|s| Some(s.hwnd) != up)
            .filter_map(|s| reach(s, p, rng.gen::<f32>()))
            .collect();
        let down = up.is_some() && (goals.is_empty() || rng.gen_bool(0.5));
        let (vx, vy) = if down {
            (if rng.gen_bool(0.5) { 130.0 } else { -130.0 }, -430.0)
        } else if goals.is_empty() {
            return;
        } else {
            goals[rng.gen_range(0..goals.len())]
        };
        self.skip = up;
        self.on = None;
        p.floor = None;
        p.wander_target = None;
        (p.vx, p.vy) = (vx, vy);
        p.facing = if vx >= 0.0 { 1 } else { -1 };
        p.state = PetState::Falling;
    }
}

fn feet(p: &PetPhysics) -> f32 {
    (FLOOR + PAD) * p.effective_scale()
}

fn middle(p: &PetPhysics) -> i32 {
    p.x.round() as i32 + p.window_size() / 2
}

fn span_at(s: &Shelf, x: i32) -> Option<(i32, i32)> {
    s.spans.iter().copied().find(|&(a, b)| x >= a + EDGE && x <= b - EDGE)
}

fn stands(s: &Shelf, p: &PetPhysics) -> bool {
    span_at(s, middle(p)).is_some()
}

/// Her head must stay on the screen the window is on.
fn room_above(top: i32, p: &PetPhysics) -> bool {
    let m = monitor_for_point(middle(p), top).work;
    top as f32 - (FLOOR + PAD - 48.0) * p.effective_scale() >= m.1 as f32 && top < m.1 + m.3 - 8
}

/// Highest window edge below her feet.
fn landing(shelves: &[Shelf], p: &PetPhysics, skip: Option<isize>) -> Option<Shelf> {
    let y = p.y + feet(p);
    shelves.iter()
        .filter(|s| Some(s.hwnd) != skip && s.rect.1 as f32 >= y - 2.0 && stands(s, p) && room_above(s.rect.1, p))
        .min_by_key(|s| s.rect.1)
        .cloned()
}

/// The window moved: she and her walking goal move with it.
fn ride(on: &mut Shelf, rect: (i32, i32, i32, i32), p: &mut PetPhysics) {
    let (dx, dy) = (rect.0 - on.rect.0, rect.1 - on.rect.1);
    if rect.2 != on.rect.2 {
        on.spans = vec![(rect.0, rect.0 + rect.2)]; // resized: the next scan finds the covered parts
    } else {
        for s in &mut on.spans {
            s.0 += dx;
            s.1 += dx;
        }
    }
    p.x += dx as f32;
    if let Some(t) = &mut p.wander_target {
        t.0 += dx as f32;
        t.1 += dy as f32;
    }
    on.rect = rect;
}

/// Launch speed for a jump that ends on a spot of this window, or None if it is out of reach.
fn reach(s: &Shelf, p: &PetPhysics, pick: f32) -> Option<(f32, f32)> {
    let k = p.effective_scale().max(0.5);
    let (a, b) = s.spans.iter().copied().max_by_key(|(a, b)| b - a)?;
    let (a, b) = ((a + EDGE * 2) as f32, (b - EDGE * 2) as f32);
    let here = middle(p) as f32;
    // Aim close to her instead of across the whole window.
    let (a, b) = (a.max(here - 700.0 * k), b.min(here + 700.0 * k));
    if b - a < 60.0 || !room_above(s.rect.1, p) {
        return None;
    }
    let up = p.y + feet(p) - s.rect.1 as f32;
    if !(-900.0..=1500.0).contains(&up) {
        return None;
    }
    Some(jump(a + (b - a) * pick - here, up))
}

/// Ballistic start speed: peak a little above the goal, then down onto it.
fn jump(dx: f32, up: f32) -> (f32, f32) {
    let peak = up.max(0.0) + 55.0;
    let vy = (2.0 * GRAVITY * peak).sqrt();
    let t = vy / GRAVITY + (2.0 * (peak - up) / GRAVITY).sqrt();
    // Air drag slows her on the way: x(t) = vx * (1 - e^(-kt)) / k.
    (dx * AIR_DRAG / (1.0 - (-AIR_DRAG * t).exp()), -vy)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shelf(hwnd: isize, rect: (i32, i32, i32, i32)) -> Shelf {
        Shelf { hwnd, rect, spans: vec![(rect.0, rect.0 + rect.2)] }
    }

    fn cat(mid: i32, feet_y: f32) -> PetPhysics {
        let mut p = PetPhysics::new(0.0, 0.0, 1.0);
        p.x = (mid - p.window_size() / 2) as f32;
        p.y = feet_y - feet(&p);
        p
    }

    #[test]
    fn a_jump_really_lands_on_the_window() {
        for (dx, up) in [(300.0, 400.0), (-500.0, 700.0), (120.0, 90.0), (250.0, -300.0)] {
            let mut p = cat(1000, 1000.0);
            let goal = p.y - up;
            (p.vx, p.vy) = jump(dx, up);
            p.state = PetState::Falling;
            let mut landed = false;
            for _ in 0..600 {
                // The app only offers the window as a floor on the way down.
                let floor = if p.vy >= 0.0 && p.y <= goal + 1.0 { goal } else { 5000.0 };
                p.step_falling(1.0 / 60.0, -9999.0, 9999.0, -9999.0, floor);
                landed = floor == goal && p.y == goal; // passing it on the way up doesn't count
                if landed {
                    break;
                }
            }
            assert!(landed, "never reached {up}");
            assert!((middle(&p) as f32 - 1000.0 - dx).abs() < 25.0, "{dx}/{up}: landed at {}", middle(&p));
        }
    }

    #[test]
    fn she_lands_on_the_next_edge_below_and_never_beside_it() {
        let m = crate::gfx::layered_window::primary_monitor().work;
        let (x, y) = (m.0 + 100, m.1 + m.3 / 2);
        let list = [shelf(1, (x, y + 200, 400, 100)), shelf(2, (x, y + 50, 400, 100)), shelf(3, (x + 900, y + 10, 400, 100))];
        let p = cat(x + 200, y as f32);
        assert_eq!(landing(&list, &p, None).unwrap().hwnd, 2);
        assert_eq!(landing(&list, &p, Some(2)).unwrap().hwnd, 1, "the window she left is skipped");
        assert!(landing(&list, &cat(x + 5, y as f32), None).is_none(), "too close to the corner");
    }

    #[test]
    fn she_rides_along_and_a_closed_window_drops_her() {
        let mut p = cat(500, 600.0);
        p.wander_target = Some((420.0, p.y, false));
        let mut on = shelf(7, (300, 600, 500, 300));
        ride(&mut on, (340, 570, 500, 300), &mut p);
        assert_eq!((middle(&p), p.wander_target.unwrap().0), (540, 460.0));
        assert_eq!(on.spans, vec![(340, 840)]);

        let mut e = Explore::new();
        e.on = Some(on);
        p.floor = Some((570.0, 0.0, 1.0));
        p.state = PetState::Sleep;
        e.leave(&mut p);
        assert!(p.state == PetState::Falling && p.floor.is_none() && !e.is_up());
    }

    /// The whole way with a real window: jump up, ride along, sit still, fall when it closes.
    #[test]
    #[cfg(target_os = "windows")]
    #[ignore = "shows a small window and Kylie for about ten seconds"]
    fn she_lives_on_a_real_window() {
        use windows::core::w;
        use windows::Win32::UI::WindowsAndMessaging::*;
        // Real pixels, as in the app.
        crate::gfx::layered_window::enable_dpi_awareness();
        let m = crate::gfx::layered_window::primary_monitor();
        let (x, y) = (m.work.0 + m.work.2 / 2 - 300, m.work.1 + m.work.3 - 420);
        let win = unsafe {
            CreateWindowExW(WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("STATIC"), w!("DesktopCat QA"), WS_POPUP | WS_VISIBLE,
                x, y, 600, 300, None, None, None, None).unwrap()
        };
        let id = win.0 as isize;
        let sprites = crate::sprites::SpriteLibrary::load(crate::game::test_store("explore_live").path.parent().unwrap(), None);
        let mut pet = crate::windows::PetWindow::new("cat_mochi", 1.0, 1.0, true, true, false, Some((x - 250, y)), sprites);
        let mut e = Explore::new();
        let mut actions = Vec::new();
        let mut run = |pet: &mut crate::windows::PetWindow, e: &mut Explore, secs: f32, each: &mut dyn FnMut(&mut crate::windows::PetWindow, &Explore) -> bool| {
            let end = Instant::now() + Duration::from_secs_f32(secs);
            while Instant::now() < end {
                unsafe {
                    let mut msg = MSG::default();
                    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&msg); }
                }
                e.tick(&mut pet.physics, true, false);
                pet.tick(false, &mut actions);
                if each(pet, e) { return true }
                std::thread::sleep(Duration::from_millis(12));
            }
            false
        };
        let on = |e: &Explore| e.on.as_ref().map(|s| s.hwnd) == Some(id);
        assert!(run(&mut pet, &mut e, 5.0, &mut |p, _| p.physics.state != PetState::Falling), "never reached the floor");

        // The same jump the app makes, but always to this window.
        let shelf = windows_now().into_iter().find(|s| s.hwnd == id).expect("own window not found");
        (pet.physics.vx, pet.physics.vy) = reach(&shelf, &pet.physics, 0.3).unwrap_or_else(|| panic!("out of reach: {shelf:?}, middle {}, feet {}, scale {}, screen {:?}", middle(&pet.physics), pet.physics.y + feet(&pet.physics), pet.physics.effective_scale(), m.work));
        pet.physics.state = PetState::Falling;
        assert!(run(&mut pet, &mut e, 5.0, &mut |p, e| on(e) && p.physics.state != PetState::Falling), "did not land on the window");
        let top = |p: &PetPhysics| p.y + feet(p);
        assert!((top(&pet.physics) - y as f32).abs() < 2.0, "feet {} window {y}", top(&pet.physics));

        // Drag it 200 px to the right and 50 up: she stays on the same spot of it.
        let spot = middle(&pet.physics) - x;
        let (mut n, mut worst) = (0, 0);
        run(&mut pet, &mut e, 2.0, &mut |p, e| {
            if n > 0 && on(e) { worst = worst.max((middle(&p.physics) - (x + 4 * n) - spot).abs()); }
            n += 1;
            unsafe { let _ = SetWindowPos(win, None, x + 4 * n, y - n, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
            n >= 50
        });
        run(&mut pet, &mut e, 0.5, &mut |_, _| false);
        assert!(on(&e) && worst <= 1, "slipped by {worst}");
        assert!((middle(&pet.physics) - x - 200 - spot).abs() <= 1 && (top(&pet.physics) - (y - 50) as f32).abs() < 2.0);

        unsafe { DestroyWindow(win).unwrap(); }
        let mut fell = false;
        assert!(run(&mut pet, &mut e, 5.0, &mut |p, e| {
            fell |= p.physics.state == PetState::Falling;
            fell && !on(e) && p.physics.state != PetState::Falling
        }), "still in the air after the window closed");
        assert!(top(&pet.physics) > y as f32, "she did not come down");
    }
}
