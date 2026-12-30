//! Taking the save to another PC: one zip with both databases, the settings and the mods.
//!
//! Importing never touches the running save. The file is checked and unpacked into `import/`;
//! the next start swaps it in before anything is opened and keeps the old save in `backups/`.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Value};

use crate::config::Config;
use crate::dialogs::bi;
use crate::memory_store::{MemoryStore, SCHEMA};

const FORMAT: u64 = 1;
pub const EXT: &str = "dcsave";
const DB: &str = "mochi.db";
const SANDBOX: &str = "mochi.sandbox.db";
const CONFIG: &str = "config.json";
const MODS: &str = "mods";
const MANIFEST: &str = "manifest.json";
const MAX_DB: u64 = 1 << 30;
const MAX_JSON: u64 = 8 << 20;

/// Settings that belong to this PC (hardware, screens, paths), hold a private link, or are a
/// consent that has to be given on each PC. They are neither written out nor taken in.
const LOCAL: [&str; 19] = [
    "/save_slots", "/controller",
    "/ai", "/learning", "/lively", "/gfx", "/animations", "/autostart", "/privacy", "/context", "/calendar",
    "/pet/x", "/pet/y", "/furniture/bed_x", "/furniture/bed_y", "/update/last_check",
    "/season_world/custom_wallpapers", "/season_world/monitors", "/season_world/app_blacklist",
];

