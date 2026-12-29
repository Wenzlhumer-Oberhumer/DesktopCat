// Headless egui input tests for the story's puzzle controls.
impl Post {
    fn puzzle_game(tag: &str) -> (Self, impl Drop) {
        let p = Self::new(tag, false);
        p.cfg.set_bool("pet.sound_enabled", false);
        let reduced = crate::theme::force_reduced_motion();
        assert!(crate::theme::reduced_motion());
        p.ctx.style_mut(|s| s.animation_time = 0.0);
        assert!(Story::new(&p.store, "main").skip_intro());
        (p, reduced)
    }

    // Widget tests resume at a real puzzle step. The hard animal and season
    // runs below instead enter the scenes through the station and calendar.
    fn resume_puzzle(&mut self, id: &str) {
        let st = Story::new(&self.store, "main");
        let (s, i) = story::book().scenes.iter().find_map(|s| {
            s.steps.iter().position(|k| matches!(&k.kind, StepKind::Puzzle { id: x } if x == id)).map(|i| (s, i))
        }).unwrap();
        if let Some(fest) = id.strip_prefix("H10") {
            st.set("h10_fest", fest);
        }
        st.set(&format!("scene:{}", s.id), &i.to_string());
        self.u.start(&st, s, false, Vec::new(), None);
        self.frame(vec![]);
        assert_eq!(self.u.pz.id, id);
    }

    fn visible(&mut self, text: &str) -> bool {
        self.frame(vec![]).iter().any(|(t, _)| t == text)
    }

    // Reach controls using Tab alone. Match the focused widget against the
    // painted caption (or row label for a field), never request focus by ID.
    fn tab_to(&mut self, caption: &str, nth: usize, adjacent: bool) {
        for _ in 0..55 {
            let labels = self.frame(vec![]);
            let pos = labels.iter().filter(|(t, _)| t == caption).nth(nth)
                .unwrap_or_else(|| panic!("{}: missing {caption} #{nth} in {labels:?}", self.u.pz.id)).1;
            if let Some(r) = self.ctx.memory(|m| m.focused()).and_then(|id| self.ctx.read_response(id)) {
                if (!adjacent && r.rect.contains(pos))
                    || (adjacent && r.rect.left() > pos.x && (r.rect.center().y - pos.y).abs() < 7.0)
                {
                    return;
                }
            }
            self.key(egui::Key::Tab);
        }
        panic!("{}: Tab did not reach {caption} #{nth}", self.u.pz.id);
    }

    fn press_puzzle(&mut self, caption: &str) {
        self.tab_to(caption, 0, false);
        self.enter();
    }

    fn type_puzzle(&mut self, caption: &str, text: &str, adjacent: bool) {
        self.tab_to(caption, 0, adjacent);
        self.frame(vec![egui::Event::Text(text.into())]);
    }

