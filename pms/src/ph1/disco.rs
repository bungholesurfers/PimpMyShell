//! The disco: a floor of lit tiles that's nearly all the light there is, a ball of mirrors, arches of neon round a wall of screens, a mouse
//! at the decks and sixty on the floor, black against it. From straight over it the floor's a screen, twelve by nine, and it's their
//! ears that are in the way. One of them's management, and one's on the ground.

use std::f32::consts::{PI, TAU};

use pms_draw::solid::{Mat, Mesh, Rgb, V3, add, color, dot, mul, sub};

use super::live::{self, Camera, Dot, Shot, drum, glow, lamp, looks, quad, slab};
use super::look::{CREAM, DYES, INK, LOUD, RED, WHITE, cast_for};
use super::moves::{Dancer, Move, dance};
use super::cue::Cue;
use super::place::{Go, Place, dennis};
use crate::feed::motion::ease::{chance, lerp, smooth, span};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::letters::{Word, word};
use crate::feed::motion::{Paint, Stage, lit};
use crate::feed::pic::mix;
use crate::feed::shape::Map;
use crate::mice::{Detail, Mouse, Prop, rest};
use pms_ears::BANDS;
use std::rc::Rc;

/// The floor: tiles across and away, how big each is, and where its near edge is.
const TILES: (usize, usize) = (12, 9);
const TILE: f32 = 0.92;
const NEAR: f32 = 0.0;
/// The ball, and how big it is.
const BALL: V3 = [0.0, 4.75, 3.9];
const ROUND: f32 = 0.72;
/// The room: how wide to each side, how high, and where its back is.
const WIDE: f32 = 8.4;
const HIGH: f32 = 6.6;
const BACK: f32 = 11.2;
/// The wall of screens: half as wide, its foot and its head.
const SCREENS: (f32, f32, f32) = (4.1, 2.0, 5.3);

/// Where Dennis is. He's on his back.
const DOWN: V3 = [1.5, 0.0, 1.55];
/// The channel's name in tiles: a row a number, the leftmost tile the highest of eleven bits.
const NAME: [u16; 7] = [0b000_0101_0010, 0b000_0101_0110, 0b110_0101_0010, 0b101_0111_0010, 0b110_0101_0010, 0b100_0101_0010, 0b100_0101_0111];

/// What the floor shows: squares and rings and any; the name; the song's bands, from the near edge up.
#[derive(Clone, Copy, PartialEq)]
enum Shows {
    Squares,
    Name,
    Bands,
}

pub(super) struct Disco {
    fixed: Mesh,
    dancers: Vec<Dancer>,
    wall: Stage,
    /// The song's words, for the wall.
    words: Option<Vec<Rc<Word>>>,
}

pub(super) fn new(small: bool) -> Disco {
    Disco::new(small)
}

