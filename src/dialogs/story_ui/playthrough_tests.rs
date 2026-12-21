// One save from the unhatched egg to the two bonus endings. Only production
// controls and gameplay functions may advance it. No scenario setup or skips.
impl Post {
    fn reload_journey(&mut self) {
        let path = self.store.path.clone();
        self.cfg.save();
        self.reopen();
        self.cfg = Config::load(path.with_file_name("config.json"));
        self.ctx.style_mut(|s| s.animation_time = 0.0);
        game::ensure_kylie(&self.cfg, &self.store);
        assert_eq!(self.store.path, path);
        assert_eq!(game::pets(&self.store).len(), 1);
        assert!(!self.cfg.get_bool("ai.enabled", true));
    }

    fn complete_journey_scene(&mut self, id: &str, branch: usize) {
        assert_eq!(self.u.play.as_ref().unwrap().scene.id, id);
        finish_book_scene(self, branch);
        assert!(Story::new(&self.store, "main").done(id), "did not finish {id}");
        self.click(bi("Zurück zur Post", "Back to the post"));
    }

    fn start_journey_scene(&mut self, id: &str) {
        let title = story::book().scene(id).unwrap().title.get(is_en());
        self.click(&format!("▶ {title}"));
    }
}

fn world_frame(ctx: &egui::Context, events: Vec<egui::Event>, mut render: impl FnMut(&mut egui::Ui)) -> Vec<(String, egui::Pos2)> {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1080.0, 3600.0))),
        events,
        ..Default::default()
    };
    ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, &mut render);
    }).shapes.into_iter().filter_map(|s| match s.shape {
        egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.pos + t.galley.size() * 0.5)),
        _ => None,
    }).collect()
}

fn world_click(ctx: &egui::Context, caption: &str, render: impl FnMut(&mut egui::Ui)) {
    world_row_click(ctx, None, caption, render);
}

// Stabilise layout before finding a pointer target. Repeated buttons such as
// "Buy" have to be on the same row as the selected product.
fn world_row_click(ctx: &egui::Context, row: Option<&str>, caption: &str, mut render: impl FnMut(&mut egui::Ui)) {
    ctx.style_mut(|s| s.animation_time = 0.0);
    world_frame(ctx, vec![], &mut render);
    let labels = world_frame(ctx, vec![], &mut render);
    let pos = labels.iter().find(|(t, p)| {
        t == caption && row.is_none_or(|name| labels.iter().any(|(x, q)| x == name && (q.y - p.y).abs() < 7.0))
    }).unwrap_or_else(|| panic!("missing {caption} on row {row:?} in {labels:?}")).1;
    for pressed in [true, false] {
        let button = egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        world_frame(ctx, vec![egui::Event::PointerMoved(pos), button], &mut render);
    }
}

