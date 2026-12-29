use chrono::{DateTime, Local};
use eframe::egui::{self, ProgressBar, RichText};

use crate::config::Config;
use crate::dialogs::{COL_ACCENT_TEXT, 
    bi, is_en, section_card, COL_MUTED, COL_OK, COL_TEXT,
};
use crate::fun::{get_level_name, level_for, LEVEL_THRESHOLDS};
use crate::memory_store::MemoryStore;
use crate::paths::data_dir;
use crate::pet_care::get_care_stats;

// Show how the entry was acquired. Old chat facts have no model attribution.
fn origin(kind: &str) -> &'static str {
    match kind {
        "learning.play" => bi("Im Spiel beobachtet", "Observed in play"),
        "learning.routine" => bi("Aus Chatzeiten abgeleitet", "Inferred from chat times"),
        "learning.apps" => bi("Aus aktiven Programmen", "From active apps"),
        "learning.screen" => bi("Aus dem Fenstertitel abgeleitet", "Inferred from the window title"),
        "note" => bi("Chatnotiz · eventuell von der KI formuliert", "Chat note · possibly worded by AI"),
        "fact" => bi("Aus deinen Gesprächsantworten", "From your conversation replies"),
        _ => bi("Herkunft nicht erfasst", "Origin not recorded"),
    }
}

