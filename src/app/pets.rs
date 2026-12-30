use super::*;
use crate::windows::pet_window::{Companion, GUEST};

impl App {
    /// Cat, companions, furniture, toys and floating cards.
    /// Quiet music and the dream above a sleeping Kylie; both keep out of games, films and meetings.
    pub(super) fn tick_cozy(&mut self) {
        let shown = !self.seasons_only && self.season_world.mode.shows_cat() && !self.smoke_test;
        let p = &self.pet.physics;
        let hidden = self.cat_fullscreen_hidden || self.paused_fullscreen || !self.pet.visible_enabled;
        let sleeps = shown && !hidden && !p.away && p.state == PetState::Sleep && !self.bubble.is_visible() && !self.explore.is_up() && !self.play.hiding();
        let top = self.cfg.get_bool("pet.always_on_top", true);
        self.dream.tick(&self.cfg, &self.store, sleeps, p.head_anchor(), top);
        if self.music_at.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.music_at = Instant::now();
        let busy = self.paused_fullscreen || !self.season_world.fullscreen_monitors().is_empty() || self.ctx_tracker.current.activity == "meeting";
        let track = if !shown || busy || !self.cfg.get_bool("music.on", false) {
            None
        } else {
            let now = Local::now();
            let (from, to) = crate::agent::quiet_hours(&self.cfg);
            let h = now.hour();
            let quiet = p.state == PetState::Sleep || if from <= to { (from..to).contains(&h) } else { h >= from || h < to };
            let happy = crate::game::pet(&self.store, 1).is_none_or(|k| k.happiness >= 60.0);
            crate::music::pick(&self.cfg, happy, quiet, || crate::game::village::song(&self.store), chrono::Datelike::month(&now), chrono::Datelike::day(&now))
        };
        crate::music::want(&self.cfg, track);
        if self.calm.1 && !busy && shown && !hidden && !sleeps && !self.review.is_on() && !self.village.is_on() && !self.bubble.is_visible() && !self.input_bar.visible && self.invite_at.elapsed() > Duration::from_secs(600) {
            self.invite_at = Instant::now();
            if let Some(line) = super::review::invite(&self.store) {
                let (ax, ay) = self.pet.physics.head_anchor();
                self.bubble.show(line, ax, ay, Some(12.0));
            }
        }
    }