    fn check_hard(&mut self, id: &str) {
        let practising_after_easy = self.u.pz.practice;
        let puzzle = story::book().puzzle(id).unwrap();
        if puzzle.easy.is_some() {
            self.press_puzzle(bi("Knifflig", "Tricky"));
        }
        let d = &puzzle.hard.data;
        let check = bi("Prüfen", "Check");
        let undo = bi("↶ Zug zurück", "↶ Undo move");
        let reset = bi("Neu aufstellen", "Set up again");
        // Independent inputs from the walkthrough, including repeated
        // sequence cards, signed turns, leading zeros and a letter field.
        match puzzle.hard.kind.as_str() {
            "order" | "seq" | "free" => {
                let items = texts(&d[if id == "T02" { "symbols" } else { "items" }]);
                let order: &[usize] = match id {
                    "T01" => &[1, 0, 2],
                    "T02" => &[1, 0, 1, 2, 2],
                    "T04" | "T15" => &[0, 1, 2, 3],
                    "P01" => &[2, 3, 0, 1],
                    "S2" | "S4" => &[2, 0, 1],
                    "H10A" | "H10B" | "S3" | "S7" => &[1, 2, 0],
                    "S5" | "H10C" => &[2, 1, 0],
                    _ => panic!("{id}"),
                };
                if id == "P01" {
                    self.press_puzzle(&format!("🂠 {}", items[0]));
                    self.press_puzzle("✖");
                    assert!(self.u.pz.order.is_empty());
                }
                for &index in order {
                    self.press_puzzle(&format!("🂠 {}", items[index]));
                }
                assert_eq!(self.u.pz.order, order);
                if id == "P01" {
                    self.press_puzzle("▼");
                    self.press_puzzle(check);
                    assert!(self.u.pz.msg.is_some());
                    self.tab_to("▲", 1, false);
                    self.enter();
                }
                self.press_puzzle(check);
            }
            "numbers" => {
                let values = match id {
                    "T05" => "+7 −1 +4",
                    "T09" => "00 15",
                    "T10" => "C 7",
                    "T11" => "5 2 7",
                    "T12" => "12 6",
                    "T14" => "4 5 2",
                    "T16" => "5 6",
                    "T17" => "2 4 3 5",
                    "M01" => "1 2 3 4 1 2 3 4",
                    "SF18LOCK" => "3 2 5",
                    _ => panic!("{id}"),
                };
                for (field, value) in texts(&d["fields"]).iter().zip(values.split_whitespace()) {
                    self.type_puzzle(field, value, true);
                }
                assert_eq!(self.u.pz.fields.join(" "), values, "{id}");
                self.press_puzzle(check);
            }
            "pick" => {
                let i = match id { "P02" => 3, "T08" => 0, "T13" | "S6" => 2, _ => panic!("{id}") };
                self.press_puzzle(&texts(&d["opts"])[i]);
            }
            "grid" => {
                assert!(self.visible(bi("B2 ✖ zu", "B2 ✖ blocked")));
                self.press_puzzle("B1");
                self.press_puzzle(check);
                assert!(self.u.pz.msg.is_some());
                self.press_puzzle(undo);
                assert!(self.u.pz.path.is_empty());
                self.press_puzzle("A1");
                self.press_puzzle(reset);
                for cell in ["A2", "A1", "B1", bi("C1 Ziel", "C1 goal")] {
                    self.press_puzzle(cell);
                }
                self.press_puzzle(check);
            }
            "bits" => {
                let names = texts(&d["labels"]);
                for i in [2, if id == "S1" { 5 } else { 3 }] {
                    let name = names.get(i-1).cloned().unwrap_or_else(|| i.to_string());
                    self.press_puzzle(&format!("{name}: {}", bi("AUS", "OFF")));
                }
                self.press_puzzle(check);
            }
            "text" => {
                self.type_puzzle(bi("Lösungswort", "Answer"), bi("Schild", "Sign"), false);
                self.press_puzzle(check);
            }
            "toggles" => {
                for action in ["A", undo, "A", reset, "B", "A"] {
                    self.press_puzzle(action);
                }
            }
            "lights" => {
                let start = [true, false, true, true, false, true, false, false, true];
                for action in [undo, reset] {
                    self.press_puzzle("🟨 1");
                    self.press_puzzle(action);
                    assert!(self.u.pz.presses.is_empty());
                }
                for (moves, i) in [9, 7, 4, 2, 1].into_iter().enumerate() {
                    let lit = puzzles::lights_state(&start, &self.u.pz.presses);
                    let list = (1..=9).filter(|n| lit[*n-1]).map(|n| n.to_string()).collect::<Vec<_>>().join(", ");
                    assert!(self.visible(&format!("{}: {list}   ·   {}: {moves}", bi("Leuchtende Fenster", "Lit windows"), bi("Züge", "Moves"))));
                    self.press_puzzle(&format!("{} {i}", if lit[i-1] { "🟨" } else { "⬛" }));
                }
            }
            "phrase" => {
                for _ in 0..2 {
                    self.press_puzzle(bi("🚪 Klopfen", "🚪 Knock"));
                }
                for card in texts(&d["cards"]) {
                    self.press_puzzle(&card);
                }
                self.press_puzzle(check);
            }
            _ => panic!("{id}"),
        }
        assert!(!self.u.pz.practice, "{id} practice did not finish");
        self.assert_method(id, if practising_after_easy { "easy" } else { "hard" });
    }

    fn assert_method(&self, id: &str, method: &str) {
        assert_eq!(Story::new(&self.store, "main").get(&format!("solved:{id}")).as_deref(), Some(method), "{id} {:?}", self.u.pz.msg);
    }

