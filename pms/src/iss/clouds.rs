//! Earth's clouds, as they are: the weather satellites' picture of the whole world in infrared, where the cold tops of clouds are
//! bright and the warm ground and sea under them dark, so that it's the same by night as by day. NOAA's GMGSI mosaic (the
//! geostationary satellites' pictures, every one of them round the equator, put together each hour), as NOAA's nowCOAST serves
//! it: one JPEG of the world from 72 degrees south to 72 north, where its pictures stop (`URL`).
//!
//! - **When.** Fetched by the daemon (`follow`), by way of pms-fetch (`Use::Clouds`, on the settings' Network page, through the
//!   proxy when they say), which decodes the picture in its sandbox: only while there's a TV on the taskbar, about every hour
//!   (`EVERY`), twice as long between on battery or with nobody at the PC for 10 minutes, and none at all once nobody's been at
//!   it for an hour, until somebody is. When it fails the last picture's kept, and it's asked again after 5 minutes, then 10, 20
//!   and so on to 2 hours. Nothing's kept on disk: a daemon that's started fetches it again, and Earth has no clouds till it's in.
//! - **What's made of it** (`Clouds`): how much cloud there is over each place, 0 to 255, from how bright it is there (`cover`),
//!   at its own size and each half of that down to a few texels, for Earth drawn small (earth.rs's `lit`, and gpu/earth.hlsl's
//!   twin, which has it as `gpu3d::Live`). Toward the poles, where the picture stops, the clouds thin to nothing.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use pms_draw::gpu3d::Live;

/// The world's clouds: 1440 by 576, a quarter of a degree a texel, from 180 west to 180 east and 72 north to 72 south.
pub(crate) const URL: &str = "https://nowcoast.noaa.gov/geoserver/observations/satellite/ows?service=WMS&version=1.3.0&request=GetMap&layers=global_longwave_imagery_mosaic&styles=&crs=EPSG:4326&bbox=-72,-180,72,180&width=1440&height=576&format=image/jpeg";
const SIZE: (usize, usize) = (1440, 576);
/// How far north and south the picture goes (degrees), and from where toward it the clouds thin to nothing.
const EDGE: f32 = 72.0;
const THIN_FROM: f32 = 64.0;
/// How often it's fetched; how long it's waited for; and after failing, how long first and at the most before it's asked again.
const EVERY: Duration = Duration::from_secs(60 * 60);
const PATIENCE: Duration = Duration::from_secs(30);
const RETRY: (Duration, Duration) = (Duration::from_secs(5 * 60), Duration::from_secs(2 * 60 * 60));
/// Nobody's touched the PC for this long: it's twice as long between fetches. For this long: none at all.
const AWAY_MS: u64 = 10 * 60_000;
const GONE_MS: u64 = 60 * 60_000;
/// The most bytes the decoded picture may be.
const MOST: usize = 4 << 20;
/// How bright (0 to 255) the picture is where there's no cloud and where it's thick: the ground and sea, warm, are darker than
/// the first; the tops of thick cloud, cold, brighter than the second.
const CLEAR: f32 = 108.0;
const THICK: f32 = 192.0;

/// The clouds now: their picture, for the processor and the graphics card alike.
pub(crate) type Clouds = Live;

static NOW: RwLock<Option<Arc<Clouds>>> = RwLock::new(None);
/// How many TVs there are that could show Earth, and whether the PC's on battery: as the daemon last said.
static WANTED: Mutex<(usize, bool)> = Mutex::new((0, false));
static RUNNING: AtomicBool = AtomicBool::new(false);

/// The clouds as they are, if any have come.
pub(crate) fn now() -> Option<Arc<Clouds>> {
    NOW.read().ok().and_then(|c| c.clone())
}

/// Takes up how many TVs there are that could show Earth (`sets`: none while PimpMyShell's paused) and whether the PC's on
/// battery: every second or so. With a set, the fetching starts, if it hasn't; without one it stops, and what came is kept.
pub fn follow(sets: usize, battery: bool) {
    if let Ok(mut w) = WANTED.lock() {
        *w = (sets, battery);
    }
    if sets > 0 && !RUNNING.swap(true, Ordering::AcqRel) {
        crate::crash::keep_running("clouds", || false, move || {
            let _running = Running;
            fetcher();
        });
    }
}