    pub(super) fn tick_pets(&mut self) {
        let seasons_only = self.seasons_only;
        let opacity = self.opacity;
        let always_on_top = self.always_on_top;
        let multi_monitor = self.multi_monitor;
        let paused_fullscreen = self.paused_fullscreen;
        let cat_fullscreen_hidden = self.cat_fullscreen_hidden;
        let bed_fullscreen_hidden = self.bed_fullscreen_hidden;
        let App { cfg, store, companion_sprites, pet, bed, yarn, laser, bubble, input_bar, icard, photo_flash, season_world, collectible, companions_raw, companions, companion_meet, room_raw, room, win_actions, current_weather, mischief, play, calm, ctx_tracker, village, review, dialogs, .. } = self;
        // The village on the desktop (8.0): its picture, its rules and Kylie's way around in it.
        if village.is_on() {
            if village.just_came() {
                mischief.stop(&mut pet.physics);
                play.end_hiding(pet);
                self.explore.leave(&mut pet.physics);
            }
            let may = !seasons_only && season_world.mode.shows_cat() && !cat_fullscreen_hidden && !paused_fullscreen && pet.visible_enabled;
            let weather = current_weather.as_ref().map(|w| w.desc.as_str());
            let news = self.post_signal.news;
            for out in village.tick(cfg, store, &mut pet.physics, may, season_world.active_theme, weather, news) {
                match out {
                    super::village::Out::Say(text) => {
                        let (ax, ay) = pet.physics.head_anchor();
                        bubble.show(&text, ax, ay, Some(5.0));
                    }
                    super::village::Out::Post => dialogs.open_post(),
                }
            }
        }
        // The album of the year, with Kylie beside it. Village and album share her, so one closes the other.
        if review.is_on() {
            if review.just_came() {
                village.close(cfg, &mut pet.physics);
                mischief.stop(&mut pet.physics);
                play.end_hiding(pet);
                self.explore.leave(&mut pet.physics);
            } else if village.is_on() {
                review.close(cfg, &mut pet.physics);
            }
            let may = !seasons_only && season_world.mode.shows_cat() && !cat_fullscreen_hidden && !paused_fullscreen && pet.visible_enabled && ctx_tracker.current.activity != "meeting";
            review.tick(cfg, &mut pet.physics, pet.win.id(), may);
        }
        let away = village.is_on() || review.is_on();
        let bed_wanted = !away && cfg.get_bool("furniture.bed_visible", true) && !seasons_only && season_world.mode.shows_cat();
        if bed.visible_enabled != bed_wanted {
            bed.set_visible(bed_wanted && !bed_fullscreen_hidden);
            bed.visible_enabled = bed_wanted;
        }
        // Tick cat, furniture, toys & floating cards (skipping any hidden on fullscreen monitor)
        if !seasons_only && season_world.mode.shows_cat() {
            if !cat_fullscreen_hidden {
                pet.physics.bed_dock = if bed.visible_enabled && !bed_fullscreen_hidden {
                    Some(bed.dock_position(pet.physics.scale))
                } else {
                    None
                };

                let mut allow_wander = cfg.get_bool("pet.wander", true);
                if let Some(target_x) = laser.tick(
                    pet.physics.x + pet.physics.window_size() as f32 * 0.5,
                    pet.physics.y + pet.physics.window_size() as f32 * 0.65,
                    pet.physics.scale,
                    &mut *win_actions,
                ) {
                    let want_x = target_x - pet.physics.window_size() as f32 * 0.5;
                    if (want_x - pet.physics.x).abs() > 14.0 && !pet.physics.still() {
                        pet.physics.wander_target = Some((want_x, pet.physics.y, false));
                        pet.physics.state = if want_x >= pet.physics.x {
                            PetState::WalkRight
                        } else {
                            PetState::WalkLeft
                        };
                        allow_wander = false;
                    }
                }

                let refresh = pet.game_refresh.map_or(true, |t| t.elapsed() > Duration::from_secs(60))
                    || pet.bond_revision != crate::game::bonds::revision();
                if refresh {
                    refresh_game_pets(&cfg, &store, &mut *pet);
                }
                // The giant day starts and ends without touching the saved size.
                let giant = super::play::giant_today(cfg);
                if giant != self.giant {
                    self.giant = giant;
                    pet.physics.scale = super::play::size_now(cfg);
                }
                let toy = cfg.get_bool("pet.toy_icon", false);
                if toy != play.toy.on {
                    if toy {
                        play.toy.put(pet.physics.x + pet.physics.window_size() as f32, pet.physics.y);
                    } else {
                        play.toy.hide();
                    }
                }
                if calm.0.elapsed() > Duration::from_millis(500) {
                    *calm = (Instant::now(), (8..22).contains(&Local::now().hour())
                        && ctx_tracker.current.activity != "meeting"
                        && season_world.fullscreen_monitors().is_empty()
                        && super::mischief::windows_is_free());
                }
                let quiet = calm.1 && !self.smoke_test && !input_bar.visible && !icard.is_visible() && !play.busy();
                let line = mischief.tick(&mut pet.physics, cfg.get_bool("pet.pranks", true), quiet && !away);
                let was_hiding = play.hiding();
                let line = play.tick(pet, yarn, self.explore.is_up(), !mischief.busy(), store).or(line);
                if was_hiding && pet.physics.state == PetState::Dragged {
                    pet.skip_click = true; // the click that found her
                }
                if let Some(line) = line {
                    let (ax, ay) = pet.physics.head_anchor();
                    bubble.show(line, ax, ay, Some(5.0));
                }
                allow_wander &= !play.busy();
                if !away {
                    self.explore.tick(&mut pet.physics, cfg.get_bool("pet.explore", true), allow_wander && !input_bar.visible);
                }
                if self.explore.is_up() {
                    pet.physics.bed_dock = None; // the way to bed starts on the floor
                }
                pet.tick(allow_wander, &mut *win_actions);
                // Adopted pets from the life sim; 6.x companions from the config when there are none.
                let want = if !pet.visible_enabled || pet.fullscreen_hidden {
                    String::new()
                } else if !pet.adopted.is_empty() {
                    pet.adopted.iter().map(|a| a.species.as_str()).collect::<Vec<_>>().join(",")
                } else {
                    cfg.get_str("pets.companions", "")
                };
                let respawn = want != *companions_raw;
                if respawn {
                    *companions_raw = want.clone();
                    companions.clear();
                    for (i, id) in want.split(',').map(str::trim).filter(|s| !s.is_empty()).take(2).enumerate() {
                        let (px, py) = (pet.physics.x as i32, pet.physics.y as i32);
                        let mut c = PetWindow::new(id, pet.physics.scale * 0.85, opacity, always_on_top, multi_monitor, false, Some((px - 160 * (i as i32 + 1), py)), companion_sprites.clone());
                        c.set_weather_accessories(compute_auto_accessories(&cfg, id, None));
                        companions.push(c);
                    }
                }
                if refresh || respawn {
                    let now = Local::now().timestamp() as f64;
                    // Hidden pets (empty `want`) take their tea table with them.
                    let piece = if want.is_empty() { None } else { visit_piece(&store, now) };
                    self.visit_prop = piece.map(|kind| {
                        let same = self.visit_prop.take().filter(|f| f.kind == kind);
                        same.unwrap_or_else(|| place_visit_piece(&kind, &pet, always_on_top, crate::story::profile(&cfg)))
                    });
                    if self.game_notice.is_none() && !want.is_empty() {
                        self.game_notice = visit_hint(&store, now).map(|text| (Instant::now(), text));
                    }
                    let snap = cfg.get_bool("ui.reduced_motion", false);
                    for (i, c) in companions.iter_mut().enumerate() {
                        let (k, egg) = pet.adopted.get(i).map_or((1.0, None), |a| (a.stage_k, a.egg));
                        c.physics.set_stage(k, egg, snap || c.game_refresh.is_none());
                        c.physics.set_character(pet.adopted.get(i).map(|p| p.character).unwrap_or_default(), now);
                        c.game_refresh = Some(Instant::now());
                        c.physics.reduced_motion = snap;
                    }
                }
                for (i, c) in companions.iter_mut().enumerate() {
                    let mut ignored = Vec::new();
                    c.tick(allow_wander, &mut ignored);
                    // They play together when they meet (at most every 20s).
                    let dist = (c.physics.x - pet.physics.x).abs();
                    if dist < 120.0 && !pet.physics.away && companion_meet.elapsed() > Duration::from_secs(20) {
                        *companion_meet = Instant::now();
                        // Two who are cross with each other sulk back to back instead.
                        if pet.cross_with.is_some() && pet.cross_with == pet.adopted.get(i).map(|a| a.id) {
                            let left = c.physics.x < pet.physics.x;
                            (c.physics.facing, pet.physics.facing) = if left { (-1, 1) } else { (1, -1) };
                            c.physics.set_reaction(PetState::Sad, 2.5);
                            pet.physics.set_reaction(PetState::Sad, 2.5);
                        } else {
                            c.physics.set_reaction(PetState::Dance, 2.5);
                            pet.physics.set_reaction(PetState::Success, 2.0);
                        }
                    }
                }
                yarn.tick(
                    pet.physics.x + pet.physics.window_size() as f32 * 0.5,
                    pet.physics.y + 172.0 * pet.physics.scale,
                    pet.physics.scale,
                    &mut *win_actions,
                );
                let (ax, ay) = pet.physics.head_anchor();
                bubble.update_anchor(ax, ay);
                bubble.tick();
                input_bar.tick();
                icard.tick(&mut *win_actions);
            } else {
                // "Hide everything" / fullscreen: companions go too; they respawn once the cat is back.
                companions.clear();
                companions_raw.clear();
                self.visit_prop = None;
                mischief.stop(&mut pet.physics);
                play.end_hiding(pet);
                play.toy.set_covered(true);
            }
            if let Some(f) = &mut self.visit_prop {
                f.tick();
            }
            if !bed_fullscreen_hidden {
                bed.tick();
            }
            // Kylie's house furniture; rebuilt when the house (rev) or the legacy treat-shop list changes.
            let want = if seasons_only || !season_world.mode.shows_cat() || bed_fullscreen_hidden || away {
                String::from("-")
            } else {
                format!("{}|{}|{}", crate::story::profile(&cfg), cfg.get_i64("game.house_rev", 0), cfg.get_str("room.items", ""))
            };
            if want != *room_raw {
                *room_raw = want.clone();
                room.clear();
                if want != "-" {
                    let top = cfg.get_bool("furniture.always_on_top", false);
                    for (i, p) in crate::windows::house::desktop_room(&cfg, &store).into_iter().enumerate() {
                        let (x, y) = p.pos.filter(|&(x, y)| crate::gfx::layered_window::on_a_screen(x + 48, y + 60)).unwrap_or_else(|| crate::windows::furniture::Furniture::default_pos(i));
                        let mut f = crate::windows::furniture::Furniture::new(&p.kind, x, y, top, crate::story::profile(&cfg));
                        f.set_transform(p.transform);
                        f.room = p.room;
                        f.on = crate::windows::house::piece_on(&cfg, &store, &p.kind);
                        f.letter = p.kind == "porto" && crate::windows::house::porto_keeps_letter(&cfg, &store);
                        room.push(f);
                    }
                }
            }
            for f in &mut *room {
                f.tick();
            }
        } else {
            mischief.stop(&mut pet.physics);
            play.end_hiding(pet);
            play.toy.set_covered(true);
        }

        // Indoors (WP7): cozy room backdrop; the season world's weather pauses while we're inside.
        let inside = !seasons_only && season_world.mode.shows_cat() && !away && crate::windows::house::indoors(&cfg);
        let weather = current_weather.as_ref().map(|w| w.desc.as_str());
        crate::windows::house::tick_scene(&cfg, &store, inside && !bed_fullscreen_hidden, season_world.active_theme, weather);

        let visible = season_world.collectible_visible();
        collectible.tick(season_world.active_theme, visible && cfg.get_bool("fun.minigames", true));
        if seasons_only || !season_world.mode.shows_cat() {
            if visible {
                bubble.tick();
            } else if bubble.visible_until.is_some() {
                bubble.hide();
            }
        }

        if !paused_fullscreen {
            photo_flash.tick();
        }
    }
}

