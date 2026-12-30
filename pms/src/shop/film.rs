//! The factory film, back on the Media Pimper's screen (`Item::Film`): five bubbles, a hair under it, and a blue tab nobody's pulled. It's
//! rolled down over the picture when it's bought, and peeled in one go from the tab's corner when it's sent back.

use std::borrow::Cow;
use std::sync::LazyLock;
use std::time::Instant;

use crate::feed::{SCREEN_H as H, SCREEN_W as W};

/// How long it takes to go on, and to come off, in ms.
const ON: f32 = 300.0;
const OFF: f32 = 667.0;
/// The bubbles: where each is, and how far across; the hair, a curve through these; and the tab, from the bottom right corner.
const BUBBLES: [(f32, f32, f32); 5] = [(128.0, 98.0, 30.0), (171.0, 126.0, 14.0), (466.0, 176.0, 22.0), (292.0, 351.0, 27.0), (548.0, 312.0, 16.0)];
const HAIR: [(f32, f32); 4] = [(352.0, 118.0), (378.0, 60.0), (440.0, 128.0), (404.0, 92.0)];
const TAB: f32 = 46.0;
const BLUE: [u8; 3] = [0x1e, 0x6f, 0xd9];

/// What it puts over each pixel, times how much of it there is, and what's left of the picture (BGR, 255ths).
static FILM: LazyLock<Vec<[u8; 4]>> = LazyLock::new(|| {
    // The hair, as points close enough together to be a line.
    let hair: Vec<(f32, f32)> = (0..=160).map(|i| {
        let (t, [a, b, c, d]) = (i as f32 / 160.0, HAIR);
        let u = 1.0 - t;
        let on = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
        (on(a.0, b.0, c.0, d.0), on(a.1, b.1, c.1, d.1))
    }).collect();
    (0..W * H).map(|i| {
        let (x, y) = ((i % W) as f32 + 0.5, (i / W) as f32 + 0.5);
        // The film itself, and the room's light lying across it.
        let across = (x - y * 0.62 - 190.0) / 35.0;
        let mut white = 0.05 + 0.14 * (1.0 - across.abs()).clamp(0.0, 1.0).sqrt() + 0.06 * (1.0 - (across - 1.9).abs() / 0.3).clamp(0.0, 1.0);
        let mut dark = 0.0f32;
        for (bx, by, r) in BUBBLES {
            let (dx, dy) = (x - bx, (y - by) * 1.12);
            let d = dx.hypot(dy);
            if d < r + 1.0 {
                // Clearer than the rest of it, with a bright rim up on the left, a dark one down on the right, and a glint.
                let rim = (1.0 - (d - r + 1.5).abs() / 2.2).clamp(0.0, 1.0);
                let lit = (-(dx + dy) / (d.max(1.0) * std::f32::consts::SQRT_2)).clamp(-1.0, 1.0);
                white = white * 0.55 + rim * lit.max(0.0) * 0.7 + (1.0 - (dx + r * 0.42).hypot(dy + r * 0.42) / (r * 0.17)).clamp(0.0, 1.0) * 0.8;
                dark = rim * (-lit).max(0.0) * 0.45;
            }
        }
        // (Looked for only about the hair: it's a hundred and sixty points for each pixel there.)
        let by_it = (HAIR[0].0 - 2.0..HAIR[2].0 + 2.0).contains(&x) && (HAIR[1].1 - 2.0..HAIR[2].1 + 2.0).contains(&y);
        let near = hair.iter().take(if by_it { hair.len() } else { 0 }).map(|(hx, hy)| (hx - x).hypot(hy - y)).fold(f32::MAX, f32::min);
        dark = dark.max((1.15 - near).clamp(0.0, 1.0) * 0.8);
        let white = white.clamp(0.0, 0.92);
        let left = (1.0 - white) * (1.0 - dark);
        let mut c = [white * (1.0 - dark) * 255.0; 3];
        let mut left = left;
        // The tab, stuck on the corner.
        let corner = (W as f32 - x) + (H as f32 - y);
        if corner < TAB {
            let edge = if corner > TAB - 2.0 { 0.75 } else { 1.0 };
            c = [BLUE[2], BLUE[1], BLUE[0]].map(|v| f32::from(v) * edge);
            left = 0.0;
        }
        [c[0] as u8, c[1] as u8, c[2] as u8, (left * 255.0).round() as u8]
    }).collect()
});

/// How it is with the Media Pimper's screen.
#[derive(Default)]
pub(crate) struct Film {
    /// Whether it's on, or on its way; nothing, till it's first looked at.
    is: Option<bool>,
    from: Option<Instant>,
}

impl Film {
    /// Whether it's going on or coming off, or is about to: the picture's to be drawn again, then, whatever's on it.
    pub fn going(&self) -> bool {
        self.from.is_some() || self.is.is_some_and(|is| is != super::filmed())
    }

    /// The next picture's begun: whether all of it has to be shown, as `going` has it.
    pub fn step(&mut self) -> bool {
        self.to(super::filmed(), Instant::now())
    }

    fn to(&mut self, on: bool, now: Instant) -> bool {
        match self.is {
            None => self.is = Some(on),
            Some(is) if is != on => (self.is, self.from) = (Some(on), Some(now)),
            _ => {}
        }
        if self.from.is_some_and(|from| now.duration_since(from).as_secs_f32() * 1000.0 >= if on { ON } else { OFF }) {
            self.from = None;
            return true;
        }
        self.from.is_some()
    }

