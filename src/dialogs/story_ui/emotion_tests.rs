// Story voices, visits and visual feedback.
fn check_reunions(p: &mut Post, branch: usize) {
    p.click(bi("🏤 Poststation", "🏤 Post station"));
    let before = snapshot(&p.store);
    let age = game::pets(&p.store)[0].days;
    for (i, c) in CHARACTERS.iter().take(17).enumerate() {
        let t = format!("T{:02}", i + 1);
        let choice = Story::new(&p.store, "main").get(&format!("t{:02}_wahl", i+1)).unwrap();
        p.click(&format!("{} · {}", c.name, bi("Noch einmal vorbeischauen", "Drop by again")));
        assert_eq!(p.u.visiting.as_deref(), Some(t.as_str()));
        assert!(p.u.together_since.is_none());
        match t.as_str() {
            "T06" => {
                p.click(bi("Einen Moment bleiben", "Stay a moment"));
                assert!(p.u.pause_until.unwrap() > Instant::now());
                p.u.pause_until = Some(Instant::now());
                let expected = if branch == 0 {bi("Umarmung", "hug")} else {bi("nickt", "nods")};
                assert!(p.frame(vec![]).iter().any(|(s,_)| s.contains(expected)));
            }
            "T09" => {
                p.click(if choice == "naht" { "┄ ?" } else { "✉ 8" });
                assert_eq!(p.u.stitch, Some(if branch == 0 {8} else {9}));
            }
            _ => {
                let m = reunions::moment(&t, &choice, is_en()).unwrap_or_else(|| panic!("{t}: {choice}"));
                let translated = reunions::moment(&t, &choice, !is_en()).unwrap();
                assert_ne!(m.reply, translated.reply);
                assert!(p.frame(vec![]).iter().any(|(s,_)| s == m.opening));
                p.click(m.gesture);
                assert!(p.frame(vec![]).iter().any(|(s,_)| s == m.reply), "{t}");
            }
        }
        assert!(p.u.together_since.is_some());
    }
    assert_eq!(snapshot(&p.store), before);
    assert_eq!(game::pets(&p.store)[0].days, age);
}

#[test]
fn f03_baby_keeps_full_caption_and_original_portrait() {
    let mut p = Post::new("f03_baby", true);
    p.frame(vec![]);
    let mut pet = game::pets(&p.store).remove(0);
    assert_eq!(pet.species, "cat_mochi");
    pet.days = Speed::from_cfg(&p.cfg).days_for(Stage::Baby, 0.1);
    let (step, who, longest) = story::book().scenes.iter().flat_map(|s| &s.steps).filter_map(|s| {
        if let StepKind::Say {who, text, ..} = &s.kind {
            species_of(who).map(|id| (s,id,text.get(is_en())))
        } else {None}
    }).max_by_key(|(_,_,s)| s.chars().count()).unwrap();
    assert!(longest.chars().count() > 40);
    let kylie = story::book().scenes.iter().flat_map(|s| &s.steps).filter(|s| !s.companion).filter_map(|s| {
        if let StepKind::Say {who, text, ..} = &s.kind {
            (who == "kylie").then(|| (s,"cat_mochi",text.get(is_en())))
        } else {None}
    }).max_by_key(|(_,_,s)| s.chars().count()).unwrap();
    p.u.portraits.clear();
    for (line, species, text) in [kylie,(step,who,longest)] {
        pet.species = species.to_owned();
        p.u.pets = vec![pet.clone()];
        assert_eq!(p.u.stage_of(species, &p.cfg), Stage::Baby);
        let output = p.ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| p.u.line(ui,&p.cfg,line,None));
        });
        let painted: Vec<_> = output.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.text()), _ => None,
        }).collect();
        assert!(painted.contains(&baby_sound(species,Stage::Baby)));
        assert!(painted.iter().any(|s| s.ends_with(text)), "{species} {painted:?}");
        let id = p.u.portraits.get(species).unwrap().id();
        assert!(output.shapes.iter().any(|s| s.shape.texture_id() == id));
        if std::ptr::eq(line, kylie.0) {
            let expected = pixmap_to_color_image(&crate::sprites::render_preview(120, "cat_mochi", "", 0.0));
            let (_,image) = output.textures_delta.set.iter().find(|(k,_)| *k == id).expect("Kylie portrait");
            let egui::ImageData::Color(img) = &image.image else { panic!("unexpected font instead of portrait") };
            assert!(img.pixels == expected.pixels);
        }
    }
}

