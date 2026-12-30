//! pH1's videos: what's on while a song plays, moved by its beat, its kicks and its bands (`Cue`). Three are drawn:
//!
//! - the tunnel: seven stripes wound round the inside of it, the song's bands standing in from its wall, and its name coming the other way;
//! - litmus: forty strips of test paper in a ring that opens like a flower, each as wet as one of the song's bands is loud;
//! - the tank: the space station's urine tank as a lava lamp, as full as it really is.
//!
//! And fourteen are places in three dimensions, with mice (place.rs), a file each. Everything goes by the cue and the time since the last picture,
//! so it's as fast at 20 pictures a second as at 60. A set's are the same ones, without what a set's too small to show.

use std::f32::consts::TAU;
use std::rc::Rc;

use pms_ears::BANDS;

use super::cue::{Cue, Scene};
use super::live::Camera;
use super::look::{CREAM, DYES, FIGURE, INK, LOUD, RED, WHITE, cast_for};
use super::place::{Go, Place};
use super::programme::Turn;
use super::{backline, disco, dish, downstairs, freeway, fridge, green, last_act, mine, podcast, soundhole, sunnybottom, ubend, wheel};
use crate::feed::motion::ease::{chance, lerp, past, smooth, span};
use crate::feed::motion::ink::{Eye, Path, V3, put};
use crate::feed::motion::letters::{Word, word};
use crate::feed::motion::relief::Finish;
use crate::feed::motion::{How, Paint, Stage, faint, light, lit};
use crate::feed::pic::{Rgb, mix};
use crate::feed::shape::{Map, P};

/// How full the tank's drawn while nobody's heard how full it is, in percent: its figure says so.
pub(super) const TANK_UNHEARD: f32 = 29.0;

/// What the videos keep from one picture to the next.
#[derive(Default)]
pub(super) struct Video {
    last: Option<f64>,
    /// Which video it is.
    on: Option<Which>,
    kicks: u32,
    beat: u32,
    /// The song's words.
    words: Vec<Rc<Word>>,
    /// How far down the tunnel we are; the rings of light sent ahead on its kicks, and the words on their way to us: each where it is.
    went: f64,
    rings: Vec<(f64, usize)>,
    flying: Vec<(f64, usize)>,
    said: usize,
    /// How wet each strip is: it takes dye up at once, and dries slowly.
    wet: [f32; BANDS],
    /// Drops thrown up on a kick: where each is, how fast it goes, and its color.
    drops: Vec<(V3, V3, Rgb)>,
    /// The tank's surface, sloshing: how high it stands at each side, and how fast it's going. The wax's field, its finish.
    slosh: (f32, f32),
    field: Vec<[f32; 3]>,
    wax: Option<Finish>,
    /// What films the places there are in three dimensions (live.rs), and the ones that are built: the one that's on, and the next.
    pub camera: Camera,
    places: Vec<(Which, Box<dyn Place>)>,
    /// Half as big as the picture, for the processor to draw a place on.
    half: Option<Stage>,
}

/// One video of one play: which play, and which of its videos.
pub(super) type Which = (u32, i64);

impl Video {
    /// The pop-out's: its places are the graphics card's to draw.
    pub fn on_gpu() -> Video {
        Video { camera: Camera::on_gpu(), ..Video::default() }
    }

    #[cfg(test)]
    pub fn on(gpu: std::sync::Arc<pms_draw::straight::Gpu>) -> Video {
        Video { camera: Camera::with(pms_draw::gpu3d::Gpu3d::on(super::live::program(), gpu, None)), ..Video::default() }
    }

    /// Gets a video's place built and begun, ahead of its first picture: that takes longer than there is between two.
    pub fn ready(&mut self, which: Which, turn: &Turn, small: bool) {
        if turn.scene.drawn() || self.places.iter().any(|p| p.0 == which) {
            return;
        }
        let on = self.on;
        self.places.retain(|p| Some(p.0) == on);
        let mut place = built(turn.scene, small);
        place.begin(turn.seed);
        self.camera.anew();
        self.places.push((which, place));
    }

