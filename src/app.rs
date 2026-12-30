use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use chrono::{Local, Timelike};
use rand::Rng;

use crate::accessories::{is_accessory_allowed, seasonal_accessory, weather_accessories};
use crate::chat::{ask_chat_reply, CharacterChatMeta};
use crate::config::Config;
use crate::daily::{bedtime_due, should_ask_curious};
use crate::dialogs::{DialogAction, DialogHost, DialogPage};
use crate::fun::{add_friendship_points, points_per_event, shutter_wav};
use crate::gfx::layered_window::{
    all_monitors, cursor_pos, drain_events, drain_hotkeys, enable_dpi_awareness, open_path_or_url,
    pump_messages, register_global_hotkeys, virtual_screen_rect, HotkeyAction, MonitorRect,
};
use crate::i18n;
use crate::local_llm::{global_qwen_manager, LocalStatus};
use crate::memory_store::MemoryStore;
use crate::migrate_legacy::run_migrations;
use crate::paths::{app_dir, data_dir, pictures_dir};
use crate::pet_care::{begin_session, feed_pet, flush as flush_care, get_care_stats, pet_pet};
use crate::pet_interactions::{interactions_for, recall_for};
use crate::season_world::{
    props::PropKind, ActiveTheme, SeasonWorldConfig, SeasonWorldEngine, SeasonWorldEvent,
    WorldMode,
};
use crate::seasonal_events::record_quest_event;
use crate::sound::{play_character_sound, play_sound, play_wav_bytes};
use crate::sprites::{render_icon, SpriteLibrary, CHARACTERS};
use crate::updater::{check_latest_release, download_and_verify, launch_installer, UpdateCheckResult};
use crate::weather::{fetch_weather, WeatherInfo};
use crate::windows::bed_window::{BED_H, BED_W};
use crate::windows::interaction_card::{InteractionCardData, InteractionKind};
use crate::windows::update_prompt::UpdatePromptInfo;
use crate::windows::{
    save_polaroid, BedWindow, InputBar, InteractionCard, LaserPointerWindow, PetState, PetWindow,
    PhotoFlashOverlay, SpeechBubble, UpdatePrompt, WindowAction, YarnBallWindow,
};

// -- Simple rotating file logger (2 MiB -> buddy.log.1) --

static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();
static EXIT_REQUESTED: AtomicBool = AtomicBool::new(false);

/// Points log_line at data_dir()/buddy.log (CLI helpers that skip run_app).
pub fn init_log() {
    let _ = LOG_PATH.set(data_dir().join("buddy.log"));
}

pub fn log_line(msg: &str) {
    let Some(p) = LOG_PATH.get() else {
        return;
    };
    if let Ok(meta) = fs::metadata(p) {
        if meta.len() >= 2 * 1024 * 1024 {
            let bak = p.with_extension("log.1");
            let _ = fs::remove_file(&bak);
            let _ = fs::rename(p, &bak);
        }
    }
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(p) {
        let ts = Local::now().format("%Y-%m-%d %H:%M:%S");
        let _ = writeln!(f, "[{ts}] {msg}");
    }
}

// -- Win32 single-instance Mutex, AppUserModelID, System Tray & Popup Menu --

mod helpers;
mod tray;
use helpers::*;

enum BgResult {
    ChatReply { revision: u64, reply: String, save_epoch: Option<u64> },
    /// Streaming text-so-far of the reply currently being generated.
    ChatPartial(u64, String),
    Diary { revision: u64, epoch: u64, key: String, text: String },
    Weather(Option<WeatherInfo>),
    UpdateCheck(UpdateCheckResult),
    UpdateProgress(f32),
    UpdateReady(PathBuf),
    DeltaApplied(PathBuf),
    UpdateError(String),
    /// Progress or result of the first-start AI performance test, shown in a bubble.
    Brain(String),
    /// A remark the AI came up with on Kylie's own initiative.
    Thought(crate::agent::Nudge),
}

