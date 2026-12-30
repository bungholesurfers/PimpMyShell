//! The wheel: a space station's one big room, a tube six metres across with a track round it. Three rings of runners go round the track in
//! time with the song, and that's the only gravity there is: whoever's running is held to the wall, and the wall's the floor all the way
//! round. When the song stops they come off it and float.
//!
//! At the tube's end is the tank, round, gold and lit from behind: it's the Sun of the place, everything's lit by it, and it's the one round
//! gold thing there is. Nothing's the right way up, and nothing says which way that would be.
//!
//! Everything goes by the beat: a runner's a twelfth of the way round after each, where the one in front of it was, so on the beat the
//! picture's always the same clock, and between beats it turns. There are three dresses for it, by the play: morning; lights out, by the
//! lamps on their hats; and the old module, in olive, with plants.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use pms_draw::solid::{Cam, Face, Mat, Mesh, Rgb, Sheet, Spot, V3, add, color, cross, dot, mul, sub, turn};

use super::live::{self, Camera, Cuts, Dot, Shot, lamp, looks, quad, rod};
use super::look::{self, CREAM, DYES, INK, LOUD, WHITE, WIDE, cast_for, logo};
use super::place::{BAND, Go, Place};
use crate::feed::motion::ease::{chance, lerp, smooth, span, wiggle};
use crate::feed::motion::ink::{self, Path, put};
use crate::feed::motion::letters::{Set, word};
use crate::feed::motion::sheet::{Sheet as Picture, cloud};
use crate::feed::motion::{How, Paint, Stage, light, lit};
use crate::feed::pic::mix;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;
use crate::mice::cast::{Level, built};
use crate::mice::paws::{self, FIST, OPEN, paw};
use crate::mice::{Detail, FUR, Leg, Mouse, Prop, Squeak, rest};

/// The tube: how far its wall is from its axis, how many flats it has round it, where its near end is, and the tank's.
const R: f32 = 3.0;
const FLATS: usize = 24;
const NEAR_END: f32 = -1.4;
const FAR_END: f32 = 11.0;
/// The track, and the middle of each of its three lanes, along the tube.
const TRACK: (f32, f32) = (4.2, 8.95);
const LANES: [f32; 3] = [4.6, 7.0, 8.6];
/// Which way each lane goes round.
const WAYS: [f32; 3] = [1.0, -1.0, 1.0];
/// What's painted on the track: the song's name and whose it is, from where to where.
const TITLE: (f32, f32) = (5.02, 6.58);
const ARTIST: (f32, f32) = (7.42, 8.22);
/// How many run in each lane; and how much further round each is after a beat.
const EACH: usize = 12;
const PACE: f32 = TAU / 12.0;
/// On a set there's one lane, the middle one, and this many in it.
const FEW: usize = 10;
/// The tank's glass; and on a set, where it's to be seen from across a room.
const GLASS: f32 = 1.5;
const WIDER: f32 = 2.25;
/// The windows in the first lane's floor, one in every third flat, and how big.
const PORT: f32 = 0.33;
/// What's written: a flat's worth of the track across, and how much of the sheet each line has.
const CELL: usize = 96;
const LINES: (usize, usize) = (192, 96);

/// Where the channel's name is on it, for the door at the near end.
const NAME: [usize; 4] = [0, 288, 272, 160];

/// And the house's, for the drum; and the one sign there is, round over the tank.
const SKIN: [usize; 4] = [272, 288, 160, 160];
const SIGN: [usize; 4] = [448, 288, 768, 160];

/// When each shot ends, in seconds.
static ENDS: [f32; 7] = [4.0, 8.0, 10.0, 14.0, 18.0, 20.0, 99.0];

/// How the place is dressed.
struct Dress {
    wall: [Rgb; 2],
    trim: Rgb,
    rail: Rgb,
    track: Rgb,
    rim: Rgb,
    strips: [Rgb; 8],
    around: [[f32; 3]; 6],
    title: Rgb,
    artist: Rgb,
    /// The sign's: what it's painted on, and in.
    sign: (Rgb, Rgb),
    /// What there is of Earth's own light, round the windows.
    sea: Rgb,
    /// Whether the walls are padded, and there are plants.
    quilt: bool,
}

fn dress(which: usize) -> Dress {
    let dyes = std::array::from_fn(|i| if i < 7 { DYES[i] } else { CREAM });
    match which {
        1 => Dress {
            wall: [[24, 32, 86], [16, 20, 62]],
            trim: [40, 48, 108],
            rail: [70, 84, 170],
            track: [8, 8, 18],
            rim: [70, 74, 110],
            strips: std::array::from_fn(|i| if i % 2 == 0 { [255, 46, 136] } else { [34, 224, 255] }),
            around: [[0.30, 0.30, 0.44], [0.30, 0.30, 0.44], [0.30, 0.32, 0.48], [0.30, 0.30, 0.44], [0.42, 0.34, 0.30], [0.26, 0.28, 0.46]],
            title: [120, 230, 250],
            artist: [255, 90, 160],
            sign: ([14, 14, 30], [255, 226, 150]),
            sea: [30, 50, 120],
            quilt: false,
        },
        2 => Dress {
            wall: [[150, 152, 82], [120, 128, 62]],
            trim: [84, 88, 44],
            rail: [222, 206, 160],
            track: [78, 44, 26],
            rim: [184, 134, 58],
            strips: [[255, 207, 134]; 8],
            around: [[0.44, 0.40, 0.34], [0.44, 0.40, 0.34], [0.46, 0.42, 0.36], [0.44, 0.40, 0.34], [0.62, 0.48, 0.24], [0.42, 0.40, 0.38]],
            title: CREAM,
            artist: [250, 168, 48],
            sign: ([78, 44, 26], CREAM),
            sea: [70, 150, 220],
            quilt: true,
        },
        _ => Dress {
            wall: [[233, 235, 228], [206, 212, 212]],
            trim: [168, 178, 184],
            rail: [31, 111, 208],
            track: INK,
            rim: [154, 163, 168],
            strips: dyes,
            around: [[0.66, 0.69, 0.76], [0.66, 0.69, 0.76], [0.68, 0.72, 0.80], [0.66, 0.68, 0.74], [0.72, 0.60, 0.42], [0.60, 0.64, 0.74]],
            title: CREAM,
            artist: [120, 196, 255],
            sign: (INK, CREAM),
            sea: [70, 150, 220],
            quilt: false,
        },
    }
}

pub(super) struct Wheel {
    small: bool,
    /// The room in each of its dresses, and the hull round it, once they've been seen. They stay where they are: the graphics card goes by that.
    rooms: [Mesh; 3],
    hulls: [Mesh; 3],
    /// The old module's plants, this side of the track: they aren't there while the camera's among them.
    plants: Mesh,
    which: usize,
    written: Option<Sheet>,
    cuts: Cuts,
    /// When the last picture was, in seconds; and what the lights have had of the song's knocks.
    seen: f32,
    flash: Flash,
    /// When this shot began, and the beat it did; and the one everybody lands on, in the first of them.
    began_at: f32,
    from: f32,
    land: f32,
    began: bool,
    loose: Loose,
    /// What's outside, by day and by night, once it's been seen: all of it, and what's under the windows.
    earth: [Option<Picture>; 2],
    below: [Option<Picture>; 2],
}

pub(super) fn new(small: bool) -> Wheel {
    let none = || [Mesh::new(), Mesh::new(), Mesh::new()];
    Wheel { small, rooms: none(), hulls: none(), plants: Mesh::new(), which: 0, written: None, cuts: Cuts::new(&ENDS), seen: 0.0, flash: Flash::default(), began_at: 0.0, from: 0.0, land: 0.0, began: false, loose: Loose::default(), earth: [None, None], below: [None, None] }
}

/// Which lane number `n` runs in, how far along it that is and which way round; where in it he is at first, and how much further round after a
/// beat.
fn lane_of(small: bool, n: u32) -> (usize, f32, f32, f32, f32) {
    let (lane, i, pace) = if small { (1, n as usize, TAU / FEW as f32) } else { (n as usize / EACH, n as usize % EACH, PACE) };
    (lane, LANES[lane.min(2)], WAYS[lane.min(2)], (i as f32 + 0.25) * pace, pace)
}

/// The shots, in order.
const CLOCK: usize = 0;
const STAR: usize = 1;
const HURDLE: usize = 2;
const IRIS: usize = 3;
const TANK: usize = 4;
const OUTSIDE: usize = 5;

/// What a picture goes by, besides what it's told.
struct Now<'a> {
    go: &'a Go<'a>,
    shot: usize,
    at: f32,
    t: f32,
    b: f32,
    /// A count: a beat, or two or half of one if they're very quick or slow. How long it is, how many beats, and how many have been since the
    /// shot began.
    count: f32,
    per: f32,
    c: f32,
    /// How far through the shot it is.
    k: f32,
    /// How many there are to a lane.
    each: f32,
    /// Whether the song's so quiet that there's nothing to run to.
    quiet: bool,
    /// Whether Dennis doesn't make it across.
    stuck: bool,
}

/// Whether they're held to the wall: since when they haven't been (in seconds, and the beat it was), and since when they're on their way back.
#[derive(Clone, Copy, Debug, Default)]
struct Loose {
    off: Option<(f32, f32)>,
    on: Option<f32>,
    /// How many beats behind the song's the wheel's own count is: whoever comes back to the wall takes the place nearest him, not the one he had.
    shift: f32,
    /// Whether it's because it's the end, and nobody's told Dennis.
    last: bool,
}

/// One of them, as far as that goes: how much it's on the wall (1, all of it), the beat its place there goes by, how much it's still running,
/// and how long since it landed, in seconds.
#[derive(Clone, Copy, Debug)]
struct Hold {
    on: f32,
    b: f32,
    run: f32,
    landed: f32,
}

impl Now<'_> {
    /// How far Dennis has got from the middle of it to the wall, when he's stuck there: 1 if he isn't.
    fn afloat(&self) -> f32 {
        if self.stuck && !self.quiet && self.shot > IRIS { if self.shot > OUTSIDE { span(self.c, 1.5, 2.2) } else { 0.0 } } else { 1.0 }
    }
}

/// How many counts it is, on the whole, before one of them lets go.
const LINGER: f32 = 1.3;

impl Loose {
    /// Where in a lane's round the ones that are afloat are: where they let go, on the whole.
    fn left(&self, g: &Now) -> f32 {
        self.off.map_or(g.b - self.shift, |(_, b)| b + LINGER * g.per)
    }

    fn hold(&self, n: u32, g: &Now) -> Hold {
        let live = g.b - self.shift;
        let Some((off, off_b)) = self.off else { return Hold { on: 1.0, b: live, run: 1.0, landed: 9.0 } };
        // They go one by one, the two on either side of Dennis first; Dennis, once he's noticed. At the end he doesn't.
        let wait = if n == 1 || n as usize == EACH - 1 { 0.0 } else if n > 0 { 2.0 * LINGER * chance(n, 411) } else if self.last { 99.0 } else { 3.6 } * g.count;
        let gone = g.at - off - wait;
        let free = if gone > 0.0 { 1.0 - (1.0 - span(gone, 0.0, if self.last { 1.7 } else { 2.6 })).powi(2) } else { 0.0 };
        // Nobody stops dead.
        let stood = if gone > 0.0 { off_b + (wait + 0.45 * (1.0 - (-gone / 0.45).exp())) / g.go.beat.max(0.1) } else { live };
        let run = 1.0 - span(gone, 0.2, 1.2 * g.count);
        let Some(on) = self.on else { return Hold { on: 1.0 - free, b: stood, run, landed: 9.0 } };
        let wait = if n == 0 { 1.0 } else { 0.0 } * g.count;
        let u = span(g.at - on - wait, 0.0, g.count);
        let round = (live - stood + g.each / 2.0).rem_euclid(g.each) - g.each / 2.0;
        Hold { on: lerp(1.0 - free, 1.0, u.powf(1.15)), b: stood + round * u, run: run.max(span(u, 0.92, 0.08)), landed: if u >= 1.0 { g.at - on - wait - g.count } else { 9.0 } }
    }
}

/// How much of a kick or a snare the lights take: all of it, but never of more than three in a second.
#[derive(Clone, Copy, Debug, Default)]
struct Flash {
    was: f32,
    at: f32,
    full: bool,
}

impl Flash {
    fn takes(&mut self, knock: f32, at: f32) -> f32 {
        if knock > self.was + 0.15 {
            self.full = !(0.0..0.34).contains(&(at - self.at));
            if self.full {
                self.at = at;
            }
        }
        self.was = knock;
        if self.full { 1.0 } else { 0.25 }
    }
}

