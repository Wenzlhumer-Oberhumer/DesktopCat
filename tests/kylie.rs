//! Kylie (cat_mochi) must stay pixel-identical to DesktopCat 6.8.0.
//! Reference PNGs come from the v6.8.0 tag: `KYLIE_BLESS=1 cargo test --test kylie` run in a
//! worktree of that tag writes them; never bless on a newer tree.
use desktop_cat::gfx::Canvas;
use desktop_cat::sprites::{compute_pose, draw_character, render_icon, render_preview, PoseContext};
use tiny_skia::Pixmap;

const ID: &str = "cat_mochi";

/// Full-body animated pose as PetWindow draws it at scale 1: 24 px padding, optional mirror.
fn pose(key: &str, t: f32, flip: bool) -> Pixmap {
    let mut pm = Pixmap::new(208, 208).unwrap();
    let mut c = Canvas::new(&mut pm);
    c.translate(24.0, 24.0);
    if flip {
        c.translate(160.0, 0.0);
        c.scale(-1.0, 1.0);
    }
    let mut p = compute_pose(&PoseContext {
        key,
        t,
        age: t,
        look: (0.0, 0.0),
        hop: 0.0,
        squash: 0.0,
        hearts_age: None,
        happy: false,
        speaking: false,
        wave_angle: None,
        petting_glow: 0.0,
    });
    draw_character(&mut c, &mut p, ID);
    drop(c);
    pm
}

#[test]
fn original_kylie_without_accessories() {
    let mut cases: Vec<(String, Pixmap)> = vec![
        ("tray".into(), render_icon(32, ID)),
        ("menu".into(), render_icon(88, ID)),
        ("portrait".into(), render_preview(180, ID, "", 0.0)),
    ];
    for (key, t, flip) in [
        ("idle", 0.0, false),
        ("idle", 2.35, false),
        ("walk_right", 0.4, false),
        ("walk_left", 0.4, true),
        ("sleep", 1.7, false),
        ("working", 1.1, false),
        ("groom", 0.9, false),
        ("dance", 0.6, false),
        ("sad", 0.5, false),
    ] {
        cases.push((format!("pose_{key}_{}", (t * 100.0) as u32), pose(key, t, flip)));
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kylie");
    let bless = std::env::var_os("KYLIE_BLESS").is_some();
    for (name, image) in cases {
        let path = dir.join(format!("{name}.png"));
        if bless {
            image.save_png(&path).unwrap();
            continue;
        }
        let reference = Pixmap::load_png(&path).unwrap_or_else(|_| panic!("missing reference {name}"));
        assert_eq!((image.width(), image.height()), (reference.width(), reference.height()), "{name} size");
        // PNG unpremultiplies RGB. Allow one level of rounding on the trip back.
        let differences = image
            .data()
            .iter()
            .zip(reference.data())
            .filter(|(a, b)| a.abs_diff(**b) > 1)
            .count();
        assert_eq!(differences, 0, "Kylie changed in {name}");
    }
}
