//! 7.0 goals: game modes, focus sessions, expeditions, friendships between pets, visits,
//! the daily-visit streak and life-sim achievements. Daily/weekly tasks live in `crate::quests`,
//! season story chapters in `season_world::stories`.
//! Everything is kept in `stats` keys; every payout is guarded by a one-time `claim` key, so a
//! stale pet copy, a restart or a double tick can never pay twice.

use super::{log_event, money, pet, pets, save_pet, shop, Pet, Speed, Stage};
use crate::config::Config;
use crate::dialogs::bi;
use crate::memory_store::MemoryStore;
use chrono::{Duration, NaiveDate, TimeZone};
use rusqlite::{params, OptionalExtension};

/// Inserts `key` once; true only for the caller that inserted it (atomic in SQLite).
pub fn claim(store: &MemoryStore, key: &str) -> bool {
    store
        .with_db(|db| db.execute("INSERT OR IGNORE INTO stats(key, value) VALUES (?1, '1')", [key]))
        .map(|n| n == 1)
        .unwrap_or(false)
}

fn set_if_changed(store: &MemoryStore, key: &str, value: &str) {
    if store.get_stat(key).as_deref() != Some(value) {
        store.set_stat(key, value);
    }
}

fn stat_f(store: &MemoryStore, key: &str) -> f64 {
    store.get_stat(key).and_then(|v| v.parse().ok()).unwrap_or(0.0)
}

pub(crate) fn local_day(now: f64) -> NaiveDate {
    chrono::Local.timestamp_opt(now as i64, 0).single().map_or_else(|| chrono::Local::now().date_naive(), |d| d.date_naive())
}

// ---------- growth ----------

/// A success (reached goal, focus session, finished expedition or story adventure) grants the
/// participating pet one active day, at most once per calendar day. Forward only: a clock set
/// back never grants again. Calendar rollover and absence grant nothing. Returns a stage line.
pub fn grow(store: &MemoryStore, cfg: &Config, pet_id: i64, day: NaiveDate) -> Option<String> {
    let speed = Speed::from_cfg(cfg);
    let before = pet(store, pet_id).filter(|p| p.active)?.stage(speed).0;
    let step = if cfg.get_bool("game.growth_paused", false) { 0.0 } else { 1.0 };
    let granted = store
        .with_db(|db| {
            let tx = db.transaction()?;
            // ponytail: a stats key instead of a pets.last_growth_day column (no schema change).
            let n = tx.execute(
                "INSERT INTO stats(key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value WHERE excluded.value > stats.value",
                params![format!("growth_day:{pet_id}"), day.format("%Y-%m-%d").to_string()],
            )?;
            if n == 1 {
                // Paused growth still counts the active day (market unlock), just not the stage.
                tx.execute("UPDATE pets SET active_days = active_days + 1, progress = progress + ?2 WHERE id=?1", params![pet_id, step])?;
            }
            tx.commit()?;
            Ok(n == 1)
        })
        .unwrap_or(false);
    let p = pet(store, pet_id).filter(|_| granted)?;
    cfg.set_i64("game.pet_rev", cfg.get_i64("game.pet_rev", 0) + 1);
    let after = p.stage(speed).0;
    if after == before {
        return None;
    }
    if p.id != 1 && after == Stage::Adult {
        store.set_stat("life_grew_up", "1");
    }
    let line = format!("🎉 {} ist jetzt {}!", p.name, after.label());
    log_event(store, Some(p.id), "stage", &line);
    Some(line)
}

/// A success every pet at home took part in (a reached goal, a finished story adventure): one
/// active day each, capped by `grow` at one per calendar day.
pub fn grow_home(store: &MemoryStore, cfg: &Config, now: f64) -> Vec<String> {
    let day = local_day(now);
    pets(store).iter().filter(|p| !is_away(p, now)).filter_map(|p| grow(store, cfg, p.id, day)).collect()
}

/// Daily and weekly tasks are claimed in `crate::quests` (`qdone:` / `wdone:` keys). Each one
/// seen here for the first time is a reached goal for every pet at home (they all took part).
/// Every unseen key counts, whatever its date, so a task claimed just before quitting is not
/// lost when the app reopens days later.
fn settle_quests(store: &MemoryStore, cfg: &Config, now: f64) -> Vec<String> {
    let day = local_day(now);
    // Once: keys from before 7.0 (older than yesterday / this week) count as seen, so the update
    // does not fire the whole quest history at once.
    if claim(store, "quests_seen_v7") {
        let _ = store.with_db(|db| {
            db.execute(
                "INSERT OR IGNORE INTO stats(key, value) SELECT 'seen:' || key, '1' FROM stats
                 WHERE (key LIKE 'qdone:%' AND key < ?1) OR (key LIKE 'wdone:%' AND key < ?2)",
                params![format!("qdone:{}:", (day - Duration::days(1)).format("%Y-%m-%d")), format!("wdone:{}:", crate::quests::week_key(day))],
            )
        });
    }
    let keys: Vec<String> = store
        .with_db(|db| {
            let mut st = db.prepare(
                "SELECT key FROM stats s WHERE (key LIKE 'qdone:%' OR key LIKE 'wdone:%')
                 AND NOT EXISTS (SELECT 1 FROM stats t WHERE t.key = 'seen:' || s.key) ORDER BY key",
            )?;
            let rows = st.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<_>>>();
            rows
        })
        .unwrap_or_default();
    let mut lines = Vec::new();
    for k in keys {
        if claim(store, &format!("seen:{k}")) {
            crate::story::fire(store, cfg, "goal_done");
            lines.extend(grow_home(store, cfg, now));
        }
    }
    lines
}

