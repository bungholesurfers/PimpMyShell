//! IT'S OVER: what comes up when a song ends and nothing follows it. A studio portrait of 1994: somebody from the pit in a clean shirt and a bow
//! tie, holding their pick, with the warmest smile there is, and in the corner once more as they gaze off. A while goes by. They say it. Then
//! it's an order of prints, one large, two medium, eight for a wallet, on the studio's burgundy folder; and they blink.
//!
//! Nothing here has a line round it, and nothing moves but the camera and their eyes. A big soft light in front, a lamp each side behind, a filter
//! on the lens. Who's sitting and what's behind them go by the turn.

use std::f32::consts::TAU;
use std::rc::Rc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use pms_draw::solid::{Mesh, Rgb, Spot, V3, norm};

use super::super::live::{self, Camera, Shot, lamp, looks};
use super::super::look::{WIDE, cast_for, fitted, logo, wrapped};
use super::super::place::{BAND, dennis, dot, walt};
use super::super::show::{Board, Today};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, lerp, smooth, span};
use crate::feed::motion::ink::{Card, Eye, Path, Place, put};
use crate::feed::motion::letters::Word;
use crate::feed::motion::sheet::{Flat, Sheet, cloud};
use crate::feed::motion::{How, Paint, Stage, Stops, along, faint, lit};
use crate::feed::pic::mix;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;
use crate::mice::cast::{Level, RED_TIE, built};
use crate::mice::paws::{self, FIST, REST, paw};
use crate::mice::{Detail, Mouse, Prop, rest};

/// What's said, the way a caption is; and what's printed in the margin.
static CAPTION: Cast = Cast { role: "pH1's caption", cuts: &[Cut::new("Arial", 700, NORMAL), Cut::new("Segoe UI", 700, NORMAL)], track: 0.0 };
static MARGIN: Cast = Cast { role: "pH1's margin", cuts: &[Cut::new("Georgia", 400, NORMAL).italic(), Cut::new("Palatino Linotype", 400, NORMAL).italic(), Cut::new("Times New Roman", 400, NORMAL).italic()], track: 0.0 };

/// When it's said, when they blink, when it turns out to be a print, how long that takes, when all of those blink, and when the last one does.
const SAID: f32 = 2.5;
const BLINK: f32 = 4.2;
const BACK: f32 = 6.0;
const BACK_FOR: f32 = 0.8;
const ALL_BLINK: f32 = 7.8;
const LATE: f32 = 8.38;
/// How much nearer the camera is by the time it goes back.
const PUSH: f32 = 0.045;

// --- The order: where the prints are on their sheet, in the units of the large one -------------------------------------------------------------

const GAP: f32 = 20.0;
const PRINT: (f32, f32) = (640.0, 480.0);
/// How much of the large one a medium and a wallet are.
const MEDIUM: f32 = (480.0 - GAP) / 2.0 / 480.0;
const WALLET: f32 = (640.0 - 3.0 * 14.0) / 4.0 / 640.0;
/// The sheet's own size, from the large one's corner, and the paper there is past that.
const ORDER: (f32, f32) = (640.0 + GAP + 640.0 * MEDIUM, 480.0 + GAP + 2.0 * 480.0 * WALLET + 14.0);
const PAPER: f32 = 34.0;

/// Where each of the eleven is, and how big.
fn prints() -> impl Iterator<Item = (P, f32)> {
    let medium = (0..2).map(|i| ((640.0 + GAP, i as f32 * (480.0 * MEDIUM + GAP)), MEDIUM));
    let wallets = (0..8).map(|i| (((i % 4) as f32 * (640.0 * WALLET + 14.0), 480.0 + GAP + (i / 4) as f32 * (480.0 * WALLET + 14.0)), WALLET));
    std::iter::once(((0.0, 0.0), 1.0)).chain(medium).chain(wallets)
}

// --- Who's sitting, and what for -------------------------------------------------------------------------------------------------------------

/// What's hung behind them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Behind {
    Muslin,
    Lasers,
    Fall,
}

#[derive(Clone, Copy, Debug)]
struct Sitting {
    fur: Rgb,
    hat: bool,
    /// Their good shirt's check, where both its stripes are, where one is and where neither is; and the tie.
    check: [Rgb; 3],
    tie: Rgb,
    behind: Behind,
    /// How long after the flash their eyes are still shut.
    dozes: f32,
    /// How much of the soft filter there's to be: on white fur it'd have the black out of their eyes.
    soft: f32,
}

fn sitting(turn: u32) -> Sitting {
    let behind = [Behind::Lasers, Behind::Muslin, Behind::Fall][((turn % 3 + turn / 3 % 3) % 3) as usize];
    let on = [0.0; 3];
    match turn % 3 {
        0 => Sitting { fur: lit(walt(on, 0.0).fur, 0.20), hat: true, check: [[184, 34, 40], [98, 20, 28], [30, 14, 20]], tie: [238, 226, 200], behind, dozes: 0.0, soft: 1.0 },
        1 => Sitting { fur: lit(dot(on, 0.0).fur, -0.08), hat: true, check: [[196, 108, 140], [122, 58, 96], [54, 30, 62]], tie: [250, 208, 96], behind, dozes: 0.0, soft: 0.4 },
        // He'd blinked.
        _ => Sitting { fur: dennis(on, 0.0).fur, hat: false, check: [[48, 142, 128], [22, 82, 84], [14, 34, 46]], tie: RED_TIE, behind, dozes: 1.15, soft: 0.8 },
    }
}

/// How far shut their eyes are: a picture's made of them for each.
const EYES: [f32; 3] = [0.0, 0.62, 1.0];

/// Which of those it is, so long after a blink began.
fn blinking(since: f32) -> usize {
    match since {
        s if (0.0..0.045).contains(&s) => 1,
        s if (0.045..0.125).contains(&s) => 2,
        s if (0.125..0.185).contains(&s) => 1,
        _ => 0,
    }
}

