//! A set's picture straight to the taskbar, the way Twatch TV's player sends its video: presented to a DirectComposition surface
//! of the daemon's, which the TAP shows on a sprite under the set's own picture (pms-screen's `offer_surface`, the TAP's
//! `take_surface`). Explorer then does nothing for any frame: no copy into a bitmap, and above all no frame of XAML for the whole
//! taskbar, which every new bitmap costs it (~1-2 M cycles of its UI thread, up to the display's rate). The picture in the screen's
//! memory becomes see-through, and stays so.
//!
//! One Direct3D device for every set, made when the first needs it and gone with the last: ~33 MB of the daemon's with the
//! graphics driver it was measured with, which is where it belongs. One in Explorer would cost it as much, and threads, some of it for good
//! (CLAUDE.md). It takes ~200 ms to make, so it's made on a thread of its own (`Straight::make`), and a set that's held still a while
//! lets its surface go (tv.rs's `Out::idle`): with every set still or off, the device goes, and all of that but the ~17 MB of the
//! driver's that stays loaded once it's been. Each set has a swap chain of its own, the picture's size, which a frame is copied onto
//! (`UpdateSubresource`, a few KB) and presented.
//!
//! Anything that goes wrong (no GPU, a driver that's gone, a TAP that won't take it) and the set's picture goes the usual way,
//! through the screen's memory, as it always did.
//!
//! THC's and P&D's feeds, in the Media Pimper's card beside a remote (pms's feed/), go the same way on a surface of their own (tv.rs's
//! `Preview`), at a tuner card's size: big enough that they send the GPU only the parts that changed (`present_parts`), and tell
//! the compositor which they were.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};

use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{D3D11_BOX, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D};
use windows::Win32::Graphics::DirectComposition::DCompositionCreateSurfaceHandle;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{DXGI_PRESENT, DXGI_PRESENT_PARAMETERS, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIDevice, IDXGIDevice3, IDXGIFactoryMedia, IDXGISwapChain1};
use windows_core::Interface;

use crate::Rect;

type R<T> = Result<T, String>;

fn w(e: windows_core::Error) -> String {
    e.to_string()
}

/// The device every set presents with, and its context, which only one thread at a time may use: a frame's copy and its
/// `Present` (which goes through it too) are done with the lock held. The feeds' 3D and composite signal are drawn on it as well
/// (gpu.rs).
pub struct Gpu {
    device: ID3D11Device,
    context: Mutex<ID3D11DeviceContext>,
    /// It's failed: whoever asks next gets a new one.
    lost: AtomicBool,
    /// It's the sets' (`gpu`), whose going is said; not one made for a job of its own (`beside`), or a test's.
    sets: bool,
}

impl Gpu {
    /// The device, to make things on: any thread may, without the lock.
    pub fn device(&self) -> &ID3D11Device {
        &self.device
    }

    /// Its context, for one thread at a time: held only to hand the GPU work and to map what it made, never while waiting for
    /// it, or every set's present waits too.
    pub fn context(&self) -> R<std::sync::MutexGuard<'_, ID3D11DeviceContext>> {
        self.context.lock().map_err(|_| "the device's lock".to_string())
    }

    /// Gives back what the driver keeps of what's been made and let go on it, to make the same again sooner: after a big job, which
    /// leaves it hundreds of MB, in the process's memory and on the card (DXGI's `Trim`).
    pub fn trim(&self) {
        if let Ok(c) = self.context() {
            unsafe { c.Flush() };
        }
        if let Ok(d) = self.device.cast::<IDXGIDevice3>() {
            unsafe { d.Trim() };
        }
    }

    /// It's gone (removed, reset): whoever asks next gets a new one.
    pub fn lose(&self) {
        self.lost.store(true, Ordering::Relaxed);
    }
}

/// The device the sets and the feeds present with, if there is one and it holds: for drawing on as well (gpu.rs). Never made
/// for that: whoever draws on it has it only while something's presented with it.
pub fn held() -> Option<Arc<Gpu>> {
    GPU.lock().ok()?.upgrade().filter(|g| !g.lost.load(Ordering::Relaxed))
}

/// Windows' software device (WARP), of its own and never the sets', for the tests that draw on a GPU where there may be none.
#[cfg(any(test, feature = "testing"))]
pub fn warp() -> R<Arc<Gpu>> {
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
    let (mut device, mut context) = (None, None);
    unsafe { D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)) }.map_err(|e| format!("no WARP device: {e}"))?;
    Ok(Arc::new(Gpu { device: device.ok_or("no device")?, context: Mutex::new(context.ok_or("no context")?), lost: AtomicBool::new(false), sets: false }))
}

