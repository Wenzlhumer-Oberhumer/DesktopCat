use eframe::egui::{self, Color32, RichText};

use crate::config::Config;
use crate::dialogs::{
    accent_button, bi, section_card, status_badge, DialogAction, COL_ACCENT, COL_MUTED, COL_OK,
    COL_TEXT,
};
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
    _store: &crate::memory_store::MemoryStore,
) {
    ui.heading(
        RichText::new(bi("❄ Saison-Welt Zentrale", "❄ Season World Hub"))
            .color(COL_ACCENT)
            .size(20.0),
    );
    ui.label(
        RichText::new(bi(
            "Gestalte deinen Desktop je nach Jahreszeit & Event — mit Schneepflug, Lichterketten, Fenstersims-Effekten & interaktiven Props.",
            "Customize your desktop by season & event — with snowplows, string lights, window-ledge accumulation & interactive props.",
        ))
        .color(COL_MUTED),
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
            COL_ACCENT,
            Color32::from_rgb(62, 42, 54),
        );
        status_badge(
            ui,
            bi(
                "🛡 Vollbild-Schutz: Aktiv (kein Schnee über Vollbild-Apps)",
                "🛡 Fullscreen Guard: Active (no snow over fullscreen apps)",
            ),
            COL_OK,
            Color32::from_rgb(30, 54, 42),
        );
    });
    ui.add_space(10.0);

    egui::ScrollArea::vertical()
        .id_salt("season_hub_scroll")
        .show(ui, |ui| {
            if !seasons_only {
                let mut mode = cfg.get_str("season_world.mode", "cat_and_world");
                section_card(ui, |ui| {
                    ui.label(
                        RichText::new(bi("Anzeigemodus", "Display Mode"))
                            .strong()
                            .color(COL_TEXT),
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
                        .color(COL_TEXT),
                );
                ui.add_space(6.0);
                egui::Grid::new("season_themes_grid")
                    .num_columns(2)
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
                            if idx % 2 == 1 {
                                ui.end_row();
                            }
                        }
                    });
            });

            let mut intensity = cfg.get_str("season_world.intensity", "normal");
            let mut particles = cfg.get_bool("season_world.particles", true);
            let mut wallpaper = cfg.get_bool("season_world.desktop_wallpaper", true);
            let mut win_colors = cfg.get_bool("season_world.windows_colors", true);
            let mut lights = cfg.get_bool("season_world.window_lights", true);
            let mut pileup = cfg.get_bool("season_world.snow_pileup", true);
            let mut patrol = cfg.get_bool("season_world.patrol_events", true);
            let mut props = cfg.get_bool("season_world.interactive_props", true);

            section_card(ui, |ui| {
                ui.label(
                    RichText::new(bi("Effekte & Intensität", "Effects & Intensity"))
                        .strong()
                        .color(COL_TEXT),
                );
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(bi("Intensität:", "Intensity:"));
                    for &(id, de, en) in &[
                        ("low", "Dezent", "Subtle"),
                        ("normal", "Normal", "Normal"),
                        ("high", "Stark", "High"),
                    ] {
                        if ui
                            .selectable_value(&mut intensity, id.to_string(), bi(de, en))
                            .clicked()
                        {
                            cfg.set_str("season_world.intensity", id);
                            cfg.save();
                            actions.push(DialogAction::SeasonChanged);
                        }
                    }
                });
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
            });

            section_card(ui, |ui| {
                ui.label(
                    RichText::new(bi("Desktop-Theme (Windows)", "Desktop Theme (Windows)"))
                        .strong()
                        .color(COL_TEXT),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(bi(
                        "Wähle für jeden Bereich: saisonal oder dein Original. Alles ist einzeln umschaltbar.",
                        "Pick per area: seasonal or your original. Each one is independent.",
                    ))
                    .color(COL_MUTED),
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
                            ui.label(RichText::new(bi(de, en)).color(COL_TEXT));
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
                        .color(COL_TEXT),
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
                    .color(COL_MUTED)
                    .size(12.5),
                );
            });
        });
}
