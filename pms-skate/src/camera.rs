//! The camera, as a skate game of the early 2000s has it: behind him and a little over him, close, coming round after him as he
//! turns, a moment late; up out of a vert ramp, swinging half round him while he's in the air, climbing as it goes, so that he comes
//! down with it over the deck behind him, looking down past him at the ramp he'll land on and out over the flat, and holding up there
//! a moment as he drops away down the ramp; and tipping with his balance on an edge. Never in a wall, nor behind one from him.
//!
//! And the home shot, locked off by his spot, which it eases to when he's done and from when he sets off; and one that keeps him
//! company at a stroll.

use crate::body::{Skater, State, feel};
use crate::level::{Kind, Level, heading, way};
use crate::math::{UP, V3, add, dot, ease, len, lerp, mul, near, on, sub};

/// Where it is, what it looks at, how far it's tipped about that (radians), and how much it takes in (degrees, up and down).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Eye {
    pub eye: V3,
    pub at: V3,
    pub roll: f32,
    pub fov: f32,
}

/// The home shot, from his spot: he's six tenths of the way across it, the flag behind him, the Earth and the city past it.
pub const HOME: Eye = Eye { eye: [0.78, 1.3, -7.0], at: [-0.47, 1.12, 0.0], roll: 0.0, fov: 27.0 };

impl Eye {
    /// From this to `to`, `u` of the way; and looking where it'll look, `look` of the way.
    pub fn mix(&self, to: &Eye, u: f32, look: f32) -> Eye {
        // Round him, not through him: how far off it is goes with it, as it comes round.
        let at = lerp(self.at, to.at, u);
        let (a, b) = (sub(self.eye, self.at), sub(to.eye, to.at));
        let (ha, hb) = (heading(a), heading(b));
        let h = ha + near(hb - ha) * u;
        let (fa, fb) = (a[0].hypot(a[2]), b[0].hypot(b[2]));
        let far = fa + (fb - fa) * u;
        let eye = add(at, add(mul(way(h), far), [0.0, a[1] + (b[1] - a[1]) * u, 0.0]));
        Eye { eye, at: lerp(self.at, to.at, look), roll: self.roll + (to.roll - self.roll) * u, fov: self.fov + (to.fov - self.fov) * u }
    }
}

/// How it follows him: how far behind, how high over the ground he's on, how far over it it looks; how much it takes in; and how
/// late it comes round (about how long it takes to be most of the way).
const BACK: f32 = 3.9;
const HIGH: f32 = 1.85;
const LOOK: f32 = 0.78;
const FOV: f32 = 56.0;
/// How much more it takes in at the fastest he goes.
const WIDER: f32 = 10.0;
const LATE: f32 = 0.2;
/// Up out of a ramp: how far behind him, and how far over him (or over the lip, once he's come down past it); how long it takes to
/// get up there, and back down; and how late it swings round him, half a turn: a quarter of the way in a quarter of a second, nearly
/// all of it by the top of his air.
const OUT: f32 = 3.4;
const OVER: f32 = 2.6;
const SWING: (f32, f32) = (0.2, 0.34);
const ROUND: f32 = 0.3;
/// How far it tips with his balance, at the most he can be and still be up.
const TIP: f32 = 0.17;

/// Something eased toward where it's going as a weight on a spring, with nothing left over: where it's got to, and how fast.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Spring {
    x: f32,
    v: f32,
}

impl Spring {
    fn go(&mut self, to: f32, late: f32, dt: f32) -> f32 {
        let w = 2.0 / late;
        let d = self.x - to;
        let f = (-w * dt).exp();
        let k = (self.v + w * d) * dt;
        (self.x, self.v) = (to + (d + k) * f, (self.v - w * k) * f);
        self.x
    }
}

