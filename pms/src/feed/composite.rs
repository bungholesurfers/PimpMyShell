//! The box's screen sent as composite NTSC, colour on its subcarrier, and taken apart again by a tuner card's decoder: what a viewer
//! with a card of the day really saw, dot crawl, rainbows and all. One of the Media Pimper's signals (analog.rs), beside today's
//! subtle one (signal.rs), which this leaves as it is.
//!
//! The chain, as a viewer on cable had it, at four times the colour subcarrier (`circuits::FS`, the rate the Bt878 sampled at):
//!
//! - **The box's encoder.** The same scan converter as signal.rs's (its flicker filter, YIQ), each line sampled into NTSC's, its
//!   blanking edges shaped; I and Q low-passed to SMPTE 170M's bandwidths and put on the subcarrier, 227.5 cycles a line, so that
//!   its phase flips each line, and each frame (the colour-frame sequence): `encode_line`.
//! - **The headend's modulator, and the tuner's IF.** One filter (`Kernels::channel`): the modulator's 4.2 MHz video low-pass
//!   with the FCC's group-delay pre-distortion, the IF's sound shelf, the 4.5 MHz sound trap on the tuner's video out, and the
//!   capture chip's anti-alias filter. What it leaves is the colour a little ahead of the brightness, and the brightness ringing
//!   a little after a sharp edge.
//! - **The capture chip.** Its ADC, then its decoder (`Decoder`) separating brightness from colour, the colour demodulated, and its
//!   scaler making the 4fsc line into the 720 samples of a 13.5 MHz line, as 4:2:2 YCrCb, which the player made into RGB.
//!
//! Lines are sampled on the I and Q axes (as D-2 sampled NTSC): four samples a cycle, +I, +Q, -I, -Q, the sign of each line's
//! and frame's (`line_sign`). Every line's received signal is kept in two parts (`Rx`), what the brightness and the colour each
//! became, as the colour frame only flips the second's sign. The card puts up a field's raster each 60th of a second, its two
//! fields each in its own colour frame, four of them to NTSC's four-field sequence (`parities`): a line of a still screen is
//! decoded once in each colour frame and put in the two rasters of the four that have it (`out`), so a channel holding still costs
//! no more than showing them in turn. Deterministic: the same screen and output frame always make the same raster.
//!
//! Room is left for what's to come as options (the notes' to-do): interlace (each field from a moment of its own), noise and
//! ghosts (the channel, `Rx`), and tape's wobble (the decoder's timing).

pub(crate) mod circuits;
pub(crate) mod gpu;

use std::sync::LazyLock;

use circuits::{Analog, FSC, Fir, Z};

use super::pic::Rect;
use super::{FEED_H, FEED_W, SCREEN_H, SCREEN_W};

/// How many samples at 4fsc a line has here, and how many of them come before the capture's window (`FEED_W` samples at 13.5
/// MHz, 35 of these to 33 of those): room either side for the filters' reach, all of it blanking.
pub(crate) const N4: usize = 864;
pub(crate) const K0: usize = 40;
/// The picture's place in the capture, in its samples: today's (signal.rs's `BLANK` and `ACTIVE`).
const LEFT: f32 = super::signal::BLANK as f32;
const RIGHT: f32 = (super::signal::BLANK + super::signal::ACTIVE) as f32;
/// How long a blanking edge takes to rise, in the capture's samples: SMPTE 170M's 140 ns.
const EDGE: f32 = 1.9;
/// The levels, in IRE: blanking 0, black at the setup's 7.5, white at 100.
const SETUP: f32 = 7.5;
const SPAN: f32 = 92.5;

/// Where sample `k` of a line is, in the capture's samples (sample j's middle at j + 0.5).
pub(crate) fn at(k: f32) -> f32 {
    (k - K0 as f32) * 33.0 / 35.0
}

/// The subcarrier's sign on raster line `y`, in the first colour frame: the capture's lines are a field's each in turn, its top
/// line field 2's half line 283, the next field 1's line 21 (and so on, 284, 22, ...), and the subcarrier's phase at a line's
/// start flips with each line of the 525 (227.5 cycles a line). Lines two apart, a field's neighbours, are always opposite.
pub(crate) fn line_sign(y: usize) -> f32 {
    if (y / 2).is_multiple_of(2) { -1.0 } else { 1.0 }
}

/// The sign colour frame `frame` gives the subcarrier: 525 lines of 227.5 cycles is a half cycle over, so it flips each frame.
pub(crate) fn frame_sign(frame: u64) -> f32 {
    if frame.is_multiple_of(2) { 1.0 } else { -1.0 }
}

/// Which colour frame (its parity) each of the raster's lines is in at the card's output frame `n`, by the line's own parity: an
/// even line is field 2's, an odd one field 1's (`line_sign`). The card's clock puts up a picture each 60th of a second, a field's
/// time, and the capture's buffer is woven as each field comes in, field 1 then field 2 of each colour frame: so a raster has one
/// field just come and the other a field older, and over four of them goes through NTSC's four-field sequence, field 1 of frame A
/// over field 2 of the frame before (B), A over A, B over A, B over B. The subcarrier's phase on a line flips from each colour
/// frame to the next, so the dots it leaves move up a line each field: the dot crawl. Only the subcarrier's phase follows the
/// fields: both are drawn from the latest screen, as a progressive picture's are (combing on motion, interlace's own, is an
/// option yet to come). From the clock's own count of its frames, never the wall clock: the same `n`, the same raster.
pub(crate) fn parities(n: u64) -> [u64; 2] {
    let one = (n / 2) % 2;
    let two = if n % 2 == 1 { one } else { (n / 2 + 1) % 2 };
    [two, one]
}

/// The four phases of the sequence (`n % 4`) whose raster has line `y` in colour frame parity `p`: two of them.
fn phases_of(y: usize, p: u64) -> impl Iterator<Item = usize> {
    (0..4).filter(move |q| parities(*q as u64)[y % 2] == p)
}

/// Which of I and Q sample `k` carries, and which way: +I, +Q, -I, -Q.
pub(crate) fn carries(k: usize) -> (bool, f32) {
    match k % 4 {
        0 => (true, 1.0),
        1 => (false, 1.0),
        2 => (true, -1.0),
        _ => (false, -1.0),
    }
}

/// How much of line `y`'s sample at `u` (in the capture's samples) is picture, the rest blanking: its edges shaped, and the top
/// line only a half line, its right half.
pub(crate) fn picture(u: f32, y: usize) -> f32 {
    let left = if y == 0 { (FEED_W / 2) as f32 } else { LEFT };
    let ramp = |d: f32| {
        let t = (d / EDGE + 0.5).clamp(0.0, 1.0);
        0.5 - 0.5 * (std::f32::consts::PI * t).cos()
    };
    ramp(u - left).min(ramp(RIGHT - u))
}

/// The capture chip's way of taking brightness and colour apart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Decoder {
    /// The address bar's card, a Bt878 of 1998: a notch takes the colour's band out of the brightness, and a band-pass takes the
    /// colour. Rainbows on fine stripes, and dots that crawl along a colour's edges.
    Notch,
    /// A card of the 2000s: an adaptive comb, which takes colour as what changes sign from one of a field's lines to the next, and
    /// falls back to a band-pass where the lines aren't alike. Sharper, and cleaner where lines are alike; dots that hang on a
    /// colour's top and bottom edges instead.
    Comb,
    /// The Bt878 again, its chroma comb on (VSCALE_HI's COMB, on at reset; bttv leaves it off): the notch as `Notch`, and the
    /// colour, once demodulated, evened out with the line's before it in its field, half each, from the chip's line store (its
    /// datasheet's Fig. 7: ½ + ½·Z⁻¹). The rainbows a fine pattern makes, which flip from line to line, cancel; the colour's
    /// own detail up and down is halved, and smears a line down.
    NotchComb,
}

impl Decoder {
    /// How many raster lines up and down its separation looks: a field's neighbours, two raster lines away.
    pub(crate) fn reach(self) -> usize {
        match self {
            Decoder::Notch => 0,
            Decoder::Comb | Decoder::NotchComb => 2,
        }
    }

    /// The chip it is.
    pub(crate) fn chip(self) -> &'static Chip {
        match self {
            Decoder::Notch | Decoder::NotchComb => &KERNELS.notch,
            Decoder::Comb => &KERNELS.comb,
        }
    }
}

/// The tuner in front of the capture chip, whose IF the channel comes through.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tuner {
    /// One of the late 1990s, whose delay the FCC's pre-distortion was there to undo (`channel_response`): colour and brightness
    /// together, near enough.
    Matched,
    /// An older one, its IF's group delay not corrected (`OLD_IF`): more delay round the subcarrier than the pre-distortion takes
    /// back, so the colour comes in late, to the right of the brightness's edges.
    Old,
}

