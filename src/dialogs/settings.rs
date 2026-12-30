use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, ProgressBar, RichText};

use crate::config::Config;
use crate::dialogs::{COL_ACCENT_TEXT, 
    accent_button, bi, is_en, section_card, DialogAction, COL_ACCENT, COL_ERR, COL_MUTED, COL_OK,
    COL_TEXT,
};
use crate::i18n;
use crate::llm;
use crate::local_llm::{self, global_qwen_manager, DownloadProgress, Hardware, LocalStatus, Model};
use crate::pet_care::get_care_stats;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Appearance,
    General,
    AiBrain,
    SeasonWorld,
}

#[derive(Clone, Default)]
pub struct DownloadShared {
    pub active: bool,
    pub progress: Option<DownloadProgress>,
    pub last_message: String,
    pub cancel: Option<Arc<AtomicBool>>,
}

#[derive(Clone, Default)]
pub struct AiTestShared {
    pub active: bool,
    pub started_at: Option<Instant>,
    pub result: Option<Result<(String, f64), String>>,
}

pub struct SettingsState {
    pub tab: SettingsTab,
    pub lang: String,
    pub pet_name: String,
    pub user_name: String,
    pub scale: f32,
    pub opacity: f32,
    pub always_on_top: bool,
    pub multi_monitor: bool,
    pub wander: bool,
    pub sound_enabled: bool,
    pub night_mode: bool,
    pub weather_outfits: bool,
    pub music_react: bool,
    pub weather_city: String,
    pub autostart: bool,
    pub bedtime: String,
    pub curious: bool,
    pub freq: String,
    pub gpu_layers: i32,
    pub wipe_confirm: bool,
    pub dl_shared: Arc<Mutex<DownloadShared>>,
    pub ai_test_shared: Arc<Mutex<AiTestShared>>,
    transfer: Transfer,
}

/// The card for taking the save to another PC.
#[derive(Default)]
struct Transfer {
    overwrite: Option<usize>,
    file: String,
    /// The file was checked and waits for the restart.
    ready: bool,
    msg: Option<(bool, String)>,
    picked: Option<std::sync::mpsc::Receiver<std::path::PathBuf>>,
}

impl SettingsState {
    pub fn from_cfg(cfg: &Config) -> Self {
        let city = {
            let c = cfg.get_str("daily.weather_city", "");
            if c.is_empty() {
                cfg.get_str("profile.city", "")
            } else {
                c
            }
        };
        Self {
            tab: SettingsTab::General,
            lang: cfg.get_str("language", "de"),
            pet_name: cfg.get_str("pet.name", "Kylie"),
            user_name: cfg.get_str("pet.user_name", "Boss"),
            scale: cfg.get_f64("pet.scale", 1.0) as f32,
            opacity: cfg.get_f64("pet.opacity", 1.0) as f32,
            always_on_top: cfg.get_bool("pet.always_on_top", true),
            multi_monitor: cfg.get_bool("pet.multi_monitor", false),
            wander: cfg.get_bool("pet.wander", true),
            sound_enabled: cfg.get_bool("pet.sound_enabled", true),
            night_mode: cfg.get_bool("night_mode", true),
            weather_outfits: cfg.get_bool("fun.weather_outfits", true),
            music_react: cfg.get_bool("fun.music_react", true),
            weather_city: city,
            autostart: cfg.get_bool("autostart", false),
            bedtime: cfg.get_str("daily.bedtime", "23:00"),
            curious: cfg.get_bool("daily.curious", true),
            freq: cfg.get_str("daily.interaction_frequency", "calm"),
            gpu_layers: cfg.get_i64("ai.local_gpu_layers", 99) as i32,
            wipe_confirm: false,
            dl_shared: Arc::new(Mutex::new(DownloadShared::default())),
            ai_test_shared: Arc::new(Mutex::new(AiTestShared::default())),
            transfer: Transfer::default(),
        }
    }

    fn apply_ai_to_cfg(&self, cfg: &Config) {
        cfg.set_i64("ai.local_gpu_layers", self.gpu_layers as i64);
    }

    fn apply_to_cfg(&self, cfg: &Config) {
        cfg.set_str("language", &self.lang);
        i18n::set_language(&self.lang);
        if !self.pet_name.trim().is_empty() {
            cfg.set_str("pet.name", self.pet_name.trim());
        }
        if !self.user_name.trim().is_empty() {
            cfg.set_str("pet.user_name", self.user_name.trim());
        }
        cfg.set_f64("pet.scale", self.scale as f64);
        cfg.set_f64("pet.opacity", self.opacity as f64);
        cfg.set_bool("pet.always_on_top", self.always_on_top);
        cfg.set_bool("pet.multi_monitor", self.multi_monitor);
        cfg.set_bool("pet.wander", self.wander);
        cfg.set_bool("pet.sound_enabled", self.sound_enabled);
        cfg.set_bool("night_mode", self.night_mode);
        cfg.set_bool("fun.weather_outfits", self.weather_outfits);
        cfg.set_bool("fun.music_react", self.music_react);
        cfg.set_str("daily.weather_city", self.weather_city.trim());
        cfg.set_bool("autostart", self.autostart);
        cfg.set_str("daily.bedtime", self.bedtime.trim());
        cfg.set_bool("daily.curious", self.curious);
        cfg.set_str("daily.interaction_frequency", &self.freq);
        self.apply_ai_to_cfg(cfg);
        set_windows_autostart(self.autostart);
        cfg.save();
    }
}

pub fn ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cfg: &Config,
    st: &mut SettingsState,
    seasons_only: bool,
    actions: &mut Vec<DialogAction>,
    close_now: &mut bool,
    store: &crate::memory_store::MemoryStore,
) {
    let compact = ui.available_width() < 560.0 || ui.available_height() < 330.0;
    ui.horizontal_wrapped(|ui| {
        if !compact {
            ui.heading(RichText::new(bi("⚙ Einstellungen", "⚙ Settings")).color(COL_ACCENT()).size(20.0));
            ui.add_space(12.0);
        }
        let mut tabs: Vec<(SettingsTab, &str)> = Vec::new();
        if !seasons_only {
            tabs.push((SettingsTab::General, bi("🐾 Allgemein & Pflege", "🐾 General & Care")));
            tabs.push((SettingsTab::AiBrain, bi("🧠 KI-Gehirn", "🧠 AI Brain")));
        } else if st.tab != SettingsTab::Appearance {
            st.tab = SettingsTab::SeasonWorld;
        }
        tabs.push((SettingsTab::SeasonWorld, bi("❄ Saison-Welt", "❄ Season World")));
        tabs.push((SettingsTab::Appearance, bi("🎨 Aussehen", "🎨 Appearance")));
        if compact {
            let title = tabs.iter().find(|(t, _)| *t == st.tab).map(|(_, l)| *l).unwrap_or_default();
            egui::ComboBox::from_id_salt("settings_tabs").selected_text(title).width(ui.available_width().min(206.0)).show_ui(ui, |ui| {
                for (tab, label) in tabs {
                    ui.selectable_value(&mut st.tab, tab, label);
                }
            });
        } else {
            for (tab, label) in tabs {
                if crate::dialogs::tab_pill(ui, st.tab == tab, label) {
                    st.tab = tab;
                }
            }
        }
    });
    if !compact {
        ui.add_space(8.0);
    }

    let stacked = ui.available_width() < 235.0 || ui.available_width() < 400.0 && ui.available_height() >= 190.0;
    let scroll = if st.tab == SettingsTab::AiBrain { egui::ScrollArea::vertical() } else { egui::ScrollArea::both() };
    scroll
        .id_salt(("settings_body_scroll", st.tab as u8))
        .min_scrolled_height(32.0)
        .max_height((ui.available_height() - if stacked { 98.0 } else { 58.0 }).max(32.0))
        .show(ui, |ui| match st.tab {
            SettingsTab::Appearance => appearance_tab(ui, cfg, st),
            SettingsTab::General => general_tab(ui, cfg, st, actions, store),
            SettingsTab::AiBrain => ai_tab(ui, ctx, cfg, st),
            SettingsTab::SeasonWorld => {
                crate::dialogs::season_hub::ui(ui, cfg, seasons_only, actions, store, None);
            }
        });

    ui.separator();
    let layout = if stacked { egui::Layout::top_down(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Center) };
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 0.0), layout, |ui| {
        if accent_button(
            ui,
            if compact { bi("💾 Speichern", "💾 Save") } else { bi("💾 Übernehmen & Speichern", "💾 Apply & Save") },
        )
        .clicked()
        {
            st.apply_to_cfg(cfg);
            actions.push(DialogAction::ConfigChanged);
            actions.push(DialogAction::SeasonChanged);
        }
        if ui.button(bi("Schließen", "Close")).clicked() {
            st.apply_to_cfg(cfg);
            actions.push(DialogAction::ConfigChanged);
            *close_now = true;
        }
    });
}