    fn play_hard(&mut self, scene_id: &str, id: &str) {
        let scene = story::book().scene(scene_id).unwrap();
        self.click(&format!("▶ {}", scene.title.get(is_en())));
        for _ in 0..60 {
            let p = self.u.play.as_ref().unwrap();
            if p.reply.is_empty() {
                match &p.scene.steps[p.idx].kind {
                    StepKind::Puzzle { id: key } => {
                        assert_eq!(key, id);
                        self.check_hard(id);
                        self.play_until("");
                        assert!(Story::new(&self.store, "main").done(scene_id));
                        self.click(bi("Zurück zur Post", "Back to the post"));
                        return;
                    }
                    StepKind::Action { id, label: l, .. } => {
                        let title = label(l, id).to_string();
                        self.press_puzzle(&title);
                        continue;
                    }
                    StepKind::Choice { opts, .. } => {
                        let title = opt_label(&opts[0]).to_string();
                        self.press_puzzle(&title);
                        continue;
                    }
                    _ => {}
                }
            }
            self.enter();
        }
        panic!("{scene_id} did not reach {id}");
    }
}

#[test]
fn puzzle_input_animals_hard() {
    let (mut p, _motion) = Post::puzzle_game("puzzle_animals");
    p.click(bi("🏤 Poststation", "🏤 Post station"));
    for n in 1..=17 {
        let id = format!("T{n:02}");
        for part in 1..=3 {
            let scene_id = format!("{id}.{part}");
            if part == 2 {
                p.play_hard(&scene_id, &id);
            } else {
                let scene = story::book().scene(&scene_id).unwrap();
                p.click(&format!("▶ {}", scene.title.get(is_en())));
                p.play_until("");
                p.click(bi("Zurück zur Post", "Back to the post"));
            }
        }
        assert!(Story::new(&p.store, "main").has_stamp(&id));
    }
}

#[test]
fn puzzle_input_seasons() {
    let (mut p, _motion) = Post::puzzle_game("puzzle_seasons");
    p.click(bi("🍂 Jahreszeiten", "🍂 Seasons"));
    for (i, theme) in ["winter", "spring", "summer", "autumn", "halloween", "new_year", "starry_night"].iter().enumerate() {
        let id = format!("S{}", i+1);
        p.cfg.set_str("season_world.theme", theme);
        p.play_hard(&id, &id);
        assert!(Story::new(&p.store, "main").has_stamp(&id));
    }
}

#[test]
fn puzzle_input_story_and_bonus_hard() {
    let (mut p, _motion) = Post::puzzle_game("puzzle_hard");
    for id in ["P01", "P02", "P03", "H10A", "H10B", "H10C", "H13CODE", "M01", "M03", "SF18LOCK"] {
        p.resume_puzzle(id);
        p.check_hard(id);
    }
}

#[test]
fn puzzle_input_easy_and_practice() {
    let (mut p, _motion) = Post::puzzle_game("puzzle_easy");
    let practise = bi("🧩 Zum Üben noch einmal", "🧩 Practise again");
    let mut count = 0;
    for puzzle in &story::book().puzzles {
        let Some(e) = &puzzle.easy else { continue };
        let id = &puzzle.id;
        p.resume_puzzle(id);
        p.click(e.opts[(e.answer+1) % e.opts.len()].get(is_en()));
        assert!(p.u.pz.msg.is_some() && !Story::new(&p.store, "main").solved(id), "{id}");
        p.click(e.opts[e.answer].get(is_en()));
        p.assert_method(id, "easy");
        p.click(practise);
        assert!(p.u.pz.practice, "{id}");
        if id.starts_with('T') {
            p.check_hard(id);
        } else {
            p.click(e.opts[e.answer].get(is_en()));
        }
        assert!(!p.u.pz.practice, "{id}");
        p.assert_method(id, "easy");
        count += 1;
    }
    assert_eq!(count, 30);
}

