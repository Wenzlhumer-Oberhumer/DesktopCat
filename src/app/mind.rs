//! Kylie thinks along: feeds `agent` with what is going on, shows what it decides, works next to
//! the player during a focus session and leads the stretching.

use super::*;
use crate::agent::{self, Kind, Nudge};
use crate::dialogs::bi;
use crate::game::goals;
use crate::planner;

/// (pose, seconds, German, English)
const STRETCH: [(PetState, f32, &str, &str); 6] = [
    (PetState::Sit, 9.0, "🧘 Setz dich gerade hin. Tief einatmen … und langsam aus.", "🧘 Sit up straight. Breathe in deeply … and slowly out."),
    (PetState::Yawn, 11.0, "Jetzt die Arme ganz weit nach oben. Streeeck dich!", "Now arms way up high. Streeetch!"),
    (PetState::Sit, 11.0, "Schultern kreisen. Fünfmal nach hinten.", "Roll your shoulders. Five times backwards."),
    (PetState::Sit, 11.0, "Kopf sanft nach links … und nach rechts.", "Head gently to the left … and to the right."),
    (PetState::Idle, 14.0, "Schau aus dem Fenster, ganz weit weg. Ruh deine Augen aus.", "Look out of the window, far away. Rest your eyes."),
    (PetState::Dance, 7.0, "Und einmal alles ausschütteln! Das tat gut. 🐾", "And shake it all out! That felt good. 🐾"),
];

pub(super) struct Mind {
    looked: Instant,
    decided: Instant,
    thought: Instant,
    synced: Option<Instant>,
    /// Timestamps: at the PC since, last seen.
    active_since: i64,
    seen: i64,
    /// A focus session is running: no chatter, no questions.
    pub(super) focusing: bool,
    stretch: Option<(usize, Instant)>,
}

/// Minutes without a real break. Five minutes away, or a sleeping PC, start over.
fn active(since: &mut i64, seen: &mut i64, now: i64, idle: i64) -> i64 {
    if idle >= 300 || now - *seen >= 300 || now < *seen {
        *since = now;
    }
    *seen = now;
    (now - *since) / 60
}

impl Mind {
    pub(super) fn new() -> Self {
        let now = Local::now().timestamp();
        Self { looked: Instant::now(), decided: Instant::now(), thought: crate::ago(Duration::from_secs(24 * 3600)), synced: None, active_since: now, seen: now, focusing: false, stretch: None }
    }

    pub(super) fn start_stretch(&mut self) {
        self.stretch = Some((0, Instant::now()));
    }
}

/// "Dehnen", "Streck dich mit mir", "stretch with me".
pub(super) fn wants_stretch(msg: &str) -> bool {
    let low = msg.trim().trim_end_matches(['!', '.', '?']).to_lowercase();
    ["dehnen", "strecken", "stretch", "streck dich", "streck dich mit mir", "dehn dich mit mir", "wollen wir uns strecken", "wollen wir uns dehnen", "stretch with me", "let's stretch"].contains(&low.as_str())
}

/// Her own thought may only be plain words: no tags, no lists, not too long.
fn plain_thought(raw: &str) -> Option<String> {
    let text = crate::context::extract_tools(raw).0;
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ").trim_matches('"').to_string();
    (!text.is_empty() && text.chars().count() <= 240 && !text.contains("http")).then_some(text)
}

