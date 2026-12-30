//! Jobs (adults only, one shift per active day, 2–10 min), loans, real estate and small companies.
//! The big money (wages, loans, property, business income) runs through the shared bank;
//! purses keep the small change from quests and expeditions.

use super::money::{self, Consent, MoneyError};
use super::{log_event, save_pet, Difficulty, Pet, Speed};
use crate::config::Config;
use crate::memory_store::MemoryStore;
use chrono::Local;
use rusqlite::params;

pub struct Job {
    pub id: &'static str,
    pub de: &'static str,
    pub en: &'static str,
    pub icon: &'static str,
    pub minutes: u32,
    pub pay: i64,
    /// Trait that makes the pet better at it (+25 % pay at 100).
    pub talent: &'static str,
}

impl Job {
    pub fn name(&self) -> &'static str {
        crate::dialogs::bi(self.de, self.en)
    }
}

pub const JOBS: &[Job] = &[
    Job { id: "cafe", de: "Katzencafé-Aushilfe", en: "Cat café helper", icon: "☕", minutes: 2, pay: 6, talent: "cuddly" },
    Job { id: "mail", de: "Pfotenpost-Bote", en: "Paw post courier", icon: "📮", minutes: 3, pay: 9, talent: "curious" },
    Job { id: "garden", de: "Gärtner", en: "Gardener", icon: "🌱", minutes: 4, pay: 12, talent: "lazy" },
    Job { id: "shop", de: "Ladenhilfe bei MiauMart", en: "MiauMart clerk", icon: "🛒", minutes: 5, pay: 15, talent: "thrifty" },
    Job { id: "guard", de: "Nachtwache", en: "Night guard", icon: "🔦", minutes: 6, pay: 19, talent: "brave" },
    Job { id: "trainer", de: "Spiel-Trainer", en: "Play coach", icon: "🎾", minutes: 8, pay: 25, talent: "playful" },
    Job { id: "engineer", de: "SchnurrTech-Ingenieur", en: "SchnurrTech engineer", icon: "🛠", minutes: 10, pay: 32, talent: "curious" },
];

pub fn job(id: &str) -> Option<&'static Job> {
    JOBS.iter().find(|j| j.id == id)
}

fn today() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

pub fn wage(cfg: &Config, p: &Pet, j: &Job) -> i64 {
    let talent = 1.0 + p.trait_value(j.talent) as f64 / 400.0;
    ((j.pay as f64) * talent / Difficulty::from_cfg(cfg).cost()).round() as i64
}

