//! "Unser Tag": plans, focus together, calendars, vocabulary and why Kylie speaks up.

use super::*;
use crate::agent;
use crate::game::goals;
use crate::planner::{self, Item, Kind};
use chrono::{DateTime, Datelike, Local, NaiveDate};

#[derive(Clone, Copy, PartialEq, Default)]
enum Tab { #[default] Today, Calendar, Learn, Why }

#[derive(Default)]
pub(super) struct DayUi {
    tab: Tab,
    line: String,
    kind: usize,
    repeat: usize,
    note: String,
    hint: String,
    month: i32,
    picked: Option<NaiveDate>,
    path: String,
    url: String,
    file_status: String,
    cards_text: String,
    cards_status: String,
    flipped: bool,
    tutor: Option<PreviewTexture>,
    retry: bool,
    open_capsule: Option<i64>,
    confirm_delete: Option<i64>,
    note_draft: String,
    /// Database reads twice a second, not per frame.
    snap: Option<(std::time::Instant, Snap)>,
}

#[derive(Default)]
struct Snap { items: Vec<Item>, cards: Vec<planner::Card>, week: [i64; 7], said: Vec<agent::Said>, focus: Option<(i64, f64)>, focus_min: f64 }

const KINDS: [(Kind, &str, &str, &str, &str); 5] = [
    (Kind::Event, "📅 Termin", "📅 Event", "Zahnarzt morgen um 15 Uhr", "Dentist tomorrow at 3 pm"),
    (Kind::Task, "☑ Aufgabe", "☑ Task", "Müll rausbringen am Freitag", "Take out the bins Friday"),
    (Kind::Reminder, "⏰ Erinnerung", "⏰ Reminder", "Tee um 16:30", "Tea at 16:30"),
    (Kind::Birthday, "🎂 Geburtstag", "🎂 Birthday", "Lina 5.6.", "Lina June 5"),
    (Kind::Capsule, "💌 Zeitkapsel", "💌 Time capsule", "Für Silvester 31.12.", "For New Year’s Eve December 31"),
];

const REPEATS: [(&str, &str, &str); 5] = [("", "einmal", "once"), ("day", "täglich", "daily"), ("week", "wöchentlich", "weekly"), ("month", "monatlich", "monthly"), ("year", "jährlich", "yearly")];

fn head(ui: &mut egui::Ui, de: &str, en: &str) {
    ui.set_min_width(ui.available_width()); // all cards equally wide
    ui.label(RichText::new(bi(de, en)).strong().size(16.0).color(COL_ACCENT_TEXT()));
}

fn muted(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(COL_MUTED()).size(12.5));
}

fn icon(k: Kind) -> &'static str {
    match k { Kind::Event => "📅", Kind::Task => "☑", Kind::Reminder => "⏰", Kind::Birthday => "🎂", Kind::Capsule => "💌" }
}

impl DayUi {
    pub(super) fn reopened(&mut self) {
        self.snap = None;
        self.confirm_delete = None;
    }

