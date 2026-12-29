use std::f32::consts::PI;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tiny_skia::{Color, Pixmap};

use crate::gfx::{crescent_moon_path, rgb, rgba, Brush, Canvas, CurvePath, Pen, RectF};
use crate::season_world::ActiveTheme;

static THEME_APPLIED_WALLPAPER: AtomicBool = AtomicBool::new(false);
static THEME_APPLIED_COLORS: AtomicBool = AtomicBool::new(false);
static THEME_EPOCH: AtomicU64 = AtomicU64::new(0);
static THEME_OP_LOCK: Mutex<()> = Mutex::new(());

const EMBEDDED_WINTER_JPG: &[u8] = include_bytes!("../../assets/wallpapers/winter.jpg");
const EMBEDDED_SPRING_JPG: &[u8] = include_bytes!("../../assets/wallpapers/spring.jpg");
const EMBEDDED_SUMMER_JPG: &[u8] = include_bytes!("../../assets/wallpapers/summer.jpg");
const EMBEDDED_AUTUMN_JPG: &[u8] = include_bytes!("../../assets/wallpapers/autumn.jpg");
const EMBEDDED_HALLOWEEN_JPG: &[u8] = include_bytes!("../../assets/wallpapers/halloween.jpg");
const EMBEDDED_NEW_YEAR_JPG: &[u8] = include_bytes!("../../assets/wallpapers/new_year.jpg");
const EMBEDDED_STARRY_NIGHT_JPG: &[u8] = include_bytes!("../../assets/wallpapers/starry_night.jpg");

fn embedded_wallpaper_bytes(theme: ActiveTheme) -> &'static [u8] {
    match theme {
        ActiveTheme::Winter => EMBEDDED_WINTER_JPG,
        ActiveTheme::Spring => EMBEDDED_SPRING_JPG,
        ActiveTheme::Summer => EMBEDDED_SUMMER_JPG,
        ActiveTheme::Autumn => EMBEDDED_AUTUMN_JPG,
        ActiveTheme::Halloween => EMBEDDED_HALLOWEEN_JPG,
        ActiveTheme::NewYear => EMBEDDED_NEW_YEAR_JPG,
        ActiveTheme::StarryNight => EMBEDDED_STARRY_NIGHT_JPG,
    }
}

pub fn theme_cache_slug(theme: ActiveTheme) -> &'static str {
    match theme {
        ActiveTheme::Winter => "winter",
        ActiveTheme::Spring => "spring",
        ActiveTheme::Summer => "summer",
        ActiveTheme::Autumn => "autumn",
        ActiveTheme::Halloween => "halloween",
        ActiveTheme::NewYear => "new_year",
        ActiveTheme::StarryNight => "starry_night",
    }
}

pub fn custom_wallpaper_key(theme: ActiveTheme) -> String {
    format!("season_world.custom_wallpapers.{}", theme_cache_slug(theme))
}

/// Returns the user-selected custom wallpaper path for `theme` if configured and still on disk.
pub fn custom_wallpaper_path(cfg: &crate::config::Config, theme: ActiveTheme) -> Option<PathBuf> {
    let raw = cfg.get_str(&custom_wallpaper_key(theme), "");
    let p = PathBuf::from(raw.trim());
    (!raw.trim().is_empty() && p.is_file()).then_some(p)
}

/// Opens a native Windows file dialog to pick an image file for a custom seasonal wallpaper.
/// Loaded dynamically from `comdlg32.dll` so no extra `windows` crate features are required.
#[cfg(target_os = "windows")]
pub fn pick_image_file_dialog() -> Option<String> {
    if is_test_or_smoke_mode() {
        return None;
    }
    use std::ffi::c_void;
    use windows::core::PCSTR;
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: isize,
        h_instance: isize,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_custom_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: isize,
        lpfn_hook: isize,
        lp_template_name: *const u16,
        pv_reserved: *mut c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }
    type GetOpenFileNameWFn = unsafe extern "system" fn(*mut OpenFileNameW) -> i32;

    const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;

    unsafe {
        let lib_name: Vec<u16> = "comdlg32.dll\0".encode_utf16().collect();
        let hmod = LoadLibraryW(windows::core::PCWSTR(lib_name.as_ptr())).ok()?;
        let proc = GetProcAddress(hmod, PCSTR(b"GetOpenFileNameW\0".as_ptr()))?;
        let get_open_file_name: GetOpenFileNameWFn = std::mem::transmute(proc);

        let filter: Vec<u16> = "Images (*.png;*.jpg;*.jpeg;*.webp;*.bmp)\0*.png;*.jpg;*.jpeg;*.webp;*.bmp\0All files (*.*)\0*.*\0\0"
            .encode_utf16()
            .collect();
        let mut buf = vec![0u16; 1024];
        let mut ofn = OpenFileNameW {
            l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
            hwnd_owner: 0,
            h_instance: 0,
            lpstr_filter: filter.as_ptr(),
            lpstr_custom_filter: std::ptr::null_mut(),
            n_max_custom_filter: 0,
            n_filter_index: 1,
            lpstr_file: buf.as_mut_ptr(),
            n_max_file: buf.len() as u32,
            lpstr_file_title: std::ptr::null_mut(),
            n_max_file_title: 0,
            lpstr_initial_dir: std::ptr::null(),
            lpstr_title: std::ptr::null(),
            flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
            n_file_offset: 0,
            n_file_extension: 0,
            lpstr_def_ext: std::ptr::null(),
            l_cust_data: 0,
            lpfn_hook: 0,
            lp_template_name: std::ptr::null(),
            pv_reserved: std::ptr::null_mut(),
            dw_reserved: 0,
            flags_ex: 0,
        };
        if get_open_file_name(&mut ofn) == 0 {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let path = String::from_utf16_lossy(&buf[..end]);
        (!path.is_empty()).then_some(path)
    }
}

#[cfg(not(target_os = "windows"))]
pub fn pick_image_file_dialog() -> Option<String> {
    None
}

/// Decodes the embedded seasonal artwork JPEG for `theme` and scales it cleanly
/// to the target monitor dimensions using Catmull-Rom aspect-preserving cover fit.
pub fn render_embedded_wallpaper(
    theme: ActiveTheme,
    width: u32,
    height: u32,
) -> Option<image::DynamicImage> {
    if width == 0 || height == 0 {
        return None;
    }
    let w = width.min(3840);
    let h = height.min(2160);
    let bytes = embedded_wallpaper_bytes(theme);
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg).ok()?;
    if img.width() == w && img.height() == h {
        Some(img)
    } else {
        Some(img.resize_to_fill(w, h, image::imageops::FilterType::CatmullRom))
    }
}

pub fn has_applied_wallpaper() -> bool {
    THEME_APPLIED_WALLPAPER.load(Ordering::SeqCst)
}

pub fn has_applied_colors() -> bool {
    THEME_APPLIED_COLORS.load(Ordering::SeqCst)
}

pub fn has_applied_any() -> bool {
    has_applied_wallpaper() || has_applied_colors()
}

/// Persisted snapshot of the user's original Windows desktop wallpaper and
/// accent/personalization registry keys so seasonal theming is 100% reversible.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct DwmBackup {
    pub accent_color: Option<u32>,
    pub colorization_color: Option<u32>,
    pub color_prevalence: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ExplorerAccentBackup {
    pub accent_color_menu: Option<u32>,
    pub start_color_menu: Option<u32>,
    #[serde(default)]
    pub accent_palette: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PersonalizeBackup {
    pub apps_use_light_theme: Option<u32>,
    pub system_uses_light_theme: Option<u32>,
    pub color_prevalence: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct OriginalWindowsTheme {
    pub version: u32,
    pub wallpaper_path: String,
    pub dwm: DwmBackup,
    pub explorer_accent: ExplorerAccentBackup,
    pub personalize: PersonalizeBackup,
}

#[derive(Debug, Clone, Copy)]
struct SeasonalAccentSpec {
    r: u8,
    g: u8,
    b: u8,
    force_dark_apps: bool,
}

pub fn preview_accent(theme: ActiveTheme) -> (u8,u8,u8,bool) {
    let s = SeasonalAccentSpec::for_theme(theme);
    (s.r,s.g,s.b,s.force_dark_apps)
}

impl SeasonalAccentSpec {
    fn for_theme(theme: ActiveTheme) -> Self {
        match theme {
            // Frosty Ice Blue (#5BB8FF) + dark mode
            ActiveTheme::Winter => Self {
                r: 0x5B,
                g: 0xB8,
                b: 0xFF,
                force_dark_apps: true,
            },
            // Soft Sakura Pink (#F48FB1)
            ActiveTheme::Spring => Self {
                r: 0xF4,
                g: 0x8F,
                b: 0xB1,
                force_dark_apps: false,
            },
            // Sunny Turquoise (#26C6DA)
            ActiveTheme::Summer => Self {
                r: 0x26,
                g: 0xC6,
                b: 0xDA,
                force_dark_apps: false,
            },
            // Warm Amber Orange (#E8833A)
            ActiveTheme::Autumn => Self {
                r: 0xE8,
                g: 0x83,
                b: 0x3A,
                force_dark_apps: false,
            },
            // Spooky Violet (#9C5CFF)
            ActiveTheme::Halloween => Self {
                r: 0x9C,
                g: 0x5C,
                b: 0xFF,
                force_dark_apps: true,
            },
            // Champagne Gold (#F5C542)
            ActiveTheme::NewYear => Self {
                r: 0xF5,
                g: 0xC5,
                b: 0x42,
                force_dark_apps: true,
            },
            // Cosmic Indigo-Cyan (#4E8CFF)
            ActiveTheme::StarryNight => Self {
                r: 0x4E,
                g: 0x8C,
                b: 0xFF,
                force_dark_apps: true,
            },
        }
    }

    /// Windows DWM / Explorer `0xAABBGGRR` (ABGR) color value.
    fn accent_abgr(self) -> u32 {
        0xFF00_0000 | ((self.b as u32) << 16) | ((self.g as u32) << 8) | (self.r as u32)
    }

    /// Slightly deeper `0xAABBGGRR` variant for Start/Taskbar tinting.
    fn start_abgr(self) -> u32 {
        let r = ((self.r as u16 * 78) / 100) as u8;
        let g = ((self.g as u16 * 78) / 100) as u8;
        let b = ((self.b as u16 * 78) / 100) as u8;
        0xFF00_0000 | ((b as u32) << 16) | ((g as u32) << 8) | (r as u32)
    }

    /// Windows DWM `ColorizationColor` (`0xC4RRGGBB` ARGB format).
    fn colorization_argb(self) -> u32 {
        0xC400_0000 | ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    /// Windows 11 `Explorer\Accent\AccentPalette` 32-byte binary blob.
    fn accent_palette(self) -> [u8; 32] {
        build_accent_palette(self.r, self.g, self.b)
    }
}

/// Builds the 32-byte Windows 11 `Explorer\Accent\AccentPalette` (`REG_BINARY`)
/// table consisting of 8 RGBA entries `[R, G, B, 0x00]`:
/// - slot 0: +60% toward white (lightest)
/// - slot 1: +35% toward white
/// - slot 2: +15% toward white
/// - slot 3: base RGB
/// - slot 4: 82% dark
/// - slot 5: 62% dark
/// - slot 6: 42% dark
/// - slot 7: 30% dark (muted dark4)
pub fn build_accent_palette(r: u8, g: u8, b: u8) -> [u8; 32] {
    let blend_white = |c: u8, pct: u16| -> u8 {
        let c16 = c as u16;
        (c16 + ((255 - c16) * pct + 50) / 100).min(255) as u8
    };
    let scale_dark = |c: u8, pct: u16| -> u8 { ((c as u16 * pct + 50) / 100).min(255) as u8 };

    let slots: [[u8; 4]; 8] = [
        [blend_white(r, 60), blend_white(g, 60), blend_white(b, 60), 0x00],
        [blend_white(r, 35), blend_white(g, 35), blend_white(b, 35), 0x00],
        [blend_white(r, 15), blend_white(g, 15), blend_white(b, 15), 0x00],
        [r, g, b, 0x00],
        [scale_dark(r, 82), scale_dark(g, 82), scale_dark(b, 82), 0x00],
        [scale_dark(r, 62), scale_dark(g, 62), scale_dark(b, 62), 0x00],
        [scale_dark(r, 42), scale_dark(g, 42), scale_dark(b, 42), 0x00],
        [scale_dark(r, 30), scale_dark(g, 30), scale_dark(b, 30), 0x00],
    ];

    let mut out = [0u8; 32];
    for (i, slot) in slots.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(slot);
    }
    out
}

fn is_test_or_smoke_mode() -> bool {
    crate::paths::is_test_mode()
        || std::env::var("DESKTOPCAT_SMOKE_TEST").as_deref() == Ok("1")
}

pub fn backup_file_path() -> PathBuf {
    crate::paths::data_dir().join("original_windows_theme.json")
}

fn wallpaper_cache_path(theme: ActiveTheme) -> PathBuf {
    let dir = crate::paths::data_dir().join("wallpapers");
    let _ = std::fs::create_dir_all(&dir);
    dir.join(format!("season_{}_art_v2.png", theme_cache_slug(theme)))
}

fn save_seasonal_wallpaper_png(
    theme: ActiveTheme,
    w: u32,
    h: u32,
    wp_path: &Path,
    custom_src: Option<&Path>,
) -> bool {
    let tmp_path = wp_path.with_extension("png.tmp");
    let custom_img = custom_src.and_then(|p| {
        image::open(p)
            .ok()
            .map(|img| img.resize_to_fill(w, h, image::imageops::FilterType::CatmullRom))
    });
    let saved_tmp = if let Some(img) = custom_img {
        img.save_with_format(&tmp_path, image::ImageFormat::Png)
            .is_ok()
    } else if let Some(img) = render_embedded_wallpaper(theme, w, h) {
        img.save_with_format(&tmp_path, image::ImageFormat::Png)
            .is_ok()
    } else if let Some(pm) = generate_seasonal_wallpaper(theme, w, h) {
        pm.save_png(&tmp_path).is_ok()
    } else {
        false
    };
    if !saved_tmp {
        let _ = std::fs::remove_file(&tmp_path);
        return false;
    }
    if std::fs::rename(&tmp_path, wp_path).is_ok() {
        return true;
    }
    if std::fs::copy(&tmp_path, wp_path).is_ok() {
        let _ = std::fs::remove_file(&tmp_path);
        return true;
    }
    let _ = std::fs::remove_file(&tmp_path);
    false
}

fn target_wallpaper_size() -> (u32, u32) {
    let mon = crate::gfx::layered_window::primary_monitor();
    let (_, _, mw, mh) = mon.full;
    if mw >= 640 && mh >= 360 {
        ((mw as u32).min(3840), (mh as u32).min(2160))
    } else {
        (1920, 1080)
    }
}

fn save_backup_to_path(path: &Path, backup: &OriginalWindowsTheme) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let json = serde_json::to_string_pretty(backup)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json.as_bytes())?;
    if std::fs::rename(&tmp, path).is_err() {
        std::fs::write(path, json.as_bytes())?;
        let _ = std::fs::remove_file(&tmp);
    }
    Ok(())
}

