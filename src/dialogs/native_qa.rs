//! Pictures of every dialog page, drawn by the processor: no window, no OpenGL, so they also
//! come out in a remote session. `hidden_dialog_reopens` covers the real window.
use super::*;
use DialogPage::*;

const CASES: &[(&str, DialogPage, [f32;2])] = &[
    ("welcome", Onboarding, [560., 500.]),
    ("home", Life, [940., 640.]),
    ("ferry", Life, [850., 740.]),
    ("ferry_small", Life, [384., 480.]),
    ("business", Life, [800., 960.]),
    ("house", Life, [940., 1100.]),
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
    ("settings_look", Settings, [720., 1300.]),
    ("settings_general", Settings, [720., 2300.]),
    ("settings_ai", Settings, [840., 1040.]),
    ("compact_ai", Settings, [384., 500.]),
    ("big_look", Settings, [940., 900.]),
    ("big_home", Life, [940., 900.]),
    ("big_small", Settings, [384., 440.]),
    ("blind_home", Life, [940., 900.]),
];

struct Capture {
    host: DialogHostApp,
    frames: u32,
}

/// egui's meshes on the processor. ponytail: nearest-edge triangles, enough to look at.
#[derive(Default)]
struct Painter {
    textures: std::collections::HashMap<egui::TextureId, egui::ColorImage>,
}

impl Painter {
    fn update(&mut self, delta: &egui::TexturesDelta) {
        for (id, d) in &delta.set {
            let img = match &d.image {
                egui::ImageData::Color(c) => (**c).clone(),
                egui::ImageData::Font(f) => egui::ColorImage { size: f.size, pixels: f.srgba_pixels(None).collect() },
            };
            match (d.pos, self.textures.get_mut(id)) {
                (Some([x, y]), Some(t)) => {
                    for (row, line) in img.pixels.chunks(img.size[0]).enumerate() {
                        let at = (y + row) * t.size[0] + x;
                        t.pixels[at..at + line.len()].copy_from_slice(line);
                    }
                }
                _ => {
                    self.textures.insert(*id, img);
                }
            }
        }
    }

    fn sample(t: &egui::ColorImage, u: f32, v: f32) -> [f32; 4] {
        let (x, y) = (u * t.size[0] as f32 - 0.5, v * t.size[1] as f32 - 0.5);
        let mut out = [0.0; 4];
        for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let weight = (1.0 - (x - x.floor() - dx).abs()) * (1.0 - (y - y.floor() - dy).abs());
            let px = (x.floor() + dx).clamp(0.0, t.size[0] as f32 - 1.0) as usize;
            let py = (y.floor() + dy).clamp(0.0, t.size[1] as f32 - 1.0) as usize;
            let c = t.pixels[py * t.size[0] + px].to_array();
            (0..4).for_each(|i| out[i] += c[i] as f32 / 255.0 * weight);
        }
        out
    }

    fn paint(&self, [w, h]: [usize; 2], ppp: f32, prims: &[egui::ClippedPrimitive]) -> Vec<[f32; 4]> {
        let mut px = vec![[0.0f32, 0.0, 0.0, 1.0]; w * h];
        for p in prims {
            let egui::epaint::Primitive::Mesh(m) = &p.primitive else { continue };
            let Some(tex) = self.textures.get(&m.texture_id) else { continue };
            let clip = p.clip_rect * ppp;
            for tri in m.indices.chunks_exact(3) {
                let v = [0, 1, 2].map(|i| m.vertices[tri[i] as usize]);
                let q = v.map(|v| v.pos * ppp);
                let area = (q[1] - q[0]).x * (q[2] - q[0]).y - (q[1] - q[0]).y * (q[2] - q[0]).x;
                if area == 0.0 {
                    continue;
                }
                let bounds = egui::Rect::from_points(&q).intersect(clip);
                let span = |a: f32, b: f32, max: usize| (a.round().max(0.0) as usize)..(b.round().max(0.0) as usize).min(max);
                for y in span(bounds.min.y.floor(), bounds.max.y.ceil(), h) {
                    for x in span(bounds.min.x.floor(), bounds.max.x.ceil(), w) {
                        let c = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
                        if !clip.contains(c) {
                            continue;
                        }
                        let edge = |a: egui::Pos2, b: egui::Pos2| ((b - a).x * (c - a).y - (b - a).y * (c - a).x) / area;
                        let k = [edge(q[1], q[2]), edge(q[2], q[0]), edge(q[0], q[1])];
                        // A shared edge belongs to one of its two triangles only.
                        let inside = (0..3).all(|i| {
                            let d = (q[(i + 2) % 3] - q[(i + 1) % 3]) * area.signum();
                            k[i] > 0.0 || k[i] == 0.0 && (d.y > 0.0 || d.y == 0.0 && d.x < 0.0)
                        });
                        if !inside {
                            continue;
                        }
                        let mix = |f: &dyn Fn(usize) -> f32| (0..3).map(|i| k[i] * f(i)).sum::<f32>();
                        let t = Self::sample(tex, mix(&|i| v[i].uv.x), mix(&|i| v[i].uv.y));
                        let src: [f32; 4] = std::array::from_fn(|j| t[j] * mix(&|i| v[i].color.to_array()[j] as f32 / 255.0));
                        let dst = &mut px[y * w + x];
                        *dst = std::array::from_fn(|j| (src[j] + dst[j] * (1.0 - src[3])).min(1.0));
                    }
                }
            }
        }
        px
    }
}

