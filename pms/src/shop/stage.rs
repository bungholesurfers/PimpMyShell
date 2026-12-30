//! H$N's picture (mod.rs): what's for sale on a chrome wheel lying down, in a room of black velvet and black marble, with its price on a chain
//! before it; on a set and in the pop-out. In the pop-out there's the host as well, and all there is to read (panels.rs). Between one thing and
//! the next the wheel rolls by with the channel's name on it; and a sale and a return each have their moment.

use std::cell::RefCell;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::{Arc, mpsc};

use super::bling::{self, GOLD, INK, Ice, Metals, coin, front_on, rope, star, winks};
use super::panels::{self, BLACK_LETTERS, Glass, Panels};
use super::wheel::{self, BLADES, TIRE, Wheel};
use super::host::{self, Host};
use super::{DEAL_MS, Deal, Item, Show, WIPE_MS, filled, goods};
use crate::feed::motion::ease::{chance, held, hop, lerp, off, out, past, rung, smooth, span};
use crate::feed::motion::ink::{Card, Eye, Path, Place, put};
use crate::feed::motion::letters::word;
use crate::feed::motion::relief::Relief;
use crate::feed::motion::sheet::cloud;
use crate::feed::motion::{How, Paint, Stage as Room, TALL, faint, light};
use crate::feed::pic::{Pic, Rgb, mix};
use crate::feed::shape::{Map, P};
use crate::feed::{Rect, SCREEN_H, SCREEN_W};
use crate::lang::shop as t;
use crate::tv::{Canvas, text_width};
use pms_draw::solid::{self, Cam, Ctx, Frame, Mesh};

const WHITE: Rgb = [250, 250, 246];
const RED: Rgb = [178, 24, 28];

/// How much of its time a thing has left when the host starts to hurry.
const HURRIES: i64 = 9_000;

// --- What stands on the wheel -------------------------------------------------------------------------------------------------------

/// How the wheel's looked at: from where, and where in the picture the middle of what's on it is. A metre's a hundred of the camera's units.
struct View {
    eye: Eye,
    middle: P,
    /// How many units in the picture a metre is, a metre away.
    big: f32,
}

const AT: [f32; 3] = [0.0, 3.18, -6.62];
const TO: [f32; 3] = [0.0, 0.9, 0.0];
/// The wheel's own size and how far under what stands on it it is; and the floor's, both in metres.
const WHEEL: f32 = 1.5;
const BLADES_AT: f32 = 0.12;
const FLOOR: f32 = 0.36;
/// How far back the room goes.
const WALL: f32 = 3.0;

impl View {
    fn new(middle: P, big: f32) -> View {
        let units = |p: [f32; 3]| [p[0] * 100.0, -p[1] * 100.0, p[2] * 100.0];
        View { eye: Eye::new(units(AT), units(TO), 0.0, big, middle), middle, big }
    }

    /// A plane lying `under` metres under what stands on the wheel, `scale` metres to its unit, turned `a`.
    fn lying(&self, under: f32, scale: f32, a: f32) -> Card {
        self.eye.card([0.0, under * 100.0, 0.0], [FRAC_PI_2, a, 0.0], scale * 100.0)
    }

    /// The same camera for solid.rs, or its reflection in what's stood on: for a picture `w` by `h` about the middle, `each` pixels a unit.
    fn cam(&self, w: usize, h: usize, each: f32, below: bool) -> Cam {
        let fov = (h as f32 / 2.0 / (self.big * each)).atan().to_degrees() * 2.0;
        let of = |p: [f32; 3]| if below { [p[0], -p[1], p[2]] } else { p };
        Cam::new(of(AT), of(TO), fov, w, h)
    }
}

/// Somewhere to draw what's for sale before it's put in the picture, kept from one to the next: its colors, and how far each is.
#[derive(Default)]
struct Kiln {
    c: Vec<Rgb>,
    z: Vec<f32>,
    id: Vec<u16>,
}

impl Kiln {
    fn draw(&mut self, mesh: &Mesh, cam: &Cam, t: f32) {
        let (w, h) = cam.size();
        let (w, h) = (w as usize, h as usize);
        let (mut c, mut z, mut id) = (std::mem::take(&mut self.c), std::mem::take(&mut self.z), std::mem::take(&mut self.id));
        c.clear();
        c.resize(w * h, [0; 3]);
        z.clear();
        z.resize(w * h, f32::MAX);
        id.resize(w * h, 0);
        let mut fr = Frame::of(w, h, c, z, id);
        fr.draw(mesh, cam, 0.58, &Ctx { t, ..Ctx::default() });
        (self.c, self.z, self.id) = (fr.c, fr.z, fr.id);
    }

    /// What's at `i`, if anything is.
    fn at(&self, i: usize) -> Option<Rgb> {
        (self.z[i] != f32::MAX).then(|| self.c[i])
    }
}

/// What a hand has to draw: where, what, as which camera sees it, and when.
type Job = (Kiln, Arc<Mesh>, Cam, f32);

/// A thread that draws, for as long as the channel's in the pop-out, for the feeds' thread to have only a quarter of it to do: what's for sale
/// is most of the work there is. (Not one started for each picture: some graphics drivers keep a little of every thread there's been.)
struct Hand {
    jobs: mpsc::Sender<Job>,
    done: mpsc::Receiver<Kiln>,
}

impl Hand {
    fn new() -> Option<Hand> {
        let (jobs, todo) = mpsc::channel::<Job>();
        let (hand_over, done) = mpsc::channel();
        let work = move || {
            crate::feed::thread::below_the_sets();
            for (mut kiln, mesh, cam, t) in todo {
                kiln.draw(&mesh, &cam, t);
                if hand_over.send(kiln).is_err() {
                    break;
                }
            }
        };
        std::thread::Builder::new().name("goods".into()).spawn(work).ok()?;
        Some(Hand { jobs, done })
    }
}

/// Where it's all drawn: four pictures of what's for sale, a quarter of a pixel off each its own way, and what's seen of it below. A set does
/// without the hands, and has one picture of twice the size.
#[derive(Default)]
struct Kilns {
    four: [Kiln; 4],
    below: Kiln,
    hands: Vec<Hand>,
}

