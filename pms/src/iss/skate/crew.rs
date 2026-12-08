//! The crew: other astronauts skating the park while he's at his spot, each in a suit of another colour, at a skate game's
//! speeds and Earth's gravity as he skates (park.rs's `FALL`). Two take turns on the vert, a run each, the other waiting on the
//! far deck; one rides the mini ramp. A run's dealt by a hash of its number (never a random number), so that every set and the
//! card agree and no run's the same as the one before: dropped in off a deck, a wall or three or five, each out over the
//! coping in an air of its own (a grab, the nose held, a 540 tucked, a method), each air not the one before, and out onto the
//! deck again in an air, turned round on the back wheels to face the pipe, and a rest till the next.
//!
//! A run is pieces (park.rs's `drop_in`, `hit`, `air_out`), each a way through the pipe and his keys over it (moves.rs's poses),
//! worked out once; each ends as the next begins, half a turn round the pipe's middle, so that each is put in its own turn of it.
//! Everything's a pure function of the hour's clock (mod.rs's `Shot::t`): a run's as long as a whole number of them in an hour,
//! so that the hour going round is a run beginning like any other.

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::LazyLock;

use super::super::solid::{Mesh, Rgb, V3};
use super::moves::{self, BACK, Clip, Ease, Kind, Stance, Take, about, crouch, reach, ride, squat, touch, tuck};
use super::park::{self, Drop, MINI, MINI_AT, Out, Pipe, VERT, VERT_AT, Wall, Way};
use super::rig::{DECK, HALF_WIDE, Pose, Rig, TIP, Xf, ch::*, put};

/// The airs a wall can have, and how many half turns each is round.
const AIRS: [(Air, f32); 4] = [(Air::Grab, 1.0), (Air::Lien, -1.0), (Air::Tucked, 3.0), (Air::Method, -1.0)];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Air {
    /// The tail grabbed with the back hand, the other arm up.
    Grab,
    /// The nose held with the front hand, the back leg kicked out.
    Lien,
    /// Tucked tight and spun.
    Tucked,
    /// The board pulled up behind him by its heel edge, arched.
    Method,
}

/// A pipe's crew: what it is and where (its middle, and the line along it they ride, from its middle across), how fast they
/// leave its lip for its two sizes of air and for the air out to the deck, how long a run is (a whole number of them in an
/// hour), and how many walls a run can have.
struct Crew {
    pipe: Pipe,
    at: V3,
    lane: f32,
    lips: [f32; 2],
    out: f32,
    run: f32,
    walls: [usize; 3],
    /// Who's on it: each one's suit and board, and which deck's theirs (0, its right; 1, its left).
    who: &'static [(Rgb, Rgb, usize)],
}

const VERT_CREW: Crew = Crew { pipe: VERT, at: VERT_AT, lane: 2.6, lips: [4.6, 5.7], out: 3.4, run: 18.0, walls: [1, 3, 3], who: &[([236, 122, 44], [40, 170, 170], 0), ([44, 176, 176], [236, 122, 44], 1)] };
const MINI_CREW: Crew = Crew { pipe: MINI, at: MINI_AT, lane: 0.6, lips: [2.4, 3.1], out: 2.2, run: 15.0, walls: [1, 3, 5], who: &[([156, 92, 214], [246, 210, 46], 0)] };

/// A pipe's pieces: the drop in (and how fast he's going at its end); a wall from each speed he can come to it at (off the drop,
/// off each size of air) for each size of air, and each air; and the air out from each speed.
struct Kit {
    drop: Clip,
    hits: Vec<Clip>,
    outs: Vec<Clip>,
}

/// The ways the pieces ride, worked out once: they're `'static`, as a move's way is.
struct Ways {
    drop: (Way, Drop, f32),
    hits: Vec<(Way, Wall)>,
    outs: Vec<(Way, Out)>,
}

fn ways(c: &Crew) -> Ways {
    let drop = park::drop_in(&c.pipe);
    let starts = [drop.2, park::foot_speed(&c.pipe, c.lips[0]), park::foot_speed(&c.pipe, c.lips[1])];
    let hits = starts.iter().flat_map(|u| c.lips.map(|lip| park::hit(&c.pipe, *u, lip))).collect();
    let outs = starts.iter().map(|u| park::air_out(&c.pipe, *u, c.out)).collect();
    Ways { drop, hits, outs }
}

