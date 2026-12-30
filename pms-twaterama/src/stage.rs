//! The scene, all of it the compositor's: a black that comes up over everything, a void with a faint light in it and dust drifting
//! at every depth, the TVs, and the focused one's name under it. Every move is an animation handed to the compositor, which plays
//! it on its own, so that it's as smooth as the display, whatever this process is doing meanwhile.
//!
//! The TVs are seen in perspective, about the focused one's middle (`world`). Each is a tile the focused one's size (`layout::size`)
//! that's moved, shrunk and turned: its face (the stream's picture, square at the corners, a cut darker when it's further off) and
//! under it its reflection on the floor, the same picture upside down and fading out.
//!
//! Each TV's picture comes as its player has it: first the part of the surface every taskbar set's on that's its own, which is what
//! the set shows, and then, once its player's drawing it bigger for Twaterama, a surface of its own, faded in over it.
//!
//! A TV with no set on the taskbar (a live favorite, played for Twaterama alone) has nowhere to fly from: it comes out of the void
//! where it goes, from small, far back and nothing, and goes back into it as the rest fly home. In a mosaic, where they're edge to
//! edge, and in a grid, the focused one is known by a glow about it, over its neighbours, for a few seconds as the focus comes to
//! it; none's dimmed. Over everything, the logotype as it opens, and over that the bar for the mouse (bar.rs).

use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::System::{DispatcherQueue, DispatcherQueueTimer};
use windows::UI::Color;
use windows::UI::Composition::{
    AnimationDelayBehavior, AnimationDirection, AnimationIterationBehavior, CompositionBatchCompletedEventArgs, CompositionBatchTypes, CompositionBitmapInterpolationMode, CompositionBrush, CompositionEasingFunction, CompositionMaskBrush, CompositionObject, CompositionStretch, CompositionSurfaceBrush, Compositor,
    ContainerVisual, ICompositionSurface, SpriteVisual, Visual,
};
use windows_core::{HSTRING, IInspectable, Interface, h};
use windows_numerics::{Matrix3x2, Matrix4x4, Vector2, Vector3};

use crate::ink::{Ink, Line};
use crate::layout::{self, Place, Rect, View};
use crate::{R, w};

/// Which part of a surface is a stream's, where several streams are side by side on one (the taskbar sets'): its corner and size,
/// and the whole surface's size, in pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Part {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
    pub across: u32,
    pub down: u32,
}

/// A picture to show: a surface, and the part of it that's the stream's if it isn't all of it.
#[derive(Clone)]
pub struct Picture {
    pub surface: ICompositionSurface,
    pub part: Option<Part>,
    /// How wide what it shows is for how tall, if it isn't as wide as a TV here (16:9): a TV channel's feed, 4:3.
    pub shape: Option<f32>,
}

/// A TV's shape here, wide for tall.
const WIDE: f32 = 16.0 / 9.0;

/// The most of a TV's width and height the set's own picture takes in its corner: it's shown pixel for pixel, and smaller only
/// where that would take more of the TV than these.
const INSET: (f32, f32) = (0.3, 0.4);

/// How long it takes to be put away, and brought back, of what it takes to be left and opened: whoever's put it away is on to something
/// else, and whoever's back has seen it open.
const BRISK: f32 = 0.6;

/// How much of a TV its reflection shows, at most.
const MIRROR: f32 = 0.24;

/// The ease of a move: how long, after how long, and how it goes (a cubic Bézier, as CSS has them).
#[derive(Clone, Copy)]
pub struct Ease {
    ms: i64,
    after: i64,
    curve: (f32, f32, f32, f32),
}

pub const fn ease(ms: i64, curve: (f32, f32, f32, f32)) -> Ease {
    Ease { ms, after: 0, curve }
}

impl Ease {
    pub const fn after(self, after: i64) -> Ease {
        Ease { after, ..self }
    }
}

/// Going up and out from the taskbar: up quickly, across more slowly, so that each TV lifts off before it goes, on a curve.
const LIFT: Ease = ease(780, (0.12, 0.9, 0.2, 1.0));
const ACROSS: Ease = ease(900, (0.45, 0.0, 0.12, 1.0));
/// Coming back down to it: across first, then down onto its place, as if set down.
const HOME_ACROSS: Ease = ease(620, (0.35, 0.0, 0.25, 1.0));
const HOME_DOWN: Ease = ease(660, (0.55, 0.0, 0.85, 0.35));
/// Going from one TV to another.
const MOVE: Ease = ease(520, (0.22, 1.0, 0.36, 1.0));
/// Fading.
const FADE: Ease = ease(360, (0.4, 0.0, 0.2, 1.0));
/// A TV with no set on the taskbar, out of the void to its place, and back into it.
const EMERGE: Ease = ease(700, (0.2, 0.75, 0.25, 1.0));
const RECEDE: Ease = ease(560, (0.45, 0.0, 0.7, 0.6));

/// The glow about the focused TV in a mosaic or a grid: up at once, whole for five seconds, gone by ten (ms, from when it comes).
const GLOW_UP: i64 = 280;
const GLOW_HELD: i64 = 5_000;
const GLOW_GONE: i64 = 10_000;

/// The logotype as it opens (ms from the start): in, held, and gone.
const LOGO_IN: i64 = 250;
const LOGO_HELD: i64 = 2_600;
const LOGO_GONE: i64 = 3_200;

pub fn ms(n: i64) -> TimeSpan {
    TimeSpan { Duration: n * 10_000 }
}

pub fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

pub fn v3(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: z }
}

pub fn color(a: u8, r: u8, g: u8, b: u8) -> Color {
    Color { A: a, R: r, G: g, B: b }
}

/// A TV in Twaterama.
pub struct Tv {
    pub id: u32,
    pub name: String,
    pub title: String,
    /// Where its set is on the taskbar, which it flies from and back to.
    pub from: Rect,
    tile: ContainerVisual,
    /// A soft light about it, when it has the focus in the grid or floating.
    halo: SpriteVisual,
    low: (SpriteVisual, CompositionSurfaceBrush),
    high: (SpriteVisual, CompositionSurfaceBrush),
    dim: SpriteVisual,
    mirror: ContainerVisual,
    mirror_low: (SpriteVisual, CompositionSurfaceBrush),
    mirror_high: (SpriteVisual, CompositionSurfaceBrush),
    has_high: bool,
    /// The best picture it has, for another display to show too; and its set's own, which is that again once a bigger one's gone.
    best: Option<Picture>,
    own: Option<Picture>,
    /// Its set as the taskbar has it, small in a corner, when its bigger picture is another thing (a TV channel's feed).
    inset: (SpriteVisual, CompositionSurfaceBrush),
}

impl Tv {
    /// Whether it has no set on the taskbar (a favorite that's live, played for Twaterama alone): it comes out of the void and goes
    /// back into it, where the rest fly out of their sets and home to them.
    fn void(&self) -> bool {
        self.from.w <= 0.0 || self.from.h <= 0.0
    }
}

/// The glow about the focused TV in a mosaic or a grid, over its neighbours, as the mosaic's edge to edge: two of them, so that one can go
/// as the other comes on another TV, in a layer the display's size that keeps them on it.
struct Ring {
    layer: ContainerVisual,
    rings: [SpriteVisual; 2],
    front: usize,
    /// The TV it's about, by its number, and in which view, while it's up.
    on: Option<(u32, View)>,
    /// How far out from the TV's edge it reaches, in pixels.
    reach: f32,
}

/// Another display, which shows the TV `side` along from the focused one, big and dimmed: its picture on one of two panes,
/// the other faded in over it when it shows another TV.
struct Wall {
    side: i32,
    at: Rect,
    all: ContainerVisual,
    panes: [(SpriteVisual, CompositionSurfaceBrush); 2],
    front: usize,
    showing: Option<usize>,
}

pub struct Stage {
    pub c: Compositor,
    /// Everything, the size of all the displays together.
    pub root: ContainerVisual,
    black: SpriteVisual,
    void: ContainerVisual,
    /// The floor the row stands on, which the grid and the void have none of.
    floor: SpriteVisual,
    motes: ContainerVisual,
    shelf: ContainerVisual,
    words: ContainerVisual,
    /// The focused TV's name and what it's playing, and in a mosaic a dark backing under them, over the TV.
    label: Option<ContainerVisual>,
    /// The note at the top that says how it's showing them, and that Tab shows them another way, while it's up.
    note: Option<ContainerVisual>,
    ring: Ring,
    /// Over everything but the bar: the logotype as it opens, while it's up.
    over: ContainerVisual,
    logo: Option<ContainerVisual>,
    /// Over everything: the bar for the mouse (bar.rs).
    pub chrome: ContainerVisual,
    pub tvs: Vec<Tv>,
    /// The display the TVs are on (the taskbar's), in the root's pixels.
    pub display: Rect,
    pub view: View,
    pub focus: usize,
    size: (f32, f32),
    pub ink: Ink,
    pub a: Anim,
    /// What puts the TVs in their drawing order a moment into a move, if one's waiting to.
    reorder: Option<DispatcherQueueTimer>,
    /// The other displays.
    walls: Vec<Wall>,
}

