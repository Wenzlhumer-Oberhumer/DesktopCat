use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::gfx::layered_window::{all_monitors, rect_covers_monitor, MonitorRect};

pub const BIN_PX: i32 = 8;

#[derive(Debug, Clone)]
pub struct WindowLedge {
    pub hwnd: isize,
    pub rect: (i32, i32, i32, i32), // (x, y, w, h)
    pub visible_spans: Vec<(i32, i32)>,
    pub is_taskbar: bool,
    pub heightfield: Vec<f32>,
}

impl WindowLedge {
    pub fn new(hwnd: isize, rect: (i32, i32, i32, i32), is_taskbar: bool) -> Self {
        let bins = ((rect.2.max(BIN_PX) + BIN_PX - 1) / BIN_PX) as usize;
        Self {
            hwnd,
            rect,
            visible_spans: vec![(rect.0, rect.0 + rect.2)],
            is_taskbar,
            heightfield: vec![0.0; bins],
        }
    }

    pub fn resize_keeping_heights(&mut self, rect: (i32, i32, i32, i32)) {
        let bins = ((rect.2.max(BIN_PX) + BIN_PX - 1) / BIN_PX) as usize;
        if bins != self.heightfield.len() {
            self.heightfield.resize(bins, 0.0);
        }
        self.rect = rect;
    }

    /// Seeds a gentle organic starter drift so newly discovered taskbars and window
    /// ledges look alive and cozy immediately instead of starting empty.
    pub fn seed_starter_drift(&mut self) {
        let len = self.heightfield.len();
        if len == 0 {
            return;
        }
        let phase = ((self.hwnd.wrapping_mul(2654435761_isize) & 0xFFFF) as f32) * 0.01;
        let (base, amp) = if self.is_taskbar {
            (0.22_f32, 0.12_f32)
        } else {
            (0.15_f32, 0.08_f32)
        };
        for (i, h) in self.heightfield.iter_mut().enumerate() {
            let x = i as f32;
            let wave = (x * 0.17 + phase).sin() * 0.65 + (x * 0.073 + phase * 1.7).cos() * 0.35;
            let edge_taper = if len > 4 {
                let d_edge = i.min(len - 1 - i) as f32;
                ((d_edge + 1.0) / 3.0).clamp(0.45, 1.0)
            } else {
                1.0
            };
            *h = ((base + amp * wave) * edge_taper).clamp(0.04, 0.65);
        }
    }

    pub fn deposit(&mut self, world_x: f32, amount: f32) {
        if amount <= 0.0 || !world_x.is_finite() || self.heightfield.is_empty() {
            return;
        }
        let rel = ((world_x - self.rect.0 as f32) / BIN_PX as f32).floor() as isize;
        let len = self.heightfield.len() as isize;
        if rel < 0 || rel >= len {
            return;
        }
        let idx = rel as usize;
        self.heightfield[idx] = (self.heightfield[idx] + amount).clamp(0.0, 1.0);
        // Smooth Gaussian spread to neighbors so snowbanks look plush and continuous
        if idx > 0 {
            self.heightfield[idx - 1] =
                (self.heightfield[idx - 1] + amount * 0.55).clamp(0.0, 1.0);
        }
        if idx + 1 < self.heightfield.len() {
            self.heightfield[idx + 1] =
                (self.heightfield[idx + 1] + amount * 0.55).clamp(0.0, 1.0);
        }
        if idx > 1 {
            self.heightfield[idx - 2] =
                (self.heightfield[idx - 2] + amount * 0.22).clamp(0.0, 1.0);
        }
        if idx + 2 < self.heightfield.len() {
            self.heightfield[idx + 2] =
                (self.heightfield[idx + 2] + amount * 0.22).clamp(0.0, 1.0);
        }
    }

    /// Deposits into this ledge if a falling particle moving from `prev_y` to `cur_y`
    /// at horizontal coordinate `x` crossed the ledge's top edge within a visible span.
    /// Returns `true` when the crossing hit and deposited.
    pub fn deposit_crossing(&mut self, prev_y: f32, cur_y: f32, x: f32, amount: f32) -> bool {
        if amount <= 0.0 || !prev_y.is_finite() || !cur_y.is_finite() || !x.is_finite() {
            return false;
        }
        let top = self.rect.1 as f32;
        if cur_y < prev_y || prev_y > top + 2.0 || cur_y < top - 2.0 {
            return false;
        }
        let xi = x.round() as i32;
        if !self.visible_spans.iter().any(|&(sa, sb)| xi >= sa && xi <= sb) {
            return false;
        }
        self.deposit(x, amount);
        true
    }

