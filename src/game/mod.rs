//! 7.0 life simulation: pets with life stages, money, shops, careers and a play-money market.
//! Each profile has its own game tables (see memory_store). Every system can be
//! switched off in config `game.*`; nothing here ever uses real money or the network.

pub mod bonds;
pub mod career;
pub mod goals;
pub mod market;
pub mod money;
pub mod review;
pub mod shop;
pub mod sim;
pub mod village;
pub mod visit;

use crate::config::Config;
use crate::memory_store::MemoryStore;
use rusqlite::{params, OptionalExtension};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    Egg,
    Baby,
    Kitten,
    Juvenile,
    Teen,
    Adult,
    Experienced,
}

impl Stage {
    pub const ALL: [Stage; 7] = [Stage::Egg, Stage::Baby, Stage::Kitten, Stage::Juvenile, Stage::Teen, Stage::Adult, Stage::Experienced];

    pub fn from_i(i: i64) -> Stage {
        Self::ALL[(i.clamp(0, 6)) as usize]
    }

    pub fn label(self) -> &'static str {
        let (de, en) = match self {
            Stage::Egg => ("Ei", "Egg"),
            Stage::Baby => ("Baby", "Baby"),
            Stage::Kitten => ("Kätzchen", "Kitten"),
            Stage::Juvenile => ("Jungtier", "Juvenile"),
            Stage::Teen => ("Teenager", "Teen"),
            Stage::Adult => ("Erwachsen", "Adult"),
            Stage::Experienced => ("Erfahren", "Experienced"),
        };
        crate::dialogs::bi(de, en)
    }

    /// Drawing scale relative to the adult (adult and experienced are exactly 1.0: Kylie stays bit-identical).
    pub fn scale(self) -> f32 {
        match self {
            Stage::Egg => 0.45,
            Stage::Baby => 0.5,
            Stage::Kitten => 0.62,
            Stage::Juvenile => 0.74,
            Stage::Teen => 0.87,
            Stage::Adult | Stage::Experienced => 1.0,
        }
    }

    pub fn is_adult(self) -> bool {
        self >= Stage::Adult
    }
}

/// Growth speed presets: active days needed to *reach* each stage (Egg..Experienced).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speed {
    Fast,
    Normal,
    Slow,
    Realistic,
}

impl Speed {
    pub const ALL: [Speed; 4] = [Speed::Fast, Speed::Normal, Speed::Slow, Speed::Realistic];

    pub fn thresholds(self) -> [u32; 7] {
        match self {
            Speed::Fast => [0, 1, 3, 6, 10, 15, 30],
            Speed::Normal => [0, 1, 4, 11, 22, 36, 90],
            Speed::Slow => [0, 1, 8, 22, 45, 75, 150],
            Speed::Realistic => [0, 1, 15, 45, 90, 180, 365],
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Speed::Fast => "fast",
            Speed::Normal => "normal",
            Speed::Slow => "slow",
            Speed::Realistic => "realistic",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Speed::Fast => crate::dialogs::bi("Schnell", "Fast"),
            Speed::Normal => "Normal",
            Speed::Slow => crate::dialogs::bi("Langsam", "Slow"),
            Speed::Realistic => crate::dialogs::bi("Realistisch", "Realistic"),
        }
    }

    pub fn from_cfg(cfg: &Config) -> Speed {
        let id = cfg.get_str("game.speed", "normal");
        Self::ALL.into_iter().find(|s| s.id() == id).unwrap_or(Speed::Normal)
    }

    /// Stage and percent towards the next stage for a fractional number of active days.
    pub fn stage_at(self, days: f64) -> (Stage, f64) {
        let t = self.thresholds();
        let i = (0..7).rev().find(|&i| days >= t[i] as f64).unwrap_or(0);
        if i == 6 {
            return (Stage::Experienced, 1.0);
        }
        let span = (t[i + 1] - t[i]).max(1) as f64;
        (Stage::from_i(i as i64), ((days - t[i] as f64) / span).clamp(0.0, 1.0))
    }

