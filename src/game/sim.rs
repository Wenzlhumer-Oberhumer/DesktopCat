//! The life simulation tick. Runs from the main loop every few seconds — also while the pet,
//! snow and world are hidden — and catches up absence (capped at 24 h) on start.

use super::money;
use super::shop;
use super::{log_event, pets, Pet, Speed};
use rusqlite::params;
use crate::config::Config;
use crate::memory_store::MemoryStore;
use chrono::Local;

pub const MAX_CATCHUP_H: f64 = 24.0;
/// Each pet may take this much from the shared bank during one absence to buy food.
pub const BANK_RESERVE: i64 = 15;
const HUNGRY: f64 = 35.0;

#[derive(Default, Debug)]
pub struct Report {
    /// Lines for the "while you were away" summary or a speech bubble.
    pub lines: Vec<String>,
}

/// Advances every pet to `now`. Kylie's (pet 1) needs live in the classic care fields
/// (pet_care), the others in the DB. Returns what happened worth telling the player.
pub fn tick(store: &MemoryStore, cfg: &Config, now: f64) -> Report {
    let mut rep = Report::default();
    let speed = Speed::from_cfg(cfg);
    let today = Local::now().format("%Y-%m-%d").to_string();
    for mut p in pets(store) {
        if !p.active {
            continue;
        }
        let kylie_care = (p.id == 1).then(|| crate::pet_care::get_care_stats_at(cfg, now));
        if let Some(c) = kylie_care {
            p.hunger = c.hunger as f64;
            p.happiness = c.happiness as f64;
        }
        let floor = super::goals::hunger_floor(cfg);
        p.hunger = p.hunger.max(floor);
        // Clock moved backwards (manual change, DST bug): restart from now instead of growing negative.
        if p.care_ts <= 0.0 || now < p.care_ts {
            p.care_ts = now;
        }
        let elapsed_h = ((now - p.care_ts) / 3600.0).min(MAX_CATCHUP_H);
        let away = elapsed_h > 0.25;
        let mut budget = BANK_RESERVE;
        // Hourly steps keep feeding decisions realistic; ≤ 24 iterations.
        let mut left = elapsed_h;
        while left > 0.0 {
            let dt = left.min(1.0);
            left -= dt;
            if p.id != 1 {
                p.hunger = (p.hunger - 4.0 * dt).max(floor);
                let sad = if p.hunger < HUNGRY { 3.0 } else { 0.8 };
                p.happiness = (p.happiness - sad * dt).max(0.0);
            }
            let night = matches!(Local::now().format("%H").to_string().parse::<u32>().unwrap_or(12), 22..=23 | 0..=6);
            p.energy = if night || away { (p.energy + 8.0 * dt).min(100.0) } else { (p.energy - 2.0 * dt).max(0.0) };
            if away && p.hunger < HUNGRY && super::enabled(cfg, "auto_feed") {
                if let Some(line) = absence_meal(store, cfg, &mut p, &mut budget) {
                    rep.lines.push(line);
                }
            }
        }
        // Only write Kylie's care back when the sim changed it (floor, absence meal): set_care
        // resets care.last_updated, and a minute of decay always rounds back to the same integer.
        if let Some(c) = kylie_care {
            if p.hunger != c.hunger as f64 || p.happiness != c.happiness as f64 {
                crate::pet_care::set_care(cfg, p.hunger, p.happiness);
            }
        }
        p.care_ts = now;
        // One active day per calendar day the app runs: that is what life stages count.
        // Forward only (ISO dates compare as strings): setting the clock back must not pay
        // income or grow pets again.
        let mut new_days = 0;
        if p.last_active_day.as_deref().is_none_or(|d| today.as_str() > d) {
            let before = p.stage(speed).0;
            if p.last_active_day.is_some() {
                new_days = 1;
                if !cfg.get_bool("game.growth_paused", false) {
                    p.days += 1.0;
                }
            }
            p.last_active_day = Some(today.clone());
            let after = p.stage(speed).0;
            if after != before {
                if p.id != 1 && after == super::Stage::Adult {
                    store.set_stat("life_grew_up", "1");
                }
                let line = format!("🎉 {} ist jetzt {}!", p.name, after.label());
                log_event(store, Some(p.id), "stage", &line);
                rep.lines.push(line);
            }
            rep.lines.extend(super::career::new_day(store, cfg, &p));
        }
        if let Some(line) = super::career::settle(cfg, store, &mut p) {
            rep.lines.push(line);
        }
        save_sim(store, &p, new_days);
    }
    rep.lines.dedup();
    rep
}

/// Writes only the columns the sim owns: a full-row save would undo UI edits (expedition, shift,
/// traits, rename) made on the dialog thread while this tick was running.
fn save_sim(store: &MemoryStore, p: &Pet, new_days: i64) {
    let _ = store.with_db(|db| {
        db.execute(
            "UPDATE pets SET hunger=?2, happiness=?3, energy=?4, care_ts=?5, progress=?6, last_active_day=?7,
             active_days=active_days+?8 WHERE id=?1",
            params![p.id, p.hunger, p.happiness, p.energy, p.care_ts, p.days, p.last_active_day, new_days],
        )
    });
}

