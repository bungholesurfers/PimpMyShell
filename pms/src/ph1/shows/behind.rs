//! BEHIND THE VIDEO: a making-of, in one shot. Something knocks the video from behind, and it rocks, because it's a flat: plywood and pine, stood
//! up in a black studio. We go round the back: two braces hold it up, each with its sandbag, and where the third should be there's Walt. It
//! comes down on his head; he heaves it back on a beat, which is the cut; and round the front the next video's on it as he drops his end.
//!
//! Raw plywood, black stencils, orange sandbags, and the song's name in blue by brush. Besides the work light there's only the video's own,
//! round the edges.
//!
//! Meters: the flat's front is at z 0 and faces -z, four wide and three tall; behind it is +z.

use std::f32::consts::{PI, TAU};

use pms_draw::solid::{Cam, Face, Mat, Mesh, Rgb, Sheet, V3, add, color, cross, dot, mul, norm, sub};

use super::super::house::Span;
use super::super::live::{self, Camera, Dot, Shot, drum, lamp, looks, onto, quad, rod};
use super::super::look::{LOUD, logo, wrapped};
use super::super::place::walt;
use super::super::show::{News, Show};
use crate::feed::fonts::{CONDENSED, Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, hop, lerp, out, rung, smooth, span, wiggle};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::letters::{Word, from_the_right, word};
use crate::feed::motion::sheet::clouds;
use crate::feed::motion::{How, Stage, faint};
use crate::feed::pic::mix;
use crate::feed::sans;
use crate::feed::shape::{Map, P};
use crate::lang::ph1 as t;
use crate::mice::cast::{Level, built};
use crate::mice::paws::{self, FIST, OPEN, Paw, paw};
use crate::mice::{Detail, Leg, Mouse, Prop, rest};

// --- When ------------------------------------------------------------------------------------------------------------------------------------

/// When it's on, in seconds from the cut; and from when till when the flat's front can't be seen.
const BEFORE: f32 = 1.6;
const AFTER: f32 = 5.1;
const HIDDEN: (f32, f32) = (-0.32, 3.66);
/// When it's knocked from behind, for us to go and see why.
const KNOCK: f32 = -1.52;
/// When Walt puts his back into it: on the beat that's nearest. By then it's been on his head for a beat or a few. How long it takes to come
/// down, and how long he yawns before it does.
const HEAVE: f32 = 2.2;
const FALL: f32 = 0.42;
const YAWN: f32 = 0.62;
/// How far over it is when it's on his head.
const RESTS: f32 = 0.40;
/// When he drops his end of it: on the beat that's nearest too, if that's near enough. And how far it was up, as it leans.
const DROP: f32 = 4.42;
const HELD: f32 = -0.10;
/// When the flat's still again, and square to us; there's nothing to draw from then on.
const SQUARE: f32 = 4.96;

// --- What there is ---------------------------------------------------------------------------------------------------------------------------

/// The flat: half its width, how tall it is, how far its foot is off the floor, how thick its plywood is and how deep its frame.
const HALF: f32 = 2.0;
const TALL: f32 = 3.0;
const FOOT: f32 = 0.09;
const THICK: f32 = 0.03;
const DEEP: f32 = 0.10;
const TIMBER: f32 = 0.11;
/// How much of a circle's degrees the camera sees, up and down; and how far off that has the flat fill the picture.
const FOV: f32 = 40.0;

/// The back's picture: how many of its pixels a meter is, and its size. The stills it's had on it so far are under it.
const FINE: f32 = 256.0;
const BACK: (usize, usize) = (1024, 768);
const SHEET: (usize, usize) = (1024, 960);
const STILL: (usize, usize) = (256, 192);

const PINE: Rgb = [226, 186, 128];
const EDGE: Rgb = [238, 212, 164];
const SPRAY: Rgb = [24, 20, 22];
const BLUE: Rgb = [16, 74, 222];
const ORANGE: Rgb = [226, 84, 26];
const BULB: Rgb = [255, 214, 158];

/// The work light, up on its stand.
const WORK: V3 = [3.35, 3.05, 2.45];

/// The letters the stencil's cut in.
static STENCIL: Cast = Cast { role: "Behind the Video's stencil", cuts: &[Cut::new("Impact", 400, CONDENSED), Cut::new("Impact", 400, NORMAL), Cut::new("Arial", 900, NORMAL)], track: 0.0 };

/// The light a video gives: six columns of it by four rows, from its top left, each as light.
type Lit = [[f32; 3]; 24];

pub(in super::super) struct Behind {
    small: bool,
    studio: Mesh,
    /// The back of the flat, painted; and that being done, a little a picture, while it's still out of sight.
    back: Option<Sheet>,
    painting: Option<Painting>,
    /// What's on its front, as it was last seen; and the light of the video there was, and of the next one.
    front: Option<Sheet>,
    was: Option<Lit>,
    next: Option<Lit>,
    /// When he heaves and when he drops his end of it, once that's near enough to be settled, each with how long a beat was by then: a song's
    /// beat is found again every picture, and never comes out quite the same.
    heave: Option<(f32, f32)>,
    drop: Option<(f32, f32)>,
}

pub(in super::super) fn new(small: bool) -> Behind {
    Behind { small, studio: studio(small), back: None, painting: None, front: None, was: None, next: None, heave: None, drop: None }
}

impl Show for Behind {
    fn can(&self, _: &News) -> bool {
        true
    }

    fn span(&self, _: &News) -> Span {
        Span { before: BEFORE, after: AFTER, covers: HIDDEN }
    }

    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, t: f32, news: &News) {
        // Before it's knocked, and once it's straight, the video on the flat is all there is to see, just as it is.
        if t < KNOCK || t >= SQUARE {
            if t >= SQUARE {
                (self.back, self.painting, self.front, self.was, self.next, self.heave, self.drop) = (None, None, None, None, None, None, None);
            }
            return;
        }
        let seen = !(HIDDEN.0..HIDDEN.1).contains(&t);
        if seen {
            let light = light_of(s);
            if t < 0.0 { self.was = Some(light) } else { self.next = Some(light) }
            self.front = Some(live::screen(s));
        }
        // The heave's settled before he gets ready for it, and the drop while his end's still going up.
        let heave = settled(&mut self.heave, t, 2.4, news, |news| near(HEAVE, t, news));
        let (drop, _) = settled(&mut self.drop, t, 0.8, news, |news| near(DROP, t, news).clamp(DROP - 0.15, DROP + 0.15));
        let at = At::new(t, heave, drop, news, self.small);
        let light = self.light(&at, news);
        self.paint(t, news);
        self.film(s, camera, &at, &light, news);
    }
}

/// A picture's moment.
struct At {
    t: f32,
    /// Seconds since he heaved (less than 0 before), and since it came down on his head before that.
    since: f32,
    bonk: f32,
    /// How long a beat is, to go by.
    beat: f32,
    /// How far into its beat the song is, and how hard it's just been hit.
    far: f32,
    kick: f32,
    /// How the flat stands: tipped toward its back, and leaning to one side of it.
    tip: f32,
    lean: f32,
    /// How much of the studio's air is in the picture: none while the video's all of it.
    air: f32,
    cam: Cam,
}

impl Behind {
    /// The light on the flat's front, now: the one video's until he heaves, nothing for a moment, and the other's.
    fn light(&self, at: &At, news: &News) -> Lit {
        let k = 0.55 + 0.75 * at.kick + 0.35 * news.heat;
        if at.since < 0.0 {
            let was = self.was.unwrap_or_else(|| news.stills.last().map_or_else(|| made_up(news, 0), |(s, _)| light_in(s)));
            return was.map(|c| c.map(|v| v * k));
        }
        // It catches: up past itself, and back.
        let on = smooth(span(at.since, 0.16, 0.08)) * (1.0 + 0.9 * (-(at.since - 0.16).max(0.0) * 5.0).exp());
        // What's on it isn't known till it's seen, so it's made up; and it cuts, on a beat, as videos do, so that when it is known that's one more cut.
        let each = (0.8 / at.beat).ceil() * at.beat;
        let cut = (at.since / each).floor().clamp(0.0, 9.0);
        let (was, is) = (made_up(news, (cut as u32).max(1)), made_up(news, 1 + cut as u32));
        let (now, known) = (smooth(span(at.since, cut * each, 0.07)), self.next);
        let much = smooth(span(at.t, HIDDEN.1, 0.10));
        std::array::from_fn(|i| std::array::from_fn(|c| { let guess = lerp(was[i][c], is[i][c], now); lerp(guess, known.map_or(guess, |k| k[i][c]), much) * k * on }))
    }
}

/// When something's to be, and how long a beat is, as they're kept: worked out again (`when`) until it's so many seconds off, and then not.
fn settled(kept: &mut Option<(f32, f32)>, t: f32, off: f32, news: &News, when: impl Fn(&News) -> f32) -> (f32, f32) {
    match *kept {
        Some(it) if t > it.0 - off => it,
        _ => *kept.insert((when(news), beat_of(news))),
    }
}

/// How long a beat is, to go by: a slow song's is halved, so that one's always near.
fn beat_of(news: &News) -> f32 {
    let beat = if news.beat.is_finite() { news.beat.clamp(0.25, 1.5) } else { 0.5 };
    if beat > 0.8 { beat / 2.0 } else { beat }
}

/// The beat that's nearest to `when`, from what's known of them at `t`.
fn near(when: f32, t: f32, news: &News) -> f32 {
    let (beat, far) = (beat_of(news), news.cue.far.clamp(0.0, 1.0) * news.beat.clamp(0.25, 1.5));
    let last = t - if far.is_finite() { far } else { 0.0 };
    last + ((when - last) / beat).round() * beat
}

/// How much brighter than it is a dark video's light is taken to be, so that there's something to see by.
fn evened(mut l: Lit) -> Lit {
    let most = l.iter().flatten().fold(0.0f32, |a, b| a.max(*b));
    let k = (0.62 / most.max(1e-3)).clamp(0.8, 5.0);
    for c in &mut l {
        // And more of its color than it has: what's next to raw wood looks gray otherwise.
        let gray = (c[0] + c[1] + c[2]) / 3.0;
        *c = c.map(|v| (gray + (v - gray) * 1.7).max(0.0) * k + 0.012);
    }
    l
}