impl Place for Wheel {
    fn begin(&mut self, seed: u32) {
        let c = chance(seed, 401);
        self.which = if c < 0.4 { 0 } else if c < 0.7 { 1 } else { 2 };
        if self.rooms[self.which].is_empty() {
            self.rooms[self.which] = room(&dress(self.which), self.small);
        }
        if self.which == 2 && !self.small && self.plants.is_empty() {
            let at = [(0.45, 3.5), (1.35, 2.9), (2.30, 3.6), (3.00, 2.8), (3.75, 3.4), (4.50, 2.9), (5.25, 3.6), (5.95, 2.8)];
            self.plants = at.into_iter().enumerate().flat_map(|(i, (a, z))| plant(i as u32, a, z)).collect();
        }
        // All of it now, and not as its shot begins.
        let night = usize::from(self.which == 1);
        if self.hulls[self.which].is_empty() {
            self.hulls[self.which] = hull(&dress(self.which), &self.rooms[self.which]);
        }
        self.earth[night].get_or_insert_with(|| earth(night == 1));
        self.below[night].get_or_insert_with(|| below(night == 1));
        (self.written, self.cuts, self.began) = (None, Cuts::new(&ENDS), false);
    }

    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, go: &Go) -> f32 {
        let (cue, at, small) = (go.cue, go.at, s.small());
        let (t, b) = (go.clock(), go.beats());
        let (d, night) = (dress(self.which), self.which == 1);
        if self.written.is_none() && !small {
            self.written = Some(write(go, &d));
        }
        let per = if go.beat > 0.74 { 0.5 } else if go.beat < 0.36 { 2.0 } else { 1.0 };
        let count = (go.beat * per).clamp(0.2, 1.2);
        if self.began && !(-0.5..2.0).contains(&(at - self.seen)) {
            // It's jumped: what's on is what would have been by now, and they're running, if there's anything to run to.
            let shot = ENDS.iter().filter(|e| at >= **e).count().min(ENDS.len() - 1);
            self.began_at = shot.checked_sub(1).map_or(0.0, |n| ENDS[n]);
            self.cuts = Cuts { shot, began: self.began_at, ..Cuts::new(&ENDS) };
            self.from = b - (at - self.began_at) / count * per;
            self.land = b;
            self.loose = Loose::default();
        }
        self.seen = at;
        if self.began && b < self.from {
            // The beats have begun again from nothing.
            self.from = b - (at - self.began_at).max(0.0) / count * per;
        }
        if !self.began {
            (self.began, self.from, self.began_at) = (true, b, at);
            let bar = if per < 1.0 { 2.0 } else { 4.0 };
            self.land = ((b + 2.6 * per) / bar).ceil() * bar;
            self.loose = Loose { off: Some((at - 99.0, b)), on: None, shift: 0.0, last: false };
        }
        if self.cuts.goes(cue.beat, at, if per < 1.0 { 2 } else { 4 }) {
            (self.from, self.began_at) = (b.floor(), at);
        }
        let g = Now { go, shot: self.cuts.shot.min(ENDS.len() - 1), at, t, b, count, per, c: ((b - self.from) / per).max(0.0), k: self.cuts.along(at), each: if small { FEW } else { EACH } as f32, quiet: go.stopped.is_some() || (go.heat < 0.22 && cue.loud < 0.25), stuck: go.chance(412) < 0.25 };
        self.gravity(&g);
        let takes = self.flash.takes(cue.kick.max(cue.snap), at);
        let (kick, snap) = (cue.kick * takes, cue.snap * takes);
        let cam = self.camera(&g);
        if g.shot == OUTSIDE {
            let (x, y) = s.middle();
            let m = Map::shift(-x, -y).then(Map::scale(1.05 + 0.03 * g.k, 1.05 + 0.03 * g.k)).then(Map::shift(x + 8.0 - 12.0 * g.k, y));
            let wide = s.wide();
            // What the station's in front of needn't be painted.
            let seen = if small { 0.0 } else { wide * 0.5 };
            s.cut(&Path::rect(seen, 0.0, wide - seen, 480.0), self.earth[usize::from(night)].get_or_insert_with(|| earth(night)), [0.0, 0.0, wide, 480.0], &m, How::Over, 1.0);
        } else {
            s.ground([4, 5, 14]);
            sky(s, &cam, self.below[usize::from(night)].get_or_insert_with(|| below(night)), t);
            tank(s, &cam, cue.tank.unwrap_or(super::video::TANK_UNHEARD), cue.kick, t);
        }
        let mut crowd = Crowd::new(&cam, small);
        self.runners(&mut crowd, &g);
        self.band(&mut crowd, &g, &d);
        if g.shot == OUTSIDE {
            self.walker(&mut crowd, &g);
        }
        if go.over && g.shot > OUTSIDE {
            teller(&mut crowd, &g);
        }
        let mut moving = std::mem::take(&mut crowd.out);
        if self.which == 2 && !matches!(g.shot, STAR | HURDLE | OUTSIDE) {
            moving.extend_from_slice(&self.plants);
        }
        let mut strips = Vec::new();
        // When they shove off together, or land, they're all full length, for as long as it takes to see it.
        let landed = 1.0 - span(self.loose.hold(1, &g).landed, 0.0, 0.5);
        let burst = if g.shot == IRIS && self.loose.off.is_none() { span(g.c, 1.9, 0.1) * (1.0 - span(g.c, 2.0, 0.9)) } else { landed };
        // And while Dennis is on his way, the room holds its breath.
        let hush = if g.shot == IRIS && self.loose.off.is_none() { smooth(span(g.c, 3.7, 0.5)) * (1.0 - smooth(span(g.c, 4.0 + HIS, 0.4))) } else { 0.0 };
        let mut lamps = vec![
            lamp([0.0, 0.0, FAR_END - 0.3], [0.0, 0.0, 0.0], [255, 186, 60], match g.shot { TANK => 0.62 + 0.45 * kick, HURDLE => 0.7 + 0.5 * kick, _ => (1.5 + 1.2 * kick) * (1.0 - 0.6 * hush) }, 86.0, 17.0),
            // Its light on the end it's in.
            lamp([0.0, 0.0, 8.2], [0.0, 0.0, FAR_END], [255, 170, 50], if g.shot == HURDLE { 0.15 } else { 0.55 } + 0.5 * kick * (1.0 - hush), 70.0, 6.0),
        ];
        let (eye, _, _, ahead, _) = cam.basis();
        // There's somebody near enough to be lit by it: Dennis, or whoever says that it's over.
        let near = !small && (g.shot == STAR || (go.over && g.shot > OUTSIDE));
        lamps.push(lamp(sub(add(eye, [0.0, 0.8, 0.0]), mul(ahead, 0.8)), add(eye, mul(ahead, 6.0)), [232, 244, 255], if near { 0.42 } else if small && !matches!(g.shot, TANK | OUTSIDE) { 2.2 } else if g.shot == HURDLE { 0.10 } else { 0.30 } + if near || g.shot == HURDLE { 0.2 } else { 0.5 } * snap, 60.0, if near { 5.0 } else { 16.0 }));
        // In the dark it's their hats that light it, and you see the light go by.
        let mut hats = std::mem::take(&mut crowd.hats);
        if !camera.on_card() {
            // What the processor has time for's the tank, and enough to see whoever's this side of it by.
            hats.clear();
            lamps.swap_remove(1);
        }
        let beams = hats.len().min(12);
        if beams > 0 {
            lamps.splice(0..0, hats);
        }
        // Whoever's the last of them running, at the end, has a light on him.
        if self.loose.last {
            let him = self.stand(0, &g, small).middle(1.0);
            lamps.push(lamp(mul(him, 0.1), him, [226, 240, 255], 0.75 * smooth(span(g.c, 2.0, 1.5)), 17.0, 7.0));
        }
        if g.shot == TANK {
            // Behind the band, for their edges.
            lamps.push(lamp([-2.4, 1.6, 6.4], [-1.2, 0.3, 8.4], [150, 220, 255], 2.4, 60.0, 5.0));
            lamps.push(lamp([2.4, -0.4, 6.6], [0.9, -0.5, 8.8], [255, 120, 150], 1.6, 60.0, 5.0));
        }
        for i in 0..8 {
            let much = cue.bands[(i * 2 + 2).min(cue.bands.len() - 1)].max(burst) * (1.0 - 0.75 * hush);
            let long = 1.0 + 11.0 * much;
            let (z0, z1) = ((FAR_END - long).max(NEAR_END), FAR_END - 0.75);
            let a = i as f32 * TAU / 8.0;
            strips.push((a, z0, z1, d.strips[i], much));
            if self.which == 2 {
                // Beside Dennis, those this side of the track would go by right in front of the lens.
                moving.extend(bulbs(a, z0, if g.shot == STAR { TRACK.0 } else { NEAR_END }, d.strips[i], eye));
            } else {
                moving.extend(strip(a, z0, z1, lit(d.strips[i], 0.25)));
            }
            // As lamps they're no brighter all together than they are one at a time: there's a face right beside each.
            lamps.push(lamp(cyl(a, R - 0.1, lerp(z0, z1, 0.4)), cyl(a, 0.0, lerp(z0, z1, 0.4)), d.strips[i], 0.9 * much * (1.0 - 0.6 * burst), 80.0, 5.0));
        }
        if !camera.on_card() {
            lamps.truncate(2);
        }
        let outside = g.shot == OUTSIDE;
        let shot = Shot {
            cam,
            fixed: if outside { &self.hulls[self.which] } else { &self.rooms[self.which] },
            moving,
            mice: Vec::new(),
            around: if outside { if night { [[0.14, 0.24, 0.34]; 6] } else { [[0.20, 0.25, 0.36]; 6] } } else { d.around },
            sun: outside.then_some((live::unit(beside([0.75, 0.35, -0.55])), if night { 0.22 } else { 1.0 })),
            front: [0.0; 3],
            floor: None,
            shadow: None,
            beams,
            lamps,
            haze: if beams > 0 { 3.0 } else { 0.0 },
            fog: None,
            screens: [self.written.as_ref(), None],
            dots: crumbs(t, small),
        };
        camera.film(s, &shot);
        camera.heads = std::mem::take(&mut crowd.heads);
        camera.heads.sort_by(|a, b| b.1.total_cmp(&a.1));
        camera.heads.truncate(6);
        if outside {
            self.vacuum(s, &cam, &g);
        } else {
            let last = 2 * EACH as u32;
            let rays = if small { (0.0, 0.0) } else { (self.angle(last, &g), self.loose.hold(last, &g).on) };
            shine(s, &cam, &strips, &crowd.shapes, rays, kick, cue.loud);
        }
        s.develop();
        s.corners(0.30);
        if go.over && g.shot > OUTSIDE && g.c > 3.4 && !small {
            let text = t::ITS_OVER.t();
            let w = word(cast_for(text, &LOUD), text, 0.02);
            let x = s.middle().0;
            for (dx, dy) in [(-3.0, 0.0), (3.0, 0.0), (0.0, -3.0), (0.0, 3.0), (-2.0, -2.0), (2.0, 2.0), (-2.0, 2.0), (2.0, -2.0)] {
                s.say(&w, (x + dx, 402.0 + dy), 52.0, Set::Middle, INK);
            }
            s.say(&w, (x, 402.0), 52.0, Set::Middle, WHITE);
        }
        if g.shot == IRIS && at > 10.1 { smooth(span(g.c, 1.0, 0.6)) } else { 0.0 }
    }
}

impl Wheel {
    /// Whether anything's holding them to the wall. It's their running, and they run for the song.
    fn gravity(&mut self, g: &Now) {
        let l = &mut self.loose;
        // What was before the video began again, or a jump back in it, is nothing to go by.
        if l.off.is_some_and(|(off, _)| off > g.at + 0.5) || l.on.is_some_and(|on| on > g.at + 0.5) {
            *l = Loose { shift: l.shift, ..Loose::default() };
        }
        let last = g.shot > OUTSIDE && g.c >= 2.0;
        match (l.off, l.on) {
            (None, _) if g.quiet || last => *l = Loose { off: Some((g.at, g.b - l.shift)), on: None, shift: l.shift, last },
            (Some((_, off_b)), None) if !g.quiet && !last => {
                // In the first shot it's the bar they wait for.
                if g.shot > CLOCK || g.b >= self.land - g.per {
                    l.on = Some(g.at);
                    // They'll be there in a count.
                    l.shift = (g.b + g.per - off_b - LINGER * g.per).round();
                }
            }
            (Some(_), Some(on)) if g.at > on + 2.2 * g.count => *l = Loose { shift: l.shift, ..Loose::default() },
            _ => {}
        }
    }

    fn camera(&self, g: &Now) -> Cam {
        let k = g.k;
        if self.small && !matches!(g.shot, TANK | OUTSIDE) {
            // The whole of it, from the same place each time: it's a clock, on a set.
            return looks([0.0, 0.0, 1.10], [0.0, 0.0, 20.0], 56.0).rolled(0.24 * (g.t * 0.35).sin());
        }
        // The whole room comes a little nearer on a kick.
        let punch = 1.3 * g.go.cue.kick * g.go.cue.kick;
        match g.shot {
            CLOCK => looks([0.0, 0.0, lerp(-1.2, 0.2, smooth(k))], [0.0, 0.0, 20.0], 56.0 - punch).rolled(lerp(-0.26, 0.26, k)),
            STAR => {
                // It goes round with him: he's the right way up, and it's the station that turns.
                let a = self.angle(0, g);
                let on = |t: f32, up: f32, z: f32| { let (s, c) = a.sin_cos(); [t * c + (R - up) * s, t * s - (R - up) * c, z] };
                // And off the wall with him, if he's off it.
                let him = sub(self.stand(0, g, self.small).middle(1.0), Stand::on_wall(a, LANES[0], 1.0).middle(1.0));
                let eye = add(him, on(lerp(1.45, 1.10, k), lerp(0.62, 0.80, k), 3.25));
                let (s, c) = a.sin_cos();
                Cam::up(eye, add(him, on(lerp(0.30, 0.22, k), 0.86, 5.0)), [-s, c, 0.0], 62.0, 640, 480)
            }
            HURDLE => {
                let a = 0.95f32;
                Cam::up(cyl(0.0, R - 0.36, 7.0), cyl(a, R - 0.75, 7.05), [-0.25, 1.0, 0.0], 72.0, 640, 480)
            }
            IRIS => looks([0.0, 0.0, lerp(2.0, 1.75, k)], [0.0, 0.0, 20.0], 64.0 - punch).rolled(lerp(0.10, -0.12, k)),
            TANK => looks([0.35 * (k * 2.2 - 1.1), 0.12, 10.45], [0.0, 0.0, 2.0], 70.0).rolled(0.06 * (k - 0.5)),
            OUTSIDE => {
                // Off the side of it, looking along where it curves away.
                let a = 0.50f32;
                let eye = beside([HULL + 2.3 - 0.2 * k, 0.0, 4.5]);
                Cam::up(eye, add(eye, beside([-a.cos(), -a.sin(), 0.10])), beside([0.16, 0.0, 1.0]), if self.small { 50.0 } else { 58.0 }, 640, 480)
            }
            _ => looks([0.0, 0.0, lerp(0.35, -1.25, smooth(k))], [0.0, 0.0, 20.0], 56.0 - punch).rolled(lerp(0.20, -0.30, k)),
        }
    }

    /// Where number `n` is, on the wall or off it.
    fn stand(&self, n: u32, g: &Now, small: bool) -> Stand {
        let (lane, z, way, from, pace) = lane_of(small, n);
        let hold = self.loose.hold(n, g);
        let stand = Stand::on_wall(self.angle(n, g), z, way);
        if n == 0 && g.afloat() < 1.0 {
            // Out in the middle, and nothing in reach. He comes to the wall in the end, as everybody else is leaving it.
            let k = smooth(g.afloat());
            let turn = Turn::about([0.0, 1.0, 0.0], -1.2).then(Turn::about([0.0, 0.0, 1.0], 0.9 + 0.30 * g.t));
            let mid = [0.10 * (g.t * 0.5).sin(), 0.10 * (g.t * 0.37).cos(), z];
            return Stand::about(pms_draw::solid::lerp(mid, stand.middle(1.0), k), turn.toward(stand.turn, k), 1.0);
        }
        if hold.on >= 1.0 {
            return stand;
        }
        let left = from + way * self.loose.left(g) * pace;
        // Whoever's behind Dennis hangs back a little when it's him we're looking at.
        let left = if g.shot == STAR && n as usize == EACH - 1 { left - 0.7 * pace } else { left };
        let mut free = floats(n, lane, small, left, g.t);
        if n == 0 && g.shot == STAR {
            // It's his shot, so we see his face.
            free.turn = free.turn.toward(stand.turn, 0.8);
        }
        if self.loose.last && lane == 0 && !small {
            free = aside(n, left, g.t, free);
        }
        let since = g.at - self.began_at;
        if g.shot == IRIS {
            // They've time to do it properly, with nobody counting: a flower, heads in, that shuts and opens.
            let much = smooth(span(since, 0.3, 1.8));
            let (shut, open) = ([1.05, 1.45, 1.85][lane.min(2)], [1.62, 1.90, 2.20][lane.min(2)]);
            let turned = left + 0.16 * since * way;
            let ring = Stand::about(cyl(turned, lerp(shut, open, 0.5 + 0.5 * (since * 1.55).cos()), z), Turn::about([0.0, 0.0, 1.0], turned), 1.0);
            free = Stand::about(pms_draw::solid::lerp(free.middle(1.0), ring.middle(1.0), much), free.turn.toward(ring.turn, much), 1.0);
        }
        Stand::about(pms_draw::solid::lerp(free.middle(1.0), stand.middle(1.0), hold.on), free.turn.toward(stand.turn, smooth(hold.on * 1.15)), 1.0)
    }

