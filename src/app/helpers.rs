//! Free helper functions split out of app.rs (#21).

use super::*;

/// Crash reports (#22): every panic writes crash-<time>.txt next to the log and
/// puts the user's original wallpaper/colors back, so a crash never leaves the desktop themed.
pub(super) fn install_crash_handler() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let report = format!(
            "Desktop Cat v{} crash\n{}\n\n{}\n",
            env!("CARGO_PKG_VERSION"),
            info,
            std::backtrace::Backtrace::force_capture()
        );
        let name = format!("crash-{}.txt", chrono::Local::now().format("%Y-%m-%d_%H-%M-%S"));
        let _ = std::fs::write(data_dir().join(name), &report);
        log_line(&format!("PANIC: {info}"));
        // Only a main-thread panic ends the app; background-thread panics must not touch the desktop.
        if std::thread::current().name() == Some("main") {
            let _ = crate::season_world::desktop_theme::restore_original_theme();
        }
        prev(info);
    }));
}

pub(super) fn parse_worn(cfg: &Config) -> Vec<String> {
    let raw = cfg.get_str("fun.worn", "");
    if raw.is_empty() {
        Vec::new()
    } else {
        raw.split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    }
}

pub(super) fn compute_auto_accessories(
    cfg: &Config,
    char_id: &str,
    weather: Option<&WeatherInfo>,
) -> Vec<String> {
    compute_auto_accessories_with_music(cfg, char_id, weather, false)
}

pub(super) fn compute_auto_accessories_with_music(
    cfg: &Config,
    char_id: &str,
    weather: Option<&WeatherInfo>,
    music_active: bool,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if cfg.get_bool("fun.weather_outfits", true) {
        if let Some(acc) = seasonal_accessory(Local::now().date_naive()) {
            if is_accessory_allowed(char_id, acc) {
                out.push(acc.to_string());
            }
        }
        if let Some(w) = weather {
            for acc in weather_accessories(w.temp_c, &w.desc) {
                if is_accessory_allowed(char_id, acc) && !out.iter().any(|x| x == acc) {
                    out.push(acc.to_string());
                }
            }
        }
    }
    if music_active && cfg.get_bool("fun.music_react", true) && is_accessory_allowed(char_id, "headphones")
        && !out.iter().any(|x| x == "headphones")
    {
        out.push("headphones".to_string());
    }
    out
}

pub(super) fn monitor_index_for_point(monitors: &[MonitorRect], px: i32, py: i32) -> Option<usize> {
    for (i, m) in monitors.iter().enumerate() {
        let (mx, my, mw, mh) = m.full;
        if px >= mx && px < mx + mw && py >= my && py < my + mh {
            return Some(i);
        }
    }
    monitors
        .iter()
        .position(|m| m.is_primary)
        .or_else(|| if monitors.is_empty() { None } else { Some(0) })
}

pub(super) fn build_tray_tooltip(
    seasons_only: bool,
    cfg: &Config,
    mode: WorldMode,
    theme: ActiveTheme,
) -> String {
    let en = i18n::lang() == "en";
    let theme_lbl = match theme {
        ActiveTheme::Winter => "Winter ❄",
        ActiveTheme::Spring => if en { "Spring 🌸" } else { "Frühling 🌸" },
        ActiveTheme::Summer => if en { "Summer ☀" } else { "Sommer ☀" },
        ActiveTheme::Autumn => if en { "Autumn 🍂" } else { "Herbst 🍂" },
        ActiveTheme::Halloween => "Halloween 🎃",
        ActiveTheme::NewYear => if en { "New Year 🎆" } else { "Silvester 🎆" },
        ActiveTheme::StarryNight => if en { "Starry Night 🌌" } else { "Sternennacht 🌌" },
    };
    if seasons_only || mode == WorldMode::WorldOnly {
        let world_lbl = if en { "Season World" } else { "Saison-Welt" };
        format!("Desktop Cat — {world_lbl} ({theme_lbl})")
    } else {
        let pet_name = cfg.get_str("pet.name", "Kylie");
        if mode == WorldMode::CatOnly {
            format!("Desktop Cat — {pet_name}")
        } else {
            format!("Desktop Cat — {pet_name} ({theme_lbl})")
        }
    }
}

pub(super) fn chat_meta_for<'a>(char_id: &str, _cfg: &Config) -> CharacterChatMeta<'static> {
    let ch = CHARACTERS
        .iter()
        .find(|c| c.id == char_id)
        .unwrap_or(&CHARACTERS[0]);
    CharacterChatMeta {
        name: ch.name,
        species: ch.species(),
        emoji: ch.emoji,
        ai_persona: ch.ai_persona(),
        sound: ch.sound(),
        pet_sounds: ch.pet_sounds(),
    }
}
