use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::config::Config;
use crate::paths::{models_dir, runtime_dir};

const GIB: u64 = 1 << 30;
const IDLE_UNLOAD: Duration = Duration::from_secs(60);
const DEFAULT_QUANT: &str = "Q4_K_M";

/// Ordered by answer quality, weakest first: the benchmark keeps the best one that runs fluently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Model {
    Qwen06,
    Lfm1,
    Qwen17,
    Gemma1,
    Gemma3_4B,
    Gemma3nE2,
    GemmaE2,
    Qwen4,
    Gemma3nE4,
    GemmaE4,
    Qwen9,
    Gemma3_12B,
    Gemma12,
    Gemma3_27B,
    Gemma26,
    Gemma31,
}

/// Catalog revision stamped in `ai.reconciled_catalog` once post-update auto-optimization ran.
// Only change when automatic migration is required. Adding optional models
// must not start a fresh download for existing players.
pub const MODEL_CATALOG_VERSION: &str = "8.1.0";

/// Replies below this speed feel sluggish in a chat bubble.
pub const FLUENT_TPS: f64 = 12.0;
/// Room Windows, the app and the KV cache need next to the weights.
const VRAM_OVERHEAD: f32 = 1.2;
const RAM_RESERVE: f32 = 6.0;
/// The light models need about 1.2 GB in total, so a "4 GB" laptop (3.x usable) is enough.
const LIGHT_MIN_RAM: f32 = 3.0;

impl Model {
    pub const LIGHT: [Self; 4] = [Self::Qwen06, Self::Lfm1, Self::Qwen17, Self::Gemma1];
    pub const ALL: [Self; 16] = [
        Self::Qwen06,
        Self::Lfm1,
        Self::Qwen17,
        Self::Gemma1,
        Self::Gemma3_4B,
        Self::Gemma3nE2,
        Self::GemmaE2,
        Self::Qwen4,
        Self::Gemma3nE4,
        Self::GemmaE4,
        Self::Qwen9,
        Self::Gemma3_12B,
        Self::Gemma12,
        Self::Gemma3_27B,
        Self::Gemma26,
        Self::Gemma31,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Qwen06 => "Qwen3 0.6B",
            Self::Qwen17 => "Qwen3 1.7B",
            Self::Lfm1 => "LFM2.5 1.2B",
            Self::Gemma1 => "Gemma 3 1B",
            Self::Gemma3_4B => "Gemma 3 4B",
            Self::Gemma3nE2 => "Gemma 3n E2B",
            Self::GemmaE2 => "Gemma 4 E2B",
            Self::Qwen4 => "Qwen 3.5 4B",
            Self::Gemma3nE4 => "Gemma 3n E4B",
            Self::GemmaE4 => "Gemma 4 E4B",
            Self::Qwen9 => "Qwen 3.5 9B",
            Self::Gemma3_12B => "Gemma 3 12B",
            Self::Gemma12 => "Gemma 4 12B",
            Self::Gemma3_27B => "Gemma 3 27B",
            Self::Gemma26 => "Gemma 4 26B-A4B",
            Self::Gemma31 => "Gemma 4 31B",
        }
    }

    pub fn family(self) -> &'static str {
        match self {
            Self::Lfm1 => "LiquidAI",
            Self::Qwen06 | Self::Qwen17 | Self::Qwen4 | Self::Qwen9 => "Qwen",
            _ => "Google Gemma",
        }
    }

    pub fn supports_vision(self) -> bool {
        matches!(
            self,
            Self::Gemma3_4B
                | Self::GemmaE2
                | Self::GemmaE4
                | Self::Gemma3_12B
                | Self::Gemma12
                | Self::Gemma3_27B
        )
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Qwen06 => "qwen3-0.6b",
            Self::Qwen17 => "qwen3-1.7b",
            Self::Lfm1 => "lfm2.5-1.2b",
            Self::Gemma1 => "gemma-3-1b",
            Self::Gemma3_4B => "gemma-3-4b",
            Self::Gemma3nE2 => "gemma-3n-e2b",
            Self::GemmaE2 => "gemma-4-e2b",
            Self::Qwen4 => "qwen3.5-4b",
            Self::Gemma3nE4 => "gemma-3n-e4b",
            Self::GemmaE4 => "gemma-4-e4b",
            Self::Qwen9 => "qwen3.5-9b",
            Self::Gemma3_12B => "gemma-3-12b",
            Self::Gemma12 => "gemma-4-12b",
            Self::Gemma3_27B => "gemma-3-27b",
            Self::Gemma26 => "gemma-4-26b-a4b",
            Self::Gemma31 => "gemma-4-31b",
        }
    }

    /// Q4_K_M file size in GiB (huggingface tree, 2026-12).
    pub fn download_gb(self) -> f32 {
        match self {
            Self::Qwen06 => 0.37,
            Self::Qwen17 => 1.04,
            Self::Lfm1 => 0.68,
            Self::Gemma1 => 0.75,
            Self::Gemma3_4B => 2.32,
            Self::Gemma3nE2 => 2.82,
            Self::GemmaE2 => 2.89,
            Self::Qwen4 => 2.55,
            Self::Gemma3nE4 => 4.23,
            Self::GemmaE4 => 4.64,
            Self::Qwen9 => 5.29,
            Self::Gemma3_12B => 6.80,
            Self::Gemma12 => 6.63,
            Self::Gemma3_27B => 15.41,
            Self::Gemma26 => 15.78,
            Self::Gemma31 => 17.07,
        }
    }

    fn repos(self) -> &'static [&'static str] {
        match self {
            Self::Qwen06 => &["unsloth/Qwen3-0.6B-GGUF"],
            Self::Qwen17 => &["unsloth/Qwen3-1.7B-GGUF"],
            Self::Lfm1 => &["LiquidAI/LFM2.5-1.2B-Instruct-GGUF"],
            Self::Gemma1 => &["unsloth/gemma-3-1b-it-GGUF", "ggml-org/gemma-3-1b-it-GGUF"],
            Self::Gemma3_4B => &["unsloth/gemma-3-4b-it-GGUF", "ggml-org/gemma-3-4b-it-GGUF"],
            Self::Gemma3nE2 => &["unsloth/gemma-3n-E2B-it-GGUF"],
            Self::GemmaE2 => &["unsloth/gemma-4-E2B-it-GGUF"],
            Self::Qwen4 => &["unsloth/Qwen3.5-4B-GGUF", "lmstudio-community/Qwen3.5-4B-GGUF"],
            Self::Gemma3nE4 => &["unsloth/gemma-3n-E4B-it-GGUF"],
            Self::GemmaE4 => &["unsloth/gemma-4-E4B-it-GGUF"],
            Self::Qwen9 => &["unsloth/Qwen3.5-9B-GGUF", "lmstudio-community/Qwen3.5-9B-GGUF"],
            Self::Gemma3_12B => &["unsloth/gemma-3-12b-it-GGUF", "ggml-org/gemma-3-12b-it-GGUF"],
            Self::Gemma12 => &["unsloth/gemma-4-12b-it-GGUF"],
            Self::Gemma3_27B => &["unsloth/gemma-3-27b-it-GGUF", "ggml-org/gemma-3-27b-it-GGUF"],
            Self::Gemma26 => &["unsloth/gemma-4-26B-A4B-it-GGUF"],
            Self::Gemma31 => &["unsloth/gemma-4-31B-it-GGUF"],
        }
    }

    pub fn is_light(self) -> bool {
        Self::LIGHT.contains(&self)
    }

    pub(crate) fn matches(self, path: &Path) -> bool {
        let n = path.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
        // "gemma-4-e4b" must not match "gemma-4-e4b..." of another size: ids end before "-it"/"-q".
        n.strip_prefix(self.id()).is_some_and(|rest| rest.starts_with('-'))
            && n.ends_with(".gguf") && !n.contains("mmproj")
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.id() == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconcilePlan {
    Downgrade { from: Model, to: Model },
    Upgrade { from: Model, to: Model },
    InstallBest(Model),
}

#[derive(Clone, Copy)]
pub struct Hardware {
    pub vram: u64,
    pub ram: u64,
    pub threads: usize,
}

impl Hardware {
    pub fn for_config(cfg: &Config) -> Self {
        let mut hw = *Self::detect();
        if cpu_only(cfg) {
            hw.vram = 0;
        }
        hw
    }

    pub fn available_ram_gib(&self) -> Option<f32> {
        physical_memory().map(|(_, free)| Self::gib(free))
    }

    pub fn budget_pc(&self) -> bool {
        self.ram <= 8 * GIB || !self.can_load(Model::Qwen4)
    }

    // Reserve room for the KV cache, runtime buffers and the rest of the desktop.
    fn fits_now(&self, m: Model, free: Option<f32>) -> bool {
        let weights = if m.is_light() && !self.fits_gpu(m) {
            m.download_gb()
        } else {
            (m.download_gb() - (Self::gib(self.vram) - VRAM_OVERHEAD).max(0.0)).max(0.0)
        };
        let overhead = if m == Model::Qwen17 { 1.45 } else { 0.95 };
        self.can_load(m) && free.is_none_or(|gib| gib >= weights + overhead)
    }

    pub fn detect() -> &'static Self {
        static PC: OnceLock<Hardware> = OnceLock::new();
        PC.get_or_init(|| Self {
            vram: max_gpu_vram_bytes(),
            ram: physical_memory().map_or(0, |(total, _)| total),
            threads: std::thread::available_parallelism().map_or(1, |n| n.get()),
        })
    }

    fn gib(b: u64) -> f32 {
        b as f32 / GIB as f32
    }

    /// Fits entirely on the GPU with room for the KV cache, and RAM leaves room for Windows.
    pub fn fits_gpu(&self, m: Model) -> bool {
        m.download_gb() + VRAM_OVERHEAD <= Self::gib(self.vram) && m.download_gb() + RAM_RESERVE <= Self::gib(self.ram)
    }

    /// Can load at all, split between VRAM and RAM. The benchmark decides whether it is fast enough.
    pub fn can_load(&self, m: Model) -> bool {
        if m.is_light() {
            return Self::gib(self.ram) >= LIGHT_MIN_RAM;
        }
        m.download_gb() + VRAM_OVERHEAD <= Self::gib(self.vram) + (Self::gib(self.ram) - RAM_RESERVE).max(0.0)
    }

    /// Without a benchmark: the best model that fits fully on the GPU, else one that at least loads.
    pub fn recommended(&self) -> Model {
        Model::ALL.into_iter().rev().find(|&m| !m.is_light() && self.fits_gpu(m))
            .unwrap_or(if self.can_load(Model::Qwen4) { Model::Qwen4 } else { Model::Gemma1 })
    }

    /// True if `m` is too heavy for this PC (won't load, measured too slow, or overflows GPU while a lighter model fits).
    pub fn is_too_heavy(&self, m: Model, measured_tps: Option<f64>) -> bool {
        if !self.can_load(m) {
            return true;
        }
        if !m.is_light() && measured_tps.is_some_and(|tps| tps > 0.0 && tps < FLUENT_TPS) {
            return true;
        }
        !m.is_light()
            && !self.fits_gpu(m)
            && !measured_tps.is_some_and(|tps| tps >= FLUENT_TPS)
            && self.recommended() < m
    }

    /// Smart, capped candidate set (≤ 5 models).
    pub fn candidates(&self) -> Vec<Model> {
        let strong = self.fits_gpu(Model::Qwen4);
        let rec = self.recommended();
        let fit: Vec<Model> = Model::ALL
            .into_iter()
            .filter(|&m| self.can_load(m) && !(strong && m.is_light()))
            .collect();
        if fit.is_empty() {
            return vec![];
        }
        if fit.len() <= 5 {
            return fit;
        }
        // Keep the top-tier candidates near `recommended()` plus the largest loadable model (e.g. MoE on RAM+VRAM).
        let mut out = Vec::new();
        let push = |list: &mut Vec<Model>, m: Model| {
            if !list.contains(&m) {
                list.push(m);
            }
        };
        if !strong {
            push(&mut out, Model::Gemma1);
        }
        push(&mut out, rec);
        // Add up to 2 slightly smaller GPU-fitting Gemma/Qwen alternatives for speed fallback.
        for &m in fit.iter().rev() {
            if m < rec && self.fits_gpu(m) && out.len() < 4 {
                push(&mut out, m);
            }
        }
        // Always include the strongest loadable model (e.g., Gemma 4 26B-A4B MoE split across RAM+VRAM).
        if let Some(&biggest) = fit.last() {
            if out.len() < 5 {
                push(&mut out, biggest);
            }
        }
        // Fill remaining slot with the next best candidate below rec if still under 5.
        for &m in fit.iter().rev() {
            if out.len() >= 5 {
                break;
            }
            push(&mut out, m);
        }
        out.sort();
        out
    }

    pub fn summary(&self) -> String {
        format!("CPU × {} · {:.1} GiB RAM · {:.1} GiB VRAM",
            self.threads, Self::gib(self.ram), Self::gib(self.vram))
    }
}

