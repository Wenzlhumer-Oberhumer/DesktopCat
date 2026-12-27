use std::time::{Duration, Instant};

use tiny_skia::{Color, Pixmap};
use unicode_segmentation::UnicodeSegmentation;

use crate::gfx::layered_window::{
    monitor_for_point, CursorShape, LayeredWindow, WinEvent, WinEventKind,
};
use crate::gfx::text::{wrap_ranges, FontStyle};
use crate::gfx::{Brush, Canvas, Pen, RectF};
use crate::windows::floating_card::{
    accent_pink, draw_card_chrome, draw_input_field, place_floating_card, text_white,
    TextInputState, ARROW_H, CARD_M,
};
use crate::windows::WindowAction;

pub const BUBBLE_W: i32 = 330;
pub const INPUT_W: i32 = 390;
pub const INPUT_H: i32 = 88;
/// Logical → physical pixels for a monitor DPI scale.
fn phys(v: i32, k: f32) -> i32 {
    (v as f32 * k).round() as i32
}

const FADE_IN_SECS: f32 = 0.160;
const FADE_OUT_SECS: f32 = 0.250;

pub fn bubble_alpha_curve(elapsed_secs: f32, remaining_secs: f32) -> f32 {
    let fi_t = (elapsed_secs / FADE_IN_SECS).clamp(0.0, 1.0);
    // Smooth cubic ease-out for responsive fade-in
    let fade_in = 1.0 - (1.0 - fi_t).powi(3);

    let fo_t = (remaining_secs / FADE_OUT_SECS).clamp(0.0, 1.0);
    // Smoothstep ease for gentle fade-out in last 250ms
    let fade_out = fo_t * fo_t * (3.0 - 2.0 * fo_t);

    fade_in.min(fade_out).clamp(0.0, 1.0)
}

const TYPE_CPS: f32 = 38.0;

fn visible_end(text: &str, budget: usize) -> usize {
    text.grapheme_indices(true).nth(budget).map_or(text.len(), |(i, _)| i)
}

pub struct SpeechBubble {
    pub win: LayeredWindow,
    pub text: String,
    pub visible_until: Option<Instant>,
    pub anchor: (i32, i32),
    shown_at: Option<Instant>,
    last_alpha: f32,
    win_w: i32,
    win_h: i32,
    dirty: bool,
    /// Shown at a furniture piece: stays there instead of following Kylie's head.
    pinned: bool,
}

