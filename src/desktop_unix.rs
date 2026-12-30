//! Native macOS & Linux / Chromebook-Linux companion app powered by eframe.
//! Reuses the exact same `Config`, `MemoryStore`, `SpriteLibrary`, `dialogs::*`,
//! `local_llm`, `sound`, and cross-platform `updater` as the Windows build.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, ColorImage, RichText, TextureHandle, Vec2};
use rand::Rng;

use crate::config::Config;
use crate::dialogs::{self, bi, DialogAction, DialogPage, PreviewTexture};
use crate::i18n;
use crate::memory_store::MemoryStore;
use crate::paths::{app_dir, data_dir};
use crate::pet_care::{begin_session, feed_pet, flush as flush_care, get_care_stats, pet_pet};
use crate::season_world::{ActiveTheme, SeasonTheme, SeasonWorldConfig};
use crate::sound::{play_character_sound, play_sound};
use crate::sprites::{render_icon, CHARACTERS};
use crate::updater::{check_latest_release, download_and_verify, launch_installer, UpdateCheckResult};

enum UnixBg {
    Update(UpdateCheckResult),
    UpdateReady(std::path::PathBuf),
    UpdateErr(String),
}

struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    size: f32,
    hue: u8,
}

struct Bubble {
    x: f32,
    y: f32,
    vy: f32,
    r: f32,
}

struct UnixApp {
    cfg: Config,
    store: Arc<MemoryStore>,
    seasons_only: bool,
    page: Option<DialogPage>,
    life: dialogs::life::LifeUi,
    simulation: Option<Instant>,
    notice: Option<(String, Instant)>,
    theme_gen: u32,
    settings: dialogs::settings::SettingsState,
    char_state: dialogs::character_tree::CharacterTreeState,
    preview: PreviewTexture,
    season_particles: Vec<Particle>,
    bubbles: Vec<Bubble>,
    bubbles_active: bool,
    hearts_until: Option<Instant>,
    bubble_text: String,
    bubble_until: Option<Instant>,
    note_draft: String,
    chat_input: String,
    chat_log: Vec<(bool, String)>,
    pending_update: Option<(String, String, String)>,
    update_status: String,
    bg_tx: Sender<UnixBg>,
    bg_rx: Receiver<UnixBg>,
    last_frame: Instant,
    prev_cursor: Option<egui::Pos2>,
    app_icon: Option<TextureHandle>,
}

impl UnixApp {
    fn new(cfg: Config, store: Arc<MemoryStore>, seasons_only: bool) -> Self {
        let (bg_tx, bg_rx) = mpsc::channel();
        if cfg.get_bool("update.auto", true) {
            let tx = bg_tx.clone();
            let beta = cfg.get_bool("update.beta", false);
            std::thread::spawn(move || {
                let _ = tx.send(UnixBg::Update(check_latest_release(None, beta)));
            });
        }
        let char_state = dialogs::character_tree::CharacterTreeState::from_cfg(&cfg);
        let settings = dialogs::settings::SettingsState::from_cfg(&cfg);
        Self {
            settings,
            theme_gen: u32::MAX,
            life: dialogs::life::LifeUi::new(),
            simulation: None,
            notice: None,
            cfg,
            store,
            seasons_only,
            page: if seasons_only { Some(DialogPage::SeasonHub) } else { None },
            char_state,
            preview: PreviewTexture::new(),
            season_particles: Vec::new(),
            bubbles: Vec::new(),
            bubbles_active: false,
            hearts_until: None,
            bubble_text: String::new(),
            bubble_until: None,
            note_draft: String::new(),
            chat_input: String::new(),
            chat_log: Vec::new(),
            pending_update: None,
            update_status: String::new(),
            bg_tx,
            bg_rx,
            last_frame: Instant::now(),
            prev_cursor: None,
            app_icon: None,
        }
    }

    fn say(&mut self, text: impl Into<String>, secs: u64) {
        self.bubble_text = text.into();
        self.bubble_until = Some(Instant::now() + Duration::from_secs(secs));
    }