impl Place for Disco {
    fn begin(&mut self, _: u32) {
        self.words = None;
    }

    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, go: &Go) -> f32 {
        let (cue, small, t, b) = (go.cue, s.small(), go.clock(), go.beats());
        let words = self.words.take().unwrap_or_else(|| {
            [go.title, go.artist].iter().flat_map(|l| l.split_whitespace()).map(str::to_uppercase).filter(|w| w.chars().any(char::is_alphanumeric)).take(9).map(|w| word(cast_for(&w, &LOUD), &w, 0.02)).collect()
        });
        self.wall(cue, &words);
        self.words = Some(words);
        let sheet = live::screen(&self.wall);
        // Where it's seen from: another place every eight beats.
        let turn = cue.beat / 8;
        let on = (b / 8.0).fract();
        let star = self.dancers[(turn as usize * 7) % if small { 6 } else { 10 }].at;
        let him = turn % 12 == 1 && !small;
        let star = if him { DOWN } else { star };
        // Every other time, they run round him.
        let ring = him && go.seed.is_multiple_of(2);
        // Straight up from the middle of the floor, that's as wide as the picture and as high.
        let over = turn % 6 == 2 && !small;
        let shows = if !over { Shows::Squares } else if cue.beat % 8 < 5 { Shows::Name } else { Shows::Bands };
        let (cam, faced) = match turn % 6 {
            // A set's too small for a crowd from far off: the front of it, near to.
            0 | 5 if small => (looks([lerp(-1.6, 1.6, smooth(on)), 1.25, -2.9], [0.0, 1.25, 4.4], 50.0), false),
            2 | 4 if small => (looks([lerp(1.5, -1.5, smooth(on)), 1.9, -2.2], [0.0, 0.7, 2.0], 48.0), false),
            0 => (looks([lerp(-1.5, 1.5, smooth(on)), lerp(3.7, 2.9, on), -4.9], [0.0, 0.9, 4.9], 56.0), true),
            1 => {
                let at = star;
                if him {
                    (looks([at[0] + lerp(1.1, -0.7, on), 1.0, at[2] - 2.3], [at[0], 0.42, at[2] + 0.5], 50.0).rolled(-0.05), false)
                } else {
                    (looks([at[0] + lerp(1.3, -0.6, on), 0.75, at[2] - 2.5], [at[0], 0.82, at[2] + 0.6], 46.0).rolled(-0.06), false)
                }
            }
            2 => (looks([0.0, 10.6, NEAR + TILES.1 as f32 * TILE / 2.0 - 0.02], [0.0, 0.0, NEAR + TILES.1 as f32 * TILE / 2.0], lerp(46.5, 44.5, on)), true),
            3 => (looks([lerp(2.4, 1.2, on), 2.15, 6.5], [0.1, 2.15, 9.6], 42.0), true),
            4 => (looks([lerp(-2.6, 2.6, on), 3.3, 8.6], [0.0, 0.2, 1.6], 54.0), true),
            _ => (looks([0.0, 1.25, lerp(-3.0, -1.2, on)], [0.0, 1.9, 6.0], 60.0).rolled(0.05 * (t * 1.3).sin()), true),
        };
        let near = matches!(turn % 6, 1 | 3);
        let mut moving = self.floor(cue, shows);
        if !over {
            moving.extend(ball(t, cue.kick, small));
        }
        moving.extend(meters(cue));
        moving.extend(neon(cue));
        // The floor's moves: everybody the same one now and then, and each their own the rest of the time.
        let all = turn % 4 == 3;
        const FLOOR: [Move; 9] = [Move::Point, Move::Step, Move::Bob, Move::Twist, Move::Roll, Move::Clap, Move::Spin, Move::Kick, Move::Shuffle];
        let mut mice: Vec<Mouse> = Vec::with_capacity(self.dancers.len() + 3);
        for (n, d) in self.dancers.iter().enumerate() {
            if him && ((d.at[0] - DOWN[0]).abs() < 1.7 && d.at[2] < DOWN[2] || ring && (d.at[0] - DOWN[0]).hypot(d.at[2] - DOWN[2]) < 2.1) {
                continue;
            }
            let mut d = d.clone();
            if faced || all {
                d.facing = if faced { PI } else { 0.0 } + (chance(n as u32, 46) - 0.5) * if all { 0.1 } else { 0.7 };
            }
            if all {
                d.late *= 0.4;
            }
            let m = if all { FLOOR[turn as usize / 4 % 3] } else { FLOOR[(chance(n as u32, 47 + turn / 2) * FLOOR.len() as f32) as usize % FLOOR.len()] };
            mice.push(d.moved(m, b, t, Detail::Hero));
        }
        if ring {
            // Round him at a run, the other way about.
            for n in 0..6u32 {
                let round = TAU * n as f32 / 6.0;
                let mut d = Dancer::new(560 + n, [DOWN[0] - 1.5 * round.cos(), 0.0, DOWN[2] + 1.5 * round.sin()], 0.0);
                (d.facing, d.late) = (round, 0.0);
                mice.push(d.moved(Move::Pit, b, t, Detail::Hero));
            }
        }
        if !small {
            // On his back, going round, a turn every two beats and quicker on the kick.
            let d = dennis(DOWN, 0.0);
            let round = PI * (b - d.late) + 0.5 * smooth(span(cue.far, 0.0, 0.5));
            let mut q = rest(add(DOWN, [-0.42 * round.sin(), 0.0, -0.42 * round.cos()]), round);
            (q.tip, q.hop, q.jaw, q.ears) = (1.42, 0.24, 0.5, 1.0);
            crate::mice::paws::arms_of(&mut q, [crate::mice::paws::UP_OPEN, crate::mice::paws::UP_OPEN]);
            mice.push(Mouse { pose: q, fur: d.fur, detail: Detail::Hero, props: d.props });
        }
        // The one at the decks, and the one who's working.
        let mut dj = Dancer::new(500, [0.0, 1.30, 9.85], 0.0);
        dj.scale = 1.35;
        dj.props = vec![Prop::Headphones, Prop::Glasses];
        mice.push(dj.moved(if turn.is_multiple_of(2) { Move::Bob } else { Move::Fists }, b, t, Detail::Hero));
        let mut boss = rest([-3.6, 0.95, 9.1], 0.5);
        dance(&mut boss, Move::Stand, b, 1.0);
        boss.scale = 1.1;
        boss.nod = -0.12;
        boss.yaw = 0.5 * smooth(span((t * 0.23).fract(), 0.45, 0.12)) - 0.5 * smooth(span((t * 0.23).fract(), 0.0, 0.12));
        mice.push(Mouse { pose: boss, fur: [120, 122, 128], detail: Detail::Hero, props: vec![Prop::BowTie, Prop::Waistcoat, Prop::Glasses] });
        // The rig: each lamp on its own round, its color changing with the bar.
        let bar = cue.beat / 4;
        let mut lamps = Vec::new();
        for i in 0..8u32 {
            let x = (i as f32 - 3.5) * 1.9;
            let a = t * (0.8 + 0.11 * i as f32) + i as f32 * 1.9;
            let to = [x * 0.4 + 3.4 * a.sin(), 0.0, 3.4 + 2.8 * (a * 0.73).cos()];
            let c = DYES[[0, 2, 4, 1, 5, 6, 3][((i + bar) % 7) as usize]];
            // From behind the stage, all of them: what they do to the crowd is put an edge on it.
            lamps.push(lamp([x, HIGH - 0.3, if i % 2 == 0 { 9.4 } else { 8.2 }], to, lit(c, 0.06), if over { 0.0 } else { 0.9 + 1.5 * cue.kick }, 9.0, 17.0));
        }
        lamps.push(lamp([0.0, 6.2, 5.2], [0.0, 2.0, 9.9], [255, 226, 190], 2.6, 26.0, 9.0));
        let under = |at: V3| -> [f32; 3] {
            // The tile it's on, and a little of the ones all round that.
            let mut sum = [0.0f32; 3];
            for (dx, dz, k) in [(0.0, 0.0, 1.0f32), (-TILE, 0.0, 0.35), (TILE, 0.0, 0.35), (0.0, -TILE, 0.35), (0.0, TILE, 0.35)] {
                let (i, j) = tile_under(add(at, [dx, 0.0, dz]));
                let (c, much) = tile(cue, shows, i, j);
                let l = glow(c, 1.9 * k * much * (1.0 - 0.45 * cue.far));
                (0..3).for_each(|n| sum[n] += l[n]);
            }
            sum
        };
        let (walls, dots) = if small || over { (Mesh::new(), Vec::new()) } else { sparks(t, &mice) };
        moving.extend(walls);
        let shot = Shot {
            cam,
            fixed: &self.fixed,
            moving,
            mice,
            // Next to nothing, magenta from one side and blue from the other: the floor's what they're lit by.
            around: if small || near { [[0.62, 0.20, 0.50], [0.18, 0.30, 0.72], [0.40, 0.30, 0.56], [0.22, 0.14, 0.34], [0.46, 0.24, 0.54], [0.26, 0.20, 0.38]] } else { [[0.16, 0.04, 0.14], [0.04, 0.07, 0.22], [0.20, 0.16, 0.32], [0.10, 0.05, 0.12], [0.24, 0.12, 0.28], [0.03, 0.02, 0.05]] },
            sun: None,
            front: if small { [0.95, 0.88, 0.92] } else if near { [0.50, 0.45, 0.47] } else if turn % 6 == 4 { [0.20, 0.17, 0.18] } else { [0.0; 3] },
            floor: Some(&under),
            shadow: None,
            beams: 8,
            lamps,
            haze: 0.034,
            fog: None,
            screens: [Some(&sheet), None],
            dots,
        };
        s.ground([10, 5, 26]);
        camera.film(s, &shot);
        if !small {
            // The tiles' own bloom.
            for j in 0..TILES.1 {
                for i in 0..TILES.0 {
                    let (c, much) = tile(cue, shows, i, j);
                    let (x, z) = ((i as f32 - TILES.0 as f32 / 2.0) * TILE, NEAR + j as f32 * TILE);
                    let four = [[x, z], [x + TILE, z], [x + TILE, z + TILE], [x, z + TILE]].map(|p| live::onto(&shot.cam, s, [p[0], 0.0, p[1]]));
                    if much > 0.0 && let [Some(a), Some(b), Some(c2), Some(d)] = four {
                        s.glow.fill(&Path::of(vec![a.0, b.0, c2.0, d.0]), &Map::ID, glow(c, (0.16 + 0.22 * cue.kick) * much));
                    }
                }
            }
        }
        if !small && !over && let Some((p, k)) = live::onto(&shot.cam, s, sub(BALL, [ROUND * 0.35, -ROUND * 0.35, ROUND * 0.7])) {
            s.glint(p, (0.5 + 0.5 * cue.kick) * 1.1 * k, 4, 0.25, [1.0, 0.96, 1.0]);
        }
        s.glow.fill(&Path::rect(-5.0, -5.0, s.wide() + 10.0, 490.0), &Map::ID, [0.022 * cue.snap, 0.02 * cue.snap, 0.03 * cue.snap]);
        s.develop();
        s.corners(0.34);
        0.0
    }
}