    /// Example data for the screenshots.
    #[cfg(test)]
    pub(super) fn show_for_capture(&mut self, store: &MemoryStore, name: &str) {
        let now = Local::now();
        if planner::all(store).is_empty() {
            for (k, t) in [(Kind::Event, "Zahnarzt morgen um 15 Uhr"), (Kind::Event, "Mittagessen mit Lina heute um 23:30"), (Kind::Birthday, "Oma 2.1."), (Kind::Task, "Müll rausbringen am Freitag"), (Kind::Task, "Fenster putzen"), (Kind::Capsule, "Für Silvester 31.12.")] {
                planner::save(store, &planner::read_item(k, t, now.naive_local()));
            }
            planner::add_cards(store, "Hund = dog\nKatze = cat\nSchnee = snow");
            for (n, m) in [(0, 25), (1, 70), (2, 45)] { planner::add_focus(store, now.date_naive() - chrono::Duration::days(n), m) }
            agent::remember(store, &agent::Nudge { kind: agent::Kind::Break, item: None, why: "Du bist seit 75 Min. ohne richtige Pause am PC.".into(), text: "🧘 Wir sitzen schon lange. Streckst du dich kurz mit mir?".into() }, now.timestamp());
        }
        self.snap = None;
        self.tab = match name { "day_calendar" => Tab::Calendar, "day_learn" => Tab::Learn, "day_why" => Tab::Why, _ => Tab::Today };
        self.line = "Kino am Samstag um 20 Uhr".into();
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &Arc<MemoryStore>, actions: &mut Vec<DialogAction>) {
        let now = Local::now();
        if self.snap.as_ref().is_none_or(|(t, _)| t.elapsed() > Duration::from_millis(500)) {
            let ts = now.timestamp();
            self.snap = Some((std::time::Instant::now(), Snap {
                items: planner::current(store, ts), cards: planner::cards(store), week: planner::focus_week(store, now.date_naive()),
                said: agent::history(store), focus: goals::focus(store), focus_min: goals::focus_minutes(store),
            }));
        }
        let snap = self.snap.take().unwrap();
        ui.horizontal_wrapped(|ui| {
            for (t, de, en) in [(Tab::Today, "☀ Heute", "☀ Today"), (Tab::Calendar, "📅 Kalender", "📅 Calendar"), (Tab::Learn, "🃏 Lernen", "🃏 Learn"), (Tab::Why, "💬 Kylie meldet sich", "💬 Kylie speaks up")] {
                if tab_pill(ui, self.tab == t, bi(de, en)) {
                    self.tab = t;
                }
            }
        });
        ui.add_space(8.0);
        let mut changed = false;
        egui::ScrollArea::vertical().id_salt(("day", self.tab as u8)).auto_shrink([false, false]).show(ui, |ui| match self.tab {
            Tab::Today => self.today(ui, store, &snap.1, now, actions, &mut changed),
            Tab::Calendar => self.calendar(ui, cfg, store, &snap.1, now, &mut changed),
            Tab::Learn => self.learn(ui, store, &snap.1, now, actions, &mut changed),
            Tab::Why => why(ui, cfg, store, &snap.1, now, &mut changed),
        });
        // A click changed something: read again on the next frame.
        self.snap = (!changed).then_some(snap);
        if changed {
            ui.ctx().request_repaint();
        }
    }

    fn row(&mut self, ui: &mut egui::Ui, store: &MemoryStore, i: &Item, now: DateTime<Local>, changed: &mut bool) {
        ui.push_id(("plan", i.id), |ui| ui.horizontal_wrapped(|ui| {
            let time = if i.at > 0 { format!("{} · ", planner::when_text(i, now.date_naive())) } else { String::new() };
            let repeat = REPEATS.iter().find(|r| r.0 == i.repeat && !r.0.is_empty() && i.kind != Kind::Birthday).map_or(String::new(), |r| format!(" ({})", bi(r.1, r.2)));
            ui.label(RichText::new(format!("{} {time}{}{repeat}", icon(i.kind), i.title)).color(COL_TEXT()));
            if i.source != "own" {
                return; // comes from the connected calendar
            }
            if self.confirm_delete == Some(i.id) {
                if ui.small_button(bi("Wirklich löschen", "Really delete")).clicked() {
                    planner::delete(store, i.id);
                    self.confirm_delete = None;
                    *changed = true;
                }
                if ui.small_button(bi("Behalten", "Keep")).clicked() {
                    self.confirm_delete = None;
                }
            } else if ui.small_button("🗑").on_hover_text(bi("Löschen", "Delete")).clicked() {
                self.confirm_delete = Some(i.id);
            }
        }));
    }

