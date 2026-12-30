//! Halftime: at exactly half of a song's length, a marching band of a hundred and twenty brings a field on, says so, and takes it off again.
//!
//! Seen straight down from an airship late in the afternoon, in long shadows. It's written the way a drill is, in counts, and who's where on
//! each of them:
//!
//! - eight counts, the middle of the song in the middle of them. A count's a beat, or two where they're quick, or half of one where they're slow;
//! - nobody goes anywhere but by a step, and steps come down on a beat or halfway to the next. A foot that's down stays where it is until it's lifted;
//! - a field's stripes are light and dark because the mower goes up one and down the next, so that's how they come on: ten of them, twelve people to a
//!   stripe, the light ones one way and the dark ones the other, through each other. They go off as they were going;
//! - the name of the channel, then the score, which is what's been played and what's left. It's always a draw. Horns are the figures, and drums
//!   the line under them;
//! - the tuba's late: his stripe's the last one on, he's the last into the score, and his stripe's the last one off.
//!
//! The field's in its own units, which are a set's picture's; for the channel's own the airship's a little higher (`HIGHER`), so that what's
//! written on it is in title safe. `Aloft` is how it's seen from there. What's taller leans further out from under it, as it does from straight
//! above.
//!
//! A hundred and twenty people of a dozen parts each are too many shapes to fill, so what's the same about all of them (a coat, a plume, a shadow) is
//! cut out once (`Cuts`) and put down where it's needed, and the rest of them is short lines, drawn straight onto the picture (`Pen`).

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::super::house::Span;
use super::super::live::Camera;
use super::super::look::{WIDE, fitted};
use super::super::show::{News, Show};
use crate::feed::fonts::{CONDENSED, Cast, Cut as Face, NORMAL};
use crate::feed::motion::ease::{chance, hop, lerp, smooth, span};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::sheet::Sheet;
use crate::feed::motion::{How, Paint, Stage, faint, light};
use crate::feed::pic::{Rect, Rgb};
use crate::feed::safe;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;

// The turf where the mower went up the field and where it came down it, and what's painted on it.
const LIGHT: Rgb = [0x6c, 0xb5, 0x4a];
const DARK: Rgb = [0x3f, 0x90, 0x3f];
const CHALK: Rgb = [255, 252, 236];
const SHADE: Rgb = [12, 44, 50];
const SOIL: Rgb = [92, 58, 36];
const DEEP: Rgb = [52, 32, 24];
// Everything they wear and carry, each as it is out of the sun and in it.
const NAVY: [Rgb; 2] = [[16, 14, 34], [66, 62, 112]];
const WHITE: [Rgb; 2] = [[186, 184, 212], [255, 253, 244]];
const CRIMSON: [Rgb; 2] = [[104, 8, 32], [222, 36, 52]];
const BRASS: [Rgb; 2] = [[172, 104, 18], [255, 228, 118]];
const SKIN: [Rgb; 2] = [[206, 192, 168], [246, 238, 216]];
const BLACK: [Rgb; 2] = [[14, 12, 20], [96, 92, 104]];
/// Brass that's flat, and what's either side of it on something as big as a tuba.
const TUBA: Rgb = [0xe0, 0xa4, 0x30];
const BRONZE: Rgb = [112, 66, 14];
const GOLD: Rgb = [255, 232, 150];

/// What's painted on a field.
static PAINTED: Cast = Cast { role: "halftime's field", cuts: &[Face::new("Impact", 400, CONDENSED), Face::new("Impact", 400, NORMAL), Face::new("Arial", 900, NORMAL), Face::new("Arial", 700, NORMAL)], track: 0.0 };

/// How many stripes the picture has across it, how wide one is, and how many come on with it. There's one more at each side, for when the
/// airship leans, with nobody on it: so somebody on the first of the picture's own is on the second of the field's.
const FILES: usize = 10;
const STRIPE: f32 = 64.0;
const RANKS: usize = 12;
const BAND: usize = FILES * RANKS;
const STRIPES: usize = FILES + 2;
/// Where whatever's to be read is, on the channel's own picture; and how big a unit of the field is there, from as high as the airship is, at the
/// middle of the song or thereabouts.
const SAFE: Rect = safe::title(640, 480);
const HIGHER: f32 = 0.90;
/// The field there is: past the picture on every side.
const FIELD: [f32; 4] = [-STRIPE, -60.0, STRIPE * STRIPES as f32, 660.0];

/// The counts: when all the stripes are on but his, and his; when they're the name, and the score; when the tuba sees it, when he runs and when
/// he's there; and when the stripes go.
const SLAM: f32 = -2.5;
const SHUT: f32 = -2.0;
const NAMED: f32 = -1.0;
const SCORED: f32 = 1.0;
const SEES: f32 = 1.3;
const RUNS: f32 = 1.5;
const LATE: f32 = 2.25;
const LEAVES: f32 = 2.75;

pub(in super::super) struct Halftime {
    small: bool,
    /// The field, and what's painted on it.
    field: Option<(&'static str, Field)>,
    /// Who goes where, and the score they're for, in seconds.
    drill: Option<((u32, bool), Drill)>,
    /// What everybody's put together from; none on a set, where they're pixels.
    cuts: Cuts,
    /// The last picture's time, and how far the counts were from it.
    step: Option<(f32, f32)>,
}

pub(in super::super) fn new(small: bool) -> Halftime {
    Halftime { small, field: None, drill: None, cuts: Cuts::default(), step: None }
}

/// How long a count is, in seconds, and how many of them go to a beat.
fn count(beat: f32) -> (f32, f32) {
    let mut long = if beat.is_finite() { beat.clamp(0.1, 6.0) } else { 0.5 };
    let mut each = 1.0;
    while long < 0.36 {
        (long, each) = (long * 2.0, each / 2.0);
    }
    while long > 0.9 {
        (long, each) = (long / 2.0, each * 2.0);
    }
    (long, each)
}

impl Show for Halftime {
    fn can(&self, news: &News) -> bool {
        // They're nothing without a beat to step on, and the score has room for less than an hour each.
        news.tempo.is_some() && news.long.is_some_and(|l| (40.0..7200.0).contains(&l))
    }

    fn span(&self, news: &News) -> Span {
        let (long, _) = count(news.beat);
        // The counts go by the song's beats, so the first of them can be a little after or before where these are.
        Span { before: (4.0 * long).min(3.2), after: (4.0 * long).min(3.6), covers: (-1.65 * long, 2.0 * long) }
    }

    fn draw(&mut self, s: &mut Stage, _: &mut Camera, t: f32, news: &News) {
        let (long, each) = count(news.beat);
        let span = self.span(news);
        // How many sixtieths of a second it is since the last picture.
        let since = self.step.map_or(1.0, |(at, _)| ((t - at) * 60.0).round().clamp(1.0, 3.0)) as usize;
        let off = self.kept(t, long, each, news);
        let half = (news.long.unwrap_or(0.0) / 2.0).clamp(0.0, 3599.0) as u32;
        // Which end the mower started from.
        let mown = news.chance(1202) < 0.5;
        if self.drill.as_ref().is_none_or(|d| d.0 != (half, mown)) {
            self.drill = Some(((half, mown), Drill::new(half, mown, self.small)));
        }
        let word = if self.small { "" } else { t::HALFTIME.t() };
        let fresh = self.field.as_ref().is_none_or(|f| f.0 != word || f.1.k != s.k);
        if fresh {
            self.field = Some((word, Field::new(word, s.k)));
        }
        // Both are made a little at a picture while there's nearly nothing of them to see, and whatever's wanting once there is.
        let (rows, work) = if t > -3.2 * long { (usize::MAX, usize::MAX) } else if fresh { (30, 0) } else { (100 * since, 4 * since) };
        if let Some((_, field)) = &mut self.field {
            field.grow(rows);
        }
        if !self.small {
            self.cuts.more(s.k, work);
        }
        let (Some((_, drill)), Some((_, field))) = (&self.drill, &self.field) else { return };
        // Where a count's two beats, there's a step on each of them; and wherever they're off to another place, there are two to a count.
        let steps = (1.0 / each).max(1.0);
        let band = Tread(vec![(-12.0, steps), (SHUT, 2.0), (NAMED, steps), (0.0, 2.0), (SCORED, steps)]);
        let his = Tread(vec![(-12.0, steps), (SHUT, 2.0), (NAMED, steps), (0.0, 2.0), (RUNS, 8.0), (LATE, 4.0 / 3.0), (LATE + 0.75, steps)]);
        let show = Now { small: self.small, long, band, his, off, from: -span.before / long + off, to: span.after / long + off, seed: news.seed, mown, late: (drill.tuba.file, under(drill.tuba.dot)), dot: drill.tuba.dot };
        show.draw(s, drill, field, &mut self.cuts, t);
    }
}

impl Halftime {
    /// How far on the counts are from where the clock alone would have them, so that each falls on a beat: a third of one behind at the most,
    /// and not two thirds ahead. As the song's beat's found to be a little off, they come round to it over a few pictures.
    fn kept(&mut self, t: f32, long: f32, each: f32, news: &News) -> f32 {
        let grid = f64::from(each.min(1.0));
        let base = (f64::from(news.cue.beat) + f64::from(news.cue.far)) * f64::from(each) - f64::from(t / long);
        let last = self.step.filter(|(at, _)| (0.0..0.3).contains(&(t - at)));
        let off = match last {
            Some((at, was)) => {
                let to = base + ((f64::from(was) - base) / grid).round() * grid;
                let most = (t - at) * 2.0;
                was + (to as f32 - was).clamp(-most, most)
            }
            None => (base + ((-0.3 * grid - base) / grid).ceil() * grid) as f32,
        };
        self.step = Some((t, off));
        off
    }
}

// --- The drill -------------------------------------------------------------------------------------------------------------------------------

/// What one of them has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Has {
    Trumpet,
    Trombone,
    Clarinet,
    Snare,
    Bass,
    Cymbals,
    Tuba,
}

#[derive(Clone, Copy, Debug)]
struct Marcher {
    has: Has,
    /// Which stripe brings them; where they are on it once it's there; in the name; and in the score.
    file: usize,
    from: P,
    name: P,
    score: P,
}

struct Drill {
    /// All of them but the tuba.
    band: Vec<Marcher>,
    tuba: Tuba,
}

/// He's the drop in the "p", on the middle of the song. Then everybody goes to the score, and he takes his steps up the field, in time and by
/// himself; and there's a dot missing.
struct Tuba {
    from: P,
    file: usize,
    drop: P,
    wrong: P,
    dot: P,
}

/// Whether a stripe's a light one: the picture's own are 0 to 9.
fn pale(file: usize) -> bool {
    file.is_multiple_of(2)
}

