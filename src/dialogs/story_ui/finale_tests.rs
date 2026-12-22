// Headless egui acceptance checks for the main story, album clues and Locker 18.

/// Finish a real scene through the controls and keep the labels which actually reached the painter.
fn finish_book_scene(p: &mut Post, route: usize) -> Vec<String> {
    let mut painted = Vec::new();
    for _ in 0..90 {
        painted.extend(p.frame(vec![]).into_iter().map(|(text, _)| text));
        let play = p.u.play.as_ref().unwrap();
        if !play.reply.is_empty() {
            p.enter();
            continue;
        }
        if play.finished {
            return painted;
        }
        let i = play.idx;
        match play.scene.steps[i].kind.clone() {
            StepKind::Choice { key, opts, .. } => {
                let n = if key.starts_with("h12_") { 0 } else { route % opts.len() };
                p.click(opt_label(&opts[n]));
                assert_eq!(Story::new(&p.store, "main").get(&key).as_ref(), Some(&opts[n].v));
            }
            StepKind::Action { id, .. } if id == "h02_platz" => {
                if Story::new(&p.store, "main").action_done(&play.scene, i) {
                    p.enter();
                } else {
                    p.click(bi("Handtuch aufstellen", "Place the towel"));
                }
            }
            StepKind::Action { id, label: l, .. } => p.click(label(&l, &id)),
            StepKind::Puzzle { id } if !Story::new(&p.store, "main").solved(&id) => {
                let puzzle = story::book().puzzle(&id).unwrap();
                if id.starts_with("H10") {
                    let cards = texts(&puzzle.hard.data["items"]);
                    let order = if id == "H10C" { [2, 0, 1] } else { [1, 2, 0] };
                    for j in order {
                        p.click(&format!("🂠 {}", cards[j]));
                    }
                    p.click(bi("Prüfen", "Check"));
                } else if id == "P03" {
                    p.click(bi("Knifflig", "Tricky"));
                    p.click("A");
                    p.click("B");
                } else {
                    let quiz = puzzle.easy.as_ref().unwrap();
                    p.click(quiz.opts[quiz.answer].get(is_en()));
                }
                assert!(Story::new(&p.store, "main").solved(&id), "unsolved {id}");
            }
            _ => p.enter(),
        }
    }
    let play = p.u.play.as_ref().unwrap();
    panic!("stalled at {} step {}", play.scene.id, play.idx);
}

#[test]
fn post_input_f01_egg_to_all_three_breakfasts() {
    for route in 0..3 {
        let mut p = Post::new("post_f01", true);
        p.ctx.style_mut(|s| s.animation_time = 0.0);
        for n in 1..=12 {
            let id = format!("H{n:02}");
            let title = story::book().scene(&id).unwrap().title.get(is_en());
            if n == 1 {
                p.click(bi("🥚 Hilf dem Ei beim Wackeln", "🥚 Help the egg wobble"));
            } else {
                p.click(&format!("▶ {} – {title}", bi("Weiterlesen", "Continue reading")));
            }
            assert_eq!(p.u.play.as_ref().unwrap().scene.id, id);
            let labels = finish_book_scene(&mut p, route);
            assert!(Story::new(&p.store, "main").done(&id));
            let expected = match n {
                6 if route == 1 => Some(bi("Herr Zimt schließt die Flurtür", "Mr Zimt unlocks")),
                6 => Some(bi("Kylie trägt den Schlüssel", "Kylie carries the key")),
                7 if route == 1 => Some(bi("den Holzlöffel mit dem Fäustling", "the wooden spoon")),
                7 => Some(bi("das Foto des Fäustlings", "photo of the mitten")),
                8 => Some([bi("gegen deinen Arm", "against your arm"), bi("Stichworten", "notes"), bi("Milla geht allein", "Milla sets off on her own")][route]),
                12 => Some([bi("Knopf für die Posttasche", "button for the post bag"), bi("deinen Fingerabdruck", "your fingerprint"), bi("neben ihr einen freien Platz", "free spot beside her")][route]),
                _ => None,
            };
            if let Some(word) = expected {
                assert!(labels.iter().any(|t| t.contains(word)), "{id} missing {word}");
            }
            if n == 12 {
                for word in [
                    [bi("Kleine Untertasse", "Little saucer"), bi("Kanne mit Seilschleife", "Pot with a rope bow"), bi("Buch mit Zettel", "Book with a note")][route],
                    bi("Ein freier Platz · bleibt frei", "One free place · stays free"),
                    bi("Ich passe auf die Tür auf.", "I'll keep an eye on the door."),
                ] {
                    assert!(labels.iter().any(|t| t.contains(word)), "missing {word}");
                }
            }
            p.click(bi("Zurück zur Post", "Back to the post"));
        }
        p.reopen();
        let st = Story::new(&p.store, "main");
        assert!(st.cond("done:H12 & item:kassenbon & item:schlussfoto & item:brief_zukunft & item:posttuer & solved:P03"));
        assert_eq!(st.get("h01_geste").as_deref(), Some(["pfote", "nase", "platz"][route]));
        assert_eq!(st.get("h08_weg").as_deref(), Some(["milla", "luna", "neu"][route]));
        assert_eq!(st.cond("item:schluesselband"), route != 1);
        assert_eq!(st.cond("item:faeustling_loeffel"), route == 1);
        assert_eq!(st.cond("item:foto_faeustling"), route != 1);
        for (i, piece) in ["fruehstueckstisch", "lieferkorb", "leuchtende_fensterbank"].iter().enumerate() {
            assert_eq!(st.cond(&format!("item:{piece}")), i == route);
        }
        assert_eq!(game::pets(&p.store).len(), 1);
    }
}

