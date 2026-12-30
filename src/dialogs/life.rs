//! "Leben" page: the 7.0 life sim (pets, shop, bank, work, market, journal, options).
//! Every action that spends money or items goes through `pending` → one confirmation modal.

use super::*;
use crate::game::money::{self, Consent, MoneyError};
use crate::game::{self, career, market, shop, Pet, Speed, Stage, TRAITS};
use crate::pet_care::get_care_stats;
use std::collections::HashMap;

#[path = "life_shop.rs"]
mod life_shop;
#[path = "life_work.rs"]
mod life_work;
#[path = "life_house.rs"]
mod life_house;
#[path = "life_goals.rs"]
mod life_goals;
#[path = "life_album.rs"]
mod life_album;
#[path = "life_visit.rs"]
mod life_visit;
#[path = "ferry.rs"]
mod ferry;

const TABS: [(&str, &str); 12] = [
    ("🐾 Meine Tiere", "🐾 My pets"),
    ("🛒 Laden", "🛒 Shop"),
    ("🏦 Bank", "🏦 Bank"),
    ("💼 Arbeit", "💼 Work"),
    ("📈 Börse", "📈 Market"),
    ("🎯 Ziele", "🎯 Goals"),
    ("📖 Tagebuch", "📖 Journal"),
    ("🏠 Zuhause", "🏠 Home"),
    ("Spielregeln", "Game rules"),
    ("✉ Post", "✉ Post"),
    ("🧳 Reisen", "🧳 Travel"),
    ("⚓ Die letzte Fähre", "⚓ The last ferry"),
];
const MAX_PETS: usize = 6;
const SHOP_TAB: usize = 1;
const POST_TAB: usize = 9;

/// Desktop mode hides work (3) and market (4) via cfg flags (see `game::goals::set_mode`).
fn tab_hidden(cfg: &Config, i: usize) -> bool {
    (i == 3 && !cfg.get_bool("game.tab_work", true)) || (i == 4 && !cfg.get_bool("game.tab_market", true))
}

fn music_controls(ui: &mut egui::Ui, cfg: &Config) {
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
    ui.label(RichText::new(bi(
        "Passt zu Jahreszeit und Laune. Pausiert im Vollbild und bei Besprechungen, nachts nur ganz ruhige Stücke.",
        "Fits the season and her mood. Pauses in full screen and meetings; only very calm pieces at night.",
    )).color(COL_MUTED()).size(12.5));
}

