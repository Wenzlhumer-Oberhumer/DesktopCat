//! "Unser Jahr mit Kylie" (8.0): what really happened in a year, read once from the save, and the
//! chapters that follow from it. A chapter without anything to show does not exist, so there is
//! never a zero. Things without a date are only ever called "so far".

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Local, NaiveDate, TimeZone};

use super::Pet;
use crate::dialogs::{bi, is_en};
use crate::memory_store::MemoryStore;

/// A number with its picture and its word.
#[derive(Clone, Debug, PartialEq)]
pub struct Fact {
    pub icon: &'static str,
    pub n: i64,
    pub label: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Chapter {
    Cover,
    Portrait,
    Days,
    Months,
    Moments(Vec<Fact>),
    Village(Vec<Fact>),
    Lights(Vec<Fact>),
    Photos,
    Mail,
    Family,
    Stars(i64),
    Letter,
}

#[derive(Clone, Debug, Default)]
pub struct Year {
    pub year: i32,
    pub name: String,
    pub species: String,
    pub worn: String,
    /// The player's name, empty when they never told one.
    pub user: String,
    /// Days of this year on which something is recorded.
    pub days: BTreeSet<NaiveDate>,
    /// The last day this year can know about: today, or New Year's Eve.
    pub until: NaiveDate,
    /// The very first day in the save.
    pub since: Option<NaiveDate>,
    /// Friendship so far, 1 to 8.
    pub level: usize,
    counts: BTreeMap<String, i64>,
    pub photos: Vec<PathBuf>,
    /// Who sent postcards this year, oldest first.
    pub hosts: Vec<String>,
    /// Everybody at home: name, animal.
    pub family: Vec<(String, String)>,
}

fn day_of(ts: f64) -> Option<NaiveDate> {
    Local.timestamp_opt(ts as i64, 0).single().map(|d| d.date_naive())
}

/// `Foto_2026-03-01_…png` -> 2026-03-01
fn photo_day(p: &Path) -> Option<NaiveDate> {
    let stem = p.file_name()?.to_str()?;
    let day = stem.strip_prefix("Foto_").or_else(|| stem.strip_prefix("Zimmer_"))?.get(..10)?;
    stem.ends_with(".png").then(|| day.parse().ok())?
}

fn pictures(dirs: &[PathBuf]) -> Vec<(NaiveDate, PathBuf)> {
    let mut v: Vec<_> = dirs
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .flatten()
        .filter_map(|e| Some((photo_day(&e.path())?, e.path())))
        .collect();
    v.sort();
    v
}

/// Every day on which the save knows of anything, over all years.
fn all_days(store: &MemoryStore, pics: &[(NaiveDate, PathBuf)]) -> BTreeSet<NaiveDate> {
    let mut days: BTreeSet<NaiveDate> = store
        .with_db(|db| {
            let mut st = db.prepare("SELECT date FROM friendship_daily UNION SELECT date(ts, 'unixepoch', 'localtime') FROM events UNION SELECT date(ts, 'unixepoch', 'localtime') FROM ledger")?;
            let rows = st.query_map([], |r| r.get::<_, Option<String>>(0))?.collect::<rusqlite::Result<Vec<_>>>();
            rows
        })
        .unwrap_or_default()
        .into_iter()
        .flatten()
        .filter_map(|d| d.parse().ok())
        .collect();
    days.extend(pics.iter().map(|p| p.0));
    days
}

/// Years with anything in them, newest first. This year is always there.
pub fn years(store: &MemoryStore, dirs: &[PathBuf], now: DateTime<Local>) -> Vec<i32> {
    let mut y: BTreeSet<i32> = all_days(store, &pictures(dirs)).iter().map(|d| d.year()).filter(|y| *y <= now.year()).collect();
    y.insert(now.year());
    y.into_iter().rev().collect()
}

/// In January people look back at the year that just ended.
pub fn default_year(years: &[i32], now: DateTime<Local>) -> i32 {
    let last = now.year() - 1;
    if now.month() == 1 && years.contains(&last) { last } else { now.year() }
}

pub fn read(store: &MemoryStore, dirs: &[PathBuf], pets: &[Pet], user: &str, worn: &str, year: i32, now: DateTime<Local>) -> Year {
    let pics = pictures(dirs);
    let all = all_days(store, &pics);
    let today = now.date_naive();
    let mut y = Year {
        year,
        until: today.min(NaiveDate::from_ymd_opt(year, 12, 31).unwrap_or(today)),
        since: all.first().copied().filter(|d| *d <= today),
        level: crate::fun::level_for(store.get_friendship_points()).0,
        user: if user == "Boss" { String::new() } else { user.trim().chars().take(24).collect() },
        worn: worn.into(),
        ..Default::default()
    };
    y.days = all.into_iter().filter(|d| d.year() == year && *d <= y.until).collect();
    y.photos = pics.into_iter().filter(|p| p.0.year() == year).map(|p| p.1).collect();
    if let Some(k) = pets.first() {
        (y.name, y.species) = (k.name.clone(), k.species.clone());
    }
    y.family = pets.iter().filter(|p| p.active).map(|p| (p.name.clone(), p.species.clone())).collect();
    // On how many different days: the daily limit on friendship points caps everything else.
    let _ = store.with_db(|db| {
        let mut st = db.prepare("SELECT CASE kind WHEN 'yarn' THEN 'play' ELSE kind END, COUNT(DISTINCT date) FROM friendship_daily WHERE date LIKE ?1 GROUP BY 1")?;
        for r in st.query_map([format!("{year:04}-%")], |r| Ok((r.get::<_, String>(0)?, r.get(1)?)))? {
            let (k, n) = r?;
            y.counts.insert(format!("day:{k}"), n);
        }
        let mut st = db.prepare("SELECT kind, COUNT(*) FROM events WHERE strftime('%Y', ts, 'unixepoch', 'localtime') = ?1 GROUP BY kind")?;
        for r in st.query_map([format!("{year:04}")], |r| Ok((r.get::<_, String>(0)?, r.get(1)?)))? {
            let (k, n) = r?;
            y.counts.insert(format!("event:{k}"), n);
        }
        let pre = format!("year:{year}:");
        let mut st = db.prepare("SELECT key, CAST(value AS INTEGER) FROM stats WHERE substr(key, 1, ?1) = ?2")?;
        for r in st.query_map(rusqlite::params![pre.len() as i64, pre], |r| Ok((r.get::<_, String>(0)?, r.get(1)?)))? {
            let (k, n) = r?;
            y.counts.insert(k[pre.len()..].to_string(), n);
        }
        Ok(())
    });
    // Focus time belongs to the person and lives in the main save only.
    if store.game_profile() == "main" {
        let sum = store.with_main_db(|db| db.query_row("SELECT COALESCE(SUM(minutes), 0) FROM focus WHERE date LIKE ?1", [format!("{year:04}-%")], |r| r.get(0)));
        y.counts.insert("focus".into(), sum.unwrap_or(0));
    }
    let mut cards = super::visit::postcards(store);
    cards.reverse();
    y.hosts = cards.into_iter().filter(|c| day_of(c.ts).is_some_and(|d| d.year() == year)).map(|c| c.host).collect();
    y
}

fn one(n: i64, de: (&'static str, &'static str), en: (&'static str, &'static str)) -> &'static str {
    match (is_en(), n == 1) {
        (false, true) => de.0,
        (false, false) => de.1,
        (true, true) => en.0,
        (true, false) => en.1,
    }
}