/// The same, each of its places with some of what's next to it: light's never square.
fn softer(l: &Lit) -> Lit {
    let cell = |x: i32, y: i32| l[(y.clamp(0, 3) * 6 + x.clamp(0, 5)) as usize];
    std::array::from_fn(|i| {
        let (x, y) = (i as i32 % 6, i as i32 / 6);
        let mut sum = [0.0f32; 3];
        for (dx, dy, k) in [(0, 0, 0.32), (-1, 0, 0.12), (1, 0, 0.12), (0, -1, 0.22), (0, 1, 0.22)] {
            let c = cell(x + dx, y + dy);
            (0..3).for_each(|i| sum[i] += c[i] * k);
        }
        sum
    })
}

/// What light what's on the stage gives.
fn light_of(s: &Stage) -> Lit {
    let (w, h, px) = (s.w, s.h, s.pixels().as_chunks::<4>().0);
    let step = (w / 80).max(1);
    grid(w, h, step, |x, y| px[y * w + x])
}

/// And a still.
fn light_in(s: &crate::feed::motion::sheet::Sheet) -> Lit {
    grid(s.w.max(1), s.h.max(1), (s.w / 80).max(1), |x, y| s.px.get(y * s.w + x).copied().unwrap_or_default())
}

fn grid(w: usize, h: usize, step: usize, of: impl Fn(usize, usize) -> [u8; 4]) -> Lit {
    let mut sum = [[0.0f32; 3]; 24];
    let mut n = [0.0f32; 24];
    for y in (step / 2..h).step_by(step) {
        for x in (step / 2..w).step_by(step) {
            let i = (y * 4 / h).min(3) * 6 + (x * 6 / w).min(5);
            let p = of(x, y);
            (0..3).for_each(|c| sum[i][c] += (f32::from(p[2 - c]) / 255.0).powi(2));
            n[i] += 1.0;
        }
    }
    evened(std::array::from_fn(|i| sum[i].map(|v| v / n[i].max(1.0))))
}

/// A video's light, where there's none to go by: two colors of stage light, one into the other.
fn made_up(news: &News, which: u32) -> Lit {
    const TWO: [[[f32; 3]; 2]; 5] = [[[0.75, 0.10, 0.42], [0.95, 0.52, 0.10]], [[0.05, 0.42, 0.80], [0.70, 0.12, 0.62]], [[0.85, 0.60, 0.14], [0.80, 0.14, 0.08]], [[0.06, 0.62, 0.50], [0.75, 0.74, 0.20]], [[0.32, 0.14, 0.86], [0.06, 0.56, 0.86]]];
    // (Never the same one twice running.)
    let two = TWO[((news.chance(40) * TWO.len() as f32) as usize + 2 * which as usize) % TWO.len()];
    std::array::from_fn(|i| {
        let k = (i % 6) as f32 / 5.0;
        std::array::from_fn(|c| lerp(two[0][c], two[1][c], k) * (0.7 + 0.5 * news.chance(60 + i as u32)))
    })
}

// --- How it goes -----------------------------------------------------------------------------------------------------------------------------

/// Through `keys` (when, what, and how fast it's changing then), at `t`: never a jerk.
fn through(keys: &[(f32, f32, f32)], t: f32) -> f32 {
    let (Some(first), Some(last)) = (keys.first(), keys.last()) else { return 0.0 };
    if t <= first.0 {
        return first.1;
    }
    for two in keys.windows(2) {
        let ((a, va, da), (b, vb, db)) = (two[0], two[1]);
        if t <= b {
            let (long, k) = (b - a, (t - a) / (b - a));
            let (k2, k3) = (k * k, k * k * k);
            return va * (2.0 * k3 - 3.0 * k2 + 1.0) + da * long * (k3 - 2.0 * k2 + k) + vb * (3.0 * k2 - 2.0 * k3) + db * long * (k3 - k2);
        }
    }
    last.1
}

impl At {
    fn new(t: f32, (heave, beat): (f32, f32), drop: f32, news: &News, set: bool) -> At {
        let since = t - heave;
        // It's on his head for a beat or a few: about as long as it takes to see him under it, and then to see that that's all.
        let bonk = since + (0.80 / beat).round().max(1.0) * beat;
        let still = 1.0 - smooth(span(t, SQUARE - 0.34, 0.30));
        // It's knocked.
        let mut tip = 0.115 * rung(t - KNOCK, 2.3, 3.6) * if t < KNOCK { 0.0 } else { 1.0 - (-(t - KNOCK) * 40.0).exp() };
        let mut lean = -0.034 * rung(t - KNOCK - 0.05, 1.7, 3.4);
        // It comes down as a tree does, slow and then not; he's a soft thing to land on; and it goes back all at once.
        tip += RESTS * span(bonk, -FALL, FALL).powf(2.3) * (1.0 - shove(since));
        if bonk > 0.0 && since < 0.0 {
            tip -= 0.050 * (-bonk * 9.0).exp() * (bonk * 4.2 * TAU).sin() * (1.0 - shove(since));
        }
        if since >= 0.0 {
            // Past upright, and to and fro.
            tip -= 0.100 * (-since * 4.6).exp() * (since * 2.5 * TAU).sin();
            lean += 0.014 * (-since * 4.0).exp() * (since * 3.1 * TAU).sin();
        }
        // His end's up off the floor as we come round to the front of it. It drops, and bounces, twice.
        let down = t - drop;
        lean += HELD * if down < 0.0 { smooth(span(t, 3.74, 0.32)) * (1.0 - span(down, -0.17, 0.17).powi(2)) } else { 0.20 * (-down * 8.0).exp() * (down * TAU * 2.9).sin().abs() };
        if down > 0.0 {
            tip -= 0.030 * (-down * 7.0).exp() * (down * 3.4 * TAU).sin();
        }
        (tip, lean) = (tip * still, lean * still);
        At { t, since, bonk, beat, far: news.cue.far.clamp(0.0, 1.0), kick: news.cue.kick.clamp(0.0, 1.0), tip, lean, air: smooth(span(t, -1.25, 0.75)) * (1.0 - smooth(span(t, SQUARE - 0.65, 0.60))), cam: seen_from(t, since, bonk, down, set) }
    }

    /// Where a place on the flat is: across it, up from its foot, and back from its front.
    fn on(&self, x: f32, y: f32, z: f32) -> V3 {
        let ((s, c), (ls, lc)) = (self.tip.sin_cos(), self.lean.sin_cos());
        // It leans on the end that has its braces.
        let (x, y) = (x - HALF, y);
        let (x, y) = (x * lc - y * ls, y * lc + x * ls);
        [x + HALF, FOOT + y * c - z * s, z * c + y * s]
    }

    fn way(&self, v: V3) -> V3 {
        norm(sub(self.on(v[0], v[1], v[2]), self.on(0.0, 0.0, 0.0)))
    }

    /// A slab of it, from `lo` to `hi`, each of its sides but the one that's against the plywood.
    fn slab(&self, lo: V3, hi: V3, c: Mat, id: u16, out: &mut Mesh) {
        let p = |i: usize| self.on(if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] });
        for (four, n) in [([4, 5, 7, 6], [0.0, 0.0, 1.0]), ([0, 4, 6, 2], [-1.0, 0.0, 0.0]), ([1, 5, 7, 3], [1.0, 0.0, 0.0]), ([2, 3, 7, 6], [0.0, 1.0, 0.0]), ([0, 1, 5, 4], [0.0, -1.0, 0.0])] {
            out.push(Face { id, ..quad(four.map(p), self.way(n), c) });
        }
    }
}

/// How far he's got with putting it back, 0 to 1, `since` it's to be there: slow to go, and then it's gone.
fn shove(since: f32) -> f32 {
    span(since, -0.16, 0.16).powf(2.2)
}

/// Where we are. We go to the right all the way, and once round. Behind it we're as far off as has all that's written there title safe, till he's
/// put it back; but there's less on a `set`'s, which is seen whole.
fn seen_from(t: f32, since: f32, bonk: f32, down: f32, set: bool) -> Cam {
    let round = through(&[(-1.12, 0.0, 0.0), (0.22, 152.0, 34.0), (0.75, 163.0, 14.0), (2.70, 200.0, 30.0), (3.20, 226.0, 42.0), (3.70, 246.0, 62.0), (3.98, 276.0, 150.0), (4.90, 360.0, 0.0)], t).to_radians();
    let (s, c) = round.sin_cos();
    let front = TALL / 2.0 / (FOV / 2.0).to_radians().tan();
    // Round the ends of the flat close, and further off behind it.
    let behind = smooth((0.5 - c) / 1.2);
    // And closer to him, a little for the look on his face, and again for good.
    // (Any further off than that and he'd be so small that he's built with fewer faces, which shows.)
    let (far, little, from) = if set { (5.0, 0.55, 2.4) } else { (5.24, 0.05, 2.25) };
    let (look, good) = (smooth(span(bonk, 0.04, 0.42)), smooth(span(t, from, 3.15 - from)));
    let near = (little * look + (1.0 - little) * good) * (1.0 - smooth(span(t, 3.8, 0.5)));
    let reads = if set { 0.0 } else { behind * (1.0 - good) };
    // Round the front, we've an eye on his end of it till it's down.
    let aside = smooth(span(t, 3.84, 0.30)) * (1.0 - smooth(span(down, 0.0, 0.42).max(span(t, 4.50, 0.40))));
    let deep = lerp(front, lerp(far, 5.0, good) - 0.95 * near, behind) + 1.05 * aside;
    let hand = behind * (1.0 - smooth(span(t, 3.9, 0.5)));
    let hit = |t: f32, k: f32| if t > 0.0 { k * (-t * 7.0).exp() * (t * 8.0 * TAU).sin() } else { 0.0 };
    let shake = hit(since, 0.045) + hit(bonk, 0.022) + hit(down, 0.030) * (1.0 - smooth(span(t, SQUARE - 0.2, 0.2)));
    let middle = FOOT + TALL / 2.0;
    let eye = [2.92 * s + 0.030 * hand * wiggle(3, t, 1.3), middle - 0.22 * behind - 0.10 * near + 0.025 * hand * wiggle(4, t, 1.1), -deep * c];
    let to_him = if set { 0.24 } else { 0.08 } * look * (1.0 - smooth(span(since, 0.0, 0.8)));
    let to = [-0.60 * near - 0.62 * aside - to_him + 0.030 * hand * wiggle(5, t, 1.6), middle - 0.10 * behind - 0.20 * near - 0.42 * aside + 0.05 * reads + 0.022 * hand * wiggle(6, t, 1.4) + shake, 0.0];
    looks(eye, to, FOV).rolled(0.010 * hand * wiggle(7, t, 0.9))
}

