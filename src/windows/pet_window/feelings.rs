//! Facial expressions use the original eyes, muzzle, ears and paws. No alternate skins.
use super::{PetPhysics, PetState};
use crate::dialogs::bi;
use crate::sprites::Pose;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Feeling {
    #[default]
    Calm, Joy, Love, Curious, Amazed, Proud, Playful, Sleepy, Hungry,
    Sad, Nervous, Jealous, Sulking, Lonely, Relieved, Grateful, Excited, Focused,
}

use Feeling::*;
impl Feeling {
    pub(crate) const ALL: [Self; 18] = [
        Calm, Joy, Love, Curious, Amazed, Proud, Playful, Sleepy, Hungry,
        Sad, Nervous, Jealous, Sulking, Lonely, Relieved, Grateful, Excited, Focused,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Calm => bi("Zufrieden", "Content"), Joy => bi("Fröhlich", "Happy"),
            Love => bi("Verliebt", "Loving"), Curious => bi("Neugierig", "Curious"),
            Amazed => bi("Verblüfft", "Amazed"), Proud => bi("Stolz", "Proud"),
            Playful => bi("Verspielt", "Playful"), Sleepy => bi("Schläfrig", "Sleepy"),
            Hungry => bi("Hungrig", "Hungry"), Sad => bi("Traurig", "Sad"),
            Nervous => bi("Nervös", "Nervous"), Jealous => bi("Eifersüchtig", "Jealous"),
            Sulking => bi("Schmollend", "Sulking"), Lonely => bi("Sehnsüchtig", "Missing a friend"),
            Relieved => bi("Erleichtert", "Relieved"), Grateful => bi("Dankbar", "Grateful"),
            Excited => bi("Aufgeregt", "Excited"), Focused => bi("Konzentriert", "Focused"),
        }
    }

    pub(crate) fn pose(self, p: &mut Pose, t: f32, reduced: bool) {
        let s = if reduced { 0.0 } else { (t * 4.0).sin() };
        let (eyes, mouth, tilt, ears, blush) = match self {
            Calm => return, // leave Kylie's usual blink, wash and breathing completely intact
            Joy => ("happy", "smile", 3.0 * s, 5.0, 0.85),
            Love => ("heart", "smile", 5.0, -4.0, 1.0),
            Curious => ("wide", "w", 11.0 + s, 7.0, 0.45),
            Amazed => ("wide", "o", -3.0, 14.0, 0.22),
            Proud => ("happy", "w", -7.0, 8.0, 0.7),
            Playful => ("wide", "smile", 4.0 * s, 3.0, 0.88),
            Sleepy => ("sleep", "o", -10.0, -10.0, 0.65),
            Hungry => ("open", "o", 5.0, -5.0, 0.32),
            Sad => ("sad", "sad", 5.0, -10.0, 0.2),
            Nervous => ("wide", "sad", -4.0, -13.0, 0.3),
            Jealous => ("work", "sad", -9.0, -3.0, 0.85),
            Sulking => ("sleep", "sad", 12.0, -12.0, 0.9),
            Lonely => ("sad", "w", 9.0, -8.0, 0.5),
            Relieved => ("sleep", "smile", 4.0, -5.0, 0.65),
            Grateful => ("heart", "w", -9.0, 4.0, 1.0),
            Excited => ("heart", "o", 3.0 * s, 11.0, 0.94),
            Focused => ("work", "w", 0.0, 2.0, 0.3),
        };
        if p.blink_amount < 0.65 { p.eyes = eyes; }
        p.mouth = mouth;
        p.blush = blush;
        p.head_rot += tilt;
        p.ear_l += ears;
        p.ear_r -= ears;
        match self {
            Curious => { p.ear_l += 10.0; p.paw_l += 5.0; }
            Amazed | Proud => p.head_dy -= 3.0,
            Jealous => { p.look = (-0.95, 0.1); p.ear_r += 13.0; }
            Lonely => { p.look = (0.8, -0.5); p.head_dy += 4.0; }
            Hungry | Sleepy | Sulking => { p.look = (0.0, 0.9); p.head_dy += 3.0; }
            Grateful | Relieved => { p.head_dy += 2.0 + s * 2.0; p.tail_curl = true; }
            Excited => {
                let hop = if reduced { 0.0 } else { (t * 5.0).sin().max(0.0) };
                p.dy -= hop * 8.0;
                p.shadow *= 1.0 - hop * 0.23;
                p.wave_angle = Some(12.0 + 16.0 * s);
            }
            _ => {}
        }
    }
}

/// Persistent differences come from identity and the pet's evolving traits.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Character {
    pub id: i64,
    pub lively: f32,
    pub tired: bool,
    pub hungry: bool,
    pub cross: bool,
    pub feeling: Option<(Feeling, f64)>,
}

impl Character {
    pub(crate) fn bed(self) -> &'static str {
        match self.id.rem_euclid(3) {
            0 => bi("links, lang ausgestreckt", "left, stretched out"),
            1 => bi("rechts, eingerollt", "right, curled up"),
            _ => bi("mittig, Kopf auf den Pfoten", "centre, chin on paws"),
        }
    }

    pub(super) fn resting_x(self, min: f32, max: f32) -> f32 {
        min + (max - min) * [0.18, 0.82, 0.5][self.id.rem_euclid(3) as usize]
    }
}