impl SpeechBubble {
    pub fn new(always_on_top: bool) -> Self {
        let win = LayeredWindow::new("DesktopCatBubble", always_on_top, false, true);
        win.set_cursor(CursorShape::Hand);
        Self {
            win,
            text: String::new(),
            visible_until: None,
            anchor: (500, 500),
            shown_at: None,
            last_alpha: 0.0,
            win_w: BUBBLE_W,
            win_h: 120,
            dirty: false,
            pinned: false,
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible_until.map(|u| Instant::now() < u).unwrap_or(false)
    }

    pub fn set_topmost(&mut self, topmost: bool) {
        self.win.set_topmost(topmost);
    }

    fn current_alpha(&self, now: Instant) -> f32 {
        let Some(until) = self.visible_until else {
            return 0.0;
        };
        if now >= until {
            return 0.0;
        }
        let elapsed = self
            .shown_at
            .map(|s| now.saturating_duration_since(s).as_secs_f32())
            .unwrap_or(FADE_IN_SECS);
        let remaining = until.saturating_duration_since(now).as_secs_f32();
        bubble_alpha_curve(elapsed, remaining)
    }

    pub fn show(&mut self, text: &str, anchor_x: i32, anchor_y: i32, duration_secs: Option<f32>) {
        self.pinned = false;
        self.text = text.trim().to_string();
        if self.text.is_empty() {
            self.hide();
            return;
        }
        let count = self.text.graphemes(true).count() as f32;
        let secs = duration_secs.unwrap_or_else(|| (5.5 + count * 0.055).clamp(6.0, 15.0))
            + count / TYPE_CPS;
        let now = Instant::now();
        self.anchor = (anchor_x, anchor_y);
        self.shown_at = Some(now);
        self.visible_until = Some(now + Duration::from_secs_f32(secs));
        self.last_alpha = 0.0;
        self.dirty = true;
        self.win.show();
        self.render();
    }

    /// A line spoken by a furniture piece (Porto, the press): anchored there, not at Kylie.
    pub fn show_at_piece(&mut self, text: &str, anchor_x: i32, anchor_y: i32, duration_secs: Option<f32>) {
        self.show(text, anchor_x, anchor_y, duration_secs);
        self.pinned = self.is_visible();
    }

    /// Replace the text of a visible bubble without restarting the typewriter (streaming).
    pub fn update_text(&mut self, text: &str) {
        if !self.is_visible() {
            return;
        }
        self.pinned = false; // Kylie's streamed reply took over a piece's line: back to her head
        self.text = text.trim().to_string();
        self.dirty = true;
    }

    /// Keep the bubble until typing is done plus `read_secs`.
    pub fn finish_in_secs(&mut self, read_secs: f32) {
        let left = self.text.graphemes(true).count().saturating_sub(self.revealed_chars()) as f32 / TYPE_CPS;
        self.visible_until = Some(Instant::now() + Duration::from_secs_f32(left + read_secs));
    }

    pub fn update_anchor(&mut self, anchor_x: i32, anchor_y: i32) {
        if !self.pinned && self.is_visible()
            && ((self.anchor.0 - anchor_x).abs() > 2 || (self.anchor.1 - anchor_y).abs() > 2)
        {
            self.anchor = (anchor_x, anchor_y);
            self.dirty = true;
        }
    }

    /// Typewriter reveal in whole grapheme clusters, including joined emoji.
    fn revealed_chars(&self) -> usize {
        let t = self.shown_at.map(|s| s.elapsed().as_secs_f32()).unwrap_or(99.0);
        (t * TYPE_CPS) as usize
    }

    pub fn is_typing(&self) -> bool {
        self.is_visible() && self.revealed_chars() < self.text.graphemes(true).count()
    }

    pub fn hide(&mut self) {
        self.pinned = false;
        self.visible_until = None;
        self.shown_at = None;
        self.last_alpha = 0.0;
        self.win.hide();
    }

    pub fn handle_event(&mut self, ev: &WinEvent, actions: &mut Vec<WindowAction>) {
        if ev.hwnd != self.win.id() {
            return;
        }
        if matches!(ev.kind, WinEventKind::LeftUp { .. } | WinEventKind::RightUp { .. }) {
            self.hide();
            actions.push(WindowAction::DismissSpeech);
        }
    }

    pub fn tick(&mut self) {
        if let Some(until) = self.visible_until {
            let now = Instant::now();
            if now >= until {
                self.hide();
                return;
            }
            let alpha = self.current_alpha(now);
            if self.dirty || self.is_typing() || (alpha - self.last_alpha).abs() >= 0.018 {
                self.dirty = false;
                self.render();
            }
        }
    }

    pub fn render(&mut self) {
        if !self.is_visible() {
            return;
        }
        let alpha = self.current_alpha(Instant::now());
        self.last_alpha = alpha;

        let inner_w = BUBBLE_W as f32 - CARD_M * 2.0 - 28.0;
        // Layout uses the full text so the bubble doesn't grow while typing.
        let lines = wrap_ranges(FontStyle::Regular, 14.0, &self.text, inner_w);
        let end = visible_end(&self.text, self.revealed_chars());
        // Request one last frame when typing finishes, even at constant alpha.
        self.dirty = end < self.text.len();
        let line_h = 20.0;
        let text_h = (lines.len().max(1) as f32 * line_h).max(24.0);
        self.win_w = BUBBLE_W;
        self.win_h = (CARD_M * 2.0 + ARROW_H + text_h + 26.0).ceil() as i32;

        let mon = monitor_for_point(self.anchor.0, self.anchor.1);
        let k = mon.text_scale();
        let (pw, ph) = (phys(self.win_w, k), phys(self.win_h, k));
        let place = place_floating_card(self.anchor.0, self.anchor.1, pw, ph, mon.work, true);

        let Some(mut pm) = Pixmap::new(pw as u32, ph as u32) else {
            return;
        };
        let body = draw_card_chrome(
            &mut pm,
            self.win_w as f32,
            self.win_h as f32,
            place.arrow_on_top,
            place.arrow_local_x / k,
            true,
        );

        let mut c = Canvas::new(&mut pm);
        c.scale(k, k);
        c.draw_rounded_rect(
            RectF::new(body.x + 10.0, body.y + 12.0, 3.0, (body.h - 24.0).max(10.0)),
            1.5,
            1.5,
            Some(&Brush::Solid(accent_pink())),
            None,
        );

        let mut y = body.y + 26.0;
        for line in &lines {
            if line.start >= end {
                break;
            }
            let shown = self.text[line.start..line.end.min(end)].trim_end();
            c.draw_text_baseline(
                FontStyle::Regular,
                14.0,
                shown,
                body.x + 20.0,
                y,
                text_white(),
            );
            y += line_h;
        }

        self.win.present(&pm, place.win_x, place.win_y, alpha);
    }
}

pub struct InputBar {
    pub win: LayeredWindow,
    pub input: TextInputState,
    pub visible: bool,
    pub placeholder: String,
    pub anchor: (i32, i32),
    last_render: Instant,
    dirty: bool,
    scale: f32,
}

impl InputBar {
    pub fn new(always_on_top: bool) -> Self {
        let win = LayeredWindow::new("DesktopCatInputBar", always_on_top, false, false);
        win.set_cursor(CursorShape::IBeam);
        Self {
            win,
            input: TextInputState::new(220),
            visible: false,
            placeholder: "Frag Kylie etwas...".to_string(),
            anchor: (500, 500),
            last_render: Instant::now(),
            dirty: false,
            scale: 1.0,
        }
    }

