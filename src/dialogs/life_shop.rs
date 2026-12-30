//! Shop and bank tabs of the "Leben" page.

use super::*;

const GREETINGS: [(&str, &str); 7] = [
    ("Miau und willkommen! Heute duftet’s nach frischem Fisch. 🐟", "Meow and welcome! It smells of fresh fish today. 🐟"),
    ("Schön, dass du da bist! Ich hab extra für euch aufgeräumt. ✨", "So glad you’re here! I tidied up just for you. ✨"),
    ("Na, Hunger? Die Plätzchen sind heute besonders knusprig. 🍪", "Hungry? The cookies are extra crunchy today. 🍪"),
    ("Pssst – schau mal bei den Angeboten, da lohnt sich was! 🏷", "Psst – check today’s offers, they’re worth it! 🏷"),
    ("Guten Tag! Ein Ball für die Kleinen vielleicht? ⚽", "Good day! Maybe a ball for the little ones? ⚽"),
    ("Herein, herein! Draußen ist’s kalt, hier drin kuschelig. ☕", "Come in, come in! Cold outside, cosy in here. ☕"),
    ("Hallöchen! Ich hab dir das beste Kissen reserviert. 🛏", "Hello there! I saved you the comfiest cushion. 🛏"),
];

fn kind_label(k: shop::Kind) -> &'static str {
    match k {
        shop::Kind::Food => bi("🍽 Futter", "🍽 Food"),
        shop::Kind::Toy => bi("🧶 Spielzeug", "🧶 Toys"),
        shop::Kind::Furniture => bi("🛋 Einrichtung", "🛋 Furniture"),
        shop::Kind::Wear => bi("🎀 Kleidung", "🎀 Clothes"),
        shop::Kind::Ware => bi("🧺 Zutaten", "🧺 Ingredients"),
    }
}

impl LifeUi {
    /// Accounts that can pay: the shared bank and every active pet's purse.
    fn accounts(&self) -> Vec<String> {
        std::iter::once("bank".to_string()).chain(self.snap.pets.iter().filter(|p| p.active).map(|p| p.cash_account())).collect()
    }

    pub(super) fn balance_of(&self, acc: &str) -> i64 {
        match acc.strip_prefix("cash:").and_then(|s| s.parse::<i64>().ok()) {
            Some(id) => self.snap.cash.get(&id).copied().unwrap_or(0),
            None => self.snap.bank,
        }
    }

    pub(super) fn account_combo(&mut self, ui: &mut egui::Ui, salt: &str, label: &str) {
        let accs = self.accounts();
        if !accs.contains(&self.buyer) {
            self.buyer = "bank".into();
        }
        ui.horizontal(|ui| {
            ui.label(label);
            let text = format!("{} ({}🍪)", self.acc_label(&self.buyer), self.balance_of(&self.buyer));
            let labels: Vec<String> = accs.iter().map(|a| format!("{} ({}🍪)", self.acc_label(a), self.balance_of(a))).collect();
            egui::ComboBox::from_id_salt(salt).selected_text(text).truncate().show_ui(ui, |ui| {
                for (a, t) in accs.iter().zip(labels) {
                    ui.selectable_value(&mut self.buyer, a.clone(), t);
                }
            });
        });
    }

