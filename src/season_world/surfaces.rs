use std::collections::HashMap;
use std::time::{Duration, Instant};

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

    pub fn deposit(&mut self, world_x: f32, amount: f32) {
        let rel = ((world_x - self.rect.0 as f32) / BIN_PX as f32).floor() as isize;
        let len = self.heightfield.len() as isize;
        if rel < 0 || rel >= len {
            return;
        }
        let idx = rel as usize;
        self.heightfield[idx] = (self.heightfield[idx] + amount).clamp(0.0, 1.0);
        // Slight Gaussian spread to neighbors so snowbanks look smooth
        if idx > 0 {
            self.heightfield[idx - 1] =
                (self.heightfield[idx - 1] + amount * 0.45).clamp(0.0, 1.0);
        }
        if idx + 1 < self.heightfield.len() {
            self.heightfield[idx + 1] =
                (self.heightfield[idx + 1] + amount * 0.45).clamp(0.0, 1.0);
        }
    }

    pub fn decay(&mut self, factor: f32) {
        for h in &mut self.heightfield {
            if *h > 0.001 {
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

pub struct SurfaceTracker {
    pub ledges: Vec<WindowLedge>,
    heights_cache: HashMap<isize, Vec<f32>>,
    last_scan: Instant,
}

impl SurfaceTracker {
    pub fn new() -> Self {
        Self {
            ledges: Vec::new(),
            heights_cache: HashMap::new(),
            last_scan: Instant::now() - Duration::from_secs(5),
        }
    }

    pub fn clear_all_heights(&mut self) {
        for l in &mut self.ledges {
            l.heightfield.fill(0.0);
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
        if self.last_scan.elapsed() < Duration::from_millis(240) {
            return;
        }
        self.last_scan = Instant::now();
        self.scan_now(ignore_hwnds, excluded_rects);
    }

    pub fn scan_now(&mut self, ignore_hwnds: &[isize], excluded_rects: &[(i32, i32, i32, i32)]) {
        for l in &self.ledges {
            self.heights_cache.insert(l.hwnd, l.heightfield.clone());
        }
        let raw = enumerate_ledges(ignore_hwnds, excluded_rects);
        let mut next = Vec::with_capacity(raw.len());
        for (hwnd, rect, visible_spans, is_taskbar) in raw {
            let mut ledge = WindowLedge::new(hwnd, rect, is_taskbar);
            if let Some(old) = self.heights_cache.get(&hwnd) {
                let n = old.len().min(ledge.heightfield.len());
                ledge.heightfield[..n].copy_from_slice(&old[..n]);
            }
            ledge.visible_spans = visible_spans;
            next.push(ledge);
        }
        self.ledges = next;
    }
}

#[cfg(target_os = "windows")]
fn enumerate_ledges(
    ignore_hwnds: &[isize],
    excluded_rects: &[(i32, i32, i32, i32)],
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
        // (hwnd, rect, is_taskbar) in top-to-bottom Z-order
        windows: Vec<(isize, (i32, i32, i32, i32), bool)>,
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

        ctx.windows.push((id, (r.left, r.top, w, h), is_taskbar));
        BOOL(1)
    }

    let mut ctx = CollectCtx {
        ignore: ignore_hwnds,
        windows: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut _ as isize));
    }

    let mut result = Vec::new();
    let mut occluders: Vec<(i32, i32, i32, i32)> = excluded_rects.to_vec();

    for (hwnd, rect, is_taskbar) in ctx.windows {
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
        if !spans.is_empty() && result.len() < 18 {
            result.push((hwnd, rect, spans, is_taskbar));
        }
        if !is_taskbar {
            occluders.push(rect);
        }
    }
    result
}

#[cfg(not(target_os = "windows"))]
fn enumerate_ledges(
    _ignore_hwnds: &[isize],
    _excluded_rects: &[(i32, i32, i32, i32)],
) -> Vec<(isize, (i32, i32, i32, i32), Vec<(i32, i32)>, bool)> {
    Vec::new()
}
