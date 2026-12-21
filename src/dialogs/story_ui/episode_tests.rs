// Two independent games through the real station buttons, easy quizzes and
// choices. Only the intro is skipped. No second adoption or direct step writes.
fn station_episodes(branch: usize) {
    let mut p = Post::new("post_episodes", false);
    p.ctx.style_mut(|style| style.animation_time = 0.0);
    assert!(Story::new(&p.store, "main").skip_intro());
    p.click(bi("🏤 Poststation", "🏤 Post station"));

    for n in 1..=17 {
        let thread = format!("T{n:02}");
        for part in 1..=3 {
            let id = format!("{thread}.{part}");
            let scene = story::book().scene(&id).unwrap();
            p.click(&format!("▶ {}", scene.title.get(is_en())));
            assert_eq!(p.u.play.as_ref().unwrap().scene.id, id);
            for step in &scene.steps {
                if let StepKind::Choice { key, opts, .. } = &step.kind {
                    p.play_until(key);
                    let pick = &opts[branch];
                    p.click(opt_label(pick));
                    assert_eq!(Story::new(&p.store, "main").get(key).as_ref(), Some(&pick.v), "{id} {key}");
                }
            }
            p.play_until("");
            assert!(Story::new(&p.store, "main").done(&id), "{id}");
            p.click(bi("Zurück zur Post", "Back to the post"));
        }
        // Back in the post, the episode's letter arrives right away.
        p.frame(vec![]);
        let st = Story::new(&p.store, "main");
        assert_eq!(st.get(&format!("solved:{thread}")).as_deref(), Some("easy"));
        assert!(st.get(&format!("t{n:02}_wahl")).is_some());
        assert!(st.has_stamp(&thread));
        assert!(st.get(&format!("pending_letter:{thread}")).is_none());
        assert_eq!(p.u.fresh.last(), Some(&format!("B{n:02}")));
    }

    // A cold open must not deliver anything again or change the arrival order.
    let letters: Vec<_> = (1..=17).map(|n| format!("B{n:02}")).collect();
    assert_eq!(Story::new(&p.store, "main").num("wegkarte"), 1);
    assert_eq!(p.u.fresh, letters);
    p.reopen();
    p.frame(vec![]);
    assert!(p.u.fresh.is_empty());
    let st = Story::new(&p.store, "main");
    assert!(st.keys_with_prefix("pending_letter:").is_empty());
    for prefix in ["stamp:T", "letter:B", "claim:letter:B"] {
        assert_eq!(st.keys_with_prefix(prefix).len(), 17, "{prefix}");
    }
    for n in 1..=17 {
        assert!(st.has_stamp(&format!("T{n:02}")));
        assert_eq!(st.num(&format!("claim:reward:T{n:02}")), 1);
        assert_eq!(st.num(&format!("claim:letter:B{n:02}")), 1);
        assert_eq!(st.num(&format!("letter:B{n:02}")), n);
    }
    assert_eq!(game::pets(&p.store).len(), 1);
    check_reunions(&mut p, branch);
}

#[test]
fn post_input_all_episodes_first_choices() {
    station_episodes(0);
}

#[test]
fn post_input_all_episodes_second_choices() {
    station_episodes(1);
}
