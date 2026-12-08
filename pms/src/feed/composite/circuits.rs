//! The circuits a composite signal went through on its way from the channel's box to a tuner card, each as what it does to each
//! frequency (a circuit's transfer function, or the spec it was built to), made into the taps of a filter at the rate the card
//! sampled at, four times the colour subcarrier (`FS`). Each is designed once, here, and the processor's chain (composite.rs) and
//! the graphics card's (composite.hlsl) filter with the same taps. Where each number comes from is said beside it.

use std::f64::consts::PI;

/// NTSC's colour subcarrier: SMPTE 170M's 315/88 MHz, 227.5 cycles a line.
pub(crate) const FSC: f64 = 315.0e6 / 88.0;
/// What it's all sampled at: four times the subcarrier, as the Bt878 sampled NTSC (and D-2 recorded it), 910 samples a line.
pub(crate) const FS: f64 = 4.0 * FSC;

/// A complex number: a response at a frequency.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Z {
    pub re: f64,
    pub im: f64,
}

impl Z {
    pub const fn new(re: f64, im: f64) -> Z {
        Z { re, im }
    }

    /// e^(jθ).
    pub fn turn(theta: f64) -> Z {
        Z::new(theta.cos(), theta.sin())
    }

    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }

    pub fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }

    pub fn scale(self, k: f64) -> Z {
        Z::new(self.re * k, self.im * k)
    }
}

impl std::ops::Add for Z {
    type Output = Z;
    fn add(self, o: Z) -> Z {
        Z::new(self.re + o.re, self.im + o.im)
    }
}

impl std::ops::Sub for Z {
    type Output = Z;
    fn sub(self, o: Z) -> Z {
        Z::new(self.re - o.re, self.im - o.im)
    }
}

impl std::ops::Mul for Z {
    type Output = Z;
    fn mul(self, o: Z) -> Z {
        Z::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
}

impl std::ops::Div for Z {
    type Output = Z;
    fn div(self, o: Z) -> Z {
        let d = o.re * o.re + o.im * o.im;
        Z::new((self.re * o.re + self.im * o.im) / d, (self.im * o.re - self.re * o.im) / d)
    }
}

/// s, at a frequency in Hz: j2πf.
fn s(f: f64) -> Z {
    Z::new(0.0, 2.0 * PI * f)
}

/// An analog circuit, by its poles and zeros (in the s-plane, rad/s) and its gain: what an LC ladder or an op-amp's sections do.
#[derive(Clone, Debug, Default)]
pub(crate) struct Analog {
    zeros: Vec<Z>,
    poles: Vec<Z>,
    gain: f64,
}

impl Analog {
    /// What it does at `f` Hz.
    pub fn at(&self, f: f64) -> Z {
        let s = s(f);
        let num = self.zeros.iter().fold(Z::new(self.gain, 0.0), |acc, z| acc * (s - *z));
        self.poles.iter().fold(num, |acc, p| acc / (s - *p))
    }

    /// This one, then `other`.
    pub fn then(mut self, other: Analog) -> Analog {
        self.zeros.extend(other.zeros);
        self.poles.extend(other.poles);
        self.gain *= other.gain;
        self
    }

    /// A Chebyshev (type I) low-pass, `order` poles, `ripple_db` of ripple up to `edge` Hz, its gain one at DC: the filter an LC
    /// ladder from the tables of the day was built to.
    pub fn chebyshev(order: usize, ripple_db: f64, edge: f64) -> Analog {
        let eps = (10f64.powf(ripple_db / 10.0) - 1.0).sqrt();
        let a = (1.0 / eps).asinh() / order as f64;
        let wc = 2.0 * PI * edge;
        let poles: Vec<Z> = (1..=order)
            .map(|k| {
                let theta = (2 * k - 1) as f64 * PI / (2 * order) as f64;
                Z::new(-a.sinh() * theta.sin(), a.cosh() * theta.cos()).scale(wc)
            })
            .collect();
        let mut f = Analog { zeros: Vec::new(), poles, gain: 1.0 };
        // One at DC for an odd order; an even one's DC is at the ripple's bottom.
        let dc = f.at(0.0).abs();
        f.gain = if order % 2 == 1 { 1.0 / dc } else { 1.0 / (dc * (1.0 + eps * eps).sqrt()) };
        f
    }

