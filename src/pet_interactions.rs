use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha1::{Digest, Sha1};
use std::collections::HashSet;

use crate::config::Config;
use crate::memory_store::{Fact, MemoryStore};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Choice {
    pub label: String,
    pub reply: String,
    pub action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Interaction {
    pub id: String,
    pub question: String,
    pub choices: Vec<Choice>,
    pub reply: String,
    pub remember: bool,
    pub kind: String,
}

impl Interaction {
    pub fn interaction_type(&self) -> &str {
        if !self.kind.is_empty() {
            &self.kind
        } else if !self.choices.is_empty() {
            "either"
        } else {
            "free"
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedQuestion {
    #[serde(rename = "type")]
    pub kind: String,
    pub text: String,
    #[serde(default)]
    pub options: Vec<String>,
}

fn c(label: &str, reply: &str, action: &str) -> Choice {
    Choice {
        label: label.to_string(),
        reply: reply.to_string(),
        action: action.to_string(),
    }
}

pub fn interactions_for(language: &str) -> Vec<Interaction> {
    let en = language == "en";
    let t = |de: &str, en_s: &str| if en { en_s } else { de }.to_string();

    let either = |id: &str, q_de: &str, q_en: &str, a_de: &str, a_en: &str, ar_de: &str, ar_en: &str, b_de: &str, b_en: &str, br_de: &str, br_en: &str| {
        Interaction {
            id: id.to_string(),
            question: t(q_de, q_en),
            choices: vec![c(&t(a_de, a_en), &t(ar_de, ar_en), "happy"), c(&t(b_de, b_en), &t(br_de, br_en), "happy")],
            reply: String::new(),
            remember: true,
            kind: String::new(),
        }
    };

    let free = |id: &str, q_de: &str, q_en: &str, r_de: &str, r_en: &str| Interaction {
        id: id.to_string(),
        question: t(q_de, q_en),
        choices: vec![],
        reply: t(r_de, r_en),
        remember: true,
        kind: String::new(),
    };

    vec![
        either("drink", "Was macht deinen Schreibtisch gemütlicher: Kaffee oder Tee?", "What makes your desk cozier: coffee or tea?",
               "Kaffee", "Coffee", "Dann bewache ich die Kaffeepause. Du trinkst, ich kuschle!", "I will guard the coffee break. You sip, I snuggle!",
               "Tee", "Tea", "Ein warmer Tee und ein kleiner Begleiter. Das klingt nach uns!", "Warm tea and a little companion. That sounds like us!"),
        either("weather", "Ein freier Nachmittag: Regentag mit Decke oder Sonne im Grünen?", "A free afternoon: rainy blanket time or sunshine outdoors?",
               "Decke & Regen", "Blanket & rain", "Ich halte uns schon mal ein kuscheliges Plätzchen frei.", "I will save us a cozy little spot.",
               "Ab ins Grüne", "Go outdoors", "Dann sammeln wir schöne Gedanken für später!", "Let us collect lovely thoughts for later!"),
        either("snack", "Eine wichtige Flauschfrage: lieber süß oder herzhaft?", "An important fluffy question: sweet or savory?",
               "Süß", "Sweet", "Dann bist du heute für die Kekse zuständig. Ich für die Gesellschaft!", "You are in charge of cookies today. I will bring the company!",
               "Herzhaft", "Savory", "Gute Wahl! Ich sitze ganz brav neben deinem Teller.", "Good choice! I will sit very politely beside your plate."),
        either("trip", "Unser kleiner Traum-Ausflug: Meer oder Berge?", "Our little dream trip: sea or mountains?",
               "Meer", "Sea", "Pfotenabdrücke im Sand! Ich passe auf deine Muscheln auf.", "Pawprints in the sand! I will look after your shells.",
               "Berge", "Mountains", "Ein Aussichtspunkt für dich und eine warme Tasche für mich!", "A viewpoint for you and a warm pocket for me!"),
        either("evening", "Heute Abend lieber ein gutes Buch oder ein gemütlicher Film?", "A good book or a cozy movie tonight?",
               "Ein Buch", "A book", "Ich mache es mir neben dir bequem und höre beim Umblättern zu.", "I will settle beside you and listen to the pages turning.",
               "Ein Film", "A movie", "Abgemacht! Ich reserviere den kleinsten Platz auf dem Sofa.", "Deal! I will reserve the smallest spot on the sofa."),
        either("season", "Was magst du lieber: bunte Herbstblätter oder Frühlingsblüten?", "Which do you prefer: autumn leaves or spring blossoms?",
               "Herbstblätter", "Autumn leaves", "Rascheln, Kuschelsocken und warme Farben. Herrlich!", "Rustling leaves, cozy socks and warm colors. Lovely!",
               "Frühlingsblüten", "Spring blossoms", "Dann schicke ich dir einen winzigen Frühlingsgruß.", "Then I am sending you a tiny spring greeting."),
        either("music", "Was begleitet dich lieber: leise Musik oder gemütliche Stille?", "What keeps you company: soft music or cozy quiet?",
               "Leise Musik", "Soft music", "Ich wippe ganz leise mit. Nur ein kleines Pfötchen!", "I will sway along very quietly. Just one little paw!",
               "Stille", "Quiet", "Dann bin ich einfach still bei dir. Gesellschaft geht auch ohne Worte.", "Then I will sit quietly with you. Company does not need words."),
        either("adventure", "Stell dir vor, wir gehen auf Entdeckungsreise: Zauberwald oder Sternenhimmel?", "Imagine our next adventure: enchanted forest or starry sky?",
               "Zauberwald", "Magic forest", "Ich nehme einen Mini-Rucksack und ganz viel Mut mit!", "I will bring a mini backpack and lots of courage!",
               "Sternenhimmel", "Starry sky", "Unser Raumschiff bekommt natürlich eine Kuschelecke.", "Our spaceship will have a snuggle corner, of course."),
        either("pace", "Was klingt heute besser: ein kleines Abenteuer oder ganz entspannt sein?", "What sounds better today: a little adventure or taking it easy?",
               "Abenteuer", "Adventure", "Ich bin dabei! Auch kleine Schritte können aufregend sein.", "Count me in! Even tiny steps can be exciting.",
               "Entspannen", "Take it easy", "Heute darf es langsam gehen. Ich bleibe an deiner Seite.", "It is okay to go slowly today. I will stay by your side."),
        either("breakfast", "Sonntagsfrühstück: Pfannkuchen oder frische Brötchen?", "Sunday breakfast: pancakes or fresh rolls?",
               "Pfannkuchen", "Pancakes", "Ein gemütlicher Start! Ich bringe die gute Laune dazu.", "A cozy start! I will bring the good mood.",
               "Brötchen", "Fresh rolls", "Knusperfrühstück! Danach ruhen wir uns einen winzigen Moment aus.", "A crunchy breakfast! Then we can rest for a tiny moment."),
        either("home", "Dein perfekter Wohlfühlort: Hütte im Wald oder kleines Haus am Wasser?", "Your perfect cozy place: woodland cabin or little waterside home?",
               "Waldhütte", "Woodland cabin", "Draußen Blätter, drinnen Wärme. Ich wäre sofort eingezogen!", "Leaves outside, warmth inside. I would move in right away!",
               "Am Wasser", "By the water", "Wir schauen den Wellen zu. Ich passe auf, dass die Decke trocken bleibt.", "We can watch the waves. I will keep the blanket dry."),
        either("comfort", "Was ist gemütlicher: dicke Socken oder ein großer Lieblingspulli?", "What is cozier: thick socks or a favorite oversized sweater?",
               "Kuschelsocken", "Cozy socks", "Warme Füße, glückliche Pfoten. Das verstehe ich!", "Warm feet, happy paws. I understand that!",
               "Lieblingspulli", "Favorite sweater", "Da passt bestimmt noch ein kleines flauschiges Wesen dazu.", "There must be room for one more little fluffy creature."),
        free("bright_moment", "Was war heute dein schönster kleiner Moment?", "What was your loveliest little moment today?",
             "Danke fürs Erzählen. Ich freue mich, dass du diesen Moment mit mir teilst.", "Thank you for telling me. I am glad you shared that moment with me."),
        free("looking_forward", "Worauf freust du dich gerade? Etwas Kleines zählt auch!", "What are you looking forward to? Tiny things count too!",
             "Das behalte ich für diesen Moment ganz warm bei uns. Schön, dass du mir davon erzählst.", "I will keep that thought warm with us for a moment. Thank you for sharing."),
        free("tiny_win", "Was hast du heute geschafft, auch wenn es nur eine Kleinigkeit war?", "What did you manage today, even if it was something tiny?",
             "Das darf zählen. Ich schicke dir ein kleines anerkennendes Pfötchen!", "That counts. I am sending you a little paw of appreciation!"),
        free("cozy_idea", "Wie würde dein perfekter gemütlicher Abend aussehen?", "What would your perfect cozy evening look like?",
             "Danke, dass du mich ein bisschen in deine Welt mitnimmst. Ich leiste dir gern Gesellschaft.", "Thank you for letting me into your world a little. I am happy to keep you company."),
        Interaction {
            id: "pet_treat".into(),
            question: t("Ich habe extra meinen niedlichsten Blick geübt. Ein Mini-Leckerli?", "I practiced my cutest look. A tiny treat?"),
            choices: vec![
                c(&t("Ein Leckerli", "A little treat"), &t("Mmmh, danke! Das war ein ganz besonderer kleiner Glücksmoment.", "Mmm, thank you! That was a special little happy moment."), "treat"),
                c(&t("Lieber kuscheln", "Cuddles instead"), &t("Eine Kuscheleinheit ist mindestens genauso schön!", "A cuddle is just as lovely!"), "happy"),
            ],
            reply: String::new(),
            remember: false,
            kind: String::new(),
        },
        Interaction {
            id: "pet_dance".into(),
            question: t("Ich hätte Lust auf einen winzigen Freudentanz. Machen wir mit?", "I feel like doing a tiny happy dance. Shall we?"),
            choices: vec![
                c(&t("Tanz für mich!", "Dance for me!"), &t("Ein Pfötchen links, ein Pfötchen rechts… nur für dich!", "One paw left, one paw right… just for you!"), "dance"),
                c(&t("Gemütlich bleiben", "Stay cozy"), &t("Abgemacht. Ich sitze einfach zufrieden bei dir.", "Deal. I will just sit happily with you."), "happy"),
            ],
            reply: String::new(),
            remember: false,
            kind: String::new(),
        },
        Interaction {
            id: "pet_stretch".into(),
            question: t("Meine Pfötchen brauchen eine kleine Pause. Zusammen strecken?", "My paws need a little break. Shall we stretch together?"),
            choices: vec![
                c(&t("Streeecken", "Streeetch"), &t("Ganz lang machen… und wieder locker lassen. Fein gemacht!", "Stretch out… and relax again. Nicely done!"), "stretch"),
                c(&t("Nur ein Lächeln", "Just a smile"), &t("Das nehme ich auch. Hier kommt ein kleines Lächeln zurück!", "I will take that too. Here is a little smile back!"), "happy"),
            ],
            reply: String::new(),
            remember: false,
            kind: String::new(),
        },
        Interaction {
            id: "pet_rest".into(),
            question: t("Wollen wir eine Kuschelpause machen oder ein bisschen feiern?", "Shall we have a cozy rest or a little celebration?"),
            choices: vec![
                c(&t("Kuschelpause", "Cozy rest"), &t("Dann rolle ich mich gemütlich ein. Du darfst auch kurz durchatmen.", "Then I will curl up. You can take a little breather too."), "sleep"),
                c(&t("Ein bisschen feiern", "Celebrate a little"), &t("Ein kleiner Konfettimoment für uns beide!", "A tiny confetti moment for both of us!"), "celebrate"),
            ],
            reply: String::new(),
            remember: false,
            kind: String::new(),
        },
        either("morning", "Bist du eher Morgenmensch oder Nachteule?", "Are you more of a morning person or a night owl?",
               "Morgenmensch", "Morning person", "Dann begrüße ich die Sonne mit dir. Gähn, aber glücklich!", "Then I will greet the sun with you. Yawn, but happy!",
               "Nachteule", "Night owl", "Ich halte die Pfoten warm, bis du fertig bist.", "I will keep my paws warm until you are done."),
        either("light", "Was ist gemütlicher: Kerzenschein oder eine kleine Lichterkette?", "What is cozier: candlelight or tiny fairy lights?",
               "Kerzenschein", "Candlelight", "Flackerndes Licht und ein Schnurr-Geräusch. Perfekt!", "Flickering light and a purr. Perfect!",
               "Lichterkette", "Fairy lights", "Glitzerpünktchen im Fell, so mag ich das!", "Sparkles on my fur, just how I like it!"),
        either("winter", "Winterfrage: Schneespaziergang oder Platz an der Heizung?", "Winter question: snowy walk or a spot by the heater?",
               "Schneespaziergang", "Snowy walk", "Knirsch, knirsch! Ich hüpfe in deine Fußstapfen.", "Crunch, crunch! I will hop in your footprints.",
               "An der Heizung", "By the heater", "Der beste Platz der Welt. Rutsch mal, ich komme!", "The best spot in the world. Scoot over, I am coming!"),
        either("sweets", "Kleine Naschfrage: Schokolade oder Gummibärchen?", "Tiny snack question: chocolate or gummy bears?",
               "Schokolade", "Chocolate", "Ich schnuppere nur und schwärme leise mit.", "I will only sniff it and swoon quietly.",
               "Gummibärchen", "Gummy bears", "Bunt und quietschig! Das passt zu meiner Laune.", "Colorful and squishy! That matches my mood."),
        either("colors", "Welche Farben magst du lieber: sanfte Pastelltöne oder kräftige Farben?", "Which colors do you like better: soft pastels or bold colors?",
               "Pastell", "Pastel", "Zuckerwatte-Farben, wie in meinen Träumen.", "Cotton-candy colors, like in my dreams.",
               "Kräftig", "Bold", "Mutig und bunt! Ich glänze mit.", "Brave and bright! I will shine along."),
        either("hobby_pick", "Was tust du lieber: etwas basteln oder draußen spazieren?", "What do you prefer: crafting something or a walk outside?",
               "Basteln", "Crafting", "Ich passe auf, dass kein Garn davonrollt. Pfote drauf!", "I will make sure no yarn rolls away. Paw on it!",
               "Spazieren", "A walk", "Frische Luft und neue Gerüche. Ich schnuppere in Gedanken mit!", "Fresh air and new smells. I will sniff along in spirit!"),
        either("sounds", "Welcher Klang beruhigt dich mehr: Regen oder knisterndes Kaminfeuer?", "Which sound calms you more: rain or a crackling fireplace?",
               "Regen", "Rain", "Pitsch, patsch… dazu ein Schläfchen. Wunderbar.", "Pitter-patter… plus a nap. Wonderful.",
               "Kaminfeuer", "Fireplace", "Knister, knister. Ich liege schon auf dem Teppich!", "Crackle, crackle. I am already on the rug!"),
        either("planner", "Bist du eher Listen-Fan oder spontan?", "Are you more of a list lover or spontaneous?",
               "Listen-Fan", "List lover", "Abhaken macht glücklich! Ich zähle die Pfötchen mit.", "Checking things off is happy-making! I will count paws along.",
               "Spontan", "Spontaneous", "Dann ist jeder Tag eine kleine Überraschung!", "Then every day is a little surprise!"),
        free("fav_food", "Was isst du richtig gern? Verrate mir dein Lieblingsessen!", "What do you really love to eat? Tell me your favorite food!",
             "Mmh, das klingt lecker! Ich merke mir das mit der Nase.", "Mmm, that sounds tasty! I will remember it with my nose."),
        free("free_time", "Was machst du in deiner Freizeit am liebsten?", "What do you like to do in your free time most?",
             "Spannend! So lerne ich dich Stück für Stück kennen.", "How exciting! That is how I get to know you bit by bit."),
        free("smile", "Was bringt dich zuverlässig zum Lächeln?", "What reliably makes you smile?",
             "Das ist schön! Ich hoffe, ich zähle auch ein bisschen dazu.", "That is lovely! I hope I count a little bit, too."),
        free("wish", "Hast du einen kleinen Wunsch für diese Woche?", "Do you have a tiny wish for this week?",
             "Ich drücke dir ganz fest die Pfoten dafür!", "I am crossing my paws for you!"),
        free("fav_place", "Wo bist du am allerliebsten, wenn du dich ausruhst?", "Where do you like to be most when you rest?",
             "Klingt nach einem Wohlfühlort. Danke fürs Teilen!", "Sounds like a comfort spot. Thanks for sharing!"),
        Interaction {
            id: "checkin_mood".into(),
            question: t("Wie fühlst du dich gerade?", "How are you feeling right now?"),
            choices: vec![
                c(&t("😊 Gut", "😊 Good"), &t("Das freut mich! Dann strahlen wir zusammen.", "I am glad! Then we can glow together."), "happy"),
                c(&t("😐 Geht so", "😐 So-so"), &t("Das ist okay. Ich bleibe einfach bei dir.", "That is okay. I will just stay with you."), "happy"),
                c(&t("😴 Müde", "😴 Tired"), &t("Dann gönn dir gleich eine kleine Pause, ja?", "Then treat yourself to a little break soon, okay?"), "sleep"),
            ],
            reply: String::new(),
            remember: false,
            kind: "checkin".into(),
        },
        Interaction {
            id: "checkin_day".into(),
            question: t("Wie läuft dein Tag bisher?", "How is your day going so far?"),
            choices: vec![
                c(&t("🌞 Sonnig", "🌞 Sunny"), &t("Wunderbar! Ich genieße deine gute Laune mit.", "Wonderful! I am enjoying your good mood."), "happy"),
                c(&t("⛅ Wechselhaft", "⛅ Mixed"), &t("Mal so, mal so. Ich halte dir die Pfoten.", "Some of this, some of that. Paws crossed for you."), "happy"),
                c(&t("🌧️ Regnerisch", "🌧️ Rainy"), &t("Komm, wir kuscheln den Regen weg.", "Come on, let us cuddle the rain away."), "happy"),
            ],
            reply: String::new(),
            remember: false,
            kind: "checkin".into(),
        },
        Interaction {
            id: "checkin_energy".into(),
            question: t("Wie voll ist dein Energie-Akku?", "How full is your energy battery?"),
            choices: vec![
                c(&t("🔋 Voll", "🔋 Full"), &t("Super! Dann los, ich feuere dich an.", "Great! Go for it, I am cheering you on."), "dance"),
                c(&t("🪫 Halb", "🪫 Half"), &t("Halb voll ist auch voll. Kleine Schritte!", "Half full counts, too. Tiny steps!"), "happy"),
                c(&t("😮‍💨 Fast leer", "😮‍💨 Almost empty"), &t("Kurz durchatmen. Ich passe auf dich auf.", "Breathe for a moment. I will watch over you."), "sleep"),
            ],
            reply: String::new(),
            remember: false,
            kind: "checkin".into(),
        },
        Interaction {
            id: "checkin_water".into(),
            question: t("Hast du heute schon genug getrunken?", "Have you had enough to drink today?"),
            choices: vec![
                c(&t("💧 Ja!", "💧 Yes!"), &t("Prima, brav gemacht!", "Great, well done!"), "happy"),
                c(&t("☕ Nur Kaffee", "☕ Only coffee"), &t("Ein Schlückchen Wasser dazu wäre fein.", "A sip of water on the side would be nice."), "happy"),
                c(&t("🙈 Oje, nein", "🙈 Oops, no"), &t("Dann hol dir gleich ein Glas. Ich warte hier.", "Then grab a glass now. I will wait here."), "happy"),
            ],
            reply: String::new(),
            remember: false,
            kind: "checkin".into(),
        },
        // v6: seasonal & cozy prompts
        either("cozy_drink", "Gemütliche Pause: Bubble Tea oder heiße Schokolade mit Sahne?", "Cozy break: boba tea or hot cocoa with whipped cream?",
               "🧋 Bubble Tea", "🧋 Boba tea", "Die kleinen Tapioka-Perlen machen jeden Nachmittag besser!", "Those little tapioca pearls make any afternoon better!",
               "☕ Heiße Schokolade", "☕ Hot cocoa", "Mit extra Marshmallows! Ich passe auf, dass nichts abkühlt.", "With extra marshmallows! I will make sure it stays warm."),
        either("outfit_vibe", "Welcher Look passt heute zu uns: gemütlicher Hoodie oder Zauberer-Umhang?", "Which look fits us today: cozy hoodie or wizard cape?",
               "🧥 Hoodie-Vibes", "🧥 Hoodie vibes", "Kapuze hoch, Stress raus. Ultra-gemütlich!", "Hood up, stress out. Ultra cozy!",
               "🧙 Magier-Style", "🧙 Mage style", "Simsalabim! Heute verzaubern wir deinen Desktop!", "Abracadabra! Today we enchant your desktop!"),
        either("autumn_treat", "Herbst-Genuss: Kürbissuppe oder warmer Apfelkuchen?", "Autumn delight: pumpkin soup or warm apple pie?",
               "🎃 Kürbissuppe", "🎃 Pumpkin soup", "Schön würzig und wärmend. Ich schnuppere schon!", "So spiced and warming. I am already sniffing!",
               "🥧 Apfelkuchen", "🥧 Apple pie", "Zimtduft in der ganzen Wohnung… himmlisch!", "Cinnamon scent everywhere… heavenly!"),
        either("summer_evening", "Ein lauer Sommerabend: Glühwürmchen schauen oder am Lagerfeuer sitzen?", "A warm summer evening: watching fireflies or sitting by a campfire?",
               "✨ Glühwürmchen", "✨ Fireflies", "Winzige schwebende Laternen! Ich jage sie ganz vorsichtig.", "Tiny floating lanterns! I will chase them very gently.",
               "🔥 Lagerfeuer", "🔥 Campfire", "Knisterndes Feuer und Stockbrot-Duft. Wunderschön!", "Crackling fire and cozy warmth. Wonderful!"),
        either("gaming_cozy", "Freier Abend am PC: entspanntes Cozy-Game oder spannende Herausforderung?", "Free evening at the PC: relaxing cozy game or exciting challenge?",
               "🌿 Cozy-Game", "🌿 Cozy game", "Ich setze mein Headset auf und feuere dich entspannt an!", "I will put on my headset and cheer you on peacefully!",
               "🎮 Challenge", "🎮 Challenge", "Gamer-Modus an! Ich drücke dir alle Pfötchen für den Highscore!", "Gamer mode on! Crossing all paws for your high score!"),
        either("spring_day", "Frühlingssonne draußen: Picknick unter Kirschblüten oder Eisdiele?", "Spring sunshine outside: picnic under cherry blossoms or ice cream shop?",
               "🌸 Blüten-Picknick", "🌸 Blossom picnic", "Eine karierte Decke und rosa Blütenblätter im Fell!", "A checkered blanket and pink petals in my fur!",
               "🍦 Eisdiele", "🍦 Ice cream shop", "Zwei Kugeln gute Laune, bitte!", "Two scoops of good mood, please!"),
        free("dream_superpower", "Wenn du dir heute eine gemütliche Superkraft wünschen könntest, welche wäre es?", "If you could wish for one cozy superpower today, what would it be?",
             "Oh, die Kraft wäre fantastisch! Ich wäre sofort dein treuer Sidekick.", "Oh, that power would be awesome! I would be your loyal sidekick right away."),
        free("song_mood", "Welches Lied oder welche Musik passt gerade perfekt zu deiner Stimmung?", "Which song or music matches your mood right now?",
             "Schöne Wahl! Ich wippe schon im Takt mit den Öhrchen.", "Lovely pick! My ears are already bobbing to the beat."),
    ]
}

pub fn recall_for(facts: &[Fact], language: &str) -> Option<Interaction> {
    let usable: Vec<&Fact> = facts
        .iter()
        .filter(|f| {
            f.kind == "fact"
                && f.due_date.as_deref().map(|s| s.is_empty()).unwrap_or(true)
                && f.text.contains(" → ")
        })
        .collect();
    if usable.is_empty() {
        return None;
    }
    let idx = rand::thread_rng().gen_range(0..usable.len());
    let fact = usable[idx];
    let (q_raw, a_raw) = fact.text.split_once(" → ")?;
    let q: String = q_raw.trim().chars().take(100).collect();
    let a: String = a_raw.trim().chars().take(100).collect();
    let en = language == "en";
    let question = if fact.id % 2 == 0 {
        if en {
            format!("I remember: “{q}” – you said “{a}”. Is that still true?")
        } else {
            format!("Ich erinnere mich: „{q}“ – du sagtest „{a}“. Stimmt das noch?")
        }
    } else if en {
        format!("I made a note: {a}. (For “{q}”.) Is that still so?")
    } else {
        format!("Ich habe mir gemerkt: {a}. (Auf „{q}“.) Ist das noch so?")
    };
    Some(Interaction {
        id: format!("recall{}", fact.id),
        question,
        choices: vec![
            c(
                if en { "Yes, exactly!" } else { "Ja, genau!" },
                if en { "Yay, I paid good attention!" } else { "Yay, ich habe gut aufgepasst!" },
                "happy",
            ),
            c(
                if en { "It changed" } else { "Hat sich geändert" },
                if en { "Thanks for keeping me up to date!" } else { "Danke, dass du mich auf dem Laufenden hältst!" },
                "happy",
            ),
        ],
        reply: String::new(),
        remember: false,
        kind: "recall".into(),
    })
}

pub fn gem_id(text: &str) -> String {
    let mut hasher = Sha1::new();
    hasher.update(text.as_bytes());
    let hex = format!("{:x}", hasher.finalize());
    format!("gem{}", &hex[..8])
}

pub fn cached_interaction(entry: &CachedQuestion, language: &str) -> Interaction {
    let reply = if language == "en" {
        "Lovely, I will remember that! Thanks for telling me."
    } else {
        "Schön, das merke ich mir! Danke fürs Verraten."
    };
    Interaction {
        id: gem_id(&entry.text),
        question: entry.text.clone(),
        choices: entry
            .options
            .iter()
            .map(|o| c(o, reply, "happy"))
            .collect(),
        reply: reply.to_string(),
        remember: true,
        kind: String::new(),
    }
}

pub fn parse_batch(text: &str) -> Vec<CachedQuestion> {
    let mut raw = text.trim().to_string();
    if raw.starts_with("```") {
        raw = raw
            .trim_matches('`')
            .trim_start_matches("json")
            .trim()
            .to_string();
    }
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };
    let arr = match val {
        Value::Array(a) => a,
        Value::Object(mut o) => match o.remove("questions") {
            Some(Value::Array(a)) => a,
            _ => return Vec::new(),
        },
        _ => return Vec::new(),
    };

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for entry in arr {
        let Some(obj) = entry.as_object() else { continue };
        let Some(kind) = obj.get("type").and_then(|v| v.as_str()) else { continue };
        let Some(q_raw) = obj.get("text").and_then(|v| v.as_str()) else { continue };
        if !matches!(kind, "either" | "free") {
            continue;
        }
        let q_len = q_raw.trim().chars().count();
        if !(8..=140).contains(&q_len) {
            continue;
        }
        let q = q_raw.split_whitespace().collect::<Vec<_>>().join(" ");
        let opts_val = obj.get("options");
        let opts: Vec<String> = if kind == "either" {
            let Some(arr_o) = opts_val.and_then(|v| v.as_array()) else { continue };
            if arr_o.len() != 2 {
                continue;
            }
            let Some(o0) = arr_o[0].as_str().map(|s| s.trim().to_string()) else { continue };
            let Some(o1) = arr_o[1].as_str().map(|s| s.trim().to_string()) else { continue };
            if !(1..=30).contains(&o0.chars().count()) || !(1..=30).contains(&o1.chars().count()) || o0 == o1 {
                continue;
            }
            vec![o0, o1]
        } else {
            if let Some(arr_o) = opts_val.and_then(|v| v.as_array()) {
                if !arr_o.is_empty() {
                    continue;
                }
            }
            Vec::new()
        };
        if !seen.insert(q.clone()) {
            continue;
        }
        out.push(CachedQuestion {
            kind: kind.to_string(),
            text: q,
            options: opts,
        });
        if out.len() >= 5 {
            break;
        }
    }
    out
}

pub fn choose_interaction(
    recent: &[String],
    language: &str,
    facts: &[Fact],
    cached: &[CachedQuestion],
) -> Interaction {
    let skip_start = recent.len().saturating_sub(6);
    let skip: HashSet<&str> = recent[skip_start..].iter().map(|s| s.as_str()).collect();
    let mut rng = rand::thread_rng();

    let fresh: Vec<Interaction> = cached
        .iter()
        .map(|e| cached_interaction(e, language))
        .filter(|c| !skip.contains(c.id.as_str()))
        .collect();
    if !fresh.is_empty() && rng.gen::<f64>() < 0.5 {
        return fresh[rng.gen_range(0..fresh.len())].clone();
    }
    if let Some(rec) = recall_for(facts, language) {
        if !skip.contains(rec.id.as_str()) && rng.gen::<f64>() < 0.15 {
            return rec;
        }
    }
    let items = interactions_for(language);
    let filtered: Vec<&Interaction> = items.iter().filter(|i| !skip.contains(i.id.as_str())).collect();
    if filtered.is_empty() {
        items[rng.gen_range(0..items.len())].clone()
    } else {
        filtered[rng.gen_range(0..filtered.len())].clone()
    }
}

pub fn build_batch_prompt(pet_name: &str, user: &str, facts: &[String], language: &str) -> String {
    let lang = if language == "en" { "English" } else { "Deutsch" };
    let known = if facts.is_empty() {
        "-".to_string()
    } else {
        facts.iter().take(5).cloned().collect::<Vec<_>>().join(" | ")
    };
    format!(
        "Du bist {pet_name}, ein suesser Desktop-Begleiter von {user}. Bekannt ueber {user}: {known}\n\
         Erfinde 5 neue, kurze, liebevolle Fragen ({lang}) an {user}. Antworte NUR mit JSON: \
         [{{\"type\":\"either\",\"text\":\"...\",\"options\":[\"A\",\"B\"]}},{{\"type\":\"free\",\"text\":\"...\"}}]. \
         \"either\" hat genau 2 kurze Optionen, \"free\" keine. Text hoechstens 120 Zeichen, keine Links, nichts zum PC-Steuern."
    )
}

pub fn build_reaction_prompt(
    item: &Interaction,
    answer: &str,
    pet_name: &str,
    species: &str,
    emoji: &str,
    ai_persona: &str,
    sound: &str,
    user: &str,
    facts: &[String],
) -> String {
    let known = if facts.is_empty() {
        "-".to_string()
    } else {
        facts.iter().take(5).cloned().collect::<Vec<_>>().join(" | ")
    };
    format!(
        "Du bist {pet_name} ({species} {emoji}). {ai_persona} Typischer Laut: {sound}. Bekannt ueber {user}: {known}\n\
         Du hast gefragt: \"{}\"\n{user} antwortet: \"{answer}\"\n\
         Reagiere in der Stimme deiner Figur in 1-2 kurzen Saetzen, hoechstens 1 Emoji, stelle keine neue Frage.",
        item.question
    )
}

pub enum AnswerInput<'a> {
    ChoiceIndex(usize),
    FreeText(&'a str),
}

pub fn reaction_for(
    item: &Interaction,
    answer: AnswerInput<'_>,
    character: &str,
    name: &str,
    language: &str,
) -> Option<(String, String)> {
    let (reply, action) = if !item.choices.is_empty() {
        let AnswerInput::ChoiceIndex(idx) = answer else {
            return None;
        };
        let ch = item.choices.get(idx)?;
        (ch.reply.clone(), ch.action.clone())
    } else {
        let AnswerInput::FreeText(txt) = answer else {
            return None;
        };
        if txt.trim().is_empty() || txt.chars().count() > 280 {
            return None;
        }
        (item.reply.clone(), "happy".to_string())
    };

    let en = language == "en";
    let sound = if character.contains("fox") {
        if en { "Yip~" } else { "Fiep~" }
    } else if character.contains("bunny") {
        if en { "Snuggle~" } else { "Mümmel~" }
    } else if character.starts_with("dog_") {
        if en { "Woof~" } else { "Wuff~" }
    } else if character.starts_with("cat_") {
        if en { "Purr~" } else { "Schnurr~" }
    } else {
        "✨"
    };
    Some((format!("{name}: {sound} {reply}"), action))
}

pub fn save_answer(
    store: &MemoryStore,
    cfg: &Config,
    item: &Interaction,
    answer: AnswerInput<'_>,
    reply: &str,
    character: &str,
) {
    let text = match answer {
        AnswerInput::ChoiceIndex(idx) => match item.choices.get(idx) {
            Some(ch) => ch.label.clone(),
            None => return,
        },
        AnswerInput::FreeText(t) => {
            let trimmed = t.trim();
            if trimmed.is_empty() || trimmed.chars().count() > 280 {
                return;
            }
            trimmed.to_string()
        }
    };
    let consent = cfg.get_bool("privacy.consent_given", false);
    if consent && cfg.get_bool("privacy.remember", true) && item.remember {
        store.add_fact(&format!("{} → {}", item.question, text), None, "fact");
    }
    if consent && cfg.get_bool("privacy.save_chats", true) {
        store.add_message("assistant", &item.question, character);
        store.add_message("user", &text, character);
        store.add_message("assistant", reply, character);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_has_37_interactions_and_batch_parses() {
        assert_eq!(interactions_for("de").len(), 45);
        assert_eq!(interactions_for("en").len(), 45);
        assert!(interactions_for("de").len() >= 37);

        let raw = r#"```json
        [
          {"type":"either","text":"Magst du lieber Kakao oder Espresso?","options":["Kakao","Espresso"]},
          {"type":"free","text":"Welches Lied hast du heute als erstes gehört?"},
          {"type":"either","text":"bad","options":["A","B"]}
        ]```"#;
        let parsed = parse_batch(raw);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].kind, "either");
        assert_eq!(parsed[1].kind, "free");
    }
}
