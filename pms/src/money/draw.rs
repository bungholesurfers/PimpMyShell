//! P&D's drawing kit: a picture of our own, laid out as the TV's canvas is (BGRA, opaque) so that one goes to the other as it
//! stands; filled polygons; the TVs' letters plain, edged and in chrome; and little pictures that can be drawn bigger, for slams.
//! The studio's pictures, in 3D, are studio.rs's.
//!
//! The same calls draw the feed's letters (feed.rs), while it holds `fine_letters`: smooth, for its size, in Windows' own faces
//! as business news of the 2000s set its words (crate::feed::fonts), by what they're for (`Role`, held while they're drawn, or
//! by how big they are): a bold of its normal width for the ticker going by, to be read at its speed, and a condensed bold for
//! the top bar and the figures, their figures all as wide as each other, as prices want (Bahnschrift's, for the grotesques the
//! tickers had); Helvetica's bold for the lower thirds, the headline bar and what's said (Arial's); its black, heavier, for the
//! captions; and the black leaning, in chrome, for the titles, the slams and the stamps, as the shows' titles were. Where a face
//! isn't installed, the next stands in, and last P&D's own stroke letters (crate::feed::sans, cut square). Every size of them
//! measures what it draws (`width`), so whatever's laid out by it is laid out for the letters it gets.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use crate::feed::fonts::{CONDENSED, Cast, Cut, NORMAL};
use crate::feed::sans::Face;
use crate::tv::glyph;

pub(super) type Rgb = [u8; 3];

/// A picture, BGRA, opaque.
#[derive(Clone, Default)]
pub(super) struct Img {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Img {
    pub fn new(w: usize, h: usize) -> Img {
        Img { w, h, px: [0, 0, 0, 255].repeat(w * h) }
    }

    pub fn resize(&mut self, w: usize, h: usize) {
        if (self.w, self.h) != (w, h) {
            *self = Img::new(w, h);
        }
    }

    #[inline]
    pub fn set(&mut self, x: i32, y: i32, [r, g, b]: Rgb) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = (y as usize * self.w + x as usize) * 4;
            self.px[i..i + 3].copy_from_slice(&[b, g, r]);
        }
    }

    /// The color at a point, the nearest edge's for one outside.
    #[inline]
    pub fn get(&self, x: i32, y: i32) -> Rgb {
        if self.w == 0 || self.h == 0 {
            return [0; 3];
        }
        let (x, y) = (x.clamp(0, self.w as i32 - 1) as usize, y.clamp(0, self.h as i32 - 1) as usize);
        let i = (y * self.w + x) * 4;
        [self.px[i + 2], self.px[i + 1], self.px[i]]
    }

    /// `c` over what's there, `k` of it.
    #[inline]
    pub fn mix(&mut self, x: i32, y: i32, c: Rgb, k: f32) {
        if k >= 1.0 {
            return self.set(x, y, c);
        }
        if k > 0.0 {
            let was = self.get(x, y);
            self.set(x, y, mix(was, c, k));
        }
    }

    /// `c` added to what's there, `k` of it: light.
    #[inline]
    pub fn add(&mut self, x: i32, y: i32, c: Rgb, k: f32) {
        if k > 0.0 {
            let was = self.get(x, y);
            self.set(x, y, std::array::from_fn(|i| (f32::from(was[i]) + f32::from(c[i]) * k).min(255.0) as u8));
        }
    }

    pub fn fill(&mut self, c: Rgb) {
        let w = self.w as i32;
        let h = self.h as i32;
        self.rect(0, 0, w, h, c);
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, [r, g, b]: Rgb) {
        let (x0, y0) = (x.max(0) as usize, y.max(0) as usize);
        let (x1, y1) = ((x + w).clamp(0, self.w as i32) as usize, (y + h).clamp(0, self.h as i32) as usize);
        for row in y0..y1 {
            for at in (row * self.w + x0..row * self.w + x1).map(|i| i * 4) {
                self.px[at..at + 3].copy_from_slice(&[b, g, r]);
            }
        }
    }

    pub fn rect_mix(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb, k: f32) {
        for yy in y.max(0)..(y + h).min(self.h as i32) {
            for xx in x.max(0)..(x + w).min(self.w as i32) {
                self.mix(xx, yy, c, k);
            }
        }
    }

    /// A rectangle shaded from `top` to `bottom`.
    pub fn rect_v(&mut self, x: i32, y: i32, w: i32, h: i32, top: Rgb, bottom: Rgb) {
        for row in 0..h {
            self.rect(x, y + row, w, 1, mix(top, bottom, row as f32 / (h - 1).max(1) as f32));
        }
    }

    /// Every pixel toward `c` by `k`: a flash, a fade.
    pub fn wash(&mut self, c: Rgb, k: f32) {
        if k <= 0.0 {
            return;
        }
        let k = k.min(1.0);
        for p in self.px.as_chunks_mut::<4>().0 {
            for (v, t) in p[..3].iter_mut().zip([c[2], c[1], c[0]]) {
                *v = (f32::from(*v) + (f32::from(t) - f32::from(*v)) * k) as u8;
            }
        }
    }

    /// All of `from` drawn into the box at (`x`, `y`), `w` by `h`, as a scaler makes a picture smaller or bigger: each pixel
    /// from the four of `from` nearest where it falls. What's outside this picture isn't drawn.
    pub fn fit_from(&mut self, from: &Img, x: i32, y: i32, w: i32, h: i32) {
        if w <= 0 || h <= 0 || from.w == 0 || from.h == 0 {
            return;
        }
        let (kx, ky) = (from.w as f32 / w as f32, from.h as f32 / h as f32);
        for yy in y.max(0)..(y + h).min(self.h as i32) {
            let sy = ((yy - y) as f32 + 0.5) * ky - 0.5;
            let (y0, fy) = (sy.floor() as i32, sy - sy.floor());
            for xx in x.max(0)..(x + w).min(self.w as i32) {
                let sx = ((xx - x) as f32 + 0.5) * kx - 0.5;
                let (x0, fx) = (sx.floor() as i32, sx - sx.floor());
                let (a, b, c, d) = (from.get(x0, y0), from.get(x0 + 1, y0), from.get(x0, y0 + 1), from.get(x0 + 1, y0 + 1));
                let px = std::array::from_fn(|i| {
                    let top = f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * fx;
                    let bottom = f32::from(c[i]) + (f32::from(d[i]) - f32::from(c[i])) * fx;
                    (top + (bottom - top) * fy).round() as u8
                });
                self.set(xx, yy, px);
            }
        }
    }

    /// `from` drawn with its top left at (`x`, `y`), as it is, moved by (`dx`, `dy`) inside its own edges (stretched to fill):
    /// a picture in a box of its own, jolted in it.
    pub fn put_from(&mut self, from: &Img, x: i32, y: i32, (dx, dy): (i32, i32)) {
        for yy in 0..from.h as i32 {
            if y + yy < 0 || y + yy >= self.h as i32 {
                continue;
            }
            for xx in 0..from.w as i32 {
                let c = from.get(xx - dx, yy - dy);
                self.set(x + xx, y + yy, c);
            }
        }
    }

    /// Copies `from`, moved by (`dx`, `dy`), its edges stretched to fill: a shake.
    pub fn copy_moved(&mut self, from: &Img, dx: i32, dy: i32) {
        self.resize(from.w, from.h);
        if dx == 0 && dy == 0 {
            self.px.copy_from_slice(&from.px);
            return;
        }
        for y in 0..self.h as i32 {
            for x in 0..self.w as i32 {
                let c = from.get(x - dx, y - dy);
                self.set(x, y, c);
            }
        }
    }
}