fn ordinary_day_after_the_story(p: &mut Post) {
    use crate::game::{goals, market, money, shop};
    use crate::windows::house;
    let ctx = egui::Context::default();
    let mut life = crate::dialogs::life::LifeUi::new();
    let (tx, _rx) = std::sync::mpsc::channel();
    let mut show = |ui: &mut egui::Ui| life.show(ui, &p.cfg, &p.store, &tx);
    let plant = house::label("home:plant");
    let bank = money::balance(&p.store, "bank");
    let price = shop::price(&p.cfg, shop::item("home:plant").unwrap());
    world_click(&ctx, bi("🛒 Laden", "🛒 Shop"), &mut show);
    world_row_click(&ctx, Some(&plant), bi("Kaufen", "Buy"), &mut show);
    assert_eq!(money::balance(&p.store, "bank"), bank);
    world_click(&ctx, bi("✔ Bestätigen", "✔ Confirm"), &mut show);
    assert_eq!(money::balance(&p.store, "bank"), bank - price);
    world_click(&ctx, bi("🏠 Zuhause", "🏠 Home"), &mut show);
    world_row_click(&ctx, Some(&plant), bi("➕ Aufstellen", "➕ Place"), &mut show);
    assert_eq!(house::load(&p.cfg, &p.store, 1).placed("home:plant"), 1);

    world_click(&ctx, "🏦 Bank", &mut show);
    world_click(&ctx, bi("Wofür sparst du? z. B. Kratzbaum", "Saving for? e.g. cat tree"), &mut show);
    let wish = bi("Lesesessel", "Reading chair");
    world_frame(&ctx, vec![egui::Event::Text(wish.into())], &mut show);
    world_click(&ctx, "0🍪", &mut show);
    world_frame(&ctx, vec![egui::Event::Text("60".into())], &mut show);
    world_click(&ctx, "🏦 Bank", &mut show);
    assert_eq!(p.cfg.get_str("game.savings_goal_label", ""), wish);
    assert_eq!(p.cfg.get_i64("game.savings_goal", 0), 60);

    world_click(&ctx, bi("📈 Börse", "📈 Market"), &mut show);
    let labels = world_frame(&ctx, vec![], &mut show);
    assert!(labels.iter().any(|(s, _)| s.contains(bi("ist noch zu jung", "is still too young"))));
    let kylie = game::pet(&p.store, 1).unwrap();
    assert!(!kylie.stage(Speed::from_cfg(&p.cfg)).0.is_adult() && game::enabled(&p.cfg, "market"));
    let symbol = market::unlocked(&p.store)[0].symbol;
    assert_eq!(market::buy(&p.cfg, &p.store, &kylie, symbol, 1, money::Consent::confirmed()), Err(money::MoneyError::Invalid));
    assert_eq!(market::holding(&p.store, 1, symbol), (0.0, 0));
    assert_eq!(money::balance(&p.store, "bank"), bank - price);

    world_click(&ctx, bi("🎯 Ziele", "🎯 Goals"), &mut show);
    world_click(&ctx, bi("▶ 25 Minuten Fokus", "▶ 25-minute focus"), &mut show);
    let (pet, due) = goals::focus(&p.store).expect("focus session");
    assert_eq!(pet, 1);
    let before = money::balance(&p.store, &kylie.cash_account());
    // Let the regular timer settle the session at its scheduled time.
    // No OS clock change and no direct progress or reward writes.
    goals::tick(&p.store, &p.cfg, due + 1.0);
    assert!(goals::focus(&p.store).is_none());
    let paid = money::balance(&p.store, &kylie.cash_account());
    assert!(paid >= before + goals::FOCUS_REWARD);
    goals::tick(&p.store, &p.cfg, due + 2.0);
    assert_eq!(money::balance(&p.store, &kylie.cash_account()), paid);
    p.reload_journey();
    assert_eq!(p.cfg.get_str("game.savings_goal_label", ""), wish);
    assert_eq!(p.cfg.get_i64("game.savings_goal", 0), 60);
    assert_eq!(house::load(&p.cfg, &p.store, 1).placed("home:plant"), 1);
    assert!(Story::new(&p.store, "main").cond("done:H12 & done:H13 & done:SF18.5"));
}

