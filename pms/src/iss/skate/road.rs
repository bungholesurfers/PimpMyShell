//! The road's traffic, driven: every car on the road behind the park, up the side road into the sky and down out of it onto the
//! road, and through WcDong's drive-thru, moved a twentieth of a second at a time (`STEP_MS`) by what's round it, rather than set
//! where a clock says.
//!
//! - **Keeping its distance.** Each follows what's in front as a driver does, by the intelligent driver model's sum (`idm`): as
//!   fast as it'd like on an open road, easing off as it closes on one slower, a second or two behind it, braking as hard as it
//!   has to and no harder.
//! - **Slowing for a bend before it's there.** A track knows how fast each of its bends can be taken (its drivers' `grip`), and a car brakes for
//!   one ahead as gently as gets it there at that speed (`ease`); the drive-thru's taken at a crawl, stopping at its menu and its
//!   window a while.
//! - **Changing lanes** to get past one slower, when the lane beside has room in front and behind and it gains by it more than it
//!   costs the one it pulls in front of (MOBIL's sum, `mobil`); its indicator on as it moves over.
//! - **Lights at the junction** (`Signal`): the road green until there's somebody on the side road, a minute at the most then; the
//!   side road green while there's anybody coming, amber and all red between. Each stops at its line for red, and for amber when it
//!   can stop easily.
//! - **Giving way.** What turns left off the road across the far lanes on green, turns right off the side road on red (once it's
//!   stopped), or comes out of the drive-thru, waits at its line until what it gives way to (`Track::gives_way`) is far enough off for
//!   it to get across or in ahead of it, with time to spare (`clear`): a little less the longer it's waited. What crosses a lane, or
//!   comes into it, is in front of what's on that lane, which brakes for it too.
//! - **Busy and quiet.** Cars come on at the road's far ends and down out of the sky as many as the time has (`busy`, wandering
//!   between a lull and a rush over minutes), some for the side road, some for the drive-thru (none for one with a queue), and go
//!   off at the other ends.
//!
//! One road for whoever looks (`cars`): stepped on to the moment asked for, the last second or so kept for whoever's a little behind,
//! a picture between two steps drawn between them; begun again when it's asked for far from where it is, from a moment that's the
//! same for whoever begins near it (`ALIGN`), the road filled as it'd be then and driven a minute first.

use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::{Arc, LazyLock};

use pms_draw::solid::{V3, add, dot, mul, norm, sub};
use super::lots::{THRU_BACK as BACK, THRU_MENU as MENU, THRU_OUT as OUT, THRU_SIDE as SIDE, THRU_WINDOW as WINDOW};
use super::park::{LANES, ROAD_FAR, SIDE_X};
use super::data;
use super::traffic::{Going, HOVERS, Shape, WHEELED, arc, far, through, wheeled_paint};

/// How far the road goes each way from the park, to where what's on it comes on and goes off.
pub(super) const END: f32 = 3200.0;
/// A step, in ms and in seconds.
const STEP_MS: i64 = 50;
const DT: f32 = STEP_MS as f32 / 1000.0;
/// How long a car is, as far as keeping apart goes (where one is is its middle).
const LONG: f32 = 5.0;
/// About how far apart a track's points are.
const POINT: f32 = 2.0;
/// How its drivers drive, and its lights go (`assets/skate/traffic.toml`).
fn driving() -> &'static data::Driving {
    &data::traffic().driving
}
fn lights() -> &'static data::Lights {
    &data::traffic().lights
}
/// How many steps are kept for whoever's a little behind; how far on from where it is it's caught up with, rather than begun again;
/// how long it's driven before it's looked at, from a moment a whole number of `ALIGN` since 1970.
const KEPT: usize = 60;
const CATCH_UP: i64 = 10_000 / STEP_MS;
const WARM: i64 = 60_000 / STEP_MS;
const ALIGN: i64 = 30_000 / STEP_MS;

/// The tracks: the road's lanes (0 to 3 toward +x, the inside one first; 4 to 7 toward -x), then the rest.
const LEFT_OUT: usize = 8;
const RIGHT_OUT: usize = 9;
const SIDE_OUT: usize = 10;
const SIDE_IN: usize = 11;
const IN_LEFT: usize = 12;
const IN_RIGHT: usize = 13;
const RIGHT_IN: usize = 14;
const LEFT_IN: usize = 15;
const THRU: usize = 16;
const THRU_OUT: usize = 17;

/// Which way a car on a track (or about to be) signals: left, right, or not at all.
fn signals(track: usize) -> i8 {
    match track {
        LEFT_OUT | LEFT_IN => 1,
        RIGHT_OUT | IN_RIGHT | RIGHT_IN | THRU | THRU_OUT => -1,
        _ => 0,
    }
}

/// A light: go, stop if you can, stop.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Light {
    Green,
    Amber,
    #[default]
    Red,
}

/// The junction's lights: which way round they are (the road green, amber, all red, the side road green, amber, all red), and for
/// how long.
#[derive(Clone, Copy, Debug, Default)]
struct Signal {
    phase: u8,
    t: f32,
}

impl Signal {
    /// The road's light and the side road's.
    fn lights(self) -> [Light; 2] {
        match self.phase {
            0 => [Light::Green, Light::Red],
            1 => [Light::Amber, Light::Red],
            3 => [Light::Red, Light::Green],
            4 => [Light::Red, Light::Amber],
            _ => [Light::Red, Light::Red],
        }
    }
}

/// The junction's lights' heads: where each hangs (the middle of it), which way it faces, whose (the road's 0, the side road's 1).
/// Each on its pole (park.rs's), beside the lanes it's for and on the strip down the middle.
pub(super) const HEADS: [(V3, V3, usize); 6] = [
    ([STOP_EAST, 4.6, super::park::ROAD_NEAR - 0.8], [-1.0, 0.0, 0.0], 0),
    ([STOP_EAST, 4.8, super::park::ROAD_Z], [-1.0, 0.0, 0.0], 0),
    ([STOP_WEST, 4.6, ROAD_FAR + 0.8], [1.0, 0.0, 0.0], 0),
    ([STOP_WEST, 4.8, super::park::ROAD_Z], [1.0, 0.0, 0.0], 0),
    ([SIDE_X - super::park::ROAD_HALF - 0.8, 4.6, ROAD_FAR + 4.0], [0.0, 0.0, 1.0], 1),
    ([SIDE_X + super::park::ROAD_HALF + 0.8, 4.6, ROAD_FAR + 4.0], [0.0, 0.0, 1.0], 1),
];
/// Where the road's lights stop what's on it, going toward +x and toward -x.
pub(super) const STOP_EAST: f32 = 12.0;
pub(super) const STOP_WEST: f32 = 52.0;

/// Where along a lane of the road its light stops what's on it.
fn line(track: usize) -> Option<f32> {
    match track {
        0..=3 => Some(END + STOP_EAST),
        4..=7 => Some(END - STOP_WEST),
        _ => None,
    }
}

/// Where cars come on, and how many of a lane's they do.
const SOURCES: [(usize, f32); 9] = [(0, 1.0), (1, 1.0), (2, 0.85), (3, 0.7), (4, 1.0), (5, 1.0), (6, 0.85), (7, 0.7), (SIDE_IN, 0.5)];

/// Something a track gives way to: the track, how far along it they meet, how far along this one, and whether this one crosses it
/// (or comes into it, and goes along it).
#[derive(Clone, Copy, Debug)]
struct Way {
    track: usize,
    at: f32,
    along: f32,
    cross: bool,
}

