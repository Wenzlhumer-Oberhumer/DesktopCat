//! Puzzle checks. Every check looks at the *reached state* or the given answer, never at one
//! fixed click sequence, so every valid order counts (P03, M03, …). No penalties anywhere.
//!
//! Kinds and their `hard.data`:
//! - `order`   {items:[Text], answers:[[idx…]]}            arrange items
//! - `seq`     {symbols:[Text], len:n, answers:[[idx…]]}    sequence with repeats (T02)
//! - `free`    {items:[Text]}                               any arrangement of all items
//! - `pick`    {opts:[Text], answer:[idx…]}                 any listed index is right
//! - `numbers` {fields:[Text], answers:[["7","1","4"]]}     integer-aware compare per field
//! - `text`    {shown:Text, answers:["SCHILD"], answers_en:["SIGN"]}   letters only, case-free
//! - `bits`    {n:4, labels:[Text]?, answer:"0110"}          n switches (keeps a leading 0)
//! - `toggles` {lamps:[Text], buttons:[{label:Text, mask:[idx…]}], start:[0|1], goal:[0|1]}
//! - `grid`    {cols, rows, start:"A3", goal:"C1", blocked:["B2"], steps:4, checkpoints:{"2":"A1"}}
//! - `lights`  {start:[9×0|1], min:5}                        3×3 lights-out, solved when all off
//! - `balance` {n:8, weighings:2, answers:["2"]}             M02: find the heavy parcel, then the digit
//! - `phrase`  {knock:2, answers:["DUBISTHIERZUHAUSE"], cards:[Text]}    H13 door and receipt

use super::{norm, Puzzle};
use serde_json::Value;

#[derive(Debug, Clone)]
pub enum Answer {
    Order(Vec<usize>),
    Pick(usize),
    Numbers(Vec<String>),
    Text(String),
    Bits(Vec<bool>),
    /// toggles / lights: the buttons pressed so far, in any order.
    Presses(Vec<usize>),
    /// grid: cells visited after the start ("A2", "A1", …).
    Path(Vec<String>),
    /// balance: (picked parcel, heavy parcel of this attempt, guaranteed-weighings answer).
    Balance { picked: usize, heavy: usize, digit: String },
    /// phrase: knocks counted and the typed (or card-ordered) sentence.
    Phrase { knocks: usize, text: String },
}

fn ints(v: &Value) -> Vec<usize> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect()).unwrap_or_default()
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

/// The field label carries the sign (T05 "Zweite Drehung (−)"), so a typed '+', '-' or '−' is
/// accepted and ignored on both sides.
fn same_field(a: &str, b: &str) -> bool {
    let unsign = |s: &str| s.trim().trim_start_matches(['+', '-', '\u{2212}']).trim().to_string();
    let (a, b) = (unsign(a), unsign(b));
    match (a.parse::<i64>(), b.parse::<i64>()) {
        (Ok(x), Ok(y)) => x == y,
        _ => norm(&a) == norm(&b),
    }
}

/// Toggle state after pressing `presses` (each press flips every lamp in the button's mask).
pub fn toggles_state(data: &Value, presses: &[usize]) -> Vec<bool> {
    let mut st: Vec<bool> = ints(&data["start"]).iter().map(|&x| x == 1).collect();
    let buttons = data["buttons"].as_array().cloned().unwrap_or_default();
    for &p in presses {
        if let Some(b) = buttons.get(p) {
            for i in ints(&b["mask"]) {
                if let Some(s) = st.get_mut(i) {
                    *s = !*s;
                }
            }
        }
    }
    st
}

/// 3×3 lights-out: a press flips the window and its orthogonal neighbours (no wrap-around).
pub fn lights_state(start: &[bool], presses: &[usize]) -> Vec<bool> {
    let mut st = start.to_vec();
    for &p in presses {
        if p > 8 {
            continue;
        }
        let (r, c) = (p / 3, p % 3);
        for (dr, dc) in [(0i32, 0i32), (-1, 0), (1, 0), (0, -1), (0, 1)] {
            let (nr, nc) = (r as i32 + dr, c as i32 + dc);
            if (0..3).contains(&nr) && (0..3).contains(&nc) {
                let i = (nr * 3 + nc) as usize;
                st[i] = !st[i];
            }
        }
    }
    st
}

/// "A3" → (col 0, row 3).
pub fn cell(name: &str) -> Option<(i32, i32)> {
    let mut ch = name.trim().chars();
    let c = ch.next()?.to_ascii_uppercase();
    let r: i32 = ch.as_str().parse().ok()?;
    Some(((c as u8).checked_sub(b'A')? as i32, r))
}