#[test]
fn journey_from_fresh_egg_to_both_bonus_endings_in_one_save() {
    use crate::game::{money, shop};
    use crate::windows::house;
    let mut p = Post::new("one_journey", true);
    let _motion = crate::theme::force_reduced_motion();
    p.ctx.style_mut(|s| s.animation_time = 0.0);
    p.cfg.set_bool("pet.sound_enabled", false);
    assert_eq!(game::pet(&p.store, 1).unwrap().stage(Speed::Normal).0, Stage::Egg);
    assert!(Story::new(&p.store, "main").keys_with_prefix("scene:").is_empty());
    eprintln!("Egg -> main story");
    let chapter = |id: &str| format!("▶ {} – {}", bi("Weiterlesen", "Continue reading"), story::book().scene(id).unwrap().title.get(is_en()));
    p.click(bi("🥚 Hilf dem Ei beim Wackeln", "🥚 Help the egg wobble"));
    p.complete_journey_scene("H01", 1);
    let mut kylie = game::pet(&p.store, 1).unwrap();
    assert_eq!(kylie.stage(Speed::Normal).0, Stage::Baby);
    let cash = kylie.cash_account();
    let before = money::balance(&p.store, &cash);
    let price = shop::buy(&p.store, &p.cfg, &cash, "shared", "food:fish", 1, money::Consent::confirmed()).unwrap();
    assert_eq!(money::balance(&p.store, &cash), before - price);
    assert!(shop::feed(&p.store, &mut kylie, "food:fish").is_some());
    assert_eq!(money::qty(&p.store, "shared", "food:fish"), 0);
    for n in 2..=12 {
        let id = format!("H{n:02}");
        p.click(&chapter(&id));
        if n == 8 {
            p.play_until("h08_weg");
            p.click(opt_label(&choice_opts(&id, "h08_weg")[2]));
            p.play_until("h08_zustellung_2");
            let second = p.u.play.as_ref().unwrap().idx;
            p.reload_journey();
            p.click(bi("📖 Hauptgeschichte", "📖 Main story"));
            p.click(&chapter(&id));
            assert_eq!(p.u.play.as_ref().unwrap().idx, second);
            assert_eq!(p.frame(vec![]).iter().filter(|(t, _)| t == bi("✔ zugestellt", "✔ delivered")).count(), 1);
        }
        p.complete_journey_scene(&id, 1);
    }
    let st = Story::new(&p.store, "main");
    assert!(st.cond("!intro_skipped & h01_geste=nase & h08_weg=neu & h09_vorlesen=nein & h09_besuch=post & h10_fest=B & item:lieferkorb"));
    assert!(!st.h13_ready());
    house::arrive_story_pieces(&p.cfg, &p.store);
    assert_eq!(house::load(&p.cfg, &p.store, 1).placed("handtuch"), 1);
    assert!(house::set_placed(&p.cfg, &p.store, 1, "handtuch", false));
    assert!(house::set_placed(&p.cfg, &p.store, 1, "handtuch", true));
    p.click("📒 Album");
    p.click(trail_target("G20"));
    p.click(bi("Die Schwelle untersuchen", "Inspect the doorstep"));
    assert_eq!(p.u.revealed.as_deref(), Some("G20"));
    p.key(egui::Key::Escape);

    eprintln!("Main ending -> 17 station episodes");
    p.click(bi("🏤 Poststation", "🏤 Post station"));
    for n in 1..=17 {
        let thread = format!("T{n:02}");
        for part in 1..=3 {
            let id = format!("{thread}.{part}");
            p.start_journey_scene(&id);
            p.complete_journey_scene(&id, n % 2);
        }
        p.frame(vec![]); // back in the post: the letter arrives right away
        let st = Story::new(&p.store, "main");
        assert!(st.has_stamp(&thread) && st.get(&format!("pending_letter:{thread}")).is_none());
        eprintln!("{thread} done");
    }
    let fresh = std::mem::take(&mut p.u.fresh);
    assert_eq!(fresh.len(), 17);
    p.reload_journey();
    let letters = p.frame(vec![]);
    for n in 1..=17 {
        let id = format!("B{n:02}");
        assert_eq!(fresh[n-1], id);
        assert!(letters.iter().any(|(t, _)| t.starts_with(&format!("✉ {id} · "))), "missing letter {id}");
    }
    let st = Story::new(&p.store, "main");
    assert_eq!(receipt(&st), "DU BIST HIER ZU HAUSE");
    assert!(!st.h13_ready());
    assert_eq!(game::pet(&p.store, 1).unwrap().prefs["food:fish"], 1.0);
    assert_eq!(money::balance(&p.store, &cash), before - price);

    eprintln!("17 letters -> seasons");
    p.click(bi("🍂 Jahreszeiten", "🍂 Seasons"));
    let hub = egui::Context::default();
    for (i, title) in [
        bi("❄ Winter (Schnee, Lichterkette & Schneepflug)", "❄ Winter (Snow, string lights & snowplow)"),
        bi("🌸 Frühling (Kirschblüten & Bonsai)", "🌸 Spring (Cherry blossoms & bonsai)"),
        bi("☀ Sommer (Glühwürmchen & Sandburg)", "☀ Summer (Fireflies & sandcastle)"),
        bi("🍂 Herbst (Laubwirbel & Kürbis)", "🍂 Autumn (Falling leaves & pumpkin)"),
        bi("🎃 Halloween (Fledermäuse & Kürbis-Totem)", "🎃 Halloween (Bats & pumpkin totem)"),
        bi("🎆 Silvester (Feuerwerk & Konfetti)", "🎆 New Year (Fireworks & confetti)"),
        bi("🌌 Sternennacht (Sternschnuppen & Wunschglas)", "🌌 Starry Night (Meteors & wish jar)"),
    ].into_iter().enumerate() {
        world_click(&hub, title, |ui| crate::dialogs::season_hub::ui(ui, &p.cfg, false, &mut Vec::new(), &p.store, None));
        let id = format!("S{}", i+1);
        p.play_hard(&id, &id);
        let st = Story::new(&p.store, "main");
        assert!(st.has_stamp(&id));
        assert_eq!(st.h13_ready(), i == 6);
        eprintln!("{id} done");
    }
    p.reload_journey();
    p.click("📒 Album");
    assert!(p.u.fresh.is_empty());
    assert_eq!(Story::season_word(), "ZWEIMAL");
    p.click(bi("An der Tür lauschen", "Listen at the door"));
    p.click(bi("🔍 Zusammen nachsehen", "🔍 Look it up together"));
    assert!(p.visible("DU BIST HIER ZU HAUSE"));
    for _ in 0..2 {
        p.click(bi("🚪 Klopfen", "🚪 Knock"));
    }
    for word in texts(&story::book().puzzle("H13CODE").unwrap().hard.data["cards"]) {
        p.click(&word);
    }
    p.click(bi("Prüfen", "Check"));
    p.assert_method("H13CODE", "hard");
    p.start_journey_scene("H13");
    p.complete_journey_scene("H13", 1);
    eprintln!("H13 -> Locker 18");
    for s in story::book().thread("sf18") {
        p.start_journey_scene(&s.id);
        p.complete_journey_scene(&s.id, 1);
    }

    eprintln!("Locker 18 -> home");
    house::arrive_story_pieces(&p.cfg, &p.store);
    let home = egui::Context::default();
    let mut life = crate::dialogs::life::LifeUi::new();
    let (tx, _rx) = std::sync::mpsc::channel();
    let mut click = |label| world_click(&home, label, |ui| life.show(ui, &p.cfg, &p.store, &tx));
    click(bi("🏠 Zuhause", "🏠 Home"));
    click(bi("💌 Korb öffnen oder schließen", "💌 Open or close basket"));
    click(bi("🐕 Porto: Bellen an", "🐕 Porto: bark on"));
    assert!(house::porto_barks(&p.cfg, &p.store));
    click(bi("🐕 Porto: Bellen aus", "🐕 Porto: bark off"));
    click(bi("📰 Heute drucken", "📰 Print today"));
    click(bi("📰 Heute drucken", "📰 Print today"));
    p.reload_journey();
    p.click("📒 Album");
    let st = Story::new(&p.store, "main");
    assert!(st.cond("done:H12 & done:H13 & done:SF18.5 & found:G20 & item:presse & item:porto & item:posttuer & sf18_ende=behalten"));
    assert_eq!(st.keys_with_prefix("letter:B").len(), 17);
    assert_eq!(st.keys_with_prefix("stamp:").len(), 24);
    assert_eq!(st.keys_with_prefix("item:druck_").len(), 1);
    assert!(house::piece_on(&p.cfg, &p.store, "lieferkorb"));
    assert!(!house::porto_barks(&p.cfg, &p.store));
    assert!(house::porto_keeps_letter(&p.cfg, &p.store));
    for piece in ["handtuch", "presse", "porto", "lieferkorb", "posttuer", "g20_matte"] {
        assert_eq!(house::load(&p.cfg, &p.store, 1).placed(piece), 1, "{piece}");
    }
    assert!(p.visible(bi("Bon der Bäckerei", "Bakery receipt")));
    assert!(p.visible(bi("Ein Korb für vier", "A basket for four")));
    eprintln!("Ordinary day after the story");
    ordinary_day_after_the_story(&mut p);
}
