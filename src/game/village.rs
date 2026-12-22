//! "Drüben" (8.0), the village across the river: garden, fishing, kitchen, café, train, fair, band,
//! festivals and dreams. Cozy rules: nothing withers, runs out or is lost while the player is away,
//! and nobody has to leave the desktop for any of it.
//!
//! State lives in `stats` (`village:…`), goods in the shared pantry, keepsakes as story furniture
//! (`item:<id>`). Everything that hands out or uses up something is one transaction.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Datelike, Local, TimeZone, Timelike};
use rusqlite::{params, OptionalExtension};

use super::shop::{Item, Kind};
use super::{goals, money};
use crate::dialogs::{bi, is_en};
use crate::memory_store::MemoryStore;
use crate::story::Story;

type Two = (&'static str, &'static str);

const fn ware(id: &'static str, de: &'static str, en: &'static str, icon: &'static str, price: i64) -> Item {
    Item { id, de, en, icon, price, kind: Kind::Ware, effect: (0.0, 0.0), months: &[] }
}
const fn dish(id: &'static str, de: &'static str, en: &'static str, icon: &'static str, price: i64, effect: (f64, f64)) -> Item {
    Item { id, de, en, icon, price, kind: Kind::Food, effect, months: &[] }
}

/// Goods of the village. Not part of `shop::CATALOG`: daily offers, absence shopping and travel
/// gifts keep working with the shop's own goods only.
pub const GOODS: &[Item] = &[
    ware("ware:carrot", "Karotte", "Carrot", "🥕", 2),
    ware("ware:potato", "Kartoffel", "Potato", "🥔", 2),
    ware("ware:tomato", "Tomate", "Tomato", "🍅", 3),
    ware("ware:strawberry", "Erdbeere", "Strawberry", "🍓", 4),
    ware("ware:pumpkin", "Kürbis", "Pumpkin", "🎃", 6),
    ware("ware:catnip", "Katzenminze", "Catnip", "🌿", 3),
    ware("ware:flour", "Mehl", "Flour", "🌾", 2),
    ware("ware:egg", "Ei", "Egg", "🥚", 2),
    ware("ware:cheese", "Käse", "Cheese", "🧀", 3),
    ware("ware:honey", "Honig", "Honey", "🍯", 4),
    ware("ware:herbs", "Kräuter", "Herbs", "🍀", 2),
    ware("ware:rice", "Reis", "Rice", "🍚", 2),
    ware("fish:silver", "Silberling", "Silverling", "🐟", 4),
    ware("fish:perch", "Streifenbarsch", "Striped perch", "🐠", 5),
    ware("fish:blossom", "Blütenkarpfen", "Blossom carp", "🐟", 7),
    ware("fish:sun", "Sonnenbarsch", "Sunfish", "🐠", 7),
    ware("fish:leaf", "Blattforelle", "Leaf trout", "🐟", 7),
    ware("fish:ice", "Eisstint", "Ice smelt", "🐟", 7),
    ware("fish:moon", "Mondfisch", "Moonfish", "🐡", 9),
    ware("fish:star", "Sternenaal", "Star eel", "🐡", 14),
    dish("dish:pancake", "Pfannkuchen", "Pancakes", "🥞", 8, (35.0, 12.0)),
    dish("dish:grill", "Fisch vom Rost", "Grilled fish", "🍢", 10, (45.0, 14.0)),
    dish("dish:bread", "Kräuterbrot", "Herb bread", "🍞", 7, (35.0, 9.0)),
    dish("dish:omelette", "Käseomelett", "Cheese omelette", "🍳", 9, (40.0, 12.0)),
    dish("dish:potato", "Ofenkartoffel", "Baked potato", "🍠", 9, (45.0, 10.0)),
    dish("dish:fishsoup", "Fischsuppe", "Fish soup", "🍲", 13, (55.0, 16.0)),
    dish("dish:strawcake", "Erdbeerkuchen", "Strawberry cake", "🍰", 14, (35.0, 24.0)),
    dish("dish:pumpkinsoup", "Kürbissuppe", "Pumpkin soup", "🥣", 12, (50.0, 16.0)),
    dish("dish:onigiri", "Reisbällchen", "Rice balls", "🍙", 10, (45.0, 14.0)),
    dish("dish:tea", "Katzenminztee", "Catnip tea", "🍵", 10, (15.0, 24.0)),
    dish("dish:pizza", "Pizza", "Pizza", "🍕", 13, (55.0, 18.0)),
    dish("dish:honeycake", "Honigkuchen", "Honey cake", "🧁", 13, (30.0, 22.0)),
];

pub fn good(id: &str) -> Option<&'static Item> {
    GOODS.iter().find(|i| i.id == id)
}

/// What the market stall sells; the rest is grown, caught or cooked.
pub const MARKET: [&str; 6] = ["ware:flour", "ware:egg", "ware:cheese", "ware:honey", "ware:herbs", "ware:rice"];

// ---------- storage ----------

/// One transaction in the active save. `Err(QueryReturnedNoRows)` inside means "not possible".
fn tx<T>(store: &MemoryStore, f: impl FnOnce(&Story) -> rusqlite::Result<T>) -> Option<T> {
    Story::new(store, store.game_profile().to_string()).tx(f)
}

const NO: rusqlite::Error = rusqlite::Error::QueryReturnedNoRows;

fn need(ok: bool) -> rusqlite::Result<()> {
    if ok { Ok(()) } else { Err(NO) }
}

fn get(t: &Story, key: &str) -> rusqlite::Result<Option<String>> {
    t.q(|db| db.query_row("SELECT value FROM stats WHERE key=?1", [key], |r| r.get(0)).optional())
}

fn num(t: &Story, key: &str) -> rusqlite::Result<i64> {
    Ok(get(t, key)?.and_then(|v| v.parse().ok()).unwrap_or(0))
}