/// Which way a stripe goes, down the picture or up it: the light ones all go one way and the dark ones the other.
fn way(file: usize, mown: bool) -> f32 {
    if pale(file) == mown { -1.0 } else { 1.0 }
}

/// The stripe a place is on.
fn under(at: P) -> usize {
    ((at.0 / STRIPE).floor().max(0.0) as usize).min(FILES - 1)
}

/// The figures, four across and seven down, and a "1" that's two.
const FIGURES: [&str; 10] = [
    " ## #  ##  ##  ##  ##  # ## ",
    " ### # # # # #",
    " ## #  #   #  #  #  #   ####",
    " ## #  #   # ##    ##  # ## ",
    "#  ##  ##  #####   #   #   #",
    "#####   ###    #   #   #### ",
    " ## #   ### #  ##  ##  # ## ",
    "####   #   #  #   #  #   #  ",
    " ## #  ##  # ## #  ##  # ## ",
    " ## #  ##  # ###   #   # ## ",
];
const DOWN: usize = 7;

impl Drill {
    fn new(half: u32, mown: bool, small: bool) -> Drill {
        // On a set there's nothing painted over them, so they've the middle of it to themselves; and they're a pixel each, so that's where they stand.
        let (top, cap, tall) = if small { (75.0, 200.0, 1.2) } else { (149.0, 207.0, 1.0) };
        let on = |p: P| if small { ((p.0 / 10.0).floor() * 10.0 + 5.0, (p.1 / 10.0).floor() * 10.0 + 5.0) } else { p };
        // The name: rows and columns down its strokes, and two arcs round its drop.
        let left = 320.0 - WIDE * cap / 2.0;
        let mut name: Vec<P> = Vec::with_capacity(BAND);
        let row = |i: usize| 0.06 + i as f32 * 0.88 / 7.0;
        for i in 0..8 {
            name.extend([0.91, 1.01, 1.11, 1.40, 1.50, 1.60, 1.97, 2.07, 2.17].map(|x| (x, row(i))));
        }
        name.extend([(1.207, row(3)), (1.303, row(3)), (1.207, row(4)), (1.303, row(4)), (1.87, row(1)), (1.79, row(2) - 0.01)]);
        for i in 2..11 {
            name.extend([0.05, 0.15, 0.25].map(|x| (x, row(i))));
        }
        let round = |r: f32, a: f32| (0.41 + a.cos() * r, 0.62 + a.sin() * r);
        name.extend((0..10).map(|i| round(0.335, (i as f32 - 4.5) * 0.4)));
        name.extend((0..4).map(|i| round(0.23, (i as f32 - 1.5) * 0.4)));
        name.iter_mut().for_each(|p| *p = on((left + p.0 * cap, top + p.1 * cap * tall)));

        // The score: who's in the two halves of it, who's in the dash, and a line under it of all who are left.
        let text = format!("{}:{:02}", half / 60, half % 60);
        let figure = |c: char| c.to_digit(10).map(|d| FIGURES[d as usize]);
        // How far across each letter is, and with the room after it, in places: more of that round the colon.
        let columns = |c: char| figure(c).map_or(0.0, |f| (f.len() / DOWN - 1) as f32);
        let gap = |c: char, next: char| match (small, c == ':' || next == ':') {
            (true, colon) => if colon { 3.0 } else { 2.0 },
            (false, colon) => if colon { 2.5 } else { 2.1 },
        };
        let steps: Vec<(char, f32)> = text.chars().zip(text.chars().skip(1).map(Some).chain([None])).map(|(c, next)| (c, columns(c) + next.map_or(0.0, |n| gap(c, n)))).collect();
        let wide: f32 = steps.iter().map(|s| s.1).sum();
        let dash = if small { (2.0, 2.0) } else { (1.9, 2.5) };
        let all = wide * 2.0 + dash.0 + dash.1 * 2.0;
        let spare = BAND - 1 - (text.chars().map(|c| figure(c).map_or(2, |f| f.bytes().filter(|b| *b == b'#').count())).sum::<usize>() * 2 - 1 + 3).min(BAND - 1);
        // How wide all of it can be.
        let most = if small { 556.0 } else { SAFE.w as f32 };
        let rows = if spare as f32 * 13.4 > most { 2 } else { 1 };
        let (score_top, down) = if small { (180.0, 20.0) } else if rows == 2 { (247.0, 20.0) } else { (267.0, 21.0) };
        let across = if small { 10.0 } else { (most / all).min(16.6) };
        let mut score: Vec<P> = Vec::with_capacity(BAND);
        let mut dot = (320.0, 240.0);
        for side in 0..2 {
            let mut x = 320.0 - all * across / 2.0 + if side == 0 { 0.0 } else { (all - wide) * across };
            for (c, step) in &steps {
                let at = |i: usize, y: usize| on((x + i as f32 * across, score_top + y as f32 * down));
                if let Some(f) = figure(*c) {
                    let n = f.len() / DOWN;
                    score.extend(f.bytes().enumerate().filter(|(_, b)| *b == b'#').map(|(i, _)| at(i % n, i / n)));
                } else {
                    score.push(at(0, 4));
                    if side == 0 {
                        score.push(at(0, 2));
                    } else {
                        dot = at(0, 2);
                    }
                }
                x += step * across;
            }
        }
        score.extend([-1.0, 0.0, 1.0].map(|i| on((320.0 + i * dash.0 / 2.0 * across, score_top + 3.0 * down))));
        let figures = score.len();
        let low = score_top + 6.0 * down;
        for r in 0..rows {
            let n = (spare + r) / rows;
            let apart = if small { 10.0 } else if rows == 1 { across.max(13.4).min(most / n.max(1) as f32) } else { 20.0f32.min(most / n.max(1) as f32) };
            score.extend((0..n).map(|i| {
                let x = (i as f32 - (n as f32 - 1.0) / 2.0) * apart;
                on((320.0 + x, low + if small { 40.0 + r as f32 * 20.0 } else { 33.0 + r as f32 * 25.0 }))
            }));
        }

        // Where they come on, twelve to a stripe.
        let middle = top + 0.68 * cap * tall;
        let drop = on((left + 0.46 * cap, top + 0.65 * cap * tall));
        let mut start: Vec<(usize, P)> = (0..BAND)
            .map(|i| (i / RANKS, i % RANKS))
            .map(|(file, rank)| (file, on(((file as f32 + 0.5) * STRIPE, middle + way(file, mown) * ((RANKS as f32 - 1.0) / 2.0 - rank as f32) * 25.0))))
            .collect();
        // Whoever's nearest the drop has the tuba.
        let far = |p: P| (p.0 - drop.0).hypot(p.1 - drop.1 - 30.0);
        let him = (0..BAND).min_by(|a, b| far(start[*a].1).total_cmp(&far(start[*b].1))).unwrap_or(0);
        let him = start.remove(him);

        let who = matched(&start.iter().map(|s| s.1).collect::<Vec<_>>(), &name);
        let named: Vec<P> = who.iter().map(|i| name[*i]).collect();
        let who = matched(&named, &score);
        // Who's got what is by where it ends: the drums are the line, and the horns the figures.
        let has = |i: usize| match i.checked_sub(figures) {
            Some(i) => [Has::Snare, Has::Snare, Has::Bass, Has::Snare, Has::Snare, Has::Cymbals][i % 6],
            None => [Has::Trumpet, Has::Trumpet, Has::Trombone, Has::Trumpet, Has::Clarinet][i % 5],
        };
        let band = start.iter().zip(named).zip(who).map(|(((file, from), name), i)| Marcher { has: has(i), file: *file, from: *from, name, score: score[i] }).collect();
        Drill { band, tuba: Tuba { from: him.1, file: him.0, drop, wrong: on((drop.0 + 4.0, score_top - 71.0)), dot } }
    }
}

/// Which of `to` each of `from` goes to, for them all to go as short a way as they can: any two who'd be better off with each other's change
/// places, until nobody would.
fn matched(from: &[P], to: &[P]) -> Vec<usize> {
    let n = from.len().min(to.len());
    let far = |a: P, b: P| (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2);
    let across = |of: &[P]| {
        let mut all: Vec<usize> = (0..n).collect();
        all.sort_by(|a, b| (of[*a].0 + of[*a].1 * 0.01).total_cmp(&(of[*b].0 + of[*b].1 * 0.01)));
        all
    };
    let mut who = vec![0; n];
    across(from).into_iter().zip(across(to)).for_each(|(a, b)| who[a] = b);
    for _ in 0..40 {
        let mut any = false;
        for a in 0..n {
            for b in a + 1..n {
                let (now, then) = (far(from[a], to[who[a]]) + far(from[b], to[who[b]]), far(from[a], to[who[b]]) + far(from[b], to[who[a]]));
                if then < now - 1e-3 {
                    who.swap(a, b);
                    any = true;
                }
            }
        }
        if !any {
            break;
        }
    }
    who
}

// --- As it's seen from up there ----------------------------------------------------------------------------------------------------------------

/// How much bigger a thing is for each unit it's nearer the airship. Somebody's about 70 tall.
const NEARER: f32 = 0.00062;
/// How high what they're made of is: a foot, a hip, a coat, what's held, and a plume.
const TALLS: [f32; 5] = [3.0, 30.0, 48.0, 56.0, 76.0];
const FOOT: usize = 0;
const HIP: usize = 1;
const COAT: usize = 2;
const HELD: usize = 3;
const PLUME: usize = 4;

/// The field as the airship sees it: from over the picture's middle, a little turned, and near; and how far each stripe has yet to go, or has gone.
#[derive(Clone, Copy)]
struct Aloft {
    turn: (f32, f32),
    close: f32,
    off: [f32; STRIPES],
}

impl Aloft {
    /// Where what's `tall` over the grass of a stripe is in the picture.
    fn over(&self, stripe: usize, tall: f32) -> Map {
        let k = self.close * (1.0 + tall * NEARER);
        let (sin, cos) = (self.turn.0 * k, self.turn.1 * k);
        Map::shift(-320.0, self.off[stripe] - 240.0).then(Map([cos, -sin, 320.0, sin, cos, 240.0]))
    }

    fn still(&self) -> bool {
        self.off.iter().all(|o| *o == 0.0)
    }
}

/// Where the sun has a shadow go for each unit something's tall.
const SUN: P = (0.44, 0.33);

/// A step along between counts: off as one lands, and down on the next.
fn stepped(u: f32) -> f32 {
    smooth((u - 0.06) / 0.94)
}

/// How many steps there are to a count, from each of these counts on.
struct Tread(Vec<(f32, f32)>);

