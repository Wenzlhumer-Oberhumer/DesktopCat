use super::*;

impl App {
    /// Results of background threads (AI, weather, updater, model install).
    pub(super) fn handle_background_results(&mut self) {
        let seasons_only = self.seasons_only;
        let cat_fullscreen_hidden = self.cat_fullscreen_hidden;
        let App { cfg, store, pet, bubble, update_prompt, dialogs, chat_history, pending_update, current_weather, running, streaming_reply, reminders, bg_rx, .. } = self;
        // Background task results (AI, Weather, Auto-updater)
        while let Ok(res) = bg_rx.try_recv() {
            match res {
                BgResult::ChatPartial(text) => {
                    let text = crate::context::extract_tools(&text).0;
                    dialogs.push_chat_partial(&text);
                    if !cat_fullscreen_hidden && !text.is_empty() {
                        let (ax, ay) = pet.physics.head_anchor();
                        if !*streaming_reply {
                            *streaming_reply = true;
                            bubble.show(&text, ax, ay, Some(60.0));
                        } else {
                            bubble.update_text(&text);
                        }
                    }
                }
                BgResult::ChatReply { reply, user_msg } => {
                    let (reply, tools) = crate::context::extract_tools(&reply);
                    if cfg.get_bool("voice.tts", true) {
                        crate::voice::speak(&reply);
                    }
                    // Daily diary (#5): written once a day while the model is loaded anyway.
                    let diary_key = format!("diary:{}", chrono::Local::now().format("%Y-%m-%d"));
                    if store.get_stat(&diary_key).is_none() && crate::local_llm::is_local_ready(&cfg) {
                        store.set_stat(&diary_key, "…");
                        let (cfg_bg, store_bg) = (cfg.clone(), Arc::clone(&store));
                        let pet = cfg.get_str("pet.name", "Kylie");
                        std::thread::spawn(move || {
                            let log: Vec<String> = store_bg
                                .recent_messages(8)
                                .into_iter()
                                .map(|(u, a)| format!("User: {u} / {pet}: {a}"))
                                .collect();
                            let en = i18n::lang() == "en";
                            let prompt = format!(
                                "You are {pet}, a desktop pet. Write today's short, cute diary entry (2-3 sentences, first person, {}) about your day with your human, based on: {}",
                                if en { "English" } else { "auf Deutsch" },
                                log.join(" | ")
                            );
                            match crate::llm::ask_prompt(&cfg_bg, &prompt, 40.0, 140) {
                                Ok(t) => store_bg.set_stat(&diary_key, t.trim()),
                                Err(_) => store_bg.set_stat(&diary_key, ""),
                            }
                        });
                    }
                    for t in tools {
                        match t {
                            crate::context::Tool::Timer { minutes, text } => {
                                reminders.push((Instant::now() + Duration::from_secs(minutes as u64 * 60), text));
                            }
                            crate::context::Tool::Note(n) => {
                                store.add_fact(&n, None, "note");
                            }
                        }
                    }
                    let was_streaming = std::mem::take(&mut *streaming_reply);
                    // Long-term memory: let the (still loaded) model distill new facts in the background.
                    if cfg.get_bool("privacy.consent_given", false)
                        && cfg.get_bool("privacy.remember", true)
                        && crate::local_llm::is_local_ready(&cfg)
                    {
                        let (cfg_bg, store_bg) = (cfg.clone(), Arc::clone(&store));
                        let (u, r) = (user_msg.clone(), reply.clone());
                        std::thread::spawn(move || {
                            let name = cfg_bg.get_str("pet.user_name", "Boss");
                            let prompt = crate::chat::fact_extraction_prompt(&name, &u, &r);
                            if let Ok(ans) = crate::llm::ask_prompt(&cfg_bg, &prompt, 30.0, 90) {
                                store_bg.add_facts_dedup(&crate::chat::parse_extracted_facts(&ans));
                            }
                        });
                    }
                    chat_history.push((user_msg, reply.clone()));
                    if chat_history.len() > 8 {
                        chat_history.remove(0);
                    }
                    if cfg.get_bool("privacy.consent_given", false)
                        && cfg.get_bool("privacy.save_chats", true)
                    {
                        store.add_message("assistant", &reply, &pet.character_id);
                    }
                    pet.physics.working_until = None;
                    dialogs.push_chat_reply(&reply);
                    if !cat_fullscreen_hidden {
                        let (ax, ay) = pet.physics.head_anchor();
                        if was_streaming {
                            bubble.update_text(&reply);
                            bubble.finish_in_secs(6.0 + reply.chars().count() as f32 * 0.05);
                        } else {
                            bubble.show(&reply, ax, ay, None);
                        }
                        // "Talking" animation while the bubble types the reply out.
                        pet.physics.set_working(reply.chars().count() as f32 / 38.0 + 0.4);
                        play_sound("meow", Some(&cfg));
                    }
                }
                BgResult::Weather(info) => {
                    *current_weather = info;
                    pet.set_weather_accessories(compute_auto_accessories(
                        &cfg,
                        &pet.character_id,
                        current_weather.as_ref(),
                    ));
                }
                BgResult::UpdateCheck(UpdateCheckResult::Available {
                    version,
                    notes,
                    setup_url,
                    sha_url,
                    patches,
                }) => {
                    *pending_update = Some((version.clone(), notes.clone(), setup_url, sha_url, patches));
                    let (ax, ay) = if seasons_only {
                        let (vx, vy, vw, vh) = virtual_screen_rect();
                        (vx + vw / 2, vy + vh / 2)
                    } else {
                        pet.physics.head_anchor()
                    };
                    update_prompt.show(
                        UpdatePromptInfo {
                            title: format!("Update v{version} verfügbar!"),
                            body: if notes.is_empty() {
                                "Eine neue Version von Desktop Cat steht bereit.".to_string()
                            } else {
                                notes
                            },
                            install_label: "Jetzt installieren".to_string(),
                            later_label: "Später".to_string(),
                            downloading_label: "Lade herunter...".to_string(),
                        },
                        ax,
                        ay,
                    );
                }
                BgResult::UpdateProgress(p) => update_prompt.set_progress(p),
                BgResult::UpdateReady(path) => {
                    if launch_installer(&path).is_ok() {
                        *running = false;
                    } else {
                        update_prompt.hide();
                    }
                }
                BgResult::DeltaApplied(exe) => {
                    log_line("Delta update applied; restarting");
                    // The new instance waits for our single-instance mutex (DESKTOPCAT_AFTER_UPDATE).
                    if std::process::Command::new(&exe).env("DESKTOPCAT_AFTER_UPDATE", "1").spawn().is_ok() {
                        *running = false;
                    } else {
                        update_prompt.hide();
                    }
                }
                BgResult::UpdateError(e) => {
                    log_line(&format!("Update error: {e}"));
                    update_prompt.hide();
                }
                BgResult::UpdateCheck(_) => {}
                BgResult::ModelInstalled(label) => {
                    if !cat_fullscreen_hidden {
                        let (ax, ay) = pet.physics.head_anchor();
                        let msg = if i18n::lang() == "en" {
                            format!("🧠 New brain installed: {label}! I'm smarter now 🐾")
                        } else {
                            format!("🧠 Neues Gehirn installiert: {label}! Jetzt bin ich schlauer 🐾")
                        };
                        bubble.show(&msg, ax, ay, Some(6.0));
                    }
                }
            }
        }
    }
}