/// Them, in front of us, all dressed up.
fn sitter(who: &Sitting, eyes: usize) -> Mesh {
    let mut q = rest([0.0; 3], 0.30);
    (q.yaw, q.nod, q.tilt, q.ears, q.jaw, q.blink) = (-0.26, 0.03, 0.17, 0.9, 0.28, EYES[eyes.min(2)]);
    paws::arms_of(&mut q, [REST, paw([0.25, 0.60, -0.16], [0.5, -0.9, -0.2], FIST)]);
    let mut m = dressed(who, Mouse { pose: q, fur: who.fur, detail: Detail::Face, props: vec![Prop::Pickaxe, Prop::Smile, Prop::Lids(30), Prop::Cheeks(100)] });
    // The other way round, for the pick to be on the side there's room.
    for f in &mut m {
        f.pts.iter_mut().for_each(|p| p[0] = -p[0]);
        (f.obj, f.n[0]) = (f.pts, -f.n[0]);
    }
    m
}

/// And from the side, gazing off.
fn gazing(who: &Sitting, shut: bool) -> Mesh {
    let mut q = rest([0.0; 3], 1.30);
    (q.nod, q.ears, q.blink) = (-0.35, 0.6, if shut { 1.0 } else { 0.0 });
    dressed(who, Mouse { pose: q, fur: lit(who.fur, 0.30), detail: Detail::Face, props: vec![Prop::Smile, Prop::Lids(30), Prop::Cheeks(60)] })
}

/// `m` built, in a hat or a band, a bow tie, and a shirt with a check to it.
fn dressed(who: &Sitting, mut m: Mouse) -> Mesh {
    m.props.extend([if who.hat { Prop::HardHat } else { Prop::Sweatband(BAND) }, Prop::BowTie, Prop::Shirt(1)]);
    let (sn, cs) = m.pose.facing.sin_cos();
    let mut out = built(&m, Level::Face, true);
    for f in out.iter_mut().filter(|f| f.mat.lit) {
        let c = f.mat.color;
        // The shirt's a white one with teal sleeves, and the hat's yellow, as they come.
        if c == [252, 250, 244] || c == [64, 158, 176] {
            let mid: V3 = std::array::from_fn(|i| f.pts.iter().map(|p| p[i]).sum::<f32>() / 4.0);
            if f.pts.iter().all(|p| (0..3).all(|i| (p[i] - mid[i]).abs() < 0.012)) {
                // One of its buttons.
                f.mat.color = [226, 214, 188];
                continue;
            }
            let (x, z) = (mid[0] * cs - mid[2] * sn, mid[0] * sn + mid[2] * cs);
            let (round, up) = ((x.atan2(-z) / TAU * 16.0).floor() as i32, (mid[1] / 0.052).floor() as i32);
            f.mat.color = who.check[((round & 1) + (up & 1)) as usize];
        } else if c == [231, 230, 224] || c == [58, 145, 161] {
            f.mat.color = [212, 206, 196];
        } else if c[0] > 230 && c[2] < 50 && (180..=212).contains(&c[1]) && who.hat {
            f.mat.color = mix([0; 3], [234, 158, 16], f32::from(c[0]) / 255.0);
        } else if c[0] > 150 && c[1] < 40 && c[2] < 50 {
            f.mat.color = mix([0; 3], who.tie, f32::from(c[0]) / f32::from(RED_TIE[0]));
        }
    }
    out
}

/// The middle of what's this color of `m`.
fn middle_of(m: &Mesh, c: Rgb) -> Option<V3> {
    let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
    for f in m.iter().filter(|f| f.mat.color == c) {
        for p in &f.pts {
            (0..3).for_each(|i| sum[i] += p[i]);
            n += 1.0;
        }
    }
    (n > 0.0).then(|| sum.map(|v| v / n))
}

/// Their hat's lamp, as it's colored.
const LAMP: Rgb = [255, 250, 200];

// --- The studio's lights ---------------------------------------------------------------------------------------------------------------------

/// A lamp that takes light away: what a chin does to a collar. (It's two, as one has to give some of a color to count.)
fn shade(at: V3, to: V3, k: f32, reach: f32) -> [Spot; 2] {
    let a = Spot { rgb: [-k, -0.5 * k, 0.005], ..lamp(at, to, [255; 3], 1.0, 82.0, reach) };
    [a, Spot { rgb: [0.005, -0.5 * k, -k], ..a }]
}

/// `who`, sitting for it: `push` nearer than the camera began; or, for a small print, close to, where they're all there is. `mark` is this
/// mesh's own number: the graphics card keeps a mesh by where it is in memory and how it's lit, so each is lit a hair differently, or one could
/// be taken for another that was there before it.
fn front<'a>(who: &Sitting, mesh: &'a Mesh, mark: u32, push: Option<f32>) -> Shot<'a> {
    let (warm, cool, rim): (Rgb, Rgb, f32) = match who.behind {
        Behind::Muslin => ([255, 232, 200], [150, 190, 255], 16.0),
        Behind::Lasers => ([255, 70, 200], [60, 215, 255], 34.0),
        Behind::Fall => ([255, 206, 130], [255, 236, 190], 18.0),
    };
    // Round the edges of them from behind, a lamp each side: they reach as far as their cheeks and no further, as their head's in the way.
    let mut lamps: Vec<Spot> = [(0.9, warm), (-0.9, cool)].map(|(x, c)| lamp([x, 1.5, 2.4], [0.0, 0.9, 0.0], c, rim, 40.0, 2.97)).into();
    lamps.extend(shade([0.0, 0.70, -0.16], [0.0, 0.40, -0.20], 1.1, 0.26));
    let (at, wide, push) = if let Some(push) = push { ([-0.035, 0.80], 15.3, push) } else { ([0.02, 0.805], 12.4, 0.0) };
    let cam = looks([at[0], at[1] - 0.165, -2.6 * (1.0 - push)], [at[0], at[1] - 0.165 * push, 0.0], wide);
    // The key's a big one, up on the left; there's a card under their chin that gives some of it back.
    let around = [[0.46, 0.43, 0.45], [0.46, 0.44, 0.42], [0.40, 0.40, 0.46], [0.27, 0.23, 0.22], [0.3, 0.3, 0.4], [0.70, 0.66, 0.61]];
    taken(cam, mesh, around, ([-0.60, 0.55, -0.80], 0.6), mark, lamps)
}

