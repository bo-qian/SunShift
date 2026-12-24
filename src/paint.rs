use std::collections::HashMap;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::*,
        },
    },
    core::*,
};
use windows_numerics::Vector2;
pub type Box4 = [f32; 4];
pub fn rect([x, y, w, h]: Box4) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
fn pt(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn rgba(v: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((v >> 16) & 255) as f32 / 255.,
        g: ((v >> 8) & 255) as f32 / 255.,
        b: (v & 255) as f32 / 255.,
        a,
    }
}
pub struct Canvas {
    factory: ID2D1Factory,
    pub dc: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    formats: HashMap<(u8, bool), IDWriteTextFormat>,
}
impl Canvas {
    pub unsafe fn new() -> Result<Self> {
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let dc = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            ..Default::default()
        })?;
        let brush = dc.CreateSolidColorBrush(&rgba(0, 1.), None)?;
        let mut formats = HashMap::new();
        for size in [12u8, 13, 14, 15, 16, 18, 22, 26, 30] {
            for bold in [true, false] {
                let f = dw.CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    if bold {
                        DWRITE_FONT_WEIGHT_SEMI_BOLD
                    } else {
                        DWRITE_FONT_WEIGHT_NORMAL
                    },
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size as f32,
                    w!("zh-CN"),
                )?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                formats.insert((size, bold), f);
            }
        }
        for size in [12u8, 16] {
            let f = dw.CreateTextFormat(
                w!("Segoe Fluent Icons"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size as f32,
                w!("en-US"),
            )?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            formats.insert((size + 100, false), f);
        }
        Ok(Self {
            factory,
            dc,
            brush,
            formats,
        })
    }
    pub unsafe fn begin(&self, hdc: HDC, r: &RECT, scale: f32) -> Result<()> {
        self.dc.BindDC(hdc, r)?;
        self.dc.SetDpi(scale * 96., scale * 96.);
        self.dc.BeginDraw();
        Ok(())
    }
    pub fn clear(&self, c: u32, glass: bool) {
        unsafe {
            self.dc.Clear(Some(&rgba(
                if glass { 0 } else { c },
                if glass { 0. } else { 1. },
            )))
        }
    }
    pub fn fill(&self, r: Box4, round: f32, c: u32) {
        self.tint(r, round, c, 1.)
    }
    pub fn tint(&self, r: Box4, round: f32, c: u32, a: f32) {
        unsafe {
            self.brush.SetColor(&rgba(c, a));
            self.dc.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: rect(r),
                    radiusX: round,
                    radiusY: round,
                },
                &self.brush,
            )
        }
    }
    pub fn stroke(&self, r: Box4, round: f32, c: u32, alpha: f32) {
        unsafe {
            self.brush.SetColor(&rgba(c, alpha));
            self.dc.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: rect(r),
                    radiusX: round,
                    radiusY: round,
                },
                &self.brush,
                1.,
                None,
            );
        }
    }
    pub fn border(&self, r: Box4, round: f32, c: u32, width: f32) {
        unsafe {
            self.brush.SetColor(&rgba(c, 1.));
            self.dc.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: rect(r),
                    radiusX: round,
                    radiusY: round,
                },
                &self.brush,
                width,
                None,
            )
        }
    }
    pub fn dot(&self, x: f32, y: f32, r: f32, c: u32, a: f32) {
        unsafe {
            self.brush.SetColor(&rgba(c, a));
            self.dc.FillEllipse(
                &D2D1_ELLIPSE {
                    point: pt(x, y),
                    radiusX: r,
                    radiusY: r,
                },
                &self.brush,
            )
        }
    }
    pub fn line(&self, x: f32, y: f32, u: f32, v: f32, w: f32, c: u32) {
        unsafe {
            self.brush.SetColor(&rgba(c, 1.));
            self.dc.DrawLine(pt(x, y), pt(u, v), &self.brush, w, None)
        }
    }
    pub fn icon(&self, r: Box4, s: &str, size: u8, c: u32) {
        self.text(r, s, size + 100, false, c, 1)
    }
    pub fn text(&self, r: Box4, s: &str, size: u8, bold: bool, c: u32, align: u8) {
        let f = &self.formats[&(size, bold)];
        unsafe {
            let _ = f.SetTextAlignment(match align {
                1 => DWRITE_TEXT_ALIGNMENT_CENTER,
                2 => DWRITE_TEXT_ALIGNMENT_TRAILING,
                _ => DWRITE_TEXT_ALIGNMENT_LEADING,
            });
            self.brush.SetColor(&rgba(c, 1.));
            self.dc.DrawText(
                &s.encode_utf16().collect::<Vec<_>>(),
                f,
                &rect(r),
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
    pub fn shape(&self, pts: &[(f32, f32)], c: u32) {
        unsafe {
            if let Ok(path) = self.factory.CreatePathGeometry()
                && let Ok(sink) = path.Open()
            {
                sink.BeginFigure(pt(pts[0].0, pts[0].1), D2D1_FIGURE_BEGIN_FILLED);
                for &(x, y) in &pts[1..] {
                    sink.AddLine(pt(x, y))
                }
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                if sink.Close().is_ok() {
                    self.brush.SetColor(&rgba(c, 1.));
                    self.dc.FillGeometry(&path, &self.brush, None)
                }
            }
        }
    }
    pub fn sky(&self, night: bool, pct: f32) {
        let colors = if night {
            [0x101b3b, 0x324471, 0x966e91]
        } else {
            [0x193b64, 0x5685b5, 0xffbb7d]
        };
        let stops = [0., 0.55, 1.]
            .into_iter()
            .enumerate()
            .map(|(i, position)| D2D1_GRADIENT_STOP {
                position,
                color: rgba(colors[i], 1.),
            })
            .collect::<Vec<_>>();
        unsafe {
            if let Ok(st) =
                self.dc
                    .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                && let Ok(b) = self.dc.CreateLinearGradientBrush(
                    &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: pt(0., 18.),
                        endPoint: pt(0., 157.),
                    },
                    None,
                    &st,
                )
            {
                self.dc.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: rect([20., 18., 540., 181.]),
                        radiusX: 14.,
                        radiusY: 14.,
                    },
                    &b,
                )
            }
        }
        if night {
            for n in 0..45 {
                self.dot(
                    38. + ((n * 139) % 497) as f32,
                    30. + ((n * 89) % 93) as f32,
                    if n % 7 == 0 { 1.2 } else { 0.7 },
                    0xffffff,
                    0.65,
                )
            }
        }
        for (j, c) in if night {
            [0x37466b, 0x233454, 0x142442]
        } else {
            [0x556f90, 0x344f72, 0x193655]
        }
        .iter()
        .enumerate()
        {
            let mut points = Vec::new();
            for n in 0..=180 {
                let x = n as f32 * 3.;
                let k = j as f32;
                let y = 140.
                    + k * 16.
                    + 12. * (x * 0.020 + k * 2.8).sin()
                    + 6. * (x * 0.05 + k * 2.).cos()
                    + 3. * (x * 0.077).sin();
                points.push((x + 20., y));
            }
            for n in 0..=12 {
                let a = n as f32 * std::f32::consts::FRAC_PI_2 / 12.;
                points.push((546. + 14. * a.cos(), 185. + 14. * a.sin()));
            }
            for n in 0..=12 {
                let a = n as f32 * std::f32::consts::FRAC_PI_2 / 12.;
                points.push((34. - 14. * a.sin(), 185. + 14. * a.cos()));
            }
            self.shape(&points, *c);
        }
        let pos = |f: f32| {
            (
                72. + 436. * f,
                148. - 87. * (std::f32::consts::PI * f).sin(),
            )
        };
        for i in 0..55 {
            let (x, y) = pos(i as f32 / 55.);
            let (u, v) = pos((i as f32 + 0.5) / 55.);
            self.line(x, y, u, v, 1.4, 0xffe0b0);
        }
        let (x, y) = pos(pct.clamp(0., 1.));
        for a in [72., 508.] {
            self.dot(a, 148., 4., 0xffd594, 1.);
        }
        let sun = if night { 0xe1eaff } else { 0xffdf88 };
        for r in [34., 24., 18.] {
            self.dot(x, y, r, sun, 0.14)
        }
        self.dot(x, y, 13., sun, 1.);
        if night {
            self.dot(x + 5., y - 4., 11., 0x344673, 1.)
        }
    }
}