impl Tread {
    /// Each stretch of it: from when, until when, and how many steps to a count.
    fn stretches(&self) -> impl Iterator<Item = (f32, f32, f32)> {
        self.0.iter().enumerate().map(|(i, (from, rate))| (*from, self.0.get(i + 1).map_or(f32::MAX, |n| n.0), *rate))
    }

    /// How many steps there have been by that count.
    fn steps(&self, count: f32) -> f32 {
        self.stretches().map(|(from, to, rate)| (to.min(count) - from).max(0.0) * rate).sum()
    }

    /// The count there have been that many by.
    fn count(&self, steps: f32) -> f32 {
        let mut left = steps.max(0.0);
        for (from, to, rate) in self.stretches() {
            if left <= (to - from) * rate {
                return from + left / rate;
            }
            left -= (to - from) * rate;
        }
        0.0
    }

    /// The count, as far as a step's taken them.
    fn trod(&self, count: f32) -> f32 {
        let at = self.steps(count);
        self.count(at.floor() + stepped(at - at.floor()))
    }
}

struct Now {
    small: bool,
    long: f32,
    /// Steps to a count, for whoever's keeping time.
    /// How the band steps, and how the tuba does.
    band: Tread,
    his: Tread,
    off: f32,
    /// The counts it's on from and until.
    from: f32,
    to: f32,
    seed: u32,
    mown: bool,
    /// The stripe he comes on, and the one he goes off on: the last of them, both times.
    late: (usize, usize),
    /// His place in the score.
    dot: P,
}

/// How one of them is at a moment.
#[derive(Clone, Copy, Debug)]
struct Pose {
    at: P,
    faces: f32,
    /// Left foot, right foot, and how high each is.
    feet: [(P, f32); 2],
    /// How far off the ground all of them is.
    up: f32,
    /// Which way they're going and how fast, in units a count.
    going: P,
    /// Whether their horn's up.
    horn: f32,
    has: Has,
    /// Which of the field's stripes they're on.
    stripe: usize,
}

fn go(a: P, b: P, k: f32) -> P {
    (lerp(a.0, b.0, k), lerp(a.1, b.1, k))
}

/// From facing `a` to facing `b`, the short way round.
fn turn(a: f32, b: f32, k: f32) -> f32 {
    a + ((b - a + PI).rem_euclid(TAU) - PI) * smooth(k)
}

impl Now {
    /// The count at `t`.
    fn at(&self, t: f32) -> f32 {
        t / self.long + self.off
    }

    /// When a stripe leaves.
    fn leaves(&self, file: usize) -> f32 {
        let all = LEAVES.max(self.off + 2.05);
        if file == self.late.1 { lerp(all, self.to, 0.58) } else { all }
    }

    /// How far each stripe has to go, or has gone, by that count.
    fn off(&self, count: f32) -> [f32; STRIPES] {
        // They come by steps too, but never quite stop between them; and they're there, and stay, for all of what `span` says it covers.
        let shut = SHUT.min(self.off - 1.7);
        let gone = |c: f32| lerp(c, self.band.trod(c), 0.45);
        let left = |from: f32, to: f32| if count >= to { 0.0 } else { 1.0 - span(gone(count), gone(from), gone(to) - gone(from)) };
        let first = shut + SLAM - SHUT;
        let (band, his) = (left(self.from, first), left(lerp(self.from, shut, 0.4), shut));
        // One's heavy, and goes a little past where it stops; and the last knocks those beside it.
        let knock = |since: f32| if (0.0..0.8).contains(&since) { (since * 9.5).sin() * (-since * 4.5).exp() * (1.0 - since / 0.8) } else { 0.0 };
        std::array::from_fn(|i| {
            let file = i.wrapping_sub(1);
            // The middle ones a little ahead, so that they come as an arrow one way and an arrow the other.
            let far = if self.small { 618.0 } else { 640.0 } + (i as f32 - (STRIPES as f32 - 1.0) / 2.0).abs() * 22.0;
            let leaves = self.leaves(file);
            let out = span(count, leaves, if file == self.late.1 { self.to - leaves } else { (self.to - leaves) * 0.64 }.max(0.3));
            let out = out * out * (1.6 - 0.6 * out);
            let (left, jolt) = if file == self.late.0 { (his, 13.0 * knock(count - shut)) } else { (band, 8.0 * knock(count - first)) };
            let beside = if file.abs_diff(self.late.0) == 1 { -4.0 * knock(count - shut) } else { 0.0 };
            // The first of these is off the picture.
            way(i + 1, self.mown) * (far * (out - left) + if self.small { 0.0 } else { jolt + beside })
        })
    }

    fn camera(&self, count: f32) -> Aloft {
        if self.small {
            // Its pixels are the field's: it's straight over it, and too high up for anything to lean.
            return Aloft { turn: (0.0, 1.0), close: 1.0, off: self.off(count) };
        }
        let k = smooth(span(count, self.from, SCORED - self.from));
        let side = if chance(self.seed, 1201) < 0.5 { -1.0 } else { 1.0 };
        let turn = side * (lerp(0.11, 0.0, k) - 0.012 * smooth(span(count, SCORED, self.to - SCORED)));
        Aloft { turn: turn.sin_cos(), close: HIGHER * (lerp(1.13, 1.015, k) + 0.02 * span(count, SCORED, 3.0)), off: self.off(count) }
    }

    /// Where one of them is, `w` the count as far as their steps have taken them.
    fn place(&self, m: &Marcher, w: f32) -> P {
        if w < SHUT {
            (m.from.0, m.from.1 + way(m.file, self.mown) * (w - SHUT) * 22.0)
        } else if w < NAMED {
            go(m.from, m.name, (w - SHUT) / (NAMED - SHUT))
        } else if w < 0.0 {
            m.name
        } else if w < SCORED {
            go(m.name, m.score, w / SCORED)
        } else {
            let on = under(m.score);
            // Not until the count after it's gone from: before, they'd have a foot out for it.
            (m.score.0, m.score.1 + way(on, self.mown) * (w - self.leaves(on).ceil()).max(0.0) * 22.0)
        }
    }

    /// The tuba's the same, but for when.
    fn astray(&self, m: &Tuba, w: f32) -> P {
        if w < NAMED {
            (m.from.0, m.from.1 + way(m.file, self.mown) * (w - SHUT).min(0.0) * 22.0)
        } else if w < 0.0 {
            go(m.from, m.drop, w - NAMED)
        } else if w < SCORED {
            go(m.drop, m.wrong, w)
        } else {
            // Along over the score, and down into it.
            let k = smooth(span(w, RUNS, LATE - RUNS));
            let mid = (m.dot.0 - 6.0, m.wrong.1 - 14.0);
            let p = go(go(m.wrong, mid, k), go(mid, m.dot, k), k);
            let on = under(m.dot);
            (p.0, p.1 + way(on, self.mown) * (w - self.leaves(on).ceil()).max(0.0) * 22.0)
        }
    }

    /// `place` at a moment, on its feet: a foot's down from one step to the next, halfway between where they are at each.
    fn pose(&self, tread: &Tread, place: impl Fn(f32) -> P, count: f32, faces: f32) -> Pose {
        let steps = tread.steps(count);
        let n = steps.floor();
        let u = steps - n;
        let at = place(tread.count(n + stepped(u)));
        let [a, b, c, d] = [-1.0, 0.0, 1.0, 2.0].map(|i| place(tread.count(n + i)));
        let far = (b.0 - c.0).hypot(b.1 - c.1);
        let (sin, cos) = faces.sin_cos();
        let side = |p: P, by: f32| (p.0 - sin * by, p.1 + cos * by);
        // No further from under them than a leg goes.
        let reach = |p: P| {
            let (dx, dy) = (p.0 - at.0, p.1 - at.1);
            let k = (12.0 / dx.hypot(dy).max(1e-3)).min(1.0);
            (at.0 + dx * k, at.1 + dy * k)
        };
        let (was, down, next) = (go(a, b, 0.5), go(b, c, 0.5), go(c, d, 0.5));
        // It's quick; but whoever's standing has it in beside the other at once, and out again only when it's nearly time to go.
        let swing = if far >= 2.0 { go(was, next, smooth(u * 1.7)) } else { go(go(was, down, smooth(u * 9.0)), next, smooth(u * 2.0 - 1.0)) };
        // Marking time, a knee comes up in front instead.
        let knee = hop(u) * (6.5 - far * 0.12).max(0.0);
        let left = (n as i64).rem_euclid(2) == 0;
        let mut feet = [(side(reach(down), if left { -3.4 } else { 3.4 }), 0.0), (side(reach(swing), if left { 3.4 } else { -3.4 }), hop(u) * 12.0)];
        feet[1].0 = (feet[1].0.0 + cos * knee, feet[1].0.1 + sin * knee);
        if !left {
            feet.swap(0, 1);
        }
        let e = 0.04;
        let (a, b) = (place(tread.trod(count - e)), place(tread.trod(count + e)));
        Pose { at, faces: faces + 0.12 * (steps * PI).sin(), feet, up: hop(u) * (far * 0.14).min(8.0), going: ((b.0 - a.0) / e / 2.0, (b.1 - a.1) / e / 2.0), horn: 1.0, has: Has::Tuba, stripe: 0 }
    }

    fn marcher(&self, m: &Marcher, count: f32) -> Pose {
        let goes = |file: usize| way(file, self.mown) * FRAC_PI_2;
        let (on, leaves) = (under(m.score), self.leaves(under(m.score)));
        // As they come and go they face the way they're carried, and between those, whoever's looking.
        let faces = if count < 0.0 {
            turn(goes(m.file), FRAC_PI_2, span(count, SHUT + 0.1, 0.7))
        } else {
            // Whoever's still there because of him looks at him.
            let at_him = if on == self.late.1 { turn(FRAC_PI_2, (self.dot.1 - m.score.1).atan2(self.dot.0 - m.score.0), span(count, LEAVES + 0.25, 0.2)) } else { FRAC_PI_2 };
            turn(at_him, goes(on), span(count, leaves, 0.3))
        };
        let pose = self.pose(&self.band, |w| self.place(m, w), count, faces);
        // Horns up as the stripes come, for the middle of the song, and when he's got there.
        let horn = 1.0 - 0.6 * smooth(span(count, SHUT, 0.3)) + 0.6 * span(count, -0.35, 0.3) - 0.75 * smooth(span(count, 0.4, 0.4)) + 0.5 * smooth(span(count, LATE - 0.05, 0.18));
        Pose { horn, has: m.has, stripe: if count < 0.0 { m.file + 1 } else { on + 1 }, ..pose }
    }

