//! A mouse whose face is to fill a picture (`Level::Face`): cast.rs's, in the same places, but its head, snout and cheeks are one skin, and it
//! has eyelids (`Prop::Lids`), cheeks that go up under its eyes (`Prop::Cheeks`), a jaw that opens, whiskers and thumbs. The further up its
//! cheeks, the wider its smile and the more its eyes arch.
//!
//! A skin (`Skin`) is balls and cones run into each other, found along lines from a point inside it. Those that never change (`BODY`, `HANDS`,
//! `SKULL`, the last with its cheeks down and up) are found once and kept. Every part's a sheet of corners that know which way the surface
//! faces; each facet's bent to suit (solid's `Takes::Bent`).

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::LazyLock;

use super::cast::{BLACK, BRASS, Build, EAR, EYE, GLINT, HANDLE, HATS, HAZARD, LAMP, LEATHER, LIME, Level, MOUTH, NOSE, PALE, RED_TIE, SHIRTS, SHOULDER, STEEL, TAIL, Xf, elbow, polygon, prop};
use super::{Grip, Mouse, Prop};
use pms_draw::solid::{Face, Rgb, V3, add, color, cross, dot, mix, mul, norm, shade, sub, turn};

/// Its gums and tongue, its teeth, what its skin is where it's warm, and what's left clean by a pair of goggles.
const TONGUE: Rgb = [218, 108, 120];
const TOOTH: Rgb = [255, 250, 236];
const BLUSH: Rgb = [232, 132, 126];
const RING: Rgb = [238, 228, 214];
/// The bottom of its eyes, where the light comes through.
const GLOW: Rgb = [104, 58, 34];
/// A shirt's buttons.
const PEARL: Rgb = [250, 246, 240];

fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

fn between(a: V3, b: V3, k: f32) -> V3 {
    std::array::from_fn(|i| lerp(a[i], b[i], k))
}

/// From 0 to 1 as `x` goes from `a` to `b`, slow at both ends.
fn over(x: f32, a: f32, b: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

// --- Skins --------------------------------------------------------------------------------------------------------------------

/// What a skin's stretched over: a ball by its middle and how far across it is each way, or a cone with round ends.
#[derive(Clone, Copy)]
enum Lump {
    Ball(V3, V3),
    Cone(V3, V3, f32, f32),
}

impl Lump {
    /// About how far `p` is outside it (inside, below 0).
    fn off(&self, p: V3) -> f32 {
        match self {
            Lump::Ball(c, r) => {
                let q = [(p[0] - c[0]) / r[0], (p[1] - c[1]) / r[1], (p[2] - c[2]) / r[2]];
                (dot(q, q).sqrt() - 1.0) * r[0].min(r[1]).min(r[2])
            }
            Lump::Cone(a, b, ra, rb) => {
                let (along, to) = (sub(*b, *a), sub(p, *a));
                let k = (dot(to, along) / dot(along, along).max(1e-9)).clamp(0.0, 1.0);
                let d = sub(to, mul(along, k));
                dot(d, d).sqrt() - lerp(*ra, *rb, k)
            }
        }
    }
}

/// Lumps run together, each over so many metres into those before it, as they're seen from a point inside them all.
struct Skin<'a> {
    lumps: &'a [(Lump, f32)],
    from: V3,
}

impl Skin<'_> {
    fn off(&self, p: V3) -> f32 {
        self.lumps.iter().fold(f32::MAX, |d, (l, soft)| {
            let e = l.off(p);
            let h = (1.0 - (d - e).abs() / soft).max(0.0);
            d.min(e) - h * h * soft * 0.25
        })
    }

    /// Where a line from inside it the way `way` goes comes out, and which way it faces there.
    fn at(&self, way: V3) -> Corner {
        let way = norm(way);
        let off = |k: f32| self.off(add(self.from, mul(way, k)));
        // Between a point inside and one outside, where it'd come out if how far off it is went evenly; and then between that and one of the two.
        let (mut lo, mut hi) = ((0.0f32, off(0.0)), (0.5f32, off(0.5)));
        let mut k = 0.0;
        for _ in 0..9 {
            k = lo.0 + (hi.0 - lo.0) * (lo.1 / (lo.1 - hi.1)).clamp(0.02, 0.98);
            let d = off(k);
            if d.abs() < 4e-5 {
                break;
            }
            // The one that stays counts for half, or it would never come nearer.
            if d < 0.0 { (lo, hi.1) = ((k, d), hi.1 * 0.5) } else { (hi, lo.1) = ((k, d), lo.1 * 0.5) }
        }
        let p = add(self.from, mul(way, k));
        (p, self.way(p))
    }

    /// The same, for a point in space: what of it is straight between that and its middle.
    fn under(&self, p: V3) -> Corner {
        self.at(sub(p, self.from))
    }

    /// Which way it faces about `p`.
    fn way(&self, p: V3) -> V3 {
        const E: f32 = 0.002;
        let d = self.off(p);
        norm(std::array::from_fn(|i| { let mut q = p; q[i] += E; self.off(q) - d }))
    }

    /// What of it is seen from straight in front at (`x`, `y`).
    fn seen(&self, x: f32, y: f32) -> Corner {
        let mut p = [x, y, -0.42];
        for _ in 0..28 {
            let d = self.off(p);
            if d < 4e-5 {
                break;
            }
            p[2] += d;
        }
        (p, self.way(p))
    }

    /// `p`, brought out of it if it isn't `by` outside it already.
    fn over(&self, p: V3, by: f32) -> V3 {
        let d = self.off(p);
        if d < by { add(p, mul(self.way(p), by - d)) } else { p }
    }

    /// What's on it, facing more as it does itself the nearer they are, `by` from it and less: so that no light shows where one goes into the other.
    fn into(&self, (p, n): Corner, by: f32) -> Corner {
        let k = 1.0 - over(self.off(p), 0.0, by);
        if k > 0.0 { (p, norm(between(n, self.way(p), k))) } else { (p, n) }
    }
}

// --- Sheets -------------------------------------------------------------------------------------------------------------------

/// A corner of a sheet: where it is, and which way the surface faces there.
pub(super) type Corner = (V3, V3);

/// Where `x` puts a corner: what faces some way before it's stretched faces as the stretched thing does.
#[derive(Clone, Copy)]
struct Put {
    x: Xf,
    /// The rows of what its ways are turned by.
    n: [V3; 3],
}

impl Put {
    fn by(x: &Xf) -> Put {
        let m = &x.m;
        let n = [cross(m[1], m[2]), cross(m[2], m[0]), cross(m[0], m[1])];
        // Turned over, as an eye is to be the other, it still faces out.
        let k = if dot(m[0], n[0]) < 0.0 { -1.0 } else { 1.0 };
        Put { x: *x, n: n.map(|r| mul(r, k)) }
    }

    fn at(&self, (p, n): Corner) -> Corner {
        (self.x.p(p), norm([dot(self.n[0], n), dot(self.n[1], n), dot(self.n[2], n)]))
    }

    fn all(&self, rows: &[Vec<Corner>]) -> Vec<Vec<Corner>> {
        rows.iter().map(|r| r.iter().map(|c| self.at(*c)).collect()).collect()
    }
}

/// A facet between four corners in order round it (the last two may be one), shaded as its corners face.
fn soft(b: &mut Build, q: [Corner; 4], c: Rgb) {
    let (all, lies) = (q.iter().fold([0.0; 3], |a, k| add(a, k.1)), cross(sub(q[2].0, q[0].0), sub(q[3].0, q[1].0)));
    let along = sub(q[1].0, q[0].0);
    if dot(all, all) < 1e-6 || dot(along, along) < 1e-12 {
        return;
    }
    // As its corners face, between them; or as it lies, if that's another way altogether.
    let (n, lies) = (norm(all), if dot(lies, lies) > 1e-16 { norm(lies) } else { norm(all) });
    let n = if dot(n, lies).abs() > 0.75 { n } else { mul(lies, dot(n, lies).signum()) };
    let t = norm(sub(along, mul(n, dot(along, n))));
    let mut v = cross(n, t);
    if dot(v, sub(q[3].0, q[0].0)) < 0.0 {
        v = mul(v, -1.0);
    }
    // How far its corners' ways lean from its own, from one side of it to the other.
    let lean = |a: usize, b: usize, w: V3| { let m = add(q[a].1, q[b].1); dot(m, w) / dot(m, n).max(0.2) };
    let bend = [lean(1, 2, t) - lean(0, 3, t), lean(3, 2, v) - lean(0, 1, v)];
    let pts = q.map(|k| k.0);
    b.out.push(Face { pts, n, mat: color(c).bent(bend), obj: pts, id: 0 });
}

/// Rows of corners, a row's ends joined if it goes `round`, in the color `c` has for a row and a column. A row of one corner's a pole: what's
/// between it and the next goes to a point there, or by twos where that's as flat as makes no difference.
pub(super) fn woven(b: &mut Build, rows: &[Vec<Corner>], round: bool, c: impl Fn(usize, usize) -> Rgb) {
    for (r, two) in rows.windows(2).enumerate() {
        let (lo, hi) = (&two[0], &two[1]);
        match (lo.len(), hi.len()) {
            (1, n) | (n, 1) if n > 2 => {
                let (tip, ring) = if lo.len() == 1 { (lo[0], hi) } else { (hi[0], lo) };
                if dot(tip.1, ring[0].1) > 0.99 {
                    for i in 0..n / 2 {
                        soft(b, [tip, ring[2 * i], ring[2 * i + 1], ring[(2 * i + 2) % n]], c(r, 2 * i));
                    }
                } else {
                    for i in 0..n {
                        soft(b, [ring[i], ring[(i + 1) % n], tip, tip], c(r, i));
                    }
                }
            }
            (n, m) => {
                let n = n.min(m);
                for i in 0..if round { n } else { n.saturating_sub(1) } {
                    let j = (i + 1) % n;
                    soft(b, [lo[i], lo[j], hi[j], hi[i]], c(r, i));
                }
            }
        }
    }
}

