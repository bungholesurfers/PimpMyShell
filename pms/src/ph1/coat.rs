//! What the man who knows wears: a long black coat, what's under it, and glasses with nothing to hold them.
//!
//! The coat's leather, so what's to be seen of it is what shines: every facet's color has its own shine in it (`Gleam`), from a lamp before him
//! and a colder one behind, along the ridges of its folds and over its creases. It's cut from one piece (`Cut::at`): down from his neck over his
//! shoulders and his middle, where it goes with him, and from there it hangs, or flies. Sitting, it lies over his lap and falls from his knees.
//!
//! His glasses are mirrors, bent as a ball is. What's in them can be anything (`mirrored`): somebody gives the faces of a world, and each is put
//! on the glass where it'd be seen.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use pms_draw::solid::{Cam, Face, Mesh, Rgb, V3, add, color, cross, dot, lerp, mix, mul, norm, sub};

use crate::feed::motion::ease::{chance, smooth, span};
use crate::mice::Prop;
use crate::mice::cast::{Level, Xf};
use crate::mice::worn::{Joints, Tailor, Worn, frame};

/// His fur.
pub(super) const FUR: Rgb = [80, 52, 36];

/// The leather and what it shines, the lining, the waistcoat, the tie, and his shirt.
const HIDE: Rgb = [15, 17, 18];
const SHINE: Rgb = [196, 224, 212];
const LINING: Rgb = [34, 22, 42];
const VIOLET: Rgb = [84, 44, 118];
const TIE: Rgb = [30, 38, 40];
const LINEN: Rgb = [176, 186, 178];
const BUTTON: Rgb = [150, 136, 92];

/// His coat, and what's under it: how far its skirts fly out behind him and to his left (percent, either way), and how far open it is (percent).
pub(super) fn coat(back: i16, left: i16, open: i16) -> Prop {
    Prop::Worn(Worn { id: 100, with: [back, left, open, 0], sew: sew_coat })
}

/// The coat of somebody who's sitting: how far open it is (percent), how far down from the seat the floor is and how far out his knees are (in
/// hundredths of him: he's 110 of them tall), and who sees it.
pub(super) fn seated(open: i16, down: i16, out: i16, at: V3, eye: V3) -> Prop {
    Prop::Worn(Worn { id: 102, with: [open, down, out, from(at, eye)], sew: sew_seated })
}

/// The same, for when all of him's in the picture: its cloth's no finer than that needs, however fine he is.
pub(super) fn seated_there(open: i16, down: i16, out: i16, at: V3, eye: V3) -> Prop {
    Prop::Worn(Worn { id: 103, with: [open, down, out, from(at, eye)], sew: |t| { t.level = t.level.max(Level::Hero); sew_seated(t); } })
}

/// His glasses: two round mirrors.
pub(super) fn lenses() -> Prop {
    Prop::Worn(Worn { id: 101, with: [0; 4], sew: sew_lenses })
}

/// The same, for somebody at `eye`; and how far down his snout they've slipped (percent).
pub(super) fn lenses_for(slipped: i16, at: V3, eye: V3) -> Prop {
    Prop::Worn(Worn { id: 101, with: [slipped, 0, 0, from(at, eye)], sew: sew_lenses })
}

/// The way from `at` to `eye`, as one number: every three degrees round, and 0 for nobody in particular.
fn from(at: V3, eye: V3) -> i16 {
    let to = sub(eye, at);
    1 + ((to[0].atan2(-to[2]) / TAU).rem_euclid(1.0) * 120.0) as i16 % 120
}

// --- What shines -----------------------------------------------------------------------------------------------------------------------------

/// What leather gives back: halfway between each light and whoever sees it, and how much of that.
#[derive(Clone, Copy)]
struct Gleam {
    half: [V3; 3],
    eye: V3,
}

impl Gleam {
    /// On somebody who's as `j` has him, for whoever's `from` there (`from`; 0, before him).
    fn of(j: &Joints, from: i16) -> Gleam {
        let to = |v: V3| norm(j.torso.v(v));
        let eye = if from > 0 { let (s, c) = (f32::from(from - 1) / 120.0 * TAU).sin_cos(); norm([s, 0.10, -c]) } else { to([0.10, 0.12, -1.0]) };
        // Before him and up on his left; behind him on his right; and over him.
        Gleam { half: [[0.75, 0.80, -0.75], [-1.0, 0.55, 0.60], [0.0, 1.0, 0.15]].map(|l| norm(add(to(l), eye))), eye }
    }

    /// How much of it there is on what faces `n`.
    fn at(&self, n: V3) -> f32 {
        let k = self.half.map(|h| dot(n, h).max(0.0));
        // And what's seen along it shines more than what's seen straight on.
        let along = (1.0 - dot(n, self.eye).max(0.0)).powi(4);
        (0.80 * k[0].powi(52) + 0.07 * k[0].powi(10) + 0.78 * k[1].powi(46) + 0.05 * k[1].powi(8) + 0.30 * k[2].powi(26) + 0.10 * along).min(1.0)
    }
}

/// Which way each corner of a sheet faces: out, as its rows run.
fn ways(rows: &[Vec<V3>], round: bool) -> Vec<Vec<V3>> {
    let last = rows.len().saturating_sub(1);
    rows.iter().enumerate().map(|(r, row)| (0..row.len()).map(|i| {
        let n = row.len();
        let across = if round { sub(row[(i + 1) % n], row[(i + n - 1) % n]) } else { sub(row[(i + 1).min(n - 1)], row[i.saturating_sub(1)]) };
        let v = cross(across, sub(rows[(r + 1).min(last)][i.min(rows[(r + 1).min(last)].len() - 1)], rows[r.saturating_sub(1)][i.min(rows[r.saturating_sub(1)].len() - 1)]));
        if dot(v, v) > 1e-16 { norm(v) } else { [0.0; 3] }
    }).collect()).collect()
}

