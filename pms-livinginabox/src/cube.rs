//! Cube maps as the daemon reads them and the graphics card takes them: six faces (Direct3D's), each texel the average of what
//! a function says of points spread over it, every smaller size after it down to one texel, block-compressed (BC1 for colors,
//! BC4 for single numbers) in a DDS. Earth's maps (xtask's earth.rs) and the room (`render`) are made with these.

/// An sRGB code as light, 0 to 1; and back.
pub fn light(code: f32) -> f32 {
    let c = code / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

pub fn code(light: f32) -> f32 {
    let l = light.clamp(0.0, 1.0);
    255.0 * if l <= 0.003_130_8 { l * 12.92 } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 }
}

// --- Cube maps ----------------------------------------------------------------------------------------------------------------

/// The direction out of the middle for a point of a face, as Direct3D has a cube map's faces (+x, -x, +y, -y, +z, -z): `u`
/// across it and `v` down it, each from -1 to 1. pms/src/iss/earth.rs's `face_of` is this the other way about.
pub fn way(face: usize, u: f64, v: f64) -> [f64; 3] {
    match face {
        0 => [1.0, -v, -u],
        1 => [-1.0, -v, u],
        2 => [u, 1.0, v],
        3 => [u, -1.0, -v],
        4 => [u, -v, 1.0],
        _ => [-u, -v, -1.0],
    }
}

/// A cube map being made: for each face, each texel's sums of `n` things, and how much went into them (`weight`).
pub struct Cube {
    size: usize,
    n: usize,
    sums: Vec<f32>,
    weight: Vec<f32>,
}

impl Cube {
    /// Six faces `size` across, of `n` things a texel, nothing in them yet.
    pub fn new(size: usize, n: usize) -> Cube {
        Cube { size, n, sums: vec![0.0; 6 * size * size * n], weight: vec![0.0; 6 * size * size] }
    }