// --- The picture -----------------------------------------------------------------------------------------------------------------------------

impl Behind {
    fn film(&mut self, s: &mut Stage, camera: &mut Camera, at: &At, light: &Lit, news: &News) {
        s.ground([5, 5, 8]);
        let mut moving = Mesh::new();
        flat(at, self.small, &mut moving);
        braces(at, self.small, &mut moving);
        if !self.small {
            stacked(news.stills.len(), &mut moving);
        }
        let walt = him(at, news);
        // The work light, and the video's: its own from six places on it, forward; and what of it gets round to Walt.
        let mut lamps = vec![lamp(WORK, [-0.3, 1.2, 0.0], BULB, 1.85, 56.0, 16.0)];
        let of = |cells: &[usize]| -> [f32; 3] { std::array::from_fn(|c| cells.iter().map(|i| light[*i][c]).sum::<f32>() / cells.len().max(1) as f32) };
        let spot = |at: V3, to: V3, rgb: [f32; 3], wide: f32, reach: f32| pms_draw::solid::Spot { rgb, ..lamp(at, to, [255; 3], 1.0, wide, reach) };
        for (x, cells) in [(-1.35, [6, 7, 12, 13, 18, 19]), (1.35, [10, 11, 16, 17, 22, 23]), (0.0, [8, 9, 14, 15, 20, 21])] {
            lamps.push(spot([x, 1.05, -0.10], [x * 1.15, 0.0, -0.95], of(&cells).map(|v| v * 2.6), 86.0, 9.0));
        }
        lamps.push(spot([-3.3, 1.9, -0.7], [-1.5, 1.0, 0.7], of(&[0, 6, 12, 18]).map(|v| v * 1.5), 40.0, 5.0));
        lamps.push(spot([3.3, 1.9, -0.7], [1.6, 1.0, 0.9], of(&[5, 11, 17, 23]).map(|v| v * 1.2), 40.0, 5.0));
        let floor = |_: V3| [0.06, 0.045, 0.03];
        let ground = |_: V3| 0.0;
        let shot = Shot {
            cam: at.cam,
            fixed: &self.studio,
            moving,
            mice: vec![walt.clone()],
            around: [[0.10, 0.09, 0.11], [0.09, 0.09, 0.13], [0.12, 0.11, 0.12], [0.05, 0.05, 0.06], [0.17, 0.14, 0.13], [0.10, 0.10, 0.14]],
            sun: None,
            front: [0.40, 0.34, 0.30],
            floor: Some(&floor),
            shadow: Some(([14, 12, 15], &ground)),
            lamps,
            beams: 0,
            haze: 0.0,
            fog: Some((0.030 * at.air, [7, 6, 10])),
            screens: [self.front.as_ref(), self.back.as_ref()],
            dots: dust(at, light, news, self.small),
        };
        camera.film(s, &shot);
        self.shine(s, at, light, &walt);
        s.corners(0.30 * at.air);
    }

    /// The video's light in the air, past the edges of the flat; and over it, where it's the front we see.
    fn shine(&self, s: &mut Stage, at: &At, light: &Lit, him: &Mouse) {
        let (eye, ..) = at.cam.basis();
        let behind = smooth(eye[2] / 1.6 + 0.5);
        let on = |s: &Stage, x: f32, y: f32, z: f32| onto(&at.cam, s, at.on(x, y, z)).map(|(p, _)| p);
        let four = |s: &Stage, [x0, y0, x1, y1]: [f32; 4], z: f32| -> Option<Path> { Some(Path::of(vec![on(s, x0, y0, z)?, on(s, x1, y0, z)?, on(s, x1, y1, z)?, on(s, x0, y1, z)?])) };
        // (From the end there's nothing of it past the flat.)
        let ends = 1.0 - 0.88 * (-(eye[2] / 0.9).powi(2)).exp();
        let much = lerp(0.12 * at.air, 2.1, behind) * ends;
        let light = &softer(light);
        let cells = |s: &mut Stage, much: f32| {
            for (i, c) in light.iter().enumerate() {
                let (x, y) = ((i % 6) as f32, (i / 6) as f32);
                let side = |v: f32| v * 2.0 * HALF * 1.03 - HALF * 1.03;
                let up = |v: f32| TALL * 1.02 - v * TALL * 1.04;
                if let Some(p) = four(s, [side(x / 6.0), up(y / 4.0), side((x + 1.0) / 6.0), up((y + 1.0) / 4.0)], -0.12) {
                    s.glow.fill(&p, &Map::ID, c.map(|v| v * much));
                }
            }
        };
        // Behind it there's the haze it makes, a long way out from its edges; and that isn't even: a slice of the edge at a time, each brighter
        // and darker by itself.
        if behind >= 0.02 {
            cells(s, much * 1.5);
            const SLICES: usize = 46;
            for i in 0..SLICES {
                let k = i as f32 / SLICES as f32 * 14.0;
                let l = (0.5 + 0.5 * wiggle(100 + i as u32, at.t, 0.8)).powi(3) * 7.0 * behind * ends;
                let (x0, y0, x1, y1, cell) = if k < 4.0 {
                    (k - 2.0, TALL, k - 1.70, TALL + 0.10, ((k * 1.5) as usize).min(5))
                } else if k < 7.0 {
                    (HALF, 3.0 - (k - 4.0), HALF + 0.10, 2.7 - (k - 4.0), ((k - 4.0) / 0.75) as usize * 6 + 5)
                } else if k < 11.0 {
                    (2.0 - (k - 7.0), -0.08, 1.7 - (k - 7.0), 0.0, 18 + 5 - (((k - 7.0) * 1.5) as usize).min(5))
                } else {
                    (-HALF - 0.10, k - 11.0, -HALF, k - 10.7, (3 - (((k - 11.0) / 0.75) as usize).min(3)) * 6)
                };
                if let Some(p) = four(s, [x0, y0, x1, y1], -0.05) {
                    let c = light[cell.min(23)];
                    s.glow.fill(&p, &Map::ID, c.map(|v| v * l));
                }
            }
            s.glow.blur(44.0);
        }
        cells(s, much * lerp(1.0, 1.35, behind));
        // The air in front of it's full of it: seen from the end, it goes off that way until it's nothing.
        let side = (eye[0].abs() / 2.9).min(1.0).powi(6) * smooth((eye[2] + 1.1) / 1.1) * (1.0 - smooth((eye[2] - 0.6) / 2.0));
        if side > 0.01 {
            for i in 0..11 {
                let (z0, z1) = (-0.02 * (i * i) as f32 - 0.08 * i as f32, -0.02 * ((i + 1) * (i + 1)) as f32 - 0.08 * (i + 1) as f32);
                let k = (z0 * 1.5).exp() - 0.012;
                for row in 0..4 {
                    let c: [f32; 3] = std::array::from_fn(|c| (0..6).map(|i| light[row * 6 + i][c]).sum::<f32>() / 6.0);
                    let (y0, y1) = (TALL * (1.0 - row as f32 / 4.0) + 0.05, TALL * (0.75 - row as f32 / 4.0) + 0.05);
                    let p: Option<Vec<P>> = [(y0, z0), (y0, z1), (y1, z1), (y1, z0)].into_iter().map(|(y, z)| onto(&at.cam, s, [eye[0].signum() * 1.85, y, z]).map(|(p, _)| p)).collect();
                    if let Some(p) = p {
                        s.glow.fill(&Path::of(p), &Map::ID, c.map(|v| v * k * side * 1.15));
                    }
                }
            }
        }
        if behind < 0.02 {
            s.glow.blur(16.0);
            s.develop();
            return;
        }
        s.glow.blur(12.0);
        // What's in front of it is in its way.
        let keep = lerp(1.0, 0.016, behind);
        if let Some(p) = four(s, [-HALF, 0.0, HALF, TALL], if eye[2] > 0.0 { DEEP } else { 0.0 }) {
            s.glow.block(&p, &Map::ID, keep);
        }
        // Under it, along the floor.
        for i in 0..6 {
            let (x0, x1) = (HALF - i as f32 * 4.0 / 6.0, HALF - (i as f32 + 1.0) * 4.0 / 6.0);
            let c = light[18 + 5 - i];
            for (z0, z1, k) in [(-0.1, 0.14, 0.34), (0.14, 0.36, 0.11), (0.36, 0.75, 0.04)] {
                let p: Option<Vec<P>> = [[x0, 0.0, z0], [x1, 0.0, z0], [x1, 0.0, z1], [x0, 0.0, z1]].into_iter().map(|p| onto(&at.cam, s, p).map(|(p, _)| p)).collect();
                if let Some(p) = p {
                    s.glow.fill(&Path::of(p), &Map::ID, c.map(|v| v * k * behind));
                }
            }
        }
        s.glow.block(&outline(s, at, him), &Map::ID, lerp(1.0, 0.03, behind));
        for (p, r) in [([-0.42, 0.14, 0.66], 0.17), ([0.0, 0.12, BACKED], 0.34), ([HUNG[0], 0.12, BACKED], 0.34), ([HUNG[2], 0.12, BACKED], 0.34)] {
            if let Some((q, k)) = onto(&at.cam, s, p) {
                s.glow.block(&Path::ellipse(q, r * k, 0.7 * r * k), &Map::ID, lerp(1.0, 0.15, behind));
            }
        }
        // The work light, where we can see it: not through the flat.
        let over = eye[2] > 0.0 || { let k = eye[2] / (eye[2] - WORK[2]); (eye[0] + (WORK[0] - eye[0]) * k).abs() > HALF + 0.1 };
        if over && let Some((p, k)) = onto(&at.cam, s, WORK) && p.0 > -60.0 && p.0 < s.wide() + 60.0 {
            s.glow.spot(p, 260.0, [0.30, 0.19, 0.08]);
            s.glow.spot(p, 1.0 * k, [1.6, 1.25, 0.8]);
            s.glint(p, 150.0, 4, 0.12, [0.9, 0.74, 0.5]);
        }
        s.develop();
    }
}

