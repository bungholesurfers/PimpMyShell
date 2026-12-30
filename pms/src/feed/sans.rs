//! The feeds' letters (crate::feed): capitals, figures and the marks the channels use, drawn as strokes of a pen (lines and arcs)
//! on a grid where a capital is ten units tall, and laid down smooth, at any size and any weight, the way TV's type was in the
//! 2000s, rather than in dots. Our own, from lines and arcs. THC's are round-ended and as wide as they come, as the weather
//! channels' were; P&D's (money/feed.rs) are the same letters cut square at their ends and narrower or heavier, as business news
//! had its condensed bold for the tickers and its heavy faces for the titles (`Face`'s `squeeze`, `square` and `grow`).
//!
//! A letter's picture at a size and a weight is worked out once (a dot's cover from its distance to the strokes) and kept while
//! the feed's playing, for the set's thread that draws it; `forget` lets them all go when it stops.
//!
//! A face may be cast (`Face::cast`): set in one of Windows' own faces, by what its words are for (fonts.rs), the stroke letters
//! standing in where that face isn't installed or hasn't a letter, and drawing the marks that are ours (▲ ▼ ► ♪) whatever it is.
//!
//! Small letters are drawn as capitals, and an accent as its letter (`fold`), as THC's letters always have; anything there's no
//! letter for is a question mark.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::LazyLock;

use super::fonts::{self, Cast, Font};
use super::pic::{Pic, Rgb, mix};

type P = (f32, f32);

/// A stroke of the pen: its points, whether it's filled in rather than drawn along, and how thick it is (times the face's).
struct Stroke {
    points: Vec<P>,
    fill: bool,
    thick: f32,
}

/// A letter: how wide it is, in units, and its strokes.
struct Glyph {
    wide: f32,
    strokes: Vec<Stroke>,
}

