//! The headlines: the last six seconds of a song, as the news has them. First an opening in navy, gold and silver: the Sun comes up over a globe
//! whose land is the channel's name, and six gold bars wheel the video away, go round the world, and shut on the title.
//!
//! Then it's cut dead, and nothing moves but the one who reads it, close to. There's no light, spark or beat in that half at all: it's to be
//! quiet after the first.

use std::f32::consts::{PI, TAU};

use pms_draw::solid::{Mesh, Rgb, Spot, V3, cross, add, color, mul, shade, sub, turn};

use super::super::house::Span;
use super::super::live::{self, Camera, Shot, quad};
use super::super::look::{cast_for, logo};
use super::super::show::{News, Show};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, hop, lerp, off, out, rung, smooth, span};
use crate::feed::motion::ink::{Eye, Path, put, turned};
use crate::feed::motion::letters::{Set, word};
use crate::feed::motion::relief::{Finish, Relief};
use crate::feed::motion::sheet::Sheet;
use crate::feed::motion::{How, Paint, Stage, Stops, along, faint, light, lit};
use crate::feed::pic::{Rect, mix};
use crate::feed::safe;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;
use crate::mice::cast::{Level, built};
use crate::mice::{Detail, Mouse, Prop, Squeak, paws, rest};

/// How long all of it is, in seconds, the last of them the song's last; and how much of that is the opening.
const LONG: f32 = 6.0;
const OPENS: f32 = 1.8;
/// A song has to be this long to have made the news.
const SONG: f32 = 30.0;

/// Where whatever's to be read is, but for a set's picture, which is seen whole.
const SAFE: Rect = safe::title(640, 480);

