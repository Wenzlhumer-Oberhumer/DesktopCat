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
    all_monitors, cursor_pos, drain_events, enable_dpi_awareness, open_path_or_url, pump_messages, register_chat_hotkey, take_hotkey,
    virtual_screen_rect, MonitorRect,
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
use crate::sound::{play_sound, play_wav_bytes};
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

#[cfg(target_os = "windows")]
mod tray;

enum BgResult {
    ChatReply { reply: String, user_msg: String },
    /// Streaming text-so-far of the reply currently being generated.
    ChatPartial(String),
    Weather(Option<WeatherInfo>),
    UpdateCheck(UpdateCheckResult),
    UpdateProgress(f32),
    /// A better-fitting local Qwen model finished installing in the background.
    ModelInstalled(String),
    UpdateReady(PathBuf),
    UpdateError(String),
}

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
        let guard = tray::acquire_single_instance(mname);
        if guard.is_none() {
            log_line("Another instance is already running; exiting.");
            return;
        }
        guard
    };

    let cfg = Config::load_default();
    if !smoke_test {
        run_migrations(&cfg);
    }
    i18n::set_language(&cfg.get_str("language", "de"));

    let store = Arc::new(MemoryStore::open_default().expect("open mochi.db"));
    begin_session(&cfg, None);

    crate::sprites::custom::load_from_cfg(&cfg);
    let anim_val = cfg.get_value("animations");
    let sprites = SpriteLibrary::load(&app_dir(), anim_val.as_ref());

    let char_id = cfg.get_str("pet.character", "cat_mochi");
    let scale = cfg.get_f64("pet.scale", 1.0) as f32;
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
    let mut bed = BedWindow::new(bed_pos, bed_visible, cfg.get_bool("furniture.always_on_top", false));
    let mut yarn = YarnBallWindow::new(always_on_top);
    let mut laser = LaserPointerWindow::new(always_on_top);
    let mut bubble = SpeechBubble::new(always_on_top);
    let mut input_bar = InputBar::new(always_on_top);
    let mut icard = InteractionCard::new(always_on_top);
    let mut update_prompt = UpdatePrompt::new(always_on_top);
    let mut photo_flash = PhotoFlashOverlay::new();

    let mut sw_cfg = SeasonWorldConfig::from_config_value(&cfg.snapshot());
    if seasons_only {
        sw_cfg.mode = "world_only".to_string();
    }
    let mut season_world = SeasonWorldEngine::new(&sw_cfg, always_on_top);

    let apply_visibility = |pet: &mut PetWindow, bed: &mut BedWindow, yarn: &mut YarnBallWindow, laser: &mut LaserPointerWindow, world_mode: WorldMode, cfg: &Config| {
        let show_cat = !seasons_only && world_mode.shows_cat();
        pet.set_visible(show_cat);
        bed.set_visible(show_cat && cfg.get_bool("furniture.bed_visible", true));
        if !show_cat {
            yarn.hide();
            laser.stop();
        }
    };
    apply_visibility(&mut pet, &mut bed, &mut yarn, &mut laser, season_world.mode, &cfg);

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
    let mut tray_host = if smoke_test {
        None
    } else {
        Some(tray::TrayHost::new(&initial_tip, &tray_icon_pm))
    };

    let mut dialogs = DialogHost::new(cfg.clone(), Arc::clone(&store), seasons_only);
    if !smoke_test && !seasons_only && !cfg.get_bool("first_run_done", false) {
        dialogs.open(DialogPage::Onboarding);
    }

    let (bg_tx, bg_rx): (Sender<BgResult>, Receiver<BgResult>) = mpsc::channel();
    let mut chat_history: Vec<(String, String)> =
        if cfg.get_bool("privacy.consent_given", false) && cfg.get_bool("privacy.use_history", true) {
            store.recent_messages(8)
        } else {
            Vec::new()
        };
    let mut pending_update: Option<(String, String, String, String)> = None;
    let mut current_weather: Option<WeatherInfo> = None;

    let mut last_care_t = Instant::now();
    let mut last_friend_t = Instant::now();
    let mut last_full_t = Instant::now();
    let mut last_curious_t = Instant::now();
    let mut last_bedtime_t = Instant::now();
    let mut last_weather_t = Instant::now() - Duration::from_secs(3590);
    let mut last_idle_unload_t = Instant::now();
    let mut last_update_check = Instant::now() - Duration::from_secs(21590);
    let mut next_chatter_at = Instant::now() + Duration::from_secs(rand::thread_rng().gen_range(240..420));
    let mut last_bedtime_shown: Option<f64> = None;
    let mut paused_fullscreen = false;
    let mut last_theme_apply: Option<(ActiveTheme, bool, bool)> = None;
    let mut last_theme_check = Instant::now() - Duration::from_secs(10);
    let mut cat_fullscreen_hidden = false;
    let mut bed_fullscreen_hidden = false;
    let mut running = true;
    let mut tick_count = 0usize;

    // 1ms timer resolution so frame pacing sleeps are accurate (default is 15.6ms → stutter).
    #[cfg(target_os = "windows")]
    unsafe {
        windows::Win32::Media::timeBeginPeriod(1);
    }
    let frame = Duration::from_micros(16_667);
    let mut streaming_reply = false;
    // ponytail: hot-path writes (drag/scale) batch into one disk write per second.
    let mut cfg_dirty = false;
    let mut last_zorder_fix = Instant::now();
    let mut ctx_tracker = crate::context::ContextTracker::new();
    // Room furniture (#7), rebuilt whenever cfg "room.items" changes.
    let mut collectible = crate::windows::collectible::Collectible::new();
    // Extra pets (#9): cfg "pets.companions" = "char_id,char_id" (max 2).
    let mut companions_raw = String::from("?");
    let mut companions: Vec<PetWindow> = Vec::new();
    let mut companion_meet = Instant::now();
    let mut room_raw = String::new();
    let mut room: Vec<crate::windows::furniture::Furniture> = Vec::new();
    register_chat_hotkey(); // Ctrl+Alt+C opens the chat (#15)
    crate::season_world::surfaces::win_events::install();
    // ponytail: AI reminders live in memory only (lost on restart); persist if users rely on long timers.
    let mut reminders: Vec<(Instant, String)> = Vec::new();

    // Install/upgrade the Qwen model that fits this PC (4B or 9B) silently in the background.
    if !smoke_test
        && !seasons_only
        && cfg.get_bool("ai.enabled", true)
        && cfg.get_str("ai.provider", "local_qwen") == "local_qwen"
    {
        let cfg_bg = cfg.clone();
        let tx = bg_tx.clone();
        std::thread::spawn(move || {
            let before = crate::local_llm::find_local_gguf(&cfg_bg);
            let want = crate::local_llm::recommended_qwen_size();
            log_line(&format!("Qwen auto-select: {}", want.label()));
            let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            match crate::local_llm::download_runtime_and_model(&cfg_bg, cancel, |_| {}) {
                Ok(p) if before.as_ref() != Some(&p) => {
                    let _ = tx.send(BgResult::ModelInstalled(want.label().to_string()));
                }
                Ok(_) => {}
                Err(e) => log_line(&format!("Qwen auto-install failed: {e}")),
            }
        });
    }
    let mut last_cfg_flush = Instant::now();
    let mut next_frame = Instant::now();
    while running && !EXIT_REQUESTED.load(Ordering::SeqCst) {
        pump_messages();
        if take_hotkey() {
            { global_qwen_manager().prewarm(&cfg); dialogs.open(DialogPage::Chat) };
        }
        let raw_events = drain_events();
        let mut win_actions: Vec<WindowAction> = Vec::new();
        let mut sw_events: Vec<SeasonWorldEvent> = Vec::new();

        for ev in &raw_events {
            if !seasons_only && season_world.mode.shows_cat() {
                pet.handle_event(ev, &mut win_actions);
                bed.handle_event(ev, &mut win_actions);
                yarn.handle_event(ev);
                bubble.handle_event(ev, &mut win_actions);
                input_bar.handle_event(ev, &mut win_actions);
                icard.handle_event(ev, &mut win_actions);
                update_prompt.handle_event(ev, &mut win_actions);
                if let Some(theme) = collectible.handle_event(ev) {
                    let (id, de, en) = crate::windows::collectible::item_for(theme);
                    let n = store.increment_stat(&format!("collect:{id}"), 1);
                    store.increment_stat("treats", 3);
                    let _ = crate::quests::record(&store, "collect");
                    play_sound("meow", Some(&cfg));
                    let (ax, ay) = pet.physics.head_anchor();
                    let name = if i18n::lang() == "en" { en } else { de };
                    let msg = if i18n::lang() == "en" {
                        format!("✨ Caught a {name}! (+3🍪, collection: {n})")
                    } else {
                        format!("✨ {name} gefangen! (+3🍪, Sammlung: {n})")
                    };
                    bubble.show(&msg, ax, ay, Some(5.0));
                }
                for c in &mut companions {
                    let mut ignored = Vec::new(); // companions are drag-only; clicks stay with the main pet
                    c.handle_event(ev, &mut ignored);
                }
                let mut moved = false;
                for f in &mut room {
                    moved |= f.handle_event(ev);
                }
                if moved {
                    room_raw = crate::windows::furniture::serialize(&room);
                    cfg.set_str("room.items", &room_raw);
                    cfg_dirty = true;
                }
            }
            season_world.handle_event(ev, &mut sw_events);
        }

        // Tray clicks & pet right-click native popup menu
        let mut pending_menu_at: Option<(i32, i32)> = None;
        for a in &win_actions {
            if let WindowAction::OpenContextMenu { screen_x, screen_y } = a {
                pending_menu_at = Some((*screen_x, *screen_y));
            }
        }
        #[cfg(target_os = "windows")]
        if let Some(ref mut th) = tray_host {
            for sig in th.drain_signals() {
                match sig {
                    tray::TraySignal::DoubleClick => {
                        if seasons_only {
                            dialogs.open(DialogPage::SeasonHub);
                        } else {
                            dialogs.open(DialogPage::CharacterTree);
                        }
                    }
                    tray::TraySignal::OpenMenu => {
                        pending_menu_at = Some(cursor_pos());
                    }
                }
            }
            if let Some((cx, cy)) = pending_menu_at {
                        let sw = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                        let wm = if seasons_only { "world_only" } else { sw.mode.as_str() };
                        if let Some(cmd) = th.popup_menu(
                            cx,
                            cy,
                            seasons_only,
                            pet.physics.sleep_override,
                            pet.ghost_mode,
                            bed.visible_enabled,
                            wm,
                            &sw.theme,
                            sw.particles,
                            sw.string_lights,
                            sw.window_ledges,
                            sw.patrol_clearer,
                            sw.interactive_props,
                            sw.desktop_wallpaper,
                            sw.windows_colors,
                        ) {
                            match cmd {
                                tray::MenuCmd::Feed => {
                                    let (stats, _) = feed_pet(&cfg, Some(&store));
                                    bed.set_hunger(stats.hunger as f32);
                                    pet.physics.care_avg = ((stats.hunger + stats.happiness) as f32) * 0.5;
                                    pet.physics.set_reaction(PetState::Success, 2.5);
                                    play_sound("chomp", Some(&cfg));
                                }
                                tray::MenuCmd::Play => {
                                    pet.physics.set_reaction(PetState::Dance, 2.5);
                                    play_sound("purr", Some(&cfg));
                                }
                                tray::MenuCmd::Yarn => {
                                    yarn.spawn_near(
                                        pet.physics.x,
                                        pet.physics.y,
                                        pet.physics.window_size(),
                                    );
                                }
                                tray::MenuCmd::Laser => {
                                    laser.start(pet.physics.x, pet.physics.y);
                                }
                                tray::MenuCmd::Photo => {
                                    let cid = pet.character_id.clone();
                                    let pet_name = cfg.get_str("pet.name", "Kylie");
                                    if let Some((path, crop)) = save_polaroid(
                                        pet.physics.x.round() as i32,
                                        pet.physics.y.round() as i32,
                                        pet.physics.window_size(),
                                        pet.physics.window_size(),
                                        &format!("{pet_name} 🐾 ({cid})"),
                                        &pictures_dir(),
                                    ) {
                                        play_wav_bytes(&shutter_wav());
                                        photo_flash.trigger(crop);
                                        if let Some(s) = path.to_str() {
                                            open_path_or_url(s);
                                        }
                                    }
                                }
                                tray::MenuCmd::ToggleSleep => {
                                    let next = !pet.physics.sleep_override;
                                    pet.physics.set_sleep_override(next);
                                }
                                tray::MenuCmd::ToggleGhost => {
                                    let next = !pet.ghost_mode;
                                    pet.set_ghost_mode(next);
                                    cfg.set_bool("pet.ghost_mode", next);
                                    cfg.save();
                                }
                                tray::MenuCmd::ToggleBed => {
                                    let next = !bed.visible_enabled;
                                    cfg.set_bool("furniture.bed_visible", next);
                                    cfg.save();
                                    bed.set_visible(next && season_world.mode.shows_cat());
                                    if bed_fullscreen_hidden {
                                        bed.win.hide();
                                    }
                                }
                                tray::MenuCmd::OpenTree => dialogs.open(DialogPage::CharacterTree),
                                tray::MenuCmd::OpenFriendship => dialogs.open(DialogPage::Friendship),
                                tray::MenuCmd::OpenSnooze => dialogs.open(DialogPage::Snooze),
                                tray::MenuCmd::OpenSettings => dialogs.open(DialogPage::Settings),
                                tray::MenuCmd::CheckUpdate => {
                                    let tx = bg_tx.clone();
                                    let cfg_beta = cfg.get_bool("update.beta", false);
                                    std::thread::spawn(move || {
                                        let _ = tx.send(BgResult::UpdateCheck(check_latest_release(None, cfg_beta)));
                                    });
                                }
                                tray::MenuCmd::Quit => running = false,
                                tray::MenuCmd::OpenChat => { global_qwen_manager().prewarm(&cfg); dialogs.open(DialogPage::Chat) },
                                tray::MenuCmd::SetWorldMode(m) if !seasons_only => {
                                    cfg.set_str("season_world.mode", m);
                                    cfg.save();
                                    let swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                                    season_world.apply_config(&swc, pet.always_on_top);
                                    apply_visibility(&mut pet, &mut bed, &mut yarn, &mut laser, season_world.mode, &cfg);
                                    if bed_fullscreen_hidden {
                                        bed.win.hide();
                                    }
                                    last_theme_check = Instant::now() - Duration::from_secs(10);
                                    let tip_now = build_tray_tooltip(seasons_only, &cfg, season_world.mode, season_world.active_theme);
                                    th.add_or_update(&tip_now);
                                }
                                tray::MenuCmd::SetWorldMode(_) => {}
                                tray::MenuCmd::SetTheme(th_key) => {
                                    cfg.set_str("season_world.theme", th_key);
                                    cfg.save();
                                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                                    if seasons_only {
                                        swc.mode = "world_only".to_string();
                                    }
                                    season_world.apply_config(&swc, pet.always_on_top);
                                    last_theme_check = Instant::now() - Duration::from_secs(10);
                                    let tip_now = build_tray_tooltip(seasons_only, &cfg, season_world.mode, season_world.active_theme);
                                    th.add_or_update(&tip_now);
                                }
                                tray::MenuCmd::ToggleParticles => {
                                    cfg.set_bool("season_world.particles", !sw.particles);
                                    cfg.save();
                                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                                    if seasons_only { swc.mode = "world_only".to_string(); }
                                    season_world.apply_config(&swc, pet.always_on_top);
                                }
                                tray::MenuCmd::ToggleLights => {
                                    cfg.set_bool("season_world.window_lights", !sw.string_lights);
                                    cfg.save();
                                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                                    if seasons_only { swc.mode = "world_only".to_string(); }
                                    season_world.apply_config(&swc, pet.always_on_top);
                                }
                                tray::MenuCmd::TogglePileup => {
                                    cfg.set_bool("season_world.snow_pileup", !sw.window_ledges);
                                    cfg.save();
                                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                                    if seasons_only { swc.mode = "world_only".to_string(); }
                                    season_world.apply_config(&swc, pet.always_on_top);
                                }
                                tray::MenuCmd::TogglePatrol => {
                                    cfg.set_bool("season_world.patrol_events", !sw.patrol_clearer);
                                    cfg.save();
                                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                                    if seasons_only { swc.mode = "world_only".to_string(); }
                                    season_world.apply_config(&swc, pet.always_on_top);
                                }
                                tray::MenuCmd::ToggleProps => {
                                    cfg.set_bool("season_world.interactive_props", !sw.interactive_props);
                                    cfg.save();
                                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                                    if seasons_only { swc.mode = "world_only".to_string(); }
                                    season_world.apply_config(&swc, pet.always_on_top);
                                }
                                tray::MenuCmd::ToggleWallpaper => {
                                    cfg.set_bool("season_world.desktop_wallpaper", !sw.desktop_wallpaper);
                                    cfg.save();
                                    last_theme_check = Instant::now() - Duration::from_secs(10);
                                }
                                tray::MenuCmd::ToggleWinColors => {
                                    cfg.set_bool("season_world.windows_colors", !sw.windows_colors);
                                    cfg.save();
                                    last_theme_check = Instant::now() - Duration::from_secs(10);
                                }
                                tray::MenuCmd::OpenSeasonHub => dialogs.open(DialogPage::SeasonHub),
                                tray::MenuCmd::TriggerSeasonEvent => {
                                    sw_events.push(season_world.trigger_special_event());
                                }
                                tray::MenuCmd::SpawnSeasonProp => season_world.spawn_prop(),
                                tray::MenuCmd::ClearSeasonLedges => season_world.clear_ledges(),
                                tray::MenuCmd::RestoreDesktopTheme => {
                                    cfg.set_bool("season_world.desktop_wallpaper", false);
                                    cfg.set_bool("season_world.windows_colors", false);
                                    cfg.save();
                                    last_theme_apply = None;
                                    std::thread::spawn(|| {
                                        let _ = crate::season_world::desktop_theme::restore_original_theme();
                                    });
                                }
                                tray::MenuCmd::AiRiddle | tray::MenuCmd::AiStory | tray::MenuCmd::AiBoost => {
                                    let kind = match cmd {
                                        tray::MenuCmd::AiRiddle => "riddle",
                                        tray::MenuCmd::AiStory => "story",
                                        _ => "boost",
                                    };
                                    win_actions.push(WindowAction::SendChat(crate::chat::special_ai_prompt(
                                        kind,
                                        &i18n::lang(),
                                    )));
                                }
                            }
                        }
                    }
        }

        // Dialog actions from background egui thread
        for d_act in dialogs.drain_actions() {
            match d_act {
                DialogAction::SendChat(msg) => win_actions.push(WindowAction::SendChat(msg)),
                DialogAction::ConfigChanged | DialogAction::OnboardingFinished => {
                    let cid = cfg.get_str("pet.character", "cat_mochi");
                    let char_changed = cid != pet.character_id;
                    if char_changed {
                        pet.character_id = cid.clone();
                    }
                    pet.worn = parse_worn(&cfg);
                    pet.set_weather_accessories(compute_auto_accessories(
                        &cfg,
                        &pet.character_id,
                        current_weather.as_ref(),
                    ));
                    pet.physics.scale = (cfg.get_f64("pet.scale", 1.0) as f32).clamp(0.5, 3.0);
                    pet.opacity = (cfg.get_f64("pet.opacity", 1.0) as f32).clamp(0.3, 1.0);
                    pet.set_topmost(cfg.get_bool("pet.always_on_top", true));
                    pet.multi_monitor = cfg.get_bool("pet.multi_monitor", false);
                    bubble.set_topmost(pet.always_on_top);
                    input_bar.set_topmost(pet.always_on_top);
                    icard.set_topmost(pet.always_on_top);
                    update_prompt.set_topmost(pet.always_on_top);
                    yarn.set_topmost(pet.always_on_top);
                    laser.set_topmost(pet.always_on_top);
                    #[cfg(target_os = "windows")]
                    if let Some(ref mut th) = tray_host {
                        let tip_now = build_tray_tooltip(
                            seasons_only,
                            &cfg,
                            season_world.mode,
                            season_world.active_theme,
                        );
                        if char_changed && !seasons_only {
                            let ic = render_icon(32, &cid);
                            th.update_icon(&tip_now, &ic);
                        } else {
                            th.add_or_update(&tip_now);
                        }
                    }
                }
                DialogAction::CharacterSelected(cid) => {
                    pet.character_id = cid.clone();
                    pet.set_weather_accessories(compute_auto_accessories(
                        &cfg,
                        &pet.character_id,
                        current_weather.as_ref(),
                    ));
                    #[cfg(target_os = "windows")]
                    if let Some(ref mut th) = tray_host {
                        let tip_now = build_tray_tooltip(
                            seasons_only,
                            &cfg,
                            season_world.mode,
                            season_world.active_theme,
                        );
                        let ic = render_icon(32, &cid);
                        th.update_icon(&tip_now, &ic);
                    }
                }
                DialogAction::ToggleBed(show) => {
                    bed.set_visible(show && !seasons_only && season_world.mode.shows_cat());
                    if bed_fullscreen_hidden {
                        bed.win.hide();
                    }
                }
                DialogAction::SpawnYarn => {
                    if !seasons_only && season_world.mode.shows_cat() && !cat_fullscreen_hidden {
                        yarn.spawn_near(pet.physics.x, pet.physics.y, pet.physics.window_size());
                    }
                }
                DialogAction::SeasonChanged => {
                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                    if seasons_only {
                        swc.mode = "world_only".to_string();
                    }
                    season_world.apply_config(&swc, pet.always_on_top);
                    apply_visibility(&mut pet, &mut bed, &mut yarn, &mut laser, season_world.mode, &cfg);
                    if bed_fullscreen_hidden {
                        bed.win.hide();
                    }
                    last_theme_check = Instant::now() - Duration::from_secs(10);
                    #[cfg(target_os = "windows")]
                    if let Some(ref mut th) = tray_host {
                        let tip_now = build_tray_tooltip(
                            seasons_only,
                            &cfg,
                            season_world.mode,
                            season_world.active_theme,
                        );
                        th.add_or_update(&tip_now);
                    }
                }
                DialogAction::TriggerSeasonEvent => {
                    sw_events.push(season_world.trigger_special_event());
                }
                DialogAction::SpawnSeasonProp => season_world.spawn_prop(),
                DialogAction::ClearSeasonLedges => season_world.clear_ledges(),
                DialogAction::SnoozeMinutes(mins) => {
                    if mins == 0 {
                        cfg.set_f64("daily.interaction_pause_until", 0.0);
                        pet.physics.set_sleep_override(false);
                    } else {
                        let until = Local::now().timestamp() as f64 + (mins as f64) * 60.0;
                        cfg.set_f64("daily.interaction_pause_until", until);
                        pet.physics.set_sleep_override(true);
                    }
                    cfg.save();
                }
                DialogAction::WipeAllMemory => {
                    store.wipe_everything();
                }
                DialogAction::FeedPet => {
                    let (stats, _) = feed_pet(&cfg, Some(&store));
                    bed.set_hunger(stats.hunger as f32);
                    pet.physics.care_avg = ((stats.hunger + stats.happiness) as f32) * 0.5;
                    pet.physics.set_reaction(PetState::Success, 2.5);
                    play_sound("chomp", Some(&cfg));
                }
                DialogAction::PlayWithPet => {
                    pet.physics.set_reaction(PetState::Dance, 2.8);
                    play_sound("meow_purr", Some(&cfg));
                    let _ = add_friendship_points(&store, "play", None);
                }
            }
        }

        // Handle UI window actions
        for act in win_actions.drain(..) {
            match act {
                WindowAction::OpenContextMenu { .. } => {}
                WindowAction::Petted => {
                    let stats = pet_pet(&cfg);
                    pet.physics.care_avg = ((stats.hunger + stats.happiness) as f32) * 0.5;
                    play_sound("purr", Some(&cfg));
                    let _ = add_friendship_points(&store, "bubble", None);
                }
                // Single click = quick chat in the speech bubble.
                WindowAction::ClickedCat => {
                    if !cat_fullscreen_hidden {
                        let (ax, ay) = pet.physics.head_anchor();
                        let ph = if i18n::lang() == "en" {
                            "Message your companion..."
                        } else {
                            "Schreib mir etwas..."
                        };
                        input_bar.open(ax, ay, ph);
                    }
                }
                // Double-click = big chat window (local Qwen 3.5 4B); replies also show in the bubble.
                WindowAction::DoubleClickedCat => {
                    play_sound("meow_purr", Some(&cfg));
                    { global_qwen_manager().prewarm(&cfg); dialogs.open(DialogPage::Chat) };
                }
                WindowAction::ScaleChanged(s) => {
                    cfg.set_f64("pet.scale", s as f64);
                    cfg_dirty = true; // flushed ≤1s later / on exit
                }
                WindowAction::MovedCat(x, y) => {
                    cfg.set_i64("pet.x", x as i64);
                    cfg.set_i64("pet.y", y as i64);
                    cfg_dirty = true; // flushed ≤1s later / on exit
                }
                WindowAction::SaveBedPos(x, y) => {
                    cfg.set_i64("furniture.bed_x", x as i64);
                    cfg.set_i64("furniture.bed_y", y as i64);
                    cfg_dirty = true; // flushed ≤1s later / on exit
                }
                WindowAction::ClickedBed => {
                    let (stats, _) = feed_pet(&cfg, Some(&store));
                    bed.set_hunger(stats.hunger as f32);
                    pet.physics.set_reaction(PetState::Success, 2.2);
                    play_sound("chomp", Some(&cfg));
                }
                WindowAction::YarnKicked => {
                    pet.physics.set_reaction(PetState::Success, 1.4);
                    play_sound("squeak", Some(&cfg));
                    let _ = store.increment_stat("yarn_catches", 1);
                    let _ = add_friendship_points(&store, "yarn", None);
                }
                WindowAction::LaserPounced => {
                    pet.physics.set_reaction(PetState::Success, 1.1);
                    play_sound("pop", Some(&cfg));
                    let _ = add_friendship_points(&store, "play", None);
                }
                WindowAction::LaserFinished => {}
                WindowAction::SendChat(user_msg) => {
                    dialogs.push_chat_user(&user_msg);
                    let _ = add_friendship_points(&store, "chat", None);
                    pet.physics.set_working(35.0);
                    if !cat_fullscreen_hidden {
                        let (ax, ay) = pet.physics.head_anchor();
                        bubble.show("💭 …", ax, ay, Some(60.0));
                    }
                    if !cat_fullscreen_hidden
                        && cfg.get_str("ai.provider", "local_qwen") == "local_qwen"
                        && global_qwen_manager().status(&cfg) == LocalStatus::ReadyStopped
                    {
                        let (ax, ay) = pet.physics.head_anchor();
                        let wake_msg = if i18n::lang() == "en" {
                            "🧠 Waking up local Qwen 3.5 4B... One moment! 🐾"
                        } else {
                            "🧠 Wecke lokales Qwen 3.5 4B auf... Einen Moment! 🐾"
                        };
                        bubble.show(wake_msg, ax, ay, Some(30.0));
                    }
                    let cfg_bg = cfg.clone();
                    let char_bg = pet.character_id.clone();
                    let hist_bg = if cfg.get_bool("privacy.consent_given", false)
                        && cfg.get_bool("privacy.use_history", true)
                    {
                        chat_history.clone()
                    } else {
                        Vec::new()
                    };
                    let facts_bg: Vec<String> = if cfg.get_bool("privacy.consent_given", false)
                        && cfg.get_bool("privacy.remember", true)
                    {
                        store.relevant_facts(&user_msg, 10)
                    } else {
                        Vec::new()
                    };
                    let care_bg = Some(get_care_stats(&cfg));
                    let season_lbl = if let Some(ref w) = current_weather {
                        format!("{:?} ({})", season_world.active_theme, w.desc)
                    } else {
                        format!("{:?}", season_world.active_theme)
                    };
                    let tx = bg_tx.clone();
                    let msg_clone = user_msg.clone();
                    let mut ctx_line = if cfg.get_bool("context.enabled", true) {
                        ctx_tracker.prompt_line(i18n::lang() == "en")
                    } else {
                        String::new()
                    };
                    // Personality drift (#5): long absence -> missed the user, a bit pouty.
                    let now_s = chrono::Local::now().timestamp() as f64;
                    if let Some((ts, _, _)) = store.recent_message_log(1).first() {
                        if now_s - ts > 2.0 * 86400.0 {
                            ctx_line.push_str(if i18n::lang() == "en" {
                                " You haven't talked in days: you missed them and are a tiny bit pouty, then happy."
                            } else {
                                " Ihr habt tagelang nicht geredet: du hast den Nutzer vermisst, bist kurz ein bisschen beleidigt, dann glücklich."
                            });
                        }
                    }
                    if cfg.get_bool("privacy.consent_given", false)
                        && cfg.get_bool("privacy.save_chats", true)
                    {
                        store.add_message("user", &user_msg, &pet.character_id);
                    }
                    if cfg.get_bool("privacy.consent_given", false)
                        && cfg.get_bool("privacy.remember", true)
                    {
                        if let Some(fact) = crate::chat::extract_memory_fact(&user_msg) {
                            store.add_fact(&fact, None, "fact");
                        }
                    }
                    std::thread::spawn(move || {
                        let meta = chat_meta_for(&char_bg, &cfg_bg);
                        let user_name = cfg_bg.get_str("pet.user_name", "Boss");
                        let tx_part = tx.clone();
                        let mut on_partial = |t: &str| {
                            let _ = tx_part.send(BgResult::ChatPartial(t.to_string()));
                        };
                        let (reply, _) = ask_chat_reply(
                            &cfg_bg,
                            &meta,
                            &user_name,
                            &msg_clone,
                            &hist_bg,
                            &facts_bg,
                            care_bg,
                            Some(&season_lbl),
                            Some(&mut on_partial),
                            &ctx_line,
                        );
                        let _ = tx.send(BgResult::ChatReply {
                            reply,
                            user_msg: msg_clone,
                        });
                    });
                }
                WindowAction::SubmitInteraction {
                    kind: _,
                    question_key: _,
                    question_text,
                    answer,
                } => {
                    if cfg.get_bool("privacy.consent_given", false)
                        && cfg.get_bool("privacy.remember", true)
                    {
                        store.add_fact(&format!("{question_text} → {answer}"), None, "fact");
                    }
                    let _ = add_friendship_points(&store, "curious", None);
                    pet.physics.set_reaction(PetState::Success, 2.5);
                    play_sound("chirp", Some(&cfg));
                    if !cat_fullscreen_hidden {
                        let (ax, ay) = pet.physics.head_anchor();
                        let thanks = if i18n::lang() == "en" {
                            "Thanks! I'll remember that 💖"
                        } else {
                            "Danke! Das merke ich mir 💖"
                        };
                        bubble.show(thanks, ax, ay, Some(4.5));
                    }
                }
                WindowAction::PauseInteractions1h => {
                    let until = Local::now().timestamp() as f64 + 3600.0;
                    cfg.set_f64("daily.interaction_pause_until", until);
                    cfg.save();
                }
                WindowAction::DismissInteraction | WindowAction::DismissSpeech => {}
                WindowAction::InstallUpdateNow => {
                    if let Some((ver, _notes, setup_url, sha_url)) = pending_update.clone() {
                        let tx = bg_tx.clone();
                        std::thread::spawn(move || {
                            let res = download_and_verify(
                                &setup_url,
                                &sha_url,
                                &ver,
                                |pct| {
                                    let _ = tx.send(BgResult::UpdateProgress((pct.max(0) as f32) / 100.0));
                                },
                                || {},
                            );
                            match res {
                                Ok(path) => {
                                    let _ = tx.send(BgResult::UpdateReady(path));
                                }
                                Err(e) => {
                                    let _ = tx.send(BgResult::UpdateError(e));
                                }
                            }
                        });
                    }
                }
                WindowAction::UpdateLater => {}
            }
        }

        // Background task results (AI, Weather, Auto-updater)
        while let Ok(res) = bg_rx.try_recv() {
            match res {
                BgResult::ChatPartial(text) => {
                    let text = crate::context::extract_tools(&text).0;
                    dialogs.push_chat_partial(&text);
                    if !cat_fullscreen_hidden && !text.is_empty() {
                        let (ax, ay) = pet.physics.head_anchor();
                        if !streaming_reply {
                            streaming_reply = true;
                            bubble.show(&text, ax, ay, Some(60.0));
                        } else {
                            bubble.update_text(&text);
                        }
                    }
                }
                BgResult::ChatReply { reply, user_msg } => {
                    let (reply, tools) = crate::context::extract_tools(&reply);
                    if cfg.get_bool("voice.tts", true) {
                        crate::voice::speak(&reply);
                    }
                    // Daily diary (#5): written once a day while the model is loaded anyway.
                    let diary_key = format!("diary:{}", chrono::Local::now().format("%Y-%m-%d"));
                    if store.get_stat(&diary_key).is_none() && crate::local_llm::is_local_ready(&cfg) {
                        store.set_stat(&diary_key, "…");
                        let (cfg_bg, store_bg) = (cfg.clone(), Arc::clone(&store));
                        let pet = cfg.get_str("pet.name", "Kylie");
                        std::thread::spawn(move || {
                            let log: Vec<String> = store_bg
                                .recent_messages(8)
                                .into_iter()
                                .map(|(u, a)| format!("User: {u} / {pet}: {a}"))
                                .collect();
                            let en = i18n::lang() == "en";
                            let prompt = format!(
                                "You are {pet}, a desktop pet. Write today's short, cute diary entry (2-3 sentences, first person, {}) about your day with your human, based on: {}",
                                if en { "English" } else { "auf Deutsch" },
                                log.join(" | ")
                            );
                            match crate::llm::ask_prompt(&cfg_bg, &prompt, 40.0, 140) {
                                Ok(t) => store_bg.set_stat(&diary_key, t.trim()),
                                Err(_) => store_bg.set_stat(&diary_key, ""),
                            }
                        });
                    }
                    for t in tools {
                        match t {
                            crate::context::Tool::Timer { minutes, text } => {
                                reminders.push((Instant::now() + Duration::from_secs(minutes as u64 * 60), text));
                            }
                            crate::context::Tool::Note(n) => {
                                store.add_fact(&n, None, "note");
                            }
                        }
                    }
                    let was_streaming = std::mem::take(&mut streaming_reply);
                    // Long-term memory: let the (still loaded) model distill new facts in the background.
                    if cfg.get_bool("privacy.consent_given", false)
                        && cfg.get_bool("privacy.remember", true)
                        && crate::local_llm::is_local_ready(&cfg)
                    {
                        let (cfg_bg, store_bg) = (cfg.clone(), Arc::clone(&store));
                        let (u, r) = (user_msg.clone(), reply.clone());
                        std::thread::spawn(move || {
                            let name = cfg_bg.get_str("pet.user_name", "Boss");
                            let prompt = crate::chat::fact_extraction_prompt(&name, &u, &r);
                            if let Ok(ans) = crate::llm::ask_prompt(&cfg_bg, &prompt, 30.0, 90) {
                                store_bg.add_facts_dedup(&crate::chat::parse_extracted_facts(&ans));
                            }
                        });
                    }
                    chat_history.push((user_msg, reply.clone()));
                    if chat_history.len() > 8 {
                        chat_history.remove(0);
                    }
                    if cfg.get_bool("privacy.consent_given", false)
                        && cfg.get_bool("privacy.save_chats", true)
                    {
                        store.add_message("assistant", &reply, &pet.character_id);
                    }
                    pet.physics.working_until = None;
                    dialogs.push_chat_reply(&reply);
                    if !cat_fullscreen_hidden {
                        let (ax, ay) = pet.physics.head_anchor();
                        if was_streaming {
                            bubble.update_text(&reply);
                            bubble.finish_in_secs(6.0 + reply.chars().count() as f32 * 0.05);
                        } else {
                            bubble.show(&reply, ax, ay, None);
                        }
                        // "Talking" animation while the bubble types the reply out.
                        pet.physics.set_working(reply.chars().count() as f32 / 38.0 + 0.4);
                        play_sound("meow", Some(&cfg));
                    }
                }
                BgResult::Weather(info) => {
                    current_weather = info;
                    pet.set_weather_accessories(compute_auto_accessories(
                        &cfg,
                        &pet.character_id,
                        current_weather.as_ref(),
                    ));
                }
                BgResult::UpdateCheck(UpdateCheckResult::Available {
                    version,
                    notes,
                    setup_url,
                    sha_url,
                }) => {
                    pending_update = Some((version.clone(), notes.clone(), setup_url, sha_url));
                    let (ax, ay) = if seasons_only {
                        let (vx, vy, vw, vh) = virtual_screen_rect();
                        (vx + vw / 2, vy + vh / 2)
                    } else {
                        pet.physics.head_anchor()
                    };
                    update_prompt.show(
                        UpdatePromptInfo {
                            title: format!("Update v{version} verfügbar!"),
                            body: if notes.is_empty() {
                                "Eine neue Version von Desktop Cat steht bereit.".to_string()
                            } else {
                                notes
                            },
                            install_label: "Jetzt installieren".to_string(),
                            later_label: "Später".to_string(),
                            downloading_label: "Lade herunter...".to_string(),
                        },
                        ax,
                        ay,
                    );
                }
                BgResult::UpdateProgress(p) => update_prompt.set_progress(p),
                BgResult::UpdateReady(path) => {
                    if launch_installer(&path).is_ok() {
                        running = false;
                    } else {
                        update_prompt.hide();
                    }
                }
                BgResult::UpdateError(e) => {
                    log_line(&format!("Update error: {e}"));
                    update_prompt.hide();
                }
                BgResult::UpdateCheck(_) => {}
                BgResult::ModelInstalled(label) => {
                    if !cat_fullscreen_hidden {
                        let (ax, ay) = pet.physics.head_anchor();
                        let msg = if i18n::lang() == "en" {
                            format!("🧠 New brain installed: {label}! I'm smarter now 🐾")
                        } else {
                            format!("🧠 Neues Gehirn installiert: {label}! Jetzt bin ich schlauer 🐾")
                        };
                        bubble.show(&msg, ax, ay, Some(6.0));
                    }
                }
            }
        }

        // Seasonal desktop wallpaper & Windows accent color (throttled, background thread)
        // Automatically applies when enabled and cleanly restores wallpaper/colors on deactivation.
        if !smoke_test && last_theme_check.elapsed() >= Duration::from_secs(2) {
            last_theme_check = Instant::now();
            let swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
            // Wallpaper and accent colors are independent of each other and of the effects/mode.
            let wp = swc.desktop_wallpaper;
            let colors = swc.windows_colors;
            let (prev_theme, prev_wp, prev_colors) = match last_theme_apply {
                Some((t, w, c)) => (Some(t), w, c),
                None => (None, false, false),
            };
            let wp_turned_off = prev_wp && !wp;
            let colors_turned_off = prev_colors && !colors;

            if !wp && !colors {
                if wp_turned_off && colors_turned_off {
                    log_line("Season World deactivated -> restoring original wallpaper & Windows colors.");
                    std::thread::spawn(|| {
                        let _ = crate::season_world::desktop_theme::restore_original_theme();
                    });
                } else if wp_turned_off {
                    log_line("Desktop wallpaper toggled OFF -> restoring original wallpaper.");
                    std::thread::spawn(|| {
                        let _ = crate::season_world::desktop_theme::restore_original_wallpaper();
                    });
                } else if colors_turned_off {
                    log_line("Windows accent colors toggled OFF -> restoring original colors.");
                    std::thread::spawn(|| {
                        let _ = crate::season_world::desktop_theme::restore_original_colors();
                    });
                }
                last_theme_apply = None;
            } else {
                let need_apply_wp = wp && (!prev_wp || prev_theme != Some(season_world.active_theme));
                let need_apply_colors =
                    colors && (!prev_colors || prev_theme != Some(season_world.active_theme));
                if wp_turned_off || colors_turned_off || need_apply_wp || need_apply_colors {
                    last_theme_apply = Some((season_world.active_theme, wp, colors));
                    let theme_now = season_world.active_theme;
                    std::thread::spawn(move || {
                        if wp_turned_off {
                            let _ = crate::season_world::desktop_theme::restore_original_wallpaper();
                        }
                        if colors_turned_off {
                            let _ = crate::season_world::desktop_theme::restore_original_colors();
                        }
                        if need_apply_wp || need_apply_colors {
                            crate::season_world::desktop_theme::apply_seasonal_theme(
                                theme_now,
                                need_apply_wp,
                                need_apply_colors,
                            );
                        }
                    });
                }
            }
        }

        // Tick Season World first so per-monitor fullscreen_monitors() stays fresh
        // (~200ms cadence inside SeasonWorldEngine::tick) even in CatOnly or paused mode.
        let ignore = [
            pet.win.id(),
            bed.win.id(),
            yarn.win.id(),
            laser.win.id(),
            bubble.win.id(),
            input_bar.win.id(),
            icard.win.id(),
            update_prompt.win.id(),
        ];
        season_world.tick(&ignore, &mut sw_events);
        // ponytail: re-assert Z-order every 0.5s (cheap) — other windows/raises can reshuffle it.
        if last_zorder_fix.elapsed() >= Duration::from_millis(500) {
            last_zorder_fix = Instant::now();
            season_world.overlay.place_below(pet.win.id());
        }

        // Per-monitor fullscreen protection (300ms poll)
        if !smoke_test && last_full_t.elapsed() >= Duration::from_millis(300) {
            last_full_t = Instant::now();
            let monitors = all_monitors();
            let fs_mons: Vec<usize> = season_world.fullscreen_monitors().to_vec();

            // Only pause Season World globally if ALL monitors are fullscreen;
            // on multi-monitor, non-fullscreen displays continue running seamlessly.
            let all_fs = !monitors.is_empty()
                && (0..monitors.len()).all(|idx| fs_mons.contains(&idx));
            if paused_fullscreen != all_fs {
                paused_fullscreen = all_fs;
                season_world.set_fullscreen_paused(all_fs);
            }

            let pet_sz = pet.physics.window_size();
            let pet_cx = pet.physics.x.round() as i32 + pet_sz / 2;
            let pet_cy = pet.physics.y.round() as i32 + pet_sz / 2;
            let cat_fs = monitor_index_for_point(&monitors, pet_cx, pet_cy)
                .map(|idx| fs_mons.contains(&idx))
                .unwrap_or(false);

            let bed_fs = monitor_index_for_point(&monitors, bed.x + BED_W / 2, bed.y + BED_H / 2)
                .map(|idx| fs_mons.contains(&idx))
                .unwrap_or(false);

            let yarn_fs = monitor_index_for_point(
                &monitors,
                yarn.x.round() as i32 + 25,
                yarn.y.round() as i32 + 25,
            )
            .map(|idx| fs_mons.contains(&idx))
            .unwrap_or(false);

            if cat_fs {
                if !cat_fullscreen_hidden {
                    cat_fullscreen_hidden = true;
                    pet.set_fullscreen_hidden(true);
                }
                bubble.hide();
                input_bar.hide();
                icard.hide();
                laser.stop();
            } else if cat_fullscreen_hidden {
                cat_fullscreen_hidden = false;
                pet.set_fullscreen_hidden(false);
            }

            if bed_fs {
                if !bed_fullscreen_hidden {
                    bed_fullscreen_hidden = true;
                    bed.win.hide();
                }
            } else if bed_fullscreen_hidden {
                bed_fullscreen_hidden = false;
                if !seasons_only && season_world.mode.shows_cat() && bed.visible_enabled {
                    bed.win.show();
                    bed.render();
                }
            }

            if (yarn_fs || cat_fs) && yarn.visible_enabled {
                yarn.hide();
            }
        }

        // React to Saison-Welt events (from both handle_event and tick)
        for ev in sw_events {
            match ev {
                SeasonWorldEvent::PropCompleted(kind) => {
                    let stat_key = match kind {
                        PropKind::Snowman => "season_snowmen_built",
                        PropKind::JackOLanternTotem | PropKind::PumpkinLantern => "season_pumpkins_built",
                        PropKind::SakuraBonsai | PropKind::Sandcastle => "season_props_built",
                        _ => "season_props_built",
                    };
                    let _ = record_quest_event(&store, stat_key, 1);
                    let _ = add_friendship_points(&store, "season_prop", None);
                    if !seasons_only && season_world.mode.shows_cat() && !cat_fullscreen_hidden {
                        pet.physics.set_reaction(PetState::Success, 3.0);
                        let (ax, ay) = pet.physics.head_anchor();
                        let msg_key = match kind {
                            PropKind::Snowman => "season_world.prop_done_winter",
                            PropKind::SakuraBonsai => "season_world.prop_done_spring",
                            PropKind::Sandcastle => "season_world.prop_done_summer",
                            PropKind::PumpkinLantern => "season_world.prop_done_autumn",
                            PropKind::JackOLanternTotem => "season_world.prop_done_halloween",
                            PropKind::FireworkLauncher => "season_world.prop_done_newyear",
                            PropKind::StarWishJar => "season_world.prop_done_starry",
                        };
                        bubble.show(&i18n::tr(msg_key), ax, ay, Some(4.8));
                    }
                }
                SeasonWorldEvent::FireworkLaunched => {
                    play_sound("firework_pop", Some(&cfg));
                    if !seasons_only && season_world.mode.shows_cat() && !cat_fullscreen_hidden {
                        pet.physics.set_reaction(PetState::Success, 2.2);
                    }
                }
                SeasonWorldEvent::WishJarActivated => {
                    play_sound("chime", Some(&cfg));
                    let _ = add_friendship_points(&store, "bubble", None);
                    if !seasons_only && season_world.mode.shows_cat() && !cat_fullscreen_hidden {
                        pet.physics.set_reaction(PetState::Dance, 2.4);
                        let (ax, ay) = pet.physics.head_anchor();
                        bubble.show(&i18n::tr("season_world.prop_done_starry"), ax, ay, Some(4.5));
                    }
                }
                SeasonWorldEvent::PatrolClearerSpawned(ActiveTheme::Winter) => {
                    play_sound("snow_crunch", Some(&cfg));
                }
                SeasonWorldEvent::PatrolClearerSpawned(_) => {}
                SeasonWorldEvent::SnowScooped { progress, spawned, .. } => {
                    play_sound("pop", Some(&cfg));
                    if !seasons_only && season_world.mode.shows_cat() && !cat_fullscreen_hidden {
                        let en = i18n::lang() == "en";
                        let need = crate::season_world::SCOOPS_PER_BALL;
                        let msg = if spawned {
                            if en {
                                "☃️ A snowball! Drag 3 snowballs onto each other to build a snowman!".to_string()
                            } else {
                                "☃️ Ein Schneeball! Zieh 3 Schneebälle aufeinander für einen Schneemann!".to_string()
                            }
                        } else if en {
                            format!("❄️ Snow scooped {progress}/{need}, keep clicking snowy edges!")
                        } else {
                            format!("❄️ Schnee gesammelt {progress}/{need}, klick weiter auf verschneite Kanten!")
                        };
                        let (ax, ay) = pet.physics.head_anchor();
                        bubble.show(&msg, ax, ay, Some(4.0));
                    }
                }
            }
        }

        // Tick cat, furniture, toys & floating cards (skipping any hidden on fullscreen monitor)
        if !seasons_only && season_world.mode.shows_cat() {
            if !cat_fullscreen_hidden {
                pet.physics.bed_dock = if bed.visible_enabled && !bed_fullscreen_hidden {
                    Some(bed.dock_position(pet.physics.scale))
                } else {
                    None
                };

                let mut allow_wander = cfg.get_bool("pet.wander", true);
                if let Some(target_x) = laser.tick(
                    pet.physics.x + pet.physics.window_size() as f32 * 0.5,
                    pet.physics.y + pet.physics.window_size() as f32 * 0.65,
                    pet.physics.scale,
                    &mut win_actions,
                ) {
                    let want_x = target_x - pet.physics.window_size() as f32 * 0.5;
                    if (want_x - pet.physics.x).abs() > 14.0 {
                        pet.physics.wander_target = Some((want_x, pet.physics.y, false));
                        pet.physics.state = if want_x >= pet.physics.x {
                            PetState::WalkRight
                        } else {
                            PetState::WalkLeft
                        };
                        allow_wander = false;
                    }
                }

                pet.tick(allow_wander, &mut win_actions);
                let want = if pet.visible_enabled && !pet.fullscreen_hidden {
                    cfg.get_str("pets.companions", "")
                } else {
                    String::new()
                };
                if want != companions_raw {
                    companions_raw = want.clone();
                    companions.clear();
                    for (i, id) in want.split(',').map(str::trim).filter(|s| !s.is_empty()).take(2).enumerate() {
                        let (px, py) = (pet.physics.x as i32, pet.physics.y as i32);
                        let mut c = PetWindow::new(id, pet.physics.scale * 0.85, opacity, always_on_top, multi_monitor, false, Some((px - 160 * (i as i32 + 1), py)), companion_sprites.clone());
                        c.set_weather_accessories(compute_auto_accessories(&cfg, id, None));
                        companions.push(c);
                    }
                }
                for c in &mut companions {
                    let mut ignored = Vec::new();
                    c.tick(allow_wander, &mut ignored);
                    // They play together when they meet (at most every 20s).
                    let dist = (c.physics.x - pet.physics.x).abs();
                    if dist < 120.0 && companion_meet.elapsed() > Duration::from_secs(20) {
                        companion_meet = Instant::now();
                        c.physics.set_reaction(PetState::Dance, 2.5);
                        pet.physics.set_reaction(PetState::Success, 2.0);
                    }
                }
                yarn.tick(
                    pet.physics.x + pet.physics.window_size() as f32 * 0.5,
                    pet.physics.y + 172.0 * pet.physics.scale,
                    pet.physics.scale,
                    &mut win_actions,
                );
                let (ax, ay) = pet.physics.head_anchor();
                bubble.update_anchor(ax, ay);
                bubble.tick();
                input_bar.tick();
                icard.tick(&mut win_actions);
            }
            if !bed_fullscreen_hidden {
                bed.tick();
            }
            let want = if seasons_only || !season_world.mode.shows_cat() || bed_fullscreen_hidden {
                String::from("-")
            } else {
                cfg.get_str("room.items", "")
            };
            if want != room_raw {
                room_raw = want.clone();
                room.clear();
                if want != "-" {
                    let top = cfg.get_bool("furniture.always_on_top", false);
                    for (i, (kind, pos)) in crate::windows::furniture::parse_items(&want).into_iter().enumerate() {
                        let (x, y) = pos.unwrap_or_else(|| crate::windows::furniture::Furniture::default_pos(i));
                        room.push(crate::windows::furniture::Furniture::new(&kind, x, y, top));
                    }
                }
            }
            for f in &mut room {
                f.tick();
            }
            collectible.tick(
                season_world.active_theme,
                !seasons_only && season_world.effects_visible() && !cat_fullscreen_hidden && cfg.get_bool("fun.minigames", true),
            );
        }

        if !paused_fullscreen {
            photo_flash.tick();
        }

        // Care tick (60s), Friendship autosave (5s), Curious (60s), Bedtime (5m), Weather (1h), Idle VRAM unload (60s)
        if last_care_t.elapsed() >= Duration::from_secs(60) {
            last_care_t = Instant::now();
            let stats = get_care_stats(&cfg);
            bed.set_hunger(stats.hunger as f32);
            pet.physics.care_avg = ((stats.hunger + stats.happiness) as f32) * 0.5;
            pet.set_weather_accessories(compute_auto_accessories(
                &cfg,
                &pet.character_id,
                current_weather.as_ref(),
            ));
        }

        if last_friend_t.elapsed() >= Duration::from_secs(5) {
            last_friend_t = Instant::now();
            cfg.set_i64("pet.x", pet.physics.x.round() as i64);
            cfg.set_i64("pet.y", pet.physics.y.round() as i64);
        }

        if !smoke_test && !seasons_only && season_world.mode.shows_cat() && !cat_fullscreen_hidden {
            if Instant::now() >= next_chatter_at && !bubble.is_visible() && cfg.get_bool("pet.chatter", true) {
                next_chatter_at = Instant::now() + Duration::from_secs(rand::thread_rng().gen_range(240..420));
                if let Some(ch) = CHARACTERS.iter().find(|c| c.id == pet.character_id) {
                    let lines = ch.ambient_lines();
                    if !lines.is_empty() {
                        let line = lines[rand::thread_rng().gen_range(0..lines.len())];
                        let (ax, ay) = pet.physics.head_anchor();
                        bubble.show(line, ax, ay, None);
                    }
                }
            }

            if last_curious_t.elapsed() >= Duration::from_secs(60) {
                last_curious_t = Instant::now();
                let stats_map = store.all_stats();
                if !icard.is_visible() && should_ask_curious(Local::now(), &stats_map, &cfg) {
                    let facts = store.facts();
                    let lang = cfg.get_str("language", "de");
                    let en = lang.eq_ignore_ascii_case("en");
                    let card_opt = if rand::thread_rng().gen_bool(0.3) && !facts.is_empty() {
                        recall_for(&facts, &lang).map(|item| InteractionCardData {
                            kind: InteractionKind::Recall,
                            badge_label: if en { "Memory 💭" } else { "Erinnerung 💭" }.to_string(),
                            question_key: item.id,
                            prompt_text: item.question,
                            placeholder: if en { "Your reply..." } else { "Deine Antwort..." }.to_string(),
                            send_label: if en { "Send" } else { "Senden" }.to_string(),
                            pause_label: if en { "Pause 1h" } else { "1 Std. Pause" }.to_string(),
                        })
                    } else {
                        let pool = interactions_for(&lang);
                        let item = &pool[rand::thread_rng().gen_range(0..pool.len())];
                        Some(InteractionCardData {
                            kind: InteractionKind::Question,
                            badge_label: if en { "Curious Question 🐾" } else { "Neugierige Frage 🐾" }.to_string(),
                            question_key: item.id.clone(),
                            prompt_text: item.question.clone(),
                            placeholder: if en { "Type reply..." } else { "Antwort tippen..." }.to_string(),
                            send_label: if en { "Send" } else { "Senden" }.to_string(),
                            pause_label: if en { "Pause 1h" } else { "1 Std. Pause" }.to_string(),
                        })
                    };
                    if let Some(data) = card_opt {
                        let (ax, ay) = pet.physics.head_anchor();
                        icard.show(data, ax, ay);
                        let today = Local::now().format("%Y-%m-%d").to_string();
                        let prev: i64 = if stats_map.get("curious_date").map(String::as_str) == Some(&today) {
                            stats_map
                                .get("curious_count")
                                .and_then(|s| s.parse::<i64>().ok())
                                .unwrap_or(0)
                        } else {
                            0
                        };
                        store.set_stat("curious_date", &today);
                        store.set_stat("curious_count", &(prev + 1).to_string());
                        store.set_stat("curious_last_ts", &Local::now().timestamp().to_string());
                    }
                }
            }

            if last_bedtime_t.elapsed() >= Duration::from_secs(300) {
                last_bedtime_t = Instant::now();
                let bt = cfg.get_str("daily.bedtime", "23:00");
                let (due, nudge) = bedtime_due(Local::now(), &bt, last_bedtime_shown);
                if due && !bubble.is_visible() {
                    last_bedtime_shown = Some(Local::now().timestamp() as f64);
                    let (ax, ay) = pet.physics.head_anchor();
                    let en = i18n::lang() == "en";
                    let msg = match (en, nudge) {
                        (true, true) => "Still awake? Get some cozy rest soon 😴",
                        (true, false) => "It's bedtime! Ready to curl up for a nap? 🌙",
                        (false, true) => "Immer noch wach? Gönn dir bald Ruhe 😴",
                        (false, false) => "Es ist Schlafenszeit! Wollen wir langsam einnicken? 🌙",
                    };
                    bubble.show(msg, ax, ay, Some(7.0));
                }
            }
        }

        if !smoke_test && last_weather_t.elapsed() >= Duration::from_secs(3600) {
            last_weather_t = Instant::now();
            let city = {
                let c = cfg.get_str("daily.weather_city", "");
                if c.is_empty() {
                    cfg.get_str("profile.city", "")
                } else {
                    c
                }
            };
            let tx = bg_tx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(BgResult::Weather(fetch_weather(&city)));
            });
        }

        if !smoke_test && cfg.get_bool("update.auto", true) && last_update_check.elapsed() >= Duration::from_secs(21600) {
            last_update_check = Instant::now();
            let tx = bg_tx.clone();
            let cfg_beta = cfg.get_bool("update.beta", false);
            std::thread::spawn(move || {
                let _ = tx.send(BgResult::UpdateCheck(check_latest_release(None, cfg_beta)));
            });
        }

        if cfg.get_bool("context.enabled", true) {
            ctx_tracker.poll(&season_world.own_hwnds());
            if !cat_fullscreen_hidden && !bubble.is_visible() {
                if let Some(msg) = ctx_tracker.nudge(i18n::lang() == "en") {
                    let (ax, ay) = pet.physics.head_anchor();
                    bubble.show(&msg, ax, ay, Some(8.0));
                }
            }
        }
        if let Some(i) = reminders.iter().position(|(at, _)| Instant::now() >= *at) {
            let (_, text) = reminders.remove(i);
            play_sound("meow", Some(&cfg));
            let (ax, ay) = pet.physics.head_anchor();
            let msg = if text.is_empty() { "⏰ Zeit ist um!".to_string() } else { format!("⏰ {text}") };
            bubble.show(&msg, ax, ay, Some(12.0));
        }

        if last_idle_unload_t.elapsed() >= Duration::from_secs(5) {
            last_idle_unload_t = Instant::now();
            if let Some(q) = store.get_stat("quest_toast").filter(|q| !q.is_empty()) {
                store.set_stat("quest_toast", "");
                if !cat_fullscreen_hidden {
                    let (ax, ay) = pet.physics.head_anchor();
                    bubble.show(&format!("🎯 Quest geschafft: {q}! 🍪"), ax, ay, Some(6.0));
                }
            }
            global_qwen_manager().check_idle_unload(&cfg);
        }

        tick_count += 1;
        if smoke_test && tick_count >= 5 {
            log_line("SMOKE_TEST_OK");
            break;
        }
        if cfg_dirty && last_cfg_flush.elapsed() >= Duration::from_secs(1) {
            cfg.save();
            cfg_dirty = false;
            last_cfg_flush = Instant::now();
        }

        // Fixed 60 FPS pacing: sleep only the remainder of this frame.
        next_frame += frame;
        let now = Instant::now();
        if next_frame > now {
            std::thread::sleep(next_frame - now);
        } else {
            next_frame = now; // fell behind; don't try to catch up with a burst
        }
    }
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
    global_qwen_manager().stop();
    flush_care(&cfg);
    cfg.save();
    dialogs.shutdown();
    #[cfg(target_os = "windows")]
    drop(tray_host);
    log_line("DesktopCat shut down cleanly.");
}

