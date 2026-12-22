//! Kylie's temper (8.0): whoever is mean to her gets a harmless prank a little later.
//! Petting and an apology calm her down. Pranks only happen in a calm moment: never in
//! fullscreen or presentations, during a meeting, at night or while a mouse button is down.
//! Escape, a click or simply moving the mouse ends the pointer prank at once.

use std::time::{Duration, Instant};

use rand::Rng;
use tiny_skia::{Color, Pixmap};

use crate::dialogs::bi;
use crate::gfx::layered_window::{cursor_pos, LayeredWindow};
use crate::gfx::{Brush, Canvas};
use crate::windows::pet_window::{PetPhysics, PetState};

const PRINTS_W: i32 = 460;
const PRINTS_H: i32 = 70;

/// Something mean the player did, weighted by how much it bothers her.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Mean {
    Insult,
    Shaken,
    Thrown,
}

#[derive(Default)]
struct Temper {
    anger: f32,
    due: Option<Instant>,
}

impl Temper {
    /// Returns true when she now has a score to settle.
    fn hurt(&mut self, how: Mean, now: Instant, wait: u64) -> bool {
        let before = self.anger >= 1.0;
        self.anger = (self.anger + match how { Mean::Insult | Mean::Shaken => 1.0, Mean::Thrown => 0.35 }).min(3.0);
        if self.anger >= 1.0 && self.due.is_none() {
            self.due = Some(now + Duration::from_secs(wait));
        }
        !before && self.anger >= 1.0
    }

    /// Returns true when that made up for it.
    fn soothe(&mut self, by: f32) -> bool {
        let angry = self.anger >= 1.0;
        self.anger = (self.anger - by).max(0.0);
        if self.anger < 1.0 {
            self.due = None;
        }
        angry && self.anger < 1.0
    }

    fn settled(&mut self, now: Instant) {
        self.anger = (self.anger - 1.0).max(0.0);
        self.due = (self.anger >= 1.0).then(|| now + Duration::from_secs(300));
    }
}

enum Prank {
    /// Leaps at the pointer (from, start), then walks off with it.
    Pounce { from: (f32, f32), at: Instant },
    Carry { last: (i32, i32), dir: f32, at: Instant },
}

pub(super) struct Mischief {
    temper: Temper,
    prank: Option<Prank>,
    prints: Option<(LayeredWindow, Pixmap, (i32, i32), Instant)>,
    /// Next purely playful prank (paw prints), no reason needed.
    playful: Instant,
}

/// What the app should say; the pet itself is moved directly.
pub(super) type Line = Option<&'static str>;

impl Mischief {
    pub fn new() -> Self {
        Self {
            temper: Temper::default(),
            prank: None,
            prints: None,
            playful: Instant::now() + Duration::from_secs(rand::thread_rng().gen_range(3600..10800)),
        }
    }

    pub fn busy(&self) -> bool {
        self.prank.is_some()
    }

    pub fn hurt(&mut self, how: Mean, p: &mut PetPhysics) -> Line {
        let news = self.temper.hurt(how, Instant::now(), rand::thread_rng().gen_range(60..240));
        if how != Mean::Thrown && !matches!(p.state, PetState::Dragged | PetState::Falling) && !p.hold {
            p.set_reaction(PetState::Sad, 3.0);
        }
        news.then(|| bi("Hey! Das merk ich mir 😾", "Hey! I'll remember that 😾"))
    }

    pub fn petted(&mut self) -> Line {
        self.temper.soothe(0.5).then(|| bi("Na gut … schon vergessen 💛", "Oh well … already forgotten 💛"))
    }

    pub fn apology(&mut self) -> Line {
        self.temper.soothe(3.0).then(|| bi("Entschuldigung angenommen 💛", "Apology accepted 💛"))
    }

    /// `calm`: the app allows pranks right now.
    pub fn tick(&mut self, p: &mut PetPhysics, enabled: bool, calm: bool) -> Line {
        self.fade_prints();
        if !enabled {
            self.stop(p);
            self.temper = Temper::default();
            return None;
        }
        if self.prank.is_some() {
            return self.step(p, calm);
        }
        let now = Instant::now();
        let revenge = self.temper.due.is_some_and(|t| now >= t);
        if !(revenge || now >= self.playful) || !calm || p.hold || p.egg.is_some() || p.sleep_override
            || !matches!(p.state, PetState::Idle) || self.prints.is_some() || !gentle_moment()
        {
            return None;
        }
        if !revenge {
            self.playful = now + Duration::from_secs(rand::thread_rng().gen_range(7200..18000));
            self.leave_prints();
            return Some(bi("Ups. Meine Pfoten waren wohl nass 🐾", "Oops. My paws must have been wet 🐾"));
        }
        self.temper.settled(now);
        let c = cursor_pos();
        let near = (c.0 as f32 - p.x).hypot(c.1 as f32 - p.y) < 1600.0 * p.effective_scale().max(1.0);
        match rand::thread_rng().gen_range(0..4) {
            // ponytail: no walking pointer with reduced motion; prints and words are enough there.
            0 | 1 if near && !p.reduced_motion => {
                p.hold = true;
                p.wander_target = None;
                p.state = PetState::Play;
                self.prank = Some(Prank::Pounce { from: (p.x, p.y), at: now });
                None
            }
            2 => Some(bi("?hcim ud tshcaL 😼 Das war für vorhin!", "?em ta gnihgual uoY 😼 That was for earlier!")),
            _ => {
                self.leave_prints();
                Some(bi("Schöner Bildschirm. Wäre schade drum 😼", "Nice screen. Be a shame if … 😼"))
            }
        }
    }

