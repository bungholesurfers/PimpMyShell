//! pH1's places in three dimensions: a room or a field built of solid's faces, the mice in it, its lamps and what's in the air, filmed by a
//! camera that can be anywhere (`Shot`), on the graphics card where there is one and on the processor otherwise. What's on the stage already
//! is behind it all (a sky, a wall of light), and what's drawn after goes over it.
//!
//! Metres, as the mice have them: y up, a mouse 1.1 m tall, the stage's back away from us (+z).

use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use pms_draw::gpu3d::{Back, Ball, Drawn, Gpu3d, Job, Out, Program, Step};
use pms_draw::light::Light;
use pms_draw::solid::{BEAMS, Beams, Cam, Ctx, Effect, Face, Frame, Lamps, Mat, Mesh, Rgb, SPOTS, Sheet, Spot, V3, add, color, cross, dot, norm, sub};

use crate::feed::motion::{Stage, TALL};
use crate::feed::shape::P;
use crate::mice::{Built, Mouse, Prop, seen};

/// What a picture of a place is taken of.
pub(super) struct Shot<'a> {
    pub cam: Cam,
    /// What never changes, where it is for as long as the place is up: the graphics card has it once.
    pub fixed: &'a [Face],
    pub moving: Mesh,
    pub mice: Vec<Mouse>,
    /// The light there is anyway, from +x, -x, +y, -y, +z and -z; and the Sun's, the way to it and how strong.
    pub around: [[f32; 3]; 6],
    pub sun: Option<(V3, f32)>,
    /// The light on the mice from the camera's side: a music video lights its faces.
    pub front: [f32; 3],
    /// What's under a mouse's feet lights it from below.
    pub floor: Option<&'a dyn Fn(V3) -> [f32; 3]>,
    /// The ground's color in a shadow, and how high the ground is under a mouse there, for theirs.
    pub shadow: Option<(Rgb, &'a dyn Fn(V3) -> f32)>,
    /// The lamps, and how many of them (the first) show in the haze, and how thick that is.
    pub lamps: Vec<Spot>,
    pub beams: usize,
    pub haze: f32,
    /// How thick the air is with distance, and its color.
    pub fog: Option<(f32, Rgb)>,
    /// What the screens in it show (`screen`): the first sheet, and the second.
    pub screens: [Option<&'a Sheet>; 2],
    /// Points of light, over everything that isn't nearer: sparks, snow, light sticks. They cost next to nothing.
    pub dots: Vec<Dot>,
}

/// A point of light in a place: where it is, how far across from its middle, and its color. It's never less than a pixel.
#[derive(Clone, Copy, Debug)]
pub(super) struct Dot {
    pub at: V3,
    pub r: f32,
    pub c: Rgb,
}

/// Which of a video's shots is on: each has its time, and gives way on the first line the song draws after that.
#[derive(Default)]
pub(super) struct Cuts {
    /// When each ends, in seconds; the last one doesn't.
    pub ends: &'static [f32],
    pub shot: usize,
    pub began: f32,
    /// The last beat, when it fell, how long one is, and how many there've been.
    pub beat: Option<(u32, f32)>,
    pub long: f32,
    pub beats: u32,
}

impl Cuts {
    pub fn new(ends: &'static [f32]) -> Cuts {
        Cuts { ends, long: 0.5, ..Cuts::default() }
    }

    /// `at` seconds into the video: whether another shot begins. It's on a beat that ends so many (`every`), or a while late.
    pub fn goes(&mut self, beat: u32, at: f32, every: u32) -> bool {
        let fell = self.beat.is_none_or(|(b, _)| b != beat);
        if fell {
            if let Some((b, was)) = self.beat && beat == b.wrapping_add(1) && (0.25..1.6).contains(&(at - was)) {
                self.long = self.long + (at - was - self.long) * 0.3;
            }
            self.beat = Some((beat, at));
            self.beats += 1;
        }
        let up = at - self.ends.get(self.shot).copied().unwrap_or(f32::MAX);
        let cut = (up > -0.25 && fell && beat.is_multiple_of(every)) || up > 1.6;
        if cut {
            self.shot += 1;
            self.began = at;
        }
        cut
    }

    /// How far through this shot it is: 0 as it begins, 1 where it should end.
    pub fn along(&self, at: f32) -> f32 {
        let ends = self.ends.get(self.shot).copied().unwrap_or(24.0).min(24.0);
        ((at - self.began) / (ends - self.began).max(0.5)).clamp(0.0, 1.2)
    }

    /// Seconds since the last beat.
    pub fn since(&self, at: f32) -> f32 {
        self.beat.map_or(9.0, |(_, was)| at - was)
    }
}

/// What films them, and keeps what it can from one picture to the next.
#[derive(Default)]
pub(super) struct Camera {
    gpu: Option<Box<Gpu3d>>,
    mice: Vec<Built>,
    last: Vec<u8>,
    /// How many places it's filmed: what never changes in one isn't what never changes in the next, though it may be where that was.
    takes: u32,
    /// What the crowd's wearing, if there's anything (merch.rs).
    pub dressed: Option<Dressed>,
    /// Whoever's in front of it, whatever it films (tall.rs).
    pub tall: Option<super::tall::Tall>,
    /// Where the biggest faces are on the picture it took last, and how big across each is, in the stage's units.
    pub heads: Vec<(P, f32)>,
}

/// The shirts a crowd's in: the sheet with what's printed on them (`print`), whether there's another besides the first, and who's in that, by
/// their fur and their size: whoever it is stays the same for as long as a place is up.
pub(super) struct Dressed {
    pub sheet: Rc<Sheet>,
    pub two: bool,
    odd: Option<(Rgb, u32)>,
}

impl Dressed {
    pub fn new(sheet: Rc<Sheet>, two: bool) -> Dressed {
        Dressed { sheet, two, odd: None }
    }

    /// `mice`, in shirts: whoever has nothing else on over their fur.
    fn on(&mut self, mice: &[Mouse]) -> Vec<Mouse> {
        let bare = |m: &Mouse| !m.props.iter().any(|p| matches!(p, Prop::Shirt(_) | Prop::Printed(_) | Prop::Jacket | Prop::Waistcoat | Prop::Tailcoat | Prop::Tails(_) | Prop::BowTie | Prop::Bass | Prop::Worn(_)));
        let who = |m: &Mouse| (m.fur, m.pose.scale.to_bits());
        if self.odd.is_none() && self.two {
            // Anybody: but not where there's hardly anybody.
            let all: Vec<&Mouse> = mice.iter().filter(|m| bare(m)).collect();
            self.odd = (all.len() > 4).then(|| who(all[all.len() * 2 / 5]));
        }
        mice.iter().map(|m| {
            let mut m = m.clone();
            if bare(&m) {
                m.props.push(Prop::Printed(u8::from(self.odd == Some(who(&m)))));
            }
            m
        }).collect()
    }
}

/// The shaders' own part: no textures, and nothing painted behind.
pub(super) fn program() -> Program {
    let hlsl = "float3 texel(uint tex, int2 p, float u, float v, float3 o) { return 0; }\nfloat3 backdrop(int2 p) { return 0; }\n".to_string();
    Program { name: "ph1", who: "pH1's places", hlsl, textures: Vec::new() }
}

/// How far anything in a place can be and still be drawn.
const FAR: f32 = 500.0;
/// On the processor: how many lamps light the place itself, and how many beams show.
const CPU_LAMPS: usize = 4;
const CPU_BEAMS: usize = 3;
/// And on a set.
const SET_BEAMS: usize = 6;

impl Camera {
    /// The pop-out's: on the graphics card, once it's ready.
    pub fn on_gpu() -> Camera {
        Camera::with(Gpu3d::new(program()))
    }

    /// Whether the graphics card draws for it: the processor's pictures have fewer lamps (`CPU_LAMPS`, the first of them).
    pub fn on_card(&self) -> bool {
        self.gpu.is_some()
    }

    /// And whether it's ready to.
    pub fn ready(&mut self) -> bool {
        self.gpu.as_mut().is_some_and(|g| g.ready())
    }

    /// Another place is to be filmed, or the same one built anew.
    pub fn anew(&mut self) {
        self.takes += 1;
        self.dressed.iter_mut().for_each(|d| d.odd = None);
    }

    pub fn with(gpu: Gpu3d) -> Camera {
        Camera { gpu: Some(Box::new(gpu)), ..Camera::default() }
    }

    /// `shot`, over what's on `s`.
    pub fn film(&mut self, s: &mut Stage, shot: &Shot) {
        let (w, h) = (s.w, s.h);
        let gpu = self.gpu.as_mut().is_some_and(|g| g.ready());
        // Twice the size and halved, but for the pop-out on the processor.
        let k = if gpu || s.small() { 2 } else { 1 };
        let cam = shot.cam.sized(w * k, h * k);
        let (eye, _, _, ahead, _) = cam.basis();
        let mut lamps = Lamps::default();
        for l in shot.lamps.iter().filter(|l| l.rgb.iter().any(|c| *c > 0.004)).take(if gpu { SPOTS } else { CPU_LAMPS }) {
            lamps.add(*l);
        }
        let mut all = Lamps::default();
        shot.lamps.iter().take(SPOTS).for_each(|l| all.add(*l));
        let light = shot.sun.map(|sun| Light { ambient: 0.0, sun, earth: ([0.0, 1.0, 0.0], 0.0) });
        let place = Ctx { eye, probe: Some(shot.around), light, lamps: (lamps.n > 0).then_some(lamps), ..Ctx::default() };
        // Each mouse is lit as a whole, by the light where it stands.
        let mut bodies: Vec<(Rc<Mesh>, Ctx)> = Vec::new();
        let mut shadows = Mesh::new();
        self.heads = heads(&cam.sized(w, h), s, &shot.mice);
        let mut dressed = self.dressed.as_mut().map(|d| d.on(&shot.mice));
        // He's nobody's idea of the crowd: no shirt, no bubble by his head, and no shadow, where he isn't standing on anything.
        let tall = self.tall.as_mut().map(|t| t.stands(&cam.sized(w, h)));
        let his = tall.as_ref().map(crate::mice::middle);
        if let Some(tall) = tall {
            dressed.get_or_insert_with(|| shot.mice.clone()).push(tall);
        }
        for (at, faces) in seen(dressed.as_deref().unwrap_or(&shot.mice), &cam.sized(w * 2, h * 2), s.small(), gpu, &mut self.mice) {
            let mut cube = shot.around;
            all.onto(at, &mut cube);
            for (way, c) in WAYS.iter().zip(&mut cube) {
                let toward = (-dot(*way, ahead)).max(0.0);
                (0..3).for_each(|i| c[i] += shot.front[i] * toward);
            }
            if let Some(floor) = shot.floor {
                let up = floor(at);
                (0..3).for_each(|i| cube[3][i] += up[i]);
            }
            match (shot.sun, shot.shadow.filter(|_| his != Some(at))) {
                // A far one's is a smudge the way the Sun has it.
                (Some((sun, _)), Some((c, ground))) if dot(sub(at, eye), ahead) > FAR_SHADOW => {
                    let foot = [at[0], ground(at) + 0.015, at[2]];
                    let tip = add(foot, [-sun[0] / sun[1].max(0.2) * 1.1, 0.0, -sun[2] / sun[1].max(0.2) * 1.1]);
                    let across = norm(cross(sub(tip, foot), [0.0, 1.0, 0.0])).map(|v| v * 0.3);
                    shadows.push(quad([add(foot, across), sub(foot, across), sub(tip, across), add(tip, across)], [0.0, 1.0, 0.0], color(c)));
                }
                (Some((sun, _)), Some((c, ground))) => shadows.extend(cast(&faces, sun, ground(at), c)),
                // Indoors, what's under it's dark.
                (None, Some((c, ground))) => shadows.extend(under([at[0], ground(at) + 0.015, at[2]], c)),
                _ => {}
            }
            bodies.push((faces, Ctx { eye, probe: Some(cube), light, ..Ctx::default() }));
        }
        let mut after = Vec::new();
        if let Some((thick, col)) = shot.fog {
            after.push(Effect::Fog { thick, col });
        }
        let most = if gpu { BEAMS } else if s.small() { SET_BEAMS } else { CPU_BEAMS };
        let beams = &shot.lamps[..shot.beams.min(shot.lamps.len()).min(most)];
        if !beams.is_empty() && shot.haze > 0.0 {
            let b = Beams::through(&cam, beams, shot.haze);
            after.push(Effect::Beams(if gpu { b } else { b.coarse() }));
        }
        let sheets = [shot.screens[0], shot.screens[1], self.dressed.as_ref().map(|d| &*d.sheet)];
        if gpu && let Some(g) = self.gpu.as_mut() {
            // The card keeps what never changes by where it is and how it's lit: so each place is lit by next to nothing more than the last.
            let ambient = self.takes as f32 * 1e-9;
            let faces = |faces, ctx: &Ctx, kept| Step::Faces { faces, cam: &cam, ambient: if kept { ambient } else { 0.0 }, ctx: Box::new(*ctx), kept };
            let mut steps = vec![faces(shot.fixed, &place, true), faces(&shot.moving, &place, false), faces(&shadows, &place, false)];
            steps.retain(|s| !matches!(s, Step::Faces { faces, .. } if faces.is_empty()));
            steps.extend(bodies.iter().map(|(f, ctx)| faces(f, ctx, false)));
            if !s.small() {
                steps.push(Step::Outline { t: 2, col: [0, 0, 0] });
            }
            steps.extend(after.iter().map(|e| Step::Effect(*e)));
            steps.push(Step::Balls(dots(&cam, &shot.dots)));
            let had = self.last.len() == w * h * 4;
            self.last.resize(w * h * 4, 0);
            let job = Job { rw: w * 2, rh: h * 2, w, h, back: Back::Picture(s.pixels()), steps, bend: 0.0, words: [[0; 4]; 9], far: FAR, maps: false };
            let drawn = g.job_with(&job, &sheets, Out::Bgra(&mut self.last));
            if drawn == Drawn::Fresh || (drawn == Drawn::Late && had) {
                s.pixels_mut().copy_from_slice(&self.last);
                return;
            }
        }
        let (rw, rh) = (w * k, h * k);
        let back: Vec<Rgb> = {
            let px = s.pixels().as_chunks::<4>().0;
            (0..rw * rh).map(|i| px[(i / rw) / k * w + (i % rw) / k]).map(|p| [p[2], p[1], p[0]]).collect()
        };
        let mut fr = Frame::of(rw, rh, back, vec![f32::MAX; rw * rh], vec![0; rw * rh]);
        for faces in [shot.fixed, &shot.moving, &shadows] {
            fr.draw_with(faces, &cam, 0.0, &place, &sheets);
        }
        for (faces, ctx) in &bodies {
            fr.draw_with(faces, &cam, 0.0, ctx, &sheets);
        }
        // A line round each on a set would be most of it.
        if !s.small() {
            fr.outline(k as f32 / 2.0);
        }
        after.iter().for_each(|e| fr.effect(*e));
        for d in &shot.dots {
            fr.blob(&cam, d.at, d.r, d.c);
        }
        let px = if k == 2 { fr.halved(w, h) } else { fr.c };
        for (to, c) in s.pixels_mut().as_chunks_mut::<4>().0.iter_mut().zip(px) {
            *to = [c[2], c[1], c[0], 255];
        }
    }
}

/// How far off somebody is, in metres, when their shadow's only a smudge.
const FAR_SHADOW: f32 = 14.0;

/// The dots `cam` sees, as they are on its picture.
fn dots(cam: &Cam, all: &[Dot]) -> Vec<Ball> {
    let (rw, rh) = cam.size();
    all.iter().filter_map(|d| {
        let far = cam.to(d.at)[2];
        if far < 0.1 {
            return None;
        }
        let [x, y, _] = cam.screen(d.at);
        (x >= 0.0 && y >= 0.0 && x < rw && y < rh).then_some(Ball { x, y, r: (d.r / far * cam.big_f).max(0.8), far, col: d.c })
    }).collect()
}

/// The six biggest faces `cam` sees among `mice`, the biggest first: where each is on the stage, and how big across.
fn heads(cam: &Cam, s: &Stage, mice: &[Mouse]) -> Vec<(P, f32)> {
    let mut all: Vec<(P, f32)> = mice.iter().filter_map(|m| onto(cam, s, add(m.pose.at, [0.0, 0.84 * m.pose.scale + m.pose.hop, 0.0])).map(|(p, u)| (p, 0.56 * m.pose.scale * u))).filter(|(p, wide)| *wide > 34.0 && p.0 > 0.0 && p.0 < s.wide() && p.1 > 0.0 && p.1 < TALL).collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    all.truncate(6);
    all
}

/// The six ways light comes from, in `Shot::around`'s order.
const WAYS: [V3; 6] = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];

