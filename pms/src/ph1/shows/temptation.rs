//! Temptation: a mouse meets himself, in a black hood, in a cold room, and they look at each other. The one who's as he always is has a good
//! intention, over them, in the letters such pictures have always had; the one in the hood has the other idea, under them, and it's the shorter.
//!
//! It's one picture and one slow move of the camera. Nothing's drawn round, nothing glows, and nobody smiles.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use pms_draw::solid::{Face, Mesh, Rgb, Takes, V3, add, bend_of, bent_normal, color, cross, dot, mul, norm, shade, sub};

use super::super::house::Span;
use super::super::live::{self, Camera, Shot, lamp, length};
use super::super::look::{LOUD, cast_for};
use super::super::place::BAND;
use super::super::show::{News, Show};
use crate::feed::motion::ease::{hop, lerp, smooth, span};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::letters::{Word, word};
use crate::feed::motion::sheet::Sheet;
use crate::feed::motion::{How, Paint, Stage};
use crate::feed::pic::Rect;
use crate::feed::safe;
use crate::feed::shape::Map;
use crate::lang::ph1 as t;
use crate::mice::cast::{Level, Xf, built};
use crate::mice::worn::{Tailor, Worn, joints};
use crate::mice::{Detail, FUR, Mouse, Prop, Squeak, paws, rest};

/// How long before the cut it's on, and how long after.
const BEFORE: f32 = 1.5;
const AFTER: f32 = 2.1;
/// The one in the hood says his line on the first beat there is after this; and here if there's none.
const SAYS: (f32, f32) = (-0.30, 0.22);

pub(in super::super) struct Temptation {
    /// How finely the mice are made: a set's hardly need any of it.
    level: Level,
    /// What's behind them, as the stage has its pixels.
    room: Vec<u8>,
    /// The hood, which never moves: none of the rest of him does but his face.
    hood: Mesh,
    /// What they say, for the seed it was picked by; and each line of it as a picture.
    pair: Option<(u32, [String; 2])>,
    lines: [Option<Sheet>; 2],
    /// When the second was said, and on which beat it was before that.
    said: Option<f32>,
    beat: Option<u32>,
}

pub(in super::super) fn new(small: bool) -> Temptation {
    Temptation { level: if small { Level::Mid } else { Level::Face }, room: Vec::new(), hood: Mesh::new(), pair: None, lines: [None, None], said: None, beat: None }
}

impl Show for Temptation {
    fn can(&self, _: &News) -> bool {
        true
    }

    fn span(&self, _: &News) -> Span {
        Span { before: BEFORE, after: AFTER, covers: (-BEFORE, AFTER) }
    }

    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, at: f32, news: &News) {
        let said = self.says(at, news);
        if self.room.len() != s.pixels().len() {
            self.room = room(s.w, s.h);
        }
        if self.hood.is_empty() {
            self.hood = sewn();
            camera.anew();
        }
        s.pixels_mut().copy_from_slice(&self.room);
        let near = smooth((at + BEFORE) / (BEFORE + AFTER));
        let looks = Looks::at(at, said, news.cue.kick);
        let mut moving = himself(&looks, self.level);
        moving.extend(the_other(&looks, self.level));
        // The lamp that's behind them is the song's.
        let beat = 1.0 + 0.16 * news.cue.kick;
        // Far enough off, and aimed high enough, for the point of the hood to be under what's written over it: on a set nothing's to be read.
        let (off, up) = if s.small() { (1.07, 0.0) } else { (1.11, 0.038) };
        let shot = Shot {
            cam: live::looks([lerp(-0.10, 0.06, near), 0.80 + up, off * lerp(-2.62, -2.38, near)], [lerp(0.035, 0.05, near), 0.862 + up, 0.0], 20.0),
            fixed: &self.hood,
            moving,
            mice: Vec::new(),
            around: [[0.20, 0.26, 0.38], [0.18, 0.22, 0.32], [0.30, 0.36, 0.50], [0.05, 0.06, 0.10], [0.20, 0.26, 0.40], [0.22, 0.26, 0.36]],
            sun: None,
            front: [0.0; 3],
            floor: None,
            shadow: None,
            lamps: vec![
                lamp([-1.5, 2.2, -1.7], [0.1, 0.80, 0.0], [200, 218, 255], 1.45, 40.0, 12.0),
                lamp([-0.2, 1.6, 1.6], [0.0, 0.9, 0.0], [170, 205, 255], 6.0 * beat, 40.0, 12.0),
            ],
            beams: 0,
            haze: 0.0,
            fog: None,
            screens: [None, None],
            dots: Vec::new(),
        };
        camera.film(s, &shot);
        s.corners(0.42);
        self.words(s, said, news);
    }
}

