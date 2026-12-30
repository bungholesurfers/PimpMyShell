//! One mouse, built for a pose (`Squeak`) at a level of detail: ellipsoids and capsules, as faces where it stands (each face's own space the
//! world's), smooth-shaded where it's big enough for it (solid's `Takes::Bent`), with what it has on or in its hands (`Prop`).
//!
//! Its own space is the people's: feet at y 0, facing -z, +x its left. 1.10 m to the top of its head, about 1.17 to its ears'.

use super::worn::{Joints, frame, worn};
use super::{Detail, Grip, Leg, Mouse, Prop, Squeak, face};
use pms_draw::solid::{Face, Mat, Mesh, Rgb, V3, add, color, cross, dot, mul, norm, sub, turn};

/// How much of a mouse is built: every part, smooth (`Hero`, over 150 pixels tall); fewer facets (`Mid`,
/// 50 to 150); a few facets a part, flat (`Low`); no legs (`Bean`, the crowd's rows behind the first); a body, a head, ears and
/// two arms (`Speck`, a set's floor rows); a flat card (`CutOut`, the risers).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Level {
    /// A head that fills the picture (over 240 tall), for those that ask for it.
    Face,
    Hero,
    Mid,
    Low,
    Bean,
    Speck,
    CutOut,
}

impl Level {
    /// The most a `Detail` is built to.
    pub(crate) fn of(d: Detail) -> Level {
        match d {
            Detail::Face => Level::Face,
            Detail::Hero => Level::Hero,
            Detail::Chorus => Level::Mid,
            Detail::Front => Level::Low,
            Detail::Crowd => Level::Bean,
            Detail::CutOut => Level::CutOut,
        }
    }

    /// As big as a mouse `px` pixels tall on the picture needs: finer than that is lost.
    pub(crate) fn for_height(px: f32) -> Level {
        if px > 240.0 {
            Level::Face
        } else if px > 150.0 {
            Level::Hero
        } else if px > 50.0 {
            Level::Mid
        } else if px > 15.0 {
            Level::Low
        } else if px > 5.0 {
            Level::Speck
        } else {
            Level::CutOut
        }
    }

    /// How many faces a mouse is at most at this level, without what it has.
    pub(super) const fn budget(self) -> usize {
        match self {
            Level::Face => 3500,
            Level::Hero => 510,
            Level::Mid => 235,
            Level::Low => 90,
            Level::Bean => 75,
            Level::Speck => 26,
            Level::CutOut => 8,
        }
    }

    fn smooth(self) -> bool {
        self <= Level::Mid
    }
}

/// The colors: the fur (a mouse's own, `Mouse::fur`), its snout's a touch lighter; the ears' fronts, the nose, the
/// hands and feet, the eyes and their glints, the mouth, the tail.
pub(crate) const FUR: Rgb = [134, 126, 122];
pub(super) const EAR: Rgb = [238, 184, 188];
pub(super) const NOSE: Rgb = [236, 140, 156];
pub(super) const PALE: Rgb = [246, 226, 218];
pub(super) const EYE: Rgb = [14, 12, 16];
pub(super) const GLINT: Rgb = [255, 255, 255];
pub(super) const MOUTH: Rgb = [70, 30, 40];
pub(super) const TAIL: Rgb = [226, 160, 164];
/// The props'.
pub(super) const BLACK: Rgb = [22, 22, 26];
pub(super) const LIME: Rgb = [150, 214, 44];
pub(crate) const RED_TIE: Rgb = [210, 30, 40];
const AMBER: Rgb = [222, 140, 40];
const NECK_WOOD: Rgb = [60, 40, 20];
const STRING: Rgb = [230, 220, 200];
pub(super) const HAZARD: Rgb = [250, 200, 40];
pub(super) const LAMP: Rgb = [255, 250, 200];
pub(super) const BRASS: Rgb = [196, 150, 64];
const FELT: Rgb = [140, 20, 36];
const READER: Rgb = [60, 220, 90];
const COAL: Rgb = [30, 30, 32];
const FAN: Rgb = [232, 220, 190];
const SCREEN: Rgb = [235, 245, 255];
const MUSTARD: Rgb = [196, 150, 64];
const NIGHTCAP: Rgb = [170, 190, 220];
const WHITE: Rgb = [240, 238, 232];
pub(super) const HANDLE: Rgb = [132, 92, 52];
pub(super) const STEEL: Rgb = [150, 152, 160];

/// The hats there are (straw, black, cream, red, white, a yellow slicker's), and the shirts, front and back.
pub(super) const HATS: [Rgb; 6] = [[236, 200, 128], [34, 28, 30], [243, 234, 214], [204, 44, 34], [252, 250, 244], [252, 190, 34]];
pub(super) const SHIRTS: [[Rgb; 2]; 4] = [[[246, 236, 216], [206, 42, 32]], [[252, 250, 244], [64, 158, 176]], [[252, 190, 34], [238, 160, 22]], [[28, 24, 30], [28, 24, 30]]];
pub(super) const LEATHER: Rgb = [122, 62, 32];

/// The rig's joints at rest: the waist the body turns about, the neck the head does, each shoulder (+x, its
/// left) and hip, and how long each bone is.
const WAIST: V3 = [0.0, 0.30, 0.0];
const NECK: V3 = [0.0, 0.64, 0.0];
pub(super) const SHOULDER: V3 = [0.22, 0.60, 0.0];
const HIP: V3 = [0.10, 0.20, 0.0];
const UPPER: f32 = 0.20;
const FORE: f32 = 0.19;
const THIGH: f32 = 0.09;
const SHIN: f32 = 0.08;
/// How far a hand reaches from its shoulder, at most: a little short of the arm's whole length, so its elbow's never straight.
const REACH: f32 = 0.385;

/// A mouse standing at rest at `at`, facing `facing` (knees a little bent, arms by its sides, ears up, a slight
/// forward bend), its fur the usual grey.
pub(crate) fn rest(at: V3, facing: f32) -> Squeak {
    let leg = Leg { swing: 0.10, splay: 0.06, knee: 0.25, tap: 0.0 };
    Squeak {
        at,
        facing,
        tip: 0.0,
        list: 0.0,
        hop: 0.0,
        squash: 1.0,
        bend: 0.05,
        sway: 0.0,
        twist: 0.0,
        nod: 0.0,
        yaw: 0.0,
        tilt: 0.0,
        ears: 0.0,
        jaw: 0.0,
        blink: 0.0,
        arms: [([0.07, -0.33, -0.05], [1.0, 0.0, 0.6]), ([-0.07, -0.33, -0.05], [-1.0, 0.0, 0.6])],
        grips: [Grip::Open; 2],
        legs: [leg; 2],
        tail: 0.0,
        scale: 1.0,
    }
}

/// `m`, built as its detail says (`Level::of`), smooth where that's fine enough.
pub(super) fn mouse(m: &Mouse) -> Mesh {
    built(m, Level::of(m.detail), true)
}

// --- Placing ------------------------------------------------------------------------------------------------------------------

/// Where a point goes: turned by `m` (its rows), then moved by `t`.
#[derive(Clone, Copy)]
pub(crate) struct Xf {
    pub m: [V3; 3],
    pub t: V3,
}

impl Xf {
    const ID: Xf = Xf { m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], t: [0.0; 3] };

    /// Turned about x, then y, then z (solid's `turn`), about `pivot`.
    pub fn about(pivot: V3, rot: V3) -> Xf {
        let cols = [turn([1.0, 0.0, 0.0], rot), turn([0.0, 1.0, 0.0], rot), turn([0.0, 0.0, 1.0], rot)];
        let m = [[cols[0][0], cols[1][0], cols[2][0]], [cols[0][1], cols[1][1], cols[2][1]], [cols[0][2], cols[1][2], cols[2][2]]];
        let x = Xf { m, t: [0.0; 3] };
        Xf { t: sub(pivot, x.v(pivot)), ..x }
    }

    pub fn scaled(s: V3) -> Xf {
        Xf { m: [[s[0], 0.0, 0.0], [0.0, s[1], 0.0], [0.0, 0.0, s[2]]], t: [0.0; 3] }
    }

    pub fn moved(t: V3) -> Xf {
        Xf { t, ..Xf::ID }
    }

    pub fn v(&self, v: V3) -> V3 {
        [dot(self.m[0], v), dot(self.m[1], v), dot(self.m[2], v)]
    }

    pub fn p(&self, p: V3) -> V3 {
        add(self.v(p), self.t)
    }

    /// This, then `after`.
    pub fn then(self, after: Xf) -> Xf {
        let col = |j: usize| after.v([self.m[0][j], self.m[1][j], self.m[2][j]]);
        let (a, b, c) = (col(0), col(1), col(2));
        Xf { m: [[a[0], b[0], c[0]], [a[1], b[1], c[1]], [a[2], b[2], c[2]]], t: after.p(self.t) }
    }
}

/// The most facets there are round anything.
const MOST_ROUND: usize = 12;

// --- Shapes -------------------------------------------------------------------------------------------------------------------

/// What a mouse is built into: its faces, where its parts go (`to`), and whether they're smooth.
pub(super) struct Build {
    pub out: Mesh,
    smooth: bool,
}