    pub(super) fn tab_shop(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore) {
        game::fire_first(store, cfg, "shop_first_open");
        let day = chrono::Datelike::num_days_from_ce(&chrono::Local::now().date_naive()) as usize;
        let (de, en) = GREETINGS[day % GREETINGS.len()];
        section_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("🐈").size(34.0));
                ui.vertical(|ui| {
                    ui.label(RichText::new(bi("Frau Schnurr vom MiauMart", "Mrs Purr from MiauMart")).strong().color(COL_ACCENT_TEXT()));
                    ui.label(RichText::new(format!("„{}“", bi(de, en))).italics().color(COL_TEXT()));
                });
            });
            ui.add_space(4.0);
            self.account_combo(ui, "shop_buyer", bi("Bezahlen mit:", "Pay with:"));
            ui.label(
                RichText::new(bi("Alles Gekaufte kommt in die gemeinsame Vorratskammer.", "Everything bought goes to the shared pantry."))
                    .color(COL_MUTED())
                    .size(12.5),
            );
            ui.label(
                RichText::new(bi(
                    "💵 Futter und Spielzeug nur bar aus einer Geldbörse · 🏦 Einrichtung auch von der Bank",
                    "💵 Food and toys in purse cash only · 🏦 furniture from the bank too",
                ))
                .color(COL_MUTED())
                .size(12.5),
            );
        });

        let offers = shop::todays_offers();
        let wish = shop::wishlist(cfg);
        let gate = (shop::buyer_stage(&self.snap.pets, Speed::from_cfg(cfg), &self.buyer), game::discoveries(store));
        egui::Frame::new().fill(COL_PANEL()).corner_radius(CornerRadius::same(12)).stroke(Stroke::new(1.5, COL_ACCENT())).inner_margin(Margin::same(14)).show(
            ui,
            |ui| {
                ui.label(RichText::new(bi("🏷 Tagesangebote · 20–40 % günstiger", "🏷 Daily offers · 20–40 % off")).strong().size(16.0).color(COL_ACCENT_TEXT()));
                for it in shop::CATALOG.iter().filter(|i| offers.contains(&i.id) && shop::in_season(i)) {
                    self.item_row(ui, cfg, it, true, &wish, gate);
                }
            },
        );
        ui.add_space(8.0);

        for kind in [shop::Kind::Food, shop::Kind::Toy, shop::Kind::Furniture, shop::Kind::Wear] {
            let mut items: Vec<_> = shop::CATALOG.iter().chain(crate::mods::items().map(|m| &m.0)).filter(|i| i.kind == kind && shop::in_season(i)).collect();
            // Favourites the payer's purse can afford come first (stable: the rest keeps its order).
            items.sort_by_key(|i| !self.fans(i).any(|p| self.balance_of(&p.cash_account()) >= shop::price(cfg, i)));
            if items.is_empty() {
                continue;
            }
            section_card(ui, |ui| {
                ui.label(RichText::new(kind_label(kind)).strong().size(16.0).color(COL_ACCENT_TEXT()));
                for it in items {
                    self.item_row(ui, cfg, it, offers.contains(&it.id), &wish, gate);
                }
            });
        }
        self.inventory(ui, cfg, store);
    }

    /// Pets with this favourite food: the one whose purse pays, or everyone active for the bank.
    fn fans<'a>(&'a self, it: &'a shop::Item) -> impl Iterator<Item = &'a Pet> {
        self.snap
            .pets
            .iter()
            .filter(move |p| p.active && (self.buyer == "bank" || self.buyer == p.cash_account()) && shop::favorite_food(p).is_some_and(|f| f.id == it.id))
    }

    /// One catalog line. `gate` = (buyer's stage, discoveries) for the unlock rule.
    fn item_row(&mut self, ui: &mut egui::Ui, cfg: &Config, it: &'static shop::Item, offer: bool, wish: &[String], gate: (Stage, usize)) {
        ui.push_id(("item", it.id, offer), |ui| {
            ui.horizontal_wrapped(|ui| {
                let starred = wish.iter().any(|w| w == it.id);
                let star = RichText::new(if starred { "★" } else { "☆" }).color(if starred { COL_ACCENT() } else { COL_MUTED() });
                if ui.add(egui::Button::new(star).frame(false)).on_hover_text(bi("Wunschliste", "Wishlist")).clicked() {
                    shop::toggle_wish(cfg, it.id);
                }
                ui.add_sized([210.0, 20.0], egui::Label::new(RichText::new(format!("{} {}", it.icon, it.name())).color(COL_TEXT())));
                let price = shop::price(cfg, it);
                ui.label(RichText::new(format!("{price}🍪")).strong().color(if offer { COL_OK() } else { COL_TEXT() }));
                if offer {
                    ui.label(RichText::new(format!("−{} %", shop::discount(it))).color(COL_OK()).size(12.0));
                }
                let fans: Vec<&str> = self.fans(it).map(|p| p.name.as_str()).collect();
                if !fans.is_empty() {
                    ui.label(RichText::new(format!("❤ {}", fans.join(", "))).color(COL_ACCENT_TEXT()).size(12.5))
                        .on_hover_text(bi("Lieblingsessen", "Favourite food"));
                }
                if !shop::unlocked(it, gate.0, gate.1) {
                    let (stage, finds) = shop::needs(it);
                    let why = if gate.0 < stage {
                        format!("🔒 {} {}", bi("ab", "from"), stage.label())
                    } else if is_en() {
                        format!("🔒 after {finds} discover{}", if finds == 1 { "y" } else { "ies" })
                    } else {
                        format!("🔒 nach {finds} {}", if finds == 1 { "Entdeckung" } else { "Entdeckungen" })
                    };
                    ui.label(RichText::new(why).color(COL_MUTED()).size(12.5));
                    return;
                }
                let cash_only = shop::cash_only(it);
                ui.label(RichText::new(if cash_only { "💵" } else { "🏦 💵" })).on_hover_text(if cash_only {
                    bi("Nur Bargeld aus einer Geldbörse", "Purse cash only")
                } else {
                    bi("Bank oder Geldbörse", "Bank or purse")
                });
                let q = self.qty.entry(it.id).or_insert(1);
                ui.add(egui::DragValue::new(q).range(1..=20).suffix("×"));
                let total = price * *q;
                let n = *q;
                if self.buyer == "bank" && cash_only {
                    // The bank can't pay this: offer cash from a purse whose pet may buy it.
                    self.withdraw_button(ui, total, Some((it, gate.1, Speed::from_cfg(cfg))));
                    return;
                }
                if ui.button(bi("Kaufen", "Buy")).clicked() {
                    self.pending = Some(Pending::Buy { account: self.buyer.clone(), item: it.id, n });
                }
                if self.buyer != "bank" && self.balance_of(&self.buyer) < total {
                    self.withdraw_button(ui, total, None);
                }
            });
        });
    }

    /// "🏧 Abheben": bank → purse for what's missing, confirmed in the usual modal. The purse then
    /// becomes the payer so the next click buys.
    /// `bank_item`: paying from the bank for (item, discoveries, speed): the purse goes to the
    /// selected pet if its age unlocks the item, else to the first active pet whose age does.
    fn withdraw_button(&mut self, ui: &mut egui::Ui, total: i64, bank_item: Option<(&shop::Item, usize, Speed)>) {
        let pet = if self.buyer == "bank" {
            let ok = |p: &Pet| p.active && bank_item.is_none_or(|(it, finds, speed)| shop::unlocked(it, p.stage(speed).0, finds));
            match self.selected().filter(|p| ok(p)).or_else(|| self.snap.pets.iter().find(|p| ok(p)).cloned()) {
                Some(p) => p.id,
                None => {
                    ui.label(RichText::new(bi("🔒 Kein Tier darf das schon kaufen", "🔒 No pet may buy this yet")).color(COL_MUTED()).size(12.5));
                    return;
                }
            }
        } else {
            self.buyer.strip_prefix("cash:").and_then(|s| s.parse().ok()).unwrap_or(1)
        };
        let purse = format!("cash:{pet}");
        let need = total - self.balance_of(&purse);
        if need <= 0 {
            if ui.button(format!("{} {}", bi("Zahlen mit", "Pay with"), self.acc_label(&purse))).clicked() {
                self.buyer = purse;
            }
        } else if self.snap.bank >= need {
            let text = if is_en() {
                format!("🏧 Withdraw {need}🍪 → {}", self.acc_label(&purse))
            } else {
                format!("🏧 {need}🍪 abheben → {}", self.acc_label(&purse))
            };
            if ui.button(text).clicked() {
                self.pending = Some(Pending::Transfer { from: "bank".into(), to: purse.clone(), amount: need });
                self.buyer = purse;
            }
        } else {
            ui.label(RichText::new(bi("Nur Bargeld – zu wenig Geld", "Cash only – not enough money")).color(COL_WARN()).size(12.5));
        }
    }

    fn inventory(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore) {
        let owners: Vec<String> = std::iter::once("shared".to_string()).chain(self.snap.pets.iter().map(|p| p.id.to_string())).collect();
        section_card(ui, |ui| {
            ui.label(RichText::new(bi("🧺 Vorrat & Besitz", "🧺 Stock & belongings")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            self.account_combo(ui, "sell_account", bi("Erlös geht an:", "Proceeds go to:"));
            ui.horizontal(|ui| {
                ui.label(bi("Schenken an:", "Give to:"));
                let labels: Vec<String> = owners.iter().map(|o| self.owner_label(o)).collect();
                egui::ComboBox::from_id_salt("gift_to").selected_text(self.owner_label(&self.gift_to)).show_ui(ui, |ui| {
                    for (o, t) in owners.iter().zip(labels) {
                        ui.selectable_value(&mut self.gift_to, o.clone(), t);
                    }
                });
            });
            let mut any = false;
            for owner in &owners {
                // Only catalog goods here; houses and shops live under "Arbeit".
                let goods: Vec<_> = money::items(store, owner).into_iter().filter_map(|(id, n)| shop::item(&id).map(|it| (it, n))).collect();
                if goods.is_empty() {
                    continue;
                }
                any = true;
                ui.add_space(4.0);
                ui.label(RichText::new(self.owner_label(owner)).strong().color(COL_TEXT()));
                for (it, n) in goods {
                    ui.push_id((owner.as_str(), it.id), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.add_sized([210.0, 20.0], egui::Label::new(format!("{} {} ×{n}", it.icon, it.name())));
                            if ui.button(format!("{} ({}🍪)", bi("Verkaufen", "Sell"), (shop::price(cfg, it) / 2).max(1))).clicked() {
                                self.pending = Some(Pending::Sell { account: self.buyer.clone(), owner: owner.clone(), item: it.id });
                            }
                            let can_give = self.gift_to != *owner;
                            if ui.add_enabled(can_give, egui::Button::new(bi("🎁 Schenken", "🎁 Give"))).clicked() {
                                self.pending = Some(Pending::Give { from: owner.clone(), to: self.gift_to.clone(), item: it.id });
                            }
                        });
                    });
                }
            }
            if !any {
                ui.label(
                    RichText::new(bi("Noch leer – Frau Schnurr freut sich auf dich.", "Still empty – Mrs Purr is looking forward to you.")).color(COL_MUTED()),
                );
            }
        });
    }

    pub(super) fn tab_bank(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore) {
        let ctx = ui.ctx().clone();
        self.econ_modal(&ctx, cfg, store);
        section_card(ui, |ui| {
            ui.label(RichText::new(bi("💰 Kontostände", "💰 Balances")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            let bank = smooth(&ctx, cfg, "bank_bal", self.snap.bank as f32, 0.8);
            ui.label(RichText::new(format!("{}   {:.0}🍪", self.acc_label("bank"), bank)).size(18.0).strong().color(COL_TEXT()));
            for p in &self.snap.pets {
                let v = smooth(&ctx, cfg, ("cash_bal", p.id), self.snap.cash.get(&p.id).copied().unwrap_or(0) as f32, 0.8);
                ui.label(RichText::new(format!("👛 {}   {:.0}🍪", p.name, v)).color(COL_TEXT()));
            }
        });

        self.pet_chips(ui);
        let Some(p) = self.selected() else { return };
        let cash = self.snap.cash.get(&p.id).copied().unwrap_or(0);
        self.savings(ui, cfg, store, &p);
        ui.collapsing(bi("Futter während deiner Abwesenheit", "Meals while you’re away"), |ui| {
            let profile = store.game_profile();
            let limit_key = format!("game.food_limit.{profile}.{}", p.id);
            let floor_key = format!("game.food_floor.{profile}");
            let policy_key = format!("game.food_policy.{profile}.{}", p.id);
            let mut limit = cfg.get_i64(&limit_key, game::sim::BANK_RESERVE);
            let mut floor = cfg.get_i64(&floor_key, 0);
            let mut policy = cfg.get_str(&policy_key, "favorite");
            let before = (limit, floor, policy.clone());
            ui.label(format!("{} · {}", p.name, bi("Vorräte zuerst, danach", "Use supplies first, then")));
            ui.horizontal_wrapped(|ui| {
                for (id, name) in
                    [("favorite", bi("Lieblingsessen", "Favourite")), ("save", bi("Günstig", "Budget")), ("stock", bi("Nichts kaufen", "No purchases"))]
                {
                    ui.selectable_value(&mut policy, id.into(), name);
                }
            });
            ui.add(egui::Slider::new(&mut limit, 0..=1000).logarithmic(true).text(bi("Banklimit für dieses Tier", "Bank limit for this pet")));
            ui.add(egui::Slider::new(&mut floor, 0..=100000).logarithmic(true).text(bi("Auf dem Konto lassen", "Keep in shared bank")));
            if before != (limit, floor, policy.clone()) {
                cfg.set_i64(&limit_key, limit);
                cfg.set_i64(&floor_key, floor);
                cfg.set_str(&policy_key, &policy);
                cfg.save();
            }
            let total: i64 = self
                .snap
                .pets
                .iter()
                .filter(|a| a.active && cfg.get_str(&format!("game.food_policy.{profile}.{}", a.id), "favorite") != "stock")
                .map(|a| cfg.get_i64(&format!("game.food_limit.{profile}.{}", a.id), game::sim::BANK_RESERVE).clamp(0, 1000))
                .sum();
            let available = (self.snap.bank - floor).max(0).min(total);
            ui.label(if is_en() {
                format!("Up to {available} 🍪 from the bank for all pets per absence. Cash is used first. Emergency meals are free.")
            } else {
                format!("Pro Abwesenheit für alle Tiere bis zu {available} 🍪 vom Konto. Zuerst wird Bargeld verwendet. Notrationen sind kostenlos.")
            });
        });
        section_card(ui, |ui| {
            ui.label(RichText::new(bi("🔁 Umbuchen", "🔁 Transfer")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            ui.horizontal_wrapped(|ui| {
                ui.radio_value(&mut self.xfer_to_bank, true, format!("{} → {}", p.name, bi("Bank", "bank")));
                ui.radio_value(&mut self.xfer_to_bank, false, format!("{} → {}", bi("Bank", "Bank"), p.name));
            });
            let (from, to) = if self.xfer_to_bank { (p.cash_account(), "bank".to_string()) } else { ("bank".to_string(), p.cash_account()) };
            let max = if self.xfer_to_bank { cash } else { self.snap.bank };
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut self.xfer_amt).range(1..=max.max(1)).suffix("🍪"));
                if ui.add_enabled(max > 0, egui::Button::new(bi("Überweisen", "Transfer"))).clicked() {
                    self.pending = Some(Pending::Transfer { from, to, amount: self.xfer_amt.min(max) });
                }
            });
        });

        section_card(ui, |ui| {
            ui.label(RichText::new(bi("💳 Kredit", "💳 Loan")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            let debt = career::debt(store, p.id);
            let line = if is_en() {
                format!("{} owes {debt}🍪. Interest: {} % per day, at most 500🍪 in total.", p.name, career::LOAN_RATE_DAY * 100.0)
            } else {
                format!("{} schuldet {debt}🍪. Zinsen: {} % pro Tag, höchstens 500🍪 insgesamt.", p.name, career::LOAN_RATE_DAY * 100.0)
            };
            ui.label(RichText::new(line).color(if debt > 0 { COL_WARN() } else { COL_TEXT() }));
            ui.label(
                RichText::new(bi("Auszahlung und Tilgung laufen über die gemeinsame Bank.", "Paid out to and repaid from the shared bank."))
                    .color(COL_MUTED())
                    .size(12.5),
            );
            let room = 500 - debt;
            ui.horizontal(|ui| {
                ui.add_enabled(room >= 10, egui::DragValue::new(&mut self.loan_amt).range(10..=room.max(10)).suffix("🍪"));
                if ui.add_enabled(room >= 10, egui::Button::new(bi("Kredit aufnehmen", "Take loan"))).clicked() {
                    self.ask(ui.ctx(), Pending::Loan { pet: p.id, amount: self.loan_amt.min(room) });
                }
            });
            if debt > 0 {
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut self.repay_amt).range(1..=debt).suffix("🍪"));
                    if ui.add_enabled(self.snap.bank > 0, egui::Button::new(bi("Tilgen", "Repay"))).clicked() {
                        self.ask(ui.ctx(), Pending::Repay { pet: p.id, amount: self.repay_amt.min(debt).min(self.snap.bank) });
                    }
                });
            }
        });

        section_card(ui, |ui| {
            ui.label(RichText::new(bi("🐷 Sparziel", "🐷 Savings goal")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            let label = self.goal_label.get_or_insert_with(|| cfg.get_str("game.savings_goal_label", ""));
            let mut goal = cfg.get_i64("game.savings_goal", 0);
            ui.horizontal(|ui| {
                let r = ui
                    .add(egui::TextEdit::singleline(label).hint_text(bi("Wofür sparst du? z. B. Kratzbaum", "Saving for? e.g. cat tree")).desired_width(220.0));
                if r.lost_focus() {
                    cfg.set_str("game.savings_goal_label", label.trim());
                    cfg.save();
                }
                let r = ui.add(egui::DragValue::new(&mut goal).range(0..=100_000).suffix("🍪"));
                if r.changed() {
                    cfg.set_i64("game.savings_goal", goal);
                }
                if r.drag_stopped() || r.lost_focus() || r.changed() && !r.dragged() {
                    cfg.save();
                }
            });
            if goal > 0 {
                let f = (self.snap.bank as f32 / goal as f32).min(1.0);
                let v = smooth(&ctx, cfg, "goal", f, 0.8);
                let done = if f >= 1.0 { bi(" – geschafft! 🎉", " – done! 🎉") } else { "" };
                ui.add(egui::ProgressBar::new(v).fill(COL_OK()).text(format!("{} / {goal}🍪{done}", self.snap.bank)));
            } else {
                ui.label(RichText::new(bi("Setz dir ein Ziel – die Bank zählt mit.", "Set a goal – the bank counts along.")).color(COL_MUTED()));
            }
        });

        section_card(ui, |ui| {
            ui.label(RichText::new(bi("📒 Kontoauszug", "📒 Statement")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            if self.snap.ledger.is_empty() {
                ui.label(RichText::new(bi("Noch keine Buchungen.", "No bookings yet.")).color(COL_MUTED()));
            }
            let now = chrono::Local::now().timestamp() as f64;
            egui::Grid::new("ledger").num_columns(5).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                for (ts, acc, delta, bal, memo) in &self.snap.ledger {
                    ui.label(RichText::new(rel_time(now - ts)).color(COL_MUTED()).size(12.5));
                    ui.label(self.acc_label(acc));
                    ui.label(memo);
                    let (sign, col) = if *delta >= 0 { ("+", COL_OK()) } else { ("−", COL_ERR()) };
                    ui.label(RichText::new(format!("{sign}{}🍪", delta.abs())).color(col).strong());
                    ui.label(RichText::new(format!("{bal}🍪")).color(COL_MUTED()));
                    ui.end_row();
                }
            });
        });
    }
}