/// A sheet's rows from where its corners are (placed already), each facing as its neighbors lie: toward whoever sees a row run from left to
/// right and the next one under it.
pub(super) fn faced(rows: &[Vec<V3>], round: bool) -> Vec<Vec<Corner>> {
    let last = rows.len().saturating_sub(1);
    rows.iter().enumerate().map(|(r, row)| row.iter().enumerate().map(|(i, p)| {
        let n = row.len();
        let across = if round { sub(row[(i + 1) % n], row[(i + n - 1) % n]) } else { sub(row[(i + 1).min(n - 1)], row[i.saturating_sub(1)]) };
        let v = cross(across, sub(rows[(r + 1).min(last)][i], rows[r.saturating_sub(1)][i]));
        (*p, if dot(v, v) > 1e-16 { norm(v) } else { [0.0; 3] })
    }).collect()).collect()
}

/// A thing turned on a lathe: rings about a line along `x`'s z (its front toward -z), each so wide and so far along, and `n` round, in the color
/// `c` has for a ring and how far round.
pub(super) fn turned(b: &mut Build, x: &Xf, rings: &[(f32, f32)], n: usize, c: impl Fn(usize, usize) -> Rgb) {
    let (last, on) = (rings.len().saturating_sub(1), Put::by(x));
    let rows: Vec<Vec<Corner>> = rings.iter().enumerate().map(|(k, (r, z))| {
        let (a, e) = (rings[k.saturating_sub(1)], rings[(k + 1).min(last)]);
        // Square to the outline, between what comes before it and what comes after; at a pole, and round a flat about one, straight along.
        let square = |from: (f32, f32), to: (f32, f32)| { let (dr, dz) = (to.0 - from.0, to.1 - from.1); let l = (dr * dr + dz * dz).sqrt().max(1e-6); (dz / l, -dr / l) };
        let (p, q) = (if k > 0 { square(a, (*r, *z)) } else { (0.0, 0.0) }, if k < last { square((*r, *z), e) } else { (0.0, 0.0) });
        let flat = k == 1 && a.0 < 1e-5 && a.1 == *z;
        let (nr, nz) = if *r < 1e-5 { (0.0, if k == 0 { -1.0 } else { 1.0 }) } else if flat { (0.0, -1.0) } else { (p.0 + q.0, p.1 + q.1) };
        if *r < 1e-5 {
            return vec![on.at(([0.0, 0.0, *z], [0.0, 0.0, nz]))];
        }
        (0..n).map(|i| {
            let (s, k) = (TAU * i as f32 / n as f32).sin_cos();
            on.at(([r * s, r * k, *z], [nr * s, nr * k, nz]))
        }).collect()
    }).collect();
    woven(b, &rows, true, c);
}

/// A ball at `c`, as wide each way as `r`, but for its back: each side of a die blown up round, in `n` by `n` facets, so that there's nowhere on it
/// they all meet.
pub(super) fn puff(b: &mut Build, x: &Xf, c: V3, r: V3, n: usize, col: Rgb) {
    let (k, on) = (|i: usize| (FRAC_PI_2 * (i as f32 / n as f32 - 0.5)).tan(), Put::by(x));
    // Its front, then its left and right, its top and its foot.
    let sides: [(V3, V3, V3); 5] = [([0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]), ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]), ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]), ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0])];
    for (out, u, v) in sides {
        let rows: Vec<Vec<Corner>> = (0..=n).map(|j| (0..=n).map(|i| {
            let d = norm(add(out, add(mul(u, k(i)), mul(v, k(j)))));
            on.at(([c[0] + r[0] * d[0], c[1] + r[1] * d[1], c[2] + r[2] * d[2]], [d[0] / r[0], d[1] / r[1], d[2] / r[2]]))
        }).collect()).collect();
        woven(b, &rows, false, |_, _| col);
    }
}

/// Half a ball's outline or more, for `turned`: from its front, `to` of the way round to its back, in `n` bands.
fn round_to(r: f32, to: f32, n: usize) -> Vec<(f32, f32)> {
    (0..=n).map(|i| { let (s, c) = (PI * to * i as f32 / n as f32).sin_cos(); (if i == 0 || (i == n && to >= 1.0) { 0.0 } else { r * s }, -r * c) }).collect()
}

/// A limb along `path` (placed already), each point of it so thick, `n` round.
pub(super) fn limb(b: &mut Build, path: &[(V3, f32)], n: usize, c: impl Fn(usize) -> Rgb) {
    let last = path.len().saturating_sub(1);
    let mut side = [0.0f32, 0.0, 1.0];
    let rows: Vec<Vec<Corner>> = path.iter().enumerate().map(|(k, (p, r))| {
        let (a, e) = (path[k.saturating_sub(1)], path[(k + 1).min(last)]);
        let long = sub(e.0, a.0);
        let d = norm(if dot(long, long) > 1e-12 { long } else { [0.0, 1.0, 0.0] });
        // Its rings don't turn about it from one to the next.
        let mut s = sub(side, mul(d, dot(side, d)));
        if dot(s, s) < 1e-4 {
            s = cross(d, [1.0, 0.0, 0.0]);
        }
        let s = norm(s);
        side = s;
        let t = cross(d, s);
        let slope = (e.1 - a.1) / dot(long, long).sqrt().max(1e-5);
        if *r < 1e-5 {
            return vec![(*p, if k == 0 { mul(d, -1.0) } else { d })];
        }
        (0..n).map(|i| {
            let (si, co) = (TAU * i as f32 / n as f32).sin_cos();
            let out = add(mul(s, co), mul(t, si));
            (add(*p, mul(out, *r)), norm(sub(out, mul(d, slope.clamp(-3.0, 3.0)))))
        }).collect()
    }).collect();
    woven(b, &rows, true, |r, _| c(r));
}

/// The way from `a` to `c` round by `m` in `n` steps, as a limb bends at a joint: without its ends.
fn bent(a: V3, m: V3, c: V3, n: usize) -> impl Iterator<Item = V3> {
    (1..n).map(move |i| { let k = i as f32 / n as f32; between(between(a, m, k), between(m, c, k), k) })
}

// --- The face -----------------------------------------------------------------------------------------------------------------

/// What its face is doing: how far down its upper lids are and up its cheeks, how much of a smile it has, its jaw, and its blink.
#[derive(Clone, Copy)]
struct Look {
    lids: f32,
    cheeks: f32,
    smile: f32,
    jaw: f32,
    blink: f32,
}

impl Look {
    fn of(m: &Mouse) -> Look {
        let smile = m.props.contains(&Prop::Smile);
        let find = |f: fn(&Prop) -> Option<u8>| m.props.iter().find_map(f).map(|v| f32::from(v.min(100)) / 100.0);
        let cheeks = find(|p| if let Prop::Cheeks(v) = p { Some(*v) } else { None }).unwrap_or(if smile { 0.7 } else { 0.0 });
        Look {
            // One that nobody's said anything about isn't staring either.
            lids: find(|p| if let Prop::Lids(v) = p { Some(*v) } else { None }).unwrap_or(0.10),
            cheeks,
            // It comes with its cheeks: with them down, it's about to.
            smile: if smile { lerp(0.12, 1.0, over(cheeks, 0.0, 0.8)) } else { 0.0 },
            jaw: m.pose.jaw.clamp(0.0, 1.0),
            blink: m.pose.blink.clamp(0.0, 1.0),
        }
    }

    /// How far its eyes smile: arched from below by its cheeks.
    fn glad(&self) -> f32 {
        self.cheeks * lerp(0.45, 1.0, self.smile)
    }
}

/// How many facets there are round its head, and where they are from the tip of its snout (0 degrees) to the back of its head.
const ROUND: usize = 36;
const RINGS: [f32; 17] = [4.5, 9.0, 14.0, 19.0, 24.5, 30.0, 36.0, 42.5, 49.5, 57.0, 65.0, 74.0, 85.0, 98.0, 113.0, 131.0, 153.0];
/// The point inside its head its skin's seen from, and the end of its snout.
const MIDDLE: V3 = [0.0, 0.785, -0.06];
const SNOUT: V3 = [0.0, 0.752, -0.300];
/// Its nose, and how wide it is each way.
const TIP: (V3, V3) = ([0.0, 0.757, -0.340], [0.037, 0.030, 0.031]);
/// An eye, on its left, and how big a ball it is.
const EYEBALL: V3 = [0.086, 0.857, -0.148];
const BALL: f32 = 0.036;
/// What its jaw turns about.
const HINGE: V3 = [0.0, 0.722, -0.140];

/// Its cheek on that side (+1 or -1), `up` of the way.
fn cheek(s: f32, up: f32) -> (V3, f32) {
    ([s * lerp(0.104, 0.110, up), lerp(0.734, 0.786, up), lerp(-0.090, -0.126, up)], lerp(0.046, 0.060, up))
}

/// What its head's skin is over, its cheeks `up` of the way: its skull, its snout, its cheeks, and a pad to each side of its nose.
fn head_of(up: f32) -> [(Lump, f32); 6] {
    let cheek = |s: f32| { let (c, r) = cheek(s, up); (Lump::Ball(c, [r; 3]), lerp(0.085, 0.060, up)) };
    let pad = |s: f32| (Lump::Ball([0.026 * s, 0.743, -0.270], [0.037, 0.031, 0.043]), 0.022);
    [(Lump::Ball([0.0, 0.80, -0.01], [0.20, 0.17, 0.18]), 0.01), (Lump::Cone([0.0, 0.780, -0.12], SNOUT, 0.090, 0.040), 0.085), cheek(1.0), cheek(-1.0), pad(1.0), pad(-1.0)]
}

/// Its head's skin with its cheeks down, and with them up: from the tip of its snout to the back of its neck.
static SKULL: LazyLock<[Vec<Vec<Corner>>; 2]> = LazyLock::new(|| {
    let ahead = norm(sub(SNOUT, MIDDLE));
    let over = norm(sub([0.0, 1.0, 0.0], mul(ahead, ahead[1])));
    [0.0, 1.0].map(|up| {
        let lumps = head_of(up);
        let skin = Skin { lumps: &lumps, from: MIDDLE };
        let mut rows = vec![vec![skin.at(ahead)]];
        for a in RINGS {
            let (s, c) = a.to_radians().sin_cos();
            // Its left's its right turned over.
            let half: Vec<Corner> = (0..=ROUND / 2).map(|i| {
                let (x, y) = (TAU * i as f32 / ROUND as f32).sin_cos();
                skin.at(add(mul(ahead, c), mul(add([x, 0.0, 0.0], mul(over, y)), s)))
            }).collect();
            rows.push((0..ROUND).map(|i| {
                let (k, over) = if i <= ROUND / 2 { (i, 1.0) } else { (ROUND - i, -1.0) };
                let (p, n) = half[k];
                ([p[0] * over, p[1], p[2]], [n[0] * over, n[1], n[2]])
            }).collect());
        }
        rows.push(vec![skin.at(mul(ahead, -1.0))]);
        rows
    })
});