impl Build {
    /// A face of `pts` (placed already), facing away from `inside`, of `mat`; a triangle's last two corners the same.
    pub fn face(&mut self, pts: [V3; 4], inside: V3, mat: Mat) {
        let mut n = cross(sub(pts[1], pts[0]), sub(pts[2], pts[0]));
        if dot(n, n) < 1e-14 {
            n = cross(sub(pts[2], pts[0]), sub(pts[3], pts[0]));
        }
        if dot(n, n) < 1e-14 {
            return;
        }
        let mut n = norm(n);
        let mid = mul(add(add(pts[0], pts[1]), add(pts[2], pts[3])), 0.25);
        if dot(n, sub(mid, inside)) < 0.0 {
            n = mul(n, -1.0);
        }
        self.out.push(Face { pts, n, mat, obj: pts, id: 0 });
    }

    /// The material a smooth part's facets take, `around` facets round it and `along` from end to end over half a turn.
    pub fn round(&self, c: Rgb, around: usize, along: usize) -> Mat {
        let m = color(c);
        if !self.smooth {
            return m;
        }
        let k = |n: usize| 2.0 * (std::f32::consts::PI / n.max(2) as f32).tan();
        m.bent([k(around), k(2 * along)])
    }

    /// An ellipsoid about `c` (its own space), its radii `r`, `around` facets round its y and `bands` from its foot to its top
    /// (the end ones triangles), placed by `x`.
    #[allow(clippy::too_many_arguments)]
    fn ellipsoid(&mut self, x: &Xf, c: V3, r: V3, around: usize, bands: usize, col: Rgb) {
        let mat = self.round(col, around, bands);
        // A ring of corners at a time, each worked out once: it's most of what a crowd costs.
        let turns: [(f32, f32); MOST_ROUND] = std::array::from_fn(|j| if j < around { (std::f32::consts::TAU * j as f32 / around as f32).sin_cos() } else { (0.0, 0.0) });
        let ring = |i: usize| -> [V3; MOST_ROUND] {
            let (up, wide) = (std::f32::consts::PI * i as f32 / bands as f32 - std::f32::consts::FRAC_PI_2).sin_cos();
            std::array::from_fn(|j| if j < around { x.p([c[0] + r[0] * wide * turns[j].0, c[1] + r[1] * up, c[2] - r[2] * wide * turns[j].1]) } else { [0.0; 3] })
        };
        let mid = x.p(c);
        let mut next = ring(0);
        for i in 0..bands {
            let low = std::mem::replace(&mut next, ring(i + 1));
            for j in 0..around {
                let k = if j + 1 == around { 0 } else { j + 1 };
                let (p0, p1, p2, p3) = (low[j], low[k], next[k], next[j]);
                let pts = if i == 0 { [p0, p3, p2, p2] } else if i + 1 == bands { [p0, p1, p2, p2] } else { [p0, p1, p2, p3] };
                // A triangle at the foot: its u runs round from its first corner, as a band's does.
                let pts = if i == 0 { [p3, p2, p0, p0] } else { pts };
                self.face(pts, mid, mat);
            }
        }
    }

    /// A tube from `a` to `b` (placed already), `sides` round and `segs` along, radius `ra` at `a` to `rb` at `b`, its ends open
    /// (they're inside what they join); `swell`: its middle as much fatter, a sausage's.
    #[allow(clippy::too_many_arguments)]
    fn tube(&mut self, a: V3, b: V3, ra: f32, rb: f32, sides: usize, segs: usize, swell: f32, col: Rgb) {
        let along = sub(b, a);
        let long = dot(along, along).sqrt();
        if long < 1e-5 {
            return;
        }
        let d = mul(along, 1.0 / long);
        let mut s = cross(d, [0.0, 0.0, 1.0]);
        if dot(s, s) < 1e-6 {
            s = cross(d, [1.0, 0.0, 0.0]);
        }
        let s = norm(s);
        let t = cross(d, s);
        let mat = self.round(col, sides, segs.max(1) * 3);
        let turns: [(f32, f32); MOST_ROUND] = std::array::from_fn(|j| if j < sides { (std::f32::consts::TAU * (j as f32 + 0.5) / sides as f32).sin_cos() } else { (0.0, 0.0) });
        let ring = |k: usize| {
            let f = k as f32 / segs as f32;
            let r = (ra + (rb - ra) * f) * (1.0 + swell * (std::f32::consts::PI * f).sin());
            let mid = add(a, mul(d, long * f));
            std::array::from_fn::<V3, MOST_ROUND, _>(|j| if j < sides { add(mid, add(mul(s, r * turns[j].1), mul(t, r * turns[j].0))) } else { [0.0; 3] })
        };
        let mut next = ring(0);
        for k in 0..segs {
            let r0 = std::mem::replace(&mut next, ring(k + 1));
            let r1 = &next;
            let inside = add(a, mul(d, long * (k as f32 + 0.5) / segs as f32));
            for j in 0..sides {
                let jn = (j + 1) % sides;
                self.face([r0[j], r0[jn], r1[jn], r1[j]], inside, mat);
            }
        }
    }

    /// A cone from a ring at `a` (radius `r`) to a point at `b`: `sides` round, `segs` along (the last triangles).
    fn cone(&mut self, a: V3, b: V3, r: f32, sides: usize, segs: usize, col: Rgb) {
        let d = norm(sub(b, a));
        let mut s = cross(d, [0.0, 1.0, 0.0]);
        if dot(s, s) < 1e-6 {
            s = cross(d, [1.0, 0.0, 0.0]);
        }
        let s = norm(s);
        let t = cross(d, s);
        let mat = self.round(col, sides, segs * 2);
        let ring = |k: usize| {
            let f = k as f32 / segs as f32;
            // Rounded toward its tip, as a snout is.
            let rr = r * (1.0 - f * f).max(0.0).sqrt() * (1.0 - 0.3 * f);
            let mid = add(a, mul(sub(b, a), f));
            (0..sides).map(|j| {
                let ang = std::f32::consts::TAU * j as f32 / sides as f32;
                add(mid, add(mul(s, rr * ang.cos()), mul(t, rr * ang.sin())))
            }).collect::<Vec<V3>>()
        };
        let inside = add(a, mul(sub(a, b), 0.5));
        for k in 0..segs {
            let (r0, r1) = (ring(k), ring(k + 1));
            for j in 0..sides {
                let jn = (j + 1) % sides;
                if k + 1 == segs {
                    self.face([r0[j], r0[jn], b, b], inside, mat);
                } else {
                    self.face([r0[j], r0[jn], r1[jn], r1[j]], inside, mat);
                }
            }
        }
    }

    /// A box from `a` to `b` (placed already), `w` across and `d` deep, its sides only (`caps`: and its ends): a limb far off.
    fn beam(&mut self, a: V3, b: V3, w: f32, d: f32, caps: bool, mat: Mat) {
        let along = norm(sub(b, a));
        let mut s = cross(along, [0.0, 0.0, 1.0]);
        if dot(s, s) < 1e-6 {
            s = cross(along, [1.0, 0.0, 0.0]);
        }
        let s = norm(s);
        let t = cross(s, along);
        let (s, t) = (mul(s, w / 2.0), mul(t, d / 2.0));
        let ring = |p: V3| [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(i, j): (f32, f32)| add(add(p, mul(s, i)), mul(t, j)));
        let (ea, eb) = (ring(a), ring(b));
        let mid = mul(add(a, b), 0.5);
        for k in 0..4 {
            self.face([ea[k], ea[(k + 1) % 4], eb[(k + 1) % 4], eb[k]], mid, mat);
        }
        if caps {
            self.face(ea, mid, mat);
            self.face(eb, mid, mat);
        }
    }

    /// A flat shape of `pts` (placed already, convex, in order round it), in fours, facing away from `inside`.
    fn flat(&mut self, pts: &[V3], inside: V3, mat: Mat) {
        let mut i = 1;
        while i + 1 < pts.len() {
            let d = if i + 2 < pts.len() { pts[i + 2] } else { pts[i + 1] };
            self.face([pts[0], pts[i], pts[i + 1], d], inside, mat);
            i += 2;
        }
    }

    /// A shape stood up from its outline (in its own x and y, convex) from `z0` to `z1`, placed by `x`: its two ends and sides.
    fn prism(&mut self, x: &Xf, outline: &[(f32, f32)], z0: f32, z1: f32, ends: Mat, side: Mat) {
        let n = outline.len() as f32;
        let (cx, cy) = (outline.iter().map(|p| p.0).sum::<f32>() / n, outline.iter().map(|p| p.1).sum::<f32>() / n);
        let mid = x.p([cx, cy, (z0 + z1) / 2.0]);
        let at = |z: f32| outline.iter().map(|(px, py)| x.p([*px, *py, z])).collect::<Vec<V3>>();
        let (a, b) = (at(z0), at(z1));
        self.flat(&a, mid, ends);
        self.flat(&b, mid, ends);
        for i in 0..outline.len() {
            let j = (i + 1) % outline.len();
            self.face([a[i], a[j], b[j], b[i]], mid, side);
        }
    }

    /// A pyramid of `sides` faces from a ring round `c` (radius `r`, square to `up`) to a point `up` from it: a far snout, a
    /// mitten, a foot.
    fn pyramid(&mut self, c: V3, up: V3, r: f32, sides: usize, col: Rgb) {
        let d = norm(up);
        let mut s = cross(d, [0.0, 1.0, 0.0]);
        if dot(s, s) < 1e-6 {
            s = cross(d, [1.0, 0.0, 0.0]);
        }
        let s = norm(s);
        let t = cross(d, s);
        let tip = add(c, up);
        let ring: Vec<V3> = (0..sides).map(|j| {
            let a = std::f32::consts::TAU * j as f32 / sides as f32;
            add(c, add(mul(s, r * a.cos()), mul(t, r * a.sin())))
        }).collect();
        for j in 0..sides {
            self.face([ring[j], ring[(j + 1) % sides], tip, tip], c, color(col));
        }
    }
}

