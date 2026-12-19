//! Rays among the sets' faces: their triangles in a tree of boxes, as the processor walks it and as the graphics card does
//! (rays.wgsl, from the same numbers: `Tree::for_card`).

use super::*;

/// A triangle: its first corner, its two edges from it, and what it's part of (whoever built the tree says).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tri {
    pub a: V,
    pub e1: V,
    pub e2: V,
    pub what: u32,
}

/// A box of the tree: its least and most corners; a leaf's first triangle and how many (more than 0), or a branch's second child
/// (its first is the next box) and 0.
#[derive(Clone, Copy, Debug)]
struct Node {
    lo: V,
    hi: V,
    first: u32,
    count: u32,
}

/// What a ray met: how far along, which triangle, and where on it (its edges' shares: the corners' weights are 1 - u - v, u
/// and v).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Met {
    pub t: f32,
    pub tri: u32,
    pub u: f32,
    pub v: f32,
}

/// The triangles, in the tree's order, and the tree.
pub(crate) struct Tree {
    pub tris: Vec<Tri>,
    nodes: Vec<Node>,
}

/// How many triangles a leaf holds at most, and how deep the tree may go (the card's walk keeps a stack that deep).
const LEAF: usize = 4;
pub(crate) const DEEPEST: usize = 48;

impl Tree {
    /// The tree of `tris`.
    pub fn of(mut tris: Vec<Tri>) -> Tree {
        let mut nodes = Vec::with_capacity(2 * tris.len() / LEAF + 1);
        if !tris.is_empty() {
            let n = tris.len();
            split(&mut tris, 0, n, &mut nodes, 0);
        }
        Tree { tris, nodes }
    }

    /// The nearest triangle along `d` (of length 1) from `o`, nearer than `far`, facing either way.
    pub fn meet(&self, o: V, d: V, far: f32) -> Option<Met> {
        self.walk(o, d, far, false)
    }

    /// Whether anything's along `d` from `o` nearer than `far`.
    pub fn blocked(&self, o: V, d: V, far: f32) -> bool {
        self.walk(o, d, far, true).is_some()
    }

    fn walk(&self, o: V, d: V, far: f32, any: bool) -> Option<Met> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv = d.map(|c| if c.abs() > 1e-12 { 1.0 / c } else { 1e12f32.copysign(c) });
        let mut best: Option<Met> = None;
        let mut limit = far;
        let mut stack = [0u32; DEEPEST + 2];
        let mut top = 1;
        while top > 0 {
            top -= 1;
            let at = stack[top];
            let node = self.nodes[at as usize];
            if !hits_box(o, inv, node.lo, node.hi, limit) {
                continue;
            }
            if node.count > 0 {
                for i in node.first..node.first + node.count {
                    if let Some((t, u, v)) = hit(&self.tris[i as usize], o, d, limit) {
                        best = Some(Met { t, tri: i, u, v });
                        if any {
                            return best;
                        }
                        limit = t;
                    }
                }
            } else {
                stack[top] = node.first;
                stack[top + 1] = at + 1;
                top += 2;
            }
        }
        best
    }

    /// The tree as the card's shader reads it: each box two vec4s (its least corner and its first, its most corner and how many),
    /// each triangle three (its first corner and what it is, its edges).
    pub fn for_card(&self) -> (Vec<[f32; 4]>, Vec<[f32; 4]>) {
        let nodes = self.nodes.iter().flat_map(|n| [[n.lo[0], n.lo[1], n.lo[2], f32::from_bits(n.first)], [n.hi[0], n.hi[1], n.hi[2], f32::from_bits(n.count)]]).collect();
        let tris = self.tris.iter().flat_map(|t| [[t.a[0], t.a[1], t.a[2], f32::from_bits(t.what)], [t.e1[0], t.e1[1], t.e1[2], 0.0], [t.e2[0], t.e2[1], t.e2[2], 0.0]]).collect();
        (nodes, tris)
    }
}

