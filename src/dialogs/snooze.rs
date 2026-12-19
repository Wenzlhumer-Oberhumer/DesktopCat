use eframe::egui::{self, RichText};

use crate::dialogs::{accent_button, bi, section_card, DialogAction, COL_ACCENT, COL_MUTED};

pub fn ui(ui: &mut egui::Ui, actions: &mut Vec<DialogAction>, close_now: &mut bool) {
    ui.heading(
        RichText::new(bi("😴 Schlummer-Timer", "😴 Snooze Timer"))
            .color(COL_ACCENT())
            .size(20.0),
    );
    ui.label(
        RichText::new(bi(
            "Pausiere Interaktionen und Nickerchen vorübergehend:",
            "Temporarily pause interactions and let your companion nap:",
        ))
        .color(COL_MUTED()),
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
    ui.add_space(12.0);
    section_card(ui, |ui| {
        ui.label(RichText::new(bi("🙈 Alles ausblenden", "🙈 Hide everything")).strong().size(15.0));
        ui.label(RichText::new(bi(
            "Katze, Schnee und Saison-Welt verschwinden für eine Weile – das Leben deiner Tiere läuft im Hintergrund weiter. Über das Tray-Symbol jederzeit wieder einblenden.",
            "Pet, snow and season world disappear for a while – your pets’ lives keep running in the background. Show them again any time from the tray icon.",
        )).color(COL_MUTED()));
        ui.horizontal_wrapped(|ui| {
            for (mins, de, en) in [(15_u64, "15 Min.", "15 min"), (30, "30 Min.", "30 min"), (60, "1 Std.", "1 h"), (120, "2 Std.", "2 h"), (240, "4 Std.", "4 h")] {
                if ui.button(bi(de, en)).clicked() {
                    actions.push(DialogAction::HideFor(mins));
                    *close_now = true;
                }
            }
            if accent_button(ui, bi("Wieder einblenden", "Show again")).clicked() {
                actions.push(DialogAction::HideFor(0));
                *close_now = true;
            }
        });
    });
}
