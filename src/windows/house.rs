//! Pet houses (WP7): wallpaper, floor, lamp and placed furniture per pet (pets.house JSON),
//! the cozy indoor backdrop along the bottom of the primary work area, and the
//! "geh rein / geh raus" chat intent. Indoors = cfg "game.indoors".
//!
//! Furniture stays the separate draggable `Furniture` windows; the backdrop sits at the very
//! bottom of the Z-order so pet, bed and furniture always stand in front of it.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::Instant;

use chrono::Timelike;
use rusqlite::OptionalExtension;
use serde_json::{json, Value};
use tiny_skia::{Color, Pixmap};

use crate::config::Config;
use crate::dialogs::bi;
use crate::game::{money, shop};
use crate::gfx::layered_window::{primary_monitor, LayeredWindow};
use crate::gfx::{Brush, Canvas, Pen, RectF};
use crate::memory_store::MemoryStore;
use crate::season_world::ActiveTheme;
use crate::windows::furniture::{self, Furniture};

/// (id, German, English)
pub const WALLPAPERS: [(&str, &str, &str); 6] = [
    ("stripes", "Streifen", "Stripes"),
    ("dots", "Tupfen", "Polka dots"),
    ("gingham", "Karo", "Gingham"),
    ("diamonds", "Rauten", "Diamonds"),
    ("stars", "Sternchen", "Little stars"),
    ("plain", "Schlicht & warm", "Plain & warm"),
];
pub const FLOORS: [(&str, &str, &str); 4] = [
    ("planks", "Holzdielen", "Wooden planks"),
    ("parquet", "Parkett", "Parquet"),
    ("tiles", "Fliesen", "Tiles"),
    ("carpet", "Teppichboden", "Carpet"),
];

/// Backdrop strip height in px; the floor band at its bottom.
pub const STRIP_H: i32 = 260;
const FLOOR_H: f32 = 64.0;

/// Wall base + pattern colour.
pub fn wall_rgb(id: &str) -> ((u8, u8, u8), (u8, u8, u8)) {
    match id {
        "dots" => ((252, 236, 222), (238, 170, 150)),
        "gingham" => ((246, 240, 226), (214, 160, 120)),
        "diamonds" => ((232, 238, 226), (176, 196, 160)),
        "stars" => ((60, 66, 104), (250, 220, 140)),
        "plain" => ((250, 228, 200), (236, 206, 170)),
        _ => ((248, 232, 214), (232, 196, 176)),
    }
}

/// Floor base + line colour.
pub fn floor_rgb(id: &str) -> ((u8, u8, u8), (u8, u8, u8)) {
    match id {
        "parquet" => ((186, 130, 84), (150, 100, 62)),
        "tiles" => ((226, 222, 214), (190, 184, 176)),
        "carpet" => ((176, 110, 120), (196, 132, 140)),
        _ => ((200, 150, 104), (160, 112, 74)),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub kind: String,
    /// Screen position of the furniture window; None = default spot on the floor.
    pub pos: Option<(i32, i32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct House {
    pub wallpaper: String,
    pub floor: String,
    pub lamp: bool,
    pub furniture: Vec<Placed>,
    /// Kylie only: cfg "room.items" as last taken over, so new treat-shop buys get placed once.
    pub legacy_seen: String,
}

impl House {
    pub fn from_json(v: &Value) -> Self {
        let s = |k: &str, d: &str| v[k].as_str().unwrap_or(d).to_string();
        let furniture = v["furniture"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|f| {
                        let kind = f["kind"].as_str()?.to_string();
                        let pos = match (f["x"].as_i64(), f["y"].as_i64()) {
                            (Some(x), Some(y)) => Some((x as i32, y as i32)),
                            _ => None,
                        };
                        Some(Placed { kind, pos })
                    })
                    .collect()
            })
            .unwrap_or_default();
        House { wallpaper: s("wallpaper", "stripes"), floor: s("floor", "planks"), lamp: v["lamp"].as_bool().unwrap_or(true), furniture, legacy_seen: s("legacy_seen", "") }
    }

    pub fn to_json(&self) -> Value {
        let furniture: Vec<Value> = self
            .furniture
            .iter()
            .map(|f| match f.pos {
                Some((x, y)) => json!({"kind": f.kind, "x": x, "y": y}),
                None => json!({"kind": f.kind}),
            })
            .collect();
        // "migrated" marks that Kylie's legacy room.items were taken over (once, even if she later clears her house).
        json!({"wallpaper": self.wallpaper, "floor": self.floor, "lamp": self.lamp, "furniture": furniture, "legacy_seen": self.legacy_seen, "migrated": true})
    }

    /// Places treat-shop pieces bought since the last look (the 6.x shop still writes cfg "room.items"),
    /// once each: putting one away later does not bring it back.
    pub fn sync_legacy(&mut self, room_items: &str) -> bool {
        if self.legacy_seen == room_items {
            return false;
        }
        let count = |raw: &str| {
            let mut m: BTreeMap<String, i64> = BTreeMap::new();
            for (k, _) in furniture::parse_items(raw) {
                *m.entry(k).or_default() += 1;
            }
            m
        };
        let old = count(&self.legacy_seen);
        for (kind, n) in count(room_items) {
            for _ in old.get(&kind).copied().unwrap_or(0)..n {
                self.furniture.push(Placed { kind: kind.clone(), pos: None });
            }
        }
        self.legacy_seen = room_items.to_string();
        true
    }

    pub fn placed(&self, kind: &str) -> i64 {
        self.furniture.iter().filter(|f| f.kind == kind).count() as i64
    }

    /// Drops placed pieces beyond what is owned (sold, gifted or removed elsewhere).
    pub fn clamp_to(&mut self, owned: &[(String, i64)]) {
        let mut left: BTreeMap<&str, i64> = owned.iter().map(|(k, n)| (k.as_str(), *n)).collect();
        self.furniture.retain(|f| match left.get_mut(f.kind.as_str()) {
            Some(n) if *n > 0 => {
                *n -= 1;
                true
            }
            _ => false,
        });
    }
}

/// The house as stored, or – for Kylie (pet 1) before the one-time migration – her 6.x cfg "room.items".
pub fn resolve(pet_id: i64, stored: &Value, legacy_room: &str) -> House {
    let mut h = House::from_json(stored);
    if pet_id == 1 && stored.get("migrated").is_none() {
        h.furniture = furniture::parse_items(legacy_room).into_iter().map(|(kind, pos)| Placed { kind, pos }).collect();
        h.legacy_seen = legacy_room.to_string();
    }
    h
}

fn read_json(store: &MemoryStore, pet_id: i64) -> Value {
    store
        .with_db(|db| db.query_row("SELECT house FROM pets WHERE id=?1", [pet_id], |r| r.get::<_, String>(0)).optional())
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| json!({}))
}

