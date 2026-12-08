//! The skate park on the Moon, the lines he skates through it, and what's round it.
//!
//! - **The park** is what the bumps' Moon is (bumps.rs's `moon_top`: its greys, its craters), with what a park has, in the Moon's
//!   own concrete: by his spot, the flag (flag.rs), a quarter pipe and a ledge behind him; what each of his lines rides (a rail and
//!   a quarter pipe off to the right and back, a kicker, a pad and a quarter pipe off to the left and back); the vert, a half pipe
//!   four metres and more of transition, its near end open, back on the left where it shows at the picture's edge with whoever's
//!   airing out of it against the sky; a mini ramp, a funbox, a stair set with its handrail, a spine, a bank and ledges; and the
//!   lander, far off. Past it all, a road across with its lamps and a side road going off at a junction (the cars on them are
//!   traffic.rs's), the Moon going on to a low rim all round, so that it looks right from anywhere a camera stands.
//! - **A way** (`Way`) is worked out once, a step at a time, as he'd ride it in a skate game (its speed, and Earth's gravity, not
//!   the Moon's): pushed up to speed, carved round on the flat, popped onto a rail on an arc, up a ramp losing speed as he climbs,
//!   over its lip and back in, pumped across a half pipe. Each moment is where he is (across, up, along), which way the ground
//!   he's on goes (`ch::ROOT_HEAD`), how far it's tipped up along that, how far he leans into a carve, and how far round his own
//!   way he's been turned for it. The pieces of the park are put where a way has him, so the two can't disagree. His body's keys
//!   (moves.rs's `line`, `line_2`, `vert`) are at the times it says (`Marks`, `Marks2`, `Marks3`).
//! - **Home** is worked out too: from wherever a line has left him, round on two carves and a straight between (the shortest of
//!   the four ways a car would), into a straight run along the camera's way to his spot, slid to a stop there to the millimetre.
//! - The crew (crew.rs) ride ways of their own, made here the same way, on the vert and the mini ramp.
//! - **The back lane** runs along behind his spot (behind the camera's home), a street run of its own: a stair set with a handrail
//!   down it, a flat bar, a manual pad, and a big quarter pipe at its far end. The lines lines.rs puts together from legs ride it,
//!   each leg a piece of the sim here (`over`, `grind`, `push_to`, `quarter`): up a bank and across a plaza as fast as
//!   what's left of his speed after the climb, down a handrail faster than he got on it, pushes to speed up, a quarter pipe's air
//!   as big as the speed he brings to it.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::LazyLock;

use super::super::bumps::{BOOT, GOLD, NAVY, PEE, RED, moon_top};
use super::super::solid::{Face, Mesh, Rgb, Side, V3, add, all, color, cross, cube, mul, norm, one, only, sub, textured};
use super::rig::{Pose, Xf, ch, put};

pub(super) const CONCRETE: Rgb = [176, 176, 186];
pub(super) const CONCRETE_DARK: Rgb = [140, 140, 152];
pub(super) const STEEL: Rgb = [206, 208, 220];
pub(super) const ASPHALT: Rgb = [52, 52, 62];
pub(super) const CURB: Rgb = [150, 150, 160];
const LINE_PAINT: Rgb = [228, 210, 120];
/// A lamp's light, and the pool of it on the road (the street's lamps are blue); the far Moon, and its rim.
pub(super) const LAMP: Rgb = [255, 238, 188];
pub(super) const BLUE_LAMP: Rgb = [70, 170, 255];
pub(super) const BLUE_POOL: Rgb = [46, 70, 104];
/// A floodlight's face, and the light it and a street lamp throw where global illumination's on (gi.rs's): as bright as each lights
/// what faces it square on from a metre off, the drawing's 1 being as lit as a face gets by day. Warm white over the park; the
/// street's cool, as its lamps look.
pub(super) const FLOOD: Rgb = [255, 246, 222];
pub(super) const FLOOD_LIGHT: [f32; 3] = [520.0, 495.0, 430.0];
pub(super) const STREET_LIGHT: [f32; 3] = [13.0, 18.0, 24.0];
/// The floodlights over the park (as a night skate park has them): each pole's foot, round the park's
/// edge on open ground, clear of every line, and the point on the park its heads are aimed at; and how tall the poles are.
pub(super) const FLOODS: [([f32; 2], V3); 6] = [([-38.0, -8.0], [-12.0, 0.0, 8.0]), ([36.0, -9.0], [12.0, 0.0, 8.0]), ([-41.0, 24.0], [-15.0, 0.0, 24.0]), ([41.0, 20.0], [15.0, 0.0, 22.0]), ([-20.0, 48.0], [-8.0, 0.0, 32.0]), ([22.0, 49.0], [8.0, 0.0, 34.0])];
pub(super) const FLOOD_HIGH: f32 = 14.0;
pub(super) const FAR: Rgb = [134, 134, 144];
const RIM: Rgb = [118, 118, 130];
const SHADOW: Rgb = [60, 60, 68];
/// A half pipe's flat over the Moon's.
pub(super) const PIPE_FLAT: f32 = 0.01;

/// Gravity on his ways, in m/s²: a skate game's, Earth's. The Moon's (moves.rs's `GRAVITY`) is the dust's.
pub(super) const FALL: f32 = 9.81;
/// How fast he rides, in m/s; the rail's top over the ground, and how far under it his wheels' foot is on it (its trucks sit on
/// it, or its deck does); the quarter pipes' radius on his lines. Faster than a skater rides a park (real cruising's 3 to 6 m/s, a skate game's several times that): the park's first lines, keyed by hand, at this;
/// `lines.rs` pushes to more between spots.
const SPEED: f32 = 7.0;
/// What slows a board that's only rolling, in m/s each second: its wheels and bearings (the same at any speed), and the air,
/// as the square of the speed (there's none on the Moon, but a game has it, and a skater on Earth knows it). A skater pushes to
/// make it up. Never below `DRAG_FLOOR` by it alone: past that he'd push, or he's stopping anyway.
const ROLL_DRAG: f32 = 0.16;
const AIR_DRAG: f32 = 0.0045;
const DRAG_FLOOR: f32 = 1.2;
/// A person on a thumbstick (`Going::humanize`): the stick's drift off the line, three slow waves (how often, in Hz, and how
/// much bend each asks for, per metre); how hard they steer back for how far off (per square metre) and for how far turned off
/// (per metre); and how long the board takes to answer a change of the stick (the rider's weight going over).
const STICK: [(f32, f32); 3] = [(0.27, 0.012), (0.61, 0.008), (1.3, 0.004)];
const BACK_ON: (f32, f32) = (0.03, 0.35);
const WEIGHT: f32 = 0.18;
/// How far off the line it ever lets him be, and over how far from a way's ends it comes and goes (none at either end: he's
/// lined up for what's there).
const OFF_MOST: f32 = 0.25;
const OFF_EASE: (f32, f32) = (2.5, 3.5);
const RAIL: f32 = 0.46;
pub(super) const ON_TRUCKS: f32 = 0.04;
pub(super) const ON_DECK: f32 = 0.085;
const RADIUS: f32 = 1.62;
/// The other line's kicker: the radius of its curve, and how far round it goes before it ends (in the air); and its pad's top.
const KICKER: f32 = 3.0;
const KICKED: f32 = 0.5;
pub(super) const PAD: f32 = 0.3;
/// How sharp a carve is on the way home, in metres of radius.
const HOME_TURN: f32 = 4.2;
/// The steps a way's worked out in, a second; and kept at.
const STEPS: f32 = 240.0;
const KEPT: f32 = 120.0;
const DT: f32 = 1.0 / STEPS;

/// A half pipe: the radius of its transitions, the straight up over each, the flat between, each deck, and how wide it is (along
/// its coping).
#[derive(Clone, Copy, Debug)]
pub(super) struct Pipe {
    pub r: f32,
    pub up: f32,
    pub flat: f32,
    pub deck: f32,
    pub wide: f32,
}

impl Pipe {
    /// How high its coping is.
    pub(super) fn high(&self) -> f32 {
        self.r + self.up
    }
}

/// The vert: four metres of transition and half a metre straight up, five of flat; where its flat's middle is, and which way it
/// goes (along x). Its near end (toward the camera) is open: he rides in there.
pub(super) const VERT: Pipe = Pipe { r: 4.0, up: 0.5, flat: 5.0, deck: 2.6, wide: 12.0 };
pub(super) const VERT_AT: V3 = [-21.0, 0.0, 31.0];
/// The mini ramp, back on the right.
pub(super) const MINI: Pipe = Pipe { r: 1.7, up: 0.2, flat: 2.6, deck: 1.6, wide: 6.0 };
pub(super) const MINI_AT: V3 = [13.0, 0.0, 30.0];
/// The road across, behind it all: eight lanes, four each way with a raised strip between. Its near edge, a lane's width, the
/// strip's; its far edge and its middle; each lane's middle (the near four going toward +x, the far four toward -x, the inside
/// ones first). The sidewalk along its near side, between it and the park, how wide; the side road (four lanes) off its far
/// side, its middle x and half its width.
pub(super) const ROAD_NEAR: f32 = 56.0;
const LANE_W: f32 = 3.5;
const MEDIAN: f32 = 2.0;
pub(super) const ROAD_FAR: f32 = ROAD_NEAR + 8.0 * LANE_W + MEDIAN;
pub(super) const ROAD_Z: f32 = (ROAD_NEAR + ROAD_FAR) / 2.0;
pub(super) const LANES: [f32; 8] = [
    ROAD_Z - MEDIAN / 2.0 - LANE_W * 0.5,
    ROAD_Z - MEDIAN / 2.0 - LANE_W * 1.5,
    ROAD_Z - MEDIAN / 2.0 - LANE_W * 2.5,
    ROAD_Z - MEDIAN / 2.0 - LANE_W * 3.5,
    ROAD_Z + MEDIAN / 2.0 + LANE_W * 0.5,
    ROAD_Z + MEDIAN / 2.0 + LANE_W * 1.5,
    ROAD_Z + MEDIAN / 2.0 + LANE_W * 2.5,
    ROAD_Z + MEDIAN / 2.0 + LANE_W * 3.5,
];
pub(super) const WALK: f32 = 5.0;
pub(super) const SIDE_X: f32 = 34.0;
pub(super) const ROAD_HALF: f32 = 7.0;
/// How far the ground and the road go, and the rim.
const NEAR_GROUND: f32 = 90.0;
const RIM_AT: f32 = 430.0;

/// When each part of the line begins, in seconds: for his body's keys.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Marks {
    pub carve: f32,
    pub carved: f32,
    pub pop: f32,
    pub on_rail: f32,
    pub off_rail: f32,
    pub down: f32,
    pub ramp: f32,
    pub lip: f32,
    pub back_in: f32,
    pub flat: f32,
    /// The rail again, on the way back: the pop, on it, off it, down.
    pub pop2: f32,
    pub on_rail2: f32,
    pub off_rail2: f32,
    pub down2: f32,
    /// Home: carved round, the straight run in (a manual most of it), and slid to a stop.
    pub home: Home,
}

/// The way home, as `home` works it out: the first carve, the straight, the second carve, the run in; a manual along the run in,
/// from when to when; and the slide to a stop.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Home {
    pub turn1: f32,
    pub straight: f32,
    pub turn2: f32,
    pub run_in: f32,
    pub manual: f32,
    pub manual_end: f32,
    pub slide: f32,
    pub stop: f32,
    /// Which way round each carve goes: 1, his way's heading growing (to the left of where he's going, from above); -1 the other.
    pub sides: [f32; 2],
}

/// When each part of the other line begins.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Marks2 {
    /// The kicker: onto its curve, off its end, and down.
    pub kick: f32,
    pub off: f32,
    pub down: f32,
    pub carve: f32,
    pub carved: f32,
    /// The pad: the pop, on it, off it, down.
    pub pop: f32,
    pub on_pad: f32,
    pub off_pad: f32,
    pub down2: f32,
    pub ramp: f32,
    pub lip: f32,
    pub back_in: f32,
    pub flat: f32,
    /// The pad again, on the way back.
    pub pop2: f32,
    pub on_pad2: f32,
    pub off_pad2: f32,
    pub down3: f32,
    pub home: Home,
}

/// What happens on a wall of a half pipe or a quarter pipe: up from its foot, over its lip (into the air), back in at the lip, and
/// on the flat again.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Wall {
    pub up: f32,
    pub lip: f32,
    pub back_in: f32,
    pub flat: f32,
}

/// When each part of the vert line begins: in at the open end, the carve onto the flat, five walls, the carve out, home.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Marks3 {
    pub way_in: f32,
    pub in_pipe: f32,
    pub carve: f32,
    pub walls: [Wall; 5],
    pub out: f32,
    pub outside: f32,
    pub home: Home,
}

/// A moment of a way: where (across, up, along), its heading, how far its ground's tipped up along that, how far it's gone along
/// its heading, how far he leans into a carve, and how far round his own way he's turned for it.
type At = [f32; 8];
pub(super) const X: usize = 0;
pub(super) const Y: usize = 1;
pub(super) const Z: usize = 2;
pub(super) const H: usize = 3;
pub(super) const TILT: usize = 4;
const S: usize = 5;
const LEAN: usize = 6;
const OFF: usize = 7;

/// A way through the park: each moment of it, `KEPT` times a second; and whether he's over the Moon's flat there.
pub(super) struct Way {
    at: Vec<At>,
    flat: Vec<bool>,
    /// Its pushes: from when to when his foot's on the ground for each (those it starts with, and any on the way to speed up).
    pub pushes: Vec<(f32, f32)>,
    /// Its airs out over a vert wall's coping, each of which the chase camera rides the wall with him for (`aloft`): from when to
    /// when.
    pub airs: Vec<(f32, f32)>,
}

/// Where he is and how he's going at a moment, for whoever's filming it (the cameras: mod.rs's `Shot`): where his wheels are, the
/// way his ground goes (the board's nose with nothing turned, as `ch::ROOT_HEAD` and the way's own turn have it), and his velocity
/// in m/s.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(super) struct Motion {
    pub at: V3,
    pub heading: f32,
    pub vel: V3,
}

impl Motion {
    /// How fast, in m/s.
    #[allow(dead_code)]
    pub(super) fn speed(&self) -> f32 {
        (self.vel[0] * self.vel[0] + self.vel[1] * self.vel[1] + self.vel[2] * self.vel[2]).sqrt()
    }
}

/// Which way a heading goes, across and along (the ground's x and z): solid's and rig.rs's turn about y, +x toward -z.
pub(super) fn dir(h: f32) -> [f32; 2] {
    [h.cos(), -h.sin()]
}

impl Way {
    pub(super) fn read(&self, t: f32) -> At {
        let Some(last) = self.at.last() else { return [0.0; 8] };
        let f = (t * KEPT).max(0.0);
        let i = f as usize;
        if i + 1 >= self.at.len() {
            return *last;
        }
        let (a, b, u) = (self.at[i], self.at[i + 1], f - i as f32);
        std::array::from_fn(|k| a[k] + (b[k] - a[k]) * u)
    }

    /// How far along its heading he's gone at `t` (for a pushing foot, on a straight).
    pub(super) fn along(&self, t: f32) -> f32 {
        self.read(t)[S]
    }

    /// The root of `p` carried to where the way has it at `t`: turning about its wheels, on a ramp, leant into a carve.
    pub(super) fn carry(&self, t: f32, p: &mut Pose) {
        let a = self.read(t);
        p.0[ch::ROOT_X] += a[X];
        p.0[ch::ROOT_Y] += a[Y];
        p.0[ch::ROOT_Z] += a[Z];
        p.0[ch::ROOT_HEAD] = a[H];
        p.0[ch::ROOT_TILT] += a[TILT];
        p.0[ch::ROOT_YAW] += a[OFF];
        // Leant about his way, which is the board's length only as far as he's turned along it.
        p.0[ch::ROOT_ROLL] += a[LEAN] * p.0[ch::ROOT_YAW].cos();
        p.0[ch::ROOT_PIVOT] = 0.0;
    }

    /// Where the camera's locked at `t`: on him, and up with him only when he's well off the ground, evened out over most of a
    /// second so that a hop is a hop on the screen and an air off a ramp keeps him in it. Where a ramp has his head toward the
    /// picture's right, which is its narrow side of him, it goes that way with him to keep it in.
    pub(super) fn focus(&self, t: f32) -> V3 {
        let n = 24;
        let up = (0..=n).map(|i| (self.read(t + (i as f32 / n as f32 - 0.5) * 0.8)[Y] - 0.55).max(0.0)).sum::<f32>() / (n + 1) as f32;
        let a = self.read(t);
        [a[X] + (-a[TILT].sin() * a[H].cos()).max(0.0), up * 0.9, a[Z]]
    }

