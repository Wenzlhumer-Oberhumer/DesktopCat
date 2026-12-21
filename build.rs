/// llama-server.exe is linked against the VC++ runtime, which a fresh Windows lacks.
/// Copies Microsoft's redistributable DLLs to OUT_DIR for `local_llm::VC_RUNTIME`.
#[cfg(target_os = "windows")]
fn copy_vc_runtime() {
    use std::path::{Path, PathBuf};
    let sub = |dir: &Path| -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
        v.sort();
        v
    };
    let mut found: Vec<PathBuf> = Vec::new();
    for root in ["ProgramFiles(x86)", "ProgramFiles"] {
        let Some(pf) = std::env::var_os(root) else { continue };
        for year in sub(&Path::new(&pf).join("Microsoft Visual Studio")) {
            for edition in sub(&year) {
                for ver in sub(&edition.join("VC/Redist/MSVC")) {
                    found.extend(sub(&ver.join("x64")).into_iter().filter(|p| p.join("vcruntime140_1.dll").is_file() && p.join("msvcp140.dll").is_file()));
                }
            }
        }
    }
    let dir = found.pop().expect("VC++ redistributable files not found: install the MSVC build tools");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    for dll in ["msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"] {
        std::fs::copy(dir.join(dll), out.join(dll)).unwrap();
    }
}

fn main() {
    println!("cargo:rerun-if-changed=assets/mochi.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");

    #[cfg(target_os = "windows")]
    {
        copy_vc_runtime();
        let mut res = winresource::WindowsResource::new();
        if std::path::Path::new("assets/mochi.ico").exists() {
            res.set_icon("assets/mochi.ico");
        }
        let ver = env!("CARGO_PKG_VERSION");
        let mut parts = ver.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
        let major = parts.next().unwrap_or(5);
        let minor = parts.next().unwrap_or(0);
        let patch = parts.next().unwrap_or(0);
        let ver_u64 = (major << 48) | (minor << 32) | (patch << 16);
        res.set_version_info(winresource::VersionInfo::FILEVERSION, ver_u64);
        res.set_version_info(winresource::VersionInfo::PRODUCTVERSION, ver_u64);
        res.set("CompanyName", "Nairolf");
        res.set("FileDescription", "Desktop Cat");
        res.set("InternalName", "DesktopCat");
        res.set("LegalCopyright", "Copyright (c) 2026 Nairolf");
        res.set("OriginalFilename", "DesktopCat.exe");
        res.set("ProductName", "Desktop Cat");
        let full_ver = format!("{major}.{minor}.{patch}.0");
        res.set("FileVersion", &full_ver);
        res.set("ProductVersion", &full_ver);
        res.set_language(0x0407);
        if let Err(err) = res.compile() {
            println!("cargo:warning=winresource compile failed: {err}");
        }
    }
}
