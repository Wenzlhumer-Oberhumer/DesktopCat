//! "Unser Jahr mit Kylie" on the desktop (8.0): the album opens in front of everything, the real
//! Kylie sits beside it, and a small card holds pause, back, music and saving as pictures.

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{Datelike, Local};

use crate::config::Config;
use crate::dialogs::{bi, is_en};
use crate::game::review::{self as data, Chapter};
use crate::gfx::layered_window::{monitor_for_point, MonitorRect, WinEvent};
use crate::memory_store::MemoryStore;
use crate::music::{self, Track};
use crate::paths;
use crate::windows::desk_card::{Btn, CardEvent, DeskCard, Row};
use crate::windows::pet_window::{PetPhysics, PetState};
use crate::windows::review_art::{self as art, Album, View};
use crate::windows::stage::Stage;

/// How long a page takes to turn.
const TURN: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Prev,
    Next,
    Pause,
    Sound,
    Save,
    Folder,
    Again,
    Year(i32),
    Wagon(usize),
}

#[derive(Clone, Copy, Debug)]
struct Turn {
    other: usize,
    other_t: f32,
    p: f32,
    back: bool,
}

/// Which page is open and how far it has played.
#[derive(Clone, Debug, Default)]
struct Player {
    page: usize,
    t: f32,
    paused: bool,
    turn: Option<Turn>,
    wagon: Option<usize>,
}

impl Player {
    fn go(&mut self, to: usize, pages: usize, still: bool) {
        if to >= pages || to == self.page || self.turn.is_some_and(|t| t.p < 0.5) {
            return;
        }
        self.turn = (!still).then_some(Turn { other: self.page, other_t: self.t, p: 0.0, back: to < self.page });
        (self.page, self.t) = (to, 0.0);
    }

    /// `len`: seconds the open page plays. A paused album stands still, but a page never hangs in the air.
    fn tick(&mut self, dt: f32, len: f32, pages: usize, still: bool) {
        if let Some(t) = &mut self.turn {
            t.p += dt / TURN;
            if t.p < 1.0 {
                if t.p > 0.55 && !t.back && !self.paused {
                    self.t += dt;
                }
                return;
            }
            self.turn = None;
        }
        if still || self.paused {
            return;
        }
        self.t += dt;
        if self.t >= len && self.page + 1 < pages {
            self.go(self.page + 1, pages, still);
        }
    }

    fn view(&self, still: bool) -> View {
        let t = if still { art::DONE } else { self.t };
        match self.turn {
            None => View { page: self.page, t, turn: None },
            Some(u) => {
                let p = u.p * u.p * (3.0 - 2.0 * u.p);
                // Forward the old page leaves; back the earlier page falls onto the open one.
                if u.back {
                    View { page: u.other, t: u.other_t, turn: Some((self.page, t, 1.0 - p)) }
                } else {
                    View { page: self.page, t, turn: Some((u.other, u.other_t, p)) }
                }
            }
        }
    }
}

pub struct Review {
    on: bool,
    came: bool,
    closing: bool,
    vis: f32,
    year: i32,
    years: Vec<i32>,
    loading: Option<Receiver<Arc<Album>>>,
    album: Option<Arc<Album>>,
    play: Player,
    sound: bool,
    saving: Option<Receiver<Option<PathBuf>>>,
    saved: Option<PathBuf>,
    note: String,
    stage: Stage,
    card: DeskCard<Act>,
    mon: Option<MonitorRect>,
    last: Instant,
    clock: Instant,
    beat: Option<Instant>,
}

/// "zeig mir den Jahresrückblick", "our year". Never a question.
pub fn parse_chat_intent(msg: &str) -> bool {
    let m = msg.to_lowercase();
    let words = m.split_whitespace().count();
    let no = m.split(|c: char| !c.is_alphanumeric()).any(|w| crate::windows::house::NO_COMMAND.contains(&w));
    !m.contains('?') && !no && words <= 7 && (["jahresrückblick", "year in review", "yearly review"].iter().any(|w| m.contains(w)) || (["zeig", "öffne", "show", "open"].iter().any(|w| m.contains(w)) && ["unser jahr", "our year"].iter().any(|w| m.contains(w))))
}

