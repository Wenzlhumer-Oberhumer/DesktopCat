pub mod character_tree;
pub mod chat;
pub mod friendship;
pub mod life;
pub mod onboarding;
pub mod season_hub;
pub mod settings;
pub mod snooze;

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, ColorImage, CornerRadius, Margin, RichText, Stroke, TextureHandle, Vec2};

use crate::config::Config;
use crate::memory_store::MemoryStore;
use crate::sprites::render_preview;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogPage {
    Life,
    Settings,
    Onboarding,
    CharacterTree,
    Friendship,
    SeasonHub,
    Snooze,
    Chat,
}

#[derive(Debug, Clone)]
pub enum DialogAction {
    ConfigChanged,
    CharacterSelected(String),
    ToggleBed(bool),
    SpawnYarn,
    SeasonChanged,
    TriggerSeasonEvent,
    SpawnSeasonProp,
    ClearSeasonLedges,
    SnoozeMinutes(u64),
    /// Hide pet, snow and world for N minutes (0 = show again); the life sim keeps running.
    HideFor(u64),
    WipeAllMemory,
    FeedPet,
    PlayWithPet,
    OnboardingFinished,
    SendChat(String),
}

enum DialogCmd {
    Open(DialogPage),
    ChatReply(String),
    ChatPartial(String),
    ChatUser(String),
    Shutdown,
}

pub struct DialogHost {
    cfg: Config,
    store: Arc<MemoryStore>,
    seasons_only: bool,
    cmd_tx: Option<Sender<DialogCmd>>,
    act_rx: Option<Receiver<DialogAction>>,
    thread: Option<JoinHandle<()>>,
}

impl DialogHost {
    pub fn new(cfg: Config, store: Arc<MemoryStore>, seasons_only: bool) -> Self {
        Self {
            cfg,
            store,
            seasons_only,
            cmd_tx: None,
            act_rx: None,
            thread: None,
        }
    }

    pub fn open(&mut self, page: DialogPage) {
        if let Some(ref tx) = self.cmd_tx {
            if tx.send(DialogCmd::Open(page)).is_ok() {
                return;
            }
        }
        let (cmd_tx, cmd_rx) = mpsc::channel::<DialogCmd>();
        let (act_tx, act_rx) = mpsc::channel::<DialogAction>();
        let cfg = self.cfg.clone();
        let store = Arc::clone(&self.store);
        let seasons_only = self.seasons_only;

        let handle = std::thread::spawn(move || {
            run_eframe_host(cfg, store, seasons_only, page, cmd_rx, act_tx);
        });

        self.cmd_tx = Some(cmd_tx);
        self.act_rx = Some(act_rx);
        self.thread = Some(handle);
    }

    /// Forward chat traffic to the chat window (no-op if the dialog thread never started).
    pub fn push_chat_reply(&self, text: &str) {
        if let Some(ref tx) = self.cmd_tx {
            let _ = tx.send(DialogCmd::ChatReply(text.to_string()));
        }
    }

    pub fn push_chat_partial(&self, text: &str) {
        if let Some(ref tx) = self.cmd_tx {
            let _ = tx.send(DialogCmd::ChatPartial(text.to_string()));
        }
    }

    pub fn push_chat_user(&self, text: &str) {
        if let Some(ref tx) = self.cmd_tx {
            let _ = tx.send(DialogCmd::ChatUser(text.to_string()));
        }
    }

    pub fn drain_actions(&self) -> Vec<DialogAction> {
        let mut out = Vec::new();
        if let Some(ref rx) = self.act_rx {
            while let Ok(a) = rx.try_recv() {
                out.push(a);
            }
        }
        out
    }

    pub fn shutdown(&mut self) {
        if let Some(tx) = self.cmd_tx.take() {
            let _ = tx.send(DialogCmd::Shutdown);
        }
        // A hidden eframe window may never repaint, so it might never see Shutdown:
        // wait at most 1.5s, then leave it (the process exit ends the thread).
        if let Some(h) = self.thread.take() {
            let deadline = std::time::Instant::now() + Duration::from_millis(1500);
            while !h.is_finished() && std::time::Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(20));
            }
            if h.is_finished() {
                let _ = h.join();
            }
        }
    }
}