/// Stock → own cash → bank reserve → emergency ration. Never a trade: the player enabled it.
fn absence_meal(store: &MemoryStore, cfg: &Config, p: &mut Pet, budget: &mut i64) -> Option<String> {
    if let Some(food) = shop::best_food_in_stock(store, p) {
        shop::feed(store, p, food);
        return None;
    }
    let kibble = shop::item("food:kibble")?;
    let cost = shop::price(cfg, kibble);
    let bought = if money::auto_debit(store, &p.cash_account(), cost, "Futter (Abwesenheit)") {
        Some(format!("🥣 {} hat sich Futter vom eigenen Geld gekauft.", p.name))
    } else if *budget >= cost && money::auto_debit(store, "bank", cost, &format!("Futter für {} (Reserve)", p.name)) {
        *budget -= cost;
        Some(format!("🏦 Futter für {} kam aus der Bankreserve.", p.name))
    } else {
        None
    };
    match bought {
        Some(line) => {
            p.hunger = (p.hunger + kibble.effect.0).min(100.0);
            Some(line)
        }
        None => {
            // Notration: nobody starves while you are away.
            p.hunger = HUNGRY;
            Some(format!("🍞 {} hat eine Notration bekommen – bitte Futter kaufen.", p.name))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{adopt, ensure_kylie, pet, Stage};

    #[test]
    fn catchup_is_capped_feeds_and_survives_clock_jumps() {
        let store = crate::game::test_store("sim");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        let id = adopt(&store, "Luna", "cat_luna", Stage::Kitten, Speed::Normal, serde_json::json!({})).unwrap();
        let t0 = pet(&store, id).unwrap().care_ts;
        // 0 h: nothing changes.
        tick(&store, &cfg, t0);
        assert_eq!(pet(&store, id).unwrap().hunger, 80.0);
        // 5 h: hunger falls 20.
        tick(&store, &cfg, t0 + 5.0 * 3600.0);
        assert_eq!(pet(&store, id).unwrap().hunger, 60.0);
        // 48 h away: capped at 24 h, fed from the pantry (6 kibble), never below the emergency line.
        let rep = tick(&store, &cfg, t0 + 53.0 * 3600.0);
        let luna = pet(&store, id).unwrap();
        assert!(luna.hunger >= HUNGRY - 4.0, "hunger {}", luna.hunger);
        assert!(money::qty(&store, "shared", "food:kibble") < 6);
        assert!(rep.lines.iter().all(|l| !l.is_empty()));
        // Clock jumps back a day: no negative time, no change.
        let h = luna.hunger;
        tick(&store, &cfg, t0);
        let back = pet(&store, id).unwrap();
        assert_eq!(back.hunger, h);
        assert_eq!(back.care_ts, t0);
        // Money never goes negative however long the absence chain runs.
        for k in 1..20 {
            tick(&store, &cfg, t0 + k as f64 * 24.0 * 3600.0);
        }
        assert!(money::balance(&store, "bank") >= 0 && money::balance(&store, &format!("cash:{id}")) >= 0);
    }

    #[test]
    fn day_rollover_forward_only_kylie_decays_live_and_ui_columns_survive() {
        let store = crate::game::test_store("sim_day");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        let active = |id: i64| store.with_db(|db| db.query_row("SELECT active_days FROM pets WHERE id=?1", [id], |r| r.get::<_, i64>(0))).unwrap();
        let today = Local::now().format("%Y-%m-%d").to_string();
        // Yesterday → today: one day, once.
        let mut k = pet(&store, 1).unwrap();
        k.last_active_day = Some("2000-01-01".into());
        crate::game::save_pet(&store, &k);
        let d0 = k.days;
        let now = Local::now().timestamp() as f64;
        tick(&store, &cfg, now);
        tick(&store, &cfg, now);
        assert_eq!((pet(&store, 1).unwrap().days, active(1)), (d0 + 1.0, 1));
        // Clock set back: no extra day, date stays.
        store.with_db(|db| db.execute("UPDATE pets SET last_active_day='2999-01-01' WHERE id=1", [])).unwrap();
        tick(&store, &cfg, now);
        let k = pet(&store, 1).unwrap();
        assert_eq!((k.days, active(1), k.last_active_day.as_deref()), (d0 + 1.0, 1, Some("2999-01-01")));
        assert_ne!(k.last_active_day.as_deref(), Some(today.as_str()));
        // Kylie: minute ticks must not reset the decay clock.
        cfg.set_f64("care.hunger", 80.0);
        cfg.set_f64("care.last_updated", now - 1800.0);
        tick(&store, &cfg, now);
        assert_eq!(cfg.get_f64("care.last_updated", 0.0), now - 1800.0);
        assert_eq!(crate::pet_care::get_care_stats_at(&cfg, now + 1800.0).hunger, 75);
        // A UI write (rename) between ticks is not undone by the sim.
        store.with_db(|db| db.execute("UPDATE pets SET name='Mira', habits='{\"x\":1}' WHERE id=1", [])).unwrap();
        tick(&store, &cfg, now + 7200.0);
        let k = pet(&store, 1).unwrap();
        assert_eq!((k.name.as_str(), k.habits["x"].as_i64()), ("Mira", Some(1)));
    }
}
