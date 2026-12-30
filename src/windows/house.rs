//! Pet houses (WP7): wallpaper, floor, lamp and placed furniture per pet (pets.house JSON),
//! the cozy indoor backdrop along the bottom of the primary work area, and the
//! "geh rein / geh raus" chat intent. Indoors = cfg "game.indoors".
//!
//! Furniture stays the separate draggable `Furniture` windows; the backdrop sits at the very
//! bottom of the Z-order so pet, bed and furniture always stand in front of it.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::Instant;

use chrono::{Datelike, Timelike};
use serde_json::{json, Value};
use tiny_skia::{Color, Pixmap};

use crate::config::Config;
use crate::dialogs::bi;
use crate::game::shop;
use crate::story::Story;
use crate::gfx::layered_window::{primary_monitor, LayeredWindow};
use crate::gfx::{Brush, Canvas, Pen, RectF};
use crate::memory_store::MemoryStore;
use crate::season_world::ActiveTheme;
use crate::windows::furniture::{self, Furniture};
use crate::windows::furniture_art::Art;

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

/// The rooms of a house (8.0). The first one is the room every older save already has.
pub const ROOMS: [(&str, &str, &str); 5] = [
    ("living", "🛋 Wohnzimmer", "🛋 Living room"),
    ("bedroom", "🌙 Schlafzimmer", "🌙 Bedroom"),
    ("kitchen", "🍳 Küche", "🍳 Kitchen"),
    ("loft", "🪜 Obere Etage", "🪜 Upstairs"),
    ("balcony", "🌿 Balkon", "🌿 Balcony"),
];
pub const BALCONY: usize = 4;

fn room_index(id: &str) -> usize {
    ROOMS.iter().position(|r| r.0 == id).unwrap_or(0)
}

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
    pub transform: furniture::Transform,
    /// Screen position of the furniture window; None = default spot on the floor.
    pub pos: Option<(i32, i32)>,
    /// Index into ROOMS.
    pub room: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    pub wallpaper: String,
    pub floor: String,
    pub lamp: bool,
    pub light: u8,
    /// 0 = open floor, 1 = fireplace, 2 = guest bench.
    pub nook: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct House {
    /// One per room, in the order of ROOMS.
    pub styles: Vec<Style>,
    /// The room she is in.
    pub room: usize,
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
                            (Some(x), Some(y)) => Some((x.clamp(-1_000_000, 1_000_000) as i32, y.clamp(-1_000_000, 1_000_000) as i32)),
                            _ => None,
                        };
                        Some(Placed { transform: furniture::Transform::new(f["degrees"].as_i64().unwrap_or(0), f["percent"].as_i64().unwrap_or(100)), kind, pos, room: room_index(f["room"].as_str().unwrap_or("")) })
                    })
                    .collect()
            })
            .unwrap_or_default();
        // The living room stays at the top level, where 7.x reads and writes it.
        let looks = [("stripes", "planks"), ("stars", "carpet"), ("gingham", "tiles"), ("plain", "planks"), ("plain", "planks")];
        let styles = ROOMS
            .iter()
            .zip(looks)
            .enumerate()
            .map(|(i, (r, (wall, floor)))| {
                let v = if i == 0 { v } else { &v["rooms"][r.0] };
                let s = |k: &str, d: &str| v[k].as_str().unwrap_or(d).to_string();
                Style { light: v["light"].as_u64().unwrap_or(60).min(100) as u8, nook: v["nook"].as_u64().unwrap_or(0).min(2) as u8, wallpaper: s("wallpaper", wall), floor: s("floor", floor), lamp: v["lamp"].as_bool().unwrap_or(true) }
            })
            .collect();
        House { styles, room: room_index(&s("room", "")), furniture, legacy_seen: s("legacy_seen", "") }
    }

    pub fn to_json(&self) -> Value {
        let furniture: Vec<Value> = self
            .furniture
            .iter()
            .map(|f| {
                let mut v = json!({"kind": f.kind, "degrees": f.transform.degrees, "percent": f.transform.percent});
                if let Some((x, y)) = f.pos {
                    (v["x"], v["y"]) = (x.into(), y.into());
                }
                if f.room > 0 {
                    v["room"] = ROOMS[f.room].0.into();
                }
                v
            })
            .collect();
        let style = |s: &Style| json!({"wallpaper": s.wallpaper, "floor": s.floor, "lamp": s.lamp, "light": s.light, "nook": s.nook});
        let mut v = style(&self.styles[0]);
        v["rooms"] = ROOMS.iter().zip(&self.styles).skip(1).map(|(r, s)| (r.0.to_string(), style(s))).collect::<serde_json::Map<_, _>>().into();
        v["room"] = ROOMS[self.room].0.into();
        v["furniture"] = furniture.into();
        v["legacy_seen"] = self.legacy_seen.as_str().into();
        // "migrated" marks that Kylie's legacy room.items were taken over (once, even if she later clears her house).
        v["migrated"] = true.into();
        v
    }

    pub fn style(&self) -> &Style {
        &self.styles[self.room]
    }

    pub fn style_mut(&mut self) -> &mut Style {
        &mut self.styles[self.room]
    }

    /// The furniture of the room she is in.
    pub fn here(&self) -> impl Iterator<Item = &Placed> {
        self.furniture.iter().filter(|f| f.room == self.room)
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
                self.furniture.push(Placed { transform: Default::default(), kind: kind.clone(), pos: None, room: self.room });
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
    if pet_id == 1 && stored.get("migrated").is_none() && stored.get("furniture").is_none() {
        h.furniture = furniture::parse_items(legacy_room).into_iter().map(|(kind, pos)| Placed { transform: Default::default(), kind, pos, room: 0 }).collect();
        h.legacy_seen = legacy_room.to_string();
    }
    h
}

fn legacy_items(cfg: &Config) -> String {
    if crate::story::profile(cfg) == "main" { cfg.get_str("room.items", "") } else { String::new() }
}

// Every change reads the active room under the same lock as its eventual write.
// A stale desktop window must never mutate the room the player just switched to.
fn read_house(t: &Story, cfg: &Config, pet_id: i64) -> rusqlite::Result<(House, bool)> {
    let stored = t.q(|db| {
        if crate::memory_store::active_profile(db)? != t.profile {
            return Err(rusqlite::Error::InvalidQuery);
        }
        db.query_row("SELECT house FROM pets WHERE id=?1", [pet_id], |r| r.get::<_, String>(0))
    })?;
    let v: Value = serde_json::from_str(&stored).map_err(|_| rusqlite::Error::InvalidQuery)?;
    let legacy = legacy_items(cfg);
    let mut h = resolve(pet_id, &v, &legacy);
    let migrate = pet_id == 1 && (h.sync_legacy(&legacy) || v.get("migrated").is_none());
    Ok((h, migrate))
}

fn write(t: &Story, pet_id: i64, h: &House) -> rusqlite::Result<()> {
    let n = t.q(|db| db.execute("UPDATE pets SET house=?2 WHERE id=?1", rusqlite::params![pet_id, h.to_json().to_string()]))?;
    if n == 1 { Ok(()) } else { Err(rusqlite::Error::QueryReturnedNoRows) }
}

pub fn load(cfg: &Config, store: &MemoryStore, pet_id: i64) -> House {
    Story::new(store, crate::story::profile(cfg)).tx(|t| {
        let (h, migrate) = read_house(t, cfg, pet_id)?;
        if migrate { write(t, pet_id, &h)?; }
        Ok(h)
    }).unwrap_or_else(|| House::from_json(&json!({})))
}

fn refresh(cfg: &Config) {
    cfg.set_i64("game.house_rev", cfg.get_i64("game.house_rev", 0) + 1);
    cfg.save();
}

/// Save the room, claims and any dependent story events together. Never refresh a failed edit.
fn edit(cfg: &Config, store: &MemoryStore, pet_id: i64, placed: bool, f: impl FnOnce(&Story, &mut House) -> bool) -> bool {
    let saved = Story::new(store, crate::story::profile(cfg)).tx(|t| {
        let (mut h, _) = read_house(t, cfg, pet_id)?;
        if !f(t, &mut h) {
            return Ok(false);
        }
        write(t, pet_id, &h)?;
        if placed && pet_id == 1 {
            t.event("furniture_placed");
        }
        Ok(true)
    }) == Some(true);
    if saved { refresh(cfg); }
    saved
}

pub fn update(cfg: &Config, store: &MemoryStore, pet_id: i64, f: impl FnOnce(&mut House)) -> bool {
    edit(cfg, store, pet_id, false, |_, h| { f(h); true })
}

/// Only accept edits based on the exact room the user saw. A desktop drag, purchase
/// or story delivery while editing must never disappear under an old draft.
pub fn apply_design(cfg: &Config, store: &MemoryStore, pet_id: i64, base: &House, draft: &House) -> bool {
    edit(cfg, store, pet_id, false, |t, h| {
        let Ok(items) = inventory(t, cfg, pet_id) else { return false };
        h.clamp_to(&items.into_iter().collect::<Vec<_>>());
        if h != base || h.room != draft.room || h.furniture.len() != draft.furniture.len() {
            return false;
        }
        for (old, new) in h.furniture.iter_mut().zip(&draft.furniture) {
            if old.kind != new.kind || old.room != new.room { return false; }
            if old.room == draft.room {
                old.pos = new.pos;
                old.transform = new.transform;
            }
        }
        *h.style_mut() = draft.style().clone();
        true
    })
}

/// Walks into another room of the house.
pub fn enter(cfg: &Config, store: &MemoryStore, pet_id: i64, room: usize) -> bool {
    room < ROOMS.len() && update(cfg, store, pet_id, |h| h.room = room)
}

