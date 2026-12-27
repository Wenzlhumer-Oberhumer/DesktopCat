//! How much the desktop may cost right now (8.3): full motion, eco mode for weak or unplugged
//! laptops, and rest while a game fills the screen.

use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Full,
    /// Fewer pictures per second and fewer flakes; nothing disappears.
    Eco,
    /// Everything is hidden (game, "hide everything"): only the life sim and the hotkeys go on.
    Rest,
}

static LEVEL: AtomicU8 = AtomicU8::new(0);

pub fn level() -> Level {
    match LEVEL.load(Ordering::Relaxed) {
        0 => Level::Full,
        1 => Level::Eco,
        _ => Level::Rest,
    }
}

pub fn eco() -> bool {
    level() != Level::Full
}

pub fn set(l: Level) {
    LEVEL.store(l as u8, Ordering::Relaxed);
}

/// `mode` is cfg `power.mode`: "auto" (default), "on" or "off".
pub fn decide(mode: &str, on_battery: bool, weak_pc: bool, game: bool, all_hidden: bool) -> Level {
    match mode {
        _ if all_hidden => Level::Rest,
        "on" => Level::Eco,
        "off" => Level::Full,
        _ if on_battery || weak_pc || game => Level::Eco,
        _ => Level::Full,
    }
}

/// Few cores, or no graphics card for the snow: then the processor draws every flake.
pub fn weak_pc() -> bool {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    cores <= 4 || !crate::gfx::GPU_ENABLED.load(Ordering::Relaxed)
}

/// One turn of the desktop loop. Movement goes by the clock, so Kylie walks just as fast.
pub fn frame() -> Duration {
    match level() {
        Level::Full => Duration::from_micros(16_667),
        Level::Eco => Duration::from_micros(33_333),
        Level::Rest => Duration::from_millis(100),
    }
}

/// Shortest time between two pictures of the snow layer.
pub fn snow_gap() -> Duration {
    Duration::from_millis(if eco() { 48 } else { 14 })
}

/// Share of flakes, drops and pictures per second that stay.
pub fn share() -> f32 {
    if eco() { 0.5 } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rest_beats_everything_and_the_switch_beats_the_guess() {
        assert_eq!(decide("off", true, true, true, true), Level::Rest);
        assert_eq!(decide("off", true, true, true, false), Level::Full);
        assert_eq!(decide("on", false, false, false, false), Level::Eco);
        assert_eq!(decide("auto", false, false, false, false), Level::Full);
        for (battery, weak, game) in [(true, false, false), (false, true, false), (false, false, true)] {
            assert_eq!(decide("auto", battery, weak, game, false), Level::Eco);
        }
    }
}