impl Kilns {
    fn with_hands() -> Kilns {
        Kilns { hands: (0..3).map_while(|_| Hand::new()).collect(), ..Kilns::default() }
    }

    /// `mesh` as `cam` sees it, in four, begun: the hands are at theirs, and `finish` does the rest.
    fn begin(&mut self, mesh: &Arc<Mesh>, cam: &Cam, t: f32) {
        for (i, hand) in self.hands.iter().enumerate() {
            let _ = hand.jobs.send((std::mem::take(&mut self.four[i + 1]), mesh.clone(), quarter(cam, i + 1), t));
        }
    }

    fn finish(&mut self, mesh: &Mesh, cam: &Cam, t: f32) {
        self.four[0].draw(mesh, &quarter(cam, 0), t);
        for i in 1..4 {
            match self.hands.get(i - 1).and_then(|h| h.done.recv().ok()) {
                Some(kiln) => self.four[i] = kiln,
                None => self.four[i].draw(mesh, &quarter(cam, i), t),
            }
        }
    }
}

/// `cam` for the `i`th of the four.
fn quarter(cam: &Cam, i: usize) -> Cam {
    cam.nudged(0.25 - 0.5 * (i % 2) as f32, 0.25 - 0.5 * (i / 2) as f32)
}

/// How long it takes to go round once and stand still a while, in seconds, and how much of that's the going round.
const ROUND: f32 = 8.0;
const TURNS: f32 = 3.9;

/// How far round what's for sale has gone, `secs` into its time.
fn turned(secs: f32) -> f32 {
    -0.36 + TAU * smooth((secs - 3.4).rem_euclid(ROUND) / TURNS)
}

/// How far the blades have, at `t`; and what a sale does to them, or a return: a push, which has worn off by the time it's over.
fn spun(t: f32, deal: Option<(Deal, i64)>, now: f32) -> f32 {
    let push = |ago: f32| (1.0 - (-1.3 * ago.max(0.0)).exp()) * TAU / BLADES as f32 * 9.0;
    let ago = |a: i64| a as f32 / 1000.0 + t - now;
    t * 2.3
        + match deal {
            Some((Deal::Sold, a)) => push(ago(a)),
            Some((Deal::Returned, a)) => -push(ago(a)),
            _ => 0.0,
        }
}

/// `show`'s thing on its wheel, over a room that's already there. `region`: how much of the picture about the view's middle it can take, in
/// pixels each way.
fn stand(s: &mut Room, kilns: &mut Kilns, wheel: &Wheel, view: &View, show: &Show, now: i64, region: (usize, usize)) {
    let t = now.rem_euclid(3_600_000) as f32 / 1000.0;
    let secs = show.into as f32 / 1000.0;
    // For peace and quiet it runs down, and stays there.
    let coast = |at: f32| 6.9 * (1.0 - (-(secs + at - t).max(0.0) / 2.4).exp());
    wheel.spinning(s, |a| view.lying(BLADES_AT, WHEEL, a), t, |at| if show.item == Item::Peace { coast(at) } else { spun(at, show.deal, t) }, true);
    // Sent back, it goes round the other way, and quick.
    let back = match show.deal {
        Some((Deal::Returned, ago)) => -TAU * 3.0 * smooth(ago as f32 / 2600.0),
        _ => 0.0,
    };
    let turn = turned(secs) + back;
    let mesh = Arc::new(solid::place(&goods::product(show, secs, turn), [1.0; 3], [0.0, turn, 0.0], [0.0; 3]));
    let (w, h) = region;
    // Twice as fine as it's shown; but not while the wheel's rolling by, when nobody's to see and there's enough to draw.
    let fine = show.wipe.is_none();
    let cam = view.cam(w, h, s.k, false);
    if fine && !kilns.hands.is_empty() {
        kilns.begin(&mesh, &cam, secs);
    }
    let small = s.small();
    // The glass it stands on.
    let top = view.lying(0.0, 1.0, 0.0);
    let plate = Path::sided((0.0, 0.0), 1.06, 80, 0.0);
    s.fill(&plate, &top, faint([150, 170, 210], if small { 0.2 } else { 0.16 }));
    let feet = top.at((0.0, 0.0)).1;
    if !small {
        // What of it's seen in the glass, and in the chrome under that.
        let (rw, rh) = (w / 2, h / 2 + 34);
        kilns.below.draw(&mesh, &view.cam(rw, rh, s.k / 2.0, true), secs);
        seen_below(s, &kilns.below, (rw, rh), view.middle, feet);
        s.fill(&wheel::hoop(1.055, 0.02), &view.lying(0.035, 1.0, 0.0), faint([150, 176, 220], 0.4));
        s.fill(&wheel::hoop(1.06, 0.022), &top, faint([236, 244, 255], 0.75));
    }
    s.fill(&Path::sided((0.0, 0.0), 0.62, 40, 0.0), &top, faint([0; 3], 0.34));
    if !fine {
        kilns.four[0].draw(&mesh, &cam, secs);
        onto(s, view.middle, region, |i| [kilns.four[0].at(i); 4]);
    } else if kilns.hands.is_empty() {
        kilns.four[0].draw(&mesh, &cam.sized(w * 2, h * 2), secs);
        onto(s, view.middle, region, |i| {
            let at = i / w * w * 4 + i % w * 2;
            [at, at + 1, at + w * 2, at + w * 2 + 1].map(|i| kilns.four[0].at(i))
        });
    } else {
        kilns.finish(&mesh, &cam, secs);
        onto(s, view.middle, region, |i| std::array::from_fn(|k| kilns.four[k].at(i)));
    }
    match show.item {
        // One lamp, on nothing.
        Item::Peace => s.fill(&Path::sided((0.0, 0.0), 1.0, 60, 0.0), &top, Paint::Round((0.0, 0.0), 1.0, &[(0.0, [96, 88, 70]), (0.7, [70, 64, 50]), (1.0, [0; 3])]).how(How::Add)),
        // It's how it was before: all of it's gray, but what's wrong with that.
        Item::Before => {
            gray(s.pixels_mut());
            crossed_out(s, view, secs);
        }
        _ => {}
    }
}

