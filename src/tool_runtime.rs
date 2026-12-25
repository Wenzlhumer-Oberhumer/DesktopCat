//! Local Python helpers. Discovery, installation and running a reviewed source are
//! three distinct actions. No shell, pip, project scripts or model-chosen packages.
use crate::dialogs::bi;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const REACT: &str = "react-18.3.1";
const UI: [(&str, &str); 3] = [
    ("index.html", include_str!("tool_runtime/index.html")),
    ("app.js", include_str!("tool_runtime/app.js")),
    ("server.py", include_str!("tool_runtime/server.py")),
];

fn fail(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn command(path: &Path) -> Command {
    let mut cmd = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.stdin(Stdio::null()).env_remove("NODE_OPTIONS").env_remove("NODE_PATH");
    cmd
}

// Check the common installer destinations too. The current process may have
// inherited PATH before WinGet installed the requested runtime.
fn runtime(python: bool) -> Option<(PathBuf, String)> {
    let mut dirs = Vec::new();
    for base in ["LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)"] {
        let Some(path) = std::env::var_os(base).map(PathBuf::from) else { continue };
        if python {
            for minor in (9..=15).rev() {
                dirs.push(path.join(format!("Programs/Python/Python3{minor}")));
                dirs.push(path.join(format!("Python3{minor}")));
            }
        } else {
            dirs.push(path.join("nodejs"));
        }
    }
    dirs.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    let names: &[&str] = if python { &["python.exe", "python3.exe"] } else { &["node.exe"] };
    for dir in dirs {
        // Avoid launching Store placeholders or resolving a binary relative to a project.
        if !dir.is_absolute() || dir.ends_with("WindowsApps") { continue; }
        for name in names {
            let exe = dir.join(name);
            if !exe.is_file() || (!python && !dir.join("node_modules/npm/bin/npm-cli.js").is_file()) { continue; }
            let mut cmd = command(&exe);
            if python { cmd.args(["-I", "-S", "-B", "-V"]); } else { cmd.arg("--version"); }
            let Ok(out) = cmd.current_dir(&dir).output() else { continue };
            let version = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let supported = if python {
                version.strip_prefix("Python 3.").and_then(|v| v.split('.').next()?.parse::<u32>().ok()).is_some_and(|n| n >= 9)
            } else {
                version.starts_with('v')
            };
            if out.status.success() && supported {
                return Some((exe, version));
            }
        }
    }
    None
}

fn react_cache() -> PathBuf {
    crate::paths::data_dir().join("runtime").join(REACT)
}

fn read_limited(file: &Path, max: usize) -> Result<String, String> {
    let meta = fs::symlink_metadata(file).map_err(fail)?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > max as u64 {
        return Err(format!("{} {}", bi("Ungültige Datei", "Invalid file"), file.display()));
    }
    let mut text = String::new();
    fs::File::open(file).map_err(fail)?.take(max as u64 + 1).read_to_string(&mut text).map_err(fail)?;
    if text.len() > max { return Err(bi("Datei zu groß.", "File too large.").into()); }
    Ok(text)
}

fn react_sources(base: &Path) -> Result<[String; 2], String> {
    Ok([
        read_limited(&base.join("node_modules/react/umd/react.production.min.js"), 512_000)?,
        read_limited(&base.join("node_modules/react-dom/umd/react-dom.production.min.js"), 512_000)?,
    ])
}

fn python() -> Result<(PathBuf, String), String> {
    runtime(true).ok_or_else(|| bi("Python 3 ab 3.9 fehlt.", "Python 3.9 or later is missing.").into())
}

pub(crate) fn probe(react: bool) -> Result<String, String> {
    let (_, mut label) = python()?;
    if react {
        react_sources(&react_cache()).map_err(|_| bi("React 18.3.1 fehlt. Einrichtung benötigt Node.js und npm.", "React 18.3.1 is missing. Setup requires Node.js and npm."))?;
        label.push_str(" · React 18.3.1");
    }
    Ok(label)
}

fn winget(package: &str) -> Result<(), String> {
    let missing = bi("WinGet fehlt. Bitte den App-Installer von Microsoft installieren.", "WinGet is missing. Install Microsoft's App Installer.");
    let base = std::env::var_os("LOCALAPPDATA").ok_or(missing)?;
    let exe = PathBuf::from(base).join("Microsoft/WindowsApps/winget.exe");
    let status = command(&exe).args(["install", "--source", "winget", "--id", package, "--exact", "--no-upgrade", "--silent",
        "--accept-source-agreements", "--accept-package-agreements", "--disable-interactivity"]).status().map_err(|_| missing)?;
    if !status.success() { return Err(format!("WinGet · {package} · {status}")); }
    Ok(())
}

fn setup_react() -> Result<(), String> {
    if runtime(false).is_none() {
        winget("OpenJS.NodeJS.LTS")?;
    }
    let (node, _) = runtime(false).ok_or_else(|| bi("Node.js mit npm fehlt. Bitte DesktopCat neu starten.", "Node.js with npm not found. Restart DesktopCat."))?;
    let cli = node.with_file_name("node_modules/npm/bin/npm-cli.js");
    let dest = react_cache();
    let root = dest.parent().unwrap();
    fs::create_dir_all(root).map_err(fail)?;
    // Install only in a fresh directory, never in the generated project.
    let staging = root.join(format!("react-install-{:016x}", rand::random::<u64>()));
    fs::create_dir(&staging).map_err(fail)?;
    fs::write(staging.join("package.json"), r#"{"name":"desktopcat-tool-ui","private":true}"#).map_err(fail)?;
    let status = command(&node).arg(cli).current_dir(&staging)
        .args(["install", "--ignore-scripts", "--no-audit", "--no-fund", "--no-bin-links", "--no-global", "--save-exact",
            "--registry=https://registry.npmjs.org/", "--cache", "./.cache", "react@18.3.1", "react-dom@18.3.1"])
        .status().map_err(fail)?;
    if !status.success() { return Err(format!("npm · {status}")); }
    react_sources(&staging)?;
    if dest.exists() { fs::rename(&dest, root.join(format!("react-backup-{:016x}", rand::random::<u64>()))).map_err(fail)?; }
    fs::rename(staging, dest).map_err(fail)
}

/// Called only from the separate installation confirmation.
pub(crate) fn install(react: bool) -> Result<String, String> {
    if crate::paths::is_test_mode() {
        return Err(bi("Installation im Testmodus deaktiviert.", "Installation disabled in test mode.").into());
    }
    if runtime(true).is_none() { winget("Python.Python.3.13")?; }
    python()?;
    if react && react_sources(&react_cache()).is_err() { setup_react()?; }
    probe(react)
}

pub(crate) fn write_react_template(dir: &Path) -> Result<(), String> {
    for (name, text) in UI {
        fs::File::create_new(dir.join(name)).and_then(|mut f| f.write_all(text.as_bytes())).map_err(fail)?;
    }
    Ok(())
}

fn validate(root: &Path, dir: &Path, react: bool, approved: &str) -> Result<(), String> {
    let changed = bi("Projekt geändert. Bitte erneut prüfen.", "Project changed. Review it again.");
    let target = dir.canonicalize().map_err(fail)?;
    if dir.parent() != Some(root) || target.parent() != Some(root.canonicalize().map_err(fail)?.as_path())
        || target.file_name() != dir.file_name() || !dir.file_name().unwrap_or_default().to_string_lossy().starts_with("tool-")
        || read_limited(&dir.join("main.py"), 512_000)? != approved {
        return Err(changed.into());
    }
    if react {
        for (name, text) in UI {
            let saved = read_limited(&dir.join(name), 65_536)?.replace("\r\n", "\n");
            if saved == text.replace("\r\n", "\n") { continue; }
            // 7.1 saved a copy of the old form. Accept only that exact legacy
            // template, and always serve the current embedded form from memory.
            use sha2::{Digest, Sha256};
            if name != "app.js" || format!("{:x}", Sha256::digest(saved.as_bytes()))
                != "ac57502049908a416fcb55846438afed3deea6da08588b9d575ef9c5e56790cd" {
                return Err(changed.into());
            }
        }
    }
    Ok(())
}

const OUT_LIMIT: usize = 32 * 1024;
type Output = Arc<Mutex<Vec<u8>>>;

// Keep draining even when the display limit is reached, so a verbose script
// cannot fill its pipe and block the application.
fn drain(mut pipe: impl Read + Send + 'static, log: Output) {
    thread::spawn(move || {
        let mut buf = [0; 4096];
        while let Ok(n) = pipe.read(&mut buf) {
            if n == 0 { break; }
            let mut out = log.lock().unwrap();
            let len = n.min(OUT_LIMIT.saturating_sub(out.len()));
            out.extend_from_slice(&buf[..len]);
        }
    });
}

pub(crate) struct RunningTool {
    pub url: Option<String>,
    process: Child,
    output: Output,
    exited: Option<Instant>,
    #[cfg(windows)]
    _job: Option<crate::local_llm::job_obj::JobHandle>,
}

impl RunningTool {
    pub(crate) fn poll(&mut self) -> Option<String> {
        let status = match self.process.try_wait() {
            Ok(Some(status)) => status,
            Ok(None) => return None,
            Err(err) => return Some(err.to_string()),
        };
        #[cfg(windows)]
        self._job.take();
        // A fast process may have exited before the reader copied its final
        // bytes. Don't block the UI if a grandchild inherited the stdout pipe.
        if Arc::strong_count(&self.output) > 1 && self.exited.get_or_insert_with(Instant::now).elapsed() < Duration::from_secs(2) {
            return None;
        }
        let out = self.output.lock().unwrap();
        let tail = if out.len() == OUT_LIMIT { bi("… Ausgabe gekürzt", "… Output truncated") } else { "" };
        Some(format!("{status}\n{}{tail}", String::from_utf8_lossy(&out)))
    }
}

impl Drop for RunningTool {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// Never called by probe or generation. stdin carries only the reviewed text
/// and our fixed resources. No project files are imported as dependencies.
pub(crate) fn run(dir: &Path, react: bool, approved: &str) -> Result<RunningTool, String> {
    validate(&crate::paths::data_dir().join("python-tools"), dir, react, approved)?;
    let (python, _) = python()?;
    let assets = if react { Some(react_sources(&react_cache())?) } else { None };
    start(&python, dir, approved, assets)
}

fn start(exe: &Path, dir: &Path, approved: &str, assets: Option<[String; 2]>) -> Result<RunningTool, String> {
    let mut payload = serde_json::json!({"source": approved});
    let key = format!("{:032x}", rand::random::<u128>());
    if let Some([react, dom]) = assets {
        let html = UI[0].1.replace("lang=\"de\"", bi("lang=\"de\"", "lang=\"en\""));
        payload["key"] = serde_json::json!(key);
        payload["pages"] = serde_json::json!({"/": html, "/app.js": UI[1].1, "/react.js": react, "/react-dom.js": dom});
    }
    let mut child = command(exe)
        .args(["-I", "-S", "-B", "-u", "-X", "utf8", "-c", UI[2].1])
        .current_dir(dir)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().map_err(fail)?;
    #[cfg(windows)]
    let job = crate::local_llm::job_obj::JobHandle::new_kill_on_close();
    #[cfg(windows)]
    if let Some(h) = &job { h.assign_child(&child); }
    let log = Output::default();
    drain(child.stderr.take().unwrap(), log.clone());
    let mut stdout = child.stdout.take().unwrap();
    let mut tool = RunningTool {
        url: None, process: child, output: log.clone(), exited: None,
        #[cfg(windows)]
        _job: job,
    };
    let (tx, rx) = std::sync::mpsc::channel();
    if payload.get("pages").is_some() {
        thread::spawn(move || {
            let mut line = Vec::new();
            for byte in (&mut stdout).bytes().take(7) {
                match byte {
                    Ok(b'\n') | Err(_) => break,
                    Ok(c) => line.push(c),
                }
            }
            let _ = tx.send(String::from_utf8_lossy(&line).trim().parse::<u16>());
            drain(stdout, log);
        });
    } else {
        drain(stdout, log);
    }
    let data = serde_json::to_vec(&payload).map_err(fail)?;
    tool.process.stdin.take().unwrap().write_all(&data).map_err(fail)?;
    if payload.get("pages").is_some() {
        let port = rx.recv_timeout(Duration::from_secs(8)).ok().and_then(Result::ok)
            .ok_or_else(|| format!("{}\n{}", bi("API konnte nicht starten.", "API did not start."), String::from_utf8_lossy(&tool.output.lock().unwrap())))?;
        tool.url = Some(format!("http://127.0.0.1:{port}/#{key}"));
    }
    Ok(tool)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dc-tool-{:016x}", rand::random::<u64>())).join("tool-0001");
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reviewed_files_are_exact_and_install_is_disabled_in_tests() {
        let dir = project();
        let root = dir.parent().unwrap();
        let source = "print('hello')\n";
        fs::write(dir.join("main.py"), source).unwrap();
        assert!(validate(root, &dir, false, source).is_ok());
        assert!(validate(root, &dir, false, "print('changed')").is_err());
        assert!(validate(&dir, &dir, false, source).is_err());
        write_react_template(&dir).unwrap();
        assert!(validate(root, &dir, true, source).is_ok());
        fs::write(dir.join("app.js"), "modified").unwrap();
        assert!(validate(root, &dir, true, source).is_err());
        assert!(write_react_template(&dir).is_err());
        assert_eq!(fs::read_to_string(dir.join("app.js")).unwrap(), "modified");
        assert!(install(true).is_err());
        assert!(install(false).is_err());
    }

    #[test]
    #[ignore = "requires an existing Python installation; uses only fixed fixtures and loopback"]
    fn local_python_output_and_react_api() {
        let (exe, _) = python().unwrap();
        let dir = project();
        let mut tool = start(&exe, &dir, "print('🌱 Erfolg')", None).unwrap();
        let until = Instant::now() + Duration::from_secs(8);
        loop {
            if let Some(output) = tool.poll() {
                assert!(output.contains("🌱 Erfolg"), "{output}");
                break;
            }
            assert!(Instant::now() < until);
            thread::sleep(Duration::from_millis(10));
        }
        let server = start(&exe, &dir, "def handle(data): return {'result': data['x'] + 1}", Some(["test".into(), "test".into()])).unwrap();
        let url = server.url.clone().unwrap();
        let (origin, key) = url.split_once("/#").unwrap();
        assert!(origin.starts_with("http://127.0.0.1:"));
        let client = ureq::AgentBuilder::new().timeout(Duration::from_secs(4)).build();
        let page = client.get(origin).call().unwrap().into_string().unwrap();
        assert!(page.contains("/app.js") && !page.contains(key));
        assert!(matches!(client.get(&format!("{origin}/main.py")).call(), Err(ureq::Error::Status(404, _))));
        let post = |site: &str, value: &str| client.post(&format!("{origin}/api"))
            .set("Origin", site).set("X-DesktopCat", value).send_json(serde_json::json!({"x": 17}));
        assert!(matches!(post("https://example.invalid", key), Err(ureq::Error::Status(403, _))));
        assert!(matches!(post(origin, "wrong"), Err(ureq::Error::Status(403, _))));
        let result: serde_json::Value = post(origin, key).unwrap().into_json().unwrap();
        assert_eq!(result["result"], 18);
        drop(server);
        assert!(client.get(origin).call().is_err());
    }
}