/// All state of the running app. The main loop calls one method per system each frame;
/// the systems live in `app/*.rs` (#21) and share state only through these fields.
struct App {
    seasons_only: bool,
    smoke_test: bool,
    cfg: Config,
    store: Arc<MemoryStore>,
    opacity: f32,
    always_on_top: bool,
    multi_monitor: bool,
    companion_sprites: SpriteLibrary,
    pet: PetWindow,
    bed: BedWindow,
    yarn: YarnBallWindow,
    laser: LaserPointerWindow,
    bubble: SpeechBubble,
    input_bar: InputBar,
    icard: InteractionCard,
    update_prompt: UpdatePrompt,
    photo_flash: PhotoFlashOverlay,
    season_world: SeasonWorldEngine,
    tray_host: Option<tray::TrayHost>,
    dialogs: DialogHost,
    pending_update: Option<(String, String, String, String, Vec<crate::updater::DeltaPatch>)>,
    current_weather: Option<WeatherInfo>,
    last_care_t: Instant,
    last_friend_t: Instant,
    last_full_t: Instant,
    last_curious_t: Instant,
    last_bedtime_t: Instant,
    last_weather_t: Instant,
    last_idle_unload_t: Instant,
    last_update_check: Instant,
    next_chatter_at: Instant,
    last_bedtime_shown: Option<f64>,
    paused_fullscreen: bool,
    last_theme_apply: Option<(ActiveTheme, bool, bool, Option<PathBuf>)>,
    last_theme_check: Instant,
    cat_fullscreen_hidden: bool,
    bed_fullscreen_hidden: bool,
    running: bool,
    tick_count: usize,
    streaming_reply: bool,
    cfg_dirty: bool,
    last_zorder_fix: Instant,
    ctx_tracker: crate::context::ContextTracker,
    collectible: crate::windows::collectible::Collectible,
    companions_raw: String,
    companions: Vec<PetWindow>,
    companion_meet: Instant,
    room_raw: String,
    room: Vec<crate::windows::furniture::Furniture>,
    post_signal: crate::windows::post_signal::PostSignal,
    last_story_t: Instant,
    mind: mind::Mind,
    game_notice: Option<(Instant, String)>,
    /// Tea or snow globe of the current visit (its activity id decides the drawing).
    visit_prop: Option<crate::windows::furniture::Furniture>,
    explore: explore::Explore,
    mischief: mischief::Mischief,
    village: village::Village,
    review: review::Review,
    dream: crate::windows::dream::DreamBubble,
    music_at: Instant,
    invite_at: Instant,
    play: play::Play,
    bubbles: crate::windows::minigames::BubbleGame,
    snowball: crate::windows::minigames::SnowballGame,
    sticky_notes: crate::windows::sticky_notes::StickyNotesManager,
    hand: keys::Hand,
    last_paw_pos: Option<(f32, f32)>,
    last_music_dance: Instant,
    /// Good moment for pranks, refreshed twice a second.
    calm: (Instant, bool),
    giant: bool,
    last_cfg_flush: Instant,
    next_frame: Instant,
    bg_tx: Sender<BgResult>,
    bg_rx: Receiver<BgResult>,
    raw_events: Vec<crate::gfx::layered_window::WinEvent>,
    win_actions: Vec<WindowAction>,
    sw_events: Vec<SeasonWorldEvent>,
}

mod background;
mod dialog_actions;
mod explore;
mod input;
mod keys;
pub(crate) mod mind;
mod mischief;
mod menu;
mod pets;
pub(crate) mod play;
pub(crate) mod story_hooks;
mod timers;
pub(crate) mod review;
pub(crate) mod village;
mod village_tale;
pub(crate) use story_hooks::post_news;
mod window_actions;
mod world;

fn apply_visibility(
    seasons_only: bool,
    pet: &mut PetWindow,
    bed: &mut BedWindow,
    yarn: &mut YarnBallWindow,
    laser: &mut LaserPointerWindow,
    world_mode: WorldMode,
    cfg: &Config,
) {
    let show_cat = !seasons_only && world_mode.shows_cat();
    pet.set_visible(show_cat);
    bed.set_visible(show_cat && cfg.get_bool("furniture.bed_visible", true));
    if !show_cat {
        yarn.hide();
        laser.stop();
    }
}

