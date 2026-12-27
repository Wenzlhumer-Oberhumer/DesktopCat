use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use tiny_skia::Pixmap;

#[derive(Debug, Clone, Copy)]
pub struct MonitorRect {
    pub full: (i32, i32, i32, i32), // (x, y, w, h)
    pub work: (i32, i32, i32, i32), // (x, y, w, h)
    pub is_primary: bool,
}

impl MonitorRect {
    /// Resolution-based DPI scale factor so overlays, props, and the cat scale
    /// comfortably on 1440p and 4K displays (1080p -> 1.0, 1440p -> 1.24, 4K -> 1.72).
    pub fn dpi_scale(&self) -> f32 {
        let h_scale = (self.full.3 as f32 / 1080.0).clamp(1.0, 2.2);
        1.0 + (h_scale - 1.0) * 0.72
    }

    /// The same for cards and bubbles, times the player's text size – as far as a card still fits.
    pub fn text_scale(&self) -> f32 {
        let room = (self.work.2 as f32 / 460.0).min(self.work.3 as f32 / 330.0).max(1.0);
        (self.dpi_scale() * crate::theme::text_scale()).min(room)
    }
}

#[derive(Debug, Clone)]
pub enum WinEventKind {
    MouseMove { x: i32, y: i32, gx: i32, gy: i32, left_down: bool },
    MouseLeave,
    LeftDown { x: i32, y: i32, gx: i32, gy: i32 },
    LeftUp { x: i32, y: i32, gx: i32, gy: i32 },
    LeftDoubleClick { x: i32, y: i32, gx: i32, gy: i32 },
    RightUp { x: i32, y: i32, gx: i32, gy: i32 },
    Wheel { delta: i32, ctrl: bool, shift: bool },
    KeyDown { vk: u16, ctrl: bool, shift: bool },
    Char { ch: char },
    KillFocus,
    CloseRequested,
}