fn transfer_card(ui: &mut egui::Ui, cfg: &Config, t: &mut Transfer, actions: &mut Vec<DialogAction>, store: &crate::memory_store::MemoryStore) {
    use crate::transfer;
    let picked = t.picked.as_ref().and_then(|rx| rx.try_recv().ok())
        .or_else(|| ui.input(|i| i.raw.dropped_files.iter().find_map(|f| f.path.clone())).filter(|p| p.extension().is_some_and(|e| e == transfer::EXT)));
    if let Some(p) = picked {
        (t.file, t.ready, t.msg, t.picked) = (p.display().to_string(), false, None, None);
    }
    section_card(ui, |ui| {
        ui.label(RichText::new(bi("📦 Auf einen anderen PC umziehen", "📦 Move to another PC")).strong().color(COL_TEXT()));
        ui.label(RichText::new(bi(
            "Enthalten sind Tiere, Haus, Geschichten, Spieloptionen und Mods. Sie enthält auch eure Chats, Notizen und was Kylie über dich weiß – gib sie nur dir selbst. Fotos, Python-Projekte, KI-Modelle, Freigaben und der Kalender-Link bleiben hier.",
            "Includes pets, home, stories, game settings and mods. It also holds your chats, notes and what Kylie knows about you – keep it to yourself. Photos, Python projects, AI models, permissions and the calendar link stay here.",
        )).color(COL_MUTED()).size(12.5));
        ui.add_space(4.0);
        if !t.ready {ui.collapsing(bi("Lokale Spielstände und Sicherungen","Local saves and backups"),|ui|{
            ui.label(bi("Diese Kopien enthalten auch persönliche Daten. Wähle eine Datei aus und prüfe sie unten zum Wiederherstellen.",
                "Copies include personal data. Select a file and check it below to restore it."));
            let mut daily=cfg.get_bool("save_slots.daily",false);
            if ui.checkbox(&mut daily,bi("Beim ersten Start pro Tag sichern (3 Kopien)","Save at first launch each day (3 copies)")).changed(){
                cfg.set_bool("save_slots.daily",daily);
                cfg.save();
            }
            for i in 1..=3 {
                let path=transfer::slot_dir(store).join(format!("slot-{i}.dcsave"));
                ui.push_id(i,|ui|ui.horizontal_wrapped(|ui|{
                    ui.strong(format!("{} {i}",bi("Platz","Slot")));
                    let exists=path.is_file();
                    if exists && ui.button(bi("Auswählen","Select")).clicked(){
                        t.file=path.display().to_string();
                        t.overwrite=None;
                    }
                    let confirm=t.overwrite==Some(i);
                    let label=if confirm{bi("Überschreiben bestätigen","Confirm overwrite")}else{bi("Sichern","Save")};
                    if ui.button(label).clicked(){
                        if exists && !confirm {t.overwrite=Some(i);}
                        else {
                            t.msg=Some(match transfer::save_slot(cfg,store,i) {
                                Ok(_) => (true,bi("Spielstand gesichert.","Game saved.").to_owned()),
                                Err(e) => (false,e)
                            });
                            t.overwrite=None;
                        }
                    }
                    if confirm && ui.button(bi("Abbrechen","Cancel")).clicked(){t.overwrite=None;}
                }));
            }
            for path in transfer::daily_files(store) {
                if ui.button(path.file_name().unwrap().to_string_lossy()).clicked(){t.file=path.display().to_string();}
            }
        });}
        if ui.button(bi("📤 Spielstand sichern", "📤 Save to a file")).clicked() {
            t.msg = Some(match transfer::export(cfg, store, &transfer::default_folder()) {
                Ok(p) => (true, format!("{} {}", bi("Gesichert:", "Saved:"), p.display())),
                Err(e) => (false, format!("{} {e}", bi("Nicht gesichert:", "Not saved:"))),
            });
        }
        ui.add_space(6.0);
        ui.label(RichText::new(bi("Nur meine Spielwelt", "My game world only")).strong());
        ui.label(bi("Kommt mit · Tiere samt Namen, Zimmer, Guthaben, Inventar und Teile des Spiel- und Storyfortschritts. Nicht anonym.", "Included · pets and their names, rooms, balances, inventory and partial game and story progress. Not anonymous."));
        ui.label(bi("Bleibt hier · Benutzername, Chats, Notizen, Kalender, Lernkarten, KI-Erinnerungen, eigene Briefe, Tagebuch, Kontoauszüge, Mods und die meisten Einstellungen. Beim Import wird der Zielspielstand ersetzt, nicht zusammengeführt.", "Excluded · user name, chats, notes, calendar, study cards, AI memories, personal letters, journal, statements, mods and most settings. Import replaces the destination save without merging."));
        if ui.button(bi("📤 Nur meine Spielwelt sichern", "📤 Save my game world only")).clicked() {
            t.msg = Some(match transfer::export_world(cfg, store, &transfer::default_folder()) {
                Ok(p) => (true, format!("{} {}", bi("Gesichert:", "Saved:"), p.display())),
                Err(e) => (false, format!("{} {e}", bi("Nicht gesichert:", "Not saved:"))),
            });
        }
        ui.add_space(6.0);
        ui.label(bi("Spielstand von einem anderen PC (Datei hierher ziehen oder Pfad eingeben):", "Save from another PC (drop the file here or type its path):"));
        ui.horizontal_wrapped(|ui| {
            let w = (ui.available_width() - 150.0).clamp(120.0, 420.0);
            if ui.add(egui::TextEdit::singleline(&mut t.file).hint_text("DesktopCat-….dcsave").desired_width(w)).changed() {
                (t.ready, t.msg) = (false, None);
            }
            #[cfg(target_os = "windows")]
            if ui.button(bi("Durchsuchen …", "Browse …")).clicked() {
                let (tx, rx) = std::sync::mpsc::channel();
                t.picked = Some(rx);
                transfer::pick_file(tx);
            }
        });
        if t.picked.is_some() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
        }
        if t.ready {
            ui.label(bi(
                "Der Spielstand ist in Ordnung. Beim Neustart ersetzt er deinen jetzigen; der alte bleibt im Ordner „backups“.",
                "This save is fine. On restart it replaces your current one; the old one is kept in the “backups” folder.",
            ));
            ui.horizontal_wrapped(|ui| {
                if accent_button(ui, bi("🔄 Jetzt neu starten", "🔄 Restart now")).clicked() {
                    actions.push(DialogAction::Restart);
                }
                if ui.button(bi("Doch nicht", "Never mind")).clicked() {
                    transfer::discard(&crate::paths::data_dir());
                    t.ready = false;
                }
            });
        } else if ui.add_enabled(!t.file.trim().is_empty(), egui::Button::new(bi("📥 Prüfen und bereitlegen", "📥 Check and prepare"))).clicked() {
            // Explorer's "copy as path" adds quotes.
            let file = t.file.trim().trim_matches('"').to_string();
            match transfer::stage(cfg, std::path::Path::new(&file), &crate::paths::data_dir()) {
                Ok(()) => (t.ready, t.msg) = (true, None),
                Err(e) => t.msg = Some((false, e)),
            }
        }
        if let Some((ok, msg)) = &t.msg {
            ui.label(RichText::new(format!("{} {msg}", if *ok { "✔" } else { "⚠" })).color(if *ok { COL_OK() } else { COL_ERR() }));
        }
    });
}

