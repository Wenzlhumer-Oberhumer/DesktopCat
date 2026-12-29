//! Dialog sizing, clipping and reachability in the real egui panels.
use super::*;
use crate::story::{book, Story};
use egui::{pos2, vec2, Event, Pos2, Rect};

struct Dialog {
    ctx: egui::Context,
    app: DialogHostApp,
    actions: Receiver<DialogAction>,
    size: Vec2,
    dpi: f32,
    texts: Vec<(String, Rect, Rect)>,
}

impl Dialog {
    fn new() -> Self {
        let ctx = egui::Context::default();
        install_base_style(&ctx);
        apply_cozy_theme(&ctx);
        ctx.style_mut(|s| s.animation_time = 0.0);
        let store = Arc::new(crate::game::test_store("screen_matrix"));
        let cfg = Config::load(store.path.with_file_name("config.json"));
        cfg.set_bool("ai.enabled", false);
        cfg.set_bool("ui.reduced_motion", true);
        cfg.set_bool("game.start_as_egg", false);
        crate::game::ensure_kylie(&cfg, &store);
        let st = Story::new(&store, "main");
        assert!(st.skip_intro());
        st.set("scene:H12", "done");
        let (tx, actions) = mpsc::channel();
        let app = DialogHostApp::new(cfg, store, false, DialogPage::Life, mpsc::channel().1, tx);
        Self { ctx, app, actions, size: Vec2::ZERO, dpi: 1.0, texts: Vec::new() }
    }

    fn show(&mut self, page: DialogPage, size: Vec2, dpi: f32) {
        self.size = size;
        self.dpi = dpi;
        self.app.page = page;
        for _ in 0..3 {
            self.frame(vec![]);
        }
    }

    fn frame(&mut self, events: Vec<Event>) {
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            events, predicted_dt: 0.10, ..Default::default()
        };
        input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(self.dpi);
        let output = self.ctx.run(input, |ctx| self.app.draw(ctx));
        assert_eq!(output.pixels_per_point, self.dpi);
        let view = Rect::from_min_size(Pos2::ZERO, self.size);
        self.texts = output.shapes.iter().filter_map(|s| {
            let egui::Shape::Text(t) = &s.shape else { return None };
            let rect = t.galley.rect.translate(t.pos.to_vec2());
            let clip = s.clip_rect.intersect(view);
            rect.intersects(clip).then(|| (t.galley.text().to_string(), rect, clip))
        }).collect();
        assert!(!self.ctx.tessellate(output.shapes, self.dpi).is_empty());
    }

    fn fits(&self, label: &str) -> Option<Pos2> {
        self.texts.iter().find(|(t, r, clip)| t == label && clip.expand(1.0).contains_rect(*r)).map(|(_, r, _)| r.center())
    }

    fn wheel(&mut self, delta: f32) {
        // Keep the mouse above the pinned message input and setup footer.
        let p = pos2(self.size.x * 0.62, self.size.y * 0.57);
        self.frame(vec![Event::PointerMoved(p), Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, delta), modifiers: Default::default(),
        }]);
        self.frame(vec![]);
    }

    fn reach(&mut self, label: &str, down: bool) -> Pos2 {
        for _ in 0..85 {
            if let Some(pos) = self.fits(label) { return pos; }
            let step = (self.size.y * 0.27).min(210.0);
            self.wheel(if down { -step } else { step });
        }
        panic!("unreachable {label} at {:?}, {}x: {:?}", self.size, self.dpi, self.texts);
    }

    fn click(&mut self, label: &str, down: bool) {
        let pos = self.reach(label, down);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerMoved(pos), Event::PointerButton {
                pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default(),
            }]);
        }
        self.frame(vec![]);
    }
}

fn matrix(mut test: impl FnMut(&mut Dialog, Vec2, f32)) {
    let _motion = crate::theme::force_reduced_motion();
    for physical in [vec2(800.0, 600.0), vec2(1366.0, 768.0), vec2(1920.0, 1080.0)] {
        for dpi in [1.0, 1.5, 2.0] {
            // Secondary monitor to the left of the primary, 48 pt taskbar.
            let work = Rect::from_min_size(pos2(-physical.x / dpi, 0.0), physical / dpi - vec2(0.0, 48.0));
            let outer = Rect::from_min_size(work.max - vec2(84.0, 56.0), vec2(480.0, 640.0));
            let frame = vec2(16.0, 40.0);
            let (origin, size) = fit_window(work, outer, frame, HUB_SIZE.into());
            assert!(work.expand(0.01).contains_rect(Rect::from_min_size(origin, size + frame)));
            eprintln!("{physical:?} @ {dpi}x -> {size:?}");
            test(&mut Dialog::new(), size, dpi);
        }
    }
}