/// `cfg` with every local setting replaced by the one from `local` (or dropped).
fn with_local(mut cfg: Value, local: &Value) -> Value {
    for path in LOCAL {
        let (parent, key) = path.rsplit_once('/').unwrap_or(("", path));
        if let Some(v) = local.pointer(path) {
            if let (false, Some(top)) = (parent.is_empty(), cfg.as_object_mut()) {
                let section = top.entry(&parent[1..]).or_insert_with(|| json!({}));
                if !section.is_object() {
                    *section = json!({});
                }
            }
            if let Some(o) = cfg.pointer_mut(parent).and_then(Value::as_object_mut) {
                o.insert(key.into(), v.clone());
            }
        } else if let Some(o) = cfg.pointer_mut(parent).and_then(Value::as_object_mut) {
            o.remove(key);
        }
    }
    cfg
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Where a save goes unless the player picks something else.
pub fn default_folder() -> PathBuf {
    if crate::paths::is_test_mode() || std::env::var_os("DESKTOPCAT_DATA_DIR").is_some() {
        return crate::paths::data_dir();
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from);
    home.map(|h| h.join("Documents")).filter(|d| d.is_dir()).unwrap_or_else(crate::paths::data_dir)
}

/// Writes the whole save into `folder` and returns the new file.
pub fn export(cfg: &Config, store: &MemoryStore, folder: &Path) -> Result<PathBuf, String> {
    write_archive(cfg, store, folder, false)
}

pub fn export_world(cfg: &Config, store: &MemoryStore, folder: &Path) -> Result<PathBuf, String> {
    write_archive(cfg, store, folder, true)
}

pub fn slot_dir(store: &MemoryStore) -> PathBuf {
    store.path.with_file_name("save-slots")
}

pub fn save_slot(cfg: &Config, store: &MemoryStore, index: usize) -> Result<PathBuf, String> {
    if !(1..=3).contains(&index) {return Err("Invalid save slot".into());}
    let dir = slot_dir(store);
    let dest = dir.join(format!("slot-{index}.{EXT}"));
    let archive = export(cfg,store,&dir)?;
    fs::rename(&archive,&dest).map_err(|err| {
        let _ = fs::remove_file(archive);
        text(err)
    })?;
    Ok(dest)
}

pub fn daily_files(store: &MemoryStore) -> Vec<PathBuf> {
    let mut list: Vec<_> = fs::read_dir(slot_dir(store)).into_iter().flatten().flatten()
        .map(|e|e.path()).filter(|p|p.file_name().and_then(|n|n.to_str()).is_some_and(|s|{
            s.strip_prefix("daily-").and_then(|n|n.strip_suffix(".dcsave"))
                .is_some_and(|d| d.len()==8 && d.bytes().all(|b|b.is_ascii_digit()))
        })).collect();
    list.sort_unstable_by(|a,b| b.cmp(a));
    list
}

fn daily_save(cfg:&Config,store:&MemoryStore,date:chrono::NaiveDate)->Result<(),String>{
    let dir=slot_dir(store);
    let dest=dir.join(format!("daily-{}.{EXT}",date.format("%Y%m%d")));
    if dest.exists(){return Ok(());}
    let archive=export(cfg,store,&dir)?;
    fs::rename(archive,&dest).map_err(text)?;
    for old in daily_files(store).into_iter().skip(3) {
        if old!=dest {fs::remove_file(old).map_err(text)?;}
    }
    Ok(())
}

pub fn auto_backup(cfg:&Config,store:&std::sync::Arc<MemoryStore>){
    if !cfg.get_bool("save_slots.daily",false) || crate::paths::is_test_mode() {return;}
    let (cfg,store)=(cfg.clone(),store.clone());
    std::thread::spawn(move||{
        if let Err(e)=daily_save(&cfg,&store,chrono::Local::now().date_naive()){
            crate::app::log_line(&format!("Daily backup failed: {e}"));
        }
    });
}

fn write_archive(cfg: &Config, store: &MemoryStore, folder: &Path, world: bool) -> Result<PathBuf, String> {
    let stamp = chrono::Local::now().format("%Y-%m-%d-%H%M%S-%3f");
    let prefix = if world { "DesktopCat-World" } else { "DesktopCat" };
    let target = folder.join(format!("{prefix}-{stamp}.{EXT}"));
    fs::create_dir_all(folder).map_err(text)?;
    let work = folder.join(format!("{prefix}-{:016x}.tmp", rand::random::<u64>()));
    fs::create_dir(&work).map_err(text)?;
    let made = export_into(cfg, store, &work, world).and_then(|zip| fs::rename(zip, &target).map_err(text));
    let _ = fs::remove_dir_all(&work);
    made.map(|_| target)
}

// Only ever called on the snapshots inside the fresh staging directory.
fn world_copy(path: &Path) -> rusqlite::Result<()> {
    let mut db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA secure_delete=ON;")?;
    let tx = db.transaction()?;
    let tables = tx.prepare("SELECT name FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'sqlite_%'")?
        .query_map([], |row| row.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    for name in tables {
        match name.as_str() {
            "pets" | "accounts" | "inventory" | "loans" | "holdings" | "friendship" |
            "friendship_daily" | "play_records" | "play_badges" => continue,
            "stats" => tx.execute_batch("DELETE FROM stats WHERE NOT (
                key GLOB 'village:*' OR key GLOB 'owned:*' OR key GLOB 'achievement:*'
                OR key IN ('treats','hatches','game_mode','discoveries'))")?,
            "story" => tx.execute_batch("DELETE FROM story WHERE NOT (
                key GLOB 'scene:*' OR key GLOB 'solved:*' OR key GLOB 'found:*'
                OR key GLOB 'stamp:*' OR key GLOB 'claim:*' OR key GLOB 'item:*'
                OR key GLOB 'letter:*' OR key GLOB 'pending_letter:*' OR key GLOB 'ev:*'
                OR key GLOB 'evn:*' OR key GLOB 'hint:*' OR key GLOB 'decided:*'
                OR key GLOB 'h[0-9][0-9]_*' OR key GLOB 't[0-9][0-9]_*'
                OR key IN ('intro_skipped','sf18_ende','foto_fest','migration:room'))")?,
            _ => tx.execute_batch(&format!("DELETE FROM \"{}\"", name.replace('"', "\"\"")))?,
        }
    }
    tx.execute_batch("DELETE FROM sqlite_sequence")?;
    tx.commit()?;
    db.execute_batch("VACUUM")
}

fn world_settings(cfg: &Config) -> Value {
    let mut out = json!({});
    for (group, key) in [
        ("pet","name"), ("pet","character"), ("pet","is_at_home"),
        ("game","mode"), ("game","speed"), ("game","start_as_egg"),
        ("fun","worn"), ("season_world","theme"), ("season_world","mode"),
        ("care","hunger"), ("care","happiness"), ("care","last_updated"),
    ] {
        if let Some(value) = cfg.get_value(&format!("{group}.{key}")).filter(|v| !v.is_object() && !v.is_array()) {
            out[group][key] = value;
        }
    }
    out
}

fn export_into(cfg: &Config, store: &MemoryStore, work: &Path, world: bool) -> Result<PathBuf, String> {
    // A copy of the database at one moment; the app keeps running.
    store
        .with_main_db(|db| db.execute("VACUUM INTO ?1", [work.join(DB).to_string_lossy()]))
        .map_err(text)?;
    let sandbox = store.path.with_extension("sandbox.db");
    let has_sandbox = sandbox.is_file();
    if has_sandbox {
        let db = Connection::open(&sandbox).map_err(text)?;
        db.busy_timeout(std::time::Duration::from_secs(10)).map_err(text)?;
        db.execute("VACUUM INTO ?1", [work.join(SANDBOX).to_string_lossy()]).map_err(text)?;
    }
    if world {
        world_copy(&work.join(DB)).map_err(text)?;
        if has_sandbox { world_copy(&work.join(SANDBOX)).map_err(text)?; }
    }
    let manifest = json!({"format": FORMAT, "app": "DesktopCat", "version": crate::version::VERSION, "schema": SCHEMA, "sandbox": has_sandbox, "world_only": world});
    fs::write(work.join(MANIFEST), manifest.to_string()).map_err(text)?;
    let settings = if world { world_settings(cfg) } else { with_local(cfg.snapshot(), &json!({})) };
    fs::write(work.join(CONFIG), settings.to_string()).map_err(text)?;

    let path = work.join("save.zip");
    let mut zip = zip::ZipWriter::new(File::create(&path).map_err(text)?);
    let opt = zip::write::SimpleFileOptions::default().large_file(true);
    let mut names = vec![MANIFEST.to_string(), CONFIG.into(), DB.into()];
    if has_sandbox {
        names.push(SANDBOX.into());
    }
    for name in names {
        zip.start_file(&name, opt).map_err(text)?;
        std::io::copy(&mut File::open(work.join(&name)).map_err(text)?, &mut zip).map_err(text)?;
    }
    let mods = if world { &[][..] } else { crate::mods::all().mods.as_slice() };
    for m in mods {
        for name in &m.files {
            // A picture deleted since the start is no reason to lose the whole save.
            let Ok(bytes) = fs::read(crate::mods::folder().join(&m.id).join(name)) else { continue };
            zip.start_file(format!("{MODS}/{}/{name}", m.id), opt).map_err(text)?;
            zip.write_all(&bytes).map_err(text)?;
        }
    }
    zip.finish().map_err(text)?.sync_all().map_err(text)?;
    Ok(path)
}

/// Checks a copy that came from somewhere else: a sound database of ours, nothing newer, no code in it.
fn check_db(path: &Path, tables: &[&str]) -> Result<(), String> {
    let broken = || bi("Die Datenbank im Spielstand ist beschädigt.", "The database in this save is damaged.").to_string();
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|_| broken())?;
    db.execute_batch("PRAGMA trusted_schema=OFF").map_err(|_| broken())?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(|_| broken())?;
    if version > SCHEMA as i64 {
        return Err(newer());
    }
    let odd: i64 = db
        .query_row("SELECT count(*) FROM sqlite_schema WHERE type NOT IN ('table','index') OR sql LIKE 'CREATE VIRTUAL%'", [], |r| r.get(0))
        .map_err(|_| broken())?;
    let sound: String = db.query_row("PRAGMA integrity_check", [], |r| r.get(0)).map_err(|_| broken())?;
    let all = tables.iter().all(|t| {
        db.query_row("SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?1", [t], |_| Ok(())).is_ok()
    });
    if version < 1 || odd > 0 || sound != "ok" || !all {
        return Err(broken());
    }
    Ok(())
}

fn newer() -> String {
    bi(
        "Dieser Spielstand kommt aus einer neueren Version. Bitte aktualisiere Desktop Cat zuerst.",
        "This save comes from a newer version. Please update Desktop Cat first.",
    )
    .into()
}

/// Checks `file` and lays it ready for the next start. The running save stays as it is.
pub fn stage(cfg: &Config, file: &Path, data: &Path) -> Result<(), String> {
    let tmp = data.join("import.tmp");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).map_err(text)?;
    let ready = data.join("import");
    let done = unpack(cfg, file, &tmp).and_then(|_| {
        let _ = fs::remove_dir_all(&ready);
        fs::rename(&tmp, &ready).map_err(text)
    });
    let _ = fs::remove_dir_all(&tmp);
    done
}

