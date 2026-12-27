use super::*;

impl App {
    /// Actions coming back from the egui dialog thread.
    pub(super) fn handle_dialog_actions(&mut self) {
        let seasons_only = self.seasons_only;
        let cat_fullscreen_hidden = self.cat_fullscreen_hidden;
        let bed_fullscreen_hidden = self.bed_fullscreen_hidden;
        let mut vision_requested = false;
        // Dialog actions from background egui thread
        for d_act in self.dialogs.drain_actions() {
            let d_act = if let DialogAction::SwitchMode(mode) = d_act {
                self.village.close(&self.cfg, &mut self.pet.physics);
                self.review.close(&self.cfg, &mut self.pet.physics);
                if !self.switch_game_mode(&mode) { continue; }
                DialogAction::ConfigChanged
            } else {
                d_act
            };
            if let DialogAction::OnboardingFinished { benchmark } = &d_act {
                self.start_first_benchmark(*benchmark);
            }
            let App { cfg, store, pet, bed, yarn, laser, bubble, input_bar, icard, update_prompt, season_world, tray_host, dialogs, current_weather, last_theme_check, win_actions, sw_events, mind, village, review, sticky_notes, .. } = self;
            match d_act {
                DialogAction::SwitchMode(_) => unreachable!("handled before refreshing the desktop"),
                DialogAction::SendChat(msg) => win_actions.push(WindowAction::SendChat(msg)),
                act @ (DialogAction::ConfigChanged | DialogAction::OnboardingFinished { .. }) => {
                    // A fresh profile meets the egg in the post right after the welcome (H01).
                    if matches!(act, DialogAction::OnboardingFinished { .. }) && !seasons_only && super::post_news(store, cfg) {
                        dialogs.open_post();
                    }
                    let cid = cfg.get_str("pet.character", "cat_mochi");
                    let char_changed = cid != pet.character_id;
                    if char_changed {
                        pet.character_id = cid.clone();
                    }
                    pet.worn = parse_worn(&cfg);
                    pet.set_weather_accessories(compute_auto_accessories(
                        &cfg,
                        &pet.character_id,
                        current_weather.as_ref(),
                    ));
                    pet.physics.scale = super::play::size_now(cfg);
                    pet.opacity = (cfg.get_f64("pet.opacity", 1.0) as f32).clamp(0.3, 1.0);
                    pet.set_topmost(cfg.get_bool("pet.always_on_top", true));
                    pet.multi_monitor = cfg.get_bool("pet.multi_monitor", false);
                    bubble.set_topmost(pet.always_on_top);
                    input_bar.set_topmost(pet.always_on_top);
                    icard.set_topmost(pet.always_on_top);
                    update_prompt.set_topmost(pet.always_on_top);
                    yarn.set_topmost(pet.always_on_top);
                    laser.set_topmost(pet.always_on_top);
                    #[cfg(target_os = "windows")]
                    if let Some(ref mut th) = tray_host {
                        let tip_now = build_tray_tooltip(
                            seasons_only,
                            &cfg,
                            season_world.mode,
                            season_world.active_theme,
                        );
                        if char_changed && !seasons_only {
                            let ic = render_icon(32, &cid);
                            th.update_icon(&tip_now, &ic);
                        } else {
                            th.add_or_update(&tip_now);
                        }
                    }
                }
                DialogAction::CharacterSelected(cid) => {
                    pet.character_id = cid.clone();
                    pet.set_weather_accessories(compute_auto_accessories(
                        &cfg,
                        &pet.character_id,
                        current_weather.as_ref(),
                    ));
                    #[cfg(target_os = "windows")]
                    if let Some(ref mut th) = tray_host {
                        let tip_now = build_tray_tooltip(
                            seasons_only,
                            &cfg,
                            season_world.mode,
                            season_world.active_theme,
                        );
                        let ic = render_icon(32, &cid);
                        th.update_icon(&tip_now, &ic);
                    }
                }
                DialogAction::ToggleBed(show) => {
                    bed.set_visible(show && !seasons_only && season_world.mode.shows_cat());
                    if bed_fullscreen_hidden {
                        bed.win.hide();
                    }
                }
                DialogAction::SpawnYarn => {
                    if !seasons_only && season_world.mode.shows_cat() && !cat_fullscreen_hidden {
                        yarn.spawn_near(pet.physics.x, pet.physics.y, pet.physics.window_size());
                    }
                }
                DialogAction::SeasonChanged => {
                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                    if seasons_only {
                        swc.mode = "world_only".to_string();
                    }
                    season_world.apply_config(&swc, pet.always_on_top);
                    apply_visibility(seasons_only, &mut *pet, &mut *bed, &mut *yarn, &mut *laser, season_world.mode, &cfg);
                    if bed_fullscreen_hidden {
                        bed.win.hide();
                    }
                    *last_theme_check = crate::ago(Duration::from_secs(10));
                    #[cfg(target_os = "windows")]
                    if let Some(ref mut th) = tray_host {
                        let tip_now = build_tray_tooltip(
                            seasons_only,
                            &cfg,
                            season_world.mode,
                            season_world.active_theme,
                        );
                        th.add_or_update(&tip_now);
                    }
                }
                DialogAction::TriggerSeasonEvent => {
                    sw_events.push(season_world.trigger_special_event());
                }
                DialogAction::SpawnSeasonProp => season_world.spawn_prop(),
                DialogAction::ClearSeasonLedges => season_world.clear_ledges(),
                DialogAction::SnoozeMinutes(mins) => {
                    if mins == 0 {
                        cfg.set_f64("daily.interaction_pause_until", 0.0);
                        pet.physics.set_sleep_override(false);
                    } else {
                        let until = Local::now().timestamp() as f64 + (mins as f64) * 60.0;
                        cfg.set_f64("daily.interaction_pause_until", until);
                        pet.physics.set_sleep_override(true);
                    }
                    cfg.save();
                }
                DialogAction::HideFor(m) => crate::game::hide_for(&cfg, m),
                DialogAction::WipeAllMemory => {
                    if let Err(e) = store.erase_learning(None) {
                        log_line(&format!("Could not clear local memories: {e}"));
                    }
                }
                DialogAction::Cheer => {
                    if !cat_fullscreen_hidden && !matches!(pet.physics.state, PetState::Dragged | PetState::Falling) {
                        pet.physics.set_reaction(PetState::Dance, 3.0);
                    }
                    play_sound("pop", Some(&cfg));
                }
                DialogAction::Stretch => mind.start_stretch(),
                DialogAction::GoStory => village.go_story(cfg, store),
                DialogAction::GoVillage => village.go(cfg, super::village::Place::Map),
                DialogAction::OpenReview => review.open(cfg, store),
                DialogAction::FeedPet => {
                    let (stats, text) = feed_pet(&cfg, Some(&store));
                    if let Some(stats) = stats {
                        bed.set_hunger(stats.hunger as f32);
                        pet.physics.care_avg = ((stats.hunger + stats.happiness) as f32) * 0.5;
                        pet.physics.set_reaction(PetState::Eat, 2.5);
                        play_sound("chomp", Some(&cfg));
                    }
                    if !text.is_empty() {
                        let (ax, ay) = pet.physics.head_anchor();
                        bubble.show(&text, ax, ay, Some(5.0));
                    }
                }
                DialogAction::PlayWithPet => {
                    pet.physics.set_reaction(PetState::Play, 2.8);
                    play_sound("meow_purr", Some(&cfg));
                    let _ = add_friendship_points(&store, "play", None);
                }
                DialogAction::Restart => {
                    if crate::transfer::relaunch() {
                        self.running = false;
                        return;
                    }
                    let (ax, ay) = pet.physics.head_anchor();
                    bubble.show(crate::dialogs::bi("Bitte starte mich selbst neu, dann ziehe ich um.", "Please restart me yourself, then I’ll move in."), ax, ay, Some(8.0));
                }
                DialogAction::VisionLook => {
                    vision_requested = true;
                }
                DialogAction::StickyNotesChanged => {
                    if !seasons_only {
                        sticky_notes.reload(store);
                    }
                }
            }
        }
        if vision_requested {
            self.trigger_vision_look();
        }
    }