fn set(t: &Story, key: &str, value: &str) -> rusqlite::Result<()> {
    t.q(|db| db.execute("INSERT INTO stats(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [key, value])).map(|_| ())
}

fn add(t: &Story, key: &str, n: i64) -> rusqlite::Result<i64> {
    let v = num(t, key)? + n;
    set(t, key, &v.to_string())?;
    Ok(v)
}

/// First time only.
fn claim(t: &Story, key: &str) -> rusqlite::Result<bool> {
    t.q(|db| db.execute("INSERT OR IGNORE INTO stats(key, value) VALUES (?1, '1')", [key])).map(|n| n == 1)
}

fn put(t: &Story, item: &str, n: i64) -> rusqlite::Result<()> {
    t.q(|db| Ok(money::add_item(db, "shared", item, n))).and_then(|r| r.map_err(|_| NO))
}

fn take(t: &Story, item: &str) -> rusqlite::Result<()> {
    let n = t.q(|db| db.execute("UPDATE inventory SET qty = qty - 1 WHERE owner='shared' AND item=?1 AND qty > 0", [item]))?;
    need(n == 1)
}

fn earn(t: &Story, coins: i64, memo: &str) -> rusqlite::Result<()> {
    t.q(|db| Ok(money::book(db, "cash:1", coins, memo, None))).and_then(|r| r.map_err(|_| NO))
}

fn log(t: &Story, now: f64, text: &str) -> rusqlite::Result<()> {
    t.q(|db| db.execute("INSERT INTO events(ts, pet_id, kind, text) VALUES (?1, 1, 'village', ?2)", params![now, text])).map(|_| ())
}

/// Counts something for the year, for the yearly review.
fn tally(t: &Story, now: f64, what: &str) -> rusqlite::Result<()> {
    set(t, &format!("village:last:{what}"), &now.to_string())?;
    add(t, &format!("year:{}:{what}", when(now).year()), 1).map(|_| ())
}

fn when(now: f64) -> DateTime<Local> {
    Local.timestamp_opt(now as i64, 0).single().unwrap_or_else(Local::now)
}

fn day(now: f64) -> i64 {
    when(now).date_naive().num_days_from_ce() as i64
}

/// Small deterministic dice for things that must not change while a page is open.
fn dice(a: u64, b: u64) -> u64 {
    let mut x = a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.wrapping_add(0x632B_E59B_D9B4_E019);
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^ (x >> 27)
}

/// Everything the pages show, read in three queries.
#[derive(Default)]
pub struct Look {
    stats: HashMap<String, String>,
    goods: HashMap<String, i64>,
    pieces: HashSet<String>,
}

impl Look {
    pub fn new(store: &MemoryStore) -> Self {
        Look {
            stats: store.all_stats(),
            goods: money::items(store, "shared").into_iter().collect(),
            pieces: Story::new(store, store.game_profile().to_string()).keys_with_prefix("item:").into_iter().map(|(k, _)| k[5..].to_string()).collect(),
        }
    }

    fn num(&self, key: &str) -> i64 {
        self.stats.get(key).and_then(|v| v.parse().ok()).unwrap_or(0)
    }

    pub fn stock(&self, item: &str) -> i64 {
        self.goods.get(item).copied().unwrap_or(0)
    }

    pub fn has_piece(&self, id: &str) -> bool {
        self.pieces.contains(id)
    }

    pub fn bed(&self, i: usize) -> Option<Bed> {
        Bed::parse(self.stats.get(&bed_key(i))?)
    }

    pub fn caught(&self, id: &str) -> i64 {
        self.num(&format!("village:fish:{id}"))
    }

    pub fn knows(&self, r: &Recipe) -> bool {
        r.known || self.stats.contains_key(&format!("village:recipe:{}", r.dish))
    }

    /// The goods a recipe would use, or None while something is missing.
    pub fn ingredients(&self, r: &Recipe) -> Option<Vec<&'static str>> {
        r.needs
            .iter()
            .map(|n| match *n {
                // Any fish: the one there is most of.
                "fish:" => GOODS.iter().filter(|g| g.id.starts_with("fish:")).map(|g| (self.stock(g.id), g.id)).filter(|f| f.0 > 0).max_by_key(|f| f.0).map(|f| f.1),
                n => (self.stock(n) > 0).then_some(n),
            })
            .collect()
    }

    pub fn hearts(&self, guest: usize) -> i64 {
        REGULARS.get(guest).map_or(0, |r| self.num(&format!("village:heart:{}", r.id)))
    }

    pub fn rides(&self, stop: usize) -> i64 {
        STOPS.get(stop).map_or(0, |s| self.num(&format!("village:rides:{}", s.id)))
    }

    pub fn train_waits(&self, now: f64) -> bool {
        self.num("village:ride_day") != day(now)
    }

    pub fn tickets(&self) -> i64 {
        self.num("village:tickets")
    }

    pub fn paid_rounds_left(&self, now: f64) -> i64 {
        (PAID_ROUNDS - self.num(&format!("village:fair:{}", day(now)))).max(0)
    }

    pub fn dreamed(&self, id: &str) -> i64 {
        self.num(&format!("village:dream:{id}"))
    }
}

// ---------- garden ----------

pub const BEDS: usize = 6;
/// (good, hours until ripe, how many)
pub const CROPS: [(&str, f64, i64); 6] = [
    ("ware:catnip", 2.0, 2),
    ("ware:carrot", 3.0, 3),
    ("ware:tomato", 5.0, 3),
    ("ware:strawberry", 6.0, 4),
    ("ware:potato", 8.0, 4),
    ("ware:pumpkin", 14.0, 2),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bed {
    pub crop: usize,
    pub planted: f64,
    pub ripe: f64,
    pub watered: bool,
}

impl Bed {
    fn parse(s: &str) -> Option<Bed> {
        let f: Vec<&str> = s.split('|').collect();
        let [crop, planted, ripe, watered] = f[..] else { return None };
        Some(Bed { crop: crop.parse().ok().filter(|c| *c < CROPS.len())?, planted: planted.parse().ok()?, ripe: ripe.parse().ok()?, watered: watered == "1" })
    }
    fn text(&self) -> String {
        format!("{}|{}|{}|{}", self.crop, self.planted, self.ripe, self.watered as u8)
    }
    /// 0.0 = seed, 1.0 = ripe. Ripe stays ripe.
    pub fn progress(&self, now: f64) -> f64 {
        ((now - self.planted) / (self.ripe - self.planted).max(1.0)).clamp(0.0, 1.0)
    }
}

fn bed_key(i: usize) -> String {
    format!("village:bed:{i}")
}

pub fn plant(store: &MemoryStore, i: usize, crop: usize, now: f64) -> bool {
    tx(store, |t| {
        need(i < BEDS && crop < CROPS.len() && get(t, &bed_key(i))?.and_then(|s| Bed::parse(&s)).is_none())?;
        set(t, &bed_key(i), &Bed { crop, planted: now, ripe: now + CROPS[crop].1 * 3600.0, watered: false }.text())
    })
    .is_some()
}

/// Once per plant: a quarter of the time still left is saved.
pub fn water(store: &MemoryStore, i: usize, now: f64) -> bool {
    tx(store, |t| {
        let mut b = get(t, &bed_key(i))?.and_then(|s| Bed::parse(&s)).ok_or(NO)?;
        need(!b.watered && b.ripe > now)?;
        b.watered = true;
        b.ripe -= (b.ripe - now) * 0.25;
        set(t, &bed_key(i), &b.text())
    })
    .is_some()
}

pub fn harvest(store: &MemoryStore, i: usize, now: f64) -> Option<(&'static Item, i64)> {
    tx(store, |t| {
        let b = get(t, &bed_key(i))?.and_then(|s| Bed::parse(&s)).ok_or(NO)?;
        need(b.progress(now) >= 1.0)?;
        let (id, _, n) = CROPS[b.crop];
        let n = n + (dice(b.planted as u64, i as u64) % 2) as i64;
        put(t, id, n)?;
        set(t, &bed_key(i), "")?;
        tally(t, now, "harvest")?;
        let it = good(id).ok_or(NO)?;
        if claim(t, &format!("village:grown:{id}"))? {
            log(t, now, &if is_en() { format!("🌱 First harvest: {} {}", it.icon, it.en) } else { format!("🌱 Erste Ernte: {} {}", it.icon, it.de) })?;
        }
        Ok((it, n))
    })
}

// ---------- fishing ----------

pub struct Bite {
    pub id: &'static str,
    /// Empty = all year.
    pub months: &'static [u32],
    /// Only between these hours (may wrap over midnight).
    pub hours: Option<(u32, u32)>,
    pub weight: u32,
    pub hint: Two,
}

/// Fish and finds. `find:*` go into the book, not into the basket.
pub const BITES: [Bite; 11] = [
    Bite { id: "fish:silver", months: &[], hours: None, weight: 10, hint: ("Immer da, immer neugierig.", "Always around, always curious.") },
    Bite { id: "fish:perch", months: &[], hours: None, weight: 8, hint: ("Mag Streifen und Schatten.", "Likes stripes and shade.") },
    Bite { id: "fish:blossom", months: &[3, 4, 5], hours: None, weight: 7, hint: ("Kommt, wenn Blüten auf dem Wasser treiben.", "Comes when petals drift on the water.") },
    Bite { id: "fish:sun", months: &[6, 7, 8], hours: Some((9, 19)), weight: 7, hint: ("An langen, warmen Tagen.", "On long, warm days.") },
    Bite { id: "fish:leaf", months: &[9, 10, 11], hours: None, weight: 7, hint: ("Tarnt sich zwischen bunten Blättern.", "Hides among colourful leaves.") },
    Bite { id: "fish:ice", months: &[12, 1, 2], hours: None, weight: 7, hint: ("Liebt eiskaltes Wasser.", "Loves ice-cold water.") },
    Bite { id: "fish:moon", months: &[], hours: Some((20, 6)), weight: 6, hint: ("Schwimmt nur im Mondlicht.", "Only swims in moonlight.") },
    Bite { id: "fish:star", months: &[], hours: Some((22, 4)), weight: 2, hint: ("Selten, spät in der Nacht.", "Rare, late at night.") },
    Bite { id: "find:shell", months: &[], hours: None, weight: 3, hint: ("Glitzert im Sand.", "Glitters in the sand.") },
    Bite { id: "find:boot", months: &[], hours: None, weight: 1, hint: ("Den vermisst bestimmt jemand.", "Somebody must be missing this.") },
    Bite { id: "find:bottle", months: &[], hours: None, weight: 2, hint: ("Da steckt ein Zettel drin.", "There is a note inside.") },
];

pub const NOTES: [Two; 6] = [
    ("„Falls du das liest: Das Wasser war heute wunderbar.“", "“If you are reading this: the water was lovely today.”"),
    ("„Gesucht: ein linker Stiefel. Belohnung: der rechte.“", "“Wanted: one left boot. Reward: the right one.”"),
    ("„Ich habe den ganzen Tag nichts getan. Es war herrlich.“", "“I did nothing all day. It was glorious.”"),
    ("„Der Mond hat hier gebadet. Ich habe es gesehen.“", "“The moon took a bath here. I saw it.”"),
    ("„Wer auch immer du bist: Du machst das gut.“", "“Whoever you are: you are doing fine.”"),
    ("„Bitte zurückwerfen. Die Flasche reist noch.“", "“Please throw back. This bottle is still travelling.”"),
];

/// So many fish a day stay in the basket; any more are let go again.
pub const BASKET: i64 = 12;

pub fn find_name(id: &str) -> (&'static str, &'static str) {
    match id {
        "find:shell" => ("🐚", bi("Muschel", "Shell")),
        "find:boot" => ("👢", bi("Alter Stiefel", "Old boot")),
        "find:bottle" => ("🍾", bi("Flaschenpost", "Message in a bottle")),
        _ => good(id).map_or(("🐟", ""), |i| (i.icon, i.name())),
    }
}

fn here_now(b: &Bite, now: f64) -> bool {
    let d = when(now);
    let h = d.hour();
    (b.months.is_empty() || b.months.contains(&d.month()))
        && b.hours.is_none_or(|(a, z)| if a <= z { (a..z).contains(&h) } else { h >= a || h < z })
}

/// Who takes the bait; `roll` is any random number.
pub fn bite(now: f64, roll: u32) -> &'static Bite {
    let all: Vec<&Bite> = BITES.iter().filter(|b| here_now(b, now)).collect();
    let mut n = roll % all.iter().map(|b| b.weight).sum::<u32>();
    for b in &all {
        if n < b.weight {
            return b;
        }
        n -= b.weight;
    }
    all[0]
}

pub struct Catch {
    pub first: bool,
    /// False: the basket was full, it swam off again.
    pub kept: bool,
    pub note: Option<Two>,
}

pub fn land(store: &MemoryStore, id: &str, now: f64) -> Option<Catch> {
    tx(store, |t| {
        need(BITES.iter().any(|b| b.id == id))?;
        let n = add(t, &format!("village:fish:{id}"), 1)?;
        let mut kept = false;
        if id.starts_with("fish:") {
            kept = add(t, &format!("village:basket:{}", day(now)), 1)? <= BASKET;
            if kept {
                put(t, id, 1)?;
            }
            tally(t, now, "fish")?;
        }
        if n == 1 {
            let (icon, name) = find_name(id);
            log(t, now, &format!("🎣 {} {icon} {name}", bi("Zum ersten Mal am Strand gefunden:", "Found at the beach for the first time:")))?;
        }
        Ok(Catch { first: n == 1, kept, note: (id == "find:bottle").then(|| NOTES[(n - 1) as usize % NOTES.len()]) })
    })
}

// ---------- kitchen ----------

pub struct Recipe {
    pub dish: &'static str,
    /// `fish:` stands for any fish.
    pub needs: &'static [&'static str],
    pub known: bool,
    pub hint: Two,
}