/// A unit-ish way in a ring of `n` round a circle, for an outline: `r` across, starting at the top.
pub(super) fn polygon(n: usize, rx: f32, ry: f32) -> Vec<(f32, f32)> {
    (0..n).map(|i| {
        let a = std::f32::consts::TAU * i as f32 / n as f32;
        (rx * a.sin(), ry * a.cos())
    }).collect()
}

// --- The mouse ----------------------------------------------------------------------------------------------------------------

/// The color of its sleeves, if it has a shirt on: a shirt's back's.
pub(super) fn sleeve(m: &Mouse) -> Option<Rgb> {
    m.props.iter().find_map(|p| match p {
        Prop::Shirt(n) => Some(SHIRTS[usize::from(*n) % SHIRTS.len()][1]),
        Prop::Printed(_) => Some(super::print::CLOTH),
        _ => None,
    })
}

/// Where its elbow is for its hand at `hand` from its shoulder (held to `REACH`), bending toward `pole`: two bones, `UPPER` and
/// `FORE` long (arms by IK). Both from the shoulder.
pub(super) fn elbow(hand: V3, pole: V3) -> (V3, V3) {
    let d0 = dot(hand, hand).sqrt();
    let dir = if d0 > 1e-5 { mul(hand, 1.0 / d0) } else { [0.0, -1.0, 0.0] };
    let d = d0.clamp(0.02, REACH);
    let a = (UPPER * UPPER - FORE * FORE + d * d) / (2.0 * d);
    let h = (UPPER * UPPER - a * a).max(0.0).sqrt();
    let mut side = sub(pole, mul(dir, dot(pole, dir)));
    if dot(side, side) < 1e-8 {
        side = sub([0.0, 0.0, 1.0], mul(dir, dir[2]));
    }
    let side = norm(side);
    (add(mul(dir, a), mul(side, h)), mul(dir, d))
}

/// A leg's knee and ankle from its hip, as `leg` swings it (forward toward -z), splays it (`out`: which way's out, +1 or -1 on
/// x) and bends its knee.
fn leg_at(hip: V3, leg: &Leg, out: f32) -> (V3, V3) {
    let splay = leg.splay * out;
    let thigh = turn([0.0, -1.0, 0.0], [leg.swing, 0.0, splay]);
    let shin = turn([0.0, -1.0, 0.0], [leg.swing - leg.knee, 0.0, splay]);
    let knee = add(hip, mul(thigh, THIGH));
    (knee, add(knee, mul(shin, SHIN)))
}

/// A mouse's legs in this pose, each from hip to knee to ankle in the space it stands in, and where everything else of it is; built at `level`: one
/// with legs has its lower foot on the floor.
pub(super) fn joints_at(q: &Squeak, level: Level) -> ([(V3, V3, V3); 2], Joints) {
    let legs: [(V3, V3, V3); 2] = std::array::from_fn(|s| {
        let out = if s == 0 { 1.0 } else { -1.0 };
        let hip = [HIP[0] * out, HIP[1], HIP[2]];
        let (knee, ankle) = leg_at(hip, &q.legs[s], out);
        (hip, knee, ankle)
    });
    let lift = if level <= Level::Low { -legs.iter().map(|l| l.2[1] - 0.045).fold(f32::MAX, f32::min) } else { 0.0 } + q.hop;
    let squash = q.squash.max(0.3);
    let wide = 1.0 / squash.sqrt();
    let s = q.scale.max(0.05);
    let root = Xf::moved([0.0, lift, 0.0])
        .then(Xf::scaled([wide * s, squash * s, wide * s]))
        .then(Xf::about([0.0; 3], [q.tip, 0.0, q.list]))
        .then(Xf::about([0.0; 3], [0.0, q.facing, 0.0]))
        .then(Xf::moved(q.at));
    let torso = Xf::about(WAIST, [-q.bend, q.twist, q.sway]).then(root);
    let head = Xf::about(NECK, [-q.nod, q.yaw, q.tilt]).then(torso);
    let arms: [[V3; 3]; 2] = std::array::from_fn(|side| {
        let shoulder = [if side == 0 { SHOULDER[0] } else { -SHOULDER[0] }, SHOULDER[1], SHOULDER[2]];
        let (el, wr) = elbow(q.arms[side].0, q.arms[side].1);
        [torso.p(shoulder), torso.p(add(shoulder, el)), torso.p(add(shoulder, wr))]
    });
    let hands = arms.map(|[_, el, wr]| {
        let fore = norm(sub(wr, el));
        frame(add(wr, mul(fore, 0.04 * s)), fore, norm(torso.v(if dot(norm(torso.v([0.0, 1.0, 0.0])), fore).abs() > 0.95 { [0.0, 0.0, -1.0] } else { [0.0, 1.0, 0.0] })), s)
    });
    (legs, Joints { root, torso, head, arms, hands, s })
}

