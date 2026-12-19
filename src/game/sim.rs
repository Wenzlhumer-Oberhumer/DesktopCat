//! The life simulation tick. Runs from the main loop every few seconds — also while the pet,
//! snow and world are hidden — and catches up absence (capped at 24 h) on start.

use super::money;
use super::shop;
use super::{log_event, pets, save_pet, Pet, Speed};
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
        if p.id == 1 {
            let c = crate::pet_care::get_care_stats_at(cfg, now);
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
        if p.id == 1 {
            crate::pet_care::set_care(cfg, p.hunger, p.happiness);
        }
        p.care_ts = now;
        // One active day per calendar day the app runs: that is what life stages count.
        if p.last_active_day.as_deref() != Some(today.as_str()) {
            let before = p.stage(speed).0;
            if p.last_active_day.is_some() && !cfg.get_bool("game.growth_paused", false) {
                p.days += 1.0;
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
        save_pet(store, &p);
    }
    rep.lines.dedup();
    rep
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
}
