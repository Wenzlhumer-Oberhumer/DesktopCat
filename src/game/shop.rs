//! Shop catalog, daily offers, buying/selling and feeding with learned food preferences.

use super::money::{self, Consent, MoneyError};
use super::{log_event, Difficulty, Pet};
use crate::config::Config;
use crate::memory_store::MemoryStore;
use chrono::{Datelike, Local};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Food,
    Toy,
    Furniture,
    Wear,
}

pub struct Item {
    pub id: &'static str,
    pub de: &'static str,
    pub en: &'static str,
    pub icon: &'static str,
    pub price: i64,
    pub kind: Kind,
    /// Food: (fullness, mood). Toy: (0, mood).
    pub effect: (f64, f64),
    /// Only offered in these months (1..=12); empty = all year.
    pub months: &'static [u32],
}

impl Item {
    pub fn name(&self) -> &'static str {
        crate::dialogs::bi(self.de, self.en)
    }
}

pub const CATALOG: &[Item] = &[
    Item { id: "food:kibble", de: "Trockenfutter", en: "Kibble", icon: "🥣", price: 2, kind: Kind::Food, effect: (30.0, 2.0), months: &[] },
    Item { id: "food:fish", de: "Frischer Fisch", en: "Fresh fish", icon: "🐟", price: 5, kind: Kind::Food, effect: (45.0, 10.0), months: &[] },
    Item { id: "food:chicken", de: "Hühnchen", en: "Chicken", icon: "🍗", price: 6, kind: Kind::Food, effect: (50.0, 8.0), months: &[] },
    Item { id: "food:milk", de: "Katzenmilch", en: "Cat milk", icon: "🥛", price: 3, kind: Kind::Food, effect: (15.0, 8.0), months: &[] },
    Item { id: "food:veggies", de: "Gemüse-Mix", en: "Veggie mix", icon: "🥕", price: 3, kind: Kind::Food, effect: (30.0, 1.0), months: &[] },
    Item { id: "food:berries", de: "Beeren", en: "Berries", icon: "🍓", price: 4, kind: Kind::Food, effect: (20.0, 9.0), months: &[5, 6, 7, 8] },
    Item { id: "food:pumpkin", de: "Kürbis-Snack", en: "Pumpkin snack", icon: "🎃", price: 4, kind: Kind::Food, effect: (25.0, 10.0), months: &[9, 10, 11] },
    Item { id: "food:cookie", de: "Plätzchen", en: "Christmas cookie", icon: "🍪", price: 4, kind: Kind::Food, effect: (15.0, 14.0), months: &[11, 12, 1] },
    Item { id: "food:cake", de: "Torte", en: "Cake", icon: "🎂", price: 12, kind: Kind::Food, effect: (35.0, 25.0), months: &[] },
    Item { id: "toy:ball", de: "Ball", en: "Ball", icon: "⚽", price: 8, kind: Kind::Toy, effect: (0.0, 12.0), months: &[] },
    Item { id: "toy:mouse", de: "Spielmaus", en: "Toy mouse", icon: "🐭", price: 6, kind: Kind::Toy, effect: (0.0, 10.0), months: &[] },
    Item { id: "toy:feather", de: "Federangel", en: "Feather wand", icon: "🪶", price: 10, kind: Kind::Toy, effect: (0.0, 15.0), months: &[] },
    Item { id: "home:bed", de: "Kuschelbett", en: "Cozy bed", icon: "🛏", price: 30, kind: Kind::Furniture, effect: (0.0, 0.0), months: &[] },
    Item { id: "home:plant", de: "Zimmerpflanze", en: "House plant", icon: "🪴", price: 15, kind: Kind::Furniture, effect: (0.0, 0.0), months: &[] },
    Item { id: "home:lamp", de: "Stehlampe", en: "Floor lamp", icon: "💡", price: 18, kind: Kind::Furniture, effect: (0.0, 0.0), months: &[] },
    Item { id: "home:rug", de: "Teppich", en: "Rug", icon: "🟫", price: 20, kind: Kind::Furniture, effect: (0.0, 0.0), months: &[] },
    Item { id: "home:tree", de: "Kratzbaum", en: "Cat tree", icon: "🌳", price: 40, kind: Kind::Furniture, effect: (0.0, 0.0), months: &[] },
];

