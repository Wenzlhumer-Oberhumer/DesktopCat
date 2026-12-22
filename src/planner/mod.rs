//! Real life next to the game: events, reminders, tasks, birthdays, time capsules, vocabulary
//! and focus times. Always in the main database: they belong to the player, not to a save game.

pub mod ics;

use crate::config::Config;
use crate::dialogs::bi;
use crate::memory_store::MemoryStore;
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Weekday};
use rusqlite::params;

const DAY: i64 = 86_400;
/// How far ahead subscribed calendars are kept.
const AHEAD: i64 = 120 * DAY;
const MAX_FILE: u64 = 5 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind { Event, Reminder, Task, Birthday, Capsule }

impl Kind {
    fn id(self) -> &'static str {
        match self { Kind::Event => "event", Kind::Reminder => "reminder", Kind::Task => "task", Kind::Birthday => "birthday", Kind::Capsule => "capsule" }
    }
    fn from_id(s: &str) -> Kind {
        [Kind::Reminder, Kind::Task, Kind::Birthday, Kind::Capsule].into_iter().find(|k| k.id() == s).unwrap_or(Kind::Event)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: i64,
    pub kind: Kind,
    /// "own", "file" or "link".
    pub source: String,
    pub title: String,
    pub note: String,
    /// Start as a timestamp; 0 = no date.
    pub at: i64,
    pub until: i64,
    pub all_day: bool,
    /// "", "day", "week", "month" or "year".
    pub repeat: String,
    pub done: bool,
    /// Start of the last occurrence Kylie has already mentioned.
    pub told: i64,
}

impl Item {
    pub fn new(kind: Kind, title: &str, at: i64) -> Self {
        Item { id: 0, kind, source: "own".into(), title: title.trim().chars().take(200).collect(), note: String::new(), at, until: at, all_day: false, repeat: String::new(), done: false, told: 0 }
    }
}

pub fn midnight(d: NaiveDate) -> i64 {
    ics::local_ts(d.and_time(NaiveTime::MIN))
}

pub fn local(ts: i64) -> DateTime<Local> {
    Local.timestamp_opt(ts, 0).earliest().unwrap_or_else(Local::now)
}

pub fn save(store: &MemoryStore, i: &Item) -> bool {
    if i.title.is_empty() {
        return false;
    }
    store.with_main_db(|db| db.execute(
        "INSERT INTO plan(kind, source, title, note, at, until, all_day, repeat) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
        params![i.kind.id(), i.source, i.title, i.note, i.at, i.until, i.all_day, i.repeat],
    )).is_ok()
}

pub fn all(store: &MemoryStore) -> Vec<Item> {
    store.with_main_db(|db| {
        let mut q = db.prepare("SELECT id, kind, source, title, note, at, until, all_day, repeat, done, told FROM plan ORDER BY at, id")?;
        let rows = q.query_map([], |r| Ok(Item {
            id: r.get(0)?, kind: Kind::from_id(&r.get::<_, String>(1)?), source: r.get(2)?, title: r.get(3)?, note: r.get(4)?,
            at: r.get(5)?, until: r.get(6)?, all_day: r.get(7)?, repeat: r.get(8)?, done: r.get(9)?, told: r.get(10)?,
        }))?;
        rows.collect()
    }).unwrap_or_default()
}

pub fn delete(store: &MemoryStore, id: i64) {
    let _ = store.with_main_db(|db| db.execute("DELETE FROM plan WHERE id=?1", [id]));
}

/// True only for the call that really finished the task, so it is celebrated once.
pub fn set_done(store: &MemoryStore, id: i64, done: bool) -> bool {
    store.with_main_db(|db| db.execute("UPDATE plan SET done=?2 WHERE id=?1 AND done<>?2", params![id, done])).unwrap_or(0) == 1
}

pub fn set_told(store: &MemoryStore, id: i64, at: i64) {
    let _ = store.with_main_db(|db| {
        db.execute("UPDATE plan SET told=?2 WHERE id=?1", [id, at])?;
        // A single reminder has done its job.
        db.execute("DELETE FROM plan WHERE id=?1 AND kind='reminder' AND repeat=''", [id])
    });
}

