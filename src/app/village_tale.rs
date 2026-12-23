//! The second season of the story, played where it happens: in the village on the desktop.
//! Same engine and same save as the post window (`crate::story`); this only turns the step the
//! story stands on into rows for the card and clicks back into steps.

use super::village::{Act, Place};
use crate::dialogs::{bi, is_en};
use crate::story::puzzles::{check, Answer};
use crate::story::{book, speaker_name, Puzzle, Scene, Step, StepKind, Story};
use crate::windows::desk_card::{Btn, Row};

pub const THREAD: &str = "licht";
/// Ilvy is no regular: she comes by boat.
pub const ILVY: usize = 6;
pub const ILVY_LOOK: &str = "custom~dog~2B3440.8FA6B8.EAF2F6.2F8F9E~spots~6B8496~";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Do {
    On,
    Opt(usize),
    Hard(bool),
    Easy(usize),
    /// A card, a signal, a tile or an answer of the tricky form.
    Put(usize),
    Undo,
    Clear,
    Check,
    Hint,
    Together,
}

pub fn place(id: &str) -> Place {
    match id {
        "L01" => Place::Beach,
        "L03" | "L09" => Place::Tower,
        "L04" => Place::Station,
        "L05" => Place::Garden,
        "L06" => Place::Market,
        "L07" => Place::Kitchen,
        _ => Place::Cafe,
    }
}

/// Who is there, as numbers in `REGULARS`. `all`: the player sent everyone to Mrs Mist.
pub fn cast(id: &str, all: bool) -> &'static [usize] {
    match id {
        "L01" => &[2],
        "L02" => &[0],
        "L04" => &[4],
        "L05" => &[3],
        "L06" => &[1],
        "L07" => &[5, 2, 3, 4, 1],
        "L08" if all => &[0, 5, 2, 3, 1, 4],
        "L08" => &[0],
        "L09" => &[0, 4, 5, 2, 3, 1],
        "L10" => &[0, ILVY, 5, 2, 3, 1, 4],
        _ => &[],
    }
}

#[derive(Default)]
struct Quiz {
    hard: bool,
    picks: Vec<usize>,
    hints: usize,
    together: usize,
    solved: bool,
}

pub struct Tale {
    pub scene: &'static Scene,
    /// The step it stands on; None = the scene is over.
    pub idx: Option<usize>,
    before: Vec<&'static Step>,
    reply: Vec<&'static Step>,
    quiz: Quiz,
    msg: Option<&'static str>,
    pub all: bool,
}

/// The scene that can be played next, and how many are done.
pub fn ahead(st: &Story) -> (Option<&'static Scene>, usize) {
    let done = book().thread(THREAD).take_while(|s| st.done(&s.id)).count();
    (book().thread(THREAD).nth(done).filter(|s| st.available(s)), done)
}

fn texts(v: &serde_json::Value) -> Vec<String> {
    let k = if is_en() { "en" } else { "de" };
    v.as_array().into_iter().flatten().filter_map(|x| x[k].as_str().map(String::from)).collect()
}

/// "A1", "B1" … for tile `i` of a grid.
fn tile(p: &Puzzle, i: usize) -> String {
    let cols = p.hard.data["cols"].as_u64().unwrap_or(3) as usize;
    format!("{}{}", (b'A' + (i % cols) as u8) as char, i / cols + 1)
}

impl Tale {
    pub fn open(st: &Story, scene: &'static Scene) -> Self {
        let mut t = Self { scene, idx: None, before: vec![], reply: vec![], quiz: Quiz::default(), msg: None, all: false };
        t.stand(st, st.begin(scene));
        t
    }

