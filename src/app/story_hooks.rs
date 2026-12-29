//! Story glue on the desktop: the quiet post signal, the season the player has seen, and the
//! game events only the app can observe (`story::fire`). Runs every 5 s; never opens a scene on
//! its own – it only queues (the player decides in the post).

use super::*;
use crate::story::{self, Story};

/// The envelope means an actual unread letter. The egg and day stories have their own invitations.
pub(crate) fn post_news(store: &MemoryStore, cfg: &Config) -> bool {
    !Story::new(store, story::profile(cfg)).keys_with_prefix("pending_letter:").is_empty()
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

pub(crate) fn evening_card(store: &MemoryStore, cfg: &Config, hour: u32) {
    let st = Story::new(store, story::profile(cfg));
    if hour >= 18 && cfg.get_bool("game.evening_card", false) && st.done("H12") && st.get("dayplayed:D12").is_none() {
        fire_daily(store, cfg, "evening_after_h12");
    }
}

pub(crate) fn snowstorm(store: &MemoryStore, cfg: &Config, theme: ActiveTheme, particles_visible: bool) {
    if particles_visible && theme == ActiveTheme::Winter && !crate::windows::house::indoors(cfg) {
        let snow = crate::season_world::snow::SnowProfile::from_cfg(cfg);
        if snow.storm && snow.density > 0.0 {
            fire_daily(store, cfg, "snowstorm_outdoors");
        }
    }
}

/// A resting ball under the furniture gets a small kick back into reach.
pub(crate) fn free_yarn(store: &MemoryStore, cfg: &Config, center: i32, bottom: i32, objects: impl Iterator<Item = (i32, i32, i32)>) -> bool {
    for (x, width, floor) in objects {
        if (x..x + width).contains(&center) && (bottom - floor).abs() < 30 {
            fire_daily(store, cfg, "toy_stuck");
            return true;
        }
    }
    false
}

pub(crate) fn visits(store: &MemoryStore, cfg: &Config, ts: f64) {
    use crate::game::{goals, pets, Speed, Stage};
    let pets = pets(store);
    let mut home = pets.iter().filter(|p| p.active && !goals::is_away(p, ts));
    if let Some((visitor, _)) = goals::visitor(store, ts) {
        let speed = Speed::from_cfg(cfg);
        let stage = |id| home.clone().find(|p| p.id == id).map(|p| p.stage(speed).0);
        if let (Some(a), Some(b)) = (stage(1), stage(visitor)) {
            if visitor != 1 && ((a.is_adult() && b == Stage::Baby) || (b.is_adult() && a == Stage::Baby)) {
                fire_daily(store, cfg, "adult_meets_baby");
            }
        }
    } else if home.clone().any(|p| p.id == 1) // nobody visits an empty home
        && home.any(|p| p.species == "cat_luna" && p.id != 1)
        && !visit_declined_today(&Story::new(store, story::profile(cfg)))
    {
        fire_daily(store, cfg, "visit_invite");
    }
}

/// The post Porto brings: a waiting letter, one just delivered that he has not brought yet
/// (`porto:letter`, see `Story::open_post`), else a queued day scene. The day's date is part of
/// the key, so a day scene that comes back another day is a new arrival.
fn porto_news(st: &Story) -> Option<String> {
    st.keys_with_prefix("pending_letter:").first().map(|(k, _)| k.clone())
        .or_else(|| st.get("porto:letter").filter(|k| st.get(&format!("claim:porto:{k}")).is_none()))
        .or_else(|| st.queued_days().first().map(|id| format!("queued:{id}:{}", st.get(&format!("dayseen:{id}")).unwrap_or_default())))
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
        let at = (visible && self.bed.visible_enabled && self.post_signal.news).then(|| {
            let k = crate::windows::bed_window::bed_scale(self.bed.x, self.bed.y);
            (self.bed.x + BED_W / 2 + (64.0 * k) as i32, self.bed.y + BED_H - 4)
        });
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

        // SF18 "abgeben": Porto carries the first new post to the cushion edge, once per arrival.
        // Only while the room is on screen and nobody is talking: a claim spent on a hidden or
        // overwritten bubble is lost for good.
        if visible && !bubble.is_visible() && st.get("sf18_ende").as_deref() == Some("abgeben") {
            if let (Some(f), Some(k)) = (room.iter().find(|f| f.kind == "porto"), porto_news(&st)) {
                if st.claim(&format!("porto:{k}")) {
                    let line = crate::dialogs::bi("Porto rollt heran und bringt die neue Post bis an den Rand des Kissens.", "Porto rolls over and carries the new post to the edge of the cushion.");
                    bubble.show_at_piece(line, f.x + crate::windows::furniture::W / 2, f.top() + 20, Some(5.0));
                }
            }
        }

        let now = Local::now();
        evening_card(store, cfg, now.hour());
        if !visible {
            return;
        }
        snowstorm(store, cfg, season_world.active_theme, season_world.collectible_visible() && season_world.particles_enabled);
        visits(store, cfg, now.timestamp() as f64);
        // D08: the yarn ball came to rest under a piece of furniture or the bed.
        // ponytail: horizontal overlap near the floor line, no real collision; enough for a toy.
        if yarn.visible_enabled && !yarn.is_held() && yarn.vx.abs() + yarn.vy.abs() < 1.0 {
            use crate::windows::{furniture, toys::YARN_SIZE};
            let (yx, yb) = (yarn.x as i32 + YARN_SIZE / 2, yarn.y as i32 + YARN_SIZE);
            let objects = room.iter().map(|f| (f.x, furniture::W, f.y + furniture::H))
                .chain(bed.visible_enabled.then_some((bed.x, BED_W, bed.y + BED_H)));
            if free_yarn(store, cfg, yx, yb, objects) {
                yarn.vx = 320.0;
                yarn.vy = -250.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unread_envelope_excludes_egg_and_daily_scenes() {
        let store = crate::game::test_store("unread_envelope");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        let st = Story::new(&store, story::profile(&cfg));
        assert!(!post_news(&store, &cfg));
        st.set("queued:D08", "1");
        assert!(!post_news(&store, &cfg));
        st.set("pending_letter:T06", "1");
        assert!(post_news(&store, &cfg));
        assert_eq!(st.open_post(), ["B06"]);
        assert!(!post_news(&store, &cfg));
    }

    #[test]
    fn porto_brings_letters_then_day_scenes_once_per_day() {
        let store = crate::game::test_store("porto_news");
        let st = Story::new(&store, "main");
        assert_eq!(porto_news(&st), None);
        st.set("queued:D08", "1");
        st.set("dayseen:D08", "2026-12-20");
        assert_eq!(porto_news(&st).as_deref(), Some("queued:D08:2026-12-20"));
        st.set("dayseen:D08", "2026-12-21");
        assert_eq!(porto_news(&st).as_deref(), Some("queued:D08:2026-12-21"), "a new day is a new arrival");
        st.set("pending_letter:T06", "1");
        assert_eq!(porto_news(&st).as_deref(), Some("pending_letter:T06"), "letters first");
        // Letters read before Porto got the job are old news ...
        assert_eq!(st.open_post(), ["B06"]);
        assert_eq!(porto_news(&st).as_deref(), Some("queued:D08:2026-12-21"));
        // ... later ones still reach him when the open post delivers them first, once.
        st.set("sf18_ende", "abgeben");
        st.set("pending_letter:T07", "1");
        assert_eq!(st.open_post(), ["B07"]);
        assert_eq!(porto_news(&st).as_deref(), Some("pending_letter:T07"));
        assert!(st.claim("porto:pending_letter:T07"));
        assert_eq!(porto_news(&st).as_deref(), Some("queued:D08:2026-12-21"));
    }
}
