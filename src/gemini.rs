use chrono::Local;
use serde_json::{json, Value};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use crate::auth::get_auth_manager;
use crate::config::Config;
use crate::i18n::tr_fmt;

pub const KEY_URL: &str = "https://aistudio.google.com/app/apikey";
pub const MODELS: &[&str] = &["gemini-flash-lite-latest"];
pub const DAILY_LIMIT: i64 = 5;
const API_BASE: &str = "https://generativelanguage.googleapis.com/v1beta/models";

#[derive(Debug, Clone)]
pub struct LlmError(pub String);

impl std::fmt::Display for LlmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for LlmError {}

static BUDGET_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn budget_lock() -> &'static Mutex<()> {
    BUDGET_LOCK.get_or_init(|| Mutex::new(()))
}

pub fn get_key() -> String {
    get_auth_manager().get_api_key()
}

pub fn has_key() -> bool {
    get_auth_manager().has_auth()
}

pub fn save_key(key: &str) {
    get_auth_manager().save_api_key(key);
}

pub fn clear_key() {
    get_auth_manager().clear_api_key();
}

fn today_iso() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn budget_left(cfg: Option<&Config>) -> i64 {
    let Some(c) = cfg else {
        return DAILY_LIMIT;
    };
    let today = today_iso();
    if c.get_str("daily.gemini_blocked", "") == today {
        return 0;
    }
    let used = if c.get_str("daily.gemini_date", "") == today {
        c.get_i64("daily.gemini_calls", 0).max(0)
    } else {
        0
    };
    (DAILY_LIMIT - used).max(0)
}

fn spend(cfg: Option<&Config>) -> Result<(), LlmError> {
    let Some(c) = cfg else {
        return Ok(());
    };
    let _g = budget_lock().lock().unwrap();
    if budget_left(Some(c)) <= 0 {
        return Err(LlmError(crate::i18n::tr("gemini.daily_limit")));
    }
    let today = today_iso();
    let used = if c.get_str("daily.gemini_date", "") == today {
        c.get_i64("daily.gemini_calls", 0).max(0)
    } else {
        0
    };
    c.set_str("daily.gemini_date", &today);
    c.set_i64("daily.gemini_calls", used + 1);
    c.save();
    Ok(())
}

pub fn block_today(cfg: Option<&Config>) {
    if let Some(c) = cfg {
        c.set_str("daily.gemini_blocked", &today_iso());
        c.save();
    }
}

fn is_key_invalid(status: u16, body: &str) -> bool {
    status == 401 || body.contains("API_KEY_INVALID") || body.contains("API key not valid")
}

fn map_http_error(status: u16, body: &str) -> String {
    if is_key_invalid(status, body) {
        return crate::i18n::tr("gemini.invalid_key");
    }
    let parsed = serde_json::from_str::<Value>(body).ok();
    let err_obj = parsed.as_ref().and_then(|v| v.get("error"));
    let err_status = err_obj
        .and_then(|e| e.get("status"))
        .and_then(|s| s.as_str())
        .unwrap_or("");
    let err_msg = err_obj
        .and_then(|e| e.get("message"))
        .and_then(|s| s.as_str())
        .unwrap_or("");

    if status == 429 || err_status == "RESOURCE_EXHAUSTED" {
        return crate::i18n::tr("gemini.quota_exceeded");
    }
    if status == 500 || status == 503 {
        return crate::i18n::tr("gemini.overloaded");
    }
    let msg: String = if err_msg.is_empty() {
        format!("HTTP {status}")
    } else {
        err_msg.chars().take(160).collect()
    };
    tr_fmt("gemini.error", &[("code", &status.to_string()), ("msg", &msg)])
}

pub fn validate_key(key: &str) -> Result<(), LlmError> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(6))
        .timeout(Duration::from_secs(10))
        .build();
    let url = format!("{API_BASE}?pageSize=1");
    match agent
        .get(&url)
        .set("x-goog-api-key", key.trim())
        .call()
    {
        Ok(_) => Ok(()),
        Err(ureq::Error::Status(code, resp)) => {
            let body = resp.into_string().unwrap_or_default();
            Err(LlmError(map_http_error(code, &body)))
        }
        Err(_) => Err(LlmError(crate::i18n::tr("gemini.no_internet"))),
    }
}

pub fn ask(
    prompt: &str,
    cfg: Option<&Config>,
    timeout_s: f64,
    key_override: Option<&str>,
) -> Result<String, LlmError> {
    let k = key_override
        .map(|s| s.trim().to_string())
        .unwrap_or_else(get_key);
    if k.is_empty() {
        return Err(LlmError(crate::i18n::tr("gemini.enter_key_first")));
    }

    spend(cfg)?;

    let payload = json!({
        "contents": [{"role": "user", "parts": [{"text": prompt}]}],
        "generationConfig": {"thinkingConfig": {"thinkingLevel": "minimal"}}
    });
    let url = format!("{API_BASE}/{}:generateContent", MODELS[0]);
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(6))
        .timeout(Duration::from_secs_f64(timeout_s.max(5.0)))
        .build();

    let resp_json: Value = match agent
        .post(&url)
        .set("x-goog-api-key", &k)
        .send_json(payload)
    {
        Ok(r) => r
            .into_json()
            .map_err(|e| LlmError(format!("JSON error: {e}")))?,
        Err(ureq::Error::Status(code, resp)) => {
            let body = resp.into_string().unwrap_or_default();
            if !is_key_invalid(code, &body) && (code == 403 || code == 429) {
                block_today(cfg);
            }
            return Err(LlmError(map_http_error(code, &body)));
        }
        Err(ureq::Error::Transport(t)) => {
            let msg = t.to_string().to_lowercase();
            if msg.contains("timed out") || msg.contains("timeout") {
                return Err(LlmError(crate::i18n::tr("gemini.timeout")));
            }
            return Err(LlmError(crate::i18n::tr("gemini.no_internet")));
        }
    };

    let cands = resp_json
        .get("candidates")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if cands.is_empty() {
        let reason = resp_json
            .get("promptFeedback")
            .and_then(|p| p.get("blockReason"))
            .and_then(|r| r.as_str());
        let mut msg = crate::i18n::tr("gemini.blocked");
        if let Some(r) = reason {
            msg.push_str(&format!(" ({r})"));
        }
        return Err(LlmError(msg));
    }

    let parts = cands[0]
        .get("content")
        .and_then(|c| c.get("parts"))
        .and_then(|p| p.as_array())
        .cloned()
        .unwrap_or_default();

    let mut out = String::new();
    for p in parts {
        if p.get("thought").and_then(|b| b.as_bool()) == Some(true) {
            continue;
        }
        if let Some(txt) = p.get("text").and_then(|t| t.as_str()) {
            out.push_str(txt);
        }
    }
    Ok(out.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_tracks_five_calls_per_day() {
        let dir = std::env::temp_dir().join(format!("dc_gem_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = Config::load(dir.join("config.json"));
        assert_eq!(budget_left(Some(&cfg)), DAILY_LIMIT);
        for _ in 0..DAILY_LIMIT {
            spend(Some(&cfg)).unwrap();
        }
        assert_eq!(budget_left(Some(&cfg)), 0);
        assert!(spend(Some(&cfg)).is_err());

        // Blocking stops budget immediately
        let cfg2 = Config::load(dir.join("config2.json"));
        block_today(Some(&cfg2));
        assert_eq!(budget_left(Some(&cfg2)), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