/// The shadow `faces` have on the ground, `ground` high, in the Sun's light, `sun` the way to it: each face toward it, flat, a hair off it.
pub(super) fn cast(faces: &[Face], sun: V3, ground: f32, c: Rgb) -> impl Iterator<Item = Face> {
    const OFF: f32 = 0.012;
    faces.iter().filter(move |f| dot(f.n, sun) > 0.0).map(move |f| {
        let pts = f.pts.map(|p| {
            let down = (p[1] - ground).max(0.0) / sun[1].max(0.05);
            [p[0] - sun[0] * down, ground + OFF, p[2] - sun[2] * down]
        });
        Face { pts, n: [0.0, 1.0, 0.0], mat: color(c), obj: pts, id: 0 }
    })
}

/// The dark under somebody, at `at`.
fn under(at: V3, c: Rgb) -> [Face; 3] {
    let p = |i: usize| { let (s, k) = (i as f32 / 6.0 * std::f32::consts::TAU).sin_cos(); add(at, [0.36 * s, 0.0, 0.30 * k]) };
    [0, 2, 4].map(|i| quad([at, p(i), p(i + 1), p(i + 2)], [0.0, 1.0, 0.0], color(c)))
}

/// Where a point of a place is on the stage, in its units, and how many of them a metre is there; none, if it's behind us.
pub(super) fn onto(cam: &Cam, s: &Stage, p: V3) -> Option<(P, f32)> {
    let cam = cam.sized(s.w, s.h);
    let q = cam.to(p);
    (q[2] > 0.05).then(|| {
        let [x, y, _] = cam.screen(p);
        ((x / s.k, y / s.k), cam.big_f / q[2] / s.k)
    })
}

