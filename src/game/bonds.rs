//! Personality that grows from what you do together, and small quarrels that always end well.
//! The sliders in `traits` stay the player's; what a pet learned is a separate, capped drift.

use super::{goals, log_event, money, pet, shop, Pet, Speed, Stage};
use crate::config::Config;
use crate::dialogs::bi;
use crate::memory_store::MemoryStore;
use chrono::{NaiveDate, Timelike};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

mod moments;
pub(crate) use moments::{include_friend, memories, recent_feeling, revision, social_tick, Moment};
pub(super) use moments::remember;

pub const MAX_DRIFT: i64 = 30;
const PER_DAY: i64 = 2;
const DAY: f64 = 86_400.0;

/// One step of learning: at most two per trait and day, never more than ±30 in total.
pub fn learn(store: &MemoryStore, pet_id: i64, key: &str, delta: i64, day: NaiveDate) -> bool {
    if !super::TRAITS.iter().any(|t| t.0 == key) {
        return false;
    }
    let (count, drift) = (format!("learned:{pet_id}:{key}"), format!("drift:{pet_id}:{key}"));
    store
        .with_db(|db| {
            let tx = db.transaction()?;
            let get = |k: &str| tx.query_row("SELECT value FROM stats WHERE key=?1", [k], |r| r.get::<_, String>(0)).optional();
            let day = day.to_string();
            let used = get(&count)?.and_then(|v| v.strip_prefix(&format!("{day}|")).and_then(|n| n.parse::<i64>().ok())).unwrap_or(0);
            let old = get(&drift)?.and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
            let new = (old + delta.signum()).clamp(-MAX_DRIFT, MAX_DRIFT);
            if used >= PER_DAY {
                return Ok(false);
            }
            // The day counts even at the limit: `lazy_day` reads from it whether there was any play.
            for (k, v) in [(&count, format!("{day}|{}", used + 1)), (&drift, new.to_string())] {
                tx.execute("INSERT INTO stats(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![k, v])?;
            }
            tx.commit()?;
            Ok(new != old)
        })
        .unwrap_or(false)
}

/// What a friendship event teaches Kylie.
pub fn learn_from(store: &MemoryStore, kind: &str, day: NaiveDate) {
    let key = match kind {
        "yarn" | "play" => "playful",
        "curious" | "season_prop" => "curious",
        "chat" => "cuddly",
        _ => return,
    };
    learn(store, 1, key, 1, day);
}

/// The strongest side of a pet in a word, for its card and for Kylie's voice in the chat.
pub fn character(p: &Pet) -> Option<&'static str> {
    let (i, v) = super::TRAITS.iter().enumerate().map(|(i, t)| (i, p.trait_value(t.0))).max_by_key(|&(i, v)| (v, std::cmp::Reverse(i)))?;
    (v >= 60).then(|| bi(super::TRAITS[i].1, super::TRAITS[i].2))
}

/// What Kylie's own voice should know about her day, for the local model.
pub fn chat_line(store: &MemoryStore) -> String {
    let Some(k) = pet(store, 1) else { return String::new() };
    let mut out = String::new();
    if let Some(c) = character(&k) {
        out += &format!(" {} {c}.", bi("Dein Wesen: besonders", "Your nature: especially"));
    }
    if k.visiting {
        out += bi(" Du bist gerade bei einer Freundin zu Besuch und schreibst von dort.", " You are visiting a friend right now and write from there.");
    }
    if let Some(g) = super::visit::guest(store) {
        out += &format!(" {} {}.", bi("Bei dir zu Besuch ist gerade", "Your guest right now is"), g.name);
    }
    if let Some(q) = quarrel(store).filter(|q| q.a == 1 || q.b == 1) {
        out += &format!(" {} {}", bi("Du schmollst ein bisschen:", "You are sulking a little:"), reason_line(store, &q));
    } else if let Some(m) = memories(store, 1).first() {
        out += &format!(" {} «{}»", bi("Deine letzte gemeinsame Erinnerung", "Your latest shared memory"), m.line);
    }
    out
}

