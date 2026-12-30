//! Korhalter Eighty: Edith Korhalter's layouts on a grid. Every kick knocks a piece out of place, and it's put back, and counted.
//!
//! Her rules:
//!
//! - everything's on a grid of 80 units, eight across and six down, and what's smaller than that is on one of 10;
//! - two colors, one for the page and one for the margin and what's set on the page (which is which is the play's to say), and no third but the
//!   two flat tints of them a video's printed with;
//! - one face, and capitals 10, 20, 40, 80 units tall and on, doubling, flush left;
//! - out of place in no time at all; back at 10 units a frame, and stopped dead. She has one pair of hands: one piece goes back at a time;
//! - type never travels. It's set, a line every four frames, and gone in one;
//! - nothing eases, fades, tilts, blurs or throws a shadow. Only the color goes out of a row, as it goes home.
//!
//! A video's printed in her two colors, in four rows (five on a set), with her margin down its right side and along its foot. The one along its
//! foot's two places deep, so that what's set in it is where every TV shows it. A kick knocks a row out into the margin, and into full color,
//! and leaves its number in the empty place. A hard one takes two, and a loud chorus is more than she can put back: they're all out, and it's
//! whole again. Her own pages aren't safe from it either.

use std::sync::OnceLock;

use super::super::house::{Air, House, Lines, Mark, Span};
use super::super::look::cast_for;
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::letters::{Set, in_order, word};
use crate::feed::motion::{How, Stage};
use crate::feed::pic::{Rgb, mix};
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

const PAPER: Rgb = [0xf3, 0xb6, 0xa0];
const INK: Rgb = [0x0e, 0x2a, 0x27];
/// Two screens of that ink on that paper, for a video: they're the same two colors, further apart or closer.
const DEEP: Rgb = [0x2e, 0x50, 0x49];
const HALF: Rgb = [0x74, 0x8e, 0x82];

/// The one face she has. It comes in one weight.
static FACE: Cast = Cast { role: "Korhalter's type", cuts: &[Cut::new("Franklin Gothic", 400, NORMAL), Cut::new("Franklin Gothic Medium", 400, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };

/// A place on her grid; the small unit; and how many places there are across and down.
const EIGHTY: f32 = 80.0;
const TEN: f32 = 10.0;
const ACROSS: usize = 8;
const DOWN: usize = 6;
/// The video in her page: how many rows at the most, which is a set's, and how many in the pop-out, for the margin at its foot to have room for
/// what's to be read; and how wide it is.
const ROWS: usize = 5;
const SHOWN: usize = 4;
const WIDE: f32 = 560.0;

fn rows(small: bool) -> usize {
    if small { ROWS } else { SHOWN }
}

/// How much is trimmed off the video's top, and as much off its foot, for its rows to be on the grid.
fn trimmed(small: bool) -> f32 {
    (420.0 - rows(small) as f32 * EIGHTY) / 2.0
}

/// A frame, as she counts them; how long a row's left lying before she comes for it; and how fast it goes back, in units a second.
const FRAME: f64 = 1.0 / 30.0;
const WAIT: f64 = 6.0 * FRAME;
const BACK: f64 = 300.0;

/// Her name for the channel is always here: its left edge, and the line it stands on.
const LEFT: f32 = 80.0;
const LINE: f32 = 320.0;
/// The mark's place, in the margin under the end of the video: its left and its top. It's one of the grid's, and all of it's in title safe.
const MARK: P = (480.0, 320.0);

/// Frames of an ident before the cut, when it's over but for the mark, and how many there are.
const CUT: f32 = 33.0;
const OVER: f32 = 93.0;
const LAST: f32 = 105.0;

// --- The name -------------------------------------------------------------------------------------------------------------------------------

/// The channel's name, cut again so that every edge of it's on the small unit. `cap` is how tall it is here.
struct Name {
    cap: f32,
    all: Path,
    /// Its 1, and the drop that's the eye of its p.
    one: Path,
    drop: Path,
}

impl Name {
    fn new(cap: f32, p: &str, drop: &str, h: &str, one: &str) -> Name {
        let (drop, one) = (Path::svg(drop), Path::svg(one));
        let all = Path::svg(p).and(turned_round(&drop)).and(Path::svg(h)).and(one.clone());
        Name { cap, all, one, drop }
    }

    /// Where it goes to be `cap` tall, flush left from `x`, standing on `y`.
    fn at(&self, x: f32, y: f32, cap: f32) -> Map {
        put(x, y - cap, cap / self.cap, 0.0)
    }

    /// Where it always is, on this stage.
    fn home(&self) -> Map {
        self.at(LEFT, LINE, self.cap)
    }
}

/// It at 160 units, for the pop-out.
fn name() -> &'static Name {
    static NAME: OnceLock<Name> = OnceLock::new();
    NAME.get_or_init(|| {
        Name::new(
            160.0,
            "M0 40H70A60 60 0 0 1 70 160H50V220H0Z",
            "M70 60C76 78 90 92 90 110A20 20 0 0 1 50 110C50 92 64 78 70 60Z",
            "M140 0H190V60H220V0H270V160H220V100H190V160H140Z",
            "M280 60V40L310 0H360V160H310V60Z",
        )
    })
}

/// And at 200, where a tenth of it is one pixel: for a set, and for the mark, a tenth as big.
fn little() -> &'static Name {
    static NAME: OnceLock<Name> = OnceLock::new();
    NAME.get_or_init(|| {
        Name::new(
            200.0,
            "M0 50H85A75 75 0 0 1 85 200H60V270H0Z",
            "M85 70C91 92 110 110 110 135A25 25 0 0 1 60 135C60 110 79 92 85 70Z",
            "M170 0H230V70H270V0H330V200H270V130H230V200H170Z",
            "M340 70V50L380 0H450V200H390V70Z",
        )
    })
}

fn named(s: &Stage) -> &'static Name {
    if s.small() { little() } else { name() }
}

/// The same shape the other way round: a hole, in what it's added to.
fn turned_round(path: &Path) -> Path {
    Path { runs: path.runs.iter().map(|run| run.iter().rev().copied().collect()).collect() }
}

/// What of `path` is inside a box.
fn cut(path: &Path, [l, t, r, b]: [f32; 4]) -> Path {
    let mut out = Path::default();
    for run in &path.runs {
        let mut run = run.clone();
        // What's inside each side in turn, and where it crosses.
        for side in 0..4 {
            let inside = |p: P| match side {
                0 => p.0 - l,
                1 => r - p.0,
                2 => p.1 - t,
                _ => b - p.1,
            };
            let mut kept = Vec::with_capacity(run.len() + 4);
            for i in 0..run.len() {
                let (p, q) = (run[i], run[(i + 1) % run.len()]);
                let (a, c) = (inside(p), inside(q));
                if a >= 0.0 {
                    kept.push(p);
                }
                if (a >= 0.0) != (c >= 0.0) {
                    let k = a / (a - c);
                    kept.push((p.0 + (q.0 - p.0) * k, p.1 + (q.1 - p.1) * k));
                }
            }
            run = kept;
        }
        if run.len() > 2 {
            out.runs.push(run);
        }
    }
    out
}

/// Whether a place is inside `path`.
fn holds(path: &Path, (x, y): P) -> bool {
    let mut round = 0;
    for run in &path.runs {
        for i in 0..run.len() {
            let (a, b) = (run[i], run[(i + 1) % run.len()]);
            if (a.1 <= y) != (b.1 <= y) && a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0) > x {
                round += if a.1 < b.1 { 1 } else { -1 };
            }
        }
    }
    round != 0
}

// --- Her hands ------------------------------------------------------------------------------------------------------------------------------

/// The video's rows, and which she has hold of.
#[derive(Clone, Default)]
struct Hands {
    /// Rows that are out, the longest first, each with when it was knocked.
    out: Vec<(usize, f64)>,
    /// When she took hold of the first of them, or will.
    took: Option<f64>,
    now: f64,
    /// How often she's been interrupted, and which of those left each row where it is.
    knocks: u32,
    which: [u32; ROWS],
    /// How many rows there are.
    rows: usize,
}

impl Hands {
    /// All that's happened up to `now`. After a clock that's gone back, or missed a while, everything's in its place.
    fn go(&mut self, now: f64) {
        if now < self.now || now - self.now > 1.5 {
            self.out.clear();
            self.took = None;
        }
        self.now = now;
        while let Some(&(_, when)) = self.out.first() {
            let took = *self.took.get_or_insert(when + WAIT);
            let done = took + f64::from(EIGHTY) / BACK;
            if done > now {
                break;
            }
            self.out.remove(0);
            self.took = self.out.first().map(|(_, when)| (when + WAIT).max(done));
        }
    }