impl Temptation {
    /// When the second line was said, if it has been by `at`.
    fn says(&mut self, at: f32, news: &News) -> Option<f32> {
        // Time's gone back, or it was never asked: as it'd have been.
        if self.said.is_some_and(|s| at < s) {
            (self.said, self.beat) = (None, None);
        }
        let fell = self.beat.is_some_and(|b| b != news.cue.beat);
        self.beat = Some(news.cue.beat);
        if self.said.is_none() && at >= SAYS.0 && (fell || at >= SAYS.1) {
            self.said = Some(at.min(SAYS.1));
        }
        self.said
    }

    /// What they say, over all of it.
    fn words(&mut self, s: &mut Stage, said: Option<f32>, news: &News) {
        // Picked once: what's true of the song at its start may not be a moment later.
        if self.pair.as_ref().is_none_or(|(seed, _)| *seed != news.seed) {
            self.pair = Some((news.seed, pair(news)));
            self.lines = [None, None];
        }
        let Some((_, texts)) = &self.pair else { return };
        for (i, (text, line)) in texts.iter().zip(&mut self.lines).enumerate() {
            if i == 1 && said.is_none() {
                continue;
            }
            let line = line.get_or_insert_with(|| captioned(text, s.w, s.k, s.small()));
            let tall = line.h as f32 / s.k;
            // At the top and the foot of what's title safe, but for the room round them; or of a set, all of it.
            let (top, foot) = if s.small() { (10.0, 470.0) } else { (SAFE.y as f32 - ROOM + EDGE, SAFE.bottom() as f32 + ROOM - EDGE) };
            s.sheet(line, [0.0, if i == 0 { top } else { foot - tall }, s.wide(), tall], &Map::ID, How::Over, 1.0);
        }
    }
}

/// What the one says and the other does: whichever's true of this song.
fn pair(news: &News) -> [String; 2] {
    let whole = |a: &str, b: &str| [a.to_string(), b.to_string()];
    let bass = news.bands[..4].iter().sum::<f32>() / 4.0;
    let long = news.long.filter(|l| (100.0..900.0).contains(l));
    let mut all = vec![whole(t::ME_BED.t(), t::ALSO_ME_AGAIN.t()), whole(t::ME_WORK.t(), t::ALSO_ME_GOOD_PART.t())];
    if let Some(l) = long {
        all.push([t::ME_ONLY.with(&[("n", &((l / 60.0).round() as u32))]), t::ALSO_ME_AN_HOUR.with(&[("n", &((3600.0 / l) as u32))])]);
    }
    if bass > 0.5 {
        all.push(whole(t::ME_NEIGHBORS.t(), t::ALSO_ME_BASS.t()));
    }
    let i = ((news.chance(5) * all.len() as f32) as usize).min(all.len() - 1);
    all.swap_remove(i)
}

/// Where what they say is.
const SAFE: Rect = safe::title(640, 480);
/// How wide the black edge of its letters is; and how much there is round them on a sheet of it: that, and a little over.
const EDGE: f32 = 3.4;
const ROOM: f32 = EDGE + 2.0;