    fn step_particles(&mut self, rect: egui::Rect, dt: f32, cursor: Option<egui::Pos2>, theme: ActiveTheme) {
        let sw = SeasonWorldConfig::from_config_value(&self.cfg.snapshot());
        let active = sw.effects && sw.particles && sw.snow.density > 0.0;
        if !active {
            self.season_particles.clear();
            return;
        }
        let target = ((sw.snow.density / 100.0) * 60.0).round() as usize;
        let mut rng = rand::thread_rng();
        while self.season_particles.len() < target {
            self.season_particles.push(Particle {
                x: rng.gen_range(rect.left()..rect.right()),
                y: rng.gen_range(rect.top()..rect.bottom()),
                vx: rng.gen_range(-18.0..18.0),
                vy: rng.gen_range(28.0..70.0) * (sw.snow.speed / 100.0),
                size: rng.gen_range(2.2..5.5) * (sw.snow.size / 100.0),
                hue: rng.gen_range(0..4),
            });
        }
        if self.season_particles.len() > target {
            self.season_particles.truncate(target);
        }
        let dv = cursor.zip(self.prev_cursor).map(|(c, p)| (c, (c.x - p.x) / dt, (c.y - p.y) / dt));
        self.prev_cursor = cursor;
        for p in &mut self.season_particles {
            if let Some((c, dvx, dvy)) = dv {
                let d = (p.x - c.x).hypot(p.y - c.y);
                if d < 120.0 {
                    let w = 1.0 - d / 120.0;
                    p.x += dvx.clamp(-500.0, 500.0) * w * dt * 0.25;
                    p.y += dvy.clamp(-300.0, 300.0) * w * dt * 0.15;
                }
            }
            p.x += (p.vx + sw.snow.wind) * dt;
            p.y += p.vy * dt;
            if theme == ActiveTheme::Summer {
                p.y -= p.vy * 1.4 * dt;
            }
            if p.y > rect.bottom() + 8.0 {
                p.y = rect.top() - 8.0;
                p.x = rng.gen_range(rect.left()..rect.right());
            } else if p.y < rect.top() - 8.0 {
                p.y = rect.bottom() + 8.0;
                p.x = rng.gen_range(rect.left()..rect.right());
            }
            if p.x < rect.left() - 8.0 {
                p.x = rect.right() + 8.0;
            } else if p.x > rect.right() + 8.0 {
                p.x = rect.left() - 8.0;
            }
        }
    }
}

