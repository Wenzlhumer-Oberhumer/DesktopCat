use chrono::Local;
use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::Config;
use crate::fun::{add_friendship_points, level_for, LEVEL_THRESHOLDS};
use crate::memory_store::MemoryStore;

pub const MIN_STAT: i32 = 30;
pub const OFFLINE_CAP_H: f64 = 24.0;
pub const LOW_STAT: i32 = 40;

pub const UNLOCK_TIERS: &[(usize, &[&str])] = &[
    (1, &["cat_mochi", "animal_arctic_fox", "animal_cocoa_bunny"]),
    (2, &["dog_shiba", "animal_bunny"]),
    (3, &["cat_luna", "animal_hamster"]),
    (4, &["dog_balu", "animal_fox"]),
    (5, &["animal_penguin", "animal_panda"]),
    (6, &["fantasy_axolotl", "animal_raccoon"]),
    (7, &["fantasy_spooky", "animal_frog"]),
    (8, &["fantasy_drago", "fantasy_byte"]),
];

fn now_ts() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub fn get_character_unlock_req(char_id: &str) -> (usize, i64) {
    for &(lvl, chars) in UNLOCK_TIERS {
        if chars.contains(&char_id) {
            let pts = LEVEL_THRESHOLDS.get(lvl - 1).copied().unwrap_or(0);
            return (lvl, pts);
        }
    }
    (1, 0)
}

pub fn get_unlocked_characters(store: Option<&MemoryStore>) -> HashSet<&'static str> {
    let current_lvl = store
        .map(|s| level_for(s.get_friendship_points()).0)
        .unwrap_or(1);
    let mut unlocked = HashSet::new();
    for &(lvl, chars) in UNLOCK_TIERS {
        if lvl <= current_lvl {
            for &c in chars {
                unlocked.insert(c);
            }
        }
    }
    unlocked.insert("cat_mochi");
    unlocked
}

pub fn is_character_unlocked(char_id: &str, store: Option<&MemoryStore>) -> (bool, usize, i64) {
    let (req_lvl, req_pts) = get_character_unlock_req(char_id);
    if req_lvl == 1 || char_id == "cat_mochi" {
        return (true, 1, 0);
    }
    let current_lvl = store
        .map(|s| level_for(s.get_friendship_points()).0)
        .unwrap_or(1);
    (current_lvl >= req_lvl, req_lvl, req_pts)
}

pub fn begin_session(cfg: &Config, now: Option<f64>) {
    let now = now.unwrap_or_else(now_ts);
    let last_updated = cfg.get_f64("care.last_updated", 0.0);
    if last_updated <= 0.0 {
        return;
    }
    let last_seen = cfg.get_f64("care.last_seen", 0.0);
    let ref_ts = if last_seen > 0.0 { last_seen } else { last_updated };
    let gap = (now - ref_ts).max(0.0);
    let forgiven = (gap - OFFLINE_CAP_H * 3600.0).max(0.0);
    if forgiven > 0.0 {
        cfg.set_f64("care.last_updated", (last_updated + forgiven).min(now));
    }
}

pub fn flush(cfg: &Config) {
    cfg.set_f64("care.last_seen", now_ts());
    cfg.save();
}

#[derive(Debug, Clone, Copy)]
pub struct CareStats {
    pub hunger: i32,
    pub happiness: i32,
}

pub fn get_care_stats(cfg: &Config) -> CareStats {
    get_care_stats_at(cfg, now_ts())
}

pub fn get_care_stats_at(cfg: &Config, now: f64) -> CareStats {
    let mut last_update = cfg.get_f64("care.last_updated", 0.0);
    if last_update <= 0.0 {
        cfg.set_f64("care.last_updated", now);
        last_update = now;
    }
    let elapsed_hours = ((now - last_update) / 3600.0).max(0.0);
    let base_hunger = cfg.get_f64("care.hunger", 100.0);
    let base_happiness = cfg.get_f64("care.happiness", 100.0);

    let raw_hunger = base_hunger - elapsed_hours * 5.0;
    let raw_happiness = base_happiness - elapsed_hours * 4.0;
    CareStats {
        hunger: (raw_hunger.round() as i32).clamp(MIN_STAT, 100),
        happiness: (raw_happiness.round() as i32).clamp(MIN_STAT, 100),
    }
}

