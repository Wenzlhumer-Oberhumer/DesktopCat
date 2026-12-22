//! While Kylie sleeps, a dream floats above her now and then. Click-through, silent, and gone
//! the moment she wakes up, speaks or leaves the screen.

use std::time::{Duration, Instant};

use tiny_skia::Pixmap;

use crate::config::Config;
use crate::game::village::{self, Dream};
use crate::gfx::layered_window::{monitor_for_point, LayeredWindow};
use crate::gfx::Canvas;
use crate::memory_store::MemoryStore;
use crate::windows::village_art::{self, DH, DW};

const LENGTH: f32 = 50.0;

#[derive(Default)]
pub struct DreamBubble {
    win: Option<LayeredWindow>,
    now: Option<(&'static Dream, Instant)>,
    asleep: Option<Instant>,
    /// Seconds of sleep until the next dream.
    wait: f32,
    vis: f32,
    drawn: Option<Instant>,
}

impl DreamBubble {
    /// `may`: she sleeps on the desktop and nothing else is in the way.
    pub fn tick(&mut self, cfg: &Config, store: &MemoryStore, may: bool, head: (i32, i32), topmost: bool) {
        let may = may && cfg.get_bool("fun.dreams", true);
        if !may {
            self.asleep = None;
        } else if self.asleep.is_none() {
            self.asleep = Some(Instant::now());
            self.wait = 12.0 + rand::random::<f32>() * 30.0;
        }
        if self.now.is_none() && self.asleep.is_some_and(|t| t.elapsed().as_secs_f32() > self.wait) {
            let now = chrono::Local::now().timestamp() as f64;
            let d = village::pick_dream(store, now, rand::random());
            village::note_dream(store, d, now);
            self.now = Some((d, Instant::now()));
        }
        let Some((d, start)) = self.now else { return };
        let still = cfg.get_bool("ui.reduced_motion", false);
        let age = start.elapsed().as_secs_f32();
        // Ten pictures a second are plenty for a dream.
        let pause = Duration::from_millis(if still && self.vis >= 1.0 { 1000 } else { 100 });
        if self.drawn.is_some_and(|t| t.elapsed() < pause) && may {
            return;
        }
        let goal = if may && age < LENGTH { 1.0 } else { 0.0 };
        // By the clock, so a busy PC doesn't stretch it.
        let step = if still { 1.0 } else { self.drawn.map_or(0.1, |t| t.elapsed().as_secs_f32()).min(0.5) * 1.2 };
        self.vis = if goal > self.vis { (self.vis + step).min(1.0) } else { (self.vis - step).max(0.0) };
        // Hidden cats take their dreams along at once.
        if self.vis <= 0.0 || !may {
            (self.now, self.vis, self.drawn) = (None, 0.0, None);
            if let Some(w) = &mut self.win {
                w.hide();
            }
            self.asleep = self.asleep.map(|_| Instant::now());
            self.wait = 240.0 + rand::random::<f32>() * 360.0;
            return;
        }
        self.drawn = Some(Instant::now());
        let work = monitor_for_point(head.0, head.1);
        let k = work.dpi_scale().clamp(1.0, 3.0);
        let (w, h) = ((DW * k) as i32, (DH * k) as i32);
        let Some(mut pm) = Pixmap::new(w as u32, h as u32) else { return };
        let mut c = Canvas::new(&mut pm);
        c.scale(k, k);
        village_art::dream(&mut c, d.id, if still { 3.0 } else { age + 1.0 });
        let (wx, wy, ww, wh) = work.work;
        let x = (head.0 - w / 2).clamp(wx, wx + (ww - w).max(0));
        let y = (head.1 - h - (10.0 * k) as i32).clamp(wy, wy + (wh - h).max(0));
        let win = self.win.get_or_insert_with(|| LayeredWindow::new("DesktopCatDream", topmost, true, true));
        win.show();
        win.present(&pm, x, y, self.vis);
    }

    #[cfg(test)]
    fn visible(&self) -> bool {
        self.now.is_some() && self.vis > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "opens a small window briefly"]
    fn dreams_come_and_go_with_her_sleep() {
        let store = crate::game::test_store("dream_window");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        let mut b = DreamBubble::default();
        let head = (400, 700);
        b.tick(&cfg, &store, true, head, true);
        assert!(!b.visible(), "not in the first second");
        b.wait = 0.0;
        let run = |b: &mut DreamBubble, may: bool, ms: u64| {
            let end = Instant::now() + Duration::from_millis(ms);
            while Instant::now() < end {
                b.tick(&cfg, &store, may, head, true);
                std::thread::sleep(Duration::from_millis(15));
            }
        };
        for _ in 0..40 {
            run(&mut b, true, 100);
            if b.vis >= 1.0 {
                break;
            }
        }
        assert!(b.visible() && b.vis >= 1.0);
        let total: i64 = village::DREAMS.iter().map(|d| village::Look::new(&store).dreamed(d.id)).sum();
        assert_eq!(total, 1, "written into the diary once");
        run(&mut b, false, 60);
        assert!(!b.visible(), "gone the moment she wakes up");
        cfg.set_bool("fun.dreams", false);
        b.wait = 0.0;
        run(&mut b, true, 300);
        assert!(!b.visible(), "can be switched off");
    }
}