/// Crash reports (#22): every panic writes crash-<time>.txt next to the log and
/// puts the user's original wallpaper/colors back, so a crash never leaves the desktop themed.
fn install_crash_handler() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let report = format!(
            "Desktop Cat v{} crash\n{}\n\n{}\n",
            env!("CARGO_PKG_VERSION"),
            info,
            std::backtrace::Backtrace::force_capture()
        );
        let name = format!("crash-{}.txt", chrono::Local::now().format("%Y-%m-%d_%H-%M-%S"));
        let _ = std::fs::write(data_dir().join(name), &report);
        log_line(&format!("PANIC: {info}"));
        // Only a main-thread panic ends the app; background-thread panics must not touch the desktop.
        if std::thread::current().name() == Some("main") {
            let _ = crate::season_world::desktop_theme::restore_original_theme();
        }
        prev(info);
    }));
}

fn parse_worn(cfg: &Config) -> Vec<String> {
    let raw = cfg.get_str("fun.worn", "");
    if raw.is_empty() {
        Vec::new()
    } else {
        raw.split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    }
}

fn compute_auto_accessories(
    cfg: &Config,
    char_id: &str,
    weather: Option<&WeatherInfo>,
) -> Vec<String> {
    if !cfg.get_bool("fun.weather_outfits", true) {
        return Vec::new();
    }
    let mut out: Vec<String> = Vec::new();
    if let Some(acc) = seasonal_accessory(Local::now().date_naive()) {
        if is_accessory_allowed(char_id, acc) {
            out.push(acc.to_string());
        }
    }
    if let Some(w) = weather {
        for acc in weather_accessories(w.temp_c, &w.desc) {
            if is_accessory_allowed(char_id, acc) && !out.iter().any(|x| x == acc) {
                out.push(acc.to_string());
            }
        }
    }
    out
}

