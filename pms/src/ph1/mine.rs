//! The coal mine, at noon: a whole stage show put on at a pithead in broad daylight, where no lamp shows. A beam only shows in dust, so the
//! mine makes dust: every beat tips a tub of coal, it blows across behind the band, and the lights are there for as long as it is. What does for
//! a light show the rest of the time is the Sun on steel: the crowd has pickaxes.
//!
//! Everybody begins white, the band in white tailcoats, and the only colors anybody has on are caps. At the drop the tubs all tip at once and for a
//! bar it's night; when it's noon again they're black, all of them, and just as glad. All but a sweatband.
//!
//! The skyline's the channel's name, and nobody says so: the tippler's the "p", the winding gear the "H", the chimney the "1". The song's name
//! goes by on the tubs, a letter each.

use std::f32::consts::{PI, TAU};

use pms_draw::solid::{Mesh, Rgb, Sheet, V3, add, color, mul, sub};

use super::live::{self, Camera, Cuts, Dot, Shot, blob, drum, lamp, looks, quad, rod, slab};
use super::look::{CREAM, DYES, INK, LABEL, LOUD, WHITE, cast_for};
use super::moves::{Dancer, Move, dance};
use super::cue::Cue;
use super::place::{Go, Place, dennis, dot as drummer, walt};
use crate::feed::motion::ease::{chance, lerp, smooth, span};
use crate::feed::motion::ink::Path;
use crate::feed::motion::letters::{Set, from_the_right, word};
use crate::feed::motion::{Paint, Stage, faint, lit};
use crate::feed::pic::mix;
use crate::feed::shape::Map;
use crate::lang::ph1 as t;
use crate::mice::{Detail, Mouse, Prop, paws, rest};

const COAL: Rgb = [30, 30, 36];
const RUST: Rgb = [186, 88, 62];
const BRICK: Rgb = [170, 82, 62];
const GANTRY: Rgb = [112, 150, 146];
const SLEEPER: Rgb = [146, 112, 76];
const YARD: Rgb = [128, 116, 98];
const GRASS: Rgb = [116, 168, 76];
const SOOT: Rgb = [30, 30, 34];
/// What they've all got on when they get here.
const CLEAN: Rgb = [246, 242, 232];
/// How long a tub takes to go over, with us in it.
const OVER: f32 = 0.34;
/// The way to the Sun: high, on the right, and a little on our side of the stage.
const SUN: V3 = [0.44, 0.80, -0.41];
/// The stage: its top, how far to each side it goes, and where its back is.
const DECK: f32 = 1.2;
const HALF: f32 = 10.3;
const DEEP: f32 = 6.6;
/// The rail the tubs run on: its height and how far back, and the tippler at its end.
const RAIL: (f32, f32) = (5.9, 9.0);
const TIP: V3 = [-11.6, 7.2, 9.0];
const RING: f32 = 3.7;
/// A tub, and how far from one to the next.
const TUB: V3 = [1.9, 1.25, 1.3];
const EACH: f32 = 2.3;
/// The winding wheels: where the near one's middle is, and how big.
const WHEEL: V3 = [-1.9, 19.0, 11.2];
const SPOKES: f32 = 2.35;
/// When each shot ends, in seconds; the fifth begins with the drop.
static ENDS: [f32; 7] = [4.0, 6.0, 10.0, 12.0, 16.0, 20.0, 99.0];
const RIDE: usize = 3;
const DROP: usize = 4;
/// The sheet everything's written on: a letter a cell, and the signs under them.
const SHEET: (usize, usize) = (640, 480);
const CELL: (usize, usize) = (64, 48);
const LETTERS: usize = 40;
/// Where the thanks are, a letter to a flag, on that.
const FLAGS: (usize, usize, usize) = (360, 53, 12);

pub(super) struct Mine {
    fixed: Mesh,
    crowd: Vec<Dancer>,
    signs: Option<Sheet>,
    letters: Vec<bool>,
    cuts: Cuts,
    /// When the drop was.
    dropped: Option<f32>,
    /// How many beats along the rail we were when we got in a tub, and how many it is from there to the tippler.
    boarded: (f32, f32),
    /// How many flags there are to put up.
    flags: usize,
}

pub(super) fn new(small: bool) -> Mine {
    Mine::new(small)
}

impl Place for Mine {
    fn begin(&mut self, _: u32) {
        (self.cuts, self.dropped, self.signs) = (Cuts::new(&ENDS), None, None);
    }

    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, go: &Go) -> f32 {
        let (cue, at, small) = (go.cue, go.at, s.small());
        if self.signs.is_none() {
            self.letter(go);
        }
        if self.cuts.goes(cue.beat, at, 4) {
            match self.cuts.shot {
                RIDE => self.boarded = (self.went(at), ((ENDS[RIDE] - at) / (self.cuts.long * 4.0).max(0.2)).ceil().max(1.0) * 4.0),
                DROP => self.dropped = Some(at),
                _ => {}
            }
        }
        let (t, b) = (go.clock(), go.beats());
        let into = at - self.cuts.began;
        let over = self.cuts.shot == 6 && go.over;
        // The drop: over we go; and it's night, till the bar's out.
        let bar = self.cuts.long * 4.0;
        let night = self.dropped.map_or(0.0, |d| if at < d + OVER { 0.0 } else { 1.0 - smooth(span(at, d + bar, 0.7)) });
        let soot = match self.dropped {
            Some(d) if at > d + OVER => 0.97,
            _ => 0.10 * span(at, 1.0, 11.0),
        };
        let cam = self.camera(at, over, small);
        self.sky(s, &cam, t, night);
        let mut moving = self.train(at);
        if small {
            moving.extend(self.cloud(at));
        }
        moving.extend(cage(b));
        if self.cuts.shot == 6 && !over {
            moving.extend(self.thanks(into, t));
        }
        moving.extend(wheels(b, if night > 0.4 || !small { Some(b) } else { None }));
        moving.extend(footlights(cue, small));
        moving.extend(canary(cue, t));
        moving.extend(steam(t));
        let mice = self.mice(b, t, soot, over.then_some(into), small, &cam);
        let since_dark = self.dropped.map_or(-9.0, |d| at - d - OVER);
        // The rig: twelve lamps under the rail, that light nothing by day but what's in the air.
        let mut lamps = Vec::new();
        let sweep = b * PI / 4.0;
        for i in 0..12u32 {
            let x = (i as f32 - 5.5) * 1.75;
            // Every other one down on the band and the crowd, and the rest up into what's hanging over them.
            let a = sweep + i as f32 * 0.55;
            let to = if i % 2 == 0 { [x + 6.0 * a.sin(), 0.0, lerp(-9.0, 1.0, 0.5 + 0.5 * (a * 0.7).cos())] } else { [x * 1.7 + 7.0 * a.sin(), 19.0, lerp(-6.0, 13.0, 0.5 + 0.5 * (a * 0.6).cos())] };
            // By night they come up one by one.
            let on = night * span(since_dark, 0.10 + i as f32 * 0.17 * self.cuts.long, 0.05);
            lamps.push(lamp([x, RAIL.0 - 0.5, 7.9], to, DYES[i as usize % 7], (0.5 + 13.0 * on) * (0.65 + 0.55 * cue.kick), 11.0, 34.0));
        }
        let floor = mix(YARD, [58, 58, 66], soot * 0.8);
        // Half the lamps go to the band by night, from in front of it, so that it's seen what it's doing.
        if night > 0.0 {
            for x in [-5.0f32, 0.0, 5.0] {
                lamps.push(lamp([x * 1.4, 8.0, -7.0], [x, DECK + 0.6, 2.2], [255, 236, 206], 2.4 * night, 17.0, 22.0));
            }
        }
        let by_day = |day: f32, dark: f32| lerp(day, dark * if small { 3.4 } else { 2.3 }, night);
        let shot = Shot {
            cam,
            fixed: &self.fixed,
            moving,
            mice,
            around: [
                [by_day(0.50, 0.07), by_day(0.52, 0.06), by_day(0.56, 0.12)],
                [by_day(0.36, 0.06), by_day(0.42, 0.06), by_day(0.54, 0.12)],
                [by_day(0.50, 0.06), by_day(0.62, 0.07), by_day(0.82, 0.14)],
                [by_day(0.38, 0.05), by_day(0.34, 0.04), by_day(0.30, 0.08)],
                [by_day(0.40, 0.07), by_day(0.46, 0.06), by_day(0.56, 0.12)],
                [by_day(0.52, 0.09), by_day(0.54, 0.09), by_day(0.58, 0.15)],
            ],
            sun: Some((live::unit(SUN), 0.92 * (1.0 - night))),
            front: [by_day(0.16, 0.22), by_day(0.15, 0.20), by_day(0.13, 0.26)],
            floor: None,
            shadow: (night < 0.9 && !small).then_some((mix(mix(floor, [36, 48, 78], 0.62), floor, night), &|p: V3| if p[1] > DECK + 0.3 && p[2] > 0.0 { DECK } else { 0.0 })),
            beams: 12,
            lamps,
            haze: 0.005 + 0.030 * night,
            fog: None,
            screens: [self.signs.as_ref(), None],
            dots: if small { Vec::new() } else { self.dust(at, night) },
        };
        camera.film(s, &shot);
        if !small {
            self.haze(s, &shot.cam, at, night);
            self.beams(s, &shot.cam, at, cue, night);
            self.steel(s, &shot, b, night);
        }
        if over {
            self.over(s, into);
        }
        if let Some(d) = self.dropped && at < d + OVER {
            s.fill(&Path::rect(-4.0, -4.0, s.wide() + 8.0, 488.0), &Map::ID, faint([6, 6, 9], smooth(span(at, d + OVER * 0.45, OVER * 0.5))));
        }
        s.develop();
        // For the noon after, when they're black.
        self.dropped.map_or(0.0, |d| if self.cuts.shot == DROP { smooth(span(at, d + bar + 0.3, 0.3)) } else { 0.0 })
    }
}

