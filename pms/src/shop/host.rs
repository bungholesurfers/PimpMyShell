//! H$N's host: channel 3's crab in candy red with a clear coat on it, and the chain he wears. He stands beside the wheel and keeps time; in the
//! stock pot he keeps it from in there, with the lid for a hat (`Item::Pot`); behind a medallion he's bought too big for him, he tries to
//! (`Item::Chain`). And his face, as big as the picture, for what he has to say from close by.

use std::f32::consts::{PI, TAU};
use std::sync::{Once, OnceLock};

use super::bling::{INK, rope, star, winks};
use super::panels::BLACK_LETTERS;
use super::{Deal, Item, Show, wares};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{hop, lerp, off, out, rung, smooth, span};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::letters::{Set, word};
use crate::feed::motion::relief::Finish;
use crate::feed::motion::sheet::Sheet;
use crate::feed::motion::{How, Paint, Stage as Room, TALL, faint};
use crate::feed::pic::{Rgb, mix};
use crate::feed::shape::{Map, P};
use pms_draw::solid::{Cam, Ctx, Frame, Mesh};

/// How much of his own size he's shown at beside the wheel.
const SIZE: f32 = 0.80;

/// The letters over his face when he's told what's what.
static OVER: Cast = Cast { role: "the host's last word", cuts: &[Cut::new("Impact", 400, NORMAL), Cut::new("Arial Black", 900, NORMAL)], track: 0.02 };

/// He, cut out, so many dots tall.
struct Him {
    sheet: Sheet,
    w: f32,
    h: f32,
}

impl Him {
    fn new(tall: usize) -> Option<Him> {
        let k = tall as f32 / 132.0;
        let line = (3.0 * k).round() as usize;
        let round = 13.0 * k;
        let (w, h, mask) = crate::tv::crab_mask(tall)?;
        let (wide, high) = (w + 2 * line, h + 2 * line);
        let of = |x: i32, y: i32| if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h { f32::from(mask[y as usize * w + x as usize]) / 255.0 } else { 0.0 };
        let on = |i: usize| of((i % wide) as i32 - line as i32, (i / wide) as i32 - line as i32);
        // How far each place is from the edge: in from it, where he's red; out from him, for the line round him.
        let far = |inside: bool| {
            let mut near: Vec<f32> = (0..wide * high).map(|i| if (on(i) > 0.5) == inside { 1e4 } else { 0.0 }).collect();
            let steps: [(i32, i32, f32); 4] = [(-1, 0, 1.0), (0, -1, 1.0), (-1, -1, 1.414), (1, -1, 1.414)];
            for back in [false, true] {
                for i in 0..wide * high {
                    let i = if back { wide * high - 1 - i } else { i };
                    let (x, y) = ((i % wide) as i32, (i / wide) as i32);
                    for (dx, dy, step) in steps {
                        let (nx, ny) = if back { (x - dx, y - dy) } else { (x + dx, y + dy) };
                        if nx >= 0 && ny >= 0 && (nx as usize) < wide && (ny as usize) < high {
                            near[i] = near[i].min(near[ny as usize * wide + nx as usize] + step);
                        }
                    }
                }
            }
            near
        };
        let (near, away) = (far(true), far(false));
        // And how high he stands there: round, as he'd be blown up.
        let mut up: Vec<f32> = near.iter().map(|d| (1.0 - (1.0 - (d / round).min(1.0)).powi(2)).max(0.0).sqrt() * round * 0.8).collect();
        let reach = k.round().max(1.0) as i32;
        for _ in 0..3 {
            let was = up.clone();
            let at = |x: i32, y: i32| was[y.clamp(0, high as i32 - 1) as usize * wide + x.clamp(0, wide as i32 - 1) as usize];
            for (i, v) in up.iter_mut().enumerate() {
                let (x, y) = ((i % wide) as i32, (i / wide) as i32);
                *v = (at(x, y) * 2.0 + at(x - reach, y) + at(x + reach, y) + at(x, y - reach) + at(x, y + reach)) / 6.0;
            }
        }
        let coat = Finish::candy([236, 44, 26]);
        let sheet = Sheet::new(wide, high, |x, y| {
            let i = y * wide + x;
            let there = on(i);
            let lined = (line as f32 + 0.6 - away[i]).clamp(0.0, 1.0);
            let at = |x: usize, y: usize| up[y.min(high - 1) * wide + x.min(wide - 1)];
            let (gx, gy) = (at(x.saturating_sub(1), y) - at(x + 1, y), at(x, y.saturating_sub(1)) - at(x, y + 1));
            let l = (gx * gx + gy * gy + 4.0).sqrt();
            (mix(INK, coat.facing(gx / l, gy / l), there), lined.max(there))
        });
        Some(Him { sheet, w: wide as f32, h: high as f32 })
    }
}

