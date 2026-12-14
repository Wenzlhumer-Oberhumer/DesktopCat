use std::path::PathBuf;
use std::process::Command;

use crate::accessories::ACCESSORY_NAMES;
use crate::config::Config;

const VALID_CHARACTERS: &[&str] = &[
    "cat_mochi",
    "cat_luna",
    "dog_shiba",
    "dog_balu",
    "fantasy_drago",
    "fantasy_byte",
    "fantasy_spooky",
    "fantasy_axolotl",
    "animal_penguin",
    "animal_bunny",
    "animal_fox",
    "animal_panda",
    "animal_hamster",
    "animal_raccoon",
    "animal_frog",
    "animal_arctic_fox",
    "animal_cocoa_bunny",
];

pub fn migrate_config(cfg: &Config) {
    let ch = cfg.get_str("pet.character", "cat_mochi");
    if !VALID_CHARACTERS.contains(&ch.as_str()) {
        cfg.set_str("pet.character", "cat_mochi");
    }
    let worn = cfg.get_str("fun.worn", "");
    if !worn.is_empty()
        && !ACCESSORY_NAMES.contains(&worn.as_str())
        && !matches!(worn.as_str(), "gold_sparkle" | "cozy_set")
    {
        cfg.set_str("fun.worn", "");
    }
    let freq = cfg.get_str("daily.interaction_frequency", "calm");
    if !matches!(freq.as_str(), "calm" | "normal" | "often") {
        cfg.set_str("daily.interaction_frequency", "calm");
    }
    cfg.save();
}

#[cfg(target_os = "windows")]
fn restore_windows_wallpaper(path_str: &str) -> bool {
    use std::path::Path;
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER,
    };

    let mut target = path_str.to_string();
    if target.is_empty() || !Path::new(&target).is_file() {
        let appdata = std::env::var("APPDATA").unwrap_or_default();
        let transcoded = PathBuf::from(&appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Themes")
            .join("TranscodedWallpaper");
        if transcoded.is_file() {
            target = transcoded.to_string_lossy().to_string();
        } else {
            let sysroot = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
            let img0 = PathBuf::from(sysroot).join("Web").join("Wallpaper").join("Windows").join("img0.jpg");
            if img0.is_file() {
                target = img0.to_string_lossy().to_string();
            }
        }
    }
    if target.is_empty() || !Path::new(&target).is_file() {
        return false;
    }
    let wide: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(wide.as_ptr() as *mut _),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
        .is_ok()
    }
}

pub fn migrate_lively(cfg: &Config) {
    if !cfg.get_bool("lively.active", false) {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        let monitor = cfg.get_i64("lively.monitor", 1);
        let prev_lively = cfg.get_str("lively.prev_lively", "");
        let local_app = std::env::var("LOCALAPPDATA").unwrap_or_default();
        let candidates = [
            PathBuf::from(r"C:\Program Files\Lively Wallpaper\Lively.exe"),
            PathBuf::from(&local_app).join("Programs").join("Lively Wallpaper").join("Lively.exe"),
        ];
        if let Some(exe) = candidates.into_iter().find(|p| p.is_file()) {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            if !prev_lively.is_empty() && PathBuf::from(&prev_lively).is_dir() {
                let _ = Command::new(&exe)
                    .args(["setwp", "--file", &prev_lively, "--monitor", &monitor.to_string()])
                    .creation_flags(CREATE_NO_WINDOW)
                    .status();
            } else {
                let _ = Command::new(&exe)
                    .args(["closewp", "--monitor", &monitor.to_string()])
                    .creation_flags(CREATE_NO_WINDOW)
                    .status();
            }
        }
        let prev_wp = cfg.get_str("lively.prev_wallpaper", "");
        if cfg.get_bool("lively.restore_pending", false) || prev_lively.is_empty() {
            let _ = restore_windows_wallpaper(&prev_wp);
        }
    }
    cfg.set_bool("lively.active", false);
    cfg.set_str("lively.prev_wallpaper", "");
    cfg.set_str("lively.prev_lively", "");
    cfg.set_bool("lively.restore_pending", false);
    cfg.set_bool("pet.is_at_home", false);
    cfg.set_bool("pet.room_mode", false);
    cfg.save();
}

pub fn run_migrations(cfg: &Config) {
    migrate_config(cfg);
    migrate_lively(cfg);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrate_config_sanitizes_invalid_values() {
        let dir = std::env::temp_dir().join(format!("dc_mig_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = Config::load(dir.join("config.json"));
        cfg.set_str("pet.character", "unknown_pet");
        cfg.set_str("fun.worn", "invalid_hat");
        cfg.set_str("daily.interaction_frequency", "extreme");

        migrate_config(&cfg);
        assert_eq!(cfg.get_str("pet.character", ""), "cat_mochi");
        assert_eq!(cfg.get_str("fun.worn", ""), "");
        assert_eq!(cfg.get_str("daily.interaction_frequency", ""), "calm");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
