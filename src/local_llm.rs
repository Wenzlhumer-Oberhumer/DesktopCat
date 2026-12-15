use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::config::Config;
use crate::paths::{models_dir, runtime_dir};

pub const DEFAULT_HF_REPOS: &[&str] = &[
    "unsloth/Qwen3.5-4B-GGUF",
    "lmstudio-community/Qwen3.5-4B-GGUF",
];
pub const DEFAULT_QUANT: &str = "Q4_K_M";
pub const HF_REPOS_9B: &[&str] = &[
    "unsloth/Qwen3.5-9B-GGUF",
    "lmstudio-community/Qwen3.5-9B-GGUF",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QwenSize {
    B4,
    B9,
}

impl QwenSize {
    pub fn label(self) -> &'static str {
        match self {
            Self::B4 => "Qwen 3.5 4B",
            Self::B9 => "Qwen 3.5 9B",
        }
    }
    fn repos(self) -> &'static [&'static str] {
        match self {
            Self::B4 => DEFAULT_HF_REPOS,
            Self::B9 => HF_REPOS_9B,
        }
    }
    fn file_tag(self) -> &'static str {
        match self {
            Self::B4 => "4b",
            Self::B9 => "9b",
        }
    }
}

const GIB: u64 = 1 << 30;
/// ponytail: long enough for a back-and-forth chat without reloading the model each message.
pub const IDLE_UNLOAD: Duration = Duration::from_secs(60);

/// 9B (Q4_K_M ≈ 5.7 GB) only when it fits fully in VRAM and leaves RAM headroom.
/// ponytail: thresholds are the calibration knob if 9B turns out slow on some cards.
pub fn pick_qwen_size(vram_bytes: u64, ram_bytes: u64) -> QwenSize {
    if vram_bytes >= 8 * GIB && ram_bytes >= 16 * GIB {
        QwenSize::B9
    } else {
        QwenSize::B4
    }
}

pub fn recommended_qwen_size() -> QwenSize {
    pick_qwen_size(max_gpu_vram_bytes(), total_ram_bytes())
}

/// Largest dedicated VRAM of any display adapter (registry value is exact above 4 GB).
#[cfg(target_os = "windows")]
fn max_gpu_vram_bytes() -> u64 {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_ANY};
    let mut best = 0u64;
    for i in 0..64 {
        let key: Vec<u16> = format!(
            r"SYSTEM\CurrentControlSet\Control\Class\{{4d36e968-e325-11ce-bfc1-08002be10318}}\{i:04}"
        )
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
        let val: Vec<u16> = "HardwareInformation.qwMemorySize\0".encode_utf16().collect();
        let mut v: u64 = 0;
        let mut sz = std::mem::size_of::<u64>() as u32;
        let ok = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(key.as_ptr()),
                PCWSTR(val.as_ptr()),
                RRF_RT_ANY,
                None,
                Some(&mut v as *mut u64 as *mut _),
                Some(&mut sz),
            )
        };
        if ok.is_ok() {
            best = best.max(v);
        }
    }
    best
}

#[cfg(not(target_os = "windows"))]
fn max_gpu_vram_bytes() -> u64 {
    0
}

#[cfg(target_os = "windows")]
fn total_ram_bytes() -> u64 {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe {
        if GlobalMemoryStatusEx(&mut m).is_ok() {
            return m.ullTotalPhys;
        }
    }
    0
}

#[cfg(not(target_os = "windows"))]
fn total_ram_bytes() -> u64 {
    0
}

fn gguf_is_size(p: &Path, size: QwenSize) -> bool {
    let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
    n.contains("qwen") && n.contains(&format!("-{}", size.file_tag()))
}
// llama.cpp publishes builds as pre-releases, so /releases/latest points at an old tag without
// Windows zips: list recent releases and take the first one that has them.
const LLAMA_CPP_RELEASE_API: &str = "https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=10";

