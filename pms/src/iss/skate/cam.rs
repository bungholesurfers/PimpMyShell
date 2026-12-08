//! The cameras: what shoots him at each moment. A shot's camera is a pure function of the moment and of what he's doing, never
//! anything carried from one picture to the next (a picture can be drawn at any moment, and out of order, and every set and the
//! card must agree), and which camera's on is dealt by hash from the round and the stretch of it he's in (mod.rs's `dealt`).
//!
//! - **Home** (`Shoot::Home`): in front of his spot with a long lens, locked to him on a line (mod.rs's `EYE`, `LOOK`). At rest it's
//!   always this, and there the park's a plate behind him (mod.rs's `Plate`).
//! - **The chase** (`Shoot::Chase`): a game's camera, behind him and above, looking a little down past him the way he's going. It
//!   lags and catches up: a critically damped follow, worked out from where he was over the last two seconds (sampled thirty
//!   times a second, each sample a pure function of the move), so it swings round as he turns and rises after him over an air,
//!   half as high as he goes, to keep the ramp under him in the picture.
//! - **The filmer** (`Shoot::Filmer`): a skate video's low fisheye, held by an astronaut on a board behind and beside him in a
//!   line, or walking round him at his spot while he does a trick there: the filmer's footsteps in its bob and sway, a tilt, the
//!   ground filling the bottom, and now and then the filmer's own shadow and a boot in the picture.
//! - **The orbit** (`Shoot::Orbit`): a game's camera swung round him at his spot during a trick.
//!
//! None of them is ever inside a ramp or under the ground, or has a ramp between it and him: whatever's in the way is looked for
//! along the line from him to the camera, and the camera's brought in short of it; a few moments either side are looked at too,
//! so that it comes in and goes back out smoothly rather than jumping.
//!
//! Cuts are only ever where a stretch begins (a trick's start, a line's) or at a landing in a line, so never in the middle of an
//! air; and a moving camera is only ever on in a move, where a set steps his picture fifteen times a second (iss/mod.rs's
//! `SKATE_STEPS`), never at a rest, where it steps four times.

use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

use super::super::bumps::{BOOT, Sc};
use super::super::solid::{Cam, Face, Mesh, NEAR, Side, V3, add, all, color, cross, cube, dot, ease, mul, norm, only, sub};
use super::moves::{Clip, Kind};
use super::rig::{Rig, Xf, ch, put};

/// Which camera it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Shoot {
    #[default]
    Home,
    Chase,
    Filmer,
    Orbit,
}

#[cfg(test)]
impl Shoot {
    pub(super) const ALL: [Shoot; 4] = [Shoot::Home, Shoot::Chase, Shoot::Filmer, Shoot::Orbit];

    pub(super) fn name(self) -> &'static str {
        match self {
            Shoot::Home => "home",
            Shoot::Chase => "chase",
            Shoot::Filmer => "filmer",
            Shoot::Orbit => "orbit",
        }
    }
}

/// A shot's camera: where it is, what it looks at, how far it's turned about that, its field of view (degrees, up and down), how
/// much of a fisheye it's through (solid.rs's `Effect::Lens`), which take of its stretch it is (another's a cut), and the filmer
/// holding it, if somebody is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct View {
    pub shoot: Shoot,
    pub eye: V3,
    pub look: V3,
    /// Which way's up in its picture, as near as looking where it does lets it (before its roll): the world's, but for the chase
    /// camera riding a vert wall with him (`ride`).
    pub up: V3,
    pub roll: f32,
    pub fov: f32,
    pub fish: f32,
    pub take: u32,
    pub filmer: Option<Filmer>,
}

/// The filmer: the ground under them, which way they face, and how far through a step they are, if they're walking (on a board,
/// not).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Filmer {
    pub feet: V3,
    pub ahead: V3,
    pub step: Option<f32>,
}

impl View {
    /// The home shot, locked at `focus`.
    pub(super) fn home(focus: V3) -> View {
        View { shoot: Shoot::Home, eye: add(super::EYE, focus), look: add(super::LOOK, focus), up: UP, roll: 0.0, fov: super::FOV, fish: 0.0, take: 0, filmer: None }
    }

    /// Part way, `u` (0 to 1, eased in and out), from `self` to `to`: where it is, where it looks, its roll, its lens. Still
    /// `self`'s camera (not the home shot's, until it's there, so that nothing takes the picture for a plate on the way).
    pub(super) fn eased_to(self, to: View, u: f32) -> View {
        let u = u.clamp(0.0, 1.0);
        let u = u * u * u * (u * (u * 6.0 - 15.0) + 10.0);
        let mix = |a: V3, b: V3| std::array::from_fn(|k| a[k] + (b[k] - a[k]) * u);
        let along = |a: f32, b: f32| a + (b - a) * u;
        if u >= 1.0 {
            return to;
        }
        View { eye: mix(self.eye, to.eye), look: mix(self.look, to.look), up: norm(mix(self.up, to.up)), roll: along(self.roll, to.roll), fov: along(self.fov, to.fov), fish: along(self.fish, to.fish), filmer: None, ..self }
    }

    /// The camera on a picture of `sc`'s size.
    pub(super) fn cam(&self, sc: &Sc) -> Cam {
        let cam = if self.up == UP { sc.cam(self.eye, self.look, self.fov) } else { sc.cam_up(self.eye, self.look, self.up, self.fov) };
        if self.roll == 0.0 { cam } else { cam.rolled(self.roll) }
    }

