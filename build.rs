fn main() {
    println!("cargo:rerun-if-changed=assets/mochi.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");

    #[cfg(target_os = "windows")]
    {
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