fn load_backup_from_path(path: &Path) -> Option<OriginalWindowsTheme> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

/// If `data_dir().join("original_windows_theme.json")` does not exist yet,
/// reads and persists the user's current Windows wallpaper path and HKCU
/// DWM / Explorer Accent / Personalize registry values.
pub fn backup_original_theme_if_needed() {
    if is_test_or_smoke_mode() {
        return;
    }
    let path = backup_file_path();
    if path.exists() {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        let snapshot = win_platform::capture_original_theme();
        let _ = save_backup_to_path(&path, &snapshot);
    }
}

/// Applies the seasonal desktop wallpaper and/or Windows accent color tint.
/// Immediately returns without touching Windows wallpaper or Registry in test
/// or smoke-test mode. Always backs up the user's original theme first.
pub fn apply_seasonal_theme(theme: ActiveTheme, apply_wallpaper: bool, apply_colors: bool) {
    apply_seasonal_theme_with_custom(theme, apply_wallpaper, apply_colors, None);
}

pub fn apply_seasonal_theme_with_custom(
    theme: ActiveTheme,
    apply_wallpaper: bool,
    apply_colors: bool,
    custom_src: Option<&Path>,
) {
    if is_test_or_smoke_mode() {
        return;
    }
    if !apply_wallpaper && !apply_colors {
        return;
    }

    let epoch = THEME_EPOCH.load(Ordering::SeqCst);
    backup_original_theme_if_needed();

    #[cfg(target_os = "windows")]
    {
        // Decode/resize embedded or custom artwork before taking THEME_OP_LOCK so a concurrent
        // restore or shutdown never blocks on image processing.
        let prepared_wp: Option<PathBuf> = if apply_wallpaper {
            let (w, h) = target_wallpaper_size();
            let wp_path = if custom_src.is_some() {
                let dir = crate::paths::data_dir().join("wallpapers");
                let _ = std::fs::create_dir_all(&dir);
                dir.join(format!("season_{}_custom.png", theme_cache_slug(theme)))
            } else {
                wallpaper_cache_path(theme)
            };
            let needs_render = if custom_src.is_some() {
                true
            } else {
                match image::image_dimensions(&wp_path) {
                    Ok((cw, ch)) => cw != w || ch != h,
                    Err(_) => true,
                }
            };
            let ready = if needs_render {
                save_seasonal_wallpaper_png(theme, w, h, &wp_path, custom_src)
            } else {
                true
            };
            if ready { Some(wp_path) } else { None }
        } else {
            None
        };

        let _guard = THEME_OP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        if THEME_EPOCH.load(Ordering::SeqCst) != epoch {
            return;
        }

        if let Some(wp_path) = prepared_wp {
            THEME_APPLIED_WALLPAPER.store(true, Ordering::SeqCst);
            win_platform::set_desktop_wallpaper(&wp_path);
        }

        if apply_colors {
            let spec = SeasonalAccentSpec::for_theme(theme);
            let original_apps_light = load_backup_from_path(&backup_file_path())
                .and_then(|b| b.personalize.apps_use_light_theme);
            THEME_APPLIED_COLORS.store(true, Ordering::SeqCst);
            win_platform::apply_accent_colors(spec, original_apps_light);
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (theme, epoch);
    }
}

/// Restores ONLY the user's original desktop wallpaper path from
/// `original_windows_theme.json`. Safe no-op in test/smoke mode.
pub fn restore_original_wallpaper() -> bool {
    if is_test_or_smoke_mode() {
        return false;
    }
    THEME_EPOCH.fetch_add(1, Ordering::SeqCst);
    let _guard = THEME_OP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = backup_file_path();
    let Some(backup) = load_backup_from_path(&path) else {
        THEME_APPLIED_WALLPAPER.store(false, Ordering::SeqCst);
        return false;
    };

    #[cfg(target_os = "windows")]
    {
        win_platform::restore_wallpaper(&backup);
        THEME_APPLIED_WALLPAPER.store(false, Ordering::SeqCst);
        true
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = backup;
        THEME_APPLIED_WALLPAPER.store(false, Ordering::SeqCst);
        false
    }
}

/// Restores ONLY the user's original Windows accent/DWM/Personalize colors
/// (including `AccentPalette`) from `original_windows_theme.json` and broadcasts
/// `WM_SETTINGCHANGE`. Safe no-op in test/smoke mode.
pub fn restore_original_colors() -> bool {
    if is_test_or_smoke_mode() {
        return false;
    }
    THEME_EPOCH.fetch_add(1, Ordering::SeqCst);
    let _guard = THEME_OP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = backup_file_path();
    let Some(backup) = load_backup_from_path(&path) else {
        THEME_APPLIED_COLORS.store(false, Ordering::SeqCst);
        return false;
    };

    #[cfg(target_os = "windows")]
    {
        win_platform::restore_colors(&backup);
        THEME_APPLIED_COLORS.store(false, Ordering::SeqCst);
        true
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = backup;
        THEME_APPLIED_COLORS.store(false, Ordering::SeqCst);
        false
    }
}

/// Reads `original_windows_theme.json`, restores BOTH the original wallpaper path
/// and all original HKCU registry values, and broadcasts `WM_SETTINGCHANGE`.
/// Safe no-op in test/smoke mode. Returns `true` when restored successfully.
pub fn restore_original_theme() -> bool {
    if is_test_or_smoke_mode() {
        return false;
    }
    THEME_EPOCH.fetch_add(1, Ordering::SeqCst);
    let _guard = THEME_OP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = backup_file_path();
    let Some(backup) = load_backup_from_path(&path) else {
        THEME_APPLIED_WALLPAPER.store(false, Ordering::SeqCst);
        THEME_APPLIED_COLORS.store(false, Ordering::SeqCst);
        return false;
    };

    #[cfg(target_os = "windows")]
    {
        win_platform::restore_theme(&backup);
        THEME_APPLIED_WALLPAPER.store(false, Ordering::SeqCst);
        THEME_APPLIED_COLORS.store(false, Ordering::SeqCst);
        true
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = backup;
        THEME_APPLIED_WALLPAPER.store(false, Ordering::SeqCst);
        THEME_APPLIED_COLORS.store(false, Ordering::SeqCst);
        false
    }
}

/// Restores whichever desktop theme parts (wallpaper and/or Windows colors)
/// DesktopCat actually modified in this session, unless `force` is `true`
/// (in which case both are restored unconditionally when a backup exists).
pub fn restore_applied_theme_if_needed(force: bool) -> bool {
    if is_test_or_smoke_mode() {
        return false;
    }
    THEME_EPOCH.fetch_add(1, Ordering::SeqCst);
    if force {
        return restore_original_theme();
    }
    let (wp, col) = {
        let _guard = THEME_OP_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        (
            THEME_APPLIED_WALLPAPER.load(Ordering::SeqCst),
            THEME_APPLIED_COLORS.load(Ordering::SeqCst),
        )
    };
    match (wp, col) {
        (true, true) => restore_original_theme(),
        (true, false) => restore_original_wallpaper(),
        (false, true) => restore_original_colors(),
        (false, false) => false,
    }
}

// ============================================================================
// Windows Registry & SystemParametersInfoW Platform Layer
// ============================================================================

#[cfg(target_os = "windows")]
mod win_platform {
    use super::*;
    use std::ffi::c_void;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
        RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_BINARY, REG_DWORD,
        REG_OPTION_NON_VOLATILE, REG_VALUE_TYPE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        SendMessageTimeoutW, SystemParametersInfoW, HWND_BROADCAST, SMTO_ABORTIFHUNG,
        SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_GETDESKWALLPAPER, SPI_SETDESKWALLPAPER,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WM_DWMCOLORIZATIONCOLORCHANGED, WM_SETTINGCHANGE,
    };

    const SUBKEY_DWM: &str = r"Software\Microsoft\Windows\DWM";
    const SUBKEY_EXPLORER_ACCENT: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
    const SUBKEY_PERSONALIZE: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn read_hkcu_dword(subkey: &str, name: &str) -> Option<u32> {
        let wide_sub = to_wide(subkey);
        let wide_name = to_wide(name);
        let mut hkey = HKEY::default();
        unsafe {
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(wide_sub.as_ptr()),
                0,
                KEY_READ,
                &mut hkey,
            )
            .is_err()
            {
                return None;
            }
            let mut value: u32 = 0;
            let mut size: u32 = std::mem::size_of::<u32>() as u32;
            let mut reg_type = REG_VALUE_TYPE::default();
            let res = RegQueryValueExW(
                hkey,
                PCWSTR(wide_name.as_ptr()),
                None,
                Some(&mut reg_type),
                Some(&mut value as *mut u32 as *mut u8),
                Some(&mut size),
            );
            let _ = RegCloseKey(hkey);
            if res.is_ok() && reg_type == REG_DWORD && size == 4 {
                Some(value)
            } else {
                None
            }
        }
    }

    fn write_hkcu_dword(subkey: &str, name: &str, value: u32) {
        let wide_sub = to_wide(subkey);
        let wide_name = to_wide(name);
        let mut hkey = HKEY::default();
        unsafe {
            if RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(wide_sub.as_ptr()),
                0,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut hkey,
                None,
            )
            .is_err()
            {
                return;
            }
            let bytes = value.to_le_bytes();
            let _ = RegSetValueExW(
                hkey,
                PCWSTR(wide_name.as_ptr()),
                0,
                REG_DWORD,
                Some(&bytes),
            );
            let _ = RegCloseKey(hkey);
        }
    }

    fn delete_hkcu_value(subkey: &str, name: &str) {
        let wide_sub = to_wide(subkey);
        let wide_name = to_wide(name);
        let mut hkey = HKEY::default();
        unsafe {
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(wide_sub.as_ptr()),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            )
            .is_err()
            {
                return;
            }
            let _ = RegDeleteValueW(hkey, PCWSTR(wide_name.as_ptr()));
            let _ = RegCloseKey(hkey);
        }
    }

    fn restore_hkcu_opt_dword(subkey: &str, name: &str, value: Option<u32>) {
        match value {
            Some(v) => write_hkcu_dword(subkey, name, v),
            None => delete_hkcu_value(subkey, name),
        }
    }

    fn read_hkcu_binary(subkey: &str, name: &str) -> Option<Vec<u8>> {
        let wide_sub = to_wide(subkey);
        let wide_name = to_wide(name);
        let mut hkey = HKEY::default();
        unsafe {
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(wide_sub.as_ptr()),
                0,
                KEY_READ,
                &mut hkey,
            )
            .is_err()
            {
                return None;
            }
            let mut size: u32 = 0;
            let mut reg_type = REG_VALUE_TYPE::default();
            let q1 = RegQueryValueExW(
                hkey,
                PCWSTR(wide_name.as_ptr()),
                None,
                Some(&mut reg_type),
                None,
                Some(&mut size),
            );
            if q1.is_err() || reg_type != REG_BINARY || size == 0 || size > 4096 {
                let _ = RegCloseKey(hkey);
                return None;
            }
            let mut buf = vec![0u8; size as usize];
            let q2 = RegQueryValueExW(
                hkey,
                PCWSTR(wide_name.as_ptr()),
                None,
                Some(&mut reg_type),
                Some(buf.as_mut_ptr()),
                Some(&mut size),
            );
            let _ = RegCloseKey(hkey);
            if q2.is_ok() && reg_type == REG_BINARY {
                buf.truncate(size as usize);
                Some(buf)
            } else {
                None
            }
        }
    }

    fn write_hkcu_binary(subkey: &str, name: &str, data: &[u8]) {
        let wide_sub = to_wide(subkey);
        let wide_name = to_wide(name);
        let mut hkey = HKEY::default();
        unsafe {
            if RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(wide_sub.as_ptr()),
                0,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut hkey,
                None,
            )
            .is_err()
            {
                return;
            }
            let _ = RegSetValueExW(
                hkey,
                PCWSTR(wide_name.as_ptr()),
                0,
                REG_BINARY,
                Some(data),
            );
            let _ = RegCloseKey(hkey);
        }
    }

    pub fn get_desktop_wallpaper() -> String {
        let mut buf = vec![0u16; 1024];
        unsafe {
            let ok = SystemParametersInfoW(
                SPI_GETDESKWALLPAPER,
                buf.len() as u32,
                Some(buf.as_mut_ptr() as *mut c_void),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            );
            if ok.is_err() {
                return String::new();
            }
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }

    pub fn set_desktop_wallpaper(path: &Path) {
        let path_str = path.to_string_lossy();
        let wide = to_wide(&path_str);
        unsafe {
            let _ = SystemParametersInfoW(
                SPI_SETDESKWALLPAPER,
                0,
                Some(wide.as_ptr() as *mut c_void),
                SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
            );
        }
    }

    fn set_desktop_wallpaper_str(path: &str) {
        let wide = to_wide(path);
        unsafe {
            let _ = SystemParametersInfoW(
                SPI_SETDESKWALLPAPER,
                0,
                Some(wide.as_ptr() as *mut c_void),
                SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
            );
        }
    }

    fn broadcast_color_change(colorization_argb: Option<u32>) {
        let immersive = to_wide("ImmersiveColorSet");
        unsafe {
            let _ = SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                WPARAM(0),
                LPARAM(immersive.as_ptr() as isize),
                SMTO_ABORTIFHUNG,
                500,
                None,
            );
            if let Some(argb) = colorization_argb {
                let _ = SendMessageTimeoutW(
                    HWND_BROADCAST,
                    WM_DWMCOLORIZATIONCOLORCHANGED,
                    WPARAM(argb as usize),
                    LPARAM(1),
                    SMTO_ABORTIFHUNG,
                    500,
                    None,
                );
            }
        }
    }

    pub fn capture_original_theme() -> OriginalWindowsTheme {
        OriginalWindowsTheme {
            version: 2,
            wallpaper_path: get_desktop_wallpaper(),
            dwm: DwmBackup {
                accent_color: read_hkcu_dword(SUBKEY_DWM, "AccentColor"),
                colorization_color: read_hkcu_dword(SUBKEY_DWM, "ColorizationColor"),
                color_prevalence: read_hkcu_dword(SUBKEY_DWM, "ColorPrevalence"),
            },
            explorer_accent: ExplorerAccentBackup {
                accent_color_menu: read_hkcu_dword(SUBKEY_EXPLORER_ACCENT, "AccentColorMenu"),
                start_color_menu: read_hkcu_dword(SUBKEY_EXPLORER_ACCENT, "StartColorMenu"),
                accent_palette: read_hkcu_binary(SUBKEY_EXPLORER_ACCENT, "AccentPalette"),
            },
            personalize: PersonalizeBackup {
                apps_use_light_theme: read_hkcu_dword(SUBKEY_PERSONALIZE, "AppsUseLightTheme"),
                system_uses_light_theme: read_hkcu_dword(
                    SUBKEY_PERSONALIZE,
                    "SystemUsesLightTheme",
                ),
                color_prevalence: read_hkcu_dword(SUBKEY_PERSONALIZE, "ColorPrevalence"),
            },
        }
    }

    pub fn apply_accent_colors(spec: SeasonalAccentSpec, original_apps_light: Option<u32>) {
        let abgr = spec.accent_abgr();
        let start_abgr = spec.start_abgr();
        let colorization = spec.colorization_argb();
        let palette = spec.accent_palette();

        // DWM window titlebar/border accent & prevalence
        write_hkcu_dword(SUBKEY_DWM, "AccentColor", abgr);
        write_hkcu_dword(SUBKEY_DWM, "ColorizationColor", colorization);
        write_hkcu_dword(SUBKEY_DWM, "ColorPrevalence", 1);

        // Explorer Start / Accent menu colors + Windows 11 taskbar AccentPalette
        write_hkcu_dword(SUBKEY_EXPLORER_ACCENT, "AccentColorMenu", abgr);
        write_hkcu_dword(SUBKEY_EXPLORER_ACCENT, "StartColorMenu", start_abgr);
        write_hkcu_binary(SUBKEY_EXPLORER_ACCENT, "AccentPalette", &palette);

        // Personalize taskbar tinting (Windows requires SystemUsesLightTheme = 0
        // for ColorPrevalence = 1 to tint the taskbar & Start cleanly)
        write_hkcu_dword(SUBKEY_PERSONALIZE, "ColorPrevalence", 1);
        write_hkcu_dword(SUBKEY_PERSONALIZE, "SystemUsesLightTheme", 0);
        if spec.force_dark_apps {
            write_hkcu_dword(SUBKEY_PERSONALIZE, "AppsUseLightTheme", 0);
        } else if let Some(orig) = original_apps_light {
            write_hkcu_dword(SUBKEY_PERSONALIZE, "AppsUseLightTheme", orig);
        }

        broadcast_color_change(Some(colorization));
    }

    pub fn restore_wallpaper(backup: &OriginalWindowsTheme) {
        // Restore original wallpaper (empty string restores solid color desktop)
        if backup.wallpaper_path.is_empty() || Path::new(&backup.wallpaper_path).exists() {
            set_desktop_wallpaper_str(&backup.wallpaper_path);
        }
    }

    pub fn restore_colors(backup: &OriginalWindowsTheme) {
        // Restore DWM values
        restore_hkcu_opt_dword(SUBKEY_DWM, "AccentColor", backup.dwm.accent_color);
        restore_hkcu_opt_dword(
            SUBKEY_DWM,
            "ColorizationColor",
            backup.dwm.colorization_color,
        );
        restore_hkcu_opt_dword(SUBKEY_DWM, "ColorPrevalence", backup.dwm.color_prevalence);

        // Restore Explorer Accent values + AccentPalette
        restore_hkcu_opt_dword(
            SUBKEY_EXPLORER_ACCENT,
            "AccentColorMenu",
            backup.explorer_accent.accent_color_menu,
        );
        restore_hkcu_opt_dword(
            SUBKEY_EXPLORER_ACCENT,
            "StartColorMenu",
            backup.explorer_accent.start_color_menu,
        );
        if let Some(ref palette) = backup.explorer_accent.accent_palette {
            write_hkcu_binary(SUBKEY_EXPLORER_ACCENT, "AccentPalette", palette);
        } else if backup.version >= 2 {
            delete_hkcu_value(SUBKEY_EXPLORER_ACCENT, "AccentPalette");
        }

        // Restore Personalize values
        restore_hkcu_opt_dword(
            SUBKEY_PERSONALIZE,
            "AppsUseLightTheme",
            backup.personalize.apps_use_light_theme,
        );
        restore_hkcu_opt_dword(
            SUBKEY_PERSONALIZE,
            "SystemUsesLightTheme",
            backup.personalize.system_uses_light_theme,
        );
        restore_hkcu_opt_dword(
            SUBKEY_PERSONALIZE,
            "ColorPrevalence",
            backup.personalize.color_prevalence,
        );

        broadcast_color_change(backup.dwm.colorization_color);
    }

    pub fn restore_theme(backup: &OriginalWindowsTheme) {
        restore_colors(backup);
        restore_wallpaper(backup);
    }
}

