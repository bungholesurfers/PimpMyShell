//! Chance that's the same each time: what's drawn from one seed is always the same, so a run can be skated again just as it was.

/// Where the draws come from (splitmix64).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Luck(u64);

impl Luck {
    pub fn new(seed: u64) -> Luck {
        Luck(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x5bf0_3635_dd3a_91a7)
    }

    pub fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// From nought up to 1.
    pub fn unit(&mut self) -> f32 {
        (self.draw() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }

    pub fn one_in(&mut self, n: f32) -> bool {
        self.unit() * n < 1.0
    }

    /// About nought, two in three within 1 of it, never past 2.5.
    pub fn about(&mut self) -> f32 {
        ((0..6).map(|_| self.unit()).sum::<f32>() - 3.0).clamp(-1.77, 1.77) * 1.414
    }

    /// One of `n`, as likely as `weight` has it; none if nothing is.
    pub fn pick(&mut self, n: usize, weight: impl Fn(usize) -> f32) -> Option<usize> {
        let all: f32 = (0..n).map(|i| weight(i).max(0.0)).sum();
        if all <= 0.0 {
            return None;
        }
        let mut left = self.unit() * all;
        for i in 0..n {
            left -= weight(i).max(0.0);
            if left < 0.0 {
                return Some(i);
            }
        }
        (0..n).rfind(|&i| weight(i) > 0.0)
    }
}
