//! The set's own channels in the Media Pimper's card (crate::feed): the test card (2), the crab (3) or his sign, static (4) and Captain Midnight
//! (1295), each drawn for the feed's 640 by 480 screen as the set draws it for its own, at the set's moment, which the set says
//! (`Moment`); and the static a set shows between channels, which the tuner card shows too, as it's tuning with it.
//!
//! Nothing here is the set's picture made bigger: each is drawn again at the feed's size, inside the safe areas (crate::feed's
//! safe.rs) where it's something to see or read, the bars and the black behind the crab out to the frame's edges. Each is the
//! set's own look: the same bars, the same crab in the same colors, the same message; which the feed, with the room, sets as the
//! tape had it, in its five lines and a character generator's letters (`midnight_card`). What's random is the set's numbers, the
//! same way: the set says where its numbers stood for a frame, and the feed goes on from there, so that a frame of static or of
//! the tape's faults is the same frame whoever draws it, and nothing here has numbers of its own.
//!
//! It costs only what moves: the bars once; the crab where it was and where it is; the tape's faults where they were and where
//! they are; static, all of it, every frame, as static is.

use super::{BLACK, Canvas, FINE, Says, Shape, bars, logo_shape, next_number};
use crate::feed::pic::Pic;
use crate::feed::{Rect, SCREEN_H, SCREEN_W, safe};
use crate::lang::pimper as t;

/// What a set showed at a moment, on one of its own channels, for its feed to show the same.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Moment {
    /// The test card, which holds still.
    Bars,
    /// The crab: where it is in the room it has, from 0 to 1 each way, and its color.
    Crab { x: f32, y: f32, color: [u8; 3] },
    /// He's out for a walk: his sign (sign.rs), and how far down it's come, in percent.
    CrabsOut(u8),
    /// Static, from where the set's numbers stood for it: channel 4, or a set between channels.
    Snow(u32),
    /// Captain Midnight's tape: its counter (ms), where the set's numbers stood for its faults, how many rows the set has (its faults
    /// are its rows, and its band of noise one of them) and how wide it is, and what's on his card.
    Midnight { tape: u32, from: u32, rows: u16, wide: u16, says: Says },
    /// The cable guy's there, whatever the channel: his clipboard (cable_guy.rs).
    CableGuy(super::cable_guy::Order),
}

/// The room the crab has: action safe, as everything that moves keeps to it.
const ROOM: Rect = safe::action(SCREEN_W, SCREEN_H);
/// Where the message goes: title safe, as everything that's read does.
const WORDS: Rect = safe::title(SCREEN_W, SCREEN_H);

/// A set's own channel's feed, on the feeds' thread: its screen, and what it last drew there.
pub(crate) struct Feeder {
    px: Vec<u8>,
    drawn: Option<Moment>,
    dirty: Vec<Rect>,
    /// The crab, at the feed's size, and where it was last drawn.
    crab: Option<Crab>,
    crab_at: Option<Rect>,
    /// Captain Midnight's card, with the message or without; and the rows the tape's faults changed last.
    card: Vec<u8>,
    card_for: Option<Says>,
    faults: Vec<usize>,
}

impl Default for Feeder {
    fn default() -> Self {
        Feeder::new()
    }
}

impl Feeder {
    pub fn new() -> Feeder {
        let mut px = vec![0u8; SCREEN_W * SCREEN_H * 4];
        px.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
        Feeder { px, drawn: None, dirty: Vec::new(), crab: None, crab_at: None, card: Vec::new(), card_for: None, faults: Vec::new() }
    }

    /// The screen as it was last drawn, BGRA.
    pub fn pixels(&self) -> &[u8] {
        &self.px
    }

