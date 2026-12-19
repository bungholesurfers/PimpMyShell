//! The composite signal on the graphics card: composite.rs's chain as shaders (composite.hlsl), the same taps and the same sums,
//! on the device the feed's surface is presented with (pms-draw's straight.rs, `held`), never one of its own, only while that's there. What
//! it makes stays there: the raster of each phase of the four-field sequence (composite.rs's `parities`), each line decoded in its
//! own field's colour frame, is a texture the card's surface copies from (straight.rs's `present_frame`), never read back, so
//! nothing ever waits on the graphics card. Its work is handed over with the device's lock held and let go,
//! as every set's present is.
//!
//! The processor's chain (composite.rs) draws what it can't: with no device; with a software one (Windows' Basic Render Driver);
//! while its shaders compile; and for a while after anything fails (a minute, then twice as long each time, up to an hour). Each
//! is said in the log, once. All of that is pms-draw's `Life`, as every renderer on the graphics card has it: its shaders compiled
//! once a version and kept in `%LOCALAPPDATA%\PimpMyShell\studio\shaders` (in a test, nowhere), and kept in the process too, so that the
//! card opened again draws on the graphics card from its first frame. What it holds of the device (~17 MB of textures) it lets go
//! of while today's signal is on (`let_go`, analog.rs), and makes again when a composite one comes back.

use std::sync::Arc;
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, D3D11_SRV_DIMENSION_BUFFER};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R32G32_FLOAT, DXGI_FORMAT_R32G32B32A32_FLOAT};

use super::{Book, Chip, Decoder, K0, KERNELS, N4, Tuner, runs, widen};
use crate::feed::{FEED_H, FEED_W, Rect, SCREEN_H, SCREEN_W};
use pms_draw::gpu::{Life, OnCard, Shaders, as_bytes, buffer, pixel_shader, target, texture, vertex_shader, view};
use pms_draw::straight::Gpu;

/// The shaders' entry points and what they're compiled for: Direct3D 10's, which any graphics card Windows 11 runs on has.
const STAGES: [(&str, &str); 8] = [("whole_vs", "vs_4_0"), ("sample_ps", "ps_4_0"), ("modulate_ps", "ps_4_0"), ("channel_ps", "ps_4_0"), ("bands_ps", "ps_4_0"), ("separate_ps", "ps_4_0"), ("demod_ps", "ps_4_0"), ("output_ps", "ps_4_0")];

/// The shaders' source: composite.rs's sizes and levels, then composite.hlsl.
fn source() -> String {
    let defines = format!(
        "#define N4 {N4}\n#define K0 {K0}\n#define FEED_W {FEED_W}\n#define FEED_H {FEED_H}\n#define SCREEN_W {SCREEN_W}\n#define SCREEN_H {SCREEN_H}\n#define LEFT {:?}\n#define RIGHT {:?}\n#define EDGE {:?}\n#define SETUP {:?}\n#define SPAN {:?}\n#define LIKE {:?}\n",
        super::LEFT,
        super::RIGHT,
        super::EDGE,
        super::SETUP,
        super::SPAN,
        super::LIKE
    );
    format!("{defines}{}", include_str!("composite.hlsl"))
}

/// The constants a frame's drawn with: as composite.hlsl's `Signal` declares them, which this has to match.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Consts {
    enc_i: [i32; 4],
    enc_q: [i32; 4],
    channel: [i32; 4],
    luma_band: [i32; 4],
    chroma_band: [i32; 4],
    chroma_low: [i32; 4],
    scaler: [i32; 4],
    chroma_scaler: [i32; 4],
    fix: [f32; 4],
    adc: [f32; 4],
    frame: [f32; 4],
}

/// Every filter's taps in one buffer, and where each is: what both decoders need.
struct Taps {
    all: Vec<f32>,
    enc_i: [i32; 4],
    enc_q: [i32; 4],
    /// Through each tuner (by `Tuner`).
    channel: [[i32; 4]; 2],
    /// Each chip's (the Bt878's, the comb's): its luma band, chroma band, chroma low-pass and scalers.
    chips: [[[i32; 4]; 5]; 2],
}

