//! The space trade's brands, as the world the park's in has them: parodies, each of our own letters and shapes. WORM is ours for
//! the space agency (flag.rs's logotype, in the manner of the 1975 worm); JPEEL its lab's, red letters on a tower's roof under the
//! Earth as the home shot has it; SpaceSex's billboard by the landing pad, its swoosh over the last of its letters; Blue Ball's
//! tower, its name on its front and its ball on its roof. And WORM stickers on the ramps and the kiosk, as skaters put up.
//!
//! All of it flat faces in flat colors, built of strokes (crate::feed's stroke letters, the worm's own lines): nothing new for the
//! graphics card's twins. The signs light themselves (unlit, as a sign's lit from inside), so they're never lightmapped and cost
//! the light's bake nothing but what they shadow; the stickers are painted on, and the light's on them as on the ramp. Logos are
//! art, not text: they're never translated.

use std::f32::consts::{PI, TAU};

use pms_draw::solid::{Mat, Mesh, Rgb, Side, V3, add, all, color, cross, cube, dot, mul, one, sub};
use super::flag::{Lines, WORM_HALF, WORM_WIDE, worm_lines};
use super::park::{STEEL, face};

/// The worm's red, and the white it's on.
const WORM_RED: Rgb = [224, 48, 36];
const WORM_WHITE: Rgb = [240, 240, 244];
/// JPEEL's red, deeper than the worm's.
const JPEEL_RED: Rgb = [206, 26, 38];
const SIGN_BLACK: Rgb = [18, 18, 22];
const BALL_BLUE: Rgb = [30, 86, 200];
const BALL_NAVY: Rgb = [14, 30, 74];

/// JPEEL's tower, under the Earth from the home shot, its sign between his helmet and the Earth there: where its foot's middle
/// is, how wide, deep and tall.
pub(super) const JPEEL_AT: V3 = [-9.0, 0.0, 152.0];
const JPEEL_TOWER: (f32, f32, f32) = (12.0, 9.0, 17.0);
/// SpaceSex's billboard, in front of the landing pad: the middle of its foot.
const SPACESEX_AT: V3 = [-60.0, 0.0, 139.0];
/// Blue Ball's tower (dress.rs's block, as it stands there): its foot's middle, how wide, deep and tall.
const BALL_TOWER: (V3, f32, f32, f32) = ([-50.0, 0.0, 178.0], 16.0, 10.0, 18.0);
/// The block WORM's sign hangs on (dress.rs's, as it stands there).
const WORM_BLOCK: (V3, f32, f32, f32) = ([12.0, 0.0, 140.0], 14.0, 10.0, 13.0);

/// A flat place to build on: where its (0, 0) is, the ways across and up it, and the way it faces.
#[derive(Clone, Copy)]
pub(super) struct Wall {
    pub at: V3,
    pub across: V3,
    pub up: V3,
    pub n: V3,
}

impl Wall {
    /// Upright, facing the park (-z), read from the park left to right, its (0, 0) at `at`.
    pub(super) fn facing_park(at: V3) -> Wall {
        Wall { at, across: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], n: [0.0, 0.0, -1.0] }
    }

    pub(super) fn point(&self, p: [f32; 2], lift: f32) -> V3 {
        add(add(add(self.at, mul(self.across, p[0])), mul(self.up, p[1])), mul(self.n, lift))
    }

    /// A convex outline on it (in metres on it), `lift` off it, as faces fanned from its first corner, wound to face its way.
    pub(super) fn fill(&self, outline: &[[f32; 2]], lift: f32, mat: Mat, out: &mut Mesh) {
        if outline.len() < 3 {
            return;
        }
        let mut pts: Vec<V3> = outline.iter().map(|p| self.point(*p, lift)).collect();
        if dot(cross(sub(pts[1], pts[0]), sub(pts[2], pts[0])), self.n) < 0.0 {
            pts.reverse();
        }
        let mut i = 1;
        while i + 1 < pts.len() {
            let last = if i + 2 < pts.len() { pts[i + 2] } else { pts[i + 1] };
            out.push(face([pts[0], pts[i], pts[i + 1], last], self.n, mat));
            i += 2;
        }
    }
}