/// All its letters.
static BLACK: Cast = Cast { role: "the headlines", cuts: &[Cut::new("Arial", 900, NORMAL), Cut::new("Segoe UI", 900, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };

pub(in super::super) struct Headlines {
    small: bool,
    /// The title, and the text it's of.
    title: Option<(String, Title)>,
    /// Silver, and gold.
    metals: [Finish; 2],
    /// The video's picture, while it's being wiped away, and what's behind everything in the opening: as the stage has its pixels.
    under: Vec<u8>,
    sky: Vec<u8>,
    /// That with the world's sea before it, once it's risen: for the Sun on its left, or on its right.
    risen: Option<(bool, Vec<u8>)>,
    /// The room behind the one who reads it, the same way, for a play of a song: it stays as it is through that, whatever's heard of the song
    /// meanwhile. And what's out of focus in it, which is half the work, and made a picture before the rest.
    room: Option<(u32, Vec<u8>)>,
    soft: Option<(u32, Sheet)>,
}

pub(in super::super) fn new(small: bool) -> Headlines {
    Headlines { small, title: None, metals: [Finish::of_metal(SILVER), Finish::of_metal(GOLDEN)], under: Vec::new(), sky: Vec::new(), risen: None, room: None, soft: None }
}

impl Show for Headlines {
    fn can(&self, news: &News) -> bool {
        news.long.is_some_and(|l| l.is_finite() && l > SONG)
    }

    fn span(&self, _: &News) -> Span {
        Span { before: LONG, after: 0.0, covers: (WIPED - LONG, 0.0) }
    }

    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, t: f32, news: &News) {
        let at = t + LONG;
        if at < OPENS {
            return self.opens(s, at, news);
        }
        self.told(s, camera, at - OPENS, news);
    }
}

// --- The opening

/// When the bars have wiped the video away, when they begin to close, and when they're shut, in seconds into it.
const WIPED: f32 = 0.34;
const CLOSES: f32 = 0.64;
const SHUT: f32 = 1.0;
/// How long the shutter's open, as the kit's is.
const OPEN: f32 = 1.0 / 60.0;

const NAVY: Rgb = [7, 26, 61];
/// Silver, with a cold sky over it and gold under it; and gold.
const SILVER: Stops<'static> = &[(0.0, [255, 255, 255]), (0.22, [244, 249, 255]), (0.40, [212, 224, 244]), (0.50, [178, 194, 224]), (0.60, [134, 152, 192]), (0.70, [98, 112, 154]), (0.80, [118, 112, 126]), (0.92, [206, 172, 112]), (1.0, [255, 226, 156])];
const GOLDEN: Stops<'static> = &[(0.0, [96, 52, 10]), (0.22, [206, 142, 34]), (0.42, [255, 226, 128]), (0.495, [255, 252, 224]), (0.52, [120, 66, 12]), (0.72, [206, 142, 40]), (1.0, [255, 232, 160])];
/// What a round bar of gold is like from the side of it the light's on to the other.
const ROUND: Stops<'static> = &[(0.0, [150, 88, 18]), (0.10, [226, 160, 44]), (0.24, [255, 220, 118]), (0.33, [255, 255, 236]), (0.42, [255, 226, 126]), (0.60, [214, 146, 34]), (0.78, [132, 72, 12]), (0.90, [98, 48, 6]), (1.0, [206, 142, 52])];

/// How far under the middle of the picture the title is: the world's over it, with the channel's name on it.
const UNDER: f32 = 98.0;

/// Its words, about their own middle: each line's shape, its top and how tall it is, the rules beside a short one, and how tall it all is.
struct Title {
    lines: Vec<(Path, f32, f32)>,
    /// As many of those as are in relief yet: it's a few milliseconds' work for each.
    relief: Vec<Relief>,
    rules: Vec<[f32; 4]>,
    tall: f32,
    /// Its widest line as a set has it: a block for each letter.
    blocks: Path,
}

/// How wide it is at the most, for a set and for the channel's own picture: there it's in title safe when it's come as near as it does.
const WIDE: [f32; 2] = [548.0, 494.0];

impl Title {
    /// `text` on one line, or on two where that makes it bigger: a short word over a long one's half as tall.
    fn of(text: &str, widest: f32) -> Title {
        let cast = cast_for(text, &BLACK);
        let fit = |text: &str| { let w = word(cast, text, 0.015); let cap = (widest / w.wide.max(0.1)).min(66.0); (w, cap) };
        let words: Vec<&str> = text.split_whitespace().collect();
        let (one, cap) = fit(&words.join(" "));
        let mut lines = vec![(one, cap)];
        let mut best = cap * 1.15;
        for i in 1..words.len() {
            let two = [fit(&words[..i].join(" ")), fit(&words[i..].join(" "))];
            let cap = two[0].1.min(two[1].1);
            if cap > best {
                best = cap;
                let most = two[0].0.wide.max(two[1].0.wide);
                lines = two.into_iter().map(|(w, _)| { let k = if w.wide < most * 0.55 { 0.50 } else { 1.0 }; (w, cap * k) }).collect();
            }
        }
        let gap = 13.0;
        let tall = lines.iter().map(|(_, cap)| cap).sum::<f32>() + gap * (lines.len() - 1) as f32;
        let wide = lines.iter().map(|(w, cap)| w.wide * cap).fold(0.0, f32::max);
        let (mut at, mut y) = (Vec::new(), -tall / 2.0);
        let mut rules = Vec::new();
        for (w, cap) in &lines {
            let half = w.wide * cap / 2.0;
            at.push((w.path().moved(&put(-half, y, *cap, 0.0)), y, *cap));
            // What a short line leaves to each side of it has a rule in it.
            if wide / 2.0 - half > 60.0 {
                rules.push([half + 18.0, y + cap / 2.0 - 2.5, wide / 2.0 - half - 18.0, 5.0]);
            }
            y += cap + gap;
        }
        let blocks = lines.iter().max_by(|a, b| (a.0.wide * a.1).total_cmp(&(b.0.wide * b.1))).map_or(Path::default(), |(w, cap)| {
            let block = |x: f32, wide: f32| Path::rect((x - w.wide / 2.0) * cap + 4.0, -cap / 2.0, (wide * cap - 8.0).max(4.0), *cap);
            Path { runs: w.letters.iter().flat_map(|l| block(l.x, l.wide).runs).collect() }
        });
        Title { lines: at, relief: Vec::new(), rules, tall, blocks }
    }

    /// The next of its lines cut in relief: whether there was one.
    fn cut(&mut self) -> bool {
        let next = self.lines.get(self.relief.len()).map(|(path, ..)| Relief::new(path.clone(), 8.0, 1.5));
        let any = next.is_some();
        self.relief.extend(next);
        any
    }
}

/// A bar at a moment: a round one, from one end of it to the other, and how thick it is at each.
#[derive(Clone, Copy)]
struct Bar {
    ends: [V3; 2],
    wide: [f32; 2],
}

/// Which way the first of them points as they come: so that when they're to be level, none's all but level already.
const START: f32 = -std::f32::consts::FRAC_PI_6;
/// How fast they go round the world, in radians a second.
const ROUNDS: f32 = 4.62;
/// When they're level, over the title and under it, and begin to shut on it; and how far apart they are then, more than when they've shut.
const LEVEL: f32 = 0.86;
const APART: f32 = 84.0;

/// How far round the wheel's gone: a sixth of the way while they wipe, and on from there.
fn spun(u: f32) -> f32 {
    let k = span(u, 0.05, WIPED - 0.05);
    PI / 3.0 * (0.62 * k + 0.38 * k * k) + ROUNDS * (u - WIPED).max(0.0)
}

/// How far back it's tipped, to go round the world and not only past it: once they're clear of that.
fn tilted(u: f32) -> f32 {
    1.16 * smooth(span(u, 0.39, 0.23)) * (1.0 - smooth(span(u, CLOSES, LEVEL - CLOSES)))
}

/// Bar `i`, at `u` seconds: the words it shuts on are `half` tall each way.
fn bar(i: usize, u: f32, half: f32) -> Bar {
    let from = START + i as f32 * PI / 3.0;
    let begun = from + spun(CLOSES);
    // On round to the next way that's level: which side of the words that leaves it on, and which it is there, the nearest to them first.
    let level = (begun / PI).ceil() * PI;
    let side = if begun.sin() > 0.0 { 1.0 } else { -1.0 };
    let nth = (((level - begun) / (PI / 3.0)) as usize).min(2);
    let k = span(u, CLOSES, LEVEL - CLOSES);
    let (a, far) = (ROUNDS * (LEVEL - CLOSES), level - begun);
    let way = if u < CLOSES { from + spun(u) } else { begun + a * k * (1.0 - k) * (1.0 - k) + far * k * k * (3.0 - 2.0 * k) };
    // Out of the middle of the picture past its corners; then clear of the world, each as long as leaves both its ends in sight; and level, out to
    // both sides.
    let (thrust, clear, there) = (out(span(u, 0.0, 0.14)), smooth(span(u, WIPED - 0.07, 0.15)), smooth(k));
    let shoots = smooth(span(u, LEVEL - 0.05, 0.12));
    let long = lerp(lerp(lerp(10.0, 560.0, thrust), 230.0, clear), 760.0, shoots);
    let middle = lerp(lerp(long / 2.0, 200.0 + 115.0, clear), 0.0, there);
    // They shut one after another, the nearest to the words first.
    let shut = off(span(u, LEVEL - 0.03, SHUT - 0.03 * (2 - nth) as f32 - LEVEL + 0.03));
    let slot = side * (half + 9.0 + [0.0, 20.0, 34.0][nth] + APART * (1.0 - shut));
    let aside = slot * level.cos().signum() * there;
    let (s, c) = way.sin_cos();
    let tilt = [tilted(u), 0.0, 0.0];
    let end = |along: f32| { let p = turned([c * along - s * aside, s * along + c * aside, 0.0], tilt); [p[0], p[1] + UNDER * there, p[2]] };
    let thick = [19.0, 12.0, 7.0][nth];
    Bar { ends: [end(middle - long / 2.0), end(middle + long / 2.0)], wide: [lerp(8.0, 34.0, clear), lerp(62.0, 34.0, clear)].map(|w| lerp(w, thick, shut)) }
}

impl Bar {
    /// How far away its middle is.
    fn far(&self) -> f32 {
        (self.ends[0][2] + self.ends[1][2]) / 2.0
    }

    /// Each end of it in the picture, and how far that is to a side of it there; the part that's behind the camera cut off.
    fn seen(&self, eye: &Eye) -> Option<[(P, f32); 2]> {
        const NEAR: f32 = 60.0;
        let z = self.ends.map(|p| eye.sees(p)[2]);
        if z[0] < NEAR && z[1] < NEAR {
            return None;
        }
        let cut = |i: usize| -> Option<(P, f32)> {
            let j = 1 - i;
            let k = if z[i] < NEAR { ((NEAR + 1.0 - z[i]) / (z[j] - z[i])).clamp(0.0, 1.0) } else { 0.0 };
            let p: V3 = std::array::from_fn(|n| lerp(self.ends[i][n], self.ends[j][n], k));
            eye.point(p).map(|(at, one)| (at, lerp(self.wide[i], self.wide[j], k) / 2.0 * one))
        };
        Some([cut(0)?, cut(1)?])
    }
}

impl Headlines {
    /// The opening, `u` seconds into it.
    fn opens(&mut self, s: &mut Stage, u: f32, news: &News) {
        let text = t::HEADLINES.t();
        if self.title.as_ref().is_none_or(|(was, _)| was != text) {
            self.title = Some((text.to_string(), Title::of(text, WIDE[usize::from(!self.small)])));
        }
        let half = self.title.as_ref().map_or(50.0, |(_, t)| t.tall / 2.0 + 13.0);
        if let Some((_, title)) = &mut self.title && !self.small {
            // A line of it a picture, while there's the least to draw; and what's left of it once it's there.
            if u > 0.42 {
                title.cut();
            }
            while u >= SHUT && title.cut() {}
        }
        if u < WIPED {
            self.under.clear();
            self.under.extend_from_slice(s.pixels());
        }
        let mid = s.middle();
        let hit = u - SHUT;
        // It jolts as they shut, and goes on in.
        let jolt = rung(hit, 9.0, 11.0) * 9.0;
        let eye = Eye::new([0.0, jolt, -640.0 + 26.0 * hit.max(0.0)], [0.0, jolt, 0.0], 0.0, 640.0, mid);
        let right = news.chance(3) < 0.5;
        let risen = RISEN[usize::from(!self.small)];
        let sun = (mid.0 + if right { 1.0 } else { -1.0 } * 0.74 * risen.1, risen.0 - 0.68 * risen.1);
        let world = World::at(u, jolt, sun, mid, risen);
        let bars: [[Bar; 2]; 6] = std::array::from_fn(|i| [bar(i, u - OPEN, half), bar(i, u, half)]);
        let draw = |s: &mut Stage, behind: bool| {
            let mut order: Vec<&[Bar; 2]> = bars.iter().filter(|b| (b[1].far() > 1.0) == behind).collect();
            order.sort_by(|a, b| b[1].far().total_cmp(&a[1].far()));
            for [was, now] in order {
                gold_bar(s, &eye, was, now);
            }
        };
        if u < CLOSES + RISES {
            self.sky(s);
            if !self.small {
                ghosts(s, u);
            }
            draw(s, true);
            world.sea(s, self.small);
        } else {
            self.risen(s, right, sun, jolt);
        }
        world.land(s, u, self.small);
        if u < WIPED {
            self.unwiped(s, u);
        }
        if hit > -0.2 {
            let glass = smooth(span(hit, -0.1, 0.12));
            let (top, low) = (mid.1 + UNDER - half, mid.1 + UNDER + half);
            s.fill(&Path::rect(-400.0, -half, 800.0, half * 2.0), &eye.card([0.0, UNDER, 0.0], [0.0; 3], 1.0), Paint::Along((0.0, top), (0.0, low), &[(0.0, [24, 62, 138]), (0.10, [8, 24, 66]), (0.8, [5, 14, 42]), (1.0, [14, 40, 100])]).much(0.90 * glass));
        }
        draw(s, false);
        if hit > -0.2 {
            self.words(s, eye, u);
        }
        if u < 0.5 {
            // Where they all come from.
            let k = (1.0 - span(u, 0.24, 0.24)) * out(span(u, 0.0, 0.08));
            s.glow.spot(mid, 190.0, light([255, 214, 130], 0.9 * k));
            s.glint(mid, 170.0 * k, 6, START + spun(u) + PI / 6.0, light([255, 246, 220], 0.9));
        }
        if hit >= 0.0 {
            struck(s, eye, half, hit, self.small);
            flare(s, sun, mid, hit, news.cue.kick);
        }
        // What's cut to is made while there's the least else to do, a half of it a picture.
        if u > 0.55 && !self.wall(news) {
            self.made(s, news);
        }
        s.develop();
    }

    /// What's round it all: navy, with a light in it.
    fn sky(&mut self, s: &mut Stage) {
        if self.sky.len() != s.pixels().len() {
            s.ground(Paint::Round((s.middle().0, 190.0), 560.0, &[(0.0, [30, 82, 170]), (0.3, [17, 52, 122]), (0.65, NAVY), (1.0, [3, 9, 26])]));
            self.sky = s.pixels().to_vec();
        } else {
            s.pixels_mut().copy_from_slice(&self.sky);
        }
    }

    /// That and the sea, which don't change once the world's risen: they're only jolted, by whole rows.
    fn risen(&mut self, s: &mut Stage, right: bool, sun: P, jolt: f32) {
        if self.risen.as_ref().is_none_or(|(was, px)| *was != right || px.len() != s.pixels().len()) {
            self.sky(s);
            if !self.small {
                ghosts(s, CLOSES + RISES);
            }
            World::at(CLOSES + RISES, 0.0, sun, s.middle(), RISEN[usize::from(!self.small)]).sea(s, self.small);
            self.risen = Some((right, s.pixels().to_vec()));
        }
        let Some((_, px)) = &self.risen else { return };
        let (row, last) = (s.w * 4, s.h as isize - 1);
        let by = (jolt * s.h as f32 / 480.0).round() as isize;
        for (y, to) in s.pixels_mut().chunks_exact_mut(row).enumerate() {
            let from = (y as isize + by).clamp(0, last) as usize * row;
            to.copy_from_slice(&px[from..from + row]);
        }
    }

    /// The video, where none of them's been yet: a wedge ahead of each.
    fn unwiped(&self, s: &mut Stage, u: f32) {
        let (w, h) = (s.w, s.h);
        let turn = spun(u);
        if self.under.len() != w * h * 4 || turn >= PI / 3.0 - 0.002 {
            return;
        }
        let (was, now) = (self.under.as_chunks::<4>().0, s.pixels_mut().as_chunks_mut::<4>().0);
        for i in 0..6 {
            let from = START + i as f32 * PI / 3.0;
            // How far in from each of its two sides a pixel is: so much for each one across, from so much at the row's first.
            let sides = [(from + turn, 1.0f32), (from + PI / 3.0, -1.0)].map(|(a, way)| { let (sn, cs) = a.sin_cos(); (-sn * way, cs * way) });
            for y in 0..h {
                let v = y as f32 + 0.5 - h as f32 / 2.0;
                let at = sides.map(|(a, b)| (a, b * v + a * (0.5 - w as f32 / 2.0)));
                // From where to where it's in by that much of both.
                let within = |by: f32| -> (usize, usize) {
                    let (mut lo, mut hi) = (0.0f32, w as f32);
                    for (a, b) in at {
                        let x = (by - b) / if a.abs() < 1e-6 { 1e-6 } else { a };
                        if a >= 0.0 { lo = lo.max(x.ceil()) } else { hi = hi.min(x.floor() + 1.0) }
                    }
                    if hi > lo { (lo as usize, (hi as usize).min(w)) } else { (0, 0) }
                };
                let ((lo, hi), (from, to)) = (within(-0.5), within(0.5));
                let row = y * w;
                if to > from {
                    now[row + from..row + to].copy_from_slice(&was[row + from..row + to]);
                }
                for x in (lo..hi).filter(|x| to <= from || !(from..to).contains(x)) {
                    let k = at.iter().map(|(a, b)| (a * x as f32 + b + 0.5).clamp(0.0, 1.0)).fold(1.0, f32::min);
                    let (p, q) = (now[row + x], was[row + x]);
                    now[row + x] = std::array::from_fn(|c| lerp(f32::from(p[c]), f32::from(q[c]), k) as u8);
                }
            }
        }
    }

    /// The title, on its way and there.
    fn words(&self, s: &mut Stage, eye: Eye, u: f32) {
        let Some((_, title)) = &self.title else { return };
        let hit = u - SHUT;
        let [silver, gold] = &self.metals;
        if self.small {
            // What a set hasn't the room to say is as silver as that.
            let k = span(hit, -0.12, 0.12);
            let near = eye.card([0.0, UNDER - 60.0 * (1.0 - k), -300.0 * (1.0 - k)], [0.0; 3], 1.0);
            let shine = lerp(-1.3, 1.4, smooth(span(hit, 0.10, 0.60)));
            let (x, y) = (s.middle().0, s.middle().1 + UNDER);
            let at = |k: f32| (x + 300.0 * k, y + 20.0 * k);
            s.fill(&title.blocks, &near, Paint::Along((0.0, y - 30.0), (0.0, y + 30.0), &[(0.0, [255, 255, 255]), (0.45, [206, 220, 244]), (0.60, [140, 158, 198]), (1.0, [232, 214, 176])]).much(k));
            s.fill(&title.blocks, &near, Paint::Along(at(shine - 0.2), at(shine + 0.2), &[(0.0, [0; 3]), (0.5, [255, 255, 255]), (1.0, [0; 3])]).how(How::Add).much(k));
            return;
        }
        let turn = lerp(0.07, 0.0, out(span(hit, 0.0, 0.8)));
        if hit < 0.0 {
            // On its way, from over our heads.
            let card = |u: f32| { let k = span(u, SHUT - 0.2, 0.2); eye.card([0.0, lerp(-120.0, UNDER, k), lerp(-560.0, 0.0, k * (2.0 - k))], [0.0, turn, 0.0], 1.0) };
            let mid = s.middle().1 + UNDER;
            let all = Path { runs: title.lines.iter().flat_map(|(path, ..)| path.runs.iter().cloned()).collect() };
            s.moving(&all, u, card, Paint::Along((0.0, mid - 60.0), (0.0, mid + 60.0), &[(0.0, [150, 170, 206]), (0.5, [255, 255, 255]), (1.0, [150, 160, 190])]).much(smooth(span(u, SHUT - 0.2, 0.08))));
            return;
        }
        let sweep = lerp(-440.0, 480.0, smooth(span(hit, 0.10, 0.60)));
        for [x, y, w, h] in &title.rules {
            for side in [-1.0f32, 1.0] {
                let r = Path::rect(if side > 0.0 { *x } else { -x - w }, *y, *w, *h);
                let at = s.middle().1 + UNDER + y;
                s.fill(&r, &eye.card([0.0, UNDER, 0.0], [0.0, turn, 0.0], 1.0), Paint::Along((0.0, at), (0.0, at + h), &[(0.0, [255, 240, 176]), (1.0, [176, 112, 24])]));
            }
        }
        for (relief, (_, top, cap)) in title.relief.iter().zip(&title.lines) {
            s.stand(relief, &eye, ([0.0, UNDER, 0.0], [0.0, turn, 0.0], 1.0), 15.0, gold, |p| {
                let v = (p.v - top) / cap - 0.5;
                // Cut to a ridge down the middle of every stroke, as if with a chisel: each side of that's flat.
                let (x, y) = (p.n[0], p.n[1]);
                let l = x.hypot(y);
                let k = if l > 0.05 { 0.62 / l } else { 0.0 };
                let c = silver.facing(x * k + p.u / 270.0 * 0.25, y * k + v * 0.34 + x * k * 0.38 - 0.10);
                let near = 1.0 - ((p.u + p.v * 0.6 - sweep) / 46.0).abs();
                if near > 0.0 { mix(c, [255, 255, 255], near * 0.9) } else { c }
            });
        }
    }
}

/// One of the bars, from where it was as the shutter opened to where it is: as soft across as it's gone, and as gold all the way over.
fn gold_bar(s: &mut Stage, eye: &Eye, was: &Bar, now: &Bar) {
    let Some(a) = now.seen(eye) else { return };
    let b = was.seen(eye).unwrap_or(a);
    let (from, to) = (a[0].0, a[1].0);
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let long = dx.hypot(dy);
    if !long.is_finite() || long < 1.0 {
        return;
    }
    let n = (-dy / long, dx / long);
    // How far out to each side of where it is now it's been, at each end of it, and how far it's gone there: no farther than leaves most of it
    // solid, since gold that's thin is only brown.
    let edge: [(f32, f32, f32); 2] = std::array::from_fn(|e| {
        let most = 1.3 * a[e].1;
        let gone = ((b[e].0.0 - a[e].0.0) * n.0 + (b[e].0.1 - a[e].0.1) * n.1).clamp(-most, most);
        ((-a[e].1).min(gone - b[e].1), a[e].1.max(gone + b[e].1), gone.abs())
    });
    let at = |e: usize, off: f32| (a[e].0.0 + n.0 * off, a[e].0.1 + n.1 * off);
    let all = Path::of(vec![at(0, edge[0].0), at(1, edge[1].0), at(1, edge[1].1), at(0, edge[0].1)]);
    // The light's up on the left; and each time one's square to it, all of that side of it flashes.
    let lit_from = n.0 * -0.45 + n.1 * -0.89;
    s.glow.fill(&all, &Map::ID, light([255, 196, 92], 0.20));
    if edge[0].2.max(edge[1].2) < 0.6 && (a[0].1 - a[1].1).abs() < 0.6 {
        // It's all but still, and as thick all along.
        let ends = (at(0, edge[0].0), at(0, edge[0].1));
        s.fill(&all, &Map::ID, if lit_from >= 0.0 { Paint::Along(ends.1, ends.0, ROUND) } else { Paint::Along(ends.0, ends.1, ROUND) });
        return;
    }
    let gold: [Rgb; 65] = std::array::from_fn(|i| {
        let x = i as f32 / 32.0 - 1.0;
        let c = along(ROUND, 0.5 - 0.5 * x * lit_from.signum() * (0.55 + 0.45 * lit_from.abs()));
        lit(c, 0.30 * (1.0 - lit_from.abs()) * (1.0 - x * x))
    });
    let over = 1.0 / (long * long);
    s.each(&all, &Map::ID, How::Over, |x, y| {
        let (x, y) = (x - from.0, y - from.1);
        let k = ((x * dx + y * dy) * over).clamp(0.0, 1.0);
        let (lo, hi) = (lerp(edge[0].0, edge[1].0, k), lerp(edge[0].1, edge[1].1, k));
        let wide = (hi - lo).max(1e-3);
        let q = ((x * n.0 + y * n.1 - lo) / wide).clamp(0.0, 1.0);
        let soft = lerp(edge[0].2, edge[1].2, k) / wide;
        let much = if soft < 0.02 { 1.0 } else { (q.min(1.0 - q) / soft).min(1.0) * ((1.0 - soft) / soft).clamp(0.0, 1.0) };
        (gold[((q * 64.0 + 0.5) as usize).min(64)], much)
    });
    // The end of it that's to us, as far as that's turned to us: it's round.
    let [p, q] = now.ends.map(|p| eye.sees(p));
    let (e, near, way) = if p[2] < q[2] { (0, p, sub(p, q)) } else { (1, q, sub(q, p)) };
    let to_us = -(way[0] * near[0] + way[1] * near[1] + way[2] * near[2]) / (way.map(|v| v * v).iter().sum::<f32>().sqrt() * near.map(|v| v * v).iter().sum::<f32>().sqrt()).max(1e-3);
    if to_us > 0.02 && a[e].1 > 2.0 {
        let (c, r) = a[e];
        let end = Path::circle((0.0, 0.0), 1.0);
        let by = |k: f32| Map([dx / long * r * to_us, n.0 * r, c.0 + (b[e].0.0 - c.0) * k, dy / long * r * to_us, n.1 * r, c.1 + (b[e].0.1 - c.1) * k]);
        s.moving(&end, 0.0, |t| by(-t / OPEN), Paint::Along((c.0, c.1 - r), (c.0, c.1 + r), &[(0.0, [255, 232, 150]), (0.5, [236, 176, 64]), (1.0, [150, 90, 20])]));
    }
}

/// What it's called, huge and faint, going by behind it all, and seen through the world as if that were glass.
fn ghosts(s: &mut Stage, u: f32) {
    let text = t::HEADLINES.t();
    let w = word(cast_for(text, &BLACK), text, 0.02);
    for (i, (y, cap, way)) in [(26.0, 132.0, -1.0f32), (322.0, 132.0, 1.0)].into_iter().enumerate() {
        let x = s.middle().0 - w.wide * cap / 2.0 + way * (u - 0.9) * (190.0 + 60.0 * i as f32);
        s.say(&w, (x, y), cap, Set::Left, faint([88, 150, 236], 0.13));
    }
}

/// How long the world is coming up from the middle of the picture to where it's over the title; and how far down its middle is there, and how big,
/// for a set and for the channel's own picture: there the name on it is in title safe.
const RISES: f32 = 0.32;
const RISEN: [P; 2] = [(192.0, 182.0), (196.0, 171.0)];

/// The world, as it is at a moment: its middle and how big, how much of it's come, and which way its light is.
struct World {
    c: P,
    r: f32,
    grown: f32,
    toward: P,
}

impl World {
    fn at(u: f32, jolt: f32, sun: P, (mx, my): P, (down, big): P) -> World {
        let (grown, up) = (out(span(u, 0.0, 0.3)), smooth(span(u, CLOSES, RISES)));
        let (c, r) = ((mx, lerp(my, down, up) - jolt), lerp(4.0 + 150.0 * grown, big, up));
        // It's lit from up on the other side until the Sun's there.
        World { c, r, grown, toward: (c.0 + (sun.0 - c.0) * lerp(-0.45, 0.8, up), c.1 + (sun.1 - c.1) * lerp(0.42, 0.8, up)) }
    }

    /// Its sea, and the air round it.
    fn sea(&self, s: &mut Stage, small: bool) {
        let World { c, r, grown, toward } = *self;
        let l = (toward.0 - c.0).hypot(toward.1 - c.1).max(1e-3) / r;
        let edge = |k: f32| (c.0 + (toward.0 - c.0) / l * k, c.1 + (toward.1 - c.1) / l * k);
        s.fill(&Path::circle(c, r), &Map::ID, Paint::Along(edge(1.0), edge(-1.0), &[(0.0, [40, 104, 200]), (0.3, [22, 70, 156]), (0.62, [10, 36, 94]), (1.0, [3, 11, 36])]));
        s.fill(&Path::ring(c, r + 1.0, if small { 8.0 } else { 4.0 }, 0.0, TAU), &Map::ID, Paint::Round(toward, r * 1.5, &[(0.0, [226, 243, 255]), (0.5, [110, 176, 252]), (1.0, [20, 54, 130])]).much(0.9 * grown));
    }

    /// What's on that, as it turns: its lines, and its land, which is the channel's name.
    fn land(&self, s: &mut Stage, u: f32, small: bool) {
        let World { c, r, grown, toward } = *self;
        let (lon, lean) = (lerp(1.7, -0.06, smooth(span(u, 0.0, SHUT)) * 0.92 + 0.08 * span(u, 0.0, OPENS)), 0.10);
        let on = |lon0: f32, lat: f32, k: f32| -> V3 {
            let ((sa, ca), (sb, cb)) = ((lon0 + lon).sin_cos(), lat.sin_cos());
            turned([cb * sa * k, sb * k, -cb * ca * k], [-lean, 0.0, -0.10])
        };
        let shown = |p: V3| -> P { let l = p[0].hypot(p[1]).max(1e-4); let k = if p[2] > 0.0 && l < 1.0 { 1.0 / l } else { 1.0 }; (c.0 + p[0] * k * r, c.1 + p[1] * k * r) };
        s.glow.spot(c, r * 1.35, light([60, 140, 255], 0.9 * grown));
        s.glow.block(&Path::circle(c, r), &Map::ID, 0.12);
        s.glow.spot(toward, r * 0.55, light([90, 170, 255], 0.30 * grown));
        // Its lines, every fifteen degrees, or on a set every forty-five.
        let mut net = Path::default();
        let every = if small { PI / 4.0 } else { PI / 12.0 };
        let (n, wide) = (if small { 10 } else { 18 }, if small { 6.0 } else { 1.5 });
        let mut line = |points: &mut dyn Iterator<Item = V3>| {
            let mut run: Vec<P> = Vec::new();
            for p in points {
                if p[2] < 0.02 {
                    run.push(shown(p));
                } else if run.len() > 1 {
                    net.runs.append(&mut Path::ribbon(&std::mem::take(&mut run), |_| wide).runs);
                } else {
                    run.clear();
                }
            }
            net.runs.append(&mut Path::ribbon(&run, |_| wide).runs);
        };
        for i in 0..(TAU / every) as usize {
            line(&mut (0..=n).map(|j| on(i as f32 * every, lerp(-1.31, 1.31, j as f32 / n as f32), 1.0)));
        }
        for i in 1..(PI / every) as usize {
            line(&mut (0..=n * 2).map(|j| on(j as f32 / (n * 2) as f32 * TAU, i as f32 * every - PI / 2.0, 1.0)));
        }
        s.fill(&net, &Map::ID, faint([140, 200, 255], 0.36));
        // The land, as high over the sea as mountains are on a school's globe: its cliffs all as one shape, and what's on top of them.
        const HIGH: f32 = 1.05;
        let (mut cliffs, mut land) = (Path::default(), Path::default());
        for run in logo().letters.iter().flat_map(|l| &l.runs) {
            let (mut top, mut any) = (Vec::with_capacity(run.len() * 4), false);
            for i in 0..run.len() {
                let (a, b) = (run[i], run[(i + 1) % run.len()]);
                let steps = ((a.0 - b.0).hypot(a.1 - b.1) / 0.12).ceil().clamp(1.0, 24.0) as usize;
                for j in 0..steps {
                    let f = j as f32 / steps as f32;
                    let p = on((lerp(a.0, b.0, f) - 1.11) * 0.80, (lerp(a.1, b.1, f) - 0.99) * 0.80, 1.0);
                    any |= p[2] < 0.0;
                    top.push((shown(p), shown(p.map(|v| v * HIGH))));
                }
            }
            if !any {
                continue;
            }
            for i in 0..if small { 0 } else { top.len() } {
                let (a, b) = (top[i], top[(i + 1) % top.len()]);
                let mut four = vec![a.0, b.0, b.1, a.1];
                if (0..4).map(|i| (four[i], four[(i + 1) % 4])).map(|(p, q)| p.0 * q.1 - q.0 * p.1).sum::<f32>() < 0.0 {
                    four.reverse();
                }
                cliffs.runs.push(four);
            }
            land.runs.push(top.into_iter().map(|p| p.1).collect());
        }
        let from = |k: f32| (c.0 + r * 0.45 * k, c.1 + r * k);
        s.fill(&cliffs, &Map::ID, Paint::Along(from(-1.0), from(1.0), &[(0.0, [176, 112, 28]), (0.5, [126, 72, 14]), (1.0, [58, 30, 6])]));
        // Gold, with what's round it in it: bands of light and dark, that stay where they are as it turns under them.
        s.fill(&land, &Map::ID, Paint::Along(from(-1.0), from(1.0), &[(0.0, [255, 246, 200]), (0.20, [240, 190, 74]), (0.36, [200, 138, 34]), (0.46, [255, 232, 140]), (0.50, [255, 250, 214]), (0.54, [186, 120, 26]), (0.76, [232, 178, 58]), (1.0, [112, 64, 12])]));
    }
}

/// What flies off as they shut: light along the seams, and sparks out of them.
fn struck(s: &mut Stage, eye: Eye, half: f32, hit: f32, small: bool) {
    let flat = eye.card([0.0, UNDER, 0.0], [0.0; 3], 1.0);
    let k = (-hit * 8.0).exp();
    if k > 0.02 {
        for side in [-1.0f32, 1.0] {
            s.glow.fill(&Path::rect(-420.0, side * half - 7.0, 840.0, 14.0), &flat, light([255, 214, 130], 1.5 * k));
        }
    }
    if small || hit > 0.75 {
        return;
    }
    let mut all = Path::default();
    for i in 0..64u32 {
        let c = |n: u32| chance(i, 200 + n);
        let long = 0.28 + 0.44 * c(1);
        if hit > long {
            continue;
        }
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let (x, vx, vy) = ((c(2) - 0.5) * 620.0, (c(3) - 0.5) * 700.0, side * (120.0 + 520.0 * c(4) * c(4)));
        let at = |t: f32| (x + vx * out(t * 1.6) * 0.5, side * (half + 24.0) + vy * out(t * 1.6) * 0.5 + 420.0 * t * t);
        let (a, b) = (at((hit - 0.036).max(0.0)), at(hit + 0.004));
        all.runs.append(&mut Path::ribbon(&[a, b], |k| (2.8 * (1.0 - hit / long) + 0.5) * k).runs);
    }
    s.fill(&all, &flat, Paint::Flat([255, 238, 180]));
    s.glow.fill(&all, &flat, light([255, 200, 100], 1.6));
}

/// The Sun, as it comes up over the edge of the world, and what that does in a lens: a star, a line, a ring, and a string of its own shapes.
fn flare(s: &mut Stage, at: P, mid: P, hit: f32, kick: f32) {
    let k = (0.50 + 0.9 * (-hit * 7.0).exp() + 0.12 * kick) * smooth(span(hit, -0.02, 0.05));
    let warm = [255, 226, 170];
    s.glow.spot(at, 210.0, light(warm, 0.42 * k));
    s.glow.spot(at, 62.0, light([255, 246, 224], 2.0 * k));
    s.glint(at, 150.0 * k, 6, 0.26 + hit * 0.22, light([255, 244, 214], 0.8));
    // Out along what the lens is wide in.
    for (h, l, much) in [(5.0, 420.0, 0.30), (1.8, 560.0, 0.75)] {
        s.fill(&Path::ellipse(at, l, h), &Map::ID, Paint::Round(at, l, &[(0.0, [255, 250, 236]), (0.35, [150, 190, 255]), (1.0, [0, 0, 0])]).how(How::Add).much(much * k));
    }
    for (r, c, much) in [(104.0, [255, 120, 70], 0.09), (110.0, [255, 210, 90], 0.10), (116.0, [80, 160, 255], 0.14)] {
        s.glow.fill(&Path::ring(at, r, 7.0, 0.0, TAU), &Map::ID, light(c, much * k));
    }
    for (far, r, c, much) in [(0.45, 16.0, [120, 255, 190], 0.14), (0.62, 30.0, [255, 170, 80], 0.10), (1.18, 12.0, [255, 210, 120], 0.22), (1.42, 44.0, [90, 150, 255], 0.10), (1.75, 22.0, [255, 120, 160], 0.13), (2.2, 70.0, [120, 200, 255], 0.07)] {
        let p = (at.0 + (mid.0 - at.0) * far, at.1 + (mid.1 - at.1) * far);
        s.glow.fill(&Path::sided(p, r, 6, 0.4), &Map::ID, light(c, much * k));
    }
}

// --- The one who tells you

/// It's the same one every night; what it has on isn't.
const FUR: Rgb = [188, 180, 174];
/// Its eyebrows; and what's in one ear, for somebody to tell it things by.
const BROW: Rgb = [92, 84, 84];
const PIECE: Rgb = [62, 56, 60];
/// What the mice's black shirt is, whose sleeves are its jacket's.
const SLEEVE: Rgb = [28, 24, 30];
/// Its jacket, and its tie and the stripes on that: what somebody laid out together.
const SUITS: [[Rgb; 3]; 4] = [[[34, 48, 92], [226, 190, 90], [40, 70, 140]], [[60, 62, 74], [184, 34, 42], [236, 214, 160]], [[18, 76, 84], [214, 160, 40], [120, 28, 40]], [[86, 28, 50], [224, 212, 178], [44, 62, 128]]];

impl Headlines {
    /// The rest of it, `r` seconds after it's cut to.
    fn told(&mut self, s: &mut Stage, camera: &mut Camera, r: f32, news: &News) {
        (self.under, self.sky, self.risen) = (Vec::new(), Vec::new(), None);
        self.made(s, news);
        if let Some((_, px)) = &self.room {
            s.pixels_mut().copy_from_slice(px);
        }
        let q = pose(r);
        let smile = smooth(span(r, 0.35, 0.65));
        let mut props = vec![Prop::Shirt(3), Prop::Lids((lerp(14.0, 32.0, smile) + 8.0 * smooth(span(r, 1.9, 1.6))) as u8)];
        if smile > 0.0 {
            props.extend([Prop::Smile, Prop::Cheeks((92.0 * smile) as u8)]);
        }
        let mouse = Mouse { pose: q, fur: FUR, detail: Detail::Face, props };
        let mut moving = built(&mouse, Level::Face, true);
        let [cloth, tie, stripe] = SUITS[((news.chance(1) * SUITS.len() as f32) as usize).min(SUITS.len() - 1)];
        for f in &mut moving {
            f.id = 1000;
            // What's of it down there is all in its sleeves, and that shirt's collar is the back of its own.
            if f.mat.color == SLEEVE || (f.mat.color == FUR && f.pts.iter().all(|p| p[1] < 0.52)) {
                (f.mat.color, f.id) = (cloth, 0);
            } else if f.mat.color == shade(SLEEVE, 0.92) {
                (f.mat.color, f.id) = ([250, 248, 244], 5);
            }
        }
        moving.extend(suit(&q, cloth, [tie, stripe]));
        // Its brows are as sorry as its smile's glad: they go up in the middle as it's said, and some of that stays.
        moving.extend(brows(&q, 0.40 * smile + 0.75 * smooth(span(r, 1.10, 0.22)) - 0.55 * smooth(span(r, 1.75, 0.6))));
        moving.extend(wired(&q));
        let k = r / (LONG - OPENS);
        // Closer, all the way through, so slowly that it isn't seen to; and from no nearer than has its ears in what a television shows, which
        // on a set they need not be.
        let ((from, to), (low, high)) = if self.small { ((-1.38, -1.27), (0.795, 0.803)) } else { ((-1.52, -1.43), (0.801, 0.816)) };
        let cam = live::looks([0.0, 0.74, lerp(from, to, k)], [0.0, lerp(low, high, k), 0.0], 28.0);
        // What's behind it lights its edge, on the side away from the lamp.
        let from = [1.05, 1.02, 1.95];
        let edge = Spot { at: from, way: live::unit(sub([0.0, 0.85, 0.0], from)), rgb: [1.6, 2.9, 5.2], reach: 8.0, edge: 0.6, full: 0.85, fall: 0.25 };
        let shot = Shot {
            cam,
            fixed: &[],
            moving,
            mice: Vec::new(),
            around: [[0.44, 0.52, 0.80], [1.04, 0.86, 0.62], [0.70, 0.66, 0.66], [0.62, 0.48, 0.44], [0.5, 0.7, 1.3], [0.92, 0.82, 0.70]],
            sun: Some((live::unit([-0.72, 0.55, -0.62]), 0.52)),
            front: [0.0; 3],
            floor: None,
            shadow: None,
            lamps: vec![edge],
            beams: 0,
            haze: 0.0,
            fog: None,
            screens: [None, None],
            dots: Vec::new(),
        };
        camera.film(s, &shot);
        self.strip(s, r);
    }

    /// The wall of the room behind it, made for this play of the song the first time it's wanted: whether it was now.
    fn wall(&mut self, news: &News) -> bool {
        let new = self.soft.as_ref().is_none_or(|(seed, _)| *seed != news.seed);
        if new {
            self.soft = Some((news.seed, wall(news)));
        }
        new
    }

    /// All of that room, the same way.
    fn made(&mut self, s: &Stage, news: &News) {
        self.wall(news);
        let Some((seed, soft)) = &self.soft else { return };
        if self.room.as_ref().is_none_or(|(was, px)| was != seed || px.len() != s.pixels().len()) {
            self.room = Some((*seed, room(soft, *seed, s.w, s.h)));
        }
    }

    /// What it's saying, under it, for anybody with the sound down.
    fn strip(&self, s: &mut Stage, r: f32) {
        let k = out(span(r, 1.2, 0.34));
        if k <= 0.0 {
            return;
        }
        let (tall, w) = (66.0, s.wide());
        // What it says is in title safe, by a hair; the strip's as high as that has it.
        let top = if self.small { 386.0 } else { SAFE.bottom() as f32 - 58.0 };
        let to = w * k;
        s.fill(&Path::rect(0.0, top, to, tall), &Map::ID, Paint::Along((0.0, top), (0.0, top + tall), &[(0.0, [236, 60, 62]), (0.10, [214, 28, 54]), (0.5, [200, 16, 46]), (1.0, [138, 6, 30])]));
        s.fill(&Path::rect(0.0, top - 4.0, to, 4.0), &Map::ID, [240, 236, 226]);
        s.fill(&Path::rect(0.0, top + tall, to, 4.0), &Map::ID, [232, 178, 58]);
        if self.small {
            return;
        }
        let text = t::ITS_OVER.t();
        let wd = word(cast_for(text, &BLACK), text, 0.0);
        let cap = (SAFE.w as f32 / wd.wide.max(0.1)).min(48.0);
        let y = top + (tall - cap) / 2.0;
        // Its letters come out from under the end of it as it goes by.
        let from = (w - wd.wide * cap) / 2.0;
        let mut said = Path::default();
        for l in wd.letters.iter().filter(|l| from + (l.x + l.wide) * cap < to) {
            said = said.and(l.path.moved(&put(from + l.x * cap, y, cap, 0.0)));
        }
        s.fill(&said, &Map::shift(2.0, 3.0), faint([70, 0, 12], 0.7));
        s.fill(&said, &Map::ID, [255, 255, 255]);
        if k < 1.0 {
            s.fill(&Path::rect(to - 5.0, top - 4.0, 5.0, tall + 8.0), &Map::ID, faint([255, 240, 214], 1.0 - k));
        }
    }
}

/// How it sits, and what its face does.
fn pose(r: f32) -> Squeak {
    let mut q = rest([0.0; 3], 0.0);
    let smile = smooth(span(r, 0.40, 0.7));
    q.bend = 0.04;
    q.tilt = 0.10 * smile;
    // One nod: up a little, and then down, as it's done with somebody who's taking it well.
    q.nod = 0.03 * smile - 0.045 * hop(span(r, 2.62, 0.36)) + 0.105 * hop(span(r, 2.90, 0.62));
    q.ears = lerp(0.1, 0.8, smile) - 0.3 * hop(span(r, 2.90, 0.7));
    q.squash = 1.0 + 0.005 * (r * 1.7).sin();
    let say = |at: f32, long: f32, wide: f32| wide * hop(span(r, at, long));
    q.jaw = (say(1.22, 0.18, 0.40) + say(1.42, 0.25, 0.80) + say(1.65, 0.24, 0.42)).min(1.0);
    q.blink = smooth(hop(span(r, 0.14, 0.17)) * 1.3).max(smooth(hop(span(r, 2.02, 0.56)) * 1.5)).min(1.0);
    paws::arms_of(&mut q, paws::both(paws::REST));
    q
}

/// The wall behind it, out of focus: the monitors on it, each with one of the song's own videos on it.
fn wall(news: &News) -> Sheet {
    const SOFT: (usize, usize) = (160, 120);
    let mut s = Stage::new(SOFT.0, SOFT.1);
    s.ground(Paint::Along((0.0, 0.0), (0.0, 480.0), &[(0.0, [8, 26, 84]), (0.40, [28, 92, 190]), (0.62, [36, 112, 208]), (0.80, [14, 48, 122]), (1.0, [6, 16, 48])]));
    for i in 0..12usize {
        let m = put(-24.0 + (i % 4) as f32 * 176.0, 18.0 + (i / 4) as f32 * 128.0, 1.0, 0.0);
        let screen = Path::rect(0.0, 0.0, 142.0, 104.0);
        s.fill(&Path::round(-9.0, -9.0, 160.0, 122.0, 8.0), &m, [6, 12, 34]);
        match news.stills.get(i % news.stills.len().max(1)) {
            Some((still, _)) => {
                s.sheet(still, [0.0, 0.0, 142.0, 104.0], &m, How::Over, 1.0);
                s.fill(&screen, &m, faint([40, 110, 230], 0.42));
            }
            None => s.fill(&screen, &m, lit([44, 112, 206], 0.35 * chance(i as u32, 5))),
        }
    }
    let mut px: Vec<[f32; 3]> = s.pixels().as_chunks::<4>().0.iter().map(|p| [2, 1, 0].map(|i| f32::from(p[i]))).collect();
    for _ in 0..3 {
        px = blurred(&px, SOFT.0, SOFT.1, 2);
    }
    Sheet::new(SOFT.0, SOFT.1, |x, y| (px[y * SOFT.0 + x].map(|v| v as u8), 1.0))
}

/// The room, `w` by `h`: that wall, and its lamps.
fn room(soft: &Sheet, seed: u32, w: usize, h: usize) -> Vec<u8> {
    let mut s = Stage::new(w, h);
    s.sheet(soft, [0.0, 0.0, s.wide(), 480.0], &Map::ID, How::Over, 1.0);
    // Lamps, as a lens that isn't looking at them has them: gold low down on the desks, white up in the roof.
    for i in 0..14u32 {
        let c = |n: u32| chance(seed.wrapping_add(i), 60 + n);
        let low = i % 2 == 0;
        let (at, r) = (((i as f32 + 0.2 + 0.6 * c(1)) / 14.0 * 640.0, if low { 268.0 + 84.0 * c(2) } else { 8.0 + 52.0 * c(2) }), 11.0 + 15.0 * c(3));
        let of = if low { [255, 184, 84] } else { [190, 220, 255] };
        s.fill(&Path::circle(at, r), &Map::ID, Paint::Flat(of).how(How::Add).much(0.16 + 0.22 * c(4)));
        s.fill(&Path::ring(at, r, 1.6, 0.0, TAU), &Map::ID, Paint::Flat(of).how(How::Add).much(0.12));
    }
    s.pixels().to_vec()
}

/// Each averaged with `r` to each side of it, across and then down.
fn blurred(px: &[[f32; 3]], w: usize, h: usize, r: usize) -> Vec<[f32; 3]> {
    let pass = |from: &[[f32; 3]], n: usize, lines: usize, at: &dyn Fn(usize, usize) -> usize| {
        let mut to = vec![[0.0f32; 3]; from.len()];
        let share = 1.0 / (2 * r + 1) as f32;
        for l in 0..lines {
            let get = |i: isize| from[at(l, i.clamp(0, n as isize - 1) as usize)];
            let mut sum = [0.0f32; 3];
            for i in -(r as isize)..=r as isize {
                let p = get(i);
                (0..3).for_each(|c| sum[c] += p[c]);
            }
            for i in 0..n {
                to[at(l, i)] = sum.map(|v| v * share);
                let (come, gone) = (get(i as isize + r as isize + 1), get(i as isize - r as isize));
                (0..3).for_each(|c| sum[c] += come[c] - gone[c]);
            }
        }
        to
    };
    let across = pass(px, w, h, &|l, i| l * w + i);
    pass(&across, h, w, &|l, i| i * w + l)
}

// --- What it has on

/// A place on its body, as it stands.
fn stood(q: &Squeak, p: V3) -> V3 {
    const WAIST: V3 = [0.0, 0.30, 0.0];
    let p = add(turn(sub(p, WAIST), [-q.bend, q.twist, q.sway]), WAIST);
    let wide = q.scale / q.squash.sqrt();
    add(turn([p[0] * wide, p[1] * q.squash * q.scale, p[2] * wide], [0.0, q.facing, 0.0]), q.at)
}

/// A place on its head, the same way.
fn headed(q: &Squeak, p: V3) -> V3 {
    const NECK: V3 = [0.0, 0.64, 0.0];
    /// How far its legs, a little bent, let its feet down to the floor.
    const LIFT: f32 = 0.0134;
    let p = add(turn(sub(p, NECK), [-q.nod, q.yaw, q.tilt]), NECK);
    add(stood(q, p), [0.0, LIFT * q.squash * q.scale, 0.0])
}

/// Its eyebrows, their inner ends `up`: from 0, level, to 1, as sorry as can be.
fn brows(q: &Squeak, up: f32) -> Mesh {
    let mut all = Mesh::new();
    const N: usize = 8;
    const M: usize = 7;
    for side in [-1.0f32, 1.0] {
        // Along it from its inner end: on the round of its head over the eye, and how thick it is there.
        let spine = |k: f32| -> V3 {
            let x = lerp(0.040, 0.128, k);
            let y = lerp(0.921, 0.905, k) + 0.012 * (1.0 - (2.0 * k - 1.0).powi(2)) + up * lerp(0.020, 0.002, k);
            let z = -0.01 - 0.18 * (1.0 - (x / 0.20f32).powi(2) - ((y - 0.80) / 0.17f32).powi(2)).max(0.02).sqrt();
            [x * side, y, z]
        };
        let thick = |k: f32| 0.0105 * (4.0 * (k * 0.86 + 0.10) * (1.0 - (k * 0.86 + 0.10))).max(0.0).powf(0.55) * lerp(1.15, 0.75, k);
        let at = |i: usize, j: usize| -> V3 {
            let k = i as f32 / N as f32;
            let (p, a, b) = (spine(k), spine((k - 0.05).max(0.0)), spine((k + 0.05).min(1.0)));
            let along = live::unit(sub(b, a));
            let out = live::unit(sub(p, [0.0, 0.80, -0.01]));
            let up = cross(along, out);
            let (s, c) = (TAU * j as f32 / M as f32).sin_cos();
            let r = if i == 0 || i == N { 0.002 } else { thick(k) };
            headed(q, add(p, add(mul(out, r * c * 0.75), mul(up, r * s))))
        };
        for i in 0..N {
            let inside = headed(q, spine((i as f32 + 0.5) / N as f32));
            for j in 0..M {
                let pts = [at(i, j), at(i, (j + 1) % M), at(i + 1, (j + 1) % M), at(i + 1, j)];
                let mut f = quad(pts, sub(mul(add(pts[0], pts[2]), 0.5), inside), color(BROW).bent([TAU / M as f32, 0.2]));
                f.id = 1000;
                all.push(f);
            }
        }
    }
    all
}

/// What's in its ear, and the wire of it, which goes down behind its head; and the microphone on its lapel.
fn wired(q: &Squeak) -> Mesh {
    let mut all = Mesh::new();
    // A place on that ear, as mice/face.rs turns it.
    let e = q.ears.clamp(-1.0, 1.0);
    let (back, out) = if e < 0.0 { (-0.6 * e, -0.5 * e) } else { (-0.15 * e, -0.15 * e) };
    let ear = |p: V3| {
        const ROOT: V3 = [0.11, 0.90, 0.01];
        headed(q, add(turn(sub(add(p, [0.15, 0.985, 0.01]), ROOT), [back, 0.0, -out]), ROOT))
    };
    all.extend(ball(|p| ear(add([-0.004, -0.030, 0.004], mul(p, 0.0150))), PIECE));
    let wire = [[-0.004, -0.032, -0.012], [-0.010, -0.044, -0.020], [-0.022, -0.058, -0.016], [-0.030, -0.076, -0.008], [-0.032, -0.100, 0.004]];
    all.extend(cord(&wire.map(ear), 0.0034, [222, 214, 208]));
    all.extend(ball(|p| stood(q, add(ahead(0.092, 0.590, 0.020), mul(p, 0.0090))), PIECE));
    all.extend(cord(&[[0.092, 0.582, 0.016], [0.094, 0.565, 0.014], [0.095, 0.545, 0.013]].map(|p| stood(q, ahead(p[0], p[1], p[2]))), 0.0040, PIECE));
    all
}

/// A ball, `at` where a place on one that's one across each way from its middle is.
fn ball(at: impl Fn(V3) -> V3, c: Rgb) -> Mesh {
    const N: usize = 10;
    const M: usize = 6;
    let p = |i: usize, j: usize| { let ((a, b), (s, k)) = ((PI * j as f32 / M as f32).sin_cos(), (TAU * i as f32 / N as f32).sin_cos()); at([a * s, b, a * k]) };
    let mid = at([0.0; 3]);
    (0..N * M).map(|n| (n % N, n / N)).map(|(i, j)| [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)]).map(|pts| quad(pts, sub(mul(add(pts[0], pts[2]), 0.5), mid), color(c).bent([TAU / N as f32, PI / M as f32]))).collect()
}