impl Mine {
    fn new(small: bool) -> Mine {
        let mut crowd = Vec::new();
        let (across, away) = if small { (6, 3) } else { (15, 9) };
        for j in 0..away {
            for i in 0..across {
                let n = (j * across + i) as u32 + 900;
                let wide = if small { 6.0 } else { 17.0 + j as f32 * 1.6 };
                let x = (i as f32 / (across as f32 - 1.0) - 0.5) * wide + (chance(n, 11) - 0.5) * 0.9 + if j % 2 == 1 { 0.6 } else { 0.0 };
                let z = -2.6 - j as f32 * 2.0 + (chance(n, 12) - 0.5) * 0.9;
                let mut d = Dancer::new(n, [x, 0.0, z], PI);
                // They strike a row after another, from the front.
                (d.fur, d.late) = (mix(CLEAN, [216, 210, 198], chance(n, 16) * 0.6), j as f32 * 0.11);
                d.props.push(Prop::Pickaxe);
                if chance(n, 13) < 0.45 {
                    d.props.push(Prop::FlatCap(DYES[(chance(n, 14) * 7.0) as usize % 7]));
                } else if chance(n, 13) < 0.70 {
                    d.props.push(Prop::Goggles(100));
                }
                crowd.push(d);
            }
        }
        if !small {
            // Dennis, in the front row, a beat out.
            let mut d = dennis([-4.6, 0.0, -1.9], PI);
            d.props.push(Prop::Pickaxe);
            crowd.push(d);
        }
        Mine { fixed: pithead(), crowd, signs: None, letters: Vec::new(), cuts: Cuts::new(&ENDS), dropped: None, boarded: (0.0, 4.0), flags: 0 }
    }

    /// How many tubs have gone over by now, and how much of the next has.
    fn went(&self, at: f32) -> f32 {
        self.cuts.beats as f32 - 1.0 + smooth(span(self.cuts.since(at), 0.0, 0.26))
    }

    /// From in a tub: a metre over the coal, a clank nearer the tippler at every beat, and then in it.
    fn aboard(&self, at: f32) -> pms_draw::solid::Cam {
        let tips = self.dropped.map_or(0.0, |d| span(at, d, OVER));
        let left = if self.dropped.is_some() { 0.0 } else { (self.boarded.1 - (self.went(at) - self.boarded.0)).max(0.0) };
        let jolt = 0.10 * (-self.cuts.since(at) * 13.0).exp();
        let x = TIP[0] + 0.7 + left * EACH;
        let y = RAIL.0 + 0.32 + TUB[1] + 1.15 - jolt;
        looks([x + 0.3, y, RAIL.1 - 0.1], [x - 5.0, y - 1.5 - 2.0 * tips - jolt, RAIL.1 - 1.3], 66.0).rolled(0.04 * jolt - PI * tips * tips)
    }

    fn camera(&self, at: f32, over: bool, small: bool) -> pms_draw::solid::Cam {
        let k = self.cuts.along(at);
        // A set hasn't the pixels for a yard: it stands nearer.
        let far = if small { 24.0 } else { 36.0 };
        match self.cuts.shot {
            0 => looks([0.0, 7.0, -far + 4.0 * smooth(k)], [0.0, 7.4, 0.0], 45.0),
            1 => {
                let jolt = 0.05 * (-self.cuts.since(at) * 14.0).exp();
                looks([5.4 - 0.8 * k, 6.9 + jolt, 3.4], [-1.2, 6.55 + jolt, 9.0], 42.0)
            }
            2 => looks([-3.4 + 4.0 * k, DECK + 0.32, -1.5], [-2.0 + 4.0 * k, DECK + 1.25, 3.2], 52.0).rolled(-0.04),
            RIDE => self.aboard(at),
            DROP if self.dropped.is_some_and(|d| at < d + OVER) => self.aboard(at),
            DROP => looks([0.0, 7.0, -far + 4.0], [0.0, 7.4, 0.0], 45.0),
            5 => {
                let a = lerp(-0.45, 0.42, smooth(k));
                looks([1.9 * a.sin(), DECK + 1.0, 1.0 + 1.9 * a.cos()], [0.0, DECK + 0.86, 1.0], 44.0)
            }
            _ if over => looks([2.0, 1.08, -5.06 + 0.16 * k], [2.0, 1.13, -3.2], 41.0),
            _ => looks([0.0, 7.0 + 7.0 * smooth(k), -far + 4.0 - 9.0 * smooth(k)], [0.0, 6.0, 0.0], 45.0),
        }
    }

    fn mice(&self, b: f32, t: f32, soot: f32, over: Option<f32>, small: bool, cam: &pms_draw::solid::Cam) -> Vec<Mouse> {
        let mut out = Vec::new();
        // Far off, half the crowd moves on one picture and half on the next: nobody can tell, and it's half the work.
        let far = matches!(self.cuts.shot, 0 | RIDE | DROP | 6) && !small;
        let mut put = |mut d: Dancer, m: Move, wait: f32| {
            let (b, t) = (b - wait / self.cuts.long, t - wait);
            d.fur = mix(d.fur, SOOT, soot);
            for p in &mut d.props {
                // It gets into everything but the one thing.
                match p {
                    Prop::Tails(c) => *c = mix(*c, [22, 22, 26], soot),
                    Prop::FlatCap(c) => *c = mix(*c, SOOT, soot * 0.72),
                    _ => {}
                }
            }
            if soot > 0.5 {
                d.props.push(Prop::Rings);
            }
            out.push(d.moved(m, b, t, Detail::Hero));
            out.len() - 1
        };
        // The singer, who turns round to us when we're up there.
        let (eye, ..) = cam.basis();
        let mut star = Dancer::new(1300, [0.0, DECK, 1.0], 0.0);
        star.facing = if self.cuts.shot == 5 { PI + eye[0].atan2(eye[2] - 1.0) } else { 0.0 };
        (star.scale, star.fur, star.late, star.heart) = (1.18, CLEAN, 0.0, 0.9);
        star.props = vec![Prop::Mic, Prop::Tails(WHITE), Prop::BowTie];
        let singer = put(star, Move::Sway, 0.0);
        if !small {
            let mut bass = walt([-3.3, DECK, 3.4], 0.15);
            bass.props = vec![Prop::Bass, Prop::Tails(WHITE), Prop::BowTie];
            put(bass, Move::Bob, 0.0);
            let mut drums = drummer([3.3, DECK + 0.3, 3.9], -0.1);
            drums.props = vec![Prop::Tails(WHITE), Prop::BowTie, Prop::Baton];
            put(drums, Move::Dig, 0.0);
        }
        for i in 0..if small { 2 } else { 6u32 } {
            let x = if small { (i as f32 - 0.5) * 4.6 } else { [-7.4f32, -5.6, -1.9, 1.9, 5.6, 7.4][i as usize] };
            let mut d = Dancer::new(1310 + i, [x, DECK, if small { 1.6 } else { 2.3 }], 0.0);
            (d.fur, d.late, d.heart, d.facing, d.scale) = (CLEAN, 0.0, 1.0, 0.0, 1.05);
            d.props = vec![Prop::Pickaxe, Prop::Tails(WHITE), Prop::BowTie];
            put(d, Move::Dig, 0.0);
        }
        for (n, d) in self.crowd.iter().enumerate() {
            // Behind the one who tells you, they keep working.
            if over.is_some() && (d.at[0] - 2.0).abs() < 1.5 && d.at[2] < -2.4 && d.at[2] > -6.0 {
                continue;
            }
            let on = t * 30.0 + 0.5 * (n % 2) as f32;
            put(d.clone(), Move::Dig, if far { on.fract() / 30.0 } else { 0.0 });
        }
        // It keeps the microphone where it's wanted, and sings.
        let m = &mut out[singer].pose;
        m.jaw = (0.5 + 0.5 * (t * 7.3).sin()) * (0.5 + 0.5 * (t * 2.1).sin());
        paws::arms_of(m, [if (b / 4.0) as i64 % 2 == 0 { paws::UP_OPEN } else { paws::HIPS }, paws::MIC]);
        out.extend(over.map(|into| teller(into, t)));
        out
    }

