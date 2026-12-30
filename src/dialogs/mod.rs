pub mod animal_editor;
pub mod character_tree;
pub mod chat;
mod day;
#[cfg(target_os="windows")]
mod pad;
pub mod friendship;
pub mod life;
pub mod onboarding;
pub mod season_hub;
pub mod settings;
pub mod snooze;
pub mod story_ui;
#[cfg(test)]
mod screen_tests;
#[cfg(all(test, target_os = "windows"))]
mod native_qa;

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, ColorImage, CornerRadius, Margin, RichText, Stroke, TextureHandle, Vec2};

use crate::config::Config;
use crate::memory_store::MemoryStore;
use crate::sprites::render_preview;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogPage {
    Life,
    Day,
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
    /// Applied between simulation frames by the desktop thread.
    SwitchMode(String),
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
    OnboardingFinished { benchmark: bool },
    SendChat(String),
    /// A finished task or lesson: Kylie is happy on the desktop.
    Cheer,
    Stretch,
    /// The village opens on the desktop.
    GoVillage,
    /// The same, where the story goes on.
    GoStory,
    /// The yearly review opens on the desktop.
    OpenReview,
    /// On-demand local vision ("Schau mal!") of the active window.
    VisionLook,
    VisionApproved(VisionApproval),
    /// Close and start again (an imported save is swapped in at the start).
    Restart,
    /// Save or delete a desktop sticky note from the UI.
    StickyNotesChanged,
}

enum DialogCmd {
    ProfileChanged,
    Open(DialogPage),
    VisionPreview(String, VisionApproval),
    /// After `Open(Life)`: jump to the "✉ Post" tab.
    PostTab,
    ChatReply(String),
    ChatPartial(String),
    ChatUser(String),
    Shutdown,
}

#[derive(Clone)]
pub struct VisionApproval {
    pub(crate) revision: u64,
    pub(crate) jpeg: Arc<[u8]>,
}

impl std::fmt::Debug for VisionApproval {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VisionApproval").finish_non_exhaustive()
    }
}

struct VisionPreview {
    title: String,
    texture: TextureHandle,
    image: VisionApproval,
    shown: bool,
}

impl VisionPreview {
    fn new(ctx: &egui::Context, title: String, image: VisionApproval) -> Option<Self> {
        let rgb = image::load_from_memory_with_format(&image.jpeg, image::ImageFormat::Jpeg).ok()?.to_rgb8();
        let pixels = ColorImage::from_rgb([rgb.width() as usize, rgb.height() as usize], rgb.as_raw());
        let texture = ctx.load_texture("vision_preview", pixels, egui::TextureOptions::LINEAR);
        Some(Self { title, texture, image, shown: false })
    }

    fn show(&mut self, ui: &mut egui::Ui) -> Option<bool> {
        let mut answer = None;
        // Never inherit a press or keyboard focus from Chat or a previous image.
        ui.push_id(self.texture.id(), |ui| {
            let height = ui.available_height();
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading(bi("Fenstervorschau", "Window preview"));
                ui.add(egui::Label::new(&self.title).truncate()).on_hover_text(&self.title);
                let size = self.texture.size_vec2();
                let scale = (ui.available_width() / size.x).min((height - 205.0).max(108.0) / size.y).min(1.0);
                ui.vertical_centered(|ui| ui.image((self.texture.id(), size * scale)));
                ui.label(bi(
                    "Nur dieses Bild wird einmalig auf deinem PC analysiert. Für ein anderes Fenster wechsle dorthin und drücke Strg+Alt+V.",
                    "Only this image will be analysed once on your PC. To choose another window, switch to it and press Ctrl+Alt+V.",
                ));
                ui.horizontal_wrapped(|ui| {
                    if ui.button(bi("Abbrechen", "Cancel")).clicked() {
                        answer = Some(false);
                    }
                    if accent_button(ui, bi("Bild lokal analysieren", "Analyse image locally")).clicked() && self.shown {
                        answer = Some(true);
                    }
                });
            });
        });
        self.shown = true;
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            return Some(false);
        }
        answer
    }
}