/// `text` as such pictures have it: heavy white capitals with a black edge, across the middle, on as many lines as it's biggest on, for a picture
/// `w` pixels wide at `k` a unit, or a `set`'s.
fn captioned(text: &str, w: usize, k: f32, set: bool) -> Sheet {
    let cast = cast_for(text, &LOUD);
    // How wide it goes, and how tall its capitals at most; under how tall they'd be on one line it goes on two, and how tall at most then.
    let (wide, most, small, two_most) = if set { (w as f32 / k - 36.0, 42.0, 30.0, 36.0) } else { (SAFE.w as f32 - 2.0 * EDGE, 38.0, 26.0, 31.0) };
    let fits = |line: &str| -> (Rc<Word>, f32) { let w = word(cast, line, 0.03); let cap = (wide / w.wide.max(0.1)).min(most); (w, cap) };
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut lines = vec![fits(&words.join(" "))];
    if lines[0].1 < small {
        for i in 1..words.len() {
            let two = [fits(&words[..i].join(" ")), fits(&words[i..].join(" "))];
            let cap = two[0].1.min(two[1].1).min(two_most);
            if cap > lines[0].1 {
                lines = two.into_iter().map(|(w, _)| (w, cap)).collect();
            }
        }
    }
    let cap = lines[0].1;
    let gap = cap * 0.30;
    let tall = lines.len() as f32 * cap + (lines.len() - 1) as f32 * gap + ROOM * 2.0;
    let mut all = Path::default();
    for (i, (l, _)) in lines.iter().enumerate() {
        all = all.and(l.path().moved(&put((w as f32 / k - l.wide * cap) / 2.0, ROOM + i as f32 * (cap + gap), cap, 0.0)));
    }
    let mut edge = all.clone();
    for i in 0..20 {
        let (sn, c) = (i as f32 / 20.0 * TAU).sin_cos();
        edge = edge.and(all.moved(&Map::shift(EDGE * c, EDGE * sn)));
    }
    // How much there is of each, from a picture of it white on black.
    let h = (tall * k).ceil() as usize;
    let drawn = |p: &Path| -> Vec<f32> {
        let mut s = Stage::new(w, h);
        // Its units are of a picture 480 of them tall, which this isn't.
        s.fill(p, &put(0.0, 0.0, k / s.k, 0.0), [255, 255, 255]);
        s.pixels().as_chunks::<4>().0.iter().map(|p| f32::from(p[0]) / 255.0).collect()
    };
    let (ink, black) = (drawn(&all), drawn(&edge));
    Sheet::new(w, h, |x, y| { let i = y * w + x; ([(ink[i] * 255.0) as u8; 3], black[i].max(ink[i])) })
}

/// A cold wall, out of focus, and what light there is on it.
fn room(w: usize, h: usize) -> Vec<u8> {
    let mut s = Stage::new(w, h);
    s.ground(Paint::Along((0.0, 0.0), (0.0, 480.0), &[(0.0, [44, 52, 70]), (0.55, [62, 71, 92]), (1.0, [34, 40, 56])]));
    s.fill(&Path::rect(0.0, 0.0, s.wide(), 480.0), &Map::ID, Paint::Round((s.wide() * 0.50, 205.0), 360.0, &[(0.0, [106, 120, 150]), (1.0, [56, 65, 85])]).much(0.42));
    s.pixels().to_vec()
}

/// What each of them does with his face, at a moment.
struct Looks {
    plain: Squeak,
    hooded: Squeak,
    /// How far down the good one's lids are, in percent: the other's never move.
    lids: u8,
}

/// How far down the other's are.
const SLY: f32 = 37.0;