/// A camera at `eye` that looks at `to`, `fov` degrees up and down.
pub(super) fn looks(eye: V3, to: V3, fov: f32) -> Cam {
    Cam::new(eye, to, fov, 4 * TALL as usize / 3, TALL as usize)
}

/// What's on `s`, as a screen in a place shows it. Each is its own to the graphics card, so what doesn't change is best made once.
pub(super) fn screen(s: &Stage) -> Sheet {
    sheet(s.w, s.h, s.pixels().as_chunks::<4>().0.iter().map(|p| [p[2], p[1], p[0]]))
}

/// And a sheet of its own, `w` by `h`, of these colors.
pub(super) fn sheet(w: usize, h: usize, px: impl IntoIterator<Item = Rgb>) -> Sheet {
    static MADE: AtomicU64 = AtomicU64::new(1);
    Sheet::of_colors(1 << 48 | MADE.fetch_add(1, Relaxed), w, h, px)
}

// --- What places are built of ---------------------------------------------------------------------------------------------------------

/// Four corners in order round them, facing as near `toward` as they can.
pub(super) fn quad(pts: [V3; 4], toward: V3, mat: Mat) -> Face {
    let n = norm(cross(sub(pts[2], pts[0]), sub(pts[3], pts[1])));
    let n = if dot(n, toward) < 0.0 { n.map(|v| -v) } else { n };
    Face { pts, n, mat, obj: pts, id: 0 }
}