/// A cord through `at`, `r` thick each way.
fn cord(at: &[V3], r: f32, c: Rgb) -> Mesh {
    const N: usize = 6;
    let ring = |i: usize| -> [V3; N] {
        let (a, b) = (at[i.saturating_sub(1)], at[(i + 1).min(at.len() - 1)]);
        let along = live::unit(sub(b, a));
        let x = live::unit(cross(along, if along[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] }));
        let y = cross(along, x);
        std::array::from_fn(|n| { let (s, k) = (TAU * n as f32 / N as f32).sin_cos(); add(at[i], add(mul(x, r * k), mul(y, r * s))) })
    };
    let rings: Vec<[V3; N]> = (0..at.len()).map(ring).collect();
    rings.windows(2).zip(at.windows(2)).flat_map(|(two, mid)| {
        let mid = mul(add(mid[0], mid[1]), 0.5);
        let (a, b) = (two[0], two[1]);
        (0..N).map(move |n| { let m = (n + 1) % N; let pts = [a[n], a[m], b[m], b[n]]; quad(pts, sub(mul(add(pts[0], pts[2]), 0.5), mid), color(c).bent([TAU / N as f32, 0.0])) })
    }).collect()
}

/// How far out its jacket is to a side and to the front, at each height: it's padded, as they were.
const CUT: [V3; 8] = [[0.38, 0.300, 0.272], [0.46, 0.306, 0.276], [0.54, 0.322, 0.262], [0.59, 0.338, 0.240], [0.625, 0.334, 0.215], [0.650, 0.290, 0.190], [0.665, 0.215, 0.165], [0.676, 0.150, 0.140]];

