//! Daily quests (#6): three per day, picked deterministically from the date, plus three weekly
//! tasks with bigger rewards (7.0 goals). Progress is counted in `fun::add_friendship_points`,
//! the one place all activity flows through; focus sessions and expeditions record directly.
//! Each payout is claimed once per day/week key (`qdone:` / `wdone:` stats), so nothing pays twice.

use chrono::{Datelike, Local, NaiveDate};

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
    Quest { kind: "chat", goal: 5, reward: 10, de: "Stell eine Frage oder schreib {n} Nachrichten", en: "Ask a question or send {n} messages" },
    Quest { kind: "treat", goal: 2, reward: 8, de: "Gib {n} Leckerlis", en: "Give {n} treats" },
    Quest { kind: "play", goal: 3, reward: 10, de: "Spiel {n}× zusammen", en: "Play together {n}×" },
    Quest { kind: "yarn", goal: 3, reward: 8, de: "Fang {n} Wollknäuel", en: "Catch {n} yarn balls" },
    Quest { kind: "bubble", goal: 5, reward: 6, de: "Klick {n} Sprechblasen", en: "Click {n} speech bubbles" },
    Quest { kind: "season_prop", goal: 1, reward: 12, de: "Bau {n} Saison-Objekt", en: "Build {n} seasonal prop" },
    Quest { kind: "collect", goal: 1, reward: 8, de: "Fang {n} Saison-Fundstück", en: "Catch {n} seasonal find" },
    Quest { kind: "curious", goal: 1, reward: 6, de: "Beantworte {n} neugierige Frage", en: "Answer {n} curious question" },
];

const WEEK_POOL: &[Quest] = &[
    Quest { kind: "quest", goal: 7, reward: 40, de: "Schaff {n} Tagesaufgaben", en: "Finish {n} daily quests" },
    Quest { kind: "chat", goal: 25, reward: 30, de: "Schreib {n} Nachrichten", en: "Send {n} messages" },
    Quest { kind: "play", goal: 12, reward: 30, de: "Spiel {n}× zusammen", en: "Play together {n}×" },
    Quest { kind: "focus", goal: 3, reward: 45, de: "Schließ {n} Fokuszeiten ab", en: "Finish {n} focus sessions" },
    Quest { kind: "collect", goal: 5, reward: 35, de: "Fang {n} Saison-Fundstücke", en: "Catch {n} seasonal finds" },
    Quest { kind: "treat", goal: 10, reward: 30, de: "Gib {n} Leckerlis", en: "Give {n} treats" },
];

fn day_key(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

/// ISO week ("2026-W53"): the week-year, not the calendar year, so New Year's week stays one week.
pub fn week_key(d: NaiveDate) -> String {
    d.format("%G-W%V").to_string()
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn pick(pool: &'static [Quest], offset: usize) -> Vec<&'static Quest> {
    let mut idx: Vec<usize> = (0..pool.len()).collect();
    // ponytail: rotate by day/week number; true shuffle not needed for 3-of-n.
    idx.rotate_left(offset % pool.len());
    idx.into_iter().take(3).map(|i| &pool[i]).collect()
}

pub fn quests_on(d: NaiveDate) -> Vec<&'static Quest> {
    pick(POOL, d.num_days_from_ce() as usize * 3)
}

pub fn todays_quests() -> Vec<&'static Quest> {
    quests_on(today())
}

pub fn weekly_on(d: NaiveDate) -> Vec<&'static Quest> {
    let w = d.iso_week();
    pick(WEEK_POOL, (w.year() * 53 + w.week() as i32) as usize)
}

pub fn this_weeks_quests() -> Vec<&'static Quest> {
    weekly_on(today())
}

fn stat_i(store: &MemoryStore, key: &str) -> i64 {
    store.get_stat(key).and_then(|v| v.parse().ok()).unwrap_or(0)
}

pub fn progress(store: &MemoryStore, q: &Quest) -> i64 {
    stat_i(store, &format!("quest:{}:{}", day_key(today()), q.kind))
}

pub fn weekly_progress(store: &MemoryStore, q: &Quest) -> i64 {
    stat_i(store, &format!("wquest:{}:{}", week_key(today()), q.kind))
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
    record_on(store, kind, today())
}