fn mods_card(ui: &mut egui::Ui, actions: &mut Vec<DialogAction>) {
    use crate::mods;
    section_card(ui, |ui| {
        ui.label(RichText::new(bi("🧩 Mods", "🧩 Mods")).strong().color(COL_TEXT()));
        ui.label(RichText::new(bi(
            "Möbel, Tiere und Geschichten von anderen: Ordner in den Mod-Ordner legen, neu starten. Mods sind reine Daten – Bilder und Text, nie ein Programm. Entfernst du eine, bleibt dein Spielstand heil.",
            "Furniture, animals and stories from others: put the folder into the mods folder and restart. Mods are pure data – pictures and text, never a program. Taking one out leaves your save intact.",
        )).color(COL_MUTED()).size(12.5));
        let l = mods::all();
        let en = is_en();
        for m in &l.mods {
            let mut has = vec![];
            for (n, one, many) in [(m.items.len(), bi("Möbelstück", "piece of furniture"), bi("Möbelstücke", "pieces of furniture")), (m.animals.len(), bi("Tier", "animal"), bi("Tiere", "animals")), (m.scenes.len(), bi("Kapitel", "chapter"), bi("Kapitel", "chapters"))] {
                if n > 0 {
                    has.push(format!("{n} {}", if n == 1 { one } else { many }));
                }
            }
            ui.label(RichText::new(format!("✔ {} – {}", m.name.get(en), has.join(", "))).color(COL_TEXT())).on_hover_text(m.about.get(en));
        }
        for (name, why) in &l.rejected {
            ui.label(RichText::new(format!("⚠ {name}: {why}")).color(COL_ERR()));
        }
        ui.horizontal_wrapped(|ui| {
            let dir = mods::folder();
            if ui.button(bi("📂 Mod-Ordner öffnen", "📂 Open mods folder")).clicked() && std::fs::create_dir_all(&dir).is_ok() {
                crate::gfx::layered_window::open_path_or_url(&dir.to_string_lossy());
            }
            if ui.button(bi("✨ Beispiel & Anleitung anlegen", "✨ Add example & guide")).clicked() {
                if let Err(e) = mods::write_example(&dir) {
                    crate::app::log_line(&format!("example mod: {e}"));
                }
            }
            if ui.button(bi("🔄 Neu starten und laden", "🔄 Restart and load")).clicked() {
                actions.push(DialogAction::Restart);
            }
        });
    });
}

fn general_tab(
    ui: &mut egui::Ui,
    cfg: &Config,
    st: &mut SettingsState,
    actions: &mut Vec<DialogAction>,
    store: &crate::memory_store::MemoryStore,
) {
    let care = get_care_stats(cfg);
    section_card(ui, |ui| {
        ui.label(
            RichText::new(bi("Identität & Darstellung", "Identity & Appearance"))
                .strong()
                .color(COL_TEXT()),
        );
        ui.add_space(4.0);
        let columns = if ui.available_width() < 440.0 { 1 } else { 2 };
        let label = |ui: &mut egui::Ui, caption: &str| {
            ui.label(caption);
            if columns == 1 {
                ui.end_row();
            }
        };
        ui.spacing_mut().text_edit_width = ui.spacing().text_edit_width.min(ui.available_width() - 12.0);
        egui::Grid::new(("gen_grid", columns))
            .num_columns(columns)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                label(ui, bi("Haustier-Name:", "Pet Name:"));
                ui.text_edit_singleline(&mut st.pet_name);
                ui.end_row();
                label(ui, bi("Dein Name:", "Your Name:"));
                ui.text_edit_singleline(&mut st.user_name);
                ui.end_row();
                label(ui, bi("Größe:", "Scale:"));
                ui.add(egui::Slider::new(&mut st.scale, 0.5..=3.0).step_by(0.05));
                ui.end_row();
                label(ui, bi("Deckkraft:", "Opacity:"));
                ui.add(egui::Slider::new(&mut st.opacity, 0.3..=1.0).step_by(0.05));
                ui.end_row();
                label(ui, bi("Schlafenszeit (HH:MM):", "Bedtime (HH:MM):"));
                ui.text_edit_singleline(&mut st.bedtime);
                ui.end_row();
                label(ui, bi("Wetter-Stadt (optional):", "Weather City (optional):"));
                ui.text_edit_singleline(&mut st.weather_city);
                ui.end_row();
            });
    });

    section_card(ui, |ui| {
        ui.label(
            RichText::new(bi("Verhalten & System", "Behavior & System"))
                .strong()
                .color(COL_TEXT()),
        );
        ui.checkbox(
            &mut st.always_on_top,
            bi("Immer im Vordergrund", "Always on top"),
        );
        ui.checkbox(
            &mut st.multi_monitor,
            bi("Über mehrere Monitore wandern", "Wander across multiple monitors"),
        );
        ui.checkbox(
            &mut st.wander,
            bi("Selbstständig umherwandern", "Wander autonomously"),
        );
        ui.checkbox(
            &mut st.sound_enabled,
            bi("Synthetisierte Sounds aktivieren", "Enable synthesized sounds"),
        );
        ui.checkbox(
            &mut st.night_mode,
            bi("Nachtmodus (abends müder)", "Night mode (sleepier at night)"),
        );
        ui.checkbox(
            &mut st.weather_outfits,
            bi(
                "🌦 Wetter- & Saison-Outfits automatisch anziehen",
                "🌦 Auto weather & seasonal outfits",
            ),
        );
        ui.checkbox(
            &mut st.music_react,
            bi(
                "🎵 Auf Musik reagieren (Kopfhörer & gelegentliches Mitwippen)",
                "🎵 React to music (headphones & occasional bobbing)",
            ),
        );
        let mut falling_particles = cfg.get_bool("season_world.particles", true);
        if ui
            .checkbox(
                &mut falling_particles,
                bi(
                    "❄ Fallende Animationen (Schnee / Laub / Blüten / Funken)",
                    "❄ Falling Animations (Snow / Leaves / Petals / Sparks)",
                ),
            )
            .changed()
        {
            cfg.set_bool("season_world.particles", falling_particles);
            cfg.save();
            actions.push(DialogAction::SeasonChanged);
        }
        ui.checkbox(
            &mut st.curious,
            bi(
                "Neugierige Fragen & Erinnerungen stellen",
                "Ask curious questions & memories",
            ),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label(bi("Interaktions-Häufigkeit:", "Interaction frequency:"));
            ui.selectable_value(&mut st.freq, "calm".to_string(), bi("Ruhig", "Calm"));
            ui.selectable_value(&mut st.freq, "normal".to_string(), "Normal");
            ui.selectable_value(&mut st.freq, "often".to_string(), bi("Oft", "Often"));
        });
        ui.checkbox(
            &mut st.autostart,
            bi("Mit Windows automatisch starten", "Start automatically with Windows"),
        );
    });

    section_card(ui, |ui| {
        ui.label(RichText::new(bi("⌨ Globale Tastenkürzel", "⌨ Global Hotkeys")).strong().color(COL_TEXT()));
        egui::Grid::new("hotkeys_grid").num_columns(2).spacing([14.0, 4.0]).show(ui, |ui| {
            for (keys, de, en) in [
                ("Strg+Alt+D", "Kylies Menü öffnen (Pfeile, Enter, Esc)", "Open Kylie’s menu (arrows, Enter, Esc)"),
                ("Strg+Alt+N", "Zum nächsten Ding auf dem Desktop (Pfeile schieben, Enter benutzt)", "To the next thing on the desktop (arrows move, Enter uses)"),
                ("Strg+P", "In Kylies Frage: 1 Stunde Pause", "In Kylie’s question: pause for 1 hour"),
                ("Strg+Alt+C / K", "Chat öffnen", "Open chat"),
                ("Strg+Alt+G", "Durchklick-Modus (Ghost)", "Click-through mode (Ghost)"),
                ("Strg+Alt+S", "Saison-Effekte an/aus", "Toggle season effects"),
                ("Strg+Alt+P", "Polaroid aufnehmen", "Take a Polaroid"),
                ("Strg+Alt+V", "👁 Schau mal! (lokales Vision)", "👁 Take a look! (local Vision)"),
            ] {
                ui.label(RichText::new(if is_en() { keys.replace("Strg", "Ctrl") } else { keys.into() }).strong().color(COL_ACCENT_TEXT()));
                ui.label(RichText::new(bi(de, en)).color(COL_MUTED()));
                ui.end_row();
            }
        });
    });

    section_card(ui, |ui| {
        ui.label(RichText::new(bi("🔒 Was darf Kylie lernen?", "🔒 What may Kylie learn?")).strong().color(COL_TEXT()));
        ui.label(
            RichText::new(bi(
                "Alles bleibt lokal auf deinem PC. Jede Quelle wird einzeln freigegeben – standardmäßig ist alles aus.",
                "Everything stays on your PC. Each source is allowed separately – everything is off by default.",
            ))
            .color(COL_MUTED())
            .size(12.0),
        );
        ui.add_space(4.0);
        if crate::dialogs::learning_toggles(ui, cfg, store) {
            actions.push(DialogAction::ConfigChanged);
        }
    });

    transfer_card(ui, cfg, &mut st.transfer, actions, store);
    // The other systems have neither rooms, shelter nor the post, where mods show up.
    if cfg!(target_os = "windows") {
        mods_card(ui, actions);
    }

    section_card(ui, |ui| {
        ui.label(
            RichText::new(bi("Tamagotchi-Status & Pflege", "Tamagotchi Status & Care"))
                .strong()
                .color(COL_TEXT()),
        );
        ui.label(format!(
            "🍲 {}: {}%   •   🧶 {}: {}%",
            bi("Hunger", "Hunger"),
            care.hunger,
            bi("Freude", "Happiness"),
            care.happiness
        ));
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button(bi("🐟 Füttern", "🐟 Feed")).clicked() {
                actions.push(DialogAction::FeedPet);
            }
            if ui.button(bi("🧶 Spielen", "🧶 Play")).clicked() {
                actions.push(DialogAction::PlayWithPet);
            }
            if !st.wipe_confirm {
                if ui
                    .button(bi(
                        "🗑 Alle Erinnerungen löschen...",
                        "🗑 Wipe all memories...",
                    ))
                    .clicked()
                {
                    st.wipe_confirm = true;
                }
            } else {
                if ui
                    .button(bi("⚠ Wirklich alles löschen?", "⚠ Really delete everything?"))
                    .clicked()
                {
                    st.wipe_confirm = false;
                    actions.push(DialogAction::WipeAllMemory);
                }
                if ui.button(bi("Abbrechen", "Cancel")).clicked() {
                    st.wipe_confirm = false;
                }
            }
        });
    });
}

