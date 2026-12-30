//! Visits by code, without any server: Kylie travels to a friend's PC inside a short text and
//! comes back with a postcard. A code holds a random trip number, a day, names, the animal's look,
//! one gift from the shop list and a ready-made greeting; never a chat, a memory or free text.
//! Every field is checked against fixed lists. The check sum catches typing mistakes, it is no
//! protection against someone building codes on purpose (worst case: a few free play-money snacks).

use super::{goals, log_event, money, pet, shop, Pet, Speed, Stage};
use crate::config::Config;
use crate::dialogs::bi;
use crate::memory_store::MemoryStore;
use crate::sprites::custom;
use crate::windows::pet_window::feelings::Feeling;
use rusqlite::{params, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const TRIP_SECS: f64 = 3.0 * 86_400.0;
pub const GUEST_SECS: f64 = 2.0 * 86_400.0;
const VALID_DAYS: i64 = 14;
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const PREFIX: &str = "KYLIE-";

pub const GREETINGS: [(&str, &str); 8] = [
    ("Ich hab dich lieb!", "I love you!"),
    ("Ich denk an dich.", "Thinking of you."),
    ("Ganz viel Glück heute!", "Lots of luck today!"),
    ("Mach mal eine Pause, ja?", "Take a little break, okay?"),
    ("Gute Besserung!", "Get well soon!"),
    ("Alles Gute zum Geburtstag!", "Happy birthday!"),
    ("Schlaf schön und träum was Weiches.", "Sleep tight and dream something soft."),
    ("Bis ganz bald!", "See you very soon!"),
];

/// What Kylie and a guest can do, once each per visit; the id is also the drawing `visit:<id>`.
pub const FUN: [(&str, &str, &str, &str, &str); 4] = [
    goals::ACTIVITIES[0],
    goals::ACTIVITIES[1],
    ("ball", "🧶 Wollknäuel jagen", "🧶 Chase the yarn", "{b} gewinnt. {a} verlangt sofort Revanche.", "{b} wins. {a} demands a rematch at once."),
    ("nap", "💤 Zusammen dösen", "💤 Nap together", "{a} und {b} schlafen ein, bevor jemand „nur kurz“ sagen kann.", "{a} and {b} fall asleep before anyone can say “just a minute”."),
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Trip {
    pub id: String,
    pub gift: String,
    pub greet: usize,
    pub start: f64,
    pub until: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Guest {
    pub id: String,
    pub name: String,
    pub species: String,
    pub gift: String,
    pub greet: usize,
    pub since: f64,
    pub until: f64,
    pub did: Vec<String>,
    /// When the last thing was done together: its drawing stands on the desktop for a while.
    pub did_at: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Postcard {
    pub ts: f64,
    pub host: String,
    pub host_species: String,
    pub me: String,
    pub me_species: String,
    pub gift: String,
    pub greet: usize,
    pub did: Vec<String>,
}

// ---------- the code ----------

#[derive(Debug, Clone, PartialEq)]
struct Letter {
    back: bool,
    id: String,
    day: i64,
    gift: String,
    greet: usize,
    species: String,
    name: String,
    did: Vec<String>,
}

/// Names travel between PCs: no control or text-direction characters, 1 to 24 characters and at
/// most 64 bytes, so the longest code always fits its length byte.
fn clean_name(name: &str) -> String {
    let s: String = name.chars().filter(|c| !c.is_control() && !matches!(*c as u32, 0x200B..=0x200F | 0x2028..=0x202E | 0x2060..=0x206F | 0xFEFF)).take(24)
        .scan(0, |bytes, c| {
            *bytes += c.len_utf8();
            (*bytes <= 64).then_some(c)
        })
        .collect();
    let s = s.trim();
    if s.is_empty() { "Kylie".into() } else { s.into() }
}

/// Things that fit into a suitcase. Furniture stays home.
pub fn is_gift(id: &str) -> bool {
    id.is_empty() || shop::CATALOG.iter().find(|i| i.id == id).is_some_and(|i| matches!(i.kind, shop::Kind::Food | shop::Kind::Toy))
}

fn is_id(id: &str) -> bool {
    id.len() == 12 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn encode(l: &Letter) -> String {
    let kind = if l.back { "back" } else { "trip" };
    let text = ["1", kind, &l.id, &l.day.to_string(), &l.gift, &l.greet.to_string(), &l.species, &l.name, &l.did.join(".")].join("\n");
    debug_assert!(text.len() < 256, "{} bytes", text.len());
    let mut bytes = vec![text.len() as u8];
    bytes.extend(text.as_bytes());
    let sum = Sha256::digest(&bytes);
    bytes.extend(&sum[..4]);
    let (mut out, mut acc, mut bits) = (String::new(), 0u32, 0);
    for b in bytes {
        acc = (acc << 8 | b as u32) & 0xFFFF;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[(acc >> bits & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(ALPHABET[(acc << (5 - bits) & 31) as usize] as char);
    }
    let groups: Vec<&str> = out.as_bytes().chunks(8).map(|c| std::str::from_utf8(c).unwrap_or("")).collect();
    format!("{PREFIX}{}", groups.join("-"))
}

/// Finds a code inside any pasted message, also after words like "Kylie-Code von mir:".
fn decode(text: &str) -> Result<Letter, &'static str> {
    let upper = text.to_ascii_uppercase();
    let mut found = Err(bi("Darin steckt kein Kylie-Code. Er beginnt mit KYLIE-.", "There is no Kylie code in this. It starts with KYLIE-."));
    for (i, _) in upper.match_indices(PREFIX) {
        found = decode_at(&upper[i + PREFIX.len()..]);
        if found.is_ok() {
            break;
        }
    }
    found
}

/// Checks one code; case, spaces and line breaks don't matter.
fn decode_at(code: &str) -> Result<Letter, &'static str> {
    let broken = || bi("Der Code ist unvollständig oder hat einen Tippfehler. Kopier ihn am besten noch einmal ganz.", "The code is incomplete or has a typo. Best copy all of it again.");
    let (mut bytes, mut acc, mut bits) = (Vec::<u8>::new(), 0u32, 0);
    for c in code.chars().filter(|c| !c.is_whitespace() && *c != '-') {
        let c = match c {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        let v = ALPHABET.iter().position(|a| *a as char == c).ok_or_else(broken)?;
        acc = (acc << 5 | v as u32) & 0xFFFF;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            bytes.push((acc >> bits) as u8);
        }
        if bytes.first().is_some_and(|n| bytes.len() == *n as usize + 5) {
            break; // complete; whatever follows is the rest of the message
        }
    }
    let n = *bytes.first().ok_or_else(broken)? as usize;
    if bytes.len() != n + 5 || Sha256::digest(&bytes[..n + 1])[..4] != bytes[n + 1..] {
        return Err(broken());
    }
    let text = std::str::from_utf8(&bytes[1..n + 1]).map_err(|_| broken())?;
    let f: Vec<&str> = text.split('\n').collect();
    if f[0] != "1" {
        return Err(bi("Dieser Code kommt aus einer neueren Version. Bitte Desktop Cat aktualisieren.", "This code comes from a newer version. Please update Desktop Cat."));
    }
    let [_, kind, id, day, gift, greet, species, name, did] = f[..] else { return Err(broken()) };
    let did: Vec<String> = did.split('.').filter(|d| !d.is_empty()).map(str::to_string).collect();
    let l = Letter {
        back: kind == "back",
        id: id.into(),
        day: day.parse().map_err(|_| broken())?,
        gift: gift.into(),
        greet: greet.parse().map_err(|_| broken())?,
        species: species.into(),
        name: name.into(),
        did,
    };
    let ok = matches!(kind, "trip" | "back") && is_id(id) && is_gift(gift) && l.greet < GREETINGS.len() && custom::known(species)
        && clean_name(name) == name && l.did.len() <= FUN.len() && l.did.iter().all(|d| FUN.iter().any(|f| f.0 == d)) && (0..100_000).contains(&l.day);
    ok.then_some(l).ok_or_else(broken)
}

fn day_of(now: f64) -> i64 {
    (now / 86_400.0) as i64
}

/// The look a pet has right now, in a form another PC can draw.
fn species_of(p: &Pet) -> String {
    let id = if p.species == "custom" { custom::current().id() } else { p.species.clone() };
    if custom::known(&id) { id } else { "cat_mochi".into() }
}

// ---------- small database helpers ----------

fn get(tx: &Transaction, key: &str) -> rusqlite::Result<Option<String>> {
    tx.query_row("SELECT value FROM stats WHERE key=?1", [key], |r| r.get(0)).optional()
}

fn put(tx: &Transaction, key: &str, value: &str) -> rusqlite::Result<usize> {
    tx.execute("INSERT INTO stats(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key, value])
}

fn json<T: Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

/// One gift out of Kylie's own things or the pantry; false if there is none left.
fn pack(tx: &Transaction, gift: &str) -> rusqlite::Result<bool> {
    if gift.is_empty() {
        return Ok(true);
    }
    for owner in ["shared", "1"] {
        if tx.execute("UPDATE inventory SET qty = qty - 1 WHERE owner=?1 AND item=?2 AND qty > 0", [owner, gift])? == 1 {
            return Ok(true);
        }
    }
    Ok(false)
}

fn unpack(tx: &Transaction, gift: &str) -> rusqlite::Result<()> {
    if !gift.is_empty() {
        money::add_item(tx, "shared", gift, 1).map_err(|_| rusqlite::Error::InvalidQuery)?;
    }
    Ok(())
}

fn failed() -> &'static str {
    bi("Das hat gerade nicht geklappt. Bitte versuch es noch einmal.", "That did not work just now. Please try again.")
}

fn gift_gone() -> &'static str {
    bi("Dieses Geschenk ist nicht mehr im Vorrat.", "This gift is no longer in the pantry.")
}

fn changed(cfg: &Config) {
    cfg.set_i64("game.pet_rev", cfg.get_i64("game.pet_rev", 0) + 1);
}

fn gift_words(gift: &str) -> String {
    shop::item(gift).map_or_else(String::new, |i| format!(" {} {} {}", bi("Geschenk:", "Gift:"), i.icon, i.name()))
}

// ---------- Kylie travels ----------

pub fn trip(store: &MemoryStore) -> Option<Trip> {
    serde_json::from_str(&store.get_stat("trip")?).ok()
}

/// Why Kylie can't leave right now.
pub fn cannot_leave(store: &MemoryStore, cfg: &Config, now: f64) -> Option<&'static str> {
    let k = pet(store, 1)?;
    if k.visiting {
        return Some(bi("Sie ist schon unterwegs.", "She is already on her way."));
    }
    if k.stage(Speed::from_cfg(cfg)).0 < Stage::Kitten {
        return Some(bi("Dafür ist sie noch zu klein.", "She is still too little for that."));
    }
    if goals::focus(store).is_some_and(|f| f.0 == 1) {
        return Some(bi("Sie begleitet gerade deine Fokuszeit.", "She is keeping you company in a focus session."));
    }
    if matches!(super::career::shift_state(cfg, &k), super::career::Shift::Working { .. }) {
        return Some(bi("Sie ist gerade bei der Arbeit.", "She is at work right now."));
    }
    if guest(store).is_some() || goals::visitor(store, now).is_some() {
        return Some(bi("Ihr habt gerade selbst Besuch.", "You have a guest yourselves right now."));
    }
    None
}

/// Kylie packs and leaves. The caller has the player's OK: the gift leaves the pantry.
pub fn start_trip(store: &MemoryStore, cfg: &Config, gift: &str, greet: usize, now: f64) -> Result<String, &'static str> {
    if let Some(why) = cannot_leave(store, cfg, now) {
        return Err(why);
    }
    if !is_gift(gift) || greet >= GREETINGS.len() {
        return Err(failed());
    }
    let id = format!("{:012x}", rand::random::<u64>() >> 16);
    let t = Trip { id, gift: gift.into(), greet, start: now, until: now + TRIP_SECS };
    let name = pet(store, 1).ok_or_else(failed)?.name;
    let done = store.with_db(|db| {
        let tx = db.transaction()?;
        if get(&tx, "trip")?.is_some() || !pack(&tx, gift)? {
            return Ok(false);
        }
        put(&tx, "trip", &json(&t))?;
        put(&tx, &format!("trip_open:{}", t.id), &now.to_string())?;
        tx.commit()?;
        Ok(true)
    });
    match done {
        Ok(true) => {}
        Ok(false) => return Err(gift_gone()),
        Err(_) => return Err(failed()),
    }
    log_event(store, Some(1), "trip", &format!("🧳 {name} {}{}", bi("ist zu Besuch gefahren.", "went on a visit."), gift_words(gift)));
    changed(cfg);
    trip_code(store).ok_or_else(failed)
}

/// The code of the running trip; it can be copied as often as you like.
pub fn trip_code(store: &MemoryStore) -> Option<String> {
    let (t, k) = (trip(store)?, pet(store, 1)?);
    Some(encode(&Letter { back: false, id: t.id, day: day_of(t.start), gift: t.gift, greet: t.greet, species: species_of(&k), name: clean_name(&k.name), did: Vec::new() }))
}

/// Home without a code: called back, or after three days on her own. The postcard may still follow.
pub fn come_home(store: &MemoryStore, cfg: &Config, now: f64) -> Option<String> {
    let t = trip(store)?;
    let gone = store.with_db(|db| db.execute("DELETE FROM stats WHERE key='trip' AND value=?1", [json(&t)])).ok()? == 1;
    if !gone {
        return None;
    }
    welcome(store, cfg, now);
    let line = format!("🧳 {} {}", pet(store, 1)?.name, bi("ist wieder zu Hause und erzählt mit vollen Backen.", "is home again and tells you all about it with her mouth full."));
    super::bonds::remember(store, &[1], Feeling::Excited, now, &line);
    log_event(store, Some(1), "trip", &line);
    Some(line)
}

/// Well fed and happy: nobody goes hungry on a visit.
fn welcome(store: &MemoryStore, cfg: &Config, now: f64) {
    crate::pet_care::set_care(cfg, 90.0, 95.0);
    cfg.save();
    let day = goals::local_day(now);
    super::bonds::learn(store, 1, "brave", 1, day);
    super::bonds::learn(store, 1, "curious", 1, day);
    changed(cfg);
}

pub fn postcards(store: &MemoryStore) -> Vec<Postcard> {
    store
        .with_db(|db| {
            let mut st = db.prepare("SELECT value FROM stats WHERE key >= 'postcard:' AND key < 'postcard;'")?;
            let rows = st.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>();
            rows
        })
        .map(|rows| {
            let mut cards: Vec<Postcard> = rows.iter().filter_map(|v| serde_json::from_str(v).ok()).collect();
            cards.sort_by(|a, b| b.ts.total_cmp(&a.ts));
            cards
        })
        .unwrap_or_default()
}

// ---------- a guest from another PC ----------

pub fn guest(store: &MemoryStore) -> Option<Guest> {
    serde_json::from_str(&store.get_stat("guest")?).ok()
}

/// The way home of the last three guests, newest first, to copy again: (guest's name, code).
pub fn return_codes(store: &MemoryStore) -> Vec<(String, String)> {
    store.get_stat("guest:codes").and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default()
}

/// Something small together, once each per visit. Returns the line to show.
pub fn have_fun(store: &MemoryStore, cfg: &Config, id: &str, now: f64) -> Option<String> {
    let fun = FUN.iter().find(|f| f.0 == id)?;
    let g = store
        .with_db(|db| {
            let tx = db.transaction()?;
            let Some(mut g) = get(&tx, "guest")?.and_then(|v| serde_json::from_str::<Guest>(&v).ok()) else { return Ok(None) };
            if g.did.iter().any(|d| d == id) {
                return Ok(None);
            }
            g.did.push(id.into());
            g.did_at = now;
            put(&tx, "guest", &json(&g))?;
            tx.commit()?;
            Ok(Some(g))
        })
        .ok()??;
    let line = goals::activity_line(fun, &pet(store, 1)?.name, &g.name);
    let mood = match id {
        "tea" => Feeling::Grateful, "globe" => Feeling::Amazed,
        "ball" => Feeling::Playful, _ => Feeling::Sleepy,
    };
    super::bonds::remember(store, &[1], mood, now, &line);
    log_event(store, Some(1), "visit", &line);
    crate::pet_care::pet_pet(cfg);
    changed(cfg);
    Some(line)
}

/// Ends the visit and writes the code that brings the guest home, with an optional gift.
pub fn send_home(store: &MemoryStore, cfg: &Config, gift: &str, greet: usize, now: f64) -> Result<String, &'static str> {
    let k = pet(store, 1).ok_or_else(failed)?;
    if !is_gift(gift) || greet >= GREETINGS.len() {
        return Err(failed());
    }
    let done = store.with_db(|db| {
        let tx = db.transaction()?;
        let Some(g) = get(&tx, "guest")?.and_then(|v| serde_json::from_str::<Guest>(&v).ok()) else { return Ok(Err(failed())) };
        if !pack(&tx, gift)? {
            return Ok(Err(gift_gone()));
        }
        let code = encode(&Letter { back: true, id: g.id, day: day_of(now), gift: gift.into(), greet, species: species_of(&k), name: clean_name(&k.name), did: g.did });
        tx.execute("DELETE FROM stats WHERE key='guest'", [])?;
        let mut codes: Vec<(String, String)> = get(&tx, "guest:codes")?.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default();
        codes.insert(0, (g.name.clone(), code.clone()));
        codes.truncate(3);
        put(&tx, "guest:codes", &json(&codes))?;
        tx.commit()?;
        Ok(Ok((g.name, code)))
    });
    let (name, code) = done.map_err(|_| failed())??;
    log_event(store, Some(1), "visit", &format!("🧳 {name} {}{}", bi("ist wieder abgereist.", "has left again."), gift_words(gift)));
    changed(cfg);
    Ok(code)
}

// ---------- opening a code ----------

/// Opens any code from a friend: a guest arrives, or Kylie comes home with a postcard.
pub fn open(store: &MemoryStore, cfg: &Config, text: &str, now: f64) -> Result<String, &'static str> {
    let l = decode(text)?;
    if l.back { homecoming(store, cfg, l, now) } else { arrive(store, cfg, l, now) }
}

