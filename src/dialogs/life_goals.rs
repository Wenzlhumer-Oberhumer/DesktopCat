//! "Ziele" tab of the "Leben" page: game mode, story intro, daily/weekly tasks, focus sessions,
//! expeditions, friendships & visits, achievements and the season story book.
//! Nothing here spends the player's money or items; rewards are paid by `game::goals::tick`.

use super::*;
use crate::game::goals;
use crate::season_world::{stories, ActiveTheme};

#[derive(Default)]
pub(super) struct GoalsUi {
    pub(super) requested_mode: Option<String>,
    focus_pet: i64,
    pair: (i64, i64),
    visit_pet: i64,
    visit_confirm: Option<i64>,
    /// Floating-hearts reaction after "Zusammen spielen": (start, gain, where).
    play_fx: Option<(Instant, f64, egui::Pos2)>,
    open_story: Option<(ActiveTheme, u8)>,
    /// One `all_stats` read per 0.5 s for the achievement grid and story book (not ~90 per frame).
    stats: HashMap<String, String>,
    stats_at: Option<Instant>,
    /// Set when a click wrote to the store; `life.rs` then refreshes its snapshot.
    pub(super) changed: bool,
}

const STORY: [(&str, &str, Option<usize>); goals::STORY_STEPS] = [
    ("Sag Hallo zu {name}! Sie wohnt auf deinem Desktop – streichle sie im Tab „Tiere“.", "Say hello to {name}! She lives on your desktop – give her a pet in the “Pets” tab.", Some(0)),
    ("Füttere {name}: Den Knopf „Füttern“ findest du im Tab „Tiere“.", "Feed {name}: the “Feed” button is in the “Pets” tab.", Some(0)),
    ("Im „Laden“ gibt es Futter und Spielzeug – natürlich nur mit Spielgeld.", "The “Shop” has food and toys – play money only, of course.", Some(1)),
    ("Erwachsene Tiere können arbeiten gehen und 🍪 verdienen. Schau mal unter „Arbeit“.", "Adult pets can go to work and earn 🍪. Have a look at “Work”.", Some(3)),
    ("Fang Saison-Fundstücke auf dem Desktop – jedes öffnet ein Kapitel im Geschichtenbuch hier unten.", "Catch seasonal finds on your desktop – each one opens a chapter in the story book below.", None),
];

fn now_ts() -> f64 {
    chrono::Local::now().timestamp() as f64
}

fn title(ui: &mut egui::Ui, de: &str, en: &str) {
    ui.label(RichText::new(bi(de, en)).strong().size(16.0).color(COL_ACCENT_TEXT()));
}