    /// How far round number `n` has got.
    fn angle(&self, n: u32, g: &Now) -> f32 {
        let (_, _, way, from, pace) = lane_of(self.small, n);
        from + way * self.loose.hold(n, g).b * pace
    }

    /// All thirty-six, wherever they've got to.
    fn runners(&self, crowd: &mut Crowd, g: &Now) {
        let (eye, ..) = crowd.cam.basis();
        let small = crowd.small;
        for n in 0..if small { FEW } else { 3 * EACH } as u32 {
            let (lane, ..) = lane_of(small, n);
            let i = n as usize % g.each as usize;
            if g.shot == STAR && n == 1 && !small {
                // It'd be in front of him.
                continue;
            }
            let mut q = rest([0.0; 3], 0.0);
            let hold = self.loose.hold(n, g);
            // Dennis is out of step, and nobody else is.
            let feet = if n == 0 { g.b + 0.27 } else { g.b };
            let mut look = (eye, 0.85);
            let stand = if g.shot == IRIS && hold.on > 0.99 {
                let (stand, to) = leaps(&mut q, n, small, g, feet, self.from);
                if let Some(to) = to {
                    look = (to, 1.0);
                }
                stand
            } else {
                runs(&mut q, feet);
                if g.shot == HURDLE && lane == 1 {
                    // There's a lens in this lane.
                    let near = (self.angle(n, g) + PI).rem_euclid(TAU) - PI;
                    hurdle(&mut q, near / 0.62, 0.62 * smooth(hold.on));
                }
                if hold.landed < 0.6 {
                    q.squash *= 1.0 - 0.30 * (-hold.landed * 11.0).exp();
                }
                if hold.on < 1.0 || hold.run < 1.0 {
                    let mut loose = rest([0.0; 3], 0.0);
                    adrift(&mut loose, n, g.t, g.b);
                    q = between(&q, &loose, 1.0 - hold.run);
                    if self.loose.on.is_some() && hold.on > 0.4 {
                        // Feet first.
                        q.legs = q.legs.map(|_| Leg { swing: 0.5, splay: 0.12, knee: 0.35, tap: -0.2 });
                    }
                }
                if n == 0 && g.afloat() < 0.9 {
                    q = rest([0.0; 3], 0.0);
                    swims(&mut q, g);
                }
                let mut stand = self.stand(n, g, small);
                if n > 0 && hold.on < 1.0 {
                    // Not in the lens's way.
                    let mid = stand.middle(1.0);
                    let off = sub(mid, eye);
                    let far = dot(off, off).sqrt();
                    let push = (1.7 - far).max(0.0) * (1.0 - hold.on) / far.max(0.1);
                    stand.feet = add(stand.feet, mul(off, push));
                }
                stand
            };
            if g.shot == STAR && n == 0 {
                look.1 = 0.80;
            }
            looks_at(&mut q, &stand, look.0, look.1);
            q.scale = if small { 1.22 } else { 1.0 };
            let mut props = Vec::new();
            match self.which {
                1 if n > 0 => {
                    props.push(Prop::HardHat);
                    // Every third of them has a lamp that's worth the name, and it's well up out of their eyes: across the room and past the
                    // tank, so that each ring of them has a wheel of light in it, one going round each way.
                    if i % 3 == 1 && lane < 2 && g.shot != OUTSIDE {
                        let way = stand.turn.of([0.0, 0.76, -0.65]);
                        let at = add(stand.feet, stand.turn.of(turn_by(&q, [0.0, 0.98 + q.hop, -0.20])));
                        // One that's right by the lens would be all there was to see, and so would one that shone straight into it.
                        let (_, _, _, ahead, _) = crowd.cam.basis();
                        let to_us = sub(eye, at);
                        let past = cross(to_us, live::unit(way));
                        let into = if dot(to_us, way) > 0.0 { span(dot(past, past).sqrt(), 0.5, 0.9) } else { 1.0 };
                        let much = span(-dot(to_us, ahead), 0.8, 2.0) * into * lerp(0.35, 1.0, hold.on);
                        crowd.hats.push(lamp(at, add(at, way), [255, 226, 160], 0.95 * much, 3.3, 5.0));
                    }
                }
                2 if n % 2 == 1 => props.push(Prop::BowTie),
                _ => {}
            }
            if n == 0 {
                props.push(Prop::Sweatband(BAND));
            } else {
                crowd.wear = Wear::Shirt(shirt(self.which, i, g.each));
            }
            crowd.put(Mouse { pose: q, fur: fur(n), detail: Detail::Hero, props }, &stand);
            crowd.wear = Wear::Nothing;
        }
    }

    /// The band, who don't run. They're about the tank, each its own way up; and for the shot from in front of it, they come to us.
    fn band(&self, crowd: &mut Crowd, g: &Now, d: &Dress) {
        let (cue, near) = (g.go.cue, g.shot == TANK);
        if !(near || (g.shot == STAR && !self.small)) {
            return;
        }
        // One of them in the ring they are round the tank, `a` of the way round and turned `lean` from upright there; or where it is for us.
        let place = |a: f32, r: f32, lean: f32, close: V3, roll: f32, scale: f32| {
            if near {
                Stand::about(close, Turn::about([0.0, 1.0, 0.0], PI).then(Turn::about([0.0, 0.0, 1.0], roll)), scale)
            } else {
                let a = a + 0.10 * g.t;
                Stand::about(cyl(a, r, 9.75), Turn::about([0.0, 0.0, 1.0], a + lean), scale)
            }
        };
        let quiet = self.loose.off.is_some() && self.loose.on.is_none();
        let bob = (g.b * TAU).cos();
        let half = |b: f32| b.rem_euclid(1.0);
        // The singer, and as much cable as there is room for.
        let sway = 0.16 * (g.b * PI / 4.0).sin();
        // He's all there is to see, and then he's drifted over far enough to see the rest by.
        let back = smooth(span(g.k, 0.22, 0.60));
        let at = place(3.6, 1.95, 0.5 + sway, [lerp(-0.34, if self.small { 0.20 } else { 0.44 }, back) + 0.05 * sway, lerp(-0.24, -0.40, back), lerp(9.80, 9.64, back)], lerp(0.10, -0.12, back) + 0.6 * sway, 1.0);
        let mut q = rest([0.0; 3], 0.0);
        adrift(&mut q, 901, g.t, g.b);
        let voice = (cue.bands[8].max(cue.bands[10]) * 1.5 - 0.25).clamp(0.0, 1.0);
        q.jaw = voice * (0.65 + 0.35 * (g.t * 11.0).sin());
        q.nod = -0.12 + 0.07 * bob - 0.12 * voice;
        q.tilt = 0.10 * (g.b * PI / 2.0).sin();
        q.ears = 0.55 + 0.35 * bob;
        paws::arms_of(&mut q, [if ((g.b / 4.0) as i64) % 2 == 0 { paw([0.52, 0.80, -0.16], [0.2, -1.0, 0.3], OPEN) } else { paw([0.44, 0.60, -0.26], [0.3, -1.0, 0.3], OPEN) }, paws::MIC]);
        let hand = |q: &Squeak, side: usize| add([if side == 0 { 0.22 } else { -0.22 }, 0.60, 0.0], q.arms[side].0);
        let from = hand(&q, 1);
        let cable: Vec<V3> = (0..=12).map(|i| {
            let k = i as f32 / 12.0;
            add(from, [-0.55 * k + 0.24 * (k * 5.0 + g.t * 0.8).sin() * k, -0.10 - 1.0 * k + 0.35 * k * k, 0.10 * k + 0.30 * (k * 4.0 + g.t * 0.6).cos() * k])
        }).collect();
        let line: Mesh = cable.windows(2).flat_map(|w| rod(w[0], w[1], 0.011, color(d.rail))).collect();
        crowd.thing(&line, &at, 1.0);
        let nod = q.nod;
        looks_at(&mut q, &at, crowd.cam.basis().0, if near { 0.8 } else { 0.0 });
        q.nod += 0.6 * nod;
        crowd.put(Mouse { pose: q, fur: [172, 162, 156], detail: Detail::Face, props: vec![Prop::Mic, Prop::Lids((34.0 + 22.0 * voice) as u8), Prop::Cheeks((20.0 + 40.0 * voice) as u8)] }, &at);
        if self.small {
            // There's room for one.
            return;
        }
        // Walt, on bass. Only his hands move; it's the rest of the room that goes round.
        let at = place(1.35, 2.0, 0.2 + PI / 4.0 * g.b, [-1.22, 0.34, 7.75], lerp(-1.9, 0.6, g.k), 1.45 * if near { 1.0 } else { 0.8 });
        let mut q = rest([0.0; 3], 0.0);
        q.scale = 1.45 * if near { 1.0 } else { 0.8 };
        q.blink = if (g.t * 0.23).fract() < 0.03 { 1.0 } else { 0.0 };
        let pluck = if half(g.b) < 0.5 { paws::PLUCK_A } else { paws::PLUCK_B };
        paws::arms_of(&mut q, [paws::NECK.up([0.0, -0.12 * chance(g.b as u32, 431), 0.0]), if quiet { paws::PLUCK_A } else { pluck }]);
        crowd.put(Mouse { pose: q, fur: [58, 54, 60], detail: Detail::Hero, props: vec![Prop::Bass] }, &at);
        // Dot, on drums, on a crate that's going wherever she is. When the song stops her sticks go up, and stay there.
        let at = place(5.5, 2.0, -0.3, [1.12, 0.26, 8.40], 2.70 + 0.35 * g.k, 0.72);
        let mut q = rest([0.0; 3], 0.0);
        q.scale = 0.72;
        q.ears = 0.7 + 0.3 * bob;
        q.nod = 0.05 - 0.12 * bob;
        let lift = |u: f32| 4.0 * u * (1.0 - u);
        if quiet {
            let since = self.loose.off.map_or(0.0, |(off, _)| g.at - off);
            let shake = 0.012 * span(since, 4.0 * g.count, 1.0) * (g.t * 47.0).sin();
            let up = smooth(span(since, 0.0, 0.25));
            let hold = |x: f32| paw([0.34 + x, 0.62 + 0.34 * up, -0.10], [1.0, 0.0, 0.0], FIST);
            paws::arms_of(&mut q, [hold(shake), hold(-shake)]);
        } else {
            let snare = if cue.beat % 2 == 0 { half(g.b) } else { 0.0 };
            paws::arms_of(&mut q, [paw([0.24, 0.50 + 0.26 * lift(snare), -0.26], [1.0, -0.4, 0.2], FIST), paw([0.26, 0.58 + 0.12 * lift(half(g.b * 2.0)), -0.28], [1.0, -0.4, 0.2], FIST)]);
        }
        let mut sticks = Mesh::new();
        for side in 0..2 {
            let p = mul(hand(&q, side), 0.72);
            let way = if quiet { [0.0, 1.0, -0.2] } else { [if side == 0 { -0.35 } else { 0.10 }, 0.10, -1.0] };
            sticks.extend(rod(sub(p, mul(way, 0.06)), add(p, mul(way, 0.27)), 0.010, color([226, 186, 124])));
        }
        crowd.thing(&sticks, &at, 1.0);
        crowd.thing(&kit(d, g.go.mark.paper, cue.kick, cue.snap), &at, 1.0);
        crowd.put(Mouse { pose: q, fur: [242, 240, 236], detail: Detail::Hero, props: Vec::new() }, &at);
    }
}

/// Whoever tells you that it's over: he comes up past the lens wrong way up, comes round, and is very fond of you.
fn teller(crowd: &mut Crowd, g: &Now) {
    let (eye, right, up, ahead, _) = crowd.cam.basis();
    let come = smooth(span(g.c, 0.6, 2.2));
    let bob = 0.012 * (g.t * 2.1).sin();
    let mid = add(eye, add(mul(ahead, lerp(1.08, 1.02, come)), add(mul(right, lerp(0.55, 0.0, come)), mul(up, lerp(-1.75, -0.34, come) + bob))));
    let turn = Turn::with(right, up, ahead);
    let at = Stand::about(mid, Turn::about([0.0, 0.0, 1.0], lerp(2.9, 0.04, come)).then(turn), 1.0);
    let mut q = rest([0.0; 3], 0.0);
    adrift(&mut q, 903, g.t, g.b);
    let told = smooth(span(g.c, 3.2, 0.5));
    q.nod = told * (0.08 + 0.07 * (PI * span(g.c, 3.4, 1.2)).sin());
    q.tilt = 0.10 * told;
    q.ears = lerp(0.2, 0.8, told);
    q.blink = if (g.c - 5.1).abs() < 0.14 { 1.0 } else { 0.0 };
    crowd.put(Mouse { pose: q, fur: [172, 162, 156], detail: Detail::Face, props: vec![Prop::Smile, Prop::Lids(40), Prop::Cheeks((80.0 * told) as u8)] }, &at);
}

/// Where the one outside is, and how much he's holding on: he lets go of the rail once.
fn outside_at(g: &Now) -> (Stand, f32) {
    let held = 1.0 - smooth(span(g.c, 1.55, 0.25)) + smooth(span(g.c, 2.85, 0.2));
    let off = 1.0 - held;
    let to_us = live::unit(beside([0.725, 0.688, 0.0]));
    let turn = Turn::with(cross([0.0, 0.0, 1.0], mul(to_us, -1.0)), [0.0, 0.0, 1.0], mul(to_us, -1.0));
    let turn = Turn::about([0.0, 0.0, 1.0], 0.10 + 0.05 * off).then(turn);
    let mid = add(beside([HULL + 2.3 - 0.725 * 3.05, -0.688 * 3.05, 4.86]), add(mul(to_us, 0.08 * off), beside([0.03 * off, -0.05 * off, 0.03 * (g.b * TAU).cos() * held])));
    (Stand::about(mid, turn, SUIT), held)
}

/// How big he is in it.
const SUIT: f32 = 1.12;

