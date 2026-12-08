//! PTV's stand-by card, the main program's picture for as long as the station's signal is lost (after the technical difficulties
//! slide it begins with): a frame round a pale teal card, TECHNICAL DIFFICULTIES in red at the top and PLEASE STAND BY under it,
//! a wall outlet on the left, and on the right PimpMyShell's crab, eyes on stalks going two ways, holding up the plug it's just
//! pulled out, the cord trailing off under it. An old station's slide, drawn PTV's own way.
//!
//! What's here is the art: what color the card is at a point (`color`), in the card's own units (its height is 1), so the set's
//! pixel art (look.rs, hard edged) and the Media Pimper's smooth picture (glow.rs, its edges soft) are the same drawing; and
//! where its words go (`TITLE`, `SUB`), which each sets in its own letters.

type C = [f32; 3];

/// The words' places, in the card's height: the title's two lines' middles, and the stand-by's first line's top and how far
/// apart its lines are; where across their middles are (of the card's width); how wide either may be (of the width).
pub(super) const TITLE: [f32; 2] = [0.175, 0.335];
pub(super) const SUB: (f32, f32) = (0.47, 0.135);
pub(super) const TITLE_MID: f32 = 0.5;
pub(super) const SUB_MID: f32 = 0.44;
pub(super) const TITLE_WIDE: f32 = 0.88;
pub(super) const SUB_WIDE: f32 = 0.34;
/// The words' red, and the darker red of their shadow.
pub(super) const RED: [u8; 3] = [204, 38, 30];
pub(super) const RED_SHADOW: [u8; 3] = [112, 22, 18];

const FRAME: C = [88.0, 28.0, 24.0];
const CARD_TOP: C = [142.0, 214.0, 208.0];
const CARD_FOOT: C = [100.0, 178.0, 178.0];
const INK: C = [44.0, 26.0, 24.0];
const PLATE: C = [238.0, 228.0, 194.0];
const PLATE_SHADE: C = [214.0, 200.0, 158.0];
const HOLE: C = [34.0, 28.0, 26.0];
const SHELL: C = [232.0, 86.0, 56.0];
const SHELL_UNDER: C = [172.0, 46.0, 32.0];
const WHITE: C = [252.0, 250.0, 244.0];
const CORD: C = [36.0, 36.0, 42.0];
const METAL: C = [196.0, 200.0, 208.0];

/// The stand-by's words, a line each: the title's two, and the rest a word to a line, three at most (the last takes what's left).
pub(super) fn sub_lines(words: &str) -> Vec<String> {
    let all: Vec<&str> = words.split_whitespace().collect();
    let mut lines: Vec<String> = all.iter().take(2).map(|w| w.to_string()).collect();
    if all.len() > 2 {
        lines.push(all[2..].join(" "));
    }
    lines
}

fn mix(a: C, b: C, k: f32) -> C {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k.clamp(0.0, 1.0))
}

