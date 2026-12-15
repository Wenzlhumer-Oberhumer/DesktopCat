#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Build-time helper for delta updates (#25): `DesktopCat.exe --mkpatch <old> <new> <out>`.
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 5 && args[1] == "--mkpatch" {
        let old = std::fs::read(&args[2]).expect("read old");
        let new = std::fs::read(&args[3]).expect("read new");
        let patch = desktop_cat::updater::make_patch(&old, &new).expect("bsdiff");
        std::fs::write(&args[4], patch).expect("write patch");
        return;
    }
    desktop_cat::app::run_app(false);
}
