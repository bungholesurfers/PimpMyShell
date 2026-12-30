//! H$N's One Bug, a small moth, as it's shown on the taskbar (the TAP's moth.rs): in the air, in four poses of its wings, and sat down, with
//! them folded, and moved a little. Pale, with a dark edge, for either of Windows' modes.

use resvg::tiny_skia;

use crate::art::smooth_png;

/// The picture's file, beside the crab's.
pub const FILE: &str = "one-bug.png";
/// One pose's size in the picture: three times what it's shown at.
pub const POSE: (u32, u32) = (42, 30);

const EDGE: &str = "#2a2018";
const WING: &str = "#d8c69c";
const HIND: &str = "#b89a66";
const BODY: &str = "#6e5638";

/// The moth in the air, seen from a little over it: how far up its wings are, from 1, together over its back, to -1, down round it.
fn flying(up: f32) -> String {
    let (cx, cy) = (21.0, 14.5);
    let mut s = String::new();
    for side in [-1.0f32, 1.0] {
        let x = |a: f32| cx + side * a;
        // The nearer its wings are to straight up or down, the less there is of them to see across.
        let wide = 17.0 - 6.0 * up.abs();
        let tip = cy - 12.5 * up - 1.5;
        s += &format!(r#"<path d="M{} {cy} Q{} {} {} {} Q{} {} {} {} Z" fill="{HIND}"/>"#, x(1.0), x(wide * 0.7), cy + 4.0 - 3.0 * up, x(wide * 0.62), cy + 9.0 - 9.0 * up, x(4.0), cy + 9.0 - 4.0 * up, x(1.0), cy + 4.0);
        s += &format!(r#"<path d="M{} {} Q{} {} {} {tip} Q{} {} {} {} Z" fill="{WING}"/>"#, x(1.0), cy - 2.0, x(wide * 0.5), tip - 2.0, x(wide), x(wide * 0.95), tip + 7.0, x(1.0), cy + 3.0);
    }
    s + &body(cy)
}

/// Its body, down from its head at `cy` less a bit, and its feelers.
fn body(cy: f32) -> String {
    format!(r##"<path d="M20 {} Q15 {} 13 {}" fill="none" stroke="#9a7d50"/><path d="M22 {} Q27 {} 29 {}" fill="none" stroke="#9a7d50"/><ellipse cx="21" cy="{}" rx="2.6" ry="7" fill="{BODY}"/>"##, cy - 6.0, cy - 9.0, cy - 10.5, cy - 6.0, cy - 9.0, cy - 10.5, cy + 0.5)
}

/// Sat down, its wings a tent over it, this far apart at their foot.
fn sat(apart: f32) -> String {
    let mut s = String::new();
    for side in [-1.0f32, 1.0] {
        let x = |a: f32| 21.0 + side * a;
        s += &format!(r#"<path d="M21 8 Q{} 11 {} 25 Q{} 27.5 21 23 Z" fill="{WING}"/><circle cx="{}" cy="19" r="2" fill="{HIND}" stroke="none"/>"#, x(7.0), x(apart), x(6.0), x(apart * 0.55));
    }
    s + &format!(r##"<path d="M20 7 Q16 4 14 2.5" fill="none" stroke="#9a7d50"/><path d="M22 7 Q26 4 28 2.5" fill="none" stroke="#9a7d50"/><ellipse cx="21" cy="9.5" rx="3" ry="3.4" fill="{BODY}"/>"##)
}

/// Every pose, in the order the TAP has them.
fn poses() -> [String; 6] {
    [flying(0.8), flying(0.25), flying(-0.45), flying(0.0), sat(11.0), sat(14.0)]
}

/// Every pose of it, side by side.
pub fn sheet() -> Result<Vec<u8>, String> {
    let (w, h) = POSE;
    let poses = poses();
    let mut out = tiny_skia::Pixmap::new(w * poses.len() as u32, h).ok_or("no pixmap")?;
    for (i, drawn) in poses.iter().enumerate() {
        let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}"><g stroke="{EDGE}" stroke-width="1.7" stroke-linejoin="round" stroke-linecap="round">{drawn}</g></svg>"#);
        let one = tiny_skia::Pixmap::decode_png(&smooth_png(&svg, w, h)?).map_err(|e| e.to_string())?;
        out.draw_pixmap((i as u32 * w) as i32, 0, one.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    }
    out.encode_png().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("assets/toast").join(FILE)
    }

    /// Every pose is another, and none reaches over the edge into the next.
    #[test]
    fn every_pose_of_the_bugs_is_another_and_fits_its_place() {
        let sheet = tiny_skia::Pixmap::decode_png(&sheet().unwrap()).unwrap();
        let (w, h) = POSE;
        assert_eq!((sheet.width(), sheet.height()), (w * 6, h));
        let at = |pose: u32, x: u32, y: u32| sheet.pixel(pose * w + x, y).unwrap();
        for pose in 0..6 {
            assert!((0..h).all(|y| at(pose, 0, y).alpha() == 0 && at(pose, w - 1, y).alpha() == 0), "pose {pose} reaches the side");
            assert!((0..w).all(|x| at(pose, x, 0).alpha() == 0 && at(pose, x, h - 1).alpha() == 0), "pose {pose} reaches the top or the foot");
            for other in 0..pose {
                assert!((0..h).any(|y| (0..w).any(|x| at(pose, x, y) != at(other, x, y))), "poses {pose} and {other} are the same");
            }
        }
    }

    #[test]
    #[ignore = "writes assets/toast"]
    fn draw_it_again() {
        std::fs::write(shipped(), sheet().unwrap()).unwrap();
    }

    /// The picture that ships is the one this draws.
    #[test]
    fn the_bug_that_ships_is_the_one_drawn_here() {
        let (a, b) = (tiny_skia::Pixmap::decode_png(&std::fs::read(shipped()).unwrap()).unwrap(), tiny_skia::Pixmap::decode_png(&sheet().unwrap()).unwrap());
        assert_eq!(a.data(), b.data());
    }
}