// ============================================================================
// Deterministic Procedural Wallpaper Generator (tiny-skia / crate::gfx)
// ============================================================================

/// Fast deterministic xorshift64* PRNG so procedural scenery is rich, organic,
/// and 100% reproducible across renders without OS RNG overhead.
struct DetRng(u64);

impl DetRng {
    fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }
}

/// Generates a pure procedural, high-resolution vector seasonal wallpaper
/// rendered with `crate::gfx::{Canvas, Brush, CurvePath, Pen, RectF}`.
pub fn generate_seasonal_wallpaper(theme: ActiveTheme, width: u32, height: u32) -> Option<Pixmap> {
    if width == 0 || height == 0 {
        return None;
    }
    let w = width.min(3840);
    let h = height.min(2160);
    let mut pm = Pixmap::new(w, h)?;
    let mut c = Canvas::new(&mut pm);
    let wf = w as f32;
    let hf = h as f32;

    match theme {
        ActiveTheme::Winter => draw_winter(&mut c, wf, hf),
        ActiveTheme::Spring => draw_spring(&mut c, wf, hf),
        ActiveTheme::Summer => draw_summer(&mut c, wf, hf),
        ActiveTheme::Autumn => draw_autumn(&mut c, wf, hf),
        ActiveTheme::Halloween => draw_halloween(&mut c, wf, hf),
        ActiveTheme::NewYear => draw_new_year(&mut c, wf, hf),
        ActiveTheme::StarryNight => draw_starry_night(&mut c, wf, hf),
    }

    Some(pm)
}

fn fill_vertical_gradient(c: &mut Canvas, rect: RectF, stops: Vec<(f32, Color)>) {
    let brush = Brush::Linear {
        x0: rect.x,
        y0: rect.y,
        x1: rect.x,
        y1: rect.y + rect.h,
        stops,
    };
    c.draw_rect(rect, Some(&brush), None);
}

fn draw_radial_glow(c: &mut Canvas, cx: f32, cy: f32, r: f32, stops: Vec<(f32, Color)>) {
    let brush = Brush::Radial { cx, cy, r, stops };
    c.draw_ellipse_center(cx, cy, r, r, Some(&brush), None);
}

fn draw_sparkle_star(c: &mut Canvas, cx: f32, cy: f32, radius: f32, color: Color) {
    let inner = radius * 0.22;
    let mut p = CurvePath::new();
    p.move_to(cx, cy - radius);
    p.quad_to(cx + inner * 0.5, cy - inner * 0.5, cx + radius, cy);
    p.quad_to(cx + inner * 0.5, cy + inner * 0.5, cx, cy + radius);
    p.quad_to(cx - inner * 0.5, cy + inner * 0.5, cx - radius, cy);
    p.quad_to(cx - inner * 0.5, cy - inner * 0.5, cx, cy - radius);
    p.close();
    c.draw_path(&p, Some(&Brush::Solid(color)), None);
}

fn draw_starfield(
    c: &mut Canvas,
    rng: &mut DetRng,
    w: f32,
    h: f32,
    max_y_frac: f32,
    count: usize,
    sparkle_count: usize,
) {
    let u = w.min(h);
    for _ in 0..count {
        let sx = rng.range(0.01, 0.99) * w;
        let sy = rng.range(0.015, max_y_frac) * h;
        let fade = (1.0 - (sy / (h * max_y_frac)).powf(1.8)).clamp(0.18, 1.0);
        let r = rng.range(0.0007, 0.0022) * u;
        let alpha = (rng.range(90.0, 245.0) * fade) as u8;
        let tint = rng.f32();
        let col = if tint < 0.25 {
            rgba(185, 222, 255, alpha)
        } else if tint < 0.42 {
            rgba(255, 236, 198, alpha)
        } else {
            rgba(244, 248, 255, alpha)
        };
        c.draw_ellipse_center(sx, sy, r, r, Some(&Brush::Solid(col)), None);
    }
    for _ in 0..sparkle_count {
        let sx = rng.range(0.05, 0.95) * w;
        let sy = rng.range(0.04, max_y_frac * 0.78) * h;
        let r = rng.range(0.005, 0.011) * u;
        draw_radial_glow(
            c,
            sx,
            sy,
            r * 1.9,
            vec![
                (0.0, rgba(220, 242, 255, 110)),
                (1.0, rgba(220, 242, 255, 0)),
            ],
        );
        draw_sparkle_star(c, sx, sy, r, rgba(255, 255, 255, 235));
    }
}

fn draw_hill_band(
    c: &mut Canvas,
    w: f32,
    h: f32,
    pts: &[(f32, f32)],
    brush: &Brush,
    rim_pen: Option<Pen>,
) {
    if pts.len() < 2 {
        return;
    }
    let mut p = CurvePath::new();
    p.move_to(-w * 0.02, h * 1.04);
    p.line_to(pts[0].0 * w, pts[0].1 * h);
    for i in 0..pts.len() - 1 {
        let (x0, y0) = (pts[i].0 * w, pts[i].1 * h);
        let (x1, y1) = (pts[i + 1].0 * w, pts[i + 1].1 * h);
        let mx = (x0 + x1) * 0.5;
        p.cubic_to(mx, y0, mx, y1, x1, y1);
    }
    p.line_to(w * 1.02, h * 1.04);
    p.close();
    c.draw_path(&p, Some(brush), None);

    if let Some(pen) = rim_pen {
        let mut ridge = CurvePath::new();
        ridge.move_to(pts[0].0 * w, pts[0].1 * h);
        for i in 0..pts.len() - 1 {
            let (x0, y0) = (pts[i].0 * w, pts[i].1 * h);
            let (x1, y1) = (pts[i + 1].0 * w, pts[i + 1].1 * h);
            let mx = (x0 + x1) * 0.5;
            ridge.cubic_to(mx, y0, mx, y1, x1, y1);
        }
        c.draw_path(&ridge, None, Some(pen));
    }
}

fn draw_snowy_pine(c: &mut Canvas, cx: f32, base_y: f32, height: f32, dark: Color, snow: Color) {
    let trunk_w = height * 0.085;
    let trunk_h = height * 0.16;
    c.draw_rect(
        RectF::new(cx - trunk_w * 0.5, base_y - trunk_h, trunk_w, trunk_h + 2.0),
        Some(&Brush::Solid(rgba(16, 26, 44, 245))),
        None,
    );

    let tiers = 4;
    for t in 0..tiers {
        let frac = t as f32 / (tiers as f32);
        let top_y = base_y - height * (0.48 + frac * 0.52);
        let bot_y = base_y - height * (0.12 + frac * 0.44);
        let half_w = height * (0.34 - frac * 0.065);

        let mut bough = CurvePath::new();
        bough.move_to(cx, top_y);
        bough.quad_to(cx + half_w * 0.55, (top_y + bot_y) * 0.55, cx + half_w, bot_y);
        bough.quad_to(cx, bot_y - height * 0.03, cx - half_w, bot_y);
        bough.quad_to(cx - half_w * 0.55, (top_y + bot_y) * 0.55, cx, top_y);
        bough.close();
        c.draw_path(&bough, Some(&Brush::Solid(dark)), None);

        // Snow cap on upper ridge of each bough
        let cap_bot = top_y + (bot_y - top_y) * 0.44;
        let cap_w = half_w * 0.52;
        let mut cap = CurvePath::new();
        cap.move_to(cx, top_y);
        cap.quad_to(cx + cap_w * 0.5, (top_y + cap_bot) * 0.52, cx + cap_w, cap_bot);
        cap.quad_to(cx + cap_w * 0.25, cap_bot + height * 0.02, cx, cap_bot - height * 0.015);
        cap.quad_to(cx - cap_w * 0.25, cap_bot + height * 0.02, cx - cap_w, cap_bot);
        cap.quad_to(cx - cap_w * 0.5, (top_y + cap_bot) * 0.52, cx, top_y);
        cap.close();
        c.draw_path(&cap, Some(&Brush::Solid(snow)), None);
    }
}

