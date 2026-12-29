use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::paths::{app_dir, data_dir};

pub fn defaults() -> Value {
    json!({
        "language": "de",
        "pet": {
            "name": "Kylie",
            "character": "cat_mochi",
            "room_mode": false,
            "is_at_home": false,
            "user_name": "Boss",
            "speed": 90,
            "scale": 1.0,
            "wander": true,
            "wander_min_s": 15,
            "wander_max_s": 32,
            "chatter": true,
            "bubble_seconds": 4.0,
            "opacity": 1.0,
            "always_on_top": true,
            "sound_enabled": true
        },
        "animations": {
            "idle": "", "walk_right": "", "walk_left": "", "dragged": "", "falling": "",
            "working": "", "success": "", "sleep": "", "sad": ""
        },
        "ai": {
            "enabled": true,
            "provider": "local_qwen",
            "model": "auto",
            "timeout_s": 60,
            "local_model_repo": "unsloth/Qwen3.5-4B-GGUF",
            "local_model_quant": "Q4_K_M",
            "local_model_path": "",
            "local_port": 18432,
            "local_gpu_layers": 99,
            "local_ctx_size": 2048
        },
        "season_world": {
            "mode": "cat_and_world",
            "theme": "auto",
            "intensity": "normal",
            "particles": true,
            "window_lights": true,
            "snow_pileup": true,
            "patrol_events": true,
            "interactive_props": true,
            "desktop_wallpaper": false,
            "windows_colors": false,
            "effects": true,
            "live_weather_fx": true,
            "day_night_lights": false,
            "mouse_wind": true,
            "paw_prints": true,
            "monitors": "all",
            "app_blacklist": "",
            "custom_wallpapers": {}
        },
        "furniture": {
            "bed_visible": true,
            "always_on_top": false
        },
        "autostart": false,
        "learning": {
            "chat": false, "play": false, "apps": false, "screen": false, "routine": false
        },
        "voice": { "tts": true },
        "first_run_done": false,
        "rename_intro_done": false,
        "battery_warn": true,
        "night_mode": true,
        "treats": 0,
        "update": {
            "auto": true,
            "last_check": 0.0
        },
        "daily": {
            "briefing": true,
            "bedtime": "23:00",
            "curious": true,
            "interaction_frequency": "calm",
            "interaction_pause_until": 0,
            "batch_date": "",
            "question_cache": []
        },
        "fun": {
            "weather_outfits": true,
            "pc_fever": true,
            "music_react": true,
            "worn": ""
        },
        "care": {
            "hunger": 100,
            "happiness": 100,
            "last_updated": 0.0,
            "last_fed": 0.0,
            "last_seen": 0.0,
            "last_hint": ""
        },
        "profile": {
            "name": "",
            "pronouns": "",
            "uses": [],
            "interests": "",
            "tone": "",
            "city": ""
        },
        "onboarding_done": false,
        "onboarding_skips": 0
    })
}

fn clean_migrated_ai(data: &mut Value) {
    if let Some(ai) = data.get_mut("ai").and_then(|v| v.as_object_mut()) {
        ai.insert("provider".into(), json!("local_qwen"));
        ai.retain(|key, _| !["gemini_", "ollama_", "openai_"].iter().any(|p| key.starts_with(p)));
    }
    if let Some(daily) = data.get_mut("daily").and_then(Value::as_object_mut) {
        daily.retain(|key, _| !key.starts_with("gemini_"));
    }
    // 6.x had one blanket consent. Chat memory maps onto its own source; apps, screen and
    // routine were never asked for individually, so they stay off until the user opts in.
    if let Some(obj) = data.as_object_mut() {
        if let Some(old) = obj.remove("privacy") {
            // 6.x also had separate opt-outs for storing chats and re-using history: honour them.
            let chat = old["consent_given"].as_bool() == Some(true)
                && ["remember", "save_chats", "use_history"].iter().all(|k| old[*k].as_bool() != Some(false));
            if chat {
                obj.entry("learning").or_insert_with(|| json!({}))["chat"] = json!(true);
            }
            delete_cloud_credentials();
        }
        obj.remove("context");
    }
}