/// Swaps everything from one calendar in one step. Reminders already given are not repeated.
fn replace(store: &MemoryStore, source: &str, events: &[ics::Event]) -> bool {
    store.with_main_db(|db| {
        let tx = db.transaction()?;
        let told: Vec<(String, i64)> = {
            let mut q = tx.prepare("SELECT title, told FROM plan WHERE source=?1 AND told>0")?;
            let rows = q.query_map([source], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect::<Result<_, _>>()?
        };
        tx.execute("DELETE FROM plan WHERE source=?1", [source])?;
        for e in events {
            let known = told.iter().any(|(t, at)| *at == e.at && *t == e.title);
            tx.execute("INSERT INTO plan(kind, source, title, at, until, all_day, told) VALUES ('event',?1,?2,?3,?4,?5,?6)",
                params![source, e.title, e.at, e.until, e.all_day, if known { e.at } else { 0 }])?;
        }
        tx.commit()
    }).is_ok()
}

pub fn disconnect(store: &MemoryStore, cfg: &Config, source: &str) {
    if source == "link" {
        cfg.set_str("calendar.url", "");
        cfg.save();
    }
    replace(store, source, &[]);
}

/// The next occurrence that has not ended at `now`.
fn next_from(i: &Item, now: i64) -> Item {
    let mut out = i.clone();
    if i.repeat.is_empty() || i.at == 0 {
        return out;
    }
    let start = local(i.at).naive_local();
    let len = i.until - i.at;
    // Counting from the original date keeps the 31st and 29 February from drifting.
    let nth = |n: i64| -> Option<i64> {
        let d = start.date();
        let day = match i.repeat.as_str() {
            "day" => d + Duration::days(n),
            "week" => d + Duration::weeks(n),
            "month" => d.checked_add_months(chrono::Months::new(n as u32))?,
            _ => d.checked_add_months(chrono::Months::new(12 * n as u32))?,
        };
        Some(ics::local_ts(day.and_time(start.time())))
    };
    let step = match i.repeat.as_str() { "day" => 1, "week" => 7, "month" => 31, _ => 366 };
    let mut n = ((now - len - i.at) / DAY / step - 1).max(0);
    while let Some(at) = nth(n) {
        if at + len.max(1) > now || n > 1_000_000 {
            (out.at, out.until) = (at, at + len);
            break;
        }
        n += 1;
    }
    out
}

/// Everything with its current occurrence: what Kylie and the "Our day" page work with.
/// A repeating reminder stays on the missed occurrence until it was mentioned.
pub fn current(store: &MemoryStore, now: i64) -> Vec<Item> {
    let mut out: Vec<Item> = all(store).into_iter().map(|i| {
        let next = next_from(&i, now);
        if i.kind == Kind::Reminder && !i.repeat.is_empty() {
            // Look back one day, so a reminder that was due while hidden is not skipped.
            let late = next_from(&i, now - DAY);
            if late.at <= now && late.at > i.told { return late }
        }
        next
    }).collect();
    out.sort_by_key(|i| (i.at, i.id));
    out
}

/// Events and birthdays touching the local day `d`, repeats included.
pub fn on_day(items: &[Item], d: NaiveDate) -> Vec<Item> {
    let (from, to) = (midnight(d), midnight(d + Duration::days(1)));
    let mut out: Vec<Item> = items.iter().filter(|i| matches!(i.kind, Kind::Event | Kind::Birthday | Kind::Reminder) && i.at > 0)
        .map(|i| if i.at < from { next_from(i, from) } else { i.clone() })
        .filter(|i| i.at < to && i.until.max(i.at + 1) > from).collect();
    out.sort_by_key(|i| (!i.all_day, i.at));
    out
}

pub fn clock(ts: i64) -> String {
    local(ts).format("%H:%M").to_string()
}

/// "heute 14:00", "morgen", "Fr 24.12. 18:00".
pub fn when_text(i: &Item, today: NaiveDate) -> String {
    let t = local(i.at);
    let day = match (t.date_naive() - today).num_days() {
        0 => bi("heute", "today").to_string(),
        1 => bi("morgen", "tomorrow").to_string(),
        n => {
            let names = if crate::dialogs::is_en() { ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] } else { ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"] };
            let date = t.format(if crate::dialogs::is_en() { "%d %b" } else { "%d.%m." });
            let year = if n.abs() > 300 { t.format(" %Y").to_string() } else { String::new() };
            format!("{} {date}{year}", names[t.weekday().num_days_from_monday() as usize])
        }
    };
    if i.all_day { day } else { format!("{day} {}", clock(i.at)) }
}

// ---------------------------------------------------------------- calendars

/// Reads a calendar file or link into the plan. The error is a text for the player and never
/// contains the link: a private address is as good as a password.
pub fn import(store: &MemoryStore, source: &str, bytes: &[u8], now: i64) -> Result<usize, &'static str> {
    let events = ics::parse(bytes, now - DAY, now + AHEAD).ok_or(bi("Das ist keine Kalender-Datei (.ics).", "This is not a calendar file (.ics)."))?;
    if !replace(store, source, &events) {
        return Err(bi("Der Kalender konnte nicht gespeichert werden.", "The calendar could not be saved."));
    }
    Ok(events.len())
}