impl eframe::App for UnixApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().clamp(0.001, 0.06);
        self.last_frame = now;
        if !self.seasons_only && self.simulation.is_none_or(|t| t.elapsed() >= Duration::from_secs(30)) {
            self.simulation = Some(now);
            let ts = chrono::Local::now().timestamp() as f64;
            let mut messages = crate::game::sim::tick(&self.store, &self.cfg, ts).lines;
            messages.extend(crate::game::goals::tick(&self.store, &self.cfg, ts));
            if let Some(first) = messages.first() {
                self.notice = Some((first.clone(), now + Duration::from_secs(8)));
            }
        }
        ctx.request_repaint_after(Duration::from_millis(33));
        crate::theme::sync(&self.cfg);
        if crate::theme::generation() != self.theme_gen {
            self.theme_gen = crate::theme::generation();
            dialogs::apply_cozy_theme(ctx);
            ctx.set_zoom_factor(crate::theme::text_scale());
        }

        while let Ok(msg) = self.bg_rx.try_recv() {
            match msg {
                UnixBg::Update(UpdateCheckResult::Available { version, setup_url, sha_url, .. }) => {
                    self.pending_update = Some((version, setup_url, sha_url));
                }
                UnixBg::UpdateReady(path) => {
                    let _ = launch_installer(&path);
                    self.update_status = bi("Update gestartet!", "Update launched!").into();
                }
                UnixBg::UpdateErr(e) => {
                    self.update_status = format!("❌ {e}");
                }
                _ => {}
            }
        }

        let _ = &self.app_icon;
        let char_id = self.cfg.get_str("pet.character", "cat_mochi");
        let pet_name = self.cfg.get_str("pet.name", "Kylie");
        let theme = SeasonTheme::from_str(&self.cfg.get_str("season_world.theme", "auto")).resolve_now();

        egui::TopBottomPanel::top("unix_nav").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("🐾 {pet_name}")).strong().size(16.0));
                ui.separator();
                if !self.seasons_only && ui.selectable_label(self.page.is_none(), bi("Gefährte", "Companion")).clicked() {
                    self.page = None;
                }
                for (p, de, en) in [
                    (DialogPage::Life, "★ Kylies Welt", "★ Kylie’s world"),
                    (DialogPage::SeasonHub, "❄ Saison-Welt", "❄ Season"),
                    (DialogPage::CharacterTree, "🌳 Tiere", "🌳 Pets"),
                    (DialogPage::Friendship, "💖 Freunde", "💖 Friends"),
                    (DialogPage::Settings, "⚙ Einstellungen", "⚙ Settings"),
                ] {
                    if self.seasons_only && p != DialogPage::SeasonHub && p != DialogPage::Settings {
                        continue;
                    }
                    if ui.selectable_label(self.page == Some(p), bi(de, en)).clicked() {
                        self.page = Some(p);
                    }
                }
            });
            if let Some((text, until)) = &self.notice {
                if now < *until { ui.label(text); }
            }
            if let Some((ver, url, sha)) = self.pending_update.clone() {
                ui.horizontal(|ui| {
                    ui.colored_label(Color32::from_rgb(110, 224, 160), format!("✨ Update v{ver} {}", bi("verfügbar!", "available!")));
                    if ui.button(bi("Jetzt installieren", "Install now")).clicked() {
                        self.update_status = bi("Lade Update…", "Downloading update…").into();
                        let tx = self.bg_tx.clone();
                        std::thread::spawn(move || {
                            match download_and_verify(&url, &sha, &ver, |_| {}, || {}) {
                                Ok(p) => { let _ = tx.send(UnixBg::UpdateReady(p)); }
                                Err(e) => { let _ = tx.send(UnixBg::UpdateErr(e)); }
                            }
                        });
                    }
                    if !self.update_status.is_empty() {
                        ui.label(&self.update_status);
                    }
                });
            }
        });

        let mut actions = Vec::new();
        let mut close_page = false;
        egui::CentralPanel::default().show(ctx, |ui| {
            match self.page {
                Some(DialogPage::Life) => {
                    let (tx, rx) = mpsc::channel();
                    self.life.show(ui, &self.cfg, &self.store, &tx);
                    actions.extend(rx.try_iter());
                }
                Some(DialogPage::SeasonHub) => {
                    dialogs::season_hub::ui(ui, &self.cfg, self.seasons_only, &mut actions, &self.store, None);
                }
                Some(DialogPage::Settings) => {
                    dialogs::settings::ui(ui, ctx, &self.cfg, &mut self.settings, self.seasons_only, &mut actions, &mut close_page, &self.store);
                }
                Some(DialogPage::CharacterTree) => {
                    dialogs::character_tree::ui(ui, ctx, &self.cfg, &self.store, &mut self.char_state, &mut self.preview, &mut actions);
                }
                Some(DialogPage::Friendship) => {
                    dialogs::friendship::ui(ui, &self.cfg, &self.store);
                }
                _ => {
                    let care = get_care_stats(&self.cfg);
                    let rect = ui.available_rect_before_wrap();
                    let canvas_h = (rect.height() * 0.54).clamp(180.0, 360.0);
                    let stage_rect = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), canvas_h));
                    let painter = ui.painter_at(stage_rect);
                    let sky = match theme {
                        ActiveTheme::Winter => Color32::from_rgb(28, 38, 62),
                        ActiveTheme::Spring => Color32::from_rgb(48, 38, 56),
                        ActiveTheme::Summer => Color32::from_rgb(26, 48, 66),
                        ActiveTheme::Autumn => Color32::from_rgb(50, 36, 32),
                        ActiveTheme::Halloween => Color32::from_rgb(32, 24, 48),
                        ActiveTheme::NewYear => Color32::from_rgb(22, 24, 44),
                        ActiveTheme::StarryNight => Color32::from_rgb(16, 22, 42),
                    };
                    painter.rect_filled(stage_rect, 14.0, sky);
                    let cursor = ui.input(|i| i.pointer.hover_pos());
                    self.step_particles(stage_rect, dt, cursor, theme);
                    for p in &self.season_particles {
                        let col = match theme {
                            ActiveTheme::Spring => Color32::from_rgba_unmultiplied(255, 190, 215, 220),
                            ActiveTheme::Summer => Color32::from_rgba_unmultiplied(255, 232, 120, 210),
                            ActiveTheme::Autumn => [
                                Color32::from_rgb(232, 130, 56),
                                Color32::from_rgb(212, 86, 44),
                                Color32::from_rgb(240, 188, 72),
                                Color32::from_rgb(190, 96, 42),
                            ][p.hue as usize % 4],
                            ActiveTheme::NewYear => [
                                Color32::from_rgb(255, 140, 180),
                                Color32::from_rgb(255, 224, 96),
                                Color32::from_rgb(110, 220, 255),
                                Color32::from_rgb(168, 255, 140),
                            ][p.hue as usize % 4],
                            _ => Color32::from_rgba_unmultiplied(240, 248, 255, 220),
                        };
                        painter.circle_filled(egui::pos2(p.x, p.y), p.size, col);
                    }

                    // Interactive bubbles minigame
                    if self.bubbles_active {
                        let mut rng = rand::thread_rng();
                        if self.bubbles.len() < 8 && rng.gen::<f32>() < dt * 2.5 {
                            self.bubbles.push(Bubble {
                                x: rng.gen_range(stage_rect.left() + 30.0..stage_rect.right() - 30.0),
                                y: stage_rect.bottom() - 20.0,
                                vy: rng.gen_range(40.0..80.0),
                                r: rng.gen_range(16.0..26.0),
                            });
                        }
                        let clicked = ui.input(|i| i.pointer.primary_clicked().then(|| i.pointer.interact_pos()).flatten());
                        let mut popped = 0;
                        self.bubbles.retain_mut(|b| {
                            b.y -= b.vy * dt;
                            if let Some(pos) = clicked {
                                if pos.distance(egui::pos2(b.x, b.y)) <= b.r + 6.0 {
                                    popped += 1;
                                    return false;
                                }
                            }
                            b.y + b.r > stage_rect.top()
                        });
                        if popped > 0 {
                            play_sound("pop", Some(&self.cfg));
                            let _ = self.store.increment_stat("bubbles_popped", popped);
                        }
                        for b in &self.bubbles {
                            painter.circle_filled(egui::pos2(b.x, b.y), b.r, Color32::from_rgba_unmultiplied(160, 225, 255, 90));
                            painter.circle_stroke(egui::pos2(b.x, b.y), b.r, egui::Stroke::new(2.0, Color32::from_rgba_unmultiplied(220, 248, 255, 220)));
                        }
                    }

                    let (old_cursor, _) = (ui.cursor(), ui.allocate_exact_size(Vec2::new(rect.width(), canvas_h), egui::Sense::click()));
                    let _ = old_cursor;
                    let center = stage_rect.center() + egui::vec2(0.0, 20.0);
                    let pet_rect = egui::Rect::from_center_size(center, Vec2::splat(168.0));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(pet_rect));
                    self.preview.show(&mut child, ctx, &char_id, &[], 156.0);
                    if ui.interact(pet_rect, egui::Id::new("unix_pet_tap"), egui::Sense::click()).clicked() {
                        pet_pet(&self.cfg);
                        play_character_sound(&char_id, Some(&self.cfg));
                        self.hearts_until = Some(Instant::now() + Duration::from_secs(2));
                        if let Some(ch) = CHARACTERS.iter().find(|c| c.id == char_id) {
                            self.say(ch.sound(), 3);
                        }
                    }
                    if self.hearts_until.is_some_and(|t| t > Instant::now()) {
                        painter.text(center + egui::vec2(0.0, -76.0), egui::Align2::CENTER_CENTER, "💖", egui::FontId::proportional(24.0), Color32::WHITE);
                    }
                    if self.bubble_until.is_some_and(|t| t > Instant::now()) && !self.bubble_text.is_empty() {
                        painter.text(
                            egui::pos2(stage_rect.center().x, stage_rect.top() + 26.0),
                            egui::Align2::CENTER_CENTER,
                            &self.bubble_text,
                            egui::FontId::proportional(15.0),
                            Color32::WHITE,
                        );
                    }

                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("🍲 {}%   💖 {}%", care.hunger, care.happiness));
                        if ui.button(bi("🐟 Füttern", "🐟 Feed")).clicked() {
                            let (_, txt) = feed_pet(&self.cfg, Some(&self.store));
                            play_sound("chomp", Some(&self.cfg));
                            self.say(txt, 4);
                        }
                        if ui.button(bi("🫧 Seifenblasen", "🫧 Bubbles")).clicked() {
                            self.bubbles_active = !self.bubbles_active;
                            if !self.bubbles_active {
                                self.bubbles.clear();
                            }
                        }
                        let mut particles = self.cfg.get_bool("season_world.particles", true);
                        if ui.checkbox(&mut particles, bi("❄ Schnee/Partikel", "❄ Snow/particles")).changed() {
                            self.cfg.set_bool("season_world.particles", particles);
                            self.cfg.save();
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 90.0).max(80.0);
                        ui.add_sized([w, 26.0], egui::TextEdit::singleline(&mut self.chat_input).hint_text(bi("Schreib mir etwas…", "Message me…")));
                        if ui.button(bi("Senden", "Send")).clicked() && !self.chat_input.trim().is_empty() {
                            let msg = std::mem::take(&mut self.chat_input);
                            self.chat_log.push((true, msg.clone()));
                            let reply = if let Some(intent) = crate::season_world::snow::parse_chat_intent(&msg) {
                                let (p, r) = intent.apply(crate::season_world::snow::SnowProfile::from_cfg(&self.cfg));
                                p.store(&self.cfg);
                                if matches!(intent, crate::season_world::snow::ChatIntent::Preset("off")) {
                                    self.cfg.set_bool("season_world.particles", false);
                                }
                                self.cfg.save();
                                r
                            } else {
                                let ch = crate::sprites::get_character_info(&char_id);
                                format!("{} {}", ch.sound(), bi("(Offline-Modus aktiv)", "(Offline mode active)"))
                            };
                            play_character_sound(&char_id, Some(&self.cfg));
                            self.say(reply.clone(), 5);
                            self.chat_log.push((false, reply));
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.note_draft).hint_text(bi("Notiz…", "Note…")).desired_width(220.0));
                        if ui.button(bi("➕ Notiz", "➕ Note")).clicked() && !self.note_draft.trim().is_empty() {
                            self.store.create_note(&self.note_draft, "yellow", 120, 120);
                            self.note_draft.clear();
                        }
                    });
                    for mut n in self.store.list_notes().into_iter().take(4) {
                        ui.horizontal(|ui| {
                            let mut d = n.done;
                            if ui.checkbox(&mut d, &n.text).changed() {
                                n.done = d;
                                self.store.update_note(&n);
                            }
                            if ui.small_button("🗑").clicked() {
                                self.store.delete_note(n.id);
                            }
                        });
                    }
                }
            }
        });

        if close_page {
            self.page = None;
        }
        for a in actions {
            match a {
                DialogAction::SwitchMode(mode) => {
                    if crate::game::goals::set_mode(&self.cfg, &self.store, &mode) {
                        crate::game::sync_kylie(&self.cfg, &self.store);
                        self.simulation = None;
                        self.notice = None;
                    } else {
                        self.life = dialogs::life::LifeUi::new();
                        self.notice = Some((bi("Wechsel fehlgeschlagen", "Could not switch saves").into(), now + Duration::from_secs(6)));
                    }
                }
                DialogAction::FeedPet => {
                    let (_, text) = feed_pet(&self.cfg, Some(&self.store));
                    self.notice = Some((text, now + Duration::from_secs(5)));
                }
                DialogAction::PlayWithPet | DialogAction::SpawnYarn => {
                    pet_pet(&self.cfg);
                    self.page = None;
                    self.hearts_until = Some(now + Duration::from_secs(2));
                }
                DialogAction::CharacterSelected(id) => {
                    self.cfg.set_str("pet.character", &id);
                    self.cfg.save();
                    self.page = None;
                }
                DialogAction::WipeAllMemory => {
                    if self.store.erase_learning(None).is_ok() { self.chat_log.clear(); }
                }
                DialogAction::ClearSeasonLedges => self.season_particles.clear(),
                DialogAction::Restart if crate::transfer::relaunch() => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                DialogAction::ConfigChanged | DialogAction::SeasonChanged => self.cfg.save(),
                _ => self.notice = Some((bi("Diese Desktop-Aktion ist hier nicht verfügbar.", "This desktop action is unavailable here.").into(), now + Duration::from_secs(5))),
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        flush_care(&self.cfg);
        self.cfg.save();
    }
}