/// Where it blushes, on its left, and how far from there: on the round of its cheek, out from its mouth and under its eye.
const FLUSH: (V3, f32) = ([0.122, 0.774, -0.148], 0.052);
const WARM_RINGS: usize = 7;

/// That much of its skin, a hair over it, in rings: with its cheeks down, and with them up.
static WARM: LazyLock<[Vec<Vec<Corner>>; 2]> = LazyLock::new(|| {
    let out = norm(sub(FLUSH.0, MIDDLE));
    let across = norm(cross([0.0, 1.0, 0.0], out));
    let tall = cross(out, across);
    [0.0, 1.0].map(|up| {
        let lumps = head_of(up);
        let skin = Skin { lumps: &lumps, from: MIDDLE };
        let at = |x: f32, y: f32| { let (p, n) = skin.under(add(FLUSH.0, add(mul(across, x), mul(tall, y)))); (add(p, mul(n, 0.0012)), n) };
        (0..=WARM_RINGS).map(|r| if r == 0 { vec![at(0.0, 0.0)] } else {
            (0..16).map(|i| { let (s, k) = (TAU * i as f32 / 16.0).sin_cos(); let r = FLUSH.1 * r as f32 / WARM_RINGS as f32; at(r * s, r * k) }).collect()
        }).collect()
    })
});

/// Its body and the chest on it, and what there is of a neck: one skin.
const TRUNK: Skin = Skin { lumps: &[(Lump::Ball([0.0, 0.40, 0.0], [0.27, 0.245, 0.235]), 0.01), (Lump::Ball([0.0, 0.55, -0.03], [0.2, 0.12, 0.18]), 0.05), (Lump::Ball([0.0, 0.65, 0.005], [0.115, 0.075, 0.110]), 0.05)], from: [0.0, 0.42, 0.0] };

static BODY: LazyLock<Vec<Vec<Corner>>> = LazyLock::new(|| {
    const N: usize = 30;
    let skin = TRUNK;
    let mut rows = vec![vec![skin.at([0.0, -1.0, 0.0])]];
    for up in [-70.0f32, -48.0, -29.0, -12.0, 4.0, 19.0, 32.0, 44.0, 56.0, 67.0, 78.0] {
        let (y, k) = up.to_radians().sin_cos();
        rows.push((0..N).map(|i| { let (s, c) = (TAU * i as f32 / N as f32).sin_cos(); skin.at([k * s, y, -k * c]) }).collect());
    }
    rows
});

/// Its body, arms and head, what it stands on (`legs`, from hip to knee to ankle), and what it has on.
pub(super) fn face(b: &mut Build, m: &Mouse, legs: &[(V3, V3, V3); 2], root: &Xf, torso: &Xf, head: &Xf, s: f32) {
    let look = Look::of(m);
    let rings = m.props.contains(&Prop::Rings);
    let lumps = head_of(look.cheeks);
    let skin = Skin { lumps: &lumps, from: MIDDLE };
    woven(b, &Put::by(torso).all(&BODY), true, |_, _| m.fur);
    skull(b, head, &look, m.fur);
    mouth(b, head, &look, &skin, m.fur);
    whiskers(b, head, &look, m.pose.ears, m.fur, s);
    ears(b, head, m.pose.ears, m.fur);
    eyes(b, root, head, &look, &skin, m.fur, rings);
    below(b, m, legs, root, torso, s);
    let hands = arms(b, m, torso, s);
    for p in &m.props {
        match p {
            Prop::Rings | Prop::Smile | Prop::Lids(_) | Prop::Cheeks(_) | Prop::Boots => {}
            Prop::HardHat => hard_hat(b, head, s),
            Prop::Stetson(n) => stetson(b, head, *n),
            Prop::TopHat(off) => top_hat(b, head, f32::from(*off) / 100.0),
            Prop::Cap => cap(b, head, LIME),
            Prop::FlatCap(c) => cap(b, head, *c),
            Prop::Sweatband(c) => sweatband(b, head, &skin, *c),
            Prop::Goggles(up) => goggles(b, head, f32::from(*up) / 100.0),
            Prop::Glasses => glasses(b, head),
            Prop::Headphones => headphones(b, head, s),
            Prop::Mic => mic(b, torso, hands[1], s),
            Prop::Pickaxe => pickaxe(b, torso, hands[1], s),
            Prop::Shirt(n) => shirt(b, torso, *n, s),
            Prop::Printed(n) => super::print::shirt(b, torso, *n, Level::Face, &[(0.240, 0.246), (0.25, 0.254), (0.30, 0.280), (0.36, 0.298), (0.42, 0.302), (0.47, 0.294), (0.53, 0.273), (0.58, 0.246), (0.62, 0.206), (0.648, 0.160), (0.664, 0.146)], (0.25, 0.58)),
            Prop::BowTie => {
                for side in [1.0f32, -1.0] {
                    let at = |x: f32, r: f32| (torso.p([x * side, 0.634 + 0.05 * x, -0.200]), r * s);
                    limb(b, &[at(0.0, 0.010), at(0.015, 0.012), at(0.030, 0.020), at(0.045, 0.027), at(0.058, 0.032), at(0.065, 0.029), at(0.069, 0.020), at(0.070, 0.0)], 14, |_| RED_TIE);
                }
                puff(b, torso, [0.0, 0.634, -0.202], [0.015, 0.017, 0.018], 3, shade(RED_TIE, 0.8));
            }
            Prop::Worn(w) => super::worn::worn(b, m, Level::Face, *w),
            _ => prop(b, *p, Level::Hero, m.fur, root, torso, head, &hands, s),
        }
    }
}

/// Fur of color `c`, `off` metres from where it blushes, which it does when it smiles.
fn flushed(c: Rgb, off: f32, look: &Look) -> Rgb {
    // On dark fur it's a dark pink.
    let light = c.iter().map(|v| f32::from(*v)).sum::<f32>() / 380.0;
    mix(c, shade(BLUSH, light.clamp(0.50, 1.0)), 0.46 * look.cheeks * lerp(0.30, 1.0, look.smile) * (1.0 - over(off, 0.0, FLUSH.1)))
}

/// Its fur, a touch lighter down its snout.
fn furred(fur: Rgb, p: V3) -> Rgb {
    shade(fur, 1.0 + 0.06 * over(-p[2], 0.15, 0.27))
}

/// Its head: one skin from the tip of its snout to the back of its neck, its cheeks in it, warm when they're up; and its nose.
fn skull(b: &mut Build, head: &Xf, look: &Look, fur: Rgb) {
    let [down, up] = &*SKULL;
    let on = Put::by(head);
    let skin: Vec<Vec<Corner>> = down.iter().zip(up).map(|(d, u)| d.iter().zip(u).map(|(d, u)| (between(d.0, u.0, look.cheeks), between(d.1, u.1, look.cheeks))).collect()).collect();
    woven(b, &on.all(&skin), true, |r, i| {
        let (a, z) = (&skin[r], &skin[r + 1]);
        furred(fur, mul(add(a[i % a.len()].0, z[(i + 1) % z.len()].0), 0.5))
    });
    if look.cheeks > 0.02 {
        // Where it's warm, in rings, each a little less so than the one in it.
        let [down, up] = &*WARM;
        for side in [1.0f32, -1.0] {
            let rows: Vec<Vec<Corner>> = down.iter().zip(up).map(|(d, u)| d.iter().zip(u).map(|(d, u)| {
                let (p, n) = (between(d.0, u.0, look.cheeks), between(d.1, u.1, look.cheeks));
                on.at(([p[0] * side, p[1], p[2]], [n[0] * side, n[1], n[2]]))
            }).collect()).collect();
            woven(b, &rows, true, |r, _| flushed(fur, FLUSH.1 * (r as f32 + 0.5) / WARM_RINGS as f32, look));
        }
    }
    // Its nose, which is over the end of that, with a shine on top.
    let (c, r) = TIP;
    puff(b, head, c, r, 4, NOSE);
    shine(b, |across, up| {
        let d = norm([-0.24 + 0.19 * across, 0.60 + 0.10 * up, -0.76 + 0.08 * up]);
        head.p([c[0] + r[0] * 1.03 * d[0], c[1] + r[1] * 1.03 * d[1], c[2] + r[2] * 1.03 * d[2]])
    }, head.p(c), mix(NOSE, GLINT, 0.85));
}

/// A round shine on something round: `at` has where a point of it is, from -1 to 1 across it and up it.
fn shine(b: &mut Build, at: impl Fn(f32, f32) -> V3, inside: V3, c: Rgb) {
    let ring: [V3; 12] = std::array::from_fn(|i| { let (s, k) = (TAU * i as f32 / 12.0).sin_cos(); at(s, k) });
    let mid = at(0.0, 0.0);
    for i in 0..6 {
        b.face([mid, ring[2 * i], ring[2 * i + 1], ring[(2 * i + 2) % 12]], inside, color(c).unlit());
    }
}

/// A flat shape of `pts` (an even number of them, in order round it), as bright as it is: a glass, a button.
fn fan(b: &mut Build, pts: &[V3], inside: V3, c: Rgb) {
    for i in (1..pts.len().saturating_sub(1)).step_by(2) {
        b.face([pts[0], pts[i], pts[i + 1], pts[(i + 2).min(pts.len() - 1)]], inside, color(c).unlit());
    }
}

