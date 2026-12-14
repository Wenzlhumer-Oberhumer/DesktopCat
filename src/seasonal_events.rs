use chrono::{DateTime, Datelike, Local};

use crate::achievements::unlock_achievement_direct;
use crate::memory_store::MemoryStore;

#[derive(Debug, Clone, Copy)]
pub struct SeasonalQuest {
    pub id: &'static str,
    pub title: &'static str,
    pub desc: &'static str,
    pub stat: &'static str,
    pub target: i64,
    pub reward_title: &'static str,
    pub reward_acc: Option<&'static str>,
    pub ach_id: Option<&'static str>,
}

#[derive(Debug, Clone, Copy)]
pub struct SeasonalEvent {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub icon: &'static str,
    pub quests: &'static [SeasonalQuest],
}

pub const SEASONAL_EVENTS: &[SeasonalEvent] = &[
    SeasonalEvent {
        id: "halloween",
        title: "🎃 Halloween Spuk-Woche",
        subtitle: "Geisterstunde auf dem Desktop! Kürbisse stapeln & Süßes verteilen.",
        icon: "🎃",
        quests: &[
            SeasonalQuest {
                id: "hl_treats",
                title: "Süßes sonst gibt's Saures! 🍬",
                desc: "Gib deinem Tier 5 Leckerlis während des Events",
                stat: "quest_hl_treats",
                target: 5,
                reward_title: "Hexenhut 🧙",
                reward_acc: Some("party_hat"),
                ach_id: Some("ghost_hunter"),
            },
            SeasonalQuest {
                id: "hl_totem",
                title: "Kürbis-Totem bauen 🎃",
                desc: "Staple 1 gruseliges Kürbis-Totem auf dem Desktop",
                stat: "season_pumpkins_built",
                target: 1,
                reward_title: "Fledermausflügel 🦇",
                reward_acc: Some("bat_wings"),
                ach_id: None,
            },
        ],
    },
    SeasonalEvent {
        id: "winter",
        title: "🎄 Winter- & Weihnachtszauber",
        subtitle: "Schneeflocken auf Fenstern, Lichterketten, Schneepflug & Schneemänner!",
        icon: "🎄",
        quests: &[
            SeasonalQuest {
                id: "wt_bubbles",
                title: "Eisige Seifenblasen ❄️",
                desc: "Platze 10 Seifenblasen oder wirf Schneebälle",
                stat: "quest_wt_bubbles",
                target: 10,
                reward_title: "Kuschelschal 🧣",
                reward_acc: Some("scarf"),
                ach_id: Some("winter_elf"),
            },
            SeasonalQuest {
                id: "wt_snowmen",
                title: "Schneemann bauen ☃️",
                desc: "Baue 1 Schneemann aus 3 Schneebällen auf einem Fenster",
                stat: "season_snowmen_built",
                target: 1,
                reward_title: "Weihnachtsmütze 🎅",
                reward_acc: Some("santa_hat"),
                ach_id: None,
            },
        ],
    },
    SeasonalEvent {
        id: "spring",
        title: "🌸 Frühlings-Erwachen & Blütenzauber",
        subtitle: "Rosa Kirschblüten, kleine Hummeln und blühende Bonsais.",
        icon: "🌸",
        quests: &[
            SeasonalQuest {
                id: "sp_groom",
                title: "Großer Frühlingsputz 🧼",
                desc: "Verwöhne oder streichle dein Tier 3x",
                stat: "quest_sp_washes",
                target: 3,
                reward_title: "Blumenkranz 🌸",
                reward_acc: Some("flower_crown"),
                ach_id: None,
            },
            SeasonalQuest {
                id: "sp_bonsai",
                title: "Sakura-Bonsai pflegen 🌸",
                desc: "Setze 1 Kirschblüten-Bonsai auf dem Desktop zusammen",
                stat: "season_bonsais_built",
                target: 1,
                reward_title: "Blumenkranz 🌸",
                reward_acc: Some("flower_crown"),
                ach_id: None,
            },
        ],
    },
    SeasonalEvent {
        id: "summer",
        title: "☀️ Sommer-Sonne & Glühwürmchen",
        subtitle: "Seifenblasen, Glühwürmchen am Abend, Krabben & Sandburgen!",
        icon: "☀️",
        quests: &[
            SeasonalQuest {
                id: "sm_water",
                title: "Kühles Nass 🥣",
                desc: "Genieße 5 Sommer-Momente mit deinem Tier",
                stat: "quest_sm_water",
                target: 5,
                reward_title: "Cooler Fächer 🪭",
                reward_acc: Some("fan"),
                ach_id: None,
            },
            SeasonalQuest {
                id: "sm_castle",
                title: "Sandburg bauen 🏖️",
                desc: "Baue 1 Sandburg auf der Taskleiste oder einem Fenster",
                stat: "season_sandcastles_built",
                target: 1,
                reward_title: "Sonnenbrille 🕶️",
                reward_acc: Some("sunglasses"),
                ach_id: None,
            },
        ],
    },
    SeasonalEvent {
        id: "autumn",
        title: "🍂 Goldener Herbst & Laubrascheln",
        subtitle: "Bunte Ahornblätter, kleiner Igel und leuchtende Kürbislaternen.",
        icon: "🍂",
        quests: &[SeasonalQuest {
            id: "au_lantern",
            title: "Kürbislaternen stapeln 🏮",
            desc: "Baue 1 gemütlichen Kürbislaternen-Turm",
            stat: "season_pumpkins_built",
            target: 1,
            reward_title: "Teetasse 🍵",
            reward_acc: Some("teacup"),
            ach_id: None,
        }],
    },
    SeasonalEvent {
        id: "new_year",
        title: "🎆 Silvester & Feuerwerk",
        subtitle: "Bunte Raketen, Goldkonfetti und Funkenflug über allen Fenstern!",
        icon: "🎆",
        quests: &[SeasonalQuest {
            id: "ny_firework",
            title: "Feuerwerk zünden 🎆",
            desc: "Starte 3 Silvester-Feuerwerke",
            stat: "season_fireworks_launched",
            target: 3,
            reward_title: "Neujahrsbrille 🥳",
            reward_acc: Some("new_year"),
            ach_id: None,
        }],
    },
];