    /// Where `p` is in the picture of `sc`'s size (its pixels, `sc.w` by `sc.h`), as this camera has it through its lens: for
    /// what the HUD puts by him. None if it's behind the camera.
    pub(super) fn screen(&self, sc: &Sc, p: V3) -> Option<[f32; 2]> {
        let cam = self.cam(sc);
        if cam.to(p)[2] < NEAR {
            return None;
        }
        let [mut x, mut y, _] = cam.screen(p);
        if self.fish > 0.0 {
            // The lens shows at a distance `r` from the middle (in half the picture's diagonals) what's at r(1 - k + k r²): found
            // the other way round, from where it is, by Newton's method.
            let (cx, cy) = (sc.rw as f32 / 2.0, sc.rh as f32 / 2.0);
            let r0 = cx.hypot(cy);
            let (dx, dy) = ((x - cx) / r0, (y - cy) / r0);
            let want = dx.hypot(dy);
            if want > 1e-6 {
                let k = self.fish;
                let mut r = want;
                for _ in 0..8 {
                    r -= (r * (1.0 - k + k * r * r) - want) / (1.0 - k + 3.0 * k * r * r);
                }
                (x, y) = (cx + dx / want * r * r0, cy + dy / want * r * r0);
            }
        }
        Some([x / 2.0, y / 2.0])
    }
}

// --- What's on when ---------------------------------------------------------------------------------------------------------------

/// A take: from when to when in its move, which camera, and what's dealt for it: which side (1 or -1), where round him it starts
/// (radians from in front of him), and how far round it goes.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Take {
    from: f32,
    until: f32,
    shoot: Shoot,
    side: f32,
    a0: f32,
    sweep: f32,
}

/// The moves at his spot the filmer likes best: balances and the slow ones, where there's time to walk round him.
const FILMED: [&str; 10] = ["manual", "nose-manual", "pogo", "handstand", "casper", "rail-stand", "walk-the-dog", "moonwalk", "long-hang", "moon-flip"];

/// The takes of a move, dealt from `seed`: one for a move at his spot (home, the filmer, the orbit; the balances mostly the
/// filmer's), several for a line (mostly the chase, held long, with the filmer's fisheye cut in at a landing now and then and back
/// at the next; home once in a while to begin; the chase all through a run of vert airs); home for everything else.
fn plan(clip: &Clip, seed: u32) -> Vec<Take> {
    let h = |k: i64| super::super::hash(&[i64::from(seed), k, 73]) % 1000;
    let take = |from: f32, shoot: Shoot, k: i64| {
        let side = if h(k * 8 + 1) < 500 { 1.0 } else { -1.0 };
        let a0 = (h(k * 8 + 2) as f32 / 1000.0 - 0.5) * 1.2;
        Take { from, until: clip.len, shoot, side, a0, sweep: 1.1 + 0.9 * h(k * 8 + 3) as f32 / 1000.0 }
    };
    let p = h(0);
    match clip.kind {
        Kind::Line => {
            // The game's camera, held: it's the first (home now and then), and it's what a line comes back to. The filmer's fisheye
            // only cuts in at a landing, and only when they're near enough him to film: they fall behind, and wait at the foot of a
            // ramp.
            let filmable = |a: f32| super::filmer::near(clip, a, (a + 2.6).min(clip.len));
            let first = if p < 880 { Shoot::Chase } else { Shoot::Home };
            let mut takes = vec![take(0.0, first, 0)];
            // Its landings, as its dust has them: a cut lands on one, never in the air.
            let mut beats: Vec<f32> = clip.puffs.iter().map(|p| p.t).filter(|t| *t > 1.0 && *t < clip.len - 1.8).collect();
            beats.sort_by(f32::total_cmp);
            let mut k = 1;
            for b in beats {
                let last = takes[takes.len() - 1];
                // The filmer's fisheye cuts in at a landing now and then, and the next landing it's back to the chase.
                let cut = last.shoot != Shoot::Chase || (h(100 + k) < 550 && filmable(b));
                if b - last.from < 2.4 || !cut {
                    k += 1;
                    continue;
                }
                let next = if last.shoot == Shoot::Chase { Shoot::Filmer } else { Shoot::Chase };
                takes.push(take(b, next, k));
                k += 1;
            }
            // A run of airs on a vert wall is the chase camera's, riding the wall with him (`ride`), all of it: a take of another
            // camera's that would be on for any of it goes, the one before it held on; or, the first, is the chase's.
            let runs = clip.way.map(|w| w.air_runs()).unwrap_or_default();
            let mut i = 0;
            while i < takes.len() {
                let until = takes.get(i + 1).map_or(clip.len, |n| n.from);
                if takes[i].shoot != Shoot::Chase && runs.iter().any(|r| takes[i].from < r.until && until > r.from) {
                    if i == 0 {
                        takes[0].shoot = Shoot::Chase;
                    } else {
                        takes.remove(i);
                        continue;
                    }
                }
                i += 1;
            }
            // Two chase takes one after the other are one.
            takes.dedup_by(|b, a| a.shoot == Shoot::Chase && b.shoot == Shoot::Chase);
            for i in 1..takes.len() {
                takes[i - 1].until = takes[i].from;
            }
            takes
        }
        Kind::Trick | Kind::Wacky | Kind::Bail => {
            let shoot = if FILMED.contains(&clip.name) {
                match p {
                    0..600 => Shoot::Filmer,
                    600..850 => Shoot::Orbit,
                    _ => Shoot::Home,
                }
            } else {
                match p {
                    0..330 => Shoot::Filmer,
                    330..550 if clip.kind != Kind::Bail => Shoot::Orbit,
                    _ => Shoot::Home,
                }
            };
            vec![take(0.0, shoot, 0)]
        }
        _ => vec![take(0.0, Shoot::Home, 0)],
    }
}

/// The camera on `clip`, `t` seconds into it, its takes dealt from `seed`; `focus` is where the home shot's locked.
pub(super) fn view(clip: &Clip, t: f32, seed: u32, focus: V3) -> View {
    let takes = plan(clip, seed);
    let i = takes.iter().rposition(|k| k.from <= t).unwrap_or(0);
    shot(clip, &takes[i], i as u32, t, focus)
}