static VERT_WAYS: LazyLock<Ways> = LazyLock::new(|| ways(&VERT_CREW));
static MINI_WAYS: LazyLock<Ways> = LazyLock::new(|| ways(&MINI_CREW));
static VERT_KIT: LazyLock<Kit> = LazyLock::new(|| kit(&VERT_WAYS));
static MINI_KIT: LazyLock<Kit> = LazyLock::new(|| kit(&MINI_WAYS));

/// Where each piece begins and ends: low, the back foot over its bolts, looking the way he's going.
fn low() -> Pose {
    crouch().with(&[(HIP_Y, 0.62), (CHEST_PITCH, 0.45), (HEAD_LOOK, -0.8), (HEAD_NOD, -0.2)]).arms(0.1, 0.6, 0.45).on(0, BACK)
}

/// `p`, turned `k` half turns round his own way.
fn turned(p: Pose, k: f32) -> Pose {
    p.plus(&[(ROOT_YAW, k * PI)])
}

/// An air's pose, `k` half turns round.
fn air(which: Air, k: f32) -> Pose {
    let tail = [-0.12, DECK - 0.02, -HALF_WIDE];
    let nose = [TIP.0 - 0.06, TIP.1, 0.0];
    let heel = [0.05, DECK - 0.02, HALF_WIDE];
    let p = match which {
        Air::Grab => tuck(0.4).with(&[(HIP_Y, 0.8), (CHEST_PITCH, 0.95), (CHEST_ROLL, 0.25), (HEAD_NOD, -0.5), (KNEES, 1.2)]).arm(0, 0.9, 0.2, 0.5).grab(0, 1.0, tail).arm(1, -0.3, 2.1, 0.2),
        Air::Lien => tuck(0.36).with(&[(HIP_Y, 0.82), (CHEST_PITCH, 0.8), (CHEST_ROLL, -0.2), (HEAD_NOD, -0.4), (KNEES, 0.9)]).arm(1, 1.1, 0.3, 0.4).grab(1, 1.0, nose).arm(0, -0.6, 1.8, 0.3),
        Air::Tucked => tuck(0.42).with(&[(HIP_Y, 0.76), (CHEST_PITCH, 0.7), (HEAD_NOD, -0.3), (KNEES, 1.3)]).arms(0.6, 0.35, 1.9),
        Air::Method => tuck(0.46).with(&[(HIP_Y, 0.84), (CHEST_PITCH, 0.3), (HIP_PITCH, -0.25), (HEAD_NOD, 0.1), (KNEES, 1.35), (B_ROLL, 0.7)]).arm(1, -0.4, 0.5, 0.6).grab(1, 1.0, heel).arm(0, 0.4, 2.3, 0.2),
    };
    turned(p, k)
}