impl Taps {
    fn new() -> Taps {
        let k = &*KERNELS;
        let mut all = Vec::new();
        let put = |all: &mut Vec<f32>, f: &super::Fir| -> [i32; 4] {
            let at = all.len() as i32;
            all.extend_from_slice(&f.taps);
            [at, f.taps.len() as i32, f.centre as i32, 0]
        };
        let (enc_i, enc_q) = (put(&mut all, &k.enc_i), put(&mut all, &k.enc_q));
        let channel = [put(&mut all, &k.channel[0]), put(&mut all, &k.channel[1])];
        let chip = |all: &mut Vec<f32>, c: &Chip| -> [[i32; 4]; 5] {
            let (lb, cb, cl) = (put(all, &c.luma_band), put(all, &c.chroma_band), put(all, &c.chroma_low));
            let scaler = |all: &mut Vec<f32>, taps: &[Vec<f32>]| {
                let at = all.len() as i32;
                for phase in taps {
                    all.extend_from_slice(phase);
                }
                [at, taps[0].len() as i32, c.scaler_from as i32, 0]
            };
            let (luma, chroma) = (scaler(all, &c.scaler), scaler(all, &c.chroma_scaler));
            [lb, cb, cl, luma, chroma]
        };
        let chips = [chip(&mut all, &k.notch), chip(&mut all, &k.comb)];
        Taps { all, enc_i, enc_q, channel, chips }
    }

    /// The constants output frame `n` is drawn with: each field's colour frame's sign, by its lines' parity.
    fn consts(&self, tuner: Tuner, decoder: Decoder, n: u64) -> Consts {
        // Which chip's taps, and the decoder as the shaders know it: 0 the notch, 1 the comb, 2 the notch with its chroma comb.
        let (chip, which, said) = match decoder {
            Decoder::Notch => (&KERNELS.notch, 0, 0.0),
            Decoder::Comb => (&KERNELS.comb, 1, 1.0),
            Decoder::NotchComb => (&KERNELS.notch, 0, 2.0),
        };
        let [luma_band, chroma_band, chroma_low, scaler, chroma_scaler] = self.chips[which];
        let adc = chip.adc;
        Consts {
            enc_i: self.enc_i,
            enc_q: self.enc_q,
            channel: self.channel[tuner as usize],
            luma_band,
            chroma_band,
            chroma_low,
            scaler,
            chroma_scaler,
            fix: chip.chroma_fix[tuner as usize],
            adc: [adc.levels, adc.low, adc.high, (adc.high - adc.low) / (adc.levels - 1.0)],
            frame: [super::frame_sign(super::parities(n)[0]), said, super::frame_sign(super::parities(n)[1]), 0.0],
        }
    }
}

/// The composite signal on the graphics card, or not: whatever it holds of the device goes when this does.
pub(crate) struct GpuSignal {
    life: Life<Drawing>,
}

impl GpuSignal {
    /// Its shaders kept in `%LOCALAPPDATA%\PimpMyShell\studio\shaders` (in a test, nowhere).
    pub fn new() -> GpuSignal {
        GpuSignal { life: Life::new("the feed's composite signal", "made", Shaders { name: "composite", source: source(), stages: &STAGES }) }
    }

    /// Rows of the screen's signal changed (`rows`, and each phase's raster `reach` either side of them): what it keeps of
    /// them is out of date. (With nothing on a device, there's nothing to keep: what it makes next, it makes whole.)
    pub fn mark(&mut self, rows: &[bool], reach: usize) {
        if let Some(d) = self.life.made() {
            d.book.mark(rows, reach);
        }
    }

    /// Every phase's raster is to be decoded again (another decoder); what was received stays.
    #[cfg(test)]
    pub fn redecode(&mut self) {
        if let Some(d) = self.life.made() {
            d.book.restale();
        }
    }

    /// Everything's to be sent again, and decoded again (another tuner).
    pub fn resend(&mut self) {
        if let Some(d) = self.life.made() {
            d.book = Book::new(4);
        }
    }

    /// Lets go of everything it holds on the device (today's signal is on): made again, and drawn whole, when it's next wanted.
    pub fn let_go(&mut self) {
        self.life.let_go();
    }

    /// Whether it can draw now, on the device there is (made there, if so; what it needs that isn't so seen to, for later).
    pub fn ready(&mut self) -> bool {
        self.life.ready()
    }

