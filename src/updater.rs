use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::version::{UPDATE_REPO, VERSION};

pub const TRUSTED_PREFIXES: &[&str] = &[
    "https://github.com/",
    "https://objects.githubusercontent.com/",
];

#[derive(Debug, Clone)]
pub enum UpdateCheckResult {
    UpToDate { version: String },
    Available {
        version: String,
        notes: String,
        setup_url: String,
        sha_url: String,
        /// Binary patches from exactly this version (#25); empty = full setup only.
        patches: Vec<DeltaPatch>,
    },
    Error { error: String },
}

/// One bsdiff patch for an installed exe: `exe` (file name in the install dir) → new version.
#[derive(Debug, Clone)]
pub struct DeltaPatch {
    pub exe: String,
    pub patch_url: String,
    pub sha_url: String,
}

/// Release asset prefixes of the two exes, keyed by their installed file name.
const DELTA_EXES: &[(&str, &str)] = &[
    ("DesktopCat.exe", "DesktopCat-Cat+Seasons"),
    ("DesktopCat-SeasonsOnly.exe", "DesktopCat-SeasonsOnly"),
];

/// Patch asset name built by build.ps1: `<prefix>-<from>-to-<to>.patch`.
pub fn patch_asset_name(prefix: &str, from: &str, to: &str) -> String {
    format!("{prefix}-{from}-to-{to}.patch")
}

fn find_patches(assets: &[Value], new_version: &str) -> Vec<DeltaPatch> {
    let url_of = |name: &str| {
        assets
            .iter()
            .find(|a| a.get("name").and_then(|v| v.as_str()) == Some(name))
            .and_then(|a| a.get("browser_download_url").and_then(|v| v.as_str()))
            .map(str::to_string)
    };
    DELTA_EXES
        .iter()
        .filter_map(|(exe, prefix)| {
            let patch_url = url_of(&patch_asset_name(prefix, VERSION, new_version))?;
            let sha_url = url_of(&format!("{prefix}-{new_version}.exe.sha256"))?;
            Some(DeltaPatch { exe: exe.to_string(), patch_url, sha_url })
        })
        .collect()
}

