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
    // QA helper: `DesktopCat.exe --benchmark` runs the full AI performance test headless (see buddy.log).
    if args.len() == 2 && args[1] == "--benchmark" {
        desktop_cat::app::init_log();
        let cfg = desktop_cat::config::Config::load(&desktop_cat::paths::data_dir().join("config.json"));
        let res = desktop_cat::local_llm::run_full_benchmark(&cfg, Default::default(), |_| {});
        desktop_cat::app::log_line(&format!("benchmark result: {res:?}"));
        return;
    }
    desktop_cat::app::run_app(false);
}