    /// Output frame `n` drawn with `decoder`, from `screen` (the latest, whole: only the rows it hasn't had go to the device): the
    /// lines of its raster that changed since it was last drawn, or None if it can't draw (the processor's to, then).
    pub fn draw(&mut self, screen: &[u8], tuner: Tuner, decoder: Decoder, n: u64) -> Option<Vec<Rect>> {
        if screen.len() != SCREEN_W * SCREEN_H * 4 || !self.life.ready() {
            return None;
        }
        let drawing = self.life.made()?;
        match drawing.draw(screen, tuner, decoder, n) {
            Ok(parts) => {
                self.life.say("drawn", || "TV: the feed's first composite picture from the graphics card".into());
                Some(parts)
            }
            Err(e) => {
                self.life.fail(&e);
                None
            }
        }
    }

    /// Its raster of output frame `n`, on its device: for the feed's surface to copy.
    pub fn raster(&self, n: u64) -> Option<(&Arc<Gpu>, &ID3D11Texture2D)> {
        self.life.made_ref().map(|d| (&d.gpu, &d.out[(n % 4) as usize].0))
    }

    /// Whether it holds anything on a device.
    #[cfg(test)]
    pub fn holds(&self) -> bool {
        self.life.made_ref().is_some()
    }
}

#[cfg(test)]
impl GpuSignal {
    /// One on `gpu` (a test's), its shaders compiled, and ready to draw if it can be.
    pub fn on(gpu: Arc<Gpu>) -> GpuSignal {
        let mut g = GpuSignal::new();
        g.give(Some(gpu));
        g.life.settle();
        g
    }

    /// It draws on `gpu` (a test's) from now; on none, none at all.
    pub fn give(&mut self, gpu: Option<Arc<Gpu>>) {
        self.life.give_device(gpu);
    }

    pub fn is_ready(&self) -> bool {
        self.life.made_ref().is_some()
    }

    /// Its raster of output frame `n`, read back: for comparing with the processor's.
    pub fn read_back(&self, n: u64) -> Vec<u8> {
        let d = self.life.made_ref().unwrap();
        let staging = texture(d.gpu.device(), (FEED_W as u32, FEED_H as u32), DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_USAGE_STAGING, D3D11_BIND_FLAG(0), D3D11_CPU_ACCESS_READ.0 as u32).unwrap();
        let c = d.gpu.context().unwrap();
        let mut out = vec![0u8; FEED_W * FEED_H * 4];
        unsafe {
            c.CopyResource(&staging, &d.out[(n % 4) as usize].0);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            c.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).unwrap();
            for (y, row) in out.as_chunks_mut::<{ FEED_W * 4 }>().0.iter_mut().enumerate() {
                row.copy_from_slice(std::slice::from_raw_parts(mapped.pData.cast::<u8>().add(y * mapped.RowPitch as usize), FEED_W * 4));
            }
            c.Unmap(&staging, 0);
        }
        out
    }
}

/// A pass: its shader (of `ps`), what it draws on and how big that is, the runs of rows it draws, and which of what's read it
/// writes (none: past them).
type Pass<'a> = (usize, &'a ID3D11RenderTargetView, (f32, f32), &'a [(usize, usize)], usize);

/// A texture it draws on, and reads from.
struct Plane(ID3D11Texture2D, ID3D11RenderTargetView, ID3D11ShaderResourceView);

impl Plane {
    fn new(device: &ID3D11Device, size: (u32, u32), format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT) -> windows_core::Result<Plane> {
        let both = D3D11_BIND_FLAG(D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0);
        let t = texture(device, size, format, D3D11_USAGE_DEFAULT, both, 0)?;
        Ok(Plane(t.clone(), target(device, &t)?, view(device, &t)?))
    }
}

/// Everything made on a device for the signal, kept for as long as it's that device.
struct Drawing {
    gpu: Arc<Gpu>,
    vs: ID3D11VertexShader,
    /// sample, modulate, channel, bands, separate, demod, output.
    ps: [ID3D11PixelShader; 7],
    raster: ID3D11RasterizerState,
    consts: ID3D11Buffer,
    taps: ID3D11ShaderResourceView,
    tap_places: Taps,
    screen: (ID3D11Texture2D, ID3D11ShaderResourceView),
    /// The line at 4fsc, four numbers a sample and two (each scratch); what was received (kept); and each phase's raster.
    four: Plane,
    two: Plane,
    rx: Plane,
    out: [Plane; 4],
    /// What of the screen it has, and which lines of each phase's raster are up to date.
    book: Book,
    /// With `PMS_FEED_TIMING` set: how long the graphics card takes over each frame, said in the log now and then.
    timing: Option<Timing>,
}

