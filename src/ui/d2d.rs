use crate::library::art_cache::DecodedImage;
use crate::theme::Color;
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use windows::core::{Interface, HSTRING};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FILL_MODE_WINDING, D2D1_GRADIENT_STOP,
    D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1Factory, ID2D1HwndRenderTarget,
    ID2D1PathGeometry, ID2D1RenderTarget, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_BITMAP_PROPERTIES, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_GAMMA_2_2, D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_PRESENT_OPTIONS_NONE, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_ROUNDED_RECT, D2D1_DRAW_TEXT_OPTIONS_CLIP,
};
use windows_numerics::{Matrix3x2, Vector2};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout,
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_READING_DIRECTION_LEFT_TO_RIGHT,
    DWRITE_READING_DIRECTION_RIGHT_TO_LEFT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWRITE_WORD_WRAPPING_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppPBGRA,
    IWICImagingFactory, WICBitmapCacheOnDemand,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AlignH {
    Leading,
    Center,
    Trailing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Weight {
    Normal,
    SemiBold,
    Bold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct FontKey {
    size_tenths: u16,
    weight: Weight,
    align_h: AlignH,
    center_v: bool,
    wrap: bool,
    rtl: bool,
}

struct BitmapLru {
    cap: usize,
    order: VecDeque<String>,
    map: HashMap<String, ID2D1Bitmap>,
}

impl BitmapLru {
    fn new(cap: usize) -> Self {
        Self {
            cap,
            order: VecDeque::new(),
            map: HashMap::new(),
        }
    }

    fn get(&mut self, key: &str) -> Option<&ID2D1Bitmap> {
        if self.map.contains_key(key) {
            self.order.retain(|k| k != key);
            self.order.push_back(key.to_string());
            self.map.get(key)
        } else {
            None
        }
    }

    fn insert(&mut self, key: String, bmp: ID2D1Bitmap) {
        if self.map.contains_key(&key) {
            self.order.retain(|k| k != &key);
        } else if self.map.len() >= self.cap {
            if let Some(old) = self.order.pop_front() {
                self.map.remove(&old);
            }
        }
        self.order.push_back(key.clone());
        self.map.insert(key, bmp);
    }

    fn clear(&mut self) {
        self.order.clear();
        self.map.clear();
    }
}

pub struct D2dContext {
    pub factory: ID2D1Factory,
    pub dwrite: IDWriteFactory,
    pub hwnd_rt: Option<ID2D1HwndRenderTarget>,
    fonts: HashMap<FontKey, IDWriteTextFormat>,
    thumbs: BitmapLru,
    hero: Option<(String, ID2D1Bitmap)>,
}

impl D2dContext {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let factory: ID2D1Factory =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                    .map_err(|e| format!("D2D1CreateFactory: {e}"))?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                .map_err(|e| format!("DWriteCreateFactory: {e}"))?;
            Ok(Self {
                factory,
                dwrite,
                hwnd_rt: None,
                fonts: HashMap::new(),
                thumbs: BitmapLru::new(72),
                hero: None,
            })
        }
    }

    pub fn ensure_hwnd_target(
        &mut self,
        hwnd: HWND,
        px_w: u32,
        px_h: u32,
        dpi: f32,
    ) -> Result<ID2D1RenderTarget, String> {
        let w = px_w.max(1);
        let h = px_h.max(1);
        unsafe {
            if self.hwnd_rt.is_none() {
                let mut rt_props = D2D1_RENDER_TARGET_PROPERTIES::default();
                rt_props.r#type = D2D1_RENDER_TARGET_TYPE_SOFTWARE;
                rt_props.dpiX = dpi;
                rt_props.dpiY = dpi;
                let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd,
                    pixelSize: D2D_SIZE_U { width: w, height: h },
                    presentOptions: D2D1_PRESENT_OPTIONS_NONE,
                };
                let rt = self
                    .factory
                    .CreateHwndRenderTarget(&rt_props, &hwnd_props)
                    .map_err(|e| format!("CreateHwndRenderTarget: {e}"))?;
                self.hwnd_rt = Some(rt);
            } else if let Some(ref rt) = self.hwnd_rt {
                rt.SetDpi(dpi, dpi);
                let _ = rt.Resize(&D2D_SIZE_U { width: w, height: h });
            }
            let rt = self.hwnd_rt.as_ref().unwrap();
            Ok(rt.cast().unwrap())
        }
    }

    /// Releases GPU render target and all VRAM/RAM bitmap surfaces when hidden to tray.
    pub fn release_target(&mut self) {
        self.thumbs.clear();
        self.hero = None;
        self.hwnd_rt = None;
    }

    pub fn clear_bitmaps(&mut self) {
        self.thumbs.clear();
        self.hero = None;
    }

    pub fn get_or_upload_thumb(
        &mut self,
        rt: &ID2D1RenderTarget,
        key: &str,
        img: &DecodedImage,
    ) -> Option<ID2D1Bitmap> {
        if let Some(b) = self.thumbs.get(key) {
            return Some(b.clone());
        }
        let bmp = upload_bgra_bitmap(rt, img)?;
        self.thumbs.insert(key.to_string(), bmp.clone());
        Some(bmp)
    }

    pub fn get_or_upload_hero(
        &mut self,
        rt: &ID2D1RenderTarget,
        key: &str,
        img: &DecodedImage,
    ) -> Option<ID2D1Bitmap> {
        if let Some((ref cur_k, ref bmp)) = self.hero {
            if cur_k == key {
                return Some(bmp.clone());
            }
        }
        let bmp = upload_bgra_bitmap(rt, img)?;
        self.hero = Some((key.to_string(), bmp.clone()));
        Some(bmp)
    }

    pub fn text_format(
        &mut self,
        size: f32,
        weight: Weight,
        align_h: AlignH,
        center_v: bool,
        wrap: bool,
        rtl: bool,
    ) -> Option<IDWriteTextFormat> {
        let key = FontKey {
            size_tenths: (size * 10.0).round() as u16,
            weight,
            align_h,
            center_v,
            wrap,
            rtl,
        };
        if let Some(fmt) = self.fonts.get(&key) {
            return Some(fmt.clone());
        }
        unsafe {
            let dw_weight = match weight {
                Weight::Normal => DWRITE_FONT_WEIGHT_NORMAL,
                Weight::SemiBold => DWRITE_FONT_WEIGHT_SEMI_BOLD,
                Weight::Bold => DWRITE_FONT_WEIGHT_BOLD,
            };
            let locale = if rtl { "fa-IR" } else { "en-US" };
            let fmt = self
                .dwrite
                .CreateTextFormat(
                    &HSTRING::from("Segoe UI"),
                    None,
                    dw_weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    &HSTRING::from(locale),
                )
                .ok()?;

            let _ = fmt.SetReadingDirection(if rtl {
                DWRITE_READING_DIRECTION_RIGHT_TO_LEFT
            } else {
                DWRITE_READING_DIRECTION_LEFT_TO_RIGHT
            });
            let _ = fmt.SetTextAlignment(match align_h {
                AlignH::Leading => DWRITE_TEXT_ALIGNMENT_LEADING,
                AlignH::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                AlignH::Trailing => DWRITE_TEXT_ALIGNMENT_TRAILING,
            });
            let _ = fmt.SetParagraphAlignment(if center_v {
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER
            } else {
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR
            });
            let _ = fmt.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            });
            if !wrap {
                if let Ok(sign) = self.dwrite.CreateEllipsisTrimmingSign(&fmt) {
                    let trim = DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        delimiter: 0,
                        delimiterCount: 0,
                    };
                    let _ = fmt.SetTrimming(&trim, &sign);
                }
            }
            self.fonts.insert(key, fmt.clone());
            Some(fmt)
        }
    }

    pub fn draw_text(
        &mut self,
        rt: &ID2D1RenderTarget,
        text: &str,
        rect: D2D_RECT_F,
        size: f32,
        weight: Weight,
        color: Color,
        align_h: AlignH,
        center_v: bool,
        wrap: bool,
        rtl: bool,
    ) {
        if text.is_empty() {
            return;
        }
        let Some(fmt) = self.text_format(size, weight, align_h, center_v, wrap, rtl) else {
            return;
        };
        unsafe {
            let Ok(brush) = rt.CreateSolidColorBrush(&color.d2d(), None) else {
                return;
            };
            let wide: Vec<u16> = text.encode_utf16().collect();
            rt.DrawText(
                &wide,
                &fmt,
                &rect,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    pub fn measure_text_width(&mut self, text: &str, size: f32, weight: Weight, rtl: bool) -> f32 {
        let Some(fmt) = self.text_format(size, weight, AlignH::Leading, false, false, rtl) else {
            return 0.0;
        };
        unsafe {
            let wide: Vec<u16> = text.encode_utf16().collect();
            let layout: Result<IDWriteTextLayout, _> =
                self.dwrite.CreateTextLayout(&wide, &fmt, 4000.0, 200.0);
            if let Ok(l) = layout {
                let mut m = windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_METRICS::default();
                if l.GetMetrics(&mut m).is_ok() {
                    return m.widthIncludingTrailingWhitespace;
                }
            }
            0.0
        }
    }

    pub fn create_wic_target_and_render<F>(
        &mut self,
        px_w: u32,
        px_h: u32,
        dpi: f32,
        out_png: &Path,
        draw_fn: F,
    ) -> Result<(), String>
    where
        F: FnOnce(&mut D2dContext, &ID2D1RenderTarget),
    {
        unsafe {
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| format!("WIC factory: {e}"))?;
            let wic_bmp = wic
                .CreateBitmap(
                    px_w,
                    px_h,
                    &GUID_WICPixelFormat32bppPBGRA,
                    WICBitmapCacheOnDemand,
                )
                .map_err(|e| format!("WIC bitmap: {e}"))?;
            let mut props = D2D1_RENDER_TARGET_PROPERTIES::default();
            props.dpiX = dpi;
            props.dpiY = dpi;
            props.pixelFormat = D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            };
            let rt = self
                .factory
                .CreateWicBitmapRenderTarget(&wic_bmp, &props)
                .map_err(|e| format!("CreateWicBitmapRenderTarget: {e}"))?;

            // Clear bitmap cache temporarily so bitmaps belong to this render target
            let saved_thumbs = std::mem::replace(&mut self.thumbs, BitmapLru::new(72));
            let saved_hero = self.hero.take();

            rt.BeginDraw();
            draw_fn(self, &rt);
            rt.EndDraw(None, None).map_err(|e| format!("EndDraw: {e}"))?;

            self.thumbs = saved_thumbs;
            self.hero = saved_hero;

            let stream = wic
                .CreateStream()
                .map_err(|e| format!("WIC CreateStream: {e}"))?;
            stream
                .InitializeFromFilename(&HSTRING::from(out_png.to_string_lossy().as_ref()), 0x40000000) // GENERIC_WRITE
                .map_err(|e| format!("WIC InitFilename: {e}"))?;
            let encoder = wic
                .CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())
                .map_err(|e| format!("WIC CreateEncoder: {e}"))?;
            encoder
                .Initialize(&stream, windows::Win32::Graphics::Imaging::WICBitmapEncoderNoCache)
                .map_err(|e| format!("WIC Encoder Init: {e}"))?;
            let mut frame = None;
            encoder
                .CreateNewFrame(&mut frame, std::ptr::null_mut())
                .map_err(|e| format!("WIC CreateNewFrame: {e}"))?;
            let frame = frame.unwrap();
            frame
                .Initialize(None)
                .map_err(|e| format!("WIC Frame Init: {e}"))?;
            frame
                .SetSize(px_w, px_h)
                .map_err(|e| format!("WIC SetSize: {e}"))?;
            let mut fmt = GUID_WICPixelFormat32bppPBGRA;
            frame
                .SetPixelFormat(&mut fmt)
                .map_err(|e| format!("WIC SetPixelFormat: {e}"))?;
            frame
                .WriteSource(&wic_bmp, std::ptr::null())
                .map_err(|e| format!("WIC WriteSource: {e}"))?;
            frame.Commit().map_err(|e| format!("WIC Frame Commit: {e}"))?;
            encoder
                .Commit()
                .map_err(|e| format!("WIC Encoder Commit: {e}"))?;
            Ok(())
        }
    }
}