impl Disco {
    fn new(small: bool) -> Disco {
        let mut dancers = Vec::new();
        let (across, away) = if small { (6, 2) } else { (10, 6) };
        for j in 0..away {
            for i in 0..across {
                let n = (j * across + i) as u32;
                let gap = (TILES.0 as f32 * TILE - 0.8) / across as f32;
                let x = (i as f32 - (across as f32 - 1.0) / 2.0) * gap + (chance(n, 41) - 0.5) * 0.36 + if j % 2 == 1 { gap * 0.24 } else { -gap * 0.24 };
                let z = NEAR + 0.7 + j as f32 * 1.36 + (chance(n, 42) - 0.5) * 0.4;
                // Room for the one who's down.
                if !small && (x - DOWN[0]).hypot(z - DOWN[2]) < 0.95 {
                    continue;
                }
                let mut d = Dancer::new(n, [x, 0.0, z], (chance(n, 43) - 0.5) * 1.5);
                if chance(n, 44) > 0.62 {
                    d.props.push([Prop::Glasses, Prop::BowTie, Prop::Cap, Prop::Glasses][(chance(n, 45) * 4.0) as usize % 4]);
                }
                dancers.push(d);
            }
        }
        let wall = if small { Stage::new(32, 13) } else { Stage::new(120, 48) };
        Disco { fixed: room([0, 0, wall.w as u16, wall.h as u16]), dancers, wall, words: None }
    }