#[derive(Debug, PartialEq)]
pub enum Shift {
    NotAdult,
    DoneToday,
    Working { job: &'static str, left_secs: u64 },
    Free,
}

pub fn shift_state(cfg: &Config, p: &Pet) -> Shift {
    if !p.stage(Speed::from_cfg(cfg)).0.is_adult() {
        return Shift::NotAdult;
    }
    let state = p.habits.get("shift").cloned().unwrap_or_default();
    if let (Some(id), Some(until)) = (state["job"].as_str(), state["until"].as_f64()) {
        if let Some(j) = job(id) {
            if until > now() {
                return Shift::Working { job: j.id, left_secs: (until - now()) as u64 };
            }
        }
    }
    if state["day"].as_str() == Some(today().as_str()) {
        Shift::DoneToday
    } else {
        Shift::Free
    }
}

pub fn start_shift(cfg: &Config, store: &MemoryStore, p: &mut Pet, id: &str) -> bool {
    let Some(j) = job(id) else { return false };
    if !p.current(store) || crate::game::goals::is_away(p, now()) {
        return false; // on an expedition
    }
    // A shift that ran past midnight still owes its wage: pay it before it gets overwritten.
    settle(cfg, store, p);
    if shift_state(cfg, p) != Shift::Free || p.habits["shift"]["paid"].as_bool() == Some(false) {
        return false;
    }
    p.habits["shift"] = serde_json::json!({"job": j.id, "until": now() + j.minutes as f64 * 60.0, "day": today(), "paid": false});
    p.job = Some(j.id.to_owned());
    save_pet(store, p);
    true
}

/// Pays a finished shift exactly once, into the shared bank. The paid flag is checked and set inside the same DB
/// transaction as the booking, so the sim tick and the "Lohn abholen" button can't both pay.
/// Always refreshes `p.habits["shift"]` from the DB so a stale copy never un-pays a shift.
pub fn settle(cfg: &Config, store: &MemoryStore, p: &mut Pet) -> Option<String> {
    let pay_for = |j: &Job| wage(cfg, p, j);
    let (state, paid_job) = store
        .with_db(|db| {
            if !p.current(store) {
                return Ok((serde_json::Value::Null, None));
            }
            let tx = db.transaction()?;
            let raw: String = tx.query_row("SELECT habits FROM pets WHERE id=?1", [p.id], |r| r.get(0))?;
            let mut habits: serde_json::Value = serde_json::from_str(&raw).unwrap_or_default();
            let shift = habits.get("shift").cloned().unwrap_or_default();
            let due = shift["paid"].as_bool() == Some(false) && shift["until"].as_f64().is_some_and(|u| u <= now());
            let Some(j) = shift["job"].as_str().and_then(job).filter(|_| due) else {
                return Ok((shift, None));
            };
            habits["shift"]["paid"] = serde_json::json!(true);
            tx.execute("UPDATE pets SET habits=?2 WHERE id=?1", params![p.id, habits.to_string()])?;
            let pay = pay_for(j);
            if money::book(&tx, BANK, pay, &format!("Lohn {}: {}", p.name, j.de), Some(j.id)).is_err() {
                return Ok((shift, None));
            }
            tx.commit()?;
            Ok((habits["shift"].clone(), Some((j, pay))))
        })
        .ok()?;
    if !state.is_null() {
        p.habits["shift"] = state;
    }
    let (j, pay) = paid_job?;
    let bi = crate::dialogs::bi;
    let memory = match j.id {
        "cafe" => bi("Auf dem letzten Milchschaum war eine Pfote.", "The last latte had a paw on top."),
        "mail" => bi("Die krakelige Adresse? Die kenne ich jetzt auswendig.", "That wobbly address? I know it by heart now."),
        "garden" => bi("Die erste Erdbeere habe ich für dich aufgehoben.", "I saved the first strawberry for you."),
        "shop" => bi("Eine Kundin bezahlte mit einem sehr schönen Knopf.", "Someone paid with a very pretty button."),
        "guard" => bi("Einmal hat der Mond zurückgeblinzelt.", "Once, the moon blinked back."),
        "trainer" => bi("Heute hat der Ball mich gefangen.", "The ball caught me today."),
        _ => bi("Jetzt schnurrt sogar die Kaffeemaschine.", "Even the coffee machine purrs now."),
    };
    let line = format!("{} {} · {} · +{pay}🍪 {}  «{memory}»", j.icon, p.name, j.name(), bi("aufs Konto", "to the bank"));
    log_event(store, Some(p.id), "work", &line);
    super::bonds::learn(store, p.id, "thrifty", 1, Local::now().date_naive());
    if p.id == 1 {
        // D03 is Kylie's first payslip; a companion's shift must not use up the one shot.
        super::fire_first(store, cfg, "first_shift_paid");
    }
    Some(line)
}

/// Wages, loans, property and business income: the shared bank account.
pub const BANK: &str = "bank";

// ---------- loans ----------

pub const LOAN_RATE_DAY: f64 = 0.01;

pub fn take_loan(store: &MemoryStore, p: &Pet, amount: i64, consent: Consent) -> Result<(), MoneyError> {
    if !consent.by_player() {
        return Err(MoneyError::NoConsent);
    }
    if !p.current(store) || !(10..=500).contains(&amount) || debt(store, p.id) + amount > 500 {
        return Err(MoneyError::Invalid);
    }
    store
        .with_db(|db| {
            let tx = db.transaction()?;
            tx.execute(
                "INSERT INTO loans(pet_id, principal, rate, remaining, taken) VALUES (?1, ?2, ?3, ?2, strftime('%s','now'))",
                params![p.id, amount, LOAN_RATE_DAY],
            )?;
            if let Err(e) = money::book(&tx, BANK, amount, &format!("Kredit ({})", p.name), Some("bank-loan")) {
                return Ok(Err(e));
            }
            tx.commit()?;
            Ok(Ok(()))
        })
        .map_err(MoneyError::from)?
}

pub fn debt(store: &MemoryStore, pet: i64) -> i64 {
    store.with_db(|db| db.query_row("SELECT COALESCE(SUM(remaining), 0) FROM loans WHERE pet_id=?1", [pet], |r| r.get(0))).unwrap_or(0)
}

pub fn repay(store: &MemoryStore, p: &Pet, amount: i64, consent: Consent) -> Result<i64, MoneyError> {
    if !consent.by_player() {
        return Err(MoneyError::NoConsent);
    }
    let pay = amount.min(debt(store, p.id));
    if !p.current(store) || pay <= 0 {
        return Err(MoneyError::Invalid);
    }
    store
        .with_db(|db| {
            let tx = db.transaction()?;
            if let Err(e) = money::book(&tx, BANK, -pay, &format!("Kredit-Tilgung ({})", p.name), Some("bank-loan")) {
                return Ok(Err(e));
            }
            let mut left = pay;
            let ids: Vec<(i64, i64)> = {
                let mut st = tx.prepare("SELECT id, remaining FROM loans WHERE pet_id=?1 ORDER BY id")?;
                let rows = st.query_map([p.id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
                rows
            };
            for (id, rem) in ids {
                let part = left.min(rem);
                left -= part;
                tx.execute("UPDATE loans SET remaining = remaining - ?2 WHERE id=?1", params![id, part])?;
            }
            tx.execute("DELETE FROM loans WHERE remaining <= 0", [])?;
            tx.commit()?;
            Ok(Ok(pay))
        })
        .map_err(MoneyError::from)?
}

// ---------- real estate & companies (owned items with daily income) ----------

pub struct Asset {
    pub id: &'static str,
    pub de: &'static str,
    pub en: &'static str,
    pub icon: &'static str,
    pub price: i64,
    /// Daily income range (companies vary, flats are steady).
    pub income: (i64, i64),
}

impl Asset {
    pub fn name(&self) -> &'static str {
        crate::dialogs::bi(self.de, self.en)
    }
}

pub const ASSETS: &[Asset] = &[
    Asset { id: "estate:flat", de: "Kleine Wohnung (vermietet)", en: "Small flat (rented out)", icon: "🏢", price: 400, income: (8, 8) },
    Asset { id: "estate:house", de: "Ferienhaus", en: "Holiday cottage", icon: "🏡", price: 900, income: (14, 22) },
    Asset { id: "biz:stand", de: "Fischbrötchen-Stand", en: "Fish sandwich stand", icon: "🥪", price: 250, income: (0, 14) },
    Asset { id: "biz:bakery", de: "Pfoten-Bäckerei", en: "Paw bakery", icon: "🥐", price: 700, income: (4, 30) },
    Asset {
        id: "biz:boutique",
        de: "Boutique mit eigenem Halstuch im Schaufenster",
        en: "Boutique with your own scarf on display",
        icon: "🧣",
        price: 700,
        income: (4, 30),
    },
];

// Each change is scoped to the current save and rolls back together with its ledger entries.
fn transact<T>(store: &MemoryStore, p: &Pet, action: impl FnOnce(&rusqlite::Connection) -> Result<T, MoneyError>) -> Result<T, MoneyError> {
    store
        .with_db(|db| {
            let tx = db.transaction()?;
            if !p.current(store) || !p.active {
                return Ok(Err(MoneyError::Invalid));
            }
            let result = action(&tx);
            if result.is_ok() {
                tx.commit()?;
            }
            Ok(result)
        })
        .map_err(MoneyError::from)?
}

fn owned(db: &rusqlite::Connection, p: &Pet, a: &Asset) -> Result<i64, MoneyError> {
    Ok(db.query_row("SELECT COALESCE((SELECT qty FROM inventory WHERE owner=?1 AND item=?2),0)", params![p.id.to_string(), a.id], |r| r.get(0))?)
}

pub fn contract_key(p: &Pet, a: &Asset) -> String {
    format!("contract:{}:{}", p.id, a.id)
}

pub fn contract(store: &MemoryStore, cfg: &Config, p: &Pet, a: &Asset, mode: i64, consent: Consent) -> Result<(), MoneyError> {
    if !consent.by_player() {
        return Err(MoneyError::NoConsent);
    }
    if !(0..=2).contains(&mode) || !p.stage(Speed::from_cfg(cfg)).0.is_adult() {
        return Err(MoneyError::Invalid);
    }
    transact(store, p, |db| {
        if owned(db, p, a)? < 1 {
            return Err(MoneyError::Invalid);
        }
        db.execute("INSERT OR REPLACE INTO stats(key,value) VALUES (?1,?2)", params![contract_key(p, a), mode])?;
        Ok(())
    })
}

// Daily gross receipts and payroll per unit. Standard contracts preserve existing saves.
fn proceeds(a: &Asset, mode: i64, seed: i64) -> (i64, i64) {
    let (low, high) = a.income;
    let base = low + seed.rem_euclid(high - low + 1);
    match (a.id.starts_with("biz:"), mode) {
        (true, 1) => (base + 8, 5),
        (true, 2) => (base + 9 + seed.rem_euclid(13), 9),
        (false, 1) => ((low + high) / 2, 0),
        (false, 2) => (if seed.rem_euclid(4) == 0 { 0 } else { high + 4 }, 0),
        _ => (base, 0),
    }
}

fn claim(db: &rusqlite::Connection, key: &str, date: &str) -> Result<bool, MoneyError> {
    Ok(db.execute(
        "INSERT INTO stats(key,value) VALUES (?1,?2)
        ON CONFLICT(key) DO UPDATE SET value=excluded.value WHERE stats.value<excluded.value",
        params![key, date],
    )? == 1)
}

fn settle_assets(store: &MemoryStore, p: &Pet) -> Result<i64, MoneyError> {
    use crate::dialogs::bi;
    let date = Local::now().date_naive();
    transact(store, p, |db| {
        if !claim(db, &format!("assets:paid:{}", p.id), &date.to_string())? {
            return Ok(0);
        }
        let mut total = 0;
        for a in ASSETS {
            let count = owned(db, p, a)?;
            if count <= 0 {
                continue;
            }
            let mode =
                db.query_row("SELECT COALESCE((SELECT CAST(value AS INTEGER) FROM stats WHERE key=?1),0)", [contract_key(p, a)], |r| r.get::<_, i64>(0))?;
            let seed = date.signed_duration_since(chrono::NaiveDate::default()).num_days() * 7 + p.id * 13 + a.price;
            let (gross, salary) = proceeds(a, mode, seed);
            let name = format!("{} · {}", p.name, a.name());
            money::book(db, BANK, count * gross, &name, Some(a.id))?;
            if salary > 0 {
                let worker = if mode == 1 { "Fips" } else { "Fips + Tilda" };
                money::book(db, BANK, -count * salary, &format!("{} · {worker} · {name}", bi("Lohn", "Wages")), Some(a.id))?;
            }
            total += count * (gross - salary);
        }
        Ok(total)
    })
}

pub fn jar(p: &Pet) -> String {
    format!("savings:{}", p.id)
}

pub fn save_coins(store: &MemoryStore, p: &Pet, deposit: bool, amount: i64, consent: Consent) -> Result<(), MoneyError> {
    if !consent.by_player() {
        return Err(MoneyError::NoConsent);
    }
    if amount <= 0 {
        return Err(MoneyError::Invalid);
    }
    let savings = jar(p);
    let (from, to) = if deposit { (BANK, savings.as_str()) } else { (savings.as_str(), BANK) };
    transact(store, p, |db| {
        let memo = format!("{} · {}", crate::dialogs::bi("Sparziel", "Savings goal"), p.name);
        money::book(db, from, -amount, &memo, None)?;
        money::book(db, to, amount, &memo, None)
    })
}

pub fn task_key(p: &Pet, job: usize) -> String {
    format!("sidejob:{}:{job}", p.id)
}

pub fn puzzle(p: &Pet, job: usize, date: &str) -> [usize; 4] {
    let mut seed = date.bytes().fold(p.id as u64 + job as u64, |s, b| s.wrapping_mul(31).wrapping_add(b as u64));
    let mut result = [0, 1, 2, 3];
    for i in (1..4).rev() {
        result.swap(i, seed as usize % (i + 1));
        seed /= (i + 1) as u64;
    }
    result
}

pub fn side_job(store: &MemoryStore, cfg: &Config, p: &Pet, job: usize, date: &str, answer: &[usize]) -> Result<(), MoneyError> {
    if job > 1 || date != today() || answer != puzzle(p, job, date) || !p.stage(Speed::from_cfg(cfg)).0.is_adult() {
        return Err(MoneyError::Invalid);
    }
    transact(store, p, |db| {
        if !claim(db, &task_key(p, job), date)? {
            return Err(MoneyError::Invalid);
        }
        money::book(db, &p.cash_account(), 12, crate::dialogs::bi("Nebenjob", "Side job"), None)
    })
}

/// Daily things on a new active day: wages reset, loan interest, rent and company income.
pub fn new_day(store: &MemoryStore, cfg: &Config, p: &Pet) -> Vec<String> {
    if !p.current(store) {
        return Vec::new();
    }
    let mut out = Vec::new();
    if !super::enabled(cfg, "economy") {
        return out;
    }
    if let Ok(income) = settle_assets(store, p) {
        if income != 0 {
            out.push(format!("🏢 {} · {} {income:+}🍪", p.name, crate::dialogs::bi("Miete & Geschäfte netto", "Net rent & business income")));
        }
    }
    let d = debt(store, p.id);
    if d > 0 {
        let interest = ((d as f64) * LOAN_RATE_DAY).ceil() as i64;
        let _ = store.with_db(|db| {
            db.execute("UPDATE loans SET remaining = remaining + ?2 WHERE id = (SELECT MIN(id) FROM loans WHERE pet_id=?1)", params![p.id, interest])
        });
        out.push(format!("💳 {}: {interest}🍪 Kreditzinsen (Schulden {}🍪).", p.name, d + interest));
    }
    out.extend(super::market::new_day(store, cfg, p));
    out
}

pub fn buy_asset(store: &MemoryStore, cfg: &Config, p: &Pet, id: &str, consent: Consent) -> Result<(), MoneyError> {
    let a = ASSETS.iter().find(|a| a.id == id).ok_or(MoneyError::Invalid)?;
    if !consent.by_player() {
        return Err(MoneyError::NoConsent);
    }
    if !p.current(store) || !p.stage(Speed::from_cfg(cfg)).0.is_adult() {
        return Err(MoneyError::Invalid);
    }
    let price = asset_price(cfg, a);
    store
        .with_db(|db| {
            let tx = db.transaction()?;
            let r =
                money::book(&tx, BANK, -price, &format!("{} ({})", a.de, p.name), Some(a.id)).and_then(|_| money::add_item(&tx, &p.id.to_string(), a.id, 1));
            match r {
                Ok(()) => tx.commit().map(|_| Ok(())),
                Err(e) => Ok(Err(e)),
            }
        })
        .map_err(MoneyError::from)??;
    // The scarf comes with the boutique. A bakery or sandwich stand has no such display.
    if a.id == "biz:boutique" {
        super::fire_first(store, cfg, "boutique_product");
    }
    Ok(())
}

/// Price after difficulty and inflation (also shown before confirming).
pub fn asset_price(cfg: &Config, a: &Asset) -> i64 {
    ((a.price as f64) * Difficulty::from_cfg(cfg).cost() * super::shop::inflation(cfg)).round() as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{adopt, ensure_kylie, pet, Stage};

    #[test]
    fn payroll_contract_and_savings_are_atomic() {
        let store = crate::game::test_store("career_contract");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        let k = pet(&store, 1).unwrap();
        money::earn(&store, BANK, 2000, "test");
        let a = &ASSETS[2];
        assert_eq!(contract(&store, &cfg, &k, a, 1, Consent::confirmed()), Err(MoneyError::Invalid));
        buy_asset(&store, &cfg, &k, a.id, Consent::confirmed()).unwrap();
        assert_eq!(contract(&store, &cfg, &k, a, 1, Consent::automatic()), Err(MoneyError::NoConsent));
        contract(&store, &cfg, &k, a, 1, Consent::confirmed()).unwrap();
        let before = money::balance(&store, BANK);
        let net = settle_assets(&store, &k).unwrap();
        assert!((3..=17).contains(&net));
        assert_eq!(settle_assets(&store, &k), Ok(0));
        assert_eq!(money::balance(&store, BANK), before + net);
        assert_eq!(proceeds(&ASSETS[1], 1, 3), (18, 0));
        assert_eq!(proceeds(&ASSETS[1], 2, 4), (0, 0));
        assert_eq!(proceeds(&ASSETS[1], 2, 5), (26, 0));
        assert_eq!(save_coins(&store, &k, true, 25, Consent::automatic()), Err(MoneyError::NoConsent));
        save_coins(&store, &k, true, 25, Consent::confirmed()).unwrap();
        assert_eq!(save_coins(&store, &k, false, 26, Consent::confirmed()), Err(MoneyError::Insufficient));
        assert_eq!(money::balance(&store, &jar(&k)), 25);
        assert_eq!(money::balance(&store, BANK), before + net - 25);
        save_coins(&store, &k, false, 25, Consent::confirmed()).unwrap();
        assert_eq!(money::balance(&store, BANK), before + net);
    }

    #[test]
    fn side_jobs_validate_age_order_and_daily_limit() {
        let store = crate::game::test_store("career_side_jobs");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        let k = pet(&store, 1).unwrap();
        let kid = adopt(&store, "Mini", "cat_luna", Stage::Kitten, Speed::Normal, serde_json::json!({})).unwrap();
        let kid = pet(&store, kid).unwrap();
        let date = today();
        assert!(side_job(&store, &cfg, &kid, 0, &date, &puzzle(&kid, 0, &date)).is_err());
        let before = money::balance(&store, &k.cash_account());
        for job in 0..2 {
            let code = puzzle(&k, job, &date);
            assert!(side_job(&store, &cfg, &k, job, &date, &[0; 4]).is_err());
            side_job(&store, &cfg, &k, job, &date, &code).unwrap();
            assert!(side_job(&store, &cfg, &k, job, &date, &code).is_err());
        }
        assert_eq!(money::balance(&store, &k.cash_account()), before + 24);
    }

    #[test]
    fn jobs_loans_assets() {
        let store = crate::game::test_store("career");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        let kid = adopt(&store, "Mini", "cat_luna", Stage::Kitten, Speed::Normal, serde_json::json!({})).unwrap();
        assert_eq!(shift_state(&cfg, &pet(&store, kid).unwrap()), Shift::NotAdult);
        let mut k = pet(&store, 1).unwrap();
        assert_eq!(shift_state(&cfg, &k), Shift::Free);
        assert!(start_shift(&cfg, &store, &mut k, "cafe"));
        assert!(!start_shift(&cfg, &store, &mut k, "mail"), "one shift at a time");
        assert!(settle(&cfg, &store, &mut k).is_none(), "not finished yet");
        // Fast-forward: shift over → paid once, then done for today.
        k.habits["shift"]["until"] = serde_json::json!(1.0);
        save_pet(&store, &k);
        let mut stale = pet(&store, 1).unwrap(); // e.g. the sim tick's copy, loaded before the click
        let (before, cash) = (money::balance(&store, BANK), money::balance(&store, "cash:1"));
        assert!(settle(&cfg, &store, &mut k).is_some());
        assert!(settle(&cfg, &store, &mut k).is_none(), "never paid twice");
        assert!(settle(&cfg, &store, &mut stale).is_none(), "a stale copy can't pay again");
        assert_eq!(stale.habits["shift"]["paid"], true, "and is refreshed so its save won't un-pay");
        assert!(money::balance(&store, BANK) > before, "wages go to the shared bank");
        assert_eq!(money::balance(&store, "cash:1"), cash);
        assert!(crate::story::Story::new(&store, "main").event_seen("first_shift_paid"));
        assert_eq!(shift_state(&cfg, &k), Shift::DoneToday);
        // Loans need consent and are capped.
        assert_eq!(take_loan(&store, &k, 100, Consent::automatic()), Err(MoneyError::NoConsent));
        let bank = money::balance(&store, BANK);
        take_loan(&store, &k, 100, Consent::confirmed()).unwrap();
        assert_eq!(take_loan(&store, &k, 450, Consent::confirmed()), Err(MoneyError::Invalid));
        assert_eq!((debt(&store, 1), money::balance(&store, BANK)), (100, bank + 100));
        assert_eq!(repay(&store, &k, 40, Consent::confirmed()), Ok(40));
        assert_eq!((debt(&store, 1), money::balance(&store, BANK)), (60, bank + 60));
        // Kitten cannot buy property.
        let kitten = pet(&store, kid).unwrap();
        assert_eq!(buy_asset(&store, &cfg, &kitten, "biz:stand", Consent::confirmed()), Err(MoneyError::Invalid));
        assert_eq!(buy_asset(&store, &cfg, &k, "estate:house", Consent::confirmed()), Err(MoneyError::Insufficient));
        // Property is paid from the bank. The sandwich stand is not a boutique.
        money::earn(&store, BANK, 300, "test");
        let (bank, price) = (money::balance(&store, BANK), asset_price(&cfg, &ASSETS[2]));
        assert!(!crate::story::Story::new(&store, "main").event_seen("boutique_product"));
        buy_asset(&store, &cfg, &k, "biz:stand", Consent::confirmed()).unwrap();
        assert_eq!(money::balance(&store, BANK), bank - price);
        assert_eq!(money::qty(&store, "1", "biz:stand"), 1);
        assert!(!crate::story::Story::new(&store, "main").event_seen("boutique_product"));
    }
}
