//! The last ferry. All story state is scoped to the current save.
use super::*;
use crate::story::Story;

const KEY: &str = "ferry:chapter";
const PATH: &str = "ferry:seat";
const ROOM: &str = "ferry:attic";
const END: &str = "ferry:end";
type Pair = (&'static str, &'static str);
fn tr(s: Pair) -> &'static str {
    bi(s.0, s.1)
}

struct Page {
    title: Pair,
    line: Pair,
    choices: [Pair; 2],
    correct: Option<usize>,
    clue: Pair,
}
const NEXT: Pair = ("Weiter", "Continue");
const BOOK: [Page;7] = [
    Page { title: ("Eine Fahrkarte zu viel","One ticket too many"),
        line: ("Kylie hat sich auf deinen Schuh gesetzt. Unter ihrer Pfote knistert eine Fahrkarte von gestern. „Die war in meinem Kissen. Auf der Rückseite steht, ich soll dich mitnehmen.“ Am Kai wartet Luna. Sie hat nur einen Koffer dabei. Er schnurrt.",
               "Kylie sits on your shoe. Yesterday’s ticket crackles under her paw. “It was in my pillow. The back says to bring you.” Luna waits at the pier with a single suitcase. It purrs."),
        choices:[("Luna den Fensterplatz lassen","Give Luna the window seat"),("Mit Luna an Deck bleiben","Stay on deck with Luna")],correct:None,clue:NEXT },
    Page { title: ("Der leere Kai","The empty pier"),
        line: ("Die Fähre fährt nur, wenn beide Ufer leuchten. Milla hat alle Lampen am anderen Ufer mitgenommen. Unter dem Steg siehst du einen zweiten Mond. Wie bekommst du ein zweites Licht?",
               "The ferry sails only when both banks shine. Milla took every lamp on the far bank. Under the jetty you see a second moon. How can we make a second light?"),
        choices:[("Den Spiegel zum Ufer drehen","Turn the mirror towards the bank"),("Eine zweite Kerze hier anzünden","Light another candle here")],correct:Some(0),
        clue:("Kylie stupst das Spiegelbild mit der Nase an. „Der Mond hat auch nur eine Lampe.“","Kylie nudges the reflection. “The moon only has one lamp too.”") },
    Page { title: ("Das Schnurren","The purr"),
        line: ("Im Koffer liegt ein winziges Tonbandgerät. Luna drückt auf Wiedergabe. „Wenn du zum ersten Mal allein schläfst, hör dir das an.“ Es ist Millas Stimme. „Ich hab mich nie getraut, bis zum Ende zu hören“, sagt Luna.",
               "The case holds a tiny tape recorder. Luna presses play. “Listen to this the first time you sleep alone.” Milla’s voice. “I never dared listen to the end,” Luna says."),
        choices:[("Zusammen weiterhören","Listen together"),("Luna die Stopptaste zeigen","Show Luna the stop button")],correct:None,clue:NEXT },
    Page { title: ("Drei Knoten","Three knots"),
        line: ("Am Bootshaus hängt das Seil mit den alten Abfahrtszeiten. Ein Knoten, zwei Knoten, vier Knoten. Dann ist es gerissen. Wie viele Knoten braucht das nächste Stück?",
               "The rope outside the boathouse marks old departure times. One knot, two knots, four knots. Then it breaks. How many knots should the next section have?"),
        choices:[("Sechs","Six"),("Acht","Eight")],correct:Some(1),
        clue:("Luna legt jedes Seilstück doppelt.","Luna folds each piece of rope in two.") },
    Page { title: ("Wer hat uns abgeholt?","Who came for us?"),
        line: ("Niemand steht am Steuer. Der Motor ist seit Jahren kaputt. Am Ufer zieht Milla die Fähre an einem Seil zu sich, Pfote für Pfote. „Ich dachte, du wärst fort.“ Luna schüttelt den Kopf. „Ich stand jeden Abend drüben.“",
               "Nobody is steering. The engine broke years ago. On shore Milla pulls the ferry in, paw over paw. “I thought you left.” Luna shakes her head. “I stood across the water every night.”"),
        choices:[("Milla beim Ziehen helfen","Help Milla pull"),("Luna als Erste aussteigen lassen","Let Luna step off first")],correct:None,clue:NEXT },
    Page { title: ("Die fehlende Minute","The missing minute"),
        line: ("Auf der Bandhülle steht „drei Minuten“. Zwei Minuten hört man Schnurren, dann 45 Sekunden Regen. Wie lange muss Luna noch warten, bis die Aufnahme ganz vorbei ist?",
               "The tape is marked “three minutes”. There are two minutes of purring, then 45 seconds of rain. How long is left?"),
        choices:[("15 Sekunden","15 seconds"),("45 Sekunden","45 seconds")],correct:Some(0),
        clue:("Von der letzten Minute fehlen nur noch ein paar Tropfen.","Only a few drops of the last minute remain.") },
    Page { title: ("Die andere Seite","The other side"),
        line: ("Dann sagt eine sehr kleine Stimme „Nochmal, Milla!“ Kylie starrt auf ihre Pfoten. „Das bin ja ich.“ Das Schnurren war keine Aufnahme von früheren Fahrten. Es war das Geräusch, zu dem alle drei damals eingeschlafen sind. Milla reicht euch den Schlüssel zum Bootshaus.",
               "A tiny voice says “Again, Milla!” Kylie stares at her paws. “That’s me.” The purr wasn’t a recording of an old crossing. It was the sound all three once fell asleep to. Milla hands you the boathouse key."),
        choices:[("Hier ein Nachtcafé eröffnen","Open a night café here"),("Wieder jeden Abend fahren","Sail every evening again")],correct:None,clue:NEXT },
];