/// Test profiles keep away from the player's own pictures.
fn pictures() -> PathBuf {
    if paths::is_test_mode() { paths::data_dir().join("Pictures") } else { paths::pictures_dir() }
}

fn folders(store: &MemoryStore) -> Vec<PathBuf> {
    vec![pictures(), store.path.with_file_name("album").join(store.game_profile())]
}

/// Every page as a PNG of 1920 × 1200. Each is finished beside its place first; a second save replaces the first.
fn export(al: &Album, dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for i in 0..al.chapters.len() {
        let pm = art::picture(al, i, art::DONE, 2.0).ok_or(std::io::ErrorKind::OutOfMemory)?;
        let png = pm.encode_png().map_err(std::io::Error::other)?;
        let name: String = art::name(&al.chapters[i]).chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
        let tmp = dir.join("neu.tmp");
        std::fs::write(&tmp, png)?;
        std::fs::rename(&tmp, dir.join(format!("{:02}_{name}.png", i + 1)))?;
    }
    Ok(())
}

/// Album on the screen: left, top, pixels per unit. Below it stays room for Kylie and the card.
fn place(work: (i32, i32, i32, i32), dpi: f32) -> (f32, f32, f32) {
    let (w, h) = (work.2 as f32, work.3 as f32);
    let k = ((h - 225.0 * dpi) / art::H).min(w * 0.84 / art::W).max(0.3);
    (work.0 as f32 + (w - art::W * k) / 2.0, work.1 as f32 + 38.0 * dpi, k)
}

impl Review {
    pub fn card_id(&self) -> Option<isize> {
        self.card.win_id()
    }

