//! "Reisen" tab: Kylie visits a friend by code, guests from other PCs, and the postcards.

use super::*;
use crate::game::visit::{self, Guest, Postcard, FUN, GREETINGS};
use crate::game::bonds;
use crate::windows::pet_window::feelings::{self, Character, Feeling};

#[derive(Default)]
pub(super) struct VisitUi {
    gift: String,
    greet: usize,
    paste: String,
    /// "Send Kylie off" / "call her home" waiting for the player's OK.
    ask: Option<Ask>,
    fresh: Option<(String, Instant)>,
    copied: Option<(String, Instant)>,
    guest_tex: Option<PreviewTexture>,
    cards: HashMap<String, egui::TextureHandle>,
    diary_pet: i64,
    diary: Vec<bonds::Moment>,
    feelings_at: Option<(u64, u64, i64)>,
    mood: Feeling,
    face: Option<(String, Feeling, egui::TextureHandle)>,
    left_out: Option<(f64, i64)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Leave,
    Home,
    Goodbye,
}

pub(super) const CARD: (u32, u32) = (420, 264);

/// "5 h", from two days on "3 Tage" / "3 days".
fn left(secs: f64) -> String {
    let h = (secs.max(0.0) / 3600.0).ceil() as i64;
    if h >= 48 { format!("{} {}", (h + 12) / 24, bi("Tage", "days")) } else { format!("{h} h") }
}

/// All cards of this page are equally wide.
fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    section_card(ui, |ui| {
        ui.set_min_width(ui.available_width().min(700.0));
        add(ui);
    });
}

fn greeting(i: usize) -> &'static str {
    let (de, en) = GREETINGS[i.min(GREETINGS.len() - 1)];
    bi(de, en)
}

fn quoted(text: &str) -> String {
    if is_en() { format!("“{text}”") } else { format!("„{text}“") }
}