    /// The screen at `m`, if anything changed: the parts that did.
    pub fn draw(&mut self, m: Moment) -> Option<&[Rect]> {
        if self.drawn == Some(m) {
            return None;
        }
        // Another channel than the last (or the first): drawn whole.
        let same = |a: &Moment, b: &Moment| std::mem::discriminant(a) == std::mem::discriminant(b);
        let fresh = self.drawn.as_ref().is_none_or(|d| !same(d, &m));
        self.drawn = Some(m);
        self.dirty.clear();
        let whole = Rect::new(0, 0, SCREEN_W, SCREEN_H);
        match m {
            Moment::Bars => {
                bars(&mut Canvas { w: SCREEN_W, h: SCREEN_H, px: &mut self.px });
                self.dirty.push(whole);
            }
            Moment::Crab { x, y, color } => self.crab(fresh, x, y, color),
            Moment::CrabsOut(down) => {
                let mut p = Pic { w: SCREEN_W, h: SCREEN_H, px: std::mem::take(&mut self.px) };
                super::sign::on_a_feed(&mut p, f32::from(down) / 100.0);
                self.px = p.px;
                self.dirty.push(whole);
            }
            Moment::Snow(from) => {
                snow(&mut Canvas { w: SCREEN_W, h: SCREEN_H, px: &mut self.px }, from);
                self.dirty.push(whole);
            }
            Moment::CableGuy(order) => {
                let mut p = Pic { w: SCREEN_W, h: SCREEN_H, px: std::mem::take(&mut self.px) };
                super::cable_guy::clipboard(&mut p, order);
                self.px = p.px;
                self.dirty.push(whole);
            }
            Moment::Midnight { tape, from, rows, wide, says } => self.midnight(fresh, tape, from, (usize::from(rows), usize::from(wide)), says),
        }
        Some(&self.dirty)
    }

    /// The crab, `x` and `y` of the way across its room, in `color`: black where it was, and it where it is.
    fn crab(&mut self, fresh: bool, x: f32, y: f32, color: [u8; 3]) {
        let mut c = Canvas { w: SCREEN_W, h: SCREEN_H, px: &mut self.px };
        if fresh {
            c.fill(BLACK);
            self.crab_at = None;
            self.dirty.push(Rect::new(0, 0, SCREEN_W, SCREEN_H));
        }
        // As tall, for its room, as the set's is for its picture: two fifths.
        let tall = SCREEN_H * 2 / 5;
        if self.crab.as_ref().is_none_or(|s| s.height != tall) {
            self.crab = logo_shape(tall).map(Crab::of);
        }
        let Some(shape) = &self.crab else { return };
        if let Some(was) = self.crab_at.take() {
            for row in was.y..was.bottom().min(SCREEN_H) {
                let line = &mut c.px[(row * SCREEN_W + was.x) * 4..(row * SCREEN_W + was.right().min(SCREEN_W)) * 4];
                line.as_chunks_mut::<4>().0.iter_mut().for_each(|p| *p = [0, 0, 0, 255]);
            }
            self.dirty.push(Rect::new(0, was.y, SCREEN_W, was.h));
        }
        let (room_x, room_y) = (ROOM.w.saturating_sub(shape.width) as f32, ROOM.h.saturating_sub(shape.height) as f32);
        let (at_x, at_y) = (ROOM.x as f32 + x.clamp(0.0, 1.0) * room_x, ROOM.y as f32 + y.clamp(0.0, 1.0) * room_y);
        shape.draw(&mut c, at_x, at_y, color);

        // What it covers, a pixel more each way for where it stands between pixels.
        let (left, top) = ((at_x.floor() as usize).saturating_sub(1), (at_y.floor() as usize).saturating_sub(1));
        let at = Rect::new(left, top, (shape.width + 3).min(SCREEN_W - left), (shape.height + 3).min(SCREEN_H - top));
        self.dirty.push(Rect::new(0, at.y, SCREEN_W, at.h));
        self.crab_at = Some(at);
    }

