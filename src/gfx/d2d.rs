//! GPU rendering (#17): a Direct2D hardware render target bound to the layered window's
//! DIB. `Canvas` routes every path draw here when created with `Canvas::new_gpu`, so the
//! season overlay's drawing code stays the same while the GPU rasterizes it.

#![cfg(target_os = "windows")]

use tiny_skia::{Color, Path, PathSegment, Transform};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED,
    D2D1_FIGURE_END_OPEN, D2D1_FILL_MODE_WINDING, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateDevice, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_ELLIPSE, ID2D1DeviceContext, D2D1_ROUNDED_RECT, ID2D1Brush, ID2D1Factory, ID2D1GradientStopCollection, ID2D1SolidColorBrush, ID2D1StrokeStyle,
    D2D1_CAP_STYLE_ROUND, D2D1_CAP_STYLE_SQUARE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_GAMMA_2_2, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_LINE_JOIN_BEVEL,
    D2D1_LINE_JOIN_ROUND, D2D1_QUADRATIC_BEZIER_SEGMENT, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES,
    D2D1_STROKE_STYLE_PROPERTIES, D2D1_DASH_STYLE_SOLID,
};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION};
use windows::Win32::Graphics::DirectComposition::{DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, IDXGIDevice, IDXGIFactory2, IDXGISurface, IDXGISwapChain1, DXGI_CREATE_FACTORY_FLAGS, DXGI_PRESENT,
    DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::core::Interface;

use super::{Brush, Pen};

pub struct GpuTarget {
    factory: ID2D1Factory,
    rt: ID2D1DeviceContext,
    swap: IDXGISwapChain1,
    size: (u32, u32),
    // Kept alive: dropping them detaches the swapchain from the window.
    _dcomp: (IDCompositionDevice, IDCompositionTarget, IDCompositionVisual),
    solid: ID2D1SolidColorBrush,
    round: ID2D1StrokeStyle,
    square: ID2D1StrokeStyle,
    /// Gradient stop collections are GPU resources: create once per distinct stop list.
    /// ponytail: unbounded cache; overlay uses a few dozen fixed gradients (alpha-animated ones add entries — cap if it grows).
    stops_cache: std::cell::RefCell<std::collections::HashMap<Vec<(u32, u32)>, ID2D1GradientStopCollection>>,
}

fn col(c: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c.red(), g: c.green(), b: c.blue(), a: c.alpha() }
}

fn pt(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}

fn matrix(t: Transform) -> Matrix3x2 {
    Matrix3x2 { M11: t.sx, M12: t.ky, M21: t.kx, M22: t.sy, M31: t.tx, M32: t.ty }
}

/// Cheap one-time check whether a hardware D3D11 device exists (decides the overlay window kind).
pub fn hardware_available() -> bool {
    static OK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OK.get_or_init(|| create_d3d().is_some())
}

fn create_d3d() -> Option<ID3D11Device> {
    let mut dev = None;
    unsafe {
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut dev),
            None,
            None,
        )
        .ok()?;
    }
    dev
}