fn arrive(store: &MemoryStore, cfg: &Config, l: Letter, now: f64) -> Result<String, &'static str> {
    let kylie = pet(store, 1).ok_or_else(failed)?;
    if !(-2..=VALID_DAYS).contains(&(day_of(now) - l.day)) {
        return Err(bi("Dieser Code ist schon älter als zwei Wochen, der Besuch ist längst wieder zu Hause.", "This code is more than two weeks old; the visitor went home long ago."));
    }
    let g = Guest { id: l.id.clone(), name: l.name, species: l.species, gift: l.gift, greet: l.greet, since: now, until: now + GUEST_SECS, did: Vec::new(), did_at: 0.0 };
    let done = store.with_db(|db| {
        let tx = db.transaction()?;
        if get(&tx, &format!("trip_open:{}", l.id))?.is_some() {
            return Ok(Err(bi("Das ist dein eigener Code. Schick ihn der Person, die ihr besuchen wollt.", "This is your own code. Send it to the person you want to visit.")));
        }
        if get(&tx, &format!("guest_was:{}", l.id))?.is_some() {
            return Ok(Err(bi("Dieser Besuch war schon bei euch. Jeder Code gilt einmal.", "This visitor has already been here. Every code works once.")));
        }
        if kylie.visiting {
            return Ok(Err(bi("Kylie ist selbst gerade verreist. Hol sie erst heim, dann kann der Besuch kommen.", "Kylie is away herself. Bring her home first, then the visitor can come.")));
        }
        if get(&tx, "guest")?.is_some() {
            return Ok(Err(bi("Ihr habt schon Besuch. Verabschiede ihn erst, der Code läuft nicht weg.", "You already have a guest. Say goodbye first, the code won’t run away.")));
        }
        put(&tx, &format!("guest_was:{}", l.id), "1")?;
        put(&tx, "guest", &json(&g))?;
        unpack(&tx, &g.gift)?;
        tx.commit()?;
        Ok(Ok(()))
    });
    done.map_err(|_| failed())??;
    let (de, en) = GREETINGS[g.greet];
    let line = format!("💌 {} {} „{}“{}", g.name, bi("ist zu Besuch!", "is here to visit!"), bi(de, en), gift_words(&g.gift));
    super::bonds::remember(store, &[1], if g.gift.is_empty() { Feeling::Curious } else { Feeling::Grateful }, now, &line);
    log_event(store, Some(1), "visit", &line);
    changed(cfg);
    Ok(line)
}

