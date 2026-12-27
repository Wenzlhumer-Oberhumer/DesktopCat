pub mod bed_window;
pub mod collectible;
pub mod desk_card;
pub mod dream;
pub mod floating_card;
pub mod furniture;
pub mod furniture_art;
pub mod house;
pub mod interaction_card;
pub mod minigames;
pub mod pet_window;
pub mod photobooth;
pub mod post_signal;
pub mod speech_bubble;
pub mod sticky_notes;
pub mod review_art;
pub mod stage;
pub mod toy_icon;
pub mod toys;
pub mod update_prompt;
pub mod village_art;

pub use bed_window::BedWindow;
pub use interaction_card::{InteractionCard, InteractionCardData, InteractionKind};
pub use pet_window::{PetPhysics, PetState, PetWindow};
pub use photobooth::{compose_polaroid, compute_photo_crop, save_polaroid, PhotoFlashOverlay};
pub use speech_bubble::{InputBar, SpeechBubble};
pub use toys::{LaserPointerWindow, YarnBallWindow};
pub use update_prompt::UpdatePrompt;

#[derive(Debug, Clone)]
pub enum WindowAction {
    OpenContextMenu { screen_x: i32, screen_y: i32 },
    Petted,
    ClickedCat,
    DoubleClickedCat,
    ScaleChanged(f32),
    MovedCat(i32, i32),
    SaveBedPos(i32, i32),
    ClickedBed,
    YarnKicked,
    LaserPounced,
    LaserFinished,
    /// Held and shaken hard.
    Shaken,
    /// Hurled across the screen.
    Thrown,
    SendChat(String),
    SubmitInteraction {
        kind: InteractionKind,
        question_key: String,
        question_text: String,
        answer: String,
    },
    PauseInteractions1h,
    DismissInteraction,
    InstallUpdateNow,
    UpdateLater,
    DismissSpeech,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::layered_window::MonitorRect;
    use crate::windows::bed_window::BedWindow;
    use crate::windows::floating_card::place_floating_card;

    #[test]
    fn pet_throw_physics_bounces_and_settles() {
        let mon = MonitorRect {
            full: (0, 0, 1920, 1080),
            work: (0, 0, 1920, 1040),
            is_primary: true,
        };
        let mut p = PetPhysics::new(400.0, 200.0, 1.0);
        p.state = PetState::Falling;
        p.vx = 1800.0;
        p.vy = -600.0;

        let (xmin, xmax) = PetPhysics::x_bounds(&[mon], &mon, false, 1.0);
        let gy = PetPhysics::ground_y(&mon, 1.0);
        assert_eq!(gy, 1040.0 - 172.0);

        let mut bounced = false;
        for _ in 0..400 {
            if p.state != PetState::Falling {
                break;
            }
            if p.step_falling(0.016, xmin, xmax, -24.0, gy) {
                bounced = true;
            }
        }
        assert!(bounced);
        assert_eq!(p.state, PetState::Idle);
        assert!((p.y - gy).abs() < 1.0);
    }

    #[test]
    fn bed_dock_math_matches_v5_spec() {
        assert_eq!(BedWindow::dock_position_for(100, 900, 1.0, 1.0), (66, 811));
        assert_eq!(BedWindow::dock_position_for(100, 900, 1.5, 1.0), (14, 725));
        // On a large screen Kylie and her bed grow together: she still lies on the cushion.
        assert_eq!(BedWindow::dock_position_for(100, 900, 1.5, 1.5), (14, 721));
        assert_eq!(crate::windows::furniture::grown((100, 900), (140, 90), 1.5), (65, 855));
        assert_eq!(crate::windows::furniture::grown((100, 900), (140, 90), 1.0), (100, 900));
    }

    #[test]
    fn floating_card_flips_when_near_top_and_clamps_to_screen() {
        let work = (0, 0, 1920, 1040);
        let p_top = place_floating_card(20, 40, 330, 120, work, true);
        assert!(p_top.arrow_on_top, "near top edge should flip arrow to top");
        assert!(p_top.win_x >= 8);
        assert!(p_top.win_y >= 8);

        let p_mid = place_floating_card(900, 600, 330, 120, work, true);
        assert!(!p_mid.arrow_on_top, "mid screen should keep arrow on bottom");
        assert!(p_mid.win_x + 330 <= 1920 - 8);
    }

    #[test]
    fn photo_crop_and_polaroid_png_generation() {
        let mon = MonitorRect {
            full: (0, 0, 1920, 1080),
            work: (0, 0, 1920, 1040),
            is_primary: true,
        };
        let (x, y, w, h) = compute_photo_crop(100, 800, 208, 208, &mon);
        assert!(x >= 0 && y >= 0 && x + w <= 1920 && y + h <= 1080);

        let mut cap = tiny_skia::Pixmap::new(64, 48).unwrap();
        cap.fill(tiny_skia::Color::from_rgba8(120, 180, 220, 255));
        let pm = compose_polaroid(&cap, "Kylie sagt Miau!", "14.12.2026", 2.5)
            .expect("polaroid pixmap");
        assert!(pm.width() >= 972);
        let png = pm.encode_png().expect("encode polaroid png");
        assert!(&png[..8] == b"\x89PNG\r\n\x1a\n");
    }
}
