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
use crate::chat::{ask_chat_reply, offline_reply, CharacterChatMeta};
use crate::config::Config;
use crate::daily::{bedtime_due, should_ask_curious};
use crate::dialogs::{DialogAction, DialogHost, DialogPage};
use crate::fun::{add_friendship_points, points_per_event, shutter_wav};
use crate::gfx::layered_window::{
    all_monitors, cursor_pos, drain_events, enable_dpi_awareness, open_path_or_url, pump_messages,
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
mod tray {
    use std::cell::RefCell;
    use tiny_skia::Pixmap;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{
        GetLastError, BOOL, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM,
    };
    use windows::Win32::System::Console::{
        SetConsoleCtrlHandler, CTRL_BREAK_EVENT, CTRL_CLOSE_EVENT, CTRL_C_EVENT,
        CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::Shell::{
        SetCurrentProcessExplicitAppUserModelID, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP,
        NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
        DestroyWindow, RegisterClassW, SetForegroundWindow, TrackPopupMenuEx, HICON, MF_CHECKED,
        MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
        TPM_RETURNCMD, WM_APP, WM_CLOSE, WM_ENDSESSION, WM_LBUTTONDBLCLK, WM_RBUTTONUP, WNDCLASSW,
    };

    use crate::gfx::layered_window::pixmap_to_hicon;

    const WM_TRAY: u32 = WM_APP + 101;
    const CMD_FEED: u32 = 1001;
    const CMD_PLAY: u32 = 1002;
    const CMD_YARN: u32 = 1003;
    const CMD_LASER: u32 = 1004;
    const CMD_PHOTO: u32 = 1005;
    const CMD_SLEEP: u32 = 1006;
    const CMD_GHOST: u32 = 1007;
    const CMD_BED: u32 = 1008;
    const CMD_TREE: u32 = 1009;
    const CMD_FRIENDSHIP: u32 = 1010;
    const CMD_SNOOZE: u32 = 1011;
    const CMD_SETTINGS: u32 = 1012;
    const CMD_UPDATE: u32 = 1013;
    const CMD_QUIT: u32 = 1014;
    const CMD_MODE_BOTH: u32 = 1020;
    const CMD_MODE_WORLD: u32 = 1021;
    const CMD_MODE_CAT: u32 = 1022;
    const CMD_SEASON_HUB: u32 = 1030;
    const CMD_SEASON_EVENT: u32 = 1031;
    const CMD_SEASON_PROP: u32 = 1032;
    const CMD_SEASON_CLEAR: u32 = 1033;
    const CMD_THEME_AUTO: u32 = 1040;
    const CMD_THEME_WINTER: u32 = 1041;
    const CMD_THEME_SPRING: u32 = 1042;
    const CMD_THEME_SUMMER: u32 = 1043;
    const CMD_THEME_AUTUMN: u32 = 1044;
    const CMD_THEME_HALLOWEEN: u32 = 1045;
    const CMD_THEME_NEWYEAR: u32 = 1046;
    const CMD_THEME_STARRY: u32 = 1047;
    const CMD_TOGGLE_PARTICLES: u32 = 1049;
    const CMD_RESTORE_DESKTOP: u32 = 1034;
    const CMD_AI_RIDDLE: u32 = 1060;
    const CMD_AI_STORY: u32 = 1061;
    const CMD_AI_BOOST: u32 = 1062;
    const CMD_TOGGLE_LIGHTS: u32 = 1050;
    const CMD_TOGGLE_PILEUP: u32 = 1051;
    const CMD_TOGGLE_PATROL: u32 = 1052;
    const CMD_TOGGLE_PROPS: u32 = 1053;
    const CMD_TOGGLE_WALLPAPER: u32 = 1054;
    const CMD_TOGGLE_WINCOLORS: u32 = 1055;

    #[derive(Debug, Clone, Copy)]
    pub enum TraySignal {
        OpenMenu,
        DoubleClick,
    }

    thread_local! {
        static TRAY_SIGNALS: RefCell<Vec<TraySignal>> = RefCell::new(Vec::new());
    }

    #[derive(Debug, Clone)]
    pub enum MenuCmd {
        Feed,
        Play,
        Yarn,
        Laser,
        Photo,
        ToggleSleep,
        ToggleGhost,
        ToggleBed,
        OpenTree,
        OpenFriendship,
        OpenSnooze,
        OpenSettings,
        CheckUpdate,
        Quit,
        SetWorldMode(&'static str),
        SetTheme(&'static str),
        ToggleParticles,
        ToggleLights,
        TogglePileup,
        TogglePatrol,
        ToggleProps,
        ToggleWallpaper,
        ToggleWinColors,
        OpenSeasonHub,
        TriggerSeasonEvent,
        SpawnSeasonProp,
        ClearSeasonLedges,
        RestoreDesktopTheme,
        AiRiddle,
        AiStory,
        AiBoost,
    }

    pub struct MutexGuard(windows::Win32::Foundation::HANDLE);
    impl Drop for MutexGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = windows::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }

    pub fn set_app_user_model_id(id: &str) {
        let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let _ = SetCurrentProcessExplicitAppUserModelID(PCWSTR(wide.as_ptr()));
        }
    }

    pub fn acquire_single_instance(name: &str) -> Option<MutexGuard> {
        let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let h = CreateMutexW(None, false, PCWSTR(wide.as_ptr())).ok()?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = windows::Win32::Foundation::CloseHandle(h);
                return None;
            }
            Some(MutexGuard(h))
        }
    }

    unsafe extern "system" fn console_ctrl_handler(ctrl_type: u32) -> BOOL {
        match ctrl_type {
            CTRL_C_EVENT | CTRL_BREAK_EVENT | CTRL_CLOSE_EVENT | CTRL_LOGOFF_EVENT
            | CTRL_SHUTDOWN_EVENT => {
                let _ = crate::season_world::desktop_theme::restore_applied_theme_if_needed(false);
                super::EXIT_REQUESTED.store(true, super::Ordering::SeqCst);
                if ctrl_type == CTRL_C_EVENT || ctrl_type == CTRL_BREAK_EVENT {
                    BOOL(1)
                } else {
                    BOOL(0)
                }
            }
            _ => BOOL(0),
        }
    }

    pub fn install_shutdown_handlers() {
        unsafe {
            let _ = SetConsoleCtrlHandler(Some(console_ctrl_handler), true);
        }
    }

    unsafe extern "system" fn tray_wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_TRAY {
            let ev = lparam.0 as u32;
            if ev == WM_RBUTTONUP {
                TRAY_SIGNALS.with(|v| v.borrow_mut().push(TraySignal::OpenMenu));
            } else if ev == WM_LBUTTONDBLCLK {
                TRAY_SIGNALS.with(|v| v.borrow_mut().push(TraySignal::DoubleClick));
            }
            return LRESULT(0);
        }
        if msg == WM_ENDSESSION {
            if wparam.0 != 0 {
                let _ = crate::season_world::desktop_theme::restore_applied_theme_if_needed(false);
                super::EXIT_REQUESTED.store(true, super::Ordering::SeqCst);
            }
            return LRESULT(0);
        }
        if msg == WM_CLOSE {
            let _ = crate::season_world::desktop_theme::restore_applied_theme_if_needed(false);
            super::EXIT_REQUESTED.store(true, super::Ordering::SeqCst);
            return LRESULT(0);
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    pub struct TrayHost {
        hwnd: HWND,
        hicon: Option<HICON>,
        added: bool,
    }

    impl TrayHost {
        pub fn new(tip: &str, icon_pm: &Pixmap) -> Self {
            let cls: Vec<u16> = "DesktopCatTrayHiddenWnd\0".encode_utf16().collect();
            let hmod = unsafe { GetModuleHandleW(None).unwrap_or_default() };
            let wc = WNDCLASSW {
                lpfnWndProc: Some(tray_wndproc),
                hInstance: hmod.into(),
                lpszClassName: PCWSTR(cls.as_ptr()),
                ..Default::default()
            };
            unsafe {
                RegisterClassW(&wc);
            }
            let hwnd = unsafe {
                CreateWindowExW(
                    Default::default(),
                    PCWSTR(cls.as_ptr()),
                    PCWSTR::null(),
                    Default::default(),
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    hmod,
                    None,
                )
                .unwrap_or_default()
            };
            let hicon = pixmap_to_hicon(icon_pm);
            let mut host = Self {
                hwnd,
                hicon,
                added: false,
            };
            host.add_or_update(tip);
            host
        }

        fn fill_nid(&self, tip: &str) -> NOTIFYICONDATAW {
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                uFlags: NIF_MESSAGE | NIF_TIP | NIF_ICON,
                uCallbackMessage: WM_TRAY,
                hIcon: self.hicon.unwrap_or_default(),
                ..Default::default()
            };
            for (i, ch) in tip.encode_utf16().take(127).enumerate() {
                nid.szTip[i] = ch;
            }
            nid
        }

        pub fn add_or_update(&mut self, tip: &str) {
            let nid = self.fill_nid(tip);
            unsafe {
                if !self.added {
                    self.added = Shell_NotifyIconW(NIM_ADD, &nid).as_bool();
                } else {
                    let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
                }
            }
        }

        pub fn update_icon(&mut self, tip: &str, icon_pm: &Pixmap) {
            if let Some(old) = self.hicon.take() {
                unsafe {
                    let _ = DestroyIcon(old);
                }
            }
            self.hicon = pixmap_to_hicon(icon_pm);
            self.add_or_update(tip);
        }

        pub fn drain_signals(&self) -> Vec<TraySignal> {
            TRAY_SIGNALS.with(|v| v.borrow_mut().drain(..).collect())
        }

        #[allow(clippy::too_many_arguments)]
        pub fn popup_menu(
            &self,
            sx: i32,
            sy: i32,
            seasons_only: bool,
            sleeping: bool,
            ghost: bool,
            bed_visible: bool,
            world_mode: &str,
            theme: &str,
            particles: bool,
            lights: bool,
            pileup: bool,
            patrol: bool,
            props: bool,
            wallpaper: bool,
            win_colors: bool,
        ) -> Option<MenuCmd> {
            fn w(s: &str) -> Vec<u16> {
                s.encode_utf16().chain(std::iter::once(0)).collect()
            }
            unsafe {
                let menu = CreatePopupMenu().ok()?;
                let season_menu = CreatePopupMenu().ok()?;

                // Saison-Welt submenu (or top-level for Seasons-Only)
                let themes_menu = CreatePopupMenu().ok()?;
                for (id, lbl, key) in [
                    (CMD_THEME_AUTO, "🗓 Automatisch", "auto"),
                    (CMD_THEME_WINTER, "❄ Winter", "winter"),
                    (CMD_THEME_SPRING, "🌸 Frühling", "spring"),
                    (CMD_THEME_SUMMER, "☀ Sommer", "summer"),
                    (CMD_THEME_AUTUMN, "🍂 Herbst", "autumn"),
                    (CMD_THEME_HALLOWEEN, "🎃 Halloween", "halloween"),
                    (CMD_THEME_NEWYEAR, "🎆 Silvester", "new_year"),
                    (CMD_THEME_STARRY, "🌌 Sternennacht", "starry_night"),
                ] {
                    let fl = MF_STRING | if theme == key { MF_CHECKED } else { MF_UNCHECKED };
                    let t = w(lbl);
                    let _ = AppendMenuW(themes_menu, fl, id as usize, PCWSTR(t.as_ptr()));
                }

                let target_season = if seasons_only { menu } else { season_menu };
                if !seasons_only {
                    for (id, lbl, key) in [
                        (CMD_MODE_BOTH, "🐱 + ❄ Katze + Welt", "cat_and_world"),
                        (CMD_MODE_WORLD, "❄ Nur Saison-Welt", "world_only"),
                        (CMD_MODE_CAT, "🐱 Nur Katze", "cat_only"),
                    ] {
                        let fl = MF_STRING | if world_mode == key { MF_CHECKED } else { MF_UNCHECKED };
                        let t = w(lbl);
                        let _ = AppendMenuW(target_season, fl, id as usize, PCWSTR(t.as_ptr()));
                    }
                    let _ = AppendMenuW(target_season, MF_SEPARATOR, 0, PCWSTR::null());
                }
                let t_th = w("🎨 Thema / Jahreszeit");
                let _ = AppendMenuW(target_season, MF_POPUP, themes_menu.0 as usize, PCWSTR(t_th.as_ptr()));
                let _ = AppendMenuW(target_season, MF_SEPARATOR, 0, PCWSTR::null());
                for (id, lbl, on) in [
                    (
                        CMD_TOGGLE_PARTICLES,
                        "❄ Fallende Animationen (Schnee/Laub)",
                        particles,
                    ),
                    (CMD_TOGGLE_LIGHTS, "💡 Lichterketten", lights),
                    (CMD_TOGGLE_PILEUP, "🏔 Schnee / Ablagerung", pileup),
                    (CMD_TOGGLE_PATROL, "🚜 Räum-Events", patrol),
                    (CMD_TOGGLE_PROPS, "⛄ Interaktive Props", props),
                    (CMD_TOGGLE_WALLPAPER, "🖼 Saison-Hintergrundbild", wallpaper),
                    (CMD_TOGGLE_WINCOLORS, "🎨 Windows-Akzentfarben", win_colors),
                ] {
                    let fl = MF_STRING | if on { MF_CHECKED } else { MF_UNCHECKED };
                    let t = w(lbl);
                    let _ = AppendMenuW(target_season, fl, id as usize, PCWSTR(t.as_ptr()));
                }
                let _ = AppendMenuW(target_season, MF_SEPARATOR, 0, PCWSTR::null());
                for (id, lbl) in [
                    (CMD_SEASON_EVENT, "🚜 Event / Schneepflug auslösen"),
                    (CMD_SEASON_PROP, "⛄ Prop spawnen"),
                    (CMD_SEASON_CLEAR, "🧹 Ablagerungen räumen"),
                    (CMD_RESTORE_DESKTOP, "↩ Original-Desktop wiederherstellen"),
                    (CMD_SEASON_HUB, "⚙ Saison-Welt Zentrale..."),
                ] {
                    let t = w(lbl);
                    let _ = AppendMenuW(target_season, MF_STRING, id as usize, PCWSTR(t.as_ptr()));
                }

                if !seasons_only {
                    for (id, lbl) in [
                        (CMD_FEED, "🐟 Füttern"),
                        (CMD_PLAY, "✨ Streicheln / Spielen"),
                        (CMD_YARN, "🧶 Wollknäuel werfen"),
                        (CMD_LASER, "🔴 Laserpointer"),
                        (CMD_PHOTO, "📸 Polaroid-Foto aufnehmen"),
                        (CMD_AI_RIDDLE, "🧩 KI-Rätsel"),
                        (CMD_AI_STORY, "📖 Mini-Story"),
                        (CMD_AI_BOOST, "💖 Aufmunterung"),
                    ] {
                        let t = w(lbl);
                        let _ = AppendMenuW(menu, MF_STRING, id as usize, PCWSTR(t.as_ptr()));
                    }
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                    for (id, lbl, on) in [
                        (CMD_SLEEP, "😴 Schlafmodus", sleeping),
                        (CMD_GHOST, "👻 Geistermodus (Klick-durch)", ghost),
                        (CMD_BED, "🛏 Körbchen anzeigen", bed_visible),
                    ] {
                        let fl = MF_STRING | if on { MF_CHECKED } else { MF_UNCHECKED };
                        let t = w(lbl);
                        let _ = AppendMenuW(menu, fl, id as usize, PCWSTR(t.as_ptr()));
                    }
                    let t_sw = w("❄ Saison-Welt");
                    let _ = AppendMenuW(menu, MF_POPUP, season_menu.0 as usize, PCWSTR(t_sw.as_ptr()));
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                    for (id, lbl) in [
                        (CMD_TREE, "🌳 Charakterbaum & Accessoires..."),
                        (CMD_FRIENDSHIP, "💖 Freundschaft & Gedächtnis..."),
                        (CMD_SNOOZE, "⏳ Schlummer-Timer..."),
                        (CMD_SETTINGS, "⚙ Einstellungen (Qwen 3.5 4B)..."),
                        (CMD_UPDATE, "🔄 Nach Updates suchen"),
                    ] {
                        let t = w(lbl);
                        let _ = AppendMenuW(menu, MF_STRING, id as usize, PCWSTR(t.as_ptr()));
                    }
                } else {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                    let t_upd = w("🔄 Nach Updates suchen");
                    let _ = AppendMenuW(menu, MF_STRING, CMD_UPDATE as usize, PCWSTR(t_upd.as_ptr()));
                }

                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                let t_quit = w("❌ Beenden");
                let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT as usize, PCWSTR(t_quit.as_ptr()));

                let _ = SetForegroundWindow(self.hwnd);
                let cmd_id = TrackPopupMenuEx(
                    menu,
                    (TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD).0,
                    sx,
                    sy,
                    self.hwnd,
                    None,
                )
                .0 as u32;
                let _ = DestroyMenu(menu);

                match cmd_id {
                    CMD_FEED => Some(MenuCmd::Feed),
                    CMD_PLAY => Some(MenuCmd::Play),
                    CMD_YARN => Some(MenuCmd::Yarn),
                    CMD_LASER => Some(MenuCmd::Laser),
                    CMD_PHOTO => Some(MenuCmd::Photo),
                    CMD_SLEEP => Some(MenuCmd::ToggleSleep),
                    CMD_GHOST => Some(MenuCmd::ToggleGhost),
                    CMD_BED => Some(MenuCmd::ToggleBed),
                    CMD_TREE => Some(MenuCmd::OpenTree),
                    CMD_FRIENDSHIP => Some(MenuCmd::OpenFriendship),
                    CMD_SNOOZE => Some(MenuCmd::OpenSnooze),
                    CMD_SETTINGS => Some(MenuCmd::OpenSettings),
                    CMD_UPDATE => Some(MenuCmd::CheckUpdate),
                    CMD_QUIT => Some(MenuCmd::Quit),
                    CMD_MODE_BOTH => Some(MenuCmd::SetWorldMode("cat_and_world")),
                    CMD_MODE_WORLD => Some(MenuCmd::SetWorldMode("world_only")),
                    CMD_MODE_CAT => Some(MenuCmd::SetWorldMode("cat_only")),
                    CMD_SEASON_HUB => Some(MenuCmd::OpenSeasonHub),
                    CMD_SEASON_EVENT => Some(MenuCmd::TriggerSeasonEvent),
                    CMD_SEASON_PROP => Some(MenuCmd::SpawnSeasonProp),
                    CMD_SEASON_CLEAR => Some(MenuCmd::ClearSeasonLedges),
                    CMD_RESTORE_DESKTOP => Some(MenuCmd::RestoreDesktopTheme),
                    CMD_AI_RIDDLE => Some(MenuCmd::AiRiddle),
                    CMD_AI_STORY => Some(MenuCmd::AiStory),
                    CMD_AI_BOOST => Some(MenuCmd::AiBoost),
                    CMD_THEME_AUTO => Some(MenuCmd::SetTheme("auto")),
                    CMD_THEME_WINTER => Some(MenuCmd::SetTheme("winter")),
                    CMD_THEME_SPRING => Some(MenuCmd::SetTheme("spring")),
                    CMD_THEME_SUMMER => Some(MenuCmd::SetTheme("summer")),
                    CMD_THEME_AUTUMN => Some(MenuCmd::SetTheme("autumn")),
                    CMD_THEME_HALLOWEEN => Some(MenuCmd::SetTheme("halloween")),
                    CMD_THEME_NEWYEAR => Some(MenuCmd::SetTheme("new_year")),
                    CMD_THEME_STARRY => Some(MenuCmd::SetTheme("starry_night")),
                    CMD_TOGGLE_PARTICLES => Some(MenuCmd::ToggleParticles),
                    CMD_TOGGLE_LIGHTS => Some(MenuCmd::ToggleLights),
                    CMD_TOGGLE_PILEUP => Some(MenuCmd::TogglePileup),
                    CMD_TOGGLE_PATROL => Some(MenuCmd::TogglePatrol),
                    CMD_TOGGLE_PROPS => Some(MenuCmd::ToggleProps),
                    CMD_TOGGLE_WALLPAPER => Some(MenuCmd::ToggleWallpaper),
                    CMD_TOGGLE_WINCOLORS => Some(MenuCmd::ToggleWinColors),
                    _ => None,
                }
            }
        }
    }

    impl Drop for TrayHost {
        fn drop(&mut self) {
            if self.added {
                let nid = self.fill_nid("");
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                }
            }
            if let Some(ic) = self.hicon.take() {
                unsafe {
                    let _ = DestroyIcon(ic);
                }
            }
            if !self.hwnd.0.is_null() {
                unsafe {
                    let _ = DestroyWindow(self.hwnd);
                }
            }
        }
    }
}

