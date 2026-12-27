use chrono::Local;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::paths::data_dir;

pub const MAX_FACTS: usize = 30;

fn keywords(query: &str) -> Vec<String> {
    let stop: HashSet<&str> = STOP_WORDS.iter().copied().collect();
    query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|w| w.chars().count() >= 4 && !stop.contains(w))
        .map(|s| s.to_string())
        .collect()
}

const STOP_WORDS: &[&str] = &[
    "aber", "alle", "allem", "allen", "aller", "alles", "als", "also", "am", "an",
    "ander", "andere", "anderem", "anderen", "anderer", "anderes", "anderm", "andern",
    "anderr", "anders", "auch", "auf", "aus", "bei", "beide", "beiden", "beides",
    "beim", "bereits", "bist", "da", "dabei", "dadurch", "dafür", "daher", "damit",
    "dann", "darüber", "darum", "das", "dass", "dein", "deine", "deinem", "deinen",
    "deiner", "deines", "dem", "demselben", "den", "denn", "denselben", "der", "dere",
    "derem", "deren", "derer", "derselbe", "des", "desselben", "dessen", "dich",
    "die", "dies", "diese", "dieselbe", "dieselben", "diesem", "diesen", "dieser",
    "dieses", "dir", "doch", "dort", "durch", "ein", "eine", "einem", "einen",
    "einer", "eines", "einige", "einigen", "einiges", "einmal", "er", "es", "etwas",
    "euch", "euer", "eure", "eurem", "euren", "eurer", "eures", "für", "ganz",
    "gar", "habe", "haben", "hat", "hatte", "hatten", "hier", "hin", "hinter",
    "ich", "ihm", "ihn", "ihr", "ihre", "ihrem", "ihren", "ihrer", "ihres",
    "im", "immer", "in", "indem", "ins", "ist", "ja", "jede", "jedem", "jeden",
    "jeder", "jedes", "jetzt", "kann", "kannst", "können", "könnt", "machen",
    "man", "mehr", "mein", "meine", "meinem", "meinen", "meiner", "meines",
    "mich", "mir", "mit", "nach", "nicht", "nichts", "noch", "nun", "nur",
    "oder", "ohne", "sehr", "sein", "seine", "seinem", "seinen", "seiner",
    "seines", "selbst", "sich", "sie", "sind", "so", "solche", "solchem",
    "solchen", "solcher", "solches", "soll", "sollte", "sonst", "über", "um",
    "und", "uns", "unser", "unsere", "unserem", "unseren", "unserer", "unseres",
    "unter", "viel", "vom", "von", "vor", "war", "waren", "warst", "was", "weg",
    "weil", "weiter", "welche", "welchem", "welchen", "welcher", "welches", "wenn",
    "wer", "werde", "werden", "wie", "wieder", "will", "wir", "wird", "wirst",
    "wo", "wollen", "wollte", "würde", "würden", "zu", "zum", "zur", "zwar",
    "zwischen",
];

#[derive(Debug, Clone)]
pub struct Fact {
    pub id: i64,
    pub ts: f64,
    pub text: String,
    pub due_date: Option<String>,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StickyNote {
    pub id: i64,
    pub text: String,
    pub color: String,
    pub x: i32,
    pub y: i32,
    pub done: bool,
}

#[derive(Clone)]
pub struct MemoryStore {
    pub path: PathBuf,
    lock: Arc<Mutex<()>>,
    epoch: Arc<AtomicU64>,
    sandbox: Arc<AtomicBool>,
    mode_revision: Arc<AtomicU64>,
    /// The main database's connection between two uses: opening the file anew for every
    /// question cost far more than the question.
    idle: Arc<Mutex<Option<Connection>>>,
}

/// A connection that goes back to `idle` when it is done.
struct Conn {
    db: Option<Connection>,
    home: Option<Arc<Mutex<Option<Connection>>>>,
}

impl std::ops::Deref for Conn {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        self.db.as_ref().expect("only drop takes it")
    }
}

impl std::ops::DerefMut for Conn {
    fn deref_mut(&mut self) -> &mut Connection {
        self.db.as_mut().expect("only drop takes it")
    }
}

impl Drop for Conn {
    fn drop(&mut self) {
        // One left inside a transaction (a panic) is closed instead: that rolls it back.
        if let (Some(db), Some(home)) = (self.db.take().filter(|db| db.is_autocommit()), &self.home) {
            if let Ok(mut idle) = home.lock() {
                *idle = Some(db);
            }
        }
    }
}

