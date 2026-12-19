use super::*;
use crate::pet_care::get_care_stats;

pub struct LifeUi {
    portrait: PreviewTexture,
}

impl LifeUi {
    pub fn new() -> Self {
        Self {
            portrait: PreviewTexture::new(),
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        cfg: &Config,
        store: &MemoryStore,
        tx: &Sender<DialogAction>,
    ) {
        let stats = get_care_stats(cfg);
        let character = cfg.get_str("pet.character", "cat_mochi");
        let name = cfg.get_str("pet.name", "Kylie");
        let worn = cfg
            .get_str("fun.worn", "")
            .split(',')
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let level = crate::fun::level_for(store.get_friendship_points()).0;
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading(bi("Kylies Welt", "Kylie’s world"));
            section_card(ui, |ui| {
                ui.vertical_centered(|ui| {
                    self.portrait
                        .show(ui, &ui.ctx().clone(), &character, &worn, 160.0);
                    ui.heading(name);
                    ui.label(
                        RichText::new(format!(
                            "{} {level}",
                            bi("Freundschaftsstufe", "Friendship level")
                        ))
                        .color(COL_ACCENT),
                    );
                });
                for (title, value, color) in [
                    (bi("Sättigung", "Fullness"), stats.hunger, COL_WARN),
                    (bi("Stimmung", "Mood"), stats.happiness, COL_OK),
                ] {
                    ui.label(format!("{title}   {value}%"));
                    ui.add(egui::ProgressBar::new(value as f32 / 100.0).fill(color));
                }
                ui.horizontal_wrapped(|ui| {
                    if accent_button(ui, bi("🐟 Füttern", "🐟 Feed")).clicked() {
                        let _ = tx.send(DialogAction::FeedPet);
                    }
                    if ui.button(bi("Streicheln", "Pet")).clicked() {
                        let _ = tx.send(DialogAction::PlayWithPet);
                    }
                    if ui.button(bi("Wollknäuel werfen", "Throw yarn")).clicked() {
                        let _ = tx.send(DialogAction::SpawnYarn);
                    }
                });
            });
        });
    }
}