    /// Which way's up off what he's under at `t`: out of a ramp's face, tipped as it is (level ground's straight up); in an air
    /// off a wall, the wall's, out over the flat. And how fast he's going which way, evened out over a fifth of a second.
    pub(super) fn surface(&self, t: f32) -> (V3, V3) {
        let a = self.read(t);
        let [dx, dz] = dir(a[H]);
        let (c, s) = (a[TILT].cos(), a[TILT].sin());
        let (p, q) = (self.read(t - 0.1), self.read(t + 0.1));
        ([-s * dx, c, -s * dz], [(q[X] - p[X]) / 0.2, (q[Y] - p[Y]) / 0.2, (q[Z] - p[Z]) / 0.2])
    }

    /// Where he is and how he's going at `t`.
    pub(super) fn motion(&self, t: f32) -> Motion {
        let (a, b, c) = (self.read(t - 0.02), self.read(t), self.read(t + 0.02));
        let vel = std::array::from_fn(|k| (c[k] - a[k]) / 0.04);
        Motion { at: [b[X], b[Y], b[Z]], heading: b[H] + b[OFF], vel }
    }

    /// How far round he's turned at `t`, all told: the ground's heading and his own turn along it (`ch::ROOT_HEAD`, and what
    /// `carry` adds to `ch::ROOT_YAW`). His body's own turn on top of it is what makes him face the camera, or not, at his spot.
    pub(super) fn turn_at(&self, t: f32) -> f32 {
        let a = self.read(t);
        a[H] + a[OFF]
    }

    /// How long it is.
    pub(super) fn len(&self) -> f32 {
        self.at.len() as f32 / KEPT
    }

    /// Whether he's over the Moon's flat at `t` (on it, on a rail, or in the air over either), where his shadow falls on it: not
    /// on a ramp, nor over its lip.
    pub(super) fn on_flat(&self, t: f32) -> bool {
        self.flat.get((t * KEPT).max(0.0) as usize).copied().unwrap_or(true)
    }

    /// How far into a run of airs out over vert walls' copings he is at `t` (`airs`, those no more than `AIR_RUN` apart, wall to
    /// wall across a pipe), 0 to 1, eased: the chase camera rides the walls with him through it (cam.rs), going over to it as he
    /// goes up the first wall, on it all through, pumping across the flat between them too, and back off it once he's back on the
    /// flat after the last. Every air off a vert wall, however small; going over as quick as `AIR_CAM` for the biggest, quicker
    /// for a smaller (`air_pace`): the less time he's up there, the less the camera has.
    pub(super) fn aloft(&self, t: f32) -> Option<f32> {
        let ease = |x: f32| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        self.air_runs().iter().map(|r| ease((t - r.from) / r.lead) * ease((r.until - t) / r.fade)).filter(|k| *k > 0.0).max_by(f32::total_cmp)
    }

    /// Its runs of airs (`aloft`), each from when the camera begins going over to riding the wall with him to when it's back off
    /// it, and how long it takes going over and coming back.
    pub(super) fn air_runs(&self) -> Vec<AirRun> {
        // Each run: from the first's start to the last's end, and how long the first and the last hang.
        let mut runs: Vec<(f32, f32, f32, f32)> = Vec::new();
        for &(a, b) in &self.airs {
            match runs.last_mut() {
                Some(run) if a - run.1 <= AIR_RUN => (run.1, run.3) = (b, b - a),
                _ => runs.push((a, b, b - a, b - a)),
            }
        }
        let (lead, hold, fade) = AIR_CAM;
        runs.iter()
            .map(|&(a, b, first, last)| {
                let (lead, k) = (lead * air_pace(first), air_pace(last));
                AirRun { from: a - lead, until: b + (hold + fade) * k, lead, fade: fade * k }
            })
            .collect()
    }
}

/// A run of airs as the camera rides it (`Way::air_runs`).
#[derive(Clone, Copy, Debug)]
pub(super) struct AirRun {
    pub from: f32,
    pub until: f32,
    pub lead: f32,
    pub fade: f32,
}

/// How long before the first coping of a run of airs the camera begins going over to riding the wall with him (and it's over
/// by the coping), how long after he's back in from the last it stays on it (to the flat), and how long it takes coming back off.
const AIR_CAM: (f32, f32, f32) = (0.8, 0.8, 0.8);
/// The most from one air's end to the next's start for them to be one run (wall to wall across a pipe, pumping between).
const AIR_RUN: f32 = 3.0;
/// How long the biggest airs hang, that the camera takes all of `AIR_CAM` going over for; one that hangs less, a part of it as
/// much less, but no less than half (`air_pace`). (Every air out of a wall straight up counts, the vert's, a quarter pipe's, the
/// mini's.)
const AIR_CAM_FULL: f32 = 1.2;

/// How much of `AIR_CAM`'s times the camera takes over an air that hangs `hang` seconds.
fn air_pace(hang: f32) -> f32 {
    (hang / AIR_CAM_FULL).clamp(0.5, 1.0)
}

/// A way being worked out: the time, where he is, his heading and how far along it he's gone, how fast he's going along it (less
/// than nothing, backward), how far round his own way he's turned; and what's kept of it.
#[derive(Default)]
pub(super) struct Going {
    pub t: f32,
    pub x: f32,
    pub z: f32,
    pub h: f32,
    s: f32,
    pub v: f32,
    off: f32,
    lean: f32,
    at: Vec<At>,
    flat: Vec<bool>,
    steps: usize,
    airs: Vec<(f32, f32)>,
    /// The pushes a way's straights have needed to keep up their speed (`cruise`), not yet taken (`made`); and whether its
    /// straights are only rolled, as on the park's first lines till they're on their way home (their bodies are keyed by hand,
    /// moves.rs, its pushes where they know them).
    made: Vec<(f32, f32)>,
    rolled: bool,
    /// Which take of a way this is (0, the first): what the hand on the stick does differently each time.
    pub seed: i64,
    /// Whether a way round (`route`) found none that keeps clear, and went through what stands: a roam that does is thrown out.
    pub stuck: bool,
}

impl Going {
    /// Starting at a place, heading, and speed.
    pub(super) fn from(x: f32, z: f32, h: f32, v: f32) -> Going {
        Going { x, z, h, v, ..Going::default() }
    }

    /// A step taken: he's `y` up, on something `tilt` nose-up along his heading.
    fn step(&mut self, y: f32, tilt: f32) {
        self.step_over(y, tilt, tilt.abs() < 0.02);
    }

    /// The same, saying whether the Moon's flat is under him.
    fn step_over(&mut self, y: f32, tilt: f32, flat: bool) {
        // No way's ever two minutes long: one that is never ends (a goal he can't reach).
        assert!(self.t < 120.0, "a way that never ends, at ({:.2}, {:.2}) going {:.2} m/s", self.x, self.z, self.v);
        if self.steps.is_multiple_of((STEPS / KEPT) as usize) {
            self.at.push([self.x, y, self.z, self.h, tilt, self.s, self.lean, self.off]);
            self.flat.push(flat);
        }
        self.steps += 1;
        self.t += DT;
    }

    /// What a step of rolling (on wheels, or only in the air) takes off his speed: toward nothing, not past `DRAG_FLOOR`.
    fn drag(&mut self, rolling: bool) {
        let a = if rolling { ROLL_DRAG } else { 0.0 } + AIR_DRAG * self.v * self.v;
        if self.v.abs() > DRAG_FLOOR {
            self.v -= self.v.signum() * (a * DT).min(self.v.abs() - DRAG_FLOOR);
        }
    }

    /// The same as a part of his energy, a mass's worth (for `over`, which keeps that): what a step `d` long costs.
    fn drag_energy(&self, d: f32) -> f32 {
        if self.v.abs() > DRAG_FLOOR { (ROLL_DRAG + AIR_DRAG * self.v * self.v) * d.abs() } else { 0.0 }
    }

    /// Moved `d` along his heading.
    fn go(&mut self, d: f32) {
        let [dx, dz] = dir(self.h);
        self.x += dx * d;
        self.z += dz * d;
        self.s += d;
    }

    /// The pushes a line starts with, toward `way` (1: the nose): each speeding him up while his foot's on the ground (shorter
    /// each time, as the ground goes by faster); then rolling, until `until`.
    pub(super) fn pushed(&mut self, way: f32, until: f32) -> Vec<(f32, f32)> {
        let pushes = [(0.22, 0.52), (0.86, 1.03), (1.34, 1.45)];
        let fast = [2.8, 5.0, SPEED];
        let mut v = 0.0f32;
        while self.t < until {
            for (i, (from, until)) in pushes.into_iter().enumerate() {
                if (from..until).contains(&self.t) {
                    let was = if i == 0 { 0.0 } else { fast[i - 1] };
                    v = (v + (fast[i] - was) / (until - from) * DT).min(fast[i]);
                }
            }
            self.go(way * v * DT);
            self.step(0.0, 0.0);
        }
        self.v = way * SPEED;
        pushes.to_vec()
    }

    /// Rolling at `y` up, slowing as a board does (`drag`), until `done` says so (of the time and of how far along his heading
    /// he's gone).
    fn roll(&mut self, y: f32, done: impl Fn(f32, f32) -> bool) {
        while !done(self.t, self.s) {
            self.drag(true);
            self.go(self.v * DT);
            self.step(y, 0.0);
        }
    }

    /// Straight on along the flat to `goal` along, pushing to keep up `v` as a skater does on a long way, where the drag's taken
    /// enough off it to be worth a push: each push as `push_on`'s, none in the first moments of it (out of the carve before it),
    /// none so near its end that the foot wouldn't be back up before the carve after. The pushes are kept for `made`.
    fn cruise(&mut self, goal: f32, v: f32) {
        if self.rolled {
            self.roll(0.0, |_, s| s >= goal);
            return;
        }
        let t0 = self.t;
        let mut last = f32::MIN;
        while self.s < goal {
            let left = goal - self.s;
            if self.v < v - 0.6 && self.t - t0 > 0.3 && self.t - last > 0.42 && left > self.v * 1.0 + 0.6 {
                let after = 0.42 * 1.1 * (ROLL_DRAG + AIR_DRAG * v * v);
                let (want, long, (p0, va)) = (self.v + (v + after - self.v).min(0.8), (0.5 / (self.v + 0.4).max(1.0)).clamp(0.06, 0.3), (self.t, self.v));
                while self.t - p0 < long {
                    self.v = va + (want - va) * ((self.t - p0) / long).min(1.0);
                    self.go(self.v * DT);
                    self.step(0.0, 0.0);
                }
                self.v = want;
                self.made.push((p0, self.t));
                last = self.t;
                continue;
            }
            self.drag(true);
            self.go(self.v * DT);
            self.step(0.0, 0.0);
        }
    }

    /// The pushes `cruise` has made since this was last asked, from when to when each.
    pub(super) fn made(&mut self) -> Vec<(f32, f32)> {
        std::mem::take(&mut self.made)
    }

    /// For how long, as fast as he's going.
    pub(super) fn roll_for(&mut self, y: f32, long: f32) {
        let until = self.t + long;
        self.roll(y, |t, _| t >= until);
    }

    /// For `long` seconds on the flat, his speed going evenly to `to` (pumped, or let run down).
    pub(super) fn speed_to(&mut self, to: f32, long: f32) {
        let (t0, v0) = (self.t, self.v);
        let to = to.abs() * if self.v < 0.0 { -1.0 } else { 1.0 };
        while self.t - t0 < long {
            self.v = v0 + (to - v0) * ((self.t - t0) / long).min(1.0);
            self.go(self.v * DT);
            self.step(0.0, 0.0);
        }
        self.v = to;
    }

    /// In the air, from `y0` up at `up` m/s, until he's come down to `y1`.
    fn fly(&mut self, up: f32, y0: f32, y1: f32) {
        let (t0, hang) = (self.t, arc(up, y0, y1));
        while self.t - t0 < hang {
            let a = self.t - t0;
            self.drag(false);
            self.go(self.v * DT);
            self.step(y0 + up * a - 0.5 * FALL * a * a, 0.0);
        }
    }

    /// Carved round on the flat by `angle` (more than nothing: his heading growing), `r` metres of radius, leaning into it; his
    /// speed going evenly to `to` while he does, less what rolling costs him on the way (`drag`). Ends on the heading to the
    /// millionth.
    pub(super) fn carve(&mut self, angle: f32, r: f32, to: f32) {
        let (h0, v0, side) = (self.h, self.v, angle.signum());
        let to = to.abs() * if self.v < 0.0 { -1.0 } else { 1.0 };
        let mut turned = 0.0f32;
        let mut lost = 0.0f32;
        while turned < angle.abs() {
            let u = turned / angle.abs();
            let plan = v0 + (to - v0) * u;
            self.v = plan - plan.signum() * lost;
            let was = self.v;
            self.drag(true);
            lost += (was - self.v).abs();
            let rate = self.v.abs() / r;
            turned = (turned + rate * DT).min(angle.abs());
            self.h = h0 + side * turned;
            // Leant toward the middle of the turn: his acceleration's across his heading, as far as gravity is under him.
            self.lean = (-self.v * side * rate / FALL).atan().clamp(-0.32, 0.32);
            self.go(self.v * DT);
            self.step(0.0, 0.0);
        }
        self.h = h0 + angle;
        self.v = if to.abs() - lost > DRAG_FLOOR { to - to.signum() * lost } else { to.signum() * DRAG_FLOOR.min(to.abs()) };
        self.lean = 0.0;
    }

    /// Up a wall that rises from here along the way he's going: a transition `r` round, `up` straight over it; his speed at its
    /// foot what it takes to leave its lip at `lip` m/s (pumped to on the flat before, `pump` seconds of it); straight up out of
    /// it and back in, and down it again, going the other way. His heading stays the wall's (up it, if he's going forward), so a
    /// turn in the air is his own (the keys'). Where its foot is, and which way it rises.
    pub(super) fn wall(&mut self, r: f32, up: f32, lip: f32, pump: f32) -> (Wall, [f32; 2], f32) {
        let mut w = Wall::default();
        let foot_speed = (lip * lip + 2.0 * FALL * (r + up)).sqrt();
        if pump > 0.0 {
            self.speed_to(foot_speed, pump);
        }
        let side = if self.v < 0.0 { -1.0 } else { 1.0 };
        let (foot, [dx, dz]) = ([self.x, self.z], dir(self.h));
        let mut u = self.v.abs();
        let mut a = 0.0f32;
        let place = |g: &mut Going, a: f32| {
            g.x = foot[0] + dx * side * r * a.sin();
            g.z = foot[1] + dz * side * r * a.sin();
        };
        w.up = self.t;
        while a < FRAC_PI_2 {
            u -= FALL * a.sin() * DT;
            if u <= 0.05 {
                break;
            }
            a = (a + u / r * DT).min(FRAC_PI_2);
            place(self, a);
            self.step_over(r * (1.0 - a.cos()), side * a, false);
        }
        // Straight up the rest of it, and out over the lip.
        let mut y = r * (1.0 - a.cos());
        while a >= FRAC_PI_2 && y < r + up && u > 0.0 {
            u -= FALL * DT;
            y = (y + u * DT).min(r + up);
            self.step_over(y, side * FRAC_PI_2, false);
        }
        w.lip = self.t;
        if a >= FRAC_PI_2 && u > 0.0 {
            let (t0, hang) = (self.t, 2.0 * u / FALL);
            // Every air out of a wall straight up, the vert's, a quarter pipe's or the mini's, however small: the camera rides it.
            self.airs.push((t0, t0 + hang));
            while self.t - t0 < hang {
                let s = self.t - t0;
                self.step_over(r + up + u * s - 0.5 * FALL * s * s, side * FRAC_PI_2, false);
            }
        }
        w.back_in = self.t;
        let mut y = r + up;
        while a >= FRAC_PI_2 && y > r {
            u += FALL * DT;
            y = (y - u * DT).max(r);
            self.step_over(y, side * FRAC_PI_2, false);
        }
        while a > 0.0 {
            u += FALL * a.sin() * DT;
            a = (a - u / r * DT).max(0.0);
            place(self, a);
            self.step_over(r * (1.0 - a.cos()), side * a, false);
        }
        self.x = foot[0];
        self.z = foot[1];
        self.v = -side * u;
        w.flat = self.t;
        (w, foot, if side > 0.0 { self.h } else { self.h + PI })
    }