pub struct DialogHost {
    cfg: Config,
    store: Arc<MemoryStore>,
    seasons_only: bool,
    cmd_tx: Option<Sender<DialogCmd>>,
    act_rx: Option<Receiver<DialogAction>>,
    thread: Option<JoinHandle<()>>,
    /// The dialog thread's egui context, so commands wake it instead of a fast polling tick.
    ctx_slot: Arc<Mutex<Option<egui::Context>>>,
    /// The dialog window's HWND (0 until created), so `open` can show a hidden window.
    hwnd: Arc<AtomicIsize>,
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
            ctx_slot: Arc::new(Mutex::new(None)),
            hwnd: Arc::new(AtomicIsize::new(0)),
        }
    }

    fn send(&self, cmd: DialogCmd) -> bool {
        let Some(ref tx) = self.cmd_tx else { return false };
        let ok = tx.send(cmd).is_ok();
        if let Some(ctx) = self.ctx_slot.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            ctx.request_repaint();
        }
        ok
    }

    pub fn open(&mut self, page: DialogPage) {
        if self.cmd_tx.is_some() {
            if self.send(DialogCmd::Open(page)) {
                // A hidden eframe window gets no WM_PAINT on Windows, so its update() never
                // runs to read the command. Showing it brings the frame that switches the page.
                #[cfg(target_os = "windows")]
                show_window(self.hwnd.load(Ordering::Relaxed));
            } else {
                // ponytail: winit allows one EventLoop per process, so a dead dialog thread
                // cannot be restarted; dialogs stay unavailable until DesktopCat restarts.
                crate::app::log_line("Dialog thread has ended; dialogs cannot open until restart.");
            }
            return;
        }
        let (cmd_tx, cmd_rx) = mpsc::channel::<DialogCmd>();
        let (act_tx, act_rx) = mpsc::channel::<DialogAction>();
        let cfg = self.cfg.clone();
        let store = Arc::clone(&self.store);
        let seasons_only = self.seasons_only;
        let slot = Arc::clone(&self.ctx_slot);
        let hwnd = Arc::clone(&self.hwnd);

        let handle = std::thread::spawn(move || {
            run_eframe_host(cfg, store, seasons_only, page, cmd_rx, act_tx, slot, hwnd);
        });

        self.cmd_tx = Some(cmd_tx);
        self.act_rx = Some(act_rx);
        self.thread = Some(handle);
    }

    pub(crate) fn preview_vision(&mut self, title: String, jpeg: Vec<u8>, revision: u64) {
        self.open(DialogPage::Chat);
        self.send(DialogCmd::VisionPreview(title, VisionApproval { revision, jpeg: jpeg.into() }));
    }

    /// "✉ Post" from the pet menu, tray or desktop envelope: the Life dialog on its Post tab
    /// (the seasons-only edition keeps its post in the Season hub).
    pub fn open_post(&mut self) {
        if self.seasons_only {
            self.open(DialogPage::SeasonHub);
        } else {
            self.open(DialogPage::Life);
            self.send(DialogCmd::PostTab);
        }
    }

    /// Forward chat traffic to the chat window (no-op if the dialog thread never started).
    pub fn push_chat_reply(&self, text: &str) {
        self.send(DialogCmd::ChatReply(text.to_string()));
    }

    pub fn profile_changed(&self) {
        self.send(DialogCmd::ProfileChanged);
    }

    pub fn push_chat_partial(&self, text: &str) {
        self.send(DialogCmd::ChatPartial(text.to_string()));
    }

    pub fn push_chat_user(&self, text: &str) {
        self.send(DialogCmd::ChatUser(text.to_string()));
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
        self.send(DialogCmd::Shutdown);
        self.cmd_tx = None;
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
    (DialogPage::Day, "📅 Unser Tag", "📅 Our day"),
    (DialogPage::Settings, "⚙ Einstellungen", "⚙ Settings"),
    (DialogPage::CharacterTree, "🌳 Aussehen", "🌳 Appearance"),
    (DialogPage::Friendship, "💖 Beziehungen", "💖 Relationships"),
    (DialogPage::SeasonHub, "❄ Saison-Welt", "❄ Season world"),
];

fn page_spec(page: DialogPage) -> (&'static str, [f32; 2]) {
    let en = is_en();
    match page {
        DialogPage::Life => (bi("Kylies Welt", "Kylie’s world"), HUB_SIZE),
        DialogPage::Day => (bi("Unser Tag", "Our day"), HUB_SIZE),
        DialogPage::Settings => (
            if en {
                concat!("Desktop Cat v", env!("CARGO_PKG_VERSION"), " — Settings")
            } else {
                concat!("Desktop Cat v", env!("CARGO_PKG_VERSION"), " — Einstellungen")
            },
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

// Keep the decorated window on its current monitor, including after a
// switch from a small chat near the taskbar to the much larger hub.
fn fit_window(work: egui::Rect, outer: egui::Rect, frame: Vec2, wanted: Vec2) -> (egui::Pos2, Vec2) {
    let size = wanted.min((work.size() - frame).max(Vec2::splat(1.0))).floor();
    let pos = outer.min.min(work.max - frame - size).max(work.min);
    (pos, size)
}

/// Show without activating or restoring; the page's Focus command activates it afterwards.
#[cfg(target_os = "windows")]
fn show_window(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindowAsync, SW_SHOWNA};
    if hwnd != 0 {
        // Async: never block the desktop thread on the dialog thread's message loop.
        unsafe { let _ = ShowWindowAsync(HWND(hwnd as *mut _), SW_SHOWNA); }
    }
}

#[cfg(target_os = "windows")]
fn work_area(hwnd: isize, pixels_per_point: f32) -> Option<egui::Rect> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        let monitor = MonitorFromWindow(HWND(hwnd as *mut _), MONITOR_DEFAULTTONEAREST);
        if !GetMonitorInfoW(monitor, &mut mi).as_bool() {
            return None;
        }
    }
    let r = mi.rcWork;
    Some(egui::Rect::from_min_max(egui::pos2(r.left as f32, r.top as f32), egui::pos2(r.right as f32, r.bottom as f32)) / pixels_per_point)
}

