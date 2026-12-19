//! Daily quests (#6): three per day, picked deterministically from the date.
//! Progress is counted in `fun::add_friendship_points`, the one place all activity flows through.

use chrono::{Datelike, Local};

use crate::i18n;
use crate::memory_store::MemoryStore;

pub struct Quest {
    pub kind: &'static str,
    pub goal: i64,
    pub reward: i64, // treats 🍪
    de: &'static str,
    en: &'static str,
}

impl Quest {
    pub fn title(&self) -> String {
        let t = if i18n::lang() == "en" { self.en } else { self.de };
        t.replace("{n}", &self.goal.to_string())
    }
}

const POOL: &[Quest] = &[
    Quest { kind: "chat", goal: 5, reward: 10, de: "Schreib {n} Nachrichten", en: "Send {n} messages" },
    Quest { kind: "treat", goal: 2, reward: 8, de: "Gib {n} Leckerlis", en: "Give {n} treats" },
    Quest { kind: "play", goal: 3, reward: 10, de: "Spiel {n}× zusammen", en: "Play together {n}×" },
    Quest { kind: "yarn", goal: 3, reward: 8, de: "Fang {n} Wollknäuel", en: "Catch {n} yarn balls" },
    Quest { kind: "bubble", goal: 5, reward: 6, de: "Klick {n} Sprechblasen", en: "Click {n} speech bubbles" },
    Quest { kind: "season_prop", goal: 1, reward: 12, de: "Bau {n} Saison-Objekt", en: "Build {n} seasonal prop" },
    Quest { kind: "collect", goal: 1, reward: 8, de: "Fang {n} Saison-Fundstück", en: "Catch {n} seasonal find" },
    Quest { kind: "curious", goal: 1, reward: 6, de: "Beantworte {n} neugierige Frage", en: "Answer {n} curious question" },
];

fn today() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn todays_quests() -> Vec<&'static Quest> {
    let d = Local::now().date_naive().num_days_from_ce() as usize;
    let mut idx: Vec<usize> = (0..POOL.len()).collect();
    // ponytail: rotate by day number; true shuffle not needed for 3-of-7.
    idx.rotate_left((d * 3) % POOL.len());
    idx.into_iter().take(3).map(|i| &POOL[i]).collect()
}

pub fn progress(store: &MemoryStore, q: &Quest) -> i64 {
    store
        .get_stat(&format!("quest:{}:{}", today(), q.kind))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

/// 7.0: 🍪 are Kylie's cash (pet 1). The 6.x `treats` stat is kept untouched for downgrades.
pub fn treats(store: &MemoryStore) -> i64 {
    crate::game::money::balance(store, "cash:1")
}

/// Rewards from quests, petting etc. go to Kylie's cash.
pub fn reward(store: &MemoryStore, amount: i64, memo: &str) {
    crate::game::money::earn(store, "cash:1", amount, memo);
}

/// Counts an activity; returns the quest just completed (if any) after paying its reward.
pub fn record(store: &MemoryStore, kind: &str) -> Option<String> {
    let q = todays_quests().into_iter().find(|q| q.kind == kind)?;
    let n = store.increment_stat(&format!("quest:{}:{}", today(), kind), 1);
    if n != q.goal {
        return None;
    }
    reward(store, q.reward, "Tagesaufgabe");
    store.increment_stat("quests_done", 1);
    Some(q.title())
}

/// Premium accessories (v6 set) cost treats; everything else is free.
pub const PREMIUM_COST: i64 = 25;
pub fn is_premium(acc: &str) -> bool {
    let all = crate::accessories::ACCESSORY_NAMES;
    all.iter().position(|a| *a == "chef_hat").is_some_and(|start| all[start..].contains(&acc))
}
pub fn owns(store: &MemoryStore, acc: &str) -> bool {
    !is_premium(acc) || store.get_stat(&format!("owned:{acc}")).is_some()
}
pub fn buy(store: &MemoryStore, acc: &str) -> bool {
    if owns(store, acc) {
        return true;
    }
    let ok = crate::game::money::transfer(store, Some("cash:1"), None, PREMIUM_COST, &format!("Accessoire {acc}"),
        crate::game::money::Consent::confirmed()).is_ok();
    if ok {
        store.set_stat(&format!("owned:{acc}"), "1");
    }
    ok
}

/// Spends Kylie's cash after a player click; atomic, false if not enough.
pub fn spend(store: &MemoryStore, cost: i64, memo: &str) -> bool {
    crate::game::money::transfer(store, Some("cash:1"), None, cost, memo, crate::game::money::Consent::confirmed()).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_distinct_quests_per_day() {
        let q = todays_quests();
        assert_eq!(q.len(), 3);
        assert!(is_premium("cape") && !is_premium("bow"));
        assert!(q[0].kind != q[1].kind && q[1].kind != q[2].kind && q[0].kind != q[2].kind);
    }
}