/// The camera that follows him.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Chase {
    /// Which way it looks, as a heading; where he is, as it has him; and how much it's over a ramp with him.
    yaw: Spring,
    on: [Spring; 3],
    vert: Spring,
    /// The ramp he's up out of, or was last: which way its face looks (the way he'll come down it), and where its lip is.
    out: V3,
    lip: Option<V3>,
    /// Which way round him it's swinging, while it is (-1 or 1).
    round: f32,
    roll: Spring,
    wide: Spring,
    /// How much of its way back from him it has: less, with something in it.
    room: f32,
    /// To which side of him it's off, on an edge.
    side: Spring,
}

impl Chase {
    pub fn new(p: V3, h: f32) -> Chase {
        let still = |x: f32| Spring { x, v: 0.0 };
        Chase { yaw: still(h), on: p.map(still), vert: still(0.0), out: [1.0, 0.0, 0.0], lip: None, round: 0.0, roll: still(0.0), wide: still(FOV), room: 1.0, side: still(0.0) }
    }

    /// On by `dt` after him.
    pub fn step(&mut self, l: &Level, s: &Skater, dt: f32) -> Eye {
        let speed = s.speed();
        let flat_speed = s.v[0].hypot(s.v[2]);
        let aloft = match s.state {
            State::Air { vert: Some(i), .. } => Some(i),
            _ => None,
        };
        // (Over into the ramp behind, it's that one's he comes down: he goes on the way he was going, and it doesn't swing round.)
        if let Some(i) = aloft {
            (self.out, self.lip) = (l.lips[i].inward, Some(l.lips[i].a));
        }
        // Over the ramp with him while he's over it, and till he's down its face and away.
        let on_face = s.up[1] < 0.75 && !matches!(s.state, State::Down { .. });
        // On a ramp's face with no air (dropped in off its deck), it's that one's.
        if aloft.is_none() && on_face && s.up[0].hypot(s.up[2]) > 0.2 && self.vert.x < 0.05 {
            self.out = crate::math::norm(crate::math::flat(s.up, UP));
        }
        let up_it = on_face && s.v[1] > 4.0 && s.p[1] > 1.0 && aloft.is_none();
        let want = if aloft.is_some() { 1.0 } else if on_face && s.v[1] < 0.0 { 0.75 } else { 0.0 };
        let k = self.vert.go(want, if want > self.vert.x { SWING.0 } else { SWING.1 } * 2.0, dt).clamp(0.0, 1.0);
        if k < 0.05 && !on_face {
            self.lip = None;
        }

        // Round after the way he's going: not while he's going nowhere, nor straight up or down.
        let late = LATE * 2.0;
        let mut swung = None;
        let to = if aloft.is_some() || k > 0.5 && on_face {
            // Out from the ramp, the way he'll come down it, along it a little the way he's drifting; going round him the side he's
            // drifting to, so that half way round it's looking the way he's going.
            let side = crate::math::cross(UP, self.out);
            let along = dot(s.v, side);
            let h = heading(add(self.out, mul(side, (along * 0.06).clamp(-0.4, 0.4))));
            if aloft.is_some() && self.round == 0.0 {
                let by = near(h - self.yaw.x);
                let drift = near(heading(mul(side, along.signum())) - self.yaw.x);
                self.round = if by.abs() < 2.0 { by.signum() } else if along.abs() > 0.3 { drift.signum() } else { by.signum() };
            }
            swung = Some(self.round);
            Some(h)
        } else if up_it {
            None
        } else if flat_speed > 1.2 {
            Some(heading(s.v))
        } else {
            None
        };
        if aloft.is_none() && !on_face {
            self.round = 0.0;
        }
        if let (Some(h), Some(way)) = (to, swung) {
            // Round him, the way it's going round, however far that is.
            let x = self.yaw.x;
            let mut by = near(h - x);
            if way != 0.0 && by.signum() != way && by.abs() > 0.3 {
                by += std::f32::consts::TAU * way;
            }
            self.yaw.go(x + by, ROUND * 2.0, dt);
        } else if let Some(h) = to {
            let x = self.yaw.x;
            let by = near(h - x);
            // Slower when he's slow; and the long way round it doesn't whip.
            let slow = 1.0 + 1.2 * (1.0 - (flat_speed / 5.0).min(1.0)) * f32::from(aloft.is_none());
            self.yaw.go(x + by, late * slow * (1.0 + 0.35 * (by.abs() / 2.0).min(1.5)), dt);
        } else {
            self.yaw.go(self.yaw.x, late, dt);
        }
        self.yaw.x = near(self.yaw.x);

        // Where he is: across, at once; up and down, smoother, so that a hop's a hop; but never so late that he's out of the picture,
        // the less so the nearer it's been brought in (off a deck with a fence behind him, it's half as far back as it would be).
        let p = add(s.p, s.slip);
        let late_up = match s.state {
            State::Air { vert: None, .. } => 0.34,
            State::Ground { .. } if s.up[1] > 0.95 => 0.2,
            _ => 0.12,
        };
        let x = self.on[0].go(p[0] + s.v[0] * 0.05, 0.07, dt);
        let z = self.on[2].go(p[2] + s.v[2] * 0.05, 0.07, dt);
        let y = self.on[1].go(p[1], late_up, dt);
        self.on[1].x = y.clamp(p[1] - 1.4, p[1] + 0.9 * self.room.clamp(0.35, 1.0));
        let him = [x, self.on[1].x, z];

        let balance = s.balance().filter(|_| !matches!(s.state, State::Ground { .. })).map_or(0.0, |(_, b)| b.x * if s.nose_first() { 1.0 } else { -1.0 });
        let grinding = matches!(s.state, State::Grind { .. });
        let side = self.side.go(if grinding { 0.34 } else { 0.0 }, 0.6, dt);
        let fast = (speed / feel::MOST).clamp(0.0, 1.0);
        let wide = self.wide.go(FOV + WIDER * fast, 0.7, dt);

        // Behind him.
        let h = self.yaw.x + side;
        let back = way(h);
        let ground = Eye {
            eye: add(on(him, back, -(BACK + 0.9 * fast)), [0.0, HIGH + 0.25 * fast, 0.0]),
            at: add(on(him, way(self.yaw.x), 0.6), [0.0, LOOK, 0.0]),
            roll: 0.0,
            fov: wide,
        };
        // And up out of a ramp, over him; once he's come down past the lip, over that, looking down after him.
        let mut cam = ground;
        if k > 0.001 {
            let mut eye = [him[0] - back[0] * OUT, him[1] + OVER, him[2] - back[2] * OUT];
            if let Some(a) = self.lip {
                // Down past the lip it stays up there, and goes out over the ramp's face after him, looking down on him from nearly
                // over him: from behind the lip the ramp's in the way.
                let below = (a[1] - him[1]).max(0.0);
                eye[1] = him[1].max(a[1]) + OVER;
                let least = -OUT - 1.0 + (OUT + 1.4) * (below / 1.2).min(1.0);
                let short = least - dot(sub(eye, a), self.out);
                if short > 0.0 {
                    eye = on(eye, self.out, short);
                }
            }
            let over = Eye { eye, at: add(on(him, back, 0.8), [0.0, 0.3, 0.0]), roll: 0.0, fov: wide };
            let u = k * k * (3.0 - 2.0 * k);
            cam = Eye { eye: lerp(ground.eye, over.eye, u), at: lerp(ground.at, over.at, u), roll: 0.0, fov: ground.fov + (over.fov - ground.fov) * u };
        }
        cam.roll = self.roll.go(-balance * TIP, 0.16, dt);

        // Nothing between it and him, as far as it can; and it's out of the ground. (No nearer than `CLOSE` of the way if it's inside
        // something there: that's only seen from outside, so it doesn't hide him, and any nearer there'd be nothing but his back.
        // Past a post or a cart, with all of it between them, or anything that isn't for skating, which it's never inside, it comes in
        // as far as `CLOSEST`.)
        let mid = on([p[0], p[1], p[2]], s.up, 0.9);
        let back = sub(cam.eye, mid);
        let clear = l.look(mid, on(mid, back, 1.06)).map_or(1.0, |h| {
            let (to, half) = ((h.far - 0.3) / len(back).max(0.1), on(mid, back, CLOSE));
            let prop = h.piece.is_some_and(|i| l.pieces[i].kind == Kind::Prop);
            to.clamp(if to < CLOSE && (prop || l.apart(half).0 > 0.0) { CLOSEST } else { CLOSE }, 1.0)
        });
        self.room = if clear < self.room { self.room + (clear - self.room) * ease(dt, 0.04) } else { self.room + (clear - self.room) * ease(dt, 0.3) };
        let room = self.room.min(clear + 0.1);
        cam.eye = on(mid, back, room.min(1.0));
        if room < 0.75 {
            // Close in, it looks from higher.
            cam.eye[1] += (0.75 - room) * 1.2;
        }
        let floor = l.high_at(cam.eye[0], cam.eye[2]);
        if cam.eye[1] < floor + 0.35 && floor < mid[1] + 1.0 {
            cam.eye[1] = floor + 0.35;
        }
        cam
    }
}