/// Faces of `m` at `level`, smooth if `smooth` and the level's fine enough: where it stands, in the world.
#[allow(clippy::needless_range_loop)]
pub(crate) fn built(m: &Mouse, level: Level, smooth: bool) -> Mesh {
    let q = &m.pose;
    let fur = m.fur;
    let mut b = Build { out: Vec::with_capacity(level.budget() + 64), smooth: smooth && level.smooth() };
    let (legs, Joints { root, torso, head, arms, s, .. }) = joints_at(q, level);
    if level == Level::CutOut {
        cut_out(&mut b, &root, fur);
        return b.out;
    }
    if level == Level::Face {
        face::face(&mut b, m, &legs, &root, &torso, &head, s);
        return b.out;
    }
    let (around, bands) = match level {
        Level::Hero => (12, 6),
        Level::Mid => (8, 4),
        Level::Low | Level::Bean => (6, 3),
        _ => (4, 2),
    };
    // The body, and on it the chest.
    b.ellipsoid(&torso, [0.0, 0.40, 0.0], [0.27, 0.245, 0.235], around, bands, fur);
    match level {
        Level::Hero => b.ellipsoid(&torso, [0.0, 0.55, -0.03], [0.2, 0.12, 0.18], 8, 3, fur),
        Level::Mid => b.ellipsoid(&torso, [0.0, 0.55, -0.03], [0.2, 0.12, 0.18], 6, 3, fur),
        _ => {}
    }
    // The head, its snout, nose, eyes and mouth.
    b.ellipsoid(&head, [0.0, 0.80, -0.01], [0.20, 0.17, 0.18], around, bands, fur);
    let snout = pms_draw::solid::shade(fur, 1.06);
    let (base, tip) = (head.p([0.0, 0.77, -0.15]), head.p([0.0, 0.74, -0.33]));
    match level {
        Level::Hero => b.cone(base, tip, 0.09, 8, 3, snout),
        Level::Mid => b.cone(base, tip, 0.09, 6, 2, snout),
        Level::Low | Level::Bean => b.pyramid(base, sub(tip, base), 0.08, 4, snout),
        _ => {}
    }
    let nose = [0.0, 0.74, -0.35];
    match level {
        Level::Hero => b.ellipsoid(&head, nose, [0.035; 3], 6, 3, NOSE),
        Level::Mid => b.ellipsoid(&head, nose, [0.035; 3], 4, 2, NOSE),
        Level::Low | Level::Bean => {
            let c = head.p(nose);
            let (r, u) = (head.v([0.04, 0.0, 0.0]), head.v([0.0, 0.04, 0.0]));
            b.face([sub(sub(c, r), u), sub(add(c, r), u), add(add(c, r), u), add(sub(c, r), u)], head.p([0.0, 0.74, -0.2]), color(NOSE));
        }
        _ => {}
    }
    let open = (1.0 - q.blink).clamp(0.05, 1.0);
    for side in [1.0f32, -1.0] {
        let c = [0.085 * side, 0.86, -0.15];
        match level {
            Level::Hero => {
                b.ellipsoid(&head, c, [0.025, 0.025 * open, 0.025], 6, 3, EYE);
                if q.blink < 0.5 {
                    // The glint, up and in, unlit.
                    let g = head.p([c[0] - 0.006 * side, c[1] + 0.009 * open, c[2] - 0.024]);
                    let (r, u) = (head.v([0.005, 0.0, 0.0]), head.v([0.0, 0.005, 0.0]));
                    b.face([sub(sub(g, r), u), sub(add(g, r), u), add(add(g, r), u), add(sub(g, r), u)], head.p([0.0, 0.8, 0.0]), color(GLINT).unlit());
                }
            }
            Level::Mid | Level::Low | Level::Bean => {
                let g = head.p([c[0], c[1], c[2] - 0.02]);
                let (r, u) = (head.v([0.025, 0.0, -0.004 * side]), head.v([0.0, 0.03 * open, 0.0]));
                b.face([sub(sub(g, r), u), sub(add(g, r), u), add(add(g, r), u), add(sub(g, r), u)], head.p([0.0, 0.8, 0.0]), color(EYE));
            }
            _ => {}
        }
    }
    if q.jaw > 0.05 && level <= Level::Mid {
        // The mouth: a dark wedge under the snout, open as far as its jaw.
        let (l, r) = (head.p([-0.03, 0.70, -0.24]), head.p([0.03, 0.70, -0.24]));
        let low = head.p([0.0, 0.70 - 0.05 * q.jaw, -0.21]);
        b.face([l, r, low, low], head.p([0.0, 0.75, -0.1]), color(MOUTH));
        b.face([l, low, r, r], head.p([0.0, 0.75, -0.1]), color(MOUTH));
    }
    // The ears: discs about their bases, pricked up (`ears` 1) or drooped back and down (-1), pink in front.
    for side in [1.0f32, -1.0] {
        let e = q.ears.clamp(-1.0, 1.0);
        let base = [0.11 * side, 0.90, 0.01];
        let (back, out) = if e < 0.0 { (-0.6 * e, -0.5 * e) } else { (-0.15 * e, -0.15 * e) };
        let ear = Xf::about(base, [back, 0.0, -out * side]).then(head);
        let c = [0.15 * side, 0.985, 0.01];
        match level {
            Level::Hero | Level::Mid => {
                let (n, k, disc) = if level <= Level::Hero { (8, 3, 6) } else { (6, 2, 4) };
                b.ellipsoid(&ear, c, [0.115, 0.115, 0.015], n, k, fur);
                let mid = ear.p([c[0], c[1], c[2] + 0.05]);
                let ring: Vec<V3> = (0..disc).map(|j| {
                    let a = std::f32::consts::TAU * j as f32 / disc as f32;
                    ear.p([c[0] + 0.088 * a.sin(), c[1] + 0.088 * a.cos(), c[2] - 0.017])
                }).collect();
                let centre = ear.p([c[0], c[1], c[2] - 0.0175]);
                for j in 0..disc {
                    b.face([ring[j], ring[(j + 1) % disc], centre, centre], mid, color(EAR));
                }
            }
            Level::Low | Level::Bean => {
                let hex: Vec<V3> = (0..6).map(|j| {
                    let a = std::f32::consts::TAU * j as f32 / 6.0;
                    ear.p([c[0] + 0.11 * a.sin(), c[1] + 0.11 * a.cos(), c[2] - 0.005])
                }).collect();
                b.flat(&hex, ear.p([c[0], c[1], c[2] + 0.05]), color(EAR));
                let back: Vec<V3> = [0, 2, 4].iter().map(|j| {
                    let a = std::f32::consts::TAU * *j as f32 / 6.0;
                    ear.p([c[0] + 0.11 * a.sin(), c[1] + 0.11 * a.cos(), c[2] + 0.005])
                }).collect();
                b.face([back[0], back[1], back[2], back[2]], ear.p([c[0], c[1], c[2] - 0.05]), color(fur));
            }
            _ => {
                let (r, u) = (ear.v([0.1, 0.0, 0.0]), ear.v([0.0, 0.1, 0.0]));
                let cc = ear.p(c);
                b.face([sub(cc, u), add(cc, r), add(cc, u), sub(cc, r)], ear.p([c[0], c[1], c[2] + 0.05]), color(EAR));
            }
        }
    }
    // A shirt has sleeves.
    let sleeve = sleeve(m).unwrap_or(fur);
    // The arms: two bones each, by their hands' targets.
    let mut hands = [([0.0; 3], [0.0, -1.0, 0.0]); 2];
    for side in 0..2 {
        let sx = if side == 0 { 1.0 } else { -1.0 };
        let [sh, el, wr] = arms[side];
        let fore = norm(sub(wr, el));
        hands[side] = (wr, fore);
        match level {
            Level::Hero => {
                b.tube(sh, el, 0.05, 0.047, 6, 2, 0.08, sleeve);
                b.tube(el, wr, 0.047, 0.043, 6, 2, 0.08, fur);
            }
            Level::Mid => {
                b.tube(sh, el, 0.05, 0.047, 4, 2, 0.08, sleeve);
                b.tube(el, wr, 0.047, 0.043, 4, 2, 0.08, fur);
            }
            Level::Low | Level::Bean => {
                b.beam(sh, el, 0.09, 0.09, false, color(sleeve));
                b.beam(el, wr, 0.08, 0.08, false, color(fur));
            }
            _ => b.beam(sh, wr, 0.09, 0.09, false, color(sleeve)),
        }
        // The hand, a mitten, as it grips.
        let c = add(wr, mul(fore, 0.04 * s));
        let grip = q.grips[side];
        hand(&mut b, level, c, fore, grip, sx, &torso, s);
    }
    below(&mut b, m, level, &legs, &root, &torso, s);
    for p in &m.props {
        match p {
            Prop::Worn(w) => worn(&mut b, m, level, *w),
            _ => prop(&mut b, *p, level, fur, &root, &torso, &head, &hands, s),
        }
    }
    b.out
}

/// What's below a mouse's waist: its legs from hip to knee to ankle (`legs`), its feet or its boots, and its tail.
fn below(b: &mut Build, m: &Mouse, level: Level, legs: &[(V3, V3, V3); 2], root: &Xf, torso: &Xf, s: f32) {
    let (q, fur) = (&m.pose, m.fur);
    let boots = m.props.contains(&Prop::Boots);
    // The legs and feet.
    if level <= Level::Low {
        for (side, (hip, knee, ankle)) in legs.iter().enumerate() {
            let sx = if side == 0 { 1.0 } else { -1.0 };
            let (h, k, a) = (root.p(*hip), root.p(*knee), root.p(*ankle));
            match level {
                Level::Hero => {
                    b.tube(h, k, 0.06, 0.057, 6, 2, 0.05, fur);
                    b.tube(k, a, 0.057, 0.05, 6, 2, 0.05, fur);
                }
                Level::Mid => {
                    b.tube(h, k, 0.06, 0.057, 4, 2, 0.05, fur);
                    b.tube(k, a, 0.057, 0.05, 4, 2, 0.05, fur);
                }
                _ => b.beam(h, a, 0.1, 0.1, false, color(if boots { LEATHER } else { fur })),
            }
            let foot = Xf::about([0.0; 3], [-q.legs[side].tap, -0.26 * sx, 0.0]).then(Xf::moved(add(*ankle, [0.0, -0.02, -0.04]))).then(*root);
            if boots && level <= Level::Mid {
                // A shaft wide at the top, a foot with a toe to it, and a heel.
                b.tube(add(k, mul(sub(h, k), 0.35)), a, 0.082, 0.062, if level <= Level::Hero { 8 } else { 6 }, 1, 0.0, LEATHER);
                b.ellipsoid(&foot, [0.0, 0.012, -0.02], [0.062, 0.048, 0.135], 8, 3, LEATHER);
                b.beam(foot.p([0.0, 0.02, 0.055]), foot.p([0.0, -0.024, 0.055]), 0.075 * s, 0.05 * s, true, color(pms_draw::solid::shade(LEATHER, 0.55)));
                continue;
            }
            match level {
                _ if boots => b.pyramid(foot.p([0.0, -0.02, -0.02]), foot.v([0.0, 0.10, 0.0]), 0.115, 4, LEATHER),
                Level::Hero => b.ellipsoid(&foot, [0.0; 3], [0.06, 0.025, 0.10], 6, 3, PALE),
                Level::Mid => b.ellipsoid(&foot, [0.0; 3], [0.06, 0.025, 0.10], 4, 2, PALE),
                _ => b.pyramid(foot.p([0.0, -0.02, 0.0]), foot.v([0.0, 0.05, 0.0]), 0.08, 4, PALE),
            }
        }
    }
    // The tail: four capsules, back, down and up, swaying.
    if level <= Level::Hero {
        let mut at = torso.p([0.0, 0.28, 0.22]);
        let ways = [[0.0, -0.4, 1.0], [0.0, -1.0, 0.6], [0.0, -0.2, 1.0], [0.0, 0.8, 0.6]];
        for (k, w) in ways.iter().enumerate() {
            let sway = q.tail * (0.3 + 0.25 * k as f32);
            let w = norm(torso.v(turn(*w, [0.0, sway, 0.0])));
            let next = add(at, mul(w, 0.12 * s));
            b.tube(at, next, 0.02, 0.018, 4, 1, 0.0, TAIL);
            at = next;
        }
    }
}