    fn today(&mut self, ui: &mut egui::Ui, store: &MemoryStore, s: &Snap, now: DateTime<Local>, actions: &mut Vec<DialogAction>, changed: &mut bool) {
        let today = now.date_naive();
        section_card(ui, |ui| {
            head(ui, "Was steht an?", "What’s on?");
            let day = planner::on_day(&s.items, today);
            if day.is_empty() {
                muted(ui, bi("Heute ist nichts eingetragen. Zeit zum Kuscheln! 🐾", "Nothing planned today. Time to cuddle! 🐾"));
            }
            for i in &day {
                self.row(ui, store, i, now, changed);
            }
            let end = planner::midnight(today + chrono::Duration::days(1));
            for i in s.items.iter().filter(|i| matches!(i.kind, Kind::Event | Kind::Birthday | Kind::Reminder) && i.at >= end && i.at < end + 7 * 86_400).take(6) {
                self.row(ui, store, i, now, changed);
            }
        });
        self.add(ui, store, now, changed);
        self.focus(ui, store, s, now, changed);
        section_card(ui, |ui| {
            head(ui, "☑ Aufgaben", "☑ Tasks");
            let tasks: Vec<&Item> = s.items.iter().filter(|i| i.kind == Kind::Task).collect();
            if tasks.is_empty() {
                muted(ui, bi("Keine Aufgaben. Du kannst sie oben eintragen oder im Chat schreiben: „Aufgabe: Müll rausbringen“.", "No tasks. Add them above or write in the chat: “Task: take out the bins”."));
            }
            // Open ones by date (without a date last), then what is already done.
            let mut order = tasks;
            order.sort_by_key(|i| (i.done, i.at == 0, i.at));
            for i in order {
                ui.push_id(("task", i.id), |ui| ui.horizontal_wrapped(|ui| {
                    let mut done = i.done;
                    let mut text = RichText::new(&i.title).color(if done { COL_MUTED() } else { COL_TEXT() });
                    if done { text = text.strikethrough() }
                    if ui.checkbox(&mut done, text).changed() {
                        if planner::set_done(store, i.id, done) && done {
                            actions.push(DialogAction::Cheer);
                        }
                        *changed = true;
                    }
                    if i.at > 0 {
                        let late = !i.done && i.at < planner::midnight(today);
                        ui.label(RichText::new(planner::when_text(i, today)).size(12.0).color(if late { COL_WARN() } else { COL_MUTED() }));
                    }
                    if ui.small_button("🗑").on_hover_text(bi("Löschen", "Delete")).clicked() {
                        planner::delete(store, i.id);
                        *changed = true;
                    }
                }));
            }
        });
        self.capsules(ui, s, now, store, changed);
        section_card(ui, |ui| {
            head(ui, "📝 Desktop-Notizzettel", "📝 Desktop sticky notes");
            let notes = store.list_notes();
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 105.0).max(80.0);
                ui.add_sized(
                    [w, 26.0],
                    egui::TextEdit::singleline(&mut self.note_draft)
                        .hint_text(bi("Kurze Notiz an den Desktop pinnen…", "Pin a quick note to the desktop…")),
                );
                if ui.button(bi("➕ Anpinnen", "➕ Pin")).clicked() && !self.note_draft.trim().is_empty() {
                    let off = (notes.len() as i32 % 5) * 28;
                    store.create_note(&self.note_draft, "yellow", 140 + off, 140 + off);
                    self.note_draft.clear();
                    actions.push(DialogAction::StickyNotesChanged);
                    *changed = true;
                }
            });
            for mut n in notes {
                ui.push_id(("sticky_note", n.id), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let mut done = n.done;
                        let mut txt = RichText::new(&n.text).color(if done { COL_MUTED() } else { COL_TEXT() });
                        if done {
                            txt = txt.strikethrough();
                        }
                        if ui.checkbox(&mut done, txt).changed() {
                            n.done = done;
                            store.update_note(&n);
                            actions.push(DialogAction::StickyNotesChanged);
                            *changed = true;
                        }
                        if ui.small_button("🗑").on_hover_text(bi("Löschen", "Delete")).clicked() {
                            store.delete_note(n.id);
                            actions.push(DialogAction::StickyNotesChanged);
                            *changed = true;
                        }
                    });
                });
            }
        });
        section_card(ui, |ui| {
            head(ui, "🧘 Kurz strecken", "🧘 A quick stretch");
            muted(ui, bi("Eine Minute zusammen mit Kylie auf dem Desktop. Mach mit, so weit es sich gut anfühlt.", "One minute together with Kylie on the desktop. Join in as far as it feels good."));
            if ui.button(bi("▶ Mit Kylie strecken", "▶ Stretch with Kylie")).clicked() {
                actions.push(DialogAction::Stretch);
            }
        });
    }

    fn add(&mut self, ui: &mut egui::Ui, store: &MemoryStore, now: DateTime<Local>, changed: &mut bool) {
        section_card(ui, |ui| {
            head(ui, "➕ Eintragen", "➕ Add");
            ui.horizontal_wrapped(|ui| for (n, k) in KINDS.iter().enumerate() {
                if tab_pill(ui, self.kind == n, bi(k.1, k.2)) {
                    self.kind = n;
                    self.hint.clear();
                }
            });
            let k = KINDS[self.kind];
            let edit = ui.add(egui::TextEdit::singleline(&mut self.line).hint_text(bi(k.3, k.4)).desired_width(f32::INFINITY));
            if k.0 == Kind::Capsule {
                ui.add(egui::TextEdit::multiline(&mut self.note).hint_text(bi("Liebes Zukunfts-Ich …", "Dear future me …")).desired_rows(3).desired_width(f32::INFINITY));
            }
            let mut item = planner::read_item(k.0, &self.line, now.naive_local());
            if matches!(k.0, Kind::Event | Kind::Reminder) {
                ui.horizontal_wrapped(|ui| for (n, r) in REPEATS.iter().enumerate() {
                    ui.selectable_value(&mut self.repeat, n, bi(r.1, r.2));
                });
                item.repeat = REPEATS[self.repeat].0.into();
            }
            if k.0 == Kind::Capsule {
                item.note = self.note.trim().chars().take(5000).collect();
            }
            // What was understood, before anything is saved.
            let missing = if item.title.is_empty() {
                ""
            } else if item.at == 0 && k.0 != Kind::Task {
                bi("Wann? Zum Beispiel „morgen um 15 Uhr“ oder „24.12.“", "When? For example “tomorrow at 3 pm” or “December 24”")
            } else if k.0 == Kind::Capsule && item.note.is_empty() {
                bi("Schreib noch einen Brief hinein.", "Write a letter to put inside.")
            } else if k.0 == Kind::Capsule && item.at <= now.timestamp() {
                bi("Die Zeitkapsel braucht ein Datum in der Zukunft.", "The time capsule needs a date in the future.")
            } else {
                ""
            };
            if !missing.is_empty() {
                ui.label(RichText::new(missing).size(12.5).color(COL_WARN()));
            } else if item.at > 0 {
                muted(ui, &format!("{} {} · {}", icon(item.kind), item.title, planner::when_text(&item, now.date_naive())));
            } else if !self.hint.is_empty() {
                ui.label(RichText::new(&self.hint).size(12.5).color(COL_OK()));
            }
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let ready = missing.is_empty() && !item.title.is_empty();
            if (ui.add_enabled(ready, egui::Button::new(bi("Speichern", "Save"))).clicked() || enter) && ready && planner::save(store, &item) {
                self.hint = format!("✔ {}", item.title);
                self.line.clear();
                self.note.clear();
                self.repeat = 0;
                *changed = true;
            }
        });
    }

    fn focus(&mut self, ui: &mut egui::Ui, store: &MemoryStore, s: &Snap, now: DateTime<Local>, changed: &mut bool) {
        section_card(ui, |ui| {
            head(ui, "⏱ Zusammen konzentrieren", "⏱ Focus together");
            match s.focus {
                Some((_, until)) => {
                    let left = (until - now.timestamp() as f64).max(0.0);
                    let frac = 1.0 - left / (s.focus_min * 60.0);
                    ui.add(egui::ProgressBar::new(frac.clamp(0.0, 1.0) as f32).fill(COL_OK()).corner_radius(CornerRadius::same(8))
                        .text(format!("{}:{:02}", left as i64 / 60, left as i64 % 60)));
                    muted(ui, bi("Kylie sitzt neben dir und arbeitet mit. Bis zum Ende stört sie nicht.", "Kylie sits next to you and works along. She won’t disturb you until the end."));
                    if ui.button(bi("Abbrechen", "Cancel")).clicked() {
                        goals::cancel_focus(store);
                        *changed = true;
                    }
                }
                None => {
                    if crate::game::visit::trip(store).is_some() {
                        muted(ui, bi("Kylie ist gerade verreist. Ihr Köfferchen leistet dir Gesellschaft.", "Kylie is away right now. Her little suitcase keeps you company."));
                    }
                    muted(ui, bi("Kylie arbeitet still neben dir. Danach feiert ihr zusammen.", "Kylie quietly works next to you. Afterwards you celebrate together."));
                    ui.horizontal_wrapped(|ui| for m in [15.0, 25.0, 45.0, 60.0] {
                        let text = format!("▶ {m} {}", bi("Min.", "min"));
                        let hit = if m == goals::FOCUS_MIN { accent_button(ui, &text) } else { ui.button(text) };
                        if hit.on_hover_text(format!("+{}🍪", goals::focus_reward(m))).clicked() {
                            goals::start_focus(store, 1, now.timestamp() as f64, m);
                            *changed = true;
                        }
                    });
                }
            }
            ui.add_space(6.0);
            let total: i64 = s.week.iter().sum();
            ui.label(RichText::new(if is_en() { format!("This week: {total} min") } else { format!("Diese Woche: {total} Min.") }).color(COL_TEXT()));
            week_chart(ui, &s.week, now.weekday().num_days_from_monday() as usize);
        });
    }

    fn capsules(&mut self, ui: &mut egui::Ui, s: &Snap, now: DateTime<Local>, store: &MemoryStore, changed: &mut bool) {
        if !s.items.iter().any(|i| i.kind == Kind::Capsule) {
            return;
        }
        section_card(ui, |ui| {
            head(ui, "💌 Zeitkapseln", "💌 Time capsules");
            for i in s.items.iter().filter(|i| i.kind == Kind::Capsule) {
                if i.at > now.timestamp() {
                    ui.label(RichText::new(format!("🔒 {} · {}", i.title, planner::when_text(i, now.date_naive()))).color(COL_MUTED()));
                    continue;
                }
                let open = self.open_capsule == Some(i.id);
                if ui.selectable_label(open, format!("💌 {}", i.title)).clicked() {
                    self.open_capsule = (!open).then_some(i.id);
                }
                if open {
                    ui.indent(("capsule", i.id), |ui| {
                        ui.label(RichText::new(&i.note).color(COL_TEXT()).size(15.0));
                        self.row(ui, store, i, now, changed);
                    });
                }
            }
        });
    }

    fn calendar(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &Arc<MemoryStore>, s: &Snap, now: DateTime<Local>, changed: &mut bool) {
        let today = now.date_naive();
        let shift = |n: i32| {
            let first = today.with_day(1).unwrap();
            if n >= 0 { first.checked_add_months(chrono::Months::new(n as u32)) } else { first.checked_sub_months(chrono::Months::new(n.unsigned_abs())) }.unwrap_or(first)
        };
        let first = shift(self.month);
        let picked = self.picked.unwrap_or(today);
        section_card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("◀").on_hover_text(bi("Voriger Monat", "Previous month")).clicked() { self.month = (self.month - 1).max(-24) }
                const M: [(&str, &str); 12] = [("Januar", "January"), ("Februar", "February"), ("März", "March"), ("April", "April"), ("Mai", "May"), ("Juni", "June"), ("Juli", "July"), ("August", "August"), ("September", "September"), ("Oktober", "October"), ("November", "November"), ("Dezember", "December")];
                let m = M[first.month0() as usize];
                ui.label(RichText::new(format!("{} {}", bi(m.0, m.1), first.year())).strong().size(16.0).color(COL_ACCENT_TEXT()));
                if ui.button("▶").on_hover_text(bi("Nächster Monat", "Next month")).clicked() { self.month = (self.month + 1).min(24) }
                if self.month != 0 && ui.button(bi("Heute", "Today")).clicked() { (self.month, self.picked) = (0, None) }
            });
            let cell = ((ui.available_width() - 6.0 * 4.0) / 7.0).clamp(24.0, 84.0);
            egui::Grid::new("month").spacing([4.0, 4.0]).min_col_width(cell).max_col_width(cell).show(ui, |ui| {
                for d in if is_en() { ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] } else { ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"] } {
                    ui.vertical_centered(|ui| muted(ui, d));
                }
                ui.end_row();
                let start = first - chrono::Duration::days(first.weekday().num_days_from_monday() as i64);
                for n in 0..42 {
                    let d = start + chrono::Duration::days(n);
                    if n % 7 == 0 && d > first && d.month() != first.month() { break }
                    if d.month() == first.month() {
                        let busy = !planner::on_day(&s.items, d).is_empty();
                        let text = RichText::new(format!("{}{}", d.day(), if busy { " •" } else { "" }));
                        let text = if d == today { text.strong().color(COL_ACCENT_TEXT()) } else { text.color(COL_TEXT()) };
                        if ui.add_sized([cell, 28.0], egui::SelectableLabel::new(d == picked, text)).clicked() {
                            self.picked = Some(d);
                        }
                    } else {
                        ui.label("");
                    }
                    if n % 7 == 6 { ui.end_row() }
                }
            });
            ui.add_space(6.0);
            let day = planner::on_day(&s.items, picked);
            if day.is_empty() { muted(ui, bi("An diesem Tag ist nichts eingetragen.", "Nothing on this day.")) }
            for i in &day { self.row(ui, store, i, now, changed) }
        });
        section_card(ui, |ui| {
            head(ui, "🔗 Eigenen Kalender verbinden", "🔗 Connect your calendar");
            muted(ui, bi(
                "Kylie liest nur Titel und Zeiten. Sie ändert nichts, und alles bleibt auf diesem PC. Einen privaten Link findest du zum Beispiel in den Google-Kalender-Einstellungen unter „Privatadresse im iCal-Format“.",
                "Kylie only reads titles and times. She changes nothing, and everything stays on this PC. You find a private link for example in the Google Calendar settings under “Secret address in iCal format”.",
            ));
            let url = cfg.get_str("calendar.url", "");
            if url.is_empty() {
                ui.add(egui::TextEdit::singleline(&mut self.url).password(true).hint_text("https://… .ics").desired_width(f32::INFINITY));
                let good = planner::clean_url(&self.url);
                if !self.url.trim().is_empty() && good.is_none() {
                    ui.label(RichText::new(bi("Der Link muss mit https:// beginnen.", "The link must start with https://.")).size(12.5).color(COL_WARN()));
                }
                if ui.add_enabled(good.is_some(), egui::Button::new(bi("Verbinden", "Connect"))).clicked() {
                    self.sync(cfg, store, ui.ctx(), good.unwrap_or_default());
                }
            } else {
                ui.label(RichText::new(cfg.get_str("calendar.status", "")).color(COL_TEXT()));
                ui.horizontal_wrapped(|ui| {
                    if ui.button(bi("🔄 Jetzt aktualisieren", "🔄 Refresh now")).clicked() { self.sync(cfg, store, ui.ctx(), url.clone()) }
                    if ui.button(bi("Trennen und Termine entfernen", "Disconnect and remove events")).clicked() {
                        planner::disconnect(store, cfg, "link");
                        *changed = true;
                    }
                });
            }
            ui.add_space(8.0);
            ui.label(RichText::new(bi("Oder eine .ics-Datei: hierher ziehen oder den Pfad einfügen.", "Or an .ics file: drop it here or paste its path.")).color(COL_TEXT()));
            let dropped = ui.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()));
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.path).hint_text("C:\\…\\kalender.ics").desired_width((ui.available_width() - 90.0).max(140.0)));
                let typed = ui.add_enabled(!self.path.trim().is_empty(), egui::Button::new(bi("Einlesen", "Import"))).clicked();
                if let Some(p) = dropped.or(typed.then(|| self.path.trim().trim_matches('"').into())) {
                    self.file_status = match planner::import_file(store, &p, now.timestamp()) {
                        Ok(n) => format!("✔ {n} {}", bi("Termine eingelesen", "events imported")),
                        Err(e) => format!("⚠ {e}"),
                    };
                    self.path.clear();
                    *changed = true;
                }
            });
            if !self.file_status.is_empty() { ui.label(RichText::new(&self.file_status).color(COL_TEXT())); }
            if s.items.iter().any(|i| i.source == "file") && ui.button(bi("Termine aus der Datei entfernen", "Remove events from the file")).clicked() {
                planner::disconnect(store, cfg, "file");
                self.file_status.clear();
                *changed = true;
            }
        });
    }

    fn sync(&mut self, cfg: &Config, store: &Arc<MemoryStore>, ctx: &egui::Context, url: String) {
        cfg.set_str("calendar.url", &url);
        cfg.set_str("calendar.status", bi("Wird geladen …", "Loading …"));
        cfg.save();
        self.url.clear();
        let (cfg, store, ctx) = (cfg.clone(), Arc::clone(store), ctx.clone());
        std::thread::spawn(move || {
            crate::app::mind::sync_link(&store, &cfg, &url);
            cfg.save();
            ctx.request_repaint();
        });
    }

    fn learn(&mut self, ui: &mut egui::Ui, store: &MemoryStore, s: &Snap, now: DateTime<Local>, actions: &mut Vec<DialogAction>, changed: &mut bool) {
        let due: Vec<&planner::Card> = s.cards.iter().filter(|c| c.due <= now.timestamp()).collect();
        section_card(ui, |ui| {
            head(ui, "🃏 Lernen mit Kylie", "🃏 Learn with Kylie");
            ui.horizontal_wrapped(|ui| {
                let ctx = ui.ctx().clone();
                self.tutor.get_or_insert_with(PreviewTexture::new).show(ui, &ctx, "cat_mochi", &[], 86.0);
                ui.label(if self.retry {
                    bi("Wir probieren es zusammen. Weißt du noch den ersten Buchstaben?", "Let’s try together. Do you remember the first letter?")
                } else if self.flipped {
                    bi("Ich halte die Karte. Schau mal nach!", "I’ll hold the card. Take a peek!")
                } else {
                    bi("Ich decke die Antwort mit der Pfote zu.", "I’ll hide the answer under my paw.")
                });
            });
            let Some(c) = due.first() else {
                muted(ui, &if s.cards.is_empty() {
                    bi("Noch keine Karten. Trag unten deine ersten Vokabeln ein.", "No cards yet. Add your first words below.").to_string()
                } else {
                    let next = s.cards.iter().map(|c| c.due).min().unwrap_or(0);
                    let mut i = Item::new(Kind::Event, "x", next);
                    i.all_day = next - now.timestamp() > 3600;
                    format!("{} {}", bi("Alles gelernt! Weiter geht es", "All done! It continues"), planner::when_text(&i, now.date_naive()))
                });
                return;
            };
            muted(ui, &if is_en() { format!("{} cards due", due.len()) } else { format!("{} Karten sind dran", due.len()) });
            ui.vertical_centered(|ui| {
                ui.add_space(10.0);
                ui.label(RichText::new(&c.front).strong().size(24.0).color(COL_TEXT()));
                ui.add_space(6.0);
                if self.flipped {
                    ui.label(RichText::new(&c.back).size(22.0).color(COL_ACCENT_TEXT()));
                }
                ui.add_space(10.0);
            });
            ui.horizontal_wrapped(|ui| {
                if !self.flipped {
                    self.flipped = accent_button(ui, bi("Antwort zeigen", "Show answer")).clicked();
                    return;
                }
                let knew = accent_button(ui, bi("✔ Gewusst", "✔ Knew it")).clicked();
                if knew || ui.button(bi("Noch nicht", "Not yet")).clicked() {
                    self.retry = !knew;
                    planner::answer_card(store, c, knew, now);
                    if knew && due.len() == 1 { actions.push(DialogAction::Cheer) }
                    self.flipped = false;
                    *changed = true;
                }
            });
        });
        section_card(ui, |ui| {
            head(ui, "➕ Karten hinzufügen", "➕ Add cards");
            muted(ui, bi("Eine Karte pro Zeile: Hund = dog", "One card per line: dog = Hund"));
            ui.add(egui::TextEdit::multiline(&mut self.cards_text).desired_rows(4).desired_width(f32::INFINITY));
            if ui.add_enabled(!self.cards_text.trim().is_empty(), egui::Button::new(bi("Hinzufügen", "Add"))).clicked() {
                let n = planner::add_cards(store, &self.cards_text);
                self.cards_status = if n == 0 { bi("Keine neue Karte gefunden. Schreib zum Beispiel: Hund = dog", "No new card found. Write for example: dog = Hund").into() } else { format!("✔ +{n}") };
                if n > 0 { self.cards_text.clear() }
                *changed = true;
            }
            if !self.cards_status.is_empty() { muted(ui, &self.cards_status) }
        });
        if !s.cards.is_empty() {
            egui::CollapsingHeader::new(format!("{} ({})", bi("Alle Karten", "All cards"), s.cards.len())).id_salt("all_cards").show(ui, |ui| for c in &s.cards {
                ui.push_id(c.id, |ui| ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("{} = {}  {}", c.front, c.back, "●".repeat(c.level.clamp(1, 6) as usize))).color(COL_TEXT()));
                    if ui.small_button("🗑").on_hover_text(bi("Löschen", "Delete")).clicked() {
                        planner::delete_card(store, c.id);
                        *changed = true;
                    }
                }));
            });
        }
    }
}

