use tiny_skia::{Color, Pixmap};

use crate::gfx::layered_window::{
    monitor_for_point, CursorShape, LayeredWindow, WinEvent, WinEventKind,
};
use crate::gfx::text::{wrap_text, FontStyle};
use crate::gfx::{Brush, Canvas, Pen, RectF};
use crate::windows::floating_card::{
    accent_pink, draw_card_chrome, place_floating_card, text_muted, text_white, ButtonRect,
};
use crate::windows::WindowAction;

pub const UPD_W: i32 = 360;
pub const UPD_H: i32 = 230;

#[derive(Debug, Clone)]
pub struct UpdatePromptInfo {
    pub title: String,
    pub body: String,
    pub install_label: String,
    pub later_label: String,
    pub downloading_label: String,
}

pub struct UpdatePrompt {
    pub win: LayeredWindow,
    pub visible: bool,
    pub info: Option<UpdatePromptInfo>,
    pub progress: Option<f32>,
    anchor: (i32, i32),
    install_btn: ButtonRect,
    later_btn: ButtonRect,
    scale: f32,
}

impl UpdatePrompt {
    pub fn new(always_on_top: bool) -> Self {
        let win = LayeredWindow::new("DesktopCatUpdatePrompt", always_on_top, false, true);
        win.set_cursor(CursorShape::Hand);
        Self {
            win,
            visible: false,
            info: None,
            progress: None,
            anchor: (500, 500),
            install_btn: ButtonRect::new(0.0, 0.0, 0.0, 0.0),
            later_btn: ButtonRect::new(0.0, 0.0, 0.0, 0.0),
            scale: 1.0,
        }
    }

    pub fn set_topmost(&mut self, topmost: bool) {
        self.win.set_topmost(topmost);
    }

    pub fn show(&mut self, info: UpdatePromptInfo, anchor_x: i32, anchor_y: i32) {
        self.info = Some(info);
        self.progress = None;
        self.anchor = (anchor_x, anchor_y);
        self.visible = true;
        self.win.show();
        self.render();
    }

    pub fn set_progress(&mut self, fraction: f32) {
        self.progress = Some(fraction.clamp(0.0, 1.0));
        if self.visible {
            self.render();
        }
    }

    pub fn hide(&mut self) {
        if self.visible {
            self.visible = false;
            self.info = None;
            self.progress = None;
            self.win.hide();
        }
    }

    pub fn handle_event(&mut self, ev: &WinEvent, actions: &mut Vec<WindowAction>) {
        if ev.hwnd != self.win.id() || !self.visible {
            return;
        }
        let button = |b: &ButtonRect| (((b.x + 2.0) * self.scale) as i32, ((b.y + 2.0) * self.scale) as i32);
        let at = match ev.kind {
            WinEventKind::LeftUp { x, y, .. } => Some((x, y)),
            WinEventKind::KeyDown { vk: 0x0D, .. } => Some(button(&self.install_btn)),
            WinEventKind::KeyDown { vk: 0x1B, .. } => Some(button(&self.later_btn)),
            _ => None,
        };
        if let Some((x, y)) = at {
            let lx = x as f32 / self.scale;
            let ly = y as f32 / self.scale;
            if self.later_btn.contains(lx, ly) {
                self.hide();
                actions.push(WindowAction::UpdateLater);
            } else if self.progress.is_none() && self.install_btn.contains(lx, ly) {
                self.progress = Some(0.0);
                self.render();
                actions.push(WindowAction::InstallUpdateNow);
            }
        }
    }

    pub fn render(&mut self) {
        let Some(info) = &self.info else {
            return;
        };
        let mon = monitor_for_point(self.anchor.0, self.anchor.1);
        let k = mon.text_scale();
        self.scale = k;
        let (pw, ph) = ((UPD_W as f32 * k).round() as i32, (UPD_H as f32 * k).round() as i32);
        let place = place_floating_card(self.anchor.0, self.anchor.1, pw, ph, mon.work, true);
        let Some(mut pm) = Pixmap::new(pw as u32, ph as u32) else {
            return;
        };
        let body = draw_card_chrome(
            &mut pm,
            UPD_W as f32,
            UPD_H as f32,
            place.arrow_on_top,
            place.arrow_local_x / k,
            false,
        );
        let mut c = Canvas::new(&mut pm);
        c.scale(k, k);

        c.draw_text_baseline(
            FontStyle::Bold,
            15.0,
            &info.title,
            body.x + 16.0,
            body.y + 28.0,
            accent_pink(),
        );

        let lines = wrap_text(FontStyle::Regular, 13.0, &info.body, body.w - 32.0);
        let mut ty = body.y + 54.0;
        for line in lines.iter().take(4) {
            c.draw_text_baseline(FontStyle::Regular, 13.0, line, body.x + 16.0, ty, text_white());
            ty += 18.5;
        }

        if let Some(p) = self.progress {
            let bar = RectF::new(body.x + 16.0, body.y + body.h - 46.0, body.w - 32.0, 10.0);
            c.draw_rounded_rect(
                bar,
                5.0,
                5.0,
                Some(&Brush::Solid(Color::from_rgba8(24, 26, 32, 240))),
                None,
            );
            c.draw_rounded_rect(
                RectF::new(bar.x, bar.y, (bar.w * p).max(6.0), bar.h),
                5.0,
                5.0,
                Some(&Brush::Solid(accent_pink())),
                None,
            );
            c.draw_text_baseline(
                FontStyle::Regular,
                12.0,
                &format!("{} {:.0}%", info.downloading_label, p * 100.0),
                body.x + 16.0,
                bar.y - 8.0,
                text_muted(),
            );
        } else {
            let by = body.y + body.h - 46.0;
            self.later_btn = ButtonRect::new(body.x + 16.0, by, 106.0, 32.0);
            c.draw_rounded_rect(
                self.later_btn.rect(),
                8.0,
                8.0,
                Some(&Brush::Solid(Color::from_rgba8(62, 66, 78, 220))),
                Some(Pen::round(Color::from_rgba8(95, 100, 115, 200), 1.0)),
            );
            c.draw_text_baseline(
                FontStyle::Regular,
                12.5,
                &info.later_label,
                self.later_btn.x + 18.0,
                self.later_btn.y + 20.5,
                text_muted(),
            );

            self.install_btn = ButtonRect::new(body.x + body.w - 178.0, by, 162.0, 32.0);
            c.draw_rounded_rect(
                self.install_btn.rect(),
                8.0,
                8.0,
                Some(&Brush::Solid(accent_pink())),
                None,
            );
            c.draw_text_baseline(
                FontStyle::Bold,
                12.5,
                &info.install_label,
                self.install_btn.x + 16.0,
                self.install_btn.y + 20.5,
                Color::from_rgba8(24, 24, 30, 255),
            );
        }

        self.win.present(&pm, place.win_x, place.win_y, 1.0);
    }
}