/// Drawing of what Kylie and her guest are sharing right now.
fn visit_piece(store: &MemoryStore, now: f64) -> Option<String> {
    if let Some(g) = crate::game::visit::guest(store) {
        let fresh = (0.0..crate::game::goals::VISIT_SECS).contains(&(now - g.did_at));
        if let Some(d) = g.did.last().filter(|_| fresh) {
            return Some(format!("visit:{d}"));
        }
    }
    let (_, until) = crate::game::goals::visitor(store, now)?;
    crate::game::goals::shared_activity(store, until).map(|a| format!("visit:{}", a.0))
}

/// On the floor beside Kylie. Not part of the room: it can't be dragged, saved or owned.
fn place_visit_piece(kind: &str, pet: &PetWindow, topmost: bool, profile: String) -> crate::windows::furniture::Furniture {
    use crate::windows::furniture::{Furniture, H, W};
    let (x, y, size) = (pet.physics.x as i32, pet.physics.y as i32, pet.physics.window_size());
    let (wx, wy, ww, wh) = crate::gfx::layered_window::monitor_for_point(x + size / 2, y + size / 2).work;
    let f = Furniture::new(kind, (x - W / 2).clamp(wx, wx + (ww - W).max(0)), wy + (wh - H).max(0), topmost, profile);
    f.win.set_click_through(true);
    f
}