/// Seven bars, Monday to Sunday, today in the accent colour.
fn week_chart(ui: &mut egui::Ui, week: &[i64; 7], today: usize) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width().min(420.0), 74.0), egui::Sense::hover());
    let most = week.iter().copied().max().unwrap_or(0).max(60) as f32;
    let w = rect.width() / 7.0;
    let names = if is_en() { ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] } else { ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"] };
    for (i, m) in week.iter().enumerate() {
        let x = rect.left() + w * i as f32;
        let h = (*m as f32 / most * 42.0).max(if *m > 0 { 4.0 } else { 2.0 });
        let bar = egui::Rect::from_min_max(egui::pos2(x + 4.0, rect.top() + 56.0 - h), egui::pos2(x + w - 4.0, rect.top() + 56.0));
        ui.painter().rect_filled(bar, CornerRadius::same(4), if *m == 0 { COL_BORDER() } else if i == today { COL_ACCENT() } else { COL_OK() });
        ui.painter().text(egui::pos2(x + w / 2.0, rect.bottom() - 8.0), egui::Align2::CENTER_CENTER, names[i], egui::FontId::proportional(11.0), COL_MUTED());
        if *m > 0 {
            ui.painter().text(egui::pos2(x + w / 2.0, bar.top() - 6.0), egui::Align2::CENTER_CENTER, m.to_string(), egui::FontId::proportional(10.0), COL_TEXT());
        }
    }
    let text = week.iter().zip(names).map(|(m, n)| format!("{n} {m}")).collect::<Vec<_>>().join(", ");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &text));
}