/// What each of its facets is, `of` and the shine that's on it, `much` of that: as its corners face, together.
fn shone(g: &Gleam, rows: &[Vec<V3>], round: bool, of: impl Fn(usize, usize) -> Rgb, to: Rgb, much: f32) -> Vec<Vec<Rgb>> {
    let n = ways(rows, round);
    (0..rows.len().saturating_sub(1)).map(|r| (0..rows[r].len()).map(|i| {
        let j = (i + 1) % rows[r].len();
        let all = add(add(n[r][i], n[r][j]), add(n[r + 1][i], n[r + 1][j]));
        mix(of(r, i), to, if dot(all, all) > 1e-6 { g.at(norm(all)) * much } else { 0.0 })
    }).collect()).collect()
}

/// A sheet of leather.
fn hide(t: &mut Tailor, g: &Gleam, rows: &[Vec<V3>], round: bool, both: bool, of: Rgb, much: f32) {
    let all = shone(g, rows, round, |_, _| of, SHINE, much);
    let c = |r: usize, i: usize| all.get(r).and_then(|r| r.get(i)).copied().unwrap_or(of);
    if both { t.both_sides(rows, round, c, LINING) } else { t.cloth(rows, round, c) }
}

/// Uneven, and the same every time: 0 to 1, about one hill to each whole number.
fn rough(x: f32, y: f32, who: u32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (smooth(x - ix), smooth(y - iy));
    let n = |x: f32, y: f32| chance(who.wrapping_add((x as i32 as u32).wrapping_mul(131)), y as i32 as u32);
    let (a, b) = (n(ix, iy) + (n(ix + 1.0, iy) - n(ix, iy)) * fx, n(ix, iy + 1.0) + (n(ix + 1.0, iy + 1.0) - n(ix, iy + 1.0)) * fx);
    a + (b - a) * fy
}

/// Along `at` between the numbers `of` has for it, each at how far along it is: round by each, not stopping there.
fn between(of: &[(f32, f32)], at: f32) -> f32 {
    let n = of.len();
    if n < 2 {
        return of.first().map_or(0.0, |v| v.1);
    }
    let i = (0..n - 1).find(|i| at <= of[i + 1].0).unwrap_or(n - 2);
    let (p, q) = (of[i], of[i + 1]);
    let long = (q.0 - p.0).max(1e-6);
    let k = ((at - p.0) / long).clamp(0.0, 1.0);
    let slope = |i: usize| { let (a, b) = (of[i.saturating_sub(1)], of[(i + 1).min(n - 1)]); (b.1 - a.1) / (b.0 - a.0).max(1e-6) * long };
    let (m0, m1) = (slope(i), slope(i + 1));
    let (k2, k3) = (k * k, k * k * k);
    p.1 * (2.0 * k3 - 3.0 * k2 + 1.0) + m0 * (k3 - 2.0 * k2 + k) + q.1 * (3.0 * k2 - 2.0 * k3) + m1 * (k3 - k2)
}

// --- The coat --------------------------------------------------------------------------------------------------------------------------------

/// How far out from the middle of him he goes at height `y`, `a` round from his front to his left, and `off` more.
fn body(a: f32, y: f32, off: f32) -> V3 {
    let (s, c) = a.sin_cos();
    let mut r = 0.10f32;
    let k = 1.0 - ((y - 0.40) / 0.245).powi(2);
    if k > 0.0 {
        r = r.max((k / ((s / 0.27).powi(2) + (c / 0.235).powi(2))).sqrt());
    }
    let k = 1.0 - ((y - 0.55) / 0.12).powi(2);
    if k > 0.0 {
        // The chest's middle is 3 cm before his own.
        let (qa, qb, qc) = ((s / 0.20).powi(2) + (c / 0.18).powi(2), -c * 0.03 / 0.0324, (0.03f32 / 0.18).powi(2) - k);
        let d = qb * qb - qa * qc;
        if d > 0.0 {
            r = r.max((d.sqrt() - qb) / qa);
        }
    }
    [(r + off) * s, y, -(r + off) * c]
}

/// How a coat's cut: how far open it is at his chest and at its hem (radians from the middle of him), and which way its skirts go and how far.
struct Cut<'a> {
    j: &'a Joints,
    open: (f32, f32),
    way: V3,
    fly: f32,
    left: V3,
    ahead: V3,
    fine: bool,
}

/// How far down it the skirts begin.
const BELT: f32 = 0.50;