impl Drop for DialogHost {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Settings, characters, friendship and season world share one window with a sidebar (#16).
const HUB_SIZE: [f32; 2] = [940.0, 640.0];
const HUB_PAGES: &[(DialogPage, &str, &str)] = &[
    (DialogPage::Life, "★ Kylies Welt", "★ Kylie’s world"),
    (DialogPage::Settings, "⚙ Einstellungen", "⚙ Settings"),
    (DialogPage::CharacterTree, "🌳 Charaktere", "🌳 Characters"),
    (DialogPage::Friendship, "💖 Freundschaft", "💖 Friendship"),
    (DialogPage::SeasonHub, "❄ Saison-Welt", "❄ Season world"),
];

fn page_spec(page: DialogPage) -> (&'static str, [f32; 2]) {
    let en = is_en();
    match page {
        DialogPage::Life => (bi("Kylies Welt", "Kylie’s world"), HUB_SIZE),
        DialogPage::Settings => (
            if en { "Desktop Cat — Settings" } else { "Desktop Cat — Einstellungen" },
            HUB_SIZE,
        ),
        DialogPage::Onboarding => (
            if en { "Welcome to Desktop Cat!" } else { "Willkommen bei Desktop Cat!" },
            [650.0, 540.0],
        ),
        DialogPage::CharacterTree => (
            if en { "Character Tree & Wardrobe" } else { "Charakterbaum & Garderobe" },
            HUB_SIZE,
        ),
        DialogPage::Friendship => (
            if en { "Friendship & Memories" } else { "Freundschaft & Erinnerungen" },
            HUB_SIZE,
        ),
        DialogPage::SeasonHub => (
            if en { "Season World Hub" } else { "Saison-Welt Zentrale" },
            HUB_SIZE,
        ),
        DialogPage::Snooze => (
            if en { "Snooze Timer" } else { "Schlummer-Timer" },
            [400.0, 330.0],
        ),
        DialogPage::Chat => (if en { "Desktop Cat — Chat" } else { "Desktop Cat — Chat" }, [480.0, 640.0]),
    }
}

fn run_eframe_host(
    cfg: Config,
    store: Arc<MemoryStore>,
    seasons_only: bool,
    initial_page: DialogPage,
    cmd_rx: Receiver<DialogCmd>,
    act_tx: Sender<DialogAction>,
) {
    let (title, sz) = page_spec(initial_page);
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(sz)
        .with_min_inner_size([360.0, 280.0])
        .with_transparent(true) // lets the Mica backdrop show through (#12)
        .with_title(title);

    if let Some(icon) = load_window_icon(seasons_only) {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        event_loop_builder: Some(Box::new(|builder| {
            #[cfg(target_os = "windows")]
            {
                use winit::platform::windows::EventLoopBuilderExtWindows;
                builder.with_any_thread(true);
            }
        })),
        ..Default::default()
    };

    let _ = eframe::run_native(
        "DesktopCatDialogs",
        options,
        Box::new(move |cc| {
            apply_cozy_theme(&cc.egui_ctx);
            #[cfg(target_os = "windows")]
            {
                use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
                if let Ok(h) = cc.window_handle() {
                    if let RawWindowHandle::Win32(w) = h.as_raw() {
                        apply_win11_frame(w.hwnd.get());
                    }
                }
            }
            Ok(Box::new(DialogHostApp::new(
                cfg,
                store,
                seasons_only,
                initial_page,
                cmd_rx,
                act_tx,
            )))
        }),
    );
}

static MICA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Background fill: translucent over Mica, opaque everywhere else.
fn bg_fill(c: Color32) -> Color32 {
    if MICA.load(std::sync::atomic::Ordering::Relaxed) {
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 170)
    } else {
        c
    }
}

/// Windows 11 look (#12): dark title bar tinted like the dialog background + rounded corners.
/// ponytail: no Mica — egui paints an opaque background over it; needs a transparent egui frame.
#[cfg(target_os = "windows")]
fn apply_win11_frame(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_ROUND, DWMSBT_MAINWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
    };
    let h = HWND(hwnd as *mut _);
    let (r, g, b) = crate::theme::BG;
    let caption: u32 = r as u32 | (g as u32) << 8 | (b as u32) << 16; // COLORREF = 0x00BBGGRR
    let dark: i32 = 1;
    unsafe {
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
        let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as _, 4);
        let _ = DwmSetWindowAttribute(h, DWMWA_CAPTION_COLOR, &caption as *const _ as _, 4);
        // Mica (Win11 22H2+). On older Windows this fails and the dialogs stay opaque.
        let mica = DWMSBT_MAINWINDOW;
        if DwmSetWindowAttribute(h, DWMWA_SYSTEMBACKDROP_TYPE, &mica as *const _ as _, 4).is_ok() {
            MICA.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

fn load_window_icon(seasons_only: bool) -> Option<egui::IconData> {
    let char_id = if seasons_only { "animal_penguin" } else { "cat_mochi" };
    let pm = render_preview(64, char_id, "", 0.0);
    let w = pm.width();
    let h = pm.height();
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for px in pm.pixels() {
        let a = px.alpha();
        if a == 0 {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            let r = ((px.red() as u16 * 255) / a as u16).min(255) as u8;
            let g = ((px.green() as u16 * 255) / a as u16).min(255) as u8;
            let b = ((px.blue() as u16 * 255) / a as u16).min(255) as u8;
            rgba.extend_from_slice(&[r, g, b, a]);
        }
    }
    Some(egui::IconData {
        rgba,
        width: w,
        height: h,
    })
}

pub fn pixmap_to_color_image(pm: &tiny_skia::Pixmap) -> ColorImage {
    let w = pm.width() as usize;
    let h = pm.height() as usize;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for px in pm.pixels() {
        let a = px.alpha();
        if a == 0 {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            let r = ((px.red() as u16 * 255) / a as u16).min(255) as u8;
            let g = ((px.green() as u16 * 255) / a as u16).min(255) as u8;
            let b = ((px.blue() as u16 * 255) / a as u16).min(255) as u8;
            rgba.extend_from_slice(&[r, g, b, a]);
        }
    }
    ColorImage::from_rgba_unmultiplied([w, h], &rgba)
}

pub struct PreviewTexture {
    tex: Option<TextureHandle>,
    last_char: String,
    last_worn: String,
    started: Instant,
    last_update: Instant,
}

impl PreviewTexture {
    pub fn new() -> Self {
        Self {
            tex: None,
            last_char: String::new(),
            last_worn: String::new(),
            started: Instant::now(),
            last_update: crate::ago(Duration::from_secs(1)),
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, char_id: &str, worn: &[String], size_px: f32) {
        let now = Instant::now();
        let worn_key = worn.join(",");
        let dirty = self.tex.is_none()
            || self.last_char != char_id
            || self.last_worn != worn_key
            || now.duration_since(self.last_update) >= Duration::from_millis(33);

        if dirty {
            self.last_char = char_id.to_string();
            self.last_worn = worn_key.clone();
            self.last_update = now;
            let t = self.started.elapsed().as_secs_f32();
            let pm = render_preview(180, char_id, &worn_key, t);
            let img = pixmap_to_color_image(&pm);
            if let Some(ref mut tex) = self.tex {
                tex.set(img, egui::TextureOptions::LINEAR);
            } else {
                self.tex = Some(ctx.load_texture("pet_preview", img, egui::TextureOptions::LINEAR));
            }
        }
        ctx.request_repaint_after(Duration::from_millis(33));
        if let Some(ref tex) = self.tex {
            ui.image((tex.id(), Vec2::splat(size_px)));
        }
    }
}

const fn tok(c: crate::theme::Rgb) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}
pub const COL_BG: Color32 = tok(crate::theme::BG);
pub const COL_PANEL: Color32 = tok(crate::theme::PANEL);
pub const COL_ACCENT: Color32 = tok(crate::theme::ACCENT);
pub const COL_TEXT: Color32 = tok(crate::theme::TEXT);
pub const COL_MUTED: Color32 = tok(crate::theme::MUTED);
pub const COL_OK: Color32 = tok(crate::theme::OK);
pub const COL_WARN: Color32 = tok(crate::theme::WARN);
pub const COL_ERR: Color32 = tok(crate::theme::ERR);

pub fn is_en() -> bool {
    crate::i18n::lang() == "en"
}

pub fn bi<'a>(de: &'a str, en: &'a str) -> &'a str {
    if is_en() { en } else { de }
}

pub fn status_badge(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(10))
        .stroke(Stroke::new(1.0, fg.gamma_multiply(0.55)))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(fg).strong().size(12.5));
        });
}