fn taken<'a>(cam: pms_draw::solid::Cam, mesh: &'a Mesh, around: [[f32; 3]; 6], (from, k): (V3, f32), mark: u32, lamps: Vec<Spot>) -> Shot<'a> {
    let sun = Some((norm(from), k + (mark % 4096) as f32 * 1e-6));
    Shot { cam, fixed: mesh, moving: Mesh::new(), mice: Vec::new(), around, sun, front: [0.0; 3], floor: None, shadow: None, lamps, beams: 0, haze: 0.0, fog: None, screens: [None, None], dots: Vec::new() }
}

/// A number no mesh has had.
fn mark() -> u32 {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    NEXT.fetch_add(1, Relaxed)
}

/// The other exposure: them in profile against black, soft all round, to be laid over the first as light; and how much of the first is held
/// back for it, or what's behind would be all over their face.
fn exposed(who: &Sitting, camera: &mut Camera, shut: bool) -> [Sheet; 2] {
    const SIDE: usize = 320;
    const N: usize = 4;
    let mesh = gazing(who, shut);
    let mut own = Stage::new(SIDE, SIDE);
    own.ground([0; 3]);
    let lamps = vec![lamp([0.9, 1.6, 1.6], [0.0, 0.9, 0.0], [190, 210, 255], 2.4, 40.0, 6.0)];
    let around = [[0.20, 0.20, 0.24], [0.40, 0.38, 0.36], [0.20; 3], [0.16; 3], [0.10; 3], [0.34, 0.33, 0.33]];
    camera.film(&mut own, &taken(looks([-0.06, 0.78, -2.6], [-0.06, 0.86, 0.0], 12.6), &mesh, around, ([-0.80, 0.42, -0.50], 0.75), mark(), lamps));
    // It's gone by their collar: `x` and `y` in a 480th of it.
    let there = |x: usize, y: usize| { let (x, y) = (x as f32 * 480.0 / SIDE as f32, y as f32 * 480.0 / SIDE as f32); 1.0 - smooth((y + 0.30 * (x - 200.0) - 314.0) / 66.0) };
    // Where there's any of them, a little more all round, and soft: a quarter of the size is plenty.
    let (low, px) = (SIDE / N, own.pixels().as_chunks::<4>().0);
    let any: Vec<[f32; 4]> = (0..low * low).map(|i| [if px[(i / low * N + N / 2) * SIDE + i % low * N + N / 2][..3].iter().any(|v| *v > 3) { 1.0 } else { 0.0 }; 4]).collect();
    let held = blurred(&blurred(&any, low, low, 2), low, low, 1);
    let held = Sheet::new(low, low, |x, y| ([0; 3], (held[y * low + x][0] * 1.25).min(1.0) * there(x * N, y * N)));
    softened(&mut own, 0.4, 0.4);
    let px = own.pixels().as_chunks::<4>().0;
    let light = Sheet::new(SIDE, SIDE, |x, y| { let (p, k) = (px[y * SIDE + x], there(x, y)); ([p[2], p[1], p[0]].map(|v| (f32::from(v) * k) as u8), 1.0) });
    [held, light]
}

// --- What's behind them ----------------------------------------------------------------------------------------------------------------------

fn backdrop(behind: Behind) -> Sheet {
    // How finely it's painted, and how far out of focus it is then.
    let (w, h, r) = match behind { Behind::Muslin => (160, 120, 1), Behind::Lasers => (320, 240, 0), Behind::Fall => (160, 120, 2) };
    let sharp = painted(behind, w, h);
    let soft = if r > 0 { blurred(&blurred(&sharp, w, h, r), w, h, r) } else { sharp };
    Sheet::new(w, h, |x, y| { let p = soft[y * w + x]; ([p[0], p[1], p[2]].map(|v| v as u8), 1.0) })
}