    /// What's on the wall of screens: the song's bands one bar, and a word of it the next.
    fn wall(&mut self, cue: &Cue, words: &[Rc<Word>]) {
        let w = &mut self.wall;
        let wide = w.wide();
        let bar = cue.beat / 4;
        if !words.is_empty() && bar % 2 == 1 {
            let c = DYES[bar as usize % 3];
            w.ground(lit(c, -0.10 + 0.25 * cue.kick));
            let word = &words[(cue.beat / 8) as usize % words.len()];
            let cap = (wide * 0.92 / word.wide.max(0.5)).min(400.0);
            let m = put((wide - word.wide * cap) / 2.0, 240.0 - cap / 2.0, cap, 0.0);
            w.fill(&word.path().moved(&m), &Map::ID, if cue.beat.is_multiple_of(2) { WHITE } else { INK });
            return;
        }
        w.ground([14, 6, 40]);
        let each = wide / (BANDS * 2) as f32;
        for i in 0..BANDS * 2 {
            let band = if i < BANDS { BANDS - 1 - i } else { i - BANDS };
            let high = 20.0 + 440.0 * cue.bands[band].min(1.0);
            w.fill(&Path::rect(i as f32 * each + each * 0.12, 480.0 - high, each * 0.76, high), &Map::ID, Paint::Along((0.0, 480.0), (0.0, 0.0), &[(0.0, DYES[4]), (0.35, DYES[2]), (0.65, DYES[1]), (1.0, RED)]));
        }
    }