    /// `px`, as it's seen through it.
    pub fn over<'a>(&self, px: Cow<'a, [u8]>) -> Cow<'a, [u8]> {
        self.as_at(px, Instant::now())
    }

    fn as_at<'a>(&self, px: Cow<'a, [u8]>, now: Instant) -> Cow<'a, [u8]> {
        let on = self.is == Some(true);
        if (!on && self.from.is_none()) || px.len() != W * H * 4 {
            return px;
        }
        let gone = self.from.map(|from| now.duration_since(from).as_secs_f32() * 1000.0);
        let mut out = px.into_owned();
        match gone {
            None => rows(&mut out, 0, H),
            Some(ms) if on => rolled(&mut out, (ms / ON).min(1.0)),
            Some(ms) => peeled(&mut out, (ms / OFF).min(1.0)),
        }
        Cow::Owned(out)
    }
}

fn through(p: &mut [u8; 4], [b, g, r, left]: [u8; 4]) {
    let left = u32::from(left);
    for (v, add) in p.iter_mut().zip([b, g, r]) {
        *v = (u32::from(add) + (u32::from(*v) * left + 127) / 255).min(255) as u8;
    }
}

fn rows(out: &mut [u8], from: usize, to: usize) {
    for (p, f) in out.as_chunks_mut::<4>().0[from * W..to * W].iter_mut().zip(&FILM[from * W..to * W]) {
        through(p, *f);
    }
}

/// `k` of the way down, with the roll it comes off along its edge.
fn rolled(out: &mut [u8], k: f32) {
    const ROLL: usize = 22;
    let edge = (k * (H + ROLL) as f32) as usize;
    rows(out, 0, edge.min(H));
    for y in edge.saturating_sub(ROLL)..edge.min(H) {
        let round = ((edge - y) as f32 / ROLL as f32 * std::f32::consts::PI).sin();
        for p in &mut out.as_chunks_mut::<4>().0[y * W..(y + 1) * W] {
            through(p, [(round * 150.0) as u8, (round * 146.0) as u8, (round * 140.0) as u8, (255.0 * (1.0 - round * 0.62)) as u8]);
        }
    }
}

/// Peeled `k` of the way, from the bottom right to the top left: gone behind the fold, turned back over the rest of it in front.
fn peeled(out: &mut [u8], k: f32) {
    let fold = k * k * (3.0 - 2.0 * k) * (W + H) as f32;
    for (i, (p, f)) in out.as_chunks_mut::<4>().0.iter_mut().zip(FILM.iter()).enumerate() {
        // From the corner it's pulled by.
        let (u, v) = ((W - 1 - i % W) as f32, (H - 1 - i / W) as f32);
        let past = u + v - fold;
        if past < 0.0 {
            continue;
        }
        through(p, *f);
        // What was at the corner is now this far over the fold, as the mirror has it.
        let (mu, mv) = (fold - v, fold - u);
        if mu >= 0.0 && mv >= 0.0 {
            if mu + mv < TAB {
                *p = [BLUE[2] / 2 + 90, BLUE[1] / 2 + 90, BLUE[0] / 2 + 90, p[3]];
            } else {
                // Its back's milky, brightest where it turns over.
                let turn = (1.0 - past / 46.0).clamp(0.0, 1.0);
                let white = 0.34 + 0.42 * turn * turn;
                through(p, [(white * 252.0) as u8, (white * 250.0) as u8, (white * 246.0) as u8, (255.0 * (1.0 - white)) as u8]);
            }
        } else if (-26.0..0.0).contains(&mu.min(mv)) || past < 0.0 {
            // And its shadow on what's still down.
            let k = 1.0 + mu.min(mv) / 26.0;
            through(p, [0, 0, 0, (255.0 * (1.0 - 0.28 * k)) as u8]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn it_goes_on_from_the_top_and_comes_off_from_the_corner() {
        let (gray, t) = (vec![100u8; W * H * 4], Instant::now());
        let at = |ms: u64| t + Duration::from_millis(ms);
        let px = |s: &[u8], x: usize, y: usize| -> [u8; 3] { let i = (y * W + x) * 4; [s[i], s[i + 1], s[i + 2]] };
        let mut f = Film::default();
        assert!(!f.to(false, t), "there's none");
        assert!(matches!(f.as_at(Cow::Borrowed(&gray), t), Cow::Borrowed(_)), "and nothing's copied for that");
        assert!(f.to(true, at(1000)));
        let half = f.as_at(Cow::Borrowed(&gray), at(1150)).into_owned();
        assert!(px(&half, 20, 20)[0] > 100 && px(&half, 20, 470) == [100; 3], "from the top");
        assert!(f.to(true, at(1300)), "once more, all on");
        assert!(!f.to(true, at(1400)), "and that's it");
        let on = f.as_at(Cow::Borrowed(&gray), at(1400)).into_owned();
        assert_eq!(px(&on, W - 3, H - 3), [BLUE[2], BLUE[1], BLUE[0]], "the tab");
        assert!(f.to(false, at(2000)));
        let half = f.as_at(Cow::Borrowed(&gray), at(2300)).into_owned();
        assert_eq!(px(&half, W - 3, H - 3), [100; 3], "off that corner");
        assert!(px(&half, 10, 10)[0] > 100, "and not yet off this one");
        assert!(f.to(false, at(2700)) && !f.to(false, at(2800)));
        assert!(matches!(f.as_at(Cow::Borrowed(&gray), at(2800)), Cow::Borrowed(_)));
    }

    /// As much of the picture's still to be seen as there is through anybody's.
    #[test]
    fn it_can_be_seen_through() {
        let clear = FILM.iter().filter(|f| f[3] > 190).count();
        assert!(clear > W * H * 9 / 10, "{clear}");
    }
}