fn run_eframe_host(
    cfg: Config,
    store: Arc<MemoryStore>,
    seasons_only: bool,
    initial_page: DialogPage,
    cmd_rx: Receiver<DialogCmd>,
    act_tx: Sender<DialogAction>,
    ctx_slot: Arc<Mutex<Option<egui::Context>>>,
    hwnd_slot: Arc<AtomicIsize>,
) {
    crate::theme::sync(&cfg);
    let (title, sz) = page_spec(initial_page);
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(sz)
        .with_min_inner_size([340.0, 200.0])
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

    let result = eframe::run_native(
        "DesktopCatDialogs",
        options,
        Box::new(move |cc| {
            *ctx_slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(cc.egui_ctx.clone());
            install_base_style(&cc.egui_ctx);
            #[allow(unused_mut)]
            let mut hwnd = 0isize;
            #[cfg(target_os = "windows")]
            {
                use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
                if let Ok(h) = cc.window_handle() {
                    if let RawWindowHandle::Win32(w) = h.as_raw() {
                        hwnd = w.hwnd.get();
                    }
                }
            }
            let mut app = DialogHostApp::new(cfg, store, seasons_only, initial_page, cmd_rx, act_tx);
            app.hwnd = hwnd;
            hwnd_slot.store(hwnd, Ordering::Relaxed);
            app.apply_theme(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    );
    if let Err(e) = result {
        crate::app::log_line(&format!("Dialog window failed: {e}"));
        // Remote desktops and very old drivers have no OpenGL 2: say so instead of doing nothing.
        // Its own thread, so quitting never waits for the OK.
        #[cfg(all(target_os = "windows", not(test)))]
        if std::env::var_os("DESKTOPCAT_SMOKE_TEST").is_none() {
            std::thread::spawn(|| unsafe {
                use windows::{core::HSTRING, Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION}};
                let text = bi(
                    "Dieses Fenster braucht OpenGL 2, und das gibt es hier gerade nicht. Das passiert oft über Remotedesktop oder ohne Grafiktreiber. Starte Desktop Cat direkt am PC neu, dann klappt es wieder. Kylie läuft solange weiter.",
                    "This window needs OpenGL 2, which isn’t available right now. That often happens over Remote Desktop or without a graphics driver. Restart Desktop Cat at the PC itself and it will work again. Kylie keeps walking meanwhile.",
                );
                MessageBoxW(None, &HSTRING::from(text), &HSTRING::from("Desktop Cat"), MB_ICONINFORMATION);
            });
        }
    }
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

/// Windows 11 look (#12): title bar follows the theme (dark flag + caption tinted like the
/// dialog background), rounded corners, Mica. Re-applied whenever the theme changes.
#[cfg(target_os = "windows")]
fn apply_win11_frame(hwnd: isize, p: &crate::theme::Palette) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_ROUND, DWMSBT_MAINWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
    };
    let h = HWND(hwnd as *mut _);
    let (r, g, b) = p.bg;
    let caption: u32 = r as u32 | (g as u32) << 8 | (b as u32) << 16; // COLORREF = 0x00BBGGRR
    let dark: i32 = p.dark as i32;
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

fn c32((r, g, b): crate::theme::Rgb) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Theme tokens. They used to be consts; now each call reads the active palette (two atomic
/// loads), so every dialog follows light/dark + accent without changing its call sites.
macro_rules! tokens {
    ($($name:ident => $field:ident),* $(,)?) => {$(
        #[allow(non_snake_case)]
        #[inline]
        pub fn $name() -> Color32 {
            c32(crate::theme::palette().$field)
        }
    )*};
}
tokens!(COL_BG => bg, COL_PANEL => panel, COL_ACCENT => accent, COL_TEXT => text, COL_MUTED => muted,
    COL_OK => ok, COL_WARN => warn, COL_ERR => err, COL_BORDER => border);

/// Accent used as *text* on panels: held to 4.5:1 (fills may use the 3:1 COL_ACCENT).
#[allow(non_snake_case)]
pub fn COL_ACCENT_TEXT() -> Color32 {
    let p = crate::theme::palette();
    c32(crate::theme::ensure_contrast(p.accent, p.panel, 4.5))
}

/// Ink for text on accent fills.
#[allow(non_snake_case)]
pub fn COL_ON_ACCENT() -> Color32 {
    c32(crate::theme::ON_ACCENT)
}

pub fn is_en() -> bool {
    crate::i18n::lang() == "en"
}

pub fn bi<'a>(de: &'a str, en: &'a str) -> &'a str {
    if is_en() { en } else { de }
}

pub fn status_badge(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    // Callers pass fixed badge backgrounds; keep the themed fg readable on them.
    // ponytail: fading (translucent) badges are left as passed — fixing premultiplied colours isn't worth it.
    let fg = if fg.a() == 255 {
        c32(crate::theme::ensure_contrast((fg.r(), fg.g(), fg.b()), (bg.r(), bg.g(), bg.b()), 4.5))
    } else {
        fg
    };
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(10))
        .stroke(Stroke::new(1.0, fg.gamma_multiply(0.55)))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(fg).strong().size(12.5));
        });
}

/// Fonts, spacing and text sizes: once per window (rebuilding fonts is expensive).
fn install_base_style(ctx: &egui::Context) {
    install_fallback_fonts(ctx);
    // ui.scale is ours; egui's own Ctrl +/- zoom would fight it.
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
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

/// "Gemütlich-Premium" visuals from the active palette; called again whenever the theme changes.
pub fn apply_cozy_theme(ctx: &egui::Context) {
    let p = crate::theme::palette();
    let accent = c32(p.accent);
    let mut visuals = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    visuals.window_fill = c32(p.bg);
    visuals.panel_fill = c32(p.bg);
    visuals.faint_bg_color = c32(crate::theme::mix(p.panel, p.bg, 0.5));
    visuals.extreme_bg_color = c32(p.input);
    visuals.code_bg_color = c32(p.input);
    visuals.override_text_color = None;
    visuals.hyperlink_color = accent;
    visuals.warn_fg_color = c32(p.warn);
    visuals.error_fg_color = c32(p.err);
    let r = CornerRadius::same(10);
    for w in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        w.corner_radius = r;
        w.fg_stroke = Stroke::new(1.0, c32(p.text));
    }
    visuals.widgets.noninteractive.bg_fill = c32(p.panel);
    visuals.widgets.noninteractive.weak_bg_fill = c32(p.panel);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, c32(p.border));
    visuals.widgets.inactive.bg_fill = c32(p.hover);
    visuals.widgets.inactive.weak_bg_fill = c32(p.hover);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, c32(p.border));
    // Hover "lift": a warmer fill, accent rim and a 1 px grow.
    visuals.widgets.hovered.bg_fill = c32(crate::theme::mix(p.hover, p.accent, 0.18));
    visuals.widgets.hovered.weak_bg_fill = c32(crate::theme::mix(p.hover, p.accent, 0.18));
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, accent.gamma_multiply(0.7));
    visuals.widgets.hovered.expansion = 1.0;
    // Pressed/focused: deeper accent tint. Text keeps the normal ink (focused checkbox labels sit
    // on the panel, not on this fill); the focus ring marks keyboard focus.
    let pressed = c32(crate::theme::mix(p.hover, p.accent, 0.35));
    visuals.widgets.active.bg_fill = pressed;
    visuals.widgets.active.weak_bg_fill = pressed;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5, accent);
    visuals.widgets.open.bg_fill = c32(p.hover);
    visuals.widgets.open.weak_bg_fill = c32(p.hover);
    // Selection.stroke also supplies the text colour in selectable rows.
    let selected = crate::theme::mix(p.panel, p.text, 0.15);
    visuals.selection.bg_fill = c32(selected);
    visuals.selection.stroke = Stroke::new(1.5, c32(crate::theme::ensure_contrast(p.text, selected, 4.5)));
    visuals.window_corner_radius = CornerRadius::same(crate::theme::RADIUS as u8);
    visuals.menu_corner_radius = CornerRadius::same(10);
    visuals.window_stroke = Stroke::new(1.0, c32(p.border));
    visuals.window_shadow.color = Color32::from_black_alpha(if p.dark { 90 } else { 40 });
    visuals.popup_shadow.color = Color32::from_black_alpha(if p.dark { 70 } else { 30 });
    visuals.striped = true;
    ctx.set_visuals(visuals);
    let reduced = crate::theme::reduced_motion();
    ctx.style_mut(|s| s.animation_time = if reduced { 0.0 } else { 0.12 });
}