    /// What's written, once for a song: its name a letter a cell, whose it is on a banner, and the mine's own signs.
    fn letter(&mut self, go: &Go) {
        let mut s = Stage::new(SHEET.0, SHEET.1);
        let unit = 480.0 / SHEET.1 as f32;
        s.ground(COAL);
        let letters: Vec<char> = {
            let mut all: Vec<char> = go.title.to_uppercase().chars().map(|c| if c.is_whitespace() { ' ' } else { c }).collect();
            if all.len() > LETTERS {
                let whole = all[..LETTERS].iter().rposition(|c| *c == ' ').unwrap_or(LETTERS);
                all.truncate(whole);
            }
            // What's read from the right goes by from the right, but for its figures: each letter by itself, as on a child's bricks.
            if all.iter().any(|c| from_the_right(*c)) {
                all.reverse();
                all.chunk_by_mut(|a, b| a.is_ascii_alphanumeric() == b.is_ascii_alphanumeric()).filter(|run| run[0].is_ascii_alphanumeric()).for_each(|run| run.reverse());
            }
            all
        };
        let (cw, ch) = (CELL.0 as f32 * unit, CELL.1 as f32 * unit);
        for (i, c) in letters.iter().enumerate().filter(|(_, c)| **c != ' ') {
            let (x, y) = ((i % 10) as f32 * cw, (i / 10) as f32 * ch);
            let dye = DYES[i % 7];
            s.fill(&Path::rect(x, y, cw, ch), &Map::ID, dye);
            s.fill(&Path::rect(x, y, cw, ch * 0.07), &Map::ID, lit(dye, 0.35));
            s.fill(&Path::rect(x, y + ch * 0.93, cw, ch * 0.07), &Map::ID, lit(dye, -0.35));
            let text = c.to_string();
            let w = word(cast_for(&text, &LOUD), &text, 0.0);
            let cap = (ch * 0.72).min(cw * 0.86 / w.wide.max(0.1));
            s.say(&w, (x + cw / 2.0, y + (ch - cap) / 2.0), cap, Set::Middle, if matches!(i % 7, 1 | 2) { INK } else { CREAM });
        }
        // The banner: whose song it is, in gold on red.
        let (top, wide, tall) = (240.0 * unit, 300.0 * unit, 120.0 * unit);
        let gold = [246, 204, 96];
        s.fill(&Path::rect(0.0, top, wide, tall), &Map::ID, [186, 28, 40]);
        for (inset, c) in [(5.0, gold), (10.0, [186, 28, 40])] {
            s.fill(&Path::rect(inset, top + inset, wide - 2.0 * inset, tall - 2.0 * inset), &Map::ID, c);
        }
        let lines = live::split(go.artist, 13, 3);
        let each = (tall - 34.0) / lines.len().max(1) as f32;
        for (i, line) in lines.iter().enumerate() {
            let w = word(cast_for(line, &LABEL), line, 0.02);
            let cap = (each * 0.68).min((wide - 44.0) / w.wide.max(0.1)).min(58.0);
            s.say(&w, (wide / 2.0, top + 17.0 + each * (i as f32 + 0.5) - cap / 2.0), cap, Set::Middle, gold);
        }
        // Enamel, bolted up where it's the law.
        let sign = |s: &mut Stage, x: f32, y: f32, w: f32, h: f32, back: Rgb, front: Rgb, text: &str| {
            s.fill(&Path::rect(x, y, w, h), &Map::ID, front);
            s.fill(&Path::rect(x + 4.0, y + 4.0, w - 8.0, h - 8.0), &Map::ID, back);
            let l = word(cast_for(text, &LABEL), text, 0.04);
            let cap = (h * 0.44).min((w - 26.0) / l.wide.max(0.1));
            s.say(&l, (x + w / 2.0, y + (h - cap) / 2.0), cap, Set::Middle, front);
        };
        sign(&mut s, 310.0 * unit, top + 4.0, 320.0 * unit, 52.0 * unit, [190, 26, 34], WHITE, t::NAKED_LIGHTS.t());
        // The thanks: a letter to a flag.
        let (row, fw, across) = FLAGS;
        self.flags = 0;
        for (i, c) in t::THANK_YOU_HILL.t().chars().take(across * 2).enumerate() {
            let (x, y) = ((i % across * fw) as f32 * unit, (row + i / across * fw) as f32 * unit);
            let (dye, w) = (DYES[i % 7], fw as f32 * unit);
            s.fill(&Path::rect(x, y, w, w), &Map::ID, dye);
            let text = c.to_string();
            let l = word(cast_for(&text, &LOUD), &text, 0.0);
            let cap = (w * 0.66).min(w * 0.76 / l.wide.max(0.1));
            s.say(&l, (x + w / 2.0, y + (w - cap) / 2.0), cap, Set::Middle, if matches!(i % 7, 1 | 2) { INK } else { CREAM });
            self.flags = i + 1;
        }
        self.letters = letters.iter().map(|c| *c != ' ').collect();
        self.signs = Some(live::screen(&s));
    }

    /// The tubs along the rail, one on at every beat, and the last of them turning over in the tippler.
    fn train(&self, at: f32) -> Mesh {
        let mut out = Mesh::new();
        let since = self.cuts.since(at);
        let went = self.cuts.beats as f32 - 1.0 + smooth(span(since, 0.0, 0.26));
        let round = self.letters.len() + 6;
        let first = went as i32;
        let hang = self.dropped.map_or(0.0, |d| span(at, d, 0.16) * (1.0 - span(at, d + 1.2, 0.5)));
        for i in first - 1..first + 13 {
            let x = TIP[0] + 2.0 + (i as f32 - went) * EACH + EACH * 0.5;
            if !(TIP[0] + 0.6..HALF + 8.0).contains(&x) {
                continue;
            }
            let c = i.rem_euclid(round as i32) as usize;
            let letter = self.letters.get(c).copied().unwrap_or(false).then_some(c);
            out.extend(tub([x, RAIL.0 + 0.32, RAIL.1], letter, hang * PI * 0.62));
        }
        // The ring, with one in it going over.
        let turn = smooth(span(since, 0.02, 0.34)) * TAU;
        const SIDES: usize = 18;
        for i in 0..SIDES {
            let p = |a: usize, r: f32, z: f32| {
                let (s, c) = (a as f32 / SIDES as f32 * TAU + turn).sin_cos();
                add(TIP, [r * s, r * c, z])
            };
            let c = if i % 2 == 0 { RUST } else { lit(RUST, -0.12) };
            out.push(quad([p(i, RING, -1.0), p(i + 1, RING, -1.0), p(i + 1, RING - 0.95, -1.0), p(i, RING - 0.95, -1.0)], [0.0, 0.0, -1.0], color(c)));
            out.push(quad([p(i, RING, -1.0), p(i + 1, RING, -1.0), p(i + 1, RING, 1.0), p(i, RING, 1.0)], sub(p(i, RING, 0.0), TIP), color(lit(RUST, -0.05))));
            out.push(quad([p(i, RING - 0.95, -1.0), p(i + 1, RING - 0.95, -1.0), p(i + 1, RING - 0.95, 1.0), p(i, RING - 0.95, 1.0)], sub(TIP, p(i, RING, 0.0)), color(lit(RUST, -0.35))));
        }
        let mut in_it = tub([0.0, -TUB[1] / 2.0, 0.0], None, 0.0);
        let (sn, cs) = turn.sin_cos();
        for f in &mut in_it {
            for p in f.pts.iter_mut().chain(&mut f.obj) {
                *p = add(TIP, [p[0] * cs + p[1] * sn, p[1] * cs - p[0] * sn, p[2]]);
            }
            f.n = [f.n[0] * cs + f.n[1] * sn, f.n[1] * cs - f.n[0] * sn, f.n[2]];
        }
        out.extend(in_it);
        out
    }