pub const RECIPES: [Recipe; 12] = [
    Recipe { dish: "dish:pancake", needs: &["ware:flour", "ware:egg"], known: true, hint: ("", "") },
    Recipe { dish: "dish:grill", needs: &["fish:", "ware:herbs"], known: true, hint: ("", "") },
    Recipe { dish: "dish:bread", needs: &["ware:flour", "ware:herbs"], known: true, hint: ("", "") },
    Recipe { dish: "dish:omelette", needs: &["ware:egg", "ware:cheese"], known: true, hint: ("", "") },
    Recipe { dish: "dish:potato", needs: &["ware:potato", "ware:cheese"], known: true, hint: ("", "") },
    Recipe { dish: "dish:fishsoup", needs: &["fish:", "ware:carrot", "ware:herbs"], known: false, hint: ("Etwas vom Strand, etwas Oranges, etwas Grünes.", "Something from the beach, something orange, something green.") },
    Recipe { dish: "dish:strawcake", needs: &["ware:strawberry", "ware:flour", "ware:egg"], known: false, hint: ("Pfannkuchen, aber mit rotem Hut.", "Pancakes, but with a red hat.") },
    Recipe { dish: "dish:pumpkinsoup", needs: &["ware:pumpkin", "ware:herbs"], known: false, hint: ("Der Größte aus dem Beet und ein paar Kräuter.", "The biggest one from the garden and some herbs.") },
    Recipe { dish: "dish:onigiri", needs: &["ware:rice", "fish:"], known: false, hint: ("Weiße Körner halten einen Fisch im Arm.", "White grains hugging a fish.") },
    Recipe { dish: "dish:tea", needs: &["ware:catnip", "ware:honey"], known: false, hint: ("Kylies Lieblingskraut, aber süß.", "Kylie’s favourite herb, but sweet.") },
    Recipe { dish: "dish:pizza", needs: &["ware:flour", "ware:tomato", "ware:cheese"], known: false, hint: ("Rund, rot und sehr beliebt.", "Round, red and very popular.") },
    Recipe { dish: "dish:honeycake", needs: &["ware:flour", "ware:egg", "ware:honey"], known: false, hint: ("Was Bienen zum Geburtstag backen.", "What bees bake for birthdays.") },
];

fn learn(t: &Story, dish: &str) -> rusqlite::Result<bool> {
    let fresh = RECIPES.iter().any(|r| r.dish == dish && !r.known);
    Ok(fresh && claim(t, &format!("village:recipe:{dish}"))?)
}

fn cook_in(t: &Story, r: &Recipe, uses: &[&str], now: f64) -> rusqlite::Result<bool> {
    for u in uses {
        take(t, u)?;
    }
    put(t, r.dish, 1)?;
    tally(t, now, "dish")?;
    let first = claim(t, &format!("village:cooked:{}", r.dish))?;
    if first {
        let it = good(r.dish).ok_or(NO)?;
        log(t, now, &if is_en() { format!("🍳 Cooked for the first time: {} {}", it.icon, it.en) } else { format!("🍳 Zum ersten Mal gekocht: {} {}", it.icon, it.de) })?;
    }
    Ok(first)
}

/// Cooks a known recipe. `Some(true)` = for the first time.
pub fn cook(store: &MemoryStore, dish: &str, now: f64) -> Option<bool> {
    let look = Look::new(store);
    let r = RECIPES.iter().find(|r| r.dish == dish).filter(|r| look.knows(r))?;
    let uses = look.ingredients(r)?;
    tx(store, |t| cook_in(t, r, &uses, now))
}