    pub fn set_topmost(&mut self, topmost: bool) {
        self.win.set_topmost(topmost);
    }

    pub fn open(&mut self, anchor_x: i32, anchor_y: i32, placeholder: &str) {
        self.anchor = (anchor_x, anchor_y);
        self.placeholder = placeholder.to_string();
        self.input.clear();
        self.visible = true;
        self.dirty = false;
        self.win.show();
        self.render();
        self.win.force_foreground();
    }

    pub fn hide(&mut self) {
        if self.visible {
            self.visible = false;
            self.win.hide();
        }
    }

    pub fn handle_event(&mut self, ev: &WinEvent, actions: &mut Vec<WindowAction>) {
        if ev.hwnd != self.win.id() || !self.visible {
            return;
        }
        match ev.kind {
            WinEventKind::KillFocus => {
                self.hide();
                return;
            }
            WinEventKind::LeftUp { x, y, .. } => {
                // Window is physical px; hit-test in logical units.
                let (x, y) = ((x as f32 / self.scale) as i32, (y as f32 / self.scale) as i32);
                let send_x0 = INPUT_W as f32 - CARD_M - 46.0;
                if x as f32 >= send_x0 && y >= 14 && y <= INPUT_H - 14 {
                    let msg = self.input.text.trim().to_string();
                    self.hide();
                    if !msg.is_empty() {
                        actions.push(WindowAction::SendChat(msg));
                    }
                }
                return;
            }
            _ => {}
        }

        let (submit, changed) = self.input.handle_event(ev);
        if let Some(true) = submit {
            let msg = self.input.text.trim().to_string();
            self.hide();
            if !msg.is_empty() {
                actions.push(WindowAction::SendChat(msg));
            }
            return;
        }
        if let Some(false) = submit {
            self.hide();
            return;
        }
        if changed {
            self.dirty = true;
        }
    }