/// Its mouth: the line of its lips round the end of its snout, its jaw under that, what's between them when it's open, a tongue and its two
/// front teeth. Shut, it's a line with two teeth over it.
fn mouth(b: &mut Build, head: &Xf, look: &Look, skin: &Skin, fur: Rgb) {
    const N: usize = 18;
    let (jaw, smile, on) = (look.jaw, look.smile, Put::by(head));
    // A corner of it, as it's seen from in front: how far out and how high.
    let corner = [lerp(lerp(0.070, 0.066, jaw), 0.090, smile), lerp(0.713, 0.758, smile)];
    let lip = |k: f32| -> Corner {
        // It dips to each side of the middle, and turns up at its ends.
        let dip = 0.004 * (1.0 - (k * 3.2).powi(2)).max(0.0);
        skin.seen(corner[0] * (k * FRAC_PI_2 * 0.92).sin() / 0.992, lerp(0.707, corner[1], k.abs().powf(lerp(2.6, 2.0, smile))) + dip)
    };
    let open = 0.52 * jaw + 0.15 * smile * (1.0 - jaw);
    // Where a point of its jaw goes: about the hinge, but for its ends, which are its lips'.
    let fall = |p: V3, held: f32| between(add(HINGE, turn(sub(p, HINGE), [-open, 0.0, 0.0])), p, held);
    let ks: Vec<f32> = (0..=N).map(|i| i as f32 / N as f32 * 2.0 - 1.0).collect();
    let half: Vec<Corner> = ks[N / 2..].iter().map(|k| lip(*k)).collect();
    let lips: Vec<Corner> = (0..=N).map(|i| if i >= N / 2 { half[i - N / 2] } else { let (p, n) = half[N / 2 - i]; ([-p[0], p[1], p[2]], [-n[0], n[1], n[2]]) }).collect();
    // The rim of the jaw, a little in from the lips and set back at the front, as a mouse's is; and rounder the wider it's open.
    let rim = |i: usize| -> V3 {
        let (k, p) = (ks[i], lips[i].0);
        let along = [p[0] * 0.97, p[1] - 0.0035 * (1.0 - k.powi(4)), p[2] + 0.014 * (1.0 - k * k)];
        let (s, c) = (k * FRAC_PI_2).sin_cos();
        between(along, [corner[0] * 0.94 * s, along[1], lerp(lips[0].0[2], -0.284, c.max(0.0).powf(0.85))], (0.6 + open * 5.0).min(1.0))
    };
    // Toward its corners a smile's only a line.
    let held = |i: usize| ks[i].abs().powf(lerp(4.0, 1.9, smile));
    let chin = [0.0, 0.664, -0.175];
    let rows: Vec<Vec<V3>> = (0..=6).map(|r| {
        let (s, c) = (r as f32 / 6.0 * FRAC_PI_2 * 0.94).sin_cos();
        (0..=N).map(|i| {
            let p = rim(i);
            // Its ends go in under the cheeks.
            let end = ks[i].abs().powi(10) * s;
            let p = fall([lerp(chin[0], p[0], c) * (1.0 - 0.5 * end), lerp(p[1], chin[1], s), lerp(chin[2], p[2], c) + 0.05 * end], held(i) * (1.0 - s));
            if end < 0.2 { skin.over(p, 0.004) } else { p }
        }).collect()
    }).collect();
    // Where it goes back into the rest of it, it's the same fur.
    let rows: Vec<Vec<Corner>> = faced(&rows, false).into_iter().enumerate().map(|(r, row)| row.into_iter().map(|c| on.at(if r > 3 { skin.into(c, 0.012) } else { c })).collect()).collect();
    woven(b, &rows, false, |r, _| shade(fur, [1.06, 1.05, 1.03, 1.01, 1.0][r.min(4)]));
    // Inside: over from the lips along the roof of it, down at the back, and forward again to the jaw. Toward its corners it's no depth at all.
    let deep = [0.0, 0.70, -0.175];
    let far = |i: usize| 0.62 * (1.0 - ks[i].abs().powf(1.5));
    let roof = |i: usize| { let (p, n) = skin.under(between(lips[i].0, deep, far(i))); add(p, mul(n, 0.003)) };
    let floor = |i: usize| { let (p, k) = (rim(i), far(i)); skin.over(fall([p[0] * (1.0 - 0.6 * k), p[1] - 0.026 * k, lerp(p[2], deep[2], k)], held(i)), 0.004) };
    let edge = |i: usize| { let (p, n) = lips[i]; add(p, mul(n, 0.0015)) };
    let row = |f: &dyn Fn(usize) -> V3| (0..=N).map(|i| head.p(f(i))).collect::<Vec<V3>>();
    let lining = [row(&edge), row(&roof), row(&floor), row(&|i| skin.over(fall(rim(i), held(i)), 0.0045))];
    // It's a crease in its fur at its ends.
    woven(b, &faced(&lining, false), false, |r, i| mix([MOUTH, shade(MOUTH, 0.55), shade(MOUTH, 1.15)][r.min(2)], shade(fur, 0.55), 0.9 * over((i as f32 + 0.5 - N as f32 / 2.0).abs() / (N as f32 / 2.0), 0.62, 0.95)));
    if open > 0.03 {
        let at = fall([0.0, 0.692, -0.228], 0.0);
        let tongue = Xf::about([0.0; 3], [FRAC_PI_2, 0.0, 0.0]).then(Xf::scaled([0.034, 0.017, 0.044])).then(Xf::about([0.0; 3], [-open, 0.0, 0.0])).then(Xf::moved(at)).then(*head);
        turned(b, &tongue, &round_to(1.0, 0.5, 4), 14, |_, _| TONGUE);
    }
    // Two front teeth, side by side: round at the corners, and as thick as a chisel is.
    let gum = lips[N / 2].0;
    for s in [1.0f32, -1.0] {
        let rows: Vec<Vec<Corner>> = [(-0.008f32, 1.0f32), (0.010, 1.0), (0.0165, 0.90), (0.0195, 0.55), (0.0205, 0.0)].iter().map(|(low, wide)| {
            let mid = [gum[0] + s * 0.0090, gum[1] - low, gum[2] + 0.0085 + 0.10 * low];
            if *wide == 0.0 {
                return vec![on.at((mid, [0.0, -1.0, 0.0]))];
            }
            (0..10).map(|i| {
                let (si, k) = (TAU * i as f32 / 10.0).sin_cos();
                let square = |v: f32| v.signum() * v.abs().powf(0.62);
                on.at((add(mid, [0.0086 * wide * square(si), 0.0, -0.0075 * lerp(1.0, *wide, 0.6) * square(k)]), norm([si, -(1.0 - wide) * 1.6, -k * 1.5])))
            }).collect()
        }).collect();
        woven(b, &rows, true, |_, _| TOOTH);
    }
}

/// Three whiskers a side, out from the pads by its nose: they go up with its ears, and with its smile.
fn whiskers(b: &mut Build, head: &Xf, look: &Look, ears: f32, fur: Rgb, s: f32) {
    // Pale on dark fur, and dark on pale.
    let c = if fur.iter().map(|v| u32::from(*v)).sum::<u32>() > 540 { mix(fur, [116, 104, 104], 0.75) } else { mix(fur, [250, 244, 236], 0.80) };
    let lift = 0.10 * ears.clamp(-1.0, 1.0) + 0.16 * look.smile;
    for side in [1.0f32, -1.0] {
        for (from, up, back, long) in [([0.050f32, 0.752f32, -0.278f32], 0.26f32, 0.10f32, 0.150f32), ([0.054, 0.743, -0.270], 0.02, 0.16, 0.170), ([0.051, 0.734, -0.262], -0.20, 0.20, 0.145)] {
            let path: [(V3, f32); 5] = std::array::from_fn(|i| {
                let k = i as f32 / 4.0;
                let out = long * k * (1.0 - 0.10 * k * k);
                // Straight out of it, and then they bow down with their own weight.
                (head.p([side * (from[0] + out), from[1] + (up + lift) * out - 0.022 * k * k, from[2] + (back + 0.35 * k) * out]), lerp(0.0019, 0.0006, k) * s)
            });
            limb(b, &path, 3, |_| c);
        }
    }
}

/// Its ears: dishes about their bases, pricked up (`e` 1) or drooped back and down (-1) as cast.rs has them, round at the rim and pink inside.
fn ears(b: &mut Build, head: &Xf, e: f32, fur: Rgb) {
    let e = e.clamp(-1.0, 1.0);
    let (back, out) = if e < 0.0 { (-0.6 * e, -0.5 * e) } else { (-0.15 * e, -0.15 * e) };
    for side in [1.0f32, -1.0] {
        let ear = Xf::moved([0.15 * side, 0.985, 0.01]).then(Xf::about([0.11 * side, 0.90, 0.01], [back, 0.0, -out * side])).then(*head);
        // From the middle of the dish out over the rim, and round behind to the middle of its back.
        let rings = [(0.0, 0.010), (0.036, 0.010), (0.064, 0.005), (0.083, -0.006), (0.094, -0.0155), (0.104, -0.0165), (0.112, -0.008), (0.115, 0.003), (0.108, 0.013), (0.070, 0.021), (0.0, 0.024)];
        turned(b, &ear, &rings, 24, |r, _| if r < 4 { EAR } else { fur });
    }
}