pub fn get_event_by_id(id: &str) -> &'static SeasonalEvent {
    SEASONAL_EVENTS
        .iter()
        .find(|e| e.id == id)
        .unwrap_or(&SEASONAL_EVENTS[1])
}

pub fn get_current_event(now: Option<DateTime<Local>>) -> &'static SeasonalEvent {
    let dt = now.unwrap_or_else(Local::now);
    let m = dt.month();
    let d = dt.day();
    if (m == 12 && d == 31) || (m == 1 && d == 1) {
        return get_event_by_id("new_year");
    }
    if m == 10 && d >= 15 {
        return get_event_by_id("halloween");
    }
    if m == 12 || (m == 1 && d <= 10) || m == 2 || m == 1 {
        return get_event_by_id("winter");
    }
    if (3..=5).contains(&m) {
        return get_event_by_id("spring");
    }
    if (6..=8).contains(&m) {
        return get_event_by_id("summer");
    }
    if m == 9 || m == 10 || m == 11 {
        return get_event_by_id("autumn");
    }
    get_event_by_id("winter")
}

pub fn get_quest_status(store: &MemoryStore, quest: &SeasonalQuest) -> (i64, i64, bool) {
    let done = store.get_stat(&format!("quest_done_{}", quest.id)).as_deref() == Some("1");
    let cur = store
        .get_stat(quest.stat)
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);
    (cur.min(quest.target), quest.target, done)
}

pub fn record_quest_event(
    store: &MemoryStore,
    stat_key: &str,
    count: i64,
) -> Vec<&'static SeasonalQuest> {
    let cur = store.increment_stat(stat_key, count);
    let mut completed = Vec::new();
    let ev = get_current_event(None);
    for q in ev.quests {
        if q.stat == stat_key {
            let done_key = format!("quest_done_{}", q.id);
            if store.get_stat(&done_key).as_deref() != Some("1") && cur >= q.target {
                store.set_stat(&done_key, "1");
                completed.push(q);
                if let Some(ach_id) = q.ach_id {
                    let _ = unlock_achievement_direct(store, ach_id);
                }
            }
        }
    }
    completed
}
