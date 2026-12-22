//! "Dorf" tab (8.0): the map and every place on it. The rules live in `game::village`, the
//! pictures in `windows::village_art`; this file only connects them with the player.
//! Everything that can be clicked in a picture also has a button below it.

use super::*;
use crate::game::village::{self, Catch, FeastState, Look, Order, Song, BEDS, BITES, CROPS, DREAMS, FEASTS, GOODS, PRIZES, RECIPES, REGULARS, STEPS, STOPS};
use crate::gfx::Canvas;
use crate::music;
use crate::windows::house::{self, Sky};
use crate::windows::village_art::{self as art, Air, Line, PLACES};
use std::hash::{Hash, Hasher};

const RIDE_SECS: f32 = 25.0;
const LIFT_SECS: f32 = 1.4;
const SWAPS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
enum Place {
    #[default]
    Map,
    Market,
    Garden,
    Beach,
    Kitchen,
    Cafe,
    Station,
    Fair,
    Band,
    Dreams,
    Feasts,
}

/// The picture on screen: its texture, when it was painted and what it showed.
struct Shot {
    tex: egui::TextureHandle,
    at: Instant,
    key: u64,
}

struct Cast {
    at: Instant,
    /// Seconds until something bites, and what.
    wait: f32,
    id: &'static str,
}

struct Trip {
    stop: usize,
    at: Instant,
    tale: (&'static str, &'static str),
    souvenir: bool,
    /// Skipped or arrived.
    over: bool,
}

enum Game {
    Cans { left: u32, hits: usize, start: Instant, thrown: Option<(Instant, f32)> },
    Cups { ball: usize, start: Instant, swaps: [usize; SWAPS], picked: Option<usize> },
    Pairs { cards: Vec<usize>, open: Vec<usize>, found: Vec<usize>, tries: i64 },
}

#[derive(Default)]
pub(super) struct VillageUi {
    place: Place,
    shot: Option<Shot>,
    look: Option<(Look, Vec<Order>, Instant)>,
    crop: usize,
    rain: Option<(usize, Instant)>,
    cast: Option<Cast>,
    up: Option<(&'static str, Instant, Catch)>,
    pot: Vec<&'static str>,
    stir: Option<Instant>,
    tale: Option<(&'static str, &'static str)>,
    trip: Option<Trip>,
    game: Option<Game>,
    song: Option<Song>,
    playing: Option<Instant>,
    feast: Option<usize>,
    dream: Option<usize>,
}

fn two(t: (&'static str, &'static str)) -> &'static str {
    bi(t.0, t.1)
}

fn now() -> f64 {
    chrono::Local::now().timestamp() as f64
}

fn title(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).strong().size(16.0).color(COL_ACCENT_TEXT()));
}

fn small(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).color(COL_MUTED()).size(12.5));
}

fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    section_card(ui, |ui| {
        ui.set_min_width(ui.available_width().min(700.0));
        add(ui);
    });
}

fn good_label(id: &str) -> String {
    if id == "fish:" {
        return bi("🐟 Fisch", "🐟 Fish").into();
    }
    village::good(id).map_or_else(|| id.to_string(), |i| format!("{} {}", i.icon, i.name()))
}

/// "1 h 20 min"
fn wait_text(secs: f64) -> String {
    let m = (secs / 60.0).ceil().max(1.0) as i64;
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// Where the three cups are after `t` seconds of shuffling: (place 0..=2, dip), and whether they rest.
fn cups_at(swaps: &[usize], t: f32, one: f32) -> ([(f32, f32); 3], bool) {
    let mut slot = [0usize, 1, 2]; // slot[cup]
    let t = t.max(0.0); // the ball is still being shown
    let done = (t / one) as usize;
    let mut out = [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)];
    for (n, left) in swaps.iter().enumerate() {
        let a = slot.iter().position(|s| s == left).unwrap_or(0);
        let b = slot.iter().position(|s| *s == left + 1).unwrap_or(1);
        if n == done {
            let k = (t / one).fract();
            let k = k * k * (3.0 - 2.0 * k);
            let dip = (k * std::f32::consts::PI).sin();
            for (cup, s) in slot.iter().enumerate() {
                out[cup] = (*s as f32, 0.0);
            }
            out[a] = (*left as f32 + k, dip);
            out[b] = (*left as f32 + 1.0 - k, -dip);
            return (out, false);
        }
        slot.swap(a, b);
    }
    for (cup, s) in slot.iter().enumerate() {
        out[cup] = (*s as f32, 0.0);
    }
    (out, true)
}

/// Controls for the quiet music; shown at home and in the rehearsal room.
pub(super) fn music_controls(ui: &mut egui::Ui, cfg: &Config) {
    let mut on = cfg.get_bool("music.on", false);
    if ui.checkbox(&mut on, bi("🎶 Leise Musik im Hintergrund", "🎶 Quiet music in the background")).changed() {
        cfg.set_bool("music.on", on);
        cfg.save();
    }
    if on {
        let mut own = cfg.get_bool("music.band", false);
        if ui.checkbox(&mut own, bi("Das Lied der Band spielen", "Play the band’s song")).changed() {
            cfg.set_bool("music.band", own);
            cfg.save();
        }
        let mut v = cfg.get_i64("music.volume", 35).clamp(0, 100);
        let r = ui.add(egui::Slider::new(&mut v, 0..=100).suffix(" %").text(bi("Lautstärke", "Volume")));
        if r.changed() {
            cfg.set_i64("music.volume", v);
        }
        if r.drag_stopped() || r.lost_focus() {
            cfg.save();
        }
        if !cfg.get_bool("pet.sound_enabled", true) {
            ui.label(RichText::new(bi("Alle Töne sind gerade ausgeschaltet (Einstellungen).", "All sounds are switched off at the moment (settings).")).color(COL_WARN()).size(12.5));
        }
    }
    small(ui, bi(
        "Passt zu Jahreszeit und Laune. Pausiert im Vollbild und bei Besprechungen, nachts nur ganz ruhige Stücke.",
        "Fits the season and her mood. Pauses in full screen and meetings; only very calm pieces at night.",
    ));
}