pub(super) fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    let k = k.clamp(0.0, 1.0);
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * k) as u8)
}

// --- Letters -----------------------------------------------------------------------------------------------------------------

thread_local! {
    /// Whether the letters this thread draws are a feed's, smooth, rather than the TVs' dots.
    static FINE: Cell<bool> = const { Cell::new(false) };
    /// What the feed's letters drawn now are for, which picks their face.
    static ROLE: Cell<Role> = const { Cell::new(Role::BySize) };
    /// A feed's lettered sprites and beasts, as they were made, to be drawn again rather than made again each frame: by what
    /// they are (a word in chrome or in a color, its size, its colors; a beast, its size, its frame).
    static MADE: RefCell<HashMap<Made, Sprite>> = RefCell::new(HashMap::new());
}

/// What a kept sprite is: what kind (a word in chrome, a word in a color, a beast; and its letters' role, sixteen to a kind), its
/// words or its name, its size, and its colors (or its frame).
pub(super) type Made = (u8, String, i32, Rgb, Rgb);

/// How many sprites a feed keeps, at most: a loop of the show has a few dozen words and beasts.
const KEEPS: usize = 256;

/// A feed's sprite for `key`, made by `make` the first time, and kept.
pub(super) fn made(key: Made, make: impl FnOnce() -> Sprite) -> Sprite {
    if let Some(s) = MADE.with_borrow(|m| m.get(&key).cloned()) {
        return s;
    }
    let s = make();
    MADE.with_borrow_mut(|m| {
        if m.len() >= KEEPS {
            m.clear();
        }
        m.insert(key, s.clone());
    });
    s
}

/// The feed's stopped: what it kept goes.
pub(super) fn forget() {
    MADE.with_borrow_mut(HashMap::clear);
}

/// While it's held, the letters drawn on this thread are a feed's (`fine_letters`).
pub(super) struct Fine(bool);

impl Drop for Fine {
    fn drop(&mut self) {
        FINE.set(self.0);
    }
}