    /// A Butterworth low-pass, `order` poles, 3 dB down at `corner` Hz.
    #[cfg(test)]
    pub fn butterworth(order: usize, corner: f64) -> Analog {
        let wc = 2.0 * PI * corner;
        let poles = (1..=order).map(|k| Z::turn(PI / 2.0 + (2 * k - 1) as f64 * PI / (2 * order) as f64).scale(wc)).collect();
        let mut f = Analog { zeros: Vec::new(), poles, gain: 1.0 };
        f.gain = 1.0 / f.at(0.0).abs();
        f
    }

    /// A trap: a notch at `centre` Hz, `depth_db` deep there, as sharp as `q` (its poles'): a tuned LC (or ceramic) trap.
    pub fn trap(centre: f64, q: f64, depth_db: f64) -> Analog {
        let w0 = 2.0 * PI * centre;
        let qz = q * 10f64.powf(depth_db / 20.0);
        Analog { zeros: quadratic(w0 / qz, w0 * w0), poles: quadratic(w0 / q, w0 * w0), gain: 1.0 }
    }

    /// An all-pass section: every frequency through at full strength, those round `centre` Hz delayed most (how much, and how
    /// widely, by `q`): what a delay equaliser is built of.
    pub fn all_pass(centre: f64, q: f64) -> Analog {
        let w0 = 2.0 * PI * centre;
        let poles = quadratic(w0 / q, w0 * w0);
        let zeros = poles.iter().map(|p| Z::new(-p.re, p.im)).collect();
        Analog { zeros, poles, gain: 1.0 }
    }
}

/// The roots of s² + b·s + c.
fn quadratic(b: f64, c: f64) -> Vec<Z> {
    let d = b * b - 4.0 * c;
    if d >= 0.0 {
        vec![Z::new((-b + d.sqrt()) / 2.0, 0.0), Z::new((-b - d.sqrt()) / 2.0, 0.0)]
    } else {
        vec![Z::new(-b / 2.0, (-d).sqrt() / 2.0), Z::new(-b / 2.0, -(-d).sqrt() / 2.0)]
    }
}

/// How long a response delays what's round `f` Hz, in seconds: its group delay.
pub(crate) fn delay(h: &impl Fn(f64) -> Z, f: f64) -> f64 {
    let d = 1e3;
    let (a, b) = (h((f - d).max(0.0)), h(f + d));
    let mut turn = (b * Z::new(a.re, -a.im)).arg();
    if turn > PI {
        turn -= 2.0 * PI;
    }
    -turn / (2.0 * PI * (f + d - (f - d).max(0.0)))
}

/// A filter's taps: tap `i` weighs the sample `i - centre` along from the one it makes (`composite::convolve`), so a filter that
/// delays has its weight before its centre.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fir {
    pub taps: Vec<f32>,
    pub centre: usize,
}

impl Fir {
    /// What it does at `f` Hz, as it's applied: each sample made of the ones `i - centre` along.
    pub fn at(&self, f: f64) -> Z {
        self.taps.iter().enumerate().fold(Z::new(0.0, 0.0), |acc, (i, t)| acc + Z::turn(2.0 * PI * f / FS * (i as f64 - self.centre as f64)).scale(f64::from(*t)))
    }

    /// Its strength at `f` Hz, in dB.
    #[cfg(test)]
    pub fn db(&self, f: f64) -> f64 {
        20.0 * self.at(f).abs().max(1e-12).log10()
    }

    /// The taps that weigh the samples furthest out, both ways, as a share of all: how much a shorter filter would leave out.
    #[cfg(test)]
    pub fn tails(&self, n: usize) -> f64 {
        let all: f64 = self.taps.iter().map(|t| f64::from(*t).powi(2)).sum();
        let ends: f64 = self.taps[..n].iter().chain(&self.taps[self.taps.len() - n..]).map(|t| f64::from(*t).powi(2)).sum();
        ends / all
    }
}

/// The modified Bessel function I0, for Kaiser's window.
fn i0(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..40 {
        term *= (x / (2.0 * k as f64)).powi(2);
        sum += term;
    }
    sum
}

