//! The village on the desktop (8.0). The whole width of the screen becomes the map or one of its
//! places, with the wallpaper as sky and the real Kylie walking around in it. Things are clicked
//! where they are; a small card offers the same and everything else, for the keyboard too.
//! The rules live in `game::village`, the pictures in `windows::village_art`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::config::Config;
use crate::dialogs::bi;
use crate::game::{money::{self, Consent}, shop, village};
use crate::game::village::{Bed, Catch, FeastState, Order, Song, BEDS, BITES, CROPS, DREAMS, FEASTS, GOODS, PRIZES, RECIPES, REGULARS, STEPS, STOPS};
use crate::gfx::layered_window::{desktop_seen, monitor_for_point, CursorShape, LayeredWindow, MonitorRect, WinEvent, WinEventKind};
use crate::gfx::text::{measure_text, FontStyle};
use crate::gfx::{Brush, Canvas, Pen, RectF};
use crate::memory_store::MemoryStore;
use crate::music;
use crate::season_world::ActiveTheme;
use crate::sound::play_sound;
use crate::story::Story;
use crate::windows::desk_card::{Btn, CardEvent, DeskCard, Row};
use crate::windows::floating_card::{bg_top, border_col, text_white};
use crate::windows::house::{self, Sky};
use crate::windows::stage::{Draw, Rect, Stage};
use crate::windows::village_art::{self as art, Air, Line as Rod, PLACES};
use crate::windows::{PetPhysics, PetState};
use super::village_tale::{self as tale, Do, Tale};

/// For the menu, which only knows the settings.
pub static ON: AtomicBool = AtomicBool::new(false);

const RIDE_SECS: f32 = 25.0;
const LIFT_SECS: f32 = 1.4;
const SWAPS: usize = 6;
/// How long a fish stays on the hook. It loses nothing but its way: the next one comes.
const HOOK: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Place {
    #[default]
    Map,
    Market,
    Garden,
    Beach,
    Kitchen,
    Cafe,
    Station,
    Fair,
    Band,
    Dreams,
    Feasts,
    /// Top of the lighthouse; the story leads there.
    Tower,
}