/// A painted postcard: both animals, what they did together, a stamp and a sky for the month.
pub(super) fn paint_card(card: &Postcard) -> tiny_skia::Pixmap {
    use crate::gfx::{hex, rgba, Brush, Canvas, Pen, RectF};
    use crate::sprites::{effects::heart_path, render_preview};
    use chrono::{Datelike, TimeZone};
    let (w, h) = (CARD.0 as f32, CARD.1 as f32);
    let mut pm = tiny_skia::Pixmap::new(CARD.0, CARD.1).expect("card size");
    let month = chrono::Local.timestamp_opt(card.ts as i64, 0).single().map_or(6, |d| d.month());
    let (top, low, ground) = match month {
        12 | 1 | 2 => ("#9FB8DE", "#E8EFFA", "#FBFDFF"),
        3..=5 => ("#A9DDF0", "#FBEAF1", "#A8D68F"),
        6..=8 => ("#7CC6EE", "#FFF1C9", "#8CCB74"),
        _ => ("#E7A77C", "#FBE3C0", "#C99A5B"),
    };
    let mut c = Canvas::new(&mut pm);
    c.draw_rounded_rect(RectF::new(1.0, 1.0, w - 2.0, h - 2.0), 14.0, 14.0, Some(&Brush::Solid(hex("#FFFDF6"))), Some(Pen::round(hex("#CDB9A4"), 2.0)));
    let pic = RectF::new(13.0, 13.0, w - 26.0, h - 26.0);
    c.draw_rounded_rect(pic, 8.0, 8.0, Some(&Brush::Linear { x0: 0.0, y0: pic.y, x1: 0.0, y1: pic.y + pic.h, stops: vec![(0.0, hex(top)), (1.0, hex(low))] }), None);
    let mut frame = crate::gfx::CurvePath::new();
    frame.add_rounded_rect(pic, 8.0, 8.0);
    c.save();
    c.set_clip_path(&frame);
    c.draw_ellipse_center(284.0, 66.0, 22.0, 22.0, Some(&Brush::Solid(hex("#FFF3C4"))), None);
    for (x, y, s) in [(80.0, 58.0, 1.0), (196.0, 44.0, 0.8)] {
        for (dx, r) in [(-18.0, 11.0), (0.0, 16.0), (18.0, 11.0)] {
            c.draw_ellipse_center(x + dx * s, y, r * s * 1.3, r * s, Some(&Brush::Solid(rgba(255, 255, 255, 190))), None);
        }
    }
    c.draw_ellipse_center(90.0, 262.0, 230.0, 78.0, Some(&Brush::Solid(hex(ground))), None);
    c.draw_ellipse_center(340.0, 268.0, 220.0, 80.0, Some(&Brush::Solid(hex(ground))), None);
    if matches!(month, 12 | 1 | 2) {
        for i in 0..34 {
            let (x, y) = ((i * 67 % 390) as f32 + 15.0, (i * 41 % 190) as f32 + 16.0);
            c.draw_ellipse_center(x, y, 2.0, 2.0, Some(&Brush::Solid(rgba(255, 255, 255, 220))), None);
        }
    }
    let size = 172.0;
    let y = 74.0;
    for (x, species) in [(38.0, &card.me_species), (210.0, &card.host_species)] {
        c.draw_pixmap_at(&render_preview(344, species, "", 0.4), x, y, size, size, 1.0);
    }
    for (i, did) in card.did.iter().take(2).enumerate() {
        let piece = crate::windows::furniture::render(&format!("visit:{did}"), false, false);
        let k = 0.66;
        let (pw, ph) = (piece.width() as f32 * k, piece.height() as f32 * k);
        // The first thing between them, the second at the edge.
        let x = if i == 0 { w / 2.0 - pw / 2.0 } else { 22.0 };
        c.draw_pixmap_at(&piece, x, h - 20.0 - ph, pw, ph, 1.0);
    }
    if card.did.is_empty() {
        c.draw_path(&heart_path(w / 2.0, 118.0, 11.0), Some(&Brush::Solid(hex("#FF7C9B"))), None);
    }
    c.restore();
    // Stamp with a paw, cancelled by three waves.
    c.draw_rect(RectF::new(w - 66.0, 20.0, 44.0, 52.0), Some(&Brush::Solid(hex("#FFFDF6"))), Some(Pen::round(hex("#C98AA0"), 1.6)));
    let paw = Brush::Solid(hex("#E879A8"));
    c.draw_ellipse_center(w - 44.0, 52.0, 9.0, 7.5, Some(&paw), None);
    for (dx, dy) in [(-11.0, -9.0), (0.0, -14.0), (11.0, -9.0)] {
        c.draw_ellipse_center(w - 44.0 + dx, 50.0 + dy, 4.0, 4.6, Some(&paw), None);
    }
    for i in 0..3 {
        let y = 34.0 + i as f32 * 8.0;
        c.draw_line(w - 104.0, y, w - 58.0, y + 3.0, Pen::round(rgba(90, 80, 110, 130), 1.6));
    }
    drop(c);
    pm
}

impl LifeUi {
    pub(super) fn tab_visit(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore) {
        let now = chrono::Local::now().timestamp() as f64;
        let name = self.pet_name(1);
        if self.visit.fresh.as_ref().is_some_and(|f| f.1.elapsed() > Duration::from_secs(12)) {
            self.visit.fresh = None;
        }
        if let Some((line, _)) = &self.visit.fresh {
            card(ui, |ui| {
                ui.label(RichText::new(line).size(15.0).strong().color(COL_TEXT()));
            });
        }
        if let Some(g) = visit::guest(store) {
            self.guest_card(ui, cfg, store, &g, &name, now);
        } else {
            self.trip_card(ui, cfg, store, &name, now);
        }
        self.open_card(ui, cfg, store, now);
        for (guest, code) in visit::return_codes(store) {
            card(ui, |ui| {
                let t = if is_en() { format!("💌 The way home for {guest}") } else { format!("💌 Der Heimweg für {guest}") };
                ui.label(RichText::new(t).strong().size(16.0).color(COL_ACCENT_TEXT()));
                ui.label(RichText::new(bi("Schick diesen Code zurück. Damit kommt die Postkarte an.", "Send this code back. It brings the postcard.")).color(COL_MUTED()));
                self.code_box(ui, &code);
            });
        }
        self.postcards(ui, store, &name);
        self.visit_ask(ui.ctx(), cfg, store, &name, now);
    }