    fn floor(&self, cue: &Cue, shows: Shows) -> Mesh {
        let mut out = Mesh::with_capacity(TILES.0 * TILES.1);
        let gone = 1.0 - 0.38 * cue.far;
        for j in 0..TILES.1 {
            for i in 0..TILES.0 {
                let (x, z) = ((i as f32 - TILES.0 as f32 / 2.0) * TILE, NEAR + j as f32 * TILE);
                let (c, much) = tile(cue, shows, i, j);
                let c = mix([17, 9, 38], lit(c, 0.30 + 0.30 * cue.kick), much * if shows == Shows::Squares { gone } else { 0.75 + 0.25 * gone });
                let g = 0.035;
                out.push(quad([[x + g, 0.0, z + g], [x + TILE - g, 0.0, z + g], [x + TILE - g, 0.0, z + TILE - g], [x + g, 0.0, z + TILE - g]], [0.0, 1.0, 0.0], color(c).unlit()));
            }
        }
        out
    }
}

/// Which tile's under a point, and what one shows on a beat: its color, and how lit it is.
fn tile_under(at: V3) -> (usize, usize) {
    let on = |v: f32, n: usize| (v.max(0.0) as usize).min(n - 1);
    (on(at[0] / TILE + TILES.0 as f32 / 2.0, TILES.0), on((at[2] - NEAR) / TILE, TILES.1))
}

fn tile(cue: &Cue, shows: Shows, i: usize, j: usize) -> (Rgb, f32) {
    let beat = cue.beat;
    match shows {
        Shows::Squares => {}
        Shows::Name => {
            // Its three letters each their own color, and the colors go round on the beat.
            let on = (1..8).contains(&j) && i < 11 && NAME[7 - j] >> (10 - i) & 1 == 1;
            return (DYES[[0, 1, 3][if i < 4 { 0 } else if i < 8 { 1 } else { 2 }] + beat as usize % 3], if on { 1.0 } else { 0.0 });
        }
        Shows::Bands => return (DYES[[4, 4, 3, 3, 2, 2, 1, 0, 0][j.min(8)]], if (j as f32) < 1.0 + 8.5 * cue.bands[(i * BANDS / TILES.0).min(BANDS - 1)] { 1.0 } else { 0.0 }),
    }
    let ring = (((i as f32 - 5.5).abs().max((j as f32 - 4.0).abs())) as u32 + 64 - beat % 8) % 4;
    let on = match (beat / 8) % 3 {
        0 => (i + j + beat as usize).is_multiple_of(2),
        1 => ring == 0,
        _ => chance((i * 31 + j) as u32, beat) > 0.55,
    };
    (DYES[(i + j + beat as usize) % 7], if on { 1.0 } else { 0.0 })
}