    /// Active days that put a pet at `stage` + `pct` under this speed (keeps percent on switch).
    pub fn days_for(self, stage: Stage, pct: f64) -> f64 {
        let t = self.thresholds();
        let i = stage as usize;
        if i == 6 {
            return t[6] as f64;
        }
        t[i] as f64 + pct.clamp(0.0, 1.0) * (t[i + 1] - t[i]) as f64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Difficulty {
    Cozy,
    Balanced,
    Demanding,
}

impl Difficulty {
    pub fn from_cfg(cfg: &Config) -> Self {
        match cfg.get_str("game.difficulty", "balanced").as_str() {
            "cozy" => Self::Cozy,
            "demanding" => Self::Demanding,
            _ => Self::Balanced,
        }
    }
    /// Multiplier on prices/costs (and inverse on wages).
    pub fn cost(self) -> f64 {
        match self {
            Self::Cozy => 0.75,
            Self::Balanced => 1.0,
            Self::Demanding => 1.3,
        }
    }
}

/// Personality sliders 0..=100, set by the player; what a pet learns on top is `bonds::learn`.
pub const TRAITS: [(&str, &str, &str); 6] = [
    ("playful", "Verspielt", "Playful"),
    ("curious", "Neugierig", "Curious"),
    ("cuddly", "Verschmust", "Cuddly"),
    ("lazy", "Gemütlich", "Lazy"),
    ("brave", "Mutig", "Brave"),
    ("thrifty", "Sparsam", "Thrifty"),
];

#[derive(Debug, Clone)]
pub struct Pet {
    /// Row IDs repeat across profiles. An old UI or simulation snapshot must
    /// never write to the new profile, even after switching away and back.
    revision: u64,
    profile: &'static str,
    pub id: i64,
    pub name: String,
    pub species: String,
    /// Fractional active days lived; stage/percent are derived with the current speed.
    pub days: f64,
    pub last_active_day: Option<String>,
    pub traits: Value,
    /// Learned on top of the sliders (`drift:<id>:<trait>` in stats); read-only here.
    drift: Value,
    /// Only Kylie: she is on a trip to a friend (`visit::start_trip`).
    pub visiting: bool,
    pub habits: Value,
    pub prefs: Value,
    pub house: Value,
    pub hunger: f64,
    pub happiness: f64,
    pub energy: f64,
    pub care_ts: f64,
    pub job: Option<String>,
    pub active: bool,
}

impl Pet {
    fn current(&self, store: &MemoryStore) -> bool {
        self.profile == store.game_profile() && self.revision == store.mode_revision()
    }

    pub fn stage(&self, speed: Speed) -> (Stage, f64) {
        speed.stage_at(self.days)
    }

    /// The player's slider.
    pub fn trait_set(&self, key: &str) -> i64 {
        self.traits[key].as_i64().unwrap_or(50)
    }

    pub fn drift(&self, key: &str) -> i64 {
        self.drift[format!("drift:{}:{key}", self.id)].as_str().and_then(|v| v.parse().ok()).unwrap_or(0)
    }

    /// Slider plus what the pet learned.
    pub fn trait_value(&self, key: &str) -> i64 {
        (self.trait_set(key) + self.drift(key)).clamp(0, 100)
    }

    pub fn cash_account(&self) -> String {
        format!("cash:{}", self.id)
    }
}

fn pet_from_row(r: &rusqlite::Row, store: &MemoryStore) -> rusqlite::Result<Pet> {
    let json = |s: String| serde_json::from_str(&s).unwrap_or(Value::Object(Default::default()));
    Ok(Pet {
        revision: store.mode_revision(),
        profile: store.game_profile(),
        id: r.get(0)?,
        name: r.get(1)?,
        species: r.get(2)?,
        days: r.get(3)?,
        last_active_day: r.get(4)?,
        traits: json(r.get(5)?),
        habits: json(r.get(6)?),
        prefs: json(r.get(7)?),
        house: json(r.get(8)?),
        hunger: r.get(9)?,
        happiness: r.get(10)?,
        energy: r.get(11)?,
        care_ts: r.get(12)?,
        job: r.get(13)?,
        active: r.get::<_, i64>(14)? != 0,
        drift: json(r.get(15)?),
        visiting: r.get(16)?,
    })
}

const PET_COLS: &str = "id, name, species, progress, last_active_day, traits, habits, prefs, house, hunger, happiness, energy, care_ts, job, active,
    (SELECT json_group_object(key, value) FROM stats WHERE key >= 'drift:' || pets.id || ':' AND key < 'drift:' || pets.id || ';'),
    (pets.id = 1 AND EXISTS(SELECT 1 FROM stats WHERE key = 'trip'))";

pub fn pets(store: &MemoryStore) -> Vec<Pet> {
    store
        .with_db(|db| {
            let mut st = db.prepare(&format!("SELECT {PET_COLS} FROM pets ORDER BY id"))?;
            let rows = st.query_map([], |r| pet_from_row(r, store))?.collect::<rusqlite::Result<Vec<_>>>();
            rows
        })
        .unwrap_or_default()
}

pub fn pet(store: &MemoryStore, id: i64) -> Option<Pet> {
    store
        .with_db(|db| db.query_row(&format!("SELECT {PET_COLS} FROM pets WHERE id=?1"), [id], |r| pet_from_row(r, store)).optional())
        .ok()
        .flatten()
}

pub fn save_pet(store: &MemoryStore, p: &Pet) {
    let _ = store.with_db(|db| {
        if !p.current(store) {
            return Ok(0);
        }
        // Only house::update owns the room. A cached pet may predate a placement.
        db.execute(
            "UPDATE pets SET name=?2, species=?3, progress=?4, last_active_day=?5, traits=?6, habits=?7, prefs=?8,
             hunger=?9, happiness=?10, energy=?11, care_ts=?12, job=?13, active=?14 WHERE id=?1",
            params![p.id, p.name, p.species, p.days, p.last_active_day, p.traits.to_string(), p.habits.to_string(),
                p.prefs.to_string(), p.hunger, p.happiness, p.energy, p.care_ts, p.job, p.active as i64],
        )
    });
}

/// Adopt a pet at a freely chosen age. New pets get 25 cash; the shared bank account is not touched.
pub fn adopt(store: &MemoryStore, name: &str, species: &str, stage: Stage, speed: Speed, traits: Value) -> Option<i64> {
    let days = speed.days_for(stage, 0.0);
    let id = store
        .with_db(|db| {
            let tx = db.transaction()?;
            tx.execute(
                "INSERT INTO pets(name, species, progress, born, traits, care_ts, hunger, happiness, energy)
                 VALUES (?1, ?2, ?3, strftime('%s','now'), ?4, strftime('%s','now'), 80, 80, 80)",
                params![name, species, days, traits.to_string()],
            )?;
            let id = tx.last_insert_rowid();
            tx.execute("INSERT OR IGNORE INTO accounts VALUES(?1, 25)", [format!("cash:{id}")])?;
            tx.execute(
                "INSERT INTO ledger(ts, account, delta, balance, memo) VALUES (strftime('%s','now'), ?1, 25, 25, 'Startgeld')",
                [format!("cash:{id}")],
            )?;
            tx.commit()?;
            Ok(id)
        })
        .ok()?;
    log_event(store, Some(id), "adopt", &format!("{name} ist eingezogen"));
    Some(id)
}

/// Pet 1 is Kylie (the 6.x cat). Only a fresh story onboarding starts her as an egg.
/// Existing players can then pick her stage once (`game.stage_chosen`).
pub fn ensure_kylie(cfg: &Config, store: &MemoryStore) {
    let exists = store
        .with_db(|db| db.query_row("SELECT COUNT(*) FROM pets WHERE id=1", [], |r| r.get::<_, i64>(0)))
        .unwrap_or(1);
    if exists > 0 {
        return;
    }
    let speed = Speed::from_cfg(cfg);
    let name = cfg.get_str("pet.name", "Kylie");
    let species = cfg.get_str("pet.character", "cat_mochi");
    let egg = goals::mode(cfg) == "story" && cfg.get_bool("game.start_as_egg", false);
    let stage = if egg { Stage::Egg } else { Stage::Adult };
    let saved = store.with_db(|db| {
        let tx = db.transaction()?;
        tx.execute(
            "INSERT INTO pets(id, name, species, progress, born, care_ts) VALUES (1, ?1, ?2, ?3, strftime('%s','now'), strftime('%s','now'))",
            params![name, species, speed.days_for(stage, 0.0)],
        )?;
        if store.game_profile() == "sandbox" {
            tx.execute("UPDATE pets SET house=COALESCE((SELECT value FROM story WHERE profile='sandbox' AND key='migration:room'), house) WHERE id=1", [])?;
            tx.execute("DELETE FROM story WHERE profile='sandbox' AND key='migration:room'", [])?;
        }
        // After a full wipe the accounts, ledger and pantry are gone too (the v1 migration that
        // seeded them does not run again): re-seed them so balances match the ledger.
        for (acc, start) in [("cash:1", 25), ("bank", 50)] {
            if tx.execute("INSERT OR IGNORE INTO accounts VALUES(?1, ?2)", params![acc, start])? == 1 {
                tx.execute(
                    "INSERT INTO ledger(ts, account, delta, balance, memo) VALUES (strftime('%s','now'), ?1, ?2, ?2, 'Start 7.0')",
                    params![acc, start],
                )?;
            }
        }
        tx.execute("INSERT OR IGNORE INTO inventory VALUES('shared', 'food:kibble', 6)", [])?;
        tx.commit()
    });
    if egg && saved.is_ok() {
        cfg.set_bool("game.stage_chosen", true);
        cfg.set_bool("game.start_as_egg", false);
        cfg.save();
    }
}

/// Keep pet 1's name/species in step with the classic settings fields.
pub fn sync_kylie(cfg: &Config, store: &MemoryStore) {
    if let Some(mut p) = pet(store, 1) {
        let (name, species) = (cfg.get_str("pet.name", "Kylie"), cfg.get_str("pet.character", "cat_mochi"));
        if p.name != name || p.species != species {
            p.name = name;
            p.species = species;
            save_pet(store, &p);
        }
    }
}

/// Switch the growth speed while keeping every pet's stage and percent (retired pets too).
/// ponytail: Experienced pets past the last threshold are clamped to it; nothing grows beyond.
pub fn set_speed(cfg: &Config, store: &MemoryStore, new: Speed) {
    let old = Speed::from_cfg(cfg);
    if old != new {
        for mut p in pets(store) {
            let (st, pct) = old.stage_at(p.days);
            p.days = new.days_for(st, pct);
            save_pet(store, &p);
        }
    }
    cfg.set_str("game.speed", new.id());
    cfg.save();
}

pub fn log_event(store: &MemoryStore, pet: Option<i64>, kind: &str, text: &str) {
    let _ = store.with_db(|db| {
        db.execute(
            "INSERT INTO events(ts, pet_id, kind, text) VALUES (strftime('%s','now'), ?1, ?2, ?3)",
            params![pet, kind, text],
        )
    });
}

pub fn recent_events(store: &MemoryStore, limit: i64) -> Vec<(f64, String)> {
    store
        .with_db(|db| {
            let mut st = db.prepare("SELECT ts, text FROM events ORDER BY id DESC LIMIT ?1")?;
            let rows = st.query_map([limit], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<_>>>();
            rows
        })
        .unwrap_or_default()
}

/// End of the "hide everything" timer, or 0.0 when nothing is hidden (also clears an expired timer).
pub fn hidden_until(cfg: &Config) -> f64 {
    let until = cfg.get_f64("game.hide_until", 0.0);
    let now = chrono::Local::now().timestamp() as f64;
    if until > now {
        until
    } else {
        if until != 0.0 {
            cfg.set_f64("game.hide_until", 0.0);
        }
        0.0
    }
}

/// Hide pet, snow and world for `minutes` (0 = show again now). The simulation keeps running.
pub fn hide_for(cfg: &Config, minutes: u64) {
    let until = if minutes == 0 { 0.0 } else { chrono::Local::now().timestamp() as f64 + minutes as f64 * 60.0 };
    cfg.set_f64("game.hide_until", until);
    cfg.save();
}

pub fn enabled(cfg: &Config, system: &str) -> bool {
    cfg.get_bool(&format!("game.{system}"), true)
}

/// Secrets in this profile unlock shop goods and market tickers.
pub fn discoveries(store: &MemoryStore) -> usize {
    store
        .with_db(|db| db.query_row("SELECT COUNT(*) FROM story WHERE profile=?1 AND key LIKE 'found:%'", [store.game_profile()], |r| r.get::<_, i64>(0)))
        .unwrap_or(0)
        .max(0) as usize
}

/// Reports a "first time" game event to the story once per profile (tabs call this every frame).
pub fn fire_first(store: &MemoryStore, cfg: &Config, name: &str) {
    if !crate::story::Story::new(store, crate::story::profile(cfg)).event_seen(name) {
        crate::story::fire(store, cfg, name);
    }
}

#[cfg(test)]
pub(crate) fn test_store(tag: &str) -> MemoryStore {
    let dir = std::env::temp_dir().join(format!("dc_game_{tag}_{}", format!("{}_{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())));
    let _ = std::fs::remove_dir_all(&dir);
    MemoryStore::open(dir.join("mochi.db")).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_thresholds_and_percent_survive_speed_change() {
        assert_eq!(Speed::Normal.stage_at(0.5).0, Stage::Egg);
        assert_eq!(Speed::Normal.stage_at(1.0).0, Stage::Baby);
        assert_eq!(Speed::Fast.stage_at(15.0).0, Stage::Adult);
        assert_eq!(Speed::Realistic.stage_at(364.0).0, Stage::Adult);
        assert_eq!(Speed::Realistic.stage_at(400.0), (Stage::Experienced, 1.0));
        let (st, pct) = Speed::Normal.stage_at(16.5); // Juvenile 11..22 → 50 %
        assert_eq!(st, Stage::Juvenile);
        assert!((pct - 0.5).abs() < 1e-9);
        let slow = Speed::Slow.days_for(st, pct);
        assert_eq!(Speed::Slow.stage_at(slow).0, Stage::Juvenile);
        assert!((Speed::Slow.stage_at(slow).1 - 0.5).abs() < 1e-9);
        assert_eq!(Stage::Adult.scale(), 1.0);
    }

    #[test]
    fn kylie_and_adoption() {
        let store = test_store("pets");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        ensure_kylie(&cfg, &store);
        let id = adopt(&store, "Luna", "cat_luna", Stage::Kitten, Speed::Normal, serde_json::json!({"playful": 80})).unwrap();
        let all = pets(&store);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].name, "Kylie");
        assert_eq!(all[0].stage(Speed::Normal).0, Stage::Adult);
        assert_eq!(pet(&store, id).unwrap().stage(Speed::Normal).0, Stage::Kitten);
        assert_eq!(pet(&store, id).unwrap().trait_value("playful"), 80);
        assert_eq!(money::balance(&store, &format!("cash:{id}")), 25);
    }

    #[test]
    fn kylie_after_wipe_has_ledger_and_kibble() {
        let store = test_store("wipe");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        store.wipe_everything();
        ensure_kylie(&cfg, &store);
        for acc in ["cash:1", "bank"] {
            let sum: i64 = store
                .with_db(|db| db.query_row("SELECT COALESCE(SUM(delta), 0) FROM ledger WHERE account=?1", [acc], |r| r.get(0)))
                .unwrap();
            assert_eq!(sum, money::balance(&store, acc), "{acc}");
        }
        assert_eq!(money::qty(&store, "shared", "food:kibble"), 6);
    }

    #[test]
    fn set_speed_keeps_stage_and_percent() {
        let store = test_store("speed");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        let id = adopt(&store, "Luna", "cat_luna", Stage::Juvenile, Speed::Normal, serde_json::json!({})).unwrap();
        let mut luna = pet(&store, id).unwrap();
        luna.days = 16.5; // Juvenile 50 % under Normal
        luna.active = false; // retired pets convert too
        save_pet(&store, &luna);
        set_speed(&cfg, &store, Speed::Slow);
        assert_eq!(cfg.get_str("game.speed", ""), "slow");
        let (st, pct) = pet(&store, id).unwrap().stage(Speed::Slow);
        assert_eq!(st, Stage::Juvenile);
        assert!((pct - 0.5).abs() < 1e-9);
        assert_eq!(pet(&store, 1).unwrap().stage(Speed::Slow), (Stage::Adult, 0.0));
        set_speed(&cfg, &store, Speed::Slow); // no-op
        assert!((pet(&store, id).unwrap().stage(Speed::Slow).1 - 0.5).abs() < 1e-9);
    }
}
