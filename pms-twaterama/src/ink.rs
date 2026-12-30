//! What Twaterama draws itself, which is only ever words (a channel's name, what it's playing), its logotype, the glow about a TV,
//! and, in a film, the stand-ins for streams: Direct2D and DirectWrite on a Direct3D device of its own, into the compositor's
//! drawing surfaces. The streams' pictures are never drawn here: they're their players' surfaces, shown as they are.

use std::cell::RefCell;

use windows::Foundation::Size;
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::UI::Composition::{CompositionDrawingSurface, CompositionGraphicsDevice, Compositor};
use windows::Win32::Foundation::{HMODULE, POINT};
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT};
use windows_numerics::Vector2 as D2D_POINT_2F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_PROPERTIES1, D2D1_BRUSH_PROPERTIES, D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_COLOR_INTERPOLATION_MODE_STRAIGHT, D2D1_COLOR_SPACE_SRGB, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_QUADRATIC_BEZIER_SEGMENT, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1CreateDevice, ID2D1Brush, ID2D1Device, ID2D1DeviceContext,
};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_LIGHT, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextLayout, IDWriteTextLayout1,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Composition::{ICompositionDrawingSurfaceInterop, ICompositionGraphicsDeviceInterop, ICompositorInterop};
use windows_core::{HSTRING, Interface};
use windows_numerics::Matrix3x2;

use crate::{R, w};

/// A line of words: what it says, how big (pixels), how heavy (DirectWrite's weights: 400 regular, 600 semibold), and its colour
/// (straight, not premultiplied: red, green, blue, alpha).
pub struct Line<'a> {
    pub text: &'a str,
    pub size: f32,
    pub weight: i32,
    pub color: [f32; 4],
}

pub struct Ink {
    /// The devices the compositor's graphics device draws with, kept for as long as it does (`again`).
    devices: RefCell<(ID3D11Device, ID2D1Device)>,
    dwrite: IDWriteFactory,
    graphics: CompositionGraphicsDevice,
}

/// The face Twaterama's words are set in: Windows 11's own, for its displays' sizes; DirectWrite falls back where it isn't.
const FACE: &str = "Segoe UI Variable Display";