fn cpu_only(cfg: &Config) -> bool {
    cfg.get_bool("ai.cpu_only", false) || cfg.get_i64("ai.local_gpu_layers", 99) == 0
}

fn pick_key(cfg: &Config) -> &'static str {
    if cpu_only(cfg) { "ai.cpu_bench_pick" } else { "ai.bench_pick" }
}

pub fn bench_key_for(cfg: &Config, m: Model) -> String {
    if cpu_only(cfg) { format!("ai.cpu_bench.{}", m.id().replace('.', "_")) } else { bench_key(m) }
}

fn stored_tps(cfg: &Config, m: Model) -> Option<f64> {
    let v = cfg.get_f64(&bench_key_for(cfg, m), 0.0);
    (v > 0.0).then_some(v)
}

/// Manual choice (`ai.model` = id) wins; "auto" uses the best non-oversized installed model, else hardware recommendation.
pub fn selected_model(cfg: &Config) -> Model {
    let choice = cfg.get_str("ai.model", "auto");
    if let Some(model) = Model::from_id(&choice) {
        return model;
    }
    let hw = Hardware::for_config(cfg);
    // Loaded weights already count against free RAM. Never evict a running
    // model just because its own allocation made another model look cheaper.
    if !BENCH_BUSY.load(Ordering::Relaxed) {
        if let Ok(mut guard) = global_qwen_manager().state.try_lock() {
            if let Some(srv) = guard.as_mut() {
                if matches!(srv.child.try_wait(), Ok(None)) && !(cpu_only(cfg) && srv.using_gpu) {
                    if let Some(m) = Model::ALL.into_iter().find(|m| m.matches(&srv.model_path)) {
                        if find_model(cfg, m).as_ref() == Some(&srv.model_path) {
                            return m;
                        }
                    }
                }
            }
        }
    }
    let free = hw.available_ram_gib();
    let usable = |m| hw.fits_now(m, free) && find_model(cfg, m).is_some();
    Model::from_id(&cfg.get_str(pick_key(cfg), "")).filter(|&m| {
            usable(m) && !hw.is_too_heavy(m, stored_tps(cfg, m))
        })
        // Prefer the strongest installed model that fits this PC comfortably.
        .or_else(|| {
            Model::ALL.into_iter().rev().find(|&m| {
                usable(m) && !hw.is_too_heavy(m, stored_tps(cfg, m))
            })
        })
        // Keep chatting with whatever is already on disk until background reconcile finishes.
        .or_else(|| Model::ALL.into_iter().rev().find(|&m| usable(m)))
        .or_else(|| {
            let rec = hw.recommended();
            if hw.fits_now(rec, free) { Some(rec) }
            else { Model::LIGHT.into_iter().rev().find(|&m| hw.fits_now(m, free)) }
        })
        .unwrap_or_else(|| hw.recommended())
}

fn plan_benchmark(hw: &Hardware, free: Option<f32>, installed: &[Model], offline: bool) -> Vec<Model> {
    let fits = |m: &Model| hw.fits_now(*m, free);
    if offline || hw.budget_pc() {
        let local: Vec<_> = installed.iter().copied().filter(fits).collect();
        if offline || !local.is_empty() || !installed.is_empty() {
            return local;
        }
        // A first benchmark on a small computer needs one download at most.
        return [Model::Gemma1, Model::Lfm1, Model::Qwen06].into_iter().filter(fits).take(1).collect();
    }
    hw.candidates().into_iter().filter(fits).collect()
}

/// Snapshot the download choices before leaving the settings thread.
pub struct BenchmarkPlan {
    pub candidates: Vec<Model>,
    pub downloads: Vec<Model>,
    pub needs_runtime: bool,
}

impl BenchmarkPlan {
    fn new(candidates: Vec<Model>, installed: &[Model], offline: bool, current: bool) -> Self {
        let downloads = candidates.iter().copied()
            .filter(|m| !offline && !installed.contains(m)).collect();
        Self { candidates, downloads, needs_runtime: !offline && !current }
    }

    fn permits(&self, m: Model, installed: bool, current: bool, offline: bool) -> bool {
        if !self.candidates.contains(&m) { return false; }
        if offline { return installed; }
        (installed || self.downloads.contains(&m)) && (current || self.needs_runtime)
    }
}

pub fn benchmark_plan(cfg: &Config) -> BenchmarkPlan {
    let hw = Hardware::for_config(cfg);
    let installed: Vec<_> = Model::ALL.into_iter().filter(|&m| find_model(cfg, m).is_some()).collect();
    let offline = cfg.get_bool("ai.bench_installed_only", false);
    let candidates = plan_benchmark(&hw, hw.available_ram_gib(), &installed, offline);
    BenchmarkPlan::new(candidates, &installed, offline, runtime_current())
}

/// Config key for a benchmark result; ids contain dots, which would nest in the dotted path.
pub fn bench_key(m: Model) -> String {
    format!("ai.bench.{}", m.id().replace('.', "_"))
}

/// Set while the performance test owns the llama-server, so chats don't swap its model.
pub static BENCH_BUSY: AtomicBool = AtomicBool::new(false);
/// Cancel flag and live progress of the running test, so Settings can show and stop it.
pub static BENCH_CANCEL: AtomicBool = AtomicBool::new(false);
pub static BENCH_PROGRESS: Mutex<Option<DownloadProgress>> = Mutex::new(None);
/// Requests currently talking to llama-server; the idle unload waits for them.
static IN_FLIGHT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

