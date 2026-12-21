//! Deterministic answers for questions about unrevealed clues. Never send these
//! questions to a streaming model or remember guesses as facts about the player.
use super::Story;

pub fn guarded_reply(st: &Story, input: &str, en: bool) -> Option<&'static str> {
    let text = input.to_lowercase();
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
