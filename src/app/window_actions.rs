use super::*;

impl App {
    /// Actions emitted by the pet/bubble/input/card windows.
    pub(super) fn handle_window_actions(&mut self) {
        let cat_fullscreen_hidden = self.cat_fullscreen_hidden;
        let App { cfg, store, pet, bed, bubble, input_bar, season_world, dialogs, chat_history, pending_update, current_weather, cfg_dirty, ctx_tracker, bg_tx, win_actions, .. } = self;
        // Handle UI window actions
        for act in win_actions.drain(..) {
            match act {
                WindowAction::OpenContextMenu { .. } => {}
                WindowAction::Petted => {
                    let stats = pet_pet(&cfg);
                    pet.physics.care_avg = ((stats.hunger + stats.happiness) as f32) * 0.5;
                    play_sound("purr", Some(&cfg));
                    let _ = add_friendship_points(&store, "bubble", None);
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
                // Double-click = big chat window (local Qwen 3.5 4B); replies also show in the bubble.
                WindowAction::DoubleClickedCat => {
                    play_sound("meow_purr", Some(&cfg));
                    { global_qwen_manager().prewarm(&cfg); dialogs.open(DialogPage::Chat) };
                }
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
                }
                WindowAction::ClickedBed => {
                    let (stats, _) = feed_pet(&cfg, Some(&store));
                    bed.set_hunger(stats.hunger as f32);
                    pet.physics.set_reaction(PetState::Success, 2.2);
                    play_sound("chomp", Some(&cfg));
                }
                WindowAction::YarnKicked => {
                    pet.physics.set_reaction(PetState::Success, 1.4);
                    play_sound("squeak", Some(&cfg));
                    let _ = store.increment_stat("yarn_catches", 1);
                    let _ = add_friendship_points(&store, "yarn", None);
                }
                WindowAction::LaserPounced => {
                    pet.physics.set_reaction(PetState::Success, 1.1);
                    play_sound("pop", Some(&cfg));
                    let _ = add_friendship_points(&store, "play", None);
                }
                WindowAction::LaserFinished => {}
                WindowAction::SendChat(user_msg) => {
                    dialogs.push_chat_user(&user_msg);
                    let _ = add_friendship_points(&store, "chat", None);
                    pet.physics.set_working(35.0);
                    if !cat_fullscreen_hidden {
                        let (ax, ay) = pet.physics.head_anchor();
                        bubble.show("💭 …", ax, ay, Some(60.0));
                    }
                    if !cat_fullscreen_hidden
                        && cfg.get_str("ai.provider", "local_qwen") == "local_qwen"
                        && global_qwen_manager().status(&cfg) == LocalStatus::ReadyStopped
                    {
                        let (ax, ay) = pet.physics.head_anchor();
                        let wake_msg = if i18n::lang() == "en" {
                            "🧠 Waking up local Qwen 3.5 4B... One moment! 🐾"
                        } else {
                            "🧠 Wecke lokales Qwen 3.5 4B auf... Einen Moment! 🐾"
                        };
                        bubble.show(wake_msg, ax, ay, Some(30.0));
                    }
                    let cfg_bg = cfg.clone();
                    let char_bg = pet.character_id.clone();
                    let hist_bg = if cfg.get_bool("privacy.consent_given", false)
                        && cfg.get_bool("privacy.use_history", true)
                    {
                        chat_history.clone()
                    } else {
                        Vec::new()
                    };
                    let facts_bg: Vec<String> = if cfg.get_bool("privacy.consent_given", false)
                        && cfg.get_bool("privacy.remember", true)
                    {
                        store.relevant_facts(&user_msg, 10)
                    } else {
                        Vec::new()
                    };
                    let care_bg = Some(get_care_stats(&cfg));
                    let season_lbl = if let Some(ref w) = current_weather {
                        format!("{:?} ({})", season_world.active_theme, w.desc)
                    } else {
                        format!("{:?}", season_world.active_theme)
                    };
                    let tx = bg_tx.clone();
                    let msg_clone = user_msg.clone();
                    let mut ctx_line = if cfg.get_bool("context.enabled", true) {
                        ctx_tracker.prompt_line(i18n::lang() == "en")
                    } else {
                        String::new()
                    };
                    // Personality drift (#5): long absence -> missed the user, a bit pouty.
                    let now_s = chrono::Local::now().timestamp() as f64;
                    if let Some((ts, _, _)) = store.recent_message_log(1).first() {
                        if now_s - ts > 2.0 * 86400.0 {
                            ctx_line.push_str(if i18n::lang() == "en" {
                                " You haven't talked in days: you missed them and are a tiny bit pouty, then happy."
                            } else {
                                " Ihr habt tagelang nicht geredet: du hast den Nutzer vermisst, bist kurz ein bisschen beleidigt, dann glücklich."
                            });
                        }
                    }
                    if cfg.get_bool("privacy.consent_given", false)
                        && cfg.get_bool("privacy.save_chats", true)
                    {
                        store.add_message("user", &user_msg, &pet.character_id);
                    }
                    if cfg.get_bool("privacy.consent_given", false)
                        && cfg.get_bool("privacy.remember", true)
                    {
                        if let Some(fact) = crate::chat::extract_memory_fact(&user_msg) {
                            store.add_fact(&fact, None, "fact");
                        }
                    }
                    std::thread::spawn(move || {
                        let meta = chat_meta_for(&char_bg, &cfg_bg);
                        let user_name = cfg_bg.get_str("pet.user_name", "Boss");
                        let tx_part = tx.clone();
                        let mut on_partial = |t: &str| {
                            let _ = tx_part.send(BgResult::ChatPartial(t.to_string()));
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
                            reply,
                            user_msg: msg_clone,
                        });
                    });
                }
                WindowAction::SubmitInteraction {
                    kind: _,
                    question_key: _,
                    question_text,
                    answer,
                } => {
                    if cfg.get_bool("privacy.consent_given", false)
                        && cfg.get_bool("privacy.remember", true)
                    {
                        store.add_fact(&format!("{question_text} → {answer}"), None, "fact");
                    }
                    let _ = add_friendship_points(&store, "curious", None);
                    pet.physics.set_reaction(PetState::Success, 2.5);
                    play_sound("chirp", Some(&cfg));
                    if !cat_fullscreen_hidden {
                        let (ax, ay) = pet.physics.head_anchor();
                        let thanks = if i18n::lang() == "en" {
                            "Thanks! I'll remember that 💖"
                        } else {
                            "Danke! Das merke ich mir 💖"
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