#[derive(Debug, Clone)]
pub struct DownloadProgress {
    pub stage: String,
    pub downloaded: u64,
    pub total: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalStatus {
    ReadyStopped,
    RunningGpu,
    RunningCpu,
    MissingRuntimeOrModel,
}

pub fn strip_thinking_tags(raw: &str) -> String {
    let mut s = raw.to_string();
    loop {
        let Some(start) = s.find("<think>") else {
            break;
        };
        if let Some(rel_end) = s[start + 7..].find("</think>") {
            let end = start + 7 + rel_end + 8;
            s.replace_range(start..end, "");
        } else {
            s.truncate(start);
            break;
        }
    }
    s.trim().to_string()
}

pub fn find_llama_server_exe() -> Option<PathBuf> {
    let dir = runtime_dir();
    let cand = dir.join("llama-server.exe");
    if cand.is_file() {
        return Some(cand);
    }
    // Check nested subfolder just in case
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path().join("llama-server.exe");
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

pub fn find_local_gguf(cfg: &Config) -> Option<PathBuf> {
    let configured = cfg.get_str("ai.local_model_path", "");
    if !configured.is_empty() {
        let p = PathBuf::from(&configured);
        if p.is_file() {
            return Some(p);
        }
    }
    let dir = models_dir();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut ggufs: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.eq_ignore_ascii_case("gguf"))
                        .unwrap_or(false)
            })
            .collect();
        ggufs.sort();
        // Prefer the larger 9B if present, then Qwen3.5-4B Q4_K_M
        if let Some(best) = ggufs.iter().find(|p| gguf_is_size(p, QwenSize::B9)) {
            return Some(best.clone());
        }
        if let Some(best) = ggufs.iter().find(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
            name.contains("qwen") && name.contains("q4_k_m")
        }) {
            return Some(best.clone());
        }
        if let Some(first) = ggufs.into_iter().next() {
            return Some(first);
        }
    }
    None
}

pub fn is_local_ready(cfg: &Config) -> bool {
    find_llama_server_exe().is_some() && find_local_gguf(cfg).is_some()
}

