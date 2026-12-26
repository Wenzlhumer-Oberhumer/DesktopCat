use std::path::PathBuf;

pub fn data_dir() -> PathBuf {
    if let Ok(override_dir) = std::env::var("DESKTOPCAT_DATA_DIR") {
        let p = PathBuf::from(override_dir);
        let _ = std::fs::create_dir_all(&p);
        return p;
    }
    #[cfg(target_os = "windows")]
    let dir = {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("Mochi")
    };
    #[cfg(target_os = "macos")]
    let dir = {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        home.join("Library").join("Application Support").join("DesktopCat")
    };
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let dir = {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("desktop-cat")
    };
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn models_dir() -> PathBuf {
    let dir = data_dir().join("models");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn runtime_dir() -> PathBuf {
    let dir = data_dir().join("runtime").join("llama-server");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn app_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            return parent.to_path_buf();
        }
    }
    PathBuf::from(".")
}

pub fn pictures_dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(data_dir);
    let pic = home.join("Pictures").join("Desktop Cat");
    let _ = std::fs::create_dir_all(&pic);
    pic
}

pub fn is_test_mode() -> bool {
    std::env::var("DESKTOPCAT_TEST").is_ok()
        || std::env::var("DESKTOPCAT_SMOKE_TEST").is_ok()
        || cfg!(test)
}

#[cfg(target_os = "windows")]
pub fn set_autostart(on: bool) {
    if is_test_mode() {
        return;
    }
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_SET_VALUE, REG_SZ,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let subkey = to_wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let mut hkey = HKEY::default();
    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return;
        }
        let legacy = to_wide("Mochi");
        let _ = RegDeleteValueW(hkey, PCWSTR(legacy.as_ptr()));
        let name = to_wide("Desktop Cat");
        if on {
            if let Ok(exe) = std::env::current_exe() {
                let val = format!("\"{}\"", exe.display());
                let wide_val = to_wide(&val);
                let byte_slice = std::slice::from_raw_parts(
                    wide_val.as_ptr() as *const u8,
                    wide_val.len() * 2,
                );
                let _ = RegSetValueExW(hkey, PCWSTR(name.as_ptr()), 0, REG_SZ, Some(byte_slice));
            }
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(name.as_ptr()));
        }
        let _ = RegCloseKey(hkey);
    }
}

#[cfg(target_os = "macos")]
pub fn set_autostart(on: bool) {
    if is_test_mode() {
        return;
    }
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else { return };
    let agents = home.join("Library").join("LaunchAgents");
    let plist = agents.join("de.nairolf.desktopcat.plist");
    if !on {
        let _ = std::fs::remove_file(&plist);
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let _ = std::fs::create_dir_all(&agents);
    let body = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>de.nairolf.desktopcat</string>
  <key>ProgramArguments</key><array><string>{}</string></array>
  <key>RunAtLoad</key><true/>
</dict></plist>
"#,
        exe.display()
    );
    let _ = std::fs::write(&plist, body);
}

#[cfg(target_os = "linux")]
pub fn set_autostart(on: bool) {
    if is_test_mode() {
        return;
    }
    let cfg_home = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    let Some(cfg_home) = cfg_home else { return };
    let dir = cfg_home.join("autostart");
    let desktop = dir.join("desktopcat.desktop");
    if !on {
        let _ = std::fs::remove_file(&desktop);
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let body = format!(
        "[Desktop Entry]\nType=Application\nName=Desktop Cat\nExec=\"{}\"\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
        exe.display()
    );
    let _ = std::fs::write(&desktop, body);
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
pub fn set_autostart(_on: bool) {}