/// "Aussehen": theme, accent, motion, UI scale and language. Everything applies live
/// (written straight to cfg; the dialog shell re-styles on the next frame).
fn appearance_tab(ui: &mut egui::Ui, cfg: &Config, st: &mut SettingsState) {
    #[cfg(target_os="windows")]
    section_card(ui,|ui|{
        let mut pad=cfg.get_bool("controller.enabled",false);
        if ui.checkbox(&mut pad,bi("Controller für Menüs (XInput)","Menu controller (XInput)")).changed(){
            cfg.set_bool("controller.enabled",pad);
            cfg.save();
        }
        if pad {ui.label(bi("Steuerkreuz hoch/runter · Auswahl   ◀ ▶ · Werte   A · OK   B · zurück   LB/RB · Register",
            "D-pad up/down · focus   ◀ ▶ · adjust   A · accept   B · back   LB/RB · tabs"));}
    });
    use crate::theme::{self, Palette};
    let set = |key: &str, v: &str| {
        cfg.set_str(key, v);
        cfg.save();
    };
    let accent_pref = cfg.get_str("ui.accent", "Rose");
    let accent_now = theme::palette().accent;

    section_card(ui, |ui| {
        ui.label(RichText::new(bi("Farbschema", "Colour scheme")).strong().color(COL_TEXT()));
        ui.label(RichText::new(bi("„System“ folgt dem hellen/dunklen Modus von Windows.", "“System” follows Windows’ light/dark mode.")).color(COL_MUTED()).size(12.5));
        ui.add_space(6.0);
        let cur = cfg.get_str("ui.theme", "system");
        ui.horizontal_wrapped(|ui| {
            let light = Palette::resolve(false, accent_now);
            let dark = Palette::resolve(true, accent_now);
            for (key, de, en, pals) in [
                ("system", "System", "System", vec![light, dark]),
                ("light", "Hell", "Light", vec![light]),
                ("dark", "Dunkel", "Dark", vec![dark]),
            ] {
                if theme_swatch(ui, cur == key, bi(de, en), &pals) {
                    set("ui.theme", key);
                }
            }
        });
    });

    section_card(ui, |ui| {
        ui.label(RichText::new(bi("Akzentfarbe", "Accent colour")).strong().color(COL_TEXT()));
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            let win = theme::windows_accent().unwrap_or(theme::ACCENT);
            if accent_chip(ui, accent_pref == "windows", win, bi("Windows-Akzent", "Windows accent")) {
                set("ui.accent", "windows");
            }
            for (de, en, c) in theme::PRESETS {
                if accent_chip(ui, accent_pref.eq_ignore_ascii_case(de), *c, bi(de, en)) {
                    set("ui.accent", de);
                }
            }
            ui.add_space(6.0);
            let custom = accent_pref.starts_with('#');
            let mut rgb = theme::parse_accent(&accent_pref).map(|c| [c.0, c.1, c.2]).unwrap_or([accent_now.0, accent_now.1, accent_now.2]);
            ui.label(RichText::new(bi("Eigene:", "Custom:")).color(if custom { COL_ACCENT() } else { COL_MUTED() }));
            // Live preview while dragging; write config.json once when the picker closes.
            let dirty_id = egui::Id::new("accent_picker_dirty");
            if egui::color_picker::color_edit_button_srgb(ui, &mut rgb).changed() {
                cfg.set_str("ui.accent", &theme::to_hex((rgb[0], rgb[1], rgb[2])));
                ui.data_mut(|d| d.insert_temp(dirty_id, true));
            }
            if ui.data(|d| d.get_temp::<bool>(dirty_id)).unwrap_or(false) && !ui.memory(|m| m.any_popup_open()) {
                ui.data_mut(|d| d.remove::<bool>(dirty_id));
                let v = cfg.get_str("ui.accent", "");
                set("ui.accent", &v);
            }
        });
        ui.label(
            RichText::new(bi(
                "Zu dunkle oder zu helle Farben werden sanft angepasst, damit alles lesbar bleibt.",
                "Very dark or very light colours are gently adjusted so everything stays readable.",
            ))
            .color(COL_MUTED())
            .size(12.5),
        );
    });

    if cfg!(target_os = "windows") {
        section_card(ui, |ui| {
            use crate::power::{self, Level};
            ui.label(RichText::new(bi("🔋 Sparen & Ruhe", "🔋 Saving power & resting")).strong().color(COL_TEXT()));
            ui.label(RichText::new(bi(
                "Der Sparmodus zeichnet seltener und lässt weniger Flocken fallen; Kylie läuft genauso schnell. Automatisch schaltet er bei Akkubetrieb, auf schwachen PCs und während eines Spiels ein. Füllt ein Spiel alle Bildschirme, ruht der Desktop ganz.",
                "Eco mode draws less often and lets fewer flakes fall; Kylie walks just as fast. Automatic turns it on when running on battery, on weak PCs and during a game. While a game fills every screen, the desktop rests completely.",
            )).color(COL_MUTED()).size(12.5));
            let cur = cfg.get_str("power.mode", "auto");
            ui.horizontal_wrapped(|ui| {
                for (key, de, en) in [("auto", "Automatisch", "Automatic"), ("on", "Immer sparen", "Always save"), ("off", "Volle Bewegung", "Full motion")] {
                    if ui.selectable_label(cur == key, bi(de, en)).clicked() {
                        set("power.mode", key);
                    }
                }
            });
            ui.label(match power::level() {
                Level::Full => bi("Gerade: volle Bewegung", "Right now: full motion"),
                Level::Eco => bi("Gerade: Sparmodus", "Right now: eco mode"),
                Level::Rest => bi("Gerade: Ruhe", "Right now: resting"),
            });
        });
    }

    section_card(ui, |ui| {
        ui.label(RichText::new(bi("Bewegung, Größe & Sprache", "Motion, size & language")).strong().color(COL_TEXT()));
        ui.add_space(4.0);
        let mut reduced = cfg.get_bool("ui.reduced_motion", false);
        if ui
            .checkbox(&mut reduced, bi("Bewegung reduzieren (keine Animationen)", "Reduce motion (no animations)"))
            .changed()
        {
            cfg.set_bool("ui.reduced_motion", reduced);
            cfg.save();
        }
        let mut cb = cfg.get_bool("ui.colorblind", false);
        if ui.checkbox(&mut cb, bi("Farben für Farbenblinde (Blau, Gelb und Weinrot statt Grün, Orange und Rot)", "Colours for colour blindness (blue, yellow and wine red instead of green, orange and red)")).changed() {
            cfg.set_bool("ui.colorblind", cb);
            cfg.save();
        }
        if !reduced && theme::reduced_motion() {
            ui.label(RichText::new(bi("Windows hat Animationen ausgeschaltet – wir halten uns daran.", "Windows has animations turned off – we follow that.")).color(COL_MUTED()).size(12.5));
        }
        egui::Grid::new("appearance_grid").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
            ui.label(bi("Schriftgröße:", "Text size:"));
            // Applied on release: rescaling mid-drag would yank the slider from under the cursor.
            let id = ui.id().with("ui_scale_drag");
            let mut pct: i32 = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| (cfg.get_f64("ui.scale", 1.0) * 100.0).round() as i32);
            let r = ui.add(egui::Slider::new(&mut pct, 90..=200).step_by(5.0).suffix(" %"));
            if r.dragged() {
                ui.data_mut(|d| d.insert_temp(id, pct));
            } else if r.drag_stopped() || r.changed() {
                ui.data_mut(|d| d.remove::<i32>(id));
                cfg.set_f64("ui.scale", pct as f64 / 100.0);
                cfg.save();
            }
            ui.end_row();
            ui.label(bi("Sprache:", "Language:"));
            ui.horizontal(|ui| {
                for (code, name) in [("de", "Deutsch"), ("en", "English")] {
                    if ui.selectable_value(&mut st.lang, code.to_string(), name).clicked() {
                        i18n::set_language(code);
                        set("language", code);
                    }
                }
            });
            ui.end_row();
        });
    });
}

