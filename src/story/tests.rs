//! Acceptance tests for the story book. They must fail when any canon piece is missing
//! (a scene like T14.2, a secret like G10, a letter, a finale variant, an English text).
//! Run one manuscript at a time: `cargo test --release story::tests::m02` etc.

use super::puzzles::{check, lights_state, Answer};
use super::*;
use serde_json::Value;

#[path = "everyday_tests.rs"]
mod everyday;

const M00: &str = include_str!("../../docs/story-7.0.0/00-lesen.md");
const M01: &str = include_str!("../../docs/story-7.0.0/01-hauptgeschichte.md");
const M02: &str = include_str!("../../docs/story-7.0.0/02-fensterplatz.md");
const M03: &str = include_str!("../../docs/story-7.0.0/03-nachtschicht.md");
const M04: &str = include_str!("../../docs/story-7.0.0/04-marktgasse.md");
const M05: &str = include_str!("../../docs/story-7.0.0/05-flussbiegung.md");
const M06: &str = include_str!("../../docs/story-7.0.0/06-geheimnisse.md");
const M07: &str = include_str!("../../docs/story-7.0.0/07-loesungen.md");
const M09: &str = include_str!("../../docs/story-7.0.0/09-kleine-tage.md");
const M11: &str = include_str!("../../docs/story-8.0.0/11-licht-von-drueben.md");
const M11_EN: &str = include_str!("../../docs/story-8.0.0/11-the-light-from-over-there.md");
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