/// Its eyes: each a dark ball with a shine that stays where the light is however the head turns; an upper lid that comes down over it and a
/// lower one that its cheek pushes up into an arch. With `rings`, what's round them is clean.
fn eyes(b: &mut Build, root: &Xf, head: &Xf, look: &Look, skin: &Skin, fur: Rgb, rings: bool) {
    let (glad, on) = (look.glad(), Put::by(head));
    // The more it smiles, the less its upper lids have to do.
    let lids = look.lids * (1.0 - 0.45 * glad * (1.0 - look.lids));
    let shut = lids + (1.0 - lids) * look.blink;
    // Up and down round the ball, in degrees: where the upper lid's edge is and the lower's, and where they meet when it blinks.
    let meet = lerp(-34.0, 8.0, glad);
    let low = lerp(lerp(-62.0, -6.0, glad), meet - 2.0, look.blink.max(look.lids.powi(4)));
    let top = lerp(lerp(lerp(66.0, 80.0, glad), meet, lids), meet, look.blink);
    // Its cheek pushes that up in the middle most.
    let bow = 52.0 * glad * (1.0 - look.blink) * (1.0 - look.lids.powi(4));
    let lid = if rings { RING } else { fur };
    // Their edges are darker than they are, the upper one's most, as lashes make it; and shut, there's a line where they meet.
    let lash = mix(shade(lid, 0.52), EYE, 0.70 * shut.powi(3));
    let brim = shade(lid, 0.90);
    let light = norm(root.v([-0.42, 0.62, -0.66]));
    for side in [1.0f32, -1.0] {
        let c = [EYEBALL[0] * side, EYEBALL[1], EYEBALL[2]];
        // Its own space: ahead, out to its side and up; its outer end a little lower, the more the further it's shut.
        let g = norm([0.42 * side, 0.16, -1.0]);
        let flat = norm(sub([side, 0.0, 0.0], mul(g, g[0] * side)));
        let tall = cross(flat, g);
        let tall = if tall[1] < 0.0 { mul(tall, -1.0) } else { tall };
        let (sn, cs) = (0.06f32 + 0.10 * shut.max(glad)).sin_cos();
        let (u, v) = (sub(mul(flat, cs), mul(tall, sn)), add(mul(tall, cs), mul(flat, sn)));
        let way = |across: f32, up: f32| -> V3 {
            let ((sa, ca), (sp, cp)) = (across.to_radians().sin_cos(), up.to_radians().sin_cos());
            add(mul(u, sa), mul(add(mul(g, cp), mul(v, sp)), ca))
        };
        let out = |d: V3, r: f32| (add(c, mul(d, r)), d);
        if rings {
            // Where its goggles were, clean: on its skin, as far out as they went.
            let ring = |r: f32| (0..24).map(|i| {
                let (s, k) = (TAU * i as f32 / 24.0).sin_cos();
                let (p, n) = skin.under(add(c, add(mul(u, r * s), mul(v, r * k))));
                on.at((add(p, mul(n, 0.0045)), n))
            }).collect::<Vec<Corner>>();
            woven(b, &[ring(0.028), ring(0.037), ring(0.045), ring(0.053), ring(0.060)], true, |_, _| RING);
        }
        // The ball: black, and brown at its foot, where what light goes in comes out.
        let ball = Xf { m: [[u[0], v[0], -g[0]], [u[1], v[1], -g[1]], [u[2], v[2], -g[2]]], t: c }.then(*head);
        turned(b, &ball, &round_to(BALL, 0.55, 5), 16, |r, i| {
            let down = -(TAU * (i as f32 + 0.5) / 16.0).cos();
            mix(EYE, GLOW, if (1..4).contains(&r) { over(down, 0.1, 1.0) * [0.0, 0.35, 0.60, 0.30][r] } else { 0.0 })
        });
        if top - low > 14.0 {
            // The shine: as near the light as the ball's seen, and out from under the lid; and a small one across from it.
            let (gw, uw, vw) = (norm(head.v(g)), norm(head.v(u)), norm(head.v(v)));
            for (light, wide, col) in [(light, 15.0f32.min((top - low) * 0.27), GLINT), (norm(root.v([0.45, -0.30, -0.84])), 5.5, [190, 184, 192])] {
                let (x, y, z) = (dot(light, uw), dot(light, vw), dot(light, gw).max(0.35));
                let across = x.atan2((y * y + z * z).sqrt()).to_degrees().clamp(-40.0, 40.0);
                let up = y.atan2(z).to_degrees().min(48.0).min(top - wide - 5.0).max(low + wide + 4.0);
                shine(b, |x, y| head.p(out(way(across + wide * x / up.to_radians().cos(), up + wide * y), BALL * 1.015).0), head.p(c), col);
            }
        }
        // The lids: out of its skin and up over the ball to an edge as thick as they are, their ends in at the corners of the eye.
        for (edge, s) in [(top, 1.0f32), (low, -1.0)] {
            let r = BALL * if s > 0.0 { 1.10 } else { 1.07 };
            let ways: [f32; 11] = std::array::from_fn(|i| -88.0 + 17.6 * i as f32);
            let near = |a: f32| 1.0 - 0.05 * (a / 88.0).powi(4);
            // The lower one's as much of its cheek as that has pushed up.
            let wide = BALL * if s > 0.0 { 1.42 } else { lerp(1.36, 1.85, glad) };
            let foot = ways.map(|a| { let (sa, ca) = a.to_radians().sin_cos(); let (p, n) = skin.under(add(c, add(mul(u, sa * lerp(BALL * 1.40, wide, 0.4)), mul(v, s * ca * wide)))); (add(p, mul(n, -0.0012)), n) });
            let edge = |a: f32| if s > 0.0 { edge } else { (edge - bow * (a / 70.0).powi(2).min(1.0)).max(-70.0) };
            let rows: Vec<Vec<V3>> = (0..=5).map(|k| {
                let k = k as f32 / 5.0;
                ways.iter().zip(&foot).map(|(a, f)| {
                    let p = between(add(c, mul(way(*a, lerp(edge(*a) + 6.0 * s, 88.0 * s, k)), r * near(*a) * (1.0 + 0.10 * k))), f.0, over(k, 0.35, 1.0));
                    // What's under its cheek already comes out to that.
                    if s < 0.0 && k < 0.9 { skin.over(p, 0.0012 * (1.0 - k)) } else { p }
                }).collect()
            }).collect();
            let mut all = faced(&rows, false);
            for (k, row) in all.iter_mut().enumerate() {
                for (q, f) in row.iter_mut().zip(&foot) {
                    if dot(q.1, sub(q.0, c)) < 0.0 {
                        q.1 = mul(q.1, -1.0);
                    }
                    // The lower one's lit as the cheek it's part of, or it'd be a bag.
                    let own = k as f32 / 5.0;
                    q.1 = norm(between(q.1, f.1, if s > 0.0 { 0.15 + 0.85 * own } else { 0.55 + 0.45 * own }));
                    *q = on.at(*q);
                }
            }
            // Its edge, as it's seen from in front, and in to the ball.
            let across = |up: f32, r: f32| ways.iter().map(|a| on.at(out(way(*a, edge(*a) + up), r * near(*a)))).collect::<Vec<Corner>>();
            // Shut, the upper one's lashes lie down over the lower one, a line that's seen.
            let shut = if s > 0.0 { over(shut, 0.80, 1.0) } else { 0.0 };
            let mut brink = [all[0].clone(), across(0.0, r * 0.99), across(-lerp(s, 9.0, shut), BALL * lerp(0.98, 1.085, shut))];
            woven(b, &all, false, |k, i| {
                if rings {
                    return RING;
                }
                let p = mul(add(rows[k][i], rows[k + 1][i + 1]), 0.5);
                let d = sub([p[0] * side, p[1], p[2]], FLUSH.0);
                flushed(furred(fur, p), dot(d, d).sqrt(), look)
            });
            let down = norm(head.v(mul(v, -s)));
            brink[1].iter_mut().for_each(|k| k.1 = norm(add(k.1, mul(down, 0.8))));
            brink[2].iter_mut().for_each(|k| k.1 = down);
            woven(b, &brink, false, |_, i| mix(if s > 0.0 { lash } else { brim }, lid, ((i as f32 - 4.5) / 4.5).powi(6)));
        }
    }
}

// --- What it stands on, its arms and its hands --------------------------------------------------------------------------------

/// Its legs, its feet or its boots, and its tail, where cast.rs has them.
fn below(b: &mut Build, m: &Mouse, legs: &[(V3, V3, V3); 2], root: &Xf, torso: &Xf, s: f32) {
    let boots = m.props.contains(&Prop::Boots);
    for (side, (hip, knee, ankle)) in legs.iter().enumerate() {
        let sx = if side == 0 { 1.0 } else { -1.0 };
        let (h, k, a) = (root.p(*hip), root.p(*knee), root.p(*ankle));
        let (lo, hi) = (between(k, h, 0.45), between(k, a, 0.45));
        let mut leg = vec![(h, 0.062 * s), (lo, 0.060 * s)];
        leg.extend(bent(lo, k, hi, 3).map(|p| (p, 0.058 * s)));
        leg.extend([(hi, 0.056 * s), (a, 0.050 * s)]);
        limb(b, &leg, 10, |_| m.fur);
        let foot = Xf::about([0.0; 3], [-m.pose.legs[side].tap, -0.26 * sx, 0.0]).then(Xf::moved(add(*ankle, [0.0, -0.02, -0.04]))).then(*root);
        if boots {
            // A shaft wide at the top and open there, a foot with a toe to it, and a heel.
            let top = between(k, h, 0.35);
            limb(b, &[(between(k, h, 0.20), 0.058 * s), (top, 0.074 * s), (top, 0.082 * s), (between(top, a, 0.5), 0.070 * s), (a, 0.062 * s)], 14, |r| if r == 0 { shade(LEATHER, 0.5) } else { LEATHER });
            turned(b, &Xf::scaled([0.062, 0.048, 0.135]).then(Xf::moved([0.0, 0.012, -0.02])).then(foot), &round_to(1.0, 1.0, 8), 14, |_, _| LEATHER);
            limb(b, &[(foot.p([0.0, 0.02, 0.055]), 0.038 * s), (foot.p([0.0, -0.024, 0.055]), 0.036 * s), (foot.p([0.0, -0.0245, 0.055]), 0.0)], 10, |_| shade(LEATHER, 0.55));
        } else {
            turned(b, &Xf::scaled([0.06, 0.025, 0.10]).then(foot), &round_to(1.0, 1.0, 6), 10, |_, _| PALE);
        }
    }
    // The tail: back, down and up, swaying, and thinner as it goes.
    let mut at = [torso.p([0.0, 0.28, 0.22]); 5];
    for (k, w) in [[0.0, -0.4, 1.0], [0.0, -1.0, 0.6], [0.0, -0.2, 1.0], [0.0, 0.8, 0.6]].into_iter().enumerate() {
        let sway = m.pose.tail * (0.3 + 0.25 * k as f32);
        at[k + 1] = add(at[k], mul(norm(torso.v(turn(w, [0.0, sway, 0.0]))), 0.12 * s));
    }
    let tail: Vec<(V3, f32)> = (0..=12usize).map(|i| {
        // Between each two of those, the way the ones either side of them have it go.
        let (k, u) = ((i / 3).min(3), i as f32 / 3.0 - (i / 3).min(3) as f32);
        let (p, a, c, n) = (at[k.saturating_sub(1)], at[k], at[k + 1], at[(k + 2).min(4)]);
        let v = std::array::from_fn(|j| 0.5 * (2.0 * a[j] + (c[j] - p[j]) * u + (2.0 * p[j] - 5.0 * a[j] + 4.0 * c[j] - n[j]) * u * u + (3.0 * a[j] - p[j] - 3.0 * c[j] + n[j]) * u * u * u));
        (v, if i == 12 { 0.0 } else { lerp(0.022, 0.009, i as f32 / 12.0) * s })
    }).collect();
    limb(b, &tail, 6, |_| TAIL);
}