#[test]
fn puzzle_input_hints_and_together() {
    let (mut p, _motion) = Post::puzzle_game("puzzle_help");
    let together = bi("🤝 Gemeinsam lösen", "🤝 Solve together");
    let done = bi("✔ Gemeinsam gelöst", "✔ Solved together");
    assert_eq!(story::book().puzzles.len(), 41);
    for puzzle in &story::book().puzzles {
        let id = &puzzle.id;
        p.resume_puzzle(id);
        if puzzle.easy.is_some() {
            p.click(bi("Knifflig", "Tricky"));
        }
        assert_eq!(puzzle.hints.len(), 2, "{id}");
        for (i, h) in puzzle.hints.iter().enumerate() {
            assert!(!p.visible(together));
            let caption = format!("💡 {} {}", bi("Hinweis", "Hint"), i+1);
            p.click(&caption);
            if id == "M01" && i == 0 {
                p.reopen();
                p.resume_puzzle(id);
                p.click(bi("Knifflig", "Tricky"));
            }
            let voice = if i == 0 { bi("Kylie stupst dich an", "Kylie nudges you") }
                else { bi("Kylie probiert es selbst", "Kylie gives it a try") };
            assert!(p.visible(&format!("💡 {voice} · {}", h.get(is_en()))), "{id}");
            assert_eq!(Story::new(&p.store, "main").num(&format!("hint:{id}")), (i+1) as i64);
        }
        p.click(together);
        for (i, line) in puzzle.solution.get(is_en()).lines().filter(|l| !l.trim().is_empty()).enumerate() {
            if i != 0 {
                assert!(!p.visible(done));
                p.click(bi("Nächster Schritt", "Next step"));
            }
            assert!(p.visible(&format!("➜ {line}")), "{id}: {line}");
        }
        assert!(!Story::new(&p.store, "main").solved(id));
        p.click(done);
        p.assert_method(id, "together");
        if let Some(e) = &puzzle.easy {
            p.click(bi("🧩 Zum Üben noch einmal", "🧩 Practise again"));
            p.click(e.opts[e.answer].get(is_en()));
            p.assert_method(id, "together");
        }
    }
}

#[test]
fn puzzle_input_m02_two_weighings_restart_and_retry() {
    let (mut p, _motion) = Post::puzzle_game("puzzle_balance");
    let left = bi("links", "left");
    let right = bi("rechts", "right");
    let weigh = |used| format!("⚖ {} ({used}/2)", bi("Wiegen", "Weigh"));
    let get = |p: &Post, k: &str| Story::new(&p.store, "main").get(&format!("puzzle:M02:{k}"));
    let outcome = |text: &str| {
        [bi("links ist schwerer", "left is heavier"), bi("rechts ist schwerer", "right is heavier"),
         bi("beide gleich schwer", "both weigh the same")].iter().position(|&s| text.ends_with(s)).unwrap()
    };
    p.resume_puzzle("M02");
    story::FAIL_AFTER.with(|f| f.set(Some("puzzle:M02:heavy")));
    p.press_puzzle(bi("Knifflig", "Tricky"));
    // The failed frame must not have cached the rolled-back target.
    assert_eq!(p.u.pz.heavy.map(|n| n.to_string()), get(&p, "heavy"));
    p.press_puzzle(bi("Neu aufstellen", "Set up again"));
    let heavy = get(&p, "heavy").unwrap();
    for i in 0..6 {
        p.tab_to(if i < 3 { left } else { right }, i, false);
        p.enter();
    }
    story::FAIL_AFTER.with(|f| f.set(Some("puzzle:M02:weighed")));
    p.press_puzzle(&weigh(0));
    assert!(p.u.pz.weighed.is_empty() && get(&p, "weighed").is_none());
    p.press_puzzle(&weigh(0));
    let first = get(&p, "weighed").unwrap();
    assert!(first.starts_with("1,2,3 | 4,5,6 → "));
    p.reopen();
    p.resume_puzzle("M02");
    p.press_puzzle(bi("Knifflig", "Tricky"));
    assert_eq!(get(&p, "heavy").as_deref(), Some(heavy.as_str()));
    assert!(p.visible(&format!("⚖ {first}")));
    // Infer both the group and the parcel solely from the visible results.
    let base = [0, 3, 6][outcome(&first)];
    for (i, pan) in [(base, left), (base+1, right)] {
        p.tab_to(pan, i, false);
        p.enter();
    }
    p.press_puzzle(&weigh(1));
    let history = get(&p, "weighed").unwrap();
    let second = history.lines().nth(1).unwrap();
    assert!(p.visible(&format!("⚖ {second}")));
    p.click(&weigh(2));
    assert_eq!(p.u.pz.weighed.len(), 2);
    let parcel = 1 + base + outcome(second);
    p.press_puzzle(&parcel.to_string());
    p.type_puzzle(bi("Wie oft muss man mindestens wiegen, um es sicher zu finden?", "How many weighings are always enough at least?"), "2", true);
    let check = bi("Prüfen", "Check");
    story::FAIL_AFTER.with(|f| f.set(Some("solved:M02")));
    p.press_puzzle(check);
    assert!(!Story::new(&p.store, "main").solved("M02"));
    assert_eq!(get(&p, "heavy"), Some(heavy));
    assert_eq!(get(&p, "weighed"), Some(history));
    assert_eq!(p.u.pz.msg, Some(StoryUi::puzzle_save_error()));
    p.press_puzzle(check);
    p.assert_method("M02", "hard");
    assert!(get(&p, "heavy").is_none() && get(&p, "weighed").is_none());
    p.press_puzzle(bi("🧩 Zum Üben noch einmal", "🧩 Practise again"));
    p.press_puzzle(bi("Knifflig", "Tricky"));
    p.press_puzzle(bi("Neu aufstellen", "Set up again"));
    assert!(p.u.pz.practice && p.u.pz.hard);
    assert!(p.visible(&weigh(0)));
    p.assert_method("M02", "hard");
}