/// 6.x stored a Gemini key / Google token in the Credential Manager. Cloud AI is gone: remove them.
#[cfg(target_os = "windows")]
fn delete_cloud_credentials() {
    use windows::core::HSTRING;
    use windows::Win32::Security::Credentials::{CredDeleteW, CRED_TYPE_GENERIC};
    for target in ["Mochi/GeminiApiKey", "DesktopCat/GoogleOAuth"] {
        unsafe {
            let _ = CredDeleteW(&HSTRING::from(target), CRED_TYPE_GENERIC, 0);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn delete_cloud_credentials() {}

pub fn merge_values(base: &Value, over: &Value) -> Value {
    match (base, over) {
        (Value::Object(b), Value::Object(o)) => {
            let mut out: Map<String, Value> = b.clone();
            for (k, v) in o {
                if let Some(bv) = out.get(k) {
                    if bv.is_object() && v.is_object() {
                        out.insert(k.clone(), merge_values(bv, v));
                        continue;
                    }
                }
                out.insert(k.clone(), v.clone());
            }
            Value::Object(out)
        }
        _ => over.clone(),
    }
}

#[derive(Clone)]
pub struct Config {
    pub path: PathBuf,
    inner: Arc<Mutex<Value>>,
}

// Keep the old 6.x/7.0 main keys intact. UI, accessibility, consent, AI and
// desktop-wide controls are shared. A sandbox never falls back to main progress.
fn sandbox_field(root: &Value, key: &str) -> bool {
    let local = match key {
        "game.mode" | "game.hide_until" | "game.house_rev" | "game.pet_rev" => false,
        "pet.name" | "pet.character" | "pets.companions" | "fun.worn" | "room.items" => true,
        _ => key.starts_with("game.") || key.starts_with("care."),
    };
    local && root.pointer("/game/mode").and_then(Value::as_str) == Some("sandbox")
}

fn seed_sandbox(root: &mut Value) {
    if root.get("sandbox").is_some_and(Value::is_object) {
        return;
    }
    root["sandbox"] = json!({
        "game": { "difficulty": "cozy" },
        "pet": {
            "name": root.pointer("/pet/name").and_then(Value::as_str).unwrap_or("Kylie"),
            "character": root.pointer("/pet/character").and_then(Value::as_str).unwrap_or("cat_mochi")
        }
    });
}

impl Config {
    pub fn load_default() -> Self {
        Self::load(data_dir().join("config.json"))
    }

    pub fn load<P: AsRef<Path>>(path: P) -> Self {
        let path = path.as_ref().to_path_buf();
        let cfg = Self {
            path,
            inner: Arc::new(Mutex::new(defaults())),
        };
        cfg.reload();
        cfg
    }

    pub fn reload(&self) {
        let mut save_needed = false;
        let def = defaults();
        match std::fs::read_to_string(&self.path) {
            Ok(raw) => {
                if let Ok(loaded) = serde_json::from_str::<Value>(&raw) {
                    if loaded.is_object() {
                        let mut guard = self.inner.lock().unwrap();
                        let mut merged = merge_values(&def, &loaded);
                        let before = merged.clone();
                        clean_migrated_ai(&mut merged);
                        save_needed |= merged != before;
                        if merged
                            .get("pet")
                            .and_then(|p| p.get("name"))
                            .and_then(|n| n.as_str())
                            == Some("Mochi")
                        {
                            if let Some(pet) = merged.get_mut("pet").and_then(|v| v.as_object_mut()) {
                                pet.insert("name".to_string(), Value::String("Kylie".to_string()));
                                save_needed = true;
                            }
                        }
                        if merged.pointer("/game/mode").and_then(Value::as_str) == Some("sandbox") {
                            seed_sandbox(&mut merged);
                        }
                        *guard = merged;
                    }
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                let old_cand = app_dir().join("config.json");
                if old_cand != self.path && old_cand.exists() {
                    if let Ok(raw) = std::fs::read_to_string(&old_cand) {
                        if let Ok(mut old_loaded) = serde_json::from_str::<Value>(&raw) {
                            if old_loaded.is_object() {
                                clean_migrated_ai(&mut old_loaded);
                                let mut merged = merge_values(&def, &old_loaded);
                                if merged
                                    .get("pet")
                                    .and_then(|p| p.get("name"))
                                    .and_then(|n| n.as_str())
                                    == Some("Mochi")
                                {
                                    if let Some(pet) =
                                        merged.get_mut("pet").and_then(|v| v.as_object_mut())
                                    {
                                        pet.insert(
                                            "name".to_string(),
                                            Value::String("Kylie".to_string()),
                                        );
                                    }
                                }
                                *self.inner.lock().unwrap() = merged;
                            }
                        }
                    }
                }
                self.save();
                return;
            }
            Err(_) => {}
        }
        if save_needed {
            self.save();
        }
    }

    pub fn save(&self) {
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = self.path.with_extension("json.tmp");
        // The dialog and the desktop share the same temporary file.
        let guard = self.inner.lock().unwrap();
        let Ok(payload) = serde_json::to_string_pretty(&*guard) else { return };
        if std::fs::write(&tmp, &payload).is_ok() {
            for attempt in 0..5 {
                if std::fs::rename(&tmp, &self.path).is_ok() {
                    return;
                }
                if attempt < 4 {
                    std::thread::sleep(std::time::Duration::from_millis(15));
                }
            }
            // Fallback when Windows/AV holds the target briefly open across rename.
            let _ = std::fs::write(&self.path, &payload);
            let _ = std::fs::remove_file(&tmp);
        }
    }

    pub fn get_value(&self, dotted: &str) -> Option<Value> {
        let guard = self.inner.lock().unwrap();
        let mut node: &Value = if sandbox_field(&guard, dotted) { guard.get("sandbox")? } else { &guard };
        for part in dotted.split('.') {
            node = node.as_object()?.get(part)?;
        }
        Some(node.clone())
    }

    pub fn get_str(&self, dotted: &str, default: &str) -> String {
        self.get_value(dotted)
            .and_then(|v| v.as_str().map(|s| s.to_string()))
            .unwrap_or_else(|| default.to_string())
    }

    pub fn get_bool(&self, dotted: &str, default: bool) -> bool {
        self.get_value(dotted)
            .and_then(|v| v.as_bool())
            .unwrap_or(default)
    }

    pub fn get_i64(&self, dotted: &str, default: i64) -> i64 {
        self.get_value(dotted)
            .and_then(|v| {
                v.as_i64()
                    .or_else(|| v.as_f64().map(|f| f as i64))
            })
            .unwrap_or(default)
    }

    pub fn get_f64(&self, dotted: &str, default: f64) -> f64 {
        self.get_value(dotted)
            .and_then(|v| v.as_f64().or_else(|| v.as_i64().map(|i| i as f64)))
            .unwrap_or(default)
    }

    pub fn set_value(&self, dotted: &str, value: Value) {
        let parts: Vec<&str> = dotted.split('.').collect();
        if parts.is_empty() {
            return;
        }
        let mut guard = self.inner.lock().unwrap();
        if dotted == "game.mode" && value.as_str() == Some("sandbox") {
            seed_sandbox(&mut guard);
        }
        let mut node: &mut Value = if sandbox_field(&guard, dotted) { &mut guard["sandbox"] } else { &mut guard };
        for part in &parts[..parts.len() - 1] {
            if !node.is_object() {
                *node = Value::Object(Map::new());
            }
            let obj = node.as_object_mut().unwrap();
            if !obj.contains_key(*part) || !obj.get(*part).unwrap().is_object() {
                obj.insert((*part).to_string(), Value::Object(Map::new()));
            }
            node = obj.get_mut(*part).unwrap();
        }
        if !node.is_object() {
            *node = Value::Object(Map::new());
        }
        node.as_object_mut()
            .unwrap()
            .insert(parts[parts.len() - 1].to_string(), value);
    }

    pub fn set_str(&self, dotted: &str, val: &str) {
        self.set_value(dotted, Value::String(val.to_string()));
    }

    pub fn set_bool(&self, dotted: &str, val: bool) {
        self.set_value(dotted, Value::Bool(val));
    }

    pub fn set_i64(&self, dotted: &str, val: i64) {
        self.set_value(dotted, Value::Number(val.into()));
    }

    pub fn set_f64(&self, dotted: &str, val: f64) {
        if let Some(num) = serde_json::Number::from_f64(val) {
            self.set_value(dotted, Value::Number(num));
        }
    }

    pub fn snapshot(&self) -> Value {
        self.inner.lock().unwrap().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sandbox_preserves_main_progress_and_shared_consent_across_restart() {
        let path = std::env::temp_dir().join(format!("dc_modes_{}_{}.json", std::process::id(), rand::random::<u64>()));
        let cfg = Config::load(&path);
        cfg.set_str("pet.name", "Kylie");
        cfg.set_str("game.difficulty", "demanding");
        cfg.set_str("room.items", "lamp:12:34");
        cfg.set_i64("care.hunger", 72);
        cfg.set_str("game.mode", "sandbox");
        assert_eq!(cfg.get_str("game.difficulty", ""), "cozy");
        assert_eq!(cfg.get_str("room.items", ""), "");
        assert_eq!(cfg.get_i64("care.hunger", 100), 100);
        cfg.set_i64("care.hunger", 48);
        cfg.set_str("pet.name", "Luna");
        cfg.set_str("fun.worn", "crown");
        cfg.set_bool("learning.chat", false);
        cfg.save();
        let reopened = Config::load(&path);
        assert_eq!(reopened.get_i64("care.hunger", 0), 48);
        reopened.set_str("game.mode", "desktop");
        assert!(!reopened.get_bool("learning.chat", true));
        assert_eq!(reopened.get_str("room.items", ""), "lamp:12:34");
        assert_eq!(reopened.get_str("game.difficulty", ""), "demanding");
        assert_eq!(reopened.get_str("pet.name", ""), "Kylie");
        assert_eq!(reopened.get_str("fun.worn", ""), "");
        assert_eq!(reopened.get_i64("care.hunger", 0), 72);
        reopened.set_str("game.mode", "sandbox");
        assert_eq!(reopened.get_str("pet.name", ""), "Luna");
        assert_eq!(reopened.get_str("fun.worn", ""), "crown");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn config_loads_defaults_and_persists_roundtrip() {
        let dir = std::env::temp_dir().join(format!("dc_cfg_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");

        let cfg = Config::load(&path);
        assert_eq!(cfg.get_str("pet.name", ""), "Kylie");
        assert_eq!(cfg.get_str("ai.provider", ""), "local_qwen");
        assert_eq!(cfg.get_str("season_world.mode", ""), "cat_and_world");
        assert!(cfg.get_bool("season_world.particles", false));
        assert!(!cfg.get_bool("season_world.desktop_wallpaper", true));
        assert!(!cfg.get_bool("season_world.windows_colors", true));
        for key in ["learning.chat", "learning.play", "learning.apps", "learning.screen", "learning.routine"] {
            assert!(!cfg.get_bool(key, true));
        }

        cfg.set_str("pet.user_name", "Florian");
        cfg.set_f64("pet.scale", 1.25);
        cfg.set_bool("season_world.particles", false);
        cfg.save();

        let cfg2 = Config::load(&path);
        assert_eq!(cfg2.get_str("pet.user_name", ""), "Florian");
        assert!((cfg2.get_f64("pet.scale", 1.0) - 1.25).abs() < 1e-6);
        assert!(!cfg2.get_bool("season_world.particles", true));

        // 6.x chat-memory consent carries over to the chat source only.
        std::fs::write(&path, r#"{"privacy":{"consent_given":true,"remember":true},"context":{"enabled":true}}"#).unwrap();
        let old = Config::load(&path);
        assert!(old.get_bool("learning.chat", false));
        assert!(!old.get_bool("learning.apps", true) && !old.get_bool("learning.screen", true));
        assert!(old.get_value("privacy").is_none());
        // …but not when 6.x chat saving was switched off.
        std::fs::write(&path, r#"{"privacy":{"consent_given":true,"remember":true,"save_chats":false}}"#).unwrap();
        assert!(!Config::load(&path).get_bool("learning.chat", false));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn config_renames_legacy_mochi_to_kylie() {
        let dir = std::env::temp_dir().join(format!("dc_cfg_ren_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(&path, r#"{"pet":{"name":"Mochi"}}"#).unwrap();

        let cfg = Config::load(&path);
        assert_eq!(cfg.get_str("pet.name", ""), "Kylie");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn update_preserves_no_snow_and_all_user_settings() {
        let dir = std::env::temp_dir().join(format!("dc_cfg_keep_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        let legacy = json!({
            "pet": { "name": "Mimi", "character": "cat_luna", "scale": 1.4 },
            "season_world": {
                "mode": "cat_only",
                "particles": false,
                "snow_pileup": false,
                "window_lights": false,
                "desktop_wallpaper": false,
                "windows_colors": false,
                "effects": false,
                "snow": { "density": 0.0, "growth": 0.0, "melt": 40.0 }
            }
        });
        std::fs::write(&path, serde_json::to_string_pretty(&legacy).unwrap()).unwrap();

        let cfg = Config::load(&path);
        crate::migrate_legacy::migrate_config(&cfg);
        let reloaded = Config::load(&path);
        let sw = crate::season_world::SeasonWorldConfig::from_config_value(&reloaded.snapshot());

        assert_eq!(reloaded.get_str("pet.name", ""), "Mimi");
        assert_eq!(reloaded.get_str("pet.character", ""), "cat_luna");
        assert_eq!(sw.mode, "cat_only");
        assert!(!sw.particles);
        assert!(!sw.window_ledges);
        assert!(!sw.string_lights);
        assert!(!sw.desktop_wallpaper);
        assert!(!sw.windows_colors);
        assert!(!sw.effects);
        assert_eq!(sw.snow.density, 0.0);
        assert_eq!(sw.snow.growth, 0.0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
