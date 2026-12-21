//! Saved projects are data. Listing and opening never start an interpreter.
use super::{bi, Project};
use std::fs;
use std::io::{self, Read};
use std::path::Path;

// python_source accepts 64 KiB before appending its final newline.
const MAX_BYTES: u64 = 64 * 1024 + 1;

fn invalid() -> String {
    bi("Ungültiges oder unvollständiges Projekt.", "Invalid or incomplete project.").into()
}

fn redirected(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    { std::os::windows::fs::MetadataExt::file_attributes(m) & 0x400 != 0 }
    #[cfg(not(windows))]
    { m.is_symlink() }
}

fn folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !redirected(&m))
}

fn regular(m: &fs::Metadata) -> bool {
    m.is_file() && !redirected(m) && (1..=MAX_BYTES).contains(&m.len())
}

fn inspect(root: &Path, name: &str) -> Option<bool> {
    let digits = name.strip_prefix("tool-")?;
    if digits.len() != 4 || digits == "0000" || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let dir = root.join(name);
    if !folder(&dir) || !regular(&fs::symlink_metadata(dir.join("main.py")).ok()?) {
        return None;
    }
    let mut files = 0;
    for file in ["index.html", "app.js", "server.py"] {
        match fs::symlink_metadata(dir.join(file)) {
            Ok(m) if regular(&m) => files += 1,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            _ => return None,
        }
    }
    // Never silently treat a broken React project as a standalone script.
    match files { 0 => Some(false), 3 => Some(true), _ => None }
}

pub(super) fn list(root: &Path) -> Result<Vec<(String, bool)>, String> {
    match fs::symlink_metadata(root) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Ok(m) if m.is_dir() && !redirected(&m) => {}
        _ => return Err(invalid()),
    }
    let mut projects = Vec::new();
    for entry in fs::read_dir(root).map_err(|e| e.to_string())?.flatten() {
        let Ok(name) = entry.file_name().into_string() else { continue };
        if let Some(react) = inspect(root, &name) {
            // A deleted slot may be reused. Prefer the actual creation time.
            let created = entry.metadata().and_then(|m| m.created()).ok();
            projects.push((created, name, react));
        }
    }
    projects.sort_unstable_by(|a, b| b.cmp(a));
    Ok(projects.into_iter().map(|(_, name, react)| (name, react)).collect())
}

pub(super) fn open(root: &Path, name: &str) -> Result<Project, String> {
    if !folder(root) { return Err(invalid()); }
    let react = inspect(root, name).ok_or_else(invalid)?;
    let dir = root.join(name);
    let mut opts = fs::OpenOptions::new();
    opts.read(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::custom_flags(&mut opts, 0x0020_0000); // OPEN_REPARSE_POINT
    let file = opts.open(dir.join("main.py")).map_err(|e| e.to_string())?;
    if !regular(&file.metadata().map_err(|e| e.to_string())?) { return Err(invalid()); }
    let mut source = String::new();
    file.take(MAX_BYTES + 1).read_to_string(&mut source).map_err(|_| invalid())?;
    if source.len() as u64 > MAX_BYTES || source.trim().is_empty() || source.contains('\0') {
        return Err(invalid());
    }
    // Preserve exact bytes for the subsequent launch-time comparison.
    Ok(Project { dir, source, react, runtime: Err(bi("Laufzeit noch nicht geprüft.", "Runtime not checked yet.").into()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::save;

    #[test]
    fn reopen_saved_projects_without_executing_or_normalising() {
        let root = std::env::temp_dir().join(format!("dc-library-{:016x}", rand::random::<u64>()));
        assert!(list(&root).unwrap().is_empty() && !root.exists());
        let script = "raise RuntimeError('preview only')\r\n";
        let first = save(&root, script, false).unwrap();
        save(&root, "def handle(data): return data\n", true).unwrap();
        assert_eq!(list(&root).unwrap(), [("tool-0002".into(), true), ("tool-0001".into(), false)]);
        let p = open(&root, "tool-0001").unwrap();
        assert_eq!(p.dir, first);
        assert_eq!(p.source, script);
        assert!(!p.react && p.runtime.is_err());
        assert!(open(&root, "tool-0002").unwrap().react);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn reject_invalid_names_oversized_files_and_partial_templates() {
        let root = std::env::temp_dir().join(format!("dc-library-{:016x}", rand::random::<u64>()));
        let dir = save(&root, "print(1)", false).unwrap();
        for bad in ["../tool-0001", "tool-0001/.", "tool-0001\\", "tool-0001:alt", "tool-1", "tool-0000"] {
            assert!(open(&root, bad).is_err());
        }
        fs::write(dir.join("app.js"), "partial").unwrap();
        assert!(open(&root, "tool-0001").is_err());
        fs::remove_file(dir.join("app.js")).unwrap();
        for bad in [vec![b'a'; MAX_BYTES as usize + 1], vec![0], vec![0xff]] {
            fs::write(dir.join("main.py"), bad).unwrap();
            assert!(open(&root, "tool-0001").is_err());
        }
        fs::remove_file(dir.join("main.py")).unwrap();
        fs::create_dir(dir.join("main.py")).unwrap();
        assert!(list(&root).unwrap().is_empty());
        #[cfg(windows)]
        {
            // Windows without developer mode may disallow creating symlinks.
            let other = save(&root, "print(2)", false).unwrap();
            if std::os::windows::fs::symlink_dir(other, root.join("tool-0003")).is_ok() {
                assert!(open(&root, "tool-0003").is_err());
                assert_eq!(list(&root).unwrap().len(), 1);
            }
        }
        fs::remove_dir_all(root).unwrap();
    }
}