pub fn import_file(store: &MemoryStore, path: &std::path::Path, now: i64) -> Result<usize, &'static str> {
    let unreadable = bi("Die Datei lässt sich nicht lesen.", "The file cannot be read.");
    let size = std::fs::metadata(path).map_err(|_| unreadable)?.len();
    if size > MAX_FILE {
        return Err(bi("Die Datei ist zu groß (höchstens 5 MB).", "The file is too large (5 MB at most)."));
    }
    import(store, "file", &std::fs::read(path).map_err(|_| unreadable)?, now)
}

/// Only encrypted addresses; `webcal://` is what calendar apps copy.
pub fn clean_url(url: &str) -> Option<String> {
    let url = url.trim();
    let url = url.strip_prefix("webcal://").map_or_else(|| url.to_string(), |r| format!("https://{r}"));
    (url.starts_with("https://") && url.len() > 12 && !url.contains(char::is_whitespace)).then_some(url)
}

pub fn refresh_link(store: &MemoryStore, url: &str, now: i64) -> Result<usize, &'static str> {
    use std::io::Read;
    let offline = bi("Der Kalender ist gerade nicht erreichbar.", "The calendar cannot be reached right now.");
    let url = clean_url(url).ok_or(bi("Der Link muss mit https:// beginnen.", "The link must start with https://."))?;
    let agent = ureq::AgentBuilder::new().https_only(true).timeout(std::time::Duration::from_secs(20)).build();
    let mut body = Vec::new();
    agent.get(&url).call().map_err(|_| offline)?.into_reader().take(MAX_FILE + 1).read_to_end(&mut body).map_err(|_| offline)?;
    if body.len() as u64 > MAX_FILE {
        return Err(bi("Der Kalender ist zu groß (höchstens 5 MB).", "The calendar is too large (5 MB at most)."));
    }
    import(store, "link", &body, now)
}

// ---------------------------------------------------------------- plain language

fn word(w: &str) -> String {
    w.trim_matches(|c: char| ",.!?;:".contains(c)).to_lowercase()
}

fn month(w: &str) -> Option<u32> {
    const M: [&[&str]; 12] = [&["januar", "jänner", "january", "jan"], &["februar", "february", "feb"], &["märz", "march", "mar"], &["april", "apr"], &["mai", "may"], &["juni", "june", "jun"], &["juli", "july", "jul"], &["august", "aug"], &["september", "sep", "sept"], &["oktober", "october", "okt", "oct"], &["november", "nov"], &["dezember", "december", "dez", "dec"]];
    M.iter().position(|names| names.contains(&w)).map(|i| i as u32 + 1)
}

/// The next time this day and month come round (today counts).
fn upcoming(today: NaiveDate, m: u32, d: u32) -> Option<NaiveDate> {
    (0..9).filter_map(|y| NaiveDate::from_ymd_opt(today.year() + y, m, d)).find(|x| *x >= today)
}

