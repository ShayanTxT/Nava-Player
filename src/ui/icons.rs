use crate::theme::Color;
use crate::ui::d2d::{draw_circle, draw_rounded_rect, fill_circle, fill_polygon, fill_rounded_rect, rect_f};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    ID2D1Factory, ID2D1RenderTarget, ID2D1StrokeStyle, D2D1_CAP_STYLE_ROUND, D2D1_LINE_JOIN_ROUND,
    D2D1_STROKE_STYLE_PROPERTIES,
};
use windows_numerics::Vector2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum IconKind {
    Play,
    Pause,
    Next,
    Prev,
    Shuffle,
    Repeat,
    RepeatOne,
    VolumeHigh,
    VolumeLow,
    Mute,
    Folder,
    Search,
    Palette,
    Pin,
    Menu,
    Refresh,
    Heart,
    HeartFilled,
    Equalizer,
    Lyrics,
    MiniPlayer,
    Sort,
    Plus,
    Close,
    Note,
    Back,
    Clock,
    Spectrum,
}

fn round_stroke(factory: &ID2D1Factory) -> Option<ID2D1StrokeStyle> {
    unsafe {
        let props = D2D1_STROKE_STYLE_PROPERTIES {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            dashCap: D2D1_CAP_STYLE_ROUND,
            lineJoin: D2D1_LINE_JOIN_ROUND,
            miterLimit: 10.0,
            ..Default::default()
        };
        factory.CreateStrokeStyle(&props, None).ok()
    }
}

#[inline]
fn pt(rect: D2D_RECT_F, nx: f32, ny: f32) -> Vector2 {
    Vector2 {
        X: rect.left + (rect.right - rect.left) * nx,
        Y: rect.top + (rect.bottom - rect.top) * ny,
    }
}