    /// Captain Midnight's tape at `tape`: the card, with what he `says`, and over it the set's faults, from where its numbers
    /// stood (`from`) for a set `rows` tall and `wide` across: a row slipping now and then, and a band of noise rolling up.
    fn midnight(&mut self, fresh: bool, tape: u32, from: u32, (rows, wide): (usize, usize), says: Says) {
        if self.card_for != Some(says) {
            self.card_for = Some(says);
            self.card = midnight_card(says);
            self.faults.clear();
            self.dirty.push(Rect::new(0, 0, SCREEN_W, SCREEN_H));
            self.px.copy_from_slice(&self.card);
        } else if fresh {
            self.px.copy_from_slice(&self.card);
            self.dirty.push(Rect::new(0, 0, SCREEN_W, SCREEN_H));
            self.faults.clear();
        }
        // The rows the last faults were on, as the card has them again.
        let line = SCREEN_W * 4;
        for &y in &self.faults {
            self.px[y * line..(y + 1) * line].copy_from_slice(&self.card[y * line..(y + 1) * line]);
            self.dirty.push(Rect::new(0, y, SCREEN_W, 1));
        }
        self.faults.clear();
        let rows = rows.max(1);
        // The band: the set's row it's on, as many of the feed's rows as that is.
        let band = rows - 1 - (tape as usize / 130) % rows;
        let (band_top, band_end) = (band * SCREEN_H / rows, ((band + 1) * SCREEN_H / rows).max(band * SCREEN_H / rows + 1));
        // A row slips by a pixel of the set's, as wide as that is here.
        let slip = (SCREEN_W / wide.max(1)).max(1);
        let mut n = from;
        for y in 0..SCREEN_H {
            let row = &mut self.px[y * line..(y + 1) * line];
            let mut changed = false;
            if next_number(&mut n, 300) == 0 {
                row.rotate_left(4 * slip);
                changed = true;
            }
            if (band_top..band_end).contains(&y) {
                for x in 0..SCREEN_W {
                    if next_number(&mut n, 4) == 0 {
                        let v = next_number(&mut n, 256) as u8;
                        row[x * 4..x * 4 + 3].copy_from_slice(&[v, v, v]);
                    }
                }
                changed = true;
            }
            if changed {
                self.faults.push(y);
                self.dirty.push(Rect::new(0, y, SCREEN_W, 1));
            }
        }
    }
}

/// The crab at the feed's size, as the set's `Shape` draws it, drawn ahead for each of the ways it can stand between pixels (a
/// `FINE`th of one each way): how much of each pixel it covers, from none to 255, for each. Then a picture of it is a copy, not
/// sixteen looks at each pixel.
struct Crab {
    width: usize,
    height: usize,
    /// For each way it can stand (`FINE` across by `FINE` down), how many pixels across its cover is, and the cover, row by row.
    phases: Vec<(usize, Vec<u8>)>,
}

impl Crab {
    fn of(shape: Shape) -> Crab {
        let (fine_w, fine_h) = (shape.width * FINE, shape.height * FINE);
        let phases = (0..FINE * FINE)
            .map(|phase| {
                let (left, top) = (phase % FINE, phase / FINE);
                let (across, down) = ((left + fine_w) / FINE + 1, (top + fine_h) / FINE + 1);
                let mut cover = vec![0u8; across * down];
                for (cy, row) in cover.chunks_mut(across).enumerate() {
                    for (cx, k) in row.iter_mut().enumerate() {
                        let mut sum = 0u32;
                        for dy in 0..FINE {
                            for dx in 0..FINE {
                                let (sx, sy) = ((cx * FINE + dx).wrapping_sub(left), (cy * FINE + dy).wrapping_sub(top));
                                if sx < fine_w && sy < fine_h {
                                    sum += u32::from(shape.cover[sy * fine_w + sx]);
                                }
                            }
                        }
                        *k = (sum / (FINE * FINE) as u32) as u8;
                    }
                }
                (across, cover)
            })
            .collect();
        Crab { width: shape.width, height: shape.height, phases }
    }

    /// Draws it with its corner at (`x`, `y`), over black, as `Shape::draw` does.
    fn draw(&self, c: &mut Canvas, x: f32, y: f32, color: [u8; 3]) {
        let (left, top) = ((x * FINE as f32).round().max(0.0) as usize, (y * FINE as f32).round().max(0.0) as usize);
        let (across, cover) = &self.phases[(top % FINE) * FINE + left % FINE];
        let (x0, y0) = (left / FINE, top / FINE);
        for (cy, row) in cover.chunks(*across).enumerate() {
            for (cx, k) in row.iter().enumerate().filter(|(_, k)| **k > 0) {
                c.set(x0 + cx, y0 + cy, color.map(|v| (u32::from(v) * u32::from(*k) / 255) as u8));
            }
        }
    }
}

/// Static, from where the set's numbers stood (`from`): each pixel a gray of its own, as the set's are, the numbers going on in the
/// same order, row by row.
pub(super) fn snow(c: &mut Canvas, from: u32) {
    let mut n = from;
    for p in c.px.as_chunks_mut::<4>().0 {
        let v = next_number(&mut n, 256) as u8;
        *p = [v, v, v, 255];
    }
}