/// The letters drawn on this thread are a feed's until what this gives back is dropped.
pub(super) fn fine_letters() -> Fine {
    Fine(FINE.replace(true))
}

fn fine() -> bool {
    FINE.get()
}

/// Whether the letters (and the little pictures) drawn on this thread now are a feed's.
pub(super) fn fine_now() -> bool {
    fine()
}

/// The sizes of a dot from which a feed's letters are, unless they're drawn for something else, the captions' heavy face; and the
/// titles' leaning one.
const BIG: i32 = 8;
const SLAM: i32 = 16;

/// What a feed's letters are for, which picks their face (`face`): held while they're drawn (`role`), as the same calls draw
/// every one of them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Role {
    /// By how big they are: the package's below `BIG`, the captions' to `SLAM`, the titles' from it.
    BySize,
    /// The top bar, the bug's clock, the boards' and the cards' figures, the fine print: a condensed bold.
    Ticker,
    /// The ticker's entries going by: a bold of its normal width, to be read at the speed it goes by; on a set, the TVs' letters
    /// a dot wider (`wide_dots`).
    Tape,
    /// The lower thirds, the headline bar, LIVE?, the struck call and what's said over the picture: a bold grotesque.
    Words,
    /// The captions, big over the picture: the grotesque's black.
    Caption,
    /// The titles, slammed and stamped in chrome, and P&D's own name: the black, leaning.
    Title,
    /// The ads' (ads.rs), each in what a spot of the 2000s would have set it in: a bookish serif for money that wants trusting,
    /// a typewriter's for a computer, and the condensed shouting face of every late-night spot.
    Serif,
    Mono,
    Shout,
}