#[test]
fn f07_early_questions_and_model_guesses_do_not_reveal_the_bell_or_mail() {
    use story::dialogue::{guarded_reply,variant_allowed};
    let p = Post::new("f07",false);
    let st = Story::new(&p.store,"main");
    for (msg,en) in [("Was steckt in der Glocke?",false), ("Is a mitten inside the bell?",true),
        ("Kennst du die Vermerke auf den blauen Briefen?",false),("What is on Luna’s envelope?",true)] {
        let answer = guarded_reply(&st, msg,en).unwrap();
        assert!(variant_allowed(&st,answer));
    }
    assert!(guarded_reply(&st,"Ist Luna schon wach?",false).is_none());
    assert!(!variant_allowed(&st, "The bell contains a mitten."));
    assert!(!variant_allowed(&st, "Es ist ein roter Fäustling."));
    assert!(!variant_allowed(&st, "Please deliver once Luna has written to me first."));
    assert!(variant_allowed(&st,"Ich hab da etwas rascheln hören."));
    st.set("scene:H06","done");
    assert!(guarded_reply(&st,"Was steckt in der Glocke?",false).is_none());
    assert!(guarded_reply(&st,"Was steht auf den blauen Briefen?",false).is_some());
    st.set("scene:H08","done");
    assert!(guarded_reply(&st,"What is on Luna’s envelope?",true).is_none());
    assert!(!variant_allowed(&st,"<tool>timer</tool>"));
}

#[test]
fn story_ai_variant_is_optional_and_never_replaces_the_original() {
    let mut p = Post::new("ai_optional",false);
    p.frame(vec![]);
    let scene = story::book().scene("H01").unwrap();
    let (idx, original) = scene.steps.iter().enumerate().find_map(|(i,s)| {
        if let StepKind::Say {who, text, ..} = &s.kind {
            (who == "kylie").then(|| (i,text.get(is_en())))
        } else {None}
    }).unwrap();
    let st = Story::new(&p.store,"main");
    p.u.start(&st,scene,true,vec![],None);
    p.u.play.as_mut().unwrap().idx = idx;
    let before = snapshot(&p.store);
    p.cfg.set_bool("ai.enabled",true);
    let variant = bi("Deine Hand ist warm.", "Your hand is warm.");
    for (answer,accept) in [(None,false), (Some("A red mitten."),false), (Some(variant),true)] {
        let (tx,rx) = mpsc::channel();
        tx.send(answer.map(str::to_owned)).unwrap();
        p.u.ai = Some(AiJob {key: (scene.id.clone(),idx),rx});
        let labels = p.frame(vec![]);
        assert!(labels.iter().any(|(s,_)| s==original));
        assert_eq!(labels.iter().any(|(s,_)| s==variant),accept);
        assert!(!labels.iter().any(|(s,_)| s=="A red mitten."));
        assert!(p.u.ai.is_none());
    }
    p.cfg.set_bool("ai.enabled",false);
    let labels = p.frame(vec![]);
    assert!(labels.iter().any(|(s,_)| s==original));
    assert!(!labels.iter().any(|(s,_)| s==variant));
    assert_eq!(snapshot(&p.store),before);
}

#[test]
fn story_english_pairs_and_ticket_match_the_player_input() {
    if std::env::var("DESKTOPCAT_TEST_LANG").as_deref() == Ok("en") {
        assert!(is_en());
    }
    fn scan(v: &Value, path: &str) -> usize {
        match v {
            Value::Object(map) => {
                let paired = map.contains_key("de") || map.contains_key("en");
                if paired {
                    for lang in ["de","en"] {
                        assert!(v[lang].as_str().is_some_and(|s| !s.trim().is_empty()), "{path} {lang}");
                    }
                }
                usize::from(paired) + map.iter().map(|(k,x)| scan(x,&format!("{path}/{k}"))).sum::<usize>()
            }
            Value::Array(items) => items.iter().map(|x| scan(x,path)).sum(),
            _ => 0
        }
    }
    let count: usize = story::sources().iter().map(|(name,data)| scan(&serde_json::from_str(data).unwrap(),name)).sum();
    assert!(count >= 1600);
    let t = story::book().puzzle("T07").unwrap();
    assert_eq!(t.hard.data["shown"]["en"],"OHJT");
    assert!(t.hard.q.en.contains("OHJT"));
    assert!(puzzles::check(t,&Answer::Text("SIGN".into()),true));
    assert!(!puzzles::check(t,&Answer::Text("OHJT".into()),true));
}