impl Ink {
    pub fn new(c: &Compositor) -> R<Ink> {
        let (d3d, d2d) = devices()?;
        let graphics = unsafe { c.cast::<ICompositorInterop>().map_err(w)?.CreateGraphicsDevice(&d2d) }.map_err(|e| format!("the compositor's graphics device: {e}"))?;
        let dwrite = unsafe { DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED) }.map_err(|e| format!("DirectWrite: {e}"))?;
        Ok(Ink { devices: RefCell::new((d3d, d2d)), dwrite, graphics })
    }

    /// If the graphics card's been reset, which takes the devices with it, others for the compositor's to go on with: whether it had
    /// been, and there are. What was drawn before is blank until it's drawn again.
    fn again(&self) -> bool {
        let mut old = self.devices.borrow_mut();
        if unsafe { old.0.GetDeviceRemovedReason() }.is_ok() {
            return false;
        }
        let Ok(new) = devices() else { return false };
        let taken = self.graphics.cast::<ICompositionGraphicsDeviceInterop>().and_then(|g| unsafe { g.SetRenderingDevice(&new.1) }).is_ok();
        if taken {
            *old = new;
        }
        taken
    }

    /// A surface of `w` by `h` pixels, see-through.
    pub fn surface(&self, wide: f32, tall: f32) -> R<CompositionDrawingSurface> {
        let make = || self.graphics.CreateDrawingSurface(Size { Width: wide.max(1.0).ceil(), Height: tall.max(1.0).ceil() }, DirectXPixelFormat::B8G8R8A8UIntNormalized, DirectXAlphaMode::Premultiplied);
        make().or_else(|e| if self.again() { make() } else { Err(e) }).map_err(w)
    }

    /// Draws on `surface` with `draw`, from a clear start.
    pub fn draw(&self, surface: &CompositionDrawingSurface, draw: impl FnOnce(&ID2D1DeviceContext) -> R<()>) -> R<()> {
        let interop: ICompositionDrawingSurfaceInterop = surface.cast().map_err(w)?;
        let begin = || {
            let mut at = POINT::default();
            unsafe { interop.BeginDraw::<ID2D1DeviceContext>(None, &mut at) }.map(|dc| (dc, at))
        };
        let (dc, at) = begin().or_else(|e| if self.again() { begin() } else { Err(e) }).map_err(|e| format!("drawing: {e}"))?;
        unsafe {
            dc.SetTransform(&Matrix3x2::translation(at.x as f32, at.y as f32));
            dc.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));
        }
        let drawn = draw(&dc);
        unsafe { interop.EndDraw() }.map_err(|e| format!("drawing: {e}"))?;
        drawn
    }

    /// `lines` laid out one under another, centred, each no wider than `most` pixels (a longer one ends in an ellipsis).
    pub fn lines(&self, lines: &[Line], most: f32) -> R<Vec<(IDWriteTextLayout, f32, f32)>> {
        lines
            .iter()
            .map(|l| {
                let format = unsafe { self.dwrite.CreateTextFormat(&HSTRING::from(FACE), None, DWRITE_FONT_WEIGHT(l.weight), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, l.size, &HSTRING::from("en-us")) }.map_err(w)?;
                unsafe {
                    format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).map_err(w)?;
                    format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER).map_err(w)?;
                    let sign = self.dwrite.CreateEllipsisTrimmingSign(&format).map_err(w)?;
                    format.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &sign).map_err(w)?;
                }
                let text: Vec<u16> = l.text.encode_utf16().collect();
                let layout = unsafe { self.dwrite.CreateTextLayout(&text, &format, most, l.size * 2.0) }.map_err(w)?;
                let mut m = DWRITE_TEXT_METRICS::default();
                unsafe { layout.GetMetrics(&mut m) }.map_err(w)?;
                Ok((layout, m.width.min(most), m.height))
            })
            .collect()
    }

    /// A surface with `lines` on it, centred one under another with `gap` pixels between, and its size.
    pub fn words(&self, lines: &[Line], most: f32, gap: f32) -> R<(CompositionDrawingSurface, f32, f32)> {
        let laid = self.lines(lines, most)?;
        let wide = laid.iter().map(|l| l.1).fold(1.0f32, f32::max).ceil() + 4.0;
        let tall = laid.iter().map(|l| l.2).sum::<f32>() + gap * laid.len().saturating_sub(1) as f32 + 4.0;
        let surface = self.surface(wide, tall)?;
        self.draw(&surface, |dc| {
            let mut y = 2.0;
            for ((layout, _, h), line) in laid.iter().zip(lines) {
                let [r, g, b, a] = line.color;
                let brush = unsafe { dc.CreateSolidColorBrush(&D2D1_COLOR_F { r, g, b, a }, None) }.map_err(w)?;
                // Each layout is `most` wide and centres its line in that: moved so that the middle's the surface's.
                unsafe { dc.DrawTextLayout(D2D_POINT_2F { X: (wide - most) / 2.0, Y: y }, layout, &brush, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT) };
                y += h + gap;
            }
            Ok(())
        })?;
        Ok((surface, wide, tall))
    }

    /// The logotype: `word` in light, widely spaced capitals' room, white with a cold tint, and over it its mark, three panels standing
    /// on a gentle arc, a curved wall of screens, the middle one brightest, as the row has the TVs. All of it `unit` pixels to a
    /// 1080-line display's one; its surface, and its size.
    pub fn logo(&self, word: &str, unit: f32) -> R<(CompositionDrawingSurface, f32, f32)> {
        let size = 50.0 * unit;
        let format = unsafe { self.dwrite.CreateTextFormat(&HSTRING::from(FACE), None, DWRITE_FONT_WEIGHT_LIGHT, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, &HSTRING::from("en-us")) }.map_err(w)?;
        unsafe {
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).map_err(w)?;
            format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING).map_err(w)?;
        }
        let text: Vec<u16> = word.encode_utf16().collect();
        let layout = unsafe { self.dwrite.CreateTextLayout(&text, &format, size * 40.0, size * 2.0) }.map_err(w)?;
        // Spaced wide: after every letter but the last, so that the word's middle is the middle of its letters.
        let track = size * 0.42;
        if let Ok(spaced) = layout.cast::<IDWriteTextLayout1>()
            && text.len() > 1
        {
            unsafe { spaced.SetCharacterSpacing(0.0, track, 0.0, DWRITE_TEXT_RANGE { startPosition: 0, length: text.len() as u32 - 1 }) }.map_err(w)?;
        }
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe { layout.GetMetrics(&mut m) }.map_err(w)?;
        let (word_w, word_h) = (m.width, m.height);
        let (mark_w, mark_h) = (176.0 * unit, 66.0 * unit);
        let (pad, gap) = (10.0 * unit, 20.0 * unit);
        let wide = (word_w.max(mark_w) + pad * 2.0).ceil();
        let tall = (mark_h + gap + word_h + pad * 2.0).ceil();
        let surface = self.surface(wide, tall)?;
        self.draw(&surface, |dc| unsafe {
            let cx = wide / 2.0;
            let factory = dc.GetFactory().map_err(w)?;
            // The light behind the middle panel, faint, as the void's behind the focused TV.
            let horizon = pad + 34.0 * unit;
            let stops = [D2D1_GRADIENT_STOP { position: 0.0, color: D2D1_COLOR_F { r: 0.5, g: 0.66, b: 1.0, a: 0.26 } }, D2D1_GRADIENT_STOP { position: 1.0, color: D2D1_COLOR_F { r: 0.5, g: 0.66, b: 1.0, a: 0.0 } }];
            let stops = dc.CreateGradientStopCollection(&stops, D2D1_COLOR_SPACE_SRGB, D2D1_COLOR_SPACE_SRGB, D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_EXTEND_MODE_CLAMP, D2D1_COLOR_INTERPOLATION_MODE_STRAIGHT).map_err(w)?;
            let light = dc
                .CreateRadialGradientBrush(&D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: D2D_POINT_2F { X: cx, Y: horizon }, gradientOriginOffset: D2D_POINT_2F { X: 0.0, Y: 0.0 }, radiusX: 92.0 * unit, radiusY: 40.0 * unit }, None, &stops)
                .map_err(w)?;
            dc.FillRectangle(&D2D_RECT_F { left: 0.0, top: 0.0, right: wide, bottom: pad + mark_h + gap * 0.5 }, &light);
            // The panels, about the horizon, each a little taller the further round it is (its outer edge nearer whoever's watching):
            // the middle one square on, and one either side turned to it. Their corners square.
            let (half, gap_x, side) = (31.0 * unit, 8.0 * unit, 38.0 * unit);
            let (up, down) = (16.0 * unit, 19.0 * unit);
            let panel = |pts: [(f32, f32); 4], top: [f32; 4], bottom: [f32; 4]| -> R<()> {
                let path = factory.CreatePathGeometry().map_err(w)?;
                let sink = path.Open().map_err(w)?;
                sink.BeginFigure(D2D_POINT_2F { X: pts[0].0, Y: pts[0].1 }, D2D1_FIGURE_BEGIN_FILLED);
                for p in &pts[1..] {
                    sink.AddLine(D2D_POINT_2F { X: p.0, Y: p.1 });
                }
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                sink.Close().map_err(w)?;
                let y0 = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min);
                let y1 = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max);
                let stops = [D2D1_GRADIENT_STOP { position: 0.0, color: D2D1_COLOR_F { r: top[0], g: top[1], b: top[2], a: top[3] } }, D2D1_GRADIENT_STOP { position: 1.0, color: D2D1_COLOR_F { r: bottom[0], g: bottom[1], b: bottom[2], a: bottom[3] } }];
                let stops = dc.CreateGradientStopCollection(&stops, D2D1_COLOR_SPACE_SRGB, D2D1_COLOR_SPACE_SRGB, D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_EXTEND_MODE_CLAMP, D2D1_COLOR_INTERPOLATION_MODE_STRAIGHT).map_err(w)?;
                let fill = dc
                    .CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: D2D_POINT_2F { X: 0.0, Y: y0 }, endPoint: D2D_POINT_2F { X: 0.0, Y: y1 } }, None, &stops)
                    .map_err(w)?;
                dc.FillGeometry(&path, &fill.cast::<ID2D1Brush>().map_err(w)?, None);
                Ok(())
            };
            panel([(cx - half, horizon - up), (cx + half, horizon - up), (cx + half, horizon + down), (cx - half, horizon + down)], [0.97, 0.98, 1.0, 1.0], [0.74, 0.83, 1.0, 0.94])?;
            for s in [-1.0f32, 1.0] {
                let (inner, outer) = (cx + s * (half + gap_x), cx + s * (half + gap_x + side));
                let (k_in, k_out) = (1.08, 1.34);
                panel(
                    [(inner, horizon - up * k_in), (outer, horizon - up * k_out), (outer, horizon + down * k_out), (inner, horizon + down * k_in)],
                    [0.44, 0.52, 0.66, 1.0],
                    [0.29, 0.36, 0.52, 1.0],
                )?;
            }
            // The arc they stand on: a hairline under them, along the way their feet go, fading out at its ends.
            let reach = half + gap_x + side + 16.0 * unit;
            let (mid_y, end_y) = (horizon + down + 7.0 * unit, horizon + down * 1.34 + 11.0 * unit);
            let path = factory.CreatePathGeometry().map_err(w)?;
            let sink = path.Open().map_err(w)?;
            sink.BeginFigure(D2D_POINT_2F { X: cx - reach, Y: end_y }, D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: D2D_POINT_2F { X: cx, Y: 2.0 * mid_y - end_y }, point2: D2D_POINT_2F { X: cx + reach, Y: end_y } });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close().map_err(w)?;
            let stops = [
                D2D1_GRADIENT_STOP { position: 0.0, color: D2D1_COLOR_F { r: 0.7, g: 0.8, b: 1.0, a: 0.0 } },
                D2D1_GRADIENT_STOP { position: 0.5, color: D2D1_COLOR_F { r: 0.8, g: 0.88, b: 1.0, a: 0.62 } },
                D2D1_GRADIENT_STOP { position: 1.0, color: D2D1_COLOR_F { r: 0.7, g: 0.8, b: 1.0, a: 0.0 } },
            ];
            let stops = dc.CreateGradientStopCollection(&stops, D2D1_COLOR_SPACE_SRGB, D2D1_COLOR_SPACE_SRGB, D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_EXTEND_MODE_CLAMP, D2D1_COLOR_INTERPOLATION_MODE_STRAIGHT).map_err(w)?;
            let along = dc
                .CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: D2D_POINT_2F { X: cx - reach, Y: 0.0 }, endPoint: D2D_POINT_2F { X: cx + reach, Y: 0.0 } }, None, &stops)
                .map_err(w)?;
            dc.DrawGeometry(&path, &along, (1.2 * unit).max(1.0), None);
            let ink = dc.CreateSolidColorBrush(&D2D1_COLOR_F { r: 0.9, g: 0.94, b: 1.0, a: 0.97 }, None).map_err(w)?;
            dc.DrawTextLayout(D2D_POINT_2F { X: (wide - word_w) / 2.0, Y: pad + mark_h + gap }, &layout, &ink, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
            Ok(())
        })?;
        Ok((surface, wide, tall))
    }

    /// The glow about a TV, for a nine-grid to put about any TV: a square of `reach` pixels each way about a middle of two, which is
    /// left clear (the TV's), the glow fading out from its edge, and a fine line of light along the edge itself, `line` pixels.
    pub fn ring(&self, reach: f32, line: f32) -> R<CompositionDrawingSurface> {
        let (side, pixels) = ring_pixels(reach, line);
        let surface = self.surface(side as f32, side as f32)?;
        self.draw(&surface, |dc| unsafe {
            let props = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_NONE, ..Default::default() };
            let bitmap = dc.CreateBitmap(D2D_SIZE_U { width: side, height: side }, Some(pixels.as_ptr().cast()), side * 4, &props).map_err(w)?;
            let all = D2D_RECT_F { left: 0.0, top: 0.0, right: side as f32, bottom: side as f32 };
            dc.DrawBitmap(&bitmap, Some(&all), 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None);
            Ok(())
        })?;
        Ok(surface)
    }

    /// A film's stand-in for a stream's picture, `t` seconds in: a sky of `hue`, a ball going round, and `name` big.
    pub fn stand_in(&self, surface: &CompositionDrawingSurface, (wide, tall): (f32, f32), name: &str, hue: f32, t: f32) -> R<()> {
        let laid = self.lines(&[Line { text: name, size: tall * 0.2, weight: 700, color: [1.0, 1.0, 1.0, 0.9] }], wide)?;
        self.draw(surface, |dc| unsafe {
            let (top, bottom) = (rgb(hue, 0.55, 0.42), rgb(hue + 0.08, 0.7, 0.16));
            let stops = [D2D1_GRADIENT_STOP { position: 0.0, color: top }, D2D1_GRADIENT_STOP { position: 1.0, color: bottom }];
            let stops = dc.CreateGradientStopCollection(&stops, D2D1_COLOR_SPACE_SRGB, D2D1_COLOR_SPACE_SRGB, D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_EXTEND_MODE_CLAMP, D2D1_COLOR_INTERPOLATION_MODE_STRAIGHT).map_err(w)?;
            let sky = dc
                .CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: D2D_POINT_2F { X: 0.0, Y: 0.0 }, endPoint: D2D_POINT_2F { X: 0.0, Y: tall } }, Some(&D2D1_BRUSH_PROPERTIES { opacity: 1.0, transform: Matrix3x2::identity() }), &stops)
                .map_err(w)?;
            dc.FillRectangle(&D2D_RECT_F { left: 0.0, top: 0.0, right: wide, bottom: tall }, &sky);
            let ground = dc.CreateSolidColorBrush(&rgb(hue + 0.45, 0.35, 0.1), None).map_err(w)?;
            dc.FillRectangle(&D2D_RECT_F { left: 0.0, top: tall * 0.78, right: wide, bottom: tall }, &ground);
            let ball = dc.CreateSolidColorBrush(&rgb(hue + 0.5, 0.9, 0.62), None).map_err(w)?;
            let (a, r) = (t * 1.7 + hue * 6.0, tall * 0.07);
            let (x, y) = (wide * (0.5 + 0.36 * a.cos()), tall * (0.5 + 0.22 * (a * 2.0).sin()));
            dc.FillEllipse(&D2D1_ELLIPSE { point: D2D_POINT_2F { X: x, Y: y }, radiusX: r, radiusY: r }, &ball);
            let white = dc.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 0.92 }, None).map_err(w)?;
            if let Some((layout, _, h)) = laid.first() {
                dc.DrawTextLayout(D2D_POINT_2F { X: 0.0, Y: tall * 0.42 - h / 2.0 }, layout, &white, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
            }
            Ok(())
        })
    }
}