/// What of a convex outline is between `lo` and `hi` up.
fn cut(outline: &[[f32; 2]], lo: f32, hi: f32) -> Vec<[f32; 2]> {
    let keep = |pts: &[[f32; 2]], inside: &dyn Fn([f32; 2]) -> bool, edge: f32| -> Vec<[f32; 2]> {
        let mut out = Vec::new();
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            if inside(a) {
                out.push(a);
            }
            if inside(a) != inside(b) {
                let t = (edge - a[1]) / (b[1] - a[1]);
                out.push([a[0] + (b[0] - a[0]) * t, edge]);
            }
        }
        out
    };
    let low = keep(outline, &|p| p[1] >= lo, lo);
    keep(&low, &|p| p[1] <= hi, hi)
}

/// A disc's outline, `r` round `c`.
pub(super) fn disc(c: [f32; 2], r: f32) -> Vec<[f32; 2]> {
    (0..10).map(|i| i as f32 / 10.0 * TAU).map(|a| [c[0] + r * a.cos(), c[1] + r * a.sin()]).collect()
}

/// Strokes on `wall`, `half` to either side of each line (its points in metres on the wall, and whether it goes round), `lift`
/// off it: mitred where they turn gently, a disc's worth of join where they turn hard, round at their ends if `round`, and cut
/// level where they run past `clip` (the least and most up, as the worm's are at its baseline and cap line).
#[allow(clippy::too_many_arguments)]
fn strokes(wall: &Wall, lines: &[(Vec<[f32; 2]>, bool)], half: f32, lift: f32, round: bool, clip: Option<(f32, f32)>, mat: Mat, out: &mut Mesh) {
    let (lo, hi) = clip.unwrap_or((f32::MIN, f32::MAX));
    let mut put = |outline: Vec<[f32; 2]>| wall.fill(&cut(&outline, lo, hi), lift, mat, out);
    for (line, closed) in lines {
        let mut pts = line.clone();
        pts.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-5);
        if *closed && pts.len() > 2 && (pts[0][0] - pts[pts.len() - 1][0]).hypot(pts[0][1] - pts[pts.len() - 1][1]) < 1e-5 {
            pts.pop();
        }
        if pts.len() == 1 {
            put(disc(pts[0], half));
            continue;
        }
        let n = pts.len();
        let segs = if *closed { n } else { n - 1 };
        let normal = |i: usize| {
            let (a, b) = (pts[i % n], pts[(i + 1) % n]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = dx.hypot(dy).max(1e-9);
            [-dy / l, dx / l]
        };
        // At each point, how far either side the strokes that meet there go: the one before's, the one after's (the same where
        // they're mitred).
        let mut ends = vec![([0.0f32; 2], [0.0f32; 2]); n];
        for (j, end) in ends.iter_mut().enumerate() {
            let before = (*closed || j > 0).then(|| normal((j + segs - 1) % segs));
            let after = (*closed || j + 1 < n).then(|| normal(j % segs));
            *end = match (before, after) {
                (Some(a), Some(b)) if a[0] * b[0] + a[1] * b[1] >= 0.5 => {
                    let m = [a[0] + b[0], a[1] + b[1]];
                    let l = m[0].hypot(m[1]);
                    let m = [m[0] / l, m[1] / l];
                    let k = half / (m[0] * a[0] + m[1] * a[1]);
                    ([m[0] * k, m[1] * k], [m[0] * k, m[1] * k])
                }
                (Some(a), Some(b)) => {
                    put(disc(pts[j], half));
                    ([a[0] * half, a[1] * half], [b[0] * half, b[1] * half])
                }
                (Some(a), None) | (None, Some(a)) => {
                    let o = [a[0] * half, a[1] * half];
                    (o, o)
                }
                (None, None) => ([0.0; 2], [0.0; 2]),
            };
        }
        for i in 0..segs {
            let (j, k) = (i, (i + 1) % n);
            let (a, b) = (pts[j], pts[k]);
            let (oa, ob) = (ends[j].1, ends[k].0);
            put(vec![[a[0] - oa[0], a[1] - oa[1]], [b[0] - ob[0], b[1] - ob[1]], [b[0] + ob[0], b[1] + ob[1]], [a[0] + oa[0], a[1] + oa[1]]]);
        }
        if round && !*closed {
            put(disc(pts[0], half));
            put(disc(pts[n - 1], half));
        }
    }
}

/// How words are set in the stroke letters: the capitals' height (metres), the strokes' weight and the room between letters (of
/// the capitals' height), and how far they lean (across for each up).
#[derive(Clone, Copy)]
pub(super) struct Set {
    pub cap: f32,
    pub weight: f32,
    pub gap: f32,
    pub lean: f32,
}