fn painted(behind: Behind, w: usize, h: usize) -> Vec<[f32; 4]> {
    // How near a line from `a` that way it is, in units, on the side it goes.
    let ray = |(u, v): P, a: P, deg: f32| {
        let (s, c) = deg.to_radians().sin_cos();
        let (dx, dy) = (u - a.0, v - a.1);
        if dx * c + dy * s < 0.0 { 999.0 } else { (dx * s - dy * c).abs() }
    };
    // Rubbed on with a rag, this way and that: worked out every eight units, and between those by how near each is.
    const EVERY: f32 = 8.0;
    let across = 82;
    let rags: Vec<[f32; 3]> = (0..across * 62).map(|i| {
        let (u, v) = ((i % across) as f32 * EVERY, (i / across) as f32 * EVERY);
        let (a, b) = (u + 90.0 * cloud(v, u, 500.0), v + 90.0 * cloud(u + 200.0, v, 460.0));
        [a, b, cloud(a, b * 1.3, 620.0) * 0.55 + cloud(b + 90.0, a - b * 0.5, 300.0) * 0.45]
    }).collect();
    // Leaves a good way behind them, each a soft round of its color, as a lens has it: where, how big, what color. Most are up in the trees.
    let leaves: Vec<(P, f32, Rgb)> = (0..if behind == Behind::Fall { 54 } else { 0 }).map(|i| {
        let c = [[240, 92, 22], [255, 180, 44], [206, 44, 22], [255, 216, 104]][(chance(i, 604) * 4.0) as usize & 3];
        ((chance(i, 601) * 680.0 - 20.0, chance(i, 602).powf(1.5) * 380.0 - 10.0), 13.0 + 21.0 * chance(i, 603), c)
    }).collect();
    let step = 640.0 / w as f32;
    (0..w * h).map(|i| {
        let (u, v) = ((i % w) as f32 * step, (i / w) as f32 * step);
        let (ku, kv) = ((u / EVERY).fract(), (v / EVERY).fract());
        let at = (v / EVERY) as usize * across + (u / EVERY) as usize;
        let [a, b, rag]: [f32; 3] = std::array::from_fn(|c| lerp(lerp(rags[at][c], rags[at + 1][c], ku), lerp(rags[at + across][c], rags[at + across + 1][c], ku), kv));
        let far = ((u - 330.0) / 400.0).hypot((v - 230.0) / 330.0);
        let c = match behind {
            Behind::Muslin => along(&[(0.0, [14, 22, 44]), (0.35, [27, 42, 74]), (0.7, [60, 90, 140]), (1.0, [150, 182, 220])], 1.22 - far * 0.75 + (rag - 0.5) * 0.95),
            Behind::Lasers => {
                let mist = (0.34 + (rag - 0.5) * 0.5 + 0.35 * (1.0 - far)).clamp(0.0, 1.0);
                let mut c: [f32; 3] = along(&[(0.0, [8, 6, 22]), (0.5, [38, 18, 78]), (1.0, [104, 44, 140])], mist).map(f32::from);
                let beams = (0..9).map(|i| (ray((u, v), (-40.0, 520.0), -8.0 - 9.5 * i as f32), [255.0, 60.0, 190.0])).chain((0..9).map(|i| (ray((u, v), (690.0, 500.0), -172.0 + 9.5 * i as f32), [40.0, 210.0, 255.0])));
                for (near, hue) in beams.filter(|(near, _)| *near < 50.0) {
                    let k = 1.1 * (-near * near / 5.0).exp() + 0.30 * (-near / 9.0).exp() * (0.4 + mist);
                    (0..3).for_each(|i| c[i] += hue[i] * k + 90.0 * (-near * near / 2.0).exp());
                }
                c.map(|v| v.min(255.0) as u8)
            }
            Behind::Fall => {
                let sky = along(&[(0.0, [252, 206, 112]), (0.35, [228, 148, 58]), (0.65, [158, 98, 44]), (1.0, [60, 50, 32])], v / 480.0 + (rag - 0.5) * 0.45 + 0.30 * (far - 0.55));
                let leaf = |size: f32, from: f32| smooth((cloud(a + size, b * 1.15, size) - from) / 0.16);
                let c = mix(sky, [96, 78, 30], leaf(260.0, 0.52) * 0.85 * (1.0 - v / 900.0));
                let c = mix(c, [188, 58, 20], leaf(190.0, 0.56) * 0.90 * (1.0 - v / 620.0));
                let c = mix(c, [246, 168, 40], leaf(140.0, 0.62) * 0.90 * (1.0 - v / 560.0));
                // Trunks, a long way out of focus, and a rail fence.
                let trunk = [(58.0f32, 34.0f32), (206.0, 18.0), (572.0, 42.0), (474.0, 14.0)].iter().map(|(at, r)| 1.0 - smooth(((u + 22.0 * (rag - 0.5) - at).abs() - r * 0.5) / r)).fold(0.0, f32::max);
                let rail = [322.0f32, 388.0].iter().map(|at| 1.0 - smooth(((v - at - u * 0.03).abs() - 6.0) / 9.0)).fold(0.0, f32::max);
                let c = mix(mix(c, [48, 28, 20], trunk * 0.80), [172, 132, 88], rail * 0.85);
                leaves.iter().fold(c, |c, (at, r, hue)| mix(c, *hue, 0.62 * smooth((r + 3.0 - (u - at.0).hypot(v - at.1)) / 6.0)))
            }
        };
        let c = c.map(f32::from);
        [c[0], c[1], c[2], 0.0]
    }).collect()
}

/// The folder they come in: burgundy, and made to feel like leather.
fn folder() -> Sheet {
    Sheet::new(400, 300, |x, y| {
        let (u, v) = (x as f32, y as f32);
        let grain = cloud(u, v, 34.0) * 0.6 + cloud(v, u, 21.0) * 0.4;
        let far = ((u - 190.0) / 220.0).hypot((v - 140.0) / 170.0);
        (lit(mix([124, 30, 52], [44, 10, 24], far.min(1.0)), (grain - 0.5) * 0.36), 1.0)
    })
}

// --- The lens --------------------------------------------------------------------------------------------------------------------------------

/// A soft filter on the lens: what's bright runs over into what's round it, close by (`near`) and a long way off (`far`).
fn softened(s: &mut Stage, near: f32, far: f32) {
    const N: usize = 4;
    let w = s.w;
    let (lw, lh) = (w / N, s.h / N);
    if lw < 24 || lh < 24 {
        return;
    }
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    let mut low = vec![[0.0f32; 4]; lw * lh];
    for (rows, low) in px.chunks_exact(w * N).zip(low.chunks_exact_mut(lw)) {
        for row in rows.chunks_exact(w) {
            for (to, four) in low.iter_mut().zip(row.as_chunks::<N>().0) {
                let sum = four.iter().fold([0u16; 4], |a, p| std::array::from_fn(|c| a[c] + u16::from(p[c])));
                (0..3).for_each(|c| to[c] += f32::from(sum[c]));
            }
        }
    }
    for p in &mut low {
        let v = p.map(|v| v / (255.0 * (N * N) as f32));
        let k = v[0].max(v[1]).max(v[2]).powi(3);
        *p = v.map(|v| v * k);
    }
    let blur = |r: usize| blurred(&blurred(&low, lw, lh, r), lw, lh, r);
    let sum: Vec<[u16; 4]> = blur(2).iter().zip(&blur(8)).map(|(a, b)| std::array::from_fn(|c| ((a[c] * near + b[c] * far).min(1.0) * 255.0) as u16)).collect();
    let mut line = vec![[0u16; 4]; lw + 2];
    let mut wide = vec![[0u8; 4]; (lw + 1) * N];
    for (y, row) in px.chunks_exact_mut(w).enumerate() {
        let at = (2 * y + 1 + N).saturating_sub(2 * N).min((lh - 1) * 2 * N);
        let (j, k) = (at / (2 * N), (at % (2 * N)) as u16);
        let (a, b) = (&sum[j * lw..][..lw], &sum[(j + 1).min(lh - 1) * lw..][..lw]);
        for ((l, a), b) in line[1..].iter_mut().zip(a).zip(b) {
            *l = std::array::from_fn(|c| a[c] * (8 - k) + b[c] * k);
        }
        (line[0], line[lw + 1]) = (line[1], line[lw]);
        for (two, out) in line.windows(2).zip(wide.as_chunks_mut::<N>().0) {
            for (i, p) in out.iter_mut().enumerate() {
                let k = 2 * i as u16 + 1;
                *p = std::array::from_fn(|c| ((two[0][c] * (8 - k) + two[1][c] * k) >> 6) as u8);
            }
        }
        // What neither of them leaves dark.
        for (p, l) in row.as_flattened_mut().iter_mut().zip(wide[N / 2..].as_flattened()) {
            let both = (255 - u16::from(*p)) * (255 - u16::from(*l)) + 128;
            *p = 255 - ((both + (both >> 8)) >> 8) as u8;
        }
    }
}