/// The taps of a filter that does `h` (what it does at each frequency, in Hz) at `FS`: `len` taps (odd), centred, with `bulk`
/// seconds of delay taken out of `h` first (the delay of the whole picture, which the capture's timing takes up), tapered by
/// Kaiser's window (`beta`). Made by sampling `h` finely and transforming that back (frequency sampling), so a circuit's phase is
/// in the taps as much as its strength.
pub(crate) fn fir(len: usize, bulk: f64, beta: f64, h: impl Fn(f64) -> Z) -> Fir {
    assert!(len % 2 == 1);
    const M: usize = 8192;
    let centre = len / 2;
    let spectrum: Vec<Z> = (0..=M / 2)
        .map(|m| {
            let f = m as f64 * FS / M as f64;
            h(f) * Z::turn(2.0 * PI * f * bulk)
        })
        .collect();
    // Tap i weighs the sample i - centre along, so it's the impulse response's value at centre - i: what the filter makes now of
    // a sample that far back.
    let taps = (0..len)
        .map(|i| {
            let n = centre as f64 - i as f64;
            let mut v = spectrum[0].re + spectrum[M / 2].re * if (i + centre).is_multiple_of(2) { 1.0 } else { -1.0 };
            for (m, z) in spectrum.iter().enumerate().take(M / 2).skip(1) {
                v += 2.0 * (*z * Z::turn(2.0 * PI * m as f64 * n / M as f64)).re;
            }
            let r = n / (centre.max(1) as f64);
            let window = i0(beta * (1.0 - r * r).max(0.0).sqrt()) / i0(beta);
            (v / M as f64 * window) as f32
        })
        .collect();
    Fir { taps, centre }
}

/// A low-pass `fir` with its DC gain made one exactly, as the circuit's is: a cut taper mustn't brighten or darken the picture.
pub(crate) fn low_pass(len: usize, bulk: f64, beta: f64, h: impl Fn(f64) -> Z) -> Fir {
    let mut f = fir(len, bulk, beta, h);
    let sum: f32 = f.taps.iter().sum();
    f.taps.iter_mut().for_each(|t| *t /= sum);
    f
}

/// A low-pass of the day's digital chips, linear in phase: a sinc windowed by Kaiser's, 6 dB down at `cut` Hz.
pub(crate) fn windowed_sinc(len: usize, cut: f64, beta: f64) -> Fir {
    let centre = len / 2;
    let taps: Vec<f64> = (0..len)
        .map(|i| {
            let n = i as f64 - centre as f64;
            let x = 2.0 * cut / FS * n;
            let sinc = if n == 0.0 { 1.0 } else { (PI * x).sin() / (PI * x) };
            let r = n / centre as f64;
            sinc * i0(beta * (1.0 - r * r).max(0.0).sqrt()) / i0(beta)
        })
        .collect();
    let sum: f64 = taps.iter().sum();
    Fir { taps: taps.iter().map(|t| (t / sum) as f32).collect(), centre }
}

/// A response given as points (MHz, dB), as a datasheet's plot of a digital filter shows it: its strength in a line from point to
/// point in dB, held past the last, and its phase linear (none, here: the filter's centred).
pub(crate) fn table(points: &'static [(f64, f64)]) -> impl Fn(f64) -> Z {
    move |f| {
        let mhz = f / 1e6;
        let db = match points.iter().position(|p| p.0 >= mhz) {
            Some(0) => points[0].1,
            Some(i) => {
                let ((x0, y0), (x1, y1)) = (points[i - 1], points[i]);
                y0 + (y1 - y0) * (mhz - x0) / (x1 - x0)
            }
            None => points[points.len() - 1].1,
        };
        Z::new(10f64.powf(db / 20.0), 0.0)
    }
}

