//! A local project is data until the user separately approves a launch.
use crate::config::Config;
use crate::dialogs::{accent_button, bi, is_en, COL_MUTED, COL_WARN};
use crate::gfx::layered_window::open_path_or_url;
use crate::tool_runtime::{self as runtime, RunningTool};
use eframe::egui;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

mod library;

fn projects_dir() -> PathBuf {
    crate::paths::data_dir().join("python-tools")
}

struct Project {
    dir: PathBuf,
    source: String,
    react: bool,
    runtime: Result<String, String>,
}

// Show the changed span, keeping work linear even for large pasted scripts.
fn changes(before: &str, after: &str) -> String {
    let lines = |s: &str| s.split_inclusive('\n').count();
    let prefix = before.split_inclusive('\n').zip(after.split_inclusive('\n'))
        .take_while(|(a, b)| a == b).count();
    let suffix = before.split_inclusive('\n').rev().zip(after.split_inclusive('\n').rev())
        .take(lines(before).min(lines(after)) - prefix).take_while(|(a, b)| a == b).count();
    let mut result = String::new();
    for (sign, text) in [('-', before), ('+', after)] {
        let count = lines(text) - prefix - suffix;
        for (index, line) in text.split_inclusive('\n').enumerate().skip(prefix).take(count.min(16)) {
            let line = line.strip_suffix('\n').unwrap_or(line);
            let short: String = line.chars().take(180).collect();
            let tail = if short.len() < line.len() { "…" } else { "" };
            result.push_str(&format!("{sign} {}  {short}{tail}\n", index + 1));
        }
        if count > 16 { result.push_str(&format!("{sign} … ({} {})\n", count-16, bi("weitere Zeilen", "more lines"))); }
    }
    result
}

fn prompt(task: &str, react: bool, english: bool) -> String {
    let interface = if react {
        "A fixed React page sends a JSON object and displays the returned JSON. Define handle(data: dict) -> dict. Document example input keys in a comment. No server, React code or main loop."
    } else {
        "Run immediately as a standalone script. Print useful output. No input(), arguments or terminal prompts. For graphical tools use tkinter."
    };
    let lang = if english { "English" } else { "German" };
    format!("Write one small complete Python 3 main.py file for Windows using only the standard library. \
        Return exactly one ```python code block, no other text. Keep it under 80 lines. \
        No shell commands, package installation, network access, secrets or destructive operations. \
        {interface} Use {lang} for messages.\nUser request:\n{task}")
}

fn python_source(reply: &str, react: bool) -> Result<String, String> {
    let invalid = || bi("Kein vollständiger Python-Code. Bitte die Aufgabe kürzer beschreiben und erneut versuchen.",
                      "No complete Python code. Try again with a shorter request.").to_owned();
    let normalized = reply.trim().replace("\r\n", "\n");
    let body = if normalized.contains("```") {
        let mut parts = normalized.split("```");
        let _intro = parts.next();
        let (lang, code) = parts.next().and_then(|b| b.split_once('\n')).ok_or_else(invalid)?;
        if !matches!(lang.trim().to_ascii_lowercase().as_str(), "python" | "python3" | "py" | "")
            || parts.next().is_none() || parts.next().is_some() {
            return Err(invalid());
        }
        code
    } else {
        // Some local models return the script without Markdown fences.
        &normalized
    };
    let body = body.trim_end();
    if body.len() > 64 * 1024 || body.contains('\0')
        || !body.lines().any(|line| {
            let l = line.trim();
            if react { l.starts_with("def handle(") }
            else { !l.starts_with('#') && (l.starts_with("import ") || l.starts_with("from ") || l.contains('(') || l.contains('=')) }
        }) {
        return Err(invalid());
    }
    Ok(format!("{body}\n"))
}

fn save(root: &Path, source: &str, react: bool) -> Result<PathBuf, String> {
    // Neither the request nor the reply may supply directory or file names.
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let meta = fs::symlink_metadata(root).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    let redirected = std::os::windows::fs::MetadataExt::file_attributes(&meta) & 0x400 != 0;
    #[cfg(not(windows))]
    let redirected = meta.is_symlink();
    if redirected || !meta.is_dir() {
        return Err(bi("Der Projektordner darf nicht umgeleitet sein.", "The project folder must not be redirected.").into());
    }
    for n in 1..=9999 {
        let dir = root.join(format!("tool-{n:04}"));
        match fs::create_dir(&dir) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
        if react {
            runtime::write_react_template(&dir)?;
        }
        fs::File::create_new(dir.join("main.py"))
            .and_then(|mut f| f.write_all(source.as_bytes())).map_err(|e| e.to_string())?;
        return Ok(dir);
    }
    Err(bi("Kein freier Projektordner.", "No free project directory.").into())
}

