//! Play-money market: fictional stocks and coins with a deterministic seeded random walk per
//! calendar day. Adults only. Nothing here touches real money or the network.

use super::money::{self, Consent, MoneyError};
use super::{log_event, Pet, Speed};
use crate::config::Config;
use crate::memory_store::MemoryStore;
use chrono::{Datelike, Local};
use rusqlite::{params, OptionalExtension};

pub struct Ticker {
    pub symbol: &'static str,
    pub name: &'static str,
    pub coin: bool,
    pub base: f64,
    /// Daily volatility (coins swing harder).
    pub vol: f64,
    /// Yearly dividend in % (stocks only), paid daily as 1/365.
    pub dividend: f64,
}

pub const TICKERS: &[Ticker] = &[
    Ticker { symbol: "PFOT", name: "Pfötchen AG", coin: false, base: 40.0, vol: 0.02, dividend: 3.0 },
    Ticker { symbol: "SNRT", name: "SchnurrTech", coin: false, base: 120.0, vol: 0.035, dividend: 0.5 },
    Ticker { symbol: "MIAU", name: "MiauMart", coin: false, base: 25.0, vol: 0.018, dividend: 4.0 },
    Ticker { symbol: "MEOW", name: "MiauCoin", coin: true, base: 8.0, vol: 0.08, dividend: 0.0 },
    Ticker { symbol: "PURR", name: "PurrCoin", coin: true, base: 2.0, vol: 0.1, dividend: 0.0 },
    // Unlocked over time:
    Ticker { symbol: "KUSH", name: "KuschelHaus", coin: false, base: 60.0, vol: 0.022, dividend: 2.5 },
    Ticker { symbol: "FISH", name: "Fisch & Flosse", coin: false, base: 18.0, vol: 0.025, dividend: 3.5 },
    Ticker { symbol: "TUNA", name: "TunaToken", coin: true, base: 0.5, vol: 0.12, dividend: 0.0 },
    Ticker { symbol: "WOLK", name: "WolkenWolle", coin: false, base: 33.0, vol: 0.02, dividend: 2.0 },
    Ticker { symbol: "FLUF", name: "FluffCoin", coin: true, base: 4.0, vol: 0.09, dividend: 0.0 },
    Ticker { symbol: "TATZ", name: "TatzenExpress", coin: false, base: 75.0, vol: 0.03, dividend: 1.5 },
    Ticker { symbol: "YARN", name: "YarnCoin", coin: true, base: 1.2, vol: 0.11, dividend: 0.0 },
    Ticker { symbol: "SBNK", name: "SchnurrBank", coin: false, base: 90.0, vol: 0.015, dividend: 4.5 },
    Ticker { symbol: "BUNB", name: "BunnyByte", coin: true, base: 3.0, vol: 0.1, dividend: 0.0 },
    Ticker { symbol: "PMON", name: "PawMoon", coin: true, base: 0.2, vol: 0.15, dividend: 0.0 },
    Ticker { symbol: "MSTR", name: "Meowster", coin: true, base: 12.0, vol: 0.09, dividend: 0.0 },
];

/// Tickers open for buying: 3 stocks + 2 coins for any adult (adopted or taken over), one more
/// every 5 active growth days of the most active pet and one per story discovery.
fn open(store: &MemoryStore) -> usize {
    (5 + active_days(store) / 5 + super::discoveries(store)).min(TICKERS.len())
}

/// Listed tickers. The sandbox opens everything immediately.
pub fn unlocked(store: &MemoryStore) -> &'static [Ticker] {
    if store.game_profile() == "sandbox" {
        return TICKERS;
    }
    // Keep holdings from older shared saves listed so they can be sold.
    let held: Vec<String> = store
        .with_db(|db| {
            let mut st = db.prepare("SELECT symbol FROM holdings WHERE qty > 0")?;
            let rows = st.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<_>>>();
            rows
        })
        .unwrap_or_default();
    let n = held.iter().filter_map(|s| TICKERS.iter().position(|t| t.symbol == s)).map(|i| i + 1).fold(open(store), usize::max);
    &TICKERS[..n]
}