impl Set {
    /// Each letter of `text`'s strokes, from (0, 0) at its baseline's left, in metres; and how wide it is.
    pub(super) fn lines(&self, text: &str) -> (Lines, f32) {
        let k = self.cap / 10.0;
        let half = self.weight * self.cap / 2.0;
        let (mut pen, mut out, mut any) = (0.0, Vec::new(), false);
        for c in text.chars() {
            let Some((wide, strokes)) = crate::feed::sans::pen(c) else {
                pen += 0.4 * self.cap;
                continue;
            };
            for (points, _) in strokes {
                let line = points.iter().map(|&(x, y)| {
                    let up = (10.0 - y) * k;
                    [pen + half + x * k + self.lean * up, up]
                });
                out.push((line.collect(), false));
            }
            pen += wide * k + 2.0 * half + self.gap * self.cap;
            any = true;
        }
        (out, if any { pen - self.gap * self.cap } else { 0.0 })
    }

    /// `text` on `wall`, its baseline's middle at `mid` (metres on the wall), `lift` off it.
    pub(super) fn words(&self, wall: &Wall, text: &str, mid: [f32; 2], lift: f32, mat: Mat, out: &mut Mesh) {
        // Read from in front of it, the way across is to the right: else it'd be a mirror's.
        #[cfg(test)]
        assert!(dot(cross(wall.across, wall.up), wall.n) < 0.0, "{text} reads backwards");
        let (lines, wide) = self.lines(text);
        let moved: Lines = lines.into_iter().map(|(l, c)| (l.into_iter().map(|p| [p[0] + mid[0] - wide / 2.0, p[1] + mid[1]]).collect(), c)).collect();
        strokes(wall, &moved, self.weight * self.cap / 2.0, lift, true, None, mat, out);
    }
}

/// The worm on `wall`, its baseline's middle at `mid`, `cap` tall, `lift` off it, its strokes `bold` (of a cap) heavier each side.
fn worm(wall: &Wall, mid: [f32; 2], cap: f32, lift: f32, bold: f32, mat: Mat, out: &mut Mesh) {
    let left = mid[0] - WORM_WIDE * cap / 2.0;
    let lines: Lines = worm_lines(6).into_iter().map(|(l, c)| (l.into_iter().map(|p| [left + p[0] * cap, mid[1] + p[1] * cap]).collect(), c)).collect();
    strokes(wall, &lines, (WORM_HALF + bold) * cap, lift, false, Some((mid[1], mid[1] + cap)), mat, out);
}

/// A box's outline round at its corners, `r` round: from (x0, y0) to (x1, y1).
pub(super) fn rounded(x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> Vec<[f32; 2]> {
    let r = r.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0);
    let corners = [(x1 - r, y1 - r, 0.0), (x0 + r, y1 - r, 0.5 * PI), (x0 + r, y0 + r, PI), (x1 - r, y0 + r, 1.5 * PI)];
    corners.iter().flat_map(|&(cx, cy, a0)| (0..=3).map(move |i| a0 + 0.5 * PI * i as f32 / 3.0).map(move |a| [cx + r * a.cos(), cy + r * a.sin()])).collect()
}

/// A WORM sticker on a wall facing the park, its middle at `c`, its letters `cap` tall: white, round at its corners, the worm on it.
fn sticker(c: V3, cap: f32, out: &mut Mesh) {
    let wall = Wall::facing_park(c);
    let (w, h) = (WORM_WIDE * cap / 2.0 + 0.35 * cap, 0.85 * cap);
    wall.fill(&rounded(-w, -h, w, h, 0.3 * cap), 0.012, color(WORM_WHITE), out);
    worm(&wall, [0.0, -cap / 2.0], cap, 0.02, 0.0, color(WORM_RED), out);
}