    /// Each texel of six faces `size` across the sum of what `of` says of `fine` by `fine` points spread over it: for each, the
    /// `n` things there and how much they count.
    /// `row` is told each time a thread's done a row of a face: which face, which row, and its texels' `n` things each.
    pub fn gathered(size: usize, n: usize, fine: usize, row: &(dyn Fn(usize, usize, &[f32]) + Sync), of: impl Fn([f64; 3], &mut [f32]) -> f32 + Sync) -> Cube {
        let mut cube = Cube::new(size, n);
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).min(4);
        for b in 0..fine {
            for a in 0..fine {
                cube.look(((a as f64 + 0.5) / fine as f64, (b as f64 + 0.5) / fine as f64), threads, row, &of);
            }
        }
        cube
    }

    /// Six faces `size` across, of `n` things a texel, as somebody else gathered them: each texel's sums and how much went into
    /// them (as `look` adds them up), a face after another. For the graphics card's (pms-novideo-gpu).
    pub fn of_sums(size: usize, n: usize, sums: Vec<f32>, weight: Vec<f32>) -> Option<Cube> {
        (sums.len() == 6 * size * size * n && weight.len() == 6 * size * size).then_some(Cube { size, n, sums, weight })
    }

    /// One look more at each texel, at (`a`, `b`) across and down it (each 0 to 1), on `threads` threads: what `of` says of
    /// what's that way, and how much it counts, added to what's there. Each texel's looks are added in the order they're taken,
    /// however many threads: the same looks make the same sums. `row` is told each time a thread's done a row of a face: which
    /// face, which row, and its texels' `n` things each, as all the looks so far average to.
    pub fn look(&mut self, at: (f64, f64), threads: usize, row: &(dyn Fn(usize, usize, &[f32]) + Sync), of: &(impl Fn([f64; 3], &mut [f32]) -> f32 + Sync)) {
        self.look_on(at, threads, &|_| {}, row, of);
    }

    /// As `look`, each thread told first which it is (0 to `threads`), by `started`, on itself: for pinning it to a processor.
    /// Rows are dealt to the threads one at a time, as each is free, so that none waits on another's slow rows at the end.
    pub fn look_on(&mut self, (a, b): (f64, f64), threads: usize, started: &(dyn Fn(usize) + Sync), row: &(dyn Fn(usize, usize, &[f32]) + Sync), of: &(impl Fn([f64; 3], &mut [f32]) -> f32 + Sync)) {
        let (size, n) = (self.size, self.n);
        let rows = (0..6).flat_map(|f| (0..size).map(move |y| (f, y)));
        let next = std::sync::Mutex::new(self.sums.chunks_mut(size * n).zip(self.weight.chunks_mut(size)).zip(rows));
        std::thread::scope(|scope| {
            for k in 0..threads.max(1) {
                let next = &next;
                scope.spawn(move || {
                    started(k);
                    let mut got = vec![0.0f32; n];
                    loop {
                        let Some(((sums, weights), (face, y))) = next.lock().unwrap_or_else(std::sync::PoisonError::into_inner).next() else { break };
                        for x in 0..size {
                            let u = (x as f64 + a) / size as f64 * 2.0 - 1.0;
                            let v = (y as f64 + b) / size as f64 * 2.0 - 1.0;
                            let k = of(way(face, u, v), &mut got);
                            weights[x] += k;
                            for c in 0..n {
                                sums[x * n + c] += got[c] * k;
                            }
                        }
                        let done: Vec<f32> = (0..size * n).map(|i| if weights[i / n] > 0.0 { sums[i] / weights[i / n] } else { 0.0 }).collect();
                        row(face, y, &done);
                    }
                });
            }
        });
    }

    /// The next size down: each texel the sum of the four it covers.
    fn halved(&self) -> Cube {
        let size = self.size / 2;
        let mut out = Cube { size, n: self.n, sums: vec![0.0; 6 * size * size * self.n], weight: vec![0.0; 6 * size * size] };
        for face in 0..6 {
            for y in 0..size {
                for x in 0..size {
                    let to = (face * size + y) * size + x;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let from = (face * self.size + 2 * y + dy) * self.size + 2 * x + dx;
                        out.weight[to] += self.weight[from];
                        for c in 0..self.n {
                            out.sums[to * self.n + c] += self.sums[from * self.n + c];
                        }
                    }
                }
            }
        }
        out
    }

    /// Every size, from this one down to a single texel a face.
    pub fn sizes(self) -> Vec<Cube> {
        let mut all = vec![self];
        while all[all.len() - 1].size > 1 {
            let next = all[all.len() - 1].halved();
            all.push(next);
        }
        all
    }
}