impl GpuTarget {
    /// D3D11 → DXGI composition swapchain → DirectComposition visual on `hwnd`
    /// (a WS_EX_NOREDIRECTIONBITMAP window). The frame never leaves the GPU.
    pub fn new(hwnd: HWND, w: u32, h: u32) -> Option<Self> {
        let (w, h) = (w.max(1), h.max(1));
        if std::env::var("DESKTOPCAT_GPU_FAIL").is_ok() {
            return None; // test hook for the CPU fallback
        }
        unsafe {
            let d3d = create_d3d()?;
            let dxgi: IDXGIDevice = d3d.cast().ok()?;
            let d2d_dev = D2D1CreateDevice(&dxgi, None).ok()?;
            let rt = d2d_dev.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE).ok()?;
            let factory = rt.GetFactory().ok()?;
            let dxgi_factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).ok()?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: w,
                Height: h,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            };
            let swap = dxgi_factory.CreateSwapChainForComposition(&d3d, &desc, None).ok()?;
            let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi).ok()?;
            let target = dcomp.CreateTargetForHwnd(hwnd, true).ok()?;
            let visual = dcomp.CreateVisual().ok()?;
            visual.SetContent(&swap).ok()?;
            target.SetRoot(&visual).ok()?;
            dcomp.Commit().ok()?;
            let solid = rt.CreateSolidColorBrush(&col(Color::WHITE), None).ok()?;
            let stroke = |cap, join| D2D1_STROKE_STYLE_PROPERTIES {
                startCap: cap,
                endCap: cap,
                dashCap: cap,
                lineJoin: join,
                miterLimit: 10.0,
                dashStyle: D2D1_DASH_STYLE_SOLID,
                dashOffset: 0.0,
            };
            let round = factory.CreateStrokeStyle(&stroke(D2D1_CAP_STYLE_ROUND, D2D1_LINE_JOIN_ROUND), None).ok()?;
            let square = factory.CreateStrokeStyle(&stroke(D2D1_CAP_STYLE_SQUARE, D2D1_LINE_JOIN_BEVEL), None).ok()?;
            Some(Self {
                factory,
                rt,
                swap,
                size: (w, h),
                _dcomp: (dcomp, target, visual),
                solid,
                round,
                square,
                stops_cache: Default::default(),
            })
        }
    }

    /// Clears the back buffer, runs `draw`, presents. False = GPU failure (e.g. device lost).
    pub fn frame(&mut self, w: u32, h: u32, draw: impl FnOnce(&GpuTarget)) -> bool {
        let (w, h) = (w.max(1), h.max(1));
        unsafe {
            if self.size != (w, h) {
                self.rt.SetTarget(None);
                if self.swap.ResizeBuffers(0, w, h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SWAP_CHAIN_FLAG(0)).is_err() {
                    return false;
                }
                self.size = (w, h);
            }
            let Ok(surface) = self.swap.GetBuffer::<IDXGISurface>(0) else { return false };
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let Ok(bmp) = self.rt.CreateBitmapFromDxgiSurface(&surface, Some(&props)) else { return false };
            self.rt.SetTarget(&bmp);
            self.rt.BeginDraw();
            self.rt.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));
            draw(self);
            let ok = self.rt.EndDraw(None, None).is_ok();
            self.rt.SetTarget(None);
            ok && self.swap.Present(1, DXGI_PRESENT(0)).is_ok()
        }
    }

    pub fn draw_path(&self, path: &Path, brush: Option<&Brush>, pen: Option<Pen>, xf: Transform) {
        unsafe {
            let Ok(geo) = self.factory.CreatePathGeometry() else { return };
            let Ok(sink) = geo.Open() else { return };
            sink.SetFillMode(D2D1_FILL_MODE_WINDING);
            let mut open = false;
            for seg in path.segments() {
                match seg {
                    PathSegment::MoveTo(p) => {
                        if open {
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        }
                        sink.BeginFigure(pt(p.x, p.y), D2D1_FIGURE_BEGIN_FILLED);
                        open = true;
                    }
                    PathSegment::LineTo(p) => sink.AddLine(pt(p.x, p.y)),
                    PathSegment::QuadTo(c, p) => sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                        point1: pt(c.x, c.y),
                        point2: pt(p.x, p.y),
                    }),
                    PathSegment::CubicTo(c1, c2, p) => sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: pt(c1.x, c1.y),
                        point2: pt(c2.x, c2.y),
                        point3: pt(p.x, p.y),
                    }),
                    PathSegment::Close => {
                        if open {
                            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                            open = false;
                        }
                    }
                }
            }
            if open {
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            if sink.Close().is_err() {
                return;
            }
            self.rt.SetTransform(&matrix(xf));
            if let Some(b) = brush {
                if let Some(br) = self.brush(b) {
                    self.rt.FillGeometry(&geo, &br, None);
                }
            }
            if let Some(p) = pen {
                self.solid.SetColor(&col(p.color));
                let style = if p.round { &self.round } else { &self.square };
                self.rt.DrawGeometry(&geo, &self.solid, p.width, style);
            }
        }
    }

    // Native primitives: no CPU path tessellation (that made the generic path draw slow).
    pub fn ellipse(&self, r: super::RectF, brush: Option<&Brush>, pen: Option<Pen>, xf: Transform) {
        let e = D2D1_ELLIPSE { point: pt(r.x + r.w / 2.0, r.y + r.h / 2.0), radiusX: r.w / 2.0, radiusY: r.h / 2.0 };
        unsafe {
            self.rt.SetTransform(&matrix(xf));
            if let Some(br) = brush.and_then(|b| self.brush(b)) {
                self.rt.FillEllipse(&e, &br);
            }
            if let Some(p) = pen {
                self.solid.SetColor(&col(p.color));
                self.rt.DrawEllipse(&e, &self.solid, p.width, self.style(p));
            }
        }
    }

    pub fn rounded_rect(&self, r: super::RectF, rx: f32, ry: f32, brush: Option<&Brush>, pen: Option<Pen>, xf: Transform) {
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F { left: r.x, top: r.y, right: r.x + r.w, bottom: r.y + r.h },
            radiusX: rx.min(r.w / 2.0).max(0.0),
            radiusY: ry.min(r.h / 2.0).max(0.0),
        };
        unsafe {
            self.rt.SetTransform(&matrix(xf));
            if let Some(br) = brush.and_then(|b| self.brush(b)) {
                self.rt.FillRoundedRectangle(&rr, &br);
            }
            if let Some(p) = pen {
                self.solid.SetColor(&col(p.color));
                self.rt.DrawRoundedRectangle(&rr, &self.solid, p.width, self.style(p));
            }
        }
    }

    pub fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, p: Pen, xf: Transform) {
        unsafe {
            self.rt.SetTransform(&matrix(xf));
            self.solid.SetColor(&col(p.color));
            self.rt.DrawLine(pt(x0, y0), pt(x1, y1), &self.solid, p.width, self.style(p));
        }
    }

    /// Premultiplied RGBA picture. ponytail: uploaded again on every draw; keep the bitmap if a scene shows many.
    pub fn picture(&self, pm: &tiny_skia::Pixmap, opacity: f32, xf: Transform) {
        let (w, h) = (pm.width(), pm.height());
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_R8G8B8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        unsafe {
            let Ok(bmp) = self.rt.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(pm.data().as_ptr() as *const _), w * 4, &props) else { return };
            self.rt.SetTransform(&matrix(xf));
            self.rt.DrawBitmap(&bmp, None, opacity, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None);
        }
    }

    fn style(&self, p: Pen) -> &ID2D1StrokeStyle {
        if p.round { &self.round } else { &self.square }
    }

    fn brush(&self, b: &Brush) -> Option<ID2D1Brush> {
        unsafe {
            let coll_for = |s: &[(f32, Color)]| -> Option<ID2D1GradientStopCollection> {
                let key: Vec<(u32, u32)> = s
                    .iter()
                    .map(|&(p, c)| {
                        let u = c.to_color_u8();
                        (p.to_bits(), u32::from_le_bytes([u.red(), u.green(), u.blue(), u.alpha()]))
                    })
                    .collect();
                let mut cache = self.stops_cache.borrow_mut();
                if let Some(c) = cache.get(&key) {
                    return Some(c.clone());
                }
                if cache.len() > 512 {
                    cache.clear(); // animated alphas could grow it forever
                }
                let st: Vec<D2D1_GRADIENT_STOP> = s.iter().map(|&(p, c)| D2D1_GRADIENT_STOP { position: p, color: col(c) }).collect();
                let base: &windows::Win32::Graphics::Direct2D::ID2D1RenderTarget = &self.rt;
                let c = base.CreateGradientStopCollection(&st, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
                cache.insert(key, c.clone());
                Some(c)
            };
            match b {
                Brush::Solid(c) => {
                    self.solid.SetColor(&col(*c));
                    self.solid.cast().ok()
                }
                Brush::Linear { x0, y0, x1, y1, stops: s } => {
                    let coll = coll_for(s)?;
                    let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: pt(*x0, *y0), endPoint: pt(*x1, *y1) };
                    self.rt.CreateLinearGradientBrush(&props, None, &coll).ok()?.cast().ok()
                }
                Brush::Radial { cx, cy, r, stops: s } => {
                    let coll = coll_for(s)?;
                    let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                        center: pt(*cx, *cy),
                        gradientOriginOffset: pt(0.0, 0.0),
                        radiusX: r.max(0.01),
                        radiusY: r.max(0.01),
                    };
                    self.rt.CreateRadialGradientBrush(&props, None, &coll).ok()?.cast().ok()
                }
            }
        }
    }
}