/// The same, with one camera all through it (for the previews, the tests, and a camera held from Number One's card).
pub(super) fn view_as(clip: &Clip, t: f32, seed: u32, focus: V3, shoot: Shoot) -> View {
    let mut take = plan(clip, seed)[0];
    (take.from, take.until, take.shoot) = (0.0, clip.len, shoot);
    shot(clip, &take, 0, t, focus)
}

// --- Where he's been --------------------------------------------------------------------------------------------------------------

/// Samples of where he is, a second.
const HZ: f32 = 30.0;
/// How far back a follow looks, in seconds.
const BACK: f32 = 2.0;

/// Where he is in a move, a sample each thirtieth of a second, worked out as it's first asked for and kept while the move's on
/// (each a pure function of the move: keeping them only saves working them out again); and what's in the way of the camera, at
/// each sample of a take.
#[derive(Default)]
struct Track {
    clip: usize,
    len: f32,
    at: Vec<Option<V3>>,
    /// His chest, likewise: what the camera's kept a clear line to (on a ramp's wall it's out from it, where a point over his
    /// wheels can be inside its deck).
    chest: Vec<Option<V3>>,
    /// Which way he's going, likewise (`heading`).
    heads: Vec<Option<f32>>,
    clear: HashMap<(u32, u32, u32, u32, i64), f32>,
}

/// Samples kept before a move's start (it's still then).
const BEFORE: i64 = 4 * HZ as i64;

thread_local! {
    static TRACK: RefCell<Track> = RefCell::new(Track::default());
}

impl Track {
    fn on(&mut self, clip: &Clip) {
        let id = std::ptr::from_ref(clip) as usize;
        if self.clip != id || self.len != clip.len {
            *self = Track { clip: id, len: clip.len, at: vec![None; (clip.len * HZ) as usize + 2 * BEFORE as usize + 2], chest: vec![None; (clip.len * HZ) as usize + 2 * BEFORE as usize + 2], heads: vec![None; (clip.len * HZ) as usize + 2 * BEFORE as usize + 2], clear: HashMap::new() };
        }
    }

    /// Where his root is at sample `g` (`g` thirtieths of a second into the move).
    fn at(&mut self, clip: &Clip, g: i64) -> V3 {
        self.sample(clip, g).0
    }

    /// Sample `g`: where he is for a camera to follow (his hips across the ground, his root's height: on a line that's what its way
    /// has, and whatever his own moves add), and his chest.
    fn sample(&mut self, clip: &Clip, g: i64) -> (V3, V3) {
        let g = g.clamp(-BEFORE, (self.len * HZ).ceil() as i64 + BEFORE);
        let i = ((g + BEFORE) as usize).min(self.at.len() - 1);
        if let (Some(at), Some(chest)) = (self.at[i], self.chest[i]) {
            return (at, chest);
        }
        let pose = clip.pose(g as f32 / HZ);
        let rig = Rig::of(&pose);
        // His chest, up his body from his hips: what the camera keeps a clear line to, never inside what he's on.
        let (hips, chest) = (rig.pelvis.t, rig.chest.t);
        let at = [hips[0], pose.0[ch::ROOT_Y], hips[2]];
        (self.at[i], self.chest[i]) = (Some(at), Some(chest));
        (at, chest)
    }

    /// Where his chest is at `t`, between the samples.
    fn chest_at(&mut self, clip: &Clip, t: f32) -> V3 {
        let g = (t * HZ).floor();
        let (a, b) = (self.sample(clip, g as i64).1, self.sample(clip, g as i64 + 1).1);
        let u = t * HZ - g;
        std::array::from_fn(|k| a[k] + (b[k] - a[k]) * u)
    }

    /// Where it is at `t`, between the samples.
    fn root_at(&mut self, clip: &Clip, t: f32) -> V3 {
        let g = (t * HZ).floor();
        let (a, b) = (self.at(clip, g as i64), self.at(clip, g as i64 + 1));
        let u = t * HZ - g;
        std::array::from_fn(|k| a[k] + (b[k] - a[k]) * u)
    }

    /// Which way he's going at sample `g`, as an angle in the ground's plane (0 along +x, a quarter turn along +z): over the
    /// half second round it; where he's nearly still across the ground there (on the spot, or going straight up over a ramp's
    /// lip), the way he last went, or the way he goes next. Never one way and back again from one sample to the next as he hangs
    /// over a lip, which would wind the camera round and round.
    fn heading(&mut self, clip: &Clip, g: i64) -> f32 {
        let g = g.clamp(-BEFORE, (self.len * HZ).ceil() as i64 + BEFORE);
        let i = ((g + BEFORE) as usize).min(self.heads.len() - 1);
        if let Some(h) = self.heads[i] {
            return h;
        }
        let mut going = |j: i64| {
            let d = sub(self.at(clip, j + 8), self.at(clip, j - 8));
            (d[0].hypot(d[2]) > 0.6).then(|| d[2].atan2(d[0]))
        };
        let h = (0..120).find_map(|k| going(g - k)).or_else(|| (1..150).find_map(|k| going(g + k))).unwrap_or(0.0);
        self.heads[i] = Some(h);
        h
    }

    /// The weights of a critically damped follow at `t` (`w` its rate: a step's followed most of the way in 4/`w` seconds), on
    /// the samples back from it, tapered to nothing `BACK` seconds back; with each sample's time.
    fn weights(t: f32, w: f32) -> impl Iterator<Item = (i64, f32, f32)> {
        let g0 = (t * HZ).floor() as i64;
        (0..=(BACK * HZ) as i64 + 1).map(move |j| {
            let g = g0 - j;
            let s = t - g as f32 / HZ;
            let u = s / BACK;
            let k = if u >= 1.0 { 0.0 } else { s * (-w * s).exp() * (1.0 - u * u).powi(2) };
            (g, s, k)
        })
    }