    pub fn new() -> Self {
        Self { on: false, came: false, closing: false, vis: 0.0, year: 0, years: vec![], loading: None, album: None, play: Player::default(), sound: true, saving: None, saved: None, note: String::new(), stage: Stage::new("DesktopCatYear", true), card: DeskCard::new(true), mon: None, last: Instant::now(), clock: Instant::now(), beat: None }
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    /// True once after it was opened.
    pub fn just_came(&mut self) -> bool {
        std::mem::take(&mut self.came)
    }

    /// The album's window: the season world belongs behind it.
    pub fn win_id(&self) -> Option<isize> {
        self.stage.win().map(|w| w.id())
    }

    pub fn open(&mut self, cfg: &Config, store: &MemoryStore) {
        if self.on && !self.closing {
            return;
        }
        self.years = data::years(store, &folders(store), Local::now());
        self.year = data::default_year(&self.years, Local::now());
        (self.on, self.came, self.closing, self.vis, self.mon) = (true, true, false, 0.0, None);
        self.sound = cfg.get_bool("pet.sound_enabled", true);
        (self.last, self.clock) = (Instant::now(), Instant::now());
        self.load(cfg, store);
    }

    fn load(&mut self, cfg: &Config, store: &MemoryStore) {
        let y = data::read(store, &folders(store), &crate::game::pets(store), &cfg.get_str("pet.user_name", ""), &cfg.get_str("fun.worn", ""), self.year, Local::now());
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(Album::new(y));
        });
        (self.loading, self.album, self.play) = (Some(rx), None, Player::default());
        (self.saving, self.saved) = (None, None);
        self.note.clear();
    }

    /// Slides away.
    pub fn leave(&mut self) {
        self.closing = true;
    }

    /// Gone at once.
    pub fn close(&mut self, cfg: &Config, pet: &mut PetPhysics) {
        if !self.on {
            return;
        }
        if pet.floor.take().is_some() && pet.state != PetState::Dragged {
            (pet.state, pet.vx, pet.vy) = (PetState::Falling, 0.0, 0.0);
        }
        self.suspend(cfg);
        (self.on, self.album, self.loading) = (false, None, None);
    }

    fn suspend(&mut self, cfg: &Config) {
        if self.beat.take().is_some() {
            music::rehearse(cfg, None);
        }
        self.stage.close();
        self.card.hide();
    }

    /// Every frame. `may`: nothing in full screen, no meeting, the pet may be seen.
    pub fn tick(&mut self, cfg: &Config, pet: &mut PetPhysics, pet_win: isize, may: bool) {
        if !self.on {
            return;
        }
        let dt = self.last.elapsed().as_secs_f32().min(0.1);
        self.last = Instant::now();
        if !may {
            // It waits, on the same page, until the screen is free again.
            self.play.paused = true;
            self.suspend(cfg);
            return;
        }
        let still = cfg.get_bool("ui.reduced_motion", false);
        if let Some(rx) = &self.loading {
            match rx.try_recv() {
                Ok(a) => (self.album, self.loading) = (Some(a), None),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => return self.close(cfg, pet),
            }
        }
        self.vis = match (still, self.closing) {
            (true, c) => if c { 0.0 } else { 1.0 },
            (_, true) => (self.vis - dt / 0.35).max(0.0),
            _ if self.album.is_some() => (self.vis + dt / 0.7).min(1.0),
            _ => self.vis,
        };
        if self.closing && self.vis <= 0.0 {
            return self.close(cfg, pet);
        }
        let Some(al) = self.album.clone() else { return };
        if self.vis >= 1.0 && !self.closing {
            self.play.tick(dt, art::seconds(&al.chapters[self.play.page], &al), al.chapters.len(), still);
        }
        if let Some(rx) = &self.saving {
            match rx.try_recv() {
                Ok(Some(p)) => {
                    self.note = bi("Alle Seiten liegen jetzt als Bilder in deinem Ordner.", "All pages are in your folder as pictures now.").into();
                    (self.saved, self.saving) = (Some(p), None);
                }
                Ok(None) | Err(TryRecvError::Disconnected) => {
                    self.note = bi("Das Speichern hat nicht geklappt. Ist noch Platz auf der Festplatte?", "Saving did not work. Is there room left on the disk?").into();
                    self.saving = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        let half = pet.window_size() / 2;
        let beat = self.beat.is_none_or(|b| b.elapsed() > Duration::from_millis(500));
        let mon = match self.mon {
            Some(m) if !beat => m,
            old => {
                let (x, y) = old.map_or((pet.x as i32 + half, pet.y as i32 + half), |m| (m.full.0 + m.full.2 / 2, m.full.1 + m.full.3 / 2));
                monitor_for_point(x, y)
            }
        };
        self.mon = Some(mon);
        if beat {
            self.beat = Some(Instant::now());
            // Straight under Kylie, so she always sits in front of her album.
            if let Some(w) = self.stage.win() {
                w.place_below(pet_win);
            }
            music::rehearse(cfg, (self.sound && !self.play.paused && !self.closing).then_some(Track::Year));
        }
        let dpi = mon.dpi_scale();
        let (x, y, k) = place(mon.work, dpi);
        self.guide(pet, &al, mon.work, x, k, still);
        if self.stage.due(if still { 4.0 } else { 30.0 }) {
            let (v, vis, t) = (self.play.view(still), self.vis, self.clock.elapsed().as_secs_f32());
            // Comes up from below and leaves the same way.
            let rise = (1.0 - vis).powi(2) * 160.0 * dpi;
            // Without a graphics card only the album itself is drawn, not the night around it.
            let full = crate::gfx::gpu_wanted();
            let m = 60.0 * k;
            let (wx, wy, ww, wh) = mon.work;
            let rect = if full { mon.work } else { ((x - m).max(wx as f32) as i32, (y - m).max(wy as f32) as i32, ((art::W * k + 2.0 * m) as i32).min(ww), ((art::H * k + 2.0 * m) as i32).min(wh)) };
            self.stage.frame(rect, Box::new(move |c| {
                if full {
                    art::backdrop(c, rect.2 as f32, rect.3 as f32, vis, t, dpi);
                }
                c.translate(x - rect.0 as f32, y - rect.1 as f32 + rise);
                let z = 0.85 + 0.15 * vis;
                c.translate(art::W * k * (1.0 - z) / 2.0, 0.0);
                c.scale(k * z, k * z);
                if vis > 0.05 {
                    art::book(c, &al, v);
                }
            }));
        }
        if self.vis >= 1.0 {
            let (title, rows) = self.rows();
            self.card.keys = vec![(0x25, Act::Prev), (0x27, Act::Next), (0x20, Act::Pause)];
            let first = !self.card.is_open();
            self.card.show(&title, false, rows, (mon.work.0 + mon.work.2 / 2, mon.work.1 + mon.work.3));
            if first {
                self.card.take_focus();
            }
        }
    }

    /// She sits beside the album and dances where there is something to celebrate.
    fn guide(&self, p: &mut PetPhysics, al: &Album, work: (i32, i32, i32, i32), x: f32, k: f32, still: bool) {
        if p.hold || p.away || p.state == PetState::Dragged {
            return;
        }
        let half = p.window_size() as f32 / 2.0;
        let mid = p.x + half;
        let (a, b) = ((x + 40.0 * k).max(work.0 as f32 + half), x + 190.0 * k);
        p.floor = Some(((work.1 + work.3) as f32, a.min(mid), b.max(mid)));
        if p.still() || p.sleep_override {
            return;
        }
        if !(a - 3.0..=b + 3.0).contains(&mid) {
            if matches!(p.state, PetState::Idle | PetState::Sleep) {
                let to = (a + b) / 2.0 - half;
                p.wander_target = Some((to, p.y, false));
                p.state = if to > p.x { PetState::WalkRight } else { PetState::WalkLeft };
            }
        } else if p.state == PetState::Idle && !still {
            let party = matches!(al.chapters.get(self.play.page), Some(Chapter::Lights(_) | Chapter::Family | Chapter::Village(_)));
            p.set_reaction(if party && !self.play.paused { PetState::Dance } else { PetState::Sit }, 2.5);
        }
    }

    fn rows(&self) -> (String, Vec<Row<Act>>) {
        let Some(al) = &self.album else { return (String::new(), vec![]) };
        let (i, n) = (self.play.page, al.chapters.len());
        let title = format!("📖 {} · {}/{n}", art::name(&al.chapters[i]), i + 1);
        let last = i + 1 == n;
        let mut v = vec![Row::Buttons(vec![
            Btn::new(bi("‹ Zurück", "‹ Back"), Act::Prev).enabled(i > 0),
            if self.play.paused { Btn::new(bi("▶ Weiter", "▶ Play"), Act::Pause).accent() } else { Btn::new(bi("⏸ Pause", "⏸ Pause"), Act::Pause) },
            if last { Btn::new(bi("↺ Noch einmal", "↺ Once more"), Act::Again) } else { Btn::new(bi("Blättern ›", "Turn page ›"), Act::Next) },
            Btn::new(if self.sound { bi("🎵 Musik", "🎵 Music") } else { bi("🔇 Musik", "🔇 Music") }, Act::Sound).on(self.sound),
        ])];
        let mut more = vec![Btn::new(if self.saving.is_some() { bi("💾 Speichere …", "💾 Saving …") } else { bi("💾 Als Bilder speichern", "💾 Save as pictures") }, Act::Save).enabled(self.saving.is_none())];
        if self.saved.is_some() {
            more.push(Btn::new(bi("📂 Ordner öffnen", "📂 Open folder"), Act::Folder).accent());
        }
        more.extend(self.years.iter().filter(|y| **y != self.year).take(3).map(|y| Btn::new(y.to_string(), Act::Year(*y))));
        if let data::Chapter::Village(facts) = &al.chapters[i] {
            v.push(Row::Small(bi("Wähle einen Waggon und hör Kylie zu.", "Choose a carriage to hear Kylie’s memory.").into()));
            v.push(Row::Buttons(facts.iter().enumerate().rev().map(|(index, f)| {
                Btn::new(format!("{} {}", f.icon, f.n), Act::Wagon(index)).on(self.play.wagon == Some(index))
            }).collect()));
            if let Some(f) = self.play.wagon.and_then(|idx| facts.get(idx)) {
                let story = match f.icon {
                    "🐟" => bi("Ich habe jeden einzeln gegrüßt. Einer hat zurückgeblubbert.", "I greeted each one. One bubbled back."),
                    "🥕" => bi("Die kleinste Karotte hatte zwei Beine. Ich hab sie bis zur Küche getragen.", "The tiniest carrot had two legs. I carried it to the kitchen."),
                    "🍲" => bi("Ich durfte den Löffel ablecken. Danach war er im Rezept verschwunden.", "I got to lick the spoon. It disappeared from the recipe after that."),
                    "☕" => bi("Am Fenster steht noch eine Tasse. Falls jemand seine Geschichte weitererzählen will.", "One cup is still by the window. In case somebody wants to finish their story."),
                    _ => bi("Auf der Rückfahrt habe ich dem Bahnhof gewinkt. Er kam tatsächlich wieder.", "I waved to the station on the way home. It really did come back."),
                };
                v.push(Row::Text(format!("{} {} · {story}", f.n, f.label)));
            }
        }
        v.push(Row::Buttons(more));
        if !self.note.is_empty() {
            v.push(Row::Small(self.note.clone()));
        }
        (title, v)
    }

    pub fn handle_event(&mut self, ev: &WinEvent, cfg: &Config, store: &MemoryStore) {
        if !self.on || self.closing {
            return;
        }
        match self.card.handle_event(ev) {
            Some(CardEvent::Act(a)) => self.act(a, cfg, store),
            Some(CardEvent::Close | CardEvent::Back) => self.leave(),
            None => {}
        }
    }

    fn act(&mut self, a: Act, cfg: &Config, store: &MemoryStore) {
        let Some(al) = self.album.clone() else { return };
        let (n, still) = (al.chapters.len(), cfg.get_bool("ui.reduced_motion", false));
        match a {
            Act::Prev => self.play.go(self.play.page.wrapping_sub(1), n, still),
            Act::Next => self.play.go(self.play.page + 1, n, still),
            Act::Again => {
                self.play.paused = false;
                self.play.go(0, n, still);
            }
            Act::Wagon(idx) => {
                if matches!(&al.chapters[self.play.page], data::Chapter::Village(f) if idx < f.len()) {
                    self.play.paused = true;
                    self.play.wagon = Some(idx);
                }
            }
            Act::Pause => self.play.paused = !self.play.paused,
            Act::Sound => self.sound = !self.sound,
            Act::Year(y) => {
                self.year = y;
                self.vis = 0.0;
                self.load(cfg, store);
            }
            Act::Folder => {
                if let Some(p) = &self.saved {
                    let _ = std::process::Command::new("explorer").arg(p).spawn();
                }
            }
            Act::Save if self.saving.is_none() => {
                let dir = pictures().join(if is_en() { format!("Our year {}", self.year) } else { format!("Unser Jahr {}", self.year) });
                let (tx, rx) = channel();
                self.note.clear();
                self.saving = Some(rx);
                std::thread::spawn(move || {
                    let done = export(&al, &dir).map_err(|e| super::log_line(&format!("review export: {e}")));
                    let _ = tx.send(done.is_ok().then_some(dir));
                });
            }
            Act::Save => {}
        }
        // Music follows at once.
        self.beat = self.beat.map(|_| crate::ago(Duration::from_secs(1)));
    }
}

/// Once a year, at its end, she asks whether to look at the album together. Never twice.
pub fn invite(store: &MemoryStore) -> Option<&'static str> {
    let now = Local::now();
    if !matches!((now.month(), now.day()), (12, 27..) | (1, 1..=14)) {
        return None;
    }
    let years = data::years(store, &folders(store), now);
    let year = data::default_year(&years, now);
    let key = format!("review:told:{year}");
    if store.get_stat(&key).is_some() {
        return None;
    }
    store.set_stat(&key, "1");
    Some(bi("Ich habe ein Album gebastelt: Unser Jahr! Rechtsklick auf mich, dann „Unser Jahr“.", "I made an album: our year! Right-click me, then “Our year”."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::review::tests::{at, rich};

    #[test]
    fn the_album_turns_pauses_and_goes_back() {
        let mut p = Player::default();
        let run = |p: &mut Player, secs: f32| (0..(secs * 50.0) as i32).for_each(|_| p.tick(0.02, 3.0, 3, false));
        run(&mut p, 2.0);
        p.paused = true;
        let was = p.t;
        run(&mut p, 20.0);
        assert_eq!((p.page, p.t), (0, was), "paused is paused");
        p.paused = false;
        run(&mut p, 1.2);
        assert!(p.page == 1 && p.turn.is_some(), "turns by itself");
        run(&mut p, 1.5);
        p.go(0, 3, false);
        let v = p.view(false);
        assert!(p.page == 0 && v.page == 1 && v.turn.is_some_and(|t| t.0 == 0 && t.2 > 0.99), "the earlier page falls onto the open one");
        p.paused = true;
        run(&mut p, 2.0);
        assert!(p.turn.is_none(), "a page never hangs in the air");
        p.go(usize::MAX, 3, false);
        assert_eq!(p.page, 0, "nothing before the cover");
        p.paused = false;
        run(&mut p, 60.0);
        assert_eq!((p.page, p.turn.is_none()), (2, true), "stays on the letter");
        // Reduced motion: no turning, everything there at once, and only the player turns pages.
        let mut p = Player::default();
        (0..5000).for_each(|_| p.tick(0.02, 3.0, 3, true));
        assert_eq!((p.page, p.view(true)), (0, View { page: 0, t: art::DONE, turn: None }));
        p.go(1, 3, true);
        assert!(p.page == 1 && p.turn.is_none());
    }

    #[test]
    fn it_fits_every_screen_and_leaves_room_below() {
        for (w, h) in [(1366, 728), (1920, 1040), (2560, 1400), (3840, 2110), (3440, 1400), (1080, 1880)] {
            let mon = MonitorRect { full: (0, 0, w, h + 40), work: (0, 0, w, h), is_primary: true };
            let (x, y, k) = place(mon.work, mon.dpi_scale());
            assert!(x > 0.0 && x + art::W * k < w as f32 && y + art::H * k < h as f32 - 120.0 && k > 0.5, "{w}x{h}: {x} {y} {k}");
        }
    }

    #[test]
    fn saves_every_page_and_offers_all_buttons() {
        let (store, dirs) = rich("review_app");
        let y = data::read(&store, &dirs, &crate::game::pets(&store), "Boss", "", 2026, at(2026, 12, 23));
        let mut r = Review::new();
        (r.on, r.year, r.years, r.album) = (true, 2026, vec![2026, 2025], Some(Album::new(y)));
        let al = r.album.clone().unwrap();
        let (title, rows) = r.rows();
        assert!(title.contains(&format!("1/{}", al.chapters.len())) && rows.len() == 2);
        let dir = store.path.with_file_name("export");
        let small = Album { year: al.year.clone(), chapters: al.chapters[..2].to_vec(), photos: vec![] };
        export(&small, &dir).unwrap();
        export(&small, &dir).unwrap();
        let files: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|f| f.file_name().into_string().unwrap()).collect();
        assert_eq!(files.len(), 2, "{files:?}");
        assert_eq!(image::image_dimensions(dir.join(files.iter().find(|f| f.starts_with("01_")).unwrap())).unwrap(), (1920, 1200));
        r.play.page = al.chapters.iter().position(|c| matches!(c, data::Chapter::Village(_))).unwrap();
        let cfg = Config::load(store.path.with_file_name("config.json"));
        r.act(Act::Wagon(0), &cfg, &store);
        assert!(r.play.paused && r.rows().1.iter().any(|row| matches!(row, Row::Text(text) if text.contains('·'))));
        let card = DeskCard::picture(&title, &rows);
        card.save_png(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/qa-native/review_card.png")).unwrap();
    }

    #[test]
    fn chat_opens_it_only_when_asked() {
        for yes in ["Zeig mir den Jahresrückblick", "jahresrückblick", "zeig unser Jahr!", "show our year", "open the year in review"] {
            assert!(parse_chat_intent(yes), "{yes}");
        }
        for no in ["Wie war unser Jahr?", "unser Jahr war schön", "bitte kein Jahresrückblick", "our year was great"] {
            assert!(!parse_chat_intent(no), "{no}");
        }
    }
}