    /// What's in the air: for each of the last few beats, some hundreds of specks out of the tub that's just gone over, thickest there and
    /// going across behind the band; and in the dark, all of it, that comes down when the bar's out.
    fn dust(&self, at: f32, night: f32) -> Vec<Dot> {
        let mut out = Vec::new();
        let since = self.cuts.since(at);
        let near = if matches!(self.cuts.shot, 1 | 2 | RIDE | 5) { 0.45 } else { 1.0 };
        for back in 0..7u32 {
            let age = since + back as f32 * self.cuts.long;
            let k = age / 3.2;
            if back + 1 > self.cuts.beats || k >= 1.0 {
                break;
            }
            let who = self.cuts.beats - back;
            for i in 0..640u32 {
                let c = |w: u32| chance(who * 647 + i, w);
                // As far as it's got: most of it hardly at all.
                let go = c(1) * c(1);
                let wide = 0.5 + 1.5 * age.sqrt();
                let round = c(2) * TAU;
                let x = TIP[0] + 0.6 + 8.5 * age * (0.12 + go) + wide * round.sin() * c(8);
                let y = lerp(4.0, 1.2 + 6.4 * c(3) * (0.4 + 0.6 * go), smooth(span(age, 0.0, 0.45))) + 0.9 * age * c(4) + 0.6 * wide * round.cos() * c(8);
                let r = (0.03 + 0.10 * c(6) * c(6) * c(6)) * (1.0 - k * k) * near;
                out.push(Dot { at: [x, y.max(0.05), 7.4 + 2.4 * c(5)], r, c: mix([38, 34, 40], [104, 96, 96], 0.6 * c(7) + 0.4 * k) });
            }
        }
        if let Some(d) = self.dropped {
            let age = at - d - OVER;
            let ends = self.cuts.long * 4.0 - OVER;
            if (0.0..ends + 2.4).contains(&age) {
                for i in 0..2600u32 {
                    let c = |w: u32| chance(i, 60 + w);
                    let fall = (age - ends + 0.5 * c(2)).max(0.0);
                    let y = 0.1 + 15.0 * c(5) * c(8).sqrt() + 0.5 * (age * 0.8 + 6.0 * c(1)).sin() - 5.5 * fall * (0.6 + 0.8 * c(3)) - 5.0 * fall * fall;
                    if y > 0.0 {
                        let r = 0.03 + 0.09 * c(6) * c(6);
                        out.push(Dot { at: [(c(4) - 0.5) * 36.0 + 0.5 * age, y, -14.0 + 26.0 * c(7)], r, c: mix([84, 76, 78], [30, 28, 42], night) });
                    }
                }
            }
        }
        out
    }

    /// The finest of it, that has no specks: a soft dark cloud for each of the last few beats, thickest at the tub.
    fn haze(&self, s: &mut Stage, cam: &pms_draw::solid::Cam, at: f32, night: f32) {
        if self.cuts.shot == RIDE || night > 0.9 {
            return;
        }
        let since = self.cuts.since(at);
        for back in 0..5u32.min(self.cuts.beats) {
            let age = since + back as f32 * self.cuts.long;
            let k = span(age, 0.05, 0.3) * (1.0 - span(age, 0.5, 2.2)) * (1.0 - night);
            let who = self.cuts.beats - back;
            for n in 0..3u32 {
                let x = TIP[0] + 1.0 + age * (1.6 + 3.0 * n as f32) + chance(who, 93 + n);
                let Some((p, m)) = live::onto(cam, s, [x, 2.6 + 1.1 * age + chance(who, 96 + n), 8.0]) else { continue };
                let r = m * (1.1 + 1.5 * age.sqrt()) * (1.0 - 0.15 * n as f32);
                for e in 0..6 {
                    let r = r * (1.0 - e as f32 / 6.5);
                    s.fill(&Path::ellipse(p, r * 1.25, r), &Map::ID, faint([52, 46, 50], 0.085 * k * (1.0 - 0.22 * n as f32)));
                }
            }
        }
    }

    /// Four lamps a beat, in the dust that beat made: in full color, at noon, for as long as there's something for them to fall on.
    fn beams(&self, s: &mut Stage, cam: &pms_draw::solid::Cam, at: f32, cue: &Cue, night: f32) {
        if night > 0.5 || self.cuts.beats == 0 || self.cuts.shot == RIDE {
            return;
        }
        let since = self.cuts.since(at);
        let k = span(since, 0.0, 0.04) * (1.0 - span(since, 0.10, 0.42)) * (0.45 + 0.55 * cue.loud.min(1.0)) * (1.0 - night);
        if k <= 0.01 {
            return;
        }
        for n in 0..4u32 {
            // Which four goes along with the dust: from the tippler's end to the far one, over four beats.
            let i = (n * 2 + self.cuts.beats % 4 * 3) % 12;
            let from = [(i as f32 - 5.5) * 1.75, RAIL.0 - 0.5, 7.6];
            let a = (chance(self.cuts.beats * 7 + n, 90) - 0.5) * 1.5 + if from[0] < 0.0 { -0.12 } else { 0.12 };
            let to = add(from, [15.0 * a.sin(), 13.0 * a.cos(), -5.0]);
            let (Some((p, m)), Some((q, l))) = (live::onto(cam, s, from), live::onto(cam, s, to)) else { continue };
            let (dx, dy) = (q.0 - p.0, q.1 - p.1);
            let long = dx.hypot(dy).max(1.0);
            let (nx, ny) = (-dy / long, dx / long);
            let c = DYES[i as usize % 7];
            // As thick as the air is, so it goes as it goes: in lengths, each fainter than the last.
            for e in 0..9 {
                let (u, v) = (e as f32 / 9.0, (e + 1) as f32 / 9.0);
                let w = |u: f32| lerp(0.16 * m, 1.5 * l, u);
                let on = |u: f32, side: f32| (p.0 + dx * u + nx * w(u) * side, p.1 + dy * u + ny * w(u) * side);
                let part = Path::of(vec![on(u, -1.0), on(v, -1.0), on(v, 1.0), on(u, 1.0)]);
                s.fill(&part, &Map::ID, faint(lit(c, 0.12), 0.62 * k * (1.0 - u).powf(1.3)));
            }
        }
    }

    /// The Sun on their picks, each as it comes over the top; and at night, their caps have lamps on.
    fn steel(&self, s: &mut Stage, shot: &Shot, b: f32, night: f32) {
        for (n, m) in shot.mice.iter().enumerate().filter(|(_, m)| m.pose.facing.abs() > 1.6 && m.props.contains(&Prop::Pickaxe)) {
            let up = m.pose.scale;
            if night > 0.05 && m.props.iter().any(|p| matches!(p, Prop::FlatCap(_))) && let Some((p, k)) = live::onto(&shot.cam, s, add(m.pose.at, [0.0, 1.02 * up, 0.0])) {
                s.glint(p, (k * 0.5).clamp(5.0, 26.0) * night * (0.6 + 0.4 * chance(n as u32, b as u32)), 4, 0.0, [1.0, 0.93, 0.72]);
            }
            let late = self.crowd.iter().find(|d| d.at == m.pose.at).map_or(0.0, |d| d.late);
            let u = (b - late).rem_euclid(1.0);
            let flash = 1.0 - ((u - 0.74) / 0.11).abs();
            if flash > 0.0 && night < 0.5 && let Some((p, k)) = live::onto(&shot.cam, s, add(m.pose.at, [0.16 * up, 1.50 * up, 0.05])) {
                s.glint(p, (k * 0.62).clamp(7.0, 46.0) * flash * (0.7 + 0.6 * chance(n as u32, 91)), 4, 0.4, [1.0, 0.99, 0.94]);
            }
        }
    }

