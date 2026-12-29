use eframe::egui::{self, RichText};

use crate::accessories::{
    is_accessory_allowed, ACCESSORY_NAMES, BACK_SLOT_PRIORITY, BODY_SLOT_PRIORITY,
    EYES_SLOT_PRIORITY, HEAD_SLOT_PRIORITY, HELD_SLOT_PRIORITY, NECK_SLOT_PRIORITY,
    TAIL_SLOT_PRIORITY,
};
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WardrobeTab {
    All,
    Head,
    Eyes,
    Neck,
    Body,
    Back,
    Held,
}

pub struct CharacterTreeState {
    pub selected_char: String,
    pub worn: Vec<String>,
    pub bed_visible: bool,
    pub wardrobe_tab: WardrobeTab,
    show_companions: bool,
    sort_by: usize,
    draft_first: bool,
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
            wardrobe_tab: WardrobeTab::All,
            show_companions: false,
            sort_by: 0,
            draft_first: false,
        }
    }
}

pub(super) fn accessory_label(acc: &str) -> String {
    let en = is_en();
    let localized = match acc {
        // Head
        "chef_hat" => Some(if en { "👨‍🍳 Chef Hat" } else { "👨‍🍳 Kochmütze" }),
        "pirate_hat" => Some(if en { "🏴‍☠️ Pirate Hat" } else { "🏴‍☠️ Piratenhut" }),
        "witch_hat" => Some(if en { "🧙‍♀️ Witch Hat" } else { "🧙‍♀️ Hexenhut" }),
        "gamer_headset" => Some(if en { "🎮 RGB Headset" } else { "🎮 Gamer-Headset" }),
        "halo" => Some(if en { "😇 Golden Halo" } else { "😇 Heiligenschein" }),
        "party_hat" => Some(if en { "🥳 Party Hat" } else { "🥳 Partyhut" }),
        "nightcap" => Some(if en { "🌙 Nightcap" } else { "🌙 Schlafmütze" }),
        "earmuffs" => Some(if en { "❄️ Earmuffs" } else { "❄️ Ohrenschützer" }),
        "pumpkin_hat" => Some(if en { "🎃 Pumpkin Hat" } else { "🎃 Kürbishut" }),
        "santa_hat" => Some(if en { "🎅 Santa Hat" } else { "🎅 Nikolausmütze" }),
        "beanie" => Some(if en { "🧶 Beanie" } else { "🧶 Strickmütze" }),
        "crown" => Some(if en { "👑 Crown" } else { "👑 Krone" }),
        "flower_crown" => Some(if en { "🌸 Flower Crown" } else { "🌸 Blumenkranz" }),
        "headphones" => Some(if en { "🎧 Headphones" } else { "🎧 Kopfhörer" }),
        "strawberry_hat" => Some(if en { "🍓 Strawberry Hat" } else { "🍓 Erdbeermütze" }),
        "wizard_hat" => Some(if en { "🧙 Wizard Hat" } else { "🧙 Zauberhut" }),
        // Eyes
        "hacker_glasses" => Some(if en { "💚 Hacker Glasses" } else { "💚 Hacker-Brille" }),
        "sunglasses" => Some(if en { "🕶️ Sunglasses" } else { "🕶️ Sonnenbrille" }),
        "heart_glasses" => Some(if en { "💖 Heart Glasses" } else { "💖 Herzbrille" }),
        "new_year" => Some(if en { "🎆 New Year Glasses" } else { "🎆 Silvester-Brille" }),
        // Neck
        "flower_lei" => Some(if en { "🌺 Flower Lei" } else { "🌺 Blumenkette" }),
        "scarf" => Some(if en { "🧣 Red Scarf" } else { "🧣 Roter Schal" }),
        "cozy_scarf" => Some(if en { "🧣 Cozy Scarf" } else { "🧣 Kuschelschal" }),
        "bow" => Some(if en { "🎀 Neck Bow" } else { "🎀 Schleife" }),
        "bandana" => Some(if en { "🧣 Bandana" } else { "🧣 Bandana" }),
        "bell_collar" => Some(if en { "🔔 Bell Collar" } else { "🔔 Glöckchen" }),
        // Body
        "hoodie" => Some(if en { "🧥 Pastel Hoodie" } else { "🧥 Kuschel-Hoodie" }),
        "raincoat" => Some(if en { "🌧️ Raincoat" } else { "🌧️ Regenmantel" }),
        "knitted_cardigan" => Some(if en { "🧶 Cardigan" } else { "🧶 Strickjacke" }),
        // Back & Aura
        "cape" => Some(if en { "🦸 Royal Cape" } else { "🦸 Helden-Umhang" }),
        "angel_wings" => Some(if en { "🪽 Angel Wings" } else { "🪽 Engelsflügel" }),
        "bat_wings" => Some(if en { "🦇 Bat Wings" } else { "🦇 Fledermausflügel" }),
        "mini_backpack" => Some(if en { "🎒 Mini Backpack" } else { "🎒 Mini-Rucksack" }),
        "cloud" => Some(if en { "☁️ Floating Cloud" } else { "☁️ Schwebewolke" }),
        "tail_bow" => Some(if en { "🎀 Tail Bow" } else { "🎀 Schwanzschleife" }),
        // Held
        "boba_tea" => Some(if en { "🧋 Boba Tea" } else { "🧋 Bubble Tea" }),
        "lantern" => Some(if en { "🏮 Golden Lantern" } else { "🏮 Goldene Laterne" }),
        "umbrella" => Some(if en { "☂️ Umbrella" } else { "☂️ Regenschirm" }),
        "fan" => Some(if en { "🪭 Paper Fan" } else { "🪭 Fächer" }),
        "teacup" => Some(if en { "🍵 Teacup" } else { "🍵 Teetasse" }),
        _ => None,
    };
    if let Some(lbl) = localized {
        return super::dialog_text(lbl);
    }
    let key = format!("acc.{acc}");
    let tr = i18n::tr(&key);
    if tr != key {
        super::dialog_text(&tr)
    } else {
        acc.replace('_', " ")
    }
}

