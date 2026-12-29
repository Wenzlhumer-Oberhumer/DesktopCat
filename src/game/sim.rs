//! The life simulation tick. Runs from the main loop every few seconds — also while the pet,
//! snow and world are hidden — and catches up absence (capped at 24 h) on start.

use super::money;
use super::shop::{self, Item};
use super::{pets, Pet, Speed};
use rusqlite::params;
use crate::config::Config;
use crate::dialogs::bi;
use crate::memory_store::MemoryStore;
use chrono::Local;

pub const MAX_CATCHUP_H: f64 = 24.0;
/// Each pet may take this much from the shared bank during one absence to buy food.
pub const BANK_RESERVE: i64 = 15;
/// Away at least this long: the story hears `return_after_absence` (via goals::tick).
pub const RETURN_AFTER_H: f64 = 8.0;
const HUNGRY: f64 = 35.0;

/// Where an absence meal came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paid {
    Stock,
    Cash,
    Bank,
    Ration,
}

/// One portion eaten while the player was away. `food` (catalog id) is None for the ration.
#[derive(Debug, Clone)]
pub struct Meal {
    pub pet: i64,
    pub food: Option<&'static str>,
    pub price: i64,
    pub paid: Paid,
}

#[derive(Default, Debug)]
pub struct Report {
    /// Lines for the "while you were away" summary or a speech bubble (one meal line per pet).
    pub lines: Vec<String>,
    /// Every portion eaten during the catch-up.
    pub meals: Vec<Meal>,
}

/// Advances every pet to `now`. Kylie's (pet 1) needs live in the classic care fields
/// (pet_care), the others in the DB. Returns what happened worth telling the player.
/// Calendar days only settle the economy (income, interest, dividends); growth comes from
/// successes (`goals::grow`), never from the clock.
pub fn tick(store: &MemoryStore, cfg: &Config, now: f64) -> Report {
    let mut rep = Report::default();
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
        if now - p.care_ts >= RETURN_AFTER_H * 3600.0 {
            store.set_stat("absence_return", "1");
        }
        let elapsed_h = ((now - p.care_ts) / 3600.0).min(MAX_CATCHUP_H);
        let away = elapsed_h > 0.25;
        let mut reserve = cfg.get_i64(&format!("game.food_limit.{}.{}", p.profile, p.id), BANK_RESERVE).clamp(0, 1000);
        let first_meal = rep.meals.len();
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
            if away && !p.visiting && p.hunger < HUNGRY && super::enabled(cfg, "auto_feed") {
                // `feed` saves this with the meal: after a crash the catch-up goes on from here
                // instead of charging for the same hours again.
                p.care_ts = now - left * 3600.0;
                rep.meals.push(absence_meal(store, cfg, &mut p, &mut reserve));
                if kylie_care.is_some() {
                    // Her needs live in the config file: write them with the meal, for the same reason.
                    crate::pet_care::set_care(cfg, p.hunger, p.happiness);
                    cfg.save();
                }
            }
        }
        rep.lines.extend(meal_line(&p, &rep.meals[first_meal..]));
        // Only write Kylie's care back when the sim changed it (floor, absence meal): set_care
        // resets care.last_updated, and a minute of decay always rounds back to the same integer.
        if let Some(c) = kylie_care {
            if p.hunger != c.hunger as f64 || p.happiness != c.happiness as f64 {
                crate::pet_care::set_care(cfg, p.hunger, p.happiness);
            }
        }
        p.care_ts = now;
        // Forward only (ISO dates compare as strings): setting the clock back must not pay
        // income or interest again.
        if p.last_active_day.as_deref().is_none_or(|d| today.as_str() > d) {
            if p.last_active_day.is_some() {
                rep.lines.extend(super::career::new_day(store, cfg, &p));
            }
            p.last_active_day = Some(today.clone());
        }
        if let Some(line) = super::career::settle(cfg, store, &mut p) {
            rep.lines.push(line);
        }
        save_sim(store, &p);
    }
    rep.lines.dedup();
    rep
}

