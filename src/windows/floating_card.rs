use tiny_skia::{Color, Pixmap};
use unicode_segmentation::UnicodeSegmentation;

use crate::gfx::layered_window::{clipboard_get_text, WinEvent, WinEventKind};
use crate::gfx::text::{measure_text, FontStyle};
use crate::gfx::{Brush, Canvas, CurvePath, Pen, RectF};

pub const CARD_M: f32 = 18.0;
pub const ARROW_H: f32 = 11.0;
pub const CARD_RADIUS: f32 = 18.0;

#[inline]
pub fn bg_top() -> Color { tok(crate::theme::PANEL, 248) }
#[inline]
pub fn bg_bot() -> Color { tok(crate::theme::BG, 248) }
#[inline]
pub fn border_col() -> Color { tok(crate::theme::BORDER, 220) }
#[inline]
pub fn accent_pink() -> Color { tok(crate::theme::ACCENT, 255) }
#[inline]
pub fn text_white() -> Color { tok(crate::theme::TEXT, 255) }
#[inline]
pub fn text_muted() -> Color { tok(crate::theme::MUTED, 255) }
#[inline]
pub fn input_bg() -> Color { tok(crate::theme::INPUT, 240) }
#[inline]
pub fn input_border() -> Color { tok(crate::theme::BORDER, 255) }