impl Wheel {
    /// Somebody outside, in a suit, with a hand on the rail. There's nothing out there to hear by but the rail.
    fn walker(&self, crowd: &mut Crowd, g: &Now) {
        let (at, held) = outside_at(g);
        let bob = (g.b * TAU).cos();
        let mut q = rest([0.0; 3], 0.0);
        q.scale = SUIT;
        q.nod = 0.02 + 0.26 * bob * held;
        q.squash = 1.0 - 0.035 * bob * held;
        q.tilt = -0.08 * held + 0.10 * (1.0 - held);
        q.yaw = 0.25 * held;
        q.ears = 0.4 + 0.5 * bob * held;
        q.legs = [Leg { swing: 0.15, splay: 0.25, knee: 0.5, tap: 0.3 }, Leg { swing: 0.45, splay: 0.22, knee: 0.9, tap: 0.3 }];
        let grip = paw([0.52, 0.66, -0.16], [0.2, -1.0, 0.2], FIST);
        let free = paw([0.50, 0.86, -0.20], [0.3, -1.0, 0.2], OPEN);
        paws::arms_of(&mut q, [paw([0.40, 0.44 + 0.04 * bob * held, -0.16], [0.6, -1.0, 0.2], OPEN), free.toward(grip, held)]);
        q.blink = if (1.0 - (g.c - 2.3).abs() / 0.16) > 0.0 { 1.0 } else { 0.0 };
        crowd.wear = Wear::Suit;
        crowd.put(Mouse { pose: q, fur: FUR, detail: Detail::Hero, props: Vec::new() }, &at);
        crowd.wear = Wear::Nothing;
        // What he breathes, on his back; the ring his helmet screws onto; and a stripe down each side.
        let mut pack = live::slab([-0.22, 0.24, 0.20], [0.22, 0.70, 0.40], color([216, 220, 224]));
        pack.extend(live::slab([-0.15, 0.34, 0.40], [0.15, 0.60, 0.43], color(DYES[1])));
        // Three lights on his chest.
        pack.extend(live::slab([-0.13, 0.36, -0.29], [0.13, 0.49, -0.22], color([60, 68, 84])));
        for (i, c) in [DYES[0], DYES[2], DYES[3]].into_iter().enumerate() {
            let x = 0.075 * (i as f32 - 1.0);
            pack.push(quad([[x - 0.025, 0.40, -0.295], [x + 0.025, 0.40, -0.295], [x + 0.025, 0.45, -0.295], [x - 0.025, 0.45, -0.295]], [0.0, 0.0, -1.0], color(lit(c, 0.25)).unlit()));
        }
        pack.extend(live::drum([0.0, 0.625, -0.01], 0.235, 0.05, 14, color([176, 184, 190]), color([90, 96, 104])));
        crowd.thing(&pack, &at, SUIT);
    }

    /// What there is to see out there besides: the light in the windows, and his helmet, which is a ball of glass.
    fn vacuum(&self, s: &mut Stage, cam: &Cam, g: &Now) {
        let cam = cam.sized(s.w, s.h);
        let cue = g.go.cue;
        for f in (1..FLATS).step_by(3) {
            let a = (f as f32 + 0.5) * TAU / FLATS as f32;
            if let Some((p, m)) = live::onto(&cam, s, cyl(a, HULL, 4.64)).filter(|_| dot(sub(cam.basis().0, cyl(a, HULL, 4.64)), cyl(a, 1.0, 0.0)) > 0.0) {
                s.glow.spot(p, m * 1.1, light([255, 150, 40], if s.small() { 1.1 } else { 0.25 } + 0.55 * cue.kick));
            }
        }
        let (at, _) = outside_at(g);
        let Some((p, m)) = live::onto(&cam, s, add(at.feet, at.turn.of(mul([0.0, 0.86, -0.04], SUIT)))) else { return };
        let r = 0.345 * SUIT * m;
        let ball = Path::circle(p, r);
        s.fill(&ball, &Map::ID, Paint::Round((p.0 - r * 0.2, p.1 - r * 0.2), r * 1.2, &[(0.0, [0, 0, 0]), (0.62, [10, 18, 34]), (0.86, [60, 104, 150]), (1.0, [150, 200, 236])]).how(How::Add));
        s.fill(&Path::ring(p, r, 2.2, 0.0, TAU), &Map::ID, Paint::Flat([220, 240, 255]).much(0.75));
        // The Sun on one side of it, and Earth on the other.
        s.fill(&Path::ring((p.0, p.1), r * 0.84, r * 0.085, -2.75, -1.75), &Map::ID, Paint::Flat([255, 255, 255]).much(0.85));
        s.fill(&Path::ring((p.0, p.1), r * 0.84, r * 0.06, -1.60, -1.45), &Map::ID, Paint::Flat([255, 255, 255]).much(0.7));
        s.fill(&Path::ring((p.0, p.1), r * 0.88, r * 0.07, 0.35, 1.7), &Map::ID, Paint::Flat([90, 170, 250]).much(0.45));
        s.glint((p.0 - r * 0.55, p.1 - r * 0.62), 26.0 + 10.0 * cue.snap, 4, 0.2, [0.9, 0.95, 1.0]);
    }
}

/// Earth from up here, the thin blue edge of it, and the stars there are: all of it once, at half the size. By night there are towns on it,
/// and an aurora along it.
fn earth(night: bool) -> Picture {
    let (at, r) = ((560.0f32, 690.0f32), 470.0f32);
    let sun = live::unit([-0.5, -0.75, 0.55]);
    Picture::new(320, 240, |x, y| {
        let (dx, dy) = ((x as f32 * 2.0 + 1.0 - at.0) / r, (y as f32 * 2.0 + 1.0 - at.1) / r);
        let far = (dx * dx + dy * dy).sqrt();
        if far >= 1.0 {
            // The air, and past it nothing.
            let air = (-(far - 1.0) * 26.0).exp();
            let star = chance((y * 320 + x) as u32, 471);
            let c = if star > 0.9968 { mix([90, 100, 130], [255, 250, 240], chance((y * 320 + x) as u32, 472)) } else { [5, 6, 15] };
            if night {
                // Curtains of it, hung on the edge.
                let a = dx.atan2(-dy);
                let fold = 0.5 + 0.5 * (a * 41.0 + 3.0 * (a * 13.0).sin()).sin();
                let tall = 0.035 + 0.075 * cloud(a * 900.0 + 300.0, 7.0, 120.0);
                let up = (far - 1.0) / tall;
                let much = (1.0 - up).clamp(0.0, 1.0).powi(2) * (0.35 + 0.65 * fold) * span(a, -0.75, 0.3);
                let c = mix(c, mix([77, 255, 176], [150, 90, 220], up.clamp(0.0, 1.0)), much * 0.85);
                return (mix(c, [70, 120, 190], ((-(far - 1.0) * 60.0).exp() * 0.8).min(1.0)), 1.0);
            }
            return (mix(c, [96, 176, 255], (air * 0.92).min(1.0)), 1.0);
        }
        let z = (1.0 - far * far).sqrt();
        let n = [dx, dy, z];
        // Flattened toward the edge, as a ball's is.
        let (u, v) = (dx.atan2(z + 0.25) * 330.0, dy.atan2(z + 0.25) * 330.0);
        let land = cloud(u + 60.0, v + 20.0, 520.0);
        let ground = if land > 0.60 { mix([112, 132, 78], [196, 164, 108], ((land - 0.60) * 6.0).min(1.0)) } else { mix([14, 62, 142], [34, 126, 190], (land * 1.5).min(1.0)) };
        if night {
            let town = chance((y * 320 + x) as u32, 474) + (land - 0.5) * 1.1 + (cloud(u * 4.0, v * 4.0, 220.0) - 0.5) * 0.7;
            let c = mix([5, 8, 26], [16, 24, 56], land);
            let c = if town > 1.02 { mix([170, 100, 40], [255, 206, 120], chance((y * 320 + x) as u32, 475)) } else { c };
            return (mix(c, [60, 120, 190], (1.0 - z).powi(4) * 0.8), 1.0);
        }
        let puff = cloud(u * 1.5 + v * 0.7, v * 2.2, 300.0) * 0.65 + cloud(u * 3.0, v * 3.6 + 50.0, 260.0) * 0.35;
        let c = mix(ground, [250, 252, 255], smooth((puff - 0.46) * 4.2));
        let day = (dot(n, sun) * 1.25 + 0.15).clamp(0.05, 1.15);
        let c = c.map(|v| (f32::from(v) * day).min(255.0) as u8);
        (mix(c, [150, 208, 255], (1.0 - z).powi(4) * 0.9), 1.0)
    })
}

/// Dot's drums, round where she stands on her crate: the bass drum in front, with the house's mark on it, a snare, a tom and a cymbal.
fn kit(d: &Dress, paper: Rgb, kick: f32, snap: f32) -> Mesh {
    let red = if d.track == INK { DYES[0] } else { d.strips[0] };
    let steel = color(lit(d.rim, 0.2));
    let mut out = live::slab([-0.26, -0.30, -0.24], [0.26, 0.0, 0.24], color([196, 150, 92]));
    for y in [-0.22f32, -0.10] {
        out.extend(live::slab([-0.268, y, -0.248], [0.268, y + 0.05, 0.248], color([160, 116, 66])));
    }
    // The bass drum lies on its side.
    const N: usize = 14;
    let (mid, r, z0, z1) = ([0.0f32, -0.02], 0.36, -0.74, -0.40);
    let ring = |r: f32, z: f32| (0..N).map(move |i| { let (s, c) = (i as f32 / N as f32 * TAU).sin_cos(); [mid[0] + r * s, mid[1] + r * c, z] }).collect::<Vec<V3>>();
    let (a, b, rim) = (ring(r, z0), ring(r, z1), ring(r * 1.05, z0 - 0.01));
    let push = -0.02 * kick;
    for i in 0..N {
        let j = (i + 1) % N;
        let m = mul(add(a[i], a[j]), 0.5);
        out.push(quad([a[i], a[j], b[j], b[i]], sub(m, [mid[0], mid[1], m[2]]), color(red)));
        out.push(quad([rim[i], rim[j], a[j], a[i]], [0.0, 0.0, -1.0], steel));
        out.push(quad([a[i], a[j], [mid[0], mid[1], z0 - push], [mid[0], mid[1], z0 - push]], [0.0, 0.0, -1.0], color(paper)));
    }
    let half = r * 0.68;
    let on = |x: f32, y: f32| [mid[0] + x * half, mid[1] + y * half, z0 - push - 0.006];
    // She's the wrong way up. It isn't.
    out.push(quad([on(1.0, 1.0), on(-1.0, 1.0), on(-1.0, -1.0), on(1.0, -1.0)], [0.0, 0.0, -1.0], color([255, 255, 255]).shows(0, SKIN.map(|v| v as u16), false)));
    for (at, r, tall) in [([0.24f32, 0.24, -0.34], 0.15, 0.10), ([0.52, 0.0, -0.16], 0.18, 0.26)] {
        out.extend(live::drum(at, r, tall, 10, color(red), color(CREAM)));
        out.extend(live::drum(add(at, [0.0, tall - 0.02, 0.0]), r * 1.05, 0.018, 10, steel, steel));
    }
    let tip = 0.10 * snap;
    let c = [-0.30f32, 0.46, -0.36];
    out.extend(rod([-0.30, -0.30, -0.36], c, 0.012, steel));
    for i in 0..10 {
        let p = |i: usize| { let (s, k) = (i as f32 / 10.0 * TAU).sin_cos(); add(c, [0.19 * s, 0.015 + tip * s, 0.19 * k]) };
        out.push(quad([p(i), p(i + 1), add(c, [0.0, 0.04, 0.0]), add(c, [0.0, 0.04, 0.0])], [0.0, 1.0, 0.0], color([236, 190, 84])));
        out.push(quad([p(i), p(i + 1), c, c], [0.0, -1.0, 0.0], color([196, 146, 60])));
    }
    out
}

/// How anybody crosses the room at the iris: where one is, `c` counts into the shot, and what it looks at. They stop, crouch, and shove off
/// together, straight across and past the middle, so that each ring of them shuts and opens; and then there's Dennis.
fn leaps(q: &mut Squeak, n: u32, small: bool, g: &Now, feet: f32, from: f32) -> (Stand, Option<V3>) {
    let dennis = n == 0;
    let round = |n: u32, b: f32| { let (_, _, way, at, pace) = lane_of(small, n); at + way * b * pace };
    let (_, z, way, ..) = lane_of(small, n);
    let (go, long, turn) = if dennis { (4.0, HIS, PI) } else { (2.0, 2.0, 2.32) };
    let stops = go - 0.55;
    let a = round(n, from + g.c.min(stops) * g.per);
    let ground = Stand::on_wall(a, z, way);
    // Where he is as he goes across, for everybody to watch.
    let him = |c: f32| {
        let (a, z) = (round(0, from + (4.0 - 0.55) * g.per), lane_of(small, 0).1);
        let (p, r) = (Stand::on_wall(a, z, 1.0).middle(1.0), Stand::on_wall(a + PI, z, 1.0).middle(1.0));
        pms_draw::solid::lerp(p, r, crosses(c - 4.0, g.stuck))
    };
    if g.c < stops {
        runs(q, feet);
        return (ground, None);
    }
    if g.c < go {
        let k = smooth(span(g.c, stops, 0.28));
        q.squash = lerp(1.0, 0.70, k);
        q.bend = 0.30 * k;
        q.legs = [Leg { swing: 0.5, splay: 0.25, knee: 1.0, tap: 0.0 }; 2];
        paws::arms_of(q, paws::both(paw([0.34, 0.30, 0.16], [0.8, -0.2, 1.0], FIST)));
        q.ears = -0.6;
        return (ground, None);
    }
    let c = g.c - go;
    if c < long || (dennis && g.stuck) {
        // Quick off the wall, and slowest where they're all nearest.
        let u = (c / long).min(if dennis && g.stuck { 0.5 } else { 1.0 });
        let x = if dennis { crosses(c, g.stuck) } else { u + 0.40 * (TAU * u).sin() / TAU };
        let to = Stand::on_wall(a + way * turn, z, way);
        let stand = Stand::about(pms_draw::solid::lerp(ground.middle(1.0), to.middle(1.0), x), Turn::about([0.0, 1.0, 0.0], -FRAC_PI_2 * way).then(Turn::about([0.0, 0.0, 1.0], a + way * turn * smooth(x))), 1.0);
        let off = 1.0 - span(u, 0.0, 0.25);
        let in_ = span(u, 0.72, 0.28);
        q.squash = 1.0 + 0.24 * off - 0.02;
        q.legs = [Leg { swing: lerp(-0.3, 0.6, in_), splay: 0.16, knee: lerp(0.15, 0.55, in_), tap: 0.5 - in_ }, Leg { swing: lerp(-0.1, 0.5, in_), splay: 0.16, knee: lerp(0.5, 0.45, in_), tap: 0.5 - in_ }];
        let up = paw([0.26, 0.96, -0.10], [1.0, 0.0, 0.0], OPEN);
        paws::arms_of(q, paws::both(up.toward(paw([0.50, 0.66, -0.06], [0.0, -1.0, 0.3], OPEN), in_)));
        q.ears = lerp(-0.9, 0.6, span(u, 0.1, 0.5));
        q.tail = 0.4 * (c * 5.0).sin();
        if dennis && in_ <= 0.0 && off <= 0.0 {
            swims(q, g);
        }
        return (stand, None);
    }
    let since = c - long;
    let hit = (-since * 5.0).exp();
    q.squash = 1.0 - 0.30 * hit + 0.05 * (since * 9.0).sin() * hit;
    q.bend = 0.08 + 0.2 * hit;
    q.legs = [Leg { swing: 0.2, splay: 0.14 + 0.2 * hit, knee: 0.3 + 0.5 * hit, tap: 0.0 }; 2];
    q.ears = 1.0 - 1.6 * hit;
    q.tail = 0.3 * (g.b * PI).sin();
    let stand = Stand::on_wall(a + way * turn, z, way);
    (stand, (!dennis).then(|| him(g.c)))
}