/// Tells the player once per visit where the shared activity waits.
fn visit_hint(store: &MemoryStore, now: f64) -> Option<String> {
    let (id, until) = crate::game::goals::visitor(store, now)?;
    let key = until.to_string();
    if crate::game::goals::shared_activity(store, until).is_some() || store.get_stat("visit:hinted").as_ref() == Some(&key) {
        return None;
    }
    let name = crate::game::pet(store, id)?.name;
    store.set_stat("visit:hinted", &key);
    Some(if crate::dialogs::is_en() {
        format!("🏡 {name} is here! In Kylie’s world ▸ Goals you can make tea or shake the snow globe together.")
    } else {
        format!("🏡 {name} ist da! In Kylies Welt ▸ Ziele könnt ihr zusammen Tee kochen oder die Schneekugel schütteln.")
    })
}

/// Pet 1's life stage and energy plus the adopted companions, read from the save (every ~60 s).
fn refresh_game_pets(cfg: &Config, store: &MemoryStore, pet: &mut PetWindow) {
    use crate::windows::pet_window::feelings::Character;
    use crate::game::bonds;
    pet.bond_revision = bonds::revision();
    let now = chrono::Local::now().timestamp() as f64;
    let quarrel = bonds::quarrel(store);
    let character = |p: &crate::game::Pet| Character {
        id: p.id,
        lively: (p.trait_value("playful") - p.trait_value("lazy")) as f32 / 100.0,
        tired: p.energy < 30.0,
        hungry: p.hunger < 35.0,
        cross: quarrel.as_ref().is_some_and(|q| q.a == p.id || q.b == p.id),
        feeling: bonds::recent_feeling(store, p.id),
    };
    let speed = crate::game::Speed::from_cfg(cfg);
    let look = |p: &crate::game::Pet| {
        let (st, pct) = p.stage(speed);
        (st.scale(), (st == crate::game::Stage::Egg).then_some(pct as f32))
    };
    let pets = crate::game::pets(store);
    if let Some(p1) = pets.iter().find(|p| p.id == 1) {
        let (k, egg) = look(p1);
        let snap = pet.game_refresh.is_none() || cfg.get_bool("ui.reduced_motion", false);
        pet.physics.set_stage(k, egg, snap);
        pet.physics.set_character(character(p1), now);
        if pet.physics.away != p1.visiting {
            pet.physics.away = p1.visiting;
            pet.physics.wander_target = None;
            pet.physics.set_reaction(PetState::Success, 2.0);
        }
        pet.physics.reduced_motion = cfg.get_bool("ui.reduced_motion", false);
    }
    let visitor = crate::game::goals::visitor(store, now).map(|v| v.0);
    let mut home: Vec<&crate::game::Pet> = pets.iter().filter(|p| p.id != 1 && p.active && !crate::game::goals::is_away(p, now)).collect();
    home.sort_by_key(|p| Some(p.id) != visitor); // a visitor always gets a spot next to Kylie
    pet.adopted = home
        .into_iter()
        .map(|p| {
            let (stage_k, egg) = look(p);
            Companion { id: p.id, species: p.species.clone(), stage_k, egg, character: character(p) }
        })
        .collect();
    if let Some(g) = crate::game::visit::guest(store) {
        pet.adopted.insert(0, Companion { id: GUEST, species: g.species, stage_k: 1.0, egg: None,
            character: Character { id: GUEST, lively: 0.3, feeling: bonds::recent_feeling(store, 1), ..Default::default() } });
    }
    pet.adopted.truncate(2);
    pet.cross_with = quarrel.and_then(|q| if q.a == 1 { Some(q.b) } else if q.b == 1 { Some(q.a) } else { None });
    pet.game_refresh = Some(Instant::now());
}