    /// The thanks, going up from the tippler to the chimney: a flag a letter, one after another.
    fn thanks(&self, into: f32, t: f32) -> Mesh {
        let (row, fw, across) = FLAGS;
        let mut out = Mesh::new();
        let (from, to) = ([-14.0f32, 11.6f32, 7.9f32], [11.0f32, 14.6f32, 7.9f32]);
        let on = |u: f32| { let p = add(from, mul(sub(to, from), u)); [p[0], p[1] - 5.6 * u * (1.0 - u), p[2]] };
        for i in 0..12 {
            out.extend(rod(on(i as f32 / 12.0), on((i + 1) as f32 / 12.0), 0.035, color([70, 60, 54])));
        }
        let n = self.flags.max(1);
        let letters: Vec<char> = t::THANK_YOU_HILL.t().chars().take(n).collect();
        for i in letters.iter().enumerate().filter(|(_, c)| !c.is_whitespace()).map(|(i, _)| i) {
            let up = smooth(span(into, 0.25 + i as f32 * 0.09, 0.45));
            if up <= 0.0 {
                continue;
            }
            // Run along the rope to where it goes; then it hangs, and flaps.
            let u = (i as f32 + 0.6) / (n as f32 + 0.2) * up;
            let (p, w, h) = (on(u), 0.72, 1.55);
            let flap = 0.22 * (t * 5.0 + i as f32 * 0.9).sin();
            let rect = [(i % across * fw) as u16, (row + i / across * fw) as u16, fw as u16, fw as u16];
            out.push(quad([[p[0] - w, p[1] - h, p[2] - 0.1 + flap], [p[0] + w, p[1] - h, p[2] - 0.1 + flap * 0.4], [p[0] + w, p[1], p[2] - 0.05], [p[0] - w, p[1], p[2] - 0.05]], [0.0, 0.0, -1.0], color(WHITE).shows(0, rect, false)));
        }
        out
    }

    /// The same air as a set has it: a few clouds that are solid.
    fn cloud(&self, at: f32) -> Mesh {
        let small = true;
        let mut out = Mesh::new();
        let since = self.cuts.since(at);
        let (clouds, puffs) = (3, 4u32);
        for back in 0..clouds {
            if back + 1 > self.cuts.beats {
                break;
            }
            let age = since + back as f32 * self.cuts.long;
            let k = age / 2.8;
            if k >= 1.0 {
                continue;
            }
            let who = self.cuts.beats - back;
            for i in 0..puffs {
                let c = |w: u32| chance(who * 31 + i, w);
                let x = TIP[0] + 7.5 * age * (0.75 + 0.5 * c(1)) + (c(2) - 0.5) * 2.0;
                let y = lerp(3.6, 0.8 + 3.8 * c(3), smooth(span(age, 0.0, 0.5))) + 0.6 * age * c(4);
                let z = 8.2 + 2.6 * c(5);
                let r = (0.25 + 1.15 * age.powf(0.7) * (0.35 + 0.9 * c(6) * c(6))) * (1.0 - k * k * k);
                out.extend(blob([x, y, z], [r, r * 0.84, r], if small { 6 } else { 10 }, mix([58, 54, 62], [124, 116, 114], 0.5 * c(7) + 0.4 * k)));
            }
        }
        if let Some(d) = self.dropped {
            let age = at - d;
            if (0.0..4.2).contains(&age) {
                for i in 0..if small { 10 } else { 80u32 } {
                    let c = |w: u32| chance(i, 60 + w);
                    // Up behind everything in ten pictures, and down again like a curtain.
                    let up = smooth(span(age, 0.12 * c(1), 0.30));
                    let fall = span(age, self.cuts.long * 4.0 - 0.2 + 0.5 * c(2), 1.2);
                    let r = (0.9 + 2.2 * c(3) * c(3)) * up * (1.0 - fall * fall);
                    if r > 0.05 {
                        let at = [(c(4) - 0.5) * 34.0, lerp(1.0, 2.0 + 11.0 * c(5), up) - 9.0 * fall * fall, 10.0 + 5.0 * c(6)];
                        out.extend(blob(at, [r, r * 0.85, r], if small { 6 } else { 10 }, mix([62, 58, 68], [120, 112, 114], c(7))));
                    }
                }
            }
        }
        out
    }

    /// The sky, down to where the ground ends, and its clouds; and the dark, at the drop.
    fn sky(&self, s: &mut Stage, cam: &pms_draw::solid::Cam, t: f32, night: f32) {
        let (eye, _, _, ahead, _) = cam.basis();
        let flat = live::unit([ahead[0], 0.0, ahead[2]]);
        let level = live::onto(cam, s, add(eye, mul(flat, 900.0))).map_or(if ahead[1] < 0.0 { -2000.0 } else { 2000.0 }, |(p, _)| p.1);
        let dark = |c: Rgb| mix(c, [12, 11, 18], night);
        s.ground(Paint::Along((0.0, level), (0.0, level - 330.0), &[(0.0, dark([214, 236, 248])), (0.35, dark([120, 192, 236])), (1.0, dark([32, 126, 214]))]));
        if night > 0.98 {
            return;
        }
        for i in 0..9u32 {
            let turn = i as f32 / 9.0 * TAU + 0.10 + t * 0.0016 + 0.3 * chance(i, 31);
            let up = 0.13 + 0.20 * chance(i, 32);
            let way = [turn.sin() * up.cos(), up.sin(), turn.cos() * up.cos()];
            let Some((p, _)) = live::onto(cam, s, add(eye, mul(way, 400.0))) else { continue };
            let k = (0.7 + 0.7 * chance(i, 33)) * cam.big_f / 480.0;
            if p.0 < -260.0 || p.0 > s.wide() + 260.0 || p.1 < -120.0 {
                continue;
            }
            let puffs = [(-62.0, 26.0), (-28.0, 40.0), (14.0, 50.0), (54.0, 34.0), (84.0, 20.0)];
            for (dy, c) in [(7.0, dark([198, 220, 238])), (0.0, dark([255, 255, 255]))] {
                for (x, r) in puffs {
                    // Flat underneath.
                    let run: Vec<_> = (0..=14).map(|n| { let (sn, cs) = (PI * n as f32 / 14.0).sin_cos(); (p.0 + (x - r * cs) * k, p.1 + dy * k - (r * sn) * k * if dy > 0.0 { 0.8 } else { 0.92 }) }).collect();
                    s.fill(&Path::of(run), &Map::ID, c);
                }
            }
        }
        // The Sun, where we look its way.
        if let Some((p, _)) = live::onto(cam, s, add(eye, mul(live::unit(SUN), 400.0))) {
            s.fill(&Path::circle(p, 17.0), &Map::ID, dark([255, 252, 226]));
            s.glow.spot(p, 90.0, [0.5 * (1.0 - night), 0.47 * (1.0 - night), 0.34 * (1.0 - night)]);
        }
    }

    /// The one who tells you.
    fn over(&self, s: &mut Stage, into: f32) {
        if into < 1.9 {
            return;
        }
        let text = t::ITS_OVER.t();
        let w = word(cast_for(text, &LOUD), text, 0.02);
        let cap = 52.0;
        let middle = s.middle().0;
        for (dx, dy) in [(-3.0, 0.0), (3.0, 0.0), (0.0, -3.0), (0.0, 3.0), (-2.0, -2.0), (2.0, 2.0), (-2.0, 2.0), (2.0, -2.0)] {
            s.say(&w, (middle + dx, 402.0 + dy), cap, Set::Middle, INK);
        }
        s.say(&w, (middle, 402.0), cap, Set::Middle, WHITE);
    }
}