/// Writes only the house column, so the sim's stats are never clobbered from here.
/// ponytail: `game::save_pet` writes every column, so a sim tick holding an older copy can undo a
/// house edit made in the same instant; a per-column save there would close that gap.
/// True when the row was saved.
fn write(store: &MemoryStore, pet_id: i64, h: &House) -> bool {
    store.with_db(|db| db.execute("UPDATE pets SET house=?2 WHERE id=?1", rusqlite::params![pet_id, h.to_json().to_string()])).is_ok_and(|n| n == 1)
}

/// Fresh read (migrating Kylie's legacy room once, then placing new treat-shop buys).
pub fn load(cfg: &Config, store: &MemoryStore, pet_id: i64) -> House {
    let stored = read_json(store, pet_id);
    let legacy = cfg.get_str("room.items", "");
    let mut h = resolve(pet_id, &stored, &legacy);
    if pet_id == 1 && (h.sync_legacy(&legacy) || stored.get("migrated").is_none()) {
        let _ = write(store, pet_id, &h);
    }
    h
}

/// Read-modify-write from a fresh copy; tells the desktop to rebuild via cfg "game.house_rev".
pub fn update(cfg: &Config, store: &MemoryStore, pet_id: i64, f: impl FnOnce(&mut House)) {
    let mut h = load(cfg, store, pet_id);
    f(&mut h);
    let _ = write(store, pet_id, &h);
    cfg.set_i64("game.house_rev", cfg.get_i64("game.house_rev", 0) + 1);
    cfg.save();
}

/// Furniture a pet may place: shop `home:*` items (own + shared pantry) and, for Kylie, the
/// legacy treat-shop pieces in cfg "room.items". Placing never consumes anything.
pub fn owned(cfg: &Config, store: &MemoryStore, pet_id: i64) -> Vec<(String, i64)> {
    let mut m: BTreeMap<String, i64> = BTreeMap::new();
    for owner in [pet_id.to_string(), "shared".to_string()] {
        for (id, n) in money::items(store, &owner) {
            if shop::item(&id).is_some_and(|i| i.kind == shop::Kind::Furniture) {
                *m.entry(id).or_default() += n;
            }
        }
    }
    if pet_id == 1 {
        for (kind, _) in furniture::parse_items(&cfg.get_str("room.items", "")) {
            *m.entry(kind).or_default() += 1;
        }
        for (id, ..) in STORY_PIECES {
            if owns_piece(store, id) {
                m.insert(id.to_string(), 1);
            }
        }
    }
    m.into_iter().collect()
}

/// Story rewards that arrive as real furniture in Kylie's room (id, German, English).
/// ponytail: the other story furniture rewards stay album keepsakes until they get a drawing.
pub const STORY_PIECES: [(&str, &str, &str); 4] = [
    ("handtuch", "🧺 Gefaltetes Handtuch", "🧺 Folded towel"),
    ("posttuer", "🚪 Gelbe Posttür", "🚪 Yellow post door"),
    ("porto", "🐕 Porto, der Spielzeughund", "🐕 Porto, the toy dog"),
    ("presse", "📰 Druckerpresse", "📰 Printing press"),
];

/// Kylie's room is one room for every mode (pets.house has no profile), so a story piece earned
/// in either story profile is hers; a mode switch never clamps it out of the room.
fn owns_piece(store: &MemoryStore, id: &str) -> bool {
    ["main", "sandbox"].iter().any(|p| crate::story::Story::new(store, *p).get(&format!("item:{id}")).is_some())
}

/// Door, Porto and press arrive by themselves, once each, in Kylie's room (the towel is the
/// player's own H02 placing). Putting one away later does not bring it back. The house is
/// written first (and checked); the profile-free claim follows, so a crash in between only
/// means the next tick finds the piece already there and just claims it.
pub fn arrive_story_pieces(cfg: &Config, store: &MemoryStore) {
    // ponytail: the claim lives in the "main" profile for both modes; the room has no profile.
    let main = crate::story::Story::new(store, "main");
    for id in ["posttuer", "porto", "presse"] {
        if !owns_piece(store, id) || main.get(&format!("claim:placed:{id}")).is_some() {
            continue;
        }
        let mut h = load(cfg, store, 1);
        if !h.furniture.iter().any(|f| f.kind == id) {
            h.furniture.push(Placed { kind: id.to_string(), pos: None });
            if !write(store, 1, &h) {
                continue; // not saved: try again on the next tick
            }
            cfg.set_i64("game.house_rev", cfg.get_i64("game.house_rev", 0) + 1);
            cfg.save();
        }
        main.claim(&format!("placed:{id}"));
    }
}