pub fn item(id: &str) -> Option<&'static Item> {
    CATALOG.iter().find(|i| i.id == id)
}

fn day_seed() -> u64 {
    Local::now().date_naive().num_days_from_ce() as u64
}

/// Price after difficulty, inflation and today's offer.
pub fn price(cfg: &Config, it: &Item) -> i64 {
    let base = it.price as f64 * Difficulty::from_cfg(cfg).cost() * inflation(cfg);
    let p = if todays_offers().contains(&it.id) { base * 0.7 } else { base };
    p.round().max(1.0) as i64
}

/// Slow, capped price growth while the economy is on: +1 % per 10 game days, max +50 %.
pub fn inflation(cfg: &Config) -> f64 {
    if !super::enabled(cfg, "inflation") {
        return 1.0;
    }
    let start = cfg.get_i64("game.start_day", 0);
    if start == 0 {
        cfg.set_i64("game.start_day", day_seed() as i64);
        return 1.0;
    }
    (1.0 + (day_seed() as i64 - start).max(0) as f64 / 1000.0).min(1.5)
}

/// Three discounted items per day, plus in-season goods.
pub fn todays_offers() -> Vec<&'static str> {
    let n = CATALOG.len() as u64;
    let s = day_seed().wrapping_mul(2654435761);
    let mut out: Vec<&'static str> = Vec::new();
    for k in 0..6u64 {
        let id = CATALOG[((s >> (k * 5)) % n) as usize].id;
        if !out.contains(&id) && out.len() < 3 {
            out.push(id);
        }
    }
    out
}

pub fn available(it: &Item) -> bool {
    it.months.is_empty() || it.months.contains(&Local::now().month())
}

/// Buys `n` items for `owner` ("shared" pantry or a pet id) from `account`. One transaction.
pub fn buy(store: &MemoryStore, cfg: &Config, account: &str, owner: &str, id: &str, n: i64, consent: Consent) -> Result<i64, MoneyError> {
    let it = item(id).ok_or(MoneyError::Invalid)?;
    if n <= 0 || !available(it) {
        return Err(MoneyError::Invalid);
    }
    if !consent.by_player() {
        return Err(MoneyError::NoConsent);
    }
    let total = price(cfg, it) * n;
    store
        .with_db(|db| {
            let tx = db.transaction()?;
            let r = money::book(&tx, account, -total, it.de, Some(id)).and_then(|_| money::add_item(&tx, owner, id, n));
            match r {
                Ok(()) => tx.commit().map(|_| Ok(total)),
                Err(e) => Ok(Err(e)),
            }
        })
        .map_err(MoneyError::from)?
}

/// Sells one item back for half the current price (never the full price).
pub fn sell(store: &MemoryStore, cfg: &Config, account: &str, owner: &str, id: &str, consent: Consent) -> Result<i64, MoneyError> {
    let it = item(id).ok_or(MoneyError::Invalid)?;
    if !consent.by_player() {
        return Err(MoneyError::NoConsent);
    }
    let back = (price(cfg, it) / 2).max(1);
    store
        .with_db(|db| {
            let tx = db.transaction()?;
            if tx.execute("UPDATE inventory SET qty = qty - 1 WHERE owner=?1 AND item=?2 AND qty > 0", [owner, id])? != 1 {
                return Ok(Err(MoneyError::Insufficient));
            }
            if let Err(e) = money::book(&tx, account, back, &format!("Verkauf {}", it.de), Some(id)) {
                return Ok(Err(e));
            }
            tx.commit()?;
            Ok(Ok(back))
        })
        .map_err(MoneyError::from)?
}

/// How much a pet likes a food: learned from what it ate (and its traits), -1.0..=1.0.
pub fn liking(p: &Pet, food: &str) -> f64 {
    let eaten = p.prefs[food].as_f64().unwrap_or(0.0);
    let total: f64 = p.prefs.as_object().map(|o| o.values().filter_map(|v| v.as_f64()).sum()).unwrap_or(0.0);
    // Each pet has an innate taste derived from its id, so two pets differ.
    let innate = ((p.id as u64).wrapping_mul(31).wrapping_add(food.len() as u64 * 17) % 7) as f64 / 6.0 - 0.5;
    let habit = if total > 0.0 { eaten / total } else { 0.0 };
    (innate + habit).clamp(-1.0, 1.0)
}