pub fn apply_cozy_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = COL_BG;
    visuals.panel_fill = COL_BG;
    visuals.extreme_bg_color = Color32::from_rgb(24, 26, 32);
    visuals.widgets.inactive.bg_fill = COL_PANEL;
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(58, 62, 74);
    visuals.widgets.active.bg_fill = COL_ACCENT;
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(255, 143, 177, 100);
    visuals.selection.stroke = Stroke::new(1.5, COL_ACCENT);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, COL_TEXT);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, COL_TEXT);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, COL_ACCENT.gamma_multiply(0.6));
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(66, 70, 84));
    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.striped = true;
    ctx.set_visuals(visuals);

    install_fallback_fonts(ctx);

    // Roomier, more readable layout for every dialog.
    ctx.style_mut(|style| {
        use egui::{FontId, TextStyle};
        style.spacing.item_spacing = Vec2::new(10.0, 8.0);
        style.spacing.button_padding = Vec2::new(14.0, 7.0);
        style.spacing.interact_size.y = 30.0;
        style.spacing.slider_width = 200.0;
        style.spacing.scroll.bar_width = 8.0;
        style.text_styles = [
            (TextStyle::Heading, FontId::proportional(22.0)),
            (TextStyle::Body, FontId::proportional(15.0)),
            (TextStyle::Button, FontId::proportional(15.0)),
            (TextStyle::Small, FontId::proportional(12.5)),
            (TextStyle::Monospace, FontId::monospace(13.5)),
        ]
        .into();
    });
}