/// Active growth days (granted by goals::grow for real successes), not growth progress: Kylie
/// starts as an adult with `days` = 36..180, which would open the whole market on day one.
fn active_days(store: &MemoryStore) -> usize {
    store.with_db(|db| db.query_row("SELECT COALESCE(MAX(active_days), 0) FROM pets", [], |r| r.get::<_, i64>(0))).unwrap_or(0).max(0) as usize
}

pub fn next_unlock(store: &MemoryStore) -> Option<(&'static str, usize)> {
    if store.game_profile() == "sandbox" {
        return None;
    }
    TICKERS.get(open(store)).map(|t| (t.name, 5 - active_days(store) % 5))
}

pub fn realized(store: &MemoryStore, pet: i64, symbol: &str) -> i64 {
    store
        .with_db(|db| db.query_row("SELECT CAST(value AS INTEGER) FROM stats WHERE key=?1", [format!("market:closed:{pet}:{symbol}")], |r| r.get(0)))
        .unwrap_or(0)
}

pub fn ticker(symbol: &str) -> Option<&'static Ticker> {
    TICKERS.iter().find(|t| t.symbol == symbol)
}

fn day_index(d: chrono::NaiveDate) -> i64 {
    d.num_days_from_ce() as i64
}

fn noise(symbol: &str, day: i64) -> f64 {
    // splitmix64 over (symbol, day): same price for everybody on the same day, no RNG state.
    let mut h = day as u64 ^ 0x9E37_79B9_7F4A_7C15;
    for b in symbol.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01B3);
    }
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    (h % 20001) as f64 / 10000.0 - 1.0 // -1..1
}

/// Day 0 of the market (2026-01-01); prices are a walk from there, mean-reverting to `base`.
const EPOCH: i64 = 739_617;

/// One edition per local date. Percentages apply to today's undisturbed price only,
/// so a run of headlines cannot permanently compound or distort saved portfolios.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bulletin {
    pub de: &'static str,
    pub en: &'static str,
    pub stock_pct: f64,
    pub coin_pct: f64,
}

fn bulletin_on(day: i64) -> Bulletin {
    let news = [
        ("Die Fähre bringt Ausflügler. Im Hafen sind alle Läden voll.", "The ferry brings day trippers. Harbour shops are packed.", 1.5, 0.5),
        ("Nebel stoppt die Lieferungen. Das Dorf bestellt mit Coins im Netz.", "Fog stops deliveries. Villagers use coins to shop online.", -1.5, 2.0),
        (
            "Der Nachtmarkt testet Coin-Zahlungen. Die ersten Stände sind ausverkauft.",
            "The night market tries coin payments. The first stalls sell out.",
            0.5,
            3.0,
        ),
        (
            "Die Münzbörse wartet ihre Server. Am Kiosk wird wieder bar bezahlt.",
            "The coin exchange services its servers. Kiosk customers switch to cash.",
            0.5,
            -2.5,
        ),
        ("Ein Sturm legt Strom und Handel am Kai lahm.", "A storm knocks out power and trade on the quay.", -2.0, -3.0),
        ("Die Werft sucht Lehrlinge. Viele Familien sparen jetzt für Werkzeug.", "The shipyard recruits apprentices. Families save for tools.", 1.0, -1.0),
        ("Der Paketstreik dauert an. Auch die Coin-Auktion fällt aus.", "The parcel strike continues. The coin auction is cancelled too.", -1.0, -1.5),
        ("Die Händler senken ihre Preise. Die Coin-App gewinnt neue Fans.", "Traders cut prices. The coin app attracts new fans.", -0.5, 1.5),
    ];
    let i = ((noise("gazette", day) + 1.0) * 10000.0).round() as usize % news.len();
    let (de, en, stock_pct, coin_pct) = news[i];
    Bulletin { de, en, stock_pct, coin_pct }
}

pub fn bulletin() -> Bulletin {
    bulletin_on(day_index(Local::now().date_naive()))
}

fn quote(t: &Ticker, day: i64, log_p: f64) -> f64 {
    let edition = bulletin_on(day);
    let impact = if t.coin { edition.coin_pct } else { edition.stock_pct };
    let adjusted = t.base * log_p.exp() * (1.0 + impact / 100.0);
    (adjusted * 100.0).round().max(1.0) / 100.0
}