/// The feed's faces, by role: each with the cuts it may be set in, best first, every one in Windows 10 and 11.
static TICKER: Cast = Cast { role: "P&D's figures", cuts: &[Cut::new("Bahnschrift", 700, CONDENSED), Cut::new("Arial", 700, NORMAL)], track: 0.01 };
static TAPE: Cast = Cast { role: "P&D's ticker", cuts: &[Cut::new("Bahnschrift", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.02 };
static WORDS: Cast = Cast { role: "P&D's lower thirds", cuts: &[Cut::new("Arial", 700, NORMAL), Cut::new("Segoe UI", 700, NORMAL)], track: 0.0 };
static CAPTION: Cast = Cast { role: "P&D's captions", cuts: &[Cut::new("Arial", 900, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
static TITLE: Cast = Cast { role: "P&D's titles", cuts: &[Cut::new("Arial", 900, NORMAL), Cut::new("Impact", 400, CONDENSED)], track: 0.0 };
static SERIF: Cast = Cast { role: "P&D's ads, trusted", cuts: &[Cut::new("Times New Roman", 700, NORMAL), Cut::new("Georgia", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
static MONO: Cast = Cast { role: "P&D's ads, computed", cuts: &[Cut::new("Courier New", 700, NORMAL), Cut::new("Consolas", 700, NORMAL), Cut::new("Arial", 700, NORMAL)], track: 0.0 };
// Impact is listed as condensed: asked for at its normal width, Windows had Arial Black stand in for it.
static SHOUT: Cast = Cast { role: "P&D's ads, shouted", cuts: &[Cut::new("Impact", 400, CONDENSED), Cut::new("Arial", 900, NORMAL)], track: 0.02 };

/// While it's held, the feed's letters are drawn for `Role`.
pub(super) struct Held(Role);

impl Drop for Held {
    fn drop(&mut self) {
        ROLE.set(self.0);
    }
}

/// The feed's letters drawn on this thread are for `r` until what this gives back is dropped. On a set's, only the ticker's are
/// any different (`Role::Tape`).
pub(super) fn role(r: Role) -> Held {
    Held(ROLE.replace(r))
}

/// What the letters drawn now are for, at `d` pixels a dot.
fn role_at(d: i32) -> Role {
    match ROLE.get() {
        Role::BySize => match d {
            ..BIG => Role::Ticker,
            BIG..SLAM => Role::Caption,
            _ => Role::Title,
        },
        r => r,
    }
}

/// The face a feed's letters are drawn in at `d` pixels a dot, their capitals as tall as the TVs' letters are at that size (five
/// dots; the package's four fifths of that, with room round them in their bars, as a 2000s package's had), for what they're for:
/// Windows' face for it where it's installed, and P&D's stroke letters where it isn't (a condensed bold for the package, a heavy
/// face for the captions, the heavy face wider and leaning for the titles).
pub(super) fn face(d: i32) -> Face {
    let r = role_at(d);
    let cap = 5.0 * d.max(1) as f32 * if matches!(r, Role::Ticker | Role::Tape | Role::Words) { 0.8 } else { 1.0 };
    match r {
        Role::Ticker | Role::BySize => Face::new(cap, (cap * 0.18).max(1.5)).squared(0.82).tracked((cap * 0.12).max(1.0)).cast(&TICKER),
        Role::Tape => Face::new(cap, (cap * 0.2).max(1.5)).squared(1.0).tracked((cap * 0.16).max(1.0)).cast(&TAPE),
        Role::Words => Face::new(cap, (cap * 0.18).max(1.5)).squared(0.82).tracked((cap * 0.12).max(1.0)).cast(&WORDS),
        Role::Caption => Face::new(cap, cap * 0.21).squared(0.9).tracked(cap * 0.1).cast(&CAPTION),
        Role::Title => Face::new(cap, cap * 0.22).squared(1.0).tracked(cap * 0.08).leaning(0.12).cast(&TITLE),
        Role::Serif => Face::new(cap, cap * 0.2).squared(0.95).tracked(cap * 0.08).cast(&SERIF),
        Role::Mono => Face::new(cap, cap * 0.18).squared(0.9).tracked(cap * 0.14).cast(&MONO),
        Role::Shout => Face::new(cap, cap * 0.22).squared(0.78).tracked(cap * 0.06).cast(&SHOUT),
    }
}

/// How far down the five dots of a feed's letters at `d` pixels a dot their capitals' top is: they're in the middle of them.
fn sink(d: i32) -> i32 {
    ((5.0 * d.max(1) as f32 - face(d).cap) / 2.0).round() as i32
}

/// How far a feed's letters at `d` pixels a dot lean out past their width at the top, in pixels.
fn overhang(d: i32) -> i32 {
    face(d).overhang().ceil() as i32
}

/// The dots `text` lights, a dot each, from its top left: (column, row).
pub(super) fn dots(text: &str) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    for (i, ch) in text.chars().enumerate() {
        for (ry, row) in glyph(ch).iter().enumerate() {
            for rx in 0..3 {
                if row & (4 >> rx) != 0 {
                    out.push((i as i32 * 4 + rx, ry as i32));
                }
            }
        }
    }
    out
}

/// The dots `text` lights in the ticker's letters on a set (`Role::Tape`): the TVs' letters a dot wider, each one's middle
/// column twice, four dots across and one between, so that they're told apart going by. (Each from its top left.)
pub(super) fn wide_dots(text: &str) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    for (i, ch) in text.chars().enumerate() {
        for (ry, row) in glyph(ch).iter().enumerate() {
            for (rx, cols) in [(0, 0..1), (1, 1..3), (2, 3..4)] {
                if row & (4 >> rx) != 0 {
                    out.extend(cols.map(|cx| (i as i32 * 5 + cx, ry as i32)));
                }
            }
        }
    }
    out
}

/// Whether the letters drawn now on a set are the ticker's, a dot wider.
fn wide() -> bool {
    ROLE.get() == Role::Tape
}

/// Whether the letters drawn now are an ad's shouts (`Role::Shout`).
pub(super) fn shouting() -> bool {
    ROLE.get() == Role::Shout
}

/// How wide `text` is, at `d` pixels a dot.
pub(super) fn width(text: &str, d: i32) -> i32 {
    if fine() {
        return face(d).width(text) as i32;
    }
    if wide() {
        return (text.chars().count() as i32 * 5 - 1).max(0) * d.max(1);
    }
    crate::tv::text_width(text, d.max(1) as usize) as i32
}

/// How wide `text` is, at `d` pixels a dot, drawn for `r` on a feed.
pub(super) fn width_as(r: Role, text: &str, d: i32) -> i32 {
    let _r = role(r);
    width(text, d)
}

/// How wide `text` is in chrome (`chrome_text`), at `d` pixels a dot: a title's letters, on a feed.
pub(super) fn chrome_width(text: &str, d: i32) -> i32 {
    width_as(Role::Title, text, d)
}

/// How wide `text`'s sprite in chrome is (`Sprite::chrome`), at `d` pixels a dot: its letters, their edge and their lean.
pub(super) fn chrome_extent(text: &str, d: i32) -> i32 {
    let _title = role(Role::Title);
    width(text, d) + 2 * (d / 2).max(1) + if fine() { overhang(d) } else { 0 }
}

pub(super) fn text(img: &mut Img, text: &str, x: i32, y: i32, d: i32, c: Rgb) {
    if fine() {
        face(d).each(text, x, y + sink(d), |px, py, a| img.mix(px, py, c, a));
        return;
    }
    for (cx, cy) in if wide() { wide_dots(text) } else { dots(text) } {
        img.rect(x + cx * d, y + cy * d, d, d, c);
    }
}

/// `text` with a ring of `edge` round every dot, a pixel at a dot, two from three: it reads on anything.
pub(super) fn text_edged(img: &mut Img, text: &str, x: i32, y: i32, d: i32, c: Rgb, edge: Rgb) {
    let e = (d / 2).max(1);
    if fine() {
        let (f, y) = (face(d), y + sink(d));
        f.grown(e as f32).each(text, x, y, |px, py, a| img.mix(px, py, edge, a));
        f.each(text, x, y, |px, py, a| img.mix(px, py, c, a));
        return;
    }
    let lit = dots(text);
    for (cx, cy) in &lit {
        img.rect(x + cx * d - e, y + cy * d - e, d + 2 * e, d + 2 * e, edge);
    }
    for (cx, cy) in &lit {
        img.rect(x + cx * d, y + cy * d, d, d, c);
    }
}

/// Chrome over gold, top to bottom: white, steel, a dark band, gold.
pub(super) fn chrome(v: f32) -> Rgb {
    const STOPS: [(f32, Rgb); 6] = [(0.0, [255, 255, 255]), (0.35, [208, 214, 228]), (0.36, [150, 156, 178]), (0.55, [70, 74, 98]), (0.56, [255, 230, 128]), (1.0, [196, 136, 18])];
    let v = v.clamp(0.0, 1.0);
    let i = STOPS.iter().rposition(|(at, _)| *at <= v).unwrap_or(0).min(STOPS.len() - 2);
    let ((a, ca), (b, cb)) = (STOPS[i], STOPS[i + 1]);
    mix(ca, cb, (v - a) / (b - a))
}

/// `text` in chrome, edged.
pub(super) fn chrome_text(img: &mut Img, text: &str, x: i32, y: i32, d: i32, edge: Rgb) {
    Sprite::chrome(text, d, edge).draw(img, x - (d / 2).max(1), y - (d / 2).max(1));
}

/// A line through `text`, a pixel past it each side, as far as `k` of the way along: struck out.
pub(super) fn strike(img: &mut Img, text: &str, x: i32, y: i32, d: i32, c: Rgb, k: f32) {
    let long = ((width(text, d) + 2 * d) as f32 * k.clamp(0.0, 1.0)) as i32;
    img.rect(x - d, y + 2 * d, long, d, c);
}

// --- Little pictures ---------------------------------------------------------------------------------------------------------

/// A little picture with holes: a word, a bull. Its edges may be smooth: each pixel covers what's under it all, or some of it.
#[derive(Clone, Default)]
pub(super) struct Sprite {
    pub w: i32,
    pub h: i32,
    px: Vec<Option<Rgb>>,
    /// How much of what's under each pixel it covers, of 255.
    cover: Vec<u8>,
}

impl Sprite {
    pub fn new(w: i32, h: i32) -> Sprite {
        let n = (w.max(0) * h.max(0)) as usize;
        Sprite { w: w.max(0), h: h.max(0), px: vec![None; n], cover: vec![0; n] }
    }

    pub fn put(&mut self, x: i32, y: i32, c: Rgb) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            let i = (y * self.w + x) as usize;
            (self.px[i], self.cover[i]) = (Some(c), 255);
        }
    }

    /// `c` laid over what's at a pixel already, `k` of it (0 to 1): it covers what's under the sprite at least as much as it did.
    pub fn lay(&mut self, x: i32, y: i32, c: Rgb, k: f32) {
        if k <= 0.0 || x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let i = (y * self.w + x) as usize;
        let a = (k.min(1.0) * 255.0).round() as u8;
        match self.px[i] {
            Some(was) => (self.px[i], self.cover[i]) = (Some(mix(was, c, k)), self.cover[i].max(a)),
            None => (self.px[i], self.cover[i]) = (Some(c), a),
        }
    }

    /// `from` laid over this one with its top left at (`dx`, `dy`), smooth edges and all.
    pub fn over(&mut self, from: &Sprite, dx: i32, dy: i32) {
        for y in 0..from.h {
            for x in 0..from.w {
                if let Some((c, k)) = from.seen(x, y) {
                    self.lay(x + dx, y + dy, c, k);
                }
            }
        }
    }

    pub fn at(&self, x: i32, y: i32) -> Option<Rgb> {
        if x >= 0 && y >= 0 && x < self.w && y < self.h { self.px[(y * self.w + x) as usize] } else { None }
    }

    /// The color at a pixel and how much it covers (0 to 1), if anything's there.
    pub(super) fn seen(&self, x: i32, y: i32) -> Option<(Rgb, f32)> {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            let i = (y * self.w + x) as usize;
            self.px[i].map(|c| (c, f32::from(self.cover[i]) / 255.0))
        } else {
            None
        }
    }

    /// `text` at `d` pixels a dot in chrome, with a ring of `edge` round it: its letters start `d / 2` in. A title's, on a feed.
    pub fn chrome(text: &str, d: i32, edge: Rgb) -> Sprite {
        let _title = role(Role::Title);
        let make = || Sprite::lettered(text, d, edge, |_, y| chrome((y as f32 + 0.5) / (5 * d) as f32));
        if fine() { made((32 + role_at(d) as u8, text.to_string(), d, [0; 3], edge), make) } else { make() }
    }

    /// `text` at `d` pixels a dot in `c`, edged.
    pub fn plain(text: &str, d: i32, c: Rgb, edge: Rgb) -> Sprite {
        let make = || Sprite::lettered(text, d, edge, |_, _| c);
        if fine() { made((16 + role_at(d) as u8, text.to_string(), d, c, edge), make) } else { make() }
    }

    fn lettered(text: &str, d: i32, edge: Rgb, color: impl Fn(i32, i32) -> Rgb) -> Sprite {
        let d = d.max(1);
        let e = (d / 2).max(1);
        if fine() {
            // Room under it for what goes below the baseline in a Windows face, past the edge: a Q's tail, a comma's. Its letters'
            // pictures aren't kept: the sprite is (`made`).
            return crate::feed::fonts::passing(|| {
                let (f, top) = (face(d), e + sink(d));
                let below = (f.grown(e as f32).below(text) - e - sink(d)).max(0);
                let mut s = Sprite::new(width(text, d) + 2 * e + overhang(d), 5 * d + 2 * e + below);
                f.grown(e as f32).each(text, e, top, |x, y, a| s.lay(x, y, edge, a));
                f.each(text, e, top, |x, y, a| s.lay(x, y, color(x - e, y - e), a));
                s
            });
        }
        let mut s = Sprite::new(width(text, d) + 2 * e, 5 * d + 2 * e);
        let lit = dots(text);
        for (cx, cy) in &lit {
            for y in 0..d + 2 * e {
                for x in 0..d + 2 * e {
                    s.put(cx * d + x, cy * d + y, edge);
                }
            }
        }
        for (cx, cy) in &lit {
            for y in 0..d {
                for x in 0..d {
                    s.put(e + cx * d + x, e + cy * d + y, color(cx * d + x, cy * d + y));
                }
            }
        }
        s
    }

    /// Pixel art, a string a row, a letter a color from `palette` ('.' and anything not in it a hole), at `d` pixels a dot.
    pub fn art(rows: &[&str], palette: &[(u8, Rgb)], d: i32) -> Sprite {
        let d = d.max(1);
        let wide = rows.iter().map(|r| r.len()).max().unwrap_or(0) as i32;
        let mut s = Sprite::new(wide * d, rows.len() as i32 * d);
        for (y, row) in rows.iter().enumerate() {
            for (x, b) in row.bytes().enumerate() {
                if let Some((_, c)) = palette.iter().find(|(k, _)| *k == b) {
                    for dy in 0..d {
                        for dx in 0..d {
                            s.put(x as i32 * d + dx, y as i32 * d + dy, *c);
                        }
                    }
                }
            }
        }
        s
    }

    /// Drawn with its top left at (`x`, `y`).
    pub fn draw(&self, img: &mut Img, x: i32, y: i32) {
        for sy in 0..self.h {
            for sx in 0..self.w {
                if let Some((c, k)) = self.seen(sx, sy) {
                    img.mix(x + sx, y + sy, c, k);
                }
            }
        }
    }

    /// Drawn the other way round, left for right.
    pub fn draw_flipped(&self, img: &mut Img, x: i32, y: i32) {
        for sy in 0..self.h {
            for sx in 0..self.w {
                if let Some((c, k)) = self.seen(sx, sy) {
                    img.mix(x + self.w - 1 - sx, y + sy, c, k);
                }
            }
        }
    }

    /// Drawn `k` times its size, its middle at (`cx`, `cy`): each pixel of the screen takes the dot under its middle.
    pub fn draw_scaled(&self, img: &mut Img, cx: i32, cy: i32, k: f32) {
        if (k - 1.0).abs() < 0.01 {
            return self.draw(img, cx - self.w / 2, cy - self.h / 2);
        }
        let (w, h) = (self.w as f32 * k, self.h as f32 * k);
        let (x0, y0) = ((cx as f32 - w / 2.0).floor() as i32, (cy as f32 - h / 2.0).floor() as i32);
        for y in y0..y0 + h.ceil() as i32 + 1 {
            for x in x0..x0 + w.ceil() as i32 + 1 {
                let (sx, sy) = (((x as f32 + 0.5 - (cx as f32 - w / 2.0)) / k).floor() as i32, ((y as f32 + 0.5 - (cy as f32 - h / 2.0)) / k).floor() as i32);
                if let Some((c, a)) = self.seen(sx, sy) {
                    img.mix(x, y, c, a);
                }
            }
        }
    }

    /// The same over a soft shadow of itself, `off` pixels down and right, blurred `blur` pixels each way (a box, across and
    /// then down), in `c`, `k` of it where it's darkest: a drop shadow, within the sprite's own bounds.
    pub fn shadowed(&self, off: i32, blur: i32, c: Rgb, k: f32) -> Sprite {
        let (w, h, r) = (self.w, self.h, blur.max(0));
        let n = (2 * r + 1) as f32;
        let cover = |x: i32, y: i32| self.seen(x - off, y - off).map_or(0.0, |(_, a)| a);
        let across: Vec<f32> = (0..h).flat_map(|y| (0..w).map(move |x| (y, x))).map(|(y, x)| (-r..=r).map(|d| cover(x + d, y)).sum::<f32>() / n).collect();
        let mut out = Sprite::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let a = (-r..=r).filter(|d| (0..h).contains(&(y + d))).map(|d| across[((y + d) * w + x) as usize]).sum::<f32>() / n;
                out.lay(x, y, c, a * k);
            }
        }
        out.over(self, 0, 0);
        out
    }

    /// Where it's drawn, as a mask: for the glint over it.
    pub fn covers(&self, x: i32, y: i32) -> bool {
        self.seen(x, y).is_some_and(|(_, k)| k >= 0.5)
    }
}

// --- Shapes -------------------------------------------------------------------------------------------------------------------

/// How much of the pixel at (`x`, `y`) a polygon covers, its corners in pixels, from four looks inside it (even-odd).
fn covered(pts: &[(f32, f32)], x: i32, y: i32) -> f32 {
    let mut n = 0;
    for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
        let (px, py) = (x as f32 + ox, y as f32 + oy);
        let mut inside = false;
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            if (a.1 > py) != (b.1 > py) && px < (b.0 - a.0) * (py - a.1) / (b.1 - a.1) + a.0 {
                inside = !inside;
            }
        }
        n += i32::from(inside);
    }
    n as f32 / 4.0
}