/// Mini window preview of one or two palettes (two = split diagonally for "System").
fn theme_swatch(ui: &mut egui::Ui, selected: bool, label: &str, pals: &[crate::theme::Palette]) -> bool {
    let c = |rgb: crate::theme::Rgb| egui::Color32::from_rgb(rgb.0, rgb.1, rgb.2);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(128.0, 96.0), egui::Sense::click());
    let painter = ui.painter_at(rect.expand(3.0));
    let n = pals.len() as f32;
    for (i, p) in pals.iter().enumerate() {
        let x0 = rect.left() + rect.width() * i as f32 / n;
        let part = egui::Rect::from_min_max(egui::pos2(x0, rect.top()), egui::pos2(x0 + rect.width() / n, rect.bottom()));
        let clip = painter.with_clip_rect(part);
        clip.rect_filled(rect, 12.0, c(p.bg));
        let card = egui::Rect::from_min_size(rect.min + egui::vec2(10.0, 12.0), egui::vec2(108.0, 48.0));
        clip.rect_filled(card, 8.0, c(p.panel));
        clip.rect_filled(egui::Rect::from_min_size(card.min + egui::vec2(10.0, 10.0), egui::vec2(60.0, 6.0)), 3.0, c(p.text));
        clip.rect_filled(egui::Rect::from_min_size(card.min + egui::vec2(10.0, 22.0), egui::vec2(80.0, 5.0)), 3.0, c(p.muted));
        clip.rect_filled(egui::Rect::from_min_size(card.min + egui::vec2(10.0, 33.0), egui::vec2(34.0, 9.0)), 5.0, c(p.accent));
        clip.text(rect.center_bottom() - egui::vec2(0.0, 16.0), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(13.5), c(p.text));
    }
    let t = crate::dialogs::motion(ui.ctx(), resp.id.with("sel"), selected || resp.hovered(), 0.18);
    let ring = if selected { COL_ACCENT() } else { COL_ACCENT().gamma_multiply(0.5) };
    if t > 0.01 {
        painter.rect_stroke(rect.expand(1.0 + t), 13.0, egui::Stroke::new(1.0 + 1.5 * t, ring), egui::StrokeKind::Outside);
    }
    resp.on_hover_text(label).clicked()
}

/// Round colour chip; the selected one gets an accent ring.
fn accent_chip(ui: &mut egui::Ui, selected: bool, rgb: crate::theme::Rgb, name: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::click());
    let t = crate::dialogs::motion(ui.ctx(), resp.id.with("hov"), resp.hovered(), 0.14);
    let p = ui.painter();
    p.circle_filled(rect.center(), 11.0 + 1.5 * t, egui::Color32::from_rgb(rgb.0, rgb.1, rgb.2));
    if selected {
        p.circle_stroke(rect.center(), 14.5, egui::Stroke::new(2.0, COL_TEXT()));
    }
    resp.on_hover_text(name).clicked()
}

fn spawn_download(st: &SettingsState, cfg: &Config, mode: DownloadMode, model: Model) {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut g = st.dl_shared.lock().unwrap();
        g.active = true;
        g.progress = None;
        g.last_message.clear();
        g.cancel = Some(Arc::clone(&cancel));
    }
    let cfg_bg = cfg.clone();
    let shared = Arc::clone(&st.dl_shared);
    std::thread::spawn(move || {
        let progress = |prog| shared.lock().unwrap().progress = Some(prog);
        let msg = match mode {
            DownloadMode::Benchmark(allowed) => match local_llm::run_planned_benchmark(&cfg_bg, cancel, progress, &allowed) {
                Ok(m) => format!("✅ {} · {}", bi("Testsieger", "Best result"), m.label()),
                Err(e) => format!("❌ {e}"),
            },
            DownloadMode::Reconcile => match local_llm::reconcile_installed_model(&cfg_bg, cancel, progress) {
                Ok(Some((plan, m))) => match plan {
                    local_llm::ReconcilePlan::Downgrade { from, .. } => format!(
                        "✅ {} {} → {}",
                        bi("Automatisch angepasst", "Auto-adjusted"),
                        from.label(),
                        m.label()
                    ),
                    _ => format!("✅ {} · {}", bi("Optimiert", "Optimized"), m.label()),
                },
                Ok(None) => bi("✅ Bereits optimal für diesen PC", "✅ Already optimal for this PC").into(),
                Err(e) => format!("❌ {e}"),
            },
            DownloadMode::Single => match local_llm::download_model(&cfg_bg, model, cancel, progress) {
                Ok(_) => format!("✅ {} {}", model.label(), bi("bereit", "ready")),
                Err(e) => format!("❌ {e}"),
            },
            DownloadMode::Mmproj => match local_llm::download_mmproj(&cfg_bg, model, cancel, progress) {
                Ok(_) => format!("✅ Vision ({}) {}", model.label(), bi("bereit", "ready")),
                Err(e) => format!("❌ {e}"),
            },
        };
        let mut g = shared.lock().unwrap();
        g.active = false;
        g.last_message = msg;
    });
}