fn why(ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, s: &Snap, now: DateTime<Local>, changed: &mut bool) {
    section_card(ui, |ui| {
        head(ui, "Wann darf Kylie sich melden?", "When may Kylie speak up?");
        let toggle = |ui: &mut egui::Ui, key: &str, text: &str| {
            let mut on = cfg.get_bool(key, true);
            if ui.checkbox(&mut on, text).changed() {
                cfg.set_bool(key, on);
                cfg.save();
            }
            on
        };
        if toggle(ui, "agent.on", bi("Kylie darf von sich aus etwas sagen", "Kylie may speak up on her own")) {
            ui.indent("kinds", |ui| for k in agent::Kind::ALL.into_iter().filter(|k| *k != agent::Kind::Reminder) {
                toggle(ui, &format!("agent.{}", k.id()), k.label());
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(bi("Wie oft?", "How often?")).color(COL_TEXT()));
                let cur = cfg.get_str("daily.interaction_frequency", "calm");
                for (id, de, en) in [("calm", "selten", "rarely"), ("normal", "normal", "normal"), ("often", "oft", "often")] {
                    if tab_pill(ui, cur == id, bi(de, en)) && cur != id {
                        cfg.set_str("daily.interaction_frequency", id);
                        cfg.save();
                    }
                }
            });
            let (gap, limit) = agent::pace(cfg);
            muted(ui, &if is_en() { format!("At most {limit} times a day, with at least {gap} minutes in between. Events and reminders do not count.") } else { format!("Höchstens {limit}-mal am Tag, mit mindestens {gap} Minuten Abstand. Termine und Erinnerungen zählen nicht mit.") });
            let (mut from, mut to) = agent::quiet_hours(cfg);
            let mut lead = cfg.get_i64("agent.lead", 15).clamp(1, 120);
            let mut touched = false;
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(bi("Ruhezeit von", "Quiet from")).color(COL_TEXT()));
                touched |= ui.add(egui::DragValue::new(&mut from).range(0..=23).suffix(bi(" Uhr", ":00"))).changed();
                ui.label(RichText::new(bi("bis", "to")).color(COL_TEXT()));
                touched |= ui.add(egui::DragValue::new(&mut to).range(0..=23).suffix(bi(" Uhr", ":00"))).changed();
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(bi("Termine ankündigen", "Announce events")).color(COL_TEXT()));
                touched |= ui.add(egui::DragValue::new(&mut lead).range(1..=120).suffix(bi(" Min. vorher", " min before"))).changed();
            });
            if touched {
                cfg.set_i64("agent.quiet_from", from as i64);
                cfg.set_i64("agent.quiet_to", to as i64);
                cfg.set_i64("agent.lead", lead);
                cfg.save();
            }
        }
        muted(ui, bi("Erinnerungen, um die du selbst gebeten hast, kommen immer. In Besprechungen, beim Fokus und im Vollbild bleibt Kylie sonst still.", "Reminders you asked for always come. Otherwise Kylie stays quiet in meetings, focus sessions and full screen."));
        toggle(ui, "agent.chat_plan", bi("Im Chat darf Kylie die heutigen Termine kennen (bleibt auf diesem PC)", "Kylie may know today’s events in the chat (stays on this PC)"));
    });
    section_card(ui, |ui| {
        head(ui, "Warum hast du mich angesprochen?", "Why did you talk to me?");
        let said: Vec<&agent::Said> = s.said.iter().filter(|s| !s.text.is_empty()).take(40).collect();
        if said.is_empty() {
            muted(ui, bi("Bisher hat Kylie noch nichts von sich aus gesagt.", "Kylie has not spoken up on her own yet."));
            return;
        }
        for h in said {
            let mut i = Item::new(Kind::Event, "x", h.ts);
            i.until = h.ts;
            ui.label(RichText::new(&h.text).color(COL_TEXT()));
            muted(ui, &format!("{} · {}", planner::when_text(&i, now.date_naive()), h.why));
            ui.add_space(6.0);
        }
        if ui.button(bi("Verlauf leeren", "Clear history")).clicked() {
            agent::clear_history(store);
            *changed = true;
        }
    });
}