/// The picture with its color taken out.
fn gray(px: &mut [u8]) {
    for p in px.as_chunks_mut::<4>().0 {
        let l = ((u32::from(p[0]) * 29 + u32::from(p[1]) * 150 + u32::from(p[2]) * 77) >> 8) as u8;
        (p[0], p[1], p[2]) = (l, l, l);
    }
}

/// A red cross over what's on the wheel, laid on in two goes and there from then on, saying so again now and then.
fn crossed_out(s: &mut Room, view: &View, secs: f32) {
    let again = 1.0 + 0.05 * hop((secs / 1.6).fract().min(0.2) / 0.2);
    let r = view.big * 0.162 * again;
    let (x, y) = (view.middle.0, view.middle.1 + r * 0.10);
    let wide = r * 0.062;
    for (from, c, much) in [(0.0, [252, 250, 244], 1.5f32), (0.0, [222, 14, 24], 1.0)] {
        for (i, a) in [-1.0f32, 1.0].into_iter().enumerate() {
            let k = out(span(secs, from + 0.9 + i as f32 * 0.22, 0.16));
            if k > 0.0 {
                let (l, t) = ((x - a * r, y - r * 0.86), (x + a * r, y + r * 0.86));
                let to = (lerp(l.0, t.0, k), lerp(l.1, t.1, k));
                s.fill(&Path::ribbon(&[l, to], |_| wide * 2.0 * much), &Map::ID, c);
            }
        }
    }
}

/// What's been drawn, `w` by `h` as it's shown, onto the picture about `middle`: each pixel's the four `parts` it has, and where there's nothing
/// in one, what was there stays.
fn onto(s: &mut Room, middle: P, (w, h): (usize, usize), parts: impl Fn(usize) -> [Option<Rgb>; 4]) {
    let (x0, y0) = ((middle.0 * s.k).round() as i32 - w as i32 / 2, (middle.1 * s.k).round() as i32 - h as i32 / 2);
    let (sw, sh) = (s.w as i32, s.h as i32);
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for y in (0..h).filter(|y| (0..sh).contains(&(y0 + *y as i32))) {
        for x in (0..w).filter(|x| (0..sw).contains(&(x0 + *x as i32))) {
            let four = parts(y * w + x);
            if four.iter().all(Option::is_none) {
                continue;
            }
            let p = &mut px[((y0 + y as i32) * sw + x0 + x as i32) as usize];
            for (of, v) in p[..3].iter_mut().rev().enumerate() {
                *v = (four.iter().map(|c| c.map_or(u16::from(*v), |c| u16::from(c[of]))).sum::<u16>() / 4) as u8;
            }
        }
    }
}

/// A frame half the size it's shown at and upside down, laid as light on what's under `feet`: dimmer the further down.
fn seen_below(s: &mut Room, fr: &Kiln, (rw, rh): (usize, usize), middle: P, feet: f32) {
    let k = s.k;
    let (x0, mid) = (middle.0 * k - rw as f32, middle.1 * k);
    let (top, bottom) = (((feet - 40.0) * k) as usize, (((feet + 86.0) * k) as usize).min((panels::UNDER as f32 * k) as usize).min(s.h));
    let sw = s.w;
    let px = s.pixels_mut().as_chunks_mut::<4>().0;
    for y in top..bottom {
        // The same distance over the middle as this is under it.
        let v = rh as f32 / 2.0 - (y as f32 + 0.5 - mid) / 2.0 - 0.5;
        if v < 0.0 || v as usize + 1 >= rh {
            continue;
        }
        let (iv, fv) = (v as usize, v.fract());
        let much = 0.46 * (1.0 - span(y as f32 / k, feet - 6.0, 88.0)).powi(2);
        for x in 0..rw * 2 - 2 {
            let to = x0 as i32 + x as i32;
            if to < 0 || to as usize >= sw {
                continue;
            }
            let u = (x as f32 + 0.5) / 2.0 - 0.5;
            let (iu, fu) = (u.max(0.0) as usize, u.max(0.0).fract());
            let at = iv * rw + iu;
            let (a, b, c, d) = (fr.c[at], fr.c[at + 1], fr.c[at + rw], fr.c[at + rw + 1]);
            let p = &mut px[y * sw + to as usize];
            for (of, to) in p[..3].iter_mut().rev().enumerate() {
                let up = lerp(f32::from(a[of]), f32::from(b[of]), fu);
                let low = lerp(f32::from(c[of]), f32::from(d[of]), fu);
                let (was, v) = (f32::from(*to), lerp(up, low, fv) * much);
                *to = (was + v * (255.0 - was) / 255.0) as u8;
            }
        }
    }
}

// --- The room -----------------------------------------------------------------------------------------------------------------------

/// Velvet, hung: black where it's not lit and never quite where it is. `u` across from the wheel, in metres, and `v` up from the floor.
fn velvet(u: f32, v: f32) -> [f32; 3] {
    let fold = (u * 6.1 + (u * 1.7).sin() * 1.5 + (v * 0.6 + u * 1.3).sin() * 0.30).sin() * 0.5 + 0.5;
    // Its nap catches the light on the edge of a fold, not on its face.
    let sheen = fold.powi(9) * 0.8 + (1.0 - fold).powi(14) * 0.35 + fold * fold * 0.10;
    let pool = (-(u * u * 0.20 + (v - 1.7) * (v - 1.7) * 0.34)).exp();
    let mut out = [0.012, 0.008, 0.020];
    for (o, c) in out.iter_mut().zip([0.25, 0.10, 0.36]) {
        *o += c * (sheen * (0.08 + 0.92 * pool) + pool * 0.10);
    }
    // Lamps on the floor along it, each lighting it upwards.
    for at in [-4.2f32, -2.1, 2.1, 4.2] {
        let wide = 0.20 + v * 0.30;
        let k = (-((u - at) / wide).powi(2)).exp() * (-v * 0.72).exp();
        for (o, c) in out.iter_mut().zip([1.0, 0.60, 0.16]) {
            *o += c * k * (0.12 + 0.88 * sheen.min(1.0)) * 1.25;
        }
    }
    out
}