pub fn favorite_food(p: &Pet) -> Option<&'static Item> {
    CATALOG
        .iter()
        .filter(|i| i.kind == Kind::Food)
        .max_by(|a, b| liking(p, a.id).total_cmp(&liking(p, b.id)))
}

/// Feeds `food` from the pet's own or the shared stock. Returns the reaction text.
pub fn feed(store: &MemoryStore, p: &mut Pet, food: &str) -> Option<String> {
    let it = item(food).filter(|i| i.kind == Kind::Food)?;
    if !money::take_item(store, &p.id.to_string(), food) {
        return None;
    }
    let like = liking(p, food);
    p.hunger = (p.hunger + it.effect.0).min(100.0);
    p.happiness = (p.happiness + it.effect.1 * (1.0 + like * 0.5)).clamp(0.0, 100.0);
    let n = p.prefs[food].as_f64().unwrap_or(0.0) + 1.0;
    p.prefs[food] = serde_json::json!(n);
    super::save_pet(store, p);
    log_event(store, Some(p.id), "eat", &format!("{} hat {} gegessen", p.name, it.de));
    Some(if like > 0.3 {
        crate::dialogs::bi("Mmmh, mein Lieblingsessen! 😻", "Yum, my favourite! 😻").to_string()
    } else if like < -0.3 {
        crate::dialogs::bi("Naja… es geht so. 😼", "Meh… it’s okay. 😼").to_string()
    } else {
        crate::dialogs::bi("Lecker, danke! 🐾", "Tasty, thanks! 🐾").to_string()
    })
}

/// Best food in stock for this pet (own stock first, then pantry).
pub fn best_food_in_stock(store: &MemoryStore, p: &Pet) -> Option<&'static str> {
    let own = p.id.to_string();
    CATALOG
        .iter()
        .filter(|i| i.kind == Kind::Food && (money::qty(store, &own, i.id) > 0 || money::qty(store, "shared", i.id) > 0))
        .max_by(|a, b| liking(p, a.id).total_cmp(&liking(p, b.id)))
        .map(|i| i.id)
}

pub fn wishlist(cfg: &Config) -> Vec<String> {
    cfg.get_str("game.wishlist", "").split(',').filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

pub fn toggle_wish(cfg: &Config, id: &str) {
    let mut w = wishlist(cfg);
    if let Some(i) = w.iter().position(|x| x == id) {
        w.remove(i);
    } else {
        w.push(id.to_owned());
    }
    cfg.set_str("game.wishlist", &w.join(","));
    cfg.save();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buy_sell_feed() {
        let store = crate::game::test_store("shop");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        assert_eq!(todays_offers().len(), 3);
        let p = price(&cfg, item("food:fish").unwrap());
        assert_eq!(buy(&store, &cfg, "cash:1", "shared", "food:fish", 2, Consent::automatic()), Err(MoneyError::NoConsent));
        assert_eq!(buy(&store, &cfg, "cash:1", "shared", "food:fish", 2, Consent::confirmed()), Ok(2 * p));
        assert_eq!(money::balance(&store, "cash:1"), 25 - 2 * p);
        assert_eq!(buy(&store, &cfg, "cash:1", "shared", "food:cake", 99, Consent::confirmed()), Err(MoneyError::Insufficient));
        assert_eq!(money::qty(&store, "shared", "food:cake"), 0);
        let back = sell(&store, &cfg, "cash:1", "shared", "food:fish", Consent::confirmed()).unwrap();
        assert!(back <= p / 2 + 1 && back < p);
        let mut kylie = crate::game::pet(&store, 1).unwrap();
        kylie.hunger = 10.0;
        assert!(feed(&store, &mut kylie, "food:fish").is_some());
        assert_eq!(kylie.hunger, 55.0);
        assert_eq!(crate::game::pet(&store, 1).unwrap().prefs["food:fish"], 1.0);
        assert!(feed(&store, &mut kylie, "food:fish").is_none(), "only one fish left after selling one");
    }
}