    /// Round on two carves and a straight between to (`to`, heading `h1`), the shortest such way that keeps clear of what stands and
    /// of `pieces` (`clear_along`), its carves `r` round, or wider, or a little tighter, and straight on a few metres first if that
    /// helps; where none does, two such ways one after the other, by whichever point on the way makes the shortest that's clear;
    /// or the shortest at all if even that fails (the tests say so). Ridden at `v`. Ends there to the millimetre, on its heading
    /// as a whole number of turns.
    pub(super) fn route(&mut self, to: [f32; 2], h1: f32, r: f32, v: f32, pieces: &[Piece]) -> Routed {
        let (from, h0) = ([self.x, self.z], self.h);
        let first = self.at.len();
        let plan = match best_hop(from, h0, to, h1, r, pieces) {
            Some(hop) => vec![(to, h1, hop)],
            None => {
                // By a point on the way: round the middle between here and there, a few ways out, heading for there.
                let mid = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
                let mut best: Option<(f32, Plan)> = None;
                let crow = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]).hypot(b[1] - a[1]);
                // (Wider rings for a long way across the park, as home from the sidewalk's far end is, the bowl and the mini ramp
                // between.)
                for far in [4.0f32, 8.0, 13.0, 18.0, 24.0, 30.0] {
                    for k in 0..24 {
                        let a = k as f32 / 24.0 * TAU;
                        let w = [mid[0] + a.cos() * far, mid[1] + a.sin() * far];
                        // Not by a point that can't make a shorter way than the best yet, even as the crow flies.
                        if best.as_ref().is_some_and(|(b, _)| crow(from, w) + crow(w, to) >= *b) {
                            continue;
                        }
                        let toward = (-(to[1] - w[1])).atan2(to[0] - w[0]);
                        for hw in [toward, toward + 0.5, toward - 0.5] {
                            let Some(first) = best_hop(from, h0, w, hw, r, pieces) else { continue };
                            if best.as_ref().is_some_and(|(b, _)| first.0 + crow(w, to) >= *b) {
                                continue;
                            }
                            let Some(second) = best_hop(w, hw, to, h1, r, pieces) else { continue };
                            let long = first.0 + second.0;
                            if best.as_ref().is_none_or(|(b, _)| long < *b) {
                                best = Some((long, vec![(w, hw, first), (to, h1, second)]));
                            }
                        }
                    }
                    // The nearest ring round the middle that has a way is near enough: no further out.
                    if best.is_some() {
                        break;
                    }
                }
                best.map(|(_, plan)| plan).unwrap_or_else(|| {
                    self.stuck = true;
                    #[cfg(test)]
                    eprintln!("no clear way from {from:?} to {to:?}: the shortest, through what stands");
                    hops(from, h0, to, h1, r).first().map(|hop| vec![(to, h1, *hop)]).unwrap_or_default()
                })
            }
        };
        let mut out = Routed::default();
        let last = plan.len().saturating_sub(1);
        for (i, (end, h_end, (_, pre, rr, sides, how))) in plan.into_iter().enumerate() {
            if pre > 0.0 {
                let goal = self.s + pre;
                self.roll(0.0, |_, s| s >= goal);
            }
            if i == 0 {
                (out.turn1, out.sides[0]) = (self.t, sides[0]);
            }
            self.carve(how[0] * sides[0], rr, v);
            if i == 0 {
                out.straight = self.t;
            }
            let goal = self.s + how[1];
            self.cruise(goal, v);
            if i == last {
                (out.turn2, out.sides[1]) = (self.t, sides[2]);
            }
            self.carve(how[2] * sides[2], rr, v);
            // Whatever's left of the heading, to the millionth: the same way round as a whole number of turns of it; and of where.
            self.h = whole(self.h, h_end);
            (self.x, self.z) = (end[0], end[1]);
        }
        self.humanize(first);
        out.end = self.t;
        out
    }

    /// The way from sample `from` on as a person rides it with a thumbstick rather than as it was worked out: never quite on
    /// it. The stick drifts (`STICK`, its waves dealt from where the way begins and the take, `seed`); they steer back toward the
    /// line for how far off it they are and how far turned from it (`BACK_ON`); the board's bend follows the stick a moment
    /// late, as a skater's weight takes a moment to go over (`WEIGHT`). How far off that leaves him is put across his way, his
    /// heading turned with it and his lean with its bend; none of it at the way's ends (`OFF_EASE`), where he's lined up.
    fn humanize(&mut self, from: usize) {
        let n = self.at.len();
        if n < from + 24 {
            return;
        }
        let seed = self.seed * 7919 + (self.at[from][X] * 16.0) as i64 * 31 + (self.at[from][Z] * 16.0) as i64;
        let u = |k: i64| (super::super::hash(&[seed, k, 4242]) % 1000) as f32 / 1000.0;
        let waves: Vec<(f32, f32, f32)> = (0..3i64).map(|j| (STICK[j as usize].0 * (0.75 + 0.5 * u(3 * j)), STICK[j as usize].1 * (0.5 + u(3 * j + 1)), TAU * u(3 * j + 2))).collect();
        let dt = 1.0 / KEPT;
        let (mut e, mut psi, mut bend, mut gone) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let mut kept = vec![(0.0f32, 0.0f32, 0.0f32)];
        for k in from + 1..n {
            let ds = (self.at[k][S] - self.at[k - 1][S]).abs();
            gone += ds;
            let t = (k - from) as f32 * dt;
            let stick: f32 = waves.iter().map(|(f, a, p)| a * (TAU * f * t + p).sin()).sum();
            let want = -BACK_ON.0 * e - BACK_ON.1 * psi + stick;
            bend += (want - bend) * (dt / WEIGHT).min(1.0);
            psi += bend * ds;
            e += psi * ds;
            kept.push((gone, e, bend));
        }
        let ease = |x: f32| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let mut off: Vec<(f32, f32)> = kept.iter().map(|&(s, e, b)| {
            let w = ease(s / OFF_EASE.0) * ease((gone - s) / OFF_EASE.1);
            (e.clamp(-OFF_MOST, OFF_MOST) * w, b * w)
        }).collect();
        // While a foot's down pushing (`cruise`'s, on this way) the stick's held: how far off he is stays as it was, and no lean,
        // so that the foot stays where it was put down. Eased into and out of, a moment either side.
        let at = |i: usize| (from + i) as f32 * dt;
        for &(p0, p1) in self.made.iter().filter(|(_, p1)| *p1 >= at(0)) {
            let (a, b) = (p0 - 0.12, p1 + 0.12);
            let Some(start) = (0..off.len()).find(|i| at(*i) >= a) else { continue };
            let held = off[start].0;
            for (i, o) in off.iter_mut().enumerate() {
                let t = at(i);
                let h = ease((t - (a - 0.15)) / 0.15) * ease(((b + 0.15) - t) / 0.15);
                if h > 0.0 {
                    *o = (o.0 + (held - o.0) * h, o.1 * (1.0 - h));
                }
            }
        }
        for i in 1..off.len() - 1 {
            let k = from + i;
            let along = self.at[k + 1][S] - self.at[k - 1][S];
            if along.abs() < 1e-5 {
                continue;
            }
            let h = self.at[k][H];
            // Across his way (the left of it), and the heading that way of going takes: back toward the line as it eases off.
            let (e, b) = off[i];
            self.at[k][X] += h.sin() * e;
            self.at[k][Z] += h.cos() * e;
            self.at[k][H] = h - ((off[i + 1].0 - off[i - 1].0) / along).atan();
            let v = along.abs() / (2.0 * dt);
            self.at[k][LEAN] = (self.at[k][LEAN] + (v * v * b / FALL).atan()).clamp(-0.32, 0.32);
        }
    }

    /// Turned to go the way he's going, if he's going backward along his heading: the heading round half a turn, his own turn on
    /// the way back half a turn, so that nothing of him moves. Only on the flat.
    pub(super) fn facing(&mut self) {
        if self.v < 0.0 {
            self.h += PI;
            self.off -= PI;
            self.v = -self.v;
        }
    }

    /// Home: from where he is, round on two carves and a straight between (the shortest of the four ways), into the run along the
    /// camera's way to his spot from `side` (1: from the left, going right), with `manual` seconds of a manual on it; slid to a
    /// stop there. The way, done.
    pub(super) fn home(mut self, side: f32, manual: f32, slide: f32, mut pushes: Vec<(f32, f32)>, pieces: &[Piece]) -> (Way, Home) {
        self.facing();
        self.rolled = false;
        let mut m = Home::default();
        let v = SPEED;
        let lead = v * slide / 2.0 + v * (manual + 0.5) + 1.5;
        let (end, h1) = ([-side * lead, 0.0], if side > 0.0 { 0.0 } else { PI });
        let r = self.route(end, h1, HOME_TURN, v, pieces);
        (m.turn1, m.straight, m.turn2, m.sides) = (r.turn1, r.straight, r.turn2, r.sides);
        m.run_in = self.t;
        let run = self.s + lead - v * slide / 2.0;
        m.manual = self.t + 0.5;
        m.manual_end = m.manual + manual;
        self.roll(0.0, |_, s| s >= run);
        m.slide = self.t;
        m.stop = self.t + slide;
        let airs = std::mem::take(&mut self.airs);
        // The pushes on the way home's straight, with the rest.
        pushes.extend(self.made());
        pushes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (at, flat) = self.stopped(slide);
        (Way { at, flat, pushes, airs }, m)
    }

    /// Slid to a stop at his spot, from as far off as that takes: `slide` seconds of it. Where it leaves him, to the millimetre,
    /// is his spot (what's left over spread over the slide); and he's there a while after. His heading's a whole number of turns.
    fn stopped(mut self, slide: f32) -> (Vec<At>, Vec<bool>) {
        let (t0, v) = (self.t, self.v);
        let s0 = self.s;
        while self.t - t0 < slide {
            let s = self.t - t0;
            let d = v * s - 0.5 * (v / slide) * s * s;
            let gone = s0 + d - self.s;
            self.go(gone);
            self.step(0.0, 0.0);
        }
        let end = self.at.last().copied().unwrap_or([0.0; 8]);
        let last = ((slide * KEPT) as usize).max(1);
        let n = self.at.len();
        for (k, p) in self.at.iter_mut().rev().take(last).enumerate() {
            let u = (last - k) as f32 / last as f32;
            p[X] -= end[X] * u;
            p[Z] -= end[Z] * u;
        }
        let mut hold = self.at.last().copied().unwrap_or([0.0; 8]);
        hold[X] = 0.0;
        hold[Z] = 0.0;
        if n > 0 {
            self.at[n - 1] = hold;
        }
        for _ in 0..(1.2 * KEPT) as usize {
            self.at.push(hold);
            self.flat.push(true);
        }
        smooth_lean(&mut self.at);
        (self.at, self.flat)
    }

    /// How far round his own way he's turned (what `carry` adds to `ch::ROOT_YAW`), and whether he's going backward along his
    /// heading.
    pub(super) fn own_turn(&self) -> (f32, bool) {
        (self.off, self.v < 0.0)
    }

    /// How high he is now.
    fn y(&self) -> f32 {
        self.at.last().map_or(0.0, |a| a[Y])
    }

    /// Over ground whose height `ground` has at (x, z), straight on, until `done` says so (of where he is and how fast): the board across
    /// what's under its two trucks, so that it bridges a dip and tips over a crest; his speed what the climb leaves of it, or
    /// what coming down adds (no friction: rolling, as everywhere else).
    pub(super) fn over(&mut self, ground: &dyn Fn(f32, f32) -> f32, done: &dyn Fn(f32, f32, f32) -> bool) {
        let (sign, mut e) = (if self.v < 0.0 { -1.0 } else { 1.0 }, 0.5 * self.v * self.v + FALL * self.y());
        let truck = 0.32;
        while !done(self.x, self.z, self.v) {
            let [dx, dz] = dir(self.h);
            let (fx, fz) = (dx * sign * truck, dz * sign * truck);
            let (back, front, under) = (ground(self.x - fx, self.z - fz), ground(self.x + fx, self.z + fz), ground(self.x, self.z));
            let y = ((back + front) / 2.0).max(under);
            e -= self.drag_energy(self.v * DT);
            self.v = sign * (2.0 * (e - FALL * y)).max(1.0).sqrt();
            self.go(self.v * DT);
            self.step_over(y, sign * ((front - back) / (2.0 * truck)).atan(), y < 1e-3);
        }
    }

    /// Onto `edge` (a rail, a ledge, a handrail), coming straight at it along its heading over `ground`: popped up over it and
    /// down onto it `sink` under its top a little past its start, along it (faster down it, slower up, a little friction from
    /// the metal), off its end with `off_pop` m/s of pop besides what its slope gives him, and down on the ground past it, the
    /// board levelling out as he flies. The moments it begins each part.
    pub(super) fn grind(&mut self, edge: Edge, sink: f32, off_pop: f32, drag: f32, ground: &dyn Fn(f32, f32) -> f32) -> Grinded {
        let mut m = Grinded::default();
        let (len, slope, h) = (edge.flat_len(), edge.slope(), edge.heading());
        self.h = whole(self.h, h);
        let [dx, dz] = dir(h);
        // Down onto a rail that goes down from its top end right at that end: anywhere further along, the arc that ends there
        // would have passed under the end. Onto anything else, a little way along.
        let in_at = if slope < -0.05 { 0.05 } else { 0.45f32.min(len * 0.2) };
        let out_at = len - 0.3f32.min(len * 0.2);
        let on_y = edge.y_at(in_at) - sink;
        let land = [edge.a[0] + dx * in_at, edge.a[2] + dz * in_at];
        let pop_up = |from: f32| pop_for((on_y - from + 0.12).max(0.3));
        // Rolled up to where a pop lands him there, on level ground (not up a bank, which would take a pop no one has).
        let level = |x: f32, z: f32| (ground(x + dx * 0.5, z + dz * 0.5) - ground(x - dx * 0.5, z - dz * 0.5)).abs() < 1e-3;
        self.over(ground, &|x, z, v| {
            let from = ground(x, z);
            level(x, z) && (land[0] - x) * dx + (land[1] - z) * dz <= v.abs() * arc(pop_up(from), from, on_y)
        });
        m.pop = self.t;
        let (t0, y0, v) = (self.t, ground(self.x, self.z), self.v.abs());
        let (along0, gone) = ((self.x - edge.a[0]) * dx + (self.z - edge.a[2]) * dz, in_at - ((self.x - edge.a[0]) * dx + (self.z - edge.a[2]) * dz));
        let up = pop_up(y0);
        let hang = arc(up, y0, on_y);
        while self.t - t0 < hang {
            let a = self.t - t0;
            let u = (a / hang).min(1.0);
            self.x = edge.a[0] + dx * (along0 + gone * u);
            self.z = edge.a[2] + dz * (along0 + gone * u);
            self.s += v * DT;
            // The board tipped to the edge's slope as he comes down onto it.
            self.step_over(y0 + up * a - 0.5 * FALL * a * a, slope.atan() * (u * u), ground(self.x, self.z) < 1e-3);
        }
        m.on = self.t;
        // Along it: what the drop gives him, less the drag.
        let mut along = in_at;
        let mut v = v;
        while along < out_at {
            let was = edge.y_at(along);
            along = (along + v * DT).min(out_at);
            v = ((v * v - 2.0 * FALL * (edge.y_at(along) - was)).max(1.0)).sqrt() - drag * DT;
            self.x = edge.a[0] + dx * along;
            self.z = edge.a[2] + dz * along;
            self.s += v * DT;
            self.step_over(edge.y_at(along) - sink, slope.atan(), ground(self.x, self.z) < 1e-3);
        }
        m.off = self.t;
        // Off its end: on along the slope, a little pop up from it, levelling out; down on whatever's under him.
        let y0 = edge.y_at(out_at) - sink;
        let c = 1.0 / (1.0 + slope * slope).sqrt();
        let (fwd, up) = (v * c, v * slope * c + off_pop);
        let mut a = 0.0f32;
        loop {
            a += DT;
            let y = y0 + up * a - 0.5 * FALL * a * a;
            self.go(fwd * DT);
            let under = ground(self.x, self.z);
            if y <= under && a > 0.05 {
                break;
            }
            self.step_over(y, slope.atan() * (1.0 - (a / 0.35).min(1.0)), under < 1e-3);
        }
        self.v = fwd * if self.v < 0.0 { -1.0 } else { 1.0 };
        m.down = self.t;
        m
    }

    /// Pushes on the flat, straight on, until he's going `to`: each worth at most 0.8 m/s, his foot on the ground while three
    /// half a metre of it goes by (shorter, the faster he goes), and swung back up after, four tenths of a second to the
    /// next. Facing the way he goes first, if he isn't. When each push's foot is on the ground. (Any longer on it and his foot
    /// would have to go down further ahead of him than his leg reaches.)
    pub(super) fn push_to(&mut self, to: f32) -> Vec<(f32, f32)> {
        self.facing();
        self.push_on(to)
    }

    /// The same, the way he's going now, nose first or switch: his speed's size pushed up to `to`.
    pub(super) fn push_on(&mut self, to: f32) -> Vec<(f32, f32)> {
        let sign = if self.v < 0.0 { -1.0 } else { 1.0 };
        self.v = self.v.abs();
        let mut out = Vec::new();
        while self.v < to - 0.05 {
            // Each push worth what a foot can give at most, and the last past where he's going by what the roll after it costs.
            let after = 0.42 * 1.1 * (ROLL_DRAG + AIR_DRAG * to * to);
            // (Never more than half a metre of ground under the foot, as fast as he goes: at 11 m/s, a twentieth of a second.)
            let (want, long, (t0, va)) = (self.v + (to + after - self.v).min(0.8), (0.5 / (self.v + 0.4).max(1.0)).clamp(0.04, 0.3), (self.t, self.v));
            while self.t - t0 < long {
                self.v = va + (want - va) * ((self.t - t0) / long).min(1.0);
                self.go(sign * self.v * DT);
                self.step(0.0, 0.0);
            }
            self.v = sign * want;
            out.push((t0, self.t));
            self.roll_for(0.0, 0.42);
            self.v = self.v.abs();
        }
        self.v *= sign;
        out
    }

    /// Straight on for `far` metres on the flat.
    pub(super) fn ahead(&mut self, far: f32) {
        let goal = self.s + far * if self.v < 0.0 { -1.0 } else { 1.0 };
        if self.v < 0.0 {
            self.roll(0.0, |_, s| s <= goal);
        } else {
            self.roll(0.0, |_, s| s >= goal);
        }
    }

    /// Up a quarter pipe whose foot's at `foot`, straight on from here, rising along the way he's going, `r` round (nothing
    /// straight up), as fast as he comes at it: over its coping, back in, down it, going the other way.
    pub(super) fn quarter(&mut self, foot: [f32; 2], r: f32) -> Wall {
        let [dx, dz] = dir(self.h);
        let sign = if self.v < 0.0 { -1.0 } else { 1.0 };
        let left = (foot[0] - self.x) * dx * sign + (foot[1] - self.z) * dz * sign;
        if left > 0.0 {
            self.ahead(left);
        }
        (self.x, self.z) = (foot[0], foot[1]);
        self.wall(r, 0.0, 0.0, 0.0).0
    }

    /// Done where it is, kept as it ends for `hold` seconds: a crew's way, that the next takes up from.
    pub(super) fn done(mut self, hold: f32) -> Way {
        if let (Some(last), Some(flat)) = (self.at.last().copied(), self.flat.last().copied()) {
            for _ in 0..(hold * KEPT) as usize {
                self.at.push(last);
                self.flat.push(flat);
            }
        }
        smooth_lean(&mut self.at);
        Way { at: self.at, flat: self.flat, pushes: Vec::new(), airs: self.airs }
    }
}

