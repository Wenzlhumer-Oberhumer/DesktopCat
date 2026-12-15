use chrono::{DateTime, Local};
use eframe::egui::{self, Color32, ProgressBar, RichText};

use crate::config::Config;
use crate::dialogs::{
    bi, is_en, section_card, status_badge, COL_ACCENT, COL_MUTED, COL_OK, COL_TEXT, COL_WARN,
};
use crate::fun::{get_level_name, level_for, LEVEL_THRESHOLDS};
use crate::memory_store::MemoryStore;
use crate::paths::data_dir;
use crate::pet_care::get_care_stats;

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
    ui.heading(RichText::new(hdr).color(COL_ACCENT).size(20.0));
    ui.add_space(8.0);

    egui::ScrollArea::vertical()
        .id_salt("friendship_scroll")
        .show(ui, |ui| {
            section_card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(bi("🎯 Tages-Quests", "🎯 Daily quests")).strong().color(COL_TEXT).size(15.0));
                    ui.label(RichText::new(format!("🍪 {}", crate::quests::treats(store))).color(COL_ACCENT).strong());
                });
                for q in crate::quests::todays_quests() {
                    let p = crate::quests::progress(store, q).min(q.goal);
                    let done = p >= q.goal;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if done { "✅" } else { "⬜" }));
                        ui.label(RichText::new(q.title()).color(if done { COL_OK } else { COL_TEXT }));
                        ui.label(RichText::new(format!("{p}/{} · +{}🍪", q.goal, q.reward)).color(COL_MUTED));
                    });
                }
                let col: Vec<String> = [("egg", "🥚"), ("firefly", "✨"), ("leaf", "🍂"), ("snowball", "❄"), ("star", "🌠")]
                    .iter()
                    .map(|(id, e)| format!("{e} {}", store.get_stat(&format!("collect:{id}")).unwrap_or_else(|| "0".into())))
                    .collect();
                ui.label(RichText::new(format!("{} {}", bi("Sammlung:", "Collection:"), col.join("  "))).color(COL_TEXT));
                ui.label(RichText::new(bi(
                    "🍪 Leckerlis kaufen Premium-Accessoires in der Garderobe.",
                    "🍪 Treats buy premium accessories in the wardrobe.",
                )).color(COL_MUTED).size(11.5));
            });
            album_ui(ui);
            shop_ui(ui, cfg, store);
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

            // Privacy & Local Memory Opt-In Control
            section_card(ui, |ui| {
                ui.label(
                    RichText::new(bi(
                        "🔒 Datenschutz & Lokales Gedächtnis",
                        "🔒 Privacy & Local Memory",
                    ))
                    .strong()
                    .color(COL_TEXT),
                );
                ui.add_space(4.0);

                let mut consent = cfg.get_bool("privacy.consent_given", false);
                let mut save_chats = cfg.get_bool("privacy.save_chats", true);
                let mut remember = cfg.get_bool("privacy.remember", true);
                let mut use_history = cfg.get_bool("privacy.use_history", true);

                if consent {
                    status_badge(
                        ui,
                        bi(
                            "✅ Lokale Speicherung aktiv (100% auf deinem PC: %APPDATA%\\Mochi\\mochi.db)",
                            "✅ Local storage active (100% on your PC: %APPDATA%\\Mochi\\mochi.db)",
                        ),
                        COL_OK,
                        Color32::from_rgb(28, 56, 42),
                    );
                } else {
                    status_badge(
                        ui,
                        bi(
                            "🔒 Speicherung pausiert — explizite Einwilligung (Opt-In) erforderlich",
                            "🔒 Storage paused — explicit opt-in consent required",
                        ),
                        COL_WARN,
                        Color32::from_rgb(62, 50, 28),
                    );
                }
                ui.add_space(6.0);

                if ui
                    .checkbox(
                        &mut consent,
                        bi(
                            "✅ Einwilligung: Chats & Kontext lokal auf meinem PC speichern",
                            "✅ Consent: Save chats & context locally on my PC",
                        ),
                    )
                    .changed()
                {
                    cfg.set_bool("privacy.consent_given", consent);
                    if consent {
                        cfg.set_bool("privacy.save_chats", true);
                        cfg.set_bool("privacy.remember", true);
                        cfg.set_bool("privacy.use_history", true);
                        save_chats = true;
                        remember = true;
                        use_history = true;
                    }
                    cfg.save();
                }

                ui.add_enabled_ui(consent, |ui| {
                    ui.indent("privacy_sub_opts", |ui| {
                        if ui
                            .checkbox(
                                &mut save_chats,
                                bi(
                                    "💬 Chat-Verlauf lokal speichern",
                                    "💬 Save chat history locally",
                                ),
                            )
                            .changed()
                        {
                            cfg.set_bool("privacy.save_chats", save_chats);
                            cfg.save();
                        }
                        if ui
                            .checkbox(
                                &mut remember,
                                bi(
                                    "🧠 Fakten über mich automatisch merken",
                                    "🧠 Automatically remember facts about me",
                                ),
                            )
                            .changed()
                        {
                            cfg.set_bool("privacy.remember", remember);
                            cfg.save();
                        }
                        if ui
                            .checkbox(
                                &mut use_history,
                                bi(
                                    "🔄 Gespeicherten Gesprächskontext beim Neustart laden",
                                    "🔄 Restore saved chat context on restart",
                                ),
                            )
                            .changed()
                        {
                            cfg.set_bool("privacy.use_history", use_history);
                            cfg.save();
                        }
                    });
                });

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
                    ui.label(RichText::new(msg).color(COL_OK).size(11.5));
                }
            });

            // Remembered Facts with individual Delete button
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
                            "Noch keine gespeicherten Fakten. Aktiviere oben das lokale Gedächtnis und plaudere mit deinem Begleiter!",
                            "No saved memories yet. Enable local memory above and chat with your companion!",
                        ))
                        .color(COL_MUTED),
                    );
                } else {
                    for f in facts {
                        ui.horizontal(|ui| {
                            if ui
                                .small_button("🗑")
                                .on_hover_text(bi("Fakt löschen", "Delete fact"))
                                .clicked()
                            {
                                store.delete_fact(f.id);
                            }
                            ui.label(format!("• {}", f.text));
                        });
                        ui.add_space(2.0);
                    }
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
                egui::CollapsingHeader::new(RichText::new(chat_hdr).strong().color(COL_TEXT))
                    .id_salt("saved_chat_history_collapse")
                    .default_open(false)
                    .show(ui, |ui| {
                        if log.is_empty() {
                            ui.label(
                                RichText::new(bi(
                                    "Noch keine gespeicherten Chat-Nachrichten vorhanden.",
                                    "No saved chat messages yet.",
                                ))
                                .color(COL_MUTED),
                            );
                        } else {
                            for (ts, role, text) in log {
                                let icon = if role == "user" { "🧑" } else { "🐾" };
                                let stamp = format_ts(ts);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(format!("[{stamp}] {icon}"))
                                            .color(COL_MUTED)
                                            .size(11.5),
                                    );
                                    ui.label(RichText::new(text).color(COL_TEXT).size(12.5));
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
        ui.label(RichText::new(format!("📸 {} ({})", bi("Fotoalbum", "Photo album"), photos.len())).strong().color(COL_TEXT).size(15.0));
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
        ui.label(RichText::new(bi("🏠 Zimmer einrichten", "🏠 Furnish the room")).strong().color(COL_TEXT).size(15.0));
        ui.label(RichText::new(bi(
            "Möbel stehen auf der Taskleiste und lassen sich frei verschieben.",
            "Furniture stands on the taskbar and can be dragged anywhere.",
        )).color(COL_MUTED).size(11.5));
        let raw = cfg.get_str("room.items", "");
        let owned: Vec<String> = parse_items(&raw).into_iter().map(|(k, _)| k).collect();
        ui.horizontal_wrapped(|ui| {
            for (id, de, en, price) in CATALOG {
                if owned.iter().any(|k| k == id) {
                    if ui.button(format!("{} ✖", bi(de, en))).on_hover_text(bi("Wegräumen (Leckerlis zurück)", "Remove (refund)")).clicked() {
                        let keep: Vec<&str> = raw.split(',').filter(|e| !e.trim().starts_with(&format!("{id}:")) && e.trim() != *id).collect();
                        cfg.set_str("room.items", &keep.join(","));
                        cfg.save();
                        store.increment_stat("treats", *price);
                    }
                } else if ui.button(format!("{} · {price}🍪", bi(de, en))).clicked() && crate::quests::spend(store, *price) {
                    let next = if raw.is_empty() { id.to_string() } else { format!("{raw},{id}") };
                    cfg.set_str("room.items", &next);
                    cfg.save();
                }
            }
        });
    });
}
