use chrono::{DateTime, Local};
use rand::Rng;

use crate::i18n;
use crate::memory_store::MemoryStore;

pub const LEVEL_THRESHOLDS: [i64; 8] = [0, 25, 75, 150, 300, 500, 800, 1200];

pub fn get_level_name(lvl: usize) -> &'static str {
    let en = i18n::lang() == "en";
    match lvl {
        1 => if en { "Acquaintances" } else { "Bekannte" },
        2 => if en { "Buddies" } else { "Kumpel" },
        3 => if en { "Friends" } else { "Freunde" },
        4 => if en { "Good Friends" } else { "Gute Freunde" },
        5 => if en { "Best Friends" } else { "Beste Freunde" },
        6 => if en { "Soulmates" } else { "Seelenverwandte" },
        7 => if en { "Inseparable" } else { "Unzertrennlich" },
        8 => if en { "Eternal Legends" } else { "Ewige Legenden" },
        _ => if en { "Friends" } else { "Freunde" },
    }
}

pub fn get_level_reward(lvl: usize) -> (&'static str, Option<&'static str>) {
    let en = i18n::lang() == "en";
    match lvl {
        1 => (if en { "Default" } else { "Standard" }, None),
        2 => (if en { "Bow" } else { "Schleife" }, Some("bow")),
        3 => (if en { "Bandana" } else { "Halstuch" }, Some("bandana")),
        4 => (if en { "Scarf" } else { "Schal" }, Some("scarf")),
        5 => (if en { "Party Hat" } else { "Partyhut" }, Some("party_hat")),
        6 => (if en { "Sunglasses Pose" } else { "Sonnenbrille-Pose" }, Some("sunglasses")),
        7 => (if en { "Crown" } else { "Krone" }, Some("crown")),
        8 => (if en { "Golden Sparkle" } else { "Goldener Glanz" }, Some("gold_sparkle")),
        _ => ("", None),
    }
}

pub fn daily_limit(kind: &str) -> i64 {
    match kind {
        "chat" => 20,
        "treat" | "wash" | "yarn" | "play" => 10,
        "bubble" => 15,
        "season_prop" => 10,
        _ => 9999,
    }
}

pub fn points_per_event(kind: &str) -> i64 {
    match kind {
        "bubble" | "chat" => 1,
        "yarn" | "treat" => 2,
        "play" | "wash" | "quiz" | "curious" => 3,
        "pomodoro" | "season_prop" => 5,
        _ => 1,
    }
}

pub fn level_for(points: i64) -> (usize, f64) {
    let pts = points.max(0);
    for i in (0..LEVEL_THRESHOLDS.len()).rev() {
        if pts >= LEVEL_THRESHOLDS[i] {
            let level = i + 1;
            if level >= LEVEL_THRESHOLDS.len() {
                return (8, 1.0);
            }
            let cur_t = LEVEL_THRESHOLDS[i];
            let next_t = LEVEL_THRESHOLDS[i + 1];
            let span = (next_t - cur_t).max(1) as f64;
            let prog = ((pts - cur_t) as f64 / span).clamp(0.0, 1.0);
            return (level, prog);
        }
    }
    (1, 0.0)
}

pub fn add_friendship_points(
    store: &MemoryStore,
    kind: &str,
    date_str: Option<&str>,
) -> (i64, bool, usize) {
    let owned_date;
    let d = match date_str {
        Some(s) => s,
        None => {
            owned_date = Local::now().format("%Y-%m-%d").to_string();
            &owned_date
        }
    };
    let quest_kind = kind;
    let kind = if kind == "chat_question" { "chat" } else { kind };
    let limit = daily_limit(kind);
    let pts = points_per_event(kind);
    if let Ok(day) = d.parse() {
        crate::game::bonds::learn_from(store, kind, day);
    }
    let (old_pts, new_pts) = store.award_friendship(kind, d, limit, pts);
    if let Some(done) = crate::quests::record(store, quest_kind) {
        crate::app::log_line(&format!("Quest erledigt: {done}"));
        store.set_stat("quest_toast", &done);
    }
    let (old_lvl, _) = level_for(old_pts);
    let (new_lvl, _) = level_for(new_pts);
    (new_pts - old_pts, new_lvl > old_lvl, new_lvl)
}