/// A mesh as it's seen from the front and a little over it, cut out: `w` by `h` units about `middle` metres up, `each` pixels a unit; a metre's
/// `big` units.
fn cut_out(mesh: &Mesh, middle: f32, big: f32, (w, h): (usize, usize)) -> Sheet {
    const FAR: f32 = 9.0;
    let (rw, rh) = (w * 2, h * 2);
    let fov = (rh as f32 / 2.0 / (big * 2.0 * FAR)).atan().to_degrees() * 2.0;
    let cam = Cam::new([0.0, middle + FAR * 0.34, -FAR * 0.94], [0.0, middle, 0.0], fov, rw, rh);
    let mut fr = Frame::of(rw, rh, vec![[0; 3]; rw * rh], vec![f32::MAX; rw * rh], vec![0; rw * rh]);
    fr.draw(mesh, &cam, 0.62, &Ctx::default());
    Sheet::new(w, h, |x, y| {
        let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| (y * 2 + dy) * rw + x * 2 + dx);
        let on: Vec<usize> = four.into_iter().filter(|i| fr.z[*i] != f32::MAX).collect();
        let n = on.len().max(1) as u32;
        (std::array::from_fn(|c| (on.iter().map(|i| u32::from(fr.c[*i][c])).sum::<u32>() / n) as u8), on.len() as f32 / 4.0)
    })
}

/// What he's got himself into, or under, made the first time there's any.
struct Pot {
    inside: Sheet,
    front: Sheet,
    lid: Sheet,
}

/// How big a metre of the pot is where he is, and how much of the picture it takes there.
const POT_BIG: f32 = 66.0;
const POT_SHEET: (usize, usize) = (156, 112);
const POT_MIDDLE: f32 = 0.62;

impl Pot {
    fn new() -> Pot {
        let of = |part: wares::Part| {
            let mut m = Mesh::new();
            wares::pot_part(part, &mut m);
            cut_out(&m, POT_MIDDLE, POT_BIG, POT_SHEET)
        };
        Pot { inside: of(wares::Part::Inside), front: of(wares::Part::Front), lid: of(wares::Part::Lid) }
    }
}

pub(super) struct Host {
    him: Him,
    pot: Option<Pot>,
    medal: Option<Sheet>,
}

/// How big his medallion is where he is: from its middle to its edge.
const MEDAL: f32 = 41.0;

/// How long the hook takes to let it down, and how long before it's let go of; and to be there again, and have it.
const LOWERS: f32 = 1.5;
const LETS_GO: f32 = 1.75;
const TAKES: f32 = 0.55;

impl Host {
    pub fn new() -> Option<Host> {
        Some(Host { him: Him::new(132)?, pot: None, medal: None })
    }