impl Stage {
    /// A stage the size of `whole`, with the TVs on `display` and the ones beside the focused one on `others`.
    pub fn new(c: &Compositor, whole: Rect, display: Rect, others: &[Rect]) -> R<Stage> {
        let ink = Ink::new(c)?;
        let root = c.CreateContainerVisual().map_err(w)?;
        root.SetSize(v2(whole.w, whole.h)).map_err(w)?;
        let size = layout::size(display);
        let (fx, fy) = layout::focus_middle(display);

        let black = sprite(c, &c.CreateColorBrushWithColor(color(255, 0, 0, 0)).map_err(w)?, (whole.w, whole.h))?;
        black.SetOffset(v3(whole.x, whole.y, 0.0)).map_err(w)?;
        black.SetOpacity(0.0).map_err(w)?;

        // The void: a faint cold light behind where the focused TV goes, and the floor under it catching a little of it.
        let void = c.CreateContainerVisual().map_err(w)?;
        void.SetOpacity(0.0).map_err(w)?;
        let glow = c.CreateRadialGradientBrush().map_err(w)?;
        for (at, col) in [(0.0, color(84, 70, 92, 168)), (0.45, color(30, 40, 52, 110)), (1.0, color(0, 0, 0, 0))] {
            glow.ColorStops().map_err(w)?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, col).map_err(w)?).map_err(w)?;
        }
        let (gw, gh) = (display.w * 1.3, display.h * 1.15);
        let glow = sprite(c, &glow, (gw, gh))?;
        glow.SetOffset(v3(fx - gw / 2.0, fy - gh * 0.48, 0.0)).map_err(w)?;
        add(&void, &glow)?;
        let floor_at = fy + size.1 / 2.0 + display.h * 0.012;
        let floor = c.CreateLinearGradientBrush().map_err(w)?;
        floor.SetStartPoint(v2(0.5, 0.0)).map_err(w)?;
        floor.SetEndPoint(v2(0.5, 1.0)).map_err(w)?;
        for (at, col) in [(0.0, color(0, 150, 170, 230)), (0.05, color(16, 150, 170, 230)), (1.0, color(0, 0, 0, 0))] {
            floor.ColorStops().map_err(w)?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, col).map_err(w)?).map_err(w)?;
        }
        let floor = sprite(c, &floor, (display.w, display.h * 0.3))?;
        floor.SetOffset(v3(display.x, floor_at - display.h * 0.015, 0.0)).map_err(w)?;
        floor.SetOpacity(0.0).map_err(w)?;
        add(&void, &floor)?;

        // The TVs and the dust, in perspective about where the focused one is.
        let world = c.CreateContainerVisual().map_err(w)?;
        world.SetSize(v2(whole.w, whole.h)).map_err(w)?;
        world.SetTransformMatrix(perspective(fx, fy, layout::eye(display))).map_err(w)?;
        let motes = c.CreateContainerVisual().map_err(w)?;
        motes.SetOpacity(0.0).map_err(w)?;
        dust(c, &motes, display)?;
        let shelf = c.CreateContainerVisual().map_err(w)?;
        add(&world, &motes)?;
        add(&world, &shelf)?;
        let words = c.CreateContainerVisual().map_err(w)?;
        // The mosaic's glow and the grid's, over the TVs and under their names: one picture of a glow about a square, its middle left out, that a
        // nine-grid stretches to any TV's size without stretching the glow.
        let unit = display.h / 1080.0;
        let reach = (44.0 * unit).round().max(8.0);
        let glow = ink.ring(reach, (1.5 * unit).max(1.0))?;
        let layer = c.CreateContainerVisual().map_err(w)?;
        layer.SetOffset(v3(display.x, display.y, 0.0)).map_err(w)?;
        layer.SetSize(v2(display.w, display.h)).map_err(w)?;
        layer.SetClip(&c.CreateInsetClip().map_err(w)?).map_err(w)?;
        let mut rings = Vec::new();
        for _ in 0..2 {
            let source = c.CreateSurfaceBrushWithSurface(&glow).map_err(w)?;
            source.SetStretch(CompositionStretch::Fill).map_err(w)?;
            let nine = c.CreateNineGridBrush().map_err(w)?;
            nine.SetSource(&source.cast::<CompositionBrush>().map_err(w)?).map_err(w)?;
            nine.SetInsets(reach).map_err(w)?;
            nine.SetIsCenterHollow(true).map_err(w)?;
            let ring = sprite(c, &nine, (reach * 2.0 + 2.0, reach * 2.0 + 2.0))?;
            ring.SetOpacity(0.0).map_err(w)?;
            add(&layer, &ring)?;
            rings.push(ring);
        }
        let rings: [SpriteVisual; 2] = rings.try_into().map_err(|_| "the glow about a TV")?;
        let ring = Ring { layer, rings, front: 0, on: None, reach };
        for v in [black.cast::<Visual>().map_err(w)?, void.cast().map_err(w)?, world.cast().map_err(w)?, ring.layer.cast().map_err(w)?, words.cast().map_err(w)?] {
            root.Children().map_err(w)?.InsertAtTop(&v).map_err(w)?;
        }
        // The other displays, each with its own faint light behind where its picture goes.
        let mut walls = Vec::new();
        for (&at, side) in others.iter().zip(layout::sides(display, others)) {
            let all = c.CreateContainerVisual().map_err(w)?;
            all.SetOpacity(0.0).map_err(w)?;
            let p = layout::wall_picture(at);
            let glow = c.CreateRadialGradientBrush().map_err(w)?;
            for (at, col) in [(0.0, color(60, 70, 92, 168)), (0.5, color(22, 40, 52, 110)), (1.0, color(0, 0, 0, 0))] {
                glow.ColorStops().map_err(w)?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, col).map_err(w)?).map_err(w)?;
            }
            let glow = sprite(c, &glow, (at.w * 1.2, at.h * 1.2))?;
            glow.SetOffset(v3(at.x - at.w * 0.1, at.y - at.h * 0.1, 0.0)).map_err(w)?;
            add(&all, &glow)?;
            let face = c.CreateContainerVisual().map_err(w)?;
            face.SetSize(v2(p.w, p.h)).map_err(w)?;
            face.SetOffset(v3(p.x, p.y, 0.0)).map_err(w)?;
            face.SetClip(&c.CreateInsetClip().map_err(w)?).map_err(w)?;
            let panes = [picture_sprite(c, (p.w, p.h), None)?, picture_sprite(c, (p.w, p.h), None)?];
            for pane in &panes {
                pane.0.SetOpacity(0.0).map_err(w)?;
                add(&face, &pane.0)?;
            }
            // Dimmed: it's beside what's being watched, not what is.
            let dim = sprite(c, &c.CreateColorBrushWithColor(color(255, 0, 0, 0)).map_err(w)?, (p.w, p.h))?;
            dim.SetOpacity(0.42).map_err(w)?;
            add(&face, &dim)?;
            add(&all, &face)?;
            root.Children().map_err(w)?.InsertAtTop(&all).map_err(w)?;
            walls.push(Wall { side, at, all, panes, front: 0, showing: None });
        }
        // Over all of it, the logotype, and over that the bar.
        let over = c.CreateContainerVisual().map_err(w)?;
        let chrome = c.CreateContainerVisual().map_err(w)?;
        for v in [&over, &chrome] {
            root.Children().map_err(w)?.InsertAtTop(v).map_err(w)?;
        }
        Ok(Stage { c: c.clone(), root, black, void, floor, motes, shelf, words, label: None, note: None, ring, over, logo: None, chrome, tvs: Vec::new(), display, view: View::Row, focus: 0, size, ink, a: Anim::new(c), reorder: None, walls })
    }

    /// The same, the size of `whole` with the TVs on `display` now, and the TVs it has, with their pictures: for when it's found that
    /// the TVs are on another display than was thought, before it's opened.
    pub fn moved(&self, whole: Rect, display: Rect, others: &[Rect]) -> R<Stage> {
        let mut stage = Stage::new(&self.c, whole, display, others)?;
        for tv in &self.tvs {
            stage.add(tv.id, &tv.name, &tv.title, tv.from, tv.own.clone())?;
            if tv.has_high
                && let Some(best) = tv.best.clone()
            {
                stage.picture(tv.id, best, true)?;
            }
        }
        Ok(stage)
    }

    /// One more TV, sitting where its set is on the taskbar, showing `low` if there's a picture yet.
    pub fn add(&mut self, id: u32, name: &str, title: &str, from: Rect, picture: Option<Picture>) -> R<()> {
        let c = &self.c;
        let (bw, bh) = self.size;
        let tile = c.CreateContainerVisual().map_err(w)?;
        tile.SetSize(v2(bw, bh)).map_err(w)?;
        tile.SetCenterPoint(v3(bw / 2.0, bh / 2.0, 0.0)).map_err(w)?;
        tile.SetRotationAxis(v3(0.0, 1.0, 0.0)).map_err(w)?;
        // Its halo, under its face: a light the size of it that only its shadow shows, blurred out about its edges.
        let halo = sprite(c, &c.CreateColorBrushWithColor(color(255, 14, 16, 22)).map_err(w)?, (bw, bh))?;
        let glow = c.CreateDropShadow().map_err(w)?;
        glow.SetColor(color(255, 150, 185, 255)).map_err(w)?;
        glow.SetBlurRadius(bw * 0.06).map_err(w)?;
        glow.SetOpacity(0.75).map_err(w)?;
        halo.SetShadow(&glow).map_err(w)?;
        halo.SetOpacity(0.0).map_err(w)?;
        // Its face, square at the corners: the stream's picture, a bigger one over it once there is one, and a darkening.
        let face = c.CreateContainerVisual().map_err(w)?;
        face.SetSize(v2(bw, bh)).map_err(w)?;
        face.SetClip(&c.CreateInsetClip().map_err(w)?).map_err(w)?;
        let backing = sprite(c, &c.CreateColorBrushWithColor(color(255, 10, 10, 14)).map_err(w)?, (bw, bh))?;
        add(&face, &backing)?;
        let low = picture_sprite(c, (bw, bh), None)?;
        let high = picture_sprite(c, (bw, bh), None)?;
        high.0.SetOpacity(0.0).map_err(w)?;
        let dim = sprite(c, &c.CreateColorBrushWithColor(color(255, 0, 0, 0)).map_err(w)?, (bw, bh))?;
        dim.SetOpacity(0.0).map_err(w)?;
        // The set itself, in the corner, pixel for pixel as the taskbar has it, with a soft shadow under it: however big the TV
        // is, and as it grows and shrinks, the compositor undoes its scale for it (and keeps it as far in from the corner). Only
        // where that would take more of the TV than `INSET` says does it shrink with it.
        let (fw, fh) = (from.w.max(1.0).round(), from.h.max(1.0).round());
        let inset = picture_sprite(c, (fw, fh), None)?;
        let margin = (self.display.h * 0.014).round();
        let k = format!("Min(1, Min({} * bw * t.Scale.X / fw, {} * bh * t.Scale.Y / fh))", INSET.0, INSET.1);
        let undo = c.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3({k} / Max(t.Scale.X, 0.001), {k} / Max(t.Scale.Y, 0.001), 1)"))).map_err(w)?;
        let corner = c.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(bw - (m + fw * {k}) / Max(t.Scale.X, 0.001), bh - (m + fh * {k}) / Max(t.Scale.Y, 0.001), 0)"))).map_err(w)?;
        for e in [&undo, &corner] {
            e.SetReferenceParameter(h!("t"), &tile).map_err(w)?;
            for (name, value) in [(h!("bw"), bw), (h!("bh"), bh), (h!("m"), margin), (h!("fw"), fw), (h!("fh"), fh)] {
                e.SetScalarParameter(name, value).map_err(w)?;
            }
        }
        inset.0.StartAnimation(h!("Scale"), &undo).map_err(w)?;
        inset.0.StartAnimation(h!("Offset"), &corner).map_err(w)?;
        let under = c.CreateDropShadow().map_err(w)?;
        under.SetBlurRadius(margin * 0.8).map_err(w)?;
        under.SetOpacity(0.8).map_err(w)?;
        inset.0.SetShadow(&under).map_err(w)?;
        inset.0.SetOpacity(0.0).map_err(w)?;
        for v in [&low.0, &high.0, &inset.0, &dim] {
            add(&face, v)?;
        }
        // Its reflection: the same, upside down under it, fading out as it goes down.
        let mirror = c.CreateContainerVisual().map_err(w)?;
        mirror.SetSize(v2(bw, bh)).map_err(w)?;
        mirror.SetOffset(v3(0.0, bh + bh * 0.012, 0.0)).map_err(w)?;
        mirror.SetTransformMatrix(Matrix4x4 { M11: 1.0, M22: -1.0, M33: 1.0, M44: 1.0, M42: bh, ..Default::default() }).map_err(w)?;
        mirror.SetClip(&c.CreateInsetClip().map_err(w)?).map_err(w)?;
        mirror.SetOpacity(0.0).map_err(w)?;
        let mirror_low = picture_sprite(c, (bw, bh), Some(fading(c)?))?;
        let mirror_high = picture_sprite(c, (bw, bh), Some(fading(c)?))?;
        mirror_high.0.SetOpacity(0.0).map_err(w)?;
        add(&mirror, &mirror_low.0)?;
        add(&mirror, &mirror_high.0)?;
        add(&tile, &mirror)?;
        add(&tile, &halo)?;
        add(&tile, &face)?;
        add(&self.shelf, &tile)?;
        let mut tv = Tv { id, name: name.to_string(), title: title.to_string(), from, tile, halo, low, high, dim, mirror, mirror_low, mirror_high, has_high: false, best: None, own: None, inset };
        if tv.void() {
            // Nowhere yet, and not seen, till it comes out of the void.
            tv.tile.SetOpacity(0.0).map_err(w)?;
            let (mx, my) = layout::focus_middle(self.display);
            tv.tile.SetOffset(v3(mx - bw / 2.0, my - bh / 2.0, 0.0)).map_err(w)?;
        } else {
            self.sit(&tv, from)?;
        }
        if let Some(p) = picture {
            show(&self.a, self.size, &mut tv, p, false)?;
        }
        self.tvs.push(tv);
        Ok(())
    }

    /// What TV `id`'s playing is `title` now: said under it, if it's the one with the focus.
    pub fn title(&mut self, id: u32, title: &str) -> R<()> {
        self.say_of(id, |tv| &mut tv.title, title)
    }

    /// TV `id` is showing somebody else now: `name`.
    pub fn rename(&mut self, id: u32, name: &str) -> R<()> {
        self.say_of(id, |tv| &mut tv.name, name)
    }

    fn say_of(&mut self, id: u32, what: fn(&mut Tv) -> &mut String, words: &str) -> R<()> {
        let Some(i) = self.tvs.iter().position(|t| t.id == id) else { return Ok(()) };
        let what = what(&mut self.tvs[i]);
        if what == words {
            return Ok(());
        }
        *what = words.to_string();
        if i == self.focus && self.label.is_some() {
            self.unname()?;
            self.name(0)?;
        }
        Ok(())
    }

    /// Shows `p` on TV `id`: as its first picture (`high` false), or a bigger one faded in over that.
    pub fn picture(&mut self, id: u32, p: Picture, high: bool) -> R<()> {
        let size = self.size;
        let Some(i) = self.tvs.iter().position(|t| t.id == id) else { return Ok(()) };
        show(&self.a, size, &mut self.tvs[i], p, high)?;
        self.on_walls(i)
    }

    /// TV `id` has no bigger picture any more (`high`), and shows its set's own again as it did; or no picture of its set's own,
    /// and shows nothing of it.
    pub fn unpicture(&mut self, id: u32, high: bool) -> R<()> {
        let Some(i) = self.tvs.iter().position(|t| t.id == id) else { return Ok(()) };
        unshow(&self.a, &mut self.tvs[i], high)?;
        self.on_walls(i)
    }

    /// Another display showing TV `i` shows its best picture now at once.
    fn on_walls(&self, i: usize) -> R<()> {
        if let Some(best) = &self.tvs[i].best {
            for wall in self.walls.iter().filter(|wall| wall.showing == Some(i)) {
                let p = layout::wall_picture(wall.at);
                fit(&wall.panes[wall.front], best, (p.w, p.h))?;
            }
        }
        Ok(())
    }

    /// Each other display shows the TV its side has of the focus, if there's one there and it isn't full screen: the new one's
    /// picture faded in over the old, and the display brought up or down as a whole.
    fn walls(&mut self, after: i64) -> R<()> {
        let n = self.tvs.len() as i32;
        for wall in &mut self.walls {
            let at = self.focus as i32 + wall.side;
            let wanted = (self.view != View::Full && (0..n).contains(&at)).then_some(at as usize).filter(|&i| self.tvs[i].best.is_some());
            self.a.fade(&wall.all, if wanted.is_some() { 1.0 } else { 0.0 }, ease(700, (0.3, 0.0, 0.2, 1.0)).after(after))?;
            let Some(i) = wanted else { continue };
            if wall.showing == Some(i) {
                continue;
            }
            let back = 1 - wall.front;
            let p = layout::wall_picture(wall.at);
            if let Some(best) = &self.tvs[i].best {
                fit(&wall.panes[back], best, (p.w, p.h))?;
            }
            // The first's put up as the display comes up; another crosses over the last.
            if wall.showing.is_none() {
                wall.panes[back].0.SetOpacity(1.0).map_err(w)?;
                wall.panes[wall.front].0.SetOpacity(0.0).map_err(w)?;
            } else {
                self.a.fade(&wall.panes[back].0, 1.0, ease(600, (0.3, 0.0, 0.2, 1.0)).after(after))?;
                self.a.fade(&wall.panes[wall.front].0, 0.0, ease(600, (0.3, 0.0, 0.2, 1.0)).after(after + 200))?;
            }
            (wall.front, wall.showing) = (back, Some(i));
        }
        Ok(())
    }

    /// Puts TV `tv` at once where its set is on the taskbar, whatever it was on its way to.
    fn sit(&self, tv: &Tv, at: Rect) -> R<()> {
        let (bw, bh) = self.size;
        let (mx, my) = at.middle();
        still(tv);
        tv.tile.SetOffset(v3(mx - bw / 2.0, my - bh / 2.0, 0.0)).map_err(w)?;
        tv.tile.SetScale(v3(at.w / bw, at.h / bh, 1.0)).map_err(w)?;
        tv.tile.SetRotationAngleInDegrees(0.0).map_err(w)?;
        Ok(())
    }

    /// Everything comes up, as `view`: the black over the desktop, the TVs off the taskbar to their places, staggered from the
    /// focused one outwards (those with no set there out of the void), then the void, and the focused one's name. With no TVs
    /// yet, the void alone, for them to come into.
    pub fn open(&mut self, focus: usize, view: View) -> R<()> {
        self.up(focus, view, true)
    }

    /// Puts it all away, as `close` does, but briskly, and to come back (`back`).
    pub fn put_away(&mut self, done: impl FnMut() + Send + 'static) -> R<()> {
        self.a.pace.set(BRISK);
        let put = self.close(done);
        self.a.pace.set(1.0);
        put
    }

    /// Everything comes back up after `put_away`, as it did when it opened, but briskly, and with no logotype. The TVs come from their
    /// sets, as those are on the taskbar now, and out of the void if they've got there (`landed`); called back on their way, they come
    /// from wherever they are.
    pub fn back(&mut self, focus: usize, view: View, landed: bool) -> R<()> {
        self.unname()?;
        self.note("", "", 0, 0)?;
        if landed {
            for tv in self.tvs.iter().filter(|tv| !tv.void()) {
                self.sit(tv, tv.from)?;
            }
        }
        self.a.pace.set(BRISK);
        let up = self.up(focus, view, landed);
        self.a.pace.set(1.0);
        self.a.fade(&self.chrome, 1.0, ease(1, (0.3, 0.0, 0.2, 1.0)))?;
        up
    }

    /// TV `id`'s set is at `from` on the taskbar now, which it goes home to and comes out from.
    pub fn placed(&mut self, id: u32, from: Rect) {
        if let Some(tv) = self.tvs.iter_mut().find(|t| t.id == id && !t.void()) {
            tv.from = from;
        }
    }

    /// What `open` does, and `back`: a TV with no set on the taskbar comes out of the void if it's in it (`from_void`), or else from
    /// where it is.
    fn up(&mut self, focus: usize, view: View, from_void: bool) -> R<()> {
        self.focus = focus.min(self.tvs.len().saturating_sub(1));
        self.view = view;
        self.order()?;
        self.a.fade(&self.black, 1.0, ease(720, (0.45, 0.0, 0.25, 1.0)))?;
        self.a.fade(&self.void, 1.0, ease(1100, (0.3, 0.0, 0.2, 1.0)).after(380))?;
        self.a.fade(&self.floor, if view.floor() { 1.0 } else { 0.0 }, ease(1100, (0.3, 0.0, 0.2, 1.0)).after(380))?;
        self.a.fade(&self.motes, 1.0, ease(1600, (0.3, 0.0, 0.2, 1.0)).after(520))?;
        let n = self.tvs.len();
        for (i, tv) in self.tvs.iter().enumerate() {
            let p = layout::place(self.view, self.display, i, self.focus, n);
            let after = 45 * i.abs_diff(self.focus) as i64;
            if tv.void() && from_void {
                // As the black comes up, so that it's never seen over the desktop.
                self.emerge(tv, p, after + 250)?;
            } else {
                self.fly(tv, p, LIFT.after(after), ACROSS.after(after))?;
                self.a.fade(&tv.tile, p.shown, FADE.after(after + 200))?;
            }
            self.a.fade(&tv.dim, p.dim, ease(700, (0.3, 0.0, 0.2, 1.0)).after(after + 250))?;
            self.a.fade(&tv.mirror, if self.view.floor() { MIRROR } else { 0.0 } * (1.0 - p.dim) * p.shown, ease(600, (0.3, 0.0, 0.2, 1.0)).after(after + 480))?;
            self.a.fade(&tv.halo, self.halo(i), ease(700, (0.3, 0.0, 0.2, 1.0)).after(after + 500))?;
        }
        self.drift()?;
        self.bob()?;
        self.walls(700)?;
        self.ring(MOVE, 720)?;
        // Full screen has no name.
        if view != View::Full { self.name(620) } else { Ok(()) }
    }

    /// The logotype, centred on the display as it opens: `word` under its mark, on a soft dark that has no edge, so that it reads
    /// over any picture (a mosaic's, edge to edge, too). It comes up a moment in, growing a little as it does, stays, and goes,
    /// drifting up as it does; and it's taken out once it's gone. Nothing said, nothing shown.
    pub fn logo(&mut self, word: &str) -> R<()> {
        if word.trim().is_empty() {
            return Ok(());
        }
        let d = self.display;
        let unit = d.h / 1080.0;
        // A little bigger than the words about the TVs.
        let (surface, wide, tall) = self.ink.logo(word, unit * 1.3)?;
        let logo = self.c.CreateContainerVisual().map_err(w)?;
        logo.SetSize(v2(wide, tall)).map_err(w)?;
        logo.SetCenterPoint(v3(wide / 2.0, tall / 2.0, 0.0)).map_err(w)?;
        let dark = self.c.CreateRadialGradientBrush().map_err(w)?;
        for (at, col) in [(0.0, color(190, 0, 0, 0)), (0.42, color(150, 0, 0, 0)), (0.72, color(60, 0, 0, 0)), (1.0, color(0, 0, 0, 0))] {
            dark.ColorStops().map_err(w)?.Append(&self.c.CreateColorGradientStopWithOffsetAndColor(at, col).map_err(w)?).map_err(w)?;
        }
        let (dw, dh) = (wide * 2.3, tall * 2.6);
        let backing = sprite(&self.c, &dark, (dw, dh))?;
        backing.SetOffset(v3((wide - dw) / 2.0, (tall - dh) / 2.0, 0.0)).map_err(w)?;
        add(&logo, &backing)?;
        add(&logo, &sprite(&self.c, &self.c.CreateSurfaceBrushWithSurface(&surface).map_err(w)?, (wide, tall))?)?;
        // A touch above the middle, where the eye takes the middle to be.
        let (x, y) = ((d.x + (d.w - wide) / 2.0).round(), (d.y + d.h * 0.48 - tall / 2.0).round());
        logo.SetOffset(v3(x, y, 0.0)).map_err(w)?;
        logo.SetOpacity(0.0).map_err(w)?;
        logo.SetScale(v3(0.96, 0.96, 1.0)).map_err(w)?;
        add(&self.over, &logo)?;
        let batch = self.c.CreateScopedBatch(CompositionBatchTypes::Animation).map_err(w)?;
        let all = (LOGO_GONE - LOGO_IN) as f32;
        let held = (LOGO_HELD - LOGO_IN) as f32 / all;
        let soft = self.a.curve(ease(1, (0.3, 0.0, 0.2, 1.0)))?;
        let out = self.a.curve(ease(1, (0.45, 0.0, 0.6, 1.0)))?;
        let a = self.c.CreateScalarKeyFrameAnimation().map_err(w)?;
        a.InsertKeyFrameWithEasingFunction(450.0 / all, 1.0, &soft).map_err(w)?;
        a.InsertKeyFrameWithEasingFunction(held, 1.0, &soft).map_err(w)?;
        a.InsertKeyFrameWithEasingFunction(1.0, 0.0, &out).map_err(w)?;
        a.SetDuration(ms(LOGO_GONE - LOGO_IN)).map_err(w)?;
        a.SetDelayTime(ms(LOGO_IN)).map_err(w)?;
        logo.StartAnimation(h!("Opacity"), &a).map_err(w)?;
        self.a.to(&logo, "Scale", v3(1.0, 1.0, 1.0), ease(1100, (0.2, 0.8, 0.2, 1.0)).after(LOGO_IN))?;
        let up = self.c.CreateVector3KeyFrameAnimation().map_err(w)?;
        up.InsertKeyFrameWithEasingFunction(held, v3(x, y, 0.0), &soft).map_err(w)?;
        up.InsertKeyFrameWithEasingFunction(1.0, v3(x, y - (16.0 * unit).round(), 0.0), &out).map_err(w)?;
        up.SetDuration(ms(LOGO_GONE - LOGO_IN)).map_err(w)?;
        up.SetDelayTime(ms(LOGO_IN)).map_err(w)?;
        logo.StartAnimation(h!("Offset"), &up).map_err(w)?;
        batch.End().map_err(w)?;
        let (over, gone) = (self.over.clone(), logo.clone());
        let _ = batch.Completed(&TypedEventHandler::<IInspectable, CompositionBatchCompletedEventArgs>::new(move |_, _| {
            let _ = over.Children().and_then(|c| c.Remove(&gone));
            Ok(())
        }));
        self.logo = Some(logo);
        Ok(())
    }

    /// The glow about the focused TV in a mosaic or a grid, after `after` ms: as the focus comes to a TV, or the view's come to, it's
    /// up at once, stays five seconds and fades, gone by ten; the TV moving, it goes with it on `m`. In the other views, none.
    fn ring(&mut self, m: Ease, after: i64) -> R<()> {
        let n = self.tvs.len();
        let Some(r) = layout::ringed(self.view, self.display, self.focus, n) else {
            if self.ring.on.take().is_some() {
                self.a.fade(&self.ring.rings[self.ring.front], 0.0, ease(220, (0.4, 0.0, 1.0, 1.0)))?;
            }
            return Ok(());
        };
        let on = (self.tvs[self.focus.min(n - 1)].id, self.view);
        let (d, g) = (self.display, self.ring.reach);
        let (at, size) = (v3(r.x - d.x - g, r.y - d.y - g, 0.0), v2(r.w + 2.0 * g, r.h + 2.0 * g));
        if self.ring.on == Some(on) {
            let front = &self.ring.rings[self.ring.front];
            self.a.to(front, "Offset", at, m)?;
            return self.a.to2(front, "Size", size, m);
        }
        if self.ring.on.is_some() {
            self.a.fade(&self.ring.rings[self.ring.front], 0.0, ease(240, (0.4, 0.0, 1.0, 1.0)))?;
        }
        let back = 1 - self.ring.front;
        let ring = &self.ring.rings[back];
        for what in [h!("Offset"), h!("Size")] {
            let _ = ring.StopAnimation(what);
        }
        ring.SetOffset(at).map_err(w)?;
        ring.SetSize(size).map_err(w)?;
        let all = GLOW_GONE as f32;
        let (soft, out) = (self.a.curve(ease(1, (0.3, 0.0, 0.2, 1.0)))?, self.a.curve(ease(1, (0.4, 0.0, 0.5, 1.0)))?);
        let a = self.c.CreateScalarKeyFrameAnimation().map_err(w)?;
        a.InsertKeyFrame(0.0, 0.0).map_err(w)?;
        a.InsertKeyFrameWithEasingFunction(GLOW_UP as f32 / all, 1.0, &soft).map_err(w)?;
        a.InsertKeyFrameWithEasingFunction(GLOW_HELD as f32 / all, 1.0, &soft).map_err(w)?;
        a.InsertKeyFrameWithEasingFunction(1.0, 0.0, &out).map_err(w)?;
        a.SetDuration(ms(GLOW_GONE)).map_err(w)?;
        if after > 0 {
            a.SetDelayTime(ms(after)).map_err(w)?;
            a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay).map_err(w)?;
        }
        ring.StartAnimation(h!("Opacity"), &a).map_err(w)?;
        (self.ring.front, self.ring.on) = (back, Some(on));
        Ok(())
    }

    /// Where a TV with no set on the taskbar is in the void, before it comes to `p` and after it's gone from it: smaller, further
    /// back and a little higher.
    fn in_void(&self, p: Place) -> Place {
        Place { y: p.y - self.display.h * 0.045, z: p.z - self.size.0 * 0.55, scale: p.scale * 0.6, ..p }
    }

    /// Brings `tv`, which has no set on the taskbar, out of the void to `p` after `after` ms: from small, further back and higher, and
    /// from nothing, already where it's going.
    fn emerge(&self, tv: &Tv, p: Place, after: i64) -> R<()> {
        let (bw, bh) = self.size;
        let from = self.in_void(p);
        still(tv);
        tv.tile.SetOffset(v3(from.x - bw / 2.0, from.y - bh / 2.0, from.z)).map_err(w)?;
        tv.tile.SetScale(v3(from.scale, from.scale, 1.0)).map_err(w)?;
        tv.tile.SetRotationAngleInDegrees(p.turn).map_err(w)?;
        tv.tile.SetOpacity(0.0).map_err(w)?;
        sharp(tv, self.size, p.scale)?;
        self.a.to(&tv.tile, "Offset", v3(p.x - bw / 2.0, p.y - bh / 2.0, p.z), EMERGE.after(after))?;
        self.a.to(&tv.tile, "Scale", v3(p.scale, p.scale, 1.0), EMERGE.after(after))?;
        self.a.fade(&tv.tile, p.shown, ease(700, (0.3, 0.0, 0.3, 1.0)).after(after))
    }

    /// Takes `tv`, which has no set on the taskbar, back into the void from `p`, after `after` ms: the way it came, the other way.
    fn recede(&self, tv: &Tv, p: Place, after: i64) -> R<()> {
        let (bw, bh) = self.size;
        let to = self.in_void(p);
        self.a.to(&tv.tile, "Offset", v3(to.x - bw / 2.0, to.y - bh / 2.0, to.z), RECEDE.after(after))?;
        self.a.to(&tv.tile, "Scale", v3(to.scale, to.scale, 1.0), RECEDE.after(after))?;
        self.a.fade(&tv.tile, 0.0, ease(480, (0.4, 0.0, 0.8, 0.6)).after(after))
    }

    /// How much of TV `i`'s halo shows: all of it when it has the focus, floating, none otherwise.
    fn halo(&self, i: usize) -> f32 {
        if i == self.focus && self.view == View::Float { 1.0 } else { 0.0 }
    }

    /// Floating, every TV but the focused one bobs about its place, each its own slow way, for as long as it's floating; otherwise
    /// they're each brought to rest where they are.
    fn bob(&self) -> R<()> {
        for (i, tv) in self.tvs.iter().enumerate() {
            if self.view == View::Float && i != self.focus {
                let k = i as f32;
                let a = self.c.CreateVector2KeyFrameAnimation().map_err(w)?;
                let sway = self.c.CreateCubicBezierEasingFunction(v2(0.45, 0.0), v2(0.55, 1.0)).map_err(w)?;
                a.InsertKeyFrameWithEasingFunction(0.5, v2(0.035 * (k * 1.7).sin(), 0.05 * (k * 2.3).cos()), &sway).map_err(w)?;
                a.InsertKeyFrameWithEasingFunction(1.0, v2(-0.03 * (k * 1.3).cos(), -0.04 * (k * 0.9).sin()), &sway).map_err(w)?;
                a.SetDuration(ms(9_000 + (i as i64 * 1_731) % 6_000)).map_err(w)?;
                a.SetDelayTime(ms(MOVE.ms)).map_err(w)?;
                a.SetIterationBehavior(AnimationIterationBehavior::Forever).map_err(w)?;
                a.SetDirection(AnimationDirection::Alternate).map_err(w)?;
                tv.tile.StartAnimation(&HSTRING::from("AnchorPoint"), &a).map_err(w)?;
            } else {
                let a = self.c.CreateVector2KeyFrameAnimation().map_err(w)?;
                a.InsertKeyFrameWithEasingFunction(1.0, v2(0.0, 0.0), &self.a.curve(MOVE)?).map_err(w)?;
                a.SetDuration(ms(MOVE.ms)).map_err(w)?;
                tv.tile.StartAnimation(&HSTRING::from("AnchorPoint"), &a).map_err(w)?;
            }
        }
        Ok(())
    }

    /// Everything goes back: the name, the void and the dust first, the TVs back down onto their sets, and the black after them.
    /// `done` is called once it's all down.
    pub fn close(&mut self, done: impl FnMut() + Send + 'static) -> R<()> {
        let batch = self.c.CreateScopedBatch(CompositionBatchTypes::Animation).map_err(w)?;
        let quick = ease(220, (0.4, 0.0, 1.0, 1.0));
        if let Some(label) = &self.label {
            self.a.fade(label, 0.0, quick)?;
        }
        if let Some(note) = &self.note {
            self.a.fade(note, 0.0, quick)?;
        }
        if let Some(logo) = &self.logo {
            self.a.fade(logo, 0.0, quick)?;
        }
        self.a.fade(&self.chrome, 0.0, quick)?;
        self.a.fade(&self.void, 0.0, ease(380, (0.4, 0.0, 1.0, 1.0)))?;
        self.a.fade(&self.motes, 0.0, ease(300, (0.4, 0.0, 1.0, 1.0)))?;
        self.a.fade(&self.floor, 0.0, ease(380, (0.4, 0.0, 1.0, 1.0)))?;
        for wall in &self.walls {
            self.a.fade(&wall.all, 0.0, ease(380, (0.4, 0.0, 1.0, 1.0)))?;
        }
        // Where each is as it goes: those with no set go back into the void from there.
        let n = self.tvs.len();
        let was: Vec<Place> = (0..n).map(|i| layout::place(self.view, self.display, i, self.focus, n)).collect();
        self.view = View::Row;
        self.ring(MOVE, 0)?;
        self.bob()?;
        for (i, tv) in self.tvs.iter().enumerate() {
            let after = 35 * i.abs_diff(self.focus) as i64;
            self.a.fade(&tv.mirror, 0.0, quick)?;
            self.a.fade(&tv.halo, 0.0, quick)?;
            self.a.fade(&tv.dim, 0.0, ease(500, (0.4, 0.0, 0.2, 1.0)).after(after))?;
            if tv.void() {
                self.recede(tv, was[i], after)?;
                continue;
            }
            self.a.fade(&tv.tile, 1.0, quick)?;
            let home = Place { x: tv.from.middle().0, y: tv.from.middle().1, z: 0.0, scale: 0.0, turn: 0.0, dim: 0.0, shown: 1.0 };
            self.fly_home(tv, home, after)?;
        }
        self.a.fade(&self.black, 0.0, ease(520, (0.45, 0.0, 0.55, 1.0)).after(260))?;
        batch.End().map_err(w)?;
        let done = std::sync::Mutex::new(done);
        batch
            .Completed(&TypedEventHandler::<IInspectable, CompositionBatchCompletedEventArgs>::new(move |_, _| {
                if let Ok(mut done) = done.lock() {
                    (*done)();
                }
                Ok(())
            }))
            .map_err(w)?;
        Ok(())
    }

    /// Focus on TV `focus` (as near as there is), seen as `view`: every TV moves to its new place, together.
    pub fn go(&mut self, focus: usize, view: View) -> R<()> {
        let focus = focus.min(self.tvs.len().saturating_sub(1));
        if (focus, view) == (self.focus, self.view) {
            return Ok(());
        }
        let moved = focus != self.focus;
        let switched = view != self.view;
        (self.focus, self.view) = (focus, view);
        // Into full screen and out, and from one view to another, a little slower than along the row.
        let m = if view == View::Full { ease(640, (0.3, 0.9, 0.2, 1.0)) } else if switched { ease(760, (0.3, 0.8, 0.2, 1.0)) } else { MOVE };
        self.settle(m, None)?;
        if switched && view != View::Full {
            self.a.fade(&self.floor, if view.floor() { 1.0 } else { 0.0 }, m)?;
        }
        self.drift()?;
        self.bob()?;
        self.walls(if moved { 120 } else { 0 })?;
        self.ring(m, if switched { 420 } else { 180 })?;
        if moved || switched {
            self.order_soon()?;
        }
        // Its name: the old one goes at once, and the new one comes once it's nearly there. Full screen has none.
        if moved || switched {
            self.unname()?;
        }
        if view != View::Full && self.label.is_none() { self.name(if switched { 420 } else { 260 }) } else { Ok(()) }
    }

    /// Every TV to its place for the view and the focus, on `m`; but for TV `joining`, which flies up from its set to it, or comes
    /// out of the void if it has none.
    fn settle(&self, m: Ease, joining: Option<usize>) -> R<()> {
        let n = self.tvs.len();
        for (i, tv) in self.tvs.iter().enumerate() {
            let p = layout::place(self.view, self.display, i, self.focus, n);
            if joining == Some(i) && tv.void() {
                self.emerge(tv, p, 120)?;
                self.a.fade(&tv.dim, p.dim, m)?;
                self.a.fade(&tv.mirror, if self.view.floor() { MIRROR * (1.0 - p.dim) * p.shown } else { 0.0 }, m.after(300))?;
                self.a.fade(&tv.halo, self.halo(i), m.after(300))?;
                continue;
            }
            if joining == Some(i) {
                self.fly(tv, p, LIFT, ACROSS)?;
            } else {
                self.a.to(&tv.tile, "Offset", v3(p.x - self.size.0 / 2.0, p.y - self.size.1 / 2.0, p.z), m)?;
                self.a.to(&tv.tile, "Scale", v3(p.scale, p.scale, 1.0), m)?;
                self.a.to_s(&tv.tile, "RotationAngleInDegrees", p.turn, m)?;
            }
            self.a.fade(&tv.dim, p.dim, m)?;
            sharp(tv, self.size, p.scale)?;
            self.a.fade(&tv.tile, p.shown, if p.shown > 0.0 { FADE } else { ease(300, (0.4, 0.0, 1.0, 1.0)) })?;
            self.a.fade(&tv.mirror, if self.view.floor() { MIRROR * (1.0 - p.dim) * p.shown } else { 0.0 }, m)?;
            self.a.fade(&tv.halo, self.halo(i), m)?;
        }
        Ok(())
    }

    /// The name that's up goes, and is taken out once it's gone; nothing else has it.
    fn unname(&mut self) -> R<()> {
        let Some(label) = self.label.take() else { return Ok(()) };
        let words = self.words.clone();
        let batch = self.c.CreateScopedBatch(CompositionBatchTypes::Animation).map_err(w)?;
        self.a.fade(&label, 0.0, ease(140, (0.4, 0.0, 1.0, 1.0)))?;
        batch.End().map_err(w)?;
        let _ = batch.Completed(&TypedEventHandler::<IInspectable, CompositionBatchCompletedEventArgs>::new(move |_, _| {
            let _ = words.Children().and_then(|c| c.Remove(&label));
            Ok(())
        }));
        Ok(())
    }

    /// The note at the top of the display, centred: `name`, how it's showing the TVs, and `hint` under it, smaller. It comes up after
    /// `after` ms, a little way down as it does, stays `hold` ms and goes; one that's up already goes at once, for this one.
    pub fn note(&mut self, name: &str, hint: &str, after: i64, hold: i64) -> R<()> {
        if let Some(old) = self.note.take() {
            let words = self.words.clone();
            let batch = self.c.CreateScopedBatch(CompositionBatchTypes::Animation).map_err(w)?;
            self.a.fade(&old, 0.0, ease(120, (0.4, 0.0, 1.0, 1.0)))?;
            batch.End().map_err(w)?;
            let _ = batch.Completed(&TypedEventHandler::<IInspectable, CompositionBatchCompletedEventArgs>::new(move |_, _| {
                let _ = words.Children().and_then(|c| c.Remove(&old));
                Ok(())
            }));
        }
        if hint.is_empty() {
            return Ok(());
        }
        let d = self.display;
        let unit = d.h / 1080.0;
        let lines = [Line { text: name, size: 25.0 * unit, weight: 600, color: [1.0, 1.0, 1.0, 0.94] }, Line { text: hint, size: 17.0 * unit, weight: 400, color: [0.86, 0.9, 1.0, 0.62] }];
        let (surface, wide, tall) = self.ink.words(&lines, d.w * 0.5, 5.0 * unit)?;
        let (pad_x, pad_y) = (24.0 * unit, 10.0 * unit);
        let note = self.c.CreateContainerVisual().map_err(w)?;
        add(&note, &sprite(&self.c, &self.c.CreateColorBrushWithColor(color(170, 9, 10, 14)).map_err(w)?, (wide + pad_x * 2.0, tall + pad_y * 2.0))?)?;
        // A hairline of light along its top, as on glass.
        add(&note, &sprite(&self.c, &self.c.CreateColorBrushWithColor(color(34, 255, 255, 255)).map_err(w)?, (wide + pad_x * 2.0, unit.max(1.0)))?)?;
        let text = sprite(&self.c, &self.c.CreateSurfaceBrushWithSurface(&surface).map_err(w)?, (wide, tall))?;
        text.SetOffset(v3(pad_x, pad_y, 0.0)).map_err(w)?;
        add(&note, &text)?;
        // Above the grid's top row, which is about an eighth of the way down.
        let (x, y) = (d.x + (d.w - wide - pad_x * 2.0) / 2.0, d.y + d.h * 0.018);
        note.SetOffset(v3(x, y - 10.0 * unit, 0.0)).map_err(w)?;
        note.SetOpacity(0.0).map_err(w)?;
        add(&self.words, &note)?;
        let soft = self.a.curve(ease(1, (0.3, 0.0, 0.2, 1.0)))?;
        let all = (hold + 700) as f32;
        let a = self.c.CreateScalarKeyFrameAnimation().map_err(w)?;
        a.InsertKeyFrameWithEasingFunction(350.0 / all, 1.0, &soft).map_err(w)?;
        a.InsertKeyFrameWithEasingFunction((350.0 + hold as f32) / all, 1.0, &soft).map_err(w)?;
        a.InsertKeyFrameWithEasingFunction(1.0, 0.0, &soft).map_err(w)?;
        a.SetDuration(ms(hold + 700)).map_err(w)?;
        a.SetDelayTime(ms(after)).map_err(w)?;
        note.StartAnimation(&HSTRING::from("Opacity"), &a).map_err(w)?;
        self.a.to(&note, "Offset", v3(x, y, 0.0), ease(520, (0.2, 0.9, 0.2, 1.0)).after(after))?;
        self.note = Some(note);
        Ok(())
    }

    /// TV `i` goes, its set switched off or gone from the taskbar: as an old set going off, down to a line across its middle and
    /// out, and the rest move to close up. With `quietly`, before Twaterama's up, it's simply taken away.
    pub fn remove(&mut self, i: usize, quietly: bool) -> R<()> {
        if i >= self.tvs.len() {
            return Ok(());
        }
        let n = self.tvs.len();
        let p = layout::place(self.view, self.display, i, self.focus, n);
        let tv = self.tvs.remove(i);
        let had_focus = i == self.focus;
        if i < self.focus || self.focus >= self.tvs.len() {
            self.focus = self.focus.saturating_sub(1);
        }
        for wall in &mut self.walls {
            wall.showing = match wall.showing {
                Some(s) if s == i => None,
                Some(s) if s > i => Some(s - 1),
                s => s,
            };
        }
        let shelf = self.shelf.clone();
        if quietly {
            shelf.Children().map_err(w)?.Remove(&tv.tile).map_err(w)?;
            return Ok(());
        }
        let batch = self.c.CreateScopedBatch(CompositionBatchTypes::Animation).map_err(w)?;
        self.a.to(&tv.tile, "Scale", v3(p.scale * 1.03, p.scale * 0.008, 1.0), ease(190, (0.55, 0.0, 0.9, 0.45)))?;
        self.a.fade(&tv.dim, 0.0, ease(120, (0.4, 0.0, 1.0, 1.0)))?;
        self.a.fade(&tv.mirror, 0.0, ease(120, (0.4, 0.0, 1.0, 1.0)))?;
        self.a.fade(&tv.halo, 0.0, ease(120, (0.4, 0.0, 1.0, 1.0)))?;
        self.a.fade(&tv.tile, 0.0, ease(160, (0.4, 0.0, 1.0, 1.0)).after(150))?;
        batch.End().map_err(w)?;
        let tile = tv.tile.clone();
        let _ = batch.Completed(&TypedEventHandler::<IInspectable, CompositionBatchCompletedEventArgs>::new(move |_, _| {
            let _ = shelf.Children().and_then(|c| c.Remove(&tile));
            Ok(())
        }));
        if self.tvs.is_empty() {
            // None left: the void alone, with nothing about, for any that come.
            self.ring(MOVE, 0)?;
            self.walls(0)?;
            return self.unname();
        }
        self.settle(MOVE.after(200), None)?;
        self.drift()?;
        self.bob()?;
        self.walls(200)?;
        self.ring(MOVE.after(200), 380)?;
        self.order_soon()?;
        if had_focus || self.name_moves(self.tvs.len() + 1) {
            self.unname()?;
            if self.view != View::Full {
                self.name(480)?;
            }
        }
        Ok(())
    }

    /// TV `i`, just added, joins them while Twaterama's up: up from its set to its place, as at the start, or out of the void if it
    /// has no set, and the rest make room. The first into an empty void has the focus, and its name's said.
    pub fn join(&mut self, i: usize) -> R<()> {
        let first = self.tvs.len() == 1;
        if first {
            self.focus = 0;
        }
        self.settle(MOVE, Some(i))?;
        if let Some(tv) = self.tvs.get(i).filter(|tv| !tv.void()) {
            self.a.fade(&tv.tile, 1.0, FADE)?;
        }
        self.drift()?;
        self.bob()?;
        self.walls(0)?;
        self.ring(MOVE, 300)?;
        if (first || self.name_moves(self.tvs.len() - 1)) && self.view != View::Full {
            self.unname()?;
            self.name(520)?;
        }
        self.order_soon()
    }

    /// Whether the focused TV's name has another place now than with `before` of them: in a mosaic the TV itself has, and in a grid
    /// its bottom row's lower or higher.
    fn name_moves(&self, before: usize) -> bool {
        let top = |n: usize| layout::label_top(self.view, self.display, n.max(1));
        self.view == View::Mosaic || (top(before) - top(self.tvs.len())).abs() >= 1.0
    }

    /// Puts the TVs in the order they're drawn in for the focus: the furthest first, the focused one last, over the rest.
    fn order(&self) -> R<()> {
        put_in_order(&self.shelf, &self.tvs.iter().map(|t| t.tile.clone()).collect::<Vec<_>>(), &layout::order(self.view, self.display, self.tvs.len(), self.focus))
    }

    /// Puts them in order a moment into a move, once the TV coming to the focus is far enough along to go over the one leaving
    /// it without a jump: at once, it would cover the other's edge before either had moved.
    fn order_soon(&mut self) -> R<()> {
        if let Some(t) = self.reorder.take() {
            let _ = t.Stop();
        }
        let timer = DispatcherQueue::GetForCurrentThread().map_err(w)?.CreateTimer().map_err(w)?;
        timer.SetInterval(ms(MOVE.ms / 5)).map_err(w)?;
        timer.SetIsRepeating(false).map_err(w)?;
        let (shelf, tiles, order) = (self.shelf.clone(), self.tvs.iter().map(|t| t.tile.clone()).collect::<Vec<_>>(), layout::order(self.view, self.display, self.tvs.len(), self.focus));
        timer
            .Tick(&TypedEventHandler::<DispatcherQueueTimer, IInspectable>::new(move |_, _| {
                let _ = put_in_order(&shelf, &tiles, &order);
                Ok(())
            }))
            .map_err(w)?;
        timer.Start().map_err(w)?;
        self.reorder = Some(timer);
        Ok(())
    }

    /// The dust and the light behind drift the other way a little as the focus goes along the row, so that the TVs seem to move
    /// through the void rather than the void with them.
    fn drift(&self) -> R<()> {
        let n = self.tvs.len().max(1) as f32;
        let along = self.focus as f32 - (n - 1.0) / 2.0;
        self.a.to(&self.motes, "Offset", v3(-along * self.display.w * 0.035, 0.0, 0.0), ease(1400, (0.2, 0.8, 0.2, 1.0)))
    }

    /// The focused TV's name, and what it's playing under that, under its reflection, coming up after `after` ms.
    fn name(&mut self, after: i64) -> R<()> {
        let Some(tv) = self.tvs.get(self.focus) else { return Ok(()) };
        let d = self.display;
        let unit = d.h / 1080.0;
        let lines = [Line { text: &tv.name, size: 34.0 * unit, weight: 600, color: [1.0, 1.0, 1.0, 0.94] }, Line { text: &tv.title, size: 21.0 * unit, weight: 400, color: [0.86, 0.9, 1.0, 0.56] }];
        // In a mosaic there's no room about the TVs: smaller, over the bottom of the focused one, on a dark backing, and only
        // for a moment.
        if self.view == View::Mosaic {
            let n = self.tvs.len();
            let r = layout::ringed(View::Mosaic, d, self.focus, n).unwrap_or(d);
            let small = [Line { text: lines[0].text, size: 24.0 * unit, ..lines[0] }, Line { text: lines[1].text, size: 16.0 * unit, ..lines[1] }];
            let (surface, wide, tall) = self.ink.words(&small, r.w * 0.8, 6.0 * unit)?;
            let pad = 12.0 * unit;
            let label = self.c.CreateContainerVisual().map_err(w)?;
            let backing = sprite(&self.c, &self.c.CreateColorBrushWithColor(color(150, 0, 0, 0)).map_err(w)?, (wide + pad * 2.0, tall + pad * 1.4))?;
            add(&label, &backing)?;
            let text = sprite(&self.c, &self.c.CreateSurfaceBrushWithSurface(&surface).map_err(w)?, (wide, tall))?;
            text.SetOffset(v3(pad, pad * 0.7, 0.0)).map_err(w)?;
            add(&label, &text)?;
            let at = v3(r.x + pad * 1.5, r.y + r.h - tall - pad * 3.0, 0.0);
            label.SetOffset(at).map_err(w)?;
            label.SetOpacity(0.0).map_err(w)?;
            add(&self.words, &label)?;
            // Up, a while, and away.
            let a = self.c.CreateScalarKeyFrameAnimation().map_err(w)?;
            let soft = self.a.curve(ease(1, (0.3, 0.0, 0.2, 1.0)))?;
            a.InsertKeyFrameWithEasingFunction(0.1, 1.0, &soft).map_err(w)?;
            a.InsertKeyFrameWithEasingFunction(0.82, 1.0, &soft).map_err(w)?;
            a.InsertKeyFrameWithEasingFunction(1.0, 0.0, &soft).map_err(w)?;
            a.SetDuration(ms(3400)).map_err(w)?;
            a.SetDelayTime(ms(after)).map_err(w)?;
            label.StartAnimation(&HSTRING::from("Opacity"), &a).map_err(w)?;
            self.label = Some(label);
            return Ok(());
        }
        let (surface, wide, tall) = self.ink.words(&lines, d.w * 0.6, 8.0 * unit)?;
        let brush = self.c.CreateSurfaceBrushWithSurface(&surface).map_err(w)?;
        let label = self.c.CreateContainerVisual().map_err(w)?;
        add(&label, &sprite(&self.c, &brush, (wide, tall))?)?;
        let (fx, _) = layout::focus_middle(d);
        let y = layout::label_top(self.view, d, self.tvs.len());
        label.SetOffset(v3(fx - wide / 2.0, y + 10.0 * unit, 0.0)).map_err(w)?;
        label.SetOpacity(0.0).map_err(w)?;
        add(&self.words, &label)?;
        self.a.fade(&label, 1.0, ease(420, (0.3, 0.0, 0.2, 1.0)).after(after))?;
        self.a.to(&label, "Offset", v3(fx - wide / 2.0, y, 0.0), ease(520, (0.2, 0.9, 0.2, 1.0)).after(after))?;
        self.label = Some(label);
        Ok(())
    }

    /// Flies `tv` up from the taskbar to `p`: up on one curve and across on another.
    fn fly(&self, tv: &Tv, p: Place, up: Ease, across: Ease) -> R<()> {
        let (bw, bh) = self.size;
        sharp(tv, self.size, p.scale)?;
        self.a.to_s(&tv.tile, "Offset.Y", p.y - bh / 2.0, up)?;
        self.a.to_s(&tv.tile, "Offset.X", p.x - bw / 2.0, across)?;
        self.a.to_s(&tv.tile, "Offset.Z", p.z, across)?;
        self.a.to(&tv.tile, "Scale", v3(p.scale, p.scale, 1.0), up)?;
        self.a.to_s(&tv.tile, "RotationAngleInDegrees", p.turn, across)
    }

    /// Flies `tv` back down onto its set: across first, then down.
    fn fly_home(&self, tv: &Tv, p: Place, after: i64) -> R<()> {
        let (bw, bh) = self.size;
        let (across, down) = (HOME_ACROSS.after(after), HOME_DOWN.after(after));
        self.a.to_s(&tv.tile, "Offset.X", p.x - bw / 2.0, across)?;
        self.a.to_s(&tv.tile, "Offset.Z", 0.0, across)?;
        self.a.to_s(&tv.tile, "RotationAngleInDegrees", 0.0, across)?;
        self.a.to_s(&tv.tile, "Offset.Y", p.y - bh / 2.0, down)?;
        self.a.to(&tv.tile, "Scale", v3(tv.from.w / bw, tv.from.h / bh, 1.0), down)
    }
}

