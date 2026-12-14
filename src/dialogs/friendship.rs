use eframe::egui::{self, ProgressBar, RichText};

use crate::config::Config;
use crate::dialogs::{bi, is_en, section_card, COL_ACCENT, COL_MUTED, COL_TEXT};
use crate::fun::{get_level_name, level_for, LEVEL_THRESHOLDS};
use crate::memory_store::MemoryStore;
use crate::pet_care::get_care_stats;

pub fn ui(ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore) {
    let pts = store.get_friendship_points();
    let (lvl, prog) = level_for(pts);
    let lvl_name = get_level_name(lvl);
    let pet_name = cfg.get_str("pet.name", "Kylie");
    let care = get_care_stats(cfg);

    let hdr = if is_en() {
        format!("💖 Friendship with {pet_name}")
    } else {
        format!("💖 Freundschaft mit {pet_name}")
    };
    ui.heading(RichText::new(hdr).color(COL_ACCENT).size(20.0));
    ui.add_space(8.0);

    egui::ScrollArea::vertical()
        .id_salt("friendship_scroll")
        .show(ui, |ui| {
            section_card(ui, |ui| {
                let next_pts = LEVEL_THRESHOLDS.get(lvl).copied();
                let lvl_line = match next_pts {
                    Some(nxt) => format!("Level {lvl} — {lvl_name} ({pts} / {nxt} FP)"),
                    None => format!(
                        "Level {lvl} — {lvl_name} ({pts} FP • {})",
                        bi("Max. Level 🌟", "Max Level 🌟")
                    ),
                };
                ui.label(
                    RichText::new(lvl_line)
                        .strong()
                        .color(COL_TEXT)
                        .size(15.0),
                );
                ui.add_space(6.0);
                ui.add(
                    ProgressBar::new(prog as f32)
                        .fill(COL_ACCENT)
                        .show_percentage(),
                );
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!(
                        "🍲 {}: {}%",
                        bi("Sättigung", "Fullness"),
                        care.hunger
                    ));
                    ui.add_space(16.0);
                    ui.label(format!(
                        "🧶 {}: {}%",
                        bi("Lebensfreude", "Happiness"),
                        care.happiness
                    ));
                });
            });

            let facts = store.facts();
            section_card(ui, |ui| {
                let mem_hdr = if is_en() {
                    format!("🧠 What {pet_name} remembers about you ({})", facts.len())
                } else {
                    format!("🧠 Was {pet_name} über dich weiß ({})", facts.len())
                };
                ui.label(RichText::new(mem_hdr).strong().color(COL_TEXT));
                ui.add_space(6.0);
                if facts.is_empty() {
                    ui.label(
                        RichText::new(bi(
                            "Noch keine gespeicherten Fakten. Plaudere einfach mit deinem Begleiter!",
                            "No saved memories yet. Just chat with your companion!",
                        ))
                        .color(COL_MUTED),
                    );
                } else {
                    for f in facts {
                        ui.label(format!("• {}", f.text));
                        ui.add_space(2.0);
                    }
                }
            });
        });
}