    fn switch_game_mode(&mut self, mode: &str) -> bool {
        let before = self.store.game_profile();
        if !crate::game::goals::set_mode(&self.cfg, &self.store, mode) {
            let (x, y) = self.pet.physics.head_anchor();
            self.bubble.show(crate::dialogs::bi(
                "Spielstand konnte nicht geöffnet werden. Dein bisheriger Modus bleibt aktiv.",
                "Could not open this save. Your previous mode is still active.",
            ), x, y, Some(6.0));
            return false;
        }
        crate::game::sync_kylie(&self.cfg, &self.store);
        if before == self.store.game_profile() {
            return true;
        }
        // A pending click, old visitor or open confirmation belongs to the old room.
        self.win_actions.clear();
        self.room.clear();
        self.room_raw.clear();
        self.companions.clear();
        self.companions_raw.clear();
        self.pet.adopted.clear();
        self.pet.game_refresh = None;
        self.pet.physics.working_until = None;
        self.streaming_reply = false;
        self.game_notice = None;
        self.visit_prop = None;
        self.icard.hide();
        self.input_bar.hide();
        self.bubble.hide();
        self.post_signal.set(None);
        self.post_signal.news = false;
        self.last_story_t = crate::ago(Duration::from_secs(6));
        #[cfg(target_os = "windows")]
        if let Some(tray) = &mut self.tray_host {
            tray.menu = None;
        }
        self.dialogs.profile_changed();
        begin_session(&self.cfg, None);
        let care = get_care_stats(&self.cfg);
        self.bed.set_hunger(care.hunger as f32);
        self.pet.physics.care_avg = (care.hunger + care.happiness) as f32 * 0.5;
        self.last_care_t = crate::ago(Duration::from_secs(61));
        true
    }
}