    /// One more knocked out: `face`, if that's in its place, or another that is, or else the one she's just putting back. With every one lying
    /// out, there's nothing to knock.
    fn knock(&mut self, by: f32, face: Option<usize>) {
        let home: Vec<usize> = (0..self.rows).filter(|r| self.out.iter().all(|(o, _)| o != r)).collect();
        let row = if home.is_empty() {
            let Some(&(row, _)) = self.out.first().filter(|_| self.took.is_some_and(|t| t < self.now)) else { return };
            self.out.remove(0);
            self.took = self.out.first().map(|(_, when)| (when + WAIT).max(self.now));
            row
        } else if let Some(row) = face.filter(|f| home.contains(f)) {
            row
        } else {
            home[((by * home.len() as f32) as usize).min(home.len() - 1)]
        };
        self.knocks += 1;
        self.which[row] = self.knocks;
        self.out.push((row, self.now));
    }

    /// Every one of them out, and nobody touching them yet: how a video begins.
    fn all_out(&mut self) {
        (0..self.rows).for_each(|_| if self.out.len() < self.rows { self.knock(0.0, None) });
        self.out.iter_mut().for_each(|(_, when)| *when = self.now);
        self.took = None;
    }

    /// How far out a row is, in units.
    fn far(&self, row: usize) -> f32 {
        match self.out.iter().position(|(r, _)| *r == row) {
            None => 0.0,
            Some(0) => (EIGHTY - ((self.now - self.took.unwrap_or(self.now)).max(0.0) * BACK) as f32).clamp(0.0, EIGHTY),
            Some(_) => EIGHTY,
        }
    }
}

// --- The house ------------------------------------------------------------------------------------------------------------------------------

/// How far out of its place a piece is, so many frames after it was knocked: left `lying` for some, and then put back.
fn away(frames: f32, lying: f32) -> f32 {
    (EIGHTY - (frames - lying).max(0.0) * TEN).clamp(0.0, EIGHTY)
}

/// Her two colors, as this play has them.
#[derive(Clone, Copy)]
struct Two {
    /// The page.
    a: Rgb,
    /// The margin, and what's set on the page.
    b: Rgb,
}

/// What's set, where it stands, and how tall its capitals are.
type Line = (String, P, f32);

/// An ident that's on, and what it settles once and keeps to.
struct On {
    n: usize,
    /// When its first frame was, on the cue's clock.
    began: f64,
    /// Where it had got to, when it was last asked for.
    frame: f32,
    /// When that was.
    last: f64,
    /// Which beat it began on.
    beat: u32,
    /// The frame a kick was waited for until.
    go: Option<f32>,
    /// The page's own row that a kick has knocked out from under the finished name: in which frame, which interruption that was, and what the
    /// name's printed in on it.
    hit: Option<(f32, u32, Rgb)>,
    /// What's on each of its page's places, where there's much of it: set once.
    table: Vec<Path>,
    /// How much of what's behind the name has been dark since the cut, a picture's share on top of the last one's, and in how many pictures; and
    /// what the name's printed in for it, where there's no page under it.
    dark: f32,
    looks: u32,
    over: Option<Rgb>,
}

/// A pause: when it began, when it was last asked for, and when everything was back in its place.
struct Pause {
    began: f64,
    last: f64,
    tidy: Option<f64>,
}

pub(in super::super) struct Korhalter {
    hands: Hands,
    /// Which play this is, the last kick there was in it, and when that and the last snare were.
    seed: Option<u32>,
    kicks: u32,
    kicked: f64,
    snap: f32,
    snapped: f64,
    heard: f64,
    /// How much goes on in this song as a rule, against which a chorus is loud.
    usual: f32,
    /// How many videos there have been, and how many facts in this song, and where the last one's number stands in the picture.
    videos: u32,
    facts: u32,
    beside: usize,
    fact_at: f64,
    /// How dark the video's darkest is and how light its lightest, 0 to 255; and by how much what's between is lifted.
    levels: Option<[f32; 3]>,
    leveled: f64,
    /// The video as it came, before she printed it, and when it did.
    came: Vec<[u8; 4]>,
    printed: f64,
    /// A line of it, as it's being printed, and how light that is.
    line: Vec<[u8; 4]>,
    gray: Vec<u8>,
    on: Option<On>,
    pause: Option<Pause>,
    /// The last lines that were laid out, and what of.
    laid: (String, Vec<Line>),
    /// How much of the mark there was, and whether an ident set it there.
    much: f32,
    placed: bool,
}

pub(in super::super) fn new() -> Korhalter {
    Korhalter {
        hands: Hands::default(),
        seed: None,
        kicks: 0,
        kicked: f64::MIN,
        snap: 0.0,
        snapped: f64::MIN,
        heard: f64::MIN,
        usual: 0.0,
        videos: 0,
        facts: 0,
        beside: 0,
        fact_at: f64::MIN,
        levels: None,
        leveled: f64::MIN,
        came: Vec::new(),
        printed: f64::MIN,
        line: Vec::new(),
        gray: Vec::new(),
        on: None,
        pause: None,
        laid: (String::new(), Vec::new()),
        much: 0.0,
        placed: false,
    }
}

fn two(air: &Air) -> Two {
    if air.chance(1) < 0.4 { Two { a: PAPER, b: INK } } else { Two { a: INK, b: PAPER } }
}

/// `text` set flush left from `x`, standing on `y`, `cap` tall.
fn set(s: &mut Stage, text: &str, (x, y): P, cap: f32, c: Rgb) {
    s.say(&word(cast_for(text, &FACE), text, 0.0), (x, y - cap), cap, Set::Left, c);
}

/// Figures, each as wide as the next, as a timetable has to have them: `cap` tall, from `x`, standing on `y`.
fn figures(text: &str, (x, y): P, cap: f32) -> Path {
    let mut out = Path::default();
    let mut pen = x;
    for c in in_order(text).chars() {
        let w = word(&FACE, c.encode_utf8(&mut [0; 4]), 0.0);
        out = out.and(w.path().moved(&put(pen, y - cap, cap, 0.0)));
        pen += w.wide * cap;
    }
    out
}

/// An interruption's number, as she writes them.
fn count(n: u32) -> String {
    format!("{n:04}")
}

fn block(s: &mut Stage, x: f32, y: f32, w: f32, h: f32, c: Rgb) {
    s.fill(&Path::rect(x, y, w, h), &Map::ID, c);
}

fn bgr([r, g, b]: Rgb) -> [u8; 4] {
    [b, g, r, 255]
}

/// Which of `most` pixels a pixel's from when it's shown seven eighths as big, and how much of the next there is in it, of 256.
fn from(at: f32, most: usize) -> (usize, u32) {
    let v = (at * 8.0 / 7.0 - 0.5).clamp(0.0, most as f32 - 1.0);
    (v as usize, (v.fract() * 256.0) as u32)
}

fn light(p: [u8; 4]) -> u8 {
    ((u16::from(p[2]) * 77 + u16::from(p[1]) * 150 + u16::from(p[0]) * 29) >> 8) as u8
}

/// Between two pixels, `k` of 256 of the way: two of their bytes at a time.
#[inline(always)]
fn between(a: u32, b: u32, k: u32) -> u32 {
    const TWO: u32 = 0x00ff_00ff;
    let even = (((a & TWO) * (256 - k) + (b & TWO) * k + 0x0080_0080) >> 8) & TWO;
    let odd = (((a >> 8) & TWO) * (256 - k) + ((b >> 8) & TWO) * k + 0x0080_0080) & !TWO;
    even | odd
}

/// What reads on a video so much of which is `dark`: `b`, as on her page, but where that wouldn't, the other of the two.
fn reads(dark: f32, b: Rgb) -> Rgb {
    if dark > 0.45 { PAPER } else if dark < 0.35 { INK } else { b }
}

/// In an empty place, which interruption it was: as much of its number as what was there isn't back over. It's as far in from the picture's edge
/// as the place has room for, which is action safe, and no higher or lower than title safe.
fn numbered(s: &mut Stage, top: f32, far: f32, number: u32, c: Rgb) {
    s.fill(&cut(&figures(&count(number), (40.0, (top + 60.0).min(430.0)), TEN), [0.0, top, far, top + EIGHTY]), &Map::ID, c);
}

