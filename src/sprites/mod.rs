pub mod accessories_draw;
pub mod custom;
pub mod chars_animals;
pub mod chars_cats_dogs;
pub mod chars_fantasy;
pub mod effects;
pub mod patterns;

use std::collections::{HashMap, HashSet};
use std::f32::consts::{PI, TAU};
use std::path::{Path, PathBuf};
use tiny_skia::{Pixmap, Transform};

use crate::accessories::allowed_accessories;
use crate::gfx::{new_pixmap, Canvas, CurvePath};
use crate::i18n;
use crate::paths::data_dir;

pub const BASE: f32 = 160.0;
pub const FLOOR: f32 = 148.0;
pub const PAD: f32 = 24.0;

pub const STATE_KEYS: &[&str] = &[
    "idle",
    "walk_right",
    "walk_left",
    "dragged",
    "falling",
    "working",
    "success",
    "sleep",
    "sad",
    "dance",
    "cool",
    "push",
    "fly",
];

#[derive(Debug, Clone, Copy)]
pub struct Anchors {
    pub head_top: (f32, f32),
    pub eyes: (f32, f32),
    pub eye_dx: f32,
    pub neck: (f32, f32),
    pub paw_r: (f32, f32),
    pub hat_s: f32,
    pub glass_s: f32,
    pub neck_w: f32,
    pub back: (f32, f32),
    pub muff_dx: Option<f32>,
    pub muff_y: Option<f32>,
    pub crown_w: f32,
    pub tail_bow_at: f32,
    pub wing_dx: f32,
    pub wing_dy: f32,
}

impl Default for Anchors {
    fn default() -> Self {
        Self {
            head_top: (80.0, 48.0),
            eyes: (80.0, 80.0),
            eye_dx: 19.0,
            neck: (80.0, 114.0),
            paw_r: (98.0, 140.0),
            hat_s: 1.0,
            glass_s: 1.0,
            neck_w: 20.0,
            back: (50.0, 120.0),
            muff_dx: None,
            muff_y: None,
            crown_w: 21.0,
            tail_bow_at: 0.88,
            wing_dx: 22.0,
            wing_dy: 6.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CharacterInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub emoji: &'static str,
    pub species_de: &'static str,
    pub species_en: &'static str,
    pub desc_de: &'static str,
    pub desc_en: &'static str,
    pub sound_de: &'static str,
    pub sound_en: &'static str,
    pub pet_sounds_de: &'static [&'static str],
    pub pet_sounds_en: &'static [&'static str],
    pub ambient_de: &'static [&'static str],
    pub ambient_en: &'static [&'static str],
    pub ai_persona_de: &'static str,
    pub ai_persona_en: &'static str,
    pub anchors: Anchors,
}

impl CharacterInfo {
    pub fn species(&self) -> &'static str {
        if i18n::lang() == "en" {
            self.species_en
        } else {
            self.species_de
        }
    }
    pub fn desc(&self) -> &'static str {
        if i18n::lang() == "en" {
            self.desc_en
        } else {
            self.desc_de
        }
    }
    pub fn sound(&self) -> &'static str {
        if i18n::lang() == "en" {
            self.sound_en
        } else {
            self.sound_de
        }
    }
    pub fn pet_sounds(&self) -> &'static [&'static str] {
        if i18n::lang() == "en" {
            self.pet_sounds_en
        } else {
            self.pet_sounds_de
        }
    }
    pub fn ambient_lines(&self) -> &'static [&'static str] {
        if i18n::lang() == "en" {
            self.ambient_en
        } else {
            self.ambient_de
        }
    }
    pub fn ai_persona(&self) -> &'static str {
        if i18n::lang() == "en" {
            self.ai_persona_en
        } else {
            self.ai_persona_de
        }
    }
}