impl Looks {
    /// `at` seconds after the cut, the other's line said at `said`; a kick makes a nose twitch.
    fn at(at: f32, said: Option<f32>, kick: f32) -> Looks {
        let [mut a, mut b] = stand();
        let since = said.map_or(-1.0, |s| at - s);
        // It works on him: his ears go down, and then his lids, till he's looking just as the other is.
        let (sinks, gone) = (smooth(span(since, 0.35, 0.90)), smooth(span(since, 0.95, 0.75)));
        a.ears = lerp(0.5, -0.80, sinks);
        a.blink = smooth(hop(span(at, -1.02, 0.20)) * 1.3).max(smooth(hop(span(since, 0.12, 0.18)) * 1.3)).min(1.0);
        a.nod = 0.012 * kick + 0.02 * gone;
        a.jaw = 0.10 * hop(span(since, 0.10, 0.5));
        // He says it as shortly as it's written, and then nods, once.
        let say = |from: f32, long: f32, wide: f32| wide * hop(span(since, from, long));
        b.jaw = say(0.0, 0.16, 0.34) + say(0.17, 0.13, 0.22) + say(0.31, 0.24, 0.40);
        b.nod = 0.045 * hop(span(since, 1.05, 0.8)) + 0.006 * kick;
        Looks { plain: a, hooded: b, lids: lerp(4.0, SLY, gone) as u8 }
    }
}

/// The tip of a mouse's nose, on its head; and how far there is from the one's to the other's.
const TIP: V3 = [0.0, 0.757, -0.372];
const APART: f32 = 0.078;

/// How each of them stands: he who's as he always is, his paws together, and the other.
fn stand() -> [Squeak; 2] {
    let mut a = rest([0.0; 3], -1.30);
    let mut b = rest([0.0; 3], 1.06);
    b.ears = -1.0;
    paws::arms_of(&mut a, paws::both(paws::CLASP));
    paws::arms_of(&mut b, paws::both(paws::REST));
    // Nose to nose, and never touching: with room for another nose between them.
    for (q, x) in [(&mut a, -APART / 2.0), (&mut b, APART / 2.0)] {
        let nose = joints(q).head.p(TIP);
        q.at = [x - nose[0], 0.0, -nose[2]];
    }
    [a, b]
}

/// Where `p`, a place in the world, is in `x`, which only turns it, moves it and makes it so much bigger.
fn within(x: &Xf, p: V3) -> V3 {
    let d = sub(p, x.t);
    let col = |j: usize| [x.m[0][j], x.m[1][j], x.m[2][j]];
    std::array::from_fn(|j| dot(col(j), d) / dot(col(j), col(j)).max(1e-9))
}

fn middle(f: &Face) -> V3 {
    mul(f.pts.iter().fold([0.0; 3], |a, p| add(a, *p)), 0.25)
}

/// `f` in `n` by `n` pieces, each facing as that part of it did: for what's painted on it to go from one to the next.
fn split(f: &Face, n: usize) -> impl Iterator<Item = Face> {
    let (f, (tu, tv), k) = (*f, bend_of(f), 1.0 / n as f32);
    let at = move |u: f32, v: f32| -> V3 { std::array::from_fn(|i| lerp(lerp(f.pts[0][i], f.pts[1][i], u), lerp(f.pts[3][i], f.pts[2][i], u), v)) };
    let bend = if let Takes::Bent(b) = f.mat.takes { b.map(|v| v * k) } else { [0.0; 2] };
    (0..n * n).map(move |i| {
        let (u, v) = ((i % n) as f32 * k, (i / n) as f32 * k);
        let pts = [at(u, v), at(u + k, v), at(u + k, v + k), at(u, v + k)];
        Face { pts, n: bent_normal(f.n, tu, tv, u + k / 2.0, v + k / 2.0), mat: f.mat.bent(bend), obj: pts, id: f.id }
    })
}

/// The one with the good intention: as much of him as there's room for.
fn himself(looks: &Looks, level: Level) -> Mesh {
    let m = Mouse { pose: looks.plain, fur: FUR, detail: Detail::Face, props: vec![Prop::Sweatband(BAND), Prop::Lids(looks.lids)] };
    let mut all = built(&m, level, true);
    all.retain(|f| f.pts.iter().any(|p| p[1] > 0.38));
    all
}