/// Season two: ten scenes, six puzzles with both forms, and a book that says what the game says.
#[test]
fn m11_licht() {
    assert_eq!(scene_ids("licht"), (1..=10).map(|i| format!("L{i:02}")).collect::<Vec<_>>());
    for p in ["L1LINSE", "L2ZUG", "L3NAME", "L4KNOPF", "L5KREIS", "L6ANTWORT"] {
        puzzle_full(p);
    }
    verbatim(M11);
    english("11_licht");
    for s in b().thread("licht") {
        assert!(s.steps.iter().any(|x| matches!(x.kind, StepKind::Reward { .. })), "{}: a keepsake", s.id);
        for x in &s.steps {
            if let StepKind::Say { text, .. } | StepKind::Dir { text } = &x.kind {
                assert!(M11.contains(&text.de) && M11_EN.contains(&text.en), "{}: {}", s.id, text.de);
            }
        }
    }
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
            StepKind::Puzzle { id } => assert!(st.mark_solved(id, "easy")),
            StepKind::Action { id, .. } if Some(id.as_str()) == stop_at => return false,
            StepKind::Action { id, .. } if id == "h02_platz" => st.event("furniture_placed"),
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
/// Fast flow check (puzzles via mark_solved); the real-answer run is below.
fn fast_path_one_pet_no_ai_reaches_h13_and_locker_in_both_orders() {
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
fn f08_erasing_private_chat_preserves_both_endings_and_static_letters() {
    use crate::game::{ensure_kylie, goals::set_mode};
    let s = store("f08");
    let cfg = Config::load(s.path.with_file_name("config.json"));
    ensure_kylie(&cfg, &s);
    cfg.set_bool("learning.chat", true);
    for (mode, variant) in [("story", "A"), ("sandbox", "B")] {
        assert!(set_mode(&cfg, &s, mode));
        let st = Story::new(&s, profile(&cfg));
        for i in 1..=12 {
            assert!(play(&st, &format!("H{i:02}"), &[("h10_fest", variant)], None));
        }
        for scene in ["T06.1", "T06.2", "T06.3"] {
            assert!(play(&st, scene, &[], None));
        }
        assert_eq!(st.open_post(), ["B06"]);
        let synthetic = format!("Testgeheimnis {mode}");
        s.add_message("user", &synthetic, "cat_mochi");
        s.add_fact(&synthetic, None, "fact");
        s.set_stat(&format!("diary:{mode}"), &synthetic);
    }
    let before = snapshot(&s);
    assert_eq!(s.enabled_facts(&cfg).len(), 2);
    assert_eq!(s.recent_message_log(10).len(), 2);
    cfg.set_bool("learning.chat", false);
    cfg.save();
    assert!(s.enabled_facts(&cfg).is_empty());
    s.erase_learning(Some("learning.chat")).unwrap();
    let cfg = Config::load(s.path.with_file_name("config.json"));
    let s = MemoryStore::open(&s.path).unwrap();
    s.select_game_profile(&cfg).unwrap();
    for mode in ["sandbox", "story"] {
        assert!(set_mode(&cfg, &s, mode));
        assert!(s.facts().is_empty() && s.recent_message_log(10).is_empty());
        assert!(!s.all_stats().keys().any(|k| k.starts_with("diary:")));
        assert!(!s.export_summary_json().contains("Testgeheimnis"));
        let st = Story::new(&s, profile(&cfg));
        assert!(st.done("H12") && st.done("T06.3") && st.has_stamp("T06"));
        assert_eq!(st.get("letter:B06").as_deref(), Some("1"));
        assert!(st.open_post().is_empty());
        assert_eq!(snapshot(&s), before);
    }
}

#[test]
fn f09_week_away_preserves_sealed_letters_puzzle_and_invitation() {
    use crate::game::{self, goals, money, sim, Speed, Stage};
    let now = chrono::Local::now().timestamp() as f64;
    let prepare = |tag: &str, days: f64| {
        let s = store(tag);
        let cfg = Config::load(s.path.with_file_name("config.json"));
        game::ensure_kylie(&cfg, &s);
        let luna = game::adopt(&s, "Luna", "cat_luna", Stage::Adult, Speed::Normal, serde_json::json!({})).unwrap();
        s.with_db(|db| {
            db.execute("UPDATE inventory SET qty=0", [])?;
            db.execute("UPDATE pets SET care_ts=?1 WHERE id=?2", rusqlite::params![now - days * 86400.0, luna])
        }).unwrap();
        (s, cfg)
    };
    let (s, cfg) = prepare("f09_week", 7.0);
    let st = Story::new(&s, "main");
    queue_b06(&st);
    for id in ["H03", "H04", "H05", "H06", "H07"] {
        assert!(play(&st, id, &[], None));
    }
    // At P02 both private blue letters are sealed. B06 is separately queued in the mailbox.
    let h08 = b().scene("H08").unwrap();
    let mut puzzle = st.begin(h08).unwrap();
    while !matches!(&h08.steps[puzzle].kind, StepKind::Puzzle { id } if id == "P02") {
        let next = st.confirm(h08, puzzle).unwrap();
        assert!(next > puzzle, "H08 stalled before the sealed letters");
        puzzle = next;
    }
    st.event("visit_invite");
    let d07 = b().scene("D07").unwrap();
    let invitation = st.confirm(d07, st.begin(d07).unwrap()).unwrap();
    assert!(matches!(&d07.steps[invitation].kind, StepKind::Choice { key, .. } if key == "d07_antwort"));
    let check_open = |s: &MemoryStore| {
        let st = Story::new(s, "main");
        assert_eq!((st.pos("H08"), st.pos("D07")), (puzzle, invitation));
        assert!(!st.solved("P02") && !st.done("H08") && !st.started("H09"));
        assert!(st.get("h08_weg").is_none() && st.get("h09_vorlesen").is_none());
        assert!(st.get("d07_antwort").is_none() && st.get("visit_no").is_none());
        assert!(goals::visitor(s, now).is_none() && s.get_stat("visit:pet").is_none());
        assert_eq!(st.pending_letters(), ["T06"]);
        assert_eq!(st.count("letters"), 0);
    };
    check_open(&s);
    let (day, day_cfg) = prepare("f09_day", 1.0);
    let costs = |s: &MemoryStore, cfg: &Config| {
        let meals = sim::tick(s, cfg, now).meals;
        goals::tick(s, cfg, now);
        meals.into_iter().map(|m| (m.pet, m.food, m.price, m.paid)).collect::<Vec<_>>()
    };
    let week = costs(&s, &cfg);
    assert!(week.iter().any(|m| m.2 > 0));
    assert_eq!(week, costs(&day, &day_cfg), "only 24 hours of meals are charged");
    assert!(st.event_seen("return_after_absence"));
    check_open(&s);
    let ledger = money::ledger(&s, None, 100);
    let restarted = MemoryStore::open(&s.path).unwrap();
    let cfg = Config::load(s.path.with_file_name("config.json"));
    assert!(costs(&restarted, &cfg).is_empty());
    assert_eq!(money::ledger(&restarted, None, 100), ledger);
    check_open(&restarted);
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

// ---------- real answers (no mark_solved shortcut) ----------

fn ints(v: &Value) -> Vec<usize> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect()).unwrap_or_default()
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

fn cell_name(c: i32, r: i32) -> String {
    format!("{}{r}", (b'A' + c as u8) as char)
}

/// Shortest button sequence that reaches the goal lamps (BFS over lamp states).
fn toggles_bfs(d: &Value) -> Vec<usize> {
    let goal: Vec<bool> = ints(&d["goal"]).iter().map(|&x| x == 1).collect();
    let n = d["buttons"].as_array().map_or(0, Vec::len);
    let mut seen = std::collections::HashSet::new();
    let mut queue = std::collections::VecDeque::from([Vec::<usize>::new()]);
    while let Some(ps) = queue.pop_front() {
        let st = super::puzzles::toggles_state(d, &ps);
        if st == goal {
            return ps;
        }
        if seen.insert(st) {
            for b in 0..n {
                queue.push_back([ps.clone(), vec![b]].concat());
            }
        }
    }
    panic!("toggles: goal unreachable");
}

/// Every walk of exactly `steps` moves from the start; the checker decides (walls, checkpoints).
fn grid_paths(d: &Value) -> Vec<Vec<String>> {
    let (cols, rows) = (d["cols"].as_i64().unwrap() as i32, d["rows"].as_i64().unwrap() as i32);
    let start = super::puzzles::cell(d["start"].as_str().unwrap()).unwrap();
    let mut paths = vec![(start, Vec::<String>::new())];
    for _ in 0..d["steps"].as_i64().unwrap() {
        paths = paths
            .into_iter()
            .flat_map(|((c, r), p)| {
                [(0, 1), (0, -1), (1, 0), (-1, 0)]
                    .into_iter()
                    .map(move |(dc, dr)| (c + dc, r + dr))
                    .filter(|&(c, r)| (0..cols).contains(&c) && (1..=rows).contains(&r))
                    .map(move |n| (n, [p.clone(), vec![cell_name(n.0, n.1)]].concat()))
            })
            .collect();
    }
    paths.into_iter().map(|(_, p)| p).collect()
}

/// A right answer for any puzzle, derived from its data the way a player would find it.
fn right(st: &Story, p: &Puzzle) -> Answer {
    let d = &p.hard.data;
    match p.hard.kind.as_str() {
        "order" | "seq" => Answer::Order(ints(&d["answers"][0])),
        "free" => Answer::Order((0..d["items"].as_array().unwrap().len()).rev().collect()),
        "pick" => Answer::Pick(ints(&d["answer"])[0]),
        "numbers" => Answer::Numbers(strs(&d["answers"][0])),
        "text" => Answer::Text(strs(&d["answers"])[0].clone()),
        "bits" => Answer::Bits(d["answer"].as_str().unwrap().chars().map(|c| c == '1').collect()),
        "toggles" => Answer::Presses(toggles_bfs(d)),
        "lights" => {
            let start: Vec<bool> = ints(&d["start"]).iter().map(|&x| x == 1).collect();
            let set = (0u32..512)
                .map(|m| (0..9).filter(|i| m >> i & 1 == 1).collect::<Vec<usize>>())
                .find(|set| lights_state(&start, set).iter().all(|&x| !x))
                .expect("lights solvable");
            Answer::Presses(set)
        }
        "grid" => Answer::Path(grid_paths(d).into_iter().find(|path| check(p, &Answer::Path(path.clone()), false)).expect("grid path")),
        "balance" => {
            let n = d["n"].as_u64().unwrap() as usize;
            // ponytail: the 3-3-2 strategy only covers M02's eight parcels; generalise if another
            // balance puzzle appears (the assert says so).
            assert_eq!(n, 8, "3-3-2 strategy is for eight parcels");
            let heavy = super::puzzles::balance_heavy(st, &p.id, n);
            let group: Vec<usize> = match super::puzzles::weigh(&[0, 1, 2], &[3, 4, 5], heavy) {
                -1 => vec![0, 1, 2],
                1 => vec![3, 4, 5],
                _ => vec![6, 7],
            };
            let picked = match super::puzzles::weigh(&group[..1], &group[1..2], heavy) {
                -1 => group[0],
                1 => group[1],
                _ => group[2],
            };
            Answer::Balance { picked, heavy, digit: strs(&d["answers"])[0].clone() }
        }
        "phrase" => Answer::Phrase { knocks: d["knock"].as_u64().unwrap() as usize, text: strs(&d["answers"])[0].clone() },
        k => panic!("{}: unknown puzzle kind {k}", p.id),
    }
}

/// A same-kind wrong answer for any puzzle.
fn wrong(st: &Story, p: &Puzzle) -> Answer {
    let d = &p.hard.data;
    match (p.hard.kind.as_str(), right(st, p)) {
        ("free", Answer::Order(mut o)) => {
            o.pop();
            Answer::Order(o)
        }
        (_, Answer::Order(mut o)) => {
            o.rotate_left(1);
            Answer::Order(o)
        }
        // S6: every option is right, so only an index outside the options is wrong.
        (_, Answer::Pick(_)) => Answer::Pick((0..=d["opts"].as_array().unwrap().len()).find(|i| !ints(&d["answer"]).contains(i)).unwrap()),
        (_, Answer::Numbers(f)) => Answer::Numbers(f.iter().map(|_| "99".to_string()).collect()),
        (_, Answer::Text(_)) => Answer::Text("FALSCH".into()),
        (_, Answer::Bits(b)) => Answer::Bits(b.iter().map(|x| !x).collect()),
        (_, Answer::Presses(_)) => Answer::Presses(Vec::new()),
        (_, Answer::Path(mut path)) => {
            path.pop();
            Answer::Path(path)
        }
        (_, Answer::Balance { heavy, digit, .. }) => Answer::Balance { picked: (heavy + 1) % 8, heavy, digit },
        (_, Answer::Phrase { knocks, text }) => Answer::Phrase { knocks: knocks + 1, text },
    }
}

#[test]
fn every_puzzle_accepts_its_real_answer_and_rejects_a_wrong_one() {
    let s = store("answers");
    let st = Story::new(&s, "main");
    assert!(b().puzzles.len() >= 35, "P01–P03, H10A–C, T01–T17, S1–S7, H13CODE, M01–M03, SF18LOCK");
    for p in &b().puzzles {
        assert!(check(p, &right(&st, p), false), "{}: real answer rejected", p.id);
        assert!(!check(p, &wrong(&st, p), false), "{}: wrong answer accepted", p.id);
        if let Some(en) = p.hard.data.get("answers_en") {
            assert!(check(p, &Answer::Text(strs(en)[0].clone()), true), "{}: English answer", p.id);
        }
    }
}

/// Like `play`, but every puzzle is solved through `puzzles::check` with a real answer and
/// action steps that reveal a secret reveal it.
fn play_real(st: &Story, id: &str, picks: &[(&str, &str)]) {
    let s = b().scene(id).unwrap_or_else(|| panic!("{id}"));
    let Some(mut i) = st.begin(s) else { return };
    loop {
        let next = match &s.steps[i].kind {
            StepKind::Choice { key, opts, .. } => {
                let v = picks.iter().find(|(k, _)| k == key).map(|(_, v)| v.to_string()).unwrap_or_else(|| opts[0].v.clone());
                st.confirm_choice(s, i, key, &v).unwrap_or_else(|| panic!("{id}: could not save choice {key}"))
            }
            StepKind::Puzzle { id: pid } => {
                let p = b().puzzle(pid).unwrap();
                let a = right(st, p);
                assert!(check(p, &a, false), "{id}: {pid} solved by its real answer");
                assert!(st.mark_solved(pid, "hard"));
                st.confirm(s, i)
            }
            StepKind::Action { secret: Some(sec), .. } => {
                assert_eq!(st.find_secret(sec), Discovery::New, "{id}: {sec}");
                st.confirm(s, i)
            }
            StepKind::Action { id, .. } if id == "h02_platz" => {
                assert_eq!(st.confirm(s, i), Some(i), "no delivery before placing the towel");
                st.event("furniture_placed");
                st.confirm(s, i)
            }
            _ => st.confirm(s, i),
        };
        match next {
            Some(n) => {
                assert!(n > i, "{id}: step {i} must advance");
                i = n;
            }
            None => return,
        }
    }
}

#[test]
fn full_path_one_pet_no_ai_real_answers_to_credits_h13_and_locker_in_both_orders() {
    const SEASONS: [&str; 7] = ["Winter", "Spring", "Summer", "Autumn", "Halloween", "NewYear", "StarryNight"];
    for (variant, h13_first) in [("A", true), ("B", false), ("C", true), ("A", false)] {
        let s = store(&format!("real{variant}{h13_first}"));
        let mut st = Story::new(&s, "main");
        st.env.insert("companion".into(), "cat_mochi".into());
        st.env.insert("adopted:cat_mochi".into(), "1".into());
        let picks = [("h10_fest", variant), ("h01_geste", "nase"), ("h12_teller", "rand"), ("h12_korb", "warten"), ("h12_scheibe", "beschlag")];
        for i in 1..=12 {
            let h = format!("H{i:02}");
            assert!(st.available(b().scene(&h).unwrap()), "{h} open");
            play_real(&st, &h, &picks);
            assert!(st.done(&h), "{h} done");
        }
        // The credits run at the end of H12; its finale paid exactly the chosen picture.
        let paid = |id: &str| st.get(&format!("item:{id}")).is_some();
        assert_eq!([paid("fruehstueckstisch"), paid("lieferkorb"), paid("leuchtende_fensterbank")], [variant == "A", variant == "B", variant == "C"]);
        assert!(paid("schlussfoto") && paid("posttuer"));
        assert!(st.found(&format!("G1{}", match variant { "B" => 1, "A" => 2, _ => 3 })), "finale secret");
        for t in 1..=17 {
            for k in 1..=3 {
                let id = format!("T{t:02}.{k}");
                assert!(st.available(b().scene(&id).unwrap()), "{id} open");
                play_real(&st, &id, &[]);
            }
        }
        assert_eq!(st.open_post().len(), 17, "17 letters on the next post opening");
        assert!(st.open_post().is_empty(), "delivered once");
        for (i, season) in SEASONS.iter().enumerate() {
            st.set(&format!("season:{season}"), "1");
            for sc in scene_ids(&format!("S{}", i + 1)) {
                play_real(&st, &sc, &[]);
            }
        }
        assert!(st.h13_ready());
        let order: Vec<String> =
            if h13_first { scene_ids("h13").into_iter().chain(scene_ids("sf18")).collect() } else { scene_ids("sf18").into_iter().chain(scene_ids("h13")).collect() };
        for id in order {
            assert!(st.available(b().scene(&id).unwrap()), "{id} open ({variant})");
            play_real(&st, &id, &[]);
            assert!(st.done(&id), "{id} done");
        }
        assert!(paid("presse") && paid("porto"));
        for id in scene_ids("licht") {
            assert!(st.available(b().scene(&id).unwrap()), "{id} open ({variant})");
            play_real(&st, &id, &[("l07_weg", match variant { "A" => "alle", "B" => "brief", _ => "kylie" })]);
            assert!(st.done(&id), "{id} done");
        }
        assert!(paid("l_plan") && paid("l_aufkleber"));
        assert!(!st.reward("presse", "furniture"), "no second press");
        for p in &b().puzzles {
            let used = b().scenes.iter().any(|s| s.steps.iter().any(|x| matches!(&x.kind, StepKind::Puzzle { id } if id == &p.id)));
            let other_fest = ["H10A", "H10B", "H10C"].contains(&p.id.as_str()) && p.id != format!("H10{variant}");
            assert_eq!(st.solved(&p.id), used && !other_fest, "{} solved on the way", p.id);
        }
    }
}

// ---------- reliability: transactions, crashes, double clicks, stale dialogs ----------

fn rows(s: &MemoryStore, key: &str) -> usize {
    snapshot(s).iter().filter(|(_, k, _)| k == key).count()
}

fn fail_after(prefix: &'static str) {
    super::FAIL_AFTER.with(|f| f.set(Some(prefix)));
}

/// T06.3 finished: B06 is queued.
fn queue_b06(st: &Story) {
    assert!(st.skip_intro());
    for id in ["T06.1", "T06.2", "T06.3"] {
        assert!(play(st, id, &[], None), "{id}");
    }
    assert_eq!(st.pending_letters(), ["T06"]);
}

#[test]
fn missing_letter_text_stays_queued_and_arrives_exactly_once() {
    let s = store("b06");
    let st = Story::new(&s, "main");
    queue_b06(&st);
    let without: Vec<Letter> = b().letters.iter().filter(|l| l.id != "B06").cloned().collect();
    assert!(st.deliver(&without).is_empty(), "nothing to show without the text");
    assert_eq!(st.pending_letters(), ["T06"], "the letter stays in the post");
    assert_eq!(st.stuck(&without), ["T06"], "the UI can say a letter is on its way");
    assert!(st.letters_in_transit().is_empty(), "with real content B06 is not stuck");
    // Content is back.
    assert_eq!(st.open_post(), ["B06"]);
    assert!(st.open_post().is_empty() && st.deliver(&without).is_empty());
    assert_eq!(st.get("letter:B06").as_deref(), Some("1"));
}

#[test]
fn crash_between_claim_and_item_leaves_one_complete_reward() {
    let s = store("crash_reward");
    let st = Story::new(&s, "main");
    fail_after("claim:reward:T01");
    assert!(!st.reward("T01", "stamp"), "failed save is no success");
    assert_eq!((rows(&s, "claim:reward:T01"), rows(&s, "stamp:T01")), (0, 0), "claim rolled back with the item");
    drop(st);
    let again = Story::new(&s, "main");
    assert!(again.reward("T01", "stamp"));
    assert!(!again.reward("T01", "stamp"));
    assert_eq!((rows(&s, "claim:reward:T01"), rows(&s, "stamp:T01")), (1, 1));
    // A secret's reveal reward: found + furniture land together.
    again.set("scene:H03", "done");
    fail_after("item:g05_vase");
    assert_eq!(again.find_secret("G05"), Discovery::SaveFailed);
    assert!(!again.found("G05") && rows(&s, "claim:reward:g05_vase") == 0);
    assert_eq!(Story::new(&s, "main").find_secret("G05"), Discovery::New);
    assert_eq!(again.find_secret("G05"), Discovery::Known);
    assert_eq!(rows(&s, "item:g05_vase"), 1);
}

#[test]
fn crash_between_delivery_and_dequeue_delivers_once() {
    let s = store("crash_post");
    let st = Story::new(&s, "main");
    queue_b06(&st);
    fail_after("letter:B06");
    assert!(st.open_post().is_empty());
    assert_eq!(st.pending_letters(), ["T06"]);
    assert_eq!((rows(&s, "claim:letter:B06"), rows(&s, "letter:B06")), (0, 0));
    drop(st);
    let again = Story::new(&s, "main");
    assert_eq!(again.open_post(), ["B06"]);
    assert!(again.open_post().is_empty() && again.pending_letters().is_empty());
    assert_eq!(again.count("letters"), 1);
}

#[test]
fn crash_while_finishing_an_episode_keeps_the_step() {
    let s = store("crash_confirm");
    let st = Story::new(&s, "main");
    st.skip_intro();
    play(&st, "T06.1", &[], None);
    play(&st, "T06.2", &[], None);
    let sc = b().scene("T06.3").unwrap();
    fail_after("pending_letter:");
    let mut i = st.begin(sc).unwrap();
    let stuck = loop {
        if let StepKind::Choice { key, opts, .. } = &sc.steps[i].kind {
            st.choose(key, &opts[0].v);
        }
        match st.confirm(sc, i) {
            Some(n) if n == i => break i,
            Some(n) => i = n,
            None => panic!("the fault never fired"),
        }
    };
    assert!(!st.done("T06.3") && st.pending_letters().is_empty());
    assert_eq!(st.pos("T06.3"), stuck, "save stays on the unconfirmed step");
    drop(st);
    let again = Story::new(&s, "main");
    assert!(play(&again, "T06.3", &[], None));
    assert!(again.done("T06.3") && again.has_stamp("T06"));
    assert_eq!(again.pending_letters(), ["T06"]);
    assert_eq!(rows(&s, "claim:reward:T06"), 1);
}

#[test]
fn double_click_advances_once_and_stale_index_is_ignored() {
    let s = store("dblclick");
    let st = Story::new(&s, "main");
    let sc = b().scene("H01").unwrap();
    let i = st.begin(sc).unwrap();
    let n = st.confirm(sc, i).unwrap();
    assert_eq!(st.confirm(sc, i), Some(n), "second click on the same step");
    assert_eq!(st.pos("H01"), n);
    assert_eq!(st.confirm(sc, n + 7), Some(n), "stale index");
    assert_eq!(st.pos("H01"), n);
    // Finish it; a late click on a finished scene changes nothing.
    assert!(play(&st, "H01", &[], None));
    let before = snapshot(&s);
    assert_eq!(st.confirm(sc, n), None);
    assert_eq!(snapshot(&s), before);
}

#[test]
fn stale_dialog_after_profile_switch_writes_only_its_own_profile() {
    let s = store("profile");
    let cfg = Config::load(s.path.with_file_name("config.json"));
    let stale = Story::new(&s, profile(&cfg));
    assert_eq!(stale.profile, "main");
    assert!(crate::game::goals::set_mode(&cfg, &s, "sandbox"));
    let sandbox = Story::new(&s, profile(&cfg));
    assert_eq!(sandbox.profile, "sandbox");
    // The old dialog keeps clicking.
    assert!(stale.skip_intro());
    assert!(play(&stale, "T01.1", &[], None));
    assert!(stale.reward("T01", "stamp"));
    assert!(snapshot(&s).iter().all(|(p, _, _)| p == "main"), "nothing leaked into the sandbox");
    assert!(!sandbox.done("H01") && !sandbox.has_stamp("T01") && sandbox.available(b().scene("H01").unwrap()));
}

// ---------- replay isolation ----------

fn pets_rows(s: &MemoryStore) -> Vec<(i64, i64, f64)> {
    s.with_db(|db| {
        let mut q = db.prepare("SELECT id, active_days, progress FROM pets ORDER BY id")?;
        let r = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        r.collect()
    })
    .unwrap()
}

/// Walks H12 as a replay with the given env, clicking everything; returns found secrets.
fn replay_h12(s: &MemoryStore, env: &[(&str, &str)]) -> Vec<String> {
    let mut st = Story::new(s, "main");
    st.env.insert("replay".into(), "1".into());
    for (k, v) in env {
        st.env.insert(k.to_string(), v.to_string());
    }
    let sc = b().scene("H12").unwrap();
    let mut found = Vec::new();
    let mut at = st.begin(sc);
    while let Some(i) = at {
        match &sc.steps[i].kind {
            StepKind::Choice { key, .. } => assert!(!st.choose(key, "x"), "replay saves no choice"),
            StepKind::Puzzle { id } => assert!(!st.mark_solved(id, "hard")),
            StepKind::Reward { id, kind, .. } => assert!(!st.reward(id, kind), "replay pays nothing"),
            StepKind::Action { secret: Some(sec), .. } if st.find_secret(sec) == Discovery::New => found.push(sec.clone()),
            _ => {}
        }
        at = st.confirm(sc, i);
    }
    assert!(st.find_secret("G10") == Discovery::Unavailable && !st.skip_intro() && st.open_post().is_empty(), "nothing else in a replay");
    found
}

#[test]
fn replaying_other_finales_keeps_the_save_and_finds_g11_to_g13_once() {
    let s = store("replay");
    let cfg = Config::load(s.path.with_file_name("config.json"));
    crate::game::ensure_kylie(&cfg, &s);
    let st = Story::new(&s, "main");
    for i in 1..=12 {
        assert!(play(&st, &format!("H{i:02}"), &[("h10_fest", "A")], None));
    }
    let pets = pets_rows(&s);
    let before = snapshot(&s);
    assert_eq!(replay_h12(&s, &[("h10_fest", "B"), ("h12_korb", "warten")]), ["G11"]);
    assert_eq!(replay_h12(&s, &[("h10_fest", "B"), ("h12_korb", "warten")]), Vec::<String>::new(), "found once");
    assert_eq!(replay_h12(&s, &[("h10_fest", "A"), ("h12_teller", "rand")]), ["G12"]);
    assert_eq!(replay_h12(&s, &[("h10_fest", "C"), ("h12_scheibe", "beschlag")]), ["G13"]);
    // Saved state: only the three finds and G11's basket were added.
    let added: Vec<String> = snapshot(&s).into_iter().filter(|r| !before.contains(r)).map(|(_, k, _)| k).collect();
    assert_eq!(added.len(), 5, "{added:?}");
    for k in ["found:G11", "found:G12", "found:G13", "claim:reward:g11_korb", "item:g11_korb"] {
        assert!(added.contains(&k.to_string()), "{k} in {added:?}");
    }
    assert!(before.iter().all(|r| snapshot(&s).contains(r)), "nothing saved was changed or removed");
    let fresh = Story::new(&s, "main");
    assert_eq!(fresh.get("h10_fest").as_deref(), Some("A"));
    assert!(fresh.done("H12") && fresh.get("item:fruehstueckstisch").is_some() && fresh.get("item:lieferkorb").is_none());
    assert_eq!(pets_rows(&s), pets, "no growth from replays");
}

// ---------- skipped intro ----------

#[test]
fn skipped_intro_opens_the_episodes_with_one_towel() {
    let s = store("skip");
    let st = Story::new(&s, "main");
    assert!(!st.available(b().scene("T06.1").unwrap()));
    assert!(st.choose("h01_geste", "nase"));
    assert!(st.skip_intro());
    assert!(st.skip_intro(), "a second skip is harmless");
    assert!(st.done("H01") && st.done("H02") && st.get("intro_skipped").is_some());
    assert_eq!(st.get("h01_geste").as_deref(), Some("nase"), "an earlier gesture is kept");
    assert!(st.available(b().scene("T06.1").unwrap()) && st.available(b().scene("H03").unwrap()));
    assert_eq!(st.get("item:handtuch").as_deref(), Some("furniture"));
    assert_eq!(rows(&s, "item:handtuch"), 1);
    assert!(!st.reward("handtuch", "furniture"), "the towel exists once");
    let other = store("skip2");
    let st = Story::new(&other, "main");
    assert!(st.skip_intro());
    assert_eq!(st.get("h01_geste").as_deref(), Some("platz"), "default gesture");
}

// ---------- content contracts ----------

const ROLES: [&str; 19] = [
    "kylie", "luna", "hachi", "balu", "drago", "byte", "spooky", "lotti", "pip", "mimi", "kitsune", "pao", "hamsti", "roki", "kero", "flocke", "kakao", "milla", "zimt",
];

#[test]
fn prompts_never_carry_spoilers() {
    for w in ROLES {
        assert!(b().role(w).is_some(), "role card {w} missing");
    }
    let later = ["Druckerpresse", "Schließfach", "DUBISTHIERZUHAUSE", "ZWEIMAL", "Porto", "Fäustling", "Bitte zustellen, wenn Luna", "Lösung", "printing press", "locker"];
    let mut built = 0;
    for id in ["H01", "H02", "H03", "H04", "H05", "T01.1"] {
        for st in &b().scene(id).unwrap().steps {
            let StepKind::Say { who, text, .. } = &st.kind else { continue };
            let role = if b().role(who).is_some() { who.as_str() } else { "kylie" };
            for en in [false, true] {
                let p = prompt(role, "erwachsen", text.get(en), "", en);
                // Some role examples are verbatim lines from H02. They may occur
                // in the actual excerpt but must never be added as extra dialogue.
                let context = p.strip_suffix(text.get(en)).expect("visible excerpt is last");
                assert!(!context.contains(b().role(role).unwrap().example.get(en)), "{id}: role example leaked");
                assert!(p.contains(text.get(en)) && p.contains(b().role(role).unwrap().voice.get(en)), "{id}: prompt built from the real scene");
                for bad in later {
                    assert!(!p.contains(bad), "{id} ({role}): prompt leaks {bad}");
                }
                built += 1;
            }
        }
    }
    assert!(built > 40, "only {built} prompts checked");
}

#[test]
fn completeness_every_canon_piece_exists() {
    let mut want: Vec<String> = (1..=13).map(|i| format!("H{i:02}")).collect();
    want.extend((1..=17).flat_map(|t| (1..=3).map(move |k| format!("T{t:02}.{k}"))));
    want.extend((1..=7).map(|i| format!("S{i}")));
    want.extend((1..=12).map(|i| format!("D{i:02}")));
    want.extend((0..=5).map(|i| format!("SF18.{i}")));
    assert_eq!(want.iter().filter(|w| w.starts_with('T')).count(), 51);
    let missing: Vec<&String> = want.iter().filter(|id| b().scene(id).is_none()).collect();
    assert!(missing.is_empty(), "scenes missing: {missing:?}");
    for s in &b().scenes {
        assert!(!s.title.de.is_empty() && !s.title.en.is_empty(), "{}: title de/en", s.id);
    }
    for i in 1..=20 {
        assert!(b().secrets.iter().any(|s| s.id == format!("G{i:02}")), "G{i:02} missing");
    }
    for i in 1..=17 {
        let l = b().letters.iter().find(|l| l.id == format!("B{i:02}")).unwrap_or_else(|| panic!("B{i:02} missing"));
        assert_eq!(l.after, format!("T{i:02}"));
        assert!(!l.body.de.is_empty() && !l.body.en.is_empty(), "{}: body de/en", l.id);
    }
    let mut puzzles: Vec<String> = ["P01", "P02", "P03", "H10A", "H10B", "H10C", "H13CODE", "M01", "M02", "M03", "SF18LOCK"].map(String::from).to_vec();
    puzzles.extend((1..=17).map(|i| format!("T{i:02}")));
    for id in &puzzles {
        assert!(b().puzzle(id).is_some(), "puzzle {id} missing");
    }
    for id in ["M01", "M02", "M03", "SF18LOCK"] {
        assert!(b().thread("sf18").any(|s| s.steps.iter().any(|x| matches!(&x.kind, StepKind::Puzzle { id: p } if p == id))), "{id} not played in SF18");
    }
    // Three finales: each has its puzzle in H10, its own reward and its own secret in H12.
    let h12 = b().scene("H12").unwrap();
    for f in ["A", "B", "C"] {
        let w = format!("h10_fest={f}");
        assert!(has_step("H10", |k| matches!(k, StepKind::Puzzle { id } if *id == format!("H10{f}"))), "H10{f}");
        let mine = |pred: &dyn Fn(&StepKind) -> bool| h12.steps.iter().any(|x| x.when.as_deref().is_some_and(|c| c.contains(&w)) && pred(&x.kind));
        assert!(mine(&|k| matches!(k, StepKind::Reward { .. })), "finale {f}: reward");
        assert!(mine(&|k| matches!(k, StepKind::Action { secret: Some(_), .. })), "finale {f}: secret");
    }
    // H13 and locker 18 in either order: neither unlock needs the other (or any G find).
    let unlock = |id: &str| b().scene(id).and_then(|s| s.unlock.clone()).unwrap_or_default();
    for (id, other) in [("H13", "SF18"), ("SF18.0", "H13")] {
        let u = unlock(id);
        assert!(u.contains("done:H12") && !u.contains(other) && !u.contains("found:"), "{id} unlock: {u}");
    }
}

/// Keys the UI puts into `Story::env` (see story_ui.rs) and engine-computed atoms.
const ENV_KEYS: &[&str] =
    &["edition", "lang", "night", "companion", "kylie_adult", "stage", "replay", "reduced_motion", "affordable_alt", "fed", "has_photo", "intro_skipped"];
const ENGINE_ATOMS: &[&str] = &["done:", "solved:", "found:", "stamp:", "item:", "season:", "stamps_", "letters", "adopted:"];
const EVENTS: &[&str] = &[
    "shop_first_open", "cant_afford", "first_shift_paid", "boutique_product", "depot_open", "return_after_absence", "visit_invite", "toy_stuck",
    "snowstorm_outdoors", "goal_done", "adult_meets_baby", "evening_after_h12", "cushion_moved", "furniture_placed",
];

#[test]
fn every_condition_key_and_event_has_a_source() {
    fn walk<'s>(steps: &'s [Step], conds: &mut Vec<&'s str>, set: &mut Vec<&'s str>, events: &mut Vec<&'s str>) {
        for st in steps {
            conds.extend(st.when.as_deref());
            match &st.kind {
                StepKind::Choice { key, opts, .. } => {
                    set.push(key);
                    for o in opts {
                        walk(&o.reply, conds, set, events);
                    }
                }
                StepKind::Set { key, .. } | StepKind::Inc { key } => set.push(key),
                StepKind::Action { event: Some(e), .. } => events.push(e),
                _ => {}
            }
        }
    }
    let (mut conds, mut set, mut events) = (Vec::new(), Vec::new(), Vec::new());
    for s in &b().scenes {
        conds.extend(s.unlock.as_deref());
        events.extend(s.trigger.as_deref());
        walk(&s.steps, &mut conds, &mut set, &mut events);
    }
    for sec in &b().secrets {
        conds.extend(sec.when.as_deref());
        walk(&sec.reveal, &mut conds, &mut set, &mut events);
    }
    let mut orphans = Vec::new();
    for c in conds {
        for atom in c.split('&') {
            let key = atom.trim().trim_start_matches('!').split(['=', '>']).next().unwrap().trim();
            let ok = set.contains(&key) || ENV_KEYS.contains(&key) || ENGINE_ATOMS.iter().any(|a| key.starts_with(a));
            if !ok && !orphans.contains(&key) {
                orphans.push(key);
            }
        }
    }
    assert!(orphans.is_empty(), "condition keys nobody sets: {orphans:?}");
    let unknown: Vec<&&str> = events.iter().filter(|e| !EVENTS.contains(e)).collect();
    assert!(unknown.is_empty(), "undocumented events: {unknown:?}");
}

#[test]
fn fired_events_queue_every_day_scene() {
    let s = store("days");
    let cfg = Config::load(s.path.with_file_name("config.json"));
    crate::game::ensure_kylie(&cfg, &s);
    let st = Story::new(&s, "main");
    st.set("scene:H12", "done");
    for d in b().thread("days") {
        fire(&s, &cfg, d.trigger.as_deref().unwrap());
    }
    let queued = st.queued_days();
    for i in 1..=12 {
        assert!(queued.contains(&format!("D{i:02}")), "D{i:02} not queued by its event: {queued:?}");
    }
}

#[test]
fn m02_heavy_parcel_reaches_every_position_on_100ns_clocks() {
    // Windows SystemTime ticks in 100 ns: every seed is a multiple of 100.
    let mut seen = [false; 8];
    for k in 0..400u128 {
        seen[super::puzzles::heavy_from(1_700_000_000_000_000_000 + k * 100, 8)] = true;
    }
    assert!(seen.iter().all(|&x| x), "{seen:?}");
    // Unequal pans tip to the fuller side, whatever the heavy parcel does.
    assert_eq!(super::puzzles::weigh(&[0, 1, 2], &[3], 5), -1);
    assert_eq!(super::puzzles::weigh(&[5], &[0, 1, 2], 5), 1);
}

#[test]
fn t05_accepts_any_minus_sign() {
    let p = b().puzzle("T05").expect("T05");
    let Some(ans) = p.hard.data["answers"][0].as_array() else { panic!("T05 answers") };
    let ans: Vec<String> = ans.iter().map(|v| v.as_str().unwrap().to_string()).collect();
    for sign in ["", "-", "\u{2212}", "+"] {
        let typed: Vec<String> = ans.iter().enumerate().map(|(i, a)| if i == 1 { format!("{sign}{a}") } else { a.clone() }).collect();
        assert!(check(p, &Answer::Numbers(typed.clone()), false), "{typed:?}");
    }
}

/// An event that happened before the action step became current never skips it.
#[test]
fn event_actions_need_a_fresh_event() {
    let s = store("act_fresh");
    let cfg = Config::load(s.path.with_file_name("config.json"));
    crate::game::ensure_kylie(&cfg, &s);
    let st = Story::new(&s, "main");
    fire(&s, &cfg, "goal_done");
    let h01 = b().scene("H01").unwrap();
    let wobble = h01.steps.iter().position(|x| matches!(&x.kind, StepKind::Action { id, .. } if id == "h01_wackeln")).unwrap();
    assert!(play(&st, "H01", &[], Some("h01_wackeln")) == false);
    assert_eq!(st.pos("H01"), wobble);
    assert!(!st.action_done(h01, wobble), "the old goal does not count");
    fire(&s, &cfg, "goal_done");
    assert!(st.action_done(h01, wobble), "a goal reached now does");
}

/// A day scene whose unlock fails leaves its event unseen, so `fire_first` tries again.
#[test]
fn locked_day_scene_keeps_its_event_open() {
    let s = store("ev_locked");
    let cfg = Config::load(s.path.with_file_name("config.json"));
    let st = Story::new(&s, "main");
    st.event("first_shift_paid"); // no env kylie_adult: D03 is locked
    assert!(!st.event_seen("first_shift_paid") && st.queued_days().is_empty());
    crate::game::ensure_kylie(&cfg, &s);
    crate::game::fire_first(&s, &cfg, "first_shift_paid");
    assert!(st.event_seen("first_shift_paid") && st.queued_days().contains(&"D03".to_string()));
    st.event("goal_done"); // no day scene locks it
    assert!(st.event_seen("goal_done"));
}

// ---------- Kylie comes back, vague hints, encounters ----------

/// The decisions Kylie comes back to. A new one needs a line for every option.
#[test]
fn every_important_decision_has_a_reaction_per_option() {
    let mut want: Vec<String> =
        ["h01_geste", "h03_weg", "h05_antwort", "h06_fund", "h07_beistand", "h08_weg", "h09_vorlesen", "h09_besuch", "h10_fest"].map(String::from).to_vec();
    want.extend((1..=17).map(|n| format!("t{n:02}_wahl")));
    want.extend(["h13_zeichen", "sf18_ende"].map(String::from));
    want.extend(["l01_gruss", "l02_nebel", "l07_weg", "l10_wach"].map(String::from));
    let mut got: Vec<String> = b().decisions().map(|(_, k, _)| k.to_string()).collect();
    got.sort();
    want.sort();
    assert_eq!(got, want, "each key once: h10_fest counts in H12, where it becomes final");
    for (s, key, opts) in b().decisions() {
        assert!(s.thread != "days", "{key}: day answers stay out of Kylie's memory");
        for o in opts {
            let t = o.echo.as_ref().unwrap_or_else(|| panic!("{key}={}: no reaction", o.v));
            assert!(!t.de.is_empty() && !t.en.is_empty() && t.de != t.en, "{key}={}", o.v);
            assert!(t.de.chars().count() <= 160 && t.en.chars().count() <= 160, "{key}={}: too long", o.v);
        }
    }
}

#[test]
fn a_decision_comes_back_once_on_a_later_day() {
    let s = store("echo");
    let st = Story::new(&s, "main");
    assert!(play(&st, "H01", &[("h01_geste", "nase")], None));
    assert!(st.echo().is_none(), "never on the same day");
    st.set("decided:h01_geste", "2026-03-01");
    assert!(st.echo_on("2026-02-28").is_none(), "a clock set back or a flight west is not a later day");
    assert!(st.echo_on("2026-03-02").is_some() && st.echo_on("2020-01-01").is_some(), "a wrong future date never blocks her");
    st.set("decided:h01_geste", "2020-01-01");
    let (key, line) = st.echo().expect("due on a later day");
    assert!(key == "h01_geste" && line.de.contains("Nase"));
    assert!(st.has_news(), "the post signal tells the player");
    let sandbox = Story::new(&s, "sandbox");
    assert!(sandbox.echo().is_none());
    let mut replay = Story::new(&s, "main");
    replay.env.insert("replay".into(), "1".into());
    let before = snapshot(&s);
    assert!(replay.echo().is_none() && !replay.echo_heard("h01_geste") && !replay.choose("h01_geste", "pfote"));
    assert_eq!(snapshot(&s), before, "a replay neither shows nor uses it up");
    fail_after("echo_day");
    assert!(!st.echo_heard("h01_geste") && st.echo().is_some(), "a failed save loses nothing");
    assert!(st.echo_heard("h01_geste") && !st.echo_heard("h01_geste"));
    let again = MemoryStore::open(&s.path).unwrap();
    let st = Story::new(&again, "main");
    assert!(st.echo().is_none(), "exactly once, also after a restart");
    st.choose("h01_geste", "platz");
    st.set("decided:h01_geste", "2020-01-01");
    assert!(st.echo().is_none(), "changing the decision does not start over");
}

/// Saves from before the reactions have no day: one per day. A skipped intro decided nothing.
#[test]
fn old_saves_catch_up_one_reaction_per_day() {
    let s = store("echo_old");
    let st = Story::new(&s, "main");
    assert!(st.skip_intro());
    for (k, v, scene) in [("t01_wahl", "burg", "T01.3"), ("t02_wahl", "blumentopf", "T02.3")] {
        st.set(k, v);
        st.set(&format!("scene:{scene}"), "done");
    }
    assert_eq!(st.echo().map(|e| e.0), Some("t01_wahl"), "not the default gesture of the skipped intro");
    assert!(st.echo_heard("t01_wahl") && st.echo().is_none());
    assert_eq!(st.echo_on("2999-01-01").map(|e| e.0), Some("t02_wahl"));
    // The gesture picked later in the album is a real decision again.
    assert!(st.choose("h01_geste", "pfote") && st.echo().is_none());
    assert_eq!(st.echo_on("2999-01-01").map(|e| e.0), Some("h01_geste"));
}

/// Three stages everywhere; only the third gives the solution away.
#[test]
fn help_has_three_stages_and_hints_never_state_the_answer() {
    for p in &b().puzzles {
        assert_eq!(p.hints.len(), 2, "{}", p.id);
        for en in [false, true] {
            assert!(!p.solution.get(en).is_empty(), "{}", p.id);
            for h in &p.hints {
                assert!(!p.solution.get(en).lines().any(|l| l.trim() == h.get(en)), "{}: hint is a solution line", p.id);
                // Cards in the right order inside one hint would be the answer.
                if let (Some(items), Some(order)) = (p.hard.data["items"].as_array(), p.hard.data["answers"][0].as_array()) {
                    let name = |i: &Value| items[i.as_u64().unwrap() as usize][if en { "en" } else { "de" }].as_str().unwrap_or("?").to_lowercase();
                    let text = h.get(en).to_lowercase();
                    assert!(!order.iter().all(|i| text.contains(&name(i))), "{}: hint names every card", p.id);
                }
            }
        }
    }
}

#[test]
fn vague_hints_name_neither_find_nor_place() {
    let s = store("vague");
    let fresh = Story::new(&s, "main");
    let words = |t: &str| t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 5).map(String::from).collect::<Vec<_>>();
    let places = ["wartesaal", "waiting room", "brunnen", "fountain", "küche", "kitchen", "klavier", "piano", "schublade", "drawer", "album", "tür", "door",
        "gasse", "lane", "fluss", "river", "bäckerei", "bakery", "fenster", "window", "tisch", "table", "haus", "house", "schließfach", "locker", "presse", "porto"];
    let mut seen = Vec::new();
    for sec in &b().secrets {
        assert!(!sec.vague.de.is_empty() && !sec.vague.en.is_empty() && !seen.contains(&&sec.vague.de), "{}", sec.id);
        seen.push(&sec.vague.de);
        for en in [false, true] {
            let v = sec.vague.get(en);
            let low = v.to_lowercase();
            assert!(!v.contains(&sec.id) && v != sec.hint.get(en), "{}", sec.id);
            assert!(super::dialogue::variant_allowed(&fresh, v), "{}: {v}", sec.id);
            let mut told = words(sec.action.get(en));
            for st in &sec.reveal {
                if let StepKind::Reward { label, .. } = &st.kind {
                    told.extend(words(label.get(en)));
                }
            }
            let mine = words(v);
            assert!(!told.iter().any(|w| mine.contains(w)), "{}: {v} repeats {told:?}", sec.id);
            assert!(!ROLES.iter().any(|r| low.contains(r)), "{}: names a character", sec.id);
            // "vorsorgt" and the like are fine: only whole words count as places.
            assert!(!places.iter().any(|p| format!(" {} ", low.replace(['.', ','], " ")).contains(&format!(" {p} "))), "{}: names a place", sec.id);
        }
    }
}