impl Tuner {
    /// What the channel does through it: modulator, IF, trap and anti-alias filter, as one filter.
    pub(crate) fn channel(self) -> &'static Fir {
        &KERNELS.channel[self as usize]
    }
}

/// A capture chip's ADC: how many levels it has, and the IRE its lowest and highest are (its gain and clamp set by the chip's AGC
/// from the sync and the blanking).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Adc {
    pub levels: f32,
    pub low: f32,
    pub high: f32,
}

impl Adc {
    pub fn quantize(&self, v: f32) -> f32 {
        let step = (self.high - self.low) / (self.levels - 1.0);
        floor((v - self.low) / step + 0.5).clamp(0.0, self.levels - 1.0) * step + self.low
    }
}

/// What a decoder separates and demodulates with.
pub(crate) struct Chip {
    pub adc: Adc,
    /// Notch: what the luma notch takes out (the band round the subcarrier: the brightness is the signal less this), and the
    /// colour's band-pass. Comb: the band-pass each of the three lines is taken through before they're compared.
    pub luma_band: Fir,
    pub chroma_band: Fir,
    /// The low-pass after demodulation, I's and Q's alike.
    pub chroma_low: Fir,
    /// The colour's gain and phase put right, as the chip's colour AGC and burst lock did: what the chain did to the burst, through
    /// each tuner (by `Tuner`).
    pub chroma_fix: [[f32; 4]; 2],
    /// The scaler, the brightness's and the colour's: for each of the 33 places a capture's sample falls between two of the line's,
    /// its taps, from `scaler_from` samples before the one at or before the place.
    pub scaler: Vec<Vec<f32>>,
    pub chroma_scaler: Vec<Vec<f32>>,
    pub scaler_from: usize,
    /// The same, eight taps each (noughts after), for the processor: a sum the compiler lays out whole.
    pub scaler8: Vec<[f32; 8]>,
    pub chroma_scaler8: Vec<[f32; 8]>,
}

/// A scaler's taps for each place, eight each, noughts after: the same sums.
fn eight(scaler: &[Vec<f32>]) -> Vec<[f32; 8]> {
    scaler.iter().map(|taps| std::array::from_fn(|i| taps.get(i).copied().unwrap_or(0.0))).collect()
}

/// Every filter of the chain, designed once.
pub(crate) struct Kernels {
    /// The box's encoder's low-passes for I and Q.
    pub enc_i: Fir,
    pub enc_q: Fir,
    /// Modulator, IF, trap and anti-alias filter, all one, through each tuner (by `Tuner`): what reached the chip.
    pub channel: [Fir; 2],
    pub notch: Chip,
    pub comb: Chip,
}

pub(crate) static KERNELS: LazyLock<Kernels> = LazyLock::new(Kernels::design);

impl Kernels {
    fn design() -> Kernels {
        // The box's encoder, a digital one of the day: I and Q low-passed to SMPTE 170M's masks (I: less than 2 dB down at 1.3
        // MHz, at least 20 dB at 3.6; Q: less than 2 dB at 0.4 MHz, less than 6 at 0.5, at least 6 at 0.6), linear in phase.
        let enc_i = circuits::windowed_sinc(31, 2.0e6, 5.0);
        let enc_q = circuits::windowed_sinc(111, 0.56e6, 5.0);
        let channel = [channel(Tuner::Matched), channel(Tuner::Old)];
        let notch = bt878(&channel);
        let comb = comb_2000s(&channel);
        Kernels { enc_i, enc_q, channel, notch, comb }
    }
}

/// The FCC's receiver-compensating pre-distortion of a transmitter's envelope delay (47 CFR 73.687(a)(3), as it stood until the
/// digital transition): MHz, and ns ahead of the low frequencies' delay. Nought to 3.0 MHz, -170 ns at 3.58, and on down in a
/// line to 4.18 (where the rule gives only the line, not a figure).
const FCC_DELAY: [(f64, f64); 7] = [(0.0, 0.0), (0.2, 0.0), (1.0, 0.0), (2.0, 0.0), (3.0, 0.0), (3.58, -170.0), (4.18, -346.0)];

/// The analog channel, as one response:
///
/// - the headend modulator's video low-pass: flat to 4.2 MHz, at least 20 dB down from 4.75 (73.687(a)(1)'s upper sideband), an LC
///   ladder's strength (seven poles of Chebyshev's, with a trap above the band), its delay equalised to the FCC's pre-distortion
///   (`FCC_DELAY`), as the rules have a transmitter's;
/// - the tuner's IF, a true synchronous demodulator after a SAW filter (as the Philips FI1236 the Bt878's cards had): the Nyquist
///   slope and the demodulator leave the video flat, but for its sound trap and its delay. The trap is two notches, at 4.5 MHz and
///   4.68, which give what a VIF demodulator of the day with its trap does (NXP's TDA9885): 3 dB down at 4.05 MHz, 43 at 4.5, at
///   least 21 dB 60 kHz either side of it, and at 4.724. With an all-pass of the IF's own (5 MHz, Q 1.2), its delay at 3.58 MHz is
///   the TDA9885's typical 180 ns, which the FCC's -170 was there to undo.
///
/// Through the older tuner (`Tuner::Old`), the IF's own delay is another's (`OLD_IF`). The capture chip's own front end is its
/// own (`Chip`).
pub(crate) fn channel_response(tuner: Tuner) -> impl Fn(f64) -> Z {
    let video = Analog::chebyshev(7, 0.1, 4.25e6).then(Analog::trap(4.6e6, 2.0, 40.0));
    let fcc = circuits::delay_curve(&FCC_DELAY);
    let tuner = match tuner {
        Tuner::Matched => Analog::trap(4.5e6, 6.0, 36.0).then(Analog::trap(4.68e6, 6.0, 30.0)).then(Analog::all_pass(5.0e6, 1.2)),
        Tuner::Old => old_if(),
    };
    move |f| fcc(f).scale(video.at(f).abs()) * tuner.at(f)
}

/// The older tuner's IF (`Tuner::Old`), an LC strip of the early 1990s with nothing in it to correct its delay: two LC traps for
/// its own sound (4.5 MHz, Q 3, 30 and 20 dB deep), one for the adjacent channel's picture (6 MHz, Q 3), and the IF's edge, four
/// poles of Chebyshev's (0.5 dB, 4.0 MHz). What it delays the video by, over the low frequencies': +103 ns at 3.0 MHz, +257 at the
/// subcarrier, +417 at 4.0, as a broadcast engineer's paper has an LC sound trap adding 250 to 450 ns at the top of the video
/// band (Harris, "Group Delay and the Adjustments of Active Allpass Filters"), on top of the 170 ns the FCC's pre-distortion takes
/// back (what "the IF strips used in TVs" delay the colour by, as Analog Devices' AD722 datasheet of 1995 has it). Its strength:
/// 1.5 dB down at 3 MHz, 3.6 at the subcarrier (which the chip's colour AGC makes up), 10 at 4 MHz, a softer picture too.
fn old_if() -> Analog {
    Analog::trap(4.5e6, 3.0, 30.0).then(Analog::trap(4.5e6, 3.0, 20.0)).then(Analog::trap(6.0e6, 3.0, 40.0)).then(Analog::chebyshev(4, 0.5, 4.0e6))
}

fn channel(tuner: Tuner) -> Fir {
    let h = channel_response(tuner);
    // The whole picture's delay is what the low frequencies have, sync's among them: the capture's timing takes it up.
    let bulk = circuits::delay(&h, 0.1e6);
    circuits::low_pass(127, bulk, 6.0, h)
}

/// What the chain does to the burst, the subcarrier's own frequency, which the chip's colour AGC and burst lock undo: its gain
/// and phase through the channel and `band`, as the matrix that puts I and Q right.
fn chroma_fix(channel: &Fir, band: &Fir) -> [f32; 4] {
    let h = channel.at(FSC) * band.at(FSC);
    let (k, th) = (1.0 / h.abs(), h.arg());
    // The subcarrier sampled on the I and Q axes carries I - jQ as its envelope: a phase θ at the subcarrier turns it by θ, I' = I
    // cos θ + Q sin θ and Q' = Q cos θ - I sin θ, which this turns back.
    [(k * th.cos()) as f32, (-k * th.sin()) as f32, (k * th.sin()) as f32, (k * th.cos()) as f32]
}

