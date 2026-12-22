use super::*;
use crate::app::story_hooks::{evening_card, free_yarn, snowstorm, visits};
use crate::dialogs::{bi, is_en, life::LifeUi, story_ui::{pet_facts, tests::Post, StoryUi}};
use crate::game::{self, career, goals, money::{self, Consent, MoneyError}, shop, sim, Speed, Stage};
use crate::season_world::{snow::SnowProfile, ActiveTheme};
use crate::windows::house;
use eframe::egui;

fn now() -> f64 {
    chrono::Local::now().timestamp() as f64
}

fn queued(p: &Post, id: &str) -> bool {
    Story::new(&p.store, "main").queued_days().iter().any(|d| d == id)
}

/// Open the real card, advance through its buttons and check that viewing
/// never places an order. The initial trigger (e.g. salary) is already booked.
fn watch(p: &mut Post, id: &str) {
    assert_eq!(Story::new(&p.store, "main").queued_days(), [id]);
    let before = money::ledger(&p.store, None, 100);
    p.click(bi("▶ Ansehen", "▶ Watch"));
    p.play_until("");
    let st = Story::new(&p.store, "main");
    assert!(st.done(id) && st.get(&format!("dayplayed:{id}")).is_some());
    assert!(!queued(p, id));
    assert_eq!(money::ledger(&p.store, None, 100), before);
}

/// Ctrl+Tab runs the actual Shop and Market open handlers.
fn life_tabs(p: &Post, count: usize) {
    let ctx = egui::Context::default();
    let mut life = LifeUi::new();
    let (tx, _) = std::sync::mpsc::channel();
    for _ in 0..count {
        for pressed in [true, false] {
            let modifiers = egui::Modifiers::CTRL;
            let event = egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed, repeat: false, modifiers };
            let _ = ctx.run(egui::RawInput { events: vec![event], modifiers, ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| life.show(ui, &p.cfg, &p.store, &tx));
            });
        }
    }
}

#[test]
fn d01_shop_cancel_does_not_buy() {
    let mut p = Post::new("d01", false);
    let before = money::ledger(&p.store, None, 100);
    life_tabs(&p, 1);
    assert!(queued(&p, "D01"));
    p.click(bi("▶ Ansehen", "▶ Watch"));
    p.play_until("d01_korb");
    p.click(bi("Abbrechen", "Cancel"));
    p.play_until("");
    assert!(Story::new(&p.store, "main").cond("done:D01 & d01_korb=abbrechen"));
    assert_eq!(money::ledger(&p.store, None, 100), before);
    life_tabs(&p, 1);
    assert!(!queued(&p, "D01"));
}

#[test]
fn d02_empty_purse_and_affordable_food() {
    let mut p = Post::new("d02", false);
    let facts = || pet_facts(&p.cfg, &p.store, &game::pets(&p.store));
    assert!(facts().iter().any(|(k, _)| k == "affordable_alt"));
    money::transfer(&p.store, Some("cash:1"), Some("bank"), 25, "test", Consent::confirmed()).unwrap();
    let before = money::ledger(&p.store, None, 100);
    assert_eq!(shop::buy(&p.store, &p.cfg, "cash:1", "shared", "food:fish", 1, Consent::confirmed()), Err(MoneyError::Insufficient));
    assert!(!facts().iter().any(|(k, _)| k == "affordable_alt"));
    assert_eq!(money::ledger(&p.store, None, 100), before);
    watch(&mut p, "D02");
    assert_eq!(money::qty(&p.store, "shared", "food:fish"), 0);
}

#[test]
fn d03_first_payslip_after_settlement() {
    let mut p = Post::new("d03", false);
    let mut kylie = game::pet(&p.store, 1).unwrap();
    assert!(career::start_shift(&p.cfg, &p.store, &mut kylie, "mail"));
    assert!(!queued(&p, "D03"));
    kylie.habits["shift"]["until"] = serde_json::json!(1.0);
    game::save_pet(&p.store, &kylie);
    assert!(career::settle(&p.cfg, &p.store, &mut kylie).is_some());
    assert!(money::balance(&p.store, "bank") > 50);
    watch(&mut p, "D03");
    assert!(Story::new(&p.store, "main").cond("d03_wahl=sparwunsch"));
    assert!(career::settle(&p.cfg, &p.store, &mut kylie).is_none());
}

#[test]
fn d04_boutique_only_after_confirmed_purchase() {
    let mut p = Post::new("d04", false);
    let kylie = game::pet(&p.store, 1).unwrap();
    let buy = |id| career::buy_asset(&p.store, &p.cfg, &kylie, id, Consent::confirmed());
    assert_eq!(buy("biz:boutique"), Err(MoneyError::Insufficient));
    money::earn(&p.store, "bank", 2000, "test");
    buy("biz:bakery").unwrap();
    assert!(!queued(&p, "D04"));
    buy("biz:boutique").unwrap();
    assert_eq!(money::qty(&p.store, "1", "biz:boutique"), 1);
    watch(&mut p, "D04");
}