/// Each size's texels' averages (`n` numbers each), a face after another. One nothing went into (`weight` 0: a texel of the land's
/// colors that's all sea) has what its neighbours on its face that have something average to, three rings of them out; and
/// further out than that, what the texel over it in the next size down has: a shore drawn through it finds the nearest land's
/// color there, not black.
pub fn averaged(sizes: &[Cube]) -> Vec<Vec<f32>> {
    let mut out: Vec<Vec<f32>> = Vec::with_capacity(sizes.len());
    let mut filled: Vec<Vec<bool>> = Vec::with_capacity(sizes.len());
    for cube in sizes {
        let (size, n) = (cube.size, cube.n);
        let mut px = vec![0.0f32; cube.sums.len()];
        let mut has: Vec<bool> = cube.weight.iter().map(|w| *w > 1e-6).collect();
        for (i, w) in cube.weight.iter().enumerate().filter(|(_, w)| **w > 1e-6) {
            for c in 0..n {
                px[i * n + c] = cube.sums[i * n + c] / w;
            }
        }
        for _ in 0..3 {
            let before = has.clone();
            for face in 0..6 {
                for y in 0..size {
                    for x in 0..size {
                        let i = (face * size + y) * size + x;
                        if before[i] {
                            continue;
                        }
                        let (mut sum, mut count) = (vec![0.0f32; n], 0.0f32);
                        for (dx, dy) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                            let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                            if nx < 0 || ny < 0 || nx >= size as i64 || ny >= size as i64 {
                                continue;
                            }
                            let j = (face * size + ny as usize) * size + nx as usize;
                            if before[j] {
                                // The ones beside count twice the ones at the corners.
                                let k = if dx == 0 || dy == 0 { 2.0 } else { 1.0 };
                                count += k;
                                for c in 0..n {
                                    sum[c] += px[j * n + c] * k;
                                }
                            }
                        }
                        if count > 0.0 {
                            for c in 0..n {
                                px[i * n + c] = sum[c] / count;
                            }
                            has[i] = true;
                        }
                    }
                }
            }
        }
        out.push(px);
        filled.push(has);
    }
    // What's still nothing, from the size below, the smallest first: the very smallest from all of it together.
    let last = sizes.len() - 1;
    let n = sizes[last].n;
    let (all, total) = (0..6).fold((vec![0.0f32; n], 0.0f32), |(mut sum, total), face| {
        for (c, sum) in sum.iter_mut().enumerate() {
            *sum += sizes[last].sums[face * n + c];
        }
        (sum, total + sizes[last].weight[face])
    });
    for face in 0..6 {
        if !filled[last][face] {
            for c in 0..n {
                out[last][face * n + c] = if total > 0.0 { all[c] / total } else { 0.0 };
            }
        }
    }
    for level in (0..last).rev() {
        let (size, below) = (sizes[level].size, sizes[level + 1].size);
        let (upper, lower) = out.split_at_mut(level + 1);
        for face in 0..6 {
            for y in 0..size {
                for x in 0..size {
                    let i = (face * size + y) * size + x;
                    if !filled[level][i] {
                        let j = (face * below + (y / 2).min(below - 1)) * below + (x / 2).min(below - 1);
                        for c in 0..n {
                            upper[level][i * n + c] = lower[0][j * n + c];
                        }
                    }
                }
            }
        }
    }
    out
}

// --- Block compression --------------------------------------------------------------------------------------------------------

/// The four by four block at (`bx`, `by`) of a face `size` across whose texels are `n` numbers each (`px`, the face's): what's
/// past the face's edge (a face smaller than a block) is the edge's.
pub fn block(px: &[f32], size: usize, n: usize, bx: usize, by: usize) -> [[f32; 3]; 16] {
    std::array::from_fn(|i| {
        let (x, y) = ((bx * 4 + i % 4).min(size - 1), (by * 4 + i / 4).min(size - 1));
        std::array::from_fn(|c| if c < n { px[(y * size + x) * n + c] } else { 0.0 })
    })
}

/// A color (0 to 255 each) as BC1 keeps an end of a block's line: five bits of red, six of green, five of blue; and that as the
/// color it stands for.
pub fn to_565(c: [f32; 3]) -> u16 {
    let q = |v: f32, most: f32| (v.clamp(0.0, 255.0) / 255.0 * most).round() as u16;
    q(c[0], 31.0) << 11 | q(c[1], 63.0) << 5 | q(c[2], 31.0)
}

pub fn from_565(c: u16) -> [f32; 3] {
    let (r, g, b) = (c >> 11, c >> 5 & 63, c & 31);
    [f32::from(r << 3 | r >> 2), f32::from(g << 2 | g >> 4), f32::from(b << 3 | b >> 2)]
}

