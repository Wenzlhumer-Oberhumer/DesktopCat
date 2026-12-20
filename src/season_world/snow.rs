//! Particle settings for every season (snow, petals, leaves, sparks…), stored once under
//! `season_world.snow` in user-facing units. Growth and thaw are percentages of a full
//! bank per minute. The Season Hub, the menu presets and the chat all edit this one profile.
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{surfaces::{WindowLedge, BIN_PX}, Intensity};
use crate::config::Config;
use crate::dialogs::bi;

pub const CFG_KEY: &str = "season_world.snow";

/// ponytail: 6.8 had no growth clock; flakes deposited 0.03 (+neighbour spread ≈ 0.076 per landing)
/// and ~83 front flakes at ~73 px/s on a 1080p screen land ≈ 0.022/s per 8-px bin → ≈ 10 %/min,
/// so the plow came every ~7 min. Tune here if it feels too busy or too lazy.
pub const DEFAULT_GROWTH: f32 = 10.0;

/// (key, German, English) — shared by the Season Hub, tray/pet menu and chat.
pub const PRESETS: [(&str, &str, &str); 5] = [
    ("gentle", "Leise rieseln", "Gentle flurries"),
    ("normal", "Normal", "Normal"),
    ("blizzard", "Schneesturm", "Blizzard"),
    ("thaw", "Tauwetter", "Thaw"),
    ("off", "Aus", "Off"),
];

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
            growth: DEFAULT_GROWTH,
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
    /// The old "intensity" selector only matters until a profile has been saved once.
    pub fn read(value: Option<&Value>, intensity: Intensity) -> Self {
        let scale = intensity.scale_factor();
        value.and_then(|v| serde_json::from_value::<Self>(v.clone()).ok())
            .unwrap_or(Self { density: 100.0 * scale, growth: DEFAULT_GROWTH * scale, ..Default::default() })
            .clamped()
    }

    pub fn from_cfg(cfg: &Config) -> Self {
        let intensity = Intensity::from_str(&cfg.get_str("season_world.intensity", "normal"));
        Self::read(cfg.get_value(CFG_KEY).as_ref(), intensity)
    }

    /// In memory only; call `cfg.save()` when the change is final.
    pub fn store(self, cfg: &Config) {
        if let Ok(v) = serde_json::to_value(self.clamped()) {
            cfg.set_value(CFG_KEY, v);
        }
    }

    pub fn preset(key: &str) -> Option<Self> {
        let d = Self::default();
        Some(match key {
            "gentle" => Self { density: 55.0, speed: 75.0, size: 90.0, growth: 5.0, ..d },
            "normal" => d,
            "blizzard" => Self { density: 160.0, speed: 120.0, size: 110.0, wind: 50.0, growth: 15.0, storm: true, ..d },
            "thaw" => Self { density: 30.0, speed: 85.0, size: 85.0, growth: 0.0, melt: 25.0, ..d },
            "off" => Self { density: 0.0, growth: 0.0, melt: 40.0, ..d },
            _ => return None,
        })
    }

    /// Key of the preset this profile equals, if any.
    pub fn preset_key(self) -> Option<&'static str> {
        PRESETS.iter().map(|p| p.0).find(|k| Self::preset(k) == Some(self))
    }

    pub fn clamped(self) -> Self {
        let mut p = self;
        p.density = p.density.clamp(0.0, 300.0);
        p.speed = p.speed.clamp(10.0, 400.0);
        p.size = p.size.clamp(30.0, 250.0);
        p.wind = p.wind.clamp(-200.0, 200.0);
        p.growth = p.growth.clamp(0.0, 100.0);
        p.height = p.height.clamp(4.0, 60.0);
        p.melt = p.melt.clamp(0.0, 100.0);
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

    /// Per-landing pile-up for petals/leaves; 0.03 at the default build-up, as in 6.8.
    pub fn deposit_amount(self) -> f32 {
        0.03 * (self.growth / DEFAULT_GROWTH)
    }

    pub fn bank_height(self, taskbar: bool) -> f32 {
        if taskbar { self.height } else { self.height * (18.0 / 26.0) }
    }

    /// Melt applies to every season; `grow` is the winter clock (other seasons pile up
    /// where particles actually land, see `deposit_amount`).
    pub fn advance_bank(self, ledge: &mut WindowLedge, dt: f32, grow: bool) {
        let minutes = dt / 6000.0; // 60 seconds × 100 percent
        if self.melt > 0.0 {
            ledge.decay(self.melt * minutes);
        }
        if !grow || self.growth == 0.0 {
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

/// A chat message that only asks to change the snow, answered locally instead of by the LLM.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChatIntent {
    More,
    Less,
    Faster,
    Slower,
    Preset(&'static str),
}

/// ponytail: word lists, not NLU. Short messages (≤ 6 words) only, so stories and
/// questions about snow still reach the LLM. Add words here when people phrase it differently.
pub fn parse_chat_intent(msg: &str) -> Option<ChatIntent> {
    let lower = msg.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    if words.is_empty() || words.len() > 6 {
        return None;
    }
    // Real questions ("Kommt morgen mehr Schnee?") go to the LLM; short commands like "mehr Schnee?" don't.
    if lower.contains('?') && words.len() > 3 {
        return None;
    }
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    // Opinions and questions: "ich mag Schnee", "was ist ein Schneesturm?"
    if has(&["mag", "magst", "liebe", "hasse", "like", "love", "hate", "was", "what", "warum", "why", "ist", "is", "war",
        "nicht", "not", "don", "dont",
        // Statements about the weather, not commands.
        "sieht", "liegt", "gibt", "geben", "kommt", "wird", "fällt", "schön", "toll", "morgen", "heute", "draußen",
        "tag", "schule", "day", "school", "will", "does", "looks", "outside", "tomorrow", "today"]) {
        return None;
    }
    let nouns: &[&str] = &["schnee", "snow", "schneien", "schneit", "flocken", "schneeflocken", "snowflakes", "flakes",
        "partikel", "particles", "laub", "blätter", "leaves", "blüten", "petals", "konfetti", "confetti"];
    // "aus"/"weg" are also common verb particles: only an off-command right next to the noun
    // ("Schnee aus", "kein Schnee", "aus mit dem Schnee", "stop the snow") counts.
    let off_words = ["aus", "stop", "stopp", "stoppen", "off", "weg", "kein", "keinen", "no", "aufhören"];
    // Presets replace the whole profile, so they need a command, not just a mention
    // ("we had a blizzard yesterday", "Schnee aus Watte"): a bare keyword, a request word,
    // or a message that starts with the off-word ("kein Schnee mehr", "aus mit dem Schnee").
    let command = words.len() <= 2
        || off_words.contains(&words[0])
        || has(&["mach", "mache", "macht", "make", "start", "starte", "starten", "bitte", "please", "lass", "let",
            "schalte", "schalt", "turn", "switch", "stop", "stopp", "stoppen", "aufhören"]);
    let off = command
        && words.iter().enumerate().any(|(i, w)| {
            off_words.contains(w)
                && words.iter().enumerate().any(|(k, n)| (nouns.contains(n) || n.contains("schneesturm") || *n == "blizzard") && i.abs_diff(k) <= 3)
        });
    if has(&["schneesturm", "blizzard", "snowstorm"]) {
        return command.then_some(ChatIntent::Preset(if off { "normal" } else { "blizzard" }));
    }
    if has(&["tauwetter", "thaw"]) {
        return command.then_some(ChatIntent::Preset("thaw"));
    }
    if !has(nouns) {
        return None;
    }
    let intent = if off {
        ChatIntent::Preset("off")
    } else if has(&["normal"]) {
        ChatIntent::Preset("normal")
    } else if has(&["mehr", "more", "stärker", "heavier", "dichter", "doller"]) {
        ChatIntent::More
    } else if has(&["weniger", "less", "fewer", "schwächer", "lighter"]) {
        ChatIntent::Less
    } else if has(&["schneller", "faster", "quicker"]) {
        ChatIntent::Faster
    } else if has(&["langsamer", "slower"]) {
        ChatIntent::Slower
    } else {
        return None;
    };
    Some(intent)
}

impl ChatIntent {
    /// New profile (steps of 25 points, clamped) and a cute local reply.
    pub fn apply(self, p: SnowProfile) -> (SnowProfile, String) {
        let (next, reply) = match self {
            ChatIntent::More => (
                SnowProfile { density: p.density + 25.0, ..p },
                bi("Mehr Schnee kommt! ❄ Ich fang die Flocken für dich 🐾", "More snow coming! ❄ I'll catch the flakes for you 🐾"),
            ),
            ChatIntent::Less => (
                SnowProfile { density: p.density - 25.0, ..p },
                bi("Okay, etwas weniger Geriesel ❄ Gemütlich bleibt's trotzdem 🐾", "Okay, a little less snow ❄ Still cozy though 🐾"),
            ),
            ChatIntent::Faster => (
                SnowProfile { speed: p.speed + 25.0, ..p },
                bi("Huiii, die Flocken haben's eilig! 💨", "Whee, the flakes are in a hurry now! 💨"),
            ),
            ChatIntent::Slower => (
                SnowProfile { speed: p.speed - 25.0, ..p },
                bi("Ganz langsam jetzt … schön zum Zuschauen ❄", "Nice and slow now … lovely to watch ❄"),
            ),
            ChatIntent::Preset(key) => (
                SnowProfile::preset(key).unwrap_or(p),
                match key {
                    "blizzard" => bi("Schneesturm! 🌨 Ich kuschel mich schnell ins Körbchen 🐾", "Blizzard! 🌨 I'm curling up in my bed 🐾"),
                    "thaw" => bi("Tauwetter 💧 Der Schnee schmilzt langsam weg", "Thaw 💧 The snow is slowly melting away"),
                    "off" => bi("Schnee ist aus ☀ Sag Bescheid, wenn du ihn vermisst!", "Snow is off ☀ Tell me when you miss it!"),
                    "gentle" => bi("Leises Rieseln ❄ Ganz gemütlich", "Gentle flurries ❄ Nice and cozy"),
                    _ => bi("Schnee wieder ganz normal ❄", "Snow is back to normal ❄"),
                },
            ),
        };
        let next = next.clamped();
        let pct = match self {
            ChatIntent::More | ChatIntent::Less => format!(" ({:.0} %)", next.density),
            ChatIntent::Faster | ChatIntent::Slower => format!(" ({:.0} %)", next.speed),
            ChatIntent::Preset(_) => String::new(),
        };
        (next, format!("{reply}{pct}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_match_6_8_and_presets_round_trip() {
        let d = SnowProfile::default();
        assert_eq!((d.density, d.speed, d.size, d.wind, d.melt, d.plow_at), (100.0, 100.0, 100.0, 0.0, 0.0, 70.0));
        assert_eq!(d.plow_at / 100.0, super::super::overlay::PLOW_FILL);
        assert_eq!(d.deposit_amount(), 0.03);
        // Default build-up reaches the plow line in minutes, not seconds (bug: was 25 %/min).
        assert!(d.plow_at / d.growth >= 6.0);
        assert_eq!(SnowProfile::read(None, Intensity::Medium), d);
        for (key, _, _) in PRESETS {
            let p = SnowProfile::preset(key).unwrap();
            assert_eq!(p, p.clamped(), "{key} is within range");
            assert_eq!(p.preset_key(), Some(key));
        }
        assert_eq!(SnowProfile::preset("nope"), None);
        assert_eq!(SnowProfile::preset("off").unwrap().density, 0.0);
    }

    #[test]
    fn chat_intents_match_only_snow_requests() {
        use ChatIntent::*;
        for (msg, want) in [
            ("mehr Schnee", More),
            ("Mehr Schnee bitte!", More),
            ("more snow please", More),
            ("weniger Schnee", Less),
            ("less snow", Less),
            ("Schnee schneller", Faster),
            ("faster snow", Faster),
            ("Schnee langsamer bitte", Slower),
            ("Schneesturm!", Preset("blizzard")),
            ("blizzard", Preset("blizzard")),
            ("Tauwetter", Preset("thaw")),
            ("kein Schnee", Preset("off")),
            ("Schnee aus", Preset("off")),
            ("stop snow", Preset("off")),
            ("kein Schnee mehr", Preset("off")),
            ("mehr Schnee?", More),
            ("aus mit dem Schnee", Preset("off")),
            ("mach einen Schneesturm", Preset("blizzard")),
            ("Schneesturm aus", Preset("normal")),
        ] {
            assert_eq!(parse_chat_intent(msg), Some(want), "{msg}");
        }
        for msg in [
            "ich mag Schnee",
            "I love snow",
            "Schnee",
            "schneller",
            "was ist ein Schneesturm?",
            "erzähl mir eine Geschichte über einen Schneesturm im Wald",
            "mehr Futter bitte",
            "you melt my heart",
            "ich habe Angst vor Sturm",
            "bitte nicht mehr Schnee",
            "don't make more snow",
            "Der Schnee sieht schön aus",
            "Draußen liegt kein Schnee",
            "snow day, no school",
            "Kommt morgen mehr Schnee?",
            "Ich habe Angst vor dem Schneesturm",
            "we had a blizzard yesterday",
            "Schnee aus Watte",
            "Blätter aus Papier",
            "Wird es mehr Schnee geben?",
            "",
        ] {
            assert_eq!(parse_chat_intent(msg), None, "{msg}");
        }
    }

    #[test]
    fn chat_steps_are_clamped_and_reply() {
        let (p, reply) = ChatIntent::More.apply(SnowProfile::default());
        assert_eq!(p.density, 125.0);
        assert!(reply.contains("125"));
        let maxed = SnowProfile { density: 300.0, ..Default::default() };
        assert_eq!(ChatIntent::More.apply(maxed).0.density, 300.0);
        let (p, _) = ChatIntent::Less.apply(SnowProfile::preset("off").unwrap());
        assert_eq!(p.density, 0.0);
        assert_eq!(ChatIntent::Slower.apply(SnowProfile { speed: 20.0, ..Default::default() }).0.speed, 10.0);
        assert_eq!(ChatIntent::Preset("thaw").apply(SnowProfile::default()).0, SnowProfile::preset("thaw").unwrap());
    }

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
        let mut p = SnowProfile { growth: 25.0, ..Default::default() };
        p.advance_bank(&mut a, 60.0, true);
        p.speed = 400.0;
        p.density = 0.0;
        p.advance_bank(&mut b, 60.0, true);
        assert_eq!(a.heightfield, b.heightfield);
        assert_eq!(a.heightfield[0], 0.25);
        assert_eq!(a.heightfield[5], 0.0);
        p.growth = 300.0;
        p.advance_bank(&mut a, 60.0, false);
        assert_eq!(a.heightfield[0], 0.25, "no winter clock in other seasons");
        p.advance_bank(&mut a, 60.0, true);
        assert_eq!(a.heightfield[0], 1.0);
        p.growth = 0.0;
        p.melt = 100.0;
        p.advance_bank(&mut a, 60.0, false);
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
        assert_eq!(transition.step(p, 0.01).growth, 2.0 * DEFAULT_GROWTH);
    }
}