/// There's nothing to push on. He tries it anyway, a stroke to two counts.
fn swims(q: &mut Squeak, g: &Now) {
    let stroke = smooth((0.5 - 0.5 * (g.b * PI / g.per).cos()).clamp(0.0, 1.0));
    paws::arms_of(q, paws::both(paw([0.20, 0.88, -0.26], [1.0, -0.3, 0.0], OPEN).toward(paw([0.54, 0.56, 0.06], [0.0, -1.0, 0.3], OPEN), stroke)));
    q.legs = [Leg { swing: 0.3 - 0.7 * stroke, splay: 0.2 + 0.3 * (1.0 - stroke), knee: 1.1 * (1.0 - stroke) + 0.1, tap: 0.5 }; 2];
    q.squash = lerp(0.95, 1.07, stroke);
}

/// How many counts Dennis takes to cross, and how far he's got: he loses his way on in the middle of it.
const HIS: f32 = 3.5;

fn crosses(c: f32, stuck: bool) -> f32 {
    let u = (c / HIS).clamp(0.0, if stuck { 0.5 } else { 1.0 });
    u + 0.78 * (TAU * u).sin() / TAU
}

/// Over whatever's in the way: `x` is how far off it is, 1 a stride before it and -1 one after; `high`, how high.
fn hurdle(q: &mut Squeak, x: f32, high: f32) {
    let k = 1.0 - x * x;
    if k <= 0.0 {
        return;
    }
    q.hop = lerp(q.hop, high * k, smooth(k * 3.0));
    q.squash = lerp(q.squash, 1.08, k);
    q.legs = [Leg { swing: lerp(q.legs[0].swing, 1.25, k), splay: 0.10, knee: 0.15, tap: -0.3 }, Leg { swing: lerp(q.legs[1].swing, -1.05, k), splay: 0.10, knee: 0.5, tap: 0.6 }];
    q.ears = lerp(q.ears, -1.0, k);
}

/// Where one of them floats, when nothing's holding it: a lane's worth each, all over the tube but for its middle, and every way up.
fn floats(n: u32, lane: usize, small: bool, from: f32, t: f32) -> Stand {
    let c = |w: u32| chance(n, 420 + w);
    let w = |k: u32, times: f32| wiggle(n * 19 + 7 + k, t, times);
    let a = from + 0.45 * (c(1) - 0.5) * PACE + 0.10 * w(1, 0.12);
    let r = lerp([1.35, 1.50, 1.75][lane], [2.05, 2.10, 2.25][lane], c(2)) + 0.10 * w(2, 0.15) + if small { 0.35 } else { 0.0 };
    let z = [lerp(2.0, 4.4, c(3)), lerp(4.8, 6.8, c(3)), lerp(7.0, 8.9, c(3))][lane] + 0.15 * w(3, 0.13);
    let turn = Turn::about([0.0, 1.0, 0.0], TAU * c(4)).then(Turn::about([1.0, 0.0, 0.0], 1.4 * (c(5) - 0.5))).then(Turn::about([c(6) - 0.5, c(7) - 0.5, 0.9], TAU * c(8) + t * lerp(0.16, 0.45, c(9)) * if c(10) < 0.5 { 1.0 } else { -1.0 }));
    Stand::about(cyl(a, r, z), turn, 1.0)
}

/// What the one in place `i` of a lane runs in: the dyes in their order, so that each ring's a color wheel; the strips' two, that show in the
/// dark; or what was in the shops when the old module went up.
fn shirt(which: usize, i: usize, each: f32) -> Rgb {
    const KNITTED: [Rgb; 4] = [[232, 214, 168], [220, 112, 34], [122, 66, 36], [148, 156, 64]];
    match which {
        1 => [[255, 60, 146], [40, 214, 246]][i % 2],
        2 => KNITTED[i % 4],
        _ => look::dye(1.0 - i as f32 / each),
    }
}

/// Where one of the first lane's floats at the end instead, so that Dennis has the track to himself: out at the sides, near us, or in with
/// the rest round the tank, whichever's the shorter way.
fn aside(n: u32, from: f32, t: f32, was: Stand) -> Stand {
    let w = |k: u32, times: f32| wiggle(n * 23 + 5 + k, t, times);
    let side = from.sin();
    let mid = if side.abs() > 0.45 {
        // From the bottom of a side to the top of it, as they were.
        let a = side.signum() * lerp(0.85, 2.30, span(side.abs().atan2(from.cos()), 0.47, 2.20));
        cyl(a + 0.05 * w(1, 0.12), 2.02 + 0.06 * w(2, 0.15), 1.2 + 0.8 * chance(n, 434))
    } else {
        cyl(from, 1.55 + 0.10 * w(2, 0.15), 6.0 + 1.2 * chance(n, 434))
    };
    Stand::about(mid, was.turn, 1.0)
}

/// `k` of the way from one pose to another.
fn between(p: &Squeak, q: &Squeak, k: f32) -> Squeak {
    let f = |a: f32, b: f32| lerp(a, b, k);
    let v = |a: V3, b: V3| pms_draw::solid::lerp(a, b, k);
    let arm = |i: usize| (v(p.arms[i].0, q.arms[i].0), v(p.arms[i].1, q.arms[i].1));
    let leg = |i: usize| Leg { swing: f(p.legs[i].swing, q.legs[i].swing), splay: f(p.legs[i].splay, q.legs[i].splay), knee: f(p.legs[i].knee, q.legs[i].knee), tap: f(p.legs[i].tap, q.legs[i].tap) };
    Squeak {
        tip: f(p.tip, q.tip),
        hop: f(p.hop, q.hop),
        squash: f(p.squash, q.squash),
        bend: f(p.bend, q.bend),
        sway: f(p.sway, q.sway),
        twist: f(p.twist, q.twist),
        nod: f(p.nod, q.nod),
        yaw: f(p.yaw, q.yaw),
        tilt: f(p.tilt, q.tilt),
        ears: f(p.ears, q.ears),
        arms: [arm(0), arm(1)],
        grips: if k < 0.5 { p.grips } else { q.grips },
        legs: [leg(0), leg(1)],
        tail: f(p.tail, q.tail),
        ..*q
    }
}

/// A place on it, standing, as it leans.
fn turn_by(q: &Squeak, p: V3) -> V3 {
    turn(mul(p, q.scale), [q.tip, 0.0, q.list])
}

/// Its head turned to `to`, as far as a neck goes, `much` of the way.
fn looks_at(q: &mut Squeak, at: &Stand, to: V3, much: f32) {
    let head = add(at.feet, at.turn.of([0.0, 0.84 * q.scale + q.hop, 0.0]));
    let way = live::unit(at.turn.back(sub(to, head)));
    // What the body's leaning by, the head makes up for.
    let yaw = (-way[0]).atan2(-way[2]).clamp(-1.35, 1.35);
    let nod = (-way[1].clamp(-1.0, 1.0).asin()).clamp(-0.7, 0.6);
    q.yaw = lerp(q.yaw, yaw - q.twist, much);
    q.nod = lerp(q.nod, nod - q.tip * yaw.cos() - q.bend * yaw.cos(), much * 0.8);
}

/// What's come off somebody's sandwich: a few dozen lit crumbs, adrift.
fn crumbs(t: f32, small: bool) -> Vec<Dot> {
    (0..if small { 0 } else { 60u32 })
        .map(|i| {
            let c = |w: u32| chance(i, 440 + w);
            let a = TAU * c(1) + 0.05 * t * (c(2) - 0.5);
            Dot { at: cyl(a, R * (0.2 + 0.75 * c(3)), 0.3 + 8.0 * c(4) + 0.3 * (t * 0.2 + TAU * c(5)).sin()), r: 0.006 + 0.012 * c(6), c: mix([255, 206, 96], [255, 250, 232], c(7)) }
        })
        .collect()
}

// --- The room ---------------------------------------------------------------------------------------------------------------------------

/// A place `a` of the way round (from the bottom of the picture as the tank's seen, toward the right), `r` from the axis and `z` along it.
fn cyl(a: f32, r: f32, z: f32) -> V3 {
    let (s, c) = a.sin_cos();
    [r * s, -r * c, z]
}

/// A point of flat `f` of the wall: `x` of the way across it, `z` along the tube, and `up` off it.
fn on_flat(f: usize, x: f32, z: f32, up: f32) -> V3 {
    let each = TAU / FLATS as f32;
    let (a, b) = (cyl(f as f32 * each, R, 0.0), cyl((f + 1) as f32 * each, R, 0.0));
    let mid = (f as f32 + 0.5) * each;
    let p = pms_draw::solid::lerp(a, b, x);
    [p[0] - up * mid.sin(), p[1] + up * mid.cos(), z]
}

/// A piece of flat `f`, from `x0` to `x1` across and `z0` to `z1` along, `up` off it.
fn piece(f: usize, (x0, x1): (f32, f32), (z0, z1): (f32, f32), up: f32, mat: Mat) -> Face {
    let mid = on_flat(f, 0.5, 0.0, 0.0);
    quad([on_flat(f, x0, z0, up), on_flat(f, x1, z0, up), on_flat(f, x1, z1, up), on_flat(f, x0, z1, up)], [-mid[0], -mid[1], 0.0], mat)
}

fn room(d: &Dress, small: bool) -> Mesh {
    let mut out = Mesh::new();
    let rows: &[(f32, f32)] = &[(-1.4, -0.45), (-0.45, 0.5), (0.5, 1.45), (1.45, 2.4), (2.4, 3.3), (3.3, 4.2), (8.95, 9.75)];
    for f in 0..FLATS {
        for (j, z) in rows.iter().enumerate() {
            let c = |w: u32| chance((f * 31 + j) as u32, w);
            let wall = if small && j == 6 { d.track } else { lit(d.wall[(f + j) % 2], (c(1) - 0.5) * 0.10) };
            if small {
                out.push(piece(f, (0.0, 1.0), *z, 0.0, color(wall)));
                continue;
            }
            // A locker: its frame, a door a little proud of it with its edges cut back, and a handle.
            out.push(piece(f, (0.0, 1.0), *z, 0.0, color(d.trim)));
            let (x0, x1, z0, z1, cut, up) = (0.045, 0.955, z.0 + 0.04, z.1 - 0.04, 0.05, 0.045);
            let (low, high) = ([on_flat(f, x0, z0, 0.0), on_flat(f, x1, z0, 0.0), on_flat(f, x1, z1, 0.0), on_flat(f, x0, z1, 0.0)], [on_flat(f, x0 + cut, z0 + cut, up), on_flat(f, x1 - cut, z0 + cut, up), on_flat(f, x1 - cut, z1 - cut, up), on_flat(f, x0 + cut, z1 - cut, up)]);
            let mid = on_flat(f, 0.5, (z0 + z1) / 2.0, -0.4);
            for i in 0..4 {
                let n = (i + 1) % 4;
                let m = mul(add(add(low[i], low[n]), add(high[i], high[n])), 0.25);
                out.push(quad([low[i], low[n], high[n], high[i]], sub(m, mid), color(lit(wall, -0.06))));
            }
            out.push(piece(f, (x0 + cut, x1 - cut), (z0 + cut, z1 - cut), up, color(wall)));
            if d.quilt {
                // It's padded: in at the edges, and buttoned.
                out.pop();
                for (x0, x1) in [(x0 + cut, 0.5), (0.5, x1 - cut)] {
                    for (za, zb) in [(z0 + cut, (z0 + z1) / 2.0), ((z0 + z1) / 2.0, z1 - cut)] {
                        let top = on_flat(f, (x0 + x1) / 2.0, (za + zb) / 2.0, up + 0.09);
                        let p = [on_flat(f, x0, za, up), on_flat(f, x1, za, up), on_flat(f, x1, zb, up), on_flat(f, x0, zb, up)];
                        let under = on_flat(f, (x0 + x1) / 2.0, (za + zb) / 2.0, -0.05);
                        for i in 0..4 {
                            let (a, b) = (p[i], p[(i + 1) % 4]);
                            out.push(quad([a, b, top, top], sub(mul(add(add(a, b), top), 1.0 / 3.0), under), color(wall)));
                        }
                    }
                }
                out.push(piece(f, (0.47, 0.53), ((z0 + z1) / 2.0 - 0.025, (z0 + z1) / 2.0 + 0.025), up + 0.03, color(d.rim)));
            } else if c(2) < 0.22 {
                // A grille.
                for g in 0..5 {
                    let z = lerp(z0 + 0.16, z1 - 0.16, g as f32 / 4.0);
                    out.push(piece(f, (0.22, 0.78), (z - 0.022, z + 0.022), up + 0.004, color(lit(d.trim, -0.45))));
                }
            } else {
                let z = lerp(z0, z1, 0.80);
                out.push(piece(f, (0.38, 0.62), (z - 0.035, z + 0.035), up + 0.004, color(lit(d.trim, -0.55))));
                if c(3) < 0.18 {
                    out.push(piece(f, (0.16, 0.30), (z0 + 0.12, z0 + 0.24), up + 0.004, color(DYES[(c(4) * 7.0) as usize % 7])));
                }
            }
        }
        // The track: a step up onto it, lane one with its windows, and the lines painted on it.
        let up = 0.05;
        let edge = [on_flat(f, 0.0, TRACK.0, 0.0), on_flat(f, 1.0, TRACK.0, 0.0), on_flat(f, 1.0, TRACK.0, up), on_flat(f, 0.0, TRACK.0, up)];
        out.push(quad(edge, [0.0, 0.0, -1.0], color(d.rim)));
        let cream = lit(d.title, -0.1);
        let track = color(d.track);
        let mut band = |a: f32, b: f32, m: Mat| out.push(piece(f, (0.0, 1.0), (a, b), up, m));
        band(TRACK.0, TRACK.0 + 0.05, if small { track } else { color(cream) });
        if small || f % 3 != 1 {
            band(TRACK.0 + 0.05, TITLE.0, track);
        }
        if small {
            band(TITLE.0, TRACK.1, track);
        } else {
            let row = |y: usize, h: usize| color([255, 255, 255]).shows(0, [(f * CELL) as u16, y as u16, CELL as u16, h as u16], false);
            band(TITLE.0, TITLE.1, row(0, LINES.0));
            band(TITLE.1, ARTIST.0, track);
            band(ARTIST.0, ARTIST.1, row(LINES.0, LINES.1));
            band(ARTIST.1, TRACK.1 - 0.05, track);
            band(TRACK.1 - 0.05, TRACK.1, color(cream));
        }
        if !small && f % 3 == 1 {
            port(&mut out, f, up, d);
        }
        // The far end: a funnel in from the wall to the tank's rim.
        let each = TAU / FLATS as f32;
        let (a, b) = (f as f32 * each, (f + 1) as f32 * each);
        if small {
            let mid = cyl((a + b) / 2.0, 1.0, 0.0);
            out.push(quad([cyl(a, R, 9.75), cyl(b, R, 9.75), cyl(b, WIDER, 10.7), cyl(a, WIDER, 10.7)], [-mid[0], -mid[1], -0.5], color(lit(d.track, 0.03))));
            out.push(quad([cyl(a, R, NEAR_END), cyl(b, R, NEAR_END), [0.0, 0.0, NEAR_END], [0.0, 0.0, NEAR_END]], [0.0, 0.0, 1.0], color(lit(d.track, 0.03))));
            continue;
        }
        for (j, (z0, r0, z1, r1, c)) in [(9.75, R, 10.25, 2.62, d.wall[0]), (10.25, 2.62, 10.60, 2.14, d.wall[1]), (10.60, 2.14, 10.70, 1.66, d.trim)].into_iter().enumerate() {
            let pts = [cyl(a, r0, z0), cyl(b, r0, z0), cyl(b, r1, z1), cyl(a, r1, z1)];
            let mid = cyl((a + b) / 2.0, 1.0, 0.0);
            if j == 2 && (10..14).contains(&f) {
                // The sign's over the tank, if anything's over anything.
                let wide = SIGN[2] / 4;
                let part = [(SIGN[0] + (13 - f) * wide) as u16, SIGN[1] as u16, wide as u16, SIGN[3] as u16];
                out.push(quad([cyl(b, r1, z1), cyl(a, r1, z1), cyl(a, r0, z0), cyl(b, r0, z0)], [-mid[0], -mid[1], -0.5], color([255, 255, 255]).shows(0, part, false)));
                continue;
            }
            out.push(quad(pts, [-mid[0], -mid[1], -0.5], color(if (f + j) % 2 == 0 { lit(c, -0.05) } else { c })));
        }
        // The rim: round, and proud of it.
        const ROLL: usize = 5;
        for i in 0..ROLL {
            let p = |i: usize, a: f32| {
                let (s, c) = (PI * i as f32 / ROLL as f32).sin_cos();
                cyl(a, 1.585 + 0.085 * c, 10.72 - 0.11 * s)
            };
            let pts = [p(i, a), p(i, b), p(i + 1, b), p(i + 1, a)];
            let mid = cyl((a + b) / 2.0, 1.585, 10.76);
            let m = mul(add(add(pts[0], pts[1]), add(pts[2], pts[3])), 0.25);
            out.push(quad(pts, sub(m, mid), color(d.rim)));
        }
        out.push(quad([cyl(a, 1.5, 10.72), cyl(b, 1.5, 10.72), cyl(b, 1.5, FAR_END), cyl(a, 1.5, FAR_END)], sub([0.0; 3], cyl((a + b) / 2.0, 1.0, 0.0)), color(lit(d.rim, -0.3))));
        // The near end, and a door in it that nobody's going through.
        let dark = mix(d.track, d.trim, 0.30);
        out.push(quad([cyl(a, R, NEAR_END), cyl(b, R, NEAR_END), [0.0, 0.0, NEAR_END], [0.0, 0.0, NEAR_END]], [0.0, 0.0, 1.0], color(dark)));
    }
    if !small {
        let door = |x: f32, y: f32, z: f32, c: Rgb| quad([[x, -y, NEAR_END + z], [-x, -y, NEAR_END + z], [-x, y, NEAR_END + z], [x, y, NEAR_END + z]], [0.0, 0.0, 1.0], color(c));
        out.push(door(1.62, 1.12, 0.03, d.rim));
        out.push(door(1.52, 1.02, 0.05, d.wall[1]));
        let [x, y, w, h] = NAME;
        out.push(Face { mat: color([255, 255, 255]).shows(0, [x as u16, y as u16, w as u16, h as u16], false), ..door(1.36, 0.80, 0.07, [0; 3]) });
        if d.quilt {
            for (i, (a, z)) in [(0.9, 9.35), (2.7, 9.35), (4.2, 9.35), (5.6, 9.35)].into_iter().enumerate() {
                out.extend(plant(8 + i as u32, a, z));
            }
        }
        // Handrails, along the tube on both sides of the track.
        for i in 0..8 {
            let a = (i as f32 + 0.5) * TAU / 8.0;
            for (z0, z1) in [(0.0, 1.3), (1.75, 3.05)] {
                let (p, q) = (cyl(a, R - 0.17, z0), cyl(a, R - 0.17, z1));
                out.extend(rod(p, q, 0.026, color(d.rail)));
                for z in [z0 + 0.06, z1 - 0.06] {
                    out.extend(rod(cyl(a, R, z), cyl(a, R - 0.17, z), 0.022, color(d.rail)));
                }
            }
        }
    }
    out
}