/// The flat: a picture in front, plywood behind, and the frame it's nailed to.
fn flat(at: &At, small: bool, out: &mut Mesh) {
    let p = |x: f32, y: f32, z: f32| at.on(x, y, z);
    let (h, t) = (HALF, TALL);
    let (w, tall) = if small { (64, 48) } else { (640, 480) };
    out.push(quad([p(-h, 0.0, 0.0), p(h, 0.0, 0.0), p(h, t, 0.0), p(-h, t, 0.0)], at.way([0.0, 0.0, -1.0]), color([12, 12, 16]).unlit().shows(0, [0, 0, w, tall], false)));
    let (bw, bh) = if small { (128, 96) } else { (BACK.0 as u16, BACK.1 as u16) };
    out.push(quad([p(h, 0.0, THICK), p(-h, 0.0, THICK), p(-h, t, THICK), p(h, t, THICK)], at.way([0.0, 0.0, 1.0]), color([255; 3]).shows(1, [0, 0, bw, bh], false)));
    // The plywood's edges.
    for (a, b, n) in [((-h, 0.0), (h, 0.0), [0.0, -1.0, 0.0]), ((-h, t), (h, t), [0.0, 1.0, 0.0]), ((-h, 0.0), (-h, t), [-1.0, 0.0, 0.0]), ((h, 0.0), (h, t), [1.0, 0.0, 0.0])] {
        out.push(quad([p(a.0, a.1, 0.0), p(b.0, b.1, 0.0), p(b.0, b.1, THICK), p(a.0, a.1, THICK)], at.way(n), color(EDGE)));
    }
    // (On a set its depth would only be a broken line.)
    let (m, deep) = (TIMBER, if small { THICK + 0.01 } else { DEEP });
    let pine = |k: f32| color(PINE.map(|v| (f32::from(v) * k) as u8));
    at.slab([-h, 0.0, THICK], [-h + m, t, deep], pine(0.97), 21, out);
    at.slab([h - m, 0.0, THICK], [h, t, deep], pine(1.0), 22, out);
    at.slab([-h + m, 0.0, THICK], [h - m, m, deep], pine(0.90), 24, out);
    at.slab([-h + m, t - m, THICK], [h - m, t, deep], pine(1.02), 25, out);
    if small {
        return;
    }
    at.slab([-m / 2.0, m, THICK], [m / 2.0, t - m, deep], pine(0.93), 23, out);
    // A piece of ply over each corner, and the plate a brace is hung on, three of them.
    for (x, y, sx, sy) in [(-h, 0.0, 1.0, 1.0), (h, 0.0, -1.0, 1.0), (-h, t, 1.0, -1.0), (h, t, -1.0, -1.0)] {
        let (a, b, c) = (p(x + 0.012 * sx, y + 0.012 * sy, DEEP + 0.012), p(x + 0.36 * sx, y + 0.012 * sy, DEEP + 0.012), p(x + 0.012 * sx, y + 0.36 * sy, DEEP + 0.012));
        out.push(Face { id: 26, ..quad([a, b, c, c], at.way([0.0, 0.0, 1.0]), color([206, 160, 100])) });
    }
    for x in HUNG {
        at.slab([x - 0.045, BRACED - 0.16, DEEP], [x + 0.045, BRACED + 0.10, DEEP + 0.02], color([92, 96, 108]), 27, out);
    }
}

/// The ones that are done with, against the wall: the last few videos there were, the newest nearest the front; or the backs of some, where there
/// haven't been that many.
fn stacked(stills: usize, out: &mut Mesh) {
    for i in 0..STACKED {
        let (z, turned, back) = (-5.2 + 2.5 * i as f32, 0.10 * (chance(i as u32, 51) - 0.5), 0.75 + 0.25 * chance(i as u32, 52));
        let x = -7.35 + 0.16 * (i % 2) as f32;
        let p = |across: f32, up: f32, off: f32| [x + off - back * up / TALL + turned * across, up * 0.97 + 0.02, z + across];
        let shown = if i < stills.min(STACKED) { color([255; 3]).shows(1, [(i * STILL.0) as u16, BACK.1 as u16, STILL.0 as u16, STILL.1 as u16], false) } else { color([190, 146, 92]) };
        out.push(Face { id: 60 + i as u16, ..quad([p(-1.9, 0.0, 0.0), p(1.9, 0.0, 0.0), p(1.9, TALL, 0.0), p(-1.9, TALL, 0.0)], [1.0, 0.2, 0.0], shown) });
        for (a, b, n) in [((-1.9, TALL), (1.9, TALL), [0.0, 1.0, 0.0]), ((-1.9, 0.0), (-1.9, TALL), [0.0, 0.0, -1.0]), ((1.9, 0.0), (1.9, TALL), [0.0, 0.0, 1.0])] {
            out.push(Face { id: 70 + i as u16, ..quad([p(a.0, a.1, 0.0), p(b.0, b.1, 0.0), p(b.0, b.1, -0.10), p(a.0, a.1, -0.10)], n, color(PINE)) });
        }
    }
}

/// How many of those there's room for.
const STACKED: usize = 4;

/// Where the braces are, or should be, across the flat; how high they're hung, and how far back their feet are.
const HUNG: [f32; 3] = [HALF - TIMBER / 2.0, 0.0, -HALF + TIMBER / 2.0];
const BRACED: f32 = 2.42;
const BACKED: f32 = 1.42;

fn braces(at: &At, small: bool, out: &mut Mesh) {
    // Everything on the floor jumps as it lands on him, and as he heaves.
    let jump = |k: f32| k * (hop(span(at.since, 0.0, 0.24)) + 0.45 * hop(span(at.bonk, 0.0, 0.20)));
    let id = |m: Mesh, id: u16, out: &mut Mesh| out.extend(m.into_iter().map(|f| Face { id, ..f }));
    for (i, x) in HUNG.into_iter().take(2).enumerate() {
        // Its foot's shoved along the floor, bag and all, as the flat comes over.
        let top = at.on(x, BRACED, DEEP + 0.03);
        let long = (BACKED - DEEP - 0.03).hypot(BRACED + FOOT - 0.07);
        let foot = [x, 0.07 + jump(0.05), top[2] + (long * long - (top[1] - 0.07).powi(2)).max(0.0).sqrt()];
        id(rod(top, foot, if small { 0.055 } else { 0.034 }, color([236, 198, 140])), 30 + i as u16, out);
        sack([x, jump(0.09), foot[2] - 0.04], 0.12 * (i as f32 * 2.0 - 1.0), small, 32 + i as u16, out);
    }
    // The third's sandbag, with nothing to hold down.
    sack([HUNG[2] + 0.02, jump(0.07), BACKED + 0.06], 0.7, small, 34, out);
    if small {
        return;
    }
    // The tin it was painted out of.
    let tin = [-0.42, jump(0.06), 0.66];
    id(drum(tin, 0.125, 0.25, 18, color([196, 200, 208]), color([120, 124, 132])), 36, out);
    id(drum(add(tin, [0.0, 0.05, 0.0]), 0.128, 0.13, 18, color(BLUE), color(BLUE)), 36, out);
    out.extend(drum(add(tin, [0.0, 0.25, 0.0]), 0.105, 0.004, 18, color(BLUE), color([30, 84, 226])));
    let over = add(tin, [-0.16, 0.285 + jump(0.08), 0.02]);
    id(rod(over, add(over, [0.22, 0.005, 0.03]), 0.013, color([214, 60, 40])), 37, out);
    id(rod(add(over, [0.21, 0.0, 0.03]), add(over, [0.27, 0.0, 0.035]), 0.030, color([170, 174, 182])), 37, out);
    id(rod(add(over, [0.27, 0.0, 0.035]), add(over, [0.37, -0.012, 0.045]), 0.028, color(BLUE)), 37, out);
}

/// A sandbag: two halves, over whatever it's to hold down, and the strap it's carried by.
fn sack(at: V3, turned: f32, small: bool, id: u16, out: &mut Mesh) {
    let (s, c) = turned.sin_cos();
    let to = |p: V3| add(at, [p[0] * c + p[2] * s, p[1], p[2] * c - p[0] * s]);
    let put = |m: Mesh, id: u16, out: &mut Mesh| out.extend(m.into_iter().map(|f| Face { id, ..f }));
    for side in [-1.0f32, 1.0] {
        put(pillow(|p| to([p[0] * 0.175 + side * 0.195, 0.085 + p[1] * (0.085 - 0.02 * p[0] * side) + 0.02 * side * p[0], p[2] * 0.225]), if small { 6 } else { 20 }), id, out);
    }
    if small {
        return;
    }
    for x in [-0.10f32, 0.10] {
        put(rod(to([x, 0.115, -0.23]), to([x, 0.185, 0.0]), 0.017, color([26, 22, 26])), id + 10, out);
        put(rod(to([x, 0.185, 0.0]), to([x, 0.115, 0.23]), 0.017, color([26, 22, 26])), id + 10, out);
    }
    let loop_at = |k: f32| to([lerp(-0.10, 0.10, k), 0.185 + 0.11 * (k * PI).sin(), 0.03]);
    for i in 0..6 {
        put(rod(loop_at(i as f32 / 6.0), loop_at((i + 1) as f32 / 6.0), 0.015, color([26, 22, 26])), id + 10, out);
    }
}

