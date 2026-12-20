//! Post tab, scene player, puzzles and album for "Kylie und die Post für später".
//!
//! Rules (docs/story-7.0.0/11-umsetzungsauftrag.md): only confirmed player clicks move the story
//! (`Story::begin`/`confirm`); replays walk the steps locally and never write anything except a
//! secret found by pressing its button; no timers, no penalties, no animation (reduced motion is
//! the default here), every action is a focusable button and nothing is told by colour alone.

use super::*;
use crate::game::{self, Pet, Speed, Stage};
use crate::sprites::CHARACTERS;
use crate::story::puzzles::{self, Answer};
use crate::story::{self, norm, Opt, Puzzle, Scene, Step, StepKind, Story, Text};
use serde_json::Value;
use std::collections::HashMap;

const SECTIONS: [(&str, &str); 5] = [
    ("📬 Briefkasten", "📬 Mailbox"),
    ("📖 Hauptgeschichte", "📖 Main story"),
    ("🏤 Poststation", "🏤 Post station"),
    ("🍂 Jahreszeiten", "🍂 Seasons"),
    ("📒 Album", "📒 Album"),
];
const SEASONS: [&str; 7] = ["Winter", "Spring", "Summer", "Autumn", "Halloween", "NewYear", "StarryNight"];
const SEASON_NAMES: [(&str, &str); 7] = [
    ("❄ Winter", "❄ Winter"),
    ("🌸 Frühling", "🌸 Spring"),
    ("☀ Sommer", "☀ Summer"),
    ("🍂 Herbst", "🍂 Autumn"),
    ("🎃 Halloween", "🎃 Halloween"),
    ("🎆 Silvester", "🎆 New Year"),
    ("🌌 Sternennacht", "🌌 Starry Night"),
];

/// Labels that live in Rust (the manuscripts' UI words); used when content leaves a label empty.
fn ui_word(id: &str) -> Option<&'static str> {
    Some(match id {
        "h01_rutschen" => bi("Rutschen", "Slide"),
        "h12_eroeffnen" => bi("Frühstück eröffnen", "Open breakfast"),
        "post" => bi("Heute lieber per Post", "Rather by post today"),
        "spaeter" => bi("Später", "Later"),
        i if i.contains("wackel") => bi("Hilf dem Ei beim Wackeln", "Help the egg wobble"),
        _ => return None,
    })
}

fn label<'a>(t: &'a Text, id: &'a str) -> &'a str {
    let s = t.get(is_en());
    if !s.trim().is_empty() {
        s
    } else {
        ui_word(id).unwrap_or(id)
    }
}

fn opt_label(o: &Opt) -> &str {
    label(&o.label, &o.v)
}

/// A puzzle data entry is either a `Text` object or a plain string.
fn texts(v: &Value) -> Vec<String> {
    let en = is_en();
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|x| match x {
                    Value::String(s) => s.clone(),
                    _ => serde_json::from_value::<Text>(x.clone()).map(|t| t.get(en).to_string()).unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn one_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        _ => serde_json::from_value::<Text>(v.clone()).map(|t| t.get(is_en()).to_string()).unwrap_or_default(),
    }
}