/// The letters, each as how wide it is and its strokes: `;` between strokes, a point as `x,y`, and an arc of an ellipse as
/// `(cx,cy,rx,ry,from,to)`, its angles in degrees, 0 to the right and 90 straight down, from `from` to `to` either way round.
/// A stroke starting `F` is filled; one starting `@k` is k times as thick as the face's. y is 0 at the capitals' top and 10 at
/// the baseline.
const LETTERS: &[(char, f32, &str)] = &[
    ('A', 7.0, "0,10 3.5,0 7,10; 1.25,6.5 5.75,6.5"),
    ('B', 6.0, "0,10 0,0 3,0 (3,2.4,2.4,2.4,-90,90) 0,4.8; 0,4.8 3.4,4.8 (3.4,7.4,2.6,2.6,-90,90) 0,10"),
    ('C', 6.3, "(3.7,5,3.7,5,-46,-314)"),
    ('D', 6.6, "0,0 0,10 2.4,10 (2.4,5,4.2,5,90,-90) 0,0"),
    ('E', 5.6, "5.6,0 0,0 0,10 5.6,10; 0,5 4.8,5"),
    ('F', 5.4, "5.4,0 0,0 0,10; 0,5 4.6,5"),
    ('G', 7.0, "(3.6,5,3.6,5,-44,-338) 7,5.4 4,5.4"),
    ('H', 6.2, "0,0 0,10; 6.2,0 6.2,10; 0,5 6.2,5"),
    ('I', 0.0, "0,0 0,10"),
    ('J', 5.0, "5,0 5,7.4 (2.5,7.4,2.5,2.6,0,165)"),
    ('K', 6.0, "0,0 0,10; 6,0 0,6.4; 2.3,4.4 6,10"),
    ('L', 5.2, "0,0 0,10 5.2,10"),
    ('M', 7.8, "0,10 0,0 3.9,7.2 7.8,0 7.8,10"),
    ('N', 6.4, "0,10 0,0 6.4,10 6.4,0"),
    ('O', 7.4, "(3.7,5,3.7,5,0,360)"),
    ('P', 6.0, "0,10 0,0 3.4,0 (3.4,2.7,2.6,2.7,-90,90) 0,5.4"),
    ('Q', 7.4, "(3.7,5,3.7,5,0,360); 4.4,7 7.4,10.6"),
    ('R', 6.0, "0,10 0,0 3.4,0 (3.4,2.7,2.6,2.7,-90,90) 0,5.4; 3,5.4 6,10"),
    ('S', 6.0, "(3,2.55,2.9,2.55,-28,-270) (3,7.55,3,2.45,-90,152)"),
    ('T', 6.2, "0,0 6.2,0; 3.1,0 3.1,10"),
    ('U', 6.2, "0,0 0,6.9 (3.1,6.9,3.1,3.1,180,0) 6.2,0"),
    ('V', 7.0, "0,0 3.5,10 7,0"),
    ('W', 9.6, "0,0 2.4,10 4.8,1.6 7.2,10 9.6,0"),
    ('X', 6.6, "0,0 6.6,10; 6.6,0 0,10"),
    ('Y', 6.8, "0,0 3.4,5.4 6.8,0; 3.4,5.4 3.4,10"),
    ('Z', 6.0, "0,0 6,0 0,10 6,10"),
    // The figures all as wide as each other, so that a clock's don't jiggle.
    ('0', 6.0, "(3,5,3,5,0,360)"),
    ('1', 6.0, "1.3,2.1 3.6,0 3.6,10"),
    ('2', 6.0, "(3,3,2.9,3,-165,28) 0,10 6,10"),
    ('3', 6.0, "(2.9,2.6,2.8,2.6,-160,90) (2.9,7.6,3,2.4,-90,160)"),
    ('4', 6.0, "4.5,10 4.5,0 0,7 6,7"),
    ('5', 6.0, "5.6,0 0.8,0 0.4,4.6 (2.9,7,3.1,3,-127,155)"),
    ('6', 6.0, "(3,7,3,3,0,360); (6.2,7,6.2,7,-104,-180)"),
    ('7', 6.0, "0,0 6,0 2.2,10"),
    ('8', 6.0, "(3,2.5,2.6,2.5,0,360); (3,7.5,3,2.5,0,360)"),
    ('9', 6.0, "(3,3,3,3,0,360); (-0.2,3,6.2,7,0,76)"),
    ('.', 0.0, "@1.25 0,9.9 0,9.9"),
    (',', 0.9, "@1.25 0.9,9.9 0.9,9.9; 0.9,9.9 0,11.8"),
    (':', 0.0, "@1.25 0,3.7 0,3.7; @1.25 0,9.9 0,9.9"),
    (';', 0.9, "@1.25 0.9,3.7 0.9,3.7; @1.25 0.9,9.9 0.9,9.9; 0.9,9.9 0,11.8"),
    ('!', 0.0, "0,0 0,6.8; @1.25 0,9.9 0,9.9"),
    ('?', 5.4, "(2.7,2.6,2.7,2.6,-170,62) 2.7,6.4 2.7,6.9; @1.25 2.7,9.9 2.7,9.9"),
    ('\'', 0.0, "0,0 0,3"),
    ('"', 2.0, "0,0 0,3; 2,0 2,3"),
    ('-', 3.6, "0,5.6 3.6,5.6"),
    ('+', 5.0, "0,5.2 5,5.2; 2.5,2.7 2.5,7.7"),
    ('/', 4.6, "4.6,-0.4 0,10.4"),
    ('%', 7.4, "(1.6,2.1,1.6,2.1,0,360); (5.8,7.9,1.6,2.1,0,360); 6.4,0 1,10"),
    ('(', 1.9, "(4,5,4,5.9,-122,-238)"),
    (')', 1.9, "(-2.1,5,4,5.9,-58,58)"),
    ('[', 2.4, "2.4,-0.4 0,-0.4 0,10.4 2.4,10.4"),
    (']', 2.4, "0,-0.4 2.4,-0.4 2.4,10.4 0,10.4"),
    ('&', 7.0, "(2.9,2.3,1.9,2.3,45,-225) 7,10; 4.24,3.93 1.1,6.8 (2.9,8,1.9,2,150,90) 3.4,10 6.8,5.6"),
    ('#', 6.2, "2,0 1.2,10; 5,0 4.2,10; 0,3.4 6.2,3.4; 0,6.6 6.2,6.6"),
    // P&D's block trades on the ticker (69K@ 12.34): its bowl, and the ring round it to its tail.
    ('@', 9.4, "(4.7,5.2,4.7,5.2,25,330); (4.3,5.6,2,2.2,0,360); 6.3,3.6 6.3,7 (7.6,7,1.3,1.3,180,10)"),
    ('$', 6.0, "(3,2.55,2.9,2.55,-28,-270) (3,7.55,3,2.45,-90,152); 3,-1.2 3,11.2"),
    ('*', 5.0, "2.5,0.6 2.5,5.4; 0.4,1.8 4.6,4.2; 4.6,1.8 0.4,4.2"),
    ('=', 5.0, "0,3.9 5,3.9; 0,6.9 5,6.9"),
    ('<', 5.0, "5,2.4 0,5.4 5,8.4"),
    ('>', 5.0, "0,2.4 5,5.4 0,8.4"),
    ('_', 6.0, "0,11.2 6,11.2"),
    ('|', 0.0, "0,-0.6 0,10.6"),
    ('~', 5.6, "(1.4,5.6,1.4,1.1,-180,0) (4.2,5.6,1.4,1.1,180,0)"),
    ('°', 3.0, "(1.5,1.6,1.5,1.6,0,360)"),
    ('•', 2.6, "@2.4 1.3,5.2 1.3,5.2"),
    ('▲', 6.0, "F 0,7.8 6,7.8 3,2.6"),
    ('▼', 6.0, "F 0,2.6 6,2.6 3,7.8"),
    ('►', 5.6, "F 0,1.4 5.6,5.2 0,9"),
    ('♪', 6.0, "F (1.9,8.6,1.9,1.4,0,360); 3.7,8.4 3.7,0.4 6,2.2"),
    // The cursive of the PimpStar's own logo (the POST's): small letters p i m s t a r, the x-height from 4 to 10, leaning when
    // they're laid down; the logo's swash joins them at their feet.
    ('ṗ', 4.4, "0.6,4 0.6,13; 0.6,5.6 (2.5,7.1,1.9,2.6,-140,140) 0.6,8.8"),
    ('ỉ', 1.2, "0.6,4.4 0.6,10; @1.2 0.6,2.4 0.6,2.4"),
    ('ṁ', 6.4, "0,10 0,4.4; 0,6.2 (1.6,5.9,1.6,1.5,-180,0) 3.2,10; 3.2,6.2 (4.8,5.9,1.6,1.5,-180,0) 6.4,10"),
    ('ṡ', 3.4, "(1.7,5.7,1.5,1.4,-20,-270) (1.7,8.5,1.7,1.4,-90,160)"),
    ('ṫ', 3.2, "1.2,1.6 1.2,9 (2.2,9,1,1,180,90) 3.2,10; 0,4.6 3,4.6"),
    ('ȧ', 4.0, "(2,7.2,1.9,2.7,-10,350); 3.9,4.6 3.9,10"),
    ('ṙ', 3.9, "0.6,10 0.6,4.4; 0.6,6.4 (2.6,6.2,2,1.7,-175,-50)"),
];