pub const STORY_PIECES: [(&str, &str, &str); 12] = [
    ("handtuch", "🧺 Gefaltetes Handtuch", "🧺 Folded towel"),
    ("posttuer", "🚪 Gelbe Posttür", "🚪 Yellow post door"),
    ("porto", "🐕 Porto, der Spielzeughund", "🐕 Porto, the toy dog"),
    ("presse", "📰 Druckerpresse", "📰 Printing press"),
    ("fruehstueckstisch", "☕ Frühstückstisch", "☕ Breakfast table"),
    ("lieferkorb", "🧺 Lieferkorb", "🧺 Delivery basket"),
    ("leuchtende_fensterbank", "🌟 Leuchtende Fensterbank", "🌟 Glowing windowsill"),
    ("t02_taktgeber", "🎵 Lunas Taktgeber", "🎵 Luna’s metronome"),
    ("t02_blumentopf", "🌼 Lunas Blumentopf", "🌼 Luna’s flower pot"),
    ("t09_nachrichtenschal", "💌 Pips Nachrichtenschal", "💌 Pip’s message scarf"),
    ("t09_neunte_naht", "🧣 Pips neunte Naht", "🧣 Pip’s ninth seam"),
    ("g20_matte", "✉ Postmatte", "✉ Post office doormat"),
];

/// Decoration rewards: owned and placeable under Home, but never placed on their own (they
/// do not "arrive"). Only the upturned pot and the concert pots react to a click.
pub const STORY_DECOR: [(&str, &str, &str); 12] = [
    ("t01_decke", "🟫 Kylies Decke", "🟫 Kylie’s blanket"),
    ("t01_deckenburg", "🟫 Deckenburg", "🟫 Blanket fort"),
    ("t04_helferhuetchen", "🔶 Hütchen für den Helferparcours", "🔶 Cones for the helpers’ course"),
    ("t04_picknickdecke", "🧺 Picknickdecke", "🧺 Picnic blanket"),
    ("t10_topf", "🪴 Umgedrehter Topf", "🪴 Upturned pot"),
    ("t12_toepfe", "🥁 Zwei Konzerttöpfe", "🥁 Two concert pots"),
    ("t13_fahrkartentasche", "🎫 Fahrkartentasche", "🎫 Ticket pocket"),
    ("t13_haltestellenschild", "🚏 Haltestellenschild", "🚏 Stop sign"),
    ("g05_vase", "🏺 Tasse zwölf als Vase", "🏺 Cup twelve as a vase"),
    ("g06_teppich", "🟫 Gestickter Teppich", "🟫 Embroidered rug"),
    ("g11_korb", "🧺 Korb mit Sitzpolster", "🧺 Basket with seat cushion"),
    ("g19_tuerschild", "🚪 Signiertes Türschild", "🚪 Signed door sign"),
];

fn pieces() -> impl Iterator<Item = &'static (&'static str, &'static str, &'static str)> {
    STORY_PIECES.iter().chain(&STORY_DECOR).chain(&super::furniture_art::VILLAGE_PIECES)
}

fn story_piece(kind: &str) -> bool {
    pieces().any(|p| p.0 == kind)
}

fn interactive(kind: &str) -> bool {
    story_piece(kind) || matches!(kind, "lamp" | "home:lamp" | "plant" | "home:plant" | "toy_box")
}

fn owns_piece(t: &Story, kind: &str) -> bool {
    t.get(&format!("item:{kind}")).is_some()
}

/// Furniture a pet may place. Shop purchases keep their quantity. Story pieces are unique.
fn inventory(t: &Story, cfg: &Config, pet_id: i64) -> rusqlite::Result<BTreeMap<String, i64>> {
    let mut m = BTreeMap::new();
    t.q(|db| {
        let mut stmt = db.prepare("SELECT item, qty FROM inventory WHERE owner IN (?1, 'shared') AND qty > 0")?;
        let mut rows = stmt.query([pet_id.to_string()])?;
        while let Some(row) = rows.next()? {
            let item: String = row.get(0)?;
            if shop::item(&item).is_some_and(|i| i.kind == shop::Kind::Furniture) {
                *m.entry(item).or_default() += row.get::<_, i64>(1)?;
            }
        }
        Ok(())
    })?;
    if pet_id == 1 {
        for (kind, _) in furniture::parse_items(&legacy_items(cfg)) {
            if !story_piece(&kind) {
                *m.entry(kind).or_default() += 1;
            }
        }
        for (id, ..) in pieces() {
            if owns_piece(t, id) { m.insert(id.to_string(), 1); }
        }
    }
    Ok(m)
}

pub fn owned(cfg: &Config, store: &MemoryStore, pet_id: i64) -> Vec<(String, i64)> {
    view(cfg, store, pet_id).map(|v| v.owned).unwrap_or_default()
}

/// One consistent snapshot per Home frame, including all switch positions.
/// Don't open another database connection for every piece in the preview.
#[derive(Clone)]
pub struct RoomView {
    pub room: House,
    /// Local guest's species, name and current shared activity.
    pub guest: Option<(String, String, Option<String>)>,
    pub owned: Vec<(String, i64)>,
    pub switches: std::collections::BTreeSet<String>,
    pub letter: bool,
    pub motifs: Vec<String>,
    pub selected_motif: Option<String>,
}

pub fn view(cfg: &Config, store: &MemoryStore, pet_id: i64) -> Option<RoomView> {
    let guest = if pet_id == 1 {
        crate::game::goals::visitor(store, chrono::Local::now().timestamp() as f64).and_then(|(id, until)| {
            let p = crate::game::pet(store, id)?;
            let activity = crate::game::goals::shared_activity(store, until).map(|a| format!("visit:{}", a.0));
            Some((p.species, p.name, activity))
        })
    } else { None };
    Story::new(store, crate::story::profile(cfg)).tx(|t| {
        let (mut room, migrate) = read_house(t, cfg, pet_id)?;
        if migrate { write(t, pet_id, &room)?; }
        let owned: Vec<_> = inventory(t, cfg, pet_id)?.into_iter().collect();
        room.clamp_to(&owned);
        let switches = room.furniture.iter()
            .filter(|f| pet_id == 1 && interactive(&f.kind) && t.num(&switch_key(&f.kind)) == 1)
            .map(|f| f.kind.clone()).collect();
        let letter = room.placed("porto") > 0 && t.get("sf18_ende").as_deref() == Some("behalten");
        let motifs = if room.placed("presse") > 0 { motifs(t) } else { Vec::new() };
        let selected_motif = t.get("presse:motif").filter(|m| motifs.contains(m));
        Ok(RoomView { room, guest, owned, switches, letter, motifs, selected_motif })
    })
}

/// H02 can also use an already placed towel. A fresh event acknowledges this action,
/// without moving it or creating another copy.
pub fn place_intro_towel(cfg: &Config, store: &MemoryStore) -> bool {
    set_placed(cfg, store, 1, "handtuch", true)
}

pub fn set_placed(cfg: &Config, store: &MemoryStore, pet_id: i64, kind: &str, place: bool) -> bool {
    edit(cfg, store, pet_id, place, |t, h| {
        let Some(n) = inventory(t, cfg, pet_id).ok().and_then(|m| m.get(kind).copied()) else { return false };
        if place {
            let room = h.room;
            if h.placed(kind) >= n {
                // All of them stand somewhere: fetch one from another room.
                match h.furniture.iter_mut().find(|f| f.kind == kind && f.room != room) {
                    Some(f) => (f.room, f.pos) = (room, None),
                    None => return kind == "handtuch",
                }
            } else {
                h.furniture.push(Placed { transform: Default::default(), kind: kind.into(), pos: None, room });
            }
        } else if let Some(i) = h.furniture.iter().rposition(|f| f.kind == kind && f.room == h.room).or_else(|| h.furniture.iter().rposition(|f| f.kind == kind)) {
            h.furniture.remove(i);
        } else {
            return false;
        }
        if story_piece(kind) {
            // Also covers manual placement before the next delivery tick.
            t.claim(&format!("placed:{kind}"));
        }
        if pet_id == 1 && matches!(kind, "handtuch" | "home:bed") && t.done("H12") {
            let stored = format!("g20:stored:{kind}");
            if !place {
                t.set(&stored, "1");
            } else if t.get(&stored).is_some() {
                t.set("g20_bereit", "1");
                t.del(&stored);
            }
        }
        true
    })
}

/// The towel is placed by the player. Other earned pieces arrive exactly once per profile.
/// Delivery doesn't count as a player action.
pub fn arrive_story_pieces(cfg: &Config, store: &MemoryStore) {
    edit(cfg, store, 1, false, |t, h| {
        let mut changed = false;
        for (id, ..) in STORY_PIECES {
            if id == "handtuch" || !owns_piece(t, id) || t.get(&format!("claim:placed:{id}")).is_some() {
                continue;
            }
            if t.claim(&format!("placed:{id}")) && h.placed(id) == 0 {
                h.furniture.push(Placed { transform: Default::default(), kind: id.to_string(), pos: None, room: h.room });
                changed = true;
            }
        }
        changed
    });
}

fn switch_key(kind: &str) -> String {
    if kind == "porto" { "porto:bark".into() } else { format!("house:on:{kind}") }
}

pub fn piece_on(cfg: &Config, store: &MemoryStore, kind: &str) -> bool {
    interactive(kind) && Story::new(store, crate::story::profile(cfg)).num(&switch_key(kind)) == 1
}

pub fn porto_barks(cfg: &Config, store: &MemoryStore) -> bool {
    piece_on(cfg, store, "porto")
}

pub fn porto_keeps_letter(cfg: &Config, store: &MemoryStore) -> bool {
    Story::new(store, crate::story::profile(cfg)).get("sf18_ende").as_deref() == Some("behalten")
}