/// 0→1 progress of a hover/selection animation; jumps when reduced motion is on.
pub fn motion(ctx: &egui::Context, id: egui::Id, on: bool, secs: f32) -> f32 {
    ctx.animate_bool_with_time(id, on, if crate::theme::reduced_motion() { 0.0 } else { secs })
}

/// Soft overshoot ("spring") easing for page entrances: 0→1, peaks slightly above 1.
pub fn ease_out_back(t: f32) -> f32 {
    let (c1, c3) = (1.2_f32, 2.2_f32);
    let u = t.clamp(0.0, 1.0) - 1.0;
    1.0 + c3 * u * u * u + c1 * u * u
}

fn ease_out_cubic(t: f64) -> f64 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Counts smoothly to `value` (money, XP, …) over ~0.6 s. Returns the exact value once settled
/// or when reduced motion is on, so callers can format it directly.
pub fn animated_number(ui: &egui::Ui, id: impl std::hash::Hash, value: f64) -> f64 {
    #[derive(Clone, Copy)]
    struct Anim {
        from: f64,
        to: f64,
        start: f64,
    }
    const SECS: f64 = 0.6;
    let ctx = ui.ctx();
    let id = egui::Id::new(("animated_number", id));
    let now = ctx.input(|i| i.time);
    let prev: Option<Anim> = ctx.data(|d| d.get_temp(id));
    let a = match prev {
        _ if crate::theme::reduced_motion() => Anim { from: value, to: value, start: now - SECS },
        None => Anim { from: value, to: value, start: now - SECS },
        Some(a) if a.to == value => a,
        Some(a) => {
            let shown = a.from + (a.to - a.from) * ease_out_cubic((now - a.start) / SECS);
            Anim { from: shown, to: value, start: now }
        }
    };
    ctx.data_mut(|d| d.insert_temp(id, a));
    let t = (now - a.start) / SECS;
    if t >= 1.0 {
        return value;
    }
    ctx.request_repaint();
    a.from + (a.to - a.from) * ease_out_cubic(t)
}

// egui has no shaping, so it would paint a joined emoji as its parts: 🐈‍⬛ as a
// cat plus a black square, 👍🏽 plus a skin swatch. For display only, keep the
// base emoji like the desktop renderer's fallback, and drop variation selectors.
// The original chat, clipboard and saved text stay intact.
fn dialog_text(text: &str) -> String {
    use crate::gfx::text::{is_modifier, is_selector};
    use unicode_segmentation::UnicodeSegmentation;
    text.graphemes(true)
        .flat_map(|g| {
            // Letters stay whole: Indic scripts use U+200D inside words.
            let joined = g.chars().any(is_modifier) && !g.starts_with(char::is_alphabetic);
            g.chars().filter(|&c| !is_selector(c)).take(if joined { 1 } else { usize::MAX })
        })
        .collect()
}

// Segoe UI Emoji gives U+FE0E/U+FE0F a 1.4 em advance. Zero it in our private
// copy, so labels that skip dialog_text don't show a gap after the emoji.
fn zero_selector_advance(bytes: &mut [u8]) {
    let Ok(face) = ttf_parser::Face::parse(bytes, 0) else { return };
    let metrics = face.tables().hhea.number_of_metrics;
    let ids: Vec<u16> = ['\u{fe0e}', '\u{fe0f}'].into_iter().filter_map(|c| face.glyph_index(c)).map(|g| g.0).collect();
    let tag = ttf_parser::Tag::from_bytes(b"hmtx");
    let Some(hmtx) = ttf_parser::RawFace::parse(bytes, 0).ok().and_then(|f| f.table_records.into_iter().find(|r| r.tag == tag)) else {
        return;
    };
    for id in ids.into_iter().filter(|&id| id < metrics) {
        let at = hmtx.offset as usize + 4 * id as usize;
        if let Some(advance) = bytes.get_mut(at..at + 2) {
            advance.fill(0);
        }
    }
}

/// Keep egui's regular typography, filling in missing arrows, symbols and pet icons.
fn install_fallback_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    for (name, file) in [("segoe_ui", "segoeui.ttf"), ("segoe_symbol", "seguisym.ttf"), ("segoe_emoji", "seguiemj.ttf")] {
        let Ok(mut bytes) = std::fs::read(std::path::Path::new(&dir).join("Fonts").join(file)) else {
            continue;
        };
        zero_selector_advance(&mut bytes);
        fonts
            .font_data
            .insert(name.into(), Arc::new(egui::FontData::from_owned(bytes)));
        for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts.families.entry(fam).or_default().push(name.into());
        }
    }
    ctx.set_fonts(fonts);
}