    fn tuba(&self, m: &Tuba, count: f32) -> Pose {
        let pose = self.pose(&self.his, |w| self.astray(m, w), count, 0.0);
        let (on, leaves) = (under(m.dot), self.leaves(under(m.dot)));
        let faces = if count < SEES {
            turn(FRAC_PI_2, -FRAC_PI_2, span(count, 0.0, 0.3))
        } else if count < RUNS {
            // There they all are.
            turn(-FRAC_PI_2, FRAC_PI_2, span(count, SEES, 0.14))
        } else if count < LATE {
            pose.going.1.atan2(pose.going.0)
        } else {
            // Everybody else's stripe has gone: he looks one way and the other, and faces the wrong way when his does.
            let looks = 1.1 * (span(count, LEAVES + 0.2, (leaves - LEAVES - 0.2).max(0.1)) * TAU).sin();
            turn(FRAC_PI_2 + looks, -way(on, self.mown) * FRAC_PI_2, span(count, leaves, 0.2))
        };
        // It makes him jump.
        let up = pose.up + 20.0 * hop(span(count, SEES, 0.2));
        Pose { faces: faces + pose.faces, up, stripe: if count < 0.0 { m.file + 1 } else { on + 1 }, ..pose }
    }

    fn draw(&self, s: &mut Stage, drill: &Drill, field: &Field, cuts: &mut Cuts, t: f32) {
        let count = self.at(t);
        let camera = self.camera(count);
        // How far each stripe goes down the picture while the shutter's open.
        let before = self.camera(count - 1.0 / 60.0 / self.long);
        let far: [f32; STRIPES] = std::array::from_fn(|i| camera.over(i, 0.0).at((320.0, 240.0)).1 - before.over(i, 0.0).at((320.0, 240.0)).1);
        self.ground(s, &camera, field, far, t);
        // Those there's anything to see of.
        let seen = |pose: &Pose| (-60.0..540.0).contains(&(pose.at.1 + camera.off[pose.stripe]));
        let him = self.tuba(&drill.tuba, count);
        let all: Vec<Pose> = drill.band.iter().map(|m| self.marcher(m, count)).chain([him]).filter(seen).collect();
        if self.small {
            self.pixels(s, &camera, &all, count);
            return;
        }
        self.people(s, &camera, cuts, &all, far, count);
        self.brass(s, &him, t);
        self.clippings(s, &camera, count);
        self.glints(s, drill, &camera, &him, count);
    }

    /// The field, or as much of it as there is.
    fn ground(&self, s: &mut Stage, camera: &Aloft, field: &Field, far: [f32; STRIPES], t: f32) {
        let still = camera.still();
        let at = |i: usize| move |t: f32| self.camera(self.at(t)).over(i, 0.0);
        let [x, y, _, h] = FIELD;
        if !still {
            // What shows of a slab's shadow: down its right side, and past its end.
            for i in 0..STRIPES {
                let (x, down) = (x + i as f32 * STRIPE, (SUN.0 * 34.0, SUN.1 * 34.0));
                let shadow = Path::of(vec![(x + STRIPE, y + down.1), (x + STRIPE + down.0, y + down.1), (x + STRIPE + down.0, y + h + down.1 + 8.0), (x + down.0, y + h + down.1 + 8.0), (x + down.0, y + h), (x + STRIPE, y + h)]);
                s.fill(&shadow, &camera.over(i, 0.0), faint([8, 12, 24], 0.45));
            }
        }
        field.turf(s, camera, still, far);
        if !still {
            for (i, [soil, deep]) in field.soil.iter().enumerate() {
                s.moving(soil, t, at(i), SOIL);
                s.moving(deep, t, at(i), DEEP);
            }
        }
        if self.small {
            return;
        }
        field.lines(s, camera, self.mown);
        match &field.chalk {
            Some((chalk, on)) if still => s.cut(&field.word, chalk, *on, &camera.over(0, 0.0), How::Over, 1.0),
            Some((chalk, on)) => {
                for (i, part) in field.parts.iter().enumerate().filter(|(_, part)| !part.runs.is_empty()) {
                    if far[i].abs() > 2.0 {
                        s.moving(part, t, at(i), faint(CHALK, 0.93));
                    } else {
                        s.cut(part, chalk, *on, &camera.over(i, 0.0), How::Over, 1.0);
                    }
                }
            }
            None => {}
        }
    }

    /// On a set, each of them's a white pixel in a red coat: as wide as there's room for in the name, and as narrow as the score's.
    fn pixels(&self, s: &mut Stage, camera: &Aloft, all: &[Pose], count: f32) {
        let k = smooth(span(count, 0.2, 0.7));
        let (w, h) = (lerp(20.0, 10.0, k), lerp(27.0, 20.0, k));
        for (at, w, h, color, much) in [(5.0, w, h, SHADE, 0.62), (-5.0, w, h, [0xc4, 0x18, 0x2e], 1.0), (-5.0, 10.0, 10.0, WHITE[1], 1.0)] {
            // All of a layer's one path, so that two of them together are only as much as either.
            let boxes = all.iter().filter(|p| p.has != Has::Tuba || much < 1.0).map(|p| camera.over(p.stripe, 0.0).at(p.at)).flat_map(|(x, y)| Path::rect(x + at, y + at, w, h).runs);
            s.fill(&Path { runs: boxes.collect() }, &Map::ID, faint(color, much));
        }
        for him in all.iter().filter(|p| p.has == Has::Tuba) {
            let at = camera.over(him.stripe, 0.0).at(him.at);
            s.fill(&Path::circle(at, 16.0), &Map::ID, TUBA);
            s.fill(&Path::circle(at, 7.0), &Map::ID, GOLD);
        }
    }

    /// All of them, from the grass up: shadows, legs, coats, what they hold, and plumes. Whoever's going by too quickly to be made out is a coat
    /// and a plume, drawn out along the way they go.
    fn people(&self, s: &mut Stage, camera: &Aloft, cuts: &mut Cuts, all: &[Pose], far: [f32; STRIPES], count: f32) {
        let maps: [[Map; STRIPES]; TALLS.len()] = TALLS.map(|tall| std::array::from_fn(|i| camera.over(i, tall)));
        let ground: [Map; STRIPES] = std::array::from_fn(|i| camera.over(i, 0.0));
        // They're drawn out only half as far as they go, for there to be any red left in them.
        let far = far.map(|far| far * 0.5);
        let quick = |p: &Pose| far[p.stripe].abs() > QUICK;
        // Halfway back along where it's been.
        let back = |p: P, pose: &Pose| if quick(pose) { (p.0, p.1 - far[pose.stripe] / 2.0) } else { p };
        // Leaning into it, and what's on their heads a little behind.
        let body = |p: &Pose, k: f32| (p.at.0 + p.going.0 * k, p.at.1 + p.going.1 * k);
        let hips = |p: &Pose| [-3.0, 3.0].map(|a| from(p.at, p.faces, a, 0.0));

        let mut shade = cuts.shade(s);
        for p in all {
            let cast = |at: P, tall: f32| ground[p.stripe].at((at.0 + SUN.0 * (tall + p.up), at.1 + SUN.1 * (tall + p.up)));
            shade.stamp(back(cast(body(p, 0.014), 0.0), p), far[p.stripe]);
            if !quick(p) {
                // Legs that are where they stand are in that already.
                for ((foot, up), hip) in p.feet.iter().zip(hips(p)).filter(|((foot, _), hip)| (foot.0 - hip.0).abs() + (foot.1 - hip.1).abs() > 5.0) {
                    shade.line(cast(*foot, *up), cast(hip, 34.0), 2.4);
                }
            }
        }
        shade.laid(s);

        let mut pen = Pen::on(s);
        // One that's down and under them is under their coat.
        let hidden = |foot: P, up: f32, hip: P| up < 1.0 && (foot.0 - hip.0).abs() + (foot.1 - hip.1).abs() < 2.5;
        for p in all.iter().filter(|p| !quick(p)) {
            for ((foot, up), hip) in p.feet.iter().zip(hips(p)).filter(|((foot, up), hip)| !hidden(*foot, *up, *hip)) {
                let (low, high) = (maps[FOOT][p.stripe], maps[HIP][p.stripe]);
                pen.pipe(low.at(*foot), high.at(hip), 2.4, Ends::Round, NAVY);
                let toe = from(*foot, p.faces, 0.0, 3.6);
                pen.pipe(low.at((foot.0, foot.1 - up * 0.1)), low.at(toe), 2.1, Ends::Round, WHITE);
            }
        }
        for p in all {
            pen.stamp(cuts.coat(p.faces, far[p.stripe]), back(maps[COAT][p.stripe].at(body(p, 0.018)), p));
        }
        for p in all.iter().filter(|p| !quick(p)) {
            self.held(&mut pen, p, body(p, 0.018), &maps, count);
        }
        for p in all {
            pen.stamp(cuts.head(p.faces, far[p.stripe]), back(maps[PLUME][p.stripe].at(body(p, 0.02)), p));
        }
    }