impl LifeUi {
    pub(super) fn tab_village(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore) {
        let now = now();
        if self.dirty || self.village.look.as_ref().is_none_or(|l| l.2.elapsed() > Duration::from_secs(1)) {
            village::arrive(store, now);
            self.village.look = Some((Look::new(store), village::orders(store, now), Instant::now()));
        }
        let Some((look, orders, _)) = self.village.look.take() else { return };
        ui.set_max_width(ui.available_width().min(730.0));
        let place = self.village.place;
        if place != Place::Map {
            let name = match place {
                Place::Dreams => bi("💭 Kylies Träume", "💭 Kylie’s dreams"),
                Place::Feasts => bi("🎉 Feste im Jahr", "🎉 Festivals of the year"),
                p => ICONS.iter().find(|i| i.0 == Some(p)).map_or("", |i| two(i.1)),
            };
            ui.horizontal(|ui| {
                if ui.button(bi("◀ Dorf", "◀ Village")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Backspace)) && ui.memory(|m| m.focused().is_none()) {
                    self.leave(cfg);
                }
                ui.label(RichText::new(name).strong().size(18.0).color(COL_TEXT()));
            });
            ui.add_space(4.0);
        }
        match place {
            Place::Map => self.village_map(ui, cfg, &look, &orders, now),
            Place::Market => self.village_market(ui, cfg, &look),
            Place::Garden => self.village_garden(ui, cfg, store, &look, now),
            Place::Beach => self.village_beach(ui, cfg, store, &look, now),
            Place::Kitchen => self.village_kitchen(ui, cfg, store, &look, now),
            Place::Cafe => self.village_cafe(ui, cfg, store, &look, &orders, now),
            Place::Station => self.village_station(ui, cfg, store, &look, now),
            Place::Fair => self.village_fair(ui, cfg, store, &look, now),
            Place::Band => self.village_band(ui, cfg, store, now),
            Place::Dreams => self.village_dreams(ui, cfg, &look),
            Place::Feasts => self.village_feasts(ui, cfg, store, &look, now),
        }
        // Actions set `dirty` through `say`; the next frame then reads everything again.
        self.village.look = Some((look, orders, Instant::now().checked_sub(if self.dirty { Duration::from_secs(2) } else { Duration::ZERO }).unwrap_or_else(Instant::now)));
    }

    fn leave(&mut self, cfg: &Config) {
        if self.village.playing.is_some() {
            music::rehearse(cfg, None);
        }
        // Plans stay (chosen seed, song); everything that was going on ends.
        let (crop, song) = (self.village.crop, self.village.song);
        self.village = VillageUi { crop, song, ..Default::default() };
        self.dirty = true;
    }

    /// Paints a picture at `fps` (still with reduced motion, until `key` changes) and shows it.
    fn scene(&mut self, ui: &mut egui::Ui, cfg: &Config, size: (f32, f32), fps: f32, key: impl Hash, paint: impl FnOnce(&mut Canvas, &Air)) -> egui::Response {
        let w = ui.available_width().clamp(200.0, 728.0).min(size.0 * 1.6);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, w * size.1 / size.0), egui::Sense::click());
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        let still = reduced(cfg);
        // Sharp on big screens, but never more than twice the drawing's own size.
        let k = (w * ui.ctx().pixels_per_point() / size.0).clamp(0.5, 2.0);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (key, self.village.place, (k * 50.0) as i32, size.0 as i32).hash(&mut h);
        let key = h.finish();
        // In the background twice a second is enough.
        let fps = if ui.input(|i| i.focused) || cfg!(test) { fps } else { 2.0 };
        let old = self.village.shot.as_ref().is_none_or(|s| s.key != key || s.at.elapsed().as_secs_f32() > if still { 30.0 } else { 0.95 / fps });
        if old {
            let theme = crate::season_world::SeasonTheme::from_str(&cfg.get_str("season_world.theme", "auto")).resolve_now();
            let air = Air {
                t: if still { 2.0 } else { ui.input(|i| i.time) as f32 % 3600.0 },
                theme,
                fall: house::fall_for(theme, None),
                sky: Sky::now(),
                worn: cfg.get_str("fun.worn", ""),
            };
            if let Some(mut pm) = tiny_skia::Pixmap::new((size.0 * k) as u32, (size.1 * k) as u32) {
                let mut c = Canvas::new(&mut pm);
                c.scale(k, k);
                paint(&mut c, &air);
                drop(c);
                let img = pixmap_to_color_image(&pm);
                match &mut self.village.shot {
                    Some(s) => {
                        s.tex.set(img, egui::TextureOptions::LINEAR);
                        (s.at, s.key) = (Instant::now(), key);
                    }
                    None => self.village.shot = Some(Shot { tex: ui.ctx().load_texture("village", img, egui::TextureOptions::LINEAR), at: Instant::now(), key }),
                }
            }
        }
        if let Some(s) = &self.village.shot {
            egui::Image::new(&s.tex).corner_radius(CornerRadius::same(12)).paint_at(ui, rect);
        }
        if !still {
            ui.ctx().request_repaint_after(Duration::from_secs_f32(1.0 / fps));
        }
        resp
    }

    /// Where in the drawing the pointer is.
    fn spot(resp: &egui::Response, size: (f32, f32)) -> Option<(f32, f32)> {
        let p = resp.hover_pos()?;
        Some(((p.x - resp.rect.left()) / resp.rect.width() * size.0, (p.y - resp.rect.top()) / resp.rect.height() * size.1))
    }

    // ---------- map ----------

    fn village_map(&mut self, ui: &mut egui::Ui, cfg: &Config, look: &Look, orders: &[Order], now: f64) {
        let ripe = (0..BEDS).any(|i| look.bed(i).is_some_and(|b| b.progress(now) >= 1.0));
        let guest = orders.iter().any(|o| !o.served && look.stock(o.dish) > 0);
        let mut news = [false; 9];
        for (i, (id, _, _)) in PLACES.iter().enumerate() {
            news[i] = match *id {
                "post" => self.news.0,
                "garden" => ripe,
                "cafe" => guest,
                "station" => look.train_waits(now),
                _ => false,
            };
        }
        let feast = FEASTS.iter().position(|f| matches!(village::feast_state(look, f, now), FeastState::Today(_)));
        // The picture answers to the pointer one frame later, which nobody can see.
        let hover_id = egui::Id::new("village_hover");
        let hover: Option<usize> = ui.data(|d| d.get_temp(hover_id)).flatten();
        let resp = self.scene(ui, cfg, (art::W, art::H), 12.0, (hover, news), |c, air| art::map(c, air, hover, &news, true));
        let at = Self::spot(&resp, (art::W, art::H)).and_then(|(x, y)| {
            PLACES
                .iter()
                .enumerate()
                .map(|(i, p)| (i, (p.2.0 - x).hypot(p.2.1 - 22.0 - y)))
                .filter(|p| p.1 < 52.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|p| p.0)
        });
        if at != hover {
            ui.data_mut(|d| d.insert_temp(hover_id, at));
            ui.ctx().request_repaint();
        }
        let mut go = None;
        if let Some(i) = at {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            let (x, y) = PLACES[i].2;
            let pos = resp.rect.min + Vec2::new(x / art::W * resp.rect.width(), (y + 12.0) / art::H * resp.rect.height());
            let text = ui.painter().layout_no_wrap(two(PLACES[i].1).to_string(), egui::FontId::proportional(14.0), COL_TEXT());
            let pill = egui::Rect::from_center_size(pos, text.size() + Vec2::new(16.0, 8.0));
            ui.painter().rect_filled(pill, 10.0, COL_PANEL());
            ui.painter().galley(pill.center() - text.size() / 2.0, text, COL_TEXT());
            if resp.clicked() {
                go = Some(ICONS[i].0);
            }
        }
        ui.add_space(6.0);
        if let Some(i) = feast {
            let f = &FEASTS[i];
            card(ui, |ui| {
                ui.label(RichText::new(format!("{} {}: {}", f.icon, bi("Heute im Dorf", "Today in the village"), two(f.name))).strong().color(COL_TEXT()));
                if accent_button(ui, bi("Hingehen", "Join in")).clicked() {
                    self.village.place = Place::Feasts;
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            for (i, (place, name)) in ICONS.iter().enumerate() {
                let text = format!("{}{}", two(*name), if news[i] { " •" } else { "" });
                let r = ui.add(egui::Button::new(RichText::new(text).size(15.0)).min_size(Vec2::new(116.0, 34.0)).corner_radius(CornerRadius::same(10)));
                if r.clicked() {
                    go = Some(*place);
                }
            }
            for (place, name) in [(Place::Feasts, bi("🎉 Feste", "🎉 Festivals")), (Place::Dreams, bi("💭 Träume", "💭 Dreams"))] {
                if ui.add(egui::Button::new(RichText::new(name).size(15.0)).min_size(Vec2::new(116.0, 34.0)).corner_radius(CornerRadius::same(10))).clicked() {
                    go = Some(Some(place));
                }
            }
        });
        small(ui, bi(
            "Drüben, hinter der Brücke. Hier hat niemand Eile: Alles wartet, bis du wiederkommst.",
            "The village over the bridge. Nobody is in a hurry here: everything waits until you come back.",
        ));
        match go {
            Some(Some(p)) => self.village.place = p,
            Some(None) => self.tab = POST_TAB,
            None => {}
        }
    }

    // ---------- market ----------

    fn village_market(&mut self, ui: &mut egui::Ui, cfg: &Config, look: &Look) {
        self.scene(ui, cfg, (art::W, art::H), 10.0, (), |c, air| art::market(c, air));
        ui.add_space(6.0);
        card(ui, |ui| {
            title(ui, bi("🧺 Was der Garten nicht hergibt", "🧺 What the garden can’t give"));
            self.account_combo(ui, "village_buyer", bi("Bezahlen mit:", "Pay with:"));
            egui::Grid::new("village_market").num_columns(4).spacing([12.0, 8.0]).show(ui, |ui| {
                for id in village::MARKET {
                    let Some(it) = village::good(id) else { continue };
                    ui.label(RichText::new(good_label(id)).color(COL_TEXT()));
                    ui.label(format!("{}🍪", shop::price(cfg, it)));
                    small(ui, format!("{}: {}", bi("da", "have"), look.stock(id)));
                    ui.horizontal(|ui| {
                        for n in [1, 5] {
                            if ui.button(format!("{n}×")).on_hover_text(bi("Kaufen", "Buy")).clicked() {
                                self.pending = Some(Pending::Buy { account: self.buyer.clone(), item: it.id, n });
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        });
        self.pantry(ui, look);
    }

    fn pantry(&mut self, ui: &mut egui::Ui, look: &Look) {
        card(ui, |ui| {
            title(ui, bi("🧺 Im Korb", "🧺 In the basket"));
            let all: Vec<String> = GOODS.iter().filter(|g| look.stock(g.id) > 0).map(|g| format!("{} {}× {}", g.icon, look.stock(g.id), g.name())).collect();
            if all.is_empty() {
                small(ui, bi("Noch leer.", "Still empty."));
            } else {
                ui.label(RichText::new(all.join("   ")).color(COL_TEXT()));
            }
        });
    }

    // ---------- garden ----------

    fn village_garden(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, look: &Look, now: f64) {
        let beds: Vec<_> = (0..BEDS).map(|i| look.bed(i)).collect();
        let show: Vec<_> = beds.iter().map(|b| b.map(|b| (b.crop, b.progress(now) as f32, b.watered))).collect();
        if self.village.rain.is_some_and(|r| r.1.elapsed().as_secs_f32() > 1.6) {
            self.village.rain = None;
        }
        let rain = self.village.rain.map(|r| r.0);
        let key: Vec<_> = show.iter().map(|b| b.map(|b| (b.0, (b.1 * 40.0) as i32, b.2))).collect();
        let resp = self.scene(ui, cfg, (art::W, art::H), if rain.is_some() { 20.0 } else { 12.0 }, (key, rain), |c, air| art::garden(c, air, &show, rain));
        let mut hit = Self::spot(&resp, (art::W, art::H)).and_then(|(x, y)| {
            (0..BEDS).find(|i| {
                let (bx, by) = art::bed_center(*i);
                (x - bx).abs() < 52.0 && (-46.0..34.0).contains(&(y - by))
            })
        });
        if hit.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        hit = hit.filter(|_| resp.clicked());
        ui.add_space(6.0);
        card(ui, |ui| {
            title(ui, bi("🌱 Was möchtest du säen?", "🌱 What would you like to sow?"));
            ui.horizontal_wrapped(|ui| {
                for (i, (id, hours, _)) in CROPS.iter().enumerate() {
                    if tab_pill(ui, self.village.crop == i, &format!("{} · {hours} h", good_label(id))) {
                        self.village.crop = i;
                    }
                }
            });
            ui.add_space(6.0);
            let cols = if ui.available_width() < 440.0 { 2 } else { 3 };
            egui::Grid::new("village_beds").num_columns(cols).spacing([8.0, 8.0]).show(ui, |ui| {
                for (i, b) in beds.iter().enumerate() {
                    let text = match b {
                        None => bi("🌱 Säen", "🌱 Sow").to_string(),
                        Some(b) if b.progress(now) >= 1.0 => format!("{} {}", bi("🧺 Ernten:", "🧺 Harvest:"), village::good(CROPS[b.crop].0).map_or("", |g| g.icon)),
                        Some(b) if !b.watered => format!("{} · {}", bi("💧 Gießen", "💧 Water"), wait_text(b.ripe - now)),
                        Some(b) => format!("{} {}", village::good(CROPS[b.crop].0).map_or("", |g| g.icon), wait_text(b.ripe - now)),
                    };
                    let idle = b.is_some_and(|b| b.watered && b.progress(now) < 1.0);
                    if ui.add_enabled(!idle, egui::Button::new(text).min_size(Vec2::new(104.0, 30.0))).clicked() {
                        hit = Some(i);
                    }
                    if (i + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });
            small(ui, bi("Einmal gießen spart ein Viertel der Zeit. Reifes bleibt reif, nichts verwelkt.", "Watering once saves a quarter of the time. Ripe stays ripe, nothing wilts."));
        });
        self.pantry(ui, look);
        let Some(i) = hit else { return };
        match beds[i] {
            None => {
                if village::plant(store, i, self.village.crop, now) {
                    crate::sound::play_sound("snow_crunch", Some(cfg));
                    self.dirty = true;
                }
            }
            Some(b) if b.progress(now) >= 1.0 => {
                if let Some((it, n)) = village::harvest(store, i, now) {
                    crate::sound::play_sound("pop", Some(cfg));
                    self.say(format!("🧺 {n}× {} {}", it.icon, it.name()), true);
                }
            }
            Some(_) => {
                if village::water(store, i, now) {
                    crate::sound::play_sound("water", Some(cfg));
                    self.village.rain = Some((i, Instant::now()));
                    self.dirty = true;
                }
            }
        }
    }

    // ---------- beach ----------

    fn village_beach(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, look: &Look, now: f64) {
        /// How long a fish stays on the hook. It loses nothing but its way: the next one comes.
        const HOOK: f32 = 8.0;
        let cast = |now: f64, wait: f32| Cast { at: Instant::now(), wait, id: village::bite(now, rand::random()).id };
        if self.village.cast.as_ref().is_some_and(|c| c.at.elapsed().as_secs_f32() > c.wait + HOOK) {
            self.village.cast = Some(cast(now, 2.0 + rand::random::<f32>() * 5.0));
        }
        let biting = self.village.cast.as_ref().is_some_and(|c| c.at.elapsed().as_secs_f32() > c.wait);
        let (line, state) = match (&self.village.cast, &self.village.up) {
            (Some(_), _) if biting => (Line::Bite, 2),
            (Some(_), _) => (Line::Waiting, 1),
            (None, Some((id, at, _))) => (Line::Up(id, if reduced(cfg) { 9.0 } else { at.elapsed().as_secs_f32() }), 3),
            _ => (Line::In, 0),
        };
        let resp = self.scene(ui, cfg, (art::W, art::H), if state >= 2 { 20.0 } else { 12.0 }, state, |c, air| art::beach(c, air, line));
        if self.village.cast.is_some() {
            // Also wakes a window with reduced motion, so the bite is seen.
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
        ui.add_space(6.0);
        card(ui, |ui| {
            let text = match state {
                2 => bi("❗ Hochziehen!", "❗ Pull!"),
                1 => bi("Leine einholen", "Reel in"),
                _ => bi("🎣 Angel auswerfen", "🎣 Cast the line"),
            };
            let pressed = if state == 1 { ui.button(text) } else { accent_button(ui, text) }.clicked() || resp.clicked();
            match state {
                1 => small(ui, bi("Die Wellen machen ihr Ding. Kylie auch.", "The waves do their thing. So does Kylie.")),
                2 => {
                    ui.label(RichText::new(bi("Da zupft etwas!", "Something is tugging!")).strong().color(COL_TEXT()));
                }
                _ => {}
            }
            if let (None, Some((id, _, c))) = (&self.village.cast, &self.village.up) {
                let (icon, name) = village::find_name(id);
                ui.label(RichText::new(format!("{icon} {name}{}", if c.first { bi(" – zum ersten Mal!", " – for the first time!") } else { "" })).size(17.0).strong().color(COL_TEXT()));
                if let Some(n) = c.note {
                    ui.label(RichText::new(two(n)).italics().color(COL_TEXT()));
                }
                if id.starts_with("fish:") {
                    small(ui, if c.kept { bi("Kommt in den Korb für die Küche.", "Goes into the basket for the kitchen.") } else { bi("Der Korb ist für heute voll. Er schwimmt winkend davon.", "The basket is full for today. It swims off, waving.") });
                }
            }
            if !pressed {
                return;
            }
            match state {
                2 => {
                    if let Some(c) = self.village.cast.take() {
                        if let Some(got) = village::land(store, c.id, now) {
                            crate::sound::play_sound(if got.first { "chime" } else { "pop" }, Some(cfg));
                            self.village.up = Some((c.id, Instant::now(), got));
                            self.dirty = true;
                        }
                    }
                }
                1 => self.village.cast = None,
                _ => {
                    crate::sound::play_sound("water", Some(cfg));
                    self.village.up = None;
                    self.village.cast = Some(cast(now, 2.5 + rand::random::<f32>() * 6.0));
                }
            }
        });
        card(ui, |ui| {
            let n = BITES.iter().filter(|b| look.caught(b.id) > 0).count();
            title(ui, &format!("{} ({n}/{})", bi("📖 Fundbuch", "📖 Book of finds"), BITES.len()));
            egui::Grid::new("village_finds").num_columns(2).spacing([14.0, 5.0]).show(ui, |ui| {
                for b in &BITES {
                    let n = look.caught(b.id);
                    let (icon, name) = village::find_name(b.id);
                    if n > 0 {
                        ui.label(RichText::new(format!("{icon} {name}")).color(COL_TEXT()));
                        small(ui, format!("{n}×"));
                    } else {
                        ui.label(RichText::new("❔").color(COL_MUTED()));
                        ui.add(egui::Label::new(RichText::new(two(b.hint)).color(COL_MUTED()).size(12.5)).wrap());
                    }
                    ui.end_row();
                }
            });
        });
    }

    // ---------- kitchen ----------

    fn village_kitchen(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, look: &Look, now: f64) {
        if self.village.stir.is_some_and(|s| s.elapsed().as_secs_f32() > 2.5) {
            self.village.stir = None;
        }
        let stir = self.village.stir.map(|s| s.elapsed().as_secs_f32());
        self.scene(ui, cfg, (art::W, art::H), if stir.is_some() { 20.0 } else { 10.0 }, stir.is_some(), |c, air| art::kitchen(c, air, stir));
        ui.add_space(6.0);
        let done = |me: &mut Self, dish: &'static str, first: bool| {
            crate::sound::play_sound(if first { "chime" } else { "water" }, Some(cfg));
            me.village.stir = Some(Instant::now());
            me.say(format!("🍳 {}{}", good_label(dish), if first { bi(" – zum ersten Mal gekocht!", " – cooked for the first time!") } else { "" }), true);
        };
        card(ui, |ui| {
            let n = RECIPES.iter().filter(|r| look.knows(r)).count();
            title(ui, &format!("{} ({n}/{})", bi("📖 Rezeptbuch", "📖 Recipe book"), RECIPES.len()));
            for r in &RECIPES {
                ui.push_id(r.dish, |ui| {
                    if !look.knows(r) {
                        ui.add(egui::Label::new(RichText::new(format!("❔ {}", two(r.hint))).italics().color(COL_MUTED())).wrap());
                        return;
                    }
                    ui.horizontal_wrapped(|ui| {
                        let ready = look.ingredients(r).is_some();
                        if ui.add_enabled(ready, egui::Button::new(bi("Kochen", "Cook"))).clicked() {
                            if let Some(first) = village::cook(store, r.dish, now) {
                                done(self, r.dish, first);
                            }
                        }
                        ui.label(RichText::new(good_label(r.dish)).strong().color(COL_TEXT()));
                        let have = look.stock(r.dish);
                        if have > 0 {
                            small(ui, format!("({have}×)"));
                        }
                        for need in r.needs {
                            let ok = if *need == "fish:" { GOODS.iter().any(|g| g.id.starts_with("fish:") && look.stock(g.id) > 0) } else { look.stock(need) > 0 };
                            ui.label(RichText::new(good_label(need)).size(12.5).color(if ok { COL_OK() } else { COL_MUTED() }));
                        }
                    });
                });
            }
        });
        card(ui, |ui| {
            title(ui, bi("🥄 Einfach mal ausprobieren", "🥄 Just try something"));
            small(ui, bi("Wähle zwei oder drei Zutaten. Passt nichts zusammen, bleibt alles im Korb.", "Pick two or three ingredients. If they don’t go together, everything stays in the basket."));
            self.village.pot.retain(|p| look.stock(p) > 0);
            let mut any = false;
            ui.horizontal_wrapped(|ui| {
                for g in GOODS.iter().filter(|g| !g.id.starts_with("dish:") && look.stock(g.id) > 0) {
                    any = true;
                    let on = self.village.pot.contains(&g.id);
                    if tab_pill(ui, on, &format!("{} {}", g.icon, g.name())) {
                        if on {
                            self.village.pot.retain(|p| *p != g.id);
                        } else if self.village.pot.len() < 3 {
                            self.village.pot.push(g.id);
                        }
                    }
                }
            });
            if !any {
                small(ui, bi("Der Korb ist leer. Garten, Strand und Markt helfen.", "The basket is empty. Garden, beach and market will help."));
            } else if ui.add_enabled(self.village.pot.len() >= 2, egui::Button::new(bi("🍲 In den Topf", "🍲 Into the pot"))).clicked() {
                match village::try_out(store, &self.village.pot.clone(), now) {
                    Some((r, new)) => {
                        self.village.pot.clear();
                        done(self, r.dish, false);
                        if new {
                            crate::sound::play_sound("chime", Some(cfg));
                            self.say(format!("📖 {} {}", bi("Neues Rezept:", "New recipe:"), good_label(r.dish)), true);
                        }
                    }
                    None => self.say(bi("Kylie schnuppert. Hm, das passt noch nicht zusammen.", "Kylie sniffs. Hm, these don’t go together yet."), false),
                }
            }
            small(ui, bi("Fertige Gerichte kannst du verfüttern (Tiere) oder im Café servieren.", "Dishes can be fed to your pets (Pets) or served in the café."));
        });
    }

    // ---------- café ----------

    fn village_cafe(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, look: &Look, orders: &[Order], now: f64) {
        let guests: Vec<(&str, bool)> = orders.iter().map(|o| (REGULARS[o.guest].look, o.served)).collect();
        self.scene(ui, cfg, (art::W, art::H), 12.0, &guests, |c, air| art::cafe(c, air, &guests));
        ui.add_space(6.0);
        if let Some(t) = self.village.tale {
            card(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(two(t)).size(15.0).italics().color(COL_TEXT())).wrap());
            });
        }
        card(ui, |ui| {
            title(ui, bi("☕ Heute zu Gast", "☕ Today’s guests"));
            for (i, o) in orders.iter().enumerate() {
                let who = two(REGULARS[o.guest].name);
                ui.horizontal_wrapped(|ui| {
                    if o.served {
                        ui.label(RichText::new(format!("{who}: {} {}", good_label(o.dish), bi("war köstlich.", "was delicious."))).color(COL_TEXT()));
                        return;
                    }
                    ui.label(RichText::new(format!("{who} {} {}", bi("wünscht sich", "would like"), good_label(o.dish))).color(COL_TEXT()));
                    if look.stock(o.dish) > 0 {
                        if accent_button(ui, bi("Servieren", "Serve")).clicked() {
                            if let Some(s) = village::serve(store, i, now) {
                                crate::sound::play_sound("chime", Some(cfg));
                                let extra = s.recipe.map_or(String::new(), |r| format!("  📖 {} {}", bi("Neues Rezept:", "New recipe:"), good_label(r)));
                                self.say(format!("💛 {who}: +{}🍪{extra}", s.coins), true);
                                self.village.tale = s.tale;
                            }
                        }
                    } else if ui.button(bi("Zur Küche", "To the kitchen")).clicked() {
                        self.village.place = Place::Kitchen;
                    }
                });
            }
            small(ui, bi("Wer heute nichts bekommt, ist nicht böse und kommt einfach wieder.", "Whoever gets nothing today isn’t cross and simply comes again."));
        });
        card(ui, |ui| {
            title(ui, bi("💛 Stammgäste", "💛 Regulars"));
            for (i, r) in REGULARS.iter().enumerate() {
                let h = look.hearts(i);
                if h == 0 {
                    ui.label(RichText::new(format!("❔ {}", bi("Diesen Gast kennst du noch nicht.", "You haven’t met this guest yet."))).color(COL_MUTED()));
                    continue;
                }
                ui.label(RichText::new(format!("{}  💛 {h}", two(r.name))).strong().color(COL_TEXT()));
                for t in r.tales.iter().take(village::tales(h)) {
                    ui.add(egui::Label::new(RichText::new(two(*t)).color(COL_MUTED()).size(13.0)).wrap());
                }
            }
        });
    }

    // ---------- station ----------

    fn village_station(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, look: &Look, now: f64) {
        let waits = look.train_waits(now);
        if let Some(t) = &mut self.village.trip {
            let p = (t.at.elapsed().as_secs_f32() / RIDE_SECS).min(1.0);
            t.over |= p >= 1.0 || reduced(cfg);
            let (stop, over, tale, souvenir) = (t.stop, t.over, t.tale, t.souvenir);
            let p = if over { 0.4 } else { p };
            self.scene(ui, cfg, (art::W, art::H), 20.0, (stop, over), |c, air| art::ride(c, air, stop, p));
            ui.add_space(6.0);
            card(ui, |ui| {
                title(ui, &format!("{} {}", STOPS[stop].icon, two(STOPS[stop].name)));
                if !over {
                    ui.add(egui::ProgressBar::new(p).desired_width(ui.available_width().min(420.0)).desired_height(8.0));
                    if ui.button(bi("Ankommen", "Arrive")).clicked() {
                        if let Some(t) = &mut self.village.trip {
                            t.over = true;
                        }
                    }
                    return;
                }
                ui.add(egui::Label::new(RichText::new(two(tale)).size(15.0).color(COL_TEXT())).wrap());
                if souvenir {
                    ui.label(RichText::new(format!("🎁 {} {}", bi("Mitgebracht:", "Brought home:"), house::label(STOPS[stop].souvenir))).strong().color(COL_OK()));
                    small(ui, bi("Du findest es bei den Möbeln unter „Zuhause“.", "You’ll find it with the furniture under “Home”."));
                }
                if accent_button(ui, bi("Aussteigen", "Get off")).clicked() {
                    self.village.trip = None;
                }
            });
            return;
        }
        self.scene(ui, cfg, (art::W, art::H), 12.0, waits, |c, air| art::station(c, air, waits));
        ui.add_space(6.0);
        card(ui, |ui| {
            title(ui, bi("🚂 Wohin geht es?", "🚂 Where to?"));
            small(ui, if waits { bi("Der Zug wartet, bis du einsteigst. Eine Reise am Tag.", "The train waits until you get on. One journey a day.") } else { bi("Der Zug ruht sich aus und fährt morgen wieder. An schöne Fahrten kannst du dich erinnern.", "The train is resting and leaves again tomorrow. You can always look back on past journeys.") });
            for (i, s) in STOPS.iter().enumerate() {
                let n = look.rides(i);
                ui.push_id(s.id, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let mut go = None;
                        if waits && accent_button(ui, bi("Einsteigen", "All aboard")).clicked() {
                            go = village::ride(store, i, now).map(|r| (r.tale, r.souvenir));
                            self.dirty = true;
                        }
                        if n > 0 && ui.button(bi("🪟 Erinnern", "🪟 Remember")).clicked() {
                            go = Some((s.tales[(n - 1) as usize % s.tales.len()], false));
                        }
                        ui.label(RichText::new(format!("{} {}", s.icon, two(s.name))).strong().color(COL_TEXT()));
                        small(ui, if n > 0 { format!("{n}× · {}", house::label(s.souvenir)) } else { bi("noch nie besucht", "never visited").into() });
                        if let Some((tale, souvenir)) = go {
                            crate::sound::play_sound("chime", Some(cfg));
                            self.village.trip = Some(Trip { stop: i, at: Instant::now(), tale, souvenir, over: false });
                        }
                    });
                });
            }
        });
    }

    // ---------- fair ----------

    fn village_fair(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, look: &Look, now: f64) {
        let Some(mut game) = self.village.game.take() else {
            self.scene(ui, cfg, (art::W, art::H), 15.0, (), |c, air| art::fair(c, air));
            ui.add_space(6.0);
            card(ui, |ui| {
                title(ui, &format!("🎟 {} {}", look.tickets(), bi("Lose", "tickets")));
                let left = look.paid_rounds_left(now);
                small(ui, if left > 0 { format!("{} {left}", bi("Runden mit Losen heute noch:", "Rounds with tickets left today:")) } else { bi("Für heute gibt es keine Lose mehr, spielen geht weiter.", "No more tickets for today, but you can keep playing.").into() });
                ui.horizontal_wrapped(|ui| {
                    if accent_button(ui, bi("🥫 Dosenwerfen", "🥫 Can toss")).clicked() {
                        self.village.game = Some(Game::Cans { left: 3, hits: 0, start: Instant::now(), thrown: None });
                    }
                    if accent_button(ui, bi("🥤 Hütchenspiel", "🥤 Cup game")).clicked() {
                        self.village.game = Some(Game::Cups { ball: rand::random::<u32>() as usize % 3, start: Instant::now(), swaps: std::array::from_fn(|_| rand::random::<u32>() as usize % 2), picked: None });
                    }
                    if accent_button(ui, bi("🃏 Pärchen finden", "🃏 Find the pairs")).clicked() {
                        let mut cards: Vec<usize> = (0..12).map(|i| i / 2).collect();
                        for i in (1..cards.len()).rev() {
                            cards.swap(i, rand::random::<u32>() as usize % (i + 1));
                        }
                        self.village.game = Some(Game::Pairs { cards, open: vec![], found: vec![], tries: 0 });
                    }
                });
            });
            card(ui, |ui| {
                title(ui, bi("🎁 Preise", "🎁 Prizes"));
                for (id, cost) in PRIZES {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(house::label(id)).color(COL_TEXT()));
                        if look.has_piece(id) {
                            ui.label(RichText::new(bi("✔ gehört dir", "✔ yours")).color(COL_OK()));
                        } else if ui.add_enabled(look.tickets() >= cost, egui::Button::new(format!("{cost} 🎟"))).clicked() && village::trade(store, id, now) {
                            crate::sound::play_sound("chime", Some(cfg));
                            self.say(format!("🎁 {} – {}", house::label(id), bi("zu finden unter „Zuhause“", "find it under “Home”")), true);
                        }
                    });
                }
            });
            return;
        };
        let mut points = None;
        let mut quit = false;
        match &mut game {
            Game::Cans { left, hits, start, thrown } => {
                let speed = if reduced(cfg) { 0.7 } else { 1.7 };
                let aim = (start.elapsed().as_secs_f32() * speed).sin();
                let shown = thrown.map(|(at, off)| (at.elapsed().as_secs_f32(), off));
                // The game itself moves even with reduced motion, only more slowly.
                let key = (start.elapsed().as_millis() / 40) as u64;
                let resp = self.scene(ui, cfg, (art::W, art::H), 25.0, key, |c, air| art::cans(c, air, aim, shown));
                ui.ctx().request_repaint_after(Duration::from_millis(40));
                ui.add_space(6.0);
                card(ui, |ui| {
                    ui.label(RichText::new(format!("{}: {}   {}: {hits}", bi("Bälle", "Balls"), left, bi("Dosen", "Cans"))).strong().color(COL_TEXT()));
                    let hit = accent_button(ui, bi("🥎 Werfen", "🥎 Throw")).clicked() || resp.clicked();
                    match thrown {
                        None if hit => {
                            crate::sound::play_sound("pop", Some(cfg));
                            *thrown = Some((Instant::now(), aim));
                        }
                        Some((at, off)) if at.elapsed().as_secs_f32() > 1.9 => {
                            *hits += village::cans_hit(*off);
                            *left -= 1;
                            (*thrown, *start) = (None, Instant::now());
                            if *left == 0 {
                                points = Some(match hits { 12.. => 3, 5.. => 2, _ => 1 });
                            }
                        }
                        _ => {}
                    }
                    quit = ui.button(bi("Aufhören", "Stop")).clicked();
                });
            }
            Game::Cups { ball, start, swaps, picked } => {
                let one = if reduced(cfg) { 1.3 } else { 0.62 };
                let t = start.elapsed().as_secs_f32();
                let (at, rest) = cups_at(swaps, t - LIFT_SECS, one);
                let first = if t < LIFT_SECS { ((LIFT_SECS - t) / 0.4).min(1.0) } else { 0.0 };
                let lift: [f32; 3] = std::array::from_fn(|i| if *picked == Some(i) || picked.is_some() && i == *ball { 1.0 } else if i == *ball { first } else { 0.0 });
                let ball = *ball;
                let key = if rest { u64::from(picked.is_some()) + 1 } else { 10 + (t * 25.0) as u64 };
                self.scene(ui, cfg, (art::W, art::H), 25.0, key, |c, air| art::cups(c, air, at, lift, ball));
                if !rest {
                    ui.ctx().request_repaint_after(Duration::from_millis(40));
                }
                ui.add_space(6.0);
                card(ui, |ui| {
                    if let Some(p) = *picked {
                        ui.label(RichText::new(if p == ball { bi("Gefunden!", "Found it!") } else { bi("Knapp daneben. Mirko verbeugt sich trotzdem.", "Close! Mirko takes a bow anyway.") }).strong().color(COL_TEXT()));
                        if accent_button(ui, bi("Weiter", "Continue")).clicked() {
                            points = Some(if p == ball { 3 } else { 1 });
                        }
                    } else if rest {
                        ui.label(RichText::new(bi("Unter welchem Becher liegt der Ball?", "Which cup hides the ball?")).color(COL_TEXT()));
                        ui.horizontal(|ui| {
                            for (slot, name) in [bi("Links", "Left"), bi("Mitte", "Middle"), bi("Rechts", "Right")].into_iter().enumerate() {
                                if accent_button(ui, name).clicked() {
                                    *picked = at.iter().position(|a| a.0 as usize == slot);
                                    crate::sound::play_sound(if *picked == Some(ball) { "chime" } else { "pop" }, Some(cfg));
                                }
                            }
                        });
                    } else {
                        ui.label(RichText::new(bi("Gut hinschauen …", "Watch closely …")).color(COL_TEXT()));
                    }
                    quit = ui.button(bi("Aufhören", "Stop")).clicked();
                });
            }
            Game::Pairs { cards, open, found, tries } => {
                const FACES: [&str; 6] = ["🐟", "🥕", "🍓", "🎃", "🍯", "🧀"];
                card(ui, |ui| {
                    ui.label(RichText::new(format!("{}: {tries}", bi("Versuche", "Tries"))).strong().color(COL_TEXT()));
                    egui::Grid::new("village_pairs").spacing([8.0, 8.0]).show(ui, |ui| {
                        for i in 0..cards.len() {
                            let up = open.contains(&i) || found.contains(&cards[i]);
                            let face = if up { FACES[cards[i]] } else { "🐾" };
                            let b = egui::Button::new(RichText::new(face).size(28.0)).min_size(Vec2::splat(62.0)).corner_radius(CornerRadius::same(10));
                            let b = if up { b.fill(COL_ACCENT()) } else { b };
                            if ui.add(b).clicked() && !up {
                                // A wrong pair stays open until the next card: no hurry.
                                if open.len() == 2 {
                                    open.clear();
                                }
                                open.push(i);
                                crate::sound::play_sound("pop", Some(cfg));
                                if let [a, b] = open[..] {
                                    *tries += 1;
                                    if cards[a] == cards[b] {
                                        found.push(cards[a]);
                                        open.clear();
                                    }
                                }
                            }
                            if i % 4 == 3 {
                                ui.end_row();
                            }
                        }
                    });
                    if found.len() == 6 {
                        ui.label(RichText::new(bi("Alle gefunden!", "All found!")).strong().color(COL_TEXT()));
                        if accent_button(ui, bi("Weiter", "Continue")).clicked() {
                            points = Some(match tries { ..=9 => 3, 10..=14 => 2, _ => 1 });
                        }
                    }
                    quit = ui.button(bi("Aufhören", "Stop")).clicked();
                });
            }
        }
        if let Some(p) = points {
            let n = village::finish_round(store, p, now);
            crate::sound::play_sound("chime", Some(cfg));
            self.say(if n > 0 { format!("🎟 +{n} {}", bi("Lose", "tickets")) } else { bi("Schön gespielt!", "Well played!").into() }, true);
        } else if !quit {
            self.village.game = Some(game);
        }
    }

    // ---------- band ----------

    fn village_band(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, now: f64) {
        let mut song = *self.village.song.get_or_insert_with(|| village::song(store));
        // The sound starts a moment after the click: buffers and a soft fade-in.
        let beat = self.village.playing.map(|t| ((t.elapsed().as_secs_f32() - 0.35).max(0.0) / music::STEP) as usize % STEPS);
        let step = beat.map(|b| (b, std::array::from_fn(|r| song[r] >> b & 1 == 1)));
        self.scene(ui, cfg, (art::W, art::H), if step.is_some() { 20.0 } else { 10.0 }, step.filter(|_| !reduced(cfg)), |c, air| art::band(c, air, step));
        ui.add_space(6.0);
        let old = song;
        card(ui, |ui| {
            title(ui, bi("🎸 Euer Lied", "🎸 Your song"));
            ui.horizontal_wrapped(|ui| {
                if self.village.playing.is_some() {
                    if accent_button(ui, bi("⏹ Pause", "⏹ Stop")).clicked() {
                        self.village.playing = None;
                        music::rehearse(cfg, None);
                    }
                } else if accent_button(ui, bi("▶ Spielen", "▶ Play")).clicked() {
                    self.village.playing = Some(Instant::now());
                    village::rehearsed(store, now);
                }
                for (de, en, s) in village::SONGS {
                    if ui.button(bi(de, en)).clicked() {
                        song = s;
                    }
                }
            });
            if !cfg.get_bool("pet.sound_enabled", true) {
                ui.label(RichText::new(bi("Alle Töne sind gerade ausgeschaltet (Einstellungen).", "All sounds are switched off at the moment (settings).")).color(COL_WARN()).size(12.5));
            }
            let size = ((ui.available_width() - 84.0) / STEPS as f32 - 5.0).clamp(20.0, 38.0);
            egui::Grid::new("village_song").spacing([5.0, 5.0]).min_col_width(0.0).show(ui, |ui| {
                for (r, name) in [bi("🥁 Kylie", "🥁 Kylie"), bi("🎸 Knopf", "🎸 Button"), bi("🎹 Nebel", "🎹 Mist"), bi("🔔 Juni", "🔔 June")].into_iter().enumerate() {
                    ui.label(RichText::new(name).size(12.5).color(COL_TEXT()));
                    for b in 0..STEPS {
                        let on = song[r] >> b & 1 == 1;
                        let fill = match (on, beat == Some(b)) {
                            (true, true) => COL_OK(),
                            (true, false) => COL_ACCENT(),
                            (false, true) => COL_MUTED().gamma_multiply(0.45),
                            (false, false) => COL_MUTED().gamma_multiply(if b % 4 == 0 { 0.25 } else { 0.14 }),
                        };
                        let resp = ui.add(egui::Button::new("").min_size(Vec2::splat(size)).fill(fill).corner_radius(CornerRadius::same(7)));
                        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, format!("{name} {}", b + 1)));
                        if resp.clicked() {
                            song[r] ^= 1 << b;
                        }
                    }
                    ui.end_row();
                }
            });
        });
        if song != old {
            village::set_song(store, song);
            self.village.song = Some(song);
            // The new version starts from its first beat.
            self.village.playing = self.village.playing.map(|_| Instant::now());
        }
        if self.village.playing.is_some() {
            music::rehearse(cfg, Some(song));
            ui.ctx().request_repaint_after(Duration::from_millis(60));
        }
        card(ui, |ui| music_controls(ui, cfg));
    }

    // ---------- dreams ----------

    fn village_dreams(&mut self, ui: &mut egui::Ui, cfg: &Config, look: &Look) {
        if self.village.dream.is_none() {
            self.village.dream = DREAMS.iter().position(|d| look.dreamed(d.id) > 0);
        }
        card(ui, |ui| {
            if let Some(i) = self.village.dream {
                let d = &DREAMS[i];
                self.scene(ui, cfg, (art::DW, art::DH), 12.0, i, |c, air| art::dream(c, d.id, air.t));
                title(ui, two(d.name));
                ui.add(egui::Label::new(RichText::new(two(d.line)).italics().color(COL_TEXT())).wrap());
                small(ui, format!("{} {}×", bi("geträumt:", "dreamed:"), look.dreamed(d.id)));
            } else {
                ui.label(RichText::new(bi("Noch kein Traum im Buch. Wenn Kylie schläft, schwebt manchmal einer über ihr.", "No dreams in the book yet. When Kylie sleeps, one sometimes floats above her.")).color(COL_TEXT()));
            }
        });
        card(ui, |ui| {
            let n = DREAMS.iter().filter(|d| look.dreamed(d.id) > 0).count();
            title(ui, &format!("{} ({n}/{})", bi("📖 Traumbuch", "📖 Dream book"), DREAMS.len()));
            ui.horizontal_wrapped(|ui| {
                for (i, d) in DREAMS.iter().enumerate() {
                    if look.dreamed(d.id) == 0 {
                        ui.label(RichText::new("❔").color(COL_MUTED()));
                    } else if tab_pill(ui, self.village.dream == Some(i), two(d.name)) {
                        self.village.dream = Some(i);
                    }
                }
            });
            small(ui, bi("Wer viel erlebt, träumt davon.", "Those who live through a lot dream about it."));
            let mut on = cfg.get_bool("fun.dreams", true);
            if ui.checkbox(&mut on, bi("Träume über der schlafenden Kylie zeigen", "Show dreams above sleeping Kylie")).changed() {
                cfg.set_bool("fun.dreams", on);
                cfg.save();
            }
        });
    }

    // ---------- festivals ----------

    fn village_feasts(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, look: &Look, now: f64) {
        if let Some(i) = self.village.feast {
            let f = &FEASTS[i];
            self.scene(ui, cfg, (art::W, art::H), 15.0, i, |c, air| art::feast(c, air, i));
            ui.add_space(6.0);
            card(ui, |ui| {
                title(ui, &format!("{} {}", f.icon, two(f.name)));
                ui.add(egui::Label::new(RichText::new(two(f.text)).size(15.0).color(COL_TEXT())).wrap());
            });
        }
        card(ui, |ui| {
            title(ui, bi("🎉 Sechs Feste, ein Jahr", "🎉 Six festivals, one year"));
            for (i, f) in FEASTS.iter().enumerate() {
                let state = village::feast_state(look, f, now);
                ui.push_id(f.event, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("{} {}", f.icon, two(f.name))).strong().color(COL_TEXT()));
                        match state {
                            FeastState::Today(_) | FeastState::Later(_) => {
                                small(ui, if matches!(state, FeastState::Today(_)) { bi("ist gerade", "is on now") } else { bi("wartet noch auf dich", "is still waiting for you") });
                                if accent_button(ui, bi("Feiern", "Celebrate")).clicked() {
                                    if let Some(memento) = village::celebrate(store, f.event, now) {
                                        crate::sound::play_sound("firework_pop", Some(cfg));
                                        self.village.feast = Some(i);
                                        let extra = if memento { format!("  🎁 {}", house::label(f.memento)) } else { String::new() };
                                        self.say(format!("{} {}{extra}", f.icon, two(f.name)), true);
                                    }
                                }
                            }
                            FeastState::Done => {
                                ui.label(RichText::new(bi("✔ gefeiert", "✔ celebrated")).color(COL_OK()));
                                if ui.button(bi("Erinnern", "Remember")).clicked() {
                                    self.village.feast = Some(i);
                                }
                            }
                            FeastState::NotYet => small(ui, bi("kommt noch", "still to come")),
                        }
                    });
                });
            }
            small(ui, bi("Verpasste Feste warten ein Jahr lang auf dich.", "Festivals you missed wait for you for a year."));
        });
    }

    /// One page with something going on, for the window pictures.
    #[cfg(all(test, target_os = "windows"))]
    pub(crate) fn show_village_for_capture(&mut self, store: &MemoryStore, name: &str) {
        let now = now();
        let put = |id: &str, n: i64| assert!(store.with_db(|db| Ok(money::add_item(db, "shared", id, n).is_ok())).unwrap_or(false));
        self.tab = VILLAGE_TAB;
        self.village = VillageUi::default();
        self.dirty = true;
        self.village.place = match name.trim_start_matches("v_").split('-').next().unwrap_or("") {
            "market" => Place::Market,
            "garden" => {
                for (i, ago) in [0.2, 1.0, 9.0, 2.0, 20.0].into_iter().enumerate() {
                    village::plant(store, i, i, now - ago * 3600.0);
                }
                village::water(store, 0, now);
                Place::Garden
            }
            "beach" => {
                for id in ["fish:silver", "find:shell"] {
                    village::land(store, id, now);
                }
                self.village.up = village::land(store, "find:bottle", now).map(|c| ("find:bottle", Instant::now(), c));
                Place::Beach
            }
            "kitchen" => {
                for id in ["ware:flour", "ware:egg", "ware:honey", "ware:cheese"] {
                    put(id, 3);
                }
                self.village.pot = vec!["ware:flour", "ware:egg"];
                Place::Kitchen
            }
            "cafe" => {
                for r in &RECIPES {
                    put(r.dish, 2);
                }
                village::orders(store, now);
                self.village.tale = village::serve(store, 0, now).and_then(|s| s.tale);
                Place::Cafe
            }
            "station" => Place::Station,
            "ride" => {
                let r = village::ride(store, 1, now).expect("the train waits");
                self.village.trip = Some(Trip { stop: 1, at: Instant::now(), tale: r.tale, souvenir: r.souvenir, over: true });
                Place::Station
            }
            "fair" => {
                village::finish_round(store, 3, now);
                village::finish_round(store, 3, now);
                Place::Fair
            }
            "cans" => {
                self.village.game = Some(Game::Cans { left: 2, hits: 4, start: Instant::now(), thrown: None });
                Place::Fair
            }
            "cups" => {
                self.village.game = Some(Game::Cups { ball: 1, start: crate::ago(Duration::from_secs(60)), swaps: [0, 1, 0, 1, 0, 1], picked: None });
                Place::Fair
            }
            "pairs" => {
                self.village.game = Some(Game::Pairs { cards: vec![0, 1, 2, 3, 4, 5, 5, 4, 3, 2, 1, 0], open: vec![0, 1], found: vec![3], tries: 4 });
                Place::Fair
            }
            "band" => Place::Band,
            "dreams" => {
                for d in [0, 1, 5, 7] {
                    village::note_dream(store, &DREAMS[d], now);
                }
                Place::Dreams
            }
            "feasts" => {
                let e = village::feast_now(now).event;
                village::celebrate(store, e, now);
                self.village.feast = FEASTS.iter().position(|f| f.event == e);
                Place::Feasts
            }
            _ => Place::Map,
        };
    }
}

