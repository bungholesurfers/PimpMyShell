//! Where a player's frames go, at the size the screen wants. The player draws each frame FINE times bigger each way onto the
//! target's texture; the GPU averages it down and it's presented straight to the taskbar (or, until Explorer shows that, read
//! back into the screen's memory).

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Instant;

use pms_screen::Screen;
use windows::Graphics::DirectX::Direct3D11::IDirect3DSurface;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::DirectComposition::DCompositionCreateSurfaceHandle;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_MAP_READ,
    D3D11_MAPPED_SUBRESOURCE, D3D11_RESOURCE_MISC_GENERATE_MIPS, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    D3D11_USAGE_STAGING, D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11ShaderResourceView, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIDevice, IDXGIFactoryMedia,
    IDXGISurface, IDXGISwapChain1,
};
use windows::Win32::System::WinRT::Direct3D11::CreateDirect3D11SurfaceFromDXGISurface;
use windows_core::Interface;

use crate::{R, say, w};

/// How many times finer than the screen a frame is drawn, each way, before it's averaged down: a power of two.
pub(crate) const FINE: u32 = 4;
/// The mip levels that takes: one for each halving, and the one it starts from. The last is the size wanted.
pub(crate) const LEVELS: u32 = FINE.trailing_zeros() + 1;
const _: () = assert!(FINE.is_power_of_two() && FINE > 1);

/// Where frames go at the size that's wanted. Windows' player draws each frame FINE times bigger each way onto `drawn`; then,
/// where it can (`mips`), the GPU averages it down: it's copied into a texture with mip levels, which the GPU makes (the last
/// level is the 4×4 average, the size wanted), and only that's read back. Where it can't, the whole big frame is read back and
/// averaged here, on the CPU.
///
/// What the CPU spends on a frame (2026-11-17, 85×48, NVIDIA): ~6 million cycles with the frame averaged here, ~4 with the GPU
/// averaging. Most of what's left is Windows' player's own copy, the same whatever the size: its device isn't ours, so it makes
/// a shared texture, draws on that and copies it over to `drawn`, a new one every frame, which it lets go of.
///
/// `drawn` isn't shared itself, though the player would draw straight onto one that was, for ~1 million cycles less: it opens
/// a shared texture of ours again every frame and never lets go of what it opened, so the process's video memory grows by a
/// frame's worth each frame, 19 MB a second at 60 (0.1.8, 2026-11-18: 1.8 GB a set after a while, with a keyed mutex or an
/// NT handle alike).
pub(crate) struct Target {
    width: u32,
    height: u32,
    pub(crate) surface: IDirect3DSurface,
    pub(crate) drawn: ID3D11Texture2D,
    /// The texture with mip levels and its view, for the GPU to average with: None where it's done here. (The player won't draw
    /// on one itself: a level's own surface isn't one it takes.)
    mips: Option<(ID3D11Texture2D, ID3D11ShaderResourceView)>,
    readable: ID3D11Texture2D,
    out: Vec<u8>,
}

impl Target {
    /// The size it's drawn at, FINE times the screen's each way.
    pub(crate) fn fine(&self) -> (u32, u32) {
        (self.width * FINE, self.height * FINE)
    }
}

pub(crate) struct Frames {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    target: Option<Target>,
    screen: Screen,
    /// Whether the GPU averages: until it turns out it can't.
    on_gpu: bool,
    /// When the next frame's to be taken, at most `FPS` a second; the ones between are let go.
    next: Option<Instant>,
    /// The picture straight to the taskbar, where it can be: None until there's a frame for it, and for good once it can't.
    shown: Option<Shown>,
    can_show: bool,
}