fn fetch(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, String> {
    if !is_trusted_url(url) {
        return Err(format!("URL nicht vertrauenswuerdig: {url}"));
    }
    let mut buf = Vec::new();
    agent
        .get(url)
        .set("User-Agent", &format!("DesktopCat/{VERSION}"))
        .call()
        .map_err(|e| format!("Download fehlgeschlagen: {e}"))?
        .into_reader()
        .take(256 * 1024 * 1024)
        .read_to_end(&mut buf)
        .map_err(|e| format!("Download fehlgeschlagen: {e}"))?;
    Ok(buf)
}

fn sha256_hex(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

/// Applies a bsdiff patch and checks the result against the published SHA-256.
pub fn patch_bytes(old: &[u8], patch: &[u8], expected_sha: &str) -> Result<Vec<u8>, String> {
    let mut new = Vec::new();
    qbsdiff::Bspatch::new(patch)
        .and_then(|p| p.apply(old, std::io::Cursor::new(&mut new)))
        .map_err(|e| format!("Patch ungueltig: {e}"))?;
    let actual = sha256_hex(&new);
    if expected_sha.is_empty() || actual != expected_sha {
        return Err(format!("SHA256-Abweichung nach Patch (erwartet {expected_sha}, erhalten {actual})"));
    }
    Ok(new)
}

pub fn make_patch(old: &[u8], new: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    qbsdiff::Bsdiff::new(old, new).compare(std::io::Cursor::new(&mut out))?;
    Ok(out)
}

/// Delta update (#25): patches every installed exe that has a patch, verifies each against
/// its SHA-256, then swaps them in (the running exe is renamed to `.old`, which Windows
/// allows). All-or-nothing: if any patch fails, nothing is replaced and the caller falls
/// back to the full setup. Returns the path to restart.
pub fn apply_delta(patches: &[DeltaPatch], mut on_progress: impl FnMut(i32)) -> Result<PathBuf, String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = me.parent().ok_or("kein Programmordner")?.to_path_buf();
    let my_name = me.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
    if !patches.iter().any(|p| p.exe.eq_ignore_ascii_case(&my_name)) {
        return Err(format!("kein Patch fuer {my_name}"));
    }
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout(Duration::from_secs(120))
        .build();
    let present: Vec<&DeltaPatch> = patches.iter().filter(|p| dir.join(&p.exe).exists()).collect();
    let mut items = Vec::new();
    for (i, p) in present.iter().enumerate() {
        let sha = String::from_utf8_lossy(&fetch(&agent, &p.sha_url)?)
            .trim_start_matches('\u{feff}')
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_lowercase();
        items.push((p.exe.clone(), fetch(&agent, &p.patch_url)?, sha));
        on_progress(((i + 1) * 100 / present.len()) as i32);
    }
    install_delta(&dir, &items)?;
    Ok(me)
}

/// Patches + verifies every `(exe, patch, sha)` into `<exe>.new`, then swaps them in.
/// A running exe can't be overwritten but can be renamed, so each old file becomes `.old`.
pub fn install_delta(dir: &Path, items: &[(String, Vec<u8>, String)]) -> Result<(), String> {
    let mut staged = Vec::new();
    for (exe, patch, sha) in items {
        let target = dir.join(exe);
        let old = std::fs::read(&target).map_err(|e| format!("{exe}: {e}"))?;
        let new = patch_bytes(&old, patch, sha)?;
        let staged_path = target.with_extension("exe.new");
        std::fs::write(&staged_path, &new).map_err(|e| format!("Schreibfehler: {e}"))?;
        staged.push((staged_path, target));
    }
    for (staged_path, target) in &staged {
        let old = target.with_extension("exe.old");
        let _ = std::fs::remove_file(&old);
        std::fs::rename(target, &old).map_err(|e| format!("Umbenennen fehlgeschlagen: {e}"))?;
        if let Err(e) = std::fs::rename(staged_path, target) {
            let _ = std::fs::rename(&old, target); // put the working exe back
            return Err(format!("Ersetzen fehlgeschlagen: {e}"));
        }
    }
    Ok(())
}

/// Removes `*.exe.old` left behind by a delta update (they were locked while running).
pub fn cleanup_after_delta() {
    let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) else { return };
    for (exe, _) in DELTA_EXES {
        let _ = std::fs::remove_file(dir.join(exe).with_extension("exe.old"));
    }
}

pub fn parse_version(v: &str) -> Vec<u64> {
    let mut clean = v.trim().trim_start_matches(['v', 'V']);
    if let Some((head, _)) = clean.split_once('-') {
        clean = head;
    }
    if let Some((head, _)) = clean.split_once('+') {
        clean = head;
    }
    clean
        .split('.')
        .map(|piece| {
            let digits: String = piece.chars().filter(|c| c.is_ascii_digit()).collect();
            digits.parse::<u64>().unwrap_or(0)
        })
        .collect()
}

pub fn is_newer(remote_v: &str, current_v: &str) -> bool {
    parse_version(remote_v) > parse_version(current_v)
}

pub fn is_trusted_url(url: &str) -> bool {
    TRUSTED_PREFIXES.iter().any(|p| url.starts_with(p))
}

/// `beta` = also offer GitHub pre-releases (beta channel, #25).
pub fn check_latest_release(repo: Option<&str>, beta: bool) -> UpdateCheckResult {
    let repo = repo.unwrap_or(UPDATE_REPO);
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(6))
        .timeout(Duration::from_secs(10))
        .build();
    // Beta: newest release of any kind (the list is sorted newest first).
    let api_url = if beta {
        format!("https://api.github.com/repos/{repo}/releases?per_page=1")
    } else {
        format!("https://api.github.com/repos/{repo}/releases/latest")
    };
    let ua = format!("DesktopCat/{VERSION}");

    let data: Value = match agent
        .get(&api_url)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", &ua)
        .call()
    {
        Ok(resp) => match resp.into_json::<Value>() {
            Ok(Value::Array(mut list)) if !list.is_empty() => list.swap_remove(0),
            Ok(v) => v,
            Err(e) => return UpdateCheckResult::Error { error: e.to_string() },
        },
        Err(_) => match latest_release_via_redirect(&agent, repo, &ua) {
            Ok(v) => v,
            Err(e) => return UpdateCheckResult::Error { error: e },
        },
    };

    let tag = data
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if tag.is_empty() {
        return UpdateCheckResult::Error {
            error: "Kein tag_name im Release gefunden.".to_string(),
        };
    }
    if !is_newer(&tag, VERSION) {
        return UpdateCheckResult::UpToDate { version: tag };
    }

    let assets = data
        .get("assets")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut setup_name = String::new();
    let mut setup_url = String::new();
    for a in &assets {
        let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
        if name.starts_with("DesktopCat-Setup-") && name.ends_with(".exe") {
            setup_name = name.to_string();
            setup_url = a
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            break;
        }
    }
    let sha_name = format!("{setup_name}.sha256");
    let sha_url = assets
        .iter()
        .find(|a| a.get("name").and_then(|v| v.as_str()) == Some(sha_name.as_str()))
        .and_then(|a| a.get("browser_download_url").and_then(|v| v.as_str()))
        .unwrap_or("")
        .to_string();

    if setup_url.is_empty() || sha_url.is_empty() {
        return UpdateCheckResult::Error {
            error: "Im Release fehlt DesktopCat-Setup-*.exe oder die passende .sha256-Datei."
                .to_string(),
        };
    }

    let new_version = tag.trim_start_matches(['v', 'V']).to_string();
    UpdateCheckResult::Available {
        patches: find_patches(&assets, &new_version),
        version: new_version,
        notes: data
            .get("body")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        setup_url,
        sha_url,
    }
}