/// Tries a handful of goods. Finds a recipe or uses up nothing at all.
pub fn try_out(store: &MemoryStore, picked: &[&str], now: f64) -> Option<(&'static Recipe, bool)> {
    let class = |g: &str| if g.starts_with("fish:") { "fish:".to_string() } else { g.to_string() };
    let mut have: Vec<String> = picked.iter().map(|g| class(g)).collect();
    have.sort();
    let r = RECIPES.iter().find(|r| {
        let mut want: Vec<String> = r.needs.iter().map(|s| s.to_string()).collect();
        want.sort();
        want == have
    })?;
    tx(store, |t| {
        let new = learn(t, r.dish)?;
        cook_in(t, r, picked, now)?;
        Ok((r, new))
    })
}

// ---------- café ----------

pub struct Regular {
    pub id: &'static str,
    pub name: Two,
    pub look: &'static str,
    pub teaches: &'static str,
    /// Shown with 1, 3 and 6 hearts.
    pub tales: [Two; 3],
}

pub const REGULARS: [Regular; 6] = [
    Regular {
        id: "nebel", name: ("Frau Nebel", "Mrs Mist"), teaches: "dish:fishsoup",
        look: "custom~cat~3C4048.A9B2BF.F4F6F8.7FB0A0.5E6B8C~stripes~7C8796~",
        tales: [
            ("Frau Nebel sitzt immer am Fenster. „Damit der Nebel weiß, wo er mich abholen soll.“", "Mrs Mist always sits by the window. “So the fog knows where to pick me up.”"),
            ("Früher war sie Leuchtturmwärterin. Das Licht hat sie behalten. Es steht als Nachtlampe neben ihrem Bett.", "She used to keep the lighthouse. She kept the light, too: it is now the lamp beside her bed."),
            ("Heute hat sie zum ersten Mal zwei Stühle an ihren Tisch gerückt. „Einer ist für Kylie“, sagt sie und schaut ganz schnell aus dem Fenster.", "Today she put two chairs at her table for the first time. “One is for Kylie,” she says, and quickly looks out of the window."),
        ],
    },
    Regular {
        id: "knopf", name: ("Herr Knopf", "Mr Button"), teaches: "dish:pizza",
        look: "custom~dog~4A3426.D9B48A.FFF4E2.C0504D~patch~8F6240~",
        tales: [
            ("Herr Knopf repariert Jacken. An seiner eigenen fehlt seit Jahren ein Knopf. „Berufsgeheimnis.“", "Mr Button mends coats. His own has been missing a button for years. “Trade secret.”"),
            ("Den fehlenden Knopf hat er verschenkt, an jemanden, der dringend etwas zum Festhalten brauchte.", "He gave the missing button away, to somebody who badly needed something to hold on to."),
            ("Er legt einen kleinen Knopf neben Kylies Tasse. „Zum Festhalten. Man weiß ja nie.“", "He puts a little button next to Kylie’s cup. “To hold on to. You never know.”"),
        ],
    },
    Regular {
        id: "juni", name: ("Juni", "June"), teaches: "dish:strawcake",
        look: "custom~bunny~4B3A33.F6DDB8.FF9FB2~spots~D9A877~",
        tales: [
            ("Juni zählt Erdbeeren im Schlaf. Sie kommt nie weiter als bis vier.", "June counts strawberries in her sleep. She never gets past four."),
            ("Bei fünf wacht sie jedes Mal auf, weil sie die fünfte essen will.", "At five she always wakes up, because she wants to eat the fifth."),
            ("„Gestern bin ich bis sechs gekommen“, flüstert sie. „Du warst im Traum und hast mir deine gegeben.“", "“Yesterday I got to six,” she whispers. “You were in my dream and gave me yours.”"),
        ],
    },
    Regular {
        id: "torf", name: ("Torf", "Peat"), teaches: "dish:pumpkinsoup",
        look: "custom~dog~2E2722.6E5646.C9B39A.5F8A56~none~4A3A30~",
        tales: [
            ("Torf redet wenig und gräbt viel. Seine Kürbisse haben alle einen Vornamen.", "Peat says little and digs a lot. All his pumpkins have first names."),
            ("Der größte heißt Gisela. Für Gisela summt er abends, damit sie gut wächst.", "The biggest one is called Gisela. In the evening he hums to her, so she grows well."),
            ("Er hat ein neues Beet angelegt. Auf dem Schild steht „Kylie“. Mehr sagt er dazu nicht.", "He has dug a new bed. The sign says “Kylie”. That is all he has to say about it."),
        ],
    },
    Regular {
        id: "sira", name: ("Sira", "Sira"), teaches: "dish:onigiri",
        look: "custom~fox~3A1D12.D9713C.FFF3E2.2A1710.4C9BE8~none~8A3F1E~",
        tales: [
            ("Sira kennt jeden Fahrplan auswendig und ist trotzdem noch nie irgendwo hingefahren.", "Sira knows every timetable by heart and has still never been anywhere."),
            ("Sie hat einen gepackten Koffer. Drin ist nur Proviant. Der wird jeden Sonntag frisch gemacht.", "She has a packed suitcase. There is only food in it. She makes it fresh every Sunday."),
            ("Heute ist sie eine Station weit gefahren. Eine ganze. Sie hat Kylie den Fahrschein mitgebracht.", "Today she rode one stop. A whole one. She brought Kylie the ticket."),
        ],
    },
    Regular {
        id: "distel", name: ("Oma Distel", "Granny Thistle"), teaches: "dish:tea",
        look: "custom~cat~4A3B45.E9DCE6.FFFFFF.9A7BC0.7BA36A~spots~C3A6C9~",
        tales: [
            ("Oma Distel strickt Socken für Stuhlbeine. „Die frieren doch auch.“", "Granny Thistle knits socks for chair legs. “They get cold as well.”"),
            ("Alle Stühle im Café tragen jetzt Socken. Seitdem quietscht hier niemand mehr.", "Every chair in the café now wears socks. Nobody squeaks in here any more."),
            ("Sie hat vier winzige Socken fertig, in Weiß, Orange und zweimal gestreift. „Rate mal, wem die passen.“", "She has finished four tiny socks: white, orange and two striped ones. “Guess who they fit.”"),
        ],
    },
];

#[derive(Debug, Clone, PartialEq)]
pub struct Order {
    pub guest: usize,
    pub dish: &'static str,
    pub served: bool,
}

/// How many of the three tales that many hearts have opened.
pub fn tales(hearts: i64) -> usize {
    [1, 3, 6].iter().filter(|n| hearts >= **n).count()
}

fn parse_orders(s: &str, today: i64) -> Option<Vec<Order>> {
    let (d, rest) = s.split_once('|')?;
    if d.parse() != Ok(today) {
        return None;
    }
    rest.split(',')
        .map(|o| {
            let f: Vec<&str> = o.split('/').collect();
            let [g, dish, served] = f[..] else { return None };
            Some(Order { guest: g.parse().ok().filter(|g| *g < REGULARS.len())?, dish: RECIPES.iter().find(|r| r.dish == dish)?.dish, served: served == "1" })
        })
        .collect()
}

fn write_orders(t: &Story, today: i64, all: &[Order]) -> rusqlite::Result<()> {
    let list: Vec<String> = all.iter().map(|o| format!("{}/{}/{}", o.guest, o.dish, o.served as u8)).collect();
    set(t, "village:cafe", &format!("{today}|{}", list.join(",")))
}