/// The box round `tris`, a leaf if they're few, else split at the middle of the longest way their middles spread.
fn split(tris: &mut [Tri], from: usize, to: usize, nodes: &mut Vec<Node>, depth: usize) -> usize {
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    let mut mlo = [f32::MAX; 3];
    let mut mhi = [f32::MIN; 3];
    for t in &tris[from..to] {
        for p in [t.a, add(t.a, t.e1), add(t.a, t.e2)] {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let m = middle(t);
        for k in 0..3 {
            mlo[k] = mlo[k].min(m[k]);
            mhi[k] = mhi[k].max(m[k]);
        }
    }
    let at = nodes.len();
    nodes.push(Node { lo, hi, first: from as u32, count: (to - from) as u32 });
    if to - from <= LEAF || depth >= DEEPEST - 1 {
        return at;
    }
    let axis = (0..3).max_by(|a, b| (mhi[*a] - mlo[*a]).total_cmp(&(mhi[*b] - mlo[*b]))).unwrap_or(0);
    tris[from..to].sort_by(|a, b| middle(a)[axis].total_cmp(&middle(b)[axis]));
    let half = (from + to) / 2;
    split(tris, from, half, nodes, depth + 1);
    let second = split(tris, half, to, nodes, depth + 1);
    nodes[at].first = second as u32;
    nodes[at].count = 0;
    at
}

fn middle(t: &Tri) -> V {
    add(t.a, mul(add(t.e1, t.e2), 1.0 / 3.0))
}

/// Whether the ray from `o` (each way's reciprocal `inv`) passes through the box nearer than `far`.
fn hits_box(o: V, inv: V, lo: V, hi: V, far: f32) -> bool {
    let mut near = 0.0f32;
    let mut far = far;
    for k in 0..3 {
        let (a, b) = ((lo[k] - o[k]) * inv[k], (hi[k] - o[k]) * inv[k]);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    near <= far
}

/// Where the ray meets triangle `t`, if it does nearer than `far` (and further than a hair): how far, and where on it.
fn hit(t: &Tri, o: V, d: V, far: f32) -> Option<(f32, f32, f32)> {
    let p = cross(d, t.e2);
    let det = dot(t.e1, p);
    if det.abs() < 1e-10 {
        return None;
    }
    let inv = 1.0 / det;
    let s = sub(o, t.a);
    let u = dot(s, p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross(s, t.e1);
    let v = dot(d, q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let along = dot(t.e2, q) * inv;
    (along > 1e-4 && along < far).then_some((along, u, v))
}

/// A face's triangles (one if its last two corners are the same), each `what` the face's number times 2 and which half.
pub(crate) fn halves(f: &SetFace, face: u32) -> impl Iterator<Item = Tri> {
    let p = f.pts;
    let one = Tri { a: p[0], e1: sub(p[1], p[0]), e2: sub(p[2], p[0]), what: face * 2 };
    let two = (dot(sub(p[3], p[2]), sub(p[3], p[2])) > 1e-12).then_some(Tri { a: p[0], e1: sub(p[2], p[0]), e2: sub(p[3], p[0]), what: face * 2 + 1 });
    std::iter::once(one).chain(two)
}

/// Where on its face a ray met a triangle (`halves`'): its (u, v) as the face's corners have them.
pub(crate) fn on_face(m: &Met, what: u32) -> [f32; 2] {
    if what & 1 == 0 { [m.u + m.v, m.v] } else { [m.u, m.u + m.v] }
}

/// A number from 0 to 1 that's always the same for the same three (as gi.rs's, and the shaders').
pub(crate) fn dice(a: u32, b: u32, c: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B) ^ c.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^= h >> 16;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Two ways square to `n`, and to each other.
pub(crate) fn frame(n: V) -> (V, V) {
    let other = if n[0].abs() > 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let t = norm(cross(other, n));
    (t, cross(n, t))
}

/// The way out of a surface facing `n` for stratum (`i`, `j`) of `side` by `side`, at (`r1`, `r2`) in it, as likely as the
/// surface faces it (cosine-weighted).
pub(crate) fn out_of(n: V, i: u32, j: u32, side: u32, r1: f32, r2: f32) -> V {
    let (t, s) = frame(n);
    let phi = std::f32::consts::TAU * (i as f32 + r1) / side as f32;
    let r = ((j as f32 + r2) / side as f32).sqrt();
    let z = (1.0 - r * r).max(0.0).sqrt();
    norm(add(add(mul(t, r * phi.cos()), mul(s, r * phi.sin())), mul(n, z)))
}