/// Tiny deterministic hash for rewards, so a re-run of the same expedition gives the same loot.
fn mix(a: u64, b: u64) -> u64 {
    let mut h = a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b;
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^ (h >> 29)
}

// ---------- game modes ----------

pub const MODES: [(&str, &str, &str, &str, &str); 3] = [
    ("story", "📖 Geschichte", "📖 Story", "Eine sanfte Einführung in fünf kleinen Schritten.", "A gentle intro in five little steps."),
    ("sandbox", "🧸 Sandkasten", "🧸 Sandbox", "Eigener Spielstand mit separaten Tieren und Konten. Alle Börsenwerte sind offen. Die Tiere bleiben mindestens halb satt.", "Separate pets, accounts and progress. All tickers are open and fullness stays at or above 50%."),
    ("desktop", "🖥 Desktop", "🖥 Desktop", "Nur das klassische Haustier – Arbeit und Börse werden ausgeblendet.", "Just the classic desktop pet – work and market are hidden."),
];

pub fn mode(cfg: &Config) -> String {
    cfg.get_str("game.mode", "story")
}

/// Run on the main thread between simulation ticks. The Life dialog waits
/// for the revision to change before using any new snapshot, even on failure.
pub fn set_mode(cfg: &Config, store: &MemoryStore, mode: &str) -> bool {
    let old = self::mode(cfg);
    if !MODES.iter().any(|m| m.0 == mode) || store.select_sandbox(mode == "sandbox").is_err() {
        store.finish_mode_switch();
        return false;
    }
    cfg.set_str("game.mode", mode);
    if (old == "sandbox") != (mode == "sandbox") {
        super::ensure_kylie(cfg, store);
        if pet(store, 1).is_none() {
            cfg.set_str("game.mode", &old);
            let _ = store.select_sandbox(old == "sandbox");
            store.finish_mode_switch();
            return false;
        }
        super::sync_kylie(cfg, store);
        cfg.set_i64("game.house_rev", cfg.get_i64("game.house_rev", 0) + 1);
        cfg.set_i64("game.pet_rev", cfg.get_i64("game.pet_rev", 0) + 1);
    }
    let desktop = mode == "desktop";
    cfg.set_bool("game.tab_work", !desktop);
    cfg.set_bool("game.tab_market", !desktop);
    cfg.save();
    store.finish_mode_switch();
    true
}

/// Sandbox keeps everyone at least half full; used inside the sim's hourly loop.
pub fn hunger_floor(cfg: &Config) -> f64 {
    if mode(cfg) == "sandbox" {
        50.0
    } else {
        0.0
    }
}

pub const STORY_STEPS: usize = 5;

pub fn story_step(cfg: &Config) -> usize {
    cfg.get_i64("game.story_step", 0).clamp(0, STORY_STEPS as i64) as usize
}

pub fn set_story_step(cfg: &Config, step: usize) {
    cfg.set_i64("game.story_step", step.min(STORY_STEPS) as i64);
    cfg.save();
}

// ---------- focus sessions ----------

pub const FOCUS_MIN: f64 = 25.0;
pub const FOCUS_REWARD: i64 = 15;

/// (pet id, end time) of the running focus session.
pub fn focus(store: &MemoryStore) -> Option<(i64, f64)> {
    let until = stat_f(store, "focus:until");
    (until > 0.0).then(|| (stat_f(store, "focus:pet") as i64, until))
}

pub fn start_focus(store: &MemoryStore, pet_id: i64, now: f64, minutes: f64) {
    store.set_stat("focus:pet", &pet_id.to_string());
    store.set_stat("focus:min", &minutes.to_string());
    store.set_stat("focus:until", &(now + minutes * 60.0).to_string());
}

/// Length of the running or last session in minutes.
pub fn focus_minutes(store: &MemoryStore) -> f64 {
    Some(stat_f(store, "focus:min")).filter(|m| *m > 0.0).unwrap_or(FOCUS_MIN)
}

/// 25 minutes pay as always; other lengths in proportion.
pub fn focus_reward(minutes: f64) -> i64 {
    (minutes / FOCUS_MIN * FOCUS_REWARD as f64).round() as i64
}

pub fn cancel_focus(store: &MemoryStore) {
    store.set_stat("focus:until", "0");
}

fn settle_focus(store: &MemoryStore, cfg: &Config, now: f64) -> Vec<String> {
    let Some((pid, until)) = focus(store).filter(|f| f.1 <= now) else { return Vec::new() };
    cancel_focus(store);
    if !claim(store, &format!("focus_paid:{}", until as i64)) {
        return Vec::new();
    }
    let minutes = focus_minutes(store);
    let coins = focus_reward(minutes);
    crate::quests::reward(store, coins, "Fokuszeit");
    crate::planner::add_focus(store, local_day(until), minutes as i64);
    let _ = crate::achievements::record_achievement_event(store, "focus_sessions_done", 1);
    let _ = crate::quests::record(store, "focus");
    let name = pet(store, pid).map_or_else(String::new, |p| p.name);
    let line = if crate::dialogs::is_en() {
        format!("⏱ Focus done! {name} worked right along with you. +{coins}🍪")
    } else {
        format!("⏱ Fokuszeit geschafft! {name} hat fleißig mitgearbeitet. +{coins}🍪")
    };
    log_event(store, Some(pid), "focus", &line);
    crate::story::fire(store, cfg, "goal_done");
    let mut lines = vec![line];
    lines.extend(grow(store, cfg, pid, local_day(now)));
    lines
}