/// A way a car goes: a lane of the road, a turn, the side road's, the drive-thru. Points evenly along it.
struct Track {
    pts: Vec<V3>,
    step: f32,
    long: f32,
    /// How fast it's taken at each point (its bends', and the most it's ever taken).
    most: Vec<f32>,
    /// Where it's slowest, bend by bend (and at its start): how far along, how fast.
    slow: Vec<(f32, f32)>,
    /// The track it leaves at its start and how far along that, for as far along this one as a car's still in that one's lane; the
    /// one it comes into at its end, how far along that, for as far back from its end.
    leaves: Option<(usize, f32, f32)>,
    joins: Option<(usize, f32, f32)>,
    /// What a car gives way to before it goes on it.
    gives_way: Vec<Way>,
    /// Where along it a car stops a while: the drive-thru's menu and window.
    stops: Vec<f32>,
}

impl Track {
    fn new(keys: &[V3], cap: f32) -> Track {
        // The curve through the keys (traffic.rs's), and points evenly along it, its last at its last key.
        let fine = through(keys);
        let mut along = vec![0.0f32];
        for w in fine.windows(2) {
            along.push(along[along.len() - 1] + far(w[0], w[1]));
        }
        let total = along[along.len() - 1];
        let n = (total / POINT).ceil().max(1.0) as usize;
        let step = total / n as f32;
        let mut pts = Vec::with_capacity(n + 1);
        let mut j = 0;
        for i in 0..=n {
            let d = i as f32 * step;
            while j + 2 < fine.len() && along[j + 1] < d {
                j += 1;
            }
            let u = ((d - along[j]) / (along[j + 1] - along[j]).max(1e-6)).clamp(0.0, 1.0);
            pts.push(add(fine[j], mul(sub(fine[j + 1], fine[j]), u)));
        }
        // How sharply it bends at each point, over a couple either side: how fast it's taken there.
        let most: Vec<f32> = (0..pts.len()).map(|i| {
            let (a, b, c) = (pts[i.saturating_sub(2)], pts[i], pts[(i + 2).min(pts.len() - 1)]);
            let (u, w) = (sub(b, a), sub(c, b));
            let (lu, lw) = (far(a, b), far(b, c));
            if lu < 1e-3 || lw < 1e-3 {
                return cap;
            }
            let angle = (dot(u, w) / (lu * lw)).clamp(-1.0, 1.0).acos();
            let bend = angle / ((lu + lw) / 2.0);
            if bend < 1e-4 { cap } else { (driving().grip / bend).sqrt().min(cap) }
        }).collect();
        let mut slow = vec![(0.0, most[0])];
        for i in 1..most.len() {
            if most[i] < cap - 0.5 && most[i] < most[i - 1] && most.get(i + 1).is_none_or(|&m| most[i] <= m) {
                slow.push((i as f32 * step, most[i]));
            }
        }
        Track { pts, step, long: n as f32 * step, most, slow, leaves: None, joins: None, gives_way: Vec::new(), stops: Vec::new() }
    }

    /// Where along it `d` is, and which way it goes there.
    fn at(&self, d: f32) -> (V3, V3) {
        let f = (d / self.step).clamp(0.0, (self.pts.len() - 1) as f32);
        let i = (f as usize).min(self.pts.len() - 2);
        let u = f - i as f32;
        let p = add(self.pts[i], mul(sub(self.pts[i + 1], self.pts[i]), u));
        (p, norm(sub(self.pts[i + 1], self.pts[i])))
    }

    fn most_at(&self, d: f32) -> f32 {
        self.most[((d / self.step).round().max(0.0) as usize).min(self.most.len() - 1)]
    }

    /// How far along it it's nearest `p`.
    fn along(&self, p: V3) -> f32 {
        let mut best = (f32::MAX, 0.0);
        for (i, w) in self.pts.windows(2).enumerate() {
            let d = sub(w[1], w[0]);
            let u = (dot(sub(p, w[0]), d) / dot(d, d).max(1e-9)).clamp(0.0, 1.0);
            let off = far(p, add(w[0], mul(d, u)));
            if off < best.0 {
                best = (off, (i as f32 + u) * self.step);
            }
        }
        best.1
    }
}

/// How far along `t` (from its start, or back from its end) it stays in the lane of `x` (`at` along that): within a car's half width
/// and a little of its line; no further than a few cars' lengths.
fn overlap(t: &Track, x: &Track, at: f32, end: bool) -> f32 {
    let (p, d) = x.at(at);
    let across = norm([-d[2], 0.0, d[0]]);
    let n = t.pts.len();
    let k = (0..n).take_while(|&k| dot(sub(t.pts[if end { n - 1 - k } else { k }], p), across).abs() < 1.8).count();
    (k as f32 * t.step).min(30.0)
}

/// Where `y` and `x` meet: how far along each.
fn meet(y: &Track, x: &Track) -> (f32, f32) {
    let mut best = (f32::MAX, 0, 0);
    for (i, p) in y.pts.iter().enumerate() {
        for (j, q) in x.pts.iter().enumerate() {
            let d = far(*p, *q);
            if d < best.0 {
                best = (d, i, j);
            }
        }
    }
    (best.1 as f32 * y.step, x.along(y.pts[best.1]))
}