    fn code_box(&mut self, ui: &mut egui::Ui, code: &str) {
        ui.add(egui::Label::new(RichText::new(code).monospace().color(COL_TEXT())).wrap().selectable(true));
        ui.horizontal_wrapped(|ui| {
            if accent_button(ui, bi("📋 Code kopieren", "📋 Copy code")).clicked() {
                ui.ctx().copy_text(code.to_string());
                self.visit.copied = Some((code.to_string(), Instant::now()));
            }
            if self.visit.copied.as_ref().is_some_and(|(c, t)| c == code && t.elapsed() < Duration::from_secs(4)) {
                ui.label(RichText::new(bi("✔ Kopiert", "✔ Copied")).color(COL_OK()));
                ui.ctx().request_repaint_after(Duration::from_secs(1));
            }
        });
    }

    /// Gift and greeting pickers, shared by the trip and the way home.
    fn pack_ui(&mut self, ui: &mut egui::Ui, store: &MemoryStore) {
        let mut stock: Vec<&'static shop::Item> = Vec::new();
        for owner in ["shared", "1"] {
            for (id, _) in money::items(store, owner) {
                if let Some(it) = shop::item(&id).filter(|i| visit::is_gift(i.id) && !stock.iter().any(|s| s.id == i.id)) {
                    stock.push(it);
                }
            }
        }
        if !stock.iter().any(|i| i.id == self.visit.gift) {
            self.visit.gift.clear();
        }
        let label = |id: &str| shop::item(id).map_or_else(|| bi("Ohne Geschenk", "No gift").to_string(), |i| format!("{} {}", i.icon, i.name()));
        let w = (ui.available_width() - 90.0).clamp(150.0, 300.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(bi("Geschenk", "Gift"));
            egui::ComboBox::from_id_salt("visit_gift").width(w).truncate().selected_text(label(&self.visit.gift)).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.visit.gift, String::new(), label(""));
                for it in stock {
                    ui.selectable_value(&mut self.visit.gift, it.id.to_string(), label(it.id));
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(bi("Gruß", "Greeting"));
            egui::ComboBox::from_id_salt("visit_greet").width(w).truncate().selected_text(greeting(self.visit.greet)).show_ui(ui, |ui| {
                for i in 0..GREETINGS.len() {
                    ui.selectable_value(&mut self.visit.greet, i, greeting(i));
                }
            });
        });
    }

    fn trip_card(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, name: &str, now: f64) {
        card(ui, |ui| {
            if let Some(t) = visit::trip(store) {
                let head = if is_en() { format!("🧳 {name} is away – {} at most", left(t.until - now)) } else { format!("🧳 {name} ist verreist – höchstens noch {}", left(t.until - now)) };
                ui.label(RichText::new(head).strong().size(16.0).color(COL_ACCENT_TEXT()));
                ui.label(RichText::new(bi(
                    "Schick diesen Code der Person, die sie besuchen soll. Kommt ein Code zurück, öffne ihn unten: Dann ist sie wieder da und bringt eine Postkarte mit.",
                    "Send this code to the person she should visit. When a code comes back, open it below: then she is home again and brings a postcard.",
                )).color(COL_TEXT()));
                if let Some(code) = visit::trip_code(store) {
                    self.code_box(ui, &code);
                }
                if ui.button(bi("🏠 Jetzt heimholen", "🏠 Bring her home now")).clicked() {
                    self.visit.ask = Some(Ask::Home);
                }
                return;
            }
            let head = if is_en() { format!("🧳 Send {name} on a visit") } else { format!("🧳 {name} auf Besuch schicken") };
            ui.label(RichText::new(head).strong().size(16.0).color(COL_ACCENT_TEXT()));
            ui.label(RichText::new(bi(
                "Sie reist als kurzer Code zu jemandem, der auch Desktop Cat hat. Im Code stehen nur Name, Aussehen, Geschenk und Gruß – keine Gespräche, keine Erinnerungen.",
                "She travels as a short code to someone who also has Desktop Cat. The code only holds her name, look, gift and greeting – no chats, no memories.",
            )).color(COL_TEXT()));
            ui.add_space(4.0);
            self.pack_ui(ui, store);
            ui.add_space(4.0);
            match visit::cannot_leave(store, cfg, now) {
                Some(why) => {
                    ui.label(RichText::new(why).color(COL_MUTED()));
                }
                None => {
                    if accent_button(ui, bi("🧳 Koffer packen", "🧳 Pack the suitcase")).clicked() {
                        self.visit.ask = Some(Ask::Leave);
                    }
                }
            }
        });
    }

    fn guest_card(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, g: &Guest, name: &str, now: f64) {
        card(ui, |ui| {
            let head = if is_en() { format!("🏡 {} is visiting – {} left", g.name, left(g.until - now)) } else { format!("🏡 {} ist zu Besuch – noch {}", g.name, left(g.until - now)) };
            ui.label(RichText::new(head).strong().size(16.0).color(COL_ACCENT_TEXT()));
            let ctx = ui.ctx().clone();
            self.visit.guest_tex.get_or_insert_with(PreviewTexture::new).show(ui, &ctx, &g.species, &[], 128.0);
            ui.label(RichText::new(quoted(greeting(g.greet))).italics().size(15.0).color(COL_TEXT()));
            if let Some(it) = shop::item(&g.gift) {
                ui.label(RichText::new(format!("🎁 {} {} – {}", it.icon, it.name(), bi("liegt in der Vorratskammer", "is in the pantry"))).color(COL_OK()));
            }
            ui.add_space(4.0);
            ui.label(RichText::new(bi("Zusammen, je einmal pro Besuch. Das kommt später auf die Postkarte:", "Together, once each per visit. It will be on the postcard:")).color(COL_MUTED()));
            ui.horizontal_wrapped(|ui| {
                for f in &FUN {
                    let done = g.did.iter().any(|d| d == f.0);
                    let label = if done { format!("✔ {}", bi(f.1, f.2)) } else { bi(f.1, f.2).to_string() };
                    if ui.add_enabled(!done, egui::Button::new(label)).clicked() {
                        if let Some(line) = visit::have_fun(store, cfg, f.0, now) {
                            self.visit.fresh = Some((line, Instant::now()));
                            self.dirty = true;
                        }
                    }
                }
            });
            ui.separator();
            let t = if is_en() { format!("What should {} take home?", g.name) } else { format!("Was soll {} mit nach Hause nehmen?", g.name) };
            ui.label(RichText::new(t).color(COL_TEXT()));
            self.pack_ui(ui, store);
            let t = if is_en() { format!("👋 Say goodbye to {}", g.name) } else { format!("👋 {} verabschieden", g.name) };
            if accent_button(ui, &t).clicked() {
                self.visit.ask = Some(Ask::Goodbye);
            }
            ui.label(RichText::new(if is_en() { format!("{name} waves from the window.") } else { format!("{name} winkt dann vom Fenster aus.") }).color(COL_MUTED()).size(12.5));
        });
    }

    fn open_card(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, now: f64) {
        card(ui, |ui| {
            ui.label(RichText::new(bi("💌 Code bekommen?", "💌 Got a code?")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            ui.label(RichText::new(bi("Füge einfach die ganze Nachricht ein.", "Just paste the whole message.")).color(COL_MUTED()));
            let width = ui.available_width().min(560.0);
            ui.add(egui::TextEdit::multiline(&mut self.visit.paste).hint_text("KYLIE-…").desired_rows(2).desired_width(width).char_limit(4000));
            let ready = !self.visit.paste.trim().is_empty();
            if ui.add_enabled(ready, egui::Button::new(bi("Öffnen", "Open"))).clicked() {
                match visit::open(store, cfg, &self.visit.paste, now) {
                    Ok(line) => {
                        self.visit.paste.clear();
                        self.visit.fresh = Some((line, Instant::now()));
                        self.dirty = true;
                    }
                    Err(why) => self.say(why, false),
                }
            }
        });
    }

    fn postcards(&mut self, ui: &mut egui::Ui, store: &MemoryStore, name: &str) {
        let cards = visit::postcards(store);
        card(ui, |ui| {
            ui.label(RichText::new(format!("{} ({})", bi("🖼 Postkarten", "🖼 Postcards"), cards.len())).strong().size(16.0).color(COL_ACCENT_TEXT()));
            if cards.is_empty() {
                let t = if is_en() { format!("The first one comes when {name} is back from a visit.") } else { format!("Die erste kommt, wenn {name} von einem Besuch zurück ist.") };
                ui.label(RichText::new(t).color(COL_MUTED()));
            }
            // ponytail: the 24 newest are painted; add pages if somebody travels that much.
            for card in cards.iter().take(24) {
                let key = format!("{}|{}", card.ts, card.host);
                let tex = self.visit.cards.entry(key).or_insert_with(|| {
                    let pm = paint_card(card);
                    let img = egui::ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data());
                    ui.ctx().load_texture("postcard", img, egui::TextureOptions::LINEAR)
                });
                let w = ui.available_width().min(CARD.0 as f32);
                ui.image((tex.id(), Vec2::new(w, w * CARD.1 as f32 / CARD.0 as f32)));
                let day = chrono::DateTime::from_timestamp(card.ts as i64, 0).map_or_else(String::new, |d| d.with_timezone(&chrono::Local).format(bi("%d.%m.%Y", "%Y-%m-%d")).to_string());
                ui.label(RichText::new(quoted(greeting(card.greet))).size(15.0).color(COL_TEXT()));
                let mut line = format!("{} & {} · {day}", card.me, card.host);
                if let Some(it) = shop::item(&card.gift) {
                    line += &format!(" · 🎁 {} {}", it.icon, it.name());
                }
                ui.label(RichText::new(line).color(COL_MUTED()));
                for did in &card.did {
                    if let Some(f) = FUN.iter().find(|f| f.0 == did) {
                        ui.label(RichText::new(goals_line(f, &card.host, &card.me)).color(COL_TEXT()).size(13.0));
                    }
                }
                ui.add_space(10.0);
            }
        });
    }

    fn visit_ask(&mut self, ctx: &egui::Context, cfg: &Config, store: &MemoryStore, name: &str, now: f64) {
        let Some(ask) = self.visit.ask else { return };
        let gift = shop::item(&self.visit.gift).map(|i| format!("{} {}", i.icon, i.name()));
        let packed = |s: &str| gift.as_ref().map_or_else(String::new, |g| format!("\n\n🎁 {g} {s}"));
        let (title, text, yes) = match ask {
            Ask::Leave if is_en() => (format!("Send {name} off?"), format!("She leaves your desktop for up to three days. A little suitcase holds her place, reminders keep coming, and you can bring her home at any time.{}", packed("goes with her.")), "✔ Off you go"),
            Ask::Leave => (format!("{name} losschicken?"), format!("Sie verlässt deinen Desktop für höchstens drei Tage. Ihr Köfferchen hält den Platz frei, Erinnerungen kommen weiter, und du kannst sie jederzeit heimholen.{}", packed("reist mit.")), "✔ Gute Reise"),
            Ask::Home if is_en() => (format!("Bring {name} home?"), "She comes back right away, without a postcard. If a code still arrives later, you can open it anyway.".into(), "✔ Come home"),
            Ask::Home => (format!("{name} heimholen?"), "Sie kommt sofort zurück, noch ohne Postkarte. Kommt später doch ein Code, kannst du ihn trotzdem öffnen.".into(), "✔ Heimholen"),
            Ask::Goodbye if is_en() => ("Say goodbye?".into(), format!("You get a code to send back. It brings the postcard.{}", packed("goes along.")), "✔ Goodbye"),
            Ask::Goodbye => ("Besuch verabschieden?".into(), format!("Du bekommst einen Code zum Zurückschicken. Er bringt die Postkarte.{}", packed("reist mit.")), "✔ Tschüss"),
        };
        let (mut ok, mut cancel) = (false, false);
        let resp = egui::Modal::new(egui::Id::new("trip_ask")).show(ctx, |ui| {
            ui.set_width((ctx.screen_rect().width() - 48.0).clamp(200.0, 360.0));
            ui.heading(RichText::new(title).color(COL_ACCENT_TEXT()));
            ui.label(RichText::new(text).color(COL_TEXT()));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ok = accent_button(ui, yes).clicked();
                cancel = ui.button(bi("Abbrechen", "Cancel")).clicked();
            });
        });
        if ok {
            let (gift, greet) = (self.visit.gift.clone(), self.visit.greet);
            let done = match ask {
                Ask::Leave => visit::start_trip(store, cfg, &gift, greet, now).map(|_| bi("🧳 Gute Reise! Der Code ist fertig.", "🧳 Have a good trip! The code is ready.").to_string()),
                Ask::Home => visit::come_home(store, cfg, now).ok_or(""),
                Ask::Goodbye => visit::send_home(store, cfg, &gift, greet, now).map(|_| bi("👋 Bis bald! Der Code für den Heimweg ist fertig.", "👋 See you soon! The code for the way home is ready.").to_string()),
            };
            match done {
                Ok(line) => {
                    self.visit.gift.clear();
                    self.visit.fresh = Some((line, Instant::now()));
                    self.dirty = true;
                }
                Err(why) if !why.is_empty() => self.say(why, false),
                Err(_) => {}
            }
        }
        if ok || cancel || resp.should_close() {
            self.visit.ask = None;
        }
    }

    fn feelings_card(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore) {
        let speed = Speed::from_cfg(cfg);
        let pets: Vec<_> = self.snap.pets.iter().filter(|p| p.active && p.stage(speed).0 != Stage::Egg).collect();
        let Some(first) = pets.first() else { return };
        let v = &mut self.visit;
        if !pets.iter().any(|p| p.id == v.diary_pet) { v.diary_pet = first.id; }
        let version = (store.mode_revision(), bonds::revision(), v.diary_pet);
        if v.feelings_at != Some(version) {
            v.feelings_at = Some(version);
            v.left_out = store.get_stat("bond:left_out").and_then(|s| {
                let (until, id) = s.split_once('|')?;
                Some((until.parse().ok()?, id.parse().ok()?))
            });
            v.diary = bonds::memories(store, v.diary_pet);
            v.mood = v.diary.first().map_or(Feeling::Calm, |m| m.feeling);
        }
        let now = chrono::Local::now().timestamp() as f64;
        let left_out = v.left_out.filter(|(until, _)| now < *until && game::enabled(cfg, "quarrels")).map(|(_, id)| id);
        if let Some(friend) = pets.iter().find(|p| Some(p.id) == left_out && !game::goals::is_away(p, now)) {
            if !first.visiting {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{} {}", friend.name, bi("würde gern mitspielen.", "would like to join in.")));
                    if ui.button(bi("Alle mitspielen lassen", "Let everyone play")).clicked() {
                        if let Some(line) = bonds::include_friend(store, friend, now) {
                            self.toast = Some((line, true, Instant::now()));
                            self.dirty = true;
                        }
                    }
                });
            }
        }
        egui::CollapsingHeader::new(bi("Gefühle und Erinnerungen", "Feelings and memories"))
            .id_salt("pet_feelings").show(ui, |ui| {
            if pets.len() > 1 {
                ui.horizontal_wrapped(|ui| {
                    for p in &pets { ui.selectable_value(&mut v.diary_pet, p.id, &p.name); }
                });
            }
            if v.diary_pet != version.2 {
                ui.ctx().request_repaint();
                return;
            }
            let Some(p) = pets.iter().find(|p| p.id == v.diary_pet) else { return };
            ui.label(format!("{} · {}", bi("Lieblingsplatz zum Schlafen", "Favourite sleeping spot"),
                Character { id: p.id, ..Default::default() }.bed()));
            ui.horizontal_wrapped(|ui| {
                ui.label(bi("Ausdruck ansehen", "Preview expression"));
                egui::ComboBox::from_id_salt("preview_feeling").selected_text(v.mood.label())
                    .width(ui.available_width().clamp(100.0, 164.0)).show_ui(ui, |ui| {
                    for f in Feeling::ALL { ui.selectable_value(&mut v.mood, f, f.label()); }
                });
            });
            if v.face.as_ref().is_none_or(|(id, f, _)| id != &p.species || *f != v.mood) {
                let img = pixmap_to_color_image(&feelings::portrait(&p.species, v.mood));
                v.face = Some((p.species.clone(), v.mood, ui.ctx().load_texture("face", img, egui::TextureOptions::LINEAR)));
            }
            if let Some((_, _, tex)) = &v.face {
                ui.image((tex.id(), Vec2::splat(ui.available_width().min(136.0))));
            }
            if v.diary.is_empty() {
                ui.label(bi("Nach einem Besuch oder einer Versöhnung findest du hier eure Erinnerungen.",
                    "After a visit or making up, your shared memories will appear here."));
            }
            for m in &v.diary {
                ui.strong(format!("{} · {}", game::goals::local_day(m.at), m.feeling.label()));
                ui.label(&m.line);
            }
            let mut visits = game::enabled(cfg, "social_visits");
            if ui.checkbox(&mut visits, bi("Freunde dürfen spontan vorbeikommen", "Allow friends to drop by")).changed() {
                cfg.set_bool("game.social_visits", visits);
                cfg.save();
            }
            ui.small(bi("Ab einem Herz kann ein eigenes Tier tagsüber mit einem Geschenk vorbeischauen. Einmal pro Tag, nur auf diesem PC.",
                "With one heart, one of your pets can visit during the day with a gift. Once a day on this PC only."));
        });
    }

    /// Quarrel card on the pets tab: what happened and three ways to help.
    pub(super) fn quarrel_card(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore) {
        self.feelings_card(ui, cfg, store);
        let Some(q) = bonds::quarrel(store) else { return };
        card(ui, |ui| {
            ui.label(RichText::new(bi("💢 Dicke Luft", "💢 Trouble in the air")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            ui.label(RichText::new(bonds::reason_line(store, &q)).color(COL_TEXT()));
            ui.label(RichText::new(bi("Hilfst du ihnen? Sonst vertragen sie sich spätestens morgen von selbst.", "Will you help? Otherwise they make up on their own by tomorrow.")).color(COL_MUTED()));
            ui.horizontal_wrapped(|ui| {
                for p in &bonds::PEACE {
                    if ui.button(bi(p.1, p.2)).clicked() {
                        match bonds::make_peace(store, p.0, chrono::Local::now().timestamp() as f64) {
                            Some(line) => self.say(line, true),
                            None => self.say(bi("In der Vorratskammer ist gerade nichts zum Teilen.", "There is nothing to share in the pantry right now."), false),
                        }
                    }
                }
            });
        });
    }
}

fn goals_line(f: &(&str, &str, &str, &str, &str), host: &str, me: &str) -> String {
    game::goals::activity_line(f, host, me)
}

#[cfg(test)]
impl LifeUi {
    /// Real states for the native captures: `travel`, `travel_away`, `travel_guest`, `quarrel`, `editor`.
    pub(crate) fn show_travel_for_capture(&mut self, cfg: &Config, store: &MemoryStore, name: &str) {
        let now = chrono::Local::now().timestamp() as f64;
        if let Some(mut k) = game::pet(store, 1) {
            k.days = 400.0;
            game::save_pet(store, &k);
        }
        (self.tab, self.dirty) = (10, true);
        let friend = game::test_store(name);
        let fcfg = Config::load(friend.path.with_file_name("config.json"));
        fcfg.set_bool("game.start_as_egg", false);
        game::ensure_kylie(&fcfg, &friend);
        if let Some(mut k) = game::pet(&friend, 1) {
            (k.name, k.species) = ("Mia".into(), crate::sprites::custom::CustomChar { pattern: "hearts".into(), worn: vec!["beanie".into()], ..crate::sprites::custom::CustomChar::preset("cat") }.id());
            game::save_pet(&friend, &k);
        }
        match name {
            "travel_away" => drop(visit::start_trip(store, cfg, "food:kibble", 0, now)),
            "travel_guest" => {
                let code = visit::trip_code(store).unwrap();
                visit::open(&friend, &fcfg, &code, now).unwrap();
                for f in ["ball", "tea"] {
                    visit::have_fun(&friend, &fcfg, f, now);
                }
                visit::open(store, cfg, &visit::send_home(&friend, &fcfg, "food:kibble", 7, now).unwrap(), now).unwrap();
                visit::open(store, cfg, &visit::start_trip(&friend, &fcfg, "food:kibble", 1, now).unwrap(), now).unwrap();
                visit::have_fun(store, cfg, "nap", now);
            }
            "travel_cards" => drop(visit::send_home(store, cfg, "", 7, now)),
            "editor" => {
                self.shelter = true;
                (self.tab, self.adopt_species, self.own.pattern) = (0, "custom".into(), "stripes".into());
                self.own.worn = vec!["beanie".into()];
            }
            "quarrel" => {
                self.shelter = false;
                let traits = serde_json::json!({});
                let id = game::adopt(store, "Pünktchen", &crate::sprites::custom::CustomChar { pattern: "spots".into(), worn: vec!["beanie".into()], ..crate::sprites::custom::CustomChar::preset("dog") }.id(), Stage::Adult, Speed::Normal, traits).unwrap();
                store.set_stat("quarrel", &serde_json::to_string(&game::bonds::Quarrel { a: 1, b: id, reason: 1, since: now }).unwrap());
                (self.tab, self.adopt_species) = (0, "custom".into());
            }
            _ => {}
        }
    }
}