/// The room with nobody in it, its wheel lying there with no blades: what never changes.
fn room(s: &mut Room, wheel: &Wheel, view: &View) {
    let floor = view.lying(FLOOR, 1.0, 0.0);
    let b = floor.back();
    let k = 1.0 / s.k;
    let edge = floor.at((0.0, WALL)).1;
    let meter = view.big / 10.24;
    let small = s.small();
    let seen = |x: f32, y: f32| -> [f32; 3] {
        let u = (x - view.middle.0) / meter;
        let c = if y < edge {
            velvet(u, (edge - y) / meter)
        } else {
            let d = 1.0 / (b[6] * x + b[7] * y + b[8]);
            let (fx, fz) = ((b[0] * x + b[1] * y + b[2]) * d, (b[3] * x + b[4] * y + b[5]) * d);
            // Marble: a vein wherever the clouds cross their middle, bent by other clouds; and the room in its polish.
            let bend = cloud(fx + 7.0, fz, 5.0) * 1.6;
            let vein = |size: f32, thin: f32| (1.0 - ((cloud(fx + bend + size, fz - bend, size) - 0.5).abs() * thin)).max(0.0).powi(2);
            let veins = if small { 0.0 } else { vein(5.2, 42.0) * 0.26 + vein(2.3, 40.0) * 0.07 };
            let far = (y - edge) / (TALL - edge);
            let polish = velvet(u * (1.0 - far * 0.25), (y - edge) / meter * 1.25);
            let near = (-(fx * fx + fz * fz) * 0.10).exp();
            std::array::from_fn(|i| 0.010 + veins * (0.16 + 0.84 * near) * [1.0, 0.82, 0.62][i] + polish[i] * 0.55 * (1.0 - far))
        };
        let dim = 1.0 - 0.45 * ((x - view.middle.0) / 420.0).powi(4).min(1.0);
        c.map(|v| (v * dim).clamp(0.0, 1.0).powf(1.0 / 1.5) * 255.0)
    };
    // It's all soft, so every other place across and down does, with what's between them between; and a grain, for its darks not to step.
    let (w, each) = (s.w, if small { 1 } else { 2 });
    let (aw, ah) = (w / each + 2, s.h / each + 2);
    let coarse: Vec<[f32; 3]> = (0..aw * ah).map(|i| seen(((i % aw * each) as f32 + 0.5) * k, ((i / aw * each) as f32 + 0.5) * k)).collect();
    for (i, p) in s.pixels_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i % w, i / w);
        let at = y / each * aw + x / each;
        let (a, b) = if x % each == 0 { (at, at) } else { (at, at + 1) };
        let down = if y % each == 0 { 0 } else { aw };
        let grain = chance(i as u32, 5) - 0.5;
        let c = |j: usize| ((coarse[a][j] + coarse[b][j] + coarse[a + down][j] + coarse[b + down][j]) * 0.25 + 0.5 + grain * 1.6) as u8;
        *p = [c(2), c(1), c(0), 255];
    }
    // Lamps a long way behind, out of focus.
    if !small {
        for i in 0..15u32 {
            let (x, y) = (chance(i, 31) * 660.0 - 10.0, 14.0 + chance(i, 32) * 130.0);
            let r = 7.0 + chance(i, 33) * 13.0;
            let c: Rgb = if i % 3 == 0 { [190, 120, 255] } else { [255, 190, 90] };
            let much = 0.05 + chance(i, 34) * 0.10;
            let of = |k: f32| c.map(|v| (f32::from(v) * much * k) as u8);
            s.fill(&Path::circle((x, y), r), &Map::ID, Paint::Round((x, y), r, &[(0.0, of(0.8)), (0.7, of(1.0)), (0.9, of(1.7)), (1.0, of(0.2))]).how(How::Add));
        }
    }
    // The wheel's own self in the floor, then its tire standing on it, then the rest.
    let tire = Path::sided((0.0, 0.0), TIRE, 96, 0.0);
    for i in 0..5 {
        s.fill(&tire, &view.lying(FLOOR + 0.20 - i as f32 * 0.04, WHEEL, 0.0), faint([5, 5, 8], 0.35));
    }
    for i in 0..=6 {
        let k = i as f32 / 6.0;
        s.fill(&tire, &view.lying(lerp(FLOOR, BLADES_AT, k), WHEEL, 0.0), mix([7, 7, 10], [24, 23, 29], k));
    }
    wheel.still(s, &view.lying(BLADES_AT, WHEEL, 0.0), 0.3);
}

// --- What's in front ------------------------------------------------------------------------------------------------------------------

/// The price: it hangs on a chain from somewhere over the picture, swings, and is what it always is.
struct Pendant {
    plate: Relief,
    price: Ice,
}

impl Pendant {
    fn new() -> Pendant {
        let price = word(&BLACK_LETTERS, "$0.00", 0.03);
        Pendant {
            plate: Relief::new(Path::round(-70.0, -29.0, 140.0, 58.0, 10.0), 5.0, 1.6),
            price: Ice::new(price.path().moved(&Map::shift(-price.wide / 2.0, -0.5)), 0.085, 84.0, 0.165, 0.34),
        }
    }