static TRACKS: LazyLock<Vec<Track>> = LazyLock::new(|| {
    let mut t: Vec<Track> = Vec::new();
    for (i, &z) in LANES.iter().enumerate() {
        let (a, b) = if i < 4 { (-END, END) } else { (END, -END) };
        t.push(Track::new(&[[a, 0.0, z], [b, 0.0, z]], driving().road_most));
    }
    // The side road's lanes: out from the road (on the right going away), and the two in (the inside one for the left turn, the outside
    // for the right); where they meet the road.
    let (out_x, in_x, near) = (SIDE_X + 1.75, SIDE_X - 1.75, ROAD_FAR + 6.0);
    // Left off the near lanes' inside one, across the far ones, up the side road.
    let r = 10.0;
    let mut k = vec![[out_x - r - 6.0, 0.0, LANES[0]]];
    k.extend(arc([out_x - r, LANES[0] + r], r, -FRAC_PI_2, 0.0, 0.0));
    k.push([out_x, 0.0, near]);
    t.push(Track::new(&k, 14.0));
    // Right off the far lanes' outside one, up the side road.
    let mut k = vec![[out_x + 14.0, 0.0, LANES[7]]];
    k.extend(arc([out_x + 6.0, LANES[7] + 6.0], 6.0, -FRAC_PI_2, -PI, 0.0));
    k.push([out_x, 0.0, near]);
    t.push(Track::new(&k, 14.0));
    // Up the side road, and up off it into the sky, climbing away out of sight.
    t.push(Track::new(&[[out_x, 0.0, near], [out_x, 0.0, 200.0], [out_x, 0.0, 290.0], [out_x, 2.5, 330.0], [out_x + 8.0, 18.0, 390.0], [out_x + 60.0, 46.0, 470.0], [out_x + 200.0, 70.0, 600.0], [out_x + 700.0, 110.0, 1300.0], [out_x + 2000.0, 170.0, 3000.0]], driving().side_most));
    // Down out of the sky from far off onto the side road; then its two lanes in to the road.
    t.push(Track::new(&[[-2400.0, 170.0, 2800.0], [-1100.0, 120.0, 1300.0], [-400.0, 84.0, 520.0], [-120.0, 52.0, 400.0], [in_x - 10.0, 18.0, 290.0], [in_x, 3.0, 240.0], [in_x, 0.0, 205.0]], driving().side_most));
    t.push(Track::new(&[[in_x, 0.0, 205.0], [in_x, 0.0, 190.0], [in_x, 0.0, near]], 16.0));
    let wide = in_x - 3.5;
    t.push(Track::new(&[[in_x, 0.0, 205.0], [in_x, 0.0, 198.0], [wide, 0.0, 172.0], [wide, 0.0, 160.0], [wide, 0.0, near]], 16.0));
    // Right off it onto the far lanes' outside one.
    let mut k = vec![[wide, 0.0, near]];
    k.extend(arc([wide - 6.0, LANES[7] + 6.0], 6.0, 0.0, -FRAC_PI_2, 0.0));
    k.push([wide - 14.0, 0.0, LANES[7]]);
    t.push(Track::new(&k, 14.0));
    // Left off it, across the far lanes, onto the near ones' inside one.
    let r = 8.0;
    let mut k = vec![[in_x, 0.0, near]];
    k.extend(arc([in_x + r, LANES[0] + r], r, PI, 1.5 * PI, 0.0));
    k.push([in_x + r + 10.0, 0.0, LANES[0]]);
    t.push(Track::new(&k, 14.0));
    // In off the near lanes' outside one to WcDong's (lots.rs), down behind it to the menu, round to the window at its side, out through
    // its car park to the line before the sidewalk; and out onto the road again.
    let lane = LANES[3];
    let mut k = vec![[BACK - 16.0, 0.0, lane]];
    k.extend(arc([BACK - 6.0, lane - 6.0], 6.0, FRAC_PI_2, 0.0, 0.0));
    k.extend([[BACK, 0.03, 40.0], [BACK, 0.03, SIDE + 14.0]]);
    k.extend(arc([BACK + 5.0, SIDE + 5.0], 5.0, PI, 1.5 * PI, 0.03));
    k.extend([[-90.0, 0.03, SIDE], [OUT - 12.0, 0.03, SIDE]]);
    k.extend(arc([OUT - 5.0, SIDE + 5.0], 5.0, -FRAC_PI_2, 0.0, 0.03));
    k.extend([[OUT, 0.03, 24.0], [OUT, 0.03, 45.0]]);
    let mut thru = Track::new(&k, 4.5);
    thru.stops = [MENU, WINDOW].iter().map(|s| thru.along([s[0], 0.03, s[1]])).collect();
    t.push(thru);
    let mut k = vec![[OUT, 0.03, 45.0], [OUT, 0.03, 47.0]];
    k.extend(arc([OUT + 6.0, lane - 6.0], 6.0, PI, FRAC_PI_2, 0.0));
    k.push([OUT + 20.0, 0.0, lane]);
    t.push(Track::new(&k, 10.0));
    // Where each leaves another and comes into one.
    for (y, x) in [(LEFT_OUT, 0), (RIGHT_OUT, 7), (IN_LEFT, SIDE_IN), (IN_RIGHT, SIDE_IN), (RIGHT_IN, IN_RIGHT), (LEFT_IN, IN_LEFT), (THRU, 3)] {
        let at = t[x].along(t[y].pts[0]);
        t[y].leaves = Some((x, at, overlap(&t[y], &t[x], at, false)));
    }
    for (y, x) in [(LEFT_OUT, SIDE_OUT), (RIGHT_OUT, SIDE_OUT), (RIGHT_IN, 7), (LEFT_IN, 0), (THRU_OUT, 3)] {
        let at = t[x].along(t[y].pts[t[y].pts.len() - 1]);
        t[y].joins = Some((x, at, overlap(&t[y], &t[x], at, true)));
    }
    // What each gives way to: what it crosses, where; and what it comes into, from where it's in its lane.
    let crossing = |t: &[Track], y: usize, x: usize| {
        let (along, at) = meet(&t[y], &t[x]);
        Way { track: x, at, along, cross: true }
    };
    let joining = |t: &[Track], y: usize, x: usize| {
        let (_, at, over) = t[y].joins.unwrap_or((x, 0.0, 0.0));
        Way { track: x, at: at - over, along: t[y].long - over, cross: false }
    };
    let ways = vec![
        (LEFT_OUT, [4, 5, 6, 7, LEFT_IN].map(|x| crossing(&t, LEFT_OUT, x)).to_vec()),
        (LEFT_IN, [7, 6, 5, 4, LEFT_OUT].map(|x| crossing(&t, LEFT_IN, x)).into_iter().chain([joining(&t, LEFT_IN, 0)]).collect()),
        (RIGHT_IN, vec![joining(&t, RIGHT_IN, 7)]),
        (THRU_OUT, vec![joining(&t, THRU_OUT, 3)]),
    ];
    for (y, w) in ways {
        t[y].gives_way = w;
    }
    // The left off the road comes into the side road beside what turns right into it: it waits for that too.
    let (_, _, over) = t[RIGHT_OUT].joins.unwrap_or_default();
    let (_, _, mine) = t[LEFT_OUT].joins.unwrap_or_default();
    let way = Way { track: RIGHT_OUT, at: t[RIGHT_OUT].long - over, along: t[LEFT_OUT].long - mine, cross: false };
    t[LEFT_OUT].gives_way.push(way);
    t
});

/// Whether a car may move over into or out of `lane` at `x`: not at the junction, nor where something comes into the lane or waits in
/// it to turn off (the drive-thru's way in and out on the near lanes' outside one; the left turn's wait and what comes onto the near
/// lanes' inside one; the side road's right turn onto the far lanes' outside one).
fn free_to_change(lane: usize, x: f32) -> bool {
    let away = |from: f32, to: f32| !(from..to).contains(&x);
    away(SIDE_X - 50.0, SIDE_X + 50.0)
        && match lane {
            3 => away(BACK - 50.0, OUT + 50.0),
            0 => away(-70.0, 90.0),
            7 => away(-20.0, 120.0),
            _ => true,
        }
}

/// Where along it a lane's way `at` is.
fn lane_x(lane: usize, at: f32) -> f32 {
    if lane < 4 { at - END } else { END - at }
}

/// What a car's to do: keep on a lane, turn off it left or right up the side road, come down the side road and turn left or right
/// onto the road, or go through the drive-thru.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Through(usize),
    LeftOut,
    RightOut,
    LeftIn,
    RightIn,
    Thru,
}

impl Kind {
    fn path(self) -> Vec<usize> {
        match self {
            Kind::Through(lane) => vec![lane],
            Kind::LeftOut => vec![0, LEFT_OUT, SIDE_OUT],
            Kind::RightOut => vec![7, RIGHT_OUT, SIDE_OUT],
            Kind::LeftIn => vec![SIDE_IN, IN_LEFT, LEFT_IN, 0],
            Kind::RightIn => vec![SIDE_IN, IN_RIGHT, RIGHT_IN, 7],
            Kind::Thru => vec![3, THRU, THRU_OUT, 3],
        }
    }
}

/// A stretch of a car's way: a track, from how far along it to how far.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Leg {
    track: usize,
    from: f32,
    to: f32,
}

/// The way along `path`, each track from where it's come onto to where it's left.
fn legs(path: &[usize]) -> Vec<Leg> {
    let t = &*TRACKS;
    path.iter().enumerate().map(|(i, &k)| {
        let from = match i.checked_sub(1).and_then(|j| t[path[j]].joins) {
            Some((x, at, _)) if x == k => at,
            _ => 0.0,
        };
        let to = match path.get(i + 1).and_then(|&n| t[n].leaves) {
            Some((x, at, _)) if x == k => at,
            _ => t[k].long,
        };
        Leg { track: k, from, to }
    }).collect()
}

/// How a car's driven: how fast it'd like to go, how many seconds it keeps behind, how hard it speeds up and likes to brake, how close
/// it stops behind another.
#[derive(Clone, Copy, Debug)]
struct Driver {
    v0: f32,
    t: f32,
    a: f32,
    b: f32,
    s0: f32,
}

