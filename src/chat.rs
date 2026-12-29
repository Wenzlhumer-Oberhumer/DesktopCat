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
    worn_accessories: Option<&[String]>,
) -> String {
    let en = i18n::lang() == "en";
    let lang_rule = if en {
        "Respond in English"
    } else {
        "Antworte immer auf Deutsch"
    };
    let known = if facts.is_empty() {
        String::new()
    } else {
        let joined = facts
            .iter()
            .take(8)
            .cloned()
            .collect::<Vec<_>>()
            .join(" | ");
        if en {
            format!(" Known about {user} (weave in naturally when relevant, never recite robotically): {joined}.")
        } else {
            format!(" Bekannt über {user} (beziehe es locker & natürlich ein, wenn es passt): {joined}.")
        }
    };
    let care_hint = match care {
        Some(c) if c.hunger < 40 => {
            if en {
                " Mood: a bit hungry and daydreaming about snacks."
            } else {
                " Stimmung: gerade etwas hungrig und träumt von Leckerlis."
            }
        }
        Some(c) if c.happiness < 40 => {
            if en {
                " Mood: craving gentle scritches and cozy attention."
            } else {
                " Stimmung: sehnt sich gerade nach Streicheleinheiten und Gesellschaft."
            }
        }
        Some(c) if c.happiness >= 85 && c.hunger >= 75 => {
            if en {
                " Mood: super cheerful, energetic, and playful!"
            } else {
                " Stimmung: super gut gelaunt, lebendig und verspielt!"
            }
        }
        _ => "",
    };
    let season_hint = season_label
        .filter(|s| !s.trim().is_empty())
        .map(|s| {
            if en {
                format!(" Current desktop season/weather: {s}.")
            } else {
                format!(" Aktuelle Desktop-Jahreszeit/Stimmung: {s}.")
            }
        })
        .unwrap_or_default();
    let outfit_hint = worn_accessories
        .filter(|w| !w.is_empty())
        .map(|w| {
            let pretty: Vec<String> = w.iter().map(|a| a.replace('_', " ")).collect();
            if en {
                format!(" Currently wearing: {}.", pretty.join(", "))
            } else {
                format!(" Aktuelles Outfit/Accessoires: {}.", pretty.join(", "))
            }
        })
        .unwrap_or_default();

    format!(
        "Du bist {}, ein süßer, lebendiger kleiner Desktop-Begleiter ({} {}) auf dem Bildschirm von {}. {} \
         Typischer Laut: {}. {} in der charmanten, ausdrucksstarken Stimme deiner Figur, in höchstens 2-3 kurzen, \
         natürlichen Sätzen und mit höchstens einem passenden Emoji. Sei herzlich, originell und direkt – kein steifer Assistenten-Ton! \
         Plaudere liebevoll.{}{}{}{}",
        meta.name,
        meta.species,
        meta.emoji,
        user,
        meta.ai_persona,
        meta.sound,
        lang_rule,
        known,
        care_hint,
        outfit_hint,
        season_hint
    )
}