#[test]
fn station_and_album_reach_the_last_scene() {
    matrix(|d, size, dpi| {
        d.show(DialogPage::Life, size, dpi);
        let post = d.texts.iter().find(|(t, _, _)| t.starts_with("✉ Post")).expect("Post tab").0.clone();
        d.click(&post, true);
        d.click(bi("🏤 Poststation", "🏤 Post station"), true);
        let scene = |id| format!("▶ {}", book().scene(id).unwrap().title.get(is_en()));
        let close = bi("✖ Schließen", "✖ Close");
        d.click(&scene("T17.1"), true);
        d.click(close, false);
        d.click(bi("📒 Album", "📒 Album"), false);
        d.click(&scene("SF18.0"), true);
        d.click(close, false);
    });
}

#[test]
fn chat_diary_and_long_message() {
    matrix(|d, size, dpi| {
        d.app.cfg.set_str("pet.name", "Kylie mit besonders langem Namen");
        d.show(DialogPage::Chat, size.min(vec2(480.0, 640.0)), dpi);
        assert!(d.fits(bi("KI aus", "AI off")).is_some());
        assert!(d.texts.iter().all(|(t, _, _)| !t.contains("Gemma")));
        let text = "Schneeflocken ❄️ und Pfoten 🐾. ".repeat(9);
        d.frame(vec![Event::Text(text.clone())]);
        d.click(bi("Senden", "Send"), true);
        assert!(matches!(d.actions.try_recv(), Ok(DialogAction::SendChat(t)) if t == text.trim()));
        d.app.chat_state.push_reply("Freundschaftspost".repeat(12));
        d.frame(vec![]);
        d.frame(vec![]);
        for (t, r, clip) in &d.texts {
            assert!(r.left() >= clip.left() - 2.0 && r.right() <= clip.right() + 2.0, "{t} {r:?} clipped by {clip:?}, {size:?}");
        }
        d.click(bi("📔 Tagebuch", "📔 Diary"), false);
        d.click("💬 Chat", false);
    });
}

#[test]
fn offline_suggestion_needs_a_send_click() {
    let _motion = crate::theme::force_reduced_motion();
    let mut d = Dialog::new();
    d.show(DialogPage::Chat, vec2(340.0, 200.0), 2.0);
    let command = bi("Geh rein", "Go inside");
    d.click(command, true);
    assert!(d.actions.try_recv().is_err());
    d.click(bi("Senden", "Send"), false);
    assert!(matches!(d.actions.try_recv(), Ok(DialogAction::SendChat(t)) if t == command));
    assert_eq!(crate::windows::house::parse_chat_intent(command), Some(true));
}

#[test]
fn compact_hub_switch_and_settings_footer() {
    let _motion = crate::theme::force_reduced_motion();
    let mut d = Dialog::new();
    d.show(DialogPage::Life, vec2(340.0, 200.0), 2.0);
    d.click(bi("★ Kylies Welt", "★ Kylie’s world"), true);
    d.click(bi("⚙ Einstellungen", "⚙ Settings"), true);
    assert_eq!(d.app.page, DialogPage::Settings);
    d.frame(vec![]);
    assert!(d.fits(bi("💾 Speichern", "💾 Save")).is_some(), "{:?}", d.texts);
    assert!(d.fits(bi("Schließen", "Close")).is_some(), "{:?}", d.texts);
    d.show(DialogPage::Onboarding, vec2(340.0, 200.0), 2.0);
    d.reach("English", true);
    assert!(d.fits("Deutsch").is_some());
    d.click(bi("Später", "Later"), true);
    assert!(d.app.cfg.get_bool("first_run_done", false));
    assert!(!d.app.cfg.get_bool("autostart", true));
    assert!(!d.app.life.in_scene());
}