impl Cut<'_> {
    /// How far round from his front its edge is, `v` of the way down.
    fn edge(&self, v: f32) -> f32 {
        // It's open from his collar to his middle, a V, and then as far as it's told.
        let v_neck = 0.62 * (1.0 - smooth(span(v, 0.0, 0.40)));
        (self.open.0 + (self.open.1 - self.open.0) * smooth(span(v, 0.35, 0.65))).max(0.05) + v_neck
    }

    /// Where a point of it is: `v` of the way down, and `u` of the way round, from its edge on his left, behind him, to the one on his right.
    fn at(&self, u: f32, v: f32) -> V3 {
        let edge = self.edge(v);
        let a = edge + (TAU - 2.0 * edge) * u;
        let (s, c) = a.sin_cos();
        // What it's as wide as from his neck to his belt, before the folds.
        let up = (v / BELT).min(1.0);
        let y = between(&[(0.0, 0.664), (0.10, 0.650), (0.22, 0.628), (0.38, 0.585), (0.62, 0.480), (1.0, 0.330)], up);
        let rx = between(&[(0.0, 0.130), (0.10, 0.178), (0.22, 0.236), (0.38, 0.274), (0.62, 0.300), (1.0, 0.306)], up);
        let rz = between(&[(0.0, 0.128), (0.10, 0.156), (0.22, 0.188), (0.38, 0.222), (0.62, 0.256), (1.0, 0.264)], up);
        // Folds: from his shoulder blades down, deeper the further down, and none of them like the next.
        let fold = |a: f32| {
            let one = |k: f32, p: f32| ((a * k + p) * 0.5).sin().abs();
            0.68 * one(11.0, 0.7 + 0.9 * (a * 2.0).sin()) + 0.32 * one(17.0, 2.1 + 0.6 * (a * 3.0).cos()) - 0.62
        };
        let deep = 0.085 * smooth(span(v, 0.20, 0.75));
        let creased = if self.fine { 0.008 * (rough(a * 2.0 + v * 4.0, v * 5.0 - a * 1.6, 11) - 0.5) * smooth(span(v, 0.10, 0.20)) } else { 0.0 };
        let out = 1.0 + (deep * fold(a) + creased) / rx;
        let top = [rx * s * out, y, -0.008 - rz * c * out];
        let hung = self.j.torso.p(top);
        if v <= BELT {
            return hung;
        }
        // From his belt down it hangs from there, a bit at a time, wider as it goes, and the way it's blown.
        let long = (v - BELT) / (1.0 - BELT) * 0.335 * self.j.s;
        let outward = norm(add(mul(self.left, s), mul(self.ahead, c)));
        let lee = dot(outward, self.way) * 0.5 + 0.5;
        const N: usize = 8;
        let mut p = hung;
        for i in 0..N {
            let k = (i as f32 + 0.5) / N as f32;
            if k * 0.335 * self.j.s > long + 0.335 * self.j.s / N as f32 {
                break;
            }
            let step = (long - i as f32 * 0.335 * self.j.s / N as f32).clamp(0.0, 0.335 * self.j.s / N as f32);
            // What's blown lifts, further out the more; what the wind presses on him goes less. And it's never straight.
            let lift = self.fly * (0.30 + 0.85 * lee) * (0.55 + 0.75 * k) + self.fly * 0.42 * (k * 6.5 + a * 2.0 + self.fly * 5.0).sin() * k;
            let (sn, cs) = lift.clamp(-0.4, 1.9).sin_cos();
            let flare = 0.16 + 0.16 * k + 0.30 * self.fly.min(1.0) * lee;
            let d = norm(add(add([0.0, -cs, 0.0], mul(self.way, sn)), mul(outward, flare)));
            p = add(p, mul(d, step));
        }
        // It lies on the floor sooner than go through it.
        let floor = self.j.root.t[1] + 0.004;
        if p[1] < floor { [p[0], floor, p[2]] } else { p }
    }
}

/// How many facets a coat has round it and down it.
fn cloth_of(level: Level) -> (usize, usize) {
    match level {
        Level::Face => (116, 54),
        Level::Hero => (64, 26),
        Level::Mid => (28, 11),
        Level::Low => (14, 7),
        _ => (8, 4),
    }
}

fn sew_coat(t: &mut Tailor) {
    let j = t.j;
    let [back, left, open, seen] = t.with.map(f32::from);
    let g = Gleam::of(&j, seen as i16);
    let flat = |v: V3| { let v = j.root.v(v); let v = [v[0], 0.0, v[2]]; if dot(v, v) > 1e-8 { norm(v) } else { [0.0, 0.0, 1.0] } };
    let (on_left, behind) = (flat([1.0, 0.0, 0.0]), flat([0.0, 0.0, 1.0]));
    let blown = add(mul(on_left, left), mul(behind, back));
    let fly = (dot(blown, blown).sqrt() / 100.0).min(1.4);
    let cut = Cut { j: &j, open: (open / 100.0 * 0.62, open / 100.0 * 1.15), way: if fly > 0.01 { norm(blown) } else { behind }, fly, left: on_left, ahead: mul(behind, -1.0), fine: t.level <= Level::Hero };
    let (n, m) = cloth_of(t.level);
    let rows: Vec<Vec<V3>> = (0..=m).map(|r| (0..=n).map(|i| cut.at(i as f32 / n as f32, r as f32 / m as f32)).collect()).collect();
    hide(t, &g, &rows, false, true, HIDE, 1.0);
    if t.close() {
        // Its edges, turned back: a lapel each side from his collar down to his middle, wide in the middle and coming to a point.
        for side in [0.0f32, 1.0] {
            let rows: Vec<Vec<V3>> = (0..=12).map(|r| {
                let k = r as f32 / 12.0;
                let v = 0.03 + 0.36 * k;
                let wide = 0.105 * smooth(span(k, 0.0, 0.16)) * (1.0 - 0.80 * smooth(span(k, 0.40, 0.60)));
                (0..=4).map(|i| {
                    let e = i as f32 / 4.0;
                    let e = if side > 0.5 { 1.0 - e } else { e };
                    let p = cut.at(if side > 0.5 { 1.0 - wide * e * 0.42 } else { wide * e * 0.42 }, v);
                    // A finger's breadth off it in the middle, and down on it at its edge.
                    let out = 0.020 * (1.0 - e * e * 0.55) * j.s;
                    let from = j.torso.p([0.0, 0.45, 0.0]);
                    add(p, mul(norm(sub(p, from)), out))
                }).collect()
            }).collect();
            hide(t, &g, &rows, false, true, [26, 30, 31], 1.15);
        }
    }
    collar(t, &g, &cut);
    under(t, open);
    sleeves(t, &g);
}