/// Whatever's moving `tv`, or fading it, stopped where it is.
fn still(tv: &Tv) {
    for what in [h!("Offset"), h!("Offset.X"), h!("Offset.Y"), h!("Offset.Z"), h!("Scale"), h!("RotationAngleInDegrees"), h!("Opacity")] {
        let _ = tv.tile.StopAnimation(what);
    }
}

/// The compositor, for its animations; and how long each takes, of what it says it does (1: all of it), which is less as Twaterama's
/// put away and brought back.
pub struct Anim {
    c: Compositor,
    pace: std::cell::Cell<f32>,
}

impl Anim {
    pub fn new(c: &Compositor) -> Anim {
        Anim { c: c.clone(), pace: std::cell::Cell::new(1.0) }
    }

    /// `n` ms, at its pace now.
    fn ms(&self, n: i64) -> TimeSpan {
        ms(((n as f32 * self.pace.get()) as i64).max(1))
    }

    pub fn curve(&self, e: Ease) -> R<CompositionEasingFunction> {
        let (a, b, c, d) = e.curve;
        self.c.CreateCubicBezierEasingFunction(v2(a, b), v2(c, d)).map_err(w)?.cast().map_err(w)
    }

    pub fn to(&self, on: &impl Interface, what: &str, to: Vector3, e: Ease) -> R<()> {
        let a = self.c.CreateVector3KeyFrameAnimation().map_err(w)?;
        a.InsertKeyFrameWithEasingFunction(1.0, to, &self.curve(e)?).map_err(w)?;
        a.SetDuration(self.ms(e.ms)).map_err(w)?;
        if e.after > 0 {
            a.SetDelayTime(self.ms(e.after)).map_err(w)?;
            a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay).map_err(w)?;
        }
        on.cast::<CompositionObject>().map_err(w)?.StartAnimation(&HSTRING::from(what), &a).map_err(w)
    }

    /// `to`, for a size (two numbers).
    pub fn to2(&self, on: &impl Interface, what: &str, to: Vector2, e: Ease) -> R<()> {
        let a = self.c.CreateVector2KeyFrameAnimation().map_err(w)?;
        a.InsertKeyFrameWithEasingFunction(1.0, to, &self.curve(e)?).map_err(w)?;
        a.SetDuration(self.ms(e.ms)).map_err(w)?;
        if e.after > 0 {
            a.SetDelayTime(self.ms(e.after)).map_err(w)?;
            a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay).map_err(w)?;
        }
        on.cast::<CompositionObject>().map_err(w)?.StartAnimation(&HSTRING::from(what), &a).map_err(w)
    }

    pub fn to_s(&self, on: &impl Interface, what: &str, to: f32, e: Ease) -> R<()> {
        let a = self.c.CreateScalarKeyFrameAnimation().map_err(w)?;
        a.InsertKeyFrameWithEasingFunction(1.0, to, &self.curve(e)?).map_err(w)?;
        a.SetDuration(self.ms(e.ms)).map_err(w)?;
        if e.after > 0 {
            a.SetDelayTime(self.ms(e.after)).map_err(w)?;
            a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay).map_err(w)?;
        }
        on.cast::<CompositionObject>().map_err(w)?.StartAnimation(&HSTRING::from(what), &a).map_err(w)
    }

    pub fn fade(&self, on: &impl Interface, to: f32, e: Ease) -> R<()> {
        self.to_s(on, "Opacity", to, e)
    }
}