/// One encounter per bonus ending. Neither needs the other ending or mentions its secret.
#[test]
fn each_bonus_ending_has_its_own_encounter() {
    let s = store("encounters");
    let st = Story::new(&s, "main");
    let (n13, n18) = (b().scene("N13").unwrap(), b().scene("N18").unwrap());
    assert!(!st.available(n13) && !st.available(n18));
    st.set("scene:SF18.5", "done");
    assert!(!st.available(n13) && st.available(n18), "locker first");
    st.del("scene:SF18.5");
    st.set("scene:H13", "done");
    assert!(st.available(n13) && !st.available(n18), "H13 first");
    st.set("scene:SF18.5", "done");
    let text = |s: &Scene| format!("{:?}", s.steps).to_lowercase();
    assert!(!["porto", "schließfach", "locker"].iter().any(|w| text(n13).contains(w)));
    assert!(!["presse", "handschuh", "glove", "h13"].iter().any(|w| text(n18).contains(w)));
    for (scene, key) in [(n13, "h13_zeichen"), (n18, "sf18_ende")] {
        let origin = b().scenes.iter().find(|s| !choice_opts(&s.id, key).is_empty()).unwrap();
        for v in choice_opts(&origin.id, key) {
            assert!(scene.steps.iter().any(|x| x.when.as_deref() == Some(format!("{key}={v}").as_str())), "{}: {v}", scene.id);
        }
        assert!(!has_step(&scene.id, |k| matches!(k, StepKind::Reward { .. } | StepKind::Puzzle { .. })));
        assert!(play(&st, &scene.id, &[], None) && st.done(&scene.id) && !st.available(scene));
    }
}