    /// He, standing at `foot`: he keeps time, and jumps for a sale. `t`, seconds. Gives back how hard he's just come down, if he's heavy: what's
    /// hung over him feels it.
    pub fn stand(&mut self, s: &mut Room, foot: P, t: f32, show: &Show) -> f32 {
        if matches!(show.item, Item::Pot | Item::Peace) {
            get_ready();
        }
        let of = |item: Item| show.deal.filter(|_| show.item == item).map(|(how, ago)| (how, ago as f32 / 1000.0));
        if show.potted {
            self.in_pot(s, foot, t, match of(Item::Pot) { Some((Deal::Sold, ago)) => ago, _ => 9.0 });
            return 0.0;
        }
        let chain = of(Item::Chain);
        // It's on him from when it's let go of, till it's taken.
        let under = match chain {
            Some((Deal::Sold, ago)) => ago >= LOWERS,
            Some((Deal::Returned, ago)) => ago < TAKES,
            _ => show.chained,
        };
        let peace = show.item == Item::Peace;
        let jumps = matches!(show.deal, Some((Deal::Sold, _))) && !peace && !show.chained;
        // Out of the pot, or out from under it: up like a cork.
        let freed = match (of(Item::Pot), chain) {
            (Some((Deal::Returned, ago)), _) => ago,
            (_, Some((Deal::Returned, ago))) => ago - TAKES,
            _ => -1.0,
        };
        let cork = if (0.0..0.9).contains(&freed) { hop(freed / 0.9) * 26.0 } else { 0.0 };
        let beat = if peace { 0.5 } else { t * if jumps { 2.6 } else { 0.95 } };
        let up = (beat * PI).sin().abs();
        let (high, squash) = if under { (up * 1.0, 1.0) } else if jumps { (up * 17.0, 1.0 + 0.10 * (up - 0.5)) } else if peace { (0.0, 1.0) } else { (up * 3.0, 1.0 + 0.045 * (up - 0.6)) };
        let landed = matches!(chain, Some((Deal::Sold, _))).then(|| chain.map_or(0.0, |c| c.1) - LOWERS).filter(|ago| *ago >= 0.0);
        let squash = squash - landed.map_or(0.0, |ago| rung(ago, 3.0, 4.0) * 0.16) + cork * 0.004;
        let lean = if peace { 0.0 } else { (beat * PI).cos() * if jumps { 0.09 } else if under { 0.012 } else { 0.035 } };
        let high = high + cork;
        s.fill(&Path::ellipse((foot.0, foot.1 - 3.0), 46.0 - high * 0.5, 6.0), &Map::ID, faint([0; 3], 0.5));
        let m = Map([SIZE / squash, 0.0, 0.0, 0.0, SIZE * squash, 0.0]).then(Map::turn(lean)).then(Map::shift(foot.0, foot.1 - high));
        let (w, h) = (self.him.w, self.him.h);
        s.sheet(&self.him.sheet, [-w / 2.0, -h, w, h], &m, How::Over, 1.0);
        if !under {
            self.chain(s, &m, t, beat);
        }
        // The big one: it stands on the floor, and he's behind it.
        let hangs = match chain {
            Some((Deal::Sold, ago)) if ago < LETS_GO + 0.9 => Some((lerp(-150.0, 0.0, drop(span(ago, 0.0, LOWERS))), ago < LETS_GO, off(span(ago, LETS_GO, 0.9)) * -420.0)),
            Some((Deal::Returned, ago)) => {
                let away = off(span(ago, TAKES, 1.1)) * -430.0;
                Some((away, ago >= 0.42, lerp(-330.0, 0.0, out(span(ago, 0.0, 0.42)))))
            }
            _ => None,
        };
        let there = show.chained || matches!(chain, Some((Deal::Returned, ago)) if ago < TAKES + 1.1);
        if there {
            let lift = hangs.map_or(0.0, |h| h.0 * 2.0);
            let clank = if under && landed.is_none_or(|a| a > 1.0) { -(up * 1.0) } else { 0.0 };
            let at = (foot.0 - 2.0, foot.1 - MEDAL + 3.0 + lift + clank);
            self.medallion(s, &m, at, t, under);
        }
        if let Some((_, held, gone)) = hangs {
            let lift = hangs.map_or(0.0, |h| h.0 * 2.0);
            let ring = (foot.0 - 2.0, foot.1 - MEDAL * 2.0 - 2.0 + if held { lift } else { gone });
            hook(s, if held || matches!(chain, Some((Deal::Sold, _))) { ring } else { (ring.0, ring.1.min(foot.1 - MEDAL * 2.0 - 2.0)) });
        }
        // Coming down with that on is something the whole room hears about.
        if under && landed.is_none_or(|ago| ago > 0.6) { 0.25 * (1.0 - span((beat.fract() - 0.0).abs(), 0.0, 0.25)) } else { landed.map_or(0.0, |ago| (-(ago * 4.0)).exp()) }
    }