fn choice_opts(scene: &str, key: &str) -> Vec<Opt> {
    story::book()
        .scene(scene)
        .into_iter()
        .flat_map(|s| s.steps.iter())
        .find_map(|st| match &st.kind {
            StepKind::Choice { key: k, opts, .. } if k == key => Some(opts.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

/// Label of a reward id anywhere in the book (album captions).
fn reward_label(id: &str) -> String {
    // Prints from the press: druck_<date>_<stamp id or "kylie">.
    if let Some((date, motif)) = id.strip_prefix("druck_").and_then(|r| r.split_once('_')) {
        let what = match motif.strip_prefix('T').and_then(|n| n.parse::<usize>().ok()) {
            Some(n) => CHARACTERS.get(n.wrapping_sub(1)).map_or_else(|| motif.to_string(), |c| c.name.to_string()),
            None if motif == "kylie" => "Kylie".into(),
            None => motif.to_string(),
        };
        return format!("{} {what} · {date}", bi("📰 Druck: Marke", "📰 Print: stamp"));
    }
    let b = story::book();
    b.scenes
        .iter()
        .flat_map(|s| s.steps.iter())
        .chain(b.secrets.iter().flat_map(|s| s.reveal.iter()))
        .find_map(|st| match &st.kind {
            StepKind::Reward { id: i, label: l, .. } if i == id => Some(label(l, id).to_string()),
            _ => None,
        })
        .unwrap_or_else(|| id.to_string())
}

fn species_of(who: &str) -> Option<&'static str> {
    if who == "kylie" {
        // Kylie is always the original 6.8.0 calico, whatever the main pet is.
        return Some("cat_mochi");
    }
    CHARACTERS.iter().find(|c| c.name.eq_ignore_ascii_case(who)).map(|c| c.id)
}

/// Short sound a baby or an egg makes instead of a long line.
fn baby_sound(species: &str, stage: Stage) -> &'static str {
    match (stage, species.split('_').next().unwrap_or("")) {
        (Stage::Egg, _) => bi("*wackel, wackel*", "*wobble, wobble*"),
        (_, "cat") => "Mrrp!",
        (_, "dog") => bi("Wuff!", "Woof!"),
        _ => bi("Piep!", "Peep!"),
    }
}

/// One scene being shown. `replay`: read-only walk (album), `env`: temporary overrides
/// (another final picture), `may_choose`: the one key a replay may still save (H01 gesture
/// after a skipped intro).
#[derive(Clone)]
struct Play {
    scene: Scene,
    idx: usize,
    replay: bool,
    finished: bool,
    env: Vec<(String, String)>,
    reply: Vec<Step>,
    may_choose: Option<String>,
    /// Story profile it was opened under; a mode switch (story ↔ sandbox) closes it.
    profile: String,
}

/// Puzzle widget state; reset whenever another puzzle opens.
#[derive(Default)]
struct Pz {
    id: String,
    hard: bool,
    together: usize,
    msg: Option<String>,
    practice: bool,
    order: Vec<usize>,
    fields: Vec<String>,
    text: String,
    bits: Vec<bool>,
    presses: Vec<usize>,
    path: Vec<String>,
    pans: Vec<i8>,
    weighed: Vec<String>,
    picked: Option<usize>,
    digit: String,
    knocks: usize,
    peek: bool,
}

struct AiJob {
    key: (String, usize),
    rx: Receiver<Option<String>>,
}

pub struct StoryUi {
    section: usize,
    play: Option<Play>,
    pz: Pz,
    last_pass: Option<u64>,
    season_seen: String,
    fresh: Vec<String>,
    pets: Vec<Pet>,
    pets_at: Option<Instant>,
    portraits: HashMap<String, TextureHandle>,
    revealed: Option<String>,
    focus_step: Option<(String, usize)>,
    ai: Option<AiJob>,
    ai_lines: HashMap<(String, usize), String>,
    ai_up: (Option<Instant>, bool),
    door: bool,
    /// `pet_facts`, refreshed with `pets`.
    facts: Vec<(String, String)>,
    /// A live scene just finished: the pets at home grow (needs `cfg`, so `player` does it).
    grow_due: bool,
}

impl Default for StoryUi {
    fn default() -> Self {
        Self::new()
    }
}

impl StoryUi {
    pub fn new() -> Self {
        Self {
            section: 0,
            play: None,
            pz: Pz::default(),
            last_pass: None,
            season_seen: String::new(),
            fresh: Vec::new(),
            pets: Vec::new(),
            pets_at: None,
            portraits: HashMap::new(),
            revealed: None,
            focus_step: None,
            ai: None,
            ai_lines: HashMap::new(),
            ai_up: (None, false),
            door: false,
            facts: Vec::new(),
            grow_due: false,
        }
    }

    // ---------- state ----------

    fn main_pet(&self) -> Option<&Pet> {
        self.pets.iter().find(|p| p.id == 1)
    }

    /// The pet standing in for Kylie when another main pet is active.
    fn companion(&self) -> Option<&Pet> {
        self.main_pet().filter(|p| p.species != "cat_mochi")
    }

    fn stage_of(&self, species: &str, cfg: &Config) -> Stage {
        let speed = Speed::from_cfg(cfg);
        self.pets.iter().find(|p| p.species == species).map_or(Stage::Adult, |p| p.stage(speed).0)
    }

    /// Story with every env key the content conditions read.
    fn story<'s>(&mut self, cfg: &Config, store: &'s MemoryStore, seasons_only: bool) -> Story<'s> {
        if !seasons_only && self.pets_at.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            self.pets = game::pets(store);
            self.pets_at = Some(Instant::now());
            self.facts = pet_facts(cfg, store, &self.pets);
        }
        let mut st = Story::for_cfg(store, cfg, seasons_only);
        if crate::theme::reduced_motion() {
            st.env.insert("reduced_motion".into(), "1".into());
        }
        if !seasons_only {
            st.env.extend(self.facts.iter().cloned());
        }
        if let Some(p) = &self.play {
            st.env.extend(p.env.iter().cloned());
            if p.replay {
                st.env.insert("replay".into(), "1".into());
            }
        }
        st
    }

    /// The dialog window was (re)opened: the next frame counts as opening the post.
    pub fn reopened(&mut self) {
        self.last_pass = None;
    }

    /// Notes the season we are in (picking one in the Season hub counts) and, on the first frame
    /// after the tab or the window (re)appears, opens the post: waiting letters arrive.
    fn on_open(&mut self, ctx: &egui::Context, st: &Story, cfg: &Config) {
        let theme = crate::season_world::SeasonTheme::from_str(&cfg.get_str("season_world.theme", "auto")).resolve_now();
        let season = format!("season:{theme:?}");
        if season != self.season_seen {
            st.set(&season, "1");
            self.season_seen = season;
        }
        let pass = ctx.cumulative_pass_nr();
        let opened = self.last_pass.is_none_or(|n| pass > n + 1);
        self.last_pass = Some(pass);
        if opened && st.env.get("edition").map(String::as_str) != Some("seasons") {
            self.fresh.extend(st.open_post());
        }
    }

    // ---------- small widgets ----------

    fn portrait(&mut self, ctx: &egui::Context, species: &str) -> egui::TextureId {
        self.portraits
            .entry(species.to_string())
            .or_insert_with(|| {
                let img = pixmap_to_color_image(&crate::sprites::render_preview(120, species, "", 0.0));
                ctx.load_texture(format!("story_{species}"), img, egui::TextureOptions::LINEAR)
            })
            .id()
    }

    fn emblem(ui: &mut egui::Ui, name: &str, size: f32) {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
        let p = ui.painter();
        p.circle_filled(r.center(), size * 0.5, COL_ACCENT().gamma_multiply(0.35));
        p.circle_stroke(r.center(), size * 0.5, Stroke::new(1.5, COL_ACCENT()));
        let initial: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
        p.text(r.center(), egui::Align2::CENTER_CENTER, initial, egui::FontId::proportional(size * 0.45), COL_TEXT());
    }

    fn paper(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
        egui::Frame::new()
            .fill(Color32::from_rgb(250, 244, 228))
            .stroke(Stroke::new(1.0, Color32::from_rgb(196, 176, 140)))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.visuals_mut().override_text_color = Some(Color32::from_rgb(52, 40, 30));
                add(ui)
            });
        ui.add_space(6.0);
    }

    fn heading(ui: &mut egui::Ui, text: &str) {
        ui.label(RichText::new(text).strong().size(16.0).color(COL_ACCENT_TEXT()));
    }

    /// "Weiter": focused once per step so Enter/Space continue, without a global key hook that
    /// would fire while typing in a puzzle field.
    fn next_button(&mut self, ui: &mut egui::Ui, key: (String, usize)) -> bool {
        let r = accent_button(ui, bi("Weiter ⏎", "Continue ⏎"));
        if self.focus_step.as_ref() != Some(&key) {
            self.focus_step = Some(key);
            r.request_focus();
        }
        r.clicked()
    }

    // ---------- lines ----------

    /// A spoken/written line without any button (also used for option replies and secrets).
    fn line(&mut self, ui: &mut egui::Ui, cfg: &Config, step: &Step, ai: Option<&str>) {
        let en = is_en();
        match &step.kind {
            StepKind::Dir { text } => {
                ui.label(RichText::new(text.get(en)).italics().color(COL_MUTED()));
                ui.add_space(4.0);
            }
            StepKind::Note { text } => Self::paper(ui, |ui| {
                ui.label(RichText::new(text.get(en)).size(15.5));
            }),
            StepKind::Say { who, name, text } => {
                let comp = self.companion().map(|p| (p.name.clone(), p.species.clone()));
                let main_name = self.main_pet().map_or_else(|| "Kylie".to_string(), |p| p.name.clone());
                let (shown, species) = match (who.as_str(), &comp) {
                    ("kylie", Some((n, s))) if step.companion => (n.clone(), Some(s.clone())),
                    ("companion", _) => (main_name.clone(), Some(self.main_pet().map_or("cat_mochi".into(), |p| p.species.clone()))),
                    _ => (story::speaker_name(who, name.as_ref(), &main_name, en), species_of(who).map(String::from)),
                };
                let mut body = ai.map(String::from).unwrap_or_else(|| text.get(en).to_string());
                let mut caption = None;
                if let Some(sp) = &species {
                    let stage = self.stage_of(sp, cfg);
                    // Babies and eggs: a sound in the bubble, the words as a caption (F3).
                    if stage <= Stage::Baby && body.chars().count() > 40 {
                        caption = Some(std::mem::replace(&mut body, baby_sound(sp, stage).to_string()));
                    }
                }
                ui.horizontal(|ui| {
                    match &species {
                        Some(sp) => {
                            let id = self.portrait(ui.ctx(), sp);
                            ui.image((id, Vec2::splat(52.0)));
                        }
                        None => Self::emblem(ui, &shown, 52.0),
                    }
                    egui::Frame::new()
                        .fill(COL_BG())
                        .stroke(Stroke::new(1.0, COL_BORDER()))
                        .corner_radius(CornerRadius::same(14))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_max_width(460.0);
                            ui.label(RichText::new(&shown).strong().color(COL_ACCENT_TEXT()));
                            ui.label(RichText::new(&body).size(15.5).color(COL_TEXT()));
                            if ai.is_some() {
                                ui.label(RichText::new(bi("(Variante der lokalen KI)", "(local AI variant)")).size(11.5).color(COL_MUTED()));
                            }
                        });
                });
                if let Some(c) = caption {
                    ui.label(RichText::new(format!("{}: {c}", bi("Erzähler", "Narrator"))).italics().color(COL_MUTED()));
                }
                ui.add_space(4.0);
            }
            StepKind::Reward { id, kind, label: l, mark } => {
                Self::paper(ui, |ui| {
                    let icon = match kind.as_str() {
                        "stamp" => "📮",
                        "album" => "📷",
                        "furniture" => "🪑",
                        _ => "🎁",
                    };
                    ui.label(RichText::new(format!("{icon} {}", label(l, id))).strong().size(17.0));
                    if let Some(m) = mark {
                        ui.label(format!("{} „{m}“", bi("Aufdruck:", "Printed letter:")));
                    }
                });
            }
            _ => {}
        }
    }

    // ---------- player ----------

    fn start(&mut self, st: &Story, s: &Scene, replay: bool, env: Vec<(String, String)>, may_choose: Option<String>) {
        let mut p = Play { scene: s.clone(), idx: 0, replay, finished: false, env, reply: Vec::new(), may_choose, profile: st.profile.clone() };
        if replay {
            let mut st2 = Story::new(st.store, st.profile.clone());
            st2.env = st.env.clone();
            st2.env.extend(p.env.iter().cloned());
            st2.env.insert("replay".into(), "1".into());
            match next_visible(&st2, s, 0) {
                Some(i) => p.idx = i,
                None => p.finished = true,
            }
        } else {
            if s.thread == "days" && st.done(&s.id) {
                // Day scenes come back on later days.
                st.del(&format!("scene:{}", s.id));
            }
            match st.begin(s) {
                Some(i) => p.idx = i,
                None => {
                    p.finished = true;
                    if s.thread == "days" {
                        st.dismiss_day(&s.id);
                    }
                }
            }
        }
        self.focus_step = None;
        self.play = Some(p);
    }

    fn finished(&mut self, st: &Story, s: &Scene, replay: bool) {
        if !replay && s.thread == "days" {
            st.dismiss_day(&s.id);
        }
        if self.play.as_ref().is_some_and(|p| p.may_choose.is_some()) {
            st.saved().set("h01_viewed", "1");
        }
    }

    /// The only way the story moves: a confirmed click on step `i`.
    fn advance(&mut self, st: &Story, s: &Scene, i: usize) {
        let Some(p) = self.play.as_mut() else { return };
        // A story adventure finished live counts as a success (day scenes are small moments).
        let fresh = !p.replay && s.thread != "days" && !st.done(&s.id);
        let next = if p.replay { next_visible(st, s, i + 1) } else { st.confirm(s, i) };
        match next {
            Some(n) => p.idx = n,
            None => {
                p.finished = true;
                let replay = p.replay;
                self.grow_due |= fresh && st.done(&s.id);
                self.finished(st, s, replay);
            }
        }
    }

    /// A picked option. Live: saved. Replay: kept in the play's env only (never saved, except
    /// the one `may_choose` key), so later `when` steps of this replay see it (G11–G13).
    fn pick(&mut self, st: &Story, s: &Scene, i: usize, k: &str, o: &Opt) {
        let Some(play) = self.play.clone() else { return };
        let mut st2 = Story::new(st.store, st.profile.clone());
        st2.env = st.env.clone();
        if !play.replay {
            st.choose(k, &o.v);
            if k == "d07_antwort" {
                visit_answer(st, &self.pets, o.v == "gern");
            }
        } else {
            if play.may_choose.as_deref() == Some(k) {
                // The one deliberate replay write (H01 gesture after a skipped intro).
                st.saved().set(k, &o.v);
            }
            st2.env.insert(k.to_string(), o.v.clone());
            if let Some(p) = self.play.as_mut() {
                p.env.retain(|(x, _)| x != k);
                p.env.push((k.to_string(), o.v.clone()));
            }
        }
        let reply: Vec<Step> = o.reply.iter().filter(|r| r.when.as_deref().is_none_or(|c| st2.cond(c))).cloned().collect();
        self.advance(&st2, s, i);
        if let Some(p) = self.play.as_mut() {
            p.reply = reply;
        }
    }

    fn player(&mut self, ui: &mut egui::Ui, st: &Story, cfg: &Config) {
        if self.play.as_ref().is_some_and(|p| p.profile != st.profile) {
            // Opened under the other story profile: never write into this one.
            self.play = None;
            self.pz = Pz::default();
            self.revealed = None;
            return;
        }
        self.play_scene(ui, st, cfg);
        if std::mem::take(&mut self.grow_due) && st.env.get("edition").map(String::as_str) != Some("seasons") {
            game::goals::grow_home(st.store, cfg, chrono::Local::now().timestamp() as f64);
        }
    }

    fn play_scene(&mut self, ui: &mut egui::Ui, st: &Story, cfg: &Config) {
        let Some(play) = self.play.clone() else { return };
        let s = &play.scene;
        let en = is_en();
        let mut close = false;
        ui.horizontal(|ui| {
            ui.heading(RichText::new(s.title.get(en)).color(COL_ACCENT_TEXT()));
            if ui.button(bi("✖ Schließen", "✖ Close")).on_hover_text(bi("Die Szene wartet an dieser Stelle.", "The scene waits right here.")).clicked() {
                close = true;
            }
        });
        if play.replay {
            ui.label(RichText::new(bi("Noch einmal ansehen – ohne Belohnungen, deine Entscheidungen bleiben.", "Watching again – no rewards, your choices stay."))
                .size(12.5)
                .color(COL_MUTED()));
        }
        ui.add_space(6.0);
        if close {
            self.play = None;
            return;
        }
        let end = play.finished || play.idx >= s.steps.len();
        self.picture(ui, st, cfg, s, play.idx, end);
        if !end && play.reply.is_empty() {
            self.recent_lines(ui, st, cfg, s, play.idx);
        }
        // Lines of the option just picked come first.
        if !play.reply.is_empty() {
            for r in play.reply.iter() {
                self.line(ui, cfg, r, None);
            }
            if self.next_button(ui, (format!("{}:reply", s.id), play.idx)) {
                if let Some(p) = self.play.as_mut() {
                    p.reply.clear();
                }
            }
            return;
        }
        if play.finished || play.idx >= s.steps.len() {
            self.end_card(ui, st, &play);
            return;
        }
        let i = play.idx;
        if !play.replay && !st.visible_step(s, i) {
            // The saved step no longer applies (a condition changed): it has no effect, move on.
            self.advance(st, s, i);
            ui.ctx().request_repaint();
            return;
        }
        let step = &s.steps[i];
        let key = (s.id.clone(), i);
        match &step.kind {
            StepKind::Say { who, text, .. } => {
                self.poll_ai();
                let ai = self.ai_lines.get(&key).cloned();
                self.line(ui, cfg, step, ai.as_deref());
                ui.horizontal(|ui| {
                    if self.next_button(ui, key.clone()) {
                        self.advance(st, s, i);
                    }
                    // The seasons-only edition has no AI.
                    if st.env.get("edition").map(String::as_str) != Some("seasons") {
                        self.ai_dice(ui, cfg, key.clone(), who, text.get(en));
                    }
                });
            }
            StepKind::Dir { .. } | StepKind::Note { .. } | StepKind::Reward { .. } => {
                self.line(ui, cfg, step, None);
                if matches!(step.kind, StepKind::Reward { .. }) && play.replay {
                    ui.label(RichText::new(bi("Liegt schon in deinem Album.", "Already in your album.")).color(COL_MUTED()));
                }
                if self.next_button(ui, key) {
                    self.advance(st, s, i);
                }
            }
            StepKind::Choice { key: k, prompt, opts, later } => {
                if let Some(pr) = prompt {
                    ui.label(RichText::new(pr.get(en)).strong().color(COL_TEXT()));
                }
                let saved = st.get(k);
                let mut picked = None;
                ui.horizontal_wrapped(|ui| {
                    for o in opts {
                        let mark = if play.replay && saved.as_deref() == Some(o.v.as_str()) { "✔ " } else { "" };
                        if ui.add(egui::Button::new(RichText::new(format!("{mark}{}", opt_label(o))).size(15.5)).min_size(Vec2::new(120.0, 36.0))).clicked() {
                            picked = Some(o.clone());
                        }
                    }
                    if *later && !play.replay && ui.button(bi("Später", "Later")).on_hover_text(bi("Die Einladung bleibt offen.", "The invitation stays open.")).clicked() {
                        close = true;
                    }
                });
                if close {
                    self.play = None;
                    return;
                }
                if let Some(o) = picked {
                    self.pick(st, s, i, k, &o);
                }
            }
            StepKind::Action { id, label: l, event, done, secret } => {
                // Done in the game since this step came up (e.g. the pillow was really moved): no
                // second press needed. An event from before the step does not count.
                if event.is_some() && st.action_done(s, i) {
                    if let Some(d) = done {
                        ui.label(RichText::new(d.get(en)).italics().color(COL_MUTED()));
                    }
                    if self.next_button(ui, key) {
                        self.advance(st, s, i);
                    }
                    return;
                }
                let r = ui.add(
                    egui::Button::new(RichText::new(label(l, id)).size(20.0).strong().color(COL_ON_ACCENT()))
                        .fill(COL_ACCENT())
                        .min_size(Vec2::new(240.0, 52.0))
                        .corner_radius(CornerRadius::same(14)),
                );
                ui.label(RichText::new(bi("Klicken oder mit Tab auswählen und Enter drücken.", "Click, or Tab to it and press Enter.")).size(11.5).color(COL_MUTED()));
                // A secret is optional: it can always be passed by.
                if secret.is_some() && ui.button(bi("Weiter, ohne nachzusehen", "Continue without looking")).clicked() {
                    self.advance(st, s, i);
                } else if r.clicked() {
                    if let Some(sec) = secret {
                        st.find_secret(sec);
                        self.revealed = Some(sec.clone());
                    }
                    self.advance(st, s, i);
                }
            }
            StepKind::Puzzle { id } => {
                let solved = st.solved(id);
                if solved && !(self.pz.practice && self.pz.id == *id) {
                    ui.label(RichText::new(format!("✔ {}", bi("Gelöst!", "Solved!"))).strong().color(COL_OK()));
                    ui.horizontal(|ui| {
                        if self.next_button(ui, key) {
                            self.advance(st, s, i);
                        }
                        if ui.button(bi("🧩 Zum Üben noch einmal", "🧩 Practise again")).clicked() {
                            self.pz = Pz { id: id.clone(), practice: true, ..Default::default() };
                        }
                    });
                } else if let Some(p) = story::book().puzzle(id) {
                    if let Some(how) = self.puzzle(ui, st, p) {
                        if play.replay {
                            // A replay saves no solve: solving just walks on (no soft-lock).
                            self.advance(st, s, i);
                        } else {
                            st.mark_solved(id, how);
                        }
                        self.pz.practice = false;
                    }
                } else {
                    ui.label(RichText::new(bi("Dieses Rätsel fehlt im Buch.", "This puzzle is missing from the book.")).color(COL_WARN()));
                    if self.next_button(ui, key) {
                        self.advance(st, s, i);
                    }
                }
            }
            StepKind::Set { .. } | StepKind::Inc { .. } => self.advance(st, s, i),
        }
        if let Some(sec) = self.revealed.clone() {
            self.secret_reveal(ui, st, cfg, &sec);
        }
    }

    /// The last few lines before step `i` stay on screen, faded: gestures, pauses and objects
    /// between the bubbles are part of each voice (stops at the last choice, puzzle or action).
    fn recent_lines(&mut self, ui: &mut egui::Ui, st: &Story, cfg: &Config, s: &Scene, i: usize) {
        let mut back = Vec::new();
        for k in (0..i).rev() {
            match s.steps[k].kind {
                StepKind::Say { .. } | StepKind::Dir { .. } | StepKind::Note { .. } if st.visible_step(s, k) => back.push(k),
                StepKind::Set { .. } | StepKind::Inc { .. } | StepKind::Reward { .. } => continue,
                _ if !st.visible_step(s, k) => continue,
                _ => break,
            }
            if back.len() == 3 {
                break;
            }
        }
        if back.is_empty() {
            return;
        }
        ui.scope(|ui| {
            ui.multiply_opacity(0.55);
            for k in back.into_iter().rev() {
                let step = s.steps[k].clone();
                self.line(ui, cfg, &step, None);
            }
        });
        ui.separator();
    }

    fn end_card(&mut self, ui: &mut egui::Ui, st: &Story, play: &Play) {
        section_card(ui, |ui| {
            Self::heading(ui, bi("✉ Ende der Szene", "✉ End of the scene"));
            let fest = play.env.iter().find(|(k, _)| k == "h10_fest").map(|(_, v)| v.clone());
            if let Some(v) = &fest {
                let saved = st.store_get("h10_fest");
                if saved.as_deref() == Some(v.as_str()) {
                    ui.label(RichText::new(bi("Das ist dein gespeichertes Schlussbild.", "This is your saved final picture.")).color(COL_MUTED()));
                } else if ui.button(bi("💾 Als Schlussbild speichern", "💾 Save as final picture")).clicked() {
                    // Explicit save: the only way a replay changes the main ending.
                    st.saved().set("h10_fest", v);
                }
            }
            if accent_button(ui, bi("Zurück zur Post", "Back to the post")).clicked() {
                self.play = None;
            }
        });
    }

    fn secret_reveal(&mut self, ui: &mut egui::Ui, st: &Story, cfg: &Config, id: &str) {
        let Some(sec) = story::book().secrets.iter().find(|s| s.id == id) else { return };
        section_card(ui, |ui| {
            Self::heading(ui, &format!("✨ {}", bi("Entdeckt!", "Discovered!")));
            for x in sec.reveal.iter().filter(|x| x.when.as_deref().is_none_or(|c| st.cond(c))) {
                self.line(ui, cfg, x, None);
            }
            if ui.button(bi("Schließen", "Close")).clicked() {
                self.revealed = None;
            }
        });
    }

    // ---------- local AI (optional, never decides anything) ----------

    fn ai_running(&mut self, cfg: &Config) -> bool {
        if self.ai_up.0.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            use crate::local_llm::LocalStatus::*;
            let up = cfg.get_bool("ai.enabled", true) && matches!(crate::local_llm::global_qwen_manager().status(cfg), RunningGpu | RunningCpu);
            self.ai_up = (Some(Instant::now()), up);
        }
        self.ai_up.1
    }

    fn ai_dice(&mut self, ui: &mut egui::Ui, cfg: &Config, key: (String, usize), who: &str, text: &str) {
        if self.ai_lines.contains_key(&key) || !self.ai_running(cfg) {
            return;
        }
        let busy = self.ai.as_ref().is_some_and(|j| j.key == key);
        let r = ui.add_enabled(!busy, egui::Button::new(if busy { "…" } else { "🎲" }));
        if !r.on_hover_text(bi("Die lokale KI sagt es mit anderen Worten (der Text oben bleibt gültig).", "The local AI says it in other words (the line above stays valid)."))
            .clicked()
        {
            return;
        }
        let age = species_of(who).map_or_else(|| bi("erwachsen", "adult").to_string(), |sp| self.stage_of(sp, cfg).label().to_string());
        // Only the line on screen goes into the prompt – no later scenes, no solutions.
        let prompt = story::prompt(who, &age, text, "", is_en());
        let (tx, rx) = mpsc::channel();
        let cfg = cfg.clone();
        let ctx = ui.ctx().clone();
        std::thread::spawn(move || {
            let out = crate::llm::ask_prompt(&cfg, &prompt, 25.0, 90)
                .ok()
                .map(|s| crate::local_llm::strip_thinking_tags(&s).trim().trim_matches('"').to_string())
                .filter(|s| !s.is_empty() && s.chars().count() <= 240);
            let _ = tx.send(out);
            ctx.request_repaint();
        });
        self.ai = Some(AiJob { key, rx });
    }

    fn poll_ai(&mut self) {
        let Some(job) = &self.ai else { return };
        match job.rx.try_recv() {
            Ok(line) => {
                if let Some(l) = line {
                    self.ai_lines.insert(job.key.clone(), l);
                }
                self.ai = None;
            }
            Err(mpsc::TryRecvError::Disconnected) => self.ai = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    // ---------- puzzles ----------

    /// Draws puzzle `p`; returns how it was solved (easy | hard | together) on the solving click.
    fn puzzle(&mut self, ui: &mut egui::Ui, st: &Story, p: &Puzzle) -> Option<&'static str> {
        let en = is_en();
        if self.pz.id != p.id {
            self.pz = Pz { id: p.id.clone(), hard: p.easy.is_none(), ..Default::default() };
        }
        let mut solved = None;
        section_card(ui, |ui| {
            Self::heading(ui, &format!("🧩 {}", bi("Rätsel", "Puzzle")));
            if self.pz.practice {
                ui.label(RichText::new(bi("Üben: zählt nichts, kostet nichts.", "Practice: counts nothing, costs nothing.")).color(COL_MUTED()));
            }
            if p.easy.is_some() {
                ui.horizontal(|ui| {
                    if tab_pill(ui, !self.pz.hard, bi("Leicht", "Easy")) {
                        self.pz.hard = false;
                        self.pz.msg = None;
                    }
                    if tab_pill(ui, self.pz.hard, bi("Knifflig", "Tricky")) {
                        self.pz.hard = true;
                        self.pz.msg = None;
                    }
                });
                ui.add_space(4.0);
            }
            match (&p.easy, self.pz.hard) {
                (Some(e), false) => {
                    ui.label(RichText::new(e.q.get(en)).size(15.5).color(COL_TEXT()));
                    ui.horizontal_wrapped(|ui| {
                        for (i, o) in e.opts.iter().enumerate() {
                            if ui.button(o.get(en)).clicked() {
                                if i == e.answer {
                                    solved = Some("easy");
                                } else {
                                    self.pz.msg = Some(bi("Noch nicht – probier ruhig eine andere Antwort.", "Not quite – feel free to try another answer.").into());
                                }
                            }
                        }
                    });
                }
                _ => {
                    ui.label(RichText::new(p.hard.q.get(en)).size(15.5).color(COL_TEXT()));
                    ui.add_space(4.0);
                    if let Some(a) = self.hard_widget(ui, st, p) {
                        if puzzles::check(p, &a, en) {
                            solved = Some("hard");
                        } else if !matches!(a, Answer::Presses(_)) {
                            // Lamps and windows are checked after every press: no nagging mid-way.
                            self.pz.msg = Some(bi("Das passt noch nicht. Kein Problem – schau dir die Hinweise an oder versuch es anders.", "That doesn’t fit yet. No problem – look at the hints or try another way.").into());
                        }
                    }
                }
            }
            if let Some(m) = &self.pz.msg {
                ui.label(RichText::new(format!("💭 {m}")).color(COL_TEXT()));
            }
            ui.separator();
            if self.help(ui, st, p) {
                solved = Some("together");
            }
        });
        if solved.is_some() && p.hard.kind == "balance" {
            st.del(&format!("puzzle:{}:heavy", p.id));
            st.del(&format!("puzzle:{}:weighed", p.id));
        }
        if solved.is_some() {
            self.pz.msg = None;
        }
        solved
    }

    /// Hints 1/2, then "Gemeinsam lösen" revealing the solution line by line.
    fn help(&mut self, ui: &mut egui::Ui, st: &Story, p: &Puzzle) -> bool {
        let en = is_en();
        let hkey = format!("hint:{}", p.id);
        let shown = (st.num(&hkey).max(0) as usize).min(p.hints.len());
        for (i, h) in p.hints.iter().take(shown).enumerate() {
            ui.label(RichText::new(format!("💡 {} {}: {}", bi("Hinweis", "Hint"), i + 1, h.get(en))).color(COL_TEXT()));
        }
        let lines: Vec<&str> = p.solution.get(en).lines().filter(|l| !l.trim().is_empty()).collect();
        let mut done = false;
        ui.horizontal_wrapped(|ui| {
            if shown < p.hints.len() && ui.button(format!("💡 {} {}", bi("Hinweis", "Hint"), shown + 1)).clicked() {
                st.set(&hkey, &(shown + 1).to_string());
            }
            if shown >= p.hints.len().min(2) && self.pz.together == 0 && ui.button(bi("🤝 Gemeinsam lösen", "🤝 Solve together")).clicked() {
                self.pz.together = 1;
            }
        });
        if self.pz.together > 0 {
            for l in lines.iter().take(self.pz.together) {
                ui.label(RichText::new(format!("➜ {l}")).color(COL_TEXT()));
            }
            if self.pz.together < lines.len() {
                if ui.button(bi("Nächster Schritt", "Next step")).clicked() {
                    self.pz.together += 1;
                }
            } else if accent_button(ui, bi("✔ Gemeinsam gelöst", "✔ Solved together")).clicked() {
                done = true;
            }
        }
        done
    }

    /// One widget per puzzle kind. Returns an answer when the player asks to check
    /// (or, for lamps/windows, after every press – the reached state is what counts).
    fn hard_widget(&mut self, ui: &mut egui::Ui, st: &Story, p: &Puzzle) -> Option<Answer> {
        let d = &p.hard.data;
        let pz = &mut self.pz;
        let check = |ui: &mut egui::Ui| accent_button(ui, bi("Prüfen", "Check")).clicked();
        match p.hard.kind.as_str() {
            "order" | "free" | "seq" => {
                let seq = p.hard.kind == "seq";
                let items = texts(if seq { &d["symbols"] } else { &d["items"] });
                let len = if seq { d["len"].as_u64().unwrap_or(items.len() as u64) as usize } else { items.len() };
                ui.label(RichText::new(bi("Karten antippen, um sie der Reihe nach hinzulegen:", "Tap cards to lay them down in order:")).color(COL_MUTED()));
                ui.horizontal_wrapped(|ui| {
                    for (i, it) in items.iter().enumerate() {
                        let free = seq || !pz.order.contains(&i);
                        if ui.add_enabled(free && pz.order.len() < len, egui::Button::new(format!("🂠 {it}"))).clicked() {
                            pz.order.push(i);
                        }
                    }
                });
                let mut swap = None;
                let mut remove = None;
                for (pos, &i) in pz.order.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{}. {}", pos + 1, items.get(i).map_or("?", String::as_str)));
                        if ui.add_enabled(pos > 0, egui::Button::new("▲").small()).on_hover_text(bi("nach oben", "move up")).clicked() {
                            swap = Some((pos, pos - 1));
                        }
                        if ui.add_enabled(pos + 1 < pz.order.len(), egui::Button::new("▼").small()).on_hover_text(bi("nach unten", "move down")).clicked() {
                            swap = Some((pos, pos + 1));
                        }
                        if ui.small_button("✖").on_hover_text(bi("zurücklegen", "take back")).clicked() {
                            remove = Some(pos);
                        }
                    });
                }
                if let Some((a, b)) = swap {
                    pz.order.swap(a, b);
                }
                if let Some(r) = remove {
                    pz.order.remove(r);
                }
                strips(ui, &items, &pz.order);
                if pz.order.len() == len && check(ui) {
                    return Some(Answer::Order(pz.order.clone()));
                }
            }
            "pick" => {
                let mut out = None;
                ui.horizontal_wrapped(|ui| {
                    for (i, o) in texts(&d["opts"]).iter().enumerate() {
                        if ui.button(o).clicked() {
                            out = Some(Answer::Pick(i));
                        }
                    }
                });
                return out;
            }
            "numbers" => {
                let labels = texts(&d["fields"]);
                pz.fields.resize(labels.len(), String::new());
                egui::Grid::new(("pz_fields", &p.id)).num_columns(2).show(ui, |ui| {
                    for (l, f) in labels.iter().zip(pz.fields.iter_mut()) {
                        ui.label(l);
                        ui.add(egui::TextEdit::singleline(f).desired_width(80.0).char_limit(8));
                        ui.end_row();
                    }
                });
                if check(ui) {
                    return Some(Answer::Numbers(pz.fields.clone()));
                }
            }
            "text" => {
                Self::paper(ui, |ui| {
                    ui.label(RichText::new(one_text(&d["shown"])).monospace().size(17.0));
                });
                ui.label(RichText::new("A B C D E F G H I J K L M N O P Q R S T U V W X Y Z").monospace().color(COL_MUTED()));
                ui.add(egui::TextEdit::singleline(&mut pz.text).hint_text(bi("Lösungswort", "Answer")).char_limit(40));
                if check(ui) {
                    return Some(Answer::Text(pz.text.clone()));
                }
            }
            "bits" => {
                let n = d["n"].as_u64().unwrap_or(4) as usize;
                let labels = texts(&d["labels"]);
                pz.bits.resize(n, false);
                ui.horizontal_wrapped(|ui| {
                    for (i, b) in pz.bits.iter_mut().enumerate() {
                        let name = labels.get(i).cloned().unwrap_or_else(|| format!("{}", i + 1));
                        let state = if *b { bi("AN", "ON") } else { bi("AUS", "OFF") };
                        if ui.add(egui::Button::new(format!("{name}: {state}")).selected(*b)).clicked() {
                            *b = !*b;
                        }
                    }
                });
                if check(ui) {
                    return Some(Answer::Bits(pz.bits.clone()));
                }
            }
            "toggles" => {
                let lamps = texts(&d["lamps"]);
                let state = puzzles::toggles_state(d, &pz.presses);
                shutters(ui, &lamps, &state);
                let mut pressed = false;
                ui.horizontal_wrapped(|ui| {
                    for (i, b) in d["buttons"].as_array().into_iter().flatten().enumerate() {
                        if ui.button(one_text(&b["label"])).clicked() {
                            pz.presses.push(i);
                            pressed = true;
                        }
                    }
                });
                undo_reset(ui, pz);
                if pressed {
                    return Some(Answer::Presses(pz.presses.clone()));
                }
            }
            "lights" => {
                let start: Vec<bool> = d["start"].as_array().into_iter().flatten().map(|x| x.as_u64() == Some(1)).collect();
                if start.len() != 9 {
                    return None;
                }
                let state = puzzles::lights_state(&start, &pz.presses);
                let mut pressed = false;
                egui::Grid::new(("pz_lights", &p.id)).spacing([6.0, 6.0]).show(ui, |ui| {
                    for (i, on) in state.iter().enumerate() {
                        let txt = format!("{} {}", if *on { "🟨" } else { "⬛" }, i + 1);
                        if ui.add(egui::Button::new(txt).min_size(Vec2::new(64.0, 44.0)).selected(*on)).clicked() {
                            pz.presses.push(i);
                            pressed = true;
                        }
                        if i % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });
                let lit: Vec<String> = state.iter().enumerate().filter(|(_, on)| **on).map(|(i, _)| (i + 1).to_string()).collect();
                ui.label(format!(
                    "{}: {}   ·   {}: {}",
                    bi("Leuchtende Fenster", "Lit windows"),
                    if lit.is_empty() { "–".into() } else { lit.join(", ") },
                    bi("Züge", "Moves"),
                    pz.presses.len()
                ));
                undo_reset(ui, pz);
                if pressed {
                    return Some(Answer::Presses(pz.presses.clone()));
                }
            }
            "grid" => {
                let (cols, rows) = (d["cols"].as_i64().unwrap_or(3) as i32, d["rows"].as_i64().unwrap_or(3) as i32);
                let blocked: Vec<String> = d["blocked"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_uppercase)).collect();
                let start = d["start"].as_str().unwrap_or("").to_uppercase();
                let goal = d["goal"].as_str().unwrap_or("").to_uppercase();
                egui::Grid::new(("pz_grid", &p.id)).spacing([6.0, 6.0]).show(ui, |ui| {
                    for r in 1..=rows {
                        for c in 0..cols {
                            let name = format!("{}{r}", (b'A' + c as u8) as char);
                            let tag = if name == start {
                                bi(" Start", " start")
                            } else if name == goal {
                                bi(" Ziel", " goal")
                            } else if blocked.contains(&name) {
                                bi(" ✖ zu", " ✖ blocked")
                            } else {
                                ""
                            };
                            let visited = pz.path.contains(&name);
                            let b = egui::Button::new(format!("{name}{tag}")).min_size(Vec2::new(76.0, 40.0)).selected(visited);
                            if ui.add_enabled(!blocked.contains(&name), b).clicked() {
                                pz.path.push(name);
                            }
                        }
                        ui.end_row();
                    }
                });
                ui.label(format!("{}: {} → {}", bi("Weg", "Path"), start, if pz.path.is_empty() { "…".into() } else { pz.path.join(" → ") }));
                ui.horizontal(|ui| {
                    if ui.button(bi("↶ Zug zurück", "↶ Undo move")).clicked() {
                        pz.path.pop();
                    }
                    if ui.button(bi("Neu aufstellen", "Set up again")).clicked() {
                        pz.path.clear();
                    }
                });
                if !pz.path.is_empty() && check(ui) {
                    return Some(Answer::Path(pz.path.clone()));
                }
            }
            "balance" => {
                let n = d["n"].as_u64().unwrap_or(8) as usize;
                let max = d["weighings"].as_u64().unwrap_or(2) as usize;
                // Fixed for the whole attempt, also across restarts.
                let heavy = puzzles::balance_heavy(st, &p.id, n);
                // The weighings belong to the attempt too: a restart or another puzzle in between
                // never refills the budget.
                let wkey = format!("puzzle:{}:weighed", p.id);
                if pz.weighed.is_empty() {
                    pz.weighed = st.get(&wkey).map(|v| v.lines().map(String::from).collect()).unwrap_or_default();
                }
                pz.pans.resize(n, 0);
                ui.label(RichText::new(bi("Lege Päckchen links oder rechts auf die Waage:", "Put parcels on the left or right pan:")).color(COL_MUTED()));
                egui::Grid::new(("pz_pans", &p.id)).num_columns(4).show(ui, |ui| {
                    for (i, pan) in pz.pans.iter_mut().enumerate() {
                        ui.label(format!("📦 {}", i + 1));
                        for (v, t) in [(-1i8, bi("links", "left")), (0, bi("daneben", "off")), (1, bi("rechts", "right"))] {
                            if ui.radio(*pan == v, t).clicked() {
                                *pan = v;
                            }
                        }
                        ui.end_row();
                    }
                });
                let left: Vec<usize> = (0..n).filter(|&i| pz.pans[i] == -1).collect();
                let right: Vec<usize> = (0..n).filter(|&i| pz.pans[i] == 1).collect();
                let even = left.len() == right.len();
                let can = pz.weighed.len() < max && !left.is_empty() && even;
                ui.horizontal(|ui| {
                    if ui.add_enabled(can, egui::Button::new(format!("⚖ {} ({}/{max})", bi("Wiegen", "Weigh"), pz.weighed.len()))).clicked() {
                        let res = match puzzles::weigh(&left, &right, heavy) {
                            -1 => bi("links ist schwerer", "left is heavier"),
                            1 => bi("rechts ist schwerer", "right is heavier"),
                            _ => bi("beide gleich schwer", "both weigh the same"),
                        };
                        let fmt = |v: &[usize]| v.iter().map(|i| (i + 1).to_string()).collect::<Vec<_>>().join(",");
                        pz.weighed.push(format!("{} | {} → {res}", fmt(&left), fmt(&right)));
                        st.set(&wkey, &pz.weighed.join("\n"));
                    }
                    if ui.button(bi("Neu aufstellen", "Set up again")).on_hover_text(bi("Neuer Versuch, das schwere Päckchen liegt dann woanders.", "New attempt, the heavy parcel moves.")).clicked() {
                        st.del(&format!("puzzle:{}:heavy", p.id));
                        st.del(&wkey);
                        *pz = Pz { id: p.id.clone(), hard: true, ..Default::default() };
                    }
                });
                if !even && !left.is_empty() && !right.is_empty() {
                    ui.label(RichText::new(bi("Auf beide Seiten gleich viele Päckchen legen.", "Put the same number of parcels on both pans.")).color(COL_MUTED()));
                }
                for w in &pz.weighed {
                    ui.label(format!("⚖ {w}"));
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(bi("Das schwere Päckchen:", "The heavy parcel:"));
                    for i in 0..n {
                        if ui.radio(pz.picked == Some(i), format!("{}", i + 1)).clicked() {
                            pz.picked = Some(i);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(bi("Wie oft muss man mindestens wiegen, um es sicher zu finden?", "How many weighings are always enough at least?"));
                    ui.add(egui::TextEdit::singleline(&mut pz.digit).desired_width(40.0).char_limit(2));
                });
                if pz.picked.is_some() && check(ui) {
                    return Some(Answer::Balance { picked: pz.picked.unwrap_or(0), heavy, digit: pz.digit.clone() });
                }
            }
            "phrase" => {
                ui.horizontal_wrapped(|ui| {
                    if ui.add(egui::Button::new(bi("🚪 Klopfen", "🚪 Knock")).min_size(Vec2::new(110.0, 40.0))).clicked() {
                        pz.knocks += 1;
                    }
                    ui.label(format!("{}: {}", bi("Geklopft", "Knocks"), pz.knocks));
                    // One-key alternative: pick the counted knocks from a list.
                    egui::ComboBox::from_id_salt(("pz_knock", &p.id))
                        .selected_text(bi("Klopffolge wählen", "Pick knocks"))
                        .show_ui(ui, |ui| {
                            for k in 1..=7 {
                                ui.selectable_value(&mut pz.knocks, k, format!("{k}×"));
                            }
                        });
                    if ui.small_button("↺").on_hover_text(bi("Klopfen neu zählen", "Count knocks again")).clicked() {
                        pz.knocks = 0;
                    }
                });
                ui.add(egui::TextEdit::singleline(&mut pz.text).hint_text(bi("Der Satz vom Bon", "The sentence from the receipt")).desired_width(320.0).char_limit(80));
                let cards = texts(&d["cards"]);
                if !cards.is_empty() {
                    ui.label(RichText::new(bi("Oder Wortkarten der Reihe nach legen:", "Or lay word cards in order:")).color(COL_MUTED()));
                    ui.horizontal_wrapped(|ui| {
                        for (i, c) in cards.iter().enumerate() {
                            if ui.add_enabled(!pz.order.contains(&i), egui::Button::new(c)).clicked() {
                                pz.order.push(i);
                                pz.text = card_sentence(&d["cards"], &pz.order);
                            }
                        }
                        if ui.small_button("↺").clicked() {
                            pz.order.clear();
                            pz.text.clear();
                        }
                    });
                }
                if ui.button(bi("🔍 Zusammen nachsehen", "🔍 Look it up together")).clicked() {
                    pz.peek = !pz.peek;
                }
                if pz.peek {
                    Self::paper(ui, |ui| {
                        ui.label(RichText::new(receipt(st)).monospace().size(17.0));
                        ui.label(bi("Die großen Anfangsbuchstaben deiner Briefe, in der Reihenfolge der Marken.", "The big initials of your letters, in stamp order."));
                    });
                }
                if check(ui) {
                    return Some(Answer::Phrase { knocks: pz.knocks, text: pz.text.clone() });
                }
            }
            k => {
                ui.label(RichText::new(format!("? {k}")).color(COL_WARN()));
            }
        }
        None
    }

    // ---------- Post tab ----------

    /// The "✉ Post" tab of the Life dialog.
    pub fn show_post(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore) {
        let st = self.story(cfg, store, false);
        self.on_open(ui.ctx(), &st, cfg);
        if self.play.is_some() {
            self.player(ui, &st, cfg);
            return;
        }
        if let Some(sec) = self.revealed.clone() {
            self.secret_reveal(ui, &st, cfg, &sec);
        }
        self.day_cards(ui, &st, false);
        ui.horizontal_wrapped(|ui| {
            for (i, (de, en)) in SECTIONS.iter().enumerate() {
                if tab_pill(ui, i == self.section, bi(de, en)) {
                    self.section = i;
                }
            }
        });
        ui.add_space(8.0);
        match self.section {
            0 => self.mailbox(ui, &st, cfg),
            1 => self.main_story(ui, &st, cfg),
            2 => self.station(ui, &st),
            3 => self.seasons(ui, &st),
            _ => self.album(ui, &st, cfg),
        }
    }

    /// Seasons-only edition: S1–S7 with the same player, no pets, no economy, no AI.
    pub fn show_seasons(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore) {
        let st = self.story(cfg, store, true);
        self.on_open(ui.ctx(), &st, cfg);
        section_card(ui, |ui| {
            Self::heading(ui, bi("✉ Post der Jahreszeiten", "✉ Post of the seasons"));
            if self.play.is_some() {
                self.player(ui, &st, cfg);
            } else {
                self.seasons(ui, &st);
            }
        });
    }

    fn day_cards(&mut self, ui: &mut egui::Ui, st: &Story, by_post: bool) {
        let b = story::book();
        for id in st.queued_days() {
            let Some(s) = b.scene(&id) else {
                st.dismiss_day(&id);
                continue;
            };
            if st.get(&format!("daypost:{id}")).is_some() != by_post {
                continue;
            }
            section_card(ui, |ui| {
                ui.label(RichText::new(format!("☕ {}", s.title.get(is_en()))).strong().color(COL_TEXT()));
                ui.horizontal_wrapped(|ui| {
                    if accent_button(ui, if by_post { bi("✉ Lesen", "✉ Read") } else { bi("▶ Ansehen", "▶ Watch") }).clicked() {
                        st.del(&format!("daypost:{id}"));
                        self.start(st, s, false, Vec::new(), None);
                    }
                    if !by_post && ui.button(bi("Heute lieber per Post", "Rather by post today")).clicked() {
                        st.set(&format!("daypost:{id}"), "1");
                    }
                    if ui.button(bi("Heute nicht", "Not today")).clicked() {
                        if s.trigger.as_deref() == Some("visit_invite") {
                            visit_answer(st, &self.pets, false);
                        }
                        st.del(&format!("daypost:{id}"));
                        // Not "played": only today's card goes (D12 may come back another evening).
                        st.del(&format!("queued:{id}"));
                    }
                });
            });
        }
    }

    fn mailbox(&mut self, ui: &mut egui::Ui, st: &Story, cfg: &Config) {
        let en = is_en();
        if st.has_news() {
            status_badge(ui, bi("✉ Neue Post ist da", "✉ New post has arrived"), COL_ACCENT_TEXT(), COL_PANEL());
            ui.add_space(6.0);
        }
        // A queued letter whose text is not loaded: say so, it stays in the post.
        for t in st.letters_in_transit() {
            section_card(ui, |ui| {
                ui.label(RichText::new(format!("✉ {} · {t}", bi("Ein Brief ist noch unterwegs", "A letter is still on its way"))).strong().color(COL_TEXT()));
                ui.label(RichText::new(bi("Er kommt an, sobald sein Text wieder da ist.", "It arrives as soon as its text is back.")).color(COL_MUTED()));
            });
        }
        // A chapter that has not begun waits right here (on a fresh profile: the egg), so the
        // first open of the post never lands on an empty box.
        if story::book().thread("main").find(|s| st.available(s)).is_some_and(|s| !st.started(&s.id)) {
            section_card(ui, |ui| {
                Self::heading(ui, bi("📖 Ein Kapitel wartet auf dich", "📖 A chapter is waiting for you"));
                self.next_chapter(ui, st, cfg);
            });
        }
        self.day_cards(ui, st, true);
        let mut got: Vec<(i64, String)> = st.keys_with_prefix("letter:").into_iter().map(|(k, v)| (v.parse().unwrap_or(0), k[7..].to_string())).collect();
        got.sort();
        if got.is_empty() {
            section_card(ui, |ui| {
                ui.label(RichText::new(bi("Der Briefkasten ist noch leer. Nach jeder abgeschlossenen Folge kommt ein Brief.", "The mailbox is still empty. A letter arrives after every finished episode.")).color(COL_MUTED()));
            });
        }
        for (_, id) in got {
            let Some(l) = story::book().letters.iter().find(|l| l.id == id) else { continue };
            let new = self.fresh.contains(&id);
            section_card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("✉ {} · {}", l.id, l.from.get(en))).strong().color(COL_TEXT()));
                    if new {
                        status_badge(ui, bi("Neu", "New"), COL_OK(), COL_PANEL());
                    }
                });
                egui::CollapsingHeader::new(bi("Brief lesen", "Read letter")).id_salt(("letter", &l.id)).default_open(new).show(ui, |ui| {
                    Self::paper(ui, |ui| {
                        // The decorated initial is always the German original's first letter (H13).
                        let body = l.body.get(en);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(l.initial().to_string()).size(34.0).strong().color(Color32::from_rgb(150, 60, 40)));
                            let rest = match body.char_indices().find(|(_, c)| c.is_alphabetic()) {
                                Some((i, c)) if !(en && !l.body.en.is_empty()) => format!("{}{}", &body[..i], &body[i + c.len_utf8()..]),
                                _ => body.to_string(),
                            };
                            ui.label(RichText::new(rest).size(15.5));
                        });
                        if let Some(ps) = &l.ps {
                            ui.label(RichText::new(format!("PS: {}", ps.get(en))).italics());
                        }
                    });
                });
            });
        }
    }

    /// "Weiterlesen" for the next open main chapter (the egg on a fresh profile).
    fn next_chapter(&mut self, ui: &mut egui::Ui, st: &Story, cfg: &Config) {
        let Some(next) = story::book().thread("main").find(|s| st.available(s)) else { return };
        let egg = next.id == "H01" && self.stage_of("cat_mochi", cfg) == Stage::Egg;
        let text = if egg {
            bi("🥚 Hilf dem Ei beim Wackeln", "🥚 Help the egg wobble").to_string()
        } else {
            format!("▶ {} – {}", bi("Weiterlesen", "Continue reading"), next.title.get(is_en()))
        };
        if accent_button(ui, &text).clicked() {
            self.start(st, next, false, Vec::new(), None);
        }
    }

    fn main_story(&mut self, ui: &mut egui::Ui, st: &Story, cfg: &Config) {
        let b = story::book();
        let en = is_en();
        let main: Vec<&Scene> = b.thread("main").collect();
        section_card(ui, |ui| {
            Self::heading(ui, bi("📖 Kylie und die Post für später", "📖 Kylie and the post for later"));
            if main.is_empty() {
                ui.label(RichText::new(bi("Das Geschichtenbuch ist noch leer.", "The story book is still empty.")).color(COL_MUTED()));
            }
            for s in &main {
                let (mark, txt) = if st.done(&s.id) {
                    ("✔", bi("gelesen", "read"))
                } else if st.available(s) {
                    ("▶", if st.started(&s.id) { bi("angefangen", "started") } else { bi("bereit", "ready") })
                } else {
                    ("🔒", bi("noch zu", "not yet"))
                };
                ui.label(RichText::new(format!("{mark} {} · {} ({txt})", s.id, s.title.get(en))).color(COL_TEXT()));
            }
            ui.add_space(6.0);
            self.next_chapter(ui, st, cfg);
            if !st.started("H01") && !st.done("H02") && !main.is_empty() {
                if ui.button(bi("⏭ Einführung überspringen", "⏭ Skip the introduction")).on_hover_text(bi("Kapitel 1 und 2 bleiben im Album nachlesbar.", "Chapters 1 and 2 stay readable in the album.")).clicked() {
                    st.skip_intro();
                }
            }
            if st.get("intro_skipped").is_some() && !st.done("H03") {
                Self::paper(ui, |ui| {
                    ui.label(RichText::new(bi("Postregeln", "Post rules")).strong());
                    ui.label(bi(
                        "Hinter Kylies Kissen ist eine kleine gelbe Tür. Briefe kommen, wenn du die Post öffnest – nie mit Frist, nie mit Eile.",
                        "Behind Kylie’s cushion is a little yellow door. Letters come when you open the post – never with a deadline, never in a rush.",
                    ));
                });
            }
        });
    }

    fn station(&mut self, ui: &mut egui::Ui, st: &Story) {
        let b = story::book();
        let en = is_en();
        ui.horizontal(|ui| {
            status_badge(ui, bi("🪧 Heute geöffnet", "🪧 Open today"), COL_ACCENT_TEXT(), COL_PANEL());
            ui.label(RichText::new(bi("Jede Folge lässt sich hier spielen – adoptiert oder nicht.", "Every episode can be played here – adopted or not.")).color(COL_MUTED()));
        });
        ui.add_space(6.0);
        for (i, c) in CHARACTERS.iter().take(17).enumerate() {
            let t = format!("T{:02}", i + 1);
            let scenes: Vec<&Scene> = b.thread(&t).collect();
            let done = scenes.iter().filter(|s| st.done(&s.id)).count();
            let stamp = st.has_stamp(&t);
            section_card(ui, |ui| {
                ui.horizontal(|ui| {
                    let id = self.portrait(ui.ctx(), c.id);
                    ui.image((id, Vec2::splat(56.0)));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(format!("{t} · {}", c.name)).strong().color(COL_TEXT()));
                        ui.label(format!("{}: {done}/3   ·   {}", bi("Szenen", "Scenes"), if stamp { bi("📮 Marke erhalten", "📮 stamp received") } else { bi("Marke offen", "stamp open") }));
                        match scenes.iter().find(|s| st.available(s)) {
                            Some(s) => {
                                if ui.button(format!("▶ {}", s.title.get(en))).clicked() {
                                    self.start(st, s, false, Vec::new(), None);
                                }
                            }
                            None if scenes.is_empty() => {
                                ui.label(RichText::new(bi("noch keine Post", "no post yet")).color(COL_MUTED()));
                            }
                            None if done < scenes.len() => {
                                ui.label(RichText::new(bi("🔒 kommt später", "🔒 comes later")).color(COL_MUTED()));
                            }
                            None => {}
                        }
                    });
                });
            });
        }
    }

    fn seasons(&mut self, ui: &mut egui::Ui, st: &Story) {
        let b = story::book();
        let en = is_en();
        for (i, (de, eng)) in SEASON_NAMES.iter().enumerate() {
            let t = format!("S{}", i + 1);
            let seen = st.get(&format!("season:{}", SEASONS[i])).is_some();
            let scenes: Vec<&Scene> = b.thread(&t).collect();
            section_card(ui, |ui| {
                let stamp = if st.has_stamp(&t) { bi("📮 Marke erhalten", "📮 stamp received") } else { "" };
                ui.label(RichText::new(format!("{t} · {}  {stamp}", bi(de, eng))).strong().color(COL_TEXT()));
                if !seen {
                    ui.label(RichText::new(bi(
                        "Öffnet sich, sobald diese Jahreszeit einmal da war (in der Saison-Zentrale kannst du sie wählen).",
                        "Opens once this season has been here (you can pick it in the Season hub).",
                    ))
                    .color(COL_MUTED()));
                    return;
                }
                for s in &scenes {
                    if st.done(&s.id) {
                        ui.label(format!("✔ {}", s.title.get(en)));
                    } else if st.available(s) {
                        if ui.button(format!("▶ {}", s.title.get(en))).clicked() {
                            self.start(st, s, false, Vec::new(), None);
                        }
                    } else {
                        ui.label(RichText::new(format!("🔒 {}", s.title.get(en))).color(COL_MUTED()));
                    }
                }
            });
        }
    }

    fn album(&mut self, ui: &mut egui::Ui, st: &Story, cfg: &Config) {
        let b = story::book();
        let en = is_en();
        section_card(ui, |ui| {
            Self::heading(ui, bi("📮 Marken", "📮 Stamps"));
            ui.horizontal_wrapped(|ui| {
                for (i, c) in CHARACTERS.iter().take(17).enumerate() {
                    let t = format!("T{:02}", i + 1);
                    let has = st.has_stamp(&t);
                    ui.label(RichText::new(format!("[{} {}]", if has { "✔" } else { "–" }, c.name)).color(if has { COL_TEXT() } else { COL_MUTED() }));
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (i, (de, eng)) in SEASON_NAMES.iter().enumerate() {
                    let t = format!("S{}", i + 1);
                    let mark = b.thread(&t).flat_map(|s| s.steps.iter()).find_map(|x| match &x.kind {
                        StepKind::Reward { kind, mark: Some(m), .. } if kind == "stamp" => Some(m.clone()),
                        _ => None,
                    });
                    let has = st.has_stamp(&t);
                    let m = if has { mark.map_or(String::new(), |m| format!(" „{m}“")) } else { String::new() };
                    ui.label(RichText::new(format!("[{} {}{m}]", if has { "✔" } else { "–" }, bi(de, eng))).color(if has { COL_TEXT() } else { COL_MUTED() }));
                }
            });
        });
        let items = st.keys_with_prefix("item:");
        section_card(ui, |ui| {
            Self::heading(ui, bi("🎁 Andenken & Fotos", "🎁 Keepsakes & photos"));
            if items.is_empty() {
                ui.label(RichText::new(bi("Noch leer.", "Still empty.")).color(COL_MUTED()));
            }
            for (k, kind) in &items {
                let icon = match kind.as_str() {
                    "album" => "📷",
                    "furniture" => "🪑",
                    _ => "🎁",
                };
                ui.label(format!("{icon} {}", reward_label(&k[5..])));
            }
        });
        // Watch again (read-only).
        section_card(ui, |ui| {
            Self::heading(ui, bi("🔁 Noch einmal ansehen", "🔁 Watch again"));
            let first_h01 = st.get("intro_skipped").is_some() && st.get("h01_viewed").is_none();
            for s in b.scenes.iter().filter(|s| s.thread != "days" && st.done(&s.id)) {
                ui.horizontal_wrapped(|ui| {
                    if ui.button(format!("▶ {} · {}", s.id, s.title.get(en))).clicked() {
                        let may = (s.id == "H01" && first_h01).then(|| "h01_geste".to_string());
                        self.start(st, s, true, Vec::new(), may);
                    }
                    if s.id == "H12" {
                        for o in choice_opts("H10", "h10_fest") {
                            if ui.button(format!("{} – {}", bi("Anderes Schlussbild ansehen", "View another final picture"), opt_label(&o))).clicked() {
                                self.start(st, s, true, vec![("h10_fest".into(), o.v.clone())], None);
                            }
                        }
                    }
                });
            }
        });
        // "Genau hinsehen": trails first, the reveal only after pressing.
        section_card(ui, |ui| {
            Self::heading(ui, bi("🔍 Genau hinsehen", "🔍 Look closely"));
            for sec in &b.secrets {
                if st.found(&sec.id) {
                    egui::CollapsingHeader::new(format!("✨ {} · {}", sec.id, sec.hint.get(en))).id_salt(("secret", &sec.id)).show(ui, |ui| {
                        for x in sec.reveal.iter().filter(|x| x.when.as_deref().is_none_or(|c| st.cond(c))) {
                            self.line(ui, cfg, x, None);
                        }
                    });
                } else if sec.when.as_deref().is_none_or(|c| st.cond(c)) {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("{}: {}", bi("Spur", "Trail"), sec.hint.get(en))).italics().color(COL_MUTED()));
                        if ui.button(label(&sec.action, &sec.id)).clicked() {
                            st.find_secret(&sec.id);
                            self.revealed = Some(sec.id.clone());
                        }
                    });
                }
            }
        });
        // H13: the little yellow door, once everything is collected.
        if st.h13_ready() && !st.done("H13") {
            section_card(ui, |ui| {
                Self::heading(ui, bi("🚪 Die kleine gelbe Tür", "🚪 The little yellow door"));
                match (st.solved("H13CODE"), b.puzzle("H13CODE")) {
                    (false, Some(p)) => {
                        if !self.door {
                            if ui.button(bi("An der Tür lauschen", "Listen at the door")).clicked() {
                                self.door = true;
                            }
                        } else if let Some(how) = self.puzzle(ui, st, p) {
                            st.mark_solved("H13CODE", how);
                        }
                    }
                    _ => {
                        if let Some(s) = b.thread("h13").find(|s| st.available(s)) {
                            if accent_button(ui, &format!("▶ {}", s.title.get(en))).clicked() {
                                self.start(st, s, false, Vec::new(), None);
                            }
                        }
                    }
                }
            });
        }
        // Schließfach 18: its own case after H12, any order with H13.
        if st.done("H12") {
            section_card(ui, |ui| {
                Self::heading(ui, bi("🗄 Schließfach 18", "🗄 Locker 18"));
                let scenes: Vec<&Scene> = b.thread("sf18").collect();
                let done = scenes.iter().filter(|s| st.done(&s.id)).count();
                ui.label(format!("{done}/{}", scenes.len()));
                if let Some(s) = scenes.iter().find(|s| st.available(s)) {
                    if accent_button(ui, &format!("▶ {}", s.title.get(en))).clicked() {
                        self.start(st, s, false, Vec::new(), None);
                    }
                }
            });
        }
    }
}