fn tok(c: crate::theme::Rgb, a: u8) -> Color {
    Color::from_rgba8(c.0, c.1, c.2, a)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardPlacement {
    pub win_x: i32,
    pub win_y: i32,
    pub arrow_on_top: bool,
    pub arrow_local_x: f32,
}

pub fn place_floating_card(
    anchor_x: i32,
    anchor_y: i32,
    card_w: i32,
    card_h: i32,
    work: (i32, i32, i32, i32),
    prefer_above: bool,
) -> CardPlacement {
    let (work_x, work_y, work_w, work_h) = work;
    let min_x = work_x + 8;
    let max_x = (work_x + work_w - card_w - 8).max(min_x);
    let ideal_x = anchor_x - card_w / 2;
    let win_x = ideal_x.clamp(min_x, max_x);

    let above_y = anchor_y - card_h + (CARD_M as i32 / 2);
    let below_y = anchor_y + 24;

    let arrow_on_top = if prefer_above {
        above_y < work_y + 8
    } else {
        below_y + card_h <= work_y + work_h - 8
    };

    let raw_y = if arrow_on_top { below_y } else { above_y };
    let min_y = work_y + 8;
    let max_y = (work_y + work_h - card_h - 8).max(min_y);
    let win_y = raw_y.clamp(min_y, max_y);

    let arrow_local_x = ((anchor_x - win_x) as f32).clamp(
        CARD_M + CARD_RADIUS + 14.0,
        (card_w as f32) - CARD_M - CARD_RADIUS - 14.0,
    );

    CardPlacement {
        win_x,
        win_y,
        arrow_on_top,
        arrow_local_x,
    }
}

pub fn draw_card_chrome(
    pm: &mut Pixmap,
    card_w: f32,
    card_h: f32,
    arrow_on_top: bool,
    arrow_local_x: f32,
    draw_arrow: bool,
) -> RectF {
    // card_w/card_h are logical; a larger pixmap means HiDPI → draw scaled (returned rect stays logical).
    let k = pm.width() as f32 / card_w.max(1.0);
    let mut c = Canvas::new(pm);
    if (k - 1.0).abs() > 0.01 {
        c.scale(k, k);
    }
    let body_y = if draw_arrow && arrow_on_top {
        CARD_M + ARROW_H
    } else {
        CARD_M
    };
    let body_w = (card_w - CARD_M * 2.0).max(40.0);
    let body_h = (card_h - CARD_M * 2.0 - if draw_arrow { ARROW_H } else { 0.0 }).max(32.0);
    let body = RectF::new(CARD_M, body_y, body_w, body_h);

    for i in (1..=17).rev() {
        let frac = i as f32 / 17.0;
        let alpha = ((1.0 - frac).powf(2.1) * 26.0).round().clamp(1.0, 28.0) as u8;
        let spread = frac * 14.0;
        let y_off = frac * 5.0;
        let sr = RectF::new(
            body.x - spread * 0.55,
            body.y - spread * 0.35 + y_off,
            body.w + spread * 1.1,
            body.h + spread * 0.85,
        );
        c.draw_rounded_rect(
            sr,
            CARD_RADIUS + spread * 0.35,
            CARD_RADIUS + spread * 0.35,
            Some(&Brush::Solid(Color::from_rgba8(8, 10, 14, alpha))),
            None,
        );
    }

    let mut p = CurvePath::new();
    let x0 = body.x;
    let y0 = body.y;
    let x1 = body.x + body.w;
    let y1 = body.y + body.h;
    let r = CARD_RADIUS.min(body.w * 0.4).min(body.h * 0.4);
    let ax = arrow_local_x.clamp(x0 + r + 12.0, x1 - r - 12.0);

    p.move_to(x0 + r, y0);
    if draw_arrow && arrow_on_top {
        p.line_to(ax - 10.0, y0);
        p.cubic_to(ax - 5.0, y0 - 1.0, ax - 3.0, y0 - ARROW_H, ax, y0 - ARROW_H);
        p.cubic_to(ax + 3.0, y0 - ARROW_H, ax + 5.0, y0 - 1.0, ax + 10.0, y0);
    }
    p.line_to(x1 - r, y0);
    p.quad_to(x1, y0, x1, y0 + r);
    p.line_to(x1, y1 - r);
    p.quad_to(x1, y1, x1 - r, y1);
    if draw_arrow && !arrow_on_top {
        p.line_to(ax + 10.0, y1);
        p.cubic_to(ax + 5.0, y1 + 1.0, ax + 3.0, y1 + ARROW_H, ax, y1 + ARROW_H);
        p.cubic_to(ax - 3.0, y1 + ARROW_H, ax - 5.0, y1 + 1.0, ax - 10.0, y1);
    }
    p.line_to(x0 + r, y1);
    p.quad_to(x0, y1, x0, y1 - r);
    p.line_to(x0, y0 + r);
    p.quad_to(x0, y0, x0 + r, y0);
    p.close();

    let grad = Brush::Linear {
        x0: body.x,
        y0: body.y,
        x1: body.x,
        y1: body.y + body.h,
        stops: vec![(0.0, bg_top()), (1.0, bg_bot())],
    };
    c.draw_path(&p, Some(&grad), Some(Pen::round(border_col(), 1.1)));

    body
}

#[derive(Debug, Clone)]
pub struct TextInputState {
    pub text: String,
    pub max_chars: usize,
    /// Cursor positions count whole graphemes, even when WM_CHAR delivers them in pieces.
    pub cursor_char: usize,
    pub select_all: bool,
    pub cursor_visible: bool,
    pub blink_elapsed: f32,
}

impl TextInputState {
    pub fn new(max_chars: usize) -> Self {
        Self {
            text: String::new(),
            max_chars,
            cursor_char: 0,
            select_all: false,
            cursor_visible: true,
            blink_elapsed: 0.0,
        }
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor_char = 0;
        self.select_all = false;
        self.cursor_visible = true;
        self.blink_elapsed = 0.0;
    }

    pub fn char_len(&self) -> usize {
        self.text.graphemes(true).count()
    }

    pub fn clamp_cursor(&mut self) {
        let len = self.char_len();
        if self.cursor_char > len {
            self.cursor_char = len;
        }
    }

    pub fn byte_index_for_char(&self, char_idx: usize) -> usize {
        self.text
            .grapheme_indices(true)
            .nth(char_idx)
            .map(|(b, _)| b)
            .unwrap_or(self.text.len())
    }

    fn reset_blink(&mut self) {
        self.cursor_visible = true;
        self.blink_elapsed = 0.0;
    }

    pub fn tick_blink(&mut self, dt: f32) -> bool {
        self.blink_elapsed += dt;
        if self.blink_elapsed >= 0.52 {
            self.blink_elapsed = 0.0;
            self.cursor_visible = !self.cursor_visible;
            true
        } else {
            false
        }
    }

    pub fn move_left(&mut self) -> bool {
        self.clamp_cursor();
        let prev = (self.cursor_char, self.select_all);
        if self.select_all {
            self.select_all = false;
            self.cursor_char = 0;
        } else {
            self.cursor_char = self.cursor_char.saturating_sub(1);
        }
        self.reset_blink();
        (self.cursor_char, self.select_all) != prev
    }

    pub fn move_right(&mut self) -> bool {
        self.clamp_cursor();
        let len = self.char_len();
        let prev = (self.cursor_char, self.select_all);
        if self.select_all {
            self.select_all = false;
            self.cursor_char = len;
        } else {
            self.cursor_char = (self.cursor_char + 1).min(len);
        }
        self.reset_blink();
        (self.cursor_char, self.select_all) != prev
    }

    pub fn move_home(&mut self) -> bool {
        self.clamp_cursor();
        let prev = (self.cursor_char, self.select_all);
        self.select_all = false;
        self.cursor_char = 0;
        self.reset_blink();
        (self.cursor_char, self.select_all) != prev
    }

    pub fn move_end(&mut self) -> bool {
        self.clamp_cursor();
        let len = self.char_len();
        let prev = (self.cursor_char, self.select_all);
        self.select_all = false;
        self.cursor_char = len;
        self.reset_blink();
        (self.cursor_char, self.select_all) != prev
    }

    pub fn select_all_text(&mut self) -> bool {
        if self.text.is_empty() {
            return false;
        }
        let changed = !self.select_all || self.cursor_char != self.char_len();
        self.select_all = true;
        self.cursor_char = self.char_len();
        self.reset_blink();
        changed
    }

    pub fn backspace(&mut self) -> bool {
        self.clamp_cursor();
        if self.select_all && !self.text.is_empty() {
            self.clear();
            return true;
        }
        self.select_all = false;
        if self.cursor_char == 0 {
            return false;
        }
        let start = self.byte_index_for_char(self.cursor_char - 1);
        let end = self.byte_index_for_char(self.cursor_char);
        self.text.replace_range(start..end, "");
        self.cursor_char -= 1;
        self.reset_blink();
        true
    }

    pub fn delete_forward(&mut self) -> bool {
        self.clamp_cursor();
        if self.select_all && !self.text.is_empty() {
            self.clear();
            return true;
        }
        self.select_all = false;
        let len = self.char_len();
        if self.cursor_char >= len {
            return false;
        }
        let start = self.byte_index_for_char(self.cursor_char);
        let end = self.byte_index_for_char(self.cursor_char + 1);
        self.text.replace_range(start..end, "");
        self.reset_blink();
        true
    }

    pub fn delete_word_backward(&mut self) -> bool {
        self.clamp_cursor();
        if self.select_all && !self.text.is_empty() {
            self.clear();
            return true;
        }
        self.select_all = false;
        if self.cursor_char == 0 {
            return false;
        }
        let chars: Vec<_> = self.text.graphemes(true).take(self.cursor_char).collect();
        let mut new_pos = chars.len();
        while new_pos > 0 && chars[new_pos - 1].trim().is_empty() {
            new_pos -= 1;
        }
        while new_pos > 0 && !chars[new_pos - 1].trim().is_empty() {
            new_pos -= 1;
        }
        let start = self.byte_index_for_char(new_pos);
        let end = self.byte_index_for_char(self.cursor_char);
        self.text.replace_range(start..end, "");
        self.cursor_char = new_pos;
        self.reset_blink();
        true
    }

    pub fn handle_event(&mut self, ev: &WinEvent) -> (Option<bool>, bool) {
        match ev.kind {
            WinEventKind::KeyDown { vk, ctrl, .. } => match vk {
                0x0D => return (Some(true), false),
                0x1B => return (Some(false), false),
                0x08 if ctrl => {
                    return (None, self.delete_word_backward());
                }
                0x08 => {
                    return (None, self.backspace());
                }
                0x2E => {
                    // VK_DELETE
                    return (None, self.delete_forward());
                }
                0x25 => {
                    // VK_LEFT
                    return (None, self.move_left());
                }
                0x27 => {
                    // VK_RIGHT
                    return (None, self.move_right());
                }
                0x24 => {
                    // VK_HOME
                    return (None, self.move_home());
                }
                0x23 => {
                    // VK_END
                    return (None, self.move_end());
                }
                0x41 if ctrl => {
                    // Ctrl+A
                    return (None, self.select_all_text());
                }
                0x56 if ctrl => {
                    // Ctrl+V
                    if let Some(clip) = clipboard_get_text() {
                        let before = (self.text.clone(), self.cursor_char, self.select_all);
                        self.push_str(&clip);
                        self.reset_blink();
                        let changed = (self.text.as_str(), self.cursor_char, self.select_all)
                            != (before.0.as_str(), before.1, before.2);
                        return (None, changed);
                    }
                }
                _ => {}
            },
            WinEventKind::Char { ch } => {
                if !ch.is_control() {
                    let before_len = self.text.len();
                    let was_sel = self.select_all;
                    self.push_char(ch);
                    self.reset_blink();
                    return (None, was_sel || self.text.len() != before_len);
                }
            }
            _ => {}
        }
        (None, false)
    }

    pub fn push_char(&mut self, ch: char) {
        self.push_str(ch.encode_utf8(&mut [0; 4]));
    }

    pub fn push_str(&mut self, s: &str) {
        if self.select_all {
            self.text.clear();
            self.cursor_char = 0;
            self.select_all = false;
        }
        self.clamp_cursor();
        let mut at = self.byte_index_for_char(self.cursor_char);
        // Preserve the character limit, but never cut a pasted cluster in half.
        let mut left = self.max_chars.saturating_sub(self.text.chars().count());
        for cluster in s.graphemes(true) {
            if cluster.chars().any(char::is_control) {
                continue;
            }
            let len = cluster.chars().count();
            if len > left {
                break;
            }
            self.text.insert_str(at, cluster);
            at += cluster.len();
            left -= len;
        }
        self.cursor_char = self.text[..at].graphemes(true).count();
    }
}

pub fn compute_horizontal_scroll(cursor_px: f32, total_w: f32, inner_w: f32) -> f32 {
    if total_w <= inner_w || inner_w <= 1.0 {
        return 0.0;
    }
    let margin = (inner_w * 0.12).clamp(8.0, 20.0);
    if cursor_px <= inner_w - margin {
        0.0
    } else {
        let max_scroll = (total_w - inner_w + 8.0).max(0.0);
        (cursor_px - (inner_w - margin)).clamp(0.0, max_scroll)
    }
}

pub fn draw_input_field(
    c: &mut Canvas,
    rect: RectF,
    input: &TextInputState,
    placeholder: &str,
    font_px: f32,
) {
    c.draw_rounded_rect(
        rect,
        10.0,
        10.0,
        Some(&Brush::Solid(input_bg())),
        Some(Pen::round(input_border(), 1.0)),
    );

    let pad_x = 12.0;
    let inner_w = (rect.w - pad_x * 2.0).max(20.0);
    let text_y = rect.y + rect.h * 0.5 + font_px * 0.34;

    let mut clip = CurvePath::new();
    clip.add_rounded_rect(
        RectF::new(
            rect.x + pad_x - 2.0,
            rect.y + 2.0,
            inner_w + 4.0,
            (rect.h - 4.0).max(8.0),
        ),
        4.0,
        4.0,
    );
    c.save();
    c.set_clip_path(&clip);

    if input.text.is_empty() {
        c.draw_text_baseline(
            FontStyle::Regular,
            font_px,
            placeholder,
            rect.x + pad_x,
            text_y,
            Color::from_rgba8(130, 136, 150, 220),
        );
        if input.cursor_visible {
            c.draw_rect(
                RectF::new(
                    rect.x + pad_x + 1.0,
                    rect.y + 8.0,
                    1.8,
                    (rect.h - 16.0).max(8.0),
                ),
                Some(&Brush::Solid(accent_pink())),
                None,
            );
        }
    } else {
        let clamped_cursor = input.cursor_char.min(input.char_len());
        let cursor_byte = input.byte_index_for_char(clamped_cursor);
        let (total_w, _) = measure_text(FontStyle::Regular, font_px, &input.text);
        let (cursor_px, _) =
            measure_text(FontStyle::Regular, font_px, &input.text[..cursor_byte]);
        let scroll_x = compute_horizontal_scroll(cursor_px, total_w, inner_w);
        let draw_x = rect.x + pad_x - scroll_x;

        if input.select_all {
            c.draw_rounded_rect(
                RectF::new(
                    draw_x - 1.0,
                    rect.y + 6.0,
                    total_w + 2.0,
                    (rect.h - 12.0).max(8.0),
                ),
                4.0,
                4.0,
                Some(&Brush::Solid(Color::from_rgba8(255, 143, 177, 78))),
                None,
            );
        }

        c.draw_text_baseline(
            FontStyle::Regular,
            font_px,
            &input.text,
            draw_x,
            text_y,
            text_white(),
        );

        if input.cursor_visible {
            let cx = (draw_x + cursor_px + 1.0)
                .clamp(rect.x + pad_x, rect.x + rect.w - pad_x + 1.0);
            c.draw_rect(
                RectF::new(cx, rect.y + 8.0, 1.8, (rect.h - 16.0).max(8.0)),
                Some(&Brush::Solid(accent_pink())),
                None,
            );
        }
    }

    c.restore();
}

#[derive(Debug, Clone, Copy)]
pub struct ButtonRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl ButtonRect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }

    pub fn rect(self) -> RectF {
        RectF::new(self.x, self.y, self.w, self.h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key_ev(vk: u16, ctrl: bool) -> WinEvent {
        WinEvent {
            hwnd: 1,
            kind: WinEventKind::KeyDown {
                vk,
                ctrl,
                shift: false,
            },
        }
    }

    fn char_ev(ch: char) -> WinEvent {
        WinEvent {
            hwnd: 1,
            kind: WinEventKind::Char { ch },
        }
    }

    #[test]
    fn editing_keeps_emoji_clusters_whole() {
        let mut inp = TextInputState::new(32);
        inp.push_str("❄️!");
        inp.move_left();
        for ch in "🐈‍⬛".chars() {
            inp.handle_event(&char_ev(ch));
        }
        assert_eq!(inp.text, "❄️🐈‍⬛!");
        assert_eq!(inp.cursor_char, 2);
        inp.backspace();
        assert_eq!(inp.text, "❄️!");
        inp.move_left();
        inp.delete_forward();
        assert_eq!(inp.text, "!");
    }

    #[test]
    fn cursor_movement_and_mid_string_editing_utf8() {
        let mut inp = TextInputState::new(32);
        inp.push_str("Mäu🐾");
        assert_eq!(inp.cursor_char, 4);

        // Move left twice -> between 'ä' and 'u'
        assert_eq!(inp.handle_event(&key_ev(0x25, false)), (None, true));
        assert_eq!(inp.handle_event(&key_ev(0x25, false)), (None, true));
        assert_eq!(inp.cursor_char, 2);

        // Insert character at cursor
        assert_eq!(inp.handle_event(&char_ev('i')), (None, true));
        assert_eq!(inp.text, "Mäiu🐾");
        assert_eq!(inp.cursor_char, 3);

        // Home and End
        assert_eq!(inp.handle_event(&key_ev(0x24, false)), (None, true));
        assert_eq!(inp.cursor_char, 0);
        // Left at 0 is clamped
        assert_eq!(inp.handle_event(&key_ev(0x25, false)), (None, false));
        assert_eq!(inp.cursor_char, 0);

        assert_eq!(inp.handle_event(&key_ev(0x23, false)), (None, true));
        assert_eq!(inp.cursor_char, 5);
        // Right at end is clamped
        assert_eq!(inp.handle_event(&key_ev(0x27, false)), (None, false));
        assert_eq!(inp.cursor_char, 5);
    }

    #[test]
    fn backspace_and_delete_at_cursor() {
        let mut inp = TextInputState::new(32);
        inp.push_str("Hallo");
        // Move left twice -> "Hal|lo" (cursor=3)
        inp.move_left();
        inp.move_left();
        assert_eq!(inp.cursor_char, 3);

        // VK_DELETE deletes 'l' at index 3 -> "Halo", cursor stays 3
        assert_eq!(inp.handle_event(&key_ev(0x2E, false)), (None, true));
        assert_eq!(inp.text, "Halo");
        assert_eq!(inp.cursor_char, 3);

        // Backspace deletes 'l' at index 2 -> "Hao", cursor becomes 2
        assert_eq!(inp.handle_event(&key_ev(0x08, false)), (None, true));
        assert_eq!(inp.text, "Hao");
        assert_eq!(inp.cursor_char, 2);

        // Move to end, VK_DELETE does nothing
        inp.move_end();
        assert_eq!(inp.handle_event(&key_ev(0x2E, false)), (None, false));
        assert_eq!(inp.text, "Hao");
    }

    #[test]
    fn ctrl_backspace_deletes_previous_word() {
        let mut inp = TextInputState::new(64);
        inp.push_str("Hallo liebe   Kylie  ");
        // Delete trailing spaces + "Kylie"
        assert_eq!(inp.handle_event(&key_ev(0x08, true)), (None, true));
        assert_eq!(inp.text, "Hallo liebe   ");
        // Delete spaces + "liebe"
        assert_eq!(inp.handle_event(&key_ev(0x08, true)), (None, true));
        assert_eq!(inp.text, "Hallo ");
        // Delete space + "Hallo"
        assert_eq!(inp.handle_event(&key_ev(0x08, true)), (None, true));
        assert_eq!(inp.text, "");
        assert_eq!(inp.cursor_char, 0);
        // At start does nothing
        assert_eq!(inp.handle_event(&key_ev(0x08, true)), (None, false));
    }

    #[test]
    fn ctrl_a_select_all_and_clear_on_type_or_delete() {
        let mut inp = TextInputState::new(32);
        inp.push_str("Alter Text");
        assert_eq!(inp.handle_event(&key_ev(0x41, true)), (None, true));
        assert!(inp.select_all);

        // Typing replaces entire selection
        assert_eq!(inp.handle_event(&char_ev('N')), (None, true));
        assert_eq!(inp.text, "N");
        assert_eq!(inp.cursor_char, 1);
        assert!(!inp.select_all);

        // Select all + Delete clears
        inp.push_str("eu");
        inp.select_all_text();
        assert_eq!(inp.handle_event(&key_ev(0x2E, false)), (None, true));
        assert_eq!(inp.text, "");
        assert_eq!(inp.cursor_char, 0);
        assert!(!inp.select_all);
    }

    #[test]
    fn max_chars_and_cursor_clamping() {
        let mut inp = TextInputState::new(5);
        inp.push_str("123456789");
        assert_eq!(inp.text, "12345");
        assert_eq!(inp.cursor_char, 5);
        inp.cursor_char = 99;
        inp.clamp_cursor();
        assert_eq!(inp.cursor_char, 5);

        // Horizontal scroll stays 0 when text fits, scrolls when cursor passes inner_w
        assert_eq!(compute_horizontal_scroll(80.0, 120.0, 200.0), 0.0);
        assert!(compute_horizontal_scroll(260.0, 300.0, 200.0) > 50.0);
        assert_eq!(compute_horizontal_scroll(10.0, 300.0, 200.0), 0.0);
    }
}