fn mins(secs: f64) -> String {
    let s = secs.max(0.0) as i64;
    if s >= 3600 {
        format!("{}:{:02} h", s / 3600, (s % 3600) / 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Animated progress bar (eases towards `frac`; instant with reduced motion).
fn bar(ui: &mut egui::Ui, cfg: &Config, id: impl std::hash::Hash, frac: f64, text: String, col: Color32) {
    let v = smooth(ui.ctx(), cfg, ("goal", id), frac.clamp(0.0, 1.0) as f32, 0.6);
    ui.add(egui::ProgressBar::new(v).fill(col).text(text).corner_radius(CornerRadius::same(8)));
}

fn quest_rows(ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, weekly: bool) {
    let qs = if weekly { crate::quests::this_weeks_quests() } else { crate::quests::todays_quests() };
    for q in qs {
        let p = if weekly { crate::quests::weekly_progress(store, q) } else { crate::quests::progress(store, q) }.min(q.goal);
        let done = p >= q.goal;
        let text = format!("{}{}  {p}/{} · +{}🍪", if done { "✔ " } else { "" }, q.title(), q.goal, q.reward);
        bar(ui, cfg, (weekly, q.kind), p as f64 / q.goal as f64, text, if done { COL_OK() } else { COL_ACCENT() });
    }
}

fn pet_combo(ui: &mut egui::Ui, salt: &str, pets: &[&Pet], sel: &mut i64) {
    if !pets.iter().any(|p| p.id == *sel) {
        *sel = pets.first().map_or(0, |p| p.id);
    }
    let name = pets.iter().find(|p| p.id == *sel).map_or("", |p| p.name.as_str());
    egui::ComboBox::from_id_salt(salt).selected_text(name).show_ui(ui, |ui| {
        for p in pets {
            ui.selectable_value(sel, p.id, &p.name);
        }
    });
}

impl GoalsUi {
    /// Returns a tab to jump to (story intro "Zeig mir").
    pub(super) fn show(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, pets: &[Pet]) -> Option<usize> {
        let now = now_ts();
        let mut jump = None;
        if self.changed || self.stats_at.is_none_or(|t| t.elapsed() > Duration::from_millis(500)) {
            self.stats = store.all_stats();
            self.stats_at = Some(Instant::now());
        }
        self.modes(ui, cfg, store, &mut jump, pets);
        if self.requested_mode.is_some() {
            return None;
        }
        section_card(ui, |ui| {
            title(ui, "🎯 Heute", "🎯 Today");
            quest_rows(ui, cfg, store, false);
            let streak = store.get_stat("streak_days").and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
            if streak > 1 {
                let s = if is_en() { format!("🔥 {streak} days in a row") } else { format!("🔥 {streak} Tage in Folge") };
                ui.label(RichText::new(s).color(COL_WARN()));
            }
            ui.add_space(6.0);
            title(ui, "📅 Diese Woche", "📅 This week");
            quest_rows(ui, cfg, store, true);
        });
        self.focus(ui, cfg, store, pets, now);
        self.expeditions(ui, cfg, store, pets, now);
        self.friends(ui, cfg, store, pets, now);
        achievements(ui, &self.stats);
        self.story_book(ui, store);
        if self.changed {
            self.stats_at = None;
        }
        jump
    }

    fn modes(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, jump: &mut Option<usize>, pets: &[Pet]) {
        let cur = goals::mode(cfg);
        section_card(ui, |ui| {
            title(ui, "🎮 Spielmodus", "🎮 Game mode");
            ui.horizontal_wrapped(|ui| {
                for (id, de, en, _, _) in goals::MODES {
                    if tab_pill(ui, cur == id, bi(de, en)) && cur != id {
                        self.requested_mode = Some(id.into());
                    }
                }
            });
            if let Some((_, _, _, de, en)) = goals::MODES.iter().find(|m| m.0 == cur) {
                ui.label(RichText::new(bi(de, en)).color(COL_MUTED()).size(12.5));
            }
        });
        if self.requested_mode.is_some() {
            return;
        }
        // The story itself starts in the post (H01, the egg); this card only points there, so
        // there is one beginning. The tips below are getting-started help, not a second story.
        let st = crate::story::Story::new(store, crate::story::profile(cfg));
        if !st.done("H01") && st.get("intro_skipped").is_none() {
            section_card(ui, |ui| {
                title(ui, "📬 Kylies Geschichte beginnt in der Post", "📬 Kylie’s story begins in the post");
                ui.label(RichText::new(bi(
                    "Alles beginnt mit einem Kissen und einem Ei – und der erste Brief liegt schon bereit.",
                    "It all begins with a cushion and an egg – and the first letter is already waiting.",
                )).color(COL_TEXT()));
                if accent_button(ui, bi("✉ Zur Post", "✉ To the post")).clicked() {
                    *jump = Some(super::POST_TAB);
                }
            });
            return;
        }
        let step = goals::story_step(cfg);
        if cur != "story" || step >= goals::STORY_STEPS {
            return;
        }
        let name = pets.iter().find(|p| p.id == 1).map_or_else(|| "Kylie".to_string(), |p| p.name.clone());
        egui::Frame::new()
            .fill(COL_PANEL())
            .corner_radius(CornerRadius::same(14))
            .stroke(Stroke::new(1.5, COL_ACCENT()))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                let (de, en, tab) = STORY[step];
                let head = if is_en() { format!("📖 Getting started · {}/{}", step + 1, goals::STORY_STEPS) } else { format!("📖 Erste Schritte · {}/{}", step + 1, goals::STORY_STEPS) };
                ui.label(RichText::new(head).strong().size(16.0).color(COL_ACCENT_TEXT()));
                bar(ui, cfg, "story", step as f64 / goals::STORY_STEPS as f64, String::new(), COL_ACCENT());
                ui.label(RichText::new(bi(de, en).replace("{name}", &name)).color(COL_TEXT()).size(15.0));
                ui.horizontal_wrapped(|ui| {
                    if let Some(t) = tab {
                        if ui.button(bi("👉 Zeig mir", "👉 Show me")).clicked() {
                            *jump = Some(t);
                        }
                    }
                    if accent_button(ui, bi("✔ Weiter", "✔ Next")).clicked() {
                        goals::set_story_step(cfg, step + 1);
                        self.changed = true;
                    }
                    if ui.button(bi("Überspringen", "Skip")).clicked() {
                        goals::set_story_step(cfg, goals::STORY_STEPS);
                        self.changed = true;
                    }
                });
            });
        ui.add_space(8.0);
    }

    fn focus(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, pets: &[Pet], now: f64) {
        section_card(ui, |ui| {
            title(ui, "⏱ Fokuszeit", "⏱ Focus session");
            let name = |id: i64| pets.iter().find(|p| p.id == id).map_or_else(String::new, |p| p.name.clone());
            match goals::focus(store) {
                Some((pid, until)) => {
                    let left = until - now;
                    let dots = if reduced(cfg) { 3 } else { 1 + (now as i64 % 3) as usize };
                    let line = if is_en() {
                        format!("💻 {} is working with you{}", name(pid), ".".repeat(dots))
                    } else {
                        format!("💻 {} arbeitet mit{}", name(pid), ".".repeat(dots))
                    };
                    ui.label(RichText::new(line).color(COL_TEXT()));
                    let total = goals::focus_minutes(store) * 60.0;
                    let text = if left > 0.0 { format!("{} {}", bi("noch", "left:"), mins(left)) } else { bi("Geschafft – die Belohnung kommt gleich ✨", "Done – your reward is on its way ✨").into() };
                    bar(ui, cfg, "focus", 1.0 - left / total, text, COL_OK());
                    if left > 0.0 && ui.button(bi("Abbrechen", "Cancel")).clicked() {
                        goals::cancel_focus(store);
                        self.changed = true;
                    }
                    ui.ctx().request_repaint_after(Duration::from_secs(1));
                }
                None => {
                    ui.label(RichText::new(bi(
                        "25 Minuten konzentriert arbeiten – dein Tier arbeitet mit. Danach gibt’s 15🍪.",
                        "Work for 25 focused minutes – your pet works along. You get 15🍪 afterwards.",
                    )).color(COL_MUTED()));
                    let home: Vec<&Pet> = pets.iter().filter(|p| p.active && !goals::is_away(p, now)).collect();
                    ui.horizontal(|ui| {
                        pet_combo(ui, "focus_pet", &home, &mut self.focus_pet);
                        if accent_button(ui, bi("▶ 25 Minuten Fokus", "▶ 25-minute focus")).clicked() && self.focus_pet > 0 {
                            goals::start_focus(store, self.focus_pet, now, goals::FOCUS_MIN);
                            self.changed = true;
                        }
                    });
                }
            }
        });
    }

    fn expeditions(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, pets: &[Pet], now: f64) {
        section_card(ui, |ui| {
            title(ui, "🎒 Expeditionen", "🎒 Expeditions");
            let adopted: Vec<&Pet> = pets.iter().filter(|p| p.id != 1 && p.active).collect();
            if adopted.is_empty() {
                ui.label(RichText::new(bi(
                    "Adoptiere ein Tier im Tab „Tiere“ – Erwachsene können auf Entdeckungsreise gehen.",
                    "Adopt a pet in the “Pets” tab – adults can go exploring.",
                )).color(COL_MUTED()));
                return;
            }
            for p in adopted {
                ui.push_id(("exp", p.id), |ui| {
                    ui.label(RichText::new(&p.name).strong().color(COL_TEXT()));
                    if let Some(until) = goals::away_until(p) {
                        let trip = goals::TRIPS[(p.habits["expedition_trip"].as_u64().unwrap_or(0) as usize).min(2)];
                        let total = trip.0 as f64 * 60.0;
                        let text = if until > now {
                            format!("{} · {} {}", bi(trip.2, trip.3), bi("noch", "left:"), mins(until - now))
                        } else {
                            bi("Kommt gerade nach Hause …", "Coming home right now …").into()
                        };
                        bar(ui, cfg, ("exp", p.id), 1.0 - (until - now) / total, text, Color32::from_rgb(130, 170, 255));
                        ui.ctx().request_repaint_after(Duration::from_secs(1));
                    } else if goals::can_travel(cfg, p) {
                        ui.horizontal_wrapped(|ui| {
                            for (i, (m, _, de, en)) in goals::TRIPS.iter().enumerate() {
                                let len = if *m < 60 { format!("{m} min") } else { format!("{} h", m / 60) };
                                if ui.button(format!("{} · {len}", bi(de, en))).clicked() {
                                    goals::start_expedition(cfg, store, p.id, i, now);
                                    self.changed = true;
                                }
                            }
                        });
                    } else {
                        let why = if p.stage(Speed::from_cfg(cfg)).0.is_adult() { bi("Arbeitet gerade.", "Working right now.") } else { bi("Noch zu jung – Expeditionen ab „Erwachsen“.", "Too young – expeditions start at “Adult”.") };
                        ui.label(RichText::new(why).color(COL_MUTED()).size(12.5));
                    }
                });
            }
        });
    }

    fn friends(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, pets: &[Pet], now: f64) {
        let home: Vec<&Pet> = pets.iter().filter(|p| p.active && !goals::is_away(p, now)).collect();
        section_card(ui, |ui| {
            title(ui, "💞 Freundschaften", "💞 Friendships");
            let active: Vec<&Pet> = pets.iter().filter(|p| p.active).collect();
            if active.len() < 2 {
                ui.label(RichText::new(bi("Mit einem zweiten Tier kann eine Freundschaft entstehen.", "With a second pet, a friendship can grow.")).color(COL_MUTED()));
                return;
            }
            for (i, a) in active.iter().enumerate() {
                for b in &active[i + 1..] {
                    let h = goals::hearts(goals::affinity(store, a.id, b.id));
                    ui.label(RichText::new(format!("{} & {}  {}{}", a.name, b.name, "❤".repeat(h), "🤍".repeat(5 - h))).color(COL_TEXT()));
                }
            }
            ui.add_space(6.0);
            if home.len() >= 2 {
                ui.horizontal_wrapped(|ui| {
                    pet_combo(ui, "pair_a", &home, &mut self.pair.0);
                    ui.label("&");
                    let others: Vec<&Pet> = home.iter().copied().filter(|p| p.id != self.pair.0).collect();
                    pet_combo(ui, "pair_b", &others, &mut self.pair.1);
                    let r = accent_button(ui, bi("🤝 Zusammen spielen", "🤝 Play together"));
                    if r.clicked() && self.pair.0 != self.pair.1 {
                        let gain = goals::play_together(store, self.pair.0, self.pair.1, chrono::Local::now().date_naive());
                        self.play_fx = Some((Instant::now(), gain, r.rect.center_top()));
                        self.changed = true;
                    }
                });
            }
            self.play_reaction(ui, cfg);
            // Visits: an adopted pet joins Kylie on the desktop for 10 minutes, after a confirm click.
            ui.add_space(6.0);
            let guests: Vec<&Pet> = home.iter().copied().filter(|p| p.id != 1).collect();
            match goals::visitor(store, now) {
                Some((id, until)) => {
                    let n = pets.iter().find(|p| p.id == id).map_or("", |p| p.name.as_str());
                    let s = if is_en() { format!("🏡 {n} is visiting – {} left", mins(until - now)) } else { format!("🏡 {n} ist zu Besuch – noch {}", mins(until - now)) };
                    ui.label(RichText::new(s).color(COL_OK()));
                    if let Some(act) = goals::shared_activity(store, until) {
                        ui.horizontal(|ui| {
                            let tex = life_house::preview_piece(ui, &format!("visit:{}", act.0), false, false);
                            ui.image((tex.id(), Vec2::new(72.0, 90.0)));
                            let kylie = pets.iter().find(|p| p.id == 1).map_or("Kylie", |p| p.name.as_str());
                            ui.add(egui::Label::new(RichText::new(goals::activity_line(act, kylie, n)).color(COL_TEXT())).wrap());
                        });
                    } else if !n.is_empty() {
                        ui.label(RichText::new(bi("Eine Kleinigkeit zusammen, einmal pro Besuch:", "One little thing together, once per visit:")).color(COL_MUTED()));
                        ui.horizontal_wrapped(|ui| {
                            for act in &goals::ACTIVITIES {
                                if ui.button(bi(act.1, act.2)).clicked() {
                                    self.changed |= goals::share_activity(store, cfg, act.0, now);
                                }
                            }
                        });
                    }
                }
                // Kylie herself has to be home to have a visitor.
                None if !guests.is_empty() && guests.len() < home.len() => {
                    ui.horizontal(|ui| {
                        pet_combo(ui, "visit_pet", &guests, &mut self.visit_pet);
                        if ui.button(bi("🏡 Besuch einladen", "🏡 Invite for a visit")).clicked() && self.visit_pet > 0 {
                            self.visit_confirm = Some(self.visit_pet);
                        }
                    });
                }
                None => {}
            }
        });
        self.visit_modal(ui.ctx(), store, pets, now);
    }

    /// Hearts float up and fade (≈1.6 s); with reduced motion a calm static badge instead.
    fn play_reaction(&mut self, ui: &mut egui::Ui, cfg: &Config) {
        let Some((at, gain, pos)) = self.play_fx else { return };
        let age = at.elapsed().as_secs_f32();
        let label = if gain >= 8.0 { bi("💞 Die beiden hatten richtig Spaß!", "💞 They had a great time!") } else { bi("💗 Noch eine kleine Runde.", "💗 One more little round.") };
        if age > 2.0 {
            self.play_fx = None;
            return;
        }
        ui.label(RichText::new(format!("{label} +{gain:.0}")).color(COL_ACCENT_TEXT()));
        if !reduced(cfg) {
            let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("play_fx")));
            for k in 0..5 {
                let t = (age - k as f32 * 0.12).clamp(0.0, 1.6) / 1.6;
                let x = pos.x + (k as f32 - 2.0) * 14.0 + (t * 6.0 + k as f32).sin() * 5.0;
                let y = pos.y - t * 60.0;
                let a = ((1.0 - t) * 255.0) as u8;
                p.text(egui::pos2(x, y), egui::Align2::CENTER_CENTER, "❤", egui::FontId::proportional(14.0 + k as f32), Color32::from_rgba_unmultiplied(255, 143, 177, a));
            }
        }
        ui.ctx().request_repaint();
    }

    #[cfg(test)]
    pub(super) fn ask_visit(&mut self, pet: i64) {
        self.visit_confirm = (pet > 0).then_some(pet);
    }

    fn visit_modal(&mut self, ctx: &egui::Context, store: &MemoryStore, pets: &[Pet], now: f64) {
        let Some(id) = self.visit_confirm else { return };
        let name = |id: i64| pets.iter().find(|p| p.id == id).map_or_else(String::new, |p| p.name.clone());
        let (mut ok, mut cancel) = (false, false);
        let resp = egui::Modal::new(egui::Id::new("visit_confirm")).show(ctx, |ui| {
            ui.set_width((ctx.screen_rect().width() - 48.0).clamp(200.0, 340.0));
            ui.heading(RichText::new(bi("Besuch einladen?", "Invite for a visit?")).color(COL_ACCENT_TEXT()));
            let text = if is_en() {
                format!("{} visits {} on your desktop for 10 minutes.", name(id), name(1))
            } else {
                format!("{} besucht {} 10 Minuten lang auf deinem Desktop.", name(id), name(1))
            };
            ui.label(RichText::new(text).color(COL_TEXT()));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ok = accent_button(ui, bi("✔ Einladen", "✔ Invite")).clicked();
                cancel = ui.button(bi("Abbrechen", "Cancel")).clicked();
            });
        });
        if ok {
            goals::invite(store, id, now);
            self.changed = true;
        }
        if ok || cancel || resp.should_close() {
            self.visit_confirm = None;
        }
    }

    fn story_book(&mut self, ui: &mut egui::Ui, store: &MemoryStore) {
        section_card(ui, |ui| {
            title(ui, "📚 Saison-Geschichten", "📚 Season stories");
            ui.label(RichText::new(bi(
                "Jedes Fundstück in einer Saison-Welt öffnet ein neues Kapitel.",
                "Every find in a season world opens a new chapter.",
            )).color(COL_MUTED()).size(12.5));
            for theme in stories::THEMES {
                let pages = stories::story(theme, is_en());
                let (_, item_de, item_en) = crate::windows::collectible::item_for(theme);
                ui.horizontal_wrapped(|ui| {
                    let done = (1..=stories::CHAPTERS).all(|n| self.stats.get(&stories::key(theme, n)).map(String::as_str) == Some("2"));
                    ui.add_sized([170.0, 22.0], egui::Label::new(RichText::new(format!("{} {}", if done { "✅" } else { "📖" }, pages[0])).strong().color(COL_TEXT())));
                    for n in 1..=stories::CHAPTERS {
                        let state = self.stats.get(&stories::key(theme, n)).and_then(|v| v.parse::<u8>().ok()).unwrap_or(0);
                        match state {
                            0 => {
                                ui.label(RichText::new("🔒").color(COL_MUTED())).on_hover_text(if is_en() { format!("This world's find: {item_en}") } else { format!("Fundstück dieser Welt: {item_de}") });
                            }
                            s => {
                                let label = if s == 1 { format!("✉ {n} · {}", bi("neu", "new")) } else { format!("📄 {n}") };
                                if ui.selectable_label(self.open_story == Some((theme, n)), label).clicked() {
                                    stories::mark_read(store, theme, n);
                                    self.changed = true;
                                    self.open_story = if self.open_story == Some((theme, n)) { None } else { Some((theme, n)) };
                                }
                            }
                        }
                    }
                });
                if let Some((t, n)) = self.open_story.filter(|(t, _)| *t == theme) {
                    egui::Frame::new().fill(COL_BG()).corner_radius(CornerRadius::same(10)).inner_margin(Margin::same(10)).show(ui, |ui| {
                        ui.label(RichText::new(stories::story(t, is_en())[n as usize]).italics().color(COL_TEXT()).size(15.0));
                    });
                }
            }
        });
    }
}