/// A tub on its wheels, its middle over `at` and its foot there, turned over sideways by `tip`: a letter on its side, or none.
fn tub(at: V3, letter: Option<usize>, tip: f32) -> Mesh {
    let (w, h, d) = (TUB[0] / 2.0, TUB[1], TUB[2] / 2.0);
    let c = letter.map_or([92, 92, 100], |i| DYES[i % 7]);
    let side = color(lit(c, -0.12));
    let mut out = Mesh::with_capacity(24);
    // Wider at the top than the bottom.
    let (lo, hi) = (0.86f32, 1.0f32);
    let p = |x: f32, y: f32, z: f32| -> V3 {
        let k = lerp(lo, hi, y / h);
        [x * w * k, y, z * d * k]
    };
    let front = [p(-1.0, 0.0, -1.0), p(1.0, 0.0, -1.0), p(1.0, h, -1.0), p(-1.0, h, -1.0)];
    let mat = match letter {
        Some(i) => color(WHITE).shows(0, [((i % 10) * CELL.0) as u16, ((i / 10) * CELL.1) as u16, CELL.0 as u16, CELL.1 as u16], false),
        None => side,
    };
    out.push(quad(front, [0.0, 0.0, -1.0], mat));
    out.push(quad([p(1.0, 0.0, 1.0), p(-1.0, 0.0, 1.0), p(-1.0, h, 1.0), p(1.0, h, 1.0)], [0.0, 0.0, 1.0], side));
    out.push(quad([p(1.0, 0.0, -1.0), p(1.0, 0.0, 1.0), p(1.0, h, 1.0), p(1.0, h, -1.0)], [1.0, 0.0, 0.0], side));
    out.push(quad([p(-1.0, 0.0, 1.0), p(-1.0, 0.0, -1.0), p(-1.0, h, -1.0), p(-1.0, h, 1.0)], [-1.0, 0.0, 0.0], side));
    // What's in it, heaped.
    let top = [0.0, h + 0.34, 0.0];
    let rim = [p(-0.94, h, -0.9), p(0.94, h, -0.9), p(0.94, h, 0.9), p(-0.94, h, 0.9)];
    for i in 0..4 {
        out.push(quad([rim[i], rim[(i + 1) % 4], top, top], [0.0, 1.0, 0.0], color(lit(COAL, 0.05 * i as f32))));
    }
    for x in [-0.55f32, 0.55] {
        for z in [-0.8f32, 0.8] {
            out.extend(blob([x * w, -0.13, z * d], [0.2, 0.2, 0.07], 6, [52, 52, 58]));
        }
    }
    let (sn, cs) = tip.sin_cos();
    for f in &mut out {
        for q in f.pts.iter_mut().chain(&mut f.obj) {
            // About its near bottom edge, toward us.
            let (y, z) = (q[1], q[2] + d);
            *q = add(at, [q[0], y * cs + z * sn, z * cs - y * sn - d]);
        }
        f.n = [f.n[0], f.n[1] * cs + f.n[2] * sn, f.n[2] * cs - f.n[1] * sn];
    }
    out
}

/// The winding wheels, going opposite ways, with bulbs round the near one.
fn wheels(b: f32, bulbs: Option<f32>) -> Mesh {
    let mut out = Mesh::new();
    for (n, z, way) in [(0u32, WHEEL[2], 1.0f32), (1, WHEEL[2] + 1.6, -1.0)] {
        let turn = way * b * TAU / 4.0;
        let hub = [WHEEL[0], WHEEL[1], z];
        let at = |a: f32, r: f32, dz: f32| add(hub, [r * a.sin(), r * a.cos(), dz]);
        const SIDES: usize = 20;
        for i in 0..SIDES {
            let (a, c) = (i as f32 / SIDES as f32 * TAU + turn, (i + 1) as f32 / SIDES as f32 * TAU + turn);
            let steel = color(if i % 2 == 0 { [196, 72, 52] } else { [174, 60, 46] });
            out.push(quad([at(a, SPOKES, 0.0), at(c, SPOKES, 0.0), at(c, SPOKES - 0.3, 0.0), at(a, SPOKES - 0.3, 0.0)], [0.0, 0.0, -1.0], steel));
            out.push(quad([at(a, SPOKES, 0.0), at(c, SPOKES, 0.0), at(c, SPOKES - 0.3, 0.0), at(a, SPOKES - 0.3, 0.0)], [0.0, 0.0, 1.0], steel));
            out.push(quad([at(a, SPOKES, -0.12), at(c, SPOKES, -0.12), at(c, SPOKES, 0.12), at(a, SPOKES, 0.12)], sub(at(a, 1.0, 0.0), hub), color([120, 44, 36])));
        }
        for i in 0..6 {
            let a = i as f32 / 6.0 * TAU + turn;
            out.extend(rod(at(a, 0.2, 0.0), at(a, SPOKES - 0.2, 0.0), 0.05, color([210, 206, 200])));
        }
        out.extend(blob(hub, [0.34, 0.34, 0.2], 7, [90, 88, 92]));
        if n == 0 && let Some(b) = bulbs {
            let on = (b * 2.0) as i32;
            for i in 0..24i32 {
                let a = i as f32 / 24.0 * TAU;
                let c = if (i - on).rem_euclid(3) == 0 { [255, 240, 190] } else { [150, 104, 58] };
                out.extend(blob(at(a, SPOKES + 0.16, -0.2), [0.13; 3], 4, c).into_iter().map(|mut f| { f.mat = f.mat.unlit(); f }));
            }
        }
    }
    out
}

/// The cage in the "H": four of them going down, white, every two bars, and four coming up. Bigger than life, to be seen.
fn cage(b: f32) -> Mesh {
    let mut out = Mesh::new();
    let u = b.rem_euclid(8.0);
    // Down for half of it and up for half, and it waits at the top for whoever's getting out.
    let down = if u < 4.0 { smooth(span(u, 0.6, 3.2)) } else { 1.0 - smooth(span(u, 4.0, 3.4)) };
    let y = lerp(8.6, -1.5, down);
    let c = if u < 4.0 { CLEAN } else { SOOT };
    let iron = [64, 66, 74];
    let (x, z, w) = (WHEEL[0], 10.3, 2.55);
    out.extend(slab([x - w, y - 0.16, z - 0.7], [x + w, y, z + 0.7], color(iron)));
    out.extend(slab([x - w, y + 2.75, z - 0.7], [x + w, y + 2.95, z + 0.7], color(iron)));
    for k in 0..5 {
        let px = x - w + 0.06 + k as f32 * (2.0 * w - 0.12) / 4.0;
        out.extend(rod([px, y, z - 0.68], [px, y + 2.8, z - 0.68], 0.05, color(iron)));
    }
    for side in [-1.0f32, 1.0] {
        out.extend(rod([x + side * 1.6, y + 2.9, z], [x + side * SPOKES, WHEEL[1], WHEEL[2]], 0.045, color([60, 58, 62])));
    }
    // Four of them, shoulder to shoulder, looking at the band: a body, a head and two ears is all there is of them from here.
    for k in 0..4 {
        let px = x - 1.86 + k as f32 * 1.24;
        out.extend(blob([px, y + 0.72, z - 0.05], [0.46, 0.74, 0.40], 7, c));
        out.extend(blob([px, y + 1.56, z - 0.12], [0.42, 0.38, 0.38], 7, c));
        out.extend(blob([px, y + 1.46, z - 0.52], [0.10; 3], 5, [236, 128, 146]));
        for side in [-1.0f32, 1.0] {
            out.extend(blob([px + side * 0.34, y + 2.02, z - 0.06], [0.26, 0.26, 0.07], 7, mix(c, [232, 170, 180], 0.35)));
            out.extend(blob([px + side * 0.15, y + 1.64, z - 0.46], [0.055; 3], 4, if u < 4.0 { INK } else { WHITE }));
        }
    }
    out
}

/// Along the front of the stage, the song's bands, its lows in the middle; and the lamps' lenses, over it.
fn footlights(cue: &Cue, small: bool) -> Mesh {
    let mut out = Mesh::new();
    if small {
        return out;
    }
    for i in 0..16usize {
        let band = if i < 8 { 7 - i } else { i - 8 };
        let k = cue.bands[band * 2].min(1.0);
        let x = (i as f32 - 7.5) * 1.28;
        let c = mix([150, 96, 50], [255, 236, 170], k);
        out.extend(slab([x - 0.17, DECK, 0.03], [x + 0.17, DECK + 0.10 + 0.05 * k, 0.09], color([176, 182, 186])));
        out.extend(slab([x - 0.13, DECK, 0.09], [x + 0.13, DECK + 0.06 + 0.12 * k, 0.22], color(c).unlit()));
    }
    for i in 0..12usize {
        let x = (i as f32 - 5.5) * 1.75;
        let c = lit(DYES[i % 7], 0.15 + 0.35 * cue.kick);
        out.extend(slab([x - 0.24, RAIL.0 - 0.72, 7.75], [x + 0.24, RAIL.0 - 0.28, 8.2], color([48, 48, 56])));
        let at = |n: usize| { let (s, cs) = (n as f32 / 10.0 * TAU).sin_cos(); [x + 0.19 * s, RAIL.0 - 0.5 + 0.19 * cs, 7.74] };
        for n in 0..10 {
            out.push(quad([at(n), at(n + 1), [x, RAIL.0 - 0.5, 7.74], [x, RAIL.0 - 0.5, 7.74]], [0.0, 0.0, -1.0], color(c).unlit()));
        }
    }
    // Between them, eight that bloom on the snare.
    for i in 0..8usize {
        let x = (i as f32 - 3.5) * 2.5;
        let r = 0.11 + 0.17 * cue.snap;
        out.extend(blob([x, RAIL.0 - 1.15, 7.7], [r, r, 0.08], 8, mix([206, 158, 96], [255, 236, 190], cue.snap)).into_iter().map(|mut f| { f.mat = f.mat.unlit(); f }));
    }
    out
}