#[test]
fn settings_footer_at_double_scale_uses_two_focusable_rows() {
    let _motion = crate::theme::force_reduced_motion();
    let mut d = Dialog::new();
    d.app.settings_state.tab = settings::SettingsTab::Appearance;
    d.app.settings_state.lang = crate::i18n::lang();
    // At 200 % the painter has just 192 x 220 points in a 384 x 440 window.
    d.show(DialogPage::Settings, vec2(192.0, 220.0), 2.0);
    let save = bi("💾 Speichern", "💾 Save");
    let close = bi("Schließen", "Close");
    let buttons = [d.fits(save).unwrap(), d.fits(close).unwrap()];
    assert!(buttons[0].y + 22.0 < buttons[1].y, "{:?}", d.texts);
    let mut seen = [false; 2];
    for _ in 0..80 {
        for pressed in [true, false] {
            d.frame(vec![Event::Key {
                key: egui::Key::Tab, physical_key: None, pressed, repeat: false,
                modifiers: Default::default(),
            }]);
        }
        if let Some(focus) = d.ctx.memory(|m| m.focused()).and_then(|id| d.ctx.read_response(id)) {
            for (i, p) in buttons.iter().enumerate() { seen[i] |= focus.rect.contains(*p); }
        }
        if seen == [true, true] { break; }
    }
    assert_eq!(seen, [true, true]);
    d.click(close, false);
    assert!(d.actions.try_iter().any(|a| matches!(a, DialogAction::ConfigChanged)));
}

#[test]
fn welcome_and_nest_both_start_the_real_first_scene() {
    let _motion = crate::theme::force_reduced_motion();
    for later in [false, true] {
        let mut d = Dialog::new();
        let store = Arc::new(crate::game::test_store("first_nest"));
        let cfg = Config::load(store.path.with_file_name("config.json"));
        cfg.set_bool("game.start_as_egg", true);
        cfg.set_bool("ai.enabled", false);
        crate::game::ensure_kylie(&cfg, &store);
        d.app.cfg = cfg;
        d.app.store = store.clone();
        d.show(DialogPage::Onboarding, vec2(650.0, 540.0), 1.0);
        if later {
            d.click(bi("Später", "Later"), true);
            assert!(!Story::new(&store, "main").started("H01"));
            d.show(DialogPage::Life, vec2(940.0, 640.0), 1.0);
            assert!(d.fits(bi("🐟 Füttern", "🐟 Feed")).is_none());
            assert!(d.fits(bi("✉ Post • neu", "✉ Post • new")).is_none());
        }
        d.click(bi("Hilf dem Ei beim Wackeln", "Help the egg wobble"), true);
        assert_eq!(d.app.page, DialogPage::Life);
        assert!(d.app.life.in_scene());
        assert!(Story::new(&store, "main").started("H01"));
        d.reach(book().scene("H01").unwrap().title.get(is_en()), false);
        assert!(d.fits(bi("Verwalten", "Manage")).is_none());
        assert!(!d.app.cfg.get_bool("learning.chat", true));
    }
}

#[test]
fn character_columns_and_selection_contrast() {
    let _motion = crate::theme::force_reduced_motion();
    let mut d = Dialog::new();
    d.show(DialogPage::CharacterTree, vec2(720.0, 510.0), 1.5);
    let visuals = d.ctx.style().visuals.selection;
    let rgb = |c: Color32| (c.r(), c.g(), c.b());
    assert!(crate::theme::contrast(rgb(visuals.stroke.color), rgb(visuals.bg_fill)) >= 4.5);
    let luna = d.texts.iter().find(|(t, _, _)| t.contains("Luna")).unwrap();
    assert!(luna.0.contains("🐈 Luna") && luna.1.left() > 360.0);
    let editor = d.texts.iter().find(|(t, _, _)| t.contains(bi("Eigener Charakter", "Custom character"))).unwrap();
    assert!(editor.2.right() < luna.2.left() + 2.0, "{editor:?} / {luna:?}");
    d.show(DialogPage::CharacterTree, vec2(340.0, 200.0), 2.0);
    d.click(bi("Gefährten & Erfolge", "Pets & achievements"), true);
    d.reach(bi("🐾 Alle 17 Gefährten (8 Level-Stufen)", "🐾 All 17 Companions (8 Levels)"), false);
    d.click(bi("Garderobe", "Wardrobe"), false);
    d.reach(bi("Importieren", "Import"), true);
}