/// Its arms, round at the shoulder and the elbow, and its hands. Where each hand is and the way its forearm runs, for what's in it.
fn arms(b: &mut Build, m: &Mouse, torso: &Xf, s: f32) -> [(V3, V3); 2] {
    let sleeve = super::cast::sleeve(m).unwrap_or(m.fur);
    std::array::from_fn(|side| {
        let sx = if side == 0 { 1.0 } else { -1.0 };
        let shoulder = [SHOULDER[0] * sx, SHOULDER[1], SHOULDER[2]];
        let (target, pole) = m.pose.arms[side];
        let (el, wr) = elbow(target, pole);
        let (sh, el, wr) = (torso.p(shoulder), torso.p(add(shoulder, el)), torso.p(add(shoulder, wr)));
        let (upper, fore) = (norm(sub(el, sh)), norm(sub(wr, el)));
        let (a, c) = (sub(el, mul(upper, 0.075 * s)), add(el, mul(fore, 0.075 * s)));
        let mut path: Vec<(V3, f32)> = [(0.052, 0.0), (0.046, 0.024), (0.032, 0.041), (0.014, 0.051)].iter().map(|(k, r)| (sub(sh, mul(upper, k * s)), r * s)).collect();
        path.extend([(add(sh, mul(upper, 0.02 * s)), 0.053 * s), (a, 0.053 * s)]);
        path.extend(bent(a, el, c, 5).map(|p| (p, 0.053 * s)));
        path.extend([(c, 0.050 * s), (wr, 0.041 * s), (add(wr, mul(fore, 0.016 * s)), 0.028 * s)]);
        limb(b, &path, 12, |r| if r < 8 { sleeve } else { m.fur });
        hand(b, add(wr, mul(fore, 0.04 * s)), fore, m.pose.grips[side], sx, torso, s);
        (wr, fore)
    })
}

/// A mitten in its own space: its skin, and where its fingers part, a line each, a pair of points at a time.
struct Mitten {
    rows: Vec<Vec<Corner>>,
    lines: Vec<Vec<(V3, V3)>>,
}

/// A fist, an open hand, and one held up flat.
static HANDS: LazyLock<[Mitten; 3]> = LazyLock::new(|| {
    [(true, 0.0f32), (false, 0.033), (false, 0.026)].map(|(fist, thick)| {
        const N: usize = 14;
        let lumps = if fist {
            [(Lump::Ball([0.0, 0.0, -0.004], [0.044, 0.040, 0.042]), 0.01), (Lump::Ball([-0.002, -0.006, 0.014], [0.046, 0.038, 0.036]), 0.02)]
        } else {
            [(Lump::Ball([0.0, 0.0, -0.002], [0.045, thick, 0.042]), 0.01), (Lump::Ball([-0.004, -0.003, 0.044], [0.043, thick * 0.80, 0.045]), 0.03)]
        };
        let skin = Skin { lumps: &lumps, from: [0.0, 0.0, if fist { 0.002 } else { 0.018 }] };
        let mut rows = vec![vec![skin.at([0.0, 0.0, 1.0])]];
        for a in [18.0f32, 38.0, 58.0, 79.0, 101.0, 125.0, 152.0] {
            let (r, k) = a.to_radians().sin_cos();
            rows.push((0..N).map(|i| { let (p, q) = (TAU * i as f32 / N as f32).sin_cos(); skin.at([r * p, r * q, k]) }).collect());
        }
        // Held up flat, its wrist's bent, so what's behind it is seen.
        rows.push(vec![skin.at([0.0, 0.0, -1.0])]);
        // A fist's fingers part from its knuckles down; an open hand's over their ends, a little way down both its sides.
        let lines = [-0.018f32, 0.010].iter().map(|x| (0..=6).map(|i| {
            let k = i as f32 / 6.0;
            let a = if fist { lerp(-1.05, 0.90, k) } else { lerp(-0.80, 0.80, k) };
            let at = |x: f32| { let (p, n) = skin.at(sub([x, 0.060 * a.sin() * if fist { 1.0 } else { 0.62 }, skin.from[2] + 0.060 * a.cos()], skin.from)); add(p, mul(n, 0.0004)) };
            // To nothing at both its ends.
            let wide = 0.0017 * (4.0 * k * (1.0 - k)).sqrt() + 0.0001;
            (at(x - wide), at(x + wide))
        }).collect()).collect();
        Mitten { rows, lines }
    })
});

/// A hand at `c`, its forearm along `fore`: a mitten with a thumb, as `grip` has it (`sx`, +1 or -1, its side).
fn hand(b: &mut Build, c: V3, fore: V3, grip: Grip, sx: f32, torso: &Xf, s: f32) {
    // Its own space: x to its thumb, z along its fingers, y out of its back. A thumb's in toward the body, up, and ahead, as far as the forearm
    // lets it.
    let square = |v: V3, to: V3| sub(v, mul(to, dot(v, to)));
    let (x, z) = if let Grip::Palm(way) = grip {
        // Its broad side the way it's shown, its fingers as near up as that lets them.
        let way = norm(torso.v(way));
        let up = square(add(mul(fore, 0.6), mul(norm(torso.v([0.0, 1.0, 0.0])), 0.5)), way);
        let z = if dot(up, up) > 1e-3 { norm(up) } else { fore };
        (mul(cross(z, way), sx), z)
    } else {
        let to = square(norm(torso.v([-0.7 * sx, 0.5, -0.6])), fore);
        (norm(if dot(to, to) > 1e-2 { to } else { square(norm(torso.v([0.1, 1.0, 0.1])), fore) }), fore)
    };
    let y = mul(cross(z, x), sx);
    let xf = Xf { m: std::array::from_fn(|i| [x[i] * s, y[i] * s, z[i] * s]), t: c };
    let mitten = &HANDS[match grip {
        Grip::Fist | Grip::Point | Grip::Call => 0,
        Grip::Open => 1,
        Grip::Palm(_) => 2,
    }];
    woven(b, &Put::by(&xf).all(&mitten.rows), true, |_, _| PALE);
    for line in &mitten.lines {
        for w in line.windows(2) {
            b.face([xf.p(w[0].0), xf.p(w[0].1), xf.p(w[1].1), xf.p(w[1].0)], xf.p([0.0, 0.0, 0.010]), color(shade(PALE, 0.72)));
        }
    }
    let mut finger = |from: V3, to: V3, thick: f32| {
        let at = |k: f32| xf.p(between(from, to, k));
        limb(b, &[(at(0.0), thick * s), (at(0.55), thick * 1.06 * s), (at(0.80), thick * 0.95 * s), (at(0.93), thick * 0.64 * s), (at(1.0), 0.0)], 9, |_| PALE);
    };
    match grip {
        Grip::Point => {
            finger([0.012, 0.006, 0.016], [0.012, 0.004, 0.124], 0.0185);
            finger([0.030, -0.018, -0.002], [-0.012, -0.040, 0.034], 0.018);
        }
        Grip::Fist => finger([0.030, -0.018, -0.002], [-0.014, -0.042, 0.032], 0.019),
        Grip::Call => {
            finger([0.024, 0.0, 0.004], [0.094, 0.004, 0.048], 0.019);
            finger([-0.026, 0.0, 0.010], [-0.076, 0.004, 0.080], 0.017);
        }
        _ => finger([0.022, -0.004, -0.004], [0.084, -0.012, 0.036], 0.019),
    }
}

// --- What it has on -----------------------------------------------------------------------------------------------------------

/// `x`, for what's turned about a line straight up: its front's its top.
fn upright(x: Xf) -> Xf {
    Xf::about([0.0; 3], [FRAC_PI_2, 0.0, 0.0]).then(x)
}

/// A hard hat, a little back on its head: a shell with a rib over it from its lamp to its back, a brim, and its lamp, lit.
fn hard_hat(b: &mut Build, head: &Xf, s: f32) {
    let on = Xf::about([0.0; 3], [-0.03, 0.0, 0.0]).then(Xf::moved([0.0, 0.938, 0.002])).then(*head);
    let mut shell = round_to(1.0, 0.46, 7);
    shell.extend([(1.02, 0.0), (1.02, 0.10)]);
    turned(b, &upright(Xf::scaled([0.205, 0.126, 0.200])).then(on), &shell, 32, |_, _| HAZARD);
    turned(b, &upright(Xf::scaled([0.205, 0.126, 0.222]).then(Xf::moved([0.0, 0.0, -0.018]))).then(on), &[(0.97, -0.03), (1.14, 0.05), (1.155, 0.10), (1.145, 0.135), (0.94, 0.115)], 32, |_, _| shade(HAZARD, 0.95));
    let rib: Vec<(V3, f32)> = (0..=9).map(|i| { let (z, y) = (PI * lerp(-0.27, 0.46, i as f32 / 9.0)).sin_cos(); (on.p([0.0, 0.126 * y, 0.200 * z]), 0.014 * s) }).collect();
    limb(b, &rib, 8, |_| shade(HAZARD, 1.04));
    let lamp = Xf::about([0.0; 3], [0.12, 0.0, 0.0]).then(Xf::moved([0.0, 0.062, -0.190])).then(on);
    turned(b, &lamp, &[(0.030, -0.022), (0.038, -0.024), (0.040, -0.010), (0.034, 0.020)], 20, |_, _| BLACK);
    let ring: Vec<V3> = polygon(20, 0.032, 0.032).iter().map(|(x, y)| lamp.p([*x, *y, -0.021])).collect();
    fan(b, &ring, lamp.p([0.0, 0.0, 1.0]), LAMP);
}

