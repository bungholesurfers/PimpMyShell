//! Liftoff: a mouse whose neck is wider than his head, looking at nothing; and then the same mouse on the news, live, before the rocket he's
//! going to Jupiter on. He says what this song is, as far as he knows, and the rocket goes without him.

use std::f32::consts::TAU;

use pms_draw::solid::{Face, Mesh, Rgb, Sheet as Print, V3, add, color, cross, dot, mix, mul, norm, shade, sub};

use super::super::house::Span;
use super::super::live::{self, Camera, Shot, lamp};
use super::super::look::{self, cast_for, fitted, logo};
use super::super::show::{News, Show};
use crate::feed::fonts::{CONDENSED, Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, hop, lerp, smooth, span};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::letters::{Set, has, word};
use crate::feed::motion::sheet::{Sheet, cloud};
use crate::feed::motion::{How, Paint, Stage};
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;
use crate::mice::cast::{Level, Xf, built};
use crate::mice::worn::{Tailor, Worn, frame, joints};
use crate::mice::{Detail, Mouse, Prop, Squeak, rest};

/// How long before the cut it's on, and how long after.
const BEFORE: f32 = 1.6;
const AFTER: f32 = 6.6;
/// When he's no longer only looked at.
const CUTS: f32 = -0.5;

/// His fur, and his shirt.
const FUR: Rgb = [178, 164, 150];
const COTTON: Rgb = [226, 227, 224];

pub(in super::super) struct Liftoff {
    /// How finely his head's made.
    level: Level,
    /// What's behind him in the first picture, as the stage has its pixels, and all of him there is in it.
    wall: Vec<u8>,
    bust: Mesh,
    /// What's behind him on the news; what he has on there, the reporter's microphone, and what's printed on both.
    pad: Option<Pad>,
    suit: Mesh,
    mike: Mesh,
    badges: Option<Print>,
    /// His face, and how his jaw, his head and his lids were for it.
    face: Option<([i32; 3], Mesh)>,
    /// What he has to say, and for which showing of it that was picked.
    says: Vec<Line>,
    seed: Option<u32>,
    /// Which of the two pictures of him the camera has kept: the still one, or the news.
    filmed: Option<bool>,
}

pub(in super::super) fn new(small: bool) -> Liftoff {
    Liftoff { level: if small { Level::Mid } else { Level::Face }, wall: Vec::new(), bust: Mesh::new(), pad: None, suit: Mesh::new(), mike: Mesh::new(), badges: None, face: None, says: Vec::new(), seed: None, filmed: None }
}

impl Show for Liftoff {
    fn can(&self, _: &News) -> bool {
        true
    }

    fn span(&self, _: &News) -> Span {
        Span { before: BEFORE, after: AFTER, covers: (-BEFORE, AFTER) }
    }

    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, at: f32, news: &News) {
        // What he says is of this song, and no other.
        if self.seed != Some(news.seed) {
            (self.seed, self.says) = (Some(news.seed), Vec::new());
        }
        let still = at < CUTS;
        if self.filmed != Some(still) {
            self.filmed = Some(still);
            camera.anew();
        }
        if still {
            self.portrait(s, camera);
            self.readies(s, news);
            return;
        }
        while self.readies(s, news) {}
        let Some(pad) = &self.pad else { return };
        pad.draw(s, at, news.cue.kick);
        self.live(s, camera, at, news);
    }
}

impl Liftoff {
    /// Makes one of the things the news needs, if there's one still to be made, while he's looked at: whether there was.
    fn readies(&mut self, s: &Stage, news: &News) -> bool {
        if self.says.is_empty() {
            self.says = lines(news);
        } else if self.pad.as_ref().is_none_or(|p| p.plate.len() != s.pixels().len()) {
            self.pad = Some(Pad::new(s.w, s.h));
        } else if self.suit.is_empty() {
            self.suit = suit();
        } else if self.mike.is_empty() {
            self.mike = mike();
        } else if self.badges.is_none() {
            self.badges = Some(badges());
        } else {
            return false;
        }
        true
    }

    /// Him, from below, as still as a picture of it.
    fn portrait(&mut self, s: &mut Stage, camera: &mut Camera) {
        if self.wall.len() != s.pixels().len() {
            self.wall = wall(s.w, s.h);
        }
        if self.bust.is_empty() {
            self.bust = bust();
        }
        s.pixels_mut().copy_from_slice(&self.wall);
        let shot = Shot {
            cam: live::looks([0.0, 0.2, -1.60], [0.0, if s.small() { 0.775 } else { 0.805 }, 0.0], 27.5),
            fixed: &self.bust,
            moving: Mesh::new(),
            mice: Vec::new(),
            around: [[0.20, 0.22, 0.22], [0.26, 0.28, 0.28], [0.42, 0.44, 0.44], [0.09, 0.10, 0.10], [0.10, 0.16, 0.17], [0.30, 0.31, 0.30]],
            sun: None,
            front: [0.0; 3],
            floor: None,
            shadow: None,
            lamps: vec![
                lamp([-1.1, 2.1, -1.9], [0.0, 0.75, 0.0], [255, 244, 226], 0.85, 40.0, 12.0),
                lamp([1.2, 1.7, 1.3], [0.0, 0.8, 0.0], [150, 214, 214], 1.6, 40.0, 12.0),
            ],
            beams: 0,
            haze: 0.0,
            fog: None,
            screens: [None, None],
            dots: Vec::new(),
        };
        camera.film(s, &shot);
        s.corners(0.45);
    }

    /// Him, on the news.
    fn live(&mut self, s: &mut Stage, camera: &mut Camera, at: f32, news: &News) {
        let mut q = him();
        q.jaw = 0.34 * self.says.iter().map(|l| l.mouth(at)).fold(0.0, f32::max);
        // He looks down for them no more than he has to.
        q.nod += 0.10 * smooth(span(at, PATS, 0.4)) * (1.0 - smooth(span(at, PATS + 1.9, 0.5)));
        q.blink = [1.35f32, 3.1, 5.3].iter().map(|b| smooth(1.4 * hop(span(at, *b, 0.19)))).fold(0.0, f32::max);
        // He hardly moves it: it's only made again when he does.
        let now = [q.jaw, q.nod, q.blink].map(|v| (v * 100.0) as i32);
        if self.face.as_ref().is_none_or(|(was, _)| *was != now) {
            self.face = Some((now, head(&q, vec![Prop::Lids(LIDS)], self.level)));
        }
        let mut moving = self.face.as_ref().map(|f| f.1.clone()).unwrap_or_default();
        moving.extend(made(&him(), 412, pats(at, news.beat), arms));
        // The reporter's hand is only as steady as anybody's.
        let bob = [0.0, 0.004 * (at * 2.3).sin() + 0.003 * (at * 5.1).sin(), 0.0];
        moving.extend(self.mike.iter().map(|f| { let pts = f.pts.map(|p| add(p, bob)); Face { pts, obj: pts, ..*f } }));
        // What the rocket does to him from behind: more the lower it is.
        let burns = smooth(span(at, LIT, 0.15)) * (1.0 - smooth(span(up(at), 60.0, 330.0))) * (0.85 + 0.15 * (at * 41.0).sin()) * (1.0 + 0.3 * news.cue.kick);
        let shot = Shot {
            cam: live::looks([0.16, 0.34, -3.6], [0.21, if s.small() { 0.675 } else { 0.609 }, 0.0], 23.6),
            fixed: &self.suit,
            moving,
            mice: Vec::new(),
            around: [[0.40, 0.34, 0.34], [0.52, 0.40, 0.32], [0.46, 0.50, 0.60], [0.22, 0.19, 0.15], [0.62, 0.46, 0.34], [0.36, 0.37, 0.42]],
            sun: None,
            front: [0.0; 3],
            floor: None,
            shadow: None,
            lamps: vec![
                lamp([-2.6, 1.3, 1.9], [0.0, 0.7, 0.0], [255, 186, 120], 3.0, 40.0, 14.0),
                lamp([1.4, 1.5, -3.0], [0.0, 0.7, 0.0], [255, 246, 232], 0.62, 40.0, 14.0),
                lamp([2.3, 1.2, 2.6], [0.0, 0.7, 0.0], [255, 158, 78], 3.2 * burns, 40.0, 14.0),
            ],
            beams: 0,
            haze: 0.0,
            fog: None,
            screens: [self.badges.as_ref(), None],
            dots: Vec::new(),
        };
        camera.film(s, &shot);
        self.over(s, at);
    }