#[test]
fn season_preview_permissions_are_independent() {
    let _motion = crate::theme::force_reduced_motion();
    let mut d = Dialog::new();
    d.show(DialogPage::SeasonHub, vec2(340.0, 200.0), 2.0);
    let wp = "season_world.desktop_wallpaper";
    let colors = "season_world.windows_colors";
    assert!(!d.app.cfg.get_bool(wp, true) && !d.app.cfg.get_bool(colors, true));
    d.click(bi("🖼 Hintergrundbild", "🖼 Wallpaper"), true);
    assert!(d.app.cfg.get_bool(wp, false) && !d.app.cfg.get_bool(colors, true));
    d.click(bi("🎨 Windows-Farben", "🎨 Windows colors"), true);
    assert!(d.app.cfg.get_bool(wp, false) && d.app.cfg.get_bool(colors, false));
    d.click(bi("🖼 Hintergrundbild", "🖼 Wallpaper"), false);
    assert!(!d.app.cfg.get_bool(wp, true) && d.app.cfg.get_bool(colors, false));
}

#[test]
fn small_timer_scrolls_to_last_action() {
    let _motion = crate::theme::force_reduced_motion();
    let mut d = Dialog::new();
    d.show(DialogPage::Snooze, vec2(340.0, 200.0), 2.0);
    d.click(bi("Wieder einblenden", "Show again"), true);
    assert!(matches!(d.actions.try_recv(), Ok(DialogAction::HideFor(0))));
}

#[test]
fn our_day_saves_a_typed_event_and_every_tab_reaches_its_end() {
    let _motion = crate::theme::force_reduced_motion();
    for size in [vec2(340.0, 320.0), vec2(940.0, 640.0)] {
        let mut d = Dialog::new();
        let store = Arc::clone(&d.app.store);
        crate::planner::save(&store, &crate::planner::Item::new(crate::planner::Kind::Task, "Fenster putzen", 0));
        crate::planner::add_cards(&store, "Hund = dog");
        d.show(DialogPage::Day, size, 1.0);
        let field = d.reach(bi("Zahnarzt morgen um 15 Uhr", "Dentist tomorrow at 3 pm"), true);
        for pressed in [true, false] {
            d.frame(vec![Event::PointerMoved(field), Event::PointerButton { pos: field, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]);
        }
        d.frame(vec![Event::Text(bi("Kino morgen um 20 Uhr", "Cinema tomorrow at 8 pm").into())]);
        d.click(bi("Speichern", "Save"), true);
        let saved = crate::planner::all(&store);
        assert!(saved.iter().any(|i| i.kind == crate::planner::Kind::Event && i.title == bi("Kino", "Cinema") && i.at > 0), "{saved:?}");
        d.click("Fenster putzen", true);
        assert!(crate::planner::all(&store).iter().any(|i| i.done));
        assert!(matches!(d.actions.try_recv(), Ok(DialogAction::Cheer)));
        d.click("▶ 45 Min.".replace("Min.", bi("Min.", "min")).as_str(), false);
        assert_eq!(crate::game::goals::focus_minutes(&store), 45.0);
        d.reach(bi("▶ Mit Kylie strecken", "▶ Stretch with Kylie"), true);
        for _ in 0..40 { d.wheel(300.0); }
        d.click(bi("📅 Kalender", "📅 Calendar"), false);
        d.reach(bi("Einlesen", "Import"), true);
        d.click(bi("🃏 Lernen", "🃏 Learn"), false);
        d.click(bi("Antwort zeigen", "Show answer"), true);
        d.click(bi("✔ Gewusst", "✔ Knew it"), true);
        assert_eq!(crate::planner::cards(&store)[0].level, 2);
        d.reach(bi("Hinzufügen", "Add"), true);
        d.click(bi("💬 Kylie meldet sich", "💬 Kylie speaks up"), false);
        d.click(bi("🧘 Pausen", "🧘 Breaks"), true);
        assert!(!crate::agent::Kind::Break.enabled(&d.app.cfg));
        d.reach(bi("Bisher hat Kylie noch nichts von sich aus gesagt.", "Kylie has not spoken up on her own yet."), true);
    }
}