/// Same order as `PLACES`; None = the post opens its letters.
const ICONS: [(Option<Place>, (&str, &str)); 9] = [
    (None, ("✉ Post", "✉ Post")),
    (Some(Place::Market), ("🧺 Markt", "🧺 Market")),
    (Some(Place::Garden), ("🌱 Garten", "🌱 Garden")),
    (Some(Place::Beach), ("🎣 Strand", "🎣 Beach")),
    (Some(Place::Kitchen), ("🍳 Küche", "🍳 Kitchen")),
    (Some(Place::Cafe), ("☕ Café", "☕ Café")),
    (Some(Place::Station), ("🚂 Bahnhof", "🚂 Station")),
    (Some(Place::Fair), ("🎪 Jahrmarkt", "🎪 Fair")),
    (Some(Place::Band), ("🎸 Bandprobe", "🎸 Band")),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Act {
    /// The card, with its first page.
    Open,
    Book(bool),
    Mat,
    Go(Place),
    Home,
    Post,
    Crop(usize),
    Bed(usize),
    Line,
    Payer,
    Ask(&'static str, i64),
    Buy(bool),
    Cook(&'static str),
    Pot(&'static str),
    Try,
    Serve(usize),
    Board(usize),
    Remember(usize),
    Arrive,
    GetOff,
    Cans,
    Cups,
    Pairs,
    Throw,
    Pick(usize),
    Flip(usize),
    Next,
    Quit,
    Trade(&'static str),
    Play,
    Song(usize),
    Beat(usize, usize),
    Toggle(&'static str, bool),
    Louder(i64),
    Dream(usize),
    Celebrate(usize),
    Feast(usize),
    /// To where the story goes on, and listen.
    Listen,
    Shut,
    Tale(Do),
}

struct Cast {
    at: Instant,
    /// Seconds until something bites, and what.
    wait: f32,
    id: &'static str,
}

struct Trip {
    stop: usize,
    at: Instant,
    tale: (&'static str, &'static str),
    souvenir: bool,
    /// Skipped or arrived.
    over: bool,
}

enum Game {
    Cans { left: u32, hits: usize, start: Instant, thrown: Option<(Instant, f32)> },
    Cups { ball: usize, start: Instant, swaps: [usize; SWAPS], picked: Option<usize> },
    Pairs { cards: Vec<usize>, open: Vec<usize>, found: Vec<usize>, tries: i64 },
}

/// What is going on at the place Kylie is at. Forgotten when she leaves it.
#[derive(Default)]
struct Doing {
    book: bool,
    mat: bool,
    buy: Option<(&'static str, i64)>,
    rain: Option<(usize, Instant)>,
    cast: Option<Cast>,
    up: Option<(&'static str, Instant, Catch)>,
    pot: Vec<&'static str>,
    stir: Option<Instant>,
    tale: Option<(&'static str, &'static str)>,
    trip: Option<Trip>,
    game: Option<Game>,
    playing: Option<Instant>,
    feast: Option<usize>,
    dream: Option<usize>,
    story: Option<Tale>,
}

/// A place in the picture that can be clicked: x, y, w, h, its label and what it does.
struct Spot {
    at: RectF,
    label: String,
    act: Act,
}

/// Where the picture lies on the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Geo {
    rect: Rect,
    /// Screen position of the picture's own corner, and pixels per unit.
    x: f32,
    y: f32,
    k: f32,
    ext: f32,
}

/// The map fills the width. At the places a villager is as tall as Kylie, and the land just goes on to both sides.
fn geo(mon: &MonitorRect, map: bool, kylie: f32) -> Geo {
    let (wx, wy, ww, wh) = mon.work;
    let fit = (ww as f32 / art::W).min(wh as f32 * 0.62 / art::H);
    let k = if map { fit } else { (160.0 * kylie / 112.0).min(fit).max(fit * 0.35) };
    let h = (art::H * k).round() as i32;
    let ext = ((ww as f32 / k - art::W) / 2.0).max(0.0);
    Geo { rect: (wx, wy + wh - h, ww, h), x: wx as f32 + ext * k, y: (wy + wh - h) as f32, k, ext }
}

pub enum Out {
    Say(String),
    Post,
}

pub struct Village {
    on: bool,
    place: Place,
    next: Option<Option<Place>>,
    vis: f32,
    last: Instant,
    mon: Option<MonitorRect>,
    /// Where the picture was drawn last; clicks are measured against it.
    geo: Option<Geo>,
    /// Kylie has just come; other games stop.
    came: bool,
    stage: Stage,
    touch: Option<LayeredWindow>,
    card: DeskCard<Act>,
    /// The card is closed until something in the picture is clicked.
    folded: bool,
    spots: Vec<Spot>,
    shown: String,
    hover: Option<usize>,
    pressed: Option<usize>,
    look: (village::Look, Vec<Order>, Instant),
    /// (account, name, balance)
    purses: Vec<(String, String, i64)>,
    dirty: bool,
    built: Option<Instant>,
    seen: (Instant, bool),
    crop: usize,
    payer: usize,
    song: Option<Song>,
    post_news: bool,
    tracks: u8,
    doing: Doing,
    out: Vec<Out>,
    was_inside: bool,
    clock: Instant,
    /// The next scene of the story here, how many are done, and whether the first season is.
    ahead: (Option<&'static crate::story::Scene>, usize, bool),
    /// On the way to a scene.
    listen: bool,
    /// Where Kylie stands in the picture.
    her: (f32, f32),
}

fn two(t: (&'static str, &'static str)) -> &'static str {
    bi(t.0, t.1)
}

fn now() -> f64 {
    chrono::Local::now().timestamp() as f64
}

fn good_label(id: &str) -> String {
    if id == "fish:" {
        return bi("🐟 Fisch", "🐟 Fish").into();
    }
    village::good(id).map_or_else(|| id.to_string(), |i| format!("{} {}", i.icon, i.name()))
}

/// "1 h 20 min"
fn wait_text(secs: f64) -> String {
    let m = (secs / 60.0).ceil().max(1.0) as i64;
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

fn bed_text(b: Option<Bed>, crop: usize, now: f64) -> String {
    match b {
        None => format!("{} {}", bi("Säen:", "Sow:"), village::good(CROPS[crop].0).map_or("", |g| g.icon)),
        Some(b) => {
            let icon = village::good(CROPS[b.crop].0).map_or("", |g| g.icon);
            if b.progress(now) >= 1.0 {
                format!("{} {icon}", bi("🧺 Ernten:", "🧺 Harvest:"))
            } else if !b.watered {
                format!("💧 {icon} {}", wait_text(b.ripe - now))
            } else {
                format!("{icon} {}", wait_text(b.ripe - now))
            }
        }
    }
}

/// Where the three cups are after `t` seconds of shuffling: (place 0..=2, dip), and whether they rest.
fn cups_at(swaps: &[usize], t: f32, one: f32) -> ([(f32, f32); 3], bool) {
    let mut slot = [0usize, 1, 2]; // slot[cup]
    let t = t.max(0.0); // the ball is still being shown
    let done = (t / one) as usize;
    let mut out = [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)];
    for (n, left) in swaps.iter().enumerate() {
        let a = slot.iter().position(|s| s == left).unwrap_or(0);
        let b = slot.iter().position(|s| *s == left + 1).unwrap_or(1);
        if n == done {
            let k = (t / one).fract();
            let k = k * k * (3.0 - 2.0 * k);
            let dip = (k * std::f32::consts::PI).sin();
            for (cup, s) in slot.iter().enumerate() {
                out[cup] = (*s as f32, 0.0);
            }
            out[a] = (*left as f32 + k, dip);
            out[b] = (*left as f32 + 1.0 - k, -dip);
            return (out, false);
        }
        slot.swap(a, b);
    }
    for (cup, s) in slot.iter().enumerate() {
        out[cup] = (*s as f32, 0.0);
    }
    (out, true)
}

/// "geh ins Dorf", "ab an den Strand", "go to the café" → that place. Short commands only, like the house.
pub fn parse_chat_intent(msg: &str) -> Option<Place> {
    let lower = msg.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    // The kitchen at home answers first; the village has its own word for hers.
    if msg.contains('?') || words.len() > 6 || has(&house::NO_COMMAND) || !has(&["geh", "komm", "lauf", "ab", "fahr", "go", "come", "head", "run", "lass", "let"]) {
        return None;
    }
    let names: [(Place, &[&str]); 9] = [
        (Place::Map, &["dorf", "village"]),
        (Place::Market, &["markt", "market"]),
        (Place::Garden, &["garten", "garden"]),
        (Place::Beach, &["strand", "beach", "angeln", "fishing"]),
        (Place::Kitchen, &["dorfküche"]),
        (Place::Cafe, &["café", "cafe"]),
        (Place::Station, &["bahnhof", "station"]),
        (Place::Fair, &["jahrmarkt", "fair", "funfair"]),
        (Place::Band, &["bandprobe", "band"]),
    ];
    let mut found = names.iter().filter(|n| has(n.1)).map(|n| n.0);
    found.next().filter(|_| found.next().is_none())
}

impl Village {
    pub fn card_id(&self) -> Option<isize> {
        self.card.win_id()
    }

    pub fn new(topmost: bool) -> Self {
        Self {
            on: false,
            place: Place::Map,
            next: None,
            vis: 0.0,
            last: Instant::now(),
            mon: None,
            geo: None,
            came: false,
            stage: Stage::new("DesktopCatVillage", false),
            touch: None,
            card: DeskCard::new(topmost),
            folded: false,
            spots: vec![],
            shown: String::new(),
            hover: None,
            pressed: None,
            look: (village::Look::default(), vec![], crate::ago(Duration::from_secs(60))),
            purses: vec![],
            dirty: true,
            built: None,
            seen: (crate::ago(Duration::from_secs(60)), true),
            crop: 0,
            payer: 0,
            song: None,
            post_news: false,
            tracks: 0,
            doing: Doing::default(),
            out: vec![],
            was_inside: false,
            clock: Instant::now(),
            ahead: (None, 0, false),
            listen: false,
            her: (0.0, 0.0),
        }
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    /// Under a roof right now: no weather.
    pub fn indoors(&self) -> bool {
        self.on
            && match self.place {
                Place::Kitchen | Place::Cafe | Place::Band | Place::Tower => true,
                Place::Station => self.doing.trip.is_some(),
                Place::Fair => self.doing.game.is_some(),
                _ => false,
            }
    }

    /// Off to a place. From home, from another place, or just the map.
    pub fn go(&mut self, cfg: &Config, to: Place) {
        if !self.on {
            self.on = true;
            self.was_inside = house::indoors(cfg);
            if self.was_inside {
                house::go(cfg, false);
            }
            (self.place, self.vis, self.next, self.mon) = (to, 0.0, None, None);
            self.last = Instant::now();
            self.came = true;
            self.arrive_at(cfg);
        } else if to != self.place || self.next.is_some() {
            self.next = Some(Some(to));
        }
        self.folded = false;
        ON.store(true, Ordering::Relaxed);
    }

    /// Straight to where the second season goes on.
    pub fn go_story(&mut self, cfg: &Config, store: &MemoryStore) {
        self.find_story(cfg, store);
        self.listen = self.ahead.0.is_some();
        self.go(cfg, self.ahead.0.map_or(Place::Map, |s| tale::place(&s.id)));
    }

    pub fn leave(&mut self) {
        if self.on {
            self.next = Some(None);
        }
    }

    /// Off to the room at home, or outside, instead of back to where she was.
    pub fn leave_for(&mut self, inside: bool) {
        self.was_inside = inside;
        self.leave();
    }

    /// True once after she came here.
    pub fn just_came(&mut self) -> bool {
        std::mem::take(&mut self.came)
    }

    fn arrive_at(&mut self, cfg: &Config) {
        if self.doing.playing.is_some() {
            music::rehearse(cfg, None);
        }
        self.doing = Doing::default();
        self.folded = false;
        self.card.turn_page();
        self.dirty = true;
        self.shown.clear();
        self.hover = None;
    }

    /// At once: something else needs Kylie now.
    pub fn close(&mut self, cfg: &Config, pet: &mut PetPhysics) {
        if !self.on {
            return;
        }
        if pet.floor.take().is_some() && pet.state != PetState::Dragged {
            (pet.state, pet.vx, pet.vy) = (PetState::Falling, 0.0, 0.0);
        }
        self.arrive_at(cfg);
        self.on = false;
        ON.store(false, Ordering::Relaxed);
        self.next = None;
        self.suspend();
        if self.was_inside {
            house::go(cfg, true);
        }
    }

    /// All its windows away; it comes back as it was.
    fn suspend(&mut self) {
        self.stage.close();
        self.touch = None;
        self.card.hide();
        self.shown.clear();
        self.vis = 0.0;
    }

    /// Where Kylie belongs: from, to (units of the picture) and the height she stands on.
    fn stand(&self) -> Option<(f32, f32, f32)> {
        let floor = art::H;
        Some(match self.place {
            Place::Garden if self.doing.story.is_some() => (400.0, 460.0, floor),
            Place::Map => (190.0, 410.0, 209.0),
            Place::Garden => return None,
            Place::Market => (330.0, 410.0, floor),
            Place::Beach => (300.0, 330.0, 177.0),
            Place::Kitchen => (270.0, 330.0, floor),
            Place::Cafe => (300.0, 440.0, floor),
            Place::Station if self.doing.trip.is_some() => (195.0, 205.0, floor),
            Place::Station if self.doing.story.is_some() => (340.0, 420.0, floor),
            Place::Station => (300.0, 620.0, floor),
            Place::Fair if matches!(self.doing.game, Some(Game::Cans { .. } | Game::Cups { .. })) => (80.0, 120.0, floor),
            Place::Fair => (240.0, 440.0, floor),
            Place::Band => (92.0, 118.0, 215.0),
            Place::Dreams => (300.0, 420.0, floor),
            Place::Tower => (200.0, 290.0, floor),
            Place::Feasts if self.doing.feast.is_some() => (270.0, 320.0, floor),
            Place::Feasts => (200.0, 560.0, floor),
        })
    }

    /// Keeps Kylie where the picture needs her and lets her join in.
    fn guide(&mut self, p: &mut PetPhysics, g: Geo, still: bool) {
        self.her = ((p.x + p.window_size() as f32 / 2.0 - g.x) / g.k, (p.head_anchor().1 as f32 - g.y) / g.k);
        if p.hold || p.state == PetState::Dragged {
            return;
        }
        let half = p.window_size() as f32 / 2.0;
        let mid = p.x + half;
        let Some((a, b, y)) = self.stand() else {
            if p.floor.take().is_some() && p.state != PetState::Falling {
                (p.state, p.vx, p.vy) = (PetState::Falling, 0.0, 0.0);
            }
            return;
        };
        let (a, b, feet) = (g.x + a * g.k, g.x + b * g.k, g.y + y * g.k);
        let ground = (g.rect.1 + g.rect.3) as f32;
        if ground - feet > 4.0 {
            // Up on the pier or the stage: she hops there, the way is too odd to walk.
            if !(a - 2.0..=b + 2.0).contains(&mid) && p.state != PetState::Falling {
                p.x = mid.clamp(a, b) - half;
                p.wander_target = None;
            }
            p.floor = Some((feet, a, b));
        } else {
            // She walks over from wherever she is; until then the way there is hers too.
            p.floor = Some((feet, a.min(mid), b.max(mid)));
            if !(a - 3.0..=b + 3.0).contains(&mid) && !p.still() && !p.sleep_override && matches!(p.state, PetState::Idle | PetState::Sleep) {
                let to = (a + b) / 2.0 - half;
                p.wander_target = Some((to, p.y, false));
                p.state = if to > p.x { PetState::WalkRight } else { PetState::WalkLeft };
            }
        }
        // Nobody fishes in their sleep.
        if p.state == PetState::Sleep && !p.sleep_override && self.doing.cast.as_ref().is_some_and(|c| c.at.elapsed().as_secs_f32() < 1.0) {
            p.set_reaction(PetState::Sit, 3.0);
        }
        if p.state == PetState::Idle && !still && !p.still() {
            let party = self.doing.playing.is_some() || self.doing.feast.is_some();
            if party {
                p.set_reaction(PetState::Dance, 2.0);
            } else if self.doing.trip.as_ref().is_some_and(|t| !t.over) || self.doing.cast.is_some() {
                p.set_reaction(PetState::Sit, 3.0);
            }
        }
    }

    /// Every frame. `may`: the pet is on screen and nothing is running in full screen.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, cfg: &Config, store: &MemoryStore, pet: &mut PetPhysics, may: bool, theme: ActiveTheme, weather: Option<&str>, post_news: bool) -> Vec<Out> {
        if !self.on {
            return vec![];
        }
        if !may {
            self.suspend();
            self.last = Instant::now();
            return vec![];
        }
        let still = cfg.get_bool("ui.reduced_motion", false);
        let dt = self.last.elapsed().as_secs_f32().min(0.1);
        self.last = Instant::now();
        self.post_news = post_news;
        // Sink, change, rise.
        if let Some(to) = self.next {
            self.vis = if still { 0.0 } else { (self.vis - dt / 0.3).max(0.0) };
            if self.vis <= 0.0 {
                self.next = None;
                let Some(to) = to else {
                    self.close(cfg, pet);
                    return std::mem::take(&mut self.out);
                };
                self.place = to;
                self.arrive_at(cfg);
            }
        } else {
            self.vis = if still { 1.0 } else { (self.vis + dt / 0.5).min(1.0) };
        }
        let half = pet.window_size() / 2;
        let mon = match self.mon {
            Some(m) if self.seen.0.elapsed() < Duration::from_millis(500) => m,
            old => {
                // Stays on its screen, follows its size, and moves on when the screen is gone.
                let (x, y) = old.map_or((pet.x as i32 + half, pet.y as i32 + half), |m| (m.full.0 + m.full.2 / 2, m.full.1 + m.full.3 / 2));
                monitor_for_point(x, y)
            }
        };
        self.mon = Some(mon);
        let g = geo(&mon, self.place == Place::Map, pet.effective_scale());
        self.geo = Some(g);
        if self.seen.0.elapsed() >= Duration::from_millis(500) {
            self.seen = (Instant::now(), desktop_seen(g.rect) || std::env::var_os("DESKTOPCAT_GO").is_some());
            for w in self.touch.iter().chain(self.stage.win()) {
                w.place_below(1); // == HWND_BOTTOM, like the room: apps cover the village
            }
            if self.doing.playing.is_some() {
                music::rehearse(cfg, self.song.map(music::Track::Song));
            }
        }
        let now = now();
        if self.dirty || self.look.2.elapsed() > Duration::from_secs(1) {
            village::arrive(store, now);
            let rain = matches!(house::fall_for(theme, weather), house::Fall::Rain);
            let old = store.get_stat("village:wet_mat");
            let mark = match (rain, old.as_deref()) {
                (true, Some("dry" | "pair")) => "pair",
                (true, _) => "wet",
                (false, Some("wet" | "pair")) => "dry",
                _ => "",
            };
            self.tracks = if mark == "pair" { 2 } else if mark == "wet" { 1 } else { 0 };
            if !mark.is_empty() && old.as_deref() != Some(mark) {
                store.set_stat("village:wet_mat", mark);
            }
            self.look = (village::Look::new(store), village::orders(store, now), Instant::now());
            // The market takes cash only, so the bank isn't offered here.
            self.purses = crate::game::pets(store)
                .iter()
                .filter(|p| p.active)
                .map(|p| (p.cash_account(), format!("👛 {}", p.name), money::balance(store, &p.cash_account())))
                .collect();
            self.song.get_or_insert_with(|| village::song(store));
            self.find_story(cfg, store);
            self.dirty = false;
            self.built = None;
        }
        if self.listen && self.next.is_none() {
            self.hear(cfg, store);
        }
        self.run(cfg, store, still);
        self.guide(pet, g, still);
        self.paint(cfg, g, theme, weather, still);
        if self.built.is_none_or(|t| t.elapsed() > Duration::from_millis(120)) {
            self.built = Some(Instant::now());
            self.rebuild(cfg, g);
        }
        std::mem::take(&mut self.out)
    }

    // ---------- the story of the light ----------

    fn find_story(&mut self, cfg: &Config, store: &MemoryStore) {
        let st = Story::for_cfg(store, cfg, false);
        let (next, done) = tale::ahead(&st);
        self.ahead = (next, done, st.done("H12"));
    }

    /// Kylie is where the story goes on: it does.
    fn hear(&mut self, cfg: &Config, store: &MemoryStore) {
        self.listen = false;
        self.find_story(cfg, store);
        if let Some(s) = self.ahead.0.filter(|s| tale::place(&s.id) == self.place) {
            self.doing = Doing { story: Some(Tale::open(&Story::for_cfg(store, cfg, false), s)), ..Default::default() };
            self.folded = false;
            self.card.turn_page();
        }
    }

    /// The lamp is back from the moment it clicks into place.
    fn lit(&self) -> bool {
        self.ahead.1 >= 9 || self.doing.story.as_ref().is_some_and(|t| t.scene.id == "L09" && t.idx.is_none_or(|i| i >= 3))
    }

    /// Everyone in the scene: look, x, floor, size, name; false = the place draws them itself.
    fn cast(&self) -> Vec<(&'static str, f32, f32, f32, &'static str, bool)> {
        let Some(t) = &self.doing.story else { return vec![] };
        // June only comes along the pier after a while.
        if t.scene.id == "L01" && t.idx.is_some_and(|i| i < 6) {
            return vec![];
        }
        let spots: &[(f32, f32, f32, bool)] = match self.place {
            Place::Beach => &[(190.0, 178.0, 104.0, true)],
            Place::Cafe => &[(180.0, 214.0, 124.0, false), (556.0, 214.0, 124.0, false), (78.0, 246.0, 104.0, true), (276.0, 246.0, 104.0, true), (462.0, 246.0, 104.0, true), (652.0, 246.0, 104.0, true), (716.0, 238.0, 100.0, true)],
            Place::Station => &[(494.0, 240.0, 86.0, false)],
            Place::Garden => &[(300.0, 184.0, 108.0, true)],
            Place::Market => &[(500.0, 182.0, 92.0, false)],
            Place::Kitchen => &[(112.0, 246.0, 108.0, true), (206.0, 246.0, 104.0, true), (520.0, 246.0, 108.0, true), (606.0, 246.0, 104.0, true), (690.0, 246.0, 104.0, true)],
            _ => &[(468.0, 246.0, 108.0, true), (548.0, 246.0, 104.0, true), (626.0, 246.0, 104.0, true), (150.0, 246.0, 104.0, true), (72.0, 246.0, 108.0, true), (698.0, 246.0, 104.0, true)],
        };
        tale::cast(&t.scene.id, t.all)
            .iter()
            .zip(spots)
            .map(|(i, (x, floor, size, draw))| {
                let (look, name) = if *i == tale::ILVY { (tale::ILVY_LOOK, "Ilvy") } else { (REGULARS[*i].look, REGULARS[*i].name.0) };
                (look, *x, *floor, *size, name, *draw)
            })
            .collect()
    }

    /// Everything that happens by itself.
    fn run(&mut self, cfg: &Config, store: &MemoryStore, still: bool) {
        let d = &mut self.doing;
        if d.rain.is_some_and(|r| r.1.elapsed().as_secs_f32() > 1.6) {
            d.rain = None;
        }
        if d.stir.is_some_and(|s| s.elapsed().as_secs_f32() > 2.5) {
            d.stir = None;
        }
        if d.cast.as_ref().is_some_and(|c| c.at.elapsed().as_secs_f32() > c.wait + HOOK) {
            d.cast = Some(new_cast(2.0 + rand::random::<f32>() * 5.0));
        }
        if let Some(t) = &mut d.trip {
            t.over |= still || t.at.elapsed().as_secs_f32() >= RIDE_SECS;
        }
        let mut done = None;
        if let Some(Game::Cans { left, hits, start, thrown }) = &mut d.game {
            if let Some((_, off)) = thrown.filter(|t| t.0.elapsed().as_secs_f32() > 1.9) {
                *hits += village::cans_hit(off);
                *left -= 1;
                (*thrown, *start) = (None, Instant::now());
                if *left == 0 {
                    done = Some(match hits { 12.. => 3, 5.. => 2, _ => 1 });
                }
            }
        }
        if let Some(points) = done {
            self.pay(cfg, store, points);
        }
    }

    fn pay(&mut self, cfg: &Config, store: &MemoryStore, points: i64) {
        let n = village::finish_round(store, points, now());
        play_sound("chime", Some(cfg));
        self.say(if n > 0 { format!("🎟 +{n} {}", bi("Lose", "tickets")) } else { bi("Schön gespielt!", "Well played!").into() });
        self.doing.game = None;
        self.dirty = true;
    }

    fn say(&mut self, text: impl Into<String>) {
        self.out.push(Out::Say(text.into()));
    }

    // ---------- the picture ----------

    fn line(&self, still: bool) -> Rod {
        match (&self.doing.cast, &self.doing.up) {
            (Some(c), _) if c.at.elapsed().as_secs_f32() > c.wait => Rod::Bite,
            (Some(_), _) => Rod::Waiting,
            (None, Some((id, at, _))) => Rod::Up(id, if still { 9.0 } else { at.elapsed().as_secs_f32() }),
            _ => Rod::In,
        }
    }

    fn news(&self, now: f64) -> [bool; 9] {
        let (look, orders, _) = &self.look;
        let story = self.ahead.0.map(|s| match tale::place(&s.id) {
            Place::Tower => Place::Beach,
            p => p,
        });
        std::array::from_fn(|i| story.is_some() && story == ICONS[i].0 || match PLACES[i].0 {
            "post" => self.post_news,
            "garden" => (0..BEDS).any(|i| look.bed(i).is_some_and(|b| b.progress(now) >= 1.0)),
            "cafe" => orders.iter().any(|o| !o.served && look.stock(o.dish) > 0),
            "station" => look.train_waits(now),
            _ => false,
        })
    }

    /// The current picture as something the drawing thread can do on its own, and how fast it should run.
    fn scene(&self, mut air: Air, still: bool) -> (Draw, f32) {
        air.lit = self.lit();
        let (cast, t) = (self.cast(), air.t);
        let says = self.doing.story.as_ref().and_then(Tale::speaks);
        let her = self.her;
        let (base, fps) = self.place_scene(air, still);
        if self.doing.story.is_none() {
            return (base, fps);
        }
        (Box::new(move |c| {
            base(c);
            for (i, (look, x, floor, size, name, draw)) in cast.iter().enumerate() {
                // Whoever talks bobs a little.
                let hop = if says == Some(*name) && !still { (t * 5.0).sin().abs() * 3.0 } else { 0.0 };
                if *draw {
                    art::who(c, look, "", *x, floor - hop, *size, t + i as f32 * 0.7);
                }
                if says == Some(*name) {
                    art::talking(c, *x, floor - size * if look.contains("bunny") { 0.72 } else { 0.86 }, t);
                }
            }
            if says == Some("kylie") {
                art::talking(c, her.0, her.1, t);
            }
        }), fps.max(15.0))
    }

    fn place_scene(&self, air: Air, still: bool) -> (Draw, f32) {
        let now = now();
        let d = &self.doing;
        let hover = self.hover;
        match self.place {
            Place::Map => {
                let news = self.news(now);
                let tracks = self.tracks;
                (Box::new(move |c| {
                    art::map(c, &air, hover, &news, true);
                    if tracks > 0 { art::tracks(c, tracks); }
                }), 12.0)
            }
            Place::Market => (Box::new(move |c| art::market(c, &air)), 10.0),
            Place::Garden => {
                let beds: Vec<_> = (0..BEDS).map(|i| self.look.0.bed(i).map(|b| (b.crop, b.progress(now) as f32, b.watered))).collect();
                let rain = d.rain.map(|r| r.0);
                (Box::new(move |c| art::garden(c, &air, &beds, rain)), if rain.is_some() { 24.0 } else { 12.0 })
            }
            Place::Beach => {
                let line = self.line(still);
                (Box::new(move |c| art::beach(c, &air, line)), if matches!(line, Rod::Bite | Rod::Up(..)) { 24.0 } else { 15.0 })
            }
            Place::Kitchen => {
                let stir = d.stir.map(|s| s.elapsed().as_secs_f32());
                (Box::new(move |c| art::kitchen(c, &air, stir)), if stir.is_some() { 24.0 } else { 10.0 })
            }
            Place::Cafe => {
                let guests: Vec<_> = if d.story.is_some() { self.cast().iter().take(2).map(|g| (g.0, false)).collect() } else { self.look.1.iter().map(|o| (REGULARS[o.guest].look, o.served)).collect() };
                (Box::new(move |c| art::cafe(c, &air, &guests)), 12.0)
            }
            Place::Station => match &d.trip {
                Some(t) => {
                    let (stop, p) = (t.stop, if t.over { 0.4 } else { (t.at.elapsed().as_secs_f32() / RIDE_SECS).min(1.0) });
                    (Box::new(move |c| art::ride(c, &air, stop, p)), 30.0)
                }
                None => {
                    let waits = self.look.0.train_waits(now);
                    (Box::new(move |c| art::station(c, &air, waits)), 12.0)
                }
            },
            Place::Fair => match &d.game {
                Some(Game::Cans { start, thrown, .. }) => {
                    let aim = cans_aim(start, still);
                    let shown = thrown.map(|(at, off)| (at.elapsed().as_secs_f32(), off));
                    (Box::new(move |c| art::cans(c, &air, aim, shown)), 30.0)
                }
                Some(Game::Cups { ball, start, swaps, picked }) => {
                    let t = start.elapsed().as_secs_f32();
                    let (at, _) = cups_at(swaps, t - LIFT_SECS, if still { 1.3 } else { 0.62 });
                    let first = if t < LIFT_SECS { ((LIFT_SECS - t) / 0.4).min(1.0) } else { 0.0 };
                    let lift: [f32; 3] = std::array::from_fn(|i| if *picked == Some(i) || picked.is_some() && i == *ball { 1.0 } else if i == *ball { first } else { 0.0 });
                    let ball = *ball;
                    (Box::new(move |c| art::cups(c, &air, at, lift, ball)), 30.0)
                }
                _ => (Box::new(move |c| art::fair(c, &air)), 15.0),
            },
            Place::Band => {
                // The sound starts a moment after the click: buffers and a soft fade-in.
                let song = self.song.unwrap_or_default();
                let step = d.playing.map(|t| {
                    let b = ((t.elapsed().as_secs_f32() - 0.35).max(0.0) / music::STEP) as usize % STEPS;
                    (b, std::array::from_fn(|r| song[r] >> b & 1 == 1))
                });
                (Box::new(move |c| art::band(c, &air, step)), if step.is_some() { 20.0 } else { 10.0 })
            }
            Place::Tower => {
                let spot = d.story.as_ref().is_some_and(|t| t.scene.id == "L03");
                (Box::new(move |c| art::tower(c, &air, spot)), 15.0)
            }
            Place::Dreams => {
                let id = d.dream.map(|i| DREAMS[i].id);
                (Box::new(move |c| art::dream_night(c, &air, id)), 12.0)
            }
            Place::Feasts => match d.feast {
                Some(i) => (Box::new(move |c| art::feast(c, &air, i)), 20.0),
                None => (Box::new(move |c| art::map(c, &air, None, &[false; 9], true)), 12.0),
            },
        }
    }

    fn paint(&mut self, cfg: &Config, g: Geo, theme: ActiveTheme, weather: Option<&str>, still: bool) {
        let game = matches!(self.doing.game, Some(Game::Cans { .. } | Game::Cups { .. }));
        let moving = self.vis < 1.0;
        // Reduced motion: a new picture only now and then; the games still need theirs.
        let base = if moving { 60.0 } else if still && !game { 1.0 } else { 0.0 };
        if !moving && !self.seen.1 {
            return; // something covers the whole place: nobody is looking
        }
        let air = Air {
            t: if still { 2.0 } else { self.clock.elapsed().as_secs_f32() % 3600.0 },
            theme,
            fall: house::fall_for(theme, weather),
            sky: Sky::now(),
            worn: cfg.get_str("fun.worn", ""),
            ext: g.ext,
            lit: false,
        };
        let (draw, fps) = self.scene(air, still);
        if !self.stage.due(if base > 0.0 { base } else { fps }) {
            return;
        }
        let ease = 1.0 - (1.0 - self.vis).powi(3);
        let (dx, dy, k) = (g.x - g.rect.0 as f32, (1.0 - ease) * g.rect.3 as f32, g.k);
        let first = self.stage.win().is_none();
        self.stage.frame(g.rect, Box::new(move |c: &mut Canvas| {
            c.translate(dx, dy);
            c.scale(k, k);
            draw(c);
        }));
        if first {
            if let Some(w) = self.stage.win() {
                w.place_below(1);
            }
        }
    }

    // ---------- clicking in the picture ----------

    fn hot(&self) -> Vec<Spot> {
        let now = now();
        let d = &self.doing;
        let spot = |x: f32, y: f32, w: f32, h: f32, label: &str, act| Spot { at: RectF::new(x, y, w, h), label: label.into(), act };
        if d.story.is_some() {
            return if self.folded { vec![spot(0.0, 20.0, 720.0, 200.0, bi("Weiterlesen", "Read on"), Act::Open)] } else { vec![] };
        }
        match self.place {
            Place::Map => PLACES
                .iter()
                .zip(ICONS)
                .map(|((_, name, (x, y)), (to, _))| spot(x - 44.0, y - 58.0, 88.0, 72.0, two(*name), to.map_or(Act::Post, Act::Go)))
                .chain([spot(284.0, 210.0, 78.0, 40.0, bi("Nach Hause", "Home"), Act::Home)])
                .chain((self.tracks > 0).then(|| spot(164.0, 143.0, 36.0, 37.0, bi("Pfoten?", "Paws?"), Act::Mat)))
                .collect(),
            Place::Market => vec![spot(130.0, 44.0, 212.0, 178.0, bi("Einkaufen", "Shop"), Act::Open), spot(394.0, 44.0, 212.0, 178.0, bi("Einkaufen", "Shop"), Act::Open)],
            Place::Garden => (0..BEDS)
                .map(|i| {
                    let (x, y) = art::bed_center(i);
                    spot(x - 52.0, y - 46.0, 104.0, 78.0, &bed_text(self.look.0.bed(i), self.crop, now), Act::Bed(i))
                })
                .collect(),
            Place::Beach => {
                let label = match self.line(true) {
                    Rod::Bite => bi("❗ Hochziehen!", "❗ Pull!"),
                    Rod::Waiting => bi("Leine einholen", "Reel in"),
                    _ => bi("Angel auswerfen", "Cast the line"),
                };
                vec![spot(372.0, 90.0, 280.0, 130.0, label, Act::Line)]
            }
            Place::Kitchen => vec![spot(360.0, 90.0, 116.0, 128.0, bi("Kochen", "Cook"), Act::Open)],
            Place::Cafe => self
                .look
                .1
                .iter()
                .enumerate()
                .take(2)
                .map(|(i, o)| {
                    let who = two(REGULARS[o.guest].name);
                    let can = !o.served && self.look.0.stock(o.dish) > 0;
                    let label = if can { format!("{} {}", bi("Servieren:", "Serve:"), good_label(o.dish)) } else { who.to_string() };
                    spot([104.0, 480.0][i], 90.0, 152.0, 150.0, &label, if can { Act::Serve(i) } else { Act::Open })
                })
                .collect(),
            Place::Station => match &d.trip {
                Some(t) if t.over => vec![spot(0.0, 20.0, 720.0, 180.0, bi("Aussteigen", "Get off"), Act::GetOff)],
                Some(_) => vec![],
                None if self.look.0.train_waits(now) => vec![spot(50.0, 120.0, 390.0, 90.0, bi("Einsteigen", "All aboard"), Act::Open)],
                None => vec![spot(490.0, 90.0, 150.0, 90.0, bi("Fahrplan", "Timetable"), Act::Open)],
            },
            Place::Fair => match &d.game {
                None => vec![spot(46.0, 60.0, 128.0, 142.0, bi("Dosenwerfen", "Can toss"), Act::Cans), spot(206.0, 60.0, 128.0, 142.0, bi("Hütchenspiel", "Cup game"), Act::Cups), spot(420.0, 104.0, 90.0, 110.0, bi("Preise", "Prizes"), Act::Book(true))],
                Some(Game::Cans { thrown: None, .. }) => vec![spot(130.0, 40.0, 460.0, 180.0, bi("Werfen", "Throw"), Act::Throw)],
                Some(Game::Cups { picked: None, .. }) if self.cups_rest() => (0..3).map(|s| spot(248.0 + s as f32 * 140.0, 124.0, 74.0, 66.0, bi("Dieser?", "This one?"), Act::Pick(s))).collect(),
                _ => vec![],
            },
            Place::Band => vec![spot(60.0, 80.0, 600.0, 140.0, if d.playing.is_some() { bi("Pause", "Stop") } else { bi("Spielen", "Play") }, Act::Play)],
            Place::Dreams | Place::Feasts | Place::Tower => vec![],
        }
    }

    fn cups_rest(&self) -> bool {
        matches!(&self.doing.game, Some(Game::Cups { start, swaps, .. }) if cups_at(swaps, start.elapsed().as_secs_f32() - LIFT_SECS, 1.3).1)
    }

    fn rebuild(&mut self, cfg: &Config, g: Geo) {
        if self.vis < 1.0 {
            if let Some(w) = &mut self.touch {
                w.hide();
            }
            self.shown.clear();
            self.card.hide();
            return;
        }
        self.spots = self.hot();
        let labels: String = self.spots.iter().map(|s| format!("{:?}{}|", (s.at.x as i32, s.at.y as i32), s.label)).collect();
        let key = format!("{labels}{:?}{g:?}", self.hover);
        if key != self.shown {
            self.shown = key;
            self.hover = self.hover.filter(|h| *h < self.spots.len());
            let hover = self.hover.map(|h| (self.spots[h].at, self.spots[h].label.clone()));
            let win = self.touch.get_or_insert_with(|| {
                let w = LayeredWindow::new("DesktopCatVillageTouch", false, false, true);
                w.set_cursor(CursorShape::Hand);
                w
            });
            if let Some(mut pm) = tiny_skia::Pixmap::new(g.rect.2 as u32, g.rect.3 as u32) {
                let mut c = Canvas::new(&mut pm);
                c.translate(g.x - g.rect.0 as f32, 0.0);
                c.scale(g.k, g.k);
                draw_touch(&mut c, &self.spots, hover, g.k, self.mon.map_or(1.0, |m| m.dpi_scale()));
                drop(c);
                win.show();
                win.present(&pm, g.rect.0, g.rect.1, 1.0);
                win.place_below(1);
                if let Some(s) = self.stage.win() {
                    s.place_below(1);
                }
            }
        }
        if self.folded {
            self.card.hide();
        } else {
            let (title, rows) = self.view(cfg);
            let anchor = ((g.x + 560.0 * g.k) as i32, g.rect.1 + (if self.place == Place::Map { 40.0 } else { 30.0 } * g.k) as i32);
            let fresh = !self.card.is_open();
            // The space bar reads on.
            self.card.keys = if self.doing.story.as_ref().is_some_and(Tale::waits) { vec![(0x20, Act::Tale(Do::On))] } else { vec![] };
            self.card.show(&title, self.place != Place::Map || self.doing.book, rows, anchor);
            if fresh {
                self.card.take_focus();
            }
        }
    }

    pub fn handle_event(&mut self, ev: &WinEvent, cfg: &Config, store: &MemoryStore) {
        if !self.on || self.next.is_some() {
            return;
        }
        match self.card.handle_event(ev) {
            Some(CardEvent::Act(a)) => return self.act(a, cfg, store),
            Some(CardEvent::Close) => {
                self.folded = true;
                self.built = None;
                return;
            }
            Some(CardEvent::Back) => {
                if self.doing.story.is_some() {
                    self.act(Act::Shut, cfg, store);
                } else if self.doing.book || self.doing.buy.is_some() {
                    self.act(Act::Book(false), cfg, store);
                } else if self.doing.game.is_some() {
                    self.act(Act::Quit, cfg, store);
                } else {
                    self.go(cfg, Place::Map);
                }
                return;
            }
            None => {}
        }
        if self.touch.as_ref().is_none_or(|w| w.id() != ev.hwnd) {
            return;
        }
        let find = |me: &Self, gx: i32, gy: i32| {
            let g = me.geo?;
            let (x, y) = ((gx as f32 - g.x) / g.k, (gy as f32 - g.y) / g.k);
            me.spots.iter().position(|s| (s.at.x..s.at.x + s.at.w).contains(&x) && (s.at.y..s.at.y + s.at.h).contains(&y))
        };
        match ev.kind {
            WinEventKind::MouseMove { gx, gy, .. } => {
                let h = find(self, gx, gy);
                if h != self.hover {
                    self.hover = h;
                    self.built = None;
                }
            }
            WinEventKind::MouseLeave => {
                self.hover = None;
                self.built = None;
            }
            WinEventKind::LeftDown { gx, gy, .. } => self.pressed = find(self, gx, gy),
            WinEventKind::LeftUp { gx, gy, .. } => {
                let up = find(self, gx, gy);
                if let Some(i) = self.pressed.take().filter(|p| up == Some(*p)) {
                    self.act(self.spots[i].act, cfg, store);
                }
            }
            _ => {}
        }
    }

    // ---------- the card ----------

    fn view(&self, cfg: &Config) -> (String, Vec<Row<Act>>) {
        use Row::*;
        let now = now();
        let (look, orders, _) = &self.look;
        let d = &self.doing;
        if let Some(t) = &d.story {
            return (t.scene.title.get(crate::dialogs::is_en()).to_string(), t.rows(self.ahead.0));
        }
        let title = match self.place {
            Place::Tower => bi("🗼 Leuchtturm", "🗼 Lighthouse").to_string(),
            Place::Map => bi("🏡 Kylies Dorf", "🏡 Kylie’s village").to_string(),
            Place::Dreams => bi("💭 Kylies Träume", "💭 Kylie’s dreams").to_string(),
            Place::Feasts => bi("🎉 Feste im Jahr", "🎉 Festivals of the year").to_string(),
            p => ICONS.iter().find(|i| i.0 == Some(p)).map_or("", |i| two(i.1)).to_string(),
        };
        let t = |s: &str| Text(s.to_string());
        let small = |s: &str| Small(s.to_string());
        let head = |s: &str| Title(s.to_string());
        let mut v = Vec::new();
        if let Some(s) = self.ahead.0 {
            let here = tale::place(&s.id) == self.place;
            if here || self.place == Place::Map {
                v.push(Line(format!("📖 {}", s.title.get(crate::dialogs::is_en())), vec![Btn::new(if here { bi("Zuhören", "Listen") } else { bi("Hingehen", "Go there") }, Act::Listen).accent()]));
            }
        }
        match self.place {
            Place::Tower => {
                v.push(t(if self.lit() { bi("Die Lampe dreht sich und summt ein bisschen. Draußen sagt ein kleines Boot Gute Nacht.", "The lamp goes round, humming a little. Outside a small boat says good night.") } else { bi("Vierundneunzig Stufen, dafür viel Himmel.", "Ninety-four steps, but plenty of sky.") }));
                v.push(Buttons(vec![Btn::new(bi("🎣 Hinunter zum Strand", "🎣 Down to the beach"), Act::Go(Place::Beach))]));
            }
            Place::Map => {
                if let Some(f) = FEASTS.iter().find(|f| matches!(village::feast_state(look, f, now), FeastState::Today(_))) {
                    v.push(Line(format!("{} {}: {}", f.icon, bi("Heute im Dorf", "Today in the village"), two(f.name)), vec![Btn::new(bi("Hingehen", "Join in"), Act::Go(Place::Feasts)).accent()]));
                }
                let news = self.news(now);
                if self.tracks > 0 {
                    v.push(Line(if d.mat {
                        if self.tracks > 1 { bi("Heute liegen zwei trockene Socken unter der Matte. Eine ist winzig.", "Two dry socks under the mat today. One is tiny.") }
                        else { bi("Nasse Pfoten bis zur trockenen Matte. Wer kommt beim nächsten Regen mit?", "Wet paws up to a dry mat. Who will join them next time it rains?") }
                    } else { bi("Auf dem Postweg glänzt etwas.", "Something glints on the post road.") }.into(),
                    vec![Btn::new(bi("Matte", "Mat"), Act::Mat)]));
                }
                if !d.book {
                    if self.ahead.0.is_none() {
                        let i = news.iter().position(|&n| n).unwrap_or(1);
                        let (to, name) = ICONS[i];
                        v.push(Line(bi("Nächstes Ziel", "Next stop").into(), vec![Btn::new(two(name), to.map_or(Act::Post, Act::Go)).accent()]));
                        if !self.lit() {
                            v.push(small(bi("Drüben blinkt ein Licht. Nach Kapitel 12 wartet dort eine zweite Geschichte.", "A light blinks across the water. A second story awaits after chapter 12.")));
                        }
                    }
                    v.push(Buttons(vec![Btn::new(bi("Ortsplan", "Village map"), Act::Book(true)), Btn::new(bi("🏠 Nach Hause", "🏠 Go home"), Act::Home)]));
                    return (title, v);
                }
                let mut b: Vec<_> = ICONS.iter().enumerate().map(|(i, (to, name))| Btn::new(format!("{}{}", two(*name), if news[i] { " •" } else { "" }), to.map_or(Act::Post, Act::Go))).collect();
                b.push(Btn::new(bi("🎉 Feste", "🎉 Festivals"), Act::Go(Place::Feasts)));
                b.push(Btn::new(bi("💭 Träume", "💭 Dreams"), Act::Go(Place::Dreams)));
                b.push(Btn::new(bi("🏠 Nach Hause", "🏠 Go home"), Act::Home).accent());
                v.push(Grid(3, 34.0, b));
                v.push(small(bi("Klick ins Bild oder hier. Niemand hat Eile: Alles wartet, bis du wiederkommst.", "Click in the picture or here. Nobody is in a hurry: everything waits until you come back.")));
            }
            Place::Market => {
                if let Some((id, n)) = d.buy {
                    let cost = village::good(id).map_or(0, |i| shop::price(cfg, i) * n);
                    v.push(t(&format!("{} {n}× {} {} {cost}🍪?", bi("Kaufst du", "Buy"), good_label(id), bi("für", "for"))));
                    v.push(small(&self.payers().get(self.payer).map_or(String::new(), |p| format!("{} {}", bi("Bezahlt wird mit:", "Paid with:"), p.1))));
                    v.push(Buttons(vec![Btn::new(bi("Ja, kaufen", "Yes, buy"), Act::Buy(true)).accent(), Btn::new(bi("Lieber nicht", "Rather not"), Act::Buy(false))]));
                } else {
                    let p = self.payers();
                    v.push(Line(format!("{} {}", bi("Bezahlen mit:", "Pay with:"), p.get(self.payer).map_or("", |p| p.1.as_str())), vec![Btn::new(bi("Wechseln", "Change"), Act::Payer).enabled(p.len() > 1)]));
                    for id in village::MARKET {
                        let Some(it) = village::good(id) else { continue };
                        v.push(Line(format!("{} · {}🍪 · {} {}", good_label(id), shop::price(cfg, it), bi("da:", "have:"), look.stock(id)), [1, 5].map(|n| Btn::new(format!("{n}×"), Act::Ask(it.id, n))).to_vec()));
                    }
                    v.push(self.basket());
                }
            }
            Place::Garden => {
                v.push(head(bi("Was möchtest du säen?", "What would you like to sow?")));
                v.push(Grid(3, 32.0, CROPS.iter().enumerate().map(|(i, (id, hours, _))| Btn::new(format!("{} · {hours} h", good_label(id)), Act::Crop(i)).on(self.crop == i)).collect()));
                v.push(head(bi("Beete", "Beds")));
                v.push(Grid(3, 32.0, (0..BEDS).map(|i| {
                    let b = look.bed(i);
                    Btn::new(bed_text(b, self.crop, now), Act::Bed(i)).enabled(!b.is_some_and(|b| b.watered && b.progress(now) < 1.0))
                }).collect()));
                v.push(small(bi("Einmal gießen spart ein Viertel der Zeit. Reifes bleibt reif, nichts verwelkt.", "Watering once saves a quarter of the time. Ripe stays ripe, nothing wilts.")));
                v.push(self.basket());
            }
            Place::Beach if d.book => {
                let n = BITES.iter().filter(|b| look.caught(b.id) > 0).count();
                v.push(head(&format!("{} ({n}/{})", bi("📖 Fundbuch", "📖 Book of finds"), BITES.len())));
                for b in &BITES {
                    let n = look.caught(b.id);
                    let (icon, name) = village::find_name(b.id);
                    v.push(if n > 0 { t(&format!("{icon} {name} · {n}×")) } else { small(&format!("❔ {}", two(b.hint))) });
                }
            }
            Place::Beach => {
                let line = self.line(true);
                match line {
                    Rod::Bite => v.push(t(bi("Da zupft etwas!", "Something is tugging!"))),
                    Rod::Waiting => v.push(t(bi("Die Wellen machen ihr Ding. Kylie auch.", "The waves do their thing. So does Kylie."))),
                    _ => {}
                }
                if let (None, Some((id, _, c))) = (&d.cast, &d.up) {
                    let (icon, name) = village::find_name(id);
                    v.push(head(&format!("{icon} {name}{}", if c.first { bi(" – zum ersten Mal!", " – for the first time!") } else { "" })));
                    if let Some(n) = c.note {
                        v.push(t(two(n)));
                    }
                    if id.starts_with("fish:") {
                        v.push(small(if c.kept { bi("Kommt in den Korb für die Küche.", "Goes into the basket for the kitchen.") } else { bi("Der Korb ist für heute voll. Er schwimmt winkend davon.", "The basket is full for today. It swims off, waving.") }));
                    }
                }
                let b = match line {
                    Rod::Bite => Btn::new(bi("❗ Hochziehen!", "❗ Pull!"), Act::Line).accent(),
                    Rod::Waiting => Btn::new(bi("Leine einholen", "Reel in"), Act::Line),
                    _ => Btn::new(bi("🎣 Angel auswerfen", "🎣 Cast the line"), Act::Line).accent(),
                };
                v.push(Buttons(vec![b, Btn::new(bi("📖 Fundbuch", "📖 Book of finds"), Act::Book(true))]));
                if self.ahead.1 >= 2 {
                    v.push(Buttons(vec![Btn::new(bi("🗼 Zum Leuchtturm", "🗼 To the lighthouse"), Act::Go(Place::Tower))]));
                } else if !self.ahead.2 {
                    v.push(small(bi("Weit draußen blinkt etwas. Kurz, kurz, lang. Kylie möchte erst ihre Post zu Ende lesen.", "Something is blinking far out. Short, short, long. Kylie wants to finish reading her post first.")));
                }
            }
            Place::Kitchen if d.book => {
                v.push(t(bi("Wähle zwei oder drei Zutaten. Passt nichts zusammen, bleibt alles im Korb.", "Pick two or three ingredients. If they don’t go together, everything stays in the basket.")));
                let have: Vec<_> = GOODS.iter().filter(|g| !g.id.starts_with("dish:") && look.stock(g.id) > 0).map(|g| Btn::new(format!("{} {}", g.icon, g.name()), Act::Pot(g.id)).on(d.pot.contains(&g.id))).collect();
                if have.is_empty() {
                    v.push(small(bi("Der Korb ist leer. Garten, Strand und Markt helfen.", "The basket is empty. Garden, beach and market will help.")));
                } else {
                    v.push(Buttons(have));
                    v.push(Buttons(vec![Btn::new(bi("🍲 In den Topf", "🍲 Into the pot"), Act::Try).accent().enabled(d.pot.len() >= 2)]));
                }
            }
            Place::Kitchen => {
                let n = RECIPES.iter().filter(|r| look.knows(r)).count();
                v.push(Line(format!("{} ({n}/{})", bi("📖 Rezeptbuch", "📖 Recipe book"), RECIPES.len()), vec![Btn::new(bi("🥄 Ausprobieren", "🥄 Try something"), Act::Book(true))]));
                for r in &RECIPES {
                    if !look.knows(r) {
                        v.push(small(&format!("❔ {}", two(r.hint))));
                        continue;
                    }
                    let needs: Vec<String> = r.needs.iter().map(|n| good_label(n)).collect();
                    let have = look.stock(r.dish);
                    let have = if have > 0 { format!(" ({have}×)") } else { String::new() };
                    v.push(Line(format!("{}{have}: {}", good_label(r.dish), needs.join(", ")), vec![Btn::new(bi("Kochen", "Cook"), Act::Cook(r.dish)).enabled(look.ingredients(r).is_some())]));
                }
                v.push(small(bi("Fertige Gerichte schmecken deinen Tieren und den Gästen im Café.", "Your pets and the café’s guests enjoy finished dishes.")));
            }
            Place::Cafe if d.book => {
                for (i, r) in REGULARS.iter().enumerate() {
                    let h = look.hearts(i);
                    if h == 0 {
                        v.push(small(&format!("❔ {}", bi("Diesen Gast kennst du noch nicht.", "You haven’t met this guest yet."))));
                        continue;
                    }
                    v.push(head(&format!("{}  💛 {h}", two(r.name))));
                    v.extend(r.tales.iter().take(village::tales(h)).map(|x| t(two(*x))));
                }
            }
            Place::Cafe => {
                if let Some(x) = d.tale {
                    v.push(t(two(x)));
                }
                for (i, o) in orders.iter().enumerate() {
                    let who = two(REGULARS[o.guest].name);
                    v.push(if o.served {
                        t(&format!("{who}: {} {}", good_label(o.dish), bi("war köstlich.", "was delicious.")))
                    } else {
                        Line(format!("{who} {} {}", bi("wünscht sich", "would like"), good_label(o.dish)), vec![if look.stock(o.dish) > 0 { Btn::new(bi("Servieren", "Serve"), Act::Serve(i)).accent() } else { Btn::new(bi("Zur Küche", "To the kitchen"), Act::Go(Place::Kitchen)) }])
                    });
                }
                v.push(Buttons(vec![Btn::new(bi("💛 Stammgäste", "💛 Regulars"), Act::Book(true))]));
                v.push(small(bi("Wer heute nichts bekommt, ist nicht böse und kommt einfach wieder.", "Whoever gets nothing today isn’t cross and simply comes again.")));
            }
            Place::Station => {
                if let Some(x) = &d.trip {
                    v.push(head(&format!("{} {}", STOPS[x.stop].icon, two(STOPS[x.stop].name))));
                    if !x.over {
                        v.push(t(bi("Zurücklehnen und rausschauen …", "Lean back and look out …")));
                        v.push(Buttons(vec![Btn::new(bi("Ankommen", "Arrive"), Act::Arrive)]));
                    } else {
                        v.push(t(two(x.tale)));
                        if x.souvenir {
                            v.push(t(&format!("🎁 {} {}", bi("Mitgebracht:", "Brought home:"), house::label(STOPS[x.stop].souvenir))));
                            v.push(small(bi("Du findest es bei den Möbeln unter „Zuhause“.", "You’ll find it with the furniture under “Home”.")));
                        }
                        v.push(Buttons(vec![Btn::new(bi("Aussteigen", "Get off"), Act::GetOff).accent()]));
                    }
                } else {
                    let waits = look.train_waits(now);
                    v.push(small(if waits { bi("Der Zug wartet, bis du einsteigst. Eine Reise am Tag.", "The train waits until you get on. One journey a day.") } else { bi("Der Zug ruht sich aus und fährt morgen wieder. An schöne Fahrten kannst du dich erinnern.", "The train is resting and leaves again tomorrow. You can always look back on past journeys.") }));
                    for (i, s) in STOPS.iter().enumerate() {
                        let n = look.rides(i);
                        let mut b = vec![];
                        if n > 0 {
                            b.push(Btn::new(bi("Erinnern", "Remember"), Act::Remember(i)));
                        }
                        if waits {
                            b.push(Btn::new(bi("Einsteigen", "All aboard"), Act::Board(i)).accent());
                        }
                        v.push(Line(format!("{} {} · {}", s.icon, two(s.name), if n > 0 { format!("{n}×") } else { bi("noch nie besucht", "never visited").into() }), b));
                    }
                }
            }
            Place::Fair => self.view_fair(&mut v, now),
            Place::Band => {
                let song = self.song.unwrap_or_default();
                let mut b = vec![if d.playing.is_some() { Btn::new(bi("⏹ Pause", "⏹ Stop"), Act::Play).accent() } else { Btn::new(bi("▶ Spielen", "▶ Play"), Act::Play).accent() }];
                b.extend(village::SONGS.iter().enumerate().map(|(i, (de, en, _))| Btn::new(bi(de, en), Act::Song(i))));
                v.push(Buttons(b));
                for (r, name) in [bi("🥁 Kylie", "🥁 Kylie"), bi("🎸 Knopf", "🎸 Button"), bi("🎹 Nebel", "🎹 Mist"), bi("🔔 Juni", "🔔 June")].into_iter().enumerate() {
                    v.push(small(name));
                    v.push(Grid(STEPS, 28.0, (0..STEPS).map(|b| Btn::new(if b % 4 == 0 { "·" } else { "" }, Act::Beat(r, b)).on(song[r] >> b & 1 == 1)).collect()));
                }
                let on = |k: &str| cfg.get_bool(k, false);
                let mut b = vec![Btn::new(bi("🎶 Leise Musik", "🎶 Quiet music"), Act::Toggle("music.on", false)).on(on("music.on"))];
                if on("music.on") {
                    b.push(Btn::new(bi("Euer Lied", "Your song"), Act::Toggle("music.band", false)).on(on("music.band")));
                    b.extend([Btn::new("−", Act::Louder(-10)), Btn::new("+", Act::Louder(10))]);
                }
                v.push(Buttons(b));
                if !cfg.get_bool("pet.sound_enabled", true) {
                    v.push(small(bi("Alle Töne sind gerade ausgeschaltet (Einstellungen).", "All sounds are switched off at the moment (settings).")));
                }
            }
            Place::Dreams => {
                let n = DREAMS.iter().filter(|d| look.dreamed(d.id) > 0).count();
                if let Some(i) = d.dream {
                    v.push(head(two(DREAMS[i].name)));
                    v.push(t(two(DREAMS[i].line)));
                    v.push(small(&format!("{} {}×", bi("geträumt:", "dreamed:"), look.dreamed(DREAMS[i].id))));
                } else if n == 0 {
                    v.push(t(bi("Noch kein Traum im Buch. Wenn Kylie schläft, schwebt manchmal einer über ihr.", "No dreams in the book yet. When Kylie sleeps, one sometimes floats above her.")));
                }
                v.push(head(&format!("{} ({n}/{})", bi("📖 Traumbuch", "📖 Dream book"), DREAMS.len())));
                v.push(Buttons(DREAMS.iter().enumerate().map(|(i, x)| if look.dreamed(x.id) > 0 { Btn::new(two(x.name), Act::Dream(i)).on(d.dream == Some(i)) } else { Btn::new("❔", Act::Open).enabled(false) }).collect()));
                v.push(Buttons(vec![Btn::new(bi("Träume über ihr zeigen", "Show dreams above her"), Act::Toggle("fun.dreams", true)).on(cfg.get_bool("fun.dreams", true))]));
            }
            Place::Feasts => {
                if let Some(i) = d.feast {
                    v.push(head(&format!("{} {}", FEASTS[i].icon, two(FEASTS[i].name))));
                    v.push(t(two(FEASTS[i].text)));
                }
                for (i, f) in FEASTS.iter().enumerate() {
                    let (note, b) = match village::feast_state(look, f, now) {
                        FeastState::Today(_) => (bi("ist gerade", "is on now"), vec![Btn::new(bi("Feiern", "Celebrate"), Act::Celebrate(i)).accent()]),
                        FeastState::Later(_) => (bi("wartet noch auf dich", "is still waiting for you"), vec![Btn::new(bi("Feiern", "Celebrate"), Act::Celebrate(i)).accent()]),
                        FeastState::Done => (bi("gefeiert", "celebrated"), vec![Btn::new(bi("Erinnern", "Remember"), Act::Feast(i))]),
                        FeastState::NotYet => (bi("kommt noch", "still to come"), vec![]),
                    };
                    v.push(Line(format!("{} {} · {note}", f.icon, two(f.name)), b));
                }
                v.push(small(bi("Verpasste Feste warten ein Jahr lang auf dich.", "Festivals you missed wait for you for a year.")));
            }
        }
        (title, v)
    }

    fn view_fair(&self, v: &mut Vec<Row<Act>>, now: f64) {
        use Row::*;
        let look = &self.look.0;
        let quit = || Btn::new(bi("Aufhören", "Stop"), Act::Quit);
        match &self.doing.game {
            None if self.doing.book => {
                v.push(Title(format!("🎟 {} {}", look.tickets(), bi("Lose", "tickets"))));
                for (id, cost) in PRIZES {
                    let b = if look.has_piece(id) { Btn::new(bi("✔ gehört dir", "✔ yours"), Act::Open).enabled(false) } else { Btn::new(format!("{cost} 🎟"), Act::Trade(id)).enabled(look.tickets() >= cost) };
                    v.push(Line(house::label(id), vec![b]));
                }
            }
            None => {
                let left = look.paid_rounds_left(now);
                v.push(Title(format!("🎟 {} {}", look.tickets(), bi("Lose", "tickets"))));
                v.push(Small(if left > 0 { format!("{} {left}", bi("Runden mit Losen heute noch:", "Rounds with tickets left today:")) } else { bi("Für heute gibt es keine Lose mehr, spielen geht weiter.", "No more tickets for today, but you can keep playing.").into() }));
                v.push(Buttons(vec![
                    Btn::new(bi("🥫 Dosenwerfen", "🥫 Can toss"), Act::Cans).accent(),
                    Btn::new(bi("🥤 Hütchenspiel", "🥤 Cup game"), Act::Cups).accent(),
                    Btn::new(bi("🃏 Pärchen finden", "🃏 Find the pairs"), Act::Pairs).accent(),
                    Btn::new(bi("🎁 Preise", "🎁 Prizes"), Act::Book(true)),
                ]));
            }
            Some(Game::Cans { left, hits, thrown, .. }) => {
                v.push(Text(format!("{}: {left}   {}: {hits}", bi("Bälle", "Balls"), bi("Dosen", "Cans"))));
                v.push(Buttons(vec![Btn::new(bi("🥎 Werfen", "🥎 Throw"), Act::Throw).accent().enabled(thrown.is_none()), quit()]));
            }
            Some(Game::Cups { ball, picked, .. }) => {
                if let Some(p) = picked {
                    v.push(Text(if p == ball { bi("Gefunden!", "Found it!") } else { bi("Knapp daneben. Mirko verbeugt sich trotzdem.", "Close! Mirko takes a bow anyway.") }.into()));
                    v.push(Buttons(vec![Btn::new(bi("Weiter", "Continue"), Act::Next).accent()]));
                } else if self.cups_rest() {
                    v.push(Text(bi("Unter welchem Becher liegt der Ball?", "Which cup hides the ball?").into()));
                    let mut b: Vec<_> = [bi("Links", "Left"), bi("Mitte", "Middle"), bi("Rechts", "Right")].into_iter().enumerate().map(|(i, n)| Btn::new(n, Act::Pick(i)).accent()).collect();
                    b.push(quit());
                    v.push(Buttons(b));
                } else {
                    v.push(Text(bi("Gut hinschauen …", "Watch closely …").into()));
                    v.push(Buttons(vec![quit()]));
                }
            }
            Some(Game::Pairs { cards, open, found, tries }) => {
                const FACES: [&str; 6] = ["🐟", "🥕", "🍓", "🎃", "🍯", "🧀"];
                v.push(Text(format!("{}: {tries}", bi("Versuche", "Tries"))));
                v.push(Grid(4, 58.0, cards.iter().enumerate().map(|(i, c)| {
                    let up = open.contains(&i) || found.contains(c);
                    Btn::new(if up { FACES[*c % 6] } else { "🐾" }, Act::Flip(i)).on(up)
                }).collect()));
                if found.len() == 6 {
                    v.push(Buttons(vec![Btn::new(bi("Alle gefunden! Weiter", "All found! Continue"), Act::Next).accent()]));
                } else {
                    v.push(Buttons(vec![quit()]));
                }
            }
        }
    }

    fn basket(&self) -> Row<Act> {
        let all: Vec<String> = GOODS.iter().filter(|g| self.look.0.stock(g.id) > 0).map(|g| format!("{} {}×", g.icon, self.look.0.stock(g.id))).collect();
        Row::Small(if all.is_empty() { bi("🧺 Der Korb ist noch leer.", "🧺 The basket is still empty.").into() } else { format!("🧺 {}", all.join("   ")) })
    }

    /// (account, name with balance)
    fn payers(&self) -> Vec<(String, String)> {
        self.purses.iter().map(|(id, name, coins)| (id.clone(), format!("{name} · {coins}🍪"))).collect()
    }

    // ---------- doing things ----------

    fn act(&mut self, a: Act, cfg: &Config, store: &MemoryStore) {
        let now = now();
        self.built = None;
        let ding = |n: &str| play_sound(n, Some(cfg));
        match a {
            Act::Open => self.folded = false,
            Act::Mat => {
                self.folded = false;
                self.doing.mat = !self.doing.mat;
            }
            Act::Book(b) => {
                (self.doing.book, self.doing.buy, self.folded) = (b, None, false);
                self.card.turn_page();
            }
            Act::Go(p) => self.go(cfg, p),
            Act::Home => self.leave(),
            Act::Listen => {
                if let Some(s) = self.ahead.0 {
                    self.listen = true;
                    self.go(cfg, tale::place(&s.id));
                    if self.next.is_none() {
                        self.hear(cfg, store);
                    }
                }
            }
            Act::Shut => {
                self.doing.story = None;
                self.card.turn_page();
            }
            Act::Tale(x) => {
                let st = Story::for_cfg(store, cfg, false);
                let Some(t) = &mut self.doing.story else { return };
                let was = t.idx;
                if let Some(s) = t.act(&st, x) {
                    ding(s);
                }
                if t.idx != was || matches!(x, Do::On) {
                    let over = was.is_some() && t.idx.is_none() && st.done(&t.scene.id);
                    self.card.turn_page();
                    if over {
                        // A finished chapter is a success for everyone at home, like in the post.
                        ding("chime");
                        crate::game::goals::grow_home(store, cfg, now);
                        self.find_story(cfg, store);
                    }
                }
            }
            Act::Post => self.out.push(Out::Post),
            Act::Crop(i) => self.crop = i,
            Act::Bed(i) => match self.look.0.bed(i) {
                None => {
                    if village::plant(store, i, self.crop, now) {
                        ding("snow_crunch");
                    }
                }
                Some(b) if b.progress(now) >= 1.0 => {
                    if let Some((it, n)) = village::harvest(store, i, now) {
                        ding("pop");
                        self.say(format!("🧺 {n}× {} {}", it.icon, it.name()));
                    }
                }
                Some(_) => {
                    if village::water(store, i, now) {
                        ding("water");
                        self.doing.rain = Some((i, Instant::now()));
                    }
                }
            },
            Act::Line => match self.line(true) {
                Rod::Bite => {
                    if let Some(c) = self.doing.cast.take() {
                        if let Some(got) = village::land(store, c.id, now) {
                            ding(if got.first { "chime" } else { "pop" });
                            self.doing.up = Some((c.id, Instant::now(), got));
                            self.folded = false;
                        }
                    }
                }
                Rod::Waiting => self.doing.cast = None,
                _ => {
                    ding("water");
                    self.doing.up = None;
                    self.doing.cast = Some(new_cast(2.5 + rand::random::<f32>() * 6.0));
                }
            },
            Act::Payer => self.payer = (self.payer + 1) % self.payers().len().max(1),
            Act::Ask(id, n) => {
                self.doing.buy = Some((id, n));
                self.card.turn_page();
            }
            Act::Buy(yes) => {
                self.card.turn_page();
                let (Some((id, n)), true) = (self.doing.buy.take(), yes) else { return };
                let Some((account, _)) = self.payers().get(self.payer).cloned() else { return };
                match shop::buy(store, cfg, &account, "shared", id, n, Consent::confirmed()) {
                    Ok(cost) => {
                        ding("pop");
                        self.say(format!("🧺 {n}× {} · −{cost}🍪", good_label(id)));
                    }
                    Err(e) => self.say(e.to_string()),
                }
            }
            Act::Cook(dish) => {
                if let Some(first) = village::cook(store, dish, now) {
                    ding(if first { "chime" } else { "water" });
                    self.doing.stir = Some(Instant::now());
                    self.say(format!("🍳 {}{}", good_label(dish), if first { bi(" – zum ersten Mal gekocht!", " – cooked for the first time!") } else { "" }));
                }
            }
            Act::Pot(id) => {
                let pot = &mut self.doing.pot;
                if pot.contains(&id) {
                    pot.retain(|p| *p != id);
                } else if pot.len() < 3 {
                    pot.push(id);
                }
            }
            Act::Try => match village::try_out(store, &self.doing.pot.clone(), now) {
                Some((r, new)) => {
                    self.doing.pot.clear();
                    self.doing.stir = Some(Instant::now());
                    ding(if new { "chime" } else { "water" });
                    self.say(if new { format!("📖 {} {}", bi("Neues Rezept:", "New recipe:"), good_label(r.dish)) } else { format!("🍳 {}", good_label(r.dish)) });
                }
                None => self.say(bi("Hm, das passt noch nicht zusammen.", "Hm, these don’t go together yet.")),
            },
            Act::Serve(i) => {
                let who = self.look.1.get(i).map_or("", |o| two(REGULARS[o.guest].name));
                if let Some(s) = village::serve(store, i, now) {
                    ding("chime");
                    let extra = s.recipe.map_or(String::new(), |r| format!("  📖 {} {}", bi("Neues Rezept:", "New recipe:"), good_label(r)));
                    self.say(format!("💛 {who}: +{}🍪{extra}", s.coins));
                    self.doing.tale = s.tale;
                    self.folded &= s.tale.is_none();
                }
            }
            Act::Board(i) => {
                if let Some(r) = village::ride(store, i, now) {
                    ding("chime");
                    self.doing.trip = Some(Trip { stop: i, at: Instant::now(), tale: r.tale, souvenir: r.souvenir, over: false });
                }
            }
            Act::Remember(i) => {
                let s = &STOPS[i];
                ding("chime");
                self.doing.trip = Some(Trip { stop: i, at: Instant::now(), tale: s.tales[(self.look.0.rides(i) - 1).max(0) as usize % s.tales.len()], souvenir: false, over: false });
            }
            Act::Arrive => {
                if let Some(t) = &mut self.doing.trip {
                    t.over = true;
                }
            }
            Act::GetOff => self.doing.trip = None,
            Act::Cans => self.doing.game = Some(Game::Cans { left: 3, hits: 0, start: Instant::now(), thrown: None }),
            Act::Cups => self.doing.game = Some(Game::Cups { ball: rand::random::<u32>() as usize % 3, start: Instant::now(), swaps: std::array::from_fn(|_| rand::random::<u32>() as usize % 2), picked: None }),
            Act::Pairs => {
                let mut cards: Vec<usize> = (0..12).map(|i| i / 2).collect();
                for i in (1..cards.len()).rev() {
                    cards.swap(i, rand::random::<u32>() as usize % (i + 1));
                }
                self.doing.game = Some(Game::Pairs { cards, open: vec![], found: vec![], tries: 0 });
            }
            Act::Throw => {
                let still = cfg.get_bool("ui.reduced_motion", false);
                if let Some(Game::Cans { start, thrown, .. }) = &mut self.doing.game {
                    if thrown.is_none() {
                        ding("pop");
                        *thrown = Some((Instant::now(), cans_aim(start, still)));
                    }
                }
            }
            Act::Pick(slot) => {
                if self.cups_rest() {
                    if let Some(Game::Cups { ball, swaps, picked, .. }) = &mut self.doing.game {
                        *picked = cups_at(swaps, 1e6, 1.0).0.iter().position(|a| a.0 as usize == slot);
                        ding(if *picked == Some(*ball) { "chime" } else { "pop" });
                        self.folded = false;
                    }
                }
            }
            Act::Flip(i) => {
                if let Some(Game::Pairs { cards, open, found, tries }) = &mut self.doing.game {
                    if !open.contains(&i) && !found.contains(&cards[i]) {
                        // A wrong pair stays open until the next card: no hurry.
                        if open.len() == 2 {
                            open.clear();
                        }
                        open.push(i);
                        ding("pop");
                        if let [a, b] = open[..] {
                            *tries += 1;
                            if cards[a] == cards[b] {
                                found.push(cards[a]);
                                open.clear();
                            }
                        }
                    }
                }
            }
            Act::Next => {
                let points = match &self.doing.game {
                    Some(Game::Cups { ball, picked: Some(p), .. }) => if p == ball { 3 } else { 1 },
                    Some(Game::Pairs { found, tries, .. }) if found.len() == 6 => match tries { ..=9 => 3, 10..=14 => 2, _ => 1 },
                    _ => return,
                };
                self.pay(cfg, store, points);
            }
            Act::Quit => self.doing.game = None,
            Act::Trade(id) => {
                if village::trade(store, id, now) {
                    ding("chime");
                    self.say(format!("🎁 {} – {}", house::label(id), bi("zu finden unter „Zuhause“", "find it under “Home”")));
                }
            }
            Act::Play => {
                if self.doing.playing.take().is_some() {
                    music::rehearse(cfg, None);
                } else {
                    self.doing.playing = Some(Instant::now());
                    music::rehearse(cfg, self.song.map(music::Track::Song));
                    village::rehearsed(store, now);
                }
            }
            Act::Song(_) | Act::Beat(..) => {
                let mut song = self.song.unwrap_or_default();
                match a {
                    Act::Song(i) => song = village::SONGS[i].2,
                    Act::Beat(r, b) => song[r] ^= 1 << b,
                    _ => {}
                }
                village::set_song(store, song);
                self.song = Some(song);
                if self.doing.playing.is_some() {
                    // The new version starts from its first beat.
                    self.doing.playing = Some(Instant::now());
                    music::rehearse(cfg, Some(music::Track::Song(song)));
                }
            }
            Act::Toggle(key, default) => {
                cfg.set_bool(key, !cfg.get_bool(key, default));
                cfg.save();
            }
            Act::Louder(by) => {
                cfg.set_i64("music.volume", (cfg.get_i64("music.volume", 35) + by).clamp(0, 100));
                cfg.save();
            }
            Act::Dream(i) => self.doing.dream = Some(i),
            Act::Celebrate(i) => {
                let f = &FEASTS[i];
                if let Some(memento) = village::celebrate(store, f.event, now) {
                    ding("firework_pop");
                    self.doing.feast = Some(i);
                    self.card.turn_page();
                    let extra = if memento { format!("  🎁 {}", house::label(f.memento)) } else { String::new() };
                    self.say(format!("{} {}{extra}", f.icon, two(f.name)));
                }
            }
            Act::Feast(i) => {
                self.doing.feast = Some(i);
                self.card.turn_page();
            }
        }
        if !matches!(a, Act::Go(_) | Act::Home | Act::Post | Act::Open | Act::Beat(..)) {
            self.dirty = true;
        }
    }
}

fn new_cast(wait: f32) -> Cast {
    Cast { at: Instant::now(), wait, id: village::bite(now(), rand::random()).id }
}

/// The game itself moves even with reduced motion, only more slowly.
fn cans_aim(start: &Instant, still: bool) -> f32 {
    (start.elapsed().as_secs_f32() * if still { 0.7 } else { 1.7 }).sin()
}

/// Hot spots are all but invisible (1/255) and only there to catch the pointer; everything between
/// them lets clicks through to the desktop. The one under the pointer glows and says what it is.
fn draw_touch(c: &mut Canvas, spots: &[Spot], hover: Option<(RectF, String)>, k: f32, dpi: f32) {
    for s in spots {
        c.draw_rounded_rect(s.at, 10.0, 10.0, Some(&Brush::Solid(tiny_skia::Color::from_rgba8(0, 0, 0, 2))), None);
    }
    let Some((r, label)) = hover else { return };
    // A frame around half the sea would only be in the way; there the label is enough.
    if r.w * r.h < 14_000.0 {
        c.draw_rounded_rect(r, 10.0, 10.0, None, Some(Pen::round(tiny_skia::Color::from_rgba8(255, 236, 160, 235), 2.0)));
    }
    let px = (15.0 * dpi / k).clamp(5.0, 14.0);
    let (w, _) = measure_text(FontStyle::Bold, px, &label);
    let pill = RectF::new(r.x + r.w / 2.0 - w / 2.0 - px * 0.7, (r.y - px * 2.1).max(2.0), w + px * 1.4, px * 1.9);
    c.draw_rounded_rect(pill, px * 0.8, px * 0.8, Some(&Brush::Solid(bg_top())), Some(Pen::round(border_col(), 0.8)));
    c.draw_text_upright(FontStyle::Bold, px, pill, &label, text_white());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{ensure_kylie, test_store};
    use Place::*;

    fn fresh(name: &str) -> (Village, Config, MemoryStore) {
        let store = test_store(name);
        let cfg = Config::load(store.path.with_file_name("config.json"));
        cfg.set_bool("game.start_as_egg", false);
        ensure_kylie(&cfg, &store);
        let mut v = Village::new(false);
        v.on = true;
        look(&mut v, &store);
        (v, cfg, store)
    }

    #[test]
    fn compact_map_keeps_home_and_the_whole_keyboard_plan() {
        let (mut v, cfg, store) = fresh("compact_village");
        at(&mut v, &cfg, Map);
        let compact = acts(&v, &cfg);
        assert!(compact.contains(&Act::Book(true)) && compact.contains(&Act::Home));
        assert!(!compact.contains(&Act::Go(Dreams)));
        v.act(Act::Book(true), &cfg, &store);
        let plan = acts(&v, &cfg);
        assert!(plan.contains(&Act::Go(Dreams)) && plan.contains(&Act::Go(Feasts)));
        v.tracks = 2;
        assert!(acts(&v, &cfg).contains(&Act::Mat));
        v.act(Act::Mat, &cfg, &store);
        assert!(v.doing.mat);
        for (w, h) in [(1280,720), (1920,1080), (2560,1440)] {
            let mon = MonitorRect { full: (0,0,w,h), work: (0,0,w,h-48), is_primary: true };
            let g = geo(&mon, true, 1.0);
            let (left, right, y) = v.stand().unwrap();
            assert!(g.x + left * g.k >= 0.0 && g.x + right * g.k <= w as f32);
            assert!(g.y + y * g.k <= (h - 48) as f32);
        }
    }

    fn look(v: &mut Village, store: &MemoryStore) {
        village::arrive(store, now());
        v.look = (village::Look::new(store), village::orders(store, now()), Instant::now());
        v.find_story(&Config::load(store.path.with_file_name("config.json")), store);
        v.purses = vec![("cash:1".into(), "Kylie".into(), money::balance(store, "cash:1"))];
        v.song.get_or_insert_with(|| village::song(store));
    }

    fn at(v: &mut Village, cfg: &Config, p: Place) {
        v.place = p;
        v.arrive_at(cfg);
    }

    fn acts(v: &Village, cfg: &Config) -> Vec<Act> {
        let mut out: Vec<Act> = v.hot().iter().map(|s| s.act).collect();
        for r in v.view(cfg).1 {
            if let Row::Buttons(b) | Row::Line(_, b) | Row::Grid(_, _, b) = r {
                out.extend(b.into_iter().filter(|b| b.look != crate::windows::desk_card::Look::Off).map(|b| b.act));
            }
        }
        out
    }

    /// The whole desktop as it will look: wallpaper, place, Kylie, hot spots and the card.
    fn save(v: &Village, cfg: &Config, name: &str, hour: f32, (w, h): (i32, i32)) {
        let mon = MonitorRect { full: (0, 0, w, h), work: (0, 0, w, h - 40), is_primary: true };
        let g = geo(&mon, v.place == Map, 1.0);
        let mut pm = tiny_skia::Pixmap::new(w as u32, h as u32).unwrap();
        let mut c = Canvas::new(&mut pm);
        let sky = |r, g, b| tiny_skia::Color::from_rgba8(r, g, b, 255);
        c.draw_rect(RectF::new(0.0, 0.0, w as f32, h as f32), Some(&Brush::Linear { x0: 0.0, y0: 0.0, x1: w as f32, y1: h as f32, stops: vec![(0.0, sky(38, 66, 120)), (0.5, sky(110, 90, 150)), (1.0, sky(60, 120, 130))] }), None);
        let theme = ActiveTheme::Winter;
        let air = Air { t: 2.0, theme, fall: house::fall_for(theme, None), sky: Sky { hour, month: 12, moon: 0.4 }, worn: String::new(), ext: g.ext, lit: false };
        c.save();
        c.translate(g.x, g.y);
        c.scale(g.k, g.k);
        (v.scene(air, true).0)(&mut c);
        let spots = v.hot();
        let hover = v.hover.and_then(|i| spots.get(i)).map(|s| (s.at, s.label.clone()));
        draw_touch(&mut c, &spots, hover, g.k, 1.0);
        c.restore();
        let (a, b, y) = v.stand().unwrap_or((300.0, 340.0, art::H));
        let px = 208;
        let cat = crate::sprites::render_preview(160, "cat_mochi", "", 0.4);
        c.draw_pixmap_at(&cat, g.x + (a + b) / 2.0 * g.k - 80.0, g.y + y * g.k - 148.0, 160.0, 160.0, 1.0);
        let (title, rows) = v.view(cfg);
        let card = DeskCard::picture(&title, &rows);
        c.draw_pixmap_at(&card, g.x + 560.0 * g.k - px as f32, (g.y + 30.0 * g.k - card.height() as f32).max(10.0), card.width() as f32, card.height() as f32, 1.0);
        drop(c);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/qa-native");
        std::fs::create_dir_all(&dir).unwrap();
        pm.save_png(dir.join(format!("village_{name}.png"))).unwrap();
    }

    #[test]
    fn every_place_draws_and_offers_a_way_on() {
        let (mut v, cfg, store) = fresh("desk_village");
        for p in [Map, Market, Garden, Beach, Kitchen, Cafe, Station, Fair, Band, Dreams, Feasts, Tower] {
            at(&mut v, &cfg, p);
            v.hover = (p != Kitchen).then_some(1);
            assert!(!acts(&v, &cfg).is_empty(), "{p:?}");
            save(&v, &cfg, &format!("{p:?}").to_lowercase(), 13.0, (1920, 1080));
        }
        at(&mut v, &cfg, Map);
        save(&v, &cfg, "map_night", 23.0, (1366, 768));
        at(&mut v, &cfg, Fair);
        for (a, name) in [(Act::Cans, "cans"), (Act::Cups, "cups"), (Act::Pairs, "pairs")] {
            v.act(a, &cfg, &store);
            save(&v, &cfg, name, 13.0, (1920, 1080));
            v.act(Act::Quit, &cfg, &store);
        }
        at(&mut v, &cfg, Station);
        v.doing.trip = Some(Trip { stop: 1, at: Instant::now(), tale: STOPS[1].tales[0], souvenir: true, over: true });
        save(&v, &cfg, "ride", 13.0, (1920, 1080));
        at(&mut v, &cfg, Feasts);
        v.doing.feast = Some(0);
        save(&v, &cfg, "feast", 20.0, (1920, 1080));
        at(&mut v, &cfg, Dreams);
        v.doing.dream = Some(0);
        save(&v, &cfg, "dream", 13.0, (1920, 1080));
    }

    #[test]
    fn a_day_in_the_village_by_clicks() {
        let (mut v, cfg, store) = fresh("desk_day");
        // Garden: sow and water by clicking the same bed.
        at(&mut v, &cfg, Garden);
        let bed = |v: &Village| v.hot()[0].act;
        let a = bed(&v);
        v.act(a, &cfg, &store);
        look(&mut v, &store);
        assert!(v.look.0.bed(0).is_some_and(|b| !b.watered));
        let a = bed(&v);
        v.act(a, &cfg, &store);
        look(&mut v, &store);
        assert!(v.look.0.bed(0).unwrap().watered && v.doing.rain.is_some());
        // Market: nothing is paid before the player says yes.
        at(&mut v, &cfg, Market);
        let had = money::balance(&store, "cash:1");
        let ask = acts(&v, &cfg).into_iter().find(|a| matches!(a, Act::Ask(..))).unwrap();
        v.act(ask, &cfg, &store);
        v.act(Act::Buy(false), &cfg, &store);
        assert_eq!(money::balance(&store, "cash:1"), had);
        v.act(ask, &cfg, &store);
        assert_eq!(money::balance(&store, "cash:1"), had);
        v.act(Act::Buy(true), &cfg, &store);
        assert!(money::balance(&store, "cash:1") < had);
        // Without a question nothing can be bought at all.
        let had = money::balance(&store, "cash:1");
        v.act(Act::Buy(true), &cfg, &store);
        assert_eq!(money::balance(&store, "cash:1"), had);
        // Beach: a bite is landed with one click and shown.
        at(&mut v, &cfg, Beach);
        v.doing.cast = Some(Cast { at: crate::ago(Duration::from_secs(3)), wait: 1.0, id: BITES[0].id });
        let a = v.hot()[0].act;
        v.act(a, &cfg, &store);
        assert!(v.doing.up.is_some() && v.doing.cast.is_none());
        // Fair: the last ball lands, the cans fall, tickets come.
        at(&mut v, &cfg, Fair);
        let before = village::Look::new(&store).tickets();
        v.doing.game = Some(Game::Cans { left: 1, hits: 6, start: Instant::now(), thrown: Some((crate::ago(Duration::from_secs(3)), 0.0)) });
        v.run(&cfg, &store, false);
        assert!(v.doing.game.is_none());
        assert_eq!(village::Look::new(&store).tickets(), before + 3);
        // Leaving a place forgets the game, not the save.
        v.act(Act::Pairs, &cfg, &store);
        at(&mut v, &cfg, Map);
        assert!(v.doing.game.is_none());
    }

    /// The whole second season by clicks on the card alone: both puzzle forms, every choice, no window.
    #[test]
    fn the_second_season_is_played_on_the_desktop() {
        std::thread::scope(|s| {
            for way in 0..3 {
                s.spawn(move || play_season(way));
            }
        });
    }

    fn play_season(way: usize) {
        {
            let (mut v, cfg, store) = fresh(&format!("desk_tale{way}"));
            let st = Story::for_cfg(&store, &cfg, false);
            assert!(v.ahead.0.is_none() && !acts(&v, &cfg).contains(&Act::Listen), "not before the first season ends");
            st.set("scene:H12", "done");
            look(&mut v, &store);
            for s in crate::story::book().thread(tale::THREAD) {
                at(&mut v, &cfg, Map);
                assert!(v.news(now()).iter().any(|n| *n) && !v.lit() || s.id == "L10", "{}", s.id);
                assert!(acts(&v, &cfg).contains(&Act::Listen));
                at(&mut v, &cfg, tale::place(&s.id));
                v.act(Act::Listen, &cfg, &store);
                let mut n = 0;
                while v.doing.story.as_ref().unwrap().idx.is_some() {
                    n += 1;
                    assert!(n < 200, "{} never ends", s.id);
                    let i = v.doing.story.as_ref().unwrap().idx.unwrap();
                    if way == 0 && n == 9 {
                        save(&v, &cfg, &format!("tale_{}_{n:02}", s.id), 22.0, (1920, 1080));
                    }
                    let can = acts(&v, &cfg);
                    let mut click = |a: Do| {
                        assert!(acts(&v, &cfg).contains(&Act::Tale(a)), "{} step {i}: no button for {a:?}", s.id);
                        v.act(Act::Tale(a), &cfg, &store);
                    };
                    if can.contains(&Act::Tale(Do::On)) {
                        click(Do::On);
                    } else if can.contains(&Act::Tale(Do::Opt(0))) {
                        let opts = can.iter().filter(|a| matches!(a, Act::Tale(Do::Opt(_)))).count();
                        click(Do::Opt(way % opts));
                    } else {
                        let crate::story::StepKind::Puzzle { id } = &s.steps[i].kind else { panic!("{} step {i}: no way on", s.id) };
                        let p = crate::story::book().puzzle(id).unwrap();
                        let ints = |v: &serde_json::Value| -> Vec<usize> { v.as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as usize).collect() };
                        match way {
                            0 => {
                                let e = p.easy.as_ref().unwrap();
                                click(Do::Easy((e.answer + 1) % 3));
                                assert!(!st.solved(id));
                                v.act(Act::Tale(Do::Easy(e.answer)), &cfg, &store);
                            }
                            1 => {
                                click(Do::Hard(true));
                                let d = &p.hard.data;
                                match p.hard.kind.as_str() {
                                    "pick" => click(Do::Put(ints(&d["answer"])[0])),
                                    "grid" => {
                                        for tile in [7, 11, 10, 9, 8] {
                                            click(Do::Put(tile));
                                        }
                                        save(&v, &cfg, "tale_grid", 22.0, (1366, 768));
                                        v.act(Act::Tale(Do::Check), &cfg, &store);
                                    }
                                    _ => {
                                        for x in ints(&d["answers"][0]) {
                                            click(Do::Put(x));
                                        }
                                        click(Do::Check);
                                    }
                                }
                            }
                            _ => {
                                click(Do::Hint);
                                click(Do::Hint);
                                for _ in 0..=p.solution.de.lines().count() {
                                    v.act(Act::Tale(Do::Together), &cfg, &store);
                                }
                            }
                        }
                        assert_eq!(st.get(&format!("solved:{id}")).as_deref(), Some(["easy", "hard", "together"][way]), "{id}");
                    }
                    if n == 3 {
                        // Leaving in the middle loses nothing.
                        let i = v.doing.story.as_ref().unwrap().idx;
                        v.act(Act::Shut, &cfg, &store);
                        v.act(Act::Listen, &cfg, &store);
                        assert_eq!(v.doing.story.as_ref().unwrap().idx, i, "{}", s.id);
                    }
                }
                assert!(st.done(&s.id));
                look(&mut v, &store);
            }
            assert!(v.ahead.0.is_none() && v.lit());
            assert_eq!(st.get("l07_weg").as_deref(), Some(["alle", "brief", "kylie"][way]));
        }
    }

    /// Whoever speaks in a scene can be seen in it.
    #[test]
    fn every_speaker_is_there() {
        for s in crate::story::book().thread(tale::THREAD) {
            let here: Vec<&str> = tale::cast(&s.id, true).iter().map(|i| if *i == tale::ILVY { "Ilvy" } else { REGULARS[*i].name.0 }).collect();
            for x in &s.steps {
                let replies = match &x.kind {
                    crate::story::StepKind::Choice { opts, .. } => opts.iter().flat_map(|o| &o.reply).collect(),
                    _ => vec![],
                };
                for y in std::iter::once(x).chain(replies) {
                    if let crate::story::StepKind::Say { name: Some(n), .. } = &y.kind {
                        assert!(here.contains(&n.de.as_str()), "{}: {}", s.id, n.de);
                    }
                }
            }
        }
    }

    #[test]
    fn cups_only_ever_swap_and_never_get_lost() {
        let swaps = [0, 1, 1, 0, 1, 0];
        for i in 0..200 {
            let (at, rest) = cups_at(&swaps, i as f32 * 0.03 - 0.5, 0.6);
            assert!(at.iter().all(|a| (0.0..=2.0).contains(&a.0)));
            assert!((at.iter().map(|a| a.0).sum::<f32>() - 3.0).abs() < 0.001);
            if rest {
                let mut s: Vec<usize> = at.iter().map(|a| a.0 as usize).collect();
                s.sort();
                assert_eq!(s, [0, 1, 2]);
            }
        }
        // 0 1 2 → 1 0 2 → 1 2 0: follow cup 0 by hand.
        assert_eq!(cups_at(&[0, 1], 9.0, 0.6).0[0].0, 2.0);
    }

    #[test]
    fn the_picture_fills_every_screen_and_chat_finds_the_places() {
        for (w, h, k) in [(1366, 728, 1.0), (1920, 1040, 1.0), (3840, 2100, 1.7), (3440, 1400, 1.2), (1080, 1880, 1.0)] {
            for map in [true, false] {
                let g = geo(&MonitorRect { full: (-w, 0, w, h + 40), work: (-w, 0, w, h), is_primary: false }, map, k);
                assert!(g.rect.3 as f32 <= h as f32 * 0.63 && g.rect.1 + g.rect.3 == h);
                // The drawing reaches both edges.
                assert!((g.x - g.ext * g.k - g.rect.0 as f32).abs() < 1.5 && (art::W + 2.0 * g.ext) * g.k >= w as f32 - 1.5, "{w} {g:?}");
            }
        }
        for (text, want) in [("Geh ins Dorf!", Some(Map)), ("ab zum Strand", Some(Beach)), ("go to the café", Some(Cafe)), ("Lass uns zum Jahrmarkt gehen", Some(Fair)), ("Ich geh morgen auf den Markt", None), ("Geh in die Küche", None), ("Wie ist es im Dorf?", None), ("geh zum Strand oder zum Markt", None)] {
            assert_eq!(parse_chat_intent(text), want, "{text}");
        }
    }
}