    /// A picture of a video, onto all of `s`: and how much it's to be left alone.
    pub fn draw(&mut self, s: &mut Stage, which: Which, turn: &Turn, go: &Go) -> f32 {
        let cue = go.cue;
        // As long as three pictures at the most: after a rest it goes on, it doesn't jump.
        let dt = self.last.replace(cue.t).map_or(1.0 / 60.0, |last| (cue.t - last).clamp(0.0, 0.1) as f32);
        let going = self.on == Some(which);
        let kicked = std::mem::replace(&mut self.kicks, cue.kicks) != cue.kicks && going;
        let beaten = std::mem::replace(&mut self.beat, cue.beat) != cue.beat && going;
        if !going {
            self.on = Some(which);
            (self.rings, self.flying, self.drops) = Default::default();
            self.wet = [0.0; BANDS];
            self.said = 0;
            self.words = [go.title, go.artist]
                .into_iter()
                .flat_map(|l| l.split_whitespace())
                .map(str::to_uppercase)
                .filter(|w| w.chars().any(char::is_alphanumeric))
                .take(9)
                .map(|w| word(cast_for(&w, &LOUD), &w, 0.02))
                .collect();
        }
        self.camera.heads.clear();
        match turn.scene {
            Scene::Tunnel => self.tunnel(s, cue, dt, kicked, beaten),
            Scene::Litmus => self.litmus(s, cue, dt, kicked),
            Scene::Tank => self.tank(s, cue, dt, kicked),
            _ => return self.place(s, which, turn, go),
        }
        0.0
    }

    // --- The tunnel -------------------------------------------------------------------------------------------------------------------