/// A plant in a pot, on the wall at `a`: a dozen long leaves of it, every one for the middle of the room, since that's where the light is.
fn plant(n: u32, a: f32, z: f32) -> Mesh {
    let c = |w: u32| chance(n, 460 + w);
    let up = [-a.sin(), a.cos(), 0.0];
    let (right, foot) = ([a.cos(), a.sin(), 0.0], cyl(a, R - 0.05, z));
    let at = |x: f32, y: f32, k: f32| add(foot, add(add(mul(right, x), mul(up, y)), [0.0, 0.0, k]));
    let mut out = Mesh::new();
    const N: usize = 8;
    let pot = [[178, 84, 48], [206, 196, 170], [196, 122, 40]][(c(1) * 3.0) as usize % 3];
    for i in 0..N {
        let p = |i: usize, r: f32, y: f32| { let (s, k) = (i as f32 / N as f32 * TAU).sin_cos(); at(r * s, y, r * k) };
        for (r0, y0, r1, y1, tone) in [(0.13, 0.0, 0.17, 0.26, 0.0), (0.195, 0.24, 0.195, 0.32, 0.12)] {
            let pts = [p(i, r0, y0), p(i + 1, r0, y0), p(i + 1, r1, y1), p(i, r1, y1)];
            let m = mul(add(add(pts[0], pts[1]), add(pts[2], pts[3])), 0.25);
            out.push(quad(pts, sub(m, at(0.0, (y0 + y1) / 2.0, 0.0)), color(lit(pot, tone))));
        }
        out.push(quad([p(i, 0.19, 0.30), p(i + 1, 0.19, 0.30), at(0.0, 0.30, 0.0), at(0.0, 0.30, 0.0)], up, color([58, 38, 26])));
    }
    let leaf = [[74, 122, 40], [96, 146, 52], [58, 104, 58]][(c(2) * 3.0) as usize % 3];
    let long = lerp(0.55, 1.05, c(3));
    for i in 0..11u32 {
        let way = i as f32 / 11.0 * TAU + 0.5 * c(20 + i);
        let (s, k) = way.sin_cos();
        let (l, bend) = (long * lerp(0.7, 1.0, c(40 + i)), lerp(0.10, 0.34, c(60 + i)));
        let p = |u: f32, side: f32| {
            let r = 0.05 + bend * u * u + 0.05 * u;
            at(r * s + side * k, 0.28 + l * u - 0.3 * bend * u * u, r * k - side * s)
        };
        let wide = |u: f32| 0.055 * (u * PI * 0.92 + 0.15).sin();
        for j in 0..3 {
            let (u, v) = (j as f32 / 3.0, (j + 1) as f32 / 3.0);
            let pts = [p(u, -wide(u)), p(u, wide(u)), p(v, wide(v)), p(v, -wide(v))];
            let n = cross(sub(pts[1], pts[0]), sub(pts[2], pts[0]));
            let mat = color(lit(leaf, 0.10 * j as f32 - 0.05 + 0.1 * c(80 + i)));
            // There are two sides to a leaf.
            out.push(quad(pts, n, mat));
            out.push(quad(pts, mul(n, -1.0), mat));
        }
    }
    out
}

/// A round window in the first lane's floor, in flat `f`: the floor round it, its rim, and how thick the wall is there. What's outside is
/// behind everything.
fn port(out: &mut Mesh, f: usize, up: f32, d: &Dress) {
    const N: usize = 16;
    let wide = 2.0 * R * (PI / FLATS as f32).sin();
    let (z0, z1) = (TRACK.0 + 0.05, TITLE.0);
    let mid = (z0 + z1) / 2.0;
    let round = |i: usize, r: f32, up: f32| {
        let (s, c) = (i as f32 / N as f32 * TAU).sin_cos();
        on_flat(f, 0.5 + r * s / wide, mid + r * c, up)
    };
    // The square round it: where a line out from its middle leaves it.
    let square = |i: usize| {
        let (s, c) = (i as f32 / N as f32 * TAU).sin_cos();
        let k = (wide / 2.0 / s.abs().max(1e-4)).min((z1 - z0) / 2.0 / c.abs().max(1e-4));
        on_flat(f, 0.5 + k * s / wide, mid + k * c, up)
    };
    let flat = on_flat(f, 0.5, 0.0, 0.0);
    let toward = [-flat[0], -flat[1], 0.0];
    let middle = |up: f32| on_flat(f, 0.5, mid, up);
    for i in 0..N {
        out.push(quad([round(i, PORT + 0.045, up), round(i + 1, PORT + 0.045, up), square(i + 1), square(i)], toward, color(d.track)));
        // Its rim, and then the side of the hole.
        let (a, b) = (round(i, PORT + 0.045, up + 0.015), round(i + 1, PORT + 0.045, up + 0.015));
        out.push(quad([a, b, round(i + 1, PORT, up + 0.02), round(i, PORT, up + 0.02)], toward, color(d.rim)));
        let (a, b) = (round(i, PORT, up + 0.02), round(i + 1, PORT, up + 0.02));
        out.push(quad([a, b, round(i + 1, PORT, -0.05), round(i, PORT, -0.05)], sub(middle(0.0), mul(add(a, b), 0.5)), color(mix(d.rim, d.sea, 0.6))));
    }
}

/// How far out the hull is.
const HULL: f32 = 3.3;

/// A place, or a way, outside: how far out from the axis on the side we see it from, how far round from there, and along it.
fn beside([out, round, z]: V3) -> V3 {
    let (s, c) = 1.31f32.sin_cos();
    [out * s + round * c, round * s - out * c, z]
}

/// The station from outside, with the room still in it: white plates, a row of round windows with what's going on behind them, rails to hold
/// on by.
fn hull(d: &Dress, room: &[Face]) -> Mesh {
    const N: usize = 16;
    let mut out = room.to_vec();
    let each = TAU / FLATS as f32;
    let wide = 2.0 * HULL * (each / 2.0).sin();
    let white = [236, 238, 240];
    let plate = |f: usize, (x0, x1): (f32, f32), (z0, z1): (f32, f32), up: f32, c: Rgb| {
        let mid = (f as f32 + 0.5) * each;
        let p = |x: f32, z: f32| {
            let q = pms_draw::solid::lerp(cyl(f as f32 * each, HULL, z), cyl((f + 1) as f32 * each, HULL, z), x);
            add(q, [up * mid.sin(), -up * mid.cos(), 0.0])
        };
        quad([p(x0, z0), p(x1, z0), p(x1, z1), p(x0, z1)], [mid.sin(), -mid.cos(), 0.0], color(c))
    };
    let mid = (TRACK.0 + 0.05 + TITLE.0) / 2.0;
    let row = (mid - wide / 2.0, mid + wide / 2.0);
    for f in 0..FLATS {
        for (j, z) in [(-1.6, -0.2), (-0.2, 1.2), (1.2, 2.6), (2.6, row.0), row, (row.1, 6.4), (6.4, 7.8), (7.8, 9.4), (9.4, 11.2)].into_iter().enumerate() {
            let c = |w: u32| chance((f * 37 + j) as u32, 450 + w);
            let skin = lit(white, -0.10 * c(1) - if (f + j) % 2 == 0 { 0.05 } else { 0.0 });
            if j == 4 && f % 3 == 1 {
                // A window: the plate round it, and its rim.
                let at = |x: f32, z: f32, up: f32| {
                    let mid_a = (f as f32 + 0.5) * each;
                    let q = pms_draw::solid::lerp(cyl(f as f32 * each, HULL, z), cyl((f + 1) as f32 * each, HULL, z), 0.5 + x / wide);
                    add(q, [up * mid_a.sin(), -up * mid_a.cos(), 0.0])
                };
                let away = [((f as f32 + 0.5) * each).sin(), -((f as f32 + 0.5) * each).cos(), 0.0];
                for i in 0..N {
                    let way = |i: usize| (i as f32 / N as f32 * TAU).sin_cos();
                    let ((s0, c0), (s1, c1)) = (way(i), way(i + 1));
                    let out_to = |s: f32, c: f32| wide / 2.0 / s.abs().max(c.abs());
                    let (o0, o1) = (out_to(s0, c0), out_to(s1, c1));
                    out.push(quad([at(PORT * s0, mid + PORT * c0, 0.0), at(PORT * s1, mid + PORT * c1, 0.0), at(o1 * s1, mid + o1 * c1, 0.0), at(o0 * s0, mid + o0 * c0, 0.0)], away, color(skin)));
                    let r = PORT + 0.07;
                    out.push(quad([at(PORT * s0, mid + PORT * c0, 0.05), at(PORT * s1, mid + PORT * c1, 0.05), at(r * s1, mid + r * c1, 0.02), at(r * s0, mid + r * c0, 0.02)], away, color(d.rim)));
                    out.push(quad([at(PORT * s0, mid + PORT * c0, 0.05), at(PORT * s1, mid + PORT * c1, 0.05), at(PORT * s1, mid + PORT * c1, -0.26), at(PORT * s0, mid + PORT * c0, -0.26)], sub(at(0.0, mid, 0.0), at(PORT * (s0 + s1) / 2.0, mid + PORT * (c0 + c1) / 2.0, 0.0)), color(lit(d.rim, -0.3))));
                }
                continue;
            }
            out.push(plate(f, (0.0, 1.0), z, 0.0, lit(white, -0.42)));
            out.push(plate(f, (0.03, 0.97), (z.0 + 0.025, z.1 - 0.025), 0.012, skin));
            if c(2) < 0.16 {
                out.push(plate(f, (0.2, 0.8), (z.0 + 0.3, z.0 + 0.62), 0.05, lit(d.trim, -0.1)));
            }
            if j == 5 {
                // The channel's seven, round the whole of it.
                for (i, c) in DYES.into_iter().enumerate() {
                    let z = z.0 + 0.14 + 0.052 * i as f32;
                    out.push(plate(f, (0.0, 1.0), (z, z + 0.052), 0.02, c));
                }
            }
        }
        // Rails, one to every third flat, along it.
        if f % 3 == 2 {
            let a = (f as f32 + 0.5) * each;
            for (z0, z1) in [(1.4, 3.6), (4.0, 5.4), (5.8, 8.4)] {
                out.extend(rod(cyl(a, HULL + 0.15, z0), cyl(a, HULL + 0.15, z1), 0.028, color(d.rail)));
                for z in [z0 + 0.08, z1 - 0.08] {
                    out.extend(rod(cyl(a, HULL, z), cyl(a, HULL + 0.15, z), 0.022, color(d.rail)));
                }
            }
        }
    }
    out
}

