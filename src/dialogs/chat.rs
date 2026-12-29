use std::time::{Duration, Instant};
use unicode_segmentation::UnicodeSegmentation;

use eframe::egui::{self, Align, Color32, CornerRadius, Key, Layout, Margin, RichText, Stroke};

use crate::dialogs::{accent_button, bi, DialogAction, COL_ACCENT, COL_ACCENT_TEXT, COL_MUTED, COL_PANEL, COL_TEXT};
use crate::memory_store::MemoryStore;

mod python_tools;

const TYPE_CPS: f32 = 38.0; // same speed as the speech bubble

fn visible_reply(text: &str, budget: usize) -> &str {
    text.grapheme_indices(true).nth(budget).map_or(text, |(end, _)| &text[..end])
}

pub struct ChatState {
    /// (is_user, text, shown_at) — shown_at drives the typewriter for pet replies.
    log: Vec<(bool, String, Instant)>,
    /// True while the last pet entry is a reply still being streamed in.
    streaming: bool,
    input: String,
    waiting: bool,
    loaded: bool,
    show_diary: bool,
    show_tools: bool,
    tools: python_tools::Assistant,
}

impl ChatState {
    pub fn new() -> Self {
        Self {
            log: Vec::new(),
            streaming: false,
            input: String::new(),
            waiting: false,
            loaded: false,
            show_diary: false,
            show_tools: false,
            tools: Default::default(),
        }
    }

    pub fn push_reply(&mut self, text: String) {
        self.waiting = false;
        if std::mem::take(&mut self.streaming) {
            if let Some(last) = self.log.last_mut() {
                last.1 = text;
                return;
            }
        }
        self.log.push((false, text, Instant::now()));
    }

    pub fn set_partial(&mut self, text: String) {
        if text.is_empty() {
            return;
        }
        if self.streaming {
            if let Some(last) = self.log.last_mut() {
                last.1 = text;
            }
        } else {
            self.streaming = true;
            self.log.push((false, text, Instant::now()));
        }
    }

    /// Message typed elsewhere (bubble input bar) — mirror it here so the log stays complete.
    pub fn push_user(&mut self, text: String) {
        self.waiting = true;
        // Messages sent from this window come back via the app echo; don't log them twice.
        if matches!(self.log.last(), Some((true, t, _)) if *t == text) {
            return;
        }
        self.log.push((true, text, Instant::now()));
    }
}