/// `from`, `w` by `h`, each place the mean of those `r` each way of it; the edges go on as they are.
fn blurred(from: &[[f32; 4]], w: usize, h: usize, r: usize) -> Vec<[f32; 4]> {
    let share = 1.0 / (2 * r + 1) as f32;
    let mut mid = vec![[0.0f32; 4]; w * h];
    for (row, to) in from.chunks_exact(w).zip(mid.chunks_exact_mut(w)) {
        let mut sum = [0.0f32; 4];
        for i in 0..=2 * r {
            let p = row[i.saturating_sub(r).min(w - 1)];
            (0..4).for_each(|c| sum[c] += p[c]);
        }
        for (x, to) in to.iter_mut().enumerate() {
            *to = sum.map(|v| v * share);
            let (come, gone) = (row[(x + r + 1).min(w - 1)], row[x.saturating_sub(r)]);
            (0..4).for_each(|c| sum[c] += come[c] - gone[c]);
        }
    }
    let mut out = vec![[0.0f32; 4]; w * h];
    let mut sum = vec![[0.0f32; 4]; w];
    for i in 0..=2 * r {
        for (s, p) in sum.iter_mut().zip(&mid[i.saturating_sub(r).min(h - 1) * w..][..w]) {
            (0..4).for_each(|c| s[c] += p[c]);
        }
    }
    for (y, to) in out.chunks_exact_mut(w).enumerate() {
        let (come, gone) = (&mid[(y + r + 1).min(h - 1) * w..][..w], &mid[y.saturating_sub(r) * w..][..w]);
        for (x, to) in to.iter_mut().enumerate() {
            *to = sum[x].map(|v| v * share);
            (0..4).for_each(|c| sum[x][c] += come[x][c] - gone[x][c]);
        }
    }
    out
}

/// Gold foil, as it is with the light on it `at` (0 to 1) of the way along.
const FOIL: Stops = &[(0.0, [150, 98, 32]), (0.24, [214, 164, 74]), (0.40, [250, 226, 150]), (0.47, [255, 253, 226]), (0.54, [248, 214, 128]), (0.72, [196, 140, 52]), (1.0, [128, 80, 26])];

/// The channel's name, stamped in it: its corner at (`x`, `y`) on `m`, `cap` tall.
fn stamped(s: &mut Stage, m: &impl Place, (x, y): P, cap: f32, shine: f32, under: Rgb) {
    let on = logo().all.moved(&put(x, y, cap, 0.0)).moved(m);
    let [l, top, r, low] = on.bounds();
    let k = (low - top) / 1.36;
    s.fill(&on, &Map::shift(-0.03 * k, -0.04 * k), faint(lit(under, -0.5), 0.55));
    // On paper, what of it has the light on it is nearly as pale: there it has an edge that isn't.
    s.fill(&on, &Map::shift(0.03 * k, 0.05 * k), if under[0] > 128 { faint([128, 84, 30], 0.80) } else { faint(lit(under, 0.55), 0.45) });
    let go = (r - l) * (shine * 1.6 - 0.8);
    s.fill(&on, &Map::ID, Paint::Along((l - 0.2 * k + go, top), (r + 0.2 * k + go, low), FOIL));
}

// --- The board -------------------------------------------------------------------------------------------------------------------------------

pub(in super::super) struct Over {
    small: bool,
    /// The turn everything here was made for.
    turn: Option<u32>,
    /// Whether they're filmed for every picture; or the once for each way their eyes are, and that gone nearer to, as the processor's too slow for
    /// more. It's settled as they come up, for one time's prints to be all of a kind.
    live: Option<bool>,
    behind: Option<Sheet>,
    /// All that's behind them, as it's seen: with them in profile over it, looking, and with their eyes shut.
    plates: [Option<Vec<u8>>; 2],
    /// Them, by how far shut their eyes are; and each one's own number.
    front: [Option<(Mesh, u32)>; 3],
    /// Prints, by the same: the large one, and what all the others are.
    large: [Option<Sheet>; 3],
    little: [Option<Sheet>; 3],
    folder: OnceLock<Sheet>,
    /// Whether what there is to read's been set in type.
    read: bool,
    /// All of it, on a set: nothing's moved there but the light.
    still: Option<Vec<u8>>,
}

pub(in super::super) fn new(small: bool) -> Over {
    Over { small, turn: None, live: None, behind: None, plates: [const { None }; 2], front: [const { None }; 3], large: [const { None }; 3], little: [const { None }; 3], folder: OnceLock::new(), read: false, still: None }
}

impl Over {
    /// All of the portrait but what's said and the name in gold: `eyes` as they are, `push` nearer than it began.
    fn portrait(&mut self, s: &mut Stage, camera: &mut Camera, who: &Sitting, (eyes, gaze): (usize, usize), push: f32) {
        self.plate(s.w, s.h, camera, who, gaze.min(1));
        if let Some(px) = &self.plates[gaze.min(1)] {
            s.pixels_mut().copy_from_slice(px);
        }
        self.sat(s, camera, who, eyes, Some(push));
    }

    /// The same, close to: nobody's gazing off in it, and there's nothing round them.
    fn close(&mut self, s: &mut Stage, camera: &mut Camera, who: &Sitting, eyes: usize) {
        let wide = s.wide();
        s.sheet(self.behind.get_or_insert_with(|| backdrop(who.behind)), [0.0, 0.0, wide, 480.0], &Map::ID, How::Over, 1.0);
        self.sat(s, camera, who, eyes, None);
    }