/// JPEEL's letters, each as convex pieces in caps (x across from its left, y up from the baseline), and how wide it is: heavy and
/// upright as the lab's, in the manner of its mark (stems a third of the cap, bars a quarter), our own: the J's hook cut on the
/// slant at its end; the P's bowl big and round, down to a quarter of the cap, a notch cut under it by the stem; the E's and the
/// L's foot cut on the slant at their ends, their stems' foot swept round at the back.
fn jpeel_letter(c: char) -> (f32, Vec<Vec<[f32; 2]>>) {
    // A stem's foot, swept round at its back, from (0, 0.57) down to the baseline: the stem `w` wide.
    let swept = |w: f32| vec![[w, 0.0], [w, 1.0], [0.0, 1.0], [0.0, 0.57], [0.01, 0.4], [0.03, 0.25], [0.06, 0.12], [0.1, 0.025], [0.15, 0.008]];
    match c {
        'J' => (1.0, vec![vec![[0.67, 0.0], [0.75, 0.0], [0.88, 0.03], [0.96, 0.1], [1.0, 0.2], [1.0, 1.0], [0.67, 1.0]], vec![[0.0, 0.0], [0.67, 0.0], [0.67, 0.25], [0.13, 0.25]]]),
        'P' => (1.125, vec![
            vec![[0.0, 0.0], [0.333, 0.0], [0.333, 1.0], [0.0, 1.0]],
            vec![[0.333, 0.745], [0.87, 0.745], [0.87, 1.0], [0.333, 1.0]],
            vec![[0.87, 0.255], [0.95, 0.26], [1.04, 0.3], [1.1, 0.37], [1.125, 0.45], [1.125, 0.8], [1.1, 0.88], [1.04, 0.95], [0.95, 0.99], [0.87, 1.0]],
            vec![[0.48, 0.255], [0.87, 0.255], [0.87, 0.5], [0.34, 0.5]],
        ]),
        'E' => (0.97, vec![swept(0.32), vec![[0.32, 0.75], [0.95, 0.75], [0.83, 1.0], [0.32, 1.0]], vec![[0.32, 0.39], [0.84, 0.39], [0.73, 0.62], [0.32, 0.62]], vec![[0.15, 0.0], [0.97, 0.0], [0.85, 0.25], [0.3, 0.25]]]),
        _ => (0.98, vec![swept(0.296), vec![[0.15, 0.0], [0.98, 0.007], [0.86, 0.265], [0.296, 0.265]]]),
    }
}

/// JPEEL's mark on `wall`, its baseline's middle at `mid`, `cap` tall, `lift` off it: how wide it is, laid out as the lab's are
/// spaced (closer after the J, wider round the P's bowl).
fn jpeel_mark(wall: &Wall, mid: [f32; 2], cap: f32, lift: f32, mat: Mat, out: &mut Mesh) -> f32 {
    let gaps = [0.11, 0.17, 0.12, 0.12, 0.0];
    let wide: f32 = "JPEEL".chars().zip(gaps).map(|(c, g)| jpeel_letter(c).0 + g).sum::<f32>() * cap;
    let mut pen = mid[0] - wide / 2.0;
    for (c, gap) in "JPEEL".chars().zip(gaps) {
        let (w, pieces) = jpeel_letter(c);
        for piece in pieces {
            let outline: Vec<[f32; 2]> = piece.iter().map(|p| [pen + p[0] * cap, mid[1] + p[1] * cap]).collect();
            wall.fill(&outline, lift, mat, out);
        }
        pen += (w + gap) * cap;
    }
    wide
}

