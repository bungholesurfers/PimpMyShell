//! solid's frames, drawn by the graphics card while a feed draws (`drawing_with`): the same frames solid would draw on the feeds'
//! thread at twice the feed's size, drawn by gpu3d.rs as solid draws them, and read back halved, where solid's halved picture would
//! have been. The sets stay on solid: their pictures are too small for a graphics card to save anything on.
//!
//! While a feed draws, a frame keeps what it's asked to do over its background (solid.rs's `Op`): faces, spots and balls, outlines,
//! and passes over the whole picture (a fisheye, a whip's blur, a window's wall, fog). It's all handed to the graphics card at once
//! when the frame's halved, as gpu3d's `Step`s: the background as solid painted it (still on the processor, so it looks the same), or
//! as the program's shaders paint it themselves (`Painter`), then each in order. A frame with a texture that has no twin in the
//! shaders is solid's.
//!
//! solid draws, for the same moment, whatever the graphics card can't: with no device or a software one, while its shaders compile,
//! a frame it isn't done with in time, and for a while after anything fails, or after three frames in a row it wasn't done with
//! (gpu.rs's `Life`). `PMS_SOLID=cpu` has solid draw it always.

use std::cell::{Cell, RefCell};

use crate::gpu3d::{Back, Drawn, Gpu3d, Job, Out, Step};
#[cfg(any(test, feature = "testing"))]
use crate::solid::{Face, Tex};
use crate::solid::{Frame, Op, Rgb};

/// How many frames late in a row is a failure.
const LATE_MOST: u32 = 3;

/// The words a program's textures spell now, as its shaders have them; or why they can't have them.
pub type Words = fn() -> Result<[[u32; 4]; 9], String>;

/// A program's frames on the graphics card, for one feed, or not: whatever it holds of the device goes when this does.
pub struct Renderer {
    gpu: Gpu3d,
    words: Words,
    /// How far a face may be and still be drawn.
    far: f32,
    /// How many frames in a row it wasn't done with in time.
    late: u32,
    /// How many frames it's drawn, and how many solid drew instead while it was asked to.
    drawn: u64,
    fell: u64,
}

impl Renderer {
    /// One drawing with `gpu`, its textures spelling `words`, nothing further than `far`.
    pub fn new(gpu: Gpu3d, words: Words, far: f32) -> Renderer {
        Renderer { gpu, words, far, late: 0, drawn: 0, fell: 0 }
    }

    /// Whether it can draw now (and if not, whatever it needs is seen to for a later frame).
    fn ready(&mut self) -> bool {
        self.gpu.ready()
    }

    /// `fr` drawn by the graphics card and halved to `w` by `h`: None if it can't be, for solid to draw.
    fn halved(&mut self, fr: &Frame, w: usize, h: usize) -> Option<Vec<Rgb>> {
        let ops = fr.ops()?;
        let drew = match (self.words)() {
            Ok(words) => {
                let (back, maps) = match fr.painter() {
                    Some(painter) => {
                        let (backdrop, maps) = painter.on_card();
                        (Back::Backdrop(backdrop), maps)
                    }
                    None => (Back::Painted(&fr.c), false),
                };
                let job = Job { rw: fr.rw, rh: fr.rh, w, h, back, steps: ops.iter().map(step).collect(), bend: 0.0, words, far: self.far, maps };
                let mut px = Vec::new();
                match self.gpu.job(&job, Out::Rgb(&mut px)) {
                    Drawn::Fresh => {
                        self.late = 0;
                        self.drawn += 1;
                        return Some(px);
                    }
                    drew => drew,
                }
            }
            Err(too) => {
                let who = self.gpu.who();
                self.gpu.say("too", || format!("TV: a picture of {who} is drawn by the processor: {too}"));
                Drawn::No
            }
        };
        if drew == Drawn::Late {
            self.late += 1;
            if self.late >= LATE_MOST {
                self.late = 0;
                self.gpu.fail(&format!("{LATE_MOST} frames in a row weren't done in time"));
            }
        }
        // Gone (it failed): solid draws the rest of this moment's frames too.
        if !self.gpu.is_ready() {
            READY.set(false);
        }
        self.fell += 1;
        None
    }
}

#[cfg(any(test, feature = "testing"))]
impl Renderer {
    pub fn is_ready(&self) -> bool {
        self.gpu.is_ready()
    }

    /// How many frames it's drawn, and how many solid drew while it was asked to.
    pub fn counts(&self) -> (u64, u64) {
        (self.drawn, self.fell)
    }