/// The picture straight to the taskbar: a swap chain on a DirectComposition surface, which Explorer shows (the daemon hands
/// it the surface's handle, said on stdout as `surface <handle>`). Each frame goes from the GPU's average onto it and is
/// presented, with nothing read back: once Explorer's showing it (`direct 1`), the screen's memory only gets a count.
pub(crate) struct Shown {
    /// The surface's handle: kept for as long as the swap chain, so that it's there to be taken.
    pub(crate) handle: HANDLE,
    pub(crate) chain: IDXGISwapChain1,
    pub(crate) back: Option<ID3D11Texture2D>,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

impl Drop for Shown {
    fn drop(&mut self) {
        self.back = None;
        let _ = unsafe { CloseHandle(self.handle) };
    }
}

/// Explorer is showing the surface: frames go there alone (`direct`).
pub(crate) static DIRECT: AtomicBool = AtomicBool::new(false);

/// What a DirectComposition surface's handle may do: be read and written (dcomp.h).
const COMPOSITIONOBJECT_ALL_ACCESS: u32 = 0x0003;

/// A swap chain of `width` by `height` on a new DirectComposition surface, on `device`'s GPU.
pub(crate) fn shown(device: &ID3D11Device, width: u32, height: u32) -> R<Shown> {
    let handle = unsafe { DCompositionCreateSurfaceHandle(COMPOSITIONOBJECT_ALL_ACCESS, None) }.map_err(|e| format!("its surface: {e}"))?;
    let made = (|| -> R<(IDXGISwapChain1, ID3D11Texture2D)> {
        // From the factory of the device's own adapter, so that the two are on the same GPU.
        let adapter = unsafe { device.cast::<IDXGIDevice>().map_err(w)?.GetAdapter() }.map_err(w)?;
        let factory: IDXGIFactoryMedia = unsafe { adapter.GetParent() }.map_err(w)?;
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: width,
            Height: height,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            ..Default::default()
        };
        let chain = unsafe { factory.CreateSwapChainForCompositionSurfaceHandle(device, Some(handle), &desc, None) }.map_err(|e| format!("its swap chain: {e}"))?;
        let back = unsafe { chain.GetBuffer(0) }.map_err(w)?;
        Ok((chain, back))
    })();
    match made {
        Ok((chain, back)) => Ok(Shown { handle, chain, back: Some(back), width, height }),
        Err(e) => {
            let _ = unsafe { CloseHandle(handle) };
            Err(e)
        }
    }
}

/// Puts level `level` of `from`, `width` by `height`, on the taskbar by way of `shown` (made, or made the size, as needed).
/// Whether there's a new surface to say: its handle.
fn present(device: &ID3D11Device, context: &ID3D11DeviceContext, shown: &mut Option<Shown>, from: &ID3D11Texture2D, level: u32, width: u32, height: u32) -> R<Option<HANDLE>> {
    let mut new = None;
    if shown.is_none() {
        let s = self::shown(device, width, height)?;
        new = Some(s.handle);
        *shown = Some(s);
    }
    let s = shown.as_mut().ok_or("no swap chain")?;
    if (s.width, s.height) != (width, height) {
        // Every hold on its buffers goes before they're made again; the surface, and so its handle, stays.
        s.back = None;
        unsafe { s.chain.ResizeBuffers(0, width, height, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0)) }.map_err(|e| format!("its new size: {e}"))?;
        s.back = Some(unsafe { s.chain.GetBuffer(0) }.map_err(w)?);
        (s.width, s.height) = (width, height);
    }
    let back = s.back.as_ref().ok_or("no buffer")?;
    unsafe {
        context.CopySubresourceRegion(back, 0, 0, 0, 0, from, level, None);
        s.chain.Present(0, DXGI_PRESENT(0)).ok().map_err(|e| format!("presenting: {e}"))?;
    }
    Ok(new)
}

/// The most frames a second taken (`fps`): 0, every one there is.
pub(crate) static FPS: AtomicU32 = AtomicU32::new(0);

// The device is made for use from any thread, and the context is only ever used with the mutex around this held.
unsafe impl Send for Frames {}

pub(crate) fn texture(device: &ID3D11Device, width: u32, height: u32, readable: bool, mips: u32) -> R<ID3D11Texture2D> {
    let misc = if mips > 1 { D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32 } else { 0 };
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: mips,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: if readable { D3D11_USAGE_STAGING } else { D3D11_USAGE_DEFAULT },
        BindFlags: if readable { 0 } else { (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32 },
        CPUAccessFlags: if readable { D3D11_CPU_ACCESS_READ.0 as u32 } else { 0 },
        MiscFlags: misc,
    };
    let mut made = None;
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut made)) }.map_err(w)?;
    made.ok_or_else(|| "no texture".to_string())
}

/// What the player draws on, `width`×`height` wanted: averaged on the GPU (`on_gpu`) or here.
fn target(device: &ID3D11Device, width: u32, height: u32, on_gpu: bool) -> R<Target> {
    let (fine_w, fine_h) = (width * FINE, height * FINE);
    let out = vec![0; (width * height * 4) as usize];
    let drawn = texture(device, fine_w, fine_h, false, 1)?;
    let dxgi: IDXGISurface = drawn.cast().map_err(w)?;
    let surface: IDirect3DSurface = unsafe { CreateDirect3D11SurfaceFromDXGISurface(&dxgi) }.map_err(w)?.cast().map_err(w)?;
    if on_gpu {
        // Each level down averages 2×2 of the one above: the last is the size wanted.
        let mipped = texture(device, fine_w, fine_h, false, LEVELS)?;
        let mut view = None;
        unsafe { device.CreateShaderResourceView(&mipped, None, Some(&mut view)) }.map_err(w)?;
        let readable = texture(device, width, height, true, 1)?;
        return Ok(Target { width, height, surface, drawn, mips: Some((mipped, view.ok_or("no view")?)), readable, out });
    }
    let readable = texture(device, fine_w, fine_h, true, 1)?;
    Ok(Target { width, height, surface, drawn, mips: None, readable, out })
}