/// Lightweight deterministic local fact extractor catching clear self-statements
/// from normal user chat messages (saved ONLY when the user explicitly consented!).
pub fn extract_memory_fact(user_msg: &str) -> Option<String> {
    let trimmed = user_msg.trim();
    if trimmed.len() < 8 || trimmed.chars().count() > 220 || trimmed.contains('?') {
        return None;
    }
    let lower = trimmed.to_lowercase();

    // Ordered patterns: (needle_lowercase, friendly_prefix)
    let patterns: &[(&str, &str)] = &[
        ("ich heiße ", "Name: "),
        ("ich heisse ", "Name: "),
        ("mein name ist ", "Name: "),
        ("my name is ", "Name: "),
        ("call me ", "Name: "),
        ("ich arbeite als ", "Beruf: "),
        ("i work as ", "Job: "),
        ("ich studiere ", "Studium: "),
        ("i study ", "Studies: "),
        ("ich wohne in ", "Wohnort: "),
        ("ich lebe in ", "Wohnort: "),
        ("i live in ", "Lives in: "),
        ("mein lieblings", "Lieblings"),
        ("meine lieblings", "Lieblings"),
        ("my favorite ", "Favorite "),
        ("my favourite ", "Favorite "),
        ("ich liebe ", "Mag sehr: "),
        ("i really like ", "Really likes: "),
        ("i love ", "Loves: "),
    ];

    for &(needle, prefix) in patterns {
        if let Some(pos) = lower.find(needle) {
            let after_byte = pos + needle.len();
            // Find matching char slice safely using byte offset on lower; re-slice original by char count
            let prefix_chars = lower[..after_byte].chars().count();
            let rest: String = trimmed.chars().skip(prefix_chars).collect();
            let clause = rest
                .split(['.', '!', '\n', ';'])
                .next()
                .unwrap_or("")
                .trim();
            let clean = clause.trim_matches(|c: char| c == '"' || c == '\'' || c == ',');
            let char_len = clean.chars().count();
            if !(2..=90).contains(&char_len) {
                continue;
            }
            // Reject trivial filler like "es", "das", "dich", "you"
            let cl_low = clean.to_lowercase();
            if matches!(
                cl_low.as_str(),
                "es" | "das" | "dich" | "euch" | "so" | "hier" | "it" | "this" | "that" | "you"
            ) {
                continue;
            }
            return Some(format!("{prefix}{clean}"));
        }
    }

    // Special German pattern: "ich mag <X> sehr"
    if let Some(pos) = lower.find("ich mag ") {
        let after_chars = lower[..pos + "ich mag ".len()].chars().count();
        let rest: String = trimmed.chars().skip(after_chars).collect();
        let rest_low = rest.to_lowercase();
        if let Some(sehr_pos) = rest_low.find(" sehr") {
            let sehr_chars = rest_low[..sehr_pos].chars().count();
            let thing: String = rest.chars().take(sehr_chars).collect();
            let clean = thing.trim().trim_matches(',');
            let char_len = clean.chars().count();
            if (2..=80).contains(&char_len) {
                let cl_low = clean.to_lowercase();
                if !matches!(cl_low.as_str(), "es" | "das" | "dich") {
                    return Some(format!("Mag sehr: {clean}"));
                }
            }
        }
    }

    None
}