/// His collar: up round the back of his neck to his ears, and folded out at its points.
fn collar(t: &mut Tailor, g: &Gleam, cut: &Cut) {
    let j = t.j;
    let (n, m) = match t.level { Level::Face => (40, 7), Level::Hero => (26, 5), Level::Mid => (14, 3), _ => (8, 2) };
    let from = (cut.edge(0.0) - 0.12).clamp(0.40, 0.70);
    let rows: Vec<Vec<V3>> = (0..=m).map(|r| {
        let k = r as f32 / m as f32;
        (0..=n).map(|i| {
            let a = from + (TAU - 2.0 * from) * i as f32 / n as f32;
            let (s, c) = a.sin_cos();
            // Highest behind him.
            let round = 1.0 - smooth(span((a - PI).abs(), 0.35, PI - from - 0.35));
            let tall = 0.066 + 0.088 * round;
            let up = 1.0 - k;
            let r = 0.150 + 0.066 * up.powf(1.6) + 0.030 * (1.0 - round) * up * up;
            let wave = if t.level <= Level::Hero { 0.004 * (rough(a * 4.0, up * 3.0, 21) - 0.5) } else { 0.0 };
            j.torso.p([(r * 1.03 + wave) * s, 0.648 + tall * up, 0.004 - (r * 0.97 + wave) * c])
        }).collect()
    }).collect();
    hide(t, g, &rows, false, true, [24, 28, 29], 1.1);
}

/// What there is under it where it's open: his shirt, his waistcoat with its buttons, and his tie.
fn under(t: &mut Tailor, open: f32) {
    if t.level > Level::Mid {
        // At this size it's one patch of violet, and a pale one over it.
        let j = t.j;
        for (lo, hi, w, c) in [(0.24f32, 0.50f32, 0.55f32, VIOLET), (0.50, 0.63, 0.40, LINEN)] {
            let q = [body(-w, hi, 0.012), body(w, hi, 0.012), body(w, lo, 0.012), body(-w, lo, 0.012)].map(|p| j.torso.p(p));
            t.flat(q, j.torso.p([0.0, 0.42, 0.0]), color(c));
        }
        return;
    }
    let j = t.j;
    let fine = t.level <= Level::Hero;
    let n = if fine { 24 } else { 8 };
    let wide = 0.80 + open / 100.0 * 0.45;
    // The linen: up to a collar with two points.
    let rows: Vec<Vec<V3>> = (0..=6).map(|r| { let y = 0.655 - 0.25 * r as f32 / 6.0; (0..=12).map(|i| j.torso.p(body((i as f32 / 6.0 - 1.0) * 0.66, y, 0.013))).collect() }).collect();
    t.cloth(&rows, false, |_, _| LINEN);
    // Its collar stands round his neck.
    let rows: Vec<Vec<V3>> = [(0.706f32, 0.152f32), (0.690, 0.150), (0.650, 0.138), (0.630, 0.150)].iter().map(|(y, r)| (0..=16).map(|i| { let (s, c) = ((i as f32 / 8.0 - 1.0) * 1.5).sin_cos(); j.torso.p([r * s, *y, -0.012 - r * 0.96 * c]) }).collect()).collect();
    t.both_sides(&rows, false, |_, _| [184, 194, 186], LINEN);
    // The waistcoat: its V comes down to his breastbone, and there are two points at its foot. It has a stripe that's hardly there.
    let rows: Vec<Vec<V3>> = (0..=10).map(|r| {
        let k = r as f32 / 10.0;
        (0..=n).map(|i| {
            let a = (i as f32 / n as f32 * 2.0 - 1.0) * wide;
            let top = 0.505 + 0.140 * (a.abs() / 0.60).min(1.0);
            let foot = 0.215 + 0.03 * ((a.abs() - 0.22).abs() / 0.3).min(1.0);
            j.torso.p(body(a, top + (foot - top) * k, 0.021))
        }).collect()
    }).collect();
    let g = Gleam::of(&j, t.with[3]);
    let all = shone(&g, &rows, false, |_, i| if i % 2 == 0 { VIOLET } else { [70, 34, 102] }, [206, 176, 236], 0.55);
    t.cloth(&rows, false, |r, i| all[r][i]);
    if fine {
        for y in [0.465f32, 0.405, 0.345, 0.285] {
            t.puff(&j.torso, body(0.0, y, 0.022), [0.0095, 0.0095, 0.006], 3, BUTTON);
        }
        // Its collar's points, over the knot.
        for side in [1.0f32, -1.0] {
            let p = [[0.012 * side, 0.704, -0.166], [0.090 * side, 0.704, -0.136], [0.082 * side, 0.622, -0.196], [0.022 * side, 0.656, -0.188]].map(|p| j.torso.p(p));
            t.flat(p, j.torso.p([0.0, 0.62, 0.0]), color([194, 204, 196]));
        }
    }
    // The tie: a knot, and down from it into the waistcoat, a ridge down its middle.
    t.puff(&j.torso, [0.0, 0.648, -0.176], [0.022, 0.021, 0.018], 4, TIE);
    let rows: Vec<Vec<V3>> = (0..=5).map(|r| {
        let k = r as f32 / 5.0;
        let (y, w) = (0.632 - 0.140 * k, 0.060 + 0.060 * k);
        [-1.0f32, -0.5, 0.0, 0.5, 1.0].iter().map(|x| j.torso.p(body(x * w, y, 0.023 + 0.010 * (1.0 - x.abs())))).collect()
    }).collect();
    t.cloth(&rows, false, |_, i| if i < 2 { [48, 58, 62] } else { TIE });
}