    fn tunnel(&mut self, s: &mut Stage, cue: &Cue, dt: f32, kicked: bool, beaten: bool) {
        const ROUND: f32 = 170.0;
        const FAR: f32 = 2300.0;
        self.went += f64::from((430.0 + 620.0 * cue.loud + 520.0 * cue.kick) * dt);
        let went = self.went;
        // Where its middle is, so far down it; and how far round its stripes have wound.
        let middle = |d: f32| -> V3 {
            let z = went + f64::from(d);
            let x = 150.0 * (z * 0.0019).sin() + 70.0 * (z * 0.0043 + 1.0).sin();
            let y = 100.0 * (z * 0.0016 + 2.0).sin() + 50.0 * (z * 0.0037).cos();
            [x as f32, y as f32, d]
        };
        let wound = |d: f32| (((went + f64::from(d)) * 0.0011) % std::f64::consts::TAU) as f32 + 0.7 * (((went + f64::from(d)) * 0.0021).sin() as f32);
        let wall = |d: f32, a: f32, r: f32| -> V3 {
            let ([x, y, z], a) = (middle(d), a + wound(d));
            [x + a.cos() * r, y + a.sin() * r, z]
        };
        let (cx, cy) = s.middle();
        let [mx, my, _] = middle(0.0);
        let ahead = middle(430.0);
        let eye = Eye::new([mx, my, 0.0], ahead, 0.30 * ((went * 0.0009).sin() as f32), 400.0 - 40.0 * cue.kick, (cx, cy));
        let (end, _) = eye.point(middle(FAR)).unwrap_or(((cx, cy), 1.0));
        let fog = [255, 236, 190];
        s.ground(fog);
        if kicked {
            self.rings.push((went + 60.0, self.kicks as usize));
        }
        self.rings.iter_mut().for_each(|r| r.0 += f64::from(2600.0 * dt));
        self.rings.retain(|r| r.0 - went < f64::from(FAR));
        if beaten && cue.beat.is_multiple_of(4) && !self.words.is_empty() {
            self.flying.push((went + 1500.0, self.said % self.words.len()));
            self.said += 1;
        }
        self.flying.retain(|f| f.0 - went > 12.0);
        let small = s.small();
        // From its far end to us, a length at a time: what's nearer is over what's further.
        let ends = [FAR, 1150.0, 560.0, 250.0, 6.0];
        let mut run = Vec::with_capacity(32);
        const STRIPES: usize = 14;
        let many = STRIPES as f32;
        for two in ends.windows(2) {
            let (far, near) = (two[0], two[1]);
            // A little way under the next, for no line to show where they meet.
            let under = if near > 6.0 { near * 0.94 } else { near };
            let steps = if small { 4 } else { 8 };
            let mut fill = |s: &mut Stage, a: f32, b: f32, c: Rgb| {
                run.clear();
                let d = |i: usize| lerp(far, under, i as f32 / steps as f32);
                eye.run((0..=steps).map(|i| wall(d(i), a, ROUND)).chain((0..=steps).rev().map(|i| wall(d(i), b, ROUND))), &mut run);
                if run.len() > 2 {
                    let stops = [(0.0, fog), (0.10, mix(fog, c, 0.45)), (0.30, lit(c, -0.05)), (1.0, lit(c, -0.30))];
                    s.fill(&Path::of(std::mem::take(&mut run)), &Map::ID, Paint::Round(end, 470.0, &stops));
                }
            };
            for i in 0..STRIPES {
                let a = i as f32 / many * TAU;
                // Its dye, and the wall between it and the next: a hair wide of where they meet, for nothing to show through.
                let c = DYES[i % 7];
                fill(s, a + TAU / many * 0.70, a + TAU / many * 1.008, [30, 16, 58]);
                fill(s, a - 0.004, a + TAU / many * 0.71, c);
            }
            // Gates: the song's bands, standing in from the wall, each gate all twenty of them.
            const APART: f64 = 520.0;
            let first = (went + f64::from(near)) / APART;
            for g in first.ceil() as i64..=((went + f64::from(far)) / APART) as i64 {
                let d = (g as f64 * APART - went) as f32;
                if d < 20.0 || d > 1900.0 {
                    continue;
                }
                let mut bars = Path::default();
                for i in 0..BANDS * 2 {
                    let b = if i < BANDS { i } else { 2 * BANDS - 1 - i };
                    let a = (i as f32 + 0.5) / (BANDS * 2) as f32 * TAU;
                    let long = 5.0 + 84.0 * cue.bands[b].min(1.1);
                    let w = 0.042;
                    bars.runs.push(vec![(a - w, 0.0), (a + w, 0.0), (a + w, long), (a - w, long)]);
                }
                let turn = g as f32 * 0.4;
                for bar in &mut bars.runs {
                    run.clear();
                    eye.run(bar.iter().map(|(a, in_)| wall(d, a + turn, ROUND - in_)), &mut run);
                    *bar = std::mem::take(&mut run);
                }
                let k = span(d, 20.0, 1500.0);
                s.fill(&bars, &Map::ID, faint(WHITE, 0.88 * (1.0 - k)));
            }
        }
        for (at, n) in &self.rings {
            let d = (at - went) as f32;
            let k = 1.0 - d / FAR;
            let ring = |a: f32, b: f32| {
                let mut path = Path::default();
                for (d, back) in [(a, false), (b, true)] {
                    let mut run = Vec::new();
                    let n = if small { 20 } else { 44 };
                    let at = |i: usize| wall(d, i as f32 / n as f32 * TAU, ROUND - 2.0);
                    if back { eye.run((0..n).rev().map(at), &mut run) } else { eye.run((0..n).map(at), &mut run) }
                    path.runs.push(run);
                }
                path
            };
            let path = ring(d, d + 34.0);
            s.fill(&path, &Map::ID, faint(WHITE, 0.85 * k));
            s.glow.fill(&path, &Map::ID, light(DYES[n % 3], 1.5 * k));
        }
        // The song's name, a word to a bar, hung in the middle of it for us to go through.
        for (at, n) in &self.flying {
            let d = (at - went) as f32;
            let w = &self.words[*n];
            let cap = (262.0 / w.wide.max(0.6)).min(128.0);
            let near = span(d, 24.0, 110.0);
            let m = eye.card(middle(d), [0.0, 0.0, (0.5 - span(d, 0.0, 1500.0)) * 0.5], cap);
            let path = w.path().moved(&Map::shift(-w.wide / 2.0, -0.5));
            s.fill(&path, &eye.card(middle(d + 16.0), [0.0, 0.0, (0.5 - span(d, 0.0, 1500.0)) * 0.5], cap), faint(INK, 0.85 * near));
            s.fill(&path, &m, faint(WHITE, near));
        }
        // What it comes out into.
        s.glow.spot(end, 66.0 + 46.0 * cue.kick, light([255, 226, 150], 1.0 + 0.8 * cue.kick));
        if !small {
            s.glow.rays(end, 0.62, 0.20, 0.8);
        }
        s.develop();
        s.corners(0.42);
    }

    // --- Litmus ---------------------------------------------------------------------------------------------------------------------