// ---------- scene pictures ----------
//
// Small drawn moments for the key interactions. Each picture is a pure function of the saved
// state and the step being shown (nothing is written), so it survives a restart and a replay.
// Reduced motion: the same pictures as two clear static states, no sliding.

const PAPER: Color32 = Color32::from_rgb(250, 244, 228);
const INK: Color32 = Color32::from_rgb(70, 52, 36);
const WOOD: Color32 = Color32::from_rgb(176, 124, 84);
const DOOR: Color32 = Color32::from_rgb(246, 200, 64);

/// Index of the action step `id` in `s`.
fn action_at(s: &Scene, id: &str) -> Option<usize> {
    s.steps.iter().position(|x| matches!(&x.kind, StepKind::Action { id: a, .. } if a == id))
}

/// Eases towards `target`; jumps with reduced motion.
fn ease(ui: &egui::Ui, id: impl std::hash::Hash, target: f32) -> f32 {
    let t = if crate::theme::reduced_motion() { 0.0 } else { 0.6 };
    ui.ctx().animate_value_with_time(egui::Id::new(("story_pic", id)), target, t)
}

/// 0→1 over `secs` since this picture first appeared (1 at once with reduced motion).
fn since(ui: &egui::Ui, id: &str, secs: f64) -> f32 {
    if crate::theme::reduced_motion() {
        return 1.0;
    }
    let now = ui.input(|i| i.time);
    let key = egui::Id::new(("story_pic_since", id));
    let start = ui.ctx().memory_mut(|m| *m.data.get_temp_mut_or_insert_with(key, || now));
    let t = ((now - start) / secs).clamp(0.0, 1.0) as f32;
    if t < 1.0 {
        ui.ctx().request_repaint();
    }
    t
}