    /// Them, over what's behind them, through the lens: with the star it makes of their hat's lamp.
    fn sat(&mut self, s: &mut Stage, camera: &mut Camera, who: &Sitting, eyes: usize, push: Option<f32>) {
        let (mesh, mark) = self.front[eyes.min(2)].get_or_insert_with(|| (sitter(who, eyes), mark()));
        let shot = front(who, mesh, *mark, push);
        camera.film(s, &shot);
        if s.small() {
            return;
        }
        softened(s, 0.30 * who.soft, 0.45 * who.soft);
        s.corners(0.28);
        if let Some((at, _)) = middle_of(mesh, LAMP).and_then(|p| live::onto(&shot.cam, s, p)) {
            s.glow.spot(at, 120.0, [0.22, 0.20, 0.13]);
            s.glint(at, 74.0, 4, 0.30 + 6.6 * push.unwrap_or(0.0), [0.85, 0.80, 0.62]);
            s.develop();
        }
    }

    /// What's behind them, made if it isn't: with them over it in profile, their eyes open or (`gaze` 1) shut.
    fn plate(&mut self, w: usize, h: usize, camera: &mut Camera, who: &Sitting, gaze: usize) {
        if self.plates[gaze].as_ref().is_some_and(|px| px.len() == w * h * 4) {
            return;
        }
        let mut own = Stage::new(w, h);
        let wide = own.wide();
        own.sheet(self.behind.get_or_insert_with(|| backdrop(who.behind)), [0.0, 0.0, wide, 480.0], &Map::ID, How::Over, 1.0);
        let [held, light] = exposed(who, camera, gaze > 0);
        let at = [28.0, 4.0, 280.0, 280.0];
        own.sheet(&held, at, &Map::ID, How::Over, 0.8);
        own.sheet(&light, at, &Map::ID, How::Add, 0.85);
        self.plates[gaze] = Some(own.pixels().to_vec());
    }

    fn is_live(&self) -> bool {
        self.live == Some(true)
    }

    /// How many times its own size the portrait's seen at, at the most: a print of it is what's gone nearer to, where they aren't filmed.
    fn nearest(&self) -> f32 {
        if self.is_live() { 1.0 } else { 1.0 + PUSH }
    }

    /// The large print with their eyes so, made if there isn't one: as near as the camera ends up, and with what's said on it; or if it's all there
    /// is of them, from where it began, and without.
    fn large(&mut self, camera: &mut Camera, who: &Sitting, eyes: usize) {
        if self.large[eyes.min(2)].is_some() {
            return;
        }
        let mut own = Stage::new(PRINT.0 as usize, PRINT.1 as usize);
        let push = if self.is_live() { PUSH } else { 0.0 };
        self.portrait(&mut own, camera, who, (eyes, usize::from(eyes == 2)), push);
        signed(&mut own, SHINE, self.nearest());
        if self.is_live() {
            said(&mut own, &Map::ID, say(1.0), 12);
        }
        self.large[eyes.min(2)] = Some(printed(&own));
    }

    /// And the one the other ten are.
    fn little(&mut self, camera: &mut Camera, who: &Sitting, eyes: usize) {
        if self.little[eyes.min(2)].is_some() {
            return;
        }
        let mut own = Stage::new(400, 300);
        self.close(&mut own, camera, who, eyes);
        said(&mut own, &Map::ID, (68.0, 580.0, 462.0), 12);
        self.little[eyes.min(2)] = Some(printed(&own));
    }

    /// What's wanted later, made while next to nothing moves: one thing a picture, so that none of them's late.
    fn ahead(&mut self, s: &Stage, camera: &mut Camera, who: &Sitting, now: f32) {
        if self.folder.get().is_none() {
            self.folder.get_or_init(folder);
        } else if !self.read {
            // A typeface is slow the first time.
            caption(say(1.0));
            margin();
            self.read = true;
        } else if now > 2.0 && self.plates[1].is_none() {
            self.plate(s.w, s.h, camera, who, 1);
        } else if let Some((eyes, _)) = [(1, 3.0), (2, 3.4), (0, 5.2)].into_iter().find(|&(eyes, from)| (now > from || !self.is_live()) && self.large[eyes].is_none()) {
            self.large(camera, who, eyes);
        } else if let Some((eyes, _)) = [(1, 3.2), (2, 3.6), (0, 5.4)].into_iter().find(|&(eyes, from)| now > from && self.little[eyes].is_none()) {
            self.little(camera, who, eyes);
        }
    }

    /// The order, on its folder: `now` is after `BACK`. The camera starts on the large one, which is all there was.
    fn order(&mut self, s: &mut Stage, camera: &mut Camera, who: &Sitting, now: f32, turn: u32) {
        let all = blinking(now - ALL_BLINK);
        // One of them's a beat behind the rest; or if they'd blinked, that's the one it went on, till they notice.
        let last = match now - LATE {
            since if who.dozes == 0.0 => blinking(since),
            ..0.0 => 2,
            ..0.06 => 1,
            _ => 0,
        };
        self.large(camera, who, all);
        for eyes in [0, all, last] {
            self.little(camera, who, eyes);
        }
        let k = smooth(span(now, BACK, BACK_FOR));
        let after = (now - BACK - BACK_FOR).max(0.0);
        let mid = (ORDER.0 / 2.0, ORDER.1 / 2.0);
        // How much of its own size it's seen at, and how far round from straight on we are.
        let from = if self.is_live() { 1.0f32 } else { 1.0 + PUSH };
        let size = lerp(from.ln(), 0.525f32.ln(), k).exp() * (1.0 - 0.006 * after);
        let to = (lerp(320.0, mid.0, k), lerp(240.0, mid.1 + 14.0, k));
        const D: f32 = 1100.0;
        let far = D / size;
        let (round, up) = (0.10 * k - 0.010 * after, 0.12 * k);
        let at = [to.0 - far * round.sin(), to.1 + far * up.sin(), -far * round.cos() * up.cos()];
        let eye = Eye::new(at, [to.0, to.1, 0.0], 0.022 * k, D, (320.0, 240.0));
        let page = eye.card([0.0; 3], [0.0; 3], 1.0);
        self.laid(s, &page, now, turn, [all, last]);
    }