/// Writes only the columns the sim owns: a full-row save would undo UI edits (expedition, shift,
/// traits, rename) or growth granted by `goals::grow` while this tick was running.
fn save_sim(store: &MemoryStore, p: &Pet) {
    let _ = store.with_db(|db| {
        if !p.current(store) {
            return Ok(0);
        }
        db.execute(
            "UPDATE pets SET hunger=?2, happiness=?3, energy=?4, care_ts=?5, last_active_day=?6 WHERE id=?1",
            params![p.id, p.hunger, p.happiness, p.energy, p.care_ts, p.last_active_day],
        )
    });
}

/// Stock (favourite first) → the favourite from the pet's own purse → a cheap food it doesn't
/// mind → the same two from the bank reserve → emergency ration. Never a trade: the player enabled it.
fn absence_meal(store: &MemoryStore, cfg: &Config, p: &mut Pet, reserve: &mut i64) -> Meal {
    let meal = |p: &Pet, food, price, paid| Meal { pet: p.id, food, price, paid };
    if let Some(food) = shop::best_food_in_stock(store, p) {
        if shop::feed(store, p, food).is_some() {
            return meal(p, Some(food), 0, Paid::Stock);
        }
    }
    let policy = cfg.get_str(&format!("game.food_policy.{}.{}", p.profile, p.id), "favorite");
    if policy == "stock" {
        p.hunger = p.hunger.max(HUNGRY);
        return meal(p, None, 0, Paid::Ration);
    }
    let protected = cfg.get_i64(&format!("game.food_floor.{}", p.profile), 0).max(0);
    let (stage, finds) = (p.stage(Speed::from_cfg(cfg)).0, super::discoveries(store));
    let foods: Vec<&'static Item> = shop::CATALOG.iter().filter(|i| i.kind == shop::Kind::Food && shop::unlocked(i, stage, finds)).collect();
    let favorite = foods.iter().copied().max_by(|a, b| shop::liking(p, a.id).total_cmp(&shop::liking(p, b.id)));
    let cheap = foods.iter().copied().filter(|i| shop::liking(p, i.id) > -0.3).min_by_key(|i| shop::price(cfg, i));
    let cheap = cheap.or_else(|| foods.iter().copied().min_by_key(|i| shop::price(cfg, i)));
    let favorite = if policy == "save" { None } else { favorite };
    let (purse, own) = (p.cash_account(), p.id.to_string());
    let cash = money::balance(store, &purse);
    for it in [favorite, cheap].into_iter().flatten() {
        let cost = shop::price(cfg, it);
        if cost <= cash && shop::auto_buy(store, &purse, &own, it, cost, "Futter (Abwesenheit)", 0) && shop::feed(store, p, it.id).is_some() {
            return meal(p, Some(it.id), cost, Paid::Cash);
        }
    }
    for it in [favorite, cheap].into_iter().flatten() {
        let cost = shop::price(cfg, it);
        if *reserve >= cost && shop::auto_buy(store, "bank", &own, it, cost, &format!("Futter für {} (Reserve)", p.name), protected) && shop::feed(store, p, it.id).is_some() {
            *reserve -= cost;
            return meal(p, Some(it.id), cost, Paid::Bank);
        }
    }
    // Notration: nobody starves while you are away.
    p.hunger = p.hunger.max(HUNGRY);
    meal(p, None, 0, Paid::Ration)
}

