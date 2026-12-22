//! Real eframe / OpenGL captures of the application's own framebuffer.
//! Never read the rest of the desktop. Run this test in its own process.
use super::*;
use DialogPage::*;

const CASES: &[(&str, DialogPage, [f32;2])] = &[
    ("welcome", Onboarding, [560., 500.]),
    ("home", Life, [940., 640.]),
    ("post", Life, [720., 510.]),
    ("compact", Life, [396., 254.]),
    ("station", Life, [384., 440.]),
    ("scene", Life, [720., 510.]),
    ("scene_narrow", Life, [384., 440.]),
    ("snooze", Snooze, [400., 330.]),
    ("chat", Chat, [400., 460.]),
    ("chat_long", Chat, [384., 300.]),
    ("seasons", SeasonHub, [720., 510.]),
    ("settings", Settings, [720., 510.]),
    ("tree", CharacterTree, [720., 510.]),
    ("friends", Friendship, [720., 510.]),
    ("day", Day, [940., 900.]),
    ("day_small", Day, [396., 420.]),
    ("day_calendar", Day, [940., 760.]),
    ("day_learn", Day, [720., 510.]),
    ("day_why", Day, [940., 900.]),
    ("travel", Life, [940., 760.]),
    ("travel_away", Life, [384., 700.]),
    ("travel_guest", Life, [940., 900.]),
    ("travel_cards", Life, [940., 1300.]),
    ("editor", Life, [940., 1500.]),
    ("quarrel", Life, [940., 1500.]),
];

/// The village (8.0) in its own run: one window may only stay open for 90 seconds.
const VILLAGE: &[(&str, DialogPage, [f32;2])] = &[
    ("v_map", Life, [940., 760.]),
    ("v_map-narrow", Life, [384., 700.]),
    ("v_market", Life, [940., 860.]),
    ("v_garden", Life, [940., 860.]),
    ("v_garden-narrow", Life, [384., 860.]),
    ("v_beach", Life, [940., 1060.]),
    ("v_kitchen", Life, [940., 1160.]),
    ("v_kitchen-narrow", Life, [384., 1160.]),
    ("v_cafe", Life, [940., 1060.]),
    ("v_station", Life, [940., 860.]),
    ("v_ride", Life, [940., 660.]),
    ("v_fair", Life, [940., 860.]),
    ("v_cans", Life, [940., 660.]),
    ("v_cups", Life, [940., 660.]),
    ("v_pairs", Life, [384., 660.]),
    ("v_band", Life, [940., 860.]),
    ("v_band-narrow", Life, [384., 760.]),
    ("v_dreams", Life, [940., 760.]),
    ("v_feasts", Life, [940., 860.]),
];

struct Capture {
    cases: &'static [(&'static str, DialogPage, [f32;2])],
    host: DialogHostApp,
    index: usize,
    frames: u32,
    started: Instant,
    out: std::path::PathBuf,
    count: Arc<std::sync::atomic::AtomicUsize>,
}

impl eframe::App for Capture {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.index >= self.cases.len() || self.started.elapsed() > Duration::from_secs(90) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let (name,page,size) = self.cases[self.index];
        if self.frames == 0 {
            self.host.switch_page(ctx,page);
            self.host.fit_on_open = false;
            if matches!(name, "post" | "compact") {
                self.host.life.go_post();
            }
            if name == "station" {
                assert!(crate::story::Story::new(&self.host.store, "main").skip_intro());
                self.host.life.show_station_for_capture();
            }
            if name.starts_with("day") {
                self.host.day.show_for_capture(&self.host.store, name);
            }
            if name.starts_with("travel") || matches!(name, "editor" | "quarrel") {
                self.host.life.show_travel_for_capture(&self.host.cfg, &self.host.store, name);
            }
            if name.starts_with("v_") {
                self.host.life.show_village_for_capture(&self.host.store, name);
            }
            if name.starts_with("scene") {
                self.host.life.show_scene_for_capture(&crate::story::Story::new(&self.host.store, "main"));
            }
            if name == "chat_long" {
                self.host.chat_state.push_user("Kylie, wo ist die erste Post?".into());
                self.host.chat_state.push_reply("🐾 Schau mal unter mein Kissen. Ich habe da etwas rascheln gehört. Vielleicht willst du die Ecke anheben? Ich halte so lange die andere fest. ❄️".into());
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size.into()));
        }
        self.host.update(ctx, frame);
        self.frames += 1;
        if self.frames == 12 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let captured = ctx.input(|i| i.events.iter().find_map(|e| match e {
            egui::Event::Screenshot { image, .. } => Some(image.clone()),
            _ => None,
        }));
        if let Some(img) = captured {
            let [w,h] = img.size;
            assert!(img.pixels.iter().any(|c| *c != img.pixels[0]), "blank {name}");
            let pixels: Vec<u8> = img.pixels.iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
            image::save_buffer(self.out.join(format!("{name}.png")), &pixels, w as _, h as _, image::ColorType::Rgba8).unwrap();
            eprintln!("{name} {w}x{h} @ {:.2}",ctx.pixels_per_point());
            self.count.fetch_add(1,std::sync::atomic::Ordering::SeqCst);
            self.index += 1;
            self.frames = 0;
        }
        ctx.request_repaint();
    }
}

