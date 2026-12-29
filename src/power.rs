//! How much the desktop may cost right now (8.3): full motion, eco mode for weak or unplugged
//! laptops, and rest while a game fills the screen.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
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
static QUIET: AtomicBool = AtomicBool::new(false);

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

/// Pause between gestures before lowering the cadence. Only desktop rendering
/// uses this flag. Gameplay timers keep following their own clocks.
pub(crate) fn set_inactive_for(elapsed: Duration) {
    QUIET.store(elapsed >= Duration::from_secs(1), Ordering::Relaxed);
}

#[derive(Clone, Copy)]
struct Cadence {
    tick: Duration,
    snow: Duration,
    idle: Duration,
    sleep: Duration,
}

fn cadence(level: Level, quiet: bool) -> Cadence {
    // Keep ticks below the 60 ms integration cap of snow and yarn. Active
    // gestures, games and walking still get the normal 30 Hz eco cadence.
    let (tick_us, snow, idle, sleep) = match (level, quiet) {
        (Level::Full, _) => (16_667, 14, 90, 28),
        (Level::Eco, false) => (33_333, 48, 90, 110),
        (Level::Eco, true) => (50_000, 88, 180, 330),
        (Level::Rest, _) => (100_000, 100, 180, 330),
    };
    Cadence {
        tick: Duration::from_micros(tick_us),
        snow: Duration::from_millis(snow),
        idle: Duration::from_millis(idle),
        sleep: Duration::from_millis(sleep),
    }
}

fn current() -> Cadence {
    cadence(level(), QUIET.load(Ordering::Relaxed))
}

pub fn frame() -> Duration { current().tick }
pub fn snow_gap() -> Duration { current().snow }

pub(crate) fn resting_pet_gap(asleep: bool) -> Duration {
    if asleep { current().sleep } else { current().idle }
}

/// Return true if a key, hotkey or click broke a longer wait. Do not wake
/// on every mouse move or paint message: the message pump drains them next tick.
pub(crate) fn wait(remaining: Duration) -> bool {
    #[cfg(windows)]
    if frame() >= Duration::from_millis(50) {
        use windows::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
        use windows::Win32::UI::WindowsAndMessaging::{
            MsgWaitForMultipleObjectsEx, MWMO_INPUTAVAILABLE, QS_HOTKEY, QS_KEY, QS_MOUSEBUTTON,
        };
        let ms = remaining.as_micros().div_ceil(1000).min(100) as u32;
        // No handles or pointers; only the calling thread's message queue.
        let result = unsafe {
            MsgWaitForMultipleObjectsEx(None, ms, QS_KEY | QS_HOTKEY | QS_MOUSEBUTTON, MWMO_INPUTAVAILABLE)
        };
        if result == WAIT_OBJECT_0 { return true; }
        if result == WAIT_TIMEOUT { return false; }
    }
    std::thread::sleep(remaining);
    false
}

/// Share of flakes, drops and pictures per second that stay.
pub fn share() -> f32 {
    if eco() { 0.5 } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eco_idle_frame_budget_leaves_active_ticks_intact() {
        let full = cadence(Level::Full, true);
        let active = cadence(Level::Eco, false);
        let idle = cadence(Level::Eco, true);
        assert_eq!(full.tick, cadence(Level::Full, false).tick);
        assert_eq!(active.tick, Duration::from_micros(33_333));
        assert_eq!(idle.tick, Duration::from_millis(50));
        assert_eq!(cadence(Level::Rest, false).tick, Duration::from_millis(100));
        // Count scheduled draws for one minute of steady pacing. Forced
        // redraws (moving windows and input) are deliberately excluded.
        let budget = |p: Cadence| {
            let ticks = 60_000_000 / p.tick.as_micros();
            let draws = |gap: Duration| ticks / gap.as_micros().div_ceil(p.tick.as_micros());
            [ticks, draws(p.snow), draws(p.idle), draws(p.sleep)]
        };
        assert_eq!(budget(idle), [1200, 600, 300, 171]);
        eprintln!("desktop ticks, snow frames, idle frames, sleeping frames per minute: {:?}", budget(idle));
    }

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
