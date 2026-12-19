//! The light a scene can have besides the one light from above: the Sun's and Earth's, as the sky over the Moon has them (pms's
//! iss/moon.rs); the light round what moves, from a probe; and lightmaps, for faces whose light's been worked out already (the skate
//! park's, baked by iss/skate/gi.rs). solid and the graphics card light by the same numbers.

use std::sync::{Arc, PoisonError, RwLock};

use crate::solid::{V3, dot};

/// The light over a place: how much of it's everywhere, and the Sun's and Earth's, each which way it comes from and how strong (the
/// Sun's 1 when it's up). Faces are lit as much as they face each (solid.rs's `lit`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Light {
    pub ambient: f32,
    pub sun: (V3, f32),
    pub earth: (V3, f32),
}

impl Light {
    /// Something that tells two lights apart, for what's kept for one (gpu3d.rs's kept faces).
    pub fn key(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for x in [self.ambient, self.sun.0[0], self.sun.0[1], self.sun.0[2], self.sun.1, self.earth.0[0], self.earth.0[1], self.earth.0[2], self.earth.1] {
            h = (h ^ u64::from(x.to_bits())).wrapping_mul(0x0100_0000_01b3);
        }
        h
    }
}

/// How bright a bake has the Sun's light, and Earth's, on a face square to it.
pub const SUN: f32 = 0.92;
pub const EARTH: f32 = 0.95;

/// The Sun's and Earth's own light on a face facing `n`, as a bake has it, but with nothing in their way: for what moves, lit by a
/// probe (solid's `lit3`).
#[inline]
pub fn straight(l: &Light, n: V3) -> f32 {
    SUN * l.sun.1 * dot(n, l.sun.0).max(0.0) + EARTH * l.earth.1 * dot(n, l.earth.0).max(0.0)
}

/// The light from `cube` (a probe's: what comes from +x, -x, +y, -y, +z and -z) on a face facing `n`: each way's, as much as the face
/// faces it.
#[inline]
pub fn cubed(cube: &[[f32; 3]; 6], n: V3) -> [f32; 3] {
    let w = [n[0].max(0.0), (-n[0]).max(0.0), n[1].max(0.0), (-n[1]).max(0.0), n[2].max(0.0), (-n[2]).max(0.0)].map(|x| x * x);
    std::array::from_fn(|c| (0..6).map(|k| cube[k][c] * w[k]).sum())
}

// --- Lightmaps ----------------------------------------------------------------------------------------------------------------

/// A tile of a face's: its texels across and down, and where its first is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tile {
    pub w: u16,
    pub h: u16,
    pub at: u32,
}

/// A face's lightmap: its tiles across and down, and where its first is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Map {
    pub tx: u16,
    pub ty: u16,
    pub first: u32,
}

/// A face's light, for drawing it: its map, the tiles and the light (each texel's `pack`ed).
#[derive(Clone, Copy)]
pub struct FaceLight<'a> {
    pub map: Map,
    pub tiles: &'a [Tile],
    pub light: &'a [u32],
}

/// The most light a texel holds (`pack`): 511 512ths of 2 to the 16th.
pub const PACKED_MOST: f32 = 65408.0;

/// Light as the graphics card's `R9G9B9E5_SHAREDEXP` has it: nine bits each of red, green and blue, and an exponent of five bits they
/// share. A quarter of the room three floats take, to a 512th of the brightest of the three; a baked texel's (`FaceLight`, the atlas),
/// read the same here and on the card. What's past `PACKED_MOST` is that, and under nothing nothing.
pub fn pack(c: [f32; 3]) -> u32 {
    let c = c.map(|x| if x.is_nan() { 0.0 } else { x.clamp(0.0, PACKED_MOST) });
    let most = c[0].max(c[1]).max(c[2]);
    // The brightest's power of two, from its float's bits (no less than 2^-16), and the exponent from it: as big as fills its nine bits.
    let power = if most < 1.0 / 65536.0 { -16 } else { ((most.to_bits() >> 23) & 0xff) as i32 - 127 };
    let mut e = power + 16;
    // 2 to the (24 - e): what each of the nine bits' steps is under the exponent `e`.
    let steps = |e: i32| f32::from_bits(((151 - e) as u32) << 23);
    if (most * steps(e) + 0.5).floor() >= 512.0 {
        e += 1;
    }
    let k = steps(e);
    let [r, g, b] = c.map(|x| ((x * k + 0.5).floor() as u32).min(511));
    r | (g << 9) | (b << 18) | ((e as u32) << 27)
}

/// What `pack` packed.
#[inline]
pub fn unpack(p: u32) -> [f32; 3] {
    let k = f32::from_bits((103 + (p >> 27)) << 23);
    [(p & 511) as f32 * k, ((p >> 9) & 511) as f32 * k, ((p >> 18) & 511) as f32 * k]
}

