//! The PIMPBOX's channel's feed, the console's side: its own picture as it puts it out, at its own size (pms-screen's `latest_own`:
//! Doom's 320 by 200 as POOM draws it, twice that each way; ROCK's; its boot animation's and its wheel's, fitted to the room there
//! is), made 4:3 by the console's scaler, as a console of the day made whatever it drew the 640 by 480 of a 480-line frame
//! (`SCREEN_W` by `SCREEN_H`). Doom's 320 by 200 is seen 4:3, as it was on a CRT, its pixels taller than they're wide; a wider
//! picture goes letterboxed, black above and below, as a console put out a wide game on a 4:3 set; a narrower one pillarboxed.
//!
//! The scaler is what a console's was: bilinear, each pixel from the four round where it falls, weighed in 256ths. From there the
//! component cable and the capture card take it (component.rs).

use std::sync::Arc;

use pms_screen::Screen;

use super::pic::Rect;
use super::{SCREEN_H, SCREEN_W};

/// The console's own picture, kept from one to the next: its screen (while the console that has it is the one running), the newest
/// of its pictures it's had, and that picture scaled.
pub(crate) struct Console {
    screen: Option<(u32, Arc<Screen>)>,
    seen: u64,
    picture: Vec<u32>,
    px: Vec<u8>,
    /// Where each column of the frame comes from, for the size it was last worked out for.
    columns: Vec<(usize, usize, u32)>,
    columns_for: (usize, usize),
}

impl Default for Console {
    fn default() -> Self {
        Console::new()
    }
}

impl Console {
    pub fn new() -> Console {
        let mut px = vec![0u8; SCREEN_W * SCREEN_H * 4];
        px.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
        Console { screen: None, seen: 0, picture: Vec::new(), px, columns: Vec::new(), columns_for: (0, 0) }
    }

    /// The frame as the scaler last made it, BGRA.
    pub fn pixels(&self) -> &[u8] {
        &self.px
    }

    /// The newest of the console's own pictures, scaled, if there's one newer than the last: the console being process `pid`, whose
    /// screen the set has as `shown` (another, and it's taken again). What changed: all of it.
    pub fn draw(&mut self, pid: u32, shown: Option<&Arc<Screen>>) -> Option<Rect> {
        if self.screen.as_ref().is_none_or(|(p, _)| *p != pid) {
            self.screen = shown.filter(|s| s.has_own()).map(|s| (pid, s.clone()));
            self.seen = 0;
        }
        let (_, screen) = self.screen.as_ref()?;
        // Asked for again, for as long as it's drawn: the console puts them up only while they're wanted.
        screen.want_own();
        let (n, size, shape) = screen.latest_own(self.seen, &mut self.picture)?;
        self.seen = n;
        self.scale(size, shape);
        Some(Rect::new(0, 0, SCREEN_W, SCREEN_H))
    }

    /// Black with a picture's timing: the console's on, and has put out nothing yet. What changed: all of it.
    pub fn black(&mut self) -> Rect {
        self.px.as_chunks_mut::<4>().0.iter_mut().for_each(|p| *p = [0, 0, 0, 255]);
        Rect::new(0, 0, SCREEN_W, SCREEN_H)
    }

    /// The picture, `across` by `down`, to be seen `shape` times as wide as it's tall, as the scaler puts it in the frame.
    fn scale(&mut self, (across, down): (usize, usize), shape: f32) {
        let frame = SCREEN_W as f32 / SCREEN_H as f32;
        let (wide, tall) = if shape >= frame {
            (SCREEN_W, ((SCREEN_W as f32 / shape).round() as usize).clamp(1, SCREEN_H))
        } else {
            (((SCREEN_H as f32 * shape).round() as usize).clamp(1, SCREEN_W), SCREEN_H)
        };
        let (left, top) = ((SCREEN_W - wide) / 2, (SCREEN_H - tall) / 2);
        if self.columns_for != (across, wide) {
            self.columns = (0..wide).map(|x| from(x, across, wide)).collect();
            self.columns_for = (across, wide);
        }
        self.px.as_chunks_mut::<4>().0.iter_mut().for_each(|p| *p = [0, 0, 0, 255]);
        let blend = |a: u32, b: u32, t: u32| -> u32 {
            let (rb, g) = ((a & 0x00FF_00FF) * (256 - t) + (b & 0x00FF_00FF) * t, (a & 0x0000_FF00) * (256 - t) + (b & 0x0000_FF00) * t);
            ((rb >> 8) & 0x00FF_00FF) | ((g >> 8) & 0x0000_FF00)
        };
        for y in 0..tall {
            let (upper, lower, ty) = from(y, down, tall);
            let (upper, lower) = (&self.picture[upper * across..(upper + 1) * across], &self.picture[lower * across..(lower + 1) * across]);
            let row = &mut self.px[((top + y) * SCREEN_W + left) * 4..((top + y) * SCREEN_W + left + wide) * 4];
            for (to, (x0, x1, tx)) in row.as_chunks_mut::<4>().0.iter_mut().zip(&self.columns) {
                let p = blend(blend(upper[*x0], upper[*x1], *tx), blend(lower[*x0], lower[*x1], *tx), ty);
                let [b, g, r, _] = p.to_le_bytes();
                *to = [b, g, r, 255];
            }
        }
    }
}

