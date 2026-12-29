pub mod accessories;
pub mod achievements;
pub mod agent;
pub mod app;
pub mod chat;
pub mod config;
pub mod context;
pub mod theme;
pub(crate) mod tool_runtime;
pub mod planner;
pub mod power;
pub mod quests;
pub mod voice;
pub mod daily;
#[cfg(any(not(target_os = "windows"), test))]
pub mod desktop_unix;
pub mod dialogs;
pub mod fun;
pub mod game;
pub mod gfx;
pub mod i18n;
pub mod llm;
pub mod local_llm;
pub mod memory_store;
pub mod music;
pub mod migrate_legacy;
pub mod mods;
pub mod paths;
pub mod pet_care;
pub mod pet_interactions;
pub mod season_world;
pub mod seasonal_events;
pub mod sound;
pub mod sprites;
pub mod story;
pub mod transfer;
pub mod updater;
pub mod version;
pub mod weather;
pub mod windows;

/// `Instant::now() - d` that never panics: right after boot the monotonic clock may be
/// younger than `d` (that crashed autostart). Falls back to the earliest safe instant: now.
pub fn ago(d: std::time::Duration) -> std::time::Instant {
    let now = std::time::Instant::now();
    now.checked_sub(d).unwrap_or(now)
}

#[cfg(test)]
mod ago_tests {
    #[test]
    fn ago_never_panics() {
        let _ = super::ago(std::time::Duration::from_secs(u64::MAX / 4));
    }
}