pub fn check(p: &Puzzle, a: &Answer, en: bool) -> bool {
    let d = &p.hard.data;
    match (p.hard.kind.as_str(), a) {
        ("free", Answer::Order(seq)) => {
            let n = d["items"].as_array().map_or(0, Vec::len);
            let mut s = seq.clone();
            s.sort_unstable();
            s == (0..n).collect::<Vec<_>>()
        }
        ("order" | "seq", Answer::Order(seq)) => d["answers"].as_array().is_some_and(|all| all.iter().any(|ans| ints(ans) == *seq)),
        ("pick", Answer::Pick(i)) => ints(&d["answer"]).contains(i),
        ("numbers", Answer::Numbers(f)) => d["answers"].as_array().is_some_and(|all| {
            all.iter().any(|ans| {
                let ans = strs(ans);
                ans.len() == f.len() && ans.iter().zip(f).all(|(x, y)| same_field(x, y))
            })
        }),
        ("text", Answer::Text(t)) => {
            let key = if en && d.get("answers_en").is_some() { "answers_en" } else { "answers" };
            strs(&d[key]).iter().any(|x| norm(x) == norm(t))
        }
        ("bits", Answer::Bits(b)) => {
            let s: String = b.iter().map(|&x| if x { '1' } else { '0' }).collect();
            d["answer"].as_str() == Some(s.as_str())
        }
        ("toggles", Answer::Presses(ps)) => {
            let goal: Vec<bool> = ints(&d["goal"]).iter().map(|&x| x == 1).collect();
            toggles_state(d, ps) == goal
        }
        ("lights", Answer::Presses(ps)) => {
            let start: Vec<bool> = ints(&d["start"]).iter().map(|&x| x == 1).collect();
            start.len() == 9 && lights_state(&start, ps).iter().all(|&x| !x)
        }
        ("grid", Answer::Path(path)) => grid_ok(d, path),
        ("balance", Answer::Balance { picked, heavy, digit }) => {
            picked == heavy && strs(&d["answers"]).iter().any(|x| same_field(x, digit))
        }
        ("phrase", Answer::Phrase { knocks, text }) => {
            *knocks as u64 == d["knock"].as_u64().unwrap_or(0) && strs(&d["answers"]).iter().any(|x| norm(x) == norm(text))
        }
        _ => false,
    }
}

fn grid_ok(d: &Value, path: &[String]) -> bool {
    let (cols, rows) = (d["cols"].as_i64().unwrap_or(3) as i32, d["rows"].as_i64().unwrap_or(3) as i32);
    let Some(mut at) = d["start"].as_str().and_then(cell) else { return false };
    let blocked: Vec<(i32, i32)> = strs(&d["blocked"]).iter().filter_map(|c| cell(c)).collect();
    if path.len() as i64 != d["steps"].as_i64().unwrap_or(-1) {
        return false;
    }
    for (i, step) in path.iter().enumerate() {
        let Some(n) = cell(step) else { return false };
        let inside = (0..cols).contains(&n.0) && (1..=rows).contains(&n.1);
        if !inside || blocked.contains(&n) || (n.0 - at.0).abs() + (n.1 - at.1).abs() != 1 {
            return false;
        }
        if let Some(cp) = d["checkpoints"].get((i + 1).to_string()).and_then(Value::as_str) {
            if cell(cp) != Some(n) {
                return false;
            }
        }
        at = n;
    }
    d["goal"].as_str().and_then(cell) == Some(at)
}

/// Picks the heavy parcel for an M02 attempt and keeps it until the attempt ends (also across
/// restarts), so the position never changes mid-attempt.
pub fn balance_heavy(story: &super::Story, id: &str, n: usize) -> usize {
    let key = format!("puzzle:{id}:heavy");
    if let Some(v) = story.get(&key).and_then(|v| v.parse::<usize>().ok()) {
        return v.min(n.saturating_sub(1));
    }
    let h = new_heavy(n);
    story.set(&key, &h.to_string());
    h
}

pub(crate) fn new_heavy(n: usize) -> usize {
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(7);
    heavy_from(seed, n)
}

/// Windows clocks tick in 100 ns, so raw nanos mod 8 only ever gave 0 or 4: mix the bits first
/// (splitmix64 finaliser).
pub fn heavy_from(seed: u128, n: usize) -> usize {
    let mut z = (seed as u64 ^ (seed >> 64) as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) % n.max(1) as u64) as usize
}

/// Result of one weighing: -1 left heavier, 0 equal, 1 right heavier. Unequal counts tip to the
/// side with more parcels (the UI only weighs equal counts).
pub fn weigh(left: &[usize], right: &[usize], heavy: usize) -> i32 {
    if left.len() != right.len() {
        return if left.len() > right.len() { -1 } else { 1 };
    }
    match (left.contains(&heavy), right.contains(&heavy)) {
        (true, false) => -1,
        (false, true) => 1,
        _ => 0,
    }
}