fn format_ts(ts: f64) -> String {
    if let Some(utc) = DateTime::from_timestamp(ts as i64, 0) {
        let local: DateTime<Local> = utc.with_timezone(&Local);
        local.format("%d.%m %H:%M").to_string()
    } else {
        String::new()
    }
}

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
    ui.heading(RichText::new(hdr).color(COL_ACCENT_TEXT()).size(20.0));
    ui.add_space(8.0);

    egui::ScrollArea::both()
        .id_salt("friendship_scroll")
        .min_scrolled_height(48.0)
        .show(ui, |ui| {
            section_card(ui, |ui| {
                let catches = store.get_stat("yarn_catches").and_then(|n| n.parse::<u64>().ok()).unwrap_or_default();
                let line = match (catches, is_en()) {
                    (0,false) => "Ich halte das eine Ende. Wirfst du mir das Knäuel zu?".into(),
                    (0,true) => "I’ll hold this end. Will you toss me the ball of yarn?".into(),
                    (n,false) => format!("Schon {n} Mal die Wolle erwischt! Beim nächsten Mal bist du dran."),
                    (n,true) => format!("I’ve caught the yarn {n} times! Your turn next."),
                };
                ui.label(RichText::new(line).size(18.0).strong());
                let next_pts = LEVEL_THRESHOLDS.get(lvl).copied();
                if let Some(n) = next_pts {
                    let names = crate::sprites::CHARACTERS.iter()
                        .filter(|c| crate::pet_care::get_character_unlock_req(c.id).0 == lvl + 1)
                        .map(|c| c.name).collect::<Vec<_>>().join(", ");
                    let next = if is_en() { format!("{} more friendship points to meet {names}.", n - pts) }
                               else { format!("Noch {} Freundschaftspunkte bis zu {names}.", n - pts) };
                    ui.label(next);
                }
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
                        .color(COL_TEXT())
                        .size(15.0),
                );
                ui.add_space(6.0);
                ui.add(
                    ProgressBar::new(prog as f32)
                        .fill(COL_OK())
                        .desired_height(7.0),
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

            section_card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(bi("🎯 Tages-Quests", "🎯 Daily quests")).strong().color(COL_TEXT()).size(15.0));
                    ui.label(RichText::new(format!("🍪 {}", crate::quests::treats(store))).color(COL_ACCENT_TEXT()).strong());
                });
                for q in crate::quests::todays_quests() {
                    let p = crate::quests::progress(store, q).min(q.goal);
                    let done = p >= q.goal;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(if done { "✅" } else { "⬜" }));
                        ui.label(RichText::new(q.title()).color(if done { COL_OK() } else { COL_TEXT() }));
                        ui.label(RichText::new(format!("{p}/{} · +{}🍪", q.goal, q.reward)).color(COL_MUTED()));
                    });
                }
                ui.strong(bi("Sammlung", "Collection"));
                ui.horizontal_wrapped(|ui| {
                    for (id, de, en) in [
                        ("egg", "🥚 Eier", "🥚 Eggs"), ("firefly", "✨ Glühwürmchen", "✨ Fireflies"),
                        ("leaf", "🍂 Blätter", "🍂 Leaves"), ("pumpkin", "🎃 Kürbisse", "🎃 Pumpkins"),
                        ("snowball", "❄ Schneebälle", "❄ Snowballs"), ("star", "🌠 Sterne", "🌠 Stars"),
                        ("spark", "🎆 Funken", "🎆 Sparks"),
                    ] {
                        let amount = store.get_stat(&format!("collect:{id}")).unwrap_or_else(|| "0".into());
                        ui.label(format!("{} · {amount}", bi(de, en)));
                    }
                });
                ui.label(RichText::new(bi(
                    "🍪 Kylies Geld: Aufgaben bringen welches; ausgeben im Laden, der Garderobe und hier.",
                    "🍪 Kylie’s money: quests earn it; spend it in the shop, the wardrobe and here.",
                )).color(COL_MUTED()).size(11.5));
            });
            album_ui(ui);
            ui.collapsing(bi("Möbelladen", "Furniture shop"), |ui| shop_ui(ui, cfg, store));
            // Privacy & Local Memory Opt-In Control
            section_card(ui, |ui| {
                ui.label(
                    RichText::new(bi(
                        "🔒 Datenschutz & Lokales Gedächtnis",
                        "🔒 Privacy & Local Memory",
                    ))
                    .strong()
                    .color(COL_TEXT()),
                );
                ui.add_space(4.0);

                ui.label(RichText::new(bi(
                    "Alles bleibt lokal auf deinem PC. Jede Quelle wird einzeln freigegeben.",
                    "Everything stays on your PC. Each source is allowed separately.",
                )).color(COL_MUTED()).size(12.0));
                crate::dialogs::learning_toggles(ui, cfg, store);
                ui.add_space(6.0);
                let export_msg_id = egui::Id::new("friendship_export_status");
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .small_button(bi("📤 Gedächtnis als JSON exportieren", "📤 Export memory as JSON"))
                        .clicked()
                    {
                        let out_path = data_dir().join("mochi_memory_export.json");
                        let json = store.export_summary_json();
                        let msg = match std::fs::write(&out_path, json) {
                            Ok(_) => format!(
                                "✅ {}: {}",
                                bi("Exportiert nach", "Exported to"),
                                out_path.display()
                            ),
                            Err(e) => format!("❌ Export error: {e}"),
                        };
                        ui.ctx().data_mut(|d| d.insert_temp(export_msg_id, msg));
                    }
                });
                if let Some(msg) = ui.ctx().data(|d| d.get_temp::<String>(export_msg_id)) {
                    ui.add_space(2.0);
                    ui.label(RichText::new(msg).color(COL_OK()).size(11.5));
                }
            });

            // Remembered facts, grouped by source: edit or delete each, or a whole source.
            let facts = store.facts();
            section_card(ui, |ui| {
                let mem_hdr = if is_en() {
                    format!("🧠 What {pet_name} remembers about you ({})", facts.len())
                } else {
                    format!("🧠 Was {pet_name} über dich weiß ({})", facts.len())
                };
                ui.label(RichText::new(mem_hdr).strong().color(COL_TEXT()));
                ui.add_space(6.0);
                if facts.is_empty() {
                    ui.label(RichText::new(bi(
                        "Noch nichts gespeichert. Gib oben eine Quelle frei und plaudere mit deinem Begleiter!",
                        "Nothing saved yet. Allow a source above and chat with your companion!",
                    )).color(COL_MUTED()));
                }
                let edit_id = egui::Id::new("fact_edit");
                for (key, de, en) in crate::context::SOURCES {
                    let group: Vec<_> = facts.iter().filter(|f| {
                        let k = if f.kind.starts_with("learning.") { f.kind.as_str() } else { "learning.chat" };
                        k == key
                    }).collect();
                    if group.is_empty() {
                        continue;
                    }
                    ui.horizontal_wrapped(|ui| {
                        let off = if cfg.get_bool(key, false) { "" } else { bi(" · pausiert", " · paused") };
                        ui.label(RichText::new(format!("{}{off}", bi(de, en))).color(COL_ACCENT_TEXT()).size(12.5));
                        if ui.small_button(bi("Alle löschen", "Delete all")).clicked() {
                            let _ = store.erase_learning(Some(key));
                        }
                    });
                    for f in group {
                        let mut editing: Option<(i64, String)> = ui.ctx().data(|d| d.get_temp(edit_id));
                        let error_id = edit_id.with(f.id);
                        ui.small(format!("{} · {}", origin(&f.kind), format_ts(f.ts)));
                        ui.horizontal_wrapped(|ui| {
                            if ui.small_button("🗑").on_hover_text(bi("Löschen", "Delete")).clicked() {
                                store.delete_fact(f.id);
                                if editing.as_ref().is_some_and(|e| e.0 == f.id) { editing = None; }
                                return;
                            }
                            match editing.as_mut().filter(|e| e.0 == f.id) {
                                Some(e) => {
                                    let r = ui.add(egui::TextEdit::singleline(&mut e.1).desired_width(ui.available_width()));
                                    let save = ui.small_button(bi("Speichern", "Save")).clicked()
                                        || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                                    if save {
                                        if store.edit_fact(f.id, &e.1) {
                                            editing = None;
                                        } else {
                                            ui.data_mut(|d| d.insert_temp(error_id, true));
                                        }
                                    } else if ui.small_button(bi("Abbrechen", "Cancel")).clicked() {
                                        editing = None;
                                    }
                                    if ui.data(|d| d.get_temp::<bool>(error_id)).unwrap_or(false) {
                                        ui.label(bi("Nicht gespeichert. Bitte 1–200 Zeichen eingeben und erneut versuchen.",
                                            "Not saved. Enter 1–200 characters and try again."));
                                    }
                                }
                                None => {
                                    if ui.small_button(bi("Korrigieren", "Correct")).clicked() {
                                        ui.data_mut(|d| d.remove::<bool>(error_id));
                                        editing = Some((f.id, f.text.clone()));
                                    }
                                    ui.label(format!("• {}", f.text));
                                }
                            }
                        });
                        ui.ctx().data_mut(|d| match editing {
                            Some(e) => d.insert_temp(edit_id, e),
                            None => d.remove::<(i64, String)>(edit_id),
                        });
                    }
                    ui.add_space(4.0);
                }
            });

            // Collapsible Saved Chat History
            section_card(ui, |ui| {
                let log = store.recent_message_log(30);
                let chat_hdr = if is_en() {
                    format!("💬 Saved Chat History ({})", log.len())
                } else {
                    format!("💬 Gespeicherter Chat-Verlauf ({})", log.len())
                };
                egui::CollapsingHeader::new(RichText::new(chat_hdr).strong().color(COL_TEXT()))
                    .id_salt("saved_chat_history_collapse")
                    .default_open(false)
                    .show(ui, |ui| {
                        if log.is_empty() {
                            ui.label(
                                RichText::new(bi(
                                    "Noch keine gespeicherten Chat-Nachrichten vorhanden.",
                                    "No saved chat messages yet.",
                                ))
                                .color(COL_MUTED()),
                            );
                        } else {
                            for (ts, role, text) in log {
                                let icon = if role == "user" { "🧑" } else { "🐾" };
                                let stamp = format_ts(ts);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(format!("[{stamp}] {icon}"))
                                            .color(COL_MUTED())
                                            .size(11.5),
                                    );
                                    ui.label(RichText::new(text).color(COL_TEXT()).size(12.5));
                                });
                                ui.add_space(3.0);
                            }
                        }
                    });
            });
        });
}