    /// How fast he's going at `t` as the chase camera's lens takes it (`PACE`): his speed (m/s, the samples'), followed slowly as
    /// it rises and a little less slowly as it falls, from `PACE`'s seconds back. Worked out afresh each time, so the same at the
    /// same moment however it's come to.
    fn pace(&mut self, clip: &Clip, t: f32) -> f32 {
        let (rise, fall, back) = PACE;
        let speed = |tr: &mut Track, g: i64| {
            let d = sub(tr.at(clip, g + 1), tr.at(clip, g));
            dot(d, d).sqrt() * HZ
        };
        let end = (t * HZ).floor() as i64;
        let start = end - (back * HZ) as i64;
        let mut v = speed(self, start);
        let mut was = v;
        for g in start + 1..=end + 1 {
            let s = speed(self, g);
            let tau = if s > v { rise } else { fall };
            was = v;
            v += (s - v) * (1.0 - (-1.0 / (HZ * tau)).exp());
        }
        // Between the samples either side of `t`.
        was + (v - was) * (t * HZ - end as f32)
    }

    /// Where a critically damped follow of him is at `t`, at rate `w`: each sample carried on by `lead` of how fast he was going
    /// there for as long ago as it was (1, none of the lag at a steady speed; 0, all of it).
    fn follow(&mut self, clip: &Clip, t: f32, w: f32, lead: f32) -> V3 {
        self.follow_by(clip, t, w, lead, Track::at)
    }

    /// Where he last was on the flat (nothing under him higher than a rail) at sample `g`, as far back as three seconds: which
    /// sample that is.
    fn flat_from(&mut self, clip: &Clip, g: i64) -> i64 {
        (0..90).map(|k| g - k).find(|j| self.at(clip, *j)[1] < 0.6).unwrap_or(g - 90)
    }

    /// `follow`, of where `at` says he is at each sample.
    fn follow_by(&mut self, clip: &Clip, t: f32, w: f32, lead: f32, at: fn(&mut Track, &Clip, i64) -> V3) -> V3 {
        let (mut sum, mut all) = ([0.0f32; 3], 0.0f32);
        for (g, s, k) in Track::weights(t, w) {
            if k <= 0.0 {
                continue;
            }
            let (p, v) = (at(self, clip, g), mul(sub(at(self, clip, g + 1), at(self, clip, g - 1)), HZ / 2.0));
            let q = add(p, mul(v, lead * s));
            for i in 0..3 {
                sum[i] += q[i] * k;
            }
            all += k;
        }
        mul(sum, 1.0 / all.max(1e-9))
    }

    /// Which way a follow of the way he's going is turned at `t`, at rates `w` (and a quicker one, `quick`): unwound sample to
    /// sample from the newest back, a half turn the way `side` says, so that the camera swings round him that way when he turns
    /// back on himself.
    fn turned(&mut self, clip: &Clip, t: f32, w: f32, quick: f32, side: f32, flat: bool) -> (f32, f32) {
        let (mut prev, mut chain) = (None::<f32>, 0.0f32);
        let (mut sum, mut all, mut qsum, mut qall) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for ((g, _, k), (_, _, q)) in Track::weights(t, w).zip(Track::weights(t, quick)) {
            // A filmer on the ground keeps facing the way he went while he's up a ramp (`on_flat`).
            let at = if flat { self.flat_from(clip, g) } else { g };
            let h = self.heading(clip, at);
            chain = match prev {
                None => h,
                Some(p) => {
                    let mut d = (h - p + PI).rem_euclid(TAU) - PI;
                    // Nearly a half turn: round the way `side` says, the long way if need be (a whole turn less, not the same
                    // angle the other way, which would turn it a little as well as round).
                    if d.abs() > 0.9 * PI && d * side < 0.0 {
                        d += side * TAU;
                    }
                    chain + d
                }
            };
            prev = Some(h);
            (sum, all, qsum, qall) = (sum + chain * k, all + k, qsum + chain * q, qall + q);
        }
        (sum / all.max(1e-9), qsum / qall.max(1e-9))
    }
}

// --- The cameras ------------------------------------------------------------------------------------------------------------------

/// A camera's eye and what it looks at, before anything in the way's been seen to; its turn, its field of view and lens, and the
/// filmer.
struct Aim {
    eye: V3,
    look: V3,
    up: V3,
    roll: f32,
    fov: f32,
    fish: f32,
    filmer: Option<Filmer>,
}

/// The chase: how far behind him, how high over him, how far ahead of him it looks and how high; its field of view.
const CHASE: (f32, f32, f32, f32, f32) = (2.7, 1.6, 1.3, 0.8, 56.0);
/// The chase camera's lens going wider as he goes faster, as a racing game's does: from what speed (m/s), to what speed it's
/// widest, and how much wider then (degrees); the most it's ever wide, all told.
const SPEED_FOV: (f32, f32, f32, f32) = (4.0, 11.0, 14.0, 86.0);
/// How it takes his speed (`Track::pace`): how long it takes to rise toward a faster speed and to fall toward a slower (seconds,
/// a slow follow's time constant: the lens opens up slowly, and closes a little less slowly), and how far back it looks.
const PACE: (f32, f32, f32) = (1.6, 1.15, 6.0);
/// Up, the world's.
pub(super) const UP: V3 = [0.0, 1.0, 0.0];

/// The chase camera on a vert wall with him (`ride`): how far it's off him, how far out of the wall's face (as its height over
/// him on the ground), how many seconds of his going it's behind him, how far to his side along the wall, how many seconds ahead
/// of him it looks, and how far out of the face.
const RIDE: (f32, f32, f32, f32, f32, f32) = (3.2, 1.6, 0.45, 1.0, 0.2, 0.3);
/// The filmer: how far behind, how far to the side, the lens's height (knee to hip), its field of view and its fisheye.
const FILMER: (f32, f32, f32, f32, f32) = (1.6, 1.5, 0.6, 100.0, 0.42);
/// The filmer walking round him at his spot: how far out, and a stride.
const ROUND_R: f32 = 2.0;
const STRIDE: f32 = 0.75;
/// The orbit: how far out, how high over him, its field of view.
const ORBIT: (f32, f32, f32) = (3.8, 1.5, 50.0);

