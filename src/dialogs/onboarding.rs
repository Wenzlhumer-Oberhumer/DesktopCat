use eframe::egui::{self, RichText};

use crate::config::Config;
use crate::dialogs::{COL_ACCENT_TEXT, 
    accent_button, bi, is_en, section_card, DialogAction, PreviewTexture, COL_MUTED,
    COL_OK, COL_TEXT,
};
use crate::i18n;
use crate::local_llm;
use crate::sprites::CHARACTERS;

pub struct OnboardingState {
    pub step: usize, // 0..=6 (7 steps)
    pub lang: String,
    pub pet_name: String,
    pub user_name: String,
    pub char_id: String,
    pub world_mode: String,
    pub season_theme: String,
    pub consent_local_memory: bool,
    pub benchmark: bool,
    pub autostart: bool,
    pub game_mode: String,
}

impl OnboardingState {
    pub fn from_cfg(cfg: &Config) -> Self {
        Self {
            step: 0,
            lang: cfg.get_str("language", "de"),
            pet_name: cfg.get_str("pet.name", "Kylie"),
            user_name: cfg.get_str("pet.user_name", "Boss"),
            char_id: cfg.get_str("pet.character", "cat_mochi"),
            world_mode: cfg.get_str("season_world.mode", "cat_and_world"),
            season_theme: cfg.get_str("season_world.theme", "auto"),
            consent_local_memory: cfg.get_bool("learning.chat", false),
            benchmark: false,
            autostart: cfg.get_bool("autostart", true),
            game_mode: crate::game::goals::mode(cfg),
        }
    }
}