/// Something to grind, along its top the way he goes along it: from where (x, y, z) to where.
#[derive(Clone, Copy, Debug)]
pub(super) struct Edge {
    pub a: V3,
    pub b: V3,
}

impl Edge {
    /// Along a piece put at `put`, `len` long, its top `high` up.
    pub(super) fn along(put: Put, len: f32, high: f32) -> Edge {
        let [dx, dz] = dir(put.h);
        Edge { a: [put.at[0], high, put.at[1]], b: [put.at[0] + dx * len, high, put.at[1] + dz * len] }
    }

    /// The same, the other way.
    pub(super) fn back(self) -> Edge {
        Edge { a: self.b, b: self.a }
    }

    fn flat_len(&self) -> f32 {
        (self.b[0] - self.a[0]).hypot(self.b[2] - self.a[2])
    }

    pub(super) fn heading(&self) -> f32 {
        (-(self.b[2] - self.a[2])).atan2(self.b[0] - self.a[0])
    }

    /// How much it rises for each metre along.
    pub(super) fn slope(&self) -> f32 {
        (self.b[1] - self.a[1]) / self.flat_len()
    }

    /// How high its top is `along` metres from its start.
    fn y_at(&self, along: f32) -> f32 {
        self.a[1] + self.slope() * along
    }

    /// Where a way comes at it straight from `lead` metres before its start.
    pub(super) fn lead(&self, lead: f32) -> [f32; 2] {
        let [dx, dz] = dir(self.heading());
        [self.a[0] - dx * lead, self.a[2] - dz * lead]
    }
}

/// When a grind's parts begin (`Going::grind`): the pop, on, off, down.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Grinded {
    pub pop: f32,
    pub on: f32,
    pub off: f32,
    pub down: f32,
}

/// A stair set with a plaza at its top and a bank up to the plaza at its back (`stairs`): where its top step's edge is (the
/// middle of it), which way the stairs go down, how high, how deep the plaza, how wide, how many steps, and how far its handrail
/// runs onto the plaza.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stairs {
    pub at: [f32; 2],
    pub h: f32,
    pub high: f32,
    pub deep: f32,
    pub wide: f32,
    pub steps: usize,
    pub over: f32,
}

impl Stairs {
    /// How far each step goes, and how long its bank is for each metre of its height.
    const RUN: f32 = 0.36;
    const BANK: f32 = 2.4;

    /// Its space: `stairs`'s (down toward its -z) turned and put where it is.
    fn xf(&self) -> Xf {
        Xf::at([self.at[0], 0.0, self.at[1]]).then(Xf::ry(self.h - FRAC_PI_2))
    }

    /// How high the ground of it is at (`x`, `z`): its plaza, its bank, a step; nothing off it.
    pub(super) fn ground(&self, x: f32, z: f32) -> f32 {
        let [dx, dz] = dir(self.h);
        let (px, pz) = (x - self.at[0], z - self.at[1]);
        let (up, across) = (-(px * dx + pz * dz), -px * dz + pz * dx);
        if across.abs() > self.wide / 2.0 {
            return 0.0;
        }
        let bank = self.high * Stairs::BANK;
        if up >= 0.0 {
            if up <= self.deep { self.high } else if up <= self.deep + bank { self.high * (1.0 - (up - self.deep) / bank) } else { 0.0 }
        } else {
            let i = (-up / Stairs::RUN) as usize;
            if i < self.steps { self.high * (self.steps - i) as f32 / self.steps as f32 } else { 0.0 }
        }
    }

    /// Its handrail's top, from its top end down to its foot.
    pub(super) fn rail(&self) -> Edge {
        let xf = self.xf();
        let top = xf.pt([0.0, self.high + 0.85 + 0.035, self.over]);
        let foot = xf.pt([0.0, self.high / self.steps as f32 + 0.85 + 0.035, -Stairs::RUN * self.steps as f32 + 0.1]);
        Edge { a: top, b: foot }
    }
}

/// The back lane (the module's notes): along z here, ridden toward -x, behind his spot and the camera.
pub(super) const LANE_Z: f32 = -11.0;
/// Its stair set, its handrail down the middle; the flat bar (where it starts, the way down the lane, and how long); the manual
/// pad (the same, its top `PAD` up); the quarter pipe at its far end (its foot, rising down the lane, and its radius).
pub(super) const BACK_STAIRS: Stairs = Stairs { at: [7.4, LANE_Z], h: PI, high: 1.5, deep: 6.0, wide: 5.0, steps: 7, over: 1.2 };
pub(super) const BACK_BAR: (Put, f32) = (Put { at: [-5.0, LANE_Z], h: PI }, 6.0);
pub(super) const BACK_PAD: (Put, f32) = (Put { at: [-23.5, LANE_Z], h: PI }, 5.0);
pub(super) const BACK_QP: (Put, f32) = (Put { at: [-57.0, LANE_Z], h: PI }, 2.4);

/// The back lane's stair set's steps, for a way that mustn't ride into them from below (lines.rs's roams, which come and go every
/// way round the park): from a little before its foot to its top step's edge, its whole width. (Its plaza and the bank up to it
/// are ground he rides, to the top of its handrail.)
pub(super) fn steps_piece() -> Piece {
    let s = BACK_STAIRS;
    let run = Stairs::RUN * s.steps as f32;
    let [dx, dz] = dir(s.h);
    let foot = [s.at[0] + dx * (run + 0.3), s.at[1] + dz * (run + 0.3)];
    Piece { put: Put { at: foot, h: s.h + PI }, from: 0.0, to: run + 0.1, half: s.wide / 2.0 }
}

/// The back lane's ground: its stair set's; the flat everywhere else.
pub(super) fn lane_ground(x: f32, z: f32) -> f32 {
    BACK_STAIRS.ground(x, z)
}

/// What to grind in the back lane, the way down it: the handrail, the flat bar, and the pad (to manual across).
pub(super) fn back_rail() -> Edge {
    BACK_STAIRS.rail()
}

pub(super) fn back_bar() -> Edge {
    Edge::along(BACK_BAR.0, BACK_BAR.1, RAIL)
}

pub(super) fn back_pad() -> Edge {
    Edge::along(BACK_PAD.0, BACK_PAD.1, PAD)
}

/// The ledges on the sidewalk out past the park, along it between its lamps (where each begins and which way, how long), and how
/// high: the city's own skate spots, a concrete planter's edge.
pub(super) const LEDGES: [(Put, f32); 2] = [(Put { at: [3.0, ROAD_NEAR - 2.8], h: 0.0 }, 10.0), (Put { at: [51.0, ROAD_NEAR - 2.8], h: 0.0 }, 10.0)];
pub(super) const LEDGE_HIGH: f32 = 0.42;

/// What to grind on the sidewalk: its two ledges, the way along it.
pub(super) fn ledges() -> [Edge; 2] {
    LEDGES.map(|(p, len)| Edge::along(p, len, LEDGE_HIGH))
}

/// The funbox: where it is, how far it's turned, how long its top is, how wide, how high.
const FUNBOX: (V3, f32, f32, f32, f32) = ([-7.0, 0.0, 17.0], 0.25, 3.6, 3.0, 0.62);
/// The park's ledges, each from (x, z) to (x, z) along x, its top `LEDGE_TOP` up and a painted edge along its first z, as much
/// again over that; and the one by his spot.
const PARK_LEDGES: [(f32, f32, f32, f32); 3] = [(9.0, 10.5, 13.5, 11.2), (-14.0, 8.0, -10.5, 8.6), (16.0, 38.0, 24.0, 38.7)];
const LEDGE_TOP: f32 = 0.45;
const SPOT_LEDGE: (f32, f32, f32, f32, f32) = (-4.6, 3.6, -1.9, 4.3, 0.38);
/// How high a ledge's painted edge goes over its top.
const PAINT: f32 = 0.03;

/// The edges of what stands in the park that a board grinds as a ledge's (its painted edge along the top), the way they go first
/// (`Edge::back` for the other): the funbox's, the park's three ledges', and the ledge's by his spot.
pub(super) fn street_edges() -> Vec<Edge> {
    let (at, turn, long, wide, high) = FUNBOX;
    let xf = Xf::at(at).then(Xf::ry(turn));
    let mut all = vec![Edge { a: xf.pt([-long / 2.0, high + PAINT, -wide / 2.0]), b: xf.pt([long / 2.0, high + PAINT, -wide / 2.0]) }];
    for (x0, z0, x1, _) in PARK_LEDGES {
        all.push(Edge { a: [x0, LEDGE_TOP + PAINT, z0], b: [x1, LEDGE_TOP + PAINT, z0] });
    }
    let (x0, z0, x1, _, top) = SPOT_LEDGE;
    all.push(Edge { a: [x1, top + 0.04, z0], b: [x0, top + 0.04, z0] });
    all
}

/// The first line's rail and the other line's pad, along where those lines ride them; and the two lines' quarter pipes' feet,
/// rising the way their lines go up them.
pub(super) fn line_spots() -> ([Edge; 2], [Put; 2]) {
    let (one_, two) = (&*LINE, &*LINE2);
    let pad = Put { h: two.pad.0.h + PI, ..two.pad.0 };
    ([Edge::along(one_.rail.0, one_.rail.1, RAIL), Edge::along(pad, two.pad.1, PAD).back()], [one_.ramp, two.ramp])
}

/// How round the first two lines' quarter pipes are.
pub(super) const LINE_QP: f32 = RADIUS;

/// A way `route` took: when its first carve, its straight and its second carve began, and which way round each carve went.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Routed {
    pub turn1: f32,
    pub straight: f32,
    pub turn2: f32,
    pub end: f32,
    pub sides: [f32; 2],
}

/// What a line puts where its way has it (a rail, a kicker, a pad, a quarter pipe), as the ground it stands on: where it starts
/// and which way it goes, from how far along that to how far, and how far either side.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Piece {
    pub put: Put,
    pub from: f32,
    pub to: f32,
    pub half: f32,
}

impl Piece {
    /// Whether (`x`, `z`) is on it, or within `margin` of it.
    pub(super) fn holds(&self, x: f32, z: f32, margin: f32) -> bool {
        let [dx, dz] = dir(self.put.h);
        let (rx, rz) = (x - self.put.at[0], z - self.put.at[1]);
        let (along, across) = (rx * dx + rz * dz, rz * dx - rx * dz);
        along > self.from - margin && along < self.to + margin && across.abs() < self.half + margin
    }
}

/// A way of two carves and a straight between, as `route` rides it: how long it is, how far straight on it goes first, its carves'
/// radius, and which way round each carve goes and how far (as `dubins_all` has them).
type Hop = (f32, f32, f32, [f32; 3], [f32; 3]);

/// Every such way from (`from`, `h0`) to (`to`, `h1`), shortest first: its carves `r` round, or wider, or a little tighter, and
/// straight on a few metres first, or not.
fn hops(from: [f32; 2], h0: f32, to: [f32; 2], h1: f32, r: f32) -> Vec<Hop> {
    let [dx, dz] = dir(h0);
    let mut all = Vec::new();
    for pre in [0.0f32, 2.0, 4.0, 7.0, 10.0] {
        let p = [from[0] + dx * pre, from[1] + dz * pre];
        for rr in [r, r * 1.35, r * 0.8, r * 1.8] {
            all.extend(dubins_all(p, h0, to, h1, rr).into_iter().map(|(sides, how, len)| (len + pre, pre, rr, sides, how)));
        }
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all
}

/// The shortest of them that keeps clear (`clear_along`), if one does.
fn best_hop(from: [f32; 2], h0: f32, to: [f32; 2], h1: f32, r: f32, pieces: &[Piece]) -> Option<Hop> {
    let [dx, dz] = dir(h0);
    hops(from, h0, to, h1, r).into_iter().find(|(_, pre, rr, sides, how)| {
        let mut pts: Vec<[f32; 2]> = (1..=(pre / 0.25) as usize).map(|k| [from[0] + dx * k as f32 * 0.25, from[1] + dz * k as f32 * 0.25]).collect();
        pts.extend(traced([from[0] + dx * pre, from[1] + dz * pre], h0, *sides, *how, *rr));
        clear_along(&pts, pieces)
    })
}

/// How far a way keeps from what stands: his body's half, and a little.
const ROOM: f32 = 0.5;

/// Where a way may go at all: the park and the sidewalk along the road, from the back lane's quarter pipe to past the mini ramp;
/// never the road, nor out onto the Moon past it all.
const BOUNDS: [f32; 4] = [-64.0, 74.0, -20.0, ROAD_NEAR - 0.4];

/// Whether a straight run from `a` to `b` on the flat keeps `ROOM` from what stands and from the lines' pieces, and stays where a
/// way may go: for a roam (lines.rs), whether a spot can be come at and left.
pub(super) fn clear_run(a: [f32; 2], b: [f32; 2]) -> bool {
    let mut pieces = line_pieces();
    pieces.extend([super::street::band_piece(), steps_piece()]);
    let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / 0.25).ceil().max(1.0) as usize;
    let free = |x: f32, z: f32| inside(x, z) && !standing(x, z) && !pieces.iter().any(|q| q.holds(x, z, 0.0));
    (0..=n).all(|k| {
        let u = k as f32 / n as f32;
        let (x, z) = (a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u);
        free(x, z) && free(x + ROOM, z) && free(x - ROOM, z) && free(x, z + ROOM) && free(x, z - ROOM)
    })
}

/// Whether the straight run from `at` the way `h` for `long` m keeps `ROOM` from what stands (`standing`) and from `pieces`, but
/// its first metre (what he's just come off is behind him): for a push or a roll straight on, which go where he's headed.
pub(super) fn clear_ahead(at: [f32; 2], h: f32, long: f32, pieces: &[Piece]) -> bool {
    let [dx, dz] = dir(h);
    let free = |x: f32, z: f32| inside(x, z) && !standing(x, z) && !pieces.iter().any(|q| q.holds(x, z, 0.0));
    let n = (long / 0.25).ceil() as usize;
    (4..=n.max(4)).all(|k| {
        let d = k as f32 * 0.25;
        let (x, z) = (at[0] + dx * d, at[1] + dz * d);
        free(x, z) && free(x + ROOM, z) && free(x - ROOM, z) && free(x, z + ROOM) && free(x, z - ROOM)
    })
}

