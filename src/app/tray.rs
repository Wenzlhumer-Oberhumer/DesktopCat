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
const CMD_CHAT: u32 = 1099;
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
    OpenChat,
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
            let s = if crate::i18n::lang() == "en" { menu_en(s) } else { s };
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
                // Grouped menu: one-click chat on top, everything else in themed submenus.
                let sub = |items: &[(u32, &str)]| -> Option<windows::Win32::UI::WindowsAndMessaging::HMENU> {
                    let m = CreatePopupMenu().ok()?;
                    for &(id, lbl) in items {
                        let t = w(lbl);
                        let _ = AppendMenuW(m, MF_STRING, id as usize, PCWSTR(t.as_ptr()));
                    }
                    Some(m)
                };
                let add_popup = |m: windows::Win32::UI::WindowsAndMessaging::HMENU, lbl: &str| {
                    let t = w(lbl);
                    let _ = AppendMenuW(menu, MF_POPUP, m.0 as usize, PCWSTR(t.as_ptr()));
                };
                let t_chat = w("💬 Chat öffnen");
                let _ = AppendMenuW(menu, MF_STRING, CMD_CHAT as usize, PCWSTR(t_chat.as_ptr()));
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                add_popup(
                    sub(&[
                        (CMD_FEED, "🐟 Füttern"),
                        (CMD_PLAY, "✨ Streicheln / Spielen"),
                        (CMD_YARN, "🧶 Wollknäuel werfen"),
                        (CMD_LASER, "🔴 Laserpointer"),
                        (CMD_PHOTO, "📸 Polaroid-Foto"),
                    ])?,
                    "🐾 Pflege & Spielen",
                );
                add_popup(
                    sub(&[
                        (CMD_AI_RIDDLE, "🧩 KI-Rätsel"),
                        (CMD_AI_STORY, "📖 Mini-Story"),
                        (CMD_AI_BOOST, "💖 Aufmunterung"),
                    ])?,
                    "🤖 KI-Spaß",
                );
                add_popup(season_menu, "❄ Saison-Welt");
                let pet_menu = CreatePopupMenu().ok()?;
                for (id, lbl, on) in [
                    (CMD_SLEEP, "😴 Schlafmodus", sleeping),
                    (CMD_GHOST, "👻 Geistermodus (Klick-durch)", ghost),
                    (CMD_BED, "🛏 Körbchen anzeigen", bed_visible),
                ] {
                    let fl = MF_STRING | if on { MF_CHECKED } else { MF_UNCHECKED };
                    let t = w(lbl);
                    let _ = AppendMenuW(pet_menu, fl, id as usize, PCWSTR(t.as_ptr()));
                }
                let _ = AppendMenuW(pet_menu, MF_SEPARATOR, 0, PCWSTR::null());
                let t_sn = w("⏳ Schlummer-Timer...");
                let _ = AppendMenuW(pet_menu, MF_STRING, CMD_SNOOZE as usize, PCWSTR(t_sn.as_ptr()));
                add_popup(pet_menu, "🐱 Verhalten");
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                for (id, lbl) in [
                    (CMD_TREE, "🌳 Charaktere & Accessoires..."),
                    (CMD_FRIENDSHIP, "💖 Freundschaft & Gedächtnis..."),
                    (CMD_SETTINGS, "⚙ Einstellungen..."),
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
                CMD_CHAT => Some(MenuCmd::OpenChat),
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

/// English labels for the (German-authored) context menu (#14).
fn menu_en(de: &str) -> &str {
    match de {
        "🎨 Thema / Jahreszeit" => "🎨 Theme / Season",
        "🚜 Event / Schneepflug auslösen" => "🚜 Trigger event / snowplow",
        "⛄ Prop spawnen" => "⛄ Spawn prop",
        "🧹 Ablagerungen räumen" => "🧹 Clear deposits",
        "↩ Original-Desktop wiederherstellen" => "↩ Restore original desktop",
        "⚙ Saison-Welt Zentrale..." => "⚙ Season world hub...",
        "💬 Chat öffnen" => "💬 Open chat",
        "🐟 Füttern" => "🐟 Feed",
        "✨ Streicheln / Spielen" => "✨ Pet / Play",
        "🧶 Wollknäuel werfen" => "🧶 Throw yarn",
        "🔴 Laserpointer" => "🔴 Laser pointer",
        "📸 Polaroid-Foto" => "📸 Polaroid photo",
        "🐾 Pflege & Spielen" => "🐾 Care & Play",
        "🧩 KI-Rätsel" => "🧩 AI riddle",
        "📖 Mini-Story" => "📖 Mini story",
        "💖 Aufmunterung" => "💖 Cheer me up",
        "🤖 KI-Spaß" => "🤖 AI fun",
        "❄ Saison-Welt" => "❄ Season world",
        "😴 Schlafmodus" => "😴 Sleep mode",
        "👻 Geistermodus (Klick-durch)" => "👻 Ghost mode (click-through)",
        "🛏 Körbchen anzeigen" => "🛏 Show bed",
        "⏳ Schlummer-Timer..." => "⏳ Snooze timer...",
        "🐱 Verhalten" => "🐱 Behavior",
        "🌳 Charaktere & Accessoires..." => "🌳 Characters & accessories...",
        "💖 Freundschaft & Gedächtnis..." => "💖 Friendship & memory...",
        "⚙ Einstellungen..." => "⚙ Settings...",
        "🔄 Nach Updates suchen" => "🔄 Check for updates",
        "❌ Beenden" => "❌ Quit",
        other => other,
    }
}