fn latest_release_via_redirect(agent: &ureq::Agent, repo: &str, ua: &str) -> Result<Value, String> {
    let url = format!("https://github.com/{repo}/releases/latest");
    let resp = agent
        .head(&url)
        .set("User-Agent", ua)
        .call()
        .map_err(|e| e.to_string())?;
    let final_url = resp.get_url().to_string();
    let idx = final_url
        .find("/releases/tag/")
        .ok_or_else(|| format!("Kein Release gefunden ({final_url})"))?;
    let tag_part = &final_url[idx + "/releases/tag/".len()..];
    let tag = tag_part
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .to_string();
    if tag.is_empty() {
        return Err(format!("Kein Release-Tag in {final_url}"));
    }
    let setup = format!("DesktopCat-Setup-{}.exe", tag.trim_start_matches(['v', 'V']));
    let base = format!("https://github.com/{repo}/releases/download/{tag}/");
    Ok(serde_json::json!({
        "tag_name": tag,
        "body": "",
        "assets": [
            {"name": setup, "browser_download_url": format!("{base}{setup}")},
            {"name": format!("{setup}.sha256"), "browser_download_url": format!("{base}{setup}.sha256")}
        ]
    }))
}

pub fn download_and_verify(
    setup_url: &str,
    sha_url: &str,
    version: &str,
    mut on_progress: impl FnMut(i32),
    mut on_verifying: impl FnMut(),
) -> Result<PathBuf, String> {
    if !is_trusted_url(setup_url) {
        return Err("Setup-URL ist nicht vertrauenswuerdig.".to_string());
    }
    if sha_url.is_empty() {
        return Err("Keine SHA256-Pruefsumme vorhanden - Update abgebrochen.".to_string());
    }
    if !is_trusted_url(sha_url) {
        return Err("SHA256-URL ist nicht vertrauenswuerdig.".to_string());
    }

    let ua = format!("DesktopCat/{VERSION}");
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout(Duration::from_secs(30))
        .build();

    let sha_resp = agent
        .get(sha_url)
        .set("User-Agent", &ua)
        .call()
        .map_err(|e| format!("Konnte SHA256-Datei nicht laden: {e}"))?;
    let sha_text = sha_resp
        .into_string()
        .map_err(|e| format!("SHA256 lesen fehlgeschlagen: {e}"))?;
    let expected_hash = sha_text
        .trim_start_matches('\u{feff}')
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_lowercase();

    let dest_dir = std::env::temp_dir();
    let dest_file = dest_dir.join(format!("DesktopCat-Setup-{version}.exe"));
    let temp_dest = dest_dir.join(format!("DesktopCat-Setup-{version}.exe.part"));

    let resp = agent
        .get(setup_url)
        .set("User-Agent", &ua)
        .call()
        .map_err(|e| format!("Download fehlgeschlagen: {e}"))?;
    let total_size = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    on_progress(if total_size > 0 { 0 } else { -1 });

    let mut out = std::fs::File::create(&temp_dest)
        .map_err(|e| format!("Temp-Datei anlegen fehlgeschlagen: {e}"))?;
    let mut reader = resp.into_reader();
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 65536];
    let mut downloaded = 0u64;
    loop {
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => {
                let _ = std::fs::remove_file(&temp_dest);
                return Err(format!("Download fehlgeschlagen: {e}"));
            }
        };
        if let Err(e) = out.write_all(&buf[..n]) {
            let _ = std::fs::remove_file(&temp_dest);
            return Err(format!("Schreibfehler: {e}"));
        }
        hasher.update(&buf[..n]);
        downloaded += n as u64;
        if total_size > 0 {
            let pct = ((downloaded * 100) / total_size).min(100) as i32;
            on_progress(pct);
        }
    }
    let _ = out.flush();
    drop(out);

    on_verifying();
    let actual_hash = format!("{:x}", hasher.finalize()).to_lowercase();
    if expected_hash.is_empty() || actual_hash != expected_hash {
        let _ = std::fs::remove_file(&temp_dest);
        return Err(format!(
            "SHA256-Abweichung! Erwartet: {expected_hash}, Erhalten: {actual_hash}"
        ));
    }

    if dest_file.exists() {
        let _ = std::fs::remove_file(&dest_file);
    }
    std::fs::rename(&temp_dest, &dest_file)
        .map_err(|e| format!("Umbenennen fehlgeschlagen: {e}"))?;
    Ok(dest_file)
}

