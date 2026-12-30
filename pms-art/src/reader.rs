//! The meter reader that H$N sells, out on his round: every pose he's in on the taskbar (the TAP's crab.rs), side by side in one picture, in
//! the places the crab's are in his. He's a rat in a white hard hat and an orange vest, with a clipboard and a torch: drawn here.

use resvg::tiny_skia;

use crate::art::smooth_png;
use crate::crab::POSE;

/// The picture's file, beside the ones in PTV's cards.
pub const FILE: &str = "reader-walk.png";

const FUR: &str = "#a79c93";
const FUR_DARK: &str = "#7d736c";
const PINK: &str = "#f0a6a4";
const VEST: &str = "#ff7a1a";
const BAND: &str = "#eef2f6";
const TROUSERS: &str = "#33405c";
const INK: &str = "#1c1c28";
const HAT: &str = "#ffffff";
const HAT_DARK: &str = "#c9ced8";

/// What he's at.
#[derive(Clone, Copy, PartialEq, Default)]
enum At {
    #[default]
    Nothing,
    /// His torch up, at whatever's over him.
    Shining,
    /// Writing, his pen here or there.
    Writing(f32),
    /// His hat off to somebody.
    Greeting,
}

#[derive(Clone, Copy, Default)]
struct Pose {
    /// Which way he's going: -1 to the left, 1 to the right, 0 to us.
    way: f32,
    /// How far apart his feet are, one before the other, and how far up that has him.
    stride: f32,
    up: f32,
    /// Where he's looking, facing us.
    looks: f32,
    blinks: bool,
    at: At,
}

/// Every pose, in the order the TAP has them (`crab::Pose`).
fn poses() -> Vec<Pose> {
    let mut all = Vec::new();
    for way in [-1.0f32, 1.0] {
        for (stride, up) in [(7.0, 0.0), (1.5, 1.6), (-7.0, 0.0), (-1.5, 1.6)] {
            all.push(Pose { way, stride, up, ..Pose::default() });
        }
    }
    all.push(Pose::default());
    all.push(Pose { blinks: true, ..Pose::default() });
    all.push(Pose { looks: -2.6, ..Pose::default() });
    all.push(Pose { looks: 2.6, ..Pose::default() });
    all.push(Pose { at: At::Shining, ..Pose::default() });
    all.push(Pose { at: At::Writing(-1.0), ..Pose::default() });
    all.push(Pose { at: At::Greeting, ..Pose::default() });
    all.push(Pose { at: At::Writing(0.4), ..Pose::default() });
    all.push(Pose { at: At::Writing(2.2), up: 0.5, ..Pose::default() });
    all
}