/// A scaler's taps for the 33 places a capture's sample falls between two of the line's: `taps` of them from Lanczos' windowed
/// sinc (`lobes` wide; a two-tap one is a straight line between two samples), each place rounded to the nearest of `phases`, the
/// weights adding to one.
fn scaler(taps: usize, phases: u32, lobes: f64) -> Vec<Vec<f32>> {
    let from = if taps == 2 { 0.0 } else { (taps / 2 - 1) as f64 };
    (0..33)
        .map(|n| {
            // Where capture sample j falls among the line's: (j + 0.5) · 35/33, of which this is the fraction, for j = n.
            let exact = ((n as f64 + 0.5) * 35.0 / 33.0).fract();
            let t = (exact * f64::from(phases)).round() / f64::from(phases);
            let w: Vec<f64> = (0..taps)
                .map(|i| {
                    let x = i as f64 - from - t;
                    let sinc = |x: f64| if x.abs() < 1e-9 { 1.0 } else { (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x) };
                    if taps == 2 {
                        1.0 - x.abs()
                    } else if x.abs() >= lobes {
                        0.0
                    } else {
                        sinc(x) * sinc(x / lobes)
                    }
                })
                .collect();
            let sum: f64 = w.iter().sum();
            // The two-tap scaler's taps sit where the six-tap's middle two do.
            let pad = if taps == 2 { 2 } else { 0 };
            std::iter::repeat_n(0.0, pad).chain(w.iter().map(|v| (v / sum) as f32)).chain(std::iter::repeat_n(0.0, pad)).collect()
        })
        .collect()
}

/// The Bt878's luma notch (CONTROL's LNOTCH, on unless switched off), as its datasheet's Fig. 6 has it for NTSC: MHz, dB.
const BT878_NOTCH: [(f64, f64); 19] = [
    (0.0, 0.0),
    (1.5, 0.0),
    (2.0, -0.1),
    (2.25, -0.7),
    (2.5, -2.1),
    (2.75, -4.8),
    (3.0, -9.6),
    (3.25, -18.5),
    (3.5, -42.7),
    (3.58, -97.0),
    (3.65, -45.0),
    (3.75, -29.7),
    (4.0, -14.5),
    (4.25, -7.6),
    (4.5, -3.6),
    (4.75, -1.5),
    (5.0, -0.4),
    (5.5, 0.0),
    (7.2, 0.0),
];

/// Its chroma band-pass (Fig. 6, NTSC).
const BT878_CHROMA: [(f64, f64); 17] = [
    (0.0, -45.0),
    (1.25, -36.0),
    (2.31, -20.0),
    (2.5, -13.4),
    (2.83, -6.0),
    (3.0, -3.5),
    (3.04, -3.0),
    (3.56, 0.0),
    (4.0, -1.8),
    (4.12, -3.0),
    (4.33, -6.0),
    (4.5, -9.4),
    (4.85, -20.0),
    (5.0, -27.0),
    (6.0, -36.0),
    (6.5, -40.0),
    (7.2, -45.0),
];

/// Its front end (Fig. 32): sampled at 8fsc, low-passed digitally to about 6 MHz, and decimated to 4fsc.
const BT878_FRONT: [(f64, f64); 9] = [(0.0, 0.0), (1.0, 0.1), (2.0, 0.3), (3.0, 0.37), (3.58, 0.26), (4.0, 0.07), (5.0, -0.83), (6.0, -2.6), (7.2, -6.0)];

/// The Bt878's decoder, as its datasheet (Rockwell's of 1997) has it, as the Linux bttv driver set it up: its front end; the luma
/// notch for the brightness and the band-pass for the colour, each after it (Fig. 6), with no comb (VSCALE_HI's COMB off, as
/// bttv leaves it); the colour demodulated and low-passed (its low-pass isn't published: one that clears twice the subcarrier);
/// its 8-bit ADC, its AGC putting the sync tip at code 0 and the back porch at 0x38; and its scaler, six taps of 32 phases for the
/// brightness and two for the colour.
fn bt878(channel: &[Fir; 2]) -> Chip {
    let (notch, band, front) = (circuits::table(&BT878_NOTCH), circuits::table(&BT878_CHROMA), circuits::table(&BT878_FRONT));
    // The brightness is the notch's; `luma_band` is what it takes out of the signal.
    // Its notch is deep and narrow (more than 60 dB at the subcarrier, 20 dB down 0.3 MHz either side): it takes this many taps.
    let mut luma_band = circuits::fir(79, 0.0, 7.0, |f| notch(f) * front(f));
    // Its depth at the subcarrier itself the datasheet's (its plot goes off the bottom): nothing at all, the taps' sum there
    // taken out along the window's shape, which moves the rest of the response by next to nothing.
    let at = |n: usize| (std::f64::consts::FRAC_PI_2 * (n as f64 - luma_band.centre as f64)).cos();
    let shape: Vec<f64> = (0..luma_band.taps.len()).map(|n| at(n) * (1.0 - ((n as f64 - luma_band.centre as f64) / luma_band.centre as f64).powi(2)).max(0.0)).collect();
    let left: f64 = luma_band.taps.iter().enumerate().map(|(n, t)| f64::from(*t) * at(n)).sum();
    let norm: f64 = shape.iter().enumerate().map(|(n, s)| s * at(n)).sum();
    luma_band.taps.iter_mut().zip(&shape).for_each(|(t, s)| *t -= (left * s / norm) as f32);
    luma_band.taps.iter_mut().for_each(|t| *t = -*t);
    luma_band.taps[luma_band.centre] += 1.0;
    let chroma_band = circuits::fir(47, 0.0, 6.0, |f| band(f) * front(f));
    let chroma_low = circuits::windowed_sinc(31, 1.3e6, 5.0);
    let chroma_fix = [chroma_fix(&channel[0], &chroma_band), chroma_fix(&channel[1], &chroma_band)];
    Chip { adc: Adc { levels: 256.0, low: -40.0, high: -40.0 + 255.0 * 40.0 / 56.0 }, luma_band, chroma_band, chroma_low, chroma_fix, scaler8: eight(&scaler(6, 32, 3.0)), chroma_scaler8: eight(&scaler(2, 32, 1.0)), scaler: scaler(6, 32, 3.0), chroma_scaler: scaler(2, 32, 1.0), scaler_from: 2 }
}

/// A 2D adaptive comb decoder of the 2000s, as Analog Devices' and TI's of then describe theirs (ADV7180, TVP5150): a 10-bit ADC,
/// the colour's band of each of three lines of a field compared, the colour taken as what flips from line to line where they're
/// alike and by a band-pass where they aren't, the brightness the signal less the colour (flat, where it combs), and a scaler of
/// eight taps for both. Their decisions aren't published: `comb`'s is one of the kind they describe.
fn comb_2000s(channel: &[Fir; 2]) -> Chip {
    let band = circuits::fir(31, 0.0, 5.0, |f| {
        let d = (f - FSC) / 1.6e6;
        Z::new((-d * d * 1.2).exp(), 0.0)
    });
    let chroma_low = circuits::windowed_sinc(31, 1.5e6, 5.0);
    let chroma_fix = [chroma_fix(&channel[0], &band), chroma_fix(&channel[1], &band)];
    Chip { adc: Adc { levels: 1024.0, low: -40.0, high: -40.0 + 255.0 * 40.0 / 56.0 }, luma_band: band.clone(), chroma_band: band, chroma_low, chroma_fix, scaler8: eight(&scaler(8, 64, 4.0)), chroma_scaler8: eight(&scaler(8, 64, 4.0)), scaler: scaler(8, 64, 4.0), chroma_scaler: scaler(8, 64, 4.0), scaler_from: 3 }
}

/// How many of a line's samples `convolve` sums at once: as many as the processor's vector registers take side by side (four of
/// four floats each, the least any x86-64 processor has), enough sums going at once that none waits on the one before.
const LANES: usize = 32;