/// The chase camera riding a wall with him, at `t`, his root at `root`: where it is, where it looks, and which way's up in its
/// picture. It's a chase camera on the wall's face as if that were the ground (park.rs's `surface`: its up out of the face, the
/// way he's going along it): behind him as far as `RIDE`'s seconds of his going and out of the face, and looking a little ahead
/// of him. Out over the coping, the wall's face is still its ground, and it swings round him as he goes up, stops and comes back
/// down: from under him looking up after him, out from the wall and to his `side` (the take's) at the top, to over him looking
/// down the wall. To his side, as a carve up a wall has it, so that at the top it's never looking straight back along the wall's
/// up, and its picture rolls round through a quarter turn to upside down rather than flipping over all at once.
fn ride(way: &super::park::Way, root: V3, t: f32, side: f32) -> (V3, V3, V3) {
    let (far, out, behind, aside, ahead, out_look) = RIDE;
    let (up, going) = way.surface(t);
    let me = add(root, mul(up, 0.5));
    let along = mul(cross(up, UP), side * aside);
    let back = norm(add(add(mul(up, out), mul(going, -behind)), along));
    (add(me, mul(back, far)), add(me, add(mul(going, ahead), mul(up, out_look))), up)
}

/// A hand-held camera's roll, slow, never still, never random.
fn sway(t: f32) -> f32 {
    0.018 * (1.9 * t + 0.7).sin() + 0.009 * (4.3 * t).sin()
}

/// `take`'s camera at `t`, before what's in the way's seen to.
fn aim(tr: &mut Track, clip: &Clip, take: &Take, t: f32) -> Aim {
    let side = take.side;
    match take.shoot {
        Shoot::Home => Aim { up: UP, eye: super::EYE, look: super::LOOK, roll: 0.0, fov: super::FOV, fish: 0.0, filmer: None },
        Shoot::Chase => {
            let (back, high, ahead, up, fov) = CHASE;
            let (a, quick) = tr.turned(clip, t, 3.0, 9.0, side, false);
            let dir = [a.cos(), 0.0, a.sin()];
            let base = tr.follow(clip, t, 4.5, 0.6);
            let rise = tr.follow(clip, t, 4.0, 0.4)[1].max(0.0);
            let aim = tr.follow(clip, t, 9.0, 0.85);
            // Up and down it follows him closely (an air's quick), and it's further back the higher over it he is, to keep him in.
            // It rises only half as high as he does, as a game's does, looking up after him, and its lens goes wider: up a wall, the
            // ramp and its coping in the picture under him, not the Moon past its deck. (Wider rather than further back,
            // where it would be brought in short of what's behind it, and jump.)
            let high_now = tr.follow(clip, t, 14.0, 0.95)[1].max(0.0);
            let back = back + 0.6 * (high_now - rise).max(0.0);
            let eye = [base[0] - dir[0] * back, rise * 0.45 + high, base[2] - dir[2] * back];
            let look = [aim[0] + dir[0] * ahead, high_now + up, aim[2] + dir[2] * ahead];
            // Wider as he's quicker (`SPEED_FOV`), slowly.
            let (slow, widest_at, wider, most) = SPEED_FOV;
            let fast = ((tr.pace(clip, t) - slow) / (widest_at - slow)).clamp(0.0, 1.0);
            let speeding = wider * fast * fast * (3.0 - 2.0 * fast);
            let (mut eye, mut look, fov) = (eye, look, ((fov + 6.0 * rise).min(80.0) + speeding).min(most));
            // Banked into a turn while it's catching up with it.
            let roll = (-(quick - a) * 0.12).clamp(-0.08, 0.08);
            let mut up = UP;
            // Up the vert ramp's wall and out over its coping, it goes over to riding the wall with him, as a skate game's does
            // (`ride`): its up the wall's, behind him as he goes, so that coming back down it's over him looking down the wall to
            // the flat he'll land on, ahead of him. How far over, as the way has his air (park.rs's `aloft`).
            if let Some((k, way)) = clip.way.and_then(|w| Some((w.aloft(t)?, w))) {
                let (e, l, wall) = ride(way, tr.root_at(clip, t), t, side);
                eye = std::array::from_fn(|i| eye[i] + (e[i] - eye[i]) * k);
                look = std::array::from_fn(|i| look[i] + (l[i] - look[i]) * k);
                up = norm(std::array::from_fn(|i| UP[i] + (wall[i] - UP[i]) * k));
            }
            Aim { eye, look, up, roll, fov, fish: 0.0, filmer: None }
        }
        Shoot::Filmer if clip.kind == Kind::Line => {
            // The filmer's own camera (filmer.rs): on a board behind him and to a side, held low, a push's rhythm in it.
            let (_, _, _, fov, fish) = FILMER;
            let lens = super::filmer::lens(clip, t);
            let f = super::filmer::at(clip, t);
            let aim = tr.follow(clip, t, 7.0, 0.9);
            let bob = 0.012 * (t * TAU * 1.3).sin() + 0.006 * (t * TAU * 3.1 + 1.0).sin();
            let eye = [lens[0], lens[1] + bob, lens[2]];
            let look = [aim[0], aim[1].max(0.0) + 0.55, aim[2]];
            let ahead = super::park::dir(f.h);
            // Zoomed in as he gets further off, to keep him a good size in it; the lens's bend with it.
            let off = (aim[0] - eye[0]).hypot(aim[2] - eye[2]);
            let zoom = (4.5 / off.max(1e-3)).clamp(0.35, 1.0);
            let (fov, fish) = (fov * zoom, fish * zoom);
            Aim { up: UP, eye, look, roll: -side * 0.07 + sway(t), fov, fish, filmer: Some(Filmer { feet: [f.x, 0.0, f.z], ahead: [ahead[0], 0.0, ahead[1]], step: None }) }
        }
        Shoot::Filmer => {
            // On foot, walking round him: `a` round from in front of him, a step's bob and sway as each foot comes down.
            let (_, _, high, fov, fish) = FILMER;
            let len = (take.until - take.from).max(0.5);
            let e = ease((t - take.from) / len);
            let end = (take.a0 + side * take.sweep).clamp(-2.2, 2.2);
            let a = take.a0 + (end - take.a0) * e;
            let walked = ROUND_R * (end - take.a0).abs() * e;
            let step = walked / STRIDE;
            let center = tr.at(clip, (take.from * HZ).round() as i64);
            let now = tr.root_at(clip, t);
            let feet = [center[0] + ROUND_R * a.sin(), 0.0, center[2] - ROUND_R * a.cos()];
            let bob = 0.03 * (PI * step).sin().abs() - 0.015 + 0.006 * (t * 1.7).sin();
            let eye = [feet[0], high + bob, feet[2]];
            let look = [now[0] * 0.7 + center[0] * 0.3, 0.75 + 0.6 * now[1].max(0.0), now[2] * 0.7 + center[2] * 0.3];
            let ahead = norm([look[0] - eye[0], 0.0, look[2] - eye[2]]);
            let roll = side * 0.06 + 0.02 * (PI * step).sin() + sway(t);
            Aim { up: UP, eye, look, roll, fov, fish, filmer: Some(Filmer { feet, ahead, step: Some(step.fract()) }) }
        }
        Shoot::Orbit => {
            let (r, high, fov) = ORBIT;
            let len = (take.until - take.from).max(0.5);
            let e = ease((t - take.from) / len);
            let end = (take.a0 + side * take.sweep).clamp(-1.9, 1.9);
            let a = take.a0 + (end - take.a0) * e;
            let center = tr.at(clip, (take.from * HZ).round() as i64);
            let now = tr.root_at(clip, t);
            let eye = [center[0] + r * a.sin(), center[1] + high + 0.4 * (PI * e).sin(), center[2] - r * a.cos()];
            let look = [now[0] * 0.5 + center[0] * 0.5, 0.95 + 0.5 * now[1].max(0.0), now[2] * 0.5 + center[2] * 0.5];
            Aim { up: UP, eye, look, roll: 0.0, fov, fish: 0.0, filmer: None }
        }
    }
}