    pub fn tick(&mut self) {
        if !self.visible {
            return;
        }
        let dt = self.last_render.elapsed().as_secs_f32().clamp(0.0, 0.2);
        if self.input.tick_blink(dt) || self.dirty {
            self.dirty = false;
            self.last_render = Instant::now();
            self.render();
        }
    }

    pub fn render(&mut self) {
        if !self.visible {
            return;
        }
        let mon = monitor_for_point(self.anchor.0, self.anchor.1);
        let k = mon.text_scale();
        self.scale = k;
        let (pw, ph) = (phys(INPUT_W, k), phys(INPUT_H, k));
        let place = place_floating_card(self.anchor.0, self.anchor.1, pw, ph, mon.work, true);

        let Some(mut pm) = Pixmap::new(pw as u32, ph as u32) else {
            return;
        };
        let body = draw_card_chrome(
            &mut pm,
            INPUT_W as f32,
            INPUT_H as f32,
            place.arrow_on_top,
            place.arrow_local_x / k,
            true,
        );

        let mut c = Canvas::new(&mut pm);
        c.scale(k, k);
        let field_rect = RectF::new(body.x + 8.0, body.y + 8.0, body.w - 58.0, body.h - 16.0);
        draw_input_field(&mut c, field_rect, &self.input, &self.placeholder, 14.0);

        let btn = RectF::new(body.x + body.w - 44.0, body.y + 8.0, 36.0, body.h - 16.0);
        c.draw_rounded_rect(
            btn,
            10.0,
            10.0,
            Some(&Brush::Solid(accent_pink())),
            Some(Pen::round(Color::from_rgba8(255, 190, 212, 220), 1.0)),
        );
        c.draw_text_baseline(
            FontStyle::Bold,
            14.0,
            "→",
            btn.x + 12.0,
            btn.y + btn.h * 0.5 + 5.0,
            Color::from_rgba8(28, 28, 34, 255),
        );

        self.win.present(&pm, place.win_x, place.win_y, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speech_bubble_fade_in_and_fade_out_curve() {
        assert!((bubble_alpha_curve(0.0, 5.0) - 0.0).abs() < 1e-4);
        let mid_in = bubble_alpha_curve(0.08, 5.0);
        assert!(mid_in > 0.5 && mid_in < 1.0);
        assert!((bubble_alpha_curve(0.20, 5.0) - 1.0).abs() < 1e-4);
        let mid_out = bubble_alpha_curve(4.0, 0.125);
        assert!(mid_out > 0.3 && mid_out < 0.7);
        assert!((bubble_alpha_curve(4.0, 0.0) - 0.0).abs() < 1e-4);
    }

    #[test]
    fn a_line_at_a_piece_stays_there_until_the_next_show() {
        let mut b = SpeechBubble::new(false);
        b.show_at_piece("Wuff!", 100, 100, Some(5.0));
        b.update_anchor(400, 400);
        assert_eq!(b.anchor, (100, 100));
        b.update_text("Mrrp …");
        b.update_anchor(300, 300);
        assert_eq!(b.anchor, (300, 300), "a streamed reply is Kylie's, not Porto's");
        b.show_at_piece("Wuff!", 100, 100, Some(5.0));
        b.show("Mrrp!", 100, 100, Some(5.0));
        b.update_anchor(400, 400);
        assert_eq!(b.anchor, (400, 400), "Kylie's own lines still follow her");
    }

    #[test]
    fn typewriter_reveals_whole_emoji() {
        let text = "❄️🐈‍⬛👍🏽!";
        for (budget, expected) in ["", "❄️", "❄️🐈‍⬛", "❄️🐈‍⬛👍🏽", text].into_iter().enumerate() {
            assert_eq!(&text[..visible_end(text, budget)], expected);
        }
    }
}