fn caption(p: &egui::Painter, at: egui::Pos2, text: &str) {
    p.text(at, egui::Align2::CENTER_TOP, text, egui::FontId::proportional(12.5), INK);
}

fn envelope(p: &egui::Painter, r: egui::Rect, fill: Color32) {
    p.rect_filled(r, 2.0, fill);
    p.rect_stroke(r, 2.0, Stroke::new(1.0, INK), egui::StrokeKind::Inside);
    p.line_segment([r.left_top(), r.center()], Stroke::new(1.0, INK));
    p.line_segment([r.right_top(), r.center()], Stroke::new(1.0, INK));
}

impl StoryUi {
    /// The picture for step `i` of `s`, if this moment has one. `end`: the scene's end card.
    fn picture(&mut self, ui: &mut egui::Ui, st: &Story, cfg: &Config, s: &Scene, i: usize, end: bool) {
        match s.id.as_str() {
            "H01" => {
                let Some(a) = action_at(s, "h01_rutschen") else { return };
                // From the paper strip crawling out until the star is found behind the cushion.
                if end || i + 3 < a || i > a + 3 {
                    return;
                }
                let moved = i > a || i == a && st.action_done(s, a);
                self.cushion(ui, cfg, moved, true);
            }
            "H12" => {
                // The gesture beat for "platz", and for everyone the closing beat right before the
                // yellow door is handed over ("eine Pfotenbreite neben die Tür").
                let door_at = s.steps.iter().position(|x| matches!(&x.kind, StepKind::Reward { id, .. } if id == "posttuer"));
                let gap = door_at.is_some_and(|d| i + 1 == d)
                    || s.steps.get(i).is_some_and(|x| x.when.as_deref().is_some_and(|w| w.contains("h01_geste=platz") || w.trim() == "!h01_geste"));
                if gap && !end {
                    // The remembered detail: exactly one paw width, like on the very first day.
                    self.cushion(ui, cfg, true, false);
                } else if end || action_at(s, "h12_eroeffnen").is_some_and(|a| i > a) {
                    Self::breakfast_card(ui, st);
                }
            }
            "H08" => {
                let first_note = s.steps.iter().position(|x| matches!(x.kind, StepKind::Note { .. })).unwrap_or(0);
                if end || i >= first_note {
                    Self::pigeonholes(ui, st, s, if end { s.steps.len() } else { i });
                }
            }
            _ => {}
        }
    }