// ---------- expeditions ----------

/// (minutes, base coins, German, English)
pub const TRIPS: [(u32, i64, &str, &str); 3] = [
    (30, 8, "Kurzer Ausflug", "Short trip"),
    (120, 25, "Wanderung", "Hike"),
    (480, 70, "Große Reise", "Big journey"),
];

const TALES: [(&str, &str); 6] = [
    ("hat am Bach einen glitzernden Kiesel gefunden.", "found a sparkly pebble by the brook."),
    ("hat mit einem Igel Freundschaft geschlossen.", "made friends with a hedgehog."),
    ("ist auf einem Hügel eingeschlafen und hat von Fischen geträumt.", "napped on a hill and dreamed of fish."),
    ("hat den Weg durch den Nebelwald gefunden.", "found the way through the misty forest."),
    ("hat einer Eule beim Sternezählen geholfen.", "helped an owl count the stars."),
    ("kam mit Blättern im Fell und einem breiten Grinsen zurück.", "came back with leaves in the fur and a big grin."),
];

pub fn away_until(p: &Pet) -> Option<f64> {
    p.habits["expedition_until"].as_f64()
}

/// Away pets are hidden from the desktop companions; `active` stays untouched.
pub fn is_away(p: &Pet, now: f64) -> bool {
    p.visiting || away_until(p).is_some_and(|u| u > now)
}

/// Adopted adults only: Kylie is the main desktop window and stays home.
pub fn can_travel(cfg: &Config, p: &Pet) -> bool {
    p.id != 1
        && p.active
        && p.stage(Speed::from_cfg(cfg)).0.is_adult()
        && away_until(p).is_none()
        && !matches!(super::career::shift_state(cfg, p), super::career::Shift::Working { .. })
}

pub fn start_expedition(cfg: &Config, store: &MemoryStore, pet_id: i64, trip: usize, now: f64) -> bool {
    let (Some(mut p), Some(t)) = (pet(store, pet_id), TRIPS.get(trip)) else { return false };
    if !can_travel(cfg, &p) {
        return false;
    }
    // ponytail: read-modify-write of habits like career shifts; the payout itself is claim-guarded.
    p.habits["expedition_until"] = serde_json::json!(now + t.0 as f64 * 60.0);
    p.habits["expedition_trip"] = serde_json::json!(trip);
    save_pet(store, &p);
    let _ = crate::quests::record(store, "expedition");
    let line = if crate::dialogs::is_en() { format!("🎒 {} set off: {}", p.name, t.3) } else { format!("🎒 {} ist aufgebrochen: {}", p.name, t.2) };
    log_event(store, Some(p.id), "expedition", &line);
    true
}

/// Pays a finished expedition once (also after any absence) and brings the pet home.
fn settle_expedition(store: &MemoryStore, cfg: &Config, p: &Pet, now: f64) -> Vec<String> {
    let Some(until) = away_until(p).filter(|u| *u <= now) else { return Vec::new() };
    let paid = claim(store, &format!("exp:{}:{}", p.id, until as i64));
    if let Some(mut fresh) = pet(store, p.id) {
        if let Some(h) = fresh.habits.as_object_mut() {
            h.remove("expedition_until");
            h.remove("expedition_trip");
        }
        save_pet(store, &fresh);
    }
    if !paid {
        return Vec::new();
    }
    let trip = TRIPS[(p.habits["expedition_trip"].as_u64().unwrap_or(0) as usize).min(TRIPS.len() - 1)];
    let r = mix(p.id as u64, until as u64);
    let coins = trip.1 + (r % (trip.1 as u64 / 2 + 1)) as i64;
    money::earn(store, &p.cash_account(), coins, "Expedition");
    let foods: Vec<&shop::Item> = shop::CATALOG.iter().filter(|i| i.kind == shop::Kind::Food).collect();
    let food = foods[(r >> 8) as usize % foods.len()];
    let n = 1 + (trip.0 / 240) as i64;
    let _ = store.with_db(|db| {
        let tx = db.transaction()?;
        if money::add_item(&tx, &p.id.to_string(), food.id, n).is_ok() {
            tx.commit()?;
        }
        Ok(())
    });
    let (de, en) = TALES[(r >> 16) as usize % TALES.len()];
    let line = if crate::dialogs::is_en() {
        format!("🎒 {} is back and {en} +{coins}🍪, {n}× {} {}", p.name, food.icon, food.en)
    } else {
        format!("🎒 {} ist zurück und {de} +{coins}🍪, {n}× {} {}", p.name, food.icon, food.de)
    };
    log_event(store, Some(p.id), "expedition", &line);
    for key in ["brave", "curious"] {
        super::bonds::learn(store, p.id, key, 1, local_day(now));
    }
    let mut lines = vec![line];
    lines.extend(grow(store, cfg, p.id, local_day(now)));
    lines
}