fn unpack(cfg: &Config, file: &Path, tmp: &Path) -> Result<(), String> {
    let foreign = || bi("Das ist kein Spielstand von Desktop Cat.", "This is not a Desktop Cat save.").to_string();
    let mut zip = zip::ZipArchive::new(File::open(file).map_err(text)?).map_err(|_| foreign())?;
    // Only these names are ever read, so an entry can't point anywhere else.
    let mut take = |name: &str, max: u64| -> Result<Option<()>, String> {
        let Ok(entry) = zip.by_name(name) else { return Ok(None) };
        let mut out = File::create(tmp.join(name)).map_err(text)?;
        let n = std::io::copy(&mut entry.take(max + 1), &mut out).map_err(|_| foreign())?;
        if n > max {
            return Err(foreign());
        }
        out.flush().and_then(|_| out.sync_all()).map_err(text)?;
        Ok(Some(()))
    };
    take(MANIFEST, MAX_JSON)?.ok_or_else(foreign)?;
    let read = |name: &str| fs::read_to_string(tmp.join(name)).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).filter(Value::is_object);
    let manifest = read(MANIFEST).filter(|m| m["app"] == "DesktopCat").ok_or_else(foreign)?;
    if manifest["format"].as_u64().is_none_or(|f| f > FORMAT) || manifest["schema"].as_u64().is_none_or(|s| s > SCHEMA as u64) {
        return Err(newer());
    }
    take(CONFIG, MAX_JSON)?.ok_or_else(foreign)?;
    take(DB, MAX_DB)?.ok_or_else(foreign)?;
    let own = read(CONFIG).ok_or_else(foreign)?;
    check_db(&tmp.join(DB), &["stats", "facts", "messages", "pets", "accounts", "inventory"])?;
    if manifest["sandbox"] == true {
        take(SANDBOX, MAX_DB)?.ok_or_else(foreign)?;
        check_db(&tmp.join(SANDBOX), &["stats", "pets", "accounts", "ledger", "inventory", "loans", "holdings", "events"])?;
    }
    drop(take);
    unpack_mods(&mut zip, tmp)?;
    fs::write(tmp.join(CONFIG), with_local(own, &cfg.snapshot()).to_string()).map_err(text)
}