/// Captain Midnight's message as it went out over HBO's feed in April 1986, a line each as his character generator set it. It's
/// history, so it stays in its own words in every language; the set's seven lines (tv.rs's `MIDNIGHT`) are the same words wrapped
/// to its width.
const MESSAGE: [&str; 5] = ["GOODEVENING HBO", "FROM CAPTAIN MIDNIGHT", "$12.95/MONTH  ?", "NO WAY !", "[SHOWTIME/MOVIE CHANNEL BEWARE!]"];

/// Where the lines are, as on the tape: the first's top, a little under a quarter of the way down, and a line every so many rows,
/// which puts the fourth across the foot of the bars and the last on their dark row.
const LINE_TOP: usize = 112;
const LINE_PITCH: usize = 65;
/// The generator's dots: two pixels down, and across as many as fit the line inside title safe, two at the most and a quarter of
/// a pixel less at a time (the last line, the longest, was squeezed so on the tape); its letters' hard black edge, so many pixels
/// round them, and their shadow, so many more down and to the right.
const DOT: f32 = 2.0;
const EDGE: usize = 2;
const SHADOW: usize = 2;

/// A mid-80s character generator's letters, of our own: chunky capitals on a grid of dots 8 across and 10 down, every stroke two
/// dots thick, their corners cut a dot; a row of `#` (lit) and `.` for each of the ten, top first, and two dots between letters.
/// Capitals, figures and what goes between them: what his message has, and what he breaks in with (trouble.rs).
const CG: [(char, &str); 47] = [
    ('A', "..####.. .######. ##....## ##....## ##....## ######## ######## ##....## ##....## ##....##"),
    ('B', "#######. ######## ##....## ##....## #######. #######. ##....## ##....## ######## #######."),
    ('C', ".######. ######## ##....## ##...... ##...... ##...... ##...... ##....## ######## .######."),
    ('D', "######.. #######. ##...### ##....## ##....## ##....## ##....## ##...### #######. ######.."),
    ('E', "######## ######## ##...... ##...... ######.. ######.. ##...... ##...... ######## ########"),
    ('F', "######## ######## ##...... ##...... ######.. ######.. ##...... ##...... ##...... ##......"),
    ('G', ".######. ######## ##....## ##...... ##..#### ##..#### ##....## ##....## ######## .######."),
    ('H', "##....## ##....## ##....## ##....## ######## ######## ##....## ##....## ##....## ##....##"),
    ('I', ".######. .######. ...##... ...##... ...##... ...##... ...##... ...##... .######. .######."),
    ('J', "......## ......## ......## ......## ......## ......## ##....## ##....## ######## .######."),
    ('K', "##....## ##...##. ##..##.. ##.##... ####.... ####.... ##.##... ##..##.. ##...##. ##....##"),
    ('L', "##...... ##...... ##...... ##...... ##...... ##...... ##...... ##...... ######## ########"),
    ('M', "##....## ###..### ######## ##.##.## ##.##.## ##....## ##....## ##....## ##....## ##....##"),
    ('N', "##....## ###...## ###...## ####..## ##.##.## ##.##.## ##..#### ##...### ##...### ##....##"),
    ('O', ".######. ######## ##....## ##....## ##....## ##....## ##....## ##....## ######## .######."),
    ('P', "#######. ######## ##....## ##....## ######## #######. ##...... ##...... ##...... ##......"),
    ('Q', ".######. ######## ##....## ##....## ##....## ##....## ##.##.## ##..#### ######## .####.##"),
    ('R', "#######. ######## ##....## ##....## ######## #######. ##..##.. ##...##. ##....## ##....##"),
    ('S', ".######. ######## ##....## ##...... #######. .####### ......## ##....## ######## .######."),
    ('T', "######## ######## ...##... ...##... ...##... ...##... ...##... ...##... ...##... ...##..."),
    ('U', "##....## ##....## ##....## ##....## ##....## ##....## ##....## ##....## ######## .######."),
    ('V', "##....## ##....## ##....## ##....## ##....## .##..##. .##..##. ..####.. ..####.. ...##..."),
    ('W', "##....## ##....## ##....## ##....## ##....## ##.##.## ##.##.## ######## ###..### ##....##"),
    ('X', "##....## ##....## .##..##. ..####.. ...##... ...##... ..####.. .##..##. ##....## ##....##"),
    ('Y', "##....## ##....## ##....## .##..##. ..####.. ...##... ...##... ...##... ...##... ...##..."),
    ('Z', "######## ######## .....##. ....##.. ...##... ..##.... .##..... ##...... ######## ########"),
    ('0', ".######. ######## ##...### ##..#### ##.##.## ##.##.## ####..## ###...## ######## .######."),
    ('1', "...##... ..###... .####... ...##... ...##... ...##... ...##... ...##... .######. .######."),
    ('2', ".######. ######## ##....## ......## .######. #######. ##...... ##...... ######## ########"),
    ('3', ".######. ######## ##....## ......## ..#####. ..#####. ......## ##....## ######## .######."),
    ('4', ".....##. ....###. ...####. ..##.##. .##..##. ##...##. ######## ######## .....##. .....##."),
    ('5', "######## ######## ##...... ##...... #######. ######## ......## ##....## ######## .######."),
    ('6', ".######. ######## ##....## ##...... #######. ######## ##....## ##....## ######## .######."),
    ('7', "######## ######## ......## .....##. .....##. ....##.. ....##.. ...##... ...##... ...##..."),
    ('8', ".######. ######## ##....## ##....## .######. .######. ##....## ##....## ######## .######."),
    ('9', ".######. ######## ##....## ##....## ######## .####### ......## ##....## ######## .######."),
    ('$', "...##... .####### ##.##... ##.##... .######. ...##.## ...##.## #######. ...##... ...##..."),
    ('%', "###...## ###...## ###..##. ....##.. ...##... ...##... ..##.... .##..### ##...### ##...###"),
    (':', "........ ........ ...##... ...##... ........ ........ ...##... ...##... ........ ........"),
    ('-', "........ ........ ........ ........ .######. .######. ........ ........ ........ ........"),
    ('\'', "...##... ...##... ..##.... ........ ........ ........ ........ ........ ........ ........"),
    ('.', "........ ........ ........ ........ ........ ........ ........ ........ ...##... ...##..."),
    ('/', "......## ......## .....##. ....##.. ....##.. ...##... ..##.... ..##.... .##..... ##......"),
    ('?', ".######. ######## ##....## ......## ....###. ...###.. ...##... ........ ...##... ...##..."),
    ('!', "...##... ...##... ...##... ...##... ...##... ...##... ...##... ........ ...##... ...##..."),
    ('[', "..####.. ..####.. ..##.... ..##.... ..##.... ..##.... ..##.... ..##.... ..####.. ..####.."),
    (']', "..####.. ..####.. ....##.. ....##.. ....##.. ....##.. ....##.. ....##.. ..####.. ..####.."),
];
const CG_W: usize = 8;
const CG_ADVANCE: usize = 10;