fn advance(st: &Story, chapter: usize, pick: usize, day: i64) -> bool {
    let Some(page) = BOOK.get(chapter) else {
        return false;
    };
    if pick > 1 || page.correct.is_some_and(|c| pick != c) {
        return false;
    }
    st.tx(|t| {
        if t.num(KEY) != chapter as i64 {
            return Ok(false);
        }
        match chapter {
            0 => t.set(PATH, &pick.to_string()),
            2 => t.set("ferry:tape", &pick.to_string()),
            4 => t.set("ferry:rope", &pick.to_string()),
            6 => {
                let ending = if pick == 0 && t.get(ROOM).is_some() && t.num("ferry:tape") == 1 {
                    "nest"
                } else if pick == 0 {
                    "cafe"
                } else {
                    "boat"
                };
                t.set(END, ending);
                t.set("ferry:letter", &(day + 14).to_string());
            }
            _ => {}
        }
        t.set(KEY, &(chapter + 1).to_string());
        Ok(true)
    })
    .unwrap_or(false)
}

fn ending(id: &str) -> &'static str {
    match id {
        "nest" => bi("Das Dachzimmer · Über dem Café darf jeder die Welt kurz anhalten. Luna legt die Stopptaste neben das Gästekissen. Heute schläft sie ein, bevor das Band zu Ende ist.",
                     "The loft · Upstairs, anyone can pause the world. Luna puts the stop button by the guest pillow. Tonight she falls asleep before the tape ends."),
        "boat" => bi("Die Abendlinie · Am nächsten Abend wartet am anderen Ufer ein kleiner Fuchs mit einem Koffer. Diesmal stehen zwei am Seil. Du hältst die Lampe.",
                     "The evening line · A little fox waits across the water with a case. This time two friends pull the rope. You hold the lamp."),
        _ => bi("Das Nachtcafé · Am Fenster ist jetzt immer ein Platz frei. Als du gehst, reicht Milla dir zwei warme Tassen. Eine für den Heimweg. Eine für den Rückweg.",
                "The night café · There is always a free window seat. Milla hands you two warm cups. One for the way home. One for the way back."),
    }
}