    /// Their arms, and what's at the ends of them.
    fn held(&self, pen: &mut Pen, p: &Pose, body: P, maps: &[[Map; STRIPES]; TALLS.len()], count: f32) {
        let (arms, held) = (maps[COAT][p.stripe], maps[HELD][p.stripe]);
        // `a` to their right and `b` in front of them.
        let at = |a: f32, b: f32| held.at(from(body, p.faces, a, b));
        let horn = p.horn;
        let beat = self.band.steps(count);
        let far = beat - beat.floor();
        let mut hands = [(-3.4, 8.0), (3.4, 8.0)];
        match p.has {
            Has::Trumpet => {
                let end = 6.5 + 12.0 * horn;
                pen.pipe(at(0.0, 4.0), at(0.0, end), 1.7, Ends::Square, BRASS);
                pen.pipe(at(-3.6, end + 1.4), at(3.6, end + 1.4), 1.9, Ends::Round, BRASS);
            }
            Has::Trombone => {
                let end = 7.0 + 11.0 * horn;
                let slide = 9.0 + 6.0 * horn * (1.5 + 0.5 * (beat * PI).cos());
                pen.pipe(at(1.4, 5.0), at(1.4, slide), 0.8, Ends::Square, BRASS);
                pen.pipe(at(3.8, 5.0), at(3.8, slide), 0.8, Ends::Square, BRASS);
                pen.pipe(at(1.0, slide), at(4.2, slide), 1.0, Ends::Round, BRASS);
                pen.pipe(at(-1.8, 4.0), at(-1.8, end), 1.6, Ends::Square, BRASS);
                pen.pipe(at(-5.4, end + 1.4), at(1.8, end + 1.4), 1.9, Ends::Round, BRASS);
                hands[1] = (2.6, slide - 5.0);
            }
            Has::Clarinet => {
                let end = 9.0 + 8.0 * horn;
                pen.pipe(at(0.0, 5.0), at(0.0, end), 1.4, Ends::Square, BLACK);
                pen.pipe(at(0.0, end - 0.6), at(0.0, end + 0.6), 2.3, Ends::Square, WHITE);
                hands = [(-1.6, 7.0), (1.6, 9.0 + 3.0 * horn)];
            }
            Has::Snare => {
                pen.pipe(at(0.0, 10.0), at(0.0, 10.0), 6.8, Ends::Round, CRIMSON);
                pen.pipe(at(0.0, 10.0), at(0.0, 10.0), 5.2, Ends::Round, SKIN);
                let hit = if beat.rem_euclid(2.0) < 1.0 { [1.0 - far, 0.3] } else { [0.3, 1.0 - far] };
                hands = [(-5.0, 7.0 - hit[0]), (5.0, 7.0 - hit[1])];
                for (i, x) in [-1.0f32, 1.0].into_iter().enumerate() {
                    pen.pipe(at(x * 5.0, 7.0), at(x * 1.2, 9.5 + 3.0 * hit[i]), 0.7, Ends::Round, BRASS);
                }
            }
            Has::Bass => {
                pen.pipe(at(-7.2, 9.5), at(7.2, 9.5), 5.2, Ends::Square, CRIMSON);
                pen.pipe(at(-5.2, 9.5), at(5.2, 9.5), 5.2, Ends::Square, SKIN);
                hands = [(-8.6, 9.0 + 2.0 * far), (8.6, 11.0 - 2.0 * far)];
            }
            Has::Cymbals => {
                // Together on every other beat.
                let open = if beat.rem_euclid(2.0) < 1.0 { 2.0 + 5.0 * smooth(far) } else { 7.0 - 5.0 * smooth(far) };
                for (i, x) in [-1.0f32, 1.0].into_iter().enumerate() {
                    pen.pipe(at(x * open, 5.8), at(x * open, 13.2), 2.0, Ends::Round, BRASS);
                    hands[i] = (x * (open + 1.6), 8.5);
                }
            }
            Has::Tuba => hands = [(-7.0, 4.5), (4.5, 6.0)],
        }
        for ((a, b), shoulder) in hands.into_iter().zip([-6.6, 6.6]) {
            pen.pipe(arms.at(from(body, p.faces, shoulder, 1.0)), at(a, b), 1.8, Ends::Round, CRIMSON);
            pen.pipe(at(a, b), at(a, b), 1.7, Ends::Round, WHITE);
        }
    }

    /// What he plays goes right round him, and it's brass.
    fn brass(&self, s: &mut Stage, him: &Pose, t: f32) {
        let over = |tall: f32| move |t: f32| self.camera(self.at(t)).over(him.stripe, tall + him.up * 3.0);
        let at = him.at;
        let bell = from(at, him.faces, -7.5, 9.5);
        s.moving(&Path::ring(at, 12.0, 6.2, 0.0, TAU), t, over(56.0), BRONZE);
        s.moving(&Path::ring((at.0 - 0.4, at.1 - 0.4), 12.0, 4.2, 0.0, TAU), t, over(56.0), TUBA);
        s.moving(&Path::ring((at.0 - 0.6, at.1 - 0.6), 12.2, 1.5, PI * 0.9, PI * 1.75), t, over(56.0), GOLD);
        s.moving(&Path::circle(bell, 10.0), t, over(66.0), BRONZE);
        let middle = over(66.0)(t).at(bell);
        s.moving(&Path::circle(bell, 9.1), t, over(66.0), Paint::Round(middle, 9.6, &[(0.0, [40, 20, 8]), (0.3, [70, 38, 8]), (0.42, TUBA), (0.8, GOLD), (1.0, TUBA)]));
    }

    /// What the stripes throw up as they stop: grass and crumbs of soil, from between them. The last's all come from beside it.
    fn clippings(&self, s: &mut Stage, camera: &Aloft, count: f32) {
        let shut = SHUT.min(self.off - 1.7);
        let mut pen = Pen::on(s);
        for (most, stopped, late) in [(70u32, shut + SLAM - SHUT, false), (50, shut, true)] {
            let since = count - stopped;
            if !(0.0..1.0).contains(&since) {
                continue;
            }
            for i in 0..most {
                let by = |n: u32| chance(i * 5 + n + most * 1000, self.seed ^ 77);
                let k = since / (0.35 + 0.6 * by(0));
                if k > 1.0 {
                    continue;
                }
                let tall = 4.0 * k * (1.0 - k) * (20.0 + 70.0 * by(1));
                let edge = if late { (self.late.0 + usize::from(by(2) < 0.5)) as f32 } else { (by(2) * 11.0).floor() };
                let at = (edge * STRIPE + (by(3) - 0.5) * 60.0 * k, by(4) * 480.0 + (by(1) - 0.5) * 40.0 * k);
                let (sin, cos) = (by(3) * TAU + k * 9.0 * (by(2) - 0.5)).sin_cos();
                let bit = |tall: f32, p: P| camera.over(0, tall * 4.0).at((p.0, p.1 - camera.off[0]));
                let r = 1.6 + 2.4 * by(4);
                let paint = if i % 3 == 2 { [DEEP, SOIL] } else { [[70, 140, 50], [176, 220, 110]] };
                let ground = (at.0 + SUN.0 * tall, at.1 + SUN.1 * tall);
                pen.pipe(bit(0.0, ground), bit(0.0, (ground.0 + cos * r, ground.1 + sin * r)), 0.9, Ends::Round, [[30, 78, 44]; 2]);
                pen.pipe(bit(tall, at), bit(tall, (at.0 + cos * r, at.1 + sin * r)), if i % 3 == 2 { 1.5 } else { 1.0 }, Ends::Round, paint);
            }
        }
    }

    /// The sun off whatever's polished: along the horns from one side to the other as they come up, and off his, dead on the middle of the song.
    fn glints(&self, s: &mut Stage, drill: &Drill, camera: &Aloft, him: &Pose, count: f32) {
        if !(-0.2..1.0).contains(&count) && !(LATE..LATE + 0.6).contains(&count) {
            return;
        }
        for (i, m) in drill.band.iter().enumerate().filter(|(i, m)| i % 3 == 0 && matches!(m.has, Has::Trumpet | Has::Trombone)) {
            let k = hop(span(count, -0.2 + m.name.0 / 640.0 * 0.5, 0.35));
            if k > 0.01 {
                let pose = self.marcher(m, count);
                let at = camera.over(pose.stripe, 56.0).at((pose.at.0, pose.at.1 + 20.0 * pose.horn));
                s.glint(at, 22.0 * k, 4, 0.3 + i as f32 * 0.05, light([255, 236, 180], 0.8 * k));
            }
        }
        let k = hop(span(count, -0.02, 0.5)) + 0.7 * hop(span(count, LATE, 0.5));
        if k > 0.01 {
            let at = camera.over(him.stripe, 66.0).at((him.at.0 - 6.0, him.at.1 - 8.0));
            s.glint(at, 62.0 * k, 4, 0.2 + count * 0.5, light([255, 240, 190], 1.1 * k));
        }
        s.develop();
    }
}

/// `a` to the right of somebody at `at`, and `b` in front of them.
fn from(at: P, faces: f32, a: f32, b: f32) -> P {
    let (sin, cos) = faces.sin_cos();
    (at.0 - sin * a + cos * b, at.1 + cos * a + sin * b)
}

// --- Short lines, and what's cut out ---------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ends {
    Round,
    Square,
}

/// Every pixel that's any of a line from `a` to `b`, `r` to each side of it, in a picture `w` by `h`: which one it is, how much of it's the
/// line's, and how far it is from the middle of that, across and down.
fn along(a: P, b: P, r: f32, ends: Ends, (w, h): (usize, usize), mut of: impl FnMut(usize, f32, P)) {
    if !(a.0 + a.1 + b.0 + b.1).is_finite() {
        return;
    }
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let long = dx.hypot(dy);
    let (ux, uy) = if long > 1e-3 { (dx / long, dy / long) } else { (1.0, 0.0) };
    let (reach, square) = (r + 1.0, ends == Ends::Square);
    let within = |low: f32, high: f32, most: usize| ((low - reach).clamp(0.0, most as f32) as usize, ((high + reach).ceil().clamp(0.0, most as f32)) as usize);
    let (top, low) = within(a.1.min(b.1), a.1.max(b.1), h);
    for y in top..low {
        let py = y as f32 + 0.5 - a.1;
        // As much of the line as comes near this row.
        let [one, other] = [py - reach, py + reach].map(|v| if dy.abs() > 1e-3 { a.0 + dx * (v / dy).clamp(0.0, 1.0) } else { a.0 });
        let (from, to) = if dy.abs() > 1e-3 { within(one.min(other), one.max(other), w) } else { within(a.0.min(b.0), a.0.max(b.0), w) };
        // Eight at a time, which is done all at once.
        for x in (from..to).step_by(8) {
            let (mut cover, mut ox, mut oy) = ([0.0f32; 8], [0.0f32; 8], [0.0f32; 8]);
            for i in 0..8 {
                let px = (x + i) as f32 + 0.5 - a.0;
                let far = px * ux + py * uy;
                let near = far.max(0.0).min(long);
                (ox[i], oy[i]) = (px - near * ux, py - near * uy);
                let (round, side, end) = (r + 0.5 - (ox[i] * ox[i] + oy[i] * oy[i]).sqrt(), r + 0.5 - (px * uy - py * ux).abs(), far.min(long - far) + 0.5);
                cover[i] = if square { side.clamp(0.0, 1.0) * end.clamp(0.0, 1.0) } else { round.clamp(0.0, 1.0) };
            }
            for i in (0..(to - x).min(8)).filter(|i| cover[*i] > 0.004) {
                of(y * w + x + i, cover[i], (ox[i], oy[i]));
            }
        }
    }
}

/// `k` of 256 of the way from one pixel to another, two of its bytes at a time.
fn between_two(a: u32, b: u32, k: u32) -> u32 {
    let of = |a: u32, b: u32| ((a & 0xff_00ff) * (256 - k) + (b & 0xff_00ff) * k) >> 8 & 0xff_00ff;
    of(a, b) | of(a >> 8, b >> 8) << 8
}

/// Draws straight onto the picture, in its units.
struct Pen<'a> {
    px: &'a mut [[u8; 4]],
    size: (usize, usize),
    k: f32,
}