pub fn price_on(t: &Ticker, day: i64) -> f64 {
    let mut log_p: f64 = 0.0;
    // ponytail: O(days) walk, ~3650 steps after 10 years — cache if the chart gets slow.
    for d in EPOCH..=day.max(EPOCH) {
        log_p = log_p * 0.97 + noise(t.symbol, d) * t.vol * 1.6;
    }
    quote(t, day.max(EPOCH), log_p)
}

pub fn price(t: &Ticker) -> f64 {
    price_on(t, day_index(Local::now().date_naive()))
}

/// The last `n` daily prices, oldest first (for the chart).
pub fn history(t: &Ticker, n: i64) -> Vec<f64> {
    let today = day_index(Local::now().date_naive());
    let mut log_p: f64 = 0.0;
    let mut out = Vec::new();
    for d in EPOCH..=today {
        log_p = log_p * 0.97 + noise(t.symbol, d) * t.vol * 1.6;
        if d > today - n {
            out.push(quote(t, d, log_p));
        }
    }
    out
}

pub fn holding(store: &MemoryStore, pet: i64, symbol: &str) -> (f64, i64) {
    store
        .with_db(|db| {
            db.query_row(
                "SELECT COALESCE((SELECT qty FROM holdings WHERE pet_id=?1 AND symbol=?2), 0),
                        COALESCE((SELECT cost FROM holdings WHERE pet_id=?1 AND symbol=?2), 0)",
                params![pet, symbol],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
        })
        .unwrap_or((0.0, 0))
}

fn check(cfg: &Config, store: &MemoryStore, p: &Pet, symbol: &str, consent: Consent) -> Result<&'static Ticker, MoneyError> {
    if !consent.by_player() {
        return Err(MoneyError::NoConsent);
    }
    if !p.current(store) || !super::enabled(cfg, "market") || !p.stage(Speed::from_cfg(cfg)).0.is_adult() {
        return Err(MoneyError::Invalid);
    }
    unlocked(store).iter().find(|t| t.symbol == symbol).ok_or(MoneyError::Invalid)
}

/// Depot trades are paid from and paid into the shared bank.
pub const ACCOUNT: &str = "bank";

/// Buys for a whole-coin budget (fractional shares allowed). Returns quantity bought.
pub fn buy(cfg: &Config, store: &MemoryStore, p: &Pet, symbol: &str, spend: i64, consent: Consent) -> Result<f64, MoneyError> {
    let t = check(cfg, store, p, symbol, consent)?;
    // Held-but-locked tickers (left over from sandbox) are listed for selling only.
    let sandbox = store.game_profile() == "sandbox";
    if !sandbox && !TICKERS[..open(store)].iter().any(|x| x.symbol == symbol) {
        return Err(MoneyError::Invalid);
    }
    if spend <= 0 {
        return Err(MoneyError::Invalid);
    }
    let q = spend as f64 / price(t);
    store
        .with_db(|db| {
            if !p.current(store) {
                return Ok(Err(MoneyError::Invalid));
            }
            let tx = db.transaction()?;
            if let Err(e) = money::book(&tx, ACCOUNT, -spend, &format!("Kauf {} ({})", t.name, p.name), Some(t.symbol)) {
                return Ok(Err(e));
            }
            tx.execute(
                "INSERT INTO holdings(pet_id, symbol, qty, cost) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(pet_id, symbol) DO UPDATE SET qty = qty + ?3, cost = cost + ?4",
                params![p.id, t.symbol, q, spend],
            )?;
            tx.commit()?;
            Ok(Ok(q))
        })
        .map_err(MoneyError::from)?
}