impl Korhalter {
    /// What the song's done since the last picture: a kick's an interruption. Asked by everything here, and answers once a picture.
    fn hear(&mut self, small: bool, air: &Air) {
        let now = air.cue.t;
        self.hands.rows = rows(small);
        if self.seed.replace(air.seed) != Some(air.seed) {
            self.hands = Hands { now, rows: rows(small), ..Hands::default() };
            (self.kicks, self.facts, self.usual) = (air.cue.kicks, 0, air.heat);
        }
        if self.heard == now {
            return;
        }
        if now < self.heard {
            (self.kicked, self.snapped) = (f64::MIN, f64::MIN);
        }
        let since = (now - self.heard).clamp(0.0, 1.0) as f32;
        self.heard = now;
        self.usual += (air.heat - self.usual) * (1.0 - (-since / 25.0).exp());
        self.hands.go(now);
        let was = std::mem::replace(&mut self.kicks, air.cue.kicks);
        if self.pause.as_ref().is_some_and(|p| (0.0..0.2).contains(&(now - p.last))) {
            return;
        }
        if air.cue.kicks > was && air.cue.kicks - was < 8 {
            self.kicked = now;
            // One row for each, and now and then a hard one takes two. Where it's got louder than it was, they take up to three, which is more than
            // she can put back; until she's used to it.
            let by = |i: u32| air.chance(air.cue.kicks.wrapping_mul(8).wrapping_add(100 + i));
            let more = ((air.heat - self.usual) * 14.0).clamp(0.0, 2.0) + if air.cue.kick > 0.75 { 0.25 } else { 0.0 };
            // Every other kick finds the biggest face there is.
            let face = air.heads.first().map(|((_, y), _)| ((y * 0.875 - trimmed(small)).max(0.0) / EIGHTY) as usize).filter(|_| by(6) < 0.5);
            for i in 0..1 + (more.min(2.0) + by(7) * 0.99) as u32 {
                self.hands.knock(by(i), face.filter(|_| i == 0));
            }
        }
        if air.cue.snap > self.snap + 0.2 {
            self.snapped = now;
        }
        self.snap = air.cue.snap;
    }

    /// How far to the right type is: a snare knocks it, for a frame.
    fn jogged(&self) -> f32 {
        if (0.0..FRAME).contains(&(self.heard - self.snapped)) { TEN } else { 0.0 }
    }

    /// The video's darkest, its lightest, and what makes its middle a middle, found again as it changes: ink has to be ink, and paper paper.
    fn level(&mut self, now: f64) -> [f32; 3] {
        let mut many = [0u32; 256];
        let step = (self.came.len() / 9000).max(1) | 1;
        let mut all = 0;
        for p in self.came.iter().step_by(step) {
            many[usize::from(light(*p))] += 1;
            all += 1;
        }
        let at = |share: f32| {
            let mut left = (all as f32 * share) as u32;
            for (i, n) in many.iter().enumerate() {
                if *n > left {
                    return i as f32;
                }
                left -= n;
            }
            255.0
        };
        let (dark, bright) = (at(0.03), at(0.985));
        let bright = bright.max(dark + 70.0);
        let middle = ((at(0.5) - dark) / (bright - dark)).clamp(0.05, 0.95);
        let new = [dark, bright, (0.56f32.ln() / middle.ln()).clamp(0.45, 1.5)];
        let soon = 1.0 - (-(now - self.leveled).clamp(0.0, 1.0) * 4.0).exp() as f32;
        self.leveled = now;
        let kept = match self.levels {
            // Another picture altogether is leveled at once.
            Some(was) if (was[0] - new[0]).abs() + (was[1] - new[1]).abs() + (was[2] - new[2]).abs() * 100.0 < 70.0 => std::array::from_fn(|i| was[i] + (new[i] - was[i]) * soon),
            _ => new,
        };
        self.levels = Some(kept);
        kept
    }

    /// What each lightness is printed as: ink, paper, or one of the two flat tints there are between them, with as little of a slope from one to
    /// the next as keeps an edge smooth; on a set, whose picture is all edges, much more of one.
    fn inks(&mut self, now: f64, small: bool) -> [u32; 256] {
        let steep = if small { 4.0 } else { 20.0 };
        let [dark, bright, lift] = self.level(now);
        let tones = [INK, DEEP, HALF, PAPER];
        std::array::from_fn(|i| {
            let v = ((i as f32 - dark) / (bright - dark)).clamp(0.0, 1.0).powf(lift);
            let v = v * v * (3.0 - 2.0 * v);
            let up = |from: f32| ((v - from) * steep + 0.5).clamp(0.0, 1.0);
            u32::from_le_bytes(bgr([0.16, 0.48, 0.78].iter().zip(tones.windows(2)).fold(INK, |c, (from, two)| if up(*from) > 0.0 { mix(two[0], two[1], up(*from)) } else { c })))
        })
    }

    /// The video as she has it: in her page, printed, its rows as far out as they are. The first `free` of the picture's six rows are left be.
    /// `empty` is what a row leaves behind it, and what's written there.
    fn print(&mut self, s: &mut Stage, Two { a, b }: Two, empty: Two, free: usize, now: f64) {
        let (w, h, k) = (s.w, s.h, s.k);
        let inks = self.inks(now, s.small());
        let px = |units: f32| (units * k + 0.5) as usize;
        // Seven eighths as big, and its top and its foot trimmed.
        let trim = trimmed(s.small());
        let across: Vec<(usize, u32)> = (0..px(WIDE)).map(|x| from(x as f32 + 0.5, w)).collect();
        let (far, rows): ([f32; ROWS], _) = (std::array::from_fn(|r| self.hands.far(r)), rows(s.small()));
        self.line.resize(w + 1, [0; 4]);
        self.gray.resize(w + 1, 0);
        let (line, gray) = (&mut self.line, &mut self.gray);
        for (y, row) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).enumerate() {
            let r = ((y as f32 + 0.5) / (EIGHTY * k)) as usize;
            if r < free {
                continue;
            }
            let Some(&far) = far.get(r).filter(|_| r < rows) else {
                row.fill(bgr(b));
                continue;
            };
            let out = px(far).min(w);
            row[..out].fill(bgr(empty.a));
            let (top, down) = from(y as f32 + 0.5 + trim * k, h);
            let low = (top + 1).min(h - 1);
            let (Some(top), Some(low)) = (self.came.get(top * w..(top + 1) * w), self.came.get(low * w..(low + 1) * w)) else { continue };
            for ((l, t), u) in line.as_flattened_mut().iter_mut().zip(top.as_flattened()).zip(low.as_flattened()) {
                *l = ((u16::from(*t) * (256 - down as u16) + u16::from(*u) * down as u16 + 128) >> 8) as u8;
            }
            line[w] = line[w - 1];
            // As far as it's out, that's how much color it's in: none in its place, all of it in the margin.
            let full = (far / EIGHTY * 256.0) as u32;
            let there = &mut row[out..];
            if full == 0 {
                for (g, l) in gray.iter_mut().zip(line.iter()) {
                    *g = light(*l);
                }
                for (p, &(x, over)) in there.iter_mut().zip(&across) {
                    let two = &gray[x..x + 2];
                    *p = inks[(((u32::from(two[0]) * (256 - over) + u32::from(two[1]) * over + 128) >> 8) & 255) as usize].to_le_bytes();
                }
            } else {
                for (p, &(x, over)) in there.iter_mut().zip(&across) {
                    let two = &line[x..x + 2];
                    let c = between(u32::from_le_bytes(two[0]), u32::from_le_bytes(two[1]), over);
                    *p = if full == 256 { c } else { between(inks[usize::from(light(c.to_le_bytes()))], c, full) }.to_le_bytes();
                }
            }
            row[(out + across.len()).min(w)..].fill(bgr(b));
        }
        if s.small() {
            // Her page again, as big as there's room for.
            if free < DOWN {
                block(s, WIDE, 400.0, EIGHTY, 60.0, a);
            }
            return;
        }
        // In each empty place, which interruption it was: as much of its number as the row's not back over.
        for (r, far) in far.into_iter().enumerate().filter(|(r, far)| *far > TEN && *r >= free) {
            numbered(s, r as f32 * EIGHTY, far, self.hands.which[r], empty.b);
        }
    }

    /// The video as it came, kept.
    fn keep(&mut self, s: &Stage, now: f64) {
        self.came.clear();
        self.came.extend_from_slice(s.pixels().as_chunks::<4>().0);
        self.printed = now;
    }

    /// One of the page's own rows, knocked `out` of it to the right: there's what's under the page on it, in color, and that drains to the page's as
    /// it goes home. The place it's left has its number in it.
    fn torn(&mut self, s: &mut Stage, row: usize, out: f32, Two { a, b }: Two, number: u32, now: f64) {
        let (w, k) = (s.w, s.k);
        let px = |units: f32| (units * k + 0.5) as usize;
        let top = row as f32 * EIGHTY;
        let (gone, full, page) = (px(out).min(w), (out / EIGHTY * 256.0).clamp(0.0, 256.0) as u32, u32::from_le_bytes(bgr(a)));
        for y in px(top)..px(top + EIGHTY).min(s.h) {
            let Some(to) = s.pixels_mut().as_chunks_mut::<4>().0.get_mut(y * w..(y + 1) * w) else { continue };
            self.line.clear();
            // Where the video hasn't been here to be printed, it's whatever's on the stage.
            self.line.extend_from_slice(self.came.get(y * w..(y + 1) * w).filter(|_| self.printed == now).unwrap_or(to));
            for (to, from) in to[gone..].iter_mut().zip(&self.line) {
                *to = between(page, u32::from_le_bytes(*from), full).to_le_bytes();
            }
            to[..gone].fill(bgr(b));
        }
        if !s.small() {
            numbered(s, top, out, number, a);
        }
    }

    /// The new video as it came, in one of her places or in all of them.
    fn show(&self, s: &mut Stage, x: f32, y: f32, w: f32, h: f32) {
        let k = s.k;
        let px = |v: f32, most: usize| ((v * k + 0.5).max(0.0) as usize).min(most);
        let (x0, x1, y0, y1) = (px(x, s.w), px(x + w, s.w), px(y, s.h), px(y + h, s.h));
        let wide = s.w;
        for y in y0..y1 {
            if let (Some(to), Some(from)) = (s.pixels_mut().as_chunks_mut::<4>().0.get_mut(y * wide + x0..y * wide + x1), self.came.get(y * wide + x0..y * wide + x1)) {
                to.copy_from_slice(from);
            }
        }
    }

    /// How much of a box of the bare video is darker than halfway between her two colors, to the eye. It's counted, not averaged: a lamp or two in a
    /// dark room doesn't make it a light one.
    fn dark(&self, s: &Stage, corners: [f32; 4]) -> f32 {
        let [l, t, r, low] = corners.map(|v| (v.max(0.0) * s.k) as usize);
        let (mut dark, mut n) = (0u32, 0u32);
        for row in self.came.chunks_exact(s.w).take(low).skip(t).step_by(3) {
            for p in row.iter().take(r).skip(l).step_by(3) {
                dark += u32::from(light(*p) < 112);
                n += 1;
            }
        }
        dark as f32 / n.max(1) as f32
    }

    /// What the name's printed in where there's no page under it. It's settled once in an ident, by what's been behind the name since the cut: a
    /// hall with its lamps going is light one moment and dark the next.
    fn over(&mut self, b: Rgb) -> Rgb {
        let Some(on) = &mut self.on else { return b };
        *on.over.get_or_insert(if on.looks == 0 { b } else { reads(on.dark / on.looks as f32, b) })
    }

    /// Her page at an eighth of its size, in the margin under the end of the video; how loud it is, in rules down its side; and the song's
    /// interruptions so far. As much of it as is `wide`, from the right.
    fn corner(&self, s: &mut Stage, two: Two, wide: f32, loud: f32) {
        let (x, y) = (MARK.0 + EIGHTY - wide, MARK.1);
        block(s, x, y, wide, EIGHTY, two.b);
        block(s, x, y, wide, 60.0, two.a);
        if wide >= EIGHTY {
            self.tiny(s, two.b, loud);
            self.so_far(s, two.a);
        }
    }

    /// What's on that: the name, and how loud it is.
    fn tiny(&self, s: &mut Stage, b: Rgb, loud: f32) {
        let (x, y) = MARK;
        let mut path = little().all.moved(&put(x + TEN, y + 20.0, 0.1, 0.0));
        for i in 0..(loud.clamp(0.0, 1.0) * 10.0 + 0.5) as usize {
            path = path.and(Path::rect(x + 65.0, y + 48.0 - i as f32 * 4.0, TEN, 2.0));
        }
        s.fill(&path, &Map::ID, b);
    }

    /// And under it, the interruptions.
    fn so_far(&self, s: &mut Stage, c: Rgb) {
        s.fill(&figures(&count(self.hands.knocks), (MARK.0 + TEN, MARK.1 + 70.0), TEN), &Map::ID, c);
    }

    /// Lines laid out by `how`, and set: one every four frames. They're laid out once, for as long as it's the same `of` that's asked for.
    fn lines(&mut self, s: &mut Stage, c: Rgb, t: f32, of: String, how: impl FnOnce() -> Vec<Line>) {
        if self.laid.0 != of || self.laid.1.is_empty() {
            self.laid = (of, how());
        }
        let shown = (t * 30.0 / 4.0).max(0.0) as usize + 1;
        let jog = self.jogged();
        for (text, (x, y), cap) in self.laid.1.iter().take(shown) {
            set(s, text, (x + jog, *y), *cap, c);
        }
    }
}

