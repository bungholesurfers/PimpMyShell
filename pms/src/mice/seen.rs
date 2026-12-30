//! Which of a crowd of mice a camera sees, each built as finely as it's big on the picture.

use std::rc::Rc;

use pms_draw::solid::{Cam, Mesh, V3, add, dot, sub};

use super::Mouse;
use super::cast::{Level, built, mouse};

/// A mouse's height to its ears' tips, for how big it is on the picture.
const MOUSE_TALL: f32 = 1.17;
/// Where the mice's outline numbers start, past what they stand in and the people's.
const MICE_ID: u16 = 1000;

/// A mouse as it was built: which of them, how finely, how it was, and its faces.
pub(crate) type Built = (usize, Level, Mouse, Rc<Mesh>);

/// Where the middle of one is.
pub(crate) fn middle(m: &Mouse) -> V3 {
    add(m.pose.at, [0.0, 0.55 * m.pose.scale.max(0.05), 0.0])
}

/// The mice the camera sees, each with where its middle is: no finer than its detail, nor than the low level on a set or the processor; taken
/// from `kept` where it was built before, as it is now, at that level.
pub(crate) fn seen(all: &[Mouse], cam: &Cam, small: bool, gpu: bool, kept: &mut Vec<Built>) -> Vec<(V3, Rc<Mesh>)> {
    let (eye, r, u, f, big_f) = cam.basis();
    let (rw, rh) = cam.size();
    let mut out = Vec::new();
    let mut used: Vec<Built> = Vec::new();
    for (i, m) in all.iter().enumerate() {
        let s = m.pose.scale.max(0.05);
        let mid = middle(m);
        let to = sub(mid, eye);
        let d = dot(to, f);
        if d < 0.3 {
            continue;
        }
        let (x, y, rad) = (dot(to, r) * big_f / d, dot(to, u) * big_f / d, 0.9 * s * big_f / d);
        if x.abs() - rad > rw / 2.0 || y.abs() - rad > rh / 2.0 {
            continue;
        }
        let tall = MOUSE_TALL * s * big_f / d / 2.0;
        let mut level = Level::of(m.detail).max(Level::for_height(tall));
        if small || !gpu {
            level = level.max(Level::Low);
        }
        let faces = match kept.iter().find(|(k, l, was, _)| *k == i && *l == level && was == m) {
            Some((.., faces)) => faces.clone(),
            None => {
                let mut faces = if level == Level::of(m.detail) { mouse(m) } else { built(m, level, true) };
                let id = MICE_ID.saturating_add(i as u16);
                for face in &mut faces {
                    face.id = id;
                }
                Rc::new(faces)
            }
        };
        used.push((i, level, m.clone(), faces.clone()));
        out.push((mid, faces));
    }
    // What's kept: these, and those built for another TV that are still as they were.
    kept.retain(|(k, l, was, _)| all.get(*k) == Some(was) && !used.iter().any(|(uk, ul, ..)| uk == k && ul == l));
    kept.append(&mut used);
    out
}