// ---------- friendships & visits ----------

fn pair_key(a: i64, b: i64) -> String {
    format!("friend:{}:{}", a.min(b), a.max(b))
}

/// Affinity 0..=100 between two pets.
pub fn affinity(store: &MemoryStore, a: i64, b: i64) -> f64 {
    stat_f(store, &pair_key(a, b))
}

pub fn hearts(aff: f64) -> usize {
    (aff / 20.0).floor().clamp(0.0, 5.0) as usize
}

pub(crate) fn add_affinity(store: &MemoryStore, a: i64, b: i64, gain: f64) -> f64 {
    let v = (affinity(store, a, b) + gain).clamp(0.0, 100.0);
    store.set_stat(&pair_key(a, b), &format!("{v:.3}"));
    v
}

/// "Zusammen spielen": a big boost once per pair and day, a small one after that.
pub fn play_together(store: &MemoryStore, a: i64, b: i64, day: NaiveDate) -> f64 {
    let now = chrono::Local::now().timestamp() as f64;
    if a == b || [a, b].iter().any(|id| pet(store, *id).is_some_and(|p| is_away(&p, now))) {
        return 0.0;
    }
    let (lo, hi) = (a.min(b), a.max(b));
    // One play per pair every 10 minutes: no spam-clicking quests or hearts full.
    let slot = (chrono::Local::now().timestamp() / 600) as i64;
    if !claim(store, &format!("playslot:{slot}:{lo}:{hi}")) {
        return 0.0;
    }
    let making_up = super::bonds::quarrel(store).is_some_and(|q| super::bonds::between(&q, a, b));
    if making_up {
        super::bonds::make_peace(store, "play", now);
    }
    let first = claim(store, &format!("playpair:{day}:{lo}:{hi}"));
    let gain = if first { 8.0 } else { 2.0 };
    add_affinity(store, a, b, gain);
    // Keep the reconciliation itself as the memory when play settled a quarrel.
    if first && !making_up {
        if let (Some(one), Some(two)) = (pet(store, a), pet(store, b)) {
            let line = if crate::dialogs::is_en() {
                format!("{} hid the yarn. {} found it under a cushion!", one.name, two.name)
            } else {
                format!("{} hat das Wollknäuel versteckt. {} fand es unter einem Kissen!", one.name, two.name)
            };
            super::bonds::remember(store, &[a, b], crate::windows::pet_window::feelings::Feeling::Playful, now, &line);
        }
    }
    let _ = crate::quests::record(store, "play");
    gain
}

/// Pets that are home together grow closer: ~3 points per hour the app runs.
/// ponytail: one stat write per pair and tick (≤ 15 pairs at 6 pets); batch in one tx if it shows up.
pub(crate) fn grow_friendships(store: &MemoryStore, all: &[Pet], now: f64) {
    let last = stat_f(store, "friend_ts");
    store.set_stat("friend_ts", &now.to_string());
    let dt_h = if last > 0.0 { (now - last).clamp(0.0, 120.0) / 3600.0 } else { 0.0 };
    if dt_h <= 0.0 {
        return;
    }
    let cross = super::bonds::quarrel(store);
    let home: Vec<i64> = all.iter().filter(|p| p.active && !is_away(p, now)).map(|p| p.id).collect();
    for (i, a) in home.iter().enumerate() {
        for b in &home[i + 1..] {
            if !cross.as_ref().is_some_and(|q| super::bonds::between(q, *a, *b)) {
                add_affinity(store, *a, *b, 3.0 * dt_h);
            }
        }
    }
}

pub const VISIT_SECS: f64 = 600.0;

/// (id, German button, English button, German result, English result). `visit:<id>` is also the
/// furniture drawing that stands on the desktop until the visit ends.
pub const ACTIVITIES: [(&str, &str, &str, &str, &str); 2] = [
    ("tea", "🫖 Zusammen Tee kochen", "🫖 Make tea together", "{a} und {b} pusten in ihre Tassen, bis der Dampf eine kleine Pfote malt.", "{a} and {b} blow on their cups until the steam draws a little paw."),
    ("globe", "🔮 Schneekugel schütteln", "🔮 Shake the snow globe", "{a} hält, {b} schüttelt. Dann schauen beide zu, bis die letzte Flocke liegt.", "{a} holds, {b} shakes. Then they both watch until the last flake has settled."),
];

/// The activity shared during the visit ending at `until`.
pub fn shared_activity(store: &MemoryStore, until: f64) -> Option<&'static (&'static str, &'static str, &'static str, &'static str, &'static str)> {
    let v = store.get_stat("visit:shared")?;
    let id = v.strip_prefix(&format!("{until}|"))?;
    ACTIVITIES.iter().find(|a| a.0 == id)
}

/// The result line of an activity between Kylie and her guest.
pub fn activity_line(act: &(&str, &str, &str, &str, &str), kylie: &str, guest: &str) -> String {
    bi(act.3, act.4).replace("{a}", kylie).replace("{b}", guest)
}