enum DownloadMode {
    Benchmark(local_llm::BenchmarkPlan),
    Reconcile,
    Single,
    Mmproj,
}

fn ai_presets(hw: &Hardware, cfg: &Config) -> [Option<Model>; 3] {
    let fits = Model::ALL.into_iter().filter(|&m| hw.can_load(m));
    let small = fits.clone().min_by(|a, b| a.download_gb().total_cmp(&b.download_gb()));
    let speed = |m| cfg.get_f64(&local_llm::bench_key_for(cfg, m), 0.0);
    let fast = fits.clone().map(|m| (m, speed(m)))
        .filter(|(_, tps)| tps.is_finite() && *tps > 0.0)
        .max_by(|a, b| a.1.total_cmp(&b.1)).map(|(m, _)| m);
    let detailed = fits.rev().find(|&m| !hw.is_too_heavy(m, Some(speed(m))));
    [fast.or(small), detailed.or(small), small]
}

fn ai_preferences(ui: &mut egui::Ui, cfg: &Config, st: &mut SettingsState) -> bool {
    let mut enabled = cfg.get_bool("ai.enabled", true);
    let mut cpu = cfg.get_bool("ai.cpu_only", false) || st.gpu_layers == 0;
    let mut changed = ui.checkbox(&mut enabled, bi("Lokale KI aktivieren", "Enable local AI")).changed();
    if ui.checkbox(&mut cpu, bi("Nur CPU verwenden", "Use CPU only")).changed() {
        cfg.set_bool("ai.cpu_only", cpu);
        if !cpu && st.gpu_layers == 0 {
            st.gpu_layers = 99;
            st.apply_ai_to_cfg(cfg);
        }
        changed = true;
    }
    let hw = Hardware::for_config(cfg);
    let pc = Hardware::detect();
    let ram = match pc.available_ram_gib() {
        Some(free) => format!("{free:.1} GiB RAM {}", bi("frei", "free")),
        None => bi("Freier RAM unbekannt", "Available RAM unknown").to_string(),
    };
    ui.label(RichText::new(ram).strong());
    ui.small(pc.summary());
    if cpu {
        ui.small(bi("Die KI nutzt nur den Arbeitsspeicher. Antworten können länger dauern.",
                    "AI uses system memory only. Replies may take longer."));
    }
    if !enabled {
        ui.label(bi("Spiel und lokale Befehle bleiben verfügbar.", "You can still play and use local commands."));
    } else if hw.budget_pc() {
        ui.label(bi(
            "Wenig Speicher? Das kleinste Modell lässt mehr Platz für andere Programme. Vision benötigt zusätzlichen Speicher.",
            "Low on memory? The smallest model leaves more room for other apps. Vision needs extra memory.",
        ));
    }
    let choice = cfg.get_str("ai.model", "auto");
    let mut next = choice.clone();
    ui.separator();
    ui.strong(bi("Wie möchtest du chatten?", "How would you like to chat?"));
    let labels = [
        bi("Schnelle Antworten", "Fast replies"),
        bi("Ausführliche Gespräche", "Detailed chats"),
        bi("Wenig Speicher", "Low memory"),
    ];
    let presets = ai_presets(&hw, cfg);
    ui.horizontal_wrapped(|ui| {
        for (title, model) in labels.into_iter().zip(presets) {
            if let Some(m) = model {
                if ui.button(title).on_hover_text(format!("{} · {:.2} GiB", m.label(), m.download_gb())).clicked() {
                    next = m.id().into();
                }
            }
        }
        if ui.selectable_label(next == "auto", bi("Automatisch", "Automatic")).clicked() {
            next = "auto".into();
        }
    });
    if presets[0] == presets[2] && presets[0].is_some() {
        ui.small(bi("Für schnelle Antworten empfehlen wir hier das kleinste Modell.",
                    "We recommend the smallest model for fast replies here."));
    }
    ui.collapsing(bi("Alle Modelle und GPU", "All models and GPU"), |ui| {
        ui.small(bi("Modellwahl startet keinen Download. Größen für Q4_K_M.", "Choosing a model does not download it. Sizes are for Q4_K_M."));
        if !cpu {
            ui.horizontal_wrapped(|ui| {
                ui.label(bi("GPU-Schichten (99 = alle)", "GPU layers (99 = all)"));
                if ui.add(egui::DragValue::new(&mut st.gpu_layers).range(1..=99)).changed() {
                    st.apply_ai_to_cfg(cfg);
                    changed = true;
                }
            });
        }
        for m in Model::ALL {
            let tps = cfg.get_f64(&local_llm::bench_key_for(cfg, m), 0.0);
            let mut line = format!("{} · {:.2} GiB", m.label(), m.download_gb());
            if local_llm::is_downloaded(cfg, m) { line += bi(" · installiert", " · installed"); }
            if m.supports_vision() { line += " · Vision"; }
            if tps > 0.0 { line += &format!(" · {tps:.1} tok/s"); }
            if !hw.can_load(m) { line += bi(" · zu groß", " · too large"); }
            ui.selectable_value(&mut next, m.id().to_owned(), line);
        }
    });
    let restart = changed || next != choice;
    if restart {
        cfg.set_bool("ai.enabled", enabled);
        cfg.set_str("ai.model", &next);
        cfg.save();
        st.ai_test_shared.lock().unwrap().result = None;
    }
    restart
}