/// Whether (`x`, `z`) is where a way may go (`BOUNDS`).
pub(super) fn inside(x: f32, z: f32) -> bool {
    (BOUNDS[0]..BOUNDS[1]).contains(&x) && (BOUNDS[2]..BOUNDS[3]).contains(&z)
}

/// Whether a way along `pts` keeps `ROOM` from what stands (`standing`) and from `pieces`: but its first metre and a half, where
/// it leaves what it's just ridden.
fn clear_along(pts: &[[f32; 2]], pieces: &[Piece]) -> bool {
    let free = |x: f32, z: f32| inside(x, z) && !standing(x, z) && !pieces.iter().any(|q| q.holds(x, z, 0.0));
    pts.iter().skip(6).all(|p| free(p[0], p[1]) && free(p[0] + ROOM, p[1]) && free(p[0] - ROOM, p[1]) && free(p[0], p[1] + ROOM) && free(p[0], p[1] - ROOM))
}

/// A way home worked out in hops: where each ends, its heading there, and how it goes.
type Plan = Vec<([f32; 2], f32, Hop)>;

/// The points along a way of two carves `r` round and a straight between (as `dubins_all` has it) from (`p0`, `h0`), every quarter
/// of a metre.
fn traced(p0: [f32; 2], h0: f32, sides: [f32; 3], how: [f32; 3], r: f32) -> Vec<[f32; 2]> {
    let (mut p, mut h, mut out) = (p0, h0, Vec::new());
    for k in 0..3 {
        let long = if k == 1 { how[1] } else { how[k] * r };
        let n = (long / 0.25).ceil().max(1.0) as usize;
        let d = long / n as f32;
        for _ in 0..n {
            if k != 1 {
                h += sides[k] * d / r;
            }
            let [dx, dz] = dir(h);
            p = [p[0] + dx * d, p[1] + dz * d];
            out.push(p);
        }
    }
    out
}

/// A carve's lean, eased in and out over a fifth of a second, so that he leans into a turn and comes up out of it.
fn smooth_lean(at: &mut [At]) {
    let n = (0.2 * KEPT) as usize;
    // About his heading, which turns half round where he's turned to go the way he's going: so evened out as a lean about the
    // ground's own directions, and given back about his heading.
    let raw: Vec<[f32; 2]> = at.iter().map(|a| dir(a[H]).map(|d| d * a[LEAN])).collect();
    for (i, a) in at.iter_mut().enumerate() {
        let (from, to) = (i.saturating_sub(n / 2), (i + n / 2).min(raw.len() - 1));
        let k = (to - from + 1) as f32;
        let sum = raw[from..=to].iter().fold([0.0, 0.0], |s, l| [s[0] + l[0], s[1] + l[1]]);
        let [dx, dz] = dir(a[H]);
        a[LEAN] = (sum[0] * dx + sum[1] * dz) / k;
    }
}

/// The shortest way from (`p0`, heading `h0`) to (`p1`, heading `h1`) of two carves `r` round and a straight between, as a car's
/// would be: which way round each carve goes (1, its heading growing; the straight's 0), and how far: the carves in radians, the
/// straight in metres. (The router takes every one, `dubins_all`; the tests the shortest.)
#[cfg(test)]
fn dubins(p0: [f32; 2], h0: f32, p1: [f32; 2], h1: f32, r: f32) -> ([f32; 3], [f32; 3]) {
    dubins_all(p0, h0, p1, h1, r).into_iter().min_by(|a, b| a.2.total_cmp(&b.2)).map_or(([1.0, 0.0, 1.0], [0.0, f32::MAX, 0.0]), |(s, h, _)| (s, h))
}

/// Every such way there is (up to four: each carve either way round), and how long each is.
fn dubins_all(p0: [f32; 2], h0: f32, p1: [f32; 2], h1: f32, r: f32) -> Vec<([f32; 3], [f32; 3], f32)> {
    let centre = |p: [f32; 2], h: f32, side: f32| {
        let [dx, dz] = dir(h + side * FRAC_PI_2);
        [p[0] + r * dx, p[1] + r * dz]
    };
    let heading = |d: [f32; 2]| (-d[1]).atan2(d[0]);
    let mut all = Vec::new();
    for a in [1.0f32, -1.0] {
        for b in [1.0f32, -1.0] {
            let (c0, c1) = (centre(p0, h0, a), centre(p1, h1, b));
            let d = [c1[0] - c0[0], c1[1] - c0[1]];
            let far = d[0].hypot(d[1]);
            let phi = heading(d);
            let (hs, straight) = if a == b {
                (phi, far)
            } else {
                if far < 2.0 * r {
                    continue;
                }
                let k = (2.0 * r / far).asin();
                (if a > 0.0 { phi + k } else { phi - k }, (far * far - 4.0 * r * r).sqrt())
            };
            let first = (a * (hs - h0)).rem_euclid(TAU);
            let second = (b * (h1 - hs)).rem_euclid(TAU);
            all.push(([a, 0.0, b], [first, straight, second], r * (first + second) + straight));
        }
    }
    all
}

/// `to`, as many whole turns round as `h` is: a heading made exact without turning him round.
fn whole(h: f32, to: f32) -> f32 {
    to + ((h - to) / TAU).round() * TAU
}

/// How long an arc is, from a pop at `up` m/s at `y0` until it's come down to `y1`.
fn arc(up: f32, y0: f32, y1: f32) -> f32 {
    (up + (up * up - 2.0 * FALL * (y1 - y0)).max(0.0).sqrt()) / FALL
}

/// How fast up, to rise `high`.
fn pop_for(high: f32) -> f32 {
    (2.0 * FALL * high).sqrt()
}

/// Where something is put along a way: where, and which way along it.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Put {
    pub at: [f32; 2],
    pub h: f32,
}

impl Put {
    fn here(g: &Going) -> Put {
        Put { at: [g.x, g.z], h: g.h }
    }

    /// Its space in the world, `along` further on its heading.
    fn xf(&self, along: f32) -> Xf {
        let [dx, dz] = dir(self.h);
        Xf::at([self.at[0] + dx * along, 0.0, self.at[1] + dz * along]).then(Xf::ry(self.h))
    }
}

/// The line, and what's along it: when each part begins; the rail (where it begins, and how long); and where the quarter pipe's
/// foot is, facing the way it rises.
pub(super) struct First {
    pub way: Way,
    pub marks: Marks,
    pub rail: (Put, f32),
    pub ramp: Put,
}

/// The other line, and what's along it: where the kicker's foot is, the pad (its near end, as the way first meets it, and how
/// long), and the quarter pipe's foot.
pub(super) struct Second {
    pub way: Way,
    pub marks: Marks2,
    pub kick: Put,
    pub pad: (Put, f32),
    pub ramp: Put,
}

/// The vert line.
pub(super) struct Third {
    pub way: Way,
    pub marks: Marks3,
}

/// The line, worked out: off to the right, carved round to go away from the camera, onto the rail, up the quarter pipe and a
/// grab over its lip, back in backward, the revert, the rail again on the deck from its far end, and home round the flag's side
/// with a manual most of the run in.
pub(super) static LINE: LazyLock<First> = LazyLock::new(|| {
    let mut g = Going { seed: 6, rolled: true, ..Going::default() };
    let mut m = Marks::default();
    let mut pushes = g.pushed(1.0, 2.05);
    m.carve = g.t;
    g.carve(-0.8, 5.5, SPEED);
    m.carved = g.t;
    g.roll_for(0.0, 0.35);
    // Onto the rail: up over it, and down onto it a little past its end.
    m.pop = g.t;
    g.fly(pop_for(0.56), 0.0, RAIL - ON_TRUCKS);
    m.on_rail = g.t;
    let (rail_from, s_from) = (g.s - 0.6, Put::here(&g));
    g.roll_for(RAIL - ON_TRUCKS, 0.9);
    m.off_rail = g.t;
    let rail_to = g.s + 0.35;
    g.fly(1.0, RAIL - ON_TRUCKS, 0.0);
    m.down = g.t;
    g.roll_for(0.0, 0.62);
    // A push or two for the quarter pipe: what the rail and the rolling cost him back, and more, for a bigger air.
    pushes.extend(g.push_on(SPEED + 0.9));
    g.roll_for(0.0, 0.1);
    // Up the quarter pipe: slower as he climbs; over its lip; back down it, backward.
    m.ramp = g.t;
    let ramp = Put::here(&g);
    let (w, ..) = g.wall(RADIUS, 0.0, 0.0, 0.0);
    (m.lip, m.back_in, m.flat) = (w.lip, w.back_in, w.flat);
    // Round on the flat (the revert), and at the rail again from its far end: on, along it on the deck, off.
    let up = pop_for(0.52);
    let from = rail_to - 0.5 + g.v.abs() * arc(up, 0.0, RAIL - ON_DECK);
    g.roll(0.0, |_, s| s <= from);
    m.pop2 = g.t;
    g.fly(up, 0.0, RAIL - ON_DECK);
    m.on_rail2 = g.t;
    g.roll(RAIL - ON_DECK, |_, s| s <= rail_from + 0.5);
    m.off_rail2 = g.t;
    g.fly(0.9, RAIL - ON_DECK, 0.0);
    m.down2 = g.t;
    g.roll_for(0.0, 0.3);
    let back = s_from.at;
    let rail = Put { at: [back[0] - dir(s_from.h)[0] * 0.6, back[1] - dir(s_from.h)[1] * 0.6], h: s_from.h };
    let (way, home) = g.home(-1.0, 1.3, 0.6, pushes, &[rail_piece(rail, rail_to - rail_from), quarter_piece(ramp)]);
    m.home = home;
    First { way, marks: m, rail: (rail, rail_to - rail_from), ramp }
});

/// The other line, worked out: to the left, switch (his tail first), spun off the kicker, carved round to go away, a manual
/// across the pad, up the quarter pipe and a heelflip over its lip, back across the pad on its nose, and home from the left.
pub(super) static LINE2: LazyLock<Second> = LazyLock::new(|| {
    let mut g = Going { seed: 7, rolled: true, ..Going::default() };
    let mut m = Marks2::default();
    // Pushed out far enough that the kicker's past where a carve home onto the run in to his spot goes (`home`, from the left).
    let mut pushes = g.pushed(-1.0, 2.6);
    // Up the kicker's curve, slower as he climbs, and off its end.
    m.kick = g.t;
    let kick = Put { at: [g.x, g.z], h: g.h + PI };
    let (mut a, mut v) = (0.0f32, g.v.abs());
    let s0 = g.s;
    while a < KICKED {
        v -= FALL * a.sin() * DT;
        a = (a + v / KICKER * DT).min(KICKED);
        let d = s0 - KICKER * a.sin() - g.s;
        g.go(d);
        g.step(KICKER * (1.0 - a.cos()), -a);
    }
    m.off = g.t;
    let (t0, y0) = (g.t, KICKER * (1.0 - KICKED.cos()));
    let (along, up) = (-v * KICKED.cos(), v * KICKED.sin());
    let hang = arc(up, y0, 0.0);
    while g.t - t0 < hang {
        let s = g.t - t0;
        g.go(along * DT);
        // Levelling out as he goes: the Moon's flat is under him from the kicker's end on.
        let u = (s / hang * 1.4).min(1.0);
        g.step_over(y0 + up * s - 0.5 * FALL * s * s, -KICKED * (1.0 - u * u * (3.0 - 2.0 * u)), true);
    }
    m.down = g.t;
    g.v = along;
    // Back up to speed: a push (still switch), not a pump on the flat, which no one can do.
    g.roll_for(0.0, 0.35);
    pushes.extend(g.push_on(SPEED));
    // Carved round to go away from the camera, still switch.
    m.carve = g.t;
    g.carve(0.85, 5.0, SPEED);
    m.carved = g.t;
    g.roll_for(0.0, 0.3);
    // Up onto the pad, along it, and off its far end.
    m.pop = g.t;
    g.fly(pop_for(0.5), 0.0, PAD);
    m.on_pad = g.t;
    let (pad_from, pad_put) = (g.s + 0.6, Put::here(&g));
    g.roll_for(PAD, 0.9);
    m.off_pad = g.t;
    let pad_to = g.s - 0.4;
    g.fly(1.4, PAD, 0.0);
    m.down2 = g.t;
    g.roll_for(0.0, 0.55);
    pushes.extend(g.push_on(SPEED + 1.6));
    g.roll_for(0.0, 0.2);
    // Up the quarter pipe, tail first; over its lip; and back down it the right way round.
    m.ramp = g.t;
    let (w, foot, rises) = g.wall(RADIUS, 0.0, 0.0, 0.0);
    (m.lip, m.back_in, m.flat) = (w.lip, w.back_in, w.flat);
    let ramp = Put { at: foot, h: rises };
    // The pad again, from its far end.
    let up = pop_for(0.5);
    let from = pad_to + 0.5 - g.v.abs() * arc(up, 0.0, PAD);
    g.roll(0.0, |_, s| s >= from);
    m.pop2 = g.t;
    g.fly(up, 0.0, PAD);
    m.on_pad2 = g.t;
    g.roll(PAD, |_, s| s >= pad_from - 0.5);
    m.off_pad2 = g.t;
    g.fly(1.0, PAD, 0.0);
    m.down3 = g.t;
    g.roll_for(0.0, 0.3);
    let [dx, dz] = dir(pad_put.h);
    let near = Put { at: [pad_put.at[0] + dx * 0.6, pad_put.at[1] + dz * 0.6], h: pad_put.h };
    let mut pieces = first_pieces();
    pieces.extend([kicker_piece(kick), pad_piece(near, pad_from - pad_to), quarter_piece(ramp)]);
    let (way, home) = g.home(1.0, 0.0, 0.6, pushes, &pieces);
    m.home = home;
    Second { way, marks: m, kick, pad: (near, pad_from - pad_to), ramp }
});

/// The vert line, worked out: pushed off to the right, round and out to the vert's open end, in along its flat and carved onto
/// it, pumped; five walls, right, left, right, left, right, each air higher than the last as he pumps (just over the coping,
/// turned half round; an indy; a melon; a 540; a method), carved out of its open end, and home from the left.
pub(super) static LINE3: LazyLock<Third> = LazyLock::new(|| {
    let mut g = Going { seed: 8, rolled: true, ..Going::default() };
    let mut m = Marks3::default();
    let pushes = g.pushed(1.0, 2.05);
    // Round and out to its open end, coming at it straight along its middle: in, and on into it.
    m.way_in = g.t;
    let near = VERT_AT[2] - VERT.wide / 2.0;
    let gate = [VERT_AT[0], near - 6.0];
    let pieces = line_pieces();
    g.route(gate, -FRAC_PI_2, 5.0, SPEED, &pieces);
    let goal = g.s + 6.0 + 1.2;
    g.roll(0.0, |_, s| s >= goal);
    m.in_pipe = g.t;
    // Onto the flat, carved round to its right wall, pumping to what its first air takes.
    let r = VERT.r;
    let foot_speed = |lip: f32| (lip * lip + 2.0 * FALL * VERT.high()).sqrt();
    // Each air bigger than the last, as he pumps for more speed across the flat to each wall: from just over the coping to
    // the biggest of the park's, for the 540 and the last grab.
    let lips = [2.7f32, 3.9, 4.9, 5.9, 6.4];
    m.carve = g.t;
    g.carve(FRAC_PI_2, VERT.flat / 2.0, foot_speed(lips[0]));
    // Pumped through that carve (down its curve onto the flat, as a rider does): up to what the first wall's air takes, which
    // rolling round it cost him some of.
    g.v = g.v.signum() * foot_speed(lips[0]);
    g.h = whole(g.h, 0.0);
    // The walls: pumped across the flat to each, its foot where the pipe has it.
    for (i, lip) in lips.into_iter().enumerate() {
        if i > 0 {
            let to = foot_speed(lip);
            g.speed_to(to, 2.0 * VERT.flat / (g.v.abs() + to));
        }
        g.x = VERT_AT[0] + VERT.flat / 2.0 * if g.v > 0.0 { 1.0 } else { -1.0 };
        let (w, ..) = g.wall(r, VERT.up, lip, 0.0);
        m.walls[i] = w;
    }
    // Out of its open end: carved round toward the camera, let run down to his speed.
    m.out = g.t;
    g.carve(-FRAC_PI_2, VERT.flat / 2.0, SPEED);
    m.outside = g.t;
    g.roll_for(0.0, 0.8);
    let (way, home) = g.home(1.0, 0.0, 0.6, pushes, &pieces);
    m.home = home;
    Third { way, marks: m }
});