    /// Kylie on her cushion. `moved`: she has slid one paw width to the left and the yellow door
    /// shows in the wood; before that the first letter creeps out from under the cushion.
    fn cushion(&mut self, ui: &mut egui::Ui, cfg: &Config, moved: bool, letter: bool) {
        let w = ui.available_width().clamp(240.0, 420.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 150.0), egui::Sense::hover());
        let tex = self.portrait(ui.ctx(), "cat_mochi");
        let baby = self.stage_of("cat_mochi", cfg) <= Stage::Baby;
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 10.0, PAPER.gamma_multiply(0.6));
        // Windowsill wood, the cushion on four buttons.
        let sill = egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - 34.0), rect.max);
        p.rect_filled(sill, 4.0, WOOD);
        let cx = rect.center().x;
        let paw = 16.0; // one paw width
        let cushion = egui::Rect::from_center_size(egui::pos2(cx, sill.top() - 6.0), Vec2::new(150.0, 22.0));
        // The yellow door in the wood, right where the cushion used to cover it.
        let shift = ease(ui, "kylie_slide", if moved { 1.0 } else { 0.0 });
        let door = egui::Rect::from_min_size(egui::pos2(cushion.right() - paw + 1.0, sill.top() + 3.0), Vec2::new(paw - 2.0, 24.0));
        if shift > 0.05 {
            p.rect_filled(door, CornerRadius { nw: 7, ne: 7, sw: 1, se: 1 }, DOOR.gamma_multiply(shift));
            p.circle_filled(egui::pos2(door.right() - 4.0, door.center().y + 3.0), 1.4, INK.gamma_multiply(shift));
        }
        let c = cushion.translate(Vec2::new(-paw * shift, 0.0));
        p.rect_filled(c, 11.0, Color32::from_rgb(236, 150, 160));
        for k in 0..4 {
            p.circle_filled(egui::pos2(c.left() + 24.0 + k as f32 * 34.0, c.center().y), 2.4, Color32::from_rgb(200, 110, 120));
        }
        // Kylie (the original calico from the renderer), smaller as a baby.
        let size = if baby { 70.0 } else { 96.0 };
        let kylie = egui::Rect::from_center_size(egui::pos2(c.center().x, c.top() - size * 0.42), Vec2::splat(size));
        p.image(tex, kylie, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        if letter && !moved {
            // The torn paper strip creeping out from under the cushion.
            let out = since(ui, "letter_out", 0.9);
            let strip = egui::Rect::from_min_size(egui::pos2(cushion.right() - 40.0 + 46.0 * out, cushion.bottom() - 4.0), Vec2::new(44.0, 10.0));
            p.rect_filled(strip, 1.0, Color32::WHITE);
            p.rect_stroke(strip, 1.0, Stroke::new(1.0, INK), egui::StrokeKind::Inside);
            caption(&p, egui::pos2(cx, rect.top() + 6.0), bi("Ein Papierstreifen kriecht unter dem Kissen hervor …", "A paper strip creeps out from under the cushion …"));
        }
        if moved {
            // The gap: exactly one paw width.
            let y = c.bottom() + 4.0;
            let (x0, x1) = (c.right(), cushion.right());
            if shift > 0.95 {
                p.line_segment([egui::pos2(x0, y), egui::pos2(x1, y)], Stroke::new(1.5, INK));
                for x in [x0, x1] {
                    p.line_segment([egui::pos2(x, y - 3.0), egui::pos2(x, y + 3.0)], Stroke::new(1.5, INK));
                }
            }
            caption(&p, egui::pos2(cx, rect.top() + 6.0), bi("Eine Pfotenbreite nach links.", "One paw width to the left."));
        }
    }

    /// H12: the first gesture, the detail on the table (H05) and the festival (H10), as one card.
    fn breakfast_card(ui: &mut egui::Ui, st: &Story) {
        let geste = match st.get("h01_geste").as_deref() {
            Some("pfote") => ("🐾", bi("Pfote mit Knopf", "Paw with a button")),
            Some("nase") => ("👃", bi("Nase an der Scheibe", "Nose on the glass")),
            _ => ("↔", bi("Eine Pfotenbreite Platz", "One paw width of room")),
        };
        let tisch = match st.get("h05_antwort").as_deref() {
            Some("seil") => ("🎀", bi("Kanne mit Seilschleife", "Pot with a rope bow")),
            Some("buch") => ("📖", bi("Buch mit Zettel", "Book with a note")),
            Some("platz") => ("☕", bi("Kleine Untertasse", "Little saucer")),
            _ => ("☕", bi("Die Messingtasse", "The brass cup")),
        };
        let fest = match st.get("h10_fest").as_deref() {
            Some("B") => ("🧺", bi("Wanderfrühstück", "Travelling breakfast")),
            Some("C") => ("🏠", bi("Fensterfrühstück", "Window breakfast")),
            _ => ("🍽", bi("Langer Tisch", "Long table")),
        };
        Self::paper(ui, |ui| {
            ui.columns(3, |cols| {
                for (col, (icon, text)) in cols.iter_mut().zip([geste, tisch, fest]) {
                    col.vertical_centered(|ui| {
                        ui.label(RichText::new(icon).size(30.0));
                        ui.label(RichText::new(text).size(13.0));
                    });
                }
            });
        });
    }

    /// H08: two pigeonholes; each real delivery click empties one and marks it delivered.
    fn pigeonholes(ui: &mut egui::Ui, st: &Story, s: &Scene, i: usize) {
        let passed = |id: &str| s.steps.iter().enumerate().any(|(k, x)| k < i && st.visible_step(s, k) && matches!(&x.kind, StepKind::Action { id: a, .. } if a == id));
        let weg = st.get("h08_weg");
        let (first, second) = (passed("h08_zustellung_1"), passed("h08_zustellung_2"));
        let milla_first = weg.as_deref() == Some("milla");
        // (label, delivered, condition crossed out by its sender)
        let holes = [
            (bi("Von Milla an Luna", "From Milla to Luna"), if milla_first { first } else { second }, milla_first),
            (bi("Von Luna an Milla", "From Luna to Milla"), if milla_first { second } else { first }, weg.as_deref() == Some("luna")),
        ];
        let w = ui.available_width().clamp(260.0, 440.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 112.0), egui::Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 8.0, WOOD);
        let cell_w = (w - 36.0) / 2.0;
        for (k, (name, delivered, crossed)) in holes.iter().enumerate() {
            let cell = egui::Rect::from_min_size(egui::pos2(rect.left() + 12.0 + k as f32 * (cell_w + 12.0), rect.top() + 10.0), Vec2::new(cell_w, 70.0));
            p.rect_filled(cell, 4.0, Color32::from_rgb(92, 62, 40));
            let env = egui::Rect::from_center_size(cell.center() + Vec2::new(0.0, 6.0), Vec2::new(64.0, 40.0));
            if *delivered {
                p.text(cell.center(), egui::Align2::CENTER_CENTER, format!("✔ {}", bi("zugestellt", "delivered")), egui::FontId::proportional(14.0), PAPER);
            } else {
                envelope(&p, env, Color32::from_rgb(120, 160, 220));
                if *crossed {
                    p.line_segment([env.left_bottom() + Vec2::new(6.0, -8.0), env.right_bottom() + Vec2::new(-6.0, -8.0)], Stroke::new(2.0, Color32::from_rgb(170, 40, 40)));
                }
            }
            caption(&p, egui::pos2(cell.center().x, cell.bottom() + 6.0), name);
        }
        if weg.as_deref() == Some("neu") {
            let third = passed("h08_neu_brief");
            p.text(rect.right_top() + Vec2::new(-8.0, 4.0), egui::Align2::RIGHT_TOP, if third { bi("✉ Guten Morgen ✔", "✉ Good morning ✔") } else { bi("✉ Guten Morgen", "✉ Good morning") }, egui::FontId::proportional(12.0), PAPER);
        }
    }
}

