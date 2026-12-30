//! The analysis: samples in, `Figures` out. It's fed as much as there is at a time, with the moment the last of it was played, and goes
//! through it a step (512 samples, about 11 ms) at a time:
//!
//! - its bands, from a Fourier transform of the last 2048 samples: each against the loudest it's been lately, so that a quiet record
//!   moves as much as a loud one, up at once and down slowly, as a meter's needle;
//! - its kicks and its snaps: sudden rises of the low end, and of the crack around 2 kHz;
//! - its beat, when it has one. The onsets of the last 8 s (each step's rise in four bands, the bass's weighted most) are laid over
//!   themselves at every lag: the period they fit best at, with its multiples, is the beat's. Where the beats fall is where a train of
//!   that period meets the most onsets, and the beat that's being followed is only nudged towards it, so that the next one's met as it
//!   comes and doesn't jitter.
//!
//! The filters, the onsets, the search for the tempo and the following of its phase are Nagare's (NOTICE.md).

use std::collections::VecDeque;
use std::f64::consts::PI;

use crate::{BANDS, Beat, Figures};

/// The step, in samples, and how many the transform's of.
const HOP: usize = 512;
const LONG: usize = 2048;
/// The bands' ends, in Hz: each as many times the one before.
const LOWEST: f64 = 40.0;
const HIGHEST: f64 = 16_000.0;
/// How far under the loudest it's been lately a band's bottom is, in dB, and how fast the loudest is forgotten, in dB a second.
const REACH: f64 = 34.0;
const FORGETS: f64 = 1.6;
/// No band's loudest is taken for less than this far under the loudest of them all: the hiss of a tape isn't music.
const APART: f64 = 42.0;
/// How long a band takes to fall to a third.
const FALLS: f64 = 0.17;

/// The bands the onsets are read in: the kick's (below), the bass's body and the snare's crack (their middle, and how narrow), and the
/// hats' (above); and their weights.
const KICK_HZ: f64 = 100.0;
const BODY_HZ: (f64, f64) = (180.0, 1.0);
const CRACK_HZ: (f64, f64) = (2000.0, 0.7);
const HATS_HZ: f64 = 7000.0;
const WEIGHTS: [f64; 4] = [1.5, 0.9, 1.0, 0.5];
/// A rise smaller than this (in the energy's log) is no onset: a held note's energy ripples that much from step to step.
const RISE_FLOOR: f64 = 0.15;
/// It's a rise over the most in this many steps, not over the last one alone: a kick's tail beating with a held bass note looks like
/// another kick over one.
const OVER: usize = 5;
/// What rise is a kick or a snap, how much of the step's energy has to be there, and the shortest time between two.
const KICKS: f64 = 1.0;
const KICK_SHARE: f64 = 0.25;
const SNAPS: f64 = 1.3;
const SNAP_SHARE: f64 = 0.03;
/// And how loud a snap is, against the loudest there's been in its band: a hat's hiss is in it too, only fainter.
const SNAP_LOUD: f64 = 0.2;
const GAP: f64 = 0.12;

/// The tempos looked for, how much is gone by, how often it's worked out, and how long the beats' place is read over.
const BPM_MIN: f64 = 70.0;
const BPM_MAX: f64 = 180.0;
const ONSETS: f64 = 8.0;
const EVERY: f64 = 0.25;
const PLACE: f64 = 4.0;
/// Before there's 8 s of it, it's looked for from this much on.
const SOONEST: f64 = 4.0;
/// The tempo the search leans towards, and how far it leans, in octaves.
const PRIOR: (f64, f64) = (120.0, 0.9);
/// How many multiples of a period count for it, how far an onset's to stand over those around it, and how much of the way to where the
/// beats are found the ones being followed are moved.
const HARMONICS: usize = 4;
const AROUND: usize = 12;
const PULL: f64 = 0.3;

/// Quieter than this, in dB, it's silence.
const SILENCE: f64 = -66.0;

/// A second-order filter (RBJ's cookbook).
#[derive(Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

#[derive(Clone, Copy)]
enum Pass {
    Below,
    Around,
    Above,
}