/// The graphics card's own clock round each frame's work, as timestamp queries, read a few frames later without waiting.
struct Timing {
    sets: Vec<(ID3D11Query, ID3D11Query, ID3D11Query, bool)>,
    next: usize,
    /// Frames and milliseconds since it was last said, and when that was.
    frames: u32,
    ms: f64,
    since: Instant,
}

impl Timing {
    fn new(d: &ID3D11Device) -> Option<Timing> {
        std::env::var_os("PMS_FEED_TIMING")?;
        let query = |q: D3D11_QUERY| {
            let mut made = None;
            unsafe { d.CreateQuery(&D3D11_QUERY_DESC { Query: q, MiscFlags: 0 }, Some(&mut made)) }.ok()?;
            made
        };
        let sets = (0..8).map(|_| Some((query(D3D11_QUERY_TIMESTAMP_DISJOINT)?, query(D3D11_QUERY_TIMESTAMP)?, query(D3D11_QUERY_TIMESTAMP)?, false))).collect::<Option<Vec<_>>>()?;
        Some(Timing { sets, next: 0, frames: 0, ms: 0.0, since: Instant::now() })
    }

    /// What's come back of frames before, taken, without waiting for any.
    fn collect(&mut self, c: &ID3D11DeviceContext) {
        for (disjoint, start, end, out) in &mut self.sets {
            if !*out {
                continue;
            }
            let mut d = D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default();
            let (mut a, mut b) = (0u64, 0u64);
            let flag = D3D11_ASYNC_GETDATA_DONOTFLUSH.0 as u32;
            let got = unsafe {
                c.GetData(&*disjoint, Some((&raw mut d).cast()), size_of_val(&d) as u32, flag).is_ok()
                    && c.GetData(&*start, Some((&raw mut a).cast()), 8, flag).is_ok()
                    && c.GetData(&*end, Some((&raw mut b).cast()), 8, flag).is_ok()
            };
            if got && a != 0 && b != 0 {
                *out = false;
                if !d.Disjoint.as_bool() && d.Frequency > 0 {
                    self.frames += 1;
                    self.ms += b.saturating_sub(a) as f64 * 1000.0 / d.Frequency as f64;
                }
            }
        }
        if self.since.elapsed() >= Duration::from_secs(10) && self.frames > 0 {
            let s = self.since.elapsed().as_secs_f64();
            crate::log(format!("TV: the feed's composite signal on the graphics card: {} frames in {s:.0} s, {:.3} ms each, {:.2} ms a second", self.frames, self.ms / f64::from(self.frames), self.ms / s));
            (self.frames, self.ms, self.since) = (0, 0.0, Instant::now());
        }
    }
}