    /// Its next frame fails, as a driver's going would have it.
    pub fn fail_next(&mut self) {
        self.gpu.fail_next();
    }

    pub fn backing_off(&self) -> bool {
        self.gpu.backing_off()
    }

    /// How much of the graphics card's memory it holds, in bytes.
    pub fn memory(&self) -> usize {
        self.gpu.memory()
    }

    /// Ready to draw, waiting for its shaders as long as they take (two minutes at most): whether it is.
    pub fn warm(&mut self) -> bool {
        self.gpu.warm()
    }
}

thread_local! {
    /// The renderer the feed draws with on this thread, while it draws (`drawing_with`); and whether it's ready to.
    static ON: RefCell<Option<Box<Renderer>>> = const { RefCell::new(None) };
    static READY: Cell<bool> = const { Cell::new(false) };
}

/// `draw`, with the frames it makes drawn on the graphics card by `renderer` where they can be (and by solid where they can't).
pub fn drawing_with<T>(renderer: &mut Option<Box<Renderer>>, draw: impl FnOnce() -> T) -> T {
    let Some(mut r) = renderer.take() else { return draw() };
    READY.set(r.ready());
    ON.set(Some(r));
    let out = draw();
    READY.set(false);
    *renderer = ON.take();
    out
}

/// Whether a frame made now is the graphics card's to draw (solid.rs's `Frame::new`).
#[inline]
pub fn wanted() -> bool {
    READY.get()
}

/// `fr`, the graphics card's to draw, drawn and halved to `w` by `h`: None if it can't be.
pub(crate) fn halved(fr: &Frame, w: usize, h: usize) -> Option<Vec<Rgb>> {
    ON.with(|on| on.borrow_mut().as_mut().and_then(|r| r.halved(fr, w, h)))
}

/// What a frame was asked to do, as gpu3d draws it.
fn step(op: &Op) -> Step<'_> {
    match op {
        Op::Draw { faces, cam, ambient, ctx } => Step::Faces { faces, cam, ambient: *ambient, ctx: ctx.clone(), kept: false },
        Op::Fixed { what, fine, cam, ambient, ctx } => Step::Faces { faces: what.of_the(*fine), cam, ambient: *ambient, ctx: ctx.clone(), kept: true },
        Op::Spot { x, y, r, col, hidden, each } => Step::Spot { x: *x, y: *y, r: *r, col: *col, hidden: *hidden, each: *each },
        Op::Outline { t, col } => Step::Outline { t: *t, col: *col },
        Op::Effect(e) => Step::Effect(*e),
    }
}

// --- Counted, in a test -------------------------------------------------------------------------------------------------------

/// A frame's background being painted (solid.rs's `Frame::new`): in a test, its cost counted (`painted`).
pub(crate) fn background(paint: impl FnOnce()) {
    #[cfg(any(test, feature = "testing"))]
    let began = cycles();
    paint();
    #[cfg(any(test, feature = "testing"))]
    PAINTED.set(PAINTED.get() + cycles() - began);
}

#[cfg(any(test, feature = "testing"))]
thread_local! {
    static PAINTED: Cell<u64> = const { Cell::new(0) };
    static SEEN: RefCell<Option<Vec<Tex>>> = const { RefCell::new(None) };
}

/// This thread's cycles.
#[cfg(any(test, feature = "testing"))]
pub fn cycles() -> u64 {
    use windows::Win32::System::{Threading::GetCurrentThread, WindowsProgramming::QueryThreadCycleTime};
    let mut c = 0u64;
    let _ = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c) };
    c
}

/// The cycles this thread's spent painting frames' backgrounds, so far.
#[cfg(any(test, feature = "testing"))]
pub fn painted() -> u64 {
    PAINTED.get()
}

/// The textures of faces drawn on this thread, while a test's counting them (`seeing`).
#[cfg(any(test, feature = "testing"))]
pub(crate) fn seen(faces: &[Face]) {
    SEEN.with(|s| {
        if let Some(seen) = s.borrow_mut().as_mut() {
            for t in faces.iter().filter_map(|f| f.mat.tex) {
                if !seen.iter().any(|o| std::ptr::fn_addr_eq(*o, t)) {
                    seen.push(t);
                }
            }
        }
    });
}

/// `draw`, and every texture the faces it draws have.
#[cfg(any(test, feature = "testing"))]
pub fn seeing(draw: impl FnOnce()) -> Vec<Tex> {
    SEEN.set(Some(Vec::new()));
    draw();
    SEEN.take().unwrap_or_default()
}