fn sd_box(x: f32, y: f32, c: (f32, f32), half: (f32, f32), r: f32) -> f32 {
    let (qx, qy) = ((x - c.0).abs() - half.0 + r, (y - c.1).abs() - half.1 + r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

fn sd_circle(x: f32, y: f32, c: (f32, f32), r: f32) -> f32 {
    (x - c.0).hypot(y - c.1) - r
}

fn sd_ellipse(x: f32, y: f32, c: (f32, f32), r: (f32, f32)) -> f32 {
    // Near enough, for shapes this round.
    (((x - c.0) / r.0).hypot((y - c.1) / r.1) - 1.0) * r.0.min(r.1)
}

fn sd_capsule(x: f32, y: f32, a: (f32, f32), b: (f32, f32), r: f32) -> f32 {
    let (px, py, bx, by) = (x - a.0, y - a.1, b.0 - a.0, b.1 - a.1);
    let h = ((px * bx + py * by) / (bx * bx + by * by).max(1e-9)).clamp(0.0, 1.0);
    (px - bx * h).hypot(py - by * h) - r
}

/// The color of the card at (`x`, `y`), in its units (its height 1, `wide` across), where a pixel is `px` of them: its edges
/// soft over a pixel, or (`px` 0) hard.
pub(super) fn color(x: f32, y: f32, wide: f32, px: f32) -> [u8; 3] {
    let cover = |sd: f32| if px <= 0.0 { f32::from(u8::from(sd <= 0.0)) } else { (0.5 - sd / px).clamp(0.0, 1.0) };
    let ink = (px * 1.2).max(0.012);
    // Inked: a shape's ink round it, then the shape.
    let mut c = FRAME;
    let lay = |c: &mut C, sd: f32, fill: C| {
        *c = mix(*c, INK, cover(sd - ink));
        *c = mix(*c, fill, cover(sd));
    };
    // The card, inside its frame.
    let card = sd_box(x, y, (wide / 2.0, 0.5), (wide / 2.0 - 0.045, 0.455), 0.09);
    c = mix(c, mix(CARD_TOP, CARD_FOOT, y), cover(card));
    // The outlet on the wall: a plate with two sockets, each two slots and a ground hole, and a screw between.
    let (ox, oy) = (wide * 0.15, 0.6);
    lay(&mut c, sd_box(x, y, (ox, oy), (0.075, 0.15), 0.02), mix(PLATE, PLATE_SHADE, (y - oy + 0.15) / 0.3));
    for sy in [oy - 0.075, oy + 0.075] {
        c = mix(c, PLATE_SHADE, cover(sd_box(x, y, (ox, sy), (0.048, 0.055), 0.03)));
        for sx in [ox - 0.022, ox + 0.022] {
            c = mix(c, HOLE, cover(sd_box(x, y, (sx, sy - 0.012), (0.006, 0.02), 0.003)));
        }
        let ground = sd_circle(x, y, (ox, sy + 0.03), 0.011).max(-(y - (sy + 0.03)));
        c = mix(c, HOLE, cover(ground));
    }
    c = mix(c, METAL, cover(sd_circle(x, y, (ox, oy), 0.01)));
    // The crab, and what it's holding: its middle.
    let (cx, cy) = (wide * 0.82, 0.74);
    let at = |dx: f32, dy: f32| (cx + dx, cy + dy);
    // The cord, behind it all: from the plug down past its legs and off the card's foot.
    let cord = [at(-0.19, -0.075), at(-0.16, 0.02), at(-0.22, 0.12), at(-0.12, 0.2), at(0.02, 0.24), at(0.1, 0.32)];
    let cord_sd = cord.windows(2).map(|s| sd_capsule(x, y, s[0], s[1], 0.011)).fold(f32::MAX, f32::min);
    c = mix(c, CORD, cover(cord_sd));
    // Its legs, three a side, and its shell over them, lighter on top.
    for side in [-1.0f32, 1.0] {
        for (i, (out, down)) in [(0.17, 0.02), (0.18, 0.06), (0.15, 0.1)].iter().enumerate() {
            let hip = at(side * 0.08, 0.01 + i as f32 * 0.025);
            let knee = at(side * out, -0.02 + i as f32 * 0.03);
            let foot = at(side * (out + 0.02), *down + 0.04);
            lay(&mut c, sd_capsule(x, y, hip, knee, 0.012).min(sd_capsule(x, y, knee, foot, 0.011)), SHELL_UNDER);
        }
    }
    // Its eyes on their stalks, behind the shell's top edge.
    let eyes = [(at(-0.045, -0.06), at(-0.06, -0.17), (-0.012, 0.004)), (at(0.045, -0.06), at(0.055, -0.165), (0.013, -0.01))];
    for (from, top, _) in eyes {
        lay(&mut c, sd_capsule(x, y, from, top, 0.011), SHELL_UNDER);
    }
    lay(&mut c, sd_ellipse(x, y, at(0.0, 0.0), (0.125, 0.085)), mix(SHELL, SHELL_UNDER, (y - cy + 0.03) / 0.12));
    // A smile.
    let smile = sd_circle(x, y, at(0.0, -0.03), 0.04).abs() - 0.006;
    c = mix(c, INK, cover(smile.max(-(y - (cy - 0.01)))));
    for (_, top, look) in eyes {
        lay(&mut c, sd_circle(x, y, top, 0.034), WHITE);
        c = mix(c, HOLE, cover(sd_circle(x, y, (top.0 + look.0, top.1 + look.1), 0.013)));
    }
    // Its claws: the right one down at its side; the left one up, holding the plug out toward the outlet.
    let claw = |c: &mut C, from: (f32, f32), to: (f32, f32), mid: (f32, f32), r: f32, open: f32| {
        let arm = sd_capsule(x, y, from, to, 0.016);
        // A pincer: a round, with a notch out of it toward the outlet's side.
        let notch = sd_box(x, y, (mid.0 - r * 0.7, mid.1), (r * 0.7, r * open), 0.0);
        let pincer = sd_circle(x, y, mid, r).max(-notch);
        *c = mix(*c, INK, cover(arm.min(pincer) - ink));
        *c = mix(*c, SHELL_UNDER, cover(arm));
        *c = mix(*c, SHELL, cover(pincer));
    };
    claw(&mut c, at(0.1, -0.01), at(0.175, -0.05), at(0.19, -0.075), 0.045, 0.22);
    // The plug, held in the left claw's pincer: its body, and its two prongs toward the outlet.
    lay(&mut c, sd_box(x, y, at(-0.205, -0.085), (0.03, 0.026), 0.008), HOLE);
    for dy in [-0.1, -0.07] {
        lay(&mut c, sd_box(x, y, at(-0.25, dy), (0.018, 0.004), 0.0), METAL);
    }
    claw(&mut c, at(-0.1, -0.01), at(-0.16, -0.06), at(-0.18, -0.085), 0.045, 0.3);
    c.map(|v| v.round().clamp(0.0, 255.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_is_framed_teal_with_a_crab_and_an_outlet() {
        let wide = 4.0 / 3.0;
        assert_eq!(color(0.01, 0.5, wide, 0.0), FRAME.map(|v| v as u8), "the frame");
        let teal = color(wide / 2.0, 0.42, wide, 0.0);
        assert!(teal[1] > teal[0] + 40 && teal[2] > teal[0] + 40, "the card: {teal:?}");
        let shell = color(wide * 0.82, 0.74, wide, 0.0);
        assert!(shell[0] > shell[1] + 80, "the crab's shell: {shell:?}");
        let plate = color(wide * 0.15 + 0.06, 0.6, wide, 0.0);
        assert!(plate.iter().all(|v| *v > 150), "the outlet: {plate:?}");
        assert_eq!(sub_lines("PLEASE STAND BY"), ["PLEASE", "STAND", "BY"]);
        assert_eq!(sub_lines("HOLD YER HORSES NOW"), ["HOLD", "YER", "HORSES NOW"]);
    }
}

#[cfg(test)]
mod previews {
    use super::super::look::{Scene, draw};
    use crate::tv::Canvas;

    /// The card as the main program shows it with the signal lost, on sets and on the Media Pimper's card, into `PMS_PREVIEW_OUT`.
    #[test]
    #[ignore = "writes pictures somewhere to look at"]
    fn stand_by_previews() {
        let Some(out) = std::env::var_os("PMS_PREVIEW_OUT").map(std::path::PathBuf::from) else { return };
        let scene = Scene { lost: true, stand_by: Some(["TECHNICAL".into(), "DIFFICULTIES".into(), "PLEASE STAND BY".into()]), ..Scene::default() };
        for (w, h, fine) in [(85, 48, false), (170, 96, false), (128, 96, false), (640, 480, true)] {
            let mut px = vec![0u8; w * h * 4];
            let mut c = Canvas { w, h, px: &mut px };
            if fine {
                super::super::fine::drawing(None, || draw(&mut c, &scene));
            } else {
                draw(&mut c, &scene);
            }
            let rgb: Vec<u8> = px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
            let file = std::fs::File::create(out.join(format!("standby-{w}x{h}.png"))).unwrap();
            let mut e = png::Encoder::new(file, w as u32, h as u32);
            e.set_color(png::ColorType::Rgb);
            e.write_header().unwrap().write_image_data(&rgb).unwrap();
        }
    }
}