/// Something stuffed, from -1 to 1 each way, `n` round: square, with its edges and corners taken off. `to` says where each point of it goes.
fn pillow(to: impl Fn(V3) -> V3, n: usize) -> Mesh {
    let rows = (n / 2).max(3);
    let bent = |v: f32, e: f32| v.signum() * v.abs().powf(e);
    let p = |i: usize, j: usize| {
        let ((sl, cl), (sa, ca)) = ((PI * j as f32 / rows as f32 - PI / 2.0).sin_cos(), (TAU * i as f32 / n as f32).sin_cos());
        let out = bent(cl.max(0.0), 0.62);
        to([bent(sa, 0.55) * out, bent(sl, 0.9), bent(ca, 0.55) * out])
    };
    let mid = to([0.0; 3]);
    let mut out = Mesh::with_capacity(n * rows);
    for j in 0..rows {
        for i in 0..n {
            let pts = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)];
            let toward = sub(mul(pts.iter().fold([0.0; 3], |a, q| add(a, *q)), 0.25), mid);
            out.push(quad(pts, toward, color(ORANGE)));
        }
    }
    out
}

/// All that's seen of him, as one shape: every facet of him that's toward us, wound the same way, so that where they lie over each other it's
/// still him. He's built with fewer than he's drawn with, each a little bigger, which comes to the same as far as light can tell.
fn outline(s: &Stage, at: &At, him: &Mouse) -> Path {
    let (eye, ..) = at.cam.basis();
    let (level, more) = if s.small() { (Level::Low, 0.0) } else { (Level::Hero, 0.012 * him.pose.scale) };
    let mut out = Path::default();
    for f in built(him, level, false) {
        if dot(f.n, sub(eye, f.pts[0])) <= 0.0 {
            continue;
        }
        let mid = mul(f.pts.iter().fold([0.0; 3], |a, p| add(a, *p)), 0.25);
        let run: Option<Vec<P>> = f.pts.iter().map(|p| { let out = sub(*p, mid); onto(&at.cam, s, add(*p, mul(out, more / live::length(out).max(1e-4)))).map(|(p, _)| p) }).collect();
        let Some(mut run) = run else { continue };
        if (run[2].0 - run[0].0) * (run[3].1 - run[1].1) < (run[2].1 - run[0].1) * (run[3].0 - run[1].0) {
            run.reverse();
        }
        out.runs.push(run);
    }
    out
}

/// Walt, in place of a brace.
fn him(at: &At, news: &News) -> Mouse {
    let w = walt([-1.32, 0.0, 0.70], PI + 0.50);
    let mut q = rest(w.at, w.facing);
    q.scale = w.scale;
    // One time in two he isn't yawning: he's gone to sleep.
    let dozes = news.chance(77) < 0.5;
    let struck = |t: f32, stiff: f32| if t > 0.0 { (-t * stiff).exp() * (t / 0.03).min(1.0) } else { 0.0 };
    let (bonk, hit) = (struck(at.bonk, 6.0), struck(at.since, 6.5));
    // Against it, off it, and back into it with all he has: he meets it on the beat.
    let gone = smooth(span(at.bonk, -FALL - 0.22, 0.46));
    let back = if at.since >= 0.0 { 1.0 } else { 1.0 - gone * (1.0 - shove(at.since)) };
    // Under it: from when it lands till he's got it off him. He gets down to it before he goes.
    let under = if at.bonk > 0.0 { 1.0 - shove(at.since) } else { 0.0 };
    let crouch = smooth(span(at.since, -0.30, 0.16)) * (1.0 - shove(at.since));
    q.tip = lerp(if dozes { -0.10 } else { 0.0 }, 0.32, back) - 0.06 * under + 0.10 * hit * (at.since.max(0.0) * 2.4 * TAU).cos();
    q.squash = 1.0 - 0.012 * (at.t * 1.9).sin() - 0.16 * hit - 0.15 * bonk - 0.09 * under - 0.08 * crouch;
    q.bend = 0.06 * (1.0 - back) - 0.02 + 0.16 * under + 0.06 * crouch;
    // One foot keeps time: its toes are up before each beat, and down on it.
    let up = smooth(span(at.far, 0.42, 0.40)) * (1.0 - span(at.far, 0.90, 0.10));
    q.legs = [Leg { swing: 0.42, splay: 0.20, knee: 0.10, tap: -0.75 * up * back }, Leg { swing: 0.18, splay: 0.12, knee: 0.18, tap: 0.0 }];
    // He yawns with all of him.
    let yawn = if dozes { 0.0 } else { smooth(span(at.bonk, -FALL - YAWN, 0.52)) * if at.bonk < 0.0 { 1.0 } else { 0.0 } };
    q.jaw = 0.95 * yawn + 0.30 * bonk;
    q.squash += 0.07 * yawn;
    q.nod = 0.04 + 0.12 * back + 0.05 * (-at.far * 5.0).exp() * back - 0.26 * yawn + 0.42 * bonk - 0.34 * under * smooth(span(at.bonk, 0.16, 0.20)) + 0.22 * hit;
    q.ears = (-0.10 - 0.25 * yawn - 0.90 * under + 0.25 * hit * (at.since.max(0.0) * 30.0).cos() - 0.5 * hit).clamp(-1.0, 1.0);
    // He looks straight ahead but for when it's on his head, and when he's done and sees there's somebody there; and it's no concern of his.
    let (eye, ..) = at.cam.basis();
    let to = sub(eye, add(w.at, [0.0, 0.84 * w.scale, 0.0]));
    let round = (-to[0]).atan2(-to[2]) - w.facing;
    let round = (round + PI).rem_euclid(TAU) - PI;
    let stuck = smooth(span(at.bonk, 0.24, 0.16)) * (1.0 - smooth(span(at.since, -0.12, 0.12)));
    let looks = stuck.max(smooth(span(at.t.min(at.since + HEAVE), HEAVE + 0.55, 0.40)));
    q.yaw = round.clamp(-1.25, 1.25) * looks;
    q.tilt = 0.07 * looks + 0.05 * stuck;
    // As we go by, his chin goes up, a little: that's all the hello there is.
    q.nod -= 0.17 * hop(span(at.t, 3.22, 0.42));
    let wink = |t: f32| 1.0 - (t / 0.13).powi(2).min(1.0);
    q.blink = hit.max(wink(at.t - 3.30)).max(if at.since < -0.2 { wink(at.bonk - 0.58) } else { 0.0 }).max(yawn).max(1.0 - span(at.bonk - 0.03, 0.0, 0.05).max(if at.bonk < 0.0 { 1.0 } else { 0.0 })).min(1.0);
    // It's round to one side of him, along the floor.
    q.tail = 2.1 + 0.25 * (at.t * 1.3).sin();
    if dozes && at.bonk < 0.03 {
        q.blink = 1.0;
        q.nod += (0.16 + 0.05 * (at.t * 1.4).sin()) * back + 0.50 * (1.0 - back);
        q.legs[0].tap = 0.0;
        q.ears -= 0.25;
    }
    // His arms: folded; up, for a yawn; out, when it lands; behind him, to push; and folded.
    let on = |a: [Paw; 2], b: [Paw; 2], k: f32| [a[0].toward(b[0], k), a[1].toward(b[1], k)];
    let folded = [paw([-0.07, 0.500, -0.270], [0.9, -0.9, -0.4], FIST), paw([-0.06, 0.560, -0.310], [0.9, -0.9, -0.4], FIST)];
    let mut arms = on(folded, arms_up(), yawn);
    if at.bonk >= 0.0 {
        let out = [paw([0.46, 0.44, -0.12], [0.6, 1.0, 0.0], OPEN), paw([0.44, 0.47, -0.16], [0.6, 1.0, 0.0], OPEN)];
        arms = on(if dozes { folded } else { arms_up() }, out, smooth(span(at.bonk, 0.0, 0.09)));
        arms = on(arms, [paw([0.38, 0.42, 0.10], [1.0, 0.0, 0.4], OPEN); 2], smooth(span(at.since, -0.30, 0.20)));
        arms = on(arms, folded, smooth(span(at.since, 0.26, 0.30)));
    }
    paws::arms_of(&mut q, arms);
    // His lids are half down, always, but for the moment after it lands.
    let wide = if at.since < 0.0 { span(at.bonk, 0.0, 0.03) * (1.0 - smooth(span(at.bonk, 0.20, 0.16))) } else { 0.0 };
    Mouse { pose: q, fur: w.fur, detail: Detail::Face, props: vec![Prop::FlatCap([206, 48, 38]), Prop::Lids(lerp(46.0, 0.0, wide) as u8)] }
}

/// His arms at the top of a yawn.
fn arms_up() -> [Paw; 2] {
    [paw([0.40, 0.90, -0.06], [1.0, 0.0, 0.0], FIST), paw([0.33, 0.96, -0.08], [1.0, 0.0, 0.0], FIST)]
}