/// How hard `d`, going `v` where it'd go `v0`, speeds up or brakes, with what's in front so far off (bumper to bumper) going so fast.
fn idm(d: &Driver, v: f32, v0: f32, ahead: Option<(f32, f32)>) -> f32 {
    let free = 1.0 - (v / v0.max(0.1)).powi(4);
    let Some((gap, lv)) = ahead else { return d.a * free };
    let want = d.s0 + (v * d.t + v * (v - lv) / (2.0 * (d.a * d.b).sqrt())).max(0.0);
    d.a * (free - (want / gap.max(0.2)).powi(2))
}

/// How hard to brake for a bend that needs `need` (as gently as gets there in time): nothing while that's little, all of it by the
/// time it's more than a little.
fn ease(need: f32) -> f32 {
    if need < 0.6 { 0.0 } else { need * ((need - 0.6) / 0.6).min(1.0) }
}

#[derive(Clone)]
struct Car {
    id: u32,
    legs: Vec<Leg>,
    leg: usize,
    at: f32,
    v: f32,
    acc: f32,
    d: Driver,
    shape: Shape,
    paint: (pms_draw::solid::Rgb, pms_draw::solid::Rgb),
    glow: pms_draw::solid::Rgb,
    hover: f32,
    beat: f32,
    /// Let go across or into what the next leg gives way to; how long it's waited at the line.
    committed: bool,
    waited: f32,
    /// In the drive-thru: which stop's next, and how long it's been at it; how long it stops at each.
    stop: usize,
    dwell: f32,
    dwells: [f32; 2],
    /// Moving over from a lane, how far through it; how long before it'll think of it again.
    change: Option<(usize, f32)>,
    cool: f32,
    /// How far it's gone, for its wheels.
    gone: f32,
}

impl Car {
    fn track(&self) -> usize {
        self.legs[self.leg].track
    }

    /// How far it is along its way to `at` along `track` (less than nothing past it), if that's on its way.
    fn until(&self, track: usize, at: f32) -> Option<f32> {
        let mut gone = 0.0;
        for (j, leg) in self.legs.iter().enumerate().skip(self.leg) {
            let from = if j == self.leg { self.at } else { leg.from };
            if leg.track == track && at >= leg.from - LONG && at <= leg.to + LONG {
                return Some(gone + at - from);
            }
            gone += leg.to - from;
            if gone > 600.0 {
                break;
            }
        }
        self.change.filter(|&(old, _)| old == track).map(|_| at - self.at)
    }

    /// Whether it'll wait at a line before it gets to `track`.
    fn held(&self, track: usize) -> bool {
        for (j, leg) in self.legs.iter().enumerate().skip(self.leg + 1) {
            if !TRACKS[leg.track].gives_way.is_empty() && !(j == self.leg + 1 && self.committed) {
                return true;
            }
            if leg.track == track {
                return false;
            }
        }
        false
    }

    /// How long it'd take to go `off` from here, speeding up as it would: one stood still and not about to go isn't coming.
    fn arrives(&self, off: f32) -> f32 {
        if self.v < 0.5 && self.acc <= 0.2 && !self.committed {
            return off / 0.5;
        }
        let a = 0.8 * self.d.a * (1.0 - (self.v / self.d.v0).powi(4)).max(0.0);
        if a < 0.05 { off / self.v.max(0.1) } else { (-self.v + (self.v * self.v + 2.0 * a * off).sqrt()) / a }
    }

    /// Which way it's signalling.
    fn blink(&self) -> i8 {
        if let Some((old, _)) = self.change {
            return if self.track() > old { -1 } else { 1 };
        }
        let leg = self.legs[self.leg];
        let here = signals(leg.track);
        if here != 0 && self.at < if leg.track == THRU { 24.0 } else { 0.7 * TRACKS[leg.track].long } {
            return here;
        }
        match self.legs.get(self.leg + 1) {
            Some(next) if leg.to - self.at < 70.0 => signals(next.track),
            _ => 0,
        }
    }

    /// It as it's seen at `t` (seconds into the hour).
    fn seen(&self, t: f32) -> Going {
        let tr = &TRACKS[self.track()];
        let (mut p, mut way) = tr.at(self.at);
        let (_, ahead) = tr.at(self.at + 8.0);
        if let Some((old, u)) = self.change {
            let off = LANES[old] - LANES[self.track()];
            p[2] += off * (1.0 - u * u * (3.0 - 2.0 * u));
            let across = -off * 6.0 * u * (1.0 - u) / driving().change;
            way = norm([way[0] * self.v.max(1.0), way[1] * self.v.max(1.0), way[2] * self.v.max(1.0) + across]);
        }
        let flat = |v: V3| v[2].atan2(v[0]);
        let mut turn = flat(ahead) - flat(way);
        if turn > PI {
            turn -= TAU;
        } else if turn < -PI {
            turn += TAU;
        }
        if !self.shape.wheeled() {
            p[1] += self.hover + 0.5 + 0.06 * (t * (1.5 + self.beat / TAU) + self.beat).sin();
        }
        Going {
            at: p,
            way,
            turn: turn * self.v / 8.0,
            speed: self.v,
            shape: self.shape,
            paint: self.paint,
            glow: self.glow,
            road: true,
            gone: self.gone,
            brake: self.acc < -0.8 || (self.v < 0.4 && self.acc < 0.1),
            blink: self.blink(),
            id: self.id,
        }
    }
}

/// What's on a track at a moment: where along it, which car, how fast.
#[derive(Clone, Copy, Debug)]
struct Occ {
    at: f32,
    car: usize,
    v: f32,
}

/// The first on `occ` past `at` that isn't `me`.
fn front(occ: &[Occ], at: f32, me: usize) -> Option<Occ> {
    let k = occ.partition_point(|o| o.at <= at);
    occ[k..].iter().find(|o| o.car != me).copied()
}

/// The last before `at` that isn't `me`.
fn behind(occ: &[Occ], at: f32, me: usize) -> Option<Occ> {
    let k = occ.partition_point(|o| o.at < at);
    occ[..k].iter().rev().find(|o| o.car != me).copied()
}

fn nearer(best: &mut Option<(f32, f32)>, gap: f32, v: f32) {
    if best.is_none_or(|(g, _)| gap < g) {
        *best = Some((gap, v));
    }
}

fn h01(k: &[i64]) -> f32 {
    (super::super::hash(k) % 100_000) as f32 / 100_000.0
}