    /// Hung over `x`; `knock`: how long ago something shook it, in seconds; `pulled`: how far up out of the picture; `shook`: how hard
    /// something heavy's just come down beside it.
    #[allow(clippy::too_many_arguments)]
    fn hang(&self, s: &mut Room, metals: &Metals, x: f32, t: f32, knock: f32, pulled: f32, shook: f32) {
        const LONG: f32 = 158.0;
        if pulled > 0.98 {
            return;
        }
        let swing = (t * 1.35).sin() * 0.045 + (t * 0.83 + 1.0).sin() * 0.02 + rung(knock, 0.62, 0.9) * 0.16 + shook * 0.10;
        let yaw = (t * 0.93).sin() * 0.30 + rung(knock, 0.9, 1.1) * 0.5;
        let (sin, cos) = swing.sin_cos();
        let at = (x - sin * LONG, -88.0 + cos * LONG - pulled * 140.0);
        let up = |dx: f32, dy: f32| (at.0 + dx * cos - dy * sin, at.1 + dx * sin + dy * cos);
        for side in [-1.0f32, 1.0] {
            let (from, to) = (up(side * 7.0, -37.0), (x + side * 46.0, -12.0));
            let sag: Vec<P> = (0..=6).map(|i| i as f32 / 6.0).map(|k| (lerp(from.0, to.0, k), lerp(from.1, to.1, k) + hop(k) * 4.0)).collect();
            rope(s, &sag, 7.0, t * 2.2 + side);
        }
        let ring = up(0.0, -35.0);
        s.fill(&Path::ring(ring, 7.5, 5.0, 0.0, TAU), &Map::ID, INK);
        s.fill(&Path::ring(ring, 7.5, 3.6, 0.0, TAU), &Map::ID, Paint::Along((ring.0 - 7.0, ring.1 - 8.0), (ring.0 + 7.0, ring.1 + 8.0), &[(0.0, [255, 248, 200]), (0.5, [206, 138, 30]), (1.0, [110, 60, 8])]));
        let eye = front_on(at);
        let turn = [0.04, yaw, swing];
        s.stand(&self.plate, &eye, ([0.0, 0.0, 0.0], turn, 1.0), 7.0, &metals.gold, |p| {
            if p.deep < 0.98 {
                return metals.gold.at(&crate::feed::motion::relief::Spot { u: p.u * 0.02, v: p.v * 0.03, ..*p });
            }
            // Black enamel, with the room's light across it.
            let k = smooth(1.0 - ((p.u * 0.6 + p.v + 26.0 + yaw * 90.0) / 15.0).abs());
            mix([16, 10, 24], [120, 104, 150], k * 0.42)
        });
        self.price.stand(s, metals, &eye, ([0.0, 0.0, -3.0], turn, 28.5), 0.10);
        for (i, (dx, dy)) in [(-67.0, -26.0), (67.0, -24.0), (-49.0, 13.0), (19.0, -14.0), (52.0, 12.0)].into_iter().enumerate() {
            let flash = winks(i as u32 + 1, t + yaw * 0.4, 3.4);
            star(s, up(dx * yaw.cos(), dy), 44.0, flash);
        }
    }
}

/// How a deal went, cut out and hung up.
struct Plate {
    how: Deal,
    says: &'static str,
    ice: Ice,
    wide: f32,
}

impl Plate {
    fn new(how: Deal) -> Plate {
        let says = cry(how).t();
        let w = word(&BLACK_LETTERS, says, 0.02);
        Plate { how, says, ice: Ice::new(w.path().moved(&Map::shift(-w.wide / 2.0, -0.5)), 0.10, 74.0, 0.082, 0.0), wide: w.wide }
    }

    fn cap(&self) -> f32 {
        (318.0 / self.wide).min(76.0)
    }

    /// It, `ago` seconds after, about `at`.
    fn hang(&self, s: &mut Room, metals: &Metals, at: P, ago: f32, t: f32) {
        let long = DEAL_MS as f32 / 1000.0;
        let gone = off(span(ago, long - 0.45, 0.42));
        // Slammed on, from in front of the picture.
        let near = 1.0 - span(ago, 0.0, 0.17);
        let cap = self.cap();
        let no = matches!(self.how, Deal::Had | Deal::NotYours | Deal::SoldOut);
        let shake = if no { rung(ago - 0.17, 5.0, 4.5) * 13.0 } else { 0.0 };
        let yaw = (t * 1.6).sin() * 0.16 + rung(ago - 0.17, 2.0, 3.4) * if no { 0.1 } else { 0.42 };
        let pitch = -rung(ago - 0.17, 2.6, 4.0) * 0.4;
        let place = (at.0 + shake, at.1 - gone * 230.0 - near * 60.0);
        let eye = front_on(place);
        let put = ([0.0, 0.0, -540.0 * near * near], [pitch, yaw, -0.055], cap);
        let hit = (-(ago - 0.17).max(0.0) * 5.0).exp() * f32::from(u8::from(ago > 0.15));
        if hit > 0.02 && !no {
            s.glow.spot(at, 330.0, light([255, 214, 130], 0.9 * hit));
        }
        bling::edged(s, self.ice.cut.path(), &eye.card(put.0, put.1, put.2), 5.0);
        match self.how {
            Deal::Sold => self.ice.stand(s, metals, &eye, put, 0.24),
            Deal::Returned => s.stand(&self.ice.cut, &eye, put, 0.24, &metals.chrome, |p| if p.deep < 0.6 { metals.gold.at(p) } else { metals.chrome.at(p) }),
            _ => s.stand(&self.ice.cut, &eye, put, 0.24, &metals.gold, |p| metals.gold.at(p)),
        }
        if !no && gone < 0.01 && near <= 0.0 {
            let half = self.wide * cap / 2.0;
            for i in 0..5u32 {
                let (x, y) = ((i as f32 / 4.0 * 2.0 - 1.0) * half * 0.96, if i % 2 == 0 { -cap * 0.46 } else { cap * 0.42 });
                star(s, (place.0 + x * yaw.cos(), place.1 + y - x * 0.055), 62.0, winks(20 + i, t, 1.5).max(hit * f32::from(u8::from(i % 2 == 0))));
            }
        }
    }
}

/// Money for a sale: as many coins as it takes, and none of them worth anything. For a return, they go back where they came from. `about`:
/// where they come out of.
fn money(s: &mut Room, how: Deal, ago: f32, about: P, many: u32, r: f32) {
    let back = match how {
        Deal::Sold => false,
        Deal::Returned => true,
        _ => return,
    };
    for i in 0..many {
        let from = 0.16 + chance(i, 1) * 0.9;
        let at = if back { from + 1.9 - ago } else { ago - from };
        if !(0.0..2.2).contains(&at) {
            continue;
        }
        let (vx, vy) = ((chance(i, 2) - 0.5) * 620.0, -120.0 - chance(i, 3) * 330.0);
        let (x, y) = (about.0 + (chance(i, 4) - 0.5) * 200.0 + vx * at, about.1 + vy * at + 430.0 * at * at);
        if y < TALL + r {
            coin(s, (x, y), r * (0.75 + chance(i, 5) * 0.6), chance(i, 6) * TAU + at * (chance(i, 7) - 0.5) * 6.0, at * (6.0 + chance(i, 8) * 8.0) + chance(i, 9) * 6.0);
        }
    }
}

// --- Between one thing and the next ---------------------------------------------------------------------------------------------------