/// egui's bundled fonts lack arrows/symbols (→ ← ↩ …), which rendered as □.
/// Append Windows' Segoe UI + Segoe UI Symbol as fallbacks so any such glyph resolves.
fn install_fallback_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    for (name, file) in [("segoe_ui", "segoeui.ttf"), ("segoe_symbol", "seguisym.ttf")] {
        let Ok(bytes) = std::fs::read(std::path::Path::new(&dir).join("Fonts").join(file)) else {
            continue;
        };
        fonts
            .font_data
            .insert(name.into(), Arc::new(egui::FontData::from_owned(bytes)));
        for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts.families.entry(fam).or_default().push(name.into());
        }
    }
    ctx.set_fonts(fonts);
}

/// Pill-style tab button; returns true when clicked.
pub fn tab_pill(ui: &mut egui::Ui, selected: bool, text: &str) -> bool {
    let (fill, fg) = if selected {
        (COL_ACCENT, Color32::from_rgb(24, 24, 30))
    } else {
        (COL_PANEL, COL_TEXT)
    };
    ui.add(
        egui::Button::new(RichText::new(text).color(fg).strong())
            .fill(fill)
            .corner_radius(CornerRadius::same(255)),
    )
    .clicked()
}

pub fn section_card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(COL_PANEL)
        .corner_radius(CornerRadius::same(12))
        .stroke(Stroke::new(1.0, Color32::from_rgb(66, 70, 84)))
        .inner_margin(Margin::same(14))
        .show(ui, add_contents);
    ui.add_space(8.0);
}

pub fn accent_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).strong().color(Color32::from_rgb(24, 24, 30)))
            .fill(COL_ACCENT)
            .corner_radius(CornerRadius::same(8)),
    )
}

struct DialogHostApp {
    cfg: Config,
    store: Arc<MemoryStore>,
    seasons_only: bool,
    page: DialogPage,
    fade_gen: u32,
    visible: bool,
    shutting_down: bool,
    cmd_rx: Receiver<DialogCmd>,
    act_tx: Sender<DialogAction>,
    preview: PreviewTexture,
    settings_state: settings::SettingsState,
    onboarding_state: onboarding::OnboardingState,
    tree_state: character_tree::CharacterTreeState,
    chat_state: chat::ChatState,
    life: life::LifeUi,
}