#[derive(Debug, Clone)]
pub struct WinEvent {
    pub hwnd: isize,
    pub kind: WinEventKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorShape {
    Arrow,
    Hand,
    ClosedHand,
    IBeam,
}

thread_local! {
    static EVENT_QUEUE: RefCell<VecDeque<WinEvent>> = RefCell::new(VecDeque::new());
    static CURSOR_MAP: RefCell<HashMap<isize, CursorShape>> = RefCell::new(HashMap::new());
    static TRACKED_HWNDS: RefCell<HashMap<isize, bool>> = RefCell::new(HashMap::new());
    static HIGH_SURROGATES: RefCell<HashMap<isize, u16>> = RefCell::new(HashMap::new());
}

// A Unicode window receives one UTF-16 code unit per WM_CHAR.
fn decode_wm_char(hwnd: isize, unit: u16) -> Option<char> {
    HIGH_SURROGATES.with(|pending| {
        let mut pending = pending.borrow_mut();
        let high = pending.remove(&hwnd);
        match unit {
            0xd800..=0xdbff => {
                pending.insert(hwnd, unit);
                None
            }
            0xdc00..=0xdfff => char::decode_utf16([high?, unit]).next()?.ok(),
            _ => char::from_u32(unit as u32),
        }
    })
}

pub fn push_event(hwnd: isize, kind: WinEventKind) {
    EVENT_QUEUE.with(|q| q.borrow_mut().push_back(WinEvent { hwnd, kind }));
}

pub fn drain_events() -> Vec<WinEvent> {
    EVENT_QUEUE.with(|q| q.borrow_mut().drain(..).collect())
}

/// Pure helper checking whether `win_rect` `(wx, wy, ww, wh)` covers a monitor's
/// `mon_full` `(mx, my, mw, mh)` as a fullscreen / borderless-fullscreen window.
/// A window is ONLY fullscreen on `mon_full` if ALL FOUR edges reach or extend
/// past `mon_full` within a 4px borderless margin tolerance.
/// Normal maximized windows (even on 4K where a 60px taskbar leaves 97.2% area)
/// fail the edge check and return `false`.
pub fn rect_covers_monitor(
    win_rect: (i32, i32, i32, i32),
    mon_full: (i32, i32, i32, i32),
) -> bool {
    let (wx, wy, ww, wh) = win_rect;
    let (mx, my, mw, mh) = mon_full;
    if ww <= 0 || wh <= 0 || mw <= 0 || mh <= 0 {
        return false;
    }
    const TOL: i32 = 4;
    let w_right = wx.saturating_add(ww);
    let w_bottom = wy.saturating_add(wh);
    let m_right = mx.saturating_add(mw);
    let m_bottom = my.saturating_add(mh);

    wx <= mx.saturating_add(TOL)
        && wy <= my.saturating_add(TOL)
        && w_right >= m_right.saturating_sub(TOL)
        && w_bottom >= m_bottom.saturating_sub(TOL)
}

/// Stricter fullscreen check that also considers the monitor's work area
/// `mon_work` `(kx, ky, kw, kh)` so maximized windows respecting even a thin or
/// auto-hidden taskbar are never misclassified as fullscreen.
pub fn rect_covers_monitor_with_work(
    win_rect: (i32, i32, i32, i32),
    mon_full: (i32, i32, i32, i32),
    mon_work: (i32, i32, i32, i32),
) -> bool {
    if !rect_covers_monitor(win_rect, mon_full) {
        return false;
    }
    let (wx, wy, ww, wh) = win_rect;
    let (mx, my, mw, mh) = mon_full;
    let (kx, ky, kw, kh) = mon_work;
    if kw <= 0 || kh <= 0 || mon_work == mon_full {
        return true;
    }
    let w_right = wx.saturating_add(ww);
    let w_bottom = wy.saturating_add(wh);
    let m_right = mx.saturating_add(mw);
    let m_bottom = my.saturating_add(mh);
    let k_right = kx.saturating_add(kw);
    let k_bottom = ky.saturating_add(kh);

    // If a taskbar reserves space on an edge and the window stops at or inside
    // that work-area edge, it is a maximized desktop window, not fullscreen.
    if k_bottom < m_bottom && w_bottom <= k_bottom {
        return false;
    }
    if ky > my && wy >= ky {
        return false;
    }
    if kx > mx && wx >= kx {
        return false;
    }
    if k_right < m_right && w_right <= k_right {
        return false;
    }
    true
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use std::ffi::c_void;
    use std::sync::Once;
    use windows::core::{PCSTR, PCWSTR};
    use windows::Win32::Foundation::{
        BOOL, COLORREF, HGLOBAL, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
    };
    use windows::Win32::Graphics::Dwm::{
        DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
    };
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject,
        EndPaint, EnumDisplayMonitors, GetDC, GetMonitorInfoW, MonitorFromPoint,
        MonitorFromWindow, ReleaseDC, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, HMONITOR,
        MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, PAINTSTRUCT, SRCCOPY,
    };
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetDoubleClickTime, GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE,
        TRACKMOUSEEVENT, VK_CONTROL, VK_SHIFT,
    };
    const WM_MOUSELEAVE: u32 = 0x02A3;
    use windows::Win32::UI::Shell::{
        SHQueryUserNotificationState, ShellExecuteW, QUNS_PRESENTATION_MODE,
        QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateIconIndirect, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
        EnumWindows, GetClassNameW, GetCursorPos, GetDesktopWindow, GetForegroundWindow,
        GetShellWindow, GetSystemMetrics, GetWindowLongPtrW, GetWindowLongW, GetWindowRect,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible, LoadCursorW, PeekMessageW,
        RegisterClassExW, SetCursor, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
        ShowWindow, TranslateMessage, UpdateLayeredWindow, CS_DBLCLKS, GWL_EXSTYLE, HICON,
        HWND_NOTOPMOST, HWND_TOPMOST, ICONINFO, IDC_ARROW, IDC_HAND, IDC_IBEAM, IDC_SIZEALL, MSG,
        PM_REMOVE, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WM_CHAR,
        WM_CLOSE, WM_DESTROY, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
        WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR,
        WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        WS_EX_TRANSPARENT, WS_POPUP, SetLayeredWindowAttributes, LWA_ALPHA, WS_EX_NOREDIRECTIONBITMAP,
        SWP_NOZORDER,
    };

    const CLASS_NAME: &str = "DesktopCatLayeredWindowClass";
    static REG_ONCE: Once = Once::new();

    /// Enables Per-Monitor DPI Awareness V2 dynamically via `user32.dll` so
    /// multi-monitor coordinates (including negative left-monitor coords and
    /// mixed 1080p + 4K setups) use real physical pixels without virtualization.
    pub fn enable_dpi_awareness() {
        unsafe {
            let user32 = to_wide("user32.dll");
            if let Ok(hmod) = GetModuleHandleW(PCWSTR(user32.as_ptr())) {
                if let Some(proc) = GetProcAddress(
                    hmod,
                    PCSTR(b"SetProcessDpiAwarenessContext\0".as_ptr()),
                ) {
                    type SetDpiCtxFn = unsafe extern "system" fn(isize) -> BOOL;
                    let func: SetDpiCtxFn = std::mem::transmute(proc);
                    // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 (-4), fallback PER_MONITOR_AWARE (-3)
                    if !func(-4isize).as_bool() {
                        let _ = func(-3isize);
                    }
                    return;
                }
                if let Some(proc) =
                    GetProcAddress(hmod, PCSTR(b"SetProcessDPIAware\0".as_ptr()))
                {
                    type SetDpiAwareFn = unsafe extern "system" fn() -> BOOL;
                    let func: SetDpiAwareFn = std::mem::transmute(proc);
                    let _ = func();
                }
            }
        }
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn key_down(vk: i32) -> bool {
        unsafe { (GetKeyState(vk) as u16 & 0x8000) != 0 }
    }

    fn signed_lo_hi(lp: LPARAM) -> (i32, i32) {
        let x = (lp.0 & 0xFFFF) as i16 as i32;
        let y = ((lp.0 >> 16) & 0xFFFF) as i16 as i32;
        (x, y)
    }

    fn cursor_screen() -> (i32, i32) {
        let mut pt = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut pt);
        }
        (pt.x, pt.y)
    }

    unsafe extern "system" fn wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let id = hwnd.0 as isize;
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(hwnd, &mut ps);
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_SETCURSOR => {
                let shape = CURSOR_MAP.with(|m| m.borrow().get(&id).copied().unwrap_or(CursorShape::Arrow));
                let res_id = match shape {
                    CursorShape::Arrow => IDC_ARROW,
                    CursorShape::Hand => IDC_HAND,
                    CursorShape::ClosedHand => IDC_SIZEALL,
                    CursorShape::IBeam => IDC_IBEAM,
                };
                if let Ok(hcur) = LoadCursorW(None, res_id) {
                    SetCursor(hcur);
                    return LRESULT(1);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_MOUSEMOVE => {
                let already = TRACKED_HWNDS.with(|m| m.borrow().get(&id).copied().unwrap_or(false));
                if !already {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                    TRACKED_HWNDS.with(|m| m.borrow_mut().insert(id, true));
                }
                let (x, y) = signed_lo_hi(lparam);
                let (gx, gy) = cursor_screen();
                let left_down = (wparam.0 & 0x0001) != 0;
                push_event(id, WinEventKind::MouseMove { x, y, gx, gy, left_down });
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                TRACKED_HWNDS.with(|m| m.borrow_mut().insert(id, false));
                push_event(id, WinEventKind::MouseLeave);
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let (x, y) = signed_lo_hi(lparam);
                let (gx, gy) = cursor_screen();
                push_event(id, WinEventKind::LeftDown { x, y, gx, gy });
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let (x, y) = signed_lo_hi(lparam);
                let (gx, gy) = cursor_screen();
                push_event(id, WinEventKind::LeftUp { x, y, gx, gy });
                LRESULT(0)
            }
            WM_LBUTTONDBLCLK => {
                let (x, y) = signed_lo_hi(lparam);
                let (gx, gy) = cursor_screen();
                push_event(id, WinEventKind::LeftDoubleClick { x, y, gx, gy });
                LRESULT(0)
            }
            WM_RBUTTONUP => {
                let (x, y) = signed_lo_hi(lparam);
                let (gx, gy) = cursor_screen();
                push_event(id, WinEventKind::RightUp { x, y, gx, gy });
                LRESULT(0)
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam.0 >> 16) as i16) as i32;
                let ctrl = key_down(VK_CONTROL.0 as i32);
                let shift = key_down(VK_SHIFT.0 as i32);
                push_event(id, WinEventKind::Wheel { delta, ctrl, shift });
                LRESULT(0)
            }
            WM_KEYDOWN => {
                let vk = wparam.0 as u16;
                let ctrl = key_down(VK_CONTROL.0 as i32);
                let shift = key_down(VK_SHIFT.0 as i32);
                push_event(id, WinEventKind::KeyDown { vk, ctrl, shift });
                LRESULT(0)
            }
            WM_CHAR => {
                if let Some(ch) = decode_wm_char(id, wparam.0 as u16) {
                    push_event(id, WinEventKind::Char { ch });
                }
                LRESULT(0)
            }
            WM_KILLFOCUS => {
                HIGH_SURROGATES.with(|m| m.borrow_mut().remove(&id));
                push_event(id, WinEventKind::KillFocus);
                LRESULT(0)
            }
            WM_CLOSE => {
                push_event(id, WinEventKind::CloseRequested);
                LRESULT(0)
            }
            WM_DESTROY => {
                HIGH_SURROGATES.with(|m| m.borrow_mut().remove(&id));
                CURSOR_MAP.with(|m| m.borrow_mut().remove(&id));
                TRACKED_HWNDS.with(|m| m.borrow_mut().remove(&id));
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    fn ensure_class_registered() {
        REG_ONCE.call_once(|| unsafe {
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let cls = to_wide(CLASS_NAME);
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_DBLCLKS,
                lpfnWndProc: Some(wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst.into(),
                hIcon: Default::default(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                hbrBackground: Default::default(),
                lpszMenuName: PCWSTR::null(),
                lpszClassName: PCWSTR(cls.as_ptr()),
                hIconSm: Default::default(),
            };
            RegisterClassExW(&wc);
        });
    }

    pub struct LayeredWindow {
        hwnd: HWND,
        mem_dc: HDC,
        hbitmap: HBITMAP,
        old_obj: HGDIOBJ,
        bits: *mut u8,
        dib_w: i32,
        dib_h: i32,
        visible: bool,
        /// false for a `Presenter` sharing another window's HWND (must not destroy it).
        owns_hwnd: bool,
        /// Last rect set by `present_gpu` (composited windows are placed with SetWindowPos).
        placed: (i32, i32, i32, i32),
    }

    /// Draws into an existing layered window from another thread with its own DIB.
    /// UpdateLayeredWindow is safe to call off the window's owning thread.
    pub struct Presenter(LayeredWindow);
    // SAFETY: only holds an HWND (process-global handle) + a DIB/DC used exclusively by the owning thread.
    unsafe impl Send for Presenter {}

    impl Presenter {
        pub fn present(&mut self, pm: &Pixmap, x: i32, y: i32, global_alpha: f32) {
            self.0.present(pm, x, y, global_alpha);
        }

        pub fn hwnd(&self) -> HWND {
            self.0.hwnd
        }

        /// GPU path (#17): place the composited window, then Direct2D draws and presents
        /// on the GPU. Returns false if the GPU failed.
        pub fn present_gpu(
            &mut self,
            gpu: &mut crate::gfx::d2d::GpuTarget,
            w: i32,
            h: i32,
            x: i32,
            y: i32,
            draw: impl FnOnce(&mut crate::gfx::Canvas),
        ) -> bool {
            let win = &mut self.0;
            if win.placed != (x, y, w, h) {
                unsafe {
                    let _ = SetWindowPos(win.hwnd, None, x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
                }
                win.placed = (x, y, w, h);
            }
            gpu.frame(w as u32, h as u32, |g| {
                let mut dummy = Pixmap::new(1, 1).expect("1x1 pixmap");
                draw(&mut crate::gfx::Canvas::new_gpu(&mut dummy, g));
            })
        }
    }

    impl LayeredWindow {
        /// Click-through overlay window for GPU rendering (#17): no redirection bitmap, the
        /// DirectComposition swapchain is its only content. LWA_ALPHA keeps it "layered" so
        /// WS_EX_TRANSPARENT still passes clicks through.
        pub fn new_composited(title: &str, topmost: bool) -> Self {
            let w = Self::create(title, topmost, true, true, WS_EX_NOREDIRECTIONBITMAP);
            unsafe {
                let _ = SetLayeredWindowAttributes(w.hwnd, COLORREF(0), 255, LWA_ALPHA);
            }
            w
        }

        pub fn new(title: &str, topmost: bool, click_through: bool, no_activate: bool) -> Self {
            Self::create(title, topmost, click_through, no_activate, Default::default())
        }

        fn create(
            title: &str,
            topmost: bool,
            click_through: bool,
            no_activate: bool,
            extra: windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE,
        ) -> Self {
            ensure_class_registered();
            let cls = to_wide(CLASS_NAME);
            let ttl = to_wide(title);
            let mut ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | extra;
            if topmost {
                ex |= WS_EX_TOPMOST;
            }
            if click_through {
                ex |= WS_EX_TRANSPARENT;
            }
            if no_activate {
                ex |= WS_EX_NOACTIVATE;
            }
            unsafe {
                let hinst = GetModuleHandleW(None).unwrap_or_default();
                let hwnd = CreateWindowExW(
                    ex,
                    PCWSTR(cls.as_ptr()),
                    PCWSTR(ttl.as_ptr()),
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    None,
                    None,
                    hinst,
                    None,
                )
                .expect("CreateWindowExW failed");
                Self {
                    hwnd,
                    mem_dc: HDC::default(),
                    hbitmap: HBITMAP::default(),
                    old_obj: HGDIOBJ::default(),
                    bits: std::ptr::null_mut(),
                    dib_w: 0,
                    dib_h: 0,
                    visible: false,
                    owns_hwnd: true,
                    placed: (0, 0, 0, 0),
                }
            }
        }

        pub fn id(&self) -> isize {
            self.hwnd.0 as isize
        }

        pub fn presenter(&self) -> Presenter {
            Presenter(LayeredWindow {
                hwnd: self.hwnd,
                mem_dc: HDC::default(),
                hbitmap: HBITMAP::default(),
                old_obj: HGDIOBJ::default(),
                bits: std::ptr::null_mut(),
                dib_w: 0,
                dib_h: 0,
                visible: true,
                owns_hwnd: false,
                placed: (0, 0, 0, 0),
            })
        }

        pub fn hwnd(&self) -> HWND {
            self.hwnd
        }

        pub fn is_visible(&self) -> bool {
            self.visible
        }

        pub fn set_cursor(&self, shape: CursorShape) {
            CURSOR_MAP.with(|m| m.borrow_mut().insert(self.id(), shape));
        }

        pub fn set_capture(&self, on: bool) {
            unsafe {
                if on {
                    SetCapture(self.hwnd);
                } else {
                    let _ = ReleaseCapture();
                }
            }
        }

        pub fn show(&mut self) {
            if !self.visible {
                self.visible = true;
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                }
            }
        }

        pub fn hide(&mut self) {
            if self.visible {
                self.visible = false;
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
            }
        }

        pub fn raise(&self, topmost: bool) {
            unsafe {
                let insert_after = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
                let _ = SetWindowPos(
                    self.hwnd,
                    insert_after,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }

        pub fn set_topmost(&self, topmost: bool) {
            self.raise(topmost);
        }

        /// Put this window directly below `above` in the Z-order (same topmost band).
        pub fn place_below(&self, above: isize) {
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    HWND(above as _),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }

        pub fn set_click_through(&self, on: bool) {
            unsafe {
                let cur = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
                let flag = WS_EX_TRANSPARENT.0 as isize;
                let next = if on { cur | flag } else { cur & !flag };
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, next);
            }
        }

        pub fn force_foreground(&self) {
            focus_window(self.id());
        }

        fn ensure_dib(&mut self, w: i32, h: i32) {
            if self.dib_w == w && self.dib_h == h && !self.bits.is_null() {
                return;
            }
            self.free_dib();
            unsafe {
                let screen_dc = GetDC(None);
                let mem_dc = CreateCompatibleDC(screen_dc);
                let bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w,
                        biHeight: -h, // top-down
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        biSizeImage: 0,
                        biXPelsPerMeter: 0,
                        biYPelsPerMeter: 0,
                        biClrUsed: 0,
                        biClrImportant: 0,
                    },
                    bmiColors: [Default::default()],
                };
                let mut bits: *mut c_void = std::ptr::null_mut();
                let hbmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
                    .expect("CreateDIBSection failed");
                let old = SelectObject(mem_dc, hbmp);
                let _ = ReleaseDC(None, screen_dc);
                self.mem_dc = mem_dc;
                self.hbitmap = hbmp;
                self.old_obj = old;
                self.bits = bits as *mut u8;
                self.dib_w = w;
                self.dib_h = h;
            }
        }

        fn free_dib(&mut self) {
            unsafe {
                if !self.mem_dc.0.is_null() {
                    if !self.old_obj.0.is_null() {
                        SelectObject(self.mem_dc, self.old_obj);
                    }
                    if !self.hbitmap.0.is_null() {
                        let _ = DeleteObject(self.hbitmap);
                    }
                    let _ = DeleteDC(self.mem_dc);
                }
            }
            self.mem_dc = HDC::default();
            self.hbitmap = HBITMAP::default();
            self.old_obj = HGDIOBJ::default();
            self.bits = std::ptr::null_mut();
            self.dib_w = 0;
            self.dib_h = 0;
        }

        pub fn present(&mut self, pm: &Pixmap, x: i32, y: i32, global_alpha: f32) {
            let w = pm.width() as i32;
            let h = pm.height() as i32;
            if w <= 0 || h <= 0 {
                return;
            }
            self.ensure_dib(w, h);
            let src = pm.pixels();
            let count = (w * h) as usize;
            unsafe {
                // RGBA → BGRA as one u32 op per pixel (auto-vectorizes; per-byte was ~4x slower on 4K).
                let dst = std::slice::from_raw_parts_mut(self.bits as *mut u32, count);
                let src_u32: &[u32] = std::slice::from_raw_parts(src.as_ptr() as *const u32, count);
                for (d, &v) in dst.iter_mut().zip(src_u32) {
                    *d = (v & 0xFF00_FF00) | ((v >> 16) & 0xFF) | ((v & 0xFF) << 16);
                }
            }
            self.update_layered(x, y, w, h, global_alpha);
        }

        fn update_layered(&self, x: i32, y: i32, w: i32, h: i32, global_alpha: f32) {
            unsafe {
                let pt_dst = POINT { x, y };
                let sz = SIZE { cx: w, cy: h };
                let pt_src = POINT { x: 0, y: 0 };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: (global_alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                let _ = UpdateLayeredWindow(
                    self.hwnd,
                    HDC::default(),
                    Some(&pt_dst),
                    Some(&sz),
                    self.mem_dc,
                    Some(&pt_src),
                    COLORREF(0),
                    Some(&blend),
                    ULW_ALPHA,
                );
            }
        }
    }

    impl Drop for LayeredWindow {
        fn drop(&mut self) {
            self.free_dib();
            unsafe {
                if self.owns_hwnd && !self.hwnd.0.is_null() {
                    let _ = DestroyWindow(self.hwnd);
                }
            }
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum HotkeyAction {
        Chat,
        ToggleGhost,
        ToggleSeason,
        Polaroid,
        VisionLook,
        /// Kylie's menu, without a right click.
        Menu,
        /// The keyboard goes to the next thing on the desktop.
        NextThing,
    }

    /// Gives one of our own windows the keyboard.
    pub fn focus_window(id: isize) {
        let hwnd = HWND(id as *mut _);
        unsafe {
            let fg = GetForegroundWindow();
            if fg.0.is_null() || fg == hwnd {
                let _ = SetForegroundWindow(hwnd);
                return;
            }
            let fg_tid = GetWindowThreadProcessId(fg, None);
            let cur_tid = GetCurrentThreadId();
            if fg_tid != cur_tid {
                let _ = AttachThreadInput(cur_tid, fg_tid, true);
                let _ = SetForegroundWindow(hwnd);
                let _ = AttachThreadInput(cur_tid, fg_tid, false);
            } else {
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }

    /// Bitmask of triggered global hotkeys; drained via `drain_hotkeys()`.
    pub static HOTKEY_MASK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

    const HK_CHAT_BIT: u32 = 1 << 0;
    const HK_GHOST_BIT: u32 = 1 << 1;
    const HK_SEASON_BIT: u32 = 1 << 2;
    const HK_POLAROID_BIT: u32 = 1 << 3;
    const HK_VISION_BIT: u32 = 1 << 4;
    const HK_MENU_BIT: u32 = 1 << 5;
    const HK_NEXT_BIT: u32 = 1 << 6;

    pub fn register_global_hotkeys() {
        use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT};
        let mods = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
        unsafe {
            let _ = RegisterHotKey(None, 1, mods, b'C' as u32);
            let _ = RegisterHotKey(None, 2, mods, b'K' as u32);
            let _ = RegisterHotKey(None, 3, mods, b'G' as u32);
            let _ = RegisterHotKey(None, 4, mods, b'S' as u32);
            let _ = RegisterHotKey(None, 5, mods, b'P' as u32);
            let _ = RegisterHotKey(None, 6, mods, b'V' as u32);
            // Not M, E or Q: with AltGr those type µ, € and @ on German keyboards.
            let _ = RegisterHotKey(None, 7, mods, b'D' as u32);
            let _ = RegisterHotKey(None, 8, mods, b'N' as u32);
        }
    }

    pub fn register_chat_hotkey() {
        register_global_hotkeys();
    }

    pub fn take_hotkey() -> bool {
        let prev = HOTKEY_MASK.fetch_and(!HK_CHAT_BIT, std::sync::atomic::Ordering::Relaxed);
        (prev & HK_CHAT_BIT) != 0
    }

    pub fn drain_hotkeys() -> Vec<HotkeyAction> {
        let mask = HOTKEY_MASK.swap(0, std::sync::atomic::Ordering::Relaxed);
        let mut out = Vec::new();
        if (mask & HK_CHAT_BIT) != 0 {
            out.push(HotkeyAction::Chat);
        }
        if (mask & HK_GHOST_BIT) != 0 {
            out.push(HotkeyAction::ToggleGhost);
        }
        if (mask & HK_SEASON_BIT) != 0 {
            out.push(HotkeyAction::ToggleSeason);
        }
        if (mask & HK_POLAROID_BIT) != 0 {
            out.push(HotkeyAction::Polaroid);
        }
        if (mask & HK_VISION_BIT) != 0 {
            out.push(HotkeyAction::VisionLook);
        }
        if (mask & HK_MENU_BIT) != 0 {
            out.push(HotkeyAction::Menu);
        }
        if (mask & HK_NEXT_BIT) != 0 {
            out.push(HotkeyAction::NextThing);
        }
        out
    }

    pub fn pump_messages() {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_HOTKEY {
                    let bit = match msg.wParam.0 {
                        1 | 2 => HK_CHAT_BIT,
                        3 => HK_GHOST_BIT,
                        4 => HK_SEASON_BIT,
                        5 => HK_POLAROID_BIT,
                        6 => HK_VISION_BIT,
                        7 => HK_MENU_BIT,
                        8 => HK_NEXT_BIT,
                        _ => 0,
                    };
                    if bit != 0 {
                        HOTKEY_MASK.fetch_or(bit, std::sync::atomic::Ordering::Relaxed);
                    }
                    continue;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    unsafe extern "system" fn enum_mon_cb(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let list = &mut *(data.0 as *mut Vec<MonitorRect>);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            let r = mi.rcMonitor;
            let w = mi.rcWork;
            list.push(MonitorRect {
                full: (r.left, r.top, r.right - r.left, r.bottom - r.top),
                work: (w.left, w.top, w.right - w.left, w.bottom - w.top),
                is_primary: (mi.dwFlags & 1) != 0,
            });
        }
        BOOL(1)
    }

    pub fn all_monitors() -> Vec<MonitorRect> {
        let mut list = Vec::new();
        unsafe {
            let _ = EnumDisplayMonitors(
                None,
                None,
                Some(enum_mon_cb),
                LPARAM(&mut list as *mut _ as isize),
            );
        }
        if list.is_empty() {
            list.push(MonitorRect {
                full: (0, 0, 1920, 1080),
                work: (0, 0, 1920, 1040),
                is_primary: true,
            });
        }
        list
    }

    pub fn primary_monitor() -> MonitorRect {
        let all = all_monitors();
        all.iter()
            .copied()
            .find(|m| m.is_primary)
            .unwrap_or(all[0])
    }

    /// Is any part of the desktop in `rect` free of other programs' windows? Checked at 15 points.
    pub fn desktop_seen(rect: (i32, i32, i32, i32)) -> bool {
        use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, WindowFromPoint, GA_ROOT};
        let (x, y, w, h) = rect;
        (0..15).any(|i| unsafe {
            let at = WindowFromPoint(POINT { x: x + w * (1 + 2 * (i % 5)) / 10, y: y + h * (1 + 2 * (i / 5)) / 6 });
            let root = GetAncestor(at, GA_ROOT);
            let mut buf = [0u16; 32];
            let n = GetClassNameW(root, &mut buf).max(0) as usize;
            matches!(String::from_utf16_lossy(&buf[..n]).as_str(), "" | "Progman" | "WorkerW" | CLASS_NAME)
        })
    }

    pub fn monitor_for_point(x: i32, y: i32) -> MonitorRect {
        unsafe {
            let hmon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                let r = mi.rcMonitor;
                let w = mi.rcWork;
                return MonitorRect {
                    full: (r.left, r.top, r.right - r.left, r.bottom - r.top),
                    work: (w.left, w.top, w.right - w.left, w.bottom - w.top),
                    is_primary: (mi.dwFlags & 1) != 0,
                };
            }
        }
        primary_monitor()
    }

    pub fn virtual_screen_rect() -> (i32, i32, i32, i32) {
        unsafe {
            let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
            if w > 0 && h > 0 {
                (x, y, w, h)
            } else {
                primary_monitor().full
            }
        }
    }

    pub fn cursor_pos() -> (i32, i32) {
        cursor_screen()
    }

    /// Returns sorted, deduplicated indices into `all_monitors()` for every monitor
    /// that currently has any visible, non-minimized, non-cloaked, non-shell fullscreen
    /// window, or when Windows reports an active fullscreen/presentation notification state.
    pub fn fullscreen_monitor_indices(ignore_hwnds: &[isize]) -> Vec<usize> {
        // Measuring and looking (DESKTOPCAT_TEST) go on behind a maximised window.
        if std::env::var_os("DESKTOPCAT_TEST").is_some() {
            return Vec::new();
        }
        let monitors = all_monitors();
        if monitors.is_empty() {
            return Vec::new();
        }

        struct FsCtx<'a> {
            ignore: &'a [isize],
            monitors: &'a [MonitorRect],
            desktop: HWND,
            shell: HWND,
            found: Vec<usize>,
        }

        unsafe extern "system" fn enum_fs_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let ctx = &mut *(lparam.0 as *mut FsCtx<'_>);
            if hwnd == ctx.desktop || hwnd == ctx.shell {
                return BOOL(1);
            }
            let id = hwnd.0 as isize;
            if ctx.ignore.contains(&id) {
                return BOOL(1);
            }
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return BOOL(1);
            }

            // Skip click-through overlays (e.g. our own overlays, GPU/FPS overlays, dimmers)
            let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            if (ex_style & WS_EX_TRANSPARENT.0) != 0 {
                return BOOL(1);
            }

            let mut cloaked: u32 = 0;
            let _ = DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut _,
                std::mem::size_of::<u32>() as u32,
            );
            if cloaked != 0 {
                return BOOL(1);
            }

            let mut buf = [0u16; 96];
            let n = GetClassNameW(hwnd, &mut buf);
            let cls = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
            if matches!(
                cls.as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "Windows.UI.Core.CoreWindow"
                    | CLASS_NAME
            ) {
                return BOOL(1);
            }

            let mut r = RECT::default();
            let dwm_ok = DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut r as *mut RECT as *mut _,
                std::mem::size_of::<RECT>() as u32,
            )
            .is_ok();
            if !dwm_ok || r.right <= r.left || r.bottom <= r.top {
                if GetWindowRect(hwnd, &mut r).is_err() {
                    return BOOL(1);
                }
            }
            let win_rect = (r.left, r.top, r.right - r.left, r.bottom - r.top);
            if win_rect.2 <= 0 || win_rect.3 <= 0 {
                return BOOL(1);
            }

            for (idx, mon) in ctx.monitors.iter().enumerate() {
                if !ctx.found.contains(&idx)
                    && rect_covers_monitor_with_work(win_rect, mon.full, mon.work)
                {
                    ctx.found.push(idx);
                }
            }
            BOOL(1)
        }

        let mut ctx = FsCtx {
            ignore: ignore_hwnds,
            monitors: &monitors,
            desktop: unsafe { GetDesktopWindow() },
            shell: unsafe { GetShellWindow() },
            found: Vec::new(),
        };

        unsafe {
            let _ = EnumWindows(Some(enum_fs_proc), LPARAM(&mut ctx as *mut _ as isize));

            // Also check Windows shell fullscreen / D3D exclusive / presentation state.
            // Intentionally ignore QUNS_BUSY which fires transiently on normal desktop videos/dialogs.
            if let Ok(state) = SHQueryUserNotificationState() {
                if state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE {
                    let fg = GetForegroundWindow();
                    let mut matched_fg = false;
                    if !fg.0.is_null()
                        && fg != ctx.desktop
                        && fg != ctx.shell
                        && !ignore_hwnds.contains(&(fg.0 as isize))
                    {
                        let hmon = MonitorFromWindow(fg, MONITOR_DEFAULTTONULL);
                        if !hmon.0.is_null() {
                            let mut mi = MONITORINFO {
                                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                                ..Default::default()
                            };
                            if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                                let mr = mi.rcMonitor;
                                let fg_full =
                                    (mr.left, mr.top, mr.right - mr.left, mr.bottom - mr.top);
                                if let Some(idx) = monitors.iter().position(|m| m.full == fg_full) {
                                    if !ctx.found.contains(&idx) {
                                        ctx.found.push(idx);
                                    }
                                    matched_fg = true;
                                }
                            }
                        }
                    }
                    if !matched_fg {
                        for idx in 0..monitors.len() {
                            if !ctx.found.contains(&idx) {
                                ctx.found.push(idx);
                            }
                        }
                    }
                }
            }
        }

        ctx.found.sort_unstable();
        ctx.found.dedup();
        ctx.found
    }

    pub fn is_fullscreen_foreground() -> bool {
        !fullscreen_monitor_indices(&[]).is_empty()
    }

    pub fn capture_screen_bgra(x: i32, y: i32, w: i32, h: i32) -> Option<Pixmap> {
        if w <= 0 || h <= 0 {
            return None;
        }
        unsafe {
            let screen_dc = GetDC(None);
            let mem_dc = CreateCompatibleDC(screen_dc);
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                bmiColors: [Default::default()],
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let Ok(hbmp) = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(mem_dc);
                let _ = ReleaseDC(None, screen_dc);
                return None;
            };
            let old = SelectObject(mem_dc, hbmp);
            let _ = BitBlt(mem_dc, 0, 0, w, h, screen_dc, x, y, SRCCOPY);
            let mut pm = Pixmap::new(w as u32, h as u32)?;
            let src = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
            for (i, dst) in pm.pixels_mut().iter_mut().enumerate() {
                let o = i * 4;
                let b = src[o];
                let g = src[o + 1];
                let r = src[o + 2];
                *dst = tiny_skia::PremultipliedColorU8::from_rgba(r, g, b, 255)
                    .unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);
            }
            SelectObject(mem_dc, old);
            let _ = DeleteObject(hbmp);
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
            Some(pm)
        }
    }

    pub fn clipboard_get_text() -> Option<String> {
        unsafe {
            if OpenClipboard(None).is_err() {
                return None;
            }
            let mut out = None;
            if let Ok(h) = GetClipboardData(13) {
                // CF_UNICODETEXT = 13
                let hg = HGLOBAL(h.0);
                let ptr = GlobalLock(hg) as *const u16;
                if !ptr.is_null() {
                    let mut len = 0usize;
                    while *ptr.add(len) != 0 {
                        len += 1;
                    }
                    let slice = std::slice::from_raw_parts(ptr, len);
                    out = Some(String::from_utf16_lossy(slice));
                    let _ = GlobalUnlock(hg);
                }
            }
            let _ = CloseClipboard();
            out
        }
    }

    pub fn clipboard_set_pixmap_white(pm: &Pixmap) -> bool {
        let w = pm.width() as i32;
        let h = pm.height() as i32;
        if w <= 0 || h <= 0 {
            return false;
        }
        let header_sz = std::mem::size_of::<BITMAPINFOHEADER>();
        let pixel_bytes = (w * h * 4) as usize;
        let total = header_sz + pixel_bytes;
        unsafe {
            let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, total) else {
                return false;
            };
            let ptr = GlobalLock(hmem) as *mut u8;
            if ptr.is_null() {
                return false;
            }
            let hdr = BITMAPINFOHEADER {
                biSize: header_sz as u32,
                biWidth: w,
                biHeight: h, // bottom-up DIB for CF_DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                biSizeImage: pixel_bytes as u32,
                ..Default::default()
            };
            std::ptr::copy_nonoverlapping(&hdr as *const _ as *const u8, ptr, header_sz);
            let dst = std::slice::from_raw_parts_mut(ptr.add(header_sz), pixel_bytes);
            let src = pm.pixels();
            for row in 0..h {
                let src_y = (h - 1 - row) as usize;
                for col in 0..w as usize {
                    let p = src[src_y * w as usize + col];
                    let inv = 255u16.saturating_sub(p.alpha() as u16);
                    // Flatten premultiplied over white (255, 255, 255)
                    let r = p.red().saturating_add(inv as u8);
                    let g = p.green().saturating_add(inv as u8);
                    let b = p.blue().saturating_add(inv as u8);
                    let off = (row as usize * w as usize + col) * 4;
                    dst[off] = b;
                    dst[off + 1] = g;
                    dst[off + 2] = r;
                    dst[off + 3] = 255;
                }
            }
            let _ = GlobalUnlock(hmem);
            if OpenClipboard(None).is_err() {
                return false;
            }
            let _ = EmptyClipboard();
            let ok = SetClipboardData(8, windows::Win32::Foundation::HANDLE(hmem.0)).is_ok(); // CF_DIB = 8
            let _ = CloseClipboard();
            ok
        }
    }

    pub fn pixmap_to_hicon(pm: &Pixmap) -> Option<HICON> {
        let w = pm.width() as i32;
        let h = pm.height() as i32;
        unsafe {
            let screen_dc = GetDC(None);
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                bmiColors: [Default::default()],
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let color_bmp = CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let count = (w * h) as usize;
            let dst = std::slice::from_raw_parts_mut(bits as *mut u8, count * 4);
            for (i, p) in pm.pixels().iter().enumerate() {
                let off = i * 4;
                dst[off] = p.blue();
                dst[off + 1] = p.green();
                dst[off + 2] = p.red();
                dst[off + 3] = p.alpha();
            }
            let mask_bmp = CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let _ = ReleaseDC(None, screen_dc);
            let ii = ICONINFO {
                fIcon: BOOL(1),
                xHotspot: 0,
                yHotspot: 0,
                hbmMask: mask_bmp,
                hbmColor: color_bmp,
            };
            let icon = CreateIconIndirect(&ii).ok();
            let _ = DeleteObject(color_bmp);
            let _ = DeleteObject(mask_bmp);
            icon
        }
    }

    pub fn double_click_time_ms() -> u64 {
        unsafe { (GetDoubleClickTime() as u64).clamp(150, 1200) }
    }

    pub fn open_path_or_url(target: &str) {
        let verb = to_wide("open");
        let file = to_wide(target);
        unsafe {
            ShellExecuteW(
                None,
                PCWSTR(verb.as_ptr()),
                PCWSTR(file.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNOACTIVATE,
            );
        }
    }
}