/// Today's two guests. Their wishes are fixed at the first look, from recipes the player knows.
pub fn orders(store: &MemoryStore, now: f64) -> Vec<Order> {
    let today = day(now);
    if let Some(o) = store.get_stat("village:cafe").and_then(|s| parse_orders(&s, today)) {
        return o;
    }
    let look = Look::new(store);
    let known: Vec<&str> = RECIPES.iter().filter(|r| look.knows(r)).map(|r| r.dish).collect();
    tx(store, |t| {
        if let Some(o) = get(t, "village:cafe")?.and_then(|s| parse_orders(&s, today)) {
            return Ok(o);
        }
        // Every regular comes by every third day; the pairs change from round to round.
        let round = today.div_euclid(3) as u64;
        let n = REGULARS.len();
        let first = (today.rem_euclid(3)) as usize * 2;
        let shift = dice(round, 7) as usize % n;
        let step = if dice(round, 11) % 2 == 0 { 1 } else { 5 };
        let who = |i: usize| (i * step + shift) % n;
        let a = dice(today as u64, 1) as usize % known.len();
        let b = (a + 1 + dice(today as u64, 2) as usize % (known.len() - 1)) % known.len();
        let list: Vec<Order> = [(who(first), a), (who(first + 1), b)].into_iter().map(|(guest, d)| Order { guest, dish: known[d], served: false }).collect();
        write_orders(t, today, &list)?;
        Ok(list)
    })
    .unwrap_or_default()
}

pub struct Served {
    pub coins: i64,
    pub hearts: i64,
    pub tale: Option<Two>,
    pub recipe: Option<&'static str>,
}

pub fn serve(store: &MemoryStore, slot: usize, now: f64) -> Option<Served> {
    let mut list = orders(store, now);
    let o = list.get(slot).filter(|o| !o.served)?.clone();
    let r = &REGULARS[o.guest];
    let it = good(o.dish)?;
    tx(store, |t| {
        // Read again inside the transaction: two windows can't serve the same wish twice.
        need(get(t, "village:cafe")?.and_then(|s| parse_orders(&s, day(now))).is_some_and(|l| l == list))?;
        take(t, o.dish)?;
        list[slot].served = true;
        write_orders(t, day(now), &list)?;
        let coins = it.price;
        earn(t, coins, "Café Drüben")?;
        let hearts = add(t, &format!("village:heart:{}", r.id), 1)?;
        let tale = [1, 3, 6].iter().position(|n| *n == hearts).map(|i| r.tales[i]);
        let recipe = if hearts == 1 && learn(t, r.teaches)? { Some(r.teaches) } else { None };
        tally(t, now, "guest")?;
        if let Some((de, en)) = tale {
            log(t, now, &format!("☕ {}: {}", bi(r.name.0, r.name.1), bi(de, en)))?;
        }
        Ok(Served { coins, hearts, tale, recipe })
    })
}

// ---------- train ----------

pub struct Stop {
    pub id: &'static str,
    pub souvenir: &'static str,
    pub icon: &'static str,
    pub name: Two,
    pub tales: [Two; 3],
}

pub const STOPS: [Stop; 6] = [
    Stop { id: "sea", souvenir: "s_muschel", icon: "🌊", name: ("Ans Meer", "To the sea"), tales: [
        ("Kylie hat jede Welle einzeln begrüßt. Zurück waren alle nass.", "Kylie greeted every single wave. Everyone was wet on the way back."),
        ("Eine Möwe wollte das Brötchen. Es wurde ein geteiltes Brötchen.", "A seagull wanted the bun. It became a shared bun."),
        ("Im Sand liegt jetzt eine Katze aus Sand. Sie hat sehr gute Ohren.", "There is now a cat made of sand on the beach. It has excellent ears."),
    ] },
    Stop { id: "peaks", souvenir: "s_kuckuck", icon: "⛰", name: ("In die Berge", "To the mountains"), tales: [
        ("Oben hat Kylie „Miau“ gerufen. Der Berg hat dreimal geantwortet.", "At the top Kylie said “meow”. The mountain answered three times."),
        ("Eine Ziege hat den Wanderweg erklärt. Es war ihr eigener.", "A goat explained the hiking trail. It was her own."),
        ("Der Kakao auf der Hütte hatte eine Sahnehaube, so hoch wie der Gipfel.", "The cocoa at the hut had whipped cream as high as the peak."),
    ] },
    Stop { id: "woods", souvenir: "s_pilz", icon: "🌲", name: ("In den Wald", "To the forest"), tales: [
        ("Der Wald war so leise, dass man die Pilze wachsen hörte.", "The forest was so quiet that you could hear the mushrooms grow."),
        ("Kylie hat einen Stock gefunden. Den besten. Er durfte leider nicht in den Zug.", "Kylie found a stick. The best one. Sadly it was not allowed on the train."),
        ("Ein Igel hat den Weg gezeigt. Ganz langsam. Es war der schönste Weg.", "A hedgehog showed the way. Very slowly. It was the prettiest way."),
    ] },
    Stop { id: "city", souvenir: "s_tram", icon: "🏙", name: ("In die Stadt", "To the city"), tales: [
        ("So viele Fenster. In jedem dritten saß eine Katze.", "So many windows. There was a cat in every third one."),
        ("Kylie ist zweimal im Kreis Straßenbahn gefahren, nur wegen der Klingel.", "Kylie rode the tram around twice, just for the bell."),
        ("Im Museum hing ein Bild mit einem Fisch. Dort wurde lange geschwiegen.", "There was a painting of a fish in the museum. A long silence was held there."),
    ] },
    Stop { id: "north", souvenir: "s_nordlicht", icon: "❄", name: ("In den Norden", "To the north"), tales: [
        ("Der Himmel hat getanzt. Kylie hat vorsichtig mitgetanzt.", "The sky danced. Kylie carefully danced along."),
        ("Unter drei Decken sieht man Sterne besonders gut.", "You can see the stars especially well from under three blankets."),
        ("Der Schnee hat unter jeder Pfote anders geknirscht.", "The snow crunched differently under every paw."),
    ] },
    Stop { id: "south", souvenir: "s_kaktus", icon: "☀", name: ("In den Süden", "To the south"), tales: [
        ("Mittags schlafen dort alle. Kylie möchte Bürgermeisterin werden.", "Everyone sleeps at noon there. Kylie would like to be the mayor."),
        ("Der Kaktus wollte nicht gestreichelt werden. Er hat es sehr deutlich gesagt.", "The cactus did not want to be petted. It said so very clearly."),
        ("Eine Orange ist vom Baum gefallen, genau in den Hut.", "An orange fell from the tree, right into the hat."),
    ] },
];

pub struct Ride {
    pub tale: Two,
    pub souvenir: bool,
}

/// One ride a day. The souvenir is packed together with the ticket, so closing the window
/// during the journey loses nothing.
pub fn ride(store: &MemoryStore, stop: usize, now: f64) -> Option<Ride> {
    let s = STOPS.get(stop)?;
    tx(store, |t| {
        need(num(t, "village:ride_day")? != day(now))?;
        set(t, "village:ride_day", &day(now).to_string())?;
        let n = add(t, &format!("village:rides:{}", s.id), 1)?;
        let souvenir = n == 1 && t.reward(s.souvenir, "furniture");
        tally(t, now, "ride")?;
        let tale = s.tales[(n - 1) as usize % s.tales.len()];
        log(t, now, &format!("🚂 {}: {}", bi(s.name.0, s.name.1), bi(tale.0, tale.1)))?;
        Ok(Ride { tale, souvenir })
    })
}

// ---------- fair ----------

pub const PRIZES: [(&str, i64); 4] = [("f_teddy", 5), ("f_ballons", 8), ("f_orgel", 12), ("f_karussell", 18)];
/// Rounds a day that pay tickets; playing on is always possible.
pub const PAID_ROUNDS: i64 = 4;