#[test]
fn puzzle_input_replay_practice_writes_nothing_and_can_be_left() {
    let (mut p, _motion) = Post::puzzle_game("puzzle_replay_practice");
    let practise = bi("🧩 Zum Üben noch einmal", "🧩 Practise again");
    let stop = bi("Üben beenden", "Stop practising");
    let m02 = story::book().puzzle("M02").unwrap();
    let e = m02.easy.as_ref().unwrap();
    p.resume_puzzle("M02");
    p.click(e.opts[e.answer].get(is_en()));
    // Album replay at the solved puzzle step.
    let mut play = p.u.play.clone().unwrap();
    play.idx = play.scene.steps.iter().position(|k| matches!(&k.kind, StepKind::Puzzle { id } if id == "M02")).unwrap();
    play.replay = true;
    play.finished = false;
    p.u.play = Some(play);
    p.u.pz = Pz::default();
    let before = snapshot(&p.store);
    p.click(practise);
    p.press_puzzle(bi("Knifflig", "Tricky"));
    let hint = format!("💡 {} 1", bi("Hinweis", "Hint"));
    p.click(&hint);
    let spoken = format!("💡 {} · {}", bi("Kylie stupst dich an", "Kylie nudges you"), m02.hints[0].get(is_en()));
    assert!(p.visible(&spoken));
    for i in 0..2 {
        p.tab_to(if i == 0 { bi("links", "left") } else { bi("rechts", "right") }, i, false);
        p.enter();
    }
    p.press_puzzle(&format!("⚖ {} (0/2)", bi("Wiegen", "Weigh")));
    assert_eq!(p.u.pz.weighed.len(), 1);
    assert_eq!(snapshot(&p.store), before, "replay practice saves no hint, target or weighing");
    p.press_puzzle(bi("Neu aufstellen", "Set up again"));
    assert!(p.u.pz.weighed.is_empty());
    assert!(p.visible(&spoken), "a new attempt keeps the hint");
    // Practice never traps the step: leave it without solving, and Enter continues again.
    p.click(stop);
    assert!(!p.u.pz.practice && p.visible(bi("Weiter ⏎", "Continue ⏎")));
    let at = p.u.play.clone().unwrap();
    p.enter();
    assert!(p.u.play.as_ref().unwrap().idx > at.idx);
    // Reopening the scene never resumes practice.
    p.u.play = Some(at);
    p.click(practise);
    let (st, s) = (Story::new(&p.store, "main"), p.u.play.clone().unwrap().scene);
    p.u.start(&st, &s, true, Vec::new(), None);
    assert!(!p.u.pz.practice);
}