pub fn record_on(store: &MemoryStore, kind: &str, d: NaiveDate) -> Option<String> {
    let weekly = record_weekly(store, if kind == "chat_question" { "chat" } else { kind }, d);
    let question = kind == "chat_question";
    let kind = if question { "chat" } else { kind };
    let daily = (|| {
        let q = quests_on(d).into_iter().find(|q| q.kind == kind)?;
        let day = day_key(d);
        let key = format!("quest:{day}:{kind}");
        let mut n = store.increment_stat(&key, 1);
        if question && n < q.goal {
            n = store.increment_stat(&key, q.goal - n);
        }
        if n != q.goal || !crate::game::goals::claim(store, &format!("qdone:{day}:{kind}")) {
            return None;
        }
        reward(store, q.reward, "Tagesaufgabe");
        store.increment_stat("quests_done", 1);
        let _ = record_weekly(store, "quest", d);
        Some(q.title())
    })();
    daily.or(weekly)
}

fn record_weekly(store: &MemoryStore, kind: &str, d: NaiveDate) -> Option<String> {
    let q = weekly_on(d).into_iter().find(|q| q.kind == kind)?;
    let week = week_key(d);
    let n = store.increment_stat(&format!("wquest:{week}:{kind}"), 1);
    if n != q.goal || !crate::game::goals::claim(store, &format!("wdone:{week}:{kind}")) {
        return None;
    }
    reward(store, q.reward, "Wochenaufgabe");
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
        let w = this_weeks_quests();
        assert!(w.len() == 3 && w[0].kind != w[1].kind && w[1].kind != w[2].kind && w[0].kind != w[2].kind);
    }

    #[test]
    fn week_keys_follow_iso_weeks_across_new_year() {
        let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day).unwrap();
        assert_eq!(week_key(d(2026, 12, 28)), "2026-W53");
        assert_eq!(week_key(d(2027, 1, 3)), "2026-W53");
        assert_eq!(week_key(d(2027, 1, 4)), "2027-W01");
        assert_eq!(week_key(d(2024, 12, 30)), "2025-W01");
        // Same week → same tasks, even across the calendar year.
        let k = |q: Vec<&Quest>| q.iter().map(|q| q.kind).collect::<Vec<_>>();
        assert_eq!(k(weekly_on(d(2026, 12, 28))), k(weekly_on(d(2027, 1, 3))));
        // Consecutive weeks cycle through more than two sets.
        let sets: std::collections::HashSet<_> = (0..6).map(|w| k(weekly_on(d(2027, 1, 4) + chrono::Duration::weeks(w)))).collect();
        assert_eq!(sets.len(), 6);
    }

    #[test]
    fn one_question_finishes_chat_without_repeating_the_reward() {
        let store = crate::game::test_store("question_daily");
        let d = (1..=28).map(|d| NaiveDate::from_ymd_opt(2026, 12, d).unwrap())
            .find(|&d| quests_on(d).iter().any(|q| q.kind == "chat")).unwrap();
        record_on(&store, "chat", d);
        let before = treats(&store);
        record_on(&store, "chat_question", d);
        assert_eq!(treats(&store), before + 10);
        record_on(&store, "chat_question", d);
        assert_eq!(treats(&store), before + 10);
    }

    #[test]
    fn daily_and_weekly_pay_once() {
        let store = crate::game::test_store("quests");
        let d = NaiveDate::from_ymd_opt(2026, 12, 19).unwrap();
        let q = quests_on(d)[0];
        let start = treats(&store);
        for _ in 0..q.goal * 3 {
            record_on(&store, q.kind, d);
        }
        let weekly_bonus: i64 = weekly_on(d).iter().filter(|w| w.kind == q.kind && w.goal <= q.goal * 3).map(|w| w.reward).sum();
        assert_eq!(treats(&store), start + q.reward + weekly_bonus);
        // A reset counter (e.g. a restored stat) still can't pay the same day twice.
        store.set_stat(&format!("quest:{}:{}", day_key(d), q.kind), "0");
        for _ in 0..q.goal {
            record_on(&store, q.kind, d);
        }
        assert_eq!(treats(&store), start + q.reward + weekly_bonus);
        // Weekly: a kind of this week pays its bigger reward exactly once.
        let w = weekly_on(d)[0];
        let before = treats(&store);
        let done_before = stat_i(&store, &format!("wquest:{}:{}", week_key(d), w.kind));
        for _ in 0..(w.goal * 2) {
            record_weekly(&store, w.kind, d);
        }
        let paid = treats(&store) - before;
        assert!(paid == w.reward || done_before >= w.goal && paid == 0, "paid {paid}");
        for _ in 0..w.goal {
            record_weekly(&store, w.kind, d);
        }
        assert_eq!(treats(&store) - before, paid);
    }
}