/// Ends a round: everybody gets at least one ticket. Returns how many were paid.
pub fn finish_round(store: &MemoryStore, points: i64, now: f64) -> i64 {
    tx(store, |t| {
        tally(t, now, "game")?;
        if add(t, &format!("village:fair:{}", day(now)), 1)? > PAID_ROUNDS {
            return Ok(0);
        }
        let n = points.clamp(1, 3);
        add(t, "village:tickets", n)?;
        Ok(n)
    })
    .unwrap_or(0)
}

pub fn trade(store: &MemoryStore, prize: &str, now: f64) -> bool {
    tx(store, |t| {
        let cost = PRIZES.iter().find(|p| p.0 == prize).ok_or(NO)?.1;
        need(num(t, "village:tickets")? >= cost)?;
        add(t, "village:tickets", -cost)?;
        need(t.reward(prize, "furniture"))?;
        log(t, now, &format!("🎪 {} {}", bi("Vom Jahrmarkt:", "From the fair:"), crate::windows::house::label(prize)))
    })
    .is_some()
}

/// Cans knocked over by a ball that lands `off` from the middle (-1..=1).
pub fn cans_hit(off: f32) -> usize {
    match off.abs() {
        d if d < 0.10 => 6,
        d if d < 0.24 => 4,
        d if d < 0.42 => 2,
        d if d < 0.62 => 1,
        _ => 0,
    }
}

// ---------- festivals ----------

pub struct Feast {
    /// Id of the season calendar's event, so there is only one calendar.
    pub event: &'static str,
    pub memento: &'static str,
    pub icon: &'static str,
    pub name: Two,
    pub text: Two,
}

pub const FEASTS: [Feast; 6] = [
    Feast { event: "spring", memento: "m_spring", icon: "🌸", name: ("Blütenfest", "Blossom festival"), text: ("Ganz Drüben trägt Blumen. Sogar die Laternen. Sogar Torf.", "Everyone in the village wears flowers. Even the lanterns. Even Peat.") },
    Feast { event: "summer", memento: "m_summer", icon: "🏖", name: ("Strandnacht", "Beach night"), text: ("Barfuß im Sand, Lampions über dem Wasser und Erdbeeren, bis keine mehr da sind.", "Bare paws in the sand, paper lanterns over the water and strawberries until they are gone.") },
    Feast { event: "autumn", memento: "m_autumn", icon: "🌾", name: ("Erntefest", "Harvest festival"), text: ("Gisela, der Kürbis, hat gewonnen. Es gab keinen anderen Kürbis.", "Gisela the pumpkin has won. There was no other pumpkin.") },
    Feast { event: "halloween", memento: "m_halloween", icon: "🏮", name: ("Laternennacht", "Lantern night"), text: ("Alle Lichter aus, alle Laternen an. Es ist nur ein kleines bisschen gruselig.", "All lights off, all lanterns on. It is only a tiny bit spooky.") },
    Feast { event: "winter", memento: "m_winter", icon: "🎄", name: ("Lichterfest", "Festival of lights"), text: ("Jeder bringt ein Licht mit. Am Ende ist die längste Nacht die hellste.", "Everyone brings a light. In the end the longest night is the brightest.") },
    Feast { event: "new_year", memento: "m_new_year", icon: "🎆", name: ("Neujahrsfest", "New Year’s party"), text: ("Um Mitternacht zählt das ganze Dorf rückwärts. Juni fängt bei vier an.", "At midnight the whole village counts down. June starts at four.") },
];

