use super::*;
use crate::dialogs::bi;

impl App {
    /// Results of background threads (AI, weather, updater).
    pub(super) fn handle_background_results(&mut self) {
        let seasons_only = self.seasons_only;
        let cat_fullscreen_hidden = self.cat_fullscreen_hidden;
        let App { cfg, store, pet, bubble, update_prompt, dialogs, pending_update, current_weather, running, streaming_reply, bg_rx, mind, ctx_tracker, .. } = self;
        // Background task results (AI, Weather, Auto-updater)
        while let Ok(res) = bg_rx.try_recv() {
            match res {
                BgResult::ChatPartial(revision, text) => {
                    if revision != store.mode_revision() { continue; }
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
                BgResult::Diary { revision, epoch, key, text } => {
                    if revision == store.mode_revision() && cfg.get_bool("learning.chat", false) && store.memory_epoch() == epoch {
                        store.set_stat(&key, &text);
                    }
                }
                BgResult::ChatReply { revision, reply, save_epoch } => {
                    if revision != store.mode_revision() { continue; }
                    let remember = cfg.get_bool("learning.chat", false) && save_epoch == Some(store.memory_epoch());
                    let (reply, tools) = crate::context::extract_tools(&reply);
                    if cfg.get_bool("voice.tts", true) {
                        crate::voice::speak(&reply);
                    }
                    // Daily diary (#5): written once a day while the model is loaded anyway.
                    let diary_key = format!("diary:{}", chrono::Local::now().format("%Y-%m-%d"));
                    if remember {
                        store.add_message("assistant", &reply, &pet.character_id);
                    }
                    // One attempt per day and run: a failed or in-flight diary is not retried on every reply.
                    static DIARY_TRIED: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
                    // The day's slot is only claimed when an attempt can really start.
                    let can_try = remember
                        && crate::llm::is_ready(cfg)
                        && !crate::local_llm::BENCH_BUSY.load(std::sync::atomic::Ordering::Relaxed)
                        && store.get_stat(&diary_key).is_none();
                    let first_try = can_try && {
                        let mut tried = DIARY_TRIED.lock().unwrap();
                        std::mem::replace(&mut *tried, diary_key.clone()) != diary_key
                    };
                    if first_try {
                        let epoch = store.memory_epoch();
                        let tx = self.bg_tx.clone();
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
                            if let Ok(text) = crate::llm::ask_prompt(&cfg_bg, &prompt, 40.0, 140) {
                                let _ = tx.send(BgResult::Diary { revision, epoch, key: diary_key, text });
                            }
                        });
                    }
                    for t in tools {
                        match t {
                            crate::context::Tool::Timer { minutes, text } => {
                                let title = if text.trim().is_empty() { crate::dialogs::bi("Die Zeit ist um!", "Time is up!") } else { &text };
                                let at = Local::now().timestamp() + minutes as i64 * 60;
                                crate::planner::save(store, &crate::planner::Item::new(crate::planner::Kind::Reminder, title, at));
                            }
                            crate::context::Tool::Note(n) => {
                                if remember {
                                    store.add_fact(&n, None, "note");
                                }
                            }
                        }
                    }
                    let was_streaming = std::mem::take(&mut *streaming_reply);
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
                        play_character_sound(&pet.character_id, Some(&cfg));
                    }
                }
                BgResult::Thought(n) => {
                    // She was asked something or hidden in the meantime: keep the thought to herself.
                    if !cat_fullscreen_hidden && !bubble.is_visible() && pet.visible_enabled
                        && !mind.focusing && ctx_tracker.current.activity != "meeting" {
                        super::mind::speak(&n, store, cfg, pet, bubble, Local::now().timestamp());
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
                            title: format!("{} v{version}", bi("Es gibt ein Update:", "There’s an update:")),
                            body: if notes.is_empty() {
                                bi("Eine neue Version von Desktop Cat steht bereit.", "A new version of Desktop Cat is ready.").to_string()
                            } else {
                                notes
                            },
                            install_label: bi("Jetzt installieren", "Install now").to_string(),
                            later_label: bi("Später", "Later").to_string(),
                            downloading_label: bi("Lade herunter …", "Downloading …").to_string(),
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
                BgResult::Brain(msg) => {
                    log_line(&msg);
                    if !seasons_only && !cat_fullscreen_hidden {
                        let (ax, ay) = pet.physics.head_anchor();
                        bubble.show(&msg, ax, ay, Some(12.0));
                    }
                }
            }
        }
    }
}