/// His sleeves: loose, creased at the elbow, and open at the wrist.
fn sleeves(t: &mut Tailor, g: &Gleam) {
    let j = t.j;
    let (n, m) = match t.level { Level::Face => (28, 30), Level::Hero => (16, 16), Level::Mid => (8, 7), _ => (5, 3) };
    for [shoulder, elbow, wrist] in j.arms {
        // Round the elbow, not through it.
        let along = |k: f32| {
            let (a, b) = (norm(sub(elbow, shoulder)), norm(sub(wrist, elbow)));
            let start = sub(shoulder, mul(a, 0.062 * j.s));
            let end = add(wrist, mul(b, 0.012 * j.s));
            let (p, q) = (sub(elbow, mul(a, 0.07 * j.s)), add(elbow, mul(b, 0.07 * j.s)));
            if k < 0.40 { lerp(start, p, k / 0.40) } else if k > 0.60 { lerp(q, end, (k - 0.60) / 0.40) } else { let e = (k - 0.40) / 0.20; lerp(lerp(p, elbow, e), lerp(elbow, q, e), e) }
        };
        let mut side: V3 = norm(j.torso.v([0.0, 0.0, -1.0]));
        let mut rows: Vec<Vec<V3>> = Vec::with_capacity(m + 3);
        for r in 0..=m {
            let k = r as f32 / m as f32;
            let p = along(k);
            let d = sub(along((k + 0.02).min(1.0)), along((k - 0.02).max(0.0)));
            let d = if dot(d, d) > 1e-12 { norm(d) } else { [0.0, -1.0, 0.0] };
            let s = sub(side, mul(d, dot(side, d)));
            side = if dot(s, s) > 1e-6 { norm(s) } else { norm(cross(d, [0.31, 0.95, 0.05])) };
            let up = cross(d, side);
            let thick = if k < 0.16 { 0.076 * (1.0 - (1.0 - k / 0.16).powi(2)).max(0.0).sqrt().max(0.02) } else { between(&[(0.16, 0.076), (0.50, 0.069), (1.0, 0.068)], k) };
            // Creases across it, most at the elbow and over the wrist.
            let much = (0.010 * (1.0 - span((k - 0.52).abs(), 0.0, 0.24)) + 0.006 * smooth(span(k, 0.78, 0.16))) * smooth(span(k, 0.1, 0.2));
            rows.push((0..n).map(|i| {
                let a = i as f32 / n as f32 * TAU;
                let crease = if n > 10 { much * (2.0 * rough(k * 11.0 + (a - 1.0).cos() * 1.6, 0.5 + a.sin(), 31) - 1.0) } else { 0.0 };
                let (s, c) = a.sin_cos();
                add(p, mul(add(mul(side, c), mul(up, s)), (thick + crease) * j.s))
            }).collect());
        }
        // Its end turned in, for it to have a thickness.
        if let Some(last) = rows.last().cloned() {
            let mid = last.iter().fold([0.0; 3], |a, p| add(a, mul(*p, 1.0 / n as f32)));
            rows.push(last.iter().map(|p| lerp(*p, mid, 0.10)).collect());
            rows.push(last.iter().map(|p| lerp(lerp(*p, mid, 0.30), along(0.9), 0.35)).collect());
        }
        hide(t, g, &rows, true, false, HIDE, 1.0);
        if t.close() {
            // A finger's breadth of linen.
            let (p, d) = (along(1.0), norm(sub(wrist, elbow)));
            t.limb(&[(sub(p, mul(d, 0.02 * j.s)), 0.050 * j.s), (add(p, mul(d, 0.010 * j.s)), 0.053 * j.s), (add(p, mul(d, 0.014 * j.s)), 0.046 * j.s)], 14, |_| LINEN);
        }
    }
}