#[test]
fn post_input_locker_both_openings_and_endings() {
    use crate::windows::house;
    for route in 0..2 {
        let mut p = Post::new("post_locker", false);
        let first = story::book().scene("SF18.0").unwrap();
        assert!(!Story::new(&p.store, "main").available(first));
        Story::new(&p.store, "main").set("scene:H12", "done");
        p.click(bi("📒 Album", "📒 Album"));
        for s in story::book().thread("sf18") {
            p.click(&format!("▶ {}", s.title.get(is_en())));
            let painted = finish_book_scene(&mut p, route);
            if s.id == "SF18.1" {
                assert_eq!(painted.iter().any(|t| t == bi("Die Spur aufnehmen", "Pick up the trail")), route == 1);
            }
            p.click(bi("Zurück zur Post", "Back to the post"));
        }
        house::arrive_story_pieces(&p.cfg, &p.store);
        p.reopen();
        let st = Story::new(&p.store, "main");
        assert!(st.cond("done:SF18.5 & solved:SF18LOCK & item:porto & !done:H13"));
        assert_eq!(st.get("sf18_ende").as_deref(), Some(["abgeben", "behalten"][route]));
        assert_eq!(house::load(&p.cfg, &p.store, 1).placed("porto"), 1);
        assert!(house::use_piece(&p.cfg, &p.store, "porto").is_some());
        assert!(house::porto_barks(&p.cfg, &p.store));
        assert!(house::use_piece(&p.cfg, &p.store, "porto").is_some());
        assert!(!house::porto_barks(&p.cfg, &p.store));
        let line = house::use_piece(&p.cfg, &p.store, "porto").unwrap();
        assert_eq!(line.contains(bi("Papier", "paper")), route == 1);
        assert_eq!(game::pets(&p.store).len(), 1);
    }
}

