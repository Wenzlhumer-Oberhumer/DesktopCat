use eframe::egui::{self, Color32, RichText};

use crate::config::Config;
use crate::dialogs::{
    accent_button, bi, section_card, status_badge, DialogAction, COL_ACCENT, COL_MUTED, COL_OK,
    COL_TEXT,
};
use crate::season_world::snow::{SnowProfile, PRESETS};
use crate::season_world::{ActiveTheme, SeasonTheme};

pub fn active_theme_label(t: ActiveTheme) -> &'static str {
    match t {
        ActiveTheme::Winter => bi("❄ Winter", "❄ Winter"),
        ActiveTheme::Spring => bi("🌸 Frühling", "🌸 Spring"),
        ActiveTheme::Summer => bi("☀ Sommer", "☀ Summer"),
        ActiveTheme::Autumn => bi("🍂 Herbst", "🍂 Autumn"),
        ActiveTheme::Halloween => "🎃 Halloween",
        ActiveTheme::NewYear => bi("🎆 Silvester", "🎆 New Year"),
        ActiveTheme::StarryNight => bi("🌌 Sternennacht", "🌌 Starry Night"),
    }
}

pub fn ui(
    ui: &mut egui::Ui,
    cfg: &Config,
    seasons_only: bool,
    actions: &mut Vec<DialogAction>,
    store: &crate::memory_store::MemoryStore,
    story: Option<&mut crate::dialogs::story_ui::StoryUi>,
) {
    egui::ScrollArea::both()
        .id_salt("season_hub_scroll")
        .min_scrolled_height(32.0)
        .show(ui, |ui| {
            ui.heading(
                RichText::new(bi("❄ Saison-Welt Zentrale", "❄ Season World Hub"))
                    .color(COL_ACCENT())
                    .size(20.0),
            );
            ui.label(
                RichText::new(bi(
                    "Gestalte deinen Desktop je nach Jahreszeit & Event — mit Schneepflug, Lichterketten, Fenstersims-Effekten & interaktiven Props.",
                    "Customize your desktop by season & event — with snowplows, string lights, window-ledge accumulation & interactive props.",
                ))
                .color(COL_MUTED()),
            );
            ui.add_space(8.0);

            let mut theme = cfg.get_str("season_world.theme", "auto");
            let resolved = SeasonTheme::from_str(&theme).resolve_now();

            ui.horizontal_wrapped(|ui| {
                let active_badge = if theme == "auto" {
                    format!(
                        "{}: {} ({})",
                        bi("Aktiv", "Active"),
                        active_theme_label(resolved),
                        bi("Auto", "Auto")
                    )
                } else {
                    format!("{}: {}", bi("Aktiv", "Active"), active_theme_label(resolved))
                };
                status_badge(
                    ui,
                    &active_badge,
                    COL_ACCENT(),
                    Color32::from_rgb(62, 42, 54),
                );
                status_badge(
                    ui,
                    bi(
                        "🛡 Vollbild-Schutz: Aktiv (kein Schnee über Vollbild-Apps)",
                        "🛡 Fullscreen Guard: Active (no snow over fullscreen apps)",
                    ),
                    COL_OK(),
                    Color32::from_rgb(30, 54, 42),
                );
            });
            ui.add_space(10.0);

            // The seasons-only edition gets the seven season stories here (no pets, no economy).
            if let Some(story) = story.filter(|_| seasons_only) {
                story.show_seasons(ui, cfg, store);
            }
            if !seasons_only {
                let mut mode = cfg.get_str("season_world.mode", "cat_and_world");
                section_card(ui, |ui| {
                    ui.label(
                        RichText::new(bi("Anzeigemodus", "Display Mode"))
                            .strong()
                            .color(COL_TEXT()),
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for &(id, de, en) in &[
                            ("cat_and_world", "🐱 + ❄ Katze + Welt", "🐱 + ❄ Cat + World"),
                            ("world_only", "❄ Nur Saison-Welt", "❄ Season World Only"),
                            ("cat_only", "🐱 Nur Katze", "🐱 Cat Only"),
                        ] {
                            if ui
                                .selectable_value(&mut mode, id.to_string(), bi(de, en))
                                .clicked()
                            {
                                cfg.set_str("season_world.mode", &mode);
                                cfg.save();
                                actions.push(DialogAction::SeasonChanged);
                            }
                        }
                    });
                });
            }

            section_card(ui, |ui| {
                ui.label(
                    RichText::new(bi("Thema & Jahreszeit", "Theme & Season"))
                        .strong()
                        .color(COL_TEXT()),
                );
                ui.add_space(6.0);
                let columns = if ui.available_width() < 645.0 { 1 } else { 2 };
                egui::Grid::new(("season_themes_grid", columns))
                    .num_columns(columns)
                    .max_col_width((ui.available_width() - 10.0) / columns as f32)
                    .spacing([10.0, 8.0])
                    .show(ui, |ui| {
                        let themes = [
                            ("auto", "🗓 Automatisch (nach Datum)", "🗓 Automatic (by date)"),
                            (
                                "winter",
                                "❄ Winter (Schnee, Lichterkette & Schneepflug)",
                                "❄ Winter (Snow, string lights & snowplow)",
                            ),
                            (
                                "spring",
                                "🌸 Frühling (Kirschblüten & Bonsai)",
                                "🌸 Spring (Cherry blossoms & bonsai)",
                            ),
                            (
                                "summer",
                                "☀ Sommer (Glühwürmchen & Sandburg)",
                                "☀ Summer (Fireflies & sandcastle)",
                            ),
                            (
                                "autumn",
                                "🍂 Herbst (Laubwirbel & Kürbis)",
                                "🍂 Autumn (Falling leaves & pumpkin)",
                            ),
                            (
                                "halloween",
                                "🎃 Halloween (Fledermäuse & Kürbis-Totem)",
                                "🎃 Halloween (Bats & pumpkin totem)",
                            ),
                            (
                                "new_year",
                                "🎆 Silvester (Feuerwerk & Konfetti)",
                                "🎆 New Year (Fireworks & confetti)",
                            ),
                            (
                                "starry_night",
                                "🌌 Sternennacht (Sternschnuppen & Wunschglas)",
                                "🌌 Starry Night (Meteors & wish jar)",
                            ),
                        ];
                        for (idx, &(id, de, en)) in themes.iter().enumerate() {
                            if ui.selectable_label(theme == id, bi(de, en)).clicked() {
                                theme = id.to_string();
                                cfg.set_str("season_world.theme", id);
                                cfg.save();
                                actions.push(DialogAction::SeasonChanged);
                            }
                            if (idx + 1) % columns == 0 {
                                ui.end_row();
                            }
                        }
                    });
            });

            particle_card(ui, cfg, resolved, actions);

            let mut particles = cfg.get_bool("season_world.particles", true);
            let mut wallpaper = cfg.get_bool("season_world.desktop_wallpaper", true);
            let mut win_colors = cfg.get_bool("season_world.windows_colors", true);
            let mut lights = cfg.get_bool("season_world.window_lights", true);
            let mut pileup = cfg.get_bool("season_world.snow_pileup", true);
            let mut patrol = cfg.get_bool("season_world.patrol_events", true);
            let mut props = cfg.get_bool("season_world.interactive_props", true);

            section_card(ui, |ui| {
                ui.label(
                    RichText::new(bi("Effekte", "Effects"))
                        .strong()
                        .color(COL_TEXT()),
                );
                ui.add_space(4.0);
                let mut changed = false;
                changed |= ui
                    .checkbox(
                        &mut particles,
                        bi(
                            "❄ Fallende Animationen (Schnee / Laub / Blüten / Funken)",
                            "❄ Falling Animations (Snow / Leaves / Petals / Sparks)",
                        ),
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut lights,
                        bi(
                            "💡 Lichterketten / Deko auf Fenster-Oberkanten",
                            "💡 String lights / decor along window tops",
                        ),
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut pileup,
                        bi(
                            "🏔 Schnee / Blüten / Laub auf Fenstern & Taskleiste sammeln",
                            "🏔 Accumulate snow / petals / leaves on windows & taskbar",
                        ),
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut patrol,
                        bi(
                            "🚜 Räum-Events (z. B. gelber Schneepflug) automatisch",
                            "🚜 Automatic clearing events (e.g. yellow snowplow)",
                        ),
                    )
                    .changed();
                changed |= ui
                    .checkbox(
                        &mut props,
                        bi(
                            "⛄ Interaktive Desktop-Props (Drag & 3-Stufen-Stapeln)",
                            "⛄ Interactive desktop props (drag & 3-stage stacking)",
                        ),
                    )
                    .changed();
                if changed {
                    cfg.set_bool("season_world.particles", particles);
                    cfg.set_bool("season_world.window_lights", lights);
                    cfg.set_bool("season_world.snow_pileup", pileup);
                    cfg.set_bool("season_world.patrol_events", patrol);
                    cfg.set_bool("season_world.interactive_props", props);
                    cfg.save();
                    actions.push(DialogAction::SeasonChanged);
                }

                ui.add_space(6.0);
                let mut live_wx = cfg.get_bool("season_world.live_weather_fx", true);
                let mut day_night = cfg.get_bool("season_world.day_night_lights", false);
                let mut mouse_wind = cfg.get_bool("season_world.mouse_wind", true);
                let mut paw_prints = cfg.get_bool("season_world.paw_prints", true);
                let mut fx2 = false;
                fx2 |= ui.checkbox(&mut live_wx, bi("🌦 Live-Wetter-Effekte (Regen, Gewitter-Glimmen, Sonne)", "🌦 Live weather FX (rain, storm glow, sunbeams)")).changed();
                fx2 |= ui.checkbox(&mut day_night, bi("🌙 Lichterkette nur abends & nachts (18–07 Uhr)", "🌙 String lights only evening & night (18:00–07:00)")).changed();
                fx2 |= ui.checkbox(&mut mouse_wind, bi("💨 Maus-Wind-Physik (Cursor weht Flocken/Blüten)", "💨 Mouse-wind physics (cursor blows flakes/petals)")).changed();
                fx2 |= ui.checkbox(&mut paw_prints, bi("🐾 Pfotenabdrücke im Schnee/Sand/Laub", "🐾 Paw prints in snow/sand/leaves")).changed();
                if fx2 {
                    cfg.set_bool("season_world.live_weather_fx", live_wx);
                    cfg.set_bool("season_world.day_night_lights", day_night);
                    cfg.set_bool("season_world.mouse_wind", mouse_wind);
                    cfg.set_bool("season_world.paw_prints", paw_prints);
                    cfg.save();
                    actions.push(DialogAction::SeasonChanged);
                }

                ui.add_space(6.0);
                let mon_cur = cfg.get_str("season_world.monitors", "all");
                let mut mon_next = mon_cur.clone();
                ui.horizontal_wrapped(|ui| {
                    ui.label(bi("Monitore:", "Monitors:"));
                    egui::ComboBox::from_id_salt("sw_monitors")
                        .selected_text(match mon_cur.as_str() {
                            "primary" => bi("Nur Hauptmonitor", "Primary only"),
                            "secondary" => bi("Nur Zweitmonitor", "Secondary only"),
                            _ => bi("Alle Monitore", "All monitors"),
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut mon_next, "all".into(), bi("Alle Monitore", "All monitors"));
                            ui.selectable_value(&mut mon_next, "primary".into(), bi("Nur Hauptmonitor", "Primary only"));
                            ui.selectable_value(&mut mon_next, "secondary".into(), bi("Nur Zweitmonitor", "Secondary only"));
                        });
                });
                if mon_next != mon_cur {
                    cfg.set_str("season_world.monitors", &mon_next);
                    cfg.save();
                    actions.push(DialogAction::SeasonChanged);
                }

                let mut bl = cfg.get_str("season_world.app_blacklist", "");
                ui.horizontal_wrapped(|ui| {
                    ui.label(bi("App-Blacklist (ohne Schnee/Lichter):", "App blacklist (no snow/lights):"));
                    if ui.add(egui::TextEdit::singleline(&mut bl).hint_text("z. B. obs64.exe, blender.exe").desired_width(220.0)).changed() {
                        cfg.set_str("season_world.app_blacklist", &bl);
                        cfg.save();
                        actions.push(DialogAction::SeasonChanged);
                    }
                });
            });

            section_card(ui, |ui| {
                ui.label(
                    RichText::new(bi("Desktop-Theme (Windows)", "Desktop Theme (Windows)"))
                        .strong()
                        .color(COL_TEXT()),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(bi(
                        "Wähle für jeden Bereich: saisonal oder dein Original. Alles ist einzeln umschaltbar.",
                        "Pick per area: seasonal or your original. Each one is independent.",
                    ))
                    .color(COL_MUTED()),
                );
                ui.add_space(6.0);
                let mut effects = cfg.get_bool("season_world.effects", true);
                let mut tchanged = false;
                egui::Grid::new("desktop_theme_choice")
                    .num_columns(3)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        for (val, de, en) in [
                            (&mut wallpaper, "🖼 Hintergrundbild", "🖼 Wallpaper"),
                            (&mut win_colors, "🎨 Windows-Farben", "🎨 Windows colors"),
                            (&mut effects, "❄ Effekte (Schnee, Lichter, Props)", "❄ Effects (snow, lights, props)"),
                        ] {
                            ui.label(RichText::new(bi(de, en)).color(COL_TEXT()));
                            if crate::dialogs::tab_pill(ui, *val, bi("Saisonal", "Seasonal")) && !*val {
                                *val = true;
                                tchanged = true;
                            }
                            if crate::dialogs::tab_pill(ui, !*val, bi("Original", "Original")) && *val {
                                *val = false;
                                tchanged = true;
                            }
                            ui.end_row();
                        }
                    });
                if tchanged {
                    cfg.set_bool("season_world.desktop_wallpaper", wallpaper);
                    cfg.set_bool("season_world.windows_colors", win_colors);
                    cfg.set_bool("season_world.effects", effects);
                    cfg.save();
                    actions.push(DialogAction::SeasonChanged);
                }
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    let key = crate::season_world::desktop_theme::custom_wallpaper_key(resolved);
                    let cur_custom = cfg.get_str(&key, "");
                    if ui
                        .button(bi("🖼 Eigenes Bild für diese Saison…", "🖼 Custom image for this season…"))
                        .clicked()
                    {
                        if let Some(path) = crate::season_world::desktop_theme::pick_image_file_dialog() {
                            cfg.set_str(&key, &path);
                            cfg.set_bool("season_world.desktop_wallpaper", true);
                            cfg.save();
                            actions.push(DialogAction::SeasonChanged);
                        }
                    }
                    if !cur_custom.is_empty()
                        && ui.button(bi("↺ Standardbild", "↺ Default image")).clicked()
                    {
                        cfg.set_str(&key, "");
                        cfg.save();
                        actions.push(DialogAction::SeasonChanged);
                    }
                });
                ui.add_space(4.0);
                if ui
                    .button(bi(
                        "↩ Alles auf Original",
                        "↩ Everything original",
                    ))
                    .clicked()
                {
                    cfg.set_bool("season_world.desktop_wallpaper", false);
                    cfg.set_bool("season_world.windows_colors", false);
                    cfg.set_bool("season_world.effects", false);
                    cfg.save();
                    std::thread::spawn(|| {
                        let _ = crate::season_world::desktop_theme::restore_original_theme();
                    });
                    actions.push(DialogAction::SeasonChanged);
                }
            });

            section_card(ui, |ui| {
                ui.label(
                    RichText::new(bi("Sofort-Aktionen", "Quick Actions"))
                        .strong()
                        .color(COL_TEXT()),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if accent_button(
                        ui,
                        bi("🚜 Event / Schneepflug auslösen", "🚜 Trigger Event / Snowplow"),
                    )
                    .clicked()
                    {
                        actions.push(DialogAction::TriggerSeasonEvent);
                    }
                    if ui.button(bi("⛄ Prop spawnen", "⛄ Spawn Prop")).clicked() {
                        actions.push(DialogAction::SpawnSeasonProp);
                    }
                    if ui
                        .button(bi("🧹 Ablagerungen räumen", "🧹 Clear Pileups"))
                        .clicked()
                    {
                        actions.push(DialogAction::ClearSeasonLedges);
                    }
                });
                ui.add_space(8.0);
                ui.label(
                    RichText::new(bi(
                        "💡 Tipp: Ziehe Props per Drag & Drop direkt auf offene Fenster-Oberkanten und stapele 3 gleiche Teile übereinander (z. B. Schneekugeln → Schneemann, Bonsai, Sandburg oder Kürbis-Totem)!",
                        "💡 Tip: Drag & drop props directly onto open window tops and stack 3 matching pieces on top of each other (e.g. snowballs → Snowman, Sakura Bonsai, Sandcastle, or Pumpkin Totem)!",
                    ))
                    .color(COL_MUTED())
                    .size(12.5),
                );
            });
        });
}

