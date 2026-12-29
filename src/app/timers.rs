use super::*;

/// Remembers when an absence began and the last ledger row before it, until its one summary is
/// written: a crash in the middle of the catch-up neither loses nor repeats it.
fn mark_absence(store: &MemoryStore, now: f64) -> Option<(f64, i64)> {
    store
        .with_db(|db| {
            db.execute(
                "INSERT OR IGNORE INTO stats(key, value)
                 SELECT 'recap:since', MIN(care_ts) || '|' || (SELECT COALESCE(MAX(id), 0) FROM ledger)
                 FROM pets WHERE active=1 AND care_ts>0 HAVING MIN(care_ts) < ?1",
                [now - 0.25 * 3600.0], // from here on the sim treats it as an absence, too
            )
        })
        .ok()?;
    let mark = store.get_stat("recap:since")?;
    let (since, row) = mark.split_once('|')?;
    Some((since.parse().ok()?, row.parse().ok()?))
}

/// Purchases, visits and balance, then every detail line. The journal entry and the end of the
/// absence are one transaction, so each absence is told exactly once.
/// ponytail: the bubble itself is not persisted; if the app dies before it shows, the journal has it.
fn absence_recap(store: &MemoryStore, now: f64, (since, row): (f64, i64), mut lines: Vec<String>) -> Option<String> {
    let bi = crate::dialogs::bi;
    let returned = now - since >= crate::game::sim::RETURN_AFTER_H * 3600.0;
    store
        .with_db(|db| {
            let tx = db.transaction()?;
            if tx.execute("DELETE FROM stats WHERE key='recap:since'", [])? != 1 {
                return Ok(None);
            }
            let (buys, spent): (i64, i64) = tx.query_row(
                "SELECT COUNT(*), COALESCE(-SUM(delta), 0) FROM ledger
                 WHERE id>?1 AND delta<0 AND (memo LIKE '%(Abwesenheit)' OR memo LIKE '%(Reserve)')",
                [row],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            if !returned && buys == 0 && lines.is_empty() {
                tx.commit()?;
                return Ok(None);
            }
            // Pets only visit on invitation, so this is the visit that was going on at the start.
            let visits: i64 = tx.query_row(
                "SELECT COUNT(*) FROM stats WHERE key='visit:until' AND CAST(value AS REAL)>?1 AND CAST(value AS REAL)<=?1+?2",
                [since, crate::game::goals::VISIT_SECS + 60.0], // the mark is the last tick, up to 60 s before leaving
                |r| r.get(0),
            )?;
            let balance: i64 = tx.query_row("SELECT COALESCE(SUM(balance), 0) FROM accounts", [], |r| r.get(0))?;
            if buys > 0 && !lines.iter().any(|l| l.starts_with('🍽')) {
                // The catch-up crashed after paying: its meal lines are gone, the ledger is not.
                let mut st = tx.prepare(
                    "SELECT ref, COUNT(*), -SUM(delta) FROM ledger
                     WHERE id>?1 AND delta<0 AND (memo LIKE '%(Abwesenheit)' OR memo LIKE '%(Reserve)') GROUP BY ref",
                )?;
                for r in st.query_map([row], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))? {
                    let (id, n, sum) = r?;
                    lines.push(crate::game::shop::item(&id).map_or(format!("{n}× {id} ({sum}🍪)"), |i| format!("{n}× {} {} ({sum}🍪)", i.icon, i.name())));
                }
            }
            if lines.is_empty() && buys == 0 {
                lines.push(bi("Hier war alles ruhig. Schön, dass du wieder da bist!", "All quiet here. Glad you're back!").to_string());
            }
            let summary = format!(
                "🛒 {}: {buys} ({spent}🍪) · 🏡 {}: {visits} · 💰 {}: {balance}🍪",
                bi("Einkäufe", "Purchases"), bi("Besuche", "Visits"), bi("Guthaben", "Balance")
            );
            let hours = (now - since) / 3600.0;
            if hours > crate::game::sim::MAX_CATCHUP_H {
                lines.insert(0, bi("Für die Versorgung zählen höchstens 24 Stunden deiner Pause.",
                    "Up to 24 hours of your break count towards care.").to_owned());
            }
            let short = format!("{}\n{summary}", recap_heading());
            tx.execute(
                "INSERT INTO events(ts, pet_id, kind, text) VALUES (strftime('%s','now'), NULL, 'recap', ?1)",
                [format!("{short}\n{}", lines.join("\n"))],
            )?;
            tx.commit()?;
            Ok(Some(format!("{short}\n📖 {}", bi("Details im Tagebuch", "Details in the journal"))))
        })
        .ok()
        .flatten()
}