/// A polygon laid on a sprite, smooth at its edges.
pub(super) fn poly_sprite(s: &mut Sprite, pts: &[(f32, f32)], c: Rgb) {
    if pts.len() < 3 {
        return;
    }
    let (x0, x1) = pts.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.0), b.max(p.0)));
    let (y0, y1) = pts.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
    for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(s.h) {
        for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(s.w) {
            s.lay(x, y, c, covered(pts, x, y));
        }
    }
}

/// An ellipse laid on a sprite round (`cx`, `cy`), `rx` across and `ry` down from its middle, smooth at its edge; `k` of it.
pub(super) fn ellipse_sprite(s: &mut Sprite, (cx, cy): (f32, f32), (rx, ry): (f32, f32), c: Rgb, k: f32) {
    let (rx, ry) = (rx.max(0.5), ry.max(0.5));
    for y in ((cy - ry).floor() as i32).max(0)..((cy + ry).ceil() as i32 + 1).min(s.h) {
        for x in ((cx - rx).floor() as i32).max(0)..((cx + rx).ceil() as i32 + 1).min(s.w) {
            let mut n = 0;
            for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let (dx, dy) = ((x as f32 + ox - cx) / rx, (y as f32 + oy - cy) / ry);
                n += i32::from(dx * dx + dy * dy < 1.0);
            }
            s.lay(x, y, c, k * n as f32 / 4.0);
        }
    }
}

