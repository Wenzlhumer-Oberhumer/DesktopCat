/// Keep transient designs in this window only, independently per profile, pet and room.
/// History is bounded and coalesces a continuous pointer drag into a single step.
#[derive(Clone)]
struct RoomEditor {
    base: House,
    draft: House,
    undo: Vec<House>,
    redo: Vec<House>,
    selected: usize,
    dragging: bool,
    moving_piece: bool,
}

impl RoomEditor {
    fn new(h: &House) -> Self {
        Self {
            base: h.clone(), draft: h.clone(), undo: Vec::new(), redo: Vec::new(),
            selected: 0, dragging: false, moving_piece: false,
        }
    }

    fn record(&mut self, before: House, down: bool) {
        if before != self.draft {
            if !self.dragging {
                if self.undo.len() == 24 { self.undo.remove(0); }
                self.undo.push(before);
            }
            self.redo.clear();
            self.dragging = down;
        }
        self.dragging &= down;
    }

    fn step(&mut self, redo: bool) {
        let (source, dest) = if redo { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        if let Some(h) = source.pop() {
            dest.push(std::mem::replace(&mut self.draft, h));
        }
        self.dragging = false;
    }

    fn controls(&mut self, ui: &mut egui::Ui, image: Option<egui::Response>) {
        let items: Vec<_> = self.draft.furniture.iter().enumerate()
            .filter_map(|(i, f)| (f.room == self.draft.room).then_some(i)).collect();
        if items.is_empty() {
            ui.label(bi("Stelle zuerst ein Möbelstück auf, um es hier zu bewegen.", "Place a piece of furniture first to move it here."));
        } else {
            let name = |i: usize| format!("{} · {}", i + 1, house::label(&self.draft.furniture[items[i]].kind));
            egui::ComboBox::from_id_salt("edit_piece").selected_text(name(self.selected)).show_ui(ui, |ui| {
                for i in 0..items.len() { ui.selectable_value(&mut self.selected, i, name(i)); }
            });
            if let Some(r) = image {
                let unit = r.rect.width() / house::PIC_W;
                let bounds = |slot: usize| {
                    let (x, y, w, h) = house::preview_bounds(&self.draft.furniture[items[slot]], slot);
                    egui::Rect::from_min_size(r.rect.min + Vec2::new(x, y) * unit, Vec2::new(w, h) * unit)
                };
                if !r.dragged() { self.moving_piece = false; }
                if r.clicked() || r.drag_started() {
                    if let Some(pos) = ui.input(|i| i.pointer.press_origin()).or_else(|| r.interact_pointer_pos()) {
                        if let Some(slot) = (0..items.len()).rev().find(|&slot| bounds(slot).contains(pos)) {
                            self.selected = slot;
                            self.moving_piece = r.drag_started();
                        }
                    }
                }
                let rect = bounds(self.selected);
                ui.painter().rect_stroke(rect, 5., egui::Stroke::new(2., COL_ACCENT()), egui::StrokeKind::Inside);
                if self.moving_piece && r.dragged() {
                    let delta = r.drag_delta();
                    let f = &mut self.draft.furniture[items[self.selected]];
                    let [x, y] = house::layout_point(f, self.selected);
                    house::move_piece(f, [x + delta.x / (r.rect.width() - rect.width()).max(1.),
                        y + delta.y / (r.rect.height() - rect.height()).max(1.)]);
                }
            }
            let f = &mut self.draft.furniture[items[self.selected]];
            let [x, y] = house::layout_point(f, self.selected);
            let (mut left, mut up) = (x * 100., (1. - y) * 100.);
            let mut changed = false;
            ui.horizontal_wrapped(|ui| {
                changed |= ui.add(egui::Slider::new(&mut left, 0.0..=100.0).fixed_decimals(1).suffix("%").text(bi("Von links", "From left"))).changed();
                changed |= ui.add(egui::Slider::new(&mut up, 0.0..=100.0).fixed_decimals(1).suffix("%").text(bi("Vom Boden", "From floor"))).changed();
            });
            ui.horizontal_wrapped(|ui| {
                changed |= ui.add(egui::Slider::new(&mut f.transform.degrees, -180..=180).suffix("°").text(bi("Drehung", "Rotation"))).changed();
                changed |= ui.add(egui::Slider::new(&mut f.transform.percent, 50..=180).suffix("%").text(bi("Größe", "Size"))).changed();
                if ui.button(bi("Grundposition", "Reset piece")).clicked() {
                    f.pos = None;
                    f.transform = Default::default();
                    changed = false;
                }
            });
            if changed { house::move_piece(f, [left / 100., 1. - up / 100.]); }
        }
        let balcony = self.draft.room == house::BALCONY;
        let s = self.draft.style_mut();
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut s.lamp, bi("Licht an", "Lights on"));
            ui.add(egui::Slider::new(&mut s.light, 0..=100).suffix("%").text(bi("Raumlicht", "Ambient light")));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(bi("Ausbau", "Fittings"));
            ui.selectable_value(&mut s.nook, 0, bi("Freier Platz", "Open space"));
            if !balcony { ui.selectable_value(&mut s.nook, 1, bi("Kamin", "Fireplace")); }
            ui.selectable_value(&mut s.nook, 2, bi("Gästebank", "Guest bench"));
        });
    }
}