/// What's in the air: a little always, and a lot of it off the top of the flat as he heaves.
fn dust(at: &At, light: &Lit, news: &News, small: bool) -> Vec<Dot> {
    let (eye, ..) = at.cam.basis();
    let mut out = Vec::new();
    if small {
        return out;
    }
    let lit = |c: [f32; 3], k: f32| -> Rgb { c.map(|v| ((v * k).max(0.0).sqrt().min(1.0) * 255.0) as u8) };
    let mean: [f32; 3] = std::array::from_fn(|c| light.iter().map(|l| l[c]).sum::<f32>() / 24.0);
    for i in 0..150u32 {
        let die = |k: u32| chance(news.seed ^ i, 300 + k);
        let p = [(die(0) - 0.5) * 7.0 + 0.3 * wiggle(i, at.t, 0.4), 0.2 + 3.4 * ((die(1) + at.t * 0.012 * (die(3) - 0.3)).rem_euclid(1.0)), lerp(-2.4, 3.2, die(2)) + 0.3 * wiggle(i + 900, at.t, 0.4)];
        let c = if p[2] < 0.0 { lit(mean, 0.9) } else { mix([0, 0, 0], BULB, 0.30 + 0.25 * die(4)) };
        out.push(Dot { at: p, r: 0.002 + 0.0035 * die(5), c });
    }
    if at.since > 0.0 && at.since < 1.6 {
        for i in 0..620u32 {
            let die = |k: u32| chance(news.seed.wrapping_add(i * 7), 400 + k);
            // Half of it's off the top edge, and the rest shaken out of the frame.
            let from = if i % 2 == 0 { [(die(0) - 0.5) * 4.0, FOOT + TALL + 0.02, 0.06] } else { [(die(0) - 0.5) * 4.0, FOOT + TALL * (0.25 + 0.75 * die(1)), DEEP] };
            let v = [(die(2) - 0.5) * 0.7, 0.55 * die(3), if i % 4 == 0 { -0.5 * die(4) } else { 0.75 * die(4) }];
            // It's light: it goes off quick, and hangs.
            let k = out_of(at.since, 0.9 + die(6));
            let p = [from[0] + v[0] * k, from[1] + v[1] * k - (0.12 + 0.34 * die(5)) * at.since * at.since, from[2] + v[2] * k];
            if p[1] < 0.01 {
                continue;
            }
            let left = 1.0 - smooth(span(at.since, 0.3 + 0.8 * die(7), 0.5));
            let c = if p[2] < 0.0 { lit(mean, 1.2 * left) } else { mix([10, 9, 10], [255, 224, 170], 0.85 * left) };
            if left > 0.03 {
                out.push(Dot { at: p, r: (0.003 + 0.006 * die(8) * die(8)) * left.max(0.4), c });
            }
        }
    }
    // And some out of the plywood where it lands on him.
    if at.bonk > 0.0 && at.bonk < 1.0 {
        for i in 0..150u32 {
            let die = |k: u32| chance(news.seed.wrapping_add(i * 5), 600 + k);
            let (a, k) = (die(0) * TAU, 0.10 + 0.22 * die(7) + out_of(at.bonk, 0.2 + 1.0 * die(1)));
            let up = 1.12 + a.sin() * k * 0.8 - 0.55 * at.bonk * at.bonk;
            // Over the plywood, wherever that is by then.
            let p = add(at.on(-1.32 + a.cos() * k, up, DEEP), [0.0, 0.0, 0.03 + 0.25 * k * die(2)]);
            let left = 1.0 - smooth(span(at.bonk, 0.10 + 0.55 * die(5), 0.35));
            if left > 0.03 && p[1] > 0.01 {
                out.push(Dot { at: p, r: (0.003 + 0.006 * die(6) * die(6)) * left.max(0.4), c: mix([60, 38, 20], [255, 224, 170], 0.75 * left) });
            }
        }
    }
    // Nothing right at the lens.
    out.retain(|d| live::length(sub(d.at, eye)) > 1.5);
    out
}

/// How far something thrown has got by `t`, slowed by the air: `long` seconds' worth at the most.
fn out_of(t: f32, long: f32) -> f32 {
    long * out(span(t, 0.0, long * 1.6))
}

// --- The studio ------------------------------------------------------------------------------------------------------------------------------

/// The floor, the black drapes round it, and what's left lying about.
fn studio(small: bool) -> Mesh {
    let mut out = Mesh::new();
    let floor = color([62, 57, 62]);
    for (x, z) in [(-1.0, -1.0), (0.0, -1.0), (-1.0, 0.0), (0.0, 0.0)] {
        let (a, b) = ([x * 12.0, 0.0, z * 12.0], [(x + 1.0) * 12.0, 0.0, (z + 1.0) * 12.0]);
        out.push(quad([a, [b[0], 0.0, a[2]], b, [a[0], 0.0, b[2]]], [0.0, 1.0, 0.0], floor));
    }
    // Drapes, in folds.
    let folds = if small { 10 } else { 44 };
    let cloth = color([34, 31, 40]);
    for side in 0..4 {
        for i in 0..folds {
            let p = |i: usize| {
                let k = i as f32 / folds as f32 * 2.0 - 1.0;
                let deep = 8.6 - if i % 2 == 0 { 0.0 } else { 0.16 } + 0.10 * (chance(i as u32, side) - 0.5);
                match side {
                    0 => [k * 8.6, 0.0, -deep],
                    1 => [k * 8.6, 0.0, deep],
                    2 => [-deep, 0.0, k * 8.6],
                    _ => [deep, 0.0, k * 8.6],
                }
            };
            let (a, b) = (p(i), p(i + 1));
            let up = |p: V3| [p[0], 7.0, p[2]];
            out.push(quad([a, b, up(b), up(a)], [-a[0], 0.0, -a[2]], cloth));
        }
    }
    if small {
        return out;
    }
    // The work light's stand, and the light.
    let (foot, head) = ([WORK[0] + 0.12, 0.0, WORK[2] + 0.12], add(WORK, [0.10, 0.03, 0.10]));
    out.extend(rod([foot[0], 0.5, foot[2]], head, 0.02, color([150, 152, 160])));
    for a in [0.4f32, 2.5, 4.6] {
        out.extend(rod([foot[0], 0.62, foot[2]], [foot[0] + 0.5 * a.cos(), 0.01, foot[2] + 0.5 * a.sin()], 0.014, color([130, 132, 140])));
    }
    let (ahead, side) = (norm(sub([-0.3, 1.2, 0.0], WORK)), norm(cross(sub([-0.3, 1.2, 0.0], WORK), [0.0, 1.0, 0.0])));
    let up = cross(side, ahead);
    let pane = |k: f32, wide: f32| [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(u, v)| add(add(WORK, mul(ahead, k)), add(mul(side, u * wide), mul(up, v * wide * 0.72))));
    let (glass, back) = (pane(0.0, 0.16), pane(-0.16, 0.10));
    out.push(quad(glass, ahead, color([255, 246, 220]).unlit()));
    for i in 0..4 {
        let j = (i + 1) % 4;
        out.push(quad([glass[i], glass[j], back[j], back[i]], sub(add(glass[i], glass[j]), mul(WORK, 2.0)), color([236, 178, 24])));
    }
    // Tape on the floor, where a brace goes.
    for x in HUNG {
        for way in [1.0f32, -1.0] {
            let (u, v) = (mul(norm([1.0, 0.0, way]), 0.20), mul(norm([-way, 0.0, 1.0]), 0.022));
            let c = [x, 0.004, BACKED + 0.02];
            out.push(quad([sub(sub(c, u), v), sub(add(c, u), v), add(add(c, u), v), add(sub(c, u), v)], [0.0, 1.0, 0.0], color([236, 232, 220])));
        }
    }
    // A cable, from the flat's foot to wherever it goes.
    let run: Vec<V3> = (0..=26).map(|i| i as f32 / 26.0).map(|k| [1.1 + 0.35 * (k * 7.0).sin() + 2.2 * k * k, 0.016, 0.1 + 3.6 * k + 0.25 * (k * 11.0).cos()]).collect();
    for two in run.windows(2) {
        out.extend(rod(two[0], two[1], 0.014, color([18, 17, 20])));
    }
    // What was spilt.
    for i in 0..9u32 {
        let (a, r) = (chance(i, 71) * TAU, 0.17 + 0.22 * chance(i, 72));
        let (x, z, wide) = (-0.42 + a.cos() * r, 0.66 + a.sin() * r * 0.8, 0.010 + 0.022 * chance(i, 73));
        out.extend(drum([x, 0.001, z], wide, 0.003, 8, color(BLUE), color(BLUE)));
    }
    out
}

// --- What's written on the back ----------------------------------------------------------------------------------------------------------------

/// The back of the flat as it's being painted: for which title and which take, and how many of its `STEPS` are done.
struct Painting {
    title: String,
    take: usize,
    s: Stage,
    done: usize,
}

/// The old stills come first, which can be seen from the start, so they're shown; then the plywood, so many rows at a time; then the stencil's
/// three lines, and the rest that's on it; and then all of it's shown.
const SHOWN: usize = 1;
const PLY: usize = 2;
const SLABS: usize = 16;
const STENCILED: usize = PLY + SLABS;
const NAMED: usize = STENCILED + 3;
const DRY: usize = NAMED + 3;
const STEPS: usize = DRY + 1;

impl Behind {
    /// The back, as much of it done as has to be: all of it by when we're nearly round there.
    fn paint(&mut self, t: f32, news: &News) {
        if self.small {
            self.back.get_or_insert_with(on_a_set);
            return;
        }
        let take = news.takes + 1;
        // Once it can be seen it stays as it is, whatever's heard of the song meanwhile.
        if self.painting.as_ref().is_none_or(|p| t < HIDDEN.0 && (p.title != news.title || p.take != take)) {
            self.back = None;
            self.painting = Some(Painting { title: news.title.to_string(), take, s: Stage::new(SHEET.0, SHEET.1), done: 0 });
        }
        let Some(p) = &mut self.painting else { return };
        let due = 1 + (span(t, KNOCK, HIDDEN.0 - 0.18 - KNOCK) * STEPS as f32) as usize;
        while p.done < due.min(STEPS) {
            match p.done {
                SHOWN => self.back = Some(live::screen(&p.s)),
                DRY => {
                    self.back = Some(live::screen(&p.s));
                    p.s = Stage::new(1, 1);
                }
                _ => p.step(news),
            }
            p.done += 1;
        }
    }
}

impl Painting {
    fn step(&mut self, news: &News) {
        let s = &mut self.s;
        // In meters, but for the stills.
        s.k = if self.done == 0 { 1.0 } else { FINE };
        match self.done {
            0 => {
                for (i, (still, _)) in news.stills.iter().rev().take(STACKED).enumerate() {
                    s.sheet(still, [(i * STILL.0) as f32, BACK.1 as f32, STILL.0 as f32, STILL.1 as f32], &Map::ID, How::Over, 1.0);
                }
            }
            n if n < STENCILED => { let n = n.saturating_sub(PLY); plywood(s, n * BACK.1 / SLABS..(n + 1) * BACK.1 / SLABS) }
            n if n < NAMED => stenciled(s, t::BEHIND_THE_VIDEO.t(), [0.40, 0.30, 1.41, 1.98], n - STENCILED),
            NAMED => brushed(s, news, [2.17, 0.27, 1.47, 0.89], self.take),
            n if n == NAMED + 1 => {
                s.fill(&logo().all, &put(0.42, 2.44, 0.20, 0.0), faint(SPRAY, 0.86));
                shade_of_it(s);
            }
            _ => shade_of_him(s),
        }
    }
}