fn homecoming(store: &MemoryStore, cfg: &Config, l: Letter, now: f64) -> Result<String, &'static str> {
    let k = pet(store, 1).ok_or_else(failed)?;
    let card = Postcard { ts: now, host: l.name, host_species: l.species, me: k.name.clone(), me_species: species_of(&k), gift: l.gift, greet: l.greet, did: l.did };
    let done = store.with_db(|db| {
        let tx = db.transaction()?;
        if get(&tx, &format!("trip_open:{}", l.id))?.is_none() {
            return Ok(Err(bi("Diese Postkarte gehört zu einer anderen Reise.", "This postcard belongs to someone else’s trip.")));
        }
        let key = format!("postcard:{}", l.id);
        if get(&tx, &key)?.is_some() {
            return Ok(Err(bi("Diese Postkarte habt ihr schon.", "You already have this postcard.")));
        }
        put(&tx, &key, &json(&card))?;
        unpack(&tx, &card.gift)?;
        let current = get(&tx, "trip")?.and_then(|v| serde_json::from_str::<Trip>(&v).ok()).is_some_and(|t| t.id == l.id);
        if current {
            tx.execute("DELETE FROM stats WHERE key='trip'", [])?;
        }
        tx.commit()?;
        Ok(Ok(current))
    });
    if done.map_err(|_| failed())?? {
        welcome(store, cfg, now);
    }
    let line = format!("💌 {}: {}{}", bi("Eine Postkarte von", "A postcard from"), card.host, gift_words(&card.gift));
    super::bonds::remember(store, &[1], Feeling::Excited, now, &line);
    log_event(store, Some(1), "trip", &line);
    Ok(line)
}