/// The room, and all in it that stays as it is; its screens show `rect` of the sheet they're given.
fn room(rect: [u16; 4]) -> Mesh {
    let mut out = Mesh::new();
    let dark = color([52, 34, 84]);
    let edge = TILES.0 as f32 * TILE / 2.0;
    let far = NEAR + TILES.1 as f32 * TILE;
    // The ground round the floor, the walls and the ceiling, in panels, so that the lamps have something to run over.
    let panels = |out: &mut Mesh, from: V3, u: V3, v: V3, n: (usize, usize), toward: V3, mat: &dyn Fn(usize, usize) -> Mat| {
        for j in 0..n.1 {
            for i in 0..n.0 {
                let p = |a: usize, b: usize| add(from, add(mul(u, a as f32 / n.0 as f32), mul(v, b as f32 / n.1 as f32)));
                out.push(quad([p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)], toward, mat(i, j)));
            }
        }
    };
    let tall = HIGH + 0.3;
    panels(&mut out, [-WIDE, -0.22, -7.0], [2.0 * WIDE, 0.0, 0.0], [0.0, 0.0, BACK + 7.0], (9, 10), [0.0, 1.0, 0.0], &|_, _| color([58, 40, 88]));
    panels(&mut out, [-WIDE, -0.22, BACK], [2.0 * WIDE, 0.0, 0.0], [0.0, tall, 0.0], (12, 5), [0.0, 0.0, -1.0], &|i, _| if i % 2 == 0 { dark } else { color([66, 42, 98]) });
    for side in [-1.0f32, 1.0] {
        panels(&mut out, [side * WIDE, -0.22, -7.0], [0.0, 0.0, BACK + 7.0], [0.0, tall, 0.0], (14, 4), [-side, 0.0, 0.0], &|i, _| if i % 2 == 0 { dark } else { color([72, 44, 100]) });
    }
    panels(&mut out, [-WIDE, HIGH, -7.0], [2.0 * WIDE, 0.0, 0.0], [0.0, 0.0, BACK + 7.0], (8, 8), [0.0, -1.0, 0.0], &|_, _| color([26, 18, 46]));
    // What's behind whoever's dancing: the way in, a bar along the wall with its bottles lit from under, and a gallery over it.
    let near = -6.98;
    out.extend(slab([-WIDE, 3.0, -7.0], [WIDE, 3.35, -5.6], color([110, 62, 140])));
    out.extend(slab([-WIDE, 3.35, -5.70], [WIDE, 4.1, -5.62], color([70, 40, 98])));
    for i in 0..34 {
        let x = -WIDE + 0.25 + i as f32 * 0.5;
        out.extend(slab([x - 0.03, 3.35, -5.60], [x + 0.03, 4.1, -5.55], color([206, 204, 224])));
    }
    for (i, dye) in DYES.into_iter().enumerate() {
        let x = (i as f32 - 3.0) * 2.3;
        // Rounds of light on the gallery's wall, in the dyes' order.
        for (r, k) in [(0.72f32, 0.0f32), (0.50, 0.35), (0.26, 0.8)] {
            let at = |n: usize| { let (s, c) = (n as f32 / 20.0 * TAU).sin_cos(); [x + r * s, 5.2 + r * c, near + 0.02 + k * 0.03] };
            for n in 0..20 {
                out.push(quad([at(n), at(n + 1), [x, 5.2, near + 0.02 + k * 0.03], [x, 5.2, near + 0.02 + k * 0.03]], [0.0, 0.0, 1.0], color(lit(dye, k)).unlit()));
            }
        }
    }
    out.extend(slab([-6.6, -0.22, -6.2], [6.6, 0.95, -5.7], color([150, 44, 92])));
    out.extend(slab([-6.7, 0.95, -6.3], [6.7, 1.05, -5.6], color([206, 204, 224])));
    out.push(quad([[-6.6, 1.35, near], [6.6, 1.35, near], [6.6, 2.75, near], [-6.6, 2.75, near]], [0.0, 0.0, 1.0], color([255, 176, 96]).unlit()));
    for i in 0..52u32 {
        let (x, shelf) = (-6.4 + (i / 2) as f32 * 0.5 + 0.1 * chance(i, 6), if i % 2 == 0 { 1.4 } else { 2.08 });
        let c = [DYES[4], DYES[0], DYES[2], DYES[6], DYES[3], CREAM][(chance(i, 7) * 6.0) as usize % 6];
        let tall = 0.34 + 0.16 * chance(i, 8);
        out.extend(slab([x - 0.07, shelf, near + 0.1], [x + 0.07, shelf + tall, near + 0.24], color(lit(c, 0.1)).unlit()));
        out.extend(slab([x - 0.025, shelf + tall, near + 0.14], [x + 0.025, shelf + tall + 0.13, near + 0.2], color(lit(c, -0.2)).unlit()));
    }
    for y in [1.33f32, 2.01] {
        out.extend(slab([-6.6, y, near], [6.6, y + 0.06, near + 0.34], color([90, 40, 60])));
    }
    // The floor's plinth, with a chrome lip round it.
    out.extend(slab([-edge - 0.16, -0.22, NEAR - 0.16], [edge + 0.16, -0.012, far + 0.16], color([24, 14, 44])));
    let chrome = color([206, 204, 224]);
    for (lo, hi) in [([-edge - 0.2, -0.10, NEAR - 0.2], [edge + 0.2, 0.03, NEAR - 0.08]), ([-edge - 0.2, -0.10, far + 0.08], [edge + 0.2, 0.03, far + 0.2]), ([-edge - 0.2, -0.10, NEAR - 0.2], [-edge - 0.08, 0.03, far + 0.2]), ([edge + 0.08, -0.10, NEAR - 0.2], [edge + 0.2, 0.03, far + 0.2])] {
        out.extend(slab(lo, hi, chrome));
    }
    // The stage, its steps, and the desk with two decks on it.
    out.extend(slab([-5.4, -0.22, 8.75], [5.4, 0.95, BACK], color([84, 52, 122])));
    out.extend(slab([-5.44, 0.86, 8.70], [5.44, 0.97, 8.82], chrome));
    out.extend(slab([-1.35, 0.95, 9.0], [1.35, 1.72, 9.4], color([222, 60, 96])));
    out.extend(slab([-1.45, 1.70, 8.95], [1.45, 1.78, 9.5], chrome));
    for x in [-0.85f32, 0.85] {
        out.extend(drum([x, 1.78, 9.22], 0.30, 0.03, 18, color([20, 18, 26]), color([28, 26, 34])));
        out.extend(drum([x, 1.81, 9.22], 0.10, 0.012, 12, color(RED), color(RED)));
    }
    out.extend(slab([-0.35, 1.78, 9.02], [0.35, 1.84, 9.42], color([60, 58, 72])));
    // Two stacks of speakers.
    for side in [-1.0f32, 1.0] {
        for (y, r) in [(0.95f32, 0.46f32), (2.05, 0.36), (2.95, 0.26)] {
            let (x, tall) = (side * 4.75, r * 2.0 + 0.16);
            out.extend(slab([x - 0.55, y, 9.4], [x + 0.55, y + tall, 10.3], color([34, 30, 44])));
            let ring = |r: f32, z: f32, c: Rgb| -> Mesh {
                (0..16).map(|i| {
                    let p = |k: usize| { let (s, c) = (k as f32 / 16.0 * TAU).sin_cos(); [x + r * s, y + tall / 2.0 + r * c, z] };
                    quad([p(i), p(i + 1), [x, y + tall / 2.0, z], [x, y + tall / 2.0, z]], [0.0, 0.0, -1.0], color(c))
                }).collect()
            };
            out.extend(ring(r, 9.392, [92, 88, 106]));
            out.extend(ring(r * 0.82, 9.386, [26, 24, 34]));
            out.extend(ring(r * 0.34, 9.38, [150, 146, 166]));
        }
    }
    // The screens' frame, and the screens.
    let (half, foot, head) = SCREENS;
    out.extend(slab([-half - 0.12, foot - 0.12, 10.7], [half + 0.12, head + 0.12, 10.9], color([40, 34, 56])));
    out.push(quad([[-half, foot, 10.69], [half, foot, 10.69], [half, head, 10.69], [-half, head, 10.69]], [0.0, 0.0, -1.0], color(WHITE).unlit().shows(0, rect, true)));
    // What the ball hangs from.
    out.extend(slab([-0.02, BALL[1] + ROUND, BALL[2] - 0.02], [0.02, HIGH, BALL[2] + 0.02], chrome));
    out
}