/// Where the wheel is as it rolls by, `at` ms from when the one thing gives way to the next: how far across, -1 before the picture, 0 all over
/// it, 1 after; and whether it's all there is to see.
fn rolls(at: i64) -> (f32, bool) {
    let at = at as f32;
    if at < -50.0 {
        (out(span(at, WIPE_MS.0 as f32, -50.0 - WIPE_MS.0 as f32)) - 1.0, false)
    } else if at < 500.0 {
        (0.0, true)
    } else {
        let k = span(at, 500.0, WIPE_MS.1 as f32 - 500.0);
        (k * k * (0.35 + 0.65 * k), false)
    }
}

/// Where it is as it does, and how big: across, down, and out to its rim's edge.
fn rolling(s: &Room, at: f32) -> (f32, f32, f32) {
    let (mx, my) = s.middle();
    let r = mx.hypot(my) / TIRE * 1.02;
    (mx + rolls(at as i64).0 * (mx + r * TIRE + 8.0), my, r)
}

/// The wheel rolling by, but for its blades.
fn roll_still(s: &mut Room, wheel: &Wheel, at: i64) {
    let (x, y, r) = rolling(s, at as f32);
    wheel.still(s, &put(x, y, r, 0.0), (x - s.middle().0) / r);
}

/// And those: it stops, and they don't.
fn roll_spinning(s: &mut Room, wheel: &Wheel, at: i64) {
    let ((x, y, r), middle, t) = (rolling(s, at as f32), s.middle().0, at as f32 / 1000.0);
    let before = rolling(s, at as f32 - 50.0).0;
    // How fast it's rolling, near enough, for them to be turned by that too.
    let fast = (x - before) / 0.05 / r;
    wheel.spinning(s, |a| put(x, y, r, a), t, |now| (x - middle) / r + fast * (now - t) + now * 3.6, false);
}

// --- A set ------------------------------------------------------------------------------------------------------------------------

/// Whether there's money in it: not for what's quiet, nor what's soup.
fn pays(item: Item) -> bool {
    !matches!(item, Item::Peace | Item::Pot)
}

/// What a deal says for itself, big.
fn cry(how: Deal) -> t::Id {
    match how {
        Deal::Sold => t::SOLD,
        Deal::Returned => t::RETURNED,
        Deal::Had => t::HAD,
        Deal::NotYours => t::NOT_YOURS,
        Deal::SoldOut => t::SOLD_OUT,
    }
}

/// And what the host has to say about it.
fn answer(show: &Show, how: Deal) -> t::Id {
    match how {
        // What's hung up on says so itself, twice, before he's a word to say of it.
        Deal::Returned if show.item == Item::Hold && matches!(show.deal, Some((_, 800..))) => t::HUNG_UP,
        Deal::Returned if show.item == Item::Bug => t::BUG_FIXED,
        Deal::Sold => t::SAYS_SOLD,
        Deal::Returned => t::SAYS_RETURNED,
        Deal::Had => t::SAYS_HAD,
        Deal::NotYours => t::SAYS_NOT_YOURS,
        Deal::SoldOut => show.item.how_out(),
    }
}

/// What he has to say with no key pressed: what it's for, and as its time runs out, that it does; but nobody's sold what they have.
fn says(show: &Show) -> t::Id {
    match show.item.number() % 3 {
        _ if show.has && show.item == Item::Cooker && crate::cooker::on_for() < 86_400_000 => t::COOKER_FRESH,
        _ if show.has => show.item.pitch().yours,
        _ if show.left > HURRIES => show.item.pitch().why,
        0 => t::HURRY_1,
        1 => t::HURRY_2,
        _ => t::HURRY_3,
    }
}

/// What a set of one size draws with, kept from one picture to the next.
struct Small {
    room: Room,
    empty: Vec<u8>,
    view: View,
    wheel: Wheel,
    kilns: Kilns,
    name: Path,
    /// The host, who's only on a set when he's all there is on it.
    host: Option<Option<Host>>,
}

impl Small {
    fn new(w: usize, h: usize) -> Small {
        let mut s = Room::new(w, h);
        let view = View::new((s.middle().0, 188.0), 960.0);
        let wheel = Wheel::new();
        room(&mut s, &wheel, &view);
        let empty = s.pixels().to_vec();
        Small { room: s, empty, view, wheel, kilns: Kilns::default(), name: bling::name(), host: None }
    }
}

thread_local! {
    /// For the sizes of set there are.
    static SMALL: RefCell<Vec<Small>> = const { RefCell::new(Vec::new()) };
}