thread_local! {
    /// A line with nought either side, for `convolve`: kept, as it's wanted for every line.
    static PADDED: std::cell::RefCell<Vec<f32>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A line convolved with `fir` into `out`: what's past either end is blanking, nought. Each sample's sum is taken tap by tap from
/// the first, as the graphics card takes it (composite.hlsl), a nought past the line's ends adding nothing: `LANES` samples at a
/// time in the processor's vector registers (`sums`), the same numbers to the bit as one at a time, seven times as fast.
pub(crate) fn convolve(line: &[f32], fir: &Fir, out: &mut [f32]) {
    let (n, taps) = (line.len(), &fir.taps);
    PADDED.with(|padded| {
        let mut padded = padded.borrow_mut();
        // out[k] is Σ taps[i] · line[k + i - centre], which is Σ taps[i] · padded[k + i].
        padded.clear();
        padded.resize(n.div_ceil(LANES) * LANES + taps.len(), 0.0);
        padded[fir.centre..fir.centre + n].copy_from_slice(line);
        for (block, o) in out[..n].chunks_mut(LANES).enumerate() {
            let sum = sums(&padded[block * LANES..], taps);
            o.copy_from_slice(&sum[..o.len()]);
        }
    });
}

/// Σ taps[i] · at[k + i] for each k of `LANES`, each taken tap by tap from the first, a multiply and an add (never fused: what
/// each rounds to is what it always was). `at` has at least `taps.len() - 1 + LANES` samples.
#[cfg(target_arch = "x86_64")]
fn sums(at: &[f32], taps: &[f32]) -> [f32; LANES] {
    use std::arch::x86_64::{__m128, _mm_add_ps, _mm_loadu_ps, _mm_mul_ps, _mm_set1_ps, _mm_setzero_ps, _mm_storeu_ps};
    assert!(at.len() + 1 >= taps.len() + LANES, "a line too short for its taps");
    // SAFETY (each block): SSE is in every x86-64 processor.
    let mut sum: [__m128; LANES / 4] = [unsafe { _mm_setzero_ps() }; LANES / 4];
    for (i, c) in taps.iter().enumerate() {
        let c = unsafe { _mm_set1_ps(*c) };
        let from = at[i..].as_ptr();
        for (l, s) in sum.iter_mut().enumerate() {
            // SAFETY: at[i..] has at least LANES samples (asserted), and this reads four of them, from the 4·l'th.
            *s = unsafe { _mm_add_ps(*s, _mm_mul_ps(c, _mm_loadu_ps(from.add(4 * l)))) };
        }
    }
    let mut out = [0.0f32; LANES];
    for (l, s) in sum.iter().enumerate() {
        // SAFETY: four floats into out's 4·l'th onwards, of LANES.
        unsafe { _mm_storeu_ps(out.as_mut_ptr().add(4 * l), *s) };
    }
    out
}

#[cfg(not(target_arch = "x86_64"))]
fn sums(at: &[f32], taps: &[f32]) -> [f32; LANES] {
    let mut sum = [0.0f32; LANES];
    for (i, c) in taps.iter().enumerate() {
        for (s, v) in sum.iter_mut().zip(&at[i..i + LANES]) {
            *s += c * v;
        }
    }
    sum
}

/// What's up to date of a chain's work (the processor's, or the graphics card's): which lines' received signals aren't (the
/// screen's changed there since), and which lines of each of its rasters aren't (the processor's lines, a colour frame's each, by
/// its parity; the graphics card's rasters, a phase of the four-field sequence's each). At first, none of it is.
pub(crate) struct Book {
    unsent: Vec<bool>,
    stale: Vec<Vec<bool>>,
}

impl Book {
    /// One for `rasters` rasters.
    pub fn new(rasters: usize) -> Book {
        Book { unsent: vec![true; FEED_H], stale: vec![vec![true; FEED_H]; rasters] }
    }

    /// `rows`' signals have changed: each raster, `reach` lines either side of them, with them.
    pub fn mark(&mut self, rows: &[bool], reach: usize) {
        for (y, _) in rows.iter().enumerate().filter(|(_, r)| **r) {
            self.unsent[y] = true;
            for p in &mut self.stale {
                p[y.saturating_sub(reach)..(y + reach + 1).min(FEED_H)].fill(true);
            }
        }
    }

    /// Every raster is to be made again (another decoder); what was received stays.
    pub fn restale(&mut self) {
        self.stale.iter_mut().for_each(|s| s.fill(true));
    }

    /// The lines to send, which are then sent.
    pub fn unsent(&mut self) -> Vec<bool> {
        std::mem::replace(&mut self.unsent, vec![false; FEED_H])
    }

    /// The lines of raster `p` to make of those `wanted` says, which are then made.
    pub fn stale(&mut self, p: usize, wanted: impl Fn(usize) -> bool) -> Vec<bool> {
        self.stale[p].iter_mut().enumerate().map(|(y, s)| wanted(y) && std::mem::take(s)).collect()
    }

    #[cfg(test)]
    pub fn behind(&self, p: usize) -> bool {
        self.stale[p].iter().any(|s| *s) || self.unsent.iter().any(|s| *s)
    }
}

/// The runs of lines in `rows`: where each starts, and ends (past its last).
pub(crate) fn runs(rows: &[bool]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (y, _) in rows.iter().enumerate().filter(|(_, r)| **r) {
        match out.last_mut() {
            Some(run) if run.1 == y => run.1 += 1,
            _ => out.push((y, y + 1)),
        }
    }
    out
}

/// `rows`, and `by` lines either side of each.
pub(crate) fn widen(rows: &[bool], by: usize) -> Vec<bool> {
    let mut out = vec![false; rows.len()];
    for (y, _) in rows.iter().enumerate().filter(|(_, r)| **r) {
        out[y.saturating_sub(by)..(y + by + 1).min(rows.len())].fill(true);
    }
    out
}

/// The lines whose signals a change to the screen's `changed` changes: those rows, and one either side (the flicker filter).
pub(crate) fn rows_of(changed: &[Rect]) -> Vec<bool> {
    let mut rows = vec![false; FEED_H];
    for r in changed {
        rows[r.y.saturating_sub(1).min(FEED_H)..(r.y + r.h + 1).min(FEED_H)].fill(true);
    }
    rows
}

/// The received line, in two parts: what the brightness became, and what the colour did on the first colour frame (the other
/// has its sign flipped), each `N4` samples, in IRE.
type Rx = [Vec<f32>; 2];

/// How each of a line's samples at 4fsc is made of the screen's pixels, the same for every line: how much of it is picture, the rest
/// blanking (`picture`: any line's, and the top line's, a half line); and the screen's pixel where it falls, and the weights of the
/// four round it (Catmull-Rom). Worked out once.
struct Sampling {
    picture: [Vec<f32>; 2],
    at: Vec<(isize, [f32; 4])>,
}

static SAMPLING: LazyLock<Sampling> = LazyLock::new(|| Sampling {
    picture: [(0..N4).map(|k| picture(at(k as f32), 1)).collect(), (0..N4).map(|k| picture(at(k as f32), 0)).collect()],
    at: (0..N4)
        .map(|k| {
            let pos = (at(k as f32) - LEFT) * (SCREEN_W as f32 / (RIGHT - LEFT)) - 0.5;
            let base = pos.floor();
            let t = pos - base;
            (base as isize, [0.5 * (-t * t * t + 2.0 * t * t - t), 0.5 * (3.0 * t * t * t - 5.0 * t * t + 2.0), 0.5 * (-3.0 * t * t * t + 4.0 * t * t + t), 0.5 * (t * t * t - t * t)])
        })
        .collect(),
});

/// The composite signal, from screen to raster, as the processor makes it: the reference the graphics card's (gpu.rs) is held
/// to, and what draws when that can't.
pub(crate) struct Composite {
    tuner: Tuner,
    decoder: Decoder,
    rx: Vec<Rx>,
    /// The raster of each phase of the four-field sequence (`parities`), and which of its lines have changed since it was last
    /// drawn.
    out: [Vec<u8>; 4],
    fresh: [Vec<bool>; 4],
    /// What's received, and which lines of each colour frame (by its parity) are decoded.
    book: Book,
    scratch: Scratch,
}

/// Lines of working.
struct Scratch {
    screen_line: [Vec<f32>; 3],
    yiq: [Vec<f32>; 3],
    i_f: Vec<f32>,
    q_f: Vec<f32>,
    c: Vec<f32>,
    /// A decode's lines as sampled, their bands, and what's separated of them (brightness, I and Q), by raster line, for the
    /// combs' neighbours.
    v: Vec<Option<Vec<f32>>>,
    bands: Vec<Option<Vec<f32>>>,
    lines: Vec<Option<[Vec<f32>; 3]>>,
}

impl Composite {
    pub fn new(tuner: Tuner, decoder: Decoder) -> Composite {
        let mut black = vec![0u8; FEED_W * FEED_H * 4];
        black.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
        let line = || vec![0.0f32; N4];
        Composite {
            tuner,
            decoder,
            rx: (0..FEED_H).map(|_| [line(), line()]).collect(),
            out: std::array::from_fn(|_| black.clone()),
            fresh: std::array::from_fn(|_| vec![false; FEED_H]),
            book: Book::new(2),
            scratch: Scratch {
                screen_line: std::array::from_fn(|_| vec![0.0; SCREEN_W]),
                yiq: std::array::from_fn(|_| line()),
                i_f: line(),
                q_f: line(),
                c: line(),
                v: vec![None; FEED_H],
                bands: vec![None; FEED_H],
                lines: vec![None; FEED_H],
            },
        }
    }

    /// Another tuner, or decoder: what's received is sent again through another tuner; every raster is made again.
    pub fn set(&mut self, tuner: Tuner, decoder: Decoder) {
        if tuner != self.tuner {
            self.tuner = tuner;
            self.book = Book::new(2);
        }
        if decoder != self.decoder {
            self.decoder = decoder;
            self.book.restale();
        }
    }

    /// The raster of output frame `n` (its phase of the four-field sequence), as it was last made.
    pub fn raster(&self, n: u64) -> &[u8] {
        &self.out[(n % 4) as usize]
    }

    /// `rows`' signals have changed (`rows_of`).
    pub fn mark(&mut self, rows: &[bool]) {
        self.book.mark(rows, self.decoder.reach());
    }

    /// Whether colour frame parity `p` has lines to make.
    #[cfg(test)]
    pub fn behind(&self, p: u64) -> bool {
        self.book.behind(p as usize)
    }

    /// Output frame `n`'s raster made up to date, from `screen` (the latest, whole; `SCREEN_W` by `SCREEN_H`, BGRA): the lines of it
    /// that changed since it was last drawn. Only the lines it shows are decoded, each field's in its own colour frame, and each
    /// goes into the other raster that has it too.
    pub fn draw(&mut self, screen: &[u8], n: u64) -> Vec<Rect> {
        for (y, _) in self.book.unsent().iter().enumerate().filter(|(_, r)| **r) {
            let mut rx = std::mem::take(&mut self.rx[y]);
            self.encode_line(screen, y, &mut rx);
            self.rx[y] = rx;
        }
        let parities = parities(n);
        for p in 0..2 {
            let stale = self.book.stale(p as usize, |y| parities[y % 2] == p);
            for (y, _) in stale.iter().enumerate().filter(|(_, s)| **s) {
                self.output_line(y, p);
            }
            // What's made once a colour frame's making is for this one only.
            self.scratch.v.iter_mut().for_each(|v| *v = None);
            self.scratch.bands.iter_mut().for_each(|v| *v = None);
            self.scratch.lines.iter_mut().for_each(|v| *v = None);
        }
        let fresh = std::mem::replace(&mut self.fresh[(n % 4) as usize], vec![false; FEED_H]);
        runs(&fresh).iter().map(|&(from, to)| Rect::new(0, from, FEED_W, to - from)).collect()
    }

    /// Line `y` of `screen` through the box's encoder and the channel: its received signal, in two parts.
    fn encode_line(&mut self, screen: &[u8], y: usize, rx: &mut Rx) {
        let k = &*KERNELS;
        let s = &mut self.scratch;
        // The scan converter: a little of the lines above and below (the flicker filter), as Y, I and Q.
        let row = |y: usize| &screen[y * SCREEN_W * 4..(y + 1) * SCREEN_W * 4];
        let (up, mid, down) = (row(y.saturating_sub(1).min(SCREEN_H - 1)), row(y.min(SCREEN_H - 1)), row((y + 1).min(SCREEN_H - 1)));
        let [yl, il, ql] = &mut s.screen_line;
        for x in 0..SCREEN_W {
            let i = x * 4;
            let c = |n: usize| (f32::from(up[i + n]) + 6.0 * f32::from(mid[i + n]) + f32::from(down[i + n])) / 8.0;
            let (b, g, r) = (c(0), c(1), c(2));
            yl[x] = 0.299 * r + 0.587 * g + 0.114 * b;
            il[x] = 0.596 * r - 0.274 * g - 0.322 * b;
            ql[x] = 0.211 * r - 0.523 * g + 0.312 * b;
        }
        // Each sample of the line from the screen's four pixels round where it falls (Catmull-Rom), in IRE, its blanking shaped.
        let [y4, i4, q4] = &mut s.yiq;
        let sampling = &*SAMPLING;
        let shape = &sampling.picture[usize::from(y == 0)];
        for kk in 0..N4 {
            let w = shape[kk];
            if w <= 0.0 {
                (y4[kk], i4[kk], q4[kk]) = (0.0, 0.0, 0.0);
                continue;
            }
            let (base, wt) = sampling.at[kk];
            let mut v = [0.0f32; 3];
            for (n, wn) in wt.iter().enumerate() {
                let x = (base - 1 + n as isize).clamp(0, SCREEN_W as isize - 1) as usize;
                v[0] += wn * yl[x];
                v[1] += wn * il[x];
                v[2] += wn * ql[x];
            }
            y4[kk] = w * (SETUP + SPAN * v[0] / 255.0);
            i4[kk] = w * SPAN * v[1] / 255.0;
            q4[kk] = w * SPAN * v[2] / 255.0;
        }
        // I and Q low-passed and onto the subcarrier.
        convolve(i4, &k.enc_i, &mut s.i_f);
        convolve(q4, &k.enc_q, &mut s.q_f);
        let sign = line_sign(y);
        for kk in 0..N4 {
            let (is_i, way) = carries(kk);
            s.c[kk] = sign * way * if is_i { s.i_f[kk] } else { s.q_f[kk] };
        }
        // Down the cable, and through the tuner.
        let channel = self.tuner.channel();
        convolve(y4, channel, &mut rx[0]);
        convolve(&s.c, channel, &mut rx[1]);
    }

    fn chip(&self) -> &'static Chip {
        self.decoder.chip()
    }

    /// Line `y` as the chip's ADC had it in colour frame `frame`: made once a frame's making.
    fn sampled(&mut self, y: usize, frame: u64) -> &[f32] {
        if self.scratch.v[y].is_none() {
            let (adc, sf) = (self.chip().adc, frame_sign(frame));
            let [ry, rc] = &self.rx[y];
            self.scratch.v[y] = Some(ry.iter().zip(rc).map(|(a, b)| adc.quantize(a + sf * b)).collect());
        }
        self.scratch.v[y].as_deref().unwrap_or_default()
    }

    /// Line `y`'s band round the subcarrier, as the comb compares it with its neighbours': nought off the picture's top or bottom.
    fn band(&mut self, y: isize, frame: u64) -> Vec<f32> {
        if !(0..FEED_H as isize).contains(&y) {
            return vec![0.0; N4];
        }
        let y = y as usize;
        if let Some(b) = &self.scratch.bands[y] {
            return b.clone();
        }
        let chip = self.chip();
        let v = self.sampled(y, frame).to_vec();
        let mut b = vec![0.0; N4];
        convolve(&v, &chip.luma_band, &mut b);
        self.scratch.bands[y] = Some(b.clone());
        b
    }

    /// Line `y` in colour frame `frame`, separated and demodulated: its brightness, I and Q along the line (IRE), made once a
    /// frame's making.
    fn separated(&mut self, y: usize, frame: u64) -> [Vec<f32>; 3] {
        if let Some(line) = &self.scratch.lines[y] {
            return line.clone();
        }
        let chip = self.chip();
        let v = self.sampled(y, frame).to_vec();
        let (mut yl, mut cl) = (vec![0.0; N4], vec![0.0; N4]);
        // Brightness and colour apart.
        match self.decoder {
            Decoder::Notch | Decoder::NotchComb => {
                convolve(&v, &chip.luma_band, &mut yl);
                for (yl, v) in yl.iter_mut().zip(&v) {
                    *yl = v - *yl;
                }
                convolve(&v, &chip.chroma_band, &mut cl);
            }
            Decoder::Comb => {
                let line = |s: &mut Composite, at: isize| -> (Vec<f32>, Vec<f32>) {
                    if (0..FEED_H as isize).contains(&at) { (s.sampled(at as usize, frame).to_vec(), s.band(at, frame)) } else { (vec![0.0; N4], vec![0.0; N4]) }
                };
                let ((vu, bu), (vd, bd)) = (line(self, y as isize - 2), line(self, y as isize + 2));
                let bm = self.band(y as isize, frame);
                comb([&vu, &v, &vd], [&bu, &bm, &bd], &mut yl, &mut cl);
            }
        }
        // The colour demodulated, on the I and Q axes the line's sampled on, and low-passed; its gain and phase put right.
        let sign = line_sign(y) * frame_sign(frame);
        let (mut id, mut qd) = (vec![0.0; N4], vec![0.0; N4]);
        for kk in 0..N4 {
            let (is_i, way) = carries(kk);
            let c = 2.0 * sign * way * cl[kk];
            (id[kk], qd[kk]) = if is_i { (c, 0.0) } else { (0.0, c) };
        }
        let (mut il, mut ql) = (vec![0.0; N4], vec![0.0; N4]);
        convolve(&id, &chip.chroma_low, &mut il);
        convolve(&qd, &chip.chroma_low, &mut ql);
        let f = chip.chroma_fix[self.tuner as usize];
        for kk in 0..N4 {
            let (i, q) = (il[kk], ql[kk]);
            (il[kk], ql[kk]) = (f[0] * i + f[1] * q, f[2] * i + f[3] * q);
        }
        let line = [yl, il, ql];
        self.scratch.lines[y] = Some(line.clone());
        line
    }

    /// Raster line `y` of colour frame `frame`: separated and demodulated, the colour combed with the line's before it if the chip
    /// does, scaled, and made RGB as the player made the capture's; into each raster that has it in that colour frame.
    fn output_line(&mut self, y: usize, frame: u64) {
        let chip = self.chip();
        let [yl, il, ql] = self.separated(y, frame);
        // The Bt878's chroma comb: the line before in the field, from its line store; the first line of a field's is the vertical
        // interval's, which has no colour.
        let before = (self.decoder == Decoder::NotchComb).then(|| if y >= 2 { let [_, i, q] = self.separated(y - 2, frame); [i, q] } else { [vec![0.0; N4], vec![0.0; N4]] });
        // Scaled to the capture's 720, as 4:2:2: colour on the even samples, the player's halfway between them on the odd ones.
        let scaled = |line: &[f32], taps: &[[f32; 8]], j: usize| -> f32 {
            let (base, taps) = (PLACES[j] - chip.scaler_from, &taps[j % 33]);
            match line.get(base..base + 8) {
                Some(from) => taps.iter().zip(from).fold(0.0, |acc, (w, v)| acc + w * v),
                None => taps.iter().enumerate().fold(0.0, |acc, (i, w)| acc + w * line[(base + i).min(N4 - 1)]),
            }
        };
        let colour = |line: &[f32], which: usize, j: usize| -> f32 {
            let here = scaled(line, &chip.chroma_scaler8, j);
            match &before {
                Some(b) => 0.5 * (here + scaled(&b[which], &chip.chroma_scaler8, j)),
                None => here,
            }
        };
        let [first, second] = {
            let mut phases = phases_of(y, frame % 2);
            [phases.next().unwrap_or(0), phases.next().unwrap_or(3)]
        };
        // Every sample's brightness, and each even one's I and Q, scaled, each once; then a line at a time, which the compiler makes
        // vector arithmetic of: the capture's YCrCb (`ycbcr`), the colour of each odd sample halfway between its even neighbours',
        // and the player's RGB (`rgb`).
        const HALF: usize = FEED_W / 2;
        let mut lumas = [0.0f32; FEED_W];
        for (j, l) in lumas.iter_mut().enumerate() {
            *l = scaled(&yl, &chip.scaler8, j);
        }
        let (mut evens, mut is, mut qs) = ([0.0f32; HALF], [0.0f32; HALF], [0.0f32; HALF]);
        for e in 0..HALF {
            (evens[e], is[e], qs[e]) = (lumas[2 * e], colour(&il, 0, 2 * e), colour(&ql, 1, 2 * e));
        }
        let (mut cbe, mut cre) = ([0.0f32; HALF], [0.0f32; HALF]);
        for e in 0..HALF {
            (_, cbe[e], cre[e]) = ycbcr(evens[e], is[e], qs[e]);
        }
        let (mut cbs, mut crs) = ([0.0f32; FEED_W], [0.0f32; FEED_W]);
        for e in 0..HALF {
            let next = (e + 1).min(HALF - 1);
            (cbs[2 * e], cbs[2 * e + 1]) = (cbe[e], (cbe[e] + cbe[next]) / 2.0);
            (crs[2 * e], crs[2 * e + 1]) = (cre[e], (cre[e] + cre[next]) / 2.0);
        }
        let mut colours = [[0u8; 3]; FEED_W];
        for (j, c) in colours.iter_mut().enumerate() {
            *c = rgb(luma601(lumas[j]), cbs[j], crs[j]);
        }
        let row = y * FEED_W * 4..(y + 1) * FEED_W * 4;
        let out = &mut self.out[first][row.clone()];
        for (px, [r, g, b]) in out.as_chunks_mut::<4>().0.iter_mut().zip(colours) {
            px[..3].copy_from_slice(&[b, g, r]);
        }
        // (`phases_of` counts up: the first is the lower.)
        let (lower, upper) = self.out.split_at_mut(second);
        upper[0][row.clone()].copy_from_slice(&lower[first][row]);
        self.fresh[first][y] = true;
        self.fresh[second][y] = true;
    }
}