fn achievements(ui: &mut egui::Ui, stats: &HashMap<String, String>) {
    use crate::achievements::ACHIEVEMENTS;
    // Same rules as `achievements::get_achievement_status`, read from the cached stats.
    let status = |a: &crate::achievements::AchievementDef| {
        let unlocked = stats.get(&format!("ach_unlocked_{}", a.id)).map(String::as_str) == Some("1");
        let cur = stats.get(a.stat).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
        (cur.min(a.target), a.target, unlocked)
    };
    section_card(ui, |ui| {
        let done = ACHIEVEMENTS.iter().filter(|a| status(a).2).count();
        let head = if is_en() { format!("🏆 Achievements · {done}/{}", ACHIEVEMENTS.len()) } else { format!("🏆 Erfolge · {done}/{}", ACHIEVEMENTS.len()) };
        ui.label(RichText::new(head).strong().size(16.0).color(COL_ACCENT_TEXT()));
        // Scrolls on its own, or the wide table would stretch every card below it.
        egui::ScrollArea::horizontal().id_salt("goal_achievements").show(ui, |ui| {
            egui::Grid::new("goal_achievements").num_columns(2).spacing([10.0, 4.0]).striped(true).show(ui, |ui| {
                for a in ACHIEVEMENTS {
                    let (cur, target, unlocked) = status(a);
                    let icon = if unlocked { a.icon } else { "🔒" };
                    ui.label(RichText::new(format!("{icon} {}", a.name())).strong().color(if unlocked { COL_ACCENT() } else { COL_MUTED() }));
                    let progress = if unlocked || target <= 1 { String::new() } else { format!("  ({cur}/{target})") };
                    ui.label(RichText::new(format!("{}{progress}", a.text())).color(if unlocked { COL_TEXT() } else { COL_MUTED() }).size(12.5));
                    ui.end_row();
                }
            });
        });
    });
}