/// How near him something behind him can push it, of how far off it would be.
const CLOSE: f32 = 0.5;
/// And with something whole between them.
const CLOSEST: f32 = 0.28;

/// The one that goes along with somebody on foot: off to one side in front of them, easy, and stopping when they do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Stroll {
    on: [Spring; 3],
    round: Spring,
    /// Where it's going round to, when somebody stood in the way.
    to: Option<f32>,
}

impl Stroll {
    pub fn new(p: V3, h: f32) -> Stroll {
        Stroll { on: p.map(|x| Spring { x, v: 0.0 }), round: Spring { x: h + 0.9, v: 0.0 }, to: None }
    }

    /// After somebody at `p` who faces `h` and goes `v`; `far` off. The others about are at `others`: once he stands, it goes round
    /// to the nearest side of him where none of them is in front of him, nor anything else.
    pub fn step(&mut self, l: &Level, others: &[V3], p: V3, (h, v): (f32, f32), far: f32, dt: f32) -> Eye {
        // From in front and to one side, so that his face is in it, and the side that's nearer already.
        let off = near(self.round.x - h);
        let want = h + if off >= 0.0 { 0.85 } else { -0.85 };
        if v > 0.3 {
            let x = self.round.x;
            self.round.go(x + near(want - x), 3.2, dt);
            self.to = None;
        } else {
            let hidden = |a: f32, by: f32| others.iter().any(|o| {
                let (d, off) = (way(a), sub(*o, p));
                let along = off[0] * d[0] + off[2] * d[2];
                along > 0.0 && along < far && (off[0] * d[2] - off[2] * d[0]).abs() < by
            });
            let x = self.round.x;
            if self.to.is_none_or(|a| hidden(a, 0.5)) && hidden(x, 0.5) {
                let from = add(p, [0.0, 1.1, 0.0]);
                let open = |a: &f32| !hidden(*a, 0.8) && l.look(from, add(from, on([0.0, 0.35, 0.0], way(*a), far * 0.8))).is_none();
                self.to = (1..=12).flat_map(|i| [x + i as f32 * 0.25, x - i as f32 * 0.25]).find(open);
            }
            self.round.go(self.to.unwrap_or(x), 1.5, dt);
        }
        let on_him: V3 = std::array::from_fn(|i| self.on[i].go(p[i], 0.4, dt));
        let mut eye = add(on(on_him, way(self.round.x), far), [0.0, 1.45, 0.0]);
        let mid = add(p, [0.0, 1.1, 0.0]);
        let back = sub(eye, mid);
        let mut room = 1.0;
        if let Some(h) = l.look(mid, eye) {
            room = ((h.far - 0.3) / len(back)).clamp(0.25, 1.0);
            eye = on(mid, back, room);
        }
        // Where he was a moment ago: but right up to him, where he is, or he's out of the picture.
        let at = add(lerp(p, on_him, room * room), [0.0, 0.86, 0.0]);
        eye[1] = eye[1].max(l.high_at(eye[0], eye[2]) + 0.4);
        Eye { eye, at, roll: 0.0, fov: 38.0 }
    }
}