fn date_at(w: &[&str], i: usize, today: NaiveDate) -> Option<(NaiveDate, usize)> {
    let a = word(w[i]);
    let in_days = |n| Some((today + Duration::days(n), 1));
    match a.as_str() {
        "heute" | "today" => return in_days(0),
        "morgen" | "tomorrow" => return in_days(1),
        "übermorgen" => return in_days(2),
        _ => {}
    }
    const D: [&[&str]; 7] = [&["montag", "monday"], &["dienstag", "tuesday"], &["mittwoch", "wednesday"], &["donnerstag", "thursday"], &["freitag", "friday"], &["samstag", "sonnabend", "saturday"], &["sonntag", "sunday"]];
    if let Some(n) = D.iter().position(|d| d.contains(&a.as_str())) {
        // "Freitag" on a Friday means next week.
        let ahead = (n as i64 - today.weekday().num_days_from_monday() as i64 + 6).rem_euclid(7) + 1;
        return in_days(ahead);
    }
    // "24.12.", "24.12.2026" or "am 24.12"; a bare "2.5" is just a number.
    let on = i > 0 && ["am", "on", "bis", "ab"].contains(&word(w[i - 1]).as_str());
    let n: Vec<&str> = w[i].trim_end_matches([',', '!', '?']).split('.').collect();
    if (n.len() >= 3 || on && n.len() == 2) && n.iter().take(2).all(|p| !p.is_empty() && p.len() <= 2) {
        if let (Ok(d), Ok(m)) = (n[0].parse(), n[1].parse()) {
            return match n.get(2).filter(|y| !y.is_empty()) {
                Some(y) => {
                    let y: i32 = y.parse().ok()?;
                    let y = if (0..100).contains(&y) { 2000 + y } else { y };
                    NaiveDate::from_ymd_opt(y, m, d).filter(|_| (1900..2200).contains(&y))
                }
                None => upcoming(today, m, d),
            }.map(|d| (d, 1));
        }
    }
    // "24. Dezember", "December 24"
    let b = w.get(i + 1).map(|b| word(b))?;
    let day = |s: &str| s.trim_end_matches(['t', 'h', 's', 'n', 'd', 'r']).parse::<u32>().ok();
    let (d, m) = month(&b).and_then(|m| Some((day(&a)?, m))).or_else(|| Some((day(&b)?, month(&a)?)))?;
    let year = w.get(i + 2).and_then(|y| word(y).parse::<i32>().ok()).filter(|y| (1900..2200).contains(y));
    match year {
        Some(y) => NaiveDate::from_ymd_opt(y, m, d).map(|d| (d, 3)),
        None => upcoming(today, m, d).map(|d| (d, 2)),
    }
}

fn time_at(w: &[&str], i: usize) -> Option<(NaiveTime, usize)> {
    let a = word(w[i]);
    let next = w.get(i + 1).map(|b| word(b)).unwrap_or_default();
    let at = |h: u32, m: u32, n: usize| NaiveTime::from_hms_opt(h, m, 0).map(|t| (t, n));
    let (h, m) = a.split_once(':').map_or((a.as_str(), None), |(h, m)| (h, Some(m)));
    let digits = h.len() - h.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if digits == 0 || digits > 2 {
        return None;
    }
    let (hour, tail) = (h[..digits].parse::<u32>().ok()?, &h[digits..]);
    let half = |suffix: &str| match suffix { "am" => Some(hour % 12), "pm" => Some(hour % 12 + 12), _ => None };
    if let Some(m) = m {
        let cut = m.len() - m.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let min = m[..cut].parse().ok()?;
        if let Some(h) = half(&m[cut..]) { return at(h, min, 1) }
        if !m[cut..].is_empty() { return None }
        if let Some(h) = half(&next) { return at(h, min, 2) }
        return at(hour, min, if next == "uhr" { 2 } else { 1 });
    }
    if let Some(h) = half(tail) { return at(h, 0, 1) }
    if tail == "uhr" || tail == "h" { return at(hour, 0, 1) }
    if !tail.is_empty() { return None }
    if let Some(h) = half(&next) { return at(h, 0, 2) }
    if next == "uhr" {
        // "15 Uhr 30"
        let min = w.get(i + 2).and_then(|m| word(m).parse::<u32>().ok()).filter(|m| *m < 60);
        return at(hour, min.unwrap_or(0), if min.is_some() { 3 } else { 2 });
    }
    // A bare number only counts as a time right after "um" / "at".
    (i > 0 && ["um", "at"].contains(&word(w[i - 1]).as_str())).then(|| at(hour, 0, 1)).flatten()
}

