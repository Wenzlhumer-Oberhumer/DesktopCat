//! Mods (8.3): furniture, animals and stories from other players, as pure data.
//!
//! One folder per mod in `mods/`: a `mod.json` and PNG pictures. Nothing in it is ever run, and
//! nothing reaches past the mod: story keys, scenes and puzzles live under `mod:<id>:`, a mod
//! can't pay rewards, set game events or read the player's story. Read once per start.
//! docs/mods.md explains the format; `examples/mods/teestunde` is a complete one.

use crate::dialogs::bi;
use crate::game::shop::{Item, Kind};
use crate::sprites::custom::CustomChar;
use crate::story::{Puzzle, Scene, StepKind, Text};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tiny_skia::Pixmap;

pub const MANIFEST: &str = "mod.json";
const FORMAT: u64 = 1;
const MAX_MODS: usize = 50;
const MAX_JSON: u64 = 512 * 1024;
const MAX_PNG: u64 = 2 * 1024 * 1024;
/// Largest picture side in pixels, checked before anything is unpacked.
const MAX_SIDE: u32 = 1024;
/// What a mod may ask about besides its own keys.
const FACTS: [&str; 2] = ["lang", "night"];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: u64,
    name: Text,
    #[serde(default)]
    author: String,
    #[serde(default)]
    about: Text,
    #[serde(default)]
    furniture: Vec<Piece>,
    #[serde(default)]
    animals: Vec<Animal>,
    #[serde(default)]
    story: Vec<Chapter>,
    #[serde(default)]
    puzzles: Vec<Puzzle>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Piece {
    id: String,
    name: Text,
    price: i64,
    image: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Animal {
    name: Text,
    code: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Chapter {
    id: String,
    title: Text,
    #[serde(default)]
    unlock: Option<String>,
    steps: Vec<crate::story::Step>,
}

pub struct Mod {
    pub id: String,
    pub name: Text,
    pub author: String,
    pub about: Text,
    pub items: Vec<(Item, Pixmap)>,
    pub animals: Vec<(Text, CustomChar)>,
    pub scenes: Vec<Scene>,
    puzzles: Vec<Puzzle>,
    /// Every file that belongs to it, for the save file.
    pub files: Vec<String>,
}

#[derive(Default)]
pub struct Loaded {
    pub mods: Vec<Mod>,
    /// (folder, why it stayed outside)
    pub rejected: Vec<(String, String)>,
}

pub fn folder() -> PathBuf {
    if cfg!(test) {
        // Tests play with the shipped example, never with the player's own mods.
        Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/mods")
    } else {
        crate::paths::data_dir().join("mods")
    }
}

pub fn all() -> &'static Loaded {
    static ALL: OnceLock<Loaded> = OnceLock::new();
    ALL.get_or_init(|| load(&folder()))
}

pub fn load(dir: &Path) -> Loaded {
    let mut out = Loaded::default();
    let Ok(list) = std::fs::read_dir(dir) else { return out };
    let mut names: Vec<String> = list
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();
    for name in names {
        if out.mods.len() >= MAX_MODS {
            out.rejected.push((name, bi("Zu viele Mods.", "Too many mods.").into()));
            continue;
        }
        match read(dir, &name) {
            Ok(m) => out.mods.push(m),
            Err(e) => {
                crate::app::log_line(&format!("mod {name} not loaded: {e}"));
                out.rejected.push((name, e));
            }
        }
    }
    out
}

/// Lower case letters, digits, `_` and `-`: safe as a file name and inside a story key.
pub fn plain(s: &str) -> bool {
    (1..=40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// A picture name we would open: no folders, no dots besides the ending.
pub fn picture_name(s: &str) -> bool {
    s.strip_suffix(".png").is_some_and(plain)
}

fn file(path: &Path, max: u64) -> Result<Vec<u8>, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let meta = std::fs::symlink_metadata(path).map_err(|_| format!("{name}: {}", bi("fehlt", "is missing")))?;
    if !meta.is_file() || meta.len() > max {
        return Err(format!("{name}: {}", bi("zu groß oder keine Datei", "too large or not a file")));
    }
    std::fs::read(path).map_err(|e| format!("{name}: {e}"))
}

fn picture(path: &Path) -> Result<Pixmap, String> {
    let bytes = file(path, MAX_PNG)?;
    let bad = || format!("{}: {}", path.file_name().unwrap_or_default().to_string_lossy(), bi("kein PNG bis 1024 × 1024", "not a PNG up to 1024 × 1024"));
    // Width and height stand right behind the signature: look before unpacking.
    let side = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let ok = bytes.starts_with(b"\x89PNG\r\n\x1a\n") && [side(16), side(20)].iter().all(|s| s.is_some_and(|s| (1..=MAX_SIDE).contains(&s)));
    if !ok {
        return Err(bad());
    }
    Pixmap::decode_png(&bytes).map_err(|_| bad())
}

pub fn read(dir: &Path, id: &str) -> Result<Mod, String> {
    if !plain(id) {
        return Err(bi("Der Ordnername darf nur a–z, 0–9, _ und - enthalten.", "The folder name may only contain a–z, 0–9, _ and -.").into());
    }
    let dir = dir.join(id);
    let m: Manifest = serde_json::from_slice(&file(&dir.join(MANIFEST), MAX_JSON)?).map_err(|e| format!("{MANIFEST}: {e}"))?;
    if m.format > FORMAT {
        return Err(bi("Braucht eine neuere Version von Desktop Cat.", "Needs a newer version of Desktop Cat.").into());
    }
    text(&m.name, 60)?;
    if m.furniture.len() > 60 || m.animals.len() > 60 || m.story.len() > 60 || m.puzzles.len() > 60 {
        return Err(bi("Höchstens 60 Möbel, Tiere, Kapitel und Rätsel.", "At most 60 pieces, animals, chapters and puzzles.").into());
    }
    let mut files = vec![MANIFEST.to_string()];
    let mut items: Vec<(Item, Pixmap)> = Vec::new();
    for p in &m.furniture {
        let full = format!("mod:{id}:{}", p.id);
        if !plain(&p.id) || !picture_name(&p.image) || !(1..=999).contains(&p.price) || items.iter().any(|(i, _)| i.id == full) {
            return Err(format!("furniture {}: {}", p.id, bi("id, image oder price (1–999) passt nicht", "id, image or price (1–999) does not fit")));
        }
        text(&p.name, 40)?;
        let pic = picture(&dir.join(&p.image))?;
        if !files.contains(&p.image) {
            files.push(p.image.clone());
        }
        // Items live as long as the program (shop::item hands out &'static), read once per start.
        let keep = |s: &str| -> &'static str { Box::leak(s.to_string().into_boxed_str()) };
        items.push((Item { id: keep(&full), de: keep(p.name.get(false)), en: keep(p.name.get(true)), icon: "🧩", price: p.price, kind: Kind::Furniture, effect: (0.0, 0.0), months: &[] }, pic));
    }
    let mut animals = Vec::new();
    for a in m.animals {
        text(&a.name, 40)?;
        let look = CustomChar::from_code(&a.code).ok_or_else(|| format!("{}: {}", a.name.de, bi("ungültiger Tier-Code", "invalid animal code")))?;
        animals.push((a.name, look));
    }
    let scenes = m.story.into_iter().map(|c| chapter(id, c, &m.puzzles)).collect::<Result<Vec<_>, _>>()?;
    if scenes.iter().enumerate().any(|(i, s)| scenes[..i].iter().any(|o| o.id == s.id)) {
        return Err(bi("Zwei Kapitel haben dieselbe id.", "Two chapters share an id.").into());
    }
    let puzzles = m.puzzles.into_iter().map(|p| puzzle(id, p)).collect::<Result<Vec<_>, _>>()?;
    Ok(Mod { id: id.into(), name: m.name, author: m.author.chars().take(60).collect(), about: Text { de: cut(&m.about.de), en: cut(&m.about.en) }, items, animals, scenes, puzzles, files })
}

fn cut(s: &str) -> String {
    s.chars().take(400).collect()
}

fn text(t: &Text, max: usize) -> Result<(), String> {
    let ok = !t.de.trim().is_empty() && t.de.chars().count() <= max && t.en.chars().count() <= max;
    ok.then_some(()).ok_or_else(|| format!("„{}“: {} {max}", t.de.chars().take(30).collect::<String>(), bi("deutscher Text fehlt oder ist länger als", "German text is missing or longer than")))
}

fn own(id: &str, key: &str) -> Result<String, String> {
    plain(key).then(|| format!("mod:{id}:{key}")).ok_or_else(|| format!("„{key}“: {}", bi("nur a–z, 0–9, _ und -", "only a–z, 0–9, _ and -")))
}

/// Every name in a condition becomes one of the mod's own.
fn cond(id: &str, expr: &str) -> Result<String, String> {
    let atoms = expr.split('&').map(|t| {
        let t = t.trim();
        let (not, a) = t.strip_prefix('!').map_or(("", t), |a| ("!", a.trim()));
        for kind in ["done:", "solved:"] {
            if let Some(x) = a.strip_prefix(kind) {
                return Ok(format!("{not}{kind}{}", own(id, x)?));
            }
        }
        let at = a.find(['=', '>']).unwrap_or(a.len());
        let (key, rest) = (a[..at].trim(), &a[at..]);
        Ok(if FACTS.contains(&key) { format!("{not}{a}") } else { format!("{not}{}{rest}", own(id, key)?) })
    });
    Ok(atoms.collect::<Result<Vec<_>, String>>()?.join(" & "))
}

fn chapter(id: &str, c: Chapter, puzzles: &[Puzzle]) -> Result<Scene, String> {
    let at = |e: String| format!("story {}: {e}", c.id);
    text(&c.title, 80).map_err(at)?;
    if c.steps.is_empty() || c.steps.len() > 300 {
        return Err(at(bi("1 bis 300 Schritte", "1 to 300 steps").into()));
    }
    let mut steps = c.steps;
    for s in &mut steps {
        step(id, s, puzzles).map_err(at)?;
    }
    let unlock = c.unlock.as_deref().map(|u| cond(id, u)).transpose().map_err(at)?;
    Ok(Scene { id: own(id, &c.id)?, thread: format!("mod:{id}"), title: c.title, unlock, trigger: None, steps })
}

fn step(id: &str, s: &mut crate::story::Step, puzzles: &[Puzzle]) -> Result<(), String> {
    if let Some(w) = &s.when {
        s.when = Some(cond(id, w)?);
    }
    s.companion = false;
    match &mut s.kind {
        StepKind::Dir { text: t } | StepKind::Note { text: t } => text(t, 2000),
        StepKind::Say { who, name, text: t } => {
            text(name.as_ref().unwrap_or(&Text { de: who.clone(), en: String::new() }), 40)?;
            text(t, 2000)
        }
        StepKind::Choice { key, prompt, opts, .. } => {
            *key = own(id, key)?;
            if let Some(p) = prompt {
                text(p, 400)?;
            }
            if opts.is_empty() || opts.len() > 8 {
                return Err(bi("1 bis 8 Antworten", "1 to 8 options").into());
            }
            for o in opts {
                own(id, &o.v)?;
                text(&o.label, 120)?;
                o.echo = None;
                for r in &mut o.reply {
                    if !matches!(r.kind, StepKind::Dir { .. } | StepKind::Say { .. } | StepKind::Note { .. }) {
                        return Err(bi("reply darf nur dir, say und note enthalten", "reply may only contain dir, say and note").into());
                    }
                    step(id, r, puzzles)?;
                }
            }
            Ok(())
        }
        StepKind::Puzzle { id: p } => {
            if !puzzles.iter().any(|x| x.id == *p) {
                return Err(format!("puzzle „{p}“: {}", bi("fehlt", "is missing")));
            }
            *p = own(id, p)?;
            Ok(())
        }
        StepKind::Action { id: a, label, event: None, done, secret: None } => {
            *a = own(id, a)?;
            if let Some(d) = done {
                text(d, 400)?;
            }
            text(label, 60)
        }
        StepKind::Set { key, .. } | StepKind::Inc { key } => {
            *key = own(id, key)?;
            Ok(())
        }
        StepKind::Action { .. } | StepKind::Reward { .. } => Err(bi("Belohnungen, Spielereignisse und Geheimnisse gibt es in Mods nicht", "mods can’t use rewards, game events or secrets").into()),
    }
}

/// Only kinds whose data is simple enough to check here; a mod puzzle always has a way through.
fn puzzle(id: &str, mut p: Puzzle) -> Result<Puzzle, String> {
    let bad = |why: &str| format!("puzzle {}: {why}", p.id);
    let d = &p.hard.data;
    let texts = |v: &serde_json::Value| serde_json::from_value::<Vec<Text>>(v.clone()).ok().filter(|t| (1..=12).contains(&t.len()) && t.iter().all(|t| text(t, 120).is_ok())).map(|t| t.len());
    let fits = |v: &serde_json::Value, n: usize| v.as_array().is_some_and(|a| !a.is_empty() && a.iter().all(|i| i.as_u64().is_some_and(|i| (i as usize) < n)));
    let words = |v: &serde_json::Value| v.as_array().is_some_and(|a| !a.is_empty() && a.iter().all(|w| w.as_str().is_some_and(|w| w.chars().any(char::is_alphanumeric))));
    let ok = match p.hard.kind.as_str() {
        "pick" => texts(&d["opts"]).is_some_and(|n| fits(&d["answer"], n)),
        "order" => texts(&d["items"]).is_some_and(|n| d["answers"].as_array().is_some_and(|all| !all.is_empty() && all.iter().all(|a| {
            let mut seen: Vec<u64> = a.as_array().map(|a| a.iter().filter_map(|i| i.as_u64()).collect()).unwrap_or_default();
            seen.sort_unstable();
            seen == (0..n as u64).collect::<Vec<_>>()
        }))),
        "text" => serde_json::from_value::<Text>(d["shown"].clone()).is_ok() && words(&d["answers"]) && (d.get("answers_en").is_none() || words(&d["answers_en"])),
        _ => return Err(bad(bi("nur pick, order und text", "only pick, order and text"))),
    };
    let easy = p.easy.as_ref().is_none_or(|e| text(&e.q, 1000).is_ok() && e.opts.len() <= 8 && e.answer < e.opts.len() && e.opts.iter().all(|o| text(o, 120).is_ok()));
    if !ok || !easy || p.hints.len() > 6 || text(&p.solution, 2000).is_err() {
        return Err(bad(bi("Antwort, Hinweise oder solution passen nicht", "answer, hints or solution do not fit")));
    }
    text(&p.hard.q, 1000).map_err(|e| bad(&e))?;
    p.id = own(id, &p.id)?;
    Ok(p)
}

// ---------- what the game asks ----------

pub fn items() -> impl Iterator<Item = &'static (Item, Pixmap)> {
    all().mods.iter().flat_map(|m| &m.items)
}

pub fn item(id: &str) -> Option<&'static (Item, Pixmap)> {
    if !id.starts_with("mod:") {
        return None;
    }
    items().find(|(i, _)| i.id == id)
}