fn line(from: (f32, f32), to: (f32, f32), c: &str, wide: f32) -> String {
    format!(r#"<path d="M{} {} L{} {}" stroke="{c}" stroke-width="{wide}" stroke-linecap="round"/>"#, from.0, from.1, to.0, to.1)
}

/// An arm from `from` by the elbow to its paw.
fn arm(from: (f32, f32), elbow: (f32, f32), paw: (f32, f32)) -> String {
    format!(r#"<path d="M{} {} Q{} {} {} {}" stroke="{FUR_DARK}" stroke-width="5" stroke-linecap="round"/><circle cx="{}" cy="{}" r="3.1" fill="{PINK}"/>"#, from.0, from.1, elbow.0, elbow.1, paw.0, paw.1, paw.0, paw.1)
}

/// His hat, its brim's middle at (`x`, `y`), tipped by `turn` degrees; `way`, which way its peak is.
fn hat(x: f32, y: f32, turn: f32, way: f32) -> String {
    let peak = way * 4.0;
    format!(
        r#"<g transform="translate({x} {y}) rotate({turn})"><path d="M-14 0 C-14 -17 14 -17 14 0 Z" fill="{HAT}" stroke="{INK}" stroke-width="1.6"/><path d="M-3 -12.4 C-2.6 -14.4 2.6 -14.4 3 -12.4 L3 -1 L-3 -1 Z" fill="{HAT_DARK}"/><rect x="{}" y="-1.6" width="34" height="4" rx="2" fill="{HAT}" stroke="{INK}" stroke-width="1.4"/><rect x="-6" y="-7.4" width="12" height="4.6" rx="1" fill="{VEST}"/></g>"#,
        -17.0 + peak
    )
}

/// The clipboard, its middle at (`x`, `y`), so many lines of it written on.
fn board(x: f32, y: f32, turn: f32, lines: usize) -> String {
    let written: String = (0..lines).map(|i| line((-4.0, -2.6 + i as f32 * 3.0), (3.6, -2.6 + i as f32 * 3.0), "#5a6a9a", 1.1)).collect();
    format!(r##"<g transform="translate({x} {y}) rotate({turn})"><rect x="-7" y="-8" width="14" height="17" rx="1.6" fill="#8a5a30" stroke="{INK}" stroke-width="1.3"/><rect x="-5.4" y="-5.8" width="10.8" height="13.2" fill="#fffbe6"/><rect x="-3" y="-9.4" width="6" height="3.4" rx="1" fill="#c4ccd8" stroke="{INK}" stroke-width="0.8"/>{written}</g>"##)
}

/// He in `pose`, as an SVG as big as the picture has him.
fn drawn(p: &Pose) -> String {
    let mut s = String::new();
    let mid = 54.0f32;
    let up = p.up;
    // Behind him: his tail, away from where he's going.
    let tail = if p.way == 0.0 { 1.0 } else { -p.way };
    s += &format!(r#"<path d="M{} {} C{} {} {} {} {} {}" stroke="{PINK}" stroke-width="2.6" stroke-linecap="round"/>"#, mid + tail * 6.0, 60.0 - up, mid + tail * 16.0, 66.0 - up, mid + tail * 18.0, 54.0 - up, mid + tail * 25.0, 57.0 - up);
    // What he's shining at is over him.
    if p.at == At::Shining {
        s += r##"<path d="M32 27 L18 2.5 L46 2.5 Z" fill="#ffe98a" fill-opacity="0.72"/><path d="M32 27 L25 2.5 L39 2.5 Z" fill="#fffbe0" fill-opacity="0.8"/>"##;
    }
    // His feet stay on the floor.
    for (side, dark) in [(-1.0f32, true), (1.0, false)] {
        let foot = if p.way == 0.0 { side * 5.0 } else { side * p.stride };
        let lifts = if p.way != 0.0 && p.stride.abs() < 3.0 && side > 0.0 { 2.4 } else { 0.0 };
        let toe = if p.way == 0.0 { side * 1.5 } else { p.way * 2.0 };
        s += &line((mid + if p.way == 0.0 { side * 4.0 } else { 0.0 }, 58.0 - up), (mid + foot, 66.0 - lifts), if dark { "#28324a" } else { TROUSERS }, 6.0);
        s += &format!(r##"<ellipse cx="{}" cy="{}" rx="5" ry="2.9" fill="#4a3426" stroke="{INK}" stroke-width="1"/>"##, mid + foot + toe, 67.6 - lifts);
    }
    s += &format!(r#"<g transform="translate(0 {})">"#, -up);
    // The arm that's further off, and what's in it, where he's side on.
    if p.way != 0.0 {
        s += &board(mid + p.way * 12.0, 50.0, p.way * 14.0, 3);
    }
    // The vest: two bands round it, and what's under it at the neck.
    let (l, r) = if p.way == 0.0 { (43.5, 64.5) } else { (45.5, 62.5) };
    s += &format!(r#"<path d="M{} 41 C{} 40 {} 40 {} 41 L{} 60 C{} 62.4 {} 62.4 {} 60 Z" fill="{VEST}" stroke="{INK}" stroke-width="1.5"/>"#, l + 2.0, l + 6.0, r - 6.0, r - 2.0, r, r - 5.0, l + 5.0, l);
    s += &format!(r#"<path d="M{} 56 L{} 56" stroke="{BAND}" stroke-width="2.8"/>"#, l + 1.2, r - 1.2);
    if p.way == 0.0 {
        s += &format!(r##"<path d="M54 42 L54 61" stroke="{INK}" stroke-width="1"/><path d="M48.4 42 L48.4 55 M59.6 42 L59.6 55" stroke="{BAND}" stroke-width="2.6"/>"##);
    } else {
        s += &format!(r#"<path d="M54 42 L54 55" stroke="{BAND}" stroke-width="2.6"/>"#);
    }
    // His head: ears out from under the hat, a long nose where he's going, or at us.
    let bare = p.at == At::Greeting;
    let ear = |x: f32, y: f32, r: f32| format!(r#"<circle cx="{x}" cy="{y}" r="{r}" fill="{FUR}" stroke="{INK}" stroke-width="1.4"/><circle cx="{x}" cy="{y}" r="{}" fill="{PINK}"/>"#, r * 0.58);
    if p.way == 0.0 {
        let (y, big) = if bare { (20.0, 7.6) } else { (25.0, 7.0) };
        s += &ear(39.0, y, big);
        s += &ear(69.0, y, big);
        s += &format!(r#"<path d="M41 28 C41 17 67 17 67 28 C67 38 60 43.6 54 43.6 C48 43.6 41 38 41 28 Z" fill="{FUR}" stroke="{INK}" stroke-width="1.5"/>"#);
        let x = p.looks;
        s += &format!(r##"<ellipse cx="{}" cy="37" rx="6.4" ry="4.8" fill="#d8cfc6"/><ellipse cx="{}" cy="34.4" rx="2.7" ry="2" fill="{PINK}" stroke="{INK}" stroke-width="0.9"/>"##, 54.0 + x * 0.6, 54.0 + x * 0.8);
        // At his sheet, where he's writing; up, where he's shining.
        let (ex, ey) = match p.at { At::Writing(_) => (1.6, 1.6), At::Shining => (-1.8, -1.6), _ => (x, 0.0) };
        for side in [-1.0f32, 1.0] {
            let cx = 54.0 + side * 6.2;
            if p.blinks || bare {
                s += &format!(r#"<path d="M{} 29.6 Q{cx} {} {} 29.6" stroke="{INK}" stroke-width="1.8" stroke-linecap="round"/>"#, cx - 3.0, if bare { 26.0 } else { 31.8 }, cx + 3.0);
            } else {
                s += &format!(r##"<circle cx="{cx}" cy="29" r="3.5" fill="#fff" stroke="{INK}" stroke-width="1"/><circle cx="{}" cy="{}" r="1.8" fill="{INK}"/>"##, cx + ex * 0.6, 29.0 + ey);
            }
        }
        s += &format!(r#"<path d="M51 39.4 Q54 {} 57 39.4" stroke="{INK}" stroke-width="1.2" stroke-linecap="round"/>"#, if bare { 42.6 } else { 40.8 });
        if !bare {
            s += &hat(54.0, 22.6, 0.0, 0.0);
        }
    } else {
        let w = p.way;
        let x = |v: f32| mid + w * v;
        s += &ear(x(-8.0), 26.0, 7.0);
        s += &format!(r#"<path d="M{} 30 C{} 18 {} 17 {} 25 L{} 34.4 C{} 38.6 {} 40.6 {} 42 C{} 44 {} 40 {} 30 Z" fill="{FUR}" stroke="{INK}" stroke-width="1.5" stroke-linejoin="round"/>"#, x(-12.0), x(-12.0), x(8.0), x(10.0), x(20.0), x(20.0), x(12.0), x(2.0), x(-8.0), x(-12.0), x(-12.0));
        s += &format!(r##"<circle cx="{}" cy="35.4" r="2.5" fill="{PINK}" stroke="{INK}" stroke-width="0.9"/><circle cx="{}" cy="29" r="3.3" fill="#fff" stroke="{INK}" stroke-width="1"/><circle cx="{}" cy="29" r="1.7" fill="{INK}"/>"##, x(20.2), x(8.0), x(9.0));
        s += &hat(x(0.0), 22.8, w * 5.0, w);
    }
    // And his arms, in front of all of it.
    let torch = |(x, y): (f32, f32), turn: f32| format!(r##"<g transform="translate({x} {y}) rotate({turn})"><rect x="-2.2" y="-6" width="4.4" height="11" rx="1.4" fill="#fcca1e" stroke="{INK}" stroke-width="1"/><path d="M-2.4 -6 L-4 -10 L4 -10 L2.4 -6 Z" fill="#3a3a46" stroke="{INK}" stroke-width="0.9"/></g>"##);
    match (p.at, p.way != 0.0) {
        (_, true) => {
            s += &arm((mid - p.way, 45.0), (mid - p.way * (5.0 + p.stride.abs() * 0.4), 51.0), (mid + p.way * p.stride * 0.8, 54.0));
        }
        (At::Nothing, _) => {
            s += &torch((38.4, 54.0), 200.0);
            s += &arm((45.0, 45.0), (39.0, 49.0), (39.4, 53.6));
            s += &board(69.0, 52.0, 8.0, 3);
            s += &arm((63.0, 45.0), (69.0, 47.0), (66.4, 53.0));
        }
        (At::Shining, _) => {
            s += &torch((33.6, 34.6), -8.0);
            s += &arm((45.0, 46.0), (36.0, 48.0), (34.2, 37.6));
            s += &board(69.0, 52.0, 8.0, 3);
            s += &arm((63.0, 45.0), (69.0, 47.0), (66.4, 53.0));
        }
        (At::Writing(pen), _) => {
            s += &board(60.0, 52.4, -6.0, if pen > 0.0 { 4 } else { 3 });
            s += &arm((63.0, 45.0), (71.0, 48.0), (67.4, 54.4));
            let paw = (54.0 + pen * 1.4, 54.8 - pen.abs() * 0.5);
            s += &line((paw.0 - 2.4, paw.1 - 5.0), (paw.0 + 3.0, paw.1 + 1.0), "#2a50d0", 1.9);
            s += &arm((45.0, 45.0), (43.0, 53.0), paw);
        }
        (At::Greeting, _) => {
            s += &board(69.0, 52.0, 8.0, 3);
            s += &arm((63.0, 45.0), (69.0, 47.0), (66.4, 53.0));
            s += &hat(31.0, 17.4, -24.0, 0.0);
            s += &arm((45.0, 45.0), (30.0, 42.0), (32.6, 21.0));
        }
    }
    s += "</g>";
    let (w, h) = POSE;
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" fill="none">{s}</svg>"#)
}

/// Every pose of his, side by side: the picture the TAP shows him from.
pub fn sheet() -> Result<Vec<u8>, String> {
    let (w, h) = POSE;
    let poses = poses();
    let mut out = tiny_skia::Pixmap::new(w * poses.len() as u32, h).ok_or("no pixmap")?;
    for (i, pose) in poses.iter().enumerate() {
        let one = tiny_skia::Pixmap::decode_png(&smooth_png(&drawn(pose), w, h)?).map_err(|e| e.to_string())?;
        out.draw_pixmap((i as u32 * w) as i32, 0, one.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    }
    out.encode_png().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const POSES: u32 = 17;

    /// Every pose is there, each one its own, all of him in its place; and the picture that ships is this one.
    #[test]
    fn every_pose_of_the_readers_is_another_and_fits_its_place() {
        assert_eq!(poses().len(), POSES as usize);
        let png = sheet().unwrap();
        let sheet = tiny_skia::Pixmap::decode_png(&png).unwrap();
        let (w, h) = POSE;
        let at = |pose: u32, x: u32, y: u32| sheet.pixel(pose * w + x, y).unwrap();
        for pose in 0..POSES {
            for y in 0..h {
                assert_eq!((at(pose, 0, y).alpha(), at(pose, w - 1, y).alpha()), (0, 0), "pose {pose} reaches the side at {y}");
            }
            for x in 0..w {
                assert_eq!(at(pose, x, 0).alpha(), 0, "pose {pose} reaches the top at {x}");
            }
            for other in 0..pose {
                assert!((0..h).any(|y| (0..w).any(|x| at(pose, x, y) != at(other, x, y))), "poses {pose} and {other} are the same");
            }
        }
        let shipped = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("assets/toast").join(FILE)).unwrap();
        assert_eq!(tiny_skia::Pixmap::decode_png(&shipped).unwrap().data(), sheet.data(), "drawn since: cargo test -p pms-art -- --ignored the_readers_picture");
    }

    #[test]
    #[ignore = "writes the picture that ships"]
    fn the_readers_picture() {
        std::fs::write(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("assets/toast").join(FILE), sheet().unwrap()).unwrap();
    }
}
