//! The animal editor widget: body, colours, pattern and what it wears. Used for new pets, for
//! adopted own animals and for the custom main character. Kylie is never offered here.

use super::*;
use crate::accessories::{is_accessory_allowed, ACCESSORY_NAMES};
use crate::sprites::custom::{self, CustomChar, BASES, MAX_WORN, PATTERNS};

fn color(ui: &mut egui::Ui, label: &str, hex: &mut String) {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0x888888);
    let mut rgb = [(v >> 16) as u8, (v >> 8) as u8, v as u8];
    // The label belongs to its colour: both wrap together.
    ui.horizontal(|ui| {
        let name = ui.label(label);
        if ui.color_edit_button_srgb(&mut rgb).labelled_by(name.id).changed() {
            *hex = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
        }
    });
}

/// Colours that go well together, for the "surprise me" button.
const FURS: [(&str, &str, &str); 8] = [
    ("#F2D7B6", "#C98F5A", "#5A4636"), ("#D9D6E8", "#8E86B5", "#4A4560"), ("#F7B9C4", "#E0798F", "#6B3A46"), ("#A9D8C6", "#5FAE94", "#2F5A4D"),
    ("#B7CDEB", "#6F97CC", "#33486B"), ("#F6D66B", "#DE9B2D", "#6B4A1C"), ("#6E5A52", "#3F312C", "#241A17"), ("#FBF6EE", "#D8B08C", "#6A5344"),
];

/// Returns true when the look changed.
pub fn show(ui: &mut egui::Ui, look: &mut CustomChar, preview: &mut PreviewTexture) -> bool {
    let before = look.clone();
    let ctx = ui.ctx().clone();
    ui.horizontal_wrapped(|ui| {
        for (base, de, en) in BASES {
            if ui.selectable_label(look.base == base, bi(de, en)).clicked() && look.base != base {
                *look = CustomChar { pattern: look.pattern.clone(), ..CustomChar::preset(base) };
            }
        }
    });
    let from_mods: Vec<_> = crate::mods::all().mods.iter().flat_map(|m| &m.animals).collect();
    if !from_mods.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(bi("🧩 Aus Mods", "🧩 From mods"));
            for (name, theirs) in from_mods {
                if ui.selectable_label(look == theirs, name.get(is_en())).clicked() {
                    *look = theirs.clone();
                }
            }
        });
    }
    preview.show(ui, &ctx, &look.id(), &[], 132.0);
    let labels = look.labels();
    egui::Grid::new("own_colors").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
        for (i, ((de, en), hex)) in labels.iter().zip(&mut look.colors).enumerate() {
            color(ui, bi(de, en), hex);
            if i % 2 == 1 {
                ui.end_row();
            }
        }
    });
    if ui.button(bi("🎲 Überrasch mich", "🎲 Surprise me")).clicked() {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        let (fur, mark, line) = FURS[rng.gen_range(0..FURS.len())];
        (look.colors[0], look.colors[1], look.pattern_color) = (line.into(), fur.into(), mark.into());
        look.pattern = PATTERNS[rng.gen_range(0..PATTERNS.len())].0.into();
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(bi("Muster", "Pattern"));
        for (id, de, en) in PATTERNS {
            if ui.selectable_label(look.pattern == id, bi(de, en)).clicked() {
                look.pattern = id.into();
            }
        }
    });
    if look.pattern != "none" {
        color(ui, bi("Farbe des Musters", "Pattern colour"), &mut look.pattern_color);
    }
    let head = format!("{} ({}/{MAX_WORN})", bi("🎀 Accessoires", "🎀 Accessories"), look.worn.len());
    egui::CollapsingHeader::new(head).id_salt("own_worn").show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            let id = look.id();
            for acc in ACCESSORY_NAMES.iter().copied().filter(|a| is_accessory_allowed(custom::body_id(&id), a)) {
                // "Gold sparkle" is an effect of the friendship level, not a piece to wear.
                if acc == "gold_sparkle" {
                    continue;
                }
                let on = look.worn.iter().any(|w| w == acc);
                if ui.selectable_label(on, character_tree::accessory_label(acc)).clicked() {
                    // One piece per place: the new hat replaces the old one.
                    let group = character_tree::slot_group_for(acc);
                    look.worn.retain(|w| w != acc && group.is_none_or(|g| !g.contains(&w.as_str())));
                    if !on && look.worn.len() < MAX_WORN {
                        look.worn.push(acc.into());
                    }
                }
            }
        });
    });
    *look != before
}
