//! The school trip: every so often a class comes along the park's sidewalk, eight of them on one rope behind whoever has the flag. They
//! stop at the railing to watch the skating, and throw their arms up at whatever goes high. Then the class goes on, and the last one
//! doesn't: they've let go of the rope to see one more, and have to run for it. All of it goes by the clock, as the walkers do.

use std::f32::consts::{FRAC_PI_2, PI};

use pms_skate::acting::walking;
use pms_skate::foot::Walk;
use pms_skate::rig::ch;

use super::cam::{Shoot, View};
use super::park::beam;
use super::rig::{Rig, Xf, limbs, put};
use super::{shade, street};
use pms_draw::solid::{Mesh, Rgb, V3, add, all, color, cube, mul, norm, sub};

/// How often one comes, in ms.
const EVERY: i64 = 9 * 60_000;
/// How many there are on the rope, and how far apart.
const CLASS: usize = 8;
const APART: f32 = 0.82;
/// The line they walk along, by the kerb, and the one they stand on, at the railing; where they come from, and go to; and where whoever has
/// the flag stops: by a lamp, short of the gold crab, with the ramp in front of them.
const KERB: f32 = 55.5;
const RAIL: f32 = 53.98;
const FROM: f32 = 62.0;
const TO: f32 = -66.0;
const STOPS: f32 = -31.4;
/// How fast a class goes, and one who's late; how long they watch, and how much longer the last one does.
const PACE: f32 = 1.05;
const LATE: f32 = 2.7;
const WATCH: f32 = 18.0;
const LONGER: f32 = 6.5;
/// When they stop, and when they go on.
const HERE: f32 = (FROM - STOPS) / PACE;
const GONE: f32 = HERE + WATCH;
/// And when the last one's caught up.
const CAUGHT: f32 = GONE + LATE * LONGER / (LATE - PACE);
/// How big one of them is beside a grown-up, and how much bigger their helmet is on them.
const SMALL: f32 = 0.6;
const HELMET: f32 = 1.34;
/// Which of them's more interested in the road.
const ELSEWHERE: usize = 6;
const CAPES: [Rgb; 2] = [[250, 206, 40], [246, 160, 60]];
const TEACHER: Rgb = [92, 196, 96];
const ROPE: Rgb = [214, 46, 58];
const POLE: Rgb = [236, 238, 242];

/// How far into a trip it is, in seconds.
fn into(ms: i64) -> f32 {
    ms.rem_euclid(EVERY) as f32 / 1000.0
}