impl Pen<'_> {
    fn on(s: &mut Stage) -> Pen<'_> {
        let (size, k) = ((s.w, s.h), s.k);
        Pen { px: s.pixels_mut().as_chunks_mut().0, size, k }
    }

    /// A line as round as a pipe: the first of its colors where it's turned from the sun, and the other where it isn't.
    fn pipe(&mut self, a: P, b: P, r: f32, ends: Ends, colors: [Rgb; 2]) {
        let (k, r) = (self.k, r * self.k);
        let across = 0.5 / r.max(0.1);
        let [dark, lit] = colors.map(|[r, g, b]| u32::from_le_bytes([b, g, r, 255]));
        let px = &mut *self.px;
        along((a.0 * k, a.1 * k), (b.0 * k, b.1 * k), r, ends, self.size, |i, cover, (x, y)| {
            let sun = ((0.5 - (x * 0.8 + y * 0.6) * across).clamp(0.0, 1.0) * 256.0) as u32;
            px[i] = between_two(u32::from_le_bytes(px[i]), between_two(dark, lit, sun), (cover * 256.0) as u32).to_le_bytes();
        });
    }

    /// What's cut out, its middle at `at`.
    fn stamp(&mut self, cut: &Cut, at: P) {
        cut.put((at.0 * self.k, at.1 * self.k), self.size, |i, cel, from, n| {
            for ((p, paint), keep) in self.px[i..i + n].as_flattened_mut().iter_mut().zip(cel.paint[from..from + n].as_flattened()).zip(cel.keep[from..from + n].as_flattened()) {
                let keep = u16::from(*keep);
                *p = paint.saturating_add(((u16::from(*p) * (keep + (keep >> 7))) >> 8) as u8);
            }
        });
    }
}

/// Something cut out: the same at each third of a pixel, across and down, so that it goes along as smoothly as if it were drawn there.
#[derive(Default)]
struct Cut {
    /// Where its middle is, in pixels.
    middle: P,
    wide: usize,
    /// How many of those it has downwards: what's drawn out that way needs only the one.
    rows: usize,
    cels: Vec<Cel>,
}

/// What's laid, already as much as there is of it; and how much of what was there it leaves, for all four of a pixel's bytes.
#[derive(Default)]
struct Cel {
    paint: Vec<[u8; 4]>,
    keep: Vec<[u8; 4]>,
}

/// A pixel's thirds.
const THIRDS: usize = 3;

impl Cut {
    /// `of` says what's at a place, in units from its middle: red, green and blue, and how much of it, 0 to 1. `[left, top, right, low]` is how
    /// far it goes from there, `k` pixels to a unit, and `drawn` how many pixels it's drawn out down the picture.
    fn new([left, top, right, low]: [f32; 4], k: f32, drawn: usize, of: impl Fn(f32, f32) -> [f32; 4]) -> Cut {
        let [l, t, r, b] = [(left, 0), (top, drawn.div_ceil(2)), (right, 0), (low, drawn.div_ceil(2))].map(|(far, more)| (far * k).ceil() as usize + 1 + more);
        let (w, h) = (l + r, t + b);
        let (fw, fh) = (w * THIRDS, h * THIRDS);
        let place = |i: usize, middle: usize| ((i as f32 + 0.5) / THIRDS as f32 - middle as f32) / k;
        let mut fine = vec![[0.0f32; 4]; fw * fh];
        for (y, row) in fine.chunks_exact_mut(fw).enumerate().filter(|(y, _)| (-top..low).contains(&place(*y, t))) {
            for (x, p) in row.iter_mut().enumerate().filter(|(x, _)| (-left..right).contains(&place(*x, l))) {
                let [r, g, b, a] = of(place(x, l), place(y, t));
                *p = [b * a, g * a, r * a, a];
            }
        }
        // Drawn out, and then each place the mean of the pixel's worth from it on.
        if drawn > 0 {
            fine = summed(&fine, fw, true, drawn * THIRDS, drawn * THIRDS / 2);
        }
        let fine = summed(&summed(&fine, fw, true, THIRDS, 0), fw, false, THIRDS, 0);
        let rows = if drawn > 0 { 1 } else { THIRDS };
        let cels = (0..rows * THIRDS)
            .map(|i| {
                let (right, down) = (i % THIRDS, i / THIRDS);
                let mut cel = Cel { paint: vec![[0; 4]; w * h], keep: vec![[255; 4]; w * h] };
                // Its first row and its first place along each are only there for this to have somewhere to go from.
                for y in 1..h {
                    let from = &fine[(y * THIRDS - down) * fw..][..fw];
                    for x in 1..w {
                        let p = from[x * THIRDS - right];
                        cel.paint[y * w + x] = p.map(|v| (v * 255.0 + 0.5) as u8);
                        cel.keep[y * w + x] = [255 - (p[3] * 255.0 + 0.5) as u8; 4];
                    }
                }
                cel
            })
            .collect();
        Cut { middle: (l as f32, t as f32), wide: w, rows, cels }
    }

    /// Which of a picture's pixels it goes on, a row of them at a time: the first of those, which cel and from where in it, and how many.
    fn put(&self, at: P, (w, h): (usize, usize), mut row: impl FnMut(usize, &Cel, usize, usize)) {
        if self.wide == 0 || !(at.0 + at.1).is_finite() || at.0.abs() + at.1.abs() > 1e5 {
            return;
        }
        let thirds = |v: f32| (v * THIRDS as f32).round() as i32;
        let (x, y) = (thirds(at.0 - self.middle.0), thirds(at.1 - self.middle.1));
        let n = THIRDS as i32;
        let (x, right, y, down) = (x.div_euclid(n), x.rem_euclid(n) as usize, y.div_euclid(n), y.rem_euclid(n) as usize);
        let Some(cel) = self.cels.get(down.min(self.rows.saturating_sub(1)) * THIRDS + right) else { return };
        let (from, to) = ((-x).max(0), (w as i32 - x).min(self.wide as i32));
        if from >= to {
            return;
        }
        for (i, line) in (0..(cel.keep.len() / self.wide) as i32).map(|i| (i, y + i)).filter(|(_, line)| (0..h as i32).contains(line)) {
            row(line as usize * w + (x + from) as usize, cel, i as usize * self.wide + from as usize, (to - from) as usize);
        }
    }
}

/// Each place of a picture `w` wide the mean of `n` of them, down it or across: from `back` before itself.
fn summed(of: &[[f32; 4]], w: usize, down: bool, n: usize, back: usize) -> Vec<[f32; 4]> {
    let mut out = vec![[0.0; 4]; of.len()];
    // Down it, a whole row's added up at once; across it, a place at a time.
    let (each, share) = (if down { w.max(1) } else { 1 }, 1.0 / n as f32);
    for (of, out) in of.chunks_exact(if down { of.len().max(1) } else { w.max(1) }).zip(out.chunks_exact_mut(if down { of.len().max(1) } else { w.max(1) })) {
        let long = of.len() / each;
        let mut sums = vec![[0.0f32; 4]; each];
        for i in 0..long + n {
            if i < long {
                sums.as_flattened_mut().iter_mut().zip(of[i * each..][..each].as_flattened()).for_each(|(s, v)| *s += v);
            }
            if let Some(gone) = i.checked_sub(n).filter(|gone| *gone < long) {
                sums.as_flattened_mut().iter_mut().zip(of[gone * each..][..each].as_flattened()).for_each(|(s, v)| *s -= v);
            }
            // These end here, so they're of the place that's all but `back` of them before.
            if let Some(to) = (i + 1 + back).checked_sub(n).filter(|to| *to < long) {
                out[to * each..][..each].as_flattened_mut().iter_mut().zip(sums.as_flattened()).for_each(|(o, s)| *o = (s * share).max(0.0));
            }
        }
    }
    out
}

/// How many ways a coat's cut, and a head: a coat's the same from behind.
const WAYS: usize = 32;
/// Whoever's drawn out further than this is going by, in units; and how far they are, in pixels.
const QUICK: f32 = 2.0;
const DRAWN: [usize; 5] = [3, 6, 10, 15, 21];

/// Everything that's the same about all of them. It's made a few at a time (`more`); what isn't there yet isn't seen.
#[derive(Default)]
struct Cuts {
    k: f32,
    coats: Vec<Cut>,
    heads: Vec<Cut>,
    /// Those of somebody going by, drawn out as far as each of `DRAWN`; and their shadow, first as it is and then the same.
    coats_by: Vec<Cut>,
    heads_by: Vec<Cut>,
    shadows: Vec<Cut>,
    /// How much light the shadows leave of each pixel, for all four of its bytes.
    light: Vec<[u8; 4]>,
}

impl Cuts {
    /// More of them, for so much work; what goes by first is made first.
    fn more(&mut self, k: f32, mut work: usize) {
        if self.k != k {
            *self = Cuts { k, ..Cuts::default() };
        }
        while work > 0 {
            let which = |i: usize| i as f32 / WAYS as f32 * TAU;
            // As they're seen from up there they're a little nearer than the grass.
            let (k, low) = (k * HIGHER * 1.05, k * HIGHER * 1.03);
            if self.coats_by.len() < DRAWN.len() {
                let i = self.coats_by.len();
                work = work.saturating_sub(2);
                self.coats_by.push(Cut::new([10.0, 6.0, 10.0, 6.0], k, DRAWN[i], |x, y| coat(x, y, FRAC_PI_2)));
                self.heads_by.push(Cut::new([8.0; 4], k, DRAWN[i], |x, y| head(x, y, FRAC_PI_2)));
            } else if self.shadows.len() <= DRAWN.len() {
                let i = self.shadows.len();
                work = work.saturating_sub(3);
                self.shadows.push(Cut::new([7.0, 6.0, 41.0, 33.0], low, if i == 0 { 0 } else { DRAWN[i - 1] }, shadow));
            } else if self.coats.len() < WAYS / 2 {
                let faces = which(self.coats.len());
                work -= 1;
                self.coats.push(Cut::new([10.0; 4], k, 0, |x, y| coat(x, y, faces)));
            } else if self.heads.len() < WAYS {
                let faces = which(self.heads.len());
                work -= 1;
                self.heads.push(Cut::new([8.0; 4], k, 0, |x, y| head(x, y, faces)));
            } else {
                return;
            }
        }
    }

    fn drawn(of: &[Cut], far: f32) -> &Cut {
        let i = (0..DRAWN.len()).min_by(|a, b| (DRAWN[*a] as f32 - far.abs()).abs().total_cmp(&(DRAWN[*b] as f32 - far.abs()).abs())).unwrap_or(0);
        of.get(i).unwrap_or(&NOTHING)
    }

    fn faced(of: &[Cut], faces: f32, ways: usize) -> &Cut {
        of.get(((faces / TAU * WAYS as f32).round() as i64).rem_euclid(ways as i64) as usize).unwrap_or(&NOTHING)
    }

    /// A coat facing that way, or going by, `far` a picture.
    fn coat(&self, faces: f32, far: f32) -> &Cut {
        if far.abs() > QUICK { Cuts::drawn(&self.coats_by, far * self.k) } else { Cuts::faced(&self.coats, faces, WAYS / 2) }
    }