/// The album leads back to the last puzzle, open or solved, and keeps the hints after a restart.
#[test]
fn album_finds_the_last_puzzle_with_its_hints() {
    let (mut p, _motion) = Post::puzzle_game("puzzle_last");
    let heading = bi("🧩 Letztes Rätsel", "🧩 Last puzzle");
    let hint = |id: &str| format!("💡 {} · {}", bi("Kylie stupst dich an", "Kylie nudges you"), story::book().puzzle(id).unwrap().hints[0].get(is_en()));
    p.click("📒 Album");
    assert!(!p.visible(heading));
    p.resume_puzzle("T02");
    p.resume_puzzle("P01");
    Story::new(&p.store, "main").set("scene:H03", "done"); // P01 sits in H04
    p.click(&format!("💡 {} 1", bi("Hinweis", "Hint")));
    p.reopen();
    p.click("📒 Album");
    assert!(p.visible(heading) && p.visible(&hint("P01")));
    p.click(bi("▶ Weiterrätseln", "▶ Keep puzzling"));
    assert!(p.u.pz.id == "P01" || p.visible(&hint("P01")));
    assert!(!p.u.play.as_ref().unwrap().replay && p.visible(&hint("P01")));
    p.check_hard("P01");
    p.reopen();
    Story::new(&p.store, "main").set("scene:H04", "done"); // practice only opens once the scene is over
    p.click("📒 Album");
    assert!(p.visible(&hint("P01")));
    let before = snapshot(&p.store);
    p.click(bi("🧩 Noch einmal üben", "🧩 Practise it again"));
    assert!(p.u.play.as_ref().unwrap().replay && p.u.pz.practice && p.visible(&hint("P01")));
    let e = story::book().puzzle("P01").unwrap().easy.as_ref().unwrap();
    p.click(e.opts[e.answer].get(is_en()));
    assert_eq!(snapshot(&p.store), before, "practice from the album saves nothing");
}

/// H10B sits in H10 and H12: a party changed at the start of H12 leads back to H12.
#[test]
fn last_puzzle_opens_the_scene_that_waits_for_it() {
    let mut p = Post::new("puzzle_last_h12", false);
    let st = Story::new(&p.store, "main");
    for n in 1..=11 {
        st.set(&format!("scene:H{n:02}"), "done");
    }
    st.set("solved:H10A", "hard");
    st.set("h10_fest", "B");
    st.set("last_puzzle", "H10B");
    st.set("scene:H12", "2");
    p.click("📒 Album");
    p.click(bi("▶ Weiterrätseln", "▶ Keep puzzling"));
    p.frame(vec![]);
    let play = p.u.play.as_ref().unwrap();
    assert!(play.scene.id == "H12" && !play.replay && p.u.pz.id == "H10B");
}

/// Solved in the middle of a scene that is not finished: go on for real. A practice replay
/// would walk into lines the player has not reached.
#[test]
fn last_puzzle_of_an_unfinished_scene_never_replays_ahead() {
    let (mut p, _motion) = Post::puzzle_game("puzzle_last_open_scene");
    Story::new(&p.store, "main").set("scene:H03", "done");
    p.resume_puzzle("P01");
    p.check_hard("P01");
    p.reopen();
    p.click("📒 Album");
    assert!(!p.visible(bi("🧩 Noch einmal üben", "🧩 Practise it again")));
    p.click(bi("▶ Weiterlesen", "▶ Continue reading"));
    assert!(!p.u.play.as_ref().unwrap().replay);
}

/// The door riddle is played in the album: its card names neither H13 nor skips the door.
/// A damaged entry falls back to the newest solve.
#[test]
fn last_puzzle_at_the_door_and_damaged() {
    let mut p = Post::new("puzzle_last_door", false);
    let st = Story::new(&p.store, "main");
    st.set("solved:P01", "hard");
    st.set("last_puzzle", "weg");
    assert_eq!(st.last_puzzle().map(|(x, _)| x.id.as_str()), Some("P01"));
    st.set("scene:H12", "done");
    for i in 1..=17 {
        st.set(&format!("stamp:T{i:02}"), "1");
    }
    for i in 1..=7 {
        st.set(&format!("stamp:S{i}"), "1");
    }
    st.set("last_puzzle", "H13CODE");
    p.click("📒 Album");
    let title = story::book().scene("H13").unwrap().title.get(is_en());
    assert!(!p.frame(vec![]).iter().any(|(t, _)| t.contains(title)));
    p.click(bi("▶ Weiterrätseln", "▶ Keep puzzling"));
    p.frame(vec![]);
    assert!(p.u.play.is_none() && p.u.door && p.u.pz.id == "H13CODE");
}
