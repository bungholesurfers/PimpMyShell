//! Earth, as PTV shows it (pms/src/iss/earth.rs): NASA's maps of the whole planet made into the four small pictures under
//! assets/earth, which the daemon samples as they lie and hands the graphics card as they lie. `cargo xtask earth` makes them
//! again, the same to the byte: the three maps are fetched as ROCK's source is, pinned by length and SHA-256, into
//! target/earth-src (they stay out of the repository: 5 MB of JPEG and PNG), and only what's made of them is kept.
//!
//! The maps (assets/earth/SOURCE.txt has their pages and their credits):
//! - the land and the sea by day: Blue Marble: Next Generation, August 2004, with its shaded relief, 5400 by 2700;
//! - which is which: the water mask of the Scientific Visualization Studio's "Draining the Oceans", 4096 by 2048;
//! - the lights at night: Black Marble 2016, its grey map of the lights alone, 13500 by 6750.
//!
//! What's made, each a cube map (six square faces round the planet's middle, Direct3D's, so that a direction finds its place with
//! no trigonometry and no part of the planet is pinched or has a seam), with every smaller size of itself after it down to one
//! texel, block-compressed (4 bits a texel, which a graphics card reads as it is and the daemon decodes a block at a time with a
//! few shifts), in a DDS file any texture tool opens:
//! - `land.dds` (BC1): the land's color, each texel the average of the land in it (the sea in it not counted), and bled out over
//!   the sea beside it, so that a shore drawn sharp from `shore.dds` has land's color right up to it;
//! - `sea.dds` (BC1, small): the sea's color likewise (the deep is all one navy; what's kept is the turquoise of the shallows
//!   and the lakes), bled in under the land;
//! - `shore.dds` (BC4): how much of each texel is land, 0 to 1. Finer than the colors: the shoreline is what the eye reads;
//! - `lights.dds` (BC4): the lights, the square root of how bright (averaged as light, not as its code), so the dim ones keep
//!   their steps.
//!
//! Averages are taken in linear light (a texel that's half ice and half sea is as bright as the two together, not as their codes'
//! mean), and kept in the maps' own sRGB codes.

use pms_livinginabox::cube::{Cube, averaged, colors_file, light, numbers_file};
use std::path::{Path, PathBuf};

use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::rock::{Pinned, fetch, sha256};
use crate::{Result, root, step};

/// Blue Marble: Next Generation with topography, August 2004 (Reto Stöckli, NASA Earth Observatory).
const DAY: Pinned = Pinned {
    name: "world.topo.200408.3x5400x2700.jpg",
    url: "https://assets.science.nasa.gov/content/dam/science/esd/eo/images/bmng/bmng-topography/august/world.topo.200408.3x5400x2700.jpg",
    bytes: 1_626_548,
    sha256: "3dd0e487d9cc0fe5fd85c3912c3782473bd50efd9ac1b5b7edf74b3733ca18b1",
};

/// The water mask of "Draining the Oceans" (NASA/Goddard Space Flight Center Scientific Visualization Studio, 3487), its first
/// frame, the sea where it is: white is water.
const WATER: Pinned = Pinned {
    name: "watermask.00000.png",
    url: "https://svs.gsfc.nasa.gov/vis/a000000/a003400/a003487/frames/4096x2048/mask/watermask.00000.png",
    bytes: 333_473,
    sha256: "dc0267aba491309c3e04db65203b833480e5a91f6f7cf9b5e149902e9feb243f",
};

/// Black Marble 2016, the lights alone in grey (NASA Earth Observatory, Joshua Stevens; Suomi NPP VIIRS data from Miguel Román,
/// NASA GSFC).
const NIGHT: Pinned = Pinned {
    name: "BlackMarble_2016_3km_gray.jpg",
    url: "https://assets.science.nasa.gov/content/dam/science/esd/eo/images/imagerecords/144000/144897/BlackMarble_2016_3km_gray.jpg",
    bytes: 3_064_569,
    sha256: "3fbc8aae3529dc1ebfcf3aa9361bd3dfc11d19950a6af6d8ed2df61bd8b0134d",
};

/// How many texels across a face of each: a face is a quarter of the way round, so 512 is 2048 round the equator.
const LAND: usize = 512;
const SEA: usize = 64;
const SHORE: usize = 768;
const LIGHTS: usize = 512;
/// How many times as bright the lights are kept (as light, before the square root): a city's middle is the map's white, but a
/// texel is 20 km of it and its dark outskirts.
const LIGHTS_GAIN: f32 = 3.0;

fn sources() -> PathBuf {
    root().join("target").join("earth-src")
}

fn made() -> PathBuf {
    root().join("assets").join("earth")
}