/// Sidebar entry: accent pill that slides in when selected, soft tint on hover. Focusable.
fn nav_item(ui: &mut egui::Ui, id: egui::Id, selected: bool, text: &str) -> bool {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), egui::Sense::hover());
    let resp = ui.interact(rect, id, egui::Sense::click());
    if resp.has_focus() {
        // We handle Up/Down ourselves; stop egui's own arrow focus-walk from stepping twice.
        let filter = egui::EventFilter { vertical_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(id, filter));
    }
    let p = crate::theme::palette();
    let ctx = ui.ctx();
    let sel_t = motion(ctx, id.with("sel"), selected, 0.22);
    let hov_t = motion(ctx, id.with("hov"), resp.hovered() || resp.has_focus(), 0.14);
    let painter = ui.painter();
    let fill = crate::theme::mix(p.panel, p.text, 0.05 * hov_t + 0.10 * sel_t);
    painter.rect_filled(rect, CornerRadius::same(12), c32(fill));
    if sel_t > 0.01 {
        let bar_h = 18.0 * sel_t;
        let bar = egui::Rect::from_center_size(egui::pos2(rect.left() + 5.0, rect.center().y), Vec2::new(4.0, bar_h));
        painter.rect_filled(bar, CornerRadius::same(2), COL_OK());
    }
    let col = c32(crate::theme::ensure_contrast(p.text, fill, 4.5));
    painter.text(
        egui::pos2(rect.left() + 16.0 + 3.0 * hov_t, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        egui::FontId::proportional(15.0),
        col,
    );
    ui.add_space(4.0);
    resp.clicked()
}

/// Accent focus ring around the keyboard-focused widget.
fn draw_focus_ring(ctx: &egui::Context) {
    let Some(id) = ctx.memory(|m| m.focused()) else { return };
    let Some(r) = ctx.read_response(id) else { return };
    // Clipped rect: a widget scrolled out of view must not get a ring over the header/sidebar.
    if !r.interact_rect.is_positive() {
        return;
    }
    ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("focus_ring"))).rect_stroke(
        r.interact_rect.expand(2.0),
        CornerRadius::same(10),
        Stroke::new(2.0, COL_ACCENT()),
        egui::StrokeKind::Outside,
    );
}

/// Pill-style tab button; returns true when clicked.
pub fn tab_pill(ui: &mut egui::Ui, selected: bool, text: &str) -> bool {
    let p = crate::theme::palette();
    let fill = if selected { crate::theme::mix(p.panel, p.text, 0.11) } else { p.panel };
    let fg = c32(crate::theme::ensure_contrast(p.text, fill, 4.5));
    let r = ui.add(egui::Button::new(RichText::new(text).color(fg).strong()).fill(c32(fill)).corner_radius(8.0));
    if selected {
        let edge = r.rect.shrink2(Vec2::new(8.0, 1.0));
        ui.painter().line_segment([edge.left_bottom(), edge.right_bottom()], Stroke::new(2.0, COL_OK()));
    }
    r.clicked()
}

/// Rounded card with a gentle hover lift (deeper shadow + warm accent rim).
pub fn section_card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    let id = ui.next_auto_id().with("card_lift");
    let p = crate::theme::palette();
    let mut prepared = egui::Frame::new()
        .fill(COL_PANEL())
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
        .stroke(Stroke::new(1.0, Color32::TRANSPARENT)) // same width as at the end, or every card drifts to the left
        .begin(ui);
    // Cards below each other share one right edge.
    if ui.layout().main_dir().is_vertical() {
        prepared.content_ui.set_min_width(prepared.content_ui.available_width());
    }
    add_contents(&mut prepared.content_ui);
    let outer = prepared.content_ui.min_rect().expand(14.0);
    let t = motion(ui.ctx(), id, ui.rect_contains_pointer(outer), 0.16);
    let border = c32(crate::theme::mix(p.border, p.accent, 0.45 * t));
    prepared.frame = prepared
        .frame
        .stroke(Stroke::new(1.0, border))
        .shadow(egui::Shadow {
            offset: [0, (1.0 + 3.0 * t) as i8],
            blur: (4.0 + 10.0 * t) as u8,
            spread: 0,
            color: Color32::from_black_alpha(((if p.dark { 40.0 } else { 14.0 }) * (1.0 + t)) as u8),
        });
    prepared.end(ui);
    ui.add_space(8.0);
}

pub fn accent_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).strong().color(COL_ON_ACCENT()))
            .fill(COL_ACCENT())
            .corner_radius(CornerRadius::same(10)),
    )
}

struct DialogHostApp {
    cfg: Config,
    store: Arc<MemoryStore>,
    seasons_only: bool,
    page: DialogPage,
    visible: bool,
    shutting_down: bool,
    cmd_rx: Receiver<DialogCmd>,
    act_tx: Sender<DialogAction>,
    preview: PreviewTexture,
    settings_state: settings::SettingsState,
    onboarding_state: onboarding::OnboardingState,
    tree_state: character_tree::CharacterTreeState,
    chat_state: chat::ChatState,
    vision: Option<VisionPreview>,
    life: life::LifeUi,
    day: day::DayUi,
    story: story_ui::StoryUi,
    hwnd: isize,
    opened_at: Option<std::time::Instant>,
    theme_gen: u32,
    zoom: f32,
    fit_on_open: bool,
    /// Focus ring only after keyboard use (like CSS :focus-visible).
    keyboard_nav: bool,
    #[cfg(target_os="windows")]
    pad: pad::Pad,
    /// When the current page appeared (egui time); None = set on the next frame.
    page_since: Option<f64>,
    /// Last frame a text field or popup had the keyboard: Esc belongs to them, not the window.
    keys_busy: bool,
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
            vision: None,
            life: life::LifeUi::new(),
            day: day::DayUi::default(),
            story: story_ui::StoryUi::new(),
            hwnd: 0,
            opened_at: None,
            theme_gen: u32::MAX,
            zoom: 0.0,
            fit_on_open: true,
            keyboard_nav: false,
            #[cfg(target_os="windows")]
            pad: Default::default(),
            page_since: None,
            keys_busy: false,
        }
    }

    /// Re-style egui + the window frame from the active palette.
    fn apply_theme(&mut self, ctx: &egui::Context) {
        self.theme_gen = crate::theme::generation();
        apply_cozy_theme(ctx);
        #[cfg(target_os = "windows")]
        if self.hwnd != 0 {
            apply_win11_frame(self.hwnd, &crate::theme::palette());
        }
    }

    fn switch_page(&mut self, ctx: &egui::Context, p: DialogPage) {
        self.page = p;
        self.reload_page_state();
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(page_spec(p).0.to_string()));
    }

    /// Hub pages reachable from the sidebar right now.
    fn hub_pages(&self) -> Vec<(DialogPage, &'static str, &'static str)> {
        HUB_PAGES
            .iter()
            .copied()
            .filter(|(p, _, _)| {
                !(self.seasons_only && matches!(p, DialogPage::Life | DialogPage::Day | DialogPage::CharacterTree | DialogPage::Friendship))
            })
            .collect()
    }

    fn reload_page_state(&mut self) {
        self.page_since = None;
        self.settings_state = settings::SettingsState::from_cfg(&self.cfg);
        self.onboarding_state = onboarding::OnboardingState::from_cfg(&self.cfg);
        self.tree_state = character_tree::CharacterTreeState::from_cfg(&self.cfg);
        // Opening the dialog counts as opening the post (waiting letters arrive).
        self.story.reopened();
        self.life.reopened();
        self.day.reopened();
    }

    fn fit_on_open(&mut self, ctx: &egui::Context) {
        if !self.fit_on_open {
            return;
        }
        let viewport = ctx.input(|i| i.viewport().clone());
        if viewport.maximized == Some(true) {
            self.fit_on_open = false;
            return;
        }
        let (Some(inner), Some(outer)) = (viewport.inner_rect, viewport.outer_rect) else { return };
        let requested = Vec2::from(page_spec(self.page).1);
        let mut size = requested;
        #[cfg(target_os = "windows")]
        if let Some(work) = work_area(self.hwnd, ctx.pixels_per_point()) {
            let frame = (outer.size() - inner.size()).max(Vec2::ZERO);
            let (pos, fitted) = fit_window(work, outer, frame, requested);
            size = fitted;
            if pos != outer.min {
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
            }
        }
        if inner.size() != size {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        }
        self.fit_on_open = false;
    }
}