/// "Schnee & Partikel": the single place that edits the particle profile of every season.
/// Slider drags change cfg in memory (the preview follows at once); releasing saves and
/// hands the profile to the running overlay, which eases into it.
fn particle_card(ui: &mut egui::Ui, cfg: &Config, theme: ActiveTheme, actions: &mut Vec<DialogAction>) {
    let before = SnowProfile::from_cfg(cfg);
    let mut p = before;
    let mut commit = false;
    section_card(ui, |ui| {
        ui.label(RichText::new(bi("❄ Schnee & Partikel", "❄ Snow & Particles")).strong().color(COL_TEXT()));
        ui.label(
            RichText::new(bi(
                "Gilt für alle Jahreszeiten – Schnee, Blüten, Laub, Funken & Glühwürmchen.",
                "Applies to every season – snow, petals, leaves, sparks & fireflies.",
            ))
            .color(COL_MUTED())
            .size(12.5),
        );
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for (key, de, en) in PRESETS {
                if crate::dialogs::tab_pill(ui, p.preset_key() == Some(key), bi(de, en)) {
                    p = SnowProfile::preset(key).unwrap_or(p);
                    commit = true;
                }
            }
        });
        ui.add_space(8.0);
        preview(ui, cfg, &p, theme);
        ui.add_space(8.0);
        let mut wind = p.wind / 200.0;
        let narrow = ui.available_width() < 425.0;
        egui::Grid::new(("particle_sliders", narrow)).num_columns(if narrow { 1 } else { 2 }).spacing([12.0, 6.0]).show(ui, |ui| {
            let mut row = |ui: &mut egui::Ui, label: &str, slider: egui::Slider| {
                ui.label(RichText::new(label).color(COL_TEXT()));
                if narrow {
                    ui.end_row();
                }
                let r = ui.add(slider);
                // Clicks and keys commit at once, drags on release (no disk write per frame).
                commit |= r.drag_stopped() || (r.changed() && !r.dragged());
                ui.end_row();
            };
            row(ui, bi("Menge", "Amount"), egui::Slider::new(&mut p.density, 0.0..=300.0).suffix(" %"));
            row(ui, bi("Fallgeschwindigkeit", "Fall speed"), egui::Slider::new(&mut p.speed, 10.0..=400.0).suffix(" %"));
            row(ui, bi("Größe", "Size"), egui::Slider::new(&mut p.size, 30.0..=250.0).suffix(" %"));
            row(ui, bi("Wind ← →", "Wind ← →"), egui::Slider::new(&mut wind, -1.0..=1.0).fixed_decimals(2));
            row(ui, bi("Aufbau (pro Minute)", "Build-up (per minute)"), egui::Slider::new(&mut p.growth, 0.0..=100.0).suffix(" %"));
            row(ui, bi("Schmelzen (pro Minute)", "Melting (per minute)"), egui::Slider::new(&mut p.melt, 0.0..=100.0).suffix(" %"));
            row(ui, bi("Schneepflug ab Füllhöhe", "Plow at fill level"), egui::Slider::new(&mut p.plow_at, 10.0..=100.0).suffix(" %"));
        });
        p.wind = wind * 200.0;
        ui.label(
            RichText::new(bi(
                "💬 Tipp: Schreib Kylie einfach „mehr Schnee“, „Schnee langsamer“ oder „Schneesturm“.",
                "💬 Tip: Just tell Kylie “more snow”, “slower snow” or “blizzard”.",
            ))
            .color(COL_MUTED())
            .size(12.0),
        );
    });
    if p != before {
        p.store(cfg);
    }
    if commit {
        if p.density == 0.0 && p.growth == 0.0 {
            cfg.set_bool("season_world.particles", false);
            actions.push(DialogAction::ClearSeasonLedges);
        } else if before.density == 0.0 && p.density > 0.0 {
            cfg.set_bool("season_world.particles", true);
        }
        cfg.save();
        actions.push(DialogAction::SeasonChanged);
    }
}