/// `take`'s camera on `clip` at `t`, `i` the take's number, `focus` the home shot's lock.
fn shot(clip: &Clip, take: &Take, i: u32, t: f32, focus: V3) -> View {
    if take.shoot == Shoot::Home {
        return View { take: i, ..View::home(focus) };
    }
    TRACK.with_borrow_mut(|tr| {
        tr.on(clip);
        let mut aimed = aim(tr, clip, take, t);
        // The filmer's camera in a line is where the filmer holds it, who's always on the flat clear of everything (filmer.rs), and
        // only on while they're near him (`plan`).
        let held = take.shoot == Shoot::Filmer && clip.kind == Kind::Line;
        let pulled = if held { aimed.eye } else { brought_in(tr, clip, take, i, t, &aimed) };
        let moved = sub(pulled, aimed.eye);
        aimed.eye = [pulled[0], pulled[1].max(0.25), pulled[2]];
        if let Some(f) = &mut aimed.filmer {
            f.feet = add(f.feet, [moved[0], 0.0, moved[2]]);
        }
        View { shoot: take.shoot, eye: aimed.eye, look: aimed.look, up: aimed.up, roll: aimed.roll, fov: aimed.fov, fish: aimed.fish, take: i, filmer: aimed.filmer }
    })
}

// --- What's in the way ------------------------------------------------------------------------------------------------------------

/// The park's faces a camera mustn't go through or have between it and him (all but the Moon's flat), each with its box.
static SOLIDS: LazyLock<Vec<(Face, V3, V3)>> = LazyLock::new(|| {
    super::park::PARK
        .iter()
        .filter(|f| !(f.n[1] > 0.99 && f.pts.iter().all(|p| p[1].abs() < 0.02)))
        .map(|f| {
            let lo = std::array::from_fn(|k| f.pts.iter().map(|p| p[k]).fold(f32::MAX, f32::min));
            let hi = std::array::from_fn(|k| f.pts.iter().map(|p| p[k]).fold(f32::MIN, f32::max));
            (*f, lo, hi)
        })
        .collect()
});

/// How far along from `a` to `b` (0 to 1) the first of the park's faces is that the line between them goes through, if one is.
/// How much of the Sun's disc (or another, `big` radians from its middle to its edge) the way `dir` from `eye` isn't hidden by
/// the park: of its middle and four points round its edge, how many are seen.
pub(super) fn clear(eye: V3, dir: V3, big: f32) -> f32 {
    const FAR: f32 = 600.0;
    let side = norm(if dir[1].abs() < 0.9 { cross(dir, [0.0, 1.0, 0.0]) } else { cross(dir, [1.0, 0.0, 0.0]) });
    let up = cross(side, dir);
    let to = |a: f32, b: f32| add(eye, mul(add(dir, add(mul(side, a * big), mul(up, b * big))), FAR));
    let seen = [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)].iter().filter(|(a, b)| first_hit(eye, to(*a, *b)).is_none()).count();
    seen as f32 / 5.0
}

/// The face `first_hit` meets, and its box.
#[cfg(test)]
pub(super) fn hit_face(a: V3, b: V3) -> Option<(Face, V3, V3)> {
    let s = first_hit(a, b)?;
    let p = add(a, mul(sub(b, a), s));
    SOLIDS.iter().filter(|(_, lo, hi)| (0..3).all(|k| p[k] >= lo[k] - 0.02 && p[k] <= hi[k] + 0.02)).min_by(|x, y| {
        let d = |f: &Face| dot(norm(cross(sub(f.pts[1], f.pts[0]), sub(f.pts[2], f.pts[0]))), sub(p, f.pts[0])).abs();
        d(&x.0).total_cmp(&d(&y.0))
    }).map(|(f, lo, hi)| (*f, *lo, *hi))
}

