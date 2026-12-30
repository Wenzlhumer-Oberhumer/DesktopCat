//! Personal memories live in the active game database, never in the cross-PC code.
use super::*;
pub(super) use crate::windows::pet_window::feelings::Feeling;
use rusqlite::Transaction;
use std::sync::atomic::{AtomicU64, Ordering};

// Only an invalidation counter crosses threads. The desktop re-reads the current profile.
static REV: AtomicU64 = AtomicU64::new(0);
pub(crate) fn revision() -> u64 { REV.load(Ordering::Acquire) }
pub(super) fn notify() { REV.fetch_add(1, Ordering::Release); }

#[derive(Serialize, Deserialize)]
pub(crate) struct Moment {
    pub at: f64,
    pub feeling: Feeling,
    pub line: String,
}

pub(crate) fn memories(store: &MemoryStore, id: i64) -> Vec<Moment> {
    store.get_stat(&format!("bond:mem:{id}")).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub(crate) fn recent_feeling(store: &MemoryStore, id: i64) -> Option<(Feeling, f64)> {
    memories(store, id).first().map(|m| (m.feeling, m.at))
}

fn get(tx: &Transaction, key: &str) -> rusqlite::Result<Option<String>> {
    tx.query_row("SELECT value FROM stats WHERE key=?1", [key], |r| r.get(0)).optional()
}

fn put(tx: &Transaction, key: &str, value: &str) -> rusqlite::Result<()> {
    tx.execute("INSERT OR REPLACE INTO stats(key,value) VALUES (?1,?2)", [key, value])?;
    Ok(())
}

pub(super) fn closer(tx: &Transaction, a: i64, b: i64, gain: f64) -> rusqlite::Result<()> {
    let key = format!("friend:{}:{}", a.min(b), a.max(b));
    let before = get(tx, &key)?.and_then(|v| v.parse::<f64>().ok()).unwrap_or_default();
    put(tx, &key, &format!("{:.3}", (before + gain).clamp(0.0, 100.0)))
}

pub(super) fn save(tx: &Transaction, ids: &[i64], feeling: Feeling, at: f64, line: &str) -> rusqlite::Result<()> {
    for id in ids {
        let key = format!("bond:mem:{id}");
        let mut history: Vec<Moment> = get(tx, &key)?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        history.insert(0, Moment { at, feeling, line: line.into() });
        history.truncate(8);
        put(tx, &key, &serde_json::to_string(&history).map_err(|_| rusqlite::Error::InvalidQuery)?)?;
    }
    Ok(())
}

pub(crate) fn remember(store: &MemoryStore, ids: &[i64], feeling: Feeling, now: f64, line: &str) {
    if store.with_db(|db| {
        let tx = db.transaction()?;
        save(&tx, ids, feeling, now, line)?;
        tx.commit()
    }).is_ok() { notify(); }
}

/// One spontaneous local visit with a small pantry gift per household and day.
/// A pending invitation, a guest code and another profile always take precedence.
fn visit(store: &MemoryStore, host: &Pet, guest: &Pet, now: f64, day: &str) -> Option<String> {
    let food = if guest.trait_value("playful") > 55 { "food:milk" } else { "food:veggies" };
    let item = shop::item(food)?;
    let (a, b) = (&guest.name, &host.name);
    let line = if crate::dialogs::is_en() {
        format!("{a} missed {b} and dropped by with a gift for the pantry! {} {}", item.icon, item.en)
    } else {
        format!("{a} hat {b} vermisst und bringt beim Besuch etwas für die Vorratskammer mit! {} {}", item.icon, item.de)
    };
    let ok = store.with_db(|db| {
        let tx = db.transaction()?;
        if !guest.current(store) || !host.current(store) || get(&tx, "bond:visit")?.as_deref().is_some_and(|s| s >= day)
            || get(&tx, "guest")?.is_some() || get(&tx, "trip")?.is_some() || get(&tx, "quarrel")?.is_some()
            || get(&tx, "visit:until")?.and_then(|s| s.parse::<f64>().ok()).is_some_and(|t| t > now)
        { return Ok(false); }
        put(&tx, "bond:visit", day)?;
        put(&tx, "visit:pet", &guest.id.to_string())?;
        put(&tx, "visit:until", &(now + goals::VISIT_SECS).to_string())?;
        money::add_item(&tx, "shared", food, 1).map_err(|_| rusqlite::Error::InvalidQuery)?;
        closer(&tx, 1, guest.id, 3.0)?;
        save(&tx, &[1], Feeling::Grateful, now, &line)?;
        save(&tx, &[guest.id], Feeling::Proud, now, &line)?;
        tx.execute("INSERT INTO events(ts,pet_id,kind,text) VALUES (?1,?2,'visit',?3)", params![now,guest.id,line])?;
        tx.commit()?;
        Ok(true)
    }).ok()?;
    if !ok { return None; }
    notify();
    Some(line)
}

/// Invite a left-out friend to the game. It costs nothing and grants no repeat rewards.
pub(crate) fn include_friend(store: &MemoryStore, friend: &Pet, now: f64) -> Option<String> {
    if !friend.current(store) || !friend.active || goals::is_away(friend, now) || friend.id == 1 { return None; }
    let (guest, until) = goals::visitor(store, now)?;
    let k = pet(store, 1)?;
    if k.visiting || guest == friend.id || quarrel(store).is_some() { return None; }
    let line = if crate::dialogs::is_en() {
        format!("{} rolls the ball to {}. Everyone gets a turn.", k.name, friend.name)
    } else {
        format!("{} rollt den Ball zu {}. Jetzt sind alle mal dran.", k.name, friend.name)
    };
    let ok = store.with_db(|db| {
        let tx = db.transaction()?;
        if !friend.current(store) || get(&tx, "visit:until")? != Some(until.to_string())
            || tx.execute("DELETE FROM stats WHERE key='bond:left_out' AND value=?1", [format!("{until}|{}", friend.id)])? != 1 {
            return Ok(false);
        }
        closer(&tx, 1, friend.id, 2.0)?;
        closer(&tx, guest, friend.id, 2.0)?;
        save(&tx, &[1, guest, friend.id], Feeling::Playful, now, &line)?;
        tx.execute("INSERT INTO events(ts,pet_id,kind,text) VALUES (?1,?2,'peace',?3)", params![now,friend.id,line])?;
        tx.commit()?;
        Ok(true)
    }).ok()?;
    if !ok { return None; }
    notify();
    Some(line)
}

pub(crate) fn social_tick(store: &MemoryStore, cfg: &Config, now: f64) -> Option<String> {
    let all = crate::game::pets(store);
    let speed = Speed::from_cfg(cfg);
    let ready = |p: &&Pet| p.active && p.stage(speed).0 != Stage::Egg;
    let k = all.iter().filter(ready).find(|p| p.id == 1)?;
    if let Some(mark) = store.get_stat("recap:since") {
        if !k.visiting && store.get_stat("bond:return").as_ref() != Some(&mark) {
            let since = mark.split_once('|')?.0.parse::<f64>().ok()?;
            let long = now - since >= crate::game::sim::RETURN_AFTER_H * 3600.0;
            let line = if long {
                bi("Als du wiederkamst, habe ich dich schon an den Schritten erkannt!", "I knew those footsteps were yours when you came back!")
            } else {
                bi("Nach deiner Pause habe ich dir ganz leise zugewinkt.", "I gave you a little wave after your break.")
            };
            remember(store, &[1], if long { Feeling::Excited } else { Feeling::Love }, now, line);
            store.set_stat("bond:return", &mark);
        }
        return None; // never turn a catch-up into an invitation
    }
    if all.len() < 2 || goals::mode(cfg) == "desktop" || quarrel(store).is_some() || crate::game::visit::guest(store).is_some() {
        return None;
    }
    let day = goals::local_day(now).to_string();
    let mut friends: Vec<_> = all.iter().filter(ready).filter(|p| p.id != 1 && goals::affinity(store, 1, p.id) >= 20.0).collect();
    if friends.is_empty() { return None; }
    if let Some(friend) = friends.iter().find(|p| k.visiting || goals::is_away(p, now)) {
        let (a, b) = if k.visiting { (&friend.name, &k.name) } else { (&k.name, &friend.name) };
        let id = if k.visiting { friend.id } else { 1 };
        if store.get_stat("bond:miss").as_deref().is_none_or(|d| d < day.as_str()) {
            let line = if crate::dialogs::is_en() { format!("{a} misses {b} and saves a spot by the window.") }
                else { format!("{a} vermisst {b} und hält am Fenster einen Platz frei.") };
            store.set_stat("bond:miss", &day);
            remember(store, &[id], Feeling::Lonely, now, &line);
            log_event(store, Some(id), "visit", &line);
            return Some(line);
        }
    }
    if k.visiting { return None; }
    friends.retain(|p| !goals::is_away(p, now));
    if let Some((id, until)) = goals::visitor(store, now) {
        if !crate::game::enabled(cfg, "quarrels") || store.get_stat("bond:jealous").as_deref().is_some_and(|d| d >= day.as_str()) { return None; }
        let friend = friends.into_iter().find(|p| p.id != id)?;
        let line = if crate::dialogs::is_en() { format!("{} feels a little jealous. Invite them to play under My pets.", friend.name) }
            else { format!("{} ist ein bisschen eifersüchtig. Unter „Meine Tiere“ kannst du alle zum Spielen einladen.", friend.name) };
        store.set_stat("bond:jealous", &day);
        store.set_stat("bond:left_out", &format!("{until}|{}", friend.id));
        remember(store, &[friend.id], Feeling::Jealous, now, &line);
        log_event(store, Some(friend.id), "visit", &line);
        return Some(line);
    }
    if friends.is_empty() || !crate::game::enabled(cfg, "social_visits")
        || !(9..20).contains(&chrono::DateTime::from_timestamp(now as i64, 0)?.with_timezone(&chrono::Local).hour())
    { return None; }
    let friend = friends[(now / DAY) as usize % friends.len()];
    if store.get_stat("bond:visit").as_deref().is_some_and(|s| s >= day.as_str()) { return None; }
    visit(store, k, friend, now, &day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{adopt, ensure_kylie, save_pet, test_store};

    fn setup(tag: &str) -> (MemoryStore, Config, f64) {
        let store = test_store(tag);
        let cfg = Config::load(store.path.with_file_name("config.json"));
        cfg.set_bool("game.start_as_egg", false);
        ensure_kylie(&cfg, &store);
        let noon = chrono::Local::now().date_naive().and_hms_opt(12, 0, 0).unwrap()
            .and_local_timezone(chrono::Local).unwrap().timestamp() as f64;
        (store, cfg, noon)
    }

    #[test]
    fn friends_drop_by_once_share_one_gift_and_include_the_third_pet() {
        let (s, cfg, now) = setup("friends_visit");
        for name in ["Mila", "Pip"] {
            let id = adopt(&s, name, "cat_luna", Stage::Adult, Speed::Normal, serde_json::json!({})).unwrap();
            goals::add_affinity(&s, 1, id, 23.0);
        }
        cfg.set_bool("game.social_visits", false);
        assert!(social_tick(&s, &cfg, now).is_none());
        cfg.set_bool("game.social_visits", true);
        let gifts = || money::qty(&s, "shared", "food:veggies");
        let before = gifts();
        let line = social_tick(&s, &cfg, now).unwrap();
        let (id, _) = goals::visitor(&s, now).unwrap();
        assert_eq!(memories(&s, id)[0].line, line);
        assert_eq!(gifts(), before + 1);
        assert_eq!(recent_feeling(&s, 1).unwrap().0, Feeling::Grateful);
        assert!(social_tick(&s, &cfg, now + 60.0).is_some());
        let left = pet(&s, if id == 2 { 3 } else { 2 }).unwrap();
        assert_eq!(recent_feeling(&s, left.id).unwrap().0, Feeling::Jealous);
        assert!(include_friend(&s, &left, now + 61.0).is_some());
        assert!(include_friend(&s, &left, now + 62.0).is_none());
        assert_eq!(goals::affinity(&s, 1, left.id), 25.0);
        assert!(social_tick(&s, &cfg, now + 601.0).is_none());
        assert_eq!(gifts(), before + 1);
        assert!(goals::set_mode(&cfg, &s, "sandbox"));
        assert!(memories(&s, 1).is_empty() && s.get_stat("bond:visit").is_none());
        assert!(visit(&s, &pet(&s, 1).unwrap(), &left, now, "2099-01-01").is_none());
    }

    #[test]
    fn missing_a_friend_and_welcoming_the_player_are_distinct() {
        let (s, cfg, now) = setup("friends_return");
        let id = adopt(&s, "Luna", "cat_luna", Stage::Adult, Speed::Normal, serde_json::json!({})).unwrap();
        goals::add_affinity(&s, 1, id, 35.0);
        let mut f = pet(&s, id).unwrap();
        f.habits["expedition_until"] = serde_json::json!(now + 3600.0);
        save_pet(&s, &f);
        assert!(social_tick(&s, &cfg, now).unwrap().contains("Luna"));
        assert_eq!(recent_feeling(&s, 1).unwrap().0, Feeling::Lonely);
        assert!(goals::visitor(&s, now).is_none());
        s.set_stat("recap:since", &format!("{}|0", now - 36_000.0));
        for _ in 0..2 { assert!(social_tick(&s, &cfg, now + 1.0).is_none()); }
        assert_eq!(memories(&s, 1).len(), 2);
        assert_eq!(recent_feeling(&s, 1).unwrap().0, Feeling::Excited);
    }

    #[test]
    fn play_and_shared_tea_leave_one_memory_per_participant() {
        let (s, cfg, now) = setup("friends_tea");
        let id = adopt(&s, "Luna", "cat_luna", Stage::Adult, Speed::Normal, serde_json::json!({})).unwrap();
        let day = goals::local_day(now);
        assert!(goals::play_together(&s, 1, id, day) > 0.0);
        goals::invite(&s, id, now);
        assert!(goals::share_activity(&s, &cfg, "tea", now + 1.0));
        assert!(!goals::share_activity(&s, &cfg, "tea", now + 2.0));
        for who in [1, id] {
            let history = memories(&s, who);
            assert_eq!(history.len(), 2);
            assert_eq!((history[0].feeling, history[1].feeling), (Feeling::Joy, Feeling::Playful));
            assert!(history.iter().all(|m| m.line.contains("Luna")));
        }
    }

    #[test]
    fn failed_reconciliation_undoes_both_treat_and_affinity() {
        let (s, _cfg, now) = setup("friends_peace");
        let id = adopt(&s, "Luna", "cat_luna", Stage::Adult, Speed::Normal, serde_json::json!({})).unwrap();
        let q = Quarrel { a: 1, b: id, reason: 0, since: now };
        s.set_stat("quarrel", &serde_json::to_string(&q).unwrap());
        let before = money::qty(&s, "shared", "food:kibble");
        s.with_db(|db| db.execute_batch("CREATE TRIGGER reject_peace BEFORE INSERT ON events
             WHEN NEW.kind='peace' BEGIN SELECT RAISE(FAIL,'test rollback'); END;")).unwrap();
        assert!(make_peace(&s, "treat", now).is_none());
        assert_eq!(quarrel(&s), Some(q));
        assert_eq!(goals::affinity(&s, 1, id), 0.0);
        assert_eq!(money::qty(&s, "shared", "food:kibble"), before);
        assert!(memories(&s, 1).is_empty());
        s.with_db(|db| db.execute_batch("DROP TRIGGER reject_peace")).unwrap();
        assert!(make_peace(&s, "treat", now).is_some());
        assert_eq!(recent_feeling(&s, id).unwrap().0, Feeling::Relieved);
        assert_eq!(money::qty(&s, "shared", "food:kibble"), before - 1);
    }
}
