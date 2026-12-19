//! Work (jobs, assets) and market tabs of the "Leben" page.

use super::*;

/// Same formula as `career::buy_asset`, for showing the price before confirming.
pub(super) fn asset_price(cfg: &Config, a: &career::Asset) -> i64 {
    ((a.price as f64) * game::Difficulty::from_cfg(cfg).cost() * shop::inflation(cfg)).round() as i64
}

fn trait_label(key: &str) -> &'static str {
    TRAITS.iter().find(|(k, _, _)| *k == key).map_or("", |(_, de, en)| bi(de, en))
}

fn not_adult_note(ui: &mut egui::Ui, p: &Pet, stage: Stage, what_de: &str, what_en: &str) {
    section_card(ui, |ui| {
        let line = if is_en() {
            format!("🧸 {} ({}) is still too young – {what_en} starts at “Adult”. Until then: play, nap, grow!", p.name, stage.label())
        } else {
            format!("🧸 {} ({}) ist noch zu jung – {what_de} geht ab „Erwachsen“. Bis dahin: spielen, schlafen, wachsen!", p.name, stage.label())
        };
        ui.label(RichText::new(line).color(COL_TEXT()));
    });
}

impl LifeUi {
    pub(super) fn tab_work(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore) {
        self.pet_chips(ui);
        let Some(p) = self.selected() else { return };
        let (stage, _) = p.stage(Speed::from_cfg(cfg));
        if !stage.is_adult() {
            not_adult_note(ui, &p, stage, "Arbeiten", "working");
            return;
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
        let shift = &p.habits["shift"];
        let unpaid = shift["paid"].as_bool() == Some(false) && shift["until"].as_f64().is_some_and(|u| u <= now);
        let state = career::shift_state(cfg, &p);
        section_card(ui, |ui| {
            ui.label(RichText::new(bi("⏱ Schicht", "⏱ Shift")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            match &state {
                career::Shift::Working { job, left_secs } => {
                    let j = career::job(job);
                    let total = j.map_or(1, |j| j.minutes as u64 * 60).max(1);
                    let line = if is_en() {
                        format!("{} {} works as {} – {}:{:02} left", j.map_or("", |j| j.icon), p.name, j.map_or("", |j| j.name()), left_secs / 60, left_secs % 60)
                    } else {
                        format!("{} {} arbeitet als {} – noch {}:{:02}", j.map_or("", |j| j.icon), p.name, j.map_or("", |j| j.name()), left_secs / 60, left_secs % 60)
                    };
                    ui.label(RichText::new(line).color(COL_TEXT()));
                    ui.add(egui::ProgressBar::new(1.0 - *left_secs as f32 / total as f32).fill(COL_ACCENT()));
                    ui.ctx().request_repaint_after(Duration::from_secs(1));
                }
                career::Shift::DoneToday => {
                    ui.label(RichText::new(bi("✅ Für heute ist Feierabend – morgen geht’s weiter.", "✅ Done for today – back to work tomorrow.")).color(COL_OK()));
                }
                _ => {
                    ui.label(RichText::new(bi("Such dir eine Schicht aus (eine pro Tag).", "Pick a shift (one per day).")).color(COL_TEXT()));
                }
            }
            if unpaid && accent_button(ui, bi("💰 Lohn abholen", "💰 Collect wage")).clicked() {
                // ponytail: the sim tick may settle at the same moment; fresh read keeps the window tiny.
                if let Some(mut fresh) = game::pet(store, p.id) {
                    match career::settle(cfg, store, &mut fresh) {
                        Some(line) => self.say(line, true),
                        None => self.dirty = true,
                    }
                }
            }
        });

        section_card(ui, |ui| {
            ui.label(RichText::new(bi("💼 Jobs", "💼 Jobs")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            let free = state == career::Shift::Free;
            egui::Grid::new("jobs").num_columns(5).striped(true).spacing([12.0, 6.0]).show(ui, |ui| {
                for j in career::JOBS {
                    ui.label(format!("{} {}", j.icon, j.name()));
                    ui.label(RichText::new(format!("{} {}", j.minutes, bi("Min.", "min"))).color(COL_MUTED()));
                    ui.label(RichText::new(format!("{}🍪", career::wage(cfg, &p, j))).strong());
                    ui.label(RichText::new(format!("{} {}", bi("Talent:", "Talent:"), trait_label(j.talent))).color(COL_MUTED()).size(12.5));
                    if ui.add_enabled(free, egui::Button::new(bi("Starten", "Start"))).clicked() {
                        if let Some(mut fresh) = game::pet(store, p.id) {
                            if career::start_shift(cfg, store, &mut fresh, j.id) {
                                self.say(format!("{} {} 💪", j.icon, j.name()), true);
                            }
                        }
                    }
                    ui.end_row();
                }
            });
        });

        section_card(ui, |ui| {
            ui.label(RichText::new(bi("🏡 Immobilien & Geschäfte", "🏡 Property & businesses")).strong().size(16.0).color(COL_ACCENT_TEXT()));
            ui.label(RichText::new(bi("Bringen jeden Tag etwas ein – Geschäfte schwanken.", "Earn something every day – businesses vary.")).color(COL_MUTED()).size(12.5));
            let owner = p.id.to_string();
            egui::Grid::new("assets").num_columns(4).striped(true).spacing([12.0, 6.0]).show(ui, |ui| {
                for a in career::ASSETS {
                    let owned = money::qty(store, &owner, a.id);
                    let mut name = format!("{} {}", a.icon, a.name());
                    if owned > 0 {
                        name += &format!("  ×{owned} ✔");
                    }
                    ui.label(RichText::new(name).color(if owned > 0 { COL_OK() } else { COL_TEXT() }));
                    let income = if a.income.0 == a.income.1 { format!("{}🍪", a.income.0) } else { format!("{}–{}🍪", a.income.0, a.income.1) };
                    ui.label(RichText::new(format!("{income} / {}", bi("Tag", "day"))).color(COL_MUTED()));
                    ui.label(RichText::new(format!("{}🍪", asset_price(cfg, a))).strong());
                    if ui.button(bi("Kaufen", "Buy")).clicked() {
                        self.pending = Some(Pending::Asset { pet: p.id, id: a.id });
                    }
                    ui.end_row();
                }
            });
        });
    }

    pub(super) fn tab_market(&mut self, ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore) {
        status_badge(ui, bi("🎲 Nur Spielgeld – kein echtes Geld", "🎲 Play money only – no real money"), COL_ACCENT(), COL_PANEL());
        ui.add_space(8.0);
        if !game::enabled(cfg, "market") {
            ui.label(RichText::new(bi("Die Börse ist in den Optionen ausgeschaltet.", "The market is switched off in the options.")).color(COL_MUTED()));
            return;
        }
        self.pet_chips(ui);
        let Some(p) = self.selected() else { return };
        let (stage, _) = p.stage(Speed::from_cfg(cfg));
        if !stage.is_adult() {
            not_adult_note(ui, &p, stage, "die Börse", "the market");
            return;
        }
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        if self.chart_day != today {
            self.charts.clear();
            self.chart_day = today;
        }
        let cash = self.snap.cash.get(&p.id).copied().unwrap_or(0);
        ui.horizontal(|ui| {
            ui.label(format!("👛 {}: {cash}🍪   ·   {}", p.name, bi("Kaufbetrag:", "Buy amount:")));
            ui.add(egui::DragValue::new(&mut self.stock_amt).range(1..=10_000).suffix("🍪"));
        });
        ui.add_space(4.0);

        let watch = market::watchlist(cfg);
        let mut tickers: Vec<&'static market::Ticker> = market::unlocked(store).iter().collect();
        tickers.sort_by_key(|t| !watch.iter().any(|w| w == t.symbol)); // stable: watched first
        for t in tickers {
            let hist = self.charts.entry(t.symbol).or_insert_with(|| market::history(t, 30)).clone();
            let (Some(&first), Some(&last)) = (hist.first(), hist.last()) else { continue };
            let change = if first > 0.0 { (last / first - 1.0) * 100.0 } else { 0.0 };
            let col = if change >= 0.0 { COL_OK() } else { COL_ERR() };
            let (q, cost) = market::holding(store, p.id, t.symbol);
            ui.push_id(t.symbol, |ui| {
                section_card(ui, |ui| {
                    ui.horizontal(|ui| {
                        let starred = watch.iter().any(|w| w == t.symbol);
                        let star = RichText::new(if starred { "★" } else { "☆" }).color(if starred { COL_ACCENT() } else { COL_MUTED() });
                        if ui.add(egui::Button::new(star).frame(false)).on_hover_text(bi("Beobachten", "Watch")).clicked() {
                            let mut w = watch.clone();
                            if starred {
                                w.retain(|s| s != t.symbol);
                            } else {
                                w.push(t.symbol.to_string());
                            }
                            cfg.set_str("game.watchlist", &w.join(","));
                            cfg.save();
                        }
                        ui.vertical(|ui| {
                            ui.label(RichText::new(format!("{}  {}", t.symbol, t.name)).strong().color(COL_TEXT()));
                            let kind = if t.coin { bi("Münze", "Coin") } else { bi("Aktie", "Stock") };
                            ui.label(RichText::new(format!("{kind} · {last:.2}🍪 · {change:+.1} % (30 {})", bi("Tage", "days"))).color(col).size(12.5));
                        });
                        sparkline(ui, &hist, col);
                    });
                    ui.horizontal_wrapped(|ui| {
                        if q > 0.0 {
                            let value = q * last;
                            let pl = value - cost as f64;
                            let pl_col = if pl >= 0.0 { COL_OK() } else { COL_ERR() };
                            ui.label(format!("{} {q:.3} · {} {value:.0}🍪", bi("Im Depot:", "Holding:"), bi("Wert", "worth")));
                            ui.label(RichText::new(format!("{pl:+.0}🍪")).color(pl_col).strong());
                        }
                        if ui.add_enabled(cash > 0, egui::Button::new(format!("{} {}🍪", bi("Kaufen für", "Buy for"), self.stock_amt))).clicked() {
                            self.pending = Some(Pending::StockBuy { pet: p.id, symbol: t.symbol, amount: self.stock_amt });
                        }
                        if q > 0.0 && ui.button(bi("Alles verkaufen", "Sell all")).clicked() {
                            self.pending = Some(Pending::StockSell { pet: p.id, symbol: t.symbol });
                        }
                    });
                });
            });
        }
    }
}

/// Tiny 30-day line chart.
fn sparkline(ui: &mut egui::Ui, hist: &[f64], col: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(140.0, 36.0), egui::Sense::hover());
    let lo = hist.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = hist.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (hi - lo).max(1e-9);
    let n = (hist.len().max(2) - 1) as f32;
    let pts: Vec<egui::Pos2> = hist
        .iter()
        .enumerate()
        .map(|(i, v)| egui::pos2(rect.left() + rect.width() * i as f32 / n, rect.bottom() - rect.height() * ((v - lo) / span) as f32))
        .collect();
    ui.painter().rect_filled(rect, 6.0, COL_BG());
    ui.painter().add(egui::Shape::line(pts, Stroke::new(1.8, col)));
}
