//! The cameras he's seen by. The park's own are the game's (pms-skate's camera.rs): the home shot, locked off by his spot; the one
//! that chases him, as a skate game's does; and one that keeps him company on foot. Number One's card can hold others on him
//! besides (control.rs): a filmer's, low behind him through a fisheye; and one that goes round him.
//!
//! And what's in the way of the Sun and the sea's glint, for the lens flare (`clear`, `first_hit`).

use pms_skate::camera::{Eye, HOME};
use pms_skate::park::PARK;
use pms_skate::world::{Frame, Shot, mid};

use super::super::bumps::Sc;
use pms_draw::solid::{Cam, NEAR, V3, add, cross, dot, mul, norm, sub};

/// Which camera it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Shoot {
    Home,
    Chase,
    Filmer,
    Orbit,
}

/// A shot's camera: where it is, what it looks at, how far it's turned about that, its field of view (degrees, up and down), and
/// how much of a fisheye it's through (solid.rs's `Effect::Lens`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct View {
    pub shoot: Shoot,
    pub eye: V3,
    pub look: V3,
    pub roll: f32,
    pub fov: f32,
    pub fish: f32,
}

/// The filmer's: how far behind him, how high, how much it takes in and how far it's bent; and the one round him: how far off, how
/// high, how much it takes in, and how long once round takes.
const FILMER: (f32, f32, f32, f32) = (1.55, 0.42, 100.0, 0.42);
const ORBIT: (f32, f32, f32, f32) = (3.8, 1.3, 50.0, 24.0);

impl View {
    fn of(eye: &Eye, shoot: Shoot) -> View {
        View { shoot, eye: eye.eye, look: eye.at, roll: eye.roll, fov: eye.fov, fish: 0.0 }
    }

    /// The park's own choice at a moment of it: the home shot's, once it's settled there (and only then, so that nothing takes the
    /// picture for a plate on the way).
    pub(super) fn now(f: &Frame) -> View {
        if f.home { View::home() } else { View::of(&f.eye, if f.shot == Shot::Home { Shoot::Home } else { Shoot::Chase }) }
    }

    /// The home shot.
    pub(super) fn home() -> View {
        View::of(&HOME, Shoot::Home)
    }

    /// One of them held on him, whatever he's doing, `t` seconds into the hour.
    pub(super) fn held(f: &Frame, shoot: Shoot, t: f32) -> View {
        let him = mid(&f.people[0]);
        match shoot {
            Shoot::Home => View::home(),
            Shoot::Chase => View::of(&f.chase, shoot),
            Shoot::Filmer => {
                let (back, high, fov, fish) = FILMER;
                let d = sub(f.chase.eye, f.chase.at);
                let d = norm([d[0], 0.0, d[2] + if d[0].hypot(d[2]) < 1e-3 { -1.0 } else { 0.0 }]);
                let foot = add(him, [0.0, high - 0.85, 0.0]);
                View { shoot, eye: brought_in(him, add(foot, mul(d, back))), look: him, roll: 0.0, fov, fish }
            }
            Shoot::Orbit => {
                let (far, high, fov, once) = ORBIT;
                let a = t / once * std::f32::consts::TAU;
                View { shoot, eye: brought_in(him, add(him, [far * a.cos(), high, far * a.sin()])), look: him, roll: 0.0, fov, fish: 0.0 }
            }
        }
    }

    /// The camera on a picture of `sc`'s size.
    pub(super) fn cam(&self, sc: &Sc) -> Cam {
        let cam = sc.cam(self.eye, self.look, self.fov);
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

/// `eye`, or as far toward it from `him` as nothing's in the way; never under the ground.
pub(super) fn brought_in(him: V3, eye: V3) -> V3 {
    let eye = [eye[0], eye[1].max(0.25), eye[2]];
    let d = sub(eye, him);
    let far = dot(d, d).sqrt().max(1e-3);
    match PARK.look(him, eye) {
        Some(hit) => add(him, mul(d, ((hit.far - 0.3) / far).clamp(0.1, 1.0))),
        None => eye,
    }
}

// --- What's in the way ------------------------------------------------------------------------------------------------------------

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

/// How far along from `a` to `b` (0 to 1) the first of the park's faces is that the line between them goes through, if one is.
pub(super) fn first_hit(a: V3, b: V3) -> Option<f32> {
    super::park::PARK.first_hit(a, b)
}