/// JPEEL's tower: a podium with its lobby lit behind glass and a canopy over the way in; four floors over it, each a band of
/// windows between fins, some lit and some not, under a crown with the lab's red in it; its name on its roof on a steel frame, the
/// lab's way, red over white, JET PEE LABORATORY under it; a mast on its roof with its red light. And beside it, the lab's dish,
/// up on its yoke, listening to the sky over the park.
fn jpeel(out: &mut Mesh) {
    let (w, d, h) = JPEEL_TOWER;
    let [cx, _, cz] = JPEEL_AT;
    let (x0, x1, z0, z1) = (cx - w / 2.0, cx + w / 2.0, cz - d / 2.0, cz + d / 2.0);
    let (glass, spandrel, fin, white) = ([40, 52, 70], [62, 66, 78], [196, 200, 210], [236, 236, 240]);
    // Its body stops at the crown's foot: no face of one lies in a face of another, here or on its front, as they fought where they
    // did (the piers' fronts in the beam's, the body's top in the crown's).
    out.extend(cube([x0, 0.0, z0 + 0.6], [x1, h - 1.0, z1], one(Side::Top, color([96, 98, 108]), color(white)), false));
    // The podium: piers, up to the beam over them; the lobby back behind them, lit; the canopy.
    for x in [x0, x0 + 3.0, x1 - 3.0, x1 - 0.6] {
        out.extend(cube([x, 0.0, z0], [x + 0.6, 3.6, z0 + 0.6], all(color(white)), false));
    }
    out.extend(cube([x0, 3.6, z0], [x1, 4.0, z0 + 0.6], all(color(white)), false));
    let front = Wall::facing_park([0.0, 0.0, z0 + 0.6]);
    front.fill(&[[x0 + 0.6, 0.0], [x1 - 0.6, 0.0], [x1 - 0.6, 3.6], [x0 + 0.6, 3.6]], 0.01, color(super::shops::WARM).unlit(), out);
    out.extend(cube([cx - 3.0, 3.4, z0 - 2.2], [cx + 3.0, 3.65, z0], all(color(white)), false));
    out.extend(cube([cx - 3.0, 3.38, z0 - 2.2], [cx + 3.0, 3.42, z0 - 2.0], all(color(JPEEL_RED)), false));
    // Four floors: a spandrel band, then windows between fins, each lit or not by where it is; on the front and its right side.
    let side = Wall { at: [x1, 0.0, 0.0], across: [0.0, 0.0, 1.0], up: [0.0, 1.0, 0.0], n: [1.0, 0.0, 0.0] };
    for floor in 0..4 {
        let y = 4.0 + floor as f32 * 3.0;
        front.fill(&[[x0, y], [x1, y], [x1, y + 0.9], [x0, y + 0.9]], 0.02, color(spandrel), out);
        side.fill(&[[z0 + 0.6, y], [z1, y], [z1, y + 0.9], [z0 + 0.6, y + 0.9]], 0.02, color(spandrel), out);
        for (wall, a, b) in [(&front, x0, x1), (&side, z0 + 0.6, z1)] {
            let n = ((b - a) / 1.5).round() as i64;
            for k in 0..n {
                let (u0, u1) = (a + (b - a) * k as f32 / n as f32, a + (b - a) * (k + 1) as f32 / n as f32);
                let lit = pms_draw::solid::noise(&[k, floor, i64::from(a > 0.0) * 7, 151]) % 5;
                let m = match lit {
                    0 | 1 => color(glass),
                    2 => color(super::shops::COOL).unlit(),
                    _ => color(super::shops::WARM).unlit(),
                };
                wall.fill(&[[u0 + 0.1, y + 0.95], [u1 - 0.1, y + 0.95], [u1 - 0.1, y + 2.95], [u0 + 0.1, y + 2.95]], 0.02, m, out);
                // A fin between each two, standing out.
                let p = wall.point([u1, y + 0.9], 0.0);
                let q = wall.point([u1, y + 3.0], 0.35);
                out.extend(cube([p[0].min(q[0]) - 0.06, p[1], p[2].min(q[2]) - 0.06], [p[0].max(q[0]) + 0.06, q[1], p[2].max(q[2]) + 0.06], all(color(fin)), false));
            }
        }
    }
    // The crown.
    out.extend(cube([x0 - 0.15, h - 1.0, z0 + 0.45], [x1 + 0.15, h, z1 + 0.15], all(color(white)), false));
    out.extend(cube([x0 - 0.21, h - 0.75, z0 + 0.39], [x1 + 0.21, h - 0.55, z1 + 0.21], all(color(JPEEL_RED)), false));
    // The mast on its roof, its light.
    let (mx, mz) = (x1 - 1.6, z1 - 1.6);
    out.extend(cube([mx - 0.12, h, mz - 0.12], [mx + 0.12, h + 7.0, mz + 0.12], all(color(STEEL)), false));
    for y in [h + 2.5, h + 4.5] {
        out.extend(cube([mx - 0.9, y, mz - 0.05], [mx + 0.9, y + 0.1, mz + 0.05], all(color(STEEL)), false));
    }
    out.extend(cube([mx - 0.2, h + 7.0, mz - 0.2], [mx + 0.2, h + 7.4, mz + 0.2], all(color([255, 60, 50]).unlit()), false));
    // The mark on its frame, as wide as it is.
    let front_z = z0 + 1.2;
    let cap = 2.15;
    let wall = Wall::facing_park([0.0, 0.0, front_z]);
    let wide = 5.565 * cap;
    let (fx0, fx1) = (cx - wide / 2.0 - 0.3, cx + wide / 2.0 + 0.3);
    let mut x = fx0;
    while x <= fx1 + 0.01 {
        out.extend(cube([x - 0.09, h, front_z + 0.15], [x + 0.09, h + 1.2 + cap, front_z + 0.33], all(color(STEEL)), false));
        x += (fx1 - fx0) / 5.0;
    }
    for y in [h + 0.2, h + 0.95 + cap] {
        out.extend(cube([fx0, y, front_z + 0.15], [fx1, y + 0.12, front_z + 0.33], all(color(STEEL)), false));
    }
    jpeel_mark(&wall, [cx, h + 1.05], cap, 0.0, color(JPEEL_RED).unlit(), out);
    Set { cap: 0.36, weight: 0.16, gap: 0.14, lean: 0.0 }.words(&wall, "JET PEE LABORATORY", [cx, h + 0.42], 0.0, color(WORM_WHITE).unlit(), out);
    dish([cx + 8.0, 0.0, z0 - 6.5], out);
}