/// "🍽 Luna: 2× 🐟 Frischer Fisch (Vorrat), 1× 🥣 Trockenfutter (2🍪 Geldbörse), 1× Notration".
fn meal_line(p: &Pet, meals: &[Meal]) -> Option<String> {
    let mut groups: Vec<(Option<&'static str>, Paid, i64, i64)> = Vec::new();
    for m in meals {
        match groups.iter_mut().find(|g| g.0 == m.food && g.1 == m.paid) {
            Some(g) => (g.2, g.3) = (g.2 + 1, g.3 + m.price),
            None => groups.push((m.food, m.paid, 1, m.price)),
        }
    }
    let parts: Vec<String> = groups
        .into_iter()
        .map(|(id, paid, n, sum)| {
            let what = id.and_then(shop::item).map_or_else(|| bi("Notration", "emergency ration").to_string(), |i| format!("{} {}", i.icon, i.name()));
            let from = match paid {
                Paid::Stock => bi("Vorrat", "pantry").to_string(),
                Paid::Cash => format!("{sum}🍪 {}", bi("Geldbörse", "purse")),
                Paid::Bank => format!("{sum}🍪 {}", bi("Bankreserve", "bank reserve")),
                Paid::Ration => bi("bitte Futter kaufen", "please buy food").to_string(),
            };
            format!("{n}× {what} ({from})")
        })
        .collect();
    (!parts.is_empty()).then(|| format!("🍽 {}: {}", p.name, parts.join(", ")))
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
    fn day_rollover_settles_economy_once_and_never_grows() {
        let store = crate::game::test_store("sim_day");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        let active = |id: i64| store.with_db(|db| db.query_row("SELECT active_days FROM pets WHERE id=?1", [id], |r| r.get::<_, i64>(0))).unwrap();
        let today = Local::now().format("%Y-%m-%d").to_string();
        let mut k = pet(&store, 1).unwrap();
        crate::game::career::take_loan(&store, &k, 100, money::Consent::confirmed()).unwrap();
        // Yesterday → today with the app running: interest once, but no growth.
        k.last_active_day = Some("2000-01-01".into());
        crate::game::save_pet(&store, &k);
        let d0 = k.days;
        let now = Local::now().timestamp() as f64;
        tick(&store, &cfg, now);
        tick(&store, &cfg, now);
        assert_eq!(crate::game::career::debt(&store, 1), 101);
        assert_eq!((pet(&store, 1).unwrap().days, active(1)), (d0, 0));
        // Clock set back: no extra day, date stays.
        store.with_db(|db| db.execute("UPDATE pets SET last_active_day='2999-01-01' WHERE id=1", [])).unwrap();
        tick(&store, &cfg, now);
        let k = pet(&store, 1).unwrap();
        assert_eq!(crate::game::career::debt(&store, 1), 101);
        assert_eq!((k.days, active(1), k.last_active_day.as_deref()), (d0, 0, Some("2999-01-01")));
        assert_ne!(k.last_active_day.as_deref(), Some(today.as_str()));
        // Kylie: minute ticks must not reset the decay clock.
        cfg.set_f64("care.hunger", 80.0);
        cfg.set_f64("care.last_updated", now - 1800.0);
        tick(&store, &cfg, now);
        assert_eq!(cfg.get_f64("care.last_updated", 0.0), now - 1800.0);
        assert_eq!(crate::pet_care::get_care_stats_at(&cfg, now + 1800.0).hunger, 75);
        // A UI write (rename) and a growth grant between ticks are not undone by the sim.
        store.with_db(|db| db.execute("UPDATE pets SET name='Mira', habits='{\"x\":1}', progress=progress+1 WHERE id=1", [])).unwrap();
        tick(&store, &cfg, now + 7200.0);
        let k = pet(&store, 1).unwrap();
        assert_eq!((k.name.as_str(), k.habits["x"].as_i64(), k.days), ("Mira", Some(1), d0 + 1.0));
    }

    fn luna(tag: &str) -> (MemoryStore, Config, i64, f64) {
        let store = crate::game::test_store(tag);
        let cfg = Config::load(store.path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        store.with_db(|db| db.execute("UPDATE pets SET active=0 WHERE id=1", [])).unwrap(); // only Luna eats
        let id = adopt(&store, "Luna", "cat_luna", Stage::Kitten, Speed::Normal, serde_json::json!({})).unwrap();
        let t0 = pet(&store, id).unwrap().care_ts;
        (store, cfg, id, t0)
    }

    #[test]
    fn an_absence_respects_the_household_floor_and_stock_only_choice() {
        let (store, cfg, id, _) = luna("food_rules");
        let mut p = pet(&store, id).unwrap();
        store.with_db(|db| db.execute_batch("DELETE FROM inventory; UPDATE accounts SET balance=0; UPDATE accounts SET balance=90 WHERE id='bank';")).unwrap();
        let mut remaining = 15;
        cfg.set_i64("game.food_floor.main", 90);
        assert!(matches!(absence_meal(&store, &cfg, &mut p, &mut remaining).paid, Paid::Ration));
        assert_eq!(money::balance(&store, "bank"), 90);
        cfg.set_i64("game.food_floor.main", 0);
        cfg.set_str(&format!("game.food_policy.main.{id}"), "stock");
        assert!(matches!(absence_meal(&store, &cfg, &mut p, &mut remaining).paid, Paid::Ration));
        cfg.set_str(&format!("game.food_policy.main.{id}"), "save");
        assert!(matches!(absence_meal(&store, &cfg, &mut p, &mut remaining).paid, Paid::Bank));
        assert_eq!(money::balance(&store, "bank"), 75 + remaining);
    }

    #[test]
    fn a_day_away_eats_from_the_pantry_and_reports_every_portion() {
        let (store, cfg, id, t0) = luna("sim_24h");
        let rep = tick(&store, &cfg, t0 + 24.0 * 3600.0);
        assert!(!rep.meals.is_empty());
        assert!(rep.meals.iter().all(|m| m.pet == id && m.paid == Paid::Stock && m.food == Some("food:kibble") && m.price == 0));
        assert_eq!(rep.meals.len() as i64, 6 - money::qty(&store, "shared", "food:kibble"));
        let line = rep.lines.iter().find(|l| l.starts_with("🍽 Luna")).expect("summary line");
        assert!(line.contains(&format!("{}× 🥣", rep.meals.len())), "{line}");
        assert_eq!(money::balance(&store, &format!("cash:{id}")), 25, "stock costs nothing");
    }

    #[test]
    fn a_crash_between_two_meals_never_charges_them_again() {
        let (store, cfg, id, t0) = luna("sim_crash");
        store.with_db(|db| db.execute("UPDATE inventory SET qty=0", [])).unwrap();
        store.with_db(|db| db.execute("UPDATE accounts SET balance=500", [])).unwrap();
        // The catch-up pays its meals, but dies before the final write of the pet.
        store.with_db(|db| db.execute_batch("CREATE TRIGGER crash BEFORE UPDATE OF last_active_day ON pets
            WHEN NEW.last_active_day IS NOT OLD.last_active_day BEGIN SELECT RAISE(ABORT, 'crash'); END")).unwrap();
        let back = t0 + 24.0 * 3600.0;
        let first = tick(&store, &cfg, back).meals.len();
        assert!(first > 1);
        store.with_db(|db| db.execute_batch("DROP TRIGGER crash")).unwrap();
        let again = tick(&store, &cfg, back).meals.len();
        assert!(again == 0, "{again} more meals for the same day, after {first}");
        assert_eq!(pet(&store, id).unwrap().care_ts, back);
    }

    /// Kylie's needs live in the config file, not in the pet row.
    #[test]
    fn a_crash_after_kylies_meal_never_charges_it_again() {
        let store = crate::game::test_store("sim_crash_kylie");
        let path = store.path.with_file_name("config.json");
        let cfg = Config::load(path.clone());
        ensure_kylie(&cfg, &store);
        store.with_db(|db| db.execute("UPDATE inventory SET qty=0", [])).unwrap();
        store.with_db(|db| db.execute("UPDATE accounts SET balance=500", [])).unwrap();
        // Real time: `set_care` stamps the real clock.
        let back = Local::now().timestamp() as f64;
        let t0 = back - 24.0 * 3600.0;
        store.with_db(|db| db.execute("UPDATE pets SET care_ts=?1 WHERE id=1", [t0])).unwrap();
        cfg.set_f64("care.hunger", 40.0);
        cfg.set_f64("care.last_updated", t0);
        cfg.save();
        store.with_db(|db| db.execute_batch("CREATE TRIGGER crash BEFORE UPDATE OF last_active_day ON pets
            WHEN NEW.last_active_day IS NOT OLD.last_active_day BEGIN SELECT RAISE(ABORT, 'crash'); END")).unwrap();
        assert!(!tick(&store, &cfg, back).meals.is_empty());
        store.with_db(|db| db.execute_batch("DROP TRIGGER crash")).unwrap();
        let again = tick(&store, &Config::load(path), back).meals;
        assert!(again.is_empty(), "{again:?}");
    }

    #[test]
    fn the_bank_reserve_buys_the_favourite_while_it_can() {
        let (store, cfg, id, t0) = luna("sim_reserve");
        store.with_db(|db| db.execute("UPDATE inventory SET qty=0", [])).unwrap();
        store.with_db(|db| db.execute("UPDATE accounts SET balance=0 WHERE id!='bank'", [])).unwrap();
        store.with_db(|db| db.execute(r#"UPDATE pets SET prefs='{"favorite":"food:milk"}' WHERE id=?1"#, [id])).unwrap();
        let meals = tick(&store, &cfg, t0 + 24.0 * 3600.0).meals;
        assert_eq!((meals[0].food, meals[0].paid), (Some("food:milk"), Paid::Bank));
        assert!(meals.iter().map(|m| m.price).sum::<i64>() <= BANK_RESERVE);
    }

    #[test]
    fn a_week_away_buys_favourite_then_reserve_then_ration_and_restart_charges_nothing() {
        let (store, cfg, id, t0) = luna("sim_week");
        store.with_db(|db| db.execute("UPDATE inventory SET qty=0", [])).unwrap();
        let purse = format!("cash:{id}");
        let (cash0, bank0) = (money::balance(&store, &purse), money::balance(&store, "bank"));
        let p = pet(&store, id).unwrap();
        let fav = shop::CATALOG
            .iter()
            .filter(|i| i.kind == shop::Kind::Food && shop::unlocked(i, Stage::Kitten, 0))
            .max_by(|a, b| shop::liking(&p, a.id).total_cmp(&shop::liking(&p, b.id)))
            .unwrap();
        // Seven days away: only 24 h are caught up.
        let back = t0 + 7.0 * 86400.0;
        let rep = tick(&store, &cfg, back);
        assert!(!rep.meals.is_empty() && rep.meals.len() <= 24);
        assert_eq!((rep.meals[0].food, rep.meals[0].paid, rep.meals[0].price), (Some(fav.id), Paid::Cash, shop::price(&cfg, fav)));
        let paid = |src: Paid| rep.meals.iter().filter(|m| m.paid == src).map(|m| m.price).sum::<i64>();
        assert_eq!(paid(Paid::Cash), cash0 - money::balance(&store, &purse));
        assert_eq!(paid(Paid::Bank), bank0 - money::balance(&store, "bank"));
        assert!(paid(Paid::Bank) <= BANK_RESERVE);
        assert!(rep.lines.iter().any(|l| l.starts_with("🍽 Luna")));
        // Restart at the same moment: nothing more is eaten or charged.
        let (cash1, bank1) = (money::balance(&store, &purse), money::balance(&store, "bank"));
        assert!(tick(&store, &cfg, back).meals.is_empty());
        assert_eq!((money::balance(&store, &purse), money::balance(&store, "bank")), (cash1, bank1));
        let drain = |acc: &str| {
            let b = money::balance(&store, acc);
            if b > 0 {
                money::transfer(&store, Some(acc), None, b, "test", money::Consent::confirmed()).unwrap();
            }
        };
        // Broke purse: the bank reserve pays, at most 15 per absence.
        drain(&purse);
        let bank2 = money::balance(&store, "bank");
        let rep = tick(&store, &cfg, back + 24.0 * 3600.0);
        let from_bank: i64 = rep.meals.iter().filter(|m| m.paid == Paid::Bank).map(|m| m.price).sum();
        assert!(from_bank > 0 && from_bank <= BANK_RESERVE && from_bank == bank2 - money::balance(&store, "bank"));
        // Empty bank too: emergency rations only, never debt.
        drain("bank");
        let rep = tick(&store, &cfg, back + 48.0 * 3600.0);
        assert!(rep.meals.iter().all(|m| m.paid == Paid::Ration && m.food.is_none()));
        assert!(!rep.meals.is_empty());
        assert!(pet(&store, id).unwrap().hunger >= HUNGRY - 4.0);
    }
}