// ----------------------------------------------------------------------------
// 1. WINTER: Alpine Midnight-Indigo Sky, Crescent Moon, Snowy Peaks & Pines
// ----------------------------------------------------------------------------
fn draw_winter(c: &mut Canvas, w: f32, h: f32) {
    let u = w.min(h);
    let mut rng = DetRng::new(0x5749_4E54_4552_0001);

    // Deep alpine midnight-indigo sky
    fill_vertical_gradient(
        c,
        RectF::new(0.0, 0.0, w, h),
        vec![
            (0.0, rgb(8, 15, 38)),
            (0.32, rgb(16, 33, 72)),
            (0.62, rgb(32, 62, 108)),
            (0.84, rgb(66, 106, 152)),
            (1.0, rgb(120, 160, 198)),
        ],
    );

    // Horizon misty frost glow
    draw_radial_glow(
        c,
        w * 0.52,
        h * 0.68,
        w * 0.58,
        vec![
            (0.0, rgba(135, 195, 245, 72)),
            (0.55, rgba(78, 138, 200, 28)),
            (1.0, rgba(40, 80, 140, 0)),
        ],
    );

    // Twinkling starfield
    draw_starfield(c, &mut rng, w, h, 0.56, 175, 11);

    // Crescent moon + halo
    let mx = w * 0.78;
    let my = h * 0.21;
    let mr = u * 0.068;
    draw_radial_glow(
        c,
        mx,
        my,
        mr * 4.2,
        vec![
            (0.0, rgba(210, 236, 255, 105)),
            (0.35, rgba(145, 202, 255, 42)),
            (1.0, rgba(90, 150, 225, 0)),
        ],
    );
    let moon = crescent_moon_path(mx, my, mr, mx + mr * 0.44, my - mr * 0.22, mr * 0.88);
    c.draw_path(&moon, Some(&Brush::Solid(rgb(252, 248, 228))), None);

    // Far misty alpine mountain range
    let far_peaks: &[(f32, f32)] = &[
        (-0.04, 0.72),
        (0.09, 0.48),
        (0.19, 0.60),
        (0.32, 0.40),
        (0.45, 0.56),
        (0.58, 0.43),
        (0.71, 0.57),
        (0.84, 0.44),
        (0.95, 0.55),
        (1.05, 0.70),
    ];
    let mut far_poly = Vec::with_capacity(far_peaks.len() + 2);
    far_poly.push((-w * 0.04, h));
    for &(px, py) in far_peaks {
        far_poly.push((px * w, py * h));
    }
    far_poly.push((w * 1.05, h));
    let far_brush = Brush::Linear {
        x0: 0.0,
        y0: h * 0.38,
        x1: 0.0,
        y1: h * 0.78,
        stops: vec![
            (0.0, rgb(92, 132, 178)),
            (0.55, rgb(52, 86, 132)),
            (1.0, rgb(32, 58, 98)),
        ],
    };
    c.draw_polygon(&far_poly, Some(&far_brush), None);

    // Moonlit snow facets on far peaks
    for &(px, py, next_x, next_y) in &[
        (0.09, 0.48, 0.19, 0.60),
        (0.32, 0.40, 0.45, 0.56),
        (0.58, 0.43, 0.71, 0.57),
        (0.84, 0.44, 0.95, 0.55),
    ] {
        let ridge_pts = [
            (px * w, py * h),
            ((px + (next_x - px) * 0.48) * w, (py + (next_y - py) * 0.55) * h),
            ((px + (next_x - px) * 0.15) * w, (py + (next_y - py) * 0.62) * h),
        ];
        c.draw_polygon(&ridge_pts, Some(&Brush::Solid(rgba(195, 224, 250, 88))), None);
    }

    // Mid mountain range
    let mid_peaks: &[(f32, f32)] = &[
        (-0.04, 0.76),
        (0.06, 0.56),
        (0.18, 0.67),
        (0.28, 0.52),
        (0.42, 0.68),
        (0.66, 0.64),
        (0.79, 0.51),
        (0.92, 0.63),
        (1.04, 0.74),
    ];
    let mut mid_poly = Vec::with_capacity(mid_peaks.len() + 2);
    mid_poly.push((-w * 0.04, h));
    for &(px, py) in mid_peaks {
        mid_poly.push((px * w, py * h));
    }
    mid_poly.push((w * 1.04, h));
    let mid_brush = Brush::Linear {
        x0: 0.0,
        y0: h * 0.50,
        x1: 0.0,
        y1: h * 0.85,
        stops: vec![
            (0.0, rgb(64, 102, 148)),
            (0.5, rgb(34, 62, 104)),
            (1.0, rgb(22, 42, 76)),
        ],
    };
    c.draw_polygon(&mid_poly, Some(&mid_brush), None);

    // Valley mist band
    fill_vertical_gradient(
        c,
        RectF::new(0.0, h * 0.58, w, h * 0.24),
        vec![
            (0.0, rgba(168, 212, 248, 0)),
            (0.55, rgba(176, 218, 250, 75)),
            (1.0, rgba(185, 224, 252, 0)),
        ],
    );

    // Back snow hill
    let hill1_brush = Brush::Linear {
        x0: 0.0,
        y0: h * 0.68,
        x1: 0.0,
        y1: h * 0.96,
        stops: vec![(0.0, rgb(196, 224, 248)), (1.0, rgb(122, 162, 204))],
    };
    draw_hill_band(
        c,
        w,
        h,
        &[
            (-0.02, 0.73),
            (0.22, 0.78),
            (0.50, 0.74),
            (0.78, 0.79),
            (1.02, 0.72),
        ],
        &hill1_brush,
        Some(Pen::round(rgba(235, 247, 255, 130), (u * 0.0025).max(1.0))),
    );

    // Distant pine silhouettes on back ridge
    for &(px, py, ph) in &[
        (0.05, 0.76, 0.095),
        (0.11, 0.78, 0.11),
        (0.16, 0.79, 0.085),
        (0.84, 0.78, 0.09),
        (0.89, 0.76, 0.115),
        (0.95, 0.75, 0.10),
    ] {
        draw_snowy_pine(
            c,
            px * w,
            py * h,
            ph * h,
            rgb(26, 52, 86),
            rgba(210, 236, 255, 195),
        );
    }

    // Foreground rolling snow hills
    let hill2_brush = Brush::Linear {
        x0: 0.0,
        y0: h * 0.76,
        x1: 0.0,
        y1: h,
        stops: vec![
            (0.0, rgb(232, 244, 255)),
            (0.55, rgb(186, 214, 242)),
            (1.0, rgb(146, 182, 218)),
        ],
    };
    draw_hill_band(
        c,
        w,
        h,
        &[
            (-0.02, 0.80),
            (0.26, 0.87),
            (0.56, 0.84),
            (0.82, 0.88),
            (1.02, 0.79),
        ],
        &hill2_brush,
        Some(Pen::round(rgba(255, 255, 255, 180), (u * 0.003).max(1.2))),
    );

    // Foreground snowy pines framing left & right edges
    for &(px, py, ph) in &[
        (0.03, 0.90, 0.21),
        (0.09, 0.93, 0.26),
        (0.17, 0.94, 0.17),
        (0.23, 0.93, 0.12),
        (0.79, 0.94, 0.13),
        (0.85, 0.95, 0.19),
        (0.92, 0.93, 0.25),
        (0.98, 0.91, 0.20),
    ] {
        draw_snowy_pine(
            c,
            px * w,
            py * h,
            ph * h,
            rgb(15, 33, 58),
            rgba(232, 246, 255, 235),
        );
    }

    // Soft drifting snow bokeh particles
    for _ in 0..48 {
        let fx = rng.range(0.02, 0.98) * w;
        let fy = rng.range(0.08, 0.95) * h;
        let fr = rng.range(0.0015, 0.0042) * u;
        let a = rng.range(45.0, 150.0) as u8;
        c.draw_ellipse_center(fx, fy, fr, fr, Some(&Brush::Solid(rgba(235, 247, 255, a))), None);
    }
}

// ----------------------------------------------------------------------------
// 2. SPRING: Pastel Sunrise Sky, Sunlit Green Meadows, Blooming Sakura Canopies
// ----------------------------------------------------------------------------
fn draw_spring(c: &mut Canvas, w: f32, h: f32) {
    let u = w.min(h);
    let mut rng = DetRng::new(0x5350_5249_4E47_0002);

    // Soft pastel sunrise sky (sky blue -> lavender blush -> warm peach)
    fill_vertical_gradient(
        c,
        RectF::new(0.0, 0.0, w, h),
        vec![
            (0.0, rgb(110, 186, 234)),
            (0.32, rgb(166, 212, 245)),
            (0.58, rgb(246, 206, 222)),
            (0.80, rgb(255, 228, 208)),
            (1.0, rgb(255, 244, 224)),
        ],
    );

    // Morning sun + warm halo
    let sx = w * 0.56;
    let sy = h * 0.56;
    draw_radial_glow(
        c,
        sx,
        sy,
        u * 0.42,
        vec![
            (0.0, rgba(255, 250, 224, 210)),
            (0.30, rgba(255, 224, 198, 125)),
            (0.68, rgba(252, 196, 212, 48)),
            (1.0, rgba(252, 196, 212, 0)),
        ],
    );
    c.draw_ellipse_center(
        sx,
        sy,
        u * 0.055,
        u * 0.055,
        Some(&Brush::Solid(rgba(255, 253, 240, 225))),
        None,
    );

    // Soft sunlit clouds
    for &(cx, cy, rw, rh, a) in &[
        (0.24, 0.22, 0.14, 0.032, 130u8),
        (0.31, 0.24, 0.10, 0.025, 115),
        (0.73, 0.18, 0.15, 0.030, 125),
        (0.80, 0.21, 0.09, 0.022, 105),
        (0.48, 0.31, 0.11, 0.022, 95),
    ] {
        c.draw_ellipse_center(
            cx * w,
            cy * h,
            rw * w,
            rh * h,
            Some(&Brush::Solid(rgba(255, 246, 248, a))),
            None,
        );
    }

    // Distant hazy pastel-sage hills
    let dist_brush = Brush::Linear {
        x0: 0.0,
        y0: h * 0.58,
        x1: 0.0,
        y1: h * 0.86,
        stops: vec![(0.0, rgb(158, 196, 178)), (1.0, rgb(120, 168, 146))],
    };
    draw_hill_band(
        c,
        w,
        h,
        &[
            (-0.02, 0.65),
            (0.24, 0.60),
            (0.52, 0.66),
            (0.78, 0.59),
            (1.02, 0.64),
        ],
        &dist_brush,
        None,
    );

    // Sunlit mid rolling green meadow
    let mid_brush = Brush::Linear {
        x0: 0.0,
        y0: h * 0.66,
        x1: 0.0,
        y1: h * 0.95,
        stops: vec![
            (0.0, rgb(156, 216, 128)),
            (0.55, rgb(104, 178, 102)),
            (1.0, rgb(76, 146, 84)),
        ],
    };
    draw_hill_band(
        c,
        w,
        h,
        &[
            (-0.02, 0.72),
            (0.28, 0.76),
            (0.58, 0.70),
            (0.84, 0.75),
            (1.02, 0.69),
        ],
        &mid_brush,
        Some(Pen::round(rgba(230, 250, 186, 120), (u * 0.0025).max(1.0))),
    );

    // Foreground meadow
    let fg_brush = Brush::Linear {
        x0: 0.0,
        y0: h * 0.78,
        x1: 0.0,
        y1: h,
        stops: vec![
            (0.0, rgb(120, 194, 106)),
            (0.6, rgb(80, 152, 82)),
            (1.0, rgb(56, 118, 66)),
        ],
    };
    draw_hill_band(
        c,
        w,
        h,
        &[
            (-0.02, 0.84),
            (0.22, 0.80),
            (0.50, 0.86),
            (0.76, 0.81),
            (1.02, 0.85),
        ],
        &fg_brush,
        None,
    );

    // Meadow wildflowers
    for _ in 0..55 {
        let fx = rng.range(0.03, 0.97) * w;
        let fy = rng.range(0.84, 0.98) * h;
        let fr = rng.range(0.0022, 0.0044) * u;
        let col = match rng.next_u64() % 3 {
            0 => rgba(255, 248, 210, 220),
            1 => rgba(255, 192, 214, 215),
            _ => rgba(255, 255, 255, 210),
        };
        c.draw_ellipse_center(fx, fy, fr, fr, Some(&Brush::Solid(col)), None);
    }

    // Blooming sakura tree canopies framing left & right sides
    draw_sakura_tree(c, w * 0.09, h * 0.88, h * 0.56, 1.0, &mut rng);
    draw_sakura_tree(c, w * 0.91, h * 0.89, h * 0.60, -1.0, &mut rng);

    // Floating pink sakura petals drifting across the sunlit breeze
    for _ in 0..42 {
        let px = rng.range(0.05, 0.95) * w;
        let py = rng.range(0.10, 0.88) * h;
        let pr = rng.range(0.0045, 0.0095) * u;
        let ang = rng.range(-35.0, 55.0);
        let col = if rng.f32() < 0.5 {
            rgba(255, 214, 230, 220)
        } else {
            rgba(246, 152, 184, 210)
        };
        c.save();
        c.translate(px, py);
        c.rotate_deg(ang);
        let mut petal = CurvePath::new();
        petal.move_to(-pr, 0.0);
        petal.quad_to(0.0, -pr * 0.82, pr, 0.0);
        petal.quad_to(0.0, pr * 0.82, -pr, 0.0);
        petal.close();
        c.draw_path(&petal, Some(&Brush::Solid(col)), None);
        c.restore();
    }
}