impl Capture {
    fn update(&mut self, ctx: &egui::Context, name: &str, page: DialogPage) {
        if self.frames == 0 {
            self.host.switch_page(ctx,page);
            self.host.fit_on_open = false;
            if matches!(name, "business" | "house") {
                if let Some(mut pet) = crate::game::pet(&self.host.store, 1) {
                    pet.days = 400.;
                    crate::game::save_pet(&self.host.store, &pet);
                }
            }
            match name {
                "ferry" | "ferry_small" => self.host.life.qa_tab(11),
                "business" => self.host.life.qa_tab(3),
                "house" => self.host.life.qa_tab(7),
                _ => {}
            }
            if matches!(name, "post" | "compact") {
                self.host.life.go_post();
            }
            let big = if name.starts_with("big") { 2.0 } else { 1.0 };
            self.host.cfg.set_f64("ui.scale", big);
            self.host.cfg.set_bool("ui.colorblind", name.starts_with("blind"));
            if page == Settings {
                self.host.settings_state.tab = if name.ends_with("_ai") {
                    settings::SettingsTab::AiBrain
                } else if name.ends_with("general") {
                    settings::SettingsTab::General
                } else {
                    settings::SettingsTab::Appearance
                };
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
            if name.starts_with("scene") {
                self.host.life.show_scene_for_capture(&crate::story::Story::new(&self.host.store, "main"));
            }
            if name == "chat_long" {
                self.host.chat_state.push_user("Kylie, wo ist die erste Post?".into());
                self.host.chat_state.push_reply("🐾 Schau mal unter mein Kissen. Ich habe da etwas rascheln gehört. Vielleicht willst du die Ecke anheben? Ich halte so lange die andere fest. ❄️".into());
            }
        }
        eframe::App::update(&mut self.host, ctx, &mut eframe::Frame::_new_kittest());
        self.frames += 1;
    }
}

#[test]
#[ignore = "draws every page into target/qa-native to look at"]
fn windows_dialog_screens() {
    let store = Arc::new(crate::game::test_store("qa_native_dialog"));
    let cfg = Config::load(store.path.with_file_name("config.json"));
    cfg.set_bool("ai.enabled",false);
    cfg.set_bool("ui.reduced_motion",true);
    cfg.set_bool("game.start_as_egg",true);
    crate::game::ensure_kylie(&cfg,&store);
    crate::theme::sync(&cfg);
    let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/qa-native");
    std::fs::create_dir_all(&out).unwrap();
    let ctx = egui::Context::default();
    install_base_style(&ctx);
    let mut host = DialogHostApp::new(cfg,store,false,Onboarding,mpsc::channel().1,mpsc::channel().0);
    host.apply_theme(&ctx);
    let (mut cap, mut painter, mut time) = (Capture {host,frames:0}, Painter::default(), 0.0);
    for &(name, page, size) in CASES {
        cap.frames = 0;
        let mut last = None;
        for _ in 0..12 {
            time += 0.1;
            let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::from(size) / ctx.zoom_factor());
            let input = egui::RawInput { screen_rect: Some(area), time: Some(time), focused: true, ..Default::default() };
            let o = ctx.run(input, |ctx| cap.update(ctx, name, page));
            painter.update(&o.textures_delta);
            last = Some((o.shapes, o.pixels_per_point));
        }
        let (shapes, ppp) = last.unwrap();
        let dim = size.map(|s| s as usize);
        let px = painter.paint(dim, ppp, &ctx.tessellate(shapes, ppp));
        assert!(px.iter().any(|c| *c != px[0]), "blank {name}");
        let bytes: Vec<u8> = px.iter().flat_map(|p| p.map(|v| (v * 255.0).round() as u8)).collect();
        image::save_buffer(out.join(format!("{name}.png")), &bytes, dim[0] as _, dim[1] as _, image::ColorType::Rgba8).unwrap();
    }
}

/// Regression (first start): after a dialog was hidden (onboarding's last button, the title-bar X),
/// `DialogHost::open` must show it again. A hidden eframe window gets no frames on Windows.
#[test]
#[cfg(target_os = "windows")]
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