impl OnCard for Drawing {
    fn make(gpu: Arc<Gpu>, blobs: &[Vec<u8>]) -> Result<Drawing, String> {
        let d = gpu.device();
        let made = (|| -> windows_core::Result<Drawing> {
            let none = windows_core::Error::empty;
            let vs = vertex_shader(d, &blobs[0])?;
            let ps = blobs[1..].iter().map(|blob| pixel_shader(d, blob)).collect::<windows_core::Result<Vec<_>>>()?;
            let mut raster = None;
            let rd = D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, DepthClipEnable: true.into(), ScissorEnable: true.into(), ..Default::default() };
            unsafe { d.CreateRasterizerState(&rd, Some(&mut raster))? };
            let consts = buffer(d, size_of::<Consts>() as u32, D3D11_USAGE_DEFAULT, D3D11_BIND_CONSTANT_BUFFER, 0, None)?;
            let tap_places = Taps::new();
            let taps_buffer = buffer(d, (tap_places.all.len() * 4) as u32, D3D11_USAGE_IMMUTABLE, D3D11_BIND_SHADER_RESOURCE, 0, Some(as_bytes(&tap_places.all)))?;
            let desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_R32_FLOAT,
                ViewDimension: D3D11_SRV_DIMENSION_BUFFER,
                Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 { Buffer: D3D11_BUFFER_SRV { Anonymous1: D3D11_BUFFER_SRV_0 { FirstElement: 0 }, Anonymous2: D3D11_BUFFER_SRV_1 { NumElements: tap_places.all.len() as u32 } } },
            };
            let mut taps = None;
            unsafe { d.CreateShaderResourceView(&taps_buffer, Some(&desc), Some(&mut taps))? };
            let screen = texture(d, (SCREEN_W as u32, SCREEN_H as u32), DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_USAGE_DEFAULT, D3D11_BIND_SHADER_RESOURCE, 0)?;
            let screen_view = view(d, &screen)?;
            let line = (N4 as u32, FEED_H as u32);
            let feed = (FEED_W as u32, FEED_H as u32);
            Ok(Drawing {
                gpu: gpu.clone(),
                vs,
                ps: ps.try_into().map_err(|_| none())?,
                raster: raster.ok_or_else(none)?,
                consts,
                taps: taps.ok_or_else(none)?,
                tap_places,
                screen: (screen, screen_view),
                four: Plane::new(d, line, DXGI_FORMAT_R32G32B32A32_FLOAT)?,
                two: Plane::new(d, line, DXGI_FORMAT_R32G32_FLOAT)?,
                rx: Plane::new(d, line, DXGI_FORMAT_R32G32_FLOAT)?,
                out: [Plane::new(d, feed, DXGI_FORMAT_B8G8R8A8_UNORM)?, Plane::new(d, feed, DXGI_FORMAT_B8G8R8A8_UNORM)?, Plane::new(d, feed, DXGI_FORMAT_B8G8R8A8_UNORM)?, Plane::new(d, feed, DXGI_FORMAT_B8G8R8A8_UNORM)?],
                book: Book::new(4),
                timing: Timing::new(d),
            })
        })();
        made.map_err(|e| format!("its shaders, states and textures: {e}"))
    }

    fn gpu(&self) -> &Arc<Gpu> {
        &self.gpu
    }

    /// The screen, the line's three planes at 4fsc, each phase's raster, and the taps.
    fn memory(&self) -> usize {
        SCREEN_W * SCREEN_H * 4 + N4 * FEED_H * (16 + 8 + 8) + 4 * FEED_W * FEED_H * 4 + self.tap_places.all.len() * 4
    }
}