pub fn ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cfg: &crate::config::Config,
    store: &MemoryStore,
    pet_name: &str,
    st: &mut ChatState,
    actions: &mut Vec<DialogAction>,
) {
    if st.show_tools {
        st.show_tools = st.tools.show(ui, cfg);
        return;
    }
    if !st.loaded {
        st.loaded = true;
        let old = crate::ago(Duration::from_secs(3600));
        for (u, a) in store.recent_messages(15) {
            st.log.push((true, u, old));
            if !a.is_empty() {
                st.log.push((false, a, old));
            }
        }
    }

    let ai = cfg.get_bool("ai.enabled", true);
    ui.horizontal(|ui| {
        let model = if ai {
            format!("{} · {}", crate::local_llm::selected_model(cfg).label(), bi("lokal", "local"))
        } else {
            bi("KI aus", "AI off").to_owned()
        };
        let w = ui.available_width();
        let title = RichText::new(format!("💬 {pet_name}")).color(COL_ACCENT_TEXT()).size(20.0).strong();
        let short = w < 420.0;
        let room = w - if short { 224.0 } else { 260.0 };
        let model_width = ui.painter().layout_no_wrap(model.clone(), egui::FontId::proportional(12.0), COL_MUTED()).size().x;
        let show_model = !ai || room > model_width + 105.0;
        let name_w = if show_model { room - model_width - ui.spacing().item_spacing.x } else { room };
        ui.add_sized([name_w.max(36.0), 30.0], egui::Label::new(title).truncate().halign(Align::Min))
            .on_hover_text(format!("{pet_name}\n{model}"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let tab = if st.show_diary { bi("💬 Chat", "💬 Chat") } else { bi("📔 Tagebuch", "📔 Diary") };
            if ui.button(tab).clicked() {
                st.show_diary = !st.show_diary;
            }
            ui.menu_button(bi("Werkzeuge", "Tools"), |ui| {
                if ui.button(bi("Python-Helfer", "Python helper")).clicked() {
                    st.show_diary = false;
                    st.show_tools = true;
                    ui.close_menu();
                }
                if ui.button(bi("Fenster zeigen", "Show window"))
                    .on_hover_text(bi("Aktives Fenster lokal ansehen (Strg+Alt+V)", "Inspect active window locally (Ctrl+Alt+V)"))
                    .clicked()
                {
                    actions.push(DialogAction::VisionLook);
                    ui.close_menu();
                }
            });
            if show_model {
                ui.label(RichText::new(model).color(COL_MUTED()).size(12.0));
            }
        });
    });
    ui.add_space(6.0);

    if st.show_diary {
        diary_ui(ui, store, pet_name);
        return;
    }

    // Input row pinned to the bottom; history fills the rest.
    let mut send = false;
    egui::TopBottomPanel::bottom("chat_input")
        .frame(egui::Frame::new().inner_margin(Margin::symmetric(0, 8)))
        .show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 96.0).max(80.0);
                let resp = ui.add_sized(
                    [w, 34.0],
                    egui::TextEdit::singleline(&mut st.input)
                        .hint_text(bi("Schreib mir etwas…", "Message your companion…"))
                        .margin(Margin::symmetric(10, 8)),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    send = true;
                }
                if !resp.has_focus() && !st.waiting {
                    resp.request_focus();
                }
                if accent_button(ui, bi("Senden", "Send")).clicked() {
                    send = true;
                }
            });
        });

    let msg = st.input.trim().to_string();
    if send && !msg.is_empty() && !st.waiting {
        st.input.clear();
        st.push_user(msg.clone());
        actions.push(DialogAction::SendChat(msg));
    }

    let mut animating = st.waiting;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .stick_to_bottom(!st.log.is_empty())
        .show(ui, |ui| {
            if st.log.is_empty() && !ai {
                super::section_card(ui, |ui| {
                    ui.strong(if cfg.get_bool("pet.is_at_home", false) {
                        bi("Ich höre etwas vor der Tür. Gehen wir raus?", "I hear something outside. Shall we go out?")
                    } else {
                        bi("Mir ist kalt. Gehen wir rein?", "I’m cold. Shall we go inside?")
                    });
                    ui.horizontal_wrapped(|ui| {
                        for cmd in [bi("Geh rein", "Go inside"), bi("Geh raus", "Go outside"), bi("Mehr Schnee", "More snow")] {
                            if ui.button(cmd).clicked() {
                                st.input = cmd.into();
                            }
                        }
                    });
                });
            }
            let max_w = ui.available_width() * 0.78;
            for (is_user, text, at) in &st.log {
                let shown = if *is_user || cfg.get_bool("ui.reduced_motion", false) {
                    text.as_str()
                } else {
                    let n = (at.elapsed().as_secs_f32() * TYPE_CPS) as usize;
                    let part = visible_reply(text, n);
                    animating |= part.len() < text.len();
                    part
                };
                bubble(ui, *is_user, shown, max_w);
            }
            if st.waiting && !st.streaming {
                let dots = ".".repeat(1 + (ctx.input(|i| i.time) * 3.0) as usize % 3);
                bubble(ui, false, &format!("{pet_name} {}{dots}", bi("tippt", "is typing")), max_w);
            }
        });

    if animating {
        ctx.request_repaint_after(Duration::from_millis(30));
    }
}

