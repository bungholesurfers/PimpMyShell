//! A set's picture straight to the taskbar, the way Twatch TV's player sends its video: presented to a DirectComposition surface
//! of the daemon's, which the TAP shows on a sprite under the set's own picture (pms-screen's `offer_surface`, the TAP's
//! `take_surface`). Explorer then does nothing for any frame: no copy into a bitmap, and above all no frame of XAML for the whole
//! taskbar, which every new bitmap costs it (~1-2 M cycles of its UI thread, up to the display's rate). The picture in the screen's
//! memory becomes see-through, and stays so.
//!
//! One Direct3D device for every set, made when the first needs it and gone with the last: ~33 MB of the daemon's with NVIDIA's
//! driver (measured 2026-11-25), which is where it belongs. One in Explorer would cost it as much, and threads, some of it for good
//! (CLAUDE.md). It takes ~200 ms to make, so it's made on a thread of its own (`Straight::make`), and a set that's held still a while
//! lets its surface go (tv.rs's `Out::idle`): with every set still or off, the device goes, and all of that but the ~17 MB of the
//! driver's that stays loaded once it's been. Each set has a swap chain of its own, the picture's size, which a frame is copied onto
//! (`UpdateSubresource`, a few KB) and presented.
//!
//! Anything that goes wrong (no GPU, a driver that's gone, a TAP that won't take it) and the set's picture goes the usual way,
//! through the screen's memory, as it always did.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};

use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D};
use windows::Win32::Graphics::DirectComposition::DCompositionCreateSurfaceHandle;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIDevice, IDXGIFactoryMedia, IDXGISwapChain1};
use windows_core::Interface;

type R<T> = Result<T, String>;

fn w(e: windows_core::Error) -> String {
    e.to_string()
}

/// The device every set presents with, and its context, which only one thread at a time may use: a frame's copy and its
/// `Present` (which goes through it too) are done with the lock held.
struct Gpu {
    device: ID3D11Device,
    context: Mutex<ID3D11DeviceContext>,
    /// It's failed: whoever asks next gets a new one.
    lost: AtomicBool,
}

// The device is free-threaded, and its context is only used under the lock.
unsafe impl Send for Gpu {}
unsafe impl Sync for Gpu {}

impl Drop for Gpu {
    fn drop(&mut self) {
        crate::log("TV: the Direct3D device is let go, no set needing it now");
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
    let gpu = Arc::new(Gpu { device: device.ok_or("no device")?, context: Mutex::new(context.ok_or("no context")?), lost: AtomicBool::new(false) });
    *held = Arc::downgrade(&gpu);
    crate::log("TV: a Direct3D device, for the sets' pictures straight to the taskbar");
    Ok(gpu)
}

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
            Ok((chain, back)) => Ok(Straight { gpu, handle, chain, back: Some(back), size: (width.max(1), height.max(1)) }),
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

    /// Puts up `pixels`, `width` by `height`, BGRA and premultiplied as a screen's are: made the size first, if it's another.
    pub fn present(&mut self, width: u32, height: u32, pixels: &[u8]) -> R<()> {
        if width == 0 || height == 0 || pixels.len() != (width * height * 4) as usize {
            return Err(format!("a picture of {width}x{height} that's {} bytes", pixels.len()));
        }
        let context = self.gpu.context.lock().map_err(|_| "the device's lock")?;
        let done = (|| -> R<()> {
            if self.size != (width, height) {
                // Every hold on its buffers goes before they're made again; the surface, and so its handle, stays.
                self.back = None;
                unsafe { self.chain.ResizeBuffers(0, width, height, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0)) }.map_err(|e| format!("its new size: {e}"))?;
                self.back = Some(unsafe { self.chain.GetBuffer(0) }.map_err(w)?);
                self.size = (width, height);
            }
            let back = self.back.as_ref().ok_or("no buffer")?;
            unsafe {
                context.UpdateSubresource(back, 0, None, pixels.as_ptr().cast(), width * 4, 0);
                self.chain.Present(0, DXGI_PRESENT(0)).ok().map_err(|e| format!("presenting: {e}"))
            }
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
        drop((a, b));
        assert!(GPU.lock().unwrap().upgrade().is_none(), "gone with the last set");
    }

}