enum BgResult {
    ChatReply { reply: String, user_msg: String },
    Weather(Option<WeatherInfo>),
    UpdateCheck(UpdateCheckResult),
    UpdateProgress(f32),
    UpdateReady(PathBuf),
    UpdateError(String),
}

pub fn run_app(seasons_only: bool) {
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
    let mut next_frame = Instant::now();
    while running && !EXIT_REQUESTED.load(Ordering::SeqCst) {
        pump_messages();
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
                                    std::thread::spawn(move || {
                                        let _ = tx.send(BgResult::UpdateCheck(check_latest_release(None)));
                                    });
                                }
                                tray::MenuCmd::Quit => running = false,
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
                    dialogs.open(DialogPage::Chat);
                }
                WindowAction::ScaleChanged(s) => {
                    cfg.set_f64("pet.scale", s as f64);
                    cfg.save();
                }
                WindowAction::MovedCat(x, y) => {
                    cfg.set_i64("pet.x", x as i64);
                    cfg.set_i64("pet.y", y as i64);
                    cfg.save();
                }
                WindowAction::SaveBedPos(x, y) => {
                    cfg.set_i64("furniture.bed_x", x as i64);
                    cfg.set_i64("furniture.bed_y", y as i64);
                    cfg.save();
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
                        store
                            .facts()
                            .into_iter()
                            .take(10)
                            .map(|f| f.text)
                            .collect()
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
                        let (reply, _) = ask_chat_reply(
                            &cfg_bg,
                            &meta,
                            &user_name,
                            &msg_clone,
                            &hist_bg,
                            &facts_bg,
                            care_bg,
                            Some(&season_lbl),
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
                BgResult::ChatReply { reply, user_msg } => {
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
                        bubble.show(&reply, ax, ay, None);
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
            }
        }

        // Seasonal desktop wallpaper & Windows accent color (throttled, background thread)
        // Automatically applies when enabled and cleanly restores wallpaper/colors on deactivation.
        if !smoke_test && last_theme_check.elapsed() >= Duration::from_secs(2) {
            last_theme_check = Instant::now();
            let swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
            let wp = swc.desktop_wallpaper && season_world.mode.shows_world();
            let colors = swc.windows_colors && season_world.mode.shows_world();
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
            std::thread::spawn(move || {
                let _ = tx.send(BgResult::UpdateCheck(check_latest_release(None)));
            });
        }

        if last_idle_unload_t.elapsed() >= Duration::from_secs(60) {
            last_idle_unload_t = Instant::now();
            global_qwen_manager().check_idle_unload(&cfg);
        }

        tick_count += 1;
        if smoke_test && tick_count >= 5 {
            log_line("SMOKE_TEST_OK");
            break;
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