/// Mods from the save: only names we would write ourselves, and only mods that load.
fn unpack_mods(zip: &mut zip::ZipArchive<File>, tmp: &Path) -> Result<(), String> {
    let names: Vec<String> = zip.file_names().filter(|n| n.starts_with(MODS)).map(str::to_string).take(4000).collect();
    for name in names {
        let parts: Vec<&str> = name.split('/').collect();
        let [_, id, file] = parts[..] else { continue };
        if !crate::mods::plain(id) || !(file == crate::mods::MANIFEST || crate::mods::picture_name(file)) {
            continue;
        }
        let dir = tmp.join(MODS).join(id);
        fs::create_dir_all(&dir).map_err(text)?;
        let entry = zip.by_name(&name).map_err(text)?;
        let mut out = File::create(dir.join(file)).map_err(text)?;
        // Larger than a mod file may be: cut off here, turned away by the check below.
        std::io::copy(&mut entry.take(MAX_JSON), &mut out).map_err(text)?;
    }
    for (id, _) in crate::mods::load(&tmp.join(MODS)).rejected {
        let _ = fs::remove_dir_all(tmp.join(MODS).join(id));
    }
    Ok(())
}

/// The player changed their mind before restarting.
pub fn discard(data: &Path) {
    let _ = fs::remove_dir_all(data.join("import"));
}