/// Direct3D's device, on the graphics card if there's one, and Direct2D's on it.
fn devices() -> R<(ID3D11Device, ID2D1Device)> {
    let d3d = device(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| device(D3D_DRIVER_TYPE_WARP))?;
    let dxgi: IDXGIDevice = d3d.cast().map_err(w)?;
    let d2d = unsafe { D2D1CreateDevice(&dxgi, None) }.map_err(|e| format!("Direct2D: {e}"))?;
    Ok((d3d, d2d))
}

fn device(kind: D3D_DRIVER_TYPE) -> R<ID3D11Device> {
    let mut device = None;
    unsafe { D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, None) }.map_err(|e| format!("a Direct3D device: {e}"))?;
    device.ok_or_else(|| "a Direct3D device".to_string())
}

/// The glow about a TV's edge, as pixels (blue, green, red, alpha, premultiplied, row after row) of a square `reach` each way about a
/// middle of two, and its side: from the line at the edge outwards, a cold light fading as it goes, and nothing inside.
pub fn ring_pixels(reach: f32, line: f32) -> (u32, Vec<u8>) {
    let g = reach.ceil().max(2.0) as u32;
    let side = g * 2 + 2;
    let (lo, hi) = (g as f32, (g + 2) as f32);
    let mut out = vec![0u8; (side * side * 4) as usize];
    for y in 0..side {
        for x in 0..side {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (dx, dy) = ((lo - px).max(px - hi).max(0.0), (lo - py).max(py - hi).max(0.0));
            let d = dx.hypot(dy);
            if d <= 0.0 {
                continue;
            }
            // The glow: strongest at the edge, gone at `reach`, falling off softly; and the line over it, its outer side smoothed.
            let t = (d / reach).min(1.0);
            let glow = 0.72 * (1.0 - t).powf(2.0);
            let edge = (line + 0.5 - d).clamp(0.0, 1.0) * 0.92;
            let (glow_c, edge_c) = ([150.0, 190.0, 255.0], [228.0, 238.0, 255.0]);
            let a = edge + glow * (1.0 - edge);
            let mix = |i: usize| (edge_c[i] * edge + glow_c[i] * glow * (1.0 - edge)).round().clamp(0.0, 255.0) as u8;
            let at = ((y * side + x) * 4) as usize;
            out[at..at + 4].copy_from_slice(&[mix(2), mix(1), mix(0), (a * 255.0).round().clamp(0.0, 255.0) as u8]);
        }
    }
    (side, out)
}