/// The channel on a set, its number about to go over it or not.
pub(super) fn on_a_set(c: &mut Canvas, show: &Show, now: i64, number: bool) {
    let scale = (c.h / 48).max(1);
    let covered = show.wipe.is_some_and(|at| rolls(at).1);
    SMALL.with_borrow_mut(|all| {
        let i = all.iter().position(|s| (s.room.w, s.room.h) == (c.w, c.h)).unwrap_or_else(|| {
            all.truncate(3);
            all.insert(0, Small::new(c.w, c.h));
            0
        });
        let Small { room, empty, view, wheel, kilns, name, host } = &mut all[i];
        let close = host::close(show).filter(|_| show.wipe.is_none());
        if let Some((ago, big)) = close {
            if let Some(host) = host.get_or_insert_with(Host::new) {
                host.close_up(room, ago, now.rem_euclid(3_600_000) as f32 / 1000.0, "", big);
                room.develop();
            }
        } else if !covered {
            room.pixels_mut().copy_from_slice(empty);
            let tall = ((view.middle.1 * room.k) as usize * 2).min(c.h);
            stand(room, kilns, wheel, view, show, now, (c.w, tall));
            if let Some((how, ago)) = show.deal.filter(|_| pays(show.item)) {
                money(room, how, ago as f32 / 1000.0, (room.middle().0, 90.0), 16, 26.0);
            }
        }
        if let Some(at) = show.wipe {
            roll_still(room, wheel, at);
            roll_spinning(room, wheel, at);
            // Its name, as big as goes, while there's nothing else.
            if rolls(at).0.abs() < 0.12 {
                let (mx, my) = room.middle();
                let m = put(mx, my + 10.0, mx * 2.0 / 2.95, 0.0);
                for (dx, dy) in [(-13.0, 0.0), (13.0, 0.0), (0.0, -13.0), (0.0, 13.0), (13.0, 13.0)] {
                    room.fill(name, &m.then(Map::shift(dx, dy)), INK);
                }
                room.fill(name, &m, Paint::Along((0.0, my - 120.0), (0.0, my + 130.0), &[(0.0, [255, 246, 190]), (0.45, [255, 214, 96]), (0.55, [206, 134, 24]), (1.0, [255, 226, 130])]));
            }
        }
        c.px.copy_from_slice(room.pixels());
    });
    if show.wipe.is_some() {
        return;
    }
    if !number {
        c.text("H$N", 2 * scale, 2 * scale, scale, WHITE, true);
    }
    // The strip along the bottom: what it's called, what it costs, and what to do about it.
    let tall = 9 * scale;
    let top = c.h - tall;
    let (ground, ink) = match show.deal {
        Some((_, ago)) if ago / 300 % 2 == 0 => (GOLD, RED),
        Some(_) => (RED, WHITE),
        None => ([18, 14, 26], WHITE),
    };
    for y in top..c.h {
        for x in 0..c.w {
            c.set(x, y, if y < top + scale { GOLD } else { ground });
        }
    }
    let name = show.item.pitch().name.t().to_uppercase();
    let line = match show.deal {
        _ if show.asks.is_some() => t::PEACE_OVER_SET.t().to_string(),
        Some(_) if host::close(show).is_some() && host::told(show) => t::POT_OVER.t().to_string(),
        Some((how, _)) => cry(how).t().to_string(),
        None => match show.into / 3_000 % 3 {
            0 => name,
            1 => "$0.00".to_string(),
            _ if show.has => t::YOURS.t().to_string(),
            _ if show.out => t::SOLD_OUT.t().to_string(),
            _ => t::BUY_NOW.t().to_string(),
        },
    };
    // One too long for the set goes along, once it's been seen from the start.
    let across = (c.w.saturating_sub(2 * scale) / (4 * scale)).max(1);
    let over = line.chars().count().saturating_sub(across);
    let gone = ((show.into % 3_000 - 700).max(0) / 160) as usize;
    let shown: String = line.chars().skip(gone.min(over)).take(across).collect();
    let ink = if show.deal.is_none() && line == "$0.00" { GOLD } else { ink };
    c.text(&shown, c.w.saturating_sub(text_width(&shown, scale)) / 2, top + 3 * scale, scale, ink, false);
}

// --- The pop-out ------------------------------------------------------------------------------------------------------------------

/// Where the wheel is, the price's chain, a deal's word, and the host.
const MIDDLE: P = (350.0, 172.0);
const BIG: f32 = 630.0;
const CHAIN: f32 = 520.0;
const CRY: P = (394.0, 88.0);
const HOST: P = (554.0, 340.0);
/// How much of the picture what's for sale can take, in pixels.
const REGION: (usize, usize) = (232, 236);

pub(super) struct Stage {
    page: Pic,
    room: Room,
    empty: Vec<u8>,
    view: View,
    wheel: Wheel,
    kilns: Kilns,
    metals: Metals,
    name: Ice,
    /// Its name as it is on the panel; and the chain along over how a thing's had.
    small_name: Glass,
    trim: Glass,
    pendant: Pendant,
    host: Option<Host>,
    plate: Option<Plate>,
    panels: Panels,
    /// The wheel as it stands all over the picture, but for its blades: only while it does.
    behind: Vec<u8>,
}

impl Stage {
    pub fn new() -> Stage {
        let mut s = Room::new(SCREEN_W, SCREEN_H);
        let (view, wheel, metals) = (View::new(MIDDLE, BIG), Wheel::new(), Metals::new());
        let name = Ice::new(bling::name(), 0.075, 128.0, 0.062, 0.0);
        let less = Ice::new(bling::name(), 0.085, 76.0, 0.105, 0.30);
        // On the panel it never moves: once on black, once on white, and it's glass.
        let [black, white] = [[0u8; 3], [255; 3]].map(|ground| {
            s.ground(ground);
            let eye = front_on((131.0, 64.0));
            let put = ([0.0, 0.0, 0.0], [0.05, -0.24, 0.0], 50.0);
            bling::edged(&mut s, less.cut.path(), &eye.card(put.0, put.1, put.2), 1.6);
            less.stand(&mut s, &metals, &eye, put, 0.16);
            s.pixels().to_vec()
        });
        let small_name = Glass::between(&black, &white, Rect::new(panels::PANEL.x, panels::PANEL.y, panels::PANEL.w, 66));
        room(&mut s, &wheel, &view);
        let empty = s.pixels().to_vec();
        let [black, white] = [[0u8; 3], [255; 3]].map(|ground| {
            s.ground(ground);
            let y = panels::HOW as f32;
            rope(&mut s, &[(-8.0, y), (320.0, y), (648.0, y)], 8.0, 0.6);
            s.pixels().to_vec()
        });
        let trim = Glass::between(&black, &white, Rect::new(0, panels::HOW as usize - 6, SCREEN_W, 12));
        let host = Host::new();
        Stage { page: Pic::new(SCREEN_W, SCREEN_H), room: s, empty, view, wheel, kilns: Kilns::with_hands(), metals, name, small_name, trim, pendant: Pendant::new(), host, plate: None, panels: Panels::default(), behind: Vec::new() }
    }

    pub fn pixels(&self) -> &[u8] {
        &self.page.px
    }

    /// The screen at `now`: what of it changed.
    pub fn draw(&mut self, show: &Show, now: i64) -> Vec<Rect> {
        let t = now.rem_euclid(3_600_000) as f32 / 1000.0;
        let covered = show.wipe.is_some_and(|at| rolls(at).1);
        if let Some((ago, big)) = host::close(show)
            && show.wipe.is_none()
            && let Some(host) = &mut self.host
        {
            // He's all there is to see.
            let says = if !host::told(show) { "" } else if big { t::POT_OVER.t() } else { t::PEACE_OVER.t() };
            host.close_up(&mut self.room, ago, t, says, big);
            self.room.develop();
            self.page.px.copy_from_slice(self.room.pixels());
            (self.behind, self.plate) = (Vec::new(), None);
            return vec![Rect::new(0, 0, SCREEN_W, SCREEN_H)];
        }
        if covered {
            // For when it's seen again.
            self.panels.read(show, now, true);
        } else {
            self.scene(show, now, t);
        }
        match show.wipe {
            Some(at) => {
                // What's behind it first, whole, for it to roll over.
                if !covered {
                    self.words(show, now);
                    self.room.pixels_mut().copy_from_slice(&self.page.px);
                }
                self.wipe(at);
                self.room.develop();
                self.page.px.copy_from_slice(self.room.pixels());
            }
            None => {
                self.behind = Vec::new();
                self.words(show, now);
            }
        }
        vec![Rect::new(0, 0, SCREEN_W, SCREEN_H)]
    }

