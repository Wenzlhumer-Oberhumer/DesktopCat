//! Winter settings are stored in user-facing units. Growth and thaw are
//! percentages of a full bank per minute, independent of flake collisions.
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{surfaces::{WindowLedge, BIN_PX}, Intensity};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SnowProfile {
    pub density: f32,
    pub speed: f32,
    pub size: f32,
    pub wind: f32,
    pub growth: f32,
    pub height: f32,
    pub melt: f32,
    pub plow_at: f32,
    pub plow_speed: f32,
    pub storm: bool,
    pub transition: f32,
}

impl Default for SnowProfile {
    fn default() -> Self {
        Self {
            density: 100.0,
            speed: 100.0,
            size: 100.0,
            wind: 0.0,
            growth: 25.0,
            height: 26.0,
            melt: 0.0,
            plow_at: 70.0,
            plow_speed: 100.0,
            storm: false,
            transition: 3.0,
        }
    }
}

impl SnowProfile {
    pub fn read(value: Option<&Value>, intensity: Intensity) -> Self {
        let scale = intensity.scale_factor();
        let mut p: Self = value.and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or(Self { density: 100.0 * scale, growth: 25.0 * scale, ..Default::default() });
        p.density = p.density.clamp(0.0, 300.0);
        p.speed = p.speed.clamp(10.0, 400.0);
        p.size = p.size.clamp(30.0, 250.0);
        p.wind = p.wind.clamp(-200.0, 200.0);
        p.growth = p.growth.clamp(0.0, 300.0);
        p.height = p.height.clamp(4.0, 60.0);
        p.melt = p.melt.clamp(0.0, 200.0);
        p.plow_at = p.plow_at.clamp(10.0, 100.0);
        p.plow_speed = p.plow_speed.clamp(25.0, 300.0);
        p.transition = p.transition.clamp(0.0, 30.0);
        p
    }

    fn target(mut self) -> Self {
        if self.storm {
            self.density = (self.density * 1.8).min(400.0);
            self.speed *= 1.5;
            self.growth *= 2.0;
            self.wind += if self.wind < 0.0 { -75.0 } else { 75.0 };
        }
        self
    }

    pub fn bank_height(self, taskbar: bool) -> f32 {
        if taskbar { self.height } else { self.height * (18.0 / 26.0) }
    }

    pub fn advance_bank(self, ledge: &mut WindowLedge, dt: f32) {
        let minutes = dt / 6000.0; // 60 seconds × 100 percent
        if self.melt > 0.0 {
            ledge.decay(self.melt * minutes);
        }
        if self.growth == 0.0 {
            return;
        }
        for &(left, right) in &ledge.visible_spans {
            let from = ((left - ledge.rect.0) / BIN_PX).max(0) as usize;
            let to = ((right - ledge.rect.0 + BIN_PX - 1) / BIN_PX).max(0) as usize;
            let len = ledge.heightfield.len();
            for index in from..to.min(len) {
                let h = &mut ledge.heightfield[index];
                // Stable drifts stick to their window, even while it moves.
                let phase = (ledge.hwnd & 255) as f32 + index as f32 * 0.23;
                *h = (*h + self.growth * minutes * (1.0 + 0.18 * phase.sin())).min(1.0);
            }
        }
    }
}

/// Changes in the middle of a transition start at the current values.
pub struct SnowTransition {
    start: SnowProfile,
    current: SnowProfile,
    target: SnowProfile,
    elapsed: f32,
}

impl SnowTransition {
    pub fn new(profile: SnowProfile) -> Self {
        let p = profile.target();
        Self { start: p, current: p, target: p, elapsed: 0.0 }
    }

    pub fn step(&mut self, profile: SnowProfile, dt: f32) -> SnowProfile {
        let to = profile.target();
        if self.target != to {
            self.start = self.current;
            self.target = to;
            self.elapsed = 0.0;
        }
        self.elapsed += dt;
        if self.elapsed >= to.transition {
            self.current = to;
            return to;
        }
        let t = self.elapsed / to.transition;
        let mix = |a: f32, b: f32| a + (b - a) * t * t * (3.0 - 2.0 * t);
        let from = self.start;
        self.current = SnowProfile {
            density: mix(from.density, to.density),
            speed: mix(from.speed, to.speed),
            size: mix(from.size, to.size),
            wind: mix(from.wind, to.wind),
            growth: mix(from.growth, to.growth),
            height: mix(from.height, to.height),
            melt: mix(from.melt, to.melt),
            plow_at: mix(from.plow_at, to.plow_at),
            plow_speed: mix(from.plow_speed, to.plow_speed),
            ..to
        };
        self.current
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn legacy_defaults_and_profile_round_trip() {
        let legacy = SnowProfile::read(None, Intensity::Low);
        assert!(legacy.density < 100.0);
        let profile = SnowProfile::read(Some(&json!({"speed":900,"wind":-500,"melt":20,"storm":true})), Intensity::Medium);
        assert_eq!((profile.speed, profile.wind), (400.0, -200.0));
        assert_eq!(SnowProfile::read(Some(&json!(profile)), Intensity::Low), profile);
    }

    #[test]
    fn independent_growth_only_on_visible_spans_then_melt() {
        let mut a = WindowLedge::new(0, (0, 30, 80, 10), false);
        a.visible_spans = vec![(0, 40)];
        let mut b = a.clone();
        let mut p = SnowProfile::default();
        p.advance_bank(&mut a, 60.0);
        p.speed = 400.0;
        p.density = 0.0;
        p.advance_bank(&mut b, 60.0);
        assert_eq!(a.heightfield, b.heightfield);
        assert_eq!(a.heightfield[0], 0.25);
        assert_eq!(a.heightfield[5], 0.0);
        p.growth = 300.0;
        p.advance_bank(&mut a, 60.0);
        assert_eq!(a.heightfield[0], 1.0);
        p.growth = 0.0;
        p.melt = 100.0;
        p.advance_bank(&mut a, 60.0);
        assert_eq!(a.heightfield[0], 0.0);
    }

    #[test]
    fn storm_ramps_and_reverses_without_changing_user_profile() {
        let mut p = SnowProfile::default();
        let mut transition = SnowTransition::new(p);
        p.storm = true;
        let half = transition.step(p, 1.5);
        assert!(half.speed > p.speed && half.speed < p.target().speed);
        p.storm = false;
        assert_eq!(transition.step(p, 0.0).speed, half.speed);
        assert_eq!(transition.step(p, 3.0), p);
        p.transition = 0.0;
        p.storm = true;
        assert_eq!(transition.step(p, 0.01).growth, 50.0);
    }
}