/// In its cage by the microphone, singing the top of the song: as long as it does, everybody's all right.
fn canary(cue: &Cue, t: f32) -> Mesh {
    let at = [1.5, DECK + 1.05, 0.9];
    let brass = color([214, 170, 84]);
    let mut out = rod([at[0], DECK, at[2]], at, 0.03, color([70, 66, 70]));
    out.extend(drum(at, 0.24, 0.03, 8, brass, brass));
    for i in 0..8 {
        let (s, c) = (i as f32 / 8.0 * TAU).sin_cos();
        let (foot, top) = (add(at, [0.23 * s, 0.0, 0.23 * c]), add(at, [0.23 * s, 0.36, 0.23 * c]));
        out.extend(rod(foot, top, 0.008, brass));
        out.extend(rod(top, add(at, [0.0, 0.52, 0.0]), 0.008, brass));
    }
    let hop = 0.02 * (t * 9.0).sin().max(0.0);
    let sings = cue.bands[15].max(cue.bands[17]).min(1.0);
    out.extend(blob(add(at, [0.0, 0.15 + hop, 0.0]), [0.09, 0.10, 0.12], 7, [255, 206, 40]));
    out.extend(blob(add(at, [0.0, 0.26 + hop, -0.05]), [0.065; 3], 7, [255, 214, 60]));
    for (y, k) in [(0.265, sings), (0.255, -sings)] {
        let root = add(at, [0.0, y + hop, -0.10]);
        out.push(quad([add(root, [-0.025, 0.0, 0.0]), add(root, [0.025, 0.0, 0.0]), add(root, [0.0, 0.05 * k, -0.07]), add(root, [0.0, 0.05 * k, -0.07])], [0.0, k + 0.1, -0.5], color([240, 120, 30])));
    }
    out
}

/// Out of the chimney, a puff every half second.
fn steam(t: f32) -> Mesh {
    let mut out = Mesh::new();
    let each = 0.5;
    for i in 0..7u32 {
        let age = t.rem_euclid(each) + i as f32 * each;
        let who = (t / each) as u32 - i.min((t / each) as u32);
        let r = (0.7 + 0.55 * age) * (1.0 - (age / 3.5).powi(3)).max(0.0);
        if r > 0.05 {
            out.extend(blob([11.3 + 0.9 * age + chance(who, 71), 26.6 + 1.7 * age, 20.0], [r, r * 0.85, r], 7, mix([252, 252, 255], [214, 222, 234], chance(who, 72))));
        }
    }
    out
}