fn on_a_set() -> Sheet {
    let mut s = Stage::new(128, 96);
    s.ground([211, 168, 104]);
    s.k = 32.0;
    s.fill(&logo().all, &put(0.20, 0.62, 0.72, 0.0), SPRAY);
    live::screen(&s)
}

/// Where the shadow of a place falls on the back, by the work light, on its picture; and how much bigger than itself it is there.
fn falls(p: V3) -> (P, f32) {
    let k = (WORK[2] - THICK) / (WORK[2] - p[2]).max(0.1);
    let q = [WORK[0] + (p[0] - WORK[0]) * k, WORK[1] + (p[1] - WORK[1]) * k];
    ((HALF - q[0], TALL + FOOT - q[1]), k)
}

const DARK: Rgb = [34, 18, 14];

/// The shade of the frame and of the braces.
fn shade_of_it(s: &mut Stage) {
    let (h, m) = (HALF, TIMBER);
    let mut frame = Path::default();
    for [x0, y0, x1, y1] in [[h - m, 0.0, h, TALL], [-m / 2.0, 0.0, m / 2.0, TALL], [-h, TALL - m, h, TALL]] {
        let run: Vec<P> = [[x0, y0], [x0, y1], [x1, y1], [x1, y0]].iter().map(|p| falls([p[0], p[1] + FOOT, DEEP]).0).collect();
        s.fill(&Path::of(run.clone()), &Map::ID, faint(DARK, 0.30));
        frame = frame.and(Path::of(run));
    }
    s.fill(&frame, &put(-0.006, -0.006, 1.0, 0.0), faint(DARK, 0.26));
    // The braces' is softer the further off they are.
    for x in HUNG.into_iter().take(2) {
        let points: Vec<P> = (0..=10).map(|i| i as f32 / 10.0).map(|k| falls([x, lerp(BRACED + FOOT, 0.07, k), lerp(DEEP + 0.03, BACKED, k)]).0).collect();
        for i in 0..9 {
            let soft = i as f32 / 8.0 * 2.0 - 1.0;
            s.fill(&Path::ribbon(&points, |k| (0.075 + 0.07 * k) + soft * (0.012 + 0.10 * k)), &Map::ID, faint(DARK, 0.075));
        }
    }
}

/// Walt's: his body, his head and his ears.
fn shade_of_him(s: &mut Stage) {
    for i in 0..18 {
        let soft = (i as f32 / 17.0 - 0.6) * 0.17;
        let mut him = Path::default();
        for (p, r) in [([-1.38, 0.62, 0.42], 0.42), ([-1.38, 1.20, 0.34], 0.31), ([-1.10, 1.46, 0.28], 0.15), ([-1.66, 1.46, 0.28], 0.15), ([-1.22, 0.10, 0.60], 0.12), ([-1.54, 0.10, 0.60], 0.12)] {
            let (q, k) = falls(p);
            him = him.and(Path::sided(q, (r * k + soft).max(0.01), 40, 0.0));
        }
        s.fill(&him, &Map::ID, faint(DARK, 0.042));
    }
}

/// Two sheets of plywood, side by side, their grain up and down: `rows` of it. A line in four's worked out, and those between go from one to the
/// next, as the grain does.
fn plywood(s: &mut Stage, rows: std::ops::Range<usize>) {
    const EACH: usize = 4;
    let w = s.w;
    let line = |y: usize| -> Vec<Rgb> { (0..w).map(|x| grain(x as f32 / FINE, y as f32 / FINE)).collect() };
    let mut above = line(rows.start);
    for y in rows.step_by(EACH) {
        let below = line(y + EACH);
        for i in 0..EACH {
            let k = i as f32 / EACH as f32;
            let Some(row) = s.pixels_mut().as_chunks_mut::<4>().0.get_mut((y + i) * w..(y + i + 1) * w) else { return };
            for (p, (a, b)) in row.iter_mut().zip(above.iter().zip(&below)) {
                *p = [2, 1, 0, 3].map(|c| if c == 3 { 255 } else { lerp(f32::from(a[c]), f32::from(b[c]), k) as u8 });
            }
        }
        above = below;
    }
}

fn grain(x: f32, y: f32) -> Rgb {
    let which = if x < HALF { 0.0 } else { 1.0 };
    let bent = |a: f32, b: f32| (y * a + which * 2.1 + (x * 1.7).sin()).sin() * 0.5 + (y * a * 2.3 + x * b).sin() * 0.25;
    // The rings a log's peeled through: long ovals about a heart or two, one in another.
    let far = |cx: f32, cy: f32, long: f32| ((x - cx - 0.05 * bent(1.3, 2.0)) / 0.16).hypot((y - cy) / long);
    let rings = if which < 0.5 { far(0.62, 1.10, 1.25).min(far(1.55, 2.75, 1.7)) } else { far(2.75, 2.10, 1.5).min(far(3.62, 0.40, 1.1)) };
    let k = (rings * 2.6 + 0.25 * bent(3.1, 5.0)).rem_euclid(1.0);
    let dark = (k * k * k) * 0.55 + (1.0 - (k - 0.02).abs() * 26.0).max(0.0) * 0.18;
    let fiber = clouds()[(((y * 40.0) as usize) & 255) * 256 + (((x * 420.0) as usize) & 255)] - 0.5;
    let broad = clouds()[(((y * 22.0) as usize) & 255) * 256 + (((x * 60.0) as usize + 90) & 255)] - 0.5;
    let light: Rgb = if which < 0.5 { [226, 182, 116] } else { [238, 196, 132] };
    mix(light, [158, 102, 50], (dark * 0.75 + fiber * 0.30 + broad * 0.22).clamp(0.0, 1.0))
}

/// `text`, sprayed through a stencil: one line a word, up to three, all as wide as each other. This is the line `only`.
fn stenciled(s: &mut Stage, text: &str, [x, y, wide, tall]: [f32; 4], only: usize) {
    let lines = live::split(text, 1, 3);
    let words: Vec<_> = lines.iter().map(|l| (word(&STENCIL, l, 0.05), l)).filter(|(w, _)| w.wide > 0.0).collect();
    let gap = 0.10;
    let caps: Vec<f32> = words.iter().map(|(w, _)| (wide / w.wide).min(0.95)).collect();
    let all = caps.iter().sum::<f32>() + gap * caps.len().saturating_sub(1) as f32;
    let k = (tall / all.max(0.01)).min(1.0);
    let mut top = y;
    for (i, ((w, text), cap)) in words.iter().zip(&caps).enumerate() {
        let cap = cap * k;
        if i == only {
            sprayed(s, w, text, (x + 0.010 * wiggle(i as u32, 3.0, 1.0), top), cap);
        }
        top += cap + gap * k;
    }
}

