//! The TVs' 3D, and the graphics card it's drawn on: what PTV (pms's iss/) and P&D (money/) draw their scenes with. It knows nothing
//! of either: what a channel has of its own (its textures, its shaders' part, its backgrounds, the skate park's baked light) it
//! hands over.
//!
//! - solid.rs: the renderer on the processor, of the kind a 1985 music video was made with; its meshes, materials, cameras and
//!   lights, and the frames they're drawn on.
//! - light.rs: the light a scene can have besides: the Sun's and Earth's, what a probe has of the light round it, and lightmaps.
//! - gpu3d.rs, gpu3d.hlsl: what solid draws, drawn the same by the graphics card; card.rs: solid's frames handed to that while a feed
//!   draws.
//! - gpu.rs: what everything drawn on the graphics card shares: a renderer's hold on it, its shaders, waiting for it.
//! - straight.rs: the device itself, and a set's picture put up with it, straight to the taskbar.

pub mod card;
pub mod gpu;
pub mod gpu3d;
pub mod light;
pub mod solid;
pub mod straight;

use std::path::PathBuf;
use std::sync::OnceLock;

/// A part of a picture: left, top, width, height.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl Rect {
    #[inline]
    pub const fn new(x: usize, y: usize, w: usize, h: usize) -> Rect {
        Rect { x, y, w, h }
    }

    /// Whether `inner` is all inside this one.
    #[inline]
    pub const fn holds(&self, inner: Rect) -> bool {
        inner.x >= self.x && inner.y >= self.y && inner.x + inner.w <= self.x + self.w && inner.y + inner.h <= self.y + self.h
    }

    /// The right side, and the bottom: one past the last column and row.
    #[inline]
    pub const fn right(&self) -> usize {
        self.x + self.w
    }

    #[inline]
    pub const fn bottom(&self) -> usize {
        self.y + self.h
    }
}

/// What it's given by the program it draws in: where its log goes, and the folder its shaders are kept compiled in.
pub struct Host {
    pub log: fn(&str),
    pub shaders: PathBuf,
}

static HOST: OnceLock<Host> = OnceLock::new();

/// Told once, before anything's drawn. Untold, as in a test, its log goes to stderr and its shaders are kept nowhere.
pub fn host(host: Host) {
    let _ = HOST.set(host);
}

pub(crate) fn log(msg: impl AsRef<str>) {
    match HOST.get() {
        Some(host) => (host.log)(msg.as_ref()),
        None => eprintln!("{}", msg.as_ref()),
    }
}

/// Where shaders are kept, compiled, as the program said (`host`): none in a test.
pub fn shaders_kept() -> Option<PathBuf> {
    HOST.get().map(|host| host.shaders.clone())
}

/// Whether it's a test that's drawing: what's built for tests, and not told of a program. A test draws only on the device it gives,
/// and waits as long as a picture takes.
pub(crate) fn trying() -> bool {
    cfg!(any(test, feature = "testing")) && HOST.get().is_none()
}