    /// What the news has over it: whose it is and that it's live; who he is; what he says; and what else there is.
    fn over(&self, s: &mut Stage, at: f32) {
        let ink: Rgb = [24, 28, 32];
        // What's to be read of it is title safe, and the plates that's on go a little further; but a set's seen whole.
        let (l, high, low) = if s.small() { (30.0, 28.0, 415.0) } else { (54.0, 43.0, 394.0) };
        let r = s.wide() - l;
        // Whose it is.
        s.fill(&Path::rect(l, high, 56.0, 27.0), &Map::ID, PAPER);
        s.fill(&logo().all.moved(&put(l + 10.0, high + 5.0, 16.0, 0.0)), &Map::ID, TEAL);
        s.fill(&Path::rect(l + 56.0, high, 66.0, 27.0), &Map::ID, LIVE);
        if at.rem_euclid(1.0) < 0.7 {
            s.fill(&Path::circle((l + 69.0, high + 13.5), 4.0), &Map::ID, [255, 255, 255]);
        }
        let (live, cap) = fitted(&NARROW, t::LIVE.t(), 14.0, 6.0, 38.0, 0.03);
        s.say(&live, (l + 78.0, high + 13.5 - cap / 2.0), cap, Set::Left, [255, 255, 255]);
        // Who he is, and where he's going, as it stands.
        // The strip for what he says opens as he starts to.
        let open = self.says.first().map_or(0.0, |l| smooth(span(at, l.from - 0.24, 0.24)));
        let top = low - 44.0 * open;
        let gone = up(at) > 300.0;
        let (who, cap) = fitted(&NARROW, t::ASTRONAUT.t(), 11.5, 5.0, 150.0, 0.05);
        let wide = who.wide * cap + 20.0;
        s.fill(&Path::rect(l, top, wide, 22.0), &Map::ID, ORANGE);
        s.say(&who, (l + 10.0, top + 11.0 - cap / 2.0), cap, Set::Left, [255, 255, 255]);
        let (to, cap) = fitted(&NARROW, if gone { t::NOT_TO_JUPITER.t() } else { t::TO_JUPITER.t() }, 11.5, 5.0, 260.0, 0.05);
        s.fill(&Path::rect(l + wide, top, to.wide * cap + 20.0, 22.0), &Map::ID, ink);
        s.say(&to, (l + wide + 10.0, top + 11.0 - cap / 2.0), cap, Set::Left, PAPER);
        // What he says.
        s.fill(&Path::rect(l, top + 22.0, r - l, 44.0 * open), &Map::ID, PAPER);
        let Some(line) = self.says.iter().rfind(|x| at >= x.from) else { return self.ticks(s, at, [l, low + 22.0, r - l]) };
        const GAP: f32 = 0.30;
        let (says, trails) = (word(cast_for(&line.text, &NARROW), &line.text, 0.0), word(cast_for(line.then, &NARROW), line.then, 0.0));
        let cap = ((r - l - 28.0) / (says.wide + GAP + trails.wide)).min(25.0);
        let y = top + 44.0 - cap / 2.0;
        // A word at a time, as he does.
        let said = line.said(at);
        let upto = if said >= line.words { says.letters.len() } else { line.letters(said).min(says.letters.len()) };
        for g in &says.letters[..upto] {
            s.fill(&g.path, &put(l + 14.0 + g.x * cap, y, cap, 0.0), ink);
        }
        if at >= line.trails() {
            s.say(&trails, (l + 14.0 + (says.wide + GAP) * cap, y), cap, Set::Left, [118, 124, 128]);
        }
        self.ticks(s, at, [l, low + 22.0, r - l]);
    }

    /// What goes by under that.
    fn ticks(&self, s: &mut Stage, at: f32, [x, y, wide]: [f32; 3]) {
        s.fill(&Path::rect(x, y, wide, 21.0), &Map::ID, TEAL);
        const CAP: f32 = 9.5;
        let mut to = x + 14.0 - (at + BEFORE) * 34.0;
        for text in [t::TICK_RING.t(), t::TICK_HELMET.t(), t::TICK_FAR.t(), t::TICK_RING.t()] {
            let w = word(cast_for(text, &NARROW), text, 0.05);
            for g in &w.letters {
                let at = to + g.x * CAP;
                // It comes from behind one end of the strip, and goes behind the other.
                if at > x + 3.0 && at < x + wide - 11.0 {
                    s.fill(&g.path, &put(at, y + 10.5 - CAP / 2.0, CAP, 0.0), PAPER);
                }
            }
            to += w.wide * CAP + 14.0;
            if to > x + 4.0 && to < x + wide - 8.0 {
                s.fill(&Path::circle((to, y + 10.5), 2.6), &Map::ID, ORANGE);
            }
            to += 14.0;
        }
    }
}