fn accessory_in_tab(acc: &str, tab: WardrobeTab) -> bool {
    match tab {
        WardrobeTab::All => true,
        WardrobeTab::Head => HEAD_SLOT_PRIORITY.contains(&acc),
        WardrobeTab::Eyes => EYES_SLOT_PRIORITY.contains(&acc),
        WardrobeTab::Neck => NECK_SLOT_PRIORITY.contains(&acc),
        WardrobeTab::Body => BODY_SLOT_PRIORITY.contains(&acc),
        WardrobeTab::Back => {
            BACK_SLOT_PRIORITY.contains(&acc) || TAIL_SLOT_PRIORITY.contains(&acc) || acc == "cloud"
        }
        WardrobeTab::Held => HELD_SLOT_PRIORITY.contains(&acc),
    }
}

pub(super) fn slot_group_for(acc: &str) -> Option<&'static [&'static str]> {
    for group in [
        HEAD_SLOT_PRIORITY,
        EYES_SLOT_PRIORITY,
        NECK_SLOT_PRIORITY,
        BODY_SLOT_PRIORITY,
        BACK_SLOT_PRIORITY,
        HELD_SLOT_PRIORITY,
        TAIL_SLOT_PRIORITY,
    ] {
        if group.contains(&acc) {
            return Some(group);
        }
    }
    None
}

const OUTFIT_PRESETS: &[(&str, &str, &[&str])] = &[
    ("🎮 Gamer", "🎮 Gamer", &["gamer_headset", "hacker_glasses", "hoodie"]),
    ("🧙 Magier", "🧙 Mage", &["witch_hat", "cape", "lantern"]),
    (
        "❄ Winter-Kuschel",
        "❄ Winter Cozy",
        &["beanie", "cozy_scarf", "knitted_cardigan", "teacup"],
    ),
    (
        "🏖 Sommer-Vibes",
        "🏖 Summer Vibes",
        &["sunglasses", "flower_lei", "fan"],
    ),
    (
        "🧋 Cozy Café",
        "🧋 Cozy Café",
        &["headphones", "hoodie", "boba_tea"],
    ),
    ("😇 Engel", "😇 Angel", &["halo", "angel_wings", "cloud"]),
];

