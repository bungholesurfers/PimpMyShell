//! Upgrayedd, who brings PimpMyShell's updates (pms's notices.rs), and his license plate: for the card they're told on. Ours, drawn here:
//! an orange fur coat and hat with nobody much to be seen in them, at night, and a plate with both of its D's.

use std::fmt::Write as _;

/// Numbers that look dealt, and are the same every time.
struct Dealt(u64);

impl Dealt {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    fn within(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

/// Fur: `hairs` short strokes in each of a few shades, each starting somewhere `inside` the box from `a` to `b` and lying the way it
/// `falls` there. Ones that start at the edge stick out past it, which is what makes it fur.
fn fur(dealt: &mut Dealt, hairs: usize, a: (f32, f32), b: (f32, f32), inside: impl Fn(f32, f32) -> bool, falls: impl Fn(f32, f32) -> (f32, f32)) -> String {
    let mut out = String::new();
    // From the ones underneath, in the shade, to the ones the light's on.
    for (color, width, share) in [("#6b2a04", 2.8, 1.0), ("#a84808", 2.2, 0.9), ("#d96f10", 1.8, 0.75), ("#f28f22", 1.3, 0.5), ("#ffbf66", 0.9, 0.2)] {
        let hairs = (hairs as f32 * share) as usize;
        let mut lines = String::new();
        let mut drawn = 0;
        while drawn < hairs {
            let (x, y) = (dealt.within(a.0, b.0), dealt.within(a.1, b.1));
            if !inside(x, y) {
                continue;
            }
            let (dx, dy) = falls(x, y);
            let long = dealt.within(2.2, 4.6);
            let (bend, up) = (dealt.within(-0.5, 0.5), dealt.within(-0.5, 0.5));
            let _ = write!(lines, "M{x:.1} {y:.1}q{:.1} {:.1} {:.1} {:.1}", dx * long * 0.5 + bend, dy * long * 0.5 + up, dx * long, dy * long);
            drawn += 1;
        }
        let _ = write!(out, r#"<path d="{lines}" stroke="{color}" stroke-width="{width}" stroke-linecap="round" fill="none"/>"#);
    }
    out
}

/// Him, in a picture as wide as it's high, that's shown round.
pub fn portrait() -> String {
    let mut dealt = Dealt(0x0DD5_0F0D_D500);
    let out = |x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32| ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2);
    let away = |x: f32, y: f32, cx: f32, cy: f32| {
        let (dx, dy) = (x - cx, y - cy);
        let long = dx.hypot(dy).max(0.01);
        (dx / long, dy / long)
    };
    // The coat: shoulders, open down the middle.
    let open = |y: f32| 5.0 + (y - 58.0).max(0.0) * 0.16;
    let coat = fur(&mut dealt, 620, (0.0, 54.0), (96.0, 96.0), |x, y| y > 61.0 + ((x - 48.0) / 46.0).powi(4) * 26.0 && (x - 48.0).abs() > open(y), |x, _| ((x - 48.0) / 60.0, 0.95));
    // Its collar, up round his jaw.
    let collar = |side: f32| {
        move |x: f32, y: f32| {
            let along = (y - 53.0) / 34.0;
            (0.0..1.0).contains(&along) && ((x - 48.0) * side - (19.0 - along * 7.0)).abs() < 7.0 - along * 2.0
        }
    };
    let left = fur(&mut dealt, 150, (18.0, 52.0), (48.0, 90.0), collar(-1.0), |_, _| (-0.45, 0.85));
    let right = fur(&mut dealt, 150, (48.0, 52.0), (78.0, 90.0), collar(1.0), |_, _| (0.45, 0.85));
    // The hat: a crown, and a brim that's down over his eyes.
    let crown = fur(&mut dealt, 300, (24.0, 4.0), (72.0, 40.0), |x, y| y < 37.0 && out(x, y, 48.0, 31.0, 19.0, 23.0) < 1.0, |x, y| away(x, y, 48.0, 44.0));
    let brim = fur(&mut dealt, 260, (16.0, 28.0), (80.0, 52.0), |x, y| out(x, y - ((x - 48.0) / 28.0).powi(2) * 3.0, 48.0, 38.5, 27.0, 6.6) < 1.0, |x, _| ((x - 48.0) / 30.0, 0.9));
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96" viewBox="0 0 96 96">
<defs>
<radialGradient id="night" cx="0.5" cy="0.42" r="0.62"><stop offset="0" stop-color="#3a4a86"/><stop offset="0.55" stop-color="#1b2350"/><stop offset="1" stop-color="#090c1e"/></radialGradient>
<linearGradient id="face" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#160c08"/><stop offset="0.45" stop-color="#3b2114"/><stop offset="1" stop-color="#5b3520"/></linearGradient>
</defs>
<rect width="96" height="96" fill="url(#night)"/>
<g fill="#ffe2a0"><circle cx="12" cy="30" r="3.4" opacity="0.5"/><circle cx="85" cy="24" r="4.6" opacity="0.42"/><circle cx="79" cy="45" r="2.4" opacity="0.5"/><circle cx="19" cy="49" r="2.2" opacity="0.36"/></g>
<path d="M40 58 L56 58 L62 96 L34 96 Z" fill="#17120f"/>
<path d="M36 40 C35 60 41 69 48 69 C55 69 61 60 60 40 Z" fill="url(#face)"/>
<path d="M42.5 58.5 Q48 62.5 53.5 58.5" stroke="#120806" stroke-width="4.6" stroke-linecap="round" fill="none"/>
<path d="M44 59.2 Q48 61.4 52 59.2" stroke="#ffd65a" stroke-width="2.2" stroke-linecap="round" fill="none"/>
{coat}{left}{right}
<path d="M40 68 Q48 92 56 68" stroke="#7d5a08" stroke-width="3.8" fill="none"/>
<path d="M40 68 Q48 92 56 68" stroke="#ffd65a" stroke-width="2.4" stroke-dasharray="2.6 1.1" fill="none"/>
{crown}{brim}
</svg>"##
    )
}

/// A letter as a license plate has it: strokes, in a box 4 wide and 6 high.
fn letter(c: char) -> &'static str {
    match c {
        'A' => "M0 6V2L2 0L4 2V6M0 4H4",
        'B' => "M0 0V6H3L4 5V4L3 3H0M0 0H3L4 1V2L3 3",
        'D' => "M0 0V6H2.6L4 4.6V1.4L2.6 0Z",
        'E' => "M4 0H0V6H4M0 3H3.2",
        'F' => "M4 0H0V6M0 3H3.2",
        'G' => "M4 1.2L3 0H1L0 1V5L1 6H3L4 5V3.4H2.4",
        'H' => "M0 0V6M4 0V6M0 3H4",
        'I' => "M2 0V6",
        'L' => "M0 0V6H4",
        'M' => "M0 6V0L2 3L4 0V6",
        'O' => "M1 0H3L4 1V5L3 6H1L0 5V1Z",
        'P' => "M0 6V0H3L4 1V2.4L3 3.4H0",
        'R' => "M0 6V0H3L4 1V2.4L3 3.4H0M2 3.4L4 6",
        'S' => "M4 1L3 0H1L0 1V2L1 3H3L4 4V5L3 6H1L0 5",
        'T' => "M0 0H4M2 0V6",
        'U' => "M0 0V5L1 6H3L4 5V0",
        'W' => "M0 0L1 6L2 3L3 6L4 0",
        'Y' => "M0 0L2 3L4 0M2 3V6",
        '\'' => "M2 0V1.6",
        _ => "",
    }
}

