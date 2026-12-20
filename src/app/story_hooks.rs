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
        if self.seasons_only || self.smoke_test {
            return;
        }
        let fullscreen = self.cat_fullscreen_hidden || self.bed_fullscreen_hidden;
        let visible = self.season_world.mode.shows_cat() && !fullscreen && crate::game::hidden_until(&self.cfg) <= 0.0;
        // Every frame: the door beside the bed (where the yellow door is) follows a dragged bed
        // and is gone at once with fullscreen or "hide everything". No bed, no door: the menu
        // still says "Post · neu".
        let at = (visible && self.bed.visible_enabled && self.post_signal.news).then_some((self.bed.x + BED_W - 6, self.bed.y + BED_H - 4));
        self.post_signal.set(at);
        if self.last_story_t.elapsed() < Duration::from_secs(5) {
            return;
        }
        self.last_story_t = Instant::now();
        let App { cfg, store, bed, yarn, room, season_world, post_signal, bubble, .. } = self;
        let st = Story::new(store, story::profile(cfg));

        // The season the desktop is showing counts as "seen" (S1–S7 unlock).
        let season = format!("season:{:?}", season_world.active_theme);
        if st.get(&season).is_none() {
            st.set(&season, "1");
        }

        crate::windows::house::arrive_story_pieces(cfg, store);
        post_signal.news = post_news(store, cfg);

        // SF18 "abgeben": Porto carries the first new post to the cushion edge, once per letter.
        if st.get("sf18_ende").as_deref() == Some("abgeben") {
            if let (Some(f), Some((k, _))) = (room.iter().find(|f| f.kind == "porto"), st.keys_with_prefix("pending_letter:").first()) {
                if st.claim(&format!("porto:{k}")) {
                    let line = crate::dialogs::bi("Porto rollt heran und bringt die neue Post bis an den Rand des Kissens.", "Porto rolls over and carries the new post to the edge of the cushion.");
                    bubble.show(line, f.x + crate::windows::furniture::W / 2, f.y + 20, Some(5.0));
                }
            }
        }

        let now = Local::now();
        // D12: the first evening after the finale, until it was played once.
        // ponytail: no opt-in for recurring evening rituals; add the setting if they are wanted.
        if now.hour() >= 18 && st.done("H12") && st.get("dayplayed:D12").is_none() {
            fire_daily(store, cfg, "evening_after_h12");
        }
        // D09: a blizzard while the pet is outdoors.
        if visible && season_world.active_theme == ActiveTheme::Winter && !crate::windows::house::indoors(cfg) && crate::season_world::snow::SnowProfile::from_cfg(cfg).storm {
            fire_daily(store, cfg, "snowstorm_outdoors");
        }
        // D11: after a confirmed visit, the visitor and the host are one adult and one baby.
        let speed = crate::game::Speed::from_cfg(cfg);
        let ts = now.timestamp() as f64;
        let pets = crate::game::pets(store);
        let stage = |id: i64| pets.iter().find(|p| p.id == id).map(|p| p.stage(speed).0);
        if let Some((vid, _)) = crate::game::goals::visitor(store, ts) {
            if let (Some(a), Some(b)) = (stage(1), stage(vid)) {
                use crate::game::Stage::Baby;
                if visible && vid != 1 && ((a.is_adult() && b == Baby) || (b.is_adult() && a == Baby)) {
                    fire_daily(store, cfg, "adult_meets_baby");
                }
            }
        }
        // D08: the yarn ball came to rest under a piece of furniture or the bed.
        // ponytail: horizontal overlap near the floor line, no real collision; enough for a toy.
        if visible && yarn.visible_enabled && !yarn.is_held() && yarn.vx.abs() + yarn.vy.abs() < 1.0 {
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
        // ponytail: only Luna asks (D07 is her scene); other companions' invitations need content.
        let luna = pets.iter().find(|p| p.species == "cat_luna" && p.id != 1);
        let visiting = crate::game::goals::visitor(store, ts).is_some();
        if visible && luna.is_some() && !visiting && !visit_declined_today(&st) {
            fire_daily(store, cfg, "visit_invite");
        }
    }
}