// ---------- quarrels ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Quarrel {
    pub a: i64,
    pub b: i64,
    pub reason: usize,
    pub since: f64,
}

const REASONS: [(&str, &str); 4] = [
    ("{a} hat {b} den letzten Bissen weggeschnappt.", "{a} snatched the last bite from {b}."),
    ("{a} liegt auf dem Lieblingskissen von {b} – und bleibt da.", "{a} is lying on {b}’s favourite cushion – and won’t move."),
    ("{a} hat das Wollknäuel von {b} komplett abgewickelt.", "{a} unrolled {b}’s whole ball of yarn."),
    ("{a} und {b} wollten beide den einen Platz am Fenster.", "{a} and {b} both wanted the one spot by the window."),
];

/// (id, button, result). The player helps; without help they make up on their own after a day.
pub const PEACE: [(&str, &str, &str, &str, &str, f64); 3] = [
    ("treat", "🍪 Etwas zum Teilen geben", "🍪 Give them something to share", "{a} schiebt {b} die größere Hälfte hin.", "{a} pushes the bigger half over to {b}.", 14.0),
    ("play", "🧶 Zusammen spielen lassen", "🧶 Let them play together", "Nach drei Runden weiß keiner mehr, worum es ging.", "Three rounds later nobody remembers what it was about.", 12.0),
    ("talk", "💬 Beiden zuhören", "💬 Listen to both", "{a} brummelt eine Entschuldigung. {b} rückt ein Stück näher.", "{a} mumbles an apology. {b} scoots a little closer.", 10.0),
];
const ALONE: (&str, &str, f64) = ("{a} und {b} liegen plötzlich wieder Rücken an Rücken.", "{a} and {b} are suddenly back to back again.", 6.0);
const HURT: f64 = 6.0;

pub fn quarrel(store: &MemoryStore) -> Option<Quarrel> {
    serde_json::from_str(&store.get_stat("quarrel")?).ok()
}

pub fn between(q: &Quarrel, a: i64, b: i64) -> bool {
    (q.a, q.b) == (a, b) || (q.a, q.b) == (b, a)
}

fn names(store: &MemoryStore, q: &Quarrel, text: &str) -> Option<String> {
    Some(text.replace("{a}", &pet(store, q.a)?.name).replace("{b}", &pet(store, q.b)?.name))
}

pub fn reason_line(store: &MemoryStore, q: &Quarrel) -> String {
    let (de, en) = REASONS[q.reason % REASONS.len()];
    names(store, q, bi(de, en)).unwrap_or_default()
}

/// Ends exactly this quarrel once; whoever deletes the row gives the friendship points.
fn end(store: &MemoryStore, q: &Quarrel, gain: f64, line: &str, now: f64, share: bool) -> Option<String> {
    let raw = store.get_stat("quarrel")?;
    if serde_json::from_str::<Quarrel>(&raw).ok().as_ref() != Some(q) {
        return None;
    }
    let line = format!("💛 {}", names(store, q, line)?);
    let next = now + (4 + (now / DAY) as i64 % 4) as f64 * DAY;
    let ended = store.with_db(|db| {
        let tx = db.transaction()?;
        if tx.execute("DELETE FROM stats WHERE key='quarrel' AND value=?1", [&raw])? != 1 {
            return Ok(false);
        }
        if share {
            let mut shared = false;
            for food in shop::CATALOG.iter().filter(|i| i.kind == shop::Kind::Food) {
                if tx.execute("UPDATE inventory SET qty=qty-1 WHERE owner='shared' AND item=?1 AND qty>0", [food.id])? == 1 {
                    shared = true;
                    break;
                }
            }
            if !shared { return Ok(false); }
        }
        tx.execute("INSERT OR REPLACE INTO stats(key,value) VALUES ('quarrel:next',?1)", [next.to_string()])?;
        moments::closer(&tx, q.a, q.b, gain)?;
        moments::save(&tx, &[q.a, q.b], moments::Feeling::Relieved, now, &line)?;
        tx.execute("INSERT INTO events(ts,pet_id,kind,text) VALUES (?1,?2,'peace',?3)", params![now, q.a, line])?;
        tx.commit()?;
        Ok(true)
    }).ok()?;
    if !ended { return None; }
    moments::notify();
    Some(line)
}