/// Shares one small activity with the current visitor, at most once per visit: the mark, the
/// friendship and the journal line are one transaction.
pub fn share_activity(store: &MemoryStore, cfg: &Config, id: &str, now: f64) -> bool {
    let Some(act) = ACTIVITIES.iter().find(|a| a.0 == id) else { return false };
    let Some((guest, until)) = visitor(store, now) else { return false };
    let (Some(k), Some(g)) = (pet(store, 1), pet(store, guest)) else { return false };
    let done = store
        .with_db(|db| {
            let tx = db.transaction()?;
            let get = |key: &str| tx.query_row("SELECT value FROM stats WHERE key=?1", [key], |r| r.get::<_, String>(0)).optional();
            let mine = format!("{until}|");
            if get("visit:until")? != Some(until.to_string()) || get("visit:shared")?.is_some_and(|v| v.starts_with(&mine)) {
                return Ok(false);
            }
            let friends = pair_key(1, guest);
            let aff = get(&friends)?.and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            for (key, value) in [("visit:shared", format!("{mine}{id}")), (friends.as_str(), format!("{:.3}", (aff + 4.0).min(100.0)))] {
                tx.execute("INSERT INTO stats(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [key, value.as_str()])?;
            }
            tx.execute(
                "INSERT INTO events(ts, pet_id, kind, text) VALUES (strftime('%s','now'), ?1, 'visit', ?2)",
                params![guest, activity_line(act, &k.name, &g.name)],
            )?;
            tx.commit()?;
            Ok(true)
        })
        .unwrap_or(false);
    if done {
        // The desktop puts the tea or the snow globe down right away.
        use crate::windows::pet_window::feelings::Feeling;
        let feeling = if id == "globe" { Feeling::Amazed } else { Feeling::Joy };
        super::bonds::remember(store, &[1, guest], feeling, now, &activity_line(act, &k.name, &g.name));
        cfg.set_i64("game.pet_rev", cfg.get_i64("game.pet_rev", 0) + 1);
    }
    done
}

/// Only after the player confirmed the invitation in the Ziele tab.
pub fn invite(store: &MemoryStore, pet_id: i64, now: f64) {
    if visitor(store, now).is_some_and(|v| v.0 == pet_id) {
        return; // already here: asking again is not a second visit
    }
    store.set_stat("visit:pet", &pet_id.to_string());
    store.set_stat("visit:until", &(now + VISIT_SECS).to_string());
}

/// The pet currently visiting Kylie on the desktop (shown first among the companions). A guest who
/// retired or left on an expedition is gone; a clock set back does not stretch the visit.
pub fn visitor(store: &MemoryStore, now: f64) -> Option<(i64, f64)> {
    let until = stat_f(store, "visit:until");
    if until <= now || until - now > VISIT_SECS + 60.0 {
        return None;
    }
    if pet(store, 1).is_some_and(|k| k.visiting) {
        return None; // nobody home to visit
    }
    let guest = pet(store, stat_f(store, "visit:pet") as i64).filter(|p| p.active && !is_away(p, now))?;
    Some((guest.id, until))
}

// ---------- streak & achievements ----------

/// Consecutive calendar days the app ran; updated once per day.
pub fn update_streak(store: &MemoryStore, today: NaiveDate) -> i64 {
    let cur = stat_f(store, "streak_days") as i64;
    let last = store.get_stat("streak_last").and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok());
    if last == Some(today) {
        return cur;
    }
    let n = if last == Some(today - Duration::days(1)) { cur + 1 } else { 1 };
    store.set_stat("streak_days", &n.to_string());
    store.set_stat("streak_last", &today.format("%Y-%m-%d").to_string());
    n
}

/// Derives the life-sim achievements from the save; each unlocks (and toasts) exactly once.
pub fn check_achievements(store: &MemoryStore, cfg: &Config) -> Vec<String> {
    let speed = Speed::from_cfg(cfg);
    let all = pets(store);
    let stocks: i64 = store.with_db(|db| db.query_row("SELECT COUNT(*) FROM holdings WHERE qty > 0", [], |r| r.get(0))).unwrap_or(0);
    let best = all.iter().map(|p| money::balance(store, &p.cash_account())).chain([money::balance(store, "bank")]).max().unwrap_or(0);
    let saved = best.max(stat_f(store, "life_savings") as i64);
    set_if_changed(store, "life_savings", &saved.to_string());
    let read = crate::season_world::stories::THEMES.iter().filter(|t| crate::season_world::stories::fully_read(store, **t)).count();
    set_if_changed(store, "stories_read", &read.to_string());
    let streak = stat_f(store, "streak_days") as i64;
    let checks = [
        ("life_adopt", all.iter().any(|p| p.id != 1)),
        ("life_job", all.iter().any(|p| p.job.is_some())),
        ("life_saver", saved >= 100),
        ("life_stock", stocks > 0),
        // ponytail: adopting an adult counts too; we don't track a pet's starting age.
        // Must *grow* up: set by the sim on a stage change, not by adopting an adult.
        ("life_adult", store.get_stat("life_grew_up").is_some()),
        ("life_experienced", all.iter().any(|p| p.stage(speed).0 == Stage::Experienced)),
        ("life_streak7", streak >= 7),
        ("life_stories", read >= crate::season_world::stories::THEMES.len()),
    ];
    let mut lines = Vec::new();
    for (id, ok) in checks {
        if !ok || store.get_stat(&format!("ach_unlocked_{id}")).as_deref() == Some("1") {
            continue;
        }
        if let Some(a) = crate::achievements::unlock_achievement_direct(store, id) {
            let line = format!("🏆 {}: {} {}", bi("Erfolg", "Achievement"), a.icon, a.name());
            log_event(store, None, "achievement", &line);
            lines.push(line);
        }
    }
    lines
}

