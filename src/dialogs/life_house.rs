//! "Zuhause" tab of the "Leben" page: wallpaper, floor, lamp and furniture of each pet's house,
//! plus the big Drinnen/Draußen toggle. Placing furniture never spends anything (no Consent needed).

use super::*;
use crate::windows::house::{self, House, FLOORS, WALLPAPERS};
use crate::windows::furniture;

fn c32((r, g, b): (u8, u8, u8)) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Share the desktop artwork with the keyboard-accessible room preview.
pub(super) fn preview_piece(ui: &egui::Ui, kind: &str, on: bool, letter: bool) -> egui::TextureHandle {
    let id = egui::Id::new(("piece", kind, on, letter));
    if let Some(texture) = ui.ctx().data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return texture;
    }
    let pm = furniture::render(kind, on, letter);
    let image = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data());
    let texture = ui.ctx().load_texture(kind, image, egui::TextureOptions::LINEAR);
    ui.ctx().data_mut(|d| d.insert_temp(id, texture.clone()));
    texture
}

impl LifeUi {
    pub(super) fn tab_house(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore) {
        let inside = house::indoors(cfg);
        section_card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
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
        let Some(view) = house::view(cfg, store, p.id) else {
            ui.label(bi("Das Zimmer konnte nicht geladen werden.", "The room could not be loaded."));
            return;
        };
        let (h, owned) = (&view.room, &view.owned);
        if p.id != 1 {
            let kylie = self.pet_name(1);
            let line = if is_en() { format!("🏡 Only {kylie}’s home shows on the desktop – but {} loves a cozy den too!", p.name) } else { format!("🏡 Auf dem Desktop erscheint {kylie}s Zuhause – aber auch {} mag es kuschelig!", p.name) };
            ui.label(RichText::new(line).color(COL_MUTED()));
            ui.add_space(4.0);
        }

        section_card(ui, |ui| self.house_preview(ui, cfg, p.id, &view));
        self.album_card(ui, cfg, store, &p, &view);

        let mut change: Option<Box<dyn FnOnce(&mut House)>> = None;
        let mut placement = None;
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
            if owned.is_empty() {
                ui.label(RichText::new(bi("Noch keine Möbel – im Laden gibt es Kuschelbett, Pflanze & Co. 🪴", "No furniture yet – the shop has cozy beds, plants & more. 🪴")).color(COL_MUTED()));
                if accent_button(ui, bi("🛒 Zum Laden", "🛒 To the shop")).clicked() {
                    self.tab = SHOP_TAB;
                }
                return;
            }
            ui.label(RichText::new(bi("Aufgestellte Möbel kannst du auf dem Desktop frei verschieben.", "Placed furniture can be dragged freely on the desktop.")).color(COL_MUTED()).size(12.5));
            egui::Grid::new(("house_furniture", p.id)).num_columns(4).striped(true).spacing([12.0, 6.0]).show(ui, |ui| {
                for (kind, n) in owned {
                    let placed = h.placed(kind);
                    ui.label(house::label(kind));
                    ui.label(RichText::new(format!("{placed}/{n} {}", bi("aufgestellt", "placed"))).color(COL_MUTED()));
                    if ui.add_enabled(placed < *n, egui::Button::new(bi("➕ Aufstellen", "➕ Place"))).clicked() {
                        placement = Some((kind, true));
                    }
                    if ui.add_enabled(placed > 0, egui::Button::new(bi("➖ Wegräumen", "➖ Put away"))).clicked() {
                        placement = Some((kind, false));
                    }
                    ui.end_row();
                }
            });
            // Same as clicking the piece on the desktop, for keyboard users.
            if p.id == 1 {
                ui.horizontal_wrapped(|ui| {
                    for (kind, _) in owned {
                        if h.placed(kind) == 0 { continue; }
                        let text = match kind.as_str() {
                            "fruehstueckstisch" => bi("☕ Tisch decken oder abräumen", "☕ Set or clear the table"),
                            "lieferkorb" => bi("💌 Korb öffnen oder schließen", "💌 Open or close basket"),
                            "leuchtende_fensterbank" => bi("🌟 Fensterlicht umschalten", "🌟 Toggle window light"),
                            "t02_taktgeber" => bi("🎵 Takt starten oder anhalten", "🎵 Start or stop the beat"),
                            "t02_blumentopf" => bi("🌼 Blüte öffnen oder schließen", "🌼 Open or close the flower"),
                            "t09_nachrichtenschal" => bi("💌 Nachrichten ansehen", "💌 Check notes"),
                            "t09_neunte_naht" => bi("🧣 Schal umdrehen", "🧣 Turn scarf over"),
                            "t10_topf" => bi("🌼 Unter den Topf schauen", "🌼 Look under the pot"),
                            "t12_toepfe" => bi("🥁 Töpfe spielen oder anhalten", "🥁 Start or stop the pots"),
                            "g20_matte" => bi("✉ Matte anheben", "✉ Lift mat"),
                            "porto" if view.switches.contains("porto") => bi("🐕 Porto: Bellen aus", "🐕 Porto: bark off"),
                            "porto" => bi("🐕 Porto: Bellen an", "🐕 Porto: bark on"),
                            "presse" => bi("📰 Heute drucken", "📰 Print today"),
                            _ => continue,
                        };
                        if kind == "presse" {
                            // The player picks the motif; the desktop click prints the same one.
                            let st = crate::story::Story::new(store, crate::story::profile(cfg));
                            let cur = view.selected_motif.clone();
                            let show = |m: &str| {
                                if let Some(s) = house::press_scene(m) {
                                    let title = s.title.get(is_en());
                                    return if title.starts_with(s.id.as_str()) { title.to_string() } else { format!("{} · {title}", s.id) };
                                }
                                crate::story::book().thread(m).flat_map(|s| &s.steps).find_map(|step| match &step.kind {
                                    crate::story::StepKind::Reward { kind, label, .. } if kind == "stamp" => Some(format!("{m} · {}", label.get(is_en()))),
                                    _ => None,
                                }).unwrap_or_else(|| m.to_string())
                            };
                            let mut pick = cur.clone();
                            egui::ComboBox::from_id_salt("press_motif")
                                .width(300.0)
                                .truncate()
                                .selected_text(cur.as_deref().map_or_else(|| bi("Motiv: Tageswahl", "Motif: day’s pick").to_string(), |m| format!("{} {}", bi("Motiv:", "Motif:"), show(m))))
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut pick, None, bi("Tageswahl", "Day’s pick"));
                                    for (scene, title) in [(true, bi("Abgeschlossene Szenen", "Completed scenes")), (false, bi("Gesammelte Marken", "Collected stamps"))] {
                                        ui.separator();
                                        ui.strong(title);
                                        for m in view.motifs.iter().filter(|m| m.starts_with("scene:") == scene) {
                                            ui.selectable_value(&mut pick, Some(m.clone()), show(m));
                                        }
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
                                // Redraw the same change on the desktop.
                                cfg.set_i64("game.house_rev", cfg.get_i64("game.house_rev", 0) + 1);
                            } else {
                                self.say(bi("Änderung nicht gespeichert. Bitte erneut versuchen.", "Change not saved. Please try again."), false);
                            }
                        }
                    }
                });
            }
        });

        let saved = if let Some((kind, place)) = placement {
            house::set_placed(cfg, store, p.id, kind, place)
        } else if let Some(f) = change {
            house::update(cfg, store, p.id, f)
        } else {
            return;
        };
        self.dirty = true;
        if !saved {
            self.say(bi("Zimmer nicht gespeichert. Bitte erneut versuchen.", "Room not saved. Please try again."), false);
        }
    }

    /// Little egui painting of the room: wallpaper, floor, window, lamp glow and furniture icons.
    fn house_preview(&self, ui: &mut egui::Ui, cfg: &Config, pet_id: i64, view: &house::RoomView) {
        let h = &view.room;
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
            let frac = f.pos.map_or((i as f32 + 0.5) / h.furniture.len() as f32, |(x, _)| (x - work.0) as f32 / work.2.max(1) as f32);
            let center = egui::pos2(rect.left() + (frac * w).clamp(26.0, w - 26.0), floor_y - 21.0);
            let tex = preview_piece(ui, &f.kind, view.switches.contains(&f.kind), f.kind == "porto" && view.letter);
            let dst = egui::Rect::from_center_size(center, Vec2::new(52.0, 65.0));
            painter.image(tex.id(), dst, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
    }
}
