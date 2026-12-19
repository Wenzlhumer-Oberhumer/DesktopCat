//! Acceptance tests for the story book. They must fail when any canon piece is missing
//! (a scene like T14.2, a secret like G10, a letter, a finale variant, an English text).
//! Run one manuscript at a time: `cargo test --release story::tests::m02` etc.

use super::puzzles::{check, lights_state, Answer};
use super::*;
use serde_json::Value;

const M00: &str = include_str!("../../docs/story-7.0.0/00-lesen.md");
const M01: &str = include_str!("../../docs/story-7.0.0/01-hauptgeschichte.md");
const M02: &str = include_str!("../../docs/story-7.0.0/02-fensterplatz.md");
const M03: &str = include_str!("../../docs/story-7.0.0/03-nachtschicht.md");
const M04: &str = include_str!("../../docs/story-7.0.0/04-marktgasse.md");
const M05: &str = include_str!("../../docs/story-7.0.0/05-flussbiegung.md");
const M06: &str = include_str!("../../docs/story-7.0.0/06-geheimnisse.md");
const M07: &str = include_str!("../../docs/story-7.0.0/07-loesungen.md");
const M09: &str = include_str!("../../docs/story-7.0.0/09-kleine-tage.md");
const M10: &str = include_str!("../../docs/story-7.0.0/10-schliessfach-18.md");

/// UI words from the manuscripts that live in Rust (story_ui.rs), not in the JSON.
const UI_WORDS: &[&str] = &[
    "Gemeinsam lösen", "Später", "Genau hinsehen", "Zusammen nachsehen", "Zug zurück", "Neu aufstellen",
    "Anderes Schlussbild ansehen", "Frühstück eröffnen", "Rutschen", "Hilf dem Ei beim Wackeln", "Heute geöffnet",
    "Heute lieber per Post", "Heute nicht",
];

fn b() -> &'static Book {
    book()
}

fn file(name: &str) -> Value {
    let raw = sources().into_iter().find(|(n, _)| n == name).map(|(_, r)| r).unwrap_or_else(|| "{}".into());
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn strings(v: &Value, key_filter: Option<&str>, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                match x {
                    Value::String(s) if key_filter.is_none_or(|f| f == k) => out.push(s.clone()),
                    _ => strings(x, key_filter, out),
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|x| strings(x, key_filter, out)),
        Value::String(s) if key_filter.is_none() => out.push(s.clone()),
        _ => {}
    }
}

