use super::*;

/// One settlement and a single, profile-local report, including completed trips.
pub(super) fn game_update(store: &MemoryStore, cfg: &Config, now: f64, startup: bool) -> Option<String> {
    let mut lines = crate::game::sim::tick(store, cfg, now).lines;
    let returned = store.get_stat("absence_return").as_deref() == Some("1");
    if returned || !startup {
        lines.extend(crate::game::goals::tick(store, cfg, now));
    }
    let bi = crate::dialogs::bi;
    if returned && lines.is_empty() {
        lines.push(bi("Hier war alles ruhig. Schön, dass du wieder da bist!", "All quiet here. Glad you're back!").to_string());
    }
    if lines.is_empty() {
        return None;
    }
    let heading = if returned || startup {
        bi("🐾 Während du weg warst", "🐾 While you were away")
    } else {
        bi("🐾 Neues von deinen Tieren", "🐾 Pet news")
    };
    let full = format!("{heading}\n{}", lines.join("\n"));
    if returned || startup || lines.len() > 2 || full.chars().count() > 200 {
        crate::game::log_event(store, None, "recap", &full);
    }
    if lines.len() <= 2 && full.chars().count() <= 200 {
        return Some(full);
    }
    use unicode_segmentation::UnicodeSegmentation;
    let short = lines.iter().take(2).map(|line| {
        if let Some((cut, _)) = line.grapheme_indices(true).nth(78) {
            format!("{}…", line[..cut].trim_end())
        } else {
            line.clone()
        }
    }).collect::<Vec<_>>().join("\n");
    let tail = bi("Alles nachlesen im Tagebuch", "Full report in the journal");
    Some(format!("{heading}\n{short}\n📖 {tail}"))
}

#[cfg(test)]
#[test]
fn return_recap_is_short_and_preserves_every_pet_in_the_journal_once() {
    use crate::game::{self, Speed, Stage};
    let store = game::test_store("recap_restart");
    let cfg = Config::load(store.path.with_file_name("config.json"));
    game::ensure_kylie(&cfg, &store);
    for name in ["Luna", "Pip", "Byte", "Kakao"] {
        game::adopt(&store, name, "cat_luna", Stage::Kitten, Speed::Normal, serde_json::json!({})).unwrap();
    }
    let now = Local::now().timestamp() as f64 + 86400.0;
    let notice = game_update(&store, &cfg, now, true).unwrap();
    assert!(notice.lines().count() <= 4 && notice.contains("📖"));
    let record = game::recent_events(&store, 1).pop().unwrap().1;
    for name in ["Luna", "Pip", "Byte", "Kakao"] {
        assert!(record.contains(name), "{name} missing from {record}");
    }
    let reopened = MemoryStore::open(&store.path).unwrap();
    assert!(game_update(&reopened, &cfg, now, true).is_none());
    assert_eq!(game::recent_events(&reopened, 1).pop().unwrap().1, record);
}