/// A block of colors as BC1 has it: two colors, the two between them, and which of the four each texel is. The line through the
/// colors along which they spread the most, its ends then moved to where the texels that chose each of the four say they'd
/// rather be, twice.
pub fn bc1(colors: &[[f32; 3]; 16]) -> [u8; 8] {
    let mean: [f32; 3] = std::array::from_fn(|c| colors.iter().map(|p| p[c]).sum::<f32>() / 16.0);
    let mut cov = [[0.0f32; 3]; 3];
    for p in colors {
        for a in 0..3 {
            for b in 0..3 {
                cov[a][b] += (p[a] - mean[a]) * (p[b] - mean[b]);
            }
        }
    }
    // The way they spread the most: what a vector turns toward, multiplied by how they vary, again and again.
    let mut axis: [f32; 3] = std::array::from_fn(|c| colors.iter().map(|p| p[c]).fold(f32::MIN, f32::max) - colors.iter().map(|p| p[c]).fold(f32::MAX, f32::min));
    for _ in 0..8 {
        let next: [f32; 3] = std::array::from_fn(|a| (0..3).map(|b| cov[a][b] * axis[b]).sum());
        let length = next.iter().map(|v| v * v).sum::<f32>().sqrt();
        if length < 1e-6 {
            break;
        }
        axis = next.map(|v| v / length);
    }
    let length = axis.iter().map(|v| v * v).sum::<f32>().sqrt();
    let axis = if length > 1e-6 { axis.map(|v| v / length) } else { [0.0; 3] };
    let along = |p: &[f32; 3]| (0..3).map(|c| (p[c] - mean[c]) * axis[c]).sum::<f32>();
    let (low, high) = colors.iter().map(along).fold((f32::MAX, f32::MIN), |(l, h), t| (l.min(t), h.max(t)));
    let mut ends = (std::array::from_fn(|c| mean[c] + axis[c] * high), std::array::from_fn(|c| mean[c] + axis[c] * low));
    let mut best: Option<(f32, u16, u16, [u8; 16])> = None;
    for _ in 0..3 {
        let (c0, c1) = (to_565(ends.0), to_565(ends.1));
        let (p0, p1) = (from_565(c0), from_565(c1));
        // The two between: a third and two thirds of the way, cut down to whole numbers, as the daemon reads them.
        let palette = [p0, p1, std::array::from_fn(|c| ((2.0 * p0[c] + p1[c]) / 3.0).floor()), std::array::from_fn(|c| ((p0[c] + 2.0 * p1[c]) / 3.0).floor())];
        let mut which = [0u8; 16];
        let mut error = 0.0;
        for (i, p) in colors.iter().enumerate() {
            let off = |q: &[f32; 3]| (0..3).map(|c| (p[c] - q[c]).powi(2)).sum::<f32>();
            let (k, e) = palette.iter().map(off).enumerate().fold((0, f32::MAX), |(k, e), (j, d)| if d < e { (j, d) } else { (k, e) });
            which[i] = k as u8;
            error += e;
        }
        if best.as_ref().is_none_or(|b| error < b.0) {
            best = Some((error, c0, c1, which));
        }
        // The ends that fit those choices best: each texel is so much of one end and the rest of the other.
        let share = [1.0f32, 0.0, 2.0 / 3.0, 1.0 / 3.0];
        let (mut aa, mut ab, mut bb) = (0.0f32, 0.0f32, 0.0f32);
        let (mut ax, mut bx) = ([0.0f32; 3], [0.0f32; 3]);
        for (i, p) in colors.iter().enumerate() {
            let (a, b) = (share[usize::from(which[i])], 1.0 - share[usize::from(which[i])]);
            aa += a * a;
            ab += a * b;
            bb += b * b;
            for c in 0..3 {
                ax[c] += a * p[c];
                bx[c] += b * p[c];
            }
        }
        let det = aa * bb - ab * ab;
        if det.abs() < 1e-4 {
            break;
        }
        ends = (std::array::from_fn(|c| (ax[c] * bb - bx[c] * ab) / det), std::array::from_fn(|c| (bx[c] * aa - ax[c] * ab) / det));
    }
    let (_, mut c0, mut c1, mut which) = best.expect("a first try");
    // The first end's the greater number: that's what says there are four colors and not three and a hole.
    if c0 < c1 {
        (c0, c1) = (c1, c0);
        which = which.map(|k| k ^ 1);
    }
    if c0 == c1 {
        which = [0; 16];
    }
    let bits = which.iter().enumerate().fold(0u32, |all, (i, k)| all | u32::from(*k) << (2 * i));
    let mut out = [0u8; 8];
    out[..2].copy_from_slice(&c0.to_le_bytes());
    out[2..4].copy_from_slice(&c1.to_le_bytes());
    out[4..].copy_from_slice(&bits.to_le_bytes());
    out
}