/// Shows `p` on `tv`: as its first picture (`high` false), or a bigger one faded in over that.
fn show(a: &Anim, size: (f32, f32), tv: &mut Tv, p: Picture, high: bool) -> R<()> {
    let (face, mirror) = if high { (&tv.high, &tv.mirror_high) } else { (&tv.low, &tv.mirror_low) };
    for pane in [face, mirror] {
        fit(pane, &p, size)?;
    }
    if !high {
        paint(&tv.inset.1, &p, (tv.inset.0.Size().map_err(w)?.X, tv.inset.0.Size().map_err(w)?.Y))?;
        tv.own = Some(p.clone());
        // Back in its corner, if that's where it was before it went. One with no set has no corner.
        if tv.has_high && !tv.void() && tv.best.as_ref().is_some_and(narrow) {
            a.fade(&tv.inset.0, 1.0, FADE)?;
        }
    }
    if high || !tv.has_high {
        tv.best = Some(p.clone());
    }
    if high && !tv.has_high {
        tv.has_high = true;
        for v in [&face.0, &mirror.0] {
            a.fade(v, 1.0, FADE)?;
        }
        // Narrower than the TV: what the taskbar shows of it would show either side, so it goes, and comes back small in the
        // corner, as the set itself.
        if narrow(&p) {
            for v in [&tv.low.0, &tv.mirror_low.0] {
                a.fade(v, 0.0, FADE)?;
            }
            if !tv.void() {
                a.fade(&tv.inset.0, 1.0, FADE)?;
            }
        }
    }
    Ok(())
}

