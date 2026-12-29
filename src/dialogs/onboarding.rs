//! One invitation. Optional setup remains in Settings.
use super::*;

pub struct OnboardingState {
    lang: String,
    game_mode: String,
    pub benchmark: bool,
    tapped: bool,
}

impl OnboardingState {
    pub fn from_cfg(cfg: &Config) -> Self {
        Self {
            lang: cfg.get_str("language", "de"),
            game_mode: crate::game::goals::mode(cfg),
            benchmark: false,
            tapped: false,
        }
    }
}

impl PreviewTexture {
    /// The same shell, spots and progress cracks as the desktop sprite.
    pub(super) fn egg(&mut self, ui: &mut egui::Ui, species: &str, pct: f32, size: f32) -> bool {
        let moving = !crate::theme::reduced_motion();
        let key = format!("egg-{species}-{pct:.3}-{moving}");
        if self.last_char != key || moving && self.last_update.elapsed() >= Duration::from_millis(40) {
            self.last_update = Instant::now();
            self.last_char = key;
            let mut pm = tiny_skia::Pixmap::new(240, 240).unwrap();
            let mut canvas = crate::gfx::Canvas::new(&mut pm);
            canvas.scale(1.5, 1.5);
            let t = if moving { self.started.elapsed().as_secs_f32() } else { 0.0 };
            crate::sprites::effects::draw_egg(&mut canvas, t, species, pct);
            let img = pixmap_to_color_image(&pm);
            if let Some(tex) = &mut self.tex {
                tex.set(img, egui::TextureOptions::LINEAR);
            } else {
                self.tex = Some(ui.ctx().load_texture("nest", img, egui::TextureOptions::LINEAR));
            }
        }
        let size = size.min(ui.available_width().max(1.0));
        let (r, response) = ui.allocate_exact_size(Vec2::new(size, size * 0.83), egui::Sense::click());
        let c = r.center();
        let p = ui.painter();
        let ink = Color32::from_rgb(47, 69, 89);
        p.circle_filled(c, size * 0.39, ink);
        for (x,y) in [(-0.25,-0.17), (0.18,-0.24), (0.28,-0.08), (-0.16,-0.29)] {
            let at = c + Vec2::new(x,y) * size;
            for v in [Vec2::X, Vec2::Y] {
                p.line_segment([at - v * 3.0, at + v * 3.0], Stroke::new(1.5, Color32::from_rgb(255,224,142)));
            }
        }
        let pillow = egui::Rect::from_center_size(c + Vec2::new(0.0,size*0.23), Vec2::new(size*0.85,size*0.22));
        p.rect_filled(pillow, 20.0, Color32::from_rgb(131, 182, 170));
        p.rect_filled(pillow.translate(Vec2::new(0.0,-size*0.04)), 20.0, Color32::from_rgb(189, 225, 203));
        if let Some(tex) = &self.tex {
            p.image(tex.id(), egui::Rect::from_center_size(c - Vec2::new(0.0, size*0.19), Vec2::splat(size)),
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0,1.0)), Color32::WHITE);
        }
        if moving { ui.ctx().request_repaint_after(Duration::from_millis(40)); }
        if response.clicked() {
            self.started = Instant::now();
            return true;
        }
        false
    }
}

pub(super) fn ui(ui: &mut egui::Ui, cfg: &Config, st: &mut OnboardingState,
    preview: &mut PreviewTexture, actions: &mut Vec<DialogAction>, close: &mut bool) -> bool {
    let mut begin = false;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Desktop Cat");
            for (id, label) in [("de", "Deutsch"), ("en", "English")] {
                if tab_pill(ui, st.lang == id, label) {
                    st.lang = id.into();
                    crate::i18n::set_language(id);
                }
            }
        });
        ui.add_space(6.0);
        section_card(ui, |ui| {
            ui.vertical_centered(|ui| {
                let size = if ui.available_width() < 370.0 { 125.0 } else { 204.0 };
                st.tapped |= preview.egg(ui, "cat_mochi", 0.0, size);
                let text = if st.tapped {
                    bi("Klopf, klopf! Es antwortet dir.", "Knock, knock! It’s answering you.")
                } else {
                    bi("Hörst du das auch? Unter dem Kissen klopft jemand.", "Can you hear that? Someone’s knocking under the pillow.")
                };
                ui.label(RichText::new(text).size(19.0).strong());
                ui.label(bi("Tippe auf das Ei.", "Tap the egg."));
            });
        });
        ui.horizontal_wrapped(|ui| {
            for (id, de, en, _, _) in crate::game::goals::MODES {
                if tab_pill(ui, st.game_mode == id, bi(de,en)) { st.game_mode = id.into(); }
            }
        });
        let story = st.game_mode == "story";
        if let Some((_, _, _, de, en)) = crate::game::goals::MODES.iter().find(|m| m.0 == st.game_mode) {
            ui.label(if story { bi("Kylie wartet auf dich. Niemand hat Eile.", "Kylie is waiting for you. Take your time.") } else { bi(de,en) });
        }
        ui.horizontal_wrapped(|ui| {
            let label = if story { bi("Hilf dem Ei beim Wackeln", "Help the egg wobble") } else { bi("Los geht’s", "Let’s go") };
            if accent_button(ui, label).clicked() {
                begin = story;
                *close = !story;
            }
            if story && ui.button(bi("Später", "Later")).clicked() { *close = true; }
        });
    });
    if begin || *close {
        cfg.set_str("language", &st.lang);
        cfg.set_bool("first_run_done", true);
        cfg.save();
        if crate::game::goals::mode(cfg) != st.game_mode {
            actions.push(DialogAction::SwitchMode(st.game_mode.clone()));
        }
        actions.push(DialogAction::OnboardingFinished { benchmark: st.benchmark });
    }
    begin
}