    pub fn decay(&mut self, factor: f32) {
        for h in &mut self.heightfield {
            if *h > 0.0 {
                *h = (*h - factor).max(0.0);
            }
        }
    }

    /// Clears heightfield bins inside `[x0, x1]` and returns total volume cleared (for spray VFX).
    pub fn clear_span(&mut self, x0: f32, x1: f32) -> f32 {
        let b0 = (((x0 - self.rect.0 as f32) / BIN_PX as f32).floor() as isize).max(0) as usize;
        let b1 = (((x1 - self.rect.0 as f32) / BIN_PX as f32).ceil() as isize)
            .min(self.heightfield.len() as isize)
            .max(0) as usize;
        let mut cleared = 0.0;
        if b0 < b1 {
            for h in &mut self.heightfield[b0..b1] {
                cleared += *h;
                *h = 0.0;
            }
        }
        cleared
    }
}

/// Subtracts overlapping Z-above `occluders` `(ox, oy, ow, oh)` near horizontal edge `y`
/// (`|oy..oy+oh|` intersecting `[y - band_h, y + band_h]`) from span `[x0, x1]`.
pub fn subtract_occlusion(
    x0: i32,
    x1: i32,
    y: i32,
    band_h: i32,
    occluders: &[(i32, i32, i32, i32)],
) -> Vec<(i32, i32)> {
    if x1 <= x0 {
        return Vec::new();
    }
    let mut spans = vec![(x0, x1)];
    let y_min = y - band_h;
    let y_max = y + band_h;

    for &(ox, oy, ow, oh) in occluders {
        if ow <= 0 || oh <= 0 {
            continue;
        }
        if oy + oh < y_min || oy > y_max {
            continue;
        }
        let ox1 = ox + ow;
        let mut next = Vec::with_capacity(spans.len());
        for (sa, sb) in spans {
            if ox1 <= sa || ox >= sb {
                next.push((sa, sb));
            } else {
                if ox > sa {
                    next.push((sa, ox));
                }
                if ox1 < sb {
                    next.push((ox1, sb));
                }
            }
        }
        spans = next;
        if spans.is_empty() {
            break;
        }
    }
    spans.retain(|(a, b)| b - a >= 28);
    spans
}

/// Parses a comma/semicolon/newline-separated list of excluded app executable names.
pub fn parse_app_blacklist(raw: &str) -> Vec<String> {
    raw.split([',', ';', '\n', '\r'])
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .map(|s| s.strip_suffix(".exe").unwrap_or(&s).to_string())
        .collect()
}

pub struct SurfaceTracker {
    pub ledges: Vec<WindowLedge>,
    pub seed_new: bool,
    pub app_blacklist: Vec<String>,
    heights_cache: HashMap<isize, Vec<f32>>,
    last_scan: Instant,
}

impl SurfaceTracker {
    pub fn new() -> Self {
        Self {
            ledges: Vec::new(),
            seed_new: true,
            app_blacklist: Vec::new(),
            heights_cache: HashMap::new(),
            last_scan: crate::ago(Duration::from_secs(5)),
        }
    }

    pub fn clear_all_heights(&mut self) {
        for l in &mut self.ledges {
            l.heightfield.fill(0.0);
            self.heights_cache.insert(l.hwnd, l.heightfield.clone());
        }
        for v in self.heights_cache.values_mut() {
            v.fill(0.0);
        }
    }

    /// Immediately clips/removes any ledges that overlap excluded fullscreen monitor rects,
    /// so zero stale ledges or snowbanks remain on monitors that just entered fullscreen.
    pub fn prune_excluded(&mut self, excluded_rects: &[(i32, i32, i32, i32)]) {
        if excluded_rects.is_empty() {
            return;
        }
        self.ledges.retain_mut(|ledge| {
            let y = ledge.rect.1;
            let mut next_spans = Vec::new();
            for &(sa, sb) in &ledge.visible_spans {
                next_spans.extend(subtract_occlusion(sa, sb, y, 16, excluded_rects));
            }
            ledge.visible_spans = next_spans;
            !ledge.visible_spans.is_empty()
        });
    }