    fn litmus(&mut self, s: &mut Stage, cue: &Cue, dt: f32, kicked: bool) {
        for (wet, band) in self.wet.iter_mut().zip(cue.bands) {
            let to = band.min(1.0);
            *wet += (to - *wet) * (1.0 - (-dt * if to > *wet { 26.0 } else { 2.6 }).exp());
        }
        let small = s.small();
        let (cx, cy) = s.middle();
        let t = (cue.t % 3600.0) as f32;
        // As far as all that goes by them comes round in: after days of them, a part of a beat's too little beside the rest to count in.
        let beats = (cue.beat % (24 * self.words.len().max(1) as u32)) as f32 + cue.far;
        s.ground(Paint::Round((cx, cy - 30.0), 460.0, &[(0.0, [255, 250, 234]), (0.55, CREAM), (1.0, [226, 196, 150])]));
        // Three ways to look at it, eight beats each, and a beat to get from one to the next.
        let shots: [(V3, V3, f32); 3] = [([0.0, -290.0, -690.0], [0.0, -46.0, 0.0], 0.16), ([0.0, -700.0, -230.0], [0.0, 0.0, -14.0], 1.24), ([-130.0, -120.0, -600.0], [0.0, -70.0, 0.0], 0.52)];
        let turn = beats / 8.0;
        let (a, b) = (shots[turn as usize % 3], shots[(turn as usize + 1) % 3]);
        let k = smooth(span(turn.fract(), 0.875, 0.125));
        let of = |a: V3, b: V3| -> V3 { std::array::from_fn(|i| lerp(a[i], b[i], k)) };
        let (at, to, open) = (of(a.0, b.0), of(a.1, b.1), lerp(a.2, b.2, k) + 0.07 * cue.kick);
        let sway = 0.22 * (t * 0.31).sin();
        let at = [at[0] * sway.cos() + at[2] * sway.sin(), at[1], at[2] * sway.cos() - at[0] * sway.sin()];
        let eye = Eye::new(at, to, 0.05 * (t * 0.4).sin(), 560.0 + 24.0 * cue.kick, (cx, cy + 8.0));
        let mut run = Vec::new();
        // A pool of it: rings go out over that as it's hit.
        let disc = |r: f32| (0..if small { 28 } else { 64 }).map(move |i| i as f32 / if small { 28.0 } else { 64.0 } * TAU).map(move |a| [a.cos() * r, 0.0, a.sin() * r]);
        for (r, c) in [(330.0, DYES[1]), (318.0, DYES[2]), (306.0, [255, 214, 96])] {
            run.clear();
            eye.run(disc(r), &mut run);
            s.fill(&Path::of(run.clone()), &Map::ID, c);
        }
        for i in 0..3 {
            let k = ((beats + i as f32) / 3.0).fract();
            let r = 30.0 + 270.0 * k;
            let mut ring = Path::default();
            for (r, back) in [(r + 9.0 * (1.0 - k), false), (r, true)] {
                run.clear();
                eye.run(disc(r), &mut run);
                if back {
                    run.reverse();
                }
                ring.runs.push(run.clone());
            }
            s.fill(&ring, &Map::ID, faint(WHITE, 0.75 * (1.0 - k)));
        }
        // The word it's on, stood in the middle.
        let the_word = |s: &mut Stage| {
            if small || self.words.is_empty() {
                return;
            }
            let n = (beats / 4.0) as usize % self.words.len();
            let w = &self.words[n];
            let on = past(span((beats / 4.0).fract(), 0.0, 0.10), 2.0);
            let from_above = smooth(span(-at[1], 330.0, 300.0));
            let cap = (lerp(400.0, 330.0, from_above) / w.wide.max(0.8)).min(lerp(150.0, 116.0, from_above)) * on;
            let face = (at[0]).atan2(-at[2]);
            // Up on its feet where we're low, and lain back to face us from above.
            let lean = -from_above * 1.15;
            // Little letters stand higher, for as much of them to be seen over the strips.
            let foot = lerp(-82.0 - (150.0 - cap).max(0.0) * 0.5, -8.0, from_above);
            let card = eye.card([0.0, foot, cap * 0.5 * from_above], [lean, -face, 0.0], cap.max(0.1));
            let path = w.path().moved(&Map::shift(-w.wide / 2.0, -1.0));
            s.fill(&path, &eye.card([6.0, foot + 7.0, cap * 0.5 * from_above + 6.0], [lean, -face, 0.0], cap.max(0.1)), faint(RED, 0.9));
            s.fill(&path, &card, INK);
        };
        const N: usize = BANDS * 2;
        let (wide, tall, ring) = (if small { 30.0 } else { 25.0 }, 142.0, 206.0);
        let spin = t * 0.24 + 0.06 * (1.0 - cue.far).powi(3);
        let mut order: Vec<(f32, usize, f32)> = (0..N).map(|i| (i, (i as f32 / N as f32) * TAU + spin)).map(|(i, a)| (eye.sees([a.sin() * ring, -60.0, -a.cos() * ring])[2], i, a)).collect();
        order.sort_by(|a, b| b.0.total_cmp(&a.0));
        let through = eye.sees([0.0, -30.0, 0.0])[2];
        let mut worded = false;
        for (far, i, a) in order {
            if !worded && far < through {
                worded = true;
                the_word(s);
            }
            let wet = self.wet[if i < BANDS { i } else { N - 1 - i }].clamp(0.03, 1.0);
            let hop = 10.0 * cue.kick;
            let base = [a.sin() * ring, -4.0 - hop, -a.cos() * ring];
            let card = eye.card(base, [open, -a, 0.0], 1.0);
            // The side that's towards the middle's in the shade.
            let shade = if card.faces()[2] > 0.0 { 0.0 } else { -0.20 };
            let strip = Path::rect(-wide / 2.0, -tall, wide, tall);
            let c = |c: Rgb| lit(c, shade);
            let (foot, tip) = (crate::feed::motion::ink::Place::at(&card, (0.0, 0.0)), crate::feed::motion::ink::Place::at(&card, (0.0, -tall)));
            let stops = [(0.0, c(DYES[0])), (wet * 0.30, c(DYES[0])), (wet * 0.52, c(DYES[1])), (wet * 0.72, c(DYES[2])), (wet * 0.88, c(DYES[3])), (wet * 0.97, c(DYES[4])), (wet + 0.02, c([255, 250, 236])), (1.0, c([255, 250, 236]))];
            // And in the pool, upside down.
            if !small && open < 0.9 {
                let under = eye.card([base[0], 6.0 + hop, base[2]], [-open, -a, 0.0], 1.0);
                let deep = crate::feed::motion::ink::Place::at(&under, (0.0, tall * 0.55));
                let foot = crate::feed::motion::ink::Place::at(&under, (0.0, 0.0));
                s.fill(&Path::rect(-wide / 2.0, 0.0, wide, tall * 0.5), &under, Paint::Along(foot, deep, &[(0.0, DYES[0]), (1.0, [255, 206, 80])]).much(0.34));
            }
            if !small {
                s.fill(&strip, &eye.card([base[0] + 5.0, base[1] + 3.0, base[2] + 5.0], [open, -a, 0.0], 1.0), faint(INK, 0.16));
            }
            s.fill(&strip, &card, Paint::Along(foot, tip, &stops));
        }
        if !worded {
            the_word(s);
        }
        if kicked && !small {
            for i in 0..14u32 {
                let a = (i as f32 + chance(self.kicks, i)) / 14.0 * TAU;
                let out = 60.0 + 190.0 * chance(self.kicks, i + 20);
                self.drops.push(([a.cos() * 30.0, -4.0, a.sin() * 30.0], [a.cos() * out, -420.0 - 330.0 * chance(self.kicks, i + 40), a.sin() * out], DYES[(self.kicks as usize + i as usize) % 3]));
            }
        }
        for (at, by, _) in &mut self.drops {
            by[1] += 1250.0 * dt;
            for i in 0..3 {
                at[i] += by[i] * dt;
            }
        }
        self.drops.retain(|d| d.0[1] < 2.0);
        for (at, by, c) in &self.drops {
            if let (Some((p, k)), Some((q, _))) = (eye.point(*at), eye.point([at[0] - by[0] * 0.02, at[1] - by[1] * 0.02, at[2] - by[2] * 0.02])) {
                s.fill(&Path::ribbon(&[q, p], |i| 11.0 * k * (0.3 + 0.7 * i)), &Map::ID, *c);
                s.fill(&Path::circle(p, 6.0 * k), &Map::ID, *c);
            }
        }
        if !small {
            s.fibres();
        }
    }