#[test]
fn post_input_album_trails_and_paired_stamps() {
    let mut p = Post::new("post_look_closely", false);
    p.ctx.style_mut(|s| s.animation_time = 0.0);
    let leave = bi("Den Saal verlassen", "Leave the hall");
    let back = bi("Zur Tür zurückkehren", "Return to the door");
    let paths: &[(&str, &[&str])] = &[
        ("G01", &[bi("🥚 An die Schale klopfen", "🥚 Tap the shell")]),
        ("G02", &[bi("↻ Umdrehen", "↻ Turn over")]),
        ("G03", &[bi("Handschuhe", "Gloves"), bi("🫖 Teekanne", "🫖 Teapot")]),
        ("G04", &[leave, back, leave, back]),
        ("G06", &["Hachi", "Mimi"]),
        ("G07", &["D"]),
        ("G08", &[bi("Ein Messingbolzen", "A brass bolt"), bi("Wo ist die Rosine?", "Where's the raisin?")]),
        ("G09", &[bi("Millas Umschlag hinlegen", "Lay down Milla’s envelope"), bi("Lunas Umschlag darüberlegen", "Place Luna’s envelope on top")]),
        ("G10", &[bi("Unter die Stange schauen", "Look under the rail")]),
        ("G15", &["Hachi", "Kero", "Pao"]),
        ("G16", &["Spooky", "Hachi", "Lotti"]),
        ("G17", &[bi("Schublade öffnen", "Open drawer"), bi("Einlegeboden anheben", "Lift the lining")]),
        ("G18", &["Spooky", "Byte"]),
        ("G19", &[bi("Brief umdrehen", "Turn the letter over"), bi("Die kleine Adresse berühren", "Touch the tiny address")]),
    ];
    let st = Story::new(&p.store, "main");
    for &(id, _) in paths {
        assert_eq!(st.find_secret(id), Discovery::Unavailable, "early {id}");
    }
    for i in 1..=6 {
        st.set(&format!("scene:H{i:02}"), "done");
    }
    for n in [12, 13, 15] {
        st.set(&format!("scene:T{n:02}.3"), "done");
    }
    for n in [3, 6, 8, 10, 12, 15] {
        assert!(st.reward(&format!("T{n:02}"), "stamp"));
    }
    assert_eq!(st.find_secret("G18"), Discovery::Unavailable);
    assert!(st.reward("T07", "stamp"));
    p.click("📒 Album");
    for &(id, path) in paths {
        p.click(trail_target(id));
        for &button in path {
            assert!(!Story::new(&p.store, "main").found(id), "early award {id}");
            p.click(button);
        }
        assert_eq!(p.u.revealed.as_deref(), Some(id));
        if id == "G03" {
            assert!(p.frame(vec![]).iter().any(|(t, _)| t == bi("In der Teekanne erscheint ein Auge.", "An eye appears in the teapot.")));
        }
        p.key(egui::Key::Escape);
        assert!(p.u.revealed.is_none());
        if id == "G03" {
            let st = Story::new(&p.store, "main");
            for i in 7..=12 {
                st.set(&format!("scene:H{i:02}"), "done");
            }
            let sec = story::book().secrets.iter().find(|x| x.id == "G03").unwrap();
            p.click(&format!("✨ G03 · {}", sec.hint.get(is_en())));
            assert!(p.frame(vec![]).iter().any(|(t, _)| t == bi("Milla winkt aus der Spiegelung.", "Milla waves from the reflection.")));
        }
    }
    p.reopen();
    let st = Story::new(&p.store, "main");
    for &(id, _) in paths {
        assert_eq!(st.find_secret(id), Discovery::Known, "lost {id}");
    }
    assert!(st.cond("item:g06_teppich & item:g08_rosinenschachtel & item:g19_tuerschild"));
}

#[test]
fn post_input_g14_night_and_free_fountain() {
    use crate::game::money;
    for empty in [true, false] {
        let mut p = Post::new("post_fountain", false);
        let cash = game::pets(&p.store)[0].cash_account();
        if empty {
            let amount = money::balance(&p.store, &cash);
            money::transfer(&p.store, Some(&cash), Some("bank"), amount, "G14", money::Consent::confirmed()).unwrap();
        }
        let before = (money::balance(&p.store, &cash), money::balance(&p.store, "bank"));
        assert_eq!(before.0 == 0, empty);
        let mut st = Story::new(&p.store, "main");
        st.env.insert("night".into(), "1".into());
        assert_eq!(st.find_secret("G14"), Discovery::Unavailable);
        st.set("scene:T11.3", "done");
        st.env.insert("night".into(), String::new());
        assert_eq!(st.find_secret("G14"), Discovery::Unavailable);
        p.click("📒 Album");
        // Override only the hour fact, independent of the test machine's local clock.
        p.u.pets_at = Some(Instant::now() + Duration::from_secs(60));
        p.u.facts.push(("night".into(), String::new()));
        assert!(p.frame(vec![]).iter().all(|(t, _)| t != trail_target("G14")));
        p.u.facts.last_mut().unwrap().1 = "1".into();
        p.click(trail_target("G14"));
        p.click(bi("Am Brunnenrand Platz nehmen", "Sit by the fountain"));
        assert_eq!(p.u.revealed.as_deref(), Some("G14"));
        p.reopen();
        assert!(Story::new(&p.store, "main").found("G14"));
        assert_eq!(before, (money::balance(&p.store, &cash), money::balance(&p.store, "bank")));
    }
}