fn ai_tab(ui: &mut egui::Ui, ctx: &egui::Context, cfg: &Config, st: &mut SettingsState) {
    let mut dl = st.dl_shared.lock().unwrap().clone();
    let bench_busy = local_llm::BENCH_BUSY.load(Ordering::Relaxed);
    if bench_busy {
        // The test may have been started at first launch, outside this dialog.
        dl.active = true;
        dl.progress = local_llm::BENCH_PROGRESS.lock().unwrap().clone();
    }
    let testing = st.ai_test_shared.lock().unwrap().active;
    let busy = dl.active || testing;
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
    section_card(ui, |ui| {
        if ui.add_enabled_ui(!busy, |ui| ai_preferences(ui, cfg, st)).inner {
            global_qwen_manager().stop();
        }
    });

    let hw = Hardware::for_config(cfg);
    let active = local_llm::selected_model(cfg);
    let installed = local_llm::is_downloaded(cfg, active);
    let runtime = local_llm::find_llama_server_exe().is_some();
    let enabled = cfg.get_bool("ai.enabled", true);
    let ready = enabled && installed && runtime;
    let status = global_qwen_manager().status(cfg);
    section_card(ui, |ui| {
        ui.label(RichText::new(format!("{} · {:.2} GiB", active.label(), active.download_gb())).strong().color(COL_TEXT()));
        let badge = match status {
            _ if !enabled => bi("KI ausgeschaltet", "AI switched off"),
            _ if !installed => bi("Modell fehlt", "Model not installed"),
            _ if !runtime => bi("KI-Laufzeit fehlt", "AI runtime missing"),
            LocalStatus::RunningGpu => bi("Läuft auf der Grafikkarte", "Running on the GPU"),
            LocalStatus::RunningCpu => bi("Läuft auf der CPU", "Running on the CPU"),
            LocalStatus::ReadyStopped => bi("Bereit für den nächsten Chat", "Ready for your next chat"),
            LocalStatus::MissingRuntimeOrModel => bi("Installation unvollständig", "Incomplete installation"),
        };
        ui.label(badge);
        if matches!(active, Model::Qwen06 | Model::Qwen17) {
            ui.small(bi("Für kurze Gespräche. Deutsch und knifflige Fragen gelingen nicht immer. Bei Spielrätseln hilft „Rätseltipp“.",
                        "For short chats. It can struggle with German or complex questions. Try “Puzzle hint” for story puzzles."));
        }
        if !hw.can_load(active) {
            ui.colored_label(COL_ERR(), bi("Zu wenig Speicher für dieses Modell. Wähle ein kleineres.", "Not enough memory for this model. Choose a smaller one."));
        }
        if !dl.active && (!installed || !runtime) {
            let button = if installed {
                bi("Laufzeit laden", "Download runtime").to_owned()
            } else {
                format!("{} · {:.2} GiB", bi("Modell laden", "Download model"), active.download_gb())
            };
            ui.small(bi("Die KI-Laufzeit wird bei Bedarf mitgeladen.", "The AI runtime is downloaded as needed."));
            if ui.add_enabled(enabled && !testing && hw.can_load(active), egui::Button::new(button)).clicked() {
                spawn_download(st, cfg, DownloadMode::Single, active);
            }
        }
        let vision = active.supports_vision();
        let projector = vision && local_llm::find_mmproj(active).is_some();
        let hint = if !vision {
            bi("Nur Text. Dieses Modell unterstützt keine Bildanalyse.", "Text only. This model does not support Vision.")
        } else if !ready {
            bi("Vision benötigt eine aktive KI mit Modell und Laufzeit.", "Vision requires an enabled AI, a model and the runtime.")
        } else if !projector {
            bi("Vision ist optional. Das Bildmodul (mmproj) fehlt.", "Vision is optional. The image module (mmproj) is missing.")
        } else {
            bi("Vision bereit. Strg+Alt+V öffnet eine Vorschau vor der Analyse.", "Vision ready. Ctrl+Alt+V opens a preview before analysis.")
        };
        ui.label(hint);
        if !busy && vision && ready && hw.can_load(active) && !projector && ui.button(bi("Bildmodul laden", "Download Vision module")).clicked() {
            spawn_download(st, cfg, DownloadMode::Mmproj, active);
        }
        if dl.active {
            ctx.request_repaint_after(Duration::from_millis(120));
            if let Some(p) = dl.progress {
                ui.label(p.stage);
                if p.total > 0 {
                    let frac = (p.downloaded as f32 / p.total as f32).clamp(0.0, 1.0);
                    ui.label(format!("{:.0} / {:.0} MiB   ·   {:.0} %", p.downloaded as f64 / 1_048_576.0, p.total as f64 / 1_048_576.0, frac * 100.0));
                    ui.add(ProgressBar::new(frac).fill(COL_ACCENT()));
                }
            } else {
                ui.label(bi("Bereite vor…", "Preparing…"));
            }
            if ui.button(bi("Abbrechen", "Cancel")).clicked() {
                if let Some(ref c) = dl.cancel { c.store(true, Ordering::Relaxed); }
                if bench_busy { local_llm::BENCH_CANCEL.store(true, Ordering::Relaxed); }
            }
        } else if !dl.last_message.is_empty() {
            ui.label(&dl.last_message);
        }
    });

    section_card(ui, |ui| {
        ui.strong(bi("Leistungstest", "Performance test"));
        let mut installed_only = cfg.get_bool("ai.bench_installed_only", false);
        if ui.add_enabled(!busy, egui::Checkbox::new(&mut installed_only, bi(
            "Nur installierte Modelle testen", "Test installed models only",
        ))).changed() {
            cfg.set_bool("ai.bench_installed_only", installed_only);
            cfg.save();
        }
        let plan = local_llm::benchmark_plan(cfg);
        let candidates = &plan.candidates;
        let total: f32 = plan.downloads.iter().map(|m| m.download_gb()).sum();
        if installed_only && !runtime {
            ui.label(bi("Für den Offline-Test zuerst die KI-Laufzeit installieren.", "Install the AI runtime first for offline testing."));
        }
        if candidates.is_empty() {
            ui.label(bi("Kein Modell zum Testen verfügbar. Prüfe den freien Speicher und die installierten Modelle.",
                        "No models available to test. Check free memory and installed models."));
        } else {
            ui.label(candidates.iter().map(|m| m.label()).collect::<Vec<_>>().join(" · "));
            if total > 0.0 {
                ui.label(format!("{} ≈ {total:.2} GiB", bi("Modelldownload", "Model download")));
            } else if !plan.needs_runtime && runtime {
                ui.label(bi("Keine Downloads.", "No downloads."));
            }
            if plan.needs_runtime {
                ui.small(bi("Der Test lädt auch die aktuelle KI-Laufzeit. Vorhandene Modelle bleiben erhalten.",
                            "The test also downloads the current AI runtime. Installed models are kept."));
            }
            if cfg.get_str("ai.model", "auto") != "auto" {
                ui.small(bi("Die manuelle Auswahl bleibt aktiv. Automatisch nutzt das Testergebnis.", "Your manual choice stays active. Automatic uses the result."));
            }
            let run = if total > 0.0 || plan.needs_runtime {
                bi("Laden und testen", "Download and test")
            } else { bi("Test starten", "Run test") };
            if ui.add_enabled(!busy && enabled && (!installed_only || runtime), egui::Button::new(run)).clicked() {
                spawn_download(st, cfg, DownloadMode::Benchmark(plan), active);
            }
        }
        ui.collapsing(bi("Modelle verwalten", "Manage models"), |ui| {
            if !hw.budget_pc() && !installed_only && st.gpu_layers > 0
                && !cfg.get_bool("ai.cpu_only", false) && cfg.get_str("ai.model", "auto") == "auto" {
                ui.label(bi("Optimieren kann weitere Modelle laden und frühere Downloads entfernen.", "Optimising can download more models and remove earlier downloads."));
                if ui.add_enabled(!busy && enabled, egui::Button::new(bi("Für diesen PC optimieren", "Optimise for this PC"))).clicked() {
                    cfg.set_str("ai.reconciled_catalog", "");
                    cfg.save();
                    spawn_download(st, cfg, DownloadMode::Reconcile, active);
                }
            }
            let spare: Vec<Model> = Model::ALL.into_iter().filter(|&m| m != active && local_llm::managed_download(cfg, m).is_some()).collect();
            if spare.is_empty() {
                ui.label(bi("Keine weiteren Downloads.", "No other downloads."));
            } else {
                ui.label(spare.iter().map(|m| m.label()).collect::<Vec<_>>().join(" · "));
                if ui.add_enabled(!busy, egui::Button::new(bi("Diese Modelle löschen", "Delete these models"))).clicked() {
                    for m in spare {
                        local_llm::delete_model(cfg, m);
                    }
                }
            }
        });
    });

    section_card(ui, |ui| {
        let test = st.ai_test_shared.lock().unwrap().clone();
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!busy && ready && hw.can_load(active), egui::Button::new(bi("🧪 KI jetzt testen", "🧪 Test AI now"))).clicked() {
                st.apply_ai_to_cfg(cfg);
                cfg.save();
                {
                    let mut g = st.ai_test_shared.lock().unwrap();
                    g.active = true;
                    g.started_at = Some(Instant::now());
                    g.result = None;
                }
                let cfg_bg = cfg.clone();
                let shared = Arc::clone(&st.ai_test_shared);
                let pname = Some(st.pet_name.trim()).filter(|n| !n.is_empty()).unwrap_or("Kylie").to_string();
                let uname = Some(st.user_name.trim()).filter(|n| !n.is_empty()).unwrap_or("Boss").to_string();
                let en = is_en();
                std::thread::spawn(move || {
                    let (sys, prompt) = if en {
                        (format!("You are {pname}, a cute desktop cat. Reply in one very short friendly sentence with a paw emoji."),
                         "Quick test! Say hi in one short sentence.")
                    } else {
                        (format!("Du bist {pname}, eine süße Desktop-Katze. Antworte in einem sehr kurzen, lieben Satz auf Deutsch mit Pfoten-Emoji."),
                         "Kurzer Test! Sag kurz Hallo in einem Satz.")
                    };
                    let t0 = Instant::now();
                    let res = llm::ask_chat(&cfg_bg, &sys, &[], &uname, prompt, 90.0, None);
                    let mut g = shared.lock().unwrap();
                    g.active = false;
                    g.started_at = None;
                    g.result = Some(res.map(|ans| (ans, t0.elapsed().as_secs_f64())));
                });
            }
            if test.active {
                ctx.request_repaint_after(Duration::from_millis(120));
                let secs = test.started_at.map_or(0.0, |t| t.elapsed().as_secs_f64());
                ui.label(RichText::new(format!("⏳ {} ({secs:.1}s)", bi("Denke nach…", "Thinking…"))).color(COL_ACCENT_TEXT()));
            }
            if !busy
                && matches!(status, LocalStatus::RunningGpu | LocalStatus::RunningCpu)
                && ui.button(bi("⏹ Speicher freigeben", "⏹ Free memory")).clicked()
            {
                global_qwen_manager().stop();
            }
        });
        if let (false, Some(res)) = (test.active, &test.result) {
            match res {
                Ok((reply, secs)) => ui.label(RichText::new(format!("✅ {secs:.1}s: {reply}")).color(COL_OK())),
                Err(err) => ui.label(RichText::new(format!("❌ {err}")).color(COL_ERR())),
            };
        }
        ui.add_space(6.0);
        ui.label(RichText::new(bi(
            "Die KI antwortet auf deinem PC und gibt den Speicher bei Inaktivität automatisch frei.",
            "AI replies are generated on your PC. Memory is released automatically when idle.",
        )).color(COL_MUTED()).size(12.0));
        ui.add_space(6.0);
        for (key, de, en) in [
            ("gfx.gpu", "🎮 Saison-Effekte auf der Grafikkarte zeichnen (Neustart nötig)", "🎮 Render season effects on the GPU (restart required)"),
            ("update.beta", "🧪 Beta-Kanal: Vorabversionen früher bekommen", "🧪 Beta channel: get pre-releases early"),
            ("voice.tts", "🔊 Antworten vorlesen (Windows-Stimme)", "🔊 Read replies aloud (Windows voice)"),
        ] {
            let mut on = cfg.get_bool(key, key != "update.beta");
            if ui.checkbox(&mut on, bi(de, en)).changed() {
                cfg.set_bool(key, on);
                cfg.save();
            }
        }
    });
}