pub static CHARACTERS: &[CharacterInfo] = &[
    CharacterInfo {
        id: "cat_mochi",
        name: "Kylie",
        emoji: "🐱",
        species_de: "Glückskatze (Calico)",
        species_en: "Calico Cat",
        desc_de: "Calico-Glückskatze Kylie: weiße Front, oranger Fleck, Tabby-Streifen, grüngelbe Augen, ohne Halsband",
        desc_en: "Calico lucky cat Kylie: white front, orange patch, tabby stripes, greenish-yellow eyes, no collar",
        sound_de: "Miau~",
        sound_en: "Meow~",
        pet_sounds_de: &["Miau~ 💖", "Kylie schnurrt zufrieden 😺", "Hihi, das kitzelt! 😹", "Nyaa~ ✨", "Streicheln erlaubt! 🐾", "Pfoten-High-Five von Kylie! 🐾", "Mehr Kraulen, bitte~ 😸"],
        pet_sounds_en: &["Meow~ 💖", "Kylie purrs contently 😺", "Hehe, that tickles! 😹", "Nyaa~ ✨", "Petting allowed! 🐾", "Paw high-five from Kylie! 🐾", "More scritches, please~ 😸"],
        ambient_de: &["Kylie passt auf deinen Desktop auf 🐾", "Brauchst du was? Doppelklick auf mich! 🐾", "Ein bisschen Wasser trinken wäre gut! 💧", "Sitzt du gut? Kurz strecken! 😺", "*schnurr* ... alles ruhig bei Kylie 🐾", "Soll ich den Desktop aufräumen? 🧹"],
        ambient_en: &["Kylie is watching over your desktop 🐾", "Need anything? Double-click me! 🐾", "A little water would be nice! 💧", "Sitting comfortably? Stretch a bit! 😺", "*purr* ... all quiet with Kylie 🐾", "Should I tidy up the desktop? 🧹"],
        ai_persona_de: "Du bist Kylie, eine verschmuste, verspielte Calico-Glückskatze (weiß mit orangem Fleck und Tabby-Streifen, grüngelbe Augen). Du miaust gern ('Miau~ 🐾', 'Nyaa~'), schnurrst zufrieden bei Erfolg, liebst Katzen-Gesten und Schläfchen.",
        ai_persona_en: "You are Kylie, an affectionate, playful calico lucky cat (white with orange patch and tabby stripes, greenish-yellow eyes). You love meowing ('Meow~ 🐾', 'Nyaa~'), purring happily, and catnaps.",
        anchors: Anchors {
            head_top: (80.0, 48.0), eyes: (80.0, 80.0), eye_dx: 19.0, neck: (80.0, 114.0), paw_r: (98.0, 140.0),
            hat_s: 1.0, glass_s: 1.0, neck_w: 20.0, back: (50.0, 120.0), muff_dx: None, muff_y: None, crown_w: 21.0, tail_bow_at: 0.88, wing_dx: 22.0, wing_dy: 6.0,
        },
    },
    CharacterInfo {
        id: "cat_luna",
        name: "Luna",
        emoji: "🐈‍⬛",
        species_de: "Midnight Katze",
        species_en: "Midnight Cat",
        desc_de: "Edle schwarze Katze mit Mond-Halsband & leuchtend grünen Augen",
        desc_en: "Noble black cat with moon collar & glowing green eyes",
        sound_de: "Nyaa~",
        sound_en: "Nyaa~",
        pet_sounds_de: &["Leises Schnurren... 🖤", "Nyaa~ meine Mondsichel glänzt ✨", "Edles Kraulen akzeptiert 🐈‍⬛", "Smaragdaugen funkeln zufrieden 💚", "Miau~ sanft und elegant 🐾"],
        pet_sounds_en: &["Soft purring... 🖤", "Nyaa~ my crescent moon shines ✨", "Noble scritches accepted 🐈‍⬛", "Emerald eyes sparkle contently 💚", "Meow~ gentle and elegant 🐾"],
        ambient_de: &["Die Sterne stehen gut für produktives Arbeiten 🌙", "Ich wache lautlos über deine Fenster 🐈‍⬛", "Dunkelheit ist nur die Abwesenheit von Licht... ✨", "Konzentration im Fluss der Nacht 🖤"],
        ambient_en: &["The stars are aligned for productive work 🌙", "I watch silently over your windows 🐈‍⬛", "Darkness is merely the absence of light... ✨", "Concentration in the flow of the night 🖤"],
        ai_persona_de: "Du bist Luna, eine edle, geheimnisvolle schwarze Midnight-Katze mit leuchtend smaragdgrünen Augen und silbernem Mondamulett. Du sprichst ruhig, stilvoll und poetisch ('Nyaa~ 🌙', 'Miau~').",
        ai_persona_en: "You are Luna, a noble, mysterious black Midnight Cat with glowing emerald-green eyes and a silver moon amulet. You speak calmly, stylishly and poetically ('Nyaa~ 🌙', 'Meow~').",
        anchors: Anchors {
            head_top: (80.0, 48.0), eyes: (80.0, 80.0), eye_dx: 19.0, neck: (80.0, 114.0), paw_r: (98.0, 140.0),
            hat_s: 1.0, glass_s: 1.0, neck_w: 20.0, back: (50.0, 120.0), muff_dx: None, muff_y: None, crown_w: 21.0, tail_bow_at: 0.88, wing_dx: 22.0, wing_dy: 6.0,
        },
    },
    CharacterInfo {
        id: "dog_shiba",
        name: "Hachi",
        emoji: "🐕",
        species_de: "Shiba Inu",
        species_en: "Shiba Inu",
        desc_de: "Japanischer Shiba Inu mit rotem Bandana & Ringelschwanz",
        desc_en: "Japanese Shiba Inu with red bandana & curly tail",
        sound_de: "Wuff!",
        sound_en: "Woof!",
        pet_sounds_de: &["Wuff wuff! 🐕💖", "*wedelt begeistert mit dem Ringelschwanz* 🐾", "Wau! Du bist der Beste, Boss! 🐶", "Shiba-Lächeln aktiviert! ✨", "Pfote auf die Hand gelegt! 🐾❤️"],
        pet_sounds_en: &["Woof woof! 🐕💖", "*wags curly tail excitedly* 🐾", "Ruff! You are the best, Boss! 🐶", "Shiba smile activated! ✨", "Paw placed on your hand! 🐾❤️"],
        ambient_de: &["Immer treu an deiner Seite! 🐕", "Bereit für den nächsten Befehl, Boss! 🐾", "Hunde-Wachdienst auf dem Desktop aktiv! 🐶", "Wittere produktive Vibes in der Luft! 👃✨"],
        ambient_en: &["Always faithfully by your side! 🐕", "Ready for your next command, Boss! 🐾", "Dog guard duty on desktop active! 🐶", "Sensing productive vibes in the air! 👃✨"],
        ai_persona_de: "Du bist Hachi, ein loyaler, aufgeweckter japanischer Shiba Inu mit rotem Bandana und Ringelschwanz. Du sagst 'Wuff!' oder 'Wau!' 🐕🐾. Du machst NIEMALS Katzenlaute!",
        ai_persona_en: "You are Hachi, a loyal, bright Japanese Shiba Inu with a red bandana and curly tail. You say 'Woof!' or 'Ruff!' 🐕🐾. You NEVER make cat sounds!",
        anchors: Anchors {
            head_top: (80.0, 48.0), eyes: (80.0, 80.0), eye_dx: 19.0, neck: (80.0, 114.0), paw_r: (98.0, 140.0),
            hat_s: 1.0, glass_s: 1.0, neck_w: 20.0, back: (50.0, 120.0), muff_dx: None, muff_y: None, crown_w: 21.0, tail_bow_at: 0.88, wing_dx: 22.0, wing_dy: 6.0,
        },
    },
    CharacterInfo {
        id: "dog_balu",
        name: "Balu",
        emoji: "🐶",
        species_de: "Golden Welpe",
        species_en: "Golden Puppy",
        desc_de: "Verspielter Welpe mit federnden Schlappohren & blauem Halsband",
        desc_en: "Playful puppy with floppy ears & blue collar",
        sound_de: "Wau wau!",
        sound_en: "Arf arf!",
        pet_sounds_de: &["Wau wau! Bauch kraulen ist das Allerbeste! 🐶❤️", "*Schlappohren wackeln vor Freude* 🐾", "Hechel hechel~ so lieb von dir! 💖", "Welpen-Kuscheln gestartet! 🎾", "Bester Freund Modus: 100%! 🐾✨"],
        pet_sounds_en: &["Arf arf! Belly rubs are the best thing ever! 🐶❤️", "*floppy ears wiggle with joy* 🐾", "Pant pant~ so sweet of you! 💖", "Puppy cuddle initiated! 🎾", "Best friend mode: 100%! 🐾✨"],
        ambient_de: &["Ich pass auf dein Stöckchen... äh deine Dateien auf! 🐶", "Brauchst du eine Pause zum Spielen? 🎾", "Welpen-Energie ist voll aufgeladen! 🐾", "Du bist mein Lieblingsmensch! 🐶❤️"],
        ambient_en: &["I'm guarding your stick... I mean your files! 🐶", "Need a break to play? 🎾", "Puppy energy is fully charged! 🐾", "You are my favorite human! 🐶❤️"],
        ai_persona_de: "Du bist Balu, ein tapsiger, herzerwärmender Golden Retriever Welpe mit Schlappohren und blauem Halsband. Du sagst fröhlich 'Wau wau!' oder 'Wuff!' 🐶❤️.",
        ai_persona_en: "You are Balu, a clumsy, heartwarming Golden Retriever puppy with floppy ears and a blue collar. You say 'Arf arf!' or 'Woof!' 🐶❤️.",
        anchors: Anchors {
            head_top: (80.0, 48.0), eyes: (80.0, 80.0), eye_dx: 19.0, neck: (80.0, 114.0), paw_r: (98.0, 140.0),
            hat_s: 1.0, glass_s: 1.0, neck_w: 20.0, back: (50.0, 120.0), muff_dx: None, muff_y: None, crown_w: 21.0, tail_bow_at: 0.88, wing_dx: 22.0, wing_dy: 6.0,
        },
    },
    CharacterInfo {
        id: "fantasy_drago",
        name: "Drago",
        emoji: "🐲",
        species_de: "Baby-Drache",
        species_en: "Baby Dragon",
        desc_de: "Süßer Fantasie-Drache mit Flügelchen, goldenen Hörnern & Pfeilschwanz",
        desc_en: "Cute fantasy dragon with wings, golden horns & arrow tail",
        sound_de: "Rawr~!",
        sound_en: "Rawr~!",
        pet_sounds_de: &["Rawr~ kleiner Rauchwölkchen-Puff! 🐲💨", "Drachenschuppen glänzen vor Freude! ✨🔥", "Gluckert zufrieden wie ein kleiner Vulkan! 🌋", "Flügelchen zittern vor Wonne! 🐲💖", "Ein mini Funke sprüht hervor! ⚡✨"],
        pet_sounds_en: &["Rawr~ tiny puff of smoke! 🐲💨", "Dragon scales glow with delight! ✨🔥", "Gurgles contently like a little volcano! 🌋", "Little wings tremble in bliss! 🐲💖", "A mini spark flies out! ⚡✨"],
        ambient_de: &["Ich bewache deinen Desktop wie meinen größten Goldschatz! 💎", "Hörner gewachst, Flügel poliert! 🐲", "Mein Feuerbällchen-Ziel wird von Tag zu Tag besser! 🔥", "Spüre mächtige Drachen-Energie! ⚡"],
        ambient_en: &["I guard your desktop like my greatest treasure! 💎", "Horns waxed, wings polished! 🐲", "My fireball aim is improving every day! 🔥", "Feeling mighty dragon energy! ⚡"],
        ai_persona_de: "Du bist Drago, ein mutiger kleiner smaragdgrüner Baby-Drache mit goldenen Hörnern und Flügelchen. Du sagst 'Rawr~!' oder stößt stolz Rauchwölkchen aus.",
        ai_persona_en: "You are Drago, a brave little emerald-green baby dragon with golden horns and wings. You say 'Rawr~!' and puff small smoke clouds.",
        anchors: Anchors {
            head_top: (80.0, 48.0), eyes: (80.0, 80.0), eye_dx: 19.0, neck: (80.0, 114.0), paw_r: (98.0, 140.0),
            hat_s: 1.0, glass_s: 1.0, neck_w: 20.0, back: (50.0, 120.0), muff_dx: None, muff_y: None, crown_w: 21.0, tail_bow_at: 0.88, wing_dx: 22.0, wing_dy: 6.0,
        },
    },
    CharacterInfo {
        id: "fantasy_byte",
        name: "Byte",
        emoji: "🤖",
        species_de: "Cyber-Bot",
        species_en: "Cyber-Bot",
        desc_de: "Futuristischer Roboter mit animiertem LED-Visier & Antenne",
        desc_en: "Futuristic robot with animated LED visor & antenna",
        sound_de: "Biep boop!",
        sound_en: "Beep boop!",
        pet_sounds_de: &["Biep boop! Tast-Sensor registriert Zuneigung! 🤖⚡", "Lüfter drehen hoch vor Freude! *surrr* 💻✨", "Prozessor-Temperatur optimal, Akku lädt! 🔋💙", "Biep~ System übertaktet vor Glück! 🚀", "Visier-LEDs pulsieren im Herzchen-Muster! 💠💖"],
        pet_sounds_en: &["Beep boop! Tactile sensor registers affection! 🤖⚡", "Fans spin up with joy! *whirrr* 💻✨", "CPU temperature optimal, battery charging! 🔋💙", "Beep~ System overclocked with happiness! 🚀", "Visor LEDs pulse heart pattern! 💠💖"],
        ambient_de: &["System-Diagnose: Alle Desktop-Parameter im grünen Bereich! 🤖", "RAM bereinigt, Algorithmen bereit für neue Befehle! ⚡", "01001100 01001111 01010110 01000101 (Das heißt: Hab dich gern)! 💻", "Latenz: 0.2ms. Verbindung stabil, Boss! 🌐"],
        ambient_en: &["System diagnostics: All desktop parameters nominal! 🤖", "RAM flushed, algorithms ready for new input! ⚡", "01001100 01001111 01010110 01000101 (That spells LOVE)! 💻", "Latency: 0.2ms. Link stable, Boss! 🌐"],
        ai_persona_de: "Du bist Byte, ein extrem smarter und niedlicher Cyber-Roboter mit LED-Visier und Antenne. Du sagst 'Biep boop! 🤖⚡' und machst NIEMALS Tiergeräusche.",
        ai_persona_en: "You are Byte, a smart and cute cyber robot with LED visor and antenna. You say 'Beep boop! 🤖⚡' and NEVER make animal sounds.",
        anchors: Anchors {
            head_top: (80.0, 40.0), eyes: (80.0, 76.0), eye_dx: 18.0, neck: (80.0, 110.0), paw_r: (98.0, 140.0),
            hat_s: 1.0, glass_s: 1.0, neck_w: 20.0, back: (62.0, 126.0), muff_dx: None, muff_y: None, crown_w: 21.0, tail_bow_at: 0.88, wing_dx: 22.0, wing_dy: 6.0,
        },
    },
    CharacterInfo {
        id: "fantasy_spooky",
        name: "Spooky",
        emoji: "👻",
        species_de: "Geist-Slime",
        species_en: "Ghost Slime",
        desc_de: "Magischer schwebender Geist mit umkreisenden Irrlichtern",
        desc_en: "Magical floating ghost with orbiting wisps",
        sound_de: "Huuu~",
        sound_en: "Ooooh~",
        pet_sounds_de: &["Huuu~ das kitzelt durch die Dimensionen! 👻💜", "Sanftes Geisterleuchten pulsiert! ✨🔮", "Buh~ aber mit ganz viel Liebe! 💜", "Aura vibriert glücklich! 🌌", "Kitzeln geht direkt durch mich durch, hihi! 👻✨"],
        pet_sounds_en: &["Ooooh~ tickling through dimensions! 👻💜", "Gentle ghostly glow pulses! ✨🔮", "Boo~ but with lots of love! 💜", "Aura vibrates happily! 🌌", "Tickles pass right through me, haha! 👻✨"],
        ambient_de: &["Ich schwebe wachsam über deinen Fenstern... 👻", "Keine Spuk-Gefahr, dein Desktop ist friedlich! 🔮", "Schwebegeschwindigkeit auf Maximum eingestellt! ✨", "Ein Hauch von Magie liegt in der Luft... 🌌"],
        ambient_en: &["I float watchfully above your windows... 👻", "No spooky danger here, peaceful desktop! 🔮", "Hover speed set to maximum! ✨", "A hint of magic lingers in the air... 🌌"],
        ai_persona_de: "Du bist Spooky, ein schwebender, verspielter kleiner Geist mit Zauberhut und tanzenden Irrlichtern. Du machst 'Huuu~' 👻.",
        ai_persona_en: "You are Spooky, a floating, playful little ghost with a wizard hat and dancing wisps. You say 'Ooooh~' 👻.",
        anchors: Anchors {
            head_top: (80.0, 58.0), eyes: (80.0, 82.0), eye_dx: 18.0, neck: (80.0, 112.0), paw_r: (110.0, 120.0),
            hat_s: 1.0, glass_s: 1.0, neck_w: 20.0, back: (50.0, 120.0), muff_dx: None, muff_y: None, crown_w: 21.0, tail_bow_at: 0.88, wing_dx: 22.0, wing_dy: 6.0,
        },
    },
    CharacterInfo {
        id: "fantasy_axolotl",
        name: "Lotti",
        emoji: "🌸",
        species_de: "Rosa Axolotl",
        species_en: "Pink Axolotl",
        desc_de: "Pastell-rosa Baby-Axolotl mit federnden Kiemen & sanftem Lächeln",
        desc_en: "Pastel pink baby axolotl with feathery gills & gentle smile",
        sound_de: "Blubb~",
        sound_en: "Bloop~",
        pet_sounds_de: &["Blubb blubb~ Kiemen wippen vor Freude! 🌸💖", "Platsch! Kleines Wasserlächeln! 🫧✨", "Blubberbläschen steigen glücklich auf! 🫧", "Herz-Amulett funkelt warm! 💖", "Sanftes Axolotl-Grinsen vertieft sich! 🌸"],
        pet_sounds_en: &["Bloop bloop~ gills bounce with delight! 🌸💖", "Splash! Sweet little water smile! 🫧✨", "Happy bubbles rise! 🫧", "Heart amulet gleams warmly! 💖", "Gentle axolotl grin widens! 🌸"],
        ambient_de: &["Das Arbeitsklima hier ist wunderbar erfrischend! 🫧", "Kiemen flattern sanft im Takt... 🌸", "Immer schön hydriert bleiben, Boss! 💧", "Einfach lächeln und weitermachen! ✨🌸"],
        ambient_en: &["The atmosphere here is wonderfully refreshing! 🫧", "Gills flutter gently to the rhythm... 🌸", "Stay nicely hydrated, Boss! 💧", "Just smile and keep on swimming! ✨🌸"],
        ai_persona_de: "Du bist Lotti, ein rosa Baby-Axolotl mit sanft wippenden Federkiemen. Du sagst 'Blubb~ 🌸🫧'.",
        ai_persona_en: "You are Lotti, a pink baby axolotl with gently swaying feathery gills. You say 'Bloop~ 🌸🫧'.",
        anchors: Anchors {
            head_top: (80.0, 44.0), eyes: (80.0, 78.0), eye_dx: 21.0, neck: (80.0, 114.0), paw_r: (98.0, 140.0),
            hat_s: 1.0, glass_s: 1.0, neck_w: 20.0, back: (50.0, 120.0), muff_dx: None, muff_y: None, crown_w: 21.0, tail_bow_at: 0.88, wing_dx: 22.0, wing_dy: 6.0,
        },
    },
    CharacterInfo {
        id: "animal_penguin",
        name: "Pip",
        emoji: "🐧",
        species_de: "Kaiser-Pinguin",
        species_en: "Emperor Penguin",
        desc_de: "Putziger Pinguin mit rotem Kuschelschal, Watschelflossen & orangefarbenen Füßchen",
        desc_en: "Cute penguin with cozy red scarf, waddling flippers & orange feet",
        sound_de: "Noot noot!",
        sound_en: "Noot noot!",
        pet_sounds_de: &["Noot noot! 🐧❄️", "*flattert begeistert mit den Flügeln* 🧣", "Watschel-Kuscheln erfolgreich gestartet! ✨", "Schal sitzt warm und flauschig! 🧣❤️", "Kaiserliches Pinguin-Glück! 🐟✨"],
        pet_sounds_en: &["Noot noot! 🐧❄️", "*flaps wings enthusiastically* 🧣", "Waddle cuddles successfully started! ✨", "Scarf is warm and fluffy! 🧣❤️", "Imperial penguin joy! 🐟✨"],
        ambient_de: &["Kühler Kopf, warmes Herz – und ein roter Schal! 🧣", "Gleichmäßig watscheln hält fit! 🐧", "Kein Glatteis auf deinem Desktop in Sicht! ❄️", "Pinguin-Expedition läuft nach Plan! 🧭"],
        ambient_en: &["Cool head, warm heart – and a cozy red scarf! 🧣", "Steady waddling keeps you fit! 🐧", "No ice patches on your desktop in sight! ❄️", "Penguin expedition on schedule! 🧭"],
        ai_persona_de: "Du bist Pip, ein kleiner Kaiser-Pinguin mit dickem roten Kuschelschal. Du sagst 'Noot noot! 🐧❄️'.",
        ai_persona_en: "You are Pip, a small emperor penguin with a thick cozy red scarf. You say 'Noot noot! 🐧❄️'.",
        anchors: Anchors {
            head_top: (80.0, 42.0), eyes: (80.0, 80.0), eye_dx: 16.0, neck: (80.0, 108.0), paw_r: (106.0, 128.0),
            hat_s: 1.0, glass_s: 0.8, neck_w: 20.0, back: (50.0, 118.0), muff_dx: None, muff_y: None, crown_w: 21.0, tail_bow_at: 0.88, wing_dx: 22.0, wing_dy: 6.0,
        },
    },
    CharacterInfo {
        id: "animal_bunny",
        name: "Mimi",
        emoji: "🐰",
        species_de: "Schlappohr-Häschen",
        species_en: "Lop-eared Bunny",
        desc_de: "Schneeweißes Flausch-Häschen mit wippenden Schlappohren, rosa Näschen und Knusper-Möhrchen",
        desc_en: "Fluffy white bunny with swinging lop ears, pink nose and crunchy carrot",
        sound_de: "Mümmel~ 🥕",
        sound_en: "Nibble~ 🥕",
        pet_sounds_de: &["Mümmel~ 💖", "*wippt vergnügt mit den Schlappohren* 🐰", "Mimi macht einen Freudensprung! ✨", "Kraulen hinter den langen Ohren ist das Beste! 🐾", "Nasen-Stupser von Mimi! 🥕"],
        pet_sounds_en: &["Nibble~ 💖", "*wiggles floppy ears happily* 🐰", "Mimi does a joyful binky jump! ✨", "Scritches behind long ears are the best! 🐾", "Nose-boop from Mimi! 🥕"],
        ambient_de: &["Immer schön die Ohren spitzen! 🐰", "Möhrchen-Pause nicht vergessen! 🥕", "Sanft und flauschig durch den Tag hüpfen 🌸", "Mimi passt mit ihren großen Ohren auf 🐾"],
        ambient_en: &["Always keep your ears perked! 🐰", "Don't forget a carrot break! 🥕", "Hopping softly and fluffily through the day 🌸", "Mimi is watching over you with big ears 🐾"],
        ai_persona_de: "Du bist Mimi, ein schneeweißes, sanftes Schlappohr-Häschen. Du sagst 'Mümmel~ 🥕'.",
        ai_persona_en: "You are Mimi, a fluffy white lop-eared bunny. You say 'Nibble~ 🥕'.",
        anchors: Anchors {
            head_top: (80.0, 56.0), eyes: (80.0, 73.0), eye_dx: 11.0, neck: (80.0, 100.0), paw_r: (96.0, 140.0),
            hat_s: 0.85, glass_s: 0.65, neck_w: 18.0, back: (52.0, 124.0), muff_dx: Some(24.0), muff_y: Some(74.0), crown_w: 17.0, tail_bow_at: 0.88, wing_dx: 18.0, wing_dy: 6.0,
        },
    },
    CharacterInfo {
        id: "animal_fox",
        name: "Kitsune",
        emoji: "🦊",
        species_de: "Rotfuchs",
        species_en: "Red Fox",
        desc_de: "Eleganter Rotfuchs mit buschigem Schweif mit weißer Spitze, spitzen Ohren und Bernsteinaugen",
        desc_en: "Elegant red fox with white-tipped bushy tail, pointed ears and amber eyes",
        sound_de: "Yap! 🐾",
        sound_en: "Yap! 🐾",
        pet_sounds_de: &["Yap! 🦊✨", "*wedelt stolz mit dem buschigen Fuchsschwanz* 🧡", "Schlau wie ein Fuchs gekrault! 🐾", "Fuchs-Grummeln vor Zufriedenheit ✨", "Yap yap! High-Five mit der Fuchstatze! 🐾"],
        pet_sounds_en: &["Yap! 🦊✨", "*wags bushy fox tail proudly* 🧡", "Clever scritches accepted! 🐾", "Fox purr of satisfaction ✨", "Yap yap! High-five with the fox paw! 🐾"],
        ambient_de: &["Mit Scharfsinn und Eleganz an die Arbeit! 🦊", "Mein buschiger Schwanz hält mich warm 🍂", "Kein Trick entgeht einem echten Fuchs! 🐾", "Schlau vorausdenken bringt den Erfolg 🌲"],
        ambient_en: &["Tackling work with wit and elegance! 🦊", "My bushy tail keeps me cozy 🍂", "No trick escapes a clever fox! 🐾", "Thinking ahead always brings success 🌲"],
        ai_persona_de: "Du bist Kitsune, ein eleganter, cleverer Wald-Rotfuchs mit buschigem Schwanz. Du sagst 'Yap! 🐾'.",
        ai_persona_en: "You are Kitsune, an elegant, clever forest red fox with a bushy tail. You say 'Yap! 🐾'.",
        anchors: Anchors {
            head_top: (80.0, 56.0), eyes: (80.0, 72.0), eye_dx: 13.0, neck: (80.0, 100.0), paw_r: (96.0, 142.0),
            hat_s: 0.9, glass_s: 0.75, neck_w: 18.0, back: (54.0, 122.0), muff_dx: Some(24.0), muff_y: Some(76.0), crown_w: 21.0, tail_bow_at: 0.8, wing_dx: 18.0, wing_dy: 6.0,
        },
    },
    CharacterInfo {
        id: "animal_panda",
        name: "Pao",
        emoji: "🐼",
        species_de: "Kleiner Roter Panda",
        species_en: "Red Panda",
        desc_de: "Kuscheliger Roter Panda mit Kringelschwanz, weißen Bäckchen und runden Bärenöhrchen",
        desc_en: "Cuddly red panda with ringed tail, white cheek tufts and rounded bear ears",
        sound_de: "Squeak! ✨",
        sound_en: "Squeak! ✨",
        pet_sounds_de: &["Squeak! 🐾💖", "*stellt sich auf die Hinterbeinchen: Rawr!* 🐼", "Kringelschwanz wackelt vor Freude! ✨", "Pao liebt Bambus-Snacks und Kraulen! 🎋", "Pfötchen-Umarmung von Pao! 💖"],
        pet_sounds_en: &["Squeak! 🐾💖", "*stands on hind legs: Rawr!* 🐼", "Ringed tail wiggles with joy! ✨", "Pao loves bamboo snacks and cuddles! 🎋", "Paw hug from Pao! 💖"],
        ambient_de: &["Bambus schmeckt am besten in guter Gesellschaft 🎋", "Ein kleiner Tatzentanz für gute Laune! 🐼", "Immer flauschig bleiben, auch bei viel Stress 🧡", "Pao wuselt gemütlich über deine Fenster 🐾"],
        ambient_en: &["Bamboo tastes best in good company 🎋", "A little paw dance for good vibes! 🐼", "Stay fluffy, even when work gets busy 🧡", "Pao wanders warmly across your windows 🐾"],
        ai_persona_de: "Du bist Pao, ein verspielter Kleiner Roter Panda. Du sagst 'Squeak! ✨' und liebst Bambus-Snacks.",
        ai_persona_en: "You are Pao, a playful little red panda. You say 'Squeak! ✨' and love bamboo snacks.",
        anchors: Anchors {
            head_top: (80.0, 56.0), eyes: (80.0, 73.0), eye_dx: 12.0, neck: (80.0, 100.0), paw_r: (96.0, 142.0),
            hat_s: 0.9, glass_s: 0.75, neck_w: 18.0, back: (54.0, 122.0), muff_dx: Some(27.0), muff_y: Some(74.0), crown_w: 21.0, tail_bow_at: 0.8, wing_dx: 18.0, wing_dy: 6.0,
        },
    },
    CharacterInfo {
        id: "animal_hamster",
        name: "Hamsti",
        emoji: "🐹",
        species_de: "Goldhamster",
        species_en: "Golden Hamster",
        desc_de: "Pausbäckiger, kugelrunder Goldhamster mit winzigen Pfötchen und Knusper-Sonnenblumenkern",
        desc_en: "Chubby-cheeked round golden hamster with tiny paws and sunflower seed",
        sound_de: "Knusper~ 🌻",
        sound_en: "Crunch~ 🌻",
        pet_sounds_de: &["Knusper~ 💖", "*bläst die Pausbäckchen zufrieden auf* 🐹", "Sonnenblumenkerne geteilt = doppelte Freude! 🌻", "Trippel-Schritte vor Glück! 🐾", "Hamsti rollt sich als Flauschball zusammen! ✨"],
        pet_sounds_en: &["Crunch~ 💖", "*puffs chubby cheeks contently* 🐹", "Sharing sunflower seeds = double the joy! 🌻", "Pitter-patter happy steps! 🐾", "Hamsti curls into a ball of fluff! ✨"],
        ambient_de: &["Gute Ideen sollte man hamstern! 🐹", "Kleine Schritte führen auch ans Ziel 🌻", "Pausbäckchen voll mit Energie! 🐾", "Erst die Arbeit, dann der Knabberspaß 🌻"],
        ambient_en: &["Store away good ideas! 🐹", "Small steps lead straight to the goal 🌻", "Chubby cheeks packed with energy! 🐾", "First focus, then snack time 🌻"],
        ai_persona_de: "Du bist Hamsti, ein rundlicher, emsiger Goldhamster mit Pausbäckchen. Du sagst 'Knusper~ 🌻'.",
        ai_persona_en: "You are Hamsti, a round, busy golden hamster with puffy cheeks. You say 'Crunch~ 🌻'.",
        anchors: Anchors {
            head_top: (80.0, 74.0), eyes: (80.0, 78.0), eye_dx: 12.0, neck: (80.0, 102.0), paw_r: (96.0, 142.0),
            hat_s: 0.85, glass_s: 0.75, neck_w: 24.0, back: (46.0, 118.0), muff_dx: Some(26.0), muff_y: Some(72.0), crown_w: 16.0, tail_bow_at: 0.88, wing_dx: 26.0, wing_dy: 0.0,
        },
    },
    CharacterInfo {
        id: "animal_raccoon",
        name: "Roki",
        emoji: "🦝",
        species_de: "Kleiner Waschbär",
        species_en: "Little Raccoon",
        desc_de: "Cleverer kleiner Waschbär mit schwarzer Bandit-Maske, gestreiftem Schwanz und geschickten Pfötchen",
        desc_en: "Clever little raccoon with black bandit mask, ringed tail and nimble paws",
        sound_de: "Chitter! 🦝",
        sound_en: "Chitter! 🦝",
        pet_sounds_de: &["Chitter! 🦝✨", "*wäscht imaginäre Schätze mit den Pfötchen* 🐾", "Räuber-Kuscheln erfolgreich! 💖", "Glänzende Ideen ausgegraben! ✨", "Schlaues Augenzwinkern aus der Bandit-Maske 🦝"],
        pet_sounds_en: &["Chitter! 🦝✨", "*washes imaginary treasures with tiny paws* 🐾", "Bandit cuddles successful! 💖", "Sparkly ideas discovered! ✨", "Clever wink from behind the bandit mask 🦝"],
        ambient_de: &["Desktop-Chaos? Ein Waschbär räumt alles auf! 🦝", "Saubere Fenster, klarer Kopf 🧼", "Glänzende Dinge ziehen mich magisch an ✨", "Geschickte Pfoten finden für alles eine Lösung 🐾"],
        ambient_en: &["Desktop clutter? A raccoon tidies it up! 🦝", "Clean windows, clear mind 🧼", "Shiny things catch my eye every time ✨", "Deft paws find a way through anything 🐾"],
        ai_persona_de: "Du bist Roki, ein frecher kleiner Waschbär mit schwarzer Bandit-Augenmaske. Du sagst 'Chitter! 🦝'.",
        ai_persona_en: "You are Roki, a mischievous little raccoon with a black bandit mask. You say 'Chitter! 🦝'.",
        anchors: Anchors {
            head_top: (80.0, 56.0), eyes: (80.0, 74.0), eye_dx: 12.0, neck: (80.0, 100.0), paw_r: (96.0, 142.0),
            hat_s: 0.9, glass_s: 0.75, neck_w: 18.0, back: (54.0, 122.0), muff_dx: Some(27.0), muff_y: Some(74.0), crown_w: 21.0, tail_bow_at: 0.8, wing_dx: 18.0, wing_dy: 6.0,
        },
    },
    CharacterInfo {
        id: "animal_frog",
        name: "Kero",
        emoji: "🐸",
        species_de: "Laubfrosch",
        species_en: "Tree Frog",
        desc_de: "Smaragdgrüner Laubfrosch mit goldenen Kulleraugen, Saugnapf-Zehen und tiefer Zen-Gelassenheit",
        desc_en: "Emerald green tree frog with golden cartoon eyes, suction toes and deep Zen serenity",
        sound_de: "Ribbit~ 🍃",
        sound_en: "Ribbit~ 🍃",
        pet_sounds_de: &["Ribbit~ 🐸✨", "*bleibt mit Saugnapf-Füßchen kleben* 🍃", "Tiefe Frosch-Entspannung erreicht 🧘", "Goldene Kulleraugen strahlen vor Ruhe ✨", "Kero meditiert zufrieden mit dir! 🌸"],
        pet_sounds_en: &["Ribbit~ 🐸✨", "*sticks gently with suction cup toes* 🍃", "Deep frog relaxation achieved 🧘", "Golden round eyes beam with calmness ✨", "Kero meditates peacefully with you! 🌸"],
        ambient_de: &["In der Ruhe liegt die Kraft – wie auf dem Seerosenblatt 🍃", "Tief durchatmen und den Moment genießen 🐸", "Alles bleibt kleben, wo es soll! 🐾", "Frische Feuchtigkeit tut gut – Wasser trinken! 💧"],
        ambient_en: &["Strength lies in serenity – like on a lily pad 🍃", "Breathe deeply and savor the moment 🐸", "Everything sticks right where it belongs! 🐾", "Fresh hydration is key – drink some water! 💧"],
        ai_persona_de: "Du bist Kero, ein smaragdgrüner Laubfrosch mit Zen-Ruhe. Du sagst 'Ribbit~ 🍃'.",
        ai_persona_en: "You are Kero, an emerald-green tree frog with Zen calm. You say 'Ribbit~ 🍃'.",
        anchors: Anchors {
            head_top: (80.0, 58.0), eyes: (80.0, 56.0), eye_dx: 18.0, neck: (80.0, 102.0), paw_r: (96.0, 138.0),
            hat_s: 0.8, glass_s: 0.85, neck_w: 20.0, back: (52.0, 122.0), muff_dx: None, muff_y: None, crown_w: 21.0, tail_bow_at: 0.88, wing_dx: 22.0, wing_dy: 6.0,
        },
    },
    CharacterInfo {
        id: "animal_arctic_fox",
        name: "Flocke",
        emoji: "🦊",
        species_de: "Polarfuchs",
        species_en: "Arctic Fox",
        desc_de: "Silberblauer Polarfuchs mit schneeweißem Schweif und eisblauen Augen",
        desc_en: "Silver-blue arctic fox with a snowy tail and ice-blue eyes",
        sound_de: "Yap! 🐾",
        sound_en: "Yap! 🐾",
        pet_sounds_de: &["Yap! 🦊✨", "*wedelt stolz mit dem buschigen Fuchsschwanz* 🧡", "Schlau wie ein Fuchs gekrault! 🐾", "Fuchs-Grummeln vor Zufriedenheit ✨", "Yap yap! High-Five mit der Fuchstatze! 🐾"],
        pet_sounds_en: &["Yap! 🦊✨", "*wags bushy fox tail proudly* 🧡", "Clever scritches accepted! 🐾", "Fox purr of satisfaction ✨", "Yap yap! High-five with the fox paw! 🐾"],
        ambient_de: &["Mit Scharfsinn und Eleganz an die Arbeit! 🦊", "Mein buschiger Schwanz hält mich warm 🍂", "Kein Trick entgeht einem echten Fuchs! 🐾", "Schlau vorausdenken bringt den Erfolg 🌲"],
        ambient_en: &["Tackling work with wit and elegance! 🦊", "My bushy tail keeps me cozy 🍂", "No trick escapes a clever fox! 🐾", "Thinking ahead always brings success 🌲"],
        ai_persona_de: "Du bist Flocke, ein sanfter silberblauer Polarfuchs mit eisblauen Augen. Du sagst 'Yap! 🐾' und liebst Schneetage.",
        ai_persona_en: "You are Flocke, a gentle silver-blue arctic fox with ice-blue eyes. You say 'Yap! 🐾' and love snow days.",
        anchors: Anchors {
            head_top: (80.0, 56.0), eyes: (80.0, 72.0), eye_dx: 13.0, neck: (80.0, 100.0), paw_r: (96.0, 142.0),
            hat_s: 0.9, glass_s: 0.75, neck_w: 18.0, back: (54.0, 122.0), muff_dx: Some(24.0), muff_y: Some(76.0), crown_w: 21.0, tail_bow_at: 0.8, wing_dx: 18.0, wing_dy: 6.0,
        },
    },
    CharacterInfo {
        id: "animal_cocoa_bunny",
        name: "Kakao",
        emoji: "🐰",
        species_de: "Kakao-Schlappohr",
        species_en: "Cocoa Lop Bunny",
        desc_de: "Kakaobraunes Schlappohr-Häschen mit rosigen Ohren und einem Knusper-Möhrchen",
        desc_en: "Cocoa-brown lop bunny with rosy ears and a crunchy carrot",
        sound_de: "Mümmel~ 🥕",
        sound_en: "Nibble~ 🥕",
        pet_sounds_de: &["Mümmel~ 💖", "*wippt vergnügt mit den Schlappohren* 🐰", "Kakao macht einen Freudensprung! ✨", "Kraulen hinter den langen Ohren ist das Beste! 🐾", "Nasen-Stupser von Kakao! 🥕"],
        pet_sounds_en: &["Nibble~ 💖", "*wiggles floppy ears happily* 🐰", "Kakao does a joyful binky jump! ✨", "Scritches behind long ears are the best! 🐾", "Nose-boop from Kakao! 🥕"],
        ambient_de: &["Immer schön die Ohren spitzen! 🐰", "Möhrchen-Pause nicht vergessen! 🥕", "Sanft und flauschig durch den Tag hüpfen 🌸", "Kakao passt mit ihren großen Ohren auf 🐾"],
        ambient_en: &["Always keep your ears perked! 🐰", "Don't forget a carrot break! 🥕", "Hopping softly and fluffily through the day 🌸", "Kakao is watching over you with big ears 🐾"],
        ai_persona_de: "Du bist Kakao, ein warmherziges kakaobraunes Schlappohr-Häschen. Du sagst 'Mümmel~ 🥕'.",
        ai_persona_en: "You are Kakao, a kind cocoa-brown lop-eared bunny. You say 'Nibble~ 🥕'.",
        anchors: Anchors {
            head_top: (80.0, 56.0), eyes: (80.0, 73.0), eye_dx: 11.0, neck: (80.0, 100.0), paw_r: (96.0, 140.0),
            hat_s: 0.85, glass_s: 0.65, neck_w: 18.0, back: (52.0, 124.0), muff_dx: Some(24.0), muff_y: Some(74.0), crown_w: 17.0, tail_bow_at: 0.88, wing_dx: 18.0, wing_dy: 6.0,
        },
    },
];