/// The lab's dish at `at`: a pedestal and its yoke, the bowl on it (rings of panels, white inside, grey behind, both sides drawn),
/// tilted up toward the sky over the park; the little mirror over its middle on four legs, and the horn in its middle.
fn dish(at: V3, out: &mut Mesh) {
    let [x, _, z] = at;
    let (grey, white) = ([150, 154, 164], [236, 238, 242]);
    out.extend(cube([x - 1.6, 0.0, z - 1.6], [x + 1.6, 4.5, z + 1.6], all(color(grey)), false));
    out.extend(cube([x - 1.6, 4.5, z - 0.9], [x - 1.0, 6.9, z + 0.9], all(color(grey)), false));
    out.extend(cube([x + 1.0, 4.5, z - 0.9], [x + 1.6, 6.9, z + 0.9], all(color(grey)), false));
    // The bowl's own space: its middle on the yoke's axle, looking along its +y, tilted back so that it looks up and toward the park.
    let tilt = -0.75f32;
    let xf = |p: V3| -> V3 {
        let (s, c) = tilt.sin_cos();
        [x + p[0], 7.0 + p[1] * c - p[2] * s, z + p[1] * s + p[2] * c]
    };
    let (r, f, rings, round) = (5.0f32, 4.5f32, 4usize, 14usize);
    let at_ring = |i: usize, j: usize| {
        let rr = r * i as f32 / rings as f32;
        let a = j as f32 / round as f32 * std::f32::consts::TAU;
        xf([rr * a.cos(), rr * rr / (4.0 * f) + 0.6, rr * a.sin()])
    };
    for i in 0..rings {
        for j in 0..round {
            let pts = [at_ring(i, j), at_ring(i, j + 1), at_ring(i + 1, j + 1), at_ring(i + 1, j)];
            let n = cross(sub(pts[1], pts[0]), sub(pts[3], pts[0]));
            let n = if dot(n, n) < 1e-9 { cross(sub(pts[2], pts[1]), sub(pts[3], pts[1])) } else { n };
            let up = xf([0.0, 1.0, 0.0]);
            let inward = sub(up, xf([0.0, 0.0, 0.0]));
            let n = if dot(n, inward) < 0.0 { mul(n, -1.0) } else { n };
            out.push(face(pts, n, color(white)));
            out.push(face([pts[1], pts[0], pts[3], pts[2]], mul(n, -1.0), color(grey)));
        }
    }
    let focus = xf([0.0, f + 0.6, 0.0]);
    for j in 0..4 {
        let a = j as f32 / 4.0 * std::f32::consts::TAU + 0.4;
        let foot = xf([r * 0.92 * a.cos(), r * r * 0.85 / (4.0 * f) + 0.6, r * 0.92 * a.sin()]);
        super::park::beam(foot, focus, 0.07, grey, out);
    }
    out.extend(cube([focus[0] - 0.6, focus[1] - 0.3, focus[2] - 0.6], [focus[0] + 0.6, focus[1] + 0.3, focus[2] + 0.6], all(color(white)), false));
    let horn = xf([0.0, 1.2, 0.0]);
    out.extend(cube([horn[0] - 0.4, horn[1] - 0.6, horn[2] - 0.4], [horn[0] + 0.4, horn[1] + 0.6, horn[2] + 0.4], all(color(grey)), false));
}