/// `pinned`, in target/earth-src: fetched if it isn't there, or isn't what's pinned.
fn source(pinned: &Pinned) -> Result<PathBuf> {
    let dir = sources();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join(pinned.name);
    if sha256(&path).ok() != Some((pinned.bytes, pinned.sha256.to_string())) {
        fetch(pinned, &path)?;
    }
    Ok(path)
}

/// A map of the whole planet, longitude across (180 west at the left) and latitude down (the north pole at the top): `n` bytes a
/// pixel, and what each byte's worth (`worth`: as light, for a color; as it is, for a mask).
struct Map {
    w: usize,
    h: usize,
    n: usize,
    px: Vec<u8>,
    worth: [f32; 256],
}

fn as_light() -> [f32; 256] {
    std::array::from_fn(|i| light(i as f32))
}

fn as_it_is() -> [f32; 256] {
    std::array::from_fn(|i| i as f32 / 255.0)
}

impl Map {
    /// The map at (`x`, `y`) in its pixels (a pixel's middle at its half), between the four round it: round the world across,
    /// held at the poles.
    fn at(&self, x: f64, y: f64, out: &mut [f32]) {
        let (fx, fy) = (x - 0.5, (y - 0.5).clamp(0.0, (self.h - 1) as f64));
        let (x0, y0) = (fx.floor(), fy.floor());
        let (ax, ay) = ((fx - x0) as f32, (fy - y0) as f32);
        let w = self.w as i64;
        let (xa, xb) = ((x0 as i64).rem_euclid(w) as usize, (x0 as i64 + 1).rem_euclid(w) as usize);
        let (ya, yb) = (y0 as usize, (y0 as usize + 1).min(self.h - 1));
        for (c, out) in out.iter_mut().enumerate().take(self.n) {
            let p = |x: usize, y: usize| self.worth[usize::from(self.px[(y * self.w + x) * self.n + c])];
            let (top, foot) = (p(xa, ya) + (p(xb, ya) - p(xa, ya)) * ax, p(xa, yb) + (p(xb, yb) - p(xa, yb)) * ax);
            *out = top + (foot - top) * ay;
        }
    }

    /// Where a direction out of the planet's middle is on the map, in its pixels: x to where the equator meets Greenwich's
    /// meridian, y to where it meets 90 east, z to the north pole.
    fn place(&self, d: [f64; 3]) -> (f64, f64) {
        let (lon, lat) = (d[1].atan2(d[0]), (d[2] / (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()).asin());
        ((lon / std::f64::consts::TAU + 0.5) * self.w as f64, (0.5 - lat / std::f64::consts::PI) * self.h as f64)
    }
}

fn jpeg(path: &Path, grey: bool) -> Result<(usize, usize, Vec<u8>)> {
    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let options = DecoderOptions::default().jpeg_set_out_colorspace(if grey { ColorSpace::Luma } else { ColorSpace::RGB });
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(&data), options);
    let px = decoder.decode().map_err(|e| format!("{}: {e}", path.display()))?;
    let info = decoder.info().ok_or_else(|| format!("{}: no size", path.display()))?;
    let (w, h) = (usize::from(info.width), usize::from(info.height));
    if px.len() != w * h * if grey { 1 } else { 3 } {
        return Err(format!("{}: {} bytes for {w} by {h}", path.display(), px.len()));
    }
    Ok((w, h, px))
}

/// A PNG's first channel, a byte a pixel.
fn png_first(path: &Path) -> Result<(usize, usize, Vec<u8>)> {
    let file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| format!("{}: {e}", path.display()))?;
    let mut buffer = vec![0u8; reader.output_buffer_size().ok_or_else(|| format!("{}: too big", path.display()))?];
    let info = reader.next_frame(&mut buffer).map_err(|e| format!("{}: {e}", path.display()))?;
    let n = info.color_type.samples();
    let (w, h) = (info.width as usize, info.height as usize);
    Ok((w, h, buffer[..w * h * n].chunks_exact(n).map(|p| p[0]).collect()))
}

/// A map a whole number of times smaller each way, each pixel the average of those it covers (as they're worth), a float each.
fn shrunk(map: &Map, by: usize) -> (usize, usize, Vec<f32>) {
    let (w, h) = (map.w / by, map.h / by);
    let mut out = vec![0.0f32; w * h];
    for (y, row) in out.chunks_mut(w).enumerate() {
        for (x, to) in row.iter_mut().enumerate() {
            let mut sum = 0.0;
            for dy in 0..by {
                for dx in 0..by {
                    sum += map.worth[usize::from(map.px[(y * by + dy) * map.w + x * by + dx])];
                }
            }
            *to = sum / (by * by) as f32;
        }
    }
    (w, h, out)
}