/// Sitting: the same down to his middle; then over his lap to his knees, and straight down from there to the floor. Behind him he's sitting on it.
fn sew_seated(t: &mut Tailor) {
    let j = t.j;
    let [open, down, out, seen] = t.with;
    let g = Gleam::of(&j, seen);
    let (open, down, out) = (f32::from(open), f32::from(down) / 100.0, f32::from(out) / 100.0);
    let flat = |v: V3| { let v = j.root.v(v); norm([v[0], 0.0, v[2]]) };
    let (on_left, behind) = (flat([1.0, 0.0, 0.0]), flat([0.0, 0.0, 1.0]));
    let cut = Cut { j: &j, open: (open / 100.0 * 0.62, 0.10 + open / 100.0 * 0.20), way: behind, fly: 0.0, left: on_left, ahead: mul(behind, -1.0), fine: t.level <= Level::Hero };
    let (n, m) = cloth_of(t.level);
    // Where he sits: under the foot of him.
    let seat = j.root.p([0.0, 0.162, 0.0])[1];
    let s = j.s;
    let rows: Vec<Vec<V3>> = (0..=m).map(|r| (0..=n).map(|i| {
        let (u, v) = (i as f32 / n as f32, r as f32 / m as f32);
        if v <= 0.46 {
            return cut.at(u, v * 0.90 / 0.46 * BELT / 0.90 * 0.86);
        }
        let k = (v - 0.46) / 0.54;
        let from = cut.at(u, 0.43);
        let edge = cut.edge(0.43);
        let a = edge + (TAU - 2.0 * edge) * u;
        let (sn, c) = a.sin_cos();
        // Before him it goes over the edge of the seat, straight across; at his sides and behind it lies there.
        let front = smooth(span(c, -0.05, 0.35));
        let fold = 0.5 * ((a * 11.0 + 0.6).sin() + 0.6 * (a * 17.0 + 2.0).sin());
        let knee_x = sn * 0.335 * s;
        let over = out * smooth(span(c, -0.10, 0.30)) * s;
        let knee = add(add([j.root.t[0], seat + (0.055 + 0.012 * fold) * s, j.root.t[2]], mul(on_left, knee_x)), mul(behind, -over));
        let side = add(add([j.root.t[0], seat + (0.018 + 0.010 * fold.abs()) * s, j.root.t[2]], mul(on_left, sn * 0.335 * s)), mul(behind, -c * 0.30 * s));
        if front <= 0.0 {
            return lerp(from, side, smooth(k));
        }
        // Over his lap in the first part of it, round his knees, and down.
        let lap = k / 0.42;
        let lies = if lap < 1.0 {
            let p = lerp(from, knee, lap);
            [p[0], p[1] + (0.03 * (lap * PI).sin() + 0.008 * fold * lap) * s, p[2]]
        } else {
            let fall = (lap - 1.0) / (1.0 / 0.42 - 1.0);
            let round = (fall * 5.0).min(1.0);
            let ahead = (0.035 * (round * FRAC_PI_2).sin() + 0.050 * fall + (0.030 * fold) * fall.powf(0.6)) * s;
            let wide = sn * 0.05 * fall * s;
            let y = seat + (0.055 + 0.012 * fold) * s * (1.0 - fall) - down * s * (fall - 0.02 * (round * PI).sin()).max(0.0);
            let p = add(add(knee, mul(behind, -ahead)), mul(on_left, wide));
            [p[0], y.max(seat - down * s + 0.006), p[2]]
        };
        lerp(side, lies, front)
    }).collect()).collect();
    // It lies on him and on the seat: nobody sees its lining.
    hide(t, &g, &rows, false, false, HIDE, if t.close() { 0.85 } else { 0.62 });
    collar(t, &g, &cut);
    under(t, open);
    sleeves(t, &g);
    if t.close() {
        for side in [0.0f32, 1.0] {
            let rows: Vec<Vec<V3>> = (0..=12).map(|r| {
                let k = r as f32 / 12.0;
                let wide = 0.105 * smooth(span(k, 0.0, 0.16)) * (1.0 - 0.80 * smooth(span(k, 0.40, 0.60)));
                (0..=4).map(|i| {
                    let e = i as f32 / 4.0;
                    let e = if side > 0.5 { 1.0 - e } else { e };
                    let p = cut.at(if side > 0.5 { 1.0 - wide * e * 0.42 } else { wide * e * 0.42 }, 0.03 + 0.36 * k);
                    add(p, mul(norm(sub(p, j.torso.p([0.0, 0.45, 0.0]))), 0.020 * (1.0 - e * e * 0.55) * s))
                }).collect()
            }).collect();
            hide(t, &g, &rows, false, true, [26, 30, 31], 1.15);
        }
    }
}

// --- The glasses -----------------------------------------------------------------------------------------------------------------------------

/// A lens: how far across it is from its middle to its edge, and the ball it's bent as.
pub(super) const LENS: f32 = 0.063;
const BALL: f32 = 0.185;

/// Where one of his glasses is (0, his left; 1, his right): the space it's in, its front toward -z, and as big as he is. `slipped`, 0 to 1, how far
/// down his snout.
pub(super) fn lens(j: &Joints, side: usize, slipped: f32) -> Xf {
    let k = if side == 0 { 1.0f32 } else { -1.0 };
    let at = [k * (0.0705 - 0.005 * slipped), 0.853 - 0.062 * slipped, -0.206 - 0.134 * slipped];
    frame(j.head.p(at), j.head.v([0.17 * k, 0.05 + 0.30 * slipped, -1.0]), j.head.v([0.05 * k, 1.0, 0.0]), j.s)
}

fn sew_lenses(t: &mut Tailor) {
    let j = t.j;
    let (slipped, seen) = (f32::from(t.with[0]) / 100.0, t.with[3]);
    let ahead = norm(j.head.v([0.0, 0.05, -1.0]));
    let eye = if seen > 0 { let (s, c) = (f32::from(seen - 1) / 120.0 * TAU).sin_cos(); [s, 0.06, -c] } else { ahead };
    for side in 0..2 {
        let x = lens(&j, side, slipped);
        glass(t, &x, norm(eye));
    }
}