#[test]
fn d05_depot_whiskers_never_trade() {
    let mut p = Post::new("d05", false);
    p.cfg.set_bool("game.market", false);
    life_tabs(&p, 4);
    assert!(!queued(&p, "D05"));
    Story::new(&p.store, "main").dismiss_day("D01");
    p.cfg.set_bool("game.market", true);
    life_tabs(&p, 4);
    watch(&mut p, "D05");
    assert_eq!(game::market::holding(&p.store, 1, "MEOW"), (0.0, 0));
    assert_eq!(money::balance(&p.store, "bank"), 50);
}

#[test]
fn d06_return_only_after_absence() {
    let mut p = Post::new("d06", false);
    let t = game::pet(&p.store, 1).unwrap().care_ts;
    for time in [t, t + sim::RETURN_AFTER_H * 3600.0] {
        assert!(!queued(&p, "D06"));
        sim::tick(&p.store, &p.cfg, time);
        goals::tick(&p.store, &p.cfg, time);
    }
    watch(&mut p, "D06");
    assert!(p.store.get_stat("absence_return").is_none());
}

#[test]
fn d07_f04_decline_keeps_location_and_post_open() {
    let mut p = Post::new("d07", false);
    game::adopt(&p.store, "Luna", "cat_luna", Stage::Adult, Speed::Normal, serde_json::json!({})).unwrap();
    house::go(&p.cfg, true);
    visits(&p.store, &p.cfg, now());
    assert!(queued(&p, "D07"));
    p.click(bi("▶ Ansehen", "▶ Watch"));
    p.play_until("d07_antwort");
    p.click(bi("Heute nicht", "Not today"));
    p.play_until("");
    visits(&p.store, &p.cfg, now());
    assert!(!queued(&p, "D07"));
    assert!(house::indoors(&p.cfg) && goals::visitor(&p.store, now()).is_none());
    let st = Story::new(&p.store, "main");
    assert!(st.cond("d07_antwort=heute_nicht & visit_no"));
    queue_b06(&st);
    assert_eq!(st.open_post(), ["B06"]);
}

#[test]
fn d08_yarn_under_furniture_has_photo_or_paper() {
    for photo in [false, true] {
        let mut p = Post::new("d08", false);
        if photo {
            assert!(Story::new(&p.store, "main").skip_intro());
        }
        let under = |x| free_yarn(&p.store, &p.cfg, x, 500, [(50, 90, 510)].into_iter());
        assert!(!under(141) && !queued(&p, "D08"));
        assert!(under(75));
        assert_eq!(pet_facts(&p.cfg, &p.store, &game::pets(&p.store)).iter().any(|(k, _)| k == "has_photo"), photo);
        watch(&mut p, "D08");
    }
}

#[test]
fn d09_visible_snowstorm_and_confirmed_homecoming() {
    let mut p = Post::new("d09", false);
    let mut snow = SnowProfile::preset("blizzard").unwrap();
    snow.density = 0.0;
    snow.store(&p.cfg);
    snowstorm(&p.store, &p.cfg, ActiveTheme::Winter, true);
    snow.density = 100.0;
    snow.store(&p.cfg);
    snowstorm(&p.store, &p.cfg, ActiveTheme::Winter, false);
    snowstorm(&p.store, &p.cfg, ActiveTheme::Summer, true);
    house::go(&p.cfg, true);
    snowstorm(&p.store, &p.cfg, ActiveTheme::Winter, true);
    assert!(!queued(&p, "D09"));
    house::go(&p.cfg, false);
    snowstorm(&p.store, &p.cfg, ActiveTheme::Winter, true);
    assert!(!house::indoors(&p.cfg));
    watch(&mut p, "D09");
    assert!(house::indoors(&p.cfg));
}

#[test]
fn d10_focus_completion_not_private_goal() {
    let mut p = Post::new("d10", false);
    p.cfg.set_str("game.savings_goal_label", "PrivateTestGoal");
    goals::start_focus(&p.store, 1, now(), goals::FOCUS_MIN);
    let (_, end) = goals::focus(&p.store).unwrap();
    goals::tick(&p.store, &p.cfg, end - 1.0);
    assert!(!queued(&p, "D10"));
    goals::tick(&p.store, &p.cfg, end);
    watch(&mut p, "D10");
    assert!(!snapshot(&p.store).iter().any(|(_, _, v)| v.contains("PrivateTestGoal")));
}

#[test]
fn d11_confirmed_baby_visit_only() {
    let mut p = Post::new("d11", false);
    let id = game::adopt(&p.store, "Pip", "penguin", Stage::Baby, Speed::Normal, serde_json::json!({})).unwrap();
    let t = now();
    visits(&p.store, &p.cfg, t);
    assert!(!queued(&p, "D11"));
    goals::invite(&p.store, id, t);
    visits(&p.store, &p.cfg, t);
    watch(&mut p, "D11");
    assert_eq!(goals::visitor(&p.store, t).unwrap().0, id);
}

