use super::*;

impl App {
    /// Desktop theme, Season World tick, fullscreen protection and world events.
    pub(super) fn tick_world(&mut self) {
        let seasons_only = self.seasons_only;
        let smoke_test = self.smoke_test;
        let App { cfg, store, pet, bed, yarn, laser, bubble, input_bar, icard, update_prompt, season_world, last_full_t, paused_fullscreen, last_theme_apply, last_theme_check, cat_fullscreen_hidden, bed_fullscreen_hidden, last_zorder_fix, sw_events, play, review, bubbles, snowball, sticky_notes, last_paw_pos, ctx_tracker, .. } = self;
        // Seasonal desktop wallpaper & Windows accent color (throttled, background thread)
        // Automatically applies when enabled and cleanly restores wallpaper/colors on deactivation.
        if !smoke_test && last_theme_check.elapsed() >= Duration::from_secs(2) {
            *last_theme_check = Instant::now();
            let swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
            season_world.refresh_theme();
            // Going inside suspends the world without changing outdoor preferences.
            let wp = swc.desktop_wallpaper && season_world.mode.shows_world();
            let colors = swc.windows_colors && season_world.mode.shows_world();
            let (prev_theme, prev_wp, prev_colors, prev_custom) = match last_theme_apply.as_ref() {
                Some((t, w, c, cp)) => (Some(*t), *w, *c, cp.clone()),
                None => (None, false, false, None),
            };
            let custom_wp = crate::season_world::desktop_theme::custom_wallpaper_path(cfg, season_world.active_theme);
            let wp_turned_off = prev_wp && !wp;
            let colors_turned_off = prev_colors && !colors;

            if !wp && !colors {
                if wp_turned_off && colors_turned_off {
                    log_line("Season World deactivated -> restoring original wallpaper & Windows colors.");
                    std::thread::spawn(|| {
                        let _ = crate::season_world::desktop_theme::restore_original_theme();
                    });
                } else if wp_turned_off {
                    log_line("Desktop wallpaper toggled OFF -> restoring original wallpaper.");
                    std::thread::spawn(|| {
                        let _ = crate::season_world::desktop_theme::restore_original_wallpaper();
                    });
                } else if colors_turned_off {
                    log_line("Windows accent colors toggled OFF -> restoring original colors.");
                    std::thread::spawn(|| {
                        let _ = crate::season_world::desktop_theme::restore_original_colors();
                    });
                }
                *last_theme_apply = None;
            } else {
                let need_apply_wp = wp
                    && (!prev_wp
                        || prev_theme != Some(season_world.active_theme)
                        || prev_custom != custom_wp);
                let need_apply_colors =
                    colors && (!prev_colors || prev_theme != Some(season_world.active_theme));
                if wp_turned_off || colors_turned_off || need_apply_wp || need_apply_colors {
                    *last_theme_apply = Some((season_world.active_theme, wp, colors, custom_wp.clone()));
                    let theme_now = season_world.active_theme;
                    std::thread::spawn(move || {
                        if wp_turned_off {
                            let _ = crate::season_world::desktop_theme::restore_original_wallpaper();
                        }
                        if colors_turned_off {
                            let _ = crate::season_world::desktop_theme::restore_original_colors();
                        }
                        if need_apply_wp || need_apply_colors {
                            crate::season_world::desktop_theme::apply_seasonal_theme_with_custom(
                                theme_now,
                                need_apply_wp,
                                need_apply_colors,
                                custom_wp.as_deref(),
                            );
                        }
                    });
                }
            }
        }

        // Tick Season World first so per-monitor fullscreen_monitors() stays fresh
        // (~200ms cadence inside SeasonWorldEngine::tick) even in CatOnly or paused mode.
        let mut ignore = vec![
            pet.win.id(),
            bed.win.id(),
            yarn.win.id(),
            laser.win.id(),
            bubble.win.id(),
            input_bar.win.id(),
            icard.win.id(),
            update_prompt.win.id(),
        ];
        ignore.extend(sticky_notes.hwnds());
        season_world.tick(&ignore, &mut *sw_events);
        // Stamp fading paw prints as the pet walks across taskbars/ledges.
        if !seasons_only
            && season_world.effects_visible()
            && !*cat_fullscreen_hidden
            && matches!(pet.physics.state, PetState::WalkRight | PetState::WalkLeft)
        {
            let sz = pet.physics.window_size() as f32;
            let foot_x = pet.physics.x + sz * 0.5;
            let foot_y = pet.physics.y + sz - 10.0;
            let should_stamp = match *last_paw_pos {
                Some((px, py)) => (foot_x - px).hypot(foot_y - py) >= 28.0,
                None => true,
            };
            if should_stamp {
                *last_paw_pos = Some((foot_x, foot_y));
                season_world.stamp_paw_print(
                    foot_x,
                    foot_y,
                    pet.physics.state == PetState::WalkRight,
                );
            }
        }
        // ponytail: re-assert Z-order every 0.5s (cheap) — other windows/raises can reshuffle it.
        if last_zorder_fix.elapsed() >= Duration::from_millis(500) {
            *last_zorder_fix = Instant::now();
            if !play.hiding() {
                season_world.overlay.place_below(review.win_id().unwrap_or(pet.win.id())); // she is behind a normal window right now
            }
        }

        // Per-monitor fullscreen protection (300ms poll)
        if !smoke_test && last_full_t.elapsed() >= Duration::from_millis(300) {
            *last_full_t = Instant::now();
            let monitors = all_monitors();
            let fs_mons: Vec<usize> = season_world.fullscreen_monitors().to_vec();

            // Only pause Season World globally if ALL monitors are fullscreen;
            // on multi-monitor, non-fullscreen displays continue running seamlessly.
            // "Alles ausblenden für X Minuten" reuses the fullscreen hiding: every window goes away,
            // while the life sim (tick_game) keeps running.
            let hide_all = crate::game::hidden_until(cfg) > 0.0;
            let all_fs = hide_all
                || (!monitors.is_empty() && (0..monitors.len()).all(|idx| fs_mons.contains(&idx)));
            if *paused_fullscreen != all_fs {
                *paused_fullscreen = all_fs;
                season_world.set_fullscreen_paused(all_fs);
            }

            use crate::power;
            power::set(power::decide(&cfg.get_str("power.mode", "auto"), ctx_tracker.current.on_battery, power::weak_pc(), !fs_mons.is_empty(), all_fs));

            let pet_sz = pet.physics.window_size();
            let pet_cx = pet.physics.x.round() as i32 + pet_sz / 2;
            let pet_cy = pet.physics.y.round() as i32 + pet_sz / 2;
            let cat_fs = hide_all || monitor_index_for_point(&monitors, pet_cx, pet_cy)
                .map(|idx| fs_mons.contains(&idx))
                .unwrap_or(false);

            let bed_fs = hide_all || monitor_index_for_point(&monitors, bed.x + BED_W / 2, bed.y + BED_H / 2)
                .map(|idx| fs_mons.contains(&idx))
                .unwrap_or(false);

            let yarn_fs = monitor_index_for_point(
                &monitors,
                yarn.x.round() as i32 + 25,
                yarn.y.round() as i32 + 25,
            )
            .map(|idx| fs_mons.contains(&idx))
            .unwrap_or(false);

            if cat_fs && !seasons_only && season_world.mode.shows_cat() {
                if !*cat_fullscreen_hidden {
                    *cat_fullscreen_hidden = true;
                    pet.set_fullscreen_hidden(true);
                }
                bubble.hide();
                input_bar.hide();
                icard.hide();
                laser.stop();
                bubbles.stop();
                snowball.hide();
            } else if *cat_fullscreen_hidden {
                *cat_fullscreen_hidden = false;
                pet.set_fullscreen_hidden(false);
            }

            if bed_fs {
                if !*bed_fullscreen_hidden {
                    *bed_fullscreen_hidden = true;
                    bed.win.hide();
                }
            } else if *bed_fullscreen_hidden {
                *bed_fullscreen_hidden = false;
                if !seasons_only && season_world.mode.shows_cat() && bed.visible_enabled {
                    bed.win.show();
                    bed.render();
                }
            }

            if (yarn_fs || cat_fs) && yarn.visible_enabled {
                yarn.hide();
            }
        }

        // React to Saison-Welt events (from both handle_event and tick)
        for ev in std::mem::take(sw_events) {
            match ev {
                SeasonWorldEvent::PropCompleted(kind) => {
                    let stat_key = match kind {
                        PropKind::Snowman => "season_snowmen_built",
                        PropKind::JackOLanternTotem | PropKind::PumpkinLantern => "season_pumpkins_built",
                        PropKind::SakuraBonsai | PropKind::Sandcastle => "season_props_built",
                        _ => "season_props_built",
                    };
                    let _ = record_quest_event(&store, stat_key, 1);
                    let _ = add_friendship_points(&store, "season_prop", None);
                    if !seasons_only && season_world.mode.shows_cat() && !*cat_fullscreen_hidden {
                        pet.physics.set_reaction(PetState::Success, 3.0);
                        let (ax, ay) = pet.physics.head_anchor();
                        let msg_key = match kind {
                            PropKind::Snowman => "season_world.prop_done_winter",
                            PropKind::SakuraBonsai => "season_world.prop_done_spring",
                            PropKind::Sandcastle => "season_world.prop_done_summer",
                            PropKind::PumpkinLantern => "season_world.prop_done_autumn",
                            PropKind::JackOLanternTotem => "season_world.prop_done_halloween",
                            PropKind::FireworkLauncher => "season_world.prop_done_newyear",
                            PropKind::StarWishJar => "season_world.prop_done_starry",
                        };
                        bubble.show(&i18n::tr(msg_key), ax, ay, Some(4.8));
                    }
                }
                SeasonWorldEvent::FireworkLaunched => {
                    play_sound("firework_pop", Some(&cfg));
                    if !seasons_only && season_world.mode.shows_cat() && !*cat_fullscreen_hidden {
                        pet.physics.set_reaction(PetState::Success, 2.2);
                    }
                }
                SeasonWorldEvent::WishJarActivated => {
                    play_sound("chime", Some(&cfg));
                    let _ = add_friendship_points(&store, "bubble", None);
                    if !seasons_only && season_world.mode.shows_cat() && !*cat_fullscreen_hidden {
                        pet.physics.set_reaction(PetState::Dance, 2.4);
                        let (ax, ay) = pet.physics.head_anchor();
                        bubble.show(&i18n::tr("season_world.prop_done_starry"), ax, ay, Some(4.5));
                    }
                }
                SeasonWorldEvent::PatrolClearerSpawned(ActiveTheme::Winter) if season_world.effects_visible() => {
                    play_sound("snow_crunch", Some(&cfg));
                }
                SeasonWorldEvent::PatrolClearerSpawned(_) => {}
                SeasonWorldEvent::SnowballAdded => {
                    play_sound("pop", Some(&cfg));
                    if !seasons_only && season_world.mode.shows_cat() && !*cat_fullscreen_hidden {
                        let (ax, ay) = pet.physics.head_anchor();
                        let msg = if i18n::lang() == "en" { "☃️ It fits! One more ball and he's done." } else { "☃️ Passt! Noch ein Ball, dann ist er fertig." };
                        bubble.show(msg, ax, ay, Some(4.0));
                    }
                }
                SeasonWorldEvent::SnowScooped { progress, spawned, .. } => {
                    play_sound("pop", Some(&cfg));
                    if !seasons_only && season_world.mode.shows_cat() && !*cat_fullscreen_hidden {
                        let en = i18n::lang() == "en";
                        let msg = if spawned {
                            if en {
                                "☃️ A snowball! Let the next full one go right on top of it. 3 balls make a snowman!".to_string()
                            } else {
                                "☃️ Ein Schneeball! Lass den nächsten vollen Ball direkt darauf los. 3 Bälle ergeben einen Schneemann!".to_string()
                            }
                        } else if en {
                            format!("❄️ Ball at {progress}%. I'll keep it for you, just keep rolling along snowy edges!")
                        } else {
                            format!("❄️ Ball bei {progress} %. Ich heb ihn dir auf, roll einfach an verschneiten Kanten weiter!")
                        };
                        let (ax, ay) = pet.physics.head_anchor();
                        bubble.show(&msg, ax, ay, Some(4.0));
                    }
                }
            }
        }
    }
}