    pub fn maybe_scan(&mut self, ignore_hwnds: &[isize], excluded_rects: &[(i32, i32, i32, i32)]) {
        self.prune_excluded(excluded_rects);
        // Event-driven (#19): rescan right after Windows reports a window change
        // (min. 50ms apart), otherwise only every 2s as a safety net.
        let since = self.last_scan.elapsed();
        let dirty = win_events::take_structure_dirty();
        if !(dirty && since >= Duration::from_millis(50)) && since < Duration::from_secs(2) {
            if dirty {
                win_events::mark_structure_dirty(); // keep it for the next tick
            }
            return;
        }
        self.last_scan = Instant::now();
        self.scan_now(ignore_hwnds, excluded_rects);
    }

    pub fn scan_now(&mut self, ignore_hwnds: &[isize], excluded_rects: &[(i32, i32, i32, i32)]) {
        for l in &self.ledges {
            self.heights_cache.insert(l.hwnd, l.heightfield.clone());
        }
        let raw = enumerate_ledges(ignore_hwnds, excluded_rects, &self.app_blacklist);
        let mut next = Vec::with_capacity(raw.len());
        for (hwnd, rect, visible_spans, is_taskbar) in raw {
            let mut ledge = WindowLedge::new(hwnd, rect, is_taskbar);
            if let Some(old) = self.heights_cache.get(&hwnd) {
                let n = old.len().min(ledge.heightfield.len());
                ledge.heightfield[..n].copy_from_slice(&old[..n]);
            } else if self.seed_new {
                ledge.seed_starter_drift();
            }
            ledge.visible_spans = visible_spans;
            next.push(ledge);
        }
        self.ledges = next;
    }
}

/// Clamps a window rect so maximized DWM frame borders (e.g. `-8px` above the top
/// of the monitor) align cleanly with `mon.full.1`, preventing string lights from
/// clipping off the top edge of the screen.
impl SurfaceTracker {
    /// Cheap per-frame follow: re-reads each tracked window's bounds and shifts its
    /// ledge (rect + visible spans) so snow sticks to windows while they are dragged.
    /// The full Z-order/occlusion rescan still runs on its 240ms cadence.
    /// Returns true when any ledge moved (caller should repaint now).
    pub fn track_positions(&mut self) -> bool {
        if !win_events::take_moved() {
            return false; // nothing moved since the last frame
        }
        let monitors = all_monitors();
        let mut moved = false;
        for l in &mut self.ledges {
            if l.is_taskbar || l.hwnd <= 0 {
                continue;
            }
            let Some(raw) = window_bounds(l.hwnd) else { continue };
            let r = clamp_window_rect_to_monitors(raw, &monitors);
            if r == l.rect {
                continue;
            }
            let dx = r.0 - l.rect.0;
            for sp in &mut l.visible_spans {
                sp.0 += dx;
                sp.1 += dx;
            }
            if r.2 != l.rect.2 {
                l.visible_spans = vec![(r.0, r.0 + r.2)];
            }
            l.resize_keeping_heights(r);
            moved = true;
        }
        moved
    }
}

/// A normal window whose top edge is (partly) free: something Kylie can sit on.
#[derive(Debug, Clone)]
pub struct Shelf {
    pub hwnd: isize,
    pub rect: (i32, i32, i32, i32),
    pub spans: Vec<(i32, i32)>,
}

pub fn windows_now() -> Vec<Shelf> {
    enumerate_ledges(&[], &[], &[])
        .into_iter()
        .filter(|l| !l.3 && l.0 > 0)
        .map(|(hwnd, rect, spans, _)| Shelf { hwnd, rect, spans })
        .collect()
}

/// Current place of one window on screen; None once it is closed, hidden or minimized.
pub fn window_rect(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    window_bounds(hwnd).map(|r| clamp_window_rect_to_monitors(r, &all_monitors()))
}

#[cfg(target_os = "windows")]
pub(crate) fn window_bounds(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible};
    unsafe {
        let h = HWND(hwnd as _);
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
            return None;
        }
        let mut r = RECT::default();
        DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut r as *mut RECT as *mut _,
            std::mem::size_of::<RECT>() as u32,
        )
        .ok()?;
        Some((r.left, r.top, r.right - r.left, r.bottom - r.top))
    }
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn window_bounds(_hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    None
}