pub fn delete_local_model_files(cfg: &Config) {
    global_qwen_manager().stop();
    let dir = models_dir();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_file() {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    cfg.set_str("ai.local_model_path", "");
    cfg.save();
}

// -- Win32 Job Object to guarantee llama-server dies if DesktopCat exits/crashes --
#[cfg(target_os = "windows")]
mod job_obj {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    pub struct JobHandle(HANDLE);
    unsafe impl Send for JobHandle {}
    unsafe impl Sync for JobHandle {}

    impl JobHandle {
        pub fn new_kill_on_close() -> Option<Self> {
            unsafe {
                let h = CreateJobObjectW(None, None).ok()?;
                let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let ok = SetInformationJobObject(
                    h,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const _,
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
                .is_ok();
                if ok {
                    Some(Self(h))
                } else {
                    let _ = CloseHandle(h);
                    None
                }
            }
        }

        pub fn assign_child(&self, child: &std::process::Child) {
            unsafe {
                let raw = HANDLE(child.as_raw_handle() as *mut _);
                let _ = AssignProcessToJobObject(self.0, raw);
            }
        }
    }

    impl Drop for JobHandle {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

struct RunningServer {
    child: Child,
    port: u16,
    using_gpu: bool,
    model_path: PathBuf,
    last_used: Instant,
    #[cfg(target_os = "windows")]
    _job: Option<job_obj::JobHandle>,
}

pub struct LocalQwenManager {
    state: Mutex<Option<RunningServer>>,
    start_lock: Mutex<()>,
}

impl LocalQwenManager {
    fn new() -> Self {
        Self {
            state: Mutex::new(None),
            start_lock: Mutex::new(()),
        }
    }

    pub fn status(&self, cfg: &Config) -> LocalStatus {
        let mut guard = self.state.lock().unwrap();
        if let Some(ref mut srv) = *guard {
            if let Ok(None) = srv.child.try_wait() {
                return if srv.using_gpu {
                    LocalStatus::RunningGpu
                } else {
                    LocalStatus::RunningCpu
                };
            }
            *guard = None;
        }
        if is_local_ready(cfg) {
            LocalStatus::ReadyStopped
        } else {
            LocalStatus::MissingRuntimeOrModel
        }
    }

    pub fn stop(&self) {
        let old = {
            let mut guard = self.state.lock().unwrap();
            guard.take()
        };
        if let Some(mut srv) = old {
            let _ = srv.child.kill();
            let _ = srv.child.wait();
        }
    }

    /// Qwen only lives while chatting: unload IDLE_UNLOAD after the last reply to free RAM/VRAM.
    pub fn check_idle_unload(&self, _cfg: &Config) {
        let expired = {
            let mut guard = self.state.lock().unwrap();
            if let Some(ref srv) = *guard {
                if srv.last_used.elapsed() >= IDLE_UNLOAD {
                    guard.take()
                } else {
                    None
                }
            } else {
                None
            }
        };
        if let Some(mut old) = expired {
            let _ = old.child.kill();
            let _ = old.child.wait();
        }
    }

    fn spawn_and_wait(
        exe: &Path,
        model: &Path,
        port: u16,
        ngl: i64,
        ctx_size: i64,
    ) -> Result<RunningServer, String> {
        let mut cmd = Command::new(exe);
        cmd.arg("--model")
            .arg(model)
            .arg("--host")
            .arg("127.0.0.1")
            .arg("--port")
            .arg(port.to_string())
            .arg("-c")
            .arg(ctx_size.clamp(512, 8192).to_string())
            .arg("-ngl")
            .arg(ngl.max(0).to_string())
            .arg("--jinja")
            .arg("--reasoning-budget")
            .arg("0")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn().map_err(|e| format!("Start llama-server failed: {e}"))?;

        #[cfg(target_os = "windows")]
        let job = {
            let j = job_obj::JobHandle::new_kill_on_close();
            if let Some(ref handle) = j {
                handle.assign_child(&child);
            }
            j
        };

        let health_url = format!("http://127.0.0.1:{port}/health");
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_millis(500))
            .timeout(Duration::from_secs(2))
            .build();
        let deadline = Instant::now() + Duration::from_secs(45);
        while Instant::now() < deadline {
            if let Ok(Some(exit)) = child.try_wait() {
                return Err(format!("llama-server exited early ({exit})"));
            }
            if let Ok(r) = agent.get(&health_url).call() {
                if r.status() == 200 {
                    return Ok(RunningServer {
                        child,
                        port,
                        using_gpu: ngl > 0,
                        model_path: model.to_path_buf(),
                        last_used: Instant::now(),
                        #[cfg(target_os = "windows")]
                        _job: job,
                    });
                }
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        let _ = child.kill();
        let _ = child.wait();
        Err("llama-server health check timed out".to_string())
    }

    /// Warm-up (#20): start the server when the chat window opens so the first reply is fast.
    pub fn prewarm(&'static self, cfg: &Config) {
        if !is_local_ready(cfg) {
            return;
        }
        let cfg = cfg.clone();
        std::thread::spawn(move || {
            let _ = self.ensure_started(&cfg);
        });
    }

    fn ensure_started(&self, cfg: &Config) -> Result<u16, String> {
        let exe = find_llama_server_exe().ok_or_else(|| "llama-server.exe fehlt".to_string())?;
        let model = find_local_gguf(cfg).ok_or_else(|| "Qwen3.5-4B GGUF fehlt".to_string())?;
        let port = cfg.get_i64("ai.local_port", 18432).clamp(1024, 65535) as u16;
        let ngl = cfg.get_i64("ai.local_gpu_layers", 99);
        let ctx_size = cfg.get_i64("ai.local_ctx_size", 2048);

        let _start_guard = self.start_lock.lock().unwrap();
        let old_srv = {
            let mut guard = self.state.lock().unwrap();
            if let Some(ref mut srv) = *guard {
                if srv.child.try_wait().ok().flatten().is_none() && srv.model_path == model {
                    srv.last_used = Instant::now();
                    return Ok(srv.port);
                }
            }
            guard.take()
        };
        if let Some(mut old) = old_srv {
            let _ = old.child.kill();
            let _ = old.child.wait();
        }

        let srv = match Self::spawn_and_wait(&exe, &model, port, ngl, ctx_size) {
            Ok(s) => s,
            Err(first_err) if ngl > 0 => {
                // Retry on pure CPU (-ngl 0) if GPU/Vulkan failed
                Self::spawn_and_wait(&exe, &model, port, 0, ctx_size)
                    .map_err(|e| format!("{first_err}; CPU-Fallback: {e}"))?
            }
            Err(e) => return Err(e),
        };
        let p = srv.port;
        let mut guard = self.state.lock().unwrap();
        *guard = Some(srv);
        Ok(p)
    }

    pub fn chat_messages(
        &self,
        cfg: &Config,
        messages: &[Value],
        timeout_s: f64,
        max_tokens: i64,
    ) -> Result<String, String> {
        self.chat_messages_stream(cfg, messages, timeout_s, max_tokens, None)
    }

    /// Like `chat_messages`, but with `on_partial` it streams (SSE) and calls it with the
    /// cleaned text-so-far after every token chunk.
    pub fn chat_messages_stream(
        &self,
        cfg: &Config,
        messages: &[Value],
        timeout_s: f64,
        max_tokens: i64,
        mut on_partial: Option<&mut dyn FnMut(&str)>,
    ) -> Result<String, String> {
        let port = self.ensure_started(cfg)?;
        let url = format!("http://127.0.0.1:{port}/v1/chat/completions");
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(3))
            .timeout(Duration::from_secs_f64(timeout_s.max(10.0)))
            .build();
        let payload = json!({
            "model": "qwen3.5-4b",
            "messages": messages,
            "temperature": 0.7,
            "top_p": 0.9,
            "max_tokens": max_tokens,
            "stream": on_partial.is_some(),
            "chat_template_kwargs": { "enable_thinking": false }
        });
        if let Some(cb) = on_partial.as_mut() {
            use std::io::BufRead;
            let resp = agent
                .post(&url)
                .send_json(payload)
                .map_err(|e| format!("Local Qwen request failed: {e}"))?;
            let mut full = String::new();
            for line in std::io::BufReader::new(resp.into_reader()).lines() {
                let line = line.map_err(|e| format!("Local Qwen stream failed: {e}"))?;
                let Some(data) = line.strip_prefix("data:") else { continue };
                let data = data.trim();
                if data == "[DONE]" {
                    break;
                }
                let Ok(v) = serde_json::from_str::<Value>(data) else { continue };
                if let Some(t) = v["choices"][0]["delta"]["content"].as_str() {
                    full.push_str(t);
                    cb(&strip_thinking_tags(&full));
                }
            }
            if let Ok(mut guard) = self.state.lock() {
                if let Some(ref mut srv) = *guard {
                    srv.last_used = Instant::now();
                }
            }
            return Ok(strip_thinking_tags(&full));
        }
        let resp: Value = agent
            .post(&url)
            .send_json(payload)
            .map_err(|e| format!("Local Qwen request failed: {e}"))?
            .into_json()
            .map_err(|e| format!("Local Qwen JSON failed: {e}"))?;

        if let Some(mut guard) = self.state.lock().ok() {
            if let Some(ref mut srv) = *guard {
                srv.last_used = Instant::now();
            }
        }

        let content = resp
            .get("choices")
            .and_then(|c| c.as_array())
            .and_then(|a| a.first())
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(|t| t.as_str())
            .unwrap_or("");
        Ok(strip_thinking_tags(content))
    }
}

static GLOBAL_QWEN: OnceLock<LocalQwenManager> = OnceLock::new();

pub fn global_qwen_manager() -> &'static LocalQwenManager {
    GLOBAL_QWEN.get_or_init(LocalQwenManager::new)
}

// -- Ollama client --

pub fn ollama_available(cfg: &Config) -> bool {
    let base = cfg.get_str("ai.ollama_url", "http://127.0.0.1:11434");
    let model = cfg.get_str("ai.ollama_model", "qwen3.5:4b");
    let url = format!("{}/api/tags", base.trim_end_matches('/'));
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(1))
        .timeout(Duration::from_secs(2))
        .build();
    let Ok(resp) = agent.get(&url).call() else {
        return false;
    };
    let Ok(json) = resp.into_json::<Value>() else {
        return false;
    };
    let prefix = model.split(':').next().unwrap_or("qwen3.5").to_lowercase();
    json.get("models")
        .and_then(|m| m.as_array())
        .map(|arr| {
            arr.iter().any(|item| {
                item.get("name")
                    .and_then(|n| n.as_str())
                    .map(|n| n.eq_ignore_ascii_case(&model) || n.to_lowercase().starts_with(&prefix))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

pub fn ollama_chat(
    cfg: &Config,
    messages: &[Value],
    timeout_s: f64,
) -> Result<String, String> {
    let base = cfg.get_str("ai.ollama_url", "http://127.0.0.1:11434");
    let model = cfg.get_str("ai.ollama_model", "qwen3.5:4b");
    let url = format!("{}/api/chat", base.trim_end_matches('/'));
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(3))
        .timeout(Duration::from_secs_f64(timeout_s.max(10.0)))
        .build();
    let payload = json!({
        "model": model,
        "messages": messages,
        "stream": false,
        "think": false
    });
    let resp: Value = agent
        .post(&url)
        .send_json(payload)
        .map_err(|e| format!("Ollama error: {e}"))?
        .into_json()
        .map_err(|e| format!("Ollama JSON error: {e}"))?;
    let content = resp
        .get("message")
        .and_then(|m| m.get("content"))
        .and_then(|c| c.as_str())
        .unwrap_or("");
    Ok(strip_thinking_tags(content))
}

// -- Asset matching & 1-click downloader for llama-server + Qwen3.5-4B GGUF --

pub fn select_llama_zip_asset(assets: &[Value]) -> Option<(String, String)> {
    let pick = |needle: &str| -> Option<(String, String)> {
        for a in assets {
            let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let url = a
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if name.ends_with(".zip") && name.contains(needle) && !url.is_empty() {
                return Some((name.to_string(), url.to_string()));
            }
        }
        None
    };
    pick("win-vulkan-x64").or_else(|| pick("win-cpu-x64"))
}

pub fn select_hf_gguf_file(tree_items: &[Value], quant: &str) -> Option<(String, u64)> {
    let q_low = quant.to_lowercase();
    for item in tree_items {
        if item.get("type").and_then(|t| t.as_str()) != Some("file") {
            continue;
        }
        let path = item.get("path").and_then(|p| p.as_str()).unwrap_or("");
        let low = path.to_lowercase();
        if low.ends_with(".gguf") && low.contains(&q_low) && !low.contains("mmproj") {
            let size = item.get("size").and_then(|s| s.as_u64()).unwrap_or(0);
            return Some((path.to_string(), size));
        }
    }
    // Fallback any single non-mmproj gguf
    for item in tree_items {
        if item.get("type").and_then(|t| t.as_str()) != Some("file") {
            continue;
        }
        let path = item.get("path").and_then(|p| p.as_str()).unwrap_or("");
        let low = path.to_lowercase();
        if low.ends_with(".gguf") && !low.contains("mmproj") {
            let size = item.get("size").and_then(|s| s.as_u64()).unwrap_or(0);
            return Some((path.to_string(), size));
        }
    }
    None
}

fn stream_to_file(
    agent: &ureq::Agent,
    url: &str,
    dest: &Path,
    stage: &str,
    known_total: u64,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(DownloadProgress),
) -> Result<(), String> {
    let resp = agent
        .get(url)
        .set("User-Agent", "DesktopCat/6.0.0")
        .call()
        .map_err(|e| format!("Download failed ({url}): {e}"))?;
    let total = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(known_total);
    let part = dest.with_extension("part");
    if let Some(parent) = part.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut out = std::fs::File::create(&part).map_err(|e| format!("File create failed: {e}"))?;
    let mut reader = resp.into_reader();
    let mut buf = vec![0u8; 65536];
    let mut downloaded = 0u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = std::fs::remove_file(&part);
            return Err("Download abgebrochen".to_string());
        }
        let n = reader.read(&mut buf).map_err(|e| format!("Read error: {e}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| format!("Write error: {e}"))?;
        downloaded += n as u64;
        on_progress(DownloadProgress {
            stage: stage.to_string(),
            downloaded,
            total,
        });
    }
    out.flush().map_err(|e| format!("Flush error: {e}"))?;
    drop(out);
    if dest.exists() {
        let _ = std::fs::remove_file(dest);
    }
    std::fs::rename(&part, dest).map_err(|e| format!("Rename failed: {e}"))?;
    Ok(())
}

pub fn download_runtime_and_model(
    cfg: &Config,
    cancel: Arc<AtomicBool>,
    mut on_progress: impl FnMut(DownloadProgress),
) -> Result<PathBuf, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .build();

    // 1. Download llama-server Vulkan zip if missing
    if find_llama_server_exe().is_none() {
        on_progress(DownloadProgress {
            stage: "Suche llama-server Vulkan-Engine...".to_string(),
            downloaded: 0,
            total: 0,
        });
        let rels: Value = agent
            .get(LLAMA_CPP_RELEASE_API)
            .set("Accept", "application/vnd.github+json")
            .set("User-Agent", "DesktopCat/6.0.0")
            .call()
            .map_err(|e| format!("GitHub API Fehler: {e}"))?
            .into_json()
            .map_err(|e| format!("GitHub JSON Fehler: {e}"))?;
        let (zip_name, zip_url) = rels
            .as_array()
            .ok_or_else(|| "Keine llama.cpp Releases gefunden".to_string())?
            .iter()
            .filter_map(|r| r.get("assets").and_then(|a| a.as_array()))
            .find_map(|assets| select_llama_zip_asset(assets))
            .ok_or_else(|| "Kein win-vulkan-x64 / win-cpu-x64 Archiv gefunden".to_string())?;
        let zip_path = runtime_dir().join(&zip_name);
        stream_to_file(
            &agent,
            &zip_url,
            &zip_path,
            "Lade Vulkan-KI-Engine...",
            0,
            &cancel,
            &mut on_progress,
        )?;

        on_progress(DownloadProgress {
            stage: "Entpacke llama-server...".to_string(),
            downloaded: 1,
            total: 1,
        });
        let file = std::fs::File::open(&zip_path).map_err(|e| format!("Zip open: {e}"))?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Zip parse: {e}"))?;
        let target_dir = runtime_dir();
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| format!("Zip entry: {e}"))?;
            if entry.is_dir() {
                continue;
            }
            let Some(fname) = entry.enclosed_name().and_then(|p| p.file_name().map(|n| n.to_os_string())) else {
                continue;
            };
            let fname_str = fname.to_string_lossy().to_lowercase();
            if fname_str == "llama-server.exe" || fname_str.ends_with(".dll") {
                let out_path = target_dir.join(fname);
                let mut out_f = std::fs::File::create(&out_path).map_err(|e| format!("Extract create: {e}"))?;
                std::io::copy(&mut entry, &mut out_f).map_err(|e| format!("Extract copy: {e}"))?;
            }
        }
        let _ = std::fs::remove_file(&zip_path);
        if find_llama_server_exe().is_none() {
            return Err("llama-server.exe wurde im Archiv nicht gefunden".to_string());
        }
    }

    // 2. Download the Qwen model that fits this PC (4B or 9B). An installed 4B is
    //    upgraded to 9B when the hardware allows it; the 4B stays as fallback.
    let want = recommended_qwen_size();
    if let Some(existing) = find_local_gguf(cfg) {
        if want == QwenSize::B4 || gguf_is_size(&existing, QwenSize::B9) {
            return Ok(existing);
        }
    }
    let quant = cfg.get_str("ai.local_model_quant", DEFAULT_QUANT);
    let repos: Vec<String> = want.repos().iter().map(|r| r.to_string()).collect();

    let mut chosen: Option<(String, String, u64)> = None;
    for repo in &repos {
        let tree_url = format!("https://huggingface.co/api/models/{repo}/tree/main");
        if let Ok(resp) = agent.get(&tree_url).set("User-Agent", "DesktopCat/6.0.0").call() {
            if let Ok(tree) = resp.into_json::<Vec<Value>>() {
                if let Some((filename, size)) = select_hf_gguf_file(&tree, &quant) {
                    chosen = Some((repo.clone(), filename, size));
                    break;
                }
            }
        }
    }
    let (repo, filename, expected_size) = chosen
        .ok_or_else(|| format!("Konnte {} {quant} GGUF auf HuggingFace nicht finden", want.label()))?;
    let dl_url = format!("https://huggingface.co/{repo}/resolve/main/{filename}");
    let base_name = Path::new(&filename)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Qwen3.5-4B-Q4_K_M.gguf".to_string());
    let dest = models_dir().join(base_name);

    // Stream with longer timeout for multi-GB file
    let big_agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .build();
    stream_to_file(
        &big_agent,
        &dl_url,
        &dest,
        &format!("Lade {} Modell...", want.label()),
        expected_size,
        &cancel,
        &mut on_progress,
    )?;

    cfg.set_str("ai.local_model_path", &dest.to_string_lossy());
    cfg.set_str("ai.provider", "local_qwen");
    cfg.save();
    // A running server still holds the old model; the next chat restarts it with the new one.
    global_qwen_manager().stop();
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_9b_only_with_enough_vram_and_ram() {
        assert_eq!(pick_qwen_size(12 * GIB, 32 * GIB), QwenSize::B9);
        assert_eq!(pick_qwen_size(8 * GIB, 16 * GIB), QwenSize::B9);
        assert_eq!(pick_qwen_size(6 * GIB, 32 * GIB), QwenSize::B4);
        assert_eq!(pick_qwen_size(16 * GIB, 8 * GIB), QwenSize::B4);
        assert!(gguf_is_size(Path::new("Qwen3.5-9B-Q4_K_M.gguf"), QwenSize::B9));
        assert!(!gguf_is_size(Path::new("Qwen3.5-4B-Q4_K_M.gguf"), QwenSize::B9));
    }

    #[test]
    fn strip_thinking_tags_handles_closed_and_unclosed() {
        assert_eq!(
            strip_thinking_tags("<think>internal reasoning</think>Miau! Ich mag Tee."),
            "Miau! Ich mag Tee."
        );
        assert_eq!(strip_thinking_tags("Hallo!<think>cut off"), "Hallo!");
        assert_eq!(strip_thinking_tags("  Schnurr~  "), "Schnurr~");
    }

    #[test]
    fn asset_matchers_pick_vulkan_and_q4_k_m() {
        let llama_assets = vec![
            json!({"name": "llama-b1234-bin-win-cpu-x64.zip", "browser_download_url": "https://x/cpu.zip"}),
            json!({"name": "llama-b1234-bin-win-vulkan-x64.zip", "browser_download_url": "https://x/vk.zip"}),
        ];
        assert_eq!(
            select_llama_zip_asset(&llama_assets).unwrap().0,
            "llama-b1234-bin-win-vulkan-x64.zip"
        );

        let hf_tree = vec![
            json!({"type": "file", "path": "mmproj-F16.gguf", "size": 100}),
            json!({"type": "file", "path": "Qwen3.5-4B-Q4_K_M.gguf", "size": 2800000000u64}),
        ];
        assert_eq!(
            select_hf_gguf_file(&hf_tree, "Q4_K_M").unwrap().0,
            "Qwen3.5-4B-Q4_K_M.gguf"
        );
    }
}
