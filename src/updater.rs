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
    },
    Error { error: String },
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

    UpdateCheckResult::Available {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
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
            "/CLOSEAPPLICATIONS",
        ])
        .spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