fn draw_sakura_tree(c: &mut Canvas, base_x: f32, base_y: f32, scale: f32, dir: f32, rng: &mut DetRng) {
    let bark = rgb(78, 52, 54);
    let mut trunk = CurvePath::new();
    trunk.move_to(base_x - scale * 0.055, base_y + scale * 0.14);
    trunk.quad_to(
        base_x - scale * 0.02 * dir,
        base_y - scale * 0.25,
        base_x + scale * 0.08 * dir,
        base_y - scale * 0.54,
    );
    trunk.line_to(base_x + scale * 0.14 * dir, base_y - scale * 0.52);
    trunk.quad_to(
        base_x + scale * 0.04 * dir,
        base_y - scale * 0.22,
        base_x + scale * 0.065,
        base_y + scale * 0.14,
    );
    trunk.close();
    c.draw_path(&trunk, Some(&Brush::Solid(bark)), None);

    // Reaching branches
    let pen = Pen::round(bark, (scale * 0.024).max(2.0));
    let mut br1 = CurvePath::new();
    br1.move_to(base_x + scale * 0.05 * dir, base_y - scale * 0.38);
    br1.quad_to(
        base_x + scale * 0.24 * dir,
        base_y - scale * 0.48,
        base_x + scale * 0.42 * dir,
        base_y - scale * 0.44,
    );
    c.draw_path(&br1, None, Some(pen));

    let mut br2 = CurvePath::new();
    br2.move_to(base_x + scale * 0.08 * dir, base_y - scale * 0.48);
    br2.quad_to(
        base_x + scale * 0.18 * dir,
        base_y - scale * 0.66,
        base_x + scale * 0.30 * dir,
        base_y - scale * 0.68,
    );
    c.draw_path(&br2, None, Some(Pen::round(bark, (scale * 0.017).max(1.5))));

    // Layered sakura canopy blossom clusters
    let puffs: &[(f32, f32, f32)] = &[
        (-0.04, -0.58, 0.18),
        (0.10, -0.66, 0.21),
        (0.26, -0.64, 0.19),
        (0.40, -0.50, 0.17),
        (0.18, -0.50, 0.20),
        (-0.10, -0.46, 0.16),
        (0.32, -0.38, 0.13),
    ];
    for &(dx, dy, r) in puffs {
        let px = base_x + dx * scale * dir;
        let py = base_y + dy * scale;
        let rad = r * scale;
        c.draw_ellipse_center(
            px,
            py + rad * 0.10,
            rad * 1.05,
            rad * 0.84,
            Some(&Brush::Solid(rgba(226, 114, 152, 232))),
            None,
        );
        c.draw_ellipse_center(
            px - rad * 0.06 * dir,
            py - rad * 0.04,
            rad * 0.92,
            rad * 0.74,
            Some(&Brush::Solid(rgba(246, 154, 186, 235))),
            None,
        );
        c.draw_ellipse_center(
            px - rad * 0.14 * dir,
            py - rad * 0.14,
            rad * 0.66,
            rad * 0.52,
            Some(&Brush::Solid(rgba(255, 212, 228, 228))),
            None,
        );
    }

    // Tiny bright highlight blossom dots inside canopy
    for _ in 0..24 {
        let px = base_x + rng.range(-0.14, 0.44) * scale * dir;
        let py = base_y + rng.range(-0.76, -0.36) * scale;
        let r = rng.range(0.012, 0.024) * scale;
        c.draw_ellipse_center(px, py, r, r, Some(&Brush::Solid(rgba(255, 242, 248, 200))), None);
    }
}

// ----------------------------------------------------------------------------
// 3. SUMMER: Golden-Blue Tropical Sky, Glowing Sun, Turquoise Ocean & Palms
// ----------------------------------------------------------------------------
fn draw_summer(c: &mut Canvas, w: f32, h: f32) {
    let u = w.min(h);
    let mut rng = DetRng::new(0x5355_4D4D_4552_0003);
    let horizon = h * 0.55;

    // Radiant golden-blue tropical sky
    fill_vertical_gradient(
        c,
        RectF::new(0.0, 0.0, w, horizon + 4.0),
        vec![
            (0.0, rgb(22, 114, 206)),
            (0.42, rgb(54, 174, 232)),
            (0.78, rgb(138, 226, 238)),
            (1.0, rgb(255, 242, 198)),
        ],
    );

    // Warm glowing sun with layered halo
    let sx = w * 0.27;
    let sy = h * 0.25;
    draw_radial_glow(
        c,
        sx,
        sy,
        u * 0.34,
        vec![
            (0.0, rgba(255, 252, 226, 235)),
            (0.24, rgba(255, 232, 152, 145)),
            (0.62, rgba(255, 220, 140, 40)),
            (1.0, rgba(255, 220, 140, 0)),
        ],
    );
    c.draw_ellipse_center(
        sx,
        sy,
        u * 0.062,
        u * 0.062,
        Some(&Brush::Solid(rgb(255, 253, 235))),
        None,
    );

    // Fluffy sunlit cumulus clouds
    for &(cx, cy, s) in &[(0.66, 0.24, 1.0), (0.82, 0.32, 0.72), (0.12, 0.38, 0.65)] {
        let rx = w * 0.075 * s;
        let ry = h * 0.032 * s;
        let x0 = cx * w;
        let y0 = cy * h;
        let col = rgba(255, 253, 248, 175);
        c.draw_ellipse_center(x0, y0, rx, ry, Some(&Brush::Solid(col)), None);
        c.draw_ellipse_center(
            x0 - rx * 0.55,
            y0 + ry * 0.22,
            rx * 0.68,
            ry * 0.75,
            Some(&Brush::Solid(col)),
            None,
        );
        c.draw_ellipse_center(
            x0 + rx * 0.58,
            y0 + ry * 0.18,
            rx * 0.74,
            ry * 0.78,
            Some(&Brush::Solid(col)),
            None,
        );
    }

    // Distant tropical island silhouette on horizon
    let mut isl = CurvePath::new();
    isl.move_to(w * 0.58, horizon + 2.0);
    isl.quad_to(w * 0.66, horizon - h * 0.055, w * 0.74, horizon - h * 0.022);
    isl.quad_to(w * 0.80, horizon - h * 0.042, w * 0.87, horizon + 2.0);
    isl.close();
    c.draw_path(&isl, Some(&Brush::Solid(rgba(52, 134, 158, 175))), None);

    // Shimmering turquoise ocean
    fill_vertical_gradient(
        c,
        RectF::new(0.0, horizon, w, h - horizon),
        vec![
            (0.0, rgb(12, 146, 176)),
            (0.28, rgb(24, 186, 206)),
            (0.66, rgb(76, 214, 224)),
            (1.0, rgb(146, 232, 234)),
        ],
    );

    // Sunlit reflection column on ocean surface
    for i in 0..18 {
        let t = i as f32 / 17.0;
        let ry = horizon + (h * 0.29) * (t * t * 0.7 + t * 0.3) + 2.0;
        let rw = u * (0.045 + t * 0.13) * rng.range(0.75, 1.25);
        let rh = (u * (0.002 + t * 0.003)).max(1.2);
        let ox = rng.range(-0.015, 0.015) * w;
        let a = (205.0 - t * 95.0) as u8;
        c.draw_ellipse_center(
            sx + ox,
            ry,
            rw,
            rh,
            Some(&Brush::Solid(rgba(255, 250, 210, a))),
            None,
        );
    }

    // Crisp horizontal ocean light ripples
    for _ in 0..46 {
        let rx = rng.range(0.04, 0.96) * w;
        let ry = rng.range(0.57, 0.82) * h;
        let len = rng.range(0.025, 0.095) * w;
        let pen = Pen::round(rgba(218, 252, 255, rng.range(55.0, 125.0) as u8), (u * 0.0018).max(1.0));
        c.draw_line(rx - len * 0.5, ry, rx + len * 0.5, ry, pen);
    }

    // Soft white sea-foam wave edge before golden beach
    let foam_brush = Brush::Solid(rgba(255, 255, 255, 165));
    draw_hill_band(
        c,
        w,
        h,
        &[
            (-0.02, 0.86),
            (0.28, 0.88),
            (0.60, 0.82),
            (0.84, 0.76),
            (1.02, 0.73),
        ],
        &foam_brush,
        None,
    );

    // Warm golden curved sandy beach
    let beach_brush = Brush::Linear {
        x0: 0.0,
        y0: h * 0.75,
        x1: 0.0,
        y1: h,
        stops: vec![
            (0.0, rgb(248, 222, 162)),
            (0.55, rgb(236, 196, 122)),
            (1.0, rgb(214, 168, 96)),
        ],
    };
    draw_hill_band(
        c,
        w,
        h,
        &[
            (-0.02, 0.885),
            (0.28, 0.90),
            (0.62, 0.84),
            (0.85, 0.78),
            (1.02, 0.75),
        ],
        &beach_brush,
        Some(Pen::round(rgba(255, 252, 236, 195), (u * 0.003).max(1.2))),
    );

    // Graceful tropical palm silhouettes
    draw_palm_tree(c, w * 0.88, h * 0.84, h * 0.54, -1.0);
    draw_palm_tree(c, w * 0.96, h * 0.81, h * 0.42, -1.0);
    draw_palm_tree(c, w * 0.06, h * 0.93, h * 0.34, 1.0);

    // Distant seabird silhouettes
    let bird_pen = Pen::round(rgba(32, 74, 112, 155), (u * 0.002).max(1.0));
    for &(bx, by, bs) in &[(0.48, 0.28, 0.014), (0.53, 0.25, 0.011), (0.56, 0.30, 0.010)] {
        let x = bx * w;
        let y = by * h;
        let r = bs * u;
        let mut b = CurvePath::new();
        b.move_to(x - r, y + r * 0.2);
        b.quad_to(x - r * 0.45, y - r * 0.45, x, y + r * 0.15);
        b.quad_to(x + r * 0.45, y - r * 0.45, x + r, y + r * 0.2);
        c.draw_path(&b, None, Some(bird_pen));
    }
}

fn draw_palm_tree(c: &mut Canvas, base_x: f32, base_y: f32, scale: f32, lean_dir: f32) {
    let sil = rgb(24, 54, 62);
    let top_x = base_x + scale * 0.22 * lean_dir;
    let top_y = base_y - scale * 0.76;

    // Curved tapered trunk
    let mut trunk = CurvePath::new();
    trunk.move_to(base_x - scale * 0.042, base_y + scale * 0.12);
    trunk.quad_to(
        base_x + scale * 0.02 * lean_dir,
        base_y - scale * 0.40,
        top_x - scale * 0.014,
        top_y,
    );
    trunk.line_to(top_x + scale * 0.014, top_y);
    trunk.quad_to(
        base_x + scale * 0.08 * lean_dir,
        base_y - scale * 0.38,
        base_x + scale * 0.042,
        base_y + scale * 0.12,
    );
    trunk.close();
    c.draw_path(&trunk, Some(&Brush::Solid(sil)), None);

    // Coconuts cluster
    for &(dx, dy) in &[(-0.018, 0.02), (0.016, 0.025), (0.0, 0.036)] {
        c.draw_ellipse_center(
            top_x + dx * scale,
            top_y + dy * scale,
            scale * 0.020,
            scale * 0.020,
            Some(&Brush::Solid(rgb(36, 48, 42))),
            None,
        );
    }

    // Arched palm fronds
    let fronds: [(f32, f32, f32); 6] = [
        (-155.0, 0.34, 0.16),
        (-125.0, 0.32, 0.10),
        (-80.0, 0.28, 0.07),
        (-35.0, 0.33, 0.12),
        (8.0, 0.30, 0.18),
        (158.0, 0.26, 0.18),
    ];
    for &(ang_deg, len, droop) in &fronds {
        let rad = ang_deg.to_radians();
        let ex = top_x + rad.cos() * len * scale;
        let ey = top_y + rad.sin() * len * scale + droop * scale;
        let mx = (top_x + ex) * 0.5;
        let my = (top_y + ey) * 0.5 - scale * 0.075;
        let mut frond = CurvePath::new();
        frond.move_to(top_x, top_y);
        frond.quad_to(mx, my - scale * 0.022, ex, ey);
        frond.quad_to(mx, my + scale * 0.055, top_x, top_y);
        frond.close();
        c.draw_path(&frond, Some(&Brush::Solid(sil)), None);
    }
}