/// Read from the transaction's own connection so a stale dialog cannot apply a
/// story reward to a pet in the other profile.
pub(crate) fn active_profile(db: &Connection) -> rusqlite::Result<String> {
    db.query_row("SELECT CASE WHEN EXISTS(SELECT 1 FROM pragma_database_list WHERE name='shared_story')
                  THEN 'sandbox' ELSE 'main' END", [], |r| r.get(0))
}

fn now_ts() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Schema steps; index = version it upgrades from. Append only once released.
const MIGRATIONS: &[&str] = &[
    // v1 (7.0): pets, money, inventory. 6.x data becomes pet 1 (Kylie);
    // 6.x treats are converted 1:1 into Kylie's cash on top of the 25 starting cash.
    "CREATE TABLE IF NOT EXISTS pets(
        id INTEGER PRIMARY KEY, name TEXT NOT NULL, species TEXT NOT NULL,
        stage INTEGER NOT NULL DEFAULT 5, progress REAL NOT NULL DEFAULT 0, active_days INTEGER NOT NULL DEFAULT 0,
        last_active_day TEXT, born REAL, traits TEXT NOT NULL DEFAULT '{}', habits TEXT NOT NULL DEFAULT '{}',
        prefs TEXT NOT NULL DEFAULT '{}', house TEXT NOT NULL DEFAULT '{}',
        hunger REAL NOT NULL DEFAULT 80, happiness REAL NOT NULL DEFAULT 80, energy REAL NOT NULL DEFAULT 80, care_ts REAL NOT NULL DEFAULT 0,
        job TEXT, active INTEGER NOT NULL DEFAULT 1);
     CREATE TABLE IF NOT EXISTS accounts(id TEXT PRIMARY KEY, balance INTEGER NOT NULL CHECK(balance >= 0));
     CREATE TABLE IF NOT EXISTS ledger(id INTEGER PRIMARY KEY, ts REAL NOT NULL, account TEXT NOT NULL,
        delta INTEGER NOT NULL, balance INTEGER NOT NULL, memo TEXT NOT NULL, ref TEXT);
     CREATE TABLE IF NOT EXISTS inventory(owner TEXT NOT NULL, item TEXT NOT NULL, qty INTEGER NOT NULL CHECK(qty >= 0),
        PRIMARY KEY(owner, item));
     CREATE TABLE IF NOT EXISTS loans(id INTEGER PRIMARY KEY, pet_id INTEGER NOT NULL, principal INTEGER NOT NULL,
        rate REAL NOT NULL, remaining INTEGER NOT NULL, taken REAL NOT NULL);
     CREATE TABLE IF NOT EXISTS holdings(pet_id INTEGER NOT NULL, symbol TEXT NOT NULL, qty REAL NOT NULL CHECK(qty >= 0),
        cost INTEGER NOT NULL, PRIMARY KEY(pet_id, symbol));
     CREATE TABLE IF NOT EXISTS events(id INTEGER PRIMARY KEY, ts REAL NOT NULL, pet_id INTEGER, kind TEXT NOT NULL, text TEXT NOT NULL);
     ALTER TABLE facts ADD COLUMN pet_id INTEGER NOT NULL DEFAULT 1;
     ALTER TABLE messages ADD COLUMN pet_id INTEGER NOT NULL DEFAULT 1;
     INSERT OR IGNORE INTO accounts VALUES('cash:1', 25 + MAX(0, COALESCE((SELECT CAST(value AS INTEGER) FROM stats WHERE key='treats'), 0)));
     INSERT OR IGNORE INTO accounts VALUES('bank', 50);
     INSERT INTO ledger(ts, account, delta, balance, memo) SELECT strftime('%s','now'), id, balance, balance, 'Start 7.0' FROM accounts;
     INSERT OR IGNORE INTO inventory SELECT 'shared', 'acc:' || substr(key, 7), 1 FROM stats WHERE key LIKE 'owned:%';
     INSERT OR IGNORE INTO inventory VALUES('shared', 'food:kibble', 6);",
    // v2 (7.0): story progress ("Kylie und die Post für später"), one namespace per profile
    // (main / sandbox). Rewards are claimed here with INSERT OR IGNORE, so they pay exactly once.
    "CREATE TABLE IF NOT EXISTS story(profile TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL,
        PRIMARY KEY(profile, key));",
    // v3: ownership of legacy furniture is reconciled in split_legacy_room below.
    "DELETE FROM stats WHERE key='game_sandbox';",
    // v4 (8.0): the player's own plans and what Kylie said on her own, with the reason.
    "CREATE TABLE IF NOT EXISTS plan(id INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT NOT NULL, source TEXT NOT NULL DEFAULT 'own',
        title TEXT NOT NULL, note TEXT NOT NULL DEFAULT '', at INTEGER NOT NULL DEFAULT 0, until INTEGER NOT NULL DEFAULT 0,
        all_day INTEGER NOT NULL DEFAULT 0, repeat TEXT NOT NULL DEFAULT '', done INTEGER NOT NULL DEFAULT 0, told INTEGER NOT NULL DEFAULT 0);
     CREATE TABLE IF NOT EXISTS nudges(id INTEGER PRIMARY KEY AUTOINCREMENT, ts INTEGER NOT NULL, kind TEXT NOT NULL, why TEXT NOT NULL, text TEXT NOT NULL);",
];

/// The schema this version writes; a save with a higher number comes from a newer app.
pub const SCHEMA: usize = MIGRATIONS.len();

/// v2 used a single room and always wrote placement claims under main. Only
/// story rewards identify their owner. Leave all ambiguous purchases in main.
fn split_legacy_room(db: &Connection) -> rusqlite::Result<()> {
    let raw: Option<String> = db.query_row("SELECT house FROM pets WHERE id=1", [], |r| r.get(0)).optional()?;
    let mut room: serde_json::Value = raw.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let mut moved = Vec::new();
    for kind in ["handtuch", "posttuer", "porto", "presse"] {
        let exclusive: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM story WHERE profile='sandbox' AND key=?1)
                AND NOT EXISTS(SELECT 1 FROM story WHERE profile='main' AND key=?1)",
            [format!("item:{kind}")], |r| r.get(0))?;
        if !exclusive {
            continue;
        }
        db.execute("UPDATE OR REPLACE story SET profile='sandbox' WHERE profile='main' AND key=?1",
            [format!("claim:placed:{kind}")])?;
        if let Some(items) = room.get_mut("furniture").and_then(|v| v.as_array_mut()) {
            if let Some(piece) = items.iter().find(|v| v["kind"] == kind) {
                moved.push(piece.clone());
                items.retain(|v| v["kind"] != kind);
            }
        }
    }
    if !moved.is_empty() {
        db.execute("UPDATE pets SET house=?1 WHERE id=1", [room.to_string()])?;
        let saved = serde_json::json!({"migrated": true, "furniture": moved});
        db.execute("INSERT INTO story VALUES('sandbox','migration:room',?1)", [saved.to_string()])?;
    }
    Ok(())
}

impl MemoryStore {
    pub fn open_default() -> rusqlite::Result<Self> {
        Self::open(data_dir().join("mochi.db"))
    }

    pub fn open<P: AsRef<Path>>(db_path: P) -> rusqlite::Result<Self> {
        let path = db_path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let store = Self {
            path,
            lock: Arc::new(Mutex::new(())),
            epoch: Arc::default(),
            sandbox: Arc::default(),
            mode_revision: Arc::default(),
            idle: Arc::default(),
        };
        store.init_db()?;
        Ok(store)
    }

    /// Shared connection/lock for the 7.0 game tables (src/game).
    pub(crate) fn with_db<T>(&self, f: impl FnOnce(&mut Connection) -> rusqlite::Result<T>) -> rusqlite::Result<T> {
        let _g = self.lock.lock().unwrap();
        let mut db = self.game_conn()?;
        f(&mut db)
    }

    /// Same, but always the main database: real plans do not belong to a sandbox game.
    pub(crate) fn with_main_db<T>(&self, f: impl FnOnce(&mut Connection) -> rusqlite::Result<T>) -> rusqlite::Result<T> {
        let _g = self.lock.lock().unwrap();
        let mut db = self.conn()?;
        f(&mut db)
    }

