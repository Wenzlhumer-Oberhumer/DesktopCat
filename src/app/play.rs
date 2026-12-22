//! Games on the desktop (8.0): hide and seek behind real windows, a toy icon Kylie pushes
//! around, tricks she learns by practising, and the giant-Kylie day.

use std::time::{Duration, Instant};

use rand::Rng;

use super::mischief::Line;
use crate::dialogs::bi;
use crate::memory_store::MemoryStore;
use crate::season_world::surfaces::{window_rect, windows_now};
use crate::windows::pet_window::{PetPhysics, PetState};
use crate::windows::toy_icon::{ToyIcon, SIZE as TOY};
use crate::windows::{PetWindow, YarnBallWindow};

/// Base-units height at which the window edge cuts her: ears and both eyes peek out.
const PEEK: f32 = 116.0;

enum Hide {
    Count(Instant),
    Behind { hwnd: isize, dx: i32, until: Instant, stacked: Instant },
}

enum Fetch {
    Chase(Instant),
    Bring(Instant),
}

pub(super) struct Play {
    hide: Option<Hide>,
    pub toy: ToyIcon,
    next_push: Instant,
    /// Side she walks to before pushing (-1 left, 1 right of the toy), then the push itself.
    push: Option<(f32, Option<Instant>)>,
    fetch: Option<Fetch>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trick {
    Sit,
    HighFive,
    Fetch,
}

impl Trick {
    pub const ALL: [Self; 3] = [Self::Sit, Self::HighFive, Self::Fetch];

    fn key(self) -> &'static str {
        match self {
            Self::Sit => "trick:sit",
            Self::HighFive => "trick:high_five",
            Self::Fetch => "trick:fetch",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Sit => bi("Sitz", "Sit"),
            Self::HighFive => "High Five",
            Self::Fetch => bi("Apportieren", "Fetch"),
        }
    }
}

/// Practice until it always works.
pub const LEARNED: i64 = 5;

fn chance(done: i64) -> f64 {
    if done >= LEARNED { 1.0 } else { 0.45 + 0.1 * done.max(0) as f64 }
}

/// "Kylie, sitz!" typed in the quick chat. Only short commands, so real sentences reach the AI.
pub(super) fn parse_trick(text: &str) -> Option<Trick> {
    let low: String = text.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let words: Vec<&str> = low.split_whitespace().filter(|w| !matches!(*w, "kylie" | "bitte" | "please" | "mach" | "do" | "gib" | "give" | "me" | "mir")).collect();
    match words.join(" ").as_str() {
        "sitz" | "sit" => Some(Trick::Sit),
        "high five" | "highfive" | "gib five" | "five" | "pfote" | "pfötchen" | "paw" => Some(Trick::HighFive),
        "hol" | "hol den ball" | "hol das wollknäuel" | "apport" | "fetch" | "bring den ball" => Some(Trick::Fetch),
        _ => None,
    }
}

impl Play {
    pub fn new(topmost: bool) -> Self {
        Self {
            hide: None,
            toy: ToyIcon::new(topmost),
            next_push: Instant::now() + Duration::from_secs(20),
            push: None,
            fetch: None,
        }
    }

    pub fn hiding(&self) -> bool {
        self.hide.is_some()
    }

    pub fn busy(&self) -> bool {
        self.hide.is_some() || self.push.is_some() || self.fetch.is_some()
    }

