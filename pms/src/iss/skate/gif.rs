//! A small GIF writer, for the skater's previews (a test's: nothing ships with it): one palette for the whole film, picked from
//! its own colors; each picture only what changed since the one before, the rest see-through; LZW as GIF has it.

use std::collections::HashMap;

use super::super::solid::Rgb;

/// The palette's last place is what's see-through.
const CLEAR: u8 = 255;

/// A color's place among 32 levels a channel.
fn bin(c: Rgb) -> usize {
    (usize::from(c[0]) >> 3) << 10 | (usize::from(c[1]) >> 3) << 5 | usize::from(c[2]) >> 3
}

fn far(a: Rgb, b: Rgb) -> i32 {
    (0..3).map(|i| (i32::from(a[i]) - i32::from(b[i])).pow(2)).sum()
}

/// 255 colors for `frames`: the commonest first, none too near one already taken (nearer allowed as the places run out).
fn palette(frames: &[Vec<Rgb>]) -> Vec<Rgb> {
    let mut count = vec![(0u32, [0u32; 3]); 1 << 15];
    for f in frames.iter().step_by((frames.len() / 40).max(1)) {
        for c in f {
            let e = &mut count[bin(*c)];
            e.0 += 1;
            for (sum, v) in e.1.iter_mut().zip(c) {
                *sum += u32::from(*v);
            }
        }
    }
    let mut bins: Vec<(u32, Rgb)> = count.iter().filter(|(n, _)| *n > 0).map(|(n, sum)| (*n, sum.map(|s| (s / n) as u8))).collect();
    bins.sort_unstable_by_key(|b| std::cmp::Reverse(b.0));
    let mut out: Vec<Rgb> = Vec::new();
    for apart in [24 * 24, 14 * 14, 8 * 8, 0] {
        for (_, c) in &bins {
            if out.len() >= 255 {
                break;
            }
            if out.iter().all(|o| far(*o, *c) > apart || (apart == 0 && o != c)) {
                out.push(*c);
            }
        }
    }
    out.resize(255, [0, 0, 0]);
    out
}

/// GIF's LZW of `data`, its codes starting 9 bits wide, in blocks of 255 bytes at most.
fn lzw(data: &[u8], out: &mut Vec<u8>) {
    const MIN: u32 = 8;
    let (clear, end) = (1u32 << MIN, (1u32 << MIN) + 1);
    out.push(MIN as u8);
    let (mut acc, mut bits) = (0u64, 0u32);
    let mut bytes: Vec<u8> = Vec::new();
    let mut emit = |code: u32, width: u32, bytes: &mut Vec<u8>| {
        acc |= u64::from(code) << bits;
        bits += width;
        while bits >= 8 {
            bytes.push(acc as u8);
            acc >>= 8;
            bits -= 8;
        }
    };
    let mut table: HashMap<(u32, u8), u32> = HashMap::new();
    let (mut next, mut width) = (end + 1, MIN + 1);
    emit(clear, width, &mut bytes);
    let mut cur: Option<u32> = None;
    for b in data {
        let Some(c) = cur else {
            cur = Some(u32::from(*b));
            continue;
        };
        if let Some(code) = table.get(&(c, *b)) {
            cur = Some(*code);
            continue;
        }
        emit(c, width, &mut bytes);
        if next < 4096 {
            table.insert((c, *b), next);
            if next == 1 << width && width < 12 {
                width += 1;
            }
            next += 1;
        } else {
            emit(clear, width, &mut bytes);
            table.clear();
            (next, width) = (end + 1, MIN + 1);
        }
        cur = Some(u32::from(*b));
    }
    if let Some(c) = cur {
        emit(c, width, &mut bytes);
    }
    emit(end, width, &mut bytes);
    // Whatever bits are left.
    emit(0, 7, &mut bytes);
    for block in bytes.chunks(255) {
        out.push(block.len() as u8);
        out.extend_from_slice(block);
    }
    out.push(0);
}

/// `frames`, each `w` by `h`, as a GIF that loops, `cs` hundredths of a second a picture.
pub(super) fn encode(frames: &[Vec<Rgb>], w: usize, h: usize, cs: u16) -> Vec<u8> {
    let pal = palette(frames);
    let mut nearest: Vec<Option<u8>> = vec![None; 1 << 15];
    let mut index = |c: Rgb| -> u8 {
        *nearest[bin(c)].get_or_insert_with(|| pal.iter().enumerate().min_by_key(|(_, p)| far(**p, c)).map_or(0, |(i, _)| i as u8))
    };
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"GIF89a");
    out.extend_from_slice(&(w as u16).to_le_bytes());
    out.extend_from_slice(&(h as u16).to_le_bytes());
    out.extend_from_slice(&[0xF7, 0, 0]);
    for c in &pal {
        out.extend_from_slice(c);
    }
    out.extend_from_slice(&[0, 0, 0]);
    // Round and round.
    out.extend_from_slice(&[0x21, 0xFF, 11]);
    out.extend_from_slice(b"NETSCAPE2.0");
    out.extend_from_slice(&[3, 1, 0, 0, 0]);
    let mut shown: Vec<u8> = Vec::new();
    for f in frames {
        let now: Vec<u8> = f.iter().map(|c| index(*c)).collect();
        // The box round what changed; all of it, the first time.
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0usize, 0usize);
        if shown.is_empty() {
            (x0, y0, x1, y1) = (0, 0, w, h);
        } else {
            for y in 0..h {
                for x in 0..w {
                    if now[y * w + x] != shown[y * w + x] {
                        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
                    }
                }
            }
            if x0 >= x1 {
                (x0, y0, x1, y1) = (0, 0, 1, 1);
            }
        }
        let mut data = Vec::with_capacity((x1 - x0) * (y1 - y0));
        for y in y0..y1 {
            for x in x0..x1 {
                let i = y * w + x;
                data.push(if !shown.is_empty() && now[i] == shown[i] { CLEAR } else { now[i] });
            }
        }
        // Left as it is when the next comes, what's see-through showing the one before.
        out.extend_from_slice(&[0x21, 0xF9, 4, 0x05]);
        out.extend_from_slice(&cs.to_le_bytes());
        out.extend_from_slice(&[CLEAR, 0, 0x2C]);
        for v in [x0, y0, x1 - x0, y1 - y0] {
            out.extend_from_slice(&(v as u16).to_le_bytes());
        }
        out.push(0);
        lzw(&data, &mut out);
        shown = now;
    }
    out.push(0x3B);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_of_two_pictures_is_a_gif_with_both() {
        let a = vec![[10, 20, 30]; 12];
        let mut b = a.clone();
        b[5] = [200, 100, 50];
        let bytes = encode(&[a, b], 4, 3, 5);
        assert_eq!(&bytes[..6], b"GIF89a");
        assert_eq!(bytes.last(), Some(&0x3B));
        assert_eq!(bytes.windows(3).filter(|w| *w == [0x21, 0xF9, 4]).count(), 2, "a picture each");
    }
}