/// Captain Midnight's card at the feed's size: the SMPTE bars as the set has them (tv.rs's `bars`: the seven at 75%, their
/// reverse under them, and the dark row with -I, white, +Q and the PLUGE), and what he `says` over them: the message as it went out, in its
/// five lines, or what he's broken in about, in as many, in the character generator's letters, white with a hard black edge straight over the bars. Drawn sharp, a dot at a
/// time, as the generator drew it: the signal softens it as the tape did.
fn midnight_card(says: Says) -> Vec<u8> {
    written(match says {
        Says::Nothing => Vec::new(),
        Says::Hbo => MESSAGE.map(str::to_string).to_vec(),
        Says::About(trouble) => trouble.message(false),
    })
}

/// The card with `lines` over the bars.
fn written(lines: Vec<String>) -> Vec<u8> {
    let (w, h) = (SCREEN_W, SCREEN_H);
    let mut px = vec![0u8; w * h * 4];
    bars(&mut Canvas { w, h, px: &mut px });
    if lines.is_empty() {
        return px;
    }
    // How much of each pixel the letters cover.
    let mut ink = vec![0.0f32; w * h];
    for (i, line) in lines.iter().enumerate() {
        let n = line.chars().count();
        let dots = (n * CG_ADVANCE - (CG_ADVANCE - CG_W)) as f32;
        let room = (WORDS.w - 2 * (EDGE + SHADOW)) as f32;
        let across = ((room / dots * 4.0).floor() / 4.0).min(DOT);
        let left = WORDS.x as f32 + (WORDS.w as f32 - dots * across) / 2.0;
        let top = (LINE_TOP + i * LINE_PITCH) as f32;
        for (k, c) in line.chars().enumerate() {
            let Some((_, rows)) = CG.iter().find(|(l, _)| *l == c) else { continue };
            for (r, row) in rows.split(' ').enumerate() {
                for (col, _) in row.bytes().enumerate().filter(|(_, b)| *b == b'#') {
                    cover(&mut ink, w, (left + (k * CG_ADVANCE + col) as f32 * across, top + r as f32 * DOT), (across, DOT));
                }
            }
        }
    }
    // Black where the letters are grown by the edge, and again by the shadow down and to the right of that; the letters white
    // over it. Only round the lines, inside title safe: there's nothing anywhere else.
    let edge = grown(&ink, w, h, EDGE);
    let busy: Vec<bool> = edge.chunks(w).map(|row| row.iter().any(|v| *v > 0.0)).collect();
    for y in (0..h).filter(|y| busy[*y] || (*y >= SHADOW && busy[y - SHADOW])) {
        for x in WORDS.x..WORDS.right() {
            let i = y * w + x;
            let shadow = if x >= SHADOW && y >= SHADOW { edge[i - SHADOW * w - SHADOW] } else { 0.0 };
            let (dark, lit) = (edge[i].max(shadow), ink[i]);
            if dark > 0.0 || lit > 0.0 {
                for v in &mut px[i * 4..i * 4 + 3] {
                    let under = f32::from(*v) * (1.0 - dark);
                    *v = (under + (255.0 - under) * lit).round() as u8;
                }
            }
        }
    }
    px
}