fn motifs(t: &Story) -> Vec<String> {
    // Keep old stamp IDs intact. A scene has its own namespace (e.g. S1 vs scene:S1).
    // Only the public book ID is saved, never a screenshot, dialogue or player text.
    let mut ids: Vec<_> = t.keys_with_prefix("stamp:").into_iter().map(|(k, _)| k[6..].to_string()).collect();
    let mut completed: std::collections::BTreeSet<_> = t.keys_with_prefix("scene:").into_iter()
        .filter(|(_, v)| v == "done").map(|(k, _)| k[6..].to_string()).collect();
    // A repeatable day scene is still printable while its next occurrence is in progress.
    completed.extend(t.keys_with_prefix("dayplayed:").into_iter().map(|(k, _)| k[10..].to_string()));
    ids.extend(crate::story::book().scenes.iter().filter(|s| completed.contains(&s.id)).map(|s| format!("scene:{}", s.id)));
    ids
}

pub fn press_scene(motif: &str) -> Option<&'static crate::story::Scene> {
    crate::story::book().scene(motif.strip_prefix("scene:")?)
}

pub fn press_motifs(cfg: &Config, store: &MemoryStore) -> Vec<String> {
    motifs(&Story::new(store, crate::story::profile(cfg)))
}

fn use_press(t: &Story) -> rusqlite::Result<(String, &'static str)> {
    let now = chrono::Local::now();
    let today = now.format("%Y-%m-%d");
    if !t.keys_with_prefix(&format!("item:druck_{today}_")).is_empty() {
        return Ok((bi("Die Presse ruht bis morgen. Der heutige Druck liegt im Album.", "The press rests until tomorrow. Today’s print is in the album.").into(), ""));
    }
    let choices = motifs(t);
    // The automatic daily pick still uses the original pool of collected stamps.
    let stamps = &choices[..choices.partition_point(|m| !m.starts_with("scene:"))];
    let day = chrono::Datelike::ordinal(&now) as usize;
    let motif = t.get("presse:motif")
        .filter(|m| choices.contains(m))
        .or_else(|| stamps.get(day % stamps.len().max(1)).cloned())
        .unwrap_or_else(|| "kylie".into());
    if !t.reward(&format!("druck_{today}_{motif}"), "album") {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok((bi("Ratsch-klack! Ein frischer Druck liegt im Album.", "Clack-clunk! A fresh print is in the album.").into(), "chime"))
}

/// Both the keyboard buttons and the desktop click change the same saved object.
pub fn use_piece(cfg: &Config, store: &MemoryStore, kind: &str) -> Option<String> {
    if !interactive(kind) { return None; }
    let result = Story::new(store, crate::story::profile(cfg)).tx(|t| {
        if !inventory(t, cfg, 1)?.contains_key(kind) || read_house(t, cfg, 1)?.0.placed(kind) == 0 { return Ok(None); }
        if kind == "presse" { return use_press(t).map(Some); }
        let key = switch_key(kind);
        let on = t.num(&key) == 0;
        let mut line = match (kind, on) {
            ("lamp" | "home:lamp", true) => bi("Die Leselampe strahlt. Kylie jagt den Lichtfleck.", "The reading light glows. Kylie chases the spot of light."),
            ("lamp" | "home:lamp", false) => bi("Klick. Kylie blinzelt im Dämmerlicht.", "Click. Kylie blinks in the twilight."),
            ("plant" | "home:plant", true) => bi("Ein Schluck Wasser. Zwischen den Blättern blüht es!", "A sip of water. A blossom peeks out between the leaves!"),
            ("plant" | "home:plant", false) => bi("Die Blüte schließt sich für die Nacht.", "The flower closes for the night."),
            ("toy_box", true) => bi("Kylie angelt den Ball aus der Kiste.", "Kylie fishes the ball out of the box."),
            ("toy_box", false) => bi("Der Ball ist wieder verstaut.", "The ball is tucked away again."),
            ("porto", true) => bi("Porto: Wuff! (Bellen an)", "Porto: Woof! (bark on)"),
            ("porto", false) => bi("Porto ist jetzt still. (Bellen aus)", "Porto is quiet now. (Bark off)"),
            ("fruehstueckstisch", true) => bi("Ein zweites Gedeck. Der Platz neben mir ist noch frei!", "A second place setting. The seat beside me is free!"),
            ("fruehstueckstisch", false) => bi("Kylie sammelt die letzten Krümel vom Tisch.", "Kylie gathers the last crumbs from the table."),
            ("lieferkorb", true) => bi("Ein Brief aus den Gassen! „Danke für das Frühstück vor meiner Tür.“", "A letter from the lanes! “Thank you for breakfast at my door.”"),
            ("lieferkorb", false) => bi("Kylie legt ihre Antwort in den Korb. „Nächstes Mal mit Marmelade!“", "Kylie puts her reply in the basket. “Jam next time!”"),
            ("leuchtende_fensterbank", true) => bi("Im Fenster gegenüber leuchtet ein Stern zurück.", "A star shines back from the window across the way."),
            ("leuchtende_fensterbank", false) => bi("Das Licht geht aus. Ein leiser Gruß zur guten Nacht.", "The light goes out. A quiet goodnight."),
            ("t02_taktgeber", true) => bi("Eins, zwei, drei … Lunas Absatz klopft den Takt.", "One, two, three … Luna’s heel taps out the beat."),
            ("t02_taktgeber", false) => bi("Die letzte Note fehlt. Luna hebt sie für morgen auf.", "One last note is missing. Luna’s saving it for tomorrow."),
            ("t02_blumentopf", true) => bi("Ein Schluck Wasser für Lunas Gänseblümchen. Es öffnet die Blüte!", "A sip of water for Luna’s daisy. Its petals open!"),
            ("t02_blumentopf", false) => bi("Die Blüte klappt zu. Der Schuh hält ihre Wurzeln warm.", "The petals close. The shoe keeps its roots warm."),
            ("t09_nachrichtenschal", true) => bi("Acht Zettel am Schal. Auf dem ersten steht „Ich übernehme die Nacht.“", "Eight notes on the scarf. The first reads “I’ll take the night shift.”"),
            ("t09_nachrichtenschal", false) => bi("Pip steckt die Zettel wieder unter den Saum.", "Pip tucks the notes back under the hem."),
            ("t09_neunte_naht", true) => bi("Hinter der achten Naht leuchtet ein goldener Faden. Hier ist Platz für den nächsten Gast.", "A golden thread shines past the eighth seam. Room for the next guest."),
            ("t09_neunte_naht", false) => bi("Pip faltet das freie Schalende über die Bank.", "Pip folds the loose scarf end over the bench."),
            ("t10_topf", _) => bi("Unter dem Topf öffnet sich eine neue Blüte.", "A new flower opens under the pot."),
            ("t12_toepfe", true) => bi("Klong, klong, pling! Die zwei Töpfe klopfen Paos Takt.", "Clong, clong, ping! The two pots tap out Pao’s beat."),
            ("t12_toepfe", false) => bi("Ganz leise hüpfen die Deckel im gleichen Muster weiter.", "Without a sound, the lids keep hopping in the same pattern."),
            ("g20_matte", _) => bi("Unter der Matte steht „Wir ziehen mit.“", "Under the mat it says “We’re moving with you.”"),
            _ => return Ok(None),
        }.to_string();
        t.set(&key, if on { "1" } else { "0" });
        if kind == "porto" && t.get("sf18_ende").as_deref() == Some("behalten") && t.inc("porto:taps") % 3 == 0 {
            line.push_str(bi(" Eine Ecke Papier schaut aus seinem Maul.", " A corner of paper peeks out of his mouth."));
        }
        if matches!(kind, "fruehstueckstisch" | "lieferkorb" | "leuchtende_fensterbank") {
            line.push_str(match t.get("h01_geste").as_deref() {
                Some("pfote") => bi(" Kylie legt ihre Pfote in deine Hand.", " Kylie puts her paw in your hand."),
                Some("nase") => bi(" Kylies Nase stupst deinen Finger an.", " Kylie nudges your finger with her nose."),
                _ => bi(" Kylie rückt eine Pfotenbreite nach links.", " Kylie shifts one paw’s width to the left."),
            });
        }
        let sound = if kind == "porto" && on { "squeak" } else if on { "chime" } else { "pop" };
        Ok(Some((line, sound)))
    });
    let Some((line, sound)) = result? else { return None };
    if !sound.is_empty() { crate::sound::play_sound(sound, Some(cfg)); }
    Some(line)
}

/// "🪴 Zimmerpflanze" for shop and legacy ids alike.
pub fn label(kind: &str) -> String {
    if let Some(it) = shop::item(kind) {
        return format!("{} {}", it.icon, it.name());
    }
    if let Some(p) = pieces().find(|p| p.0 == kind) {
        return bi(p.1, p.2).to_string();
    }
    furniture::CATALOG.iter().find(|c| c.0 == kind).map_or_else(|| kind.to_string(), |c| bi(c.1, c.2).to_string())
}

/// Kylie's placed furniture for the desktop windows: only the room she is in.
pub fn desktop_room(cfg: &Config, store: &MemoryStore) -> Vec<Placed> {
    view(cfg, store, 1).map(|v| v.room.here().cloned().collect()).unwrap_or_default()
}

/// After a drag: the windows' positions become Kylie's house furniture.
pub fn save_positions(cfg: &Config, store: &MemoryStore, room: &[Furniture]) -> bool {
    edit(cfg, store, 1, true, |t, h| {
        let Ok(items) = inventory(t, cfg, 1) else { return false };
        h.clamp_to(&items.into_iter().collect::<Vec<_>>());
        let active = h.room;
        let mut here: Vec<_> = h.furniture.iter_mut().filter(|p| p.room == active).collect();
        if room.is_empty() || room.len() != here.len()
            || room.iter().zip(&here).any(|(f, p)| f.profile != t.profile || f.kind != p.kind || f.room != active || f.transform != p.transform)
        {
            return false;
        }
        for (f, p) in room.iter().zip(&mut here) {
            p.pos = Some((f.x, f.y));
        }
        true
    })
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

/// First person, negation, wishes and small talk: "ich geh gleich raus", "geh nicht raus", "I want to go outside".
pub(crate) const NO_COMMAND: [&str; 34] = ["ich", "i", "wir", "we", "nicht", "kein", "not", "don", "dont", "never", "nie", "will", "möchte", "want", "mag", "like",
    "gleich", "später", "later", "morgen", "tomorrow", "ist", "is", "es", "it", "wie", "how", "wann", "when", "warum", "why", "was", "what", "wo"];

/// "geh in die Küche", "ab auf den Balkon", "go upstairs" → the room. As strict as `parse_chat_intent`.
pub fn parse_room(msg: &str) -> Option<usize> {
    let lower = msg.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    if msg.contains('?') || words.len() > 6 || has(&NO_COMMAND) || !has(&["geh", "komm", "lauf", "ab", "go", "come", "head", "run"]) {
        return None;
    }
    let names: [&[&str]; 5] = [
        &["wohnzimmer", "living"],
        &["schlafzimmer", "bedroom"],
        &["küche", "kitchen"],
        &["oben", "hoch", "obergeschoss", "dachboden", "upstairs"],
        &["balkon", "balcony"],
    ];
    let mut found = names.iter().enumerate().filter(|(_, n)| has(n)).map(|(i, _)| i);
    found.next().filter(|_| found.next().is_none())
}

/// "geh rein", "rein ins Haus", "go inside" → Some(true); "geh raus", "raus", "go outside" → Some(false).
/// ponytail: whole-word lists, not NLU – like the snow parser. Short commands only (≤ 5 words, no "?"),
/// so questions and stories still reach the LLM. Add words here when people phrase it differently.
pub fn parse_chat_intent(msg: &str) -> Option<bool> {
    if msg.contains('?') {
        return None;
    }
    let lower = msg.to_lowercase();
    let lower = lower.trim();
    let lower = ["mir ist kalt.", "mir ist kalt,", "ich friere.", "ich friere,", "i'm cold."]
        .iter().find_map(|prefix| lower.strip_prefix(prefix)).unwrap_or(lower);
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    if words.is_empty() || words.len() > 5 {
        return None;
    }
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    // Keep these invitations exact. A sentence mentioning home isn't a command.
    let invitation = match words.as_slice() {
        ["lass", "nach", where_to, "gehen"] | ["lass", "uns", "nach", where_to, "gehen"] => Some(*where_to),
        _ => None,
    };
    match invitation {
        Some("hause") => return Some(true),
        Some("draußen" | "draussen") => return Some(false),
        _ => {}
    }
    if has(&NO_COMMAND) {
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
pub(crate) enum Fall {
    None,
    Snow,
    Rain,
    Leaves,
    Petals,
}

pub(crate) fn fall_for(theme: ActiveTheme, weather: Option<&str>) -> Fall {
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

/// What the sky looks like at one moment: hour with minutes, month and the age of the moon.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sky {
    pub hour: f32,
    pub month: u32,
    /// 0 = new moon, 0.5 = full moon.
    pub moon: f32,
}

impl Sky {
    pub fn now() -> Self {
        Self::at(chrono::Local::now())
    }

    pub fn at(d: chrono::DateTime<chrono::Local>) -> Self {
        // Days since the new moon of 6 January 2000.
        let age = (d.timestamp() - 947_182_440) as f64 / 86_400.0 / 29.530_588;
        Sky { hour: d.hour() as f32 + d.minute() as f32 / 60.0, month: d.month(), moon: age.rem_euclid(1.0) as f32 }
    }

    /// ponytail: sunrise and sunset per month for central Europe; use the weather location if anyone far away complains.
    fn sun(&self) -> (f32, f32) {
        [(8.1, 16.8), (7.4, 17.6), (6.5, 18.4), (6.4, 20.1), (5.5, 20.8), (5.1, 21.3), (5.4, 21.2), (6.1, 20.4), (6.8, 19.3), (7.5, 18.2), (7.3, 16.8), (8.0, 16.4)][(self.month.clamp(1, 12) - 1) as usize]
    }

    /// Hours the sun has been up or still will be, whichever is less. Negative at night.
    fn light(&self) -> f32 {
        let (rise, set) = self.sun();
        (self.hour - rise).min(set - self.hour)
    }

    pub fn night(&self) -> bool {
        self.light() < 0.0
    }

    /// Top and bottom of the sky, fading from night over a warm glow to day.
    pub(crate) fn colors(&self, grey: bool) -> ((u8, u8, u8), (u8, u8, u8)) {
        let mix = |a: (u8, u8, u8), b: (u8, u8, u8), k: f32| {
            let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k) as u8;
            (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
        };
        let night = ((22, 28, 62), (54, 62, 104));
        let glow = if grey { ((112, 118, 146), (206, 176, 172)) } else { ((104, 112, 176), (250, 172, 128)) };
        let day = if grey { ((150, 166, 190), (206, 214, 228)) } else { ((120, 186, 240), (204, 232, 252)) };
        let l = self.light();
        let (a, b, k) = if l < 0.0 { (night, glow, (l + 0.9).max(0.0) / 0.9) } else { (glow, day, (l / 1.4).min(1.0)) };
        (mix(a.0, b.0, k), mix(a.1, b.1, k))
    }
}

fn is_night() -> bool {
    Sky::now().night()
}

pub(crate) fn ground_rgb(theme: ActiveTheme) -> (u8, u8, u8) {
    match theme {
        ActiveTheme::Winter | ActiveTheme::NewYear => (238, 244, 252),
        ActiveTheme::Autumn => (196, 140, 84),
        ActiveTheme::Halloween => (96, 76, 64),
        ActiveTheme::Spring => (140, 204, 120),
        _ => (110, 180, 90),
    }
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

/// The part of the strip that shows the outside. The balcony has nothing in the way.
fn glass(room: usize, w: f32) -> RectF {
    if room == BALCONY {
        return RectF::new(0.0, 0.0, w, 112.0);
    }
    let (x, y, fw, fh) = window_frame(w);
    RectF::new(x + GLASS_INSET, y + GLASS_INSET, fw - 2.0 * GLASS_INSET, fh - 2.0 * GLASS_INSET)
}

fn draw_backdrop(c: &mut Canvas, w: f32, house: &House, night: bool, theme: ActiveTheme) {
    let (room, h) = (house.room, house.style());
    let hh = STRIP_H as f32;
    let floor_y = hh - FLOOR_H;
    let (wall, pat) = wall_rgb(&h.wallpaper);
    if room == BALCONY {
        c.draw_rect(RectF::new(0.0, 0.0, w, hh), Some(&Brush::Solid(rgb(ground_rgb(theme)))), None);
    } else {
        // Wall with soft rounded top corners.
        c.draw_rounded_rect(RectF::new(0.0, 0.0, w, hh + 30.0), 22.0, 22.0, Some(&Brush::Solid(rgb(wall))), None);
    }
    let p = Brush::Solid(rgba(pat, 150));
    match h.wallpaper.as_str() {
        _ if room == BALCONY => {}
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
    if room == BALCONY {
        draw_balcony(c, w, floor_y, h.lamp, night);
        finish_room(c, w, h, night);
        return;
    }
    c.draw_rect(RectF::new(0.0, floor_y - 10.0, w, 10.0), Some(&Brush::Solid(Color::from_rgba8(252, 244, 232, 255))), Some(Pen::round(Color::from_rgba8(200, 176, 150, 255), 1.0)));
    draw_fixtures(c, room, w, floor_y);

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
        let a = ((if night { 2.0 } else { 1.0 }) * h.light as f32) as u8;
        let glow = Brush::Radial { cx: lx, cy: 70.0, r: 260.0, stops: vec![(0.0, Color::from_rgba8(255, 214, 140, a)), (1.0, Color::from_rgba8(255, 214, 140, 0))] };
        c.draw_rect(RectF::new(lx - 260.0, 0.0, 520.0, hh), Some(&glow), None);
        c.draw_ellipse_center(lx, 62.0, 9.0, 7.0, Some(&Brush::Solid(Color::from_rgba8(255, 244, 200, 255))), None);
    } else if night {
        c.draw_rect(RectF::new(0.0, 0.0, w, hh), Some(&Brush::Solid(Color::from_rgba8(20, 24, 50, 80))), None);
    }
    c.draw_polygon(&[(lx - 12.0, 42.0), (lx + 12.0, 42.0), (lx + 28.0, 62.0), (lx - 28.0, 62.0)], Some(&Brush::Solid(Color::from_rgba8(240, 180, 120, 255))), Some(Pen::round(Color::from_rgba8(150, 100, 70, 220), 1.2)));
    if !night {
        let sky = Sky::now();
        let (rise, set) = sky.sun();
        let sun = ((sky.hour - rise) / (set - rise)).clamp(0., 1.);
        let drift = (0.32 - sun) * 300.;
        let beam = Brush::Solid(rgba((255, 247, 185), (28. + sky.light().clamp(0., 3.) * 10.) as u8));
        for offset in [0., 81.] {
            let x = fx + 10. + offset;
            c.draw_polygon(&[(x, fy + fh), (x + 76., fy + fh), (x + drift + 76., hh), (x + drift, hh)], Some(&beam), None);
        }
    }
    finish_room(c, w, h, night);
}

/// Painted once with the backdrop. No additional frame timer for the fire or lighting.
fn finish_room(c: &mut Canvas, w: f32, s: &Style, night: bool) {
    let hh = STRIP_H as f32;
    let shade = (60_i16 - s.light as i16) * 2;
    let tint = if shade >= 0 { rgba((30, 32, 68), shade as u8) } else { rgba((255, 236, 177), (-shade) as u8) };
    c.draw_rect(RectF::new(0., 0., w, hh), Some(&Brush::Solid(tint)), None);
    if s.nook == 0 { return; }
    c.draw_ellipse_center(136., 207., 100., 10., Some(&Brush::Solid(rgba((48, 25, 38), 68))), None);
    let mut a = Art::new(c);
    if s.nook == 1 {
        a.glow(128., 163., 152., 0xffaa44, if night { 170 } else { 98 });
        a.rect(60., 102., 136., 100., 7., 0xad5d48);
        for y in [126., 148., 170., 192.] {
            a.line(62., y, 194., y, 2., 0xf3b786);
        }
        a.rect(86., 126., 84., 76., 12., 0x492f3b);
        a.rect(48., 94., 160., 14., 5., 0x804d3d);
        a.rect(46., 198., 164., 10., 4., 0x754a3c);
        a.glow(128., 179., 68., 0xff932d, 170);
        for (x, y) in [(114., 155.), (141., 150.), (128., 134.)] {
            a.blob((x, y), &[(x - 24., 181., x, 193.), (x + 22., 188., x, y)], 0xff8a35);
            a.oval(x, 181., 5., 10., 0xffed90);
        }
        a.line(104., 194., 152., 189., 6., 0x784736);
        a.line(104., 189., 152., 194., 5., 0xab6738);
        a.dot(82., 82., 11., 0x80b6ae);
        a.flower(82., 68., 5., 0xffc7ba, 0xffcb53);
    } else {
        for x in [52., 192.] { a.rect(x, 164., 12., 44., 4., 0x955734); }
        a.rect(44., 136., 168., 42., 10., 0xbe7953);
        a.rect(40., 172., 176., 15., 6., 0x915b43);
        a.rect(44., 163., 168., 15., 7., 0x80b6ae);
        a.rect(50., 135., 36., 32., 9., 0xf4bd62);
        a.rect(170., 135., 36., 32., 9., 0xf29a94);
        a.star(188., 151., 9., 0xffecd4);
    }
}

/// What makes each room recognisable, behind the furniture.
fn draw_fixtures(c: &mut Canvas, room: usize, w: f32, floor_y: f32) {
    let mut a = Art::new(c);
    match room {
        1 => {
            // Fairy lights and a moon in a frame.
            let mut x = 40.0;
            while x + 90.0 < w - 20.0 {
                for i in 0..6 {
                    let (f0, f1) = (i as f32 / 6.0, (i + 1) as f32 / 6.0);
                    let sag = |f: f32| 10.0 + (f * (1.0 - f)) * 56.0;
                    a.line(x + 90.0 * f0, sag(f0), x + 90.0 * f1, sag(f1), 1.2, 0x8d7f86);
                    a.glow(x + 90.0 * f1, sag(f1) + 3.0, 9.0, 0xffe6a0, 130);
                    a.dot(x + 90.0 * f1, sag(f1) + 3.0, 2.6, 0xffe08a);
                }
                x += 90.0;
            }
            let x = (w * 0.46).round();
            a.rect(x, 62.0, 64.0, 64.0, 4.0, 0xb07c54);
            a.rect(x + 6.0, 68.0, 52.0, 52.0, 2.0, 0x39406e);
            a.dot(x + 32.0, 94.0, 15.0, 0xffe9a0);
            a.dot(x + 39.0, 89.0, 13.0, 0x39406e);
            a.dot(x + 16.0, 80.0, 1.6, 0xffffff);
            a.dot(x + 48.0, 108.0, 1.6, 0xffffff);
        }
        2 => {
            // Counter with stove and sink, and a shelf with jars.
            let x = (w * 0.38).round();
            a.rect(x, 66.0, 190.0, 7.0, 2.0, 0xb07c54);
            for (i, n) in [0xe2616au32, 0xf5c542, 0x7cc68a, 0xfff0d8, 0x5aa7dc, 0xe8954a].iter().enumerate() {
                let jx = x + 12.0 + i as f32 * 29.0;
                a.rect(jx, 42.0, 20.0, 24.0, 5.0, *n);
                a.rect(jx + 2.0, 37.0, 16.0, 7.0, 2.0, 0x8f5a36);
            }
            for i in 0..4 {
                let hx = x + 26.0 + i as f32 * 44.0;
                a.line(hx, 73.0, hx, 80.0, 1.6, 0x6a6674);
                a.rect(hx - 11.0, 80.0, 22.0, 15.0, 5.0, if i % 2 == 0 { 0xc47b50 } else { 0x8d8a99 });
            }
            let x = (w * 0.05).round();
            a.rect(x, floor_y - 62.0, 230.0, 62.0, 4.0, 0xdfe8dc);
            a.rect(x - 4.0, floor_y - 70.0, 238.0, 10.0, 3.0, 0xb07c54);
            for i in 0..3 {
                a.rect(x + 8.0 + i as f32 * 74.0, floor_y - 54.0, 66.0, 46.0, 3.0, if i == 1 { 0x5d6470 } else { 0xcbdac8 });
            }
            a.rect(x + 90.0, floor_y - 44.0, 50.0, 28.0, 3.0, 0xffc27a);
            a.oval(x + 36.0, floor_y - 36.0, 2.6, 2.6, 0x8f5a36);
            a.oval(x + 186.0, floor_y - 36.0, 2.6, 2.6, 0x8f5a36);
            a.rect(x + 92.0, floor_y - 92.0, 40.0, 22.0, 6.0, 0xe2616a);
            a.rect(x + 88.0, floor_y - 95.0, 48.0, 6.0, 3.0, 0xf6efe2);
        }
        3 => {
            // Under the roof: slopes on both sides, beams and a ladder down.
            let side = (w * 0.10).min(150.0);
            a.poly(&[(0.0, 0.0), (side, 0.0), (0.0, 150.0)], 0x9a6b48);
            a.poly(&[(w, 0.0), (w - side, 0.0), (w, 150.0)], 0x9a6b48);
            a.line(side, 0.0, 0.0, 150.0, 9.0, 0x7a5236);
            a.line(w - side, 0.0, w, 150.0, 9.0, 0x7a5236);
            a.rect(side - 14.0, 4.0, w - 2.0 * side + 28.0, 12.0, 2.0, 0x8a5e40);
            let x = (w * 0.48).round();
            for lx in [x, x + 34.0] { a.rect(lx, floor_y - 62.0, 6.0, 66.0, 2.0, 0xb98250); }
            for i in 0..4 { a.rect(x + 2.0, floor_y - 52.0 + i as f32 * 14.0, 34.0, 5.0, 2.0, 0xd6a468); }
            a.rect(x - 10.0, floor_y - 2.0, 62.0, 8.0, 3.0, 0x4a3426);
        }
        _ => {}
    }
}

/// Railing, flower boxes and a string of lights. The sky above is the live window.
fn draw_balcony(c: &mut Canvas, w: f32, floor_y: f32, lamp: bool, night: bool) {
    let mut a = Art::new(c);
    let top = floor_y - 62.0;
    for x in (10..w as i32).step_by(22) {
        a.rect(x as f32, top + 6.0, 6.0, 58.0, 2.0, 0xfff6e8);
    }
    a.rect(-4.0, top - 2.0, w + 8.0, 9.0, 3.0, 0xf6ead6);
    a.rect(-4.0, floor_y - 9.0, w + 8.0, 9.0, 3.0, 0xf6ead6);
    let mut x = 60.0;
    while x + 110.0 < w {
        a.rect(x, top + 2.0, 104.0, 18.0, 4.0, 0xb5673f);
        for i in 0..8 {
            let (fx, up) = (x + 10.0 + i as f32 * 12.0, (i % 3) as f32 * 3.0);
            a.dot(fx, top - 1.0, 6.0, 0x6fae66);
            a.flower(fx, top - 8.0 - up, 3.4, [0xf08fae, 0xffd98a, 0xc9a6ee][i % 3], 0xfff6d8);
        }
        x += 330.0;
    }
    if lamp {
        for x in (30..w as i32).step_by(46) {
            let x = x as f32;
            a.line(x, top - 2.0, x + 46.0, top - 2.0, 1.0, 0x8d7f86);
            a.glow(x, top + 30.0, if night { 24.0 } else { 12.0 }, 0xffd98a, if night { 150 } else { 70 });
            a.dot(x, top + 30.0, 3.2, 0xffe9a8);
        }
    }
    if night {
        c.draw_rect(RectF::new(0.0, 0.0, w, STRIP_H as f32), Some(&Brush::Solid(Color::from_rgba8(20, 24, 50, if lamp { 60 } else { 100 }))), None);
    }
}

/// A point in the preview is a fraction of the available travel, not of a fixed
/// desktop resolution. Keep the piece inside the work area, even after rotation.
fn travel(transform: furniture::Transform) -> ((i32, i32), (i32, i32)) {
    let mon = primary_monitor();
    let (x, y, w, h) = mon.work;
    let (fw, fh) = transform.size(mon.dpi_scale());
    ((x + (fw - furniture::W) / 2, y + fh - furniture::H), ((w - fw).max(1), (h - fh).max(1)))
}

pub fn layout_point(piece: &Placed, slot: usize) -> [f32; 2] {
    let (x, y) = piece.pos.unwrap_or_else(|| Furniture::default_pos(slot));
    let ((left, top), (width, height)) = travel(piece.transform);
    [((x - left) as f32 / width as f32).clamp(0., 1.), ((y - top) as f32 / height as f32).clamp(0., 1.)]
}

pub fn move_piece(piece: &mut Placed, [x, y]: [f32; 2]) {
    let ((left, top), (width, height)) = travel(piece.transform);
    piece.pos = Some((left + (x.clamp(0., 1.) * width as f32).round() as i32, top + (y.clamp(0., 1.) * height as f32).round() as i32));
}

pub const PIC_W: f32 = 960.0;

pub fn preview_bounds(piece: &Placed, slot: usize) -> (f32, f32, f32, f32) {
    let [x, y] = layout_point(piece, slot);
    let (w, h) = piece.transform.size(1.);
    let fit = ((STRIP_H - 8) as f32 / h as f32).min(1.);
    let (w, h) = (w as f32 * fit, h as f32 * fit);
    (x * (PIC_W - w), y * (STRIP_H as f32 - h), w, h)
}

/// A picture of the room for the album: in-game art only, never a screenshot of the desktop.
/// `egg` is the progress of a pet that has not hatched yet.
pub fn picture(view: &RoomView, species: &str, worn: &str, pet_scale: f32, egg: Option<f32>, theme: ActiveTheme, pose: &str) -> Option<Pixmap> {
    let mut pm = Pixmap::new(PIC_W as u32, STRIP_H as u32)?;
    let mut c = Canvas::new(&mut pm);
    let sky = Sky::now();
    draw_backdrop(&mut c, PIC_W, &view.room, sky.night(), theme);
    let g = glass(view.room.room, PIC_W);
    let mut out = Pixmap::new(g.w as u32, g.h as u32)?;
    draw_outside(&mut Canvas::new(&mut out), g.w, g.h, theme, fall_for(theme, None), &sky, 3.0);
    c.draw_pixmap_at(&out, g.x, g.y, g.w, g.h, 1.0);
    for (i, f) in view.room.here().enumerate() {
        let (x, y, w, h) = preview_bounds(f, i);
        let piece = furniture::render_transformed(&f.kind, view.switches.contains(&f.kind), f.kind == "porto" && view.letter, f.transform);
        c.draw_pixmap_at(&piece, x, y, w, h, 1.0);
    }
    if let Some((kind, _, activity)) = &view.guest {
        let visitor = crate::sprites::render_preview(160, kind, "", 0.);
        let (x, y) = if view.room.style().nook == 2 { (48., 24.) } else { (578., 100.) };
        c.draw_pixmap_at(&visitor, x, y, 160., 160., 1.);
        if let Some(id) = activity {
            c.draw_pixmap_at(&furniture::render(id, false, false), x + 116., y + 90., 80., 100., 1.);
        }
    }
    let size = 180.0 * pet_scale;
    let pet = match egg {
        Some(pct) => {
            let mut pm = Pixmap::new(180, 180)?;
            let mut c = Canvas::new(&mut pm);
            c.scale(180.0 / 160.0, 180.0 / 160.0);
            crate::sprites::effects::draw_egg(&mut c, 0.0, species, pct);
            pm
        }
        None => crate::sprites::render_portrait(180, species, worn, if pose.is_empty() { 0. } else { 0.24 }, pose),
    };
    c.draw_pixmap_at(&pet, (PIC_W - size) / 2.0, STRIP_H as f32 - size, size, size, 1.0);
    Some(pm)
}

/// The view through the window: sky, ground, a little tree and falling weather.
fn draw_outside(c: &mut Canvas, w: f32, h: f32, theme: ActiveTheme, fall: Fall, sky: &Sky, t: f32) {
    draw_sky(c, w, h, theme, fall, sky, t);
    draw_fall(c, w, h, fall, t);
    if w < 400.0 {
        // Glass shine; the balcony has no glass.
        let x = w * (0.12 + 0.15 * sky.hour / 24.);
        for (offset, thickness) in [(0., 7.), (12., 2.)] {
            c.draw_line(x + offset, h * 0.9, x + offset + w * 0.32, h * 0.1, Pen::round(rgba((255, 255, 255), if sky.night() { 27 } else { 65 }), thickness));
        }
        c.draw_line(w * 0.5, 0., w * 0.5, h, Pen::round(rgba((115, 77, 55), 185), 3.));
    }
}

/// Sky with sun, moon and stars.
pub(crate) fn draw_heaven(c: &mut Canvas, w: f32, h: f32, theme: ActiveTheme, fall: Fall, sky: &Sky, t: f32) {
    let night = sky.night();
    let grey = matches!(fall, Fall::Rain | Fall::Snow);
    let (top, bottom) = sky.colors(grey);
    c.draw_rect(RectF::new(0.0, 0.0, w, h), Some(&Brush::Linear { x0: 0.0, y0: 0.0, x1: 0.0, y1: h, stops: vec![(0.0, rgb(top)), (1.0, rgb(bottom))] }), None);
    if night || theme == ActiveTheme::StarryNight {
        for i in 0..(w / 18.0) as i32 {
            let (x, y) = ((i * 37 % (w as i32 - 10).max(1)) as f32 + 6.0, (i * 23 % (h * 0.45) as i32) as f32 + 5.0);
            let blink = 150.0 + 90.0 * (t * 0.9 + i as f32 * 1.7).sin();
            c.draw_ellipse_center(x, y, 1.1, 1.1, Some(&Brush::Solid(Color::from_rgba8(255, 255, 230, blink as u8))), None);
        }
        // The moon crosses the sky from sunset to sunrise and shows its real phase.
        let (rise, set) = sky.sun();
        let since = (sky.hour - set).rem_euclid(24.0) / (24.0 - set + rise);
        let (x, y) = (w * (0.12 + 0.76 * since.clamp(0.0, 1.0)), h * 0.42 - (since.clamp(0.0, 1.0) * std::f32::consts::PI).sin() * h * 0.22);
        c.draw_ellipse_center(x, y, 9.0, 9.0, Some(&Brush::Solid(Color::from_rgba8(250, 240, 200, 255))), None);
        // ponytail: the shadow is a second disc in the colour of the sky, not a true terminator.
        let off = if sky.moon < 0.5 { -sky.moon } else { 1.0 - sky.moon } * 40.0;
        if off.abs() < 18.0 {
            let k = (y / h).clamp(0.0, 1.0);
            let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k) as u8;
            c.draw_ellipse_center(x + off, y, 9.6, 9.6, Some(&Brush::Solid(rgb((m(top.0, bottom.0), m(top.1, bottom.1), m(top.2, bottom.2))))), None);
        }
    } else if !grey {
        let (rise, set) = sky.sun();
        let day = ((sky.hour - rise) / (set - rise)).clamp(0.0, 1.0);
        let up = (day * std::f32::consts::PI).sin();
        let col = Color::from_rgba8(255, (170.0 + 50.0 * up) as u8, (80.0 + 40.0 * up) as u8, 255);
        c.draw_ellipse_center(w * (0.1 + 0.8 * day), h * (0.62 - 0.42 * up), 11.0, 11.0, Some(&Brush::Solid(col)), None);
    }
}

/// The same over a strip of land with a few trees.
pub(crate) fn draw_sky(c: &mut Canvas, w: f32, h: f32, theme: ActiveTheme, fall: Fall, sky: &Sky, t: f32) {
    draw_heaven(c, w, h, theme, fall, sky, t);
    let night = sky.night();
    let ground = ground_rgb(theme);
    c.draw_ellipse_center(w * 0.5, h + 30.0, w * 0.9, 50.0, Some(&Brush::Solid(rgb(ground))), None);
    let crown = match theme {
        ActiveTheme::Winter | ActiveTheme::NewYear => (226, 236, 246),
        ActiveTheme::Autumn | ActiveTheme::Halloween => (222, 128, 60),
        ActiveTheme::Spring => (246, 186, 206),
        _ => (80, 160, 90),
    };
    for i in 0..1 + (w / 260.0) as i32 {
        let (x, up) = (37.0 + i as f32 * 233.0, (i % 3) as f32 * 5.0);
        c.draw_rect(RectF::new(x - 3.0, h - 40.0 - up, 6.0, 24.0 + up), Some(&Brush::Solid(Color::from_rgba8(120, 84, 60, 255))), None);
        c.draw_ellipse_center(x, h - 46.0 - up, 18.0, 16.0, Some(&Brush::Solid(rgb(crown))), None);
    }
    if night {
        // Evening light on the land; the falling weather stays bright.
        c.draw_rect(RectF::new(0.0, h * 0.5, w, h * 0.5), Some(&Brush::Linear { x0: 0.0, y0: h * 0.5, x1: 0.0, y1: h, stops: vec![(0.0, Color::from_rgba8(22, 28, 62, 0)), (0.5, Color::from_rgba8(22, 28, 62, 110)), (1.0, Color::from_rgba8(22, 28, 62, 130))] }), None);
    }
}

/// Snow, rain, leaves or petals in front of everything.
pub(crate) fn draw_fall(c: &mut Canvas, w: f32, h: f32, fall: Fall, t: f32) {
    let (n, speed, col) = match fall {
        Fall::Snow => (28, 16.0, Color::from_rgba8(255, 255, 255, 235)),
        Fall::Rain => (30, 110.0, Color::from_rgba8(190, 210, 240, 220)),
        Fall::Leaves => (10, 18.0, Color::from_rgba8(230, 130, 60, 240)),
        Fall::Petals => (12, 14.0, Color::from_rgba8(255, 190, 210, 240)),
        Fall::None => (0, 0.0, Color::WHITE),
    };
    for i in 0..(n as f32 * (w / 160.0).clamp(1.0, 6.0)) as i32 {
        let fi = i as f32;
        // Golden-ratio steps spread evenly at every width, without rows or clumps.
        let y = ((fi * 0.754_877_7).fract() * (h + 10.0) + t * speed * (1.0 + (i % 3) as f32 * 0.3)) % (h + 10.0) - 5.0;
        let x = (fi * 0.569_840_3).fract() * w + (t * 1.3 + fi).sin() * 4.0;
        if fall == Fall::Rain {
            c.draw_line(x, y, x - 2.0, y + 6.0, Pen::round(col, 1.2));
        } else {
            c.draw_ellipse_center(x, y, 1.8, 1.8, Some(&Brush::Solid(col)), None);
        }
    }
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
        let key = format!("{:?}{wx},{wbottom},{ww}{night}{theme:?}{}", s.house, chrono::Local::now().timestamp() / 600);
        let mut fresh = false;
        if s.base.is_none() || key != s.base_key {
            s.base = Pixmap::new(ww as u32, STRIP_H as u32).map(|mut pm| {
                draw_backdrop(&mut Canvas::new(&mut pm), ww as f32, &s.house, night, theme);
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
        let g = glass(s.house.room, ww as f32);
        let (mw, mh) = (g.w as i32, g.h as i32);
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
                draw_outside(&mut c, mw as f32, mh as f32, theme, fall, &Sky::now(), t);
                s.mini.show();
                s.mini.present(&pm, wx + g.x as i32, y + g.y as i32, alpha);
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

    #[test]
    fn every_furniture_reward_can_be_placed() {
        fn walk(v: &Value, out: &mut Vec<String>) {
            match v {
                Value::Object(m) => {
                    if m.get("t").and_then(Value::as_str) == Some("reward") && m.get("kind").and_then(Value::as_str) == Some("furniture") {
                        out.extend(m.get("id").and_then(Value::as_str).map(String::from));
                    }
                    m.values().for_each(|x| walk(x, out));
                }
                Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
                _ => {}
            }
        }
        let mut ids = Vec::new();
        for (_, raw) in crate::story::sources() {
            walk(&serde_json::from_str(&raw).unwrap(), &mut ids);
        }
        assert!(ids.len() >= 24, "{ids:?}");
        for id in &ids {
            assert!(story_piece(id), "reward {id} promises furniture but can't be placed");
        }
        // Decoration is owned and placeable, but doesn't move onto the desktop by itself.
        let store = crate::game::test_store("house_decor");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        assert!(Story::new(&store, "main").reward("g06_teppich", "furniture"));
        arrive_story_pieces(&cfg, &store);
        assert_eq!(load(&cfg, &store, 1).placed("g06_teppich"), 0);
        assert!(owned(&cfg, &store, 1).contains(&("g06_teppich".to_string(), 1)));
        assert!(set_placed(&cfg, &store, 1, "g06_teppich", true));
        assert_eq!(load(&cfg, &store, 1).placed("g06_teppich"), 1);
        assert!(desktop_room(&cfg, &store).iter().any(|p| p.kind == "g06_teppich"));
        assert!(Story::new(&store, "main").reward("t10_topf", "furniture") && set_placed(&cfg, &store, 1, "t10_topf", true));
        assert!(use_piece(&cfg, &store, "t10_topf").is_some(), "its scene promises a flower underneath");
        for (id, ..) in STORY_DECOR {
            for on in [false, true] {
                furniture::render(id, on, false); // a placed piece must never panic on draw
            }
        }
        assert!(label("g06_teppich").contains(bi("Teppich", "rug")));
    }

    #[test]
    fn a_drag_ending_before_the_rebuild_keeps_a_piece_that_just_arrived() {
        let store = crate::game::test_store("house_drag_race");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        let st = Story::new(&store, "main");
        for id in ["t10_topf", "porto"] { assert!(st.reward(id, "furniture")); }
        assert!(set_placed(&cfg, &store, 1, "t10_topf", true));
        let room = [Furniture::new("t10_topf", 10, 20, false, "main".into())];
        assert!(save_positions(&cfg, &store, &room));
        arrive_story_pieces(&cfg, &store); // Porto arrives; the windows are not rebuilt yet
        assert!(!save_positions(&cfg, &store, &room), "stale windows are refused, the caller rebuilds");
        let h = load(&cfg, &store, 1);
        assert_eq!((h.placed("porto"), h.placed("t10_topf")), (1, 1));
        assert_eq!(h.furniture[0].pos, Some((10, 20)));
    }

    #[test]
    fn story_pieces_arrive_once_per_profile_even_after_storage_and_reload() {
        let store = crate::game::test_store("house_pieces");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        let mode = crate::game::goals::set_mode;
        assert!(mode(&cfg, &store, "sandbox"));
        let sandbox = Story::new(&store, "sandbox");
        for id in ["posttuer", "porto"] { assert!(sandbox.reward(id, "furniture")); }
        arrive_story_pieces(&cfg, &store);
        arrive_story_pieces(&cfg, &store);
        assert_eq!(load(&cfg, &store, 1).placed("posttuer"), 1);
        assert!(sandbox.get("claim:placed:posttuer").is_some());
        assert!(set_placed(&cfg, &store, 1, "posttuer", false));
        assert!(mode(&cfg, &store, "story"));
        let store = MemoryStore::open(&store.path).unwrap();
        arrive_story_pieces(&cfg, &store);
        assert!(desktop_room(&cfg, &store).is_empty());
        assert!(Story::new(&store, "main").get("claim:placed:posttuer").is_none());
        assert!(!set_placed(&cfg, &store, 1, "posttuer", true));
        assert!(use_piece(&cfg, &store, "porto").is_none());
        assert!(mode(&cfg, &store, "sandbox"));
        arrive_story_pieces(&cfg, &store);
        assert_eq!(load(&cfg, &store, 1).placed("posttuer"), 0);
        assert_eq!(load(&cfg, &store, 1).placed("porto"), 1);
        assert!(set_placed(&cfg, &store, 1, "posttuer", true));
        assert!(mode(&cfg, &store, "story"));
        assert!(desktop_room(&cfg, &store).is_empty());
    }

    #[test]
    fn towel_event_and_g20_only_after_commit() {
        let store = crate::game::test_store("house_towel");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        assert!(!place_intro_towel(&cfg, &store));
        let st = Story::new(&store, "main");
        assert!(st.reward("handtuch", "furniture"));
        crate::story::FAIL_AFTER.with(|f| f.set(Some("evn:furniture_placed")));
        assert!(!place_intro_towel(&cfg, &store));
        assert_eq!(load(&cfg, &store, 1).placed("handtuch"), 0);
        assert!(!st.event_seen("furniture_placed"));
        assert!(place_intro_towel(&cfg, &store));
        assert!(place_intro_towel(&cfg, &store));
        let store = MemoryStore::open(&store.path).unwrap();
        let st = Story::new(&store, "main");
        assert_eq!(load(&cfg, &store, 1).placed("handtuch"), 1);
        assert!(st.event_seen("furniture_placed"));
        assert!(set_placed(&cfg, &store, 1, "handtuch", false));
        st.set("scene:H12", "done");
        assert!(place_intro_towel(&cfg, &store));
        assert_eq!(st.num("g20_bereit"), 0);
        assert!(set_placed(&cfg, &store, 1, "handtuch", false));
        crate::story::FAIL_AFTER.with(|f| f.set(Some("g20_bereit")));
        assert!(!place_intro_towel(&cfg, &store));
        assert_eq!(load(&cfg, &store, 1).placed("handtuch"), 0);
        assert_eq!(st.num("g20_bereit"), 0);
        assert!(place_intro_towel(&cfg, &store));
        assert_eq!(st.num("g20_bereit"), 1);
    }

    #[test]
    fn interactive_rewards_keep_their_pose_and_have_distinct_drawings() {
        let store = crate::game::test_store("house_variants");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        let st = Story::new(&store, "main");
        let mut images = std::collections::HashSet::new();
        for (id, ..) in &STORY_PIECES[4..] {
            assert!(st.reward(id, "furniture"));
            arrive_story_pieces(&cfg, &store);
            assert_eq!(load(&cfg, &store, 1).placed(id), 1);
            for on in [false, true] {
                let pm = furniture::render(id, on, false);
                assert!(images.insert(pm.data().to_vec()), "{id} pose={on}");
            }
            assert!(use_piece(&cfg, &store, id).is_some());
            assert!(piece_on(&cfg, &MemoryStore::open(&store.path).unwrap(), id));
        }
    }

    #[test]
    fn house_json_roundtrip_and_legacy_migration() {
        let h = House {
            styles: ["dots", "plain", "stars", "plain", "dots"].map(|w| Style { light: 60, nook: 0, wallpaper: w.into(), floor: "tiles".into(), lamp: w == "stars" }).to_vec(),
            room: 2,
            furniture: vec![Placed { transform: Default::default(), kind: "home:plant".into(), pos: Some((10, 20)), room: 0 }, Placed { transform: Default::default(), kind: "lamp".into(), pos: None, room: 4 }],
            legacy_seen: "lamp".into(),
        };
        let v = h.to_json();
        assert_eq!(House::from_json(&v), h);
        // Stored houses win; the legacy room is only read before the migration.
        assert_eq!(resolve(1, &v, "toy_box:1:2"), h);
        let old = resolve(1, &json!({}), "plant:10:20, lamp");
        assert_eq!(old.furniture, vec![Placed { transform: Default::default(), kind: "plant".into(), pos: Some((10, 20)), room: 0 }, Placed { transform: Default::default(), kind: "lamp".into(), pos: None, room: 0 }]);
        assert_eq!((old.room, old.style()), (0, &Style { light: 60, nook: 0, wallpaper: "stripes".into(), floor: "planks".into(), lamp: true }));
        // A room saved by 7.x is the living room, and 7.x still finds its look and furniture.
        let seven = House::from_json(&json!({"wallpaper": "dots", "floor": "tiles", "lamp": false, "furniture": [{"kind": "plant"}]}));
        assert_eq!((seven.styles[0].wallpaper.as_str(), seven.styles.len(), seven.furniture[0].room), ("dots", ROOMS.len(), 0));
        assert_eq!((v["wallpaper"].as_str(), v["lamp"].as_bool(), v["room"].as_str()), (Some("dots"), Some(false), Some("kitchen")));
        // Other pets never inherit Kylie's room; an emptied house stays empty.
        assert!(resolve(2, &json!({}), "plant").furniture.is_empty());
        let mut empty = old.clone();
        empty.furniture.clear();
        assert!(resolve(1, &empty.to_json(), "plant").furniture.is_empty());
    }

    #[test]
    fn designs_persist_and_stale_edits_do_not_replace_new_furniture() {
        let store = crate::game::test_store("house_design");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        cfg.set_bool("pet.sound_enabled", false);
        crate::game::ensure_kylie(&cfg, &store);
        cfg.set_str("room.items", "plant,lamp");
        let base = view(&cfg, &store, 1).unwrap().room;
        let mut draft = base.clone();
        draft.furniture[0].transform = furniture::Transform::new(-43, 125);
        move_piece(&mut draft.furniture[0], [1., 0.]);
        assert_eq!(layout_point(&draft.furniture[0], 0), [1., 0.]);
        draft.style_mut().light = 27;
        draft.style_mut().nook = 1;
        assert_eq!(load(&cfg, &store, 1), base);
        assert!(apply_design(&cfg, &store, 1, &base, &draft));
        assert_eq!(load(&cfg, &store, 1), draft);
        assert!(!apply_design(&cfg, &store, 1, &base, &base));
        assert!(apply_design(&cfg, &store, 1, &draft, &base));
        assert_eq!(load(&cfg, &store, 1), base);
        cfg.set_str("room.items", "plant,lamp,toy_box");
        assert!(!apply_design(&cfg, &store, 1, &base, &draft));
        assert_eq!(load(&cfg, &store, 1).placed("toy_box"), 1);
        assert!(use_piece(&cfg, &store, "plant").is_some());
        assert!(view(&cfg, &store, 1).unwrap().switches.contains("plant"));
        assert!(piece_on(&cfg, &store, "plant"));
        assert!(use_piece(&cfg, &store, "home:plant").is_none());
    }

    #[test]
    fn light_and_fittings_are_visible_and_local_to_the_room() {
        let mut h = House::from_json(&json!({}));
        let draw = |h: &House| {
            let mut pm = Pixmap::new(960, STRIP_H as u32).unwrap();
            draw_backdrop(&mut Canvas::new(&mut pm), 960., h, true, ActiveTheme::Summer);
            pm
        };
        let original = draw(&h);
        h.style_mut().light = 95;
        let bright = draw(&h);
        assert_ne!(bright.data(), original.data());
        h.style_mut().nook = 1;
        let fire = draw(&h);
        h.style_mut().nook = 2;
        let bench = draw(&h);
        assert_ne!(fire.data(), bright.data());
        assert_ne!(bench.data(), bright.data());
        assert_ne!(fire.data(), bench.data());
        h.room = 1;
        assert_eq!((h.style().nook, h.style().light), (0, 60));
    }

    #[test]
    fn load_migrates_once_and_keeps_room_items() {
        let store = crate::game::test_store("house");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        cfg.set_str("room.items", "plant:10:20,toy_box");
        assert_eq!(load(&cfg, &store, 1).furniture.len(), 2);
        update(&cfg, &store, 1, |h| h.furniture.retain(|f| f.kind != "plant"));
        assert_eq!(load(&cfg, &store, 1).furniture, vec![Placed { transform: Default::default(), kind: "toy_box".into(), pos: None, room: 0 }]);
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
        assert_eq!(h.furniture, vec![Placed { transform: Default::default(), kind: "home:rug".into(), pos: None, room: 0 }]);
    }

    #[test]
    fn rooms_keep_their_own_furniture() {
        let store = crate::game::test_store("house_rooms");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        for id in ["t10_topf", "g06_teppich"] {
            assert!(Story::new(&store, "main").reward(id, "furniture") && set_placed(&cfg, &store, 1, id, true));
        }
        let window = |kind: &str, x: i32, room: usize| {
            let mut f = Furniture::new(kind, x, 5, false, "main".into());
            f.room = room;
            f
        };
        assert!(enter(&cfg, &store, 1, 2) && !enter(&cfg, &store, 1, 9));
        assert!(desktop_room(&cfg, &store).is_empty(), "a new room is empty");
        // Placing the only copy again fetches it from the other room.
        assert!(set_placed(&cfg, &store, 1, "t10_topf", true) && !set_placed(&cfg, &store, 1, "t10_topf", true));
        assert_eq!(desktop_room(&cfg, &store).iter().map(|p| p.kind.as_str()).collect::<Vec<_>>(), ["t10_topf"]);
        assert!(!save_positions(&cfg, &store, &[window("t10_topf", 7, 0)]), "a window of the old room");
        assert!(save_positions(&cfg, &store, &[window("t10_topf", 7, 2)]));
        assert!(enter(&cfg, &store, 1, 0));
        let h = load(&cfg, &store, 1);
        assert_eq!(h.here().map(|p| (p.kind.as_str(), p.pos)).collect::<Vec<_>>(), [("g06_teppich", None)]);
        assert_eq!(h.furniture.iter().find(|p| p.kind == "t10_topf").unwrap().pos, Some((7, 5)));
        // Every room and hour can be drawn, and no two rooms look alike.
        let mut seen = std::collections::HashSet::new();
        for room in 0..ROOMS.len() {
            let mut view = view(&cfg, &store, 1).unwrap();
            view.room.room = room;
            let pm = picture(&view, "cat_mochi", "", 1.0, None, ActiveTheme::Spring, "").unwrap();
            if let Ok(dir) = std::env::var("DESKTOPCAT_SHEET") {
                std::fs::write(format!("{dir}/room{room}.png"), pm.encode_png().unwrap()).unwrap();
            }
            assert!(seen.insert(pm.data().to_vec()));
        }
    }

    #[test]
    fn the_sky_follows_clock_and_season() {
        let sky = |month, hour| Sky { hour, month, moon: 0.5 };
        assert!(sky(12, 17.0).night() && !sky(6, 17.0).night() && sky(6, 23.0).night() && !sky(1, 12.0).night());
        let red = |s: Sky| s.colors(false).1 .0 as i32 - s.colors(false).1 .2 as i32;
        assert!(red(sky(6, 5.2)) > 60 && red(sky(6, 13.0)) < 0 && red(sky(6, 1.0)) < 0, "warm only around sunrise and sunset");
        let day = |y, m, d| Sky::at(chrono::TimeZone::with_ymd_and_hms(&chrono::Local, y, m, d, 12, 0, 0).unwrap()).moon;
        assert!((day(2024, 4, 23) - 0.5).abs() < 0.05, "full moon");
        assert!(day(2024, 4, 8).min(1.0 - day(2024, 4, 8)) < 0.05, "new moon");
        if let Ok(dir) = std::env::var("DESKTOPCAT_SHEET") {
            for (i, (m, h, th, f)) in [(6, 5.3, ActiveTheme::Summer, Fall::None), (6, 13.0, ActiveTheme::Summer, Fall::None), (9, 19.2, ActiveTheme::Autumn, Fall::Leaves), (12, 14.0, ActiveTheme::Winter, Fall::Snow), (4, 23.0, ActiveTheme::Spring, Fall::Petals), (7, 2.0, ActiveTheme::Summer, Fall::None)].into_iter().enumerate() {
                let mut pm = Pixmap::new(480, 300).unwrap();
                let mut c = Canvas::new(&mut pm);
                c.scale(3.0, 3.0);
                draw_outside(&mut c, 160.0, 100.0, th, f, &Sky { hour: h, month: m, moon: 0.15 * i as f32 }, 3.0);
                std::fs::write(format!("{dir}/sky{i}.png"), pm.encode_png().unwrap()).unwrap();
            }
        }
    }

    #[test]
    fn chat_can_name_a_room() {
        for (m, r) in [("geh in die Küche", 2), ("Ab auf den Balkon!", 4), ("go upstairs", 3), ("Kylie, komm ins Schlafzimmer", 1), ("go to the living room", 0)] {
            assert_eq!(parse_room(m), Some(r), "{m}");
        }
        for m in ["ich geh in die Küche", "geh in die Küche?", "Küche", "was ist oben", "go to the kitchen or the bedroom", "die Küche ist oben"] {
            assert_eq!(parse_room(m), None, "{m}");
        }
    }

    #[test]
    fn home_and_outside_invitations() {
        for prefix in ["Lass nach", "Lass uns nach"] {
            assert_eq!(parse_chat_intent(&format!("{prefix} Hause gehen!")), Some(true));
            assert_eq!(parse_chat_intent(&format!("{prefix} draußen gehen.")), Some(false));
            assert_eq!(parse_chat_intent(&format!("{prefix} draussen gehen")), Some(false));
            assert_eq!(parse_chat_intent(&format!("{prefix} Hause gehen?")), None);
        }
        assert_eq!(parse_chat_intent("Lass nicht nach Hause gehen"), None);
        assert_eq!(parse_chat_intent("Mir ist kalt. Lass uns nach Hause gehen."), Some(true));
        assert_eq!(parse_chat_intent("Ich friere, geh nicht raus!"), None);
        assert_eq!(parse_chat_intent("Mir ist kalt. Lass uns nach Hause gehen?"), None);
        assert_eq!(parse_chat_intent("Lass nicht nach draußen gehen"), None);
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