impl FaceLight<'_> {
    /// The face's map as the graphics card's corners carry it (gpu3d.hlsl's `face_ps`): its first tile, plus one, from bit 12; its
    /// tiles across and down, less one, six bits each.
    pub fn packed(&self) -> u32 {
        ((self.map.first + 1) << 12) | (u32::from(self.map.tx - 1) << 6) | u32::from(self.map.ty - 1)
    }

    /// The light at (`u`, `v`) across the face (0 to 1 each, as solid's `UV`), between the four texels nearest: a tile's go from edge
    /// to edge of it.
    #[inline]
    pub fn at(&self, u: f32, v: f32) -> [f32; 3] {
        let (tx, ty) = (f32::from(self.map.tx), f32::from(self.map.ty));
        let (fu, fv) = (u.clamp(0.0, 0.9999) * tx, v.clamp(0.0, 0.9999) * ty);
        let (a, b) = (fu as usize, fv as usize);
        let tile = self.tiles[self.map.first as usize + b * usize::from(self.map.tx) + a];
        let (w, h) = (usize::from(tile.w), usize::from(tile.h));
        let x = ((fu - a as f32) * (w - 1) as f32).clamp(0.0, (w - 1) as f32);
        let y = ((fv - b as f32) * (h - 1) as f32).clamp(0.0, (h - 1) as f32);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let (kx, ky) = (x - x0 as f32, y - y0 as f32);
        let at = |x: usize, y: usize| unpack(self.light[tile.at as usize + y * w + x]);
        let (p, q, r, s) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
        std::array::from_fn(|c| (p[c] * (1.0 - kx) + q[c] * kx) * (1.0 - ky) + (r[c] * (1.0 - kx) + s[c] * kx) * ky)
    }
}

/// How wide a bake's atlas is, as the graphics card has it (`Baked::atlas`).
pub const ATLAS_W: usize = 2048;

/// A scene's light, baked: what a draw whose faces begin with that scene's, in its order, is lit by (solid's `Ctx::gi`).
pub trait Baked: Send + Sync {
    /// Its number: each bake's another, and none is 0.
    fn number(&self) -> u32;

    /// Face `face`'s light, if it's lit by a map.
    fn face(&self, face: usize) -> Option<FaceLight<'_>>;

    /// Whether face `face` isn't drawn, the lamps lighting what it was painted to look lit.
    fn hidden(&self, face: usize) -> bool;

    /// Its texels for the graphics card: how tall their atlas is (`ATLAS_W` across), the atlas (each texel's light `pack`ed, a row
    /// after another), and each tile's place in it and size (x, y, across, down).
    fn atlas(&self) -> (usize, &[u32], &[[f32; 4]]);
}

static NOW: RwLock<Option<Arc<dyn Baked>>> = RwLock::new(None);

/// `baked` is what there is now (none: nothing is).
pub fn put(baked: Option<Arc<dyn Baked>>) {
    *NOW.write().unwrap_or_else(PoisonError::into_inner) = baked;
}

/// What's baked now, if anything is.
pub fn current() -> Option<Arc<dyn Baked>> {
    NOW.read().unwrap_or_else(PoisonError::into_inner).clone()
}

#[cfg(test)]
mod packed {
    use super::*;

    /// Light packed is the light to a 512th of its brightest channel, nothing is nothing, too much is the most, and a card's reading
    /// of it (mantissa times 2 to the exponent less 24) is the same.
    #[test]
    fn light_packs_to_a_512th() {
        assert_eq!(unpack(pack([0.0; 3])), [0.0; 3]);
        assert_eq!(unpack(pack([1.0, 1.0, 1.0])), [1.0, 1.0, 1.0]);
        assert_eq!(unpack(pack([f32::NAN, -3.0, 1e9])), [0.0, 0.0, PACKED_MOST]);
        let mut seed = 12345u32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / 16_777_216.0
        };
        for _ in 0..100_000 {
            let scale = 2f32.powf(next() * 30.0 - 14.0);
            let c = [next() * scale, next() * scale, next() * scale];
            let p = pack(c);
            let back = unpack(p);
            let most = c[0].max(c[1]).max(c[2]);
            for k in 0..3 {
                assert!((back[k] - c[k]).abs() <= most / 512.0 + 1e-7, "{c:?} {back:?}");
            }
            let card = |m: u32| m as f32 * 2f32.powi((p >> 27) as i32 - 24);
            assert_eq!(back, [card(p & 511), card((p >> 9) & 511), card((p >> 18) & 511)]);
        }
    }
}