/// Nobody gets stuck: Kylie is back after three days, a guest leaves after two. A clock that was
/// set back by more than a day ends both as well.
pub fn tick(store: &MemoryStore, cfg: &Config, now: f64) -> Vec<String> {
    let over = |until: f64, len: f64| now >= until || until - now > len + 86_400.0;
    let mut lines = Vec::new();
    if trip(store).is_some_and(|t| over(t.until, TRIP_SECS)) {
        lines.extend(come_home(store, cfg, now));
    }
    if let Some(g) = guest(store).filter(|g| over(g.until, GUEST_SECS)) {
        if send_home(store, cfg, "", GREETINGS.len() - 1, now).is_ok() {
            lines.push(format!("🧳 {} {}", g.name, bi("ist heimgereist. Den Code für die Postkarte findest du unter Kylies Welt ▸ Reisen.", "went home. The code for the postcard is in Kylie’s world ▸ Travel.")));
        }
    }
    lines.extend(super::bonds::social_tick(store, cfg, now));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{ensure_kylie, test_store};

    fn home(tag: &str) -> (MemoryStore, Config) {
        let store = test_store(tag);
        let cfg = Config::load(store.path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        (store, cfg)
    }
    const T: f64 = 1_800_000_000.0;
    const H: f64 = 3600.0;

    #[test]
    fn kylie_travels_and_brings_one_postcard() {
        let ((a, ca), (b, cb)) = (home("trip_a"), home("trip_b"));
        let kibble = |s: &MemoryStore| money::qty(s, "shared", "food:kibble");
        assert!(start_trip(&a, &ca, "food:cake", 0, T).is_err(), "no cake in the pantry");
        assert!(start_trip(&a, &ca, "home:bed", 0, T).is_err() && trip(&a).is_none());
        let code = start_trip(&a, &ca, "food:kibble", 1, T).unwrap();
        assert_eq!(kibble(&a), 5);
        assert!(pet(&a, 1).unwrap().visiting && goals::is_away(&pet(&a, 1).unwrap(), T));
        assert!(start_trip(&a, &ca, "", 0, T).is_err(), "she can only be in one place");
        assert_eq!(trip_code(&a).as_ref(), Some(&code), "the code can be copied again");
        assert!(open(&a, &ca, &code, T).is_err(), "not her own visitor");
        // Through a messenger: other case, wrapped, with words around it.
        let msg = format!("Kylie-Code von mir, Kylie-Katze reist an! Hey, hier kommt sie:\n{} \nviel Spaß! KYLIE-Fan", code.to_lowercase().replace("-", "-\n").replacen("kylie-\n", "kylie-", 1));
        open(&b, &cb, &msg, T + H).unwrap();
        let g = guest(&b).unwrap();
        assert_eq!((g.name.as_str(), g.species.as_str(), g.greet, kibble(&b)), ("Kylie", "cat_mochi", 1, 7));
        assert!(open(&b, &cb, &code, T + H).is_err() && kibble(&b) == 7, "every code works once");
        assert!(cannot_leave(&b, &cb, T + H).is_some());
        assert!(have_fun(&b, &cb, "tea", T + H).is_some() && have_fun(&b, &cb, "tea", T + H).is_none() && have_fun(&b, &cb, "war", T).is_none());
        let back = send_home(&b, &cb, "food:kibble", 0, T + 2.0 * H).unwrap();
        assert!(guest(&b).is_none() && send_home(&b, &cb, "", 0, T).is_err());
        assert_eq!(return_codes(&b)[0].1, back);
        assert!(open(&b, &cb, &code, T + 3.0 * H).is_err() && open(&b, &cb, &back, T + 3.0 * H).is_err(), "neither works at the host's");
        open(&a, &ca, &back, T + 4.0 * H).unwrap();
        assert!(trip(&a).is_none() && !pet(&a, 1).unwrap().visiting);
        assert_eq!(kibble(&a), 6);
        assert!(open(&a, &ca, &back, T + 5.0 * H).is_err() && kibble(&a) == 6 && postcards(&a).len() == 1);
        assert_eq!(postcards(&a)[0].did, ["tea"]);
    }

    #[test]
    fn nobody_gets_stuck_and_a_late_postcard_still_counts() {
        let ((a, ca), (b, cb)) = (home("late_a"), home("late_b"));
        let code = start_trip(&a, &ca, "", 0, T).unwrap();
        open(&b, &cb, &code, T).unwrap();
        assert!(tick(&a, &ca, T + 71.0 * H).is_empty() && tick(&b, &cb, T + 47.0 * H).is_empty());
        assert_eq!((tick(&b, &cb, T + 49.0 * H).len(), tick(&a, &ca, T + 73.0 * H).len()), (1, 1));
        assert!(tick(&a, &ca, T + 74.0 * H).is_empty() && trip(&a).is_none() && guest(&b).is_none());
        // She already set off again: the old postcard arrives, the new trip goes on.
        start_trip(&a, &ca, "", 0, T + 80.0 * H).unwrap();
        open(&a, &ca, &return_codes(&b)[0].1, T + 81.0 * H).unwrap();
        assert!(trip(&a).is_some() && postcards(&a).len() == 1);
        // Clock set back by a week, or called home: she is there.
        assert_eq!(tick(&a, &ca, T - 90.0 * H).len(), 1);
        start_trip(&a, &ca, "", 0, T).unwrap();
        assert!(come_home(&a, &ca, T).is_some() && come_home(&a, &ca, T).is_none());
        // Old invitations are not opened any more.
        let (c, cc) = home("late_c");
        assert!(open(&c, &cc, &code, T + 15.5 * 24.0 * H).is_err() && guest(&c).is_none());
    }

    #[test]
    fn forged_and_damaged_codes_are_refused() {
        let good = Letter { back: false, id: "0123456789ab".into(), day: day_of(T), gift: "toy:ball".into(), greet: 2, species: "cat_mochi".into(), name: "Mia ♥".into(), did: vec![] };
        assert_eq!(decode(&encode(&good)), Ok(good.clone()));
        let own = Letter { species: custom::CustomChar { worn: vec!["beanie".into(), "cozy_scarf".into(), "angel_wings".into(), "teacup".into()], pattern: "stripes".into(), ..custom::CustomChar::preset("cat") }.id(), name: clean_name(&"🐱".repeat(24)), did: FUN.iter().map(|f| f.0.to_string()).collect(), ..good.clone() };
        assert_eq!(decode(&encode(&own)), Ok(own.clone()));
        // The longest possible code fits its length byte: longest pieces of clothing, gift and name.
        let body = custom::CustomChar::preset("cat").id();
        let mut long: Vec<&str> = crate::accessories::ACCESSORY_NAMES.iter().copied().filter(|a| crate::accessories::is_accessory_allowed(custom::body_id(&body), a)).collect();
        long.sort_by_key(|a| std::cmp::Reverse(a.len()));
        let gift = shop::CATALOG.iter().map(|i| i.id).filter(|i| is_gift(i)).max_by_key(|i| i.len()).unwrap();
        let worn = long.iter().take(custom::MAX_WORN).map(|a| a.to_string()).collect();
        let longest = Letter { back: true, gift: gift.into(), species: custom::CustomChar { worn, pattern: "stripes".into(), ..custom::CustomChar::preset("cat") }.id(), ..own };
        assert_eq!(decode(&encode(&longest)), Ok(longest));
        let bad = [
            Letter { id: "../../etc/xx".into(), ..good.clone() }, Letter { gift: "home:bed".into(), ..good.clone() }, Letter { gift: "bank:999".into(), ..good.clone() },
            Letter { greet: 99, ..good.clone() }, Letter { species: "cat_nobody".into(), ..good.clone() }, Letter { species: "custom~cat".into(), ..good.clone() },
            Letter { name: "a\u{202E}b".into(), ..good.clone() }, Letter { name: "x".repeat(25), ..good.clone() }, Letter { name: "".into(), ..good.clone() },
            Letter { name: "a\nb".into(), ..good.clone() }, Letter { did: vec!["war".into()], ..good.clone() }, Letter { day: -5, ..good.clone() },
        ];
        for l in bad {
            assert!(decode(&encode(&l)).is_err(), "{l:?}");
        }
        let code = encode(&good);
        // One wrong character anywhere, or a missing end, is noticed.
        for i in PREFIX.len()..code.len() {
            let mut c = code.clone().into_bytes();
            if c[i] != b'-' {
                c[i] = if c[i] == b'7' { b'8' } else { b'7' };
                let last = i + 1 == code.len(); // the last character may only hold filler bits
                assert!(last || decode(std::str::from_utf8(&c).unwrap()).is_err(), "{i}");
            }
        }
        for junk in ["", "hallo", "KYLIE-", "KYLIE-ü", "KYLIE-0", &code[..code.len() - 5], "KYLIE-Fan"] {
            assert!(decode(junk).is_err(), "{junk}");
        }
    }
}