/// The pieces the first line puts where its way has them: its rail and its quarter pipe.
fn first_pieces() -> Vec<Piece> {
    let one = &*LINE;
    vec![rail_piece(one.rail.0, one.rail.1), quarter_piece(one.ramp)]
}

/// What the first two lines put where their ways have them, as ground: for any way that has to go round them.
pub(super) fn line_pieces() -> Vec<Piece> {
    let two = &*LINE2;
    let mut all = first_pieces();
    all.extend([kicker_piece(two.kick), pad_piece(two.pad.0, two.pad.1), quarter_piece(two.ramp)]);
    all
}

/// A rail `len` long from `put`, a quarter pipe at its foot (`qp` below), the other line's kicker, a pad, as ground.
fn rail_piece(put: Put, len: f32) -> Piece {
    Piece { put, from: 0.0, to: len, half: 0.12 }
}

fn quarter_piece(put: Put) -> Piece {
    Piece { put, from: 0.0, to: RADIUS + 1.1, half: 1.6 }
}

fn kicker_piece(put: Put) -> Piece {
    Piece { put, from: 0.0, to: KICKER * KICKED.sin(), half: 1.3 }
}

fn pad_piece(near: Put, len: f32) -> Piece {
    Piece { put: Put { h: near.h + PI, ..near }, from: 0.0, to: len, half: 0.92 }
}

// --- The crew's ways on a half pipe ------------------------------------------------------------------------------------------------
//
// Each in the pipe's own space (its flat's middle at the origin, its walls along x), on the line along x through it: each ends as
// the next begins, half a turn round it (crew.rs puts each in its own turn of the pipe), so that a run strings them together.

/// How fast he's going at a wall's foot to leave its lip at `lip` m/s.
pub(super) fn foot_speed(p: &Pipe, lip: f32) -> f32 {
    (lip * lip + 2.0 * FALL * p.high()).sqrt()
}

/// Where a crew member stands on a deck, from the pipe's middle.
pub(super) fn deck_spot(p: &Pipe) -> f32 {
    p.flat / 2.0 + p.r + p.deck * 0.5
}

/// When a drop in's parts begin: rolled to the coping, tipped over it, down the wall, on the flat.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Drop {
    pub tip: f32,
    pub down: f32,
    pub flat: f32,
}

/// In from the deck on the right, facing the pipe: rolled to the coping, tipped over it nose first, down the wall to its foot.
pub(super) fn drop_in(p: &Pipe) -> (Way, Drop, f32) {
    let (f, top) = (p.flat / 2.0, p.high());
    let mut g = Going::from(deck_spot(p), 0.0, PI, 0.0);
    let mut m = Drop::default();
    // Rolled up to the coping, slowly.
    let far = deck_spot(p) - (f + p.r) - 0.15;
    let roll = 1.1;
    while g.t < roll {
        let u = g.t / roll;
        g.x = deck_spot(p) - far * u * u * (3.0 - 2.0 * u);
        g.step_over(top, 0.0, false);
    }
    // Over it: nose down onto the wall, a quarter turn of the board in a quarter of a second.
    m.tip = g.t;
    let x0 = g.x;
    while g.t - m.tip < 0.26 {
        let u = ((g.t - m.tip) / 0.26).min(1.0);
        let e = u * u * (3.0 - 2.0 * u);
        g.x = x0 + (f + p.r - x0) * e;
        g.step_over(top - 0.22 * e * e, -FRAC_PI_2 * e, false);
    }
    // Down the straight, and the transition.
    m.down = g.t;
    let (mut y, mut u, r) = (top - 0.22, 1.6f32, p.r);
    while y > r {
        u += FALL * DT;
        y = (y - u * DT).max(r);
        g.step_over(y, -FRAC_PI_2, false);
    }
    let mut a = FRAC_PI_2;
    while a > 0.0 {
        u += FALL * a.sin() * DT;
        a = (a - u / r * DT).max(0.0);
        g.x = f + r * a.sin();
        g.step_over(r * (1.0 - a.cos()), -a, false);
    }
    g.x = f;
    m.flat = g.t;
    (g.done(0.0), m, u)
}

/// A wall: from the right wall's foot going left at `u0`, pumped across the flat to the left wall, up it and out over its coping
/// at `lip` m/s, and back in and down to its foot.
pub(super) fn hit(p: &Pipe, u0: f32, lip: f32) -> (Way, Wall) {
    let f = p.flat / 2.0;
    let mut g = Going::from(f, 0.0, PI, u0);
    let to = foot_speed(p, lip);
    g.speed_to(to, 2.0 * p.flat / (u0 + to));
    g.x = -f;
    let (w, ..) = g.wall(p.r, p.up, lip, 0.0);
    (g.done(0.0), w)
}

/// When an air to the deck's parts begin: up the wall, out over the coping, down on the deck, stopped, the kick turn, and done.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Out {
    pub up: f32,
    pub lip: f32,
    pub deck: f32,
    pub stop: f32,
    pub turned: f32,
}

/// Out to the deck: from the right wall's foot going left at `u0`, across and up the left wall, out over its coping at `lip`,
/// over the deck, down on it, stopped where he stands there; and turned round on his back wheels to face the pipe.
pub(super) fn air_out(p: &Pipe, u0: f32, lip: f32) -> (Way, Out) {
    let (f, r, top) = (p.flat / 2.0, p.r, p.high());
    let mut g = Going::from(f, 0.0, PI, u0);
    let mut m = Out::default();
    let to = foot_speed(p, lip);
    g.speed_to(to, 2.0 * p.flat / (u0 + to));
    g.x = -f;
    m.up = g.t;
    let (mut a, mut u) = (0.0f32, to);
    while a < FRAC_PI_2 {
        u -= FALL * a.sin() * DT;
        a = (a + u / r * DT).min(FRAC_PI_2);
        g.x = -f - r * a.sin();
        g.step_over(r * (1.0 - a.cos()), a, false);
    }
    let mut y = r;
    while y < top {
        u -= FALL * DT;
        y = (y + u * DT).min(top);
        g.step_over(y, FRAC_PI_2, false);
    }
    // Out over the coping and over onto the deck, stood up as he goes.
    m.lip = g.t;
    let (hang, x0, over) = (2.0 * u / FALL, -f - r, 0.6);
    let t0 = g.t;
    while g.t - t0 < hang {
        let s = g.t - t0;
        let k = (s / hang).min(1.0);
        let e = k * k * (3.0 - 2.0 * k);
        g.x = x0 - over * e;
        g.step_over(top + u * s - 0.5 * FALL * s * s, FRAC_PI_2 * (1.0 - e), false);
    }
    // On the deck, rolling out, and slid to a stop where he stands.
    m.deck = g.t;
    let (x1, left) = (g.x, deck_spot(p) - (f + r + over));
    let (v, t1) = (1.4f32, g.t);
    let stop = 2.0 * left / v;
    while g.t - t1 < stop {
        let s = g.t - t1;
        g.x = x1 - (v * s - v * s * s / (2.0 * stop));
        g.step_over(top, 0.0, false);
    }
    g.x = -deck_spot(p);
    m.stop = g.t;
    for _ in 0..(0.9 * KEPT) as usize * 2 {
        g.step_over(top, 0.0, false);
    }
    m.turned = g.t;
    (g.done(0.1), m)
}

// --- What it's made of ----------------------------------------------------------------------------------------------------------

/// A face with these corners, of one color, facing `n`.
pub(super) fn quad(pts: [V3; 4], n: V3, c: Rgb) -> Face {
    Face { pts, n: norm(n), mat: color(c), obj: pts, id: 0 }
}

/// A face of these corners, made of `m`, facing `n`.
pub(super) fn face(pts: [V3; 4], n: V3, m: super::super::solid::Mat) -> Face {
    Face { pts, n: norm(n), mat: m, obj: pts, id: 0 }
}

/// A flat polygon (corners in order round it, its own outline convex), facing `n`, as quads fanned from its first corner.
pub(super) fn polygon(pts: &[V3], n: V3, c: Rgb, unlit: bool, out: &mut Mesh) {
    let m = if unlit { color(c).unlit() } else { color(c) };
    let mut i = 1;
    while i + 1 < pts.len() {
        let last = if i + 2 < pts.len() { pts[i + 2] } else { pts[i + 1] };
        out.push(face([pts[0], pts[i], pts[i + 1], last], n, m));
        i += 2;
    }
}

/// A shadow on the Moon's flat (or a pipe's, `y` up), round (`rx` across and `rz` along), at (`x`, `z`): for him and the crew.
pub(super) fn shadow(x: f32, z: f32, rx: f32, rz: f32, y: f32, out: &mut Mesh) {
    let pts: Vec<V3> = (0..12).map(|i| {
        let a = i as f32 / 12.0 * TAU;
        [x + rx * a.cos(), y, z + rz * a.sin()]
    }).collect();
    polygon(&pts, [0.0, 1.0, 0.0], SHADOW, true, out);
}

/// A glow on the ground, as a shadow is, in `c`: under a hover car.
pub(super) fn glow(x: f32, z: f32, rx: f32, rz: f32, c: Rgb, out: &mut Mesh) {
    let pts: Vec<V3> = (0..10).map(|i| {
        let a = i as f32 / 10.0 * TAU;
        [x + rx * a.cos(), 0.006, z + rz * a.sin()]
    }).collect();
    polygon(&pts, [0.0, 1.0, 0.0], c, true, out);
}

/// A profile in x and y (its corners round it counter-clockwise, convex), `wide` along z, its middle at z = 0: what faces down
/// left off. Each side `side`, the ends `ends`.
pub(super) fn prism(profile: &[[f32; 2]], wide: f32, side: Rgb, ends: Rgb, out: &mut Mesh) {
    let half = wide / 2.0;
    for i in 0..profile.len() {
        let (a, b) = (profile[i], profile[(i + 1) % profile.len()]);
        let n = [b[1] - a[1], -(b[0] - a[0]), 0.0];
        if norm(n)[1] < -0.9 {
            continue;
        }
        out.push(quad([[a[0], a[1], -half], [b[0], b[1], -half], [b[0], b[1], half], [a[0], a[1], half]], n, side));
    }
    for (z, nz) in [(-half, -1.0f32), (half, 1.0)] {
        let pts: Vec<V3> = profile.iter().map(|p| [p[0], p[1], z]).collect();
        polygon(&pts, [0.0, 0.0, nz], ends, false, out);
    }
}

/// A beam from `a` to `b`, `half` across each way: a rail, a handrail.
pub(super) fn beam(a: V3, b: V3, half: f32, c: Rgb, out: &mut Mesh) {
    let x = norm(sub(b, a));
    let mut z = cross(x, [0.0, 1.0, 0.0]);
    if z.iter().map(|v| v * v).sum::<f32>() < 1e-6 {
        z = [0.0, 0.0, 1.0];
    }
    let z = norm(z);
    let y = cross(z, x);
    let len = sub(b, a).iter().map(|v| v * v).sum::<f32>().sqrt();
    put(&cube([0.0, -half, -half], [len, half, half], all(color(c)), false), &Xf { x, y, z, t: a }, out);
}

/// A quarter pipe `r` high and `wide` across, in the Moon's concrete: its foot along z at the origin, rising toward +x; a deck
/// behind its lip, and a steel coping on it.
pub(super) fn quarter_pipe(r: f32, wide: f32) -> Mesh {
    let (n, half) = (7, wide / 2.0);
    let mut m = Vec::new();
    let at = |i: usize| {
        let a = FRAC_PI_2 * i as f32 / n as f32;
        (r * a.sin(), r * (1.0 - a.cos()), a)
    };
    for i in 0..n {
        let ((x0, y0, a0), (x1, y1, a1)) = (at(i), at(i + 1));
        let a = (a0 + a1) / 2.0;
        m.push(quad([[x0, y0, -half], [x1, y1, -half], [x1, y1, half], [x0, y0, half]], [-a.sin(), a.cos(), 0.0], CONCRETE));
        // Its sides, down to the ground.
        for (z, nz) in [(-half, -1.0f32), (half, 1.0)] {
            m.push(quad([[x0, 0.0, z], [x1, 0.0, z], [x1, y1, z], [x0, y0, z]], [0.0, 0.0, nz], CONCRETE_DARK));
        }
    }
    m.extend(cube([r, 0.0, -half], [r + 1.1, r, half], one(Side::Top, color(CONCRETE), color(CONCRETE_DARK)), false));
    m.extend(cube([r - 0.05, r - 0.02, -half], [r + 0.05, r + 0.05, half], all(color(STEEL)), false));
    m
}

/// A half pipe as `p` says, in the Moon's concrete: its flat's middle at the origin, its walls rising toward -x and +x, as wide
/// as it is along z; steel coping, decks behind, a rail along each deck's back, a pee-yellow band along its open ends' top.
pub(super) fn half_pipe(p: &Pipe) -> Mesh {
    let (n, half, f) = (12, p.wide / 2.0, p.flat / 2.0);
    let mut m = Vec::new();
    m.extend(cube([-f, -0.2, -half], [f, PIPE_FLAT, half], only(Side::Top, color(CONCRETE)), false));
    let mut wall = Vec::new();
    let at = |i: usize| {
        let a = FRAC_PI_2 * i as f32 / n as f32;
        (f + p.r * a.sin(), p.r * (1.0 - a.cos()), a)
    };
    for i in 0..n {
        let ((x0, y0, a0), (x1, y1, a1)) = (at(i), at(i + 1));
        let a = (a0 + a1) / 2.0;
        wall.push(quad([[x0, y0, -half], [x1, y1, -half], [x1, y1, half], [x0, y0, half]], [-a.sin(), a.cos(), 0.0], CONCRETE));
        for (z, nz) in [(-half, -1.0f32), (half, 1.0)] {
            wall.push(quad([[x0, 0.0, z], [x1, 0.0, z], [x1, y1, z], [x0, y0, z]], [0.0, 0.0, nz], CONCRETE_DARK));
        }
    }
    let (x, top) = (f + p.r, p.high());
    // Straight up the rest, its sides, and the deck behind.
    wall.push(quad([[x, p.r, -half], [x, top, -half], [x, top, half], [x, p.r, half]], [-1.0, 0.0, 0.0], CONCRETE));
    for (z, nz) in [(-half, -1.0f32), (half, 1.0)] {
        wall.push(quad([[x - 0.02, 0.0, z], [x, 0.0, z], [x, top, z], [x - 0.02, top, z]], [0.0, 0.0, nz], CONCRETE_DARK));
    }
    wall.extend(cube([x, 0.0, -half], [x + p.deck, top, half], one(Side::Top, color(CONCRETE), color(CONCRETE_DARK)), false));
    wall.extend(cube([x - 0.06, top - 0.03, -half], [x + 0.06, top + 0.07, half], all(color(STEEL)), false));
    // A pee-yellow band at each open end, under the coping.
    for (z, nz) in [(-half - 0.01, -1.0f32), (half + 0.01, 1.0)] {
        wall.push(quad([[x - 0.02, top - 0.5, z], [x + p.deck, top - 0.5, z], [x + p.deck, top - 0.2, z], [x - 0.02, top - 0.2, z]], [0.0, 0.0, nz], PEE));
    }
    // The deck's rail: posts, and a bar along them.
    let rx = x + p.deck - 0.1;
    let posts = (p.wide / 2.0).ceil() as usize;
    for i in 0..=posts {
        let z = -half + 0.1 + (p.wide - 0.2) * i as f32 / posts as f32;
        wall.extend(cube([rx - 0.03, top, z - 0.03], [rx + 0.03, top + 0.95, z + 0.03], all(color(STEEL)), false));
    }
    wall.extend(cube([rx - 0.04, top + 0.9, -half + 0.05], [rx + 0.04, top + 0.98, half - 0.05], all(color(RED)), false));
    m.extend(wall.iter().copied());
    put(&wall, &Xf::ry(PI), &mut m);
    m
}