    pub fn game_profile(&self) -> &'static str {
        if self.sandbox.load(Ordering::Acquire) { "sandbox" } else { "main" }
    }

    pub(crate) fn mode_revision(&self) -> u64 {
        self.mode_revision.load(Ordering::Acquire)
    }

    pub(crate) fn finish_mode_switch(&self) {
        self.mode_revision.fetch_add(1, Ordering::Release);
    }

    pub fn select_game_profile(&self, cfg: &crate::config::Config) -> rusqlite::Result<()> {
        self.select_sandbox(crate::story::profile(cfg) == "sandbox")
    }

    pub(crate) fn select_sandbox(&self, sandbox: bool) -> rusqlite::Result<()> {
        let _g = self.lock.lock().unwrap();
        if sandbox {
            let mut db = Connection::open(self.path.with_extension("sandbox.db"))?;
            if db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? == 0 {
                let tx = db.transaction()?;
                Self::base_tables(&tx)?;
                tx.execute_batch(MIGRATIONS[0])?;
                tx.execute_batch("PRAGMA user_version=1")?;
                tx.commit()?;
            }
            self.attach_story(&db)?;
        }
        self.sandbox.store(sandbox, Ordering::Release);
        Ok(())
    }

    /// Only story has explicit profile keys. Keep its original table so a
    /// room update and its story claim can share one SQLite transaction.
    fn attach_story(&self, db: &Connection) -> rusqlite::Result<()> {
        // SQLite looks up missing tables in attached databases. Fail closed if
        // a sandbox is incomplete, instead of falling through to regular money.
        let valid: bool = db.query_row(
            "SELECT count(*)=10 AND NOT EXISTS(SELECT 1 FROM sqlite_schema WHERE name='story')
             FROM sqlite_schema WHERE type='table' AND name IN
             ('pets','accounts','ledger','inventory','loans','holdings','events','stats','friendship','friendship_daily')",
            [], |r| r.get(0))?;
        if !valid {
            return Err(rusqlite::Error::InvalidQuery);
        }
        db.execute("ATTACH DATABASE ?1 AS shared_story", [self.path.to_string_lossy()])?;
        Ok(())
    }

    fn game_conn(&self) -> rusqlite::Result<Conn> {
        if self.game_profile() == "main" {
            return self.conn();
        }
        let db = Connection::open_with_flags(self.path.with_extension("sandbox.db"), rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        db.busy_timeout(std::time::Duration::from_secs(10))?;
        #[cfg(test)]
        db.execute_batch("PRAGMA synchronous=OFF")?;
        self.attach_story(&db)?;
        Ok(Conn { db: Some(db), home: None })
    }

    fn conn(&self) -> rusqlite::Result<Conn> {
        let home = Some(self.idle.clone());
        if let Some(db) = self.idle.lock().ok().and_then(|mut i| i.take()) {
            return Ok(Conn { db: Some(db), home });
        }
        let c = Connection::open(&self.path)?;
        c.busy_timeout(std::time::Duration::from_secs(10))?;
        // Waiting for the disk at every commit was most of the test suite's time.
        #[cfg(test)]
        c.execute_batch("PRAGMA synchronous=OFF")?;
        Ok(Conn { db: Some(c), home })
    }

    fn init_db(&self) -> rusqlite::Result<()> {
        let _g = self.lock.lock().unwrap();
        let mut db = self.conn()?;
        Self::base_tables(&db)?;
        self.migrate(&mut db)
    }

    fn base_tables(db: &Connection) -> rusqlite::Result<()> {
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS conversations(id INTEGER PRIMARY KEY, started REAL, character TEXT, title TEXT);
             CREATE TABLE IF NOT EXISTS messages(id INTEGER PRIMARY KEY, conversation_id INTEGER, ts REAL, role TEXT, text TEXT);
             CREATE TABLE IF NOT EXISTS facts(id INTEGER PRIMARY KEY, ts REAL, text TEXT, due_date TEXT NULL, kind TEXT DEFAULT 'fact');
             CREATE TABLE IF NOT EXISTS stats(key TEXT PRIMARY KEY, value TEXT);
             CREATE TABLE IF NOT EXISTS friendship(id INTEGER PRIMARY KEY, points INTEGER, last_update TEXT);
             CREATE TABLE IF NOT EXISTS friendship_daily(date TEXT, kind TEXT, count INTEGER, PRIMARY KEY(date, kind));
             CREATE TABLE IF NOT EXISTS focus(date TEXT, minutes INTEGER, count INTEGER);
             CREATE TABLE IF NOT EXISTS cards(id INTEGER PRIMARY KEY AUTOINCREMENT, deck TEXT, front TEXT, back TEXT, box INTEGER DEFAULT 1, due REAL DEFAULT 0.0);
             CREATE TABLE IF NOT EXISTS notes(id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT, color TEXT, x INTEGER, y INTEGER, done INTEGER DEFAULT 0);
             CREATE TABLE IF NOT EXISTS play_sessions(session_id TEXT PRIMARY KEY, game TEXT, mode TEXT, score INTEGER, turns INTEGER, completed INTEGER, awarded INTEGER);
             CREATE TABLE IF NOT EXISTS play_records(game TEXT, mode TEXT, score INTEGER, turns INTEGER, completed INTEGER, rounds INTEGER, completed_rounds INTEGER, PRIMARY KEY(game, mode));
             CREATE TABLE IF NOT EXISTS play_preferences(game TEXT PRIMARY KEY, count INTEGER);
             CREATE TABLE IF NOT EXISTS play_badges(name TEXT PRIMARY KEY);",
        )
    }

    /// Versioned schema steps (`PRAGMA user_version`). Before any step runs, the whole DB and
    /// config.json are copied to `backups/`. Steps run in one transaction; legacy 6.x data stays
    /// untouched so an older version can still read it.
    fn migrate(&self, db: &mut Connection) -> rusqlite::Result<()> {
        let version: usize = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version >= MIGRATIONS.len() {
            return Ok(());
        }
        let has_data: i64 = db.query_row(
            "SELECT (SELECT COUNT(*) FROM stats) + (SELECT COUNT(*) FROM messages) + (SELECT COUNT(*) FROM facts)",
            [], |r| r.get(0))?;
        if version > 0 || has_data > 0 {
            self.backup(db, version);
        }
        let tx = db.transaction()?;
        for step in &MIGRATIONS[version..] {
            tx.execute_batch(step)?;
        }
        if version < 3 {
            split_legacy_room(&tx)?;
        }
        tx.execute_batch(&format!("PRAGMA user_version = {}", MIGRATIONS.len()))?;
        tx.commit()
    }

    fn backup(&self, db: &Connection, version: usize) {
        let Some(dir) = self.path.parent().map(|p| p.join("backups")) else { return };
        let _ = std::fs::create_dir_all(&dir);
        let stamp = Local::now().format("%Y%m%d-%H%M%S");
        let target = dir.join(format!("mochi-v{version}-{stamp}.db"));
        if let Err(e) = db.execute("VACUUM INTO ?1", [target.to_string_lossy()]) {
            crate::app::log_line(&format!("DB backup failed: {e}"));
        }
        let cfg = dir.parent().unwrap().join("config.json");
        let _ = std::fs::copy(&cfg, dir.join(format!("config-v{version}-{stamp}.json")));
        // ponytail: keep the 10 newest backups.
        if let Ok(rd) = std::fs::read_dir(&dir) {
            let mut files: Vec<_> = rd.flatten().map(|e| e.path()).collect();
            files.sort();
            let n = files.len();
            for old in files.into_iter().take(n.saturating_sub(20)) {
                let _ = std::fs::remove_file(old);
            }
        }
    }

    pub fn add_message(&self, role: &str, text: &str, character: &str) {
        let clean = text.trim();
        if clean.is_empty() {
            return;
        }
        let now = now_ts();
        let _g = self.lock.lock().unwrap();
        let Ok(db) = self.conn() else { return };

        let last_conv: Option<(i64, f64)> = db
            .query_row(
                "SELECT id, started FROM conversations ORDER BY started DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .unwrap_or(None);

        let mut conv_id: Option<i64> = None;
        if let Some((cid, started)) = last_conv {
            let last_msg_ts: Option<f64> = db
                .query_row(
                    "SELECT ts FROM messages WHERE conversation_id = ?1 ORDER BY ts DESC LIMIT 1",
                    params![cid],
                    |r| r.get(0),
                )
                .optional()
                .unwrap_or(None);
            let last_activity = last_msg_ts.unwrap_or(started);
            if (now - last_activity) < 1800.0 {
                conv_id = Some(cid);
            }
        }

        let final_cid = if let Some(cid) = conv_id {
            let cur_title: Option<String> = db
                .query_row(
                    "SELECT title FROM conversations WHERE id = ?1",
                    params![cid],
                    |r| r.get(0),
                )
                .optional()
                .unwrap_or(None);
            if cur_title.as_deref() == Some("Neues Gespräch") && role == "user" {
                let short: String = clean.chars().take(40).collect();
                let _ = db.execute(
                    "UPDATE conversations SET title = ?1 WHERE id = ?2",
                    params![short, cid],
                );
            }
            cid
        } else {
            let title: String = if role == "user" {
                clean.chars().take(40).collect()
            } else {
                "Neues Gespräch".to_string()
            };
            if db
                .execute(
                    "INSERT INTO conversations(started, character, title) VALUES (?1, ?2, ?3)",
                    params![now, character, title],
                )
                .is_err()
            {
                return;
            }
            db.last_insert_rowid()
        };

        let _ = db.execute(
            "INSERT INTO messages(conversation_id, ts, role, text) VALUES (?1, ?2, ?3, ?4)",
            params![final_cid, now, role, clean],
        );
    }

    pub fn add_fact(&self, text: &str, due_date: Option<&str>, kind: &str) -> i64 {
        let clean = text.trim();
        let now = now_ts();
        let _g = self.lock.lock().unwrap();
        let Ok(db) = self.conn() else { return 0 };
        if db
            .execute(
                "INSERT INTO facts(ts, text, due_date, kind) VALUES (?1, ?2, ?3, ?4)",
                params![now, clean, due_date, kind],
            )
            .is_err()
        {
            return 0;
        }
        let id = db.last_insert_rowid();
        let _ = db.execute(
            // Observations (learning.*) have their own per-source cap in observe(); they must not
            // push the user's chat facts out of the global cap.
            "DELETE FROM facts WHERE (kind IS NULL OR kind NOT LIKE 'learning.%') AND id NOT IN
             (SELECT id FROM facts WHERE kind IS NULL OR kind NOT LIKE 'learning.%' ORDER BY ts DESC, id DESC LIMIT ?1)",
            params![MAX_FACTS as i64],
        );
        id
    }

    pub fn facts(&self) -> Vec<Fact> {
        let _g = self.lock.lock().unwrap();
        let Ok(db) = self.conn() else {
            return Vec::new();
        };
        let Ok(mut stmt) = db.prepare("SELECT id, ts, text, due_date, kind FROM facts ORDER BY ts DESC") else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map([], |r| {
            Ok(Fact {
                id: r.get(0)?,
                ts: r.get(1)?,
                text: r.get(2)?,
                due_date: r.get(3)?,
                kind: r.get::<_, Option<String>>(4)?.unwrap_or_else(|| "fact".to_string()),
            })
        }) else {
            return Vec::new();
        };
        rows.filter_map(|r| r.ok()).collect()
    }

    /// Long-term memory recall: facts ranked by keyword overlap with `query`,
    /// topped up with the newest facts. ponytail: keyword scoring, embeddings if recall feels off.
    pub fn relevant_facts(&self, cfg: &crate::config::Config, query: &str, limit: usize) -> Vec<String> {
        let all = self.enabled_facts(cfg);
        let kws = keywords(query);
        let mut scored: Vec<(usize, usize)> = all
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let low = f.text.to_lowercase();
                (kws.iter().filter(|k| low.contains(k.as_str())).count(), i)
            })
            .filter(|(n, _)| *n > 0)
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut picked: Vec<usize> = scored.into_iter().map(|(_, i)| i).take(limit).collect();
        for i in 0..all.len() {
            if picked.len() >= limit {
                break;
            }
            if !picked.contains(&i) {
                picked.push(i);
            }
        }
        picked.into_iter().map(|i| all[i].text.clone()).collect()
    }

    /// Store facts the AI extracted, skipping near-duplicates. Returns how many were new.
    pub fn add_facts_dedup(&self, new: &[String]) -> usize {
        let existing: Vec<String> = self.facts().into_iter().map(|f| f.text.to_lowercase()).collect();
        let mut added = 0;
        for f in new {
            let low = f.trim().to_lowercase();
            if low.len() < 4 || existing.iter().any(|e| e.contains(&low) || low.contains(e.as_str())) {
                continue;
            }
            self.add_fact(f.trim(), None, "fact");
            added += 1;
        }
        added
    }

    pub fn relevant_snippets(&self, query: &str, limit: usize) -> Vec<String> {
        let keywords = keywords(query);
        if keywords.is_empty() {
            return Vec::new();
        }
        let now = now_ts();
        let _g = self.lock.lock().unwrap();
        let Ok(db) = self.conn() else {
            return Vec::new();
        };
        let last_conv: Option<(i64, f64)> = db
            .query_row(
                "SELECT id, started FROM conversations ORDER BY started DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .unwrap_or(None);

        let mut current_cid: Option<i64> = None;
        if let Some((cid, started)) = last_conv {
            let last_msg_ts: Option<f64> = db
                .query_row(
                    "SELECT ts FROM messages WHERE conversation_id = ?1 ORDER BY ts DESC LIMIT 1",
                    params![cid],
                    |r| r.get(0),
                )
                .optional()
                .unwrap_or(None);
            if (now - last_msg_ts.unwrap_or(started)) < 1800.0 {
                current_cid = Some(cid);
            }
        }

        let rows: Vec<(String, f64)> = if let Some(cid) = current_cid {
            let Ok(mut stmt) = db.prepare(
                "SELECT text, ts FROM messages WHERE conversation_id != ?1 ORDER BY ts DESC",
            ) else {
                return Vec::new();
            };
            stmt.query_map(params![cid], |r| Ok((r.get(0)?, r.get(1)?)))
                .ok()
                .map(|it| it.filter_map(|r| r.ok()).collect())
                .unwrap_or_default()
        } else {
            let Ok(mut stmt) = db.prepare("SELECT text, ts FROM messages ORDER BY ts DESC") else {
                return Vec::new();
            };
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .ok()
                .map(|it| it.filter_map(|r| r.ok()).collect())
                .unwrap_or_default()
        };

        let mut scored: Vec<(usize, f64, String)> = Vec::new();
        for (msg_text, ts) in rows {
            let low = msg_text.to_lowercase();
            let matches = keywords.iter().filter(|kw| low.contains(kw.as_str())).count();
            if matches > 0 {
                let snip: String = msg_text.chars().take(200).collect();
                scored.push((matches, ts, snip));
            }
        }
        scored.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
        });
        scored.into_iter().take(limit).map(|s| s.2).collect()
    }

    // Chat and learning stay global, including the diary derived from messages.
    fn stat_conn(&self, key: &str) -> rusqlite::Result<Conn> {
        if key.starts_with("diary:") { self.conn() } else { self.game_conn() }
    }

    pub fn get_stat(&self, key: &str) -> Option<String> {
        let _g = self.lock.lock().unwrap();
        let db = self.stat_conn(key).ok()?;
        db.query_row(
            "SELECT value FROM stats WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()
        .unwrap_or(None)
    }

    pub fn all_stats(&self) -> HashMap<String, String> {
        let _g = self.lock.lock().unwrap();
        let mut out = HashMap::new();
        let Ok(db) = self.game_conn() else { return out };
        let sql = if self.game_profile() == "sandbox" {
            "SELECT key,value FROM stats UNION ALL SELECT key,value FROM shared_story.stats WHERE key LIKE 'diary:%'"
        } else {
            "SELECT key,value FROM stats"
        };
        let Ok(mut stmt) = db.prepare(sql) else {
            return out;
        };
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
            for r in rows.flatten() {
                out.insert(r.0, r.1);
            }
        }
        out
    }

    pub fn set_stat(&self, key: &str, value: &str) {
        let _g = self.lock.lock().unwrap();
        if let Ok(db) = self.stat_conn(key) {
            let _ = db.execute(
                "INSERT INTO stats(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            );
        }
    }

    pub fn increment_stat(&self, key: &str, amount: i64) -> i64 {
        let _g = self.lock.lock().unwrap();
        let Ok(db) = self.stat_conn(key) else { return 0 };
        let _ = db.execute(
            "INSERT INTO stats(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = CAST(value AS INTEGER) + excluded.value",
            params![key, amount.to_string()],
        );
        db.query_row(
            "SELECT value FROM stats WHERE key = ?1",
            params![key],
            |r| r.get::<_, String>(0),
        )
        .ok()
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0)
    }

    pub fn get_friendship_points(&self) -> i64 {
        let _g = self.lock.lock().unwrap();
        let Ok(db) = self.game_conn() else { return 0 };
        db.query_row("SELECT points FROM friendship WHERE id = 1", [], |r| r.get(0))
            .optional()
            .unwrap_or(None)
            .unwrap_or(0)
    }

    pub fn set_friendship_points(&self, points: i64) {
        let today = Local::now().format("%Y-%m-%d").to_string();
        let _g = self.lock.lock().unwrap();
        if let Ok(db) = self.game_conn() {
            let _ = db.execute(
                "INSERT INTO friendship(id, points, last_update) VALUES(1, ?1, ?2) ON CONFLICT(id) DO UPDATE SET points = excluded.points, last_update = excluded.last_update",
                params![points, today],
            );
        }
    }

    pub fn award_friendship(&self, kind: &str, date_str: &str, limit: i64, points: i64) -> (i64, i64) {
        let _g = self.lock.lock().unwrap();
        let Ok(mut db) = self.game_conn() else { return (0, 0) };
        let Ok(tx) = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate) else {
            return (0, 0);
        };
        let old: i64 = tx
            .query_row("SELECT points FROM friendship WHERE id = 1", [], |r| r.get(0))
            .optional()
            .unwrap_or(None)
            .unwrap_or(0);
        let count: i64 = tx
            .query_row(
                "SELECT count FROM friendship_daily WHERE date = ?1 AND kind = ?2",
                params![date_str, kind],
                |r| r.get(0),
            )
            .optional()
            .unwrap_or(None)
            .unwrap_or(0);
        if count >= limit {
            let _ = tx.commit();
            return (old, old);
        }
        let new = old + points;
        let _ = tx.execute(
            "INSERT INTO friendship_daily(date, kind, count) VALUES(?1, ?2, 1) ON CONFLICT(date, kind) DO UPDATE SET count = count + 1",
            params![date_str, kind],
        );
        let _ = tx.execute(
            "INSERT INTO friendship(id, points, last_update) VALUES(1, ?1, ?2) ON CONFLICT(id) DO UPDATE SET points = excluded.points, last_update = excluded.last_update",
            params![new, date_str],
        );
        let _ = tx.commit();
        (old, new)
    }

    pub fn claim_achievement(&self, ach_id: &str, stat: &str, target: i64, reward: i64) -> bool {
        let _g = self.lock.lock().unwrap();
        let Ok(mut db) = self.game_conn() else { return false };
        let Ok(tx) = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate) else {
            return false;
        };
        let key = format!("ach_unlocked_{ach_id}");
        let existing: Option<String> = tx
            .query_row("SELECT value FROM stats WHERE key = ?1", params![key], |r| r.get(0))
            .optional()
            .unwrap_or(None);
        if existing.as_deref() == Some("1") {
            return false;
        }
        let _ = tx.execute(
            "INSERT INTO stats(key, value) VALUES(?1, '1') ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key],
        );
        let cur_stat: i64 = tx
            .query_row("SELECT value FROM stats WHERE key = ?1", params![stat], |r| r.get::<_, String>(0))
            .optional()
            .unwrap_or(None)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let progress = cur_stat.max(target);
        let _ = tx.execute(
            "INSERT INTO stats(key, value) VALUES(?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![stat, progress.to_string()],
        );
        let today = Local::now().format("%Y-%m-%d").to_string();
        let _ = tx.execute(
            "INSERT INTO friendship(id, points, last_update) VALUES(1, ?1, ?2) ON CONFLICT(id) DO UPDATE SET points = points + excluded.points, last_update = excluded.last_update",
            params![reward, today],
        );
        tx.commit().is_ok()
    }

    /// Discard in-flight learning after deletion or a consent change.
    pub fn memory_epoch(&self) -> u64 {
        self.epoch.load(Ordering::Acquire)
    }

    pub fn invalidate_memory(&self) {
        self.epoch.fetch_add(1, Ordering::AcqRel);
    }

    pub fn edit_fact(&self, id: i64, text: &str) -> bool {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > 200 {
            return false;
        }
        let _g = self.lock.lock().unwrap();
        self.conn().and_then(|db| db.execute(
            "UPDATE facts SET text = ?1 WHERE id = ?2", params![text, id]
        )).is_ok_and(|n| n == 1)
    }

    pub fn list_notes(&self) -> Vec<StickyNote> {
        let _g = self.lock.lock().unwrap();
        let Ok(db) = self.conn() else { return Vec::new() };
        let Ok(mut stmt) = db.prepare(
            "SELECT id, COALESCE(text,''), COALESCE(color,'yellow'), COALESCE(x,120), COALESCE(y,120), COALESCE(done,0)
             FROM notes ORDER BY id ASC",
        ) else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map([], |r| {
            Ok(StickyNote {
                id: r.get(0)?,
                text: r.get(1)?,
                color: r.get(2)?,
                x: r.get(3)?,
                y: r.get(4)?,
                done: r.get::<_, i64>(5)? != 0,
            })
        }) else {
            return Vec::new();
        };
        rows.filter_map(Result::ok).collect()
    }

    pub fn create_note(&self, text: &str, color: &str, x: i32, y: i32) -> i64 {
        let _g = self.lock.lock().unwrap();
        let Ok(db) = self.conn() else { return 0 };
        if db
            .execute(
                "INSERT INTO notes(text, color, x, y, done) VALUES(?1, ?2, ?3, ?4, 0)",
                params![text.trim(), color, x, y],
            )
            .is_ok()
        {
            db.last_insert_rowid()
        } else {
            0
        }
    }

    pub fn update_note(&self, note: &StickyNote) -> bool {
        let _g = self.lock.lock().unwrap();
        self.conn()
            .and_then(|db| {
                db.execute(
                    "UPDATE notes SET text = ?1, color = ?2, x = ?3, y = ?4, done = ?5 WHERE id = ?6",
                    params![note.text.trim(), note.color, note.x, note.y, i64::from(note.done), note.id],
                )
            })
            .is_ok_and(|n| n == 1)
    }

    pub fn delete_note(&self, id: i64) -> bool {
        let _g = self.lock.lock().unwrap();
        self.conn()
            .and_then(|db| db.execute("DELETE FROM notes WHERE id = ?1", params![id]))
            .is_ok_and(|n| n == 1)
    }

    /// Keep a small number of observations per source. Never save raw window titles.
    pub fn observe(&self, source: &str, text: &str) {
        if text.is_empty() || self.facts().iter().any(|f| f.kind == source && f.text == text) {
            return;
        }
        self.add_fact(text, None, source);
        let _g = self.lock.lock().unwrap();
        if let Ok(db) = self.conn() {
            let _ = db.execute(
                "DELETE FROM facts WHERE kind = ?1 AND id NOT IN
                 (SELECT id FROM facts WHERE kind = ?1 ORDER BY id DESC LIMIT 4)", [source]);
        }
    }

    pub fn enabled_facts(&self, cfg: &crate::config::Config) -> Vec<Fact> {
        self.facts().into_iter().filter(|f| {
            let key = if f.kind.starts_with("learning.") { &f.kind } else { "learning.chat" };
            cfg.get_bool(key, false)
        }).collect()
    }

    pub fn favorite_game(&self, cfg: &crate::config::Config) -> Option<String> {
        if !cfg.get_bool("learning.play", false) {
            return None;
        }
        let _g = self.lock.lock().unwrap();
        self.conn().ok()?.query_row(
            "SELECT game FROM play_preferences WHERE count > 0 ORDER BY count DESC, game LIMIT 1",
            [], |r| r.get(0)
        ).ok()
    }

    /// None means all sources. Play records, badges, care and friendship are independent.
    pub fn erase_learning(&self, source: Option<&str>) -> rusqlite::Result<()> {
        self.invalidate_memory();
        let _g = self.lock.lock().unwrap();
        let mut db = self.conn()?;
        let tx = db.transaction()?;
        if source.is_none() || source == Some("learning.chat") {
            tx.execute_batch("DELETE FROM conversations;
                              DELETE FROM messages;
                              DELETE FROM facts WHERE kind IS NULL OR kind NOT LIKE 'learning.%';
                              DELETE FROM stats WHERE key LIKE 'diary:%';")?;
        }
        if source.is_none() || source == Some("learning.play") {
            tx.execute("DELETE FROM play_preferences", [])?;
        }
        tx.execute("DELETE FROM facts WHERE ?1 IS NULL OR kind = ?1", [source])?;
        tx.commit()?;
        // Deleted chat text must not survive in free pages of the file.
        db.execute_batch("VACUUM;")
    }

    pub fn delete_fact(&self, id: i64) {
        let _g = self.lock.lock().unwrap();
        if let Ok(db) = self.conn() {
            let _ = db.execute("DELETE FROM facts WHERE id = ?1", params![id]);
        }
    }

    pub fn recent_messages(&self, limit: usize) -> Vec<(String, String)> {
        if limit == 0 {
            return Vec::new();
        }
        let _g = self.lock.lock().unwrap();
        let Ok(db) = self.conn() else {
            return Vec::new();
        };
        let fetch_limit = (limit.saturating_mul(6)).max(24) as i64;
        let Ok(mut stmt) = db.prepare(
            "SELECT role, text FROM messages ORDER BY ts DESC, id DESC LIMIT ?1",
        ) else {
            return Vec::new();
        };
        let mut raw: Vec<(String, String)> = stmt
            .query_map(params![fetch_limit], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .ok()
            .map(|it| it.filter_map(|r| r.ok()).collect())
            .unwrap_or_default();
        raw.reverse();

        let mut pairs: Vec<(String, String)> = Vec::new();
        let mut pending_user: Option<String> = None;
        for (role, text) in raw {
            match role.as_str() {
                "user" => {
                    pending_user = Some(text);
                }
                "assistant" => {
                    if let Some(u) = pending_user.take() {
                        pairs.push((u, text));
                    }
                }
                _ => {}
            }
        }
        if pairs.len() > limit {
            pairs.drain(0..(pairs.len() - limit));
        }
        pairs
    }

    pub fn recent_message_log(&self, limit: usize) -> Vec<(f64, String, String)> {
        if limit == 0 {
            return Vec::new();
        }
        let _g = self.lock.lock().unwrap();
        let Ok(db) = self.conn() else {
            return Vec::new();
        };
        let Ok(mut stmt) = db.prepare(
            "SELECT ts, role, text FROM messages ORDER BY ts DESC, id DESC LIMIT ?1",
        ) else {
            return Vec::new();
        };
        let mut rows: Vec<(f64, String, String)> = stmt
            .query_map(params![limit as i64], |r| {
                Ok((
                    r.get::<_, f64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .ok()
            .map(|it| it.filter_map(|r| r.ok()).collect())
            .unwrap_or_default();
        rows.reverse();
        rows
    }

    pub fn export_summary_json(&self) -> String {
        let facts: Vec<serde_json::Value> = self
            .facts()
            .into_iter()
            .map(|f| {
                serde_json::json!({
                    "id": f.id,
                    "ts": f.ts,
                    "text": f.text,
                    "due_date": f.due_date,
                    "kind": f.kind,
                })
            })
            .collect();
        let messages: Vec<serde_json::Value> = self
            .recent_message_log(200)
            .into_iter()
            .map(|(ts, role, text)| {
                serde_json::json!({
                    "ts": ts,
                    "role": role,
                    "text": text,
                })
            })
            .collect();
        let stats = self.all_stats();
        let friendship_points = self.get_friendship_points();

        let payload = serde_json::json!({
            "exported_at": Local::now().to_rfc3339(),
            "friendship_points": friendship_points,
            "facts": facts,
            "messages": messages,
            "stats": stats,
        });
        serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn wipe_everything(&self) {
        let _g = self.lock.lock().unwrap();
        let Ok(mut db) = self.conn() else { return };
        let sandbox = self.path.with_extension("sandbox.db");
        let attached = sandbox.exists() && db.execute("ATTACH DATABASE ?1 AS sandbox", [sandbox.to_string_lossy()]).is_ok();
        if let Ok(tx) = db.transaction() {
            for tbl in [
                "story",
                "messages",
                "conversations",
                "facts",
                "stats",
                "friendship",
                "friendship_daily",
                "focus",
                "cards",
                "notes",
                "plan",
                "nudges",
                "play_sessions",
                "play_records",
                "play_preferences",
                "play_badges",
                "pets",
                "accounts",
                "ledger",
                "inventory",
                "loans",
                "holdings",
                "events",
            ] {
                let _ = tx.execute(&format!("DELETE FROM {tbl}"), []);
                if attached && tbl != "story" {
                    let _ = tx.execute(&format!("DELETE FROM sandbox.{tbl}"), []);
                }
            }
            let _ = tx.commit();
        }
        let _ = db.execute_batch("VACUUM;");
        if attached {
            let _ = db.execute_batch("VACUUM sandbox;");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_sandbox_placement_keeps_coordinates_and_stowed_items_stay_stowed() {
        use crate::game::{ensure_kylie, goals::set_mode, pet};
        let store = crate::game::test_store("legacy_room");
        let cfg = crate::config::Config::load(store.path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        store.with_db(|db| db.execute_batch(r#"
            UPDATE pets SET house='{"migrated":true,"floor":"tiles","furniture":[{"kind":"presse"},{"kind":"posttuer","x":77,"y":88}]}' WHERE id=1;
            INSERT INTO story VALUES ('main','item:presse','furniture'), ('sandbox','item:posttuer','furniture'),
                ('sandbox','item:porto','furniture'), ('main','claim:placed:posttuer','1'), ('main','claim:placed:porto','1');
            PRAGMA user_version=2;"#)).unwrap();
        let store = MemoryStore::open(&store.path).unwrap();
        let main = pet(&store, 1).unwrap().house;
        assert_eq!(main["floor"], "tiles");
        assert_eq!(main["furniture"], serde_json::json!([{"kind":"presse"}]));
        assert!(set_mode(&cfg, &store, "sandbox"));
        assert_eq!(pet(&store, 1).unwrap().house["furniture"], serde_json::json!([{"kind":"posttuer","x":77,"y":88}]));
        for id in ["posttuer", "porto"] {
            let key = format!("claim:placed:{id}");
            assert_eq!(crate::story::Story::new(&store, "sandbox").get(&key).as_deref(), Some("1"));
            assert_eq!(crate::story::Story::new(&store, "main").get(&key), None);
        }
        store.wipe_everything();
        assert!(pet(&store, 1).is_none());
        store.select_sandbox(false).unwrap();
        assert!(pet(&store, 1).is_none());
    }

    #[test]
    fn incomplete_sandbox_does_not_fall_through_to_main() {
        let store = crate::game::test_store("incomplete_sandbox");
        let cfg = crate::config::Config::load(store.path.with_file_name("config.json"));
        let db = Connection::open(store.path.with_extension("sandbox.db")).unwrap();
        db.execute_batch("PRAGMA user_version=1").unwrap();
        assert!(!crate::game::goals::set_mode(&cfg, &store, "sandbox"));
        assert_eq!(crate::game::goals::mode(&cfg), "story");
        assert_eq!(store.game_profile(), "main");
        assert_eq!(crate::game::money::balance(&store, "bank"), 50);
    }

    #[test]
    fn migrating_a_68_db_backs_up_and_converts_once() {
        let dir = std::env::temp_dir().join(format!("dc_mig_{}", format!("{}_{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("mochi.db");
        {
            let db = Connection::open(&path).unwrap();
            db.execute_batch(
                "CREATE TABLE stats(key TEXT PRIMARY KEY, value TEXT);
                 CREATE TABLE facts(id INTEGER PRIMARY KEY, ts REAL, text TEXT, due_date TEXT NULL, kind TEXT DEFAULT 'fact');
                 CREATE TABLE messages(id INTEGER PRIMARY KEY, conversation_id INTEGER, ts REAL, role TEXT, text TEXT);
                 INSERT INTO stats VALUES('treats','40'),('owned:cape','1');
                 INSERT INTO facts(ts,text) VALUES(1,'mag Tee');",
            ).unwrap();
        }
        std::fs::write(dir.join("config.json"), "{}").unwrap();
        for _ in 0..2 {
            let store = MemoryStore::open(&path).unwrap();
            let (cash, bank, cape, legacy, facts_pet): (i64, i64, i64, String, i64) = store.with_db(|db| db.query_row(
                "SELECT (SELECT balance FROM accounts WHERE id='cash:1'), (SELECT balance FROM accounts WHERE id='bank'),
                        (SELECT qty FROM inventory WHERE item='acc:cape'), (SELECT value FROM stats WHERE key='treats'),
                        (SELECT pet_id FROM facts)", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))).unwrap();
            assert_eq!((cash, bank, cape, legacy.as_str(), facts_pet), (65, 50, 1, "40", 1));
        }
        let backups: Vec<_> = std::fs::read_dir(dir.join("backups")).unwrap().flatten().collect();
        assert_eq!(backups.len(), 2, "one DB + one config backup, only for the first open");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn separate_consent_and_erasure_preserve_play_records() {
        let dir = std::env::temp_dir().join(format!("dc_learning_{}", std::process::id()));
        let store = MemoryStore::open(dir.join("mochi.db")).unwrap();
        let cfg = crate::config::Config::load(dir.join("config.json"));
        store.conn().unwrap().execute_batch("INSERT OR REPLACE INTO play_preferences VALUES ('test', 2);
            INSERT OR REPLACE INTO play_records(game,mode,score) VALUES ('test','easy',42);").unwrap();
        let id = store.add_fact("Tea", None, "fact");
        store.add_message("user", "Hi", "cat");
        store.set_stat("diary:today", "test");
        store.observe("learning.apps", "Editor");
        store.set_friendship_points(50);
        assert!(store.edit_fact(id, "Coffee"));
        assert!(!store.edit_fact(id, " "));
        assert!(store.favorite_game(&cfg).is_none());
        assert!(store.enabled_facts(&cfg).is_empty());
        cfg.set_bool("learning.chat", true);
        cfg.set_bool("learning.play", true);
        assert_eq!(store.favorite_game(&cfg).as_deref(), Some("test"));
        assert_eq!(store.relevant_facts(&cfg, "coffee", 5), ["Coffee"]);
        store.erase_learning(Some("learning.chat")).unwrap();
        assert_eq!(store.facts().len(), 1);
        assert_eq!(store.facts()[0].text, "Editor");
        assert!(store.recent_message_log(3).is_empty());
        assert!(store.get_stat("diary:today").is_none());
        store.erase_learning(None).unwrap();
        assert!(store.facts().is_empty());
        assert!(store.favorite_game(&cfg).is_none());
        assert_eq!(store.get_friendship_points(), 50);
        assert_eq!(store.conn().unwrap().query_row("SELECT score FROM play_records WHERE game = 'test'", [], |r| r.get::<_, i64>(0)).unwrap(), 42);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn sqlite_store_facts_cap_friendship_and_wipe() {
        let dir = std::env::temp_dir().join(format!("dc_db_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = MemoryStore::open(dir.join("mochi.db")).unwrap();

        for i in 0..35 {
            store.add_fact(&format!("Fakt {i}"), None, "fact");
        }
        assert_eq!(store.facts().len(), MAX_FACTS);

        let (old, new) = store.award_friendship("chat", "2026-12-14", 2, 1);
        assert_eq!((old, new), (0, 1));
        let (old2, new2) = store.award_friendship("chat", "2026-12-14", 2, 1);
        assert_eq!((old2, new2), (1, 2));
        let (old3, new3) = store.award_friendship("chat", "2026-12-14", 2, 1);
        assert_eq!((old3, new3), (2, 2)); // daily cap enforced

        assert!(store.claim_achievement("gourmet", "treats_given", 25, 75));
        assert!(!store.claim_achievement("gourmet", "treats_given", 25, 75));
        assert_eq!(store.get_friendship_points(), 77);

        store.wipe_everything();
        assert_eq!(store.get_friendship_points(), 0);
        assert!(store.facts().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn recent_messages_delete_fact_and_export_json() {
        let dir = std::env::temp_dir().join(format!("dc_db_ext_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = MemoryStore::open(dir.join("mochi.db")).unwrap();

        let id1 = store.add_fact("Lieblingsessen: Ramen", None, "fact");
        let id2 = store.add_fact("Name: Florian", None, "fact");
        assert_eq!(store.facts().len(), 2);
        store.delete_fact(id1);
        let rem = store.facts();
        assert_eq!(rem.len(), 1);
        assert_eq!(rem[0].id, id2);

        store.add_message("user", "Hallo Kylie!", "cat_mochi");
        store.add_message("assistant", "Miau~ Hallo!", "cat_mochi");
        store.add_message("user", "Wie geht es dir?", "cat_mochi");
        store.add_message("assistant", "Super gut! 🐾", "cat_mochi");

        let pairs = store.recent_messages(5);
        assert_eq!(
            pairs,
            vec![
                ("Hallo Kylie!".to_string(), "Miau~ Hallo!".to_string()),
                ("Wie geht es dir?".to_string(), "Super gut! 🐾".to_string()),
            ]
        );
        let log = store.recent_message_log(10);
        assert_eq!(log.len(), 4);
        assert_eq!(log[0].1, "user");
        assert_eq!(log[3].2, "Super gut! 🐾");

        let json = store.export_summary_json();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["facts"].as_array().unwrap().len(), 1);
        assert_eq!(parsed["messages"].as_array().unwrap().len(), 4);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sticky_notes_crud_persists_text_color_pos_and_done() {
        let store = crate::game::test_store("sticky_notes_crud");
        let id = store.create_note("Tee trinken!", "yellow", 140, 220);
        assert!(id > 0);
        let mut notes = store.list_notes();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].text, "Tee trinken!");
        assert_eq!(notes[0].color, "yellow");
        assert!(!notes[0].done);

        notes[0].text = "Grünen Tee trinken!".into();
        notes[0].color = "mint".into();
        notes[0].x = 300;
        notes[0].y = 400;
        notes[0].done = true;
        assert!(store.update_note(&notes[0]));

        let updated = store.list_notes();
        assert_eq!(updated[0].text, "Grünen Tee trinken!");
        assert_eq!(updated[0].color, "mint");
        assert_eq!((updated[0].x, updated[0].y), (300, 400));
        assert!(updated[0].done);

        assert!(store.delete_note(id));
        assert!(store.list_notes().is_empty());
    }
}