impl App {
    /// Automatically optimizes (or downgrades) the managed local model once per catalog version.
    fn start_post_update_reconcile(&self) {
        if cfg!(test)
            || !crate::local_llm::needs_post_update_reconcile(
                &self.cfg,
                self.smoke_test,
                self.seasons_only,
            )
        {
            return;
        }
        let (cfg, tx) = (self.cfg.clone(), self.bg_tx.clone());
        std::thread::spawn(move || {
            let en = cfg.get_str("language", "de") == "en";
            match crate::local_llm::reconcile_installed_model(&cfg, Default::default(), |_| {}) {
                Ok(Some((plan, m))) => {
                    let msg = match plan {
                        crate::local_llm::ReconcilePlan::Downgrade { from, .. } if en => format!(
                            "Adjusted local AI for smoother replies: {} → {} 🐾",
                            from.label(),
                            m.label()
                        ),
                        crate::local_llm::ReconcilePlan::Downgrade { from, .. } => format!(
                            "Lokale KI für flüssige Antworten angepasst: {} → {} 🐾",
                            from.label(),
                            m.label()
                        ),
                        crate::local_llm::ReconcilePlan::Upgrade { from, .. } if en => format!(
                            "Upgraded local AI for your PC: {} → {} 🐾",
                            from.label(),
                            m.label()
                        ),
                        crate::local_llm::ReconcilePlan::Upgrade { from, .. } => format!(
                            "Lokale KI auf {} verbessert (vorher {}) 🐾",
                            m.label(),
                            from.label()
                        ),
                        crate::local_llm::ReconcilePlan::InstallBest(_) if en => {
                            format!("Ready! I’ll use {} on your PC 🐾", m.label())
                        }
                        crate::local_llm::ReconcilePlan::InstallBest(_) => {
                            format!("Fertig! Ich nutze jetzt {} auf deinem PC 🐾", m.label())
                        }
                    };
                    let _ = tx.send(BgResult::Brain(msg));
                }
                Ok(None) => {}
                Err(e) => log_line(&format!("post-update model reconcile skipped: {e}")),
            }
        });
    }

    /// Explicit on-demand local Vision ("Schau mal!") of the currently active window.
    pub(super) fn trigger_vision_look(&mut self) {
        if self.seasons_only || self.cat_fullscreen_hidden {
            return;
        }
        let en = i18n::lang() == "en";
        #[cfg(target_os = "windows")]
        let target = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
        #[cfg(not(target_os = "windows"))]
        let target = ();
        if !self.cfg.get_bool("ai.enabled", true) || !crate::local_llm::is_vision_ready(&self.cfg) {
            let model = crate::local_llm::selected_model(&self.cfg);
            let msg = if en {
                format!(
                    "👁 Vision isn’t ready yet ({}). Open Settings → AI Brain to pick a Vision-capable Gemma model and download mmproj.",
                    model.label()
                )
            } else {
                format!(
                    "👁 Vision ist noch nicht aktiv ({}). Wähle unter Einstellungen → KI-Gehirn ein Vision-fähiges Gemma-Modell und lade mmproj herunter.",
                    model.label()
                )
            };
            let (ax, ay) = self.pet.physics.head_anchor();
            self.bubble.show(&msg, ax, ay, Some(7.0));
            return;
        }
        let revision = self.store.mode_revision();
        if let Some((title, jpeg)) = crate::local_llm::capture_active_window(target) {
            self.dialogs.preview_vision(title, jpeg, revision);
        } else {
            let (ax, ay) = self.pet.physics.head_anchor();
            self.bubble.show(crate::dialogs::bi(
                "Keine sichere Aufnahme. Aktiviere das gewünschte Fenster und drücke Strg+Alt+V.",
                "Could not capture that window safely. Focus the window and press Ctrl+Alt+V.",
            ), ax, ay, Some(6.0));
        }
    }