/// At the start, before settings and database are opened. None: nothing was waiting.
pub fn apply_pending(data: &Path) -> Option<Result<(), String>> {
    let ready = data.join("import");
    if !ready.join(MANIFEST).is_file() {
        return None;
    }
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let old = data.join("backups").join(format!("before-import-{stamp}"));
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let result = swap(data, &ready, &old, &mut moved);
    if result.is_err() {
        // Put everything back in reverse order: the old save goes on as if nothing had happened.
        for (from, to) in moved.iter().rev() {
            let _ = fs::rename(to, from);
        }
    }
    // Also after a failure: the player still has the file, and a start must never be stuck on it.
    let _ = fs::remove_dir_all(&ready);
    Some(result)
}

/// What Kylie says about it after the restart.
pub fn outcome(result: &Result<(), String>) -> &'static str {
    match result {
        Ok(()) => bi("Umgezogen! Hier ist alles, was wir zusammen erlebt haben. 📦", "Moved in! Everything we’ve been through is here. 📦"),
        Err(_) => bi("Der andere Spielstand ließ sich nicht einsetzen. Deiner ist unverändert da.", "The other save couldn’t be put in place. Yours is still here, unchanged."),
    }
}

/// Starts the program again; the new one waits until this one has let go of the save.
pub fn relaunch() -> bool {
    std::env::current_exe().is_ok_and(|exe| std::process::Command::new(exe).env("DESKTOPCAT_AFTER_UPDATE", "1").spawn().is_ok())
}