pub fn draw_icon(
    factory: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    rect: D2D_RECT_F,
    kind: IconKind,
    color: Color,
    stroke_w: f32,
) {
    let w = (rect.right - rect.left).max(1.0);
    let h = (rect.bottom - rect.top).max(1.0);
    let s = w.min(h);
    let cx = (rect.left + rect.right) * 0.5;
    let cy = (rect.top + rect.bottom) * 0.5;
    let sq = rect_f(cx - s * 0.5, cy - s * 0.5, s, s);

    unsafe {
        let Ok(brush) = rt.CreateSolidColorBrush(&color.d2d(), None) else {
            return;
        };
        let ss = round_stroke(factory);
        let ss_ref = ss.as_ref();

        match kind {
            IconKind::Play => {
                let pts = [pt(sq, 0.29, 0.19), pt(sq, 0.80, 0.50), pt(sq, 0.29, 0.81)];
                fill_polygon(factory, rt, &pts, color);
            }
            IconKind::Pause => {
                fill_rounded_rect(
                    rt,
                    rect_f(sq.left + s * 0.24, sq.top + s * 0.20, s * 0.18, s * 0.60),
                    s * 0.06,
                    color,
                );
                fill_rounded_rect(
                    rt,
                    rect_f(sq.left + s * 0.58, sq.top + s * 0.20, s * 0.18, s * 0.60),
                    s * 0.06,
                    color,
                );
            }
            IconKind::Next => {
                let pts = [pt(sq, 0.20, 0.22), pt(sq, 0.62, 0.50), pt(sq, 0.20, 0.78)];
                fill_polygon(factory, rt, &pts, color);
                fill_rounded_rect(
                    rt,
                    rect_f(sq.left + s * 0.68, sq.top + s * 0.21, s * 0.13, s * 0.58),
                    s * 0.05,
                    color,
                );
            }
            IconKind::Prev => {
                let pts = [pt(sq, 0.80, 0.22), pt(sq, 0.38, 0.50), pt(sq, 0.80, 0.78)];
                fill_polygon(factory, rt, &pts, color);
                fill_rounded_rect(
                    rt,
                    rect_f(sq.left + s * 0.19, sq.top + s * 0.21, s * 0.13, s * 0.58),
                    s * 0.05,
                    color,
                );
            }
            IconKind::Shuffle => {
                rt.DrawLine(pt(sq, 0.16, 0.76), pt(sq, 0.82, 0.22), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.66, 0.20), pt(sq, 0.84, 0.20), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.84, 0.20), pt(sq, 0.84, 0.38), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.16, 0.24), pt(sq, 0.40, 0.44), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.58, 0.58), pt(sq, 0.82, 0.78), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.66, 0.80), pt(sq, 0.84, 0.80), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.84, 0.80), pt(sq, 0.84, 0.62), &brush, stroke_w, ss_ref);
            }
            IconKind::Repeat | IconKind::RepeatOne => {
                rt.DrawLine(pt(sq, 0.18, 0.46), pt(sq, 0.18, 0.32), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.18, 0.32), pt(sq, 0.80, 0.32), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.70, 0.20), pt(sq, 0.83, 0.32), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.70, 0.44), pt(sq, 0.83, 0.32), &brush, stroke_w, ss_ref);

                rt.DrawLine(pt(sq, 0.82, 0.54), pt(sq, 0.82, 0.68), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.82, 0.68), pt(sq, 0.20, 0.68), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.30, 0.56), pt(sq, 0.17, 0.68), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.30, 0.80), pt(sq, 0.17, 0.68), &brush, stroke_w, ss_ref);
                if kind == IconKind::RepeatOne {
                    rt.DrawLine(pt(sq, 0.50, 0.41), pt(sq, 0.50, 0.60), &brush, stroke_w * 0.95, ss_ref);
                    rt.DrawLine(pt(sq, 0.44, 0.45), pt(sq, 0.50, 0.41), &brush, stroke_w * 0.95, ss_ref);
                }
            }
            IconKind::VolumeHigh | IconKind::VolumeLow | IconKind::Mute => {
                let pts = [
                    pt(sq, 0.14, 0.38),
                    pt(sq, 0.31, 0.38),
                    pt(sq, 0.50, 0.22),
                    pt(sq, 0.50, 0.78),
                    pt(sq, 0.31, 0.62),
                    pt(sq, 0.14, 0.62),
                ];
                fill_polygon(factory, rt, &pts, color);
                if kind == IconKind::Mute {
                    rt.DrawLine(pt(sq, 0.64, 0.36), pt(sq, 0.86, 0.64), &brush, stroke_w, ss_ref);
                    rt.DrawLine(pt(sq, 0.86, 0.36), pt(sq, 0.64, 0.64), &brush, stroke_w, ss_ref);
                } else {
                    rt.DrawLine(pt(sq, 0.64, 0.38), pt(sq, 0.68, 0.50), &brush, stroke_w, ss_ref);
                    rt.DrawLine(pt(sq, 0.68, 0.50), pt(sq, 0.64, 0.62), &brush, stroke_w, ss_ref);
                    if kind == IconKind::VolumeHigh {
                        rt.DrawLine(pt(sq, 0.78, 0.28), pt(sq, 0.84, 0.50), &brush, stroke_w, ss_ref);
                        rt.DrawLine(pt(sq, 0.84, 0.50), pt(sq, 0.78, 0.72), &brush, stroke_w, ss_ref);
                    }
                }
            }
            IconKind::Folder => {
                draw_rounded_rect(
                    rt,
                    rect_f(sq.left + s * 0.12, sq.top + s * 0.28, s * 0.76, s * 0.52),
                    s * 0.10,
                    color,
                    stroke_w,
                );
                rt.DrawLine(pt(sq, 0.14, 0.28), pt(sq, 0.36, 0.28), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.36, 0.28), pt(sq, 0.45, 0.20), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.45, 0.20), pt(sq, 0.82, 0.20), &brush, stroke_w, ss_ref);
            }
            IconKind::Search => {
                draw_circle(rt, sq.left + s * 0.44, sq.top + s * 0.44, s * 0.26, color, stroke_w);
                rt.DrawLine(pt(sq, 0.63, 0.63), pt(sq, 0.84, 0.84), &brush, stroke_w, ss_ref);
            }
            IconKind::Palette => {
                draw_circle(rt, cx, cy, s * 0.38, color, stroke_w);
                fill_circle(rt, sq.left + s * 0.35, sq.top + s * 0.40, s * 0.06, color);
                fill_circle(rt, sq.left + s * 0.50, sq.top + s * 0.32, s * 0.06, color);
                fill_circle(rt, sq.left + s * 0.65, sq.top + s * 0.40, s * 0.06, color);
                fill_circle(rt, sq.left + s * 0.39, sq.top + s * 0.61, s * 0.06, color);
            }
            IconKind::Pin => {
                let pts = [
                    pt(sq, 0.34, 0.16),
                    pt(sq, 0.66, 0.16),
                    pt(sq, 0.60, 0.44),
                    pt(sq, 0.74, 0.58),
                    pt(sq, 0.26, 0.58),
                    pt(sq, 0.40, 0.44),
                ];
                fill_polygon(factory, rt, &pts, color);
                rt.DrawLine(pt(sq, 0.50, 0.58), pt(sq, 0.50, 0.88), &brush, stroke_w, ss_ref);
            }
            IconKind::Menu => {
                for y in [0.27, 0.50, 0.73] {
                    fill_circle(rt, sq.left + s * 0.20, sq.top + s * y, s * 0.055, color);
                    rt.DrawLine(pt(sq, 0.34, y), pt(sq, 0.82, y), &brush, stroke_w, ss_ref);
                }
            }
            IconKind::Refresh => {
                draw_circle(rt, cx, cy, s * 0.34, color, stroke_w);
                rt.DrawLine(pt(sq, 0.70, 0.18), pt(sq, 0.84, 0.30), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.84, 0.30), pt(sq, 0.68, 0.36), &brush, stroke_w, ss_ref);
            }
            IconKind::Heart | IconKind::HeartFilled => {
                let pts = [
                    pt(sq, 0.50, 0.83),
                    pt(sq, 0.16, 0.50),
                    pt(sq, 0.18, 0.30),
                    pt(sq, 0.33, 0.21),
                    pt(sq, 0.50, 0.34),
                    pt(sq, 0.67, 0.21),
                    pt(sq, 0.82, 0.30),
                    pt(sq, 0.84, 0.50),
                ];
                if kind == IconKind::HeartFilled {
                    fill_polygon(factory, rt, &pts, color);
                } else {
                    for i in 0..pts.len() {
                        rt.DrawLine(pts[i], pts[(i + 1) % pts.len()], &brush, stroke_w, ss_ref);
                    }
                }
            }
            IconKind::Equalizer | IconKind::Spectrum => {
                for (x, top) in [(0.22, 0.36), (0.41, 0.20), (0.59, 0.44), (0.78, 0.26)] {
                    rt.DrawLine(pt(sq, x, top), pt(sq, x, 0.80), &brush, stroke_w * 1.15, ss_ref);
                    if kind == IconKind::Equalizer {
                        fill_circle(rt, sq.left + s * x, sq.top + s * (top + 0.16), s * 0.07, color);
                    }
                }
            }
            IconKind::Lyrics => {
                rt.DrawLine(pt(sq, 0.20, 0.26), pt(sq, 0.80, 0.26), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.20, 0.48), pt(sq, 0.80, 0.48), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.20, 0.70), pt(sq, 0.58, 0.70), &brush, stroke_w, ss_ref);
            }
            IconKind::MiniPlayer => {
                draw_rounded_rect(
                    rt,
                    rect_f(sq.left + s * 0.14, sq.top + s * 0.20, s * 0.72, s * 0.60),
                    s * 0.08,
                    color,
                    stroke_w,
                );
                fill_rounded_rect(
                    rt,
                    rect_f(sq.left + s * 0.48, sq.top + s * 0.48, s * 0.30, s * 0.24),
                    s * 0.05,
                    color,
                );
            }
            IconKind::Sort => {
                rt.DrawLine(pt(sq, 0.20, 0.28), pt(sq, 0.80, 0.28), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.26, 0.50), pt(sq, 0.74, 0.50), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.36, 0.72), pt(sq, 0.64, 0.72), &brush, stroke_w, ss_ref);
            }
            IconKind::Plus => {
                rt.DrawLine(pt(sq, 0.50, 0.22), pt(sq, 0.50, 0.78), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.22, 0.50), pt(sq, 0.78, 0.50), &brush, stroke_w, ss_ref);
            }
            IconKind::Close => {
                rt.DrawLine(pt(sq, 0.26, 0.26), pt(sq, 0.74, 0.74), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.74, 0.26), pt(sq, 0.26, 0.74), &brush, stroke_w, ss_ref);
            }
            IconKind::Note => {
                rt.DrawLine(pt(sq, 0.38, 0.70), pt(sq, 0.38, 0.25), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.38, 0.25), pt(sq, 0.74, 0.17), &brush, stroke_w * 1.4, ss_ref);
                rt.DrawLine(pt(sq, 0.74, 0.17), pt(sq, 0.74, 0.60), &brush, stroke_w, ss_ref);
                fill_circle(rt, sq.left + s * 0.31, sq.top + s * 0.72, s * 0.11, color);
                fill_circle(rt, sq.left + s * 0.67, sq.top + s * 0.62, s * 0.11, color);
            }
            IconKind::Back => {
                rt.DrawLine(pt(sq, 0.78, 0.50), pt(sq, 0.24, 0.50), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.44, 0.28), pt(sq, 0.22, 0.50), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.44, 0.72), pt(sq, 0.22, 0.50), &brush, stroke_w, ss_ref);
            }
            IconKind::Clock => {
                draw_circle(rt, cx, cy, s * 0.36, color, stroke_w);
                rt.DrawLine(pt(sq, 0.50, 0.30), pt(sq, 0.50, 0.52), &brush, stroke_w, ss_ref);
                rt.DrawLine(pt(sq, 0.50, 0.52), pt(sq, 0.65, 0.60), &brush, stroke_w, ss_ref);
            }
        }
    }
}
