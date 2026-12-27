//! A picture on the desktop itself (8.0): one click-through window whose drawing runs on its own
//! thread, on the graphics card where there is one. The village and the yearly review play on it.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::Arc;
use std::time::Instant;

use tiny_skia::Pixmap;

use crate::gfx::d2d::GpuTarget;
use crate::gfx::layered_window::{LayeredWindow, Presenter};
use crate::gfx::Canvas;

pub type Rect = (i32, i32, i32, i32);
pub type Draw = Box<dyn FnOnce(&mut Canvas) + Send>;

pub struct Stage {
    title: &'static str,
    topmost: bool,
    show: Option<Show>,
    last: Option<Instant>,
}

struct Show {
    win: LayeredWindow,
    gpu: bool,
    tx: SyncSender<(Rect, Draw)>,
    /// What one picture costs, in tenths of a millisecond.
    cost: Arc<AtomicU32>,
}

fn worker(mut out: Presenter, gpu: bool, cost: Arc<AtomicU32>) -> SyncSender<(Rect, Draw)> {
    let (tx, rx) = sync_channel::<(Rect, Draw)>(1);
    std::thread::spawn(move || {
        let mut target: Option<GpuTarget> = None;
        let mut pm: Option<Pixmap> = None;
        while let Ok(((x, y, w, h), draw)) = rx.recv() {
            let t0 = Instant::now();
            if gpu {
                if target.is_none() {
                    target = GpuTarget::new(out.hwnd(), w as u32, h as u32);
                }
                if !target.as_mut().is_some_and(|t| out.present_gpu(t, w, h, x, y, draw)) {
                    crate::season_world::overlay::fail_gpu("stage");
                    return; // `frame` puts up a CPU window instead
                }
            } else {
                if pm.as_ref().is_none_or(|p| (p.width(), p.height()) != (w as u32, h as u32)) {
                    pm = Pixmap::new(w as u32, h as u32);
                }
                let Some(p) = pm.as_mut() else { continue };
                p.fill(tiny_skia::Color::TRANSPARENT);
                draw(&mut Canvas::new(p));
                out.present(p, x, y, 1.0);
            }
            let now = (t0.elapsed().as_secs_f32() * 10_000.0) as u32;
            cost.store((cost.load(Ordering::Relaxed) * 7 + now) / 8, Ordering::Relaxed);
        }
    });
    tx
}

impl Stage {
    pub const fn new(title: &'static str, topmost: bool) -> Self {
        Self { title, topmost, show: None, last: None }
    }

    /// Time for the next picture? Without a graphics card a picture may use about a quarter of one core.
    pub fn due(&self, fps: f32) -> bool {
        let fps = fps * crate::power::share();
        let fps = match &self.show {
            Some(s) if !s.gpu => fps.min(2500.0 / s.cost.load(Ordering::Relaxed).max(1) as f32).max(1.5),
            _ => fps,
        };
        self.last.is_none_or(|t| t.elapsed().as_secs_f32() >= 0.95 / fps)
    }

    /// Hands a picture over for `rect`; skipped while the last one is still being drawn.
    pub fn frame(&mut self, rect: Rect, draw: Draw) {
        if rect.2 < 1 || rect.3 < 1 {
            return;
        }
        let gpu = crate::gfx::gpu_wanted();
        if self.show.as_ref().is_some_and(|s| s.gpu != gpu) {
            self.show = None;
        }
        let s = self.show.get_or_insert_with(|| {
            let win = if gpu { LayeredWindow::new_composited(self.title, self.topmost) } else { LayeredWindow::new(self.title, self.topmost, true, true) };
            let cost = Arc::new(AtomicU32::new(0));
            Show { gpu, tx: worker(win.presenter(), gpu, cost.clone()), win, cost }
        });
        self.last = Some(Instant::now());
        if s.tx.try_send((rect, draw)).is_ok() {
            s.win.show();
        }
    }

    pub fn win(&self) -> Option<&LayeredWindow> {
        self.show.as_ref().map(|s| &s.win)
    }

    /// Average cost of a picture in milliseconds.
    pub fn cost(&self) -> f32 {
        self.show.as_ref().map_or(0.0, |s| s.cost.load(Ordering::Relaxed) as f32 / 10.0)
    }

    /// Gone, with its window, thread and graphics memory.
    pub fn close(&mut self) {
        self.show = None;
        self.last = None;
    }
}