pub fn clamp_window_rect_to_monitors(
    rect: (i32, i32, i32, i32),
    monitors: &[MonitorRect],
) -> (i32, i32, i32, i32) {
    let (mut x, mut y, mut w, mut h) = rect;
    if w <= 0 || h <= 0 || monitors.is_empty() {
        return rect;
    }
    let cx = x + w / 2;
    let cy = y + h / 2;
    let target_mon = monitors
        .iter()
        .find(|m| {
            cx >= m.full.0
                && cx < m.full.0 + m.full.2
                && cy >= m.full.1
                && cy < m.full.1 + m.full.3
        })
        .or_else(|| {
            monitors.iter().max_by_key(|m| {
                let ix0 = x.max(m.full.0);
                let iy0 = y.max(m.full.1);
                let ix1 = (x + w).min(m.full.0 + m.full.2);
                let iy1 = (y + h).min(m.full.1 + m.full.3);
                if ix1 > ix0 && iy1 > iy0 {
                    (ix1 - ix0) as i64 * (iy1 - iy0) as i64
                } else {
                    0
                }
            })
        });

    if let Some(mon) = target_mon {
        // Clamp top edge so maximized windows with -8px DWM frame overhang sit at mon.full.1
        if y < mon.full.1 && y + h > mon.full.1 {
            let delta = mon.full.1 - y;
            y = mon.full.1;
            h = (h - delta).max(1);
        }
        // Clamp small horizontal DWM border overhangs (<= 16px) so they don't bleed onto adjacent monitors
        if x < mon.full.0 && mon.full.0 - x <= 16 && x + w > mon.full.0 {
            let delta = mon.full.0 - x;
            x = mon.full.0;
            w = (w - delta).max(1);
        }
        let mon_right = mon.full.0 + mon.full.2;
        if x + w > mon_right && (x + w) - mon_right <= 16 && x < mon_right {
            w = (mon_right - x).max(1);
        }
    }
    (x, y, w, h)
}

/// Ensures every non-fullscreen monitor with taskbar space has a taskbar ledge so
/// snowbanks / flowers / waves / autumn leaves ALWAYS accumulate on every monitor.
pub fn synthesize_missing_taskbars(
    result: &mut Vec<(isize, (i32, i32, i32, i32), Vec<(i32, i32)>, bool)>,
    monitors: &[MonitorRect],
    excluded_rects: &[(i32, i32, i32, i32)],
) {
    for (mon_idx, mon) in monitors.iter().enumerate() {
        let is_excluded = excluded_rects
            .iter()
            .any(|&ex| ex == mon.full || rect_covers_monitor(ex, mon.full));
        if is_excluded {
            continue;
        }
        let has_taskbar_area = mon.work.3 < mon.full.3 || mon.work.1 > mon.full.1;
        if !has_taskbar_area || mon.work.2 <= 0 {
            continue;
        }
        let already_present = result.iter().any(|&(_, (rx, ry, rw, _), ref spans, is_tb)| {
            if !is_tb || spans.is_empty() {
                return false;
            }
            let cx = rx + rw / 2;
            cx >= mon.full.0
                && cx < mon.full.0 + mon.full.2
                && ry >= mon.full.1 - 8
                && ry <= mon.full.1 + mon.full.3 + 8
        });
        if already_present {
            continue;
        }
        let bar_y = mon.work.1 + mon.work.3;
        let bar_h = (mon.full.1 + mon.full.3 - bar_y).max(36);
        let rect = (mon.work.0, bar_y, mon.work.2, bar_h);
        let spans = if excluded_rects.is_empty() {
            vec![(rect.0, rect.0 + rect.2)]
        } else {
            subtract_occlusion(rect.0, rect.0 + rect.2, rect.1, 16, excluded_rects)
        };
        if !spans.is_empty() {
            let synthetic_hwnd = -(mon_idx as isize + 100);
            result.push((synthetic_hwnd, rect, spans, true));
        }
    }
}

#[cfg(target_os = "windows")]
fn hwnd_exe_stem(hwnd: windows::Win32::Foundation::HWND) -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let ph = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut pbuf = [0u16; 512];
        let mut len = pbuf.len() as u32;
        let ok = QueryFullProcessImageNameW(ph, PROCESS_NAME_WIN32, PWSTR(pbuf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(ph);
        if !ok {
            return None;
        }
        let path = String::from_utf16_lossy(&pbuf[..len as usize]);
        let file = path.rsplit(['\\', '/']).next().unwrap_or(&path).to_ascii_lowercase();
        Some(file.strip_suffix(".exe").unwrap_or(&file).to_string())
    }
}