/// The graphics card's own device, of its own and never the sets', for a test that wants to see what the card does (`PMS_GI_CARD`).
#[cfg(any(test, feature = "testing"))]
pub fn hardware() -> R<Arc<Gpu>> {
    let (mut device, mut context) = (None, None);
    unsafe { D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)) }.map_err(|e| format!("no Direct3D device: {e}"))?;
    Ok(Arc::new(Gpu { device: device.ok_or("no device")?, context: Mutex::new(context.ok_or("no context")?), lost: AtomicBool::new(false), sets: false }))
}

/// A device of its own on the graphics card `of` is on, for a big job that's done now and then (PTV's light): let go when the job's
/// done, it gives back all it took, where the sets' would keep ~113 MB of the card's of a bake for as long as a set has it, trimmed or
/// not, measured. ~25 ms to make.
pub fn beside(of: &Gpu) -> R<Arc<Gpu>> {
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
    let adapter = unsafe { of.device.cast::<IDXGIDevice>().and_then(|d| d.GetAdapter()) }.map_err(|e| format!("its graphics card: {e}"))?;
    let (mut device, mut context) = (None, None);
    unsafe { D3D11CreateDevice(&adapter, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)) }.map_err(|e| format!("no Direct3D device: {e}"))?;
    Ok(Arc::new(Gpu { device: device.ok_or("no device")?, context: Mutex::new(context.ok_or("no context")?), lost: AtomicBool::new(false), sets: false }))
}

// The device is free-threaded, and its context is only used under the lock.
unsafe impl Send for Gpu {}
unsafe impl Sync for Gpu {}

impl Drop for Gpu {
    fn drop(&mut self) {
        if self.sets {
            crate::log("TV: the Direct3D device is let go, no set needing it now");
        }
    }
}

static GPU: Mutex<Weak<Gpu>> = Mutex::new(Weak::new());

/// The device, made if no set has it now (or the one there was is lost).
fn gpu() -> R<Arc<Gpu>> {
    let mut held = GPU.lock().map_err(|_| "the device's lock")?;
    if let Some(gpu) = held.upgrade().filter(|g| !g.lost.load(Ordering::Relaxed)) {
        return Ok(gpu);
    }
    let (mut device, mut context) = (None, None);
    unsafe { D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)) }.map_err(|e| format!("no Direct3D device: {e}"))?;
    let gpu = Arc::new(Gpu { device: device.ok_or("no device")?, context: Mutex::new(context.ok_or("no context")?), lost: AtomicBool::new(false), sets: true });
    *held = Arc::downgrade(&gpu);
    crate::log("TV: a Direct3D device, for the sets' pictures straight to the taskbar");
    Ok(gpu)
}

/// A picture to put up: pixels (BGRA, premultiplied, rows end to end), or a texture of the same on the device's own graphics card,
/// made there (a feed's composite signal, feed/composite/gpu.rs), which is copied from there and never read back.
#[derive(Clone, Copy)]
pub enum Frame<'a> {
    Pixels(&'a [u8]),
    Texture(&'a Arc<Gpu>, &'a ID3D11Texture2D),
}

/// What a swap chain's statistics say reached the screen (`Straight::shown`): the last present that went up, the display's refresh it
/// went up at, the refresh it is now, and when that began.
pub type Shown = (u32, u32, u32, i64);

/// What a DirectComposition surface's handle may do: be read and written (dcomp.h).
const COMPOSITIONOBJECT_ALL_ACCESS: u32 = 0x0003;

/// One set's picture straight to the taskbar: a swap chain on a DirectComposition surface of its own.
pub struct Straight {
    gpu: Arc<Gpu>,
    /// The surface's handle, kept for as long as the swap chain, for the TAP to take a copy of.
    handle: HANDLE,
    chain: IDXGISwapChain1,
    back: Option<ID3D11Texture2D>,
    size: (u32, u32),
    /// For `present_parts`: how many frames have gone up whole since it was made or resized (its two buffers each need one), and
    /// what the last frame changed, which the buffer that's next hasn't had yet.
    whole: u8,
    last: Vec<RECT>,
}

// DXGI's swap chains and the surface's handle may be used from any thread; one set's thread uses its own after it's made.
unsafe impl Send for Straight {}

