use super::*;

impl App {
    /// Actions coming back from the egui dialog thread.
    pub(super) fn handle_dialog_actions(&mut self) {
        let seasons_only = self.seasons_only;
        let cat_fullscreen_hidden = self.cat_fullscreen_hidden;
        let bed_fullscreen_hidden = self.bed_fullscreen_hidden;
        let App { cfg, store, pet, bed, yarn, laser, bubble, input_bar, icard, update_prompt, season_world, tray_host, dialogs, current_weather, last_theme_check, win_actions, sw_events, .. } = self;
        // Dialog actions from background egui thread
        for d_act in dialogs.drain_actions() {
            match d_act {
                DialogAction::SendChat(msg) => win_actions.push(WindowAction::SendChat(msg)),
                act @ (DialogAction::ConfigChanged | DialogAction::OnboardingFinished) => {
                    // A fresh profile meets the egg in the post right after the welcome (H01).
                    if matches!(act, DialogAction::OnboardingFinished) && !seasons_only && super::post_news(store, cfg) {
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
                    pet.physics.scale = (cfg.get_f64("pet.scale", 1.0) as f32).clamp(0.5, 3.0);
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
            }
        }
    }
}