    fn head(&self, faces: f32, far: f32) -> &Cut {
        if far.abs() > QUICK { Cuts::drawn(&self.heads_by, far * self.k) } else { Cuts::faced(&self.heads, faces, WAYS) }
    }

    fn shade(&mut self, s: &Stage) -> Shade<'_> {
        self.light.resize(s.w * s.h, [255; 4]);
        Shade { light: &mut self.light, shadows: &self.shadows, size: (s.w, s.h), k: s.k, rows: (f32::MAX, 0.0) }
    }
}

static NOTHING: Cut = Cut { middle: (0.0, 0.0), wide: 0, rows: 0, cels: Vec::new() };

/// All of their shadows, where two together are no darker than either.
struct Shade<'a> {
    light: &'a mut Vec<[u8; 4]>,
    shadows: &'a [Cut],
    size: (usize, usize),
    k: f32,
    /// The highest place any of them stands, and the lowest, in pixels.
    rows: (f32, f32),
}

/// How much of the light there is a shadow takes.
const DIM: f32 = 0.56;

impl Shade<'_> {
    /// Somebody's, who stands at `at`.
    fn stamp(&mut self, at: P, far: f32) {
        let cut = if far.abs() > QUICK { Cuts::drawn(self.shadows.get(1..).unwrap_or(&[]), far * self.k) } else { self.shadows.first().unwrap_or(&NOTHING) };
        self.rows = (self.rows.0.min(at.1 * self.k), self.rows.1.max(at.1 * self.k));
        cut.put((at.0 * self.k, at.1 * self.k), self.size, |i, cel, from, n| {
            for (l, keep) in self.light[i..i + n].as_flattened_mut().iter_mut().zip(cel.keep[from..from + n].as_flattened()) {
                *l = (*l).min(*keep);
            }
        });
    }

    fn line(&mut self, a: P, b: P, r: f32) {
        let k = self.k;
        along((a.0 * k, a.1 * k), (b.0 * k, b.1 * k), r * k, Ends::Round, self.size, |i, cover, _| {
            let left = 255 - (cover * DIM * 255.0) as u8;
            self.light[i] = self.light[i].map(|l| l.min(left));
        });
    }

    /// Over the picture, and gone for the next.
    fn laid(self, s: &mut Stage) {
        let [r, g, b] = SHADE.map(u16::from);
        // Four pixels at a time, and most of those have nothing on them.
        let dark: [u16; 16] = std::array::from_fn(|i| [b, g, r, 255][i % 4]);
        // No further from where they stand than the tallest's falls.
        let (reach, row) = (60.0 * self.k, self.size.0 * 4);
        let [from, to] = [self.rows.0 - reach, self.rows.1 + reach].map(|y| y.clamp(0.0, self.size.1 as f32) as usize * row);
        let all = from..to.max(from);
        let light = self.light.as_flattened_mut()[all.clone()].as_chunks_mut::<16>().0;
        for (p, l) in s.pixels_mut()[all].as_chunks_mut::<16>().0.iter_mut().zip(light).filter(|(_, l)| **l != [255; 16]) {
            for i in 0..16 {
                let left = u16::from(l[i]) + (u16::from(l[i]) >> 7);
                p[i] = ((u16::from(p[i]) * left + dark[i] * (256 - left)) >> 8) as u8;
            }
            *l = [255; 16];
        }
    }
}

/// Which way the sun is from them: up on the left, and not high.
const TOWARDS: [f32; 3] = [-0.58, -0.44, 0.686];

fn colored(c: Rgb, k: f32, white: f32) -> [f32; 3] {
    c.map(|v| (f32::from(v) / 255.0 * k + white).clamp(0.0, 1.0))
}

/// How much of a place `d` inside an edge there is, in units.
fn inside(d: f32) -> f32 {
    (d * 3.0 + 0.5).clamp(0.0, 1.0)
}

/// How much sun there's on what's turned (`x`, `y`) and `up`.
fn sunned(x: f32, y: f32, up: f32) -> f32 {
    ((x * TOWARDS[0] + y * TOWARDS[1] + up * TOWARDS[2]) / (x * x + y * y + up * up).sqrt().max(1e-3)).max(0.0)
}

/// A place on a coat facing `faces`: shoulders, a white strap over each, and gold at the ends of them.
fn coat(x: f32, y: f32, faces: f32) -> [f32; 4] {
    if x * x + y * y > 100.0 {
        return [0.0; 4];
    }
    let (sin, cos) = faces.sin_cos();
    let (a, b) = (y * cos - x * sin, x * cos + y * sin);
    // What's turned `a` across and `b` along, as the picture has it.
    let sun = |a: f32, b: f32, up: f32| sunned(b * cos - a * sin, a * cos + b * sin, up);
    let gold = {
        let (u, v) = ((a.abs() - 7.3) / 2.3, b / 3.9);
        let r = (u * u + v * v).sqrt();
        let k = sun(u * a.signum(), v, (1.2 - r * r).max(0.1).sqrt()) * (0.86 + 0.14 * (b * 5.0).cos());
        (colored([0xe0, 0xa4, 0x30], 0.38 + 0.8 * k, (k - 0.75).max(0.0) * 0.9), inside((1.0 - r) * 2.3))
    };
    let cloth = {
        let (u, v) = (a / 8.6, b / 5.1);
        let r = (u * u + v * v).sqrt();
        let k = sun(u * 0.6, v, (1.15 - r * r).max(0.08).sqrt());
        let strap = inside(0.75 - (a.abs() - 3.7).abs());
        let red = colored([0xc8, 0x18, 0x30], 0.34 + 0.86 * k, (k - 0.8).max(0.0) * 0.5);
        let white = colored([250, 246, 236], 0.5 + 0.5 * k, 0.0);
        (std::array::from_fn(|i| lerp(red[i], white[i], strap)), inside((1.0 - r) * 5.1))
    };
    over(gold, cloth)
}

/// A place on a head facing `faces`: a tall hat's top, its peak out in front, and a plume that's most of what there is to see.
fn head(x: f32, y: f32, faces: f32) -> [f32; 4] {
    let far = x * x + y * y;
    if far > 64.0 {
        return [0.0; 4];
    }
    let (sin, cos) = faces.sin_cos();
    let (a, b) = (y * cos - x * sin, x * cos + y * sin);
    let hat = {
        let r = (a * a + (b - 0.3) * (b - 0.3)).sqrt();
        // The peak shines; there's a gold band behind it.
        let peak = inside(1.0 - (a / 5.6).hypot((b - 0.6) / 7.2)) * inside(b - 2.0);
        let band = inside(0.55 - (r - 5.2).abs());
        let k = sunned(x, y, 2.4);
        let c = if peak > 0.0 && r > 5.7 { colored([34, 30, 48], 0.6 + 0.7 * k, (k - 0.7).max(0.0) * 1.4) } else { colored(if band > 0.5 { [0xe0, 0xa4, 0x30] } else { [40, 36, 70] }, 0.5 + 0.7 * k, 0.0) };
        (c, inside(5.7 - r).max(peak))
    };
    let plume = {
        // Feathers, fanned out from the middle: ragged at the edge, and each with a side that's in the sun.
        let round = (y + 0.3).atan2(x + 0.2);
        let r = ((x + 0.2) * (x + 0.2) + (y + 0.3) * (y + 0.3)).sqrt();
        let edge = 5.7 + 0.45 * (round * 7.0 + 0.6).sin() + 0.35 * (round * 12.0 + 2.0).sin();
        let k = (r / edge).min(1.0);
        let strand = 0.32 * (round * 12.0 + r * 0.9 + 2.0).cos() * k;
        let (nx, ny) = (round.cos() * k - round.sin() * strand, round.sin() * k + round.cos() * strand);
        let sun = sunned(nx, ny, (1.12 - k * k).max(0.05).sqrt());
        let shade = [0.70, 0.70, 0.84];
        let warm = [1.0, 0.99, 0.95];
        let much = smooth(0.12 + 1.0 * sun);
        (std::array::from_fn(|i| lerp(shade[i], warm[i], much)), inside(edge - r))
    };
    over(plume, hat)
}

/// One thing over another, each with how much of it there is.
fn over((c, a): ([f32; 3], f32), (d, b): ([f32; 3], f32)) -> [f32; 4] {
    let all = a + b * (1.0 - a);
    let mix = |i: usize| if all > 0.0 { (c[i] * a + d[i] * b * (1.0 - a)) / all } else { 0.0 };
    [mix(0), mix(1), mix(2), all]
}

/// A place in somebody's shadow, from where they stand: the taller what casts it is, the softer it falls.
fn shadow(x: f32, y: f32) -> [f32; 4] {
    let cast = |tall: f32, side: f32| (SUN.0 * tall + side, SUN.1 * tall);
    let part = |a: P, b: P, r: f32, soft: f32| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let k = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(1e-3)).clamp(0.0, 1.0);
        let (ox, oy) = (x - a.0 - dx * k, y - a.1 - dy * k);
        smooth((r + soft - (ox * ox + oy * oy).sqrt()) / (2.0 * soft))
    };
    let legs = part(cast(0.0, -3.2), cast(30.0, -2.6), 1.9, 0.6).max(part(cast(0.0, 3.2), cast(30.0, 2.6), 1.9, 0.6));
    let all = legs.max(part(cast(24.0, 0.0), cast(46.0, 0.0), 4.6, 0.7)).max(part(cast(48.0, -4.4), cast(48.0, 4.4), 4.0, 0.9)).max(part(cast(54.0, 0.0), cast(76.0, 0.0), 4.8, 1.6));
    [0.0, 0.0, 0.0, all * DIM]
}

// --- The field -------------------------------------------------------------------------------------------------------------------------------

/// The field, in as many pieces as there are stripes, and all of it in one.
struct Field {
    /// Pixels a unit.
    k: f32,
    /// What shows of what each was lifted with, ragged at its ends: its soil, and what of that's still in the dark under the grass.
    soil: Vec<[Path; 2]>,
    /// What's painted on it, whole and by the stripe; and the chalk it's painted in, and where that is.
    word: Path,
    parts: Vec<Path>,
    chalk: Option<(Sheet, [f32; 4])>,
    /// Its grass, a place a pixel, blue first: as it is, and as it is going by. There are some rows more of it at each picture, from both its
    /// ends, until they meet.
    wide: usize,
    tall: usize,
    grass: Vec<[u8; 4]>,
    going: Vec<[u8; 4]>,
    grown: usize,
}