impl Straight {
    /// One, made on a thread of its own, the device being slow to make: what it made comes on the channel.
    pub fn make(width: u32, height: u32) -> std::sync::mpsc::Receiver<R<Straight>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let made = std::thread::Builder::new().name("pms-straight".into()).spawn(move || {
            // Nobody waiting any more (the set's held still, or gone, meanwhile): it goes again.
            let _ = tx.send(Straight::new(width, height));
        });
        if let Err(e) = made {
            // The receiver says so: the sender's gone with nothing sent.
            crate::log(format!("TV: no thread to make a surface on: {e}"));
        }
        rx
    }

    /// A surface for pictures of `width` by `height`.
    pub fn new(width: u32, height: u32) -> R<Straight> {
        let gpu = gpu()?;
        let handle = unsafe { DCompositionCreateSurfaceHandle(COMPOSITIONOBJECT_ALL_ACCESS, None) }.map_err(|e| format!("its surface: {e}"))?;
        let made = (|| -> R<(IDXGISwapChain1, ID3D11Texture2D)> {
            // From the factory of the device's own adapter, so that the two are on the same GPU.
            let adapter = unsafe { gpu.device.cast::<IDXGIDevice>().map_err(w)?.GetAdapter() }.map_err(w)?;
            let factory: IDXGIFactoryMedia = unsafe { adapter.GetParent() }.map_err(w)?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: width.max(1),
                Height: height.max(1),
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                // A set's pictures are premultiplied, and have holes: one put away is a button on nothing.
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            };
            let _context = gpu.context.lock().map_err(|_| "the device's lock")?;
            let chain = unsafe { factory.CreateSwapChainForCompositionSurfaceHandle(&gpu.device, Some(handle), &desc, None) }.map_err(|e| format!("its swap chain: {e}"))?;
            let back = unsafe { chain.GetBuffer(0) }.map_err(w)?;
            Ok((chain, back))
        })();
        match made {
            Ok((chain, back)) => Ok(Straight { gpu, handle, chain, back: Some(back), size: (width.max(1), height.max(1)), whole: 0, last: Vec::new() }),
            Err(e) => {
                let _ = unsafe { CloseHandle(handle) };
                Err(e)
            }
        }
    }

    /// The surface's handle, in this process, for the screen to offer.
    pub fn handle(&self) -> u64 {
        self.handle.0 as u64
    }

    /// What the swap chain says of what reached the screen, for measuring how evenly a feed's frames are shown (feed/thread.rs's
    /// `Frames`): how many presents it's had, the last of them that went up and the display's refresh it went up at, the refresh it
    /// is now, and when that began (the performance counter's). None for what it can't say (yet).
    pub fn shown(&self) -> (Option<u32>, Option<Shown>) {
        use windows::Win32::Graphics::Dxgi::DXGI_FRAME_STATISTICS;
        let mut s = DXGI_FRAME_STATISTICS::default();
        let presents = unsafe { self.chain.GetLastPresentCount() }.ok();
        let stats = unsafe { self.chain.GetFrameStatistics(&mut s) }.ok().map(|()| (s.PresentCount, s.PresentRefreshCount, s.SyncRefreshCount, s.SyncQPCTime));
        (presents, stats)
    }

    /// Puts up `pixels`, `width` by `height`, BGRA and premultiplied as a screen's are: made the size first, if it's another.
    pub fn present(&mut self, width: u32, height: u32, pixels: &[u8]) -> R<()> {
        self.present_parts(width, height, pixels, &[])
    }

    /// Puts up `pixels`, of which only `parts` changed since the last frame: those go to the GPU, with what the last frame changed
    /// (the swap chain's buffers take turns, so the one that's next is a frame behind), and the compositor's told only those
    /// changed. No parts at all: the whole of it, as `present` does. Its first two frames, and any at a new size, go whole.
    pub fn present_parts(&mut self, width: u32, height: u32, pixels: &[u8], parts: &[Rect]) -> R<()> {
        self.present_frame(width, height, Frame::Pixels(pixels), parts)
    }

    /// `present_parts`, for a picture that's pixels or a texture on this surface's own device (`Frame`), `width` by `height`.
    pub fn present_frame(&mut self, width: u32, height: u32, frame: Frame, parts: &[Rect]) -> R<()> {
        self.present_held(width, height, frame, parts, 0)
    }

    /// `present_frame`, the picture held on the screen `refreshes` of the display's refreshes (1 to 4), as DXGI's sync interval has
    /// it, so that the compositor shows the pictures in turn at an even pace whenever each reached it (a feed's, feed/pace.rs); or, 0,
    /// as soon as it can. Never waiting for that: with as many waiting as may, this one isn't put up (its next is, whole).
    pub fn present_held(&mut self, width: u32, height: u32, frame: Frame, parts: &[Rect], refreshes: u32) -> R<()> {
        let (sync, flags) = match refreshes.min(4) {
            0 => (0, DXGI_PRESENT(0)),
            n => (n, windows::Win32::Graphics::Dxgi::DXGI_PRESENT_DO_NOT_WAIT),
        };
        let queued = |shown: windows_core::HRESULT, whole: &mut u8| {
            if shown == windows::Win32::Graphics::Dxgi::DXGI_ERROR_WAS_STILL_DRAWING {
                *whole = 0;
                return Ok(());
            }
            shown.ok().map_err(|e| format!("presenting: {e}"))
        };
        match frame {
            Frame::Pixels(pixels) if width == 0 || height == 0 || pixels.len() != (width * height * 4) as usize => return Err(format!("a picture of {width}x{height} that's {} bytes", pixels.len())),
            Frame::Texture(gpu, _) if !Arc::ptr_eq(gpu, &self.gpu) => return Err("a picture on another device".into()),
            _ => {}
        }
        let context = self.gpu.context.lock().map_err(|_| "the device's lock")?;
        let done = (|| -> R<()> {
            if self.size != (width, height) {
                // Every hold on its buffers goes before they're made again; the surface, and so its handle, stays.
                self.back = None;
                unsafe { self.chain.ResizeBuffers(0, width, height, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0)) }.map_err(|e| format!("its new size: {e}"))?;
                self.back = Some(unsafe { self.chain.GetBuffer(0) }.map_err(w)?);
                self.size = (width, height);
                self.whole = 0;
            }
            let back = self.back.as_ref().ok_or("no buffer")?;
            let rects: Vec<RECT> = parts
                .iter()
                .map(|r| RECT { left: r.x.min(width as usize) as i32, top: r.y.min(height as usize) as i32, right: (r.x + r.w).min(width as usize) as i32, bottom: (r.y + r.h).min(height as usize) as i32 })
                .filter(|r| r.right > r.left && r.bottom > r.top)
                .collect();
            if self.whole < 2 || rects.is_empty() {
                match frame {
                    Frame::Pixels(pixels) => unsafe { context.UpdateSubresource(back, 0, None, pixels.as_ptr().cast(), width * 4, 0) },
                    Frame::Texture(_, texture) => unsafe { context.CopyResource(back, texture) },
                }
                self.whole = self.whole.saturating_add(1);
                self.last = vec![RECT { left: 0, top: 0, right: width as i32, bottom: height as i32 }];
                return queued(unsafe { self.chain.Present(sync, flags) }, &mut self.whole);
            }
            for r in rects.iter().chain(&self.last) {
                let part = D3D11_BOX { left: r.left as u32, top: r.top as u32, front: 0, right: r.right as u32, bottom: r.bottom as u32, back: 1 };
                match frame {
                    Frame::Pixels(pixels) => {
                        let from = unsafe { pixels.as_ptr().add((r.top as usize * width as usize + r.left as usize) * 4) };
                        unsafe { context.UpdateSubresource(back, 0, Some(&part), from.cast(), width * 4, 0) };
                    }
                    Frame::Texture(_, texture) => unsafe { context.CopySubresourceRegion(back, 0, r.left as u32, r.top as u32, 0, texture, 0, Some(&part)) },
                }
            }
            let said = DXGI_PRESENT_PARAMETERS { DirtyRectsCount: rects.len() as u32, pDirtyRects: rects.as_ptr() as *mut RECT, pScrollRect: std::ptr::null_mut(), pScrollOffset: std::ptr::null_mut() };
            let shown = queued(unsafe { self.chain.Present1(sync, flags, &said) }, &mut self.whole);
            self.last = rects;
            shown
        })();
        if done.is_err() {
            // Most likely the driver's gone (an update, a reset): the next set to want one makes a new device.
            self.gpu.lost.store(true, Ordering::Relaxed);
        }
        done
    }
}