#[cfg(test)]
mod travel_tests {
    use super::*;
    use crate::game::{bonds, ensure_kylie, test_store, visit};

    #[test]
    #[ignore = "opens the real cat window briefly"]
    fn suitcase_guest_and_quarrel_reach_the_desktop() {
        let (store, friend) = (test_store("live_trip"), test_store("live_friend"));
        let cfg = Config::load(store.path.with_file_name("config.json"));
        let fcfg = Config::load(friend.path.with_file_name("config.json"));
        ensure_kylie(&cfg, &store);
        ensure_kylie(&fcfg, &friend);
        let now = Local::now().timestamp() as f64;
        let sprites = crate::sprites::SpriteLibrary::load(store.path.parent().unwrap(), None);
        let mut pet = PetWindow::new("cat_mochi", 1.0, 1.0, true, true, false, None, sprites);
        let run = |pet: &mut PetWindow| {
            refresh_game_pets(&cfg, &store, pet);
            let end = Instant::now() + Duration::from_millis(1500);
            while Instant::now() < end {
                pet.tick(true, &mut Vec::new());
                std::thread::sleep(Duration::from_millis(15));
            }
        };
        run(&mut pet);
        assert!(!pet.physics.still() && pet.adopted.is_empty());
        visit::start_trip(&store, &cfg, "", 0, now).unwrap();
        run(&mut pet);
        let x = pet.physics.x;
        pet.physics.wander_timer = 0.0;
        run(&mut pet);
        assert!(pet.physics.away && pet.physics.x == x, "a suitcase does not walk");
        visit::come_home(&store, &cfg, now);
        let code = visit::start_trip(&friend, &fcfg, "", 0, now).unwrap();
        visit::open(&store, &cfg, &code, now).unwrap();
        run(&mut pet);
        assert!(!pet.physics.still());
        assert_eq!(pet.adopted.iter().map(|a| a.id).collect::<Vec<_>>(), [GUEST]);
        store.set_stat("quarrel", &serde_json::to_string(&bonds::Quarrel { a: 7, b: 1, reason: 0, since: now }).unwrap());
        run(&mut pet);
        assert_eq!(pet.cross_with, Some(7));
    }
}