/// `cargo xtask earth`: the maps fetched (if they aren't in target/earth-src already) and assets/earth made of them.
pub fn task() -> Result {
    step("Earth (assets/earth)");
    let (day, water, night) = (source(&DAY)?, source(&WATER)?, source(&NIGHT)?);
    let (w, h, px) = jpeg(&day, false)?;
    let day = Map { w, h, n: 3, px, worth: as_light() };
    let (w, h, px) = png_first(&water)?;
    let water = Map { w, h, n: 1, px, worth: as_it_is() };
    let (w, h, px) = jpeg(&night, true)?;
    let night = Map { w, h, n: 1, px, worth: as_light() };
    println!("the day's map {} by {}, the water's {} by {}, the night's {} by {}", day.w, day.h, water.w, water.h, night.w, night.h);

    // How much of the planet at a direction is water, 0 to 1.
    let wet = |d: [f64; 3]| {
        let mut m = [0.0f32];
        let (x, y) = water.place(d);
        water.at(x, y, &mut m);
        m[0]
    };
    // The land's color: where the mask is sure it's land, so that the sea's navy at a shore (and the JPEG's ringing there)
    // isn't in it.
    let land = Cube::gathered(LAND, 3, 4, &|_, _, _| {}, |d, out| {
        let (x, y) = day.place(d);
        day.at(x, y, out);
        ((0.5 - wet(d)) * 4.0).clamp(0.0, 1.0)
    });
    let sea = Cube::gathered(SEA, 3, 16, &|_, _, _| {}, |d, out| {
        let (x, y) = day.place(d);
        day.at(x, y, out);
        ((wet(d) - 0.5) * 4.0).clamp(0.0, 1.0)
    });
    let shore = Cube::gathered(SHORE, 1, 4, &|_, _, _| {}, |d, out| {
        out[0] = 1.0 - wet(d);
        1.0
    });
    // The lights, a third the size first: the map has 37 pixels a degree, and a texel wants about five.
    let (w, h, dim) = shrunk(&night, 3);
    let lit = |x: usize, y: usize| dim[y.min(h - 1) * w + x % w];
    let lights = Cube::gathered(LIGHTS, 1, 4, &|_, _, _| {}, |d, out| {
        let (lon, lat) = (d[1].atan2(d[0]), (d[2] / (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()).asin());
        let (x, y) = ((lon / std::f64::consts::TAU + 0.5) * w as f64 - 0.5, ((0.5 - lat / std::f64::consts::PI) * h as f64 - 0.5).clamp(0.0, (h - 1) as f64));
        let (x0, y0) = (x.floor(), y.floor());
        let (ax, ay) = ((x - x0) as f32, (y - y0) as f32);
        let (xa, ya) = ((x0 as i64).rem_euclid(w as i64) as usize, y0 as usize);
        let (top, foot) = (lit(xa, ya) + (lit(xa + 1, ya) - lit(xa, ya)) * ax, lit(xa, ya + 1) + (lit(xa + 1, ya + 1) - lit(xa, ya + 1)) * ax);
        out[0] = top + (foot - top) * ay;
        1.0
    });

    let land = averaged(&land.sizes());
    let sea = averaged(&sea.sizes());
    let shore = averaged(&shore.sizes());
    let lights: Vec<Vec<f32>> = averaged(&lights.sizes()).into_iter().map(|level| level.into_iter().map(|l| (l * LIGHTS_GAIN).clamp(0.0, 1.0).sqrt()).collect()).collect();
    // How the lights spread, for choosing the gain by: the brightest texels of the biggest size.
    let mut sorted = lights[0].clone();
    sorted.sort_by(f32::total_cmp);
    let at = |part: f64| sorted[((sorted.len() - 1) as f64 * part) as usize];
    println!("the lights' texels, as kept: half are under {:.3}, 99% under {:.3}, 99.9% under {:.3}, 99.99% under {:.3}; {:.3}% are white", at(0.5), at(0.99), at(0.999), at(0.9999), sorted.iter().filter(|v| **v >= 1.0).count() as f64 * 100.0 / sorted.len() as f64);

    let dir = made();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for (name, bytes) in [("land.dds", colors_file(&land, LAND)), ("sea.dds", colors_file(&sea, SEA)), ("shore.dds", numbers_file(&shore, SHORE)), ("lights.dds", numbers_file(&lights, LIGHTS))] {
        let path = dir.join(name);
        std::fs::write(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("{}: {} bytes, SHA-256 {}", path.display(), bytes.len(), sha256(&path)?.1);
    }
    Ok(())
}