fn recap_heading() -> &'static str {
    crate::dialogs::bi("🐾 Da bist du ja! Ich habe dir Platz gemacht.", "🐾 There you are! I saved you a spot.")
}

fn queue_notice(store: &MemoryStore, slot: &mut Option<(Instant, String)>, text: String) {
    // An absence summary that still waits to be shown (cat hidden) stays; it pushes other news aside.
    let summary = |t: &str| t.starts_with(recap_heading());
    let late = match slot.take_if(|(_, old)| !summary(old) && summary(&text)) {
        Some((_, old)) => {
            *slot = Some((Instant::now(), text));
            old
        }
        None if slot.is_none() => {
            *slot = Some((Instant::now(), text));
            return;
        }
        None => text,
    };
    // Reports with 📖 are in the journal already; a visit hint is stale by now.
    if late.starts_with('🐾') && !late.contains('📖') {
        crate::game::log_event(store, None, "recap", &late);
    }
}

/// One settlement and a single, profile-local report, including completed trips.
pub(super) fn game_update(store: &MemoryStore, cfg: &Config, now: f64, startup: bool) -> Option<String> {
    let away = mark_absence(store, now);
    let mut lines = crate::game::sim::tick(store, cfg, now).lines;
    if away.is_some() || !startup {
        lines.extend(crate::game::goals::tick(store, cfg, now));
    }
    if let Some(mark) = away {
        return absence_recap(store, now, mark, lines);
    }
    let bi = crate::dialogs::bi;
    if lines.is_empty() {
        return None;
    }
    let heading = bi("🐾 Neues von deinen Tieren", "🐾 Pet news");
    let full = format!("{heading}\n{}", lines.join("\n"));
    if startup || lines.len() > 2 || full.chars().count() > 200 {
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

#[cfg(test)]
#[test]
fn an_absence_is_summed_up_once_even_after_a_crash_in_the_catch_up() {
    use crate::game::{self, goals, money};
    let store = game::test_store("recap_crash");
    let cfg = Config::load(store.path.with_file_name("config.json"));
    game::ensure_kylie(&cfg, &store);
    let id = game::adopt(&store, "Luna", "cat_luna", game::Stage::Kitten, game::Speed::Normal, serde_json::json!({})).unwrap();
    store.with_db(|db| db.execute("DELETE FROM inventory", [])).unwrap();
    let left = game::pet(&store, id).unwrap().care_ts;
    goals::invite(&store, id, left + 30.0); // in the last minute, after the last tick
    let back = left + 24.0 * 3600.0;
    let total = || store.with_db(|db| db.query_row("SELECT SUM(balance) FROM accounts", [], |r| r.get::<_, i64>(0))).unwrap();
    let recaps = |s: &MemoryStore| s.with_db(|db| db.query_row("SELECT COUNT(*) FROM events WHERE kind='recap'", [], |r| r.get::<_, i64>(0))).unwrap();
    let before = total();
    // The app dies after the meals were paid and the goals were settled, before the summary.
    assert!(mark_absence(&store, back).is_some());
    let meals = game::sim::tick(&store, &cfg, back).meals;
    goals::tick(&store, &cfg, back);
    let bought: Vec<_> = meals.iter().filter(|m| matches!(m.paid, game::sim::Paid::Cash | game::sim::Paid::Bank)).collect();
    let spent: i64 = bought.iter().map(|m| m.price).sum();
    assert!(!bought.is_empty() && spent == before - total());
    let reopened = MemoryStore::open(&store.path).unwrap();
    let text = game_update(&reopened, &cfg, back + 30.0, true).expect("the summary is made up for");
    let line = text.lines().nth(1).unwrap();
    assert!(line.contains(&format!(": {} ({spent}🍪)", bought.len())), "{text}");
    assert!(line.contains("🏡") && line.contains(": 1 ·"), "{text}");
    assert!(line.ends_with(&format!(": {}🍪", total())), "{text}");
    assert!(game_update(&reopened, &cfg, back + 60.0, true).is_none());
    assert_eq!(recaps(&reopened), 1);
    // The lines of the first run are gone, but the ledger still knows what was bought.
    let entry = game::recent_events(&reopened, 1).pop().unwrap().1;
    assert_eq!(entry.lines().nth(2), Some(crate::dialogs::bi(
        "Für die Versorgung zählen höchstens 24 Stunden deiner Pause.",
        "Up to 24 hours of your break count towards care."
    )));
    let details: Vec<_> = entry.lines().skip(3).collect();
    assert!(!details.is_empty() && details.iter().all(|l| l.contains("× ") && l.contains('🍪')), "{entry}");
    // Another save has neither the mark nor the summary.
    assert!(mark_absence(&reopened, back + 3600.0).is_some());
    assert!(goals::set_mode(&cfg, &reopened, "sandbox"));
    assert!(reopened.get_stat("recap:since").is_none() && recaps(&reopened) == 0);
    assert!(goals::set_mode(&cfg, &reopened, "story"));
    reopened.with_db(|db| db.execute("DELETE FROM stats WHERE key='recap:since'", [])).unwrap();
    // The running app wakes up after a night asleep: again one summary. A short nap tells nothing.
    assert!(game_update(&reopened, &cfg, back + 10.0 * 3600.0, false).is_some());
    let n = recaps(&reopened);
    let _ = game_update(&reopened, &cfg, back + 10.0 * 3600.0 + 60.0, false);
    assert_eq!((n, recaps(&reopened)), (2, 2));
    assert!(money::balance(&reopened, "bank") >= 0);
}

#[cfg(test)]
#[test]
fn a_waiting_notice_never_hides_the_absence_summary() {
    let store = crate::game::test_store("notice_queue");
    let recap = format!("{}\nx\n📖 y", recap_heading());
    let mut slot = None;
    queue_notice(&store, &mut slot, "🐾 News\nshort".into());
    queue_notice(&store, &mut slot, recap.clone());
    assert_eq!(slot.as_ref().unwrap().1, recap);
    queue_notice(&store, &mut slot, "🐾 News\nlater".into());
    assert_eq!(slot.unwrap().1, recap, "it stays until it was shown");
    let journal: Vec<_> = crate::game::recent_events(&store, 9).into_iter().map(|e| e.1).collect();
    assert_eq!(journal, ["🐾 News\nlater", "🐾 News\nshort"], "displaced news is readable, once");
}

impl App {
    /// Periodic jobs: care, friendship, chatter, weather, updates, context, reminders, idle unload.
    pub(super) fn tick_timers(&mut self) {
        let seasons_only = self.seasons_only;
        let smoke_test = self.smoke_test;
        let cat_fullscreen_hidden = self.cat_fullscreen_hidden;
        let App { running, cfg, store, pet, bed, bubble, icard, season_world, current_weather, last_care_t, last_friend_t, last_curious_t, last_bedtime_t, last_weather_t, last_idle_unload_t, last_update_check, next_chatter_at, last_bedtime_shown, tick_count, cfg_dirty, ctx_tracker, mind, last_cfg_flush, bg_tx, .. } = self;
        // Care tick (60s), Friendship autosave (5s), Curious (60s), Bedtime (5m), Weather (1h), Idle VRAM unload (60s)
        if last_care_t.elapsed() >= Duration::from_secs(60) {
            *last_care_t = Instant::now();
            // Life sim: runs while the pet, snow and world are hidden too.
            if !seasons_only {
                let now = chrono::Local::now().timestamp() as f64;
                if let Some(text) = game_update(store, cfg, now, false) {
                    queue_notice(store, &mut self.game_notice, text);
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
            if Instant::now() >= *next_chatter_at && !mind.focusing && !bubble.is_visible() && cfg.get_bool("pet.chatter", true) {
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
                if !icard.is_visible() && !mind.focusing && should_ask_curious(Local::now(), &stats_map, &cfg) {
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

        ctx_tracker.poll(&season_world.own_hwnds(), cfg);

        if last_idle_unload_t.elapsed() >= Duration::from_secs(5) {
            *last_idle_unload_t = Instant::now();
            let live_wx = current_weather
                .as_ref()
                .map(|w| w.live_kind())
                .unwrap_or(crate::weather::LiveWeatherKind::None);
            season_world.set_live_weather(live_wx, cfg.get_bool("ui.reduced_motion", false));
            let music_on = !seasons_only
                && cfg.get_bool("fun.music_react", true)
                && crate::context::is_music_active(&ctx_tracker.current);
            if music_on
                && !cat_fullscreen_hidden
                && matches!(pet.physics.state, PetState::Idle | PetState::Sit)
                && self.last_music_dance.elapsed() >= Duration::from_secs(30)
            {
                self.last_music_dance = Instant::now();
                pet.physics.set_reaction(PetState::Dance, 2.4);
            }
            pet.set_weather_accessories(compute_auto_accessories_with_music(
                &cfg,
                &pet.character_id,
                current_weather.as_ref(),
                music_on,
            ));
            if let Some(q) = store.get_stat("quest_toast").filter(|q| !q.is_empty()) {
                store.set_stat("quest_toast", "");
                if !cat_fullscreen_hidden {
                    let (ax, ay) = pet.physics.head_anchor();
                    bubble.show(&format!("🎯 {} {q}! 🍪", crate::dialogs::bi("Quest geschafft:", "Quest done:")), ax, ay, Some(6.0));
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
