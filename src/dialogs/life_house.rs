//! "Zuhause" tab of the "Leben" page: wallpaper, floor, lamp and furniture of each pet's house,
//! plus the big Drinnen/Draußen toggle. Placing furniture never spends anything (no Consent needed).

use super::*;
use crate::windows::house::{self, House, FLOORS, WALLPAPERS};
use crate::windows::furniture;

include!("life_house/editor.rs");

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

        let mut enter = None;
        let mut editing = false;
        section_card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (i, (_, de, en)) in house::ROOMS.iter().enumerate() {
                    if tab_pill(ui, h.room == i, bi(de, en)) && h.room != i {
                        enter = Some(i);
                    }
                }
            });
            ui.add_space(4.0);
            editing = self.room_editor(ui, cfg, store, &p, &view);
        });
        if editing {
            if enter.is_some() {
                ui.label(bi("Bitte beende die Vorschau, bevor du das Zimmer wechselst.", "Finish the preview before switching rooms."));
            }
            return;
        }
        if let Some(room) = enter {
            if !house::enter(cfg, store, p.id, room) {
                self.say(bi("Zimmer nicht gespeichert. Bitte erneut versuchen.", "Room not saved. Please try again."), false);
            }
            return;
        }
        self.album_card(ui, cfg, store, &p, &view);

        let mut change: Option<Box<dyn FnOnce(&mut House)>> = None;
        let mut placement = None;
        section_card(ui, |ui| {
            if h.room != house::BALCONY {
                ui.label(RichText::new(bi("🎨 Tapete", "🎨 Wallpaper")).strong().size(16.0).color(COL_ACCENT_TEXT()));
                ui.horizontal_wrapped(|ui| {
                    for (id, de, en) in WALLPAPERS {
                        if tab_pill(ui, h.style().wallpaper == id, bi(de, en)) && h.style().wallpaper != id {
                            change = Some(Box::new(move |h: &mut House| h.style_mut().wallpaper = id.to_string()));
                        }
                    }
                });
                ui.add_space(6.0);
            }
            ui.label(RichText::new(bi("🪵 Boden", "🪵 Floor")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            ui.horizontal_wrapped(|ui| {
                for (id, de, en) in FLOORS {
                    if tab_pill(ui, h.style().floor == id, bi(de, en)) && h.style().floor != id {
                        change = Some(Box::new(move |h: &mut House| h.style_mut().floor = id.to_string()));
                    }
                }
            });
            ui.add_space(6.0);
            let mut lamp = h.style().lamp;
            if ui.checkbox(&mut lamp, bi("💡 Lampe an – warmes Licht, abends besonders gemütlich", "💡 Lamp on – warm light, extra cozy in the evening")).changed() {
                change = Some(Box::new(move |h: &mut House| h.style_mut().lamp = lamp));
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
                    // Where it stands, if not here.
                    let other = h.furniture.iter().find(|f| f.kind == *kind && f.room != h.room).map(|f| house::ROOMS[f.room]);
                    let status = match other {
                        Some(r) if placed == 1 => bi(r.1, r.2).to_string(),
                        _ => format!("{placed}/{n} {}", bi("aufgestellt", "placed")),
                    };
                    ui.label(RichText::new(status).color(COL_MUTED()));
                    let fetch = placed >= *n && other.is_some();
                    if ui.add_enabled(placed < *n || fetch, egui::Button::new(if fetch { bi("↔ Hierher holen", "↔ Bring here") } else { bi("➕ Aufstellen", "➕ Place") })).clicked() {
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
                            "lamp" | "home:lamp" => bi("Stehlampe umschalten", "Toggle floor lamp"),
                            "plant" | "home:plant" => bi("Blüte öffnen oder schließen", "Open or close blossom"),
                            "toy_box" => bi("Ball holen oder verstauen", "Fetch or put away ball"),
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

    /// The room as it looks on the desktop, with the sky of this very hour.
    fn house_preview(&self, ui: &mut egui::Ui, cfg: &Config, p: &Pet, view: &house::RoomView, edit: bool) -> Option<egui::Response> {
        let key = format!("{:?}{:?}{:?}{}{:?}{}{}{:.0}", view.room, view.guest, view.switches, view.letter, p.stage(Speed::from_cfg(cfg)).0, p.species,
            cfg.get_str("fun.worn", ""), chrono::Local::now().timestamp() / 600);
        let id = egui::Id::new(("room_preview", p.id));
        let old = ui.data(|d| d.get_temp::<(String, egui::TextureHandle)>(id));
        let tex = match old {
            Some((k, tex)) if k == key => tex,
            _ => {
                let pm = life_album::room_picture(cfg, p, view)?;
                let tex = ui.ctx().load_texture("room_preview", pixmap_to_color_image(&pm), egui::TextureOptions::LINEAR);
                ui.data_mut(|d| d.insert_temp(id, (key, tex.clone())));
                tex
            }
        };
        let sense = if edit { egui::Sense::click_and_drag() } else { egui::Sense::hover() };
        Some(ui.add(egui::Image::new(&tex).max_width(ui.available_width()).corner_radius(CornerRadius::same(12)).sense(sense)))
    }
}