impl App {
    pub(super) fn tick_mind(&mut self) {
        if self.seasons_only || self.smoke_test {
            return;
        }
        let hidden = self.cat_fullscreen_hidden || !self.season_world.mode.shows_cat() || !self.pet.visible_enabled;
        let App { cfg, store, pet, bubble, input_bar, icard, ctx_tracker, mind, play, mischief, last_care_t, bg_tx, .. } = self;

        if let Some((step, _)) = mind.stretch.filter(|s| Instant::now() >= s.1) {
            mind.stretch = match STRETCH.get(step) {
                Some((pose, secs, de, en)) if !hidden && pet.physics.state != PetState::Dragged => {
                    pet.physics.set_reaction(*pose, *secs);
                    let (ax, ay) = pet.physics.head_anchor();
                    bubble.show(bi(de, en), ax, ay, Some(*secs - 1.0));
                    Some((step + 1, Instant::now() + Duration::from_secs_f32(*secs)))
                }
                None => {
                    let _ = add_friendship_points(store, "play", None);
                    None
                }
                _ => None,
            };
        }

        if mind.looked.elapsed() < Duration::from_secs(2) {
            return;
        }
        mind.looked = Instant::now();
        let now = Local::now();
        let ts = now.timestamp();
        let idle = super::mischief::idle_secs();
        let active_min = active(&mut mind.active_since, &mut mind.seen, ts, idle);

        let was = mind.focusing;
        let focus = goals::focus(store);
        mind.focusing = focus.is_some_and(|f| f.1 > ts as f64);
        if mind.focusing && !hidden && mind.stretch.is_none()
            && matches!(pet.physics.state, PetState::Idle | PetState::WalkLeft | PetState::WalkRight | PetState::Working) {
            pet.physics.wander_target = None;
            pet.physics.set_working(4.0); // she sits down and works along
        }
        if focus.is_some() && !mind.focusing {
            // Done: pay and tell right away instead of at the next minute.
            *last_care_t = crate::ago(Duration::from_secs(61));
            if was && !hidden {
                pet.physics.set_reaction(PetState::Dance, 5.0);
                play_sound("chirp", Some(cfg));
            }
        }

        // The subscribed calendar, twice an hour.
        let url = cfg.get_str("calendar.url", "");
        if !url.is_empty() && mind.synced.is_none_or(|t| t.elapsed() > Duration::from_secs(1800)) {
            mind.synced = Some(Instant::now());
            let (store, cfg) = (store.clone(), cfg.clone());
            std::thread::spawn(move || sync_link(&store, &cfg, &url));
        }

        // Reading the plan takes a moment: every ten seconds is early enough.
        if mind.decided.elapsed() < Duration::from_secs(10) {
            return;
        }
        // World-only mode keeps no cat to hide, but its bubble is covered by a fullscreen game too:
        // an unseen reminder must not count as said.
        let covered = !self.season_world.mode.shows_cat() && !self.season_world.collectible_visible();
        if self.cat_fullscreen_hidden || covered || bubble.is_visible() || icard.is_visible() || input_bar.visible || mind.stretch.is_some() || play.busy() || mischief.busy() {
            return;
        }
        mind.decided = Instant::now();
        let mut w = agent::look(store, cfg, now);
        w.active_min = active_min;
        w.present = idle < 120;
        // Without a cat on the desktop only what the player asked for is shown.
        w.busy = hidden || mind.focusing || ctx_tracker.current.activity == "meeting" || Local::now().timestamp() < cfg.get_f64("daily.interaction_pause_until", 0.0) as i64;
        w.battery = ctx_tracker.current.battery.filter(|_| ctx_tracker.current.on_battery);
        w.ai = mind.thought.elapsed() > Duration::from_secs(4 * 3600) && cfg.get_bool("ai.enabled", true)
            && !crate::local_llm::BENCH_BUSY.load(std::sync::atomic::Ordering::Relaxed) && crate::llm::is_ready(cfg);
        let Some(n) = agent::next(&w) else { return };
        if n.kind == Kind::Thought {
            // One try per slot, whether it works or not.
            mind.thought = Instant::now();
            let name = cfg.get_str("pet.name", "Kylie");
            let facts: Vec<String> = store.enabled_facts(cfg).into_iter().map(|f| f.text).collect();
            let prompt = agent::thought_prompt(&name, &facts, &w);
            let (cfg, tx) = (cfg.clone(), bg_tx.clone());
            std::thread::spawn(move || {
                if let Ok(raw) = crate::llm::ask_prompt(&cfg, &prompt, 90.0, 90) {
                    if let Some(text) = plain_thought(&raw) {
                        let _ = tx.send(BgResult::Thought(Nudge { text, ..n }));
                    }
                }
            });
            return;
        }
        speak(&n, store, cfg, pet, bubble, ts);
    }
}

/// Refreshes the subscribed calendar and leaves a short status for the "Our day" page.
pub(crate) fn sync_link(store: &MemoryStore, cfg: &Config, url: &str) {
    let result = planner::refresh_link(store, url, Local::now().timestamp());
    if cfg.get_str("calendar.url", "") != url {
        // Disconnected or changed while loading: do not bring the old events back.
        if cfg.get_str("calendar.url", "").is_empty() {
            planner::disconnect(store, cfg, "link");
        }
        return;
    }
    cfg.set_str("calendar.status", &match result {
        Ok(n) => format!("✔ {} · {n} {}", Local::now().format("%H:%M"), bi("Termine", "events")),
        Err(e) => format!("⚠ {e}"),
    });
}

pub(super) fn speak(n: &Nudge, store: &MemoryStore, cfg: &Config, pet: &mut PetWindow, bubble: &mut SpeechBubble, now: i64) {
    let (ax, ay) = pet.physics.head_anchor();
    bubble.show(&n.text, ax, ay, Some(if n.kind.on_time() { 20.0 } else { 6.0 + n.text.chars().count() as f32 * 0.06 }));
    if !matches!(pet.physics.state, PetState::Dragged | PetState::Falling | PetState::Working) {
        match n.kind {
            Kind::Drink => pet.physics.set_reaction(PetState::Eat, 2.5),
            Kind::Break => pet.physics.set_reaction(PetState::Yawn, 2.5),
            Kind::Birthday => pet.physics.set_reaction(PetState::Dance, 3.0),
            _ => {}
        }
    }
    if n.kind.on_time() {
        play_sound("meow", Some(cfg));
    }
    agent::remember(store, n, now);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_five_minute_rest_or_a_sleeping_pc_starts_over() {
        let (mut since, mut seen) = (0, 0);
        let mut at = |now, idle| active(&mut since, &mut seen, now, idle);
        for t in (60..=3600).step_by(60) { at(t, 20); }
        assert_eq!(at(3660, 200), 61, "a short pause is no break");
        assert_eq!(at(3720, 300), 0);
        for t in (3780..=5400).step_by(60) { at(t, 0); }
        assert_eq!(at(40_000, 0), 0, "slept in between");
        assert_eq!(at(39_000, 0), 0, "clock set back");
    }

    #[test]
    fn thoughts_are_plain_words() {
        assert_eq!(plain_thought("\"Na, wie war\n dein Tee?\" [[TIMER 5 | x]]").as_deref(), Some("Na, wie war dein Tee?"));
        assert!(plain_thought("").is_none() && plain_thought(&"x".repeat(300)).is_none() && plain_thought("http://x.y").is_none());
        assert!(wants_stretch("Dehnen!") && !wants_stretch("Der Pulli ist zum Dehnen"));
    }
}
