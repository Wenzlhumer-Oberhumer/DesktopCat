use super::*;
use super::super::{ui, ChatState};
use crate::local_llm::{global_qwen_manager, Model};
use egui::{Context, Event, Pos2};

#[test]
fn comparison_keeps_line_numbers_and_bounds_the_preview() {
    assert_eq!(changes("a\nb\n", "a\nc\nb\n"), "+ 2  c\n");
    assert_eq!(changes("a\nb\n", "a\n"), "- 2  b\n");
    assert_eq!(changes("a\nb\n", "a\nc\n"), "- 2  b\n+ 2  c\n");
    assert_eq!(changes("same", "same"), "");
    assert_eq!(changes("", &"🐾\n".repeat(900)).lines().count(), 17);
}

#[test]
#[ignore = "requires an existing GGUF, local llama-server and isolated DESKTOPCAT_DATA_DIR"]
fn live_local_tool_generation() {
    let path = std::env::var("DESKTOPCAT_QA_MODEL").expect("existing GGUF");
    let layers: u32 = std::env::var("DESKTOPCAT_QA_LAYERS").unwrap_or_else(|_| "20".into()).parse().unwrap();
    let port = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
    let root = PathBuf::from(std::env::var_os("DESKTOPCAT_DATA_DIR").expect("temporary test directory"));
    let cfg = Config::load(root.join("config.json"));
    cfg.set_bool("ai.enabled", true);
    cfg.set_str("ai.model", Model::ALL.into_iter().find(|m| m.matches(std::path::Path::new(&path))).expect("supported GGUF").id());
    cfg.set_str("ai.local_model_path", &path);
    cfg.set_value("ai.local_port", serde_json::json!(port));
    cfg.set_value("ai.local_gpu_layers", serde_json::json!(layers));
    struct Stop;
    impl Drop for Stop {
        fn drop(&mut self) { global_qwen_manager().stop(); }
    }
    let _stop = Stop;
    let task = std::env::var("DESKTOPCAT_TOOL_PROMPT").unwrap_or_else(|_| {
        "Rechne 42 Grad Celsius in Fahrenheit um und gib das Ergebnis mit Einheit aus.".into()
    });
    let react = std::env::var("DESKTOPCAT_TOOL_REACT").as_deref() == Ok("1");
    let project = generate(&cfg, &task, react, is_en()).unwrap();
    let file = project.dir.join("main.py");
    assert_eq!(fs::read_to_string(&file).unwrap(), project.source);
    eprintln!("{}\n{}", file.display(), project.source);
}

#[test]
fn code_extraction_and_unique_project_names() {
    let store = crate::game::test_store("python_files");
    let root = store.path.with_file_name("python-tools");
    for bad in ["", "Keine Antwort", "```python\nprint(7)", "```bat\necho 1\n```", "```py\na=2\n```\n```py\nb=2\n```"] {
        assert!(python_source(bad, false).is_err(), "{bad}");
    }
    assert!(python_source("print(1)", true).is_err());
    let text = python_source("Name: ../test.py\n```Python\r\nprint(42)\r\n```", false).unwrap();
    let first = save(&root, &text, false).unwrap();
    let api = python_source("def handle(data: dict) -> dict:\n    return data", true).unwrap();
    let second = save(&root, &api, true).unwrap();
    assert_eq!(first, root.join("tool-0001"));
    assert_eq!(second, root.join("tool-0002"));
    assert_eq!(fs::read_to_string(first.join("main.py")).unwrap(), "print(42)\n");
    assert_eq!(fs::read_to_string(second.join("main.py")).unwrap(), api);
    assert_eq!(fs::read_dir(first).unwrap().count(), 1);
    assert!(second.join("index.html").is_file() && second.join("app.js").is_file() && second.join("server.py").is_file());
    assert!(!root.join("test.py").exists());
    assert!(prompt("test", true, true).contains("handle(data: dict) -> dict"));
    assert!(prompt("test", false, false).contains("German"));
}