/// A box from `lo` to `hi`, all of it `mat`.
pub(super) fn slab(lo: V3, hi: V3, mat: Mat) -> Mesh {
    pms_draw::solid::cube(lo, hi, pms_draw::solid::all(mat), false)
}

/// A drum from the middle of its foot `at`, `r` across and `tall`, `n` round.
pub(super) fn drum(at: V3, r: f32, tall: f32, n: usize, side: Mat, top: Mat) -> Mesh {
    let ring = |y: f32| (0..n).map(move |i| (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos()).map(move |(s, c)| add(at, [r * s, y, r * c])).collect::<Vec<V3>>();
    let (a, b) = (ring(0.0), ring(tall));
    let mut out = Mesh::with_capacity(n * 2);
    for i in 0..n {
        let j = (i + 1) % n;
        let mid = sub(add(a[i], a[j]), add(at, at));
        out.push(quad([a[i], a[j], b[j], b[i]], mid, side));
        out.push(quad([b[i], b[j], add(at, [0.0, tall, 0.0]), add(at, [0.0, tall, 0.0])], [0.0, 1.0, 0.0], top));
    }
    out
}

/// A ball at `at`, as wide each way as `r`, `n` round, all one color: a puff, a bulb, a bird.
pub(super) fn blob(at: V3, r: V3, n: usize, c: Rgb) -> Mesh {
    use std::f32::consts::{PI, TAU};
    let rows = (n / 2).max(2);
    let p = |i: usize, j: usize| -> V3 {
        let ((sl, cl), (sa, ca)) = ((PI * j as f32 / rows as f32 - PI / 2.0).sin_cos(), (TAU * i as f32 / n as f32).sin_cos());
        add(at, [r[0] * cl * sa, r[1] * sl, r[2] * cl * ca])
    };
    let mut out = Mesh::with_capacity(n * rows);
    for j in 0..rows {
        for i in 0..n {
            let pts = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)];
            let mid = pts.iter().fold([0.0; 3], |a, q| add(a, sub(*q, at)));
            let turn = TAU / n as f32;
            out.push(quad(pts, mid, color(c).bent([turn, PI / rows as f32])));
        }
    }
    out
}