/// A dot of the generator's, at (`x`, `y`) and `w` by `h` pixels, laid on `ink` (a picture `wide` across): each pixel it covers
/// as much as it does.
fn cover(ink: &mut [f32], wide: usize, (x, y): (f32, f32), (w, h): (f32, f32)) {
    let tall = ink.len() / wide.max(1);
    for py in (y.floor().max(0.0) as usize)..((y + h).ceil() as usize).min(tall) {
        let down = ((py + 1) as f32).min(y + h) - (py as f32).max(y);
        for px in (x.floor().max(0.0) as usize)..((x + w).ceil() as usize).min(wide) {
            let across = ((px + 1) as f32).min(x + w) - (px as f32).max(x);
            if down > 0.0 && across > 0.0 {
                let at = &mut ink[py * wide + px];
                *at = (*at + down * across).min(1.0);
            }
        }
    }
}

/// `ink` (`w` by `h`) grown `r` pixels each way: each pixel takes the most there is within `r` of it, across and down. Rows with
/// nothing near them are passed over.
fn grown(ink: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let inked: Vec<bool> = ink.chunks(w).map(|row| row.iter().any(|v| *v > 0.0)).collect();
    let mut across = vec![0.0f32; w * h];
    for y in (0..h).filter(|y| inked[*y]) {
        for x in 0..w {
            across[y * w + x] = ink[y * w + x.saturating_sub(r)..y * w + (x + r + 1).min(w)].iter().copied().fold(0.0, f32::max);
        }
    }
    let mut out = vec![0.0f32; w * h];
    for y in 0..h {
        let near = y.saturating_sub(r)..(y + r + 1).min(h);
        if !inked[near.clone()].contains(&true) {
            continue;
        }
        for x in 0..w {
            out[y * w + x] = near.clone().map(|yy| across[yy * w + x]).fold(0.0, f32::max);
        }
    }
    out
}

/// What the card says of what's on, for a set's own channel at `m`: the clip, by its channel.
pub(crate) fn about(m: Moment) -> String {
    let clip = match m {
        Moment::Bars => t::CLIP_BARS,
        Moment::Crab { .. } => t::CLIP_CRAB,
        Moment::CrabsOut(_) => t::CLIP_CRABS_OUT,
        Moment::Snow(_) => t::CLIP_STATIC,
        Moment::Midnight { .. } => t::CLIP_MIDNIGHT,
        Moment::CableGuy(_) => t::CLIP_CABLE_GUY,
    };
    crate::feed::about(clip.t())
}

#[cfg(test)]
mod tests {
    use super::super::LOGO_COLORS;
    use super::*;
    use crate::trouble::Trouble;

    fn rgb(f: &Feeder, x: usize, y: usize) -> [u8; 3] {
        let i = (y * SCREEN_W + x) * 4;
        [f.px[i + 2], f.px[i + 1], f.px[i]]
    }