pub fn ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cfg: &Config,
    st: &mut OnboardingState,
    preview: &mut PreviewTexture,
    actions: &mut Vec<DialogAction>,
    close_now: &mut bool,
) {
    let step_hdr = if is_en() {
        format!("🐾 Welcome — Step {} of 7", st.step + 1)
    } else {
        format!("🐾 Willkommen — Schritt {} von 7", st.step + 1)
    };
    ui.heading(RichText::new(step_hdr).color(COL_ACCENT_TEXT()).size(19.0));
    ui.add_space(6.0);

    egui::ScrollArea::both()
        .id_salt(("onboarding_step_scroll", st.step))
        .auto_shrink([false, false])
        .min_scrolled_height(48.0)
        .max_height((ui.available_height() - 55.0).max(48.0))
        .show(ui, |ui| {
            let portrait = if ui.available_width() < 450.0 { 72.0 } else { 116.0 };
            ui.horizontal(|ui| {
                preview.show(ui, ctx, &st.char_id, &[], portrait);
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    let titles: &[(&str, &str)] = &[
                        ("Hallo! Schön, dass du da bist 💖", "Hello! Lovely to meet you 💖"),
                        ("Wie sollen wir heißen?", "What should our names be?"),
                        ("Wähle deinen Start-Gefährten", "Choose your starter companion"),
                        ("KI-Gehirn & Lokales Gedächtnis 🧠🔒", "AI Brain & Local Memory 🧠🔒"),
                        ("Deine Saison-Welt ❄🌸☀🍂", "Your Season World ❄🌸☀🍂"),
                        ("Tipps & Steuerung ✨", "Tips & Controls ✨"),
                        ("Alles bereit!", "All set!"),
                    ];
                    let (de, en) = titles[st.step.min(6)];
                    ui.label(RichText::new(bi(de, en)).strong().size(16.0).color(COL_TEXT()));
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(bi(
                            "Du kannst alles jederzeit im Einstellungs-Menü ändern.",
                            "You can change everything anytime in Settings.",
                        ))
                        .color(COL_MUTED()),
                    );
                });
            });
            ui.add_space(10.0);

            section_card(ui, |ui| match st.step {
                0 => {
                    ui.label(RichText::new("Sprache / Language:").strong().color(COL_TEXT()));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_value(&mut st.lang, "de".to_string(), "Deutsch")
                            .clicked()
                        {
                            i18n::set_language("de");
                        }
                        if ui
                            .selectable_value(&mut st.lang, "en".to_string(), "English")
                            .clicked()
                        {
                            i18n::set_language("en");
                        }
                    });
                    ui.add_space(10.0);
                    ui.label(bi(
                        "Öffne nach der Einrichtung „Kylies Welt → Post“. Dort wartet Kylies Ei auf dich. Hilf ihm beim Wackeln, um die Geschichte zu beginnen.",
                        "After setup, open “Kylie’s world → Post”. Kylie’s egg is waiting there. Help it wobble to start the story.",
                    ));
                }
                1 => {
                    ui.label(bi("Name deines Haustiers:", "Your pet's name:"));
                    ui.text_edit_singleline(&mut st.pet_name);
                    ui.add_space(10.0);
                    ui.label(bi("Wie soll ich dich nennen?", "What should I call you?"));
                    ui.text_edit_singleline(&mut st.user_name);
                }
                2 => {
                    ui.label(bi(
                        "Level-1 Start-Gefährten (weitere 14 schaltest du durch Freundschaft frei!):",
                        "Level 1 starter companions (unlock 14 more through friendship!):",
                    ));
                    ui.add_space(8.0);
                    for &cid in &["cat_mochi", "animal_arctic_fox", "animal_cocoa_bunny"] {
                        if let Some(ch) = CHARACTERS.iter().find(|c| c.id == cid) {
                            let _ = ui.selectable_value(
                                &mut st.char_id,
                                cid.to_string(),
                                format!("{} {} — {}", super::dialog_text(ch.emoji), ch.name, ch.species()),
                            );
                            ui.add_space(4.0);
                        }
                    }
                }
                3 => {
                    ui.label(RichText::new(bi("🧠 Die ganze Geschichte ist ohne KI spielbar.", "🧠 You can play the entire story without AI.")).strong().color(COL_TEXT()));
                    ui.label(bi(
                        "Lokale KI für den Chat kannst du jederzeit unter Einstellungen → KI-Gehirn einrichten.",
                        "You can set up local AI for chat anytime in Settings → AI Brain.",
                    ));
                    if local_llm::offer_first_benchmark(cfg) {
                        let total: f32 = local_llm::Hardware::detect().candidates().iter().map(|m| m.download_gb()).sum();
                        ui.label(RichText::new(if is_en() {
                            format!("The test downloads several GB of models (about {total:.1} GB on this PC), measures their speed locally and keeps the best fit.")
                        } else {
                            format!("Der Test lädt mehrere GB an Modellen herunter (auf diesem PC etwa {total:.1} GB), misst ihr Tempo lokal und behält das passendste Modell.")
                        }).color(COL_MUTED()).size(12.0));
                        ui.checkbox(&mut st.benchmark, bi(
                            "Nach der Einrichtung Modelle herunterladen und testen",
                            "Download and test models after setup",
                        ));
                    } else {
                        st.benchmark = false;
                    }
                    ui.label(RichText::new(local_llm::Hardware::detect().summary()).color(COL_MUTED()).size(11.5));
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(6.0);

                    ui.label(
                        RichText::new(bi(
                            "🔒 Darf sich dein Begleiter Gespräche und Spiele merken?",
                            "🔒 May your companion remember chats and play?",
                        ))
                        .strong()
                        .color(COL_TEXT()),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(bi(
                            "Deine Daten bleiben lokal unter %APPDATA%\\Mochi. Chat und Erinnerungen sind in mochi.db für beide Spielmodi verfügbar. Der Sandkasten nutzt zusätzlich mochi.sandbox.db für seinen Spielstand. Freigaben kannst du jederzeit in den Einstellungen ändern.",
                            "Your data stays on this PC in %APPDATA%\\Mochi. Chat and memories in mochi.db are shared across modes. Sandbox also uses mochi.sandbox.db for its game save. You can change permissions in Settings at any time.",
                        ))
                        .color(COL_MUTED())
                        .size(11.5),
                    );
                    ui.add_space(4.0);
                    ui.radio_value(
                        &mut st.consent_local_memory,
                        true,
                        bi(
                            "✅ Ja, Chats & Kontext lokal auf meinem PC speichern",
                            "✅ Yes, save chats & context locally on my PC",
                        ),
                    );
                    ui.radio_value(
                        &mut st.consent_local_memory,
                        false,
                        bi(
                            "🔒 Nein, nichts dauerhaft speichern",
                            "🔒 No, do not permanently store anything",
                        ),
                    );
                    if st.consent_local_memory {
                        ui.label(
                            RichText::new(bi(
                                "✨ Deine Katze merkt sich Gespräche & Fakten über Neustarts hinweg.",
                                "✨ Your companion will remember chats & facts across restarts.",
                            ))
                            .color(COL_OK())
                            .size(11.5),
                        );
                    }
                }
                4 => {
                    ui.label(bi(
                        "Was soll auf deinem Desktop aktiv sein?",
                        "What should be active on your desktop?",
                    ));
                    ui.add_space(4.0);
                    ui.radio_value(
                        &mut st.world_mode,
                        "cat_and_world".to_string(),
                        bi("🐱 + ❄ Katze + Saison-Welt", "🐱 + ❄ Cat + Season World"),
                    );
                    ui.radio_value(
                        &mut st.world_mode,
                        "world_only".to_string(),
                        bi("❄ Nur Saison-Welt", "❄ Season World Only"),
                    );
                    ui.radio_value(
                        &mut st.world_mode,
                        "cat_only".to_string(),
                        bi("🐱 Nur Katze", "🐱 Cat Only"),
                    );
                    ui.add_space(8.0);
                    ui.label(bi("Thema:", "Theme:"));
                    ui.horizontal_wrapped(|ui| {
                        for &(id, de, en) in &[
                            ("auto", "Automatisch", "Automatic"),
                            ("winter", "Winter", "Winter"),
                            ("spring", "Frühling", "Spring"),
                            ("summer", "Sommer", "Summer"),
                            ("autumn", "Herbst", "Autumn"),
                            ("halloween", "Halloween", "Halloween"),
                            ("new_year", "Silvester", "New Year"),
                            ("starry_night", "Sternennacht", "Starry Night"),
                        ] {
                            ui.selectable_value(&mut st.season_theme, id.to_string(), bi(de, en));
                        }
                    });
                }
                5 => {
                    ui.label(bi(
                        "• Linksklick auf mich: Chat-Eingabe öffnen",
                        "• Left-click me: Open chat input",
                    ));
                    ui.label(bi(
                        "• Doppelklick: Großes Chatfenster mit lokaler KI 💬",
                        "• Double-click: Big chat window with local AI 💬",
                    ));
                    ui.label(bi(
                        "• Ziehen & Werfen: Physikalisch abprallen lassen!",
                        "• Drag & toss: Physics bouncing around the screen!",
                    ));
                    ui.label(bi(
                        "• Strg + Mausrad: Größe stufenlos ändern",
                        "• Ctrl + Scroll wheel: Smoothly resize me",
                    ));
                    ui.label(bi(
                        "• Rechtsklick / Tray-Icon: Füttern, Wollknäuel, Laser, Fotobox, Saison-Welt",
                        "• Right-click / Tray icon: Feed, Yarn, Laser, Photo Booth, Season World",
                    ));
                    ui.label(bi(
                        "• Winter: Auf Schnee drücken, Maus gedrückt halten und über verschneite Kanten ziehen = Schneeball rollen. Volle Bälle aufeinander loslassen: 3 Stück = Schneemann!",
                        "• Winter: Press on snow, hold and drag along snowy edges to roll a snowball. Let full balls go on top of each other: 3 make a snowman!",
                    ));
                }
                _ => {
                    let msg = if is_en() {
                        format!(
                            "🎉 All set, {}! {} can't wait to hang out on your desktop.",
                            st.user_name, st.pet_name
                        )
                    } else {
                        format!(
                            "🎉 Perfekt, {}! {} freut sich riesig auf euren gemeinsamen Desktop.",
                            st.user_name, st.pet_name
                        )
                    };
                    ui.label(RichText::new(msg).size(14.5).color(COL_TEXT()));
                    ui.add_space(10.0);
                    ui.label(RichText::new(bi("Wie möchtest du spielen?", "How would you like to play?")).strong().color(COL_TEXT()));
                    for (id, de, en, hint_de, hint_en) in crate::game::goals::MODES {
                        ui.radio_value(&mut st.game_mode, id.to_string(), bi(de, en));
                        ui.label(RichText::new(bi(hint_de, hint_en)).color(COL_MUTED()).size(11.5));
                    }
                    ui.label(RichText::new(bi("Später jederzeit unter Kylies Welt ▸ Ziele änderbar.", "You can change it anytime in Kylie’s world ▸ Goals.")).color(COL_MUTED()).size(11.5));
                    ui.add_space(10.0);
                    ui.checkbox(
                        &mut st.autostart,
                        bi("🚀 Beim Windows-Start automatisch öffnen", "🚀 Start automatically with Windows"),
                    );
                }
            });
        });

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if st.step > 0 && ui.button(bi("← Zurück", "← Back")).clicked() {
            st.step -= 1;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if st.step >= 6 {
                if accent_button(ui, bi("🚀 Los geht's!", "🚀 Let's go!")).clicked() {
                    cfg.set_str("language", &st.lang);
                    i18n::set_language(&st.lang);
                    if !st.pet_name.trim().is_empty() {
                        cfg.set_str("pet.name", st.pet_name.trim());
                    }
                    if !st.user_name.trim().is_empty() {
                        cfg.set_str("pet.user_name", st.user_name.trim());
                    }
                    cfg.set_str("pet.character", &st.char_id);
                    cfg.set_str("season_world.mode", &st.world_mode);
                    cfg.set_str("season_world.theme", &st.season_theme);
                    // Programs, screen and routine stay off: they are opted into separately in Settings.
                    cfg.set_bool("learning.chat", st.consent_local_memory);
                    cfg.set_bool("learning.play", st.consent_local_memory);
                    cfg.set_bool("first_run_done", true);
                    cfg.set_bool("autostart", st.autostart);
                    actions.push(DialogAction::SwitchMode(st.game_mode.clone()));
                    crate::dialogs::settings::set_windows_autostart(st.autostart);
                    cfg.save();
                    actions.push(DialogAction::OnboardingFinished { benchmark: std::mem::take(&mut st.benchmark) });
                    actions.push(DialogAction::ConfigChanged);
                    actions.push(DialogAction::SeasonChanged);
                    *close_now = true;
                }
            } else if accent_button(ui, bi("Weiter →", "Next →")).clicked() {
                st.step += 1;
            }
        });
    });
}