thread_local! {
    static THUMBS: std::cell::RefCell<std::collections::HashMap<std::path::PathBuf, egui::TextureHandle>> =
        Default::default();
}

/// Photo album (#10): newest polaroids as clickable thumbnails.
fn album_ui(ui: &mut egui::Ui) {
    let dir = crate::paths::pictures_dir();
    let mut photos: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .map(|it| {
            it.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("Foto_") && n.ends_with(".png"))
                })
                .collect()
        })
        .unwrap_or_default();
    if photos.is_empty() {
        return;
    }
    photos.sort();
    photos.reverse();
    section_card(ui, |ui| {
        ui.label(RichText::new(format!("📸 {} ({})", bi("Fotoalbum", "Photo album"), photos.len())).strong().color(COL_TEXT()).size(15.0));
        ui.horizontal_wrapped(|ui| {
            // ponytail: newest 12 only; paging when someone has hundreds.
            for p in photos.iter().take(12) {
                let tex = THUMBS.with(|t| {
                    let mut t = t.borrow_mut();
                    if let Some(h) = t.get(p) {
                        return Some(h.clone());
                    }
                    let img = image::open(p).ok()?.thumbnail(128, 128).to_rgba8();
                    let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                    let h = ui.ctx().load_texture(p.to_string_lossy(), ci, Default::default());
                    t.insert(p.clone(), h.clone());
                    Some(h)
                });
                let Some(tex) = tex else { continue };
                let date = p.file_stem().and_then(|n| n.to_str()).unwrap_or("").trim_start_matches("Foto_").replace('_', " ");
                let r = ui.add(egui::ImageButton::new(egui::Image::new(&tex).max_size(egui::vec2(96.0, 96.0)))).on_hover_text(date);
                if r.clicked() {
                    let _ = std::process::Command::new("explorer").arg(p).spawn();
                }
            }
        });
    });
}

