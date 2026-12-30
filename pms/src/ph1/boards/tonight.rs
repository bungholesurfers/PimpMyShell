//! LIVE TONIGHT: YOUR FAN. A bill off a wood type press, on four tacks, for what's playing at the place you're in when nothing is. Where a
//! star's picture goes there's a wood engraving of a computer's fan; and it's on. It blows the bill off the wall, in the end; and what that was
//! put up over is the same bill, from the last time, with the fan on it still going.
//!
//! The printer's rules. Two inks, red and then black, and the red's never quite where the black thinks it is. Ink's there or it isn't: nothing on
//! the bill is ever gray, so what's in shade is thick lines and what's in light is thin ones, and what goes round too fast to see is still only
//! lines, drawn out to needles. Ink doesn't move, but for the fan's. Paper does: it's the only thing the fan has to blow on.

use std::f32::consts::{FRAC_1_SQRT_2, PI, TAU};
use std::sync::OnceLock;

use super::super::live::Camera;
use super::super::look::{self, WIDE, cast_for, logo, pulled};
use super::super::show::{Board, Today, UP};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, hop, lerp, off, out, rung, smooth, span};
use crate::feed::motion::ink::{Path, put, unit};
use crate::feed::motion::letters::{Set, word};
use crate::feed::motion::sheet::{cloud, clouds};
use crate::feed::motion::{Paint, Stage, faint, lit};
use crate::feed::pic::Rgb;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

const STOCK: Rgb = [250, 239, 211];
const RED: Rgb = [200, 44, 28];
const INK: Rgb = [28, 26, 24];