/// The capture's sample from the decoder's Y, I and Q (IRE): 8-bit YCrCb as CCIR 601 has it, black 16 and white 235.
pub(crate) fn ycbcr(luma: f32, i: f32, q: f32) -> (f32, f32, f32) {
    let (yv, iv, qv) = ((luma - SETUP) * 255.0 / SPAN, i * 255.0 / SPAN, q * 255.0 / SPAN);
    let r = yv + 0.956 * iv + 0.621 * qv;
    let b = yv - 1.106 * iv + 1.703 * qv;
    let y601 = floor(16.0 + yv * 219.0 / 255.0 + 0.5).clamp(1.0, 254.0);
    let cb = floor(128.0 + (b - yv) / 1.772 * 224.0 / 255.0 + 0.5).clamp(1.0, 254.0);
    let cr = floor(128.0 + (r - yv) / 1.402 * 224.0 / 255.0 + 0.5).clamp(1.0, 254.0);
    (y601, cb, cr)
}

/// The capture's Y from the decoder's brightness (IRE) alone, as `ycbcr` has it.
fn luma601(luma: f32) -> f32 {
    let yv = (luma - SETUP) * 255.0 / SPAN;
    floor(16.0 + yv * 219.0 / 255.0 + 0.5).clamp(1.0, 254.0)
}