fn kit(w: &'static Ways) -> Kit {
    let going = |p: Pose| p.with(&[(HEAD_LOOK, -0.8)]);
    let (way, m, _) = &w.drop;
    let drop = Take::new("crew-drop", Kind::Line, Stance::OnBoard, Stance::OnBoard)
        .key(0.0, Ease::Lin, ride())
        .key(m.tip - 0.25, Ease::InOut, going(ride()).with(&[(CHEST_PITCH, 0.3), (HIP_Y, 0.74)]).arms(0.2, 0.7, 0.4))
        .key(m.tip + 0.12, Ease::InOut, going(crouch()).with(&[(CHEST_PITCH, 0.85), (HIP_Y, 0.6)]).on(0, BACK).arms(0.6, 0.9, 0.4))
        .key(m.down + 0.2, Ease::InOut, low().with(&[(CHEST_PITCH, 0.6)]))
        .key(m.flat, Ease::InOut, low())
        .way(way)
        .lasting(way.len());
    let hits = w
        .hits
        .iter()
        .flat_map(|(way, wl)| AIRS.iter().map(move |(which, k)| (way, wl, *which, *k)))
        .map(|(way, wl, which, k)| {
            let hang = wl.back_in - wl.lip;
            Take::new("crew-wall", Kind::Line, Stance::OnBoard, Stance::OnBoard)
                .key(0.0, Ease::Lin, low())
                .key(wl.up * 0.5, Ease::InOut, going(ride()).with(&[(HIP_Y, 0.8), (CHEST_PITCH, 0.2)]).arms(0.2, 0.5, 0.4))
                .key(wl.up + 0.04, Ease::InOut, low())
                .key(wl.lip - 0.1, Ease::Out, going(ride()).with(&[(HIP_Y, 0.82), (CHEST_PITCH, 0.15)]).arms(0.4, 1.1, 0.4))
                .key(wl.lip + hang * 0.14, Ease::Out, turned(tuck(0.3).with(&[(HIP_Y, 0.82)]).arms(0.3, 1.2, 0.5), k * 0.12))
                .key(wl.lip + hang * 0.42, Ease::InOut, air(which, k * 0.45))
                .key(wl.lip + hang * 0.7, Ease::Flow, air(which, k * 0.8))
                .key(wl.back_in - hang * 0.1, Ease::InOut, turned(reach().with(&[(HEAD_NOD, -0.3)]), k))
                .key(wl.back_in, Ease::In, turned(touch(), k))
                .key(wl.back_in + (wl.flat - wl.back_in) * 0.3, Ease::Out, turned(squat().with(&[(HIP_Y, 0.5)]), k))
                .key(wl.flat, Ease::InOut, turned(low(), k))
                .way(way)
                .lasting(way.len())
        })
        .collect();
    let outs = w
        .outs
        .iter()
        .map(|(way, m)| {
            let on_back = |p: Pose| about(p, -super::rig::AXLE, 0.0);
            Take::new("crew-out", Kind::Line, Stance::OnBoard, Stance::OnBoard)
                .key(0.0, Ease::Lin, low())
                .key(m.up * 0.5, Ease::InOut, going(ride()).with(&[(HIP_Y, 0.8)]).arms(0.2, 0.5, 0.4))
                .key(m.up + 0.04, Ease::InOut, low())
                .key(m.lip, Ease::Out, going(ride()).with(&[(HIP_Y, 0.82)]).arms(0.5, 1.3, 0.4))
                .key((m.lip + m.deck) / 2.0, Ease::InOut, going(tuck(0.2)).arms(0.3, 1.4, 0.4))
                .key(m.deck - 0.08, Ease::InOut, going(reach()))
                .key(m.deck, Ease::In, going(touch()))
                .key(m.deck + 0.12, Ease::Out, going(squat()))
                .key(m.stop - 0.1, Ease::InOut, going(ride()).with(&[(HIP_Y, 0.7), (CHEST_PITCH, 0.3)]))
                // Round on his back wheels, nose up, to face the pipe.
                .key(m.stop + 0.25, Ease::InOut, on_back(ride()).with(&[(B_PITCH, 0.32), (HIP_Y, 0.74), (ROOT_YAW, FRAC_PI_2), (CHEST_YAW, 0.3)]).arms(0.3, 0.9, 0.4))
                .key(m.stop + 0.55, Ease::InOut, on_back(ride()).with(&[(B_PITCH, 0.12), (ROOT_YAW, PI)]))
                .key(m.turned, Ease::Out, turned(ride(), 1.0))
                .way(way)
                .lasting(way.len())
        })
        .collect();
    Kit { drop, hits, outs }
}

/// A hash of the run, for dealing it.
fn deal(c: &Crew, n: i64, k: i64) -> u32 {
    super::super::hash(&[n, k, c.pipe.r.to_bits() as i64, 71])
}