/// Averages `fine`, `FINE` times the size each way with `pitch` bytes a row, down to `out`, opaque.
fn average(fine: &[u8], pitch: usize, width: usize, height: usize, out: &mut [u8]) {
    let (step, dots) = (FINE as usize, FINE * FINE);
    for y in 0..height {
        for x in 0..width {
            let mut sum = [0u32; 3];
            for dy in 0..step {
                let row = &fine[(y * step + dy) * pitch + x * step * 4..][..step * 4];
                for dot in row.as_chunks::<4>().0 {
                    for (s, v) in sum.iter_mut().zip(dot) {
                        *s += u32::from(*v);
                    }
                }
            }
            let at = (y * width + x) * 4;
            for (o, s) in out[at..at + 3].iter_mut().zip(sum) {
                *o = (s / dots) as u8;
            }
            out[at + 3] = 255;
        }
    }
}

/// Copies `rows` rows of `width` pixels, `pitch` bytes apart, into `out`, opaque.
pub(crate) fn copy_rows(from: &[u8], pitch: usize, width: usize, rows: usize, out: &mut [u8]) {
    for y in 0..rows {
        let row = &mut out[y * width * 4..][..width * 4];
        row.copy_from_slice(&from[y * pitch..][..width * 4]);
        for dot in row.as_chunks_mut::<4>().0 {
            dot[3] = 255;
        }
    }
}

/// Whether a frame offered `now` is one to take, at most `fps` a second (0: all of them), the next one due at `next`. A frame
/// a little early (a quarter of the time between frames) still counts as on time, so that 60 a second become 30 evenly.
fn due(now: Instant, next: &mut Option<Instant>, fps: u32) -> bool {
    if fps == 0 {
        return true;
    }
    let every = std::time::Duration::from_secs(1) / fps;
    if let Some(at) = *next
        && now + every / 4 < at
    {
        return false;
    }
    *next = Some(match *next {
        Some(at) if now < at + every => at + every,
        _ => now + every,
    });
    true
}

impl Frames {
    pub(crate) fn new(device: ID3D11Device, context: ID3D11DeviceContext, screen: Screen) -> Frames {
        Frames { device, context, target: None, screen, on_gpu: true, next: None, shown: None, can_show: true }
    }

    /// The device it draws with: a player that decodes on it hands frames over with no copy between devices.
    pub(crate) fn device(&self) -> ID3D11Device {
        self.device.clone()
    }

    /// Takes the frame there is, if one's wanted and it's due: `draw` puts it on the target, at the target's size.
    pub(crate) fn take(&mut self, draw: impl FnOnce(&Target) -> R<()>) -> R<()> {
        let Some((width, height)) = self.screen.wanted() else { return Ok(()) };
        if !due(Instant::now(), &mut self.next, FPS.load(Ordering::Relaxed)) {
            return Ok(());
        }
        if self.target.as_ref().is_none_or(|t| (t.width, t.height) != (width, height)) {
            self.target = None;
            // The best there can be first, then without what didn't work, given up on for good.
            while self.target.is_none() {
                match target(&self.device, width, height, self.on_gpu) {
                    Ok(t) => self.target = Some(t),
                    Err(e) if self.on_gpu => {
                        self.on_gpu = false;
                        say(&format!("note frames: averaged here from now on, as the GPU couldn't: {e}"));
                    }
                    Err(e) => return Err(e),
                }
            }
        }
        let t = self.target.as_mut().ok_or("no target")?;
        draw(t)?;
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe {
            // The frame goes where it's averaged: the copy itself happens on the GPU, in turn.
            let fine_rows = if let Some((mipped, _)) = &t.mips {
                self.context.CopySubresourceRegion(mipped, 0, 0, 0, 0, &t.drawn, 0, None);
                None
            } else {
                self.context.CopyResource(&t.readable, &t.drawn);
                Some(height * FINE)
            };
            if let Some((mipped, view)) = &t.mips {
                self.context.GenerateMips(view);
                // Straight to the taskbar, where it can be; and once Explorer's showing it, only that, and a count.
                if self.can_show {
                    match present(&self.device, &self.context, &mut self.shown, mipped, LEVELS - 1, width, height) {
                        Ok(Some(handle)) => say(&format!("surface {}", handle.0 as usize)),
                        Ok(None) => {}
                        Err(e) => {
                            self.can_show = false;
                            self.shown = None;
                            say(&format!("note frames: not straight to the taskbar from now on: {e}"));
                            say("surface 0");
                        }
                    }
                    if self.shown.is_some() && DIRECT.load(Ordering::Relaxed) {
                        self.screen.counted();
                        return Ok(());
                    }
                }
                self.context.CopySubresourceRegion(&t.readable, 0, 0, 0, 0, mipped, LEVELS - 1, None);
            }
            self.context.Map(&t.readable, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).map_err(w)?;
            let pitch = mapped.RowPitch as usize;
            let bytes = std::slice::from_raw_parts(mapped.pData as *const u8, pitch * fine_rows.unwrap_or(height) as usize);
            match fine_rows {
                Some(_) => average(bytes, pitch, width as usize, height as usize, &mut t.out),
                None => copy_rows(bytes, pitch, width as usize, height as usize, &mut t.out),
            }
            self.context.Unmap(&t.readable, 0);
        }
        self.screen.publish(width, height, &t.out);
        Ok(())
    }
}