// ----------------------------------------------------------------------------
// 4. AUTUMN: Golden-Hour Amber-to-Crimson Sky, Misty Hills & Maple Trees
// ----------------------------------------------------------------------------
fn draw_autumn(c: &mut Canvas, w: f32, h: f32) {
    let u = w.min(h);
    let mut rng = DetRng::new(0x4155_5455_4D4E_0004);

    // Rich golden-hour amber-to-crimson sunset sky
    fill_vertical_gradient(
        c,
        RectF::new(0.0, 0.0, w, h),
        vec![
            (0.0, rgb(44, 24, 58)),
            (0.24, rgb(124, 40, 56)),
            (0.48, rgb(206, 86, 48)),
            (0.68, rgb(242, 156, 60)),
            (0.86, rgb(255, 214, 118)),
            (1.0, rgb(255, 228, 148)),
        ],
    );

    // Warm setting sun + golden haze
    let sx = w * 0.52;
    let sy = h * 0.56;
    draw_radial_glow(
        c,
        sx,
        sy,
        u * 0.48,
        vec![
            (0.0, rgba(255, 244, 188, 225)),
            (0.28, rgba(255, 196, 98, 130)),
            (0.68, rgba(236, 118, 56, 42)),
            (1.0, rgba(236, 118, 56, 0)),
        ],
    );
    c.draw_ellipse_center(
        sx,
        sy,
        u * 0.072,
        u * 0.072,
        Some(&Brush::Solid(rgba(255, 248, 210, 230))),
        None,
    );

    // Distant warm-plum sunset hills
    let h1 = Brush::Linear {
        x0: 0.0,
        y0: h * 0.56,
        x1: 0.0,
        y1: h * 0.84,
        stops: vec![(0.0, rgb(118, 48, 52)), (1.0, rgb(76, 30, 38))],
    };
    draw_hill_band(
        c,
        w,
        h,
        &[
            (-0.02, 0.64),
            (0.22, 0.59),
            (0.48, 0.65),
            (0.76, 0.58),
            (1.02, 0.63),
        ],
        &h1,
        None,
    );

    // Golden mist band between hill ridges
    fill_vertical_gradient(
        c,
        RectF::new(0.0, h * 0.60, w, h * 0.16),
        vec![
            (0.0, rgba(255, 206, 128, 0)),
            (0.55, rgba(255, 204, 124, 92)),
            (1.0, rgba(255, 186, 108, 0)),
        ],
    );

    // Mid russet-ochre rolling hills
    let h2 = Brush::Linear {
        x0: 0.0,
        y0: h * 0.68,
        x1: 0.0,
        y1: h * 0.94,
        stops: vec![(0.0, rgb(146, 62, 36)), (1.0, rgb(86, 34, 28))],
    };
    draw_hill_band(
        c,
        w,
        h,
        &[
            (-0.02, 0.72),
            (0.26, 0.77),
            (0.56, 0.71),
            (0.84, 0.76),
            (1.02, 0.70),
        ],
        &h2,
        Some(Pen::round(rgba(255, 198, 102, 115), (u * 0.0024).max(1.0))),
    );

    // Second warm mist veil
    fill_vertical_gradient(
        c,
        RectF::new(0.0, h * 0.72, w, h * 0.14),
        vec![
            (0.0, rgba(255, 190, 106, 0)),
            (0.5, rgba(255, 190, 106, 65)),
            (1.0, rgba(255, 170, 90, 0)),
        ],
    );

    // Foreground deep autumn hill
    let h3 = Brush::Linear {
        x0: 0.0,
        y0: h * 0.80,
        x1: 0.0,
        y1: h,
        stops: vec![(0.0, rgb(92, 38, 28)), (1.0, rgb(48, 20, 22))],
    };
    draw_hill_band(
        c,
        w,
        h,
        &[
            (-0.02, 0.83),
            (0.28, 0.88),
            (0.55, 0.83),
            (0.82, 0.87),
            (1.02, 0.81),
        ],
        &h3,
        None,
    );

    // Silhouetted amber/red/gold maple trees framing both sides
    draw_autumn_tree(
        c,
        w * 0.08,
        h * 0.90,
        h * 0.56,
        rgb(196, 52, 36),
        rgb(236, 128, 44),
        rgb(248, 186, 62),
    );
    draw_autumn_tree(
        c,
        w * 0.21,
        h * 0.92,
        h * 0.36,
        rgb(164, 42, 38),
        rgb(222, 98, 38),
        rgb(244, 164, 52),
    );
    draw_autumn_tree(
        c,
        w * 0.91,
        h * 0.89,
        h * 0.58,
        rgb(184, 46, 36),
        rgb(232, 118, 42),
        rgb(252, 192, 68),
    );
    draw_autumn_tree(
        c,
        w * 0.78,
        h * 0.92,
        h * 0.34,
        rgb(152, 46, 34),
        rgb(214, 108, 40),
        rgb(244, 174, 58),
    );

    // Drifting autumn leaves across the sunset sky
    for _ in 0..42 {
        let lx = rng.range(0.04, 0.96) * w;
        let ly = rng.range(0.12, 0.92) * h;
        let lr = rng.range(0.005, 0.011) * u;
        let ang = rng.range(0.0, 360.0);
        let col = match rng.next_u64() % 3 {
            0 => rgba(226, 62, 38, 220),
            1 => rgba(242, 134, 46, 225),
            _ => rgba(252, 196, 64, 220),
        };
        c.save();
        c.translate(lx, ly);
        c.rotate_deg(ang);
        let mut leaf = CurvePath::new();
        leaf.move_to(-lr, 0.0);
        leaf.quad_to(0.0, -lr * 0.78, lr, 0.0);
        leaf.quad_to(0.0, lr * 0.78, -lr, 0.0);
        leaf.close();
        c.draw_path(&leaf, Some(&Brush::Solid(col)), None);
        c.restore();
    }
}

fn draw_autumn_tree(
    c: &mut Canvas,
    base_x: f32,
    base_y: f32,
    scale: f32,
    deep_red: Color,
    amber: Color,
    gold: Color,
) {
    let trunk_col = rgb(44, 22, 22);
    let mut trunk = CurvePath::new();
    trunk.move_to(base_x - scale * 0.048, base_y + scale * 0.14);
    trunk.quad_to(
        base_x - scale * 0.015,
        base_y - scale * 0.25,
        base_x - scale * 0.018,
        base_y - scale * 0.52,
    );
    trunk.line_to(base_x + scale * 0.022, base_y - scale * 0.52);
    trunk.quad_to(
        base_x + scale * 0.018,
        base_y - scale * 0.24,
        base_x + scale * 0.052,
        base_y + scale * 0.14,
    );
    trunk.close();
    c.draw_path(&trunk, Some(&Brush::Solid(trunk_col)), None);

    let clusters: &[(f32, f32, f32)] = &[
        (-0.18, -0.52, 0.17),
        (0.18, -0.50, 0.16),
        (-0.08, -0.66, 0.19),
        (0.10, -0.64, 0.18),
        (0.0, -0.54, 0.21),
    ];
    for &(dx, dy, r) in clusters {
        let px = base_x + dx * scale;
        let py = base_y + dy * scale;
        let rad = r * scale;
        c.draw_ellipse_center(px, py + rad * 0.08, rad, rad * 0.82, Some(&Brush::Solid(deep_red)), None);
        c.draw_ellipse_center(
            px - rad * 0.08,
            py - rad * 0.06,
            rad * 0.84,
            rad * 0.68,
            Some(&Brush::Solid(amber)),
            None,
        );
        c.draw_ellipse_center(
            px - rad * 0.12,
            py - rad * 0.16,
            rad * 0.52,
            rad * 0.42,
            Some(&Brush::Solid(gold)),
            None,
        );
    }
}

// ----------------------------------------------------------------------------
// 5. HALLOWEEN: Spooky Purple Night Sky, Giant Harvest Moon, Gnarled Trees & Bats
// ----------------------------------------------------------------------------
fn draw_halloween(c: &mut Canvas, w: f32, h: f32) {
    let u = w.min(h);
    let mut rng = DetRng::new(0x4841_4C4C_4F57_0005);

    // Deep spooky purple-indigo night sky
    fill_vertical_gradient(
        c,
        RectF::new(0.0, 0.0, w, h),
        vec![
            (0.0, rgb(12, 6, 26)),
            (0.32, rgb(32, 16, 62)),
            (0.65, rgb(60, 30, 102)),
            (0.88, rgb(92, 50, 138)),
            (1.0, rgb(62, 34, 96)),
        ],
    );

    // Subtle starry night upper sky
    draw_starfield(c, &mut rng, w, h, 0.48, 95, 5);

    // Huge glowing harvest full moon
    let mx = w * 0.64;
    let my = h * 0.30;
    let mr = u * 0.148;
    draw_radial_glow(
        c,
        mx,
        my,
        mr * 3.4,
        vec![
            (0.0, rgba(255, 224, 140, 150)),
            (0.35, rgba(232, 162, 92, 68)),
            (0.68, rgba(154, 92, 232, 32)),
            (1.0, rgba(120, 62, 198, 0)),
        ],
    );
    let moon_brush = Brush::Radial {
        cx: mx - mr * 0.18,
        cy: my - mr * 0.18,
        r: mr * 1.15,
        stops: vec![
            (0.0, rgb(255, 246, 206)),
            (0.68, rgb(250, 214, 130)),
            (1.0, rgb(228, 174, 86)),
        ],
    };
    c.draw_ellipse_center(mx, my, mr, mr, Some(&moon_brush), None);

    // Subtle harvest moon craters
    for &(dx, dy, rx, ry, a) in &[
        (-0.28, -0.18, 0.20, 0.16, 48u8),
        (0.24, 0.14, 0.24, 0.19, 44),
        (-0.12, 0.32, 0.15, 0.12, 42),
        (0.32, -0.26, 0.12, 0.10, 38),
    ] {
        c.draw_ellipse_center(
            mx + dx * mr,
            my + dy * mr,
            rx * mr,
            ry * mr,
            Some(&Brush::Solid(rgba(186, 128, 54, a))),
            None,
        );
    }

    // Wispy spooky clouds drifting across lower moon
    for &(cx, cy, rw, rh, a) in &[
        (0.55, 0.39, 0.16, 0.028, 115u8),
        (0.71, 0.37, 0.13, 0.022, 105),
        (0.24, 0.25, 0.15, 0.026, 85),
    ] {
        c.draw_ellipse_center(
            cx * w,
            cy * h,
            rw * w,
            rh * h,
            Some(&Brush::Solid(rgba(28, 14, 54, a))),
            None,
        );
    }

    // Back foggy silhouette hills
    draw_hill_band(
        c,
        w,
        h,
        &[
            (-0.02, 0.72),
            (0.24, 0.66),
            (0.52, 0.73),
            (0.78, 0.67),
            (1.02, 0.72),
        ],
        &Brush::Solid(rgb(28, 15, 50)),
        None,
    );

    // Eerie glowing violet-teal ground fog in the valley
    fill_vertical_gradient(
        c,
        RectF::new(0.0, h * 0.66, w, h * 0.22),
        vec![
            (0.0, rgba(162, 118, 240, 0)),
            (0.52, rgba(154, 112, 232, 82)),
            (1.0, rgba(110, 76, 184, 0)),
        ],
    );

    // Foreground dark silhouette hills
    draw_hill_band(
        c,
        w,
        h,
        &[
            (-0.02, 0.81),
            (0.22, 0.85),
            (0.52, 0.79),
            (0.80, 0.86),
            (1.02, 0.78),
        ],
        &Brush::Solid(rgb(14, 8, 26)),
        None,
    );

    // Gnarled leafless spooky trees
    draw_gnarled_tree(c, w * 0.11, h * 0.86, h * 0.52, 1.0);
    draw_gnarled_tree(c, w * 0.89, h * 0.85, h * 0.46, -1.0);

    // Tiny warm glowing pumpkin lantern silhouette on the middle hill
    let px = w * 0.49;
    let py = h * 0.795;
    let pr = u * 0.014;
    draw_radial_glow(
        c,
        px,
        py,
        pr * 3.6,
        vec![
            (0.0, rgba(255, 168, 42, 145)),
            (1.0, rgba(255, 120, 24, 0)),
        ],
    );
    c.draw_ellipse_center(px, py, pr * 1.15, pr * 0.88, Some(&Brush::Solid(rgb(228, 112, 28))), None);
    c.draw_ellipse_center(
        px - pr * 0.35,
        py - pr * 0.10,
        pr * 0.16,
        pr * 0.16,
        Some(&Brush::Solid(rgb(255, 238, 130))),
        None,
    );
    c.draw_ellipse_center(
        px + pr * 0.35,
        py - pr * 0.10,
        pr * 0.16,
        pr * 0.16,
        Some(&Brush::Solid(rgb(255, 238, 130))),
        None,
    );

    // Flock of tiny flying bats swooping right across the harvest moon!
    for &(bx, by, bs, rot) in &[
        (0.58, 0.27, 0.022, -12.0),
        (0.63, 0.23, 0.018, -6.0),
        (0.67, 0.30, 0.025, 8.0),
        (0.71, 0.25, 0.016, -14.0),
        (0.53, 0.33, 0.015, -18.0),
        (0.76, 0.21, 0.014, 5.0),
        (0.47, 0.29, 0.013, -8.0),
    ] {
        draw_bat_silhouette(c, bx * w, by * h, bs * u, rot);
    }
}