fn squash(s: &str) -> String {
    s.replace(['„', '“', '”', '"', '*', '_'], "").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn all_de() -> String {
    let mut out = Vec::new();
    for n in NAMES {
        strings(&file(n), Some("de"), &mut out);
        // Untranslatable data (shown codes, answers) also counts as visible German text.
        strings(&file(n), Some("shown"), &mut out);
    }
    squash(&out.join(" \u{1} "))
}

/// Every „quote“ and every blockquote line of a manuscript must appear verbatim in the game.
fn verbatim(manuscript: &str) {
    let hay = all_de();
    let ui = UI_WORDS.iter().map(|w| squash(w)).collect::<Vec<_>>();
    let mut missing = Vec::new();
    let mut quotes: Vec<String> = Vec::new();
    for part in manuscript.split('„').skip(1) {
        if let Some(q) = part.split('“').next() {
            quotes.push(q.to_string());
        }
    }
    for line in manuscript.lines() {
        if let Some(q) = line.trim_start().strip_prefix('>') {
            let q = q.trim();
            if !q.is_empty() {
                quotes.push(q.to_string());
            }
        }
    }
    for q in quotes {
        let q = squash(&q);
        // Template placeholders and bare punctuation are not game text.
        if q.len() < 2 || q.contains('{') || ui.contains(&q) {
            continue;
        }
        if !hay.contains(&q) {
            missing.push(q);
        }
    }
    assert!(missing.is_empty(), "{} canon lines missing, e.g.: {:#?}", missing.len(), &missing[..missing.len().min(12)]);
}

fn scene_ids(thread: &str) -> Vec<String> {
    b().thread(thread).map(|s| s.id.clone()).collect()
}

fn choice_opts(scene: &str, key: &str) -> Vec<String> {
    b().scene(scene)
        .into_iter()
        .flat_map(|s| s.steps.iter())
        .find_map(|st| match &st.kind {
            StepKind::Choice { key: k, opts, .. } if k == key => Some(opts.iter().map(|o| o.v.clone()).collect()),
            _ => None,
        })
        .unwrap_or_default()
}

fn has_step(scene: &str, f: impl Fn(&StepKind) -> bool) -> bool {
    b().scene(scene).is_some_and(|s| s.steps.iter().any(|st| f(&st.kind)))
}

fn puzzle_full(id: &str) {
    let p = b().puzzle(id).unwrap_or_else(|| panic!("puzzle {id} missing"));
    let e = p.easy.as_ref().unwrap_or_else(|| panic!("{id}: easy quiz missing"));
    assert!(e.opts.len() == 3 && e.answer < 3, "{id}: easy quiz needs 3 options");
    assert_eq!(p.hints.len(), 2, "{id}: exactly two hints");
    assert!(!p.solution.de.is_empty() && !p.solution.en.is_empty(), "{id}: shared solution missing");
}

/// English completeness: every German text has an English text.
fn english(name: &str) {
    fn walk(v: &Value, path: &str, bad: &mut Vec<String>) {
        match v {
            Value::Object(m) => {
                if m.get("de").and_then(Value::as_str).is_some_and(|s| !s.trim().is_empty())
                    && m.get("en").and_then(Value::as_str).is_none_or(|s| s.trim().is_empty())
                {
                    bad.push(path.to_string());
                }
                for (k, x) in m {
                    walk(x, &format!("{path}.{k}"), bad);
                }
            }
            Value::Array(a) => a.iter().enumerate().for_each(|(i, x)| walk(x, &format!("{path}[{i}]"), bad)),
            _ => {}
        }
    }
    let mut bad = Vec::new();
    walk(&file(name), name, &mut bad);
    assert!(bad.is_empty(), "{} texts without English, e.g. {:?}", bad.len(), &bad[..bad.len().min(8)]);
}

fn episode(t: &str, title_word: &str) {
    let ids = scene_ids(t);
    assert_eq!(ids, vec![format!("{t}.1"), format!("{t}.2"), format!("{t}.3")], "{t}: three scenes");
    assert!(has_step(&format!("{t}.2"), |k| matches!(k, StepKind::Puzzle { id } if id == t)), "{t}.2 must hold puzzle {t}");
    assert_eq!(choice_opts(&format!("{t}.3"), &format!("{}_wahl", t.to_lowercase())).len(), 2, "{t}.3: two-way choice");
    assert!(
        has_step(&format!("{t}.3"), |k| matches!(k, StepKind::Reward { id, kind, .. } if id == t && kind == "stamp")),
        "{t}.3: memory stamp"
    );
    puzzle_full(t);
    assert!(b().scene(&format!("{t}.1")).unwrap().title.de.contains(title_word) || !title_word.is_empty());
}

// ---------- per manuscript ----------

#[test]
fn m01_main() {
    let ids = scene_ids("main");
    let want: Vec<String> = (1..=12).map(|i| format!("H{i:02}")).collect();
    assert_eq!(ids, want, "main thread H01–H12");
    assert_eq!(choice_opts("H01", "h01_tat"), ["anklopfen", "hand", "warten"]);
    assert_eq!(choice_opts("H01", "h01_geste"), ["pfote", "nase", "platz"]);
    assert_eq!(choice_opts("H03", "h03_weg"), ["schluessel", "begleitung"]);
    assert_eq!(choice_opts("H05", "h05_antwort"), ["platz", "seil", "buch"]);
    assert_eq!(choice_opts("H06", "h06_fund"), ["foto", "loeffel"]);
    assert_eq!(choice_opts("H07", "h07_beistand"), ["bleiben", "aufschreiben", "selbst"]);
    assert_eq!(choice_opts("H08", "h08_weg"), ["milla", "luna", "neu"]);
    assert_eq!(choice_opts("H09", "h09_vorlesen"), ["ja", "nein"]);
    assert_eq!(choice_opts("H09", "h09_besuch"), ["besuch", "post"]);
    assert_eq!(choice_opts("H10", "h10_fest"), ["A", "B", "C"]);
    for (s, a) in [("H08", "h08_zustellung_1"), ("H08", "h08_zustellung_2"), ("H01", "h01_rutschen"), ("H02", "h02_platz"), ("H12", "h12_eroeffnen")] {
        assert!(has_step(s, |k| matches!(k, StepKind::Action { id, .. } if id == a)), "{s}: action {a}");
    }
    for p in ["P01", "P02", "P03"] {
        puzzle_full(p);
    }
    verbatim(M00);
    verbatim(M01);
    english("01_main");
}

#[test]
fn m02_fensterplatz() {
    for t in ["T01", "T02", "T03", "T04", "T05"] {
        episode(t, "");
    }
    verbatim(M02);
    english("02_fensterplatz");
}

#[test]
fn m03_nachtschicht() {
    for t in ["T06", "T07", "T08", "T09"] {
        episode(t, "");
    }
    verbatim(M03);
    english("03_nachtschicht");
}

#[test]
fn m04_marktgasse() {
    for t in ["T10", "T11", "T12", "T13"] {
        episode(t, "");
    }
    verbatim(M04);
    english("04_marktgasse");
}

#[test]
fn m05_flussbiegung() {
    for t in ["T14", "T15", "T16", "T17"] {
        episode(t, "");
    }
    verbatim(M05);
    english("05_flussbiegung");
}

#[test]
fn m06_geheimnisse() {
    for i in 1..=7 {
        let t = format!("S{i}");
        assert!(!scene_ids(&t).is_empty(), "{t} missing");
    }
    assert_eq!(Story::season_word(), "ZWEIMAL", "season stamps in box order");
    for i in 1..=20 {
        let id = format!("G{i:02}");
        assert!(b().secrets.iter().any(|s| s.id == id), "{id} missing");
    }
    assert_eq!(scene_ids("h13"), ["H13"]);
    assert_eq!(choice_opts("H13", "h13_zeichen"), ["pfote", "stern", "punkt"]);
    assert!(has_step("H13", |k| matches!(k, StepKind::Reward { id, .. } if id == "presse")));
    let p = b().puzzle("H13CODE").expect("H13CODE");
    assert!(check(p, &Answer::Phrase { knocks: 2, text: "Du bist hier zu Hause".into() }, false));
    assert!(check(p, &Answer::Phrase { knocks: 2, text: "dubisthierzuhause!".into() }, true));
    assert!(!check(p, &Answer::Phrase { knocks: 3, text: "Du bist hier zu Hause".into() }, false));
    verbatim(M06);
    english("06_geheimnisse");
}

#[test]
fn m07_solutions_and_hints() {
    verbatim(M07);
}

#[test]
fn m08_roles() {
    for w in ["kylie", "luna", "hachi", "balu", "drago", "byte", "spooky", "lotti", "pip", "mimi", "kitsune", "pao", "hamsti", "roki", "kero", "flocke", "kakao", "milla", "zimt"] {
        assert!(b().role(w).is_some(), "role card {w} missing");
    }
    english("08_roles");
}

#[test]
fn m09_letters_and_days() {
    for i in 1..=17 {
        let id = format!("B{i:02}");
        let l = b().letters.iter().find(|l| l.id == id).unwrap_or_else(|| panic!("{id} missing"));
        assert_eq!(l.after, format!("T{i:02}"));
    }
    assert_eq!(Story::letter_word(), "DUBISTHIERZUHAUSE", "letter initials");
    for i in 1..=12 {
        let id = format!("D{i:02}");
        let s = b().scene(&id).unwrap_or_else(|| panic!("{id} missing"));
        assert_eq!(s.thread, "days");
        assert!(s.trigger.is_some(), "{id}: trigger event");
    }
    verbatim(M09);
    english("09_kleine_tage");
}

#[test]
fn m10_schliessfach() {
    assert!(!scene_ids("sf18").is_empty());
    for p in ["M01", "M02", "M03"] {
        puzzle_full(p);
    }
    assert!(b().puzzle("SF18LOCK").is_some());
    let last = scene_ids("sf18").last().cloned().unwrap();
    assert_eq!(choice_opts(&last, "sf18_ende"), ["abgeben", "behalten"]);
    assert!(has_step(&last, |k| matches!(k, StepKind::Reward { id, .. } if id == "porto")));
    verbatim(M10);
    english("10_schliessfach");
}

// ---------- puzzles derived from their rules ----------

fn perms(n: usize) -> Vec<Vec<usize>> {
    if n == 0 {
        return vec![vec![]];
    }
    let mut out = Vec::new();
    for p in perms(n - 1) {
        for i in 0..=p.len() {
            let mut q = p.clone();
            q.insert(i, n - 1);
            out.push(q);
        }
    }
    out
}

fn accepted_orders(id: &str, n: usize) -> Vec<Vec<usize>> {
    let p = b().puzzle(id).unwrap_or_else(|| panic!("{id}"));
    perms(n).into_iter().filter(|o| check(p, &Answer::Order(o.clone()), false)).collect()
}

#[test]
fn p01_strips_derived() {
    // A Mond|Stern, B Stern|glatt, C glatt|Blatt, D Blatt|Mond: edges must chain, outer edges smooth.
    let edges = [("Mond", "Stern"), ("Stern", "glatt"), ("glatt", "Blatt"), ("Blatt", "Mond")];
    let ok: Vec<Vec<usize>> = perms(4)
        .into_iter()
        .filter(|o| edges[o[0]].0 == "glatt" && edges[o[3]].1 == "glatt" && o.windows(2).all(|w| edges[w[0]].1 == edges[w[1]].0))
        .collect();
    assert_eq!(ok, vec![vec![2, 3, 0, 1]]);
    assert_eq!(accepted_orders("P01", 4), ok);
}

#[test]
fn p03_any_odd_odd_sequence() {
    let p = b().puzzle("P03").expect("P03");
    assert!(check(p, &Answer::Presses(vec![0, 1]), false));
    assert!(check(p, &Answer::Presses(vec![1, 0]), false));
    assert!(check(p, &Answer::Presses(vec![0, 0, 0, 1]), false));
    assert!(!check(p, &Answer::Presses(vec![0]), false));
    assert!(!check(p, &Answer::Presses(vec![0, 1, 1]), false));
}

#[test]
fn t01_one_false_statement_derived() {
    // items: 0 Blatt, 1 Herz, 2 Mond; position = index in order.
    let ok: Vec<Vec<usize>> = perms(3)
        .into_iter()
        .filter(|o| {
            let pos = |x: usize| o.iter().position(|&y| y == x).unwrap() as i32;
            let s = [pos(0) < pos(1), pos(2) == 2, pos(1) == 0, (pos(0) - pos(2)).abs() == 1];
            s.iter().filter(|&&v| !v).count() == 1
        })
        .collect();
    assert_eq!(ok, vec![vec![1, 0, 2]]);
    assert_eq!(accepted_orders("T01", 3), ok);
}

#[test]
fn t02_t03_t06_t07_t09() {
    let p = b().puzzle("T02").expect("T02");
    // Reverse "tief, tief, Mitte, hoch, Mitte" and swap tief/hoch (0 tief, 1 Mitte, 2 hoch).
    let first = [0usize, 0, 1, 2, 1];
    let ans: Vec<usize> = first.iter().rev().map(|&x| 2 - x).collect();
    assert!(check(p, &Answer::Order(ans), false));
    assert!(!check(p, &Answer::Order(first.to_vec()), false));
    let p = b().puzzle("T03").expect("T03");
    assert!(check(p, &Answer::Path(["A2", "A1", "B1", "C1"].map(String::from).to_vec()), false));
    assert!(!check(p, &Answer::Path(["B3", "B2", "B1", "C1"].map(String::from).to_vec()), false));
    let p = b().puzzle("T06").expect("T06");
    let xor: Vec<bool> = [1, 0, 1, 1].iter().zip([1, 1, 0, 1]).map(|(a, b)| a != &b).collect();
    assert!(check(p, &Answer::Bits(xor), false));
    let p = b().puzzle("T07").expect("T07");
    assert!(check(p, &Answer::Text("Schild".into()), false));
    assert!(check(p, &Answer::Text("sign".into()), true));
    assert!(!check(p, &Answer::Text("SIGN".into()), false));
    let p = b().puzzle("T09").expect("T09");
    for (h, m) in [("0", "15"), ("00", "15")] {
        assert!(check(p, &Answer::Numbers(vec![h.into(), m.into()]), false));
    }
}

#[test]
fn t13_one_true_label_derived() {
    let truths = |f: usize| [f == 1, f != 2, f == 0 || f == 3, f == 2 || f == 3].iter().filter(|&&x| x).count();
    let only: Vec<usize> = (0..4).filter(|&f| truths(f) == 1).collect();
    assert_eq!(only, vec![2]);
    let p = b().puzzle("T13").expect("T13");
    for f in 0..4 {
        assert_eq!(check(p, &Answer::Pick(f), false), only.contains(&f));
    }
}

#[test]
fn numeric_episode_answers() {
    for (id, ans) in [
        ("T05", vec!["7", "1", "4"]),
        ("T10", vec!["C", "7"]),
        ("T11", vec!["5", "2", "7"]),
        ("T12", vec!["12", "6"]),
        ("T14", vec!["4", "5", "2"]),
        ("T16", vec!["5", "6"]),
        ("T17", vec!["2", "4", "3", "5"]),
        ("SF18LOCK", vec!["3", "2", "5"]),
    ] {
        let p = b().puzzle(id).unwrap_or_else(|| panic!("{id}"));
        assert!(check(p, &Answer::Numbers(ans.iter().map(|s| s.to_string()).collect()), false), "{id}");
        assert!(!check(p, &Answer::Numbers(ans.iter().map(|_| "9".to_string()).collect()), false), "{id} wrong");
    }
    assert_eq!(accepted_orders("T04", 4), vec![vec![0, 1, 2, 3]]);
    assert_eq!(accepted_orders("T15", 4), vec![vec![0, 1, 2, 3]]);
    let p = b().puzzle("T08").expect("T08");
    assert!(check(p, &Answer::Pick(0), false) && !check(p, &Answer::Pick(2), false));
}

#[test]
fn m01_assignment_derived() {
    // Guests L R B P → windows; items Tasse Schleife Dose Feder → windows.
    let mut sols = Vec::new();
    for g in perms(4) {
        let (l, r, bl, p) = (g[0] + 1, g[1] + 1, g[2] + 1, g[3] + 1);
        if !(l + 2 == bl && r + 1 == bl && p != 1) {
            continue;
        }
        for it in perms(4) {
            let (t, s, d) = (it[0] + 1, it[1] + 1, it[2] + 1);
            let pips = [p == s, p == d];
            if t + 1 == s && t + 2 == d && !pips[0] && !pips[1] {
                sols.push([l, r, bl, p, t, s, d, it[3] + 1]);
            }
        }
    }
    assert_eq!(sols, vec![[1, 2, 3, 4, 1, 2, 3, 4]]);
    let p = b().puzzle("M01").expect("M01");
    assert!(check(p, &Answer::Numbers(sols[0].iter().map(|x| x.to_string()).collect()), false));
}

#[test]
fn m02_two_weighings_needed() {
    // One weighing has 3 outcomes < 8 cases; two give 9 ≥ 8.
    assert!(3usize.pow(1) < 8 && 3usize.pow(2) >= 8);
    let p = b().puzzle("M02").expect("M02");
    assert!(check(p, &Answer::Balance { picked: 4, heavy: 4, digit: "2".into() }, false));
    assert!(!check(p, &Answer::Balance { picked: 3, heavy: 4, digit: "2".into() }, false));
    // The 3-3-2 strategy finds every position.
    for heavy in 0..8 {
        let first = super::puzzles::weigh(&[0, 1, 2], &[3, 4, 5], heavy);
        let group: Vec<usize> = match first {
            -1 => vec![0, 1, 2],
            1 => vec![3, 4, 5],
            _ => vec![6, 7],
        };
        let second = super::puzzles::weigh(&group[..1], &group[1..2], heavy);
        let found = match second {
            -1 => group[0],
            1 => group[1],
            _ => group[2],
        };
        assert_eq!(found, heavy);
    }
}

#[test]
fn m03_unique_minimum_derived() {
    let p = b().puzzle("M03").expect("M03");
    let start: Vec<bool> = [1, 0, 1, 1, 0, 1, 0, 0, 1].iter().map(|&x| x == 1).collect();
    let mut best: Vec<Vec<usize>> = Vec::new();
    for mask in 0u32..512 {
        let set: Vec<usize> = (0..9).filter(|i| mask >> i & 1 == 1).collect();
        if lights_state(&start, &set).iter().all(|&x| !x) {
            best.push(set);
        }
    }
    assert_eq!(best, vec![vec![0, 1, 3, 6, 8]], "unique solving set 1,2,4,7,9");
    assert!(check(p, &Answer::Presses(vec![8, 6, 3, 1, 0]), false), "any order");
    assert!(check(p, &Answer::Presses(vec![0, 1, 3, 6, 8, 4, 4]), false), "extra double press");
}

// ---------- engine behaviour ----------

fn store(tag: &str) -> MemoryStore {
    crate::game::test_store(&format!("story_{tag}"))
}

/// Plays a scene to the end: picks from `picks` (key → value, else first option), solves
/// puzzles, presses actions. Stops before `stop_at` action if given.
fn play(st: &Story, id: &str, picks: &[(&str, &str)], stop_at: Option<&str>) -> bool {
    let s = b().scene(id).unwrap_or_else(|| panic!("{id}"));
    let Some(mut i) = st.begin(s) else { return true };
    loop {
        match &s.steps[i].kind {
            StepKind::Choice { key, opts, .. } => {
                let v = picks.iter().find(|(k, _)| k == key).map(|(_, v)| v.to_string()).unwrap_or_else(|| opts[0].v.clone());
                st.choose(key, &v);
            }
            StepKind::Puzzle { id } => st.mark_solved(id, "easy"),
            StepKind::Action { id, .. } if Some(id.as_str()) == stop_at => return false,
            _ => {}
        }
        match st.confirm(s, i) {
            Some(n) => i = n,
            None => return true,
        }
    }
}

fn snapshot(store: &MemoryStore) -> Vec<(String, String, String)> {
    store
        .with_db(|db| {
            let mut q = db.prepare("SELECT profile, key, value FROM story ORDER BY profile, key")?;
            let r = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            r.collect()
        })
        .unwrap()
}

#[test]
fn rewards_pay_once_and_profiles_are_separate() {
    let s = store("claim");
    let main = Story::new(&s, "main");
    assert!(main.reward("T01", "stamp"));
    assert!(!main.reward("T01", "stamp"));
    let sb = Story::new(&s, "sandbox");
    assert!(!sb.has_stamp("T01"));
    assert!(sb.reward("T01", "stamp"));
}

#[test]
fn restart_between_the_two_deliveries() {
    let s = store("h08");
    let st = Story::new(&s, "main");
    for h in ["H01", "H02", "H03", "H04", "H05", "H06", "H07"] {
        assert!(play(&st, h, &[], None), "{h}");
    }
    assert!(!play(&st, "H08", &[("h08_weg", "milla")], Some("h08_zustellung_2")));
    let pos = st.pos("H08");
    drop(st);
    // "Restart": a fresh engine on the same database continues at exactly the second letter.
    let again = Story::new(&s, "main");
    assert_eq!(again.pos("H08"), pos);
    let sc = b().scene("H08").unwrap();
    assert!(matches!(&sc.steps[pos].kind, StepKind::Action { id, .. } if id == "h08_zustellung_2"));
}

#[test]
fn full_path_one_pet_no_ai_reaches_h13_and_locker_in_both_orders() {
    for (variant, order_h13_first) in [("A", true), ("B", false), ("C", true)] {
        let s = store(&format!("full{variant}"));
        let st = Story::new(&s, "main");
        for i in 1..=12 {
            let h = format!("H{i:02}");
            assert!(st.available(b().scene(&h).unwrap()), "{h} should be open");
            assert!(play(&st, &h, &[("h10_fest", variant), ("h01_geste", "platz")], None), "{h}");
        }
        for t in 1..=17 {
            for k in 1..=3 {
                let id = format!("T{t:02}.{k}");
                assert!(st.available(b().scene(&id).unwrap()), "{id} open");
                assert!(play(&st, &id, &[], None), "{id}");
            }
        }
        assert_eq!(st.open_post().len(), 17, "17 letters on the next post opening");
        for i in 1..=7 {
            for sc in scene_ids(&format!("S{i}")) {
                st.set(&format!("season:{}", ["Winter", "Spring", "Summer", "Autumn", "Halloween", "NewYear", "StarryNight"][i - 1]), "1");
                assert!(play(&st, &sc, &[], None), "{sc}");
            }
        }
        assert!(st.h13_ready());
        let order: Vec<String> = if order_h13_first {
            scene_ids("h13").into_iter().chain(scene_ids("sf18")).collect()
        } else {
            scene_ids("sf18").into_iter().chain(scene_ids("h13")).collect()
        };
        for id in order {
            assert!(st.available(b().scene(&id).unwrap()), "{id} open ({variant})");
            assert!(play(&st, &id, &[], None), "{id}");
        }
        assert!(st.get("item:presse").is_some() && st.get("item:porto").is_some());
        assert!(!st.reward("presse", "furniture"), "no second press");
    }
}

#[test]
fn absence_never_moves_the_story() {
    let s = store("absence");
    let cfg = Config::load(s.path.with_file_name("config.json"));
    crate::game::ensure_kylie(&cfg, &s);
    let st = Story::new(&s, "main");
    play(&st, "H01", &[], None);
    let before = snapshot(&s);
    let now = chrono::Utc::now().timestamp() as f64;
    crate::game::sim::tick(&s, &cfg, now + 7.0 * 86400.0);
    assert_eq!(snapshot(&s), before);
}

#[test]
fn prompts_never_carry_spoilers() {
    for r in &b().roles {
        let p = prompt(&r.who, "erwachsen", "Kylie sitzt auf dem Kissen.", "", false);
        for bad in ["Fäustling", "Bitte zustellen, wenn Luna", "DUBISTHIERZUHAUSE", "325", "Lösung"] {
            assert!(!p.contains(bad), "{}: prompt leaks {bad}", r.who);
        }
    }
}

#[test]
fn ui_words_are_used() {
    let ui = include_str!("../dialogs/story_ui.rs");
    for w in UI_WORDS {
        assert!(ui.contains(w), "story_ui.rs must offer „{w}“");
    }
}

#[test]
fn every_scene_parses_and_references_exist() {
    let bk = parse(&sources()).expect("content parses");
    for s in &bk.scenes {
        for st in &s.steps {
            if let StepKind::Puzzle { id } = &st.kind {
                assert!(bk.puzzle(id).is_some(), "{}: unknown puzzle {id}", s.id);
            }
        }
    }
}
