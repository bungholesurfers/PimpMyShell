//! What a place makes for its own mice (`Prop::Worn`): a coat, a wig, something in a hand. It's made where it's worn, of the shapes the rest of a
//! mouse is, so it's lit with it, has its outline, and is kept with it for as long as nothing about it changes.
//!
//! Everything's given in one of the mouse's own spaces (`Joints`): feet at y 0, facing -z, +x its left, as cast.rs has it at rest.

use super::cast::{Build, Level, Xf, joints_at};
use super::face::{self, Corner};
use super::{Mouse, Squeak};
use pms_draw::solid::{Mat, Rgb, V3, add, color, cross, dot, mul, norm, sub};

/// Something of a place's own: which it is (one is another's only if this and `with` are), what varies in it, in whatever it takes that for (an
/// angle, how far open, in percent), and who makes it.
#[derive(Clone, Copy)]
pub(crate) struct Worn {
    pub id: u16,
    pub with: [i16; 4],
    pub sew: fn(&mut Tailor),
}

impl PartialEq for Worn {
    fn eq(&self, other: &Worn) -> bool {
        (self.id, self.with) == (other.id, other.with)
    }
}

impl Eq for Worn {}

impl std::fmt::Debug for Worn {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Worn {} {:?}", self.id, self.with)
    }
}

/// Where a mouse's parts are, for its pose: the space it stands in, the one above its waist, and its head's; each arm's shoulder, elbow and wrist,
/// and each hand's space (from the middle of the fist, -z the way the forearm runs, y up as near as that lets it); left, then right. And its size.
#[derive(Clone, Copy)]
pub(crate) struct Joints {
    pub root: Xf,
    pub torso: Xf,
    pub head: Xf,
    pub arms: [[V3; 3]; 2],
    pub hands: [Xf; 2],
    pub s: f32,
}

/// Where the parts of a mouse in this pose are.
pub(crate) fn joints(q: &Squeak) -> Joints {
    joints_at(q, Level::Hero).1
}

/// A space at `at`, its front (-z) toward `front`, its top (y) as near `up` as that lets it, `s` times as big.
pub(crate) fn frame(at: V3, front: V3, up: V3, s: f32) -> Xf {
    let z = mul(norm(front), -1.0);
    let y = sub(up, mul(z, dot(up, z)));
    let y = norm(if dot(y, y) > 1e-6 { y } else { sub([0.0, 0.0, 1.0], mul(z, z[2])) });
    let x = cross(y, z);
    Xf { m: std::array::from_fn(|i| [x[i] * s, y[i] * s, z[i] * s]), t: at }
}

/// Who makes it: where the mouse's parts are, how finely it's built, its fur, what's asked for (`Worn::with`), and the shapes there are.
pub(crate) struct Tailor<'a> {
    b: &'a mut Build,
    pub j: Joints,
    pub level: Level,
    pub fur: Rgb,
    pub with: [i16; 4],
}

impl Tailor<'_> {
    /// How many facets go round something as thick as a head: fewer, the smaller the mouse is on the picture.
    pub fn round(&self) -> usize {
        match self.level {
            Level::Face => 28,
            Level::Hero => 16,
            Level::Mid => 10,
            _ => 6,
        }
    }

    /// Whether what's small on it can be seen: seams, buttons, stitches.
    pub fn close(&self) -> bool {
        self.level <= Level::Hero
    }

    /// A flat face of `pts` (in the world), facing away from `inside`, of `mat`; a triangle's last two corners are the same.
    pub fn flat(&mut self, pts: [V3; 4], inside: V3, mat: Mat) {
        self.b.face(pts, inside, mat);
    }

    /// The same, of light.
    pub fn light(&mut self, pts: [V3; 4], inside: V3, c: Rgb) {
        self.b.face(pts, inside, color(c).unlit());
    }

    /// A limb along `path` (in the world), each point of it so thick (0 at an end closes it), `n` round, in the color `c` has for each length.
    pub fn limb(&mut self, path: &[(V3, f32)], n: usize, c: impl Fn(usize) -> Rgb) {
        face::limb(self.b, path, n, c);
    }

    /// Something turned on a lathe: rings about the line along `x`'s z, its front toward -z, each so wide and so far along (0 wide closes it), in
    /// the color `c` has for a ring and how far round.
    pub fn turned(&mut self, x: &Xf, rings: &[(f32, f32)], n: usize, c: impl Fn(usize, usize) -> Rgb) {
        face::turned(self.b, x, rings, n, c);
    }

    /// A ball in `x`, its middle at `c`, as wide each way as `r`: open at its back.
    pub fn puff(&mut self, x: &Xf, c: V3, r: V3, n: usize, col: Rgb) {
        face::puff(self.b, x, c, r, n, col);
    }

    /// A sheet of cloth, rows of points in the world, shaded smooth: it faces whoever sees a row run from left to right and the next one under it.
    /// A row's ends are joined if it goes `round`; every row has as many points as the next.
    pub fn cloth(&mut self, rows: &[Vec<V3>], round: bool, c: impl Fn(usize, usize) -> Rgb) {
        face::woven(self.b, &face::faced(rows, round), round, c);
    }

    /// And one that's seen from both sides, `inner` on its other.
    pub fn both_sides(&mut self, rows: &[Vec<V3>], round: bool, c: impl Fn(usize, usize) -> Rgb, inner: Rgb) {
        let rows = face::faced(rows, round);
        face::woven(self.b, &rows, round, c);
        let back: Vec<Vec<Corner>> = rows.iter().rev().map(|r| r.iter().map(|(p, n)| (add(*p, mul(*n, -0.002)), mul(*n, -1.0))).collect()).collect();
        face::woven(self.b, &back, round, |_, _| inner);
    }

    /// A box in `x`, from `lo` to `hi`.
    pub fn slab(&mut self, x: &Xf, lo: V3, hi: V3, c: Rgb) {
        let mid = x.p(mul(add(lo, hi), 0.5));
        let p = |i: usize| x.p([if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] }]);
        for q in [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]] {
            self.b.face(q.map(p), mid, color(c));
        }
    }

    /// An outline (a ring of points in `x`'s plane of `y` and `z`, in order) as thick as from `from` to `to` along its x, its edges `edge`: what's
    /// cut from a plate. It's to be without a dent, or in pieces that are.
    pub fn plate(&mut self, x: &Xf, ring: &[(f32, f32)], from: f32, to: f32, c: Rgb, edge: Rgb) {
        let n = ring.len();
        if n < 3 {
            return;
        }
        let k = 1.0 / n as f32;
        let mid = ring.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0 * k, a.1 + p.1 * k));
        let heart = x.p([(from + to) / 2.0, mid.0, mid.1]);
        for side in [from, to] {
            let centre = x.p([side, mid.0, mid.1]);
            for i in 0..n {
                let (a, b) = (ring[i], ring[(i + 1) % n]);
                self.b.face([x.p([side, a.0, a.1]), x.p([side, b.0, b.1]), centre, centre], heart, color(c));
            }
        }
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            self.b.face([x.p([from, a.0, a.1]), x.p([from, b.0, b.1]), x.p([to, b.0, b.1]), x.p([to, a.0, a.1])], heart, color(edge));
        }
    }
}

