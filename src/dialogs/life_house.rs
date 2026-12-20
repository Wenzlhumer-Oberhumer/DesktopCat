//! "Zuhause" tab of the "Leben" page: wallpaper, floor, lamp and furniture of each pet's house,
//! plus the big Drinnen/Draußen toggle. Placing furniture never spends anything (no Consent needed).

use super::*;
use crate::windows::house::{self, House, Placed, FLOORS, WALLPAPERS};

fn c32((r, g, b): (u8, u8, u8)) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// First token of the label, i.e. the emoji.
fn icon(kind: &str) -> String {
    house::label(kind).split_whitespace().next().unwrap_or("📦").to_string()
}

impl LifeUi {
    pub(super) fn tab_house(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore) {
        let inside = house::indoors(cfg);
        section_card(ui, |ui| {
            ui.horizontal(|ui| {
                let (text, hint) = if inside {
                    (bi("🌤  Nach draußen gehen", "🌤  Go outside"), bi("Gerade gemütlich drinnen.", "Cozy inside right now."))
                } else {
                    (bi("🏠  Reingehen", "🏠  Go inside"), bi("Gerade draußen unterwegs.", "Out and about right now."))
                };
                let btn = egui::Button::new(RichText::new(text).strong().size(17.0).color(Color32::from_rgb(24, 24, 30)))
                    .fill(COL_ACCENT())
                    .corner_radius(CornerRadius::same(14))
                    .min_size(Vec2::new(220.0, 42.0));
                if ui.add(btn).clicked() {
                    let reply = house::go(cfg, !inside);
                    self.say(reply, true);
                }
                ui.label(RichText::new(hint).color(COL_MUTED()));
            });
        });

        self.pet_chips(ui);
        let Some(p) = self.selected() else { return };
        let h = house::resolve(p.id, &p.house, &cfg.get_str("room.items", ""));
        if p.id != 1 {
            let kylie = self.pet_name(1);
            let line = if is_en() { format!("🏡 Only {kylie}’s home shows on the desktop – but {} loves a cozy den too!", p.name) } else { format!("🏡 Auf dem Desktop erscheint {kylie}s Zuhause – aber auch {} mag es kuschelig!", p.name) };
            ui.label(RichText::new(line).color(COL_MUTED()));
            ui.add_space(4.0);
        }

        section_card(ui, |ui| self.house_preview(ui, cfg, p.id, &h));

        let mut change: Option<Box<dyn FnOnce(&mut House)>> = None;
        section_card(ui, |ui| {
            ui.label(RichText::new(bi("🎨 Tapete", "🎨 Wallpaper")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            ui.horizontal_wrapped(|ui| {
                for (id, de, en) in WALLPAPERS {
                    if tab_pill(ui, h.wallpaper == id, bi(de, en)) && h.wallpaper != id {
                        change = Some(Box::new(move |h: &mut House| h.wallpaper = id.to_string()));
                    }
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new(bi("🪵 Boden", "🪵 Floor")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            ui.horizontal_wrapped(|ui| {
                for (id, de, en) in FLOORS {
                    if tab_pill(ui, h.floor == id, bi(de, en)) && h.floor != id {
                        change = Some(Box::new(move |h: &mut House| h.floor = id.to_string()));
                    }
                }
            });
            ui.add_space(6.0);
            let mut lamp = h.lamp;
            if ui.checkbox(&mut lamp, bi("💡 Lampe an – warmes Licht, abends besonders gemütlich", "💡 Lamp on – warm light, extra cozy in the evening")).changed() {
                change = Some(Box::new(move |h: &mut House| h.lamp = lamp));
            }
        });

        section_card(ui, |ui| {
            ui.label(RichText::new(bi("🛋 Möbel", "🛋 Furniture")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            let owned = house::owned(cfg, store, p.id);
            if owned.is_empty() {
                ui.label(RichText::new(bi("Noch keine Möbel – im Laden gibt es Kuschelbett, Pflanze & Co. 🪴", "No furniture yet – the shop has cozy beds, plants & more. 🪴")).color(COL_MUTED()));
                if accent_button(ui, bi("🛒 Zum Laden", "🛒 To the shop")).clicked() {
                    self.tab = SHOP_TAB;
                }
                return;
            }
            ui.label(RichText::new(bi("Aufgestellte Möbel kannst du auf dem Desktop frei verschieben.", "Placed furniture can be dragged freely on the desktop.")).color(COL_MUTED()).size(12.5));
            egui::Grid::new(("house_furniture", p.id)).num_columns(4).striped(true).spacing([12.0, 6.0]).show(ui, |ui| {
                for (kind, n) in &owned {
                    let placed = h.placed(kind);
                    ui.label(house::label(kind));
                    ui.label(RichText::new(format!("{placed}/{n} {}", bi("aufgestellt", "placed"))).color(COL_MUTED()));
                    if ui.add_enabled(placed < *n, egui::Button::new(bi("➕ Aufstellen", "➕ Place"))).clicked() {
                        crate::story::fire(store, cfg, "furniture_placed");
                        let k = kind.clone();
                        change = Some(Box::new(move |h: &mut House| h.furniture.push(Placed { kind: k, pos: None })));
                    }
                    if ui.add_enabled(placed > 0, egui::Button::new(bi("➖ Wegräumen", "➖ Put away"))).clicked() {
                        let k = kind.clone();
                        change = Some(Box::new(move |h: &mut House| {
                            if let Some(i) = h.furniture.iter().rposition(|f| f.kind == k) {
                                h.furniture.remove(i);
                            }
                        }));
                    }
                    ui.end_row();
                }
            });
            // Same as clicking the piece on the desktop, for keyboard users.
            if p.id == 1 {
                ui.horizontal_wrapped(|ui| {
                    for (kind, _) in &owned {
                        let text = match kind.as_str() {
                            "porto" if house::porto_barks(cfg, store) => bi("🐕 Porto: Bellen aus", "🐕 Porto: bark off"),
                            "porto" => bi("🐕 Porto: Bellen an", "🐕 Porto: bark on"),
                            "presse" => bi("📰 Heute drucken", "📰 Print today"),
                            _ => continue,
                        };
                        if kind == "presse" {
                            // The player picks the motif; the desktop click prints the same one.
                            let st = crate::story::Story::new(store, crate::story::profile(cfg));
                            let motifs = house::press_motifs(cfg, store);
                            let cur = st.get("presse:motif").filter(|m| motifs.contains(m));
                            let show = |m: &str| crate::sprites::CHARACTERS.get(m.strip_prefix('T').and_then(|n| n.parse::<usize>().ok()).unwrap_or(0).wrapping_sub(1)).map_or_else(|| m.to_string(), |c| c.name.to_string());
                            let mut pick = cur.clone();
                            egui::ComboBox::from_id_salt("press_motif")
                                .selected_text(cur.as_deref().map_or_else(|| bi("Motiv: Tageswahl", "Motif: day’s pick").to_string(), |m| format!("{} {}", bi("Motiv:", "Motif:"), show(m))))
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut pick, None, bi("Tageswahl", "Day’s pick"));
                                    for m in &motifs {
                                        ui.selectable_value(&mut pick, Some(m.clone()), show(m));
                                    }
                                });
                            if pick != cur {
                                match &pick {
                                    Some(m) => st.set("presse:motif", m),
                                    None => st.del("presse:motif"),
                                }
                            }
                        }
                        if ui.button(text).clicked() {
                            if let Some(line) = house::use_piece(cfg, store, kind) {
                                self.say(line, true);
                                // Redraw Porto's switch on the desktop.
                                cfg.set_i64("game.house_rev", cfg.get_i64("game.house_rev", 0) + 1);
                            }
                        }
                    }
                });
            }
        });

        if let Some(f) = change {
            house::update(cfg, store, p.id, f);
            self.dirty = true;
        }
    }

    /// Little egui painting of the room: wallpaper, floor, window, lamp glow and furniture icons.
    fn house_preview(&self, ui: &mut egui::Ui, cfg: &Config, pet_id: i64, h: &House) {
        let w = ui.available_width().max(200.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 150.0), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        let (wall, pat) = house::wall_rgb(&h.wallpaper);
        let (fl, line) = house::floor_rgb(&h.floor);
        let floor_y = rect.bottom() - 36.0;
        painter.rect_filled(rect, CornerRadius { nw: 14, ne: 14, sw: 6, se: 6 }, c32(wall));
        let pat = c32(pat).gamma_multiply(0.6);
        let step = |a: f32, b: f32, s: f32| (0..).map(move |i| a + i as f32 * s).take_while(move |v| *v < b);
        match h.wallpaper.as_str() {
            "dots" => {
                for (row, y) in step(rect.top() + 14.0, floor_y - 12.0, 18.0).enumerate() {
                    for x in step(rect.left() + (row % 2) as f32 * 9.0, rect.right(), 18.0) {
                        painter.circle_filled(egui::pos2(x, y), 2.5, pat);
                    }
                }
            }
            "gingham" => {
                for x in step(rect.left(), rect.right(), 16.0) {
                    painter.rect_filled(egui::Rect::from_min_max(egui::pos2(x, rect.top() + 6.0), egui::pos2(x + 8.0, floor_y)), 0.0, pat.gamma_multiply(0.4));
                }
                for y in step(rect.top() + 6.0, floor_y, 16.0) {
                    painter.rect_filled(egui::Rect::from_min_max(egui::pos2(rect.left(), y), egui::pos2(rect.right(), y + 8.0)), 0.0, pat.gamma_multiply(0.4));
                }
            }
            "diamonds" => {
                for (row, y) in step(rect.top() + 16.0, floor_y - 8.0, 22.0).enumerate() {
                    for x in step(rect.left() + (row % 2) as f32 * 12.0, rect.right(), 24.0) {
                        let pts = vec![egui::pos2(x, y - 6.0), egui::pos2(x + 4.5, y), egui::pos2(x, y + 6.0), egui::pos2(x - 4.5, y)];
                        painter.add(egui::Shape::convex_polygon(pts, pat, Stroke::NONE));
                    }
                }
            }
            "stars" => {
                for (row, y) in step(rect.top() + 16.0, floor_y - 8.0, 24.0).enumerate() {
                    for x in step(rect.left() + (row % 2) as f32 * 14.0, rect.right(), 28.0) {
                        painter.text(egui::pos2(x, y), egui::Align2::CENTER_CENTER, "✦", egui::FontId::proportional(9.0), pat);
                    }
                }
            }
            "plain" => {}
            _ => {
                for x in step(rect.left() + 4.0, rect.right(), 18.0) {
                    painter.rect_filled(egui::Rect::from_min_max(egui::pos2(x, rect.top() + 6.0), egui::pos2(x + 7.0, floor_y)), 0.0, pat);
                }
            }
        }
        painter.rect_filled(egui::Rect::from_min_max(egui::pos2(rect.left(), floor_y), rect.max), CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 }, c32(fl));
        for y in step(floor_y + 9.0, rect.bottom(), 9.0) {
            painter.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], Stroke::new(1.0, c32(line).gamma_multiply(0.6)));
        }
        painter.rect_filled(egui::Rect::from_min_max(egui::pos2(rect.left(), floor_y - 6.0), egui::pos2(rect.right(), floor_y)), 0.0, Color32::from_rgb(252, 244, 232));
        // Window to the outside.
        let win = egui::Rect::from_min_size(egui::pos2(rect.left() + w * 0.70, rect.top() + 18.0), Vec2::new(70.0, 50.0));
        painter.rect_filled(win, 5.0, Color32::from_rgb(176, 124, 84));
        painter.rect_filled(win.shrink(5.0), 3.0, Color32::from_rgb(170, 205, 235));
        // Lamp with a gently fading glow.
        let lx = rect.left() + w * 0.28;
        let glow = smooth(ui.ctx(), cfg, ("house_lamp", pet_id), if h.lamp { 1.0 } else { 0.0 }, 0.4);
        painter.line_segment([egui::pos2(lx, rect.top()), egui::pos2(lx, rect.top() + 22.0)], Stroke::new(1.5, Color32::from_rgb(90, 80, 80)));
        if glow > 0.01 {
            painter.circle_filled(egui::pos2(lx, rect.top() + 34.0), 46.0, Color32::from_rgba_unmultiplied(255, 214, 140, (60.0 * glow) as u8));
        }
        let shade = vec![egui::pos2(lx - 7.0, rect.top() + 22.0), egui::pos2(lx + 7.0, rect.top() + 22.0), egui::pos2(lx + 15.0, rect.top() + 32.0), egui::pos2(lx - 15.0, rect.top() + 32.0)];
        painter.add(egui::Shape::convex_polygon(shade, Color32::from_rgb(240, 180, 120), Stroke::NONE));
        // Furniture on the floor, mapped from desktop positions onto the preview.
        let work = crate::gfx::layered_window::primary_monitor().work;
        for (i, f) in h.furniture.iter().enumerate() {
            let frac = f.pos.map_or(0.12 + i as f32 * 0.1, |(x, _)| (x - work.0) as f32 / work.2.max(1) as f32).clamp(0.03, 0.97);
            painter.text(egui::pos2(rect.left() + frac * w, floor_y - 2.0), egui::Align2::CENTER_BOTTOM, icon(&f.kind), egui::FontId::proportional(26.0), COL_TEXT());
        }
    }
}