fn parse(spec: &str) -> Vec<Stroke> {
    let mut out = Vec::new();
    for part in spec.split(';') {
        let (mut points, mut fill, mut thick) = (Vec::new(), false, 1.0);
        let mut rest = part.trim();
        while !rest.is_empty() {
            if let Some(r) = rest.strip_prefix('F') {
                fill = true;
                rest = r.trim_start();
                continue;
            }
            if let Some(r) = rest.strip_prefix('@') {
                let end = r.find(' ').unwrap_or(r.len());
                thick = r[..end].parse().unwrap_or(1.0);
                rest = r[end..].trim_start();
                continue;
            }
            if let Some(r) = rest.strip_prefix('(') {
                let end = r.find(')').unwrap_or(r.len());
                let v: Vec<f32> = r[..end].split(',').filter_map(|n| n.trim().parse().ok()).collect();
                if let [cx, cy, rx, ry, from, to] = v[..] {
                    let n = (((to - from).abs() / 6.0).ceil() as usize).max(2);
                    for i in 0..=n {
                        let a = (from + (to - from) * i as f32 / n as f32).to_radians();
                        points.push((cx + rx * a.cos(), cy + ry * a.sin()));
                    }
                }
                rest = r.get(end + 1..).unwrap_or("").trim_start();
                continue;
            }
            let end = rest.find(' ').unwrap_or(rest.len());
            if let Some((x, y)) = rest[..end].split_once(',')
                && let (Ok(x), Ok(y)) = (x.parse(), y.parse())
            {
                points.push((x, y));
            }
            rest = rest[end..].trim_start();
        }
        if !points.is_empty() {
            out.push(Stroke { points, fill, thick });
        }
    }
    out
}

static GLYPHS: LazyLock<HashMap<char, Glyph>> = LazyLock::new(|| LETTERS.iter().map(|(c, wide, spec)| (*c, Glyph { wide: *wide, strokes: parse(spec) })).collect());

/// The letter drawn for `c`: capitals for small letters, a letter for the same letter with an accent, and the like.
pub(crate) fn fold(c: char) -> char {
    let c = match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'A',
        'ç' | 'Ç' => 'C',
        'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => 'E',
        'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => 'I',
        'ñ' | 'Ñ' => 'N',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => 'O',
        'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => 'U',
        'ý' | 'ÿ' | 'Ý' => 'Y',
        'ß' => 'S',
        '’' | '‘' | '`' => '\'',
        '“' | '”' => '"',
        '–' | '—' | '‐' => '-',
        '…' => '.',
        '·' => '•',
        '\t' => ' ',
        c => c,
    };
    c.to_ascii_uppercase()
}