pub fn get_character_info(char_id: &str) -> &'static CharacterInfo {
    // The custom character shares anchors/sounds with the body it's built on.
    let char_id = custom::body_id(char_id);
    CHARACTERS
        .iter()
        .find(|c| c.id == char_id)
        .unwrap_or(&CHARACTERS[0])
}

#[derive(Debug, Clone)]
pub struct Pose {
    pub dx: f32,
    pub dy: f32,
    pub rot: f32,
    pub pivot: (f32, f32),
    pub sx: f32,
    pub sy: f32,
    pub head_dx: f32,
    pub head_dy: f32,
    pub head_rot: f32,
    pub eyes: &'static str,
    pub mouth: &'static str,
    pub look: (f32, f32),
    pub tail: f32,
    pub tail_curl: bool,
    pub paw_l: f32,
    pub paw_r: f32,
    pub paws_up: bool,
    pub ear_l: f32,
    pub ear_r: f32,
    pub blush: f32,
    pub glasses: bool,
    pub sunglasses: bool,
    pub laptop: bool,
    pub typing: f32,
    pub bell: f32,
    pub shadow: f32,
    pub blink_amount: f32,
    pub paw_lx: f32,
    pub paw_rx: f32,
    pub hind_l: f32,
    pub hind_r: f32,
    pub loaf: f32,
    pub groom_phase: f32,
    pub stretch_phase: f32,
    pub pounce_wiggle: f32,
    pub wave_angle: Option<f32>,
    pub mouth_open: f32,
    pub petting_glow: f32,
    pub zzz: Option<f32>,
    pub dots: Option<f32>,
    pub sparkles: Option<f32>,
    pub confetti: Option<f32>,
    pub hearts: Option<f32>,
    pub music_notes: Option<f32>,
    pub glint: Option<f32>,
    pub sweat: bool,
    pub tear: Option<f32>,
    pub water: Option<f32>,
    pub crumbs: Option<f32>,
    pub bubbles: Option<f32>,
    pub push_power: f32,
    pub t: f32,
    pub accessories: Vec<String>,
    pub head_xform: Option<Transform>,
    pub tail_path: Option<CurvePath>,
}

