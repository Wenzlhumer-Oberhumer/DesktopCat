use super::*;

impl App {
    /// Cat, companions, furniture, toys and floating cards.
    pub(super) fn tick_pets(&mut self) {
        let seasons_only = self.seasons_only;
        let opacity = self.opacity;
        let always_on_top = self.always_on_top;
        let multi_monitor = self.multi_monitor;
        let paused_fullscreen = self.paused_fullscreen;
        let cat_fullscreen_hidden = self.cat_fullscreen_hidden;
        let bed_fullscreen_hidden = self.bed_fullscreen_hidden;
        let App { cfg, store, companion_sprites, pet, bed, yarn, laser, bubble, input_bar, icard, photo_flash, season_world, collectible, companions_raw, companions, companion_meet, room_raw, room, win_actions, current_weather, .. } = self;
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
                    if (want_x - pet.physics.x).abs() > 14.0 && pet.physics.egg.is_none() {
                        pet.physics.wander_target = Some((want_x, pet.physics.y, false));
                        pet.physics.state = if want_x >= pet.physics.x {
                            PetState::WalkRight
                        } else {
                            PetState::WalkLeft
                        };
                        allow_wander = false;
                    }
                }

                let refresh = pet.game_refresh.map_or(true, |t| t.elapsed() > Duration::from_secs(60));
                if refresh {
                    refresh_game_pets(&cfg, &store, &mut *pet);
                }
                pet.tick(allow_wander, &mut *win_actions);
                // Adopted pets from the life sim; 6.x companions from the config when there are none.
                let want = if !pet.visible_enabled || pet.fullscreen_hidden {
                    String::new()
                } else if !pet.adopted.is_empty() {
                    pet.adopted.iter().map(|a| a.0.as_str()).collect::<Vec<_>>().join(",")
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
                    let snap = cfg.get_bool("ui.reduced_motion", false);
                    for (i, c) in companions.iter_mut().enumerate() {
                        let (k, egg) = pet.adopted.get(i).map_or((1.0, None), |a| (a.1, a.2));
                        c.physics.set_stage(k, egg, snap || c.game_refresh.is_none());
                        c.game_refresh = Some(Instant::now());
                        c.physics.reduced_motion = snap;
                    }
                }
                for c in &mut *companions {
                    let mut ignored = Vec::new();
                    c.tick(allow_wander, &mut ignored);
                    // They play together when they meet (at most every 20s).
                    let dist = (c.physics.x - pet.physics.x).abs();
                    if dist < 120.0 && companion_meet.elapsed() > Duration::from_secs(20) {
                        *companion_meet = Instant::now();
                        c.physics.set_reaction(PetState::Dance, 2.5);
                        pet.physics.set_reaction(PetState::Success, 2.0);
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
            } else if !companions.is_empty() {
                // "Hide everything" / fullscreen: companions go too; they respawn once the cat is back.
                companions.clear();
                companions_raw.clear();
            }
            if !bed_fullscreen_hidden {
                bed.tick();
            }
            // Kylie's house furniture; rebuilt when the house (rev) or the legacy treat-shop list changes.
            let want = if seasons_only || !season_world.mode.shows_cat() || bed_fullscreen_hidden {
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
                        let (x, y) = p.pos.unwrap_or_else(|| crate::windows::furniture::Furniture::default_pos(i));
                        let mut f = crate::windows::furniture::Furniture::new(&p.kind, x, y, top, crate::story::profile(&cfg));
                        f.on = crate::windows::house::piece_on(&cfg, &store, &p.kind);
                        f.letter = p.kind == "porto" && crate::windows::house::porto_keeps_letter(&cfg, &store);
                        room.push(f);
                    }
                }
            }
            for f in &mut *room {
                f.tick();
            }
        }

        // Indoors (WP7): cozy room backdrop; the season world's weather pauses while we're inside.
        let inside = !seasons_only && season_world.mode.shows_cat() && crate::windows::house::indoors(&cfg);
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

/// Pet 1's life stage and energy plus the adopted companions, read from the save (every ~60 s).
fn refresh_game_pets(cfg: &Config, store: &MemoryStore, pet: &mut PetWindow) {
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
        pet.physics.tired = p1.energy < 30.0;
        pet.physics.reduced_motion = cfg.get_bool("ui.reduced_motion", false);
    }
    let now = chrono::Local::now().timestamp() as f64;
    let visitor = crate::game::goals::visitor(store, now).map(|v| v.0);
    let mut home: Vec<&crate::game::Pet> = pets.iter().filter(|p| p.id != 1 && p.active && !crate::game::goals::is_away(p, now)).collect();
    home.sort_by_key(|p| Some(p.id) != visitor); // a visitor always gets a spot next to Kylie
    pet.adopted = home
        .into_iter()
        .take(2)
        .map(|p| {
            let (k, egg) = look(p);
            (p.species.clone(), k, egg)
        })
        .collect();
    pet.game_refresh = Some(Instant::now());
}
