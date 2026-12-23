use super::*;

impl App {
    /// Win32 messages, hotkey and raw window events → actions/world events.
    pub(super) fn handle_input(&mut self) {
        let seasons_only = self.seasons_only;
        let App { cfg, store, pet, bed, yarn, bubble, input_bar, icard, update_prompt, season_world, dialogs, collectible, companions, room, post_signal, play, village, review, raw_events, win_actions, sw_events, .. } = self;
        pump_messages();
        if take_hotkey() {
            { global_qwen_manager().prewarm(&cfg); dialogs.open(DialogPage::Chat) };
        }
        *raw_events = drain_events();
        win_actions.clear();
        sw_events.clear();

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
                            bubble.show_at_piece(&line, f.x + crate::windows::furniture::W / 2, f.y + 20, Some(4.0));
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
    }
}
