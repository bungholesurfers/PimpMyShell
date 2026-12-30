//! The crab out for a walk: every pose he's in on the taskbar (the TAP's crab.rs), side by side in one picture. He's Scout's "Red Crab"
//! (public domain, from Openclipart: art/openclipart-192996), taken apart into his legs, arms, claws and eyes, and put back together
//! with each of them turned where it joins him.

use resvg::tiny_skia;

use crate::art::smooth_png;

/// The picture's file, beside the ones in PTV's cards.
pub const FILE: &str = "crab-walk.png";
/// One pose's size in the picture: three times what it's shown at, so that it's sharp on any display.
pub const POSE: (u32, u32) = (108, 72);

/// How he's holding himself: his six legs' turns (the left ones from the front back, then the right ones), his arms' and his claws'
/// (left, right), in degrees, outwards being more; how far up he is; where he's looking, in his own units, from straight ahead.
#[derive(Clone, Copy, Default)]
struct Pose {
    legs: [f32; 6],
    arms: [f32; 2],
    claws: [f32; 2],
    up: f32,
    looks: (f32, f32),
    eyes: Eyes,
    /// Asleep: how far along his snoring is, 1 or 2.
    snores: u8,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Eyes {
    #[default]
    Open,
    Shut,
    /// Wide open, and his mouth with them.
    Startled,
}

/// Where each of him turns, in his picture's units: his legs (as `Pose::legs` has them), his shoulders, his wrists.
const HIPS: [(f32, f32); 6] = [(292.0, 384.0), (254.0, 372.0), (215.0, 352.0), (500.0, 388.0), (534.0, 368.0), (563.0, 338.0)];
const SHOULDERS: [(f32, f32); 2] = [(240.0, 240.0), (525.0, 234.0)];
const WRISTS: [(f32, f32); 2] = [(150.0, 200.0), (622.0, 190.0)];
/// His eyes' middles, and his pupils' where the picture has them.
const EYES: [(f32, f32); 2] = [(303.0, 75.0), (463.0, 76.0)];
const PUPILS: [(f32, f32); 2] = [(310.0, 70.0), (470.0, 70.0)];
/// The part of his picture that's shown, 3 by 2, with room round him for his claws.
const VIEW: (f32, f32, f32, f32) = (-15.0, -26.0, 780.0, 520.0);

/// His parts, by their place in the drawing.
const BODY: usize = 1;
const LEGS: [usize; 6] = [5, 6, 7, 2, 3, 4];
const ARMS: [usize; 2] = [8, 9];
const CLAWS: [usize; 2] = [10, 11];
const STALKS: [usize; 2] = [13, 12];
const RIMS: [usize; 2] = [14, 15];
const WHITES: [usize; 2] = [16, 17];
const BLACKS: [usize; 2] = [18, 19];
const GLINTS: [usize; 2] = [20, 21];
const SMILE: [usize; 2] = [22, 23];
const PARTS: usize = 24;

/// Every pose, in the order the TAP has them (`crab::Pose`).
fn poses() -> Vec<Pose> {
    let mut all = Vec::new();
    // Four steps going left, and four going right: he's a crab, so it's all sideways. Each leg a third of a step behind the one in
    // front of it, one side the other way round from the other, and up on his toes twice a step.
    for looks in [(-24.0, 6.0), (18.0, 6.0)] {
        for step in 0..4 {
            let phase = step as f32 / 4.0;
            let swing = |leg: usize| 17.0 * (std::f32::consts::TAU * (phase + (leg % 3) as f32 / 3.0 + if leg < 3 { 0.0 } else { 0.5 })).sin();
            let sways = 5.0 * (std::f32::consts::TAU * phase).sin();
            all.push(Pose { legs: std::array::from_fn(swing), arms: [sways, -sways], claws: [0.0; 2], up: if step % 2 == 0 { 0.0 } else { 9.0 }, looks, ..Pose::default() });
        }
    }
    let sits = Pose { legs: [-8.0, -4.0, 6.0, -8.0, -4.0, 6.0], arms: [-6.0, -6.0], up: -6.0, looks: (4.0, 4.0), ..Pose::default() };
    all.push(sits);
    all.push(Pose { eyes: Eyes::Shut, ..sits });
    all.push(Pose { looks: (-26.0, 8.0), ..sits });
    all.push(Pose { looks: (22.0, 8.0), ..sits });
    // His claws, out and in: clack, clack.
    all.push(Pose { claws: [15.0, 15.0], arms: [-6.0, -6.0], ..sits });
    all.push(Pose { claws: [-22.0, -22.0], arms: [-2.0, -2.0], ..sits });
    // On something hot: up on his toes, his claws up.
    all.push(Pose { legs: [10.0, 14.0, 16.0, 10.0, 14.0, 16.0], arms: [-6.0, -6.0], claws: [12.0, 12.0], up: 8.0, eyes: Eyes::Startled, ..Pose::default() });
    // Asleep, his claws down.
    for snores in [1, 2] {
        all.push(Pose { arms: [40.0, 40.0], claws: [-34.0, -34.0], eyes: Eyes::Shut, snores, ..sits });
    }
    all
}

/// How many there are.
#[cfg(test)]
const POSES: u32 = 17;

/// His parts, as the drawing has them, in its order.
fn parts(svg: &str) -> Result<Vec<&str>, String> {
    let drawn = svg.find("<g").map(|at| &svg[at..]).ok_or("the crab's drawing has no group")?;
    let mut parts = Vec::new();
    let mut rest = drawn;
    while let Some(at) = rest.find("<path") {
        let end = rest[at..].find("/>").ok_or("a path of the crab's doesn't end")? + 2;
        parts.push(&rest[at..at + end]);
        rest = &rest[at + end..];
    }
    if parts.len() != PARTS { Err(format!("the crab's drawing has {} paths, not the {PARTS} it's taken apart by", parts.len())) } else { Ok(parts) }
}

/// He in `pose`, as an SVG.
fn drawn(parts: &[&str], pose: &Pose) -> String {
    let turned = |inside: String, by: f32, (x, y): (f32, f32)| format!(r#"<g transform="rotate({by} {x} {y})">{inside}</g>"#);
    let mut s = String::new();
    // Outwards is clockwise on his right, and the other way on his left.
    for (i, leg) in LEGS.into_iter().enumerate() {
        let out = if i < 3 { 1.0 } else { -1.0 };
        // His feet stay on the ground as the rest of him goes up and down.
        s += &turned(parts[leg].to_string(), pose.legs[i] * out, HIPS[i]);
    }
    s += &format!(r#"<g transform="translate(0 {})">"#, -pose.up);
    for i in 0..2 {
        let out = if i == 0 { -1.0 } else { 1.0 };
        let claw = turned(parts[CLAWS[i]].to_string(), pose.claws[i] * out, WRISTS[i]);
        s += &turned(format!("{}{claw}", parts[ARMS[i]]), pose.arms[i] * out, SHOULDERS[i]);
    }
    s += parts[BODY];
    for i in 0..2 {
        let (x, y) = EYES[i];
        s += parts[STALKS[i]];
        s += parts[RIMS[i]];
        if pose.eyes == Eyes::Shut {
            s += &format!(r##"<ellipse cx="{x}" cy="{y}" rx="54" ry="52" fill="#ff0000"/><path d="M{} {} Q{x} {} {} {}" fill="none" stroke="#000" stroke-width="13" stroke-linecap="round"/>"##, x - 42.0, y + 8.0, y + 42.0, x + 42.0, y + 8.0);
            continue;
        }
        s += parts[WHITES[i]];
        let (px, py) = PUPILS[i];
        let (dx, dy) = (x - px + pose.looks.0, y - py + pose.looks.1);
        let size = if pose.eyes == Eyes::Startled { 0.55 } else { 1.0 };
        s += &format!(r#"<g transform="translate({dx} {dy}) translate({px} {py}) scale({size}) translate({} {})">{}{}</g>"#, -px, -py, parts[BLACKS[i]], parts[GLINTS[i]]);
    }
    if pose.eyes == Eyes::Startled {
        s += r##"<ellipse cx="385" cy="295" rx="30" ry="36" fill="#000"/>"##;
    } else {
        s += parts[SMILE[0]];
        // Thicker than it's drawn: at the size he is on the taskbar, it'd be gone.
        s += &parts[SMILE[1]].replace(r#"stroke-width="8.0""#, r#"stroke-width="14""#);
    }
    s += "</g>";
    // White with a dark edge, for either of Windows' modes.
    let z = |x: f32, y: f32, side: f32| {
        let d = format!("M{x} {y} h{side} l{} {side} h{side}", -side);
        format!(r##"<path d="{d}" fill="none" stroke="#1c1c28" stroke-width="34" stroke-linecap="round" stroke-linejoin="round"/><path d="{d}" fill="none" stroke="#fff" stroke-width="17" stroke-linecap="round" stroke-linejoin="round"/>"##)
    };
    match pose.snores {
        1 => s += &z(590.0, 96.0, 50.0),
        2 => s += &format!("{}{}", z(590.0, 96.0, 50.0), z(664.0, 6.0, 66.0)),
        _ => {}
    }
    let (x, y, w, h) = VIEW;
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{x} {y} {w} {h}" width="{w}" height="{h}" fill="none" stroke="none" stroke-linecap="square" stroke-miterlimit="10">{s}</svg>"#)
}

/// Every pose of his, side by side: the picture the TAP shows him from.
pub fn sheet(crab: &str) -> Result<Vec<u8>, String> {
    let parts = parts(crab)?;
    let (w, h) = POSE;
    let poses = poses();
    let mut out = tiny_skia::Pixmap::new(w * poses.len() as u32, h).ok_or("no pixmap")?;
    for (i, pose) in poses.iter().enumerate() {
        let one = tiny_skia::Pixmap::decode_png(&smooth_png(&drawn(&parts, pose), w, h)?).map_err(|e| e.to_string())?;
        out.draw_pixmap((i as u32 * w) as i32, 0, one.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    }
    out.encode_png().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crab() -> String {
        crate::art::crab(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()).unwrap()
    }

    /// Every pose is there, each one its own, all of him in its place and none of him over the edge into the next.
    #[test]
    fn every_pose_of_the_crabs_is_another_and_fits_its_place() {
        assert_eq!(poses().len(), POSES as usize);
        let sheet = tiny_skia::Pixmap::decode_png(&sheet(&crab()).unwrap()).unwrap();
        let (w, h) = POSE;
        assert_eq!((sheet.width(), sheet.height()), (w * POSES, h));
        let at = |pose: u32, x: u32, y: u32| sheet.pixel(pose * w + x, y).unwrap();
        for pose in 0..POSES {
            for y in 0..h {
                assert_eq!((at(pose, 0, y).alpha(), at(pose, w - 1, y).alpha()), (0, 0), "pose {pose} reaches the side at {y}");
            }
            for x in 0..w {
                assert_eq!(at(pose, x, 0).alpha(), 0, "pose {pose} reaches the top at {x}");
            }
            let red = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| at(pose, x, y).red() > 200 && at(pose, x, y).green() < 60).count();
            assert!(red > (w * h / 5) as usize, "pose {pose} has {red} red pixels");
            for other in 0..pose {
                assert!((0..h).any(|y| (0..w).any(|x| at(pose, x, y) != at(other, x, y))), "poses {pose} and {other} are the same");
            }
        }
    }

    /// Draws his picture into the source, and nothing else of the art.
    #[test]
    #[ignore = "writes assets/toast"]
    fn draw_him_again() {
        std::fs::write(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("assets/toast").join(FILE), sheet(&crab()).unwrap()).unwrap();
    }

    /// The picture that ships is the one this draws.
    #[test]
    fn the_crab_that_ships_is_the_one_drawn_here() {
        let shipped = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("assets/toast").join(FILE)).unwrap();
        let (a, b) = (tiny_skia::Pixmap::decode_png(&shipped).unwrap(), tiny_skia::Pixmap::decode_png(&sheet(&crab()).unwrap()).unwrap());
        assert_eq!(a.data(), b.data());
    }
}