/// Porto's bark switch (story key; no hunger, wallet or growth).
pub fn porto_barks(cfg: &Config, store: &MemoryStore) -> bool {
    crate::story::Story::new(store, crate::story::profile(cfg)).get("porto:bark").as_deref() == Some("1")
}

/// SF18 "Er darf erst mal einen behalten": Porto guards Milla's letter (a paper corner shows).
pub fn porto_keeps_letter(cfg: &Config, store: &MemoryStore) -> bool {
    crate::story::Story::new(store, crate::story::profile(cfg)).get("sf18_ende").as_deref() == Some("behalten")
}

/// Stamps the press can print: the collected stamp ids, in collection order.
pub fn press_motifs(cfg: &Config, store: &MemoryStore) -> Vec<String> {
    crate::story::Story::new(store, crate::story::profile(cfg)).keys_with_prefix("stamp:").into_iter().map(|(k, _)| k[6..].to_string()).collect()
}

/// Clicking a story piece (also the House tab buttons). Returns a bubble line, None = nothing to do.
/// Porto toggles his bark; the press prints one stamp motif into the album per day.
pub fn use_piece(cfg: &Config, store: &MemoryStore, kind: &str) -> Option<String> {
    let st = crate::story::Story::new(store, crate::story::profile(cfg));
    match kind {
        "porto" => {
            let on = !porto_barks(cfg, store);
            st.set("porto:bark", if on { "1" } else { "0" });
            crate::sound::play_sound(if on { "squeak" } else { "pop" }, Some(cfg));
            let mut line = if on { bi("Porto: Wuff! (Bellen an)", "Porto: Woof! (bark on)") } else { bi("Porto ist jetzt still. (Bellen aus)", "Porto is quiet now. (bark off)") }.to_string();
            // ponytail: "gelegentlich" = every third tap, no RNG needed.
            if porto_keeps_letter(cfg, store) && st.inc("porto:taps") % 3 == 0 {
                line.push_str(bi(" Eine Ecke Papier schaut aus seinem Maul.", " A corner of paper peeks out of his mouth."));
            }
            Some(line)
        }
        "presse" => {
            let today = chrono::Local::now().format("%Y-%m-%d").to_string();
            if !st.keys_with_prefix(&format!("item:druck_{today}_")).is_empty() {
                return Some(bi("Die Presse ruht bis morgen – heute ist schon gedruckt.", "The press rests until tomorrow – today’s print is done.").to_string());
            }
            // Motif: the one the player picked in the House tab ("presse:motif"); else one of the
            // collected stamps, a different one each day; Kylie before the first.
            let stamps = press_motifs(cfg, store);
            let day = chrono::Datelike::ordinal(&chrono::Local::now()) as usize;
            let motif = st
                .get("presse:motif")
                .filter(|m| stamps.contains(m))
                .or_else(|| stamps.get(day % stamps.len().max(1)).cloned())
                .unwrap_or_else(|| "kylie".into());
            if !st.reward(&format!("druck_{today}_{motif}"), "album") {
                return Some(bi("Der Druck konnte nicht gespeichert werden.", "The print could not be saved.").to_string());
            }
            crate::sound::play_sound("chime", Some(cfg));
            Some(bi("Ratsch-klack! Ein frischer Druck liegt im Album.", "Clack-clunk! A fresh print is in the album.").to_string())
        }
        _ => None,
    }
}

/// "🪴 Zimmerpflanze" for shop and legacy ids alike.
pub fn label(kind: &str) -> String {
    if let Some(it) = shop::item(kind) {
        return format!("{} {}", it.icon, it.name());
    }
    if let Some(p) = STORY_PIECES.iter().find(|p| p.0 == kind) {
        return bi(p.1, p.2).to_string();
    }
    furniture::CATALOG.iter().find(|c| c.0 == kind).map_or_else(|| kind.to_string(), |c| bi(c.1, c.2).to_string())
}

/// Kylie's placed furniture for the desktop windows.
pub fn desktop_room(cfg: &Config, store: &MemoryStore) -> Vec<Placed> {
    let mut h = load(cfg, store, 1);
    h.clamp_to(&owned(cfg, store, 1));
    h.furniture
}

/// After a drag: the windows' positions become Kylie's house furniture.
pub fn save_positions(cfg: &Config, store: &MemoryStore, room: &[Furniture]) {
    let mut h = load(cfg, store, 1);
    h.furniture = room.iter().map(|f| Placed { kind: f.kind.clone(), pos: Some((f.x, f.y)) }).collect();
    let _ = write(store, 1, &h);
}

pub fn indoors(cfg: &Config) -> bool {
    cfg.get_bool("game.indoors", false)
}