/// The chapters of the mod behind a story thread.
pub fn scenes_of(thread: &str) -> Option<&'static Vec<Scene>> {
    let id = thread.strip_prefix("mod:")?;
    all().mods.iter().find(|m| m.id == id).map(|m| &m.scenes)
}

pub fn find_puzzle(id: &str) -> Option<&'static Puzzle> {
    if !id.starts_with("mod:") {
        return None;
    }
    all().mods.iter().flat_map(|m| &m.puzzles).find(|p| p.id == id)
}

// ---------- the example ----------

const EXAMPLE: [(&str, &[u8]); 2] = [
    (MANIFEST, include_bytes!("../examples/mods/teestunde/mod.json")),
    ("teewagen.png", include_bytes!("../examples/mods/teestunde/teewagen.png")),
];

/// Lays the example and the guide into `mods/`. An existing one is the player's by now and stays.
pub fn write_example(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join("ANLEITUNG.md"), include_str!("../docs/mods.md"))?;
    let to = dir.join("teestunde");
    if to.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(&to)?;
    EXAMPLE.iter().try_for_each(|(name, bytes)| std::fs::write(to.join(name), bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story::Story;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dc_mods_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_example_loads_as_it_ships() {
        let d = dir("example");
        write_example(&d).unwrap();
        let l = load(&d);
        assert!(l.rejected.is_empty(), "{:?}", l.rejected);
        let m = &l.mods[0];
        assert!(!m.items.is_empty() && !m.animals.is_empty() && m.scenes.len() >= 2 && !m.puzzles.is_empty());
        let listed: Vec<&str> = EXAMPLE.iter().map(|e| e.0).collect();
        assert_eq!(m.files, listed, "every file of the example is shipped");
        // Both languages everywhere: it is what people copy from.
        assert!(!m.name.en.is_empty() && m.scenes.iter().all(|s| !s.title.en.is_empty()));
    }

    /// One change to a small valid mod; the word must appear in the reason (or it loads).
    #[test]
    fn a_mod_can_not_reach_past_itself() {
        let d = dir("bad");
        let good = r#"{"format":1,"name":{"de":"Probe"},"story":[{"id":"a","title":{"de":"A"},"steps":[STEP]}]PIECE}"#;
        let png = tiny_skia::Pixmap::new(4, 4).unwrap().encode_png().unwrap();
        let mut huge = png.clone();
        huge[16..20].copy_from_slice(&60_000u32.to_be_bytes());
        let try_mod = |n: usize, step: &str, piece: &str| {
            let id = format!("m{n}");
            let m = d.join(&id);
            std::fs::create_dir_all(&m).unwrap();
            std::fs::write(m.join("ok.png"), &png).unwrap();
            std::fs::write(m.join("huge.png"), &huge).unwrap();
            std::fs::write(m.join(MANIFEST), good.replace("STEP", step).replace("PIECE", piece)).unwrap();
            read(&d, &id).map(|_| ())
        };
        let say = r#"{"t":"dir","de":"Hallo"}"#;
        let piece = |id: &str, price: i64, image: &str| format!(r#","furniture":[{{"id":"{id}","name":{{"de":"X"}},"price":{price},"image":"{image}"}}]"#);
        assert_eq!(try_mod(0, say, &piece("x", 5, "ok.png")), Ok(()));
        let bad = [
            (r#"{"t":"reward","id":"kylie","kind":"item","de":"Geld"}"#, String::new()),
            (r#"{"t":"action","id":"a","de":"X","event":"shop_first_open"}"#, String::new()),
            (r#"{"t":"set","key":"scene:H12","v":"done"}"#, String::new()),
            (r#"{"t":"puzzle","id":"H13CODE"}"#, String::new()),
            (r#"{"t":"dir","de":"X","when":"found:G01"}"#, String::new()),
            (r#"{"t":"run","cmd":"calc"}"#, String::new()),
            (say, piece("x", 0, "ok.png")),
            (say, piece("x", 5, "../ok.png")),
            (say, piece("x", 5, "huge.png")),
            (say, piece("x", 5, "fehlt.png")),
            (say, piece("X:Y", 5, "ok.png")),
            (say, r#","script":"x""#.into()),
            (say, r#","animals":[{"name":{"de":"K"},"code":"DCAT2:kylie:123456.123456.123456:none:123456:"}]"#.into()),
            (say, r#","puzzles":[{"id":"p","hard":{"q":{"de":"?"},"kind":"pick","data":{"opts":[{"de":"a"}],"answer":[3]}},"solution":{"de":"a"}}]"#.into()),
        ];
        for (i, (step, piece)) in bad.iter().enumerate() {
            assert!(try_mod(i + 1, step, piece).is_err(), "{step} {piece}");
        }
        assert!(read(&d, "../bad").is_err());
        assert_eq!(cond("m", "!mut>=2 & lang=en & done:a").unwrap(), "!mod:m:mut>=2 & lang=en & done:mod:m:a");
    }

    #[test]
    fn a_mod_story_is_played_to_its_end_in_its_own_corner() {
        let store = crate::game::test_store("mod_story");
        let st = Story::new(&store, "main");
        for m in &all().mods {
            for s in &m.scenes {
                assert!(st.available(s), "{}", s.id);
                let mut at = st.begin(s);
                while let Some(i) = at {
                    at = match &s.steps[i].kind {
                        StepKind::Choice { key, opts, .. } => st.confirm_choice(s, i, key, &opts[0].v).unwrap(),
                        StepKind::Puzzle { id } => {
                            assert!(crate::story::book().puzzle(id).is_some());
                            assert!(st.mark_solved(id, "together"));
                            st.confirm(s, i)
                        }
                        _ => st.confirm(s, i),
                    };
                }
                assert!(st.done(&s.id) && !st.available(s));
            }
        }
        let keys: Vec<String> = st.keys_with_prefix("").into_iter().map(|(k, _)| k).collect();
        assert!(!keys.is_empty());
        for k in keys {
            assert!(k.contains("mod:"), "{k} is not the mod's");
        }
    }
}