/// The year a festival belongs to: winter runs from December to February, New Year's Eve
/// already belongs to the new year.
fn feast_year(event: &str, d: DateTime<Local>) -> i32 {
    match (event, d.month()) {
        ("winter", 1 | 2) => d.year() - 1,
        ("new_year", 12) => d.year() + 1,
        _ => d.year(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FeastState {
    /// It is on right now.
    Today(i32),
    /// It passed since the player first came here and can still be celebrated.
    Later(i32),
    Done,
    NotYet,
}

pub fn feast_state(look: &Look, f: &Feast, now: f64) -> FeastState {
    let done = |y: i32| look.stats.contains_key(&format!("village:feast:{}:{y}", f.event));
    let on = |d: DateTime<Local>| crate::seasonal_events::get_current_event(Some(d)).id == f.event;
    let today = when(now);
    if on(today) {
        let y = feast_year(f.event, today);
        return if done(y) { FeastState::Done } else { FeastState::Today(y) };
    }
    let since = look.stats.get("village:since").and_then(|v| v.parse::<f64>().ok()).unwrap_or(now);
    let mut seen = false;
    for i in 1..366 {
        let ts = now - i as f64 * 86_400.0;
        if ts < since - 86_400.0 {
            break;
        }
        if on(when(ts)) {
            let y = feast_year(f.event, when(ts));
            if !done(y) {
                return FeastState::Later(y);
            }
            seen = true;
            break;
        }
    }
    if seen { FeastState::Done } else { FeastState::NotYet }
}

/// Remembers the first visit: only festivals from then on can be caught up on.
pub fn arrive(store: &MemoryStore, now: f64) {
    if store.get_stat("village:since").is_none() {
        store.set_stat("village:since", &now.to_string());
    }
}

/// `Some(true)`: with a memento (the first time this festival is celebrated).
pub fn celebrate(store: &MemoryStore, event: &str, now: f64) -> Option<bool> {
    let f = FEASTS.iter().find(|f| f.event == event)?;
    let (FeastState::Today(y) | FeastState::Later(y)) = feast_state(&Look::new(store), f, now) else { return None };
    tx(store, |t| {
        need(claim(t, &format!("village:feast:{}:{y}", f.event))?)?;
        let memento = t.reward(f.memento, "furniture");
        if learn(t, "dish:honeycake")? {
            log(t, now, &format!("📖 {}", bi("Beim Fest gelernt: Honigkuchen", "Learned at the festival: honey cake")))?;
        }
        tally(t, now, "feast")?;
        log(t, now, &format!("{} {}: {}", f.icon, bi(f.name.0, f.name.1), bi(f.text.0, f.text.1)))?;
        Ok(memento)
    })
}

/// The festival going on today, celebrated or not (the village is decorated either way).
pub fn feast_now(now: f64) -> &'static Feast {
    let id = crate::seasonal_events::get_current_event(Some(when(now))).id;
    FEASTS.iter().find(|f| f.event == id).unwrap_or(&FEASTS[4])
}

// ---------- band ----------

pub const STEPS: usize = 8;
/// Drum, bass, melody, bells: one bit per step.
pub type Song = [u8; 4];
pub const SONGS: [(&str, &str, Song); 3] = [
    ("Pfotenwalzer", "Paw waltz", [0b0001_0001, 0b0001_0001, 0b0101_0101, 0b1000_0000]),
    ("Regen auf dem Dach", "Rain on the roof", [0b0100_0100, 0b0000_0001, 0b0010_1001, 0b1010_1010]),
    ("Fischbrötchen-Boogie", "Fish bun boogie", [0b0101_0101, 0b1001_1001, 0b0110_1101, 0b0001_0000]),
];

pub fn song(store: &MemoryStore) -> Song {
    store.get_stat("village:song").and_then(|s| u32::from_str_radix(&s, 16).ok()).map_or(SONGS[0].2, u32::to_be_bytes)
}

pub fn set_song(store: &MemoryStore, s: Song) {
    store.set_stat("village:song", &format!("{:08x}", u32::from_be_bytes(s)));
}

/// The band played (once a day is enough for the journal of the year).
pub fn rehearsed(store: &MemoryStore, now: f64) {
    if goals::claim(store, &format!("village:band:{}", day(now))) {
        tx(store, |t| tally(t, now, "band"));
    }
}

// ---------- dreams ----------

pub struct Dream {
    pub id: &'static str,
    /// The `tally` that makes this dream likely.
    pub after: &'static str,
    pub name: Two,
    pub line: Two,
}

pub const DREAMS: [Dream; 8] = [
    Dream { id: "fish", after: "fish", name: ("Fische am Himmel", "Fish in the sky"), line: ("Sie schwimmen zwischen den Wolken und winken.", "They swim between the clouds and wave.") },
    Dream { id: "train", after: "ride", name: ("Der Nachtzug", "The night train"), line: ("Die Schienen gehen bis zum Mond. Der Schaffner ist sehr nett.", "The rails go all the way to the moon. The conductor is very kind.") },
    Dream { id: "garden", after: "harvest", name: ("Der Riesengarten", "The giant garden"), line: ("Die Karotten sind so groß, dass man darin wohnen kann.", "The carrots are so big that you can live in them.") },
    Dream { id: "kitchen", after: "dish", name: ("Pfannkuchenregen", "Pancake rain"), line: ("Es regnet Pfannkuchen, und niemand hat einen Schirm dabei. Zum Glück.", "It is raining pancakes and nobody brought an umbrella. Luckily.") },
    Dream { id: "stage", after: "band", name: ("Das große Konzert", "The big concert"), line: ("Alle Sterne sitzen in der ersten Reihe.", "All the stars are sitting in the front row.") },
    Dream { id: "wool", after: "", name: ("Der Wollmond", "The wool moon"), line: ("Der Mond ist ein Wollknäuel, und der Faden hängt genau richtig.", "The moon is a ball of wool and the thread hangs just right.") },
    Dream { id: "sheep", after: "", name: ("Schäfchen zählen", "Counting sheep"), line: ("Das siebte Schaf bleibt stehen und zählt zurück.", "The seventh sheep stops and counts back.") },
    Dream { id: "you", after: "", name: ("Ein warmer Platz", "A warm spot"), line: ("Da ist nur eine Hand, die streichelt. Mehr passiert nicht. Mehr muss auch nicht.", "There is just a hand, petting. Nothing else happens. Nothing else has to.") },
];

/// What she dreams about: half of the time something from the last three days.
pub fn pick_dream(store: &MemoryStore, now: f64, roll: u32) -> &'static Dream {
    let recent: Vec<&Dream> = DREAMS
        .iter()
        .filter(|d| !d.after.is_empty() && store.get_stat(&format!("village:last:{}", d.after)).and_then(|v| v.parse::<f64>().ok()).is_some_and(|ts| (0.0..259_200.0).contains(&(now - ts))))
        .collect();
    let n = (roll / 2) as usize;
    if roll % 2 == 0 && !recent.is_empty() { recent[n % recent.len()] } else { &DREAMS[n % DREAMS.len()] }
}

pub fn note_dream(store: &MemoryStore, d: &Dream, now: f64) {
    tx(store, |t| {
        tally(t, now, "dream")?;
        if add(t, &format!("village:dream:{}", d.id), 1)? == 1 {
            log(t, now, &format!("💭 {} {}", bi("Kylie hat geträumt:", "Kylie dreamed:"), bi(d.name.0, d.name.1)))?;
        }
        Ok(())
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::game::{ensure_kylie, shop, test_store};

    fn at(y: i32, m: u32, d: u32, h: u32) -> f64 {
        Local.with_ymd_and_hms(y, m, d, h, 0, 0).unwrap().timestamp() as f64
    }

    fn world(tag: &str) -> (Config, MemoryStore) {
        let store = test_store(tag);
        let cfg = Config::load(store.path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        (cfg, store)
    }

    fn give(store: &MemoryStore, id: &str, n: i64) {
        tx(store, |t| put(t, id, n)).unwrap();
    }

    #[test]
    fn garden_waits_for_the_player_and_pays_once() {
        let (_c, s) = world("village_garden");
        let now = at(2026, 5, 4, 10);
        assert!(plant(&s, 0, 1, now) && !plant(&s, 0, 2, now), "a bed holds one plant");
        assert!(harvest(&s, 0, now + 3600.0).is_none());
        assert!(water(&s, 0, now) && !water(&s, 0, now));
        assert!(harvest(&s, 0, now + 2.2 * 3600.0).is_none());
        assert!(Look::new(&s).bed(0).unwrap().progress(now + 2.3 * 3600.0) >= 1.0, "watering saves a quarter");
        // Months later it is still ripe, and it can be picked exactly once.
        let (it, n) = harvest(&s, 0, now + 9e6).unwrap();
        assert_eq!((it.id, Look::new(&s).stock("ware:carrot")), ("ware:carrot", n));
        assert!(harvest(&s, 0, now + 9e6).is_none() && Look::new(&s).bed(0).is_none() && plant(&s, 0, 2, now));
        assert!(!plant(&s, BEDS, 0, now) && !plant(&s, 1, 99, now));
    }

    #[test]
    fn fish_follow_season_and_hour_and_the_basket_fills_up() {
        let (_c, s) = world("village_fish");
        let can = |now: f64| (0..500).map(|r| bite(now, r).id).collect::<std::collections::BTreeSet<_>>();
        let (noon, night) = (can(at(2026, 7, 4, 12)), can(at(2026, 1, 4, 23)));
        assert!(noon.contains("fish:sun") && !noon.contains("fish:moon") && !noon.contains("fish:ice"));
        assert!(night.contains("fish:moon") && night.contains("fish:star") && night.contains("fish:ice") && !night.contains("fish:sun"));
        let now = at(2026, 7, 4, 12);
        for i in 0..BASKET + 2 {
            let c = land(&s, "fish:silver", now).unwrap();
            assert_eq!((c.first, c.kept), (i == 0, i < BASKET));
        }
        assert_eq!((Look::new(&s).stock("fish:silver"), Look::new(&s).caught("fish:silver")), (BASKET, BASKET + 2));
        assert!(land(&s, "find:bottle", now).unwrap().note.is_some() && land(&s, "nope", now).is_none());
        assert!(land(&s, "fish:silver", now + 86_400.0).unwrap().kept);
    }

    #[test]
    fn cooking_uses_goods_once_and_failed_tries_use_nothing() {
        let (_c, s) = world("village_cook");
        let now = at(2026, 5, 4, 10);
        assert!(cook(&s, "dish:pancake", now).is_none(), "nothing in the pantry");
        give(&s, "ware:flour", 3);
        give(&s, "ware:egg", 2);
        assert_eq!(cook(&s, "dish:pancake", now), Some(true));
        assert_eq!((Look::new(&s).stock("ware:flour"), Look::new(&s).stock("ware:egg"), Look::new(&s).stock("dish:pancake")), (2, 1, 1));
        // Unknown recipes can't be cooked, only discovered.
        give(&s, "ware:honey", 1);
        assert!(cook(&s, "dish:honeycake", now).is_none());
        assert!(try_out(&s, &["ware:honey", "ware:flour"], now).is_none());
        assert_eq!((Look::new(&s).stock("ware:honey"), Look::new(&s).stock("ware:flour")), (1, 2));
        let (r, new) = try_out(&s, &["ware:honey", "ware:flour", "ware:egg"], now).unwrap();
        assert!(new && r.dish == "dish:honeycake" && Look::new(&s).knows(r));
        // Something missing: the recipe is not learned by accident and nothing is used.
        assert!(try_out(&s, &["ware:catnip", "ware:honey"], now).is_none());
        assert!(!Look::new(&s).knows(&RECIPES[9]));
        give(&s, "fish:perch", 1);
        give(&s, "ware:herbs", 1);
        assert_eq!(cook(&s, "dish:grill", now), Some(true));
        assert_eq!(Look::new(&s).stock("fish:perch"), 0, "any fish will do");
        // No two recipes share their goods, so trying out is never ambiguous.
        let sets: std::collections::BTreeSet<Vec<&str>> = RECIPES.iter().map(|r| { let mut n = r.needs.to_vec(); n.sort(); n }).collect();
        assert_eq!(sets.len(), RECIPES.len());
        assert!(RECIPES.iter().all(|r| good(r.dish).is_some() && r.needs.iter().all(|n| *n == "fish:" || good(n).is_some())));
    }

    #[test]
    fn dishes_can_be_eaten_but_never_reach_shop_offers_or_travel_codes() {
        let (cfg, s) = world("village_eat");
        give(&s, "dish:pizza", 1);
        let mut kylie = crate::game::pet(&s, 1).unwrap();
        kylie.hunger = 20.0;
        assert!(shop::feed(&s, &mut kylie, "dish:pizza").is_some() && kylie.hunger > 60.0);
        assert!(shop::favorite_food(&kylie).is_none_or(|f| !f.id.starts_with("dish:")));
        assert!(!crate::game::visit::is_gift("dish:pizza") && !crate::game::visit::is_gift("ware:flour"));
        assert!(shop::todays_offers().iter().all(|o| good(o).is_none()));
        let buy = |id: &str| shop::buy(&s, &cfg, "cash:1", "shared", id, 1, money::Consent::confirmed());
        money::earn(&s, "cash:1", 100, "test");
        assert!(buy("ware:flour").is_ok() && buy("dish:pizza").is_err() && buy("fish:star").is_err(), "only the market's goods are for sale");
    }

    #[test]
    fn cafe_guests_keep_their_wish_all_day_and_remember_you() {
        let (_c, s) = world("village_cafe");
        let now = at(2026, 5, 4, 10);
        let o = orders(&s, now);
        assert!(o.len() == 2 && o[0].guest != o[1].guest && o[0].dish != o[1].dish);
        assert_eq!(orders(&s, now + 3600.0), o);
        assert!(serve(&s, 0, now).is_none(), "nothing cooked yet: no harm done");
        give(&s, o[0].dish, 2);
        let before = money::balance(&s, "cash:1");
        let r = serve(&s, 0, now).unwrap();
        assert_eq!((r.hearts, r.recipe, money::balance(&s, "cash:1") - before), (1, Some(REGULARS[o[0].guest].teaches), r.coins));
        assert!(r.tale.is_some() && serve(&s, 0, now).is_none(), "one wish, one dish");
        assert_eq!(Look::new(&s).stock(o[0].dish), 1);
        // Everybody comes by within three days, and a yesterday left unserved costs nothing.
        let start = (day(now).div_euclid(3) + 1) * 3 - day(now);
        let mut seen = std::collections::BTreeSet::new();
        for d in 0..3 {
            seen.extend(orders(&s, now + (start + d) as f64 * 86_400.0).iter().map(|o| o.guest));
        }
        assert_eq!(seen.len(), REGULARS.len());
        assert_eq!(Look::new(&s).hearts(o[1].guest), 0);
        for r in &REGULARS {
            assert!(crate::sprites::custom::known(r.look), "{}", r.id);
            assert!(RECIPES.iter().any(|x| x.dish == r.teaches && !x.known));
        }
        assert_eq!([0, 1, 2, 3, 6, 9].map(tales), [0, 1, 1, 2, 3, 3]);
    }

    #[test]
    fn one_ride_a_day_and_each_souvenir_once() {
        let (cfg, s) = world("village_train");
        let now = at(2026, 5, 4, 10);
        assert!(ride(&s, 0, now).unwrap().souvenir && !Look::new(&s).train_waits(now) && ride(&s, 1, now).is_none());
        assert!(Look::new(&s).has_piece("s_muschel"));
        assert!(!ride(&s, 0, now + 86_400.0).unwrap().souvenir);
        assert_eq!((Look::new(&s).rides(0), Look::new(&s).rides(1)), (2, 0));
        // A failed souvenir takes the whole ride back.
        crate::story::FAIL_AFTER.with(|f| f.set(Some("item:s_pilz")));
        let _ = ride(&s, 2, now + 2.0 * 86_400.0);
        crate::story::FAIL_AFTER.with(|f| f.set(None));
        assert!(Look::new(&s).has_piece("s_pilz") || Look::new(&s).train_waits(now + 2.0 * 86_400.0));
        // Owned means placeable.
        assert!(crate::windows::house::set_placed(&cfg, &s, 1, "s_muschel", true));
    }

    #[test]
    fn fair_pays_a_few_rounds_and_never_gives_a_prize_twice() {
        let (_c, s) = world("village_fair");
        let now = at(2026, 5, 4, 10);
        assert!(!trade(&s, "f_teddy", now));
        assert_eq!((0..6).map(|_| finish_round(&s, 3, now)).collect::<Vec<_>>(), [3, 3, 3, 3, 0, 0]);
        assert_eq!(finish_round(&s, 0, now + 86_400.0), 1, "there is always a consolation ticket");
        assert!(trade(&s, "f_teddy", now) && !trade(&s, "f_teddy", now));
        assert_eq!(Look::new(&s).tickets(), 8, "a refused trade costs nothing");
        assert!(!trade(&s, "s_muschel", now));
        assert_eq!([0.0, 0.2, -0.4, 0.6, 1.0].map(cans_hit), [6, 4, 2, 1, 0]);
    }

    #[test]
    fn missed_festivals_can_be_celebrated_later() {
        let (_c, s) = world("village_feast");
        let start = at(2026, 5, 4, 10);
        arrive(&s, start);
        let f = |id: &str| FEASTS.iter().find(|f| f.event == id).unwrap();
        assert_eq!(feast_state(&Look::new(&s), f("spring"), start), FeastState::Today(2026));
        assert_eq!(feast_state(&Look::new(&s), f("autumn"), start), FeastState::NotYet, "before the first visit nothing was missed");
        assert_eq!(celebrate(&s, "spring", start), Some(true));
        assert_eq!((celebrate(&s, "spring", start), feast_state(&Look::new(&s), f("spring"), start)), (None, FeastState::Done));
        let winter = at(2027, 1, 20, 10);
        assert_eq!(feast_state(&Look::new(&s), f("winter"), winter), FeastState::Today(2026), "one winter, one festival");
        assert_eq!(feast_state(&Look::new(&s), f("new_year"), winter), FeastState::Later(2027));
        assert_eq!(celebrate(&s, "new_year", winter), Some(true));
        assert_eq!(celebrate(&s, "summer", winter), Some(true));
        assert!(Look::new(&s).has_piece("m_summer") && Look::new(&s).knows(&RECIPES[11]));
        // Next spring is a new festival, but the memento came last year.
        assert_eq!(celebrate(&s, "spring", at(2027, 4, 1, 9)), Some(false));
        assert_eq!(feast_now(at(2026, 12, 31, 20)).event, "new_year");
        assert_eq!(feast_year("new_year", when(at(2026, 12, 31, 20))), feast_year("new_year", when(at(2027, 1, 1, 9))));
    }

    #[test]
    fn dreams_remember_the_day_and_songs_survive() {
        let (_c, s) = world("village_dreams");
        let now = at(2026, 5, 4, 10);
        land(&s, "fish:silver", now);
        assert_eq!(pick_dream(&s, now + 60.0, 0).id, "fish");
        assert_ne!(pick_dream(&s, now + 9e5, 10).id, "fish", "a long time ago");
        note_dream(&s, &DREAMS[0], now);
        note_dream(&s, &DREAMS[0], now);
        assert_eq!((Look::new(&s).dreamed("fish"), Look::new(&s).num("year:2026:dream")), (2, 2));
        assert_eq!(song(&s), SONGS[0].2);
        set_song(&s, [1, 2, 0x80, 255]);
        assert_eq!(song(&s), [1, 2, 0x80, 255]);
    }
}