    /// His own chain: round what he has for a neck, and a dollar sign that's worth as much as anything here.
    fn chain(&self, s: &mut Room, m: &Map, t: f32, beat: f32) {
        let (w, h) = (self.him.w, self.him.h);
        let sway = (t * 2.0 - 0.6).sin() * 0.03 * w + (beat * PI - 0.7).cos() * 0.025 * w;
        let around: Vec<P> = (0..=12).map(|i| i as f32 / 12.0).map(|k| (lerp(-0.235, 0.235, k) * w + hop(k) * sway * 0.6, -h * (0.335 - 0.245 * hop(k).powf(0.8)))).map(|p| m.at(p)).collect();
        rope(s, &around, 4.6, t * 2.0);
        let at = m.at((sway * 0.7, -h * 0.045));
        s.fill(&Path::circle(at, 11.5), &Map::ID, INK);
        s.fill(&Path::circle(at, 10.4), &Map::ID, Paint::Along((at.0 - 8.0, at.1 - 9.0), (at.0 + 8.0, at.1 + 9.0), &[(0.0, [255, 246, 196]), (0.45, [232, 170, 56]), (0.55, [150, 88, 14]), (1.0, [250, 206, 104])]));
        s.fill(&Path::circle(at, 7.8), &Map::ID, [26, 16, 30]);
        let sign = word(&BLACK_LETTERS, "$", 0.0);
        s.say(&sign, (at.0, at.1 - 5.0), 10.0, Set::Middle, [240, 246, 255]);
        star(s, (at.0 + 5.0, at.1 - 6.0), 30.0, winks(40, t, 4.6));
    }

    /// The big one, its middle `at`, and what it hangs round his neck by if he's `under` it.
    fn medallion(&mut self, s: &mut Room, m: &Map, at: P, t: f32, under: bool) {
        let medal = self.medal.get_or_insert_with(|| {
            let mut mesh = Mesh::new();
            wares::medallion(0, false, &mut mesh);
            let side = (MEDAL * 2.0 + 10.0) as usize;
            cut_out(&mesh, 0.9, MEDAL / 0.90, (side, side))
        });
        let (w, h) = (self.him.w, self.him.h);
        if under {
            for side in [-1.0f32, 1.0] {
                let (from, to) = (m.at((side * 0.20 * w, -h * 0.40)), (at.0 + side * 9.0, at.1 - MEDAL + 3.0));
                let sag: Vec<P> = (0..=8).map(|i| i as f32 / 8.0).map(|k| (lerp(from.0, to.0, k), lerp(from.1, to.1, k) + hop(k) * 7.0)).collect();
                rope(s, &sag, 7.6, t * 2.0 + side);
            }
        }
        s.fill(&Path::ellipse((at.0, at.1 + MEDAL - 1.0), 34.0, 5.0), &Map::ID, faint([0; 3], 0.55));
        let side = medal.w as f32;
        s.sheet(medal, [-side / 2.0, -side / 2.0, side, side], &Map::shift(at.0, at.1), How::Over, 1.0);
        for (i, (x, y)) in [(-0.62, -0.55), (0.6, 0.42), (0.1, -0.8)].into_iter().enumerate() {
            star(s, (at.0 + x * MEDAL, at.1 + y * MEDAL), 54.0, winks(41 + i as u32, t, 2.7));
        }
    }