/// A block of single numbers (0 to 255) as BC4 has it: its greatest and its least, the six between them, and which of the eight
/// each texel is.
pub fn bc4(values: &[f32; 16]) -> [u8; 8] {
    let q = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    let (low, high) = values.iter().fold((255u8, 0u8), |(l, h), v| (l.min(q(*v)), h.max(q(*v))));
    let mut out = [0u8; 8];
    (out[0], out[1]) = (high, low);
    if high == low {
        return out;
    }
    let palette: [f32; 8] = std::array::from_fn(|k| match k {
        0 => f32::from(high),
        1 => f32::from(low),
        k => (f32::from(high) * (8 - k) as f32 + f32::from(low) * (k - 1) as f32) / 7.0,
    });
    let mut bits = 0u64;
    for (i, v) in values.iter().enumerate() {
        let (k, _) = palette.iter().enumerate().fold((0, f32::MAX), |(k, e), (j, p)| if (p - v).abs() < e { (j, (p - v).abs()) } else { (k, e) });
        bits |= (k as u64) << (3 * i);
    }
    out[2..].copy_from_slice(&bits.to_le_bytes()[..6]);
    out
}

/// A cube map's file: a DDS (Direct3D's own, with its newer header for the format's number), `size` across a face, each face's
/// sizes after one another from the biggest, as `blocks` gives each: its bytes for a face of a size.
pub fn dds(size: usize, sizes: usize, format: u32, blocks: impl Fn(usize, usize) -> Vec<u8>) -> Vec<u8> {
    let mut out = Vec::new();
    let mut word = |v: u32| out.extend_from_slice(&v.to_le_bytes());
    word(0x2053_4444);
    // The header: its size, what's in it (caps, height, width, pixel format, mip count, linear size), the size, the first
    // picture's bytes, no depth, how many sizes.
    for v in [124, 0x1 | 0x2 | 0x4 | 0x1000 | 0x2_0000 | 0x8_0000, size as u32, size as u32, (size.div_ceil(4) * size.div_ceil(4) * 8) as u32, 0, sizes as u32] {
        word(v);
    }
    (0..11).for_each(|_| word(0));
    // Its pixel format: the newer header says.
    for v in [32, 0x4, u32::from_le_bytes(*b"DX10"), 0, 0, 0, 0, 0] {
        word(v);
    }
    // Complex, a texture, with mipmaps; a cube map, all six faces.
    for v in [0x8 | 0x1000 | 0x40_0000, 0x200 | 0xFC00, 0, 0, 0] {
        word(v);
    }
    // The newer header: the format, a 2D texture, a cube, one of them.
    for v in [format, 3, 0x4, 1, 0] {
        word(v);
    }
    for face in 0..6 {
        for level in 0..sizes {
            out.extend(blocks(face, level));
        }
    }
    out
}

pub const BC1: u32 = 71;
pub const BC4: u32 = 80;