/// Whether `p` is narrower than a TV here, as a TV channel's feed is.
fn narrow(p: &Picture) -> bool {
    p.shape.is_some_and(|s| s < WIDE - 0.01)
}

/// A surface as it was, for a batch's end to know it by: that's told on the thread that made it, as all of this is.
struct Was(ICompositionSurface);

unsafe impl Send for Was {}

/// Takes `tv`'s bigger picture away (`high`): it fades out, and the set's own picture back in, as it was before there was one,
/// filling the TV. Or takes the set's own away, which leaves the TV dark where it showed (and its corner empty).
fn unshow(a: &Anim, tv: &mut Tv, high: bool) -> R<()> {
    if !high {
        for pane in [&tv.low, &tv.mirror_low, &tv.inset] {
            pane.1.SetSurface(None::<&ICompositionSurface>).map_err(w)?;
        }
        a.fade(&tv.inset.0, 0.0, FADE)?;
        tv.own = None;
        if !tv.has_high {
            tv.best = None;
        }
        return Ok(());
    }
    if !tv.has_high {
        return Ok(());
    }
    tv.has_high = false;
    let batch = a.c.CreateScopedBatch(CompositionBatchTypes::Animation).map_err(w)?;
    for v in [&tv.high.0, &tv.mirror_high.0] {
        a.fade(v, 0.0, FADE)?;
    }
    batch.End().map_err(w)?;
    // Then it's let go of, with the graphics memory that's its: unless there's another there by now.
    let panes: Vec<_> = [&tv.high.1, &tv.mirror_high.1].into_iter().filter_map(|b| Some((b.clone(), Was(b.Surface().ok()?)))).collect();
    let _ = batch.Completed(&TypedEventHandler::<IInspectable, CompositionBatchCompletedEventArgs>::new(move |_, _| {
        for (brush, was) in &panes {
            if brush.Surface().is_ok_and(|now| now == was.0) {
                let _ = brush.SetSurface(None::<&ICompositionSurface>);
            }
        }
        Ok(())
    }));
    for v in [&tv.low.0, &tv.mirror_low.0] {
        a.fade(v, 1.0, FADE)?;
    }
    a.fade(&tv.inset.0, 0.0, FADE)?;
    tv.best = tv.own.clone();
    Ok(())
}