/// Takes date and time out of a sentence: "Morgen um 15 Uhr Zahnarzt" → ("Zahnarzt", start, all day).
pub fn read_when(text: &str, now: NaiveDateTime) -> (String, Option<(i64, bool)>) {
    let w: Vec<&str> = text.split_whitespace().collect();
    let (mut date, mut time) = (None, None);
    let mut keep = vec![true; w.len()];
    let mut i = 0;
    while i < w.len() {
        let n = if let Some((d, n)) = date_at(&w, i, now.date()).filter(|_| date.is_none()) {
            date = Some(d);
            n
        } else if let Some((t, n)) = time_at(&w, i).filter(|_| time.is_none()) {
            time = Some(t);
            n
        } else {
            i += 1;
            continue;
        };
        keep[i..i + n].fill(false);
        // "am", "um" and the like belong to the date, not to the title.
        if i > 0 && ["am", "um", "at", "on", "ab", "nächsten", "next", "kommenden"].contains(&word(w[i - 1]).as_str()) {
            keep[i - 1] = false;
        }
        i += n;
    }
    let title = w.iter().zip(&keep).filter(|(_, k)| **k).map(|(w, _)| *w).collect::<Vec<_>>().join(" ");
    let title = title.trim_matches([' ', ',', ':', '.', '!', '-']).to_string();
    let start = match (date, time) {
        (Some(d), Some(t)) => Some((ics::local_ts(d.and_time(t)), false)),
        (Some(d), None) => Some((midnight(d), true)),
        (None, Some(t)) => {
            let today = now.date().and_time(t);
            Some((ics::local_ts(if today > now { today } else { today + Duration::days(1) }), false))
        }
        _ => None,
    };
    (title, start)
}

/// Makes an item from one typed line; events without an end last an hour.
pub fn read_item(kind: Kind, text: &str, now: NaiveDateTime) -> Item {
    let (title, start) = read_when(text, now);
    let mut i = Item::new(kind, &title, start.map_or(0, |s| s.0));
    i.all_day = start.is_some_and(|s| s.1);
    i.until = match kind {
        _ if i.at == 0 => 0,
        Kind::Event | Kind::Birthday if i.all_day => midnight(local(i.at).date_naive() + Duration::days(1)),
        Kind::Event => i.at + 3600,
        _ => i.at,
    };
    if kind == Kind::Birthday { i.repeat = "year".into(); }
    i
}

/// Today in a few lines, for the morning greeting and "Was steht heute an?".
pub fn overview(items: &[Item], now: DateTime<Local>) -> String {
    let today = now.date_naive();
    let mut out: Vec<String> = on_day(items, today).iter().filter(|i| i.until.max(i.at + 1) > now.timestamp()).map(|i| {
        let icon = match i.kind { Kind::Birthday => "🎂", Kind::Reminder => "⏰", _ => "📅" };
        if i.all_day { format!("{icon} {}", i.title) } else { format!("{icon} {} {}", clock(i.at), i.title) }
    }).collect();
    let end = midnight(today + Duration::days(1));
    out.extend(items.iter().filter(|i| i.kind == Kind::Task && !i.done && i.at > 0 && i.at < end).map(|i| format!("☑ {}", i.title)));
    let more = out.len().saturating_sub(5);
    out.truncate(5);
    if more > 0 { out.push(format!("… +{more}")); }
    out.join("\n")
}