impl Biquad {
    fn new(pass: Pass, hz: f64, q: f64, rate: f64) -> Biquad {
        let (sin, cos) = (2.0 * PI * hz / rate).sin_cos();
        let alpha = sin / (2.0 * q);
        let b = match pass {
            Pass::Below => [(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0],
            Pass::Above => [(1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0],
            Pass::Around => [alpha, 0.0, -alpha],
        };
        let a0 = 1.0 + alpha;
        Biquad { b: b.map(|v| v / a0), a: [-2.0 * cos / a0, (1.0 - alpha) / a0], z: [0.0; 2] }
    }

    fn run(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// A Fourier transform of `LONG` samples, its sines worked out once.
struct Fourier {
    window: Vec<f32>,
    turns: Vec<(f32, f32)>,
    order: Vec<u16>,
    re: Vec<f32>,
    im: Vec<f32>,
}

impl Fourier {
    fn new() -> Fourier {
        let bits = LONG.trailing_zeros();
        Fourier {
            window: (0..LONG).map(|i| (0.5 - 0.5 * (2.0 * PI * i as f64 / LONG as f64).cos()) as f32).collect(),
            turns: (0..LONG / 2).map(|i| (-2.0 * PI * i as f64 / LONG as f64).sin_cos()).map(|(s, c)| (c as f32, s as f32)).collect(),
            order: (0..LONG as u32).map(|i| (i.reverse_bits() >> (32 - bits)) as u16).collect(),
            re: vec![0.0; LONG],
            im: vec![0.0; LONG],
        }
    }

    /// The power in each of the first half of its bins of `samples`: a full-scale tone comes to about 1.
    fn powers(&mut self, samples: &[f32], out: &mut [f32]) {
        for (i, &from) in self.order.iter().enumerate() {
            let from = usize::from(from);
            self.re[i] = samples[from] * self.window[from];
        }
        self.im.fill(0.0);
        let mut half = 1;
        while half < LONG {
            let step = LONG / 2 / half;
            for (re, im) in self.re.chunks_exact_mut(half * 2).zip(self.im.chunks_exact_mut(half * 2)) {
                let ((r0, r1), (i0, i1)) = (re.split_at_mut(half), im.split_at_mut(half));
                for k in 0..half {
                    let (c, s) = self.turns[k * step];
                    let (r, i) = (r1[k] * c - i1[k] * s, r1[k] * s + i1[k] * c);
                    (r1[k], i1[k]) = (r0[k] - r, i0[k] - i);
                    (r0[k], i0[k]) = (r0[k] + r, i0[k] + i);
                }
            }
            half *= 2;
        }
        let scale = (4.0 / LONG as f32).powi(2);
        for (v, (r, i)) in out.iter_mut().zip(self.re.iter().zip(&self.im)) {
            *v = (r * r + i * i) * scale;
        }
    }
}

fn to_db(power: f64) -> f64 {
    10.0 * (power + 1e-12).log10()
}

/// The beat being followed: its period in steps, when one of its beats was, which it was, and how sure.
#[derive(Clone, Copy)]
struct Followed {
    period: f64,
    at: f64,
    count: u32,
    sure: f64,
}

/// What listens: fed samples, it says what `Figures` they come to.
pub struct Ear {
    rate: f64,
    pending: Vec<f32>,
    /// The last `LONG` samples.
    last: Vec<f32>,
    fourier: Fourier,
    powers: Vec<f32>,
    /// The bins each band's of.
    bins: [(usize, usize); BANDS],
    /// The loudest each band's been lately, in dB, and where it's at.
    loudest: [f64; BANDS],
    bands: [f32; BANDS],
    all_loudest: f64,
    loud: f32,
    filters: [Biquad; 4],
    before: [[f64; 4]; OVER],
    /// The loudest each of the onsets' bands has been lately.
    tops: [f64; 4],
    onsets: VecDeque<f32>,
    since_beat: usize,
    /// The onsets laid over themselves at each lag, averaged over the last times it was worked out: one time's is noisy.
    fits: Vec<f64>,
    beat: Option<Followed>,
    /// A period other than the beat's, and how many times running it's been found: the beat changes to it at the third.
    other: Option<(f64, u32)>,
    kicks: u32,
    kick_at: f64,
    kick: f32,
    snaps: u32,
    snap_at: f64,
    at: f64,
}

impl Ear {
    pub fn new(rate: f64) -> Ear {
        let edge = |i: usize| LOWEST * (HIGHEST / LOWEST).powf(i as f64 / BANDS as f64);
        let bin = |hz: f64| (hz * LONG as f64 / rate).round() as usize;
        let mut from = bin(LOWEST).max(1);
        let bins = std::array::from_fn(|i| {
            // One bin at the least, and none that's another band's: but for the last ones where what's played has nothing so high (a
            // headset's 16 kHz), which share the last there is.
            from = from.min(LONG / 2 - 1);
            let to = bin(edge(i + 1)).clamp(from + 1, LONG / 2);
            let range = (from, to);
            from = to;
            range
        });
        let narrow = std::f64::consts::FRAC_1_SQRT_2;
        Ear {
            rate,
            pending: Vec::with_capacity(HOP * 8),
            last: vec![0.0; LONG],
            fourier: Fourier::new(),
            powers: vec![0.0; LONG / 2],
            bins,
            loudest: [SILENCE; BANDS],
            bands: [0.0; BANDS],
            all_loudest: SILENCE,
            loud: 0.0,
            filters: [
                Biquad::new(Pass::Below, KICK_HZ, narrow, rate),
                Biquad::new(Pass::Around, BODY_HZ.0, BODY_HZ.1, rate),
                Biquad::new(Pass::Around, CRACK_HZ.0, CRACK_HZ.1, rate),
                Biquad::new(Pass::Above, HATS_HZ.min(rate * 0.45), narrow, rate),
            ],
            before: [[0.0; 4]; OVER],
            tops: [1e-6; 4],
            onsets: VecDeque::new(),
            since_beat: 0,
            fits: Vec::new(),
            beat: None,
            other: None,
            kicks: 0,
            kick_at: 0.0,
            kick: 0.0,
            snaps: 0,
            snap_at: 0.0,
            at: 0.0,
        }
    }

    /// How many steps a second.
    fn steps(&self) -> f64 {
        self.rate / HOP as f64
    }

    /// Takes `samples`, the last of which was played at `end` (`now`'s seconds), and goes through every whole step there is.
    pub fn hear(&mut self, samples: &[f32], end: f64) {
        self.pending.extend_from_slice(samples);
        let mut pending = std::mem::take(&mut self.pending);
        let whole = pending.len() / HOP;
        for (i, step) in pending.as_chunks::<HOP>().0.iter().enumerate() {
            let left = pending.len() - (i + 1) * HOP;
            self.step(step, end - left as f64 / self.rate);
        }
        pending.drain(..whole * HOP);
        self.pending = pending;
    }

    /// The figures as they are.
    pub fn figures(&self) -> Figures {
        Figures {
            at: self.at,
            loud: self.loud,
            bands: self.bands,
            kicks: self.kicks,
            kick_at: self.kick_at,
            kick: self.kick,
            snaps: self.snaps,
            beat: self.beat.map(|b| Beat { period: b.period / self.steps(), at: b.at, count: b.count, sure: b.sure.min(1.0) as f32 }),
        }
    }

    fn step(&mut self, samples: &[f32; HOP], at: f64) {
        self.at = at;
        self.last.copy_within(HOP.., 0);
        self.last[LONG - HOP..].copy_from_slice(samples);
        let (mut full, mut e) = (0.0, [0.0; 4]);
        for &x in samples {
            // What isn't a number would stay in the filters for good.
            let x = if x.is_finite() { f64::from(x) } else { 0.0 };
            full += x * x;
            for (sum, filter) in e.iter_mut().zip(&mut self.filters) {
                let y = filter.run(x);
                *sum += y * y;
            }
        }
        let n = HOP as f64;
        let (full, e) = (full / n, e.map(|v| v / n));
        let quiet = to_db(full) <= SILENCE;
        self.meters(to_db(full));
        self.hits(full, e, quiet);
        self.before.rotate_right(1);
        self.before[0] = e;
        let keep = (ONSETS * self.steps()) as usize;
        while self.onsets.len() > keep {
            self.onsets.pop_front();
        }
        // The beat goes on being counted between two looks for it.
        let steps = self.steps();
        if let Some(b) = &mut self.beat {
            while at >= b.at + b.period / steps {
                b.at += b.period / steps;
                b.count = b.count.wrapping_add(1);
            }
        }
        self.since_beat += 1;
        if self.since_beat as f64 >= EVERY * steps && self.onsets.len() as f64 >= SOONEST * steps {
            self.since_beat = 0;
            self.find_beat(at);
        }
    }

    /// The bands and the loudness, each against the loudest it's been.
    fn meters(&mut self, db: f64) {
        let every = 1.0 / self.steps();
        let falls = (-every / FALLS).exp() as f32;
        let moves = |was: f32, to: f32| if to > was { was + (to - was) * 0.7 } else { to.max(was * falls) };
        self.all_loudest = (self.all_loudest - FORGETS * every).max(db).max(SILENCE + REACH);
        let loud = if db <= SILENCE { 0.0 } else { (1.0 + (db - self.all_loudest) / REACH).clamp(0.0, 1.0) as f32 };
        self.loud = moves(self.loud, loud);
        if self.loud < 0.004 {
            self.loud = 0.0;
        }
        self.fourier.powers(&self.last, &mut self.powers);
        let dbs: [f64; BANDS] = std::array::from_fn(|i| to_db(self.powers[self.bins[i].0..self.bins[i].1].iter().map(|v| f64::from(*v)).sum()));
        let top = dbs.iter().copied().fold(f64::MIN, f64::max);
        let highest = self.loudest.iter().copied().fold(top, f64::max);
        for ((band, loudest), db) in self.bands.iter_mut().zip(&mut self.loudest).zip(dbs) {
            *loudest = (*loudest - FORGETS * every).max(db).max(highest - APART).max(SILENCE);
            *band = moves(*band, if self.loud == 0.0 { 0.0 } else { (1.0 + (db - *loudest) / REACH).clamp(0.0, 1.0) as f32 });
        }
    }

    /// The step's onset, and whether it's a kick or a snap.
    fn hits(&mut self, full: f64, e: [f64; 4], quiet: bool) {
        let rise: [f64; 4] = std::array::from_fn(|i| {
            let before = self.before.iter().map(|b| b[i]).fold(0.0, f64::max);
            if quiet { 0.0 } else { ((e[i] + 1e-7).ln() - (before + 1e-7).ln() - RISE_FLOOR).max(0.0) }
        });
        let forgets = 10f64.powf(-FORGETS / 10.0 / self.steps());
        for (top, e) in self.tops.iter_mut().zip(e) {
            *top = (*top * forgets).max(e).max(1e-6);
        }
        // Each band's rise counts for as much as it's loud for that band: a faint hat between two beats isn't a beat.
        let onset: f64 = (0..4).map(|i| rise[i] * WEIGHTS[i] * (e[i] / self.tops[i]).sqrt()).sum();
        self.onsets.push_back(onset.min(10.0) as f32);
        let kick = rise[0] + 0.6 * rise[1];
        if kick >= KICKS && e[0] + e[1] >= KICK_SHARE * full && self.at - self.kick_at >= GAP {
            self.kicks = self.kicks.wrapping_add(1);
            (self.kick_at, self.kick) = (self.at, kick.min(10.0) as f32);
        }
        if rise[2] >= SNAPS && e[2] >= (SNAP_SHARE * full).max(SNAP_LOUD * self.tops[2]) && self.at - self.snap_at >= GAP {
            self.snaps = self.snaps.wrapping_add(1);
            self.snap_at = self.at;
        }
    }

    /// The onsets as the search reads them: softened over three steps, so that a period between two steps still lines them up, and each
    /// taken over the average of those around it, so that only what stands out counts.
    fn peaks(&self) -> Vec<f64> {
        let raw: Vec<f64> = self.onsets.iter().map(|&v| f64::from(v)).collect();
        let n = raw.len();
        let soft: Vec<f64> = (0..n).map(|i| 0.5 * raw[i] + 0.25 * (raw[i.saturating_sub(1)] + raw[(i + 1).min(n - 1)])).collect();
        let mut sum = vec![0.0; n + 1];
        for i in 0..n {
            sum[i + 1] = sum[i] + soft[i];
        }
        (0..n)
            .map(|i| {
                let (a, b) = (i.saturating_sub(AROUND), (i + AROUND + 1).min(n));
                (soft[i] - (sum[b] - sum[a]) / (b - a) as f64).max(0.0)
            })
            .collect()
    }

    fn find_beat(&mut self, at: f64) {
        let steps = self.steps();
        let o = self.peaks();
        let n = o.len();
        let mean = o.iter().sum::<f64>() / n as f64;
        let d: Vec<f64> = o.iter().map(|v| v - mean).collect();
        let whole: f64 = d.iter().map(|v| v * v).sum();
        if whole <= 1e-9 {
            (self.beat, self.other) = (None, None);
            self.fits.clear();
            return;
        }
        let (lo, hi) = ((60.0 / BPM_MAX * steps).floor() as usize, (60.0 / BPM_MIN * steps).ceil() as usize);
        let most = (HARMONICS * (hi + 1)).min(n / 2);
        let now: Vec<f64> = (0..=most).map(|l| d[l..].iter().zip(&d).map(|(a, b)| a * b).sum::<f64>() / whole).collect();
        if self.fits.len() == now.len() {
            for (fit, v) in self.fits.iter_mut().zip(&now) {
                *fit = 0.75 * *fit + 0.25 * v;
            }
        } else {
            self.fits = now;
        }
        let fits = &self.fits;
        if hi + 1 > most {
            return;
        }
        // A lag's worth: how well it fits and its multiples do, each by one over the multiple.
        let worth = |l: usize| {
            let (sum, weights) = (1..=HARMONICS).filter(|k| k * l <= most).fold((0.0, 0.0), |(s, w), k| (s + fits[k * l] / k as f64, w + 1.0 / k as f64));
            sum / f64::max(weights, 1e-9)
        };
        let leaning = |l: usize| (-0.5 * ((60.0 * steps / l as f64 / PRIOR.0).log2() / PRIOR.1).powi(2)).exp();
        let mut l = (lo..=hi).map(|l| (l, worth(l) * leaning(l))).fold((lo, f64::MIN), |a, b| if b.1 > a.1 { b } else { a }).0;
        // A beat that falls between two steps fits less sharply than twice it, which falls on whole ones: half the lag's taken where it
        // fits nearly as well.
        let half = l / 2;
        if half > lo {
            let m = if fits[half + 1] > fits[half] { half + 1 } else { half };
            if fits[m] >= 0.6 * fits[l] {
                l = m;
            }
        }
        let (a, b, c) = (fits[l - 1], fits[l], fits[l + 1]);
        let bend = a - 2.0 * b + c;
        let found = l as f64 + if bend < 0.0 { (0.5 * (a - c) / bend).clamp(-0.5, 0.5) } else { 0.0 };
        let sure = b.max(0.0);
        let near = |p: f64, q: f64| (p / q - 1.0).abs() < 0.05;
        // Held, unless another's found three times running.
        let held = self.beat.map(|b| b.period);
        let period = match (held, self.other) {
            (None, _) => found,
            (Some(held), _) if near(found, held) => {
                self.other = None;
                0.7 * held + 0.3 * found
            }
            (Some(_), Some((other, times))) if near(found, other) && times >= 2 => {
                self.other = None;
                found
            }
            (Some(held), Some((other, times))) if near(found, other) => {
                self.other = Some((other, times + 1));
                held
            }
            (Some(held), _) => {
                self.other = Some((found, 1));
                held
            }
        };
        // Where the beats fall: how far back from now the train that meets the most onsets ends, each beat taking the strongest of the
        // step it falls on and its neighbours.
        let around = |i: f64| {
            let i = i.round() as isize;
            (i - 1..=i + 1).filter_map(|j| usize::try_from(j).ok().and_then(|j| o.get(j))).fold(0.0, |a: f64, b| a.max(*b))
        };
        let beats = (PLACE * steps / period).floor().max(1.0) as usize;
        let back = (0..period.ceil() as usize)
            .map(|back| (back, (0..beats).map(|k| around(n as f64 - 1.0 - back as f64 - k as f64 * period)).sum::<f64>()))
            .fold((0, f64::MIN), |a, b| if b.1 > a.1 { b } else { a })
            .0;
        let fell = at - back as f64 / steps;
        self.beat = Some(match self.beat {
            // Followed: the beat there is, moved some of the way to the one that's found.
            Some(b) if near(period, b.period) => {
                let every = period / steps;
                let off = (fell - b.at) - ((fell - b.at) / every).round() * every;
                Followed { period, at: b.at + PULL * off, count: b.count, sure }
            }
            Some(b) => Followed { period, at: fell, count: b.count.wrapping_add(1), sure },
            None => Followed { period, at: fell, count: 0, sure },
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    #[test]
    fn it_hears_at_any_rate_a_pc_plays_at() {
        for rate in [8_000.0, 11_025.0, 16_000.0, 22_050.0, 24_000.0, 44_100.0, 48_000.0, 96_000.0, 192_000.0, 384_000.0] {
            let ear = Ear::new(rate);
            assert!(ear.bins.iter().all(|(from, to)| from < to && *to <= LONG / 2), "{rate}: {:?}", ear.bins);
        }
    }

    /// Numbers that look random, and are the same every time.
    fn noise(seed: &mut u32) -> f32 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        *seed as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    /// `seconds` of a drum machine at `bpm`: a kick on every beat, a snare on every other, hats between, and a bass note under it.
    fn drums(bpm: f64, seconds: f64, level: f32) -> Vec<f32> {
        let every = 60.0 / bpm;
        let mut seed = 7;
        (0..(seconds * RATE) as usize)
            .map(|i| {
                let t = i as f64 / RATE;
                let (n, into) = ((t / every) as u32, t % every);
                let hiss = noise(&mut seed);
                let kick = (2.0 * PI * (50.0 * into + 6.0 * (1.0 - (-into * 30.0).exp()))).sin() * (-into * 14.0).exp();
                let snare = if n % 2 == 1 { f64::from(hiss) * (-into * 22.0).exp() * 0.6 } else { 0.0 };
                let off = (t + every / 2.0) % every;
                let hat = f64::from(hiss) * (-off * 90.0).exp() * 0.15;
                let bass = (2.0 * PI * 82.4 * t).sin() * 0.12;
                (kick * 0.8 + snare + hat + bass) as f32 * level
            })
            .collect()
    }

    /// Feeds it in pieces of uneven sizes, as Windows hands them over, from a clock that says `from` at the start.
    fn listen(ear: &mut Ear, samples: &[f32], from: f64) {
        let mut done = 0;
        for size in [480, 960, 441, 1200, 480, 7].into_iter().cycle() {
            let piece = &samples[done..(done + size).min(samples.len())];
            done += piece.len();
            ear.hear(piece, from + done as f64 / RATE);
            if done == samples.len() {
                break;
            }
        }
    }

    #[test]
    fn a_drum_machines_beat_is_found_where_it_falls() {
        for bpm in [84.0, 100.0, 120.0, 128.0, 150.0, 174.0] {
            let mut ear = Ear::new(RATE);
            listen(&mut ear, &drums(bpm, 20.0, 0.5), 1000.0);
            let f = ear.figures();
            let beat = f.beat.unwrap();
            assert!((60.0 / beat.period - bpm).abs() < bpm * 0.015, "{bpm}: {}", 60.0 / beat.period);
            assert!(beat.sure > crate::SURE * 2.0, "{bpm}: {}", beat.sure);
            // Its beats fall on the kicks, give or take what a step and a half and the filters take.
            let every = 60.0 / bpm;
            let off = (beat.at - 1000.0 + every / 2.0).rem_euclid(every) - every / 2.0;
            assert!(off.abs() < 0.035, "{bpm}: {off:.3} s off");
        }
    }

    #[test]
    fn the_kicks_and_the_snares_are_counted() {
        let mut ear = Ear::new(RATE);
        listen(&mut ear, &drums(120.0, 10.0, 0.5), 0.0);
        let f = ear.figures();
        assert!((19..=21).contains(&f.kicks), "{}", f.kicks);
        assert!((8..=12).contains(&f.snaps), "{}", f.snaps);
        assert!((0.0..0.6).contains(&(10.0 - f.kick_at)), "{}", f.kick_at);
    }

    /// The beats are counted one by one, whatever the following does to where they fall.
    #[test]
    fn no_beats_skipped_or_counted_twice() {
        let mut ear = Ear::new(RATE);
        let samples = drums(128.0, 30.0, 0.5);
        // When the last beat began, once one's been seen to, and which it was.
        let mut last: Option<(Option<f64>, u32)> = None;
        for (i, piece) in samples.chunks(480).enumerate() {
            ear.hear(piece, (i + 1) as f64 * 0.01);
            let now = (i + 1) as f64 * 0.01;
            if now > 12.0 && let Some((n, _)) = ear.figures().beat_at(now) {
                if let Some((since, was)) = last && n != was {
                    assert_eq!(n, was + 1, "at {now}");
                    assert!(since.is_none_or(|since| (0.40..0.54).contains(&(now - since))), "a beat of {since:?} to {now}");
                    last = Some((Some(now), n));
                }
                last = last.or(Some((None, n)));
            }
        }
        assert!(last.unwrap().1 > 30);
    }

    /// A record as quiet as this moves the bands as a loud one does.
    #[test]
    fn a_quiet_record_moves_as_much_as_a_loud_one() {
        let sum = |level: f32| {
            let mut ear = Ear::new(RATE);
            let mut sum = 0.0;
            for (i, piece) in drums(120.0, 8.0, level).chunks(480).enumerate() {
                ear.hear(piece, i as f64 * 0.01);
                sum += ear.figures().bands.iter().sum::<f32>();
            }
            sum
        };
        let (loud, soft) = (sum(0.8), sum(0.02));
        assert!((soft / loud - 1.0).abs() < 0.25, "{soft} against {loud}");
    }

    /// A tone moves the band it's in, and no other as much.
    #[test]
    fn each_band_is_its_own() {
        for i in 0..BANDS {
            let hz = LOWEST * (HIGHEST / LOWEST).powf((i as f64 + 0.5) / BANDS as f64);
            let mut ear = Ear::new(RATE);
            let tone: Vec<f32> = (0..RATE as usize).map(|n| (2.0 * PI * hz * n as f64 / RATE).sin() as f32 * 0.3).collect();
            listen(&mut ear, &tone, 0.0);
            let bands = ear.figures().bands;
            let top = (0..BANDS).fold(0, |a, b| if bands[b] > bands[a] { b } else { a });
            // The lowest are narrower than the transform tells apart.
            assert!(top.abs_diff(i) <= usize::from(i < 5), "{hz:.0} Hz: band {top} for {i}: {bands:?}");
        }
    }

    #[test]
    fn silence_and_nonsense_are_nothing() {
        let mut ear = Ear::new(RATE);
        listen(&mut ear, &drums(120.0, 12.0, 0.5), 0.0);
        assert!(ear.figures().loud > 0.0 && ear.figures().beat.is_some());
        listen(&mut ear, &vec![0.0; RATE as usize * 12], 12.0);
        let f = ear.figures();
        assert!(f.loud == 0.0 && f.bands.iter().all(|b| *b < 0.01) && f.beat.is_none(), "{f:?}");
        listen(&mut ear, &[f32::NAN, f32::INFINITY, -f32::INFINITY].repeat(4000), 24.0);
        listen(&mut ear, &drums(120.0, 12.0, 0.5), 24.5);
        let f = ear.figures();
        assert!(f.loud > 0.0 && f.bands.iter().all(|b| b.is_finite()) && f.beat.is_some_and(|b| b.period.is_finite()), "{f:?}");
    }

    /// What it costs, as a share of one core: `cargo test --release -p pms-ears -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement"]
    fn what_it_costs() {
        let samples = drums(128.0, 60.0, 0.5);
        let began = std::time::Instant::now();
        listen(&mut Ear::new(RATE), &samples, 0.0);
        println!("a minute of music in {:?}: {:.2}% of a core", began.elapsed(), began.elapsed().as_secs_f64() / 60.0 * 100.0);
    }
}