#[test]
#[ignore = "opens a native Windows dialog briefly and saves only its own frames"]
fn windows_dialog_screens() {
    capture("qa_native_dialog", CASES, Onboarding, true);
}

#[test]
#[ignore = "opens a native Windows dialog briefly and saves only its own frames"]
fn windows_village_screens() {
    capture("qa_native_village", VILLAGE, Life, false);
}

fn capture(profile: &str, cases: &'static [(&'static str, DialogPage, [f32;2])], first: DialogPage, egg: bool) {
    use winit::platform::windows::EventLoopBuilderExtWindows;
    let store = Arc::new(crate::game::test_store(profile));
    let cfg = Config::load(store.path.with_file_name("config.json"));
    cfg.set_bool("ai.enabled",false);
    cfg.set_bool("ui.reduced_motion",true);
    cfg.set_bool("game.start_as_egg",egg);
    crate::game::ensure_kylie(&cfg,&store);
    crate::theme::sync(&cfg);
    let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/qa-native");
    std::fs::create_dir_all(&out).unwrap();
    let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let written = count.clone();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(cases[0].2).with_active(false).with_transparent(true),
        event_loop_builder: Some(Box::new(|builder| { builder.with_any_thread(true); })),
        ..Default::default()
    };
    eframe::run_native("DesktopCat QA",options,Box::new(move |cc| {
        install_base_style(&cc.egui_ctx);
        let mut host = DialogHostApp::new(cfg,store,false,first,mpsc::channel().1,mpsc::channel().0);
        host.apply_theme(&cc.egui_ctx);
        Ok(Box::new(Capture {cases,host,index:0,frames:0,started:Instant::now(),out,count:written}))
    })).unwrap();
    assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst),cases.len());
}

/// Regression (first start): after a dialog was hidden (onboarding's last button, the title-bar X),
/// `DialogHost::open` must show it again. A hidden eframe window gets no frames on Windows.
#[test]
#[ignore = "opens a native Windows dialog briefly"]
fn hidden_dialog_reopens() {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, IsWindowVisible, PostMessageW, WM_CLOSE};
    let store = Arc::new(crate::game::test_store("qa_native_reopen"));
    let cfg = Config::load(store.path.with_file_name("config.json"));
    cfg.set_bool("ai.enabled", false);
    cfg.set_bool("ui.reduced_motion", true);
    let mut host = DialogHost::new(cfg, store, false);
    let wait = |ok: &dyn Fn() -> bool| {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !ok() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        ok()
    };
    let slot = Arc::clone(&host.hwnd);
    let hwnd = move || HWND(slot.load(Ordering::Relaxed) as *mut _);
    let visible = || unsafe { IsWindowVisible(hwnd()).as_bool() };
    let title = || {
        let mut buf = [0u16; 128];
        let n = unsafe { GetWindowTextW(hwnd(), &mut buf) };
        String::from_utf16_lossy(&buf[..n as usize])
    };
    let close = || unsafe { PostMessageW(hwnd(), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap() };
    host.open(Snooze);
    assert!(wait(&|| !hwnd().0.is_null() && visible()), "dialog never appeared");
    close();
    assert!(wait(&|| !visible()), "close did not hide the dialog");
    host.open(Settings);
    assert!(wait(&|| visible() && title().starts_with("Desktop Cat v")), "hidden dialog did not reopen: {:?}", title());
    // First start: the post opens milliseconds after the onboarding hid the window.
    // At once (Open may overtake the close) and after a while (the close comes first).
    for pause in [0, 400, 0, 400] {
        std::thread::sleep(Duration::from_millis(pause));
        close();
        host.open(Snooze);
        std::thread::sleep(Duration::from_millis(300));
        assert!(wait(&|| visible() && !title().starts_with("Desktop Cat v")), "immediate reopen failed: {:?}", title());
        host.open(Settings);
        assert!(wait(&|| visible() && title().starts_with("Desktop Cat v")), "switch failed: {:?}", title());
    }
    std::thread::sleep(Duration::from_millis(400));
    close();
    assert!(wait(&|| !visible()), "a deliberate close no longer works");
}