fn monitor_index_for_point(monitors: &[MonitorRect], px: i32, py: i32) -> Option<usize> {
    for (i, m) in monitors.iter().enumerate() {
        let (mx, my, mw, mh) = m.full;
        if px >= mx && px < mx + mw && py >= my && py < my + mh {
            return Some(i);
        }
    }
    monitors
        .iter()
        .position(|m| m.is_primary)
        .or_else(|| if monitors.is_empty() { None } else { Some(0) })
}

fn build_tray_tooltip(
    seasons_only: bool,
    cfg: &Config,
    mode: WorldMode,
    theme: ActiveTheme,
) -> String {
    let en = i18n::lang() == "en";
    let theme_lbl = match theme {
        ActiveTheme::Winter => "Winter ❄",
        ActiveTheme::Spring => if en { "Spring 🌸" } else { "Frühling 🌸" },
        ActiveTheme::Summer => if en { "Summer ☀" } else { "Sommer ☀" },
        ActiveTheme::Autumn => if en { "Autumn 🍂" } else { "Herbst 🍂" },
        ActiveTheme::Halloween => "Halloween 🎃",
        ActiveTheme::NewYear => if en { "New Year 🎆" } else { "Silvester 🎆" },
        ActiveTheme::StarryNight => if en { "Starry Night 🌌" } else { "Sternennacht 🌌" },
    };
    if seasons_only || mode == WorldMode::WorldOnly {
        let world_lbl = if en { "Season World" } else { "Saison-Welt" };
        format!("Desktop Cat — {world_lbl} ({theme_lbl})")
    } else {
        let pet_name = cfg.get_str("pet.name", "Kylie");
        if mode == WorldMode::CatOnly {
            format!("Desktop Cat — {pet_name}")
        } else {
            format!("Desktop Cat — {pet_name} ({theme_lbl})")
        }
    }
}

fn chat_meta_for<'a>(char_id: &str, _cfg: &Config) -> CharacterChatMeta<'static> {
    let ch = CHARACTERS
        .iter()
        .find(|c| c.id == char_id)
        .unwrap_or(&CHARACTERS[0]);
    CharacterChatMeta {
        name: ch.name,
        species: ch.species(),
        emoji: ch.emoji,
        ai_persona: ch.ai_persona(),
        sound: ch.sound(),
        pet_sounds: ch.pet_sounds(),
    }
}