/// A hand at `c`, its forearm along `fore`: a mitten as `grip` has it (+1 or -1 `sx`, its side).
#[allow(clippy::too_many_arguments)]
fn hand(b: &mut Build, level: Level, c: V3, fore: V3, grip: Grip, sx: f32, torso: &Xf, s: f32) {
    // Its own space: z along the forearm, y up as near as that lets it.
    let mut up = torso.v([0.0, 1.0, 0.0]);
    if dot(up, fore).abs() > 0.95 {
        up = torso.v([0.0, 0.0, -1.0]);
    }
    let x = norm(cross(up, fore));
    let y = cross(fore, x);
    let (rx, ry, rz) = match grip {
        Grip::Fist => (0.042, 0.038, 0.045),
        Grip::Palm(_) => (0.05, 0.022, 0.058),
        _ => (0.045, 0.035, 0.055),
    };
    let to = |p: V3| add(c, mul(add(add(mul(x, p[0]), mul(y, p[1])), mul(fore, p[2])), s));
    let xf = Xf { m: [[x[0] * s, y[0] * s, fore[0] * s], [x[1] * s, y[1] * s, fore[1] * s], [x[2] * s, y[2] * s, fore[2] * s]], t: c };
    match level {
        Level::Hero => {
            b.ellipsoid(&xf, [0.0; 3], [rx, ry, rz], 6, 3, PALE);
            let mat = color(PALE);
            let (thumb, pinky) = match grip {
                Grip::Call => (true, true),
                Grip::Fist => (false, false),
                _ => (true, false),
            };
            if thumb {
                // The thumb: a wedge on the hand's inner side.
                let (a, t, w) = (to([-0.035 * sx, 0.01, 0.0]), to([-0.07 * sx, 0.02, 0.03]), to([-0.035 * sx, -0.01, 0.02]));
                b.face([a, t, w, w], c, mat);
                b.face([a, w, t, t], c, mat);
            }
            if pinky {
                let (a, t, w) = (to([0.035 * sx, 0.0, 0.02]), to([0.065 * sx, -0.01, 0.06]), to([0.03 * sx, -0.015, 0.035]));
                b.face([a, t, w, w], c, mat);
                b.face([a, w, t, t], c, mat);
            } else if grip == Grip::Point {
                b.tube(to([0.0, 0.0, 0.04]), to([0.0, 0.0, 0.11]), 0.013, 0.011, 4, 1, 0.0, PALE);
            }
        }
        Level::Mid => b.ellipsoid(&xf, [0.0; 3], [rx, ry, rz], 4, 2, PALE),
        Level::Low | Level::Bean => {
            // A diamond of four faces.
            let (f, l, r, u) = (to([0.0, 0.0, 0.07]), to([-0.045, 0.0, 0.0]), to([0.045, 0.0, 0.0]), to([0.0, 0.04, 0.0]));
            let back = to([0.0, 0.0, -0.03]);
            for (p, q2) in [(l, u), (u, r)] {
                b.face([back, p, f, f], to([0.0, -0.03, 0.0]), color(PALE));
                b.face([p, q2, f, f], to([0.0, -0.03, 0.0]), color(PALE));
            }
        }
        _ => {}
    }
}

/// A cut-out of a mouse in the crowd: one flat card where it stands, facing the way it faces, head and ears up, arms raised.
fn cut_out(b: &mut Build, root: &Xf, fur: Rgb) {
    let mat = color(fur);
    let back = root.p([0.0, 0.6, 0.3]);
    let card = |x: f32, y: f32| root.p([x, y, 0.0]);
    // The body.
    b.face([card(-0.25, 0.05), card(0.25, 0.05), card(0.2, 0.62), card(-0.2, 0.62)], back, mat);
    // The head, an octagon in three.
    let oct: Vec<V3> = (0..8).map(|i| {
        let a = std::f32::consts::TAU * (i as f32 + 0.5) / 8.0;
        card(0.2 * a.sin(), 0.8 + 0.17 * a.cos())
    }).collect();
    b.flat(&oct, back, mat);
    // The ears, and the arms raised.
    for s in [-1.0f32, 1.0] {
        b.face([card(0.08 * s, 0.94), card(0.16 * s, 1.08), card(0.27 * s, 1.0), card(0.2 * s, 0.88)], back, mat);
        b.face([card(0.17 * s, 0.5), card(0.24 * s, 0.56), card(0.34 * s, 0.95), card(0.28 * s, 0.97)], back, mat);
    }
}

