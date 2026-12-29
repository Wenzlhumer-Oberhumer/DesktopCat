use super::*;

impl App {
    /// Actions emitted by the pet/bubble/input/card windows.
    pub(super) fn handle_window_actions(&mut self) {
        let cat_fullscreen_hidden = self.cat_fullscreen_hidden;
        let App { cfg, store, pet, bed, bubble, input_bar, season_world, dialogs, pending_update, current_weather, cfg_dirty, ctx_tracker, bg_tx, win_actions, mischief, play, village, review, yarn, mind, .. } = self;
        // Handle UI window actions
        for act in win_actions.drain(..) {
            match act {
                WindowAction::OpenContextMenu { .. } => {}
                // Only her suitcase is here: it can't be petted, and shaking it offends nobody.
                WindowAction::Petted | WindowAction::Shaken | WindowAction::Thrown if pet.physics.away => {}
                WindowAction::Petted => {
                    let stats = pet_pet(&cfg);
                    pet.physics.care_avg = ((stats.hunger + stats.happiness) as f32) * 0.5;
                    if pet.character_id.starts_with("cat_") {
                        play_sound("purr", Some(&cfg));
                    } else {
                        play_character_sound(&pet.character_id, Some(&cfg));
                    }
                    let _ = add_friendship_points(&store, "bubble", None);
                    crate::game::bonds::learn(store, 1, "cuddly", 1, Local::now().date_naive());
                    if let Some(line) = mischief.petted() {
                        let (ax, ay) = pet.physics.head_anchor();
                        bubble.show(line, ax, ay, Some(4.0));
                    }
                }
                WindowAction::Shaken | WindowAction::Thrown => {
                    let how = if matches!(act, WindowAction::Shaken) { super::mischief::Mean::Shaken } else { super::mischief::Mean::Thrown };
                    crate::game::bonds::learn(store, 1, "cuddly", -1, Local::now().date_naive());
                    if cfg.get_bool("pet.pranks", true) {
                        if let Some(line) = mischief.hurt(how, &mut pet.physics) {
                            let (ax, ay) = pet.physics.head_anchor();
                            bubble.show(line, ax, ay, Some(4.0));
                        }
                    }
                }
                // Single click = quick chat in the speech bubble.
                WindowAction::ClickedCat => {
                    if !cat_fullscreen_hidden {
                        let (ax, ay) = pet.physics.head_anchor();
                        let ph = if i18n::lang() == "en" {
                            "Message your companion..."
                        } else {
                            "Schreib mir etwas..."
                        };
                        input_bar.open(ax, ay, ph);
                    }
                }
                // Double-click = big chat window; replies also show in the bubble.
                WindowAction::DoubleClickedCat => {
                    play_character_sound(&pet.character_id, Some(&cfg));
                    { global_qwen_manager().prewarm(&cfg); dialogs.open(DialogPage::Chat) };
                }
                // The giant size is only for today and never becomes the saved one.
                WindowAction::ScaleChanged(_) if super::play::giant_today(cfg) => {}
                WindowAction::ScaleChanged(s) => {
                    cfg.set_f64("pet.scale", s as f64);
                    *cfg_dirty = true; // flushed ≤1s later / on exit
                }
                WindowAction::MovedCat(x, y) => {
                    cfg.set_i64("pet.x", x as i64);
                    cfg.set_i64("pet.y", y as i64);
                    *cfg_dirty = true; // flushed ≤1s later / on exit
                }
                WindowAction::SaveBedPos(x, y) => {
                    cfg.set_i64("furniture.bed_x", x as i64);
                    cfg.set_i64("furniture.bed_y", y as i64);
                    *cfg_dirty = true; // flushed ≤1s later / on exit
                    // Kylie's bed is her cushion: moving it is the H01 "Rutschen" in the real game.
                    crate::story::fire(&store, &cfg, "cushion_moved");
                }
                WindowAction::ClickedBed => {
                    let (stats, text) = feed_pet(&cfg, Some(&store));
                    if let Some(stats) = stats {
                        bed.set_hunger(stats.hunger as f32);
                        pet.physics.set_reaction(PetState::Eat, 2.2);
                        play_sound("chomp", Some(&cfg));
                    }
                    if !text.is_empty() {
                        let (ax, ay) = pet.physics.head_anchor();
                        bubble.show(&text, ax, ay, Some(5.0));
                    }
                }
                WindowAction::YarnKicked => {
                    pet.physics.set_reaction(PetState::Play, 1.4);
                    play_sound("squeak", Some(&cfg));
                    let _ = store.increment_stat("yarn_catches", 1);
                    if cfg.get_bool("learning.play", false) {
                        store.observe("learning.play", "🧶 Yarn / Wollknäuel");
                    }
                    let _ = add_friendship_points(&store, "yarn", None);
                }
                WindowAction::LaserPounced => {
                    if cfg.get_bool("learning.play", false) {
                        store.observe("learning.play", "Laser");
                    }
                    pet.physics.set_reaction(PetState::Success, 1.1);
                    play_sound("pop", Some(&cfg));
                    let _ = add_friendship_points(&store, "play", None);
                }
                WindowAction::LaserFinished => {}
                WindowAction::SendChat(user_msg) => {
                    // Handle local travel commands here before forwarding text to the model.
                    dialogs.push_chat_user(&user_msg);
                    // "mehr Schnee", "blizzard" … answered locally, never sent to the LLM.
                    if let Some(intent) = crate::season_world::snow::parse_chat_intent(&user_msg) {
                        let (p, reply) = intent.apply(crate::season_world::snow::SnowProfile::from_cfg(cfg));
                        p.store(&cfg);
                        if matches!(intent, crate::season_world::snow::ChatIntent::Preset("off")) {
                            cfg.set_bool("season_world.particles", false);
                            season_world.clear_ledges();
                        } else {
                            cfg.set_bool("season_world.particles", true);
                        }
                        cfg.save();
                        let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                        if self.seasons_only {
                            swc.mode = "world_only".to_string();
                        }
                        season_world.apply_config(&swc, pet.always_on_top);
                        season_world.set_snow(p);
                        dialogs.push_chat_reply(&reply);
                        if !cat_fullscreen_hidden {
                            let (ax, ay) = pet.physics.head_anchor();
                            bubble.show(&reply, ax, ay, Some(6.0));
                        }
                        continue;
                    }
                    // "geh rein" / "go outside" … toggles the indoor room locally.
                    if let Some(inside) = crate::windows::house::parse_chat_intent(&user_msg) {
                        village.leave_for(inside);
                        let reply = crate::windows::house::go(&cfg, inside);
                        dialogs.push_chat_reply(reply);
                        if !cat_fullscreen_hidden {
                            let (ax, ay) = pet.physics.head_anchor();
                            bubble.show(reply, ax, ay, Some(5.0));
                        }
                        continue;
                    }
                    // "geh in die Küche" / "go upstairs" … walks into that room.
                    if let Some(r) = crate::windows::house::parse_room(&user_msg) {
                        if crate::windows::house::enter(&cfg, &store, 1, r) {
                            village.leave_for(true);
                            crate::windows::house::go(&cfg, true);
                            let name = crate::windows::house::ROOMS[r];
                            let reply = format!("{} {}", crate::dialogs::bi(name.1, name.2), crate::dialogs::bi("– bin schon da!", "– here I am!"));
                            dialogs.push_chat_reply(&reply);
                            if !cat_fullscreen_hidden {
                                let (ax, ay) = pet.physics.head_anchor();
                                bubble.show(&reply, ax, ay, Some(5.0));
                            }
                            continue;
                        }
                    }
                    if super::review::parse_chat_intent(&user_msg) {
                        review.open(cfg, store);
                        dialogs.push_chat_reply(crate::dialogs::bi("📖 Setz dich, ich hole das Album!", "📖 Sit down, I’ll get the album!"));
                        continue;
                    }
                    // "geh ins Dorf" / "ab zum Strand": the place comes onto the desktop.
                    if let Some(place) = super::village::parse_chat_intent(&user_msg) {
                        village.go(cfg, place);
                        let reply = crate::dialogs::bi("🏡 Au ja, ich lauf schon los!", "🏡 Oh yes, I’m on my way!");
                        dialogs.push_chat_reply(reply);
                        if !cat_fullscreen_hidden {
                            let (ax, ay) = pet.physics.head_anchor();
                            bubble.show(reply, ax, ay, Some(4.0));
                        }
                        continue;
                    }
                    // Calendar, tasks and stretching answer at once and without the AI.
                    let stretch = super::mind::wants_stretch(&user_msg) && !cat_fullscreen_hidden;
                    if stretch {
                        mind.start_stretch();
                        dialogs.push_chat_reply(crate::dialogs::bi("🧘 Los geht’s, mach mit!", "🧘 Here we go, join in!"));
                        continue;
                    }
                    if let Some(reply) = crate::planner::command(store, &user_msg, Local::now()) {
                        dialogs.push_chat_reply(&reply);
                        if !cat_fullscreen_hidden {
                            let (ax, ay) = pet.physics.head_anchor();
                            bubble.show(&reply, ax, ay, Some(8.0));
                        }
                        continue;
                    }
                    // Short commands ("Sitz!") practise a trick without the AI.
                    if let Some(t) = super::play::parse_trick(&user_msg).filter(|_| !cat_fullscreen_hidden) {
                        let reply = play.trick(t, pet, yarn, store);
                        dialogs.push_chat_reply(reply);
                        let (ax, ay) = pet.physics.head_anchor();
                        bubble.show(reply, ax, ay, Some(4.0));
                        continue;
                    }
                    if cfg.get_bool("pet.pranks", true) {
                        let sorry = super::mischief::is_sorry(&user_msg);
                        let line = if sorry {
                            mischief.apology()
                        } else if super::mischief::is_mean(&user_msg) {
                            mischief.hurt(super::mischief::Mean::Insult, &mut pet.physics)
                        } else {
                            None
                        };
                        if let Some(line) = line {
                            dialogs.push_chat_reply(line);
                            if !cat_fullscreen_hidden {
                                let (ax, ay) = pet.physics.head_anchor();
                                bubble.show(line, ax, ay, Some(5.0));
                            }
                            continue;
                        }
                    }
                    let story = crate::story::Story::new(&store, crate::story::profile(cfg));
                    let question = user_msg.trim_end().ends_with('?') && user_msg.split_whitespace().count() >= 2;
                    let _ = add_friendship_points(&store, if question { "chat_question" } else { "chat" }, None);
                    if let Some(reply) = crate::story::dialogue::guarded_reply(&story, &user_msg, i18n::lang() == "en") {
                        dialogs.push_chat_reply(reply);
                        if !cat_fullscreen_hidden {
                            let (ax, ay) = pet.physics.head_anchor();
                            bubble.show(reply, ax, ay, Some(6.0));
                        }
                        continue;
                    }
                    pet.physics.set_working(35.0);
                    if !cat_fullscreen_hidden {
                        let (ax, ay) = pet.physics.head_anchor();
                        bubble.show("💭 …", ax, ay, Some(60.0));
                    }
                    if !cat_fullscreen_hidden
                        && cfg.get_bool("ai.enabled", true)
                        && global_qwen_manager().status(&cfg) == LocalStatus::ReadyStopped
                    {
                        let (ax, ay) = pet.physics.head_anchor();
                        let wake_msg = if i18n::lang() == "en" {
                            "🧠 Waking up local AI... One moment! 🐾"
                        } else {
                            "🧠 Wecke lokale KI auf... Einen Moment! 🐾"
                        };
                        bubble.show(wake_msg, ax, ay, Some(30.0));
                    }
                    let cfg_bg = cfg.clone();
                    let char_bg = pet.character_id.clone();
                    let save_epoch = cfg.get_bool("learning.chat", false).then(|| store.memory_epoch());
                    let revision = store.mode_revision();
                    let hist_bg = if save_epoch.is_some() { store.recent_messages(6) } else { Vec::new() };
                    let facts_bg = store.relevant_facts(cfg, &user_msg, 8);
                    let care_bg = Some(get_care_stats(&cfg));
                    let season_lbl = if let Some(ref w) = current_weather {
                        format!("{:?} ({})", season_world.active_theme, w.desc)
                    } else {
                        format!("{:?}", season_world.active_theme)
                    };
                    let tx = bg_tx.clone();
                    let msg_clone = user_msg.clone();
                    let mut ctx_line = ctx_tracker.remember_context(cfg, store);
                    if cfg.get_bool("agent.chat_plan", true) {
                        ctx_line.push_str(&crate::agent::plan_line(store, Local::now()));
                    }
                    ctx_line.push_str(&crate::game::bonds::chat_line(store));
                    if save_epoch.is_some() {
                        store.add_message("user", &user_msg, &pet.character_id);
                        if let Some(fact) = crate::chat::extract_memory_fact(&user_msg) {
                            store.add_facts_dedup(&[fact]);
                        }
                    }
                    std::thread::spawn(move || {
                        let meta = chat_meta_for(&char_bg, &cfg_bg);
                        let user_name = cfg_bg.get_str("pet.user_name", "Boss");
                        let tx_part = tx.clone();
                        let mut on_partial = |t: &str| {
                            let _ = tx_part.send(BgResult::ChatPartial(revision, t.to_string()));
                        };
                        let (reply, _) = ask_chat_reply(
                            &cfg_bg,
                            &meta,
                            &user_name,
                            &msg_clone,
                            &hist_bg,
                            &facts_bg,
                            care_bg,
                            Some(&season_lbl),
                            Some(&mut on_partial),
                            &ctx_line,
                        );
                        let _ = tx.send(BgResult::ChatReply {
                            revision,
                            reply,
                            save_epoch,
                        });
                    });
                }
                WindowAction::SubmitInteraction {
                    kind: _,
                    question_key: _,
                    question_text,
                    answer,
                } => {
                    if cfg.get_bool("learning.chat", false) {
                        store.add_fact(&format!("{question_text} → {answer}"), None, "fact");
                    }
                    let _ = add_friendship_points(&store, "curious", None);
                    pet.physics.set_reaction(PetState::Success, 2.5);
                    play_sound("chirp", Some(&cfg));
                    if !cat_fullscreen_hidden {
                        let (ax, ay) = pet.physics.head_anchor();
                        let thanks = if i18n::lang() == "en" {
                            "Thanks for telling me! 💖"
                        } else {
                            "Danke für deine Antwort! 💖"
                        };
                        bubble.show(thanks, ax, ay, Some(4.5));
                    }
                }
                WindowAction::PauseInteractions1h => {
                    let until = Local::now().timestamp() as f64 + 3600.0;
                    cfg.set_f64("daily.interaction_pause_until", until);
                    cfg.save();
                }
                WindowAction::DismissInteraction | WindowAction::DismissSpeech => {}
                WindowAction::InstallUpdateNow => {
                    if let Some((ver, _notes, setup_url, sha_url, patches)) = pending_update.clone() {
                        let tx = bg_tx.clone();
                        std::thread::spawn(move || {
                            // Delta first (#25): a few MB instead of the whole setup.
                            if !patches.is_empty() {
                                let ptx = tx.clone();
                                match crate::updater::apply_delta(&patches, |pct| {
                                    let _ = ptx.send(BgResult::UpdateProgress((pct.max(0) as f32) / 100.0));
                                }) {
                                    Ok(exe) => {
                                        let _ = tx.send(BgResult::DeltaApplied(exe));
                                        return;
                                    }
                                    Err(e) => log_line(&format!("Delta update failed, using full setup: {e}")),
                                }
                            }
                            let res = download_and_verify(
                                &setup_url,
                                &sha_url,
                                &ver,
                                |pct| {
                                    let _ = tx.send(BgResult::UpdateProgress((pct.max(0) as f32) / 100.0));
                                },
                                || {},
                            );
                            match res {
                                Ok(path) => {
                                    let _ = tx.send(BgResult::UpdateReady(path));
                                }
                                Err(e) => {
                                    let _ = tx.send(BgResult::UpdateError(e));
                                }
                            }
                        });
                    }
                }
                WindowAction::UpdateLater => {}
            }
        }
    }
}