/// The hood on the other, as it's lit in there: once, for as long as it's on.
fn sewn() -> Mesh {
    let [_, q] = stand();
    let m = Mouse { pose: q, fur: FUR, detail: Detail::Face, props: vec![Prop::Worn(Worn { id: 400, with: [0; 4], sew: hood })] };
    let mut all = built(&m, Level::Face, true);
    let from = all.iter().position(|f| f.mat.color == MARK).map_or(all.len(), |i| i + 1);
    all.split_off(from)
}

/// The other: his face, as much as there's light on it in there.
fn the_other(looks: &Looks, level: Level) -> Mesh {
    let q = &looks.hooded;
    let m = Mouse { pose: *q, fur: FUR, detail: Detail::Face, props: vec![Prop::Sweatband(BAND), Prop::Lids(SLY as u8)] };
    let all = built(&m, level, true);
    let head = joints(q).head;
    let mut seen = Mesh::with_capacity(all.len() * 2);
    for f in &all {
        let p = within(&head, middle(f));
        if p[1] < 0.66 || p[1] > 0.985 || p[0].abs() > 0.215 || p[2] > 0.0 {
            continue;
        }
        if !f.mat.lit {
            seen.push(*f);
            continue;
        }
        // The further in, the less light there is.
        let long = length(sub(f.pts[2], f.pts[0]));
        seen.extend(split(f, if long > 0.030 { 3 } else if long > 0.014 { 2 } else { 1 }).map(|mut f| {
            let p = within(&head, middle(&f));
            let k = lerp(1.12, 0.03, smooth(span(p[2], -0.31, 0.22))) * lerp(1.0, 0.62, smooth(span(p[1], 0.87, 0.09)));
            f.mat.color = shade(f.mat.color, k);
            f
        }));
    }
    seen
}

/// What tells where a mouse ends and his hood begins, in a list of both.
const MARK: Rgb = [1, 2, 3];
/// His hood, black but for what the light makes of it; and its edge, which is turned over and stitched.
const CLOTH: Rgb = [36, 38, 46];
const HEM: Rgb = [104, 109, 126];

/// How the hood goes from its edge, before his brow, to the seam down the back of it: how far back, how wide, how high.
const ALONG: [(f32, [f32; 3]); 8] = [
    (0.00, [-0.190, 0.218, 1.082]),
    (0.12, [-0.150, 0.250, 1.142]),
    (0.28, [-0.080, 0.276, 1.206]),
    (0.45, [0.010, 0.286, 1.248]),
    (0.62, [0.105, 0.272, 1.236]),
    (0.78, [0.190, 0.222, 1.176]),
    (0.90, [0.245, 0.134, 1.100]),
    (1.00, [0.268, 0.014, 1.020]),
];

