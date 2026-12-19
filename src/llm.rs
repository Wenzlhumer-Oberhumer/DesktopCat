use serde_json::json;

use crate::config::Config;
use crate::local_llm::{self, global_qwen_manager};

pub fn is_ready(cfg: &Config) -> bool {
    cfg.get_bool("ai.enabled", true) && local_llm::is_local_ready(cfg)
}

pub fn ask_chat(
    cfg: &Config,
    system_prompt: &str,
    history: &[(String, String)],
    _user_name: &str,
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

    global_qwen_manager().chat_messages_stream(cfg, &msgs, timeout_s, 140, on_partial)
}

pub fn ask_prompt(cfg: &Config, prompt: &str, timeout_s: f64, max_tokens: i64) -> Result<String, String> {
    if !cfg.get_bool("ai.enabled", true) {
        return Err("AI disabled".to_string());
    }
    let msgs = [json!({"role": "user", "content": prompt})];
    global_qwen_manager().chat_messages(cfg, &msgs, timeout_s, max_tokens)
}