    /// He, in the pot, `ago` seconds after he got in: he keeps time in there, and his hat with him.
    fn in_pot(&mut self, s: &mut Room, foot: P, t: f32, ago: f32) {
        let pot = self.pot.get_or_insert_with(Pot::new);
        let (pw, ph) = (POT_SHEET.0 as f32, POT_SHEET.1 as f32);
        // Where the pot's own middle is, for it to stand where he did.
        let at = Map::shift(foot.0 - 2.0, foot.1 - POT_MIDDLE * POT_BIG * 0.94 - 8.0);
        let all = [-pw / 2.0, -ph / 2.0, pw, ph];
        s.fill(&Path::ellipse((foot.0 - 2.0, foot.1 - 4.0), 66.0, 9.0), &Map::ID, faint([0; 3], 0.5));
        s.sheet(&pot.inside, all, &at, How::Over, 1.0);
        // In he goes: up, over, and down.
        let into = span(ago, 0.0, 0.55);
        let jump = hop(into) * 58.0;
        let beat = t * 0.95;
        let bob = if ago > 1.0 { (beat * PI).sin().abs() * 3.0 } else { -rung(ago - 0.55, 3.0, 4.0) * 6.0 * f32::from(u8::from(ago > 0.55)) };
        let lean = (beat * PI).cos() * 0.022;
        let y = foot.1 - lerp(0.0, 24.0, smooth(into)) - jump - bob;
        let m = Map::scale(SIZE, SIZE).then(Map::turn(lean)).then(Map::shift(foot.0 - 2.0, y));
        let (w, h) = (self.him.w, self.him.h);
        s.sheet(&self.him.sheet, [-w / 2.0, -h, w, h], &m, How::Over, 1.0);
        s.sheet(&pot.front, all, &at, How::Over, 1.0);
        // The lid, once he's in; on, but not straight.
        if ago > 0.55 {
            let down = drop(span(ago, 0.55, 0.32));
            let shut = rung(ago - 0.87, 4.0, 4.5) * 0.10 * f32::from(u8::from(ago > 0.87));
            let lid = Map::scale(0.62, 0.62).then(Map::turn(0.21 + lean + shut)).then(Map::shift(foot.0 + 3.0, y - h * SIZE * 0.93 + 14.0 - (1.0 - down) * 150.0));
            // Its own middle's a long way under the lid, which is at the top of the sheet.
            s.sheet(&pot.lid, [-pw / 2.0, -26.0, pw, ph], &lid, How::Over, 1.0);
        }
        star(s, (foot.0 - 44.0, foot.1 - 46.0), 40.0, winks(47, t, 5.0));
    }

    /// His face, all over the picture, `ago` seconds after the cut to it, and what it says of that under it: `big`, for good; or not. `steam`: he's
    /// still in the pot.
    pub fn close_up(&mut self, s: &mut Room, ago: f32, t: f32, says: &str, big: bool) {
        let (mx, my) = s.middle();
        // Steel, all round him, or the room a long way off.
        let (a, b, c): (Rgb, Rgb, Rgb) = if big { ([24, 28, 36], [118, 128, 146], [206, 214, 228]) } else { ([18, 8, 26], [74, 30, 96], [168, 96, 60]) };
        s.fill(&Path::rect(0.0, 0.0, mx * 2.0, TALL), &Map::ID, Paint::Along((0.0, 0.0), (mx * 2.0, 0.0), &[(0.0, b), (0.12, a), (0.30, b), (0.42, c), (0.52, b), (0.74, a), (0.90, c), (1.0, a)]));
        s.corners(0.7);
        let small = s.small();
        let him = CLOSE.get().filter(|_| !small).and_then(|h| h.as_ref()).unwrap_or(&self.him);
        // Nearer all the while, as slow as can be told.
        let k = (1.0 + 0.05 * span(ago, 0.0, 5.0)) * 545.0 / him.h;
        let nod = (t * 0.95 * PI).sin().abs() * 5.0;
        // His smile's the middle of it.
        let m = Map::scale(k, k).then(Map::shift(mx, my + 62.0 - nod));
        s.sheet(&him.sheet, [-him.w / 2.0, -him.h * SMILE, him.w, him.h], &m, How::Over, 1.0);
        // He shuts his eyes once, happily.
        if (0.55..0.70).contains(&ago) {
            for (x, y) in EYES {
                let at = m.at(((x - 0.5) * him.w, (y - SMILE) * him.h));
                s.fill(&Path::circle(at, EYE * him.h * k), &Map::ID, [214, 34, 22]);
                s.fill(&Path::ring(at, EYE * him.h * k * 0.8, 5.0, PI * 1.12, PI * 1.88), &Map::ID, INK);
            }
        }
        if big {
            for i in 0..5 {
                let k = (t * 0.16 + i as f32 * 0.21).fract();
                let x = mx + (i as f32 - 2.0) * 150.0 + (k * 5.0 + i as f32).sin() * 26.0;
                s.fill(&Path::ellipse((x, TALL + 30.0 - k * (TALL + 120.0)), 60.0 + k * 50.0, 74.0), &Map::ID, faint([240, 244, 250], 0.16 * hop(k)));
            }
        }
        if says.is_empty() {
            return;
        }
        let said = word(&OVER, says, 0.02);
        let cap = (if big { 96.0f32 } else { 62.0 }).min((mx * 2.0 - 40.0) / said.wide.max(0.1));
        let at = (mx, TALL - 34.0 - cap);
        for i in 0..16 {
            let (dy, dx) = (i as f32 / 16.0 * TAU).sin_cos();
            s.say(&said, (at.0 + dx * cap * 0.062, at.1 + dy * cap * 0.062), cap, Set::Middle, [0; 3]);
        }
        s.say(&said, at, cap, Set::Middle, [255; 3]);
    }
}