/// A bar from `a` to `b`, `half` as thick as that each way from its middle.
pub(super) fn rod(a: V3, b: V3, half: f32, mat: Mat) -> Mesh {
    let along = norm(sub(b, a));
    let side = norm(cross(along, if along[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] })).map(|v| v * half);
    let up = norm(cross(side, along)).map(|v| v * half);
    let ring = |p: V3| [add(add(p, side), up), add(sub(p, side), up), sub(sub(p, side), up), sub(add(p, side), up)];
    let (lo, hi) = (ring(a), ring(b));
    let mut out: Mesh = (0..4).map(|i| {
        let j = (i + 1) % 4;
        quad([lo[i], lo[j], hi[j], hi[i]], sub(add(lo[i], lo[j]), add(a, a)), mat)
    }).collect();
    out.push(quad(lo, sub(a, b), mat));
    out.push(quad(hi, sub(b, a), mat));
    out
}

/// A line of light along `run`, points on the plane that `u` and `v` lay out from `at`: a tube of neon, seen from `toward`.
pub(super) fn neon(run: &[P], at: V3, u: V3, v: V3, half: f32, toward: V3, c: Rgb) -> Mesh {
    let put = |p: P| add(at, add(u.map(|k| k * p.0), v.map(|k| k * p.1)));
    let mut out = Mesh::with_capacity(run.len());
    for w in run.windows(2) {
        let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let long = (dx * dx + dy * dy).sqrt().max(1e-4);
        // A little past each end, so that corners close.
        let (tx, ty) = (dx / long * half, dy / long * half);
        let (a, b) = ((w[0].0 - tx * 0.6, w[0].1 - ty * 0.6), (w[1].0 + tx * 0.6, w[1].1 + ty * 0.6));
        out.push(quad([put((a.0 - ty, a.1 + tx)), put((b.0 - ty, b.1 + tx)), put((b.0 + ty, b.1 - tx)), put((a.0 + ty, a.1 - tx))], toward, color(c).unlit()));
    }
    out
}

