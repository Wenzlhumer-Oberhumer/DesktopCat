use super::items::{Item, Page, State, Target};
use super::{paint, tray::MenuCmd, Config, PetWindow, SeasonWorldConfig};
use crate::gfx::layered_window::{monitor_for_point, CursorShape, LayeredWindow, MonitorRect, WinEvent, WinEventKind};
use crate::sprites::render_icon;
use std::time::Instant;
use tiny_skia::Pixmap;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub(super) enum Selection { Run(MenuCmd), Dismiss }

pub(in crate::app) struct Popup {
    win: LayeredWindow,
    state: State,
    page: Page,
    rows: Vec<Item>,
    title: &'static str,
    portrait: Pixmap,
    origin: (i32,i32),
    scale: f32,
    focus: Option<Target>,
    base: Pixmap,
    frame: Pixmap,
    transition: Option<Instant>,
}

/// The monitor's real Windows scaling (125 %, 150 % …), like the native menu used.
fn system_dpi(point: (i32, i32)) -> f32 {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONEAREST};
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    let (mut x, mut y) = (96u32, 96u32);
    unsafe {
        let mon = MonitorFromPoint(POINT { x: point.0, y: point.1 }, MONITOR_DEFAULTTONEAREST);
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    }
    x as f32 / 96.0
}

fn position(point: (i32,i32), monitor: MonitorRect, height: f32) -> ((i32,i32), f32) {
    let (left, top, width, available) = monitor.work;
    let scale = monitor.dpi_scale().max(system_dpi(point)).min(width as f32 / paint::WIDTH).min(available as f32 / height);
    let w = (paint::WIDTH * scale).ceil() as i32;
    let h = (height * scale).ceil() as i32;
    let x = if point.0 + w <= left + width {point.0} else {point.0 - w};
    let y = if point.1 - h >= top {point.1 - h} else {point.1};
    ((x.clamp(left,left+(width-w).max(0)),y.clamp(top,top+(available-h).max(0))),scale)
}

fn step(rows: &[Item], current: Option<Target>, up: bool) -> Target {
    let count = rows.len();
    let index = rows.iter().position(|r| Some(r.target) == current);
    let next = match index {
        Some(i) if up => (i + count - 1) % count,
        Some(i) => (i+1) % count,
        None if up => count-1,
        None => 0,
    };
    rows[next].target
}

impl Popup {
    pub(super) fn open(point: (i32,i32), seasons_only: bool, pet:&PetWindow, cfg:&Config, news: bool) -> Self {
        let state = State {
            seasons_only,
            sleeping: pet.physics.sleep_override,
            ghost: pet.ghost_mode,
            bed: cfg.get_bool("furniture.bed_visible",true),
            world: SeasonWorldConfig::from_config_value(&cfg.snapshot()),
            hidden: crate::game::hidden_until(cfg) > 0.0,
            indoors: crate::windows::house::indoors(cfg),
            news,
        };
        let page = state.root();
        let rows = state.rows(page);
        let title = if seasons_only {"Desktop Seasons"} else {"Desktop Cat"};
        let portrait = render_icon(88,if seasons_only {"animal_penguin"} else {&pet.character_id});
        let (origin, scale) = position(point, monitor_for_point(point.0,point.1), paint::height(rows.len()));
        let base = paint::draw(&rows,title,&portrait,true,scale);
        let win = LayeredWindow::new(title,true,false,false);
        let mut menu = Self {
            state, page, rows, title, portrait, origin, scale,
            win, focus: None, frame: base.clone(), base, transition: Some(Instant::now()),
        };
        menu.present();
        menu.win.show();
        menu.win.force_foreground();
        menu
    }

    fn visit(&mut self, page: Page) {
        let parent = match page {
            Page::Home => page,
            Page::Themes | Page::Effects => Page::World,
            Page::Snow => Page::Effects,
            _ => self.state.root(),
        };
        self.title = if page == self.state.root() {
            if self.state.seasons_only {"Desktop Seasons"} else {"Desktop Cat"}
        } else {
            self.state.rows(parent).iter().find(|r| r.target == Target::Go(page)).unwrap().label
        };
        self.page = page;
        self.rows = self.state.rows(page);
        self.base = paint::draw(&self.rows,self.title,&self.portrait,page==self.state.root(),self.scale);
        self.frame = self.base.clone();
        self.focus = None;
        self.transition = Some(Instant::now());
    }

    fn present(&mut self) {
        let Some(start) = self.transition else { return };
        let t = if crate::theme::reduced_motion() {1.0} else {(start.elapsed().as_secs_f32()/0.16).min(1.0)};
        let ease = (1.0-t).powi(3);
        let (x,y) = self.origin;
        self.win.present(&self.frame,x,y-(6.0*ease*self.scale).round() as i32,1.0-0.8*ease);
        if t>=1.0 { self.transition=None; }
    }

    fn set_focus(&mut self, focus: Option<Target>) {
        if self.focus == focus {return}
        self.focus = focus;
        self.frame.data_mut().copy_from_slice(self.base.data());
        if let Some(target) = focus {
            paint::highlight(&mut self.frame,&self.rows,target,self.scale);
        }
        self.win.set_cursor(if focus.is_some(){CursorShape::Hand}else{CursorShape::Arrow});
        if self.transition.is_none() {
            self.win.present(&self.frame,self.origin.0,self.origin.1,1.0);
        }
    }

    pub(super) fn tick(&mut self, events: &[WinEvent]) -> Option<Selection> {
        use WinEventKind::*;
        for ev in events {
            if ev.hwnd != self.win.id() {
                if matches!(ev.kind, LeftDown{..} | RightUp{..}) { return Some(Selection::Dismiss) }
                continue;
            }
            let root = self.page == self.state.root();
            let hit = |x:i32,y:i32| paint::hit(&self.rows,x as f32/self.scale,y as f32/self.scale,root);
            let action = match ev.kind {
                KillFocus | CloseRequested => Some(Target::Close),
                RightUp{..} => Some(Target::Back),
                LeftUp{x,y,..} => hit(x,y),
                MouseMove{x,y,..} => { self.set_focus(hit(x,y)); None }
                MouseLeave => {self.set_focus(None); None }
                KeyDown{vk,shift,..} => match VIRTUAL_KEY(vk) {
                    VK_ESCAPE => Some(Target::Close),
                    VK_LEFT | VK_BACK => Some(Target::Back),
                    VK_RETURN | VK_SPACE => self.focus,
                    VK_RIGHT => self.focus.filter(|t| matches!(t,Target::Go(_))),
                    VK_UP | VK_DOWN | VK_TAB => {
                        let up = vk==VK_UP.0 || (vk==VK_TAB.0 && shift);
                        self.set_focus(Some(step(&self.rows,self.focus,up)));
                        None
                    }
                    _ => None,
                }
                _ => None,
            };
            match action {
                Some(Target::Run(cmd)) => return Some(Selection::Run(cmd)),
                Some(Target::Close) => return Some(Selection::Dismiss),
                Some(Target::Back) if root => return Some(Selection::Dismiss),
                Some(Target::Back) => self.visit(match self.page {
                    Page::Themes | Page::Effects => Page::World,
                    Page::Snow => Page::Effects,
                    _ => self.state.root(),
                }),
                Some(Target::Go(page)) => self.visit(page),
                None => {}
            }
        }
        self.present();
        None
    }
}