impl Drop for Straight {
    fn drop(&mut self) {
        self.back = None;
        let _ = unsafe { CloseHandle(self.handle) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On a machine with a GPU (not on one without, nor in a session with none): a surface is made, presented to at its size and
    /// another, and its device shared and let go.
    #[test]
    #[ignore = "needs a GPU"]
    fn a_picture_goes_to_a_surface_at_any_size() {
        let mut a = Straight::new(64, 48).unwrap();
        let mut b = Straight::new(20, 48).unwrap();
        assert!(Arc::ptr_eq(&a.gpu, &b.gpu), "one device for every set");
        assert_ne!(a.handle(), 0);
        a.present(64, 48, &[0x80; 64 * 48 * 4]).unwrap();
        a.present(85, 48, &[0; 85 * 48 * 4]).unwrap();
        b.present(20, 48, &[0xFF; 20 * 48 * 4]).unwrap();
        assert!(a.present(2, 2, &[0; 4]).is_err(), "the wrong length");
        // In parts: the first two whole, then only what changed.
        let mut c = Straight::new(720, 480).unwrap();
        let px = vec![0x40; 720 * 480 * 4];
        let part = [Rect::new(0, 414, 720, 24)];
        for _ in 0..4 {
            c.present_parts(720, 480, &px, &part).unwrap();
        }
        assert_eq!(c.whole, 2);
        assert_eq!(c.last.len(), 1);
        drop((a, b, c));
        assert!(GPU.lock().unwrap().upgrade().is_none(), "gone with the last set");
    }

}