/// The news's own letters and colors.
static NARROW: Cast = Cast { role: "the news from the pad", cuts: &[Cut::new("Bahnschrift", 700, CONDENSED), Cut::new("Arial Narrow", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
const PAPER: Rgb = [246, 246, 242];
const TEAL: Rgb = [14, 84, 92];
const ORANGE: Rgb = [230, 82, 34];
const LIVE: Rgb = [208, 26, 34];

/// When he starts to feel for his keys.
const PATS: f32 = 3.3;

/// Something he says: when he starts, what, how many words of it there are; and how it trails off.
struct Line {
    from: f32,
    text: String,
    words: usize,
    then: &'static str,
}

/// How long he takes over a word, and how long he thinks before the rest.
const WORD: f32 = 0.165;
const THINKS: f32 = 0.38;

impl Line {
    /// How many of its words are out.
    fn said(&self, at: f32) -> usize {
        ((at - self.from) / WORD + 1.0).max(0.0) as usize
    }

    /// How many letters that is, as they're set: a space isn't one.
    fn letters(&self, words: usize) -> usize {
        self.text.split_whitespace().take(words).map(|w| w.chars().count()).sum()
    }

    fn trails(&self) -> f32 {
        self.from + self.words as f32 * WORD + THINKS
    }

    /// How far his mouth's open for it.
    fn mouth(&self, at: f32) -> f32 {
        let says = |from: f32, words: f32| { let k = (at - from) / WORD; if k > 0.0 && k < words { (k * TAU / 2.0).sin().abs() } else { 0.0 } };
        says(self.from, self.words as f32).max(0.7 * says(self.trails(), 3.0))
    }
}

/// What he has to say about this song, all of it true, and then about his keys.
fn lines(news: &News) -> Vec<Line> {
    let title = news.title.trim();
    let mut of: Vec<String> = Vec::new();
    // Its name, if there are letters for it, and they'd be big enough to read.
    let called = t::SONG_CALLED.with(&[("title", &title.to_uppercase())]);
    if (1..=22).contains(&title.chars().count()) && has(cast_for(&called, &NARROW), &called) {
        of.push(called);
    }
    if let Some(l) = news.long.filter(|l| (20.0..5400.0).contains(l)) {
        of.push(if l < 90.0 { t::SONG_SECONDS.with(&[("n", &(l.round() as u32))]) } else { t::SONG_MINUTES.with(&[("n", &((l / 60.0).round() as u32))]) });
    }
    if let Some(b) = news.tempo.filter(|b| (30.0..400.0).contains(b)) {
        of.push(t::SONG_BEATS.with(&[("n", &(b.round() as u32))]));
    }
    // Two of those there are, in their order.
    while of.len() > 2 {
        of.remove((news.chance(3) * of.len() as f32) as usize % of.len());
    }
    if of.len() < 2 {
        of.insert(0, t::SONG_IS.t().to_string());
    }
    if of.len() < 2 {
        of.push(t::SONG_GOES_ON.t().to_string());
    }
    of.push(t::HAD_THE_KEYS.t().to_string());
    // Or something, o algo: in turn, and which is first is the song's.
    let first = usize::from(news.chance(11) < 0.5);
    of.into_iter().zip([0.15, 2.35, 4.45]).enumerate().map(|(i, (text, from))| Line { from, words: text.split_whitespace().count(), text, then: [t::OR_SOMETHING.t(), t::O_ALGO.t()][(first + i) % 2] }).collect()
}

/// Where his free hand is, in thousandths: down by his side; and from one pocket to the next, twice on each.
fn pats(at: f32, beat: f32) -> [i16; 4] {
    const SIDE: V3 = [0.500, 0.120, -0.060];
    const POCKETS: [V3; 5] = [[0.205, 0.420, -0.345], [-0.030, 0.430, -0.405], [0.300, 0.235, -0.330], [0.060, 0.260, -0.440], [0.205, 0.420, -0.345]];
    let each = (beat * if beat < 0.42 { 2.0 } else { 1.0 }).clamp(0.42, 0.62);
    let k = (at - PATS) / each;
    let to = |i: i32| if i < 0 { SIDE } else { POCKETS[(i as usize).min(POCKETS.len() - 1)] };
    let i = k.floor().clamp(-1.0, POCKETS.len() as f32) as i32;
    let on = smooth(span(k - i as f32, 0.0, 0.42));
    let (a, b) = (to(i - 1), to(i));
    let mut p: V3 = std::array::from_fn(|j| lerp(a[j], b[j], on));
    // Off him on the way, and between one pat and the other; and at the last he leaves it there.
    if i >= 0 && i < POCKETS.len() as i32 {
        let again = hop(span(k - i as f32, 0.46, 0.36));
        p[1] += 0.052 * again;
        p[2] -= 0.060 * hop(on) + 0.050 * again;
    }
    let [x, y, z] = p.map(|v| (v * 1000.0) as i16);
    [x, y, z, 0]
}

/// The paper behind him.
fn wall(w: usize, h: usize) -> Vec<u8> {
    let mut s = Stage::new(w, h);
    s.ground([9, 27, 31]);
    s.fill(&Path::rect(0.0, 0.0, s.wide(), 480.0), &Map::ID, Paint::Round((s.wide() * 0.30, 190.0), 430.0, &[(0.0, [26, 70, 74]), (0.55, [15, 44, 49]), (1.0, [9, 27, 31])]));
    s.pixels().to_vec()
}

/// How far down his lids are, in percent, whatever happens.
const LIDS: u8 = 58;
/// How high his head is over where another's would be, for there to be room for his neck, and how big it is.
const RAISED: f32 = 0.085;
const HEAD: f32 = 0.92;

/// His neck, from inside his head down: how high, how wide to a side, how far to the front, how far back.
const NECK: [[f32; 4]; 9] = [
    [0.900, 0.190, 0.080, 0.200],
    [0.850, 0.240, 0.105, 0.222],
    [0.810, 0.276, 0.150, 0.238],
    [0.770, 0.297, 0.204, 0.252],
    [0.730, 0.304, 0.246, 0.262],
    [0.690, 0.309, 0.268, 0.270],
    [0.630, 0.314, 0.282, 0.277],
    [0.570, 0.320, 0.289, 0.282],
    [0.470, 0.326, 0.292, 0.286],
];

/// A row of a table of them, at how high.
fn row<const N: usize>(table: &[[f32; N]], y: f32) -> [f32; N] {
    let i = table.iter().position(|r| r[0] <= y).unwrap_or(table.len() - 1).max(1);
    let (a, b) = (table[i - 1], table[i]);
    let k = ((a[0] - y) / (a[0] - b[0])).clamp(0.0, 1.0);
    std::array::from_fn(|j| lerp(a[j], b[j], k))
}

/// A place round something `wide` to its sides, `front` before it and `back` behind, `a` round from the front to his left.
fn about([wide, front, back]: [f32; 3], y: f32, a: f32) -> V3 {
    let (sn, cs) = a.sin_cos();
    [wide * sn, y, if cs > 0.0 { -front * cs } else { -back * cs }]
}

/// A place on his neck, and how deep in a crease it is.
fn on_neck(y: f32, a: f32) -> (V3, f32) {
    let [_, wide, front, back] = row(&NECK, y);
    // Where it folds, under his chin and down: lower at the front, not quite level, and gone at his nape.
    let at = y + 0.045 * a.cos() + 0.006 * (a * 1.5 + 0.6).sin();
    let mut deep = 0.0f32;
    let mut by = 0.0;
    for (c, k) in [(0.752, 1.0f32), (0.668, 0.62)] {
        let (d, front) = (at - c, smooth(span(a.cos(), if k < 1.0 { 0.0 } else { -0.35 }, 0.75)));
        deep = deep.max(k * front * (-(d / 0.0065).powi(2)).exp());
        // Over it it rolls out, and under it hardly.
        by += k * front * (0.010 * (-((d - 0.022) / 0.020).powi(2)).exp() + 0.004 * (-((d + 0.022) / 0.022).powi(2)).exp() - 0.007 * (-(d / 0.0075).powi(2)).exp());
    }
    let by = 1.0 + by / 0.3;
    (about([wide * by, front * by, back * by], y, a), deep)
}

/// How many places there are round his neck.
const ROUND: usize = 88;

/// How far round the `i`th of them is, the first and the last at his back.
fn a_of(i: usize) -> f32 {
    (i as f32 / ROUND as f32 - 0.5) * TAU
}

/// His neck, in the color of the rest of him.
fn neck(t: &mut Tailor, down: f32) {
    const ROWS: usize = 64;
    let torso = t.j.torso;
    let y = |r: usize| lerp(0.90, down, r as f32 / ROWS as f32);
    let all: Vec<Vec<(V3, f32)>> = (0..=ROWS).map(|r| (0..=ROUND).map(|i| on_neck(y(r), a_of(i))).collect()).collect();
    let rows: Vec<Vec<V3>> = all.iter().map(|r| r.iter().map(|(p, _)| torso.p(*p)).collect()).collect();
    let fur = t.fur;
    t.cloth(&rows, false, |r, i| {
        // It's in the shade of his chin, and his jaw.
        let under = (1.0 - smooth(span(all[r][i].0[2], -0.24, 0.12))) * hop(span(y(r), 0.70, 0.16));
        shade(fur, (1.0 - 0.50 * all[r][i].1) * (1.0 - 0.30 * under))
    });
}

/// His shirt, from its collar down: how far down, how wide to a side, how far to the front, how far back.
const SHIRT: [[f32; 4]; 7] = [
    [0.000, 0.326, 0.294, 0.290],
    [-0.020, 0.352, 0.306, 0.300],
    [-0.060, 0.424, 0.322, 0.310],
    [-0.110, 0.500, 0.336, 0.320],
    [-0.180, 0.556, 0.350, 0.330],
    [-0.290, 0.585, 0.360, 0.336],
    [-0.500, 0.590, 0.362, 0.336],
];

/// How high its collar is.
fn collar(a: f32) -> f32 {
    0.560 - 0.040 * a.cos()
}

/// It, and its collar.
fn shirt(t: &mut Tailor) {
    const ROWS: usize = 60;
    const COLS: usize = 160;
    let torso = t.j.torso;
    let on = |r: usize, i: usize| -> (V3, f32) {
        let (k, a) = (r as f32 / ROWS as f32, (i as f32 / COLS as f32 - 0.5) * TAU);
        let d = -0.5 * lerp(k * k, k, 0.35);
        let [_, wide, front, back] = row(&SHIRT, d);
        // It hangs from his collar in folds that go out to his shoulders, and it's pulled across from under his arms.
        let fold = |x: f32| (1.0 - ((x * 0.5).sin().powi(2) + 0.02).sqrt()).max(0.0).powf(1.4);
        let side = a.sin();
        let hangs = smooth(span(-d, 0.04, 0.30)) * fold(side * 10.5 * (1.0 + 0.7 * d) + 1.3 * (side * 3.1 + 1.0).sin() + 1.3 * d * 6.0 + 0.7) * (1.0 - smooth(span(side.abs(), 0.72, 0.28)));
        let pulled = fold(d * 40.0 * (1.0 + side.abs()) + side.abs() * 22.0 + 0.8 * side) * hop(span(-d, 0.08, 0.40)) * smooth(span(side.abs(), 0.42, 0.35));
        let deep = hangs + pulled;
        let by = -0.017 * deep;
        (torso.p(about([wide + by, front + by, back + by], collar(a) + d, a)), deep.min(1.0))
    };
    let all: Vec<Vec<(V3, f32)>> = (0..=ROWS).map(|r| (0..=COLS).map(|i| on(r, i)).collect()).collect();
    let rows: Vec<Vec<V3>> = all.iter().map(|r| r.iter().map(|(p, _)| *p).collect()).collect();
    // It's gray in the shade of its collar and in its folds, and there's a line of stitches round under the one.
    t.cloth(&rows, false, |r, i| shade(COTTON, lerp(0.66, 1.0, smooth(r as f32 / 9.0)) * (1.0 - 0.34 * all[r][i].1) * if r == 5 && i % 2 == 0 { 0.80 } else { 1.0 }));
    // Its collar: ribbed, and pulled tight.
    let at = |i: usize| { let a = a_of(i); let y = collar(a); let [_, w, f, b] = row(&NECK, y); torso.p(about([w + 0.004, f + 0.004, b + 0.004], y + 0.003, a)) };
    let ring: Vec<(V3, f32)> = (0..=ROUND).map(|i| (at(i), 0.0115)).collect();
    t.limb(&ring, 8, |i| shade(COTTON, if i % 2 == 0 { 0.97 } else { 0.90 }));
}

/// What tells where a mouse ends and what's made for him begins, in a list of both.
const MARK: Rgb = [1, 2, 3];

/// Puts that in the list.
fn mark(t: &mut Tailor) {
    t.flat([[0.0; 3], [1e-3, 0.0, 0.0], [0.0, 1e-3, 0.0], [0.0, 1e-3, 0.0]], [0.0, 0.0, 1.0], color(MARK));
}

/// His head, where his neck has it: of a mouse built, no more than that; and as wide at his jaw as what it's on.
fn head(q: &Squeak, props: Vec<Prop>, level: Level) -> Mesh {
    let m = Mouse { pose: *q, fur: FUR, detail: Detail::Face, props };
    let mut all = built(&m, level, true);
    let at = joints(q).head;
    all.retain_mut(|f| {
        let own = f.pts.map(|p| at_of(&at, p));
        // Everything over his neck's bottom, but his arms.
        if own.iter().any(|[x, y, _]| *y < if x.abs() < 0.195 { 0.632 } else { 0.665 }) {
            return false;
        }
        let [x, y, z] = mul(own.iter().fold([0.0; 3], |a, p| add(a, *p)), 0.25);
        if y < 0.88 && z > -0.24 {
            // How it's turned by that: by how what's square to it is.
            let (across, down) = { let u = norm(cross(f.n, if f.n[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] })); (u, cross(f.n, u)) };
            let from = wide([x, y, z]);
            let step = |v: V3| at.v(sub(wide(add([x, y, z], mul(turned(&at, v), 0.005))), from));
            let n = cross(step(across), step(down));
            if dot(n, n) > 1e-14 {
                f.n = norm(n);
            }
        }
        // Its own place is where it is in the world: what's kept is only lit by lamps if it says so.
        f.pts = own.map(|p| at.p(wide(p)));
        f.obj = f.pts;
        true
    });
    all
}

/// Where `p`, a place on his head as another's would be, is on his; both as his head has them.
fn wide([x, y, z]: V3) -> V3 {
    let k = (1.0 - smooth(span(y, 0.720, 0.155))) * lerp(0.45, 1.0, smooth(span(y, 0.635, 0.095))) * smooth(span(z, -0.235, 0.12));
    [x * HEAD * (1.0 + 0.53 * k), 0.70 + (y - 0.70) * HEAD + RAISED, z * HEAD]
}

/// Where `p`, a place in the world, is in `x`, which only turns it and moves it; and a way in the world, there.
fn at_of(x: &Xf, p: V3) -> V3 {
    turned(x, sub(p, x.t))
}

fn turned(x: &Xf, v: V3) -> V3 {
    std::array::from_fn(|j| x.m[0][j] * v[0] + x.m[1][j] * v[1] + x.m[2][j] * v[2])
}

/// What's made for him: of a mouse built as roughly as one can be, as none of that's kept.
fn made(q: &Squeak, id: u16, with: [i16; 4], sew: fn(&mut Tailor)) -> Mesh {
    let m = Mouse { pose: *q, fur: FUR, detail: Detail::Face, props: vec![Prop::Worn(Worn { id, with, sew })] };
    let mut all = built(&m, Level::Speck, true);
    let from = all.iter().position(|f: &Face| f.mat.color == MARK).map_or(all.len(), |i| i + 1);
    all.split_off(from)
}

/// All of him there is in the portrait.
fn bust() -> Mesh {
    let mut q = rest([0.0; 3], 0.0);
    q.ears = -0.3;
    q.nod = 0.32;
    let mut all = head(&q, vec![Prop::Lids(LIDS)], Level::Face);
    all.extend(made(&q, 410, [0; 4], |t| {
        mark(t);
        neck(t, 0.48);
        shirt(t);
    }));
    all
}

// --- His suit --------------------------------------------------------------------------------------------------------------------------------

/// What it's of.
const WHITE: Rgb = [216, 216, 212];
const STEEL: Rgb = [176, 180, 188];
const BLUE: Rgb = [30, 92, 150];
const RED: Rgb = [190, 44, 40];
const DARK: Rgb = [44, 46, 52];

/// How he stands on the news.
fn him() -> Squeak {
    let mut q = rest([0.0; 3], 0.0);
    q.ears = -0.3;
    q.nod = 0.27;
    q
}

/// His suit round him, from its ring down: how high, how wide to a side, how far to the front, how far back.
const SUIT: [[f32; 4]; 9] = [
    [0.580, 0.330, 0.298, 0.292],
    [0.555, 0.362, 0.316, 0.304],
    [0.510, 0.398, 0.330, 0.312],
    [0.450, 0.408, 0.338, 0.319],
    [0.370, 0.400, 0.340, 0.320],
    [0.300, 0.392, 0.340, 0.319],
    [0.220, 0.392, 0.338, 0.316],
    [0.120, 0.400, 0.340, 0.316],
    [-0.300, 0.404, 0.340, 0.316],
];

/// All of what he has on that never moves: the suit, its ring, what's on its front, the helmet under his arm and the arm that has it; and his neck.
fn suit() -> Mesh {
    made(&him(), 411, [0; 4], |t| {
        mark(t);
        neck(t, 0.55);
        const ROWS: usize = 104;
        const COLS: usize = 150;
        let torso = t.j.torso;
        let fold = |x: f32| (1.0 - ((x * 0.5).sin().powi(2) + 0.02).sqrt()).max(0.0).powf(1.3);
        let on = |r: usize, i: usize| -> (V3, f32) {
            let (y, a) = (lerp(0.58, -0.3, r as f32 / ROWS as f32), (i as f32 / COLS as f32 - 0.5) * TAU);
            let [_, wide, front, back] = row(&SUIT, y);
            // It creases where it's thick and has to bend: across his middle, and slantwise from under his arms.
            let side = a.sin();
            let middle = 0.9 * fold(y * 95.0 + 2.2 * (a * 2.0 + 0.6).sin() + 1.2 * (a * 5.0).sin()) * hop(span(y, 0.10, 0.26));
            let slant = 0.8 * fold(y * 62.0 - side.abs() * 24.0 + side * 1.7) * hop(span(y, 0.26, 0.28)) * smooth(span(side.abs(), 0.40, 0.35));
            let deep = (middle + slant).min(1.0);
            let by = -0.013 * deep;
            (torso.p(about([wide + by, front + by, back + by], y, a)), deep)
        };
        let all: Vec<Vec<(V3, f32)>> = (0..=ROWS).map(|r| (0..=COLS).map(|i| on(r, i)).collect()).collect();
        let rows: Vec<Vec<V3>> = all.iter().map(|r| r.iter().map(|(p, _)| *p).collect()).collect();
        t.cloth(&rows, false, |r, i| {
            let a = ((i as f32 + 0.5) / COLS as f32 - 0.5) * TAU;
            // Its seams: one down each side of his front, and one across.
            let seam = (a.abs() - 0.78).abs() < 0.024 || (r == 16 && a.abs() < 0.78);
            shade(WHITE, (1.0 - 0.30 * all[r][i].1) * if seam { 0.70 } else { 1.0 } * lerp(0.70, 1.0, smooth(r as f32 / 5.0)))
        });
        ring(t);
        chest(t);
        helmet(t);
    })
}

/// The ring his helmet would lock to, if there were one to go on it.
fn ring(t: &mut Tailor) {
    const ROUND: usize = 72;
    let torso = t.j.torso;
    // From inside its top edge, over that and down: how far out from his neck, and how high; and of what.
    let lip: [(f32, f32, Rgb); 11] = [(0.004, 0.606, STEEL), (0.010, 0.622, STEEL), (0.034, 0.626, STEEL), (0.046, 0.618, DARK), (0.047, 0.607, STEEL), (0.052, 0.604, BLUE), (0.056, 0.576, BLUE), (0.052, 0.573, STEEL), (0.066, 0.568, STEEL), (0.069, 0.542, STEEL), (0.040, 0.530, STEEL)];
    let rows: Vec<Vec<V3>> = lip.iter().map(|(out, y, _)| (0..ROUND).map(|i| {
        let [_, w, f, b] = row(&NECK, 0.60);
        let a = (i as f32 / ROUND as f32 - 0.5) * TAU;
        torso.p(about([w + out, f + out, b + out], *y - 0.014 * a.cos(), a))
    }).collect()).collect();
    t.cloth(&rows, true, |r, i| if r == 8 && i % 6 == 0 { shade(STEEL, 0.55) } else { lip[r].2 });
    // Its catches, and the bolts in it.
    for i in 0..9 {
        let a = (i as f32 - 4.0) * 0.40;
        let [_, w, f, b] = row(&NECK, 0.60);
        let at = about([w + 0.056, f + 0.056, b + 0.056], 0.590 - 0.014 * a.cos(), a);
        let x = frame(torso.p(at), torso.v([a.sin(), 0.0, -a.cos()]), torso.v([0.0, 1.0, 0.0]), 1.0);
        if i % 2 == 0 {
            t.slab(&x, [-0.020, -0.014, -0.012], [0.020, 0.012, 0.01], STEEL);
            t.slab(&x, [-0.007, -0.020, -0.020], [0.007, 0.004, 0.0], RED);
        } else {
            t.turned(&x, &[(0.0, -0.009), (0.007, -0.009), (0.009, 0.004)], 10, |_, _| STEEL);
        }
    }
}

/// What's on his front: where his air goes in and out, the box that sees to it, and where he's going.
fn chest(t: &mut Tailor) {
    let torso = t.j.torso;
    let out = |x: f32, y: f32, more: f32| -> V3 {
        let [_, w, f, _] = row(&SUIT, y);
        let z = -(f + more) * (1.0 - (x / w).powi(2)).max(0.0).sqrt();
        torso.p([x, y, z])
    };
    let facing = |x: f32| torso.v(norm([x / 0.40, 0.0, -(1.0 - (x / 0.40f32).powi(2)).max(0.05).sqrt()]));
    // The box, its switches and its dials.
    let x = frame(out(0.0, 0.330, 0.020), torso.v([0.0, 0.06, -1.0]), torso.v([0.0, 1.0, 0.0]), 1.0);
    t.slab(&x, [-0.098, -0.060, -0.040], [0.098, 0.060, 0.04], [188, 190, 192]);
    t.slab(&x, [-0.104, -0.066, -0.026], [0.104, 0.066, 0.04], [146, 148, 154]);
    t.slab(&x, [-0.084, 0.008, -0.043], [-0.018, 0.046, -0.03], [30, 40, 44]);
    for i in 0..4 {
        t.light([x.p([-0.078 + i as f32 * 0.015, 0.016, -0.0445]), x.p([-0.068 + i as f32 * 0.015, 0.016, -0.0445]), x.p([-0.068 + i as f32 * 0.015, 0.022 + 0.006 * (i % 3) as f32, -0.0445]), x.p([-0.078 + i as f32 * 0.015, 0.022 + 0.006 * (i % 3) as f32, -0.0445])], x.p([0.0; 3]), [120, 236, 190]);
    }
    for (i, c) in [RED, BLUE, [226, 190, 60]].into_iter().enumerate() {
        let at = x.p([0.012 + i as f32 * 0.032, 0.026, -0.040]);
        t.turned(&frame(at, x.v([0.0, 0.0, -1.0]), x.v([0.0, 1.0, 0.0]), 1.0), &[(0.0, -0.016), (0.010, -0.016), (0.012, 0.004)], 12, |_, _| c);
    }
    for i in 0..5 {
        let l = -0.080 + i as f32 * 0.036;
        t.slab(&x, [l, -0.046, -0.046], [l + 0.016, -0.018, -0.03], if i == 3 { RED } else { DARK });
    }
    // Where the hoses go in, and the hoses, down to the box's sides.
    for (side, c) in [(-1.0f32, BLUE), (1.0, RED)] {
        let at = out(side * 0.105, 0.455, 0.0);
        let f = facing(side * 0.105);
        t.turned(&frame(at, f, torso.v([0.0, 1.0, 0.0]), 1.0), &[(0.0, -0.040), (0.020, -0.040), (0.024, -0.034), (0.024, -0.018), (0.033, -0.016), (0.035, 0.006)], 18, |r, _| if r < 3 { STEEL } else { c });
        let (a, b, d) = (add(at, mul(f, 0.038)), add(out(side * 0.165, 0.395, 0.0), mul(facing(side * 0.165), 0.052)), x.p([side * 0.104, -0.012, -0.005]));
        let run: Vec<(V3, f32)> = (0..=26).map(|i| { let k = i as f32 / 26.0; let p = std::array::from_fn(|j| (1.0 - k).powi(2) * a[j] + 2.0 * k * (1.0 - k) * (2.0 * b[j] - 0.5 * (a[j] + d[j])) + k * k * d[j]); (p, if i % 2 == 0 { 0.0145 } else { 0.0125 }) }).collect();
        t.limb(&run, 12, |i| shade([196, 198, 200], if i % 2 == 0 { 1.0 } else { 0.72 }));
    }
    // Where he's going, on a patch.
    let (x0, x1, y0, y1) = (-0.292, -0.196, 0.428, 0.508);
    const N: usize = 5;
    for i in 0..N {
        let (a, b) = (lerp(x0, x1, i as f32 / N as f32), lerp(x0, x1, (i + 1) as f32 / N as f32));
        let mat = color([255, 255, 255]).shows(0, [(i * 200 / N) as u16, 0, (200 / N) as u16, 132], false);
        t.flat([out(a, y0, 0.010), out(b, y0, 0.010), out(b, y1, 0.010), out(a, y1, 0.010)], torso.p([0.0, 0.48, 0.0]), mat);
    }
}

/// His helmet, which is somebody else's size: under his right arm, and that arm round it.
fn helmet(t: &mut Tailor) {
    let torso = t.j.torso;
    let at = [-0.415, 0.345, -0.300];
    const R: f32 = 0.118;
    let x = frame(torso.p(at), torso.v(norm([-0.25, 0.10, -1.0])), torso.v([0.0, 1.0, 0.0]), 1.0);
    let shell: Vec<(f32, f32)> = (0..=16).map(|i| { let a = i as f32 / 16.0 * 2.9 + 0.05; (R * a.sin(), -R * a.cos()) }).collect();
    t.turned(&x, &shell, 36, |r, _| if r < 5 { [40, 30, 22] } else if r < 6 { STEEL } else { WHITE });
    // Its visor: gold, dark, and the dawn in it.
    let visor: Vec<(f32, f32)> = (0..=7).map(|i| { let a = i as f32 / 7.0 * 1.0; ((R + 0.006) * a.sin(), -(R + 0.006) * a.cos()) }).collect();
    t.turned(&x, &visor, 36, |r, i| { let k = (i as f32 / 36.0 * TAU).cos(); if k < -0.05 { mix([54, 36, 24], [104, 66, 30], r as f32 / 7.0) } else { mix([176, 116, 48], [236, 186, 104], (r as f32 / 7.0 * k).clamp(0.0, 1.0)) } });
    // Room for two ears, and the ring at the bottom of it.
    for side in [-1.0, 1.0] {
        t.puff(&x, [side * 0.080, 0.092, 0.012], [0.046, 0.046, 0.030], 6, WHITE);
    }
    let foot = frame(x.p([0.0, -0.092, 0.01]), x.v([0.0, -1.0, 0.0]), x.v([0.0, 0.0, 1.0]), 1.0);
    t.turned(&foot, &[(0.0, -0.030), (0.066, -0.030), (0.080, -0.026), (0.084, -0.006), (0.080, 0.004)], 32, |r, _| if r == 0 { DARK } else if r == 2 { RED } else { STEEL });
    // The arm goes round the outside of it, to a hand underneath.
    let hand = x.p([0.01, -0.128, -0.075]);
    sleeve(t, torso.p([-0.405, 0.478, 0.02]), hand, torso.v([-1.0, -0.15, 0.1]), 0.33);
}

/// An arm of the suit from `from` to `to`, its elbow toward `pole`, each half of it `long` or as much more as it has to be; and the glove at the end
/// of it.
fn sleeve(t: &mut Tailor, from: V3, to: V3, pole: V3, long: f32) {
    let d = sub(to, from);
    let far = dot(d, d).sqrt().max(1e-4);
    // It's never quite straight: it's a suit.
    let long = (far * 0.545).max(long);
    let along = mul(d, 1.0 / far);
    let p = sub(pole, mul(along, dot(pole, along)));
    let p = if dot(p, p) > 1e-6 { norm(p) } else { [0.0, -1.0, 0.0] };
    let bow = (long * long - (far / 2.0).powi(2)).max(0.0009).sqrt();
    let elbow = add(add(from, mul(d, 0.5)), mul(p, bow));
    // It's thick, and stiff: round at the shoulder, rings of it where it bends, and a cuff.
    let cap = [(0.105, 0.0), (0.098, 0.040), (0.076, 0.078), (0.040, 0.103)].map(|(back, r)| (add(from, mul(norm(sub(from, elbow)), back)), r));
    let run: Vec<(V3, f32)> = cap.into_iter().chain((0..=34).map(|i| {
        let k = i as f32 / 34.0;
        let at: V3 = std::array::from_fn(|j| (1.0 - k).powi(2) * from[j] + 2.0 * k * (1.0 - k) * (elbow[j] + 0.35 * (elbow[j] - (from[j] + to[j]) * 0.5)) + k * k * to[j]);
        let bends = 0.007 * (k * 62.0).sin() * hop(span(k, 0.26, 0.46));
        let r = lerp(lerp(0.112, 0.090, smooth(k / 0.3)), 0.066, smooth(span(k, 0.35, 0.6))) + bends;
        (at, if k > 0.93 { 0.071 } else { r })
    })).collect();
    t.limb(&run, 22, |i| { let k = i.saturating_sub(4) as f32 / 34.0; if k > 0.91 { BLUE } else { shade(WHITE, 1.0 - 0.16 * hop(span(k, 0.26, 0.46)) * (0.5 - 0.5 * (k * 62.0).sin())) } });
    let before = run[run.len() - 3].0;
    let fore = norm(sub(to, before));
    let x = frame(add(to, mul(fore, 0.030)), fore, t.j.torso.v([0.0, 1.0, 0.0]), 1.0);
    t.puff(&x, [0.0, 0.0, 0.0], [0.050, 0.036, 0.058], 6, [198, 198, 196]);
    for i in 0..4 {
        let l = -0.034 + i as f32 * 0.0225;
        let finger = [(x.p([l, 0.006, -0.035]), 0.0145), (x.p([l * 1.05, 0.004, -0.070]), 0.0145), (x.p([l * 1.05, -0.018, -0.088]), 0.0135), (x.p([l * 1.05, -0.030, -0.088]), 0.0)];
        t.limb(&finger, 9, |i| if i == 2 { [96, 98, 104] } else { [206, 206, 204] });
    }
}

/// The arm that's free, its hand where `with` says, in thousandths.
fn arms(t: &mut Tailor) {
    mark(t);
    let torso = t.j.torso;
    let to = [0, 1, 2].map(|i| f32::from(t.with[i]) / 1000.0);
    // By his side it's out from him; across him it's before him, or it'd go through.
    let front = smooth(span(-to[2], 0.10, 0.20));
    sleeve(t, torso.p([0.405, 0.478, lerp(0.02, -0.05, front)]), torso.p(to), torso.v([lerp(1.0, 0.75, front), -0.5, lerp(0.15, -1.3, front)]), 0.205);
}

/// The reporter's part of it: a microphone, whose it is, and the paw that has it.
fn mike() -> Mesh {
    made(&him(), 413, [0; 4], |t| {
        mark(t);
        let (top, foot) = ([0.33, 0.545, -0.70], [0.55, 0.20, -0.86]);
        let way = norm(sub(top, foot));
        let x = frame(top, way, [0.0, 0.0, -1.0], 1.0);
        t.turned(&x, &[(0.0, -0.046), (0.020, -0.042), (0.036, -0.026), (0.042, -0.004), (0.036, 0.020), (0.022, 0.034), (0.016, 0.040), (0.015, 0.30)], 22, |r, i| if r < 6 { shade([54, 56, 62], if (r + i) % 2 == 0 { 1.0 } else { 0.78 }) } else { [26, 28, 32] });
        // Its cube, a side of it to us.
        let c = frame(add(top, mul(way, -0.095)), norm([-0.35, 0.05, -1.0]), way, 1.0);
        const H: f32 = 0.043;
        t.slab(&c, [-H, -H, -H], [H, H, H], [240, 240, 236]);
        t.flat([c.p([-H, -H, -H - 0.001]), c.p([H, -H, -H - 0.001]), c.p([H, H, -H - 0.001]), c.p([-H, H, -H - 0.001])], c.p([0.0; 3]), color([255, 255, 255]).shows(0, [200, 0, 132, 132], false));
        let fur = [150, 122, 98];
        let hold = add(top, mul(way, -0.205));
        let f = frame(hold, norm([-0.6, 0.15, -1.0]), way, 1.0);
        t.puff(&f, [0.018, 0.0, 0.016], [0.044, 0.044, 0.036], 6, fur);
        for i in 0..4 {
            let y = 0.032 - i as f32 * 0.021;
            t.limb(&[(f.p([0.040, y, -0.004]), 0.012), (f.p([0.022, y, -0.030]), 0.0125), (f.p([-0.010, y, -0.030]), 0.0125), (f.p([-0.024, y, -0.010]), 0.0)], 9, |_| fur);
        }
        t.limb(&[(f.p([0.030, -0.02, 0.02]), 0.034), (f.p([0.075, -0.10, 0.04]), 0.040), (f.p([0.17, -0.33, 0.09]), 0.064)], 16, |i| if i == 0 { [230, 230, 226] } else { [34, 78, 82] });
    })
}

/// What's printed on things: where he's going, and whose microphone it is.
fn badges() -> Print {
    let mut s = Stage::new(480, 480);
    s.ground([240, 240, 236]);
    // A round patch: where he's going.
    s.fill(&Path::rect(0.0, 0.0, 200.0, 132.0), &Map::ID, WHITE);
    let flat = Map([1.38, 0.0, -38.0, 0.0, 1.0, 0.0]);
    s.fill(&Path::circle((100.0, 66.0), 63.0), &flat, ORANGE);
    s.fill(&Path::circle((100.0, 66.0), 57.0), &flat, [14, 40, 66]);
    s.fill(&Path::circle((100.0, 66.0), 33.0), &flat, [226, 178, 128]);
    for (y, tall) in [(48.0, 5.0), (61.0, 8.0), (78.0, 5.0)] {
        s.fill(&Path::round(70.0, y, 60.0, tall, 2.5), &flat, [176, 112, 74]);
    }
    s.fill(&Path::ellipse((112.0, 73.0), 8.0, 4.5), &flat, [200, 76, 50]);
    s.fill(&Path::ribbon(&[(52.0, 92.0), (100.0, 74.0), (150.0, 40.0)], |k| 1.0 + 3.0 * (1.0 - (2.0 * k - 1.0).abs())), &flat, [250, 246, 236]);
    // And the cube's side.
    s.fill(&Path::rect(200.0, 0.0, 132.0, 132.0), &Map::ID, [244, 244, 240]);
    s.fill(&Path::rect(200.0, 104.0, 132.0, 28.0), &Map::ID, [226, 78, 34]);
    s.fill(&logo().all.moved(&put(266.0 - look::WIDE * 24.0, 24.0, 48.0, 0.0)), &Map::ID, [16, 74, 82]);
    live::screen(&s)
}

// --- The pad ---------------------------------------------------------------------------------------------------------------------------------

/// Where the rocket stands on the picture: the middle of it, and the ground under it; how tall it is, and how wide its own picture is for that.
const STANDS: (f32, f32) = (486.0, 302.0);
const TALL: f32 = 252.0;
const ROCKET: (f32, f32) = (150.0, 480.0);
/// When it lights, and when it's off the ground.
const LIT: f32 = 0.0;
const OFF: f32 = 0.85;

/// What's behind him: the pad at dawn, without its rocket; the rocket; and what comes out from under it.
struct Pad {
    plate: Vec<u8>,
    rocket: Sheet,
    puffs: [Sheet; 3],
}

/// How far up the rocket is.
fn up(at: f32) -> f32 {
    let t = (at - OFF).max(0.0);
    30.0 * t * t + 5.0 * t * t * t
}

impl Pad {
    fn new(w: usize, h: usize) -> Pad {
        Pad { plate: plate(w, h), rocket: rocket(h as f32 / 480.0 * TALL / ROCKET.1), puffs: std::array::from_fn(|i| puff(i, (h as f32 / 480.0 * 110.0) as usize)) }
    }

    fn draw(&self, s: &mut Stage, at: f32, kick: f32) {
        s.pixels_mut().copy_from_slice(&self.plate);
        let (x, high) = (STANDS.0, up(at));
        let base = STANDS.1 - high;
        // The arms that hold it, till they don't.
        let open = smooth(span(at, OFF - 0.35, 0.5));
        for y in [92.0, 150.0, 214.0] {
            let to = lerp(x + 12.0, 528.0, open);
            s.fill(&Path::rect(to, y, 530.0 - to, 5.0), &Map::ID, [150, 62, 46]);
            s.fill(&Path::rect(to, y + 5.0, 530.0 - to, 2.0), &Map::ID, [92, 40, 38]);
        }
        let wide = TALL * ROCKET.0 / ROCKET.1;
        if base > -30.0 {
            s.sheet(&self.rocket, [x - wide / 2.0, base - TALL, wide, TALL], &Map::ID, How::Over, 1.0);
        }
        let lit = at - LIT;
        if lit > 0.0 {
            self.smoke(s, at);
            // Its fire, and what that does to all of it.
            let gone = smooth(span(base, -260.0, 240.0));
            let burns = (smooth(lit / 0.12) * (0.86 + 0.14 * (at * 47.0).sin() * (at * 29.0).cos()) + 0.15 * kick) * gone;
            let long = lerp(16.0, 92.0, smooth(span(high, 0.0, 110.0)));
            let fire = |w: f32, l: f32| Path::svg(&format!("M{} {base}C{} {} {} {} {x} {}C{} {} {} {} {} {base}Z", x - w, x - w * 1.3, base + l * 0.4, x - w * 0.5, base + l * 0.7, base + l, x + w * 0.5, base + l * 0.7, x + w * 1.3, base + l * 0.4, x + w));
            s.fill(&fire(11.0, long), &Map::ID, Paint::Along((0.0, base), (0.0, base + long), &[(0.0, [255, 246, 214]), (0.5, [255, 190, 90]), (1.0, [240, 96, 30])]).how(How::Add).much(burns.min(1.0)));
            s.fill(&fire(6.0, long * 0.6), &Map::ID, Paint::Flat([255, 255, 240]).how(How::Add).much(burns.min(1.0)));
            s.glow.spot((x, base + long * 0.3), 60.0, [1.5 * burns, 1.0 * burns, 0.5 * burns]);
            s.glow.spot((x, base + long * 0.4), 190.0, [0.62 * burns, 0.30 * burns, 0.10 * burns]);
            s.develop();
        }
    }

    /// Smoke: along the ground, both ways, as long as it's low; and then a pillar of it, for the rocket to have been on.
    fn smoke(&self, s: &mut Stage, at: f32) {
        const EVERY: f32 = 0.072;
        let last = ((at - LIT) / EVERY) as i32;
        for i in (last - 80).max(0)..=last {
            let born = LIT + i as f32 * EVERY;
            let (age, high) = (at - born, up(born));
            if high > 330.0 || age < 0.0 {
                continue;
            }
            let c = |k: u32| chance(i as u32, k);
            let low = 1.0 - smooth(span(high, 10.0, 90.0));
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            // It goes fast at first, and then hangs.
            let went = 1.0 - (-age * 1.5).exp();
            let x = STANDS.0 + side * (low * lerp(40.0, 260.0, c(1)) + (1.0 - low) * 14.0 * c(1)) * went + 10.0 * age * low;
            let y = STANDS.1 - high + 6.0 - (low * 34.0 * c(2) + 6.0) * went * (0.6 + 0.5 * age) + (1.0 - low) * 26.0;
            let r = lerp(16.0, lerp(34.0, 68.0, c(3)).max(if i < 16 { 52.0 } else { 0.0 }) * lerp(0.55, 1.0, low), 1.0 - (-age * 1.3).exp()) + age * 5.0;
            // He's before it there.
            if x + r < 346.0 && x - r > 132.0 && y - r > 200.0 {
                continue;
            }
            let much = smooth(age / 0.10) * (1.0 - 0.75 * smooth(span(age, 2.6, 3.4))) * 0.95;
            s.sheet(&self.puffs[(c(4) * 3.0) as usize % 3], [x - r, y - r, r * 2.0, r * 2.0], &Map::ID, How::Over, much);
        }
    }
}

/// One puff of it, `w` pixels across, the Sun low on its left: balls of it, each lit as one.
fn puff(which: usize, w: usize) -> Sheet {
    let w = w.max(8);
    let c = |i: usize, k: u32| chance((which * 40 + i) as u32, k + 60);
    let balls: Vec<(f32, f32, f32)> = (0..15).map(|i| { let (a, far) = (i as f32 * 2.4 + c(i, 0), (i as f32 / 15.0).sqrt() * 0.58); (far * a.cos(), far * a.sin(), lerp(0.40, 0.19, i as f32 / 15.0) * lerp(0.8, 1.25, c(i, 1))) }).collect();
    let off = which as f32 * 211.0;
    Sheet::new(w, w, |x, y| {
        let at = |v: usize| (v as f32 + 0.5) / w as f32 * 2.0 - 1.0;
        let (u, v) = (at(x) + 0.16 * (cloud(at(x) * 60.0 + off, at(y) * 60.0, 34.0) - 0.5), at(y) + 0.16 * (cloud(at(x) * 60.0, at(y) * 60.0 + off, 34.0) - 0.5));
        // Whichever ball's nearest us is what's seen there.
        let (mut near, mut light, mut much) = (-1.0f32, 0.0, 0.0f32);
        for (bx, by, r) in &balls {
            let (du, dv) = ((u - bx) / r, (v - by) / r);
            let d2 = du * du + dv * dv;
            much = much.max(1.0 - smooth(span(d2.sqrt(), 0.72, 0.36)));
            if d2 < 1.0 {
                let up = (1.0 - d2).sqrt();
                if up * r + (0.6 - bx.hypot(*by)) * 0.4 > near {
                    (near, light) = (up * r + (0.6 - bx.hypot(*by)) * 0.4, -0.62 * du - 0.42 * dv + 0.45 * up);
                }
            }
        }
        let light = 0.38 + 0.44 * light - 0.20 * v - 0.12 * u;
        (mix([128, 112, 128], [255, 230, 208], light.clamp(0.0, 1.0)), much)
    })
}

/// The rocket, `k` pixels to a unit of its own.
fn rocket(k: f32) -> Sheet {
    let (w, h) = ((ROCKET.0 * k).ceil().max(4.0) as usize, (ROCKET.1 * k).ceil().max(8.0) as usize);
    let m = |s: &Stage| put(0.0, 0.0, k / s.k, 0.0);
    let x = ROCKET.0 / 2.0;
    let first = Path::rect(x - 33.0, 212.0, 66.0, 232.0);
    let second = Path::svg("M42 212V108L52 92H98L108 108V212Z");
    let third = Path::rect(x - 22.0, 52.0, 44.0, 42.0);
    let nose = Path::svg("M53 52L68 26H82L97 52Z").and(Path::rect(x - 2.0, 2.0, 4.0, 26.0));
    let fins = Path::svg("M42 392L24 448H42Z").and(Path::svg("M108 392L126 448H108Z"));
    let bells = Path::svg("M50 444H66L70 464H46Z").and(Path::svg("M84 444H100L104 464H80Z"));
    let white: Rgb = [240, 238, 232];
    let dark: Rgb = [40, 42, 48];
    let mut s = Stage::new(w, h);
    let at = m(&s);
    s.fill(&bells, &at, [70, 66, 68]);
    s.fill(&fins, &at, dark);
    for part in [&first, &second, &third, &nose] {
        s.fill(part, &at, white);
    }
    // What shows how it's turning: quarters of it, black.
    for (y, tall, odd) in [(212.0, 22.0, 0), (234.0, 22.0, 1), (404.0, 40.0, 0), (96.0, 14.0, 1)] {
        for i in 0..2 {
            s.fill(&Path::rect(x - 33.0 + 33.0 * ((i * 2 + odd) as f32) / 2.0, y, 16.5, tall), &at, dark);
        }
    }
    s.fill(&Path::rect(x - 33.0, 160.0, 66.0, 5.0), &at, [206, 74, 40]);
    s.fill(&Path::rect(x - 22.0, 84.0, 44.0, 5.0), &at, [206, 74, 40]);
    // Whose it is, down its side.
    let name = put(x - look::WIDE * 12.5, 300.0, 25.0, 0.0);
    s.fill(&logo().all.moved(&name), &at, [18, 92, 96]);
    let (px, cover) = (s.pixels().to_vec(), {
        let mut c = Stage::new(w, h);
        for part in [&bells, &fins, &first, &second, &third, &nose] {
            c.fill(part, &at, [255, 255, 255]);
        }
        c.pixels().to_vec()
    });
    Sheet::new(w, h, |px_x, px_y| {
        let i = (px_y * w + px_x) * 4;
        // How it's lit there: from its left, low; it's round.
        let u = ((px_x as f32 + 0.5) / k - x) / 34.0;
        let lit = (1.0 - ((u + 0.42) / 1.05).powi(2)).clamp(0.0, 1.0);
        let tint = [lerp(0.50, 1.06, lit), lerp(0.46, 0.94, lit), lerp(0.54, 0.84, lit)];
        let c = [px[i + 2], px[i + 1], px[i]];
        (std::array::from_fn(|j| (f32::from(c[j]) * tint[j]).min(255.0) as u8), f32::from(cover[i]) / 255.0)
    })
}

/// The pad and what's round it, at dawn.
fn plate(w: usize, h: usize) -> Vec<u8> {
    let mut s = Stage::new(w, h);
    const FAR: f32 = 316.0;
    let wide = s.wide();
    s.ground(Paint::Along((0.0, 0.0), (0.0, FAR), &[(0.0, [74, 104, 142]), (0.34, [134, 150, 172]), (0.62, [214, 178, 164]), (0.84, [244, 184, 138]), (1.0, [252, 204, 150])]));
    // Thin cloud, lit from under.
    s.each(&Path::rect(0.0, 0.0, wide, FAR), &Map::ID, How::Over, |x, y| {
        let k = cloud(x * 0.42 + y * 0.25, y * 2.6, 190.0) * 0.65 + cloud(x * 0.8 + 90.0, y * 4.4, 90.0) * 0.35;
        (mix([255, 214, 186], [255, 158, 120], y / FAR), smooth(span(k, 0.50, 0.26)) * lerp(0.55, 0.85, y / FAR))
    });
    s.fill(&Path::rect(0.0, 0.0, wide, FAR), &Map::ID, Paint::Round((40.0, FAR + 6.0), 560.0, &[(0.0, [190, 120, 70]), (0.12, [120, 66, 34]), (0.35, [54, 26, 14]), (0.70, [12, 5, 4]), (1.0, [0, 0, 0])]).how(How::Add));
    // The field.
    s.fill(&Path::rect(0.0, FAR, wide, 480.0 - FAR), &Map::ID, Paint::Along((0.0, FAR), (0.0, 480.0), &[(0.0, [158, 128, 92]), (0.18, [122, 106, 78]), (1.0, [62, 60, 50])]));
    s.each(&Path::rect(0.0, FAR, wide, 480.0 - FAR), &Map::ID, How::Over, |x, y| {
        let d = (y - FAR) / (480.0 - FAR);
        let k = 0.5 * cloud(x * 0.9 + 37.0 * (y * 0.13).sin(), y * 6.0, 47.0) + 0.5 * cloud(x * 0.31, y * 3.1, 83.0);
        (if k > 0.5 { [206, 164, 108] } else { [40, 42, 38] }, (k - 0.5).abs() * lerp(1.1, 0.7, d))
    });
    let trees: Vec<P> = (0..=64).map(|i| { let x = i as f32 / 64.0 * wide; (x, FAR - 3.0 - 6.0 * cloud(x * 3.0, 40.0, 60.0)) }).chain([(wide, FAR + 2.0), (0.0, FAR + 2.0)]).collect();
    s.fill(&Path::of(trees), &Map::ID, [96, 84, 88]);
    // A tank on a stalk, and what the lightning's meant to strike.
    s.fill(&Path::ellipse((20.0, 276.0), 10.0, 8.0).and(Path::rect(18.8, 280.0, 2.4, 36.0)), &Map::ID, [148, 124, 122]);
    for (x, top, k) in [(52.0, 96.0, 1.0f32), (612.0, 60.0, 1.2)] {
        let half = 3.2 * k;
        let mut mast = Path::ribbon(&[(x - half, FAR), (x - 0.5, top)], |_| 1.1).and(Path::ribbon(&[(x + half, FAR), (x + 0.5, top)], |_| 1.1)).and(Path::ribbon(&[(x, top), (x, top - 26.0)], |_| 0.9));
        for i in 0..16 {
            let (a, b) = (i as f32 / 16.0, (i + 1) as f32 / 16.0);
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            mast = mast.and(Path::ribbon(&[(x - side * half * (1.0 - a), lerp(FAR, top, a)), (x + side * half * (1.0 - b), lerp(FAR, top, b))], |_| 0.7));
        }
        s.fill(&mast, &Map::ID, [104, 92, 104]);
    }
    // What it stands on.
    s.fill(&Path::svg("M372 322L418 302H604L650 322V330H372Z"), &Map::ID, Paint::Along((372.0, 0.0), (650.0, 0.0), &[(0.0, [214, 178, 152]), (0.5, [168, 146, 144]), (1.0, [120, 108, 120])]));
    s.fill(&Path::rect(418.0, 300.0, 186.0, 4.0), &Map::ID, [226, 200, 178]);
    s.fill(&Path::svg("M458 330L466 306H506L514 330Z"), &Map::ID, [58, 50, 56]);
    // The tower beside it.
    let (l, r, top) = (528.0, 560.0, 70.0);
    let mut frame = Path::default();
    let mut back = Path::default();
    for i in 0..8 {
        let (a, b) = (lerp(300.0, top, i as f32 / 8.0), lerp(300.0, top, (i + 1) as f32 / 8.0));
        back = back.and(Path::ribbon(&[(l, a), (r, b)], |_| 1.8)).and(Path::ribbon(&[(r, a), (l, b)], |_| 1.8));
        frame = frame.and(Path::rect(l - 3.0, b, r - l + 6.0, 3.4));
    }
    s.fill(&back, &Map::ID, [126, 54, 46]);
    s.fill(&frame, &Map::ID, [186, 76, 50]);
    s.fill(&Path::rect(l - 1.0, top, 4.0, 300.0 - top), &Map::ID, [214, 96, 60]);
    s.fill(&Path::rect(r - 3.0, top, 4.0, 300.0 - top), &Map::ID, [134, 54, 46]);
    s.fill(&Path::rect(482.0, top - 6.0, 84.0, 5.0).and(Path::svg("M540 70V46H548V70Z")), &Map::ID, [176, 70, 48]);
    s.pixels().to_vec()
}