/// How busy the road is at `s` (seconds since 1970), from nothing to all of it: wandering between a lull and a rush over minutes, the
/// same for whoever asks.
fn busy(s: i64) -> f32 {
    let wave = |period: i64, salt: i64| {
        let n = s.div_euclid(period);
        let u = (s - n * period) as f32 / period as f32;
        let u = u * u * (3.0 - 2.0 * u);
        let (a, b) = (h01(&[n, salt, 71]), h01(&[n + 1, salt, 71]));
        a + (b - a) * u
    };
    let level = 0.5 * wave(1500, 1) + 0.33 * wave(540, 2) + 0.17 * wave(170, 3);
    let u = ((level - 0.18) / 0.64).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// The road at a moment, and what's been seen of it lately.
struct Road {
    /// Which step it's at (since 1970).
    k: i64,
    cars: Vec<Car>,
    next: u32,
    /// Cars due on at each source, waiting for room.
    due: [u8; SOURCES.len()],
    signal: Signal,
    kept: VecDeque<(i64, Arc<Seen>)>,
    last: Option<(i64, Arc<Seen>)>,
}

/// The road as it's seen at a moment: its cars, and the junction's lights (the road's and the side road's).
#[derive(Default)]
pub(super) struct Seen {
    pub(super) cars: Vec<Going>,
    pub(super) lights: [Light; 2],
}

impl Road {
    fn none() -> Road {
        Road { k: i64::MIN, cars: Vec::new(), next: 0, due: [0; SOURCES.len()], signal: Signal::default(), kept: VecDeque::new(), last: None }
    }

    /// Begun for step `k`: from the moment a whole number of `ALIGN` before it by `WARM` or more, the road's lanes filled as busy as
    /// it is then, and driven on to a little before `k`.
    fn begin(k: i64) -> Road {
        let from = (k - WARM).div_euclid(ALIGN) * ALIGN;
        let mut road = Road { k: from, ..Road::none() };
        let level = busy(from * STEP_MS / 1000);
        for (lane, &(_, share)) in SOURCES.iter().enumerate().take(8) {
            let flow = (driving().quiet + (driving().rush - driving().quiet) * level) / 3600.0 * share;
            let long = TRACKS[lane].long;
            let mut at = long - 20.0 - 200.0 * h01(&[from, lane as i64, 1]);
            let mut j = 0i64;
            while at > 40.0 {
                let u = h01(&[from, lane as i64, j, 2]);
                let kind = road.kind(lane, u, at);
                let mut car = road.made(kind, [from, lane as i64 * 10_000 + j]);
                car.at = at;
                let least = LONG + car.d.s0 + car.v * car.d.t;
                at -= least + (-(h01(&[from, lane as i64, j, 3]).max(1e-4)).ln()) * (car.v / flow - least).max(2.0);
                road.cars.push(car);
                j += 1;
            }
        }
        while road.k < k - KEPT as i64 {
            road.step();
        }
        road
    }

    /// What a car coming on at `source` (`at` along its first track) is to do, dealt `u`: as many off the road as turn, as long as the
    /// way to where they turn is long enough and there's no queue there.
    fn kind(&self, source: usize, u: f32, at: f32) -> Kind {
        let before = |track: usize| TRACKS[track].leaves.is_some_and(|(_, to, _)| to - at > 150.0);
        let queue = |track: usize| self.cars.iter().filter(|c| c.track() == track || (c.legs.get(c.leg + 1).is_some_and(|l| l.track == track) && c.v < 3.0)).count();
        match source {
            0 if u < 0.1 && before(LEFT_OUT) && queue(LEFT_OUT) < 3 => Kind::LeftOut,
            3 if u < 0.15 && before(THRU) && queue(THRU) + queue(THRU_OUT) < 6 => Kind::Thru,
            7 if u < 0.22 && before(RIGHT_OUT) => Kind::RightOut,
            8 if u < 0.35 && queue(LEFT_IN) + queue(IN_LEFT) < 3 => Kind::LeftIn,
            8 => Kind::RightIn,
            lane => Kind::Through(lane),
        }
    }

    /// A car to do `kind`, dealt by `key`: what it is and how it's driven. Whatever goes up into the sky or comes down out of it hovers;
    /// of the rest, half are on wheels.
    fn made(&mut self, kind: Kind, key: [i64; 2]) -> Car {
        let h = |j: i64| h01(&[key[0], key[1], j, 29]);
        let hovers = matches!(kind, Kind::LeftOut | Kind::RightOut | Kind::LeftIn | Kind::RightIn) || h(1) < 0.5;
        let shape = if hovers { HOVERS[(h(2) * 3.0) as usize % 3] } else { WHEELED[(h(2) * 4.0) as usize % 4] };
        let paint = if hovers { data::traffic().paint.hover[(h(3) * 8.0) as usize % data::traffic().paint.hover.len()] } else { wheeled_paint(shape, (h(3) * 1000.0) as u32) };
        let d = Driver { v0: 17.0 + 11.0 * h(5), t: 1.0 + 0.8 * h(6), a: 1.4 + 1.2 * h(7), b: 2.5, s0: 2.0 };
        self.next = self.next.wrapping_add(1);
        Car {
            id: self.next,
            legs: legs(&kind.path()),
            leg: 0,
            at: 0.0,
            v: d.v0 * 0.92,
            acc: 0.0,
            d,
            shape,
            paint,
            glow: data::traffic().paint.glows[(h(4) * 3.0) as usize % data::traffic().paint.glows.len()],
            hover: 0.5 + 0.6 * h(8),
            beat: h(9) * TAU,
            committed: false,
            waited: 0.0,
            stop: 0,
            dwell: 0.0,
            dwells: [5.0 + 8.0 * h(10), 8.0 + 14.0 * h(11)],
            change: None,
            cool: 4.0 * h(12),
            gone: 0.0,
        }
    }

    /// Where everything is, track by track: each car where it is, and where it's still in another's lane or crossing it.
    fn occupancy(&self) -> Vec<Vec<Occ>> {
        let mut occ = vec![Vec::new(); TRACKS.len()];
        for (i, c) in self.cars.iter().enumerate() {
            let tr = &TRACKS[c.track()];
            occ[c.track()].push(Occ { at: c.at, car: i, v: c.v });
            if let Some((x, at, over)) = tr.leaves
                && c.at < over
            {
                occ[x].push(Occ { at: at + c.at, car: i, v: c.v });
            }
            if let Some((x, at, over)) = tr.joins
                && tr.long - c.at < over
            {
                occ[x].push(Occ { at: at - (tr.long - c.at), car: i, v: c.v });
            }
            if let Some((old, _)) = c.change {
                occ[old].push(Occ { at: c.at, car: i, v: c.v });
            }
            for w in tr.gives_way.iter().filter(|w| w.cross && (c.at - w.along).abs() < LONG) {
                occ[w.track].push(Occ { at: w.at, car: i, v: 0.0 });
            }
        }
        for o in &mut occ {
            o.sort_by(|a, b| a.at.total_cmp(&b.at));
        }
        occ
    }

    /// What's in front of car `i`, as far as it looks: how far off, bumper to bumper, and how fast it's going.
    fn ahead(&self, i: usize, occ: &[Vec<Occ>]) -> Option<(f32, f32)> {
        let c = &self.cars[i];
        let mut best = None;
        let mut gone = 0.0f32;
        for (j, l) in c.legs.iter().enumerate().skip(c.leg) {
            let from = if j == c.leg { c.at } else { l.from };
            if let Some(o) = front(&occ[l.track], from, i).filter(|o| o.at <= l.to + LONG) {
                nearer(&mut best, gone + o.at - from - LONG, o.v);
                break;
            }
            gone += l.to - from;
            if gone > driving().look {
                break;
            }
        }
        // Still in the lane it's left, coming into one, and moving over from one: what's in front there too.
        let tr = &TRACKS[c.track()];
        if let Some((x, at, over)) = tr.leaves
            && c.at < over
            && let Some(o) = front(&occ[x], at + c.at, i)
        {
            nearer(&mut best, o.at - at - c.at - LONG, o.v);
        }
        if let Some((x, at, over)) = tr.joins
            && tr.long - c.at < over
        {
            let me = at - (tr.long - c.at);
            if let Some(o) = front(&occ[x], me, i) {
                nearer(&mut best, o.at - me - LONG, o.v);
            }
        }
        if let Some((old, _)) = c.change
            && let Some(o) = front(&occ[old], c.at, i)
        {
            nearer(&mut best, o.at - c.at - LONG, o.v);
        }
        best
    }

    /// How hard car `i` speeds up or brakes, for what's in front, the bends ahead, its line, and the drive-thru's stops.
    fn accel(&self, i: usize, occ: &[Vec<Occ>]) -> f32 {
        let c = &self.cars[i];
        let leg = c.legs[c.leg];
        let tr = &TRACKS[leg.track];
        let v0 = c.d.v0.min(tr.most_at(c.at));
        let mut a = idm(&c.d, c.v, v0, self.ahead(i, occ));
        let mut gone = 0.0f32;
        'legs: for (j, l) in c.legs.iter().enumerate().skip(c.leg) {
            let from = if j == c.leg { c.at } else { l.from };
            for &(s, most) in &TRACKS[l.track].slow {
                if (if j == c.leg { s <= from } else { s < from }) || s > l.to || most >= c.v {
                    continue;
                }
                let d = gone + s - from;
                if d > driving().look_slow {
                    break 'legs;
                }
                a = a.min(-ease((c.v * c.v - most * most) / (2.0 * (d - 1.0).max(0.5))));
            }
            gone += l.to - from;
            if gone > driving().look_slow {
                break;
            }
        }
        if let Some(next) = c.legs.get(c.leg + 1)
            && !TRACKS[next.track].gives_way.is_empty()
            && !c.committed
        {
            let d = leg.to - c.at;
            if d < driving().look {
                a = a.min(idm(&c.d, c.v, v0, Some((d - LONG / 2.0, 0.0))));
            }
        }
        if let Some(line) = line(leg.track)
            && line <= leg.to
            && line - c.at - LONG / 2.0 > 0.3
        {
            let d = line - c.at - LONG / 2.0;
            let stop = match self.signal.lights()[0] {
                Light::Green => false,
                Light::Amber => c.v * c.v / (2.0 * lights().amber_brake) < d,
                Light::Red => true,
            };
            if stop && d < driving().look {
                a = a.min(idm(&c.d, c.v, v0, Some((d, 0.0))));
            }
        }
        if leg.track == THRU
            && let Some(&s) = tr.stops.get(c.stop)
            && s - c.at > -1.0
        {
            a = a.min(idm(&c.d, c.v, v0, Some(((s - c.at + c.d.s0).max(0.05), 0.0))));
        }
        a.clamp(-9.0, c.d.a)
    }

    /// Whether car `i`, `to_line` from its line before `y`, can go: nothing it gives way to there is in the way, nor'll be before it's
    /// across or in, and some time to spare.
    fn clear(&self, i: usize, y: usize, to_line: f32) -> bool {
        let c = &self.cars[i];
        let patience = 1.0 - 0.45 * (c.waited / 40.0).min(1.0);
        TRACKS[y].gives_way.iter().all(|w| {
            let d = to_line.max(0.0) + w.along + LONG;
            let a = 0.7 * c.d.a;
            let need = ((-c.v + (c.v * c.v + 2.0 * a * d).sqrt()) / a).max(d / 9.0) + driving().spare * patience;
            self.cars.iter().enumerate().all(|(j, p)| {
                if j == i {
                    return true;
                }
                let Some(off) = p.until(w.track, w.at) else { return true };
                if off < -LONG * 1.2 {
                    return true;
                }
                if off <= LONG * 1.2 {
                    return false;
                }
                if p.held(w.track) || self.stops_short(p, off) || p.arrives(off) >= need {
                    return true;
                }
                // Coming into its lane ahead of it, as long as it needn't brake hard for that: into a queue, say.
                let gap = off - p.v * (need - driving().spare * patience) - LONG;
                !w.cross && gap > 2.0 && idm(&p.d, p.v, p.d.v0, Some((gap, c.v.max(4.0)))) > -driving().safe
            })
        })
    }

    /// Whether `p`, `off` from where it'd meet something, stops at the junction's light before it gets there.
    fn stops_short(&self, p: &Car, off: f32) -> bool {
        let Some(line) = line(p.track()) else { return false };
        let d = line - p.at - LONG / 2.0;
        if d <= 0.3 || d > off || line > p.legs[p.leg].to {
            return false;
        }
        match self.signal.lights()[0] {
            Light::Green => false,
            Light::Amber => p.v * p.v / (2.0 * lights().amber_brake) < d,
            Light::Red => true,
        }
    }

    /// Car `i` at its line: let go, if it's clear.
    fn consider(&mut self, i: usize) {
        let c = &self.cars[i];
        if c.committed {
            return;
        }
        let Some(next) = c.legs.get(c.leg + 1).copied() else { return };
        if TRACKS[next.track].gives_way.is_empty() {
            return;
        }
        let to_line = c.legs[c.leg].to - c.at;
        if to_line > (c.v * 1.5).max(LONG) {
            return;
        }
        // Off the side road on its green; or right on red, once it's stopped.
        let side = self.signal.lights()[1];
        let lit = match c.track() {
            IN_LEFT => side == Light::Green,
            IN_RIGHT => side == Light::Green || c.waited >= 1.0,
            _ => true,
        };
        let go = lit && self.clear(i, next.track, to_line);
        let c = &mut self.cars[i];
        if go {
            c.committed = true;
        } else if c.v < 0.5 {
            c.waited += DT;
        }
    }

    /// Whether car `i`, on lane `a`, moves over a lane, and to which: MOBIL's sum.
    fn mobil(&self, i: usize, a_lane: usize, occ: &[Vec<Occ>]) -> Option<usize> {
        let c = &self.cars[i];
        let gap = |o: Option<Occ>, at: f32| o.map(|o| (o.at - at - LONG, o.v));
        let lead_a = front(&occ[a_lane], c.at, i);
        let here = idm(&c.d, c.v, c.d.v0, gap(lead_a, c.at));
        // What the one behind it gains when it's gone.
        let o_gain = behind(&occ[a_lane], c.at, i).map_or(0.0, |o| {
            let od = &self.cars[o.car].d;
            idm(od, o.v, od.v0, gap(lead_a, o.at)) - idm(od, o.v, od.v0, Some((c.at - o.at - LONG, c.v)))
        });
        let side = if a_lane < 4 { 0..4 } else { 4..8 };
        let mut best: Option<(f32, usize)> = None;
        for b in [a_lane.wrapping_sub(1), a_lane + 1] {
            if !side.contains(&b) {
                continue;
            }
            if !free_to_change(b, lane_x(b, c.at)) {
                continue;
            }
            let (lead, back) = (front(&occ[b], c.at, i), behind(&occ[b], c.at, i));
            if lead.is_some_and(|l| l.at - c.at < LONG + 2.0) || back.is_some_and(|f| c.at - f.at < LONG + 2.0) {
                continue;
            }
            let there = idm(&c.d, c.v, c.d.v0, gap(lead, c.at));
            if there < -driving().safe {
                continue;
            }
            let f_gain = match back {
                None => 0.0,
                Some(f) => {
                    let fd = &self.cars[f.car].d;
                    let then = idm(fd, f.v, fd.v0, Some((c.at - f.at - LONG, c.v)));
                    if then < -driving().safe {
                        continue;
                    }
                    then - idm(fd, f.v, fd.v0, gap(lead, f.at))
                }
            };
            let gain = there - here + driving().polite * (f_gain + o_gain) + if b > a_lane { driving().keep_right } else { -driving().keep_right };
            if gain > driving().gain && best.is_none_or(|(g, _)| gain > g) {
                best = Some((gain, b));
            }
        }
        best.map(|(_, b)| b)
    }

    /// Who moves over a lane this step: each car thinks about it once a second, away from the junction and the road's ends.
    fn changes(&mut self, occ: &[Vec<Occ>]) {
        let mut taken = [false; 8];
        let mut moves = Vec::new();
        for (i, c) in self.cars.iter().enumerate() {
            if (self.k + i64::from(c.id)) % 20 != 0 || c.legs.len() != 1 || c.change.is_some() || c.cool > 0.0 || c.v < 4.0 {
                continue;
            }
            let lane = c.track();
            if lane >= 8 || !free_to_change(lane, lane_x(lane, c.at)) || c.at > TRACKS[lane].long - 120.0 || c.at < 60.0 {
                continue;
            }
            if let Some(b) = self.mobil(i, lane, occ)
                && !taken[lane]
                && !taken[b]
            {
                taken[lane] = true;
                taken[b] = true;
                moves.push((i, b));
            }
        }
        for (i, b) in moves {
            let k = self.k;
            let c = &mut self.cars[i];
            c.change = Some((c.legs[0].track, 0.0));
            c.legs[0].track = b;
            c.cool = 6.0 + 6.0 * h01(&[i64::from(c.id), k, 5]);
        }
    }

    /// Everyone moved on a step, onto the next leg of its way past the end of one, and off the road past the end of its last.
    fn drive(&mut self, acc: &[f32]) {
        for (c, &a) in self.cars.iter_mut().zip(acc) {
            let ds = if c.v + a * DT < 0.0 {
                let s = c.v * c.v / (-2.0 * a);
                c.v = 0.0;
                s
            } else {
                let s = c.v * DT + 0.5 * a * DT * DT;
                c.v += a * DT;
                s
            };
            c.acc = a;
            c.at += ds;
            c.gone += ds;
            c.cool -= DT;
            c.change = c.change.map(|(old, u)| (old, u + DT / driving().change)).filter(|&(_, u)| u < 1.0);
            if c.track() == THRU
                && let Some(&s) = TRACKS[THRU].stops.get(c.stop)
                && (s - c.at).abs() < 1.2
                && c.v < 0.3
            {
                c.dwell += DT;
                if c.dwell >= c.dwells[c.stop] {
                    c.stop += 1;
                    c.dwell = 0.0;
                }
            }
            while c.at > c.legs[c.leg].to && c.leg + 1 < c.legs.len() {
                let over = c.at - c.legs[c.leg].to;
                c.leg += 1;
                c.at = c.legs[c.leg].from + over;
                c.committed = false;
                c.waited = 0.0;
            }
        }
        self.cars.retain(|c| c.leg + 1 < c.legs.len() || c.at <= c.legs[c.leg].to);
    }

    /// Cars due on this second, as busy as it is, and on where there's room.
    fn arrive(&mut self, occ: &[Vec<Occ>]) {
        let s = self.k * STEP_MS / 1000;
        if (self.k * STEP_MS).rem_euclid(1000) == 0 {
            let level = busy(s);
            for (n, &(_, share)) in SOURCES.iter().enumerate() {
                let rate = (driving().quiet + (driving().rush - driving().quiet) * level) / 3600.0 * share;
                if h01(&[s, n as i64, 61]) < rate {
                    self.due[n] = (self.due[n] + 1).min(3);
                }
            }
        }
        for (n, &(track, _)) in SOURCES.iter().enumerate() {
            if self.due[n] == 0 {
                continue;
            }
            let kind = self.kind(n, h01(&[self.k, n as i64, 62]), 0.0);
            let mut car = self.made(kind, [self.k, n as i64]);
            let first = front(&occ[track], -1.0, usize::MAX);
            if let Some(f) = first {
                if f.at < 300.0 {
                    car.v = car.v.min(f.v + 3.0);
                }
                if f.at - LONG < car.d.s0 + car.v * car.d.t + 4.0 {
                    continue;
                }
            }
            if track == SIDE_IN {
                car.v = car.v.min(22.0);
            }
            self.due[n] -= 1;
            self.cars.push(car);
        }
    }

    /// The junction's lights on a step: the road's green held until somebody's at the side road's lights (or a few for its right
    /// turn, which can go on red), or somebody's waited a while to turn left off the road, and then a minute at the most; the side
    /// road's while anybody's coming up to them.
    fn lights(&mut self) {
        let near = |track: usize| self.cars.iter().filter(|c| c.track() == track && TRACKS[track].long - c.at < 40.0).count();
        let (left, right) = (near(IN_LEFT), near(IN_RIGHT));
        let turning = self.cars.iter().any(|c| c.waited > 15.0 && c.legs.get(c.leg + 1).is_some_and(|l| l.track == LEFT_OUT));
        let s = &mut self.signal;
        s.t += DT;
        let next = match s.phase {
            0 => (s.t >= lights().road_green[0] && (left > 0 || right >= 3 || turning)) || (s.t >= lights().road_green[1] && left + right > 0),
            3 => s.t >= lights().side_green[1] || (s.t >= lights().side_green[0] && left + right == 0),
            1 | 4 => s.t >= lights().amber,
            _ => s.t >= lights().all_red,
        };
        if next {
            s.phase = (s.phase + 1) % 6;
            s.t = 0.0;
        }
    }

    fn step(&mut self) {
        self.k += 1;
        self.lights();
        let occ = self.occupancy();
        let acc: Vec<f32> = (0..self.cars.len()).map(|i| self.accel(i, &occ)).collect();
        for i in 0..self.cars.len() {
            self.consider(i);
        }
        self.changes(&occ);
        self.drive(&acc);
        let occ = self.occupancy();
        self.arrive(&occ);
    }

    fn snapshot(&self) -> Seen {
        let t = (self.k * STEP_MS).rem_euclid(3_600_000) as f32 / 1000.0;
        Seen { cars: self.cars.iter().map(|c| c.seen(t)).collect(), lights: self.signal.lights() }
    }

    /// Stepped on to `k` (or begun again for it, far on or before what's kept), the last few kept.
    fn reach(&mut self, k: i64) {
        if self.k == i64::MIN || k > self.k + CATCH_UP || self.kept.front().is_some_and(|&(j, _)| k - 1 < j) {
            *self = Road::begin(k);
        }
        while self.k < k {
            self.step();
            if self.k > k - KEPT as i64 {
                if self.kept.len() >= KEPT {
                    self.kept.pop_front();
                }
                self.kept.push_back((self.k, Arc::new(self.snapshot())));
            }
        }
    }

    fn kept_at(&self, k: i64) -> Arc<Seen> {
        match self.kept.binary_search_by_key(&k, |(j, _)| *j) {
            Ok(i) => self.kept[i].1.clone(),
            Err(0) => self.kept.front().map(|(_, g)| g.clone()).unwrap_or_default(),
            Err(_) => self.kept.back().map(|(_, g)| g.clone()).unwrap_or_default(),
        }
    }

    /// The road at `ms`: between the steps either side of it.
    fn when(&mut self, ms: i64) -> Arc<Seen> {
        if let Some((m, g)) = &self.last
            && *m == ms
        {
            return g.clone();
        }
        let k = ms.div_euclid(STEP_MS);
        let f = (ms - k * STEP_MS) as f32 / STEP_MS as f32;
        self.reach(k + 1);
        let (a, b) = (self.kept_at(k), self.kept_at(k + 1));
        let g = Arc::new(Seen { cars: between(&a.cars, &b.cars, f), lights: b.lights });
        self.last = Some((ms, g.clone()));
        g
    }
}

