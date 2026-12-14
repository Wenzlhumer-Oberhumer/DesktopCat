use eframe::egui::{self, RichText};

use crate::accessories::{is_accessory_allowed, ACCESSORY_NAMES};
use crate::achievements::{get_achievement_status, ACHIEVEMENTS};
use crate::config::Config;
use crate::dialogs::{
    accent_button, bi, is_en, section_card, DialogAction, PreviewTexture, COL_ACCENT, COL_MUTED,
    COL_TEXT,
};
use crate::i18n;
use crate::memory_store::MemoryStore;
use crate::pet_care::{get_character_unlock_req, is_character_unlocked};
use crate::sprites::CHARACTERS;

pub struct CharacterTreeState {
    pub selected_char: String,
    pub worn: Vec<String>,
    pub bed_visible: bool,
}

impl CharacterTreeState {
    pub fn from_cfg(cfg: &Config) -> Self {
        let selected_char = cfg.get_str("pet.character", "cat_mochi");
        let raw_worn = cfg.get_str("fun.worn", "");
        let worn = if raw_worn.is_empty() {
            Vec::new()
        } else {
            raw_worn
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        };
        let bed_visible = cfg.get_bool("furniture.bed_visible", true);
        Self {
            selected_char,
            worn,
            bed_visible,
        }
    }
}

fn accessory_label(acc: &str) -> String {
    let key = format!("acc.{acc}");
    let tr = i18n::tr(&key);
    if tr != key {
        tr
    } else {
        acc.replace('_', " ")
    }
}