impl eframe::App for DialogHostApp {
    #[cfg(target_os="windows")]
    fn raw_input_hook(&mut self,ctx:&egui::Context,raw:&mut egui::RawInput){
        self.pad.poll(ctx,raw,self.visible && self.cfg.get_bool("controller.enabled",false));
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4] // panels paint the background; transparent clear lets Mica through
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Intercept OS window close button so winit's EventLoop is never destroyed/recreated
        if !self.shutting_down && ctx.input(|i| i.viewport().close_requested()) {
            self.vision = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            // Open comes through a channel and can overtake the WM_CLOSE meant for the page before it.
            // ponytail: nobody closes a page on purpose this soon after it appeared.
            if self.opened_at.is_none_or(|t| t.elapsed() > Duration::from_millis(300)) {
                self.visible = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
        }

        while let Ok(cmd) = self.cmd_rx.try_recv() {
            match cmd {
                DialogCmd::ProfileChanged => {
                    self.vision = None;
                    self.story = story_ui::StoryUi::new();
                    self.chat_state = chat::ChatState::new();
                    self.reload_page_state();
                }
                DialogCmd::Open(p) => {
                    self.vision = None;
                    self.page = p;
                    self.reload_page_state();
                    self.opened_at = Some(std::time::Instant::now());
                    self.visible = true;
                    let (title, _) = page_spec(p);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.to_string()));
                    self.fit_on_open = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                DialogCmd::VisionPreview(title, image) => {
                    if self.visible && self.page == DialogPage::Chat && self.store.mode_revision() == image.revision {
                        self.vision = VisionPreview::new(ctx, title, image);
                    }
                }
                DialogCmd::PostTab => self.life.go_post(),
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

        // Hidden: no more frames until DialogHost::open shows the window again.
        if !self.visible {
            return;
        }
        // Commands wake us via DialogHost::send; animations request their own frames.
        // ponytail: 1 s heartbeat so live sim numbers (money, needs, market) refresh without input.
        ctx.request_repaint_after(Duration::from_secs(1));

        crate::theme::sync(&self.cfg);
        if crate::theme::generation() != self.theme_gen {
            self.apply_theme(ctx);
        }
        let zoom = (self.cfg.get_f64("ui.scale", 1.0) as f32).clamp(0.9, 2.0);
        if zoom != self.zoom {
            self.zoom = zoom;
            ctx.set_zoom_factor(zoom);
        }
        self.fit_on_open(ctx);
        self.draw(ctx);
    }
}

impl DialogHostApp {
    fn draw(&mut self, ctx: &egui::Context) {
        ctx.input(|i| {
            if i.pointer.any_pressed() {
                self.keyboard_nav = false;
            }
            if i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Tab | egui::Key::ArrowUp | egui::Key::ArrowDown, pressed: true, .. })) {
                self.keyboard_nav = true;
            }
        });

        let mut actions = Vec::new();
        let mut close_now = false;

        let is_hub = HUB_PAGES.iter().any(|(p, _, _)| *p == self.page)
            && !(self.page == DialogPage::Life && self.life.in_scene());
        let size = ctx.screen_rect().size();
        let compact = size.x < 760.0 || size.y < 380.0;
        if is_hub && !compact {
            let pages = self.hub_pages();
            let mut switch_to = None;
            egui::SidePanel::left("hub_nav")
                .resizable(false)
                .exact_width(184.0)
                .frame(egui::Frame::new().fill(bg_fill(COL_PANEL())).inner_margin(Margin::same(12)))
                .show(ctx, |ui| {
                    ui.add_space(6.0);
                    ui.label(RichText::new("🐾 Desktop Cat").color(COL_ACCENT_TEXT()).strong().size(17.0));
                    ui.add_space(12.0);
                    let ids: Vec<egui::Id> = pages.iter().map(|(p, _, _)| egui::Id::new(("hub_nav_item", *p as u8))).collect();
                    let focused = ctx.memory(|m| m.focused()).and_then(|f| ids.iter().position(|i| *i == f));
                    // Arrow keys move through the sidebar while one of its items has focus.
                    if let Some(i) = focused {
                        let step = ctx.input_mut(|inp| {
                            if inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) { 1 }
                            else if inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) { -1 }
                            else { 0 }
                        });
                        if step != 0 {
                            let j = (i as i32 + step).rem_euclid(pages.len() as i32) as usize;
                            ctx.memory_mut(|m| m.request_focus(ids[j]));
                            switch_to = Some(pages[j].0);
                        }
                    }
                    for (k, (p, de, en)) in pages.iter().enumerate() {
                        if nav_item(ui, ids[k], *p == self.page, bi(de, en)) && *p != self.page {
                            switch_to = Some(*p);
                        }
                    }
                });
            if let Some(p) = switch_to {
                self.switch_page(ctx, p);
            }
        }

        // Animations (#13): each page fades in and glides up with a soft spring when opened or switched.
        // (animate_bool returns the target on a fresh id, so time it ourselves.)
        let now = ctx.input(|i| i.time);
        let since = *self.page_since.get_or_insert(now);
        let t = if crate::theme::reduced_motion() { 1.0 } else { ((now - since) / 0.32).min(1.0) as f32 };
        if t < 1.0 {
            ctx.request_repaint();
        }
        let slide = (1.0 - ease_out_back(t)) * 14.0;
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(bg_fill(COL_BG())).inner_margin(Margin::same(if compact { 8 } else { 16 })))
            .show(ctx, |ui| {
                ui.set_opacity((t * 1.6).min(1.0));
                if slide > 0.0 {
                    ui.add_space(slide);
                }
                if compact {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                    ui.spacing_mut().button_padding = Vec2::new(8.0, 5.0);
                    ui.spacing_mut().slider_width = (ui.available_width() * 0.42).min(160.0);
                    if is_hub {
                        let pages = self.hub_pages();
                        let mut page = self.page;
                        let title = pages.iter().find(|(p, _, _)| *p == page).map(|(_, de, en)| bi(de, en)).unwrap_or_default();
                        egui::ComboBox::from_id_salt("hub_nav_compact").selected_text(title).width(ui.available_width().min(180.0))
                            .height((ui.available_height() - 48.0).max(64.0)).show_ui(ui, |ui| {
                                for (p, de, en) in pages {
                                    ui.selectable_value(&mut page, p, bi(de, en));
                                }
                            });
                        if page != self.page {
                            self.switch_page(ctx, page);
                        }
                    }
                }
                match self.page {
                    DialogPage::Life => {
                        self.life.show(ui, &self.cfg, &self.store, &self.act_tx);
                        if let Some(page) = self.life.open_page.take() {
                            self.switch_page(ctx, page);
                        }
                    }
                    DialogPage::Day => self.day.show(ui, &self.cfg, &self.store, &mut actions),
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
                        if onboarding::ui(
                            ui,
                            &self.cfg,
                            &mut self.onboarding_state,
                            &mut self.preview,
                            &mut actions,
                            &mut close_now,
                        ) && !self.seasons_only {
                            self.life.welcome(&self.cfg, &self.store);
                            self.switch_page(ctx, DialogPage::Life);
                            self.fit_on_open = true;
                        }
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
                        season_hub::ui(ui, &self.cfg, self.seasons_only, &mut actions, &self.store, Some(&mut self.story));
                    }
                    DialogPage::Snooze => {
                        egui::ScrollArea::vertical().id_salt("snooze").show(ui, |ui| snooze::ui(ui, &mut actions, &mut close_now));
                    }
                    DialogPage::Chat => {
                        if let Some(preview) = &mut self.vision {
                            if self.store.mode_revision() != preview.image.revision {
                                self.vision = None;
                            } else if let Some(approve) = preview.show(ui) {
                                if approve {
                                    actions.push(DialogAction::VisionApproved(preview.image.clone()));
                                }
                                self.vision = None;
                            }
                            return;
                        }
                        let name = self.cfg.get_str("pet.name", "Kylie");
                        chat::ui(ui, ctx, &self.cfg, &self.store, &name, &mut self.chat_state, &mut actions);
                    }
                }
            });

        // Shell keys run after the page so a page's own handling wins
        // (the Leben page uses Ctrl+Tab for its inner tabs).
        if is_hub {
            let pages = self.hub_pages();
            let step = ctx.input_mut(|i| {
                if i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::Tab) { -1 }
                else if i.consume_key(egui::Modifiers::CTRL, egui::Key::Tab) { 1 }
                else { 0 }
            });
            if let (true, Some(i)) = (step != 0, pages.iter().position(|(p, _, _)| *p == self.page)) {
                let j = (i as i32 + step).rem_euclid(pages.len() as i32) as usize;
                self.switch_page(ctx, pages[j].0);
            }
        }
        if !self.keys_busy && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            close_now = true;
        }
        self.keys_busy = ctx.wants_keyboard_input() || ctx.memory(|m| m.any_popup_open());
        if self.keyboard_nav {
            draw_focus_ring(ctx);
        }

        for a in actions {
            let _ = self.act_tx.send(a);
        }

        if close_now {
            self.vision = None;
            self.visible = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    }
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;

    #[test]
    fn vision_preview_requires_approval() {
        assert!(crate::local_llm::capture_active_window(Default::default()).is_none());
        let ctx = egui::Context::default();
        let store = Arc::new(crate::game::test_store("vision_preview"));
        let cfg = Config::load(store.path.with_file_name("config.json"));
        let (tx, actions) = mpsc::channel();
        let mut app = DialogHostApp::new(cfg, store.clone(), false, DialogPage::Chat, mpsc::channel().1, tx);
        let mut jpeg = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(128, 80).write_to(&mut jpeg, image::ImageFormat::Jpeg).unwrap();
        let image = VisionApproval { revision: store.mode_revision(), jpeg: jpeg.into_inner().into() };
        let preview = || VisionPreview::new(&ctx, "Sample window".into(), image.clone()).unwrap();
        let frame = |app: &mut DialogHostApp, events| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(480.0, 640.0))),
                events, ..Default::default()
            };
            ctx.run(input, |ctx| app.draw(ctx))
        };
        for approve in [false, true] {
            app.vision = Some(preview());
            frame(&mut app, vec![]);
            let output = frame(&mut app, vec![]);
            let pos = |text: &str| output.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == text => Some(t.pos + t.galley.size() * 0.5),
                _ => None,
            }).unwrap_or_else(|| panic!("missing {text}"));
            pos("Sample window");
            let pos = pos(if approve { bi("Bild lokal analysieren", "Analyse image locally") } else { bi("Abbrechen", "Cancel") });
            for pressed in [true, false] {
                assert!(actions.try_recv().is_err());
                frame(&mut app, vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                    pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default(),
                }]);
            }
            assert!(app.vision.is_none());
            if approve {
                let DialogAction::VisionApproved(sent) = actions.try_recv().unwrap() else { panic!("no approval") };
                assert!(Arc::ptr_eq(&sent.jpeg, &image.jpeg));
                assert_eq!(sent.revision, store.mode_revision());
            }
            assert!(actions.try_recv().is_err());
        }
        app.vision = Some(preview());
        store.finish_mode_switch();
        frame(&mut app, vec![]);
        assert!(app.vision.is_none() && actions.try_recv().is_err());
    }

    /// winit allows one EventLoop per process: a dead dialog thread must not be respawned.
    #[test]
    fn dead_dialog_thread_is_not_respawned() {
        let store = Arc::new(crate::game::test_store("dialog_dead_thread"));
        let cfg = Config::load(store.path.with_file_name("config.json"));
        let mut host = DialogHost::new(cfg, store, false);
        host.cmd_tx = Some(mpsc::channel().0); // receiver gone = thread ended
        host.open(DialogPage::Settings);
        assert!(host.thread.is_none());
    }

    /// The first-start benchmark holds the llama start lock for minutes: page state and the
    /// first Life/Settings frames must not wait for it.
    #[test]
    fn dialog_pages_ignore_benchmark_lock() {
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let (held_tx, held_rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _held = crate::local_llm::global_qwen_manager().start_lock.lock().unwrap_or_else(|e| e.into_inner());
            let _ = held_tx.send(());
            let _ = release_rx.recv_timeout(Duration::from_secs(30));
        });
        held_rx.recv().unwrap();
        let (done_tx, done_rx) = mpsc::channel();
        std::thread::spawn(move || {
            let store = Arc::new(crate::game::test_store("dialog_bench_lock"));
            let cfg = Config::load(store.path.with_file_name("config.json"));
            let mut app = DialogHostApp::new(cfg, store, false, DialogPage::Onboarding, mpsc::channel().1, mpsc::channel().0);
            let ctx = egui::Context::default();
            for page in [DialogPage::Life, DialogPage::Settings] {
                app.page = page;
                app.reload_page_state();
                for _ in 0..3 {
                    let _ = ctx.run(Default::default(), |ctx| app.draw(ctx));
                }
            }
            let _ = done_tx.send(());
        });
        let done = done_rx.recv_timeout(Duration::from_secs(20)).is_ok();
        drop(release_tx);
        assert!(done, "dialog pages blocked while the benchmark held the start lock");
    }

    #[test]
    fn dialog_emoji_keep_one_snowflake_and_no_selector_gap() {
        assert_eq!(dialog_text("❄️ Ball erst 24% ☃︎ 🐈‍⬛"), "❄ Ball erst 24% ☃ 🐈");
        assert_eq!(dialog_text("👍🏽 👩‍💻 🧙‍♀️ 1️⃣ é क्\u{200d}ष"), "👍 👩 🧙 1 é क्\u{200d}ष");
        let ctx = egui::Context::default();
        install_fallback_fonts(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        let font = egui::FontId::proportional(15.0);
        assert!(ctx.fonts(|f| f.has_glyphs(&font, "❄☃🐱🐶🐾🍪")));
    }

    #[test]
    fn every_source_emoji_has_a_dialog_glyph_and_selectors_take_no_space() {
        let ctx = egui::Context::default();
        install_fallback_fonts(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        let font = egui::FontId::proportional(15.0);
        let missing: Vec<_> = crate::gfx::text::source_emoji()
            .into_iter()
            .filter(|c| !ctx.fonts(|f| f.has_glyphs(&font, &dialog_text(c))))
            .collect();
        assert!(missing.is_empty(), "{missing:?}");
        let width = |s: &str| ctx.fonts(|f| f.layout_no_wrap(s.into(), font.clone(), Color32::WHITE).size().x);
        assert_eq!(width("⚙️ System"), width("⚙ System"));
    }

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

    #[test]
    fn spring_easing_and_counter_settle() {
        assert!(ease_out_back(0.0).abs() < 1e-6);
        assert!((ease_out_back(1.0) - 1.0).abs() < 1e-6);
        assert!((0..=20).map(|i| ease_out_back(i as f32 / 20.0)).fold(0.0, f32::max) > 1.0, "spring should overshoot a little");

        let ctx = egui::Context::default();
        let frame = |t: f64, v: f64| {
            let mut out = 0.0;
            let input = egui::RawInput { time: Some(t), ..Default::default() };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    apply_cozy_theme(ui.ctx());
                    section_card(ui, |ui| { ui.label("x"); });
                    nav_item(ui, egui::Id::new("n"), true, "Seite");
                    out = animated_number(ui, "money", v);
                });
            });
            out
        };
        assert_eq!(frame(0.0, 10.0), 10.0, "first value shows immediately");
        frame(0.1, 1_000_000_123.0);
        let mid = frame(0.3, 1_000_000_123.0);
        assert!(mid > 10.0 && mid < 1_000_000_123.0, "counts up: {mid}");
        assert_eq!(frame(5.0, 1_000_000_123.0), 1_000_000_123.0, "settles on the exact f64");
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
                )).color(COL_ACCENT_TEXT()).size(12.0));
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