/// The pithead and the country round it, and all in it that stays as it is, with its shadows on the ground.
fn pithead() -> Mesh {
    let mut out = Mesh::new();
    // The ground: the yard in slabs, none quite its neighbour's color, and grass past it.
    let square = |out: &mut Mesh, lo: (f32, f32), hi: (f32, f32), y: f32, c: Rgb| out.push(quad([[lo.0, y, lo.1], [hi.0, y, lo.1], [hi.0, y, hi.1], [lo.0, y, hi.1]], [0.0, 1.0, 0.0], color(c)));
    for j in 0..14 {
        for i in 0..12 {
            let n = (j * 12 + i) as u32;
            square(&mut out, (-36.0 + i as f32 * 6.0, -46.0 + j as f32 * 6.0), (-30.0 + i as f32 * 6.0, -40.0 + j as f32 * 6.0), 0.0, lit(YARD, (chance(n, 81) - 0.5) * 0.12));
        }
    }
    for j in 0..12 {
        for i in 0..12 {
            let n = (j * 12 + i) as u32;
            square(&mut out, (-180.0 + i as f32 * 30.0, -180.0 + j as f32 * 30.0), (-150.0 + i as f32 * 30.0, -150.0 + j as f32 * 30.0), -0.06, lit(GRASS, (chance(n, 82) - 0.5) * 0.14));
        }
    }
    // Hills all round, two lines of them.
    for (r, high, c) in [(172.0f32, 27.0f32, [126, 178, 116]), (128.0, 14.0, [104, 160, 72])] {
        const ROUND: usize = 48;
        let top = |i: usize| { let i = (i % ROUND) as f32 / ROUND as f32 * TAU; high * (0.62 + 0.24 * (i * 3.0 + r).sin() + 0.18 * (i * 7.0 + 1.3).sin()) };
        let at = |i: usize, y: f32, r: f32| { let (s, c) = ((i % ROUND) as f32 / ROUND as f32 * TAU).sin_cos(); [r * s, y, r * c] };
        for i in 0..ROUND {
            out.push(quad([at(i, -0.1, r - 34.0), at(i + 1, -0.1, r - 34.0), at(i + 1, top(i + 1), r), at(i, top(i), r)], [0.0, 1.0, 0.0], color(lit(c, 0.10 * (chance(i as u32, 83) - 0.5)))));
        }
    }
    let mut stands = Mesh::new();
    // Heaps of what they've dug.
    for (x, z, r, high) in [(-24.0f32, 24.0f32, 13.0f32, 11.0f32), (25.0, 27.0, 15.0, 13.0), (4.0, 36.0, 17.0, 15.0), (-40.0, 10.0, 10.0, 8.0), (38.0, -6.0, 9.0, 7.0), (0.0, 5.9, 4.6, 2.6)] {
        const SIDES: usize = 11;
        let foot = if z < 7.0 && x == 0.0 { DECK } else { 0.0 };
        let ring = |k: f32, i: usize| {
            let n = (i % SIDES) as u32;
            let (s, c) = (n as f32 / SIDES as f32 * TAU).sin_cos();
            let r = r * (1.0 - k) * (0.9 + 0.2 * chance(n + (k * 10.0) as u32 * 17, 84));
            [x + r * s, foot + high * k * (0.94 + 0.12 * chance(n, 85)), z + r * c * if x == 0.0 && z < 7.0 { 0.18 } else { 1.0 }]
        };
        for i in 0..SIDES {
            for (a, b) in [(0.0f32, 0.4f32), (0.4, 0.75)] {
                let shade = [40, 40, 47];
                stands.push(quad([ring(a, i), ring(a, i + 1), ring(b, i + 1), ring(b, i)], [ring(a, i)[0] - x, r, ring(a, i)[2] - z], color(lit(shade, 0.10 * chance((i * 3) as u32, 86)))));
            }
            stands.push(quad([ring(0.75, i), ring(0.75, i + 1), [x, foot + high, z], [x, foot + high, z]], [ring(0.75, i)[0] - x, r, ring(0.75, i)[2] - z], color([58, 58, 66])));
        }
    }
    // The stage, of sleepers, on trestles; its speakers.
    for i in 0..23 {
        let x = -HALF + i as f32 * (2.0 * HALF / 23.0);
        stands.extend(slab([x, DECK - 0.22, 0.0], [x + 2.0 * HALF / 23.0 - 0.05, DECK, DEEP], color(lit(SLEEPER, (chance(i, 87) - 0.5) * 0.24))));
    }
    stands.extend(slab([-HALF, 0.0, 0.25], [HALF, DECK - 0.22, DEEP], color([70, 56, 44])));
    for side in [-1.0f32, 1.0] {
        for i in 0..6 {
            let (col, row) = ((i % 2) as f32, (i / 2) as f32);
            let lo = [side * 9.1 - 0.98 + col * 0.98, DECK + row * 1.12, 1.3];
            stands.extend(slab(lo, add(lo, [0.94, 1.08, 1.0]), color([42, 42, 48])));
            let mid = add(lo, [0.47, 0.54, -0.01]);
            for (r, c) in [(0.40f32, [104, 104, 114]), (0.33, [28, 28, 33]), (0.13, [120, 120, 130])] {
                let at = |n: usize| { let (s, cs) = (n as f32 / 12.0 * TAU).sin_cos(); add(mid, [r * s, r * cs, -0.02 - (0.4 - r) * 0.05]) };
                for n in 0..12 {
                    stands.push(quad([at(n), at(n + 1), at(n + 6), at(n + 6)], [0.0, 0.0, -1.0], color(c)));
                }
            }
        }
    }
    // A hopper upside down, to drum on.
    stands.extend(drum([3.3, DECK, 3.3], 0.42, 0.62, 10, color([206, 60, 52]), color([236, 232, 222])));
    // The gantry the tubs run along, and what holds it up.
    stands.extend(slab([TIP[0] - 0.4, RAIL.0 - 0.28, 8.5], [HALF + 8.4, RAIL.0, 9.5], color(GANTRY)));
    for i in 0..10 {
        let x = -9.0 + i as f32 * 3.0;
        for z in [8.6f32, 9.4] {
            stands.extend(slab([x - 0.11, 0.0, z - 0.11], [x + 0.11, RAIL.0 - 0.2, z + 0.11], color(lit(GANTRY, -0.12))));
        }
        stands.extend(rod([x, 0.4, 8.6], [x + 3.0, RAIL.0 - 0.4, 8.6], 0.06, color(lit(GANTRY, -0.2))));
    }
    for z in [8.62f32, 9.38] {
        stands.extend(slab([TIP[0], RAIL.0, z - 0.05], [HALF + 8.4, RAIL.0 + 0.10, z + 0.05], color([150, 148, 152])));
    }
    // The "p": the tippler's post.
    stands.extend(slab([-16.4, 0.0, 8.1], [-14.9, 11.0, 9.9], color(RUST)));
    // The "H": two legs and a girder, and the raking legs back to the engine house.
    for x in [-6.8f32, 0.9] {
        stands.extend(slab([x, 0.0, 11.4], [x + 2.1, 24.4, 13.4], color(RUST)));
        for k in 0..7 {
            let y = 1.6 + k as f32 * 3.2;
            stands.extend(slab([x - 0.06, y, 11.34], [x + 2.16, y + 0.22, 13.46], color(lit(RUST, -0.28))));
        }
    }
    stands.extend(slab([-4.7, 13.4, 11.7], [0.9, 15.6, 13.1], color(lit(RUST, 0.06))));
    stands.extend(rod([-5.7, 23.0, 13.4], [-5.7, 0.0, 27.0], 0.5, color(lit(RUST, -0.1))));
    stands.extend(rod([1.9, 23.0, 13.4], [1.9, 0.0, 27.0], 0.5, color(lit(RUST, -0.1))));
    for x in [WHEEL[0] - SPOKES, WHEEL[0] + SPOKES] {
        stands.extend(rod([x, WHEEL[1], WHEEL[2] + 0.1], [WHEEL[0] + (x - WHEEL[0]) * 0.3, 7.6, WHEEL[2] + 0.1], 0.04, color([60, 58, 62])));
    }
    // The "1": the chimney, with its lip out to the left.
    for k in 0..13 {
        let y = k as f32 * 2.0;
        stands.extend(slab([10.1, y, 18.8], [12.5, y + 1.86, 21.2], color(lit(BRICK, if k % 2 == 0 { 0.0 } else { -0.10 }))));
        stands.extend(slab([10.14, y + 1.86, 18.84], [12.46, y + 2.0, 21.16], color([206, 190, 172])));
    }
    for k in 0..4 {
        let (x, y) = (10.1 - 0.42 * (k + 1) as f32, 24.8 - k as f32 * 0.6);
        stands.extend(slab([x, y - 0.6, 18.8], [10.1, y, 21.2], color(lit(BRICK, 0.06))));
    }
    stands.extend(slab([9.9, 26.0, 18.6], [12.7, 26.6, 21.4], color([206, 190, 172])));
    // The houses they came from, in a row, and the washing: white, for now.
    for (z, from, n) in [(58.0f32, -46.0f32, 9usize), (62.0, 24.0, 7), (-74.0, -40.0, 14)] {
        let near = if z > 0.0 { -1.0 } else { 1.0 };
        for i in 0..n {
            let x = from + i as f32 * 6.0;
            let c = lit([186, 98, 78], (chance(i as u32, 88) - 0.5) * 0.16);
            stands.extend(slab([x, 0.0, z - 3.0], [x + 5.95, 5.0, z + 3.0], color(c)));
            for (lo, hi) in [(z - 3.3, z), (z + 3.3, z)] {
                stands.push(quad([[x, 4.9, lo], [x + 5.95, 4.9, lo], [x + 5.95, 7.6, hi], [x, 7.6, hi]], [0.0, 1.0, 0.0], color([96, 104, 122])));
            }
            stands.extend(slab([x + 0.5, 6.4, z - 0.5], [x + 1.4, 8.8, z + 0.5], color(lit(c, -0.2))));
            let face = z + near * 3.04;
            for (wx, wy, w, h, c) in [(1.0f32, 0.0f32, 1.1f32, 2.2f32, DYES[i % 7]), (3.2, 0.9, 1.5, 1.4, [214, 232, 242]), (1.0, 3.0, 1.2, 1.3, [214, 232, 242]), (3.4, 3.0, 1.2, 1.3, [214, 232, 242])] {
                stands.push(quad([[x + wx, wy, face], [x + wx + w, wy, face], [x + wx + w, wy + h, face], [x + wx, wy + h, face]], [0.0, 0.0, near], color(c)));
            }
        }
        for i in 0..n * 3 {
            let x = from + 1.0 + i as f32 * 1.9;
            let y = 2.7 - 0.25 * (i as f32 * 0.9).sin().abs();
            let zz = z + near * 7.0;
            stands.push(quad([[x, y - 1.2, zz], [x + 1.1, y - 1.2, zz], [x + 1.1, y, zz], [x, y, zz]], [0.0, 0.0, near], color(if i % 4 == 3 { DYES[i % 7] } else { WHITE })));
        }
    }
    // Their shadows, and then them.
    out.extend(live::cast(&stands, live::unit(SUN), 0.0, mix(YARD, [36, 48, 78], 0.62)).filter(|f| f.pts.iter().all(|p| p[0].abs() < 60.0 && p[2] > -45.0 && p[2] < 37.0)));
    out.extend(stands);
    // The signs: the law, over the stage; and whose song it is, on a banner held up in the crowd's middle.
    let board = |lo: V3, hi: V3, rect: [u16; 4]| quad([[lo[0], lo[1], lo[2]], [hi[0], lo[1], lo[2]], [hi[0], hi[1], lo[2]], [lo[0], hi[1], lo[2]]], [0.0, 0.0, -1.0], color(WHITE).shows(0, rect, false));
    out.push(board([-2.6, RAIL.0 - 0.95 - 0.86, 8.3], [2.6, RAIL.0 - 0.95, 8.3], [310, 243, 320, 52]));
    let (x, z) = (7.3, -8.2);
    out.push(board([x, 2.4, z], [x + 5.6, 4.64, z], [0, 240, 300, 120]));
    for px in [x - 0.05, x + 5.65] {
        out.extend(rod([px, 0.0, z + 0.05], [px, 5.0, z + 0.05], 0.06, color([222, 188, 120])));
        out.extend(blob([px, 5.05, z + 0.05], [0.14; 3], 6, [246, 204, 96]));
    }
    out
}

/// One of them, near enough to touch, at `into` seconds: Walt, with his pick on his shoulder. He turns his head; and he's fond of you.
pub(super) fn teller(into: f32, t: f32) -> Mouse {
    let mut w = walt([2.0, 0.0, -3.2], 0.0);
    w.props = vec![Prop::HardHat, Prop::Pickaxe, Prop::Rings, Prop::Smile, Prop::Lids(40), Prop::Cheeks((90.0 * smooth(span(into, 0.9, 0.5))) as u8)];
    w.fur = SOOT;
    let mut q = rest(w.at, 0.12);
    q.scale = w.scale;
    dance(&mut q, Move::Stand, t * 2.0, 0.6);
    let round = smooth(span(into, 0.45, 0.6));
    q.yaw = lerp(0.95, -0.12, round);
    q.ears = lerp(0.3, 1.0, smooth(span(into, 0.9, 0.3)));
    q.nod = lerp(-0.06, 0.05, round) + 0.02 * (t * 1.7).sin();
    q.tilt = 0.105 * smooth(span(into, 1.0, 0.5));
    q.jaw = 0.0;
    q.blink = if (into - 3.1).abs() < 0.07 { 1.0 } else { 0.0 };
    // His fist by his shoulder and its elbow out in front, so the pick leans back over it.
    paws::arms_of(&mut q, [paws::REST, paws::paw([0.33, 0.62, -0.10], [0.5, -0.7, -1.0], paws::FIST)]);
    Mouse { pose: q, fur: w.fur, detail: Detail::Face, props: w.props }
}