#[test]
fn d12_evening_card_needs_opt_in_and_finale() {
    let mut p = Post::new("d12", false);
    p.cfg.set_bool("game.evening_card", true);
    evening_card(&p.store, &p.cfg, 20);
    let st = Story::new(&p.store, "main");
    st.set("scene:H12", "done");
    evening_card(&p.store, &p.cfg, 17);
    p.cfg.set_bool("game.evening_card", false);
    evening_card(&p.store, &p.cfg, 20);
    assert!(!queued(&p, "D12"));
    p.cfg.set_bool("game.evening_card", true);
    evening_card(&p.store, &p.cfg, 20);
    assert!(st.get("d12_karte").is_none());
    watch(&mut p, "D12");
    assert!(p.store.facts().is_empty() && p.store.recent_message_log(10).is_empty());
}

/// Submit the actual button of the easy quiz, including on the practice pass.
fn quiz(st: &Story, puzzle: &Puzzle) {
    let easy = puzzle.easy.as_ref().unwrap();
    let label = easy.opts[easy.answer].get(is_en());
    let mut ui = StoryUi::new();
    let ctx = egui::Context::default();
    let mut frame = |events| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1100.0, 900.0))),
            events, ..Default::default()
        };
        let mut solved = None;
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |panel| {
                solved = solved.or_else(|| ui.puzzle(panel, st, puzzle));
            });
        });
        (solved, out.shapes)
    };
    let pos = frame(vec![]).1.into_iter().find_map(|s| match s.shape {
        egui::Shape::Text(t) if t.galley.text() == label => Some(t.pos + t.galley.size() * 0.5),
        _ => None,
    }).unwrap_or_else(|| panic!("{}: missing quiz button {label}", puzzle.id));
    for pressed in [true, false] {
        let click = egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let (solved, _) = frame(vec![egui::Event::PointerMoved(pos), click]);
        assert_eq!(solved, (!pressed).then_some("easy"), "{}", puzzle.id);
    }
}

#[test]
fn f02_f04_all_episodes_both_ways_practice_and_solo_post_to_h13() {
    let s = store("both_ways");
    let cfg = Config::load(s.path.with_file_name("config.json"));
    cfg.set_bool("ai.enabled", false);
    game::ensure_kylie(&cfg, &s);
    for (mode, first, practice) in [("story", "easy", "hard"), ("sandbox", "hard", "easy")] {
        assert!(goals::set_mode(&cfg, &s, mode));
        let st = Story::new(&s, profile(&cfg));
        let place = house::indoors(&cfg);
        for i in 1..=12 {
            play_real(&st, &format!("H{i:02}"), &[("h09_vorlesen", "nein"), ("h09_besuch", "post"), ("h10_fest", "A")]);
            assert_eq!(house::indoors(&cfg), place);
            assert!(goals::visitor(&s, now()).is_none());
        }
        assert!(st.cond("done:H12 & h09_besuch=post & h09_vorlesen=nein"));
        for n in 1..=17 {
            let t = format!("T{n:02}");
            let p = b().puzzle(&t).unwrap();
            let answer = |way: &str| {
                if way == "easy" {
                    quiz(&st, p);
                } else {
                    assert!(check(p, &right(&st, p), false), "{t}");
                }
                assert!(st.mark_solved(&t, way));
            };
            for part in 1..=3 {
                let scene = b().scene(&format!("{t}.{part}")).unwrap();
                assert!(st.available(scene), "{}", scene.id);
                let mut next = st.begin(scene);
                while let Some(i) = next {
                    next = match &scene.steps[i].kind {
                        StepKind::Puzzle { id } => {
                            assert_eq!(id, &t);
                            answer(first);
                            st.confirm(scene, i)
                        }
                        StepKind::Choice { key, opts, .. } => st.confirm_choice(scene, i, key, &opts[0].v).unwrap(),
                        _ => st.confirm(scene, i),
                    };
                    assert!(next.is_none_or(|j| j > i));
                }
                assert!(st.done(&scene.id));
            }
            assert!(st.has_stamp(&t) && st.num(&format!("claim:reward:{t}")) == 1);
            let before = snapshot(&s);
            answer(practice);
            assert!(!st.reward(&t, "stamp"));
            assert_eq!(st.get(&format!("solved:{t}")).as_deref(), Some(first));
            assert_eq!(snapshot(&s), before, "{t} practice changed progress");
        }
        let expected: Vec<_> = (1..=17).map(|i| format!("B{i:02}")).collect();
        assert_eq!(st.open_post(), expected);
        assert!(st.open_post().is_empty());
        assert_eq!(st.keys_with_prefix("claim:letter:B").len(), 17);
        for (i, season) in ["Winter", "Spring", "Summer", "Autumn", "Halloween", "NewYear", "StarryNight"].iter().enumerate() {
            st.set(&format!("season:{season}"), "1");
            for scene in scene_ids(&format!("S{}", i + 1)) {
                play_real(&st, &scene, &[]);
            }
        }
        assert!(st.h13_ready());
        for scene in scene_ids("h13") {
            play_real(&st, &scene, &[]);
            assert!(st.done(&scene));
        }
        assert!(st.get("item:presse").is_some());
        assert_eq!(game::pets(&s).len(), 1);
    }
}
