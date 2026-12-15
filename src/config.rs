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
            "model": "",
            "timeout_s": 60,
            "local_model_repo": "unsloth/Qwen3.5-4B-GGUF",
            "local_model_quant": "Q4_K_M",
            "local_model_path": "",
            "local_port": 18432,
            "local_gpu_layers": 99,
            "local_ctx_size": 2048,
            "local_idle_unload_min": 10,
            "ollama_url": "http://127.0.0.1:11434",
            "ollama_model": "qwen3.5:4b"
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
            "desktop_wallpaper": true,
            "windows_colors": true,
            "effects": true
        },
        "furniture": {
            "bed_visible": true,
            "always_on_top": false
        },
        "autostart": true,
        "context": { "enabled": true },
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
        "privacy": {
            "consent_given": false,
            "auto_vision": false,
            "save_chats": true,
            "remember": true,
            "use_history": true,
            "intro_shown": false
        },
        "daily": {
            "briefing": true,
            "bedtime": "23:00",
            "curious": true,
            "interaction_frequency": "calm",
            "interaction_pause_until": 0,
            "gemini_date": "",
            "gemini_calls": 0,
            "gemini_blocked": "",
            "batch_date": "",
            "question_cache": []
        },
        "fun": {
            "weather_outfits": true,
            "pc_fever": true,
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
        ai.remove("gemini_api_key");
        ai.remove("gemini_model");
        if let Some(prov) = ai.get("provider").and_then(|v| v.as_str()) {
            if !matches!(prov, "local_qwen" | "ollama" | "gemini") {
                ai.remove("provider");
            }
        }
        let openai_keys: Vec<String> = ai
            .keys()
            .filter(|k| k.starts_with("openai_"))
            .cloned()
            .collect();
        for k in openai_keys {
            ai.remove(&k);
        }
    }
}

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
        let payload = {
            let guard = self.inner.lock().unwrap();
            serde_json::to_string_pretty(&*guard).unwrap_or_else(|_| "{}".to_string())
        };
        if std::fs::write(&tmp, payload).is_ok() {
            let _ = std::fs::rename(&tmp, &self.path);
        }
    }

    pub fn get_value(&self, dotted: &str) -> Option<Value> {
        let guard = self.inner.lock().unwrap();
        let mut node: &Value = &guard;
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
        let mut node: &mut Value = &mut guard;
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
        assert!(cfg.get_bool("season_world.desktop_wallpaper", false));
        assert!(cfg.get_bool("season_world.windows_colors", false));
        assert!(!cfg.get_bool("privacy.consent_given", true));

        cfg.set_str("pet.user_name", "Florian");
        cfg.set_f64("pet.scale", 1.25);
        cfg.set_bool("season_world.particles", false);
        cfg.save();

        let cfg2 = Config::load(&path);
        assert_eq!(cfg2.get_str("pet.user_name", ""), "Florian");
        assert!((cfg2.get_f64("pet.scale", 1.0) - 1.25).abs() < 1e-6);
        assert!(!cfg2.get_bool("season_world.particles", true));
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
}