/// A delay curve given as points (MHz, ns) made into a phase, as a delay equaliser built to it would have it: the delay at each
/// frequency in a line from point to point, held past the last.
pub(crate) fn delay_curve(points: &'static [(f64, f64)]) -> impl Fn(f64) -> Z {
    // The phase at each of a fine grid of frequencies, the delay's integral, kept to look up.
    const STEP: f64 = 5e3;
    let last = points.last().map_or(0.0, |p| p.0) * 1e6 + 2e6;
    let n = (last / STEP) as usize + 2;
    let tau = |f: f64| -> f64 {
        let mhz = f / 1e6;
        if mhz <= points[0].0 {
            return points[0].1 * 1e-9;
        }
        for w in points.windows(2) {
            let ((x0, y0), (x1, y1)) = (w[0], w[1]);
            if mhz <= x1 {
                return (y0 + (y1 - y0) * (mhz - x0) / (x1 - x0)) * 1e-9;
            }
        }
        points[points.len() - 1].1 * 1e-9
    };
    let mut phase = vec![0.0f64; n];
    for i in 1..n {
        let f = (i as f64 - 0.5) * STEP;
        phase[i] = phase[i - 1] + 2.0 * PI * tau(f) * STEP;
    }
    move |f: f64| {
        let at = (f / STEP).min((n - 1) as f64);
        let i = at.floor() as usize;
        let t = at - i as f64;
        let p = if i + 1 < n { phase[i] * (1.0 - t) + phase[i + 1] * t } else { phase[n - 1] + 2.0 * PI * tau(f) * (f - (n - 1) as f64 * STEP) };
        Z::turn(-p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analog_sections_do_what_their_tables_say() {
        let cheb = Analog::chebyshev(5, 0.1, 4.2e6);
        let db = |z: Z| 20.0 * z.abs().log10();
        assert!(db(cheb.at(0.0)).abs() < 1e-9);
        assert!((0..42).all(|i| db(cheb.at(f64::from(i) * 1e5)) > -0.11), "inside its ripple to its edge");
        assert!(db(cheb.at(6.0e6)) < -16.0 && db(cheb.at(7.0e6)) < -25.0, "{}", db(cheb.at(6.0e6)));
        let but = Analog::butterworth(3, 5e6);
        assert!((db(but.at(5e6)) + 3.01).abs() < 0.02);
        let trap = Analog::trap(4.5e6, 6.0, 30.0);
        assert!((db(trap.at(4.5e6)) + 30.0).abs() < 0.1 && db(trap.at(1e6)).abs() < 0.1);
        let ap = Analog::all_pass(1e6, 0.7);
        assert!((ap.at(0.3e6).abs() - 1.0).abs() < 1e-9 && (ap.at(3e6).abs() - 1.0).abs() < 1e-9);
        assert!(delay(&|f| ap.at(f), 0.0) > delay(&|f| ap.at(f), 4e6), "an all-pass delays round its centre");
    }

    #[test]
    fn a_fir_made_from_a_response_does_that_response() {
        // A pure delay of 3 samples, which the taps have to put back: and a curve's delay comes out as said.
        let d = 3.0 / FS;
        let f = fir(31, 0.0, 0.0, |f| Z::turn(-2.0 * PI * f * d));
        assert!((f.taps[f.centre - 3] - 1.0).abs() < 1e-3 && f.taps.iter().filter(|t| t.abs() > 1e-3).count() == 1, "{:?}", f.taps);
        // Applied to a line, it delays it: an edge comes out three samples later.
        let line: Vec<f32> = (0..20).map(|k| if k >= 8 { 1.0 } else { 0.0 }).collect();
        let mut out = vec![0.0; 20];
        crate::feed::composite::convolve(&line, &f, &mut out);
        assert!(out[10] < 0.01 && out[11] > 0.99, "{out:?}");
        assert!((delay(&|x| f.at(x), 1e6) * FS - 3.0).abs() < 1e-3, "and says it delays");
        let curve = delay_curve(&[(0.0, 0.0), (1.0, 0.0), (3.58, -170.0), (4.2, -170.0)]);
        assert!((delay(&curve, 3.58e6) * 1e9 + 170.0).abs() < 2.0, "{}", delay(&curve, 3.58e6) * 1e9);
        let lp = windowed_sinc(31, 2.0e6, 5.0);
        assert!((lp.db(2.0e6) + 6.0).abs() < 0.7 && lp.db(0.5e6).abs() < 0.2 && lp.db(5.0e6) < -40.0, "{} {} {}", lp.db(2.0e6), lp.db(0.5e6), lp.db(5.0e6));
    }
}