/// One of them: a mirror, and an edge ground to a bevel. It has a room in it that's nowhere in particular: dark below, pale above, and a window.
fn glass(t: &mut Tailor, x: &Xf, eye: V3) {
    let (n, rings): (usize, usize) = match t.level { Level::Face => (44, 12), Level::Hero => (24, 5), Level::Mid => (12, 2), _ => (8, 1) };
    let bulge = |r: f32| bulge(r * r);
    let at = |r: f32, a: f32, off: f32| { let (s, c) = a.sin_cos(); x.p([r * s, r * c, bulge(r) - bulge(LENS) - off]) };
    let heart = x.p([0.0, 0.0, BALL]);
    for k in 0..rings {
        let (a, b) = (LENS * k as f32 / rings as f32, LENS * (k + 1) as f32 / rings as f32);
        for i in 0..n {
            let (p, q) = (i as f32 / n as f32 * TAU, (i + 1) as f32 / n as f32 * TAU);
            let four = if k == 0 { [at(0.0, 0.0, 0.0), at(b, p, 0.0), at(b, q, 0.0), at(b, q, 0.0)] } else { [at(a, p, 0.0), at(a, q, 0.0), at(b, q, 0.0), at(b, p, 0.0)] };
            let mid = mul(four.iter().fold([0.0; 3], |a, p| add(a, *p)), 0.25);
            let face = norm(sub(mid, heart));
            let d = sub(mul(face, 2.0 * dot(face, eye)), eye);
            t.light(four, heart, room(d));
        }
    }
    if t.level <= Level::Hero {
        // A window, with a cross in it, up on one side of him whichever way he looks: halfway between it and whoever sees it.
        let light = norm(t.j.head.v([0.45, 0.62, -0.70]));
        let n = norm(add(light, eye));
        let m = [0, 1].map(|k| dot([x.m[0][k], x.m[1][k], x.m[2][k]], n) / t.j.s * BALL);
        let long = (m[0] * m[0] + m[1] * m[1]).sqrt().max(1e-4);
        let k = (LENS * 0.52 / long).min(1.0);
        for i in 0..6 {
            let (px, py) = ((i % 2) as f32 - 0.5, (i / 2) as f32 - 1.0);
            let q = |du: f32, dv: f32| {
                let (u, v) = (m[0] * k + px * 0.0112 + du * 0.0050, m[1] * k + py * 0.0112 + dv * 0.0050);
                x.p([u, v, bulge((u * u + v * v).sqrt()) - bulge(LENS) - 0.0004])
            };
            t.light([q(-1.0, -1.0), q(1.0, -1.0), q(1.0, 1.0), q(-1.0, 1.0)], heart, mix([150, 190, 172], [240, 255, 248], 0.5 + 0.5 * py));
        }
    }
    if t.level <= Level::Mid {
        for i in 0..n {
            let (p, q) = (i as f32 / n as f32 * TAU, (i + 1) as f32 / n as f32 * TAU);
            let ring = |r: f32, back: f32, a: f32| { let (s, c) = a.sin_cos(); x.p([r * s, r * c, back]) };
            // Bright above, where the light is.
            let c = mix([70, 84, 80], [226, 240, 232], (((p + q) / 2.0).cos() * 0.5 + 0.5).powi(2));
            t.light([ring(LENS, 0.0, p), ring(LENS, 0.0, q), ring(LENS * 1.045, 0.004, q), ring(LENS * 1.045, 0.004, p)], heart, c);
            t.flat([ring(LENS * 1.045, 0.004, p), ring(LENS * 1.045, 0.004, q), ring(LENS * 0.98, 0.010, q), ring(LENS * 0.98, 0.010, p)], x.p([0.0; 3]), color([40, 48, 46]));
        }
        // Its back's black.
        let back = |a: f32| { let (s, c) = a.sin_cos(); x.p([LENS * 0.98 * s, LENS * 0.98 * c, 0.010]) };
        for i in 0..n / 2 {
            let a = |k: usize| back(k as f32 / n as f32 * TAU);
            t.flat([x.p([0.0, 0.0, 0.010]), a(2 * i), a(2 * i + 1), a(2 * i + 2)], x.p([0.0; 3]), color([16, 20, 20]));
        }
    }
}

/// What's that way, of nowhere in particular.
fn room(d: V3) -> Rgb {
    let up = d[1];
    // Dark straight ahead, where whoever's looking is; a pale ceiling, and what of it there is on the floor.
    mix(mix([13, 19, 17], [54, 72, 64], span(-up, 0.10, 0.9).powi(2)), [176, 208, 192], smooth(span(up, -0.12, 0.95)))
}

/// A piece of what's seen in one of his glasses: its corners on the glass, across it and up it, how far off the glass it's to be put so that what's
/// nearer is over what's further, and its color.
#[derive(Clone, Copy)]
pub(super) struct Shown {
    pts: [(f32, f32); 4],
    near: f32,
    c: Rgb,
}

/// How far back the glass is bent, `r2` (squared) from its middle.
fn bulge(r2: f32) -> f32 {
    BALL - (BALL * BALL - r2).max(0.0).sqrt()
}

/// A world as it's seen in one of his glasses (`x`, `lens`) by a camera, and the glass: `seen_in` and `on_glass` at once, for a world that's another
/// one every picture. `lit` has each face's color, and `behind` what's to be seen where nothing is, by the way it is from the glass.
pub(super) fn mirrored(out: &mut Mesh, x: &Xf, cam: &Cam, faces: &[Face], lit: impl Fn(&Face) -> Rgb, behind: impl Fn(V3) -> Rgb, id: u16) {
    let eye = cam.basis().0;
    on_glass(out, x, eye, &seen_in(x, eye, faces, lit), |c| c, behind, id);
}