/// Sells everything of one symbol at today's price. Returns proceeds. Reading and deleting the
/// position happen in one transaction: two sells of the same position pay once.
pub fn sell_all(cfg: &Config, store: &MemoryStore, p: &Pet, symbol: &str, consent: Consent) -> Result<i64, MoneyError> {
    let t = check(cfg, store, p, symbol, consent)?;
    let px = price(t);
    store
        .with_db(|db| {
            if !p.current(store) {
                return Ok(Err(MoneyError::Invalid));
            }
            let tx = db.transaction()?;
            let (q, cost): (f64, i64) = tx
                .query_row("SELECT qty,cost FROM holdings WHERE pet_id=?1 AND symbol=?2", params![p.id, t.symbol], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?
                .unwrap_or((0.0, 0));
            if q <= 0.0 || tx.execute("DELETE FROM holdings WHERE pet_id=?1 AND symbol=?2", params![p.id, t.symbol])? != 1 {
                return Ok(Err(MoneyError::Insufficient));
            }
            let proceeds = (q * px).floor() as i64;
            if let Err(e) = money::book(&tx, ACCOUNT, proceeds, &format!("Verkauf {} ({})", t.name, p.name), Some(t.symbol)) {
                return Ok(Err(e));
            }
            tx.execute(
                "INSERT INTO stats(key,value) VALUES (?1,?2)
                ON CONFLICT(key) DO UPDATE SET value=CAST(value AS INTEGER)+excluded.value",
                params![format!("market:closed:{}:{}", p.id, t.symbol), proceeds - cost],
            )?;
            tx.commit()?;
            Ok(Ok(proceeds))
        })
        .map_err(MoneyError::from)
        .and_then(|r| r)
        .inspect(|&got| log_event(store, Some(p.id), "market", &format!("{} verkaufte {} für {got}🍪", p.name, t.name)))
}

/// Daily dividends on held stocks.
pub fn new_day(store: &MemoryStore, cfg: &Config, p: &Pet) -> Vec<String> {
    if !p.current(store) || !super::enabled(cfg, "market") {
        return Vec::new();
    }
    let mut total = 0.0;
    for t in TICKERS.iter().filter(|t| t.dividend > 0.0) {
        let (q, _) = holding(store, p.id, t.symbol);
        total += q * price(t) * t.dividend / 100.0 / 365.0;
    }
    let pay = total.floor() as i64;
    if pay > 0 {
        money::earn(store, ACCOUNT, pay, &format!("Dividenden ({})", p.name));
        return vec![format!("📈 {} bekam {pay}🍪 Dividende auf die Bank.", p.name)];
    }
    Vec::new()
}

pub fn watchlist(cfg: &Config) -> Vec<String> {
    cfg.get_str("game.watchlist", "").split(',').filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{adopt, ensure_kylie, pet, Stage};

    #[test]
    fn gazette_is_reproducible_bounded_and_matches_every_quote() {
        let mut signs = [false; 4];
        for day in EPOCH..EPOCH + 100 {
            let b = bulletin_on(day);
            assert_eq!(b, bulletin_on(day));
            assert!(!b.de.is_empty() && !b.en.is_empty());
            assert!(b.stock_pct.abs() <= 2.0 && b.coin_pct.abs() <= 3.0);
            signs[usize::from(b.stock_pct > 0.0)] = true;
            signs[2 + usize::from(b.coin_pct > 0.0)] = true;
            for t in TICKERS {
                let pct = if t.coin { b.coin_pct } else { b.stock_pct };
                let expected = t.base * (1.0 + pct / 100.0);
                assert!((quote(t, day, 0.0) - expected).abs() <= 0.005001);
            }
        }
        assert!(signs.into_iter().all(|seen| seen));
        let today = day_index(Local::now().date_naive());
        for t in TICKERS {
            for (offset, px) in history(t, 7).into_iter().rev().enumerate() {
                assert_eq!(px, price_on(t, today - offset as i64));
            }
        }
    }

    #[test]
    fn deterministic_prices_and_adult_only_trading() {
        let t = ticker("MEOW").unwrap();
        assert_eq!(price_on(t, EPOCH + 300), price_on(t, EPOCH + 300));
        assert_ne!(price_on(t, EPOCH + 300), price_on(t, EPOCH + 301));
        for tk in TICKERS {
            let p = price_on(tk, EPOCH + 3000);
            assert!(p > tk.base * 0.05 && p < tk.base * 20.0, "{} {p}", tk.symbol);
        }
        assert_eq!(history(t, 30).len(), 30);
        assert_eq!(*history(t, 30).last().unwrap(), price(t));

        let store = crate::game::test_store("market");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        assert_eq!(unlocked(&store).len(), 5, "adult Kylie's growth days must not unlock tickers");
        store.with_db(|db| db.execute("UPDATE pets SET active_days=10 WHERE id=1", [])).unwrap();
        assert_eq!(unlocked(&store).len(), 7);
        let kid = adopt(&store, "Mini", "cat_luna", Stage::Teen, Speed::Normal, serde_json::json!({})).unwrap();
        let teen = pet(&store, kid).unwrap();
        assert_eq!(buy(&cfg, &store, &teen, "PFOT", 5, Consent::confirmed()), Err(MoneyError::Invalid));
        let k = pet(&store, 1).unwrap();
        assert_eq!(buy(&cfg, &store, &k, "PFOT", 5, Consent::automatic()), Err(MoneyError::NoConsent));
        assert_eq!(buy(&cfg, &store, &k, "PFOT", 999, Consent::confirmed()), Err(MoneyError::Insufficient));
        assert_eq!(holding(&store, 1, "PFOT").0, 0.0);
        let q = buy(&cfg, &store, &k, "PFOT", 20, Consent::confirmed()).unwrap();
        assert!(q > 0.0);
        assert_eq!((money::balance(&store, "bank"), money::balance(&store, "cash:1")), (30, 25), "depot trades use the bank");
        let back = sell_all(&cfg, &store, &k, "PFOT", Consent::confirmed()).unwrap();
        assert!((19..=20).contains(&back), "same-day round trip loses at most rounding: {back}");
        assert_eq!(money::balance(&store, "bank"), 30 + back);
        assert_eq!(realized(&store, k.id, "PFOT"), back - 20);
        assert_eq!(sell_all(&cfg, &store, &k, "PFOT", Consent::confirmed()), Err(MoneyError::Insufficient));
        assert_eq!(realized(&store, k.id, "PFOT"), back - 20);
        // Two sells of the same position from stale views (double click, second dialog): paid once.
        buy(&cfg, &store, &k, "MIAU", 10, Consent::confirmed()).unwrap();
        let (view_a, view_b) = (pet(&store, 1).unwrap(), pet(&store, 1).unwrap());
        let bank = money::balance(&store, "bank");
        let got = sell_all(&cfg, &store, &view_a, "MIAU", Consent::confirmed()).unwrap();
        assert_eq!(sell_all(&cfg, &store, &view_b, "MIAU", Consent::confirmed()), Err(MoneyError::Insufficient));
        assert_eq!(money::balance(&store, "bank"), bank + got);
    }

    #[test]
    fn sandbox_trades_survive_restart_without_changing_main() {
        use crate::game::{career, discoveries, goals::set_mode, save_pet, shop};
        let store = crate::game::test_store("separate_trades");
        let path = store.path.clone();
        let cfg = Config::load(path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        let mut main = pet(&store, 1).unwrap();
        buy(&cfg, &store, &main, "MIAU", 8, Consent::confirmed()).unwrap();
        let main_ledger = money::ledger(&store, None, 100);
        let main_holding = holding(&store, 1, "MIAU");
        store.set_friendship_points(17);
        store.set_stat("diary:today", "hello");
        assert!(set_mode(&cfg, &store, "sandbox"));
        let mut sand = pet(&store, 1).unwrap();
        assert_eq!(store.get_friendship_points(), 0);
        assert_eq!(store.get_stat("diary:today").as_deref(), Some("hello"));
        assert_eq!(holding(&store, 1, "MIAU"), (0.0, 0));
        assert_eq!(buy(&cfg, &store, &main, "KUSH", 7, Consent::confirmed()), Err(MoneyError::Invalid));
        main.name = "stale".into();
        save_pet(&store, &main);
        assert_eq!(pet(&store, 1).unwrap().name, sand.name);
        assert_eq!(unlocked(&store).len(), TICKERS.len());
        buy(&cfg, &store, &sand, "KUSH", 11, Consent::confirmed()).unwrap();
        let sand_holding = holding(&store, 1, "KUSH");
        assert_eq!(sand_holding.1, 11);
        assert_eq!(money::balance(&store, "bank"), 39);
        career::take_loan(&store, &sand, 10, Consent::confirmed()).unwrap();
        money::transfer(&store, Some("cash:1"), Some("bank"), 2, "transfer", Consent::confirmed()).unwrap();
        assert!(shop::feed(&store, &mut sand, "food:kibble").is_some());
        crate::story::Story::new(&store, "sandbox").set("found:G01", "1");
        store.set_stat("life_grew_up", "1");
        assert_eq!(discoveries(&store), 1);
        let sand_ledger = money::ledger(&store, None, 100);
        assert!(set_mode(&cfg, &store, "story"));
        assert_eq!(sell_all(&cfg, &store, &sand, "MIAU", Consent::confirmed()), Err(MoneyError::Invalid));
        drop(store);

        for mode in ["story", "sandbox", "desktop"] {
            let cfg = Config::load(path.with_file_name("config.json"));
            let store = MemoryStore::open(&path).unwrap();
            store.select_game_profile(&cfg).unwrap();
            assert_eq!(crate::game::goals::mode(&cfg), mode);
            let accounts = ["bank", "cash:1"].map(|a| money::balance(&store, a));
            if mode == "sandbox" {
                assert_eq!(accounts, [51, 23]);
                assert_eq!(holding(&store, 1, "KUSH"), sand_holding);
                assert_eq!(career::debt(&store, 1), 10);
                assert_eq!(money::ledger(&store, None, 100), sand_ledger);
                assert_eq!(money::qty(&store, "shared", "food:kibble"), 5);
                assert_eq!(discoveries(&store), 1);
                assert!(set_mode(&cfg, &store, "desktop"));
            } else {
                assert_eq!(accounts, [42, 25]);
                assert_eq!(holding(&store, 1, "MIAU"), main_holding);
                assert_eq!(holding(&store, 1, "KUSH"), (0.0, 0));
                assert_eq!(career::debt(&store, 1), 0);
                assert_eq!(money::ledger(&store, None, 100), main_ledger);
                assert_eq!(money::qty(&store, "shared", "food:kibble"), 6);
                assert_eq!(store.get_stat("life_grew_up"), None);
                assert_eq!(store.get_friendship_points(), 17);
                assert_eq!(discoveries(&store), 0);
                assert_eq!(unlocked(&store).len(), 5);
                if mode == "story" {
                    assert!(set_mode(&cfg, &store, "sandbox"));
                }
            }
        }
    }

    #[test]
    fn adopted_adult_starts_small_discoveries_open_more_and_sandbox_keeps_holdings() {
        let store = crate::game::test_store("market_start");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        let id = adopt(&store, "Luna", "cat_luna", Stage::Adult, Speed::Normal, serde_json::json!({})).unwrap();
        let open = unlocked(&store);
        assert_eq!((open.iter().filter(|t| !t.coin).count(), open.iter().filter(|t| t.coin).count()), (3, 2));
        let luna = pet(&store, id).unwrap();
        buy(&cfg, &store, &luna, "MEOW", 10, Consent::confirmed()).unwrap();
        assert_eq!(buy(&cfg, &store, &luna, "KUSH", 10, Consent::confirmed()), Err(MoneyError::Invalid));
        // A story discovery opens one more ticker.
        store.with_db(|db| db.execute("INSERT INTO story(profile, key, value) VALUES ('main', 'found:G01', '1')", [])).unwrap();
        assert_eq!(unlocked(&store).len(), 6);
        // Switching to sandbox and back never touches regular holdings or accounts.
        let now = chrono::Local::now().timestamp() as f64;
        crate::game::goals::tick(&store, &cfg, now); // one-time achievements out of the way
        let snap = || {
            let accts = ["bank", "cash:1", &format!("cash:{id}")].map(|a| money::balance(&store, a));
            (accts, holding(&store, id, "MEOW"))
        };
        let before = snap();
        assert!(crate::game::goals::set_mode(&cfg, &store, "sandbox"));
        crate::game::goals::tick(&store, &cfg, now + 60.0);
        assert_eq!(unlocked(&store).len(), TICKERS.len());
        assert!(crate::game::goals::set_mode(&cfg, &store, "story"));
        crate::game::goals::tick(&store, &cfg, now + 120.0);
        assert_eq!(snap(), before);
        assert_eq!(unlocked(&store).len(), 6);
    }
}