/// Where that is, `s` of the way.
fn station(s: f32) -> [f32; 3] {
    let i = ALONG.iter().position(|a| a.0 >= s).unwrap_or(ALONG.len() - 1).max(1);
    let at = |i: usize| ALONG[i.min(ALONG.len() - 1)];
    let (a, b) = (at(i - 1), at(i));
    let (p, n) = (at(i.saturating_sub(2)).1, at(i + 1).1);
    let u = ((s - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    std::array::from_fn(|j| 0.5 * (2.0 * a.1[j] + (b.1[j] - p[j]) * u + (2.0 * p[j] - 5.0 * a.1[j] + 4.0 * b.1[j] - n[j]) * u * u + (3.0 * a.1[j] - p[j] - 3.0 * b.1[j] + n[j]) * u * u * u))
}

/// A place on the hood, `s` of the way back from its edge and `v` across it, from his left shoulder (-1) over his head to his right; and how deep
/// in a fold that is, 0 on top of one and 1 at its bottom.
fn on_hood(s: f32, v: f32) -> (V3, f32) {
    let ([mut z, w, h], u) = (station(s), v.abs());
    let side = -v.signum();
    const EYES: f32 = 0.87;
    // Over his head it's an arch that comes to a soft point; under that it hangs, and out over his shoulders.
    let down = ((u - 0.56) / 0.44).clamp(0.0, 1.0);
    let (sn, cs) = ((u / 0.56).min(1.0) * FRAC_PI_2).sin_cos();
    let front = (1.0 - s / 0.34).clamp(0.0, 1.0);
    let (mut x, mut y) = (w * sn.powf(0.90), EYES + (h - EYES) * (cs - lerp(0.15, 0.80, smooth(span(s, 0.04, 0.30))) * sn * (1.0 - sn).powi(2)).max(0.0));
    if down > 0.0 {
        y = lerp(EYES, 0.575 + 0.02 * s, down);
        x = w * (1.0 + 0.10 * down * down) * lerp(1.0, 0.22, front * smooth(down));
        z += lerp(0.0, -0.062, front) * smooth(down);
        // Down his back it falls straight from the back of his head.
        x = x.max(0.22 * down * smooth(span(s, 0.75, 0.25)) * (1.0 - s));
    }
    // What's under it on each side is an ear, folded down.
    let ear = 0.020 * (-((x - 0.20) / 0.07).powi(2) - ((y - 1.03) / 0.07).powi(2) - ((z - 0.05) / 0.09).powi(2)).exp();
    // Its folds are round on top and sharp at the bottom: they fall from its point, further apart as they go; and from under his chin it's pulled
    // up and back.
    let fold = |x: f32| (1.0 - ((x * 0.5).sin().powi(2) + 0.010).sqrt()).max(0.0).powf(1.3);
    let off = smooth(span(s, 0.02, 0.14));
    let falls = (s - 0.42).atan2((u + 0.12) * 0.75);
    let drapes = (0.037 * off * smooth(span(u, 0.16, 0.60)), fold(falls * 18.0 + 1.3 * (falls * 6.0).sin() + 0.2));
    let chin = (0.95 - u).atan2(s + 0.10);
    let pulled = (0.014 * off * hop(span(u, 0.40, 0.55)) * (1.0 - smooth(span(s, 0.35, 0.35))), fold(chin * 15.0 + 0.5));
    let (mut by, mut deep) = (ear, 0.0);
    for (much, k) in [drapes, pulled] {
        by += much * (0.30 - k);
        deep += k * k * much / 0.026;
    }
    let out = norm([x / 0.09, (y - EYES) / 0.12 * (1.0 - down), (z - 0.03) / 0.07]);
    ([side * (x + out[0] * by).max(0.0), y + out[1] * by, z + out[2] * by], deep.min(1.0))
}

/// The hood, and what of the rest of it there is to see.
fn hood(t: &mut Tailor) {
    const ROWS: usize = 60;
    const ACROSS: usize = 96;
    let (head, torso) = (t.j.head, t.j.torso);
    t.flat([[0.0; 3], [1e-3, 0.0, 0.0], [0.0, 1e-3, 0.0], [0.0, 1e-3, 0.0]], [0.0, 0.0, 1.0], color(MARK));
    // It goes with his head over his shoulders, and with those where it lies on them.
    let worn = |p: V3| -> V3 { let k = smooth(span(p[1], 0.60, 0.14)); let (a, b) = (torso.p(p), head.p(p)); std::array::from_fn(|i| lerp(a[i], b[i], k)) };
    // Closer rows at its edge.
    let back = |r: usize| { let k = r as f32 / ROWS as f32; lerp(k, k * k, 0.35) };
    let all: Vec<Vec<(V3, f32)>> = (0..=ROWS).map(|r| (0..=ACROSS).map(|i| on_hood(back(r), i as f32 / ACROSS as f32 * 2.0 - 1.0)).collect()).collect();
    let rows: Vec<Vec<V3>> = all.iter().map(|r| r.iter().map(|(p, _)| worn(*p)).collect()).collect();
    t.cloth(&rows, false, |r, i| cloth(&rows, r, i, (all[r][i].1 + all[r + 1][i + 1].1) * 0.5));
    // Its inside, which is only dark, and as fine as that needs: a little further in, or it'd come through a fold.
    let heart = head.p([0.0, 0.87, 0.03]);
    let inner: Vec<Vec<V3>> = rows.iter().step_by(6).enumerate().map(|(r, row)| row.iter().rev().step_by(4).map(|p| add(*p, mul(sub(heart, *p), if r == 0 { 0.0 } else { 0.08 }))).collect()).collect();
    t.cloth(&inner, false, |r, _| if r == 0 { shade(CLOTH, 0.34) } else { shade(CLOTH, 0.12) });
    let hem: Vec<(V3, f32)> = rows[0].iter().map(|p| (*p, 0.0080)).collect();
    t.limb(&hem, 8, |_| HEM);
    // Over his shoulders, and down.
    const ROUND: usize = 150;
    const DOWN: usize = 18;
    const RINGS: [(f32, f32, f32); 7] = [(0.672, 0.150, 0.0), (0.648, 0.228, 0.1), (0.615, 0.296, 0.4), (0.560, 0.342, 0.9), (0.480, 0.370, 1.0), (0.380, 0.386, 1.0), (0.270, 0.392, 1.0)];
    let ring = |r: usize| -> (f32, f32, f32) {
        let k = r as f32 / DOWN as f32 * (RINGS.len() - 1) as f32;
        let i = (k as usize).min(RINGS.len() - 2);
        let (a, b, k) = (RINGS[i], RINGS[i + 1], k - i as f32);
        (lerp(a.0, b.0, k), lerp(a.1, b.1, k), lerp(a.2, b.2, k))
    };
    let folded = |i: f32| { let a = i / ROUND as f32 * TAU; (1.0 - ((a * 5.0 + 0.9 * (a * 2.0).sin()).sin().powi(2) + 0.01).sqrt()).max(0.0).powf(1.3) };
    let robe: Vec<Vec<V3>> = (0..=DOWN).map(|r| (0..=ROUND).map(|i| {
        let (y, wide, fold) = ring(r);
        let wide = wide + 0.036 * fold * (0.30 - folded(i as f32));
        let (sn, cs) = (i as f32 / ROUND as f32 * TAU).sin_cos();
        torso.p([wide * sn, y, -wide * cs * 0.86])
    }).collect()).collect();
    // Under the hood it's in its shadow.
    t.cloth(&robe, false, |r, i| shade(cloth(&robe, r, i, ring(r).2 * folded(i as f32 + 0.5)), lerp(0.74, 0.30, smooth(span(ring(r).0, 0.575, 0.06)))));
}

/// What color his hood is at a place on a sheet of it, `deep` in a fold: black, but gray where it's turned to the window up behind us, and along
/// its edges, as brushed cotton is.
fn cloth(rows: &[Vec<V3>], r: usize, i: usize, deep: f32) -> Rgb {
    let (a, b, c, d) = (rows[r][i], rows[r][i + 1], rows[r + 1][i + 1], rows[r + 1][i]);
    let n = cross(sub(c, a), sub(d, b));
    let n = if dot(n, n) > 1e-14 { norm(n) } else { [0.0, 1.0, 0.0] };
    let window = dot(n, norm([0.45, 0.80, -0.42])).max(0.0).powf(1.6);
    let edge = (1.0 - dot(n, [0.0, 0.0, -1.0]).abs()).powi(3);
    shade(CLOTH, (0.62 + 1.9 * window + 0.55 * edge) * (1.0 - 0.45 * deep * deep))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn their_noses_never_touch() {
        for i in 0..=((BEFORE + AFTER) * 60.0) as i32 {
            let at = i as f32 / 60.0 - BEFORE;
            for (said, kick) in [(None, 0.0), (None, 1.0), (Some(SAYS.0), 0.0), (Some(SAYS.0), 1.0), (Some(SAYS.1), 1.0)] {
                let looks = Looks::at(at, said, kick);
                let gap = joints(&looks.hooded).head.p(TIP)[0] - joints(&looks.plain).head.p(TIP)[0];
                assert!(gap > APART * 0.6, "{gap} apart {at} s in");
            }
        }
    }
}
