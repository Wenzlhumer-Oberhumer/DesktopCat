use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, CornerRadius, Key, Layout, Margin, RichText, Stroke};

use crate::dialogs::{accent_button, bi, DialogAction, COL_ACCENT, COL_MUTED, COL_PANEL, COL_TEXT};
use crate::memory_store::MemoryStore;

const TYPE_CPS: f32 = 38.0; // same speed as the speech bubble

pub struct ChatState {
    /// (is_user, text, shown_at) — shown_at drives the typewriter for pet replies.
    log: Vec<(bool, String, Instant)>,
    /// True while the last pet entry is a reply still being streamed in.
    streaming: bool,
    input: String,
    waiting: bool,
    loaded: bool,
    /// Push-to-talk result from the background listener (#4).
    heard: std::sync::Arc<std::sync::Mutex<Option<Result<String, String>>>>,
    listening: bool,
    voice_err: Option<String>,
    show_diary: bool,
}

impl ChatState {
    pub fn new() -> Self {
        Self {
            log: Vec::new(),
            streaming: false,
            input: String::new(),
            waiting: false,
            loaded: false,
            heard: Default::default(),
            listening: false,
            voice_err: None,
            show_diary: false,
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
    store: &MemoryStore,
    pet_name: &str,
    st: &mut ChatState,
    actions: &mut Vec<DialogAction>,
) {
    if !st.loaded {
        st.loaded = true;
        let old = Instant::now() - Duration::from_secs(3600);
        for (u, a) in store.recent_messages(15) {
            st.log.push((true, u, old));
            if !a.is_empty() {
                st.log.push((false, a, old));
            }
        }
    }

    ui.horizontal(|ui| {
        ui.heading(RichText::new(format!("💬 {pet_name}")).color(COL_ACCENT).size(20.0));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let tab = if st.show_diary { bi("💬 Chat", "💬 Chat") } else { bi("📔 Tagebuch", "📔 Diary") };
            if ui.button(tab).clicked() {
                st.show_diary = !st.show_diary;
            }
            let model = crate::local_llm::recommended_qwen_size().label();
            ui.label(RichText::new(format!("{model} · lokal")).color(COL_MUTED).size(12.0));
        });
    });
    ui.add_space(6.0);

    if st.show_diary {
        diary_ui(ui, store, pet_name);
        return;
    }

    // Push-to-talk result arrived?
    let heard = st.heard.lock().unwrap().take();
    if let Some(r) = heard {
        st.listening = false;
        match r {
            Ok(t) if !st.waiting => {
                st.push_user(t.clone());
                actions.push(DialogAction::SendChat(t));
                st.voice_err = None;
            }
            Ok(_) => {}
            Err(e) => st.voice_err = Some(e),
        }
    }

    // Input row pinned to the bottom; history fills the rest.
    let mut send = false;
    egui::TopBottomPanel::bottom("chat_input")
        .frame(egui::Frame::new().inner_margin(Margin::symmetric(0, 8)))
        .show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                let w = ui.available_width() - 140.0;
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
                let mic = if st.listening { "🔴" } else { "🎤" };
                if ui
                    .add_enabled(!st.listening && !st.waiting, egui::Button::new(RichText::new(mic).size(18.0)))
                    .on_hover_text(bi("Sprechen (Push-to-Talk)", "Speak (push-to-talk)"))
                    .clicked()
                {
                    st.listening = true;
                    let slot = st.heard.clone();
                    let ctx2 = ctx.clone();
                    std::thread::spawn(move || {
                        *slot.lock().unwrap() = Some(crate::voice::listen());
                        ctx2.request_repaint();
                    });
                }
            });
            if let Some(e) = &st.voice_err {
                ui.label(RichText::new(e).color(COL_MUTED).size(12.0));
            }
            if st.listening {
                ui.label(RichText::new(bi("🎤 Ich höre zu…", "🎤 Listening…")).color(COL_ACCENT).size(12.0));
            }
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
        .stick_to_bottom(true)
        .show(ui, |ui| {
            let max_w = ui.available_width() * 0.78;
            for (is_user, text, at) in &st.log {
                let shown: String = if *is_user {
                    text.clone()
                } else {
                    let n = (at.elapsed().as_secs_f32() * TYPE_CPS) as usize;
                    if n < text.chars().count() {
                        animating = true;
                    }
                    text.chars().take(n).collect()
                };
                bubble(ui, *is_user, &shown, max_w);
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
                &format!("{pet_name} schreibt nach eurem ersten Chat des Tages einen Eintrag ✍️"),
                &format!("{pet_name} writes an entry after your first chat of the day ✍️"),
            )).color(COL_MUTED));
        }
        for (date, text) in entries {
            ui.label(RichText::new(format!("📅 {date}")).color(COL_ACCENT).strong());
            ui.label(RichText::new(text).color(COL_TEXT));
            ui.add_space(10.0);
        }
    });
}

fn bubble(ui: &mut egui::Ui, is_user: bool, text: &str, max_w: f32) {
    let (fill, fg, layout) = if is_user {
        (COL_ACCENT, Color32::from_rgb(24, 24, 30), Layout::right_to_left(Align::TOP))
    } else {
        (COL_PANEL, COL_TEXT, Layout::left_to_right(Align::TOP))
    };
    ui.with_layout(layout, |ui| {
        egui::Frame::new()
            .fill(fill)
            .corner_radius(CornerRadius::same(14))
            .stroke(Stroke::new(1.0, Color32::from_rgb(66, 70, 84)))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_max_width(max_w);
                ui.label(RichText::new(text).color(fg).size(14.5));
            });
    });
    ui.add_space(6.0);
}

#[cfg(test)]
mod tests {
    use super::*;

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