/// The poster's gothic, for what isn't the star; and what the small print's in.
static GOTHIC: Cast = Cast { role: "the fan's bill, its gothic", cuts: &[Cut::new("Franklin Gothic", 400, NORMAL), Cut::new("Franklin Gothic Medium", 400, NORMAL), Cut::new("Arial", 900, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
static SMALL: Cast = Cast { role: "the fan's bill, its small print", cuts: &[Cut::new("Georgia", 700, NORMAL).italic(), Cut::new("Cambria", 700, NORMAL).italic(), Cut::new("Times New Roman", 700, NORMAL).italic()], track: 0.0 };

/// When the red's printed, and the black; when the fan's switched on, when it's up to speed, and when it's had one of the tacks out.
const REDS: f32 = 0.4;
const BLACKS: f32 = 1.0;
const ON: f32 = 1.8;
const FULL: f32 = 4.0;
const GONE: f32 = 5.7;
/// When the rest of the bill goes the same way, and how long that takes; and when there's nothing left of it, but what it was put up over.
const OFF: f32 = 6.65;
const PEEL: f32 = 0.50;
const CLEAR: f32 = 7.16;

/// The bill, in the picture: its left, its top, how wide and how tall; and how far in from its corners the tacks are. The paper's nearly as big as
/// the picture, with a margin to it: what's printed is inside title safe (`feed::safe`), and still is with the fan blowing it out at us, which makes
/// it a twentieth bigger, and on the one before it, which isn't straight.
const BILL: [f32; 4] = [15.0, 10.0, 610.0, 460.0];
const TACK: f32 = 26.0;

/// The fan: its middle, half its frame, how big the hole in that is, and how far out its blades go, and its hub.
const FAN: P = (320.0, 193.0);
const HALF: f32 = 94.0;
const BORE: f32 = 88.0;
const TIP: f32 = 83.5;
const HUB: f32 = 32.0;
const BLADES: usize = 7;
/// How far apart its lines are cut.
const PITCH: f32 = 3.7;

// --- The big letters -----------------------------------------------------------------------------------------------------------------------

/// A letter of the big type, cut for this in maple: a capital's 100 tall. Slabs top and bottom, and hardly any room between.
fn cut(c: char) -> Option<(Path, f32)> {
    // The bodies go round one way and the holes the other, whichever way they were drawn.
    let turned = |d: &str, way: f32| -> Vec<Vec<P>> {
        let area = |r: &[P]| (0..r.len()).map(|i| (r[i], r[(i + 1) % r.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>();
        Path::svg(d).runs.into_iter().map(|mut r| if area(&r) * way < 0.0 { r.reverse(); r } else { r }).collect()
    };
    let made = |bodies: &[&str], holes: &[&str]| Path { runs: bodies.iter().flat_map(|d| turned(d, 1.0)).chain(holes.iter().flat_map(|d| turned(d, -1.0))).collect() };
    // A stem from `a` to `b`, with a slab at each end reaching as far past each side of it as `o` says: top left, top right, bottom left, right.
    let stem = |a: f32, b: f32, o: [f32; 4]| -> String {
        let foot = |x: f32, o: f32| if o == 0.0 { (x, 0.0) } else { (x + o, 6.0) };
        let (tl, tr, bl, br) = (foot(a, -o[0]), foot(b, o[1]), foot(a, -o[2]), foot(b, o[3]));
        format!(
            "M{} 0H{}V14C{b} 14 {b} 15 {b} {}V{}C{b} 85 {b} 86 {} 86V100H{}V86C{a} 86 {a} 85 {a} {}V{}C{a} 15 {a} 14 {} 14Z",
            tl.0, tr.0, 14.0 + tr.1, 86.0 - br.1, br.0, bl.0, 86.0 - bl.1, 14.0 + tl.1, tl.0
        )
    };
    let s = |a, b, o| stem(a, b, o);
    let (path, wide) = match c {
        'A' => (made(&["M27 0H49L71 88H47Z", "M30 4L38 26L20 90H8Z", "M17 57H54V69H14Z", "M0 86H28V100H0Z", "M40 86H77V100H40Z", "M16 0H49V13H16Z"], &[]), 77.0),
        'B' => (made(&[&s(5.0, 26.0, [5.0, 0.0, 5.0, 0.0]), "M24 0H42C58 0 63 12 63 25C63 40 56 47 44 49H24Z", "M24 46H44C60 48 67 58 67 73C67 90 58 100 42 100H24Z"], &["M26 14H36C42 14 43 18 43 26C43 35 42 38 36 38H26Z", "M26 60H36C44 60 46 64 46 73C46 83 44 86 36 86H26Z"]), 67.0),
        'C' => (made(&["M62 4V36H55C53 24 48 14 38 14C26 14 22 24 22 50C22 76 26 86 38 86C49 86 54 77 56 66L64 68C62 88 54 101.5 36 101.5C12 101.5 0 84 0 50C0 16 12 -1.5 34 -1.5C44 -1.5 50 2 54 8L56 4Z"], &[]), 64.0),
        'D' => (made(&[&s(5.0, 26.0, [5.0, 0.0, 5.0, 0.0]), "M24 0H38C60 0 68 18 68 50C68 82 60 100 38 100H24Z"], &["M26 14H34C44 14 47 24 47 50C47 76 44 86 34 86H26Z"]), 68.0),
        'E' => (made(&[&s(5.0, 26.0, [5.0, 0.0, 5.0, 0.0]), "M24 0H60V34H54C52 22 48 14 38 14H24Z", "M24 43H34C39 43 41 39 42 31H48V69H42C41 61 39 57 34 57H24Z", "M24 86H40C50 86 54 78 56 64H62V100H24Z"], &[]), 62.0),
        'F' => (made(&[&s(5.0, 26.0, [5.0, 0.0, 5.0, 8.0]), "M24 0H61V36H55C53 23 49 14 38 14H24Z", "M24 43H34C39 43 41 39 42 31H48V69H42C41 61 39 57 34 57H24Z"], &[]), 61.0),
        'G' => (made(&["M62 4V36H55C53 24 48 14 38 14C26 14 22 24 22 50C22 76 26 86 37 86C42 86 44 84 44 80V64H36V51H70V64H64V100H58L55 93C50 99 44 101.5 35 101.5C12 101.5 0 84 0 50C0 16 12 -1.5 34 -1.5C44 -1.5 50 2 54 8L56 4Z"], &[]), 70.0),
        'H' => (made(&[&s(5.0, 26.0, [5.0, 5.0, 5.0, 5.0]), &s(42.0, 63.0, [5.0, 5.0, 5.0, 5.0]), "M24 43H44V57H24Z"], &[]), 68.0),
        'I' => (made(&[&s(6.0, 27.0, [6.0, 6.0, 6.0, 6.0])], &[]), 33.0),
        'J' => (made(&["M20 0H56V14H49V70C49 90 40 101.5 24 101.5C8 101.5 0 92 0 78C0 68 5 62 13 62C20 62 25 67 25 74C25 80 22 82 22 85C22 87 23 88 24 88C27 88 28 84 28 76V14H20Z"], &[]), 56.0),
        'K' => (made(&[&s(5.0, 26.0, [5.0, 5.0, 5.0, 5.0]), "M24 66L51 10H64L34 74Z", "M30 48L43 32L70 90H48Z", "M42 0H72V14H42Z", "M42 86H76V100H42Z"], &[]), 76.0),
        'L' => (made(&[&s(5.0, 26.0, [5.0, 7.0, 5.0, 0.0]), "M24 86H38C48 86 52 76 54 58H60V100H24Z"], &[]), 60.0),
        'M' => (made(&[&s(6.0, 19.0, [6.0, 0.0, 6.0, 6.0]), &s(62.0, 83.0, [0.0, 6.0, 6.0, 6.0]), "M6 0H29L50 68L43 94Z", "M43 94L40 68L61 0H74Z"], &[]), 89.0),
        'N' => (made(&[&s(6.0, 19.0, [6.0, 0.0, 6.0, 7.0]), &s(50.0, 63.0, [7.0, 6.0, 0.0, 0.0]), "M6 0H29L63 100H45Z"], &[]), 69.0),
        'O' => (made(&["M32 -1.5C54 -1.5 64 18 64 50C64 82 54 101.5 32 101.5C10 101.5 0 82 0 50C0 18 10 -1.5 32 -1.5Z"], &["M32 13C25 13 22 24 22 50C22 76 25 87 32 87C39 87 42 76 42 50C42 24 39 13 32 13Z"]), 64.0),
        'P' => (made(&[&s(5.0, 26.0, [5.0, 0.0, 5.0, 8.0]), "M24 0H42C58 0 66 11 66 29C66 47 58 58 42 58H24Z"], &["M26 14H36C43 14 45 19 45 29C45 39 43 44 36 44H26Z"]), 66.0),
        'Q' => (made(&["M32 -1.5C54 -1.5 64 18 64 50C64 82 54 101.5 32 101.5C10 101.5 0 82 0 50C0 18 10 -1.5 32 -1.5Z", "M24 92C30 78 44 78 50 92C54 100 60 98 63 93L70 98C66 113 50 115 42 104C37 97 32 93 24 92Z"], &["M32 13C25 13 22 24 22 50C22 76 25 87 32 87C39 87 42 76 42 50C42 24 39 13 32 13Z"]), 67.0),
        'R' => (made(&[&s(5.0, 26.0, [5.0, 0.0, 5.0, 5.0]), "M24 0H42C58 0 65 10 65 27C65 43 57 53 42 53H24Z", "M34 48H46C58 49 63 57 63 68V80C63 85 65 87 70 86V98C66 101 61 101.5 56 101.5C46 101.5 42 96 42 86V68C42 59 40 55 34 54Z"], &["M26 14H36C43 14 44 18 44 27C44 36 43 40 36 40H26Z"]), 70.0),
        'S' => (made(&["M55 2V33H48C46 21 40 13 31 13C24 13 20 17 20 22C20 29 27 32 37 37C52 44 60 52 60 70C60 90 48 101.5 31 101.5C23 101.5 16 99 12 93L9 99H2V64H9C12 78 19 87 30 87C37 87 41 83 41 77C41 69 34 66 24 61C9 54 2 46 2 29C2 11 13 -1.5 29 -1.5C37 -1.5 43 1 47 7L49 2Z"], &[]), 61.0),
        'T' => (made(&[&s(22.0, 43.0, [0.0, 0.0, 8.0, 8.0]), "M0 0H65V36H59C57 23 53 14 43 14H22C12 14 8 23 6 36H0Z"], &[]), 65.0),
        'U' => (made(&["M0 0H31V14H26V72C26 82 29 87 36 87C43 87 46 82 46 72V14H41V0H67V14H61V70C61 90 52 101.5 34 101.5C14 101.5 5 90 5 70V14H0Z"], &[]), 67.0),
        'V' => (made(&["M0 0H34V14H28L42 68L54 14H47V0H74V14H67L46 101H32L6 14H0Z"], &[]), 74.0),
        'W' => (made(&["M0 0H32V14H27L37 62L48 14H42V0H72V14H66L76 62L84 14H78V0H104V14H97L79 101H67L54 44L41 101H28L7 14H0Z"], &[]), 104.0),
        'X' => (made(&["M6 10H30L68 90H44Z", "M52 10H64L20 90H8Z", "M0 0H34V14H0Z", "M44 0H70V14H44Z", "M0 86H28V100H0Z", "M38 86H74V100H38Z"], &[]), 74.0),
        'Y' => (made(&["M0 0H34V14H29L41 44L51 14H45V0H72V14H66L47 60V86H56V100H16V86H26V60L6 14H0Z"], &[]), 72.0),
        'Z' => (made(&["M3 0H60V12L26 86H38C48 86 52 78 54 62H60V100H0V88L34 14H24C15 14 11 21 9 34H3Z"], &[]), 60.0),
        '0' => (cut('O')?.0, 64.0),
        '.' => (made(&["M2 78H24V100H2Z"], &[]), 26.0),
        ',' => (made(&["M2 78H24V100L12 118H4L12 100H2Z"], &[]), 26.0),
        ':' => (made(&["M2 78H24V100H2Z", "M2 28H24V50H2Z"], &[]), 26.0),
        '-' => (made(&["M0 42H26V58H0Z"], &[]), 26.0),
        '\'' | '’' => (made(&["M2 0H24V22L13 42H5L11 22H2Z"], &[]), 25.0),
        '!' => (made(&["M2 0H25L19 68H8Z", "M2 78H25V100H2Z"], &[]), 27.0),
        ' ' => (Path::default(), 22.0),
        _ => return None,
    };
    Some((path, wide))
}

/// A capital with something over it or under it, as what it's a capital of and which that is.
fn marked(c: char) -> Option<(char, &'static str)> {
    const ACUTE: &str = "M30 14L44 -10H60L42 14Z";
    const GRAVE: &str = "M38 14L20 -10H4L26 14Z";
    const HAT: &str = "M8 14L24 -9H40L56 14H42L32 3L22 14Z";
    const DOTS: &str = "M8 -8H26V12H8ZM38 -8H56V12H38Z";
    const TILDE: &str = "M6 10C8 -8 22 -10 32 -3C40 2 44 2 46 -8H57C56 12 42 14 32 7C24 2 20 2 17 10Z";
    const RING: &str = "M20 -10H44V14H20Z";
    const HOOK: &str = "M27 98H39V106C50 108 48 124 34 124H22V116H32C37 116 37 112 27 112Z";
    Some(match c {
        'Á' => ('A', ACUTE), 'À' => ('A', GRAVE), 'Â' => ('A', HAT), 'Ä' => ('A', DOTS), 'Ã' => ('A', TILDE), 'Å' => ('A', RING),
        'É' => ('E', ACUTE), 'È' => ('E', GRAVE), 'Ê' => ('E', HAT), 'Ë' => ('E', DOTS), 'Í' => ('I', ACUTE), 'Ì' => ('I', GRAVE), 'Î' => ('I', HAT), 'Ï' => ('I', DOTS),
        'Ó' => ('O', ACUTE), 'Ò' => ('O', GRAVE), 'Ô' => ('O', HAT), 'Ö' => ('O', DOTS), 'Õ' => ('O', TILDE), 'Ú' => ('U', ACUTE), 'Ù' => ('U', GRAVE), 'Û' => ('U', HAT), 'Ü' => ('U', DOTS),
        'Ñ' => ('N', TILDE), 'Ç' => ('C', HOOK), 'Ś' => ('S', ACUTE), 'Ź' => ('Z', ACUTE), 'Ć' => ('C', ACUTE), 'Ń' => ('N', ACUTE), 'Ş' => ('S', HOOK),
        _ => return None,
    })
}

/// `text` in the big type: as one shape, its capitals 1 tall, and how wide. In the poster's gothic where there's a letter of it that was never
/// cut.
fn big(text: &str) -> (Path, f32) {
    const GAP: f32 = 6.5;
    // What stands on a foot goes in under what stands on one leg.
    let tuck = |a: char, b: char| match (a, b) {
        ('F' | 'P' | 'T' | 'V' | 'Y', 'A') | ('A', 'V' | 'Y' | 'T') | ('L', 'T' | 'V' | 'Y') => -9.0,
        _ => 0.0,
    };
    let (mut all, mut pen, mut before) = (Path::default(), 0.0, ' ');
    for c in text.chars().map(|c| if c == '\u{a0}' { ' ' } else { c }) {
        let (base, mark) = marked(c).map_or((c, None), |(b, m)| (b, Some(m)));
        let Some((path, wide)) = cut(base) else {
            let w = word(cast_for(text, &look::LOUD), text, 0.02);
            return (w.path(), w.wide);
        };
        pen += if pen > 0.0 { GAP + tuck(before, base) } else { 0.0 };
        let hook = mark.is_some_and(|m| m.starts_with("M27 98"));
        let m = if mark.is_some() && !hook { Map([0.01, 0.0, pen * 0.01, 0.0, 0.0078, 0.22]) } else { Map([0.01, 0.0, pen * 0.01, 0.0, 0.01, 0.0]) };
        all = all.and(path.moved(&m));
        if let Some(mark) = mark {
            // Over the middle of it, whatever it's wide.
            let y = if hook { 0.0 } else { 0.08 };
            all = all.and(Path { runs: Path::svg(mark).runs }.moved(&Map([0.01, 0.0, (pen + wide / 2.0 - 32.0) * 0.01, 0.0, 0.01, y])));
        }
        (pen, before) = (pen + wide, base);
    }
    (all, (pen * 0.01).max(0.1))
}

// --- The plates ----------------------------------------------------------------------------------------------------------------------------

/// How fine the plates are, to a unit; and how big that makes them.
const FINE: f32 = 1.5;
const ACROSS: usize = 960;
const DOWN: usize = 720;

/// The kit's clouds, a tile of them 256 across, `x` and `y` in it: near enough where it's asked for a million times.
#[inline]
fn mist(tile: &[f32], x: f32, y: f32) -> f32 {
    tile[(tiled(y) << 8) | tiled(x)]
}

#[inline(always)]
fn tiled(v: f32) -> usize {
    ((v + 4096.0) as i32 & 255) as usize
}

/// What there is of an ink, 0 to 1, all over the bill.
struct Plate(Vec<f32>);

impl Plate {
    fn blank() -> Plate {
        Plate(vec![0.0; ACROSS * DOWN])
    }

    /// What `draw` draws in white.
    fn of(s: &mut Stage, draw: impl FnOnce(&mut Stage)) -> Plate {
        s.ground([0, 0, 0]);
        draw(s);
        Plate(s.pixels().as_chunks::<4>().0.iter().map(|p| f32::from(p[1]) / 255.0).collect())
    }

    /// `path` and everything within `r` units of it: itself, stamped all round itself.
    fn round(s: &mut Stage, path: &Path, r: f32) -> Plate {
        Plate::of(s, |s| (0..18).map(|i| i as f32 / 18.0 * TAU).for_each(|a| s.fill(path, &Map::shift(a.cos() * r, a.sin() * r), [255; 3])))
    }

    /// What's left of it a texel and a half in from its edge.
    fn within(&self) -> Plate {
        let mut out = Plate::blank();
        for i in 2 * ACROSS + 2..ACROSS * DOWN - 2 * ACROSS - 2 {
            if self.0[i] > 0.0 {
                let near = [i - 1, i + 1, i - ACROSS, i + ACROSS].into_iter().fold(self.0[i], |m, i| m.min(self.0[i]));
                let far = [i - 2, i + 2, i - 2 * ACROSS, i + 2 * ACROSS, i - ACROSS - 1, i - ACROSS + 1, i + ACROSS - 1, i + ACROSS + 1].into_iter().fold(1.0f32, |m, i| m.min(self.0[i]));
                out.0[i] = near.min(0.5 + far * 0.5);
            }
        }
        out
    }
}

/// The whole of a number that isn't less than 0, without asking the C library, which is where `floor` goes.
#[inline(always)]
fn whole(v: f32) -> i32 {
    v as i32
}

/// The whole number nearest to one that isn't millions, in two sums: so that it's done for many at a time.
#[inline(always)]
fn nearest(v: f32) -> f32 {
    const MOST: f32 = 12_582_912.0;
    (v + MOST) - MOST
}

/// Lines `pitch` apart, `tone` of the paper covered: how much of the place `at` along them is, where a unit's `fine` pixels.
#[inline]
fn ruled(at: f32, pitch: f32, tone: f32, fine: f32) -> f32 {
    let k = at / pitch;
    let d = (k - nearest(k)).abs() * pitch;
    let half = tone * pitch * 0.5;
    // Past half way it's the paper that's the line.
    if tone >= 0.985 { 1.0 } else { ((half - d) * fine + 0.5).clamp(0.0, 1.0) * (half * fine * 2.2).min(1.0) }
}

/// Where the light's from, for all that's engraved: over your left shoulder.
const LAMP: [f32; 3] = [-0.50, -0.62, 0.60];

fn toned(n: [f32; 3]) -> f32 {
    let lit = n[0] * LAMP[0] + n[1] * LAMP[1] + n[2] * LAMP[2];
    ((0.70 - lit) * 0.86).clamp(0.0, 0.84)
}

/// A finger, or what's put together like one: round, from one place to another, as thick at each as that.
#[derive(Clone, Copy)]
struct Limb {
    a: P,
    b: P,
    ra: f32,
    rb: f32,
}

/// Something cut in the block over whatever was there: `of` says, for a place, how much of it's in the thing, and how much of that's ink.
fn engraved(ink: &mut Plate, [x0, y0, x1, y1]: [f32; 4], of: impl Fn(f32, f32) -> (f32, f32)) {
    let (from, to) = (((x0 * FINE).max(0.0) as usize, (y0 * FINE).max(0.0) as usize), (((x1 * FINE).ceil() as usize).min(ACROSS), ((y1 * FINE).ceil() as usize).min(DOWN)));
    for y in from.1..to.1 {
        for x in from.0..to.0 {
            let (there, black) = of((x as f32 + 0.5) / FINE, (y as f32 + 0.5) / FINE);
            if there > 0.0 {
                let p = &mut ink.0[y * ACROSS + x];
                *p = lerp(*p, black, there);
            }
        }
    }
}

impl Limb {
    /// It, lines round it like hoops, thick where it's in its own shade, and a line all round its outside.
    fn cut(&self, ink: &mut Plate, pitch: f32, m: &Map) {
        let (a, b) = (m.at(self.a), m.at(self.b));
        let grow = (m.0[0] * m.0[4] - m.0[1] * m.0[3]).abs().sqrt();
        let (ra, rb) = (self.ra * grow, self.rb * grow);
        let far = ra.max(rb) + 3.0;
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let long = dx.hypot(dy).max(1e-3);
        let along = (dx / long, dy / long);
        engraved(ink, [a.0.min(b.0) - far, a.1.min(b.1) - far, a.0.max(b.0) + far, a.1.max(b.1) + far], |x, y| {
            let p = (x - a.0, y - a.1);
            let s = p.0 * along.0 + p.1 * along.1;
            let k = (s / long).clamp(0.0, 1.0);
            let r = lerp(ra, rb, k);
            let off = (p.0 - dx * k, p.1 - dy * k);
            let d = off.0.hypot(off.1) - r;
            let there = (0.5 - (d - 1.0) * FINE).clamp(0.0, 1.0);
            if there <= 0.0 {
                return (0.0, 0.0);
            }
            let q = ((d + r) / r).clamp(0.0, 1.0);
            let up = (1.0 - q * q).sqrt();
            let l = (d + r).max(1e-3);
            let tone = toned([off.0 / l * q, off.1 / l * q, up]);
            let line = 0.9 + tone * 1.5;
            let edge = ((d + line) * FINE + 0.5).clamp(0.0, 1.0);
            (there, edge.max(ruled(s - up * r * 0.55, pitch, if tone < 0.07 { 0.0 } else { tone }, FINE)))
        });
    }
}

/// A printer's hand, pointing: a coat's sleeve, a cuff with a stud in it, and a fist with one finger out. Its own units are the bill's, 150 of
/// them from its elbow to the end of its finger, which is at (150, 24).
fn hand(ink: &mut Plate, m: &Map) {
    let back = m.inverse();
    let [x0, y0, x1, y1] = Path::rect(-6.0, -8.0, 164.0, 100.0).moved(m).bounds();
    // Cloth, and what's under it: each a tube, seen from the side.
    let mut tube = |x0t: f32, x1t: f32, top: f32, low: f32, dark: f32, pitch: f32, flare: f32| {
        engraved(ink, [x0, y0, x1, y1], |x, y| {
            let (u, v) = back.at((x, y));
            let k = (u - x0t) / (x1t - x0t);
            let (mid, r) = ((top + low) / 2.0, (low - top) / 2.0 + flare * k.clamp(0.0, 1.0));
            let d = ((v - mid).abs() - r).max((u - x1t).max(x0t - u));
            let there = (0.5 - (d - 1.0) * FINE).clamp(0.0, 1.0);
            if there <= 0.0 {
                return (0.0, 0.0);
            }
            let q = ((v - mid) / r).clamp(-1.0, 1.0);
            let up = (1.0 - q * q).sqrt();
            let tone = (toned([0.0, q, up]) * 0.8 + dark).clamp(0.0, 0.88);
            let edge = ((d + 0.9 + tone) * FINE + 0.5).clamp(0.0, 1.0);
            (there, edge.max(ruled(u - up * 4.0, pitch, tone, FINE)))
        });
    };
    tube(0.0, 30.0, 8.0, 74.0, 0.46, 3.2, 2.0);
    tube(28.0, 43.0, 11.0, 71.0, 0.0, 3.6, 1.0);
    let limb = |a: P, b: P, ra: f32, rb: f32| Limb { a, b, ra, rb };
    // The heel of it, narrow at the wrist; the fingers that aren't pointing, the little one first; the one that is; and the thumb over them.
    for (l, pitch) in [
        (limb((63.0, 41.5), (79.0, 44.5), 20.5, 27.0), 3.4),
        (limb((66.0, 66.0), (87.0, 66.5), 8.5, 7.6), 3.0),
        (limb((68.0, 53.0), (95.0, 53.5), 9.2, 8.4), 3.0),
        (limb((70.0, 39.0), (99.0, 39.5), 9.6, 8.8), 3.0),
        (limb((66.0, 25.0), (142.0, 24.5), 10.4, 6.6), 3.0),
        (limb((59.0, 30.0), (77.0, 38.5), 10.0, 8.8), 3.0),
        (limb((77.0, 38.5), (98.0, 35.0), 8.4, 6.4), 3.0),
    ] {
        l.cut(ink, pitch, m);
    }
    // Its nail, and the stud.
    let nail = Limb { a: (137.0, 21.5), b: (143.0, 22.0), ra: 2.6, rb: 2.6 };
    let stud = Limb { a: (35.0, 52.0), b: (35.1, 52.0), ra: 3.4, rb: 3.4 };
    for l in [nail, stud] {
        l.cut(ink, 9.0, m);
    }
}

/// The fan's frame: a box with a round hole in it, four screws, and the wall of the hole going back into the paper.
fn frame(ink: &mut Plate, seed: u32) {
    let (cx, cy) = FAN;
    engraved(ink, [cx - HALF - 3.0, cy - HALF - 3.0, cx + HALF + 3.0, cy + HALF + 3.0], |x, y| {
        let (u, v) = (x - cx, y - cy);
        let r = u.hypot(v);
        // How far in from its outside: round at the corners.
        let (qx, qy) = (u.abs() - (HALF - 13.0), v.abs() - (HALF - 13.0));
        let d = 13.0 - (qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0));
        let there = (d * FINE + 0.5).clamp(0.0, 1.0) * ((r - BORE) * FINE + 0.5).clamp(0.0, 1.0);
        if there <= 0.0 {
            return (0.0, 0.0);
        }
        let edge = |far: f32, wide: f32| ((wide - far.abs()) * FINE + 0.5).clamp(0.0, 1.0);
        let mut black = edge(d, 2.4).max(edge(r - BORE, 1.7));
        let facing = (u * LAMP[0] + v * LAMP[1]) / r.max(1.0);
        if d < 8.0 && r > BORE + 2.0 {
            // Its rounded edge: bright towards the light and nearly black away from it.
            let side = if u.abs() > v.abs() { u.signum() * LAMP[0] } else { v.signum() * LAMP[1] };
            black = black.max(ruled(d, 2.6, if side > 0.0 { 0.10 } else { 0.72 }, FINE)).max(edge(d - 8.0, 0.8));
        } else if r < BORE + 5.5 {
            // The lip of the hole, which faces the other way.
            black = black.max(ruled(r, 1.9, if facing > 0.12 { 0.66 } else { 0.0 }, FINE)).max(edge(r - BORE - 5.5, 0.7));
        } else {
            // Its face, ruled straight across, darker where it goes down to the lip.
            let deep = 1.0 - ((r - BORE - 5.5) / 26.0).clamp(0.0, 1.0);
            let tone = 0.40 + 0.30 * deep - 0.26 * facing + 0.05 * (cloud(x * 3.0, y * 3.0, 256.0) - 0.5);
            black = black.max(ruled((u + v) * FRAC_1_SQRT_2, 3.2, tone.clamp(0.08, 0.86), FINE));
        }
        (there, black)
    });
    // A screw in each corner: countersunk, crossed, and none of them turned as far as the next.
    for i in 0..4u32 {
        let at = (cx + if i & 1 == 0 { 18.0 - HALF } else { HALF - 18.0 }, cy + if i & 2 == 0 { 18.0 - HALF } else { HALF - 18.0 });
        let turn = chance(seed, 40 + i) * PI;
        let (s, c) = turn.sin_cos();
        engraved(ink, [at.0 - 15.0, at.1 - 15.0, at.0 + 15.0, at.1 + 15.0], |x, y| {
            let (u, v) = (x - at.0, y - at.1);
            let r = u.hypot(v);
            let there = ((13.0 - r) * FINE + 0.5).clamp(0.0, 1.0);
            let line = |far: f32, wide: f32| ((wide - far.abs()) * FINE + 0.5).clamp(0.0, 1.0);
            let facing = (u * LAMP[0] + v * LAMP[1]) / r.max(1.0);
            let sunk = if r > 10.0 { line(r - 11.5, 0.6 + (facing + 0.3).max(0.0) * 2.2) } else { 0.0 };
            let q = (r / 10.0).min(1.0);
            let tone = toned([u / 10.0 * 0.9, v / 10.0 * 0.9, (1.0 - q * q * 0.8).sqrt()]);
            let head = line(r - 9.6, 1.0).max(if r < 9.6 { ruled(u * 0.7 - v * 0.7, 2.7, tone, FINE) } else { 0.0 });
            let (a, b) = (u * c + v * s, v * c - u * s);
            let slot = line(a, 1.5).min(line(b, 6.4)).max(line(b, 1.5).min(line(a, 6.4)));
            (there, sunk.max(head).max(slot))
        });
    }
}

/// A star, for a star: its five points folded down the middle, one side of each in the shade.
fn star(ink: &mut Plate, red: &mut Plate, (cx, cy): P, r: f32) {
    let of = |x: f32, y: f32| -> (f32, usize, f32) {
        // Everything's one of ten slices, half of them the others turned over.
        let (u, v) = (x - cx, y - cy);
        let a = (v.atan2(u) + PI / 2.0).rem_euclid(TAU) / (TAU / 10.0);
        let n = (a as usize).min(9);
        let within = if n % 2 == 0 { a.fract() } else { 1.0 - a.fract() } * TAU / 10.0;
        let far = u.hypot(v);
        // The line from its point to the corner between two: how far this side of that.
        let (px, py) = (far * within.cos(), far * within.sin());
        let (ix, iy) = (r * 0.40 * (TAU / 10.0).cos(), r * 0.40 * (TAU / 10.0).sin());
        let (ex, ey) = (ix - r, iy);
        let l = ex.hypot(ey);
        (((px - r) * ey - py * ex) / -l, n, far)
    };
    let boxed = [cx - r - 2.0, cy - r - 2.0, cx + r + 2.0, cy + r + 2.0];
    engraved(red, boxed, |x, y| ((of(x, y).0 * FINE + 0.5).clamp(0.0, 1.0), 1.0));
    engraved(ink, boxed, |x, y| {
        let (d, n, far) = of(x, y);
        let there = ((d + 1.2) * FINE + 0.5).clamp(0.0, 1.0);
        let mid = (n as f32 + 0.5) * TAU / 10.0 - PI / 2.0;
        let way = if n % 2 == 0 { 1.0 } else { -1.0 };
        // Which way that half faces: off to the side of its own fold.
        let side = mid + way * PI / 2.0;
        let shade = -(side.cos() * LAMP[0] + side.sin() * LAMP[1]) * 0.8 + 0.12;
        let fold = ((d - 0.4) * FINE + 0.5).clamp(0.0, 1.0);
        (there, (1.0 - fold).max(ruled(far, 2.9, if shade > 0.3 { shade.min(0.72) } else { 0.0 }, FINE)))
    });
}

/// How much of an ink never got there: maple has dents in it, and paper's never flat.
fn missed(tile: &[f32], x: usize, y: usize, seed: u32) -> f32 {
    let (u, v) = (x as f32, y as f32);
    let far = (seed % 97) as f32 * 37.0;
    let patch = mist(tile, u * 0.776 + far, v * 0.776) * 0.55 + mist(tile, u * 3.46, v * 3.46 + far) * 0.45;
    let salt = chance(y as u32, x as u32 ^ seed);
    let speck = if salt > 0.992 { 0.7 } else { 0.0 };
    if patch < 0.42 {
        return speck;
    }
    let grain = mist(tile, u * 0.12 + far, v * 2.3);
    let bare = smooth((patch - 0.60) / 0.20) * if salt > 0.42 { 0.85 } else { 0.25 };
    let streak = smooth((grain - 0.74) / 0.12) * 0.5 * smooth((patch - 0.42) / 0.2);
    bare.max(streak).max(speck)
}

/// The bill as it's printed: the paper, and both plates once they're cut.
struct Bill {
    seed: u32,
    red: Vec<u8>,
    ink: Vec<u8>,
    /// How light the paper is there, 255 as it was bought; and how much of it there is.
    paper: Vec<u8>,
    there: Vec<u8>,
    /// What's on it so far, blue first; and how many of its inks that is.
    px: Vec<[u8; 4]>,
    printed: usize,
    /// How far out the red is, to the left and up, in the plate's own pixels.
    out: (isize, isize),
    /// As much as there is of what it'll be next, and how many that has.
    next: (Vec<[u8; 4]>, usize),
    /// The plates, while they're being cut.
    cutting: Option<Box<Cutting>>,
}

/// The plates on the bench, and how far they've got: a job a picture, as they aren't wanted until there's been a look at the blank paper.
struct Cutting {
    s: Stage,
    job: usize,
    face: Path,
    ink: Plate,
    red: Plate,
    letters: Plate,
    shade: Plate,
    line: Plate,
    clear: Plate,
}

/// The star's own line on the bill: how tall its letters are, and where their tops are; and which rows of the plates that's all in.
const STAR: (f32, f32) = (102.0, 294.0);
const STAR_ROWS: std::ops::Range<usize> = 424..668;
/// How many rows the ink's worn away on, or a print's put together, at one go.
const AT_ONCE: usize = 56;

impl Bill {
    /// The paper: nothing's on it yet.
    fn new(seed: u32) -> Bill {
        let all = ACROSS * DOWN;
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let (mut paper, mut there, mut px) = (vec![0; all], vec![0; all], vec![[0; 4]; all]);
        let [l, top, w, h] = BILL;
        let tile = clouds();
        // Folded in four once, to go under somebody's arm.
        let fold = |d: f32| if d.abs() < 1.6 { if d < 0.0 { 0.05 } else { -0.07 } } else { 0.0 };
        // Where in the clouds each column is, for each way they're used.
        let across: Vec<(f32, [usize; 3], f32)> = (0..ACROSS).map(|x| (x as f32 + 0.5) / FINE).map(|u| (u, [tiled(u * 1.3), tiled(u * 5.0 + 90.0), tiled(u * 0.64)], fold(u - 322.0))).collect();
        for y in 0..DOWN {
            let v = (y as f32 + 0.5) / FINE;
            let rows = [tiled(v * 5.0), tiled(v * 1.4), tiled(v * 0.64 + 32.0)].map(|r| &tile[r << 8..][..256]);
            let (from_side, folded) = ((v - top).min(top + h - v), fold(v - 241.0));
            if from_side < -2.0 {
                continue;
            }
            // Never the same speck twice, and no more than one sum for each.
            let mut speck = (y as u32).wrapping_mul(0x9e37_79b1);
            for (x, (u, at, fold)) in across.iter().enumerate() {
                let edge = (u - l).min(l + w - u).min(from_side);
                if edge < -2.0 {
                    continue;
                }
                let i = y * ACROSS + x;
                let edge = if edge < 3.0 { edge + (mist(tile, u * 4.0, v * 4.0) - 0.5) * 2.4 } else { edge };
                there[i] = byte(edge * FINE + 0.5);
                if there[i] == 0 {
                    continue;
                }
                let fibre = rows[0][at[0]] * 0.6 + rows[1][at[1]] * 0.4 - 0.5;
                let old = if edge < 34.0 { smooth(1.0 - edge / 34.0) * 0.10 } else { 0.0 } + smooth((rows[2][at[2]] - 0.55) * (1.0 / 0.3)) * 0.05;
                speck = speck.wrapping_mul(0x0019_660d).wrapping_add(0x3c6e_f35f);
                let k = 0.98 + fibre * 0.05 + ((speck >> 16) as f32 * (1.0 / 65536.0) - 0.5) * 0.03 - old + fold + folded;
                paper[i] = byte(k);
                let k = k.min(1.0) * f32::from(there[i]) * (1.0 / 255.0);
                px[i] = [(f32::from(STOCK[2]) * k) as u8, (f32::from(STOCK[1]) * k) as u8, (f32::from(STOCK[0]) * k) as u8, there[i]];
            }
        }
        Bill { seed, red: Vec::new(), ink: Vec::new(), paper, there, px, printed: 0, out: [(3, 2), (-3, 2), (3, -2), (-2, -3)][seed as usize % 4], next: (Vec::new(), 1), cutting: None }
    }

    /// The next job there is on the plates; and whether that was the last.
    fn cut(&mut self) -> bool {
        const WHITE: Rgb = [255; 3];
        if !self.red.is_empty() && self.cutting.is_none() {
            return true;
        }
        let seed = self.seed;
        let on = self.cutting.get_or_insert_with(|| {
            let blank = || Plate(Vec::new());
            Box::new(Cutting { s: Stage::new(ACROSS, DOWN), job: 0, face: Path::default(), ink: blank(), red: blank(), letters: blank(), shade: blank(), line: blank(), clear: blank() })
        });
        let s = &mut on.s;
        let cx = FAN.0;
        match on.job {
            0 => {
                // The star's as wide as the bill, or as tall as there's room for.
                let (path, wide) = big(&t::TONIGHT_STAR.t().to_uppercase());
                let narrow = (480.0 / (wide * STAR.0)).min(1.08);
                on.face = path.moved(&Map([STAR.0 * narrow, 0.0, cx - 4.0 - wide * STAR.0 * narrow / 2.0, 0.0, STAR.0, STAR.1]));
                on.ink = Plate::of(s, |s| {
                    // What's over the star, as wide as the tacks leave.
                    let text = t::TONIGHT.t().to_uppercase();
                    let cast = cast_for(&text, &GOTHIC);
                    let plain = word(cast, &text, 0.0);
                    let cap = (460.0 / plain.wide.max(0.1)).min(35.0);
                    let n = text.chars().count().max(2) as f32 - 1.0;
                    let track = ((460.0 / cap - plain.wide) / n).clamp(0.0, 0.16);
                    s.say(&word(cast, &text, track), (cx, 60.0 + (35.0 - cap) / 2.0), cap, Set::Middle, WHITE);
                    // And what's under it.
                    let text = t::TONIGHT_UNDER.t();
                    let w = word(cast_for(text, &SMALL), text, 0.03);
                    s.say(&w, (cx, 407.0), (470.0 / w.wide.max(0.1)).min(14.2), Set::Middle, WHITE);
                });
            }
            1 => on.letters = Plate::of(s, |s| s.fill(&on.face, &Map::ID, WHITE)),
            2 => on.shade = Plate::of(s, |s| s.fill(&pulled(&on.face, 8.0, 8.0), &Map::ID, WHITE)),
            3 => on.line = Plate::round(s, &on.face, 1.6),
            4 => on.clear = Plate::round(s, &on.face, 4.2),
            5 => {
                // The star's letters are red, with a black line round them, and a black shade standing clear of that.
                on.red = on.letters.within();
                for i in STAR_ROWS.start * ACROSS..STAR_ROWS.end * ACROSS {
                    let (red, line) = (on.red.0[i], on.line.0[i]);
                    on.ink.0[i] = on.ink.0[i].max(line - red).max(on.shade.0[i] - on.clear.0[i].max(line));
                }
                (on.letters, on.shade, on.line, on.clear) = (Plate(Vec::new()), Plate(Vec::new()), Plate(Vec::new()), Plate(Vec::new()));
            }
            6 => frame(&mut on.ink, seed),
            7 => hand(&mut on.ink, &Map([0.92, 0.0, 72.0, 0.0, 0.92, 167.0])),
            8 => {
                hand(&mut on.ink, &Map([-0.92, 0.0, 568.0, 0.0, 0.92, 167.0]));
                for at in [(141.0, 128.0), (499.0, 128.0), (141.0, 265.0), (499.0, 265.0)] {
                    star(&mut on.ink, &mut on.red, at, 24.5);
                }
            }
            _ => {
                // Some of it never gets there, and where the paper's been folded it's cracked.
                let from = self.red.len();
                let tile = clouds();
                for i in from..(from + 4 * AT_ONCE * ACROSS).min(ACROSS * DOWN) {
                    let (x, y) = (i % ACROSS, i / ACROSS);
                    let left = |ink: f32, seed: u32, most: f32| {
                        if ink <= 0.0 {
                            return 0;
                        }
                        let fold = ((x as f32 + 0.5) / FINE - 322.0).abs().min(((y as f32 + 0.5) / FINE - 241.0).abs());
                        let worn = if fold < 1.4 { 0.35 * chance(x as u32, 3 + y as u32) + 0.2 } else { 0.0 };
                        (ink.min(1.0) * (1.0 - missed(tile, x, y, seed).max(worn) * most) * 255.0 + 0.5) as u8
                    };
                    let (red, ink) = (left(on.red.0[i], seed.wrapping_add(7), 0.9), left(on.ink.0[i], seed.wrapping_add(91), 0.75));
                    self.red.push(red);
                    self.ink.push(ink);
                }
                if self.red.len() == ACROSS * DOWN {
                    self.cutting = None;
                    return true;
                }
            }
        }
        on.job += 1;
        false
    }

    /// A place on it with so many of its inks on, blue first. What's printed is pressed in, too: there's light on the far side of it.
    fn printed_at(&self, i: usize, inks: usize) -> [u8; 4] {
        if self.there[i] == 0 {
            return [0; 4];
        }
        let of = |i: usize| {
            // The plates mightn't be cut yet: there's nothing on it, then.
            let red = if inks > 0 { self.red.get(i.wrapping_add_signed(self.out.0 + self.out.1 * ACROSS as isize)).copied().unwrap_or(0) } else { 0 };
            let ink = if inks > 1 { self.ink.get(i).copied().unwrap_or(0) } else { 0 };
            (f32::from(red) / 255.0, f32::from(ink) / 255.0)
        };
        let ((red, ink), a, b) = (of(i), of(i + ACROSS + 1), of(i.saturating_sub(ACROSS + 1)));
        let paper = f32::from(self.paper[i]) / 255.0 * (1.0 + (a.0.max(a.1) - b.0.max(b.1)) * 0.09);
        let there = f32::from(self.there[i]) / 255.0;
        let of = |c: usize| {
            let one = f32::from(STOCK[c]) * paper * (1.0 - red * (1.0 - f32::from(RED[c]) / 246.0));
            (lerp(one, f32::from(INK[c]) * (1.0 - red * 0.3), ink) * there).clamp(0.0, 255.0) as u8
        };
        [of(2), of(1), of(0), self.there[i]]
    }

    /// It with so many of its inks on, now; and if there's `time`, some of the way to having the next on it, before that's wanted.
    fn print(&mut self, inks: usize, time: bool) {
        while self.printed < inks {
            while !self.cut() {}
            self.ahead(DOWN);
            std::mem::swap(&mut self.px, &mut self.next.0);
            self.next.0.clear();
            self.printed = self.next.1;
            self.next.1 += 1;
        }
        if self.printed >= 2 {
            // That's the last there is to print.
            (self.next.0, self.red, self.ink, self.paper, self.there) = Default::default();
        } else if time && self.cut() {
            self.ahead(AT_ONCE);
        }
    }

    /// So many more rows of what it'll be next.
    fn ahead(&mut self, rows: usize) {
        let mut next = std::mem::take(&mut self.next.0);
        let from = next.len();
        next.extend((from..(from + rows * ACROSS).min(ACROSS * DOWN)).map(|i| self.printed_at(i, self.next.1)));
        self.next.0 = next;
    }
}

// --- The fan -------------------------------------------------------------------------------------------------------------------------------

/// How it's kept: how dark it is, and how much red there is, all the way from one blade to the next, at each distance out.
const COLS: usize = 224;
const ROWS: usize = 130;
const ROW: f32 = 0.5;

struct Fan {
    /// Standing still: how dark, and how red.
    still: Vec<[f32; 2]>,
    /// As it's turning now: as far round as it goes while it's looked at, all at once. And how much more of each the next place has.
    now: Vec<[f32; 4]>,
    turn: f32,
    /// How far out its red is, to the left and up, in units.
    out: P,
    /// The label on its hub: its black and its red.
    label: Vec<[u8; 2]>,
}

/// How many places are worked out at once.
const MANY: usize = 16;

/// How big the label's kept, and how fine.
const LABEL: usize = 160;
const LABEL_FINE: f32 = 2.0;

impl Fan {
    fn new(out: P) -> Fan {
        let mut still = vec![[0.0; 2]; COLS * ROWS];
        for row in 0..ROWS {
            let r = HUB + row as f32 * ROW;
            let far = ((r - HUB) / (TIP - HUB)).clamp(0.0, 1.0);
            // How much of the way to the next one a blade takes, and how far back it's swept.
            let wide = 0.86 - 0.10 * (far * PI).sin() - 0.05 * far;
            let back = 0.62 * far * far + 0.10 * far;
            let unit = r * TAU / BLADES as f32;
            for col in 0..COLS {
                let k = ((col as f32 + 0.5) / COLS as f32 + back).rem_euclid(1.0);
                let i = row * COLS + col;
                if k > wide || r > TIP {
                    // Between two of them it's dark.
                    still[i][0] = if r > TIP { 1.0 } else { 0.90 };
                    continue;
                }
                let f = k / wide;
                let edge = (k.min(wide - k) * unit).min(TIP - r);
                // It's turned like a propeller's: from its front edge, in the light, down to its back one.
                let tone = 0.80 * (1.0 - f).powf(1.25) + 0.30 * (1.0 - smooth(far * 5.0)) + 0.10 * smooth((far - 0.8) * 5.0) - 0.06;
                let dark = if edge < 1.5 { 1.0 } else { tone.clamp(0.0, 0.84) };
                let shine = smooth(1.0 - ((f - 0.80) / 0.085).abs()) * smooth(far * 6.0 - 0.4) * smooth((1.0 - far) * 7.0);
                still[i] = [dark, 1.0 - shine * 0.92];
            }
        }
        let mut s = Stage::new(LABEL, LABEL);
        let each = LABEL as f32 / LABEL_FINE;
        let k = crate::feed::motion::TALL / each;
        let cap = HUB * 0.6;
        let m = put((each / 2.0 - WIDE * cap / 2.0) * k, (each / 2.0 - 0.62 * cap) * k, cap * k, 0.0);
        s.ground([0, 0, 0]);
        s.fill(&logo().all, &m, [0, 255, 0]);
        s.fill(&logo().drop, &m, [255, 0, 0]);
        let label = s.pixels().as_chunks::<4>().0.iter().map(|p| [p[1], p[2]]).collect();
        Fan { now: vec![[0.0; 4]; COLS * ROWS], still, turn: 0.0, out, label }
    }

    /// Turned to `turn` (radians), having come `far` of them while it was looked at.
    fn at(&mut self, turn: f32, far: f32) {
        self.turn = turn.rem_euclid(TAU);
        let n = (far / TAU * (BLADES * COLS) as f32).clamp(0.0, COLS as f32 * 0.9) as usize + 1;
        for (still, now) in self.still.as_chunks::<COLS>().0.iter().zip(self.now.as_chunks_mut::<COLS>().0) {
            // What's gone past each place since: from there on to what was there first.
            let mut sum = still[..n].iter().fold([0.0f32; 2], |s, v| [s[0] + v[0], s[1] + v[1]]);
            let share = 1.0 / n as f32;
            for i in 0..COLS {
                let (come, gone) = (still[if i + n < COLS { i + n } else { i + n - COLS }], still[i]);
                let more = [come[0] - gone[0], come[1] - gone[1]];
                now[i] = [sum[0] * share, sum[1] * share, more[0] * share, more[1] * share];
                sum = [sum[0] + more[0], sum[1] + more[1]];
            }
        }
    }

    /// How much red there is at each of a few places on the bill, each so far from the fan's middle, and how much black, where a unit's `fine`
    /// pixels. Done a step at a time for all of them, which is how it's quick.
    #[inline]
    fn inks(&self, at: &[[f32; 3]], fine: f32) -> ([f32; MANY], [f32; MANY]) {
        let zero = [0.0f32; MANY];
        let (mut xs, mut ys, mut r, mut a) = (zero, zero, zero, zero);
        let (mut r2, mut a2, mut shade) = (zero, zero, zero);
        for (i, p) in at.iter().take(MANY).enumerate() {
            (xs[i], ys[i]) = (p[0], p[1]);
        }
        for i in 0..MANY {
            r[i] = (xs[i] * xs[i] + ys[i] * ys[i]).sqrt();
        }
        for i in 0..MANY {
            a[i] = angle(ys[i], xs[i]);
        }
        for i in 0..MANY {
            let over = 1.0 / r[i].max(1.0);
            // The red's plate is a little to one side of it: near enough for a move so small.
            r2[i] = r[i] + (xs[i] * self.out.0 + ys[i] * self.out.1) * over;
            a2[i] = a[i] + (xs[i] * self.out.1 - ys[i] * self.out.0) * over * over;
            let facing = (xs[i] * LAMP[0] + ys[i] * LAMP[1]) * over;
            // The side it's lit from is in the frame's shadow, and the far side's further from the light.
            shade[i] = 0.55 * smooth((r[i] - (BORE - 26.0)) * (1.0 / 24.0)) * smooth(facing * 1.5) - 0.12 * facing;
        }
        let look = |a: f32, r: f32, which: usize| {
            let row = (((r - HUB).max(0.0) * (1.0 / ROW)) as i32 as usize).min(ROWS - 1);
            let k = (a - self.turn) * (BLADES as f32 / TAU) + 2.0 * BLADES as f32;
            let k = (k - whole(k) as f32) * COLS as f32;
            let i = whole(k);
            let v = &self.now[row * COLS + (i as usize).min(COLS - 1)];
            v[which] + v[which + 2] * (k - i as f32)
        };
        let (mut dark, mut reds) = (zero, zero);
        for i in 0..MANY {
            dark[i] = look(a[i], r[i], 0);
            reds[i] = look(a2[i], r2[i], 1);
        }
        for i in 0..MANY {
            // What's as dark as between two blades stays that.
            let shaded = (dark[i] + shade[i]).clamp(0.0, 0.88);
            dark[i] = if dark[i] > 0.88 { dark[i] } else { shaded };
        }
        for i in 0..MANY {
            dark[i] = ruled(r[i], PITCH, dark[i], fine) * ((BORE - r[i]) * fine + 0.5).clamp(0.0, 1.0);
            let red = ruled(r2[i] + PITCH * 0.5, PITCH, reds[i], fine);
            reds[i] = if r2[i] < HUB + 1.0 || r2[i] > TIP { 0.0 } else { red };
        }
        for i in 0..at.len().min(MANY) {
            if r[i] < HUB {
                (reds[i], dark[i]) = self.hub(xs[i], ys[i], r[i], fine);
            }
        }
        (reds, dark)
    }

    fn hub(&self, x: f32, y: f32, r: f32, fine: f32) -> (f32, f32) {
        let line = |far: f32, wide: f32| ((wide - far.abs()) * fine + 0.5).clamp(0.0, 1.0);
        let facing = (x * LAMP[0] + y * LAMP[1]) / r.max(1.0);
        let rim = line(r - HUB, 1.6).max(line(r - HUB + 3.6, 1.0 - facing * 1.6)).max(line(r - HUB + 7.4, 0.5));
        let (s, c) = self.turn.sin_cos();
        let look = |x: f32, y: f32, which: usize| {
            let at = |v: f32| (v * LABEL_FINE + LABEL as f32 / 2.0 - 0.5).clamp(0.0, LABEL as f32 - 1.01);
            let (u, v) = (at(x * c + y * s), at(y * c - x * s));
            let (i, j) = (u as usize, v as usize);
            let p = |i: usize, j: usize| f32::from(self.label[j * LABEL + i][which]);
            let (fu, fv) = (u - i as f32, v - j as f32);
            lerp(lerp(p(i, j), p(i + 1, j), fu), lerp(p(i, j + 1), p(i + 1, j + 1), fu), fv) / 255.0
        };
        (look(x + self.out.0 * 0.6, y + self.out.1 * 0.6, 1), rim.max(look(x, y, 0)))
    }
}

/// atan2, near enough: a few ten-thousandths of a radian out.
#[inline]
fn angle(y: f32, x: f32) -> f32 {
    let (a, b) = (x.abs(), y.abs());
    let k = a.min(b) / a.max(b).max(1e-9);
    let q = k * k;
    let r = ((-0.046_496_47 * q + 0.159_314_22) * q - 0.327_622_76) * q * k + k;
    let r = if b > a { PI / 2.0 - r } else { r };
    let r = if x < 0.0 { PI - r } else { r };
    if y < 0.0 { -r } else { r }
}

/// How far it's turned by `t`, in whole turns, and how many a second that is.
fn turned(t: f32) -> (f32, f32) {
    let from = ON + 0.36;
    let long = FULL - from;
    let k = span(t, from, long);
    // It has a go at it first, and doesn't get there, as they do.
    let go = 0.075 * hop(span(t, ON, 0.36).powf(0.6));
    (go + long * (k * k * k - k * k * k * k / 2.0) + (t - FULL).max(0.0), smooth(k))
}

// --- The paper -----------------------------------------------------------------------------------------------------------------------------

/// How many pieces a bill's drawn in, across and down.
const CELLS: (usize, usize) = (28, 21);
/// How far the eye is from the wall.
const EYE: f32 = 1000.0;
/// The corner that comes loose first, which way that is from the middle of the bill, how much of it goes; and how much there is to go.
const CORNER: P = (BILL[0] + BILL[2], BILL[1]);
const OUTWARD: P = (0.745, -0.667);
const LOOSE: f32 = 215.0;
const ALL: f32 = 800.0;

/// How far round the bill before it is, and the one before that: whoever puts them up is never there for long.
fn askew(turn: u32) -> [f32; 2] {
    let way = if chance(turn, 61) < 0.5 { 1.0 } else { -1.0 };
    [way * (0.030 + 0.010 * chance(turn, 62)), way * -0.034]
}

/// As far along it as this, it's only bent: it's got a shadow on it, rather than having one.
const BENT: f32 = 62.0;

/// A place on the paper: where it is on the bill; where it's got to, to the right, down, and off the wall; how much light's on it; and where
/// that is in the picture.
#[derive(Clone, Copy, Default)]
struct Knot {
    u: f32,
    v: f32,
    at: [f32; 3],
    light: f32,
    seen: P,
    /// How far along what's come loose it is, if it's on that.
    loose: f32,
}

/// What a bill's doing at a moment.
struct Draft {
    t: f32,
    /// How hard it's blowing, 0 to 1.
    wind: f32,
    /// How far in each of the tacks is, 0 to 1: top left, top right, bottom right, bottom left.
    held: [f32; 4],
    /// How far off the wall the press has it, and somebody's hands do; and how much of its light the press is in.
    knocked: f32,
    lifted: f32,
    under: f32,
    /// What's loose of it, worked out all along that from where it comes off the wall: how far out it's got, and how far up.
    bend: [(f32, f32); 65],
    loose: f32,
    /// How it's turned, as a sine and a cosine; and how far it's gone, once there's nothing to hold it.
    turn: P,
    gone: P,
}

const TACKS: [P; 4] = [(BILL[0] + TACK, BILL[1] + TACK), (BILL[0] + BILL[2] - TACK, BILL[1] + TACK), (BILL[0] + BILL[2] - TACK, BILL[1] + BILL[3] - TACK), (BILL[0] + TACK, BILL[1] + BILL[3] - TACK)];

/// When each tack's pushed in.
fn pushed(i: usize) -> f32 {
    0.03 + i as f32 * 0.075
}

/// How far in from the corner it's loose.
fn loosened(t: f32) -> f32 {
    lerp(LOOSE * out(span(t, GONE, 0.30)), ALL, span(t, OFF, PEEL).powi(2))
}

/// When each tack's out: the first by itself, and the others as what's loose gets to them.
fn pulled_out(i: usize) -> f32 {
    let (x, y) = TACKS[i & 3];
    let far = (CORNER.0 - x) * OUTWARD.0 + (CORNER.1 - y) * OUTWARD.1 - 12.0;
    if i == 1 { GONE } else { OFF + PEEL * ((far - LOOSE) / (ALL - LOOSE)).clamp(0.0, 1.0).sqrt() }
}

/// How loose each has worked itself by `t`: the first all by itself, and the others once there's a corner to pull at them.
fn worked(i: usize, t: f32) -> f32 {
    if i == 1 { smooth(span(t, GONE - 1.2, 1.2)) } else { smooth(span(t, OFF - 0.6, 0.6)) }
}

impl Draft {
    /// The bill, at `t`.
    fn new(t: f32) -> Draft {
        let since = t - GONE;
        let loose = loosened(t);
        let mut bend = [(0.0, 0.0); 65];
        if loose > 1.0 {
            // How far over the end of it is: up at once, and then never still, until it's all going. What the end does now, the rest did a
            // moment ago.
            let over = |t: f32| if t > 0.0 { 2.05 * (1.0 - (-t * 11.0).exp()) + 0.85 * (t * 2.9 * TAU).sin() * smooth(t * 5.0) + 0.30 * (t * 5.3 * TAU + 1.0).sin() * smooth(t * 3.0) } else { 0.0 };
            let off = smooth(span(t, OFF - 0.06, 0.16));
            let step = loose / 64.0;
            for i in 1..65 {
                let k = (i as f32 * step / loose.min(LOOSE)).min(1.0);
                let a = lerp(over(since - 0.08 * k).max(0.0), 1.92, off) * k.powf(0.7) * 1.3;
                bend[i] = (bend[i - 1].0 + a.cos() * step, bend[i - 1].1 + a.sin() * step);
            }
        }
        // It comes off the wall with the block, and slaps back: at each printing, and as it's put up.
        let slap = |at: f32, by: f32| if t >= at { by * rung(t - at, 4.2, 7.0) } else { 0.0 };
        // The press comes down over it, keeping the light off, and it's gone the moment it's printed.
        let under = [REDS, BLACKS].map(|at| if t < at { off(span(t, at - 0.13, 0.13)) } else { 1.0 - span(t, at, 0.07) }).into_iter().fold(0.0, f32::max);
        let free = (t - pulled_out(3)).max(0.0);
        let far = free * 900.0 + free * free * 5200.0;
        Draft {
            t,
            wind: turned(t).1,
            held: std::array::from_fn(|i| if t >= pushed(i) && t < pulled_out(i) { 1.0 - 0.6 * worked(i, t) } else { 0.0 }),
            knocked: slap(REDS, 26.0) + slap(BLACKS, 30.0),
            lifted: 40.0 * (1.0 - out(span(t, 0.0, 0.3))),
            under,
            bend,
            loose,
            turn: (0.0, 1.0),
            gone: (-far, far * 0.8),
        }
    }

    /// One that was up before it, as far round as `turn`, with so much of a `wind`.
    fn before(t: f32, turn: f32, wind: f32) -> Draft {
        Draft { t, wind, held: [1.0; 4], knocked: 0.0, lifted: 0.0, under: 0.0, bend: [(0.0, 0.0); 65], loose: 0.0, turn: turn.sin_cos(), gone: (0.0, 0.0) }
    }

    /// How far off the wall it is, but for what's loose.
    fn off(&self, u: f32, v: f32) -> f32 {
        let t = self.t;
        let (x, y) = (u - FAN.0, v - FAN.1);
        let r = x.hypot(y);
        let mut held = 1.0;
        let mut pulled = 0.0;
        for (i, at) in TACKS.iter().enumerate() {
            let d = (u - at.0).hypot(v - at.1);
            if self.held[i] > 0.0 {
                held *= 1.0 - self.held[i] * (-(d / 110.0).powi(2)).exp();
                // The paper's drawn into folds from a tack that's got something to hold.
                let a = angle(v - at.1, u - at.0);
                pulled += 4.6 * self.wind * (a * 11.0 + i as f32).sin() * (d / 60.0) * (-d / 85.0).exp();
            }
        }
        let still = 2.2 * (u * 0.021 + 1.0).sin() * (v * 0.026 + u * 0.006).sin();
        let blown = self.wind * self.wind * 52.0 * (-(r / 330.0).powi(2)).exp();
        let wave = self.wind * (3.0 + 6.0 * smooth((r - 60.0) / 260.0)) * (r * 0.046 - t * 17.0 + 1.1 * (x * 0.011 + t * 1.9).sin()).sin();
        let hit = self.knocked * (-(r / 300.0).powi(2)).exp() + self.lifted;
        held * (still + blown + wave + hit) + pulled
    }

    fn knot(&self, u: f32, v: f32) -> Knot {
        let mut z = self.off(u, v);
        let (mut x, mut y) = (u, v);
        let mut loose = 0.0;
        if self.loose > 1.0 {
            let s = self.loose - ((CORNER.0 - u) * OUTWARD.0 + (CORNER.1 - v) * OUTWARD.1);
            if s > 0.0 {
                let k = (s / self.loose * 64.0).min(63.99);
                let (a, b) = (self.bend[k as usize], self.bend[k as usize + 1]);
                let (far, up) = (lerp(a.0, b.0, k.fract()), lerp(a.1, b.1, k.fract()));
                (x, y) = (u + OUTWARD.0 * (far - s), v + OUTWARD.1 * (far - s));
                z = z * (1.0 - smooth(s / 90.0)) + up;
                loose = s;
            }
        }
        let (dx, dy) = (x - 320.0, y - 240.0);
        (x, y) = (320.0 + dx * self.turn.1 - dy * self.turn.0 + self.gone.0, 240.0 + dy * self.turn.1 + dx * self.turn.0 + self.gone.1);
        let k = EYE / (EYE - z.min(EYE * 0.7));
        Knot { u, v, at: [x, y, z], light: 1.0, seen: (320.0 + (x - 320.0) * k, 240.0 + (y - 240.0) * k), loose }
    }

    /// Whether a place in the picture's behind what's still up of it.
    fn covers(&self, (x, y): P) -> bool {
        let far = (CORNER.0 - x) * OUTWARD.0 + (CORNER.1 - y) * OUTWARD.1;
        far > self.loose + 16.0 && self.held[3] > 0.0 && x > BILL[0] + 6.0 && x < BILL[0] + BILL[2] - 6.0 && y > BILL[1] + 6.0 && y < BILL[1] + BILL[3] - 6.0
    }

    /// All of it, a row at a time.
    fn knots(&self, out: &mut Vec<Knot>) {
        let [l, top, w, h] = BILL;
        let (nx, ny) = CELLS;
        out.clear();
        for j in 0..=ny {
            for i in 0..=nx {
                out.push(self.knot(l - 3.0 + (w + 6.0) * i as f32 / nx as f32, top - 3.0 + (h + 6.0) * j as f32 / ny as f32));
            }
        }
        let lit: Vec<f32> = (0..out.len())
            .map(|n| {
                let (i, j) = (n % (nx + 1), n / (nx + 1));
                let at = |i: usize, j: usize| out[j * (nx + 1) + i].at;
                slope([at(i.saturating_sub(1), j), at((i + 1).min(nx), j), at(i, j.saturating_sub(1)), at(i, (j + 1).min(ny))])
            })
            .collect();
        let under = self.under;
        out.iter_mut().zip(lit).for_each(|(k, l)| k.light = l * vignette(k.u, k.v) - under * (0.30 + 0.75 * k.v / 480.0));
        // What's loose keeps the light off what it's over.
        let edge = hem(out);
        if edge.len() > 2 {
            // It only falls to the right and down, and no further than its last go does.
            let from = edge.iter().fold(f32::MAX, |m, n| m.min(n.seen.0));
            let low = edge.iter().fold(0.0f32, |m, n| m.max(shadow(n, -20.0, 1.0).1));
            let goes = soft(&edge);
            for k in out.iter_mut().filter(|k| k.seen.0 > from && k.seen.1 < low) {
                let past = past(&edge, k, goes);
                if past < 1.0 {
                    k.light = dimmed(k.light, past);
                }
            }
        }
    }
}

/// How many pieces across what's loose of a bill is drawn in, each so far along it: it's bent one way only, so the other way it's straight.
const WIDTHS: usize = 8;

impl Draft {
    /// What's loose, from where it's more than bent: lines across it, each a little further along than the last. `edge` is what its shadow's from.
    fn lines(&self, edge: &[Knot]) -> Vec<(f32, [Knot; WIDTHS + 1])> {
        let [l, top, r, low] = [BILL[0] - 3.0, BILL[1] - 3.0, BILL[0] + BILL[2] + 3.0, BILL[1] + BILL[3] + 3.0];
        let along = |(u, v): P| self.loose - ((CORNER.0 - u) * OUTWARD.0 + (CORNER.1 - v) * OUTWARD.1);
        // Closer together where it's bending; and one at each of the bill's own corners.
        let mut at = vec![along((r, top))];
        at.extend([(l, top), (r, low)].map(along).into_iter().filter(|s| *s > BENT));
        let mut s = BENT;
        while s < self.loose {
            at.push(s);
            s += if s < LOOSE { 5.0 } else { 36.0 };
        }
        at.sort_by(f32::total_cmp);
        let goes = soft(edge);
        at.into_iter()
            .map(|s| {
                let d = self.loose - s;
                let (x, y) = (CORNER.0 - OUTWARD.0 * d, CORNER.1 - OUTWARD.1 * d);
                // From one side of the bill to the other, that way.
                let (from, to) = (((l - x) / -OUTWARD.1).max((top - y) / OUTWARD.0), ((r - x) / -OUTWARD.1).min((low - y) / OUTWARD.0));
                // How far to each side of a place its slope's taken from: where it meets the rest, as far as that's is.
                let h = lerp(22.0, 3.0, smooth((s - BENT) / 70.0));
                let line = std::array::from_fn(|i| {
                    let k = lerp(from, to.max(from), i as f32 / WIDTHS as f32);
                    let mut n = self.knot(x - OUTWARD.1 * k, y + OUTWARD.0 * k);
                    let light = slope([(-h, 0.0), (h, 0.0), (0.0, -h), (0.0, h)].map(|by| self.knot(n.u + by.0, n.v + by.1).at));
                    n.light = light * vignette(n.u, n.v);
                    if light > -0.2 {
                        n.light = dimmed(n.light, past(edge, &n, goes));
                    }
                    n
                });
                (s, line)
            })
            .collect()
    }
}

/// How much light's on the paper where what's to its left, to its right, above it and below it is at those: 1 where it's flat on the wall.
fn slope([a, b, c, d]: [[f32; 3]; 4]) -> f32 {
    let (p, q): ([f32; 3], [f32; 3]) = (std::array::from_fn(|k| b[k] - a[k]), std::array::from_fn(|k| d[k] - c[k]));
    let n = unit([p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]]);
    (n[0] * LAMP[0] + n[1] * LAMP[1] + n[2] * LAMP[2]) / LAMP[2]
}

/// There's more light over the fan than out at the edges.
fn vignette(u: f32, v: f32) -> f32 {
    1.02 - 0.09 * ((u - 300.0) / 320.0).powi(2) - 0.07 * ((v - 190.0) / 240.0).powi(2)
}

/// So much light, where only `past` of it gets past what's loose. (See `Stock`, for how light a place is by this.)
fn dimmed(light: f32, past: f32) -> f32 {
    light * past - (BRIGHT / SLOPE - 1.0) * (1.0 - past)
}

/// A piece of the paper, all four corners of it at once: where its sides are on each row of the picture it's on, and what of the bill's there
/// and how light.
#[derive(Default)]
struct Piece {
    top: usize,
    sides: Vec<[[f32; 4]; 2]>,
    /// Whether any of it's where the fan is; and whether all of it's paper.
    turning: bool,
    whole: bool,
}

/// The first pixel whose middle isn't before `v`.
#[inline(always)]
fn first(v: f32) -> usize {
    (v.max(-0.5) + 0.499_999) as i32 as usize
}

impl Piece {
    fn lay(&mut self, four: [&Knot; 4], k: f32, h: usize) {
        let p = four.map(|n| [n.seen.0 * k, n.u, n.v, n.light]);
        let y = four.map(|n| n.seen.1 * k);
        let (top, low) = (first(y.iter().copied().fold(f32::MAX, f32::min)), first(y.iter().copied().fold(f32::MIN, f32::max)).min(h));
        self.top = top;
        self.sides.clear();
        if top >= low {
            return;
        }
        self.sides.resize(low - top, [[f32::MAX, 0.0, 0.0, 0.0], [f32::MIN, 0.0, 0.0, 0.0]]);
        for i in 0..4 {
            let j = (i + 1) & 3;
            let (a, b) = if y[i] <= y[j] { (i, j) } else { (j, i) };
            let over = 1.0 / (y[b] - y[a]).max(1e-6);
            let step: [f32; 4] = std::array::from_fn(|n| (p[b][n] - p[a][n]) * over);
            for r in first(y[a])..first(y[b]).min(h) {
                let far = r as f32 + 0.5 - y[a];
                let at: [f32; 4] = std::array::from_fn(|n| p[a][n] + step[n] * far);
                let [l, r] = &mut self.sides[r - top];
                if at[0] < l[0] {
                    *l = at;
                }
                if at[0] > r[0] {
                    *r = at;
                }
            }
        }
    }

    /// What there is of it on row `y` of a picture so wide: from which pixel, how many, what's at the first and how much that changes for each.
    #[inline]
    fn row(&self, y: usize, w: usize) -> Option<(usize, usize, [f32; 3], [f32; 3])> {
        let [l, r] = self.sides.get(y.wrapping_sub(self.top))?;
        let (from, to) = (first(l[0]), first(r[0]).min(w));
        if from >= to {
            return None;
        }
        let over = 1.0 / (r[0] - l[0]).max(1e-3);
        let step: [f32; 3] = std::array::from_fn(|i| (r[i + 1] - l[i + 1]) * over);
        let far = from as f32 + 0.5 - l[0];
        Some((from, to - from, std::array::from_fn(|i| l[i + 1] + step[i] * far), step))
    }
}

// --- The wall ------------------------------------------------------------------------------------------------------------------------------

/// What it's all up on: a fence, tarred. As much of it as there is to see round the outside of the bills.
fn fence(s: &mut Stage) {
    let tile = clouds();
    let (w, k) = (s.w, 1.0 / s.k);
    let [l, top, wide, tall] = BILL;
    for (y, row) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).enumerate() {
        let y = (y as f32 + 0.5) * k;
        for (x, p) in row.iter_mut().enumerate() {
            let x = (x as f32 + 0.5) * k;
            if (l + 40.0..l + wide - 40.0).contains(&x) && (top + 40.0..top + tall - 40.0).contains(&y) {
                continue;
            }
            let n = whole(x * (1.0 / 107.0)) as f32;
            let board = x - n * 107.0;
            let grain = mist(tile, x * 6.0 + n * 71.0, y * 0.35 + n * 40.0) * 0.6 + mist(tile, x * 14.0, y * 0.9 + n * 90.0) * 0.4;
            let gap = smooth((board.min(107.0 - board) - 1.0) / 2.5);
            let k = (0.55 + grain * 0.75 + chance(n as u32, 5) * 0.15) * (0.25 + 0.75 * gap);
            *p = [(38.0 * k) as u8, (41.0 * k) as u8, (46.0 * k) as u8, 255];
        }
    }
}

// --- The board -----------------------------------------------------------------------------------------------------------------------------

pub(in super::super) struct Tonight {
    small: bool,
    made: Option<Made>,
    knots: Vec<Knot>,
}

struct Made {
    turn: u32,
    bill: Bill,
    fan: Fan,
    /// The fence with the older bills on it; and how many inks they had when it was made.
    wall: Vec<[u8; 4]>,
    inks: usize,
}

pub(in super::super) fn new(small: bool) -> Tonight {
    Tonight { small, made: None, knots: Vec::new() }
}

impl Made {
    fn new(turn: u32) -> Made {
        let bill = Bill::new(turn);
        Made { turn, fan: Fan::new((bill.out.0 as f32 / FINE, bill.out.1 as f32 / FINE)), bill, wall: Vec::new(), inks: 0 }
    }

    /// As much as it has to be by `t`, and a little of what's next; and the wall on the stage.
    fn ready(&mut self, s: &mut Stage, t: f32, knots: &mut Vec<Knot>) {
        let bare = self.wall.len() != s.w * s.h;
        self.bill.print(if t < REDS { 0 } else if t < BLACKS { 1 } else { 2 }, !bare);
        if bare {
            fence(s);
        } else {
            s.pixels_mut().as_chunks_mut::<4>().0.copy_from_slice(&self.wall);
        }
        // What's printed on the one before can't be seen until this one's corner is up: it's done when there's nothing else to do.
        if bare || (self.inks < 2 && self.bill.printed == 2 && t > ON - 0.4) {
            self.fan.at(0.0, 0.0);
            let which = askew(self.turn).into_iter().zip(&stocks()[1..]);
            for (turn, stock) in which.take(if bare { 2 } else { 1 }).rev() {
                let draft = Draft::before(0.0, turn, 0.0);
                draft.knots(knots);
                if bare {
                    shade(s, knots);
                }
                papered(s, &draft, knots, &self.bill, &self.fan, stock, None);
            }
            self.wall.clear();
            self.wall.extend_from_slice(s.pixels().as_chunks::<4>().0);
            self.inks = self.bill.printed;
        }
    }
}

impl Board for Tonight {
    fn draw(&mut self, s: &mut Stage, _: &mut Camera, t: f32, today: &Today) {
        if self.small || s.small() {
            return little(s, t, today.turn);
        }
        // What's been printed doesn't come off: from the beginning again, it's another bill.
        if self.made.as_ref().is_some_and(|m| m.turn != today.turn || (m.bill.printed > 0 && t < REDS) || (m.bill.printed > 1 && t < BLACKS)) {
            self.made = None;
        }
        let made = self.made.get_or_insert_with(|| Made::new(today.turn));
        made.ready(s, t, &mut self.knots);
        let Made { bill, fan, .. } = made;
        let draft = Draft::new(t);
        if t >= GONE {
            // The one before it, whose fan never stopped: as it is on the wall, until there's more of it to see than a corner.
            let [askew, _] = askew(today.turn);
            if t >= OFF + 0.15 {
                fan.at((t + 0.37) * TAU, TAU / 30.0);
                let before = Draft::before(t, askew, 0.8 * smooth(span(t, OFF + 0.15, 1.1)));
                before.knots(&mut self.knots);
                papered(s, &before, &self.knots, bill, fan, &stocks()[1], Some(&draft));
            }
            let (sin, cos) = askew.sin_cos();
            for (i, at) in TACKS.iter().enumerate() {
                // It isn't over: there's one of its own that's begun to go.
                let (x, y) = (at.0 - 320.0, at.1 - 240.0);
                let shake = if i == 1 { 2.2 * smooth(span(t, UP - 1.0, 1.0)) } else { 0.0 };
                tack(s, (320.0 + x * cos - y * sin + shake * (t * 13.0 * TAU).sin(), 240.0 + y * cos + x * sin + shake * (t * 17.0 * TAU).cos()), 0.94, RUST);
            }
        }
        if t < CLEAR {
            let (turns, fast) = turned(t);
            fan.at(turns * TAU, fast * TAU / 30.0);
            draft.knots(&mut self.knots);
            shade(s, &self.knots);
            papered(s, &draft, &self.knots, bill, fan, &stocks()[0], None);
        }
        for (i, at) in TACKS.iter().enumerate() {
            let c = ENAMEL[(i as u32).wrapping_add(today.turn) as usize % ENAMEL.len()];
            if t < pushed(i) {
                continue;
            }
            if t < pulled_out(i) {
                // They go with the paper, and shake as they work themselves loose.
                let (shake, own, (x, y)) = (worked(i, t) * 2.2, i as f32, draft.knot(at.0, at.1).seen);
                tack(s, (x + shake * (t * 13.0 * TAU + own).sin(), y + shake * (t * 17.0 * TAU + own).cos()), 1.0 + 1.6 * (1.0 - span(t, pushed(i), 0.09)), c);
            } else {
                gone(s, *at, i, t - pulled_out(i), c);
            }
        }
    }
}

/// The same on a set, where a unit's a tenth of a pixel: a hand, a fan, and a tack that's gone; and it's turned, and stopped, by the time the
/// picture has to hold still. The words go over its foot, on the left.
fn little(s: &mut Stage, t: f32, turn: u32) {
    s.ground([38, 34, 32]);
    // The one before it, where the corner's come up.
    s.fill(&Path::rect(24.0, 14.0, 604.0, 454.0), &Map::ID, [150, 122, 74]);
    let up = smooth(span(t, 1.05, 0.35));
    let (l, top, r, low) = (14.0, 14.0, 620.0, 464.0);
    let (a, b) = (r - 118.0 * up, top + 100.0 * up);
    s.fill(&Path::of(vec![(l, top), (a, top), (r, b), (r, low), (l, low)]), &Map::ID, Paint::Along((0.0, 0.0), (640.0, 480.0), &[(0.0, [246, 235, 208]), (0.6, [238, 224, 192]), (1.0, [206, 188, 150])]));
    let red = t >= 0.30;
    let black = t >= 0.65;
    let (cx, cy, half) = (404.0, 226.0, 172.0);
    let spun = 1.4 * (1.0 - (1.0 - span(t, 0.8, 0.8)).powi(2)) + 0.13;
    // One of its blades, or as much of its width as from `k0` to `k1`.
    let blade = |i: usize, k0: f32, k1: f32| {
        let from = i as f32 * TAU / BLADES as f32 + spun;
        let edge = |k: f32, side: f32| {
            let r = 40.0 + 112.0 * k;
            let a = from + (0.62 * k * k + 0.10 * k) * -0.9 + side;
            (cx + a.cos() * r, cy + a.sin() * r)
        };
        let wide = |n: usize, k: f32| edge(n as f32 / 8.0, (0.60 + 0.02 * n as f32) * k);
        Path::of((0..=8).map(|n| wide(n, k0)).chain((1..4).map(|i| wide(8, lerp(k0, k1, i as f32 / 4.0)))).chain((0..=8).rev().map(|n| wide(n, k1))).collect())
    };
    if black {
        s.fill(&Path::round(cx - half, cy - half, half * 2.0, half * 2.0, 26.0), &Map::ID, INK);
        s.fill(&Path::circle((cx, cy), 163.0), &Map::ID, STOCK);
        s.fill(&Path::circle((cx, cy), 154.0), &Map::ID, INK);
        for i in 0..4 {
            let at = (cx + if i & 1 == 0 { -143.0 } else { 143.0 }, cy + if i & 2 == 0 { -143.0 } else { 143.0 });
            s.fill(&Path::circle(at, 13.0), &Map::ID, STOCK);
        }
    }
    if red {
        for i in 0..BLADES {
            s.fill(&blade(i, 0.0, 1.0), &Map::ID, [216, 48, 30]);
            if black {
                s.fill(&blade(i, 0.0, 0.40), &Map::ID, [138, 26, 20]);
                s.fill(&blade(i, 0.74, 0.92), &Map::ID, [250, 176, 142]);
            }
        }
    }
    if black {
        s.fill(&Path::circle((cx, cy), 50.0), &Map::ID, INK);
        s.fill(&Path::circle((cx, cy), 40.0), &Map::ID, STOCK);
        s.fill(&Path::circle((cx, cy), 17.0), &Map::ID, RED);
        // The hand.
        let m = Map::shift(38.0, 146.0);
        for part in [Path::rect(0.0, -8.0, 40.0, 100.0), Path::round(48.0, -2.0, 74.0, 90.0, 22.0), Path::round(86.0, 0.0, 98.0, 32.0, 14.0)] {
            s.fill(&part, &m, INK);
        }
        for part in [Path::round(60.0, 10.0, 34.0, 66.0, 10.0), Path::round(92.0, 10.0, 80.0, 12.0, 6.0), Path::rect(90.0, 34.0, 20.0, 12.0), Path::rect(90.0, 58.0, 18.0, 12.0)] {
            s.fill(&part, &m, STOCK);
        }
    }
    // Its corner, turned over.
    if up > 0.0 {
        s.fill(&Path::of(vec![(a, top), (r, b), (a + 14.0, b - 6.0)]), &Map::ID, [214, 198, 164]);
    }
    for (i, at) in [(40.0, 38.0), (600.0, 38.0), (600.0, 440.0), (40.0, 440.0)].into_iter().enumerate() {
        if t >= 0.04 + i as f32 * 0.05 && (i != 1 || up <= 0.0) {
            s.fill(&Path::circle(at, 13.0), &Map::ID, ENAMEL[(i as u32 + turn) as usize % ENAMEL.len()]);
        }
    }
}

/// How light the paper is flat on the wall, and how much of that goes with the light.
const BRIGHT: f32 = 0.955;
const SLOPE: f32 = 0.60;

/// How a bill looks for how much light's on it, 128 to one: warm where it's in shade. All of it blue first, and each twice over, for two pixels
/// at once.
struct Stock {
    /// What's left of each color, of 256 (and all of its own cover), and what there's always some of.
    light: Vec<[i16; 8]>,
    lift: Vec<[i16; 8]>,
    /// How much the red takes of the paper's color, and what the black is.
    takes: [f32; 3],
    black: [f32; 3],
}

impl Stock {
    /// One whose ink's come to `ink`, and what was bare paper to `paper`.
    fn new(paper: [f32; 3], ink: [f32; 3]) -> Stock {
        let was = |c: usize| (f32::from(STOCK[c]), f32::from(INK[c]));
        let scale: [f32; 3] = std::array::from_fn(|c| (paper[c] - ink[c]) / (was(c).0 - was(c).1));
        let lift: [f32; 3] = std::array::from_fn(|c| ink[c] - was(c).1 * scale[c]);
        let bright = |i: usize| {
            let k = (BRIGHT + (i as f32 / 128.0 - 1.0) * SLOPE).clamp(0.24, 1.0);
            [k + (1.0 - k) * 0.10, k, k - (1.0 - k) * 0.16].map(|v| v.clamp(0.0, 1.0))
        };
        let twice = |[r, g, b]: [f32; 3], a: i16| [b as i16, g as i16, r as i16, a, b as i16, g as i16, r as i16, a];
        Stock {
            light: (0..256).map(bright).map(|k| twice(std::array::from_fn(|c| k[c] * scale[c] * 256.0), 256)).collect(),
            lift: (0..256).map(bright).map(|k| twice(std::array::from_fn(|c| k[c] * lift[c]), 0)).collect(),
            takes: [2, 1, 0].map(|c| {
                let of = |v: f32| v * scale[c] + lift[c];
                1.0 - of(was(c).0 * f32::from(RED[c]) / 246.0) / of(was(c).0)
            }),
            black: [2, 1, 0].map(|c| ink[c] / scale[c] / 256.0),
        }
    }
}

/// The bill's; what the one before it has come to, out in the sun; and the one before that.
fn stocks() -> &'static [Stock; 3] {
    static ALL: OnceLock<[Stock; 3]> = OnceLock::new();
    let own = |c: Rgb| c.map(f32::from);
    ALL.get_or_init(|| [Stock::new(own(STOCK), own(INK)), Stock::new([212.0, 183.0, 126.0], [70.0, 54.0, 38.0]), Stock::new([152.0, 124.0, 78.0], [60.0, 46.0, 32.0])])
}

/// A row of the bill's front, or of its back, which nothing's printed on. `whole` when it's nowhere near the paper's edge.
fn paper_row(row: &mut [[u8; 4]], bill: &[[u8; 4]], from: [f32; 3], step: [f32; 3], stock: &Stock, front: bool, whole: bool) {
    use std::arch::x86_64::*;
    let part = |v: f32| (v * 65536.0) as i32;
    let (mut u, mut v, mut light) = (part(from[0] * FINE - 0.5), part(from[1] * FINE - 0.5), part(from[2] * 128.0));
    let (du, dv, dl) = (part(step[0] * FINE), part(step[1] * FINE), part(step[2] * 128.0));
    let mut n = 0;
    let far = row.len() as i32;
    let on = |u: i32, most: usize| (0..(most as i32 - 1) << 16).contains(&u);
    if whole && bill.len() == ACROSS * DOWN && stock.light.len() == 256 && stock.lift.len() == 256 && [0, far].iter().all(|i| on(u.saturating_add(du.saturating_mul(*i)), ACROSS) && on(v.saturating_add(dv.saturating_mul(*i)), DOWN)) {
        // Two at a time, both off the same two rows of it, in the same light: as they are, but for less than there is to see.
        let (pairs, _) = row.as_chunks_mut::<2>();
        n = pairs.len() * 2;
        for two in pairs {
            let (y, fy) = ((v >> 16) as usize, ((v >> 8) & 255) as i16);
            let l = (light >> 16).clamp(0, 255) as usize;
            let (a, b) = (u, u + du);
            (u, v, light) = (b.wrapping_add(du), v.wrapping_add(dv * 2), light.wrapping_add(dl * 2));
            // SAFETY: SSE2 is every x86-64's. The first and the last of the row are both on the bill, with one to the right of each and one
            // below, and what's between them is between those; the tables have as many as were asked for just now.
            unsafe {
                let zero = _mm_setzero_si128();
                let low = _mm_set1_epi16(fy);
                let one = |u: i32| {
                    let at = bill.as_ptr().add(y * ACROSS + (u >> 16) as usize);
                    let (t, b) = (_mm_unpacklo_epi8(_mm_loadl_epi64(at.cast()), zero), _mm_unpacklo_epi8(_mm_loadl_epi64(at.add(ACROSS).cast()), zero));
                    let side = _mm_srli_epi16::<8>(_mm_add_epi16(_mm_slli_epi16::<8>(t), _mm_mullo_epi16(_mm_sub_epi16(b, t), low)));
                    _mm_mullo_epi16(side, _mm_loadu_si128(BESIDE[((u >> 8) & 255) as usize].as_ptr().cast()))
                };
                let (a, b) = (one(a), one(b));
                let c = _mm_srli_epi16::<8>(_mm_add_epi16(_mm_unpacklo_epi64(a, b), _mm_unpackhi_epi64(a, b)));
                let c = if front { c } else { _mm_srli_epi16::<8>(_mm_add_epi16(_mm_loadu_si128(BARE.as_ptr().cast()), _mm_mullo_epi16(c, _mm_set1_epi16(SHOWS)))) };
                let c = _mm_srli_epi16::<8>(_mm_mullo_epi16(c, _mm_loadu_si128(stock.light.as_ptr().add(l).cast())));
                let c = _mm_add_epi16(c, _mm_loadu_si128(stock.lift.as_ptr().add(l).cast()));
                _mm_storel_epi64(two.as_mut_ptr().cast(), _mm_or_si128(_mm_packus_epi16(c, zero), _mm_set1_epi32(0xff00_0000u32 as i32)));
            }
        }
    }
    for p in &mut row[n..] {
        let (x, y) = ((u >> 16).clamp(0, ACROSS as i32 - 2) as usize, (v >> 16).clamp(0, DOWN as i32 - 2) as usize);
        let (fx, fy) = (((u >> 8) & 255) as i16, ((v >> 8) & 255) as i16);
        let l = (light >> 16).clamp(0, 255) as usize;
        (u, v, light) = (u.wrapping_add(du), v.wrapping_add(dv), light.wrapping_add(dl));
        let at = y * ACROSS + x;
        let (Some(top), Some(low), Some(shade), Some(lift)) = (bill.get(at..at + 2), bill.get(at + ACROSS..at + ACROSS + 2), stock.light.get(l), stock.lift.get(l)) else { continue };
        // SAFETY: SSE2 is every x86-64's, and each load is of eight bytes that are there.
        unsafe {
            let zero = _mm_setzero_si128();
            let (top, low) = (_mm_unpacklo_epi8(_mm_loadl_epi64(top.as_ptr().cast()), zero), _mm_unpacklo_epi8(_mm_loadl_epi64(low.as_ptr().cast()), zero));
            let side = _mm_srli_epi16::<8>(_mm_add_epi16(_mm_mullo_epi16(top, _mm_set1_epi16(256 - fy)), _mm_mullo_epi16(low, _mm_set1_epi16(fy))));
            let mut c = _mm_srli_epi16::<8>(_mm_add_epi16(_mm_mullo_epi16(side, _mm_set1_epi16(256 - fx)), _mm_mullo_epi16(_mm_unpackhi_epi64(side, side), _mm_set1_epi16(fx))));
            let there = _mm_extract_epi16::<3>(c);
            if there == 0 {
                continue;
            }
            if !front {
                c = _mm_srli_epi16::<8>(_mm_add_epi16(_mm_loadu_si128(BARE.as_ptr().cast()), _mm_mullo_epi16(c, _mm_set1_epi16(SHOWS))));
                c = _mm_srli_epi16::<8>(_mm_mullo_epi16(c, _mm_set1_epi16((there + 1) as i16)));
            }
            c = _mm_srli_epi16::<8>(_mm_mullo_epi16(c, _mm_loadl_epi64(shade.as_ptr().cast())));
            c = _mm_add_epi16(c, _mm_srli_epi16::<8>(_mm_mullo_epi16(_mm_loadl_epi64(lift.as_ptr().cast()), _mm_set1_epi16((there + 1) as i16))));
            if there < 250 {
                let was = _mm_unpacklo_epi8(_mm_cvtsi32_si128(i32::from_le_bytes(*p)), zero);
                c = _mm_add_epi16(c, _mm_srli_epi16::<8>(_mm_mullo_epi16(was, _mm_set1_epi16((256 - there) as i16))));
            }
            *p = (_mm_cvtsi128_si32(_mm_packus_epi16(c, zero)) | 0xff00_0000u32 as i32).to_le_bytes();
        }
    }
}

/// What's printed on the other side shows on its back, but only just: so much of it, of 256, and the rest bare paper, twice over.
const SHOWS: i16 = 20;
static BARE: [u16; 8] = {
    let [b, g, r, a] = [192 * (256 - SHOWS as u16), 222 * (256 - SHOWS as u16), 236 * (256 - SHOWS as u16), 255 * (256 - SHOWS as u16)];
    [b, g, r, a, b, g, r, a]
};

/// How much of a place on the bill, and how much of the one to its right, make what's so far between them, of 256.
static BESIDE: [[i16; 8]; 256] = {
    let mut all = [[0; 8]; 256];
    let mut i = 0;
    while i < 256 {
        let (l, r) = (256 - i as i16, i as i16);
        all[i] = [l, l, l, l, r, r, r, r];
        i += 1;
    }
    all
};

/// Where on the bill each pixel of a row is, from the fan's middle, and how light: for as much of the row as the fan might be on.
struct Along {
    at: Vec<[f32; 3]>,
    from: usize,
    to: usize,
}

impl Along {
    /// The next so many pixels of it, from `x` on: further right than any before them. What's between is another piece's, on another go.
    fn lay(&mut self, x: usize, n: usize, from: [f32; 3], step: [f32; 3]) {
        if self.from < x && self.to < x {
            self.at[self.to..x].fill([BORE * 9.0, 0.0, 0.0]);
        }
        for (i, p) in self.at[x..x + n].iter_mut().enumerate() {
            let i = i as f32;
            *p = [from[0] - FAN.0 + step[0] * i, from[1] - FAN.1 + step[1] * i, (from[2] + step[2] * i) * 128.0];
        }
        (self.from, self.to) = (self.from.min(x), self.to.max(x + n));
    }

    /// The fan, printed on what's in the row: `inks` of them. And the row's done with.
    fn print(&mut self, row: &mut [[u8; 4]], fan: &Fan, fine: f32, inks: usize, stock: &Stock) {
        let on = |p: &[f32; 3]| p[0] * p[0] + p[1] * p[1] < (BORE + 0.6) * (BORE + 0.6);
        let (from, to) = (std::mem::replace(&mut self.from, usize::MAX), std::mem::take(&mut self.to));
        let Some(at) = self.at.get(from..to) else { return };
        let (Some(first), Some(last)) = (at.iter().position(on), at.iter().rposition(on)) else { return };
        let (takes, own) = (stock.takes, stock.black);
        let some = if inks > 1 { 1.0 } else { 0.0 };
        for (at, part) in at[first..=last].chunks(MANY).zip(row[from + first..=from + last].chunks_mut(MANY)) {
            let (red, black) = fan.inks(at, fine);
            for (i, (p, at)) in part.iter_mut().zip(at).enumerate() {
                use std::arch::x86_64::*;
                let Some(shade) = stock.light.get((at[2] as i32).clamp(0, 255) as usize) else { continue };
                // SAFETY: SSE2 is every x86-64's, and the one load is of the eight bytes a shade is.
                unsafe {
                    let zero = _mm_setzero_si128();
                    let was = _mm_cvtepi32_ps(_mm_unpacklo_epi16(_mm_unpacklo_epi8(_mm_cvtsi32_si128(i32::from_le_bytes(*p)), zero), zero));
                    let shade = _mm_cvtepi32_ps(_mm_unpacklo_epi16(_mm_loadl_epi64(shade.as_ptr().cast()), zero));
                    let paper = _mm_mul_ps(was, _mm_sub_ps(_mm_set1_ps(1.0), _mm_mul_ps(_mm_set1_ps(red[i]), _mm_setr_ps(takes[0], takes[1], takes[2], 0.0))));
                    let ink = _mm_mul_ps(shade, _mm_setr_ps(own[0], own[1], own[2], 1.0));
                    let c = _mm_cvttps_epi32(_mm_add_ps(paper, _mm_mul_ps(_mm_sub_ps(ink, paper), _mm_set1_ps(black[i] * some))));
                    let c = _mm_packs_epi32(c, c);
                    *p = (_mm_cvtsi128_si32(_mm_packus_epi16(c, c)) | 0xff00_0000u32 as i32).to_le_bytes();
                }
            }
        }
    }
}

/// How much of the light the shadow of what's loose takes; and how much further along what casts it is than what it's on.
const DIM: f32 = 0.51;
const OVER: f32 = 31.0;

/// How soft that shadow is, in goes: fewer while it's all on its way off, when it's in front of nearly everything and there for no time.
fn soft(edge: &[Knot]) -> usize {
    if edge.iter().any(|n| n.loose > LOOSE + 12.0) { 3 } else { SOFTEST }
}
const SOFTEST: usize = 13;

/// How much of the light one go of so many takes.
fn dim(goes: usize) -> f32 {
    1.0 - (1.0 - DIM).powf(1.0 / goes as f32)
}

/// The paper's edge, a side at a time: down its right, back along its foot, up its left and along its top.
fn sides(knots: &[Knot]) -> [impl Iterator<Item = &Knot>; 4] {
    let (nx, ny) = CELLS;
    std::array::from_fn(move |side| {
        (0..=if side % 2 == 0 { ny } else { nx }).filter_map(move |i| {
            let (x, y) = [(nx, i), (nx.saturating_sub(i), ny), (0, ny.saturating_sub(i)), (i, 0)][side];
            knots.get(y * (nx + 1) + x)
        })
    })
}

/// All the way round it.
fn round(knots: &[Knot]) -> impl Iterator<Item = &Knot> {
    sides(knots).into_iter().flatten()
}

/// The edge of what's loose of it: what the shadow of that is the shape of.
fn hem(knots: &[Knot]) -> Vec<Knot> {
    // Round to where it isn't loose, and on from there.
    let from = round(knots).position(|n| n.loose <= OVER).unwrap_or(0);
    let all: Vec<Knot> = round(knots).skip(from).chain(round(knots).take(from)).filter(|n| n.loose > OVER).copied().collect();
    // Every other one will do for as much of it as there is on its way off.
    if soft(&all) < SOFTEST { all.into_iter().step_by(2).collect() } else { all }
}

/// The shade round a bill that's up, on whatever's behind it: down and to the right of it, as the light's from the other way.
fn shade(s: &mut Stage, knots: &[Knot]) {
    for side in sides(knots) {
        let edge: Vec<P> = side.filter(|n| n.loose <= 0.0).map(|n| n.seen).collect();
        for i in 0..3 {
            let by = i as f32;
            s.fill(&Path::ribbon(&edge, |_| 4.0 + by * 5.0), &Map::shift(1.5 + by, 2.5 + by * 1.3), faint([8, 5, 3], 0.21));
        }
    }
}

/// Where the shadow of a place on what's loose falls, on what's `z` off the wall: `k` of the way from the nearest of them to the furthest.
fn shadow(n: &Knot, z: f32, k: f32) -> P {
    let far = (n.at[2] - z).max(0.0) * (0.60 + k * 0.55);
    (n.seen.0 + far * 0.62 + 3.0, n.seen.1 + far * 0.76 + 4.0)
}

/// How much of the light gets to a place on the paper, past what's loose.
fn past(edge: &[Knot], at: &Knot, goes: usize) -> f32 {
    let over: Vec<&Knot> = edge.iter().filter(|n| n.loose > at.loose + OVER).collect();
    if over.len() < 3 {
        return 1.0;
    }
    let (x, y) = at.seen;
    let each = 1.0 - dim(goes);
    (0..goes).fold(1.0, |light, i| {
        let k = i as f32 / goes as f32;
        let mut inside = false;
        let mut a = shadow(over[over.len() - 1], at.at[2], k);
        for n in &over {
            let b = shadow(n, at.at[2], k);
            if (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0) {
                inside = !inside;
            }
            a = b;
        }
        if inside { light * each } else { light }
    })
}

/// A bill, all of it, on such a `stock`: what's on the wall first, and then what isn't. But for what's behind the one in `front` of it, if
/// there's one going on in front.
fn papered(s: &mut Stage, draft: &Draft, knots: &[Knot], bill: &Bill, fan: &Fan, stock: &Stock, front: Option<&Draft>) {
    let (nx, ny) = CELLS;
    let (w, h, k) = (s.w, s.h, s.k);
    let corners = |i: usize| [&knots[i], &knots[i + 1], &knots[i + nx + 2], &knots[i + nx + 1]];
    // How far along what's loose all of a piece is: what's only begun to bend goes down with what hasn't.
    let loose = |i: usize| corners(i).iter().fold(f32::MAX, |m, n| m.min(n.loose));
    let turning = |four: &[&Knot]| bill.printed > 0 && four.iter().any(|n| (n.u - FAN.0).hypot(n.v - FAN.1) < BORE + 16.0);
    let mut along = Along { at: vec![[0.0; 3]; w], from: usize::MAX, to: 0 };
    // What's loose keeps the light off the bill that was there before, too.
    let edge = hem(knots);
    if edge.len() > 2 {
        let goes = soft(&edge);
        for i in 0..goes {
            s.fill(&Path::of(edge.iter().map(|n| shadow(n, 0.0, i as f32 / goes as f32)).collect()), &Map::ID, faint([14, 8, 4], dim(goes)));
        }
    }
    // A row of them side by side, and across all of those a row of pixels at a time: a picture's quickest read along.
    let mut pieces: Vec<Piece> = (0..nx).map(|_| Piece::default()).collect();
    for j in 0..ny {
        let (mut top, mut low) = (h, 0);
        for (n, piece) in pieces.iter_mut().enumerate() {
            let i = j * (nx + 1) + n;
            if loose(i) > BENT || front.is_some_and(|f| corners(i).iter().all(|n| f.covers(n.seen))) {
                piece.sides.clear();
                continue;
            }
            let four = corners(i);
            piece.lay(four, k, h);
            piece.turning = turning(&four);
            piece.whole = j > 0 && j + 1 < ny && n > 0 && n + 1 < nx;
            if !piece.sides.is_empty() {
                (top, low) = (top.min(piece.top), low.max(piece.top + piece.sides.len()));
            }
        }
        for y in top..low {
            let row = &mut s.pixels_mut().as_chunks_mut::<4>().0[y * w..][..w];
            for piece in &pieces {
                if let Some((x, n, from, step)) = piece.row(y, w) {
                    paper_row(&mut row[x..x + n], &bill.px, from, step, stock, true, piece.whole);
                    if piece.turning {
                        along.lay(x, n, from, step);
                    }
                }
            }
            along.print(row, fan, k * 1.03, bill.printed, stock);
        }
    }
    if draft.loose <= BENT {
        return;
    }
    let lines = draft.lines(&edge);
    let mut over = false;
    let mut piece = Piece::default();
    for ((far, near), (_, next)) in lines.iter().zip(&lines[1..]) {
        for i in 0..WIDTHS {
            let four = [&near[i], &near[i + 1], &next[i + 1], &next[i]];
            let p = four.map(|n| n.seen);
            let front = (p[2].0 - p[0].0) * (p[3].1 - p[1].1) - (p[2].1 - p[0].1) * (p[3].0 - p[1].0) < 0.0;
            if !front && !over {
                // From here on it's turned over: it's darkest right up against its edge, which is finer than the paper's own light is worked out.
                over = true;
                for i in 0..if draft.loose > LOOSE + 1.0 { 2 } else { 4 } {
                    let by = 1.5 + i as f32 * 1.9;
                    s.fill(&Path::of(edge.iter().filter(|n| n.loose > far + 12.0).map(|n| (n.seen.0 + by * 0.8, n.seen.1 + by)).collect()), &Map::ID, faint([30, 18, 8], 0.11));
                }
            }
            piece.lay(four, k, h);
            // Well inside the paper's edge, there's paper everywhere.
            let whole = four.iter().all(|n| (BILL[0] + 7.0..BILL[0] + BILL[2] - 7.0).contains(&n.u) && (BILL[1] + 7.0..BILL[1] + BILL[3] - 7.0).contains(&n.v));
            let turning = front && turning(&four);
            for y in piece.top..piece.top + piece.sides.len() {
                let Some((x, n, from, step)) = piece.row(y, w) else { continue };
                let row = &mut s.pixels_mut().as_chunks_mut::<4>().0[y * w..][..w];
                if !front {
                    // Its back faces the other way, so it's got the light the front hasn't.
                    let other = |v: [f32; 3]| [v[0], v[1], -v[2]];
                    paper_row(&mut row[x..x + n], &bill.px, other(from), other(step), stock, false, whole);
                    continue;
                }
                paper_row(&mut row[x..x + n], &bill.px, from, step, stock, true, whole);
                if turning {
                    along.lay(x, n, from, step);
                    along.print(row, fan, k * 1.03, bill.printed, stock);
                }
            }
        }
    }
    // The paper has a thickness, where it turns over: the furthest out there is of it, unless that's its edge.
    let far = |n: &Knot| n.seen.0 * OUTWARD.0 + n.seen.1 * OUTWARD.1;
    let fold: Vec<P> = (0..=WIDTHS)
        .filter_map(|i| {
            let (n, best) = lines.iter().map(|l| &l.1[i]).enumerate().max_by(|a, b| far(a.1).total_cmp(&far(b.1)))?;
            (n > 0 && n + 1 < lines.len()).then_some(best.seen)
        })
        .collect();
    s.fill(&Path::ribbon(&fold, |k| 0.6 + 1.1 * hop(k)), &Map::ID, faint([128, 110, 82], 0.85));
}

const ENAMEL: [Rgb; 4] = [[196, 152, 58], [186, 190, 192], [196, 48, 32], [44, 92, 116]];
const RUST: Rgb = [124, 74, 44];

/// A tack, pushed in: its round head, enameled, and what that does to the light.
fn tack(s: &mut Stage, (x, y): P, k: f32, c: Rgb) {
    let r = 8.5 * k;
    s.fill(&Path::circle((x + 3.5 * k, y + 5.0 * k), r * 1.02), &Map::ID, faint([20, 12, 8], 0.45));
    s.fill(&Path::circle((x, y), r), &Map::ID, lit(c, -0.62));
    s.fill(&Path::circle((x - 0.4, y - 0.5), r * 0.88), &Map::ID, Paint::Round((x - r * 0.35, y - r * 0.4), r * 1.5, &[(0.0, lit(c, 0.45)), (0.35, c), (1.0, lit(c, -0.6))]));
    s.fill(&Path::ellipse((x - r * 0.32, y - r * 0.40), r * 0.26, r * 0.18), &Map::ID, faint([255, 255, 250], 0.85));
}

/// One of them, `since` it came out: up, over, and down past everything, end over end, pin and all.
fn gone(s: &mut Stage, from: P, which: usize, since: f32, c: Rgb) {
    let (over, up) = [(210.0, 330.0), (-250.0, 190.0), (-330.0, 560.0), (270.0, 640.0)][which & 3];
    let at = |t: f32| (from.0 + over * t, from.1 - up * t + 900.0 * t * t);
    let (x, y) = at(since);
    if y > 540.0 {
        return;
    }
    let k = 1.0 + 1.3 * since;
    // Which way it points, the head of it from its pin: right, down, and towards you.
    let (a, b) = (0.4 + since * 15.0, 1.1 + since * 6.0);
    let way = [a.sin() * b.cos(), a.sin() * b.sin(), a.cos()];
    let r = 9.0 * k;
    let flat = way[0].hypot(way[1]);
    let turn = way[1].atan2(way[0]);
    // The head's a button: round from the front, and as thick as this from the side.
    let (thin, long) = (way[2].abs().max(0.02), 21.0 * k);
    let place = |x0: f32, y0: f32| put(x0, y0, 1.0, turn);
    let high = 60.0 + 240.0 * since;
    s.fill(&Path::ellipse((0.0, 0.0), r * thin.max(0.35), r), &place(x + high * 0.30 + 4.0, y + high * 0.38 + 6.0), faint([14, 8, 4], 0.22));
    let pin = |s: &mut Stage| {
        let end = (x - way[0] * long, y - way[1] * long);
        let side = (-way[1] / flat.max(0.05) * 1.5 * k, way[0] / flat.max(0.05) * 1.5 * k);
        s.fill(&Path::of(vec![(x + side.0, y + side.1), end, (x - side.0, y - side.1)]), &Map::ID, Paint::Along((x + side.0, y + side.1), (x - side.0, y - side.1), &[(0.0, [238, 238, 236]), (0.45, [150, 150, 152]), (1.0, [52, 50, 52])]));
    };
    if way[2] >= 0.0 {
        pin(s);
    }
    let deep = 3.2 * k * flat;
    let m = place(x, y);
    s.fill(&Path::ellipse((-deep, 0.0), r * thin, r), &m, lit(c, -0.65));
    s.fill(&Path::rect(-deep, -r, deep, r * 2.0), &m, Paint::Along((x, y - r), (x, y + r), &[(0.0, lit(c, 0.1)), (0.4, lit(c, -0.3)), (1.0, lit(c, -0.75))]));
    let face = if way[2] >= 0.0 { lit(c, 0.05) } else { lit(c, -0.5) };
    s.fill(&Path::ellipse((0.0, 0.0), r * thin, r), &m, Paint::Round((x - r * 0.3, y - r * 0.4), r * 1.5, &[(0.0, lit(face, 0.4)), (0.4, face), (1.0, lit(face, -0.55))]));
    if way[2] < 0.0 {
        pin(s);
    }
}