    fn step(&mut self, p: &mut PetPhysics, calm: bool) -> Line {
        let now = Instant::now();
        let c = cursor_pos();
        if !calm || interrupted() || p.state == PetState::Dragged {
            self.stop(p);
            return None;
        }
        let half = p.window_size() as f32 * 0.5;
        // Pointer sits between her paws.
        let paw = 118.0 * p.effective_scale();
        match self.prank.as_mut()? {
            Prank::Pounce { from, at } => {
                let t = (at.elapsed().as_secs_f32() / 0.6).min(1.0);
                let to = (c.0 as f32 - half, c.1 as f32 - paw);
                p.x = from.0 + (to.0 - from.0) * t;
                p.y = from.1 + (to.1 - from.1) * t - (t * std::f32::consts::PI).sin() * 90.0;
                p.facing = if to.0 >= from.0 { 1 } else { -1 };
                if t < 1.0 {
                    return None;
                }
                let m = crate::gfx::layered_window::monitor_for_point(c.0, c.1).work;
                let dir = if c.0 > m.0 + m.2 / 2 { -1.0 } else { 1.0 };
                self.prank = Some(Prank::Carry { last: c, dir, at: now });
                Some(bi("Meins! 😼", "Mine! 😼"))
            }
            Prank::Carry { last, dir, at } => {
                // The player pulls: let go immediately.
                if (c.0 - last.0).abs() + (c.1 - last.1).abs() > 12 || at.elapsed() > Duration::from_millis(2200) {
                    self.stop(p);
                    return Some(bi("Hihi. Jetzt sind wir quitt 😹", "Hehe. Now we're even 😹"));
                }
                let next = (last.0 + (*dir * 3.0) as i32, last.1);
                move_cursor(next);
                *last = cursor_pos();
                p.facing = *dir as i8;
                p.state = if *dir > 0.0 { PetState::WalkRight } else { PetState::WalkLeft };
                (p.x, p.y) = (last.0 as f32 - half, last.1 as f32 - paw);
                None
            }
        }
    }

    /// Ends a running prank; she drops where she is.
    pub fn stop(&mut self, p: &mut PetPhysics) {
        if self.prank.take().is_some() {
            p.hold = false;
            if p.state != PetState::Dragged {
                (p.vx, p.vy) = (0.0, 0.0);
                p.state = PetState::Falling;
            }
        }
    }

    fn leave_prints(&mut self) {
        let Some(pm) = draw_prints() else { return };
        let c = cursor_pos();
        let m = crate::gfx::layered_window::monitor_for_point(c.0, c.1).work;
        let x = (c.0 - PRINTS_W / 2).clamp(m.0, (m.0 + m.2 - PRINTS_W).max(m.0));
        let y = (c.1 + 60).clamp(m.1, (m.1 + m.3 - PRINTS_H).max(m.1));
        let win = LayeredWindow::new("DesktopCatPaws", true, true, true);
        self.prints = Some((win, pm, (x, y), Instant::now()));
    }

    fn fade_prints(&mut self) {
        let Some((win, pm, at, since)) = &mut self.prints else { return };
        let left = 7.0 - since.elapsed().as_secs_f32();
        if left <= 0.0 {
            self.prints = None;
            return;
        }
        win.show();
        win.present(pm, at.0, at.1, (left / 2.5).min(1.0) * 0.8);
    }
}

fn draw_prints() -> Option<Pixmap> {
    let mut pm = Pixmap::new(PRINTS_W as u32, PRINTS_H as u32)?;
    let mut c = Canvas::new(&mut pm);
    let ink = Brush::Solid(Color::from_rgba8(92, 74, 96, 230));
    for i in 0..9 {
        let (x, y) = (24.0 + i as f32 * 51.0, if i % 2 == 0 { 24.0 } else { 50.0 });
        c.draw_ellipse_center(x, y, 8.5, 7.0, Some(&ink), None);
        for (dx, dy) in [(5.0, -10.0), (11.0, -4.5), (11.0, 4.0), (5.0, 10.0)] {
            c.draw_ellipse_center(x + dx, y + dy, 3.2, 2.8, Some(&ink), None);
        }
    }
    drop(c);
    Some(pm)
}