impl PetPhysics {
    pub(super) fn pace(&self) -> f32 {
        let stride = match self.character.id {
            0 | 1 => 1.0,
            id => 0.90 + id.rem_euclid(5) as f32 * 0.05,
        };
        stride * (1.0 + self.lively * 0.22) * if self.tired { 0.89 } else { 1.0 }
    }

    pub(crate) fn set_character(&mut self, c: Character, now: f64) {
        if self.character.id != c.id || self.character.feeling != c.feeling {
            self.expression = c.feeling.filter(|(_, at)| (0.0..90.0).contains(&(now - at)))
                .map(|(f, _)| (f, self.anim_t));
        }
        self.character = c;
        self.lively = c.lively;
        self.tired = c.tired;
    }

    pub(super) fn express(&self, pose: &mut Pose, petted: bool, speaking: bool) {
        let t = self.anim_t;
        if self.state == PetState::Sleep {
            match self.character.id.rem_euclid(3) {
                0 => { pose.sx *= 1.08; pose.sy *= 0.93; pose.tail_curl = false; pose.head_rot += 10.0; }
                1 => {} // Kylie
                _ => { pose.head_dy += 6.0; pose.head_rot -= 9.0; pose.loaf = 0.85; }
            }
            return;
        }
        if matches!(self.state, PetState::Eat | PetState::Drink | PetState::Yawn | PetState::Cool | PetState::Push) {
            return;
        }
        let reaction = self.expression.filter(|(_, start)| t - start < 5.0);
        let mood = match self.state {
            PetState::Dragged => Nervous,
            PetState::Falling => Amazed,
            _ if petted => Love,
            PetState::Working => Focused,
            PetState::Play => Playful,
            PetState::Sit => Proud,
            _ if self.character.cross => Sulking,
            _ if reaction.is_some() => reaction.unwrap().0,
            PetState::Success => Joy,
            PetState::Dance => Excited,
            PetState::Sad => Sad,
            PetState::WalkLeft | PetState::WalkRight => {
                if !self.reduced_motion {
                    pose.dy *= 1.0 + self.lively * 0.4;
                    pose.tail *= 1.0 + self.lively * 0.25;
                }
                Calm
            }
            _ if self.tired => Sleepy,
            _ if self.character.hungry => Hungry,
            _ if pose.look.0.abs() > 0.8 && (t % 8.0) < 2.0 => Curious,
            _ => Calm,
        };
        let mouth = pose.mouth;
        let age = reaction.map_or(t, |(_, start)| t - start);
        mood.pose(pose, age, self.reduced_motion);
        if mood == Love && !petted && reaction.is_some() && age < 1.8 && !self.reduced_motion {
            pose.wave_angle = Some(18.0 * (age * 11.0).sin());
        }
        if speaking { pose.mouth = mouth; }
    }
}

pub(crate) fn portrait(species: &str, mood: Feeling) -> tiny_skia::Pixmap {
    let mut image = tiny_skia::Pixmap::new(192, 192).unwrap();
    let mut canvas = crate::gfx::Canvas::new(&mut image);
    canvas.translate(16.0, 16.0);
    let mut pose = Pose::default();
    mood.pose(&mut pose, 0.0, true);
    crate::sprites::draw_character(&mut canvas, &mut pose, species);
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eighteen_distinct_kylie_faces_even_without_motion() {
        let mut faces = std::collections::HashSet::new();
        for mood in Feeling::ALL {
            let img = portrait("cat_mochi", mood);
            let pixels = img.data().chunks_exact(192 * 4).skip(72).take(52)
                .flat_map(|r| r[55 * 4..137 * 4].iter().copied()).collect::<Vec<_>>();
            assert!(faces.insert(pixels), "{mood:?}");
        }
    }

    #[test]
    fn individual_stride_sleep_and_one_shot_return_respect_reduced_motion() {
        let mut p = PetPhysics::new(0.0, 100.0, 1.0);
        let mut sleeps = std::collections::HashSet::new();
        let mut places = std::collections::HashSet::new();
        for id in 1..=3 {
            let c = Character { id, lively: (id - 1) as f32 / 3.0, ..Default::default() };
            p.set_character(c, 100.0);
            p.state = PetState::Sleep;
            let mut pose = Pose::default();
            p.express(&mut pose, false, false);
            assert!(sleeps.insert((pose.head_rot as i32, pose.tail_curl)));
            assert!(places.insert(c.resting_x(0.0, 1200.0) as i32));
            assert_eq!(p.pace() > 1.0, id > 1);
        }
        let event = Character { id: 1, feeling: Some((Excited, 120.0)), ..Default::default() };
        p.state = PetState::Idle;
        p.set_character(event, 121.0);
        p.anim_t += 0.25;
        let face = |p: &PetPhysics| {
            let mut pose = Pose::default();
            p.express(&mut pose, false, false);
            pose
        };
        assert!(face(&p).dy < 0.0);
        p.reduced_motion = true;
        assert_eq!((face(&p).dy, face(&p).eyes), (0.0, "heart"));
        p.anim_t += 5.0;
        p.set_character(event, 126.0);
        assert_eq!(face(&p).eyes, "open");
    }
}
