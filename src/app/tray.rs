#[cfg(target_os = "windows")]
mod win_tray {
    use std::cell::RefCell;
    use tiny_skia::Pixmap;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{
        GetLastError, BOOL, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM,
    };
    use windows::Win32::System::Console::{
        SetConsoleCtrlHandler, CTRL_BREAK_EVENT, CTRL_CLOSE_EVENT, CTRL_C_EVENT, CTRL_LOGOFF_EVENT,
        CTRL_SHUTDOWN_EVENT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::Shell::{
        SetCurrentProcessExplicitAppUserModelID, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP,
        NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, RegisterClassW, HICON, WM_APP,
        WM_CLOSE, WM_ENDSESSION, WM_LBUTTONDBLCLK, WM_RBUTTONUP, WNDCLASSW,
    };

    use crate::gfx::layered_window::pixmap_to_hicon;

    const WM_TRAY: u32 = WM_APP + 101;
    #[derive(Debug, Clone, Copy)]
    pub enum TraySignal {
        OpenMenu,
        DoubleClick,
    }

    thread_local! {
        static TRAY_SIGNALS: RefCell<Vec<TraySignal>> = RefCell::new(Vec::new());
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
                crate::app::EXIT_REQUESTED.store(true, crate::app::Ordering::SeqCst);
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
                crate::app::EXIT_REQUESTED.store(true, crate::app::Ordering::SeqCst);
            }
            return LRESULT(0);
        }
        if msg == WM_CLOSE {
            let _ = crate::season_world::desktop_theme::restore_applied_theme_if_needed(false);
            crate::app::EXIT_REQUESTED.store(true, crate::app::Ordering::SeqCst);
            return LRESULT(0);
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    pub struct TrayHost {
        hwnd: HWND,
        hicon: Option<HICON>,
        added: bool,
        pub(in crate::app) menu: Option<crate::app::menu::Popup>,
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
                menu: None,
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

#[cfg(target_os = "windows")]
pub use win_tray::*;

#[cfg(not(target_os = "windows"))]
pub struct TrayHost;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuCmd {
    OpenLife,
    /// "✉ Post": Life dialog on the Post tab.
    OpenPost,
    Feed,
    Play,
    Yarn,
    Laser,
    Photo,
    ToggleSleep,
    ToggleGhost,
    ToggleBed,
    /// Drinnen/Draußen (WP7): cozy room backdrop vs. outdoor weather.
    ToggleIndoors,
    /// To the village on the desktop, or back home.
    ToggleVillage,
    /// The album of the year.
    OpenReview,
    OpenTree,
    OpenFriendship,
    OpenSnooze,
    /// Hide pet, snow and world for N minutes (0 = show again); the life sim keeps running.
    HideFor(u64),
    OpenSettings,
    CheckUpdate,
    Quit,
    OpenChat,
    SetWorldMode(&'static str),
    SetTheme(&'static str),
    ToggleParticles,
    /// Snow & particle preset key from `season_world::snow::PRESETS`.
    SnowPreset(&'static str),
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
    OpenDay,
    Stretch,
    HideAndSeek,
    Trick(super::play::Trick),
    ToggleToy,
    ToggleGiant,
    ToggleExplore,
    TogglePranks,
    StartBubbles,
    StartSnowball,
    NewStickyNote,
    VisionLook,
}
