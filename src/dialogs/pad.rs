//! XInput navigation for the focused dialog, with edge-triggered actions.
use eframe::egui::{Event, Key, Modifiers, RawInput};
#[repr(C)]
#[derive(Default)]
struct State {
    packet: u32,
    buttons: u16,
    triggers: [u8; 2],
    sticks: [i16; 4],
}
#[link(name = "xinput9_1_0")]
extern "system" {
    fn XInputGetState(index: u32, state: *mut State) -> u32;
}

#[derive(Default)]
pub(super) struct Pad {
    last: Option<u16>,
    slot: u32,
    last_poll: Option<std::time::Instant>,
    connected: bool,
}
fn keys(last: Option<u16>, current: u16, raw: &mut RawInput) {
    let Some(previous) = last else { return };
    for (bit, key, shift, ctrl) in [
        (1, Key::Tab, true, false),
        (2, Key::Tab, false, false),
        (4, Key::ArrowLeft, false, false),
        (8, Key::ArrowRight, false, false),
        (0x100, Key::Tab, true, true),
        (0x200, Key::Tab, false, true),
        (0x1000, Key::Enter, false, false),
        (0x2000, Key::Escape, false, false),
    ] {
        if current & !previous & bit == 0 {
            continue;
        }
        let modifiers = Modifiers {
            shift,
            ctrl,
            command: ctrl,
            ..Default::default()
        };
        for pressed in [true, false] {
            raw.events.push(Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            });
        }
    }
}
impl Pad {
    pub fn poll(&mut self, ctx: &eframe::egui::Context, raw: &mut RawInput, enabled: bool) {
        use std::time::{Duration, Instant};
        if !enabled || !raw.focused {
            self.last = None;
            return;
        }
        if !self.connected
            && self
                .last_poll
                .is_some_and(|t| t.elapsed() < Duration::from_secs(2))
        {
            ctx.request_repaint_after(Duration::from_secs(1));
            return;
        }
        let mut state = State::default();
        self.last_poll = Some(Instant::now());
        // SAFETY: State is the C layout of XINPUT_STATE including the two triggers and four axes.
        self.connected = unsafe { XInputGetState(self.slot, &mut state) } == 0;
        if !self.connected {
            self.last = None;
            self.slot = (self.slot + 1) % 4;
        } else {
            keys(self.last, state.buttons, raw);
            self.last = Some(state.buttons);
        }
        ctx.request_repaint_after(Duration::from_millis(if self.connected {
            32
        } else {
            2000
        }));
    }
}

#[test]
fn pad_ignores_held_buttons_on_focus_and_repeat() {
    let mut raw = RawInput::default();
    keys(None, 0x1000, &mut raw);
    keys(Some(0x1000), 0x1000, &mut raw);
    assert!(raw.events.is_empty());
    keys(Some(0), 0x1000, &mut raw);
    assert!(matches!(
        raw.events.as_slice(),
        [
            Event::Key {
                key: Key::Enter,
                pressed: true,
                ..
            },
            Event::Key { pressed: false, .. }
        ]
    ));
    assert_eq!(std::mem::size_of::<State>(), 16);
}