/// Furniture shop (#7): buy room items with treats; they appear on the taskbar floor.
fn shop_ui(ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore) {
    use crate::windows::furniture::{parse_items, CATALOG};
    section_card(ui, |ui| {
        ui.label(RichText::new(bi("🏠 Zimmer einrichten", "🏠 Furnish the room")).strong().color(COL_TEXT()).size(15.0));
        ui.label(RichText::new(bi(
            "Möbel stehen auf der Taskleiste und lassen sich frei verschieben.",
            "Furniture stands on the taskbar and can be dragged anywhere.",
        )).color(COL_MUTED()).size(11.5));
        let raw = cfg.get_str("room.items", "");
        let owned: Vec<String> = parse_items(&raw).into_iter().map(|(k, _)| k).collect();
        ui.horizontal_wrapped(|ui| {
            for (id, de, en, price) in CATALOG {
                if owned.iter().any(|k| k == id) {
                    if ui.button(format!("{} ✖", bi(de, en))).on_hover_text(bi("Verkaufen (halber Preis zurück)", "Sell (half price back)")).clicked() {
                        let keep: Vec<&str> = raw.split(',').filter(|e| !e.trim().starts_with(&format!("{id}:")) && e.trim() != *id).collect();
                        cfg.set_str("room.items", &keep.join(","));
                        cfg.save();
                        crate::quests::reward(store, (*price / 2).max(1), &format!("Verkauf {de}"));
                    }
                } else if ui.button(format!("{} · {price}🍪", bi(de, en))).clicked() && crate::quests::spend(store, *price, de) {
                    let next = if raw.is_empty() { id.to_string() } else { format!("{raw},{id}") };
                    cfg.set_str("room.items", &next);
                    cfg.save();
                }
            }
        });
    });
}