pub fn run_unix_app(seasons_only: bool) {
    crate::app::init_log();
    let smoke_test = std::env::var("DESKTOPCAT_SMOKE_TEST")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    crate::app::log_line(&format!(
        "DesktopCat v{} starting (unix, seasons_only={seasons_only}, smoke_test={smoke_test})",
        crate::version::VERSION
    ));
    if smoke_test {
        let b = crate::story::book();
        crate::app::log_line(&format!(
            "story embedded: scenes={} puzzles={} letters={} secrets={} roles={}",
            b.scenes.len(),
            b.puzzles.len(),
            b.letters.len(),
            b.secrets.len(),
            b.roles.len()
        ));
        crate::app::log_line("SMOKE_TEST_OK");
        return;
    }

    if std::env::var_os("DESKTOPCAT_AFTER_UPDATE").is_some() {
        // There is no single-instance lock here: let the closing window save first.
        std::thread::sleep(Duration::from_secs(2));
    }
    let imported = crate::transfer::apply_pending(&data_dir());
    let cfg = Config::load_default();
    i18n::set_language(&cfg.get_str("language", "de"));
    crate::theme::sync(&cfg);
    let _ = app_dir();
    let _ = data_dir();
    let store = Arc::new(MemoryStore::open_default().expect("open mochi.db"));
    let _ = store.select_game_profile(&cfg);
    begin_session(&cfg, None);
    if !seasons_only { crate::transfer::auto_backup(&cfg,&store); }
    if !seasons_only {
        crate::game::ensure_kylie(&cfg, &store);
    }

    let icon_pm = render_icon(64, if seasons_only { "animal_penguin" } else { "cat_mochi" });
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([900.0, 620.0])
        .with_min_inner_size([420.0, 460.0])
        .with_title(if seasons_only { "Desktop Cat · Saison-Welt" } else { "Desktop Cat" });
    let rgba: Vec<u8> = icon_pm
        .pixels()
        .iter()
        .flat_map(|p| [p.red(), p.green(), p.blue(), p.alpha()])
        .collect();
    viewport = viewport.with_icon(Arc::new(egui::IconData {
        rgba,
        width: icon_pm.width(),
        height: icon_pm.height(),
    }));
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    let _ = eframe::run_native(
        "DesktopCat",
        options,
        Box::new(move |cc| {
            let _ = &cc.egui_ctx;
            let _ = ColorImage::from_rgba_unmultiplied([1, 1], &[0, 0, 0, 0]);
            let mut app = UnixApp::new(cfg, store, seasons_only);
            if let Some(result) = imported {
                app.say(crate::transfer::outcome(&result), 12);
            }
            Ok(Box::new(app))
        }),
    );
}