#[cfg(target_os = "windows")]
fn enumerate_ledges(
    ignore_hwnds: &[isize],
    excluded_rects: &[(i32, i32, i32, i32)],
    blacklist: &[String],
) -> Vec<(isize, (i32, i32, i32, i32), Vec<(i32, i32)>, bool)> {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Dwm::{
        DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowLongW, GetWindowRect, IsIconic, IsWindowVisible,
        GWL_EXSTYLE, WS_EX_TOOLWINDOW,
    };

    struct CollectCtx<'a> {
        ignore: &'a [isize],
        blacklist: &'a [String],
        // (hwnd, rect, is_taskbar, is_blacklisted) in top-to-bottom Z-order
        windows: Vec<(isize, (i32, i32, i32, i32), bool, bool)>,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut CollectCtx<'_>);
        let id = hwnd.0 as isize;
        if ctx.ignore.contains(&id) {
            return BOOL(1);
        }
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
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

        let mut cls = [0u16; 64];
        let clen = GetClassNameW(hwnd, &mut cls);
        let class_name = String::from_utf16_lossy(&cls[..clen.max(0) as usize]);
        if matches!(
            class_name.as_str(),
            "Progman"
                | "WorkerW"
                | "Windows.UI.Core.CoreWindow"
                | "ApplicationFrameWindow"
                | "EdgeUiInputTopWndClass"
        ) {
            return BOOL(1);
        }
        let is_taskbar =
            class_name == "Shell_TrayWnd" || class_name == "Shell_SecondaryTrayWnd";

        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if !is_taskbar && (ex_style & WS_EX_TOOLWINDOW.0) != 0 {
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
        if !dwm_ok && GetWindowRect(hwnd, &mut r).is_err() {
            return BOOL(1);
        }
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        if w < 120 || h < 28 {
            return BOOL(1);
        }

        let is_blacklisted = !is_taskbar
            && !ctx.blacklist.is_empty()
            && hwnd_exe_stem(hwnd).is_some_and(|stem| ctx.blacklist.iter().any(|b| b == &stem));
        ctx.windows.push((id, (r.left, r.top, w, h), is_taskbar, is_blacklisted));
        BOOL(1)
    }

    let mut ctx = CollectCtx {
        ignore: ignore_hwnds,
        blacklist,
        windows: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut _ as isize));
    }

    let monitors = all_monitors();
    let mut result = Vec::new();
    let mut occluders: Vec<(i32, i32, i32, i32)> = excluded_rects.to_vec();
    let mut normal_count = 0usize;

    for (hwnd, raw_rect, is_taskbar, is_blacklisted) in ctx.windows {
        let rect = if is_taskbar {
            raw_rect
        } else {
            clamp_window_rect_to_monitors(raw_rect, &monitors)
        };
        if is_blacklisted {
            occluders.push(rect);
            continue;
        }
        let (x, y, w, _) = rect;
        let spans = if is_taskbar {
            if excluded_rects.is_empty() {
                vec![(x, x + w)]
            } else {
                subtract_occlusion(x, x + w, y, 16, excluded_rects)
            }
        } else {
            subtract_occlusion(x, x + w, y, 16, &occluders)
        };
        if !spans.is_empty() && (is_taskbar || normal_count < 18) {
            result.push((hwnd, rect, spans, is_taskbar));
            if !is_taskbar {
                normal_count += 1;
            }
        }
        if !is_taskbar {
            occluders.push(rect);
        }
    }

    synthesize_missing_taskbars(&mut result, &monitors, excluded_rects);
    result
}