/// Sets indoors/outdoors; returns a cute reply for chat and bubble.
pub fn go(cfg: &Config, inside: bool) -> &'static str {
    let was = indoors(cfg);
    cfg.set_bool("game.indoors", inside);
    cfg.save();
    match (inside, was) {
        (true, true) => bi("Ich bin doch schon drinnen – schön kuschelig hier! 😺", "I’m already inside – so cozy in here! 😺"),
        (false, false) => bi("Ich bin doch schon draußen! 🌤", "I’m already outside! 🌤"),
        (true, false) => bi("🏠 Ab ins Warme! Ich mach’s mir drinnen gemütlich.", "🏠 Into the warmth! Getting cozy inside."),
        (false, true) => bi("🌤 Ab nach draußen – frische Luft schnuppern!", "🌤 Off outside – time for some fresh air!"),
    }
}

/// "geh rein", "rein ins Haus", "go inside" → Some(true); "geh raus", "raus", "go outside" → Some(false).
/// ponytail: whole-word lists, not NLU – like the snow parser. Short commands only (≤ 5 words, no "?"),
/// so questions and stories still reach the LLM. Add words here when people phrase it differently.
pub fn parse_chat_intent(msg: &str) -> Option<bool> {
    if msg.contains('?') {
        return None;
    }
    let lower = msg.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    if words.is_empty() || words.len() > 5 {
        return None;
    }
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    // First person, negation, wishes and small talk: "ich geh gleich raus", "geh nicht raus", "I want to go outside".
    if has(&["ich", "i", "wir", "we", "nicht", "kein", "not", "don", "dont", "never", "nie", "will", "möchte", "want", "mag", "like",
        "gleich", "später", "later", "morgen", "tomorrow", "ist", "is", "es", "it", "wie", "how", "wann", "when", "warum", "why", "was", "what"]) {
        return None;
    }
    // Imperatives only: "die Sonne kommt raus" / "der Hund geht raus" are statements.
    let go = has(&["geh", "komm", "lauf", "ab", "go", "come", "get", "head", "run", "reingehen", "rausgehen"]);
    let pair = |a: &[&str], b: &[&str]| has(a) && has(b);
    let inside = has(&["rein", "hinein", "herein", "inside", "indoors", "drinnen", "reingehen"])
        || pair(&["ins"], &["haus", "warme"])
        || pair(&["in", "into"], &["house"]);
    let outside = has(&["raus", "hinaus", "heraus", "outside", "outdoors", "draußen", "draussen", "rausgehen"]) || (has(&["out"]) && go);
    let house_word = has(&["haus", "house", "warme"]);
    match (inside, outside) {
        (true, false) if go || (house_word && words.len() <= 3) => Some(true),
        (false, true) if go || words == ["raus"] || words == ["nach", "draußen"] || words == ["nach", "draussen"] => Some(false),
        _ => None,
    }
}

// ---------- desktop scene ----------

struct Scene {
    strip: LayeredWindow,
    mini: LayeredWindow,
    base: Option<Pixmap>,
    base_key: String,
    house: House,
    rev: i64,
    /// 0 = gone, 1 = fully in.
    vis: f32,
    last: Instant,
    last_mini: Option<Instant>,
    last_z: Option<Instant>,
}