#[derive(Default)]
pub(super) struct Ferry {
    hint: Option<usize>,
    notebook: Option<std::sync::mpsc::Receiver<String>>,
    failure: bool,
    pic: Option<PreviewTexture>,
}

// Painted in logical points. The round cabin window doubles as a discoverable latch.
fn harbour(ui: &mut egui::Ui, chapter: usize, attic: bool) -> bool {
    let compact = ui.available_width() < 430.;
    let (r, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), if compact { 86. } else { 136. }),
        egui::Sense::hover(),
    );
    let p = ui.painter_at(r);
    let at = |x: f32, y: f32| {
        egui::pos2(
            r.left() + x * r.width(),
            r.top() + y - if compact { 32. } else { 0. },
        )
    };
    let c = Color32::from_rgb;
    let gold = c(255, 215, 146);
    p.rect_filled(r, 14., c(38, 44, 80));
    p.circle_filled(
        at(0.78, if compact { 52. } else { 34. }),
        24.,
        c(75, 77, 107),
    );
    p.circle_filled(at(0.78, if compact { 52. } else { 34. }), 17., gold);
    for i in 0..28 {
        p.circle_filled(
            at(
                ((i * 73 + 9) % 100) as f32 / 100.,
                8. + ((i * 31) % 56) as f32,
            ),
            if i % 3 == 0 { 1.3 } else { 0.7 },
            Color32::WHITE,
        );
    }
    p.rect_filled(
        egui::Rect::from_min_max(at(0., 87.), r.max),
        9.,
        c(38, 83, 106),
    );
    for i in 0..15 {
        let q = at(
            ((i * 37 + 7) % 96) as f32 / 100.,
            93. + ((i * 13) % 39) as f32,
        );
        p.line_segment(
            [q, q + Vec2::new(13., 0.)],
            Stroke::new(1.6, c(90, 149, 164)),
        );
    }
    let phase = if !crate::theme::reduced_motion() && ui.is_rect_visible(r) {
        ui.ctx().request_repaint_after(Duration::from_millis(75));
        (ui.input(|i| i.time * 1.8).sin()) as f32
    } else {
        0.
    };
    for i in 0..6 {
        let q = at(0.78, 91. + 5. * i as f32);
        let d = Vec2::new(8. + ((i * 11) % 16) as f32 + 3. * phase, 0.);
        p.line_segment([q - d, q + d], Stroke::new(2., c(198, 164, 124)));
    }
    let tower = at(0.92, 87.);
    for i in 0..4 {
        let d = Vec2::new(9. - i as f32, 5.);
        let mid = tower - Vec2::new(0., 5. + 10. * i as f32);
        p.rect_filled(
            egui::Rect::from_min_max(mid - d, mid + d),
            1.,
            if i % 2 == 0 {
                c(245, 207, 169)
            } else {
                c(171, 82, 82)
            },
        );
    }
    p.circle_filled(
        tower - Vec2::new(0., 43.),
        9.,
        Color32::from_rgba_unmultiplied(255, 209, 127, 65),
    );
    p.circle_filled(tower - Vec2::new(0., 43.), 5., gold);
    let b = at(0.23 + 0.065 * chapter.min(7) as f32, 82. + phase * 1.6);
    let rect = |x: f32, y: f32, w: f32, h: f32| {
        egui::Rect::from_min_size(b + Vec2::new(x, y), Vec2::new(w, h))
    };
    p.rect_filled(rect(-29., -27., 58., 26.), 4., c(183, 109, 91));
    p.rect_filled(rect(-33., -30., 66., 5.), 2., c(249, 183, 138));
    for x in [-18., 0., 18.] {
        p.circle_filled(
            b + Vec2::new(x, -14.),
            6.,
            if attic { Color32::WHITE } else { gold },
        );
    }
    p.rect_filled(rect(-46., -4., 92., 17.), 8., c(116, 56, 66));
    p.rect_filled(rect(-46., -4., 92., 5.), 2., c(255, 178, 132));
    let latch = ui.interact(
        rect(-12., -26., 24., 24.),
        ui.id().with("hatch"),
        egui::Sense::click(),
    );
    latch
        .on_hover_text(bi(
            "Im Fenster glitzert etwas…",
            "Something glints in the window…",
        ))
        .clicked()
}