#[cfg(not(target_os = "windows"))]
fn enumerate_ledges(
    _ignore_hwnds: &[isize],
    excluded_rects: &[(i32, i32, i32, i32)],
    _blacklist: &[String],
) -> Vec<(isize, (i32, i32, i32, i32), Vec<(i32, i32)>, bool)> {
    let monitors = all_monitors();
    let mut result = Vec::new();
    synthesize_missing_taskbars(&mut result, &monitors, excluded_rects);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesize_missing_taskbars_covers_both_1080p_and_4k_monitors() {
        let monitors = vec![
            MonitorRect {
                full: (0, 0, 1920, 1080),
                work: (0, 0, 1920, 1040),
                is_primary: true,
            },
            MonitorRect {
                full: (1920, 0, 3840, 2160),
                work: (1920, 0, 3840, 2100),
                is_primary: false,
            },
        ];
        // Suppose only monitor 0 had a real Shell_TrayWnd detected
        let mut ledges = vec![(1234isize, (0, 1040, 1920, 40), vec![(0, 1920)], true)];
        synthesize_missing_taskbars(&mut ledges, &monitors, &[]);

        assert_eq!(ledges.len(), 2);
        let virt = &ledges[1];
        assert_eq!(virt.0, -101);
        assert_eq!(virt.1, (1920, 2100, 3840, 60));
        assert_eq!(virt.2, vec![(1920, 5760)]);
        assert!(virt.3);

        // Fullscreen monitor must NOT receive a synthetic taskbar
        let mut ledges_fs = Vec::new();
        synthesize_missing_taskbars(&mut ledges_fs, &monitors, &[(1920, 0, 3840, 2160)]);
        assert_eq!(ledges_fs.len(), 1);
        assert_eq!(ledges_fs[0].0, -100);
        assert_eq!(ledges_fs[0].1, (0, 1040, 1920, 40));
    }

    #[test]
    fn clamp_maximized_window_removes_negative_dwm_top_overhang() {
        let monitors = vec![
            MonitorRect {
                full: (0, 0, 1920, 1080),
                work: (0, 0, 1920, 1040),
                is_primary: true,
            },
            MonitorRect {
                full: (1920, 0, 3840, 2160),
                work: (1920, 0, 3840, 2100),
                is_primary: false,
            },
        ];
        let clamped = clamp_window_rect_to_monitors((1912, -8, 3856, 2108), &monitors);
        assert_eq!(clamped, (1920, 0, 3840, 2100));
    }

    #[test]
    fn starter_drift_and_deposit_crossing_work_reliably() {
        let mut tb = WindowLedge::new(-100, (0, 1040, 1920, 40), true);
        tb.seed_starter_drift();
        let avg: f32 = tb.heightfield.iter().sum::<f32>() / tb.heightfield.len() as f32;
        assert!(avg > 0.14 && avg < 0.34, "unexpected taskbar avg {avg}");

        let mut win = WindowLedge::new(42, (200, 300, 400, 200), false);
        win.visible_spans = vec![(200, 350), (450, 600)];
        // Fast falling flake crosses y=300 from 285 -> 318 inside visible span
        assert!(win.deposit_crossing(285.0, 318.0, 260.0, 0.35));
        let bin = ((260.0 - 200.0) / BIN_PX as f32) as usize;
        assert!(win.heightfield[bin] >= 0.34);
        // Crossing inside occluded middle gap (350..450) does NOT deposit
        assert!(!win.deposit_crossing(285.0, 318.0, 400.0, 0.35));
        // Flake above ledge does NOT deposit
        assert!(!win.deposit_crossing(250.0, 290.0, 260.0, 0.35));
    }
}

/// WinEvent hooks (#19): Windows tells us when windows move/appear/vanish,
/// so the 60 FPS loop no longer queries every window's bounds every frame.
pub mod win_events {
    use std::sync::atomic::{AtomicBool, Ordering};

    static MOVED: AtomicBool = AtomicBool::new(true);
    static STRUCTURE: AtomicBool = AtomicBool::new(true);

    pub fn take_moved() -> bool {
        MOVED.swap(false, Ordering::Relaxed)
    }
    pub fn take_structure_dirty() -> bool {
        STRUCTURE.swap(false, Ordering::Relaxed)
    }
    pub fn mark_structure_dirty() {
        STRUCTURE.store(true, Ordering::Relaxed);
    }

    #[cfg(target_os = "windows")]
    pub fn install() {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
        use windows::Win32::UI::WindowsAndMessaging::{
            EVENT_OBJECT_CREATE, EVENT_OBJECT_LOCATIONCHANGE, OBJID_WINDOW, WINEVENT_OUTOFCONTEXT,
            WINEVENT_SKIPOWNPROCESS,
        };
        unsafe extern "system" fn cb(_: HWINEVENTHOOK, event: u32, _hwnd: HWND, obj: i32, _child: i32, _t: u32, _ms: u32) {
            if obj != OBJID_WINDOW.0 {
                return; // caret/cursor/etc.
            }
            if event == EVENT_OBJECT_LOCATIONCHANGE {
                MOVED.store(true, Ordering::Relaxed);
            } else {
                STRUCTURE.store(true, Ordering::Relaxed);
                MOVED.store(true, Ordering::Relaxed);
            }
        }
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| unsafe {
            // CREATE..LOCATIONCHANGE covers create/destroy/show/hide/reorder/move/resize;
            // FOREGROUND..MINIMIZEEND covers activation and (un)minimizing.
            let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
            let _ = SetWinEventHook(EVENT_OBJECT_CREATE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(cb), 0, 0, flags);
            let _ = SetWinEventHook(0x0003, 0x0017, None, Some(cb), 0, 0, flags);
        });
    }

    #[cfg(not(target_os = "windows"))]
    pub fn install() {}
}
