use rand::Rng;

use crate::config::Config;
use crate::i18n;
use crate::llm;
use crate::pet_care::CareStats;

pub const MAX_TURNS: usize = 6;

pub struct CharacterChatMeta<'a> {
    pub name: &'a str,
    pub species: &'a str,
    pub emoji: &'a str,
    pub ai_persona: &'a str,
    pub sound: &'a str,
    pub pet_sounds: &'a [&'a str],
}

pub fn build_system_prompt(
    meta: &CharacterChatMeta<'_>,
    user: &str,
    facts: &[String],
    care: Option<CareStats>,
    season_label: Option<&str>,
) -> String {
    let lang_rule = if i18n::lang() == "en" {
        "Respond in English"
    } else {
        "Antworte immer auf Deutsch"
    };
    let known = if facts.is_empty() {
        String::new()
    } else {
        format!(" Bekannt über {user}: {}.", facts.iter().take(5).cloned().collect::<Vec<_>>().join(" | "))
    };
    let care_hint = match care {
        Some(c) if c.hunger < 40 => " Du hast gerade etwas Hunger.",
        Some(c) if c.happiness < 40 => " Du sehnst dich ein wenig nach Streicheleinheiten.",
        _ => "",
    };
    let season_hint = season_label
        .map(|s| format!(" Aktuelle Desktop-Jahreszeit/Stimmung: {s}."))
        .unwrap_or_default();

    format!(
        "Du bist {}, ein süßer kleiner Desktop-Begleiter ({} {}) auf dem Bildschirm von {}. {} \
         Typischer Laut: {}. {} in der Stimme deiner Figur, in höchstens 2 kurzen Sätzen und mit höchstens einem Emoji. \
         Du kannst nichts am PC steuern - plaudere nur liebevoll.{}{}{}",
        meta.name, meta.species, meta.emoji, user, meta.ai_persona, meta.sound, lang_rule, known, care_hint, season_hint
    )
}

pub fn offline_reply(meta: &CharacterChatMeta<'_>) -> String {
    if meta.pet_sounds.is_empty() {
        return format!("{} 🐾", meta.sound);
    }
    let idx = rand::thread_rng().gen_range(0..meta.pet_sounds.len());
    meta.pet_sounds[idx].to_string()
}

pub fn ask_chat_reply(
    cfg: &Config,
    meta: &CharacterChatMeta<'_>,
    user: &str,
    text: &str,
    history: &[(String, String)],
    facts: &[String],
    care: Option<CareStats>,
    season_label: Option<&str>,
) -> (String, bool) {
    let sys = build_system_prompt(meta, user, facts, care, season_label);
    let tail_start = history.len().saturating_sub(MAX_TURNS);
    let timeout = cfg.get_f64("ai.timeout_s", 30.0);
    match llm::ask_chat(cfg, &sys, &history[tail_start..], user, text, timeout) {
        Ok(reply) if !reply.is_empty() => (reply, true),
        _ => (offline_reply(meta), false),
    }
}