fn store_care(cfg: &Config, stats: CareStats, last_fed: Option<f64>) {
    let now = now_ts();
    let prev_fed = cfg.get_f64("care.last_fed", 0.0);
    let prev_hint = cfg.get_str("care.last_hint", "");
    cfg.set_i64("care.hunger", stats.hunger as i64);
    cfg.set_i64("care.happiness", stats.happiness as i64);
    cfg.set_f64("care.last_updated", now);
    cfg.set_f64("care.last_seen", now);
    cfg.set_f64("care.last_fed", last_fed.unwrap_or(prev_fed));
    cfg.set_str("care.last_hint", &prev_hint);
}

/// Feeds Kylie (pet 1) from the food stock. 7.0: food must be bought; without stock nothing
/// happens and the returned text says where to get some.
pub fn feed_pet(cfg: &Config, store: Option<&MemoryStore>) -> (Option<CareStats>, String) {
    let Some(store) = store else { return (None, String::new()) };
    let Some(mut kylie) = crate::game::pet(store, 1) else { return (None, String::new()) };
    if kylie.visiting {
        return (None, crate::dialogs::bi("Ich bin gerade zu Besuch und werde bestens gefüttert 🧳", "I’m on a visit and very well fed 🧳").to_string());
    }
    let Some(food) = crate::game::shop::best_food_in_stock(store, &kylie) else {
        return (None, crate::dialogs::bi("Kein Futter mehr da 🥺 – im Shop (Leben ▸ Laden) gibt’s Nachschub.",
            "No food left 🥺 – restock in the shop (Life ▸ Shop).").to_string());
    };
    let before = get_care_stats(cfg);
    kylie.hunger = before.hunger as f64;
    kylie.happiness = before.happiness as f64;
    let text = crate::game::shop::feed(store, &mut kylie, food).unwrap_or_default();
    let stats = CareStats { hunger: kylie.hunger.round() as i32, happiness: kylie.happiness.round() as i32 };
    store_care(cfg, stats, Some(now_ts()));
    cfg.save();
    let _ = add_friendship_points(store, "treat", None);
    (Some(stats), text)
}

/// Lets the life sim write Kylie's needs (absence feeding) into the classic care fields.
pub fn set_care(cfg: &Config, hunger: f64, happiness: f64) {
    let stats = CareStats { hunger: hunger.round() as i32, happiness: happiness.round() as i32 };
    store_care(cfg, stats, None);
}

pub fn pet_pet(cfg: &Config) -> CareStats {
    let mut stats = get_care_stats(cfg);
    stats.happiness = (stats.happiness + 20).min(100);
    store_care(cfg, stats, None);
    stats
}

pub fn gentle_hint(cfg: &Config) -> Option<&'static str> {
    let stats = get_care_stats(cfg);
    let today = Local::now().format("%Y-%m-%d").to_string();
    if cfg.get_str("care.last_hint", "") == today {
        return None;
    }
    let kind = if stats.hunger < LOW_STAT {
        Some("hungry")
    } else if stats.happiness < LOW_STAT {
        Some("sad")
    } else {
        None
    };
    if kind.is_some() {
        cfg.set_str("care.last_hint", &today);
    }
    kind
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn care_offline_cap_and_floor_work() {
        let dir = std::env::temp_dir().join(format!("dc_care_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = Config::load(dir.join("config.json"));
        let now = 1_700_000_000.0;
        // 48h offline
        cfg.set_f64("care.last_updated", now - 48.0 * 3600.0);
        cfg.set_f64("care.last_seen", now - 48.0 * 3600.0);
        cfg.set_i64("care.hunger", 100);
        cfg.set_i64("care.happiness", 100);

        begin_session(&cfg, Some(now));
        let stats = get_care_stats_at(&cfg, now);
        // Capped at 24h => 100 - 24*5 hits the floor; the game sim feeds during absence.
        assert_eq!(stats.hunger, MIN_STAT);
        assert_eq!(stats.happiness, MIN_STAT);
        assert_eq!(cfg.get_f64("care.last_updated", 0.0), now - 24.0 * 3600.0);

        // Extreme elapsed never drops below MIN_STAT = 30
        let stats_far = get_care_stats_at(&cfg, now + 1000.0 * 3600.0);
        assert_eq!(stats_far.hunger, MIN_STAT);
        assert_eq!(stats_far.happiness, MIN_STAT);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