impl DialogHostApp {
    fn new(
        cfg: Config,
        store: Arc<MemoryStore>,
        seasons_only: bool,
        page: DialogPage,
        cmd_rx: Receiver<DialogCmd>,
        act_tx: Sender<DialogAction>,
    ) -> Self {
        let settings_state = settings::SettingsState::from_cfg(&cfg);
        let onboarding_state = onboarding::OnboardingState::from_cfg(&cfg);
        let tree_state = character_tree::CharacterTreeState::from_cfg(&cfg);
        Self {
            fade_gen: 0,
            cfg,
            store,
            seasons_only,
            page,
            visible: true,
            shutting_down: false,
            cmd_rx,
            act_tx,
            preview: PreviewTexture::new(),
            settings_state,
            onboarding_state,
            tree_state,
            chat_state: chat::ChatState::new(),
            life: life::LifeUi::new(),
        }
    }

    fn reload_page_state(&mut self) {
        self.fade_gen = self.fade_gen.wrapping_add(1);
        self.settings_state = settings::SettingsState::from_cfg(&self.cfg);
        self.onboarding_state = onboarding::OnboardingState::from_cfg(&self.cfg);
        self.tree_state = character_tree::CharacterTreeState::from_cfg(&self.cfg);
    }
}

impl eframe::App for DialogHostApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4] // panels paint the background; transparent clear lets Mica through
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Intercept OS window close button so winit's EventLoop is never destroyed/recreated
        if !self.shutting_down && ctx.input(|i| i.viewport().close_requested()) {
            self.visible = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        while let Ok(cmd) = self.cmd_rx.try_recv() {
            match cmd {
                DialogCmd::Open(p) => {
                    self.page = p;
                    self.reload_page_state();
                    self.visible = true;
                    let (title, sz) = page_spec(p);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.to_string()));
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(sz[0], sz[1])));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                DialogCmd::ChatReply(t) => {
                    self.chat_state.push_reply(t);
                    ctx.request_repaint();
                }
                DialogCmd::ChatPartial(t) => {
                    self.chat_state.set_partial(t);
                    ctx.request_repaint();
                }
                DialogCmd::ChatUser(t) => self.chat_state.push_user(t),
                DialogCmd::Shutdown => {
                    self.shutting_down = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
            }
        }

        if !self.visible {
            ctx.request_repaint_after(Duration::from_millis(120));
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(100));

        let mut actions = Vec::new();
        let mut close_now = false;

        if HUB_PAGES.iter().any(|(p, _, _)| *p == self.page) {
            let mut switch_to = None;
            egui::SidePanel::left("hub_nav")
                .resizable(false)
                .exact_width(180.0)
                .frame(egui::Frame::new().fill(bg_fill(COL_PANEL)).inner_margin(Margin::same(12)))
                .show(ctx, |ui| {
                    ui.add_space(6.0);
                    ui.label(RichText::new("🐾 Desktop Cat").color(COL_ACCENT).strong().size(17.0));
                    ui.add_space(12.0);
                    for (p, de, en) in HUB_PAGES {
                        let pet_page = matches!(p, DialogPage::Life | DialogPage::CharacterTree | DialogPage::Friendship);
                        if self.seasons_only && pet_page {
                            continue;
                        }
                        let sel = *p == self.page;
                        let txt = RichText::new(bi(de, en)).size(15.0).color(if sel { COL_ACCENT } else { COL_TEXT });
                        let r = ui.add_sized([156.0, 36.0], egui::SelectableLabel::new(sel, txt));
                        if r.clicked() && !sel {
                            switch_to = Some(*p);
                        }
                        ui.add_space(4.0);
                    }
                });
            if let Some(p) = switch_to {
                self.page = p;
                self.reload_page_state();
                ctx.send_viewport_cmd(egui::ViewportCommand::Title(page_spec(p).0.to_string()));
            }
        }

        // Animations (#13): each page fades in when opened or switched.
        let fade_id = egui::Id::new(("page_fade", self.page as u8, self.fade_gen));
        let opacity = ctx.animate_bool_with_time(fade_id, true, 0.18);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(bg_fill(COL_BG)).inner_margin(Margin::same(16)))
            .show(ctx, |ui| {
                ui.set_opacity(opacity);
                match self.page {
                    DialogPage::Life => self.life.show(ui, &self.cfg, &self.store, &self.act_tx),
                    DialogPage::Settings => {
                        settings::ui(
                            ui,
                            ctx,
                            &self.cfg,
                            &mut self.settings_state,
                            self.seasons_only,
                            &mut actions,
                            &mut close_now,
                            &self.store,
                        );
                    }
                    DialogPage::Onboarding => {
                        onboarding::ui(
                            ui,
                            ctx,
                            &self.cfg,
                            &mut self.onboarding_state,
                            &mut self.preview,
                            &mut actions,
                            &mut close_now,
                        );
                    }
                    DialogPage::CharacterTree => {
                        character_tree::ui(
                            ui,
                            ctx,
                            &self.cfg,
                            &self.store,
                            &mut self.tree_state,
                            &mut self.preview,
                            &mut actions,
                        );
                    }
                    DialogPage::Friendship => {
                        friendship::ui(ui, &self.cfg, &self.store);
                    }
                    DialogPage::SeasonHub => {
                        season_hub::ui(ui, &self.cfg, self.seasons_only, &mut actions, &self.store);
                    }
                    DialogPage::Snooze => {
                        snooze::ui(ui, &mut actions, &mut close_now);
                    }
                    DialogPage::Chat => {
                        let name = self.cfg.get_str("pet.name", "Kylie");
                        chat::ui(ui, ctx, &self.cfg, &self.store, &name, &mut self.chat_state, &mut actions);
                    }
                }
            });

        for a in actions {
            let _ = self.act_tx.send(a);
        }

        if close_now {
            self.visible = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    }
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;

    #[test]
    fn arrows_render_with_fallback_fonts() {
        let ctx = egui::Context::default();
        let font = egui::FontId::proportional(15.0);
        let _ = ctx.run(Default::default(), |_| {});
        let before = ctx.fonts(|f| f.has_glyphs(&font, "→←↩"));
        install_fallback_fonts(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        assert!(ctx.fonts(|f| f.has_glyphs(&font, "→←↩")), "arrows still missing");
        println!("before fallback: {before}");
    }
}