impl Ferry {
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        cfg: &Config,
        store: &MemoryStore,
        pets: &[Pet],
    ) {
        let st = Story::new(store, crate::story::profile(cfg));
        let n = st.num(KEY).clamp(0, 7) as usize;
        let day = chrono::Local::now()
            .date_naive()
            .signed_duration_since(chrono::NaiveDate::default())
            .num_days();
        let room = st.get(ROOM).is_some();
        let en = is_en();
        if ui.available_width() >= 430. {
            ui.heading(bi("Die letzte Fähre", "The last ferry"));
        }
        if harbour(ui, n, room) {
            st.set(ROOM, "1");
        }
        ui.add_space(6.);
        if let Some(page) = BOOK.get(n) {
            section_card(ui, |ui| {
                ui.label(
                    RichText::new(format!("{} / 7   ·   {}", n + 1, tr(page.title)))
                        .color(COL_ACCENT_TEXT())
                        .strong(),
                );
                if n == 2 {
                    ui.label(if st.num(PATH) == 0 {
                        bi(
                            "In der Scheibe sieht Luna dich lächeln.",
                            "Luna sees your smile in the glass.",
                        )
                    } else {
                        bi(
                            "An Deck schiebt Luna ihre kalten Pfoten unter deinen Ärmel.",
                            "On deck Luna tucks cold paws into your sleeve.",
                        )
                    });
                }
                if n == 5 {
                    ui.label(if st.num("ferry:rope") == 0 {
                        bi(
                            "In deiner Hand bleibt ein Stück roter Faden.",
                            "A red thread stays in your hand.",
                        )
                    } else {
                        bi(
                            "Luna hält Milla die Tür auf. Keine von beiden sagt etwas.",
                            "Luna holds the door for Milla. Neither says a word.",
                        )
                    });
                }
                ui.label(RichText::new(tr(page.line)).size(17.));
                ui.add_space(8.);
                if self.hint == Some(n) {
                    ui.label(RichText::new(tr(page.clue)).color(COL_ACCENT_TEXT()));
                }
                ui.horizontal_wrapped(|ui| {
                    for (i, s) in page.choices.iter().enumerate() {
                        if ui.button(tr(*s)).clicked() {
                            if !advance(&st, n, i, day) {
                                self.hint = Some(n)
                            } else {
                                self.hint = None
                            }
                        }
                    }
                    if page.correct.is_some() && ui.button(bi("Tipp", "Hint")).clicked() {
                        self.hint = Some(n);
                    }
                });
            });
        } else if let Some(id) = st.get(END) {
            section_card(ui, |ui| {
                ui.label(RichText::new(ending(&id)).size(17.));
                let left = st.num("ferry:letter") - day;
                if left > 0 {
                    ui.label(format!(
                        "✉ {} {left} {}",
                        bi("Post in", "Letter in"),
                        bi("Tagen", "days")
                    ));
                } else {
                    ui.label(if id=="boat" {bi("✉ Der kleine Fuchs schreibt, dass er jetzt selbst die Lampe halten darf.","✉ The little fox writes that he gets to hold the lamp now.")}
                    else {bi("✉ Luna hat einen Teefleck eingekreist. „Der sieht aus wie wir drei von oben.“","✉ Luna circled a tea stain. “That’s us three from above.”")});
                }
            });
        }
        if room {
            ui.label(bi("★ Geheimzimmer · Hinter dem runden Fenster liegt Millas Dachzimmer. Unter drei Decken steckt ein Zettel. „Auch wer Pause macht, gehört dazu.“",
                        "★ Secret room · Behind the porthole lies Milla’s loft. Under three blankets a note reads “Even during a break, you belong.”"));
        }
        self.keepsakes(ui, &st, pets, cfg, day, en);
    }

    fn keepsakes(
        &mut self,
        ui: &mut egui::Ui,
        st: &Story,
        pets: &[Pet],
        cfg: &Config,
        day: i64,
        en: bool,
    ) {
        let n = st.num(KEY);
        let speed = Speed::from_cfg(cfg);
        let crew: Vec<_> = pets
            .iter()
            .filter(|p| p.active && p.stage(speed).0 != Stage::Egg)
            .collect();
        let stamps = st.keys_with_prefix("ferry:stamp:").len();
        ui.horizontal_wrapped(|ui| {
            for (earned, label) in [
                (n > 0, bi("Passagier", "Passenger")),
                (st.get(ROOM).is_some(), bi("Schlüsselfinder", "Key finder")),
                (stamps > 0, bi("Spurensucher", "Tracker")),
                (n >= 7, bi("Heimkehr", "Homecoming")),
            ] {
                ui.label(
                    RichText::new(format!("{} {label}", if earned { "★" } else { "☆" })).color(
                        if earned {
                            COL_ACCENT_TEXT()
                        } else {
                            COL_MUTED()
                        },
                    ),
                );
            }
        });
        if n == 0 {
            return;
        }
        section_card(ui, |ui| {
            ui.strong(bi("Das Fundbüro am Kai", "Pier lost and found"));
            if crew.is_empty() {
                ui.label(bi(
                    "Komm mit deinem geschlüpften Tier zurück.",
                    "Return with a hatched friend.",
                ));
            }
            for p in &crew {
                let key = format!("ferry:stamp:{}", p.id);
                let (object, memory) = token(&p.species);
                ui.push_id(p.id,|ui|{
                    ui.collapsing(format!("{} · {}",p.name,tr(object)),|ui|{
                        let (stage,_)=p.stage(speed);
                        self.pic.get_or_insert_with(PreviewTexture::new).show(ui,&ui.ctx().clone(),&p.species,&[],76.*stage.scale().max(0.75));
                        ui.label(tr(memory));
                        match st.get(&key).as_deref() {
                            None => {
                                ui.label(bi("Was soll damit passieren?","What shall we do with it?"));
                                if ui.button(bi("In die Bordkiste legen","Keep it on board")).clicked(){st.set(&key,"ship");}
                                if ui.button(bi("Ans Fenster hängen","Hang it by the window")).clicked(){st.set(&key,"light");}
                            }
                            Some(_) if n<4 => {ui.label(bi("Am Bootshaus wartet die zweite Spur.","The next clue is at the boathouse."));}
                            Some(choice) if choice=="light" || choice=="ship" => {
                                ui.label(if choice=="light" {bi("Der Schatten zeigt auf ein loses Brett.","Its shadow points to a loose board.")}
                                    else {bi("Beim Ablegen klappert etwas unter der Kiste.","Something rattles beneath the chest.")});
                                if ui.button(bi("Brett anheben","Lift the board")).clicked(){
                                    st.set(&key,if choice=="light" {"window_done"} else {"chest_done"});
                                }
                            }
                            Some(choice) => {
                                ui.label(format!("★ {} · {}",tr(object),if choice=="window_done" {
                                    bi("Ein Foto von der ersten Fahrt. Das Licht hat es warm gemacht.","A photo from the first crossing, warmed by sunlight.")
                                } else {bi("Eine Bordkarte mit zwei Pfotenabdrücken. Einer passt genau.","A ticket with two paw prints. One is a perfect match.")}));
                            }
                        }
                    });
                });
            }
        });
        let Some(p) = crew.first() else { return };
        let diary = format!("ferry:diary:{day}");
        section_card(ui, |ui| {
            ui.strong(bi("Das Logbuch", "Captain’s log"));
            let second = crew.get(1).map_or("Luna", |q| q.name.as_str());
            let note = if en {
                format!(
                    "{} and {second} · {}. We saved a spot for each other.",
                    p.name,
                    tr(BOOK[(n - 1).clamp(0, 6) as usize].title)
                )
            } else {
                format!(
                    "{} und {second} · {}. Wir haben uns gegenseitig einen Platz freigehalten.",
                    p.name,
                    tr(BOOK[(n - 1).clamp(0, 6) as usize].title)
                )
            };
            if let Some(rx) = &self.notebook {
                match rx.try_recv() {
                    Ok(line) => {
                        self.notebook = None;
                        self.failure = !crate::story::dialogue::variant_allowed(st, &line);
                        if !self.failure {
                            st.set(&diary, &line);
                        }
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        self.notebook = None;
                        self.failure = true;
                    }
                    Err(_) => {
                        ui.spinner();
                        ui.ctx().request_repaint_after(Duration::from_millis(150));
                    }
                }
            }
            if self.failure {
                ui.label(bi(
                    "Heute nehmen wir die handgeschriebene Version.",
                    "Let’s use the handwritten version today.",
                ));
            }
            if let Some(line) = st.get(&diary) {
                ui.label(line);
                if ui.button(bi("Eintrag entfernen", "Remove entry")).clicked() {
                    st.del(&diary);
                }
            } else if self.notebook.is_none() {
                ui.label(&note);
                if ui
                    .button(bi("Für heute eintragen", "Record today"))
                    .clicked()
                {
                    st.set(&diary, &note);
                }
                if crate::llm::is_ready(cfg)
                    && ui
                        .button(bi(
                            "Lokal von den Tieren schreiben lassen",
                            "Let the pets write locally",
                        ))
                        .clicked()
                {
                    let voice = game::bonds::character(p).unwrap_or(bi("leise", "quiet"));
                    let prompt = if en {
                        format!("Write one warm diary sentence in English, with a {voice} voice. No extra events. {note}")
                    } else {
                        format!("Schreibe einen liebevollen Tagebuchsatz auf Deutsch. Deine Stimme ist {voice}. Erfinde keine Ereignisse. {note}")
                    };
                    let (tx, rx) = std::sync::mpsc::channel();
                    self.notebook = Some(rx);
                    let cfg = cfg.clone();
                    std::thread::spawn(move || {
                        if let Ok(reply) = crate::llm::ask_prompt(&cfg, &prompt, 90., 85) {
                            let _ = tx.send(reply);
                        }
                    });
                }
            }
            ui.collapsing(bi("Frühere Einträge", "Previous entries"), |ui| {
                let mut entries = st.keys_with_prefix("ferry:diary:");
                entries.sort();
                for (key, line) in entries.into_iter().rev().filter(|(k, _)| k != &diary) {
                    ui.push_id(&key, |ui| {
                        ui.label(line);
                        if ui.small_button(bi("Entfernen", "Remove")).clicked() {
                            st.del(&key);
                        }
                    });
                }
            });
        });
    }
}