/// `text` on up to `most` lines of about `wide` letters.
pub(super) fn split(text: &str, wide: usize, most: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for w in text.split_whitespace() {
        let full = lines.len() == most;
        match lines.last_mut().filter(|l| full || l.chars().count() + 1 + w.chars().count() <= wide) {
            Some(l) => {
                l.push(' ');
                l.push_str(w);
            }
            None => lines.push(w.to_string()),
        }
    }
    lines
}

/// How long `v` is.
pub(super) fn length(v: V3) -> f32 {
    dot(v, v).sqrt()
}

/// `v`, one long.
pub(super) fn unit(v: V3) -> V3 {
    norm(v)
}

/// A lamp at `at` that shines at `to`: its color as strong as `bright`, its cone `wide` degrees from its middle to its edge.
pub(super) fn lamp(at: V3, to: V3, c: Rgb, bright: f32, wide: f32, reach: f32) -> Spot {
    let edge = wide.to_radians().cos();
    Spot { at, way: norm(sub(to, at)), rgb: c.map(|v| f32::from(v) / 255.0 * bright), reach, edge, full: (wide * 0.55).to_radians().cos(), fall: 0.02 }
}

/// A color as light, `k` of it.
pub(super) fn glow(c: Rgb, k: f32) -> [f32; 3] {
    c.map(|v| f32::from(v) / 255.0 * k)
}