    // --- The tank -------------------------------------------------------------------------------------------------------------------------

    fn tank(&mut self, s: &mut Stage, cue: &Cue, dt: f32, kicked: bool) {
        let t = (cue.t % 3600.0) as f32;
        let wide = s.wide();
        let small = s.small();
        if kicked {
            self.slosh.1 += if self.kicks.is_multiple_of(2) { 95.0 } else { -95.0 };
        }
        self.slosh.1 += (-self.slosh.0 * 60.0 - self.slosh.1 * 1.9) * dt;
        self.slosh.0 += self.slosh.1 * dt;
        let slosh = self.slosh.0;
        let full = cue.tank.unwrap_or(TANK_UNHEARD) / 100.0;
        // As much of the tank as there's something in, and some way above that: down at the bottom of it when there's little.
        let seen = (full + 0.30).clamp(0.55, 1.04);
        let mark = |k: f32| lerp(462.0, 10.0, k / seen);
        let top = mark(full);
        let level = move |x: f32| top + (x / wide - 0.5) * slosh * 2.6 + ((x * 0.021 + t * 2.6).sin() * 4.0 + (x * 0.047 - t * 3.7).sin() * 2.0) * (0.7 + cue.loud);
        // The wall behind it, and the lamp under it.
        s.ground(Paint::Along((0.0, 0.0), (0.0, 480.0), &[(0.0, [10, 56, 70]), (0.6, [18, 120, 118]), (1.0, [60, 170, 140])]));
        let mut run: Vec<P> = (0..=32).map(|i| i as f32 / 32.0 * (wide + 8.0) - 4.0).map(|x| (x, level(x))).collect();
        run.extend([(wide + 4.0, 486.0), (-4.0, 486.0)]);
        let liquid = Path::of(run);
        s.fill(&liquid, &Map::ID, Paint::Along((0.0, top), (0.0, 480.0), &[(0.0, [255, 206, 64]), (0.45, [252, 160, 30]), (1.0, [255, 226, 120])]));
        // Its wax: how near each place is to all of it, on a net of every fourth pixel.
        let bands = |from: usize, to: usize| cue.bands[from..to].iter().sum::<f32>() / (to - from) as f32;
        let (bass, mid, high) = (bands(0, 5), bands(5, 13), bands(13, BANDS));
        let blobs: [(f32, f32, f32); 10] = std::array::from_fn(|i| {
            let n = i as u32;
            let slow = 0.20 + 0.26 * chance(n, 1);
            let up = 0.5 - 0.5 * (t * slow + chance(n, 2) * TAU).cos();
            let push = [bass, mid, high][i % 3];
            let r = (17.0 + 30.0 * chance(n, 3)) * (0.84 + 0.5 * push);
            let x = wide * (0.09 + 0.82 * (i as f32 + 0.5) / 10.0) + 36.0 * (t * (0.33 + 0.2 * chance(n, 4)) + n as f32).sin();
            (x, lerp(506.0, (top + r * 1.1).min(470.0), smooth(up)) - 12.0 * cue.kick * (1.0 - up), r)
        });
        let each = if small { 1 } else { 4 };
        let (w, h) = (s.w, s.h);
        let (gw, gh) = (w / each + 2, h / each + 2);
        self.field.resize(gw * gh, [0.0; 3]);
        let unit = each as f32 / s.k;
        for (j, row) in self.field.chunks_exact_mut(gw).enumerate() {
            let y = j as f32 * unit;
            for (i, f) in row.iter_mut().enumerate() {
                let x = i as f32 * unit;
                // A mound of it on the lamp, that's never quite melted.
                let bed = ((y - 470.0) / 26.0 + 0.6 * (x * 0.012 + t * 0.4).sin()).clamp(-6.0, 3.0).exp() * 0.62;
                let (mut v, mut gx, mut gy) = (bed, 0.0, -bed * 16.0 / 26.0);
                for (bx, by, r) in blobs {
                    let (dx, dy) = (x - bx, y - by);
                    let d = 1.0 / (dx * dx + dy * dy + 60.0);
                    let near = r * r * d;
                    v += near;
                    (gx, gy) = (gx + dx * near * d * r, gy + dy * near * d * r);
                }
                *f = [v, gx, gy];
            }
        }
        let wax = self.wax.get_or_insert_with(|| {
            let candy = Finish::candy(RED);
            Finish::new(move |x, y| {
                // Lit from under, as it is; and it's thick enough to glow there.
                let c = candy.facing(x, y);
                mix(c, [255, 150, 40], smooth((y - 0.1) / 0.9) * 0.62)
            })
        });
        let field = &self.field;
        for (y, row) in s.pixels_mut().as_chunks_mut::<4>().0.chunks_exact_mut(w).enumerate() {
            let (j, fy) = (y / each, (y % each) as f32 / each as f32);
            let (a, b) = (&field[j * gw..][..gw], &field[(j + 1) * gw..][..gw]);
            for i in 0..w / each {
                let at = |v: &[f32; 3], w: &[f32; 3], c: usize| v[c] + (w[c] - v[c]) * fy;
                let (l0, r0) = (at(&a[i], &b[i], 0), at(&a[i + 1], &b[i + 1], 0));
                if l0.max(r0) < 0.90 {
                    continue;
                }
                let (lx, rx) = (at(&a[i], &b[i], 1), at(&a[i + 1], &b[i + 1], 1));
                let (ly, ry) = (at(&a[i], &b[i], 2), at(&a[i + 1], &b[i + 1], 2));
                for (n, p) in row[i * each..(i + 1) * each].iter_mut().enumerate() {
                    let fx = n as f32 / each as f32;
                    let v = l0 + (r0 - l0) * fx;
                    // An edge about a pixel wide, whatever the slope.
                    let (gx, gy) = (lx + (rx - lx) * fx, ly + (ry - ly) * fx);
                    let steep = (gx * gx + gy * gy).sqrt().max(1e-4);
                    let a = ((v - 1.0) / 0.055 + 0.5).clamp(0.0, 1.0);
                    if a <= 0.0 {
                        continue;
                    }
                    let tilt = (1.0 / v).powf(1.6).min(1.0) / steep;
                    let [cr, cg, cb] = wax.facing(gx * tilt, gy * tilt);
                    for (p, c) in p.iter_mut().zip([cb, cg, cr]) {
                        *p = (f32::from(*p) + (f32::from(c) - f32::from(*p)) * a) as u8;
                    }
                }
            }
        }
        // Where it's above the liquid it isn't: the air's drawn back over it, with its own light.
        let mut air: Vec<P> = (0..=32).map(|i| i as f32 / 32.0 * (wide + 8.0) - 4.0).map(|x| (x, level(x))).collect();
        air.extend([(wide + 4.0, -4.0), (-4.0, -4.0)]);
        s.fill(&Path::of(air), &Map::ID, Paint::Along((0.0, 0.0), (0.0, 480.0), &[(0.0, [10, 56, 70]), (0.6, [18, 120, 118]), (1.0, [60, 170, 140])]));
        // The song's name floats on it, a word to every other bar, a letter at a time: each as high as it is there, and as it leans.
        if !self.words.is_empty() {
            let beats = (cue.beat % (8 * self.words.len() as u32)) as f32 + cue.far;
            let w = &self.words[(beats / 8.0) as usize % self.words.len()];
            let on = (beats / 8.0).fract() * 8.0;
            let room = wide - 268.0;
            let cap = (room / w.wide.max(0.8)).min(150.0).min(top * 0.72);
            let left = 58.0 + (room - w.wide * cap) / 2.0;
            for (i, l) in w.letters.iter().enumerate() {
                let x = left + (l.x + l.wide / 2.0) * cap;
                let lean = (level(x + 20.0) - level(x - 20.0)) / 40.0 + 0.05 * (t * 1.3 + i as f32 * 1.1).sin();
                let up = past(span(on, 0.10 + i as f32 * 0.10, 0.8), 1.4) * (1.0 - smooth(span(on, 7.2 + i as f32 * 0.04, 0.5)));
                let y = level(x) - cap * 0.26 + (1.0 - up) * cap * 1.5 + 3.0 * (t * 2.1 + i as f32 * 1.7).sin();
                let m = put(x, y, cap, lean);
                let path = l.path.moved(&Map::shift(-l.wide / 2.0, -0.5));
                s.each(&path, &m, How::Over, |x, y| if y < level(x) { (WHITE, 1.0) } else { ([255, 236, 170], 0.34) });
            }
        }
        // Its surface has a lit edge, and there are bubbles coming up to it.
        let edge: Vec<P> = (0..=32).map(|i| i as f32 / 32.0 * (wide + 8.0) - 4.0).map(|x| (x, level(x) + 3.0)).collect();
        s.fill(&Path::ribbon(&edge, |_| if small { 10.0 } else { 6.0 }), &Map::ID, faint([255, 246, 190], 0.9));
        if !small {
            for i in 0..26u32 {
                let up = (chance(i, 11) + t * (0.10 + 0.16 * chance(i, 12))).fract();
                let x = chance(i, 13) * wide + (t * 2.0 + i as f32).sin() * 7.0;
                let y = lerp(486.0, level(x) + 9.0, up);
                let r = 2.5 + 6.5 * chance(i, 14) * (0.6 + 0.4 * up);
                s.fill(&Path::ring((x, y), r, 1.8, 0.0, TAU), &Map::ID, faint([255, 250, 214], 0.8));
                s.fill(&Path::circle((x - r * 0.35, y - r * 0.35), r * 0.24), &Map::ID, WHITE);
            }
            // The glass has marks on it, and what they come to.
            let x = wide - 44.0;
            for i in 0..=20 {
                let y = mark(i as f32 / 20.0);
                let long = if i % 5 == 0 { 30.0 } else { 15.0 };
                s.fill(&Path::rect(x - long, y - 1.5, long, 3.0), &Map::ID, faint(WHITE, 0.85));
            }
            let w = word(&FIGURE, &cue.tank.map_or_else(|| "??".to_string(), |v| format!("{}%", v.round())), 0.0);
            let cap = 32.0;
            let y = level(x).clamp(64.0, 380.0);
            let left = x - 52.0 - w.wide * cap;
            s.fill(&Path::of(vec![(x - 36.0, y), (x - 50.0, y - 9.0), (x - 50.0, y + 9.0)]), &Map::ID, WHITE);
            s.fill(&w.path(), &put(left - 6.0 + 2.5, y - cap / 2.0 + 3.0, cap, 0.0), faint(INK, 0.5));
            s.fill(&w.path(), &put(left - 6.0, y - cap / 2.0, cap, 0.0), WHITE);
        }
        s.glow.spot((wide * 0.5, 540.0), 330.0, light([255, 190, 80], 0.55 + 1.1 * bass));
        s.develop();
        // The glass itself: a window's light down one side of it.
        if !small {
            s.fill(&Path::of(vec![(28.0, -5.0), (74.0, -5.0), (52.0, 485.0), (12.0, 485.0)]), &Map::ID, faint(WHITE, 0.13));
            s.fill(&Path::of(vec![(86.0, -5.0), (96.0, -5.0), (72.0, 485.0), (63.0, 485.0)]), &Map::ID, faint(WHITE, 0.10));
        }
        s.corners(0.40);
    }