    pub fn start_hiding(&mut self, pet: &PetWindow) -> &'static str {
        if pet.physics.away {
            return away_line();
        }
        if pet.physics.egg.is_some() {
            return bi("Ein Ei kann sich noch nicht verstecken 🥚", "An egg can't hide yet 🥚");
        }
        if self.hide.is_none() {
            self.push = None;
            self.fetch = None;
            self.hide = Some(Hide::Count(Instant::now() + Duration::from_secs(4)));
        }
        bi("Augen zu! 3 … 2 … 1 … 🙈", "Close your eyes! 3 … 2 … 1 … 🙈")
    }

    /// Practises a trick. Returns her line.
    pub fn trick(&mut self, t: Trick, pet: &mut PetWindow, yarn: &mut YarnBallWindow, store: &MemoryStore) -> &'static str {
        if pet.physics.away {
            return away_line();
        }
        if pet.physics.egg.is_some() {
            return bi("Ein Ei lernt noch keine Tricks 🥚", "An egg can't learn tricks yet 🥚");
        }
        if self.busy() || pet.physics.hold || matches!(pet.physics.state, PetState::Dragged | PetState::Falling) {
            return bi("Moment, ich bin gerade beschäftigt!", "Hang on, I'm busy right now!");
        }
        let done = store.get_stat(t.key()).and_then(|s| s.parse().ok()).unwrap_or(0);
        if !rand::thread_rng().gen_bool(chance(done)) {
            // Trying counts as practice, so it always gets better.
            store.increment_stat(t.key(), 1);
            pet.physics.set_reaction(PetState::Yawn, 1.8);
            return bi("Hm? Zeig mir das noch mal 🐾", "Hm? Show me again 🐾");
        }
        let now_done = store.increment_stat(t.key(), 1);
        match t {
            Trick::Sit => pet.physics.set_reaction(PetState::Sit, 4.0),
            Trick::HighFive => {
                pet.physics.set_reaction(PetState::Success, 1.6);
                pet.physics.pet_wave_until = Some(Instant::now() + Duration::from_secs_f32(1.45));
            }
            Trick::Fetch => {
                yarn.spawn_near(pet.physics.x, pet.physics.y, pet.physics.window_size());
                yarn.vx = if yarn.vx < 0.0 { -520.0 } else { 520.0 };
                self.fetch = Some(Fetch::Chase(Instant::now() + Duration::from_secs(12)));
            }
        }
        if now_done == LEARNED {
            return bi("Ich kann's! Den Trick vergesse ich nie wieder ✨", "I've got it! I'll never forget this trick ✨");
        }
        match t {
            Trick::Sit => bi("Sitzt! 🐾", "Sitting! 🐾"),
            Trick::HighFive => bi("High Five! ✋", "High five! ✋"),
            Trick::Fetch => bi("Hab's gleich! 🧶", "On it! 🧶"),
        }
    }

    /// `free`: visible, no fullscreen, not dragged by a prank. Returns a line to say.
    pub fn tick(&mut self, pet: &mut PetWindow, yarn: &mut YarnBallWindow, up: bool, free: bool, store: &MemoryStore) -> Line {
        self.toy.tick();
        if !free {
            self.end_hiding(pet);
            self.push = None;
            self.fetch = None;
            return None;
        }
        if self.hide.is_some() {
            return self.tick_hide(pet, store);
        }
        self.tick_fetch(&mut pet.physics, yarn, up);
        self.tick_push(&mut pet.physics, up);
        None
    }

    fn tick_hide(&mut self, pet: &mut PetWindow, store: &MemoryStore) -> Line {
        let now = Instant::now();
        let k = pet.physics.effective_scale();
        let size = pet.physics.window_size();
        match self.hide.as_mut()? {
            Hide::Count(until) => {
                if now < *until {
                    return None;
                }
                let own = pet.win.id();
                let spots: Vec<_> = windows_now().into_iter()
                    .filter(|s| s.hwnd != own && s.rect.3 as f32 > 150.0 * k)
                    .filter_map(|s| {
                        let (a, b) = s.spans.iter().copied().max_by_key(|(a, b)| b - a)?;
                        let top = crate::gfx::layered_window::monitor_for_point(a, s.rect.1).work.1;
                        (b - a > size && s.rect.1 as f32 - 60.0 * k >= top as f32).then_some((s.hwnd, s.rect.0, a, b - size))
                    })
                    .collect();
                if spots.is_empty() || pet.physics.state == PetState::Dragged {
                    self.hide = None;
                    return Some(bi("Kein Versteck! Lass ein Fenster offen, das nicht den ganzen Bildschirm füllt.",
                        "Nowhere to hide! Leave a window open that doesn't fill the screen."));
                }
                let mut rng = rand::thread_rng();
                let (hwnd, left, a, b) = spots[rng.gen_range(0..spots.len())];
                pet.physics.hold = true;
                pet.physics.floor = None;
                pet.physics.wander_target = None;
                pet.physics.state = PetState::Idle;
                self.hide = Some(Hide::Behind {
                    hwnd,
                    dx: rng.gen_range(a..=b) - left,
                    until: now + Duration::from_secs(90),
                    stacked: crate::ago(Duration::from_secs(5)),
                });
                None
            }
            Hide::Behind { hwnd, dx, until, stacked } => {
                if pet.physics.state == PetState::Dragged {
                    self.end_hiding(pet);
                    store.increment_stat("hide_found", 1);
                    let _ = crate::fun::add_friendship_points(store, "play", None);
                    return Some(bi("Gefunden! Du bist gut 😸", "Found me! You're good 😸"));
                }
                let rect = window_rect(*hwnd);
                if now >= *until || rect.is_none() {
                    self.end_hiding(pet);
                    return Some(bi("Tadaa! Hier war ich die ganze Zeit 😹", "Ta-da! I was here all along 😹"));
                }
                let r = rect?;
                pet.physics.x = (r.0 + *dx) as f32;
                pet.physics.y = r.1 as f32 - PEEK * k;
                if stacked.elapsed() > Duration::from_millis(400) {
                    *stacked = now;
                    pet.win.place_below(*hwnd);
                }
                None
            }
        }
    }

    pub fn end_hiding(&mut self, pet: &mut PetWindow) {
        if let Some(Hide::Behind { .. }) = self.hide.take() {
            pet.physics.hold = false;
            pet.win.set_topmost(pet.always_on_top);
            if pet.physics.state != PetState::Dragged {
                (pet.physics.vx, pet.physics.vy) = (0.0, 0.0);
                pet.physics.state = PetState::Falling;
            }
        }
    }

    fn tick_fetch(&mut self, p: &mut PetPhysics, yarn: &mut YarnBallWindow, up: bool) {
        let half = p.window_size() as f32 * 0.5;
        let mouth = 26.0 * p.effective_scale();
        let Some(f) = &self.fetch else { return };
        let (Fetch::Chase(until) | Fetch::Bring(until)) = f;
        if !yarn.visible_enabled || yarn.is_held() || up || Instant::now() >= *until || matches!(p.state, PetState::Dragged | PetState::Falling) {
            self.fetch = None;
            return;
        }
        let mid = p.x + half;
        match f {
            Fetch::Chase(_) => {
                let goal = yarn.x + 25.0;
                if (goal - mid).abs() < 60.0 * p.effective_scale() {
                    self.fetch = Some(Fetch::Bring(Instant::now() + Duration::from_secs(12)));
                } else {
                    walk(p, goal - half);
                }
            }
            Fetch::Bring(_) => {
                let goal = crate::gfx::layered_window::cursor_pos().0 as f32;
                if (goal - mid).abs() < 50.0 * p.effective_scale() {
                    self.fetch = None;
                    p.set_reaction(PetState::Success, 1.8);
                    return;
                }
                walk(p, goal - half);
                yarn.carry(mid + p.facing as f32 * mouth - 25.0, p.y + 118.0 * p.effective_scale());
            }
        }
    }

    fn tick_push(&mut self, p: &mut PetPhysics, up: bool) {
        let now = Instant::now();
        let half = p.window_size() as f32 * 0.5;
        let gap = 58.0 * p.effective_scale();
        if !self.toy.on || self.toy.held() || up || self.fetch.is_some() || p.sleep_override || p.still() || p.reduced_motion {
            self.push = None;
            return;
        }
        let toy = self.toy.x + TOY as f32 * 0.5;
        match &mut self.push {
            None => {
                if now < self.next_push || p.state != PetState::Idle || !self.toy.resting() {
                    return;
                }
                self.next_push = now + Duration::from_secs(rand::thread_rng().gen_range(50..150));
                if (p.x + half - toy).abs() < 1200.0 {
                    // Push from the side she is on, unless the toy already leans on that screen edge.
                    let side = if p.x + half < toy { -1.0 } else { 1.0 };
                    self.push = Some((side, None));
                    walk(p, toy + side * gap - half);
                }
            }
            Some((side, None)) => {
                let goal = toy + *side * gap - half;
                match p.state {
                    PetState::WalkLeft | PetState::WalkRight => {}
                    PetState::Idle if (p.x - goal).abs() < 12.0 => {
                        p.facing = if *side < 0.0 { 1 } else { -1 };
                        p.set_reaction(PetState::Push, 2.2);
                        self.push = Some((*side, Some(now)));
                    }
                    _ => self.push = None, // distracted, dragged or stopped by the screen edge
                }
            }
            Some((side, Some(_))) => {
                if p.state != PetState::Push || !self.toy.shove(-*side * 1.4) {
                    if p.state == PetState::Push {
                        p.state = PetState::Idle;
                    }
                    self.push = None;
                    return;
                }
                p.x = self.toy.x + TOY as f32 * 0.5 + *side * gap - half;
            }
        }
    }
}