/// Whether there's a letter of its own for every one of `text`'s, a space and what `fold` makes of them aside.
#[cfg(test)]
pub(crate) fn has_all(text: &str) -> bool {
    text.chars().map(fold).all(|c| c == ' ' || GLYPHS.contains_key(&c))
}

fn glyph(c: char) -> Option<&'static Glyph> {
    GLYPHS.get(&fold(c)).or_else(|| GLYPHS.get(&'?'))
}

/// A letter's strokes as the pen draws them, for what's built of them elsewhere (the skate park's signs): how wide it is, and each
/// stroke's points, x across and y down from the capitals' top (10 at the baseline), and whether it's filled. None for a space.
/// A letter's strokes, each its points and whether it's filled (`pen`).
pub(crate) type Strokes = Vec<(Vec<(f32, f32)>, bool)>;

pub(crate) fn pen(c: char) -> Option<(f32, Strokes)> {
    (fold(c) != ' ').then(|| glyph(c)).flatten().map(|g| (g.wide, g.strokes.iter().map(|s| (s.points.clone(), s.fill)).collect()))
}

/// A letter laid down: where its picture's corner is from the pen (on the capitals' top), and each pixel's cover, 0 to 255.
pub(super) struct Mask {
    pub x: i32,
    pub y: i32,
    pub w: usize,
    pub h: usize,
    pub a: Vec<u8>,
}

fn segment(p: P, a: P, b: P) -> f32 {
    let (pa, ba) = ((p.0 - a.0, p.1 - a.1), (b.0 - a.0, b.1 - a.1));
    let t = ((pa.0 * ba.0 + pa.1 * ba.1) / (ba.0 * ba.0 + ba.1 * ba.1).max(1e-9)).clamp(0.0, 1.0);
    ((pa.0 - ba.0 * t).powi(2) + (pa.1 - ba.1 * t).powi(2)).sqrt()
}

/// How far `p` is outside `points` closed up, less than none inside.
fn polygon(p: P, points: &[P]) -> f32 {
    let (mut d, mut inside) = (f32::MAX, false);
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        d = d.min(segment(p, a, b));
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    if inside { -d } else { d }
}

/// How far `p` is outside a stroke along `points`, `t` each side of it: round at its ends, or (`square`) cut off square there, as
/// a grotesque's are, as far out as a round end would reach: level, at the capitals' top and the baseline (`lines`, where an end
/// on one of them is), and across the stroke elsewhere. A dot is round, or square.
fn along(p: P, points: &[P], t: f32, square: bool, lines: (f32, f32)) -> f32 {
    if points.len() == 1 {
        let (dx, dy) = ((p.0 - points[0].0).abs(), (p.1 - points[0].1).abs());
        return if square { dx.max(dy) - t } else { (dx * dx + dy * dy).sqrt() - t };
    }
    let last = points.len() - 2;
    let closed = points[0] == points[points.len() - 1];
    // Beyond an end, its cut: level at a line it's on, and across the stroke, the way it's going (`out`), anywhere else.
    let cut = |end: P, out: (f32, f32)| -> f32 {
        let near = |line: f32| (end.1 - line).abs() < 0.05 * (lines.1 - lines.0).abs().max(1.0);
        if near(lines.0) {
            end.1 - p.1 - t
        } else if near(lines.1) {
            p.1 - end.1 - t
        } else {
            (p.0 - end.0) * out.0 + (p.1 - end.1) * out.1 - t
        }
    };
    let mut d = f32::MAX;
    for (i, ab) in points.windows(2).enumerate() {
        let (a, b) = (ab[0], ab[1]);
        let mut e = segment(p, a, b) - t;
        if square && !closed && (i == 0 || i == last) {
            let long = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt().max(1e-6);
            let (ux, uy) = ((b.0 - a.0) / long, (b.1 - a.1) / long);
            let on = (p.0 - a.0) * ux + (p.1 - a.1) * uy;
            if i == 0 && on < 0.0 {
                e = e.max(cut(a, (-ux, -uy)));
            }
            if i == last && on > long {
                e = e.max(cut(b, (ux, uy)));
            }
        }
        d = d.min(e);
    }
    d
}