/// When the next one sets off, from `ms` on.
#[cfg(test)]
pub(super) fn next(ms: i64) -> i64 {
    (ms.div_euclid(EVERY) + 1) * EVERY
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Where the flag is `t` seconds in, along the road.
fn flag(t: f32) -> f32 {
    FROM - PACE * (t.min(HERE) + (t - GONE).max(0.0))
}

/// How far behind the flag the `n`th on the rope is.
fn behind(n: usize) -> f32 {
    if n == 0 { 0.0 } else { 0.45 + APART * n as f32 }
}

/// Where the `n`th on the rope is (none's the flag), along the road and across the sidewalk; which way they face (0, the park; a quarter turn,
/// the way they're going), and how fast they're going. The last one's late.
fn one(n: usize, t: f32) -> ([f32; 2], f32, f32) {
    let place = flag(t) + behind(n);
    // Each stops, and looks, and sets off, a little after the one in front.
    let turned = |from: f32| smooth((t - from - n as f32 * 0.09) / 0.7);
    let across = |leaves: f32| KERB + (RAIL - KERB) * (smooth((t - HERE + 1.6 - n as f32 * 0.05) / 2.2) - smooth((t - leaves - n as f32 * 0.05) / 2.2));
    let walks = !(HERE..GONE).contains(&t);
    if n == CLASS {
        let off = GONE + LONGER;
        let there = STOPS + behind(n);
        let run = there - LATE * (t - off).max(0.0);
        if t > HERE + 3.0 && run > place - 1e-3 {
            let way = turned(HERE) - turned(off - 0.7 - n as f32 * 0.09);
            return ([run, across(off - 0.05 * n as f32)], FRAC_PI_2 * (1.0 - way), if t > off { LATE } else { 0.0 });
        }
    }
    // Back to the kerb first, and then along it.
    let way = turned(HERE) - turned(GONE - 2.0);
    ([place, across(GONE - 1.7)], FRAC_PI_2 * (1.0 - way), if walks { PACE } else { 0.0 })
}

/// How big the `n`th is.
fn size(n: usize) -> f32 {
    if n == 0 { 1.0 } else { SMALL * (0.94 + 0.12 * ((n * 5 % 7) as f32 / 6.0)) }
}

/// How many strides the `n`th's taken by `t`: over to the railing and back from it too, each as long as it is at a walk, and the last one's
/// longer ones as they run. (Not as long as they'd be at that moment's speed: that's all the way they've come, over again, whenever it changes.)
fn strides(n: usize, t: f32) -> f32 {
    let [x, z] = one(n, t).0;
    let big = size(n);
    // (The last one goes back to the kerb as they run: that's hardly any further than the run is.)
    let back = if n == CLASS { 0.0 } else { z - RAIL };
    let come = FROM + behind(n) - x + if t < (HERE + GONE) / 2.0 { KERB - z } else { KERB - RAIL + back };
    let ran = if n == CLASS { LATE * (t.min(CAUGHT) - GONE - LONGER).max(0.0) } else { 0.0 };
    let each = |v: f32| { let mut walk = Walk::at([x, z], 0.0); walk.v = v / big; walk.stride() * big };
    (come - ran) / each(PACE) + ran / each(LATE)
}

/// Whether the last one has hold of the rope.
fn holds(t: f32) -> bool {
    t < HERE + 2.0 || (t > GONE + LONGER && one(CLASS, t).2 != LATE)
}

/// The `n`th's body, `high` of whoever they're watching up in the air (0 to 1).
fn body(n: usize, t: f32, high: f32) -> (Rig, V3) {
    let ([x, z], turn, _) = one(n, t);
    // As fast as they're really going, for their feet: over to the railing, and back from it.
    let v = { let (a, b) = (one(n, t - 0.05).0, one(n, t + 0.05).0); (a[0] - b[0]).hypot(a[1] - b[1]) / 0.1 };
    let big = size(n);
    let mut walk = Walk::at([x, z], 0.0);
    // The shorter somebody's legs, the more of a hurry they're in.
    walk.v = v / big;
    walk.phase = (strides(n, t) + n as f32 * 0.37).rem_euclid(1.0);
    let mut pose = walking(&walk);
    let looks = 1.0 - turn / FRAC_PI_2;
    let mut turn = turn;
    let mut up = 0.0;
    if n == 0 {
        // The flag's always up; and it's the others that are looked at, not the park.
        pose = pose.arm(1, 0.5, 0.5, 0.9);
        let counts = (t * 1.1).sin();
        pose = pose.with(&[(ch::HEAD_LOOK, -0.9 * looks - 0.25 * counts * looks)]);
    } else {
        let late = n == CLASS && t > GONE;
        // On the rope: a hand forward and a little out. Not the last one, once there's something to see.
        if n < CLASS || holds(t) {
            pose = pose.arm(1, 0.5 * (1.0 - looks) + 0.1, 0.25, 0.7);
        }
        if n == ELSEWHERE {
            turn += PI * looks;
        } else {
            // Up go the arms, and up they go too, each at their own time.
            let at = (t * (2.1 + 0.13 * n as f32) + n as f32 * 0.31).fract();
            let k = high * looks;
            up = (at * PI).sin().max(0.0) * 0.26 * k;
            let free = if n % 2 == 0 || late { 2 } else { 1 };
            for arm in 0..free {
                pose = pose.arm(arm, 2.5 * k + 0.1 * (1.0 - k), 0.3 + 0.2 * k, 0.5 - 0.2 * k);
            }
            // The last one looks round for the others; and there's nobody there.
            let round = if late { smooth((t - (GONE + LONGER - 1.5)) / 0.35) * looks } else { 0.0 };
            pose = pose.with(&[(ch::HEAD_LOOK, 1.15 * round + 0.18 * (t * 0.7 + n as f32 * 2.4).sin() * looks * (1.0 - round)), (ch::HEAD_NOD, -0.25 * k)]);
        }
    }
    let of = |k: f32, a: V3| mul(a, k);
    let at = Xf::at([x, up * big, z]).then(Xf::ry(turn));
    let at = Xf { x: of(big, at.x), y: of(big, at.y), z: of(big, at.z), t: at.t };
    let mut rig = Rig::of(&pose).placed(&at);
    if n > 0 {
        let h = rig.head;
        rig.head = Xf { x: of(HELMET, h.x), y: of(HELMET, h.y), z: of(HELMET, h.z), t: h.t };
    }
    (rig, [x, 0.9 * big, z])
}

/// How high whoever's skating is, for those watching: 0 while they're no higher than a ramp, and 1 in a real air.
fn high(him: V3) -> f32 {
    smooth((him[1] - 2.4) / 1.8)
}

/// Whether they're about: whoever else walks along the kerb has gone by another way.
pub(super) fn about(ms: i64) -> bool {
    into(ms) < (FROM - TO) / PACE + WATCH
}

/// The middle of the class, at `ms`.
pub(super) fn whereabouts(ms: i64) -> V3 {
    [flag(into(ms)) + 3.4, 0.7, KERB]
}

/// Them, at `ms`, as `eye` sees them, `him` being who they've come to see.
pub(super) fn trip(ms: i64, him: V3, eye: V3, seen: &dyn Fn(V3, f32) -> bool, out: &mut Mesh, bodies: &mut Vec<shade::Body>) {
    let t = into(ms);
    if !about(ms) || !seen(whereabouts(ms), if t > GONE { 16.0 } else { 5.5 }) {
        return;
    }
    let high = high(him);
    let mut hands = Vec::with_capacity(CLASS + 1);
    for n in 0..=CLASS {
        let (rig, at) = body(n, t, high);
        let hand = rig.arms[1].2;
        if n < CLASS || holds(t) {
            hands.push(hand);
        }
        if !seen(at, 1.2) {
            continue;
        }
        let from = out.len();
        street::one(&rig, at, if n == 0 { TEACHER } else { CAPES[n % 2] }, None, eye, out);
        // Made small, their faces' ways out are too: lit by those, they'd be darker than whoever's with them.
        for face in &mut out[from..] {
            face.n = norm(face.n);
        }
        if n == 0 {
            // The flag: a pole, and a pennant that's a triangle's worth of the same green.
            let top = add(hand, [0.0, 1.05, 0.0]);
            beam(add(hand, [0.0, -0.25, 0.0]), top, 0.014, POLE, out);
            for i in 0..5 {
                let (a, b) = (i as f32 * 0.09, (i + 1) as f32 * 0.09);
                let wave = |x: f32| 0.05 * (t * 5.0 - x * 9.0).sin() * x * 2.0;
                let tall = 0.15 * (1.0 - a / 0.5);
                put(&cube([a, -tall, -0.006], [b, tall, 0.006], all(color(TEACHER)), false), &Xf::at(add(top, [0.0, -0.16, wave(a)])), out);
            }
        }
        if near(at, eye) < 24.0 {
            let mut parts = Vec::new();
            limbs(&rig, false, &mut parts);
            let big = if n == 0 { 1.0 } else { SMALL };
            for part in &mut parts {
                part.2 *= big;
            }
            bodies.push(shade::Body::of(parts, at));
        }
    }
    // The rope: hand to hand, hanging a little; and its end, once there's nobody on it, along the ground.
    let mut rope = |a: V3, b: V3, sags: f32| {
        const PARTS: usize = 5;
        let at = |i: usize| { let k = i as f32 / PARTS as f32; add(add(mul(a, 1.0 - k), mul(b, k)), [0.0, -sags * 4.0 * k * (1.0 - k), 0.0]) };
        for i in 0..PARTS {
            beam(at(i), at(i + 1), 0.013, ROPE, out);
        }
    };
    for two in hands.windows(2) {
        rope(two[0], two[1], 0.10);
    }
    if !holds(t) && let Some(&last) = hands.last() {
        let foot = [last[0] + 0.32, 0.015, last[2]];
        rope(last, foot, 0.05);
        rope(foot, [last[0] + 1.0, 0.015, last[2] + 0.09 * (last[0] * 3.0).sin()], 0.0);
    }
}

fn near(a: V3, b: V3) -> f32 {
    let d = sub(a, b);
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// The camera on them: over their heads at what they see; and later, on the one who's still looking. None for the rest of the time.
pub(super) fn watching(ms: i64, him: V3) -> Option<View> {
    let t = into(ms);
    let view = |eye: V3, look: V3, fov: f32| Some(View { shoot: Shoot::Orbit, eye, look, roll: 0.0, fov, fish: 0.0 });
    let mids = STOPS + behind(6);
    if (HERE + 4.0..HERE + 13.0).contains(&t) {
        let k = (t - HERE - 4.0) / 9.0;
        // From behind them at the kerb, as far round to him as leaves them in the picture.
        let d = norm([(him[0] - mids).clamp(-2.0, 3.0), 0.0, (him[2] - RAIL).min(-20.0)]);
        let eye = [mids - 0.2 + 0.5 * k, 1.72, KERB + 0.4];
        return view(eye, add(eye, [d[0] * 10.0, -2.3, d[2] * 10.0]), 58.0);
    }
    if (GONE + 2.0..GONE + LONGER + 3.6).contains(&t) {
        let last = STOPS + behind(CLASS);
        return view([last + 1.9, 0.95, KERB + 0.45], [last - 2.2, 0.72, RAIL - 0.1], 50.0);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use pms_draw::solid::dot;

    /// Everybody goes from one end to the other without a jump; the class doesn't wait for the last one, who's a long way behind, and who has
    /// the rope again before they're out of sight.
    #[test]
    fn nobodys_left_behind_for_long() {
        let end = (FROM - TO) / PACE + WATCH;
        let mut most = 0.0f32;
        for n in 0..=CLASS {
            let mut was = one(n, 0.0);
            for i in 1..=(end * 60.0) as i32 {
                let now = one(n, i as f32 / 60.0);
                let step = was.0[0] - now.0[0];
                assert!((was.0[1] - now.0[1]).abs() < 0.03 && (RAIL - 0.01..=KERB + 0.01).contains(&now.0[1]), "{n}, {:.2} s: across at {}", i as f32 / 60.0, now.0[1]);
                assert!((-1e-3..=LATE / 60.0 + 1e-3).contains(&step), "{n}, {:.2} s: {step} m", i as f32 / 60.0);
                assert!((was.1 - now.1).abs() < 0.12, "{n}, {:.2} s: turned {} at once", i as f32 / 60.0, now.1 - was.1);
                was = now;
            }
        }
        for i in 0..(end * 10.0) as i32 {
            let t = i as f32 / 10.0;
            most = most.max(one(CLASS, t).0[0] - one(CLASS - 1, t).0[0]);
        }
        assert!((5.0..12.0).contains(&most), "the last one's {most} m behind at the most");
        assert!(holds(end - 8.0) && !holds(GONE + 3.0));
        assert!((end * 1000.0) < EVERY as f32);
    }

    /// Nobody's legs go backwards, or faster than anybody's could, whatever speed they're at.
    #[test]
    fn their_feet_keep_up_with_them() {
        for n in 0..=CLASS {
            let mut was = strides(n, 0.0);
            for i in 1..=((FROM - TO) / PACE + WATCH) as i32 * 30 {
                let now = strides(n, i as f32 / 30.0);
                assert!((-0.01..=3.2 / 30.0).contains(&(now - was)), "{n}, {:.2} s: {} strides a second", i as f32 / 30.0, (now - was) * 30.0);
                was = now;
            }
        }
        assert!((one(CLASS, CAUGHT - 0.1).2 - LATE).abs() < 1e-6 && one(CLASS, CAUGHT + 0.1).2 == PACE, "that's when they've caught up");
    }

    /// Everybody's lit as if they were as big as anybody.
    #[test]
    fn being_small_makes_nobody_darker() {
        let mut out = Vec::new();
        trip(((HERE + 5.0) * 1000.0) as i64, [0.0, 4.0, 0.0], [STOPS + 4.0, 1.7, KERB + 2.0], &|_, _| true, &mut out, &mut Vec::new());
        assert!(out.len() > 500 && out.iter().all(|f| (dot(f.n, f.n) - 1.0).abs() < 1e-3));
    }

    /// Nobody walks into the lamp they stand by.
    #[test]
    fn they_go_round_the_lamp() {
        for i in 0..=((FROM - TO) / PACE + WATCH) as i32 * 20 {
            for n in 0..=CLASS {
                let [x, z] = one(n, i as f32 / 20.0).0;
                assert!((x + 32.0).hypot(z - 54.2) > 0.42, "{n}, {:.2} s: {:.2} m from it", i as f32 / 20.0, (x + 32.0).hypot(z - 54.2));
            }
        }
    }

    /// They stand clear of what's been put on the sidewalk, and the camera's there for it.
    #[test]
    fn they_stand_in_front_of_nothing_thats_for_sale() {
        for (what, at, _) in super::super::bought::PLACES {
            let (wide, last) = (super::super::bought::size(what).0, one(CLASS, HERE + 5.0).0[0]);
            assert!(at[0] - wide > last + 0.5 || at[0] + wide < STOPS - 1.0, "{what:?}");
            for t in [HERE + 5.0, GONE + 3.0] {
                let eye = watching((t * 1000.0) as i64, [0.0, 1.0, 0.0]).expect("a camera on them").eye;
                assert!((at[0] - eye[0]).hypot(at[2] - eye[2]) > wide, "{what:?}'s in the camera's way");
            }
        }
        for t in [HERE + 5.0, HERE + 12.0, GONE + 3.0, GONE + LONGER + 2.0] {
            assert!(watching((t * 1000.0) as i64, [0.0, 1.0, 0.0]).is_some());
        }
        assert!(watching(5_000, [0.0; 3]).is_none());
    }
}