    fn analyse_vision(&mut self, image: crate::dialogs::VisionApproval) {
        use base64::Engine;
        let revision = image.revision;
        if self.seasons_only || self.cat_fullscreen_hidden || revision != self.store.mode_revision()
            || !self.cfg.get_bool("ai.enabled", true) || !crate::local_llm::is_vision_ready(&self.cfg) {
            return;
        }
        let en = i18n::lang() == "en";
        let cfg_bg = self.cfg.clone();
        let store = Arc::clone(&self.store);
        let tx = self.bg_tx.clone();
        let (ax, ay) = self.pet.physics.head_anchor();
        self.bubble.show(
            if en { "👁 Looking at your image…" } else { "👁 Ich schaue mir dein Bild an…" },
            ax,
            ay,
            Some(30.0),
        );
        self.pet.physics.set_working(30.0);
        std::thread::spawn(move || {
            if revision != store.mode_revision() { return; }
            let jpeg = base64::engine::general_purpose::STANDARD.encode(&image.jpeg);
            let sys = if en {
                "You are a cute desktop pet. Briefly comment (1-2 friendly sentences, English) on what is visible in this screenshot."
            } else {
                "Du bist ein süßes Desktop-Haustier. Kommentiere kurz und freundlich (1-2 Sätze, Deutsch), was in diesem Screenshot zu sehen ist."
            };
            let prompt = if en { "Take a look! What do you see?" } else { "Schau mal! Was siehst du hier?" };
            let reply = match crate::local_llm::global_qwen_manager().chat_with_image(
                &cfg_bg, sys, prompt, &jpeg, 60.0, 140, || revision == store.mode_revision()
            ) {
                // Text in a screenshot cannot request desktop actions.
                Ok(r) => crate::context::extract_tools(&r).0.replace("[[", ""),
                Err(e) => format!("👁 {e}"),
            };
            let _ = tx.send(BgResult::ChatReply {
                revision,
                reply,
                save_epoch: None,
            });
        });
    }

    /// The one-shot request travels with the final onboarding click. Restarting
    /// DesktopCat can never replay a cancelled or interrupted download.
    fn start_first_benchmark(&self, requested: bool) {
        if cfg!(test) || !crate::local_llm::needs_first_benchmark(&self.cfg, requested, self.smoke_test, self.seasons_only) {
            return;
        }
        let (cfg, tx) = (self.cfg.clone(), self.bg_tx.clone());
        std::thread::spawn(move || {
            let en = cfg.get_str("language", "de") == "en";
            let _ = tx.send(BgResult::Brain(crate::dialogs::bi(
                "Ich teste lokale KI-Modelle. Unter Einstellungen → KI-Gehirn kannst du abbrechen.",
                "Testing local AI models. You can cancel in Settings → AI Brain.",
            ).into()));
            let result = crate::local_llm::run_full_benchmark(&cfg, Default::default(), |_| {});
            let _ = tx.send(BgResult::Brain(match result {
                Ok(m) if en => format!("Ready! I’ll use {} on your PC 🐾", m.label()),
                Ok(m) => format!("Fertig! Ich nutze jetzt {} auf deinem PC 🐾", m.label()),
                Err(_) if en => "AI setup stopped. You can try again in Settings → AI Brain.".into(),
                Err(_) => "KI-Einrichtung beendet. Du kannst sie unter Einstellungen → KI-Gehirn erneut starten.".into(),
            }));
        });
    }
}

#[cfg(not(target_os = "windows"))]
pub fn run_app(seasons_only: bool) {
    crate::desktop_unix::run_unix_app(seasons_only);
}

