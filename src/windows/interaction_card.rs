use std::time::{Duration, Instant};

use tiny_skia::{Color, Pixmap};

use crate::gfx::layered_window::{
    monitor_for_point, CursorShape, LayeredWindow, WinEvent, WinEventKind,
};
use crate::gfx::text::{wrap_text, FontStyle};
use crate::gfx::{Brush, Canvas, Pen, RectF};
use crate::windows::floating_card::{
    accent_pink, draw_card_chrome, draw_input_field, place_floating_card, text_muted, text_white,
    ButtonRect, TextInputState, ARROW_H, CARD_M,
};
use crate::windows::WindowAction;

pub const ICARD_W: i32 = 380;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionKind {
    Question,
    Recall,
    Reaction,
    Custom,
}

impl InteractionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Question => "question",
            Self::Recall => "recall",
            Self::Reaction => "reaction",
            Self::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone)]
pub struct InteractionCardData {
    pub kind: InteractionKind,
    pub badge_label: String,
    pub question_key: String,
    pub prompt_text: String,
    pub placeholder: String,
    pub send_label: String,
    pub pause_label: String,
}

pub struct InteractionCard {
    pub win: LayeredWindow,
    pub data: Option<InteractionCardData>,
    pub input: TextInputState,
    pub anchor: (i32, i32),
    expires_at: Option<Instant>,
    send_btn: ButtonRect,
    pause_btn: ButtonRect,
    close_btn: ButtonRect,
    win_h: i32,
    dirty: bool,
    last_render: Instant,
    scale: f32,
}

impl InteractionCard {
    pub fn new(always_on_top: bool) -> Self {
        let win = LayeredWindow::new("DesktopCatInteraction", always_on_top, false, false);
        win.set_cursor(CursorShape::Hand);
        Self {
            win,
            data: None,
            input: TextInputState::new(280),
            anchor: (500, 500),
            expires_at: None,
            send_btn: ButtonRect::new(0.0, 0.0, 0.0, 0.0),
            pause_btn: ButtonRect::new(0.0, 0.0, 0.0, 0.0),
            close_btn: ButtonRect::new(0.0, 0.0, 0.0, 0.0),
            win_h: 210,
            dirty: false,
            last_render: Instant::now(),
            scale: 1.0,
        }
    }

    pub fn is_visible(&self) -> bool {
        self.data.is_some()
    }

    pub fn set_topmost(&mut self, topmost: bool) {
        self.win.set_topmost(topmost);
    }

    pub fn show(&mut self, data: InteractionCardData, anchor_x: i32, anchor_y: i32) {
        self.data = Some(data);
        self.input.clear();
        self.anchor = (anchor_x, anchor_y);
        self.expires_at = Some(Instant::now() + Duration::from_secs(90));
        self.dirty = false;
        self.win.show();
        self.render();
    }

    pub fn hide(&mut self) {
        if self.data.is_some() {
            self.data = None;
            self.expires_at = None;
            self.win.hide();
        }
    }

    pub fn handle_event(&mut self, ev: &WinEvent, actions: &mut Vec<WindowAction>) {
        if ev.hwnd != self.win.id() || self.data.is_none() {
            return;
        }
        if let WinEventKind::LeftDown { x, y, .. } = ev.kind {
            let lx = x as f32 / self.scale;
            let ly = y as f32 / self.scale;
            if !self.close_btn.contains(lx, ly)
                && !self.pause_btn.contains(lx, ly)
                && !self.send_btn.contains(lx, ly)
            {
                self.win.force_foreground();
                self.expires_at = Some(Instant::now() + Duration::from_secs(90));
            }
        }
        if let WinEventKind::LeftUp { x, y, .. } = ev.kind {
            let lx = x as f32 / self.scale;
            let ly = y as f32 / self.scale;
            if self.close_btn.contains(lx, ly) {
                self.hide();
                actions.push(WindowAction::DismissInteraction);
                return;
            }
            if self.pause_btn.contains(lx, ly) {
                self.hide();
                actions.push(WindowAction::PauseInteractions1h);
                return;
            }
            if self.send_btn.contains(lx, ly) {
                self.submit(actions);
                return;
            }
        }

        // The pause button for the keyboard.
        if matches!(ev.kind, WinEventKind::KeyDown { vk: 0x50, ctrl: true, .. }) {
            self.hide();
            actions.push(WindowAction::PauseInteractions1h);
            return;
        }
        let (submit, changed) = self.input.handle_event(ev);
        if let Some(true) = submit {
            self.submit(actions);
            return;
        }
        if let Some(false) = submit {
            self.hide();
            actions.push(WindowAction::DismissInteraction);
            return;
        }
        if changed {
            self.expires_at = Some(Instant::now() + Duration::from_secs(90));
            self.dirty = true;
        }
    }

    fn submit(&mut self, actions: &mut Vec<WindowAction>) {
        let answer = self.input.text.trim().to_string();
        if answer.is_empty() {
            return;
        }
        if let Some(d) = self.data.take() {
            self.expires_at = None;
            self.win.hide();
            actions.push(WindowAction::SubmitInteraction {
                kind: d.kind,
                question_key: d.question_key,
                question_text: d.prompt_text,
                answer,
            });
        }
    }