    fn laid(&self, s: &mut Stage, page: &Card, now: f32, turn: u32, [all, last]: [usize; 2]) {
        // Only what isn't under the paper: what's over it, under it and to each side, which go a little way over those two for no seam to show.
        let ring = |o: f32, wide: f32| {
            let [l, top, r, low] = [-PAPER - o, -PAPER - o, ORDER.0 + PAPER + o, ORDER.1 + PAPER + o];
            [Path::rect(l - wide, top - wide, r - l + 2.0 * wide, wide), Path::rect(l - wide, low, r - l + 2.0 * wide, wide), Path::rect(l - wide, top - 6.0, wide, low - top + 12.0), Path::rect(r, top - 6.0, wide, low - top + 12.0)]
        };
        for side in ring(-6.0, 460.0) {
            s.cut(&side, self.folder.get_or_init(folder), [-520.0, -400.0, 2000.0, 1500.0], page, How::Over, 1.0);
        }
        for side in ring(38.0, 3.5).into_iter().chain(ring(46.0, 1.8)) {
            s.fill(&side, page, Paint::Along((0.0, 40.0), (640.0, 440.0), FOIL));
        }
        // Its shadow's down and to the right of it.
        for i in 0..4 {
            let o = 14.0 - 4.0 * i as f32;
            let (l, top, r, low) = (-PAPER - o + 9.0, -PAPER - o + 13.0, ORDER.0 + PAPER + o + 9.0, ORDER.1 + PAPER + o + 13.0);
            let dark = faint([16, 0, 8], 0.20);
            s.fill(&Path::rect(l, ORDER.1 + PAPER - 6.0, r - l, low - ORDER.1 - PAPER + 6.0), page, dark);
            s.fill(&Path::rect(ORDER.0 + PAPER - 6.0, top, r - ORDER.0 - PAPER + 6.0, ORDER.1 + 2.0 * PAPER - 13.0 + o - 6.0), page, dark);
        }
        s.fill(&Path::round(-PAPER, -PAPER, ORDER.0 + 2.0 * PAPER, ORDER.1 + 2.0 * PAPER, 6.0), page, [247, 243, 235]);
        // Which one's a beat behind the rest: a medium, for it to be seen.
        let slow = if chance(turn, 71) < 0.5 { 1 } else { 2 };
        for (i, ((x, y), k)) in prints().enumerate() {
            let eyes = if i == slow { last } else { all };
            let (w, h) = (PRINT.0 * k, PRINT.1 * k);
            s.fill(&Path::rect(x - 1.5, y - 1.5, w + 3.0, h + 3.0), page, [206, 198, 188]);
            if let Some(print) = if i == 0 { &self.large[eyes] } else { &self.little[eyes] } {
                s.sheet(print, [x, y, w, h], page, How::Over, 1.0);
            }
            if i == 0 && !self.is_live() {
                said(s, page, say(self.nearest()), 10);
            }
        }
        // Where they're to be cut.
        let mut cuts = Path::default();
        for (x, y) in [(640.0 + GAP / 2.0, -PAPER * 0.5), (-PAPER * 0.5, 480.0 + GAP / 2.0), (640.0 + GAP / 2.0, ORDER.1 + PAPER * 0.5), (ORDER.0 + PAPER * 0.5, 480.0 + GAP / 2.0)] {
            let long = PAPER * 0.36;
            cuts = cuts.and(if y < 0.0 || y > ORDER.1 { Path::rect(x - 0.9, y - long, 1.8, 2.0 * long) } else { Path::rect(x - long, y - 0.9, 2.0 * long, 1.8) });
        }
        s.fill(&cuts, page, [150, 140, 134]);
        // The corner that's left over is the studio's own.
        let (x, y) = (640.0 + GAP, 480.0 + GAP);
        let (wide, tall) = (ORDER.0 - x, ORDER.1 - y);
        let cap = 62.0;
        let shine = 0.5 + 0.5 * ((now - BACK) * 1.1).sin();
        stamped(s, page, (x + (wide - WIDE * cap) / 2.0, y + 16.0), cap, shine, [247, 243, 235]);
        let lines = margin();
        let (under, more) = (16.0 + 1.36 * cap, lines.len().max(1) as f32 - 1.0);
        let least = lines.iter().map(|w| wide * 0.94 / w.wide.max(0.1)).fold(FINE, f32::min).min((tall - under) * 0.9 / (1.72 * more + 1.0));
        let step = least * 1.72;
        let top = y + under + (tall - under - step * more - least) * 0.5;
        for (i, w) in lines.iter().enumerate() {
            let m = On { page, x: x + (wide - w.wide * least) / 2.0, y: top + step * i as f32, k: least };
            for l in &w.letters {
                s.fill(&l.path.moved(&Map::shift(l.x, 0.0)), &m, [74, 44, 52]);
            }
        }
        // The light over the counter, on all that gloss as we go by it.
        let k = span(now, BACK + 0.45, 1.05);
        if k > 0.0 && k < 1.0 {
            let at = lerp(-320.0, 1300.0, smooth(k));
            let b = Flat::back(page);
            let back = |u: f32, v: f32| { let w = b[6] * u + b[7] * v + b[8]; ((b[0] * u + b[1] * v + b[2]) / w, (b[3] * u + b[4] * v + b[5]) / w) };
            for ((x, y), k) in prints() {
                let slant = |u: f32, v: f32| u + v * 0.45 - at;
                let (r, low) = (x + PRINT.0 * k, y + PRINT.1 * k);
                // As much of the print as the light's on.
                let mut run = vec![(x, y), (r, y), (r, low), (x, low)];
                for (from, way) in [(-10.0, 1.0), (210.0, -1.0)] {
                    run = clipped(&run, |(u, v)| (slant(u, v) - from) * way);
                }
                s.each(&Path::of(run), page, How::Add, |u, v| {
                    // Where that is on the page: the camera's nearly over it.
                    let (u, v) = back(u, v);
                    let off = (slant(u, v) - 100.0).abs();
                    ([255, 250, 240], 0.34 * (1.0 - off / 62.0).max(0.0) + 0.12 * (1.0 - (off - 90.0).abs() / 14.0).max(0.0))
                });
            }
        }
    }
}