#[test]
fn post_input_f10_all_previews_and_explicit_save() {
    let mut p = Post::new("post_f10", false);
    let st = Story::new(&p.store, "main");
    st.set("scene:H12", "done");
    st.set("h10_fest", "A");
    st.set("foto_fest", "C");
    st.set("letter:B06", "1");
    assert!(st.reward("fruehstueckstisch", "furniture") && st.reward("posttuer", "furniture") && st.reward("schlussfoto", "album"));
    let items = st.keys_with_prefix("item:");
    p.click("📒 Album");
    for (fest, key, caption) in [
        ("A", "h12_teller", bi("Am langen Tisch", "At the long table")),
        ("C", "h12_scheibe", bi("Ein Toast von Fenster zu Fenster", "A toast from window to window")),
        ("B", "h12_korb", bi("Ein Korb für vier", "A basket for four")),
    ] {
        let o = choice_opts("H10", "h10_fest").into_iter().find(|o| o.v == fest).unwrap();
        p.click(&format!("{} – {}", bi("Anderes Schlussbild ansehen", "View another final picture"), opt_label(&o)));
        p.play_until(key);
        p.click(opt_label(&choice_opts("H12", key)[0]));
        p.play_until("");
        assert!(p.frame(vec![]).iter().any(|(t, _)| t == caption));
        let st = Story::new(&p.store, "main");
        assert!(st.cond("done:H12 & h10_fest=A & foto_fest=C & letter:B06"));
        assert_eq!(st.keys_with_prefix("item:"), items);
        assert!(st.get(key).is_none());
        if fest == "B" {
            let save = bi("💾 Als Schlussbild speichern", "💾 Save as final picture");
            story::FAIL_AFTER.with(|f| f.set(Some("h10_fest")));
            p.click(save);
            assert!(p.u.choice_failed && Story::new(&p.store, "main").cond("h10_fest=A"));
            p.click(save);
            assert!(!p.u.choice_failed);
        }
        p.click(bi("Zurück zur Post", "Back to the post"));
    }
    p.reopen();
    let st = Story::new(&p.store, "main");
    assert!(st.cond("done:H12 & h10_fest=B & foto_fest=C & letter:B06"));
    assert_eq!(st.keys_with_prefix("item:"), items);
}