/// A stroke laid on a sprite from `a` to `b`, `r` each side, round at its ends, smooth at its edges.
pub(super) fn line_sprite(s: &mut Sprite, a: (f32, f32), b: (f32, f32), r: f32, c: Rgb) {
    let (x0, x1) = (a.0.min(b.0) - r, a.0.max(b.0) + r);
    let (y0, y1) = (a.1.min(b.1) - r, a.1.max(b.1) + r);
    let (bx, by) = (b.0 - a.0, b.1 - a.1);
    let long = (bx * bx + by * by).max(1e-6);
    for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32 + 1).min(s.h) {
        for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32 + 1).min(s.w) {
            let mut n = 0;
            for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let (px, py) = (x as f32 + ox - a.0, y as f32 + oy - a.1);
                let t = ((px * bx + py * by) / long).clamp(0.0, 1.0);
                let (dx, dy) = (px - bx * t, py - by * t);
                n += i32::from(dx * dx + dy * dy < r * r);
            }
            s.lay(x, y, c, n as f32 / 4.0);
        }
    }
}

/// A polygon filled, its corners in pixels: on a set, each pixel whose middle is inside (`poly`), its dots crisp; on a feed,
/// smooth at its edges, each pixel as much as it covers, from four rows of looks a pixel and across them as far as each goes.
pub(super) fn fill(img: &mut Img, pts: &[(f32, f32)], c: Rgb) {
    if !fine() {
        return poly(img, pts, c);
    }
    if pts.len() < 3 || img.w == 0 || img.h == 0 {
        return;
    }
    let (lo, hi) = pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
    let (left, right) = pts.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.0), b.max(p.0)));
    let (x0, x1) = ((left.floor() as i32).max(0), (right.ceil() as i32 + 1).min(img.w as i32));
    if x1 <= x0 {
        return;
    }
    let mut cover = vec![0f32; (x1 - x0) as usize];
    let mut xs: Vec<f32> = Vec::with_capacity(8);
    for y in (lo.floor() as i32).max(0)..(hi.ceil() as i32 + 1).min(img.h as i32) {
        cover.iter_mut().for_each(|v| *v = 0.0);
        for s in 0..4 {
            let sy = y as f32 + 0.125 + s as f32 * 0.25;
            xs.clear();
            for i in 0..pts.len() {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                if (a.1 <= sy) != (b.1 <= sy) {
                    xs.push(a.0 + (sy - a.1) / (b.1 - a.1) * (b.0 - a.0));
                }
            }
            xs.sort_by(f32::total_cmp);
            for pair in xs.as_chunks::<2>().0 {
                let (a, b) = (pair[0].max(x0 as f32), pair[1].min(x1 as f32));
                if b <= a {
                    continue;
                }
                let (ia, ib) = (a.floor() as i32, b.floor() as i32);
                if ia == ib {
                    cover[(ia - x0) as usize] += (b - a) * 0.25;
                    continue;
                }
                cover[(ia - x0) as usize] += (ia as f32 + 1.0 - a) * 0.25;
                for x in ia + 1..ib {
                    cover[(x - x0) as usize] += 0.25;
                }
                if ib < x1 {
                    cover[(ib - x0) as usize] += (b - ib as f32) * 0.25;
                }
            }
        }
        for (i, k) in cover.iter().enumerate() {
            if *k > 0.0 {
                img.mix(x0 + i as i32, y, c, k.min(1.0));
            }
        }
    }
}