/// What of `run`, a closed one, is where `side` is 0 or more.
fn clipped(run: &[P], side: impl Fn(P) -> f32) -> Vec<P> {
    let mut out = Vec::with_capacity(run.len() + 2);
    for (i, &a) in run.iter().enumerate() {
        let b = run[(i + 1) % run.len()];
        let (ka, kb) = (side(a), side(b));
        if ka >= 0.0 {
            out.push(a);
        }
        if (ka >= 0.0) != (kb >= 0.0) {
            let k = ka / (ka - kb);
            out.push((lerp(a.0, b.0, k), lerp(a.1, b.1, k)));
        }
    }
    out
}

/// Something on a page: its corner there, and how big it is.
struct On<'a> {
    page: &'a Card,
    x: f32,
    y: f32,
    k: f32,
}

impl Place for On<'_> {
    fn at(&self, p: P) -> P {
        self.page.at((self.x + p.0 * self.k, self.y + p.1 * self.k))
    }
}

/// What's in the margin, a line at a time, and how big it is if there's room.
const FINE: f32 = 29.0;
fn margin() -> Vec<Rc<Word>> {
    wrapped(&MARGIN, t::OVER_UNDER.t(), 640.0 * MEDIUM / FINE, 0.0)
}

/// How tall what they came to say is, how wide it can be beside the name in gold, and where it stands: on a portrait that's seen `near` times its
/// own size, for it to be inside title safe (`safe::title`) then.
fn say(near: f32) -> (f32, f32, f32) {
    (38.0, 370.0, 240.0 + 188.0 / near)
}

fn caption((cap, wide, _): (f32, f32, f32)) -> (Rc<Word>, f32) {
    let text = t::ITS_OVER.t();
    fitted(cast_for(text, &CAPTION), text, cap, cap * 0.5, wide, 0.0)
}

/// And said, in the way it's always said: under them, white, with an edge of `edge` corners.
fn said(s: &mut Stage, m: &impl Place, how: (f32, f32, f32), edge: usize) {
    let (w, cap) = caption(how);
    let (x, y) = (320.0 - w.wide * cap / 2.0, how.2 - cap);
    let path = w.path();
    let mut round = Path::default();
    let thick = 0.058 * cap;
    for i in 0..edge {
        let (dy, dx) = (i as f32 / edge as f32 * TAU).sin_cos();
        round = round.and(path.moved(&put(x + dx * thick, y + dy * thick, cap, 0.0)));
    }
    s.fill(&round, m, [0, 0, 0]);
    s.fill(&path.moved(&put(x, y, cap, 0.0)), m, [255, 255, 255]);
}

/// The studio's own name on it, in gold, in the corner of title safe for a portrait that's seen `near` times its own size; and where the light's
/// got to along that when it's a print.
const SHINE: f32 = 0.70;
fn signed(s: &mut Stage, shine: f32, near: f32) {
    stamped(s, &Map::ID, (320.0 - 255.0 / near, 240.0 + 191.0 / near - 34.0), 25.0, shine, [40, 50, 80]);
}

/// What's on `s`, as a print.
fn printed(s: &Stage) -> Sheet {
    let (w, px) = (s.w, s.pixels().as_chunks::<4>().0);
    Sheet::new(s.w, s.h, |x, y| { let p = px[y * w + x]; ([p[2], p[1], p[0]], 1.0) })
}

impl Board for Over {
    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, now: f32, today: &Today) {
        if self.turn != Some(today.turn) {
            *self = Over { turn: Some(today.turn), folder: std::mem::take(&mut self.folder), ..new(self.small) };
        }
        let who = sitting(today.turn);
        let now = now.max(0.0);
        let live = *self.live.get_or_insert_with(|| camera.ready());
        // Nothing but them, the first time, as that takes long enough: the flash is over it.
        let first = self.plates[0].is_none();
        if self.small {
            match &self.still {
                Some(px) if px.len() == s.pixels().len() => s.pixels_mut().copy_from_slice(px),
                _ => {
                    self.close(s, camera, &who, 0);
                    // The same name, in the palest of the gold, on some dark of its own: there are leaves that are as yellow.
                    for (off, c) in [(10.0, faint([16, 10, 20], 0.60)), (0.0, [255, 236, 176].into())] {
                        s.fill(&logo().all, &put(10.0 + off, 30.0 + off, 60.0, 0.0), c);
                    }
                    self.still = Some(s.pixels().to_vec());
                }
            }
        } else if now >= BACK {
            self.order(s, camera, &who, now, today.turn);
        } else {
            let eyes = if now < who.dozes - 0.06 { 2 } else if now < who.dozes { 1 } else { blinking(now - BLINK) };
            // The other one of them's a moment behind.
            let gaze = usize::from(blinking(now - BLINK - 0.30) == 2);
            let push = PUSH * now / BACK;
            if live {
                self.portrait(s, camera, &who, (eyes, gaze), push);
                signed(s, lerp(0.45, SHINE, now / BACK), 1.0);
                if now >= SAID {
                    said(s, &Map::ID, say(1.0), 12);
                }
            } else {
                self.large(camera, &who, eyes);
                let z = 1.0 + push;
                let near = put(320.0 - 320.0 * z, 240.0 - 240.0 * z, z, 0.0);
                if let Some(print) = &self.large[eyes] {
                    s.sheet(print, [0.0, 0.0, PRINT.0, PRINT.1], &near, How::Over, 1.0);
                }
                if now >= SAID {
                    said(s, &near, say(self.nearest()), 12);
                }
            }
            if !first {
                self.ahead(s, camera, &who, now);
            }
        }
        // The flash: everything's burned out, the lights first and the darks last, and then it isn't.
        let flash = (1.0 - span(now, 0.03, 0.52)).powi(2);
        if flash > 0.0 {
            let all = Path::rect(-2.0, -2.0, s.wide() + 4.0, 484.0);
            s.fill(&all, &Map::ID, Paint::Flat([255, 246, 236]).how(How::Add).much((flash * 1.15).min(1.0)));
            s.fill(&all, &Map::ID, faint([255, 253, 250], ((flash - 0.55) / 0.45).clamp(0.0, 1.0)));
        }
    }
}
