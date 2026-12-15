use super::*;

impl App {
    /// Win32 messages, hotkey and raw window events → actions/world events.
    pub(super) fn handle_input(&mut self) {
        let seasons_only = self.seasons_only;
        let App { cfg, store, pet, bed, yarn, bubble, input_bar, icard, update_prompt, season_world, dialogs, cfg_dirty, collectible, companions, room_raw, room, raw_events, win_actions, sw_events, .. } = self;
        pump_messages();
        if take_hotkey() {
            { global_qwen_manager().prewarm(&cfg); dialogs.open(DialogPage::Chat) };
        }
        *raw_events = drain_events();
        win_actions.clear();
        sw_events.clear();

        for ev in raw_events.iter() {
            if !seasons_only && season_world.mode.shows_cat() {
                pet.handle_event(ev, &mut *win_actions);
                bed.handle_event(ev, &mut *win_actions);
                yarn.handle_event(ev);
                bubble.handle_event(ev, &mut *win_actions);
                input_bar.handle_event(ev, &mut *win_actions);
                icard.handle_event(ev, &mut *win_actions);
                update_prompt.handle_event(ev, &mut *win_actions);
                if let Some(theme) = collectible.handle_event(ev) {
                    let (id, de, en) = crate::windows::collectible::item_for(theme);
                    let n = store.increment_stat(&format!("collect:{id}"), 1);
                    store.increment_stat("treats", 3);
                    let _ = crate::quests::record(&store, "collect");
                    play_sound("meow", Some(&cfg));
                    let (ax, ay) = pet.physics.head_anchor();
                    let name = if i18n::lang() == "en" { en } else { de };
                    let msg = if i18n::lang() == "en" {
                        format!("✨ Caught a {name}! (+3🍪, collection: {n})")
                    } else {
                        format!("✨ {name} gefangen! (+3🍪, Sammlung: {n})")
                    };
                    bubble.show(&msg, ax, ay, Some(5.0));
                }
                for c in &mut *companions {
                    let mut ignored = Vec::new(); // companions are drag-only; clicks stay with the main pet
                    c.handle_event(ev, &mut ignored);
                }
                let mut moved = false;
                for f in &mut *room {
                    moved |= f.handle_event(ev);
                }
                if moved {
                    *room_raw = crate::windows::furniture::serialize(&room);
                    cfg.set_str("room.items", &room_raw);
                    *cfg_dirty = true;
                }
            }
            season_world.handle_event(ev, &mut *sw_events);
        }
    }
}
