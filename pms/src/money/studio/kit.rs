//! The studio's kit, over the 3D renderer's boxes (iss/solid.rs): faces of three and four corners, a box from one point to
//! another (an arm, a strap, a horn), shapes stood up from an outline (a head, a tie, the gold bull), solids through their
//! cross-sections (a wave of hair), bands round an axis (the desk's curve, the ON AIR ring), and the TVs' letters on a face.

use crate::iss::solid::{Face, Mat, Mesh, V3, add, cross, dot, mul, norm, sub};

/// A face, its corners in order round it, facing away from `inside`: u runs along its first edge and v along its last, for a
/// texture. A triangle is a face whose last two corners are one.
pub(super) fn quad(pts: [V3; 4], inside: V3, mat: Mat) -> Face {
    let mut n = cross(sub(pts[1], pts[0]), sub(pts[2], pts[0]));
    if dot(n, n) < 1e-12 {
        n = cross(sub(pts[2], pts[0]), sub(pts[3], pts[0]));
    }
    let mut n = norm(n);
    let mid = mul(add(add(pts[0], pts[1]), add(pts[2], pts[3])), 0.25);
    if dot(n, sub(mid, inside)) < 0.0 {
        n = mul(n, -1.0);
    }
    Face { pts, n, mat, obj: pts, id: 0 }
}

pub(super) fn tri(a: V3, b: V3, c: V3, inside: V3, mat: Mat) -> Face {
    quad([a, b, c, c], inside, mat)
}

/// A flat shape of corners in order round it (convex), facing away from `inside`: in fours, as few faces as it takes.
pub(super) fn flat(pts: &[V3], inside: V3, mat: Mat, out: &mut Mesh) {
    let mut i = 1;
    while i + 1 < pts.len() {
        let d = if i + 2 < pts.len() { pts[i + 2] } else { pts[i + 1] };
        out.push(quad([pts[0], pts[i], pts[i + 1], d], inside, mat));
        i += 2;
    }
}

/// A box from `a` to `b`, `w` across and `d` deep, its depth along `facing` (a way not along it): an arm, a strap, a horn.
pub(super) fn beam(a: V3, b: V3, w: f32, d: f32, facing: V3, mat: Mat) -> Mesh {
    let along = norm(sub(b, a));
    let mut s = cross(along, facing);
    if dot(s, s) < 1e-6 {
        s = cross(along, [1.0, 0.0, 0.0]);
        if dot(s, s) < 1e-6 {
            s = cross(along, [0.0, 0.0, 1.0]);
        }
    }
    let s = norm(s);
    let t = cross(s, along);
    let (s, t) = (mul(s, w / 2.0), mul(t, d / 2.0));
    let ring = |p: V3| [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(i, j): (f32, f32)| add(add(p, mul(s, i)), mul(t, j)));
    let (ea, eb) = (ring(a), ring(b));
    let mid = mul(add(a, b), 0.5);
    let mut out = Vec::with_capacity(6);
    for k in 0..4 {
        out.push(quad([ea[k], ea[(k + 1) % 4], eb[(k + 1) % 4], eb[k]], mid, mat));
    }
    out.push(quad(ea, mid, mat));
    out.push(quad(eb, mid, mat));
    out
}

/// A shape stood up from its outline: the outline (convex) across x and y, from `z0` to `z1`; its face at `z0` (toward the
/// front cameras, on -z) of `front`, the one at `z1` of `back`, and its sides of `side`.
pub(super) fn prism(outline: &[(f32, f32)], z0: f32, z1: f32, front: Mat, back: Mat, side: Mat) -> Mesh {
    let n = outline.len() as f32;
    let (cx, cy) = (outline.iter().map(|p| p.0).sum::<f32>() / n, outline.iter().map(|p| p.1).sum::<f32>() / n);
    let mid = [cx, cy, (z0 + z1) / 2.0];
    let at = |z: f32| outline.iter().map(|(x, y)| [*x, *y, z]).collect::<Vec<V3>>();
    let (a, b) = (at(z0), at(z1));
    let mut out = Vec::with_capacity(outline.len() + 4);
    flat(&a, mid, front, &mut out);
    flat(&b, mid, back, &mut out);
    for i in 0..outline.len() {
        let j = (i + 1) % outline.len();
        out.push(quad([a[i], a[j], b[j], b[i]], mid, side));
    }
    out
}

/// A solid through its cross-sections, in order, each a ring of as many corners as the others: its sides from each to the next
/// in triangles, each a facet of its own, and its two ends. Bent and twisted as the rings go: a wave of hair.
pub(super) fn loft(rings: &[Vec<V3>], ends: Mat, side: Mat) -> Mesh {
    let mut out = Vec::new();
    let mid = |r: &[V3]| mul(r.iter().fold([0.0; 3], |a, p| add(a, *p)), 1.0 / r.len().max(1) as f32);
    for w in rings.windows(2) {
        let inside = mul(add(mid(&w[0]), mid(&w[1])), 0.5);
        let n = w[0].len().min(w[1].len());
        for i in 0..n {
            let j = (i + 1) % n;
            out.push(tri(w[0][i], w[0][j], w[1][j], inside, side));
            out.push(tri(w[0][i], w[1][j], w[1][i], inside, side));
        }
    }
    if let (Some(first), Some(last)) = (rings.first(), rings.last()) {
        let inside = mid(&rings.iter().flatten().copied().collect::<Vec<_>>());
        flat(first, inside, ends, &mut out);
        flat(last, inside, ends, &mut out);
    }
    out
}