/// Edge symbols of a torn strip ("A · Mond | kommt bitte | Stern").
fn edge_icon(word: &str) -> &'static str {
    match norm(word).as_str() {
        "MOND" | "MOON" => "☾",
        "STERN" | "STAR" => "★",
        "BLATT" | "LEAF" => "❦",
        "GLATT" | "SMOOTH" => "▏",
        _ => "?",
    }
}

/// Order puzzles with torn strips: the laid strips side by side, edges facing each other.
fn strips(ui: &mut egui::Ui, items: &[String], order: &[usize]) {
    let parts: Vec<Vec<&str>> = order.iter().filter_map(|&i| items.get(i)).map(|t| t.split('|').map(str::trim).collect()).collect();
    if parts.is_empty() || parts.iter().any(|p| p.len() != 3) {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for p in &parts {
            let left = p[0].rsplit(' ').next().unwrap_or("");
            egui::Frame::new().fill(PAPER).stroke(Stroke::new(1.0, INK)).inner_margin(Margin::symmetric(6, 6)).show(ui, |ui| {
                ui.label(RichText::new(format!("{} {} {}", edge_icon(left), p[1], edge_icon(p[2]))).color(INK).size(14.5));
            });
        }
    });
}

/// Three windows with shutters for toggle puzzles: open = lit pane, closed = slats.
fn shutters(ui: &mut egui::Ui, names: &[String], state: &[bool]) {
    let n = state.len().max(1) as f32;
    let w = ui.available_width().clamp(220.0, 360.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 96.0), egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 6.0, Color32::from_rgb(60, 54, 70));
    let cw = w / n;
    for (k, on) in state.iter().enumerate() {
        let win = egui::Rect::from_center_size(egui::pos2(rect.left() + cw * (k as f32 + 0.5), rect.top() + 40.0), Vec2::new(cw * 0.6, 56.0));
        if *on {
            p.rect_filled(win, 4.0, Color32::from_rgb(255, 222, 130));
            p.text(win.center(), egui::Align2::CENTER_CENTER, "★", egui::FontId::proportional(22.0), INK);
        } else {
            p.rect_filled(win, 4.0, Color32::from_rgb(110, 100, 120));
            for j in 1..6 {
                let y = win.top() + j as f32 * win.height() / 6.0;
                p.line_segment([egui::pos2(win.left() + 3.0, y), egui::pos2(win.right() - 3.0, y)], Stroke::new(1.5, Color32::from_rgb(70, 62, 80)));
            }
        }
        let name = names.get(k).cloned().unwrap_or_else(|| (k + 1).to_string());
        let txt = format!("{name}: {}", if *on { bi("offen", "open") } else { bi("zu", "closed") });
        p.text(egui::pos2(win.center().x, rect.bottom() - 6.0), egui::Align2::CENTER_BOTTOM, txt, egui::FontId::proportional(12.5), PAPER);
    }
}