/// A world as it's seen in one of his glasses (`x`, `lens`) by somebody at `eye`: each of `faces`, in the color `lit` has for it, where it's seen on
/// the glass, whatever's nearer over what's further. What's in the glass is as round as the glass is, and nothing of it's outside. It can be kept:
/// as long as nobody goes far, it's the same.
pub(super) fn seen_in(x: &Xf, eye: V3, faces: &[Face], lit: impl Fn(&Face) -> Rgb) -> Vec<Shown> {
    let mut out = Vec::with_capacity(faces.len() / 2);
    let s = dot([x.m[0][0], x.m[1][0], x.m[2][0]], [x.m[0][0], x.m[1][0], x.m[2][0]]).sqrt().max(1e-6);
    let (ax, ay, az) = ([x.m[0][0] / s, x.m[1][0] / s, x.m[2][0] / s], [x.m[0][1] / s, x.m[1][1] / s, x.m[2][1] / s], [x.m[0][2] / s, x.m[1][2] / s, x.m[2][2] / s]);
    let heart = x.p([0.0, 0.0, BALL - bulge(LENS * LENS)]);
    let radius = BALL * s;
    let to_eye = |m: V3| norm(sub(eye, m));
    // Where on the glass `p` is seen, across it and up it.
    let seen = |p: V3| -> Option<(f32, f32)> {
        let mut n = norm(add(norm(sub(p, heart)), to_eye(heart)));
        for _ in 0..3 {
            let m = add(heart, mul(n, radius));
            let both = add(norm(sub(p, m)), to_eye(m));
            if dot(both, both) < 1e-4 {
                return None;
            }
            n = norm(both);
        }
        (dot(n, az) < -0.25).then(|| (dot(n, ax) * BALL, dot(n, ay) * BALL))
    };
    let mut run: Vec<(f32, f32)> = Vec::with_capacity(24);
    let mut next: Vec<(f32, f32)> = Vec::with_capacity(24);
    for f in faces {
        // It's seen from the glass or it isn't.
        if dot(f.n, sub(f.pts[0], heart)) >= 0.0 {
            continue;
        }
        let four = f.pts.map(seen);
        let [Some(a), Some(b), Some(c), Some(d)] = four else { continue };
        run.clear();
        run.extend([a, b, c, d]);
        let off = |p: &(f32, f32)| p.0 * p.0 + p.1 * p.1 > LENS * LENS * 0.98;
        let across = run.iter().fold((f32::MAX, f32::MIN), |m, p| (m.0.min(p.0), m.1.max(p.0)));
        // Its corners are all off it, and it's no wider than to be all off it too.
        if run.iter().all(off) && across.1 - across.0 < LENS * 0.5 {
            continue;
        }
        if run.iter().any(off) {
            // Cut to the glass, a side at a time.
            const SIDES: usize = 32;
            for i in 0..SIDES {
                let (sn, c) = (i as f32 / SIDES as f32 * TAU).sin_cos();
                let off = |p: &(f32, f32)| p.0 * sn + p.1 * c - LENS * 0.992;
                if run.iter().all(|p| off(p) <= 0.0) {
                    continue;
                }
                next.clear();
                for k in 0..run.len() {
                    let (p, q) = (run[k], run[(k + 1) % run.len()]);
                    let (dp, dq) = (off(&p), off(&q));
                    if dp <= 0.0 {
                        next.push(p);
                    }
                    if (dp <= 0.0) != (dq <= 0.0) {
                        let k = dp / (dp - dq);
                        next.push((p.0 + (q.0 - p.0) * k, p.1 + (q.1 - p.1) * k));
                    }
                }
                std::mem::swap(&mut run, &mut next);
                if run.len() < 3 {
                    break;
                }
            }
            if run.len() < 3 {
                continue;
            }
        }
        let mid = mul(f.pts.iter().fold([0.0; 3], |a, p| add(a, *p)), 0.25);
        let far = { let d = sub(mid, heart); dot(d, d).sqrt() };
        // A hair off the glass, and the nearer it is the further off: from half a millimeter to three.
        let near = 0.0006 + 0.0024 / (1.0 + far);
        // What's less than a speck isn't there.
        let wide: f32 = (0..run.len()).map(|k| { let (p, q) = (run[k], run[(k + 1) % run.len()]); p.0 * q.1 - p.1 * q.0 }).sum();
        if wide.abs() < 6e-7 {
            continue;
        }
        let mut i = 1;
        while i + 1 < run.len() {
            out.push(Shown { pts: [run[0], run[i], run[i + 1], run[(i + 2).min(run.len() - 1)]], near, c: lit(f) });
            i += 2;
        }
    }
    out
}

/// One of his glasses (`x`, `lens`) with what's in it (`seen_in`), and its edge, for `Shot::moving` and somebody at `eye`: each color as `tint` has
/// it, and `behind`, what's to be seen where nothing is, by the way it is from the glass.
pub(super) fn on_glass(out: &mut Mesh, x: &Xf, eye: V3, shown: &[Shown], tint: impl Fn(Rgb) -> Rgb, behind: impl Fn(V3) -> Rgb, id: u16) {
    let edge = bulge(LENS * LENS);
    let heart = x.p([0.0, 0.0, BALL - edge]);
    let to_eye = |m: V3| norm(sub(eye, m));
    let at = |(u, v): (f32, f32), near: f32| x.p([u, v, bulge((u * u + v * v).min(LENS * LENS)) - edge - near]);
    // The glass itself first: what's far off.
    let (n, rings) = (36usize, 10usize);
    let ring = |r: usize, i: usize| { let (sn, c) = (i as f32 / n as f32 * TAU).sin_cos(); let r = LENS * r as f32 / rings as f32; (r * sn, r * c) };
    for r in 0..rings {
        for i in 0..n {
            let four = [ring(r, i), ring(r, i + 1), ring(r + 1, i + 1), ring(r + 1, i)];
            let p = at(((four[0].0 + four[2].0) / 2.0, (four[0].1 + four[2].1) / 2.0), 0.0);
            let face = norm(sub(p, heart));
            let e = to_eye(p);
            let d = sub(mul(face, 2.0 * dot(face, e)), e);
            let four = four.map(|q| at(q, 0.0004));
            if dot(e, face) > 0.0 {
                out.push(Face { pts: four, n: e, mat: color(behind(norm(d))).unlit(), obj: four, id });
            }
        }
    }
    // And its edge: ground to a bevel, bright above.
    let up = norm([x.m[1][0], x.m[1][1], 0.0]);
    for i in 0..n {
        let round = |k: usize, r: f32, back: f32| { let (sn, c) = (k as f32 / n as f32 * TAU).sin_cos(); x.p([r * sn, r * c, back]) };
        let (sn, c) = ((i as f32 + 0.5) / n as f32 * TAU).sin_cos();
        let four = [round(i, LENS * 0.985, -0.003), round(i + 1, LENS * 0.985, -0.003), round(i + 1, LENS * 1.055, 0.004), round(i, LENS * 1.055, 0.004)];
        let high = sn * up[0] + c * up[1];
        let bright = mix([52, 64, 60], [232, 246, 238], (high * 0.5 + 0.5).powi(3) + 0.25 * (-high).max(0.0).powi(6));
        out.push(Face { pts: four, n: to_eye(four[0]), mat: color(bright).unlit(), obj: four, id });
    }
    let n = to_eye(x.t);
    for s in shown {
        let pts = s.pts.map(|q| at(q, s.near));
        out.push(Face { pts, n, mat: color(tint(s.c)).unlit(), obj: pts, id });
    }
}
