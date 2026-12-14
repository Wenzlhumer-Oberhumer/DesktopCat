use crate::memory_store::MemoryStore;

#[derive(Debug, Clone, Copy)]
pub struct AchievementDef {
    pub id: &'static str,
    pub title: &'static str,
    pub desc: &'static str,
    pub icon: &'static str,
    pub stat: &'static str,
    pub target: i64,
    pub fp_reward: i64,
}

pub const ACHIEVEMENTS: &[AchievementDef] = &[
    AchievementDef {
        id: "bubble_king",
        title: "Seifenblasen-König",
        desc: "Platze 20 Seifenblasen im Minispiel",
        icon: "🫧",
        stat: "bubbles_popped",
        target: 20,
        fp_reward: 50,
    },
    AchievementDef {
        id: "ball_catcher",
        title: "Ball-Jongleur",
        desc: "Wirf das Wollknäuel und lass es 10x fangen",
        icon: "🧶",
        stat: "yarn_catches",
        target: 10,
        fp_reward: 50,
    },
    AchievementDef {
        id: "gourmet",
        title: "Gourmet-Meister",
        desc: "Verwöhne dein Tier mit 25 Leckerlis",
        icon: "🐟",
        stat: "treats_given",
        target: 25,
        fp_reward: 75,
    },
    AchievementDef {
        id: "clean_cat",
        title: "Glanz & Gloria",
        desc: "Gönne deinem Haustier 15 Schaumbäder",
        icon: "🧼",
        stat: "washes_given",
        target: 15,
        fp_reward: 50,
    },
    AchievementDef {
        id: "focus_titan",
        title: "Fokus-Titan",
        desc: "Schließe 10 Pomodoro-Sessions erfolgreich ab",
        icon: "⏱️",
        stat: "focus_sessions_done",
        target: 10,
        fp_reward: 100,
    },
    AchievementDef {
        id: "big_family",
        title: "Große Familie",
        desc: "Schalte alle 15 Charaktere im Baum frei",
        icon: "🌟",
        stat: "chars_unlocked_count",
        target: 15,
        fp_reward: 200,
    },
    AchievementDef {
        id: "best_friends",
        title: "Seelenverwandte",
        desc: "Erreiche Freundschaftslevel 8",
        icon: "💖",
        stat: "friendship_level",
        target: 8,
        fp_reward: 250,
    },
    AchievementDef {
        id: "photomodel",
        title: "Fotomodell",
        desc: "Schieße 3 Erinnerungsfotos in der Fotobox",
        icon: "📸",
        stat: "photos_taken",
        target: 3,
        fp_reward: 30,
    },
    AchievementDef {
        id: "ghost_hunter",
        title: "Geisterjäger",
        desc: "Schließe das Halloween-Event ab",
        icon: "🎃",
        stat: "event_halloween_done",
        target: 1,
        fp_reward: 100,
    },
    AchievementDef {
        id: "winter_elf",
        title: "Weihnachtself",
        desc: "Schließe das Winterzauber-Event ab",
        icon: "🎄",
        stat: "event_winter_done",
        target: 1,
        fp_reward: 100,
    },
    AchievementDef {
        id: "night_owl",
        title: "Nachteule",
        desc: "Kuschle mit deinem Tier nach 23:00 Uhr",
        icon: "🌙",
        stat: "night_pets_done",
        target: 1,
        fp_reward: 25,
    },
    AchievementDef {
        id: "room_designer",
        title: "Zimmer-Designer",
        desc: "Aktiviere das dynamische Katzenzimmer-Wallpaper",
        icon: "🖼️",
        stat: "wallpaper_activated",
        target: 1,
        fp_reward: 50,
    },
    // New Saison-Welt achievements
    AchievementDef {
        id: "winter_snowman_builder",
        title: "Schneemann-Architekt",
        desc: "Baue 3 Schneemänner auf deinen Fenstern",
        icon: "☃️",
        stat: "season_snowmen_built",
        target: 3,
        fp_reward: 75,
    },
    AchievementDef {
        id: "spring_bonsai_master",
        title: "Sakura-Gärtner",
        desc: "Lass 3 Kirschblüten-Bonsais erblühen",
        icon: "🌸",
        stat: "season_bonsais_built",
        target: 3,
        fp_reward: 75,
    },
    AchievementDef {
        id: "summer_sandcastle_king",
        title: "Sandburgen-König",
        desc: "Errichte 3 Sandburgen auf dem Desktop",
        icon: "🏖️",
        stat: "season_sandcastles_built",
        target: 3,
        fp_reward: 75,
    },
    AchievementDef {
        id: "autumn_lantern_keeper",
        title: "Laternen-Hüter",
        desc: "Staple 3 Herbst-Kürbislaternen",
        icon: "🍂",
        stat: "season_pumpkins_built",
        target: 3,
        fp_reward: 75,
    },
    AchievementDef {
        id: "newyear_pyro",
        title: "Feuerwerks-Meister",
        desc: "Zünde 5 Silvester-Feuerwerke",
        icon: "🎆",
        stat: "season_fireworks_launched",
        target: 5,
        fp_reward: 80,
    },
];

pub fn get_achievement_status(store: &MemoryStore, ach: &AchievementDef) -> (i64, i64, bool) {
    let unlocked = store
        .get_stat(&format!("ach_unlocked_{}", ach.id))
        .as_deref()
        == Some("1");
    let cur = store
        .get_stat(ach.stat)
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);
    (cur.min(ach.target), ach.target, unlocked)
}

pub fn record_achievement_event(
    store: &MemoryStore,
    stat_key: &str,
    count: i64,
) -> Vec<&'static AchievementDef> {
    let cur = store.increment_stat(stat_key, count);
    let mut newly = Vec::new();
    for ach in ACHIEVEMENTS {
        if ach.stat == stat_key
            && store
                .get_stat(&format!("ach_unlocked_{}", ach.id))
                .as_deref()
                != Some("1")
            && cur >= ach.target
            && store.claim_achievement(ach.id, ach.stat, ach.target, ach.fp_reward)
        {
            newly.push(ach);
        }
    }
    newly
}

pub fn unlock_achievement_direct(
    store: &MemoryStore,
    ach_id: &str,
) -> Option<&'static AchievementDef> {
    let ach = ACHIEVEMENTS.iter().find(|a| a.id == ach_id)?;
    if store.claim_achievement(ach.id, ach.stat, ach.target, ach.fp_reward) {
        Some(ach)
    } else {
        None
    }
}