fn upload_bgra_bitmap(rt: &ID2D1RenderTarget, img: &DecodedImage) -> Option<ID2D1Bitmap> {
    unsafe {
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        rt.CreateBitmap(
            D2D_SIZE_U {
                width: img.width,
                height: img.height,
            },
            Some(img.bgra.as_ptr() as *const _),
            img.width * 4,
            &props,
        )
        .ok()
    }
}

#[inline]
pub fn rect_f(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

pub fn fill_rounded_rect(rt: &ID2D1RenderTarget, rect: D2D_RECT_F, radius: f32, color: Color) {
    unsafe {
        if let Ok(brush) = rt.CreateSolidColorBrush(&color.d2d(), None) {
            let rr = D2D1_ROUNDED_RECT {
                rect,
                radiusX: radius,
                radiusY: radius,
            };
            rt.FillRoundedRectangle(&rr, &brush);
        }
    }
}

pub fn draw_rounded_rect(
    rt: &ID2D1RenderTarget,
    rect: D2D_RECT_F,
    radius: f32,
    color: Color,
    width: f32,
) {
    unsafe {
        if let Ok(brush) = rt.CreateSolidColorBrush(&color.d2d(), None) {
            let rr = D2D1_ROUNDED_RECT {
                rect,
                radiusX: radius,
                radiusY: radius,
            };
            rt.DrawRoundedRectangle(&rr, &brush, width, None);
        }
    }
}

pub fn fill_linear_gradient_rounded(
    rt: &ID2D1RenderTarget,
    rect: D2D_RECT_F,
    radius: f32,
    c1: Color,
    c2: Color,
    start: Vector2,
    end: Vector2,
) {
    unsafe {
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: c1.d2d(),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: c2.d2d(),
            },
        ];
        if let Ok(col) = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: start,
                endPoint: end,
            };
            if let Ok(brush) = rt.CreateLinearGradientBrush(&props, None, &col) {
                let rr = D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: radius,
                    radiusY: radius,
                };
                rt.FillRoundedRectangle(&rr, &brush);
            }
        }
    }
}