impl App {
    /// Periodic jobs: care, friendship, chatter, weather, updates, context, reminders, idle unload.
    pub(super) fn tick_timers(&mut self) {
        let seasons_only = self.seasons_only;
        let smoke_test = self.smoke_test;
        let cat_fullscreen_hidden = self.cat_fullscreen_hidden;
        let App { running, cfg, store, pet, bed, bubble, icard, season_world, current_weather, last_care_t, last_friend_t, last_curious_t, last_bedtime_t, last_weather_t, last_idle_unload_t, last_update_check, next_chatter_at, last_bedtime_shown, tick_count, cfg_dirty, ctx_tracker, reminders, last_cfg_flush, bg_tx, .. } = self;
        // Care tick (60s), Friendship autosave (5s), Curious (60s), Bedtime (5m), Weather (1h), Idle VRAM unload (60s)
        if last_care_t.elapsed() >= Duration::from_secs(60) {
            *last_care_t = Instant::now();
            // Life sim: runs while the pet, snow and world are hidden too.
            if !seasons_only {
                let now = chrono::Local::now().timestamp() as f64;
                if let Some(text) = game_update(store, cfg, now, false) {
                    self.game_notice = Some((Instant::now(), text));
                }
            }
            let stats = get_care_stats(&cfg);
            bed.set_hunger(stats.hunger as f32);
            pet.physics.care_avg = ((stats.hunger + stats.happiness) as f32) * 0.5;
            pet.set_weather_accessories(compute_auto_accessories(
                &cfg,
                &pet.character_id,
                current_weather.as_ref(),
            ));
        }

        if last_friend_t.elapsed() >= Duration::from_secs(5) {
            *last_friend_t = Instant::now();
            cfg.set_i64("pet.x", pet.physics.x.round() as i64);
            cfg.set_i64("pet.y", pet.physics.y.round() as i64);
        }

        if !smoke_test && !seasons_only && season_world.mode.shows_cat() && !cat_fullscreen_hidden {
            if Instant::now() >= *next_chatter_at && !bubble.is_visible() && cfg.get_bool("pet.chatter", true) {
                *next_chatter_at = Instant::now() + Duration::from_secs(rand::thread_rng().gen_range(240..420));
                if let Some(ch) = CHARACTERS.iter().find(|c| c.id == pet.character_id) {
                    let lines = ch.ambient_lines();
                    if !lines.is_empty() {
                        let line = lines[rand::thread_rng().gen_range(0..lines.len())];
                        let (ax, ay) = pet.physics.head_anchor();
                        bubble.show(line, ax, ay, None);
                    }
                }
            }

            if last_curious_t.elapsed() >= Duration::from_secs(60) {
                *last_curious_t = Instant::now();
                let stats_map = store.all_stats();
                if !icard.is_visible() && should_ask_curious(Local::now(), &stats_map, &cfg) {
                    let facts = store.enabled_facts(cfg);
                    let lang = cfg.get_str("language", "de");
                    let en = lang.eq_ignore_ascii_case("en");
                    let card_opt = if rand::thread_rng().gen_bool(0.3) && !facts.is_empty() {
                        recall_for(&facts, &lang).map(|item| InteractionCardData {
                            kind: InteractionKind::Recall,
                            badge_label: if en { "Memory 💭" } else { "Erinnerung 💭" }.to_string(),
                            question_key: item.id,
                            prompt_text: item.question,
                            placeholder: if en { "Your reply..." } else { "Deine Antwort..." }.to_string(),
                            send_label: if en { "Send" } else { "Senden" }.to_string(),
                            pause_label: if en { "Pause 1h" } else { "1 Std. Pause" }.to_string(),
                        })
                    } else {
                        let pool = interactions_for(&lang);
                        let item = &pool[rand::thread_rng().gen_range(0..pool.len())];
                        Some(InteractionCardData {
                            kind: InteractionKind::Question,
                            badge_label: if en { "Curious Question 🐾" } else { "Neugierige Frage 🐾" }.to_string(),
                            question_key: item.id.clone(),
                            prompt_text: item.question.clone(),
                            placeholder: if en { "Type reply..." } else { "Antwort tippen..." }.to_string(),
                            send_label: if en { "Send" } else { "Senden" }.to_string(),
                            pause_label: if en { "Pause 1h" } else { "1 Std. Pause" }.to_string(),
                        })
                    };
                    if let Some(data) = card_opt {
                        let (ax, ay) = pet.physics.head_anchor();
                        icard.show(data, ax, ay);
                        let today = Local::now().format("%Y-%m-%d").to_string();
                        let prev: i64 = if stats_map.get("curious_date").map(String::as_str) == Some(&today) {
                            stats_map
                                .get("curious_count")
                                .and_then(|s| s.parse::<i64>().ok())
                                .unwrap_or(0)
                        } else {
                            0
                        };
                        store.set_stat("curious_date", &today);
                        store.set_stat("curious_count", &(prev + 1).to_string());
                        store.set_stat("curious_last_ts", &Local::now().timestamp().to_string());
                    }
                }
            }

            if last_bedtime_t.elapsed() >= Duration::from_secs(300) {
                *last_bedtime_t = Instant::now();
                let bt = cfg.get_str("daily.bedtime", "23:00");
                let (due, nudge) = bedtime_due(Local::now(), &bt, *last_bedtime_shown);
                if due && !bubble.is_visible() {
                    *last_bedtime_shown = Some(Local::now().timestamp() as f64);
                    let (ax, ay) = pet.physics.head_anchor();
                    let en = i18n::lang() == "en";
                    let msg = match (en, nudge) {
                        (true, true) => "Still awake? Get some cozy rest soon 😴",
                        (true, false) => "It's bedtime! Ready to curl up for a nap? 🌙",
                        (false, true) => "Immer noch wach? Gönn dir bald Ruhe 😴",
                        (false, false) => "Es ist Schlafenszeit! Wollen wir langsam einnicken? 🌙",
                    };
                    bubble.show(msg, ax, ay, Some(7.0));
                }
            }
        }

        if !smoke_test && last_weather_t.elapsed() >= Duration::from_secs(3600) {
            *last_weather_t = Instant::now();
            let city = {
                let c = cfg.get_str("daily.weather_city", "");
                if c.is_empty() {
                    cfg.get_str("profile.city", "")
                } else {
                    c
                }
            };
            let tx = bg_tx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(BgResult::Weather(fetch_weather(&city)));
            });
        }

        if !smoke_test && cfg.get_bool("update.auto", true) && last_update_check.elapsed() >= Duration::from_secs(21600) {
            *last_update_check = Instant::now();
            let tx = bg_tx.clone();
            let cfg_beta = cfg.get_bool("update.beta", false);
            std::thread::spawn(move || {
                let _ = tx.send(BgResult::UpdateCheck(check_latest_release(None, cfg_beta)));
            });
        }

        {
            ctx_tracker.poll(&season_world.own_hwnds(), cfg);
            if !cat_fullscreen_hidden && !bubble.is_visible() {
                if let Some(msg) = ctx_tracker.nudge(i18n::lang() == "en") {
                    let (ax, ay) = pet.physics.head_anchor();
                    bubble.show(&msg, ax, ay, Some(8.0));
                }
            }
        }
        // Held (not dropped) while hidden: shown once the pet is back.
        if let Some(i) = reminders.iter().position(|(at, _)| Instant::now() >= *at).filter(|_| !cat_fullscreen_hidden) {
            let (_, text) = reminders.remove(i);
            play_sound("meow", Some(&cfg));
            let (ax, ay) = pet.physics.head_anchor();
            let msg = if text.is_empty() { "⏰ Zeit ist um!".to_string() } else { format!("⏰ {text}") };
            bubble.show(&msg, ax, ay, Some(12.0));
        }

        if last_idle_unload_t.elapsed() >= Duration::from_secs(5) {
            *last_idle_unload_t = Instant::now();
            if let Some(q) = store.get_stat("quest_toast").filter(|q| !q.is_empty()) {
                store.set_stat("quest_toast", "");
                if !cat_fullscreen_hidden {
                    let (ax, ay) = pet.physics.head_anchor();
                    bubble.show(&format!("🎯 Quest geschafft: {q}! 🍪"), ax, ay, Some(6.0));
                }
            }
            global_qwen_manager().check_idle_unload(&cfg);
        }

        if !cat_fullscreen_hidden && !seasons_only && season_world.mode.shows_cat()
            && pet.visible_enabled && !bubble.is_visible() && !self.streaming_reply
            && self.game_notice.as_ref().is_some_and(|(due, _)| *due <= Instant::now())
        {
            if let Some((_, text)) = self.game_notice.take() {
                let (x, y) = pet.physics.head_anchor();
                bubble.show(&text, x, y, Some(12.0));
            }
        }
        *tick_count += 1;
        if smoke_test && *tick_count >= 5 {
            log_line("SMOKE_TEST_OK");
            *running = false;
        }
        if *cfg_dirty && last_cfg_flush.elapsed() >= Duration::from_secs(1) {
            cfg.save();
            *cfg_dirty = false;
            *last_cfg_flush = Instant::now();
        }
    }
}