/// SpaceSex's billboard: two legs, a black board, its name in white letters spaced wide, and its swoosh, rising from under the
/// word's end over its last letter and away.
fn spacesex(out: &mut Mesh) {
    let [cx, _, cz] = SPACESEX_AT;
    let (wide, low, high) = (17.0, 8.0, 12.4);
    for dx in [-5.5f32, 5.5] {
        out.extend(cube([cx + dx - 0.25, 0.0, cz + 0.2], [cx + dx + 0.25, low, cz + 0.7], all(color(STEEL)), false));
    }
    out.extend(cube([cx - wide / 2.0, low, cz], [cx + wide / 2.0, high, cz + 0.4], one(Side::Front, color(SIGN_BLACK).unlit(), color(STEEL)), false));
    let wall = Wall::facing_park([0.0, 0.0, cz]);
    let set = Set { cap: 1.7, weight: 0.12, gap: 0.22, lean: 0.0 };
    let base = low + (high - low - set.cap) / 2.0 - 0.15;
    let white = color(WORM_WHITE).unlit();
    set.words(&wall, "SPACESEX", [cx, base], 0.03, white, out);
    // The swoosh: a long thin crescent, an arc under and round the word's end, swelling in its middle and coming to points.
    let (_, w) = set.lines("SPACESEX");
    let (ox, oy) = (cx + w / 2.0 - 2.6, base - 0.2);
    let (rx, ry) = (4.4, 1.9);
    let n = 24;
    let at = |i: usize, grow: f32| {
        let u = i as f32 / n as f32;
        let a = -0.55 * PI + u * 0.95 * PI;
        let thick = 0.34 * (PI * u).sin().powf(0.8) * grow;
        [ox + (rx + thick) * a.cos(), oy + (ry + thick) * a.sin() + ry]
    };
    for i in 0..n {
        wall.fill(&[at(i, -0.5), at(i + 1, -0.5), at(i + 1, 0.5), at(i, 0.5)], 0.035, white, out);
    }
}

/// Blue Ball's tower: its name in white on a navy board across its front, and on its roof, its ball.
fn blue_ball(out: &mut Mesh) {
    let (c, w, d, h) = BALL_TOWER;
    let face_z = c[2] - d / 2.0;
    let wall = Wall::facing_park([0.0, 0.0, face_z]);
    let (y0, y1) = (h - 5.6, h - 1.2);
    wall.fill(&[[c[0] - w / 2.0 + 0.8, y0], [c[0] + w / 2.0 - 0.8, y0], [c[0] + w / 2.0 - 0.8, y1], [c[0] - w / 2.0 + 0.8, y1]], 0.08, color(BALL_NAVY).unlit(), out);
    let set = Set { cap: 1.6, weight: 0.16, gap: 0.1, lean: 0.0 };
    set.words(&wall, "BLUE BALL", [c[0], (y0 + y1) / 2.0 - set.cap / 2.0], 0.12, color(WORM_WHITE).unlit(), out);
    // The ball: rings of faces round it, on a short neck.
    let r = 3.4;
    let mid = [c[0], h + 0.6 + r, c[2]];
    out.extend(cube([c[0] - 0.6, h, c[2] - 0.6], [c[0] + 0.6, h + 0.9, c[2] + 0.6], all(color(STEEL)), false));
    let (rings, round) = (8, 14);
    let p = |i: usize, j: usize| {
        let (a, b) = (PI * i as f32 / rings as f32, TAU * j as f32 / round as f32);
        [mid[0] + r * a.sin() * b.cos(), mid[1] - r * a.cos(), mid[2] + r * a.sin() * b.sin()]
    };
    for i in 0..rings {
        for j in 0..round {
            let pts = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)];
            let m = mul(pts.iter().fold([0.0; 3], |s, q| add(s, *q)), 0.25);
            let n = sub(m, mid);
            let mut pts = pts;
            if dot(cross(sub(pts[1], pts[0]), sub(pts[2], pts[0])), n) < 0.0 {
                pts.reverse();
            }
            // Its middle band lit, all the way round: Blue Ball's ball at night, a ring of light over the town.
            let lit = i == rings / 2 || i + 1 == rings / 2;
            out.push(face(pts, n, if lit { color(super::shops::BLUE).unlit() } else { color(BALL_BLUE) }));
        }
    }
}