    // --- The places -------------------------------------------------------------------------------------------------------------------

    fn place(&mut self, s: &mut Stage, which: Which, turn: &Turn, go: &Go) -> f32 {
        self.ready(which, turn, s.small());
        let Some((_, place)) = self.places.iter_mut().find(|p| p.0 == which) else { return 0.0 };
        if s.small() || self.camera.ready() {
            return place.draw(s, &mut self.camera, go);
        }
        // With no graphics card for it, or not yet, it's the processor's to draw: half as big each way, which is a quarter of the work.
        let half = self.half.get_or_insert_with(|| Stage::new(s.w / 2, s.h / 2));
        let bare = place.draw(half, &mut self.camera, go);
        doubled(half, s);
        bare
    }
}

/// `from` onto `to`, which is twice as big each way: what's between two pixels is halfway between them.
fn doubled(from: &Stage, to: &mut Stage) {
    let (w, h, wide) = (from.w, from.h, to.w);
    let px = from.pixels().as_chunks::<4>().0;
    let mix = |a: [u8; 4], b: [u8; 4]| -> [u8; 4] { std::array::from_fn(|i| a[i].midpoint(b[i])) };
    let out = to.pixels_mut().as_chunks_mut::<4>().0;
    for y in 0..h {
        let (row, next) = (&px[y * w..][..w], &px[(y + 1).min(h - 1) * w..][..w]);
        let (upper, lower) = out[y * 2 * wide..][..2 * wide].split_at_mut(wide);
        for x in 0..w {
            let x1 = (x + 1).min(w - 1);
            let (a, b) = (row[x], mix(row[x], row[x1]));
            let (c, d) = (mix(a, next[x]), mix(b, mix(next[x], next[x1])));
            (upper[2 * x], upper[2 * x + 1], lower[2 * x], lower[2 * x + 1]) = (a, b, c, d);
        }
    }
}

/// A place, built.
fn built(scene: Scene, small: bool) -> Box<dyn Place> {
    match scene {
        Scene::Mine => Box::new(mine::new(small)),
        Scene::Country => Box::new(soundhole::new(small)),
        Scene::Dish => Box::new(dish::new(small)),
        Scene::Wheel => Box::new(wheel::new(small)),
        Scene::Backline => Box::new(backline::new(small)),
        Scene::Fridge => Box::new(fridge::new(small)),
        Scene::Downstairs => Box::new(downstairs::new(small)),
        Scene::Ubend => Box::new(ubend::new(small)),
        Scene::Mud => Box::new(sunnybottom::new(small)),
        Scene::Opera => Box::new(last_act::new(small)),
        Scene::Podcast => Box::new(podcast::new(small)),
        Scene::Green => Box::new(green::new(small)),
        Scene::Freeway => Box::new(freeway::new(small)),
        _ => Box::new(disco::new(small)),
    }
}
