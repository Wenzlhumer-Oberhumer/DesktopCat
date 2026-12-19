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
        let App { cfg, companion_sprites, pet, bed, yarn, laser, bubble, input_bar, icard, photo_flash, season_world, collectible, companions_raw, companions, companion_meet, room_raw, room, win_actions, .. } = self;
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
                    if (want_x - pet.physics.x).abs() > 14.0 {
                        pet.physics.wander_target = Some((want_x, pet.physics.y, false));
                        pet.physics.state = if want_x >= pet.physics.x {
                            PetState::WalkRight
                        } else {
                            PetState::WalkLeft
                        };
                        allow_wander = false;
                    }
                }

                pet.tick(allow_wander, &mut *win_actions);
                let want = if pet.visible_enabled && !pet.fullscreen_hidden {
                    cfg.get_str("pets.companions", "")
                } else {
                    String::new()
                };
                if want != *companions_raw {
                    *companions_raw = want.clone();
                    companions.clear();
                    for (i, id) in want.split(',').map(str::trim).filter(|s| !s.is_empty()).take(2).enumerate() {
                        let (px, py) = (pet.physics.x as i32, pet.physics.y as i32);
                        let mut c = PetWindow::new(id, pet.physics.scale * 0.85, opacity, always_on_top, multi_monitor, false, Some((px - 160 * (i as i32 + 1), py)), companion_sprites.clone());
                        c.set_weather_accessories(compute_auto_accessories(&cfg, id, None));
                        companions.push(c);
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
            }
            if !bed_fullscreen_hidden {
                bed.tick();
            }
            let want = if seasons_only || !season_world.mode.shows_cat() || bed_fullscreen_hidden {
                String::from("-")
            } else {
                cfg.get_str("room.items", "")
            };
            if want != *room_raw {
                *room_raw = want.clone();
                room.clear();
                if want != "-" {
                    let top = cfg.get_bool("furniture.always_on_top", false);
                    for (i, (kind, pos)) in crate::windows::furniture::parse_items(&want).into_iter().enumerate() {
                        let (x, y) = pos.unwrap_or_else(|| crate::windows::furniture::Furniture::default_pos(i));
                        room.push(crate::windows::furniture::Furniture::new(&kind, x, y, top));
                    }
                }
            }
            for f in &mut *room {
                f.tick();
            }
        }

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