impl Year {
    fn n(&self, key: &str) -> i64 {
        self.counts.get(key).copied().unwrap_or(0)
    }

    /// Days per month.
    pub fn months(&self) -> [usize; 12] {
        let mut m = [0; 12];
        self.days.iter().for_each(|d| m[d.month0() as usize] += 1);
        m
    }

    /// The month with the most days, if one stands out at all.
    pub fn best_month(&self) -> Option<usize> {
        let m = self.months();
        let top = *m.iter().max()?;
        (top > 0 && m.iter().filter(|n| **n == top).count() == 1).then(|| m.iter().position(|n| *n == top))?
    }

    /// The longest row of days in this year: first day, length.
    pub fn longest_row(&self) -> Option<(NaiveDate, usize)> {
        let mut best: Option<(NaiveDate, usize)> = None;
        let mut run: Option<(NaiveDate, usize)> = None;
        let mut prev: Option<NaiveDate> = None;
        for d in &self.days {
            run = match run {
                Some((s, n)) if prev.and_then(|p| p.succ_opt()) == Some(*d) => Some((s, n + 1)),
                _ => Some((*d, 1)),
            };
            prev = Some(*d);
            if run.map_or(0, |r| r.1) > best.map_or(0, |b| b.1) {
                best = run;
            }
        }
        best
    }