fn diary_ui(ui: &mut egui::Ui, store: &MemoryStore, pet_name: &str) {
    let mut entries: Vec<(String, String)> = store
        .all_stats()
        .into_iter()
        .filter_map(|(k, v)| k.strip_prefix("diary:").map(|d| (d.to_string(), v)))
        .filter(|(_, v)| v.chars().count() > 3)
        .collect();
    entries.sort_by(|a, b| b.0.cmp(&a.0));
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if entries.is_empty() {
            ui.label(RichText::new(bi(
                &format!("{pet_name} schreibt nach eurem ersten Chat des Tages einen Eintrag ✍"),
                &format!("{pet_name} writes an entry after your first chat of the day ✍"),
            )).color(COL_MUTED()));
        }
        for (date, text) in entries {
            ui.label(RichText::new(format!("📅 {date}")).color(COL_ACCENT_TEXT()).strong());
            ui.label(RichText::new(super::dialog_text(&text)).color(COL_TEXT()));
            ui.add_space(10.0);
        }
    });
}

fn bubble(ui: &mut egui::Ui, is_user: bool, text: &str, max_w: f32) {
    let (fill, fg, layout) = if is_user {
        (COL_ACCENT(), Color32::from_rgb(24, 24, 30), Layout::right_to_left(Align::TOP))
    } else {
        (COL_PANEL(), COL_TEXT(), Layout::left_to_right(Align::TOP))
    };
    ui.with_layout(layout, |ui| {
        egui::Frame::new()
            .fill(fill)
            .corner_radius(CornerRadius::same(14))
            .stroke(Stroke::new(1.0, Color32::from_rgb(66, 70, 84)))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_max_width(max_w);
                ui.add(egui::Label::new(RichText::new(super::dialog_text(text)).color(fg).size(14.5)).wrap());
            });
    });
    ui.add_space(6.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_and_wardrobe_with_emoji_at_three_scales() {
        use crate::dialogs::{character_tree, install_base_style, PreviewTexture};
        let store = crate::game::test_store("emoji_chat_dpi");
        let cfg = crate::config::Config::load(store.path.with_file_name("config.json"));
        cfg.set_bool("ai.enabled", false);
        cfg.set_bool("ui.reduced_motion", true);
        cfg.set_str("fun.worn", "earmuffs");
        let msg = "❄️🐈‍⬛👍🏽 Kylie";
        assert_eq!(visible_reply(msg, 2), "❄️🐈‍⬛");
        for dpi in [1.0, 1.5, 2.0] {
            let ctx = egui::Context::default();
            install_base_style(&ctx);
            let mut st = ChatState::new();
            let mut actions = Vec::new();
            let mut wardrobe = character_tree::CharacterTreeState::from_cfg(&cfg);
            let mut preview = PreviewTexture::new();
            for frame in 0..5 {
                let mut input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(850.0, 740.0))),
                    ..Default::default()
                };
                input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(dpi);
                match frame {
                    1 => input.events.push(egui::Event::Text(msg.into())),
                    2 => input.events.push(egui::Event::Key {
                        key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default(),
                    }),
                    3 => st.push_reply(msg.to_string()),
                    _ => {}
                }
                let out = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |panel| {
                        if frame == 4 {
                            character_tree::ui(panel, ctx, &cfg, &store, &mut wardrobe, &mut preview, &mut actions);
                        } else {
                            ui(panel, ctx, &cfg, &store, "Kylie", &mut st, &mut actions);
                        }
                    });
                });
                assert_eq!(out.pixels_per_point, dpi);
                assert!(!ctx.tessellate(out.shapes, out.pixels_per_point).is_empty());
            }
            assert!(matches!(actions.as_slice(), [DialogAction::SendChat(text)] if text == msg));
            assert_eq!(st.log[0].1, msg);
            assert_eq!(st.log[1].1, msg);
        }
    }

    #[test]
    fn streaming_reply_updates_one_entry_and_echo_is_deduped() {
        let mut st = ChatState::new();
        st.loaded = true;
        st.push_user("hi".into());
        st.push_user("hi".into()); // app echo of our own message
        assert_eq!(st.log.len(), 1);
        st.set_partial("Hal".into());
        st.set_partial("Hallo".into());
        assert_eq!(st.log.len(), 2);
        assert!(st.waiting, "input stays locked while streaming");
        st.push_reply("Hallo du!".into());
        assert_eq!(st.log.len(), 2);
        assert_eq!(st.log[1].1, "Hallo du!");
        assert!(!st.waiting && !st.streaming);
    }
}