    #[test]
    fn the_test_card_is_drawn_once_and_then_holds_still() {
        let mut f = Feeder::new();
        assert_eq!(f.draw(Moment::Bars).map(<[Rect]>::to_vec), Some(vec![Rect::new(0, 0, SCREEN_W, SCREEN_H)]));
        assert!(f.draw(Moment::Bars).is_none());
        assert_eq!(rgb(&f, 10, 10), [192, 192, 192]);
        assert_eq!(rgb(&f, SCREEN_W - 10, 10), [0, 0, 192]);
    }

    #[test]
    fn the_crab_stays_in_action_safe_and_only_where_it_was_and_is_changes() {
        let mut f = Feeder::new();
        f.draw(Moment::Crab { x: 0.0, y: 0.0, color: LOGO_COLORS[0] });
        let shape = f.crab.as_ref().map(|s| (s.width, s.height)).unwrap();
        assert!(shape.1 == SCREEN_H * 2 / 5 && shape.0 > 0);
        for (x, y) in [(0.0, 0.0), (1.0, 1.0), (0.5, 0.25)] {
            f.draw(Moment::Crab { x, y, color: LOGO_COLORS[1] });
            let at = f.crab_at.unwrap();
            assert!(at.x + 1 >= ROOM.x && at.y + 1 >= ROOM.y && at.right() <= ROOM.right() + 3 && at.bottom() <= ROOM.bottom() + 3, "{at:?}");
        }
        // Moved a little: only the rows it was and is on are new.
        let dirty = f.draw(Moment::Crab { x: 0.5, y: 0.26, color: LOGO_COLORS[1] }).unwrap().to_vec();
        let rows: usize = dirty.iter().map(|r| r.h).sum();
        assert!(rows < SCREEN_H * 2 / 5 * 2 + 10 && dirty.iter().all(|r| r.w == SCREEN_W), "{dirty:?}");
        // Nothing of it's left outside where it is.
        let at = f.crab_at.unwrap();
        for y in (0..SCREEN_H).step_by(7).filter(|y| !(at.y..at.bottom()).contains(y)) {
            assert_eq!(rgb(&f, SCREEN_W / 2, y), [0; 3], "{y}");
        }
    }

    /// The crab drawn ahead is the crab the set's shape draws, wherever it stands between pixels.
    #[test]
    fn the_crab_drawn_ahead_is_the_crab_drawn_as_the_set_draws_it() {
        let shape = logo_shape(60).unwrap();
        let crab = Crab::of(logo_shape(60).unwrap());
        for (x, y) in [(10.0, 7.0), (10.3, 7.6), (33.77, 2.12), (0.0, 0.5)] {
            let (mut a, mut b) = (vec![0u8; 160 * 120 * 4], vec![0u8; 160 * 120 * 4]);
            shape.draw(&mut Canvas { w: 160, h: 120, px: &mut a }, x, y, [255, 112, 0]);
            crab.draw(&mut Canvas { w: 160, h: 120, px: &mut b }, x, y, [255, 112, 0]);
            assert!(a == b, "at {x},{y}");
        }
    }

    #[test]
    fn static_is_the_sets_numbers_from_where_it_said() {
        let mut f = Feeder::new();
        f.draw(Moment::Snow(12345));
        let a = f.px.clone();
        f.draw(Moment::Snow(999));
        assert_ne!(a, f.px);
        f.draw(Moment::Snow(12345));
        assert_eq!(a, f.px, "the same numbers, the same static");
        // The set's first pixels are the feed's first pixels: the same numbers in the same order.
        let mut set = vec![0u8; 4 * 3 * 4];
        snow(&mut Canvas { w: 4, h: 3, px: &mut set }, 12345);
        assert_eq!(set[..], a[..set.len()]);
    }