    fn stand(&mut self, st: &Story, idx: Option<usize>) {
        (self.idx, self.msg, self.quiz) = (idx, None, Quiz::default());
        self.all = st.get("l07_weg").as_deref() == Some("alle");
        let end = idx.unwrap_or(self.scene.steps.len());
        // The last two lines stay in sight, but never from before a choice or a puzzle.
        self.before = (0..end)
            .rev()
            .filter(|i| st.visible_step(self.scene, *i))
            .map(|i| &self.scene.steps[i])
            .take_while(|s| matches!(s.kind, StepKind::Say { .. } | StepKind::Dir { .. }))
            .take(2)
            .collect();
        self.before.reverse();
        if let Some(p) = self.puzzle() {
            self.quiz.solved = st.solved(&p.id);
            self.quiz.hints = st.num(&format!("hint:{}", p.id)).max(0) as usize;
            if !self.quiz.solved {
                st.set("last_puzzle", &p.id);
            }
        }
    }

    fn step(&self) -> Option<&'static Step> {
        self.idx.and_then(|i| self.scene.steps.get(i))
    }

    fn puzzle(&self) -> Option<&'static Puzzle> {
        match &self.step()?.kind {
            StepKind::Puzzle { id } => book().puzzle(id),
            _ => None,
        }
    }

    /// Whoever is talking right now, by the German name or the story's own id.
    pub fn speaks(&self) -> Option<&'static str> {
        let now = self.reply.last().copied().or_else(|| self.step())?;
        match &now.kind {
            StepKind::Say { name: Some(n), .. } => Some(&n.de),
            StepKind::Say { who, .. } => Some(who),
            _ => None,
        }
    }

    /// Can the space bar go on?
    pub fn waits(&self) -> bool {
        !self.reply.is_empty() || self.step().is_some_and(|s| match s.kind {
            StepKind::Choice { .. } => false,
            StepKind::Puzzle { .. } => self.quiz.solved,
            _ => true,
        })
    }

    /// One click. Gives the sound that goes with it.
    pub fn act(&mut self, st: &Story, a: Do) -> Option<&'static str> {
        let Some(i) = self.idx else {
            self.reply.clear();
            return None;
        };
        self.msg = None;
        match a {
            Do::On if !self.reply.is_empty() => self.reply.clear(),
            Do::On if self.waits() => {
                let gift = matches!(self.scene.steps[i].kind, StepKind::Reward { .. });
                self.stand(st, st.confirm(self.scene, i));
                return gift.then_some("chime");
            }
            Do::Opt(n) => {
                let StepKind::Choice { key, opts, .. } = &self.scene.steps[i].kind else { return None };
                let o = opts.get(n)?;
                match st.confirm_choice(self.scene, i, key, &o.v) {
                    Some(next) => {
                        self.stand(st, next);
                        self.reply = o.reply.iter().filter(|r| r.when.as_deref().is_none_or(|c| st.cond(c))).collect();
                        return Some("pop");
                    }
                    None => self.msg = Some(bi("Das wurde nicht gespeichert. Bitte noch einmal wählen.", "That wasn’t saved. Please choose again.")),
                }
            }
            _ => return self.solve(st, a),
        }
        None
    }

    fn solve(&mut self, st: &Story, a: Do) -> Option<&'static str> {
        let p = self.puzzle().filter(|_| !self.quiz.solved)?;
        let kind = p.hard.kind.as_str();
        let q = &mut self.quiz;
        let mut how = None;
        let mut wrong = false;
        let mut test = |a: Answer| if check(p, &a, is_en()) { how = Some("hard") } else { wrong = true };
        match a {
            Do::Hard(h) => q.hard = h,
            Do::Put(i) if kind == "pick" => test(Answer::Pick(i)),
            Do::Put(_) if kind == "grid" && q.picks.len() as u64 >= p.hard.data["steps"].as_u64().unwrap_or(0) => {}
            Do::Put(i) => q.picks.push(i),
            Do::Undo => drop(q.picks.pop()),
            Do::Clear => q.picks.clear(),
            Do::Check if kind == "grid" => test(Answer::Path(q.picks.iter().map(|i| tile(p, *i)).collect())),
            Do::Check => test(Answer::Order(q.picks.clone())),
            Do::Easy(i) => match &p.easy {
                Some(e) if e.answer == i => how = Some("easy"),
                _ => wrong = true,
            },
            Do::Hint => {
                q.hints = (q.hints + 1).min(p.hints.len());
                st.set(&format!("hint:{}", p.id), &q.hints.to_string());
            }
            Do::Together if q.together < p.solution.de.lines().count() => q.together += 1,
            Do::Together => how = Some("together"),
            _ => {}
        }
        if wrong {
            self.msg = Some(bi("Noch nicht. Probier es ruhig noch einmal, es eilt nicht.", "Not quite. Feel free to try again, there’s no hurry."));
        }
        if st.mark_solved(&p.id, how?) {
            self.quiz.solved = true;
            return Some("chime");
        }
        self.msg = Some(bi("Das wurde nicht gespeichert. Bitte noch einmal.", "That wasn’t saved. Please try again."));
        None
    }

    // ---------- the card ----------

    pub fn rows(&self, next: Option<&Scene>) -> Vec<Row<Act>> {
        let en = is_en();
        let go = |text: &str, d| Btn::new(text, Act::Tale(d));
        let on = || Row::Buttons(vec![go(bi("Weiter", "Continue"), Do::On).accent()]);
        let mut v = vec![];
        if !self.reply.is_empty() {
            self.reply.iter().for_each(|s| line(&mut v, s, false));
            v.push(on());
            return v;
        }
        let Some(step) = self.step() else {
            v.push(Row::Title(bi("✉ Ende der Szene", "✉ End of the scene").into()));
            if let Some(n) = next {
                v.push(Row::Text(format!("{} {}", bi("Als Nächstes:", "Up next:"), n.title.get(en))));
                v.push(Row::Buttons(vec![Btn::new(bi("Gleich weiter", "Straight on"), Act::Listen).accent(), Btn::new(bi("Hier bleiben", "Stay here"), Act::Shut)]));
            } else {
                v.push(Row::Text(bi("Das war die Geschichte vom Licht. Es bleibt jetzt an.", "That was the story of the light. It stays on now.").into()));
                v.push(Row::Small(bi("Nachlesen kannst du alles im Album der Post.", "You can read it all again in the post’s album.").into()));
                v.push(Row::Buttons(vec![Btn::new(bi("Schön war’s", "That was lovely"), Act::Shut).accent()]));
            }
            return v;
        };
        self.before.iter().for_each(|s| line(&mut v, s, true));
        match &step.kind {
            StepKind::Choice { prompt, opts, .. } => {
                if let Some(p) = prompt {
                    v.push(Row::Text(p.get(en).into()));
                }
                // One below the other: they are sentences.
                v.extend(opts.iter().enumerate().map(|(i, o)| Row::Buttons(vec![go(o.label.get(en), Do::Opt(i))])));
            }
            StepKind::Puzzle { .. } => self.quiz_rows(&mut v),
            _ => {
                line(&mut v, step, false);
                v.push(on());
            }
        }
        if let Some(m) = self.msg {
            v.push(Row::Small(format!("💭 {m}")));
        }
        v
    }

    fn quiz_rows(&self, v: &mut Vec<Row<Act>>) {
        let en = is_en();
        let q = &self.quiz;
        let go = |text: String, d| Btn::new(text, Act::Tale(d));
        let Some(p) = self.puzzle() else { return };
        if q.solved {
            v.push(Row::Title(bi("✔ Gelöst!", "✔ Solved!").into()));
            v.push(Row::Buttons(vec![go(bi("Weiter", "Continue").into(), Do::On).accent()]));
            return;
        }
        v.push(Row::Line(bi("🧩 Rätsel", "🧩 Puzzle").into(), vec![go(bi("Leicht", "Easy").into(), Do::Hard(false)).on(!q.hard), go(bi("Knifflig", "Tricky").into(), Do::Hard(true)).on(q.hard)]));
        match &p.easy {
            Some(e) if !q.hard => {
                v.push(Row::Text(e.q.get(en).into()));
                v.extend(e.opts.iter().enumerate().map(|(i, o)| Row::Buttons(vec![go(o.get(en).into(), Do::Easy(i))])));
            }
            _ => {
                let d = &p.hard.data;
                v.push(Row::Text(p.hard.q.get(en).into()));
                let full = |n: usize| q.picks.len() >= n;
                let laid = match p.hard.kind.as_str() {
                    "pick" => {
                        v.extend(texts(&d["opts"]).into_iter().enumerate().map(|(i, o)| Row::Buttons(vec![go(o, Do::Put(i))])));
                        None
                    }
                    "grid" => {
                        let n = |k: &str| d[k].as_u64().unwrap_or(3) as usize;
                        let shut: Vec<String> = d["blocked"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
                        let cell = |i: usize| {
                            let name = tile(p, i);
                            let tag = if d["start"] == name.as_str() { bi(" Start", " start") } else if d["goal"] == name.as_str() { bi(" Ziel", " goal") } else if shut.contains(&name) { " ✖" } else { "" };
                            go(format!("{name}{tag}"), Do::Put(i)).on(q.picks.contains(&i)).enabled(!shut.contains(&name) && (q.picks.contains(&i) || !full(n("steps"))))
                        };
                        v.push(Row::Grid(n("cols"), 34.0, (0..n("cols") * n("rows")).map(cell).collect()));
                        Some(q.picks.iter().map(|i| tile(p, *i)).collect::<Vec<_>>())
                    }
                    kind => {
                        let seq = kind == "seq";
                        let items = texts(&d[if seq { "symbols" } else { "items" }]);
                        let len = if seq { d["len"].as_u64().unwrap_or(1) as usize } else { items.len() };
                        v.push(Row::Buttons(items.iter().enumerate().map(|(i, t)| go(t.clone(), Do::Put(i)).enabled(!full(len) && (seq || !q.picks.contains(&i)))).collect()));
                        Some(q.picks.iter().filter_map(|i| items.get(*i).cloned()).collect())
                    }
                };
                if let Some(laid) = laid {
                    let some = !laid.is_empty();
                    v.push(Row::Text(if some { laid.join(" → ") } else { "…".into() }));
                    v.push(Row::Buttons(vec![
                        go(bi("Prüfen", "Check").into(), Do::Check).accent().enabled(some),
                        go(bi("↶ Zurück", "↶ Undo").into(), Do::Undo).enabled(some),
                        go(bi("Neu anfangen", "Start over").into(), Do::Clear).enabled(some),
                    ]));
                }
            }
        }
        // Help in three stages, always free, like in the post.
        v.extend(p.hints.iter().take(q.hints).map(|h| Row::Small(format!("💡 {}", h.get(en)))));
        let steps: Vec<&str> = p.solution.get(en).lines().collect();
        v.extend(steps.iter().take(q.together).map(|l| Row::Small(format!("➜ {l}"))));
        v.push(Row::Buttons(vec![if q.hints < p.hints.len() {
            go(format!("💡 {} {}", bi("Hinweis", "Hint"), q.hints + 1), Do::Hint)
        } else if q.together == 0 {
            go(bi("🤝 Gemeinsam lösen", "🤝 Solve together").into(), Do::Together)
        } else if q.together < steps.len() {
            go(bi("Nächster Schritt", "Next step").into(), Do::Together)
        } else {
            go(bi("✔ Gemeinsam gelöst", "✔ Solved together").into(), Do::Together).accent()
        }]));
    }
}

/// `old`: a line from just before, smaller.
fn line(v: &mut Vec<Row<Act>>, s: &Step, old: bool) {
    let en = is_en();
    let (head, text) = match &s.kind {
        StepKind::Say { who, name, text } => (Some(speaker_name(who, name.as_ref(), "Kylie", en)), text),
        StepKind::Dir { text } => (None, text),
        StepKind::Note { text } => (Some("✉".into()), text),
        StepKind::Reward { label, .. } => (Some(bi("🎁 Ein Andenken", "🎁 A keepsake").into()), label),
        _ => return,
    };
    let text = text.get(en);
    if old {
        v.push(Row::Small(head.map_or(text.into(), |h| format!("{h}: {text}"))));
        return;
    }
    v.extend(head.map(Row::Title));
    v.extend(text.lines().map(|l| Row::Text(l.into())));
}