fn swap(data: &Path, ready: &Path, old: &Path, moved: &mut Vec<(PathBuf, PathBuf)>) -> Result<(), String> {
    fs::create_dir_all(old).map_err(text)?;
    let manifest: Value = serde_json::from_str(&fs::read_to_string(ready.join(MANIFEST)).map_err(text)?).map_err(text)?;
    let mut go = |from: PathBuf, to: PathBuf| -> Result<(), String> {
        // The program that restarted us may need a moment to let go (32 = still open elsewhere).
        let mut tries = if cfg!(test) { 1 } else { 40 };
        while let Err(e) = fs::rename(&from, &to) {
            tries -= 1;
            if tries == 0 || e.raw_os_error() != Some(32) {
                return Err(format!("{}: {e}", from.display()));
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        moved.push((from, to));
        Ok(())
    };
    for m in fs::read_dir(ready.join(MODS)).into_iter().flatten().flatten() {
        let now = data.join(MODS).join(m.file_name());
        fs::create_dir_all(data.join(MODS)).map_err(text)?;
        if now.exists() {
            fs::create_dir_all(old.join(MODS)).map_err(text)?;
            go(now.clone(), old.join(MODS).join(m.file_name()))?;
        }
        go(m.path(), now)?;
    }
    // The main database comes last: as long as it still waits, an interrupted swap simply goes on.
    for name in [SANDBOX, CONFIG, DB] {
        let (new, now) = (ready.join(name), data.join(name));
        let waiting = new.is_file();
        if !waiting && !(name == SANDBOX && manifest["sandbox"] != true) {
            continue; // already in place
        }
        for side in ["", "-wal", "-shm", "-journal"] {
            let file = data.join(format!("{name}{side}"));
            if file.is_file() {
                go(file, old.join(format!("{name}{side}")))?;
            }
        }
        if waiting {
            go(new, now)?;
        }
    }
    Ok(())
}

/// Windows' own file picker, on its own thread so the dialog window keeps drawing.
#[cfg(target_os = "windows")]
pub fn pick_file(tx: std::sync::mpsc::Sender<PathBuf>) {
    use windows::core::w;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{Common::COMDLG_FILTERSPEC, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
    std::thread::spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
            return;
        }
        let pick = || -> windows::core::Result<PathBuf> {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Desktop Cat"), pszSpec: w!("*.dcsave") }])?;
            d.Show(None)?;
            let name = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = PathBuf::from(name.to_string().unwrap_or_default());
            CoTaskMemFree(Some(name.0 as _));
            Ok(path)
        };
        if let Ok(path) = pick() {
            let _ = tx.send(path);
        }
        CoUninitialize();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dc_transfer_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn save(d: &Path) -> (Config, MemoryStore) {
        (Config::load(d.join(CONFIG)), MemoryStore::open(d.join(DB)).unwrap())
    }

    fn zip_of(d: &Path, files: &[(&str, &[u8])]) -> PathBuf {
        let p = d.join("made.dcsave");
        let mut z = zip::ZipWriter::new(File::create(&p).unwrap());
        for (name, bytes) in files {
            z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(bytes).unwrap();
        }
        z.finish().unwrap();
        p
    }

    #[test]
    fn slots_and_daily_rotation_do_not_replace_live_save() {
        let root=dir("slots");
        let (cfg,store)=save(&root);
        store.set_stat("treats","9");
        let first=save_slot(&cfg,&store,1).unwrap();
        store.set_stat("treats","17");
        let second=save_slot(&cfg,&store,2).unwrap();
        assert_ne!(first,second);
        for day in [1,2,3,4,4] {
            daily_save(&cfg,&store,chrono::NaiveDate::from_ymd_opt(2026,1,day).unwrap()).unwrap();
        }
        assert_eq!(daily_files(&store).len(),3);
        assert!(daily_files(&store)[0].ends_with("daily-20260104.dcsave"));
        assert!(second.is_file());
        stage(&cfg,&first,&root).unwrap();
        assert_eq!(store.get_stat("treats").as_deref(),Some("17"));
        let imported=MemoryStore::open(root.join("import").join(DB)).unwrap();
        assert_eq!(imported.get_stat("treats").as_deref(),Some("9"));
    }

    #[test]
    fn world_export_scrubs_both_copies_and_preserves_live_data() {
        let a = dir("world");
        let (cfg, store) = save(&a);
        let marker = "PRIVATE_8844";
        cfg.set_str("pet.user_name", marker);
        cfg.set_str("ai.model", marker);
        cfg.set_str("calendar.url", marker);
        cfg.set_str("pet.name", "Kylie");
        store.add_fact(marker, None, "fact");
        store.with_main_db(|db| db.execute_batch("
            INSERT INTO plan(kind,title) VALUES('own','PRIVATE_8844');
            INSERT INTO story VALUES('main','future_letter','PRIVATE_8844'),('main','scene:H01','done');
        ")).unwrap();
        for sandbox in [true, false] {
            store.select_sandbox(sandbox).unwrap();
            store.with_db(|db| db.execute_batch("
                INSERT INTO messages(text) VALUES('PRIVATE_8844');
                INSERT INTO cards(front) VALUES('PRIVATE_8844');
                INSERT INTO notes(text) VALUES('PRIVATE_8844');
                INSERT INTO stats VALUES('diary:test','PRIVATE_8844');
                UPDATE accounts SET balance=123 WHERE id='bank';
            ")).unwrap();
        }
        let file = export_world(&cfg, &store, &a).unwrap();
        let mut zip = zip::ZipArchive::new(File::open(&file).unwrap()).unwrap();
        assert_eq!(zip.len(), 4);
        for i in 0..zip.len() {
            let mut raw = Vec::new();
            zip.by_index(i).unwrap().read_to_end(&mut raw).unwrap();
            assert!(!raw.windows(marker.len()).any(|s| s == marker.as_bytes()));
        }
        assert!(store.facts().iter().any(|f| f.text == marker));
        assert_eq!(cfg.get_str("pet.user_name", ""), marker);
        let b = dir("world-arrival");
        let (dest, old) = save(&b);
        drop(old);
        stage(&dest, &file, &b).unwrap();
        apply_pending(&b).unwrap().unwrap();
        let (_, imported) = save(&b);
        assert!(crate::story::Story::new(&imported, "main").done("H01"));
        for sandbox in [false, true] {
            imported.select_sandbox(sandbox).unwrap();
            assert_eq!(crate::game::money::balance(&imported, "bank"), 123);
        }
    }

    #[test]
    fn a_save_moves_to_another_pc_and_the_old_one_is_kept() {
        let (a, b) = (dir("a"), dir("b"));
        let (cfg, store) = save(&a);
        cfg.set_str("pet.user_name", "Reise");
        cfg.set_str("calendar.url", "https://example.invalid/geheim");
        cfg.set_str("ai.local_model_path", "Z:/modell.gguf");
        cfg.set_bool("learning.screen", true);
        store.add_fact("mag Zimtschnecken", None, "fact");
        store.select_sandbox(true).unwrap();
        store.select_sandbox(false).unwrap();
        let file = export(&cfg, &store, &a).unwrap();
        let mut raw = String::new();
        zip::ZipArchive::new(File::open(&file).unwrap()).unwrap().by_name(CONFIG).unwrap().read_to_string(&mut raw).unwrap();
        assert!(!raw.contains("geheim") && !raw.contains("gguf") && !raw.contains("autostart"), "{raw}");

        let (old_cfg, old_store) = save(&b);
        old_cfg.set_str("ai.local_model_path", "C:/hier.gguf");
        old_cfg.set_i64("pet.x", 77);
        old_cfg.save();
        old_store.add_fact("alter Stand", None, "fact");
        stage(&old_cfg, &file, &b).unwrap();
        assert!(old_store.facts().iter().any(|f| f.text == "alter Stand"), "untouched until the restart");
        drop(old_store);
        assert_eq!(apply_pending(&b), Some(Ok(())));
        assert_eq!(apply_pending(&b), None, "once");
        let (cfg, store) = save(&b);
        assert_eq!(cfg.get_str("pet.user_name", ""), "Reise");
        let mods = crate::mods::load(&b.join(MODS));
        assert!(mods.rejected.is_empty() && mods.mods.len() == crate::mods::all().mods.len() && !mods.mods.is_empty());
        assert_eq!(cfg.get_str("ai.local_model_path", ""), "C:/hier.gguf");
        assert_eq!(cfg.get_i64("pet.x", 0), 77);
        assert!(!cfg.get_bool("learning.screen", true), "consent is never imported");
        let facts = store.facts();
        assert!(facts.iter().any(|f| f.text == "mag Zimtschnecken") && facts.iter().all(|f| f.text != "alter Stand"));
        assert!(b.join(SANDBOX).is_file());
        store.select_sandbox(true).unwrap();
        let kept = fs::read_dir(b.join("backups")).unwrap().flatten().find(|e| e.file_name().to_string_lossy().starts_with("before-import")).unwrap();
        let kept = MemoryStore::open(kept.path().join(DB)).unwrap();
        assert!(kept.facts().iter().any(|f| f.text == "alter Stand"));
    }

    #[test]
    #[ignore = "moves the file DESKTOPCAT_QA_SAVE into the test profile DESKTOPCAT_DATA_DIR"]
    fn a_real_save_moves_in() {
        let data = PathBuf::from(std::env::var_os("DESKTOPCAT_DATA_DIR").expect("a test profile"));
        let file = PathBuf::from(std::env::var_os("DESKTOPCAT_QA_SAVE").expect("a .dcsave file"));
        stage(&Config::load(data.join(CONFIG)), &file, &data).unwrap();
        assert_eq!(apply_pending(&data), Some(Ok(())));
    }

    #[test]
    fn foreign_newer_and_broken_files_are_refused() {
        let d = dir("bad");
        let (cfg, store) = save(&d);
        store.add_fact("bleibt", None, "fact");
        let noise = d.join("noise.dcsave");
        fs::write(&noise, [7u8; 4000]).unwrap();
        let man = |schema: usize, format: u64| json!({"app": "DesktopCat", "format": format, "schema": schema, "sandbox": false}).to_string();
        let good = fs::read(export(&cfg, &store, &d).map(|p| {
            let mut z = zip::ZipArchive::new(File::open(p).unwrap()).unwrap();
            let mut v = Vec::new();
            z.by_name(DB).unwrap().read_to_end(&mut v).unwrap();
            fs::write(d.join("good.db"), v).unwrap();
            d.join("good.db")
        }).unwrap()).unwrap();
        let evil = d.join("evil.db");
        fs::write(&evil, &good).unwrap();
        Connection::open(&evil).unwrap().execute_batch("CREATE TRIGGER t AFTER INSERT ON facts BEGIN DELETE FROM facts; END;").unwrap();
        let evil = fs::read(evil).unwrap();
        let future = d.join("future.db");
        fs::write(&future, &good).unwrap();
        Connection::open(&future).unwrap().execute_batch("PRAGMA user_version=99").unwrap();
        let future = fs::read(future).unwrap();
        let cut = &good[..good.len() / 2];
        let ok = man(SCHEMA, FORMAT);
        let refused: Vec<Vec<(&str, &[u8])>> = vec![
            vec![(MANIFEST, b"{}")],
            vec![(MANIFEST, ok.as_bytes()), (CONFIG, b"{}")],
            vec![(MANIFEST, ok.as_bytes()), (CONFIG, b"[1]"), (DB, &good)],
            vec![(MANIFEST, ok.as_bytes()), (CONFIG, b"{}"), (DB, b"kein sqlite")],
            vec![(MANIFEST, ok.as_bytes()), (CONFIG, b"{}"), (DB, cut)],
            vec![(MANIFEST, ok.as_bytes()), (CONFIG, b"{}"), (DB, &evil)],
            vec![(MANIFEST, ok.as_bytes()), (CONFIG, b"{}"), (DB, &future)],
        ];
        assert!(stage(&cfg, &noise, &d).is_err());
        for files in refused {
            assert!(stage(&cfg, &zip_of(&d, &files), &d).is_err(), "{:?}", files.iter().map(|f| f.0).collect::<Vec<_>>());
            assert!(!d.join("import").exists() && !d.join("import.tmp").exists());
        }
        for (schema, format) in [(SCHEMA + 1, FORMAT), (SCHEMA, FORMAT + 1)] {
            assert_eq!(stage(&cfg, &zip_of(&d, &[(MANIFEST, man(schema, format).as_bytes())]), &d), Err(newer()));
        }
        // The same parts, unspoiled and next to an entry that points outside, are fine.
        let fine = zip_of(&d, &[(MANIFEST, ok.as_bytes()), (CONFIG, b"{}"), (DB, &good), ("../weg.txt", b"x")]);
        stage(&cfg, &fine, &d).unwrap();
        drop(store);
        assert!(!d.parent().unwrap().join("weg.txt").exists());
        assert_eq!(apply_pending(&d), Some(Ok(())));
        assert!(MemoryStore::open(d.join(DB)).unwrap().facts().iter().any(|f| f.text == "bleibt"));
    }

    #[test]
    fn a_blocked_swap_leaves_the_old_save_alone() {
        let d = dir("blocked");
        let (cfg, store) = save(&d);
        store.add_fact("bleibt", None, "fact");
        let file = export(&cfg, &store, &d).unwrap();
        stage(&cfg, &file, &d).unwrap();
        // A folder in the place of the staged settings can't be moved over the old file's name twice.
        fs::remove_file(d.join("import").join(DB)).unwrap();
        fs::write(d.join("import").join(MANIFEST), "kaputt").unwrap();
        assert!(matches!(apply_pending(&d), Some(Err(_))));
        assert!(MemoryStore::open(d.join(DB)).unwrap().facts().iter().any(|f| f.text == "bleibt"));
        assert!(d.join(CONFIG).is_file() && !d.join("import").exists());
    }
}