struct InFlight;
impl InFlight {
    fn new() -> Self {
        IN_FLIGHT.fetch_add(1, Ordering::SeqCst);
        InFlight
    }
}
impl Drop for InFlight {
    fn drop(&mut self) {
        IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Best quality among fluent results, else the fastest one.
pub fn pick_from_benchmark(results: &[(Model, f64)]) -> Option<Model> {
    results.iter().filter(|r| r.1 >= FLUENT_TPS).map(|r| r.0).max_by_key(|m| *m as u8)
        .or_else(|| results.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|r| r.0))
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
fn physical_memory() -> Option<(u64, u64)> {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe {
        if GlobalMemoryStatusEx(&mut m).is_ok() {
            return Some((m.ullTotalPhys, m.ullAvailPhys));
        }
    }
    None
}

#[cfg(not(target_os = "windows"))]
fn physical_memory() -> Option<(u64, u64)> {
    None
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
    // Some Qwen templates consume the opening marker before streaming.
    s.rsplit("</think>").next().unwrap_or("").trim().to_string()
}

fn checked_reply(raw: &str, compact_qwen: bool) -> Result<String, String> {
    let reply = strip_thinking_tags(raw);
    if compact_qwen {
        // A truncated template can produce a preamble without either tag.
        let start = reply.to_ascii_lowercase();
        if reply.is_empty() || ["okay, let's", "okay, the user", "the user ", "i need to respond",
            "let me think", "we need to ", "der benutzer ", "der nutzer "]
            .iter().any(|marker| start.starts_with(marker)) {
            return Err("Incomplete local response".into());
        }
    }
    Ok(reply)
}

pub fn find_llama_server_exe() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(server) = std::env::var_os("DESKTOPCAT_QA_SERVER") {
        let server = PathBuf::from(server);
        return server.is_file().then_some(server);
    }
    let exe_name = if cfg!(target_os = "windows") { "llama-server.exe" } else { "llama-server" };
    let dir = runtime_dir();
    let cand = dir.join(exe_name);
    if cand.is_file() {
        return Some(cand);
    }
    // Check nested subfolder just in case
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path().join(exe_name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn find_model(cfg: &Config, model: Model) -> Option<PathBuf> {
    let configured = PathBuf::from(cfg.get_str("ai.local_model_path", ""));
    if model.matches(&configured) && configured.is_file() {
        return Some(configured);
    }
    std::fs::read_dir(models_dir()).ok()?.flatten().map(|e| e.path())
        .filter(|p| model.matches(p) && p.is_file()).min()
}

pub fn find_local_gguf(cfg: &Config) -> Option<PathBuf> {
    find_model(cfg, selected_model(cfg))
}

pub fn is_local_ready(cfg: &Config) -> bool {
    find_llama_server_exe().is_some() && find_local_gguf(cfg).is_some()
}

fn local_client(timeout_s: f64) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .try_proxy_from_env(false)
        .redirects(0)
        .timeout_connect(Duration::from_secs(2))
        .timeout(Duration::from_secs_f64(timeout_s.clamp(1.0, 180.0)))
        .build()
}

// -- Win32 Job Object to guarantee llama-server dies if DesktopCat exits/crashes --
#[cfg(target_os = "windows")]
pub(crate) mod job_obj {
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
    mmproj_path: Option<PathBuf>,
    last_used: Instant,
    #[cfg(target_os = "windows")]
    _job: Option<job_obj::JobHandle>,
}

pub struct LocalQwenManager {
    state: Mutex<Option<RunningServer>>,
    pub(crate) start_lock: Mutex<()>,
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
        drop(guard);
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
        if BENCH_BUSY.load(Ordering::Relaxed) || IN_FLIGHT.load(Ordering::SeqCst) > 0 {
            return;
        }
        let expired = {
            let mut guard = self.state.lock().unwrap();
            if let Some(ref srv) = *guard {
                if srv.last_used.elapsed() >= if crate::power::level() == crate::power::Level::Rest { IDLE_UNLOAD / 6 } else { IDLE_UNLOAD } {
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
        mmproj: Option<&Path>,
        port: u16,
        ngl: i64,
        ctx_size: i64,
        load_secs: u64,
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
            .arg("--jinja")
            .arg("--reasoning-budget")
            .arg("0")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if Model::Qwen06.matches(model) || Model::Qwen17.matches(model) {
            cmd.args(["--reasoning", "off"]);
        }
        if let Some(mp) = mmproj {
            cmd.arg("--mmproj").arg(mp);
        }
        if ngl >= 0 {
            cmd.arg("-ngl").arg(ngl.to_string());
        }
        if ngl == 0 {
            // -ngl 0 alone still sends work to a (possibly broken) integrated GPU.
            cmd.arg("--device").arg("none");
        }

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
        let agent = local_client(2.0);
        let deadline = Instant::now() + Duration::from_secs(load_secs);
        while Instant::now() < deadline {
            if let Ok(Some(exit)) = child.try_wait() {
                return Err(format!("llama-server exited early ({exit})"));
            }
            if let Ok(r) = agent.get(&health_url).call() {
                if r.status() == 200 {
                    return Ok(RunningServer {
                        child,
                        port,
                        using_gpu: ngl != 0,
                        model_path: model.to_path_buf(),
                        mmproj_path: mmproj.map(Path::to_path_buf),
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
        if !cfg.get_bool("ai.enabled", true) || !is_local_ready(cfg) {
            return;
        }
        let cfg = cfg.clone();
        std::thread::spawn(move || {
            let _ = self.ensure_started(&cfg);
        });
    }

    fn ensure_started(&self, cfg: &Config) -> Result<u16, String> {
        self.start_model(cfg, selected_model(cfg), false)
    }

    fn start_model(&self, cfg: &Config, want: Model, bench: bool) -> Result<u16, String> {
        let _start_guard = self.start_lock.lock().unwrap();
        if !bench && BENCH_BUSY.load(Ordering::SeqCst) {
            return Err("Leistungstest läuft – gleich bin ich wieder da 🐾".into());
        }
        if !cfg.get_bool("ai.enabled", true) {
            return Err("AI disabled".into());
        }
        let exe = find_llama_server_exe().ok_or_else(|| "llama-server.exe fehlt".to_string())?;
        let model = find_model(cfg, want).ok_or_else(|| format!("{} GGUF missing", want.label()))?;
        ensure_vc_runtime(&exe)?;
        let port = cfg.get_i64("ai.local_port", 18432).clamp(1024, 65535) as u16;
        // ponytail: models that don't fit the GPU let llama.cpp's own auto-fit split the layers (-1 = no -ngl).
        let user_ngl = cfg.get_i64("ai.local_gpu_layers", 99);
        let hw = Hardware::for_config(cfg);
        // Light models run fluently on the CPU, which is safer than a small integrated GPU.
        let ngl = if user_ngl == 0 || hw.vram == 0 || (want.is_light() && !hw.fits_gpu(want)) { 0 } else if hw.fits_gpu(want) { user_ngl } else { -1 };
        let ctx_size = cfg.get_i64("ai.local_ctx_size", 2048);
        let mmproj = if bench { None } else { find_mmproj(want) };
        let load_secs = 45 + (want.download_gb() * 8.0) as u64 + if mmproj.is_some() { 15 } else { 0 };

        let old_srv = {
            let mut guard = self.state.lock().unwrap();
            if let Some(ref mut srv) = *guard {
                if srv.child.try_wait().ok().flatten().is_none()
                    && srv.model_path == model
                    && !(ngl == 0 && srv.using_gpu)
                    && srv.mmproj_path == mmproj
                {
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

        if hw.ram > 0 && !hw.fits_now(want, hw.available_ram_gib()) {
            return Err(crate::dialogs::bi("Zu wenig Speicher frei. Schließe andere Apps oder wähle ein kleineres Modell.",
                "Not enough memory available. Close other apps or choose a smaller model.").into());
        }
        let srv = match Self::spawn_and_wait(&exe, &model, mmproj.as_deref(), port, ngl, ctx_size, load_secs) {
            Ok(s) => s,
            Err(first_err) if ngl != 0 && (Hardware { vram: 0, ..hw }).fits_now(want, hw.available_ram_gib()) => {
                // Retry on pure CPU (-ngl 0) if GPU/Vulkan failed
                Self::spawn_and_wait(&exe, &model, mmproj.as_deref(), port, 0, ctx_size, load_secs)
                    .map_err(|e| format!("{first_err}; CPU-Fallback: {e}"))?
            }
            Err(e) => return Err(e),
        };
        if !cfg.get_bool("ai.enabled", true) || find_model(cfg, want).as_ref() != Some(&srv.model_path) {
            let mut srv = srv;
            let _ = srv.child.kill();
            let _ = srv.child.wait();
            return Err("Model selection changed".into());
        }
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
        on_partial: Option<&mut dyn FnMut(&str)>,
    ) -> Result<String, String> {
        self.send_messages(cfg, messages, timeout_s, max_tokens, on_partial, || true)
    }

    fn send_messages(
        &self,
        cfg: &Config,
        messages: &[Value],
        timeout_s: f64,
        max_tokens: i64,
        mut on_partial: Option<&mut dyn FnMut(&str)>,
        still_allowed: impl FnOnce() -> bool,
    ) -> Result<String, String> {
        let _busy = InFlight::new();
        let port = self.ensure_started(cfg)?;
        let url = format!("http://127.0.0.1:{port}/v1/chat/completions");
        let agent = local_client(timeout_s);
        let model = selected_model(cfg);
        let compact_qwen = matches!(model, Model::Qwen06 | Model::Qwen17);
        let mut payload = json!({
            "model": model.id(),
            "messages": messages,
            "temperature": 0.7,
            "top_p": 0.9,
            // Small models otherwise get stuck repeating one word.
            "repeat_penalty": if model.is_light() { 1.1 } else { 1.0 },
            "max_tokens": max_tokens,
            "stream": on_partial.is_some(),
            "chat_template_kwargs": { "enable_thinking": false }
        });
        if compact_qwen {
            if let Some(last) = payload["messages"].as_array_mut().and_then(|v| v.last_mut()) {
                if let Some(text) = last["content"].as_str() {
                    last["content"] = json!(format!("{text}\n/no_think"));
                }
            }
        }
        // Loading a local model can take seconds. Recheck before any image leaves the UI process.
        if !still_allowed() {
            return Err("Cancelled".into());
        }
        if let Some(cb) = on_partial.as_mut() {
            use std::io::BufRead;
            let resp = agent
                .post(&url)
                .send_json(payload)
                .map_err(|e| format!("Local AI request failed: {e}"))?;
            let mut full = String::new();
            for line in std::io::BufReader::new(resp.into_reader()).lines() {
                let line = line.map_err(|e| format!("Local AI stream failed: {e}"))?;
                let Some(data) = line.strip_prefix("data:") else { continue };
                let data = data.trim();
                if data == "[DONE]" {
                    break;
                }
                let Ok(v) = serde_json::from_str::<Value>(data) else { continue };
                if let Some(t) = v["choices"][0]["delta"]["content"].as_str() {
                    full.push_str(t);
                    if !compact_qwen {
                        cb(&strip_thinking_tags(&full));
                    }
                }
            }
            if let Ok(mut guard) = self.state.lock() {
                if let Some(ref mut srv) = *guard {
                    srv.last_used = Instant::now();
                }
            }
            let reply = checked_reply(&full, compact_qwen)?;
            if compact_qwen {
                cb(&reply);
            }
            return Ok(reply);
        }
        let resp: Value = agent
            .post(&url)
            .send_json(payload)
            .map_err(|e| format!("Local AI request failed: {e}"))?
            .into_json()
            .map_err(|e| format!("Local AI JSON failed: {e}"))?;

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
        checked_reply(content, compact_qwen)
    }

    /// Multimodal local vision request ("Schau mal!") using OpenAI `image_url` data URI.
    pub fn chat_with_image(
        &self,
        cfg: &Config,
        system: &str,
        user_text: &str,
        jpeg_b64: &str,
        timeout_s: f64,
        max_tokens: i64,
        same_profile: impl FnOnce() -> bool,
    ) -> Result<String, String> {
        let model = selected_model(cfg);
        if !model.supports_vision() || find_mmproj(model).is_none() {
            return Err("Vision-Modul (mmproj) fehlt für dieses Modell".into());
        }
        let messages = vec![
            json!({ "role": "system", "content": system }),
            json!({
                "role": "user",
                "content": [
                    { "type": "text", "text": user_text },
                    { "type": "image_url", "image_url": { "url": format!("data:image/jpeg;base64,{jpeg_b64}") } }
                ]
            }),
        ];
        self.send_messages(cfg, &messages, timeout_s, max_tokens, None, || {
            same_profile() && cfg.get_bool("ai.enabled", true) && selected_model(cfg) == model
        })
    }
}

/// Microsoft VC++ runtime (redistributable, copied by build.rs) that llama-server.exe needs.
#[cfg(target_os = "windows")]
const VC_RUNTIME: [(&str, &[u8]); 3] = [
    ("msvcp140.dll", include_bytes!(concat!(env!("OUT_DIR"), "/msvcp140.dll"))),
    ("vcruntime140.dll", include_bytes!(concat!(env!("OUT_DIR"), "/vcruntime140.dll"))),
    ("vcruntime140_1.dll", include_bytes!(concat!(env!("OUT_DIR"), "/vcruntime140_1.dll"))),
];

/// Puts the VC++ runtime next to llama-server.exe unless Windows already has all of it.
#[cfg(target_os = "windows")]
fn ensure_vc_runtime(exe: &Path) -> Result<(), String> {
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("System32");
    if VC_RUNTIME.iter().all(|(name, _)| system.join(name).is_file()) {
        return Ok(());
    }
    write_vc_runtime(exe.parent().ok_or("llama-server folder missing")?)
}

#[cfg(target_os = "windows")]
fn write_vc_runtime(dir: &Path) -> Result<(), String> {
    for (name, bytes) in VC_RUNTIME {
        let dest = dir.join(name);
        if std::fs::metadata(&dest).map_or(true, |m| m.len() != bytes.len() as u64) {
            std::fs::write(&dest, bytes).map_err(|e| format!("{name}: {e}"))?;
        }
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn ensure_vc_runtime(_: &Path) -> Result<(), String> {
    Ok(())
}

static GLOBAL_QWEN: OnceLock<LocalQwenManager> = OnceLock::new();

pub fn global_qwen_manager() -> &'static LocalQwenManager {
    GLOBAL_QWEN.get_or_init(LocalQwenManager::new)
}

/// Speed of one model on this PC: tokens/s for a fixed prompt independent of user data.
pub fn benchmark_model(cfg: &Config, model: Model) -> Result<f64, String> {
    let _busy = InFlight::new();
    let port = global_qwen_manager().start_model(cfg, model, true)?;
    let url = format!("http://127.0.0.1:{port}/v1/chat/completions");
    let payload = json!({
        "model": model.id(),
        "messages": [{"role":"user", "content":"Count from one to twenty in words."}],
        "max_tokens": 64,
        "temperature": 0.0,
        "chat_template_kwargs": {"enable_thinking": false}
    });
    let resp: Value = local_client(180.0).post(&url).send_json(payload)
        .map_err(|e| e.to_string())?.into_json().map_err(|e| e.to_string())?;
    if resp["choices"][0]["message"]["content"].as_str().unwrap_or("").trim().is_empty() {
        return Err("No local response".into());
    }
    resp["timings"]["predicted_per_second"].as_f64().ok_or_else(|| "No timings".into())
}

/// The full performance test: download every model this PC can load, measure each, keep the
/// winner (see `pick_from_benchmark`). Losers are deleted right after their run so disk use peaks
/// at two models. A cancelled run changes nothing. Results land in `ai.bench.*` and `ai.bench_pick`.
pub fn run_full_benchmark(
    cfg: &Config,
    cancel: Arc<AtomicBool>,
    on_progress: impl FnMut(DownloadProgress),
) -> Result<Model, String> {
    run_planned_benchmark(cfg, cancel, on_progress, &benchmark_plan(cfg))
}

pub fn run_planned_benchmark(
    cfg: &Config,
    cancel: Arc<AtomicBool>,
    mut on_progress: impl FnMut(DownloadProgress),
    allowed: &BenchmarkPlan,
) -> Result<Model, String> {
    if BENCH_BUSY.swap(true, Ordering::SeqCst) {
        return Err("Leistungstest läuft bereits".into());
    }
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            global_qwen_manager().stop();
            *BENCH_PROGRESS.lock().unwrap() = None;
            BENCH_BUSY.store(false, Ordering::SeqCst);
        }
    }
    let _done = Done;
    BENCH_CANCEL.store(false, Ordering::SeqCst);
    let cancelled = || cancel.load(Ordering::Relaxed) || BENCH_CANCEL.load(Ordering::Relaxed);
    let mut on_progress = |p: DownloadProgress| {
        *BENCH_PROGRESS.lock().unwrap() = Some(p.clone());
        on_progress(p);
    };
    global_qwen_manager().stop();
    let had: Vec<Model> = Model::ALL.into_iter().filter(|&m| find_model(cfg, m).is_some()).collect();
    // Re-read the manual choice each time: the user may pick a model while the test runs.
    let disposable = |m: Model| Model::from_id(&cfg.get_str("ai.model", "")) != Some(m) && !had.contains(&m);
    let drop_model = |m: Model| {
        if disposable(m) {
            delete_model(cfg, m);
        }
    };
    let offline = cfg.get_bool("ai.bench_installed_only", false);
    let hw = Hardware::for_config(cfg);
    let free = hw.available_ram_gib();
    let candidates: Vec<_> = allowed.candidates.iter().copied().filter(|&m| hw.fits_now(m, free)).collect();
    if candidates.is_empty() {
        return Err(crate::dialogs::bi("Kein passendes Modell oder zu wenig RAM frei.", "No suitable model or too little free RAM.").into());
    }
    if offline && find_llama_server_exe().is_none() {
        return Err(crate::dialogs::bi("Lokale KI-Laufzeit fehlt.", "Local AI runtime missing.").into());
    }
    let mut best: Option<(Model, f64)> = None;
    let mut measured = Vec::new();
    for (i, &m) in candidates.iter().enumerate() {
        if cancelled() {
            break;
        }
        let step = format!("[{}/{}] {}", i + 1, candidates.len(), m.label());
        if !allowed.permits(m, find_model(cfg, m).is_some(), runtime_current(), offline) {
            return Err(crate::dialogs::bi("Dateien haben sich geändert. Prüfe den Download vor einem neuen Test.",
                "Files have changed. Review the download before testing again.").into());
        }
        if find_model(cfg, m).is_none() && free_disk_gb(&models_dir()) < m.download_gb() + 2.0 {
            crate::app::log_line(&format!("benchmark: {} skipped, not enough disk space", m.label()));
            continue;
        }
        let dl_cancel = Arc::new(AtomicBool::new(false));
        let watch = (Arc::clone(&cancel), Arc::clone(&dl_cancel));
        let watcher = std::thread::spawn(move || {
            while !watch.1.load(Ordering::Relaxed) {
                if watch.0.load(Ordering::Relaxed) || BENCH_CANCEL.load(Ordering::Relaxed) {
                    watch.1.store(true, Ordering::Relaxed);
                    return;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        });
        let res = if offline || (!allowed.downloads.contains(&m) && runtime_current()) {
            find_model(cfg, m).ok_or_else(|| "GGUF missing".to_string())
        } else { download_with_plan(cfg, m, Some(allowed), Arc::clone(&dl_cancel), |mut p| {
            p.stage = format!("{step} · {}", p.stage);
            on_progress(p);
        }) };
        let stopped = dl_cancel.swap(true, Ordering::Relaxed);
        let _ = watcher.join();
        if stopped && cancelled() {
            break;
        }
        if let Err(e) = res {
            crate::app::log_line(&format!("benchmark: {} download failed: {e}", m.label()));
            continue;
        }
        on_progress(DownloadProgress { stage: format!("{step} · messe Tempo…"), downloaded: 0, total: 0 });
        let tps = benchmark_model(cfg, m);
        global_qwen_manager().stop();
        match tps {
            Ok(tps) => {
                crate::app::log_line(&format!("benchmark: {} {tps:.1} tok/s", m.label()));
                measured.push((m, tps));
                let winner = pick_from_benchmark(&[best.unwrap_or((m, tps)), (m, tps)]).unwrap();
                if let Some((old, _)) = best.filter(|b| b.0 != winner) {
                    drop_model(old);
                }
                if winner != m {
                    drop_model(m);
                }
                best = Some(if winner == m { (m, tps) } else { best.unwrap() });
            }
            Err(e) => {
                crate::app::log_line(&format!("benchmark: {} failed: {e}", m.label()));
                drop_model(m);
            }
        }
    }
    *BENCH_PROGRESS.lock().unwrap() = None;
    if cancelled() {
        if let Some((m, _)) = best {
            drop_model(m);
        }
        // The user said no: don't restart the multi-GB download on every launch (Settings can still run it).
        cfg.set_bool("ai.bench_cancelled", true);
        cfg.save();
        return Err("Leistungstest abgebrochen".into());
    }
    let (winner, _) = best.ok_or("Kein Modell lief auf diesem PC")?;
    for (m, tps) in measured {
        cfg.set_value(&bench_key_for(cfg, m), json!((tps * 10.0).round() / 10.0));
    }
    cfg.set_str(pick_key(cfg), winner.id());
    cfg.save();
    Ok(winner)
}

#[cfg(target_os = "windows")]
fn free_disk_gb(dir: &Path) -> f32 {
    use windows::core::HSTRING;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let _ = std::fs::create_dir_all(dir);
    let mut free = 0u64;
    unsafe {
        if GetDiskFreeSpaceExW(&HSTRING::from(dir.as_os_str()), Some(&mut free), None, None).is_err() {
            return f32::MAX;
        }
    }
    free as f32 / GIB as f32
}

#[cfg(not(target_os = "windows"))]
fn free_disk_gb(_: &Path) -> f32 {
    f32::MAX
}

/// Existing installations keep their choice. Settings can still run a test manually.
pub(crate) fn offer_first_benchmark(cfg: &Config) -> bool {
    cfg.get_bool("ai.enabled", true)
        && !cfg.get_bool("ai.bench_cancelled", false)
        && cfg.get_str("ai.bench_pick", "").is_empty()
        && !cfg.get_value("ai.bench").is_some_and(|v| v.as_object().is_some_and(|o| !o.is_empty()))
        && !Path::new(&cfg.get_str("ai.local_model_path", "")).is_file()
        && !Model::ALL.into_iter().any(|m| find_model(cfg, m).is_some())
}

pub(crate) fn needs_first_benchmark(cfg: &Config, requested: bool, smoke_test: bool, seasons_only: bool) -> bool {
    requested && !smoke_test && !seasons_only && cfg.get_bool("first_run_done", false) && offer_first_benchmark(cfg)
}

/// Only remove downloads owned by DesktopCat, never models linked from another application.
pub fn managed_download(cfg: &Config, model: Model) -> Option<PathBuf> {
    let file = find_model(cfg, model)?;
    let root = models_dir().canonicalize().ok()?;
    if file.is_symlink() || file.parent()?.canonicalize().ok()? != root {
        return None;
    }
    Some(file)
}

pub fn delete_model(cfg: &Config, model: Model) -> bool {
    managed_download(cfg, model).is_some_and(|p| {
        let ok = std::fs::remove_file(p).is_ok();
        if ok {
            let _ = std::fs::remove_file(mmproj_path(model));
        }
        ok
    })
}

pub fn is_downloaded(cfg: &Config, model: Model) -> bool {
    find_model(cfg, model).is_some()
}

pub fn mmproj_path(model: Model) -> PathBuf {
    models_dir().join(format!("mmproj-{}.gguf", model.id()))
}

pub fn find_mmproj(model: Model) -> Option<PathBuf> {
    if !model.supports_vision() {
        return None;
    }
    let p = mmproj_path(model);
    p.is_file().then_some(p)
}

pub fn is_vision_ready(cfg: &Config) -> bool {
    let m = selected_model(cfg);
    find_llama_server_exe().is_some() && find_model(cfg, m).is_some() && find_mmproj(m).is_some()
}

/// Pure planner over an explicit list of managed installed models (used by `plan_model_reconcile` and tests).
pub fn plan_model_reconcile_for(
    cfg: &Config,
    hw: &Hardware,
    installed: &[Model],
) -> Option<ReconcilePlan> {
    if !cfg.get_bool("ai.enabled", true) {
        return None;
    }
    if cfg.get_str("ai.model", "auto") != "auto" {
        return None;
    }
    if cfg.get_bool("ai.bench_cancelled", false) {
        return None;
    }
    if cfg.get_str("ai.reconciled_catalog", "") == MODEL_CATALOG_VERSION {
        return None;
    }
    let ext = PathBuf::from(cfg.get_str("ai.local_model_path", ""));
    if ext.is_file() {
        let managed_root = models_dir().canonicalize().ok();
        let is_managed = managed_root
            .as_ref()
            .zip(ext.parent().and_then(|p| p.canonicalize().ok()))
            .is_some_and(|(r, p)| *r == p);
        if !is_managed {
            return None;
        }
    }
    let best = hw.recommended();
    let Some(&highest) = installed.iter().max() else {
        return offer_first_benchmark(cfg).then_some(ReconcilePlan::InstallBest(best));
    };
    if hw.is_too_heavy(highest, stored_tps(cfg, highest)) && best != highest {
        return Some(ReconcilePlan::Downgrade {
            from: highest,
            to: best,
        });
    }
    if highest < best && hw.fits_gpu(best) {
        return Some(ReconcilePlan::Upgrade {
            from: highest,
            to: best,
        });
    }
    None
}

/// Checks whether a post-update model reconciliation (auto-downgrade or auto-upgrade) should run.
pub fn plan_model_reconcile(cfg: &Config, hw: &Hardware) -> Option<ReconcilePlan> {
    if hw.budget_pc() || cfg.get_bool("ai.bench_installed_only", false) || cpu_only(cfg) {
        return None;
    }
    let installed: Vec<Model> = Model::ALL
        .into_iter()
        .filter(|&m| managed_download(cfg, m).is_some())
        .collect();
    plan_model_reconcile_for(cfg, hw, &installed)
}

pub fn needs_post_update_reconcile(cfg: &Config, smoke_test: bool, seasons_only: bool) -> bool {
    !smoke_test
        && !seasons_only
        && cfg.get_bool("first_run_done", false)
        && plan_model_reconcile(cfg, &Hardware::for_config(cfg)).is_some()
}

/// Automatically downloads/benchmarks the optimal model for this PC after an update
/// (including downgrading oversized managed GGUFs and deleting them safely).
pub fn reconcile_installed_model(
    cfg: &Config,
    cancel: Arc<AtomicBool>,
    mut on_progress: impl FnMut(DownloadProgress),
) -> Result<Option<(ReconcilePlan, Model)>, String> {
    let hw = Hardware::for_config(cfg);
    let Some(plan) = plan_model_reconcile(cfg, &hw) else {
        cfg.set_str("ai.reconciled_catalog", MODEL_CATALOG_VERSION);
        cfg.save();
        return Ok(None);
    };
    if BENCH_BUSY.swap(true, Ordering::SeqCst) {
        return Err("Leistungstest läuft bereits".into());
    }
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            global_qwen_manager().stop();
            BENCH_BUSY.store(false, Ordering::SeqCst);
        }
    }
    let _done = Done;
    BENCH_CANCEL.store(false, Ordering::SeqCst);
    let cancelled = || cancel.load(Ordering::Relaxed) || BENCH_CANCEL.load(Ordering::Relaxed);
    let mut on_progress = |p: DownloadProgress| {
        *BENCH_PROGRESS.lock().unwrap() = Some(p.clone());
        on_progress(p);
    };
    global_qwen_manager().stop();

    let (target, old_heavy) = match plan {
        ReconcilePlan::Downgrade { from, to } => (to, Some(from)),
        ReconcilePlan::Upgrade { from, to } => (to, Some(from)),
        ReconcilePlan::InstallBest(to) => (to, None),
    };

    // Build fallback sequence starting at `target`, stepping down if actual tok/s is sluggish.
    let mut seq = vec![target];
    for m in [Model::GemmaE4, Model::Qwen4, Model::GemmaE2, Model::Gemma3_4B, Model::Gemma1, Model::Lfm1] {
        if m < target && hw.can_load(m) && !seq.contains(&m) {
            seq.push(m);
        }
    }
    if !seq.contains(&Model::Gemma1) && hw.can_load(Model::Gemma1) {
        seq.push(Model::Gemma1);
    }
    if !seq.contains(&Model::Lfm1) && hw.can_load(Model::Lfm1) {
        seq.push(Model::Lfm1);
    }

    // Free space first when downgrading on a tight disk.
    if matches!(plan, ReconcilePlan::Downgrade { .. }) {
        if let Some(heavy) = old_heavy {
            if find_model(cfg, target).is_none() && free_disk_gb(&models_dir()) < target.download_gb() + 2.0 {
                delete_model(cfg, heavy);
            }
        }
    }

    let mut measured = Vec::new();
    let mut winner: Option<(Model, f64)> = None;
    for (i, &m) in seq.iter().enumerate() {
        if cancelled() {
            break;
        }
        let step = format!("[Opt {}/{}] {}", i + 1, seq.len(), m.label());
        if find_model(cfg, m).is_none() && free_disk_gb(&models_dir()) < m.download_gb() + 1.5 {
            continue;
        }
        let res = download_model(cfg, m, Arc::clone(&cancel), |mut p| {
            p.stage = format!("{step} · {}", p.stage);
            on_progress(p);
        });
        if let Err(e) = res {
            crate::app::log_line(&format!("reconcile: {} download failed: {e}", m.label()));
            continue;
        }
        on_progress(DownloadProgress {
            stage: format!("{step} · messe Tempo…"),
            downloaded: 0,
            total: 0,
        });
        let tps = benchmark_model(cfg, m);
        global_qwen_manager().stop();
        match tps {
            Ok(tps) => {
                crate::app::log_line(&format!("reconcile: {} {tps:.1} tok/s", m.label()));
                measured.push((m, tps));
                cfg.set_value(&bench_key(m), json!((tps * 10.0).round() / 10.0));
                if tps >= FLUENT_TPS || m.is_light() {
                    winner = Some((m, tps));
                    break;
                }
                if winner.as_ref().is_none_or(|(_, bt)| tps > *bt) {
                    winner = Some((m, tps));
                }
            }
            Err(e) => {
                crate::app::log_line(&format!("reconcile: {} failed: {e}", m.label()));
                if Some(m) != old_heavy {
                    delete_model(cfg, m);
                }
            }
        }
    }
    *BENCH_PROGRESS.lock().unwrap() = None;
    if cancelled() {
        return Err("Optimierung abgebrochen".into());
    }
    let (picked, _) = winner.ok_or("Kein passendes Modell lief auf diesem PC")?;
    cfg.set_str("ai.bench_pick", picked.id());
    cfg.set_str("ai.reconciled_catalog", MODEL_CATALOG_VERSION);
    cfg.save();

    // Remove superseded/oversized managed GGUFs (never touches external files or manual choice).
    for m in Model::ALL {
        if m != picked && Model::from_id(&cfg.get_str("ai.model", "")) != Some(m) {
            if measured.iter().any(|(mm, _)| *mm == m)
                || (matches!(plan, ReconcilePlan::Downgrade { from, .. } if from == m))
                || (matches!(plan, ReconcilePlan::Upgrade { from, .. } if from == m && picked > m))
            {
                delete_model(cfg, m);
            }
        }
    }
    Ok(Some((plan, picked)))
}

/// Picks the best vision projector (`mmproj`) GGUF from a HuggingFace repo tree.
pub fn select_hf_mmproj_file(tree_items: &[Value]) -> Option<(String, u64)> {
    let mut best: Option<(u8, String, u64)> = None;
    for item in tree_items {
        if item.get("type").and_then(|t| t.as_str()) != Some("file") {
            continue;
        }
        let path = item.get("path").and_then(|p| p.as_str()).unwrap_or("");
        let low = path.to_lowercase();
        if !low.ends_with(".gguf") || !low.contains("mmproj") {
            continue;
        }
        let prio = if low.contains("bf16") {
            3
        } else if low.contains("f16") {
            2
        } else if low.contains("q8") {
            1
        } else {
            0
        };
        let size = item.get("size").and_then(|s| s.as_u64()).unwrap_or(0);
        if best.as_ref().is_none_or(|(bp, _, _)| prio > *bp) {
            best = Some((prio, path.to_string(), size));
        }
    }
    best.map(|(_, p, s)| (p, s))
}

/// Downloads the optional `mmproj` vision projector for a vision-capable model.
pub fn download_mmproj(
    _cfg: &Config,
    model: Model,
    cancel: Arc<AtomicBool>,
    mut on_progress: impl FnMut(DownloadProgress),
) -> Result<PathBuf, String> {
    if !model.supports_vision() {
        return Err(format!("{} unterstützt kein Vision (mmproj)", model.label()));
    }
    let dest = mmproj_path(model);
    if dest.is_file() {
        return Ok(dest);
    }
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .build();
    let mut chosen: Option<(String, String, u64)> = None;
    for repo in model.repos() {
        let tree_url = format!("https://huggingface.co/api/models/{repo}/tree/main");
        if let Ok(resp) = agent
            .get(&tree_url)
            .set("User-Agent", concat!("DesktopCat/", env!("CARGO_PKG_VERSION")))
            .call()
        {
            if let Ok(tree) = resp.into_json::<Vec<Value>>() {
                if let Some((filename, size)) = select_hf_mmproj_file(&tree) {
                    chosen = Some(((*repo).to_string(), filename, size));
                    break;
                }
            }
        }
    }
    let (repo, filename, expected_size) = chosen
        .ok_or_else(|| format!("Kein Vision-Modul (mmproj) für {} gefunden", model.label()))?;
    let dl_url = format!("https://huggingface.co/{repo}/resolve/main/{filename}");
    stream_to_file(
        &agent,
        &dl_url,
        &dest,
        &format!("Lade Vision-Modul ({})…", model.label()),
        expected_size,
        &cancel,
        &mut on_progress,
    )?;
    global_qwen_manager().stop();
    Ok(dest)
}

/// Resolve the foreground window on the requesting thread, before opening the preview.
/// A lost or ambiguous target must never turn into a screen capture.
#[cfg(target_os = "windows")]
pub(crate) fn capture_active_window(hwnd: windows::Win32::Foundation::HWND) -> Option<(String, Vec<u8>)> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetWindowDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        SRCCOPY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetDesktopWindow, GetForegroundWindow, GetShellWindow, GetWindowRect, GetWindowTextW,
        IsIconic, IsWindowVisible,
    };
    let target = || unsafe {
        if hwnd.0.is_null() || hwnd == GetDesktopWindow() || hwnd == GetShellWindow()
            || hwnd != GetForegroundWindow() || IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool()
        {
            return None;
        }
        let mut r = RECT::default();
        GetWindowRect(hwnd, &mut r).ok()?;
        let mut buf = [0u16; 1024];
        let n = GetWindowTextW(hwnd, &mut buf).max(0) as usize;
        let title = String::from_utf16_lossy(&buf[..n]);
        (!title.trim().is_empty()).then_some((title, r))
    };
    let (title, rect) = target()?;
    let (w, h) = (rect.right.checked_sub(rect.left)?, rect.bottom.checked_sub(rect.top)?);
    if w < 64 || h < 64 || i64::from(w) * i64::from(h) > 16_777_216 {
        return None;
    }
    let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
    unsafe {
        let hdc_src = GetWindowDC(hwnd);
        if hdc_src.0.is_null() {
            return None;
        }
        let hdc_mem = CreateCompatibleDC(hdc_src);
        let hbm = CreateCompatibleBitmap(hdc_src, w, h);
        let old = SelectObject(hdc_mem, hbm);
        let ok = !old.0.is_null() && BitBlt(hdc_mem, 0, 0, w, h, hdc_src, 0, 0, SRCCOPY).is_ok();
        SelectObject(hdc_mem, old);
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let rows = if ok {
            GetDIBits(
                hdc_mem,
                hbm,
                0,
                h as u32,
                Some(bgra.as_mut_ptr() as *mut _),
                &mut bi,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };
        let _ = DeleteObject(hbm);
        let _ = DeleteDC(hdc_mem);
        ReleaseDC(hwnd, hdc_src);
        if rows != h || target()? != (title.clone(), rect) {
            return None;
        }
    }
    let mut rgb = Vec::with_capacity((w as usize) * (h as usize) * 3);
    for px in bgra.chunks_exact(4) {
        rgb.push(px[2]);
        rgb.push(px[1]);
        rgb.push(px[0]);
    }
    let img = image::RgbImage::from_raw(w as u32, h as u32, rgb)?;
    let dyn_img = image::DynamicImage::ImageRgb8(img);
    let max_side = 768u32;
    let scaled = if dyn_img.width() > max_side || dyn_img.height() > max_side {
        dyn_img.resize(max_side, max_side, image::imageops::FilterType::Triangle)
    } else {
        dyn_img
    };
    let mut jpeg = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut jpeg);
    scaled.write_to(&mut cursor, image::ImageFormat::Jpeg).ok()?;
    Some((title, jpeg))
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn capture_active_window(_: ()) -> Option<(String, Vec<u8>)> {
    None
}

pub fn select_llama_zip_asset(assets: &[Value]) -> Option<(String, String)> {
    let pick = |needle: &str| -> Option<(String, String)> {
        for a in assets {
            let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let url = a
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if (name.ends_with(".zip") || name.ends_with(".tar.gz"))
                && name.contains(needle)
                && !url.is_empty()
            {
                return Some((name.to_string(), url.to_string()));
            }
        }
        None
    };
    #[cfg(target_os = "macos")]
    {
        if cfg!(target_arch = "aarch64") {
            return pick("macos-arm64").or_else(|| pick("macos-x64"));
        }
        return pick("macos-x64").or_else(|| pick("macos-arm64"));
    }
    #[cfg(target_os = "linux")]
    {
        return pick("ubuntu-vulkan-x64")
            .or_else(|| pick("ubuntu-x64"))
            .or_else(|| pick("linux-x64"));
    }
    #[cfg(target_os = "windows")]
    {
        pick("win-vulkan-x64").or_else(|| pick("win-cpu-x64"))
    }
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
    None
}

/// Streams `url` to `dest`; a failed or cancelled download never leaves a `.part` behind.
fn stream_to_file(
    agent: &ureq::Agent,
    url: &str,
    dest: &Path,
    stage: &str,
    known_total: u64,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(DownloadProgress),
) -> Result<(), String> {
    let res = stream_to_file_inner(agent, url, dest, stage, known_total, cancel, on_progress);
    if res.is_err() {
        let _ = std::fs::remove_file(dest.with_extension("part"));
    }
    res
}

fn stream_to_file_inner(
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
        .set("User-Agent", concat!("DesktopCat/", env!("CARGO_PKG_VERSION")))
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
    if cancel.load(Ordering::Relaxed) || (known_total != 0 && downloaded != known_total) {
        let _ = std::fs::remove_file(&part);
        return Err("Incomplete download".into());
    }
    std::fs::rename(&part, dest).map_err(|e| format!("Rename failed: {e}"))?;
    Ok(())
}

pub fn download_runtime_and_model(
    cfg: &Config,
    cancel: Arc<AtomicBool>,
    on_progress: impl FnMut(DownloadProgress),
) -> Result<PathBuf, String> {
    download_model(cfg, selected_model(cfg), cancel, on_progress)
}

/// Runtimes from DesktopCat < 7.0 predate Gemma 4 / Qwen 3.5 support: a marker file tells them apart.
const RUNTIME_MARKER: &str = "desktopcat-runtime-7";

fn runtime_current() -> bool {
    find_llama_server_exe().is_some() && runtime_dir().join(RUNTIME_MARKER).is_file()
}

pub fn download_model(
    cfg: &Config,
    want: Model,
    cancel: Arc<AtomicBool>,
    on_progress: impl FnMut(DownloadProgress),
) -> Result<PathBuf, String> {
    download_with_plan(cfg, want, None, cancel, on_progress)
}

fn download_with_plan(
    cfg: &Config,
    want: Model,
    plan: Option<&BenchmarkPlan>,
    cancel: Arc<AtomicBool>,
    mut on_progress: impl FnMut(DownloadProgress),
) -> Result<PathBuf, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        // Per read, not overall: ureq's `.timeout()` covers the whole body, which killed
        // multi-GB model downloads after 2 minutes.
        .timeout_read(Duration::from_secs(60))
        .build();

    // 1. Download llama-server Vulkan zip if missing or too old
    if !runtime_current() {
        if plan.is_some_and(|p| !p.needs_runtime) {
            return Err("KI-Laufzeit fehlt. Bitte Download erneut prüfen.".into());
        }
        global_qwen_manager().stop();
        on_progress(DownloadProgress {
            stage: "Suche llama-server Vulkan-Engine...".to_string(),
            downloaded: 0,
            total: 0,
        });
        let rels: Value = agent
            .get(LLAMA_CPP_RELEASE_API)
            .set("Accept", "application/vnd.github+json")
            .set("User-Agent", concat!("DesktopCat/", env!("CARGO_PKG_VERSION")))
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
            let is_runtime_bin = if cfg!(target_os = "windows") {
                fname_str == "llama-server.exe" || fname_str.ends_with(".dll")
            } else {
                fname_str == "llama-server"
                    || fname_str.ends_with(".dylib")
                    || fname_str.ends_with(".so")
                    || fname_str.contains(".so.")
            };
            if is_runtime_bin {
                let out_path = target_dir.join(fname);
                let mut out_f = std::fs::File::create(&out_path).map_err(|e| format!("Extract create: {e}"))?;
                std::io::copy(&mut entry, &mut out_f).map_err(|e| format!("Extract copy: {e}"))?;
                #[cfg(unix)]
                if fname_str == "llama-server" {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&out_path, std::fs::Permissions::from_mode(0o755));
                }
            }
        }
        let _ = std::fs::remove_file(&zip_path);
        if find_llama_server_exe().is_none() {
            return Err("llama-server.exe wurde im Archiv nicht gefunden".to_string());
        }
        let _ = std::fs::write(runtime_dir().join(RUNTIME_MARKER), &zip_name);
    }

    if let Some(existing) = find_model(cfg, want) {
        return Ok(existing);
    }
    // A runtime update can take minutes. The original model may have been
    // removed in the meantime, without permission to download it again.
    if plan.is_some_and(|p| !p.downloads.contains(&want)) {
        return Err("Modelldatei fehlt. Bitte Download erneut prüfen.".into());
    }
    let quant = DEFAULT_QUANT;
    let repos: Vec<String> = want.repos().iter().map(|r| r.to_string()).collect();

    let mut chosen: Option<(String, String, u64)> = None;
    for repo in &repos {
        let tree_url = format!("https://huggingface.co/api/models/{repo}/tree/main");
        if let Ok(resp) = agent.get(&tree_url).set("User-Agent", concat!("DesktopCat/", env!("CARGO_PKG_VERSION"))).call() {
            if let Ok(tree) = resp.into_json::<Vec<Value>>() {
                if let Some((filename, size)) = select_hf_gguf_file(&tree, quant) {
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
        .filter(|name| want.matches(Path::new(name)))
        .ok_or("Unexpected model filename")?;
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

    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn benchmark_never_expands_a_confirmed_download() {
        use Model::*;
        let plan = BenchmarkPlan::new(vec![Gemma1, Qwen06], &[Gemma1], false, true);
        assert_eq!(plan.downloads, [Qwen06]);
        assert!(plan.permits(Qwen06, false, true, false));
        assert!(!plan.permits(Qwen06, false, false, false));
        assert!(!plan.permits(Qwen06, false, true, true));
        assert!(!plan.permits(Gemma1, false, true, false));
        assert!(!plan.permits(Qwen17, true, true, false));
        let local = BenchmarkPlan::new(vec![Gemma1], &[Gemma1], true, false);
        assert!(!local.needs_runtime && local.downloads.is_empty());
        assert!(local.permits(Gemma1, true, false, true));
    }

    #[test]
    fn low_memory_benchmark_respects_available_ram_and_consent() {
        use Model::*;
        for ram in [4, 8] {
            let hw = Hardware { ram: ram * GIB, vram: 0, threads: 2 };
            assert!(hw.budget_pc());
            assert_eq!(plan_benchmark(&hw, Some(2.5), &[], false), [Gemma1]);
            assert_eq!(plan_benchmark(&hw, Some(1.35), &[], false), [Qwen06]);
            assert!(plan_benchmark(&hw, Some(1.0), &[], false).is_empty());
            assert!(plan_benchmark(&hw, Some(3.0), &[], true).is_empty());
            assert_eq!(plan_benchmark(&hw, Some(1.4), &[Qwen06, Qwen17], true), [Qwen06]);
            assert_eq!(plan_benchmark(&hw, Some(3.0), &[Qwen17], false), [Qwen17]);
            assert!(plan_benchmark(&hw, Some(1.0), &[Gemma1], false).is_empty());
        }
        assert!(Qwen06.matches(Path::new("Qwen3-0.6B-Q4_K_M.gguf")));
        assert!(Qwen17.matches(Path::new("Qwen3-1.7B-Q4_K_M.gguf")));
        assert!(!Qwen17.supports_vision() && !Qwen06.supports_vision());
    }

    #[test]
    #[ignore = "requires DESKTOPCAT_QA_MODELS with four existing GGUFs and DESKTOPCAT_QA_SERVER"]
    fn budget_german_cpu_dialogues() {
        let dir = PathBuf::from(std::env::var_os("DESKTOPCAT_QA_MODELS").unwrap());
        let store = crate::game::test_store("budget_german_cpu");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        cfg.set_bool("ai.enabled", true);
        cfg.set_bool("ai.cpu_only", true);
        cfg.set_bool("ai.bench_installed_only", true);
        cfg.set_value("ai.local_port", json!(std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port()));
        struct Stop;
        impl Drop for Stop {
            fn drop(&mut self) { global_qwen_manager().stop(); }
        }
        let _stop = Stop;
        for model in Model::LIGHT {
            let path = std::fs::read_dir(&dir).unwrap().flatten().map(|f| f.path()).find(|p| model.matches(p)).unwrap();
            cfg.set_str("ai.model", model.id());
            cfg.set_str("ai.local_model_path", &path.to_string_lossy());
            let start = Instant::now();
            let speed = benchmark_model(&cfg, model).unwrap();
            let status = global_qwen_manager().status(&cfg);
            eprintln!("{} {status:?} {speed:.1} tok/s, cold benchmark {:.2}s", model.label(), start.elapsed().as_secs_f32());
            assert_eq!(status, LocalStatus::RunningCpu);
            for prompt in [
                "Luna hat ihren Schal verloren und weint. Tröste sie.",
                "Gib einen Tipp zum Rätsel: Was hat Zähne und beißt nicht? Verrate die Lösung nicht.",
                "Mir ist kalt. Lass uns nach Hause gehen.",
                "Was macht ein Python-Programm, das print(2+3) ausführt?",
            ] {
                let begin = Instant::now();
                let mut first = None;
                let reply = crate::llm::ask_chat(&cfg, "Du bist Kylie, eine freundliche Katze. Antworte in einem kurzen deutschen Satz.",
                    &[], "Gast", prompt, 90.0, Some(&mut |s| {
                        if !s.trim().is_empty() { first.get_or_insert(begin.elapsed()); }
                    })).unwrap();
                assert!(!reply.is_empty() && !reply.contains("<think>") && !reply.contains("</think>"));
                eprintln!("{} ms: {reply}", first.unwrap().as_millis());
            }
            global_qwen_manager().stop();
        }
    }

    #[test]
    fn spare_cleanup_preserves_external_model() {
        let store = crate::game::test_store("qa_external_model");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        let file = store.path.with_file_name("Qwen3.5-9B-qa.gguf");
        std::fs::write(&file, b"external").unwrap();
        cfg.set_str("ai.local_model_path", &file.to_string_lossy());
        assert_eq!(find_model(&cfg, Model::Qwen9), Some(file.clone()));
        assert!(!delete_model(&cfg, Model::Qwen9));
        assert_eq!(std::fs::read(&file).unwrap(), b"external");
    }

    #[test]
    #[ignore = "requires DESKTOPCAT_QA_MODEL and a local llama-server; never downloads"]
    fn local_story_roundtrip() {
        let path = PathBuf::from(std::env::var_os("DESKTOPCAT_QA_MODEL").expect("existing GGUF"));
        let model = Model::ALL.into_iter().find(|m| m.matches(&path)).expect("supported GGUF");
        let store = crate::game::test_store("local_story_roundtrip");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        cfg.set_bool("ai.enabled", true);
        cfg.set_str("ai.model", model.id());
        cfg.set_str("ai.local_model_path", &path.to_string_lossy());
        let port = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
        cfg.set_value("ai.local_port", json!(port));
        let layers = std::env::var("DESKTOPCAT_QA_LAYERS").unwrap_or_else(|_| "20".into()).parse::<u32>().unwrap();
        cfg.set_value("ai.local_gpu_layers", json!(layers));
        assert_eq!(find_local_gguf(&cfg), Some(path));
        let manager = global_qwen_manager();
        struct Stop;
        impl Drop for Stop {
            fn drop(&mut self) { global_qwen_manager().stop(); }
        }
        let _stop = Stop;
        assert_eq!(manager.status(&cfg), LocalStatus::ReadyStopped);
        let start = Instant::now();
        let speed = benchmark_model(&cfg, model).expect("benchmark using existing local files");
        eprintln!("{} {:?}, requested layers {layers}, {:.1} tokens/s, cold benchmark {:.2}s",
            model.label(), manager.status(&cfg), speed, start.elapsed().as_secs_f32());
        assert!(speed.is_finite() && speed > 0.0);
        let prompt = crate::story::prompt("kylie", "erwachsen", "Ich hab dich gehört.", "", false);
        let line = crate::llm::ask_prompt(&cfg, &prompt, 90.0, 90).unwrap();
        eprintln!("Story: {line}");
        let st = crate::story::Story::new(&store, "main");
        let accepted = crate::story::dialogue::variant_allowed(&st, &line);
        let mut partials = Vec::new();
        let answer = crate::llm::ask_chat(&cfg, "Du bist Kylie. Antworte in einem kurzen deutschen Satz.", &[],
            "Gast", "Hallo Kylie! Was möchtest du spielen?", 90.0, Some(&mut |s| partials.push(s.to_string()))).unwrap();
        eprintln!("Chat ({} chunks): {answer}", partials.len());
        assert!(!answer.trim().is_empty() && !answer.contains("<think>"));
        assert_eq!(partials.last(), Some(&answer));
        assert!(accepted && !line.contains("Hälfte"), "story variant unsuitable: {line}");
        cfg.set_bool("ai.enabled", false);
        assert!(crate::llm::ask_prompt(&cfg, "disabled", 1.0, 1).is_err());
        manager.stop();
        assert_eq!(manager.status(&cfg), LocalStatus::ReadyStopped);
    }

    #[test]
    fn first_benchmark_requires_explicit_completed_onboarding() {
        let store = crate::game::test_store("ai_consent");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        let requested = || needs_first_benchmark(&cfg, true, false, false);
        assert!(!crate::dialogs::onboarding::OnboardingState::from_cfg(&cfg).benchmark);
        assert!(!requested());
        cfg.set_bool("first_run_done", true);
        assert!(!needs_first_benchmark(&cfg, false, false, false));
        assert!(!needs_first_benchmark(&cfg, true, true, false));
        assert!(!needs_first_benchmark(&cfg, true, false, true));
        // A developer's existing local model also suppresses this prompt.
        assert_eq!(requested(), !Model::ALL.into_iter().any(|m| is_downloaded(&cfg, m)));
        cfg.set_bool("ai.enabled", false);
        assert!(!requested());
        cfg.set_bool("ai.enabled", true);
        cfg.set_bool("ai.bench_cancelled", true);
        assert!(!requested());
        cfg.set_bool("ai.bench_cancelled", false);
        cfg.set_str("ai.local_model_path", &store.path.to_string_lossy());
        assert!(!requested());
        cfg.set_str("ai.local_model_path", "");
        cfg.set_str("ai.bench_pick", Model::Gemma12.id());
        assert!(!requested());
        assert_eq!(cfg.get_str("ai.bench_pick", ""), Model::Gemma12.id());
    }

    #[test]
    fn hardware_and_explicit_choice_are_independent() {
        let hw = |v: u64, r: u64| Hardware { vram: v * GIB, ram: r * GIB, threads: 8 };
        assert_eq!(hw(8, 16).recommended(), Model::Gemma12);
        assert_eq!(hw(6, 16).recommended(), Model::GemmaE4);
        assert_eq!(hw(4, 16).recommended(), Model::Qwen4);
        assert_eq!(hw(24, 32).recommended(), Model::Gemma31);
        assert_eq!(hw(8, 8).recommended(), Model::Qwen4);
        // Candidates stay capped (<= 5).
        assert!(hw(8, 32).candidates().len() <= 5);
        assert!(hw(8, 32).candidates().contains(&Model::Gemma12));
        assert!(!hw(4, 8).candidates().contains(&Model::Gemma12));
        let path = std::env::temp_dir().join(format!("dc_models_{}.json", std::process::id()));
        let cfg = Config::load(&path);
        for model in Model::ALL {
            cfg.set_str("ai.model", model.id());
            assert_eq!(selected_model(&cfg), model);
        }
        cfg.set_str("ai.model", "auto");
        cfg.set_str("ai.bench_pick", Model::Gemma26.id());
        // A pick whose file is gone is not trusted (falls back to hardware/on-disk choice).
        assert_ne!(selected_model(&cfg), Model::Gemma26);
        // Weak laptops: no model that does not fit, neither with 4 nor 8 GB RAM.
        assert!(hw(0, 2).candidates().is_empty());
        for weak in [hw(1, 4), hw(0, 8)] {
            assert_eq!(weak.candidates(), Model::LIGHT.to_vec());
            assert_eq!(weak.recommended(), Model::Gemma1);
        }
        assert_eq!(hw(0, 16).recommended(), Model::Qwen4);
        assert!(hw(0, 16).candidates().contains(&Model::Gemma1));
        assert!(!hw(8, 16).candidates().iter().any(|m| m.is_light()));

        // All IDs are unique and match their GGUF filenames without cross-matching.
        let mut ids = std::collections::HashSet::new();
        for m in Model::ALL {
            assert!(ids.insert(m.id()), "duplicate model id: {}", m.id());
            assert!(m.matches(Path::new(&format!("{}-it-Q4_K_M.gguf", m.id()))));
            assert!(!m.matches(Path::new(&format!("mmproj-{}-it-Q4_K_M.gguf", m.id()))));
        }
        assert_eq!(Model::ALL.len(), 16);
        assert!(Model::Gemma3_4B.matches(Path::new("gemma-3-4b-it-Q4_K_M.gguf")));
        assert!(Model::Gemma3nE2.matches(Path::new("gemma-3n-E2B-it-Q4_K_M.gguf")));
        assert!(Model::Gemma3nE4.matches(Path::new("gemma-3n-E4B-it-Q4_K_M.gguf")));
        assert!(Model::Gemma3_12B.matches(Path::new("gemma-3-12b-it-Q4_K_M.gguf")));
        assert!(Model::Gemma3_27B.matches(Path::new("gemma-3-27b-it-Q4_K_M.gguf")));
        assert!(Model::Gemma1.matches(Path::new("gemma-3-1b-it-Q4_K_M.gguf")));
        assert!(Model::Lfm1.matches(Path::new("LFM2.5-1.2B-Instruct-Q4_K_M.gguf")));
        assert!(Model::GemmaE4.matches(Path::new("gemma-4-E4B-it-Q4_K_M.gguf")));
        assert!(Model::Gemma26.matches(Path::new("gemma-4-26B-A4B-it-UD-Q4_K_M.gguf")));
        assert!(!Model::Gemma3_4B.matches(Path::new("gemma-3-12b-it-Q4_K_M.gguf")));
        assert!(!Model::GemmaE4.matches(Path::new("mmproj-gemma-4-E4B-it-Q4_K_M.gguf")));
        assert!(!Model::Qwen4.matches(Path::new("Qwen3.5-9B-Q4_K_M.gguf")));
        assert!(!Model::Gemma12.matches(Path::new("gemma-4-12bx-Q4_K_M.gguf")));
        assert!(Model::Gemma3_4B.supports_vision());
        assert!(Model::GemmaE4.supports_vision());
        assert!(!Model::Gemma1.supports_vision());
        assert!(!Model::Qwen4.supports_vision());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn post_update_reconcile_downgrades_heavy_and_respects_manual_choice() {
        let hw = |v: u64, r: u64| Hardware { vram: v * GIB, ram: r * GIB, threads: 8 };
        // Weak PC (8 GiB RAM, 0 VRAM) cannot hold Qwen4 or Gemma12 -> too heavy.
        assert!(hw(0, 8).is_too_heavy(Model::Qwen4, None));
        assert!(hw(0, 8).is_too_heavy(Model::Gemma12, None));
        assert!(!hw(0, 8).is_too_heavy(Model::Gemma1, None));
        // Strong PC with sluggish measured TPS downgrades, while fluent MoE stays.
        assert!(hw(8, 32).is_too_heavy(Model::Gemma31, Some(5.0)));
        assert!(!hw(8, 32).is_too_heavy(Model::Gemma26, Some(18.0)));

        let store = crate::game::test_store("reconcile_plan");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        cfg.set_bool("ai.enabled", true);
        cfg.set_str("ai.model", "auto");
        cfg.set_str("ai.reconciled_catalog", "");

        let plan_weak = plan_model_reconcile_for(&cfg, &hw(0, 8), &[Model::Qwen4]);
        assert_eq!(plan_weak, Some(ReconcilePlan::Downgrade { from: Model::Qwen4, to: Model::Gemma1 }));

        let plan_strong = plan_model_reconcile_for(&cfg, &hw(12, 32), &[Model::Qwen4]);
        assert_eq!(plan_strong, Some(ReconcilePlan::Upgrade { from: Model::Qwen4, to: Model::Gemma12 }));

        // Manual choice is NEVER overridden.
        cfg.set_str("ai.model", Model::Qwen4.id());
        assert_eq!(plan_model_reconcile_for(&cfg, &hw(0, 8), &[Model::Qwen4]), None);

        // Already reconciled for this catalog version -> no re-run.
        cfg.set_str("ai.model", "auto");
        cfg.set_str("ai.reconciled_catalog", MODEL_CATALOG_VERSION);
        assert_eq!(plan_model_reconcile_for(&cfg, &hw(0, 8), &[Model::Qwen4]), None);
    }

    #[test]
    fn mmproj_selector_prefers_bf16_and_ignores_text_weights() {
        let tree = vec![
            json!({"type": "file", "path": "gemma-3-4b-it-Q4_K_M.gguf", "size": 2500000000u64}),
            json!({"type": "file", "path": "mmproj-Q8_0.gguf", "size": 500000000u64}),
            json!({"type": "file", "path": "mmproj-F16.gguf", "size": 800000000u64}),
            json!({"type": "file", "path": "mmproj-BF16.gguf", "size": 850000000u64}),
        ];
        assert_eq!(select_hf_mmproj_file(&tree).unwrap().0, "mmproj-BF16.gguf");
        assert!(select_hf_mmproj_file(&tree[..1]).is_none());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn vc_runtime_is_written_and_loadable() {
        let store = crate::game::test_store("vc_runtime");
        let dir = store.path.with_file_name("vc_runtime");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("msvcp140.dll"), b"cut off").unwrap();
        write_vc_runtime(&dir).unwrap();
        for (name, bytes) in VC_RUNTIME {
            assert!(bytes.starts_with(b"MZ"));
            assert_eq!(std::fs::read(dir.join(name)).unwrap(), bytes);
        }
    }

    #[test]
    fn benchmark_prefers_best_fluent_model() {
        use Model::*;
        assert_eq!(pick_from_benchmark(&[(Qwen4, 60.0), (Qwen9, 30.0), (Gemma26, 14.0), (Gemma31, 4.0)]), Some(Gemma26));
        assert_eq!(pick_from_benchmark(&[(Qwen4, 8.0), (GemmaE2, 9.5)]), Some(GemmaE2));
        assert_eq!(pick_from_benchmark(&[]), None);
    }

    #[test]
    fn strip_thinking_tags_handles_closed_and_unclosed() {
        assert!(checked_reply("Okay, let's think", true).is_err());
        assert_eq!(checked_reply("prefill</think>Hallo!", true).unwrap(), "Hallo!");
        assert_eq!(
            strip_thinking_tags("<think>internal reasoning</think>Miau! Ich mag Tee."),
            "Miau! Ich mag Tee."
        );
        assert_eq!(strip_thinking_tags("Hallo!<think>cut off"), "Hallo!");
        assert_eq!(strip_thinking_tags("prefill</think>\nHallo!"), "Hallo!");
        assert_eq!(strip_thinking_tags("  Schnurr~  "), "Schnurr~");
    }

    #[test]
    fn asset_matchers_pick_vulkan_and_q4_k_m() {
        #[cfg(target_os = "windows")]
        {
            let llama_assets = vec![
                json!({"name": "llama-b1234-bin-win-cpu-x64.zip", "browser_download_url": "https://x/cpu.zip"}),
                json!({"name": "llama-b1234-bin-win-vulkan-x64.zip", "browser_download_url": "https://x/vk.zip"}),
            ];
            assert_eq!(
                select_llama_zip_asset(&llama_assets).unwrap().0,
                "llama-b1234-bin-win-vulkan-x64.zip"
            );
        }
        #[cfg(target_os = "macos")]
        {
            let llama_assets = vec![
                json!({"name": "llama-b1234-bin-macos-arm64.zip", "browser_download_url": "https://x/mac.zip"}),
                json!({"name": "llama-b1234-bin-macos-x64.zip", "browser_download_url": "https://x/macx64.zip"}),
            ];
            assert!(select_llama_zip_asset(&llama_assets).unwrap().0.contains("macos-"));
        }
        #[cfg(target_os = "linux")]
        {
            let llama_assets = vec![
                json!({"name": "llama-b1234-bin-ubuntu-x64.zip", "browser_download_url": "https://x/lin.zip"}),
                json!({"name": "llama-b1234-bin-ubuntu-vulkan-x64.zip", "browser_download_url": "https://x/linvk.zip"}),
            ];
            assert_eq!(
                select_llama_zip_asset(&llama_assets).unwrap().0,
                "llama-b1234-bin-ubuntu-vulkan-x64.zip"
            );
        }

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