/// "Zug zurück" / "Neu aufstellen" for lamp and window puzzles.
fn undo_reset(ui: &mut egui::Ui, pz: &mut Pz) {
    ui.horizontal(|ui| {
        if ui.add_enabled(!pz.presses.is_empty(), egui::Button::new(bi("↶ Zug zurück", "↶ Undo move"))).clicked() {
            pz.presses.pop();
        }
        if ui.button(bi("Neu aufstellen", "Set up again")).clicked() {
            pz.presses.clear();
        }
    });
}

/// The 17 receipt fields (2-4-4-2-5) filled with the initials of the letters delivered so far.
fn receipt(st: &Story) -> String {
    let mut ls: Vec<&story::Letter> = story::book().letters.iter().collect();
    ls.sort_by(|a, b| a.id.cmp(&b.id));
    let chars: Vec<char> = ls.iter().map(|l| if st.get(&format!("letter:{}", l.id)).is_some() { l.initial() } else { '_' }).collect();
    let mut out = String::new();
    let mut it = chars.into_iter();
    for g in [2, 4, 4, 2, 5] {
        out.extend(it.by_ref().take(g));
        out.push(' ');
    }
    out.trim_end().to_string()
}

/// The H13 word cards in the order laid, as the German sentence the check expects: the English
/// labels carry glosses ("Du (you)"), so the answer is built from `de`, whatever the language.
fn card_sentence(cards: &Value, order: &[usize]) -> String {
    let de: Vec<String> = cards
        .as_array()
        .map(|a| a.iter().map(|c| c.as_str().map(String::from).unwrap_or_else(|| c["de"].as_str().unwrap_or_default().to_string())).collect())
        .unwrap_or_default();
    order.iter().filter_map(|&j| de.get(j).cloned()).collect::<Vec<_>>().join(" ")
}

/// Next step a replay shows: visible, not silent. Never writes.
fn next_visible(st: &Story, s: &Scene, from: usize) -> Option<usize> {
    (from..s.steps.len()).find(|&i| st.visible_step(s, i) && !matches!(s.steps[i].kind, StepKind::Set { .. } | StepKind::Inc { .. }))
}

/// D07: Luna asked to visit. "Gern" starts the visit right now (a confirmed click is the only
/// way a visit starts); "Heute nicht" is remembered for the day, so neither a late AI answer nor a
/// restart brings the invitation back. The post route stays open either way.
fn visit_answer(st: &Story, pets: &[Pet], yes: bool) {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    if !yes {
        st.set("visit_no", &today);
        return;
    }
    if st.get("visit_no").as_deref() == Some(today.as_str()) {
        return;
    }
    if let Some(luna) = pets.iter().find(|p| p.species == "cat_luna" && p.id != 1) {
        game::goals::invite(st.store, luna.id, chrono::Local::now().timestamp() as f64);
    }
}

/// Game facts the content conditions read (refreshed with the pet list, once a second):
/// adopted:<species>, companion, kylie_adult, stage, affordable_alt, fed, has_photo.
fn pet_facts(cfg: &Config, store: &MemoryStore, pets: &[Pet]) -> Vec<(String, String)> {
    let speed = Speed::from_cfg(cfg);
    let mut out: Vec<(String, String)> = Vec::new();
    for p in pets {
        out.push((format!("adopted:{}", p.species), "1".into()));
        if let Some(c) = CHARACTERS.iter().find(|c| c.id == p.species) {
            out.push((format!("adopted:{}", c.name.to_lowercase()), "1".into()));
        }
    }
    if story::kylie_adult(pets, speed) {
        out.push(("kylie_adult".into(), "1".into()));
    }
    if let Some(m) = pets.iter().find(|p| p.id == 1) {
        out.push(("companion".into(), m.species.clone()));
        out.push(("stage".into(), format!("{:?}", m.stage(speed).0).to_lowercase()));
        // What the shop would really sell from the purse: food is cash only, at today's price,
        // and only what this pet's age and the finds unlock (season included).
        let fav = game::shop::favorite_food(m).map(|i| i.id);
        let purse = game::money::balance(store, &m.cash_account());
        let (stage, finds) = (m.stage(speed).0, game::discoveries(store));
        let alt = game::shop::CATALOG.iter().any(|i| {
            i.kind == game::shop::Kind::Food && Some(i.id) != fav && game::shop::unlocked(i, stage, finds) && game::shop::price(cfg, i) <= purse
        });
        if alt {
            out.push(("affordable_alt".into(), "1".into()));
        }
        let midnight = chrono::Local::now().date_naive().and_hms_opt(0, 0, 0).and_then(|t| t.and_local_timezone(chrono::Local).single()).map_or(0, |t| t.timestamp());
        let fed = store
            .with_db(|db| db.query_row("SELECT COUNT(*) FROM events WHERE pet_id=?1 AND kind='eat' AND ts>=?2", rusqlite::params![m.id, midnight], |r| r.get::<_, i64>(0)))
            .is_ok_and(|n| n > 0);
        if fed {
            out.push(("fed".into(), "1".into()));
        }
    }
    let photo = Story::new(store, story::profile(cfg)).keys_with_prefix("item:").iter().any(|(_, kind)| kind == "album");
    if photo {
        out.push(("has_photo".into(), "1".into()));
    }
    out
}