/// A hat with a wide brim (`HATS`), as cast.rs has it: the brim rolled up at its sides, the crown pinched along the top, a band.
fn stetson(b: &mut Build, head: &Xf, n: u8) {
    const N: usize = 36;
    let c = HATS[usize::from(n) % HATS.len()];
    let ring = |rx: f32, rz: f32, y: f32, curl: f32| (0..N).map(|i| {
        let (s, k) = (TAU * i as f32 / N as f32).sin_cos();
        head.p([rx * s, y + curl * (s * s - 0.45), -0.01 - rz * k])
    }).collect::<Vec<V3>>();
    // From the crease in the crown out over its edge, down, and out along the brim; and back in under that.
    let crease: Vec<V3> = (0..N).map(|i| { let (s, k) = (TAU * i as f32 / N as f32).sin_cos(); head.p([0.0015 * s, 1.122 - 0.010 * k, -0.01 - 0.110 * k]) }).collect();
    let crown = [crease, ring(0.082, 0.135, 1.158, 0.05), ring(0.112, 0.150, 1.172, 0.05), ring(0.128, 0.158, 1.145, 0.03), ring(0.158, 0.170, 1.0, 0.0), ring(0.162, 0.172, 0.955, 0.0)];
    // The brim, out along its top, round its edge, and in again under that.
    let brim = [ring(0.150, 0.160, 0.957, 0.0), ring(0.24, 0.26, 0.948, 0.016), ring(0.33, 0.35, 0.952, 0.070), ring(0.405, 0.425, 0.958, 0.136), ring(0.411, 0.431, 0.952, 0.138), ring(0.403, 0.423, 0.946, 0.136), ring(0.33, 0.35, 0.940, 0.070), ring(0.24, 0.26, 0.936, 0.016), ring(0.150, 0.160, 0.945, 0.0)];
    woven(b, &faced(&crown, true), true, |r, _| if r == 0 { shade(c, 0.86) } else { c });
    woven(b, &faced(&brim, true), true, |r, _| if r < 5 { c } else { shade(c, 0.62) });
    // It's dark in there, and nobody sees out over its head.
    let down = head.v([0.0, -1.0, 0.0]);
    woven(b, &[brim[8].iter().map(|p| (*p, down)).collect(), vec![(head.p([0.0, 0.952, -0.01]), down)]], true, |_, _| shade(c, 0.30));
    let band = [ring(0.160, 0.174, 1.008, 0.0), ring(0.166, 0.177, 1.004, 0.0), ring(0.172, 0.182, 0.956, 0.0)];
    woven(b, &faced(&band, true), true, |_, _| if n == 1 { BRASS } else { [96, 44, 26] });
}

/// A top hat, `up` metres off its head: tossed up, it turns over as it goes.
fn top_hat(b: &mut Build, head: &Xf, up: f32) {
    let hat = upright(Xf::about([0.0; 3], [up * 2.5, 0.0, up])).then(Xf::moved([0.0, 0.95 + up, -0.01])).then(*head);
    let rings = [(0.0, 0.2), (0.118, 0.2), (0.124, 0.194), (0.118, 0.10), (0.120, 0.05), (0.121, 0.018), (0.196, 0.018), (0.201, 0.009), (0.196, 0.0), (0.0, 0.0)];
    turned(b, &hat, &rings.map(|(r, z)| (r, -z)), 36, |r, _| if r == 4 { LIME } else { BLACK });
}

/// A cap in `c`: a dome, a button on it, and a peak that dips at its sides.
fn cap(b: &mut Build, head: &Xf, c: Rgb) {
    let on = Xf::moved([0.0, 0.903, -0.008]).then(*head);
    turned(b, &upright(Xf::scaled([0.180, 0.124, 0.172])).then(on), &round_to(1.0, 0.52, 7), 32, |_, _| c);
    puff(b, &on, [0.0, 0.124, 0.0], [0.016, 0.008, 0.016], 2, shade(c, 0.8));
    for (low, k) in [(0.0f32, 1.0f32), (-0.004, 0.6)] {
        let rows: Vec<Vec<V3>> = (0..=3).map(|r| {
            let out = r as f32 / 3.0;
            (0..=8).map(|i| { let (s, k) = ((i as f32 / 8.0 - 0.5) * 2.0).sin_cos(); on.p([s * lerp(0.180, 0.172, out), 0.012 - 0.026 * s * s - 0.020 * out + low, -k * lerp(0.164, 0.292, out) + (1.0 - k) * 0.05 * out]) }).collect()
        }).collect();
        // Its top runs out from the cap, and what's under it back in.
        let rows = if low < 0.0 { rows.into_iter().rev().collect() } else { rows };
        woven(b, &faced(&rows, false), false, |_, _| shade(c, k));
    }
}

/// A sweatband, thick and soft, over its eyes and under its ears.
fn sweatband(b: &mut Build, head: &Xf, skin: &Skin, c: Rgb) {
    const N: usize = 32;
    let on = Put::by(head);
    // From its top edge to its foot: how far down it that is, and how thick it is there. It's higher over its eyes than at the back.
    let rows: Vec<Vec<V3>> = [(0.0f32, 0.0f32), (0.07, 0.011), (0.28, 0.017), (0.72, 0.017), (0.93, 0.011), (1.0, 0.0)].iter().map(|(down, thick)| {
        (0..N).map(|i| {
            let (s, k) = (TAU * i as f32 / N as f32).sin_cos();
            let (y, r) = lerp(45.0 + 19.0 * k, 24.0 + 18.5 * k, *down).to_radians().sin_cos();
            let (p, n) = skin.at([r * s, y, -r * k]);
            add(p, mul(n, *thick))
        }).collect()
    }).collect();
    woven(b, &on.all(&faced(&rows, true)), true, |_, _| c);
}

/// Where a glass over an eye is: its own space, its front the way it faces.
fn before_eye(head: &Xf, side: f32, up: f32, off: f32) -> Xf {
    let way = norm([0.30 * side, 0.20 + 0.63 * up, -0.95 + 0.46 * up]);
    let at = add([0.086 * side, 0.860 + 0.095 * up, -0.160 + 0.055 * up], mul(way, off));
    let r = norm(cross([0.0, 1.0, 0.0], mul(way, -1.0)));
    let u = cross(mul(way, -1.0), r);
    Xf { m: std::array::from_fn(|i| [r[i], u[i], -way[i]]), t: at }.then(*head)
}

/// Its goggles, `up` of the way up its forehead: glass in a leather cup over each eye, and the strap round behind its ears.
fn goggles(b: &mut Build, head: &Xf, up: f32) {
    const LEATHER: Rgb = [126, 84, 50];
    const GLASS: Rgb = [40, 58, 66];
    for side in [1.0f32, -1.0] {
        let x = before_eye(head, side, up, 0.012 + 0.024 * up);
        turned(b, &x, &[(0.0, -0.034), (0.046, -0.034), (0.052, -0.038), (0.061, -0.034), (0.066, 0.016)], 24, |r, _| if r == 0 { GLASS } else if r == 1 { BRASS } else { LEATHER });
        let p = |a: f32, r: f32| { let (s, k) = a.sin_cos(); x.p([r * s, r * k, -0.0352]) };
        for i in 0..3 {
            let a = -1.25 + 0.32 * i as f32;
            b.face([p(a, 0.030), p(a + 0.32, 0.030), p(a + 0.32, 0.038), p(a, 0.038)], x.p([0.0; 3]), color([190, 220, 226]).unlit());
        }
    }
    let y = 0.86 + 0.095 * up;
    let k = (1.0 - ((y - 0.80) / 0.17f32).powi(2)).max(0.1).sqrt();
    let rows: Vec<Vec<V3>> = [(0.017f32, 0.006f32), (0.012, 0.014), (-0.012, 0.014), (-0.017, 0.006)].map(|(h, out)| (0..=24).map(|i| {
        let (s, c) = (PI * (0.12 + 1.76 * i as f32 / 24.0)).sin_cos();
        head.p([(0.20 * k + out) * s, y + h, -0.01 - (0.18 * k + out) * c])
    }).collect()).to_vec();
    woven(b, &faced(&rows, false), false, |_, _| [70, 48, 34]);
}

/// The organ mouse's dark glasses: two round ones, a bridge, and arms back to its ears.
fn glasses(b: &mut Build, head: &Xf) {
    const FRAME: Rgb = [34, 34, 40];
    let mut inner = [[0.0; 3]; 2];
    for (k, side) in [1.0f32, -1.0].into_iter().enumerate() {
        let x = before_eye(head, side, 0.0, 0.039);
        turned(b, &x, &[(0.0, -0.003), (0.046, -0.003), (0.048, -0.006), (0.053, -0.002), (0.051, 0.004), (0.0, 0.004)], 26, |r, _| if r == 0 || r == 4 { [10, 10, 12] } else { FRAME });
        inner[k] = x.p([if side > 0.0 { -0.050 } else { 0.050 }, 0.012, 0.0]);
        limb(b, &[(x.p([0.051 * side, 0.010, 0.0]), 0.004), (head.p([0.185 * side, 0.875, -0.06]), 0.004), (head.p([0.195 * side, 0.880, 0.02]), 0.004)], 5, |_| FRAME);
    }
    limb(b, &[(inner[0], 0.004), (between(inner[0], inner[1], 0.5), 0.004), (inner[1], 0.004)], 5, |_| FRAME);
}

/// A microphone, up out of its fist: a black handle, a collar, and a round grille.
fn mic(b: &mut Build, torso: &Xf, (right, fore): (V3, V3), s: f32) {
    let foot = add(right, mul(fore, 0.02 * s));
    let up = norm(add(fore, torso.v([0.0, 1.0, 0.0])));
    let at = |k: f32| add(foot, mul(up, k * s));
    limb(b, &[(at(-0.05), 0.0), (at(-0.045), 0.012 * s), (at(0.13), 0.018 * s), (at(0.150), 0.021 * s)], 10, |_| BLACK);
    limb(b, &[(at(0.146), 0.023 * s), (at(0.150), 0.027 * s), (at(0.158), 0.027 * s), (at(0.162), 0.023 * s)], 10, |_| [150, 152, 160]);
    let ball = Xf { m: Xf::scaled([s; 3]).m, t: at(0.180) };
    puff(b, &ball, [0.0; 3], [0.031; 3], 3, [66, 66, 74]);
}

