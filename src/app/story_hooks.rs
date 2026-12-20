//! Story glue on the desktop: the quiet post signal, the season the player has seen, and the
//! game events only the app can observe (`story::fire`). Runs every 5 s; never opens a scene on
//! its own – it only queues (the player decides in the post).

use super::*;
use crate::story::{self, Story};

/// Something waits in the post: a letter, a day scene, or the egg on a fresh profile.
pub(crate) fn post_news(store: &MemoryStore, cfg: &Config) -> bool {
    let st = Story::new(store, story::profile(cfg));
    st.has_news() || egg_waiting(&st)
}

/// The first chapter has neither been played nor skipped.
fn egg_waiting(st: &Story) -> bool {
    !st.started("H01") && !st.done("H01") && st.get("intro_skipped").is_none()
}

/// Fires `name` at most once per calendar day (an edge, not a level: `fire` writes SQLite).
fn fire_daily(store: &MemoryStore, cfg: &Config, name: &str) {
    let st = Story::new(store, story::profile(cfg));
    let today = Local::now().format("%Y-%m-%d").to_string();
    let key = format!("evday:{name}");
    if st.get(&key).as_deref() != Some(today.as_str()) {
        st.set(&key, &today);
        story::fire(store, cfg, name);
    }
}

/// Luna asks to visit at most once a day, and never again on a day she was told "Heute nicht".
fn visit_declined_today(st: &Story) -> bool {
    st.get("visit_no").as_deref() == Some(Local::now().format("%Y-%m-%d").to_string().as_str())
}

impl App {
    pub(super) fn tick_story(&mut self) {
        if self.seasons_only || self.smoke_test || self.last_story_t.elapsed() < Duration::from_secs(5) {
            return;
        }
        self.last_story_t = Instant::now();
        let fullscreen = self.cat_fullscreen_hidden || self.bed_fullscreen_hidden;
        let App { cfg, store, pet, bed, yarn, room, season_world, post_signal, .. } = self;
        let st = Story::new(store, story::profile(cfg));

        // The season the desktop is showing counts as "seen" (S1–S7 unlock).
        let season = format!("season:{:?}", season_world.active_theme);
        if st.get(&season).is_none() {
            st.set(&season, "1");
        }

        let shows_cat = season_world.mode.shows_cat();
        let hidden = crate::game::hidden_until(cfg) > 0.0;
        let visible = shows_cat && !fullscreen && !hidden;

        crate::windows::house::arrive_story_pieces(cfg, store);

        // Signal next to the bed (where the yellow door is), else at the pet's feet; hidden with
        // everything else.
        let anchor = if bed.visible_enabled {
            (bed.x + BED_W - 6, bed.y + BED_H - 4)
        } else {
            let w = pet.physics.window_size();
            (pet.physics.x.round() as i32 + w - 10, pet.physics.y.round() as i32 + w)
        };
        let at = (visible && post_news(store, cfg)).then_some(anchor);
        post_signal.set(at);

        let now = Local::now();
        // D12: the first evening after the finale, once per day.
        if now.hour() >= 18 && st.done("H12") {
            fire_daily(store, cfg, "evening_after_h12");
        }
        // D09: a blizzard while the pet is outdoors.
        if visible && season_world.active_theme == ActiveTheme::Winter && !crate::windows::house::indoors(cfg) && crate::season_world::snow::SnowProfile::from_cfg(cfg).storm {
            fire_daily(store, cfg, "snowstorm_outdoors");
        }
        // D11: an adult and a baby on screen together (Kylie plus the two companions shown).
        let speed = crate::game::Speed::from_cfg(cfg);
        let ts = now.timestamp() as f64;
        let pets = crate::game::pets(store);
        let shown: Vec<crate::game::Stage> = pets
            .iter()
            .filter(|p| p.id == 1 || (p.active && !crate::game::goals::is_away(p, ts)))
            .take(3)
            .map(|p| p.stage(speed).0)
            .collect();
        if visible && shown.iter().any(|s| s.is_adult()) && shown.iter().any(|s| *s == crate::game::Stage::Baby) {
            fire_daily(store, cfg, "adult_meets_baby");
        }
        // D08: the yarn ball came to rest under a piece of furniture or the bed.
        if visible && yarn.visible_enabled && yarn.vx.abs() + yarn.vy.abs() < 1.0 {
            use crate::windows::{furniture, toys::YARN_SIZE};
            let (yx, yb) = (yarn.x as i32 + YARN_SIZE / 2, yarn.y as i32 + YARN_SIZE);
            let under = |x: i32, w: i32, bottom: i32| (x..x + w).contains(&yx) && (yb - bottom).abs() < 30;
            let stuck = room.iter().any(|f| under(f.x, furniture::W, f.y + furniture::H)) || (bed.visible_enabled && under(bed.x, BED_W, bed.y + BED_H));
            if stuck {
                fire_daily(store, cfg, "toy_stuck");
            }
        }
        // D07: Luna (adopted, not the main pet, not visiting) asks to come by – once a day, never
        // on a declined day. Accepting happens only by a click in the post.
        let luna = pets.iter().find(|p| p.species == "cat_luna" && p.id != 1);
        let visiting = crate::game::goals::visitor(store, ts).is_some();
        if visible && luna.is_some() && !visiting && !visit_declined_today(&st) {
            fire_daily(store, cfg, "visit_invite");
        }
    }
}