/// A strip of light down the wall at `a`, from `z0` to `z1`, set in its channel.
fn strip(a: f32, z0: f32, z1: f32, c: Rgb) -> Mesh {
    let (s, k) = a.sin_cos();
    let half = 0.045;
    let p = |x: f32, z: f32, r: f32| [r * s + x * k, -r * k + x * s, z];
    let mut out = Mesh::new();
    let r = R - 0.062;
    out.push(quad([p(-half, z0, r), p(half, z0, r), p(half, z1, r), p(-half, z1, r)], [-s, k, 0.0], color(c).unlit()));
    out
}

/// A string of round bulbs down the wall at `a`, as far as `end` and lit as far as `z0`: the old module's. `eye` is who they're for: whoever's
/// near one sees that it's round, and nobody sees the back of it.
fn bulbs(a: f32, z0: f32, end: f32, c: Rgb, eye: V3) -> Mesh {
    let (s, k) = a.sin_cos();
    let mut out = Mesh::new();
    // The wire they're on.
    let p = |x: f32, z: f32| [(R - 0.06) * s + x * k, -(R - 0.06) * k + x * s, z];
    out.push(quad([p(-0.016, end), p(0.016, end), p(0.016, FAR_END - 1.3), p(-0.016, FAR_END - 1.3)], [-s, k, 0.0], color(lit(c, -0.80))));
    for i in 0..18 {
        let z = FAR_END - 1.5 - 0.62 * i as f32;
        if z < end {
            break;
        }
        let mid = cyl(a, R - 0.16, z);
        let off = sub(mid, eye);
        let near = dot(off, off) < 20.0;
        let on = z > z0;
        let tone = |v: f32| if on { color(lit(c, v)).unlit() } else { color(lit(c, 0.5 * v - 0.62)) };
        let p = |around: f32, up: f32, r: f32| {
            let (sn, cs) = around.sin_cos();
            add(mid, [r * sn * k - up * s, r * sn * s + up * k, r * cs])
        };
        type Band = (f32, f32, f32, f32, f32);
        let (sides, rings): (usize, &[Band]) = if near {
            (9, &[(-0.06, 0.042, -0.02, 0.076, -0.22), (-0.02, 0.076, 0.030, 0.076, -0.02), (0.030, 0.076, 0.068, 0.046, 0.22), (0.068, 0.046, 0.082, 0.0, 0.45)])
        } else {
            (6, &[(-0.10, 0.045, 0.0, 0.085, -0.12), (0.0, 0.085, 0.085, 0.0, 0.40)])
        };
        let mut side = |j: usize, (u0, r0, u1, r1): (f32, f32, f32, f32), mat: Mat| {
            let (a, b) = (j as f32 / sides as f32 * TAU, (j + 1) as f32 / sides as f32 * TAU);
            let pts = [p(a, u0, r0), p(b, u0, r0), p(b, u1, r1), p(a, u1, r1)];
            let m = mul(add(add(pts[0], pts[1]), add(pts[2], pts[3])), 0.25);
            // Out from the middle of it, which is all there is to a ball; it's what's under that that isn't one.
            let n = sub(m, add(mid, mul([-s, k, 0.0], 0.01)));
            if dot(n, sub(eye, m)) > 0.0 {
                out.push(quad(pts, n, mat));
            }
        };
        for j in 0..sides {
            for (u0, r0, u1, r1, v) in rings {
                side(j, (*u0, *r0, *u1, *r1), tone(*v));
            }
            if near {
                // What it's screwed into.
                side(j, (-0.11, 0.048, -0.06, 0.048), color(lit(c, -0.72)));
            }
        }
    }
    out
}

/// What's written on the track, once for a song: its name, a letter to a flat of the wall, stretched as road markings are; and whose it is.
/// What's short goes round more than once.
fn write(go: &Go, d: &Dress) -> Sheet {
    let mut s = Stage::new(FLATS * CELL, NAME[1] + NAME[3]);
    let unit = 1.0 / s.k;
    s.ground(d.track);
    let mut line = |text: &str, y: f32, tall: f32, c: Rgb, cast: &'static crate::feed::fonts::Cast, share: f32| {
        let mut text = text.trim().to_uppercase();
        if text.chars().count() > 45 {
            text = text.chars().take(42).collect::<String>().trim_end().to_string() + "...";
        }
        let n = text.chars().count();
        if n == 0 {
            return;
        }
        let w = word(cast_for(&text, cast), &text, 0.05);
        let flats = FLATS as f32;
        let long = (n as f32 * share).min(flats - 2.0);
        let times = (flats / (long + 1.6)).floor().max(1.0);
        let cell = CELL as f32 * unit;
        for i in 0..times as usize {
            let x = (i as f32 * flats / times + 0.5) * cell;
            let m = Map([long * cell / w.wide.max(0.1), 0.0, x, 0.0, tall * 0.80, y + tall * 0.10]);
            s.fill(&w.path(), &m, c);
        }
    };
    line(go.title, 0.0, LINES.0 as f32 * unit, d.title, &LOUD, 1.0);
    line(go.artist, LINES.0 as f32 * unit, LINES.1 as f32 * unit, d.artist, &LOUD, 0.72);
    let [x, y, w, h] = NAME.map(|v| v as f32 * unit);
    s.fill(&Path::rect(x, y, w, h), &Map::ID, d.wall[1]);
    let cap = h * 0.62;
    s.fill(&logo().all, &put(x + (w - WIDE * cap) / 2.0, y + h * 0.10, cap, 0.0), if d.track == INK { INK } else { d.title });
    let [x, y, w, h] = SKIN.map(|v| v as f32 * unit);
    s.fill(&Path::rect(x, y, w, h), &Map::ID, go.mark.paper);
    let cap = w * 0.36;
    s.fill(&logo().all, &put(x + (w - WIDE * cap) / 2.0, y + h * 0.5 - cap * 0.66, cap, 0.0), go.mark.ink);
    let [x, y, w, h] = SIGN.map(|v| v as f32 * unit);
    s.fill(&Path::rect(x, y, w, h), &Map::ID, d.sign.0);
    let text = t::NO_RUNNING.t();
    let set = word(cast_for(text, &LOUD), text, 0.05);
    s.fill(&set.path(), &Map([w * 0.94 / set.wide.max(0.1), 0.0, x + w * 0.03, 0.0, h * 0.70, y + h * 0.15]), d.sign.1);
    live::screen(&s)
}

// --- What's outside, and the tank: painted behind it all, to be seen through the room's holes ------------------------------------------------

/// A flat place in the room as the camera sees it: its middle, and the ways its right and its down go.
struct Pane<'a> {
    cam: &'a Cam,
    k: f32,
    at: V3,
    right: V3,
    down: V3,
}

impl Pane<'_> {
    fn new<'a>(cam: &'a Cam, s: &Stage, at: V3, right: V3, down: V3) -> Pane<'a> {
        Pane { cam, k: 1.0 / s.k, at, right, down }
    }
}

impl ink::Place for Pane<'_> {
    fn at(&self, p: P) -> P {
        let q = self.cam.screen(add(self.at, add(mul(self.right, p.0), mul(self.down, p.1))));
        (q[0] * self.k, q[1] * self.k)
    }

    fn run(&self, run: &[P], out: &mut Vec<P>) {
        const NEAR: f32 = 0.05;
        let seen: Vec<V3> = run.iter().map(|p| self.cam.to(add(self.at, add(mul(self.right, p.0), mul(self.down, p.1))))).collect();
        let (w, h) = self.cam.size();
        let mut shown = |q: V3| out.push(((w / 2.0 + q[0] / q[2] * self.cam.big_f) * self.k, (h / 2.0 - q[1] / q[2] * self.cam.big_f) * self.k));
        for i in 0..seen.len() {
            let (a, b) = (seen[i], seen[(i + 1) % seen.len()]);
            if a[2] > NEAR {
                shown(a);
            }
            if (a[2] > NEAR) != (b[2] > NEAR) {
                shown(pms_draw::solid::lerp(a, b, (NEAR - a[2]) / (b[2] - a[2])));
            }
        }
    }
}

/// Earth, going by in the windows: in every one of them, since there's a floor under every one of them.
fn sky(s: &mut Stage, cam: &Cam, below: &Picture, t: f32) {
    let cam = cam.sized(s.w, s.h);
    for f in (1..FLATS).step_by(3) {
        let a = (f as f32 + 0.5) * TAU / FLATS as f32;
        // Right at the bottom of the hole.
        let at = cyl(a, R * (PI / FLATS as f32).cos() + 0.05, (TRACK.0 + 0.05 + TITLE.0) / 2.0);
        if cam.to(at)[2] < 0.6 {
            continue;
        }
        let pane = Pane::new(&cam, s, at, [a.cos(), a.sin(), 0.0], [0.0, 0.0, -1.0]);
        let to = |p: P| ink::Place::at(&pane, p);
        let (o, x, y) = (to((0.0, 0.0)), to((0.5, 0.0)), to((0.0, 0.5)));
        let m = Map([(x.0 - o.0) * 2.0, (y.0 - o.0) * 2.0, o.0, (x.1 - o.1) * 2.0, (y.1 - o.1) * 2.0, o.1]);
        let big = PORT * 1.06;
        let (wide, tall) = (big * m.0[0].hypot(m.0[1]), big * m.0[3].hypot(m.0[4]));
        if o.0 + wide < 0.0 || o.0 - wide > s.wide() || o.1 + tall < 0.0 || o.1 - tall > 480.0 {
            continue;
        }
        let slide = (0.05 * t + 0.31 * f as f32).rem_euclid(1.6) - 0.8;
        s.cut(&Path::circle((0.0, 0.0), big), below, [slide - 1.5, -0.75, 3.0, 1.5], &m, How::Over, 1.0);
    }
}

/// Earth from straight above, as a window has it: sea, and cloud in long streets; or at night, the lights of whoever's still up.
fn below(night: bool) -> Picture {
    Picture::new(192, 96, |x, y| {
        let (u, v) = (x as f32, y as f32);
        let puff = cloud(u * 2.0 + v, v * 4.0, 200.0) * 0.6 + cloud(u * 5.0, v * 7.0 + 40.0, 200.0) * 0.4;
        let land = cloud(u * 2.4 + 90.0, v * 2.4, 300.0);
        if night {
            let town = chance((y * 192 + x) as u32, 473) + (land - 0.5) * 0.5;
            let c = mix([6, 10, 30], [20, 26, 56], puff);
            return (if town > 0.97 { [255, 184, 74] } else { c }, 1.0);
        }
        let sea = if land > 0.62 { mix([120, 134, 80], [198, 168, 112], ((land - 0.62) * 6.0).min(1.0)) } else { mix([22, 84, 170], [54, 144, 214], land) };
        (mix(sea, [250, 252, 255], smooth(((puff - 0.47) * 4.5).clamp(0.0, 1.0))), 1.0)
    })
}

/// The tank at the tube's end: its glass, lit from behind, and in it what's in it, one weightless ball as much of the glass as the tank's full.
fn tank(s: &mut Stage, cam: &Cam, full: f32, kick: f32, t: f32) {
    let (cam, glass) = (cam.sized(s.w, s.h), if s.small() { WIDER } else { GLASS });
    if cam.to([0.0, 0.0, FAR_END])[2] < 0.5 {
        return;
    }
    let pane = Pane::new(&cam, s, [0.0, 0.0, FAR_END], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0]);
    let (mid, edge) = (ink::Place::at(&pane, (0.0, 0.0)), ink::Place::at(&pane, (glass, 0.0)));
    let r = (edge.0 - mid.0).hypot(edge.1 - mid.1);
    let hot = 0.35 * kick;
    s.fill(&Path::circle((0.0, 0.0), glass * 1.1), &pane, Paint::Round(mid, r * 1.1, &[(0.0, lit([255, 214, 110], hot)), (0.55, lit([244, 164, 40], hot)), (0.86, [196, 104, 18]), (1.0, [122, 58, 8])]));
    // The ball: pulled wide on the beat and then tall, and never quite round.
    let big = glass * (full / 100.0).clamp(0.02, 1.0).sqrt() * 0.94;
    let run: Vec<P> = (0..64).map(|i| {
        let a = i as f32 / 64.0 * TAU;
        let r = big * (1.0 + 0.10 * kick * (2.0 * a).cos() + 0.012 * (3.0 * a + t * 1.3).sin() + 0.010 * (5.0 * a - t * 1.7).sin());
        (r * a.cos(), r * a.sin())
    }).collect();
    let rb = r * big / glass;
    s.fill(&Path::of(run), &pane, Paint::Round((mid.0 - rb * 0.18, mid.1 - rb * 0.22), rb * 1.25, &[(0.0, [255, 246, 190]), (0.30, [255, 220, 84]), (0.68, [252, 188, 32]), (0.92, [244, 120, 24]), (1.0, [230, 92, 20])]));
}

/// The light, once everything else is on the picture: the tank's, and what it does past everybody who's in its way; and the strips'.
fn shine(s: &mut Stage, cam: &Cam, strips: &[(f32, f32, f32, Rgb, f32)], shapes: &[(P, f32)], rays: (f32, f32), kick: f32, loud: f32) {
    let (cam, small) = (cam.sized(s.w, s.h), s.small());
    let glass = if small { WIDER } else { GLASS };
    let pane = Pane::new(&cam, s, [0.0, 0.0, FAR_END], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0]);
    let wide = if small { 0.12 } else { 0.09 };
    for (a, z0, z1, c, much) in strips {
        let (sn, k) = a.sin_cos();
        let pane = Pane::new(&cam, s, cyl(*a, R - 0.07, 0.0), [k, sn, 0.0], [0.0, 0.0, 1.0]);
        s.glow.fill(&Path::rect(-wide, *z0, wide * 2.0, z1 - z0), &pane, light(*c, 0.35 + 0.8 * much));
    }
    if cam.to([0.0, 0.0, FAR_END])[2] < 0.5 {
        s.glow.blur(7.0);
        return;
    }
    let (mid, edge) = (ink::Place::at(&pane, (0.0, 0.0)), ink::Place::at(&pane, (glass, 0.0)));
    let r = (edge.0 - mid.0).hypot(edge.1 - mid.1);
    // Off to one side of us it'd be all over the lens.
    let seen = 0.12 + 0.88 * span(cam.to([0.0, 0.0, FAR_END])[2], 2.0, 4.0);
    if small {
        // The ones running have only the dark to be seen against.
        s.glow.fill(&Path::circle(mid, r), &Map::ID, light([255, 132, 20], 0.10 + 0.35 * kick));
        s.glow.blur(8.0);
        s.glow.spot(mid, r * 2.1, light([255, 116, 24], 0.06 + 0.10 * kick));
        return;
    }
    // It comes past the last ring of them, between one and the next, and goes round as they do.
    let (from, much) = (rays.0, rays.1 * seen);
    if much > 0.02 {
        for (long, wide, k) in [(5.6, 0.20, 0.03), (4.4, 0.17, 0.06), (3.4, 0.14, 0.12), (2.7, 0.10, 0.20)] {
            let run: Vec<P> = (0..EACH).flat_map(|i| {
                let a = from + (i as f32 + 0.5) * PACE;
                let at = |a: f32, r: f32| ink::Place::at(&pane, (r * a.sin(), r * a.cos()));
                [mid, at(a - wide * 0.5, GLASS * long), at(a + wide * 0.5, GLASS * long)]
            }).collect();
            s.glow.fill(&Path::of(run), &Map::ID, light([255, 146, 30], k * much * (0.8 + 1.1 * kick)));
        }
    }
    s.glow.fill(&Path::circle(mid, r), &Map::ID, light([255, 132, 20], 0.42 + 0.42 * kick));
    s.glow.spot(mid, r * 2.2, light([255, 170, 50], (0.30 + 0.30 * kick) * seen));
    s.glow.spot(mid, r * 4.2, light([255, 120, 16], (0.66 + 0.42 * kick) * seen));
    for (p, r) in shapes {
        s.glow.block(&Path::sided(*p, *r, 8, 0.0), &Map::ID, 0.30);
    }
    s.glow.spot(mid, r * 7.0, light([255, 116, 24], 0.06 + 0.06 * loud));
}