    #[test]
    fn captain_midnights_message_fits_title_safe_and_his_faults_go_where_they_were() {
        let (card, bars) = (midnight_card(Says::Hbo), midnight_card(Says::Nothing));
        let at = |px: &[u8], x: usize, y: usize| -> [u8; 3] { px[(y * SCREEN_W + x) * 4..][..3].try_into().unwrap() };
        // The message is what's on the card that isn't the bars: its letters and their edge, all inside title safe.
        for y in 0..SCREEN_H {
            for x in 0..SCREEN_W {
                if at(&card, x, y) != at(&bars, x, y) {
                    assert!(WORDS.holds(Rect::new(x, y, 1, 1)), "{x},{y}");
                }
            }
        }
        // Each of its five lines is white letters edged in black, straight over the bars: between the lines, the bars as they
        // are, with nothing dimmed behind the words.
        for i in 0..MESSAGE.len() {
            let top = LINE_TOP + i * LINE_PITCH;
            let rows = top..top + 10 * DOT as usize;
            let seen = |c: [u8; 3]| rows.clone().any(|y| (WORDS.x..WORDS.right()).any(|x| at(&card, x, y) == c && at(&bars, x, y) != c));
            assert!(seen([255, 255, 255]) && seen([0, 0, 0]), "line {i}");
            for y in rows.end + EDGE + SHADOW..(top + LINE_PITCH - EDGE).min(SCREEN_H) {
                assert!((0..SCREEN_W).all(|x| at(&card, x, y) == at(&bars, x, y)), "between lines {i} and {}, row {y}", i + 1);
            }
        }
        // Every letter of it is one of the generator's.
        assert!(MESSAGE.concat().chars().all(|c| c == ' ' || CG.iter().any(|(l, _)| *l == c)));
        // And what he breaks in with, in every language: as many lines, in letters he has, and inside title safe at that.
        let longest = [Trouble::Disk { letter: 'W', free: 2 }, Trouble::Memory { full: 100 }, Trouble::Battery { left: 5 }, Trouble::heard("frozen WWWWWWWWWWWWWWWWWWW").unwrap()];
        for (language, trouble) in (0..crate::lang::LANGUAGES.len()).flat_map(|l| longest.map(|t| (l, t))) {
            let lines = trouble.message_as(false, |id| id.of(language));
            assert!(lines.len() <= MESSAGE.len() && lines.concat().chars().all(|c| c == ' ' || CG.iter().any(|(l, _)| *l == c)), "{lines:?}");
            let card = written(lines.clone());
            assert!((0..SCREEN_W * SCREEN_H).filter(|i| !WORDS.holds(Rect::new(i % SCREEN_W, i / SCREEN_W, 1, 1))).all(|i| card[i * 4..][..3] == bars[i * 4..][..3]), "{lines:?}");
        }
        assert!(CG.iter().all(|(_, rows)| rows.split(' ').count() == 10 && rows.split(' ').all(|r| r.len() == CG_W)));
        let mut f = Feeder::new();
        let m = |tape, from| Moment::Midnight { tape, from, rows: 48, wide: 64, says: Says::Hbo };
        f.draw(m(0, 7));
        let dirty = f.draw(m(16, 8)).unwrap().to_vec();
        // The band's rows (a set's row is ten of the feed's) and a slip or two: far from all of it.
        let rows: usize = dirty.iter().map(|r| r.h).sum();
        assert!((10..SCREEN_H / 2).contains(&rows), "{rows}");
        // The same moment, the same picture.
        let kept = f.px.clone();
        let mut g = Feeder::new();
        g.draw(m(0, 7));
        g.draw(m(16, 8));
        assert_eq!(kept, g.px);
    }

    /// Captain Midnight's card, for looking at, as raw RGB in `PMS_MIDNIGHT_PREVIEW` (a folder): the card as it's drawn (`card`,
    /// 640 by 480), with a set's faults over it (`feed`), and that through the signal as the card's player gets it (`raster`, 720
    /// by 480). Nothing without the folder.
    #[test]
    #[ignore = "writes pictures, for looking at"]
    fn midnight_previews() {
        let Some(dir) = std::env::var_os("PMS_MIDNIGHT_PREVIEW").map(std::path::PathBuf::from) else { return };
        let rgb = |px: &[u8]| px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]).collect::<Vec<u8>>();
        std::fs::write(dir.join("card.rgb"), rgb(&midnight_card(Says::Hbo))).unwrap();
        for (i, trouble) in crate::trouble::Trouble::samples().into_iter().enumerate() {
            std::fs::write(dir.join(format!("trouble-{i}.rgb")), rgb(&midnight_card(Says::About(trouble)))).unwrap();
        }
        let mut f = Feeder::new();
        f.draw(Moment::Midnight { tape: 2600, from: 12_345, rows: 48, wide: 64, says: Says::Hbo });
        std::fs::write(dir.join("feed.rgb"), rgb(f.pixels())).unwrap();
        let mut signal = crate::feed::signal::Signal::new();
        signal.encode(f.pixels(), &[Rect::new(0, 0, SCREEN_W, SCREEN_H)]);
        std::fs::write(dir.join("raster.rgb"), rgb(signal.raster())).unwrap();
    }
}
