//! Deterministic answers for questions about unrevealed clues. Never send these
//! questions to a streaming model or remember guesses as facts about the player.
use super::Story;

pub fn guarded_reply(st: &Story, input: &str, en: bool) -> Option<&'static str> {
    let text = input.to_lowercase();
    if matches!(text.trim().trim_end_matches(['?', '!', '.']).trim_end(),
        "rätseltipp" | "rätselhilfe" | "tipp zum rätsel" | "gib mir einen rätseltipp"
        | "kannst du mir beim rätsel helfen" | "puzzle hint" | "give me a puzzle hint" | "help with my puzzle")
    {
        if let Some((p, scene)) = st.last_puzzle() {
            if st.started(&scene.id) && !st.done(&scene.id) && !st.solved(&p.id) {
                let key = format!("hint:{}", p.id);
                let shown = st.num(&key).max(0) as usize;
                if let Some(hint) = p.hints.get(shown) {
                    st.set(&key, &(shown + 1).to_string());
                    return Some(hint.get(en));
                }
                return Some(if en { "Shall we solve it together? Choose “Solve together” in the puzzle." }
                    else { "Sollen wir es zusammen versuchen? Tippe im Rätsel auf „Gemeinsam lösen“." });
            }
        }
        return Some(if en { "Open a puzzle in the story first. Then I can give you a hint." }
            else { "Öffne erst ein Rätsel in der Geschichte. Dann kann ich dir einen Tipp geben." });
    }
    let any = |words: &[&str]| words.iter().any(|w| text.contains(w));
    let bell = any(&["in der glocke", "in die glocke", "in dieser glocke", "in der großen glocke",
        "in the bell", "inside the bell", "inside that bell", "in that bell", "stille glocke", "silent bell"])
        || (any(&["glocke", "bell "]) && any(&["milla", "roki", "handschuh", "fäustling", "mitten", "glove", "wartesaal", "waiting room", "versteck", "hidden"]));
    if bell && !st.done("H06") {
        return Some(if en { "My ears are pricked up too. Shall we look together when we get there?" }
            else { "Meine Ohren sind auch schon gespitzt. Schauen wir zusammen nach, wenn wir dort sind?" });
    }
    let letters = any(&["blauen brief", "blaue brie", "blauen umschläg", "blue letter", "blue envelope"])
        || (any(&["milla", "luna"]) && any(&["vermerk", "bedingung", "brief", "umschlag", "letter", "envelope", "delivery note"]));
    if letters && !st.done("H08") {
        return Some(if en { "Let’s leave the seals intact. When we reach the post office, we can look at the envelopes together." }
            else { "Lassen wir die Siegel heil. Wenn wir bei der Post sind, schauen wir uns die Umschläge zusammen an." });
    }
    None
}

#[test]
fn chat_hints_follow_the_open_puzzle_without_solving_it() {
    let store = crate::game::test_store("chat_clue");
    let st = Story::new(&store, "main");
    let ask = || guarded_reply(&st, "Rätseltipp?", false).unwrap();
    let empty = ask();
    st.set("last_puzzle", "P01");
    assert_eq!(ask(), empty);
    st.set("scene:H04", "1");
    let p = super::book().puzzle("P01").unwrap();
    assert_eq!(ask(), p.hints[0].get(false));
    assert_eq!(guarded_reply(&st, "Puzzle hint", true), Some(p.hints[1].get(true)));
    assert!(ask().contains("Gemeinsam lösen"));
    assert!(!st.solved("P01"));
    assert_eq!(st.num("hint:P01"), 2);
    st.set("scene:H04", "done");
    assert_eq!(ask(), empty);
}

/// Optional rewordings are untrusted. Keep the written original when a variant
/// invents one of the protected reveals, a tool request, or an extra paragraph.
pub fn variant_allowed(st: &Story, line: &str) -> bool {
    let s = line.to_lowercase();
    let mentions = |items: &[&str]| items.iter().any(|item| s.contains(item));
    !s.trim().is_empty() && s.chars().count() <= 240 && !s.contains(['\n', '\r', '<', '>', '{', '}'])
        && (st.done("H06") || !mentions(&["fäustling", "faeustling", "handschuh", " mitten", "mitten.", "glove", "rote wolle", "red wool"]))
        && (st.done("H08") || !mentions(&["bitte zustellen", "please deliver", "zuerst geschrieben", "written to me first",
            "millas erster brief", "milla's first letter", "milla’s first letter", "zustellbedingung"]))
}