// --- The rats -------------------------------------------------------------------------------------------------------------------------------

/// A turn in space, as a quaternion: how much of it's none, and the axis.
#[derive(Clone, Copy, Debug)]
struct Turn(f32, V3);

impl Turn {
    fn about(axis: V3, a: f32) -> Turn {
        let (s, c) = (a / 2.0).sin_cos();
        Turn(c, mul(live::unit(axis), s))
    }

    /// This, and then `next`.
    fn then(self, next: Turn) -> Turn {
        let (Turn(a, u), Turn(b, v)) = (next, self);
        Turn(a * b - dot(u, v), add(add(mul(v, a), mul(u, b)), cross(u, v)))
    }

    fn of(self, p: V3) -> V3 {
        let Turn(w, u) = self;
        let t = mul(cross(u, p), 2.0);
        add(add(p, mul(t, w)), cross(u, t))
    }

    /// The one that takes x, y and z to these.
    fn with(x: V3, y: V3, z: V3) -> Turn {
        // As the matrix has it: its biggest part first, so that nothing's divided by next to nothing.
        let (a, b, c) = (x[0], y[1], z[2]);
        let of = |v: f32| (v.max(0.0)).sqrt() / 2.0;
        let (w, i, j, k) = (of(1.0 + a + b + c), of(1.0 + a - b - c), of(1.0 - a + b - c), of(1.0 - a - b + c));
        let sign = |v: f32, by: f32| if by < 0.0 { -v } else { v };
        if w > 0.1 {
            return Turn(w, [sign(i, y[2] - z[1]), sign(j, z[0] - x[2]), sign(k, x[1] - y[0])]);
        }
        if i >= j && i >= k {
            Turn(sign(w, y[2] - z[1]), [i, sign(j, y[0] + x[1]), sign(k, z[0] + x[2])])
        } else if j >= k {
            Turn(sign(w, z[0] - x[2]), [sign(i, y[0] + x[1]), j, sign(k, z[1] + y[2])])
        } else {
            Turn(sign(w, x[1] - y[0]), [sign(i, z[0] + x[2]), sign(j, z[1] + y[2]), k])
        }
    }

    /// `p`, turned back.
    fn back(self, p: V3) -> V3 {
        Turn(self.0, mul(self.1, -1.0)).of(p)
    }

    /// `k` of the way from this to `to`, the short way.
    fn toward(self, to: Turn, k: f32) -> Turn {
        let cos = self.0 * to.0 + dot(self.1, to.1);
        let to = if cos < 0.0 { Turn(-to.0, mul(to.1, -1.0)) } else { to };
        let a = cos.abs().min(1.0).acos();
        let (p, q) = if a < 1e-3 { (1.0 - k, k) } else { (((1.0 - k) * a).sin() / a.sin(), (k * a).sin() / a.sin()) };
        let (w, v) = (self.0 * p + to.0 * q, add(mul(self.1, p), mul(to.1, q)));
        let l = (w * w + dot(v, v)).sqrt().max(1e-6);
        Turn(w / l, mul(v, 1.0 / l))
    }
}

/// Where a rat is, and which way up: its feet, and its turn from how it's made (feet at the bottom, facing us).
#[derive(Clone, Copy, Debug)]
struct Stand {
    feet: V3,
    turn: Turn,
}

/// How far a rat's middle is up from its feet.
const MIDDLE: f32 = 0.55;

impl Stand {
    /// On the wall, `a` of the way round, facing the way `way` goes.
    fn on_wall(a: f32, z: f32, way: f32) -> Stand {
        Stand { feet: cyl(a, R - 0.05, z), turn: Turn::about([0.0, 1.0, 0.0], -FRAC_PI_2 * way).then(Turn::about([0.0, 0.0, 1.0], a)) }
    }

    fn middle(&self, scale: f32) -> V3 {
        add(self.feet, self.turn.of([0.0, MIDDLE * scale, 0.0]))
    }

    fn about(middle: V3, turn: Turn, scale: f32) -> Stand {
        Stand { feet: sub(middle, turn.of([0.0, MIDDLE * scale, 0.0])), turn }
    }
}

/// What one of them has on, besides what the cast can give it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Wear {
    Nothing,
    /// A shirt to run in.
    Shirt(Rgb),
    /// A suit for outside: white, and its gloves and boots orange.
    Suit,
}

/// Everybody a camera sees, built where they are, each as finely as it's big.
struct Crowd {
    cam: Cam,
    small: bool,
    n: u16,
    out: Mesh,
    /// What of them's in the light's way: rounds, on the picture.
    shapes: Vec<(P, f32)>,
    /// Their faces, and how big across.
    heads: Vec<(P, f32)>,
    /// What the next one has on.
    wear: Wear,
    /// The lamps on their hats.
    hats: Vec<Spot>,
}

impl Crowd {
    fn new(cam: &Cam, small: bool) -> Crowd {
        Crowd { cam: *cam, small, n: 0, out: Mesh::new(), shapes: Vec::new(), heads: Vec::new(), wear: Wear::Nothing, hats: Vec::new() }
    }

    /// `m`, made standing at the middle of everything, and then turned and put where it is.
    fn put(&mut self, m: Mouse, at: &Stand) {
        self.n += 1;
        let s = m.pose.scale;
        let q = self.cam.to(at.middle(s));
        let (w, h) = self.cam.size();
        let far = q[2].max(0.3);
        let r = 0.95 * s;
        if q[2] < -r || (q[2] > 0.3 && ((q[0].abs() - r) / far * self.cam.big_f > w / 2.0 || (q[1].abs() - r) / far * self.cam.big_f > h / 2.0)) {
            return;
        }
        for (p, r) in [([0.0, 0.40, 0.0], 0.27), ([0.0, 0.84, -0.03], 0.20), ([0.14, 0.98, 0.0], 0.11), ([-0.14, 0.98, 0.0], 0.11), ([0.0, 0.10, 0.0], 0.14)] {
            let q = self.cam.to(add(at.feet, at.turn.of(turn(mul(p, s), [m.pose.tip, 0.0, 0.0]))));
            if q[2] > 0.3 {
                let k = 480.0 / h;
                self.shapes.push(((w / 2.0 * k + q[0] / q[2] * self.cam.big_f * k, h / 2.0 * k - q[1] / q[2] * self.cam.big_f * k), r * s / q[2] * self.cam.big_f * k));
            }
        }
        let head = self.cam.to(add(at.feet, at.turn.of(turn(mul([0.0, 0.84 + m.pose.hop / s, -0.03], s), [m.pose.tip, 0.0, 0.0]))));
        if head[2] > 0.3 {
            let k = 480.0 / h;
            let (p, wide) = ((w / 2.0 * k + head[0] / head[2] * self.cam.big_f * k, 240.0 - head[1] / head[2] * self.cam.big_f * k), 0.48 * s / head[2] * self.cam.big_f * k);
            if wide > 34.0 && (0.0..w * k).contains(&p.0) && (0.0..480.0).contains(&p.1) {
                self.heads.push((p, wide));
            }
        }
        let tall = 1.17 * s * self.cam.big_f / far * if self.small { 0.1 } else { 1.0 };
        // The near ones are what's looked at, so they're made finer than they'd have to be, and those by the tank, in its glare, coarser.
        let finest = if tall * 0.84 > 400.0 { Level::Face } else { Level::Hero };
        let mut level = Level::of(m.detail).max(finest).max(Level::for_height(tall * if far < 6.5 { 1.20 } else { 0.68 }));
        if self.small {
            level = if m.detail == Detail::Face { Level::Mid } else { level.max(Level::Low) };
        }
        let mut faces = built(&m, level, true);
        if level > Level::Hero && level <= Level::Low && !self.small {
            tail(&mut faces, &m.pose);
        }
        match self.wear {
            Wear::Nothing => {}
            Wear::Shirt(c) => {
                // A body's what's made first, a ring of it at a time from its foot; and then the chest. He's bare below it.
                let (foot, all) = match level {
                    Level::Face | Level::Hero => (12, 96),
                    Level::Mid => (8, 50),
                    _ => (0, 18),
                };
                faces.iter_mut().take(all).skip(foot).filter(|f| f.mat.color == m.fur).for_each(|f| f.mat.color = c);
            }
            Wear::Suit => {
                for f in &mut faces {
                    let high = f.pts.iter().map(|p| p[1]).sum::<f32>() / 4.0 / s;
                    if f.mat.color == FUR && high < 0.67 {
                        f.mat.color = [196, 204, 216];
                    } else if f.mat.color == [246, 226, 218] {
                        f.mat.color = [255, 150, 40];
                    }
                }
            }
        }
        self.lay(&faces, at, 1.0);
    }

    /// `what`, put where `at` is, as far as it's toward the camera: nobody sees the back of a face, and there's as much of that as of the rest.
    fn lay(&mut self, what: &[Face], at: &Stand, scale: f32) {
        let eye = self.cam.basis().0;
        self.out.reserve(what.len() / 2 + 8);
        for f in what {
            let n = at.turn.of(f.n);
            let pts = f.pts.map(|p| add(at.feet, at.turn.of(mul(p, scale))));
            if dot(n, sub(eye, pts[0])) > 0.0 || dot(n, sub(eye, pts[2])) > 0.0 {
                self.out.push(Face { pts, n, obj: pts, id: 1000 + self.n, ..*f });
            }
        }
    }

    /// Something of somebody's, made round where he's standing, put where he is.
    fn thing(&mut self, what: &[Face], at: &Stand, scale: f32) {
        self.n += 1;
        self.lay(what, at, scale);
    }
}

/// A tail for those that are too far off to be made with one: it says which way they're going.
fn tail(out: &mut Mesh, q: &Squeak) {
    let lean = |p: V3| turn(mul(p, q.scale), [q.tip, 0.0, q.list]);
    let at = |i: usize| {
        let k = i as f32 / 5.0;
        let up = q.hop + 0.05;
        lean([q.tail * 0.22 * k * k, 0.26 + up + 0.30 * k * k, 0.20 + 0.62 * k])
    };
    for i in 0..5 {
        let (a, b) = (at(i), at(i + 1));
        let r = |k: f32| 0.026 - 0.014 * k;
        let (ra, rb) = (r(i as f32 / 5.0), r((i + 1) as f32 / 5.0));
        let ring = |p: V3, r: f32| [[0.0f32, 1.0], [0.87, -0.5], [-0.87, -0.5]].map(|[x, y]| add(p, [x * r, y * r, 0.0]));
        let (p, q) = (ring(a, ra), ring(b, rb));
        for j in 0..3 {
            let n = (j + 1) % 3;
            let mid = mul(add(add(p[j], p[n]), add(q[j], q[n])), 0.25);
            out.push(quad([p[j], p[n], q[n], q[j]], sub(mid, mul(add(a, b), 0.5)), color([226, 160, 164])));
        }
    }
}

/// The furs there are: grays mostly.
fn fur(n: u32) -> Rgb {
    const FURS: [Rgb; 7] = [FUR, [150, 140, 134], [172, 166, 162], [112, 106, 108], [184, 178, 174], [142, 104, 76], [208, 204, 200]];
    if n == 0 { FUR } else { FURS[(chance(n, 402) * 7.0) as usize % 7] }
}

/// `q`, running at beat `b`: two steps to each, bounding, since there isn't much holding it down.
fn runs(q: &mut Squeak, b: f32) {
    let step = b * 2.0;
    let u = step.rem_euclid(1.0);
    let left = (step.floor() as i64).rem_euclid(2) == 0;
    // On its foot for the first third of a step, and in the air for the rest.
    let air = span(u, 0.30, 0.70);
    let down = (1.0 - span(u, 0.0, 0.30)) * span(u, 0.0, 0.06);
    q.hop = 0.17 * 4.0 * air * (1.0 - air);
    q.squash = 1.0 - 0.15 * down + 0.07 * (air * PI).sin();
    q.tip = -0.26;
    q.bend = 0.10 + 0.08 * down;
    q.nod = -0.16 + 0.10 * down;
    q.ears = -0.55 - 0.35 * (air * PI).sin();
    // One leg reaches while the other's behind, and they change over in the air.
    let swing = |ahead: bool| {
        let (from, to) = if ahead { (1.0, -0.95) } else { (-0.95, 1.0) };
        lerp(from, to, smooth(span(u, 0.05, 0.95)))
    };
    let leg = |ahead: bool| {
        let s = swing(ahead);
        Leg { swing: s, splay: 0.05, knee: if ahead { 0.25 + 0.3 * down } else { 0.4 + 1.3 * (u * PI).sin() }, tap: if s < -0.3 { 0.5 } else { -0.2 } }
    };
    q.legs = [leg(left), leg(!left)];
    let arm = |ahead: bool| {
        let k = 0.5 + 0.5 * swing(ahead);
        paw([0.27, 0.36, 0.14], [0.6, -0.4, 1.0], FIST).toward(paw([0.13, 0.62, -0.30], [1.0, -1.0, 0.2], FIST), k)
    };
    paws::arms_of(q, [arm(!left), arm(left)]);
    q.twist = 0.16 * swing(left);
    q.yaw = -q.twist;
    q.tail = 0.5 * (b * TAU).sin();
}

/// `q`, afloat: its limbs loose, and what's left of the song in its head.
fn adrift(q: &mut Squeak, n: u32, t: f32, b: f32) {
    let w = |k: u32, times: f32| wiggle(n * 17 + k, t, times);
    q.legs = [Leg { swing: 0.35 + 0.35 * w(1, 0.5), splay: 0.30, knee: 0.75 + 0.3 * w(2, 0.4), tap: 0.4 }, Leg { swing: 0.10 + 0.35 * w(3, 0.5), splay: 0.34, knee: 0.6 + 0.3 * w(4, 0.4), tap: 0.4 }];
    let arm = |k: u32| paw([0.46 + 0.05 * w(k, 0.5), 0.70 + 0.14 * w(k + 1, 0.4), -0.14 + 0.08 * w(k + 2, 0.5)], [0.3, -1.0, 0.3], OPEN);
    paws::arms_of(q, [arm(5), arm(8)]);
    q.nod = 0.06 * (b * TAU).cos();
    q.ears = 0.25 + 0.4 * w(11, 0.7);
    q.tail = w(12, 0.6);
}