/// `w`, made onto a mouse.
pub(super) fn worn(b: &mut Build, m: &Mouse, level: Level, w: Worn) {
    let j = joints_at(&m.pose, level).1;
    (w.sew)(&mut Tailor { b, j, level, fur: m.fur, with: w.with });
}

#[cfg(test)]
mod tests {
    use super::super::cast::{FUR, built, rest};
    use super::super::{Detail, Prop};
    use super::*;

    fn hat(t: &mut Tailor) {
        let (head, n, wide) = (t.j.head, t.round(), f32::from(t.with[0]) / 100.0);
        t.turned(&frame(head.p([0.0, 1.0, 0.0]), head.v([0.0, 1.0, 0.0]), head.v([0.0, 0.0, 1.0]), t.j.s), &[(0.0, -0.1), (wide, -0.1), (wide, 0.0)], n, |_, _| [200, 20, 20]);
    }

    #[test]
    fn what_a_place_makes_goes_where_its_mouse_goes() {
        let on = |at: V3, facing: f32, detail: Detail| {
            let bare = Mouse { pose: rest(at, facing), fur: FUR, detail, props: Vec::new() };
            let dressed = Mouse { props: vec![Prop::Worn(Worn { id: 1, with: [20, 0, 0, 0], sew: hat })], ..bare.clone() };
            let (a, b) = (built(&bare, Level::of(detail), true), built(&dressed, Level::of(detail), true));
            assert!(b.len() > a.len(), "{detail:?}");
            b[a.len()..].to_vec()
        };
        for detail in [Detail::Face, Detail::Hero, Detail::Chorus, Detail::Front] {
            let (here, there) = (on([0.0; 3], 0.0, detail), on([5.0, 1.0, 2.0], 0.0, detail));
            for (a, b) in here.iter().zip(&there) {
                for (p, q) in a.pts.iter().zip(&b.pts) {
                    let off = sub(sub(*q, *p), [5.0, 1.0, 2.0]);
                    assert!(dot(off, off) < 1e-6, "{detail:?}: {p:?} {q:?}");
                }
            }
            // It's on its head, and faces out from it.
            assert!(here.iter().all(|f| f.pts.iter().all(|p| p[1] > 0.9)), "{detail:?}");
            assert!(here.iter().all(|f| dot(f.n, sub(mul(f.pts.iter().fold([0.0; 3], |a, p| add(a, *p)), 0.25), [0.0, 0.9, 0.0])) > 0.0), "{detail:?}");
        }
        // The same is the same, and what varies makes it another.
        let w = |with| Worn { id: 1, with: [with, 0, 0, 0], sew: hat };
        assert!(w(20) == w(20) && w(20) != w(21));
    }

    #[test]
    fn a_hand_s_space_is_where_the_hand_is() {
        let mut q = rest([1.0, 0.0, 0.0], 0.7);
        q.arms[1] = ([-0.05, 0.05, -0.36], [-1.0, -1.0, 0.0]);
        let j = joints(&q);
        let [_, elbow, wrist] = j.arms[1];
        let fore = norm(sub(wrist, elbow));
        let to = norm(sub(j.hands[1].p([0.0, 0.0, -1.0]), j.hands[1].p([0.0; 3])));
        assert!(dot(fore, to) > 0.999 && dot(j.hands[1].v([0.0, 1.0, 0.0]), [0.0, 1.0, 0.0]) > 0.5);
        let off = sub(j.hands[1].t, add(wrist, mul(fore, 0.04)));
        assert!(dot(off, off) < 1e-9);
        // A space faces the way it's told to.
        let f = frame([1.0, 2.0, 3.0], [0.0, 0.0, -2.0], [0.0, 1.0, 0.0], 2.0);
        assert_eq!(f.p([1.0, 1.0, -1.0]), [3.0, 4.0, 1.0]);
    }
}