    fn facts(&self, list: &[(&'static str, &str, (&'static str, &'static str), (&'static str, &'static str))]) -> Vec<Fact> {
        list.iter().map(|(icon, key, de, en)| (icon, self.n(key), de, en)).filter(|f| f.1 > 0).map(|(icon, n, de, en)| Fact { icon, n, label: one(n, *de, *en) }).collect()
    }

    pub fn chapters(&self) -> Vec<Chapter> {
        let mut v = vec![Chapter::Cover, Chapter::Portrait];
        if !self.days.is_empty() {
            v.push(Chapter::Days);
        }
        if self.months().iter().filter(|n| **n > 0).count() > 1 {
            v.push(Chapter::Months);
        }
        let mut f = self.facts(&[
            ("💬", "day:chat", ("Tag geplaudert", "Tage geplaudert"), ("day of chatting", "days of chatting")),
            ("🧶", "day:play", ("Tag gespielt", "Tage gespielt"), ("day of play", "days of play")),
            ("🍪", "day:treat", ("Tag mit Leckerli", "Tage mit Leckerlis"), ("day with treats", "days with treats")),
            ("🛁", "day:wash", ("Tag mit Schaumbad", "Tage mit Schaumbad"), ("bath day", "bath days")),
            ("🍽", "event:eat", ("Mahlzeit", "Mahlzeiten"), ("meal", "meals")),
            ("🍅", "focus", ("Minute Fokus", "Minuten Fokus"), ("minute of focus", "minutes of focus")),
        ]);
        if !f.is_empty() {
            v.push(Chapter::Moments(f));
        }
        f = self.facts(&[
            ("🐟", "fish", ("Fisch geangelt", "Fische geangelt"), ("fish caught", "fish caught")),
            ("🥕", "harvest", ("Beet geerntet", "Beete geerntet"), ("bed harvested", "beds harvested")),
            ("🍲", "dish", ("Gericht gekocht", "Gerichte gekocht"), ("dish cooked", "dishes cooked")),
            ("☕", "guest", ("Gast bewirtet", "Gäste bewirtet"), ("guest served", "guests served")),
            ("🎫", "ride", ("Zugfahrt", "Zugfahrten"), ("train ride", "train rides")),
        ]);
        if !f.is_empty() {
            v.push(Chapter::Village(f));
        }
        f = self.facts(&[
            ("🎉", "feast", ("Fest gefeiert", "Feste gefeiert"), ("festival celebrated", "festivals celebrated")),
            ("💭", "dream", ("Traum gesehen", "Träume gesehen"), ("dream seen", "dreams seen")),
            ("🎸", "band", ("Bandprobe", "Bandproben"), ("band practice", "band practices")),
            ("🎪", "game", ("Spiel am Jahrmarkt", "Spiele am Jahrmarkt"), ("fair game", "fair games")),
        ]);
        if !f.is_empty() {
            v.push(Chapter::Lights(f));
        }
        if !self.photos.is_empty() {
            v.push(Chapter::Photos);
        }
        if !self.hosts.is_empty() {
            v.push(Chapter::Mail);
        }
        if self.family.len() > 1 {
            v.push(Chapter::Family);
        }
        if self.n("event:achievement") > 0 {
            v.push(Chapter::Stars(self.n("event:achievement")));
        }
        v.push(Chapter::Letter);
        v
    }

    /// Kylie's letter at the end, one paragraph per entry. Written from the facts, no AI.
    pub fn letter(&self) -> Vec<String> {
        let en = is_en();
        let mut v = vec![match (self.user.is_empty(), en) {
            (true, false) => "Hallo du,".to_string(),
            (true, true) => "Hello you,".to_string(),
            (false, false) => format!("Hallo {},", self.user),
            (false, true) => format!("Hello {},", self.user),
        }];
        let d = self.days.len();
        v.push(match (d, en) {
            (0 | 1, false) => "wir zwei fangen gerade erst an. Das Album hat noch viele leere Seiten, und ich finde, leere Seiten riechen gut.".into(),
            (0 | 1, true) => "the two of us have only just begun. This album still has many empty pages, and I think empty pages smell nice.".into(),
            (2..=14, false) => format!("{d} Tage stehen schon in diesem Album. Ich habe sie alle beschnuppert. Sie riechen nach dir."),
            (2..=14, true) => format!("{d} days are in this album already. I sniffed every one of them. They smell like you."),
            (_, false) => format!("{d} Tage waren wir zusammen. Ich kann nicht so weit zählen, aber mein Schnurren kann es."),
            (_, true) => format!("we spent {d} days together. I can't count that far, but my purr can."),
        });
        // The two things that say most about this year, not a list of everything.
        let end = v.len() + 2;
        let mut add = |n: i64, min: i64, de: String, e: String| {
            if n >= min && v.len() < end {
                v.push(if en { e } else { de });
            }
        };
        if let Some(h) = self.hosts.first() {
            add(1, 1, format!("Bei {h} war es schön. Zu Hause ist es schöner, aber sag das nicht weiter."), format!("It was lovely at {h}'s. Home is lovelier, but don't tell."));
        }
        let n = self.n("fish");
        add(n, 3, format!("Weißt du noch, das Angeln? {n} Fische! Ich habe jeden einzeln gegrüßt."), format!("Remember the fishing? {n} fish! I said hello to every single one."));
        let n = self.n("feast");
        add(n, 1, "Am liebsten mochte ich, als das ganze Dorf gefeiert hat und du dabei warst.".into(), "My favourite part was when the whole village celebrated and you were there.".into());
        let n = self.photos.len() as i64;
        add(n, 1, "Die Fotos habe ich mir ganz lange angeschaut. Auf allen bin ich hübsch. Zufall ist das nicht.".into(), "I looked at the photos for a very long time. I look pretty in all of them. That is no coincidence.".into());
        let n = self.n("focus");
        add(n, 60, "Wenn du gearbeitet hast, war ich ganz leise. Also, meistens.".into(), "When you were working I was very quiet. Well, mostly.".into());
        let n = self.n("day:play");
        add(n, 3, "Das Wollknäuel hat bis heute nicht verstanden, dass ich gewonnen habe.".into(), "To this day the ball of yarn has not understood that I won.".into());
        let n = self.n("day:chat");
        add(n, 3, "Ich mag, wenn du mir etwas erzählst. Meine Ohren gehören dann nur dir.".into(), "I like it when you tell me things. My ears are all yours then.".into());
        if v.len() == end - 2 {
            v.push(bi( "Am liebsten sitze ich einfach da und schaue, was du machst. Das reicht mir völlig.", "Most of all I like to just sit here and watch what you do. That is plenty for me.").into());
        }
        v.push(bi("Danke, dass ich auf deinem Schreibtisch wohnen darf.", "Thank you for letting me live on your desktop.").into());
        v
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::game::{ensure_kylie, test_store};

    pub fn at(y: i32, m: u32, d: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(y, m, d, 12, 0, 0).unwrap()
    }

    /// A save with a full year behind it.
    pub fn rich(name: &str) -> (MemoryStore, Vec<PathBuf>) {
        let store = test_store(name);
        let cfg = crate::config::Config::load(store.path.with_file_name("config.json"));
        cfg.set_bool("game.start_as_egg", false);
        ensure_kylie(&cfg, &store);
        let dir = store.path.with_file_name("pics");
        std::fs::create_dir_all(&dir).unwrap();
        for (i, f) in ["Foto_2026-02-03_10-00-00.png", "Foto_2026-05-14_10-00-00.png", "Zimmer_2026-08-09_10-00-00.png", "Foto_2026-10-30_10-00-00.png", "Foto_2025-10-30_10-00-00.png", "Foto_kaputt.png"].iter().enumerate() {
            let c = [[242u8, 140, 160, 255], [120, 180, 230, 255], [240, 200, 120, 255], [150, 200, 140, 255]][i % 4];
            image::RgbaImage::from_fn(300, 340, |x, y| image::Rgba(if x < 16 || y < 16 || x > 284 || y > 270 { [255; 4] } else { [c[0], c[1], (c[2] as u32 * y / 340) as u8, 255] })).save(dir.join(f)).unwrap();
        }
        store
            .with_db(|db| {
                db.execute("DELETE FROM ledger", [])?;
                db.execute("DELETE FROM events", [])?;
                let mut d = NaiveDate::from_ymd_opt(2025, 12, 20).unwrap();
                let end = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
                let mut i = 0u32;
                while d <= end {
                    if (i * 7 + d.month() * 5) % 11 < 4 + d.month() % 5 {
                        db.execute("INSERT INTO friendship_daily VALUES(?1, ?2, 3)", rusqlite::params![d.to_string(), ["chat", "play", "yarn", "treat", "wash"][(i % 5) as usize]])?;
                    }
                    d = d.succ_opt().unwrap();
                    i += 1;
                }
                for (k, n) in [("fish", 43), ("harvest", 27), ("dish", 12), ("guest", 9), ("ride", 1), ("feast", 4), ("dream", 6), ("band", 3), ("game", 14)] {
                    db.execute("INSERT INTO stats VALUES('year:2026:' || ?1, ?2)", rusqlite::params![k, n.to_string()])?;
                }
                for i in 0..11 {
                    db.execute("INSERT INTO events(ts, pet_id, kind, text) VALUES (?1, 1, ?2, 'x')", rusqlite::params![at(2026, 3 + i % 6, 4).timestamp(), if i < 7 { "achievement" } else { "eat" }])?;
                }
                db.execute("INSERT INTO focus(date, minutes, count) VALUES ('2026-04-04', 325, 1)", [])?;
                db.execute("UPDATE friendship SET points = 520", [])?;
                db.execute("INSERT OR IGNORE INTO friendship(id, points, last_update) VALUES (1, 520, '2026-12-01')", [])?;
                for (i, host) in ["Mia", "Tom"].iter().enumerate() {
                    let card = serde_json::json!({"ts": at(2026, 7, 2 + i as u32).timestamp(), "host": host, "host_species": "cat_mochi", "me": "Kylie", "me_species": "cat_mochi", "gift": "", "greet": 0, "did": []});
                    db.execute("INSERT INTO stats VALUES(?1, ?2)", rusqlite::params![format!("postcard:{i}"), card.to_string()])?;
                }
                Ok(())
            })
            .unwrap();
        (store, vec![dir])
    }

    fn look(store: &MemoryStore, dirs: &[PathBuf], year: i32, now: DateTime<Local>) -> Year {
        read(store, dirs, &crate::game::pets(store), "Boss", "", year, now)
    }

    #[test]
    fn a_year_is_counted_from_real_days_only() {
        let (store, dirs) = rich("review_rich");
        let now = at(2026, 12, 23);
        let y = look(&store, &dirs, 2026, now);
        assert!(y.days.len() > 100 && y.days.iter().all(|d| d.year() == 2026));
        assert_eq!(y.months().iter().sum::<usize>(), y.days.len());
        assert_eq!((y.photos.len(), y.hosts.clone(), y.level), (4, vec!["Mia".to_string(), "Tom".into()], 6));
        assert_eq!(y.since, Some(NaiveDate::from_ymd_opt(2025, 10, 30).unwrap()), "the oldest photo is the oldest trace");
        let ch = y.chapters();
        assert_eq!((ch.first(), ch.last()), (Some(&Chapter::Cover), Some(&Chapter::Letter)));
        for c in &ch {
            if let Chapter::Moments(f) | Chapter::Village(f) | Chapter::Lights(f) = c {
                assert!(!f.is_empty() && f.iter().all(|f| f.n > 0 && !f.label.is_empty()));
            }
        }
        let ride = ch.iter().find_map(|c| if let Chapter::Village(f) = c { f.last().cloned() } else { None }).unwrap();
        assert_eq!((ride.n, ride.label), (1, bi("Zugfahrt", "train ride")), "one is one");
        assert!(ch.contains(&Chapter::Stars(7)) && ch.contains(&Chapter::Photos) && ch.contains(&Chapter::Mail));
        // Last year: a few days and one photo, nothing of this year.
        let old = look(&store, &dirs, 2025, now);
        assert!(old.photos.len() == 1 && old.hosts.is_empty() && !old.chapters().iter().any(|c| matches!(c, Chapter::Village(_) | Chapter::Stars(_))));
        assert_eq!(old.until, NaiveDate::from_ymd_opt(2025, 12, 31).unwrap());
        assert_eq!(years(&store, &dirs, now), [2026, 2025]);
        assert_eq!((default_year(&[2026, 2025], now), default_year(&[2027, 2026], at(2027, 1, 5)), default_year(&[2027], at(2027, 1, 5))), (2026, 2026, 2027));
    }

    #[test]
    fn a_new_save_still_has_a_little_album() {
        let store = test_store("review_new");
        let cfg = crate::config::Config::load(store.path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        let y = look(&store, &[], Local::now().year(), Local::now());
        let ch = y.chapters();
        assert!(ch.len() >= 3 && ch.len() <= 4, "{ch:?}");
        assert!(ch.starts_with(&[Chapter::Cover, Chapter::Portrait]) && ch.ends_with(&[Chapter::Letter]));
        let letter = y.letter();
        assert!(letter.len() == 4 && letter.iter().all(|l| !l.contains(" 0 ")), "{letter:?}");
    }

    #[test]
    fn rows_of_days_and_the_best_month() {
        let day = |m, d| NaiveDate::from_ymd_opt(2026, m, d).unwrap();
        let mut y = Year { days: [day(1, 31), day(2, 1), day(2, 2), day(5, 5), day(5, 6)].into(), ..Default::default() };
        assert_eq!(y.longest_row(), Some((day(1, 31), 3)));
        assert_eq!(y.best_month(), None, "February and May are level");
        y.days.insert(day(5, 9));
        assert_eq!(y.best_month(), Some(4));
        y.days.clear();
        assert_eq!((y.longest_row(), y.best_month()), (None, None));
    }
}