fn draw_gnarled_tree(c: &mut Canvas, base_x: f32, base_y: f32, scale: f32, dir: f32) {
    let col = rgb(14, 8, 26);
    // Twisted trunk
    let mut trunk = CurvePath::new();
    trunk.move_to(base_x - scale * 0.055, base_y + scale * 0.16);
    trunk.cubic_to(
        base_x - scale * 0.04 * dir,
        base_y - scale * 0.18,
        base_x + scale * 0.05 * dir,
        base_y - scale * 0.36,
        base_x + scale * 0.02 * dir,
        base_y - scale * 0.56,
    );
    trunk.line_to(base_x + scale * 0.055 * dir, base_y - scale * 0.55);
    trunk.cubic_to(
        base_x + scale * 0.09 * dir,
        base_y - scale * 0.35,
        base_x + scale * 0.02 * dir,
        base_y - scale * 0.16,
        base_x + scale * 0.065,
        base_y + scale * 0.16,
    );
    trunk.close();
    c.draw_path(&trunk, Some(&Brush::Solid(col)), None);

    // Crooked reaching branches
    let branches: &[((f32, f32), (f32, f32), (f32, f32), f32)] = &[
        ((0.03, -0.44), (0.18, -0.52), (0.34, -0.62), 0.022),
        ((0.18, -0.52), (0.24, -0.44), (0.36, -0.46), 0.012),
        ((0.02, -0.52), (-0.12, -0.64), (-0.24, -0.74), 0.018),
        ((-0.10, -0.62), (-0.04, -0.76), (-0.08, -0.84), 0.010),
        ((0.04, -0.54), (0.10, -0.72), (0.20, -0.82), 0.015),
        ((0.09, -0.68), (0.02, -0.78), (0.06, -0.88), 0.009),
    ];
    for &((x0, y0), (cx, cy), (x1, y1), lw) in branches {
        let mut p = CurvePath::new();
        p.move_to(base_x + x0 * scale * dir, base_y + y0 * scale);
        p.quad_to(
            base_x + cx * scale * dir,
            base_y + cy * scale,
            base_x + x1 * scale * dir,
            base_y + y1 * scale,
        );
        c.draw_path(&p, None, Some(Pen::round(col, (lw * scale).max(1.2))));
    }
}

fn draw_bat_silhouette(c: &mut Canvas, cx: f32, cy: f32, size: f32, rot_deg: f32) {
    c.save();
    c.translate(cx, cy);
    c.rotate_deg(rot_deg);
    let mut p = CurvePath::new();
    p.move_to(0.0, -size * 0.16);
    // Right wing upper curve
    p.cubic_to(
        size * 0.32,
        -size * 0.56,
        size * 0.78,
        -size * 0.48,
        size * 1.10,
        -size * 0.06,
    );
    // Right scalloped lower wing
    p.quad_to(size * 0.78, size * 0.06, size * 0.58, size * 0.24);
    p.quad_to(size * 0.34, size * 0.04, size * 0.14, size * 0.22);
    // Tail tip
    p.line_to(0.0, size * 0.34);
    // Left scalloped lower wing
    p.line_to(-size * 0.14, size * 0.22);
    p.quad_to(-size * 0.34, size * 0.04, -size * 0.58, size * 0.24);
    p.quad_to(-size * 0.78, size * 0.06, -size * 1.10, -size * 0.06);
    // Left wing upper curve
    p.cubic_to(
        -size * 0.78,
        -size * 0.48,
        -size * 0.32,
        -size * 0.56,
        0.0,
        -size * 0.16,
    );
    p.close();
    c.draw_path(&p, Some(&Brush::Solid(rgb(18, 10, 32))), None);
    c.restore();
}

// ----------------------------------------------------------------------------
// 6. NEW YEAR: Midnight Velvet Navy Sky, Glowing City Skyline & Fireworks!
// ----------------------------------------------------------------------------
fn draw_new_year(c: &mut Canvas, w: f32, h: f32) {
    let u = w.min(h);
    let mut rng = DetRng::new(0x4E45_5759_4541_0006);

    // Deep midnight velvet navy sky
    fill_vertical_gradient(
        c,
        RectF::new(0.0, 0.0, w, h * 0.88),
        vec![
            (0.0, rgb(6, 9, 24)),
            (0.36, rgb(12, 20, 50)),
            (0.68, rgb(24, 34, 76)),
            (1.0, rgb(44, 42, 88)),
        ],
    );

    // Subtle midnight starfield
    draw_starfield(c, &mut rng, w, h, 0.56, 110, 7);

    // Vibrant firework starburst rings across the midnight sky
    let bursts: &[(f32, f32, f32, Color, Color, usize)] = &[
        (0.22, 0.28, 0.145, rgb(255, 214, 78), rgb(255, 248, 186), 24),
        (0.50, 0.22, 0.165, rgb(255, 96, 162), rgb(255, 204, 228), 28),
        (0.77, 0.29, 0.150, rgb(64, 232, 255), rgb(198, 250, 255), 24),
        (0.36, 0.42, 0.105, rgb(192, 132, 252), rgb(242, 220, 255), 20),
        (0.64, 0.40, 0.110, rgb(255, 198, 72), rgb(255, 244, 182), 20),
        (0.88, 0.43, 0.088, rgb(255, 128, 178), rgb(255, 224, 238), 18),
    ];
    for &(fx, fy, fr, primary, core, rays) in bursts {
        draw_firework_burst(c, fx * w, fy * h, fr * u, primary, core, rays);
    }

    // Horizon city glow
    draw_radial_glow(
        c,
        w * 0.50,
        h * 0.85,
        w * 0.55,
        vec![
            (0.0, rgba(255, 194, 96, 70)),
            (0.55, rgba(164, 112, 220, 32)),
            (1.0, rgba(40, 32, 84, 0)),
        ],
    );

    let skyline_y = h * 0.86;

    // Back layer skyline silhouettes
    let mut bx = -w * 0.01;
    while bx < w * 1.02 {
        let bw = rng.range(0.028, 0.064) * w;
        let bh = rng.range(0.07, 0.22) * h;
        c.draw_rect(
            RectF::new(bx, skyline_y - bh, bw + 1.0, bh + 4.0),
            Some(&Brush::Solid(rgb(16, 24, 52))),
            None,
        );
        bx += bw * rng.range(0.78, 0.98);
    }

    // Front layer glowing city skyline with lit windows
    let mut fx = -w * 0.005;
    while fx < w * 1.01 {
        let bw = rng.range(0.032, 0.072) * w;
        let bh = rng.range(0.055, 0.19) * h;
        let top = skyline_y - bh;
        c.draw_rect(
            RectF::new(fx, top, bw + 1.0, bh + 4.0),
            Some(&Brush::Solid(rgb(9, 13, 30))),
            None,
        );
        // Occasional spire on tall towers
        if bh > h * 0.14 && rng.f32() < 0.55 {
            let sx = fx + bw * 0.5;
            c.draw_line(
                sx,
                top,
                sx,
                top - h * 0.042,
                Pen::round(rgb(18, 26, 54), (u * 0.0022).max(1.0)),
            );
            c.draw_ellipse_center(
                sx,
                top - h * 0.043,
                (u * 0.0028).max(1.2),
                (u * 0.0028).max(1.2),
                Some(&Brush::Solid(rgba(255, 96, 128, 220))),
                None,
            );
        }

        // Lit skyscraper windows
        let step_x = (u * 0.009).max(3.0);
        let step_y = (u * 0.011).max(3.5);
        let win_w = (step_x * 0.48).max(1.5);
        let win_h = (step_y * 0.52).max(1.5);
        let mut wy = top + step_y * 0.7;
        while wy + win_h < skyline_y - step_y * 0.5 {
            let mut wx = fx + step_x * 0.5;
            while wx + win_w < fx + bw - step_x * 0.4 {
                if rng.f32() < 0.42 {
                    let col = if rng.f32() < 0.72 {
                        rgba(255, 222, 132, rng.range(140.0, 235.0) as u8)
                    } else {
                        rgba(148, 228, 255, rng.range(120.0, 210.0) as u8)
                    };
                    c.draw_rect(RectF::new(wx, wy, win_w, win_h), Some(&Brush::Solid(col)), None);
                }
                wx += step_x;
            }
            wy += step_y;
        }
        fx += bw * rng.range(0.84, 1.04);
    }

    // Midnight waterfront with shimmering city & firework reflections
    fill_vertical_gradient(
        c,
        RectF::new(0.0, skyline_y, w, h - skyline_y),
        vec![(0.0, rgb(10, 15, 36)), (1.0, rgb(5, 8, 20))],
    );
    for _ in 0..85 {
        let rx = rng.range(0.02, 0.98) * w;
        let ry = rng.range(0.87, 0.99) * h;
        let rw = rng.range(0.008, 0.042) * w;
        let rh = (u * 0.0022).max(1.0);
        let col = match rng.next_u64() % 4 {
            0 => rgba(255, 214, 108, 95),
            1 => rgba(255, 118, 178, 72),
            2 => rgba(88, 232, 255, 72),
            _ => rgba(220, 200, 255, 65),
        };
        c.draw_ellipse_center(rx, ry, rw * 0.5, rh, Some(&Brush::Solid(col)), None);
    }
}

fn draw_firework_burst(
    c: &mut Canvas,
    cx: f32,
    cy: f32,
    radius: f32,
    primary: Color,
    core: Color,
    rays: usize,
) {
    let pr = (primary.red() * 255.0) as u8;
    let pg = (primary.green() * 255.0) as u8;
    let pb = (primary.blue() * 255.0) as u8;

    // Soft ambient bloom behind burst
    draw_radial_glow(
        c,
        cx,
        cy,
        radius * 1.45,
        vec![
            (0.0, rgba(pr, pg, pb, 96)),
            (0.45, rgba(pr, pg, pb, 36)),
            (1.0, rgba(pr, pg, pb, 0)),
        ],
    );

    // Subtle rising rocket trail from below
    let trail_pen = Pen::round(rgba(pr, pg, pb, 55), (radius * 0.015).max(1.0));
    let mut trail = CurvePath::new();
    trail.move_to(cx - radius * 0.14, cy + radius * 1.65);
    trail.quad_to(cx - radius * 0.04, cy + radius * 0.82, cx, cy);
    c.draw_path(&trail, None, Some(trail_pen));

    // Outer starburst rays + glowing tip pearls
    let ray_pen = Pen::round(rgba(pr, pg, pb, 195), (radius * 0.018).max(1.1));
    let inner_pen = Pen::round(core, (radius * 0.012).max(0.9));
    for i in 0..rays {
        let ang = (i as f32 / rays as f32) * 2.0 * PI;
        let len = radius * if i % 2 == 0 { 1.0 } else { 0.80 };
        let ex = cx + ang.cos() * len;
        let ey = cy + ang.sin() * len + len * 0.08;
        let mx = cx + ang.cos() * (len * 0.55);
        let my = cy + ang.sin() * (len * 0.55);

        let mut p = CurvePath::new();
        p.move_to(cx + ang.cos() * radius * 0.12, cy + ang.sin() * radius * 0.12);
        p.quad_to(mx, my, ex, ey);
        c.draw_path(&p, None, Some(ray_pen));

        // Tip sparkle pearl
        let dot_r = (radius * if i % 2 == 0 { 0.028 } else { 0.020 }).max(1.2);
        c.draw_ellipse_center(ex, ey, dot_r, dot_r, Some(&Brush::Solid(core)), None);

        // Secondary inner ring spark
        let ix = cx + (ang + PI / rays as f32).cos() * (radius * 0.46);
        let iy = cy + (ang + PI / rays as f32).sin() * (radius * 0.46);
        let mut inner = CurvePath::new();
        inner.move_to(cx, cy);
        inner.line_to(ix, iy);
        c.draw_path(&inner, None, Some(inner_pen));
        c.draw_ellipse_center(
            ix,
            iy,
            (radius * 0.016).max(1.0),
            (radius * 0.016).max(1.0),
            Some(&Brush::Solid(core)),
            None,
        );
    }

    // Radiant white-gold core
    draw_sparkle_star(c, cx, cy, radius * 0.18, core);
}