#[cfg(target_os = "windows")]
pub use imp::*;

#[cfg(not(target_os = "windows"))]
mod imp_unix {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum HotkeyAction {
        Chat,
        ToggleGhost,
        ToggleSeason,
        Polaroid,
        VisionLook,
        /// Kylie's menu, without a right click.
        Menu,
        /// The keyboard goes to the next thing on the desktop.
        NextThing,
    }

    pub struct LayeredWindow {
        id: isize,
        visible: bool,
    }

    pub struct Presenter;

    impl Presenter {
        pub fn hwnd(&self) -> isize { 0 }
        pub fn present(&mut self, _pm: &Pixmap, _x: i32, _y: i32, _global_alpha: f32) {}
        pub fn present_gpu(
            &mut self,
            _target: &mut crate::gfx::d2d::GpuTarget,
            _w: i32,
            _h: i32,
            _x: i32,
            _y: i32,
            _draw: impl FnOnce(&mut crate::gfx::Canvas),
        ) -> bool {
            false
        }
    }

    impl LayeredWindow {
        pub fn new_composited(_title: &str, _topmost: bool) -> Self {
            Self::new(_title, _topmost, true, true)
        }
        pub fn new(_title: &str, _topmost: bool, _click_through: bool, _no_activate: bool) -> Self {
            use std::sync::atomic::{AtomicIsize, Ordering};
            static NEXT_ID: AtomicIsize = AtomicIsize::new(1);
            Self { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), visible: false }
        }
        pub fn id(&self) -> isize { self.id }
        pub fn presenter(&self) -> Presenter { Presenter }
        pub fn is_visible(&self) -> bool { self.visible }
        pub fn set_cursor(&self, _shape: CursorShape) {}
        pub fn set_capture(&self, _on: bool) {}
        pub fn show(&mut self) { self.visible = true; }
        pub fn hide(&mut self) { self.visible = false; }
        pub fn raise(&self, _topmost: bool) {}
        pub fn set_topmost(&self, _topmost: bool) {}
        pub fn place_below(&self, _above: isize) {}
        pub fn set_click_through(&self, _on: bool) {}
        pub fn force_foreground(&self) {}
        pub fn present(&mut self, _pm: &Pixmap, _x: i32, _y: i32, _global_alpha: f32) {}
    }

    pub fn focus_window(_id: isize) {}
    pub fn enable_dpi_awareness() {}
    pub fn register_global_hotkeys() {}
    pub fn register_chat_hotkey() {}
    pub fn take_hotkey() -> bool { false }
    pub fn drain_hotkeys() -> Vec<HotkeyAction> { Vec::new() }
    pub fn pump_messages() {}

    pub fn all_monitors() -> Vec<MonitorRect> {
        vec![primary_monitor()]
    }

    pub fn primary_monitor() -> MonitorRect {
        MonitorRect {
            full: (0, 0, 1920, 1080),
            work: (0, 0, 1920, 1040),
            is_primary: true,
        }
    }

    pub fn desktop_seen(_rect: (i32, i32, i32, i32)) -> bool { true }
    pub fn monitor_for_point(_x: i32, _y: i32) -> MonitorRect { primary_monitor() }
    pub fn virtual_screen_rect() -> (i32, i32, i32, i32) { (0, 0, 1920, 1080) }
    pub fn cursor_pos() -> (i32, i32) { (960, 540) }
    pub fn fullscreen_monitor_indices(_ignore_hwnds: &[isize]) -> Vec<usize> { Vec::new() }
    pub fn is_fullscreen_foreground() -> bool { false }
    pub fn capture_screen_bgra(_x: i32, _y: i32, _w: i32, _h: i32) -> Option<Pixmap> { None }
    pub fn clipboard_get_text() -> Option<String> { None }
    pub fn clipboard_set_pixmap_white(_pm: &Pixmap) -> bool { false }
    pub fn double_click_time_ms() -> u64 { 400 }

    pub fn open_path_or_url(target: &str) {
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(target).spawn();
        #[cfg(target_os = "linux")]
        let _ = std::process::Command::new("xdg-open").arg(target).spawn();
    }
}

