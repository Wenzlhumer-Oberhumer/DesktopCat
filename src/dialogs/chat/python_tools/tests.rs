use super::*;
use crate::local_llm::{global_qwen_manager, Model};

#[test]
#[ignore = "requires an existing Qwen9 GGUF, local llama-server and isolated DESKTOPCAT_DATA_DIR"]
fn live_local_tool_generation() {
    let path = std::env::var("DESKTOPCAT_QA_MODEL").expect("existing GGUF");
    let layers: u32 = std::env::var("DESKTOPCAT_QA_LAYERS").unwrap_or_else(|_| "20".into()).parse().unwrap();
    let port = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
    let root = PathBuf::from(std::env::var_os("DESKTOPCAT_DATA_DIR").expect("temporary test directory"));
    let cfg = Config::load(root.join("config.json"));
    cfg.set_bool("ai.enabled", true);
    cfg.set_str("ai.model", Model::Qwen9.id());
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

#[test]
fn chat_requires_separate_install_and_launch_clicks() {
    use super::super::{ui, ChatState};
    use egui::{Context, Event, Pos2};
    let store = crate::game::test_store("python_confirm");
    let cfg = Config::load(store.path.with_file_name("config.json"));
    cfg.set_bool("ai.enabled", false);
    let mut chat = ChatState::new();
    let ctx = Context::default();
    crate::dialogs::install_base_style(&ctx);
    let frame = |chat: &mut ChatState, events| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(460.0, 900.0))),
            events, ..Default::default()
        };
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |panel| {
                ui(panel, ctx, &cfg, &store, "Kylie", chat, &mut Vec::new());
            });
        });
        out.shapes.into_iter().filter_map(|s| match s.shape {
            egui::Shape::Text(t) => Some((t.galley.text().to_owned(), t.pos + 0.5 * t.galley.size())),
            _ => None,
        }).collect::<Vec<_>>()
    };
    let click = |chat: &mut ChatState, label: &str| {
        let visible = frame(chat, vec![]);
        let pos = visible.iter().find(|(t, _)| t == label).unwrap_or_else(|| panic!("{label} in {visible:?}")).1;
        for pressed in [true, false] {
            frame(chat, vec![Event::PointerMoved(pos), Event::PointerButton {
                pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default(),
            }]);
        }
    };
    click(&mut chat, bi("Python-Helfer", "Python helper"));
    assert!(chat.show_tools);
    assert!(!frame(&mut chat, vec![]).iter().any(|(t, _)| t == bi("Code erstellen", "Generate code")));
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
    click(&mut chat, bi("Python-Helfer", "Python helper"));
    click(&mut chat, review);
    click(&mut chat, bi("Einmal ausführen", "Run once"));
    // The path does not exist. Even after approval nothing can run here.
    for _ in 0..100 {
        if chat.tools.job.is_none() { break; }
        std::thread::sleep(Duration::from_millis(5));
        frame(&mut chat, vec![]);
    }
    assert!(matches!(chat.tools.log, Some(Err(_))));
    assert!(chat.tools.approval.is_none() && chat.tools.running.is_none());
    assert!(frame(&mut chat, vec![]).iter().any(|(t, _)| t == review));
}