/// WORM, big, on the block by the town's tubes: a white board on its front, under its band, the worm on it.
fn worm_board(out: &mut Mesh) {
    let (c, w, d, h) = WORM_BLOCK;
    let wall = Wall::facing_park([0.0, 0.0, c[2] - d / 2.0]);
    let cap = 1.9;
    let (x0, x1, y0, y1) = (c[0] - w / 2.0 + 0.6, c[0] + w / 2.0 - 0.6, h - 1.2 - 1.9 * cap, h - 1.2);
    wall.fill(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]], 0.06, color(WORM_WHITE).unlit(), out);
    worm(&wall, [c[0], (y0 + y1) / 2.0 - cap / 2.0], cap, 0.1, 0.0, color(WORM_RED).unlit(), out);
    // Three flags out front on their poles, WORM's red with a white bar, as an agency's front has; and its name small over the
    // door.
    let front = c[2] - d / 2.0;
    for k in 0..3 {
        let x = c[0] - 4.0 + k as f32 * 4.0;
        let z = front - 5.0;
        out.extend(cube([x - 0.06, 0.0, z - 0.06], [x + 0.06, 8.0, z + 0.06], all(color(STEEL)), false));
        let flag = Wall { at: [x + 0.06, 0.0, z], across: [1.0, 0.0, 0.0], up: [0.0, 1.0, 0.0], n: [0.0, 0.0, -1.0] };
        let back = Wall { n: [0.0, 0.0, 1.0], across: [-1.0, 0.0, 0.0], ..flag };
        for (wall, sign) in [(&flag, 1.0f32), (&back, -1.0)] {
            wall.fill(&[[0.0, 6.4], [2.2 * sign, 6.5], [2.2 * sign, 7.8], [0.0, 7.9]], 0.0, color(WORM_RED), out);
            wall.fill(&[[0.0, 7.0], [2.2 * sign, 7.05], [2.2 * sign, 7.25], [0.0, 7.3]], 0.01, color(WORM_WHITE), out);
        }
    }
    let lobby = Wall::facing_park([0.0, 0.0, front - 1.62]);
    Set { cap: 0.42, weight: 0.16, gap: 0.12, lean: 0.0 }.words(&lobby, "WORM HQ", [c[0], 3.25], 0.0, color(WORM_RED).unlit(), out);
}

/// The brands, as the park's dressed (dress.rs's `dress`).
pub(super) fn brands(out: &mut Mesh) {
    jpeel(out);
    spacesex(out);
    blue_ball(out);
    worm_board(out);
    // Stickers: on the half pipe's near end, the far spine's side, and the kiosk's counter.
    for (c, cap) in [([-13.2f32, 2.65f32, 24.975f32], 0.2f32), ([21.45, 0.35, 25.985], 0.14), ([-5.0, 0.62, 45.585], 0.13)] {
        sticker(c, cap, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Faces built of a word: none of them inside out, all of them on its wall.
    #[test]
    fn words_face_their_wall() {
        let mut m = Vec::new();
        let wall = Wall::facing_park([0.0, 0.0, 5.0]);
        Set { cap: 1.0, weight: 0.2, gap: 0.1, lean: 0.1 }.words(&wall, "JPEEL SPACESEX", [0.0, 0.0], 0.0, color(JPEEL_RED), &mut m);
        worm(&wall, [0.0, 2.0], 1.0, 0.0, 0.0, color(WORM_RED), &mut m);
        assert!(m.len() > 100);
        for f in &m {
            assert!(f.pts.iter().all(|p| (p[2] - 5.0).abs() < 1e-4), "off its wall");
            assert!(dot(cross(sub(f.pts[1], f.pts[0]), sub(f.pts[2], f.pts[0])), f.n) >= -1e-6, "inside out");
        }
    }

    /// The worm's cut level at its baseline and its cap line, and nothing of it past them.
    #[test]
    fn the_worm_is_cut_level() {
        let mut m = Vec::new();
        worm(&Wall::facing_park([0.0, 0.0, 0.0]), [0.0, 1.0], 1.0, 0.0, 0.0, color(WORM_RED), &mut m);
        let ys: Vec<f32> = m.iter().flat_map(|f| f.pts.iter().map(|p| p[1])).collect();
        let (lo, hi) = (ys.iter().copied().fold(f32::MAX, f32::min), ys.iter().copied().fold(f32::MIN, f32::max));
        assert!((lo - 1.0).abs() < 1e-4 && (hi - 2.0).abs() < 1e-4, "{lo} to {hi}");
        let xs: Vec<f32> = m.iter().flat_map(|f| f.pts.iter().map(|p| p[0])).collect();
        let wide = xs.iter().copied().fold(f32::MIN, f32::max) - xs.iter().copied().fold(f32::MAX, f32::min);
        assert!((wide - WORM_WIDE).abs() < 0.1, "{wide} wide");
    }
}