/// `strokes` laid down at `sx` pixels a unit across and `sy` down, `r` pixels each side of a stroke and `grow` more (an edge
/// round it), the units' corner at (`r`, `r`) from the pen; slanted `lean` units right for each one up; their ends round, or
/// `square`.
fn lay(strokes: &[Stroke], (sx, sy): (f32, f32), r: f32, lean: f32, square: bool, grow: f32) -> Mask {
    let to_px = |(x, y): P| (r + (x + lean * (10.0 - y)) * sx, r + y * sy);
    let lines = (r, r + 10.0 * sy);
    // Each stroke in pixels: its points, whether it's filled, and how far its edge is from its middle.
    type InPixels = (Vec<P>, bool, f32);
    let px: Vec<InPixels> = strokes.iter().map(|st| (st.points.iter().map(|p| to_px(*p)).collect(), st.fill, st.thick * r + grow)).collect();
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (points, _, t) in &px {
        for (x, y) in points {
            (x0, y0, x1, y1) = (x0.min(x - t), y0.min(y - t), x1.max(x + t), y1.max(y + t));
        }
    }
    let (left, top) = ((x0 - 1.0).floor() as i32, (y0 - 1.0).floor() as i32);
    let (w, h) = (((x1 + 1.0).ceil() as i32 - left).max(1) as usize, ((y1 + 1.0).ceil() as i32 - top).max(1) as usize);
    let mut a = vec![0u8; w * h];
    for j in 0..h {
        for i in 0..w {
            let p = (left as f32 + i as f32 + 0.5, top as f32 + j as f32 + 0.5);
            let mut d = f32::MAX;
            for (points, fill, t) in &px {
                let e = if *fill { polygon(p, points) - (t - grow) * 0.2 - grow } else { along(p, points, *t, square, lines) };
                d = d.min(e);
            }
            a[j * w + i] = ((0.5 - d).clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    Mask { x: left, y: top, w, h, a }
}

/// A letter at a size: the letter, and its face's capital, stroke, lean, squeeze, edge and ends, in fixed steps.
type Key = (char, u32, u32, u32, u32, u32, bool);

thread_local! {
    static LAID: RefCell<HashMap<Key, Rc<Mask>>> = RefCell::new(HashMap::new());
}

/// Lets go of every letter laid down on this thread, and of Windows' faces (fonts.rs): the pop-out's closed.
pub(crate) fn forget() {
    LAID.with(|l| l.borrow_mut().clear());
    fonts::forget();
    super::motion::letters::forget();
}

/// Whether `c` (as `fold` has it) is one of the marks drawn in the stroke letters whatever face a run's cast in: the ticker's
/// arrows, the music's note and the PimpStar's cursive, which are ours.
fn ours(c: char) -> bool {
    matches!(c, '▲' | '▼' | '►' | '♪' | 'ṗ' | 'ỉ' | 'ṁ' | 'ṡ' | 'ṫ' | 'ȧ' | 'ṙ')
}

/// What a run of letters is painted in: one color, or one at the capitals' top going to another at their foot.
#[derive(Clone, Copy)]
pub(crate) enum Paint {
    Flat(Rgb),
    Down(Rgb, Rgb),
}

impl From<Rgb> for Paint {
    fn from(c: Rgb) -> Paint {
        Paint::Flat(c)
    }
}

/// A size and weight of the letters: how tall a capital is in pixels, how thick a stroke, and how much room between letters.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Face {
    pub cap: f32,
    pub weight: f32,
    pub track: f32,
    /// How far right a letter leans, for each unit up.
    pub lean: f32,
    /// How wide the letters are, as a part of their own width: less than 1, condensed.
    pub squeeze: f32,
    /// Whether the strokes' ends are cut square, rather than round.
    pub square: bool,
    /// How much further each side the strokes are laid than their weight, in pixels: an edge round the letters, drawn under
    /// them, which moves the pen no differently.
    pub grow: f32,
    /// What its words are for, if they're set in Windows' own faces (fonts.rs): then `weight`, `track`, `squeeze` and `square`
    /// are only for the stroke letters that stand in, and the room between letters is the cast's.
    pub cast: Option<&'static Cast>,
    /// Whether its small letters stay small, set in a Windows face (the stroke letters that stand in have only capitals).
    pub cased: bool,
}

impl Face {
    /// Capitals `cap` pixels tall, strokes `weight` thick, the room between letters a fifth of a capital.
    pub const fn new(cap: f32, weight: f32) -> Face {
        Face { cap, weight, track: cap * 0.19, lean: 0.0, squeeze: 1.0, square: false, grow: 0.0, cast: None, cased: false }
    }

    /// The same, set in the face `cast` picks, where it's installed.
    pub const fn cast(self, cast: &'static Cast) -> Face {
        Face { cast: Some(cast), ..self }
    }

    /// The same, `k` as wide (less than 1, condensed) and its ends cut square.
    pub const fn squared(self, k: f32) -> Face {
        Face { squeeze: k, square: true, ..self }
    }

    /// The same laid `by` pixels thicker each side, for an edge under the letters that leaves them where they are.
    pub const fn grown(self, by: f32) -> Face {
        Face { grow: by, ..self }
    }

    /// The same, with `track` pixels between letters.
    pub const fn tracked(self, track: f32) -> Face {
        Face { track, ..self }
    }

    /// The same, its small letters kept small where it's set in a Windows face.
    pub const fn cased(self) -> Face {
        Face { cased: true, ..self }
    }

    /// The same, leaning.
    pub const fn leaning(self, lean: f32) -> Face {
        Face { lean, ..self }
    }

    /// Pixels a unit, and pixels each side of a stroke.
    fn scale(&self) -> (f32, f32) {
        let r = self.weight / 2.0;
        (((self.cap - self.weight) / 10.0).max(0.1), r)
    }

    /// Pixels a unit across, as squeezed.
    fn across(&self) -> f32 {
        self.scale().0 * self.squeeze
    }

    fn space(&self) -> f32 {
        self.cap * 0.34
    }

    /// The Windows face it's set in on this thread, if it's cast and one of the cast's cuts is installed.
    fn font(&self) -> Option<Font> {
        self.cast.and_then(fonts::pick)
    }

    /// How big `font`'s set for capitals as tall as this face's: pixels an em.
    fn em(&self, font: Font) -> f32 {
        self.cap / font.cap
    }

    /// The room between letters: the cast's, in `font`; the stroke letters' own otherwise.
    fn gap(&self, font: Option<Font>) -> f32 {
        match (font, self.cast) {
            (Some(f), Some(cast)) => cast.track * self.em(f),
            _ => self.track,
        }
    }

    /// Whether `c` is drawn in `font` (rather than in the stroke letters), and how far the pen goes for it there, in ems.
    fn in_font(&self, font: Option<Font>, c: char) -> Option<(Font, f32)> {
        let f = font?;
        let c = self.folded(c);
        if ours(c) {
            return None;
        }
        fonts::advance(f, c).map(|a| (f, a))
    }

    /// `c` as it's set in a Windows face: as `fold` has it, but small, if it was and the face is `cased`.
    fn folded(&self, c: char) -> char {
        let f = fold(c);
        if self.cased && c.is_lowercase() { f.to_ascii_lowercase() } else { f }
    }

    /// How far the pen goes for `c`, set in `font` where it's drawn there.
    fn advance(&self, font: Option<Font>, c: char) -> f32 {
        if let Some((f, a)) = self.in_font(font, c) {
            return a * self.em(f) + self.gap(font);
        }
        if fold(c) == ' ' {
            return self.space() + self.gap(font);
        }
        let r = self.scale().1;
        glyph(c).map_or(0.0, |g| g.wide * self.across() + 2.0 * r) + self.gap(font)
    }

    /// How much nearer `c` goes to `before` than their widths say, in pixels: `font`'s kerning, where both are drawn in it.
    fn kern(&self, font: Option<Font>, before: Option<char>, c: char) -> f32 {
        let Some(b) = before else { return 0.0 };
        match (self.in_font(font, b), self.in_font(font, c)) {
            (Some((f, _)), Some(_)) => fonts::kern(f, self.folded(b), self.folded(c)) * self.em(f),
            _ => 0.0,
        }
    }

    /// The room between its letters as they're drawn, in pixels: the cast's in a Windows face, its own in the stroke letters.
    pub fn tracking(&self) -> f32 {
        self.gap(self.font())
    }

    /// How wide `text` is, in pixels.
    pub fn width(&self, text: &str) -> usize {
        let font = self.font();
        let (mut all, mut before) = (0.0, None);
        for c in text.chars() {
            all += self.kern(font, before, c) + self.advance(font, c);
            before = Some(c);
        }
        (all - if text.is_empty() { 0.0 } else { self.gap(font) }).round().max(0.0) as usize
    }

    /// `c`'s picture in `font` (`quarters` of a pixel right of a whole one), or in the stroke letters.
    fn laid(&self, font: Option<Font>, c: char, quarters: u8) -> Option<Rc<Mask>> {
        match self.in_font(font, c) {
            Some((f, _)) => fonts::mask(f, self.folded(c), self.em(f), self.lean, self.grow, quarters),
            None => self.mask(c),
        }
    }

    /// How far below its baseline `text`'s ink goes, in pixels, if it does: a comma's tail, a Q's.
    pub fn below(&self, text: &str) -> i32 {
        let font = self.font();
        let foot = self.cap.round() as i32;
        text.chars().filter_map(|c| self.laid(font, c, 0)).map(|m| m.y + m.h as i32 - foot).max().unwrap_or(0).max(0)
    }

    /// How far past its width it leans out at the top, in pixels.
    pub fn overhang(&self) -> f32 {
        match self.font() {
            Some(_) => self.lean * self.cap,
            None => self.lean * (self.cap - self.weight) * self.squeeze,
        }
    }

    fn mask(&self, c: char) -> Option<Rc<Mask>> {
        let c = fold(c);
        if c == ' ' {
            return None;
        }
        let g = glyph(c)?;
        let key = (c, (self.cap * 8.0) as u32, (self.weight * 16.0) as u32, (self.lean * 100.0) as u32, (self.squeeze * 100.0) as u32, (self.grow * 16.0) as u32, self.square);
        Some(LAID.with(|l| {
            l.borrow_mut()
                .entry(key)
                .or_insert_with(|| {
                    let (s, r) = self.scale();
                    Rc::new(lay(&g.strokes, (self.across(), s), r, self.lean, self.square, self.grow))
                })
                .clone()
        }))
    }

    /// Each pixel `text` covers with its top left corner at (`x`, `y`), and how much (0 to 1), to `put`. Where its right side is.
    pub fn each(&self, text: &str, x: i32, y: i32, mut put: impl FnMut(i32, i32, f32)) -> i32 {
        let font = self.font();
        let (mut pen, mut before) = (x as f32, None);
        for c in text.chars() {
            pen += self.kern(font, before, c);
            // In a Windows face, a letter's laid where the pen is to a quarter of a pixel; a stroke letter, to a pixel.
            let quarters = (pen * 4.0).round() as i32;
            let at = if self.in_font(font, c).is_some() { quarters.div_euclid(4) } else { pen.round() as i32 };
            if let Some(m) = self.laid(font, c, quarters.rem_euclid(4) as u8) {
                let (gx, gy) = (at + m.x, y + m.y);
                for j in 0..m.h {
                    for i in 0..m.w {
                        let a = m.a[j * m.w + i];
                        if a > 0 {
                            put(gx + i as i32, gy + j as i32, f32::from(a) / 255.0);
                        }
                    }
                }
            }
            pen += self.advance(font, c);
            before = Some(c);
        }
        (pen - if text.is_empty() { 0.0 } else { self.gap(font) }).round() as i32
    }

    /// `text` with its top left corner at (`x`, `y`) (the capitals' top). Where its right side is.
    pub fn draw(&self, p: &mut Pic, text: &str, x: i32, y: i32, paint: impl Into<Paint>) -> i32 {
        let paint = paint.into();
        let cap = self.cap.max(1.0);
        self.each(text, x, y, |px, py, a| {
            let color = match paint {
                Paint::Flat(c) => c,
                Paint::Down(top, foot) => mix(top, foot, (py - y) as f32 / cap),
            };
            p.blend(px, py, color, a);
        })
    }

    /// The same with a soft shadow under it, down and right, so that it reads on anything, as the channels' letters did.
    pub fn shadowed(&self, p: &mut Pic, text: &str, x: i32, y: i32, paint: impl Into<Paint>, shadow: Rgb) -> i32 {
        let off = (self.cap / 11.0).round().max(1.0) as i32;
        self.each(text, x + off + 1, y + off + 1, |px, py, a| p.blend(px, py, shadow, a * 0.35));
        self.each(text, x + off, y + off, |px, py, a| p.blend(px, py, shadow, a * 0.8));
        self.draw(p, text, x, y, paint)
    }

    /// `text` with its middle at `cx`.
    pub fn centred(&self, p: &mut Pic, text: &str, cx: i32, y: i32, paint: impl Into<Paint>, shadow: Option<Rgb>) -> i32 {
        let x = cx - self.width(text) as i32 / 2;
        match shadow {
            Some(s) => self.shadowed(p, text, x, y, paint, s),
            None => self.draw(p, text, x, y, paint),
        }
    }

    /// `text` with its right side at `right`.
    pub fn right(&self, p: &mut Pic, text: &str, right: i32, y: i32, paint: impl Into<Paint>, shadow: Option<Rgb>) -> i32 {
        let x = right - self.width(text) as i32;
        match shadow {
            Some(s) => self.shadowed(p, text, x, y, paint, s),
            None => self.draw(p, text, x, y, paint),
        }
    }

    /// `text` cut into lines no wider than `wide` pixels, between words; a word wider than a line on its own is cut.
    pub fn wrap(&self, text: &str, wide: usize) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        let mut line = String::new();
        for word in text.split_whitespace() {
            let tried = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if self.width(&tried) <= wide {
                line = tried;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            let mut rest = word.to_string();
            while self.width(&rest) > wide && rest.chars().count() > 1 {
                let mut cut = rest.chars().count() - 1;
                while cut > 1 && self.width(&rest.chars().take(cut).collect::<String>()) > wide {
                    cut -= 1;
                }
                lines.push(rest.chars().take(cut).collect());
                rest = rest.chars().skip(cut).collect();
            }
            line = rest;
        }
        if !line.is_empty() {
            lines.push(line);
        }
        lines
    }

    /// `text` cut short to fit `wide` pixels, with a dot to say so if it was.
    pub fn fit(&self, text: &str, wide: usize) -> String {
        if self.width(text) <= wide {
            return text.to_string();
        }
        let mut cut: String = text.to_string();
        while !cut.is_empty() && self.width(&format!("{cut}.")) > wide {
            cut.pop();
        }
        format!("{}.", cut.trim_end())
    }

    /// `text` as it fits in `wide`: in this face down to four fifths of its size, cut short to fit if it must; and how much lower
    /// its capitals' top goes than this face's, for its baseline to be where this face's is.
    pub fn to_fit(self, text: &str, wide: usize) -> (Face, String, i32) {
        let f = self.shrunk_to(text, wide, self.cap * 0.8);
        (f, f.fit(text, wide), (self.cap - f.cap).round() as i32)
    }

    /// The face as big as fits `text` in `wide`, at most this big and at least `least` pixels a capital.
    pub fn shrunk_to(self, text: &str, wide: usize, least: f32) -> Face {
        let mut f = self;
        while f.width(text) > wide && f.cap > least {
            let k = (f.cap - 1.0) / f.cap;
            f = Face { cap: f.cap - 1.0, weight: f.weight * k, track: f.track * k, grow: f.grow * k, ..f };
        }
        f
    }
}

/// The cursive of the PimpStar's logo: `text` (in p, i, m, s, t, a, r) in its joined letters, leaning.
pub(crate) fn cursive(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'p' => 'ṗ',
            'i' => 'ỉ',
            'm' => 'ṁ',
            's' => 'ṡ',
            't' => 'ṫ',
            'a' => 'ȧ',
            'r' => 'ṙ',
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_has_strokes_and_stays_in_its_width() {
        for &(c, wide, _) in LETTERS {
            let g = &GLYPHS[&c];
            assert!(!g.strokes.is_empty(), "{c}");
            for s in &g.strokes {
                for (x, _) in &s.points {
                    assert!(*x >= -0.25 && *x <= wide + 0.25, "{c}: {x} outside 0..{wide}");
                }
            }
        }
        for c in ('A'..='Z').chain('0'..='9') {
            assert!(GLYPHS.contains_key(&c), "no {c}");
        }
    }

    #[test]
    fn figures_are_all_as_wide_and_text_measures_what_it_draws() {
        let f = Face::new(20.0, 3.0);
        assert!(('0'..='9').all(|d| f.advance(None, d) == f.advance(None, '0')));
        let mut p = Pic::new(400, 40);
        p.rect(0, 0, 400, 40, [0, 0, 0]);
        let right = f.draw(&mut p, "IT GON RAIN!", 10, 8, [255, 255, 255]);
        assert_eq!(right, 10 + f.width("IT GON RAIN!") as i32);
        let lit: Vec<usize> = (0..400).filter(|x| (0..40).any(|y| p.get(*x, y)[0] > 128)).collect();
        assert!(lit.first().is_some_and(|x| (9..=11).contains(x)) && lit.last().is_some_and(|x| (*x as i32 - right).abs() <= 2), "{lit:?} {right}");
        // Its capitals are as tall as the face says, give or take the edge's half pixel.
        let rows: Vec<usize> = (0..40).filter(|y| (0..400).any(|x| p.get(x, *y)[0] > 128)).collect();
        assert_eq!((rows[0], *rows.last().unwrap_or(&0)), (8, 27), "{rows:?}");
    }

    #[test]
    fn small_letters_and_accents_are_drawn_as_capitals() {
        let f = Face::new(12.0, 1.6);
        assert_eq!(fold('é'), 'E');
        assert_eq!(f.width("ab"), f.width("AB"));
        assert!(has_all("Partly sunny, with a high near 58°."));
        assert_eq!(f.width("☃"), f.width("?"));
    }

    #[test]
    fn words_wrap_between_words_and_long_ones_are_cut() {
        let f = Face::new(10.0, 1.4);
        let lines = f.wrap("SHOWERS LIKELY AFTER MIDNIGHT", f.width("MIDNIGHT") + 2);
        assert_eq!(lines, ["SHOWERS", "LIKELY", "AFTER", "MIDNIGHT"]);
        let lines = f.wrap("A SUPERCALIFRAGILISTIC DAY", 60);
        assert!(lines.iter().all(|l| f.width(l) <= 60), "{lines:?}");
        assert!(f.fit("SPRINGFIELD", 40).ends_with('.'));
    }
}