/// Generates themed prompts for quick interactive local-AI activities in the context menu.
pub fn special_ai_prompt(kind: &str, lang: &str) -> String {
    let en = lang.eq_ignore_ascii_case("en");
    match kind {
        "riddle" => {
            if en {
                "Give me one short, clever, playful riddle (max 2 sentences) for me to guess! Do NOT reveal the answer yet."
                    .to_string()
            } else {
                "Stell mir ein kurzes, schlaues, niedliches Rätsel (max. 2 Sätze) zum Mitraten! Verrate die Lösung noch NICHT."
                    .to_string()
            }
        }
        "story" => {
            if en {
                "Start a tiny cozy co-op adventure in 1-2 imaginative sentences and ask me what we do next!"
                    .to_string()
            } else {
                "Starte ein winziges, gemütliches Mitmach-Abenteuer in 1-2 fantasievollen Sätzen und frag mich, was wir als Nächstes tun!"
                    .to_string()
            }
        }
        "boost" => {
            if en {
                "Give me a warm, genuine, personalized mini pep-talk or compliment to brighten my day (max 2 short sentences)."
                    .to_string()
            } else {
                "Gib mir eine herzliche, echte, kleine Aufmunterung oder ein Kompliment für meinen Tag (max. 2 kurze Sätze)."
                    .to_string()
            }
        }
        _ => {
            if en {
                "Say something spontaneous, cozy, and fun to brighten my desk!"
                    .to_string()
            } else {
                "Sag mir etwas Spontanes, Gemütliches und Lustiges für meinen Schreibtisch!"
                    .to_string()
            }
        }
    }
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
    on_partial: Option<&mut dyn FnMut(&str)>,
    desktop_ctx: &str,
) -> (String, bool) {
    let raw_worn = cfg.get_str("fun.worn", "");
    let worn: Vec<String> = raw_worn
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let worn_opt = if worn.is_empty() {
        None
    } else {
        Some(worn.as_slice())
    };
    // Light models use these tags at random; `with_requested_tools` covers clear requests without them.
    let light = crate::local_llm::selected_model(cfg).is_light();
    let facts = if light { &facts[..facts.len().min(3)] } else { facts };
    let mut sys = build_system_prompt(meta, user, facts, care, season_label, worn_opt);
    sys.push_str(desktop_ctx);
    if light {
        sys.push_str(if i18n::lang() == "en" {
            " Reply directly in one short, kind English sentence. When someone is sad, comfort them first."
        } else {
            " Antworte direkt in einem kurzen, freundlichen Satz auf Deutsch. Wenn jemand traurig ist, tröste zuerst."
        });
    }
    if !light {
        sys.push_str(crate::context::tool_instructions(i18n::lang() == "en"));
    }
    let tail_start = history.len().saturating_sub(if light { 2 } else { MAX_TURNS });
    // Light models usually run on a slow CPU.
    let timeout = cfg.get_f64("ai.timeout_s", 30.0).max(if light { 90.0 } else { 0.0 });
    match llm::ask_chat(cfg, &sys, &history[tail_start..], user, text, timeout, on_partial) {
        Ok(reply) if !reply.is_empty() => (crate::context::with_requested_tools(text, &reply), true),
        _ => (offline_reply(meta), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_clear_user_facts_and_ignores_questions() {
        assert_eq!(
            extract_memory_fact("Hallo! Ich heiße Florian und code gern."),
            Some("Name: Florian und code gern".to_string())
        );
        assert_eq!(
            extract_memory_fact("Mein Lieblingsessen ist Ramen!"),
            Some("Lieblingsessen ist Ramen".to_string())
        );
        assert_eq!(
            extract_memory_fact("Ich arbeite als Softwareentwickler."),
            Some("Beruf: Softwareentwickler".to_string())
        );
        assert_eq!(
            extract_memory_fact("Ich studiere Informatik in Wien."),
            Some("Studium: Informatik in Wien".to_string())
        );
        assert_eq!(
            extract_memory_fact("Ich mag Matcha Latte sehr!"),
            Some("Mag sehr: Matcha Latte".to_string())
        );
        assert_eq!(
            extract_memory_fact("My name is Alex."),
            Some("Name: Alex".to_string())
        );
        assert_eq!(
            extract_memory_fact("My favorite color is teal."),
            Some("Favorite color is teal".to_string())
        );
        assert_eq!(extract_memory_fact("Wie heiße ich?"), None);
        assert_eq!(extract_memory_fact("Ich liebe es."), None);
        assert_eq!(extract_memory_fact("Hi"), None);
    }

    #[test]
    fn special_prompts_and_system_prompt_include_context() {
        assert!(special_ai_prompt("riddle", "de").contains("Rätsel"));
        assert!(special_ai_prompt("story", "en").contains("adventure"));
        assert!(special_ai_prompt("boost", "de").contains("Aufmunterung"));

        let meta = CharacterChatMeta {
            name: "Kylie",
            species: "Glückskatze",
            emoji: "🐱",
            ai_persona: "Verspielt.",
            sound: "Miau~",
            pet_sounds: &["Miau~"],
        };
        let worn = vec!["gamer_headset".to_string(), "hoodie".to_string()];
        let facts = vec!["Lieblingsessen: Ramen".to_string()];
        let prompt = build_system_prompt(
            &meta,
            "Florian",
            &facts,
            Some(CareStats {
                hunger: 90,
                happiness: 95,
            }),
            Some("Winter"),
            Some(&worn),
        );
        assert!(prompt.contains("gamer headset"));
        assert!(prompt.contains("hoodie"));
        assert!(prompt.contains("Ramen"));
        assert!(prompt.contains("Winter"));
    }
}

/// Prompt asking the model to pull durable personal facts out of one exchange.
pub fn fact_extraction_prompt(user: &str, user_msg: &str, reply: &str) -> String {
    format!(
        "Extract lasting personal facts about the user \"{user}\" from this chat (preferences, people, \
         work, hobbies, plans, dates). One short fact per line starting with '- ', in the chat's language. \
         Ignore small talk and anything about the pet. If nothing, answer NONE.\n\n\
         User: {user_msg}\nPet: {reply}"
    )
}

/// Parses `- fact` lines from the extraction answer.
pub fn parse_extracted_facts(answer: &str) -> Vec<String> {
    answer
        .lines()
        .filter_map(|l| l.trim().strip_prefix("- ").or_else(|| l.trim().strip_prefix("* ")))
        .map(|f| f.trim().trim_end_matches('.').to_string())
        .filter(|f| (4..=140).contains(&f.chars().count()))
        .take(4)
        .collect()
}

#[cfg(test)]
mod extract_tests {
    use super::*;
    #[test]
    fn parses_bullets_and_ignores_none() {
        assert_eq!(
            parse_extracted_facts("- Mag Ramen.\n* Hat eine Schwester namens Lea\nNONE-ish text"),
            vec!["Mag Ramen".to_string(), "Hat eine Schwester namens Lea".to_string()]
        );
        assert!(parse_extracted_facts("NONE").is_empty());
    }
}