/// Where each of a line's 720 capture samples falls on its line at 4fsc: the sample at or before it (its scaler's taps start
/// `scaler_from` before that).
static PLACES: LazyLock<Vec<usize>> = LazyLock::new(|| (0..FEED_W).map(|j| (K0 as f32 + (j as f32 + 0.5) * 35.0 / 33.0) as usize).collect());


/// `x` rounded down, as `f32::floor` has it, for any number the chain makes (far inside an i32's): `floor` itself is a call into
/// the C runtime on a processor without SSE4.1, which x86-64's baseline hasn't, and was most of what a line's decoding cost.
pub(crate) fn floor(x: f32) -> f32 {
    let t = x as i32 as f32;
    if t > x { t - 1.0 } else { t }
}

/// The player's RGB from a capture's YCrCb (CCIR 601's), rounded to bytes.
pub(crate) fn rgb(y601: f32, cb: f32, cr: f32) -> [u8; 3] {
    let yv = (y601 - 16.0) * 255.0 / 219.0;
    let (u, v) = ((cb - 128.0) * 255.0 / 224.0, (cr - 128.0) * 255.0 / 224.0);
    let r = yv + 1.402 * v;
    let g = yv - 0.344_136 * u - 0.714_136 * v;
    let b = yv + 1.772 * u;
    let to = |x: f32| (x.clamp(0.0, 255.0) + 0.5) as u8;
    [to(r), to(g), to(b)]
}

/// How unlike two lines may be, over a cycle of the subcarrier (in IRE, summed over its four samples), before the comb stops
/// trusting their likeness.
const LIKE: f32 = 12.0;