// ----------------------------------------------------------------------------
// 7. STARRY NIGHT: Cosmic Indigo Sky, Emerald-Violet Aurora & Shooting Star
// ----------------------------------------------------------------------------
fn draw_starry_night(c: &mut Canvas, w: f32, h: f32) {
    let u = w.min(h);
    let mut rng = DetRng::new(0x5354_4152_5259_0007);

    // Deep cosmic indigo night sky
    fill_vertical_gradient(
        c,
        RectF::new(0.0, 0.0, w, h),
        vec![
            (0.0, rgb(4, 7, 20)),
            (0.35, rgb(9, 18, 44)),
            (0.68, rgb(16, 33, 72)),
            (1.0, rgb(24, 46, 88)),
        ],
    );

    // Diagonal Milky Way cosmic nebula washes
    for &(nx, ny, nr, col) in &[
        (0.24, 0.22, 0.34, rgba(84, 62, 168, 42)),
        (0.46, 0.34, 0.38, rgba(46, 108, 182, 46)),
        (0.68, 0.46, 0.35, rgba(114, 64, 192, 42)),
        (0.84, 0.26, 0.28, rgba(44, 152, 178, 34)),
    ] {
        draw_radial_glow(
            c,
            nx * w,
            ny * h,
            nr * u,
            vec![(0.0, col), (1.0, rgba(16, 28, 64, 0))],
        );
    }

    // Dense cosmic starfield
    draw_starfield(c, &mut rng, w, h, 0.72, 280, 16);

    // Shimmering emerald-to-cyan-to-violet aurora borealis ribbon waves
    draw_aurora_ribbon(
        c,
        w,
        h,
        &[
            (-0.04, 0.36),
            (0.22, 0.22),
            (0.48, 0.33),
            (0.74, 0.18),
            (1.04, 0.29),
        ],
        h * 0.26,
        rgba(46, 245, 168, 138),
        rgba(56, 210, 248, 86),
        rgba(154, 92, 255, 58),
    );
    draw_aurora_ribbon(
        c,
        w,
        h,
        &[
            (-0.04, 0.50),
            (0.28, 0.42),
            (0.56, 0.52),
            (0.84, 0.36),
            (1.04, 0.44),
        ],
        h * 0.20,
        rgba(64, 242, 196, 108),
        rgba(120, 146, 255, 72),
        rgba(176, 86, 255, 36),
    );
    draw_aurora_ribbon(
        c,
        w,
        h,
        &[
            (0.08, 0.24),
            (0.34, 0.14),
            (0.62, 0.24),
            (0.92, 0.12),
        ],
        h * 0.15,
        rgba(116, 255, 212, 82),
        rgba(96, 198, 255, 52),
        rgba(156, 92, 255, 0),
    );

    // Bright shooting star streaking across upper-right sky
    let hx = w * 0.78;
    let hy = h * 0.19;
    let tx = w * 0.58;
    let ty = h * 0.08;
    let mut comet = CurvePath::new();
    let dx = hx - tx;
    let dy = hy - ty;
    let len = dx.hypot(dy).max(1.0);
    let nx = -dy / len;
    let ny = dx / len;
    let half_t = u * 0.0055;
    comet.move_to(tx, ty);
    comet.line_to(hx + nx * half_t, hy + ny * half_t);
    comet.line_to(hx - nx * half_t, hy - ny * half_t);
    comet.close();
    let comet_brush = Brush::Linear {
        x0: tx,
        y0: ty,
        x1: hx,
        y1: hy,
        stops: vec![
            (0.0, rgba(168, 232, 255, 0)),
            (0.55, rgba(188, 240, 255, 130)),
            (1.0, rgba(255, 255, 255, 245)),
        ],
    };
    c.draw_path(&comet, Some(&comet_brush), None);
    draw_radial_glow(
        c,
        hx,
        hy,
        u * 0.032,
        vec![
            (0.0, rgba(255, 255, 255, 230)),
            (0.35, rgba(140, 235, 255, 115)),
            (1.0, rgba(140, 235, 255, 0)),
        ],
    );
    draw_sparkle_star(c, hx, hy, u * 0.017, rgb(255, 255, 255));

    // Serene dark mountain ridge silhouette
    let lake_y = h * 0.82;
    let ridge: &[(f32, f32)] = &[
        (-0.02, 0.82),
        (0.08, 0.71),
        (0.19, 0.77),
        (0.31, 0.67),
        (0.44, 0.78),
        (0.57, 0.74),
        (0.70, 0.68),
        (0.83, 0.76),
        (0.93, 0.69),
        (1.02, 0.82),
    ];
    let mut rpoly = Vec::with_capacity(ridge.len() + 2);
    rpoly.push((-w * 0.02, lake_y + 2.0));
    for &(px, py) in ridge {
        rpoly.push((px * w, py * h));
    }
    rpoly.push((w * 1.02, lake_y + 2.0));
    c.draw_polygon(&rpoly, Some(&Brush::Solid(rgb(7, 13, 30))), None);

    // Tranquil twilight mirror lake reflecting aurora colors
    fill_vertical_gradient(
        c,
        RectF::new(0.0, lake_y, w, h - lake_y),
        vec![
            (0.0, rgb(9, 20, 46)),
            (0.45, rgb(12, 34, 66)),
            (1.0, rgb(7, 16, 36)),
        ],
    );
    // Soft aurora reflections in lake
    for &(rx, rw, col) in &[
        (0.26, 0.24, rgba(54, 228, 178, 52)),
        (0.55, 0.26, rgba(132, 118, 248, 48)),
        (0.78, 0.20, rgba(64, 216, 242, 46)),
    ] {
        draw_radial_glow(
            c,
            rx * w,
            lake_y + (h - lake_y) * 0.48,
            rw * w,
            vec![(0.0, col), (1.0, rgba(12, 24, 52, 0))],
        );
    }
    for _ in 0..38 {
        let rx = rng.range(0.04, 0.96) * w;
        let ry = rng.range(0.84, 0.98) * h;
        let len = rng.range(0.02, 0.08) * w;
        let col = if rng.f32() < 0.5 {
            rgba(92, 242, 202, 58)
        } else {
            rgba(164, 146, 255, 52)
        };
        c.draw_line(rx - len * 0.5, ry, rx + len * 0.5, ry, Pen::round(col, (u * 0.0018).max(1.0)));
    }
}

fn draw_aurora_ribbon(
    c: &mut Canvas,
    w: f32,
    h: f32,
    base_pts: &[(f32, f32)],
    curtain_h: f32,
    bottom_col: Color,
    mid_col: Color,
    top_col: Color,
) {
    if base_pts.len() < 2 {
        return;
    }
    let min_y = base_pts
        .iter()
        .map(|&(_, y)| y * h)
        .fold(f32::INFINITY, f32::min)
        - curtain_h;
    let max_y = base_pts
        .iter()
        .map(|&(_, y)| y * h)
        .fold(0.0f32, f32::max);

    let mut p = CurvePath::new();
    p.move_to(base_pts[0].0 * w, base_pts[0].1 * h);
    for i in 0..base_pts.len() - 1 {
        let (x0, y0) = (base_pts[i].0 * w, base_pts[i].1 * h);
        let (x1, y1) = (base_pts[i + 1].0 * w, base_pts[i + 1].1 * h);
        let mx = (x0 + x1) * 0.5;
        p.cubic_to(mx, y0, mx, y1, x1, y1);
    }
    // Upper translucent edge of aurora curtain
    let last = base_pts[base_pts.len() - 1];
    p.line_to(last.0 * w, last.1 * h - curtain_h);
    for i in (0..base_pts.len() - 1).rev() {
        let (x0, y0) = (base_pts[i + 1].0 * w, base_pts[i + 1].1 * h - curtain_h);
        let (x1, y1) = (base_pts[i].0 * w, base_pts[i].1 * h - curtain_h);
        let mx = (x0 + x1) * 0.5;
        p.cubic_to(mx, y0, mx, y1, x1, y1);
    }
    p.close();

    let brush = Brush::Linear {
        x0: 0.0,
        y0: max_y,
        x1: 0.0,
        y1: min_y,
        stops: vec![
            (0.0, rgba(0, 0, 0, 0)),
            (0.14, bottom_col),
            (0.46, mid_col),
            (0.78, top_col),
            (1.0, rgba(0, 0, 0, 0)),
        ],
    };
    c.draw_path(&p, Some(&brush), None);
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_THEMES: [ActiveTheme; 7] = [
        ActiveTheme::Winter,
        ActiveTheme::Spring,
        ActiveTheme::Summer,
        ActiveTheme::Autumn,
        ActiveTheme::Halloween,
        ActiveTheme::NewYear,
        ActiveTheme::StarryNight,
    ];

    #[test]
    fn generate_all_seven_seasonal_wallpapers_valid_png() {
        let mut distinct_checksums = std::collections::HashSet::new();
        for theme in ALL_THEMES {
            let pm = generate_seasonal_wallpaper(theme, 320, 180)
                .unwrap_or_else(|| panic!("wallpaper generation failed for {:?}", theme));
            assert_eq!(pm.width(), 320);
            assert_eq!(pm.height(), 180);

            // Verify non-empty rendered pixels (opaque background)
            let data = pm.data();
            let non_zero = data.iter().filter(|&&b| b != 0).count();
            assert!(
                non_zero > data.len() / 2,
                "wallpaper for {:?} appears blank",
                theme
            );

            // Encode valid PNG and check PNG magic header
            let png = pm
                .encode_png()
                .unwrap_or_else(|e| panic!("encode_png failed for {:?}: {}", theme, e));
            assert!(png.len() > 512, "PNG too small for {:?}", theme);
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");

            // Ensure each theme produces genuinely distinct artwork
            let mut hash: u64 = 14695981039346656037;
            for &b in &png {
                hash ^= b as u64;
                hash = hash.wrapping_mul(1099511628211);
            }
            distinct_checksums.insert(hash);
        }
        assert_eq!(
            distinct_checksums.len(),
            7,
            "all 7 seasonal themes should generate distinct wallpapers"
        );
    }

    #[test]
    fn generate_wallpaper_rejects_zero_dimensions() {
        assert!(generate_seasonal_wallpaper(ActiveTheme::Winter, 0, 180).is_none());
        assert!(generate_seasonal_wallpaper(ActiveTheme::Spring, 320, 0).is_none());
    }

    #[test]
    fn original_windows_theme_backup_json_roundtrip() {
        let sample_palette = build_accent_palette(0x00, 0x78, 0xD7).to_vec();
        let orig = OriginalWindowsTheme {
            version: 2,
            wallpaper_path: r"C:\Users\Test\Pictures\original_bg.jpg".to_string(),
            dwm: DwmBackup {
                accent_color: Some(0xFF_FF_B8_5B),
                colorization_color: Some(0xC4_5B_B8_FF),
                color_prevalence: Some(0),
            },
            explorer_accent: ExplorerAccentBackup {
                accent_color_menu: Some(0xFF_D7_78_00),
                start_color_menu: None,
                accent_palette: Some(sample_palette),
            },
            personalize: PersonalizeBackup {
                apps_use_light_theme: Some(1),
                system_uses_light_theme: Some(0),
                color_prevalence: Some(0),
            },
        };

        let json = serde_json::to_string_pretty(&orig).expect("serialize backup");
        let parsed: OriginalWindowsTheme =
            serde_json::from_str(&json).expect("deserialize backup");
        assert_eq!(orig, parsed);

        // Backwards compatibility: v1 JSON without `accent_palette` still parses cleanly
        let legacy_json = r#"{
            "version": 1,
            "wallpaper_path": "",
            "dwm": {"accent_color": null, "colorization_color": null, "color_prevalence": null},
            "explorer_accent": {"accent_color_menu": 4278221015, "start_color_menu": null},
            "personalize": {"apps_use_light_theme": 0, "system_uses_light_theme": 0, "color_prevalence": 0}
        }"#;
        let legacy: OriginalWindowsTheme =
            serde_json::from_str(legacy_json).expect("deserialize v1 backup");
        assert_eq!(legacy.explorer_accent.accent_palette, None);

        // Also test file save + load roundtrip in a temporary directory
        let tmp_dir = std::env::temp_dir().join(format!("desktopcat_theme_backup_test_{}", std::process::id()));
        let tmp_file = tmp_dir.join("original_windows_theme.json");
        save_backup_to_path(&tmp_file, &orig).expect("save backup file");
        let loaded = load_backup_from_path(&tmp_file).expect("load backup file");
        assert_eq!(orig, loaded);
        let _ = std::fs::remove_file(&tmp_file);
        let _ = std::fs::remove_dir(&tmp_dir);
    }

    #[test]
    fn build_accent_palette_matches_win11_32byte_layout() {
        let pal = build_accent_palette(0x5B, 0xB8, 0xFF);
        assert_eq!(pal.len(), 32);
        // Slot 3 (bytes 12..16) must equal exact base RGB + 0x00
        assert_eq!(&pal[12..16], &[0x5B, 0xB8, 0xFF, 0x00]);
        // Every 4th byte must be 0x00
        for slot in 0..8 {
            assert_eq!(pal[slot * 4 + 3], 0x00, "slot {} alpha byte must be 0", slot);
        }
        // Slots 0..=7 must monotonically decrease in brightness (slot 0 lightest -> slot 7 darkest)
        let luma = |slot: usize| -> u32 {
            let i = slot * 4;
            pal[i] as u32 + pal[i + 1] as u32 + pal[i + 2] as u32
        };
        for slot in 0..7 {
            assert!(
                luma(slot) > luma(slot + 1),
                "expected slot {} ({}) brighter than slot {} ({})",
                slot,
                luma(slot),
                slot + 1,
                luma(slot + 1)
            );
        }
    }

    #[test]
    fn accent_color_abgr_and_argb_encoding_is_correct() {
        // Winter: #5BB8FF -> ABGR = 0xFFFFB85B, ARGB = 0xC45BB8FF
        let winter = SeasonalAccentSpec::for_theme(ActiveTheme::Winter);
        assert_eq!(winter.accent_abgr(), 0xFF_FF_B8_5B);
        assert_eq!(winter.colorization_argb(), 0xC4_5B_B8_FF);
        assert!(winter.force_dark_apps);

        // Spring: #F48FB1 -> ABGR = 0xFFB18FF4
        let spring = SeasonalAccentSpec::for_theme(ActiveTheme::Spring);
        assert_eq!(spring.accent_abgr(), 0xFF_B1_8F_F4);
        assert!(!spring.force_dark_apps);
    }

    #[test]
    fn embedded_all_seven_seasonal_wallpapers_decode_and_scale() {
        let mut distinct_checksums = std::collections::HashSet::new();
        for theme in ALL_THEMES {
            let img = render_embedded_wallpaper(theme, 320, 180)
                .unwrap_or_else(|| panic!("embedded wallpaper decode failed for {:?}", theme));
            assert_eq!(img.width(), 320);
            assert_eq!(img.height(), 180);

            let rgb = img.to_rgb8();
            let raw = rgb.as_raw();
            let non_zero = raw.iter().filter(|&&b| b != 0).count();
            assert!(
                non_zero > raw.len() / 2,
                "embedded wallpaper for {:?} appears blank",
                theme
            );

            let mut hash: u64 = 14695981039346656037;
            for &b in raw.iter().step_by(17) {
                hash ^= b as u64;
                hash = hash.wrapping_mul(1099511628211);
            }
            distinct_checksums.insert(hash);
        }
        assert_eq!(
            distinct_checksums.len(),
            7,
            "all 7 embedded seasonal wallpapers must be distinct"
        );
        assert!(render_embedded_wallpaper(ActiveTheme::Winter, 0, 180).is_none());
        assert!(render_embedded_wallpaper(ActiveTheme::Spring, 320, 0).is_none());
    }

    #[test]
    fn apply_and_restore_are_safe_noops_in_test_mode() {
        // Must never panic or modify real Windows desktop/registry under cfg!(test)
        backup_original_theme_if_needed();
        apply_seasonal_theme(ActiveTheme::Winter, true, true);
        assert!(!has_applied_any());
        assert!(!restore_original_wallpaper());
        assert!(!restore_original_colors());
        assert!(!restore_original_theme());
        assert!(!restore_applied_theme_if_needed(false));
        assert!(!restore_applied_theme_if_needed(true));
    }
}