impl Field {
    /// With `word` painted across the top of it; without one, it's a set's, and has no blades either.
    fn new(word: &str, k: f32) -> Field {
        let [x, y, w, h] = FIELD;
        let left = |i: usize| x + i as f32 * STRIPE;
        let soil = (0..STRIPES)
            .map(|i| {
                [(12.0, 0u32), (5.0, 40)].map(|(deep, which)| {
                    let ragged = |end: u32, from: f32, way: f32| {
                        let n = 9;
                        let edge = |k: usize| from + way * deep * (0.35 + 0.65 * chance(i as u32 * 7 + end + which, k as u32));
                        Path::of((0..=n).map(|k| (left(i) + k as f32 / n as f32 * STRIPE, edge(k))).chain([(left(i + 1), from - way * 0.5), (left(i), from - way * 0.5)]).collect())
                    };
                    ragged(1, y, -1.0).and(ragged(2, y + h, 1.0))
                })
            })
            .collect();
        let (mut painted, mut parts, mut chalk) = (Path::default(), Vec::new(), None);
        if !word.is_empty() {
            let (set, cap) = fitted(&PAINTED, word, 92.0, 30.0, 540.0, 0.03);
            painted = set.path().moved(&put(320.0 - set.wide * cap / 2.0, 87.0 - cap / 2.0, cap, 0.0));
            parts = (0..STRIPES).map(|i| between(&painted, left(i), left(i + 1))).collect();
            let [l, t, r, b] = painted.bounds();
            if (0.0..2000.0).contains(&(r - l)) && (0.0..600.0).contains(&(b - t)) {
                let (w, h) = ((r - l).ceil() + 4.0, (b - t).ceil() + 4.0);
                chalk = Some((Sheet::new(w as usize, h as usize, |x, y| chalked(x as u32, y as u32)), [l - 2.0, t - 2.0, w, h]));
            }
        }
        let (wide, tall) = ((w * k).round() as usize, (h * k).round() as usize);
        let blank = vec![[0, 0, 0, 255]; wide * tall];
        Field { k, soil, word: painted, parts, chalk, wide, tall, going: blank.clone(), grass: blank, grown: 0 }
    }

    /// So many more rows of it.
    fn grow(&mut self, rows: usize) {
        let plain = self.chalk.is_none();
        for n in self.grown..self.grown.saturating_add(rows).min(self.tall) {
            // The last, the first, the last but one.
            let row = if n % 2 == 0 { self.tall - 1 - n / 2 } else { n / 2 };
            let (grass, going) = (&mut self.grass[row * self.wide..][..self.wide], &mut self.going[row * self.wide..][..self.wide]);
            if plain {
                grass.iter_mut().zip(going).enumerate().for_each(|(i, (p, by))| {
                    let [r, g, b] = if pale(((i as f32 + 0.5) / self.k / STRIPE) as usize + 1) { [0x61, 0xaf, 0x4e] } else { [0x47, 0x94, 0x3c] };
                    (*p, *by) = ([b, g, r, 255], [b, g, r, 255]);
                });
            } else {
                grown(row as f32 / self.k, self.k, grass, going);
            }
        }
        self.grown = self.grown.saturating_add(rows).min(self.tall);
    }

    /// The lines between its stripes, each as fine as it is, going with the one of the two that comes down the picture.
    fn lines(&self, s: &mut Stage, camera: &Aloft, mown: bool) {
        let [x, y, _, h] = FIELD;
        let (wide, k) = (s.w, s.k);
        let chalk = u32::from_le_bytes([CHALK[2], CHALK[1], CHALK[0], 255]);
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for i in 1..STRIPES {
            let half = if i * 2 == STRIPES { 1.9 } else { 0.85 } * camera.close * k;
            let m = camera.over(if way(i, mown) > 0.0 { i } else { i - 1 }, 0.0);
            let ((ax, ay), (bx, by)) = (m.at((x + i as f32 * STRIPE, y)), m.at((x + i as f32 * STRIPE, y + h)));
            let (from, to) = ((ay * k).clamp(0.0, 1e4) as usize, (by * k).clamp(0.0, 1e4) as usize);
            for (row, px) in px.chunks_exact_mut(wide).enumerate().take(to).skip(from) {
                let middle = (ax + (bx - ax) * ((row as f32 + 0.5) / k - ay) / (by - ay).max(1.0)) * k;
                let first = (middle - half - 0.5).clamp(0.0, wide as f32) as usize;
                for (i, p) in px[first..].iter_mut().take(6).enumerate() {
                    let much = (half + 0.5 - ((first + i) as f32 + 0.5 - middle).abs()).clamp(0.0, 1.0);
                    *p = between_two(u32::from_le_bytes(*p), chalk, (much * 128.0) as u32).to_le_bytes();
                }
            }
        }
    }

    /// What there is of it in the picture, up to 32 pixels of a row at a time: they're straight along a row of the field too, near enough.
    fn turf(&self, s: &mut Stage, camera: &Aloft, still: bool, far: [f32; STRIPES]) {
        const RUN: usize = 32;
        let [x, y, w, h] = FIELD;
        let (wide, k) = (s.w, 1.0 / s.k);
        let px = s.pixels_mut().as_chunks_mut::<4>().0;
        for (i, far) in far.iter().enumerate().take(if still { 1 } else { STRIPES }) {
            let grass = if far.abs() > 5.0 { &self.going } else { &self.grass };
            let Map([a, b, c, d, e, f]) = camera.over(i, 0.0).inverse();
            for (row, px) in px.chunks_exact_mut(wide).enumerate() {
                let v = (row as f32 + 0.5) * k;
                let at = |u: f32| (a * u + b * v + c - x, d * u + e * v + f - y);
                if !(-60.0..h + 60.0).contains(&at(320.0).1) {
                    continue;
                }
                let edge = |fx: f32| ((fx - b * v - c) / a / k + 0.5).clamp(0.0, wide as f32) as usize;
                // One over the next, so that there's nothing between two of them.
                let (from, end) = if still { (0, wide) } else { (edge(x + i as f32 * STRIPE), (edge(x + (i + 1) as f32 * STRIPE) + 1).min(wide)) };
                for (n, px) in px[from..end.max(from)].chunks_mut(RUN).enumerate() {
                    let u = ((from + n * RUN) as f32 + 0.5) * k;
                    let (fx, fy) = (at(u).0, at(u + px.len() as f32 / 2.0 * k).1);
                    if !(0.0..w).contains(&fx) || !(0.0..h).contains(&fy) {
                        continue;
                    }
                    let Some(line) = grass.get((fy * self.k) as usize * self.wide..).and_then(|g| g.get(..self.wide)) else { continue };
                    // In 65536ths, which is quicker.
                    let (mut at, step) = ((fx * self.k * 65536.0) as usize, (a * k * self.k * 65536.0) as usize);
                    for p in px {
                        *p = line[(at >> 16).min(line.len() - 1)];
                        at += step;
                    }
                }
            }
        }
    }
}

/// What of `path` is between two places across.
fn between(path: &Path, left: f32, right: f32) -> Path {
    let mut out = Path::default();
    for run in &path.runs {
        let mut run = run.clone();
        for (edge, way) in [(left, 1.0), (right, -1.0)] {
            let far = |p: P| (p.0 - edge) * way;
            let mut kept = Vec::with_capacity(run.len() + 4);
            for i in 0..run.len() {
                let (a, b) = (run[i], run[(i + 1) % run.len()]);
                if far(a) >= 0.0 {
                    kept.push(a);
                }
                if (far(a) >= 0.0) != (far(b) >= 0.0) {
                    kept.push((edge, lerp(a.1, b.1, far(a) / (far(a) - far(b)))));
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

/// A row of the grass, `y` down the field and `k` places to a unit, as it is and as it is going by: blades, laid along the stripe; where it's
/// grown thick or thin or yellow; the way each stripe was rolled; and the sun, late and low from up on the left.
fn grown(y: f32, k: f32, grass: &mut [[u8; 4]], going: &mut [[u8; 4]]) {
    // What changes slowly is worked out here and there, and straight on in between.
    const EACH: usize = 16;
    let slow = |i: usize| {
        let fx = i as f32 / k;
        let patch = 0.28 * (fx * 0.017 + 2.0 * (y * 0.011).sin()).sin() * (y * 0.014 + (fx * 0.031).sin()).cos() + 0.1 * (fx * 0.063 + y * 0.041).sin();
        let sun = (1.0 - fx.hypot(y) / 800.0).clamp(0.0, 1.0);
        let corner = ((fx - 384.0) / 350.0).abs().powi(4) + ((y - 300.0) / 270.0).abs().powi(4);
        let bright = (1.0 + patch * 0.16) * (1.0 - 0.10 * corner.min(1.6)) * (0.95 + 0.10 * sun);
        [bright * (1.0 + 0.02 * sun), bright * (1.0 + 0.10 * sun), bright * (0.98 + 0.24 * sun + (patch * 0.28).max(0.0))]
    };
    let mut from = slow(0);
    let row = (y * k) as u32;
    for (n, (grass, going)) in grass.chunks_mut(EACH).zip(going.chunks_mut(EACH)).enumerate() {
        let to = slow((n + 1) * EACH);
        for (i, (p, by)) in grass.iter_mut().zip(going).enumerate() {
            let x = n * EACH + i;
            let fx = (x as f32 + 0.5) / k;
            let base = if pale((fx / STRIPE) as usize + 1) { LIGHT } else { DARK };
            let across = (fx / STRIPE).fract() * 2.0 - 1.0;
            let long = (row + (chance(x as u32, 5) * 9.0) as u32) / 6;
            let blade = chance(x as u32 + 7, long) - 0.5;
            let speck = chance(x as u32 * 3 + 1, row + 900) - 0.5;
            // The roller leaves each a little higher on one side than on the other.
            let rolled = 1.0 - across * 0.035 - across * across * across * across * 0.05;
            let streak = chance(x as u32, 31) - 0.5;
            let far = i as f32 / EACH as f32;
            let of = |much: f32| -> [u8; 4] {
                let c = |c: usize, i: usize| (f32::from(base[c]) * lerp(from[i], to[i], far) * much).clamp(0.0, 255.0) as u8;
                [c(2, 0), c(1, 1), c(0, 2), 255]
            };
            *p = of(rolled + blade * 0.18 + speck * 0.09);
            *by = of(rolled + streak * 0.11);
        }
        from = to;
    }
}

/// A place in what's painted on it: chalk, on the blades, and here and there the grass through it.
fn chalked(x: u32, y: u32) -> (Rgb, f32) {
    let blade = chance(x + 7, (y + (chance(x, 5) * 9.0) as u32) / 6);
    let speck = chance(x * 3 + 1, y + 900);
    let k = 0.94 + 0.06 * blade + 0.03 * speck;
    (CHALK.map(|c| (f32::from(c) * k).min(255.0) as u8), if blade * 0.6 + speck * 0.4 < 0.17 { 0.55 } else { 0.96 })
}