/// One line of it: the paint's thick in the middle of a letter and thin where the can went by, the bridges that hold a stencil together are
/// left bare, and some of it got out under the edges.
fn sprayed(s: &mut Stage, w: &Word, text: &str, (x, y): P, cap: f32) {
    let letters: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
    for (i, l) in w.letters.iter().enumerate() {
        let m = put(x + l.x * cap, y, cap, 0.0);
        let [left, _, right, _] = l.path.bounds();
        let c = letters.get(i).copied().unwrap_or(' ');
        // Where it's bridged: through what's cut out of it, or where a stencil of that letter would be.
        let area = |run: &[P]| (0..run.len()).map(|i| (run[i], run[(i + 1) % run.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>();
        let main = l.path.runs.iter().map(|r| area(r)).fold(0.0f32, |a, b| if b.abs() > a.abs() { b } else { a });
        let holes: Vec<f32> = l.path.runs.iter().filter(|r| area(r) * main < 0.0).map(|r| r.iter().map(|p| p.0).sum::<f32>() / r.len().max(1) as f32).collect();
        let at = |k: f32| lerp(left, right, k);
        let ups: Vec<f32> = match c {
            _ if !holes.is_empty() => vec![holes.iter().sum::<f32>() / holes.len() as f32],
            'E' | 'F' | 'H' | 'L' | 'N' => vec![at(0.52)],
            'T' => vec![at(0.275), at(0.725)],
            'U' | 'C' | 'G' => vec![at(0.5)],
            _ => Vec::new(),
        };
        let mist = Path { runs: (0..70u32).filter_map(|n| {
            let run = l.path.runs.get(n as usize % l.path.runs.len().max(1))?;
            let p = run.get((chance(n, 11 + i as u32) * run.len() as f32) as usize)?;
            let (a, r) = (chance(n, 12 + i as u32) * TAU, 0.05 * chance(n, 13 + i as u32).powi(2));
            Path::sided((p.0 + a.cos() * r, p.1 + a.sin() * r), 0.004 + 0.007 * chance(n, 14 + i as u32), 6, 0.0).runs.pop()
        }).collect() };
        s.fill(&mist, &m, faint(SPRAY, 0.62));
        let (bar, k, x0) = (0.026, cap * FINE, x + l.x * cap);
        s.each(&l.path, &m, How::Over, |px, py| {
            let u = (px - x0) / cap;
            // How far from a bridge's edge, in pixels.
            let clear = ups.iter().map(|b| (u - b).abs() - bar).fold(9.0f32, f32::min) * k + 0.5;
            let patchy = clouds()[((py * 150.0) as usize & 255) * 256 + ((px * 150.0) as usize & 255)];
            (SPRAY, clear.clamp(0.0, 1.0) * (0.80 + 0.34 * patchy).min(0.97))
        });
    }
}

/// The song's name, with a two-inch brush, in whatever was left in the tin; and which take it is, the ones before it crossed out.
fn brushed(s: &mut Stage, news: &News, [x, y, wide, tall]: [f32; 4], take: usize) {
    let mut hand = Hand { seed: news.seed, n: 0 };
    let title = broken(&news.title.trim().chars().take(90).collect::<String>());
    // Letters that take their shape from the ones beside them would come out as so many loose ones: all but Arabic's, which `letters` joins up.
    let joined = |c: char| ('\u{0700}'..'\u{0E00}').contains(&c) || ('\u{0F00}'..'\u{10A0}').contains(&c) || ('\u{1780}'..'\u{1800}').contains(&c);
    let low = if title.is_empty() || title.chars().any(joined) {
        // Nobody told them what it's called; or they can't write it.
        let cap = 0.44;
        smeared(s, &logo().all, &put(x + 0.06, y + 0.05, cap, -0.03));
        y + 0.05 + cap * 1.32
    } else if title.chars().all(penned) {
        // A long one's let run on down, beside his ears.
        let (lines, cap) = set(&title, wide, tall * if title.chars().count() > 40 { 1.25 } else { 1.0 });
        let mut top = y;
        for l in &lines {
            hand.line(s, l, (x + 0.02 * chance(news.seed, hand.n), top), cap);
            top += cap * 1.38;
        }
        top
    } else {
        // In letters the brush has never made: as they're printed, painted in.
        let mut best = (0.0f32, Vec::new());
        for w in [5.0, 7.0, 9.0, 12.0, 16.0, 22.0] {
            let lines = wrapped(&LOUD, &title, w, 0.04);
            let most = lines.iter().map(|l| l.wide).fold(0.1, f32::max);
            let cap = (wide / most).min(tall / (lines.len() as f32 * 1.4 - 0.4)).min(0.34);
            if cap > best.0 {
                best = (cap, lines);
            }
        }
        // Where they join, they're to go on meeting.
        let loose = if title.chars().any(from_the_right) { 0.0 } else { 1.0 };
        let mut top = y;
        for l in &best.1 {
            for a in &l.letters {
                let m = put(x + a.x * best.0, top + best.0 * 0.05 * loose * (hand.die() - 0.5), best.0, 0.06 * loose * (hand.die() - 0.5));
                smeared(s, &a.path, &m);
                if hand.die() < 0.3 {
                    let [left, _, right, foot] = a.path.bounds();
                    let low = m.at((lerp(left, right, hand.die()), foot));
                    hand.runs(s, low, best.0 * 0.16);
                }
            }
            top += best.0 * 1.4;
        }
        top
    };
    // TAKE, and its number, after the one before it, which is crossed out, in what was left of the black.
    let cap = if low > 1.3 { 0.135 } else { 0.185 };
    let low = low + 0.05;
    let end = hand.line(s, t::TAKE.t(), (x + 0.02, low), cap);
    let mut pen = end + cap * 0.65;
    if take > 1 {
        let from = pen;
        pen = hand.line(s, &(take - 1).to_string(), (pen, low), cap);
        for (a, b) in [(1.02, 0.02), (0.06, 0.94)] {
            s.fill(&Path::ribbon(&[(from - 0.04, low + cap * a), (pen + 0.04, low + cap * b)], |k| cap * (0.13 - 0.05 * k)), &Map::ID, SPRAY);
        }
        pen += cap * 0.80;
    }
    hand.line(s, &take.to_string(), (pen, low), cap);
}

/// A shape filled in with the brush, back and forth: the bristles show, and it's thin where one pass doesn't meet the next.
fn smeared(s: &mut Stage, path: &Path, m: &Map) {
    let noise = |x: f32, y: f32| clouds()[((y as i32 & 255) * 256 + (x as i32 & 255)) as usize];
    s.each(path, m, How::Over, |x, y| {
        let (along, across) = (x + 0.35 * y, y - 0.35 * x);
        let (hair, pass) = (noise(along * 26.0, across * 330.0), noise(along * 9.0 + 40.0, across * 46.0));
        (mix(BLUE, [92, 140, 255], ((hair - 0.62) * 2.2).clamp(0.0, 0.5)), (1.35 - 0.75 * hair - 0.45 * pass).clamp(0.35, 1.0))
    });
}

/// `title` with somewhere to break it: a word too long for the board's cut up, as whoever ran out of board would.
fn broken(title: &str) -> String {
    let cut = |w: &str| -> String {
        let letters: Vec<char> = w.chars().collect();
        // (Letters that stand for whole words break anywhere, and need no hyphen.)
        let whole = letters.iter().any(|c| ('\u{2E80}'..'\u{FFF0}').contains(c));
        let most = if whole { 5 } else { 14 };
        if letters.len() <= most {
            return w.to_string();
        }
        let each = letters.len().div_ceil(letters.len().div_ceil(most));
        letters.chunks(each).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join(if whole { " " } else { "- " })
    };
    title.split_whitespace().map(cut).collect::<Vec<_>>().join(" ")
}

/// `title`'s lines as the brush has them, and how tall its capitals are, as big as there's room for.
fn set(title: &str, wide: f32, tall: f32) -> (Vec<String>, f32) {
    let long = |l: &str| l.chars().map(|c| sans::pen(c).map_or(0.45, |(w, _)| w / 10.0 + BETWEEN)).sum::<f32>().max(0.3);
    let longest = title.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(1);
    let mut best = (0.0f32, vec![title.to_string()]);
    for letters in longest.max(3)..=longest.max(3) + 24 {
        let lines = live::split(title, letters, 6);
        let most = lines.iter().map(|l| long(l)).fold(0.1, f32::max);
        let cap = (wide / most).min(tall / (lines.len() as f32 * 1.38 - 0.38)).min(0.32);
        if cap > best.0 + 1e-4 {
            best = (cap, lines);
        }
    }
    (best.1, best.0.max(0.05))
}

/// Whether the brush has a letter for `c`: the pen makes a question mark of what it hasn't.
fn penned(c: char) -> bool {
    sans::fold(c) == '?' || sans::pen(c) != sans::pen('?')
}

/// The room a letter has to itself besides its width, in capitals.
const BETWEEN: f32 = 0.30;

/// Whoever's hand it is, and how many strokes it's made.
struct Hand {
    seed: u32,
    n: u32,
}

impl Hand {
    fn die(&mut self) -> f32 {
        self.n += 1;
        chance(self.seed ^ 0x5a5a, self.n)
    }

    /// `text`, its capitals `cap` tall from (`x`, `y`): where it ends.
    fn line(&mut self, s: &mut Stage, text: &str, (x, y): P, cap: f32) -> f32 {
        let mut pen = x;
        for c in text.chars() {
            let Some((wide, strokes)) = sans::pen(c) else {
                pen += cap * 0.45;
                continue;
            };
            let (turn, big) = ((self.die() - 0.5) * 0.10, 1.0 + 0.10 * (self.die() - 0.5));
            let m = put(pen, y + cap * 0.06 * (self.die() - 0.5), cap * big / 10.0, turn);
            for (points, fill) in strokes {
                let bent: Vec<P> = points.iter().map(|p| (p.0 + 0.7 * (self.die() - 0.5) * if points.len() < 6 { 1.0 } else { 0.35 }, p.1 + 0.6 * (self.die() - 0.5) * if points.len() < 6 { 1.0 } else { 0.35 })).map(|p| Map::at(&m, p)).collect();
                if fill {
                    s.fill(&Path::of(bent), &Map::ID, BLUE);
                } else {
                    self.stroke(s, &bent, cap * 0.235);
                }
            }
            pen += cap * (wide / 10.0 + BETWEEN);
        }
        pen - cap * BETWEEN
    }

    /// The brush along `run`, `wide` across: a row of bristles, each with its own share of the paint, some of which give out before the end. Where
    /// there's too much of it, it runs.
    fn stroke(&mut self, s: &mut Stage, run: &[P], wide: f32) {
        let run = finer(run);
        const HAIRS: usize = 9;
        let (mut full, mut thin, mut wet) = (Path::default(), Path::default(), Path::default());
        for h in 0..HAIRS {
            let across = (h as f32 + 0.5) / HAIRS as f32 - 0.5;
            let (from, to) = (0.05 * self.die() * across.abs(), 1.0 - 0.10 * self.die() * (0.4 + across.abs()));
            let n = run.len();
            let (a, b) = ((from * n as f32) as usize, ((to * n as f32).ceil() as usize).clamp(2, n));
            let side: Vec<P> = (a.min(b.saturating_sub(2))..b).map(|i| {
                let (p, q) = (run[i.saturating_sub(1)], run[(i + 1).min(n - 1)]);
                let l = (q.0 - p.0).hypot(q.1 - p.1).max(1e-6);
                (run[i].0 - (q.1 - p.1) / l * across * wide, run[i].1 + (q.0 - p.0) / l * across * wide)
            }).collect();
            let hair = Path::ribbon(&side, |_| wide / HAIRS as f32 * 1.35);
            if h == 2 {
                wet = wet.and(Path::ribbon(&side, |k| wide / HAIRS as f32 * 0.7 * (1.0 - k)));
            }
            if self.die() < 0.16 { thin = thin.and(hair) } else { full = full.and(hair) }
        }
        s.fill(&thin, &Map::ID, faint(BLUE, 0.62));
        s.fill(&full, &Map::ID, BLUE);
        s.fill(&wet, &Map::ID, faint([92, 140, 255], 0.55));
        if self.die() < 0.34 && let Some(low) = run.iter().copied().reduce(|a, b| if b.1 > a.1 { b } else { a }) {
            self.runs(s, low, wide);
        }
    }

    /// A run, from the lowest point of a stroke `wide` across.
    fn runs(&mut self, s: &mut Stage, low: P, wide: f32) {
        let long = wide * (1.2 + 5.0 * self.die().powi(2));
        let x = low.0 + wide * 0.3 * (self.die() - 0.5);
        let w = wide * 0.20;
        s.fill(&Path::ribbon(&[(x, low.1 - wide * 0.2), (x, low.1 + long)], |k| w * (1.5 - 0.7 * k)).and(Path::circle((x, low.1 + long), w * 0.72)), &Map::ID, BLUE);
    }
}

/// `run` with points enough for a bristle to stop anywhere along it, and its corners taken round, as a brush takes them.
fn finer(run: &[P]) -> Vec<P> {
    let mut out = Vec::with_capacity(run.len() * 6);
    for two in run.windows(2) {
        let n = if run.len() > 8 { 1 } else { 7 };
        out.extend((0..n).map(|i| i as f32 / n as f32).map(|k| (lerp(two[0].0, two[1].0, k), lerp(two[0].1, two[1].1, k))));
    }
    out.extend(run.last());
    if out.len() < 2 {
        out.push(out.first().map_or((0.0, 0.0), |p| (p.0 + 0.01, p.1)));
    }
    out
}