#[cfg(test)]
mod ai_settings_tests {
    use super::*;

    #[test]
    fn budget_presets_ignore_oversized_results() {
        let store = crate::game::test_store("ai_settings_budget");
        let path = store.path.with_file_name("config.json");
        std::fs::write(&path, "{}").unwrap();
        let cfg = Config::load(path);
        let hw = Hardware { ram: 4 << 30, vram: 0, threads: 2 };
        let [fast, detailed, small] = ai_presets(&hw, &cfg);
        assert_eq!(fast, small);
        assert_eq!(small, Some(Model::Qwen06));
        assert_eq!(detailed, Some(Model::Gemma1));
        cfg.set_bool("ai.cpu_only", true);
        cfg.set_f64(&local_llm::bench_key_for(&cfg, Model::Gemma1), 14.0);
        cfg.set_f64(&local_llm::bench_key_for(&cfg, Model::Gemma31), 80.0);
        assert_eq!(ai_presets(&hw, &cfg), [Some(Model::Gemma1), detailed, small]);
        cfg.set_bool("ai.cpu_only", false);
        assert_eq!(ai_presets(&hw, &cfg)[0], small);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn model_buttons_preserve_chat_progress_and_permissions() {
        let store = crate::game::test_store("ai_settings_switch");
        let path = store.path.with_file_name("config.json");
        let cfg = Config::load(path.clone());
        cfg.set_str("ai.model", Model::Gemma1.id());
        cfg.set_bool("learning.chat", true);
        cfg.set_bool("learning.screen", false);
        store.add_message("user", "Hallo Kylie!", "cat_mochi");
        store.add_message("assistant", "Hallo!", "cat_mochi");
        store.set_stat("treats", "27");
        let before = store.recent_messages(5);
        assert!(!before.is_empty());
        let mut st = SettingsState::from_cfg(&cfg);
        let ctx = egui::Context::default();
        let mut render = |events| {
            ctx.run(egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(740.0, 600.0))),
                events, ..Default::default()
            }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| { ai_preferences(ui, &cfg, &mut st); });
            })
        };
        for (label, id) in [(bi("Wenig Speicher", "Low memory"), Model::Qwen06.id()),
                            (bi("Automatisch", "Automatic"), "auto")] {
            let output = render(vec![]);
            let pos = output.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == label => Some(t.galley.rect.center() + t.pos.to_vec2()),
                _ => None,
            }).unwrap();
            for pressed in [true, false] {
                render(vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                    pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default(),
                }]);
            }
            let loaded = Config::load(path.clone());
            assert_eq!(loaded.get_str("ai.model", ""), id);
            assert!(loaded.get_bool("learning.chat", false));
            assert!(!loaded.get_bool("learning.screen", true));
            assert_eq!(store.get_stat("treats").as_deref(), Some("27"));
            assert_eq!(store.recent_messages(5), before);
        }
        assert!(!st.dl_shared.lock().unwrap().active);
    }

    #[test]
    fn narrow_preferences_toggle_cpu_without_download() {
        let store = crate::game::test_store("ai_settings_cpu");
        let path = store.path.with_file_name("config.json");
        std::fs::write(&path, "{}").unwrap();
        let cfg = Config::load(path.clone());
        cfg.set_i64("ai.local_gpu_layers", 7);
        cfg.set_bool("ai.cpu_only", false);
        let mut st = SettingsState::from_cfg(&cfg);
        let ctx = egui::Context::default();
        let mut frame = |events| {
            let mut restart = false;
            let output = ctx.run(egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(235.0, 330.0))),
                events, ..Default::default()
            }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                    section_card(ui, |ui| restart |= ai_preferences(ui, &cfg, &mut st));
                });
            });
            (output, restart)
        };
        for expected in [true, false] {
            let (output, restart) = frame(vec![]);
            assert!(!restart);
            let pos = output.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == bi("Nur CPU verwenden", "Use CPU only") => {
                    let rect = t.galley.rect.translate(t.pos.to_vec2());
                    assert!(s.clip_rect.contains_rect(rect));
                    Some(rect.center())
                }
                _ => None,
            }).unwrap();
            for pressed in [true, false] {
                let (_, restart) = frame(vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                    pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default(),
                }]);
                assert_eq!(restart, !pressed);
            }
            assert_eq!(Config::load(path.clone()).get_bool("ai.cpu_only", !expected), expected);
            assert_eq!(cfg.get_i64("ai.local_gpu_layers", 0), 7);
        }
        assert!(!st.dl_shared.lock().unwrap().active);
    }
}

#[cfg(target_os = "windows")]
pub fn set_windows_autostart(enable: bool) {
    if crate::paths::is_test_mode() { return; }
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY_CURRENT_USER, KEY_WRITE,
        REG_SZ,
    };

    let subkey: Vec<u16> = r"Software\Microsoft\Windows\CurrentVersion\Run"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let val_name: Vec<u16> = "MochiDesktopCat"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let mut hkey = Default::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_WRITE,
            &mut hkey,
        )
        .is_ok()
        {
            if enable {
                if let Ok(exe) = std::env::current_exe() {
                    let cmd = format!("\"{}\"", exe.display());
                    let wide: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
                    let bytes =
                        std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
                    let _ = RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), 0, REG_SZ, Some(bytes));
                }
            } else {
                let _ = RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr()));
            }
            let _ = RegCloseKey(hkey);
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn set_windows_autostart(enable: bool) {
    crate::paths::set_autostart(enable);
}