pub(super) fn first_hit(a: V3, b: V3) -> Option<f32> {
    let d = sub(b, a);
    let (lo, hi): (V3, V3) = (std::array::from_fn(|k| a[k].min(b[k]) - 0.01), std::array::from_fn(|k| a[k].max(b[k]) + 0.01));
    let mut best: Option<f32> = None;
    for (f, flo, fhi) in SOLIDS.iter() {
        if (0..3).any(|k| fhi[k] < lo[k] || flo[k] > hi[k]) {
            continue;
        }
        let n = norm(cross(sub(f.pts[1], f.pts[0]), sub(f.pts[2], f.pts[0])));
        let across = dot(n, d);
        if across.abs() < 1e-7 {
            continue;
        }
        let s = dot(n, sub(f.pts[0], a)) / across;
        if !(0.0..=1.0).contains(&s) || best.is_some_and(|b| b <= s) {
            continue;
        }
        let p = add(a, mul(d, s));
        // Inside the face: on the same side of each of its edges.
        let sides: Vec<f32> = (0..4).map(|i| dot(n, cross(sub(f.pts[(i + 1) % 4], f.pts[i]), sub(p, f.pts[i])))).collect();
        if sides.iter().all(|v| *v >= -1e-5) || sides.iter().all(|v| *v <= 1e-5) {
            best = Some(s);
        }
    }
    best
}

/// Whether `p` is inside something of the park's (a ramp, a ledge, a block): the first of its faces straight up from it faces up,
/// so that it's its top seen from within. (Under a lamp's head, a deck or a rail, what's first overhead faces down at it.)
#[cfg(test)]
pub(super) fn inside(p: V3) -> bool {
    let mut first: Option<(f32, f32)> = None;
    for (f, lo, hi) in SOLIDS.iter() {
        if p[0] < lo[0] - 1e-4 || p[0] > hi[0] + 1e-4 || p[2] < lo[2] - 1e-4 || p[2] > hi[2] + 1e-4 || hi[1] < p[1] {
            continue;
        }
        // Where straight up meets its plane, if inside it.
        let n = norm(cross(sub(f.pts[1], f.pts[0]), sub(f.pts[2], f.pts[0])));
        if n[1].abs() < 1e-4 {
            continue;
        }
        let s = dot(n, sub(f.pts[0], p)) / n[1];
        let q = [p[0], p[1] + s, p[2]];
        let sides: Vec<f32> = (0..4).map(|i| dot(n, cross(sub(f.pts[(i + 1) % 4], f.pts[i]), sub(q, f.pts[i])))).collect();
        let within = sides.iter().all(|v| *v >= -1e-5) || sides.iter().all(|v| *v <= 1e-5);
        if s >= 0.0 && within && first.is_none_or(|(b, _)| s < b) {
            first = Some((s, f.n[1]));
        }
    }
    first.is_some_and(|(_, up)| up > 0.0)
}

/// How far in the camera's brought: no further from his chest (never inside anything, as what it looks at, ahead of him, can be)
/// than is clear of what's in the way, short of it by a margin. That's looked at for each sample of the take's (a thirtieth of a
/// second apart), and evened out over the samples a third of a second either side, never moving it faster than `SPEED` (so it
/// comes in ahead of a ramp and goes back out after, smoothly), then read between the two samples either side of the moment. The
/// eye, brought in.
/// How far from `from` toward `eye` a camera can be: all the way (`f32::MAX`), or short of the first place where something's
/// between it and `from`, or over it (under a deck, inside something open at the back), or nearer to it all round than `ROOM`.
fn clear_of(from: V3, eye: V3) -> f32 {
    const ROOM: f32 = 0.3;
    const STEP: f32 = 0.15;
    let span = sub(eye, from);
    let long = dot(span, span).sqrt().max(1e-3);
    let at = |f: f32| add(from, mul(span, f));
    // Under nothing near overhead (a deck, a ramp open at the back; a lamp's head high up is fine).
    let open = |p: V3| first_hit(from, p).is_none() && first_hit(p, add(p, [0.0, 2.5, 0.0])).is_none();
    let roomy = |p: V3| open(p) && [[ROOM, 0.0, 0.0], [-ROOM, 0.0, 0.0], [0.0, ROOM, 0.0], [0.0, -ROOM, 0.0], [0.0, 0.0, ROOM], [0.0, 0.0, -ROOM]].iter().all(|d| first_hit(p, add(p, *d)).is_none());
    if roomy(eye) {
        return f32::MAX;
    }
    // The furthest that's open, by halves; then back from there until there's room round it.
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..9 {
        let mid = (lo + hi) / 2.0;
        if open(at(mid)) { lo = mid } else { hi = mid }
    }
    let mut d = lo * long;
    for _ in 0..8 {
        if d <= 0.3 || roomy(at(d / long)) {
            break;
        }
        d -= STEP;
    }
    d.max(0.3)
}