/// How far out that is at `y`.
fn cut(y: f32) -> (f32, f32) {
    let i = CUT.iter().position(|c| c[0] > y).unwrap_or(CUT.len() - 1).max(1);
    let (a, b) = (CUT[i - 1], CUT[i]);
    let k = ((y - a[0]) / (b[0] - a[0])).clamp(0.0, 1.4);
    (lerp(a[1], b[1], k), lerp(a[2], b[2], k))
}

/// On its jacket at `y`, `x` out to its left, and `off` it.
fn ahead(x: f32, y: f32, off: f32) -> V3 {
    let (w, d) = cut(y);
    // Its shoulders face up more than out.
    let (dr, dy) = (cut(y + 0.02).1 - cut(y - 0.02).1, 0.04f32);
    let l = dr.hypot(dy);
    let (out, up) = (dy / l * off, -dr / l * off);
    let sn = (x / w).clamp(-1.0, 1.0);
    [sn * (w + out), y + up, -(1.0 - sn * sn).sqrt() * (d + out)]
}

/// Its jacket, its shirt and its tie.
fn suit(q: &Squeak, cloth: Rgb, tie: [Rgb; 2]) -> Mesh {
    let mut all = Mesh::new();
    let mid = stood(q, [0.0, 0.50, 0.0]);
    const N: usize = 40;
    for two in CUT.windows(2) {
        for i in 0..N {
            let at = |c: V3, i: usize| { let a = TAU * i as f32 / N as f32; stood(q, [c[1] * a.sin(), c[0], -c[2] * a.cos()]) };
            let pts = [at(two[0], i), at(two[0], i + 1), at(two[1], i + 1), at(two[1], i)];
            all.push(quad(pts, sub(mul(add(pts[0], pts[2]), 0.5), mid), color(cloth).bent([TAU / N as f32, 0.3])));
        }
    }
    // What's on that: from one height to another, each row from one place out to another, `n` faces of it across.
    let mut on = |id: u16, (from, to, rows): (f32, f32, usize), side: f32, off: f32, skew: f32, c: &dyn Fn(usize, usize) -> Rgb, f: &dyn Fn(f32) -> (f32, f32)| {
        const ACROSS: usize = 6;
        let p = |r: usize, i: usize| {
            let (y, k) = (lerp(from, to, r as f32 / rows as f32), i as f32 / ACROSS as f32);
            let (a, b) = f(y);
            stood(q, ahead(side * lerp(a, b, k), y + skew * k, off))
        };
        for r in 0..rows {
            for i in 0..ACROSS {
                let pts = [p(r, i), p(r, i + 1), p(r + 1, i + 1), p(r + 1, i)];
                all.push(quad(pts, sub(pts[0], mid), color(c(r, i))));
                if let Some(f) = all.last_mut() {
                    f.id = id;
                }
            }
        }
    };
    // Its shirt, in the wedge its jacket leaves; the tie on that, with stripes, and its knot.
    let open = |y: f32| 0.108 * span(y, 0.42, 0.245);
    on(2, (0.42, 0.668, 9), 1.0, 0.004, 0.0, &|_, _| [250, 248, 244], &|y| (-open(y), open(y)));
    on(3, (0.40, 0.632, 24), 1.0, 0.011, 0.028, &|r, _| if r % 6 < 2 { tie[1] } else { tie[0] }, &|y| { let w = lerp(0.050, 0.021, span(y, 0.40, 0.225)); (-w, w) });
    on(4, (0.618, 0.660, 4), 1.0, 0.022, 0.0, &|r, _| shade(tie[0], 0.94 + 0.05 * r as f32), &|y| { let w = lerp(0.020, 0.034, span(y, 0.618, 0.042)); (-w, w) });
    for side in [-1.0f32, 1.0] {
        // Its collar's points, and its lapels, with a notch between the two parts of each.
        on(6, (0.42, 0.626, 9), side, 0.012, 0.0, &|_, _| lit(cloth, 0.08), &|y| (open(y) - 0.004, open(y) + 0.100 * span(y, 0.42, 0.19)));
        on(7, (0.632, 0.668, 3), side, 0.012, 0.0, &|_, _| lit(cloth, 0.04), &|y| (open(y) - 0.004, open(y) + 0.058));
        on(5, (0.600, 0.672, 5), side, 0.020, 0.0, &|_, _| [255, 253, 250], &|y| { let k = span(y, 0.600, 0.072); (lerp(0.084, 0.014, k), lerp(0.090, 0.112, k)) });
    }
    all
}