/// The set's own picture in `tv`'s corner taken pixel for pixel where it's shown so, at `scale` (a TV `size` big), wherever on the
/// screen that lands; and blended where it's shrunk to fit.
fn sharp(tv: &Tv, (bw, bh): (f32, f32), scale: f32) -> R<()> {
    let whole = INSET.0 * bw * scale >= tv.from.w.round() && INSET.1 * bh * scale >= tv.from.h.round();
    let how = if whole { CompositionBitmapInterpolationMode::NearestNeighbor } else { CompositionBitmapInterpolationMode::Linear };
    tv.inset.1.SetBitmapInterpolationMode(how).map_err(w)
}

/// `pane`, in an area `area` big, showing `p`: all of the area, or as much of its middle as is `p`'s shape.
fn fit(pane: &(SpriteVisual, CompositionSurfaceBrush), p: &Picture, area: (f32, f32)) -> R<()> {
    let wide = p.shape.filter(|s| *s < area.0 / area.1 - 0.01).map_or(area.0, |s| area.1 * s);
    pane.0.SetSize(v2(wide, area.1)).map_err(w)?;
    pane.0.SetOffset(v3((area.0 - wide) / 2.0, 0.0, 0.0)).map_err(w)?;
    paint(&pane.1, p, (wide, area.1))
}

