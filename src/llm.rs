use serde_json::{json, Value};

use crate::config::Config;
use crate::gemini;
use crate::local_llm::{self, global_qwen_manager};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiProvider {
    LocalQwen,
    Ollama,
    Gemini,
}

impl AiProvider {
    pub fn from_cfg(cfg: &Config) -> Self {
        match cfg.get_str("ai.provider", "local_qwen").as_str() {
            "ollama" => Self::Ollama,
            "gemini" => Self::Gemini,
            _ => Self::LocalQwen,
        }
    }
}

pub fn is_ready(cfg: &Config) -> bool {
    if !cfg.get_bool("ai.enabled", true) {
        return false;
    }
    match AiProvider::from_cfg(cfg) {
        AiProvider::LocalQwen => {
            local_llm::is_local_ready(cfg)
                || (gemini::has_key() && gemini::budget_left(Some(cfg)) > 0)
        }
        AiProvider::Ollama => local_llm::ollama_available(cfg),
        AiProvider::Gemini => gemini::has_key() && gemini::budget_left(Some(cfg)) > 0,
    }
}

pub fn is_unlimited(cfg: &Config) -> bool {
    if !cfg.get_bool("ai.enabled", true) {
        return false;
    }
    match AiProvider::from_cfg(cfg) {
        AiProvider::LocalQwen => local_llm::is_local_ready(cfg),
        AiProvider::Ollama => true,
        AiProvider::Gemini => false,
    }
}

pub fn ask_chat(
    cfg: &Config,
    system_prompt: &str,
    history: &[(String, String)],
    user_name: &str,
    user_msg: &str,
    timeout_s: f64,
    on_partial: Option<&mut dyn FnMut(&str)>,
) -> Result<String, String> {
    if !cfg.get_bool("ai.enabled", true) {
        return Err("AI disabled".to_string());
    }

    let mut msgs = vec![json!({"role": "system", "content": system_prompt})];
    for (u, a) in history {
        msgs.push(json!({"role": "user", "content": u}));
        msgs.push(json!({"role": "assistant", "content": a}));
    }
    msgs.push(json!({"role": "user", "content": user_msg}));

    match AiProvider::from_cfg(cfg) {
        AiProvider::LocalQwen => {
            if local_llm::is_local_ready(cfg) {
                if let Ok(ans) =
                    global_qwen_manager().chat_messages_stream(cfg, &msgs, timeout_s, 140, on_partial)
                {
                    if !ans.is_empty() {
                        return Ok(ans);
                    }
                }
            }
            if local_llm::ollama_available(cfg) {
                if let Ok(ans) = local_llm::ollama_chat(cfg, &msgs, timeout_s) {
                    if !ans.is_empty() {
                        return Ok(ans);
                    }
                }
            }
            if gemini::has_key() {
                let mut flat = format!("{system_prompt}\n");
                for (u, a) in history {
                    flat.push_str(&format!("{user_name}: {u}\nKylie: {a}\n"));
                }
                flat.push_str(&format!("{user_name}: {user_msg}\nKylie:"));
                return gemini::ask(&flat, Some(cfg), timeout_s, None).map_err(|e| e.0);
            }
            Err("Kein lokales Qwen-Modell und kein Gemini-Key vorhanden".to_string())
        }
        AiProvider::Ollama => local_llm::ollama_chat(cfg, &msgs, timeout_s),
        AiProvider::Gemini => {
            let mut flat = format!("{system_prompt}\n");
            for (u, a) in history {
                flat.push_str(&format!("{user_name}: {u}\nKylie: {a}\n"));
            }
            flat.push_str(&format!("{user_name}: {user_msg}\nKylie:"));
            gemini::ask(&flat, Some(cfg), timeout_s, None).map_err(|e| e.0)
        }
    }
}

pub fn ask_prompt(cfg: &Config, prompt: &str, timeout_s: f64, max_tokens: i64) -> Result<String, String> {
    if !cfg.get_bool("ai.enabled", true) {
        return Err("AI disabled".to_string());
    }
    let msgs: Vec<Value> = vec![json!({"role": "user", "content": prompt})];
    match AiProvider::from_cfg(cfg) {
        AiProvider::LocalQwen => {
            if local_llm::is_local_ready(cfg) {
                if let Ok(ans) = global_qwen_manager().chat_messages(cfg, &msgs, timeout_s, max_tokens) {
                    if !ans.is_empty() {
                        return Ok(ans);
                    }
                }
            }
            if local_llm::ollama_available(cfg) {
                if let Ok(ans) = local_llm::ollama_chat(cfg, &msgs, timeout_s) {
                    if !ans.is_empty() {
                        return Ok(ans);
                    }
                }
            }
            if gemini::has_key() {
                return gemini::ask(prompt, Some(cfg), timeout_s, None).map_err(|e| e.0);
            }
            Err("Kein AI-Backend bereit".to_string())
        }
        AiProvider::Ollama => local_llm::ollama_chat(cfg, &msgs, timeout_s),
        AiProvider::Gemini => gemini::ask(prompt, Some(cfg), timeout_s, None).map_err(|e| e.0),
    }
}