/// An ellipse filled round (`cx`, `cy`), `rx` across and `ry` down from its middle: as `fill` fills.
pub(super) fn oval(img: &mut Img, cx: f32, cy: f32, rx: f32, ry: f32, c: Rgb) {
    let n = ((rx.max(ry) * 0.8) as usize).clamp(12, 64);
    let pts: Vec<(f32, f32)> = (0..n).map(|i| i as f32 / n as f32 * std::f32::consts::TAU).map(|a| (cx + rx * a.cos(), cy + ry * a.sin())).collect();
    fill(img, &pts, c);
}

/// A polygon filled, its corners in pixels: each pixel whose middle is inside, by the even-odd rule.
pub(super) fn poly(img: &mut Img, pts: &[(f32, f32)], c: Rgb) {
    if pts.len() < 3 || img.w == 0 || img.h == 0 {
        return;
    }
    let (lo, hi) = pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
    let first = (lo - 0.5).ceil().max(0.0) as i32;
    let last = ((hi - 0.5).ceil() as i32 - 1).min(img.h as i32 - 1);
    let mut xs: Vec<f32> = Vec::with_capacity(8);
    for y in first..=last {
        let sy = y as f32 + 0.5;
        xs.clear();
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            if (a.1 <= sy) != (b.1 <= sy) {
                xs.push(a.0 + (sy - a.1) / (b.1 - a.1) * (b.0 - a.0));
            }
        }
        xs.sort_by(f32::total_cmp);
        for pair in xs.as_chunks::<2>().0 {
            let x0 = (pair[0] - 0.5).ceil().max(0.0) as i32;
            let x1 = ((pair[1] - 0.5).ceil() as i32).min(img.w as i32);
            if x1 > x0 {
                img.rect(x0, y, x1 - x0, 1, c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_polygon_fills_what_it_covers_and_no_more() {
        let mut img = Img::new(10, 10);
        poly(&mut img, &[(2.0, 2.0), (6.0, 2.0), (6.0, 5.0), (2.0, 5.0)], [255, 0, 0]);
        let red = (0..100).filter(|i| img.get(i % 10, i / 10) == [255, 0, 0]).count();
        assert_eq!(red, 12, "four by three");
        assert_eq!(img.get(2, 2), [255, 0, 0]);
        assert_eq!(img.get(6, 2), [0, 0, 0]);
        // Off the picture, it draws nothing and doesn't fall over.
        poly(&mut img, &[(-20.0, -20.0), (-10.0, -20.0), (-15.0, -5.0)], [0, 255, 0]);
        poly(&mut Img::new(0, 0), &[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)], [0, 255, 0]);
    }

    #[test]
    fn a_sprite_grows_about_its_middle() {
        let s = Sprite::plain("I", 1, [255, 255, 255], [0, 0, 0]);
        let mut img = Img::new(20, 20);
        s.draw_scaled(&mut img, 10, 10, 2.0);
        assert_eq!(img.get(10, 10), [255, 255, 255]);
        assert_eq!(img.get(1, 1), [0, 0, 0]);
        assert!(chrome(0.0)[0] > chrome(0.5)[0]);
    }
}