#[cfg(target_os = "windows")]
pub fn run_app(seasons_only: bool) {
    install_crash_handler();
    if std::env::args().any(|a| a == "--restore-theme") {
        let _ = LOG_PATH.set(data_dir().join("buddy.log"));
        let restored = crate::season_world::desktop_theme::restore_original_theme();
        log_line(&format!(
            "CLI --restore-theme executed (restored={restored}); exiting."
        ));
        return;
    }

    EXIT_REQUESTED.store(false, Ordering::SeqCst);
    enable_dpi_awareness();

    let smoke_test = std::env::var("DESKTOPCAT_SMOKE_TEST")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    let _ = LOG_PATH.set(data_dir().join("buddy.log"));
    log_line(&format!(
        "DesktopCat v{} starting (seasons_only={seasons_only}, smoke_test={smoke_test})",
        crate::version::VERSION
    ));
    if smoke_test {
        // Proves the release exe embedded the story content (include_str!), not just the tests.
        let b = crate::story::book();
        log_line(&format!(
            "story embedded: scenes={} puzzles={} letters={} secrets={} roles={}",
            b.scenes.len(),
            b.puzzles.len(),
            b.letters.len(),
            b.secrets.len(),
            b.roles.len()
        ));
    }

    #[cfg(target_os = "windows")]
    if !smoke_test {
        tray::install_shutdown_handlers();
    }

    #[cfg(target_os = "windows")]
    let _mutex = if smoke_test {
        None
    } else {
        tray::set_app_user_model_id(if seasons_only {
            "MochiSeasonsWorld"
        } else {
            "MochiDesktopBuddy"
        });
        let mname = if seasons_only {
            "MochiSeasonsOnlyMutex"
        } else {
            "MochiDesktopPetMutex"
        };
        let mut guard = tray::acquire_single_instance(mname);
        if guard.is_none() && std::env::var("DESKTOPCAT_AFTER_UPDATE").is_ok() {
            // Restarted by a delta update: the old process is still shutting down.
            for _ in 0..50 {
                std::thread::sleep(Duration::from_millis(200));
                guard = tray::acquire_single_instance(mname);
                if guard.is_some() {
                    break;
                }
            }
        }
        if guard.is_none() {
            log_line("Another instance is already running; exiting.");
            return;
        }
        guard
    };

    crate::updater::cleanup_after_delta();
    // Before anything opens the save. Another program may still hold a file: then the old one stays.
    let imported = if smoke_test { None } else { crate::transfer::apply_pending(&data_dir()) };
    let cfg = Config::load_default();
    if !smoke_test {
        run_migrations(&cfg);
    }
    i18n::set_language(&cfg.get_str("language", "de"));
    crate::theme::sync(&cfg); // popup menu + dialogs share the light/dark palette

    let store = Arc::new(MemoryStore::open_default().expect("open mochi.db"));
    if let Err(e) = store.select_game_profile(&cfg) {
        log_line(&format!("Cannot open the selected game profile: {e}"));
        return;
    }
    begin_session(&cfg, None);
    if !smoke_test && !seasons_only { crate::transfer::auto_backup(&cfg,&store); }
    // 7.0 life sim: Kylie is pet 1; catch up the absence (≤ 24 h) and greet with a summary.
    let mut game_notice = None;
    if !seasons_only {
        // A 6.x player already completed onboarding. Only the first new game
        // starts as an egg. ensure_kylie never changes an existing pet's age.
        if !cfg.get_bool("first_run_done", false) && crate::game::goals::mode(&cfg) == "story"
            && crate::game::pet(&store, 1).is_none()
        {
            cfg.set_bool("game.start_as_egg", true);
        }
        crate::game::ensure_kylie(&cfg, &store);
        crate::game::sync_kylie(&cfg, &store);
        if let Some(text) = timers::game_update(&store, &cfg, Local::now().timestamp() as f64, true) {
            game_notice = Some((Instant::now() + Duration::from_secs(6), text));
        }
        if let Some(result) = imported {
            log_line(&format!("save import: {result:?}"));
            game_notice = Some((Instant::now() + Duration::from_secs(3), crate::transfer::outcome(&result).into()));
        }
    }

    crate::sprites::custom::load_from_cfg(&cfg);
    crate::gfx::GPU_ENABLED.store(cfg.get_bool("gfx.gpu", true), Ordering::Relaxed);
    let anim_val = cfg.get_value("animations");
    let sprites = SpriteLibrary::load(&app_dir(), anim_val.as_ref());

    let char_id = cfg.get_str("pet.character", "cat_mochi");
    let scale = play::size_now(&cfg);
    let giant = play::giant_today(&cfg);
    let opacity = cfg.get_f64("pet.opacity", 1.0) as f32;
    let always_on_top = cfg.get_bool("pet.always_on_top", true);
    let multi_monitor = cfg.get_bool("pet.multi_monitor", false);
    let ghost_mode = cfg.get_bool("pet.ghost_mode", false);
    let saved_pos = match (
        cfg.get_value("pet.x").and_then(|v| v.as_i64()),
        cfg.get_value("pet.y").and_then(|v| v.as_i64()),
    ) {
        (Some(x), Some(y)) => Some((x as i32, y as i32)),
        _ => None,
    };

    let bed_pos = match (
        cfg.get_value("furniture.bed_x").and_then(|v| v.as_i64()),
        cfg.get_value("furniture.bed_y").and_then(|v| v.as_i64()),
    ) {
        (Some(x), Some(y)) => Some((x as i32, y as i32)),
        _ => None,
    };
    let bed_visible = cfg.get_bool("furniture.bed_visible", true);

    let companion_sprites = sprites.clone();
    let mut pet = PetWindow::new(
        &char_id,
        scale,
        opacity,
        always_on_top,
        multi_monitor,
        ghost_mode,
        saved_pos,
        sprites,
    );
    pet.worn = parse_worn(&cfg);
    pet.set_weather_accessories(compute_auto_accessories(&cfg, &pet.character_id, None));
    let app_bed_topmost = cfg.get_bool("furniture.always_on_top", false);
    let mut bed = BedWindow::new(bed_pos, bed_visible, app_bed_topmost);
    let mut yarn = YarnBallWindow::new(always_on_top);
    let mut laser = LaserPointerWindow::new(always_on_top);
    let bubble = SpeechBubble::new(always_on_top);
    let input_bar = InputBar::new(always_on_top);
    let icard = InteractionCard::new(always_on_top);
    let update_prompt = UpdatePrompt::new(always_on_top);
    let photo_flash = PhotoFlashOverlay::new();

    let mut sw_cfg = SeasonWorldConfig::from_config_value(&cfg.snapshot());
    if seasons_only {
        sw_cfg.mode = "world_only".to_string();
    }
    let season_world = SeasonWorldEngine::new(&sw_cfg, always_on_top);

    apply_visibility(seasons_only, &mut pet, &mut bed, &mut yarn, &mut laser, season_world.mode, &cfg);

    let tray_icon_pm = render_icon(
        32,
        if seasons_only {
            "animal_penguin"
        } else {
            &char_id
        },
    );
    let initial_tip = build_tray_tooltip(seasons_only, &cfg, season_world.mode, season_world.active_theme);
    #[cfg(target_os = "windows")]
    let tray_host = if smoke_test {
        None
    } else {
        Some(tray::TrayHost::new(&initial_tip, &tray_icon_pm))
    };

    let mut dialogs = DialogHost::new(cfg.clone(), Arc::clone(&store), seasons_only);
    if !smoke_test && !seasons_only && !cfg.get_bool("first_run_done", false) {
        dialogs.open(DialogPage::Onboarding);
    }

    let (bg_tx, bg_rx): (Sender<BgResult>, Receiver<BgResult>) = mpsc::channel();
    let pending_update: Option<(String, String, String, String, Vec<crate::updater::DeltaPatch>)> = None;
    let current_weather: Option<WeatherInfo> = None;

    let last_care_t = Instant::now();
    let last_friend_t = Instant::now();
    let last_full_t = Instant::now();
    let last_curious_t = Instant::now();
    let last_bedtime_t = Instant::now();
    let last_weather_t = crate::ago(Duration::from_secs(3590));
    let last_idle_unload_t = Instant::now();
    let last_update_check = crate::ago(Duration::from_secs(21590));
    let next_chatter_at = Instant::now() + Duration::from_secs(rand::thread_rng().gen_range(240..420));
    let last_bedtime_shown: Option<f64> = None;
    let paused_fullscreen = false;
    let last_theme_apply: Option<(ActiveTheme, bool, bool, Option<PathBuf>)> = None;
    let last_theme_check = crate::ago(Duration::from_secs(10));
    let cat_fullscreen_hidden = false;
    let bed_fullscreen_hidden = false;
    let running = true;
    let tick_count = 0usize;

    // 1ms timer resolution so frame pacing sleeps are accurate (default is 15.6ms → stutter).
    #[cfg(target_os = "windows")]
    unsafe {
        windows::Win32::Media::timeBeginPeriod(1);
    }
    let streaming_reply = false;
    // ponytail: hot-path writes (drag/scale) batch into one disk write per second.
    let cfg_dirty = false;
    let last_zorder_fix = Instant::now();
    let ctx_tracker = crate::context::ContextTracker::new();
    // Room furniture (#7), rebuilt whenever cfg "room.items" changes.
    let collectible = crate::windows::collectible::Collectible::new();
    // Extra pets (#9): cfg "pets.companions" = "char_id,char_id" (max 2).
    let companions_raw = String::from("?");
    let companions: Vec<PetWindow> = Vec::new();
    let companion_meet = Instant::now();
    let room_raw = String::new();
    let room: Vec<crate::windows::furniture::Furniture> = Vec::new();
    if !smoke_test && !cfg!(test) {
        register_global_hotkeys();
    }
    crate::season_world::surfaces::win_events::install();

    let mut sticky_notes = crate::windows::sticky_notes::StickyNotesManager::new(always_on_top);
    if !smoke_test && !seasons_only {
        sticky_notes.reload(&store);
    }

    let last_cfg_flush = Instant::now();
    let next_frame = Instant::now();
    let mut app = App {
        game_notice,
        visit_prop: None,
        explore: explore::Explore::new(),
        mischief: mischief::Mischief::new(),
        village: village::Village::new(always_on_top),
        review: review::Review::new(),
        dream: Default::default(),
        music_at: Instant::now(),
        invite_at: Instant::now(),
        play: play::Play::new(always_on_top),
        bubbles: crate::windows::minigames::BubbleGame::new(always_on_top),
        snowball: crate::windows::minigames::SnowballGame::new(always_on_top),
        sticky_notes,
        last_paw_pos: None,
        hand: keys::Hand::new(),
        last_music_dance: crate::ago(Duration::from_secs(30)),
        calm: (Instant::now(), false),
        giant,
        seasons_only, smoke_test, cfg, store, opacity, always_on_top, multi_monitor, companion_sprites, pet, bed, yarn, laser, bubble, input_bar, icard, update_prompt, photo_flash, season_world, tray_host, dialogs, pending_update, current_weather, last_care_t, last_friend_t, last_full_t, last_curious_t, last_bedtime_t, last_weather_t, last_idle_unload_t, last_update_check, next_chatter_at, last_bedtime_shown, paused_fullscreen, last_theme_apply, last_theme_check, cat_fullscreen_hidden, bed_fullscreen_hidden, running, tick_count, streaming_reply, cfg_dirty, last_zorder_fix, ctx_tracker, collectible, companions_raw, companions, companion_meet, room_raw, room, last_cfg_flush, mind: mind::Mind::new(),
        post_signal: crate::windows::post_signal::PostSignal::new(app_bed_topmost),
        last_story_t: Instant::now(), next_frame, bg_tx, bg_rx,
        raw_events: Vec::new(),
        win_actions: Vec::new(),
        sw_events: Vec::new(),
    };
    // One method per system (#21); order matters: input → actions → background → world → pets → timers.
    // For looking at a place on the real desktop with a test profile.
    if let Some(place) = std::env::var("DESKTOPCAT_GO").ok().filter(|_| std::env::var_os("DESKTOPCAT_TEST").is_some()).and_then(|m| village::parse_chat_intent(&m)) {
        app.village.go(&app.cfg, place);
    }
    if std::env::var_os("DESKTOPCAT_TEST").is_some() && std::env::var("DESKTOPCAT_GO").is_ok_and(|m| review::parse_chat_intent(&m)) {
        app.review.open(&app.cfg, &app.store);
    }
    app.start_post_update_reconcile();
    let mut pet_rev = app.cfg.get_i64("game.pet_rev", 0);
    let mut last_motion = Instant::now();
    while app.running && !EXIT_REQUESTED.load(Ordering::SeqCst) {
        app.handle_input();
        app.handle_tray_menu();
        app.handle_dialog_actions();
        app.handle_window_actions();
        app.handle_background_results();
        let revision = app.cfg.get_i64("game.pet_rev", 0);
        if revision != pet_rev {
            pet_rev = revision;
            // Refresh the new life stage immediately, retaining the hatch animation.
            app.pet.game_refresh = Some(crate::ago(Duration::from_secs(61)));
        }
        app.season_world.set_indoors(!app.seasons_only && app.season_world.mode.shows_cat() && if app.village.is_on() { app.village.indoors() } else { crate::windows::house::indoors(&app.cfg) });
        app.tick_world();
        app.tick_pets();
        app.tick_timers();
        app.tick_mind();
        app.tick_story();
        app.tick_cozy();
        if let Some(score) = app.bubbles.tick() {
            let (ax, ay) = app.pet.physics.head_anchor();
            let msg = if i18n::lang() == "en" {
                format!("🫧 Bubble round over! You popped {score} bubbles! 🎉")
            } else {
                format!("🫧 Seifenblasen-Runde vorbei! Du hast {score} Blasen zerplatzt! 🎉")
            };
            if !app.cat_fullscreen_hidden && !app.seasons_only {
                app.bubble.show(&msg, ax, ay, Some(6.0));
                app.pet.physics.set_reaction(PetState::Success, 2.4);
            }
        }
        if app.snowball.active {
            let sz = app.pet.physics.window_size() as f32;
            let caught = app.snowball.tick(
                app.pet.physics.x + sz * 0.5,
                app.pet.physics.y + sz * 0.5,
                sz * 0.36,
            );
            if caught {
                let _ = app.store.increment_stat("snowballs_caught", 1);
                let _ = add_friendship_points(&app.store, "play", None);
                play_sound("snow_crunch", Some(&app.cfg));
                app.pet.physics.set_reaction(PetState::Success, 1.4);
            }
        }

        // Steady pacing (60 FPS, less in eco mode and at rest): sleep only the remainder of this frame.
        app.hand.tick();
        if crate::power::eco() {
            let now = Instant::now();
            if !app.raw_events.is_empty()
                || app.pet.animating(now) || app.companions.iter().any(|c| c.animating(now))
                || app.laser.active || app.snowball.active || app.bubbles.is_active()
                || app.play.busy() || app.mischief.busy() || app.review.is_on() || app.village.is_on()
                || (app.yarn.visible_enabled && (app.yarn.is_held() || app.yarn.vx.abs() + app.yarn.vy.abs() > 0.1))
            {
                last_motion = now;
            }
            crate::power::set_inactive_for(now.duration_since(last_motion));
        }
        app.next_frame += crate::power::frame();
        let now = Instant::now();
        if app.next_frame > now {
            if crate::power::wait(app.next_frame - now) {
                // Input arrived early. Start the new frame now, not at the old deadline.
                app.next_frame = Instant::now();
                last_motion = app.next_frame;
                crate::power::set_inactive_for(Duration::ZERO);
            }
        } else {
            app.next_frame = now; // fell behind; don't try to catch up with a burst
        }
    }
    let App { cfg, cfg_dirty, mut dialogs, tray_host, smoke_test, .. } = app;
    if cfg_dirty {
        cfg.save();
    }

    // Graceful shutdown
    let _ = Local::now().hour();
    let _ = points_per_event("chat");
    if !smoke_test {
        let restored = crate::season_world::desktop_theme::restore_applied_theme_if_needed(false);
        log_line(&format!(
            "Auto-reset Windows desktop theme on exit (restored={restored})."
        ));
    }
    // stop() can block while a chat request holds the server lock: give it 1s max.
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        global_qwen_manager().stop();
        let _ = stop_tx.send(());
    });
    let _ = stop_rx.recv_timeout(Duration::from_secs(1));
    flush_care(&cfg);
    cfg.save();
    dialogs.shutdown();
    #[cfg(target_os = "windows")]
    drop(tray_host);
    log_line("DesktopCat shut down cleanly.");
    // Never hang on exit: windows/render workers/background threads die with the process.
    std::process::exit(0);
}