/// A kicker: a curve of radius `r`, `wide` across, from its foot along z at the origin up toward +x as far round as `upto`, and
/// ended there: a wall down its back.
pub(super) fn kicker(r: f32, wide: f32, upto: f32) -> Mesh {
    let (n, half) = (4, wide / 2.0);
    let mut m = Vec::new();
    let at = |i: usize| {
        let a = upto * i as f32 / n as f32;
        (r * a.sin(), r * (1.0 - a.cos()), a)
    };
    for i in 0..n {
        let ((x0, y0, a0), (x1, y1, a1)) = (at(i), at(i + 1));
        let a = (a0 + a1) / 2.0;
        m.push(quad([[x0, y0, -half], [x1, y1, -half], [x1, y1, half], [x0, y0, half]], [-a.sin(), a.cos(), 0.0], CONCRETE));
        for (z, nz) in [(-half, -1.0f32), (half, 1.0)] {
            m.push(quad([[x0, 0.0, z], [x1, 0.0, z], [x1, y1, z], [x0, y0, z]], [0.0, 0.0, nz], CONCRETE_DARK));
        }
    }
    let (x, y, _) = at(n);
    m.push(quad([[x, 0.0, -half], [x, 0.0, half], [x, y, half], [x, y, -half]], [1.0, 0.0, 0.0], CONCRETE_DARK));
    m.push(quad([[x, y - 0.06, -half - 0.01], [x - 0.3, y - 0.2, -half - 0.01], [x - 0.3, y - 0.145, -half - 0.01], [x, y, -half - 0.01]], [0.0, 0.0, -1.0], PEE));
    m.push(quad([[x, y - 0.06, half + 0.01], [x - 0.3, y - 0.2, half + 0.01], [x - 0.3, y - 0.145, half + 0.01], [x, y, half + 0.01]], [0.0, 0.0, 1.0], PEE));
    m
}

/// A rail along x from the origin, `len` long, its top `RAIL` high, on legs.
pub(super) fn rail(len: f32) -> Mesh {
    let mut m = cube([0.0, RAIL - 0.07, -0.04], [len, RAIL, 0.04], all(color(STEEL)), false);
    let legs = (len / 1.8).ceil().max(1.0) as usize;
    for i in 0..=legs {
        let x = 0.1 + (len - 0.2) * i as f32 / legs as f32;
        m.extend(cube([x - 0.035, 0.0, -0.035], [x + 0.035, RAIL - 0.07, 0.035], all(color(CONCRETE_DARK)), false));
        m.extend(cube([x - 0.16, 0.0, -0.12], [x + 0.16, 0.03, 0.12], all(color(CONCRETE_DARK)), false));
    }
    m
}

/// A funbox: a flat top `long` by `wide`, `high`, a bank down each end, a ledge with a pee-yellow edge along one side and a rail
/// along the other.
fn funbox(long: f32, wide: f32, high: f32) -> Mesh {
    let mut m = Vec::new();
    let (l, b) = (long / 2.0, long / 2.0 + high * 2.6);
    prism(&[[-b, 0.0], [b, 0.0], [l, high], [-l, high]], wide, CONCRETE, CONCRETE_DARK, &mut m);
    m.extend(cube([-l, high, -wide / 2.0 - 0.02], [l, high + 0.03, -wide / 2.0 + 0.04], all(color(PEE)), false));
    beam([-l + 0.2, high + 0.42, wide / 2.0 - 0.3], [l - 0.2, high + 0.42, wide / 2.0 - 0.3], 0.035, STEEL, &mut m);
    for x in [-l + 0.3, 0.0, l - 0.3] {
        m.extend(cube([x - 0.03, high, wide / 2.0 - 0.33], [x + 0.03, high + 0.4, wide / 2.0 - 0.27], all(color(CONCRETE_DARK)), false));
    }
    m
}

/// A stair set: a plaza `high` up, `deep` back from its top step, `wide` across; `steps` steps down toward -z, a handrail down
/// their middle, a bank down its far side. Its top step's edge along x at the origin.
fn stairs(high: f32, deep: f32, wide: f32, steps: usize, over: f32) -> Mesh {
    let mut m = Vec::new();
    let (half, run) = (wide / 2.0, Stairs::RUN);
    m.extend(cube([-half, 0.0, 0.0], [half, high, deep], one(Side::Top, color(CONCRETE), color(CONCRETE_DARK)), false));
    for i in 0..steps {
        let y = high * (steps - 1 - i) as f32 / steps as f32 + high / steps as f32;
        let z = -run * (i + 1) as f32;
        m.extend(cube([-half, 0.0, z], [half, y, z + run], one(Side::Top, color(CONCRETE), color(CONCRETE_DARK)), false));
    }
    // The handrail: down the middle, on three posts.
    let (top, bottom) = ([0.0, high + 0.85, over], [0.0, high / steps as f32 + 0.85, -run * steps as f32 + 0.1]);
    beam(top, bottom, 0.035, STEEL, &mut m);
    for k in [0.0f32, 0.5, 1.0] {
        let p = [0.0, top[1] + (bottom[1] - top[1]) * k, top[2] + (bottom[2] - top[2]) * k];
        let ground = if p[2] > 0.0 { high } else { high * (1.0 - k) + high / steps as f32 * k };
        m.extend(cube([-0.03, ground, p[2] - 0.03], [0.03, p[1], p[2] + 0.03], all(color(CONCRETE_DARK)), false));
    }
    // A bank down its back.
    put(&{
        let mut b = Vec::new();
        prism(&[[0.0, 0.0], [high * Stairs::BANK, 0.0], [0.0, high]], wide, CONCRETE, CONCRETE_DARK, &mut b);
        b
    }, &Xf::at([0.0, 0.0, deep]).then(Xf::ry(-FRAC_PI_2)), &mut m);
    m
}

/// A spine: two quarter pipes `r` high back to back, `wide` across, sharing a coping along z.
fn spine(r: f32, wide: f32) -> Mesh {
    let mut m = Vec::new();
    let mut one_side = quarter_pipe(r, wide);
    one_side.retain(|f| f.pts.iter().all(|p| p[0] <= r + 0.06));
    put(&one_side, &Xf::at([-r, 0.0, 0.0]), &mut m);
    put(&one_side, &Xf::at([r, 0.0, 0.0]).then(Xf::ry(PI)), &mut m);
    m
}

/// A street lamp of our own, of the city's: a slim mast `high` on a square foot, tapering to a ring at its top that holds a bright
/// blue light bar out over the street (+z), lit underneath and on its edge, with a thin blue line up the mast's face.
pub(super) fn lamp(high: f32) -> Mesh {
    let mut m = cube([-0.22, 0.0, -0.22], [0.22, 0.4, 0.22], all(color(CONCRETE_DARK)), false);
    m.extend(cube([-0.1, 0.4, -0.1], [0.1, high * 0.6, 0.1], all(color(CONCRETE_DARK)), false));
    m.extend(cube([-0.07, high * 0.6, -0.07], [0.07, high, 0.07], all(color(STEEL)), false));
    m.extend(cube([-0.02, 0.5, 0.1], [0.02, high - 0.2, 0.12], all(color(BLUE_LAMP).unlit()), false));
    // The arm out, and the bar on its end: blue under and round its edge, dark on top.
    m.extend(cube([-0.05, high - 0.1, -0.05], [0.05, high, 1.5], all(color(STEEL)), false));
    m.extend(cube([-0.7, high - 0.24, 1.1], [0.7, high - 0.1, 2.0], one(Side::Top, color(NAVY), color(BLUE_LAMP).unlit()), false));
    m.extend(cube([-0.08, high, -0.08], [0.08, high + 0.35, 0.08], all(color(BLUE_LAMP).unlit()), false));
    m
}

/// A floodlight's pole (`FLOODS`): its foot, a mast, a bar across its top, and three heads on it aimed at the park, their faces
/// glowing.
fn flood(foot: [f32; 2], aim: V3) -> Mesh {
    let (x, z) = (foot[0], foot[1]);
    let mut m = cube([x - 0.3, 0.0, z - 0.3], [x + 0.3, 0.5, z + 0.3], all(color(CONCRETE_DARK)), false);
    m.extend(cube([x - 0.12, 0.5, z - 0.12], [x + 0.12, FLOOD_HIGH, z + 0.12], all(color(STEEL)), false));
    let top = [x, FLOOD_HIGH - 0.3, z];
    let f = norm(sub(aim, top));
    let r = norm(cross(f, [0.0, 1.0, 0.0]));
    let u = cross(r, f);
    // The bar, across the way it's aimed.
    let bar = |a: f32, b: f32| add(top, add(mul(r, a), mul(u, b)));
    m.push(face([bar(-1.3, 0.35), bar(1.3, 0.35), bar(1.3, 0.25), bar(-1.3, 0.25)], u, color(STEEL)));
    for k in [-0.85f32, 0.0, 0.85] {
        let mid = add(top, mul(r, k));
        let c = |a: f32, b: f32, d: f32| add(mid, add(add(mul(r, a), mul(u, b)), mul(f, d)));
        let (w, h, d) = (0.36, 0.24, 0.16);
        // Its face, glowing, toward the park; its back and sides dark.
        m.push(face([c(-w, -h, d), c(w, -h, d), c(w, h, d), c(-w, h, d)], f, color(FLOOD).unlit()));
        m.push(face([c(w, -h, -d), c(-w, -h, -d), c(-w, h, -d), c(w, h, -d)], mul(f, -1.0), color(NAVY)));
        m.push(face([c(-w, h, -d), c(-w, h, d), c(w, h, d), c(w, h, -d)], u, color(NAVY)));
        m.push(face([c(-w, -h, d), c(-w, -h, -d), c(w, -h, -d), c(w, -h, d)], mul(u, -1.0), color(NAVY)));
        m.push(face([c(-w, -h, -d), c(-w, -h, d), c(-w, h, d), c(-w, h, -d)], mul(r, -1.0), color(NAVY)));
        m.push(face([c(w, -h, d), c(w, -h, -d), c(w, h, -d), c(w, h, d)], r, color(NAVY)));
    }
    m
}

/// The road across behind the park, eight lanes, its sidewalk, the side road going off, the lamps, and the lines: flat on the Moon.
fn road(m: &mut Mesh) {
    let (z0, z1, far) = (ROAD_NEAR, ROAD_FAR, RIM_AT - 20.0);
    let (s0, s1) = (SIDE_X - ROAD_HALF, SIDE_X + ROAD_HALF);
    let up = |x0: f32, z0: f32, x1: f32, z1: f32, y: f32| [[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]];
    m.push(quad(up(-far, z0, far, z1, 0.008), [0.0, 1.0, 0.0], ASPHALT));
    // The side road, off to the junction and away.
    m.push(quad(up(s0, z1, s1, far, 0.008), [0.0, 1.0, 0.0], ASPHALT));
    // The sidewalk along the near side, raised a curb's height, its slabs' joints; and along the far side, broken for the side
    // road.
    let walk = |m: &mut Mesh, x0: f32, z0: f32, x1: f32, z1: f32| m.extend(cube([x0, 0.0, z0], [x1, 0.14, z1], one(Side::Top, color(CONCRETE), color(CONCRETE_DARK)), false));
    m.push(quad(up(-far, z0 - WALK, far, z0 - 0.3, 0.006), [0.0, 1.0, 0.0], CONCRETE_DARK));
    walk(m, -far, z1, s0, z1 + WALK);
    walk(m, s1, z1, far, z1 + WALK);
    let curb = |m: &mut Mesh, x0: f32, z0: f32, x1: f32, z1: f32| m.extend(cube([x0, 0.0, z0], [x1, 0.15, z1], one(Side::Top, color(CURB), color(CONCRETE_DARK)), false));
    curb(m, -far, z0 - 0.3, far, z0);
    curb(m, -far, z1, s0, z1 + 0.3);
    curb(m, s1, z1, far, z1 + 0.3);
    curb(m, s0 - 0.3, z1, s0, far);
    curb(m, s1, z1, s1 + 0.3, far);
    let mut x = -150.0f32;
    while x < 150.0 {
        m.push(face(up(x, z0 - WALK, x + 0.06, z0 - 0.3, 0.009), [0.0, 1.0, 0.0], color(CURB)));
        x += 2.5;
    }
    // The strip down the middle, raised, broken where the side road comes in so that what turns off can cross.
    let (m0, m1) = (ROAD_Z - MEDIAN / 2.0, ROAD_Z + MEDIAN / 2.0);
    for (x0, x1) in [(-far, s0 - 6.0), (s1 + 6.0, far)] {
        m.extend(cube([x0, 0.0, m0], [x1, 0.2, m1], one(Side::Top, color(CONCRETE_DARK), color(CURB)), false));
    }
    // Its lines: a yellow one each side of the strip, white dashes between the lanes; and up the side road, its middle.
    for z in [m0 - 0.25, m1 + 0.15] {
        m.push(face(up(-far, z, far, z + 0.1, 0.012), [0.0, 1.0, 0.0], color(LINE_PAINT).unlit()));
    }
    for k in 1..4 {
        for z in [m0 - k as f32 * LANE_W, m1 + k as f32 * LANE_W] {
            let mut x = -far;
            while x < far {
                if !(s0..s1).contains(&x) || z < m0 {
                    m.push(face(up(x, z - 0.06, x + 3.0, z + 0.06, 0.012), [0.0, 1.0, 0.0], color([226, 228, 236]).unlit()));
                }
                x += 9.0;
            }
        }
    }
    let mut z = z1 + 2.0;
    while z < far {
        for x in [SIDE_X - 0.1, SIDE_X + 0.02] {
            m.push(face(up(x, z, x + 0.08, z + 4.0, 0.012), [0.0, 1.0, 0.0], color(LINE_PAINT).unlit()));
        }
        z += 6.0;
    }
    // Its ledges: concrete planters, a steel edge along each top corner, a blue line along the face toward the road.
    for (p, len) in LEDGES {
        let (x0, x1, z) = (p.at[0], p.at[0] + len, p.at[1]);
        m.extend(cube([x0, 0.0, z - 0.3], [x1, LEDGE_HIGH, z + 0.3], one(Side::Top, color(CONCRETE), color(CONCRETE_DARK)), false));
        for e in [z - 0.3, z + 0.3] {
            m.extend(cube([x0, LEDGE_HIGH - 0.04, e - 0.02], [x1, LEDGE_HIGH + 0.005, e + 0.02], all(color(STEEL)), false));
        }
        m.push(face([[x0 + 0.2, 0.12, z + 0.31], [x1 - 0.2, 0.12, z + 0.31], [x1 - 0.2, 0.17, z + 0.31], [x0 + 0.2, 0.17, z + 0.31]], [0.0, 0.0, 1.0], color(BLUE_LAMP).unlit()));
    }
    // The lamps: along the sidewalk every sixteen metres, their blue pools on it and the road; along the strip, back to back, every
    // thirty-two; up the side road.
    let tall = lamp(6.5);
    let mut x = -160.0f32;
    while x <= 160.0 {
        put(&tall, &Xf::at([x, 0.0, z0 - WALK + 0.7]), m);
        m.push(face(up(x - 1.8, z0 - WALK + 1.4, x + 1.8, z0 - 0.3, 0.011), [0.0, 1.0, 0.0], color(BLUE_POOL).unlit()));
        m.push(face(up(x - 1.8, z0, x + 1.8, z0 + 2.2, 0.011), [0.0, 1.0, 0.0], color(BLUE_POOL).unlit()));
        if (x / 16.0).round() as i64 % 2 == 0 && !(s0 - 8.0..s1 + 8.0).contains(&x) {
            put(&tall, &Xf::at([x, 0.2, ROAD_Z]).then(Xf::ry(PI)), m);
            put(&tall, &Xf::at([x, 0.2, ROAD_Z]), m);
        }
        x += 16.0;
    }
    let mut z = z1 + 10.0;
    while z <= 240.0 {
        put(&tall, &Xf::at([s0 - 0.8, 0.0, z]).then(Xf::ry(FRAC_PI_2)), m);
        z += 24.0;
    }
}

/// The far Moon: a plain past the park's ground out to the rim, and the rim, low hills all round, so that the ground meets
/// something wherever a camera looks.
fn far_moon(m: &mut Mesh) {
    let (n, g) = (NEAR_GROUND, RIM_AT + 60.0);
    let up = |x0: f32, z0: f32, x1: f32, z1: f32| [[x0, -0.01, z0], [x1, -0.01, z0], [x1, -0.01, z1], [x0, -0.01, z1]];
    for (x0, z0, x1, z1) in [(-g, -g, g, -n), (-g, n, g, g), (-g, -n, -n, n), (n, -n, g, n)] {
        m.push(quad(up(x0, z0, x1, z1), [0.0, 1.0, 0.0], FAR));
    }
    let k = 48usize;
    for i in 0..k {
        let (a0, a1) = (i as f32 / k as f32 * TAU, (i + 1) as f32 / k as f32 * TAU);
        let high = |j: usize| 5.0 + 9.0 * super::super::solid::noise(&[(j % k) as i64, 77]) as f32 / 255.0;
        let (h0, h1) = (high(i), high(i + 1));
        let p = |a: f32, r: f32, y: f32| [a.cos() * r, y, a.sin() * r];
        let mid = (a0 + a1) / 2.0;
        let inward = [-mid.cos(), 0.6, -mid.sin()];
        m.push(quad([p(a0, RIM_AT, 0.0), p(a1, RIM_AT, 0.0), p(a1, RIM_AT + 40.0, h1), p(a0, RIM_AT + 40.0, h0)], inward, RIM));
        m.push(quad([p(a0, RIM_AT + 40.0, h0), p(a1, RIM_AT + 40.0, h1), p(a1, RIM_AT + 80.0, 0.0), p(a0, RIM_AT + 80.0, 0.0)], [mid.cos(), 0.6, mid.sin()], RIM));
    }
}