#[test]
fn post_input_after_breakfast_notes_photo_and_local_letter() {
    let mut p = Post::new("post_after_breakfast", false);
    p.ctx.style_mut(|s| s.animation_time = 0.0);
    let open = bi("Brief an mein zukünftiges Tier öffnen", "Open letter to my future pet");
    let save = bi("Brief speichern", "Save letter");
    p.click("📒 Album");
    assert!(p.frame(vec![]).iter().all(|(t, _)| t != open));
    let st = Story::new(&p.store, "main");
    st.set("scene:H12", "done");
    st.set("h10_fest", "C");
    assert!(st.reward("schlussfoto", "album") && st.reward("kassenbon", "album") && st.reward("brief_zukunft", "item"));
    for (heading, fragment) in [
        (bi("Kylies Brief unter dem Kissen", "Kylie's letter under the cushion"), bi("An die Post unter meinem Bett", "To the Post under my bed")),
        (bi("Bon der Bäckerei", "Bakery receipt"), bi("2 blaue Briefe", "2 blue letters")),
    ] {
        p.click(heading);
        assert!(p.frame(vec![]).iter().any(|(t, _)| t.contains(fragment)));
    }
    let a = choice_opts("H10", "h10_fest").into_iter().find(|o| o.v == "A").unwrap();
    let button = format!("📷 {}", opt_label(&a));
    story::FAIL_AFTER.with(|f| f.set(Some("foto_fest")));
    p.click(&button);
    assert!(p.u.album_error && Story::new(&p.store, "main").get("foto_fest").is_none());
    p.click(&button);
    p.click(open);
    let letter = "Ein Stuhl am Fenster wartet auf dich.";
    p.frame(vec![egui::Event::Text(letter.into())]);
    story::FAIL_AFTER.with(|f| f.set(Some("future_letter")));
    p.click(save);
    assert!(p.u.album_error && Story::new(&p.store, "main").get("future_letter").is_none());
    assert_eq!(p.u.future_draft.as_deref(), Some(letter));
    p.click(save);
    p.reopen();
    let st = Story::new(&p.store, "main");
    assert!(st.cond("foto_fest=A & h10_fest=C & !item:fruehstueckstisch"));
    assert_eq!(st.get("future_letter").as_deref(), Some(letter));
    assert!(Story::new(&p.store, "sandbox").get("future_letter").is_none());
    p.click("📒 Album");
    let labels = p.frame(vec![]);
    assert!(labels.iter().any(|(t, _)| t == bi("Am langen Tisch", "At the long table")));
    assert!(labels.iter().all(|(t, _)| !t.contains(letter)));
    p.click(open);
    assert_eq!(p.u.future_draft.as_deref(), Some(letter));
    p.click(bi("Änderungen verwerfen", "Discard changes"));
    assert!(p.u.future_draft.is_none());
}

#[test]
fn post_input_kylie_comes_back_once() {
    let mut p = Post::new("post_echo", false);
    let thanks = bi("💛 Danke, Kylie", "💛 Thank you, Kylie");
    let st = Story::new(&p.store, "main");
    st.set("scene:T01.3", "done");
    assert!(st.choose("t01_wahl", "burg"));
    assert!(!p.visible(thanks), "not on the day of the decision");
    Story::new(&p.store, "main").set("decided:t01_wahl", "2020-01-01");
    p.reopen();
    let line = choice_opts("T01.3", "t01_wahl")[1].echo.clone().unwrap();
    assert!(p.visible(line.get(is_en())));
    p.click(thanks);
    assert!(!p.visible(thanks));
    p.reopen();
    assert!(!p.visible(thanks) && !p.visible(line.get(is_en())));
}

/// Every vague hint is reachable by asking again; before that nothing of it is painted.
#[test]
fn post_input_vague_hints_only_on_request() {
    let mut p = Post::new("post_vague", false);
    let ask = bi("💭 Vager Hinweis", "💭 Vague hint");
    Story::new(&p.store, "main").set("found:G01", "1");
    let hints: Vec<String> = story::book().secrets.iter().map(|s| format!("💭 {}", s.vague.get(is_en()))).collect();
    p.click("📒 Album");
    let before = snapshot(&p.store);
    assert!(hints.iter().all(|h| !p.visible(h)));
    let mut told = std::collections::HashSet::new();
    for _ in 0..19 {
        p.click(ask);
        let labels = p.frame(vec![]);
        let now: Vec<&String> = hints.iter().filter(|h| labels.iter().any(|(t, _)| t == *h)).collect();
        assert_eq!(now.len(), 1, "one at a time");
        told.insert(now[0].clone());
        assert!(labels.iter().all(|(t, _)| !story::book().secrets.iter().any(|s| s.id != "G01" && (t.contains(&s.id) || t == trail_target(&s.id)))));
    }
    assert!(told.len() == 19 && !told.contains(&hints[0]), "found ones are not hinted at");
    assert_eq!(snapshot(&p.store), before);
}

#[test]
fn vague_hints_never_repeat_the_trail_object() {
    for s in &story::book().secrets {
        let target = trail_target(&s.id).to_lowercase();
        let vague = s.vague.get(is_en()).to_lowercase();
        assert!(!target.split_whitespace().any(|w| w.chars().count() >= 4 && vague.contains(w)), "{}: {vague} / {target}", s.id);
    }
}