/// Yesterday without any play makes Kylie a little lazier, a playful one livelier.
pub(crate) fn lazy_day(store: &MemoryStore, now: f64) {
    let today = local_day(now);
    let last = store.get_stat("lazy_day").and_then(|d| d.parse::<NaiveDate>().ok());
    if last == Some(today) {
        return;
    }
    store.set_stat("lazy_day", &today.to_string());
    if let Some(day) = last.filter(|d| *d < today) {
        let played = store.get_stat("learned:1:playful").is_some_and(|v| v.starts_with(&day.to_string()));
        super::bonds::learn(store, 1, "lazy", if played { -1 } else { 1 }, today);
    }
}

// ---------- tick ----------

/// Called from the 60 s timer right after `sim::tick`. Returns lines for a speech bubble.
pub fn tick(store: &MemoryStore, cfg: &Config, now: f64) -> Vec<String> {
    let mut lines = Vec::new();
    update_streak(store, local_day(now));
    crate::season_world::stories::backfill(store, None);
    let all = pets(store);
    for p in &all {
        lines.extend(settle_expedition(store, cfg, p, now));
    }
    lines.extend(settle_focus(store, cfg, now));
    lines.extend(settle_quests(store, cfg, now));
    // Left by sim::tick after ≥ 8 h away. Fired here, once the player is back and the welcome
    // summary is out, instead of inside the catch-up itself.
    if store.with_db(|db| db.execute("DELETE FROM stats WHERE key='absence_return'", [])).unwrap_or(0) == 1 {
        crate::story::fire(store, cfg, "return_after_absence");
    }
    grow_friendships(store, &all, now);
    lines.extend(super::visit::tick(store, cfg, now));
    lines.extend(super::bonds::tick(store, cfg, &all, now));
    lazy_day(store, now);
    lines.extend(check_achievements(store, cfg));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{adopt, ensure_kylie};

    fn active(store: &MemoryStore, id: i64) -> i64 {
        store.with_db(|db| db.query_row("SELECT active_days FROM pets WHERE id=?1", [id], |r| r.get(0))).unwrap()
    }

    fn seen(store: &MemoryStore, ev: &str) -> bool {
        crate::story::Story::new(store, "main").event_seen(ev)
    }

    fn setup(tag: &str) -> (MemoryStore, Config, i64) {
        let store = crate::game::test_store(tag);
        let cfg = Config::load(store.path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        let id = adopt(&store, "Luna", "cat_luna", Stage::Adult, Speed::Normal, serde_json::json!({})).unwrap();
        (store, cfg, id)
    }

    #[test]
    fn expedition_pays_once_even_after_absence_and_stale_saves() {
        let (store, cfg, id) = setup("expedition");
        let t0 = 1_800_000_000.0;
        assert!(!start_expedition(&cfg, &store, 1, 0, t0), "Kylie stays home");
        assert!(start_expedition(&cfg, &store, id, 0, t0));
        assert!(!start_expedition(&cfg, &store, id, 1, t0), "already away");
        let stale = pet(&store, id).unwrap();
        assert!(is_away(&stale, t0 + 60.0));
        let cash0 = money::balance(&store, &stale.cash_account());
        // Still travelling: nothing happens.
        assert!(tick(&store, &cfg, t0 + 600.0).iter().all(|l| !l.contains("🎒")));
        assert_eq!(money::balance(&store, &stale.cash_account()), cash0);
        // The app was closed for 5 h: one payout on the next tick.
        let lines = tick(&store, &cfg, t0 + 5.0 * 3600.0);
        assert_eq!(lines.iter().filter(|l| l.contains("🎒")).count(), 1);
        let cash1 = money::balance(&store, &stale.cash_account());
        assert!(cash1 >= cash0 + TRIPS[0].1);
        assert!(away_until(&pet(&store, id).unwrap()).is_none());
        assert!(!money::items(&store, &id.to_string()).is_empty());
        // A stale copy brings the flag back: no second payout, the flag is cleared again.
        save_pet(&store, &stale);
        tick(&store, &cfg, t0 + 6.0 * 3600.0);
        tick(&store, &cfg, t0 + 7.0 * 3600.0);
        assert_eq!(money::balance(&store, &stale.cash_account()), cash1);
        assert!(away_until(&pet(&store, id).unwrap()).is_none());
        assert_eq!(active(&store, id), 1, "a finished expedition is one active day, once");
    }

    #[test]
    fn growth_comes_from_successes_once_per_day_never_from_the_clock() {
        let (store, cfg, _) = setup("growth");
        let days = |id: i64| pet(&store, id).unwrap().days;
        let d0 = days(1);
        let now = chrono::Local::now().timestamp() as f64;
        let day = local_day(now);
        // Plain start and a new calendar day with the app running: no growth.
        let mut k = pet(&store, 1).unwrap();
        k.last_active_day = Some("2000-01-01".into());
        save_pet(&store, &k);
        super::super::sim::tick(&store, &cfg, now);
        super::super::sim::tick(&store, &cfg, now + 60.0);
        assert_eq!((days(1), active(&store, 1)), (d0, 0));
        // Two successes on the same day: one active day.
        grow(&store, &cfg, 1, day);
        grow(&store, &cfg, 1, day);
        assert_eq!((days(1), active(&store, 1)), (d0 + 1.0, 1));
        // Clock set back: nothing extra.
        grow(&store, &cfg, 1, day - Duration::days(3));
        assert_eq!((days(1), active(&store, 1)), (d0 + 1.0, 1));
        // A week of absence: nothing either.
        super::super::sim::tick(&store, &cfg, now + 7.0 * 86400.0);
        assert_eq!((days(1), active(&store, 1)), (d0 + 1.0, 1));
        // Paused growth still counts the active day, not the stage.
        cfg.set_bool("game.growth_paused", true);
        grow(&store, &cfg, 1, day + Duration::days(1));
        assert_eq!((days(1), active(&store, 1)), (d0 + 1.0, 2));
        cfg.set_bool("game.growth_paused", false);
        // A grant that crosses a threshold announces the new stage.
        let kid = adopt(&store, "Mo", "cat_luna", Stage::Kitten, Speed::Normal, serde_json::json!({})).unwrap();
        store.with_db(|db| db.execute("UPDATE pets SET progress=10.5 WHERE id=?1", [kid])).unwrap();
        assert!(grow(&store, &cfg, kid, day).is_some_and(|l| l.contains("Mo")));
        assert_eq!(pet(&store, kid).unwrap().stage(Speed::Normal).0, Stage::Juvenile);
    }

    #[test]
    fn quests_and_focus_are_goals_and_a_long_absence_is_reported_once() {
        let (store, cfg, luna) = setup("goal_events");
        let now = chrono::Local::now().timestamp() as f64;
        assert!(!seen(&store, "goal_done"));
        // A daily task claimed by crate::quests: one goal, every pet at home grows one day.
        assert!(claim(&store, &format!("qdone:{}:pet", local_day(now).format("%Y-%m-%d"))));
        tick(&store, &cfg, now);
        tick(&store, &cfg, now + 60.0);
        assert!(seen(&store, "goal_done"));
        assert_eq!((active(&store, 1), active(&store, luna)), (1, 1));
        // Back after 9 h: the story hears it on the next goals tick, exactly once.
        let t = pet(&store, 1).unwrap().care_ts + 9.0 * 3600.0;
        super::super::sim::tick(&store, &cfg, t);
        assert!(!seen(&store, "return_after_absence"), "not during the catch-up itself");
        tick(&store, &cfg, t);
        assert!(seen(&store, "return_after_absence"));
        assert!(store.get_stat("absence_return").is_none());
    }

    /// A task claimed just before quitting still counts when the app reopens two days later; a
    /// finished story adventure grows every pet at home once per day.
    #[test]
    fn late_quests_count_and_story_growth_is_daily() {
        let (store, cfg, luna) = setup("late_quests");
        let now = chrono::Local::now().timestamp() as f64;
        tick(&store, &cfg, now); // first tick after the update: history marked seen
        assert!(claim(&store, &format!("qdone:{}:pet", (local_day(now) - Duration::days(2)).format("%Y-%m-%d"))));
        tick(&store, &cfg, now + 60.0);
        assert!(seen(&store, "goal_done"));
        assert_eq!((active(&store, 1), active(&store, luna)), (1, 1));
        let (store, cfg, luna) = setup("story_growth");
        grow_home(&store, &cfg, now);
        grow_home(&store, &cfg, now);
        assert_eq!((active(&store, 1), active(&store, luna)), (1, 1), "two scenes, one day");
    }

    #[test]
    fn focus_pays_once() {
        let (store, cfg, _) = setup("focus");
        let t0 = 1_800_000_000.0;
        start_focus(&store, 1, t0, FOCUS_MIN);
        let c0 = crate::quests::treats(&store);
        tick(&store, &cfg, t0 + 60.0);
        assert_eq!(crate::quests::treats(&store), c0);
        tick(&store, &cfg, t0 + 26.0 * 60.0);
        let c1 = crate::quests::treats(&store);
        assert!(c1 >= c0 + FOCUS_REWARD);
        assert!(focus(&store).is_none());
        assert!(seen(&store, "goal_done"));
        assert_eq!(active(&store, 1), 1, "the focus pet grows one day");
        // Restoring the same session can't pay again.
        store.set_stat("focus:until", &(t0 + FOCUS_MIN * 60.0).to_string());
        tick(&store, &cfg, t0 + 27.0 * 60.0);
        assert_eq!(crate::quests::treats(&store), c1);
        assert_eq!(store.get_stat("focus_sessions_done").as_deref(), Some("1"));
    }

    #[test]
    fn achievements_unlock_once() {
        let (store, cfg, _) = setup("achievements");
        let first = check_achievements(&store, &cfg);
        assert!(first.iter().any(|l| l.contains("🏠")), "{first:?}"); // adopted
        assert!(!first.iter().any(|l| l.contains("🎓")), "adopting an adult is not growing up");
        store.set_stat("life_grew_up", "1"); // what the sim sets on a real stage change
        assert!(check_achievements(&store, &cfg).iter().any(|l| l.contains("🎓")));
        assert!(check_achievements(&store, &cfg).is_empty());
        let fp = store.get_friendship_points();
        assert!(check_achievements(&store, &cfg).is_empty());
        assert_eq!(store.get_friendship_points(), fp);
    }

    #[test]
    fn streak_counts_consecutive_days() {
        let store = crate::game::test_store("streak");
        let d = NaiveDate::from_ymd_opt(2026, 12, 30).unwrap();
        assert_eq!(update_streak(&store, d), 1);
        assert_eq!(update_streak(&store, d), 1);
        assert_eq!(update_streak(&store, d + Duration::days(1)), 2);
        assert_eq!(update_streak(&store, d + Duration::days(2)), 3);
        assert_eq!(update_streak(&store, d + Duration::days(4)), 1);
    }

    #[test]
    fn friendship_grows_and_play_boost_is_daily() {
        let (store, cfg, id) = setup("friends");
        let t0 = 1_800_000_000.0;
        tick(&store, &cfg, t0);
        tick(&store, &cfg, t0 + 120.0);
        let a = affinity(&store, 1, id);
        assert!(a > 0.0 && a < 1.0, "{a}");
        let day = NaiveDate::from_ymd_opt(2026, 12, 19).unwrap();
        assert_eq!(play_together(&store, id, 1, day), 8.0);
        assert_eq!(play_together(&store, 1, id, day), 0.0, "spam within 10 min gives nothing");
        assert_eq!(play_together(&store, 1, 1, day), 0.0);
        assert!((affinity(&store, id, 1) - (a + 8.0)).abs() < 0.01);
        assert_eq!(hearts(100.0), 5);
        // Visits end by themselves.
        invite(&store, id, t0);
        assert_eq!(visitor(&store, t0 + 60.0).map(|v| v.0), Some(id));
        assert!(visitor(&store, t0 + VISIT_SECS + 1.0).is_none());
    }

    #[test]
    fn a_visit_shares_one_activity_and_a_restart_keeps_the_result() {
        let (store, cfg, id) = setup("visit_activity");
        let t0 = 1_800_000_000.0;
        assert!(!share_activity(&store, &cfg, "tea", t0), "nobody is visiting");
        invite(&store, id, t0);
        assert!(!share_activity(&store, &cfg, "nope", t0));
        assert!(share_activity(&store, &cfg, "tea", t0 + 10.0));
        let a = affinity(&store, 1, id);
        let store = MemoryStore::open(&store.path).unwrap();
        invite(&store, id, t0 + 20.0); // asking a guest who is already here changes nothing
        let (_, until) = visitor(&store, t0 + 30.0).unwrap();
        assert_eq!(until, t0 + VISIT_SECS);
        assert_eq!(shared_activity(&store, until).map(|x| x.0), Some("tea"));
        assert!(!share_activity(&store, &cfg, "tea", t0 + 30.0) && !share_activity(&store, &cfg, "globe", t0 + 30.0));
        assert_eq!(affinity(&store, 1, id), a);
        assert_eq!(super::super::recent_events(&store, 20).iter().filter(|e| e.1.contains("Luna") && e.1.contains("Kylie")).count(), 1);
        // The other save knows nothing about it; the next visit may share something again.
        assert!(set_mode(&cfg, &store, "sandbox"));
        assert!(visitor(&store, t0 + 30.0).is_none() && shared_activity(&store, until).is_none());
        store.set_stat("visit:shared", &format!("{until}|globe"));
        assert!(set_mode(&cfg, &store, "story"));
        assert_eq!(shared_activity(&store, until).map(|x| x.0), Some("tea"));
        let t1 = t0 + VISIT_SECS + 1.0;
        assert!(!share_activity(&store, &cfg, "globe", t1), "the visit is over");
        invite(&store, id, t1);
        assert!(shared_activity(&store, t1 + VISIT_SECS).is_none());
        assert!(share_activity(&store, &cfg, "globe", t1));
    }

    #[test]
    fn a_visit_ends_with_its_guest_and_is_not_stretched_by_the_clock() {
        let (store, cfg, id) = setup("visit_guest");
        let t0 = 1_800_000_000.0;
        invite(&store, id, t0);
        assert!(visitor(&store, t0 - 1.0).is_some(), "a small clock correction is fine");
        assert!(visitor(&store, t0 - 86400.0).is_none(), "clock set back a day: no day-long visit");
        let active = |on: i64| store.with_db(|db| db.execute("UPDATE pets SET active=?1 WHERE id=?2", [on, id])).unwrap();
        active(0);
        assert!(visitor(&store, t0).is_none(), "a retired guest is not here");
        active(1);
        assert!(start_expedition(&cfg, &store, id, 0, t0));
        assert!(visitor(&store, t0 + 1.0).is_none(), "neither is one on an expedition");
    }

    #[test]
    fn modes_set_their_flags() {
        let store = crate::game::test_store("modes");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        assert_eq!(mode(&cfg), "story");
        assert!(set_mode(&cfg, &store, "desktop"));
        assert!(!cfg.get_bool("game.tab_market", true) && !cfg.get_bool("game.tab_work", true));
        assert!(set_mode(&cfg, &store, "sandbox"));
        assert!(cfg.get_bool("game.tab_market", false));
        assert_eq!(cfg.get_str("game.difficulty", ""), "cozy");
        assert_eq!(hunger_floor(&cfg), 50.0);
    }
}