/// A BC1 block's sixteen colors (sRGB bytes), as the graphics card reads them: four colors when its first end's the greater
/// number, else three and black (a hole, where there's none to see through).
pub fn bc1_colors(block: &[u8]) -> [[u8; 3]; 16] {
    let (c0, c1) = (u16::from_le_bytes([block[0], block[1]]), u16::from_le_bytes([block[2], block[3]]));
    let (a, b) = (from_565(c0), from_565(c1));
    let mix = |k: f32| -> [f32; 3] { std::array::from_fn(|c| a[c] * (1.0 - k) + b[c] * k) };
    let four = if c0 > c1 { [a, b, mix(1.0 / 3.0), mix(2.0 / 3.0)] } else { [a, b, mix(0.5), [0.0; 3]] };
    let bits = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
    std::array::from_fn(|i| four[(bits >> (2 * i) & 3) as usize].map(|v| v.round() as u8))
}

/// Where each face of a cube map goes in it unfolded, by Direct3D's number for it (+x, -x, +y, -y, +z, -z): its column and its
/// row, four across and three down, as one standing in the room sees them in a world whose x, y and z go as the left hand's
/// thumb and fingers do (Direct3D's): the walls round, the ceiling over +z and the floor under it. It's shown the other way
/// round (`unfolded_at`), as in a right-handed world, the one the room's made in (Lena hangs the right way round).
pub const UNFOLDED: [(usize, usize); 6] = [(2, 1), (0, 1), (1, 0), (1, 2), (1, 1), (3, 1)];

/// Where texel (`x`, `y`) of `face`, `size` across, goes in the cube map unfolded (`UNFOLDED`): a picture four faces across and
/// three down.
pub fn unfolded_at(face: usize, x: usize, y: usize, size: usize) -> (usize, usize) {
    let (col, row) = UNFOLDED[face];
    (4 * size - 1 - (col * size + x), row * size + y)
}

/// A BC1 cube map's file (`colors_file`'s, `size` across) unfolded (`unfolded_at`), its biggest size: RGBA, a row after another,
/// what's no face's clear. None if the file's too short for it.
pub fn unfolded(file: &[u8], size: usize) -> Option<Vec<u8>> {
    let (w, n) = (4 * size, size.div_ceil(4));
    let levels: usize = (0..=size.trailing_zeros()).map(|k| (size >> k).div_ceil(4).pow(2) * 8).sum();
    let mut out = vec![0u8; w * 3 * size * 4];
    for face in 0..6 {
        let at = 148 + face * levels;
        let blocks = file.get(at..at + n * n * 8)?;
        for (b, block) in blocks.as_chunks::<8>().0.iter().enumerate() {
            for (i, c) in bc1_colors(block).into_iter().enumerate() {
                let (x, y) = ((b % n) * 4 + i % 4, (b / n) * 4 + i / 4);
                if x < size && y < size {
                    let (ux, uy) = unfolded_at(face, x, y, size);
                    out[(uy * w + ux) * 4..][..4].copy_from_slice(&[c[0], c[1], c[2], 255]);
                }
            }
        }
    }
    Some(out)
}

/// Colors (as light, three a texel) as a BC1 cube map's file.
pub fn colors_file(levels: &[Vec<f32>], size: usize) -> Vec<u8> {
    dds(size, levels.len(), BC1, |face, level| {
        let s = size >> level;
        let px: Vec<f32> = levels[level][face * s * s * 3..(face + 1) * s * s * 3].iter().map(|l| code(*l)).collect();
        let n = s.div_ceil(4);
        (0..n * n).flat_map(|b| bc1(&block(&px, s, 3, b % n, b / n))).collect()
    })
}

/// Numbers (0 to 1, one a texel) as a BC4 cube map's file.
pub fn numbers_file(levels: &[Vec<f32>], size: usize) -> Vec<u8> {
    dds(size, levels.len(), BC4, |face, level| {
        let s = size >> level;
        let px: Vec<f32> = levels[level][face * s * s..(face + 1) * s * s].iter().map(|v| v * 255.0).collect();
        let n = s.div_ceil(4);
        (0..n * n).flat_map(|b| bc4(&block(&px, s, 1, b % n, b / n).map(|p| p[0]))).collect()
    })
}