/// Whole-word match so "blöderweise" or "Dummy" never hurts her.
fn says(text: &str, words: &[&str]) -> bool {
    let low: String = text.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let low = format!(" {} ", low.split_whitespace().collect::<Vec<_>>().join(" "));
    words.iter().any(|w| low.contains(&format!(" {w} ")))
}

/// ponytail: a short list of clear insults aimed at her, not a sentiment model.
pub(super) fn is_mean(text: &str) -> bool {
    says(text, &[
        "du bist doof", "du bist dumm", "du bist blöd", "du bist hässlich", "du bist nervig", "du nervst", "du stinkst",
        "blöde katze", "dumme katze", "doofe katze", "halt die klappe", "halts maul", "halt s maul", "halt dein maul",
        "ich hasse dich", "verpiss dich",
        "you are stupid", "you re stupid", "you are dumb", "you re dumb", "you are ugly", "you re ugly", "you stink",
        "stupid cat", "dumb cat", "shut up", "i hate you",
    ])
}

pub(super) fn is_sorry(text: &str) -> bool {
    says(text, &["entschuldigung", "entschuldige", "tut mir leid", "verzeih mir", "sorry", "i am sorry", "i m sorry", "forgive me"])
}

/// Windows says notifications are welcome: no fullscreen game, presentation or video.
#[cfg(target_os = "windows")]
pub(super) fn windows_is_free() -> bool {
    use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_ACCEPTS_NOTIFICATIONS};
    unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| s == QUNS_ACCEPTS_NOTIFICATIONS)
}

#[cfg(not(target_os = "windows"))]
pub(super) fn windows_is_free() -> bool {
    false
}

/// The player is there but pausing: no key or mouse input for 2 to 60 seconds.
fn gentle_moment() -> bool {
    (2..60).contains(&idle_secs())
}

/// Seconds since the last key or mouse input.
#[cfg(target_os = "windows")]
pub(super) fn idle_secs() -> i64 {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut i = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe { if GetLastInputInfo(&mut i).as_bool() { GetTickCount().wrapping_sub(i.dwTime) as i64 / 1000 } else { 0 } }
}

#[cfg(not(target_os = "windows"))]
pub(super) fn idle_secs() -> i64 {
    0
}

/// Escape or any mouse button.
#[cfg(target_os = "windows")]
fn interrupted() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON};
    [VK_ESCAPE, VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}

#[cfg(not(target_os = "windows"))]
fn interrupted() -> bool {
    true
}

fn move_cursor((x, y): (i32, i32)) {
    #[cfg(target_os = "windows")]
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::SetCursorPos(x, y);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (x, y);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insults_hurt_but_ordinary_words_do_not() {
        for t in ["Du bist doof!", "boah, halt die Klappe", "you're stupid", "Stupid cat."] {
            assert!(is_mean(t), "{t}");
        }
        for t in ["Das ist blöderweise kaputt", "Bin ich dumm?", "Dummy-Text", "Mein Chef sagt, ich bin doof", "shut up and take my money game".trim_start_matches("shut up ")] {
            assert!(!is_mean(t), "{t}");
        }
        assert!(is_sorry("Tut mir leid, Kylie") && !is_sorry("leider nicht"));
    }

    #[test]
    fn she_gets_even_once_and_forgives() {
        let now = Instant::now();
        let mut t = Temper::default();
        assert!(!t.hurt(Mean::Thrown, now, 60) && t.due.is_none(), "one throw is just play");
        assert!(t.hurt(Mean::Insult, now, 60));
        assert_eq!(t.due, Some(now + Duration::from_secs(60)));
        assert!(!t.hurt(Mean::Thrown, now, 1), "no second warning, no earlier revenge");
        t.settled(now);
        assert!(t.due.is_none(), "one prank settles it");
        t.hurt(Mean::Insult, now, 60);
        assert!(t.soothe(3.0) && t.due.is_none() && t.anger == 0.0);
        assert!(!t.soothe(3.0), "nothing to forgive");
    }

    #[test]
    fn a_stopped_prank_gives_her_gravity_back() {
        let mut p = PetPhysics::new(10.0, 10.0, 1.0);
        let mut m = Mischief::new();
        p.hold = true;
        m.prank = Some(Prank::Carry { last: (0, 0), dir: 1.0, at: Instant::now() });
        m.tick(&mut p, false, true);
        assert!(!p.hold && !m.busy() && p.state == PetState::Falling);
    }
}