/// Each car `f` of the way from where it is in `a` to where it is in `b` (both in the order they came on); one that's in only one of
/// them where it is there.
fn between(a: &[Going], b: &[Going], f: f32) -> Vec<Going> {
    let mut out = Vec::with_capacity(b.len());
    let mut j = 0;
    for y in b {
        while j < a.len() && a[j].id < y.id {
            j += 1;
        }
        match a.get(j).filter(|x| x.id == y.id) {
            Some(x) => {
                let mix = |p: V3, q: V3| add(p, mul(sub(q, p), f));
                out.push(Going { at: mix(x.at, y.at), way: norm(mix(x.way, y.way)), turn: x.turn + (y.turn - x.turn) * f, speed: x.speed + (y.speed - x.speed) * f, gone: x.gone + (y.gone - x.gone) * f, ..y.clone() });
            }
            None => out.push(y.clone()),
        }
    }
    out
}

/// The road as it's asked for: where it's got to, which every set and the card are near; and one of its own for whoever asks for a
/// moment before what that keeps (a set far behind, a film gone back), so that the road the rest see never begins again for them.
struct Roads {
    now: Option<Road>,
    then: Option<Road>,
}

impl Roads {
    fn when(&mut self, ms: i64) -> Arc<Seen> {
        let now = self.now.get_or_insert_with(Road::none);
        if now.kept.front().is_none_or(|&(j, _)| ms.div_euclid(STEP_MS) >= j) {
            now.when(ms)
        } else {
            self.then.get_or_insert_with(Road::none).when(ms)
        }
    }
}