/// What's set in the margin at the foot: where it begins, beside its number, which is under the name's left edge; and how wide it may be, up to
/// the mark.
const BESIDE: f32 = 130.0;
const FOOT: f32 = 340.0;
/// How wide what's set on her last page may be, to the mark and no further.
const PAGE: f32 = 390.0;

/// How wide `text` is, its capitals one tall.
fn wide(text: &str) -> f32 {
    word(cast_for(text, &FACE), text, 0.0).wide
}

/// `text`, or as much of it as goes into `most` with capitals `cap` tall, and three dots.
fn short(text: &str, cap: f32, most: f32) -> String {
    if wide(text) * cap <= most {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().take(240).collect();
    let cut = |n: usize| chars[..n].iter().collect::<String>().trim_end().to_string() + "…";
    if wide(&cut(0)) * cap > most {
        return String::new();
    }
    // Halved, as each it's tried at is another word made: `fits` go in, `over` don't.
    let (mut fits, mut over) = (0usize, chars.len());
    while over - fits > 1 {
        let n = fits.midpoint(over);
        if wide(&cut(n)) * cap <= most {
            fits = n;
        } else {
            over = n;
        }
    }
    cut(fits)
}

/// `text` in lines as long as they'll go: her type's flush left, and doesn't care how it ends. What has no spaces to break at is broken where
/// it has to be.
fn broken(text: &str, cap: f32, most: f32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in text.split_whitespace().take(60) {
        match out.last_mut() {
            Some(last) if wide(&format!("{last} {w}")) * cap <= most => *last = format!("{last} {w}"),
            _ if wide(w) * cap <= most => out.push(w.to_string()),
            _ => {
                let mut line = String::new();
                for c in w.chars().take(240) {
                    if !line.is_empty() && wide(&format!("{line}{c}")) * cap > most {
                        out.push(std::mem::take(&mut line));
                    }
                    line.push(c);
                }
                out.push(line);
            }
        }
    }
    out
}

impl House for Korhalter {
    fn ident(&self, n: usize) -> Span {
        let covers = match n {
            0 => (27.0, 81.0),
            1 => (18.0, 42.0),
            2 => (16.0, 36.0),
            _ => (CUT, WHOLE + 8.0),
        };
        Span { before: CUT / 30.0, after: (LAST - CUT) / 30.0, covers: ((covers.0 - CUT) / 30.0 + 0.001, (covers.1 - CUT) / 30.0 - 0.001) }
    }

    fn lay(&mut self, s: &mut Stage, n: usize, t: f32, air: &Air) {
        self.hear(s.small(), air);
        let now = air.cue.t;
        let f = t * 30.0 + CUT;
        let began = now - f64::from(f) * FRAME;
        if !self.on.as_ref().is_some_and(|on| on.n == n && (on.began - began).abs() < 0.4) {
            let gone = f / 30.0 / air.beat.max(0.1);
            self.on = Some(On { n, began, frame: f, last: now, beat: (f64::from(air.cue.beat) + f64::from(air.cue.far - gone)).max(0.0) as u32, go: None, hit: None, table: Vec::new(), dark: 0.0, looks: 0, over: None });
        }
        if let Some(on) = &mut self.on {
            if on.frame < CUT && f >= CUT {
                self.videos += 1;
            }
            (on.frame, on.last) = (f, now);
        }
        if n > 1 && f >= CUT && self.printed == now && self.on.as_ref().is_some_and(|on| on.over.is_none()) {
            let dark = self.dark(s, name().all.moved(&name().home()).bounds());
            self.on.iter_mut().for_each(|on| (on.dark, on.looks) = (on.dark + dark, on.looks + 1));
        }
        let two = two(air);
        match n {
            0 => self.twice(s, f, two, air),
            1 => self.one_empty(s, f, two, air),
            2 => self.not_mine(s, f, two, air),
            _ => self.leading(s, f, two, air),
        }
        let leaves = if n == 0 { 87.0 } else { 84.0 };
        if f >= leaves && !s.small() {
            self.corner(s, two, EIGHTY, air.cue.loud);
            (self.placed, self.much) = (true, 0.0);
        }
    }

    fn treat(&mut self, s: &mut Stage, air: &Air) {
        self.hear(s.small(), air);
        let (now, two) = (air.cue.t, two(air));
        self.keep(s, now);
        let mut empty = two;
        if let Some(on) = &self.on {
            let f = ((now - on.began) / FRAME) as f32;
            // While an ident's still over it, it lies as a video begins: all out, and nobody's touched it.
            if (CUT..OVER).contains(&f) {
                self.hands.all_out();
            } else if f > LAST + 6.0 {
                self.on = None;
            }
        }
        if let Some(on) = self.on.as_ref().filter(|on| (0.0..0.2).contains(&(now - on.last))) {
            let f = ((now - on.began) / FRAME) as f32;
            // Under a page that's all there, there's nothing to print it for.
            let (from, to) = [(27.0, 81.0), (18.0, 84.0), (16.0, 84.0), (24.0, 84.0)][on.n.min(3)];
            if (from + 0.1..to - 0.1).contains(&f) {
                return;
            }
            // The name's left standing on the video in the color the empty places have: they take the other until it's gone.
            if (CUT..OVER).contains(&f) && on.n > 1 && on.over == Some(two.a) {
                empty = Two { a: two.b, b: two.a };
            }
        }
        self.print(s, two, empty, (air.bare.clamp(0.0, 1.0) * DOWN as f32 + 0.5) as usize, now);
    }

    fn credits(&mut self, s: &mut Stage, l: &Lines, t: f32, left: f32, air: &Air) {
        self.hear(s.small(), air);
        if left <= 0.0 {
            return;
        }
        let two = two(air);
        if l.closing {
            return self.closing(s, l, t, two, air);
        }
        // The margin's: which video this is since the TV came on, and beside it the song's name.
        let number = self.videos.max(1);
        self.lines(s, two.a, t, format!("{number}\n{}\n{}\n{}", l.title, l.artist, l.source), || {
            // The name's as big as the margin has room for: forty on a line, or twenty on up to three, or ten. How many lines it may have, what the
            // first stands on, how far under that the next is, and how far under the last who it's by is, and what it's from under that.
            let sizes = [(40.0, 1, 370.0, 0.0, 20.0), (20.0, 2, 350.0, 30.0, 20.0), (20.0, 3, 350.0, 24.0, 16.0), (TEN, 4, 340.0, 15.0, 20.0)];
            let lines = sizes.map(|size| (size, broken(l.title, size.0, FOOT)));
            let ((cap, most, y, every, under), title) = lines.iter().find(|((_, most, ..), title)| title.len() <= *most).unwrap_or(&lines[3]);
            // Its number's as tall, where there's room for that beside it.
            let tall = if number < 10 { cap.max(20.0) } else if number < 100 { 20.0 } else { TEN };
            let mut out: Vec<Line> = vec![(number.to_string(), (LEFT, f32::max(*y, 330.0 + tall)), tall)];
            // More of it than there's room for is cut short, on the last line there is.
            let on = |i: usize, line: &String| if i + 1 == *most && title.len() > *most { short(&title[i..].join(" "), *cap, FOOT) } else { line.clone() };
            out.extend(title.iter().take(*most).enumerate().map(|(i, line)| (on(i, line), (BESIDE, y + every * i as f32), *cap)));
            let last = y + every * (title.len().clamp(1, *most) - 1) as f32;
            out.push((short(l.artist, TEN, FOOT), (BESIDE, last + under), TEN));
            out.push((short(l.source, TEN, FOOT), (BESIDE, last + under * 2.0), TEN));
            out
        });
    }

    /// A footnote: its number on the video, up on the right, and the same number in the margin with what it says.
    fn fact(&mut self, s: &mut Stage, text: &str, t: f32, left: f32, air: &Air) {
        self.hear(s.small(), air);
        if left <= 0.0 {
            return;
        }
        let two = two(air);
        if air.cue.t - self.fact_at > 0.5 || air.cue.t < self.fact_at {
            self.facts += 1;
            // The first row where it's on nobody's face.
            let on_a_face = |row: usize| {
                let (x, y) = (540.0, row as f32 * EIGHTY + 60.0);
                air.heads.iter().any(|((hx, hy), across)| {
                    let (hx, hy, r) = (hx * 0.875, hy * 0.875 - trimmed(false), across * 0.875 / 2.0 + 30.0);
                    // Where the row's knocked out its face is in the margin, and it's back before anybody's read a line.
                    (hx - x).abs() < r && (hy - y).abs() < r
                })
            };
            self.beside = (0..SHOWN).find(|r| !on_a_face(*r)).unwrap_or(0);
        }
        self.fact_at = air.cue.t;
        let number = self.facts.max(1).to_string();
        let top = self.beside as f32 * EIGHTY + 40.0;
        block(s, 520.0, top, 40.0, 40.0, two.b);
        set(s, &number, (530.0, top + 30.0), 20.0, two.a);
        self.lines(s, two.a, t, format!("{number}\n{text}"), || {
            let says = broken(text, 20.0, FOOT);
            let (cap, first, every) = match says.len() {
                0..=3 => (20.0, 350.0, 30.0),
                4 => (20.0, 350.0, 25.0),
                _ => (TEN, 340.0, 16.0),
            };
            let says = if cap < 20.0 { broken(text, TEN, FOOT) } else { says };
            std::iter::once((number.clone(), (LEFT, 350.0), 20.0)).chain(says.into_iter().take(6).enumerate().map(|(i, line)| (line, (BESIDE, first + every * i as f32), cap))).collect()
        });
    }

    fn bug(&mut self, s: &mut Stage, much: f32, air: &Air) {
        self.hear(s.small(), air);
        if much < self.much {
            self.placed = false;
        }
        self.much = much;
        if much > 0.0 || self.placed {
            let wide = if self.placed { EIGHTY } else { (much.min(1.0) * 8.0).ceil() * TEN };
            self.corner(s, two(air), wide, air.cue.loud);
        }
    }

    /// She puts everything back, and waits a second to be sure. Then the page is finished.
    fn paused(&mut self, s: &mut Stage, text: &str, air: &Air) {
        self.hear(s.small(), air);
        let (now, two) = (air.cue.t, two(air));
        let on = match self.pause.take() {
            Some(p) if (0.0..2.5).contains(&(now - p.last)) => p,
            _ => Pause { began: now, last: now, tidy: None },
        };
        let on = Pause { last: now, tidy: on.tidy.or(self.hands.out.is_empty().then_some(now)), ..on };
        let frame = on.tidy.map_or(-1.0, |at| ((now - at.max(on.began)) * 30.0) as f32 - 30.0);
        self.pause = Some(on);
        let small = s.small();
        if frame < 0.0 {
            if !small {
                set(s, text, (LEFT, 350.0), 20.0, two.a);
            }
            return;
        }
        let rows = ((frame / 4.0) as usize + 1).min(DOWN);
        block(s, 0.0, 0.0, 640.0, rows as f32 * EIGHTY, two.a);
        if small {
            if rows == DOWN {
                s.fill(&little().all, &little().home(), two.b);
            }
            return;
        }
        set(s, text, (LEFT, 70.0), 20.0, two.b);
        if rows < DOWN {
            // What's in the margin's there until the page has come down over it.
            if rows as f32 * EIGHTY <= MARK.1 {
                set(s, text, (LEFT, 350.0), 20.0, two.a);
                self.corner(s, two, EIGHTY, 0.0);
            }
            return;
        }
        self.so_far(s, two.b);
        if frame >= 28.0 {
            let thanks = t::KORHALTER_THANKS.t();
            // As big as goes on two lines, and the last of them's on the line the name stands on.
            let (cap, lines) = [EIGHTY, 40.0].map(|cap| (cap, broken(thanks, cap, 490.0))).into_iter().find(|(cap, lines)| lines.len() < 3 || *cap < EIGHTY).unwrap_or_default();
            let n = lines.len().min(3);
            for (i, line) in lines.iter().take(n).enumerate() {
                set(s, line, (LEFT, LINE - (n - 1 - i) as f32 * cap * 1.25), cap, two.b);
            }
        }
    }

    fn mark(&self) -> Mark {
        Mark { ink: INK, paper: PAPER, cast: &FACE }
    }
}

// --- The end of a song ------------------------------------------------------------------------------------------------------------------------

impl Korhalter {
    /// The song's nearly over, and what's left of it's put in a corner of the page: her page with the video in it, half as big, rows and all. The
    /// rest of the paper's for who it was.
    fn closing(&mut self, s: &mut Stage, l: &Lines, t: f32, two: Two, air: &Air) {
        let (w, h) = (s.w, s.h);
        // Half as big: each pixel's the four it was. It's done down the picture, into what's been read already.
        let half = |a: [u8; 4], b: [u8; 4]| {
            let (a, b) = (u32::from_le_bytes(a), u32::from_le_bytes(b));
            ((a & b) + (((a ^ b) & 0xfefe_fefe) >> 1)).to_le_bytes()
        };
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for y in 0..h / 2 {
            self.line.clear();
            if let (Some(top), Some(low)) = (px.get(y * 2 * w..(y * 2 + 1) * w), px.get((y * 2 + 1) * w..(y * 2 + 2) * w)) {
                self.line.extend(top.as_chunks::<2>().0.iter().zip(low.as_chunks::<2>().0).map(|(t, l)| half(half(t[0], t[1]), half(l[0], l[1]))));
            }
            for (to, from) in px[y * w + w - w / 2..(y + 1) * w].iter_mut().zip(&self.line) {
                *to = *from;
            }
        }
        block(s, 0.0, 0.0, 320.0, 240.0, two.a);
        block(s, 0.0, 240.0, 640.0, 240.0, two.a);
        let c = two.b;
        // How often she's been interrupted in it, as it stands, and there's more to come.
        let so_far = count(self.hands.knocks.min(9999));
        for (i, two) in so_far.as_bytes().chunks(2).enumerate() {
            s.fill(&figures(&String::from_utf8_lossy(two), (LEFT, 130.0 + 90.0 * i as f32), EIGHTY), &Map::ID, c);
        }
        self.lines(s, c, t, format!("closing\n{}\n{}\n{}\n{}", l.title, l.artist, l.source, l.by), || {
            // Its name's as big as it goes: on one line at eighty, on two at forty, on up to four at twenty.
            let sizes = [(EIGHTY, 1), (40.0, 2), (20.0, 4)].map(|(cap, most)| (cap, most, broken(l.title, cap, PAGE)));
            let (cap, title) = sizes.into_iter().find(|(_, most, title)| title.len() <= *most).map_or_else(|| (TEN, vec![short(l.title, TEN, PAGE)]), |(cap, _, title)| (cap, title));
            let mut y = 240.0;
            let mut out: Vec<Line> = Vec::new();
            for line in title {
                y += TEN + cap;
                out.push((line, (LEFT, y), cap));
            }
            out.push((short(l.artist, 20.0, PAGE), (LEFT, (y + 40.0).min(390.0)), 20.0));
            out.push((short(l.source, TEN, PAGE), (LEFT, 410.0), TEN));
            out.push((short(l.by, TEN, PAGE), (LEFT, 430.0), TEN));
            out
        });
        self.tiny(s, c, air.cue.loud);
    }
}

// --- Twice: the 1's ten units tall, and twice that, and twice that ---------------------------------------------------------------------------

impl Korhalter {
    fn twice(&mut self, s: &mut Stage, f: f32, Two { a, b }: Two, air: &Air) {
        let name = named(s);
        const EACH: f32 = 3.0;
        let full = EACH * 9.0;
        // One play in twelve she goes a size too far, and has to say so.
        let slips = air.chance(23) < 1.0 / 12.0;
        let size = if f < full {
            // Each stands in the middle of the next one, so that all there have been are still there: a 1 in the stem of a 1, or a drop in a drop,
            // about the one place they've all got in common, which is on a crossing of the grid.
            let big = self::name();
            let (what, (mx, my)) = if air.chance(20) < 0.6 { (&big.one, (350.0, 80.0)) } else { (&big.drop, (70.0, 110.0)) };
            let at = (EIGHTY * (1.0 + (air.chance(21) * 7.0).floor().min(6.0)), EIGHTY * (1.0 + (air.chance(22) * 5.0).floor().min(4.0)));
            let last = (f.max(0.0) / EACH) as i32;
            for i in 0..=last {
                let i = last - i;
                let k = TEN * 2f32.powi(i) / 160.0;
                s.fill(what, &put(at.0 - mx * k, at.1 - my * k, k, 0.0), if i % 2 == 1 { a } else { b });
            }
            TEN * 2f32.powi(last)
        } else if f < 81.0 {
            s.ground(a);
            let since = f - full - 9.0;
            let step = (since / 3.0).floor();
            let cap = if since < 0.0 { 0.0 } else if slips && (4.0..7.0).contains(&step) { 80.0 } else { 1280.0 / 2f32.powi((step as i32).clamp(0, 3)) };
            if cap > 0.0 {
                s.fill(&name.all, &name.at(LEFT, LINE, cap * name.cap / 160.0), b);
            }
            let motto = f >= 65.0;
            if motto && !s.small() {
                set(s, t::MOTTO.t(), (LEFT, 430.0), 20.0, b);
            }
            if since < 0.0 { 5120.0 } else if motto { 20.0 } else { cap }
        } else {
            // The whole page, half as big, and half that, and half that: which is the mark, in the place it's got.
            // On a set, where there's no mark, it's off to the corner.
            let k = if f < 84.0 { 0.5 } else if f < 87.0 { 0.25 } else { return };
            let (right, foot) = if !s.small() { (MARK.0 + EIGHTY, MARK.1 + EIGHTY) } else if f < 84.0 { (640.0, 480.0) } else { (640.0, 440.0) };
            let m = put(right - 640.0 * k, foot - 480.0 * k, k, 0.0);
            s.fill(&Path::rect(0.0, 0.0, 640.0, 480.0), &m, a);
            s.fill(&name.all, &name.home().then(m), b);
            if !s.small() {
                s.fill(&word(&FACE, t::MOTTO.t(), 0.0).path().moved(&put(LEFT, 410.0, 20.0, 0.0)), &m, b);
            }
            return;
        };
        if !s.small() {
            // Once the page is finished, that's what there is for a kick to knock.
            let since = ((air.cue.t - self.kicked) * 30.0) as f32;
            let out = if f < 48.0 || f - since < 48.0 { 0.0 } else { away(since, 6.0) };
            // It's on a tab that comes up from the foot of the picture, far enough along to be in title safe wherever it's knocked to.
            block(s, 400.0 + out, 410.0, 60.0, 70.0, b);
            s.fill(&figures(&format!("{size:.0}"), (410.0 + out, 430.0), TEN), &Map::ID, a);
        }
    }
}

// --- One Empty: a puzzle with a piece left out ------------------------------------------------------------------------------------------------

/// How many moves it's from done when it comes.
const MOVES: usize = 8;

/// Where the empty place is before each move, the first of them before any, and last where it belongs, which is the bottom right corner. It's
/// walked there backwards, and never straight back; and it goes through the name, or nobody could say what was wrong.
fn walk(air: &Air) -> [usize; MOVES + 1] {
    let mut best = [47, 46, 45, 37, 29, 28, 20, 19, 27];
    for trial in 0..60u32 {
        let mut at = [47usize; MOVES + 1];
        let mut wrong = 0;
        for i in 1..=MOVES {
            let (x, y) = (at[i - 1] % ACROSS, at[i - 1] / ACROSS);
            let ways = [(x > 0, 1, 0), (x + 1 < ACROSS, 0, 1), (y > 0, ACROSS, 0), (y + 1 < DOWN, 0, ACROSS)];
            let ways: Vec<usize> = ways.into_iter().filter(|w| w.0).map(|(_, less, more)| at[i - 1] + more - less).filter(|to| i < 2 || at[i - 2] != *to).collect();
            at[i] = ways.get((air.chance(1000 + trial * 16 + i as u32) * ways.len() as f32) as usize).copied().unwrap_or(46);
            let (x, y) = (at[i] % ACROSS, at[i] / ACROSS);
            wrong += usize::from((1..=5).contains(&x) && (2..=4).contains(&y));
        }
        // Never the same place twice, and most of it in the name.
        if wrong >= 5 && (0..=MOVES).all(|i| !at[..i].contains(&at[i])) {
            best = at;
            break;
        }
    }
    best.reverse();
    best
}

impl Korhalter {
    fn one_empty(&mut self, s: &mut Stage, f: f32, Two { a, b }: Two, air: &Air) {
        let name = named(s);
        let small = s.small();
        // The last move's kept until there's a kick to make it on, eight frames at the most.
        let kicked = f - ((air.cue.t - self.kicked) * 30.0) as f32;
        if let Some(on) = &mut self.on {
            if f < 48.0 {
                on.go = None;
            } else if on.go.is_none() && (kicked >= 48.0 || f >= 56.0) {
                on.go = Some(f.min(56.0));
            }
        }
        let go = self.on.as_ref().and_then(|on| on.go).unwrap_or(f32::MAX);
        let holes = walk(air);
        // How many moves there have been, and how far into the next.
        let (done, far) = if f < 20.0 {
            (0, 0.0)
        } else if f < 48.0 {
            (((f - 20.0) / 4.0) as usize, ((f - 20.0) / 4.0).fract())
        } else if f < go {
            (MOVES - 1, 0.0)
        } else if f < go + 4.0 {
            (MOVES - 1, (f - go) / 4.0)
        } else {
            (MOVES, 0.0)
        };
        // Which piece is in each place: what it is with every move made, and those still to come undone again.
        let mut on: [usize; ACROSS * DOWN] = std::array::from_fn(|i| i);
        for i in (done..MOVES).rev() {
            on.swap(holes[i], holes[i + 1]);
        }
        // One play in twelve there are two the wrong way round, that no number of moves will ever put right. Nobody says so.
        let label = |piece: usize| if air.chance(33) < 1.0 / 12.0 && (45..47).contains(&piece) { 91 - piece } else { piece } + 1;
        let hole = holes[done.min(MOVES)];
        let coming = far > 0.0 && done < MOVES;
        let place = |i: usize| ((i % ACROSS) as f32 * EIGHTY, (i / ACROSS) as f32 * EIGHTY);
        let left_first = air.chance(31) < 0.5;
        let row_at = |r: usize| {
            let r = r as f32;
            let come = ((f - 2.0 * r) * EIGHTY).clamp(0.0, 640.0) - 640.0;
            let gone = ((f - 84.0 - 2.0 * r) * EIGHTY).clamp(0.0, 640.0);
            if f < 40.0 { if left_first { come } else { -come } } else { gone }
        };
        // What's between them, and behind the empty one: her other color, and then the next video, going about in it.
        for r in 0..DOWN {
            block(s, row_at(r), r as f32 * EIGHTY, 640.0, EIGHTY, b);
        }
        if (42.0..84.0).contains(&f) && self.printed == air.cue.t {
            let from = place(hole);
            self.show(s, from.0, from.1, EIGHTY, EIGHTY);
            if coming {
                let from = place(holes[done + 1]);
                self.show(s, from.0, from.1, EIGHTY, EIGHTY);
            }
        }
        let seam = if small { 0.0 } else { 1.0 };
        let Some(kept) = &mut self.on else { return };
        if kept.table.is_empty() {
            // What's on each piece: its share of the name, and its number, cut out of the name where it's on it.
            let all = name.all.moved(&name.home());
            kept.table = (0..holes[MOVES])
                .map(|piece| {
                    let (u, v) = place(piece);
                    let part = cut(&all, [u, v, u + EIGHTY - seam, v + EIGHTY - seam]).moved(&Map::shift(-u, -v));
                    if small {
                        return part;
                    }
                    let number = word(&FACE, &label(piece).to_string(), 0.0).path().moved(&put(TEN, TEN, TEN, 0.0));
                    part.and(if holds(&all, (u + 14.0, v + 15.0)) { turned_round(&number) } else { number })
                })
                .collect();
        }
        let (mut pieces, mut ink) = (Path::default(), Path::default());
        for (i, piece) in on.into_iter().enumerate() {
            if i == hole {
                continue;
            }
            let (mut x, mut y) = place(i);
            if coming && i == holes[done + 1] {
                let to = place(hole);
                (x, y) = (x + (to.0 - x) * far, y + (to.1 - y) * far);
            }
            x += row_at(i / ACROSS);
            if x <= -EIGHTY || x >= 640.0 {
                continue;
            }
            pieces = pieces.and(Path::rect(x, y, EIGHTY - seam, EIGHTY - seam));
            if let Some(on_it) = kept.table.get(piece) {
                ink = ink.and(on_it.moved(&Map::shift(x, y)));
            }
        }
        s.fill(&pieces, &Map::ID, a);
        s.fill(&ink, &Map::ID, b);
    }
}

// --- Not Mine: something falls on a finished page ---------------------------------------------------------------------------------------------

/// How many times there are to a line of the timetable, how many lines there are of it, and how many of those are on the first row of places.
const TIMES: u32 = 6;
const DUE: u32 = 5;
const FIRST: u32 = 2;

/// Places on the page that the name's nowhere near.
const SPARE: [(usize, usize); 11] = [(3, 0), (6, 1), (1, 0), (5, 0), (7, 1), (2, 0), (0, 1), (6, 0), (4, 0), (0, 0), (7, 0)];

impl Korhalter {
    fn not_mine(&mut self, s: &mut Stage, f: f32, Two { a, b }: Two, air: &Air) {
        let name = named(s);
        let small = s.small();
        let home = name.home();
        if f >= 84.0 {
            // She's put the video where it goes. The name's hers to take away.
            if f < OVER {
                let (over, foot) = (self.over(b), rows(small) as f32 * EIGHTY);
                // Where it's down in the margin, it's in the margin's other color.
                s.each(&name.all, &home, How::Over, |_, y| (if y < foot { over } else { a }, 1.0));
            }
            return;
        }
        // The next video's there to be seen from the thirty-sixth.
        let seen = f >= 36.0 && self.printed == air.cue.t;
        if seen && f >= 48.0 {
            self.show(s, 0.0, 0.0, 640.0, 480.0);
        }
        // Where the drop's going to land, and what goes after it, and in what order.
        let lands = if air.chance(41) < 0.6 { 5usize } else { 4 };
        let way = (air.chance(42) * 3.0) as u32;
        // One play in twelve it's only the one that goes, and she gets it back. It's the one time she wins.
        let wins = air.chance(45) < 1.0 / 12.0;
        let goes = |x: usize, y: usize| -> f32 {
            let (dx, dy) = (x.abs_diff(1) as f32, y.abs_diff(lands) as f32);
            if wins && dx + dy > 0.0 {
                return f32::MAX;
            }
            48.0 + 3.0
                * match way {
                    0 => dx.max(dy),
                    1 => dy + if dx > 0.0 { 1.0 } else { 0.0 },
                    _ => dx + if dy > 0.0 { 1.0 } else { 0.0 },
                }
        };
        // What she saves, one at a time, slid in from beside it at her own pace: a piece of the timetable, clear of the name. It lasts six frames,
        // and for a third there isn't the time.
        let first = (air.chance(50) * SPARE.len() as f32) as usize;
        let saves: [Option<((usize, usize), f32)>; 3] = std::array::from_fn(|i| {
            if wins {
                return (i == 0).then_some(((1, lands), 56.0));
            }
            let from = 62.0 + 8.0 * i as f32;
            let place = SPARE.iter().cycle().skip(first + i * 4).take(SPARE.len()).find(|p| (small || (1..=TIMES as usize).contains(&p.0)) && goes(p.0, p.1) <= from);
            place.filter(|_| i < 2 || air.chance(43) < 0.5).map(|p| (*p, from))
        });
        // The page comes down, or in from a side, and stops.
        let short = (480.0 - f * 30.0).max(0.0);
        let come = match (air.chance(44) * 3.0) as u32 {
            0 => (0.0, -short),
            1 => (-short * 640.0 / 480.0, 0.0),
            _ => (short * 640.0 / 480.0, 0.0),
        };
        let mut page = Path::default();
        let mut there: Vec<(usize, P)> = Vec::new();
        for y in 0..DOWN {
            for x in 0..ACROSS {
                let (u, v) = (x as f32 * EIGHTY, y as f32 * EIGHTY);
                let mut at = (f < goes(x, y)).then_some((0.0, 0.0));
                for (_, from) in saves.iter().flatten().filter(|(place, _)| *place == (x, y)) {
                    if f >= *from && (wins || f < from + 14.0) {
                        at = Some(((EIGHTY - (f - from) * TEN).max(0.0), 0.0));
                    }
                }
                if let Some(at) = at {
                    let at = (at.0 + come.0, at.1 + come.1);
                    page = page.and(Path::rect(u + at.0, v + at.1, EIGHTY, EIGHTY));
                    there.push((y * ACROSS + x, at));
                }
            }
        }
        if there.len() == ACROSS * DOWN && there.iter().all(|(_, at)| *at == come) {
            page = Path::rect(come.0, come.1, 640.0, 480.0);
        }
        s.fill(&page, &Map::ID, a);
        if !small && let Some(on) = &mut self.on {
            // A timetable: when the next thirty kicks are due, six to a line, in the places that are all in title safe. The one that's due now is
            // marked.
            let first = on.beat / TIMES * TIMES;
            let due = |i: u32| {
                let tenths = (f64::from(first.saturating_add(i)) * f64::from(air.beat) * 10.0 + 0.5) as u64;
                format!("{}:{:02}.{}", tenths / 600 % 60, tenths / 10 % 60, tenths % 10)
            };
            let place = |i: u32| ((i % TIMES + 1) as f32 * EIGHTY + TEN, (i / TIMES) as f32 * 20.0 + 50.0);
            let cell = |i: u32| if i / TIMES < FIRST { 0 } else { ACROSS } + (i % TIMES + 1) as usize;
            if on.table.is_empty() {
                on.table = vec![Path::default(); ACROSS * 2];
                for i in 0..TIMES * DUE {
                    let (x, y) = place(i);
                    on.table[cell(i)].runs.extend(figures(&due(i), (x, y + TEN), TEN).runs);
                }
            }
            let mut ink = Path::default();
            for &(i, at) in &there {
                if let Some(times) = on.table.get(i) {
                    ink = ink.and(times.moved(&Map::shift(at.0, at.1)));
                }
            }
            s.fill(&ink, &Map::ID, b);
            let now = air.cue.beat.wrapping_sub(first);
            if now < TIMES * DUE
                && let Some(&(_, at)) = there.iter().find(|(i, _)| *i == cell(now))
            {
                let (x, y) = place(now);
                block(s, x - 5.0 + at.0, y - 5.0 + at.1, 60.0, 20.0, b);
                s.fill(&figures(&due(now), (x + at.0, y + TEN + at.1), TEN), &Map::ID, a);
            }
        }
        // The name never moves, whatever's under it goes. Where that's gone, it's printed to be read on what's there instead.
        let over = if f >= 48.0 && seen { self.over(b) } else { b };
        if over == b {
            s.fill(&name.all, &home.then(Map::shift(come.0, come.1)), b);
        } else {
            let place = |x: f32, y: f32| (y / EIGHTY) as usize * ACROSS + (x / EIGHTY) as usize;
            let mut lies = [false; ACROSS * DOWN];
            for &(i, _) in there.iter().filter(|(_, at)| *at == (0.0, 0.0)) {
                lies[i] = true;
            }
            // What she's sliding back is only ever short of its place from the right.
            let slides: Vec<(usize, f32)> = there.iter().filter(|(_, at)| at.0 > 0.0).map(|&(i, at)| (i, at.0)).collect();
            let on_page = |x: f32, y: f32| lies.get(place(x, y)).is_some_and(|l| *l) || slides.iter().any(|&(i, far)| x >= far && place(x - far, y) == i);
            s.each(&name.all, &home, How::Over, |x, y| (if on_page(x, y) { b } else { over }, 1.0));
        }
        if (36.0..51.0).contains(&f) {
            // The drop's a hole in all of it, and it's the one thing here that falls.
            let low = lands as f32 * EIGHTY;
            let k = ((f - 40.0) / 8.0).clamp(0.0, 1.0);
            let drop = name.drop.moved(&home);
            let foot = drop.bounds()[3];
            let at = Map::shift(0.0, (low - foot) * k * k);
            if f >= 40.0 {
                s.fill(&name.drop, &home, a);
            }
            if f < 48.0 && seen {
                // The whole of the video's in it, eight times smaller, as in any drop: each place the middle of sixteen of the video's.
                let (wide, k, came) = (s.w, s.k, std::mem::take(&mut self.came));
                let [l, t, r, low] = drop.moved(&at).bounds();
                let (mx, my) = ((l + r) / 2.0, (t + low) / 2.0);
                s.each(&drop, &at, How::Over, |x, y| {
                    let (u, v) = (320.0 + (x - mx) * 8.0, 240.0 + (y - my) * 8.0);
                    let sum = (0..16).fold([0u32; 3], |sum, i| {
                        let (u, v) = (u + (i % 4) as f32 * 2.0 - 3.0, v + (i / 4) as f32 * 2.0 - 3.0);
                        let p = came.get((v.max(0.0) * k) as usize * wide + ((u.max(0.0) * k) as usize).min(wide - 1)).copied().unwrap_or_default();
                        [sum[0] + u32::from(p[2]), sum[1] + u32::from(p[1]), sum[2] + u32::from(p[0])]
                    });
                    (sum.map(|v| (v / 16) as u8), 1.0)
                });
                self.came = came;
            }
        }
    }
}

// --- Leading: rules, closer and closer, until there's nothing between them ----------------------------------------------------------------------

/// The frame by which the name's been combed straight.
const WHOLE: f32 = 41.0;

impl Korhalter {
    fn leading(&mut self, s: &mut Stage, f: f32, two: Two, air: &Air) {
        let Two { a, b } = two;
        let name = named(s);
        let small = s.small();
        let home = name.home();
        if f < 84.0 {
            // A rule every eighty, then between those, and between those; then every one of them two units thicker, every two frames.
            let every = if f < 4.0 { 80.0 } else if f < 8.0 { 40.0 } else if f < 12.0 { 20.0 } else { TEN };
            let thick = if f < 14.0 { 2.0 } else { (2.0 + 2.0 * (1.0 + ((f - 14.0) / 2.0).floor())).min(TEN) };
            let thick = if small { TEN } else { thick };
            // Just as they close, a kick takes a row of them with it, clear of where the name's going to be, and there's what they were closing on, in
            // color. She's got it back before the cut. In a song that has kicks it's waited for for six frames; in silence nothing's knocked.
            let kicked = f - ((air.cue.t - self.kicked) * 30.0) as f32;
            if let Some(on) = &mut self.on {
                if f < 12.0 {
                    on.go = None;
                } else if on.go.is_none() && (kicked >= 12.0 || (f >= 18.0 && kicked > -30.0)) {
                    on.go = Some(f.min(18.0));
                }
            }
            let out = self.on.as_ref().and_then(|on| on.go).map_or(0.0, |go| away(f - go, 6.0));
            if f >= CUT {
                s.ground(a);
            } else {
                let row = [0usize, 1, 5][((air.chance(71) * 3.0) as usize).min(2)];
                if out > 0.0 {
                    self.torn(s, row, out, two, self.hands.knocks, air.cue.t);
                }
                let mut rules = Path::default();
                for i in 0..(480.0 / every) as usize {
                    let y = i as f32 * every;
                    if out == 0.0 || (y / EIGHTY) as usize != row {
                        rules = rules.and(Path::rect(0.0, y, 640.0, thick));
                    }
                }
                s.fill(&rules, &Map::ID, a);
            }
            if f < 24.0 {
                return;
            }
            // One play in twelve there's a slice she missed. She comes back for it, and by then it's time to go.
            let missed = air.chance(74) < 1.0 / 12.0;
            if f < WHOLE || missed {
                return self.slices(s, f, missed, air, b);
            }
            // It's finished, and it's been seen to be: the next kick knocks a row out of the middle of it.
            // The later that is, the sooner she's at it: it's back before the page goes.
            let row = 2 + usize::from(air.chance(75) < 0.5);
            let top = row as f32 * EIGHTY;
            if f < WHOLE + 10.0 {
                self.on.iter_mut().for_each(|on| on.hit = None);
            } else if self.printed == air.cue.t && (WHOLE + 10.0..73.0).contains(&kicked) && self.on.as_ref().is_some_and(|on| on.hit.is_none()) {
                self.hands.knocks += 1;
                let c = reads(self.dark(s, [160.0, top, 520.0, top + EIGHTY]), b);
                self.on.iter_mut().for_each(|on| on.hit = Some((kicked, self.hands.knocks, c)));
            }
            if f >= 80.0 && self.printed == air.cue.t {
                // It has to be known what the name's left in before the page goes, for the places beside it to be the other color.
                self.over(b);
            }
            let all = name.all.moved(&home);
            let Some((out, number, c)) = self.on.as_ref().and_then(|on| on.hit).map(|(when, number, c)| (away(f - when, 6f32.min(76.0 - when)), number, c)).filter(|(out, ..)| *out > 0.0) else {
                s.fill(&all, &Map::ID, b);
                return;
            };
            self.torn(s, row, out, two, number, air.cue.t);
            s.fill(&cut(&all, [0.0, 0.0, 640.0, top]).and(cut(&all, [0.0, top + EIGHTY, 640.0, 480.0])), &Map::ID, b);
            s.fill(&cut(&all, [0.0, top, 640.0, top + EIGHTY]), &Map::shift(out, 0.0), if out > EIGHTY / 2.0 { c } else { b });
            return;
        }
        if f < OVER {
            // The page thins away again, and the name's left on what comes next.
            let thick = if small { 0.0 } else { (TEN - 2.0 * (1.0 + ((f - 84.0) / 1.5).floor())).max(0.0) };
            if thick > 0.0 {
                let mut rules = Path::default();
                for i in 0..48 {
                    rules = rules.and(Path::rect(0.0, i as f32 * TEN, 640.0, thick));
                }
                s.fill(&rules, &Map::ID, a);
            }
            let (over, foot) = (self.over(b), rows(small) as f32 * EIGHTY);
            s.each(&name.all, &home, How::Over, |_, y| (if y.rem_euclid(TEN) < thick { b } else if y < foot { over } else { a }, 1.0));
        }
    }

    /// The name in slices ten units tall, each somewhere else, and combed straight: from an end or from the middle.
    /// If she's `missed` one it's ten units out until it's nearly too late.
    fn slices(&self, s: &mut Stage, f: f32, missed: bool, air: &Air, c: Rgb) {
        let name = named(s);
        let all = name.all.moved(&name.home());
        let [_, top, _, low] = all.bounds();
        let n = ((low - top) / TEN).round() as usize;
        // How they're out of order: a staircase, a wedge, in halves or anyhow. And where she starts.
        let how = (air.chance(72) * 4.0) as u32;
        let comb = (air.chance(73) * 3.0) as u32;
        let mut out = Path::default();
        for i in 0..n {
            let k = i as f32 / (n - 1).max(1) as f32;
            let far = match how {
                0 => k * 200.0,
                1 => 200.0 - (k * 2.0 - 1.0).abs() * 200.0,
                2 => if k < 0.5 { 160.0 } else { -80.0 },
                _ => (air.chance(200 + i as u32) * 28.0).floor() * TEN - 80.0,
            };
            let far = (far / TEN).round() * TEN;
            let turn = match comb {
                0 => i,
                1 => n - 1 - i,
                _ => i.abs_diff(n / 2) * 2,
            } as f32 * 0.6;
            let k = ((f - 26.0 - turn) / 2.0).clamp(0.0, 1.0);
            let far = if missed && i == n * 2 / 3 && f >= 26.0 + turn { if f < 66.0 { TEN.max(far * (1.0 - k)) } else { 0.0 } } else { far * (1.0 - k) };
            let y = top + i as f32 * TEN;
            out = out.and(cut(&all, [-1000.0, y, 2000.0, y + TEN]).moved(&Map::shift(far, 0.0)));
        }
        s.fill(&out, &Map::ID, c);
    }
}