/// The ball of mirrors, turning: each one catches a lamp now and then.
fn ball(t: f32, kick: f32, small: bool) -> Mesh {
    let (rows, round) = if small { (6, 10) } else { (13, 26) };
    let mut out = Mesh::with_capacity(rows * round);
    let turn = t * 0.5;
    for j in 0..rows {
        for i in 0..round {
            let p = |a: usize, b: usize| -> V3 {
                let (la, lo) = (PI * b as f32 / rows as f32 - PI / 2.0, TAU * a as f32 / round as f32 + turn);
                [la.cos() * lo.sin(), la.sin(), la.cos() * lo.cos()]
            };
            let four = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)];
            let mid = mul(add(add(four[0], four[1]), add(four[2], four[3])), 0.25);
            let four = four.map(|q| add(BALL, mul(add(mid, mul(sub(q, mid), 0.90)), ROUND)));
            let n = (j * round + i) as u32;
            let catches = chance(n, (t * 7.0 + chance(n, 5)) as u32);
            let c = mix([70, 64, 104], [214, 210, 240], 0.5 + 0.5 * mid[1]);
            let c = if catches > 0.86 { mix(WHITE, DYES[n as usize % 7], 0.25) } else { mix(c, WHITE, 0.25 * kick * catches) };
            out.push(quad(four, mid, color(c).unlit()));
        }
    }
    out
}