/// Held while the fetcher runs: however it ends, it isn't running after.
struct Running;

impl Drop for Running {
    fn drop(&mut self) {
        RUNNING.store(false, Ordering::Release);
    }
}

/// Fetches the clouds while there's a set to show them, as often as `EVERY` (or less, `follow`'s), and ends when there isn't.
fn fetcher() {
    let mut next = Instant::now();
    let mut wait = RETRY.0;
    loop {
        let Ok((sets, battery)) = WANTED.lock().map(|w| *w) else { return };
        if sets == 0 {
            return;
        }
        let idle = idle_ms();
        if Instant::now() >= next && idle < GONE_MS {
            let began = Instant::now();
            match fetched() {
                Ok(clouds) => {
                    crate::log(format!("TV: Earth's clouds came in {} ms", began.elapsed().as_millis()));
                    if let Ok(mut now) = NOW.write() {
                        *now = Some(Arc::new(clouds));
                    }
                    wait = RETRY.0;
                    next = Instant::now() + if battery || idle >= AWAY_MS { EVERY * 2 } else { EVERY };
                }
                Err(e) => {
                    crate::log(format!("TV: Earth's clouds didn't come ({e}): asked again in {} minutes", wait.as_secs() / 60));
                    next = Instant::now() + wait;
                    wait = (wait * 2).min(RETRY.1);
                }
            }
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// The clouds, fetched now.
fn fetched() -> Result<Clouds, String> {
    // With the station's telemetry a file's (PGO training, a look at it by hand), nothing's asked of anybody: clouds of our own.
    if super::source().is_some() {
        return of_picture(&stand_in(), SIZE.0, SIZE.1);
    }
    let got = crate::fetch::fetch(crate::net::Use::Clouds, crate::fetch::Kind::Jpeg, URL, PATIENCE, 0, MOST)?;
    if got.status != 200 {
        return Err(format!("HTTP {}", got.status));
    }
    of_picture(&got.body, got.width, got.height)
}

/// A picture as the one that's fetched is, of no weather there ever was: bands of cloud, broken up.
fn stand_in() -> Vec<u8> {
    let (w, h) = SIZE;
    let texel = |i: usize| {
        let (x, y) = ((i % w) as f32, (i / w) as f32);
        let cloud = (y / 31.0 + (x / 57.0).sin()).sin() + 0.6 * (x / 23.0 + y / 17.0).sin();
        (150.0 + 60.0 * cloud).clamp(0.0, 255.0) as u8
    };
    (0..w * h).flat_map(|i| [texel(i); 3]).collect()
}

/// The clouds in a picture of them, `w` by `h` (8-bit RGB): how much cloud each texel is, from how bright, at that size and
/// each half of it after.
pub(crate) fn of_picture(rgb: &[u8], w: usize, h: usize) -> Result<Clouds, String> {
    if (w, h) != SIZE || rgb.len() != w * h * 3 {
        return Err(format!("a picture {w} by {h}"));
    }
    let first: Vec<u8> = rgb.as_chunks::<3>().0.iter().map(|p| cover((u16::from(p[0]) + u16::from(p[1]) + u16::from(p[2])) as f32 / 3.0)).collect();
    let mut levels = vec![(w as u32, h as u32, first)];
    while let Some((lw, lh, texels)) = levels.last()
        && *lw > 8
        && *lh > 4
    {
        let (lw, lh) = (*lw as usize, *lh as usize);
        let (nw, nh) = ((lw / 2).max(1), (lh / 2).max(1));
        let at = |x: usize, y: usize| u16::from(texels[y.min(lh - 1) * lw + x.min(lw - 1)]);
        let half = (0..nh).flat_map(|y| (0..nw).map(move |x| (x, y))).map(|(x, y)| ((at(2 * x, 2 * y) + at(2 * x + 1, 2 * y) + at(2 * x, 2 * y + 1) + at(2 * x + 1, 2 * y + 1) + 2) / 4) as u8).collect();
        levels.push((nw as u32, nh as u32, half));
    }
    let stamp = rgb.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
    Ok(Clouds { stamp, levels })
}

/// How much cloud a texel this bright is (0 to 255): none at the ground's warmth, all of it at thick cloud's cold.
fn cover(bright: f32) -> u8 {
    let k = ((bright - CLEAR) / (THICK - CLEAR)).clamp(0.0, 1.0);
    (k * k * (3.0 - 2.0 * k) * 255.0).round() as u8
}

/// How much cloud is over the point of the Earth `n` (its own frame: x to where the equator meets Greenwich's meridian, z to the
/// north pole, one long), 0 to 1, where a look spans `foot` of a radian of it across. gpu/earth.hlsl's `earth_clouds` is this.
pub(crate) fn at(clouds: &Clouds, n: [f32; 3], foot: f32) -> f32 {
    let lat = n[2].clamp(-1.0, 1.0).asin().to_degrees();
    let thin = 1.0 - ((lat.abs() - THIN_FROM) / (EDGE - THIN_FROM)).clamp(0.0, 1.0);
    if thin <= 0.0 {
        return 0.0;
    }
    let lon = n[1].atan2(n[0]).to_degrees();
    let (u, v) = ((lon + 180.0) / 360.0, (EDGE - lat) / (2.0 * EDGE));
    // Its size whose texels are about as big as the look.
    let Some((w0, ..)) = clouds.levels.first() else { return 0.0 };
    let level = (foot * *w0 as f32 / std::f32::consts::TAU).max(1.0).log2().round() as usize;
    let (w, h, texels) = &clouds.levels[level.min(clouds.levels.len() - 1)];
    let (w, h) = (*w as usize, *h as usize);
    let (x, y) = (u * w as f32 - 0.5, (v * h as f32 - 0.5).clamp(0.0, (h - 1) as f32));
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (y0, y1) = (y0 as usize, (y0 as usize + 1).min(h - 1));
    let xs = ((x0 as i64).rem_euclid(w as i64) as usize, (x0 as i64 + 1).rem_euclid(w as i64) as usize);
    let t = |x: usize, y: usize| f32::from(texels[y * w + x]);
    let top = t(xs.0, y0) + (t(xs.1, y0) - t(xs.0, y0)) * fx;
    let bottom = t(xs.0, y1) + (t(xs.1, y1) - t(xs.0, y1)) * fx;
    (top + (bottom - top) * fy) / 255.0 * thin
}

/// How long since anybody touched the keyboard or mouse, in ms.
fn idle_ms() -> u64 {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if !unsafe { GetLastInputInfo(&mut info) }.as_bool() {
        return 0;
    }
    u64::from(unsafe { GetTickCount() }.wrapping_sub(info.dwTime))
}

/// For a test: the clouds as `clouds` has them, in place of what was fetched (none: none at all).
#[cfg(test)]
pub(crate) fn set(clouds: Option<Clouds>) {
    if let Ok(mut now) = NOW.write() {
        *now = clouds.map(Arc::new);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture bright in a band over the equator and dark elsewhere is cloud there and clear elsewhere, at every size; and
    /// none toward the poles, where the picture stops.
    #[test]
    fn bright_is_cloud() {
        let (w, h) = SIZE;
        let rgb: Vec<u8> = (0..h).flat_map(|y| std::iter::repeat_n(if (276..300).contains(&y) { 230u8 } else { 60 }, w * 3)).collect();
        let clouds = of_picture(&rgb, w, h).unwrap();
        assert_eq!(clouds.levels[0].0, 1440);
        assert!(clouds.levels.len() >= 7 && clouds.levels.iter().all(|(lw, lh, t)| t.len() == (*lw * *lh) as usize));
        let equator = [1.0, 0.0, 0.0];
        assert!(at(&clouds, equator, 0.001) > 0.95);
        assert!(at(&clouds, equator, 0.05) > 0.3, "{}", at(&clouds, equator, 0.05));
        let forty = [40f32.to_radians().cos(), 0.0, 40f32.to_radians().sin()];
        assert!(at(&clouds, forty, 0.001) < 0.01);
        // Across the date line it wraps.
        assert!(at(&clouds, [-1.0, 0.0001, 0.0], 0.001) > 0.95 && at(&clouds, [-1.0, -0.0001, 0.0], 0.001) > 0.95);
        let pole = [0.0, 0.0, 1.0];
        let bright = of_picture(&vec![255; w * h * 3], w, h).unwrap();
        assert_eq!(at(&bright, pole, 0.001), 0.0);
        assert!(of_picture(&rgb, w, h - 1).is_err());
    }
}
