use super::*;

impl App {
    /// Win32 messages, hotkey and raw window events → actions/world events.
    pub(super) fn handle_input(&mut self) {
        let seasons_only = self.seasons_only;
        let mut vision_requested = false;
        let mut next_thing = None;
        let mut menu_wanted = false;
        let App { cfg, store, pet, bed, yarn, bubble, input_bar, icard, update_prompt, season_world, dialogs, collectible, companions, room, post_signal, play, village, review, bubbles, snowball, sticky_notes, photo_flash, raw_events, win_actions, sw_events, last_theme_check, hand, .. } = self;
        pump_messages();
        for hk in drain_hotkeys() {
            match hk {
                HotkeyAction::Chat if !seasons_only => {
                    global_qwen_manager().prewarm(&cfg);
                    dialogs.open(DialogPage::Chat);
                }
                HotkeyAction::ToggleGhost if !seasons_only => {
                    let next = !pet.ghost_mode;
                    pet.set_ghost_mode(next);
                    cfg.set_bool("pet.ghost_mode", next);
                    cfg.save();
                    let (ax, ay) = pet.physics.head_anchor();
                    let msg = if next {
                        crate::dialogs::bi("👻 Durchklick-Modus AN", "👻 Click-through ON")
                    } else {
                        crate::dialogs::bi("🐾 Durchklick-Modus AUS", "🐾 Click-through OFF")
                    };
                    bubble.show(msg, ax, ay, Some(3.0));
                }
                HotkeyAction::ToggleSeason => {
                    let next = !cfg.get_bool("season_world.effects", true);
                    cfg.set_bool("season_world.effects", next);
                    cfg.save();
                    let mut swc = SeasonWorldConfig::from_config_value(&cfg.snapshot());
                    if seasons_only {
                        swc.mode = "world_only".to_string();
                    }
                    season_world.apply_config(&swc, pet.always_on_top);
                    *last_theme_check = crate::ago(Duration::from_secs(10));
                }
                HotkeyAction::Polaroid if !seasons_only => {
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
                HotkeyAction::Menu => menu_wanted = true,
                HotkeyAction::NextThing => next_thing = Some(false),
                HotkeyAction::VisionLook if !seasons_only => {
                    vision_requested = true;
                }
                _ => {}
            }
        }
        *raw_events = drain_events();
        win_actions.clear();
        sw_events.clear();
        next_thing = hand.translate(raw_events).or(next_thing);
        if menu_wanted {
            let at = if !seasons_only && season_world.mode.shows_cat() && pet.visible_enabled {
                pet.physics.head_anchor()
            } else {
                let m = crate::gfx::layered_window::primary_monitor().work;
                (m.0 + m.2 / 2, m.1 + m.3 / 2)
            };
            win_actions.push(WindowAction::OpenContextMenu { screen_x: at.0, screen_y: at.1 });
        }

        for ev in raw_events.iter() {
            let with_pet = !seasons_only && season_world.mode.shows_cat();
            if !with_pet {
                bubble.handle_event(ev, &mut *win_actions);
            }
            if season_world.collectible_visible() {
                if let Some(theme) = collectible.handle_event(ev) {
                    let (id, de, en) = crate::windows::collectible::item_for(theme);
                    let n = store.increment_stat(&format!("collect:{id}"), 1);
                    let english = i18n::lang() == "en";
                    let mut msg = format!("{} · {n}", if english { en } else { de });
                    if with_pet {
                        crate::quests::reward(&store, 3, "Sammelstück");
                        let _ = crate::quests::record(&store, "collect");
                        msg.push_str(" · +3 🍪");
                    }
                    if let Some(ch) = crate::season_world::stories::unlock_next(&store, theme) {
                        let story = crate::season_world::stories::story(theme, english);
                        msg.push_str(&format!("\n{} {ch}/3\n{}", story[0], story[ch as usize]));
                    }
                    play_sound("chime", Some(&cfg));
                    let (ax, ay) = if with_pet { pet.physics.head_anchor() } else { cursor_pos() };
                    bubble.show(&msg, ax, ay, Some(5.0));
                }
            }
            if !seasons_only && season_world.mode.shows_cat() {
                let popped = bubbles.handle_event(ev);
                if popped > 0 {
                    play_sound("pop", Some(&cfg));
                    let _ = store.increment_stat("bubbles_popped", popped as i64);
                    let _ = add_friendship_points(&store, "play", None);
                    pet.physics.set_reaction(PetState::Success, 0.9);
                }
                snowball.handle_event(ev);
                sticky_notes.handle_event(ev, &store);
                pet.handle_event(ev, &mut *win_actions);
                bed.handle_event(ev, &mut *win_actions);
                yarn.handle_event(ev);
                if play.toy.handle_event(ev) {
                    cfg.set_bool("pet.toy_icon", false);
                    cfg.save();
                }
                bubble.handle_event(ev, &mut *win_actions);
                input_bar.handle_event(ev, &mut *win_actions);
                icard.handle_event(ev, &mut *win_actions);
                update_prompt.handle_event(ev, &mut *win_actions);
                for c in &mut *companions {
                    let mut ignored = Vec::new(); // companions are drag-only; clicks stay with the main pet
                    c.handle_event(ev, &mut ignored);
                }
                village.handle_event(ev, cfg, store);
                review.handle_event(ev, cfg, store);
                let mut moved = false;
                for f in &mut *room {
                    moved |= f.handle_event(ev);
                    if std::mem::take(&mut f.clicked) && f.profile == crate::story::profile(&cfg) {
                        if let Some(line) = crate::windows::house::use_piece(&cfg, &store, &f.kind) {
                            f.set_on(crate::windows::house::piece_on(&cfg, &store, &f.kind));
                            bubble.show_at_piece(&line, f.x + crate::windows::furniture::W / 2, f.top() + 20, Some(4.0));
                        }
                    }
                }
                if moved && !crate::windows::house::save_positions(&cfg, &store, &room) {
                    // Rebuild from the last successful save instead of leaving a false position.
                    cfg.set_i64("game.house_rev", cfg.get_i64("game.house_rev", 0) + 1);
                }
                if post_signal.handle_event(ev) {
                    dialogs.open_post();
                }
            }
            season_world.handle_event(ev, &mut *sw_events);
        }
        if let Some(back) = next_thing {
            let things = self.things();
            self.hand.next(things, back);
        }
        if vision_requested {
            self.trigger_vision_look();
        }
    }
}