    /// Everything that moves.
    fn scene(&mut self, show: &Show, now: i64, t: f32) {
        let s = &mut self.room;
        s.pixels_mut().copy_from_slice(&self.empty);
        // What the wheel's over already as it rolls by, there's no need of.
        let rolls = show.wipe.map(|at| rolling(s, at as f32));
        let seen = |l: f32, top: f32, r: f32, low: f32| rolls.is_none_or(|(x, y, big)| [(l, top), (r, top), (l, low), (r, low)].into_iter().any(|c| (c.0 - x).hypot(c.1 - y) > big * TIRE - 2.0));
        if seen(MIDDLE.0 - 190.0, 50.0, MIDDLE.0 + 190.0, 346.0) {
            stand(s, &mut self.kilns, &self.wheel, &self.view, show, now, REGION);
        }
        // The wheel's edge catches the lamps.
        let rim = self.view.lying(BLADES_AT, WHEEL, 0.0);
        for (i, a) in [(0u32, -2.45f32), (1, -0.62), (2, 2.6)] {
            star(s, rim.at((a.cos() * 0.97, a.sin() * 0.97)), 40.0, winks(60 + i, t, 3.8) * 0.9);
        }
        let ago = show.deal.map(|(_, ago)| ago as f32 / 1000.0);
        if let Some((how, _)) = show.deal
            && let Some(ago) = ago
            && pays(show.item)
        {
            money(s, how, ago, (MIDDLE.0, 150.0), 74, 14.0);
        }
        let mut shook = 0.0;
        if !show.alone
            && seen(470.0, 210.0, 640.0, 346.0)
            && let Some(host) = &mut self.host
        {
            shook = host.stand(s, HOST, t, show);
        }
        // A deal's word has its place while it's up: it's whipped away, and let down again after.
        let long = DEAL_MS as f32 / 1000.0;
        let pulled = ago.map_or(0.0, |ago| off(span(ago, 0.0, 0.16)) * (1.0 - out(span(ago, long - 0.4, 0.4))));
        let knock = ago.map_or(show.into as f32 / 1000.0 - 0.4, |ago| ago - long + 0.3);
        if seen(440.0, 0.0, 600.0, 110.0) {
            self.pendant.hang(s, &self.metals, CHAIN, t, knock, pulled, shook);
        }
        match show.deal {
            Some((how, _)) => {
                if self.plate.as_ref().is_none_or(|p| p.how != how || p.says != cry(how).t()) {
                    self.plate = Some(Plate::new(how));
                }
                if let (Some(plate), Some(ago)) = (&self.plate, ago) {
                    plate.hang(s, &self.metals, CRY, ago, t);
                }
            }
            None => self.plate = None,
        }
        s.develop();
    }

    /// The scene onto the page, and what there is to read over it.
    fn words(&mut self, show: &Show, now: i64) {
        self.page.px.copy_from_slice(self.room.pixels());
        // At a deal there's its word to be cut out first: what there is to read can wait a picture.
        if !matches!(show.deal, Some((_, ago)) if ago < 40) {
            self.panels.read(show, now, false);
        }
        self.panels.over(&mut self.page.px);
        self.small_name.over(&mut self.page.px);
        self.trim.over(&mut self.page.px);
        panels::clock(&mut self.page, show.left);
        let said = match show.deal {
            Some((how, _)) => filled(answer(show, how), show.item, now),
            None => filled(says(show), show.item, now),
        };
        if show.alone {
            panels::note(&mut self.page, t::ALONE.t(), 522, HOST.1 as i32 - 6);
        } else {
            panels::bubble(&mut self.page, &said, HOST.0 as i32 - 10, 226);
        }
    }

    /// The wheel over all of it, and the channel's name on the wheel.
    fn wipe(&mut self, at: i64) {
        let s = &mut self.room;
        let (x, covered) = rolls(at);
        if !covered || self.behind.is_empty() {
            roll_still(s, &self.wheel, at);
            self.behind = if covered { s.pixels().to_vec() } else { Vec::new() };
        } else {
            s.pixels_mut().copy_from_slice(&self.behind);
        }
        roll_spinning(s, &self.wheel, at);
        let secs = at as f32 / 1000.0;
        // The name comes up out of the hub as it stops, and is left there as it goes.
        let up = past(span(secs, -0.26, 0.30), 1.4) * (1.0 - off(span(secs, 0.60, 0.24)));
        if up <= 0.02 {
            return;
        }
        let (mx, my) = s.middle();
        let eye = front_on((mx + x * (mx + mx.hypot(my) * 1.02 + 8.0), my));
        let yaw = 0.42 * (1.0 - smooth(span(secs, -0.26, 0.95))) - 0.16;
        let put = ([0.0, 0.0, 0.0], [0.07, yaw, -0.03], 176.0 * up);
        let hot = held(secs + 0.3, 1.2, 0.3, 0.3);
        s.glow.spot((mx, my), 330.0, light([255, 206, 110], 0.26 * hot));
        bling::edged(s, self.name.cut.path(), &eye.card(put.0, put.1, put.2), 7.0);
        self.name.stand(s, &self.metals, &eye, put, 0.22);
        let card = eye.card(put.0, put.1, put.2);
        for (i, p) in [(-1.24, -0.52), (-0.06, -0.52), (1.22, 0.66), (0.52, -0.46), (-0.72, 0.52)].into_iter().enumerate() {
            let flash = hop(span(secs, -0.05 + i as f32 * 0.11, 0.34));
            star(s, card.at(p), 116.0, flash * up.min(1.0));
        }
    }
}