fn chat_driver(store: &crate::memory_store::MemoryStore, size: egui::Vec2)
    -> impl Fn(&mut ChatState, Option<&str>) -> Vec<String> + '_
{
    let cfg = Config::load(store.path.with_file_name("config.json"));
    cfg.set_bool("ai.enabled", false);
    let ctx = Context::default();
    crate::dialogs::install_base_style(&ctx);
    ctx.style_mut(|s| s.animation_time = 0.0);
    let view = egui::Rect::from_min_size(Pos2::ZERO, size);
    let frame = move |chat: &mut ChatState, events| {
        let input = egui::RawInput {
            screen_rect: Some(view), predicted_dt: 0.10, events, ..Default::default()
        };
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |panel| {
                ui(panel, ctx, &cfg, store, "Kylie", chat, &mut Vec::new());
            });
        });
        out.shapes.into_iter().filter_map(|s| {
            let egui::Shape::Text(t) = s.shape else { return None };
            let rect = t.galley.rect.translate(t.pos.to_vec2());
            s.clip_rect.intersect(view).expand(1.0).contains_rect(rect)
                .then(|| (t.galley.text().to_owned(), rect.center()))
        }).collect::<Vec<_>>()
    };
    move |chat, label| {
        if let Some(label) = label {
            for step in 0..=20 {
                let visible = frame(chat, vec![]);
                if let Some(&(_, pos)) = visible.iter().find(|(t, _)| t == label) {
                    for pressed in [true, false] {
                        frame(chat, vec![Event::PointerMoved(pos), Event::PointerButton {
                            pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default(),
                        }]);
                    }
                    break;
                }
                assert!(step < 20, "unreachable {label} in {visible:?}, {:?}", chat.tools.log);
                frame(chat, vec![Event::PointerMoved(view.center()), Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point, modifiers: Default::default(),
                    delta: egui::vec2(0.0, if step < 10 { -100.0 } else { 100.0 }),
                }]);
            }
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        while chat.tools.job.is_some() {
            assert!(std::time::Instant::now() < deadline, "timeout after {label:?}");
            std::thread::sleep(Duration::from_millis(10));
            frame(chat, vec![]);
        }
        frame(chat, vec![]);
        frame(chat, vec![]).into_iter().map(|(t, _)| t).collect()
    }
}

#[test]
fn chat_requires_separate_install_and_launch_clicks() {
    let store = crate::game::test_store("python_confirm");
    let mut chat = ChatState::new();
    let drive = chat_driver(&store, egui::vec2(460.0, 900.0));
    let click = |chat: &mut ChatState, label: &str| { drive(chat, Some(label)); };
    click(&mut chat, bi("Werkzeuge", "Tools"));
    click(&mut chat, bi("Python-Helfer", "Python helper"));
    assert!(chat.show_tools);
    assert!(!drive(&mut chat, None).iter().any(|t| t == bi("Code erstellen", "Generate code")));
    chat.tools.project = Some(Project {
        dir: store.path.with_file_name("absent"), source: "print(2)".into(), react: false, runtime: Err("missing".into()),
    });
    click(&mut chat, bi("Installation prüfen", "Review installation"));
    assert!(chat.tools.approval == Some(Approval::Install) && chat.tools.job.is_none());
    click(&mut chat, bi("Abbrechen", "Cancel"));
    assert!(chat.tools.approval.is_none() && chat.tools.job.is_none());
    chat.tools.project.as_mut().unwrap().runtime = Ok("Python 3".into());
    let review = bi("Start prüfen", "Review launch");
    click(&mut chat, review);
    assert!(chat.tools.approval == Some(Approval::Start) && chat.tools.job.is_none());
    click(&mut chat, "← Chat");
    assert!(!chat.show_tools && chat.tools.approval.is_none());
    click(&mut chat, bi("Werkzeuge", "Tools"));
    click(&mut chat, bi("Python-Helfer", "Python helper"));
    click(&mut chat, review);
    click(&mut chat, bi("Einmal ausführen", "Run once"));
    // The path does not exist. Even after approval nothing can run here.
    assert!(matches!(chat.tools.log, Some(Err(_))));
    assert!(chat.tools.approval.is_none() && chat.tools.running.is_none());
    assert!(drive(&mut chat, None).iter().any(|t| t == review));
}