    pub fn tick(&mut self, actions: &mut Vec<WindowAction>) {
        if self.data.is_none() {
            return;
        }
        if let Some(exp) = self.expires_at {
            if Instant::now() >= exp {
                self.hide();
                actions.push(WindowAction::DismissInteraction);
                return;
            }
        }
        let dt = self.last_render.elapsed().as_secs_f32().clamp(0.0, 0.2);
        if self.input.tick_blink(dt) || self.dirty {
            self.dirty = false;
            self.last_render = Instant::now();
            self.render();
        }
    }

    pub fn render(&mut self) {
        let Some(data) = &self.data else {
            return;
        };
        let inner_w = ICARD_W as f32 - CARD_M * 2.0 - 28.0;
        let lines = wrap_text(FontStyle::Regular, 14.0, &data.prompt_text, inner_w);
        let prompt_h = (lines.len().max(1) as f32 * 20.0).max(24.0);
        self.win_h = (CARD_M * 2.0 + ARROW_H + 34.0 + prompt_h + 106.0).ceil() as i32;

        let mon = monitor_for_point(self.anchor.0, self.anchor.1);
        // HiDPI: draw in logical units, window in physical pixels (crisp & readable on 4K).
        let k = mon.text_scale();
        self.scale = k;
        let pw = (ICARD_W as f32 * k).round() as i32;
        let ph = (self.win_h as f32 * k).round() as i32;
        let place = place_floating_card(self.anchor.0, self.anchor.1, pw, ph, mon.work, true);

        let Some(mut pm) = Pixmap::new(pw as u32, ph as u32) else {
            return;
        };
        let body = draw_card_chrome(
            &mut pm,
            ICARD_W as f32,
            self.win_h as f32,
            place.arrow_on_top,
            place.arrow_local_x / k,
            true,
        );
        let mut c = Canvas::new(&mut pm);
        c.scale(k, k);

        let badge_col = match data.kind {
            InteractionKind::Question => accent_pink(),
            InteractionKind::Recall => Color::from_rgba8(130, 212, 255, 255),
            InteractionKind::Reaction => Color::from_rgba8(255, 206, 120, 255),
            InteractionKind::Custom => Color::from_rgba8(178, 240, 178, 255),
        };
        c.draw_rounded_rect(
            RectF::new(body.x + 14.0, body.y + 12.0, 8.0, 8.0),
            4.0,
            4.0,
            Some(&Brush::Solid(badge_col)),
            None,
        );
        c.draw_text_baseline(
            FontStyle::Bold,
            11.5,
            &data.badge_label,
            body.x + 28.0,
            body.y + 20.0,
            badge_col,
        );

        self.close_btn = ButtonRect::new(body.x + body.w - 32.0, body.y + 8.0, 22.0, 22.0);
        c.draw_rounded_rect(
            self.close_btn.rect(),
            6.0,
            6.0,
            Some(&Brush::Solid(Color::from_rgba8(64, 68, 78, 180))),
            None,
        );
        c.draw_text_baseline(
            FontStyle::Bold,
            12.0,
            "×",
            self.close_btn.x + 7.0,
            self.close_btn.y + 15.0,
            text_muted(),
        );

        let mut ty = body.y + 44.0;
        for line in &lines {
            c.draw_text_baseline(FontStyle::Regular, 14.0, line, body.x + 14.0, ty, text_white());
            ty += 20.0;
        }

        let input_y = ty + 4.0;
        let field = RectF::new(body.x + 14.0, input_y, body.w - 28.0, 36.0);
        draw_input_field(&mut c, field, &self.input, &data.placeholder, 13.0);

        let btn_y = input_y + 46.0;
        self.pause_btn = ButtonRect::new(body.x + 14.0, btn_y, 126.0, 30.0);
        c.draw_rounded_rect(
            self.pause_btn.rect(),
            8.0,
            8.0,
            Some(&Brush::Solid(Color::from_rgba8(60, 64, 74, 210))),
            Some(Pen::round(Color::from_rgba8(90, 96, 110, 180), 1.0)),
        );
        c.draw_text_baseline(
            FontStyle::Regular,
            11.5,
            &data.pause_label,
            self.pause_btn.x + 12.0,
            self.pause_btn.y + 19.0,
            text_muted(),
        );

        self.send_btn = ButtonRect::new(body.x + body.w - 118.0, btn_y, 104.0, 30.0);
        c.draw_rounded_rect(
            self.send_btn.rect(),
            8.0,
            8.0,
            Some(&Brush::Solid(accent_pink())),
            None,
        );
        c.draw_text_baseline(
            FontStyle::Bold,
            12.0,
            &data.send_label,
            self.send_btn.x + 18.0,
            self.send_btn.y + 19.0,
            Color::from_rgba8(24, 24, 30, 255),
        );

        self.win.present(&pm, place.win_x, place.win_y, 1.0);
    }
}