fn token(id: &str) -> (Pair, Pair) {
    match crate::sprites::custom::body_id(id) {
        "cat_mochi" => (
            ("Fingerhut", "Thimble"),
            (
                "„So klein war meine erste Tasse. Milla hat mich dreimal nachschenken lassen.“",
                "“My first cup was this tiny. Milla let me have three refills.”",
            ),
        ),
        "cat_luna" => (
            ("Bleistift", "Pencil"),
            (
                "„Ich habe jede Abfahrt aufgeschrieben, damit sie mich nicht vergisst.“",
                "“I wrote down each departure so she wouldn’t forget me.”",
            ),
        ),
        "dog_shiba" => (
            ("Rote Leine", "Red leash"),
            (
                "„Früher hab ich den Wind Gassi geführt.“",
                "“I used to take the wind for walks.”",
            ),
        ),
        "dog_balu" => (
            ("Klingel", "Bell"),
            (
                "„Ich war zu klein zum Bellen. Also hat sie für mich gerufen.“",
                "“I was too small to bark. She called for me.”",
            ),
        ),
        "fantasy_drago" => (
            ("Streichholz", "Match"),
            (
                "„Das erste Mal Feuer war ein Nieser.“",
                "“My first flame was a sneeze.”",
            ),
        ),
        "fantasy_byte" => (
            ("Nulltaste", "Zero key"),
            (
                "„Als wir noch zu zweit waren, war Null die Zahl der leeren Stühle.“",
                "“When there were two of us, zero counted the empty chairs.”",
            ),
        ),
        "fantasy_spooky" => (
            ("Bettzipfel", "Sheet corner"),
            (
                "„Da hielt man mich fest, wenn der Wind kam.“",
                "“That’s where they held me when the wind blew.”",
            ),
        ),
        "fantasy_axolotl" => (
            ("Muschel", "Seashell"),
            (
                "„Ich habe unter Wasser zugehört. Ihr klingt wie Regen.“",
                "“I listened underwater. You sound like rain.”",
            ),
        ),
        "animal_penguin" => (
            ("Schlittschuh", "Skate"),
            (
                "„Den anderen trägt mein erster Tanzpartner.“",
                "“My first dance partner wears the other one.”",
            ),
        ),
        "animal_bunny" => (
            ("Möhrensamen", "Carrot seed"),
            (
                "„Auf dem ersten Boot hatten wir einen Garten im Eimer.“",
                "“On our first boat we grew a garden in a bucket.”",
            ),
        ),
        "animal_fox" => (
            ("Kompass", "Compass"),
            (
                "„Als ich verloren ging, zeigte die Nadel auf mein Herz.“",
                "“When I got lost the needle pointed to my heart.”",
            ),
        ),
        "animal_panda" => (
            ("Bambusflöte", "Bamboo flute"),
            (
                "„Damit habe ich die Nebelhörner nachgemacht.“",
                "“I used to imitate foghorns with this.”",
            ),
        ),
        "animal_hamster" => (
            ("Walnussschale", "Walnut shell"),
            (
                "„Mein erstes Rettungsboot. Mit Platz für einen Kern.“",
                "“My first lifeboat. Room for a single seed.”",
            ),
        ),
        "animal_raccoon" => (
            ("Silberlöffel", "Silver spoon"),
            (
                "„Ich hab den Mond poliert, bis er darin zu sehen war.“",
                "“I polished the moon until I saw it in here.”",
            ),
        ),
        "animal_frog" => (
            ("Seerosenblatt", "Lily pad"),
            (
                "„Da stand ich bei meinem allerersten Solo.“",
                "“I stood here for my first solo.”",
            ),
        ),
        "animal_arctic_fox" => (
            ("Eisblume", "Frost flower"),
            (
                "„Ein Stück vom Winter, in dem wir uns gefunden haben.“",
                "“A bit of the winter we found each other.”",
            ),
        ),
        _ => (
            ("Kakaodose", "Cocoa tin"),
            (
                "„Wir haben darin den Duft vom ersten Frühstück aufgehoben.“",
                "“We kept the scent of our first breakfast in here.”",
            ),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_endings_and_no_skipping() {
        for (attic, stop, final_pick, id) in [
            (true, 1, 0, "nest"),
            (false, 1, 0, "cafe"),
            (true, 0, 1, "boat"),
        ] {
            let store = game::test_store(id);
            let st = Story::new(&store, "main");
            if attic {
                st.set(ROOM, "1");
            }
            assert!(!advance(&st, 1, 0, 10));
            for (i, p) in BOOK.iter().enumerate() {
                if let Some(answer) = p.correct {
                    assert!(!advance(&st, i, 1 - answer, 10));
                }
                assert!(advance(
                    &st,
                    i,
                    p.correct.unwrap_or(if i == 2 {
                        stop
                    } else if i == 6 {
                        final_pick
                    } else {
                        0
                    }),
                    10
                ));
                assert!(!advance(&st, i, 0, 10));
            }
            assert_eq!(st.get(END).as_deref(), Some(id));
            assert_eq!(st.num("ferry:letter"), 24);
            assert_eq!(Story::new(&store, "sandbox").num(KEY), 0);
        }
    }
}