/// The comb: a line's colour (`c`) and brightness (`y`) from it and its field neighbours, each as the chip sampled it (`v`: up,
/// the line, down) and its band round the subcarrier (`b`). Where a neighbour's picture is the line's own (their brightness below
/// the band alike, and their band as strong), the colour's the half of their bands' difference, as the subcarrier's sign flips
/// from one to the other and the brightness in the band doesn't; where both are, the two halves are evened out (three lines);
/// where neither is, the line's own band is taken as colour, as a notch decoder would. Between them it blends, and what it gets
/// wrong where the picture changes from one line to the next is the dots that hang on a colour's top and bottom edges.
pub(crate) fn comb(v: [&[f32]; 3], b: [&[f32]; 3], y: &mut [f32], c: &mut [f32]) {
    let ([vu, vm, vd], [bu, bm, bd]) = (v, b);
    let n = vm.len();
    for k in 0..n {
        let (mut su, mut sd, mut au, mut am, mut ad) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for d in 0..4 {
            let i = (k + d).saturating_sub(1).min(n - 1);
            let low = vm[i] - bm[i];
            su += (low - (vu[i] - bu[i])).abs();
            sd += (low - (vd[i] - bd[i])).abs();
            au += bu[i].abs();
            am += bm[i].abs();
            ad += bd[i].abs();
        }
        su += (am - au).abs();
        sd += (am - ad).abs();
        let wu = (1.0 - su / LIKE).clamp(0.0, 1.0);
        let wd = (1.0 - sd / LIKE).clamp(0.0, 1.0);
        let combed = if wu + wd > 0.0 { (wu * (bm[k] - bu[k]) + wd * (bm[k] - bd[k])) / (2.0 * (wu + wd)) } else { bm[k] };
        let trust = wu.max(wd);
        c[k] = trust * combed + (1.0 - trust) * bm[k];
        y[k] = vm[k] - c[k];
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::feed::analog::tests::{bars, hash, screen};

    const ALL: [Rect; 1] = [Rect::new(0, 0, SCREEN_W, SCREEN_H)];
    /// Every composite choice there is.
    pub(crate) const CHOICES: [(Tuner, Decoder); 4] = [(Tuner::Matched, Decoder::Notch), (Tuner::Matched, Decoder::Comb), (Tuner::Matched, Decoder::NotchComb), (Tuner::Old, Decoder::Notch)];

    fn px(raster: &[u8], x: usize, y: usize) -> [u8; 3] {
        let i = (y * FEED_W + x) * 4;
        [raster[i + 2], raster[i + 1], raster[i]]
    }

    /// A screen sent whole, and colour frame `frame` made of it.
    fn whole(c: &mut Composite, s: &[u8], frame: u64) -> Vec<Rect> {
        c.mark(&rows_of(&ALL));
        c.draw(s, frame)
    }

    #[test]
    fn the_encoders_filters_meet_smpte_170m() {
        let k = &*KERNELS;
        assert!(k.enc_i.db(1.3e6) > -2.0 && k.enc_i.db(3.6e6) < -20.0, "I: {} {}", k.enc_i.db(1.3e6), k.enc_i.db(3.6e6));
        assert!(k.enc_q.db(0.4e6) > -2.0 && k.enc_q.db(0.5e6) > -6.0 && k.enc_q.db(0.6e6) < -6.0, "Q: {} {} {}", k.enc_q.db(0.4e6), k.enc_q.db(0.5e6), k.enc_q.db(0.6e6));
        // The channel: flat-ish to the colour, cut past 4.2 MHz; the FCC's pre-distortion 170 ns ahead at the subcarrier, the
        // tuner's 180 behind, and what's left of the two, which is near nothing there and more either side of it.
        let (k, old) = (Tuner::Matched.channel(), Tuner::Old.channel());
        assert!(k.db(1.0e6).abs() < 0.5 && k.db(5.0e6) < -20.0, "{} {}", k.db(1.0e6), k.db(5.0e6));
        let fcc = circuits::delay_curve(&FCC_DELAY);
        assert!((circuits::delay(&fcc, FSC) * 1e9 + 170.0).abs() < 2.0);
        let net = |c: &Fir, f: f64| (circuits::delay(&|f| c.at(f), f) - circuits::delay(&|f| c.at(f), 0.5e6)) * 1e9;
        assert!(net(k, FSC).abs() < 30.0 && net(k, 3.0e6) > 60.0, "{} {}", net(k, FSC), net(k, 3.0e6));
        // Through the older tuner, the colour's late, by what it adds that the pre-distortion doesn't take back.
        assert!(net(old, FSC) > 60.0 && net(old, 4.0e6) > 100.0, "{} {}", net(old, FSC), net(old, 4.0e6));
        assert!(k.tails(8) < 1e-5 && old.tails(8) < 1e-5, "their taps are long enough: {} {}", k.tails(8), old.tails(8));
    }

    #[test]
    fn a_flat_screen_comes_in_near_its_colour_and_blanking_black() {
        for (tuner, decoder) in CHOICES {
            let mut c = Composite::new(tuner, decoder);
            whole(&mut c, &screen(|_, _| [200, 120, 40]), 0);
            let r = c.raster(0).to_vec();
            for x in [60, 360, 650] {
                let got = px(&r, x, 200);
                assert!((0..3).all(|i| (i32::from(got[i]) - [200, 120, 40][i]).abs() <= 6), "{tuner:?} {decoder:?} {x}: {got:?}");
            }
            assert_eq!(px(&r, 1, 200), [0; 3], "{decoder:?}: blanking");
            assert_eq!(px(&r, 100, 0), [0; 3], "{decoder:?}: the half line");
        }
    }

    /// The four-field sequence: each output frame has one field in a colour frame and the other in the one before or the same, so
    /// the subcarrier's phase on every line is the phase the line below had a field before: the dots move up a line each field, and
    /// come round again every four.
    #[test]
    fn the_subcarrier_crawls_up_a_line_each_field() {
        let sign = |y: usize, n: u64| line_sign(y) * frame_sign(parities(n)[y % 2]);
        for n in 0..16u64 {
            for y in 0..FEED_H - 1 {
                assert_eq!(sign(y, n + 1), sign(y + 1, n), "line {y}, frame {n}");
                assert_eq!(sign(y, n + 4), sign(y, n));
            }
            // A field just come, over the other a field older: its colour frame and that, or the same.
            let [two, one] = parities(n);
            assert_eq!(one, (n / 2) % 2, "field 1 comes first in each colour frame");
            assert_eq!(two == one, n % 2 == 1, "{n}");
        }
        // Each phase's raster has each line in one colour frame, which it shares with one other phase.
        for y in 0..4 {
            for p in 0..2 {
                assert_eq!(phases_of(y, p).count(), 2);
            }
        }
    }

    #[test]
    fn a_still_screen_goes_through_four_rasters_and_each_line_is_decoded_once_a_colour_frame() {
        let mut c = Composite::new(Tuner::Matched, Decoder::Notch);
        let s = screen(bars);
        let all = [Rect::new(0, 0, FEED_W, FEED_H)];
        assert_eq!(whole(&mut c, &s, 0), all);
        // Field 1's lines in colour frame A, field 2's in B: half of each made, the rest of either when another phase wants it.
        assert!(c.behind(0) && c.behind(1));
        assert_eq!(c.draw(&s, 1), all, "A over A, whole, its field 1 made already");
        assert!(!c.behind(0) && c.behind(1));
        assert_eq!(c.draw(&s, 2), all);
        assert!(!c.behind(0) && !c.behind(1), "every line made once in each colour frame");
        assert_eq!(c.draw(&s, 3), all, "B over B, whole, made already");
        assert!((4..12).all(|n| c.draw(&s, n).is_empty()), "and nothing more while it holds still");
        let rasters: Vec<Vec<u8>> = (0..4).map(|n| c.raster(n).to_vec()).collect();
        assert!((0..4).all(|n| rasters[n] != rasters[(n + 1) % 4]), "the dots move from each field to the next");
        assert_eq!(c.raster(5), rasters[1]);
        // Each line of each is the line of the full colour frame it's in.
        let row = |r: &[u8], y: usize| r[y * FEED_W * 4..(y + 1) * FEED_W * 4].to_vec();
        for y in [1, 2, 239, 240] {
            assert_eq!(row(&rasters[0], y), row(&rasters[if y % 2 == 1 { 1 } else { 3 }], y), "{y}");
            assert_eq!(row(&rasters[2], y), row(&rasters[if y % 2 == 1 { 3 } else { 1 }], y), "{y}");
        }
        // A change of a few rows changes those lines (and one either side) of every raster, the one shown now at once, and each of
        // the others when it's next drawn.
        let mut s2 = s.clone();
        s2[(100 * SCREEN_W + 10) * 4] = 255;
        c.mark(&rows_of(&[Rect::new(10, 100, 1, 1)]));
        assert_eq!(c.draw(&s2, 12), [Rect::new(0, 99, FEED_W, 3)]);
        assert!(c.behind(0) || c.behind(1));
        assert_eq!(c.draw(&s2, 13), [Rect::new(0, 99, FEED_W, 3)]);
        assert_eq!(c.draw(&s2, 14), [Rect::new(0, 99, FEED_W, 3)]);
        assert_eq!(c.draw(&s2, 15), [Rect::new(0, 99, FEED_W, 3)]);
        assert!(c.draw(&s2, 16).is_empty());
    }

    /// How colored a sample is: its distance from the gray of its own brightness.
    fn chroma(c: [u8; 3]) -> f32 {
        let y = 0.299 * f32::from(c[0]) + 0.587 * f32::from(c[1]) + 0.114 * f32::from(c[2]);
        c.iter().map(|v| (f32::from(*v) - y).abs()).sum()
    }

    /// The Bt878's chroma comb: fine gray stripes, alike from line to line, which the notch makes into rainbows, come in near gray,
    /// as the rainbows flip from one line of a field to the next and cancel.
    #[test]
    fn the_chroma_comb_cancels_the_rainbows_of_fine_stripes() {
        // Stripes of about 3.4 MHz, gray: all brightness, no color.
        let stripes = screen(|x, _| if (x / 2) % 2 == 0 { [200; 3] } else { [60; 3] });
        let rainbows = |decoder: Decoder| -> f32 {
            let mut c = Composite::new(Tuner::Matched, decoder);
            whole(&mut c, &stripes, 0);
            let r = c.raster(0).to_vec();
            (100..400).flat_map(|y| (100..600).map(move |x| (x, y))).map(|(x, y)| chroma(px(&r, x, y))).sum::<f32>() / (300.0 * 500.0)
        };
        let (notch, combed) = (rainbows(Decoder::Notch), rainbows(Decoder::NotchComb));
        assert!(notch > 10.0 && combed < notch / 4.0, "notch {notch}, combed {combed}");
    }

    /// The older tuner: a block of color on a gray as bright, its color's edges come in further right than through the newer
    /// tuner, its trailing edge most.
    #[test]
    fn through_the_older_tuner_the_color_lags() {
        // Red and a gray of its brightness, side by side.
        let s = screen(|x, _| if (200..440).contains(&x) { [200, 40, 40] } else { [92, 92, 92] });
        let edges = |tuner: Tuner| -> (f32, f32) {
            let mut c = Composite::new(tuner, Decoder::Notch);
            whole(&mut c, &s, 0);
            let r = c.raster(0).to_vec();
            let line: Vec<f32> = (0..FEED_W).map(|x| chroma(px(&r, x, 240))).collect();
            let most = line.iter().cloned().fold(0.0, f32::max);
            // Where the color rises through half, and falls through it, to a fraction of a sample.
            let cross = |from: usize, rising: bool| -> f32 {
                let half = most / 2.0;
                (from..FEED_W - 1).find_map(|x| ((line[x] < half) == rising && (line[x + 1] >= half) == rising).then(|| x as f32 + (half - line[x]) / (line[x + 1] - line[x]))).unwrap_or(0.0)
            };
            let up = cross(100, true);
            (up, cross(up as usize + 10, false))
        };
        let ((a_up, a_down), (b_up, b_down)) = (edges(Tuner::Matched), edges(Tuner::Old));
        // A capture sample is 74 ns.
        let (lag_up, lag_down) = ((b_up - a_up) * 74.07, (b_down - a_down) * 74.07);
        // Its delay spreads over the colour's band, so the colour's tail lags more than its front: what trails right of an edge.
        assert!(lag_up > 0.0 && lag_down > 120.0 && lag_up < 500.0 && lag_down < 500.0, "lagged {lag_up} ns and {lag_down} ns");
    }

    #[test]
    fn its_floor_is_floors() {
        for i in -400_000..400_000 {
            for x in [i as f32 * 0.003_7, i as f32 * 0.5, i as f32 + 0.999_9, i as f32 * 1e-6] {
                assert_eq!(floor(x), x.floor(), "{x}");
            }
        }
    }

    /// For looking at: a still screen (`bars`) through the composite signal, the card's output frames 0 to 4 in a row (the four-field
    /// sequence, and round to the first again), a part of the raster where two colour bars meet each other and the stripes below,
    /// its samples eight times as big, the frames stacked; through the Bt878's notch and the comb, into `PMS_PIMPER_OUT` as
    /// `pp60-crawl-<decoder>-8x.png`.
    #[test]
    #[ignore = "writes pictures, for looking at"]
    fn sixty_a_second_previews() {
        let Some(out) = std::env::var_os("PMS_PIMPER_OUT").map(std::path::PathBuf::from) else { return };
        let s = screen(bars);
        let ((x0, y0, w, h), zoom, gap) = ((392, 306, 56, 24), 8, 4);
        for (decoder, called) in [(Decoder::Notch, "notch"), (Decoder::Comb, "comb")] {
            let mut c = Composite::new(Tuner::Matched, decoder);
            c.mark(&rows_of(&ALL));
            let frames: Vec<Vec<u8>> = (0..5).map(|n| {
                c.draw(&s, n);
                c.raster(n).to_vec()
            }).collect();
            let (pw, fh) = (w * zoom, h * zoom);
            let ph = frames.len() * fh + (frames.len() - 1) * gap;
            let mut rgb = vec![48u8; pw * ph * 3];
            for (f, r) in frames.iter().enumerate() {
                for yy in 0..fh {
                    for xx in 0..pw {
                        let i = ((y0 + yy / zoom) * FEED_W + x0 + xx / zoom) * 4;
                        let o = ((f * (fh + gap) + yy) * pw + xx) * 3;
                        rgb[o..o + 3].copy_from_slice(&[r[i + 2], r[i + 1], r[i]]);
                    }
                }
            }
            let file = std::fs::File::create(out.join(format!("pp60-crawl-{called}-8x.png"))).unwrap();
            let mut e = png::Encoder::new(file, pw as u32, ph as u32);
            e.set_color(png::ColorType::Rgb);
            e.write_header().unwrap().write_image_data(&rgb).unwrap();
        }
    }

    /// What the processor's chain costs a whole picture, in M cycles of the thread's own (the least of a few tries): sending it
    /// (the box's encoder and the channel, each line once a change) and decoding it (each line once a colour frame), for each
    /// choice.
    #[test]
    #[ignore = "measures"]
    fn what_the_processors_chain_costs_a_picture() {
        use windows::Win32::System::{Threading::GetCurrentThread, WindowsProgramming::QueryThreadCycleTime};
        let cycles = || {
            let mut c = 0u64;
            let _ = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c) };
            c
        };
        let s = screen(|x, y| {
            let h = hash(x, y, 9);
            [h as u8, (h >> 8) as u8, (h >> 16) as u8]
        });
        for (tuner, decoder) in CHOICES {
            let mut c = Composite::new(tuner, decoder);
            let (mut send, mut decode) = (u64::MAX, u64::MAX);
            for _ in 0..4 {
                let began = cycles();
                for y in 0..FEED_H {
                    let mut rx = std::mem::take(&mut c.rx[y]);
                    c.encode_line(&s, y, &mut rx);
                    c.rx[y] = rx;
                }
                send = send.min(cycles() - began);
                c.book = Book::new(2);
                c.book.unsent();
                let began = cycles();
                c.draw(&s, 1);
                decode = decode.min(cycles() - began);
            }
            // Of which separating and demodulating, without the scaler and the player's colour.
            let mut separate = u64::MAX;
            for _ in 0..4 {
                c.scratch.v.iter_mut().for_each(|v| *v = None);
                c.scratch.bands.iter_mut().for_each(|v| *v = None);
                c.scratch.lines.iter_mut().for_each(|v| *v = None);
                let began = cycles();
                for y in 0..FEED_H {
                    std::hint::black_box(c.separated(y, 0));
                }
                separate = separate.min(cycles() - began);
            }
            // And the scaler and the player's colour alone, what's separated kept.
            let mut scale = u64::MAX;
            for _ in 0..4 {
                let began = cycles();
                for y in 0..FEED_H {
                    c.output_line(y, 0);
                }
                scale = scale.min(cycles() - began);
            }
            println!("{tuner:?} {decoder:?}: sending {:.1} M cycles, decoding {:.1} M cycles ({:.1} separating, {:.1} scaling) a whole picture", send as f64 / 1e6, decode as f64 / 1e6, separate as f64 / 1e6, scale as f64 / 1e6);
            let (mut lumas, mut ycc, mut player) = (u64::MAX, u64::MAX, u64::MAX);
            let chip = c.chip();
            for _ in 0..4 {
                let began = cycles();
                let mut sum = 0.0;
                for y in 0..FEED_H {
                    let [yl, ..] = c.scratch.lines[y].clone().unwrap();
                    for j in 0..FEED_W {
                        let (base, taps) = (PLACES[j] - chip.scaler_from, &chip.scaler[j % 33]);
                        sum += taps.iter().zip(&yl[base..base + taps.len()]).fold(0.0, |acc, (w, v)| acc + w * v);
                    }
                }
                lumas = lumas.min(cycles() - began);
                let began = cycles();
                for i in 0..FEED_H * FEED_W {
                    let (a, b, cc) = ycbcr(std::hint::black_box(i as f32 * 0.0001), 3.0, -2.0);
                    sum += a + b + cc;
                }
                ycc = ycc.min(cycles() - began);
                let began = cycles();
                for i in 0..FEED_H * FEED_W {
                    let v = 1.0 + (i % 250) as f32;
                    sum += f32::from(rgb(std::hint::black_box(v), 100.5, 130.0)[1]);
                }
                player = player.min(cycles() - began);
                std::hint::black_box(sum);
            }
            println!("  lumas {:.1}, ycbcr {:.1}, player {:.1}", lumas as f64 / 1e6, ycc as f64 / 1e6, player as f64 / 1e6);
        }
        // Its filters, each over a picture's lines.
        let line: Vec<f32> = (0..N4).map(|k| (k as f32 * 0.37).sin() * 50.0).collect();
        let mut out = vec![0.0f32; N4];
        let k = &*KERNELS;
        for (name, fir) in [("channel", &k.channel[0]), ("enc_q", &k.enc_q), ("enc_i", &k.enc_i), ("luma notch", &k.notch.luma_band), ("chroma low", &k.notch.chroma_low)] {
            let began = cycles();
            for _ in 0..FEED_H {
                convolve(std::hint::black_box(&line), fir, &mut out);
            }
            let spent = cycles() - began;
            println!("{name}, {} taps: {:.1} M cycles a picture's lines, {:.2} cycles a tap and sample", fir.taps.len(), spent as f64 / 1e6, spent as f64 / (FEED_H * N4 * fir.taps.len()) as f64);
        }
        let began = cycles();
        let mut sum = 0.0;
        for y in 0..FEED_H {
            for kk in 0..N4 {
                sum += picture(at(kk as f32), std::hint::black_box(y));
            }
        }
        println!("the picture's edges: {:.1} M cycles a picture ({sum})", (cycles() - began) as f64 / 1e6);
    }

    #[test]
    fn the_same_screen_and_frame_make_the_same_raster() {
        let s = screen(|x, y| {
            let h = hash(x, y, 3);
            [h as u8, (h >> 8) as u8, (h >> 16) as u8]
        });
        let (mut a, mut b) = (Composite::new(Tuner::Matched, Decoder::Comb), Composite::new(Tuner::Matched, Decoder::Comb));
        whole(&mut a, &s, 7);
        whole(&mut b, &screen(bars), 7);
        whole(&mut b, &s, 7);
        assert_eq!(a.raster(7), b.raster(7));
    }
}