/// Where pixel `i` of `to` falls in `of`: the one before it, the one after, and how much of the one after, in 256ths. Pixel
/// centres line up, as a scaler's did.
fn from(i: usize, of: usize, to: usize) -> (usize, usize, u32) {
    let at = ((i * 2 + 1) * of * 128 / to.max(1)).saturating_sub(128);
    let first = (at >> 8).min(of.saturating_sub(1));
    (first, (first + 1).min(of.saturating_sub(1)), (at & 255) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb(c: &Console, x: usize, y: usize) -> [u8; 3] {
        let i = (y * SCREEN_W + x) * 4;
        [c.px[i + 2], c.px[i + 1], c.px[i]]
    }

    /// Doom's picture, POOM's 640 by 400 (its 320 by 200 twice over), fills the 4:3 frame: taller than it's drawn, as on a CRT.
    #[test]
    fn dooms_picture_fills_the_frame_at_four_to_three() {
        let mut c = Console::new();
        // The top half red, the bottom half blue.
        c.picture = (0..640 * 400).map(|i| if i / 640 < 200 { 0x00C0_0000 } else { 0x0000_00C0 }).collect();
        c.scale((640, 400), 4.0 / 3.0);
        assert_eq!((rgb(&c, 0, 0), rgb(&c, 639, 239 - 2), rgb(&c, 320, 479)), ([192, 0, 0], [192, 0, 0], [0, 0, 192]));
        assert_eq!(rgb(&c, 320, 241 + 2), [0, 0, 192], "the halves meet half way down");
    }

    /// A wide picture goes letterboxed, black above and below; a narrow one pillarboxed.
    #[test]
    fn a_wide_picture_is_letterboxed_and_a_narrow_one_pillarboxed() {
        let mut c = Console::new();
        c.picture = vec![0x00FF_FFFF; 640 * 360];
        c.scale((640, 360), 16.0 / 9.0);
        assert_eq!((rgb(&c, 320, 0), rgb(&c, 320, 240), rgb(&c, 320, 479)), ([0; 3], [255; 3], [0; 3]));
        assert_eq!(rgb(&c, 320, 60 + 1), [255; 3], "640 by 360 in the middle");
        c.picture = vec![0x00FF_FFFF; 300 * 400];
        c.scale((300, 400), 0.75);
        assert_eq!((rgb(&c, 0, 240), rgb(&c, 320, 240), rgb(&c, 639, 240)), ([0; 3], [255; 3], [0; 3]));
    }

    /// For looking at it beside the broadcast: the running console's own pictures (a daemon with the console on), a second apart,
    /// scaled and sent down its component cable and, as if it were broadcast, through the tuner card's signal, each raster written
    /// to `PMS_PREVIEW_OUT` (720 by 480, BGRA) as `console-<n>-component.bgra` and `-broadcast.bgra`.
    #[test]
    #[ignore = "needs a console running, and somewhere to put what it saw"]
    fn the_same_frame_down_a_component_cable_and_over_the_air() {
        let Some(out) = std::env::var_os("PMS_PREVIEW_OUT").map(std::path::PathBuf::from) else { return };
        let console = Screen::open(crate::tv::CONSOLE).expect("a console");
        let (mut c, mut seen) = (Console::new(), 0);
        for n in 0..3 {
            let began = std::time::Instant::now();
            loop {
                console.want_own();
                if let Some((got, size, shape)) = console.latest_own(seen, &mut c.picture) {
                    seen = got;
                    c.scale(size, shape);
                    break;
                }
                assert!(began.elapsed() < std::time::Duration::from_secs(10), "no picture from the console");
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let all = [Rect::new(0, 0, SCREEN_W, SCREEN_H)];
            let mut component = super::super::component::Component::new();
            component.encode(c.pixels(), &all);
            let mut broadcast = super::super::signal::Signal::new();
            broadcast.encode(c.pixels(), &all);
            std::fs::write(out.join(format!("console-{n}-component.bgra")), component.raster()).unwrap();
            std::fs::write(out.join(format!("console-{n}-broadcast.bgra")), broadcast.raster()).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(1000));
        }
    }

    #[test]
    fn a_pixel_falls_between_two_of_the_source_and_never_past_its_end() {
        assert_eq!(from(0, 640, 640), (0, 1, 0));
        assert_eq!(from(639, 640, 640), (639, 639, 0));
        assert_eq!(from(479, 400, 480).0, 399);
        let (a, b, t) = from(1, 400, 480);
        assert!(a == 0 && b == 1 && t > 0);
    }
}