/// Where his eyes are on him, across and down, and how big each is.
const EYES: [P; 2] = [(0.40, 0.13), (0.60, 0.13)];
const EYE: f32 = 0.085;
/// And how far down him his smile is.
const SMILE: f32 = 0.60;

/// He, big enough to be all there is.
static CLOSE: OnceLock<Option<Him>> = OnceLock::new();

/// Has him made that big, somewhere else, before there's any need of it: it's more than a picture's time to make.
fn get_ready() {
    static ASKED: Once = Once::new();
    ASKED.call_once(|| {
        let made = std::thread::Builder::new().name("the host's close-up".into()).spawn(|| {
            CLOSE.get_or_init(|| Him::new(440));
        });
        if let Err(e) = made {
            crate::log(format!("H$N: no close-up of the host: {e}"));
        }
    });
}

/// Let fall `k` of the way: slow to begin with.
fn drop(k: f32) -> f32 {
    k * k
}

/// A crane's hook, down out of the top of the picture, `at` where it holds.
fn hook(s: &mut Room, at: P) {
    if at.1 < -30.0 {
        return;
    }
    let steel = |x: f32| Paint::Along((x - 6.0, 0.0), (x + 6.0, 0.0), &[(0.0, [70, 78, 92]), (0.35, [236, 242, 250]), (0.6, [130, 140, 158]), (1.0, [50, 56, 68])]);
    s.fill(&Path::rect(at.0 - 1.6, -10.0, 3.2, (at.1 - 34.0 + 10.0).max(0.0)), &Map::ID, [28, 28, 34]);
    s.fill(&Path::round(at.0 - 11.0, at.1 - 50.0, 22.0, 24.0, 4.0), &Map::ID, INK);
    s.fill(&Path::round(at.0 - 9.0, at.1 - 48.0, 18.0, 20.0, 3.0), &Map::ID, [246, 190, 30]);
    s.fill(&Path::rect(at.0 - 9.0, at.1 - 40.0, 18.0, 4.0), &Map::ID, INK);
    s.fill(&Path::ring((at.0, at.1 - 10.0), 11.0, 8.4, -PI * 0.5, PI * 0.95), &put(0.0, 0.0, 1.0, 0.0), INK);
    s.fill(&Path::ring((at.0, at.1 - 10.0), 11.0, 5.6, -PI * 0.5, PI * 0.92), &put(0.0, 0.0, 1.0, 0.0), steel(at.0));
    s.fill(&Path::rect(at.0 - 3.0, at.1 - 30.0, 6.0, 11.0), &Map::ID, steel(at.0));
}

/// When the picture cuts to his face, once he's in the pot, and when it says so, in ms from the sale.
const CUTS: i64 = 1_400;
const SAYS: i64 = 2_400;

/// Whether `show`'s all his face just now: how long it's been, in seconds, and whether it's that he's bought himself a pot.
pub(super) fn close(show: &Show) -> Option<(f32, bool)> {
    match (show.item, show.deal, show.asks) {
        (_, _, Some(ago)) => Some((ago as f32 / 1000.0, false)),
        (Item::Pot, Some((Deal::Sold, ago @ CUTS..)), _) => Some(((ago - CUTS) as f32 / 1000.0, true)),
        _ => None,
    }
}

/// And whether there's anything under it yet.
pub(super) fn told(show: &Show) -> bool {
    show.asks.is_some() || matches!(show.deal, Some((Deal::Sold, SAYS..)))
}
