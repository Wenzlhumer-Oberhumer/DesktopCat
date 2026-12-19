use crate::memory_store::MemoryStore;

#[derive(Debug, Clone, Copy)]
pub struct AchievementDef {
    pub id: &'static str,
    pub title: &'static str,
    pub desc: &'static str,
    /// English (title, description); `title`/`desc` stay German for older callers.
    pub en: (&'static str, &'static str),
    pub icon: &'static str,
    pub stat: &'static str,
    pub target: i64,
    pub fp_reward: i64,
}

impl AchievementDef {
    pub fn name(&self) -> &'static str {
        crate::dialogs::bi(self.title, self.en.0)
    }
    pub fn text(&self) -> &'static str {
        crate::dialogs::bi(self.desc, self.en.1)
    }
}

pub const ACHIEVEMENTS: &[AchievementDef] = &[
    AchievementDef {
        id: "bubble_king",
        title: "Seifenblasen-König",
        desc: "Platze 20 Seifenblasen im Minispiel",
        en: ("Bubble King", "Pop 20 bubbles in the mini game"),
        icon: "🫧",
        stat: "bubbles_popped",
        target: 20,
        fp_reward: 50,
    },
    AchievementDef {
        id: "ball_catcher",
        title: "Ball-Jongleur",
        desc: "Wirf das Wollknäuel und lass es 10x fangen",
        en: ("Yarn Juggler", "Throw the yarn ball and let it be caught 10 times"),
        icon: "🧶",
        stat: "yarn_catches",
        target: 10,
        fp_reward: 50,
    },
    AchievementDef {
        id: "gourmet",
        title: "Gourmet-Meister",
        desc: "Verwöhne dein Tier mit 25 Leckerlis",
        en: ("Gourmet Master", "Spoil your pet with 25 treats"),
        icon: "🐟",
        stat: "treats_given",
        target: 25,
        fp_reward: 75,
    },
    AchievementDef {
        id: "clean_cat",
        title: "Glanz & Gloria",
        desc: "Gönne deinem Haustier 15 Schaumbäder",
        en: ("Shine & Glory", "Treat your pet to 15 bubble baths"),
        icon: "🧼",
        stat: "washes_given",
        target: 15,
        fp_reward: 50,
    },
    AchievementDef {
        id: "focus_titan",
        title: "Fokus-Titan",
        desc: "Schließe 10 Pomodoro-Sessions erfolgreich ab",
        en: ("Focus Titan", "Finish 10 focus sessions"),
        icon: "⏱️",
        stat: "focus_sessions_done",
        target: 10,
        fp_reward: 100,
    },
    AchievementDef {
        id: "big_family",
        title: "Große Familie",
        desc: "Schalte alle 15 Charaktere im Baum frei",
        en: ("Big Family", "Unlock all 15 characters in the tree"),
        icon: "🌟",
        stat: "chars_unlocked_count",
        target: 15,
        fp_reward: 200,
    },
    AchievementDef {
        id: "best_friends",
        title: "Seelenverwandte",
        desc: "Erreiche Freundschaftslevel 8",
        en: ("Soulmates", "Reach friendship level 8"),
        icon: "💖",
        stat: "friendship_level",
        target: 8,
        fp_reward: 250,
    },
    AchievementDef {
        id: "photomodel",
        title: "Fotomodell",
        desc: "Schieße 3 Erinnerungsfotos in der Fotobox",
        en: ("Photo Model", "Take 3 memory photos in the photo booth"),
        icon: "📸",
        stat: "photos_taken",
        target: 3,
        fp_reward: 30,
    },
    AchievementDef {
        id: "ghost_hunter",
        title: "Geisterjäger",
        desc: "Schließe das Halloween-Event ab",
        en: ("Ghost Hunter", "Complete the Halloween event"),
        icon: "🎃",
        stat: "event_halloween_done",
        target: 1,
        fp_reward: 100,
    },
    AchievementDef {
        id: "winter_elf",
        title: "Weihnachtself",
        desc: "Schließe das Winterzauber-Event ab",
        en: ("Christmas Elf", "Complete the Winter Magic event"),
        icon: "🎄",
        stat: "event_winter_done",
        target: 1,
        fp_reward: 100,
    },
    AchievementDef {
        id: "night_owl",
        title: "Nachteule",
        desc: "Kuschle mit deinem Tier nach 23:00 Uhr",
        en: ("Night Owl", "Cuddle your pet after 11 pm"),
        icon: "🌙",
        stat: "night_pets_done",
        target: 1,
        fp_reward: 25,
    },
    AchievementDef {
        id: "room_designer",
        title: "Zimmer-Designer",
        desc: "Aktiviere das dynamische Katzenzimmer-Wallpaper",
        en: ("Room Designer", "Turn on the dynamic cat room wallpaper"),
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
        en: ("Snowman Architect", "Build 3 snowmen on your windows"),
        icon: "☃️",
        stat: "season_snowmen_built",
        target: 3,
        fp_reward: 75,
    },
    AchievementDef {
        id: "spring_bonsai_master",
        title: "Sakura-Gärtner",
        desc: "Lass 3 Kirschblüten-Bonsais erblühen",
        en: ("Sakura Gardener", "Let 3 cherry blossom bonsais bloom"),
        icon: "🌸",
        stat: "season_bonsais_built",
        target: 3,
        fp_reward: 75,
    },
    AchievementDef {
        id: "summer_sandcastle_king",
        title: "Sandburgen-König",
        desc: "Errichte 3 Sandburgen auf dem Desktop",
        en: ("Sandcastle King", "Build 3 sandcastles on the desktop"),
        icon: "🏖️",
        stat: "season_sandcastles_built",
        target: 3,
        fp_reward: 75,
    },
    AchievementDef {
        id: "autumn_lantern_keeper",
        title: "Laternen-Hüter",
        desc: "Staple 3 Herbst-Kürbislaternen",
        en: ("Lantern Keeper", "Stack 3 autumn pumpkin lanterns"),
        icon: "🍂",
        stat: "season_pumpkins_built",
        target: 3,
        fp_reward: 75,
    },
    AchievementDef {
        id: "newyear_pyro",
        title: "Feuerwerks-Meister",
        desc: "Zünde 5 Silvester-Feuerwerke",
        en: ("Fireworks Master", "Launch 5 New Year fireworks"),
        icon: "🎆",
        stat: "season_fireworks_launched",
        target: 5,
        fp_reward: 80,
    },
    // 7.0 life sim: unlocked from the save's state by `game::goals::check_achievements`.
    AchievementDef { id: "life_adopt", title: "Familienzuwachs", desc: "Adoptiere dein erstes Tier", en: ("Family grows", "Adopt your first pet"), icon: "🏠", stat: "life_adopt", target: 1, fp_reward: 40 },
    AchievementDef { id: "life_job", title: "Erster Arbeitstag", desc: "Schick ein Tier zum ersten Mal zur Arbeit", en: ("First day at work", "Send a pet to work for the first time"), icon: "💼", stat: "life_job", target: 1, fp_reward: 40 },
    AchievementDef { id: "life_saver", title: "Sparfuchs", desc: "Spare 100 🍪 auf einem Konto", en: ("Thrifty fox", "Save 100 🍪 in one account"), icon: "🦊", stat: "life_savings", target: 100, fp_reward: 60 },
    AchievementDef { id: "life_stock", title: "Erste Aktie", desc: "Kauf dein erstes Wertpapier (nur Spielgeld)", en: ("First share", "Buy your first stock (play money only)"), icon: "📈", stat: "life_stock", target: 1, fp_reward: 40 },
    AchievementDef { id: "life_adult", title: "Groß geworden", desc: "Ein adoptiertes Tier wird erwachsen", en: ("All grown up", "An adopted pet becomes an adult"), icon: "🎓", stat: "life_adult", target: 1, fp_reward: 60 },
    AchievementDef { id: "life_experienced", title: "Alte Seele", desc: "Ein Tier wird erfahren", en: ("Old soul", "A pet becomes experienced"), icon: "🦉", stat: "life_experienced", target: 1, fp_reward: 100 },
    AchievementDef { id: "life_streak7", title: "Treue Seele", desc: "Schau 7 Tage in Folge vorbei", en: ("Faithful friend", "Drop by 7 days in a row"), icon: "🔥", stat: "streak_days", target: 7, fp_reward: 80 },
    AchievementDef { id: "life_stories", title: "Geschichtenerzähler", desc: "Lies alle 7 Saison-Geschichten zu Ende", en: ("Storyteller", "Finish reading all 7 season stories"), icon: "📚", stat: "stories_read", target: 7, fp_reward: 120 },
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