pub fn fill_circle(rt: &ID2D1RenderTarget, cx: f32, cy: f32, r: f32, color: Color) {
    unsafe {
        if let Ok(brush) = rt.CreateSolidColorBrush(&color.d2d(), None) {
            let el = D2D1_ELLIPSE {
                point: Vector2 { X: cx, Y: cy },
                radiusX: r,
                radiusY: r,
            };
            rt.FillEllipse(&el, &brush);
        }
    }
}

pub fn draw_circle(rt: &ID2D1RenderTarget, cx: f32, cy: f32, r: f32, color: Color, width: f32) {
    unsafe {
        if let Ok(brush) = rt.CreateSolidColorBrush(&color.d2d(), None) {
            let el = D2D1_ELLIPSE {
                point: Vector2 { X: cx, Y: cy },
                radiusX: r,
                radiusY: r,
            };
            rt.DrawEllipse(&el, &brush, width, None);
        }
    }
}

pub fn fill_radial_circle(
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    r: f32,
    c_inner: Color,
    c_outer: Color,
) {
    unsafe {
        let stops = [
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: c_inner.d2d(),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: c_outer.d2d(),
            },
        ];
        if let Ok(col) = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) {
            let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: Vector2 { X: cx, Y: cy },
                gradientOriginOffset: Vector2 { X: -r * 0.25, Y: -r * 0.25 },
                radiusX: r * 1.15,
                radiusY: r * 1.15,
            };
            if let Ok(brush) = rt.CreateRadialGradientBrush(&props, None, &col) {
                let el = D2D1_ELLIPSE {
                    point: Vector2 { X: cx, Y: cy },
                    radiusX: r,
                    radiusY: r,
                };
                rt.FillEllipse(&el, &brush);
            }
        }
    }
}

