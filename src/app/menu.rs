use super::*;

impl App {
    /// Tray icon clicks and the pet's native context menu.
    pub(super) fn handle_tray_menu(&mut self) {
        let seasons_only = self.seasons_only;
        let bed_fullscreen_hidden = self.bed_fullscreen_hidden;
        let App { running, cfg, store, pet, bed, yarn, laser, photo_flash, season_world, tray_host, dialogs, last_theme_apply, last_theme_check, bg_tx, win_actions, sw_events, .. } = self;
        // Tray clicks & pet right-click native popup menu
        let mut pending_menu_at: Option<(i32, i32)> = None;
        for a in win_actions.iter() {
            if let WindowAction::OpenContextMenu { screen_x, screen_y } = a {
                pending_menu_at = Some((*screen_x, *screen_y));
            }
        }
        #[cfg(target_os = "windows")]
        if let Some(ref mut th) = tray_host {
            for sig in th.drain_signals() {
                match sig {
                    tray::TraySignal::DoubleClick => {
                        if seasons_only {
                            dialogs.open(DialogPage::SeasonHub);
                        } else {
                            dialogs.open(DialogPage::CharacterTree);
                        }
                    }
                    tray::TraySignal::OpenMenu => {
                        pending_menu_at = Some(cursor_pos());
                    }
                }
            }
            if let Some((cx, cy)) = pending_menu_at {
                        let sw = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                        let wm = if seasons_only { "world_only" } else { sw.mode.as_str() };
                        if let Some(cmd) = th.popup_menu(
                            cx,
                            cy,
                            seasons_only,
                            pet.physics.sleep_override,
                            pet.ghost_mode,
                            bed.visible_enabled,
                            wm,
                            &sw.theme,
                            sw.particles,
                            sw.string_lights,
                            sw.window_ledges,
                            sw.patrol_clearer,
                            sw.interactive_props,
                            sw.desktop_wallpaper,
                            sw.windows_colors,
                        ) {
                            match cmd {
                                tray::MenuCmd::Feed => {
                                    let (stats, _) = feed_pet(&cfg, Some(&store));
                                    bed.set_hunger(stats.hunger as f32);
                                    pet.physics.care_avg = ((stats.hunger + stats.happiness) as f32) * 0.5;
                                    pet.physics.set_reaction(PetState::Success, 2.5);
                                    play_sound("chomp", Some(&cfg));
                                }
                                tray::MenuCmd::Play => {
                                    pet.physics.set_reaction(PetState::Dance, 2.5);
                                    play_sound("purr", Some(&cfg));
                                }
                                tray::MenuCmd::Yarn => {
                                    yarn.spawn_near(
                                        pet.physics.x,
                                        pet.physics.y,
                                        pet.physics.window_size(),
                                    );
                                }
                                tray::MenuCmd::Laser => {
                                    laser.start(pet.physics.x, pet.physics.y);
                                }
                                tray::MenuCmd::Photo => {
                                    let cid = pet.character_id.clone();
                                    let pet_name = cfg.get_str("pet.name", "Kylie");
                                    if let Some((path, crop)) = save_polaroid(
                                        pet.physics.x.round() as i32,
                                        pet.physics.y.round() as i32,
                                        pet.physics.window_size(),
                                        pet.physics.window_size(),
                                        &format!("{pet_name} 🐾 ({cid})"),
                                        &pictures_dir(),
                                    ) {
                                        play_wav_bytes(&shutter_wav());
                                        photo_flash.trigger(crop);
                                        if let Some(s) = path.to_str() {
                                            open_path_or_url(s);
                                        }
                                    }
                                }
                                tray::MenuCmd::ToggleSleep => {
                                    let next = !pet.physics.sleep_override;
                                    pet.physics.set_sleep_override(next);
                                }
                                tray::MenuCmd::ToggleGhost => {
                                    let next = !pet.ghost_mode;
                                    pet.set_ghost_mode(next);
                                    cfg.set_bool("pet.ghost_mode", next);
                                    cfg.save();
                                }
                                tray::MenuCmd::ToggleBed => {
                                    let next = !bed.visible_enabled;
                                    cfg.set_bool("furniture.bed_visible", next);
                                    cfg.save();
                                    bed.set_visible(next && season_world.mode.shows_cat());
                                    if bed_fullscreen_hidden {
                                        bed.win.hide();
                                    }
                                }
                                tray::MenuCmd::OpenTree => dialogs.open(DialogPage::CharacterTree),
                                tray::MenuCmd::OpenFriendship => dialogs.open(DialogPage::Friendship),
                                tray::MenuCmd::OpenSnooze => dialogs.open(DialogPage::Snooze),
                                tray::MenuCmd::OpenSettings => dialogs.open(DialogPage::Settings),
                                tray::MenuCmd::CheckUpdate => {
                                    let tx = bg_tx.clone();
                                    let cfg_beta = cfg.get_bool("update.beta", false);
                                    std::thread::spawn(move || {
                                        let _ = tx.send(BgResult::UpdateCheck(check_latest_release(None, cfg_beta)));
                                    });
                                }
                                tray::MenuCmd::Quit => *running = false,
                                tray::MenuCmd::OpenChat => { global_qwen_manager().prewarm(&cfg); dialogs.open(DialogPage::Chat) },
                                tray::MenuCmd::SetWorldMode(m) if !seasons_only => {
                                    cfg.set_str("season_world.mode", m);
                                    cfg.save();
                                    let swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                                    season_world.apply_config(&swc, pet.always_on_top);
                                    apply_visibility(seasons_only, &mut *pet, &mut *bed, &mut *yarn, &mut *laser, season_world.mode, &cfg);
                                    if bed_fullscreen_hidden {
                                        bed.win.hide();
                                    }
                                    *last_theme_check = crate::ago(Duration::from_secs(10));
                                    let tip_now = build_tray_tooltip(seasons_only, &cfg, season_world.mode, season_world.active_theme);
                                    th.add_or_update(&tip_now);
                                }
                                tray::MenuCmd::SetWorldMode(_) => {}
                                tray::MenuCmd::SetTheme(th_key) => {
                                    cfg.set_str("season_world.theme", th_key);
                                    cfg.save();
                                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                                    if seasons_only {
                                        swc.mode = "world_only".to_string();
                                    }
                                    season_world.apply_config(&swc, pet.always_on_top);
                                    *last_theme_check = crate::ago(Duration::from_secs(10));
                                    let tip_now = build_tray_tooltip(seasons_only, &cfg, season_world.mode, season_world.active_theme);
                                    th.add_or_update(&tip_now);
                                }
                                tray::MenuCmd::ToggleParticles => {
                                    cfg.set_bool("season_world.particles", !sw.particles);
                                    cfg.save();
                                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                                    if seasons_only { swc.mode = "world_only".to_string(); }
                                    season_world.apply_config(&swc, pet.always_on_top);
                                }
                                tray::MenuCmd::ToggleLights => {
                                    cfg.set_bool("season_world.window_lights", !sw.string_lights);
                                    cfg.save();
                                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                                    if seasons_only { swc.mode = "world_only".to_string(); }
                                    season_world.apply_config(&swc, pet.always_on_top);
                                }
                                tray::MenuCmd::TogglePileup => {
                                    cfg.set_bool("season_world.snow_pileup", !sw.window_ledges);
                                    cfg.save();
                                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                                    if seasons_only { swc.mode = "world_only".to_string(); }
                                    season_world.apply_config(&swc, pet.always_on_top);
                                }
                                tray::MenuCmd::TogglePatrol => {
                                    cfg.set_bool("season_world.patrol_events", !sw.patrol_clearer);
                                    cfg.save();
                                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                                    if seasons_only { swc.mode = "world_only".to_string(); }
                                    season_world.apply_config(&swc, pet.always_on_top);
                                }
                                tray::MenuCmd::ToggleProps => {
                                    cfg.set_bool("season_world.interactive_props", !sw.interactive_props);
                                    cfg.save();
                                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                                    if seasons_only { swc.mode = "world_only".to_string(); }
                                    season_world.apply_config(&swc, pet.always_on_top);
                                }
                                tray::MenuCmd::ToggleWallpaper => {
                                    cfg.set_bool("season_world.desktop_wallpaper", !sw.desktop_wallpaper);
                                    cfg.save();
                                    *last_theme_check = crate::ago(Duration::from_secs(10));
                                }
                                tray::MenuCmd::ToggleWinColors => {
                                    cfg.set_bool("season_world.windows_colors", !sw.windows_colors);
                                    cfg.save();
                                    *last_theme_check = crate::ago(Duration::from_secs(10));
                                }
                                tray::MenuCmd::OpenSeasonHub => dialogs.open(DialogPage::SeasonHub),
                                tray::MenuCmd::TriggerSeasonEvent => {
                                    sw_events.push(season_world.trigger_special_event());
                                }
                                tray::MenuCmd::SpawnSeasonProp => season_world.spawn_prop(),
                                tray::MenuCmd::ClearSeasonLedges => season_world.clear_ledges(),
                                tray::MenuCmd::RestoreDesktopTheme => {
                                    cfg.set_bool("season_world.desktop_wallpaper", false);
                                    cfg.set_bool("season_world.windows_colors", false);
                                    cfg.save();
                                    *last_theme_apply = None;
                                    std::thread::spawn(|| {
                                        let _ = crate::season_world::desktop_theme::restore_original_theme();
                                    });
                                }
                                tray::MenuCmd::AiRiddle | tray::MenuCmd::AiStory | tray::MenuCmd::AiBoost => {
                                    let kind = match cmd {
                                        tray::MenuCmd::AiRiddle => "riddle",
                                        tray::MenuCmd::AiStory => "story",
                                        _ => "boost",
                                    };
                                    win_actions.push(WindowAction::SendChat(crate::chat::special_ai_prompt(
                                        kind,
                                        &i18n::lang(),
                                    )));
                                }
                            }
                        }
                    }
        }
    }
}