fn walk(p: &mut PetPhysics, x: f32) {
    p.wander_target = Some((x, p.y, false));
    p.state = if x >= p.x { PetState::WalkRight } else { PetState::WalkLeft };
}

/// Giant for the rest of today; the saved size stays untouched.
pub(super) fn giant_today(cfg: &crate::config::Config) -> bool {
    cfg.get_str("pet.giant_day", "") == chrono::Local::now().format("%Y-%m-%d").to_string()
}

pub(super) fn size_now(cfg: &crate::config::Config) -> f32 {
    let own = cfg.get_f64("pet.scale", 1.0) as f32;
    if giant_today(cfg) { (own * 2.4).clamp(2.0, 3.0) } else { own }.clamp(0.5, 3.0)
}

fn away_line() -> &'static str {
    bi("Ich bin gerade zu Besuch – das üben wir, wenn ich wieder da bin 🧳", "I'm on a visit – let's do that when I'm back 🧳")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn practice_makes_perfect() {
        assert!(chance(0) < 0.5 && chance(4) < 1.0 && chance(LEARNED) == 1.0 && chance(-3) > 0.0);
    }

    #[test]
    fn only_short_commands_are_tricks() {
        assert_eq!(parse_trick("Kylie, sitz!"), Some(Trick::Sit));
        assert_eq!(parse_trick("Gib Pfötchen"), Some(Trick::HighFive));
        assert_eq!(parse_trick("hol den Ball"), Some(Trick::Fetch));
        assert_eq!(parse_trick("Ich sitz gerade im Zug"), None);
        assert_eq!(parse_trick("Hol mir bitte Infos zum Wetter"), None);
    }

    #[test]
    fn giant_day_ends_by_itself_and_keeps_the_saved_size() {
        let store = crate::game::test_store("giant");
        let cfg = crate::config::Config::load(store.path.with_file_name("config.json"));
        cfg.set_f64("pet.scale", 1.0);
        assert_eq!(size_now(&cfg), 1.0);
        cfg.set_str("pet.giant_day", &chrono::Local::now().format("%Y-%m-%d").to_string());
        assert_eq!(size_now(&cfg), 2.4);
        cfg.set_str("pet.giant_day", "2020-01-01");
        assert_eq!((size_now(&cfg), cfg.get_f64("pet.scale", 0.0)), (1.0, 1.0));
    }

    /// Hides behind whatever window is open, peeks out over it and comes back to the front.
    #[test]
    #[cfg(target_os = "windows")]
    #[ignore = "Kylie hides behind an open window for about six seconds"]
    fn she_really_hides_behind_a_window() {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::*;
        crate::gfx::layered_window::enable_dpi_awareness();
        let m = crate::gfx::layered_window::primary_monitor().work;
        let win = unsafe {
            CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOPMOST, windows::core::w!("STATIC"), windows::core::w!("DesktopCat QA"), WS_POPUP | WS_VISIBLE,
                m.0 + 300, m.1 + m.3 / 2, 700, 300, None, None, None, None).unwrap()
        };
        let store = crate::game::test_store("hide_live");
        let sprites = crate::sprites::SpriteLibrary::load(store.path.parent().unwrap(), None);
        let mut pet = PetWindow::new("cat_mochi", 1.0, 1.0, true, true, false, Some((m.0 + 200, m.1 + 200)), sprites);
        let mut yarn = YarnBallWindow::new(false);
        let mut play = Play::new(false);
        let mut actions = Vec::new();
        play.start_hiding(&pet);
        let end = Instant::now() + Duration::from_millis(5500);
        while Instant::now() < end {
            let said = play.tick(&mut pet, &mut yarn, false, true, &store);
            assert!(said.is_none(), "{said:?}");
            pet.tick(false, &mut actions);
            std::thread::sleep(Duration::from_millis(12));
        }
        let Some(Hide::Behind { hwnd, .. }) = play.hide else { panic!("not hidden") };
        // Walk down the stack from the window: she has to come later.
        let below = |top: isize, id: isize| {
            let mut h = HWND(top as _);
            while let Ok(next) = unsafe { GetWindow(h, GW_HWNDNEXT) } {
                if next.0 as isize == id { return true }
                h = next;
            }
            false
        };
        let topmost = |id: isize| unsafe { GetWindowLongW(HWND(id as _), GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 };
        assert!(below(hwnd, pet.win.id()), "she is in front of the window");
        let r = window_rect(hwnd).unwrap();
        assert!((pet.physics.y + PEEK * pet.physics.effective_scale() - r.1 as f32).abs() < 2.0);
        pet.physics.state = PetState::Dragged; // the player grabbed her ears
        assert!(play.tick(&mut pet, &mut yarn, false, true, &store).is_some());
        assert!(!play.hiding() && !pet.physics.hold && topmost(pet.win.id()), "back in front");
        assert_eq!(store.get_stat("hide_found").as_deref(), Some("1"));
        unsafe { let _ = DestroyWindow(win); }
    }
}