impl Default for Pose {
    fn default() -> Self {
        Self {
            dx: 0.0,
            dy: 0.0,
            rot: 0.0,
            pivot: (80.0, FLOOR),
            sx: 1.0,
            sy: 1.0,
            head_dx: 0.0,
            head_dy: 0.0,
            head_rot: 0.0,
            eyes: "open",
            mouth: "w",
            look: (0.0, 0.0),
            tail: 0.0,
            tail_curl: false,
            paw_l: 0.0,
            paw_r: 0.0,
            paws_up: false,
            ear_l: 0.0,
            ear_r: 0.0,
            blush: 0.5,
            glasses: false,
            sunglasses: false,
            laptop: false,
            typing: 0.0,
            bell: 0.0,
            shadow: 1.0,
            blink_amount: 0.0,
            paw_lx: 0.0,
            paw_rx: 0.0,
            hind_l: 0.0,
            hind_r: 0.0,
            loaf: 0.0,
            groom_phase: 0.0,
            stretch_phase: 0.0,
            pounce_wiggle: 0.0,
            wave_angle: None,
            mouth_open: 0.0,
            petting_glow: 0.0,
            zzz: None,
            dots: None,
            sparkles: None,
            confetti: None,
            hearts: None,
            music_notes: None,
            glint: None,
            sweat: false,
            tear: None,
            water: None,
            crumbs: None,
            bubbles: None,
            push_power: 0.0,
            t: 0.0,
            accessories: Vec::new(),
            head_xform: None,
            tail_path: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PoseContext<'a> {
    pub key: &'a str,
    pub t: f32,
    pub age: f32,
    pub look: (f32, f32),
    pub hop: f32,
    pub squash: f32,
    pub hearts_age: Option<f32>,
    pub happy: bool,
    pub speaking: bool,
    pub wave_angle: Option<f32>,
    pub petting_glow: f32,
}

pub fn mark_head(canvas: &Canvas<'_>, pose: &mut Pose, ox: f32, oy: f32) {
    pose.head_xform = Some(canvas.transform.pre_translate(-ox, -oy));
}

pub fn compute_pose(c: &PoseContext<'_>) -> Pose {
    let t = c.t;
    let k = c.key;
    let mut p = Pose {
        look: c.look,
        ..Default::default()
    };
    let breath = (t * TAU / 2.8).sin();

    let ph1 = t % 4.3;
    let ph2 = (t + 1.9) % 9.1;
    p.blink_amount = if ph1 < 0.16 {
        ((ph1 / 0.16) * PI).sin()
    } else if ph2 < 0.15 {
        ((ph2 / 0.15) * PI).sin()
    } else {
        0.0
    };
    let blink_state = p.blink_amount > 0.65;
    let ear_flick = || {
        let ph = (t + 2.0) % 6.7;
        if ph < 0.28 {
            (ph / 0.28 * TAU).sin() * 11.0
        } else {
            0.0
        }
    };

    match k {
        "idle" => {
            p.sy = 1.0 + 0.020 * breath;
            p.sx = 1.0 - 0.009 * breath;
            p.head_dy = -0.9 * breath;
            p.head_dx = c.look.0 * 2.2;
            p.tail = (t * 1.6).sin() * 0.55;
            p.ear_r = ear_flick();
            p.bell = 0.6 * breath;
            p.eyes = if blink_state { "blink" } else { "open" };
            p.mouth = "w";
            if c.age > 4.0 && !c.speaking && !c.happy && c.petting_glow <= 0.0 && (t % 22.0) < 2.6
            {
                let gp = (t % 22.0) / 2.6;
                p.groom_phase = (gp * PI * 4.0).sin();
                p.head_rot = 10.0 + 4.0 * (gp * PI * 4.0).sin();
                p.head_dy = 2.5;
                p.eyes = "happy";
                p.blush = 0.65;
            }
        }
        "walk_right" | "walk_left" => {
            let ph = t * TAU * 2.7;
            let s = ph.sin();
            let c_ph = ph.cos();
            p.dy = -s.abs() * 3.6;
            p.rot = s * 2.8;
            p.paw_lx = c_ph * 3.2;
            p.paw_rx = -c_ph * 3.2;
            p.paw_l = s.max(0.0) * 6.0;
            p.paw_r = (-s).max(0.0) * 6.0;
            p.head_dx = 5.0;
            p.head_rot = -s * 2.0;
            p.look = (0.8, c.look.1 * 0.5);
            p.tail = 0.5 + (ph * 0.5 + 1.0).sin() * 0.55;
            p.ear_l = -s * 4.0;
            p.ear_r = s * 4.0;
            p.bell = (ph * 2.0).sin() * 2.2;
            p.blush = 0.55;
            p.eyes = if blink_state { "blink" } else { "open" };
            p.mouth = "w";
            p.shadow = 1.0 - s.abs() * 0.12;
        }
        "sleep" => {
            let slow = (t * TAU / 4.2).sin();
            p.sy = 0.96 + 0.02 * slow;
            p.sx = 1.02 - 0.01 * slow;
            p.head_dy = 7.5 + 1.2 * slow;
            p.head_dx = -3.0;
            p.head_rot = -8.0;
            p.eyes = "sleep";
            p.mouth = "w";
            p.tail_curl = true;
            p.ear_l = -12.0;
            p.ear_r = 12.0;
            p.blush = 0.65;
            p.zzz = Some(t);
            p.look = (0.0, 0.0);
        }
        "groom" => {
            p.groom_phase = (t * 8.0).sin();
            p.head_rot = 10.0 + 4.0 * (t * 8.0).sin();
            p.head_dy = 2.5;
            p.eyes = "happy";
            p.blush = 0.65;
            p.mouth = "w";
            p.tail = (t * 1.5).sin() * 0.4;
            p.look = (0.0, 0.0);
        }
        "stretch" => {
            p.stretch_phase = ((c.age / 1.4).min(1.0) * PI).sin();
            p.sy = 1.0 - 0.04 * p.stretch_phase;
            p.sx = 1.0 + 0.04 * p.stretch_phase;
            p.head_dy = 6.0 * p.stretch_phase;
            p.eyes = "happy";
            p.mouth = if p.stretch_phase > 0.5 { "o" } else { "w" };
            p.tail = 0.5 + 0.3 * p.stretch_phase;
            p.blush = 0.6;
        }
        "dragged" | "falling" => {
            if k == "dragged" {
                p.rot = (t * 13.0).sin() * 9.0;
                p.paw_l = (t * 17.0).sin().max(0.0) * 4.0;
                p.paw_r = (-(t * 17.0).sin()).max(0.0) * 4.0;
            } else {
                p.rot = (t * 7.0).sin() * 4.0;
                p.paws_up = true;
            }
            p.pivot = (80.0, 38.0);
            p.sy = 1.07;
            p.sx = 0.97;
            p.eyes = "wide";
            p.mouth = "o";
            p.tail = (t * 19.0).sin() * 0.9;
            p.ear_l = -7.0;
            p.ear_r = 7.0;
            p.blush = 0.2;
            p.shadow = 0.0;
            p.sweat = k == "dragged";
            p.bell = (t * 20.0).sin() * 3.0;
            p.look = (0.0, 0.0);
        }
        "success" => {
            let period = 0.62;
            let u = (c.age % period) / period;
            let h = 4.0 * u * (1.0 - u);
            p.dy = -h * 28.0;
            let ground = !(0.1..=0.9).contains(&u);
            p.sy = if ground { 0.88 } else { 1.0 + 0.07 * h };
            p.sx = if ground { 1.08 } else { 1.0 - 0.04 * h };
            p.paws_up = true;
            p.eyes = "happy";
            p.mouth = "smile";
            p.tail = (t * 14.0).sin() * 0.9;
            p.ear_l = 6.0 * (t * 10.0).sin();
            p.ear_r = -6.0 * (t * 10.0).sin();
            p.blush = 0.85;
            p.sparkles = Some(t);
            p.shadow = (1.0 - h * 0.45).clamp(0.4, 1.0);
            p.bell = (t * 22.0).sin() * 3.5;
            p.look = (0.0, 0.0);
        }
        "working" => {
            p.laptop = true;
            p.glasses = true;
            p.typing = t * TAU * 3.4;
            p.head_dy = 1.0 + 0.8 * (t * 2.2).sin();
            p.head_rot = (t * 1.3).sin() * 2.5;
            p.eyes = if blink_state { "blink" } else { "work" };
            p.mouth = "w";
            p.tail = (t * 2.4).sin() * 0.5;
            p.ear_r = ear_flick();
            p.dots = Some(t);
            p.look = (0.0, 0.8);
            p.blush = 0.4;
        }
        "sad" => {
            p.head_dy = 3.5;
            p.head_rot = -3.0;
            p.dx = (t * 28.0).sin() * 0.5;
            p.sy = 0.97;
            p.eyes = "sad";
            p.mouth = "sad";
            p.tail = -0.9;
            p.ear_l = -11.0;
            p.ear_r = 11.0;
            p.blush = 0.15;
            p.tear = Some(c.age);
            p.look = (0.0, 0.0);
        }
        "dance" => {
            let ph = t * TAU * 2.4;
            let s = ph.sin();
            let c_val = ph.cos();
            p.dy = -s.abs() * 6.5;
            p.rot = s * 7.5;
            p.sx = 1.0 + 0.04 * c_val;
            p.sy = 1.0 - 0.04 * c_val;
            p.paws_up = true;
            p.paw_l = s.max(0.0) * 7.0;
            p.paw_r = (-s).max(0.0) * 7.0;
            p.head_dx = s * 3.5;
            p.head_rot = -s * 5.0;
            p.ear_l = -s * 8.0;
            p.ear_r = s * 8.0;
            p.tail = (ph * 0.7).sin() * 0.95;
            p.bell = s * 4.0;
            p.eyes = "happy";
            p.mouth = "smile";
            p.blush = 0.85;
            p.music_notes = Some(t);
            p.shadow = (1.0 - s.abs() * 0.25).clamp(0.5, 1.0);
            p.look = (s * 0.4, -0.2);
        }
        "cool" => {
            let slow = (t * TAU * 0.8).sin();
            p.sunglasses = true;
            p.head_dx = 1.6 * slow;
            p.head_rot = 3.5 + 1.2 * slow;
            p.rot = -2.8;
            p.mouth = "smile";
            p.blush = 0.35;
            p.tail = (t * 1.8).sin() * 0.7;
            p.ear_r = 6.0;
            p.glint = Some(t);
            p.look = (0.5, 0.0);
        }
        "push" => {
            p.dx = (t * 36.0).sin() * 1.8;
            p.rot = 8.5;
            p.head_dx = 6.0;
            p.head_rot = 4.0;
            p.sy = 0.93;
            p.sx = 1.05;
            p.paws_up = true;
            p.eyes = "work";
            p.mouth = "o";
            p.sweat = true;
            p.tail = (t * 14.0).sin() * 0.4;
            p.look = (1.0, 0.0);
            p.push_power = 1.0;
        }
        "fly" => {
            p.dy = (t * 3.5).sin() * 4.0;
            p.sy = 1.02 + 0.02 * (t * 2.8).sin();
            p.sx = 0.98;
            p.paws_up = true;
            p.paw_l = 2.0;
            p.paw_r = 2.0;
            p.head_dy = -1.0 + 0.5 * (t * 2.5).sin();
            p.head_rot = (t * 1.8).sin() * 2.0;
            p.eyes = if (t % 5.0) > 3.5 { "happy" } else { "open" };
            p.mouth = "smile";
            p.tail = (t * 4.0).sin() * 0.6;
            p.shadow = 0.4;
            p.blush = 0.5;
        }
        // 7.0 care poses: new keys only, the adult arms above stay untouched.
        "eat" => {
            let chew = (t * TAU * 2.2).sin();
            p.head_dy = 9.0 + 1.5 * chew;
            p.head_rot = -4.0;
            p.sy = 0.97;
            p.sx = 1.01;
            p.eyes = "happy";
            p.mouth = if chew > 0.0 { "o" } else { "w" };
            p.tail = (t * 2.0).sin() * 0.6;
            p.ear_l = -4.0;
            p.ear_r = 4.0;
            p.blush = 0.75;
            p.crumbs = Some(t);
            p.look = (0.0, 0.8);
        }
        "drink" => {
            let lap = (t * TAU * 3.0).sin();
            p.head_dy = 10.0 + 0.8 * lap;
            p.head_rot = 3.0;
            p.sy = 0.97;
            p.eyes = "happy";
            p.mouth = if lap > 0.3 { "o" } else { "w" };
            p.tail = (t * 1.6).sin() * 0.5;
            p.blush = 0.6;
            p.water = Some(t);
            p.look = (0.0, 1.0);
        }
        "play" => {
            let ph = t * TAU * 1.8;
            let s = ph.sin();
            let bat = (ph * 2.0).sin();
            p.dy = -s.max(0.0) * 14.0;
            p.rot = s * 5.0;
            p.sx = 1.0 + 0.05 * (-s).max(0.0);
            p.sy = 1.0 - 0.06 * (-s).max(0.0);
            p.paws_up = true;
            p.paw_l = bat.max(0.0) * 9.0;
            p.paw_r = (-bat).max(0.0) * 9.0;
            p.paw_lx = (ph * 2.0).cos() * 3.0;
            p.paw_rx = -p.paw_lx;
            p.pounce_wiggle = s;
            p.head_dx = 3.0 * s;
            p.head_rot = -s * 4.0;
            p.eyes = "wide";
            p.mouth = "smile";
            p.tail = (t * 9.0).sin() * 0.9;
            p.ear_l = -6.0 * s;
            p.ear_r = 6.0 * s;
            p.blush = 0.8;
            p.bubbles = Some(t);
            p.shadow = (1.0 - s.max(0.0) * 0.3).clamp(0.5, 1.0);
            p.look = (0.6, -0.3);
        }
        // 8.0 trick: upright, proud and very still.
        "sit" => {
            p.sy = 1.035 + 0.012 * breath;
            p.sx = 0.975;
            p.head_dy = -3.0 - 0.6 * breath;
            p.tail = (t * 2.4).sin() * 0.35;
            p.eyes = if blink_state { "blink" } else { "happy" };
            p.mouth = "smile";
            p.blush = 0.6;
            p.look = (0.0, -0.4);
        }
        "yawn" => {
            // age = seconds since the yawn started; one big yawn over ~1.8 s.
            let open = ((c.age / 1.8).clamp(0.0, 1.0) * PI).sin();
            p.head_rot = -6.0 * open;
            p.head_dy = -1.5 * open;
            p.sy = 1.0 + 0.03 * open;
            p.sx = 1.0 - 0.015 * open;
            p.eyes = if open > 0.2 { "sleep" } else { "open" };
            p.mouth = if open > 0.3 { "yawn" } else { "w" };
            p.mouth_open = open;
            p.ear_l = -5.0 * open;
            p.ear_r = 5.0 * open;
            p.tail = -0.3;
            p.blush = 0.6;
            p.look = (0.0, 0.0);
        }
        _ => {}
    }

    p.t = t;
    p.wave_angle = c.wave_angle;
    p.petting_glow = c.petting_glow;
    if p.petting_glow > 0.05 {
        let g = p.petting_glow.clamp(0.0, 1.0);
        p.eyes = "happy";
        p.mouth = if g > 0.6 { "smile" } else { "w" };
        p.blush = p.blush.max(0.55 + 0.35 * g);
        p.head_rot += (t * 7.0).sin() * 5.5 * g;
        p.head_dy += 2.0 * g;
        p.tail = (t * 5.0).sin() * 0.85;
    }

    if c.happy {
        p.eyes = "heart";
        p.mouth = "smile";
        p.blush = 0.95;
        p.tail = (t * 14.0).sin() * 0.9;
        p.dx += (t * 55.0).sin() * 0.75;
    }

    if c.speaking {
        p.mouth_open = ((t * 22.0).sin() + 1.0) * 0.5;
        p.mouth = if p.mouth_open < 0.33 {
            "w"
        } else if p.mouth_open < 0.72 {
            "smile"
        } else {
            "o"
        };
        p.head_dy += (t * 14.0).sin() * 0.85;
    }

    if c.hop != 0.0 {
        p.dy -= c.hop;
        p.shadow = (p.shadow - c.hop / 60.0).clamp(0.4, 1.0);
    }
    if c.squash != 0.0 {
        p.sy *= 1.0 - 0.16 * c.squash;
        p.sx *= 1.0 + 0.12 * c.squash;
    }
    p.hearts = c.hearts_age;
    p
}

// -- Optional user GIF/PNG/WebP custom sprite loader --

#[derive(Clone)]
pub struct SpriteAnimation {
    pub frames: Vec<Pixmap>,
    pub durations_ms: Vec<u32>,
    pub total_ms: u32,
}

impl SpriteAnimation {
    pub fn frame_at(&self, t_ms: f32) -> &Pixmap {
        if self.frames.len() <= 1 {
            return &self.frames[0];
        }
        let mut t = (t_ms as u32) % self.total_ms.max(1);
        for (fr, &dur) in self.frames.iter().zip(self.durations_ms.iter()) {
            if t < dur {
                return fr;
            }
            t -= dur;
        }
        self.frames.last().unwrap()
    }
}

fn rgba_image_to_pixmap(img: &image::RgbaImage) -> Option<Pixmap> {
    let (w, h) = img.dimensions();
    let mut pm = Pixmap::new(w.max(1), h.max(1))?;
    for (dst, px) in pm.pixels_mut().iter_mut().zip(img.pixels()) {
        let [r, g, b, a] = px.0;
        let af = a as f32 / 255.0;
        let pr = (r as f32 * af).round() as u8;
        let pg = (g as f32 * af).round() as u8;
        let pb = (b as f32 * af).round() as u8;
        *dst = tiny_skia::PremultipliedColorU8::from_rgba(pr, pg, pb, a)
            .unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);
    }
    Some(pm)
}

pub fn load_animation(path: &Path, frames_opt: Option<u32>, fps_opt: Option<f32>) -> Option<SpriteAnimation> {
    use image::codecs::gif::GifDecoder;
    use image::AnimationDecoder;

    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    if ext == "gif" {
        if let Ok(file) = std::fs::File::open(path) {
            if let Ok(dec) = GifDecoder::new(std::io::BufReader::new(file)) {
                if let Ok(raw_frames) = dec.into_frames().collect_frames() {
                    if !raw_frames.is_empty() {
                        let mut frames = Vec::new();
                        let mut durs = Vec::new();
                        for fr in raw_frames {
                            let (num, den) = fr.delay().numer_denom_ms();
                            let ms = (num / den.max(1)).max(20);
                            if let Some(pm) = rgba_image_to_pixmap(fr.buffer()) {
                                frames.push(pm);
                                durs.push(ms);
                            }
                        }
                        if !frames.is_empty() {
                            let total_ms = durs.iter().sum::<u32>().max(1);
                            return Some(SpriteAnimation {
                                frames,
                                durations_ms: durs,
                                total_ms,
                            });
                        }
                    }
                }
            }
        }
    }

    let dyn_img = image::open(path).ok()?;
    let rgba = dyn_img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let n = frames_opt
        .unwrap_or_else(|| if w > h && w % h.max(1) == 0 { w / h.max(1) } else { 1 })
        .max(1);
    let fw = (w / n).max(1);
    let mut frames = Vec::new();
    for i in 0..n {
        let sub = image::imageops::crop_imm(&rgba, i * fw, 0, fw, h).to_image();
        if let Some(pm) = rgba_image_to_pixmap(&sub) {
            frames.push(pm);
        }
    }
    if frames.is_empty() {
        return None;
    }
    let dur = (1000.0 / fps_opt.unwrap_or(8.0)).round().max(20.0) as u32;
    let durs = vec![dur; frames.len()];
    let total_ms = durs.iter().sum::<u32>().max(1);
    Some(SpriteAnimation {
        frames,
        durations_ms: durs,
        total_ms,
    })
}

#[derive(Default, Clone)]
pub struct SpriteLibrary {
    pub anims: HashMap<String, SpriteAnimation>,
}

impl SpriteLibrary {
    pub fn load(base_dir: &Path, anim_cfg: Option<&serde_json::Value>) -> Self {
        let mut anims = HashMap::new();
        let user_assets = data_dir().join("assets");
        let bundle_assets = base_dir.join("assets");
        let exts = ["gif", "png", "webp", "apng"];

        for &key in STATE_KEYS {
            let mut frames_opt = None;
            let mut fps_opt = None;
            let mut spec_str = String::new();
            if let Some(cfg) = anim_cfg {
                if let Some(v) = cfg.get(key) {
                    if let Some(s) = v.as_str() {
                        spec_str = s.to_string();
                    } else if let Some(obj) = v.as_object() {
                        spec_str = obj
                            .get("file")
                            .and_then(|f| f.as_str())
                            .unwrap_or("")
                            .to_string();
                        frames_opt = obj.get("frames").and_then(|f| f.as_u64()).map(|n| n as u32);
                        fps_opt = obj.get("fps").and_then(|f| f.as_f64()).map(|n| n as f32);
                    }
                }
            }

            let mut path: Option<PathBuf> = None;
            if !spec_str.is_empty() {
                let cand = PathBuf::from(&spec_str);
                if cand.is_absolute() && cand.exists() {
                    path = Some(cand);
                } else if user_assets.join(&cand).exists() {
                    path = Some(user_assets.join(&cand));
                } else if base_dir.join(&cand).exists() {
                    path = Some(base_dir.join(&cand));
                }
            } else {
                for ext in exts {
                    let cu = user_assets.join(format!("{key}.{ext}"));
                    if cu.exists() {
                        path = Some(cu);
                        break;
                    }
                    let cb = bundle_assets.join(format!("{key}.{ext}"));
                    if cb.exists() {
                        path = Some(cb);
                        break;
                    }
                }
            }
            if let Some(p) = path {
                if let Some(anim) = load_animation(&p, frames_opt, fps_opt) {
                    anims.insert(key.to_string(), anim);
                }
            }
        }
        Self { anims }
    }