/// What a crew member's doing: a piece of a run, so far into it; or resting on their deck, so far into a rest so long.
enum Doing {
    Piece(&'static Clip, f32),
    Rest(f32, f32),
}

/// How far across the pipe from its usual line run `n` is ridden, dealt (a run's never quite where the last one was): up to a
/// twentieth of the pipe's width either way.
fn across(c: &Crew, n: i64) -> f32 {
    let hour = n.rem_euclid((3600.0 / c.run).round() as i64);
    ((deal(c, hour, 77) % 1000) as f32 / 1000.0 - 0.5) * 0.1 * c.pipe.wide
}

/// Run `n`'s pieces (each its clip, and how many half turns round the pipe it's put), after a moment's wait before it.
fn run(c: &Crew, kit: &'static Kit, n: i64) -> (f32, Vec<(&'static Clip, usize)>) {
    let hour = n.rem_euclid((3600.0 / c.run).round() as i64);
    let wait = 0.4 + 1.2 * (deal(c, hour, 1) % 1000) as f32 / 1000.0;
    let walls = c.walls[(deal(c, hour, 2) % 3) as usize];
    let mut pieces = vec![(&kit.drop, 0)];
    let (mut from, mut last) = (0usize, (deal(c, hour, 3) % 4) as usize);
    for i in 0..walls {
        let size = (deal(c, hour, 10 + i as i64) % 2) as usize;
        let which = (last + 1 + (deal(c, hour, 20 + i as i64) % 3) as usize) % 4;
        pieces.push((&kit.hits[(from * 2 + size) * AIRS.len() + which], i));
        (from, last) = (1 + size, which);
    }
    pieces.push((&kit.outs[from], walls));
    (wait, pieces)
}

/// A crew member at `t` (seconds into the hour): what they're doing, and the space it's in (the pipe's, turned as the piece is).
/// `me` is which of the pipe's crew. Each takes the runs that are theirs in turn (`n` round the crew); between, they rest on
/// their deck, where an air out leaves them and a drop in begins.
fn moment(c: &Crew, kit: &'static Kit, me: usize, t: f32) -> (Doing, Xf) {
    let deck = c.who[me].2;
    let many = c.who.len() as i64;
    let n = (t / c.run).floor() as i64;
    let space = |half_turns: usize, off: f32| Xf::at(c.at).then(Xf::at([0.0, 0.0, c.lane + off])).then(Xf::ry(PI * ((half_turns + deck) % 2) as f32));
    // Resting on the deck between two runs, they drift over from where the one left them to where the next drops in.
    let rest_at = |from: i64, to: i64, u: f32| {
        let u = u.clamp(0.0, 1.0);
        let off = across(c, from) + (across(c, to) - across(c, from)) * u * u * (3.0 - 2.0 * u);
        space(1, off).then(Xf::at([-park::deck_spot(&c.pipe), c.pipe.high(), 0.0]))
    };
    // Their runs: the last that's begun (this one, if it's theirs), and the next.
    let last = n - (n - me as i64).rem_euclid(many);
    let next = last + many;
    let (wait, pieces) = run(c, kit, last);
    let mut at = t - last as f32 * c.run - wait;
    if at >= 0.0 {
        for (clip, turns) in &pieces {
            if at < clip.len {
                return (Doing::Piece(clip, at), space(*turns, across(c, last)));
            }
            at -= clip.len;
        }
        // Done: resting till their next run's drop.
        let ends = last as f32 * c.run + wait + pieces.iter().map(|(p, _)| p.len).sum::<f32>();
        let begins = next as f32 * c.run + run(c, kit, next).0;
        return (Doing::Rest(t - ends, begins - ends), rest_at(last, next, (t - ends) / (begins - ends)));
    }
    // Before their run's drop: resting since the one before ended.
    let before = last - many;
    let (w, p) = run(c, kit, before);
    let ends = before as f32 * c.run + w + p.iter().map(|(p, _)| p.len).sum::<f32>();
    let begins = last as f32 * c.run + wait;
    (Doing::Rest(t - ends, begins - ends), rest_at(before, last, (t - ends) / (begins - ends)))
}

/// The pose of what they're doing.
fn posed(doing: &Doing) -> (Pose, bool) {
    match doing {
        Doing::Piece(clip, at) => (clip.pose(*at), false),
        Doing::Rest(at, long) => (moves::rest(long.max(0.3)).pose(at.clamp(0.0, long.max(0.3))), true),
    }
}