/// `brush`, `size` big, showing `p`: all of its surface, or the part that's the stream's.
fn paint(brush: &CompositionSurfaceBrush, p: &Picture, size: (f32, f32)) -> R<()> {
    brush.SetSurface(&p.surface).map_err(w)?;
    brush.SetTransformMatrix(p.part.map_or_else(Matrix3x2::identity, |part| onto_part(part, size))).map_err(w)
}

/// The perspective the TVs are seen in, from `eye` pixels in front of the screen at (`x`, `y`): the compositor's row vectors,
/// moved so that (`x`, `y`) is the middle, seen so, and moved back.
fn perspective(x: f32, y: f32, eye: f32) -> Matrix4x4 {
    Matrix4x4 { M11: 1.0, M22: 1.0, M31: -x / eye, M32: -y / eye, M33: 1.0, M34: -1.0 / eye, M44: 1.0, ..Default::default() }
}

/// Puts `tiles` in `shelf` in `order` (`layout::order`), the first at the back.
fn put_in_order(shelf: &ContainerVisual, tiles: &[ContainerVisual], order: &[usize]) -> R<()> {
    let children = shelf.Children().map_err(w)?;
    for &i in order {
        children.Remove(&tiles[i]).map_err(w)?;
        children.InsertAtTop(&tiles[i]).map_err(w)?;
    }
    Ok(())
}