#[test]
#[ignore = "requires installed Python 3.9+; fixed scripts and loopback only"]
fn saved_projects_small_chat() {
    const SCRIPT: &str = "import time\nopen('started', 'x').close()\ntime.sleep(30)\n";
    const API: &str = "open('started', 'x').close()\ndef handle(data): return data\n";
    const CHILD: &str = "DESKTOPCAT_QA_CHAT_ID";
    let profile = |id: u64| std::env::temp_dir().join(format!("dc-chat-{id:016x}"));
    // A new test process gets only the on-disk files and its own language.
    let Ok(id) = std::env::var(CHILD) else {
        for lang in ["de", "en"] {
            let id = rand::random::<u64>();
            let data = profile(id);
            fs::create_dir(&data).unwrap();
            let root = data.join("python-tools");
            let script = save(&root, SCRIPT, false).unwrap();
            let api = save(&root, API, true).unwrap();
            // The test starts the backend without rendering a browser page.
            for package in ["react", "react-dom"] {
                let dir = data.join("runtime/react-18.3.1/node_modules").join(package).join("umd");
                fs::create_dir_all(&dir).unwrap();
                fs::write(dir.join(format!("{package}.production.min.js")), "// fixture").unwrap();
            }
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["saved_projects_small_chat", "--ignored", "--nocapture"])
                .env(CHILD, id.to_string()).env("DESKTOPCAT_TEST_LANG", lang)
                .env("DESKTOPCAT_TEST", "1").env("DESKTOPCAT_DATA_DIR", &data)
                .status().unwrap();
            let ran = script.join("started").exists() && api.join("started").exists();
            fs::remove_dir_all(data).unwrap();
            assert!(status.success() && ran, "saved projects in {lang}");
        }
        return;
    };
    let data = profile(id.parse().unwrap());
    assert_eq!(std::env::var_os("DESKTOPCAT_DATA_DIR").unwrap(), data.as_os_str());
    assert_eq!(crate::i18n::lang(), std::env::var("DESKTOPCAT_TEST_LANG").unwrap());
    let store = crate::memory_store::MemoryStore::open(data.join("mochi.db")).unwrap();
    let mut chat = ChatState::new();
    let drive = chat_driver(&store, egui::vec2(360.0, 320.0));
    let click = |chat: &mut ChatState, label: &str| drive(chat, Some(label));
    let saved = bi("Gespeicherte Projekte", "Saved projects");
    let review = bi("Start prüfen", "Review launch");
    let run = bi("Einmal ausführen", "Run once");
    assert!(drive(&mut chat, None).iter().any(|t| t == bi("KI aus", "AI off")));
    click(&mut chat, bi("Werkzeuge", "Tools"));
    click(&mut chat, bi("Python-Helfer", "Python helper"));
    click(&mut chat, saved);
    assert_eq!(chat.tools.projects.as_ref().unwrap().len(), 2);
    save(&projects_dir(), "print(3)\n", false).unwrap();
    let refreshed = click(&mut chat, bi("Aktualisieren", "Refresh"));
    assert!(refreshed.iter().any(|t| t == "tool-0003 · Python"));
    for (label, source, react) in [("tool-0001 · Python", SCRIPT, false), ("tool-0002 · Python + React", API, true)] {
        click(&mut chat, label);
        let project = chat.tools.project.as_ref().unwrap();
        let marker = project.dir.join("started");
        assert_eq!(project.source, source);
        assert_eq!(project.react, react);
        assert!(project.runtime.is_ok(), "{:?}", project.runtime);
        assert!(chat.tools.approval.is_none() && chat.tools.running.is_none());
        click(&mut chat, review);
        assert!(chat.tools.approval == Some(Approval::Start) && !marker.exists());
        let running = click(&mut chat, run);
        assert!(!running.iter().any(|t| t == saved));
        let tool = chat.tools.running.as_ref().expect("tool did not start");
        assert_eq!(tool.url.is_some(), react);
        assert!(chat.tools.approval.is_none());
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !marker.exists() {
            assert!(std::time::Instant::now() < deadline, "missing {marker:?}");
            std::thread::sleep(Duration::from_millis(10));
        }
        click(&mut chat, bi("Stopp", "Stop"));
        assert!(chat.tools.running.is_none() && chat.tools.approval.is_none());
        click(&mut chat, saved);
        click(&mut chat, label);
        assert!(chat.tools.approval.is_none() && chat.tools.running.is_none());
        click(&mut chat, review);
        assert!(chat.tools.approval == Some(Approval::Start) && chat.tools.running.is_none());
        click(&mut chat, bi("Abbrechen", "Cancel"));
        click(&mut chat, saved);
        eprintln!("{} · {label} · 360×320 OK", crate::i18n::lang());
    }
}