/// `words` across a plate, their middle at `x` and their top at `y`: each letter `w` by `h`, `gap` apart, in strokes `thick`, the color of
/// each by which it is.
fn words(words: &str, (x, y): (f32, f32), (w, h): (f32, f32), gap: f32, thick: f32, color: impl Fn(usize) -> &'static str) -> String {
    let n = words.chars().count() as f32;
    let left = x - (n * w + (n - 1.0) * gap) / 2.0;
    let mut out = String::new();
    for (i, c) in words.chars().enumerate() {
        let (at, sx, sy) = (left + i as f32 * (w + gap), w / 4.0, h / 6.0);
        // The strokes keep their width, however the letter's stretched: drawn at its size, not scaled to it.
        let mut path = String::new();
        let mut number = String::new();
        let mut upright = false;
        let mut axis = 0;
        let flush = |number: &mut String, path: &mut String, upright: bool, axis: &mut usize| {
            if let Ok(v) = number.parse::<f32>() {
                let _ = write!(path, "{:.2} ", if upright || *axis % 2 == 1 { y + v * sy } else { at + v * sx });
                *axis += 1;
            }
            number.clear();
        };
        for ch in letter(c).chars().chain([' ']) {
            if ch.is_ascii_digit() || ch == '.' {
                number.push(ch);
                continue;
            }
            flush(&mut number, &mut path, upright, &mut axis);
            if ch.is_ascii_alphabetic() {
                path.push(ch);
                (upright, axis) = (ch == 'V', 0);
            }
        }
        let _ = write!(out, r#"<path d="{path}" stroke="{}" stroke-width="{thick}" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#, color(i));
    }
    out
}

/// His plate, twice as wide as it's high but for the dark round it.
pub fn plate() -> String {
    const NAME: &str = "UPGRAYEDD";
    // Stamped out of the metal: the light's on their top edges, and their shade's below.
    let name = |x: f32, y: f32, color: &'static str| words(NAME, (64.0 + x, 24.6 + y), (8.3, 24.6), 4.9, 3.5, move |_| color);
    let top = words("PIMPMYSHELL", (64.0, 11.5), (4.2, 6.2), 2.2, 1.3, |_| "#ffffff");
    let bottom = words("TWO D'S FOR A DOUBLE DOSE", (64.0, 57.2), (2.6, 4.2), 1.35, 0.9, |_| "#b3202a");
    // The two that make him who he is have a color of their own.
    let letters = words(NAME, (64.0, 24.6), (8.3, 24.6), 4.9, 3.5, |i| if i >= 7 { "#d4570c" } else { "#16255c" });
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="72" viewBox="0 0 128 72">
<defs>
<linearGradient id="metal" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="0.6" stop-color="#e9eef5"/><stop offset="1" stop-color="#c3ccd8"/></linearGradient>
<clipPath id="edge"><rect x="2" y="5" width="124" height="62" rx="6"/></clipPath>
</defs>
<rect width="128" height="72" fill="#14161c"/>
<g clip-path="url(#edge)">
<rect x="2" y="5" width="124" height="62" fill="url(#metal)"/>
<rect x="2" y="5" width="124" height="15.5" fill="#1f49a6"/>
</g>
<rect x="3.6" y="6.6" width="120.8" height="58.8" rx="4.8" fill="none" stroke="#8c98ab" stroke-width="1"/>
<g fill="#5d6676"><circle cx="16" cy="13" r="2.4"/><circle cx="112" cy="13" r="2.4"/></g>
<g fill="#aab4c4"><circle cx="15.4" cy="12.4" r="1.1"/><circle cx="111.4" cy="12.4" r="1.1"/></g>
{shade}{light}{letters}{top}{bottom}
</svg>"##,
        shade = name(0.7, 0.9, "#8d99ad"),
        light = name(-0.6, -0.7, "#ffffff"),
    )
}

/// Each picture of his, by its file's name: him, and his plate at twice the size a card shows it.
pub fn all() -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    Ok(vec![("upgrayedd.png", crate::art::smooth_png(&portrait(), 96, 96)?), ("upgrayedd-plate.png", crate::art::smooth_png(&plate(), 192, 108)?)])
}