/// Per-source learning consent (shared by Settings and Friendship). Switching a source off
/// asks whether to keep or erase what it already stored.
pub fn learning_toggles(ui: &mut egui::Ui, cfg: &Config, store: &MemoryStore) -> bool {
    let pending_id = egui::Id::new("learning_revoke_pending");
    let mut pending: Vec<&'static str> = ui.ctx().data(|d| d.get_temp(pending_id)).unwrap_or_default();
    let mut changed = false;
    for (key, de, en) in crate::context::SOURCES {
        let mut on = cfg.get_bool(key, false);
        if ui.checkbox(&mut on, bi(de, en)).changed() {
            cfg.set_bool(key, on);
            cfg.save();
            changed = true;
            pending.retain(|k| *k != key);
            if !on {
                pending.push(key);
            }
        }
        if pending.contains(&key) {
            ui.indent(key, |ui| {
                ui.label(RichText::new(bi(
                    "Freigabe entfernt. Was soll mit dem bereits Gelernten passieren?",
                    "Permission removed. What should happen to what was already learned?",
                )).color(COL_ACCENT).size(12.0));
                ui.horizontal_wrapped(|ui| {
                    let keep = ui.small_button(bi("Behalten (wird nicht mehr benutzt)", "Keep (no longer used)")).clicked();
                    let erase = ui.small_button(bi("🗑 Löschen", "🗑 Delete")).clicked();
                    if erase {
                        let _ = store.erase_learning(Some(key));
                    }
                    if keep || erase {
                        pending.retain(|k| *k != key);
                    }
                });
            });
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(pending_id, pending));
    changed
}