/// The crew at `t` (seconds into the hour), onto `out`: each of them and their board, and their shadow on a pipe's flat. Only
/// a pipe's crew that `seen` says the camera can see something of (a ball about the pipe's middle).
pub(super) fn crew(t: f32, seen: &dyn Fn(V3, f32) -> bool, out: &mut Mesh) {
    for (c, kit) in [(&VERT_CREW, &*VERT_KIT), (&MINI_CREW, &*MINI_KIT)] {
        if !seen([c.at[0], c.pipe.high() * 0.5, c.at[2]], c.pipe.wide * 0.5 + c.pipe.flat * 0.5 + c.pipe.r + c.pipe.deck + 2.0) {
            continue;
        }
        for (me, (suit, under, _)) in c.who.iter().enumerate() {
            let (doing, xf) = moment(c, kit, me, t);
            let (pose, resting) = posed(&doing);
            let rig = Rig::of(&pose);
            let mut him: Mesh = Vec::new();
            rig.body_in(&mut him, *suit, *under);
            put(&him, &xf, out);
            if pose.0[ROOT_Y] < 0.05 && !resting {
                let hips = xf.pt(rig.pelvis.t);
                park::shadow(hips[0], hips[2], 0.5, 0.36, park::PIPE_FLAT + 0.006, out);
            }
        }
    }
}

/// How much whoever's watching the vert cheers at `t`: all of it as a wall's air comes back in and down it, and a little after;
/// none otherwise (street.rs's watchers raise their arms with it).
pub(super) fn cheer(t: f32) -> f32 {
    let c = &VERT_CREW;
    (0..c.who.len())
        .map(|me| match moment(c, &VERT_KIT, me, t).0 {
            Doing::Piece(clip, at) if clip.name == "crew-wall" => super::moves::within(at, clip.len - 1.0, clip.len + 0.6, 0.25),
            _ => 0.0,
        })
        .fold(0.0, f32::max)
}

/// Where each of the crew's hips are at `t`: for the tests that no two bodies in the park ever meet but as dealt.
#[cfg(test)]
pub(super) fn hips(t: f32) -> Vec<V3> {
    let mut all = Vec::new();
    for (c, kit) in [(&VERT_CREW, &*VERT_KIT), (&MINI_CREW, &*MINI_KIT)] {
        for me in 0..c.who.len() {
            let (doing, xf) = moment(c, kit, me, t);
            all.push(xf.pt(Rig::of(&posed(&doing).0).pelvis.t));
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(c: &Crew, kit: &'static Kit, me: usize, t: f32) -> (Rig, Xf) {
        let (doing, xf) = moment(c, kit, me, t);
        (Rig::of(&posed(&doing).0), xf)
    }

    /// Every twentieth of a second of an hour's first few runs and its turn: the crew's feet are on their boards while they ride,
    /// nobody's under the pipe or flies through its walls, and nothing of them jumps from one moment to the next.
    #[test]
    fn the_crew_ride_their_pipes_and_nothing_jumps() {
        for (c, kit) in [(&VERT_CREW, &*VERT_KIT), (&MINI_CREW, &*MINI_KIT)] {
            for me in 0..c.who.len() {
                for i in (0..(c.run * 6.0 * 20.0) as i64).chain((3600 * 20 - 200)..(3600 * 20 + 200)) {
                    let t = (i as f32 / 20.0).rem_euclid(3600.0);
                    let (rig, xf) = world(c, kit, me, t);
                    for (.., sole) in &rig.legs {
                        let s = xf.pt(*sole);
                        assert!(s[1] > -0.03, "{}: a boot under the ground at {t}: {s:?}", me);
                    }
                    let hips = xf.pt(rig.pelvis.t);
                    // Nowhere in a wall: inside the pipe's space, the hips are over its surface.
                    let local = [hips[0] - c.at[0], hips[1], hips[2] - c.at[2]];
                    let across = local[0].abs() - c.pipe.flat / 2.0;
                    if across > 0.0 && across < c.pipe.r * 0.95 {
                        let floor = c.pipe.r - (c.pipe.r * c.pipe.r - across * across).max(0.0).sqrt();
                        assert!(hips[1] > floor + 0.2, "{me} at {t}: hips {hips:?} under the wall's {floor}");
                    }
                    // A twentieth before (across the hour's turn too), nothing's more than a metre from where it was.
                    let (before, xf0) = world(c, kit, me, ((i - 1) as f32 / 20.0).rem_euclid(3600.0));
                    let w = xf0.pt(before.pelvis.t);
                    let d = ((hips[0] - w[0]).powi(2) + (hips[1] - w[1]).powi(2) + (hips[2] - w[2]).powi(2)).sqrt();
                    assert!(d < 1.0, "{me} at {t}: hips moved {d} m in a twentieth");
                }
            }
        }
    }
}