/// Calendar and task requests that work without the AI. `None` = ordinary chat.
pub fn command(store: &MemoryStore, msg: &str, now: DateTime<Local>) -> Option<String> {
    let low = msg.trim().to_lowercase();
    let ask = ["was steht heute an", "was steht an", "was habe ich heute vor", "mein tag heute", "what's on today", "what is on today", "what's my day", "my plan today"];
    if ask.iter().any(|a| low.starts_with(a)) {
        let day = overview(&current(store, now.timestamp()), now);
        return Some(if day.is_empty() {
            bi("Heute steht nichts mehr an. Zeit zum Kuscheln! 🐾", "Nothing left for today. Time to cuddle! 🐾").into()
        } else {
            format!("{}\n{day}", bi("Das steht heute an:", "This is on today:"))
        });
    }
    let after = |starts: &[&str]| starts.iter().find(|s| low.starts_with(*s)).map(|s| msg.trim().chars().skip(s.chars().count()).collect::<String>());
    let (kind, rest) = if let Some(r) = after(&["aufgabe:", "neue aufgabe", "todo:", "to-do:", "task:", "new task"]) {
        (Kind::Task, r)
    } else if let Some(r) = after(&["termin:", "neuer termin", "event:", "new event", "add event"]) {
        (Kind::Event, r)
    } else if low.starts_with("trag ") && low.trim_end_matches(['.', '!']).ends_with(" ein") {
        let r: String = msg.trim().chars().skip(5).collect();
        (Kind::Event, r.trim_end_matches(['.', '!']).trim_end().rsplit_once(' ').map(|x| x.0.to_string())?)
    } else {
        return None;
    };
    let i = read_item(kind, &rest, now.naive_local());
    if kind == Kind::Event && i.at == 0 {
        return Some(bi("Wann denn? Schreib zum Beispiel: Termin: Zahnarzt morgen um 15 Uhr.", "When? For example: Event: dentist tomorrow at 3 pm.").into());
    }
    if !save(store, &i) {
        return Some(bi("Wie soll das heißen? 🐾", "What should I call it? 🐾").into());
    }
    let time = if i.at > 0 { format!(" · {}", when_text(&i, now.date_naive())) } else { String::new() };
    Some(format!("{} {}{time}", if kind == Kind::Task { bi("☑ Notiert:", "☑ Noted:") } else { bi("📅 Eingetragen:", "📅 Added:") }, i.title))
}

// ---------------------------------------------------------------- vocabulary cards

/// Days until a card comes back, by box: the better known, the later.
const BOXES: [i64; 6] = [0, 1, 3, 7, 16, 35];

#[derive(Debug, Clone, PartialEq)]
pub struct Card { pub id: i64, pub front: String, pub back: String, pub level: i64, pub due: i64 }

pub fn cards(store: &MemoryStore) -> Vec<Card> {
    store.with_main_db(|db| {
        let mut q = db.prepare("SELECT id, front, back, box, CAST(due AS INTEGER) FROM cards ORDER BY due, id")?;
        let rows = q.query_map([], |r| Ok(Card { id: r.get(0)?, front: r.get(1)?, back: r.get(2)?, level: r.get(3)?, due: r.get(4)? }))?;
        rows.collect()
    }).unwrap_or_default()
}

/// One card per line: `Hund = dog` (also `;`, tab or ` - `). Known pairs are not added twice.
pub fn add_cards(store: &MemoryStore, text: &str) -> usize {
    let pairs = text.lines().filter_map(|l| ["\t", ";", "=", " – ", " - "].iter().find_map(|s| l.split_once(s)))
        .map(|(a, b)| (a.trim(), b.trim())).filter(|(a, b)| !a.is_empty() && !b.is_empty()).take(2000);
    store.with_main_db(|db| {
        let tx = db.transaction()?;
        let mut n = 0;
        for (a, b) in pairs {
            n += tx.execute("INSERT INTO cards(deck, front, back, box, due) SELECT '', ?1, ?2, 1, 0 WHERE NOT EXISTS(SELECT 1 FROM cards WHERE front=?1 AND back=?2)", [a, b])?;
        }
        tx.commit()?;
        Ok(n)
    }).unwrap_or(0)
}

pub fn answer_card(store: &MemoryStore, c: &Card, knew: bool, now: DateTime<Local>) {
    let level = if knew { (c.level + 1).clamp(1, BOXES.len() as i64) } else { 1 };
    // Due at midnight: tomorrow's cards are ready in the morning, whenever today's were learned.
    let due = if knew { midnight(now.date_naive() + Duration::days(BOXES[level as usize - 1])) } else { now.timestamp() + 60 };
    let _ = store.with_main_db(|db| db.execute("UPDATE cards SET box=?2, due=?3 WHERE id=?1", [c.id, level, due]));
}