/// Same order as `PLACES`; None = the post has its own tab.
const ICONS: [(Option<Place>, (&str, &str)); 9] = [
    (None, ("✉ Post", "✉ Post")),
    (Some(Place::Market), ("🧺 Markt", "🧺 Market")),
    (Some(Place::Garden), ("🌱 Garten", "🌱 Garden")),
    (Some(Place::Beach), ("🎣 Strand", "🎣 Beach")),
    (Some(Place::Kitchen), ("🍳 Küche", "🍳 Kitchen")),
    (Some(Place::Cafe), ("☕ Café", "☕ Café")),
    (Some(Place::Station), ("🚂 Bahnhof", "🚂 Station")),
    (Some(Place::Fair), ("🎪 Jahrmarkt", "🎪 Fair")),
    (Some(Place::Band), ("🎸 Bandprobe", "🎸 Band")),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cups_only_ever_swap_and_never_get_lost() {
        let swaps = [0, 1, 1, 0, 1, 0];
        for i in 0..200 {
            let (at, rest) = cups_at(&swaps, i as f32 * 0.03 - 0.5, 0.6);
            assert!(at.iter().all(|a| (0.0..=2.0).contains(&a.0)));
            assert!((at.iter().map(|a| a.0).sum::<f32>() - 3.0).abs() < 0.001);
            if rest {
                let mut s: Vec<usize> = at.iter().map(|a| a.0 as usize).collect();
                s.sort();
                assert_eq!(s, [0, 1, 2]);
            }
        }
        // 0 1 2 → 1 0 2 → 1 2 0 → 1 0 2 …: follow cup 0 by hand.
        assert_eq!(cups_at(&[0, 1], 9.0, 0.6).0[0].0, 2.0);
    }

    /// Every place opens on a fresh save, wide and narrow, and a round of the fair pays out.
    #[test]
    fn every_place_renders_and_works() {
        let store = crate::game::test_store("village_ui");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        cfg.set_bool("game.start_as_egg", false);
        crate::game::ensure_kylie(&cfg, &store);
        let (tx, _rx) = mpsc::channel();
        let ctx = egui::Context::default();
        let mut life = LifeUi::new();
        life.tab = VILLAGE_TAB;
        let frame = |life: &mut LifeUi, w: f32| {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(w, 700.0))), ..Default::default() };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| life.show(ui, &cfg, &store, &tx));
            });
        };
        use Place::*;
        for p in [Map, Market, Garden, Beach, Kitchen, Cafe, Station, Fair, Band, Dreams, Feasts] {
            for w in [360.0, 900.0] {
                life.village = VillageUi { place: p, ..Default::default() };
                frame(&mut life, w);
                assert!(life.village.shot.is_some() || matches!(p, Dreams | Feasts), "{p:?}");
            }
        }
        for name in ["garden", "beach", "kitchen", "cafe", "ride", "cans", "cups", "pairs", "dreams", "feasts"] {
            life.show_village_for_capture(&store, name);
            frame(&mut life, 360.0);
            frame(&mut life, 900.0);
        }
        // A finished round of pairs pays and ends itself only on the player's click.
        life.village.place = Fair;
        life.village.game = Some(Game::Pairs { cards: vec![0, 0], open: vec![], found: (0..6).collect(), tries: 6 });
        frame(&mut life, 900.0);
        assert!(life.village.game.is_some());
        // The last ball lands: cans fall, tickets come.
        let before = Look::new(&store).tickets();
        life.village.game = Some(Game::Cans { left: 1, hits: 6, start: Instant::now(), thrown: Some((crate::ago(Duration::from_secs(3)), 0.0)) });
        frame(&mut life, 900.0);
        assert!(life.village.game.is_none());
        assert_eq!(Look::new(&store).tickets(), before + 3);
        life.leave(&cfg);
        assert_eq!(life.village.place, Map);
    }
}