/// What a mouse has, built onto it: its hands at `hands` (where, and the way its forearm runs; left, right).
#[allow(clippy::too_many_arguments)]
pub(super) fn prop(b: &mut Build, p: Prop, level: Level, fur: Rgb, root: &Xf, torso: &Xf, head: &Xf, hands: &[(V3, V3); 2], s: f32) {
    if level >= Level::Speck && !matches!(p, Prop::HardHat | Prop::TopHat(_) | Prop::HatHeld | Prop::Stetson(_) | Prop::FlatCap(_)) {
        return;
    }
    let fine = level <= Level::Mid;
    let black = color(BLACK);
    let (right, rfore) = hands[1];
    match p {
        Prop::Mic => {
            // A black stick from its fist, the ball up toward its mouth.
            let foot = add(right, mul(rfore, 0.02 * s));
            let top = add(foot, mul(norm(add(rfore, torso.v([0.0, 1.0, 0.0]))), 0.18 * s));
            b.beam(foot, top, 0.03 * s, 0.03 * s, true, black);
            let ball = Xf { m: Xf::scaled([s; 3]).m, t: top };
            if fine {
                b.ellipsoid(&ball, [0.0; 3], [0.028; 3], 6, 3, BLACK);
            } else {
                b.pyramid(top, mul(torso.v([0.0, 1.0, 0.0]), 0.05 * s), 0.03 * s, 4, BLACK);
            }
        }
        Prop::Baton => {
            let foot = add(right, mul(rfore, 0.03 * s));
            b.beam(foot, add(foot, mul(rfore, 0.38 * s)), 0.012 * s, 0.012 * s, true, color(WHITE));
        }
        Prop::Bass => bass(b, root, fine),
        Prop::Headphones => {
            // A band over its head, ear to ear, and the cups on its head's sides, lime-rimmed.
            let pts: Vec<V3> = (0..6).map(|i| {
                let a = std::f32::consts::PI * i as f32 / 5.0;
                head.p([-0.2 * a.cos(), 0.82 + 0.19 * a.sin(), 0.02])
            }).collect();
            for w in pts.windows(2) {
                b.beam(w[0], w[1], 0.03 * s, 0.02 * s, false, black);
            }
            for side in [-1.0f32, 1.0] {
                let cup = Xf::about([0.0; 3], [0.0, std::f32::consts::FRAC_PI_2, 0.0]).then(Xf::moved([0.2 * side, 0.8, 0.02])).then(*head);
                let n = if fine { 8 } else { 4 };
                b.prism(&cup, &polygon(n, 0.06, 0.06), -0.03 * side, 0.03 * side, black, black);
                if fine {
                    b.prism(&cup, &polygon(4, 0.065, 0.065), -0.032 * side, -0.026 * side, color(LIME), color(LIME));
                }
            }
        }
        Prop::HardHat => {
            let top = Xf::moved([0.0, 0.92, -0.01]).then(*head);
            b.ellipsoid(&top, [0.0; 3], [0.21, 0.12, 0.2], 6, 2, HAZARD);
            // Its lamp, lit, on the front.
            let c = head.p([0.0, 0.98, -0.2]);
            let (r, u) = (head.v([0.035, 0.0, 0.0]), head.v([0.0, 0.035, 0.0]));
            b.face([sub(sub(c, r), u), sub(add(c, r), u), add(add(c, r), u), add(sub(c, r), u)], head.p([0.0, 0.95, 0.0]), color(LAMP).unlit());
        }
        Prop::BowTie => {
            let c = torso.p([0.0, 0.63, -0.2]);
            let (r, u) = (torso.v([0.06, 0.0, 0.0]), torso.v([0.0, 0.03, 0.0]));
            let behind = torso.p([0.0, 0.6, 0.0]);
            b.face([c, sub(add(c, r), u), add(add(c, r), u), add(add(c, r), u)], behind, color(RED_TIE));
            b.face([c, add(sub(c, r), u), sub(sub(c, r), u), sub(sub(c, r), u)], behind, color(RED_TIE));
        }
        Prop::TopHat(_) | Prop::HatHeld => {
            // Its crown's up on a head, and down in a hand.
            let flat = |up: f32| Xf::about([0.0; 3], [up * std::f32::consts::FRAC_PI_2, 0.0, 0.0]);
            let hat = if let Prop::TopHat(off) = p {
                let up = f32::from(off) / 100.0;
                flat(1.0).then(Xf::about([0.0; 3], [up * 2.5, 0.0, up])).then(Xf::moved([0.0, 0.95 + up, -0.01])).then(*head)
            } else {
                // As its hand has it: the rest of it's to its left.
                let turned = Xf { t: [0.0; 3], ..*torso };
                flat(-1.0).then(turned).then(Xf::moved(add(hands[1].0, torso.v([0.2 * s, 0.0, 0.0]))))
            };
            let n = if fine { 8 } else { 4 };
            b.prism(&hat, &polygon(n, 0.12, 0.12), 0.0, -0.2, black, black);
            b.prism(&hat, &polygon(n, 0.2, 0.2), 0.0, -0.015, black, black);
            if fine {
                b.prism(&hat, &polygon(4, 0.125, 0.125), -0.02, -0.05, color(LIME), color(LIME));
            }
        }
        Prop::Waistcoat | Prop::Tailcoat | Prop::Jacket | Prop::Tails(_) => {
            let black = if let Prop::Tails(c) = p { color(c) } else { black };
            // A ring of black round its chest and belly; the tailcoat's tails behind, and its white shirt front.
            let n = if p == Prop::Jacket { 8 } else { 4 };
            let ring = |y: f32, r: f32| (0..=n).map(|i| {
                let a = std::f32::consts::PI * (0.15 + 1.7 * i as f32 / n as f32);
                torso.p([r * a.cos(), y, -r * a.sin() * 0.95])
            }).collect::<Vec<V3>>();
            let (lo, hi) = (ring(0.33, 0.28), ring(0.6, 0.23));
            let inside = torso.p([0.0, 0.45, 0.0]);
            for i in 0..n {
                b.face([lo[i], lo[i + 1], hi[i + 1], hi[i]], inside, black);
                b.face([lo[i + 1], lo[i], hi[i], hi[i + 1]], inside, black);
            }
            if matches!(p, Prop::Tailcoat | Prop::Tails(_)) {
                for side in [-1.0f32, 1.0] {
                    b.beam(torso.p([0.09 * side, 0.4, 0.24]), torso.p([0.12 * side, 0.08, 0.3]), 0.1, 0.02, true, black);
                }
                let c = torso.p([0.0, 0.5, -0.24]);
                let (r, u) = (torso.v([0.06, 0.0, 0.0]), torso.v([0.0, 0.1, 0.0]));
                b.face([sub(sub(c, r), u), sub(add(c, r), u), add(add(c, r), u), add(sub(c, r), u)], inside, color(WHITE));
            }
            if p == Prop::Jacket {
                // PHONE's quiff, as his idol's.
                let q0 = head.p([-0.06, 0.95, -0.12]);
                b.beam(q0, head.p([0.04, 1.0, -0.2]), 0.12, 0.06, true, black);
            }
        }
        Prop::Cap | Prop::FlatCap(_) => {
            let lime = if let Prop::FlatCap(c) = p { c } else { LIME };
            let top = Xf::moved([0.0, 0.92, 0.0]).then(*head);
            b.ellipsoid(&top, [0.0; 3], [0.2, 0.1, 0.19], if level >= Level::Speck { 5 } else { 8 }, 2, lime);
            let (l, r) = (head.p([-0.14, 0.93, -0.16]), head.p([0.14, 0.93, -0.16]));
            let (fl, fr) = (head.p([-0.12, 0.92, -0.3]), head.p([0.12, 0.92, -0.3]));
            b.face([l, r, fr, fl], head.p([0.0, 0.8, -0.2]), color(lime));
            b.face([r, l, fl, fr], head.p([0.0, 1.0, -0.2]), color(lime));
        }
        Prop::Glasses => {
            for side in [-1.0f32, 1.0] {
                let c = head.p([0.085 * side, 0.86, -0.19]);
                let (r, u) = (head.v([0.04, 0.0, 0.0]), head.v([0.0, 0.04, 0.0]));
                b.face([sub(sub(c, r), u), sub(add(c, r), u), add(add(c, r), u), add(sub(c, r), u)], head.p([0.0, 0.8, 0.0]), color([10, 10, 12]));
            }
        }
        Prop::Plate | Prop::Coal => {
            // The collection plate, flat in its right hand, red felt in it, a card reader on its rim; and, full, coal.
            let c = add(right, mul(rfore, 0.08 * s));
            let plate = Xf::about([0.0; 3], [std::f32::consts::FRAC_PI_2, 0.0, 0.0]).then(Xf::moved(c));
            let n = if fine { 8 } else { 4 };
            b.prism(&plate, &polygon(n, 0.18 * s, 0.18 * s), 0.0, -0.02 * s, color(BRASS), color(BRASS));
            b.prism(&plate, &polygon(n, 0.13 * s, 0.13 * s), -0.02 * s, -0.025 * s, color(FELT), color(FELT));
            b.ellipsoid(&Xf::moved(add(c, [0.15 * s, 0.03 * s, 0.0])), [0.0; 3], [0.03 * s, 0.02 * s, 0.04 * s], 4, 2, BLACK);
            let led = add(c, [0.15 * s, 0.052 * s, 0.0]);
            b.face([add(led, [-0.01, 0.0, -0.01]), add(led, [0.01, 0.0, -0.01]), add(led, [0.01, 0.0, 0.01]), add(led, [-0.01, 0.0, 0.01])], sub(led, [0.0, 0.1, 0.0]), color(READER).unlit());
            if p == Prop::Coal {
                for k in 0..4 {
                    let a = k as f32 * 1.6;
                    let at = add(c, [0.07 * a.cos() * s, 0.04 * s, 0.07 * a.sin() * s]);
                    b.ellipsoid(&Xf::moved(at), [0.0; 3], [0.035 * s; 3], 4, 2, COAL);
                }
            }
        }
        Prop::Fan => {
            if level > Level::Low {
                return;
            }
            let top = add(right, mul(rfore, 0.25 * s));
            b.beam(right, top, 0.012, 0.012, false, color(NECK_WOOD));
            let face = Xf::about([0.0; 3], [0.0, 0.0, 0.0]).then(Xf::moved(add(top, mul(rfore, 0.1 * s))));
            b.prism(&face, &polygon(6, 0.11 * s, 0.11 * s), -0.003, 0.003, color(FAN), color(FAN));
        }
        Prop::Phone => {
            let c = add(right, mul(rfore, 0.06 * s));
            let face = Xf::moved(c);
            b.prism(&face, &[(-0.035 * s, -0.06 * s), (0.035 * s, -0.06 * s), (0.035 * s, 0.06 * s), (-0.035 * s, 0.06 * s)], -0.006, 0.006, black, black);
            let (r, u) = ([0.03 * s, 0.0, 0.0], [0.0, 0.052 * s, 0.0]);
            for z in [-0.0075f32, 0.0075] {
                let sc = add(c, [0.0, 0.0, z]);
                b.face([sub(sub(sc, r), u), sub(add(sc, r), u), add(add(sc, r), u), add(sub(sc, r), u)], c, color(SCREEN).unlit());
            }
        }
        Prop::Backpack => {
            let lo = torso.p([-0.17, 0.25, 0.18]);
            let hi = torso.p([0.17, 0.58, 0.38]);
            let mid = mul(add(lo, hi), 0.5);
            b.beam([mid[0], lo[1], mid[2]], [mid[0], hi[1], mid[2]], 0.32 * s, 0.2 * s, true, color(MUSTARD));
        }
        Prop::Nightcap => {
            if !fine {
                return;
            }
            b.cone(head.p([0.0, 0.93, 0.0]), head.p([0.18, 1.12, 0.12]), 0.15, 4, 1, NIGHTCAP);
            b.ellipsoid(&Xf::moved(head.p([0.18, 1.12, 0.12])), [0.0; 3], [0.035; 3], 4, 2, [250, 250, 250]);
        }
        Prop::Pickaxe => {
            // A wooden handle up out of its fist, and the head across its top, its two points bent a little down.
            let up = norm(add(rfore, torso.v([0.0, 1.2, 0.0])));
            let foot = sub(right, mul(up, 0.08 * s));
            let top = add(foot, mul(up, 0.5 * s));
            b.beam(foot, top, 0.03 * s, 0.03 * s, true, color(HANDLE));
            let across = norm(cross(up, torso.v([1.0, 0.0, 0.0])));
            let across = if dot(across, across) > 0.5 { across } else { torso.v([0.0, 0.0, 1.0]) };
            for side in [-1.0f32, 1.0] {
                let tip = add(add(top, mul(across, 0.2 * s * side)), mul(up, -0.06 * s));
                b.beam(top, tip, 0.035 * s, 0.025 * s, true, color(STEEL));
            }
        }
        Prop::Rings | Prop::Goggles(_) => {
            // Flat on its face over each eye: a ring of clean fur for the eye to stand out of; or glass in a frame, and its strap.
            let up = if let Prop::Goggles(up) = p { f32::from(up) / 100.0 } else { 0.0 };
            let goggles = p != Prop::Rings;
            let n = if level <= Level::Hero { 12 } else { 6 };
            for side in [-1.0f32, 1.0] {
                let way = norm([0.38 * side, 0.38 + 0.45 * up, -0.84 + 0.35 * up]);
                let at = add([0.085 * side, 0.86 + 0.095 * up, -0.160 + 0.055 * up], mul(way, if goggles { 0.022 } else { 0.004 }));
                let r = norm(cross([0.0, 1.0, 0.0], way));
                let u = cross(way, r);
                let disc = |b: &mut Build, wide: f32, off: f32, c: Mat| {
                    let p = |i: usize| {
                        let (s, k) = (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
                        head.p(add(add(at, mul(way, off)), add(mul(r, wide * s), mul(u, wide * k))))
                    };
                    let mid = head.p(add(at, mul(way, off)));
                    for i in 0..n / 2 {
                        b.face([mid, p(2 * i), p(2 * i + 1), p(2 * i + 2)], head.p([0.0, 0.8, 0.0]), c);
                    }
                };
                if goggles {
                    disc(b, 0.066, 0.0, color([126, 84, 50]));
                    disc(b, 0.050, 0.004, color([40, 58, 66]));
                    disc(b, 0.016, 0.006, color([190, 220, 226]).unlit());
                } else {
                    disc(b, 0.048, 0.0, color([238, 228, 214]));
                }
            }
            if goggles && fine {
                // The strap goes round behind its ears.
                let y = 0.86 + 0.095 * up;
                let at = |i: usize| {
                    let a = std::f32::consts::PI * (0.12 + 0.76 * i as f32 / 8.0) - std::f32::consts::FRAC_PI_2;
                    let k = (1.0 - ((y - 0.80) / 0.17).powi(2)).max(0.1).sqrt() + 0.03;
                    [0.20 * k * a.sin() * 1.02, y, -0.01 + 0.18 * k * a.cos()]
                };
                for i in 0..8 {
                    b.beam(head.p(at(i)), head.p(at(i + 1)), 0.03 * s, 0.012 * s, false, color([70, 48, 34]));
                }
            }
        }
        // A lid over each eye, as far down as it's told: a face (face.rs) does the rest.
        Prop::Lids(down) => {
            if level != Level::Hero {
                return;
            }
            let edge = 1.15 - 2.0 * f32::from(down.min(100)) / 100.0;
            for side in [1.0f32, -1.0] {
                let c = [0.085 * side, 0.86, -0.15];
                let at = |across: f32, up: f32| {
                    let ((s, k), (t, o)) = (across.sin_cos(), up.sin_cos());
                    head.p([c[0] + 0.031 * s, c[1] + 0.031 * k * t, c[2] - 0.031 * k * o])
                };
                for i in 0..5 {
                    let (a, z) = ((i as f32 / 2.5 - 1.0) * 1.5, ((i + 1) as f32 / 2.5 - 1.0) * 1.5);
                    for j in 0..4 {
                        let up = |j: i32| edge + (1.9 - edge) * j as f32 / 4.0;
                        b.face([at(a, up(j)), at(z, up(j)), at(z, up(j + 1)), at(a, up(j + 1))], head.p(c), color(pms_draw::solid::shade(fur, 0.94)));
                    }
                }
            }
        }
        // And only a face has cheeks.
        Prop::Cheeks(_) => {}
        // Whoever makes a mouse asks its place for it (`worn`).
        Prop::Worn(_) => {}
        Prop::Smile => {
            // From one cheek to the other round under its nose, its ends up: teeth, and the dark they're in.
            let at = |k: f32, low: f32, out: f32| head.p([0.155 * k, 0.706 + 0.082 * k * k - low * (1.0 - k * k), -0.278 + 0.145 * k.abs().powf(1.25) - out]);
            for i in 0..12 {
                let (a, c) = (i as f32 / 6.0 - 1.0, (i + 1) as f32 / 6.0 - 1.0);
                let behind = head.p([0.0, 0.76, 0.0]);
                b.face([at(a * 1.04, 0.060, 0.0), at(c * 1.04, 0.060, 0.0), at(c * 1.04, -0.010, 0.0), at(a * 1.04, -0.010, 0.0)], behind, color(MOUTH));
                b.face([at(a, 0.048, 0.004), at(c, 0.048, 0.004), at(c, 0.0, 0.004), at(a, 0.0, 0.004)], behind, color(if i % 2 == 0 { [250, 248, 242] } else { [226, 222, 214] }));
            }
        }
        Prop::Stetson(n) => {
            // The brim, rolled up at its sides and down over its eyes and its neck; the crown, pinched along the top; and the band.
            let c = HATS[usize::from(n) % HATS.len()];
            let round = if fine { 10 } else if level <= Level::Bean { 6 } else { 4 };
            let ring = |rx: f32, rz: f32, y: f32, curl: f32| (0..round).map(|i| {
                let (s, k) = (std::f32::consts::TAU * (i as f32 + 0.5) / round as f32).sin_cos();
                head.p([rx * s, y + curl * (s * s - 0.45), -0.01 - rz * k])
            }).collect::<Vec<V3>>();
            let (inner, outer) = (ring(0.16, 0.17, 0.955, 0.0), ring(0.40, 0.42, 0.955, 0.13));
            let (up, down) = (head.p([0.0, 3.0, 0.0]), head.p([0.0, -3.0, 0.0]));
            let top = ring(0.115, 0.15, 1.175, 0.05);
            let crease = [head.p([0.0, 1.115, -0.13]), head.p([0.0, 1.135, 0.11])];
            let mid = head.p([0.0, 1.0, -0.01]);
            for i in 0..round {
                let j = (i + 1) % round;
                b.face([inner[i], inner[j], outer[j], outer[i]], down, color(c));
                b.face([inner[i], inner[j], outer[j], outer[i]], up, color(pms_draw::solid::shade(c, 0.62)));
                b.face([inner[i], inner[j], top[j], top[i]], mid, color(c));
                let fold = |p: V3| if dot(sub(p, mid), head.v([0.0, 0.0, 1.0])) < 0.0 { crease[0] } else { crease[1] };
                b.face([top[i], top[j], fold(top[j]), fold(top[i])], mid, color(pms_draw::solid::shade(c, 0.86)));
            }
            if fine {
                let (lo, hi) = (ring(0.168, 0.178, 0.962, 0.0), ring(0.158, 0.172, 1.005, 0.0));
                let band = if n == 1 { BRASS } else { [96, 44, 26] };
                for i in 0..round {
                    let j = (i + 1) % round;
                    b.face([lo[i], lo[j], hi[j], hi[i]], mid, color(band));
                }
            }
        }
        Prop::Shirt(n) => {
            let [front, behind] = SHIRTS[usize::from(n) % SHIRTS.len()];
            let round = if level <= Level::Hero { 12 } else { 8 };
            let rows: &[(f32, f32)] = if fine { &[(0.25, 0.240), (0.36, 0.288), (0.47, 0.282), (0.58, 0.236), (0.645, 0.150)] } else { &[(0.25, 0.250), (0.44, 0.290), (0.63, 0.180)] };
            let ring = |(y, r): (f32, f32)| (0..round).map(|i| {
                let (s, k) = (std::f32::consts::TAU * i as f32 / round as f32).sin_cos();
                torso.p([r * s, y, -r * k * 0.90])
            }).collect::<Vec<V3>>();
            let inside = torso.p([0.0, 0.45, 0.0]);
            for two in rows.windows(2) {
                let (lo, hi) = (ring(two[0]), ring(two[1]));
                for i in 0..round {
                    let j = (i + 1) % round;
                    let c = if i < round / 4 || i >= round - round / 4 { front } else { behind };
                    b.face([lo[i], lo[j], hi[j], hi[i]], inside, b.round(c, round, 5));
                }
            }
        }
        Prop::Printed(n) => {
            let rings: &[(f32, f32)] = if fine { &[(0.25, 0.246), (0.36, 0.292), (0.47, 0.286), (0.58, 0.240), (0.645, 0.150)] } else { &[(0.25, 0.250), (0.44, 0.290), (0.63, 0.180)] };
            super::print::shirt(b, torso, n, level, rings, (0.25, if fine { 0.58 } else { 0.63 }));
        }
        // They're part of its feet.
        Prop::Boots => {}
        Prop::Sweatband(c) => {
            let n = 8;
            let ring = |y: f32| (0..n).map(|i| {
                let a = std::f32::consts::TAU * i as f32 / n as f32;
                head.p([0.205 * a.sin(), y, -0.01 - 0.185 * a.cos()])
            }).collect::<Vec<V3>>();
            let (lo, hi) = (ring(0.88), ring(0.93));
            let inside = head.p([0.0, 0.9, -0.01]);
            for i in 0..n {
                b.face([lo[i], lo[(i + 1) % n], hi[(i + 1) % n], hi[i]], inside, color(c));
            }
        }
    }
}

/// The double bass, 1.8 m, standing at its left front, leaning back on it a little: two bouts, its neck and scroll,
/// its endpin, the f-holes, the strings and the bridge.
fn bass(b: &mut Build, root: &Xf, fine: bool) {
    let at = Xf::about([0.0; 3], [0.18, 0.0, -0.12]).then(Xf::moved([0.18, 0.06, -0.3])).then(*root);
    let n = if fine { 10 } else { 6 };
    let wood = color(AMBER);
    let lower: Vec<(f32, f32)> = polygon(n, 0.34, 0.33).iter().map(|(x, y)| (*x, y + 0.45)).collect();
    let upper: Vec<(f32, f32)> = polygon(n, 0.26, 0.25).iter().map(|(x, y)| (*x, y + 0.93)).collect();
    b.prism(&at, &lower, -0.11, 0.11, wood, wood);
    b.prism(&at, &upper, -0.1, 0.1, wood, wood);
    b.beam(at.p([0.0, 1.1, -0.06]), at.p([0.0, 1.72, -0.06]), 0.06, 0.05, true, color(NECK_WOOD));
    b.ellipsoid(&at, [0.0, 1.77, -0.06], [0.04, 0.06, 0.04], 4, 2, NECK_WOOD);
    b.beam(at.p([0.0, 0.12, 0.0]), at.p([0.0, -0.06, 0.0]), 0.02, 0.02, false, color(BLACK));
    if fine {
        for side in [-1.0f32, 1.0] {
            let c = at.p([0.13 * side, 0.62, -0.112]);
            b.face([add(c, at.v([-0.01, -0.09, 0.0])), add(c, at.v([0.01, -0.09, 0.0])), add(c, at.v([0.01, 0.09, 0.0])), add(c, at.v([-0.01, 0.09, 0.0]))], at.p([0.0, 0.6, 0.0]), color([30, 16, 8]));
        }
        b.face([at.p([-0.07, 0.5, -0.115]), at.p([0.07, 0.5, -0.115]), at.p([0.06, 0.56, -0.12]), at.p([-0.06, 0.56, -0.12])], at.p([0.0, 0.5, 0.0]), color([50, 30, 14]));
        for k in 0..4 {
            let x = (k as f32 - 1.5) * 0.012;
            b.face([at.p([x - 0.002, 0.3, -0.118]), at.p([x + 0.002, 0.3, -0.118]), at.p([x + 0.002, 1.7, -0.088]), at.p([x - 0.002, 1.7, -0.088])], at.p([0.0, 1.0, 0.0]), color(STRING).unlit());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_prop() -> Vec<Prop> {
        vec![
            Prop::Mic,
            Prop::Baton,
            Prop::Bass,
            Prop::Headphones,
            Prop::HardHat,
            Prop::BowTie,
            Prop::TopHat(0),
            Prop::Waistcoat,
            Prop::Tailcoat,
            Prop::Tails(WHITE),
            Prop::FlatCap(RED_TIE),
            Prop::Cap,
            Prop::Glasses,
            Prop::Plate,
            Prop::Coal,
            Prop::Fan,
            Prop::Phone,
            Prop::Backpack,
            Prop::Nightcap,
            Prop::Sweatband(RED_TIE),
            Prop::Jacket,
            Prop::Pickaxe,
            Prop::Rings,
            Prop::Goggles(0),
            Prop::Goggles(100),
            Prop::Smile,
            Prop::Stetson(0),
            Prop::Shirt(0),
            Prop::Boots,
            Prop::Lids(40),
        ]
    }

    fn a_mouse(detail: Detail, props: Vec<Prop>) -> Mouse {
        let mut pose = rest([0.0; 3], 0.0);
        pose.jaw = 1.0;
        pose.grips = [Grip::Call, Grip::Point];
        Mouse { pose, fur: FUR, detail, props }
    }

    #[test]
    fn a_mouse_is_within_its_budget_at_every_level() {
        let mut counts = Vec::new();
        for level in [Level::Face, Level::Hero, Level::Mid, Level::Low, Level::Bean, Level::Speck, Level::CutOut] {
            for grips in [[Grip::Call, Grip::Point], [Grip::Open, Grip::Fist], [Grip::Palm([0.0, 0.0, -1.0]), Grip::Call]] {
                let mut m = a_mouse(Detail::Hero, vec![]);
                m.pose.grips = grips;
                counts.push((level, built(&m, level, true).len()));
            }
        }
        // Within its budget, and not far under it.
        assert!(counts.iter().all(|(l, n)| *n <= l.budget() && n * 10 >= l.budget() * 7), "{counts:?}");
        // Each `Detail` as its level.
        assert_eq!(mouse(&a_mouse(Detail::Crowd, vec![])).len(), built(&a_mouse(Detail::Crowd, vec![]), Level::Bean, true).len());
        // What it has costs its budget, at most.
        for p in every_prop() {
            let bare = built(&a_mouse(Detail::Hero, vec![]), Level::Hero, true).len();
            let with = built(&a_mouse(Detail::Hero, vec![p]), Level::Hero, true).len();
            assert!(with > bare && with - bare <= 80, "{p:?}: {} faces", with - bare);
        }
    }

    #[test]
    fn a_mouse_stands_on_the_floor_as_tall_as_art_has_it_and_faces_out() {
        let m = a_mouse(Detail::Hero, vec![]);
        let faces = built(&m, Level::Hero, true);
        let ys = faces.iter().flat_map(|f| f.pts.iter().map(|p| p[1]));
        let (lo, hi) = ys.fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)));
        assert!(lo.abs() < 0.02, "its feet on the floor: {lo}");
        assert!((1.1..1.25).contains(&hi), "its ears' tips at about 1.17: {hi}");
        // Every face faces out of the mouse: its nose's toward -z.
        let nose = faces.iter().filter(|f| f.mat.color == NOSE).map(|f| f.pts[0][2]).fold(f32::MAX, f32::min);
        assert!(nose < -0.3, "{nose}");
        // Smooth where it's big, flat where it isn't; and the same where it stands, moved.
        assert!(faces.iter().any(|f| matches!(f.mat.takes, pms_draw::solid::Takes::Bent(_))));
        assert!(built(&m, Level::Low, true).iter().all(|f| !matches!(f.mat.takes, pms_draw::solid::Takes::Bent(_))));
        let mut moved = m.clone();
        moved.pose.at = [2.0, 0.0, 3.0];
        let a = built(&moved, Level::Hero, true);
        assert!((a[0].pts[0][0] - faces[0].pts[0][0] - 2.0).abs() < 1e-4);
        // Turned to face upstage, its nose is toward +z.
        moved.pose.facing = std::f32::consts::PI;
        let nose = built(&moved, Level::Hero, true).iter().filter(|f| f.mat.color == NOSE).map(|f| f.pts[0][2]).fold(f32::MIN, f32::max);
        assert!(nose > 3.3, "{nose}");
    }

    /// Mice close up, for looking at: in `PMS_MUSICAL_PREVIEW`, a hero mouse in a few poses with what a few of them have, lit as
    /// the arena lights them, and the levels side by side.
    #[test]
    #[ignore = "writes pictures, for looking at"]
    fn mouse_previews() {
        use pms_draw::solid::{Cam, Ctx, Frame, Lamps, Spot};
        let Some(dir) = std::env::var_os("PMS_MUSICAL_PREVIEW") else { return };
        let mut poses = Vec::new();
        let mut sing = rest([-0.6, 0.0, 0.0], 0.3);
        (sing.jaw, sing.ears, sing.nod, sing.tail) = (0.8, 1.0, -0.15, 0.6);
        sing.arms[1] = ([0.06, 0.1, -0.26], [-0.6, -1.0, 0.2]);
        sing.grips[1] = Grip::Fist;
        poses.push(Mouse { pose: sing, fur: FUR, detail: Detail::Hero, props: vec![Prop::Mic, Prop::BowTie] });
        let mut cheer = rest([0.6, 0.0, 0.0], -0.3);
        (cheer.hop, cheer.squash, cheer.ears, cheer.blink) = (0.05, 1.08, -0.6, 1.0);
        cheer.arms = [([0.1, 0.36, -0.08], [1.0, 0.0, 0.5]), ([-0.1, 0.36, -0.08], [-1.0, 0.0, 0.5])];
        cheer.grips = [Grip::Call, Grip::Point];
        cheer.legs[0].swing = 0.5;
        poses.push(Mouse { pose: cheer, fur: FUR, detail: Detail::Hero, props: vec![Prop::Cap, Prop::Headphones] });
        let (w, h) = (480usize, 300usize);
        let cam = Cam::new([0.0, 0.85, -2.8], [0.0, 0.62, 0.0], 34.0, w * 2, h * 2);
        let mut lamps = Lamps::default();
        lamps.add(Spot { at: [-3.0, 4.0, -3.0], way: pms_draw::solid::norm([3.0, -3.4, 3.0]), rgb: [1.3, 1.2, 1.1], reach: 20.0, edge: 0.9, full: 0.97, fall: 0.01 });
        lamps.add(Spot { at: [2.5, 3.0, 3.0], way: pms_draw::solid::norm([-2.5, -2.4, -3.0]), rgb: [0.3, 0.6, 1.4], reach: 20.0, edge: 0.9, full: 0.97, fall: 0.01 });
        let mut fr = Frame::of(w * 2, h * 2, vec![[18, 18, 26]; w * h * 4], vec![f32::MAX; w * h * 4], vec![0; w * h * 4]);
        for (i, m) in poses.iter().enumerate() {
            let mut cube = [[0.03, 0.035, 0.06]; 6];
            lamps.onto(add(m.pose.at, [0.0, 0.6, 0.0]), &mut cube);
            let mut faces = mouse(m);
            for f in &mut faces {
                f.id = 1 + i as u16;
            }
            fr.draw(&faces, &cam, 0.5, &Ctx { probe: Some(cube), eye: cam.basis().0, ..Ctx::default() });
        }
        fr.outline(1.0);
        let mut px = fr.halved(w, h);
        // The levels, side by side, under them.
        let (lw, lh) = (480usize, 120usize);
        let cam = Cam::new([0.0, 0.6, -3.4], [0.0, 0.55, 0.0], 24.0, lw * 2, lh * 2);
        let mut fr = Frame::of(lw * 2, lh * 2, vec![[40, 40, 48]; lw * lh * 4], vec![f32::MAX; lw * lh * 4], vec![0; lw * lh * 4]);
        for (i, level) in [Level::Hero, Level::Mid, Level::Low, Level::Bean, Level::Speck, Level::CutOut].into_iter().enumerate() {
            let m = Mouse { pose: rest([(i as f32 - 2.5) * 0.62, 0.0, 0.0], 0.4), fur: FUR, detail: Detail::Hero, props: vec![] };
            let mut faces = built(&m, level, true);
            for f in &mut faces {
                f.id = 1 + i as u16;
            }
            fr.draw(&faces, &cam, 0.55, &Ctx { eye: cam.basis().0, ..Ctx::default() });
        }
        fr.outline(1.0);
        px.extend(fr.halved(lw, lh));
        let path = std::path::Path::new(&dir).join("mice-close.png");
        let file = std::io::BufWriter::new(std::fs::File::create(&path).unwrap());
        let mut e = png::Encoder::new(file, w as u32, (h + lh) as u32);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&px.concat()).unwrap();
    }

    #[test]
    fn its_arms_keep_their_length_and_reach_their_hands() {
        for target in [[0.07, -0.33, -0.05], [0.1, 0.3, -0.1], [0.0, 0.0, -0.38], [0.5, 0.5, 0.0]] {
            let (el, wr) = elbow(target, [1.0, 0.0, 0.5]);
            let len = |a: V3| dot(a, a).sqrt();
            assert!((len(el) - UPPER).abs() < 1e-3, "{target:?}: {}", len(el));
            assert!((len(sub(wr, el)) - FORE).abs() < 1e-3, "{target:?}: {}", len(sub(wr, el)));
            if len(target) < REACH {
                assert!(len(sub(wr, target)) < 1e-3);
            }
        }
    }
}