#[test]
fn post_input_encounter_after_each_bonus_ending() {
    for (after, id, key, picks) in [("H13", "N13", "h13_zeichen", vec!["pfote", "stern", "punkt"]), ("SF18.5", "N18", "sf18_ende", vec!["abgeben", "behalten"])] {
        for (route, v) in picks.iter().enumerate() {
            let mut p = Post::new("post_encounter", false);
            let st = Story::new(&p.store, "main");
            st.set(&format!("scene:{after}"), "done");
            st.set(key, v);
            let scene = story::book().scene(id).unwrap();
            let open = format!("▶ {}", scene.title.get(is_en()));
            p.click("📒 Album");
            p.click(&open);
            let painted = finish_book_scene(&mut p, route);
            for x in &scene.steps {
                let Some(w) = x.when.as_deref() else { continue };
                let (StepKind::Dir { text } | StepKind::Say { text, .. }) = &x.kind else { continue };
                assert_eq!(painted.iter().any(|t| t == text.get(is_en())), w == format!("{key}={v}"), "{id} {v}: {w}");
            }
            p.click(bi("Zurück zur Post", "Back to the post"));
            assert!(!p.visible(&open), "told once; it stays under Watch again");
            assert!(p.visible(&format!("▶ {id} · {}", scene.title.get(is_en()))));
        }
    }
}

/// Two reactions are due on the same day. The second click of a double click, or a held Enter
/// key, must not thank Kylie for a line nobody has read.
#[test]
fn post_input_double_click_reads_one_reaction() {
    let mut p = Post::new("post_echo_double", false);
    let thanks = bi("💛 Danke, Kylie", "💛 Thank you, Kylie");
    let st = Story::new(&p.store, "main");
    for (n, scene) in [("t01_wahl", "T01.3"), ("t02_wahl", "T02.3"), ("t03_wahl", "T03.3")] {
        st.set(&format!("scene:{scene}"), "done");
        let v = choice_opts(scene, n)[0].v.clone();
        assert!(st.choose(n, &v));
        st.set(&format!("decided:{n}"), "2020-01-01");
    }
    let pos = p.frame(vec![]).iter().find(|(t, _)| t == thanks).unwrap().1;
    for pressed in [true, false, true, false] {
        let button = egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        p.frame(vec![egui::Event::PointerMoved(pos), button]);
    }
    assert_eq!(Story::new(&p.store, "main").echo().map(|e| e.0), Some("t02_wahl"));
    p.tab_to(thanks, 0, false);
    for repeat in [false, true, true] {
        p.frame(vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat, modifiers: Default::default() }]);
    }
    assert_eq!(Story::new(&p.store, "main").echo().map(|e| e.0), Some("t03_wahl"));
}

/// The new cards stay inside a 360 pixel wide window.
#[test]
fn new_cards_fit_a_narrow_window() {
    let mut p = Post::new("post_narrow", false);
    let st = Story::new(&p.store, "main");
    for s in ["T01.3", "H13", "SF18.5", "H03"] {
        st.set(&format!("scene:{s}"), "done");
    }
    assert!(st.choose("t01_wahl", "burg"));
    st.set("decided:t01_wahl", "2020-01-01");
    st.set("last_puzzle", "P01");
    st.set("hint:P01", "2");
    p.click("📒 Album");
    p.click(bi("💭 Vager Hinweis", "💭 Vague hint"));
    let echo = choice_opts("T01.3", "t01_wahl")[1].echo.clone().unwrap();
    let mine = [echo.get(is_en()), "🧩 ", "💭 ", "💡 ", "👋 ", "🐾 ", "💛 ", "▶ "];
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(360.0, 9000.0))), ..Default::default() };
    for _ in 0..2 {
        let out = p.ctx.run(input.clone(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| p.u.show_post(ui, &p.cfg, &p.store));
        });
        let mut seen = 0;
        for s in out.shapes {
            let egui::Shape::Text(t) = s.shape else { continue };
            let text = t.galley.text();
            if mine.iter().any(|m| text.starts_with(m)) {
                seen += 1;
                assert!(t.pos.x + t.galley.size().x <= 360.0, "{text}: ends at {}", t.pos.x + t.galley.size().x);
            }
        }
        assert!(seen >= 9, "{seen}");
    }
}