impl Drawing {
    fn draw(&mut self, screen: &[u8], tuner: Tuner, decoder: Decoder, n: u64) -> Result<Vec<Rect>, String> {
        let unsent = self.book.unsent();
        let p = (n % 4) as usize;
        let stale = self.book.stale(p, |_| true);
        let consts = self.tap_places.consts(tuner, decoder, n);
        let sent = runs(&unsent);
        let decoded = runs(&stale);
        // The comb compares each line's bands with its field neighbours'; the chroma comb evens each line's colour out with the one
        // before it in its field, which is separated and demodulated too.
        let banded = runs(&widen(&stale, decoder.reach()));
        let separated = if decoder == Decoder::NotchComb { banded.clone() } else { decoded.clone() };
        if sent.is_empty() && decoded.is_empty() {
            return Ok(Vec::new());
        }
        let c = self.gpu.context()?;
        let mut timed = None;
        if let Some(t) = &mut self.timing {
            t.collect(&c);
            let at = t.next;
            if !t.sets[at].3 {
                t.next = (at + 1) % t.sets.len();
                let (disjoint, start, ..) = &t.sets[at];
                unsafe {
                    c.Begin(disjoint);
                    c.End(start);
                }
                timed = Some(at);
            }
        }
        unsafe {
            // The rows of the screen it hasn't had.
            for &(from, to) in &sent {
                let part = D3D11_BOX { left: 0, top: from as u32, front: 0, right: SCREEN_W as u32, bottom: to.min(SCREEN_H) as u32, back: 1 };
                c.UpdateSubresource(&self.screen.0, 0, Some(&part), screen[from * SCREEN_W * 4..].as_ptr().cast(), (SCREEN_W * 4) as u32, 0);
            }
            c.UpdateSubresource(&self.consts, 0, None, (&raw const consts).cast(), 0, 0);
            c.PSSetConstantBuffers(0, Some(&[Some(self.consts.clone())]));
            c.RSSetState(&self.raster);
            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.IASetInputLayout(None);
            c.VSSetShader(&self.vs, None);
            c.OMSetDepthStencilState(None, 0);
            c.OMSetBlendState(None, None, u32::MAX);
            let line = (N4 as f32, FEED_H as f32);
            let feed = (FEED_W as f32, FEED_H as f32);
            let passes: [Pass; 7] = [
                (0, &self.four.1, line, &sent, 1),
                (1, &self.two.1, line, &sent, 2),
                (2, &self.rx.1, line, &sent, 3),
                (3, &self.four.1, line, &banded, 1),
                (4, &self.two.1, line, &separated, 2),
                (5, &self.four.1, line, &separated, 1),
                (6, &self.out[p].1, feed, &decoded, usize::MAX),
            ];
            for (shader, target, (tw, th), rows, writes) in passes {
                if rows.is_empty() {
                    continue;
                }
                // What it reads, all but what it writes.
                let mut reads = [Some(self.screen.1.clone()), Some(self.four.2.clone()), Some(self.two.2.clone()), Some(self.rx.2.clone()), Some(self.taps.clone())];
                if writes < reads.len() {
                    reads[writes] = None;
                }
                c.PSSetShaderResources(0, Some(&[None, None, None, None, None]));
                c.OMSetRenderTargets(Some(&[Some(target.clone())]), None);
                c.PSSetShaderResources(0, Some(&reads));
                c.PSSetShader(&self.ps[shader], None);
                c.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: tw, Height: th, MinDepth: 0.0, MaxDepth: 1.0 }]));
                for &(from, to) in rows {
                    c.RSSetScissorRects(Some(&[windows::Win32::Foundation::RECT { left: 0, top: from as i32, right: tw as i32, bottom: to as i32 }]));
                    c.Draw(3, 0);
                }
            }
            c.PSSetShaderResources(0, Some(&[None, None, None, None, None]));
            c.OMSetRenderTargets(None, None);
            if let (Some(at), Some(t)) = (timed, &mut self.timing) {
                let (disjoint, _, end, out) = &mut t.sets[at];
                c.End(&*end);
                c.End(&*disjoint);
                *out = true;
            }
            c.Flush();
        }
        drop(c);
        Ok(decoded.iter().map(|&(from, to)| Rect::new(0, from, FEED_W, to - from)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::super::Composite;
    use super::*;
    use crate::feed::analog::tests::{bars, hash, screen};

    /// On Windows' software device (WARP), which every machine has: the graphics card's rasters are the processor's, near enough
    /// (floats round as they will on each), for every choice and every phase of the four-field sequence.
    #[test]
    fn the_graphics_cards_signal_is_the_processors() {
        let warp = pms_draw::straight::warp().unwrap();
        let mut g = GpuSignal::on(warp);
        assert!(g.is_ready(), "its shaders compile, and it's made");
        let screens = [screen(bars), screen(|x, y| {
            let h = hash(x, y, 11);
            [h as u8, (h >> 8) as u8, (h >> 16) as u8]
        })];
        for (tuner, decoder) in super::super::tests::CHOICES {
            let mut cpu = Composite::new(tuner, decoder);
            g.redecode();
            g.resend();
            for (n, s) in screens.iter().enumerate() {
                let all = vec![true; FEED_H];
                cpu.mark(&all);
                g.mark(&all, decoder.reach());
                for frame in (0..4).map(|i| n as u64 * 3 + i) {
                    let a = cpu.draw(s, frame);
                    let b = g.draw(s, tuner, decoder, frame).expect("drawn");
                    assert_eq!(a, b, "{tuner:?} {decoder:?}: the same lines");
                    let (want, got) = (cpu.raster(frame), g.read_back(frame));
                    let diffs: Vec<i32> = want.iter().zip(&got).map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs()).collect();
                    let worst = diffs.iter().max().copied().unwrap_or(0);
                    let mean = diffs.iter().map(|d| f64::from(*d)).sum::<f64>() / diffs.len() as f64;
                    assert!(worst <= 3 && mean < 0.05, "{tuner:?} {decoder:?} screen {n} frame {frame}: worst {worst}, mean {mean}");
                }
            }
        }
    }
}