pub fn ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cfg: &Config,
    store: &MemoryStore,
    state: &mut CharacterTreeState,
    preview: &mut PreviewTexture,
    actions: &mut Vec<DialogAction>,
) {
    ui.heading(
        RichText::new(bi(
            "🌳 Charakterbaum, Garderobe & Erfolge",
            "🌳 Character Tree, Wardrobe & Achievements",
        ))
        .color(COL_ACCENT)
        .size(20.0),
    );
    ui.add_space(8.0);

    ui.columns(2, |cols| {
        // Left: Live preview + toys + wardrobe
        cols[0].vertical(|ui| {
            egui::ScrollArea::vertical()
                .id_salt("char_tree_left")
                .show(ui, |ui| {
                    section_card(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            preview.show(ui, ctx, &state.selected_char, &state.worn, 136.0);
                            let info = CHARACTERS
                                .iter()
                                .find(|c| c.id == state.selected_char)
                                .unwrap_or(&CHARACTERS[0]);
                            ui.label(
                                RichText::new(format!("{} {}", info.emoji, info.name))
                                    .strong()
                                    .size(16.0)
                                    .color(COL_TEXT),
                            );
                            ui.label(RichText::new(info.species()).color(COL_MUTED));
                        });
                    });

                    section_card(ui, |ui| {
                        ui.label(
                            RichText::new(bi("🏠 Möbel & Spielzeug", "🏠 Furniture & Toys"))
                                .strong()
                                .color(COL_TEXT),
                        );
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .checkbox(
                                    &mut state.bed_visible,
                                    bi("🛏 Körbchen anzeigen", "🛏 Show pet bed"),
                                )
                                .changed()
                            {
                                cfg.set_bool("furniture.bed_visible", state.bed_visible);
                                cfg.save();
                                actions.push(DialogAction::ToggleBed(state.bed_visible));
                            }
                            if accent_button(ui, bi("🧶 Wollknäuel", "🧶 Throw Yarn")).clicked()
                            {
                                actions.push(DialogAction::SpawnYarn);
                            }
                        });
                    });

                    section_card(ui, |ui| {
                        ui.label(
                            RichText::new(bi("🎀 Accessoires", "🎀 Accessories"))
                                .strong()
                                .color(COL_TEXT),
                        );
                        if cfg.get_bool("fun.weather_outfits", true) {
                            ui.label(
                                RichText::new(bi(
                                    "🌦 Wetter- & Saison-Outfits werden zusätzlich automatisch kombiniert.",
                                    "🌦 Weather & seasonal outfits are also automatically combined.",
                                ))
                                .color(COL_MUTED)
                                .size(11.5),
                            );
                        }
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .small_button(bi("✖ Alle ausziehen", "✖ Unequip all"))
                                .clicked()
                            {
                                state.worn.clear();
                                cfg.set_str("fun.worn", "");
                                cfg.save();
                                actions.push(DialogAction::ConfigChanged);
                            }
                            for &acc in ACCESSORY_NAMES {
                                if !is_accessory_allowed(&state.selected_char, acc) {
                                    continue;
                                }
                                let has = state.worn.iter().any(|w| w == acc);
                                if ui.selectable_label(has, accessory_label(acc)).clicked() {
                                    if has {
                                        state.worn.retain(|w| w != acc);
                                    } else {
                                        state.worn.push(acc.to_string());
                                    }
                                    cfg.set_str("fun.worn", &state.worn.join(","));
                                    cfg.save();
                                    actions.push(DialogAction::ConfigChanged);
                                }
                            }
                        });
                    });
                });
        });

        // Right: All 17 characters + Achievements
        cols[1].vertical(|ui| {
            egui::ScrollArea::vertical()
                .id_salt("char_tree_right")
                .show(ui, |ui| {
                    section_card(ui, |ui| {
                        ui.label(
                            RichText::new(bi(
                                "🐾 Alle 17 Gefährten (8 Level-Stufen)",
                                "🐾 All 17 Companions (8 Levels)",
                            ))
                            .strong()
                            .color(COL_TEXT),
                        );
                        ui.add_space(6.0);
                        for ch in CHARACTERS {
                            let (unlocked, _, _) = is_character_unlocked(ch.id, Some(store));
                            let (req_lvl, req_pts) = get_character_unlock_req(ch.id);
                            let is_cur = state.selected_char == ch.id;
                            ui.horizontal_wrapped(|ui| {
                                if unlocked {
                                    let label =
                                        format!("{} {} — {}", ch.emoji, ch.name, ch.species());
                                    if ui.selectable_label(is_cur, label).clicked() {
                                        state.selected_char = ch.id.to_string();
                                        cfg.set_str("pet.character", ch.id);
                                        cfg.save();
                                        actions.push(DialogAction::CharacterSelected(
                                            ch.id.to_string(),
                                        ));
                                    }
                                } else {
                                    let locked_lbl = if is_en() {
                                        format!(
                                            "🔒 {} {} (Level {req_lvl} / {req_pts} FP)",
                                            ch.emoji, ch.name
                                        )
                                    } else {
                                        format!(
                                            "🔒 {} {} (Ab Level {req_lvl} / {req_pts} FP)",
                                            ch.emoji, ch.name
                                        )
                                    };
                                    ui.label(RichText::new(locked_lbl).color(COL_MUTED));
                                }
                            });
                        }
                    });

                    let done_count = ACHIEVEMENTS
                        .iter()
                        .filter(|a| get_achievement_status(store, a).2)
                        .count();
                    section_card(ui, |ui| {
                        let ach_hdr = if is_en() {
                            format!("🏆 Achievements ({}/{})", done_count, ACHIEVEMENTS.len())
                        } else {
                            format!("🏆 Erfolge ({}/{})", done_count, ACHIEVEMENTS.len())
                        };
                        ui.label(RichText::new(ach_hdr).strong().color(COL_TEXT));
                        ui.add_space(4.0);
                        for a in ACHIEVEMENTS {
                            let (cur, target, done) = get_achievement_status(store, a);
                            let col = if done { COL_ACCENT } else { COL_MUTED };
                            ui.label(
                                RichText::new(format!(
                                    "{} {} — {} ({cur}/{target}, +{} FP)",
                                    if done { "✅" } else { "⬜" },
                                    a.title,
                                    a.desc,
                                    a.fp_reward
                                ))
                                .color(col)
                                .size(12.0),
                            );
                        }
                    });
                });
        });
    });
}