#[test]
fn room_editor_groups_drags_and_allows_undo_after_apply() {
    let original = House::from_json(&serde_json::json!({"furniture":[{"kind":"lamp"}]}));
    let mut edit = RoomEditor::new(&original);
    for angle in [5, 15, 30, 45] {
        let before = edit.draft.clone();
        edit.draft.furniture[0].transform.degrees = angle;
        edit.record(before, angle != 45);
    }
    assert_eq!(edit.undo.len(), 1);
    edit.base = edit.draft.clone();
    edit.step(false);
    assert_eq!(edit.draft, original);
    edit.step(true);
    assert_eq!(edit.draft, edit.base);
    edit.step(false);
    edit.draft.style_mut().light = 22;
    edit.record(original, false);
    assert!(edit.redo.is_empty());
}

impl LifeUi {
    fn room_editor(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, p: &Pet, view: &house::RoomView) -> bool {
        let id = ui.make_persistent_id(("room_design", crate::story::profile(cfg), p.id, view.room.room));
        let Some(mut edit) = ui.data(|d| d.get_temp::<RoomEditor>(id)) else {
            self.house_preview(ui, cfg, p, view, false);
            ui.horizontal_wrapped(|ui| {
                if ui.button(bi("Zimmer gestalten", "Edit room")).clicked() {
                    ui.data_mut(|d| d.insert_temp(id, RoomEditor::new(&view.room)));
                }
                if let Some((_, name, _)) = &view.guest {
                    ui.label(format!("{} · {name}", bi("Zu Besuch", "Visiting")));
                    if ui.button(bi("Gemeinsam spielen", "Play together")).clicked() { self.tab = 5; }
                } else if p.id == 1 && view.room.style().nook == 2 {
                    let now = chrono::Local::now().timestamp() as f64;
                    if !game::goals::is_away(p, now) {
                        for g in &self.snap.pets {
                            if g.id != 1 && g.active && !game::goals::is_away(g, now)
                                && ui.button(format!("{} · {}", bi("Einladen", "Invite"), g.name)).clicked() {
                                self.goals.ask_visit(g.id);
                                self.tab = 5;
                            }
                        }
                    }
                }
            });
            return false;
        };
        if edit.base != view.room {
            ui.label(bi("Das Zimmer wurde inzwischen geändert. Bitte öffne die Vorschau neu.", "This room changed while editing. Please open a new preview."));
            ui.data_mut(|d| d.remove::<RoomEditor>(id));
            return true;
        }
        let mut preview = view.clone();
        preview.room = edit.draft.clone();
        ui.label(bi("Vorschau · Möbel im Bild ziehen oder unten einstellen.", "Preview · Drag furniture in the picture or use the controls below."));
        let image = self.house_preview(ui, cfg, p, &preview, true);
        edit.controls(ui, image);
        edit.record(preview.room, ui.input(|i| i.pointer.primary_down()));
        let mut close = false;
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!edit.undo.is_empty(), egui::Button::new(bi("Rückgängig", "Undo"))).clicked() { edit.step(false); }
            if ui.add_enabled(!edit.redo.is_empty(), egui::Button::new(bi("Wiederholen", "Redo"))).clicked() { edit.step(true); }
            if ui.add_enabled(edit.draft != edit.base, egui::Button::new(bi("Übernehmen", "Apply"))).clicked() {
                if house::apply_design(cfg, store, p.id, &edit.base, &edit.draft) {
                    edit.base = edit.draft.clone();
                    self.dirty = true;
                    self.say(bi("Zimmer gespeichert.", "Room saved."), true);
                } else {
                    self.say(bi("Zimmer nicht gespeichert. Bitte erneut versuchen.", "Room not saved. Please try again."), false);
                }
            }
            let label = if edit.draft == edit.base { bi("Fertig", "Done") } else { bi("Entwurf verwerfen", "Discard changes") };
            close = ui.button(label).clicked();
        });
        ui.data_mut(|d| if close { d.remove::<RoomEditor>(id); } else { d.insert_temp(id, edit); });
        true
    }
}