/// A box, `lo` to `hi`, every side `m`: the renderer's own, unoutlined.
pub(super) fn block(lo: V3, hi: V3, m: Mat) -> Mesh {
    crate::iss::solid::cube(lo, hi, crate::iss::solid::all(m), false)
}

/// Where a point at `a` radians round a curve of radius `r` about `c` is, at height `y`: 0 is in front of `c` (on -z), and
/// round toward +x from there.
pub(super) fn round(c: V3, r: f32, a: f32, y: f32) -> V3 {
    [c[0] + r * a.sin(), y, c[2] - r * a.cos()]
}

/// A band round a vertical axis through `c`, radius `r`, from height `y0` to `y1`, from `a0` to `a1` radians (as `round` has
/// them) in `n` faces: facing out, or in. `mat` is asked for each face by its number, for a texture's own numbers.
#[allow(clippy::too_many_arguments)]
pub(super) fn band(c: V3, r: f32, y0: f32, y1: f32, a0: f32, a1: f32, n: usize, outward: bool, mat: impl Fn(usize) -> Mat, out: &mut Mesh) {
    for i in 0..n {
        let (a, b) = (a0 + (a1 - a0) * i as f32 / n as f32, a0 + (a1 - a0) * (i + 1) as f32 / n as f32);
        let pts = [round(c, r, a, y0), round(c, r, b, y0), round(c, r, b, y1), round(c, r, a, y1)];
        let mid = (a + b) / 2.0;
        // Inside is toward the axis for a band facing out, and away from it for one facing in.
        let inside = if outward { [c[0], (y0 + y1) / 2.0, c[2]] } else { round(c, r * 2.0, mid, (y0 + y1) / 2.0) };
        out.push(quad(pts, inside, mat(i)));
    }
}

/// A flat ring (or a disc, `r0` 0) at height `y`, facing up or down, between radii `r0` and `r1`, from `a0` to `a1` in `n`.
#[allow(clippy::too_many_arguments)]
pub(super) fn annulus(c: V3, r0: f32, r1: f32, y: f32, a0: f32, a1: f32, n: usize, up: bool, mat: Mat, out: &mut Mesh) {
    let below = [c[0], y + if up { -1.0 } else { 1.0 }, c[2]];
    for i in 0..n {
        let (a, b) = (a0 + (a1 - a0) * i as f32 / n as f32, a0 + (a1 - a0) * (i + 1) as f32 / n as f32);
        let pts = [round(c, r0, a, y), round(c, r1, a, y), round(c, r1, b, y), round(c, r0, b, y)];
        let mut f = quad(pts, below, mat);
        if r0 <= 0.0 {
            f.pts = [pts[0], pts[1], pts[2], pts[2]];
            f.obj = f.pts;
        }
        out.push(f);
    }
}

/// Every face of `mesh` with `id`, for the outline round it.
pub(super) fn ided(mut mesh: Mesh, id: u16) -> Mesh {
    for f in &mut mesh {
        f.id = id;
    }
    mesh
}

/// Whether (`u`, `v`) of a face (v up from its bottom) is on a lit dot of `text` in the TVs' letters, laid across the middle of
/// it with a margin of `m` (a share of each way).
pub(super) fn lettered(text: &str, u: f32, v: f32, m: f32) -> bool {
    let n = text.chars().count() as f32;
    if n == 0.0 {
        return false;
    }
    let (cols, rows) = (n * 4.0 - 1.0, 5.0);
    let (x, y) = ((u - m) / (1.0 - 2.0 * m) * cols, (1.0 - v - m) / (1.0 - 2.0 * m) * rows);
    if x < 0.0 || y < 0.0 || x >= cols || y >= rows {
        return false;
    }
    let (cx, cy) = (x as usize, y as usize);
    let (ch, rx) = (cx / 4, cx % 4);
    rx < 3 && text.chars().nth(ch).is_some_and(|c| crate::tv::glyph(c)[cy] & (4 >> rx) != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iss::solid::color;

    #[test]
    fn faces_face_out() {
        let m = color([255, 0, 0]);
        let b = beam([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.2, 0.2, [0.0, 0.0, -1.0], m);
        assert_eq!(b.len(), 6);
        // Every face's normal points away from the beam's middle.
        for f in &b {
            let mid = mul(add(add(f.pts[0], f.pts[1]), add(f.pts[2], f.pts[3])), 0.25);
            assert!(dot(f.n, sub(mid, [0.0, 0.5, 0.0])) > 0.0);
        }
        let p = prism(&[(-1.0, -1.0), (1.0, -1.0), (1.2, 0.0), (1.0, 1.0), (-1.0, 1.0), (-1.2, 0.0)], -0.5, 0.5, m, m, m);
        assert!(p.iter().any(|f| f.n[2] < -0.99) && p.iter().any(|f| f.n[2] > 0.99));
        assert_eq!(p.len(), 2 + 2 + 6, "a cap of six corners is two faces of four");
        assert!(lettered("I", 0.5, 0.5, 0.0) && !lettered("I", 0.05, 0.5, 0.0));
    }
}