pub fn ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cfg: &Config,
    store: &MemoryStore,
    state: &mut CharacterTreeState,
    preview: &mut PreviewTexture,
    actions: &mut Vec<DialogAction>,
) {
    let compact = ui.available_width() < 660.0;
    if compact {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut state.show_companions, false, bi("Garderobe", "Wardrobe"));
            ui.selectable_value(&mut state.show_companions, true, bi("Gefährten & Erfolge", "Pets & achievements"));
        });
    } else {
        ui.heading(RichText::new(bi(
            "🌳 Charakterbaum, Garderobe & Erfolge",
            "🌳 Character Tree, Wardrobe & Achievements",
        )).color(COL_ACCENT()).size(20.0));
        ui.add_space(8.0);
    }

    ui.columns(if compact { 1 } else { 2 }, |cols| {
        // Left: Live preview + toys + wardrobe
        if !compact || !state.show_companions {
            egui::ScrollArea::both()
                .id_salt("char_tree_left")
                .min_scrolled_height(40.0)
                .show(&mut cols[0], |ui| {
                    let editing = state.draft_first || state.selected_char == "custom";
                    if editing {
                        editor_ui(ui, cfg, state, actions);
                    }
                    section_card(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.strong(bi("Aktives Tier", "Active pet"));
                            preview.show(ui, ctx, &state.selected_char, &state.worn, 136.0);
                            if state.selected_char == "custom" {
                                ui.label(cfg.get_str("pet.name", "Kylie"));
                                return;
                            }
                            let info = CHARACTERS
                                .iter()
                                .find(|c| c.id == state.selected_char)
                                .unwrap_or(&CHARACTERS[0]);
                            ui.label(
                                RichText::new(format!("{} {}", super::dialog_text(info.emoji), info.name))
                                    .strong()
                                    .size(16.0)
                                    .color(COL_TEXT()),
                            );
                            ui.label(RichText::new(info.species()).color(COL_MUTED()));
                            if !editing && ui.button(bi("Entwurf bearbeiten", "Edit draft")).clicked() {
                                state.draft_first = true;
                                ui.scroll_to_cursor(Some(egui::Align::Min));
                            }
                            // Extra pets (#9): up to two companions next to the main pet.
                            let main = cfg.get_str("pet.character", "cat_mochi");
                            let mut list: Vec<String> = cfg
                                .get_str("pets.companions", "")
                                .split(',')
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty())
                                .collect();
                            let id = state.selected_char.clone();
                            if id != main {
                                let has = list.contains(&id);
                                let label = if has {
                                    bi("➖ Begleiter entfernen", "➖ Remove companion")
                                } else {
                                    bi("➕ Als Begleiter dazuholen", "➕ Add as companion")
                                };
                                if ui.add_enabled(has || list.len() < 2, egui::Button::new(label)).clicked() {
                                    if has {
                                        list.retain(|c| *c != id);
                                    } else {
                                        list.push(id);
                                    }
                                    cfg.set_str("pets.companions", &list.join(","));
                                    cfg.save();
                                }
                                if !has && list.len() >= 2 {
                                    ui.label(RichText::new(bi("Max. 2 Begleiter", "Max 2 companions")).color(COL_MUTED()).size(11.0));
                                }
                            }
                        });
                    });

                    if !editing { editor_ui(ui, cfg, state, actions); }

                    section_card(ui, |ui| {
                        ui.label(
                            RichText::new(bi("🏠 Möbel & Spielzeug", "🏠 Furniture & Toys"))
                                .strong()
                                .color(COL_TEXT()),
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
                        let allowed_total = ACCESSORY_NAMES
                            .iter()
                            .filter(|&&a| is_accessory_allowed(&state.selected_char, a))
                            .count();
                        let hdr = if is_en() {
                            format!(
                                "🎀 Wardrobe ({} worn • {} available)",
                                state.worn.len(),
                                allowed_total
                            )
                        } else {
                            format!(
                                "🎀 Garderobe ({} an • {} verfügbar)",
                                state.worn.len(),
                                allowed_total
                            )
                        };
                        ui.label(RichText::new(hdr).strong().color(COL_TEXT()));
                        if cfg.get_bool("fun.weather_outfits", true) {
                            ui.label(
                                RichText::new(bi(
                                    "🌦 Wetter- & Saison-Outfits werden zusätzlich automatisch kombiniert.",
                                    "🌦 Weather & seasonal outfits are also automatically combined.",
                                ))
                                .color(COL_MUTED())
                                .size(11.5),
                            );
                        }
                        ui.add_space(6.0);

                        // 1-Click Outfit Presets
                        ui.label(
                            RichText::new(bi("✨ 1-Klick Outfits:", "✨ 1-Click Outfits:"))
                                .size(12.0)
                                .color(COL_MUTED()),
                        );
                        ui.add_space(2.0);
                        ui.horizontal_wrapped(|ui| {
                            for &(de, en, items) in OUTFIT_PRESETS {
                                if ui.small_button(bi(de, en)).clicked() {
                                    state.worn = items
                                        .iter()
                                        .copied()
                                        .filter(|a| is_accessory_allowed(&state.selected_char, a))
                                        .map(|s| s.to_string())
                                        .collect();
                                    cfg.set_str("fun.worn", &state.worn.join(","));
                                    cfg.save();
                                    actions.push(DialogAction::ConfigChanged);
                                }
                            }
                            if ui
                                .small_button(bi("✖ Alle aus", "✖ Clear"))
                                .clicked()
                            {
                                state.worn.clear();
                                cfg.set_str("fun.worn", "");
                                cfg.save();
                                actions.push(DialogAction::ConfigChanged);
                            }
                        });

                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(4.0);

                        // Categorized Wardrobe Tabs
                        ui.horizontal_wrapped(|ui| {
                            for &(tab, de, en) in &[
                                (WardrobeTab::All, "Alle", "All"),
                                (WardrobeTab::Head, "🎩 Kopf", "🎩 Head"),
                                (WardrobeTab::Eyes, "🕶 Augen", "🕶 Eyes"),
                                (WardrobeTab::Neck, "🧣 Hals", "🧣 Neck"),
                                (WardrobeTab::Body, "🧥 Kleidung", "🧥 Body"),
                                (WardrobeTab::Back, "🪽 Rücken", "🪽 Back"),
                                (WardrobeTab::Held, "🧋 Gehalten", "🧋 Held"),
                            ] {
                                ui.selectable_value(&mut state.wardrobe_tab, tab, bi(de, en));
                            }
                        });
                        ui.add_space(6.0);

                        ui.horizontal_wrapped(|ui| {
                            let mut any_shown = false;
                            for &acc in ACCESSORY_NAMES {
                                if !is_accessory_allowed(&state.selected_char, acc)
                                    || !accessory_in_tab(acc, state.wardrobe_tab)
                                {
                                    continue;
                                }
                                any_shown = true;
                                let has = state.worn.iter().any(|w| w == acc);
                                let owned = crate::quests::owns(store, acc);
                                let label = if owned {
                                    accessory_label(acc).to_string()
                                } else {
                                    format!("🔒 {} · {}🍪", accessory_label(acc), crate::quests::PREMIUM_COST)
                                };
                                if ui.selectable_label(has, label).clicked() {
                                    if !owned && !crate::quests::buy(store, acc) {
                                        continue; // not enough treats
                                    }
                                    if has {
                                        state.worn.retain(|w| w != acc);
                                    } else {
                                        if let Some(group) = slot_group_for(acc) {
                                            state.worn.retain(|w| !group.contains(&w.as_str()));
                                        }
                                        state.worn.push(acc.to_string());
                                    }
                                    cfg.set_str("fun.worn", &state.worn.join(","));
                                    cfg.save();
                                    actions.push(DialogAction::ConfigChanged);
                                }
                            }
                            if !any_shown {
                                ui.label(
                                    RichText::new(bi(
                                        "Keine kompatiblen Accessoires in dieser Kategorie für diesen Gefährten.",
                                        "No compatible accessories in this category for this companion.",
                                    ))
                                    .color(COL_MUTED())
                                    .size(11.5),
                                );
                            }
                        });
                    });
                });
        }

        // Right: All 17 characters + Achievements
        if !compact || state.show_companions {
            egui::ScrollArea::both()
                .id_salt("char_tree_right")
                .min_scrolled_height(40.0)
                .show(&mut cols[usize::from(!compact)], |ui| {
                    section_card(ui, |ui| {
                        ui.label(
                            RichText::new(bi(
                                "🐾 Alle 17 Gefährten (8 Level-Stufen)",
                                "🐾 All 17 Companions (8 Levels)",
                            ))
                            .strong()
                            .color(COL_TEXT()),
                        );
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            for (i, title) in [bi("Nächste Stufe", "Next level"), bi("Art", "Species"), "Name"].iter().enumerate() {
                                ui.selectable_value(&mut state.sort_by, i, *title);
                            }
                        });
                        let mut pets = CHARACTERS.iter().collect::<Vec<_>>();
                        match state.sort_by {
                            1 => pets.sort_by_key(|ch| ch.species()),
                            2 => pets.sort_by_key(|ch| ch.name),
                            _ => {
                                let level = crate::fun::level_for(store.get_friendship_points()).0;
                                pets.sort_by_key(|ch| {
                                    let need = get_character_unlock_req(ch.id).0;
                                    (need != level + 1, need)
                                });
                            }
                        }
                        for ch in pets {
                            let (unlocked, _, _) = is_character_unlocked(ch.id, Some(store));
                            let (req_lvl, req_pts) = get_character_unlock_req(ch.id);
                            let is_cur = state.selected_char == ch.id;
                            let icon = super::dialog_text(ch.emoji);
                            ui.horizontal_wrapped(|ui| {
                                if unlocked {
                                    let label =
                                        format!("{icon} {} — {}", ch.name, ch.species());
                                    if ui.selectable_label(is_cur, label).clicked() {
                                        state.draft_first = false;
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
                                            icon, ch.name
                                        )
                                    } else {
                                        format!(
                                            "🔒 {} {} (Ab Level {req_lvl} / {req_pts} FP)",
                                            icon, ch.name
                                        )
                                    };
                                    ui.label(RichText::new(locked_lbl).color(COL_MUTED()));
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
                        ui.label(RichText::new(ach_hdr).strong().color(COL_TEXT()));
                        ui.add_space(4.0);
                        for a in ACHIEVEMENTS {
                            let (cur, target, done) = get_achievement_status(store, a);
                            let col = if done { COL_ACCENT() } else { COL_MUTED() };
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
        }
    });
}

/// Character editor (#26): design an own animal, use it as main pet, share it by code.
fn editor_ui(ui: &mut egui::Ui, cfg: &Config, state: &mut CharacterTreeState, actions: &mut Vec<DialogAction>) {
    use crate::sprites::custom::{self, CustomChar};
    section_card(ui, |ui| {
        if state.draft_first && state.selected_char != "custom" && ui.button(bi("← Aktives Tier", "← Active pet")).clicked() {
            state.draft_first = false;
        }
        ui.label(RichText::new(if state.selected_char == "custom" {
            bi("🎨 Eigener Charakter · aktiv", "🎨 Custom character · active")
        } else {
            bi("🎨 Eigener Charakter · Entwurf", "🎨 Custom character · draft")
        }).strong().color(COL_TEXT()));
        let mut cc = custom::current();
        let before = cc.clone();
        let id = egui::Id::new("own_preview");
        let tex = ui.data_mut(|d| d.get_temp_mut_or_insert_with(id, || std::sync::Arc::new(std::sync::Mutex::new(PreviewTexture::new()))).clone());
        super::animal_editor::show(ui, &mut cc, &mut tex.lock().unwrap());
        if cc != before {
            custom::set_current(cc.clone());
            cfg.set_str("custom_char.code", &cc.to_code());
            cfg.save();
            if state.selected_char == "custom" {
                actions.push(DialogAction::CharacterSelected("custom".into()));
            }
        }
        ui.horizontal_wrapped(|ui| {
            if accent_button(ui, bi("🐾 Als Haustier nutzen", "🐾 Use as pet")).clicked() {
                state.selected_char = "custom".into();
                cfg.set_str("custom_char.code", &cc.to_code());
                cfg.set_str("pet.character", "custom");
                cfg.save();
                actions.push(DialogAction::CharacterSelected("custom".into()));
            }
            if ui.button(bi("📋 Code kopieren", "📋 Copy code")).clicked() {
                ui.ctx().copy_text(cc.to_code());
            }
        });
        ui.horizontal_wrapped(|ui| {
            let id = egui::Id::new("custom_import");
            let mut code: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
            let width = (ui.available_width() - 136.0).clamp(112.0, 260.0);
            ui.add(egui::TextEdit::singleline(&mut code).hint_text(bi("Code einfügen (DCAT2:…)", "Paste code (DCAT2:…)")).desired_width(width));
            if ui.button(bi("Importieren", "Import")).clicked() {
                if let Some(c) = CustomChar::from_code(&code) {
                    custom::set_current(c.clone());
                    cfg.set_str("custom_char.code", &c.to_code());
                    cfg.save();
                    code.clear();
                }
            }
            ui.data_mut(|d| d.insert_temp(id, code));
        });
    });
}