pub(crate) fn device() -> R<(ID3D11Device, ID3D11DeviceContext)> {
    let (mut device, mut context) = (None, None);
    unsafe {
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context))
    }
    .map_err(w)?;
    Ok((device.ok_or("no device")?, context.ok_or("no context")?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn averaging_down_leaves_a_flat_picture_flat_and_opaque() {
        let (width, height, pitch) = (2usize, 1usize, 2 * FINE as usize * 4 + 8);
        let mut fine = vec![0u8; pitch * FINE as usize];
        for row in fine.chunks_exact_mut(pitch) {
            for dot in row[..2 * FINE as usize * 4].as_chunks_mut::<4>().0 {
                dot.copy_from_slice(&[10, 20, 30, 0]);
            }
        }
        let mut out = vec![0; width * height * 4];
        average(&fine, pitch, width, height, &mut out);
        assert_eq!(out, [10, 20, 30, 255, 10, 20, 30, 255]);
    }

    #[test]
    fn averaging_down_mixes_what_is_under_each_pixel() {
        let pitch = FINE as usize * 4;
        let mut fine = vec![0u8; pitch * FINE as usize];
        for row in fine.chunks_exact_mut(pitch) {
            row[..pitch / 2].fill(200);
        }
        let mut out = vec![0; 4];
        average(&fine, pitch, 1, 1, &mut out);
        assert_eq!(out, [100, 100, 100, 255]);
    }

    #[test]
    fn rows_read_back_lose_their_padding_and_come_out_opaque() {
        let from = [1, 2, 3, 0, 4, 5, 6, 0, 99, 99, 7, 8, 9, 0, 10, 11, 12, 0, 99, 99];
        let mut out = vec![0; 16];
        copy_rows(&from, 10, 2, 2, &mut out);
        assert_eq!(out, [1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 10, 11, 12, 255]);
    }

    /// How many of `offered` frames a second, for `secs` seconds, are taken at most `fps` a second.
    fn taken(offered: u32, fps: u32, secs: u32) -> usize {
        let (start, mut next) = (Instant::now(), None);
        let gap = std::time::Duration::from_secs(1) / offered;
        (0..offered * secs).filter(|i| due(start + gap * *i, &mut next, fps)).count()
    }

    #[test]
    fn the_frame_cap_halves_sixty_evenly_and_lets_thirty_through() {
        assert_eq!(taken(60, 30, 10), 300);
        assert_eq!(taken(30, 30, 10), 300);
        assert_eq!(taken(60, 0, 10), 600);
        // Three of every five.
        assert_eq!(taken(50, 30, 10), 300);
        assert_eq!(taken(60, 15, 10), 150);
        // Every other one, not two together and then a gap.
        let (start, mut next) = (Instant::now(), None);
        let gap = std::time::Duration::from_secs(1) / 60;
        let kept: Vec<bool> = (0..8).map(|i| due(start + gap * i, &mut next, 30)).collect();
        assert_eq!(kept, [true, false, true, false, true, false, true, false]);
    }

    #[test]
    fn the_frame_cap_starts_again_after_a_gap_rather_than_catching_up() {
        let (start, mut next) = (Instant::now(), None);
        assert!(due(start, &mut next, 30));
        // Nothing for a second, then 60 a second again: the first is taken, and the next not straight after it.
        let back = start + std::time::Duration::from_secs(1);
        assert!(due(back, &mut next, 30));
        assert!(!due(back + std::time::Duration::from_secs(1) / 60, &mut next, 30));
    }
}