/// The back lane (the module's notes): the stair set and its handrail, the flat bar, the manual pad with a red edge, and the big
/// quarter pipe at its far end with a pee-yellow stripe under its coping.
fn back_lane(m: &mut Mesh) {
    let st = BACK_STAIRS;
    put(&stairs(st.high, st.deep, st.wide, st.steps, st.over), &st.xf(), m);
    put(&rail(BACK_BAR.1), &BACK_BAR.0.xf(0.0), m);
    let len = BACK_PAD.1;
    let mut pad = cube([0.0, 0.0, -0.9], [len, PAD - 0.022, 0.9], one(Side::Top, color(CONCRETE), color(CONCRETE_DARK)), false);
    pad.extend(cube([0.0, PAD - 0.05, -0.92], [len, PAD - 0.022, -0.9], all(color(RED)), false));
    pad.extend(cube([0.0, PAD - 0.05, 0.9], [len, PAD - 0.022, 0.92], all(color(RED)), false));
    put(&pad, &BACK_PAD.0.xf(0.0), m);
    let r = BACK_QP.1;
    let mut q = quarter_pipe(r, 4.0);
    q.extend(cube([r + 0.05, r - 0.3, -2.02], [r + 1.1, r - 0.1, -2.0], all(color(PEE)), false));
    q.extend(cube([r + 0.05, r - 0.3, 2.0], [r + 1.1, r - 0.1, 2.02], all(color(PEE)), false));
    put(&q, &BACK_QP.0.xf(0.0), m);
}

/// The park but the flag: what's fixed, and what the first two lines put where their ways have them.
pub(super) static PARK: LazyLock<Mesh> = LazyLock::new(|| {
    let (one_, two) = (&*LINE, &*LINE2);
    let mut m = FIXED.clone();
    // The line's: the rail, and the quarter pipe he airs out of, a red stripe under its coping.
    put(&rail(one_.rail.1), &one_.rail.0.xf(0.0), &mut m);
    let qp = |m: &mut Mesh, p: &Put, stripe: Rgb| {
        let mut q = quarter_pipe(RADIUS, 3.2);
        q.extend(cube([RADIUS + 0.05, RADIUS - 0.3, -1.62], [RADIUS + 1.1, RADIUS - 0.1, -1.6], all(color(stripe)), false));
        q.extend(cube([RADIUS + 0.05, RADIUS - 0.3, 1.6], [RADIUS + 1.1, RADIUS - 0.1, 1.62], all(color(stripe)), false));
        put(&q, &p.xf(0.0), m);
    };
    qp(&mut m, &one_.ramp, RED);
    // The other line's: the kicker, the pad (a red edge to it), and its quarter pipe, a navy stripe under the coping.
    put(&kicker(KICKER, 2.6, KICKED), &two.kick.xf(0.0), &mut m);
    let mut pad = cube([0.0, 0.0, -0.9], [two.pad.1, PAD - 0.022, 0.9], one(Side::Top, color(CONCRETE), color(CONCRETE_DARK)), false);
    pad.extend(cube([0.0, PAD - 0.05, -0.92], [two.pad.1, PAD - 0.022, -0.9], all(color(RED)), false));
    pad.extend(cube([0.0, PAD - 0.05, 0.9], [two.pad.1, PAD - 0.022, 0.92], all(color(RED)), false));
    put(&pad, &Put { h: two.pad.0.h + PI, ..two.pad.0 }.xf(0.0), &mut m);
    qp(&mut m, &two.ramp, NAVY);
    m
});

/// The park as it's laid out, but what the first two lines put where their ways have them (`PARK` is both): the Moon, what's round
/// his spot, the vert and the rest, and past it all the road. What every way goes round (`standing`), so it can't hang on a way.
pub(super) static FIXED: LazyLock<Mesh> = LazyLock::new(|| {
    let ground = NEAR_GROUND;
    let mut m = cube([-ground, -0.2, -ground], [ground, 0.0, ground], only(Side::Top, textured(moon_top)), false);
    far_moon(&mut m);
    road(&mut m);
    // Behind his spot: a quarter pipe facing us, a ledge with a pee-yellow edge; and far off, a lander's bottom half.
    put(&quarter_pipe(1.5, 3.4), &Xf::at([2.5, 0.0, 3.4]).then(Xf::ry(-0.97)), &mut m);
    m.extend(cube([-4.6, 0.0, 3.6], [-1.9, 0.38, 4.3], one(Side::Top, color(CONCRETE), color(CONCRETE_DARK)), false));
    m.extend(cube([-4.6, 0.38, 3.56], [-1.9, 0.42, 3.64], all(color(PEE)), false));
    let foil = all(color(GOLD));
    let lander = [-2.0, 0.0, 44.0];
    m.extend(cube(add(lander, [-0.8, 0.55, -0.8]), add(lander, [0.8, 1.45, 0.8]), &foil, false));
    m.extend(cube(add(lander, [-0.4, 1.45, -0.4]), add(lander, [0.4, 1.6, 0.4]), all(color(BOOT)), false));
    for (x, z) in [(-1.3, -1.3), (1.3, -1.3), (-1.3, 1.3), (1.3, 1.3)] {
        m.extend(cube(add(lander, [x - 0.05, 0.0, z - 0.05]), add(lander, [x + 0.05, 0.75, z + 0.05]), all(color(STEEL)), false));
        m.extend(cube(add(lander, [x - 0.22, 0.0, z - 0.22]), add(lander, [x + 0.22, 0.05, z + 0.22]), &foil, false));
    }
    // The floodlights round the park.
    for (foot, aim) in FLOODS {
        m.extend(flood(foot, aim));
    }
    // The vert and the mini ramp, along x.
    put(&half_pipe(&VERT), &Xf::at(VERT_AT), &mut m);
    put(&half_pipe(&MINI), &Xf::at(MINI_AT), &mut m);
    // The street: a funbox, the stair set and its handrail, a spine, a bank, ledges.
    let (at, turn, long, wide, high) = FUNBOX;
    put(&funbox(long, wide, high), &Xf::at(at).then(Xf::ry(turn)), &mut m);
    put(&stairs(1.1, 4.0, 5.0, 4, 0.6), &Xf::at([4.0, 0.0, 20.0]).then(Xf::ry(0.15)), &mut m);
    put(&spine(1.4, 5.0), &Xf::at([22.0, 0.0, 20.0]).then(Xf::ry(FRAC_PI_2 + 0.3)), &mut m);
    put(&{
        let mut b = Vec::new();
        prism(&[[0.0, 0.0], [3.6, 0.0], [0.0, 1.2]], 6.0, CONCRETE, CONCRETE_DARK, &mut b);
        b
    }, &Xf::at([34.0, 0.0, -6.0]).then(Xf::ry(PI + 0.3)), &mut m);
    back_lane(&mut m);
    for (x0, z0, x1, z1) in PARK_LEDGES {
        m.extend(cube([x0, 0.0, z0], [x1, LEDGE_TOP, z1], one(Side::Top, color(CONCRETE), color(CONCRETE_DARK)), false));
        m.extend(cube([x0, LEDGE_TOP, z0 - 0.02], [x1, LEDGE_TOP + PAINT, z0 + 0.06], all(color(PEE)), false));
    }
    // A few lamps of the park's own, lit, round its edges.
    let short = lamp(3.4);
    for (x, z, h) in [(-32.0, 24.0, 0.6), (-8.0, 40.0, PI), (20.0, 44.0, PI), (30.0, 8.0, -FRAC_PI_2), (-26.0, -6.0, 0.3)] {
        put(&short, &Xf::at([x, 0.0, z]).then(Xf::ry(h)), &mut m);
    }
    // What makes it a place people use, and the town out past the road (dress.rs).
    super::dress::dress(&mut m);
    m
});

// --- Where a body can't go -------------------------------------------------------------------------------------------------------

/// The ground near the park in cells this big, a metre's halves, out to `GRID_FAR` each way.
const CELL: f32 = 0.5;
const GRID_FAR: f32 = 96.0;
const GRID_N: usize = (2.0 * GRID_FAR / CELL) as usize;

/// Which cells of the ground near the park have something standing on them that a body on the flat can't go through: anything of
/// the park's that rises over a curb's height and comes down lower than a head (a ramp, a ledge, a lamp's mast, a bench; not the
/// road, a lamp's head, nor the inside of a half pipe's flat). Worked out once from the park's own faces, so it's always what's
/// drawn.
static BLOCKED: LazyLock<Vec<bool>> = LazyLock::new(|| grid_of(&PARK));

fn grid_of(mesh: &[Face]) -> Vec<bool> {
    let mut grid = vec![false; GRID_N * GRID_N];
    for f in mesh.iter() {
        let (lo, hi) = (f.pts.iter().fold([f32::MAX; 3], |a, p| std::array::from_fn(|k| a[k].min(p[k]))), f.pts.iter().fold([f32::MIN; 3], |a, p| std::array::from_fn(|k| a[k].max(p[k]))));
        // (Not the ground, nor anything as big as it both ways; a curb along the road, long and thin, is.)
        if hi[1] < 0.12 || lo[1] > 1.8 || (hi[0] - lo[0] > 60.0 && hi[2] - lo[2] > 60.0) {
            continue;
        }
        let cell = |v: f32| ((v + GRID_FAR) / CELL).floor().clamp(0.0, GRID_N as f32 - 1.0) as usize;
        for i in cell(lo[0])..=cell(hi[0]) {
            for j in cell(lo[2])..=cell(hi[2]) {
                grid[j * GRID_N + i] = true;
            }
        }
    }
    grid
}

/// Whether something of the park's stands at (`x`, `z`), for a body on the flat there; anywhere past the grid, nothing.
pub(super) fn blocked(x: f32, z: f32) -> bool {
    on_grid(&BLOCKED, x, z)
}

/// The same of what's fixed (`FIXED`), for working out a way round it.
static STANDING: LazyLock<Vec<bool>> = LazyLock::new(|| grid_of(&FIXED));

/// Whether something fixed stands at (`x`, `z`): what a line's way goes round, besides the pieces the lines put (`Piece`).
pub(super) fn standing(x: f32, z: f32) -> bool {
    on_grid(&STANDING, x, z)
}

fn on_grid(grid: &[bool], x: f32, z: f32) -> bool {
    let (i, j) = (((x + GRID_FAR) / CELL).floor(), ((z + GRID_FAR) / CELL).floor());
    if i < 0.0 || j < 0.0 || i >= GRID_N as f32 || j >= GRID_N as f32 {
        return false;
    }
    grid[j as usize * GRID_N + i as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The park from above, a character a metre, with his three ways on it: for laying out what's put in it.
    #[test]
    #[ignore]
    fn skate_map() {
        let ways = [(&LINE.way, '1'), (&LINE2.way, '2'), (&LINE3.way, '3')];
        let mut rows = Vec::new();
        for z in (-12..70).rev() {
            let mut row = format!("{z:4} ");
            for x in -45..45 {
                let (cx, cz) = (x as f32 + 0.5, z as f32 + 0.5);
                let mut c = if blocked(cx, cz) { '#' } else { '.' };
                for (way, mark) in ways {
                    if (0..(way.len() * 20.0) as usize).any(|k| {
                        let a = way.read(k as f32 / 20.0);
                        (a[X] - cx).abs() < 0.5 && (a[Z] - cz).abs() < 0.5
                    }) {
                        c = mark;
                    }
                }
                row.push(if x == 0 && z == 0 { '@' } else { c });
            }
            rows.push(row);
        }
        println!("{}", rows.join("\n"));
        // Round his spot, by half metres.
        for z in (-8..40).rev() {
            let row: String = (-24..24).map(|x| if blocked(x as f32 * 0.5 + 0.25, z as f32 * 0.5 + 0.25) { '#' } else { '.' }).collect();
            println!("{:5.1} {row}", z as f32 * 0.5);
        }
    }

    /// Every line's way: the park's first three, and those put together from legs (lines.rs).
    fn all_ways() -> Vec<(&'static str, &'static Way)> {
        let mut all = vec![("line", &LINE.way), ("line-2", &LINE2.way), ("vert", &LINE3.way)];
        all.extend(super::super::lines::ways());
        all
    }

    /// Each way ends where he started, on his spot, to the millimetre, facing as he did: a whole number of turns round.
    #[test]
    fn every_way_comes_home() {
        for (name, way) in all_ways() {
            let end = way.read(way.len());
            assert!(end[X].abs() < 1e-3 && end[Z].abs() < 1e-3 && end[Y].abs() < 1e-3, "{name}: ends at {end:?}");
            let turned = end[H] / TAU;
            assert!((turned - turned.round()).abs() < 1e-3 || ((end[H] - PI) / TAU - ((end[H] - PI) / TAU).round()).abs() < 1e-3, "{name}: heading {}", end[H]);
            // Nothing jumps: from one kept moment to the next, no further than he can go (off a handrail he's
            // pushed into at 11 m/s, more than 16).
            for w in way.at.windows(2) {
                let d = ((w[1][X] - w[0][X]).powi(2) + (w[1][Z] - w[0][Z]).powi(2) + (w[1][Y] - w[0][Y]).powi(2)).sqrt();
                assert!(d < 20.0 / KEPT, "{name}: {d} m in a step at {:?}", w[0]);
            }
        }
    }

    /// He never goes through anything that stands: at every moment of each way, his board's ends and middle a little over his
    /// wheels, and his hips and chest over them, are outside every ramp, ledge and block of the park's.
    #[test]
    fn no_way_goes_through_anything() {
        let mut bad = Vec::new();
        for (name, way) in all_ways() {
            for k in 0..(way.len() * 60.0) as usize {
                let t = k as f32 / 60.0;
                // Along his ground and up from it: on a ramp, tipped as it is.
                let a = way.read(t);
                let [dx, dz] = dir(a[H]);
                let (c, s) = (a[TILT].cos(), a[TILT].sin());
                let mut hit = None;
                for (along, up) in [(-0.38, 0.12), (0.0, 0.12), (0.38, 0.12), (0.0, 0.8), (0.0, 1.4)] {
                    let (fwd, rise) = (along * c - up * s, along * s + up * c);
                    let p = [a[X] + dx * fwd, a[Y] + rise, a[Z] + dz * fwd];
                    if super::super::cam::inside(p) {
                        let what: Vec<String> = PARK.iter().filter(|f| {
                            let (lo, hi) = (f.pts.iter().fold([f32::MAX; 3], |a, p| std::array::from_fn(|k| a[k].min(p[k]))), f.pts.iter().fold([f32::MIN; 3], |a, p| std::array::from_fn(|k| a[k].max(p[k]))));
                            (lo[0]..=hi[0]).contains(&p[0]) && (lo[2]..=hi[2]).contains(&p[2]) && hi[1] > p[1] && hi[1] < 8.0
                        }).take(3).map(|f| format!("{:?}", f.pts)).collect();
                        hit = Some((along, up, what));
                    }
                }
                if let Some((along, up, what)) = hit {
                    bad.push(format!("{name} at {t:.2} s: ({:.2}, {:.2}, {:.2}), {along} along and {up} up's inside something: {}", a[X], a[Y], a[Z], what.join(" ")));
                }
            }
        }
        assert!(bad.is_empty(), "{} moments:
{}", bad.len(), bad.join("
"));
    }

    #[test]
    fn the_shortest_way_round_ends_where_its_asked() {
        for (p0, h0, p1, h1) in [([0.0, 0.0], 0.0, [10.0, 10.0], 1.0), ([5.0, 20.0], 2.0, [-8.0, 0.0], 0.0), ([0.0, 0.0], 0.0, [30.0, 0.0], 0.0)] {
            let (sides, how) = dubins(p0, h0, p1, h1, 4.0);
            let mut g = Going::from(p0[0], p0[1], h0, 5.0);
            g.carve(how[0] * sides[0], 4.0, 5.0);
            let goal = g.s + how[1];
            g.roll(0.0, |_, s| s >= goal);
            g.carve(how[2] * sides[2], 4.0, 5.0);
            assert!((g.x - p1[0]).abs() < 0.05 && (g.z - p1[1]).abs() < 0.05, "{p1:?}: {} {}", g.x, g.z);
            assert!(((g.h - h1) / TAU - ((g.h - h1) / TAU).round()).abs() < 1e-3);
        }
    }
}
