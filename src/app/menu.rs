use super::*;
mod items;
mod paint;
#[cfg(target_os = "windows")]
mod popup;
#[cfg(target_os = "windows")]
pub(super) use popup::Popup;

impl App {
    /// Tray icon clicks and the pet's animated context menu.
    pub(super) fn handle_tray_menu(&mut self) {
        let seasons_only = self.seasons_only;
        let bed_fullscreen_hidden = self.bed_fullscreen_hidden;
        let cat_fullscreen_hidden = self.cat_fullscreen_hidden;
        let App {
            running,
            cfg,
            store,
            raw_events,
            pet,
            bubble,
            bed,
            yarn,
            laser,
            photo_flash,
            season_world,
            tray_host,
            dialogs,
            last_theme_apply,
            last_theme_check,
            bg_tx,
            win_actions,
            sw_events,
            play,
            mind,
            village,
            review,
            bubbles,
            snowball,
            sticky_notes,
            ..
        } = self;
        let mut vision_requested = false;
        // Both entry points share a single non-modal window.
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
                        th.menu = None;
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
            if let Some(point) = pending_menu_at {
                th.menu = Some(Popup::open(point, seasons_only, pet, cfg, !seasons_only && crate::app::post_news(store, cfg)));
                return;
            }
            let Some(menu) = th.menu.as_mut() else { return };
            let Some(selection) = menu.tick(raw_events) else {
                return;
            };
            // Destroy the window before launching a dialog or capturing a photo.
            th.menu = None;
            let popup::Selection::Run(cmd) = selection else {
                return;
            };
            let sw = SeasonWorldConfig::from_config_value(&cfg.snapshot());
            match cmd {
                tray::MenuCmd::OpenLife | tray::MenuCmd::Feed => dialogs.open(DialogPage::Life),
                tray::MenuCmd::OpenPost => dialogs.open_post(),
                tray::MenuCmd::Play => {
                    pet.physics.set_reaction(PetState::Dance, 2.5);
                    play_sound("purr", Some(&cfg));
                }
                tray::MenuCmd::Yarn => {
                    yarn.spawn_near(pet.physics.x, pet.physics.y, pet.physics.window_size());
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
                    let next = !cfg.get_bool("furniture.bed_visible", true);
                    cfg.set_bool("furniture.bed_visible", next);
                    cfg.save();
                    bed.set_visible(next && season_world.mode.shows_cat());
                    if bed_fullscreen_hidden {
                        bed.win.hide();
                    }
                }
                tray::MenuCmd::OpenReview => review.open(cfg, store),
                tray::MenuCmd::ToggleVillage if village.is_on() => village.leave(),
                tray::MenuCmd::ToggleVillage => village.go(cfg, super::village::Place::Map),
                tray::MenuCmd::ToggleIndoors => {
                    village.leave_for(!crate::windows::house::indoors(cfg));
                    let reply = crate::windows::house::go(&cfg, !crate::windows::house::indoors(&cfg));
                    if !cat_fullscreen_hidden {
                        let (ax, ay) = pet.physics.head_anchor();
                        bubble.show(reply, ax, ay, Some(4.0));
                    }
                }
                tray::MenuCmd::OpenTree => dialogs.open(DialogPage::CharacterTree),
                tray::MenuCmd::OpenFriendship => dialogs.open(DialogPage::Friendship),
                tray::MenuCmd::OpenDay => dialogs.open(DialogPage::Day),
                tray::MenuCmd::Stretch => mind.start_stretch(),
                tray::MenuCmd::OpenSnooze => dialogs.open(DialogPage::Snooze),
                tray::MenuCmd::HideFor(m) => crate::game::hide_for(&cfg, m),
                tray::MenuCmd::OpenSettings => dialogs.open(DialogPage::Settings),
                tray::MenuCmd::CheckUpdate => {
                    let tx = bg_tx.clone();
                    let cfg_beta = cfg.get_bool("update.beta", false);
                    std::thread::spawn(move || {
                        let _ =
                            tx.send(BgResult::UpdateCheck(check_latest_release(None, cfg_beta)));
                    });
                }
                tray::MenuCmd::Quit => *running = false,
                tray::MenuCmd::OpenChat => {
                    global_qwen_manager().prewarm(&cfg);
                    dialogs.open(DialogPage::Chat)
                }
                tray::MenuCmd::SetWorldMode(m) if !seasons_only => {
                    cfg.set_str("season_world.mode", m);
                    cfg.save();
                    let swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                    season_world.apply_config(&swc, pet.always_on_top);
                    apply_visibility(
                        seasons_only,
                        &mut *pet,
                        &mut *bed,
                        &mut *yarn,
                        &mut *laser,
                        season_world.mode,
                        &cfg,
                    );
                    if bed_fullscreen_hidden {
                        bed.win.hide();
                    }
                    *last_theme_check = crate::ago(Duration::from_secs(10));
                    let tip_now = build_tray_tooltip(
                        seasons_only,
                        &cfg,
                        season_world.mode,
                        season_world.active_theme,
                    );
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
                    let tip_now = build_tray_tooltip(
                        seasons_only,
                        &cfg,
                        season_world.mode,
                        season_world.active_theme,
                    );
                    th.add_or_update(&tip_now);
                }
                tray::MenuCmd::ToggleParticles => {
                    cfg.set_bool("season_world.particles", !sw.particles);
                    cfg.save();
                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                    if seasons_only {
                        swc.mode = "world_only".to_string();
                    }
                    season_world.apply_config(&swc, pet.always_on_top);
                }
                tray::MenuCmd::SnowPreset(key) => {
                    if let Some(p) = crate::season_world::snow::SnowProfile::preset(key) {
                        p.store(&cfg);
                        if key == "off" {
                            cfg.set_bool("season_world.particles", false);
                            season_world.clear_ledges();
                        } else {
                            cfg.set_bool("season_world.particles", true);
                        }
                        cfg.save();
                        let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                        if seasons_only {
                            swc.mode = "world_only".to_string();
                        }
                        season_world.apply_config(&swc, pet.always_on_top);
                        season_world.set_snow(p);
                    }
                }
                tray::MenuCmd::ToggleLights => {
                    cfg.set_bool("season_world.window_lights", !sw.string_lights);
                    cfg.save();
                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                    if seasons_only {
                        swc.mode = "world_only".to_string();
                    }
                    season_world.apply_config(&swc, pet.always_on_top);
                }
                tray::MenuCmd::TogglePileup => {
                    cfg.set_bool("season_world.snow_pileup", !sw.window_ledges);
                    cfg.save();
                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                    if seasons_only {
                        swc.mode = "world_only".to_string();
                    }
                    season_world.apply_config(&swc, pet.always_on_top);
                }
                tray::MenuCmd::TogglePatrol => {
                    cfg.set_bool("season_world.patrol_events", !sw.patrol_clearer);
                    cfg.save();
                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                    if seasons_only {
                        swc.mode = "world_only".to_string();
                    }
                    season_world.apply_config(&swc, pet.always_on_top);
                }
                tray::MenuCmd::ToggleProps => {
                    cfg.set_bool("season_world.interactive_props", !sw.interactive_props);
                    cfg.save();
                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                    if seasons_only {
                        swc.mode = "world_only".to_string();
                    }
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
                tray::MenuCmd::HideAndSeek | tray::MenuCmd::Trick(_) | tray::MenuCmd::ToggleGiant if cat_fullscreen_hidden || !season_world.mode.shows_cat() => {}
                tray::MenuCmd::HideAndSeek => {
                    village.close(cfg, &mut pet.physics);
                    review.close(cfg, &mut pet.physics);
                    let (ax, ay) = pet.physics.head_anchor();
                    bubble.show(play.start_hiding(pet), ax, ay, Some(4.0));
                }
                tray::MenuCmd::Trick(t) => {
                    let line = play.trick(t, pet, yarn, store);
                    let (ax, ay) = pet.physics.head_anchor();
                    bubble.show(line, ax, ay, Some(4.0));
                }
                tray::MenuCmd::ToggleToy => {
                    let on = !cfg.get_bool("pet.toy_icon", false);
                    cfg.set_bool("pet.toy_icon", on);
                    cfg.save();
                }
                tray::MenuCmd::ToggleGiant => {
                    let day = if super::play::giant_today(cfg) { String::new() } else { Local::now().format("%Y-%m-%d").to_string() };
                    cfg.set_str("pet.giant_day", &day);
                    cfg.save();
                }
                tray::MenuCmd::ToggleExplore => {
                    cfg.set_bool("pet.explore", !cfg.get_bool("pet.explore", true));
                    cfg.save();
                }
                tray::MenuCmd::TogglePranks => {
                    cfg.set_bool("pet.pranks", !cfg.get_bool("pet.pranks", true));
                    cfg.save();
                }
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
                tray::MenuCmd::StartBubbles if !seasons_only && !cat_fullscreen_hidden => {
                    bubbles.start();
                    let (ax, ay) = pet.physics.head_anchor();
                    bubble.show(
                        crate::dialogs::bi(
                            "🫧 Zerplatze so viele Seifenblasen wie möglich!",
                            "🫧 Pop as many soap bubbles as you can!",
                        ),
                        ax,
                        ay,
                        Some(4.5),
                    );
                }
                tray::MenuCmd::StartSnowball if !seasons_only && !cat_fullscreen_hidden => {
                    snowball.spawn_near(pet.physics.x, pet.physics.y);
                }
                tray::MenuCmd::NewStickyNote if !seasons_only => {
                    let mon = crate::gfx::layered_window::primary_monitor();
                    store.create_note(
                        crate::dialogs::bi("Neuer Notizzettel 🐾", "New sticky note 🐾"),
                        "yellow",
                        mon.work.0 + 120,
                        mon.work.1 + 120,
                    );
                    sticky_notes.reload(store);
                    dialogs.open(DialogPage::Day);
                }
                tray::MenuCmd::VisionLook => {
                    vision_requested = true;
                }
                tray::MenuCmd::StartBubbles | tray::MenuCmd::StartSnowball | tray::MenuCmd::NewStickyNote => {}
            }
        }
        if vision_requested {
            self.trigger_vision_look();
        }
    }
}