/// A money/item action waiting for the player's "Bestätigen".
#[derive(Debug, Clone)]
enum Pending {
    Buy { account: String, item: &'static str, n: i64 },
    Sell { account: String, owner: String, item: &'static str },
    Give { from: String, to: String, item: &'static str },
    Transfer { from: String, to: String, amount: i64 },
    Loan { pet: i64, amount: i64 },
    Repay { pet: i64, amount: i64 },
    Asset { pet: i64, id: &'static str },
    StockBuy { pet: i64, symbol: &'static str, amount: i64 },
    StockSell { pet: i64, symbol: &'static str },
}

/// DB snapshot, refreshed after an action or every 0.5 s (the portrait repaints at 30 Hz).
#[derive(Default)]
struct Snap {
    pets: Vec<Pet>,
    cash: HashMap<i64, i64>,
    bank: i64,
    ledger: Vec<(f64, String, i64, i64, String)>,
    events: Vec<(f64, String)>,
    /// Food in stock per pet: own + shared pantry.
    food: HashMap<i64, Vec<(&'static shop::Item, i64)>>,
    at: Option<Instant>,
}

pub struct LifeUi {
    pub(super) open_page: Option<DialogPage>,
    intro_after_switch: bool,
    shelter: bool,
    revision: Option<u64>,
    switching: Option<String>,
    tab: usize,
    sel: i64,
    snap: Snap,
    dirty: bool,
    pending: Option<Pending>,
    toast: Option<(String, bool, Instant)>,
    portraits: HashMap<i64, PreviewTexture>,
    renaming: Option<(i64, String)>,
    trait_buf: HashMap<(i64, &'static str), i64>,
    food_pick: HashMap<i64, &'static str>,
    adopt_name: String,
    adopt_species: String,
    adopt_stage: Stage,
    adopt_traits: [i64; 6],
    /// The look being designed for a new own animal, and edits to adopted ones.
    own: crate::sprites::custom::CustomChar,
    looks: HashMap<i64, crate::sprites::custom::CustomChar>,
    visit: life_visit::VisitUi,
    // shop
    qty: HashMap<&'static str, i64>,
    buyer: String,
    gift_to: String,
    // bank
    xfer_amt: i64,
    xfer_to_bank: bool,
    loan_amt: i64,
    repay_amt: i64,
    goal_label: Option<String>,
    // market
    stock_amt: i64,
    charts: HashMap<&'static str, Vec<f64>>,
    chart_day: String,
    goals: life_goals::GoalsUi,
    album: life_album::AlbumUi,
    ferry: ferry::Ferry,
    story: super::story_ui::StoryUi,
    news: (bool, Option<Instant>),
}

impl LifeUi {
    pub fn new() -> Self {
        Self {
            open_page: None,
            intro_after_switch: false,
            shelter: false,
            revision: None,
            switching: None,
            tab: 0,
            sel: 1,
            snap: Snap::default(),
            dirty: true,
            pending: None,
            toast: None,
            portraits: HashMap::new(),
            renaming: None,
            trait_buf: HashMap::new(),
            food_pick: HashMap::new(),
            adopt_name: String::new(),
            adopt_species: "cat_mochi".into(),
            adopt_stage: Stage::Kitten,
            adopt_traits: [50; 6],
            own: crate::sprites::custom::CustomChar::preset("cat"),
            looks: HashMap::new(),
            visit: Default::default(),
            qty: HashMap::new(),
            buyer: "bank".into(),
            gift_to: "shared".into(),
            xfer_amt: 10,
            xfer_to_bank: true,
            loan_amt: 50,
            repay_amt: 10,
            goal_label: None,
            stock_amt: 10,
            charts: HashMap::new(),
            chart_day: String::new(),
            goals: Default::default(),
            album: Default::default(),
            ferry: Default::default(),
            story: Default::default(),
            news: (false, None),
        }
    }

    pub(super) fn welcome(&mut self, cfg: &Config, store: &MemoryStore) {
        *self = Self::new();
        self.revision = Some(store.mode_revision());
        if game::goals::mode(cfg) != "story" {
            self.switching = Some("story".into());
            self.intro_after_switch = true;
        } else {
            self.go_post();
            self.story.start_intro(cfg, store);
        }
    }

    pub(super) fn in_scene(&self) -> bool {
        self.tab == POST_TAB && self.story.in_scene()
    }

    #[cfg(test)]
    pub(super) fn qa_tab(&mut self, tab: usize) { self.tab = tab; self.dirty = true; }

    pub fn go_post(&mut self) {
        self.tab = POST_TAB;
    }

    #[cfg(all(test, target_os = "windows"))]
    pub(super) fn show_station_for_capture(&mut self) {
        self.go_post();
        self.story.show_station_for_capture();
    }

    #[cfg(all(test, target_os = "windows"))]
    pub(super) fn show_scene_for_capture(&mut self, st: &crate::story::Story) {
        self.go_post();
        self.story.show_scene_for_capture(st);
    }

    /// The dialog window was opened again.
    pub fn reopened(&mut self) {
        self.story.reopened();
    }

    fn refresh(&mut self, ctx: &egui::Context, cfg: &Config, store: &MemoryStore) {
        let stale = self.snap.at.is_none_or(|t| t.elapsed() > Duration::from_millis(500));
        // Don't swap data under a dragged slider.
        if !(self.dirty || stale && !ctx.input(|i| i.pointer.any_down())) {
            return;
        }
        // Name/character may have changed in Settings (writes only when different).
        game::sync_kylie(cfg, store);
        let pets = game::pets(store);
        self.snap.cash = pets.iter().map(|p| (p.id, money::balance(store, &p.cash_account()))).collect();
        self.snap.bank = money::balance(store, "bank");
        self.snap.ledger = money::ledger(store, None, 40);
        self.snap.events = game::recent_events(store, 50);
        let shared: HashMap<String, i64> = money::items(store, "shared").into_iter().collect();
        self.snap.food = pets
            .iter()
            .map(|p| {
                let own: HashMap<String, i64> = money::items(store, &p.id.to_string()).into_iter().collect();
                let stock = shop::CATALOG
                    .iter()
                    .chain(game::village::GOODS)
                    .filter(|i| i.kind == shop::Kind::Food)
                    .map(|i| (i, own.get(i.id).copied().unwrap_or(0) + shared.get(i.id).copied().unwrap_or(0)))
                    .filter(|(_, n)| *n > 0)
                    .collect();
                (p.id, stock)
            })
            .collect();
        if !pets.iter().any(|p| p.id == self.sel) {
            self.sel = pets.first().map_or(1, |p| p.id);
        }
        self.snap.pets = pets;
        self.snap.at = Some(Instant::now());
        self.dirty = false;
    }

    fn say(&mut self, text: impl Into<String>, ok: bool) {
        self.toast = Some((text.into(), ok, Instant::now()));
        self.dirty = true;
    }

    fn pet_name(&self, id: i64) -> String {
        self.snap.pets.iter().find(|p| p.id == id).map_or_else(|| format!("#{id}"), |p| p.name.clone())
    }

    fn acc_label(&self, acc: &str) -> String {
        match acc.strip_prefix("cash:").and_then(|s| s.parse().ok()) {
            Some(id) => format!("👛 {}", self.pet_name(id)),
            None => bi("🏦 Gemeinsame Bank", "🏦 Shared bank").into(),
        }
    }

    fn owner_label(&self, owner: &str) -> String {
        match owner.parse() {
            Ok(id) => format!("🐾 {}", self.pet_name(id)),
            Err(_) => bi("🧺 Vorratskammer", "🧺 Pantry").into(),
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, tx: &Sender<DialogAction>) {
        let ctx = ui.ctx().clone();
        let revision = store.mode_revision();
        if self.revision.is_some_and(|old| old != revision) {
            let failed = self.switching.as_deref().is_some_and(|mode| mode != game::goals::mode(cfg));
            // Drop old pets, confirmations, cached prices, story player and all
            // edit buffers together. Pet IDs alone cannot identify a profile.
            let intro = self.intro_after_switch && !failed;
            *self = Self { tab: self.tab, ..Self::new() };
            if intro { self.welcome(cfg, store); }
            // life_work also keeps the bank confirmation in egui across tabs.
            ctx.data_mut(|d| d.remove_by_type::<Option<Pending>>());
            if failed {
                self.say(bi("Spielstand konnte nicht geöffnet werden.", "Could not open this save."), false);
            }
        }
        self.revision = Some(revision);
        if self.switching.is_some() {
            ui.spinner();
            ctx.request_repaint_after(Duration::from_millis(50));
            return;
        }
        let n = TABS.len();
        // Ctrl+Shift+Tab first: a Ctrl pattern also matches Ctrl+Shift.
        let step = if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::Tab)) {
            n - 1
        } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Tab)) {
            1
        } else {
            0
        };
        let key_switch = step != 0;
        if key_switch {
            self.tab = (self.tab + step) % n;
        }
        while tab_hidden(cfg, self.tab) {
            self.tab = (self.tab + step.max(1)) % n;
        }
        self.refresh(&ctx, cfg, store);

        if !self.in_scene() {
            if self.news.1.is_none_or(|t| t.elapsed() > Duration::from_millis(500)) {
                let story = crate::story::Story::new(store, crate::story::profile(cfg));
                self.news = (!story.keys_with_prefix("pending_letter:").is_empty(), Some(Instant::now()));
            }
            let wide = ui.available_width() >= 1000.0;
            let tiny = ui.available_width() < 440.0;
            ui.horizontal_wrapped(|ui| {
                for i in [0, POST_TAB, 7] {
                    let (de,en) = TABS[i];
                    let label = match i {
                        POST_TAB if self.news.0 => bi("✉ Post • neu", "✉ Post • new"),
                        0 if tiny => bi("🐾 Tiere", "🐾 Pets"),
                        _ => bi(de,en),
                    };
                    if tab_pill(ui, self.tab == i, label) { self.tab = i; }
                }
                for (title, items) in [(bi("Entdecken", "Explore"), &[11,5,6,10][..]), (bi("Verwalten", "Manage"), &[1,2,3,4,8][..])] {
                    let selected = items.contains(&self.tab);
                    let (de,en) = TABS[self.tab];
                    let mut list = |ui: &mut egui::Ui| {
                        for &i in items {
                            if !tab_hidden(cfg,i) && tab_pill(ui, i == self.tab, bi(TABS[i].0, TABS[i].1)) {
                                self.tab = i;
                                if !wide { ui.close_menu(); }
                            }
                        }
                        if items[0] == 11 {
                            for (caption, action) in [(bi("🏡 Ins Dorf", "🏡 To the village"), DialogAction::GoVillage),
                                                       (bi("📖 Unser Jahr", "📖 Our year"), DialogAction::OpenReview)] {
                                if ui.button(caption).clicked() {
                                    let _ = tx.send(action);
                                    if !wide { ui.close_menu(); }
                                }
                            }
                        }
                    };
                    if wide { list(ui); } else { ui.menu_button(if selected { bi(de,en) } else { title }, list); }
                }
            });
            ui.add_space(5.0);
        }

        let scroll = ("life_scroll", self.tab, (self.tab == POST_TAB).then(|| self.story.scroll_key()));
        egui::ScrollArea::both().id_salt(scroll).min_scrolled_height(44.0).auto_shrink([false, false]).show(ui, |ui| {
            if let Some((text, ok, at)) = &self.toast {
                let age = at.elapsed().as_secs_f32();
                if age < 5.0 {
                    let a = if reduced(cfg) { 1.0 } else { (5.0 - age).min(1.0) };
                    let col = if *ok { COL_OK() } else { COL_WARN() };
                    status_badge(ui, text, col.gamma_multiply(a), COL_PANEL());
                    ui.add_space(6.0);
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
            }

            match self.tab {
                0 => self.tab_pets(ui, cfg, store, tx),
                1 => self.tab_shop(ui, cfg, store),
                2 => self.tab_bank(ui, cfg, store),
                3 => self.tab_work(ui, cfg, store),
                4 => self.tab_market(ui, cfg, store),
                5 => {
                    if let Some(t) = self.goals.show(ui, cfg, store, &self.snap.pets) {
                        self.tab = t;
                    }
                    self.dirty |= std::mem::take(&mut self.goals.changed);
                }
                6 => self.tab_journal(ui),
                7 => self.tab_house(ui, cfg, store),
                8 => self.tab_options(ui, cfg, store, tx),
                10 => self.tab_visit(ui, cfg, store),
                11 => self.ferry.show(ui, cfg, store, &self.snap.pets),
                _ => {
                    self.story.show_post(ui, cfg, store);
                    if std::mem::take(&mut self.story.to_village) {
                        let _ = tx.send(DialogAction::GoStory);
                    }
                }
            }
        });

        if let Some(mode) = self.goals.requested_mode.take() {
            if tx.send(DialogAction::SwitchMode(mode.clone())).is_ok() {
                self.switching = Some(mode);
                ctx.request_repaint();
            } else {
                self.say(bi("Wechsel fehlgeschlagen.", "Mode switch failed."), false);
            }
            return;
        }
        self.confirm_modal(&ctx, cfg, store);
        if key_switch {
            // egui's own Tab focus-walk also ran on Ctrl+Tab; drop that focus so ←/→ keep working.
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
    }

    // ---------- confirmation ----------

    fn describe(&self, p: &Pending, cfg: &Config, store: &MemoryStore) -> String {
        let item = |id: &str| shop::item(id).map_or_else(|| id.to_string(), |i| format!("{} {}", i.icon, i.name()));
        match p {
            Pending::Buy { account, item: id, n } => {
                let total = shop::item(id).map_or(0, |i| shop::price(cfg, i)) * n;
                let balance = money::balance(store, account);
                let after = if balance < total {
                    format!("{} {}", bi("Es fehlen", "Short by"), total - balance)
                } else {
                    (balance - total).to_string()
                };
                format!(
                    "{n}× {}\n{}: {total}🍪\n{}: {}\n{}: {}\n{}: {} 🍪 → {} 🍪",
                    item(id), bi("Preis", "Price"), bi("Bezahlt von", "Paid by"), self.acc_label(account),
                    bi("Geht an", "Goes to"), self.owner_label("shared"),
                    bi("Verfügbar", "Available"), balance, after
                )
            }
            Pending::Sell { account, owner, item: id } => {
                let back = shop::item(id).map_or(0, |i| (shop::price(cfg, i) / 2).max(1));
                format!(
                    "1× {} {}\n{}: {back}🍪 ({})\n{}: {}\n{}: {}",
                    item(id), bi("verkaufen", "sell"), bi("Erlös", "You get"), bi("halber Preis", "half price"),
                    bi("Aus", "From"), self.owner_label(owner), bi("Geld an", "Money to"), self.acc_label(account)
                )
            }
            Pending::Give { from, to, item: id } => format!(
                "1× {} {}\n{}: {}\n{}: {}",
                item(id), bi("verschenken", "give away"), bi("Von", "From"), self.owner_label(from), bi("An", "To"), self.owner_label(to)
            ),
            Pending::Transfer { from, to, amount } => format!(
                "{amount}🍪 {}\n{}: {}\n{}: {}",
                bi("überweisen", "transfer"), bi("Von", "From"), self.acc_label(from), bi("An", "To"), self.acc_label(to)
            ),
            Pending::Loan { pet, amount } => format!(
                "{} {amount}🍪 {} {}\n{}: {} %\n{}: {}🍪",
                bi("Kredit über", "Loan of"), bi("für", "for"), self.pet_name(*pet),
                bi("Zinsen pro Tag", "Interest per day"), career::LOAN_RATE_DAY * 100.0,
                bi("Schulden danach", "Debt afterwards"), career::debt(store, *pet) + amount
            ),
            Pending::Repay { pet, amount } => format!(
                "{}: {}🍪\n{}: {}",
                bi("Kredit tilgen", "Repay loan"), (*amount).min(career::debt(store, *pet)),
                bi("Bezahlt von", "Paid by"), self.acc_label(career::BANK)
            ),
            Pending::Asset { id, .. } => {
                let a = career::ASSETS.iter().find(|a| a.id == *id);
                format!(
                    "{} {}\n{}: {}🍪\n{}: {}",
                    a.map_or("", |a| a.icon), a.map_or("", |a| a.name()), bi("Preis", "Price"),
                    a.map_or(0, |a| life_work::asset_price(cfg, a)), bi("Bezahlt von", "Paid by"),
                    self.acc_label(career::BANK)
                )
            }
            Pending::StockBuy { symbol, amount, .. } => {
                let px = market::ticker(symbol).map_or(1.0, market::price);
                format!(
                    "{symbol} {} {amount}🍪 (≈ {:.3} × {px:.2}🍪)\n{}: {}",
                    bi("kaufen für", "buy for"), *amount as f64 / px, bi("Bezahlt von", "Paid by"),
                    self.acc_label(market::ACCOUNT)
                )
            }
            Pending::StockSell { pet, symbol } => {
                let (q, _) = market::holding(store, *pet, symbol);
                let px = market::ticker(symbol).map_or(0.0, market::price);
                format!(
                    "{} {q:.3} {symbol} {}\n≈ {}🍪 → {}",
                    bi("Alle", "Sell all"), bi("verkaufen", ""), (q * px).floor(), self.acc_label(market::ACCOUNT)
                )
            }
        }
    }

    fn confirm_modal(&mut self, ctx: &egui::Context, cfg: &Config, store: &MemoryStore) {
        let Some(p) = self.pending.clone() else { return };
        let text = self.describe(&p, cfg, store);
        let (mut confirm, mut cancel) = (false, false);
        let resp = egui::Modal::new(egui::Id::new("life_confirm")).show(ctx, |ui| {
            ui.set_width((ctx.screen_rect().width() - 48.0).clamp(200.0, 360.0));
            ui.heading(RichText::new(bi("Bitte bestätigen", "Please confirm")).color(COL_ACCENT_TEXT()));
            ui.add_space(6.0);
            ui.label(RichText::new(text).color(COL_TEXT()).size(15.0));
            ui.add_space(4.0);
            ui.label(RichText::new(bi("Nur Spielgeld – kein echtes Geld.", "Play money only – no real money.")).color(COL_MUTED()).size(12.0));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                confirm = accent_button(ui, bi("✔ Bestätigen", "✔ Confirm")).clicked();
                cancel = ui.button(bi("Abbrechen", "Cancel")).clicked();
            });
        });
        if confirm {
            // The only place a player Consent is created: this click on "Bestätigen".
            match execute(&p, cfg, store, Consent::confirmed()) {
                Ok(msg) => self.say(msg, true),
                Err(e) => self.say(format!("✖ {e}"), false),
            }
        }
        if confirm || cancel || resp.should_close() {
            self.pending = None;
            self.dirty = true;
        }
    }

    // ---------- shared widgets ----------

    /// Chip row to pick the pet a tab works on. ←/→ switch while nothing has keyboard focus.
    fn pet_chips(&mut self, ui: &mut egui::Ui) {
        let ids: Vec<i64> = self.snap.pets.iter().filter(|p| p.active).map(|p| p.id).collect();
        if ids.is_empty() {
            return;
        }
        // A retired pet can't stay the target of bank/work/market.
        if !ids.contains(&self.sel) {
            self.sel = ids[0];
        }
        let pos = ids.iter().position(|&i| i == self.sel).unwrap_or(0);
        if ui.memory(|m| m.focused().is_none()) {
            if ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                self.sel = ids[(pos + 1) % ids.len()];
            } else if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
                self.sel = ids[(pos + ids.len() - 1) % ids.len()];
            }
        }
        ui.horizontal_wrapped(|ui| {
            for &id in &ids {
                if tab_pill(ui, id == self.sel, &self.pet_name(id)) {
                    self.sel = id;
                }
            }
        });
        ui.add_space(6.0);
    }

    fn selected(&self) -> Option<Pet> {
        self.snap.pets.iter().find(|p| p.id == self.sel).cloned()
    }

    // ---------- 1. pets ----------

    fn tab_pets(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, tx: &Sender<DialogAction>) {
        let speed = Speed::from_cfg(cfg);
        if !cfg.get_bool("game.stage_chosen", false) {
            if let Some(kylie) = self.snap.pets.iter().find(|p| p.id == 1).cloned() {
                self.stage_choice(ui, cfg, store, &kylie, speed);
            }
        }
        if self.shelter {
            if ui.button(bi("← Meine Tiere", "← My pets")).clicked() { self.shelter = false; }
            self.adoption(ui, store, speed);
            return;
        }
        self.quarrel_card(ui, cfg, store);
        let pets = self.snap.pets.clone();
        for p in &pets {
            ui.push_id(p.id, |ui| self.pet_card(ui, cfg, store, tx, p, speed));
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button(bi("Aussehen", "Appearance")).clicked() { self.open_page = Some(DialogPage::CharacterTree); }
            if ui.button(bi("Beziehungen", "Relationships")).clicked() { self.open_page = Some(DialogPage::Friendship); }
            if ui.button(bi("Neue Tiere", "New pets")).clicked() { self.shelter = true; }
            if ui.button(bi("⚓ Die letzte Fähre", "⚓ The last ferry")).clicked() { self.tab=11; }
        });
    }

    fn stage_choice(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, kylie: &Pet, speed: Speed) {
        egui::Frame::new()
            .fill(COL_PANEL())
            .corner_radius(CornerRadius::same(14))
            .stroke(Stroke::new(1.5, COL_ACCENT()))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                let q = if is_en() { format!("🎂 How old should {} be?", kylie.name) } else { format!("🎂 Wie alt soll {} sein?", kylie.name) };
                ui.label(RichText::new(q).strong().size(18.0).color(COL_ACCENT_TEXT()));
                ui.label(RichText::new(bi(
                    "Neu: Tiere werden jetzt älter. Du darfst einmal aussuchen, wo sie startet – „Erwachsen“ lässt alles genau wie bisher.",
                    "New: pets grow up now. You may pick once where she starts – “Adult” keeps everything exactly as before.",
                )).color(COL_MUTED()));
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for st in Stage::ALL {
                        let clicked = if st == Stage::Adult { accent_button(ui, st.label()).clicked() } else { ui.button(st.label()).clicked() };
                        if clicked {
                            if st != Stage::Adult {
                                if let Some(mut fresh) = game::pet(store, kylie.id) {
                                    fresh.days = speed.days_for(st, 0.0);
                                    game::save_pet(store, &fresh);
                                }
                            }
                            cfg.set_bool("game.stage_chosen", true);
                            cfg.save();
                            let line = format!("{} – {}", kylie.name, st.label());
                            self.say(format!("✔ {line}"), true);
                        }
                    }
                });
            });
        ui.add_space(8.0);
    }

    fn pet_card(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, tx: &Sender<DialogAction>, p: &Pet, speed: Speed) {
        let ctx = ui.ctx().clone();
        let kylie = p.id == 1;
        let (stage, pct) = p.stage(speed);
        section_card(ui, |ui| {
            let layout = if ui.available_width() < 460.0 { egui::Layout::top_down(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Center) };
            // Starts flat: `with_layout` would centre the row in the whole height of a tall window.
            ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 0.0), layout, |ui| {
                // Portrait: Kylie keeps the classic big one; younger pets are drawn smaller.
                ui.vertical(|ui| {
                    let worn: Vec<String> = if kylie { cfg.get_str("fun.worn", "").split(',').map(str::to_owned).collect() } else { Vec::new() };
                    let base = if kylie { 196.0 } else { 130.0 };
                    // ponytail: every portrait re-renders at 30 fps; throttle the small ones if 6 pets get heavy.
                    let tex = self.portraits.entry(p.id).or_insert_with(PreviewTexture::new);
                    if stage == Stage::Egg {
                        if tex.egg(ui, &p.species, pct as f32, base) && kylie {
                            self.go_post();
                            self.story.start_intro(cfg, store);
                        }
                    } else {
                        tex.show(ui, &ctx, &p.species, &worn, base * stage.scale().max(0.75));
                    }
                    if !p.active {
                        ui.label(RichText::new(bi("💤 im Ruhestand", "💤 retired")).color(COL_MUTED()));
                    }
                });
                ui.vertical(|ui| {
                    self.name_row(ui, cfg, store, tx, p);
                    if stage == Stage::Egg {
                        ui.label(RichText::new(bi("Psst … unter dem Kissen klopft es.", "Psst … there’s a knock under the pillow.")).size(18.0));
                        if kylie && accent_button(ui, bi("Hilf dem Ei beim Wackeln", "Help the egg wobble")).clicked() {
                            self.go_post();
                            self.story.start_intro(cfg, store);
                        }
                    } else if let Some((de, en)) = shop::favorite_food(p).and_then(|f| shop::food_memory(f.id)) {
                        ui.label(RichText::new(bi(de, en)).size(17.0).color(COL_TEXT()));
                    }
                    if !p.visiting && stage != Stage::Egg {
                        self.feed_row(ui, store, tx, p, kylie && get_care_stats(cfg).hunger < 65);
                    }
                    if stage != Stage::Egg {
                        if let Some(f) = shop::favorite_food(p) {
                            ui.label(format!("{} {} {}", bi("Liebt", "Loves"), f.icon, f.name()));
                        }
                    }
                    egui::CollapsingHeader::new(bi("Pflege & Wachstum", "Care & growth")).id_salt(("care",p.id)).show(ui, |ui| {
                    if kylie {
                        let level = crate::fun::level_for(store.get_friendship_points()).0;
                        ui.label(RichText::new(format!("{} {level}", bi("Freundschaftsstufe", "Friendship level"))).color(COL_ACCENT_TEXT()));
                    }
                    // Stage + progress to the next one.
                    let next = if stage == Stage::Experienced { String::new() } else { format!(" → {}", Stage::from_i(stage as i64 + 1).label()) };
                    ui.label(RichText::new(format!("{}{next}   ·   {:.0} %", stage.label(), pct * 100.0)).strong().color(COL_TEXT()));
                    let v = smooth(&ctx, cfg, ("stage", p.id), pct as f32, 0.6);
                    ui.add(egui::ProgressBar::new(v).fill(COL_OK()).desired_height(7.0));
                    if cfg.get_bool("game.growth_paused", false) {
                        ui.label(RichText::new(bi("⏸ Wachstum pausiert", "⏸ Growth paused")).color(COL_MUTED()).size(12.0));
                    }
                    let (hunger, happy) = if kylie {
                        let c = get_care_stats(cfg);
                        (c.hunger as f64, c.happiness as f64)
                    } else {
                        (p.hunger, p.happiness)
                    };
                    for (key, label, value, col) in [
                        ("h", bi("Sättigung", "Fullness"), hunger, COL_WARN()),
                        ("m", bi("Stimmung", "Mood"), happy, COL_OK()),
                        ("e", bi("Energie", "Energy"), p.energy, Color32::from_rgb(130, 170, 255)),
                    ] {
                        let v = smooth(&ctx, cfg, (key, p.id), value as f32 / 100.0, 0.6);
                        ui.label(RichText::new(format!("{label}   ·   {value:.0} %")).color(COL_TEXT()));
                        ui.add(egui::ProgressBar::new(v).fill(col).desired_height(7.0));
                    }
                    let cash = self.snap.cash.get(&p.id).copied().unwrap_or(0);
                    ui.label(format!("👛 {cash}🍪"));
                    });
                });
            });
            ui.add_space(4.0);
            if p.visiting {
                ui.label(RichText::new(bi("🧳 Gerade zu Besuch, dort wird sie bestens versorgt. Mehr dazu unter „Reisen“.", "🧳 On a visit right now and very well looked after. More under “Travel”.")).color(COL_ACCENT_TEXT()));
            }
            egui::CollapsingHeader::new(bi("🎭 Persönlichkeit", "🎭 Personality")).id_salt(("traits", p.id)).show(ui, |ui| {
                for (key, de, en) in TRAITS {
                    let mut v = self.trait_buf.get(&(p.id, key)).copied().unwrap_or_else(|| p.trait_set(key));
                    let learned = match p.drift(key) {
                        0 => String::new(),
                        d => format!("  ({d:+} {})", bi("gelernt", "learned")),
                    };
                    let r = ui.add(egui::Slider::new(&mut v, 0..=100).text(format!("{}{learned}", bi(de, en))));
                    if r.changed() {
                        self.trait_buf.insert((p.id, key), v);
                    }
                    // Write once per drag (or per keyboard step), never every frame.
                    if (r.drag_stopped() || r.changed() && !r.dragged()) && self.trait_buf.contains_key(&(p.id, key)) {
                        if let Some(mut fresh) = game::pet(store, p.id) {
                            fresh.traits[key] = serde_json::json!(v);
                            game::save_pet(store, &fresh);
                        }
                        self.trait_buf.remove(&(p.id, key));
                        self.dirty = true;
                    }
                }
                ui.label(RichText::new(bi(
                    "Den Rest lernt jedes Tier selbst: Spielen, Streicheln, Ausflüge und Arbeit formen es Tag für Tag ein wenig.",
                    "Every pet learns the rest by itself: play, petting, trips and work shape it a little day by day.",
                )).color(COL_MUTED()).size(12.0));
            });
            if !kylie && crate::sprites::is_custom(&p.species) {
                egui::CollapsingHeader::new(bi("🎨 Aussehen ändern", "🎨 Change the look")).id_salt(("look", p.id)).show(ui, |ui| {
                    let now = crate::sprites::custom::look(&p.species);
                    let look = self.looks.entry(p.id).or_insert_with(|| now.clone());
                    // Portraits use the pet ids; the editors next to them the negative ones, the shelter 0.
                    super::animal_editor::show(ui, look, self.portraits.entry(-p.id).or_insert_with(PreviewTexture::new));
                    let changed = *look != now;
                    let id = look.id();
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(changed, egui::Button::new(bi("✔ So soll es aussehen", "✔ Keep this look"))).clicked() {
                            if let Some(mut fresh) = game::pet(store, p.id) {
                                fresh.species = id;
                                game::save_pet(store, &fresh);
                            }
                            // The companion on the desktop changes right away.
                            cfg.set_i64("game.pet_rev", cfg.get_i64("game.pet_rev", 0) + 1);
                            self.dirty = true;
                        }
                        if ui.add_enabled(changed, egui::Button::new(bi("Zurück", "Undo"))).clicked() {
                            self.looks.remove(&p.id);
                        }
                    });
                });
            }
            if !kylie {
                let mut active = p.active;
                if ui.checkbox(&mut active, bi("Aktiv (im Ruhestand ruht alles: kein Hunger, kein Wachstum)", "Active (retired pets rest: no hunger, no growth)")).changed() {
                    if let Some(mut fresh) = game::pet(store, p.id) {
                        if active && !fresh.active {
                            // Retired time is rest, not absence: no catch-up, no "welcome back".
                            fresh.care_ts = chrono::Local::now().timestamp() as f64;
                        }
                        fresh.active = active;
                        game::save_pet(store, &fresh);
                    }
                    self.dirty = true;
                }
            }
        });
    }

    fn name_row(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, tx: &Sender<DialogAction>, p: &Pet) {
        ui.horizontal_wrapped(|ui| {
            let editing = self.renaming.as_ref().is_some_and(|(id, _)| *id == p.id);
            if !editing {
                ui.label(RichText::new(&p.name).heading().color(COL_TEXT()));
                if ui.small_button("✏").on_hover_text(bi("Umbenennen", "Rename")).clicked() {
                    self.renaming = Some((p.id, p.name.clone()));
                    ui.memory_mut(|m| m.request_focus(egui::Id::new(("rename", p.id))));
                }
                return;
            }
            let Some((_, buf)) = self.renaming.as_mut() else { return };
            let r = ui.add(egui::TextEdit::singleline(buf).id(egui::Id::new(("rename", p.id))).desired_width(160.0).char_limit(24));
            let done = r.lost_focus() || ui.button("✔").clicked();
            if done {
                let name = buf.trim().to_string();
                self.renaming = None;
                if !name.is_empty() && name != p.name {
                    if p.id == 1 {
                        // sync_kylie copies pet.name into the DB, so the config is the source of truth.
                        cfg.set_str("pet.name", &name);
                        cfg.save();
                        let _ = tx.send(DialogAction::ConfigChanged);
                    }
                    if let Some(mut fresh) = game::pet(store, p.id) {
                        fresh.name = name;
                        game::save_pet(store, &fresh);
                    }
                    self.dirty = true;
                }
            }
        });
    }

    fn feed_row(&mut self, ui: &mut egui::Ui, store: &MemoryStore, tx: &Sender<DialogAction>, p: &Pet, hungry: bool) {
        let foods = self.snap.food.get(&p.id).cloned().unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            if p.id == 1 {
                // Through the main loop so the desktop cat eats and reacts (she picks her favourite in stock).
                let feed = bi("🐟 Füttern", "🐟 Feed");
                if (if hungry { accent_button(ui, feed) } else { ui.button(feed) }).clicked() {
                    let _ = tx.send(DialogAction::FeedPet);
                    self.dirty = true;
                }
                let pet = bi("Streicheln", "Pet");
                if (if hungry { ui.button(pet) } else { accent_button(ui, pet) }).clicked() {
                    let _ = tx.send(DialogAction::PlayWithPet);
                }
                if ui.button(bi("Wollknäuel werfen", "Throw yarn")).clicked() {
                    let _ = tx.send(DialogAction::SpawnYarn);
                }
            } else if !foods.is_empty() && p.active {
                let pick = self.food_pick.get(&p.id).copied().filter(|id| foods.iter().any(|(f, _)| f.id == *id)).unwrap_or(foods[0].0.id);
                let mut chosen = pick;
                egui::ComboBox::from_id_salt(("food", p.id))
                    .selected_text(shop::item(pick).map_or("", |i| i.name()))
                    .show_ui(ui, |ui| {
                        for (f, n) in &foods {
                            ui.selectable_value(&mut chosen, f.id, format!("{} {} ×{n}", f.icon, f.name()));
                        }
                    });
                self.food_pick.insert(p.id, chosen);
                if accent_button(ui, bi("Füttern", "Feed")).clicked() {
                    if let Some(mut fresh) = game::pet(store, p.id) {
                        match shop::feed(store, &mut fresh, chosen) {
                            Some(reaction) => self.say(format!("{}: {reaction}", fresh.name), true),
                            None => self.say(bi("Davon ist nichts mehr da.", "None of that left."), false),
                        }
                    }
                }
            }
            if foods.is_empty() {
                ui.label(RichText::new(bi("Kein Futter im Vorrat 🥺", "No food in stock 🥺")).color(COL_WARN()));
                if ui.button(bi("🛒 Zum Laden", "🛒 To the shop")).clicked() {
                    self.tab = SHOP_TAB;
                }
            }
        });
    }

    fn adoption(&mut self, ui: &mut egui::Ui, store: &MemoryStore, speed: Speed) {
        section_card(ui, |ui| {
            ui.label(RichText::new(bi("🏠 Tierheim – ein neues Familienmitglied", "🏠 Adoption centre – a new family member")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            if self.snap.pets.len() >= MAX_PETS {
                ui.label(RichText::new(bi("Euer Zuhause ist voll – höchstens 6 Tiere.", "Your home is full – 6 pets at most.")).color(COL_MUTED()));
                return;
            }
            egui::Grid::new("adopt_grid").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label(bi("Name", "Name"));
                ui.add(egui::TextEdit::singleline(&mut self.adopt_name).hint_text(bi("z. B. Luna", "e.g. Luna")).char_limit(24));
                ui.end_row();
                ui.label(bi("Tierart", "Species"));
                let unlocked: Vec<_> = crate::sprites::CHARACTERS
                    .iter()
                    .filter(|c| crate::pet_care::is_character_unlocked(c.id, Some(store)).0)
                    .collect();
                let cur = crate::sprites::get_character_info(&self.adopt_species);
                let own = bi("🎨 Eigenes Tier gestalten", "🎨 Design your own animal");
                let selected = if self.adopt_species == "custom" { own.to_string() } else { format!("{} {} ({})", dialog_text(cur.emoji), cur.name, cur.species()) };
                egui::ComboBox::from_id_salt("adopt_species").selected_text(selected).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.adopt_species, "custom".into(), own);
                    for c in unlocked {
                        ui.selectable_value(&mut self.adopt_species, c.id.to_string(), format!("{} {} ({})", dialog_text(c.emoji), c.name, c.species()));
                    }
                });
                ui.end_row();
                ui.label(bi("Alter", "Age"));
                egui::ComboBox::from_id_salt("adopt_stage").selected_text(self.adopt_stage.label()).show_ui(ui, |ui| {
                    for st in Stage::ALL {
                        ui.selectable_value(&mut self.adopt_stage, st, st.label());
                    }
                });
                ui.end_row();
                for (i, (_, de, en)) in TRAITS.iter().enumerate() {
                    ui.label(bi(de, en));
                    ui.add(egui::Slider::new(&mut self.adopt_traits[i], 0..=100));
                    ui.end_row();
                }
            });
            if self.adopt_species == "custom" {
                super::animal_editor::show(ui, &mut self.own, self.portraits.entry(0).or_insert_with(PreviewTexture::new));
            }
            let name = self.adopt_name.trim().to_string();
            if ui.add_enabled(!name.is_empty(), egui::Button::new(RichText::new(bi("💕 Adoptieren", "💕 Adopt")).strong().color(Color32::from_rgb(24, 24, 30))).fill(COL_ACCENT())).clicked() {
                let traits: serde_json::Map<String, serde_json::Value> =
                    TRAITS.iter().zip(self.adopt_traits).map(|((k, _, _), v)| (k.to_string(), serde_json::json!(v))).collect();
                let species = if self.adopt_species == "custom" { self.own.id() } else { self.adopt_species.clone() };
                match game::adopt(store, &name, &species, self.adopt_stage, speed, serde_json::Value::Object(traits)) {
                    Some(id) => {
                        self.sel = id;
                        self.adopt_name.clear();
                        self.shelter = false;
                        self.dirty = true;
                        let msg = if is_en() { format!("🎉 Welcome home, {name}!") } else { format!("🎉 Willkommen zu Hause, {name}!") };
                        self.say(msg, true);
                    }
                    None => self.say(bi("Adoption hat nicht geklappt.", "Adoption failed."), false),
                }
            }
        });
    }

    // ---------- 6. journal ----------

    fn tab_journal(&mut self, ui: &mut egui::Ui) {
        section_card(ui, |ui| {
            ui.label(RichText::new(bi("📖 Was zuletzt passiert ist", "📖 What happened lately")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            if self.snap.events.is_empty() {
                ui.label(RichText::new(bi("Noch ist alles ruhig. ✨", "All quiet so far. ✨")).color(COL_MUTED()));
            }
            let now = chrono::Local::now().timestamp() as f64;
            for (ts, text) in &self.snap.events {
                // Long reports show their first two lines; the rest unfolds.
                let (head, details) = match text.match_indices('\n').nth(1) {
                    Some((i, _)) => (&text[..i], Some(&text[i + 1..])),
                    None => (text.as_str(), None),
                };
                ui.horizontal_wrapped(|ui| {
                    ui.add_sized([110.0, 18.0], egui::Label::new(RichText::new(rel_time(now - ts)).color(COL_MUTED()).size(12.5)));
                    ui.label(RichText::new(head).color(COL_TEXT()));
                });
                if let Some(details) = details {
                    egui::CollapsingHeader::new("Details").id_salt(("journal", ts.to_bits(), text)).show(ui, |ui| {
                        ui.label(RichText::new(details).color(COL_TEXT()));
                    });
                }
            }
        });
    }

    // ---------- 7. options ----------

    fn tab_options(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore, tx: &Sender<DialogAction>) {
        section_card(ui, |ui| {
            ui.label(RichText::new(bi("🌱 Wachstum", "🌱 Growth")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            let cur = Speed::from_cfg(cfg);
            ui.horizontal_wrapped(|ui| {
                for s in Speed::ALL {
                    if ui.radio(cur == s, s.label()).clicked() && cur != s {
                        game::set_speed(cfg, store, s);
                        self.say(format!("✔ {}: {}", bi("Tempo", "Speed"), s.label()), true);
                    }
                }
            });
            let t = cur.thresholds();
            let line = if is_en() {
                format!("Adult after {} active days, experienced after {}. Each pet keeps its progress when you switch.", t[5], t[6])
            } else {
                format!("Erwachsen nach {} aktiven Tagen, erfahren nach {}. Beim Wechsel behält jedes Tier seinen Fortschritt.", t[5], t[6])
            };
            ui.label(RichText::new(line).color(COL_MUTED()).size(12.5));
        });
        section_card(ui, |ui| {
            ui.label(RichText::new(bi("🎚 Schwierigkeit", "🎚 Difficulty")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            let cur = cfg.get_str("game.difficulty", "balanced");
            ui.horizontal_wrapped(|ui| {
                for (id, de, en) in [("cozy", "Gemütlich", "Cozy"), ("balanced", "Ausgewogen", "Balanced"), ("demanding", "Fordernd", "Demanding")] {
                    if ui.radio(cur == id, bi(de, en)).clicked() && cur != id {
                        cfg.set_str("game.difficulty", id);
                        cfg.save();
                        self.dirty = true;
                    }
                }
            });
            ui.label(RichText::new(bi("Beeinflusst Preise und Löhne.", "Affects prices and wages.")).color(COL_MUTED()).size(12.5));
        });
        section_card(ui, |ui| {
            ui.label(RichText::new(bi("🎶 Musik", "🎶 Music")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            music_controls(ui, cfg);
        });
        section_card(ui, |ui| {
            ui.label(RichText::new(bi("🧩 Spielsysteme", "🧩 Game systems")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            for (key, def, de, en) in [
                ("game.economy", true, "Wirtschaft (Einnahmen, Zinsen, Miete)", "Economy (income, interest, rent)"),
                ("game.market", true, "Börse (nur Spielgeld)", "Market (play money only)"),
                ("game.inflation", true, "Sanfte Inflation (Preise steigen langsam, max. +50 %)", "Gentle inflation (prices rise slowly, max +50 %)"),
                ("game.auto_feed", true, "Automatisch füttern, während du weg bist", "Feed automatically while you’re away"),
                ("game.quarrels", true, "Kleine Streitereien zwischen Tieren (selten, enden immer gut)", "Little quarrels between pets (rare, always end well)"),
                ("game.growth_paused", false, "Wachstum pausieren", "Pause growth"),
                ("game.evening_card", false, "Nach dem Finale eine freiwillige Abendkarte erhalten", "Receive an optional evening card after the finale"),
            ] {
                let mut on = cfg.get_bool(key, def);
                if ui.checkbox(&mut on, bi(de, en)).changed() {
                    cfg.set_bool(key, on);
                    cfg.save();
                    self.dirty = true;
                }
            }
        });
        section_card(ui, |ui| {
            ui.label(RichText::new(bi("🙈 Alles ausblenden", "🙈 Hide everything")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            ui.label(RichText::new(bi(
                "Blendet Kylie, Schnee und die Welt eine Weile aus – ihr Leben läuft währenddessen weiter.",
                "Hides Kylie, snow and the world for a while – her life keeps going meanwhile.",
            )).color(COL_MUTED()));
            let until = game::hidden_until(cfg);
            if until > 0.0 {
                let t = chrono::DateTime::from_timestamp(until as i64, 0).map(|d| d.with_timezone(&chrono::Local).format("%H:%M").to_string()).unwrap_or_default();
                ui.label(RichText::new(format!("{} {t}", bi("Ausgeblendet bis", "Hidden until"))).color(COL_ACCENT_TEXT()));
            }
            ui.horizontal_wrapped(|ui| {
                for m in [15u64, 30, 60, 120, 240] {
                    let label = if m < 60 { format!("{m} {}", bi("Min.", "min")) } else { format!("{} {}", m / 60, bi("Std.", "h")) };
                    if ui.button(label).clicked() {
                        let _ = tx.send(DialogAction::HideFor(m));
                        self.say(bi("🙈 Bis gleich!", "🙈 See you soon!"), true);
                    }
                }
                if accent_button(ui, bi("👀 Wieder zeigen", "👀 Show again")).clicked() {
                    let _ = tx.send(DialogAction::HideFor(0));
                }
            });
        });
    }
}

fn greeted(msg: String, reaction: Option<String>) -> String {
    reaction.map_or(msg.clone(), |r| format!("{msg}   {r}"))
}

/// The single executor for confirmed actions. `ok` comes from `confirm_modal` only.
fn execute(p: &Pending, cfg: &Config, store: &MemoryStore, ok: Consent) -> Result<String, MoneyError> {
    let pet = |id: i64| game::pet(store, id).ok_or(MoneyError::Invalid);
    match p {
        Pending::Buy { account, item, n } => shop::buy(store, cfg, account, "shared", item, *n, ok).map(|t| {
            // The purse's pet greets it; what the bank pays for is Kylie's to inspect.
            let who = account.strip_prefix("cash:").and_then(|s| s.parse().ok()).unwrap_or(1);
            greeted(format!("✔ {} {t}🍪", bi("Gekauft für", "Bought for")), shop::greet_new(store, cfg, who, item))
        }),
        Pending::Sell { account, owner, item } => shop::sell(store, cfg, account, owner, item, ok).map(|b| format!("✔ {} {b}🍪", bi("Verkauft für", "Sold for"))),
        Pending::Give { from, to, item } => money::give_item(store, from, to, item, ok).map(|_| {
            greeted(bi("🎁 Verschenkt!", "🎁 Given!").to_string(), to.parse().ok().and_then(|id| shop::greet_new(store, cfg, id, item)))
        }),
        Pending::Transfer { from, to, amount } => {
            money::transfer(store, Some(from), Some(to), *amount, "Umbuchung", ok).map(|_| format!("✔ {amount}🍪 {}", bi("überwiesen", "transferred")))
        }
        Pending::Loan { pet: id, amount } => career::take_loan(store, &pet(*id)?, *amount, ok).map(|_| format!("✔ {} {amount}🍪", bi("Kredit erhalten:", "Loan received:"))),
        Pending::Repay { pet: id, amount } => career::repay(store, &pet(*id)?, *amount, ok).map(|n| format!("✔ {n}🍪 {}", bi("getilgt", "repaid"))),
        Pending::Asset { pet: id, id: asset } => career::buy_asset(store, cfg, &pet(*id)?, asset, ok).map(|_| bi("🔑 Gehört jetzt euch!", "🔑 It’s yours now!").to_string()),
        Pending::StockBuy { pet: id, symbol, amount } => {
            market::buy(cfg, store, &pet(*id)?, symbol, *amount, ok).map(|q| format!("✔ {q:.3} {symbol} {}", bi("gekauft", "bought")))
        }
        Pending::StockSell { pet: id, symbol } => market::sell_all(cfg, store, &pet(*id)?, symbol, ok).map(|g| format!("✔ {} {g}🍪", bi("Verkauft für", "Sold for"))),
    }
}

fn reduced(cfg: &Config) -> bool {
    cfg.get_bool("ui.reduced_motion", false)
}

/// Eases a value towards `target`; jumps straight there with reduced motion.
fn smooth(ctx: &egui::Context, cfg: &Config, id: impl std::hash::Hash, target: f32, secs: f32) -> f32 {
    let id = egui::Id::new(("life_anim", id));
    ctx.animate_value_with_time(id, target, if reduced(cfg) { 0.0 } else { secs })
}

fn rel_time(secs: f64) -> String {
    let s = secs.max(0.0) as i64;
    let en = is_en();
    match s {
        0..=59 => bi("gerade eben", "just now").into(),
        60..=3599 => if en { format!("{} min ago", s / 60) } else { format!("vor {} Min.", s / 60) },
        3600..=86399 => if en { format!("{} h ago", s / 3600) } else { format!("vor {} Std.", s / 3600) },
        86400..=172799 => bi("gestern", "yesterday").into(),
        _ => if en { format!("{} days ago", s / 86400) } else { format!("vor {} Tagen", s / 86400) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Settles the layout, then clicks the middle of a drawn (German, English) text.
    pub(super) fn click(ctx: &egui::Context, life: &mut LifeUi, cfg: &Config, store: &MemoryStore, (de, en): (&str, &str)) {
        let (tx, _rx) = mpsc::channel();
        let mut run = |events| {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1100.0, 3000.0));
            ctx.run(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| life.show(ui, cfg, store, &tx));
            })
        };
        let _ = (run(vec![]), run(vec![]));
        let pos = run(vec![]).shapes.iter().rev().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if [de, en].contains(&t.galley.text()) => Some(t.visual_bounding_rect().center()),
            _ => None,
        }).unwrap_or_else(|| panic!("{de} is not on screen"));
        let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let _ = run(vec![egui::Event::PointerMoved(pos), button(true), button(false)]);
    }

    /// At 360 px no new text runs out of its card, and the 360x320 modals stay on screen.
    #[test]
    fn new_life_features_fit_a_small_window() {
        let store = game::test_store("life_small");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        game::ensure_kylie(&cfg, &store);
        let luna = game::adopt(&store, "Luna mit langem Namen", "cat_luna", Stage::Adult, Speed::Normal, serde_json::json!({})).unwrap();
        let now = chrono::Local::now().timestamp() as f64;
        let ctx = egui::Context::default();
        crate::dialogs::install_base_style(&ctx);
        ctx.style_mut(|s| s.animation_time = 0.0);
        let mut life = LifeUi::new();
        // `must` has to be drawn, completely inside the window.
        let check = |life: &mut LifeUi, height: f32, must: (&str, &str)| {
            let (tx, _rx) = mpsc::channel();
            let view = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(360.0, height));
            let mut out = None;
            for _ in 0..3 {
                out = Some(ctx.run(egui::RawInput { screen_rect: Some(view), ..Default::default() }, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| life.show(ui, &cfg, &store, &tx));
                }));
            }
            let mut found = false;
            for s in out.unwrap().shapes {
                if let egui::Shape::Text(t) = &s.shape {
                    let (r, text) = (t.visual_bounding_rect(), t.galley.text());
                    // The older achievement table scrolls sideways.
                    if !text.trim().is_empty() && !crate::achievements::ACHIEVEMENTS.iter().any(|a| text.starts_with(a.text())) {
                        assert!(r.left() >= 0.0 && r.right() <= 360.0, "{must:?}: {text:?} {r:?}");
                    }
                    found |= text.contains(bi(must.0, must.1)) && view.contains_rect(r);
                }
            }
            assert!(found, "{must:?} is not on screen");
        };
        life.tab = 0;
        check(&mut life, 4000.0, ("Liebt", "Loves"));
        life.tab = 5;
        life.goals.ask_visit(luna);
        check(&mut life, 320.0, ("✔ Einladen", "✔ Invite"));
        life.goals.ask_visit(0);
        game::goals::invite(&store, luna, now);
        check(&mut life, 4000.0, (game::goals::ACTIVITIES[1].1, game::goals::ACTIVITIES[1].2));
        assert!(game::goals::share_activity(&store, &cfg, "tea", now));
        check(&mut life, 4000.0, ("pusten in ihre Tassen", "blow on their cups"));
        // Travel tab: packing, away, a guest, postcards. Own animals and a quarrel on the pets tab.
        game::goals::invite(&store, 0, now); // the local guest leaves
        life.tab = 10;
        check(&mut life, 4000.0, ("🧳 Koffer packen", "🧳 Pack the suitcase"));
        let code = game::visit::start_trip(&store, &cfg, "food:kibble", 1, now).unwrap();
        life.dirty = true;
        check(&mut life, 4000.0, ("🏠 Jetzt heimholen", "🏠 Bring her home now"));
        let friend = game::test_store("life_friend");
        let fcfg = Config::load(friend.path.with_file_name("config.json"));
        game::ensure_kylie(&fcfg, &friend);
        game::visit::open(&friend, &fcfg, &code, now).unwrap();
        for f in &game::visit::FUN {
            game::visit::have_fun(&friend, &fcfg, f.0, now);
        }
        let back = game::visit::send_home(&friend, &fcfg, "toy:ball", 0, now).or_else(|_| game::visit::send_home(&friend, &fcfg, "", 0, now)).unwrap();
        game::visit::open(&store, &cfg, &back, now).unwrap();
        let theirs = game::visit::start_trip(&friend, &fcfg, "", 2, now).unwrap();
        game::visit::open(&store, &cfg, &theirs, now).unwrap();
        check(&mut life, 6000.0, ("🖼 Postkarten (1)", "🖼 Postcards (1)"));
        check(&mut life, 6000.0, (game::visit::FUN[2].1, game::visit::FUN[2].2));
        life.tab = 0;
        store.set_stat("quarrel", &serde_json::to_string(&game::bonds::Quarrel { a: 1, b: luna, reason: 1, since: now }).unwrap());
        life.adopt_species = "custom".into();
        life.dirty = true;
        check(&mut life, 6000.0, ("💬 Beiden zuhören", "💬 Listen to both"));
        life.shelter = true;
        check(&mut life, 6000.0, ("🎲 Überrasch mich", "🎲 Surprise me"));
        life.tab = 6;
        game::log_event(&store, None, "recap", "🐾 Während du weg warst\n🛒 Einkäufe: 12 (123🍪) · 🏡 Besuche: 1 · 💰 Guthaben: 12345🍪\n🍽 Luna: 3x");
        life.dirty = true;
        check(&mut life, 4000.0, ("Details", "Details"));
        life.tab = 1;
        let said = greeted("✔ Gekauft für 12🍪".into(), shop::greet_new(&store, &cfg, luna, "home:lamp"));
        life.say(said, true);
        check(&mut life, 4000.0, shop::new_item_line(Stage::Adult));
        life.tab = 7;
        check(&mut life, 4000.0, ("📷 Zimmer fotografieren", "📷 Take a room picture"));
        life.album_probe(&cfg, &store, false);
        check(&mut life, 4000.0, ("💾 Ins Album", "💾 Save to album"));
        life.album_probe(&cfg, &store, true);
        check(&mut life, 4000.0, ("🗑 Löschen", "🗑 Delete"));
        check(&mut life, 320.0, ("Behalten", "Keep"));
    }

    /// The report's details stay folded until asked for; a visit offers its activity exactly once.
    #[test]
    fn report_details_unfold_and_a_visit_offers_one_activity() {
        let store = game::test_store("life_clicks");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        game::ensure_kylie(&cfg, &store);
        let luna = game::adopt(&store, "Luna", "cat_luna", Stage::Adult, Speed::Normal, serde_json::json!({})).unwrap();
        game::log_event(&store, None, "recap", "Kopf\nSumme\nEinzelheit");
        let ctx = egui::Context::default();
        let mut life = LifeUi::new();
        life.tab = 6;
        let detail = ("Einzelheit", "Einzelheit");
        let hidden = |life: &mut LifeUi| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| click(&ctx, life, &cfg, &store, detail))).is_err();
        assert!(hidden(&mut life));
        click(&ctx, &mut life, &cfg, &store, ("Details", "Details"));
        ctx.style_mut(|s| s.animation_time = 0.0);
        assert!(!hidden(&mut life));
        life.tab = 5;
        let now = chrono::Local::now().timestamp() as f64;
        game::goals::invite(&store, luna, now);
        let (_, until) = game::goals::visitor(&store, now).unwrap();
        let act = game::goals::ACTIVITIES[1];
        click(&ctx, &mut life, &cfg, &store, (act.1, act.2));
        assert_eq!(game::goals::shared_activity(&store, until).map(|a| a.0), Some("globe"));
        let (de, en) = (act.3.replace("{a}", "Kylie").replace("{b}", "Luna"), act.4.replace("{a}", "Kylie").replace("{b}", "Luna"));
        click(&ctx, &mut life, &cfg, &store, (&de, &en)); // the result took the buttons' place
    }

    #[test]
    fn profile_change_discards_pending_trade_and_old_pet_selection() {
        let store = game::test_store("switch_ui");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        game::ensure_kylie(&cfg, &store);
        let luna = game::adopt(&store, "Luna", "cat_luna", Stage::Adult, Speed::Normal, serde_json::json!({})).unwrap();
        let (tx, rx) = mpsc::channel();
        let mut life = LifeUi::new();
        let ctx = egui::Context::default();
        let frame = |life: &mut LifeUi| {
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| life.show(ui, &cfg, &store, &tx));
            });
        };
        life.tab = 5;
        life.sel = luna;
        life.pending = Some(Pending::Transfer { from: "bank".into(), to: "cash:1".into(), amount: 10 });
        life.ask(&ctx, Pending::StockBuy { pet: luna, symbol: "MIAU", amount: 10 });
        life.goals.requested_mode = Some("sandbox".into());
        frame(&mut life);
        let DialogAction::SwitchMode(mode) = rx.try_recv().unwrap() else { panic!("expected mode request"); };
        frame(&mut life);
        assert_eq!(store.game_profile(), "main");
        assert_eq!(ctx.data(|d| d.count::<Option<Pending>>()), 1);
        assert!(game::goals::set_mode(&cfg, &store, &mode));
        frame(&mut life);
        assert!(life.pending.is_none() && life.switching.is_none());
        assert_eq!(ctx.data(|d| d.count::<Option<Pending>>()), 0);
        assert_eq!((life.sel, life.snap.pets.len(), life.snap.bank), (1, 1, 50));
        assert!(game::goals::set_mode(&cfg, &store, "story"));
        frame(&mut life);
        assert_eq!((life.snap.pets.len(), life.snap.bank), (2, 50));
    }

    /// A brand-new profile right after onboarding (no pets yet): the first frames of the Life
    /// dialog and its Post tab must not hang (regression: dialog thread froze on first open).
    #[test]
    fn fresh_profile_first_open_does_not_hang() {
        let (done_tx, done_rx) = mpsc::channel();
        std::thread::spawn(move || {
            let store = crate::game::test_store("life_fresh");
            let cfg = Config::load(store.path.with_file_name("config.json"));
            assert!(crate::game::goals::set_mode(&cfg, &store, "story"));
            let (tx, _rx) = mpsc::channel();
            let mut life = LifeUi::new();
            let ctx = egui::Context::default();
            for tab in [0, 0, TABS.len() - 1, TABS.len() - 1] {
                life.tab = tab.min(TABS.len() - 1);
                let _ = ctx.run(Default::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| life.show(ui, &cfg, &store, &tx));
                });
            }
            life.go_post();
            for _ in 0..3 {
                let _ = ctx.run(Default::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| life.show(ui, &cfg, &store, &tx));
                });
            }
            let _ = done_tx.send(());
        });
        assert!(done_rx.recv_timeout(Duration::from_secs(20)).is_ok(), "Life dialog hung on a fresh profile");
    }

    /// Renders every tab (and the confirmation modal) headless: catches panics a clean build can't.
    #[test]
    fn all_tabs_render() {
        let store = crate::game::test_store("life_ui");
        let cfg = Config::load(store.path.with_file_name("config.json"));
        crate::game::ensure_kylie(&cfg, &store);
        crate::game::adopt(&store, "Luna", "cat_luna", Stage::Kitten, Speed::Normal, serde_json::json!({})).unwrap();
        let (tx, _rx) = mpsc::channel();
        let mut life = LifeUi::new();
        let ctx = egui::Context::default();
        let pendings = [
            None,
            Some(Pending::Buy { account: "bank".into(), item: "food:fish", n: 2 }),
            Some(Pending::Sell { account: "cash:1".into(), owner: "shared".into(), item: "food:kibble" }),
            Some(Pending::Loan { pet: 1, amount: 50 }),
            Some(Pending::StockSell { pet: 1, symbol: "PFOT" }),
            Some(Pending::Asset { pet: 1, id: "biz:stand" }),
            Some(Pending::StockBuy { pet: 1, symbol: "MEOW", amount: 5 }),
            None,
        ];
        for tab in 0..TABS.len() {
            life.tab = tab;
            life.pending = pendings.get(tab).cloned().flatten();
            for _ in 0..2 {
                let _ = ctx.run(Default::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| life.show(ui, &cfg, &store, &tx));
                });
            }
        }
        // Desktop mode hides work/market: a selected hidden tab moves on.
        assert!(crate::game::goals::set_mode(&cfg, &store, "desktop"));
        life.tab = 3;
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| life.show(ui, &cfg, &store, &tx));
        });
        assert_eq!(life.tab, 5);
        // Nothing was confirmed, so nothing was spent.
        assert_eq!(money::balance(&store, "bank"), 50);
        assert_eq!(money::balance(&store, "cash:1"), 25);
    }
}