pub fn generate_photobox_filename(now: Option<DateTime<Local>>) -> String {
    let dt = now.unwrap_or_else(Local::now);
    format!("Foto_{}.png", dt.format("%Y-%m-%d_%H-%M-%S"))
}

pub fn photo_crop_rect(
    pet_x: i32,
    pet_y: i32,
    pet_w: i32,
    pet_h: i32,
    scr_x: i32,
    scr_y: i32,
    scr_w: i32,
    scr_h: i32,
) -> (i32, i32, i32, i32) {
    let side = ((pet_w.max(pet_h) as f64) * 1.7)
        .min(scr_w as f64)
        .min(scr_h as f64) as i32;
    let x = (pet_x + pet_w / 2 - side / 2).clamp(scr_x, scr_x + scr_w - side);
    let y = (pet_y + pet_h + ((side as f64 * 0.06) as i32) - side)
        .clamp(scr_y, scr_y + scr_h - side);
    (x, y, side, side)
}

const CAPTIONS_DE: &[&str] = &[
    "{pet} & {user} – beste Freunde 🐾",
    "Selfie-Time mit {pet}! 📸",
    "{user}s liebste Desktop-Katze 💖",
    "Heute schon gekuschelt? {pet} schon! 😺",
    "Team {pet} & {user} ✨",
    "Bitte lächeln… Miau! 😸",
    "{pet} war hier 🐾",
    "Arbeitspause mit {pet} ☕",
];

const CAPTIONS_EN: &[&str] = &[
    "{pet} & {user} – best friends 🐾",
    "Selfie time with {pet}! 📸",
    "{user}'s favourite desktop buddy 💖",
    "Team {pet} & {user} ✨",
    "Say cheese… meow! 😸",
    "{pet} was here 🐾",
];

pub fn photo_caption(pet: &str, user: &str) -> String {
    let pool = if i18n::lang() == "en" {
        CAPTIONS_EN
    } else {
        CAPTIONS_DE
    };
    let idx = rand::thread_rng().gen_range(0..pool.len());
    pool[idx].replace("{pet}", pet).replace("{user}", user)
}

pub fn build_wav_16bit_mono(sample_rate: u32, samples: &[i16]) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let byte_rate = sample_rate * 2;
    let mut buf = Vec::with_capacity((44 + data_bytes) as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&1u16.to_le_bytes()); // Mono
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes()); // block align
    buf.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        buf.extend_from_slice(&s.to_le_bytes());
    }
    buf
}

pub fn shutter_wav() -> Vec<u8> {
    let rate = 22050u32;
    let mut seed: u64 = 7;
    let mut next_f64 = || -> f64 {
        // Simple deterministic LCG matching seeded shutter click noise
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 11) as f64) / ((1u64 << 53) as f64)
    };
    let mut samples: Vec<i16> = Vec::new();
    for (start_ms, len_ms, vol) in [(0usize, 45usize, 0.55f64), (85, 60, 0.4)] {
        let start_idx = rate as usize * start_ms / 1000;
        while samples.len() < start_idx {
            samples.push(0);
        }
        let n = rate as usize * len_ms / 1000;
        for i in 0..n {
            let env = (1.0 - (i as f64 / n as f64)).powi(3);
            let noise = next_f64() * 2.0 - 1.0;
            samples.push((32767.0 * vol * env * noise) as i16);
        }
    }
    build_wav_16bit_mono(rate, &samples)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_math_and_shutter_wav() {
        assert_eq!(level_for(0), (1, 0.0));
        assert_eq!(level_for(25), (2, 0.0));
        assert_eq!(level_for(1200), (8, 1.0));
        assert_eq!(level_for(9999), (8, 1.0));
        let wav = shutter_wav();
        assert!(wav.starts_with(b"RIFF"));
        assert_eq!(&wav[8..12], b"WAVE");
    }
}