pub fn launch_installer(setup_exe: &Path) -> std::io::Result<()> {
    Command::new(setup_exe)
        .args([
            "/SILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/NOCLOSEAPPLICATIONS",
            "/NORESTARTAPPLICATIONS",
        ])
        .spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Swaps a *running* exe like a real delta update does (ping.exe copy stands in for the app).
    #[cfg(windows)]
    #[test]
    fn install_delta_replaces_running_exe() {
        let dir = std::env::temp_dir().join(format!("dc-delta-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("DesktopCat.exe");
        std::fs::copy(r"C:\Windows\System32\PING.EXE", &exe).unwrap();
        let mut child = Command::new(&exe).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let old = std::fs::read(&exe).unwrap();
        let mut new = old.clone();
        new.extend_from_slice(b"v2");
        let patch = make_patch(&old, &new).unwrap();
        let bad = install_delta(&dir, &[("DesktopCat.exe".into(), patch.clone(), "00".into())]);
        assert!(bad.is_err() && std::fs::read(&exe).unwrap() == old, "bad hash must leave exe untouched");
        install_delta(&dir, &[("DesktopCat.exe".into(), patch, sha256_hex(&new))]).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), new);
        assert!(exe.with_extension("exe.old").exists());
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn delta_patch_roundtrip_and_hash_check() {
        let old: Vec<u8> = (0..200_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let mut new = old.clone();
        new[1000..1100].fill(42);
        new.extend_from_slice(b"new tail");
        let patch = make_patch(&old, &new).unwrap();
        assert!(patch.len() < new.len() / 10, "patch should be small: {}", patch.len());
        assert_eq!(patch_bytes(&old, &patch, &sha256_hex(&new)).unwrap(), new);
        // Wrong source (user has a different build) must be rejected, not installed.
        assert!(patch_bytes(&new, &patch, &sha256_hex(&new)).is_err());
        let assets = vec![
            serde_json::json!({"name": patch_asset_name("DesktopCat-Cat+Seasons", VERSION, "99.0.0"), "browser_download_url": "https://github.com/p"}),
            serde_json::json!({"name": "DesktopCat-Cat+Seasons-99.0.0.exe.sha256", "browser_download_url": "https://github.com/s"}),
        ];
        let found = find_patches(&assets, "99.0.0");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].exe, "DesktopCat.exe");
    }

    #[test]
    fn semver_and_allowlist_work() {
        assert!(is_newer("5.0.1", "5.0.0"));
        assert!(is_newer("v5.1.0", "5.0.9"));
        assert!(!is_newer("5.0.0", "5.0.0"));
        assert!(!is_newer("4.9.9", "5.0.0"));
        assert!(is_trusted_url("https://github.com/foo/bar"));
        assert!(is_trusted_url("https://objects.githubusercontent.com/abc"));
        assert!(!is_trusted_url("https://evil.example.com/setup.exe"));
    }
}