/// Small painter-drawn sky with the same parameters. Stateless: every particle position
/// is a function of its index and the clock, so nothing is stored between frames.
fn preview(ui: &mut egui::Ui, cfg: &Config, p: &SnowProfile, theme: ActiveTheme) {
    let still = cfg.get_bool("ui.reduced_motion", false);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 96.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 10.0, Color32::from_rgb(34, 38, 58));
    // Phases advance by speed × dt, so dragging the speed slider never makes particles jump.
    let dt = if still { 0.0 } else { ui.input(|i| i.stable_dt).min(0.1) };
    let id = egui::Id::new("particle_preview_phase");
    // ponytail: the preview bank runs 20× faster than real time so the plow cadence is visible.
    let net = (p.growth - p.melt).max(0.0) / 60.0 * 20.0;
    let (fall, bank) = ui.data_mut(|d| {
        let ph = d.get_temp_mut_or_default::<(f32, f32)>(id);
        ph.0 = (ph.0 + dt * p.speed / 100.0) % 10_000.0;
        ph.1 = if net > 0.0 { (ph.1 + dt * net) % p.plow_at } else { 0.0 };
        *ph
    });
    let t = if still { 0.0 } else { ui.input(|i| i.time) as f32 };
    // Gentle easing when a preset jumps the amount; reduced motion shows the value directly.
    let density = if still {
        p.density
    } else {
        ui.ctx().animate_value_with_time(egui::Id::new("particle_preview_density"), p.density, 0.4)
    };
    let hash = |i: u32, k: u32| ((i.wrapping_mul(2654435761) ^ k.wrapping_mul(40503)) % 1000) as f32 / 1000.0;
    let count = (density / 100.0 * 26.0).round() as u32;
    let (w, h) = (rect.width(), rect.height());
    for i in 0..count {
        let y = (hash(i, 2) * (h + 12.0) + fall * (16.0 + 22.0 * hash(i, 1))) % (h + 12.0) - 6.0;
        let drift = p.wind * 0.25 * (y / h) + 4.0 * (t * 0.9 + i as f32).sin();
        let x = (hash(i, 3) * w + drift).rem_euclid(w);
        let r = (1.4 + 1.8 * hash(i, 4)) * p.size / 100.0;
        let col = match theme {
            ActiveTheme::Spring => Color32::from_rgb(255, 183, 206),
            ActiveTheme::Autumn | ActiveTheme::Halloween => [Color32::from_rgb(232, 128, 52), Color32::from_rgb(200, 72, 40), Color32::from_rgb(240, 186, 70)][(i % 3) as usize],
            ActiveTheme::Summer => Color32::from_rgb(250, 232, 120),
            ActiveTheme::NewYear => [COL_ACCENT(), COL_OK(), Color32::from_rgb(120, 180, 255), Color32::from_rgb(255, 214, 90)][(i % 4) as usize],
            _ => Color32::from_rgb(240, 246, 255),
        };
        painter.circle_filled(rect.min + egui::vec2(x, y), r, col);
    }
    let fill = bank / 100.0;
    let bank = egui::Rect::from_min_max(egui::pos2(rect.min.x + 10.0, rect.max.y - 6.0 - 14.0 * fill), egui::pos2(rect.max.x - 10.0, rect.max.y - 6.0));
    painter.rect_filled(bank, 4.0, Color32::from_rgb(232, 240, 252));
    painter.line_segment(
        [egui::pos2(rect.min.x + 10.0, rect.max.y - 6.0), egui::pos2(rect.max.x - 10.0, rect.max.y - 6.0)],
        egui::Stroke::new(2.0, Color32::from_rgb(168, 174, 190)), // fixed: the preview sky is dark in both themes
    );
    if count == 0 {
        painter.text(rect.center(), egui::Align2::CENTER_CENTER, bi("Gerade ruhig ☁", "All calm ☁"), egui::FontId::proportional(13.0), Color32::from_rgb(168, 174, 190));
    }
    // ponytail: "Aus" with no visible bank is a static picture — no 60 FPS repaint for it.
    if !still && (count > 0 || fill > 0.0) && ui.is_rect_visible(rect) {
        ui.ctx().request_repaint();
    }
}