/// Its headphones: a padded band over its head behind its ears, and a cup on each side with a lime ring to it.
fn headphones(b: &mut Build, head: &Xf, s: f32) {
    let band: Vec<(V3, f32)> = (0..=14).map(|i| { let (y, x) = (PI * (0.04 + 0.92 * i as f32 / 14.0)).sin_cos(); (head.p([-0.206 * x, 0.82 + 0.176 * y, 0.02 + 0.052 * over(y, 0.10, 0.65)]), lerp(0.008, 0.015, over(y, 0.3, 1.0)) * s) }).collect();
    limb(b, &band, 8, |_| BLACK);
    for side in [1.0f32, -1.0] {
        let cup = Xf { m: [[0.0, 0.0, -side], [0.0, 1.0, 0.0], [side, 0.0, 0.0]], t: [0.2 * side, 0.80, 0.02] }.then(*head);
        let rings = [(0.0, -0.034), (0.036, -0.034), (0.044, -0.031), (0.049, -0.026), (0.056, -0.018), (0.062, -0.004), (0.062, 0.014), (0.050, 0.024)];
        turned(b, &cup, &rings, 24, |r, _| if r == 2 || r == 3 { LIME } else { BLACK });
    }
}

/// A miner's pick, up out of its fist: a handle that swells where it's held, and a head that's thick at the eye and bright at its points.
fn pickaxe(b: &mut Build, torso: &Xf, (right, fore): (V3, V3), s: f32) {
    let up = norm(add(fore, torso.v([0.0, 1.2, 0.0])));
    let foot = sub(right, mul(up, 0.08 * s));
    let at = |k: f32| add(foot, mul(up, k * s));
    limb(b, &[(at(-0.004), 0.0), (at(0.0), 0.017 * s), (at(0.02), 0.019 * s), (at(0.12), 0.0155 * s), (at(0.34), 0.0150 * s), (at(0.46), 0.0185 * s), (at(0.525), 0.0195 * s), (at(0.53), 0.0)], 12, |r| shade(HANDLE, [0.80, 1.0, 1.06, 1.0, 1.04, 0.92, 0.80][r.min(6)]));
    let across = cross(up, torso.v([1.0, 0.0, 0.0]));
    let across = if dot(across, across) > 0.25 { norm(across) } else { norm(torso.v([0.0, 0.0, 1.0])) };
    let head: Vec<(V3, f32)> = (0..=14).map(|i| {
        let k = i as f32 / 7.0 - 1.0;
        (add(at(0.5), add(mul(across, 0.215 * k * s), mul(up, -0.062 * k * k * s))), if k.abs() > 0.99 { 0.0 } else { (0.003 + 0.018 * (1.0 - k.abs())) * s })
    }).collect();
    limb(b, &head, 10, |r| mix(STEEL, [236, 238, 244], over((r as f32 - 6.5).abs(), 3.5, 6.5) * 0.8));
    limb(b, &[(at(0.468), 0.0), (at(0.47), 0.026 * s), (at(0.478), 0.029 * s), (at(0.522), 0.029 * s), (at(0.530), 0.026 * s), (at(0.532), 0.0)], 14, |_| shade(STEEL, 0.78));
}

/// Its shirt, one color in front and another behind, with a collar, and buttons down its front.
fn shirt(b: &mut Build, torso: &Xf, n: u8, s: f32) {
    let [front, behind] = SHIRTS[usize::from(n) % SHIRTS.len()];
    let on = Put::by(torso);
    let ahead = |i: usize| !(CLOTH / 4..CLOTH - CLOTH / 4).contains(&i);
    let [cloth, collar] = &*SHIRT;
    woven(b, &on.all(cloth), true, |_, i| if ahead(i) { front } else { behind });
    woven(b, &on.all(collar), true, |_, i| shade(if ahead(i) { front } else { behind }, 0.92));
    // Buttons that show on it: pearl, or its sleeves' color down a pale front.
    let button = if front.iter().map(|v| u32::from(*v)).sum::<u32>() > 660 { behind } else { PEARL };
    let (x, u) = (norm(torso.v([1.0, 0.0, 0.0])), norm(torso.v([0.0, 1.0, 0.0])));
    for (y, r) in [(0.60f32, 0.217f32), (0.52, 0.267), (0.44, 0.291), (0.355, 0.287)] {
        let c = torso.p(TRUNK.over([0.0, y, -r * 0.90 - 0.003], 0.013));
        let edge: Vec<V3> = polygon(10, 0.0085 * s, 0.0085 * s).iter().map(|(px, py)| add(c, add(mul(x, *px), mul(u, *py)))).collect();
        for i in [1, 3, 5, 7] {
            b.face([edge[0], edge[i], edge[i + 1], edge[i + 2]], torso.p([0.0, y, 0.0]), color(button));
        }
    }
}

/// A shirt, and its collar, `CLOTH` facets round: loose, but nowhere under its fur.
const CLOTH: usize = 32;
static SHIRT: LazyLock<[Vec<Vec<Corner>>; 2]> = LazyLock::new(|| {
    // Their rows run from the top down, so that they face out.
    let ring = |(y, r): (f32, f32), off: f32| (0..CLOTH).map(|i| { let (s, k) = (TAU * i as f32 / CLOTH as f32).sin_cos(); TRUNK.over([r * s, y, -r * k * 0.90], off) }).collect::<Vec<V3>>();
    let cloth = [(0.648f32, 0.150f32), (0.62, 0.196), (0.58, 0.236), (0.53, 0.263), (0.47, 0.284), (0.42, 0.292), (0.36, 0.288), (0.30, 0.270), (0.25, 0.243), (0.235, 0.232)].map(|c| ring(c, 0.010));
    let collar = [((0.668, 0.118), 0.003), ((0.680, 0.132), 0.012), ((0.664, 0.158), 0.022), ((0.636, 0.180), 0.018)].map(|(c, off)| ring(c, off));
    [faced(&cloth, true), faced(&collar, true)]
});

#[cfg(test)]
mod tests {
    use super::super::cast::{FUR, built, rest};
    use super::super::{Detail, Squeak};
    use super::*;

    fn mouse(pose: Squeak, props: &[Prop]) -> Mouse {
        Mouse { pose, fur: FUR, detail: Detail::Face, props: props.to_vec() }
    }

    /// The least and the most of what `m` takes up each way, at `level`.
    fn takes_up(m: &Mouse, level: Level) -> [(f32, f32); 3] {
        let faces = built(m, level, true);
        std::array::from_fn(|i| faces.iter().flat_map(|f| f.pts.iter().map(|p| p[i])).fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v))))
    }

    #[test]
    fn a_face_is_the_same_animal_as_a_hero() {
        for ears in [-1.0, 0.0, 1.0] {
            let mut q = rest([1.0, 0.0, -2.0], 0.4);
            (q.ears, q.nod, q.scale) = (ears, 0.2, 1.1);
            let m = mouse(q, &[]);
            for (a, b) in takes_up(&m, Level::Face).iter().zip(takes_up(&m, Level::Hero)) {
                assert!((a.0 - b.0).abs() < 0.035 && (a.1 - b.1).abs() < 0.035, "{a:?} against {b:?} with its ears at {ears}");
            }
        }
    }

    #[test]
    fn whatever_its_face_does_it_is_whole_and_within_its_budget() {
        for k in 0..64 {
            let at = |n: u32| if k >> n & 1 == 1 { 1.0f32 } else { 0.0 };
            let mut q = rest([0.0; 3], 0.0);
            (q.jaw, q.blink, q.ears, q.tilt) = (at(0), at(1), at(2) * 2.0 - 1.0, 0.3 * at(3));
            q.grips = [[Grip::Call, Grip::Point], [Grip::Fist, Grip::Palm([0.0, 0.0, -1.0])]][k & 1];
            let mut props = vec![Prop::Lids((at(4) * 100.0) as u8), Prop::Cheeks((at(5) * 100.0) as u8)];
            if k & 2 != 0 {
                props.push(Prop::Smile);
            }
            let faces = built(&mouse(q, &props), Level::Face, true);
            assert!(faces.len() <= Level::Face.budget(), "{} faces", faces.len());
            assert!(faces.iter().all(|f| (dot(f.n, f.n) - 1.0).abs() < 1e-3 && f.pts.iter().flatten().all(|v| v.is_finite() && v.abs() < 2.0)), "{q:?} {props:?}");
        }
    }

    #[test]
    fn what_it_wears_is_seen_from_every_side() {
        // From in front, from behind and from its left: as much of its middle as its shirt covers is its shirt's color.
        let blue = super::super::cast::sleeve(&mouse(rest([0.0; 3], 0.0), &[Prop::Shirt(1)])).unwrap_or_default();
        let faces = built(&mouse(rest([0.0; 3], 0.0), &[Prop::Shirt(1)]), Level::Face, true);
        for from in [[0.0, 0.0, -1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]] {
            let seen = faces.iter().filter(|f| f.mat.color == blue && dot(f.n, from) > 0.5 && (0.30..0.60).contains(&f.pts[0][1]) && f.pts[0][0].abs() < 0.30).count();
            assert!(seen > 8, "{seen} of its shirt from {from:?}");
        }
    }

    #[test]
    fn its_lids_come_down_over_its_eyes_and_a_blink_shuts_them() {
        // How much of its left eye's dark is seen from in front of it: what isn't behind a lid, on a grid.
        let seen = |props: &[Prop], blink: f32| {
            let mut q = rest([0.0; 3], 0.0);
            (q.blink, q.bend) = (blink, 0.0);
            let faces = built(&mouse(q, props), Level::Face, true);
            let cam = pms_draw::solid::Cam::new([0.087, 0.86, -0.6], [0.087, 0.86, 0.0], 12.0, 64, 64);
            let mut fr = pms_draw::solid::Frame::of(64, 64, vec![[255; 3]; 64 * 64], vec![f32::MAX; 64 * 64], vec![0; 64 * 64]);
            fr.draw(&faces, &cam, 1.0, &pms_draw::solid::Ctx { eye: cam.basis().0, ..Default::default() });
            fr.c.iter().filter(|c| c.iter().all(|v| *v < 30)).count()
        };
        let open = seen(&[Prop::Lids(0)], 0.0);
        let half = seen(&[Prop::Lids(45)], 0.0);
        assert!(open > 300 && half < open * 3 / 4 && half > open / 4, "{open} open, {half} half shut");
        assert!(seen(&[Prop::Lids(100)], 0.0) < open / 12 && seen(&[], 1.0) < open / 12, "{} {}", seen(&[Prop::Lids(100)], 0.0), seen(&[], 1.0));
        assert!(seen(&[Prop::Lids(0), Prop::Cheeks(100)], 0.0) < open, "its cheeks push the lower ones up");
    }
}