#[cfg(not(target_os = "windows"))]
pub use imp_unix::*;

/// False for spots saved on a screen that is gone (another PC, an unplugged monitor).
pub fn on_a_screen(x: i32, y: i32) -> bool {
    all_monitors().iter().any(|m| x >= m.full.0 && y >= m.full.1 && x < m.full.0 + m.full.2 && y < m.full.1 + m.full.3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wm_char_pairs_surrogates_only_within_one_window() {
        assert_eq!(decode_wm_char(1, 0xd83d), None);
        assert_eq!(decode_wm_char(2, 0xdc31), None);
        assert_eq!(decode_wm_char(1, 0xdc31), Some('🐱'));
        assert_eq!(decode_wm_char(1, 0xd83d), None);
        assert_eq!(decode_wm_char(1, 0x2744), Some('❄'));
        assert_eq!(decode_wm_char(1, 0xdc31), None);
    }

    #[test]
    fn monitor_dpi_scale_matches_1080p_1440p_and_4k() {
        let m1080 = MonitorRect {
            full: (0, 0, 1920, 1080),
            work: (0, 0, 1920, 1040),
            is_primary: true,
        };
        let m1440 = MonitorRect {
            full: (1920, 0, 2560, 1440),
            work: (1920, 0, 2560, 1392),
            is_primary: false,
        };
        let m4k = MonitorRect {
            full: (1920, 0, 3840, 2160),
            work: (1920, 0, 3840, 2100),
            is_primary: false,
        };
        assert!((m1080.dpi_scale() - 1.0).abs() < 1e-4);
        assert!((m1440.dpi_scale() - 1.24).abs() < 1e-3);
        assert!((m4k.dpi_scale() - 1.72).abs() < 1e-3);
    }

    #[test]
    fn maximized_4k_browser_is_never_flagged_fullscreen() {
        let full_4k = (1920, 0, 3840, 2160);
        let work_4k = (1920, 0, 3840, 2100);
        // 3840x2100 is 97.2% of 4K area, must NOT trigger fullscreen
        assert!(!rect_covers_monitor((1920, 0, 3840, 2100), full_4k));
        assert!(!rect_covers_monitor_with_work(
            (1920, 0, 3840, 2100),
            full_4k,
            work_4k
        ));
        // Maximized with -8px DWM frame overhang still stops above taskbar at y=2100
        assert!(!rect_covers_monitor_with_work(
            (1912, -8, 3856, 2108),
            full_4k,
            work_4k
        ));
        // Maximized with a 2px auto-hide taskbar at bottom
        assert!(!rect_covers_monitor_with_work(
            (1920, 0, 3840, 2158),
            full_4k,
            (1920, 0, 3840, 2158)
        ));
        // True fullscreen on 4K (exact and 3px borderless inset)
        assert!(rect_covers_monitor_with_work(full_4k, full_4k, work_4k));
        assert!(rect_covers_monitor_with_work(
            (1923, 3, 3834, 2154),
            full_4k,
            work_4k
        ));
        // Negative-coordinate left monitor fullscreen
        let left_full = (-1920, 0, 1920, 1080);
        let left_work = (-1920, 0, 1920, 1040);
        assert!(rect_covers_monitor_with_work(left_full, left_full, left_work));
        assert!(!rect_covers_monitor_with_work(left_work, left_full, left_work));
    }
}
