use eframe::egui::{self, RichText};

use crate::dialogs::{accent_button, bi, section_card, DialogAction, COL_ACCENT, COL_MUTED};

pub fn ui(ui: &mut egui::Ui, actions: &mut Vec<DialogAction>, close_now: &mut bool) {
    ui.heading(
        RichText::new(bi("😴 Schlummer-Timer", "😴 Snooze Timer"))
            .color(COL_ACCENT)
            .size(20.0),
    );
    ui.label(
        RichText::new(bi(
            "Pausiere Interaktionen und Nickerchen vorübergehend:",
            "Temporarily pause interactions and let your companion nap:",
        ))
        .color(COL_MUTED),
    );
    ui.add_space(12.0);

    section_card(ui, |ui| {
        for &(mins, de, en) in &[
            (15_u64, "15 Minuten ruhen", "Snooze for 15 minutes"),
            (30, "30 Minuten ruhen", "Snooze for 30 minutes"),
            (60, "1 Stunde ruhen", "Snooze for 1 hour"),
            (120, "2 Stunden ruhen", "Snooze for 2 hours"),
        ] {
            if ui
                .add_sized([ui.available_width(), 34.0], egui::Button::new(bi(de, en)))
                .clicked()
            {
                actions.push(DialogAction::SnoozeMinutes(mins));
                *close_now = true;
            }
            ui.add_space(6.0);
        }
        ui.add_space(4.0);
        if accent_button(
            ui,
            bi("Aufwecken / Schlummer beenden", "Wake up / End snooze"),
        )
        .clicked()
        {
            actions.push(DialogAction::SnoozeMinutes(0));
            *close_now = true;
        }
    });
}