/// A colour from its hue (0 to 1, round), saturation and lightness.
pub fn rgb(hue: f32, sat: f32, light: f32) -> D2D1_COLOR_F {
    let h = hue.rem_euclid(1.0) * 6.0;
    let c = (1.0 - (2.0 * light - 1.0).abs()) * sat;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = light - c / 2.0;
    D2D1_COLOR_F { r: r + m, g: g + m, b: b + m, a: 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glow_leaves_the_tv_clear_is_brightest_at_its_edge_and_fades_out() {
        let (side, px) = ring_pixels(30.0, 1.5);
        assert_eq!(side, 62);
        let alpha = |x: u32, y: u32| px[((y * side + x) * 4 + 3) as usize];
        // The middle's the TV's, clear; its edge the line; and outwards, less and less, nothing at the far edge.
        assert_eq!((alpha(30, 30), alpha(31, 31)), (0, 0));
        assert!(alpha(29, 31) > 200, "{}", alpha(29, 31));
        let out: Vec<u8> = (0..29).rev().map(|x| alpha(x, 31)).collect();
        assert!(out.windows(2).all(|p| p[1] <= p[0]), "{out:?}");
        assert_eq!(alpha(0, 31), 0);
        // Premultiplied: no colour over its alpha.
        assert!(px.chunks(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]));
        // The corners round off about the TV's square corner.
        assert!(alpha(20, 20) < alpha(20, 31));
    }
}