fn generate(cfg: &Config, task: &str, react: bool, english: bool) -> Result<Project, String> {
    let task = task.trim();
    if task.is_empty() || task.chars().count() > 1200 {
        return Err(bi("Beschreibe dein Tool in 1 bis 1200 Zeichen.", "Describe your tool in 1 to 1200 characters.").into());
    }
    let reply = crate::llm::ask_prompt(cfg, &prompt(task, react, english), 180.0, 1200)?;
    let source = python_source(&reply, react)?;
    let dir = save(&projects_dir(), &source, react)?;
    Ok(Project { dir, source, react, runtime: runtime::probe(react) })
}

enum ResultData {
    Listed(Vec<(String, bool)>),
    Created(Project),
    Compared(Project),
    Installed(String),
    Started(RunningTool),
}

#[derive(Clone, Copy, PartialEq)]
enum Approval { Install, Start }

#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct Assistant {
    task: String,
    react: bool,
    project: Option<Project>,
    previous: Option<Project>,
    projects: Option<Vec<(String, bool)>>,
    job: Option<(&'static str, Receiver<Result<ResultData, String>>)>,
    approval: Option<Approval>,
    running: Option<RunningTool>,
    log: Option<Result<String, String>>,
}

impl Assistant {
    fn spawn(&mut self, ctx: &egui::Context, label: &'static str, action: impl FnOnce() -> Result<ResultData, String> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.job = Some((label, rx));
        self.approval = None;
        self.log = None;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(action());
            ctx.request_repaint();
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        if let Some((_, rx)) = &self.job {
            match rx.try_recv() {
                Ok(Ok(ResultData::Listed(entries))) => self.projects = Some(entries),
                Ok(Ok(ResultData::Created(p))) => {
                    self.previous = self.project.replace(p);
                }
                Ok(Ok(ResultData::Compared(p))) => self.previous = Some(p),
                Ok(Ok(ResultData::Installed(info))) => {
                    if let Some(p) = &mut self.project { p.runtime = Ok(info); }
                }
                Ok(Ok(ResultData::Started(running))) => self.running = Some(running),
                Ok(Err(err)) => self.log = Some(Err(err)),
                Err(mpsc::TryRecvError::Disconnected) => self.log = Some(Err(bi("Aufgabe abgebrochen.", "Task interrupted.").into())),
                Err(mpsc::TryRecvError::Empty) => return,
            }
            self.job = None;
        }
        if let Some(tool) = &mut self.running {
            if let Some(result) = tool.poll() {
                self.running = None;
                self.log = Some(Ok(result));
            } else {
                ctx.request_repaint_after(Duration::from_millis(250));
            }
        }
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, cfg: &Config) -> bool {
        self.poll(ui.ctx());
        let back = ui.horizontal_wrapped(|ui| {
            let back = ui.button("← Chat").clicked();
            ui.heading(bi("Python-Werkstatt", "Python workshop"));
            if self.running.is_some() && accent_button(ui, bi("Stopp", "Stop")).clicked() {
                self.running = None;
                self.log = Some(Ok(bi("Beendet.", "Stopped.").into()));
            }
            back
        }).inner;
        if back {
            self.approval = None;
            return false;
        }
        egui::ScrollArea::vertical().id_salt("python_helper").min_scrolled_height(48.0).show(ui, |ui| {
            if let Some(tool) = &self.running {
                ui.strong(bi("Tool läuft", "Tool running"));
                if let Some(url) = &tool.url {
                    if accent_button(ui, bi("Im Browser öffnen", "Open in browser")).clicked() {
                        open_path_or_url(url);
                    }
                }
            } else if let Some((label, _)) = self.job {
                ui.horizontal(|ui| { ui.spinner(); ui.label(label); });
            } else if self.approval.is_none() {
                self.saved_projects(ui);
                if self.job.is_none() && self.projects.is_none() {
                    self.request(ui, cfg);
                }
            }
            if let Some(log) = &self.log {
                match log {
                    Ok(output) => { ui.monospace(output); }
                    Err(error) => { ui.colored_label(COL_WARN(), error); }
                }
            }
            if self.projects.is_some() { return; }
            let Some(p) = &self.project else { return };
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                let name = p.dir.file_name().unwrap_or_default().to_string_lossy();
                ui.strong(format!("{name} · {}", if p.react { "main.py + React" } else { "main.py" }));
                if ui.button(bi("Ordner öffnen", "Open folder")).clicked() && p.dir.is_dir() {
                    open_path_or_url(&p.dir.to_string_lossy());
                }
                if ui.button(bi("Kopieren", "Copy code")).clicked() {
                    ui.ctx().copy_text(p.source.clone());
                }
            });
            ui.label(egui::RichText::new(p.dir.display().to_string()).small().color(COL_MUTED()));
            egui::ScrollArea::both().id_salt(&p.dir).max_height(240.0).show(ui, |ui| {
                ui.add(egui::Label::new(egui::RichText::new(&p.source).monospace()).extend().selectable(true));
            });
            if self.job.is_none() && self.running.is_none() {
                if let Some(old) = &self.previous {
                    let name = old.dir.file_name().unwrap_or_default().to_string_lossy();
                    egui::CollapsingHeader::new(format!("{} · {name}", bi("Vergleich mit", "Compare with")))
                        .id_salt((&old.dir, &p.dir)).show(ui, |ui| {
                            ui.small(bi("− Vergleichsstand   + Aktuelles main.py", "− Reference   + Current main.py"));
                            let changes = changes(&old.source, &p.source);
                            if changes.is_empty() {
                                ui.label(bi("Code unverändert.", "Code unchanged."));
                            } else {
                                egui::ScrollArea::both().id_salt("project_diff").max_height(155.0).show(ui, |ui| {
                                    ui.add(egui::Label::new(egui::RichText::new(changes).monospace()).extend());
                                });
                            }
                        });
                }
                self.confirm(ui);
            }
        });
        true
    }

    fn saved_projects(&mut self, ui: &mut egui::Ui) {
        let refresh = ui.horizontal_wrapped(|ui| {
            if self.projects.is_none() {
                return ui.button(bi("Gespeicherte Projekte", "Saved projects")).clicked();
            }
            if ui.button(bi("Zurück zum Helfer", "Back to helper")).clicked() {
                self.projects = None;
                return false;
            }
            ui.button(bi("Aktualisieren", "Refresh")).clicked()
        }).inner;
        if refresh {
            self.projects = None;
            self.spawn(ui.ctx(), bi("Lade Projekte …", "Loading projects …"), || {
                library::list(&projects_dir()).map(ResultData::Listed)
            });
            return;
        }
        let Some(entries) = &self.projects else { return };
        if entries.is_empty() {
            ui.label(bi("Keine gespeicherten Projekte.", "No saved projects."));
            return;
        }
        ui.label(bi("Projektarchiv · zuletzt erstellt zuerst", "Project archive · newest first"));
        if self.project.is_some() {
            ui.small(bi("Vergleichen behält das aktuelle Projekt geöffnet.", "Compare keeps the current project open."));
        }
        for (name, react) in entries {
            let mode = if *react { "Python + React" } else { "Python" };
            let (open, compare) = ui.horizontal_wrapped(|ui| {
                let open = ui.button(format!("{name} · {mode}")).clicked();
                let compare = self.project.is_some() && ui.small_button(bi("Vergleichen", "Compare")).clicked();
                (open, compare)
            }).inner;
            if open || compare {
                let name = name.clone();
                self.projects = None;
                self.spawn(ui.ctx(), bi("Öffne Projekt …", "Opening project …"), move || {
                    let mut p = library::open(&projects_dir(), &name)?;
                    if compare { return Ok(ResultData::Compared(p)); }
                    p.runtime = runtime::probe(p.react);
                    Ok(ResultData::Created(p))
                });
                return;
            }
        }
    }

    fn request(&mut self, ui: &mut egui::Ui, cfg: &Config) {
        ui.label(bi("Was soll dein Tool tun?", "What should your tool do?"));
        ui.add(egui::TextEdit::multiline(&mut self.task).desired_width(f32::INFINITY).desired_rows(3).char_limit(1200)
            .hint_text(bi("Zum Beispiel einen Pomodoro-Timer mit Start und Pause anzeigen.", "For example, show a Pomodoro timer with start and pause.")));
        ui.checkbox(&mut self.react, bi("React-Oberfläche im Browser", "React interface in the browser"));
        ui.small(if self.react {
            bi("Feste lokale Seite für JSON-Eingabe und Ergebnis. Die KI schreibt die Python-Funktion.", "A fixed local page accepts JSON and shows results. AI writes the Python function.")
        } else {
            bi("Python-Standardbibliothek, ohne Konsoleneingaben. Nur deine Beschreibung geht an die lokale KI.", "Python standard library, no terminal input. Only your description goes to the local AI.")
        });
        if !cfg.get_bool("ai.enabled", true) {
            ui.label(bi("Aktiviere die lokale KI unter Einstellungen → KI-Gehirn.", "Enable local AI in Settings → AI Brain."));
            return;
        }
        let ready = !self.task.trim().is_empty();
        if ui.add_enabled(ready, egui::Button::new(bi("Code erstellen", "Generate code"))).clicked() {
            let (cfg, task, react, en) = (cfg.clone(), self.task.clone(), self.react, is_en());
            self.spawn(ui.ctx(), bi("Erstelle Projekt …", "Generating project …"), move || {
                generate(&cfg, &task, react, en).map(ResultData::Created)
            });
        }
    }

    fn confirm(&mut self, ui: &mut egui::Ui) {
        let Some(p) = &self.project else { return };
        let react = p.react;
        let Some(approval) = self.approval else {
            let (kind, label) = match &p.runtime {
                Ok(info) => {
                    ui.small(info);
                    (Approval::Start, bi("Start prüfen", "Review launch"))
                }
                Err(error) => {
                    ui.label(error);
                    (Approval::Install, bi("Installation prüfen", "Review installation"))
                }
            };
            if accent_button(ui, label).clicked() { self.approval = Some(kind); }
            return;
        };
        let (warning, accept) = match approval {
            Approval::Install => (
                if react {
                    bi("Fehlende Laufzeiten (Python 3.13, Node.js LTS) über WinGet installieren und React sowie React DOM 18.3.1 über npm herunterladen? WinGet akzeptiert dabei die Quellen- und Paketbedingungen. Das Tool startet dabei nicht.",
                       "Install missing runtimes (Python 3.13, Node.js LTS) via WinGet and download React and React DOM 18.3.1 via npm? WinGet will accept source and package agreements. This will not launch the tool.")
                } else {
                    bi("Python 3.13 über WinGet herunterladen und installieren? WinGet akzeptiert dabei die Quellen- und Paketbedingungen. Das Tool startet dabei nicht.",
                       "Download and install Python 3.13 via WinGet? WinGet will accept source and package agreements. This will not launch the tool.")
                },
                bi("Jetzt installieren", "Install now")
            ),
            Approval::Start => (
                bi("Dieser KI-Code läuft mit deinen Benutzerrechten. Er kann Dateien ändern und das Netzwerk nutzen. Prüfe main.py vor jedem Start.",
                   "AI code runs with your user permissions. It can change files and access the network. Review main.py before every launch."),
                bi("Einmal ausführen", "Run once")
            ),
        };
        ui.colored_label(COL_WARN(), warning);
        let accepted = ui.horizontal_wrapped(|ui| {
            if ui.button(bi("Abbrechen", "Cancel")).clicked() { self.approval = None; }
            accent_button(ui, accept).clicked()
        }).inner;
        if !accepted || self.approval.is_none() { return; }
        match approval {
            Approval::Install => self.spawn(ui.ctx(), bi("Installiere …", "Installing …"), move || {
                runtime::install(react).map(ResultData::Installed)
            }),
            Approval::Start => {
                let (dir, source) = (p.dir.clone(), p.source.clone());
                self.spawn(ui.ctx(), bi("Starte …", "Starting …"), move || {
                    runtime::run(&dir, react, &source).map(ResultData::Started)
                });
            }
        }
    }
}