pub fn delete_card(store: &MemoryStore, id: i64) {
    let _ = store.with_main_db(|db| db.execute("DELETE FROM cards WHERE id=?1", [id]));
}

// ---------------------------------------------------------------- focus times

pub fn add_focus(store: &MemoryStore, day: NaiveDate, minutes: i64) {
    let _ = store.with_main_db(|db| db.execute("INSERT INTO focus(date, minutes, count) VALUES (?1, ?2, 1)", params![day.to_string(), minutes]));
}

/// Focus minutes from Monday to Sunday of this week.
pub fn focus_week(store: &MemoryStore, today: NaiveDate) -> [i64; 7] {
    let monday = today.week(Weekday::Mon).first_day();
    std::array::from_fn(|i| {
        let d = (monday + Duration::days(i as i64)).to_string();
        store.with_main_db(|db| db.query_row("SELECT COALESCE(SUM(minutes), 0) FROM focus WHERE date=?1", [d], |r| r.get(0))).unwrap_or(0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> DateTime<Local> {
        local(ics::local_ts(NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()))
    }

    #[test]
    fn dates_and_times_in_plain_words() {
        // A Tuesday.
        let now = at("2026-12-22 14:00").naive_local();
        let read = |s: &str| {
            let (t, w) = read_when(s, now);
            (t, w.map(|(ts, day)| local(ts).format(if day { "%Y-%m-%d" } else { "%Y-%m-%d %H:%M" }).to_string()).unwrap_or_default())
        };
        for (text, title, when) in [
            ("Morgen um 15 Uhr Zahnarzt", "Zahnarzt", "2026-12-23 15:00"),
            ("Zahnarzt am Freitag 9:30", "Zahnarzt", "2026-12-25 09:30"),
            ("Dienstag Müll rausbringen", "Müll rausbringen", "2026-12-29"),
            ("Oma anrufen 24.12.", "Oma anrufen", "2026-12-24"),
            ("Kino am 3. Januar um 20", "Kino", "2027-01-03 20:00"),
            ("Mama 29.2.", "Mama", "2028-02-29"),
            ("Lina 5.6.2001", "Lina", "2001-06-05"),
            ("dentist tomorrow at 3 pm", "dentist", "2026-12-23 15:00"),
            ("lunch 12:30pm", "lunch", "2026-12-23 12:30"),
            ("call Mum December 24th", "call Mum", "2026-12-24"),
            ("Tee um 16 Uhr 30", "Tee", "2026-12-22 16:30"),
            ("Frühstück um 8", "Frühstück", "2026-12-23 08:00"),
            ("Oma am 24.12 anrufen", "Oma anrufen", "2026-12-24"),
            ("3 Eier kaufen", "3 Eier kaufen", ""),
            ("Version 2.5 testen", "Version 2.5 testen", ""),
            ("Fest 31.12.262142", "Fest 31.12.262142", ""),
            ("Kapitel 99:99 lesen", "Kapitel 99:99 lesen", ""),
        ] {
            assert_eq!(read(text), (title.to_string(), when.to_string()), "{text}");
        }
    }

    #[test]
    fn chat_commands_work_without_the_ai() {
        let store = crate::game::test_store("plan_cmd");
        let now = at("2026-12-22 14:00");
        assert!(command(&store, "Trag morgen um 15 Uhr Zahnarzt ein!", now).unwrap().contains("Zahnarzt"));
        assert!(command(&store, "Aufgabe: Müll rausbringen", now).unwrap().contains("Müll rausbringen"));
        assert!(command(&store, "Termin: Zahnarzt", now).is_some(), "asks for the time");
        for chat in ["Trag ich heute lieber blau?", "Der Termin war doof", "Hallo Kylie"] {
            assert_eq!(command(&store, chat, now), None, "{chat}");
        }
        let items = all(&store);
        assert_eq!(items.iter().map(|i| (i.kind, i.title.as_str())).collect::<Vec<_>>(), [(Kind::Task, "Müll rausbringen"), (Kind::Event, "Zahnarzt")]);
        assert_eq!(items[1].at, at("2026-12-23 15:00").timestamp());
        let tomorrow = command(&store, "Was steht heute an?", at("2026-12-23 08:00")).unwrap();
        assert!(tomorrow.contains("15:00 Zahnarzt"), "{tomorrow}");
    }

    #[test]
    fn repeats_find_the_next_date_and_keep_the_31st() {
        let mut i = Item::new(Kind::Event, "x", at("2026-01-31 10:00").timestamp());
        i.until = i.at + 3600;
        for (every, now, next) in [
            ("month", "2026-02-10 00:00", "2026-02-28 10:00"), ("month", "2026-03-01 00:00", "2026-03-31 10:00"),
            ("week", "2026-04-01 00:00", "2026-04-04 10:00"), // over the clock change, still 10:00
            ("day", "2026-01-31 10:30", "2026-01-31 10:00"), // still running
            ("year", "2030-02-01 00:00", "2031-01-31 10:00"), ("day", "2020-01-01 00:00", "2026-01-31 10:00"),
        ] {
            i.repeat = every.into();
            assert_eq!(local(next_from(&i, at(now).timestamp()).at), at(next), "{every} {now}");
        }
    }

    #[test]
    fn a_refreshed_calendar_replaces_its_own_events_only() {
        let store = crate::game::test_store("plan_sync");
        let now = at("2026-12-22 14:00").timestamp();
        assert!(save(&store, &Item::new(Kind::Event, "Meins", now)));
        let file = |t: &str| format!("BEGIN:VCALENDAR\nBEGIN:VEVENT\nSUMMARY:{t}\nDTSTART:20261224T100000Z\nEND:VEVENT\nEND:VCALENDAR");
        assert_eq!(import(&store, "link", file("Alt").as_bytes(), now), Ok(1));
        let e = all(&store).into_iter().find(|i| i.title == "Alt").unwrap();
        set_told(&store, e.id, e.at);
        import(&store, "link", file("Alt").as_bytes(), now).unwrap();
        assert_eq!(all(&store).iter().find(|i| i.title == "Alt").unwrap().told, e.at, "not announced twice");
        // An error page keeps the last good state.
        assert!(import(&store, "link", b"<html>", now).is_err());
        assert_eq!(import(&store, "link", file("Neu").as_bytes(), now), Ok(1));
        assert_eq!(all(&store).iter().map(|i| i.title.clone()).collect::<Vec<_>>(), ["Meins", "Neu"]);
        assert_eq!(clean_url("webcal://a.example/x.ics").as_deref(), Some("https://a.example/x.ics"));
        assert!(clean_url("http://a.example/x.ics").is_none() && clean_url("file:///c:/x").is_none());
    }

    #[test]
    fn cards_come_back_later_the_better_they_are_known() {
        let store = crate::game::test_store("plan_cards");
        assert_eq!(add_cards(&store, "Hund = dog\nKatze; cat\nleer =\nHund = dog"), 2);
        assert_eq!(add_cards(&store, "Hund = dog"), 0);
        let now = at("2026-12-22 23:50");
        for days in [1, 3, 7, 16, 35, 35] {
            let c = cards(&store).into_iter().find(|c| c.front == "Hund").unwrap();
            answer_card(&store, &c, true, now);
            let c = cards(&store).into_iter().find(|c| c.front == "Hund").unwrap();
            assert_eq!(c.due, midnight(now.date_naive() + Duration::days(days)));
        }
        let c = cards(&store).into_iter().find(|c| c.front == "Hund").unwrap();
        answer_card(&store, &c, false, now);
        assert_eq!(cards(&store).iter().find(|c| c.front == "Hund").unwrap().level, 1);
    }

    #[test]
    fn focus_week_counts_monday_to_sunday() {
        let store = crate::game::test_store("plan_focus");
        let d = |n| NaiveDate::from_ymd_opt(2026, 12, n).unwrap();
        for (day, min) in [(20, 99), (21, 25), (21, 10), (27, 50), (28, 99)] {
            add_focus(&store, d(day), min);
        }
        assert_eq!(focus_week(&store, d(22)), [35, 0, 0, 0, 0, 0, 50]);
    }
}