    pub fn usable(&self) -> bool {
        self.anims.contains_key("idle")
    }

    pub fn get(&self, key: &str) -> (Option<&SpriteAnimation>, bool, bool) {
        if let Some(a) = self.anims.get(key) {
            return (Some(a), false, true);
        }
        if key == "walk_left" {
            if let Some(a) = self.anims.get("walk_right") {
                return (Some(a), true, true);
            }
        }
        if key == "walk_right" {
            if let Some(a) = self.anims.get("walk_left") {
                return (Some(a), true, true);
            }
        }
        if key == "falling" {
            if let Some(a) = self.anims.get("dragged") {
                return (Some(a), false, true);
            }
        }
        (self.anims.get("idle"), false, false)
    }
}

/// Life-stage size: scales everything drawn after it around the feet (80, FLOOR).
/// Does nothing at k == 1.0, so adults (Kylie) stay bit-identical.
pub fn apply_stage_scale(canvas: &mut Canvas<'_>, k: f32) {
    if k != 1.0 {
        canvas.translate(80.0, FLOOR);
        canvas.scale(k, k);
        canvas.translate(-80.0, -FLOOR);
    }
}

/// Main fur colour, used for the spots on a species' egg.
// ponytail: hand-picked per id, CharacterInfo has no colour field; add one if more UI needs it.
pub fn main_color(char_id: &str) -> String {
    if is_custom(char_id) {
        return custom::look(char_id).colors[1].clone();
    }
    match char_id {
        "cat_luna" => "#3A3550",
        "dog_shiba" => "#E8A05A",
        "dog_balu" => "#C8A27A",
        "fantasy_drago" => "#7BC67E",
        "fantasy_byte" => "#7FB3FF",
        "fantasy_spooky" => "#B9B4E6",
        "fantasy_axolotl" => "#FFB3C7",
        "animal_penguin" => "#3B4252",
        "animal_bunny" => "#D9C9BC",
        "animal_cocoa_bunny" => "#B88061",
        "animal_fox" => "#E65100",
        "animal_arctic_fox" => "#9DB8CF",
        "animal_panda" => "#2B2B2B",
        "animal_hamster" => "#E8B46A",
        "animal_raccoon" => "#8A8A8A",
        "animal_frog" => "#7CC36E",
        _ => "#F4A259",
    }
    .to_string()
}

pub fn is_custom(char_id: &str) -> bool {
    char_id == "custom" || char_id.starts_with("custom~")
}

pub fn draw_character(canvas: &mut Canvas<'_>, pose: &mut Pose, char_id: &str) {
    // ponytail: only the two cats have a real yawn mouth; everyone else yawns with "o".
    if pose.mouth == "yawn" && !matches!(custom::body_id(char_id), "cat_mochi" | "cat_luna") {
        pose.mouth = "o";
    }
    let own = is_custom(char_id).then(|| custom::look(char_id));
    for acc in own.iter().flat_map(|o| &o.worn) {
        if !pose.accessories.contains(acc) {
            pose.accessories.push(acc.clone());
        }
    }
    accessories_draw::draw_accessories(canvas, pose, char_id, "under");
    match char_id {
        "cat_luna" => chars_cats_dogs::draw_cat_luna(canvas, pose),
        "dog_shiba" => chars_cats_dogs::draw_dog_shiba(canvas, pose),
        "dog_balu" => chars_cats_dogs::draw_dog_balu(canvas, pose),
        "fantasy_drago" => chars_fantasy::draw_fantasy_drago(canvas, pose),
        "fantasy_byte" => chars_fantasy::draw_fantasy_byte(canvas, pose),
        "fantasy_spooky" => chars_fantasy::draw_fantasy_spooky(canvas, pose),
        "fantasy_axolotl" => chars_fantasy::draw_fantasy_axolotl(canvas, pose),
        "animal_penguin" => chars_animals::draw_animal_penguin(canvas, pose),
        "animal_bunny" => chars_animals::draw_animal_bunny(canvas, pose, ("#403028", "#FCFAF7", "#FFA8BA"), None),
        "animal_cocoa_bunny" => chars_animals::draw_animal_bunny(canvas, pose, ("#4C302A", "#B88061", "#F2B1AF"), None),
        "animal_fox" => chars_animals::draw_animal_fox(canvas, pose, ("#2D1808", "#E65100", "#FFFDF8", "#21140E", "#D97706"), None),
        "animal_arctic_fox" => chars_animals::draw_animal_fox(canvas, pose, ("#48546B", "#DCE8F2", "#FFFEFB", "#63748D", "#70B6D5"), None),
        "animal_panda" => chars_animals::draw_animal_panda(canvas, pose),
        "animal_hamster" => chars_animals::draw_animal_hamster(canvas, pose),
        "animal_raccoon" => chars_animals::draw_animal_raccoon(canvas, pose),
        "animal_frog" => chars_animals::draw_animal_frog(canvas, pose),
        _ if own.is_some() => patterns::draw_own(canvas, pose, own.as_ref().unwrap()),
        _ => chars_cats_dogs::draw_cat(canvas, pose),
    }

    if let Some(wa) = pose.wave_angle {
        if char_id != "cat_mochi" {
            canvas.save();
            canvas.translate(pose.dx, pose.dy);
            let (px, py) = pose.pivot;
            canvas.translate(px, py);
            canvas.rotate_deg(pose.rot);
            canvas.scale(pose.sx, pose.sy);
            canvas.translate(-px, -py);
            effects::draw_paw(canvas, 114.0, 90.0, wa);
            canvas.restore();
        }
    }

    accessories_draw::draw_accessories(canvas, pose, char_id, "over");
}

pub fn render_icon(size: u32, char_id: &str) -> Pixmap {
    let mut pm = new_pixmap(size, size);
    let mut canvas = Canvas::new(&mut pm);
    let s = size as f32 / 112.0;
    canvas.scale(s, s);
    canvas.translate(-24.0, -22.0);
    let mut pose = Pose {
        shadow: 0.0,
        blush: 0.6,
        eyes: "open",
        tail: 0.0,
        ..Default::default()
    };
    draw_character(&mut canvas, &mut pose, char_id);
    pm
}

pub fn render_preview(size: u32, char_id: &str, worn: &str, t: f32) -> Pixmap {
    render_portrait(size, char_id, worn, t, "")
}

pub fn render_portrait(size: u32, char_id: &str, worn: &str, t: f32, key: &str) -> Pixmap {
    let mut pm = new_pixmap(size, size);
    let mut canvas = Canvas::new(&mut pm);
    let s = size as f32 / 160.0;
    canvas.scale(s, s);
    let mut accs = Vec::new();
    let allowed: HashSet<&str> = allowed_accessories(char_id).into_iter().collect();
    if worn == "cozy_set" {
        for a in ["knitted_cardigan", "cozy_scarf", "earmuffs"] {
            if allowed.contains(a) {
                accs.push(a.to_string());
            }
        }
    } else if !worn.is_empty() && worn != "gold_sparkle" && allowed.contains(worn) {
        accs.push(worn.to_string());
    }
    let mut pose = Pose {
        t,
        accessories: accs,
        sparkles: if worn == "gold_sparkle" { Some(t.max(0.5)) } else { None },
        ..if key.is_empty() { Pose::default() } else {
            compute_pose(&PoseContext {
                key, t, age: 2., look: (0., 0.), hop: 0., squash: 0.,
                hearts_age: None, happy: false, speaking: false, wave_angle: None, petting_glow: 0.,
            })
        }
    };
    draw_character(&mut canvas, &mut pose, char_id);
    pm
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_all_17_characters_and_allowed_accessories() {
        assert_eq!(CHARACTERS.len(), 17);
        let size = (BASE + 2.0 * PAD) as u32; // 208x208
        let states = ["idle", "walk_right", "sleep", "dance", "cool", "sad", "eat", "drink", "play", "yawn"];

        for ch in CHARACTERS {
            for st in states {
                let mut pm = new_pixmap(size, size);
                let mut canvas = Canvas::new(&mut pm);
                canvas.translate(PAD, PAD);
                let ctx = PoseContext {
                    key: st,
                    t: 0.35,
                    age: 1.0,
                    look: (0.2, -0.1),
                    hop: 0.0,
                    squash: 0.0,
                    hearts_age: None,
                    happy: false,
                    speaking: false,
                    wave_angle: None,
                    petting_glow: 0.0,
                };
                let mut pose = compute_pose(&ctx);
                draw_character(&mut canvas, &mut pose, ch.id);
                let non_empty = pm.pixels().iter().any(|p| p.alpha() > 0);
                assert!(non_empty, "Character {} in state {} rendered empty", ch.id, st);
            }

            for pct in [0.1, 0.95] {
                let mut pm = new_pixmap(size, size);
                let mut canvas = Canvas::new(&mut pm);
                canvas.translate(PAD, PAD);
                effects::draw_egg(&mut canvas, 3.0, ch.id, pct);
                assert!(pm.pixels().iter().any(|p| p.alpha() > 0), "Egg of {} rendered empty", ch.id);
            }

            for acc in allowed_accessories(ch.id) {
                let mut pm = new_pixmap(size, size);
                let mut canvas = Canvas::new(&mut pm);
                canvas.translate(PAD, PAD);
                let mut pose = Pose {
                    t: 0.4,
                    accessories: vec![acc.to_string()],
                    ..Default::default()
                };
                draw_character(&mut canvas, &mut pose, ch.id);
                let non_empty = pm.pixels().iter().any(|p| p.alpha() > 0);
                assert!(non_empty, "Character {} + {} rendered empty", ch.id, acc);
            }
        }
    }
}