/// The player helps. `None`: no quarrel any more, or nothing in the pantry to share.
pub fn make_peace(store: &MemoryStore, how: &str, now: f64) -> Option<String> {
    let q = quarrel(store)?;
    let way = PEACE.iter().find(|p| p.0 == how)?;
    end(store, &q, way.5, bi(way.3, way.4), now, how == "treat")
}

/// Every few days, by day only, the two who know each other least get cross about a trifle.
pub fn tick(store: &MemoryStore, cfg: &Config, all: &[Pet], now: f64) -> Vec<String> {
    let at_home = |id: i64| all.iter().any(|p| p.id == id && p.active && !goals::is_away(p, now));
    if let Some(q) = quarrel(store) {
        // Also when switched off, a clock was set back or one of them left: nobody stays cross.
        let over = !super::enabled(cfg, "quarrels") || !(0.0..DAY).contains(&(now - q.since)) || !at_home(q.a) || !at_home(q.b);
        return if over { end(store, &q, ALONE.2, bi(ALONE.0, ALONE.1), now, false).into_iter().collect() } else { Vec::new() };
    }
    if !super::enabled(cfg, "quarrels") {
        return Vec::new();
    }
    let next = store.get_stat("quarrel:next").and_then(|v| v.parse::<f64>().ok()).filter(|n| *n - now < 9.0 * DAY);
    let Some(next) = next else {
        store.set_stat("quarrel:next", &(now + 2.0 * DAY).to_string());
        return Vec::new();
    };
    let hour = chrono::DateTime::from_timestamp(now as i64, 0).map_or(0, |t| t.with_timezone(&chrono::Local).hour());
    if now < next || !(9..20).contains(&hour) {
        return Vec::new();
    }
    let speed = Speed::from_cfg(cfg);
    let home: Vec<&Pet> = all.iter().filter(|p| p.active && !goals::is_away(p, now) && p.stage(speed).0 > Stage::Baby).collect();
    let pair = home
        .iter()
        .enumerate()
        .flat_map(|(i, a)| home[i + 1..].iter().map(move |b| (*a, *b)))
        .min_by(|x, y| goals::affinity(store, x.0.id, x.1.id).total_cmp(&goals::affinity(store, y.0.id, y.1.id)));
    let Some((a, b)) = pair else { return Vec::new() };
    let reason = if a.hunger.min(b.hunger) < 45.0 { 0 } else { 1 + (now / DAY) as usize % (REASONS.len() - 1) };
    let q = Quarrel { a: a.id, b: b.id, reason, since: now };
    store.set_stat("quarrel", &serde_json::to_string(&q).unwrap_or_default());
    goals::add_affinity(store, a.id, b.id, -HURT);
    let line = format!("💢 {}", reason_line(store, &q));
    remember(store, &[a.id, b.id], moments::Feeling::Sulking, now, &line);
    log_event(store, Some(a.id), "quarrel", &line);
    vec![format!("{line} {}", bi("In Kylies Welt ▸ Tiere kannst du vermitteln.", "You can help in Kylie’s world ▸ Pets."))]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{adopt, ensure_kylie, pets, test_store};

    #[test]
    fn learning_is_slow_capped_and_leaves_the_sliders_alone() {
        let store = test_store("learn");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        let day = |n: u64| NaiveDate::from_ymd_opt(2027, 1, 1).unwrap() + chrono::Days::new(n);
        assert!(learn(&store, 1, "playful", 1, day(0)) && learn(&store, 1, "playful", 1, day(0)));
        assert!(!learn(&store, 1, "playful", 1, day(0)), "two steps a day are enough");
        let stale = pet(&store, 1).unwrap();
        for n in 1..40 {
            learn(&store, 1, "playful", 5, day(n));
            learn(&store, 1, "playful", 5, day(n));
        }
        crate::game::save_pet(&store, &stale); // an old snapshot cannot undo it
        let k = pet(&store, 1).unwrap();
        assert_eq!((k.trait_set("playful"), k.drift("playful"), k.trait_value("playful")), (50, MAX_DRIFT, 80));
        assert_eq!(k.drift("lazy"), 0);
        assert_eq!(character(&k), Some(bi("Verspielt", "Playful")));
        assert!(!learn(&store, 1, "evil", 1, day(50)));
        for key in ["playful", "curious", "cuddly", "lazy", "brave", "thrifty"] {
            assert!(crate::game::TRAITS.iter().any(|t| t.0 == key), "{key} is taught somewhere");
        }
        // As playful as can be and still playing every day: that never makes her lazier.
        let noon = |n: u64| day(n).and_hms_opt(12, 0, 0).unwrap().and_local_timezone(chrono::Local).unwrap().timestamp() as f64;
        goals::lazy_day(&store, noon(60));
        assert!(!learn(&store, 1, "playful", 1, day(60)));
        goals::lazy_day(&store, noon(61));
        assert_eq!(pet(&store, 1).unwrap().drift("lazy"), -1);
        goals::lazy_day(&store, noon(62));
        assert_eq!(pet(&store, 1).unwrap().drift("lazy"), 0, "a day without play");
    }

    #[test]
    fn quarrels_are_rare_do_not_heal_silently_and_always_end() {
        let store = test_store("quarrel");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        let luna = adopt(&store, "Luna", "cat_luna", Stage::Adult, Speed::Normal, serde_json::json!({})).unwrap();
        let noon = chrono::Local::now().date_naive().and_hms_opt(12, 0, 0).unwrap().and_local_timezone(chrono::Local).unwrap().timestamp() as f64;
        goals::add_affinity(&store, 1, luna, 50.0);
        assert!(tick(&store, &cfg, &pets(&store), noon).is_empty(), "never on the first day");
        assert!(tick(&store, &cfg, &pets(&store), noon + DAY).is_empty());
        let t = noon + 2.0 * DAY + 60.0;
        assert_eq!(tick(&store, &cfg, &pets(&store), t).len(), 1);
        assert!((goals::affinity(&store, 1, luna) - 44.0).abs() < 0.01);
        let q = quarrel(&store).unwrap();
        assert!(between(&q, luna, 1) && !reason_line(&store, &q).contains('{'));
        // Living together does not quietly repair it.
        goals::grow_friendships(&store, &pets(&store), t + 1.0);
        goals::grow_friendships(&store, &pets(&store), t + 100.0);
        assert!((goals::affinity(&store, 1, luna) - 44.0).abs() < 0.01);
        // Sharing takes exactly one portion, peace is made once.
        let kibble = money::qty(&store, "shared", "food:kibble");
        assert!(make_peace(&store, "treat", t + 200.0).is_some() && make_peace(&store, "treat", t + 200.0).is_none());
        assert_eq!(money::qty(&store, "shared", "food:kibble"), kibble - 1);
        assert!((goals::affinity(&store, 1, luna) - 58.0).abs() < 0.01, "closer than before");
        assert!(tick(&store, &cfg, &pets(&store), t + 3.0 * DAY).is_empty(), "some quiet days follow");
        // Nobody helps, and one of them retires meanwhile: it still ends.
        store.set_stat("quarrel:next", &(t + 9.0 * DAY).to_string());
        assert_eq!(tick(&store, &cfg, &pets(&store), t + 9.0 * DAY).len(), 1);
        let mut l = pet(&store, luna).unwrap();
        l.active = false;
        crate::game::save_pet(&store, &l);
        assert!(!tick(&store, &cfg, &pets(&store), t + 9.0 * DAY + 60.0).is_empty() && quarrel(&store).is_none());
    }
}
