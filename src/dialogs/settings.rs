use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, ProgressBar, RichText};

use crate::auth::get_auth_manager;
use crate::config::Config;
use crate::dialogs::{
    accent_button, bi, is_en, section_card, DialogAction, COL_ACCENT, COL_ERR, COL_MUTED, COL_OK,
    COL_TEXT,
};
use crate::i18n;
use crate::llm;
use crate::local_llm::{
    self, global_qwen_manager, ollama_available, DownloadProgress, LocalStatus,
};
use crate::pet_care::get_care_stats;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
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
    pub weather_city: String,
    pub autostart: bool,
    pub bedtime: String,
    pub curious: bool,
    pub freq: String,
    pub provider: String,
    pub gpu_layers: i32,
    pub idle_unload: i32,
    pub ollama_url: String,
    pub ollama_model: String,
    pub gemini_key: String,
    pub ollama_check_msg: String,
    pub wipe_confirm: bool,
    pub dl_shared: Arc<Mutex<DownloadShared>>,
    pub ai_test_shared: Arc<Mutex<AiTestShared>>,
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
            weather_city: city,
            autostart: cfg.get_bool("autostart", true),
            bedtime: cfg.get_str("daily.bedtime", "23:00"),
            curious: cfg.get_bool("daily.curious", true),
            freq: cfg.get_str("daily.interaction_frequency", "calm"),
            provider: cfg.get_str("ai.provider", "local_qwen"),
            gpu_layers: cfg.get_i64("ai.local_gpu_layers", 99) as i32,
            idle_unload: cfg.get_i64("ai.local_idle_unload_min", 10) as i32,
            ollama_url: cfg.get_str("ai.ollama_url", "http://127.0.0.1:11434"),
            ollama_model: cfg.get_str("ai.ollama_model", "qwen3.5:4b"),
            gemini_key: get_auth_manager().get_api_key(),
            ollama_check_msg: String::new(),
            wipe_confirm: false,
            dl_shared: Arc::new(Mutex::new(DownloadShared::default())),
            ai_test_shared: Arc::new(Mutex::new(AiTestShared::default())),
        }
    }

    fn apply_ai_to_cfg(&self, cfg: &Config) {
        cfg.set_str("ai.provider", &self.provider);
        cfg.set_i64("ai.local_gpu_layers", self.gpu_layers as i64);
        cfg.set_i64("ai.local_idle_unload_min", self.idle_unload as i64);
        cfg.set_str("ai.ollama_url", self.ollama_url.trim());
        cfg.set_str("ai.ollama_model", self.ollama_model.trim());
        if self.gemini_key.trim().is_empty() {
            get_auth_manager().clear_api_key();
        } else {
            get_auth_manager().save_api_key(&self.gemini_key);
        }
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
) {
    ui.horizontal_wrapped(|ui| {
        ui.heading(
            RichText::new(bi("⚙ Einstellungen", "⚙ Settings"))
                .color(COL_ACCENT)
                .size(20.0),
        );
        ui.add_space(12.0);
        let mut tabs: Vec<(SettingsTab, &str)> = Vec::new();
        if !seasons_only {
            tabs.push((SettingsTab::General, bi("🐾 Allgemein & Pflege", "🐾 General & Care")));
            tabs.push((SettingsTab::AiBrain, bi("🧠 KI-Gehirn", "🧠 AI Brain")));
        } else {
            st.tab = SettingsTab::SeasonWorld;
        }
        tabs.push((SettingsTab::SeasonWorld, bi("❄ Saison-Welt", "❄ Season World")));
        for (tab, label) in tabs {
            if crate::dialogs::tab_pill(ui, st.tab == tab, label) {
                st.tab = tab;
            }
        }
    });
    ui.add_space(8.0);

    egui::ScrollArea::vertical()
        .id_salt("settings_body_scroll")
        .max_height((ui.available_height() - 48.0).max(160.0))
        .show(ui, |ui| match st.tab {
            SettingsTab::General => general_tab(ui, cfg, st, actions),
            SettingsTab::AiBrain => ai_tab(ui, ctx, cfg, st),
            SettingsTab::SeasonWorld => {
                crate::dialogs::season_hub::ui(ui, cfg, seasons_only, actions);
            }
        });

    ui.separator();
    ui.horizontal(|ui| {
        if accent_button(
            ui,
            bi("💾 Übernehmen & Speichern", "💾 Apply & Save"),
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

fn general_tab(
    ui: &mut egui::Ui,
    cfg: &Config,
    st: &mut SettingsState,
    actions: &mut Vec<DialogAction>,
) {
    let care = get_care_stats(cfg);
    section_card(ui, |ui| {
        ui.label(
            RichText::new(bi("Identität & Darstellung", "Identity & Appearance"))
                .strong()
                .color(COL_TEXT),
        );
        ui.add_space(4.0);
        egui::Grid::new("gen_grid")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label(bi("Haustier-Name:", "Pet Name:"));
                ui.text_edit_singleline(&mut st.pet_name);
                ui.end_row();
                ui.label(bi("Dein Name:", "Your Name:"));
                ui.text_edit_singleline(&mut st.user_name);
                ui.end_row();
                ui.label(bi("Sprache:", "Language:"));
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
                ui.end_row();
                ui.label(bi("Größe:", "Scale:"));
                ui.add(egui::Slider::new(&mut st.scale, 0.5..=3.0).step_by(0.05));
                ui.end_row();
                ui.label(bi("Deckkraft:", "Opacity:"));
                ui.add(egui::Slider::new(&mut st.opacity, 0.3..=1.0).step_by(0.05));
                ui.end_row();
                ui.label(bi("Schlafenszeit (HH:MM):", "Bedtime (HH:MM):"));
                ui.text_edit_singleline(&mut st.bedtime);
                ui.end_row();
                ui.label(bi("Wetter-Stadt (optional):", "Weather City (optional):"));
                ui.text_edit_singleline(&mut st.weather_city);
                ui.end_row();
            });
    });

    section_card(ui, |ui| {
        ui.label(
            RichText::new(bi("Verhalten & System", "Behavior & System"))
                .strong()
                .color(COL_TEXT),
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
        ui.label(
            RichText::new(bi(
                "🔒 Datenschutz & Lokales Gedächtnis",
                "🔒 Privacy & Local Memory",
            ))
            .strong()
            .color(COL_TEXT),
        );
        ui.label(
            RichText::new(bi(
                "Alle Daten bleiben 100 % lokal auf deinem PC (%APPDATA%\\Mochi\\mochi.db). Ohne deine Zustimmung werden keine Chats oder persönlichen Infos gespeichert.",
                "All data stays 100% local on your PC (%APPDATA%\\Mochi\\mochi.db). Without your consent, no chats or personal facts are saved.",
            ))
            .color(COL_MUTED)
            .size(12.0),
        );
        ui.add_space(4.0);
        let mut consent = cfg.get_bool("privacy.consent_given", false);
        let mut save_chats = cfg.get_bool("privacy.save_chats", true);
        let mut remember = cfg.get_bool("privacy.remember", true);
        let mut use_history = cfg.get_bool("privacy.use_history", true);
        let mut p_changed = false;
        p_changed |= ui
            .checkbox(
                &mut consent,
                bi(
                    "✅ Ja, Chats & Kontext lokal auf meinem PC speichern (Opt-In)",
                    "✅ Yes, save chats & context locally on my PC (Opt-In)",
                ),
            )
            .changed();
        ui.add_enabled_ui(consent, |ui| {
            ui.indent("privacy_sub_opts", |ui| {
                p_changed |= ui
                    .checkbox(
                        &mut save_chats,
                        bi(
                            "💬 Chat-Verlauf lokal speichern",
                            "💬 Save chat history locally",
                        ),
                    )
                    .changed();
                p_changed |= ui
                    .checkbox(
                        &mut remember,
                        bi(
                            "🧠 Wichtige Fakten über mich merken",
                            "🧠 Remember key facts about me",
                        ),
                    )
                    .changed();
                p_changed |= ui
                    .checkbox(
                        &mut use_history,
                        bi(
                            "🔁 Gespeicherten Kontext beim nächsten Start laden",
                            "🔁 Load saved context on next startup",
                        ),
                    )
                    .changed();
            });
        });
        if p_changed {
            cfg.set_bool("privacy.consent_given", consent);
            cfg.set_bool("privacy.save_chats", save_chats);
            cfg.set_bool("privacy.remember", remember);
            cfg.set_bool("privacy.use_history", use_history);
            cfg.save();
            actions.push(DialogAction::ConfigChanged);
        }
    });

    section_card(ui, |ui| {
        ui.label(
            RichText::new(bi("Tamagotchi-Status & Pflege", "Tamagotchi Status & Care"))
                .strong()
                .color(COL_TEXT),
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

fn ai_tab(ui: &mut egui::Ui, ctx: &egui::Context, cfg: &Config, st: &mut SettingsState) {
    section_card(ui, |ui| {
        ui.label(
            RichText::new(bi("Aktiver KI-Anbieter", "Active AI Provider"))
                .strong()
                .color(COL_TEXT),
        );
        ui.radio_value(
            &mut st.provider,
            "local_qwen".to_string(),
            bi(
                "🧠 Lokales Qwen 3.5 4B (integrierte Engine, kostenlos)",
                "🧠 Local Qwen 3.5 4B (built-in engine, free & private)",
            ),
        );
        ui.radio_value(
            &mut st.provider,
            "ollama".to_string(),
            bi("🦙 Ollama (lokaler Daemon)", "🦙 Ollama (local daemon)"),
        );
        ui.radio_value(
            &mut st.provider,
            "gemini".to_string(),
            bi(
                "☁ Google Gemini API (Cloud Fallback)",
                "☁ Google Gemini API (Cloud Fallback)",
            ),
        );

        ui.add_space(8.0);
        let test_snap = st.ai_test_shared.lock().unwrap().clone();
        ui.horizontal_wrapped(|ui| {
            let can_click = !test_snap.active;
            if ui
                .add_enabled(
                    can_click,
                    egui::Button::new(
                        RichText::new(bi("🧪 KI jetzt testen", "🧪 Test AI now")).strong(),
                    ),
                )
                .clicked()
            {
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
                let pet_name = st.pet_name.trim().to_string();
                let user_name = st.user_name.trim().to_string();
                let en = is_en();
                std::thread::spawn(move || {
                    let pname = if pet_name.is_empty() { "Kylie" } else { &pet_name };
                    let uname = if user_name.is_empty() { "Boss" } else { &user_name };
                    let (sys, prompt) = if en {
                        (
                            format!("You are {pname}, a cute desktop cat. Reply in one very short friendly sentence with a paw emoji."),
                            "Quick connection test! Say hi in one short sentence.",
                        )
                    } else {
                        (
                            format!("Du bist {pname}, eine süße Desktop-Katze. Antworte in einem sehr kurzen, lieben Satz auf Deutsch mit Pfoten-Emoji."),
                            "Kurzer Verbindungstest! Sag kurz Hallo in einem Satz.",
                        )
                    };
                    let t0 = Instant::now();
                    let res = llm::ask_chat(&cfg_bg, &sys, &[], uname, prompt, 60.0, None);
                    let elapsed = t0.elapsed().as_secs_f64();
                    let mut g = shared.lock().unwrap();
                    g.active = false;
                    g.started_at = None;
                    g.result = Some(res.map(|ans| (ans, elapsed)));
                });
            }

            if test_snap.active {
                ctx.request_repaint_after(Duration::from_millis(120));
                let elapsed = test_snap
                    .started_at
                    .map(|t| t.elapsed().as_secs_f64())
                    .unwrap_or(0.0);
                let waking = st.provider == "local_qwen"
                    && global_qwen_manager().status(cfg) == LocalStatus::ReadyStopped;
                let msg = if waking {
                    if is_en() {
                        format!("⏳ Waking local Qwen 3.5 4B... ({elapsed:.1}s)")
                    } else {
                        format!("⏳ Wecke lokales Qwen 3.5 4B auf... ({elapsed:.1}s)")
                    }
                } else if is_en() {
                    format!("⏳ Testing AI... ({elapsed:.1}s)")
                } else {
                    format!("⏳ Teste KI... ({elapsed:.1}s)")
                };
                ui.label(RichText::new(msg).color(COL_ACCENT));
            }
        });

        if !test_snap.active {
            if let Some(ref res) = test_snap.result {
                ui.add_space(4.0);
                match res {
                    Ok((reply, secs)) => {
                        let line = if is_en() {
                            format!("✅ Reply in {secs:.1}s: {reply}")
                        } else {
                            format!("✅ Antwort in {secs:.1}s: {reply}")
                        };
                        ui.label(RichText::new(line).color(COL_OK));
                    }
                    Err(err) => {
                        let hint = match st.provider.as_str() {
                            "local_qwen" => bi(
                                "Tipp: Klicke unten auf „Qwen 3.5 4B + Vulkan-Engine installieren“ oder prüfe GPU-Layers (0 = CPU).",
                                "Tip: Click 'Install / Verify Qwen 3.5 4B + Vulkan Engine' below or try GPU Layers = 0 (CPU).",
                            ),
                            "ollama" => bi(
                                "Tipp: Stelle sicher, dass Ollama läuft (`ollama serve`) und das Modell geladen ist.",
                                "Tip: Make sure Ollama is running (`ollama serve`) and the model is pulled.",
                            ),
                            _ => bi(
                                "Tipp: Prüfe deinen Google Gemini API-Key und deine Internetverbindung.",
                                "Tip: Check your Google Gemini API key and internet connection.",
                            ),
                        };
                        ui.label(RichText::new(format!("❌ {err}")).color(COL_ERR));
                        ui.label(RichText::new(hint).color(COL_MUTED).size(12.0));
                    }
                }
            }
        }
    });

    // Local Qwen 3.5 4B Engine card
    let status = global_qwen_manager().status(cfg);
    let badge = match status {
        LocalStatus::RunningGpu => bi("🟢 Läuft auf GPU (Vulkan)", "🟢 Running on GPU (Vulkan)"),
        LocalStatus::RunningCpu => bi("🟡 Läuft auf CPU", "🟡 Running on CPU"),
        LocalStatus::ReadyStopped => bi(
            "🔵 Bereit (schläft bis zum nächsten Chat)",
            "🔵 Ready (sleeping until next chat)",
        ),
        LocalStatus::MissingRuntimeOrModel => bi(
            "🔴 Noch nicht heruntergeladen (~2.8 GB)",
            "🔴 Not downloaded yet (~2.8 GB)",
        ),
    };

    section_card(ui, |ui| {
        ui.label(
            RichText::new(bi(
                "🧠 Lokales Qwen 3.5 4B (Q4_K_M + llama-server Vulkan)",
                "🧠 Local Qwen 3.5 4B (Q4_K_M + llama-server Vulkan)",
            ))
            .strong()
            .color(COL_TEXT),
        );
        ui.label(format!("Status: {badge}"));
        ui.add_space(6.0);

        let dl_snapshot = st.dl_shared.lock().unwrap().clone();
        if dl_snapshot.active {
            ctx.request_repaint_after(Duration::from_millis(120));
            if let Some(p) = dl_snapshot.progress {
                let frac = if p.total > 0 {
                    (p.downloaded as f32 / p.total as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                ui.label(format!(
                    "{} ({:.1} / {:.1} MB)",
                    p.stage,
                    p.downloaded as f64 / 1_048_576.0,
                    p.total as f64 / 1_048_576.0
                ));
                ui.add(ProgressBar::new(frac).fill(COL_ACCENT).show_percentage());
            } else {
                ui.label(bi("Bereite Download vor...", "Preparing download..."));
            }
            if ui.button(bi("Abbrechen", "Cancel")).clicked() {
                if let Some(ref c) = dl_snapshot.cancel {
                    c.store(true, Ordering::Relaxed);
                }
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                if accent_button(
                    ui,
                    bi(
                        "⬇ Qwen 3.5 4B + Vulkan-Engine installieren / prüfen",
                        "⬇ Install / Verify Qwen 3.5 4B + Vulkan Engine",
                    ),
                )
                .clicked()
                {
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
                        let res = local_llm::download_runtime_and_model(
                            &cfg_bg,
                            cancel,
                            |prog| {
                                let mut g = shared.lock().unwrap();
                                g.progress = Some(prog);
                            },
                        );
                        let mut g = shared.lock().unwrap();
                        g.active = false;
                        g.last_message = match res {
                            Ok(path) => format!("✅ Bereit: {}", path.display()),
                            Err(e) => format!("❌ {e}"),
                        };
                    });
                }
                if matches!(status, LocalStatus::RunningGpu | LocalStatus::RunningCpu)
                    && ui
                        .button(bi("⏹ VRAM entladen", "⏹ Unload VRAM"))
                        .clicked()
                {
                    global_qwen_manager().stop();
                }
            });
            if !dl_snapshot.last_message.is_empty() {
                ui.label(RichText::new(&dl_snapshot.last_message).color(COL_MUTED));
            }
        }

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(bi(
                "GPU-Layers (99 = Alle auf GPU, 0 = nur CPU):",
                "GPU Layers (99 = All on GPU, 0 = CPU only):",
            ));
            ui.add(egui::DragValue::new(&mut st.gpu_layers).range(0..=99));
        });
        ui.label(
            RichText::new(bi(
                "💤 Qwen läuft nur beim Chatten und wird 1 Minute nach der letzten Antwort automatisch beendet (RAM/VRAM frei).",
                "💤 Qwen only runs while chatting and stops 1 minute after the last reply (frees RAM/VRAM).",
            ))
            .color(COL_MUTED),
        );
        ui.add_space(6.0);
        for (key, de, en) in [
            ("gfx.gpu", "🎮 Saison-Effekte auf der Grafikkarte zeichnen (Neustart nötig)", "🎮 Render season effects on the GPU (restart required)"),
            ("update.beta", "🧪 Beta-Kanal: Vorabversionen früher bekommen", "🧪 Beta channel: get pre-releases early"),
            ("voice.tts", "🔊 Antworten vorlesen (Windows-Stimme)", "🔊 Read replies aloud (Windows voice)"),
            ("context.enabled", "🖥 Desktop-Kontext: aktive App, Uhrzeit, Akku (bleibt lokal)", "🖥 Desktop context: active app, time, battery (stays local)"),
        ] {
            let mut on = cfg.get_bool(key, key != "update.beta");
            if ui.checkbox(&mut on, bi(de, en)).changed() {
                cfg.set_bool(key, on);
                cfg.save();
            }
        }
    });

    section_card(ui, |ui| {
        ui.label(
            RichText::new(bi(
                "🦙 Ollama & ☁ Gemini Fallback",
                "🦙 Ollama & ☁ Gemini Fallback",
            ))
            .strong()
            .color(COL_TEXT),
        );
        ui.horizontal(|ui| {
            ui.label("Ollama URL:");
            ui.text_edit_singleline(&mut st.ollama_url);
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(bi("Ollama Modell:", "Ollama Model:"));
            ui.text_edit_singleline(&mut st.ollama_model);
            if ui.button(bi("Prüfen", "Check")).clicked() {
                cfg.set_str("ai.ollama_url", st.ollama_url.trim());
                cfg.set_str("ai.ollama_model", st.ollama_model.trim());
                st.ollama_check_msg = if ollama_available(cfg) {
                    bi(
                        "✅ Ollama & Modell erreichbar!",
                        "✅ Ollama & model reachable!",
                    )
                    .to_string()
                } else {
                    bi(
                        "⚠ Ollama oder Modell nicht gefunden",
                        "⚠ Ollama or model not found",
                    )
                    .to_string()
                };
            }
        });
        if !st.ollama_check_msg.is_empty() {
            ui.label(RichText::new(&st.ollama_check_msg).color(COL_MUTED));
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(bi("Gemini API-Key (optional):", "Gemini API Key (optional):"));
            ui.add(egui::TextEdit::singleline(&mut st.gemini_key).password(true));
        });
    });
}

#[cfg(target_os = "windows")]
pub fn set_windows_autostart(enable: bool) {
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
pub fn set_windows_autostart(_enable: bool) {}