/// What the ball throws round the room: a dot of light wherever one of its mirrors' lines meets a wall, going round with it; or somebody's
/// back, on the way there.
fn sparks(t: f32, mice: &[Mouse]) -> (Mesh, Vec<Dot>) {
    let (mut out, mut dots) = (Mesh::new(), Vec::new());
    for n in 0..300u32 {
        let (la, lo) = ((chance(n, 1) - 0.62) * 1.7, TAU * chance(n, 2) + t * 0.5);
        let d = [la.cos() * lo.sin(), la.sin(), la.cos() * lo.cos()];
        // Which wall it gets to first.
        let to = |v: f32, d: f32, lo: f32, hi: f32| if d > 1e-4 { (hi - v) / d } else if d < -1e-4 { (lo - v) / d } else { f32::MAX };
        let (kx, ky, kz) = (to(BALL[0], d[0], -WIDE, WIDE), to(BALL[1], d[1], -0.22, HIGH), to(BALL[2], d[2], -7.0, BACK));
        let k = kx.min(ky).min(kz);
        // Whoever's in its way first, as a body and a head.
        let met = mice.iter().flat_map(|m| [(0.42, 0.27), (0.82, 0.22)].map(|(y, r)| (add(m.pose.at, [0.0, y * m.pose.scale + m.pose.hop, 0.0]), r * m.pose.scale))).filter_map(|(mid, r)| {
            let to = sub(mid, BALL);
            let along = dot(to, d);
            let off = dot(to, to) - along * along;
            (off < r * r && along > 0.0).then(|| along - (r * r - off).sqrt())
        }).fold(f32::MAX, f32::min);
        if met < k {
            dots.push(Dot { at: add(BALL, mul(d, met - 0.03)), r: 0.030 + 0.016 * chance(n, 3), c: mix(WHITE, DYES[n as usize % 7], 0.45) });
            continue;
        }
        let at = add(BALL, mul(d, k * 0.996));
        let r = 0.045 + 0.05 * chance(n, 3);
        let (u, v): (V3, V3) = if k == kx { ([0.0, 0.0, r * 1.5], [0.0, r, 0.0]) } else if k == ky { ([r, 0.0, 0.0], [0.0, 0.0, r * 1.5]) } else { ([r * 1.5, 0.0, 0.0], [0.0, r, 0.0]) };
        let c = mix(WHITE, DYES[n as usize % 7], 0.35);
        out.push(quad([sub(sub(at, u), v), sub(add(at, u), v), add(add(at, u), v), add(sub(at, u), v)], mul(d, -1.0), color(c).unlit()));
    }
    (out, dots)
}

/// Up the side walls, a ladder of lights for each of the song's bands.
fn meters(cue: &Cue) -> Mesh {
    let mut out = Mesh::new();
    for side in [-1.0f32, 1.0] {
        for i in 0..10usize {
            let high = (cue.bands[(i * 2).min(BANDS - 1)] * 9.0) as usize;
            let z = 9.6 - i as f32 * 1.35;
            for n in 0..9usize {
                let y = 0.5 + n as f32 * 0.56;
                let c = [DYES[4], DYES[4], DYES[3], DYES[3], DYES[2], DYES[2], DYES[1], DYES[0], DYES[0]][n];
                let c = if n < high { lit(c, 0.2) } else { mix([44, 28, 70], c, 0.14) };
                let x = side * (WIDE - 0.02);
                out.push(quad([[x, y, z - 0.42], [x, y, z + 0.42], [x, y + 0.42, z + 0.42], [x, y + 0.42, z - 0.42]], [-side, 0.0, 0.0], color(c).unlit()));
            }
        }
    }
    out
}

/// Arches of neon round the screens, lit from the inside out on the beat.
fn neon(cue: &Cue) -> Mesh {
    let mut out = Mesh::new();
    const PIECES: usize = 22;
    for ring in 0..4usize {
        let (half, foot, top) = (SCREENS.0 + 0.45 + ring as f32 * 0.42, 0.95f32, SCREENS.2 - 1.9);
        let lit_now = (-(((cue.far * 4.0) - ring as f32).rem_euclid(4.0)) * 0.9).exp();
        let c = DYES[[0, 1, 2, 4][ring]];
        let c = mix(lit(c, -0.45), lit(c, 0.45), lit_now);
        // Straight up from the stage, and round over the top.
        let at = |k: f32, r: f32| -> V3 {
            if k < 0.2 {
                [-r, lerp(foot, top, k / 0.2), 10.55]
            } else if k > 0.8 {
                [r, lerp(top, foot, (k - 0.8) / 0.2), 10.55]
            } else {
                let a = PI * (k - 0.2) / 0.6;
                [-r * a.cos(), top + (r * 0.62) * a.sin(), 10.55]
            }
        };
        for i in 0..PIECES {
            let (a, b) = (i as f32 / PIECES as f32, (i + 1) as f32 / PIECES as f32);
            out.push(quad([at(a, half - 0.05), at(b, half - 0.05), at(b, half + 0.05), at(a, half + 0.05)], [0.0, 0.0, -1.0], color(c).unlit()));
        }
    }
    out
}