#[cfg(not(test))]
static ROAD: std::sync::Mutex<Roads> = std::sync::Mutex::new(Roads { now: None, then: None });

#[cfg(test)]
thread_local! {
    static ROAD: std::cell::RefCell<Roads> = const { std::cell::RefCell::new(Roads { now: None, then: None }) };
}

/// The road at `ms` (since 1970, on the game's clock), as it's seen.
pub(super) fn cars(ms: i64) -> Arc<Seen> {
    #[cfg(not(test))]
    return ROAD.lock().unwrap_or_else(std::sync::PoisonError::into_inner).when(ms);
    #[cfg(test)]
    ROAD.with_borrow_mut(|r| r.when(ms))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An hour of the road from a moment (`PMS_ROAD_HOUR` hours on from the test's own, for another), every step: no two cars are ever
    /// in each other (what's in a lane, and what crosses it or comes into it); every way off and onto the road is taken, often; nobody
    /// stands still long, at the lights, a line or the drive-thru; there's always some going by the park, never a crowd but in a
    /// queue at the lights; and they get past each other.
    #[test]
    fn the_road_flows() {
        let hour: i64 = std::env::var("PMS_ROAD_HOUR").ok().and_then(|h| h.parse().ok()).unwrap_or(0);
        let began = (1_797_000_000_000i64 + hour * 3_600_000) / STEP_MS;
        let mut road = Road::begin(began);
        let (mut worst, mut waits, mut none_near, mut longest_none, mut most_near, mut turned) = ((f32::MAX, 0i64, 0u32, 0u32), 0.0f32, 0u32, 0u32, 0usize, [0u32; 6]);
        let mut was: Vec<(u32, Kind)> = Vec::new();
        let (mut speeds, mut counted, mut changes) = (0.0f64, 0u64, 0u32);
        let mut stood: std::collections::HashMap<u32, f32> = std::collections::HashMap::new();
        let (mut all_near, mut looked) = (0usize, 0usize);
        for n in 0..72_000 {
            road.step();
            for c in &road.cars {
                let s = stood.entry(c.id).or_insert(0.0);
                *s = if c.v < 0.5 { *s + DT } else { 0.0 };
                waits = waits.max(*s);
                if c.change.is_some_and(|(_, u)| u < DT / driving().change + 1e-4) {
                    changes += 1;
                }
            }
            if n % 5 != 0 {
                continue;
            }
            let cars = road.snapshot().cars;
            let near = cars.iter().filter(|c| c.at[0].abs() < 330.0 && c.at[1] < 8.0).count();
            most_near = most_near.max(near);
            all_near += near;
            looked += 1;
            if near == 0 {
                none_near += 1;
                longest_none = longest_none.max(none_near);
            } else {
                none_near = 0;
            }
            for c in &road.cars {
                speeds += f64::from(c.v);
                counted += 1;
            }
            // Any two whose boxes (a car's length and width, a little less) overlap, in either's own way.
            let mut grid: std::collections::HashMap<(i32, i32), Vec<usize>> = std::collections::HashMap::new();
            for (i, c) in cars.iter().enumerate() {
                grid.entry(((c.at[0] / 8.0).floor() as i32, (c.at[2] / 8.0).floor() as i32)).or_default().push(i);
            }
            for (i, x) in cars.iter().enumerate() {
                let (gx, gz) = ((x.at[0] / 8.0).floor() as i32, (x.at[2] / 8.0).floor() as i32);
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        for &j in grid.get(&(gx + dx, gz + dz)).map_or(&[][..], |v| &v[..]) {
                            if j <= i || (x.at[1] - cars[j].at[1]).abs() > 2.0 {
                                continue;
                            }
                            let y = &cars[j];
                            let d = sub(y.at, x.at);
                            let inside = |w: V3| {
                                let w = norm([w[0], 0.0, w[2]]);
                                let along = (d[0] * w[0] + d[2] * w[2]).abs();
                                let across = (d[0] * w[2] - d[2] * w[0]).abs();
                                along < 4.2 && across < 1.8
                            };
                            let gap = far(x.at, y.at);
                            if inside(x.way) && inside(y.way) && gap < worst.0 {
                                worst = (gap, n, x.id, y.id);
                            }
                        }
                    }
                }
            }
            // Who's gone off the road since, and which way they went.
            let now: std::collections::HashSet<u32> = road.cars.iter().map(|c| c.id).collect();
            for (id, kind) in &was {
                if !now.contains(id) {
                    let k = match kind {
                        Kind::Through(_) => 0,
                        Kind::LeftOut => 1,
                        Kind::RightOut => 2,
                        Kind::LeftIn => 3,
                        Kind::RightIn => 4,
                        Kind::Thru => 5,
                    };
                    turned[k] += 1;
                }
            }
            was = road.cars.iter().map(|c| (c.id, kind_of(c))).collect();
        }
        println!("closest overlap {worst:?}; longest stood still {waits:.1} s; longest with none by the park {:.1} s, most there {most_near}, {:.1} on the whole; gone by: through {} left off {} right off {} left on {} right on {} drive-thru {}; lane changes {changes}; mean speed {:.1} m/s", f64::from(longest_none) * 0.25, all_near as f64 / looked.max(1) as f64, turned[0], turned[1], turned[2], turned[3], turned[4], turned[5], speeds / counted.max(1) as f64);
        assert!(worst.0 == f32::MAX, "two cars in each other: {worst:?}");
        assert!(waits < 120.0, "{waits}");
        assert!(turned[1..].iter().all(|&n| n >= 20), "{turned:?}");
        assert!(longest_none < 4 * 60 && most_near < 160 && (20..70).contains(&(all_near / looked.max(1))), "{longest_none} {most_near} {all_near}");
        assert!(changes > 100, "{changes}");
    }

    fn kind_of(c: &Car) -> Kind {
        match c.legs.get(1).map(|l| l.track) {
            Some(LEFT_OUT) => Kind::LeftOut,
            Some(RIGHT_OUT) => Kind::RightOut,
            Some(IN_LEFT) => Kind::LeftIn,
            Some(IN_RIGHT) => Kind::RightIn,
            Some(THRU) => Kind::Thru,
            _ => Kind::Through(c.legs[0].track),
        }
    }

    /// Whoever begins near a moment begins the same road, and asking twice for a moment gives the same; and going back to it after a
    /// while on (a film again from its start) gives the same again, without the road the rest see beginning again.
    #[test]
    fn whoever_asks_sees_the_same() {
        // Halfway between two of the moments it begins from, so that both begin from the same one.
        let ms = 1_797_000_015_456i64;
        let (mut a, mut b) = (Road::none(), Road::none());
        let x = a.when(ms);
        b.when(ms - 4_000);
        let y = b.when(ms);
        assert_eq!(x.cars.len(), y.cars.len());
        for (p, q) in x.cars.iter().zip(y.cars.iter()) {
            assert!(p.id == q.id && far(p.at, q.at) < 1e-3, "{:?} {:?}", p.at, q.at);
        }
        assert!(Arc::ptr_eq(&a.when(ms), &x));
        let mut roads = Roads { now: None, then: None };
        let first = roads.when(ms);
        for k in 1..=200 {
            roads.when(ms + k * 250);
        }
        let ahead = roads.now.as_ref().map(|r| r.k);
        let again = roads.when(ms);
        assert!(first.cars.len() == again.cars.len() && first.cars.iter().zip(&again.cars).all(|(p, q)| p.id == q.id && far(p.at, q.at) < 1e-3));
        assert_eq!(roads.now.as_ref().map(|r| r.k), ahead);
    }
}