impl Story<'_> {
    /// The same profile without env overrides (no preview picture, no replay flag).
    fn saved(&self) -> Story<'_> {
        Story::new(self.store, self.profile.clone())
    }
    /// The saved value, ignoring env overrides (e.g. a final picture being previewed).
    fn store_get(&self, key: &str) -> Option<String> {
        self.saved().get(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(json: &str) -> Scene {
        serde_json::from_str(json).unwrap()
    }

    fn snapshot(store: &MemoryStore) -> Vec<(String, String)> {
        store
            .with_db(|db| {
                let mut q = db.prepare("SELECT key, value FROM story ORDER BY key")?;
                let r = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
                r.collect()
            })
            .unwrap()
    }

    const SCENE: &str = r#"{"id":"X1","thread":"test","title":{"de":"Test","en":"Test"},"steps":[
        {"t":"dir","de":"Kylie gähnt.","en":"Kylie yawns."},
        {"t":"say","who":"kylie","de":"Das ist ein sehr langer Satz, den ein Baby nicht sagen würde.","en":"x"},
        {"t":"say","who":"milla","de":"Hallo.","en":"Hello."},
        {"t":"note","de":"Ein Brief.","en":"A letter."},
        {"t":"set","key":"x_set","v":"1"},
        {"t":"choice","key":"x_wahl","later":true,"opts":[{"v":"a","de":"A","en":"A","reply":[{"t":"say","who":"luna","de":"Gut.","en":"Good."}]},{"v":"post","de":"","en":""}]},
        {"t":"action","id":"h01_rutschen","de":"","en":""},
        {"t":"reward","id":"x_stamp","kind":"stamp","de":"Marke","en":"Stamp","mark":"Z"}
    ]}"#;

    fn render(u: &mut StoryUi, cfg: &Config, store: &MemoryStore, f: impl Fn(&mut StoryUi, &mut egui::Ui, &Story, &Config)) {
        let ctx = egui::Context::default();
        for _ in 0..2 {
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let st = u.story(cfg, store, false);
                    f(u, ui, &st, cfg);
                });
            });
        }
    }

    #[test]
    fn replay_writes_nothing_and_live_play_needs_clicks() {
        let store = crate::game::test_store("story_ui_replay");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        let s = scene(SCENE);
        let mut ui = StoryUi::new();
        // Live: begin only on the start click, then rendering alone never moves on.
        {
            let st = ui.story(&cfg, &store, false);
            ui.start(&st, &s, false, Vec::new(), None);
        }
        let before = snapshot(&store);
        render(&mut ui, &cfg, &store, |u, ui, st, c| u.player(ui, st, c));
        assert_eq!(snapshot(&store), before, "drawing is not confirming");
        // Walk it by "clicks".
        {
            let st = ui.story(&cfg, &store, false);
            while let Some(p) = ui.play.clone().filter(|p| !p.finished) {
                if let StepKind::Choice { key, .. } = &s.steps[p.idx].kind {
                    st.choose(key, "a");
                }
                ui.advance(&st, &s, p.idx);
            }
            assert!(st.done("X1") && st.has_stamp("x_stamp") && st.get("x_set").is_some());
            assert!(std::mem::take(&mut ui.grow_due), "a live finish is a success");
        }
        // Replay: whole walk, nothing written.
        let before = snapshot(&store);
        {
            let st = ui.story(&cfg, &store, false);
            ui.start(&st, &s, true, vec![("x_wahl".into(), "post".into())], None);
            while let Some(p) = ui.play.clone().filter(|p| !p.finished) {
                ui.advance(&st, &s, p.idx);
            }
        }
        assert!(!ui.grow_due, "a replay grows nobody");
        render(&mut ui, &cfg, &store, |u, ui, st, c| u.player(ui, st, c));
        assert_eq!(snapshot(&store), before, "replay is read-only");
    }

    #[test]
    fn every_step_and_puzzle_kind_renders() {
        let store = crate::game::test_store("story_ui_kinds");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        crate::game::adopt(&store, "Luna", "cat_luna", Stage::Baby, Speed::Normal, serde_json::json!({})).unwrap();
        let s = scene(SCENE);
        let mut u = StoryUi::new();
        for i in 0..s.steps.len() {
            u.play = Some(Play { scene: s.clone(), idx: i, replay: false, finished: false, env: Vec::new(), reply: Vec::new(), may_choose: None, profile: "main".into() });
            let before = snapshot(&store);
            render(&mut u, &cfg, &store, |u, ui, st, c| u.player(ui, st, c));
            if !matches!(s.steps[i].kind, StepKind::Set { .. }) {
                assert_eq!(snapshot(&store), before, "step {i} moved without a click");
            }
        }
        let kinds = [
            r#"{"kind":"order","data":{"items":[{"de":"a"},{"de":"b"}],"answers":[[1,0]]}}"#,
            r#"{"kind":"free","data":{"items":["a","b"]}}"#,
            r#"{"kind":"seq","data":{"symbols":["t","m","h"],"len":5,"answers":[[0,0,1,2,1]]}}"#,
            r#"{"kind":"pick","data":{"opts":["a","b"],"answer":[1]}}"#,
            r#"{"kind":"numbers","data":{"fields":["h","m"],"answers":[["0","15"]]}}"#,
            r#"{"kind":"text","data":{"shown":{"de":"XYZ"},"answers":["SCHILD"]}}"#,
            r#"{"kind":"bits","data":{"n":4,"answer":"0110"}}"#,
            r#"{"kind":"toggles","data":{"lamps":["a","b"],"buttons":[{"label":{"de":"1"},"mask":[0]}],"start":[0,0],"goal":[1,0]}}"#,
            r#"{"kind":"grid","data":{"cols":3,"rows":3,"start":"A3","goal":"C1","blocked":["B2"],"steps":4}}"#,
            r#"{"kind":"lights","data":{"start":[1,0,1,1,0,1,0,0,1],"min":5}}"#,
            r#"{"kind":"balance","data":{"n":8,"weighings":2,"answers":["2"]}}"#,
            r#"{"kind":"phrase","data":{"knock":2,"answers":["DUBISTHIERZUHAUSE"],"cards":["Du","bist"]}}"#,
            r#"{"kind":"mystery","data":{}}"#,
        ];
        for (n, k) in kinds.iter().enumerate() {
            let p: Puzzle = serde_json::from_str(&format!(
                r#"{{"id":"Q{n}","easy":{{"q":{{"de":"?"}},"opts":[{{"de":"1"}},{{"de":"2"}},{{"de":"3"}}],"answer":1}},"hard":{{"q":{{"de":"?"}},{}}},"hints":[{{"de":"h1"}},{{"de":"h2"}}],"solution":{{"de":"a\nb"}}}}"#,
                &k[1..k.len() - 1]
            ))
            .unwrap();
            for hard in [false, true] {
                u.pz = Pz { id: p.id.clone(), hard, together: 2, ..Default::default() };
                render(&mut u, &cfg, &store, |u, ui, st, _| {
                    assert!(u.puzzle(ui, st, &p).is_none());
                });
            }
        }
        // Empty book: every section draws.
        for sec in 0..SECTIONS.len() {
            u.play = None;
            u.section = sec;
            let ctx = egui::Context::default();
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| u.show_post(ui, &cfg, &store));
            });
        }
    }

    /// Every scene step and every puzzle of the real book draws without a panic or a write.
    #[test]
    fn whole_book_renders_without_moving() {
        let store = crate::game::test_store("story_ui_book");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        let b = story::book();
        let mut u = StoryUi::new();
        for s in &b.scenes {
            for i in 0..s.steps.len() {
                if matches!(s.steps[i].kind, StepKind::Set { .. } | StepKind::Inc { .. }) {
                    continue;
                }
                u.play = Some(Play { scene: s.clone(), idx: i, replay: true, finished: false, env: Vec::new(), reply: Vec::new(), may_choose: None, profile: "main".into() });
                // The M02 attempt's heavy parcel ("puzzle:…") is attempt state, not progress.
                let progress = || snapshot(&store).into_iter().filter(|(k, _)| !k.starts_with("puzzle:")).collect::<Vec<_>>();
                let before = progress();
                render(&mut u, &cfg, &store, |u, ui, st, c| u.player(ui, st, c));
                assert_eq!(progress(), before, "{} step {i}", s.id);
            }
        }
        for p in &b.puzzles {
            for hard in [false, true] {
                u.pz = Pz { id: p.id.clone(), hard, together: 9, ..Default::default() };
                render(&mut u, &cfg, &store, |u, ui, st, _| assert!(u.puzzle(ui, st, p).is_none()));
            }
        }
    }

    /// "Heute nicht" holds for the day: a later "gern" (late AI answer, restart, new dialog) never
    /// starts the visit; a "gern" on a fresh day does.
    #[test]
    fn declined_visit_never_starts() {
        let store = crate::game::test_store("story_ui_visit");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        crate::game::adopt(&store, "Luna", "cat_luna", Stage::Adult, Speed::Normal, serde_json::json!({})).unwrap();
        let now = || chrono::Local::now().timestamp() as f64;
        {
            let mut u = StoryUi::new();
            let st = u.story(&cfg, &store, false);
            visit_answer(&st, &u.pets, false);
        }
        let mut u = StoryUi::new();
        let st = u.story(&cfg, &store, false);
        visit_answer(&st, &u.pets, true);
        assert!(game::goals::visitor(&store, now()).is_none(), "declined today stays declined");
        st.set("visit_no", "2000-01-01");
        visit_answer(&st, &u.pets, true);
        assert!(game::goals::visitor(&store, now()).is_some(), "a new day, a yes: Luna comes");
    }

    /// The contract env keys reach the conditions; replays carry `replay`.
    #[test]
    fn env_facts_and_replay_flag() {
        let store = crate::game::test_store("story_ui_env");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        let mut u = StoryUi::new();
        let st = u.story(&cfg, &store, false);
        assert_eq!(st.get("companion").as_deref(), Some("cat_mochi"));
        assert!(st.get("stage").is_some() && st.cond("adopted:cat_mochi"));
        assert!(!st.cond("fed") && !st.cond("has_photo") && !st.cond("replay"));
        st.reward("foto_lichterfruehstueck", "album");
        drop(st);
        u.pets_at = None;
        let s = scene(SCENE);
        u.play = Some(Play { scene: s, idx: 0, replay: true, finished: false, env: Vec::new(), reply: Vec::new(), may_choose: None, profile: "main".into() });
        let st = u.story(&cfg, &store, false);
        assert!(st.cond("has_photo") && st.cond("replay"));
    }

    #[test]
    fn edge_symbols_in_both_languages() {
        assert_eq!(edge_icon("Mond"), edge_icon("Moon"));
        assert_eq!(edge_icon("glatt"), edge_icon("smooth"));
        assert_ne!(edge_icon("Stern"), edge_icon("Blatt"));
    }

    /// The word cards solve H13 in English too: the sentence is built from `de`.
    #[test]
    fn h13_cards_solve_in_english() {
        let p = story::book().puzzle("H13CODE").expect("H13CODE");
        let n = p.hard.data["cards"].as_array().map_or(0, Vec::len);
        let text = card_sentence(&p.hard.data["cards"], &(0..n).collect::<Vec<_>>());
        let knocks = p.hard.data["knock"].as_u64().unwrap() as usize;
        assert!(puzzles::check(p, &Answer::Phrase { knocks, text: text.clone() }, true), "{text}");
        assert_eq!(card_sentence(&serde_json::json!(["Du", "bist"]), &[1, 0]), "bist Du");
    }

    /// "Anderes Schlussbild ansehen – B": picking "warten" in the replay reaches G11's action,
    /// and nothing but the find is saved.
    #[test]
    fn replay_pick_reaches_g11() {
        let store = crate::game::test_store("story_ui_g11");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        let h12 = story::book().scene("H12").unwrap().clone();
        let mut u = StoryUi::new();
        {
            let st = u.story(&cfg, &store, false);
            u.start(&st, &h12, true, vec![("h10_fest".into(), "B".into())], None);
        }
        let before = snapshot(&store);
        let mut reached = false;
        for _ in 0..h12.steps.len() {
            let Some(p) = u.play.clone().filter(|p| !p.finished) else { break };
            let st = u.story(&cfg, &store, false);
            match &h12.steps[p.idx].kind {
                StepKind::Choice { key, opts, .. } => {
                    let want = if key == "h10_fest" { "B" } else { "warten" };
                    let o = opts.iter().find(|o| o.v == want).unwrap_or(&opts[0]).clone();
                    u.pick(&st, &h12, p.idx, key, &o);
                }
                StepKind::Action { id, .. } => {
                    reached |= id == "h12_g11";
                    u.advance(&st, &h12, p.idx);
                }
                _ => u.advance(&st, &h12, p.idx),
            }
        }
        assert!(reached, "the knock on the basket is offered");
        assert_eq!(snapshot(&store), before, "a replay pick is never saved");
    }

    /// A player opened under "main" is closed after switching to sandbox, before it can write.
    #[test]
    fn mode_switch_closes_the_player() {
        let store = crate::game::test_store("story_ui_mode");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        let s = scene(SCENE);
        let mut u = StoryUi::new();
        {
            let st = u.story(&cfg, &store, false);
            u.start(&st, &s, false, Vec::new(), None);
        }
        cfg.set_str("game.mode", "sandbox");
        let before = snapshot(&store);
        render(&mut u, &cfg, &store, |u, ui, st, c| u.player(ui, st, c));
        assert!(u.play.is_none());
        assert_eq!(snapshot(&store), before);
        // The engine refuses too: an unstarted scene is never confirmed.
        let sand = Story::new(&store, "sandbox");
        assert_eq!(sand.confirm(&s, 0), Some(0));
        assert!(!sand.started("X1"));
    }

    #[test]
    fn receipt_groups() {
        let store = crate::game::test_store("story_ui_receipt");
        let st = Story::new(&store, "main");
        let r = receipt(&st);
        assert!(r.split(' ').count() <= 5);
    }
}