pub fn draw_bitmap_rounded(
    factory: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    bmp: &ID2D1Bitmap,
    rect: D2D_RECT_F,
    radius: f32,
) {
    unsafe {
        let Ok(geo) = factory.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
            rect,
            radiusX: radius,
            radiusY: radius,
        }) else {
            return;
        };
        let Ok(layer) = rt.CreateLayer(None) else {
            return;
        };
        let params = windows::Win32::Graphics::Direct2D::D2D1_LAYER_PARAMETERS {
            contentBounds: rect,
            geometricMask: std::mem::ManuallyDrop::new(Some(geo.cast().unwrap())),
            maskAntialiasMode: windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: std::mem::ManuallyDrop::new(None),
            layerOptions: windows::Win32::Graphics::Direct2D::D2D1_LAYER_OPTIONS_NONE,
        };
        rt.PushLayer(&params, &layer);
        rt.DrawBitmap(bmp, Some(&rect), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
        rt.PopLayer();
    }
}

pub fn draw_bitmap_circle(
    factory: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    bmp: &ID2D1Bitmap,
    cx: f32,
    cy: f32,
    r: f32,
) {
    unsafe {
        let el = D2D1_ELLIPSE {
            point: Vector2 { X: cx, Y: cy },
            radiusX: r,
            radiusY: r,
        };
        let Ok(geo) = factory.CreateEllipseGeometry(&el) else {
            return;
        };
        let Ok(layer) = rt.CreateLayer(None) else {
            return;
        };
        let rect = rect_f(cx - r, cy - r, r * 2.0, r * 2.0);
        let params = windows::Win32::Graphics::Direct2D::D2D1_LAYER_PARAMETERS {
            contentBounds: rect,
            geometricMask: std::mem::ManuallyDrop::new(Some(geo.cast().unwrap())),
            maskAntialiasMode: windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: std::mem::ManuallyDrop::new(None),
            layerOptions: windows::Win32::Graphics::Direct2D::D2D1_LAYER_OPTIONS_NONE,
        };
        rt.PushLayer(&params, &layer);
        rt.DrawBitmap(bmp, Some(&rect), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
        rt.PopLayer();
    }
}

pub fn fill_polygon(
    factory: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    pts: &[Vector2],
    color: Color,
) {
    if pts.len() < 3 {
        return;
    }
    unsafe {
        let Ok(geo): Result<ID2D1PathGeometry, _> = factory.CreatePathGeometry() else {
            return;
        };
        let Ok(sink) = geo.Open() else { return };
        sink.SetFillMode(D2D1_FILL_MODE_WINDING);
        sink.BeginFigure(pts[0], windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLines(&pts[1..]);
        sink.EndFigure(windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_END_CLOSED);
        let _ = sink.Close();
        if let Ok(brush) = rt.CreateSolidColorBrush(&color.d2d(), None) {
            rt.FillGeometry(&geo, &brush, None);
        }
    }
}

#[allow(dead_code)]
fn _unused_color_f() -> D2D1_COLOR_F {
    D2D1_COLOR_F::default()
}