fn brought_in(tr: &mut Track, clip: &Clip, take: &Take, i: u32, t: f32, aimed: &Aim) -> V3 {
    // How fast it may come in or go out, rise or settle, in metres a second; how many samples either way that looks over.
    const SPEED: f32 = 12.0;
    const RISE: f32 = 4.0;
    const NEAR: i64 = 9;
    // How far out from him it must at least be to stay down; how high it may go for that, by what.
    const OUT: f32 = 1.2;
    const LIFTS: usize = 16;
    const LIFT: f32 = 0.3;
    let key = |g: i64, what: u32| (i ^ what << 28, take.shoot as u32, take.from.to_bits(), take.a0.to_bits() ^ take.side.to_bits() ^ take.sweep.to_bits().rotate_left(7), g);
    // How high it has to go at sample `g` to be out from him, never inside what's in the way (a ramp behind him as he comes back
    // down it, say): as little as will do.
    let lift = |tr: &mut Track, g: i64| {
        if let Some(c) = tr.clear.get(&key(g, 1)) {
            return *c;
        }
        let at = aim(tr, clip, take, g as f32 / HZ);
        let from = tr.chest_at(clip, g as f32 / HZ);
        let far = dot(sub(at.eye, from), sub(at.eye, from)).sqrt();
        let h = (0..LIFTS).map(|k| k as f32 * LIFT).find(|h| clear_of(from, add(at.eye, [0.0, *h, 0.0])) >= far.min(OUT)).unwrap_or(0.0);
        tr.clear.insert(key(g, 1), h);
        h
    };
    // That, risen to ahead of time and settled after, no quicker than `RISE`.
    let lifted = |tr: &mut Track, g: i64| {
        if let Some(c) = tr.clear.get(&key(g, 2)) {
            return *c;
        }
        let h = (g - NEAR..=g + NEAR).map(|j| lift(tr, j) - RISE * (j - g).abs() as f32 / HZ).fold(0.0, f32::max);
        tr.clear.insert(key(g, 2), h);
        h
    };
    // How far out from him it may be at sample `g`, so risen.
    let clear = |tr: &mut Track, g: i64| {
        if let Some(c) = tr.clear.get(&key(g, 0)) {
            return *c;
        }
        let at = aim(tr, clip, take, g as f32 / HZ);
        let from = tr.chest_at(clip, g as f32 / HZ);
        let up = lifted(tr, g);
        let c = clear_of(from, add(at.eye, [0.0, up, 0.0]));
        tr.clear.insert(key(g, 0), c);
        c
    };
    // How far out it may be at sample `g`: the nearest any sample round it lets it be, and as far as it can move since.
    let most_at = |tr: &mut Track, g: i64| (g - NEAR..=g + NEAR).map(|j| clear(tr, j) + SPEED * (j - g).abs() as f32 / HZ).fold(f32::MAX, f32::min);
    let g0 = (t * HZ).floor();
    let u = t * HZ - g0;
    let g0 = g0 as i64;
    let up = lifted(tr, g0) + (lifted(tr, g0 + 1) - lifted(tr, g0)) * u;
    let from = tr.chest_at(clip, t);
    let full = sub(add(aimed.eye, [0.0, up, 0.0]), from);
    let far = dot(full, full).sqrt().max(1e-3);
    let (a, b) = (most_at(tr, g0), most_at(tr, g0 + 1));
    // (Each no further than it is: where nothing's in the way at one sample and something is at the next, it comes in from there.)
    let most = if a >= f32::MAX / 2.0 && b >= f32::MAX / 2.0 { far } else { far.min(a.min(far) + (b.min(far) - a.min(far)) * u) };
    add(from, mul(full, most / far))
}

// --- What's drawn for them --------------------------------------------------------------------------------------------------------

/// The filmer's touches in the picture: their shadow, long on the Moon away from the Sun, and a boot's toe at the bottom of it as
/// they step.
pub(super) fn filmer(f: &Filmer, light: V3, out: &mut Mesh) {
    const SHADE: [u8; 3] = [60, 60, 68];
    // Away from the light, along the ground, as long as a filmer's tall makes it at the light's height (no longer than four of
    // them, where it's low).
    let (lx, lz) = (-light[0], -light[2]);
    let along = lx.hypot(lz);
    let long = (1.75 * along / light[1].max(1e-3)).min(7.0);
    let turn = Xf::at([f.feet[0], 0.004, f.feet[2]]).then(Xf::ry((-lz).atan2(lx)));
    let flat = |x0: f32, x1: f32, half: f32| cube([x0, -0.002, -half], [x1, 0.0, half], only(Side::Top, color(SHADE)), false);
    let mut shadow: Mesh = flat(0.0, long * 0.78, 0.2);
    shadow.extend(flat(long * 0.8, long, 0.13));
    put(&shadow, &turn, out);
    // A boot's toe, out in front as each step comes down.
    if let Some(step) = f.step {
        let foot = if step < 0.5 { 1.0 } else { -1.0 };
        let reach = 0.3 + 0.16 * (PI * step * 2.0).sin().abs();
        let at = Xf::at([f.feet[0], 0.0, f.feet[2]]).then(Xf::ry((-f.ahead[2]).atan2(f.ahead[0])));
        put(&cube([reach, 0.0, 0.13 * foot - 0.06], [reach + 0.17, 0.1, 0.13 * foot + 0.06], all(color(BOOT)), false), &at, out);
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn cam_line_plans() {
        for clip in super::super::moves::MOVES.iter().filter(|c| c.kind == Kind::Line) {
            let beats: Vec<String> = clip.puffs.iter().map(|p| format!("{:.1}{}", p.t, if super::super::filmer::near(clip, p.t, p.t + 2.6) { "*" } else { "" })).collect();
            println!("{}: {}", clip.name, beats.join(" "));
            let n = (0..40u32).map(|s| plan(clip, s).iter().filter(|k| k.shoot == Shoot::Filmer).count()).sum::<usize>();
            println!("  filmer takes over 40 seeds: {n}");
        }
    }

    /// However the takes are dealt, a run of vert airs is the chase camera's all through (the vert line's, then, all of it), and the
    /// takes still run end to end.
    #[test]
    fn a_run_of_vert_airs_is_the_chase_cameras() {
        let clip = super::super::moves::named("vert").expect("the vert line");
        let runs = clip.way.expect("its way").air_runs();
        assert!(!runs.is_empty());
        for seed in 0..400u32 {
            let takes = plan(clip, seed);
            assert!(takes[0].from == 0.0 && takes.windows(2).all(|w| w[0].until == w[1].from && w[0].from < w[1].from), "{seed}");
            for k in &takes {
                if runs.iter().any(|r| k.from < r.until && k.until > r.from) {
                    assert_eq!(k.shoot, Shoot::Chase, "seed {seed}: {k:?}");
                }
            }
        }
    }
}