thread_local! {
    // ponytail: lives here instead of an `App` field to keep app.rs untouched; main thread only.
    static SCENE: RefCell<Option<Scene>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fall {
    None,
    Snow,
    Rain,
    Leaves,
    Petals,
}

fn fall_for(theme: ActiveTheme, weather: Option<&str>) -> Fall {
    let w = weather.unwrap_or("").to_lowercase();
    let any = |l: &[&str]| l.iter().any(|k| w.contains(k));
    if any(&["rain", "regen", "drizzle", "shower", "schauer", "niesel"]) {
        Fall::Rain
    } else if any(&["snow", "schnee"]) || matches!(theme, ActiveTheme::Winter | ActiveTheme::NewYear) {
        Fall::Snow
    } else if matches!(theme, ActiveTheme::Autumn | ActiveTheme::Halloween) {
        Fall::Leaves
    } else if theme == ActiveTheme::Spring {
        Fall::Petals
    } else {
        Fall::None
    }
}

fn is_night() -> bool {
    let h = chrono::Local::now().hour();
    !(7..19).contains(&h)
}

fn rgb(c: (u8, u8, u8)) -> Color {
    Color::from_rgba8(c.0, c.1, c.2, 255)
}

fn rgba(c: (u8, u8, u8), a: u8) -> Color {
    Color::from_rgba8(c.0, c.1, c.2, a)
}

/// Window-to-outside frame (x, y, w, h) in strip coordinates; the mini window covers its glass.
fn window_frame(w: f32) -> (f32, f32, f32, f32) {
    ((w * 0.70).round(), 34.0, 180.0, 120.0)
}
const GLASS_INSET: f32 = 10.0;

fn draw_backdrop(c: &mut Canvas, w: f32, h: &House, night: bool) {
    let hh = STRIP_H as f32;
    let floor_y = hh - FLOOR_H;
    let (wall, pat) = wall_rgb(&h.wallpaper);
    // Wall with soft rounded top corners.
    c.draw_rounded_rect(RectF::new(0.0, 0.0, w, hh + 30.0), 22.0, 22.0, Some(&Brush::Solid(rgb(wall))), None);
    let p = Brush::Solid(rgba(pat, 150));
    match h.wallpaper.as_str() {
        "dots" => {
            for (row, y) in (0..).zip((24..floor_y as i32).step_by(30)) {
                for x in (((row % 2) * 16)..w as i32).step_by(32) {
                    c.draw_ellipse_center(x as f32, y as f32, 4.0, 4.0, Some(&p), None);
                }
            }
        }
        "gingham" => {
            let band = Brush::Solid(rgba(pat, 60));
            for x in (0..w as i32).step_by(28) {
                c.draw_rect(RectF::new(x as f32, 12.0, 14.0, floor_y - 12.0), Some(&band), None);
            }
            for y in (12..floor_y as i32).step_by(28) {
                c.draw_rect(RectF::new(0.0, y as f32, w, 14.0), Some(&band), None);
            }
        }
        "diamonds" => {
            for (row, y) in (0..).zip((30..floor_y as i32).step_by(36)) {
                for x in (((row % 2) * 20)..w as i32).step_by(40) {
                    let (x, y) = (x as f32, y as f32);
                    c.draw_polygon(&[(x, y - 9.0), (x + 7.0, y), (x, y + 9.0), (x - 7.0, y)], Some(&p), None);
                }
            }
        }
        "stars" => {
            for (row, y) in (0..).zip((26..floor_y as i32).step_by(40)) {
                for x in (((row % 2) * 24)..w as i32).step_by(48) {
                    let (x, y) = (x as f32, y as f32);
                    c.draw_polygon(&[(x, y - 6.0), (x + 1.6, y - 1.6), (x + 6.0, y), (x + 1.6, y + 1.6), (x, y + 6.0), (x - 1.6, y + 1.6), (x - 6.0, y), (x - 1.6, y - 1.6)], Some(&p), None);
                }
            }
        }
        "plain" => {
            let grad = Brush::Linear { x0: 0.0, y0: 0.0, x1: 0.0, y1: floor_y, stops: vec![(0.0, rgba(pat, 0)), (1.0, rgba(pat, 160))] };
            c.draw_rect(RectF::new(0.0, 10.0, w, floor_y - 10.0), Some(&grad), None);
        }
        _ => {
            for x in (0..w as i32).step_by(30) {
                c.draw_rect(RectF::new(x as f32, 10.0, 12.0, floor_y - 10.0), Some(&p), None);
            }
        }
    }
    // Floor + baseboard.
    let (fl, line) = floor_rgb(&h.floor);
    c.draw_rect(RectF::new(0.0, floor_y, w, FLOOR_H), Some(&Brush::Solid(rgb(fl))), None);
    let pen = Pen::round(rgb(line), 1.2);
    match h.floor.as_str() {
        "parquet" => {
            let alt = Brush::Solid(rgba(line, 90));
            for (row, y) in (0..).zip((floor_y as i32..STRIP_H).step_by(14)) {
                for x in (((row % 2) * 30)..w as i32).step_by(60) {
                    c.draw_rect(RectF::new(x as f32, y as f32, 30.0, 14.0), Some(&alt), None);
                }
            }
        }
        "tiles" => {
            for x in (0..w as i32).step_by(40) {
                c.draw_line(x as f32, floor_y, x as f32, hh, pen);
            }
            for y in ((floor_y as i32 + 20)..STRIP_H).step_by(20) {
                c.draw_line(0.0, y as f32, w, y as f32, pen);
            }
        }
        "carpet" => {
            let fleck = Brush::Solid(rgba(line, 200));
            for (row, y) in (0..).zip(((floor_y as i32 + 8)..STRIP_H).step_by(9)) {
                for x in (((row % 2) * 5)..w as i32).step_by(10) {
                    c.draw_ellipse_center(x as f32, y as f32, 1.2, 1.2, Some(&fleck), None);
                }
            }
        }
        _ => {
            for (row, y) in (0..).zip((floor_y as i32..STRIP_H).step_by(14)) {
                c.draw_line(0.0, y as f32, w, y as f32, pen);
                for x in (((row % 3) * 70)..w as i32).step_by(210) {
                    c.draw_line(x as f32, y as f32, x as f32, y as f32 + 14.0, pen);
                }
            }
        }
    }
    c.draw_rect(RectF::new(0.0, floor_y - 10.0, w, 10.0), Some(&Brush::Solid(Color::from_rgba8(252, 244, 232, 255))), Some(Pen::round(Color::from_rgba8(200, 176, 150, 255), 1.0)));

    // Window frame with sill and curtains (the glass itself is the animated mini window).
    let (fx, fy, fw, fh) = window_frame(w);
    let wood = Brush::Solid(Color::from_rgba8(176, 124, 84, 255));
    let edge = Pen::round(Color::from_rgba8(110, 74, 50, 220), 1.4);
    c.draw_rounded_rect(RectF::new(fx, fy, fw, fh), 8.0, 8.0, Some(&wood), Some(edge));
    c.draw_rounded_rect(RectF::new(fx + GLASS_INSET, fy + GLASS_INSET, fw - 2.0 * GLASS_INSET, fh - 2.0 * GLASS_INSET), 4.0, 4.0, Some(&Brush::Solid(Color::from_rgba8(170, 205, 235, 255))), None);
    c.draw_rounded_rect(RectF::new(fx - 10.0, fy + fh - 4.0, fw + 20.0, 10.0), 4.0, 4.0, Some(&wood), Some(edge));
    let curtain = Brush::Solid(Color::from_rgba8(236, 150, 150, 235));
    for cx in [fx - 18.0, fx + fw - 6.0] {
        c.draw_rounded_rect(RectF::new(cx, fy - 8.0, 24.0, fh + 4.0), 10.0, 10.0, Some(&curtain), None);
    }
    c.draw_rounded_rect(RectF::new(fx - 24.0, fy - 12.0, fw + 48.0, 6.0), 3.0, 3.0, Some(&wood), None);

    // Pendant lamp + warm light (stronger at night); without it the room dims at night.
    let lx = (w * 0.28).round();
    c.draw_line(lx, 0.0, lx, 44.0, Pen::round(Color::from_rgba8(90, 80, 80, 255), 2.0));
    if h.lamp {
        let a = if night { 120 } else { 50 };
        let glow = Brush::Radial { cx: lx, cy: 70.0, r: 260.0, stops: vec![(0.0, Color::from_rgba8(255, 214, 140, a)), (1.0, Color::from_rgba8(255, 214, 140, 0))] };
        c.draw_rect(RectF::new(lx - 260.0, 0.0, 520.0, hh), Some(&glow), None);
        c.draw_ellipse_center(lx, 62.0, 9.0, 7.0, Some(&Brush::Solid(Color::from_rgba8(255, 244, 200, 255))), None);
    } else if night {
        c.draw_rect(RectF::new(0.0, 0.0, w, hh), Some(&Brush::Solid(Color::from_rgba8(20, 24, 50, 80))), None);
    }
    c.draw_polygon(&[(lx - 12.0, 42.0), (lx + 12.0, 42.0), (lx + 28.0, 62.0), (lx - 28.0, 62.0)], Some(&Brush::Solid(Color::from_rgba8(240, 180, 120, 255))), Some(Pen::round(Color::from_rgba8(150, 100, 70, 220), 1.2)));
}

/// The view through the window: sky, ground, a little tree and falling weather.
fn draw_outside(c: &mut Canvas, w: f32, h: f32, theme: ActiveTheme, fall: Fall, night: bool, t: f32) {
    let (top, bottom) = if night { ((22, 28, 62), (54, 62, 104)) } else if fall == Fall::Rain || fall == Fall::Snow { ((150, 166, 190), (206, 214, 228)) } else { ((120, 186, 240), (204, 232, 252)) };
    c.draw_rect(RectF::new(0.0, 0.0, w, h), Some(&Brush::Linear { x0: 0.0, y0: 0.0, x1: 0.0, y1: h, stops: vec![(0.0, rgb(top)), (1.0, rgb(bottom))] }), None);
    if night || theme == ActiveTheme::StarryNight {
        c.draw_ellipse_center(w - 26.0, 20.0, 9.0, 9.0, Some(&Brush::Solid(Color::from_rgba8(250, 240, 200, 255))), None);
        for i in 0..8 {
            let (x, y) = ((i * 37 % 130) as f32 + 6.0, (i * 23 % 40) as f32 + 6.0);
            c.draw_ellipse_center(x, y, 1.1, 1.1, Some(&Brush::Solid(Color::from_rgba8(255, 255, 230, 220))), None);
        }
    } else if fall == Fall::None || fall == Fall::Petals {
        c.draw_ellipse_center(w - 26.0, 22.0, 11.0, 11.0, Some(&Brush::Solid(Color::from_rgba8(255, 216, 100, 255))), None);
    }
    let ground = match theme {
        ActiveTheme::Winter | ActiveTheme::NewYear => (238, 244, 252),
        ActiveTheme::Autumn => (196, 140, 84),
        ActiveTheme::Halloween => (96, 76, 64),
        ActiveTheme::Spring => (140, 204, 120),
        _ => (110, 180, 90),
    };
    c.draw_ellipse_center(w * 0.5, h + 30.0, w * 0.9, 50.0, Some(&Brush::Solid(rgb(ground))), None);
    let crown = match theme {
        ActiveTheme::Winter | ActiveTheme::NewYear => (226, 236, 246),
        ActiveTheme::Autumn | ActiveTheme::Halloween => (222, 128, 60),
        ActiveTheme::Spring => (246, 186, 206),
        _ => (80, 160, 90),
    };
    c.draw_rect(RectF::new(34.0, h - 40.0, 6.0, 24.0), Some(&Brush::Solid(Color::from_rgba8(120, 84, 60, 255))), None);
    c.draw_ellipse_center(37.0, h - 46.0, 18.0, 16.0, Some(&Brush::Solid(rgb(crown))), None);
    let (n, speed, col) = match fall {
        Fall::Snow => (28, 16.0, Color::from_rgba8(255, 255, 255, 235)),
        Fall::Rain => (30, 110.0, Color::from_rgba8(190, 210, 240, 220)),
        Fall::Leaves => (10, 18.0, Color::from_rgba8(230, 130, 60, 240)),
        Fall::Petals => (12, 14.0, Color::from_rgba8(255, 190, 210, 240)),
        Fall::None => (0, 0.0, Color::WHITE),
    };
    for i in 0..n {
        let fi = i as f32;
        let y = (fi * 29.0 + t * speed * (1.0 + (i % 3) as f32 * 0.3)) % (h + 10.0) - 5.0;
        let x = (fi * 53.0) % w + (t * 1.3 + fi).sin() * 4.0;
        if fall == Fall::Rain {
            c.draw_line(x, y, x - 2.0, y + 6.0, Pen::round(col, 1.2));
        } else {
            c.draw_ellipse_center(x, y, 1.8, 1.8, Some(&Brush::Solid(col)), None);
        }
    }
    // Glass shine.
    c.draw_line(w * 0.15, h * 0.9, w * 0.55, h * 0.1, Pen::round(Color::from_rgba8(255, 255, 255, 40), 6.0));
}

/// Per frame from `tick_pets`. `show` = indoors and the pet is on screen. Never blocks: the
/// backdrop is drawn once per change, the small window only while weather falls (~10 fps).
pub fn tick_scene(cfg: &Config, store: &MemoryStore, show: bool, theme: ActiveTheme, weather: Option<&str>) {
    SCENE.with(|cell| {
        let mut slot = cell.borrow_mut();
        if !show && slot.as_ref().is_none_or(|s| s.vis <= 0.0) {
            if let Some(s) = slot.as_mut() {
                s.strip.hide();
                s.mini.hide();
            }
            return;
        }
        let s = slot.get_or_insert_with(|| Scene {
            strip: LayeredWindow::new("DesktopCatHouse", false, true, true),
            mini: LayeredWindow::new("DesktopCatHouseWindow", false, true, true),
            base: None,
            base_key: String::new(),
            house: load(cfg, store, 1),
            rev: cfg.get_i64("game.house_rev", 0),
            vis: 0.0,
            last: Instant::now(),
            last_mini: None,
            last_z: None,
        });
        let dt = s.last.elapsed().as_secs_f32().min(0.1);
        s.last = Instant::now();
        let rev = cfg.get_i64("game.house_rev", 0);
        if rev != s.rev {
            s.rev = rev;
            s.house = load(cfg, store, 1);
        }
        let target = if show { 1.0 } else { 0.0 };
        let moving = s.vis != target;
        s.vis = if cfg.get_bool("ui.reduced_motion", false) {
            target
        } else if show {
            (s.vis + dt / 0.6).min(1.0)
        } else {
            (s.vis - dt / 0.6).max(0.0)
        };
        if s.vis <= 0.0 {
            s.strip.hide();
            s.mini.hide();
            return;
        }

        let mon = primary_monitor();
        let (wx, wbottom, ww) = (mon.work.0, mon.work.1 + mon.work.3, mon.work.2.max(200));
        let night = is_night();
        let key = format!("{:?}{wx},{wbottom},{ww}{night}", s.house);
        let mut fresh = false;
        if s.base.is_none() || key != s.base_key {
            s.base = Pixmap::new(ww as u32, STRIP_H as u32).map(|mut pm| {
                draw_backdrop(&mut Canvas::new(&mut pm), ww as f32, &s.house, night);
                pm
            });
            s.base_key = key;
            s.last_mini = None;
            fresh = true;
        }
        let ease = 1.0 - (1.0 - s.vis).powi(3);
        let y = wbottom - STRIP_H + ((1.0 - ease) * STRIP_H as f32 * 0.5) as i32;
        let alpha = ease;
        let fall = fall_for(theme, weather);
        let (fx, fy, fw, fh) = window_frame(ww as f32);
        let (mw, mh) = ((fw - 2.0 * GLASS_INSET) as i32, (fh - 2.0 * GLASS_INSET) as i32);
        let still = cfg.get_bool("ui.reduced_motion", false);
        let mini_due = s.last_mini.is_none_or(|t| t.elapsed().as_millis() > if fall == Fall::None || still { 20_000 } else { 100 });
        let Some(base) = s.base.as_ref() else { return };
        if moving || fresh || !s.strip.is_visible() {
            s.strip.show();
            s.strip.present(base, wx, y, alpha);
            s.last_z = None;
        }
        if moving || mini_due || !s.mini.is_visible() {
            if let Some(mut pm) = Pixmap::new(mw as u32, mh as u32) {
                // Reduced motion: a still picture of the weather (refreshed slowly), no falling flakes.
                let t = if still { 3.0 } else { (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()) % 10_000.0) as f32 };
                let mut c = Canvas::new(&mut pm);
                draw_outside(&mut c, mw as f32, mh as f32, theme, fall, night, t);
                s.mini.show();
                s.mini.present(&pm, wx + (fx + GLASS_INSET) as i32, y + (fy + GLASS_INSET) as i32, alpha);
            }
            s.last_mini = Some(Instant::now());
        }
        // Keep both at the bottom of the Z-order (mini above strip) so pet/bed/furniture stand in front.
        if s.last_z.is_none_or(|t| t.elapsed().as_secs() >= 1) {
            s.last_z = Some(Instant::now());
            // ponytail: place_below(1) == SetWindowPos(HWND_BOTTOM); like a desktop widget, apps cover the room.
            s.mini.place_below(1);
            s.strip.place_below(1);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Story pieces arrive once in the one room, whichever profile earned them, and a sandbox
    /// switch never clamps them out.
    #[test]
    fn story_pieces_arrive_once_across_profiles() {
        let store = crate::game::test_store("house_pieces");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        let count = || load(&cfg, &store, 1).furniture.iter().filter(|f| f.kind == "posttuer").count();
        crate::story::Story::new(&store, "main").set("item:posttuer", "furniture");
        arrive_story_pieces(&cfg, &store);
        arrive_story_pieces(&cfg, &store);
        assert_eq!(count(), 1);
        crate::story::Story::new(&store, "sandbox").set("item:posttuer", "furniture");
        cfg.set_str("game.mode", "sandbox");
        arrive_story_pieces(&cfg, &store);
        assert_eq!(count(), 1, "the sandbox reaching H12 adds no second door");
        assert!(owned(&cfg, &store, 1).iter().any(|(k, _)| k == "posttuer"));
        assert!(desktop_room(&cfg, &store).iter().any(|f| f.kind == "posttuer"), "not clamped out in sandbox");
    }

    #[test]
    fn house_json_roundtrip_and_legacy_migration() {
        let h = House {
            wallpaper: "dots".into(),
            floor: "tiles".into(),
            lamp: false,
            furniture: vec![Placed { kind: "home:plant".into(), pos: Some((10, 20)) }, Placed { kind: "lamp".into(), pos: None }],
            legacy_seen: "lamp".into(),
        };
        let v = h.to_json();
        assert_eq!(House::from_json(&v), h);
        // Stored houses win; the legacy room is only read before the migration.
        assert_eq!(resolve(1, &v, "toy_box:1:2"), h);
        let old = resolve(1, &json!({}), "plant:10:20, lamp");
        assert_eq!(old.furniture, vec![Placed { kind: "plant".into(), pos: Some((10, 20)) }, Placed { kind: "lamp".into(), pos: None }]);
        assert_eq!((old.wallpaper.as_str(), old.floor.as_str(), old.lamp), ("stripes", "planks", true));
        // Other pets never inherit Kylie's room; an emptied house stays empty.
        assert!(resolve(2, &json!({}), "plant").furniture.is_empty());
        let mut empty = old.clone();
        empty.furniture.clear();
        assert!(resolve(1, &empty.to_json(), "plant").furniture.is_empty());
    }

    #[test]
    fn load_migrates_once_and_keeps_room_items() {
        let store = crate::game::test_store("house");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        cfg.set_str("room.items", "plant:10:20,toy_box");
        assert_eq!(load(&cfg, &store, 1).furniture.len(), 2);
        update(&cfg, &store, 1, |h| h.furniture.retain(|f| f.kind != "plant"));
        assert_eq!(load(&cfg, &store, 1).furniture, vec![Placed { kind: "toy_box".into(), pos: None }]);
        assert_eq!(cfg.get_str("room.items", ""), "plant:10:20,toy_box", "kept for downgrades");
        assert_eq!(owned(&cfg, &store, 1), vec![("plant".into(), 1), ("toy_box".into(), 1)]);
        // A later treat-shop buy is placed once; putting it away sticks.
        cfg.set_str("room.items", "plant:10:20,toy_box,lamp");
        assert_eq!(load(&cfg, &store, 1).placed("lamp"), 1);
        update(&cfg, &store, 1, |h| h.furniture.retain(|f| f.kind != "lamp"));
        assert_eq!(load(&cfg, &store, 1).placed("lamp"), 0);
    }

    #[test]
    fn clamp_drops_unowned_pieces() {
        let mut h = House::from_json(&json!({"furniture": [{"kind": "home:rug"}, {"kind": "home:rug"}, {"kind": "plant"}]}));
        h.clamp_to(&[("home:rug".into(), 1)]);
        assert_eq!(h.furniture, vec![Placed { kind: "home:rug".into(), pos: None }]);
    }

    #[test]
    fn chat_intent_is_strict() {
        for m in ["geh rein", "Geh rein!", "rein ins Haus", "ab ins Haus", "go inside", "Kylie, komm rein", "get inside please", "geh nach drinnen"] {
            assert_eq!(parse_chat_intent(m), Some(true), "{m}");
        }
        for m in ["geh raus", "raus", "Raus!", "go outside", "geh nach draußen", "nach draußen", "go out", "lauf raus"] {
            assert_eq!(parse_chat_intent(m), Some(false), "{m}");
        }
        for m in [
            "ich geh raus", "ich gehe gleich raus", "wie komme ich hier raus?", "geh nicht raus", "I want to go outside",
            "es ist schön draußen", "was ist draußen", "Verein", "rein", "draußen", "heute war ich lange draußen spazieren mit dem Hund",
            "erzähl mir eine Geschichte über ein Haus", "go inside and outside", "geh rein?", "voraus", "herein",
            "die Sonne kommt raus", "der Hund geht raus",
        ] {
            assert_eq!(parse_chat_intent(m), None, "{m}");
        }
    }

    #[test]
    fn fall_follows_weather_then_season() {
        assert_eq!(fall_for(ActiveTheme::Winter, Some("Light rain")), Fall::Rain);
        assert_eq!(fall_for(ActiveTheme::Summer, Some("Schneefall")), Fall::Snow);
        assert_eq!(fall_for(ActiveTheme::Winter, None), Fall::Snow);
        assert_eq!(fall_for(ActiveTheme::Summer, Some("Sunny")), Fall::None);
    }

    /// Story furniture arrives in Kylie's room; Porto's switch and the daily print survive a reload.
    #[test]
    fn story_pieces_arrive_and_keep_state() {
        let store = crate::game::test_store("house_story_pieces");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        let st = crate::story::Story::new(&store, crate::story::profile(&cfg));
        for id in ["porto", "presse", "handtuch"] {
            st.reward(id, "furniture");
        }
        let owned = owned(&cfg, &store, 1);
        assert!(["porto", "presse", "handtuch"].iter().all(|k| owned.iter().any(|(o, _)| o == k)));
        arrive_story_pieces(&cfg, &store);
        arrive_story_pieces(&cfg, &store);
        let room = desktop_room(&cfg, &store);
        assert_eq!(room.iter().filter(|p| p.kind == "porto").count(), 1, "arrives once");
        assert!(room.iter().all(|p| p.kind != "handtuch"), "the towel is the player's own placing");
        assert!(!porto_barks(&cfg, &store));
        assert!(use_piece(&cfg, &store, "porto").is_some());
        assert!(porto_barks(&cfg, &store), "switch kept in the save");
        use_piece(&cfg, &store, "presse");
        use_piece(&cfg, &store, "presse");
        let prints = crate::story::Story::new(&store, "main").keys_with_prefix("item:druck_");
        assert_eq!(prints.len(), 1, "one print per day: {prints:?}");
        assert_eq!(prints[0].1, "album");
        assert!(use_piece(&cfg, &store, "plant").is_none());
    }
}