/// What makes a brush that fills `size` with a whole surface fill it with `part` of the surface instead (as the TAP's `onto_part`).
fn onto_part(part: Part, size: (f32, f32)) -> Matrix3x2 {
    let (wide, tall) = (part.across as f32 / part.width.max(1) as f32, part.down as f32 / part.height.max(1) as f32);
    let (left, top) = (part.left as f32 / part.across.max(1) as f32, part.top as f32 / part.down.max(1) as f32);
    Matrix3x2 { M11: wide, M12: 0.0, M21: 0.0, M22: tall, M31: -left * wide * size.0, M32: -top * tall * size.1 }
}

pub fn add(to: &ContainerVisual, v: &impl Interface) -> R<()> {
    to.Children().map_err(w)?.InsertAtTop(&v.cast::<Visual>().map_err(w)?).map_err(w)
}

pub fn sprite(c: &Compositor, brush: &impl Interface, (wide, tall): (f32, f32)) -> R<SpriteVisual> {
    let s = c.CreateSpriteVisual().map_err(w)?;
    s.SetBrush(&brush.cast::<CompositionBrush>().map_err(w)?).map_err(w)?;
    s.SetSize(v2(wide, tall)).map_err(w)?;
    Ok(s)
}

/// A sprite for a stream's picture, and the brush it's drawn with (its surface set once there is one); through `mask`, if given.
fn picture_sprite(c: &Compositor, size: (f32, f32), mask: Option<CompositionBrush>) -> R<(SpriteVisual, CompositionSurfaceBrush)> {
    let brush = c.CreateSurfaceBrush().map_err(w)?;
    brush.SetStretch(CompositionStretch::Fill).map_err(w)?;
    let s = match mask {
        Some(mask) => {
            let m: CompositionMaskBrush = c.CreateMaskBrush().map_err(w)?;
            m.SetSource(&brush).map_err(w)?;
            m.SetMask(&mask).map_err(w)?;
            sprite(c, &m, size)?
        }
        None => sprite(c, &brush, size)?,
    };
    Ok((s, brush))
}

/// The mask that has a reflection fade out: whole where it meets its TV (the bottom of the mirror's own space, which is upside
/// down), gone two fifths of the way down.
fn fading(c: &Compositor) -> R<CompositionBrush> {
    let g = c.CreateLinearGradientBrush().map_err(w)?;
    g.SetStartPoint(v2(0.5, 1.0)).map_err(w)?;
    g.SetEndPoint(v2(0.5, 0.6)).map_err(w)?;
    for (at, a) in [(0.0, 255u8), (0.3, 96), (1.0, 0)] {
        g.ColorStops().map_err(w)?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, color(a, 255, 255, 255)).map_err(w)?).map_err(w)?;
    }
    g.cast().map_err(w)
}

/// Dust at every depth, each mote drifting its own slow way and back for ever: the compositor's to play, nothing of ours.
fn dust(c: &Compositor, into: &ContainerVisual, d: Rect) -> R<()> {
    let soft = c.CreateRadialGradientBrush().map_err(w)?;
    for (at, a) in [(0.0, 235u8), (0.35, 120), (1.0, 0)] {
        soft.ColorStops().map_err(w)?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, color(a, 200, 215, 255)).map_err(w)?).map_err(w)?;
    }
    let mut seed = 0x9E37_79B9u32;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    let linear = c.CreateLinearEasingFunction().map_err(w)?;
    for _ in 0..90 {
        let z = -d.w * 2.6 * next().powf(0.7) + d.w * 0.08;
        let near = 1.0 - (-z / (d.w * 2.6)).clamp(0.0, 1.0);
        let r = d.h * (0.0022 + 0.0042 * next()) * (0.6 + near);
        let mote = sprite(c, &soft, (r * 2.0, r * 2.0))?;
        let (x, y) = (d.x - d.w * 0.6 + next() * d.w * 2.2, d.y - d.h * 0.2 + next() * d.h * 1.3);
        mote.SetOffset(v3(x, y, z)).map_err(w)?;
        mote.SetOpacity(0.06 + 0.22 * next() * (0.35 + near)).map_err(w)?;
        add(into, &mote)?;
        let a = c.CreateVector3KeyFrameAnimation().map_err(w)?;
        let (dx, dy) = ((next() - 0.5) * d.w * 0.12, -(0.2 + next()) * d.h * 0.08);
        a.InsertKeyFrameWithEasingFunction(1.0, v3(x + dx, y + dy, z), &linear).map_err(w)?;
        a.SetDuration(ms(40_000 + (next() * 50_000.0) as i64)).map_err(w)?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever).map_err(w)?;
        a.SetDirection(AnimationDirection::Alternate).map_err(w)?;
        mote.StartAnimation(&HSTRING::from("Offset"), &a).map_err(w)?;
    }
    Ok(())
}
