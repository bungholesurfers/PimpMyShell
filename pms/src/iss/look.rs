//! Number One's picture, and the channel's graphics over it. The picture's the skater's (skate/): an astronaut on a skateboard in
//! a skate park on the Moon, in 3D, Earth in his sky, and his HUD, which has the urine tank on it, its number big and a sight glass
//! under it filled to the level. What a picture's drawn from is here (`Scene`), and `draw` puts the two together. Until the
//! skater, the picture was drawn here too: an astronaut in pixel art beside the flag he'd planted, the flag the tank, after a
//! 64-by-48 pixel-art design; the graphics are still laid out in its units (`Paint`).
//!
//! Drawn at the screen's own size, as the TVs ask: each of the mock's units is as many pixels as fit, so a bigger taskbar gets
//! more detail, not bigger pixels. The letters and the bug are in whole pixels: one a dot below twice the mock's size, two from
//! there. On its feed, the Media Pimper's card, its letters are smooth, its graphics package at the feed's own size and polished
//! (fine.rs, glow.rs), and its bug PTV's logo itself, in the bottom right (badge.rs).
//!
//! The channel's own graphics, as a TV show has (ambient.rs says when; `overlay` draws them): a box saying how live it is, a
//! lower third on a band over the ground, a video's credit in the bottom left, a bar saying what's wrong (`notice`: SEE SETTINGS);
//! and on the Media Pimper's card, where there's room for it, a bottom line of the station's other readings (`bottom_line`). With
//! the signal just lost, the technical difficulties slide is the whole picture (`slide`). The card ahead of a show (`slate`: RATED
//! P), WE'LL BE RIGHT BACK's words (`right_back`) and the tape's tracking (`tracking`) are drawn here too. And the bug, PTV's logo
//! in the bottom left, as a channel's sits over what it shows, which has a life of its own: its moves now and then (`Move`), what
//! it does with the channel (`Bug`: filling as the tank goes up, its legs crossed when the tank's nearly full, glinting as the ISS
//! goes over, grey with the signal lost, down the drain with a flush, dropping back in after a bump), and calling UP NEXT, which
//! it then sits in the tab of (`call`).

use crate::tv::{Canvas, glyph};

/// The mock's size, which the graphics are laid out in.
pub(super) const W: f32 = 64.0;
pub(super) const H: f32 = 48.0;
/// How many letters a line of the pixel font holds at one dot, across the mock: what every caption keeps to (`fits`, for tests).
#[cfg(test)]
pub(crate) const LINE: usize = 16;

type Rgb = [u8; 3];
const SPACE: Rgb = [6, 8, 20];
/// The bug's own: the dust its hop kicks up, the glint behind its shine, and its pee.
const DUST: Rgb = [186, 186, 194];
const GLINT: Rgb = [255, 238, 190];
pub(crate) const PEE: Rgb = [246, 210, 46];
const PEE_DARK: Rgb = [196, 150, 18];
pub(super) const WHITE: Rgb = [255, 255, 255];
const BLACK: Rgb = [0, 0, 0];
const GREY: Rgb = [64, 66, 76];
const GREY_LIGHT: Rgb = [150, 152, 162];
const AMBER: Rgb = [255, 120, 40];
/// The channel's graphics: the red of the tv in PTV's logo, a band's black, the grey of a tape.
const RED: Rgb = [200, 32, 42];
const TAPE: Rgb = [92, 94, 108];
const LOST_BOX: Rgb = [150, 92, 24];
/// The drinking water in its glass, on the bottom line ("tomorrow's coffee").
const WATER: Rgb = [72, 150, 232];
/// The technical difficulties slide's plunger: its handle, of wood, and its cup.
const WOOD: Rgb = [150, 100, 60];
const PLUNGER: Rgb = [220, 36, 48];

/// Where the graphics hang, in the mock's units, from where its flag was: the box over the sky from its left edge down to its
/// top (`FX`, `FY`), WE'LL BE RIGHT BACK from its top, and the notice's bar under its foot (`FY + FH`). The skater's HUD is under
/// the box, where the flag's number was read (skate/hud.rs).
pub(super) const FX: f32 = 2.0;
pub(super) const FY: f32 = 6.0;
pub(super) const FH: f32 = 26.0;

/// PTV's bug: a P and a little tv.
const BUG: [&str; 6] = ["XXX.......", "X.X.......", "XXX.X.....", "X..XXX.X.X", "X...X..X.X", "X...XX..X."];

/// What the tank that's shown holds: the HUD's sight glass is filled in its color.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Fill {
    #[default]
    Urine,
    Waste,
    Water,
}

/// How the mystery ship's visit goes, a step at a time, in ms: in from the right, a step a quarter of a second as the ISS goes
/// over (steps 0 to 5); its beam on over the flag (6); the sample rising up it (7 to 9); the beam off (10); out to the left (11 to
/// 16, the last off the picture); and gone (17), its caption up a moment more. About 18 pictures. The skater's park draws it
/// (skate/'s `ship`).
pub(crate) const UFO_STEPS: [i64; 18] = [250, 250, 250, 250, 250, 250, 400, 250, 250, 250, 250, 250, 250, 250, 250, 250, 250, 700];
/// From this step on its caption's up: SAMPLE TAKEN.
pub(crate) const UFO_TAKEN: u8 = 10;

/// How live it is, as the box over the sky says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    /// A fresh reading: red, with a dot that blinks while something's moving anyway.
    Live,
    /// The last reading's a while old.
    Delay,
    /// The station's out of sight of the ground.
    Lost,
}

/// The box over the sky, top left: LIVE, TAPE DELAY or LOS.
#[derive(Clone, PartialEq, Debug)]
pub struct OnAir {
    pub words: String,
    pub tone: Tone,
    pub dot: bool,
}

/// A lower third: a line on a band over the ground, and, if it has one, a red tab over it saying what it is; with the bug in
/// that tab before what it says, or not. UP NEXT has it there, "Ptv UP NEXT", as MTV kept its bug by its snipes.
#[derive(Clone, PartialEq, Debug)]
pub struct Card {
    pub kicker: Option<String>,
    pub line: String,
    pub bug: bool,
}

/// One of the bug's moves, now and then (ambient.rs deals them, one in each round of beats): a few frames, each as long as
/// `lengths` says, and then it's at rest again. After what TV stations have done with their bugs over the years.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    /// A glint runs down it, left to right, as down a local station's chrome bug.
    Shine,
    /// It turns over like a score bug, its other side the tank's level in pee, holds, and turns back.
    Flip,
    /// Its P fills with pee to the tank's level and the tv's signed red, as the logo is: the bugs that go full color for live.
    Fill,
    /// A sixth of a g's hop: crouch, up, hang, down, and a puff of dust either side.
    Hop,
    /// The tv drifts up off the P and settles back, the v a beat behind the t.
    Float,
    /// It tries skins on: chrome, gold, leopard, a rainbow.
    Skins,
    /// Its P drips.
    Drip,
    /// The tank's nearly full, and so's the bug: legs crossed, it jiggles, turns, walks off the picture, leaves the corner empty
    /// a while, and walks back in, relieved.
    WalkOff,
    /// Late at night, the metal show's hours: its P nods.
    Headbang,
    /// PTV and WORM, partners (the space agency's worm, skate/flag.rs's): it slides over for the worm, a plus pops in and its
    /// letters drop in one by one; the plus turns into a heart, which beats while the letters wiggle as a worm crawls and little
    /// hearts float up; then the letters hop off, the heart goes and it slides home with a glint. A quarter of a minute (`love`).
    Worm,
}

/// What the partnership (`Move::Worm`) is doing at one of its frames, and which of that part's frames: sliding over; the plus
/// popping in; the worm's letters dropping in, three frames each (above, landing in a puff, at rest); held; the plus turning into
/// a heart; the heart beating, the letters wiggling; the letters hopping off, two frames each, the last first; the heart
/// shrinking; sliding home; a glint.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Love {
    Slide(u8),
    Plus(u8),
    Letters(u8),
    Hold,
    Heart(u8),
    Beat(u8),
    Bye(u8),
    Shrink(u8),
    Back(u8),
    Glint,
}

/// The partnership's parts, in turn: how many frames each, and how long each of them is, in ms.
const LOVE: [(u8, i64); 10] = [(4, 90), (3, 100), (12, 90), (1, 700), (4, 120), (52, 200), (8, 90), (2, 120), (4, 90), (1, 300)];

/// Which part of the partnership its frame `f` is.
pub(crate) fn love(f: u8) -> Love {
    let mut f = f;
    for (i, (n, _)) in LOVE.iter().enumerate() {
        if f < *n {
            return match i {
                0 => Love::Slide(f),
                1 => Love::Plus(f),
                2 => Love::Letters(f),
                3 => Love::Hold,
                4 => Love::Heart(f),
                5 => Love::Beat(f),
                6 => Love::Bye(f),
                7 => Love::Shrink(f),
                8 => Love::Back(f),
                _ => Love::Glint,
            };
        }
        f -= n;
    }
    Love::Glint
}

/// How many rows of the P the tank's `level` fills, of its six: one at least.
pub(crate) fn fill_rows(level: f32) -> u8 {
    (level / 100.0 * 6.0).round().clamp(1.0, 6.0) as u8
}

impl Move {
    /// How long each of its frames is, in ms, with the tank `level` full.
    pub(crate) fn lengths(self, level: f32) -> Vec<i64> {
        match self {
            Move::Shine => vec![80; 7],
            Move::Flip => vec![100, 100, 100, 2000, 100, 100, 100],
            Move::Fill => [vec![100; usize::from(fill_rows(level)) + 1], vec![1200]].concat(),
            Move::Hop => vec![90, 90, 90, 180, 90, 90, 120],
            Move::Float => vec![150, 150, 600, 150, 150],
            Move::Skins => vec![150; 4],
            Move::Drip => vec![500, 400],
            // The jiggle, the turn, eight steps off; the corner empty; eight steps back; the glint.
            Move::WalkOff => [vec![120; 12], vec![WALKED_MS], vec![120; 8], vec![160]].concat(),
            Move::Headbang => vec![120; 4],
            Move::Worm => LOVE.iter().flat_map(|(n, ms)| std::iter::repeat_n(*ms, usize::from(*n))).collect(),
        }
    }
}

/// How long the corner's empty while the bug's walked off.
const WALKED_MS: i64 = 3_000;

/// What the bug's doing other than sitting in its corner: one of its moves, and what it does with the channel. What it does with
/// the channel costs nothing, as a frame of it is only ever in a picture that's being sent anyway (a new value's, a flush's, the
/// pass's); its moves and its coming back after a bump are the pictures it pays for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Bug {
    /// One of its moves, and which of its frames.
    pub mv: Option<(Move, u8)>,
    /// The tank's just gone up, and the P's filled this many rows with it.
    pub rise: Option<u8>,
    /// Down the drain with a flush, this far (`flushing`'s frames).
    pub flush: Option<u8>,
    /// Back after a bump, frame 0 to 2: dropping into its corner from above, or up out of the drain after a toilet (true).
    pub back: Option<(u8, bool)>,
    /// A look for the day.
    pub season: Option<Season>,
}

/// The bug dressed for the day.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Season {
    /// December, to Boxing Day: Santa's hat.
    Santa,
    /// Halloween: its P a jack-o'-lantern.
    Pumpkin,
}

/// How long the bug takes to come back after a bump, in ms: a frame from above, one falling, the splat.
pub(crate) const BACK_MS: [i64; 3] = [100, 200, 320];

/// Which of the bug's frames down the drain it's on, `ms` into a flush: sinking a row every 100 ms; gone, the drain
/// turning where it was, a step every 133 ms; back up two rows at a time; and a splash.
pub(crate) fn flushing(ms: i64) -> u8 {
    match ms.max(0) {
        ms @ 0..600 => (ms / 100) as u8,
        ms @ 600..2400 => 6 + ((ms - 600) / 133 % 4) as u8,
        2400..2500 => 10,
        2500..2600 => 11,
        2600..2800 => 12,
        _ => 13,
    }
}

/// Words that go with the picture whenever it's drawn, and are never a reason to draw it: equal whatever they say.
/// The line under the number while the signal's lost (how long it's been gone, a gag), which would otherwise be a picture every
/// few seconds for as long as it's lost.
#[derive(Clone, Debug, Default)]
pub struct Aside(pub Option<String>);

impl PartialEq for Aside {
    fn eq(&self, _: &Aside) -> bool {
        true
    }
}

/// Everything the picture shows: what it's drawn from, and what tells one picture from another.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Scene {
    /// How full, 0 to 100.
    pub level: f32,
    pub fill: Fill,
    /// The tank's number, big in the HUD, and the small line under its sight glass.
    pub words: String,
    pub small: Option<String>,
    /// The signal's lost: the picture's grey, and he's off his board trying for reception.
    pub lost: bool,
    /// The urine processor's distilling it: now and then he has a mug of it.
    pub bubbles: bool,
    /// Nearly full: the sight glass amber, and his wacky moves twice as often.
    pub full: bool,
    /// A bar over the moon saying this: SEE SETTINGS.
    pub bar: Option<&'static str>,
    /// The bug's legs crossed: the tank's 80% or more.
    pub crossed: bool,
    /// The ISS going over: how far across, in `PASS_STEPS`.
    pub pass: Option<u8>,
    /// A drop on its way into the sight glass, how far (0 to 4; 5, it's in), as the level's just gone up.
    pub drop: Option<u8>,
    /// What the bug's doing.
    pub bug: Bug,
    pub onair: Option<OnAir>,
    pub lower: Option<Card>,
    /// The bug calling UP NEXT (the card in `lower`): which frame of it, till it's the card itself.
    pub call: Option<u8>,
    /// A video's credit, in the bottom left, a line each.
    pub credit: Option<Vec<String>>,
    /// Under the number when there's nothing `small` (the signal's lost), as of the picture.
    pub aside: Aside,
    /// The mystery ship, visiting: which of `UFO_STEPS`.
    pub ufo: Option<u8>,
    /// The signal's just gone: the whole picture's the technical difficulties slide, with these lines on its plate.
    pub slide: Option<[String; 2]>,
    /// The signal's gone, after the slide: the whole picture's the stand-by card (standby.rs), its title's two lines and the
    /// words under them.
    pub stand_by: Option<[String; 3]>,
    /// The park's still being made ready (skate/making.rs): the whole picture's how that's getting on.
    pub making: Option<Making>,
    /// The park's light's being worked out (skate/gi.rs), for its meter: how far, in hundredths, and at what.
    pub working: Option<(u8, super::skate::gi::At, super::skate::gi::Device)>,
    /// Which way the tank last went, by the number, as a ticker has it.
    pub trend: Option<Trend>,
    /// The station's other readings, for the bottom line where there's room for it.
    pub stats: Stats,
    /// The skater's part of it (skate/): his moment, and what's happened that he answers.
    pub skate: super::skate::Moment,
    /// Coming back from what PTV played: which step of PTV's bands pushing it in over that's last picture (mograph.rs), which
    /// whoever has that picture lays over this one's.
    pub wipe: Option<u8>,
}

impl Scene {
    /// Whether this is `other`'s picture on a set: the same but for what only the Media Pimper's card has room for (the bottom
    /// line, `stats`), which is never a reason for a set to send one.
    pub(crate) fn same_on_a_set(&self, other: &Scene) -> bool {
        self == other || Scene { stats: other.stats.clone(), ..self.clone() } == *other
    }

    /// The same with its captions taken off, as a break begins: the lower third or UP NEXT (what's next is on), a video's credit, and
    /// what they had lit on the card's bottom line.
    pub(crate) fn uncaptioned(&self) -> Scene {
        Scene { lower: None, call: None, credit: None, stats: Stats { spot: None, ..self.stats.clone() }, ..self.clone() }
    }
}

/// The park being made ready: how much of it is, in hundredths, and the time, in `MAKING_MS` steps, for what moves meanwhile.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Making {
    pub done: u8,
    pub step: i64,
}
pub(super) const MAKING_MS: i64 = 33;

/// Up or down, as a ticker's arrows say it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trend {
    Up,
    Down,
}

/// How long ago, or for how long, as PTV's graphics say it: in minutes, or past an hour and a half, in hours.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Span {
    Minutes(i64),
    Hours(i64),
}

impl Span {
    /// `seconds`, as the graphics round them.
    pub(crate) fn of(seconds: i64) -> Span {
        let minutes = (seconds.max(0) + 30) / 60;
        if minutes < 90 { Span::Minutes(minutes.max(1)) } else { Span::Hours((minutes + 30) / 60) }
    }

    /// In words: 40M, 5H.
    pub(crate) fn said(self) -> String {
        self.said_in(crate::lang::current())
    }

    /// In words, in `language`.
    pub(crate) fn said_in(self, language: usize) -> String {
        use crate::lang::ptv as t;
        match self {
            Span::Minutes(n) => crate::lang::fill(t::MINUTES.of(language), &[("n", &n)]),
            Span::Hours(n) => crate::lang::fill(t::HOURS.of(language), &[("n", &n)]),
        }
    }
}

/// One of the bottom line's readings: the signal's with the time of day, at its right end.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stat {
    Waste,
    Drink,
    Processor,
    Flush,
    /// Not the station's own: how many of its tank's miles are down to whoever's watching (shop/).
    Miles,
    Signal,
}

/// The last flush, as the bottom line says it: just now, or how long ago; or, while the tank drains, when it'll be empty (a minute
/// of the day).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flush {
    Now,
    Ago(Span),
    Empty(i64),
}

/// The station's readings but the urine tank, as the bottom line has them: each that's known, as it's said (whole percents, how
/// long, a minute of the day), and which one a lower third's saying just now, lit. Only the Media Pimper's card has room for the
/// line; on a set, its lower thirds say them a card at a time.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Stats {
    pub waste: Option<i64>,
    pub drink: Option<i64>,
    /// The urine processor's state (tlcp's numbers) and for how long, if it's one PTV has a word for.
    pub processor: Option<(u32, Span)>,
    pub signal: Option<bool>,
    pub flush: Option<Flush>,
    /// To the last hundred.
    pub miles: Option<i64>,
    /// The time of day here, in minutes.
    pub clock: Option<i64>,
    pub spot: Option<Stat>,
}

/// The ISS crosses in this many steps.
pub(crate) const PASS_STEPS: u8 = 30;

fn blend(c: Rgb, to: Rgb, a: f32) -> Rgb {
    std::array::from_fn(|i| (f32::from(c[i]) * (1.0 - a) + f32::from(to[i]) * a) as u8)
}

/// The canvas, with the mock's units mapped onto it: `s` pixels a unit, from (`ox`, `oy`).
pub(super) struct Paint<'c, 'a> {
    pub(super) c: &'c mut Canvas<'a>,
    pub(super) s: f32,
    pub(super) ox: f32,
    pub(super) oy: f32,
    /// The bottom of the mock, in pixels (`bottom`).
    foot: i64,
    /// Drawn polished, as the main program's graphics are on the Media Pimper's card (glow.rs): the package glass, its words in
    /// its own face.
    pub(super) soft: bool,
}

impl<'c, 'a> Paint<'c, 'a> {
    /// The mock's units on `c`: as big as fit, in the middle.
    pub(super) fn on(c: &'c mut Canvas<'a>) -> Paint<'c, 'a> {
        let scale = (c.w as f32 / W).min(c.h as f32 / H).max(0.01);
        let (ox, oy) = (((c.w as f32 - W * scale) / 2.0).floor(), ((c.h as f32 - H * scale) / 2.0).floor());
        let foot = c.h as i64 - oy.round() as i64;
        Paint { c, s: scale, ox, oy, foot, soft: false }
    }

    /// The mock's units in the box `x`, `y`, `w`, `h` of `c`, as big as fit there, in the middle of it: for its graphics, kept
    /// to a broadcast's title safe area while the picture behind them goes to the edges.
    pub(super) fn within(c: &'c mut Canvas<'a>, (x, y, w, h): (usize, usize, usize, usize)) -> Paint<'c, 'a> {
        let scale = (w as f32 / W).min(h as f32 / H).max(0.01);
        let (ix, iy) = (((w as f32 - W * scale) / 2.0).floor(), ((h as f32 - H * scale) / 2.0).floor());
        let foot = (y + h) as i64 - iy.round() as i64;
        Paint { c, s: scale, ox: x as f32 + ix, oy: y as f32 + iy, foot, soft: false }
    }
}

impl Paint<'_, '_> {
    pub(super) fn px(&self, x: f32) -> i64 {
        (self.ox + x * self.s).round() as i64
    }

    pub(super) fn py(&self, y: f32) -> i64 {
        (self.oy + y * self.s).round() as i64
    }

    pub(super) fn set(&mut self, x: i64, y: i64, col: Rgb) {
        if x >= 0 && y >= 0 {
            self.c.set(x as usize, y as usize, col);
        }
    }

    pub(super) fn get(&self, x: i64, y: i64) -> Rgb {
        if x < 0 || y < 0 || x as usize >= self.c.w || y as usize >= self.c.h {
            return SPACE;
        }
        let at = (y as usize * self.c.w + x as usize) * 4;
        [self.c.px[at + 2], self.c.px[at + 1], self.c.px[at]]
    }

    /// A rectangle in pixels, `col` laid over what's there `a` of the way.
    fn tint(&mut self, (x0, y0, x1, y1): (i64, i64, i64, i64), col: Rgb, a: f32) {
        for y in y0.max(0)..y1.min(self.c.h as i64) {
            for x in x0.max(0)..x1.min(self.c.w as i64) {
                let c = self.get(x, y);
                self.set(x, y, blend(c, col, a));
            }
        }
    }

    /// How many pixels a dot of the letters is: `big` dots a unit, in whole pixels.
    pub(super) fn dots(&self, big: f32) -> i64 {
        ((big * self.s).floor() as i64).max(1)
    }

    /// Pixels a dot of the channel's graphics package (the bug, the LIVE box, the lower thirds, the credits): a dot of the letters,
    /// on a set; the feed's own on the feed (fine.rs).
    pub(super) fn package(&self) -> i64 {
        super::fine::package(self.c.h, self.dots(1.0))
    }

    /// `text` with its top left at pixel (`x`, `y`), `d` pixels a dot, with an edge of `edge` round it if there's one.
    fn text(&mut self, text: &str, x: i64, y: i64, d: i64, col: Rgb, edge: Option<Rgb>) {
        if super::fine::fine() {
            return super::fine::text(self, text, (x, y), d, col, edge, super::fine::WHOLE);
        }
        let lit: Vec<(i64, i64)> = text
            .chars()
            .enumerate()
            .flat_map(|(i, ch)| glyph(ch).into_iter().enumerate().flat_map(move |(ry, row)| (0..3).filter(move |rx| row & (4 >> rx) != 0).map(move |rx| ((i as i64 * 4 + rx) * d, ry as i64 * d))))
            .collect();
        let line = (d / 2).max(1);
        if let Some(edge) = edge {
            for (dx, dy) in &lit {
                for ey in -line..d + line {
                    for ex in -line..d + line {
                        self.set(x + dx + ex, y + dy + ey, edge);
                    }
                }
            }
        }
        for (dx, dy) in &lit {
            for ey in 0..d {
                for ex in 0..d {
                    self.set(x + dx + ex, y + dy + ey, col);
                }
            }
        }
    }

    /// `text` as `text` draws it, without an edge, and only what of it is from `from` to short of `to`: written on, or slid out
    /// from behind something.
    fn text_in(&mut self, text: &str, x: i64, y: i64, d: i64, col: Rgb, (from, to): (i64, i64)) {
        if super::fine::fine() {
            return super::fine::text(self, text, (x, y), d, col, None, (from, to));
        }
        for (i, ch) in text.chars().enumerate() {
            for (ry, row) in glyph(ch).into_iter().enumerate() {
                for rx in (0..3).filter(|rx| row & (4 >> rx) != 0) {
                    for ey in 0..d {
                        for ex in 0..d {
                            let px = x + (i as i64 * 4 + rx) * d + ex;
                            if (from..to).contains(&px) {
                                self.set(px, y + ry as i64 * d + ey, col);
                            }
                        }
                    }
                }
            }
        }
    }

    /// The bottom of the mock, in pixels: where the bug, the bands and the credits sit on.
    pub(super) fn bottom(&self) -> i64 {
        self.foot
    }
}

impl super::fine::Surface for Paint<'_, '_> {
    fn size(&self) -> (i64, i64) {
        (self.c.w as i64, self.c.h as i64)
    }

    fn get(&self, x: i64, y: i64) -> Rgb {
        Paint::get(self, x, y)
    }

    fn put(&mut self, x: i64, y: i64, c: Rgb) {
        self.set(x, y, c);
    }
}

/// How wide `text` is, `d` pixels a dot: the dots', or on the feed, its smooth letters' (fine.rs).
pub(crate) fn text_width(text: &str, d: i64) -> i64 {
    super::fine::width(text, d)
}

/// Whether the pixel font can say `text` on a line: no more than `LINE` letters, and a glyph for each.
#[cfg(test)]
pub(crate) fn fits(text: &str) -> bool {
    text.chars().count() <= LINE && text.chars().all(|c| c == ' ' || glyph(c) != [0; 5])
}

/// The 80s' technical difficulties slide, the first few seconds of a lost signal: color bars over the top two thirds, a black
/// plate under them with the words, and the bug's P, three times its size, with a plunger.
pub(super) fn slide(p: &mut Paint, lines: &[String; 2]) {
    if p.soft {
        return super::glow::slide(p, lines);
    }
    const BARS: [Rgb; 7] = [[192, 192, 192], [192, 192, 0], [0, 192, 192], [0, 192, 0], [192, 0, 192], [192, 0, 0], [0, 0, 192]];
    let (w, h) = (p.c.w as i64, p.c.h as i64);
    let split = h * 2 / 3;
    for y in 0..h {
        for x in 0..w {
            p.set(x, y, if y < split { BARS[((x * 7 / w.max(1)) as usize).min(6)] } else { BLACK });
        }
    }
    let d = p.dots(1.0);
    let room = h - split;
    let top = split + (room - 12 * d) / 2;
    for (i, line) in lines.iter().enumerate() {
        p.text(line, (w - text_width(line, d)) / 2, top + i as i64 * 7 * d, d, WHITE, None);
    }
    // The P, standing on the plate's top edge over the cyan, a plunger in its hand over the green: a red cup on a stick.
    let k = 3 * d;
    let (px, py) = (w * 2 / 7 + d, split - 6 * k);
    let cells: Vec<(i64, i64)> = BUG.iter().enumerate().flat_map(|(y, row)| row.bytes().enumerate().filter(|(x, b)| *b != b'.' && *x < 3).map(move |(x, _)| (x as i64, y as i64))).collect();
    if super::fine::fine() {
        let blocks: Vec<Cell> = cells.iter().map(|&(x, y)| (x, y, WHITE, 1.0)).collect();
        super::fine::blocks(p, (px, py), k, &blocks, Some((1.0 / 3.0, 0.6)));
    } else {
        for (cx, cy) in &cells {
            p.tint((px + cx * k + d, py + cy * k + d, px + cx * k + k + d, py + cy * k + k + d), BLACK, 0.6);
        }
        for (cx, cy) in &cells {
            p.tint((px + cx * k, py + cy * k, px + cx * k + k, py + cy * k + k), WHITE, 1.0);
        }
    }
    let (sx, sy) = (px + 3 * k + d, py + k);
    p.tint((sx, sy, sx + d, sy + 4 * k), WOOD, 1.0);
    p.tint((sx - d, sy + 4 * k, sx + 2 * d, sy + 4 * k + 2 * d), PLUNGER, 1.0);
    p.tint((sx - 2 * d, sy + 4 * k + 2 * d, sx + 3 * d, sy + 4 * k + 3 * d), PLUNGER, 1.0);
}

/// The stand-by card (standby.rs), the whole picture while the signal's lost: its art, and its words in the set's letters, each
/// as big as fits, red with a shadow.
pub(super) fn stand_by(p: &mut Paint, lines: &[String; 3]) {
    use super::standby as sb;
    if p.soft {
        return super::glow::stand_by(p, lines);
    }
    let (w, h) = (p.c.w as i64, p.c.h as i64);
    let (wf, hf) = (w as f32, h as f32);
    for y in 0..h {
        for x in 0..w {
            p.set(x, y, sb::color((x as f32 + 0.5) / hf, (y as f32 + 0.5) / hf, wf / hf, 0.0));
        }
    }
    let fit = |text: &str, room: f32, tall: f32| (1..=48).rev().find(|d| text_width(text, *d) as f32 <= room && (5 * d) as f32 <= tall).unwrap_or(1);
    let big = fit(&lines[0], sb::TITLE_WIDE * wf, 0.13 * hf).min(fit(&lines[1], sb::TITLE_WIDE * wf, 0.13 * hf));
    let sub = sb::sub_lines(&lines[2]);
    let small = sub.iter().map(|l| fit(l, sb::SUB_WIDE * wf, 0.095 * hf)).min().unwrap_or(1).min(big);
    let say = |p: &mut Paint, text: &str, mid: f32, top: i64, d: i64| {
        let x = (mid * wf) as i64 - text_width(text, d) / 2;
        // A shadow down and to the right, where the letters are big enough to have one apart from them.
        let off = if d >= 2 { (d / 3).max(1) } else { 0 };
        if off > 0 {
            p.text(text, x + off, top + off, d, sb::RED_SHADOW, None);
        }
        p.text(text, x, top, d, sb::RED, None);
    };
    for (i, line) in lines[..2].iter().enumerate() {
        say(p, line, sb::TITLE_MID, (sb::TITLE[i] * hf) as i64 - 5 * big / 2, big);
    }
    for (i, line) in sub.iter().enumerate() {
        say(p, line, sb::SUB_MID, ((sb::SUB.0 + sb::SUB.1 * i as f32) * hf) as i64, small);
    }
}

/// The whole picture while the park's made ready: space, and the space agency's worm in it, filling with its red as that gets on,
/// over a bar that does the same.
pub(super) fn making(p: &mut Paint, m: Making) {
    if p.soft {
        return super::glow::making(p, m);
    }
    p.c.fill(SPACE);
    let (w, h) = (p.c.w as i64, p.c.h as i64);
    for i in 0..w * h / 110 {
        let n = i64::from(super::hash(&[i, 71]));
        let lit = ((n >> 8) + m.step / 5) % 7 != 0;
        p.set(n % w, (n >> 16) % h, if lit { [112, 118, 150] } else { WHITE });
    }
    // The worm's dots, from the first of them.
    let (first, wide) = (WORM_DOTS[0].0, WORM_DOTS[3].0 + 5 - WORM_DOTS[0].0);
    let d = (w * 3 / 4 / wide).max(1);
    let (x0, y0) = ((w - wide * d) / 2, (h - 7 * d) / 2);
    let lit = wide * i64::from(m.done) / 100;
    for (x, rows) in &WORM_DOTS {
        for (cx, cy, red, _) in dots(rows, x - first, 0, RED) {
            let col = if cx < lit { red } else if cx == lit && m.step / 4 % 2 == 0 { WHITE } else { [44, 40, 58] };
            fill_box(p, (x0 + cx * d, y0 + cy * d, d, d), col);
        }
    }
    let tall = (d / 2).max(1);
    fill_box(p, (x0, y0 + 6 * d, wide * d, tall), [44, 40, 58]);
    fill_box(p, (x0, y0 + 6 * d, wide * d * i64::from(m.done) / 100, tall), PEE);
}

fn fill_box(p: &mut Paint, (x, y, w, h): (i64, i64, i64, i64), col: Rgb) {
    for j in y..y + h {
        for i in x..x + w {
            p.set(i, j, col);
        }
    }
}

/// Light's color as there's more of it, `k` 0 to 1: a lamp's filament coming up, from a dull red to white.
pub(super) fn glowing(k: f32) -> Rgb {
    const UP: [[f32; 3]; 5] = [[120.0, 18.0, 30.0], [220.0, 48.0, 32.0], [255.0, 146.0, 30.0], [255.0, 222.0, 96.0], [255.0, 250.0, 232.0]];
    let at = k.clamp(0.0, 1.0) * (UP.len() - 1) as f32;
    let i = (at as usize).min(UP.len() - 2);
    std::array::from_fn(|c| (UP[i][c] + (UP[i + 1][c] - UP[i][c]) * (at - i as f32)).round() as u8)
}

/// What the light's being worked out, at the right: a word, and under it a bar as far along as that is. It's clear of where the
/// channel's number goes (tv.rs): on the first launch, the light's worked out just as a set tunes in.
pub(super) fn working(p: &mut Paint, (done, ..): (u8, super::skate::gi::At, super::skate::gi::Device)) {
    const WIDE: i64 = 12;
    let d = p.dots(1.0);
    let (right, top) = (p.px(W - 1.0), p.py(14.0));
    let word = crate::lang::ptv::LIGHT_SHORT.t();
    p.text(word, right - text_width(word, d), top, d, WHITE, Some(SPACE));
    fill_box(p, (right - (WIDE + 2) * d, top + 6 * d, (WIDE + 2) * d, 3 * d), SPACE);
    let lit = (WIDE * i64::from(done) + 50) / 100;
    for i in 0..WIDE {
        fill_box(p, (right - (WIDE + 1 - i) * d, top + 7 * d, d, d), if i < lit { glowing(i as f32 / (WIDE - 1) as f32) } else { [52, 54, 72] });
    }
}

// --- PTV's bug ----------------------------------------------------------------------------------------------------------------------
// Ten cells by six: a P (x 0 to 2), a t (3 to 5) and a v (7 to 9), each cell a dot. Everything it does is which cells, where, in
// what ink: whole cells, several at once, as anything does that's to read at this size.

/// A cell of the bug's: where, from its top left, in dots; its color, and how much of it is laid over what's there.
type Cell = (i64, i64, Rgb, f32);

/// What's under the bug: its drop shadow, down and to the right where that cell isn't lit; on the ground under it, the row under
/// its foot from one cell to another (it's off the ground); or nothing.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Shadow {
    Drop,
    Ground(i64, i64),
    None,
}

/// White, seen through: the bug at rest.
const GLASS: (Rgb, f32) = (WHITE, 0.78);
/// A glint on the bug: gold, as its white's nearly as white as white gets.
const SHEEN: Rgb = [255, 222, 100];
/// The v's legs: straight; crossed, as it needs to go; and the other way up, a step.
const STRAIGHT: [(i64, i64); 5] = [(7, 3), (9, 3), (7, 4), (9, 4), (8, 5)];
const CROSSED: [(i64, i64); 5] = [(7, 3), (9, 3), (8, 4), (7, 5), (9, 5)];
const STRIDE: [(i64, i64); 4] = [(8, 3), (8, 4), (7, 5), (9, 5)];
/// A flip squeezes the bug to six columns, these of its ten.
const SQUEEZED: [i64; 6] = [0, 1, 3, 5, 6, 8];
/// The skins it tries on, a color a row (chrome's are news.rs's chrome, gold's the throne's 24 karat, the rainbow the crab's);
/// leopard's its own.
const SKINS: [[Rgb; 6]; 3] = [
    [[250, 252, 255], [178, 196, 224], [70, 76, 110], [236, 226, 210], [184, 168, 150], [250, 244, 236]],
    [[255, 240, 160], [240, 200, 60], [214, 152, 36], [240, 200, 60], [180, 120, 20], [255, 230, 120]],
    [[255, 64, 129], [255, 112, 0], [255, 214, 0], [0, 230, 118], [64, 160, 255], [170, 90, 255]],
];
const SPOT: Rgb = [110, 60, 20];

/// Cells, each `d` pixels square from (`x0`, `y0`), their shadow first.
fn cells_at(p: &mut Paint, (x0, y0): (i64, i64), d: i64, cells: &[Cell], shadow: Shadow) {
    // On the feed, its blocks rounded and smooth, their shadow soft (fine.rs).
    if super::fine::fine() {
        let drop = match shadow {
            Shadow::Drop => Some((0.5, 0.55)),
            Shadow::Ground(a, b) => {
                let under: Vec<Cell> = (a..=b).map(|x| (x, 6, BLACK, 0.55)).collect();
                super::fine::blocks(p, (x0, y0), d, &under, None);
                None
            }
            Shadow::None => None,
        };
        return super::fine::glass_blocks(p, (x0, y0), d, cells, drop, if p.soft { 0.32 } else { 0.0 });
    }
    let square =|p: &mut Paint, x: i64, y: i64, col: Rgb, a: f32| {
        for ey in 0..d {
            for ex in 0..d {
                let (px, py) = (x0 + x * d + ex, y0 + y * d + ey);
                let c = p.get(px, py);
                p.set(px, py, blend(c, col, a));
            }
        }
    };
    match shadow {
        Shadow::Drop => {
            for (x, y, ..) in cells {
                if !cells.iter().any(|c| (c.0, c.1) == (x + 1, y + 1)) {
                    square(p, x + 1, y + 1, BLACK, 0.55);
                }
            }
        }
        Shadow::Ground(a, b) => {
            for x in a..=b {
                square(p, x, 6, BLACK, 0.55);
            }
        }
        Shadow::None => {}
    }
    for (x, y, col, a) in cells {
        square(p, *x, *y, *col, *a);
    }
}

/// The bug's cells, in `ink`, its legs as given.
fn grid(ink: (Rgb, f32), legs: &[(i64, i64)]) -> Vec<Cell> {
    let lit = BUG.iter().enumerate().flat_map(|(y, row)| row.bytes().enumerate().filter(|(x, b)| *b != b'.' && *x < 7).map(move |(x, _)| (x as i64, y as i64)));
    lit.chain(legs.iter().copied()).map(|(x, y)| (x, y, ink.0, ink.1)).collect()
}

fn of_p(c: &Cell) -> bool {
    c.0 <= 2 && c.1 >= 0
}

fn of_t(c: &Cell) -> bool {
    (3..=5).contains(&c.0)
}

fn of_v(c: &Cell) -> bool {
    c.0 >= 7
}

/// Moved by (`dx`, `dy`) dots.
fn moved(cells: &[Cell], dx: i64, dy: i64) -> Vec<Cell> {
    cells.iter().map(|&(x, y, col, a)| (x + dx, y + dy, col, a)).collect()
}

/// Its legs swapped for `legs`, in the ink they had.
fn legged(cells: &[Cell], legs: &[(i64, i64)]) -> Vec<Cell> {
    let ink = cells.iter().find(|c| of_v(c)).map_or(GLASS, |c| (c.2, c.3));
    cells.iter().filter(|c| !of_v(c)).copied().chain(legs.iter().map(|&(x, y)| (x, y, ink.0, ink.1))).collect()
}

/// Squashed: its second row left out, the top one down onto it, as a crouch or a splat.
fn crouched(cells: &[Cell]) -> Vec<Cell> {
    cells.iter().filter(|c| c.1 != 1).map(|&(x, y, col, a)| (x, if y == 0 { 1 } else { y }, col, a)).collect()
}

/// Only what's above its foot line, as it sinks into the drain or comes up out of it.
fn above_foot(cells: Vec<Cell>) -> Vec<Cell> {
    cells.into_iter().filter(|c| c.1 <= 5).collect()
}

/// The tank's level as the HUD says it, in pee, as cells: on the rows the bug's are from 1, centred on `cx`.
fn level_cells(level: f32, cx: i64) -> Vec<Cell> {
    let words = format!("{}%", level.round() as i64);
    let wide = text_width(&words, 1);
    let x0 = cx - (wide - 1) / 2;
    words
        .chars()
        .enumerate()
        .flat_map(|(i, ch)| glyph(ch).into_iter().enumerate().flat_map(move |(ry, row)| (0..3).filter(move |rx| row & (4 >> rx) != 0).map(move |rx| (x0 + i as i64 * 4 + rx, ry as i64 + 1, PEE, 1.0))))
        .collect()
}

/// `cells`, squeezed to six columns from x 2 by nearest column (`from`: which of theirs each takes): a card's turn.
fn squeezed(cells: &[Cell], from: impl Fn(i64) -> i64) -> Vec<Cell> {
    (0..6).flat_map(|i| cells.iter().filter(|c| c.0 == from(i)).map(move |&(_, y, col, a)| (2 + i, y, col, a)).collect::<Vec<_>>()).collect()
}

/// The bug at rest as the channel has it: crossed legs from the tank's 80% (and his); grey with the signal lost; its P filled
/// with pee as the tank goes up; dressed for the day; and the ISS's light on the cells it's over, `glint` (a column, in cells).
fn at_rest(s: &Scene, glint: Option<f32>) -> Vec<Cell> {
    let ink = if s.lost { (WHITE, 0.45) } else { GLASS };
    let mut cells = grid(ink, if s.crossed { &CROSSED } else { &STRAIGHT });
    match s.bug.season {
        Some(Season::Pumpkin) => {
            for c in cells.iter_mut().filter(|c| of_p(c)) {
                (c.2, c.3) = (AMBER, 1.0);
            }
            cells.push((1, 1, PEE, 1.0));
        }
        Some(Season::Santa) => cells.extend([(0, -1, RED, 1.0), (1, -1, RED, 1.0), (2, -1, RED, 1.0), (1, -2, RED, 1.0), (3, -2, WHITE, 1.0)]),
        None => {}
    }
    if let Some(rows) = s.bug.rise {
        for c in cells.iter_mut().filter(|c| of_p(c) && c.1 >= 6 - i64::from(rows)) {
            (c.2, c.3) = (PEE, 1.0);
        }
    }
    if let Some(g) = glint {
        for c in cells.iter_mut().filter(|c| (c.0 as f32 - g).abs() <= 1.0) {
            (c.2, c.3) = (SHEEN, 1.0);
        }
    }
    cells
}

/// The bug as `s` has it: its cells, what's under them, and what's drawn with them that casts no shadow (a drop, dust).
fn bug_look(s: &Scene, glint: Option<f32>) -> (Vec<Cell>, Shadow, Vec<Cell>) {
    let rest = at_rest(s, glint);
    let shadow = if s.lost { Shadow::None } else { Shadow::Drop };
    let pee = |at: &[(i64, i64)]| at.iter().map(|&(x, y)| (x, y, PEE, 1.0)).collect::<Vec<Cell>>();
    if let Some((f, drain)) = s.bug.back {
        return match (f, drain) {
            (0, false) => (moved(&rest, 0, -5), shadow, Vec::new()),
            (1, false) => (moved(&rest, 0, -2), shadow, Vec::new()),
            // The splat: squashed, spread, and the pee it came down in.
            (_, false) => {
                let mut flat: Vec<Cell> = crouched(&rest).into_iter().map(|(x, y, col, a)| (if x >= 5 { x + 1 } else { x }, y, col, a)).collect();
                let ink = flat.iter().find(|c| of_t(c)).map_or(GLASS, |c| (c.2, c.3));
                flat.extend([(5, 4, ink.0, ink.1), (5, 5, ink.0, ink.1)]);
                (flat, shadow, pee(&[(-1, 4), (11, 4)]))
            }
            (0, true) => (above_foot(moved(&rest, 0, 4)), shadow, Vec::new()),
            (1, true) => (above_foot(moved(&rest, 0, 2)), shadow, Vec::new()),
            (_, true) => (rest, shadow, pee(&[(-1, 4), (10, 4)])),
        };
    }
    if let Some(f) = s.bug.flush {
        return match f {
            0..6 => (above_foot(moved(&rest, 0, i64::from(f) + 1)), shadow, Vec::new()),
            // Gone, and the drain turning where its foot was: two of four drops lit, going round.
            6..10 => {
                let round = [(1, 4), (2, 5), (1, 6), (0, 5)];
                let k = usize::from(f - 6);
                (Vec::new(), Shadow::None, pee(&[round[k], round[(k + 1) % 4]]))
            }
            10 => (above_foot(moved(&rest, 0, 4)), shadow, Vec::new()),
            11 => (above_foot(moved(&rest, 0, 2)), shadow, Vec::new()),
            12 => (rest, shadow, Vec::new()),
            _ => (rest, shadow, pee(&[(-1, 4), (10, 4)])),
        };
    }
    let Some((mv, f)) = s.bug.mv else { return (rest, shadow, Vec::new()) };
    let f = i64::from(f);
    match mv {
        // Gold down the diagonal, and white behind it.
        Move::Shine => {
            let lit = rest
                .iter()
                .map(|&(x, y, col, a)| match (x + y).div_euclid(2) - f {
                    0 => (x, y, SHEEN, 1.0),
                    -1 => (x, y, GLINT, 1.0),
                    _ => (x, y, col, a),
                })
                .collect();
            (lit, shadow, Vec::new())
        }
        Move::Flip => {
            let back = level_cells(s.level, 5);
            let wide = back.iter().map(|c| c.0).max().unwrap_or(0) - back.iter().map(|c| c.0).min().unwrap_or(0) + 1;
            let left = back.iter().map(|c| c.0).min().unwrap_or(0);
            let cells = match f {
                0 | 6 => squeezed(&rest, |i| SQUEEZED[i as usize]),
                1 | 5 => (0..6).map(|y| (4, y, GLASS.0, GLASS.1)).collect(),
                2 | 4 => squeezed(&back, |i| left + i * wide / 6),
                _ => back,
            };
            (cells, shadow, Vec::new())
        }
        Move::Fill => {
            let n = i64::from(fill_rows(s.level));
            let cells = rest
                .iter()
                .map(|&(x, y, col, a)| {
                    let c = (x, y, col, a);
                    if of_p(&c) && y >= 6 - (f + 1).min(n) {
                        (x, y, PEE, 1.0)
                    } else if (of_t(&c) && f >= n) || (of_v(&c) && f > n) {
                        (x, y, RED, 1.0)
                    } else {
                        c
                    }
                })
                .collect();
            (cells, shadow, Vec::new())
        }
        Move::Hop => match f {
            0 => (crouched(&rest), shadow, Vec::new()),
            1..6 => {
                let (up, (a, b)) = [(1, (1, 8)), (2, (2, 7)), (3, (3, 6)), (2, (2, 7)), (1, (1, 8))][f as usize - 1];
                (moved(&rest, 0, -up), if s.lost { Shadow::None } else { Shadow::Ground(a, b) }, Vec::new())
            }
            _ => (crouched(&rest), shadow, vec![(-1, 5, DUST, 1.0), (10, 5, DUST, 1.0)]),
        },
        Move::Float => {
            let (t, v) = [(1, 0), (2, 1), (2, 2), (1, 2), (0, 1)][f as usize % 5];
            let cells = rest.iter().map(|&c| if of_t(&c) { (c.0, c.1 - t, c.2, c.3) } else if of_v(&c) { (c.0, c.1 - v, c.2, c.3) } else { c }).collect();
            (cells, shadow, Vec::new())
        }
        Move::Skins => {
            let cells = rest
                .iter()
                .map(|&(x, y, _, _)| {
                    let row = y.clamp(0, 5) as usize;
                    let col = match f {
                        0 => SKINS[0][row],
                        1 => SKINS[1][row],
                        2 if (7 * x + 3 * y).rem_euclid(5) == 0 => SPOT,
                        2 => PEE,
                        _ => SKINS[2][row],
                    };
                    (x, y, col, 1.0)
                })
                .collect();
            (cells, shadow, Vec::new())
        }
        // The P's foot gone yellow and a drop swelling under it; then falling, and gone off the bottom.
        Move::Drip => {
            let drop: Vec<Cell> = if f == 0 { vec![(0, 4, PEE_DARK, 1.0), (0, 5, PEE, 1.0), (0, 6, PEE, 1.0)] } else { vec![(0, 5, PEE_DARK, 1.0), (0, 6, PEE_DARK, 1.0), (0, 7, PEE, 1.0)] };
            (rest, shadow, drop)
        }
        Move::WalkOff => {
            let mirrored = |cells: &[Cell]| cells.iter().map(|&(x, y, col, a)| (9 - x, y, col, a)).collect::<Vec<Cell>>();
            let cells = match f {
                // A jiggle, legs crossed; it turns to face the edge, and goes, legs crossed and striding by turns.
                0..3 => moved(&legged(&rest, &CROSSED), [1, 0, 1][f as usize], 0),
                3 => mirrored(&legged(&rest, &CROSSED)),
                4..12 => moved(&mirrored(&legged(&rest, if f % 2 == 0 { &CROSSED } else { &STRIDE })), -3 * (f - 3), 0),
                12 => Vec::new(),
                // Back in from the edge, relieved: legs straight and striding by turns, home on its last step.
                13..21 => moved(&legged(&rest, if (f - 13) % 2 == 0 { &STRIDE } else { &STRAIGHT }), -3 * (20 - f), 0),
                // And a glint, as fresh as it is.
                _ => legged(&rest, &STRAIGHT).into_iter().map(|(x, y, col, a)| if (x + y).div_euclid(2) == 3 { (x, y, SHEEN, 1.0) } else { (x, y, col, a) }).collect(),
            };
            (cells, shadow, Vec::new())
        }
        Move::Headbang => {
            let nod = f % 2 == 0;
            (rest.iter().map(|&c| if nod && of_p(&c) && c.1 <= 2 { (c.0 + 1, c.1, c.2, c.3) } else { c }).collect(), shadow, Vec::new())
        }
        Move::Worm => {
            let (cells, bits) = partners(&rest, love(f as u8));
            (cells, shadow, bits)
        }
    }
}

// The partnership's cells, right of the bug's ten: a plus or a heart three across after it, and WORM in dots of its own, three or
// five across and five down, its foot on the bug's: all of it inside `CORNER`, the bug's corner (the skater stands just right of
// it on a set).
const WORM_DOTS: [(i64, [&str; 5]); 4] = [
    (15, ["X...X", "X...X", "X.X.X", "X.X.X", ".X.X."]),
    (21, [".X.", "X.X", "X.X", "X.X", ".X."]),
    (25, ["XX.", "X.X", "XX.", "X.X", "X.X"]),
    (29, [".X.X.", "X.X.X", "X.X.X", "X...X", "X...X"]),
];
const CORNER: i64 = 34;
const HEART_PINK: Rgb = [236, 60, 110];

/// Cells of `rows` (an X each lit) from (`x`, `y`), in `col`.
fn dots(rows: &[&str], x: i64, y: i64, col: Rgb) -> Vec<Cell> {
    rows.iter().enumerate().flat_map(|(j, row)| row.bytes().enumerate().filter(|(_, b)| *b == b'X').map(move |(i, _)| (x + i as i64, y + j as i64, col, 1.0))).collect()
}

/// The bug and what's with it at a frame of the partnership: the bug with a glint run down it as it slides over and home (it
/// stays in its corner here: the card's slides), and the plus, the heart, the worm's letters as `at` has them.
fn partners(rest: &[Cell], at: Love) -> (Vec<Cell>, Vec<Cell>) {
    let sheen = |k: i64| rest.iter().map(|&(x, y, col, a)| if (x + y).div_euclid(2) == k { (x, y, SHEEN, 1.0) } else { (x, y, col, a) }).collect::<Vec<Cell>>();
    // The letters: each moved (dx, dy), or left out; puffs of dust either side of one landing.
    let letters = |placed: &dyn Fn(usize) -> Option<(i64, i64)>, puff: Option<usize>| {
        let mut out = Vec::new();
        for (i, (x, rows)) in WORM_DOTS.iter().enumerate() {
            if let Some((dx, dy)) = placed(i) {
                out.extend(dots(rows, x + dx, 1 + dy, RED));
            }
        }
        if let Some(i) = puff {
            let (x, rows) = WORM_DOTS[i];
            out.extend([(x - 1, 5, DUST, 1.0), (x + rows[0].len() as i64, 5, DUST, 1.0)].into_iter().filter(|c| c.0 < CORNER));
        }
        out
    };
    let all_in = |_: usize| Some((0, 0));
    let heart = |big: bool| if big { dots(&["X.X", "XXX", ".X."], 11, 2, HEART_PINK) } else { dots(&["X.X", ".X."], 11, 3, HEART_PINK) };
    let plus = |col: Rgb| dots(&[".X.", "XXX", ".X."], 11, 2, col);
    match at {
        Love::Slide(k) => (sheen(i64::from(k)), Vec::new()),
        Love::Plus(k) => (rest.to_vec(), if k == 0 { vec![(12, 3, WHITE, 1.0)] } else { plus(if k == 1 { GLINT } else { WHITE }) }),
        Love::Letters(k) => {
            let (now, step) = (usize::from(k / 3), k % 3);
            let mut bits = plus(WHITE);
            bits.extend(letters(&|i| (i < now).then_some((0, 0)).or_else(|| (i == now).then_some((0, if step == 0 { -2 } else { 0 }))), (step == 1).then_some(now)));
            (rest.to_vec(), bits)
        }
        Love::Hold => {
            let mut bits = plus(WHITE);
            bits.extend(letters(&all_in, None));
            (sheen(2), bits)
        }
        Love::Heart(k) => {
            let mut bits = match k {
                0 => dots(&["X.X", ".X.", "X.X"], 11, 2, WHITE),
                1 => vec![(12, 3, HEART_PINK, 1.0)],
                2 => heart(false),
                _ => [heart(true), vec![(10, 1, GLINT, 1.0), (14, 1, GLINT, 1.0), (10, 5, GLINT, 1.0), (14, 5, GLINT, 1.0)]].concat(),
            };
            bits.extend(letters(&all_in, None));
            (rest.to_vec(), bits)
        }
        Love::Beat(k) => {
            let k = i64::from(k);
            let mut bits = heart(k % 2 == 0);
            // A wave along the letters, as a worm crawls; a little heart floating up off the big one.
            bits.extend(letters(&|i| Some((0, if (k - i as i64).rem_euclid(6) == 0 { -1 } else { 0 })), None));
            let up = k % 8;
            if up < 5 {
                bits.push((12 + (up % 2), 1 - up, HEART_PINK, 1.0));
            }
            (rest.to_vec(), bits)
        }
        Love::Bye(k) => {
            let (going, step) = (3 - usize::from(k / 2), k % 2);
            let mut bits = heart(true);
            bits.extend(letters(&|i| if i < going { Some((0, 0)) } else if i == going && step == 0 { Some((0, -2)) } else { None }, None));
            (rest.to_vec(), bits)
        }
        Love::Shrink(k) => (rest.to_vec(), if k == 0 { heart(false) } else { vec![(12, 3, HEART_PINK, 1.0)] }),
        Love::Back(k) => (sheen(3 - i64::from(k)), Vec::new()),
        Love::Glint => (rest.iter().map(|&(x, y, _, _)| (x, y, SHEEN, 1.0)).collect(), Vec::new()),
    }
}

/// PTV's bug, in the bottom left: white, seen through, with a shadow down and to the right; and whatever it's doing (`Bug`).
fn bug(p: &mut Paint, s: &Scene) {
    let d = p.package();
    let (x0, y0) = (p.px(2.0), p.bottom() - 8 * d);
    // The ISS going over lights the cells under it.
    let glint = s.pass.map(|step| {
        let (left, right) = (-p.ox / p.s, (p.c.w as f32 - p.ox) / p.s);
        let f = f32::from(step) / f32::from(PASS_STEPS - 1);
        let x = (left - 3.0 + (right - left + 6.0) * f).round();
        let mid = (p.px(x) + p.px(x + 1.0)) as f32 / 2.0;
        (mid - x0 as f32) / d as f32 - 0.5
    });
    // On the card, PTV's logo itself, in the bottom right, the ISS's light where it is across (badge.rs).
    if super::fine::own_sizes() {
        return super::badge::on_main(p, s, glint.map(|g| x0 as f32 + (g + 0.5) * d as f32));
    }
    let (cells, shadow, bits) = bug_look(s, glint);
    cells_at(p, (x0, y0), d, &cells, shadow);
    cells_at(p, (x0, y0), d, &bits, Shadow::None);
}

/// A bar across the picture, over the moon, saying `words`: as a set says what's wrong.
fn notice(p: &mut Paint, words: &str) {
    if p.soft {
        return super::glow::notice(p, words);
    }
    let d = p.package();
    let (w, h) = (text_width(words, d) + 6 * d, 9 * d);
    let (x, y) = ((p.c.w as i64 - w) / 2, p.py(FY + FH) + 2 * d);
    for py in y..y + h {
        for px in x..x + w {
            p.set(px, py, [14, 72, 178]);
        }
    }
    p.text(words, x + 3 * d, y + 2 * d, d, WHITE, None);
}

/// The box over the sky, top left, saying how live it is: LIVE in red, with its dot; TAPE DELAY in grey; LOS in amber.
fn onair(p: &mut Paint, on: &OnAir) {
    if p.soft {
        return super::glow::onair(p, on);
    }
    let d = p.package();
    let dot = if on.tone == Tone::Live { 3 * d } else { 0 };
    // From the top of the picture; on the feed, its words where the graphics go, its box hanging down to them from the top.
    let top = if super::fine::fine() { p.oy.round() as i64 } else { 0 };
    let (x, y) = (p.px(FX - 1.0).max(0), top);
    let (w, h) = (text_width(&on.words, d) + 2 * d + dot, (p.py(FY) - y).clamp(6 * d, 7 * d));
    let back = match on.tone {
        Tone::Live => RED,
        Tone::Delay => TAPE,
        Tone::Lost => LOST_BOX,
    };
    p.tint((x, 0, x + w, y + h), back, 1.0);
    if on.dot && on.tone == Tone::Live {
        p.tint((x + d, y + 3 * d, x + 3 * d, y + 5 * d), WHITE, 1.0);
    }
    p.text(&on.words, x + d + dot, y + d, d, WHITE, None);
}

/// Where a lower third's parts go, in pixels: a dot; the left its words keep to; the band's top and its foot, and its right; the
/// tab's top and its right; and where its kicker goes (after the bug, if the bug's in the tab).
pub(super) struct Third {
    pub(super) d: i64,
    pub(super) x: i64,
    pub(super) top: i64,
    pub(super) foot: i64,
    pub(super) right: i64,
    pub(super) tab: i64,
    pub(super) tab_right: i64,
    pub(super) kx: i64,
    pub(super) ky: i64,
}

impl Third {
    pub(super) fn of(p: &Paint, card: &Card) -> Third {
        let d = p.package();
        let x = p.px(2.0);
        let (top, foot) = (p.bottom() - 8 * d, p.bottom());
        let kw = card.kicker.as_ref().map_or(0, |k| text_width(k, d));
        // With the bug in it, the tab's a dot taller: the bug's six rows a dot from its top, the kicker's foot on the bug's,
        // three dots after it. And the band's a little longer than the tab, so the tab still sits on it.
        let (tab, kx, ky) = if card.bug { (top - 8 * d, x + 13 * d, top - 6 * d) } else { (top - 7 * d, x, top - 6 * d) };
        let tab_right = kx + kw + 2 * d;
        let right = (x + text_width(&card.line, d) + 3 * d).max(x + 12 * d).max(if card.bug && card.kicker.is_some() { tab_right + 3 * d } else { 0 });
        Third { d, x, top, foot, right, tab, tab_right, kx, ky }
    }

    /// The band and its red rule, to `right`.
    fn band(&self, p: &mut Paint, right: i64) {
        p.tint((0, self.top, right, self.foot), BLACK, 0.82);
        p.tint((0, self.top, right, self.top + self.d), RED, 1.0);
    }

    /// The tab, to `right`.
    fn tab(&self, p: &mut Paint, right: i64) {
        p.tint((0, self.tab, right, self.top), RED, 1.0);
    }

    /// The bug in the tab: solid white, no shadow, its legs as the tank has them.
    fn bug(&self, p: &mut Paint, s: &Scene) {
        // On the card, PTV's logo itself, over the same cells (badge.rs).
        if super::fine::own_sizes() {
            return super::badge::in_tab(p, (self.x, self.tab + self.d), self.d, s.crossed);
        }
        cells_at(p, (self.x, self.tab + self.d), self.d, &grid((WHITE, 1.0), if s.crossed { &CROSSED } else { &STRAIGHT }), Shadow::None);
    }
}

/// A lower third, on a band over the ground: its tab, its red rule, its line; and the bug in the tab, if it's there.
fn lower(p: &mut Paint, s: &Scene, card: &Card) {
    if p.soft {
        return super::glow::lower(p, s, card);
    }
    let l = Third::of(p, card);
    l.band(p, l.right);
    p.text(&card.line, l.x, l.top + 2 * l.d, l.d, WHITE, None);
    if let Some(kicker) = &card.kicker {
        l.tab(p, l.tab_right);
        p.text(kicker, l.kx, l.ky, l.d, WHITE, None);
        if card.bug {
            l.bug(p, s);
        }
    }
}

/// How many frames the bug's call into UP NEXT has: the crouch, the leap, the landing, the kicker, the line; and the card itself.
pub(crate) const CALL_FRAMES: u8 = 6;

/// How long a frame of the call is, in ms.
pub(crate) const CALL_MS: i64 = 100;

/// The bug calls UP NEXT, frame `f`: it crouches, leaps, and lands in the tab's row as the red tab slams in under it; the kicker
/// slides out from behind it with the tab, and the band rolls out from the left; and the line's written on, a writing head at
/// its edge. The last frame's the card, as `lower` draws it: from there the half minute's as it always was. Six pictures, where
/// cutting to the card was one: there are a dozen of these an hour.
fn call(p: &mut Paint, s: &Scene, card: &Card, f: u8) {
    if p.soft {
        return super::glow::call(p, s, card, f);
    }
    if f + 1 >= CALL_FRAMES || card.kicker.is_none() {
        return lower(p, s, card);
    }
    let l = Third::of(p, card);
    let (d, x) = (l.d, l.x);
    match f {
        // Crouched; then up it goes, a drop of pee left where its foot was.
        0 | 1 => call_leap(p, s, &l, f),
        _ => {
            let kicker = card.kicker.as_deref().unwrap_or("");
            match f {
                // It lands as the tab slams in under it, and the drop splashes on the ground.
                2 => {
                    l.tab(p, x + 11 * d);
                    call_leap(p, s, &l, f);
                }
                // The kicker slides out from behind its own left edge, and the band rolls out.
                3 => {
                    l.band(p, x + (l.right - x) / 2);
                    let mid = (x + 11 * d + l.tab_right) / 2;
                    l.tab(p, mid);
                    p.text_in(kicker, l.kx - (l.tab_right - mid), l.ky, d, WHITE, (l.kx, mid - d));
                }
                // And the line, written on.
                _ => {
                    l.band(p, l.right);
                    l.tab(p, l.tab_right);
                    p.text(kicker, l.kx, l.ky, d, WHITE, None);
                    let edge = x + (text_width(&card.line, d) / 2 / d).max(1) * d;
                    p.text_in(&card.line, x, l.top + 2 * d, d, WHITE, (x, edge));
                    p.tint((edge, l.top + 2 * d, edge + d, l.top + 7 * d), WHITE, 1.0);
                }
            }
            l.bug(p, s);
        }
    }
}

/// The bug's part of its call's first frames, `f`: crouched; up, a drop of pee left where its foot was; and in the tab, the drop
/// splashing on the ground under it.
pub(super) fn call_leap(p: &mut Paint, s: &Scene, l: &Third, f: u8) {
    // On the card the bug doesn't leap: it's in its own corner, the bottom right, and rests there while the tab comes in with a
    // logo of its own, as a channel's bug stayed where it was while a snipe ran (`overlay` draws it).
    if super::fine::own_sizes() {
        return;
    }
    let (d, x, y0) = (l.d, l.x, l.top);
    let rest = at_rest(&Scene { bug: Bug::default(), ..s.clone() }, None);
    let shadow = if s.lost { Shadow::None } else { Shadow::Drop };
    let pee = |at: &[(i64, i64)]| at.iter().map(|&(x, y)| (x, y, PEE, 1.0)).collect::<Vec<Cell>>();
    match f {
        0 => cells_at(p, (x, y0), d, &crouched(&rest), shadow),
        1 => {
            cells_at(p, (x, y0), d, &moved(&rest, 0, -4), shadow);
            cells_at(p, (x, y0), d, &pee(&[(0, 5)]), Shadow::None);
        }
        _ => cells_at(p, (x, y0), d, &pee(&[(-1, 7), (1, 7)]), Shadow::None),
    }
}

/// The bug in a lower third's tab, as UP NEXT has it.
pub(super) fn tab_bug(p: &mut Paint, l: &Third, s: &Scene) {
    l.bug(p, s);
}

// --- The bottom line ---------------------------------------------------------------------------------------------------------------
// The station's other readings along the foot of the graphics, as a 2000s channel ran its stats under everything else: a band across
// the picture, each reading an icon and a few words, the time of day at its right end with the signal's bars, and the one a lower
// third's saying lit. Only the Media Pimper's card has room for it: a set's picture is 48 lines, and its lower thirds say the same
// a card at a time.

/// Its icons, five cells by five, a letter a color (`ink`): the waste water's drop; the drinking water's glass; the urine
/// processor's flask, bubbling while it distills; the signal's bars; and the loo.
const ICON_WASTE: [&str; 5] = ["..b..", ".bbb.", "bbbbb", "bbbbb", ".bbb."];
const ICON_DRINK: [&str; 5] = ["w...w", "wcccw", "wcccw", ".wcw.", ".www."];
const ICON_FLASK: [&str; 5] = ["o...o", "..f..", ".fff.", "fffff", "fffff"];
const ICON_BARS: [&str; 5] = ["....s", "...ss", "..sss", ".ssss", "sssss"];
const ICON_LOO: [&str; 5] = ["ww...", "ww...", "wwwww", ".wwww", "..ww."];

/// One of its readings: which, its icon, how it's said in full and, if there's a shorter way, short; and in what.
pub(super) struct Chip {
    pub(super) stat: Stat,
    pub(super) icon: Option<&'static [&'static str; 5]>,
    pub(super) full: String,
    pub(super) short: Option<String>,
    pub(super) col: Rgb,
}

/// The readings `st` has, in the line's order, said in `language`.
pub(super) fn chips(st: &Stats, language: usize) -> Vec<Chip> {
    use crate::lang::{fill, ptv as t};
    let mut out = Vec::new();
    let chip = |stat, icon, full: String, short: Option<String>, col| Chip { stat, icon, full, short, col };
    if let Some(v) = st.waste {
        out.push(chip(Stat::Waste, Some(&ICON_WASTE), fill(t::WASTE.of(language), &[("level", &v)]), Some(format!("{v}%")), WHITE));
    }
    if let Some(v) = st.drink {
        out.push(chip(Stat::Drink, Some(&ICON_DRINK), fill(t::DRINK.of(language), &[("level", &v)]), Some(format!("{v}%")), WHITE));
    }
    if let Some((code, span)) = st.processor
        && let Some(word) = super::ambient::processor_word(code)
    {
        // Short, the state without how long.
        let bare = fill(word.of(language), &[("time", &"")]).split_whitespace().collect::<Vec<_>>().join(" ");
        out.push(chip(Stat::Processor, Some(&ICON_FLASK), fill(word.of(language), &[("time", &span.said_in(language))]), Some(bare), WHITE));
    }
    if let Some(f) = st.flush {
        let (full, short) = match f {
            Flush::Now => (t::JUST_NOW.of(language).to_string(), None),
            Flush::Ago(span) => (fill(t::FLUSHED_AGO.of(language), &[("time", &span.said_in(language))]), Some(fill(t::AGO.of(language), &[("time", &span.said_in(language))]))),
            Flush::Empty(minute) => (fill(t::EMPTY.of(language), &[("time", &super::ambient::time_of_day(minute * 60))]), None),
        };
        out.push(chip(Stat::Flush, Some(&ICON_LOO), full, short, WHITE));
    }
    if let Some(n) = st.miles {
        let said = crate::shop::grouped(n);
        out.push(chip(Stat::Miles, None, format!("{} {said}", crate::lang::shop::MILES_YOURS_ARE.of(language)), None, crate::shop::tier(n).2));
    }
    // The time, after the signal's bars: lit, AOS; grey, LOS, which the box over the sky says too.
    if let Some(minute) = st.clock {
        let signal = st.signal.map(|on| if on { t::AOS.of(language) } else { t::LOS.of(language) });
        let time = super::ambient::time_of_day(minute * 60);
        out.push(chip(Stat::Signal, Some(&ICON_BARS), signal.map_or_else(|| time.clone(), |s| format!("{s} {time}")), Some(time), if st.signal == Some(false) { AMBER } else { PEE }));
    }
    out
}

/// What color an icon's letter is, as `st` has it: none for a cell that's off.
fn ink(cell: u8, st: &Stats) -> Option<Rgb> {
    let distilling = st.processor.is_some_and(|(code, _)| code == super::DISTILLING);
    let signal = st.signal == Some(true);
    match cell {
        b'b' => Some([176, 140, 84]),
        b'w' => Some(WHITE),
        b'c' => Some(WATER),
        b'f' => Some(if distilling { [96, 224, 124] } else { GREY_LIGHT }),
        b'o' => distilling.then_some(WHITE),
        b's' => Some(if signal { WHITE } else { GREY }),
        _ => None,
    }
}

/// How wide a chip is, said `words`, `d` pixels a dot: its icon and the room after it, and its words.
pub(super) fn chip_width(chip: &Chip, words: &str, d: i64) -> i64 {
    chip.icon.map_or(0, |_| ICON_ROOM * d / 2) + text_width(words, d)
}

/// Half-dots an icon and the room after it take, and between chips.
pub(super) const ICON_ROOM: i64 = 13;
pub(super) const BETWEEN: i64 = 8;

/// What's tried, in turn, for the line to fit: whether it's said short, with anybody's miles, and with the time.
pub(super) const TRIES: [(bool, bool, bool); 4] = [(false, true, true), (true, true, true), (true, false, true), (true, false, false)];

/// Where each chip goes, `d` pixels a dot, across `room` pixels: which, said how, and how far in. All in full if they fit; else
/// short where they can be; else without anybody's miles; else without the time and the signal (the box over the sky says that); else None, no line at all. The
/// time's at the right end, the rest from the left, with room for a divider between each.
pub(super) fn line_up(chips: &[Chip], d: i64, room: i64) -> Option<Vec<(usize, String, i64)>> {
    TRIES.into_iter().find_map(|(short, miles, time)| {
        let said: Vec<(usize, String)> = chips.iter().enumerate().filter(|(_, c)| (time || c.stat != Stat::Signal) && (miles || c.stat != Stat::Miles)).map(|(i, c)| (i, if short { c.short.clone().unwrap_or_else(|| c.full.clone()) } else { c.full.clone() })).collect();
        let gap = BETWEEN * d / 2;
        let wide: i64 = said.iter().map(|(i, w)| chip_width(&chips[*i], w, d)).sum::<i64>() + gap * (said.len() as i64 - 1).max(0) + 2 * d;
        (wide <= room && !said.is_empty()).then(|| {
            let mut x = d;
            said.into_iter()
                .map(|(i, w)| {
                    let at = if chips[i].stat == Stat::Signal { room - d - chip_width(&chips[i], &w, d) } else { x };
                    x += chip_width(&chips[i], &w, d) + gap;
                    (i, w, at)
                })
                .collect()
        })
    })
}

/// The bottom line along the foot of the graphics, where there's room for it (the Media Pimper's card, its graphics at their own
/// size); how tall it is, for what's in the bottom left to sit on it: 0, not drawn.
fn bottom_line(p: &mut Paint, s: &Scene) -> i64 {
    if !super::fine::own_sizes() {
        return 0;
    }
    if p.soft {
        return super::glow::bottom_line(p, s);
    }
    let d = (p.package() * 2 / 3).max(1);
    let chips = chips(&s.stats, crate::lang::current());
    let (left, right) = (p.px(0.0), p.px(W));
    let Some(laid) = line_up(&chips, d, right - left) else { return 0 };
    let (foot, h) = (p.bottom(), 9 * d);
    let top = foot - h;
    let w = p.c.w as i64;
    p.tint((0, top, w, foot), BLACK, 0.82);
    p.tint((0, top, w, top + (d / 2).max(1)), PEE, 1.0);
    let y = top + 2 * d;
    for (n, (i, words, x)) in laid.iter().enumerate() {
        let (chip, x) = (&chips[*i], left + x);
        if s.stats.spot == Some(chip.stat) {
            p.tint((x - d, top + d, x + chip_width(chip, words, d) + d, foot - d / 2), RED, 1.0);
        }
        if n > 0 && chip.stat != Stat::Signal {
            let mid = x - BETWEEN * d / 4;
            p.tint((mid, top + 2 * d, mid + (d / 3).max(1), foot - 2 * d), GREY_LIGHT, 0.7);
        }
        let mut tx = x;
        if let Some(icon) = chip.icon {
            let cells: Vec<Cell> = icon.iter().enumerate().flat_map(|(cy, row)| row.bytes().enumerate().filter_map(move |(cx, b)| Some((cx as i64, cy as i64, ink(b, &s.stats)?, 1.0)))).collect();
            cells_at(p, (x, y), d, &cells, Shadow::None);
            tx += ICON_ROOM * d / 2;
        }
        p.text(words, tx, y, d, chip.col, None);
    }
    h
}

/// A video's credit, as the 80s' were: white with a black edge, flush left, a line each, its last line's foot at `foot`.
fn credit(p: &mut Paint, lines: &[String], x: i64, foot: i64) {
    if p.soft {
        return super::glow::credit(p, lines, x, foot);
    }
    let d = p.package();
    let pitch = 7 * d;
    let n = lines.len() as i64;
    for (i, line) in lines.iter().enumerate() {
        p.text(line, x, foot - 5 * d - (n - 1 - i as i64) * pitch, d, WHITE, Some(BLACK));
    }
}

/// Draws `s` on the whole of `c`.
pub(crate) fn draw(c: &mut Canvas, s: &Scene) {
    draw_with(c, s, None);
}

/// The same, its graphics (the LIVE box, the notice, the credit, the lower thirds and the bug) kept inside `graphics` (left, top,
/// width, height), as a broadcast keeps them to its title safe area (the Media Pimper's feed); the picture behind them out to the
/// edges.
pub(crate) fn draw_within(c: &mut Canvas, s: &Scene, graphics: (usize, usize, usize, usize)) {
    draw_with(c, s, Some(graphics));
}

fn draw_with(c: &mut Canvas, s: &Scene, graphics: Option<(usize, usize, usize, usize)>) {
    // On the Media Pimper's card, at its own size: polished (glow.rs).
    if super::glow::wanted(c) {
        return super::glow::draw(c, s, graphics);
    }
    if let Some(lines) = &s.slide {
        c.fill(SPACE);
        return slide(&mut Paint::on(c), lines);
    }
    if let Some(lines) = &s.stand_by {
        let mut p = Paint::on(c);
        stand_by(&mut p, lines);
        return overlay_bug(&mut p, s, 0);
    }
    if let Some(m) = s.making {
        let mut p = Paint::on(c);
        making(&mut p, m);
        return overlay_bug(&mut p, s, 0);
    }
    // The skater in his park, in 3D, at the scene's moment, with his HUD (skate/); the channel's own graphics over it.
    super::skate::paint(c, s, graphics);
    let mut p = match graphics {
        Some(inside) => Paint::within(c, inside),
        None => Paint::on(c),
    };
    overlay(&mut p, s);
    if let Some(w) = s.working {
        working(&mut p, w);
    }
}

/// The channel's graphics over the picture: the notice, the bottom line, the box over the sky, and in the bottom left the credit,
/// a lower third or the bug.
pub(super) fn overlay(p: &mut Paint, s: &Scene) {
    overlay_air(p, s);
    let line = overlay_line(p, s);
    overlay_corner(p, s, line);
    overlay_bug(p, s, line);
}

/// The package's parts, each by itself, so that the card can keep each while it's the same (glow.rs): the notice and the box over
/// the sky.
pub(super) fn overlay_air(p: &mut Paint, s: &Scene) {
    if let Some(words) = s.bar {
        notice(p, words);
    }
    if let Some(on) = &s.onair {
        onair(p, on);
    }
}

/// The bottom line, where there's room for it: how high it is. What's in the bottom left sits on it.
pub(super) fn overlay_line(p: &mut Paint, s: &Scene) -> i64 {
    bottom_line(p, s)
}

/// What has the bottom left while it's up, over a bottom line `line` high: the credit, or a lower third, or UP NEXT's call. The
/// bug steps aside for it, as a broadcast's does.
pub(super) fn overlay_corner(p: &mut Paint, s: &Scene, line: i64) {
    p.foot -= line;
    if let Some(lines) = &s.credit {
        let (x, foot) = (p.px(2.0), p.bottom() - 2 * p.package());
        credit(p, lines, x, foot);
    } else if let Some(card) = &s.lower {
        match s.call {
            Some(f) if card.bug => call(p, s, card, f),
            _ => lower(p, s, card),
        }
    }
    p.foot += line;
}

/// The bug, over a bottom line `line` high: in its corner while nothing else has it; and on the card, where it's in the bottom
/// right, clear of the band and the credit in the bottom left, while they're up too (badge.rs), at rest through UP NEXT's call,
/// where the set's leaps into the tab.
pub(super) fn overlay_bug(p: &mut Paint, s: &Scene, line: i64) {
    p.foot -= line;
    if (s.credit.is_none() && s.lower.is_none()) || super::fine::own_sizes() {
        bug(p, s);
    }
    p.foot += line;
}

/// A homage's credit, over its last picture: in the bottom left, over the bug the homage has, as the bumps draw it there.
pub(crate) fn credit_over(c: &mut Canvas, lines: &[String]) {
    // On the feed, where the graphics go (bumps.rs's `graphics_within`), over the bug as on the set.
    if let Some(inside) = super::bumps::graphics_box(c.w, c.h) {
        let mut p = Paint::within(c, inside);
        // In the package's face with a soft shadow, as the main program's credit is on the card (glow.rs): MTV set its videos'
        // credits in a plain sans.
        p.soft = super::fine::own_sizes();
        let d = p.package();
        let (x, foot) = (p.px(2.0), p.bottom() - 9 * d);
        return credit(&mut p, lines, x, foot);
    }
    let d = ((c.w as f32 / W).min(c.h as f32 / H) + 1e-4).floor().max(1.0) as i64;
    let mut p = Paint::on(c);
    let foot = p.c.h as i64 - 9 * d;
    credit(&mut p, lines, 2 * d, foot);
}

/// WE'LL BE RIGHT BACK's cream, and how its words sit.
pub(crate) const CREAM: Rgb = [246, 238, 220];

/// WE'LL BE RIGHT BACK, over a freeze frame: its lines stacked flush left in the upper left, under the LIVE box, a line a tenth
/// of the picture's height (a dot a dot, two at 200%), warm off-white with a soft dark shadow, and nothing behind them. A blank
/// line is left out.
pub(crate) fn right_back(c: &mut Canvas, lines: &[&str]) {
    let mut p = match super::bumps::graphics_box(c.w, c.h) {
        Some(inside) => Paint::within(c, inside),
        None => Paint::on(c),
    };
    let d = p.dots(1.0);
    let (x, top) = (p.px(9.0), p.py(FY + 1.0));
    let lines: Vec<&str> = lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    // The shadow: the letters again a dot down and to the right, nearly black, and a softer one past that, so that the words
    // read on whatever of the picture is behind them.
    let lit = |line: &str| -> Vec<(i64, i64)> { line.chars().enumerate().flat_map(|(i, ch)| glyph(ch).into_iter().enumerate().flat_map(move |(ry, row)| (0..3).filter(move |rx| row & (4 >> rx) != 0).map(move |rx| (i as i64 * 4 + rx, ry as i64)))).collect() };
    let shadows = [(d + (d / 2).max(1), 0.4), (d, 0.85)];
    for (k, line) in lines.iter().enumerate() {
        let y = top + k as i64 * 7 * d;
        // On the feed, smooth and in a station's bold, its shadows soft and nearer (fine.rs).
        if super::fine::fine() {
            super::fine::set_in(&super::fine::CARD, || super::fine::shadowed(&mut p, line, (x, y), d, CREAM, &[(1.5, 0.4), (1.0, 0.85)]));
            continue;
        }
        let dots = lit(line);
        for (off, a) in &shadows {
            // Each pixel once, however many dots' shadows fall on it.
            let mut done = std::collections::HashSet::new();
            for (cx, cy) in &dots {
                for ey in 0..d {
                    for ex in 0..d {
                        let (px, py) = (x + cx * d + ex + off, y + cy * d + ey + off);
                        if done.insert((px, py)) {
                            let under = p.get(px, py);
                            p.set(px, py, blend(under, BLACK, *a));
                        }
                    }
                }
            }
        }
        p.text(line, x, y, d, CREAM, None);
    }
}

/// The card ahead of a show, as 90s TV had them before its programs (THE FOLLOWING PROGRAM IS RATED...): white letters on black,
/// a line each, in the middle; the last, the rating, in a white box of its own, black on it.
pub(crate) fn slate(c: &mut Canvas, lines: &[&str]) {
    // On the feed, in a station's bold (fine.rs).
    super::fine::set_in(&super::fine::CARD, || slate_in(c, lines));
}

fn slate_in(c: &mut Canvas, lines: &[&str]) {
    c.fill(BLACK);
    let mut p = Paint::on(c);
    let (w, h) = (p.c.w as i64, p.c.h as i64);
    // On the feed, no wider than title safe (fine.rs).
    let room = super::bumps::graphics_box(p.c.w, p.c.h).map_or(w, |b| b.2 as i64);
    let d = lines.iter().map(|l| super::fine::fitted(l, p.dots(1.0), room - 4 * p.dots(1.0))).min().unwrap_or(p.dots(1.0));
    let n = lines.len() as i64;
    let pitch = 8 * d;
    let top = (h - (n * pitch - 3 * d)) / 2;
    for (i, line) in lines.iter().enumerate() {
        let (x, y) = ((w - text_width(line, d)) / 2, top + i as i64 * pitch);
        if i as i64 == n - 1 {
            p.tint((x - 2 * d, y - 2 * d, x + text_width(line, d) + 2 * d, y + 7 * d), WHITE, 1.0);
            p.text(line, x, y, d, BLACK, None);
        } else {
            p.text(line, x, y, d, WHITE, None);
        }
    }
}

/// A VHS tape's tracking going, over `still` (the picture as it was, BGRA): rows pushed sideways by a hash of the row and `n`, a
/// band of them torn and lighter, and the bottom rows' head-switching noise.
pub(crate) fn tracking(c: &mut Canvas, still: &[u8], n: u32) {
    let (w, h) = (c.w, c.h);
    if still.len() != w * h * 4 {
        return;
    }
    let noise = |a: u32, b: u32| {
        let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B) ^ n.wrapping_mul(0xC2B2_AE35);
        x ^= x >> 15;
        x = x.wrapping_mul(0x2C1B_3C6D);
        x ^ (x >> 12)
    };
    let band = (h as u32 * (2 + n * 3) / 8) as usize;
    let tall = (h / 6).max(2);
    for y in 0..h {
        let torn = (band..band + tall).contains(&y);
        let jolt = if torn { (noise(y as u32, 1) % (w as u32 / 6 + 2)) as i64 + 2 } else if y + h / 12 >= h { (noise(y as u32, 2) % 5) as i64 - 2 } else { (noise(y as u32 / 3, 3) % 3) as i64 - 1 };
        for x in 0..w {
            let from = (x as i64 - jolt).rem_euclid(w as i64) as usize;
            let at = (y * w + x) * 4;
            let mut px = [still[(y * w + from) * 4], still[(y * w + from) * 4 + 1], still[(y * w + from) * 4 + 2]];
            if torn {
                let lift = (noise(x as u32 / 2, y as u32) % 90) as u8;
                px = px.map(|v| v.saturating_add(lift / 2 + 30));
            }
            c.px[at..at + 4].copy_from_slice(&[px[0], px[1], px[2], 255]);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn live(level: f32) -> Scene {
        Scene { level, words: format!("{level}%"), ..Scene::default() }
    }

    pub(crate) fn at(px: &[u8], w: usize, x: usize, y: usize) -> Rgb {
        let i = (y * w + x) * 4;
        [px[i + 2], px[i + 1], px[i]]
    }

    pub(crate) fn drawn(s: &Scene, w: usize, h: usize) -> Vec<u8> {
        let mut px = vec![0; w * h * 4];
        draw(&mut Canvas { w, h, px: &mut px }, s);
        px
    }

    /// Where the HUD's sight glass is filled with the tank `level` full, on a set `w` by `h`: the pixels that are the pee's then and
    /// aren't with it empty, the number over it the same.
    fn filled(level: f32, w: usize, h: usize) -> Vec<(usize, usize)> {
        let at_level = |level: f32| drawn(&Scene { level, words: "50%".into(), ..Scene::default() }, w, h);
        let (some, none) = (at_level(level), at_level(0.0));
        (0..w * h).filter(|i| some[i * 4..i * 4 + 4] != none[i * 4..i * 4 + 4] && at(&some, w, i % w, i / w) == PEE).map(|i| (i % w, i / w)).collect()
    }

    #[test]
    fn the_hud_says_the_level_and_its_sight_glass_fills_to_it() {
        // The number: another level's another picture.
        assert_ne!(drawn(&live(29.0), 64, 48), drawn(&live(30.0), 64, 48));
        for (w, h) in [(64, 48), (85, 48), (128, 96), (170, 96)] {
            // The glass under it: filled in proportion to the level, to a column of it, from nothing.
            let full = filled(100.0, w, h);
            let d = (w / 64).min(h / 48);
            assert!(full.len() >= 20 * d * d, "{w}x{h}: {} pixels of it full", full.len());
            for level in [10.0, 29.0, 50.0, 75.0] {
                let part = filled(level, w, h).len() as f32 / full.len() as f32;
                assert!((part - level / 100.0).abs() < 0.04, "{w}x{h}: {part} of it at {level}%");
            }
            // In the top left, under the box over the sky, and clear of the bug's corner under it.
            let top = Paint::on(&mut Canvas { w, h, px: &mut vec![0; w * h * 4] }).py(FY) as usize;
            assert!(full.iter().all(|(x, y)| *x < w / 2 && *y >= top && *y < h * 2 / 3), "{w}x{h}: {:?} to {:?}", full.first(), full.last());
        }
        // At twice the size it's where it was, at twice the place, its rim no thicker: more detail, not bigger pixels.
        let (small, big) = (filled(29.0, 64, 48), filled(29.0, 128, 96));
        assert!(big.len() > 4 * small.len(), "{} against {}", big.len(), small.len());
        assert!(big[0].0.abs_diff(2 * small[0].0) <= 2 && big[0].1.abs_diff(2 * small[0].1) <= 2, "{:?} against {:?}", big[0], small[0]);
    }

    #[test]
    fn with_the_signal_lost_the_picture_is_grey() {
        // How many pixels have any color to them.
        let colored = |px: &[u8]| px.chunks(4).filter(|p| p[..3].iter().max().unwrap_or(&0) - p[..3].iter().min().unwrap_or(&0) > 30).count();
        for (w, h) in [(64, 48), (170, 96)] {
            let there = Scene { trend: Some(Trend::Up), ..live(57.0) };
            let lost = Scene { lost: true, aside: Aside(Some("LOST 2:10".into())), ..there.clone() };
            assert!(colored(&drawn(&there, w, h)) > 30, "{w}x{h}: {}", colored(&drawn(&there, w, h)));
            assert_eq!(colored(&drawn(&lost, w, h)), 0, "{w}x{h}: the park, him, the HUD and the bug");
        }
    }

    #[test]
    fn every_state_looks_different() {
        let base = live(61.0);
        let card = Card { kicker: None, line: "WASTE 71%".into(), bug: false };
        let up_next = Card { kicker: Some("UP NEXT".into()), bug: true, ..card.clone() };
        let bug = |bug: Bug| Scene { bug, ..base.clone() };
        let mut looks = vec![
            base.clone(),
            Scene { full: true, level: 94.0, ..base.clone() },
            Scene { lost: true, ..base.clone() },
            Scene { lost: true, aside: Aside(Some("LOST 2:10".into())), ..base.clone() },
            Scene { small: Some("FLUSH!".into()), level: 4.0, ..base.clone() },
            // The tour's other tanks.
            Scene { fill: Fill::Waste, small: Some("WASTE".into()), ..base.clone() },
            Scene { fill: Fill::Water, small: Some("DRINK".into()), ..base.clone() },
            Scene { fill: Fill::Water, ..base.clone() },
            Scene { bar: Some("SEE SETTINGS"), ..base.clone() },
            Scene { crossed: true, ..base.clone() },
            Scene { pass: Some(12), ..base.clone() },
            Scene { drop: Some(2), ..base.clone() },
            Scene { trend: Some(Trend::Up), ..base.clone() },
            Scene { trend: Some(Trend::Down), ..base.clone() },
            Scene { onair: Some(OnAir { words: "LIVE".into(), tone: Tone::Live, dot: true }), ..base.clone() },
            Scene { onair: Some(OnAir { words: "LIVE".into(), tone: Tone::Live, dot: false }), ..base.clone() },
            Scene { onair: Some(OnAir { words: "TAPE DELAY".into(), tone: Tone::Delay, dot: false }), ..base.clone() },
            Scene { onair: Some(OnAir { words: "LOS".into(), tone: Tone::Lost, dot: false }), ..base.clone() },
            Scene { lower: Some(card.clone()), ..base.clone() },
            Scene { lower: Some(Card { kicker: Some("UP NEXT".into()), ..card.clone() }), ..base.clone() },
            Scene { lower: Some(up_next.clone()), ..base.clone() },
            Scene { credit: Some(vec!["DIRE STRAINS".into(), "PEE FOR NOTHING".into()]), ..base.clone() },
            Scene { slide: Some(["TECHNICAL".into(), "DIFFICULTIES".into()]), ..base.clone() },
            // What the bug does with the channel, and its dress.
            bug(Bug { rise: Some(3), ..Bug::default() }),
            bug(Bug { flush: Some(7), ..Bug::default() }),
            bug(Bug { back: Some((0, false)), ..Bug::default() }),
            bug(Bug { back: Some((0, true)), ..Bug::default() }),
            bug(Bug { season: Some(Season::Santa), ..Bug::default() }),
            bug(Bug { season: Some(Season::Pumpkin), ..Bug::default() }),
            // The mystery ship: on its way in, its beam on with the sample half way up, and its beam off.
            Scene { ufo: Some(3), ..base.clone() },
            Scene { ufo: Some(8), ..base.clone() },
            Scene { ufo: Some(UFO_TAKEN), ..base.clone() },
        ];
        // UP NEXT's call, a frame at a time (its last is the card, above).
        looks.extend((0..CALL_FRAMES - 1).map(|f| Scene { lower: Some(up_next.clone()), call: Some(f), ..base.clone() }));
        // Each of the bug's moves, a frame of it that's no other look.
        let moves = [(Move::Shine, 2), (Move::Flip, 3), (Move::Fill, 5), (Move::Hop, 3), (Move::Float, 2), (Move::Skins, 1), (Move::Drip, 0), (Move::WalkOff, 5), (Move::Headbang, 0)];
        looks.extend(moves.map(|mv| bug(Bug { mv: Some(mv), ..Bug::default() })));
        // And the skater a few seconds on.
        looks.push(Scene { skate: super::super::skate::Moment { ms: base.skate.ms + 4_000, ..Default::default() }, ..base.clone() });
        let pictures: Vec<Vec<u8>> = looks.iter().map(|s| drawn(s, 85, 48)).collect();
        for (i, a) in pictures.iter().enumerate() {
            for (j, b) in pictures.iter().enumerate().skip(i + 1) {
                assert!(a != b, "{i} and {j}: {:?} and {:?}", looks[i], looks[j]);
            }
        }
        let has = |px: &[u8], c: Rgb| px.chunks(4).any(|p| [p[2], p[1], p[0]] == c);
        assert!(has(&pictures[1], AMBER) && !has(&pictures[0], AMBER), "nearly full: the sight glass is amber");
        // The same scene's the same picture, drawn again.
        let last = looks.len() - 1;
        assert!(drawn(&looks[last], 85, 48) == pictures[last]);
    }

    #[test]
    fn the_bug_steps_aside_for_a_band_or_a_credit() {
        let plain = drawn(&live(40.0), 85, 48);
        let white = |px: &[u8]| (40..48).flat_map(|y| (12..22).map(move |x| (x, y))).filter(|(x, y)| at(px, 85, *x, *y)[0] > 200).count();
        assert!(white(&plain) > 10, "the bug");
        let banded = drawn(&Scene { lower: Some(Card { kicker: None, line: "DRINK 73%".into(), bug: false }), ..live(40.0) }, 85, 48);
        assert!(at(&banded, 85, 40, 47)[0] < 60, "the band's black under its words");
        assert_eq!(at(&banded, 85, 1, 40), RED, "its red rule");
    }

    /// Every UP NEXT there is, in every language: its kicker and its line.
    fn every_up_next() -> Vec<Card> {
        use crate::lang::ptv as p;
        let titles = [p::SHOW_NEWS, p::SHOW_METAL, p::SHOW_THRONE, p::SHOW_CRIB, p::SHOW_BREAK, p::SHOW_IDENT, p::SHOW_HOMAGE];
        (0..crate::lang::LANGUAGES.len()).flat_map(|l| titles.map(|t| Card { kicker: Some(p::UP_NEXT.of(l).into()), line: t.of(l).into(), bug: true })).collect()
    }

    #[test]
    fn the_bug_calls_up_next_and_its_last_frame_is_the_card() {
        for (w, h) in [(85, 48), (107, 60), (128, 72), (170, 96), (64, 48)] {
            for card in every_up_next() {
                let at_rest = drawn(&live(61.0), w, h);
                let still = drawn(&Scene { lower: Some(card.clone()), ..live(61.0) }, w, h);
                let frames: Vec<Vec<u8>> = (0..CALL_FRAMES).map(|f| drawn(&Scene { lower: Some(card.clone()), call: Some(f), ..live(61.0) }, w, h)).collect();
                assert_eq!(frames.last(), Some(&still), "{w}x{h} {}: its last frame is the card, pixel for pixel", card.line);
                // A picture each, each a new one, from the bug at rest to the card.
                for (f, pair) in std::iter::once(&at_rest).chain(&frames).collect::<Vec<_>>().windows(2).enumerate() {
                    assert_ne!(pair[0], pair[1], "{w}x{h} {}: frame {f}", card.line);
                }
                // And it's all in the bottom left: the tab's rows and down, from the left to the band's or the tab's end.
                let mut c = vec![0u8; w * h * 4];
                let l = Third::of(&Paint::on(&mut Canvas { w, h, px: &mut c }), &card);
                for frame in &frames {
                    for y in 0..h as i64 {
                        for x in 0..w as i64 {
                            if y < l.tab || x >= l.right.max(l.tab_right) {
                                assert_eq!(at(frame, w, x as usize, y as usize), at(&at_rest, w, x as usize, y as usize), "{w}x{h} {}: ({x}, {y})", card.line);
                            }
                        }
                    }
                }
                assert!(l.tab_right <= w as i64 + 1 && l.tab >= 0, "{w}x{h} {}: the tab's in the picture", card.line);
            }
        }
    }

    #[test]
    fn up_next_has_the_bug_in_its_tab_and_reads_at_the_smallest_size() {
        for (w, h) in [(64, 48), (85, 48), (170, 96)] {
            let mut c = vec![0u8; w * h * 4];
            for card in every_up_next() {
                let px = drawn(&Scene { lower: Some(card.clone()), ..live(61.0) }, w, h);
                let l = Third::of(&Paint::on(&mut Canvas { w, h, px: &mut c }), &card);
                let d = l.d as usize;
                // The bug, solid white on the red tab, a dot down from its top: its P's top row, and the gap in its bowl.
                for (cx, cy, col) in [(0, 0, WHITE), (2, 0, WHITE), (1, 1, RED), (4, 2, WHITE), (6, 3, RED)] {
                    assert_eq!(at(&px, w, l.x as usize + cx * d, (l.tab + l.d) as usize + cy * d), col, "{w}x{h} {}: ({cx}, {cy})", card.line);
                }
                // Then the kicker, three dots on, white letters on red; and the tab sits on a band at least as long.
                assert!(l.kx >= l.x + 13 * l.d && l.right > l.tab_right, "{w}x{h} {}", card.line);
                let kicker = (l.kx..l.tab_right).filter(|x| at(&px, w, *x as usize, l.ky as usize) == WHITE).count();
                assert!(kicker > 3, "{w}x{h} {}: the kicker", card.line);
                assert!(l.tab_right <= w as i64, "{w}x{h} {}: {} wide", card.line, l.tab_right);
            }
        }
        // Without the bug, a lower third's as it was.
        let plain = Card { kicker: Some("UP NEXT".into()), line: "PTV NEWS".into(), bug: false };
        let px = drawn(&Scene { lower: Some(plain), ..live(61.0) }, 85, 48);
        assert_eq!((at(&px, 85, 40, 33), at(&px, 85, 41, 33), at(&px, 85, 12, 34)), (RED, at(&drawn(&live(61.0), 85, 48), 85, 41, 33), WHITE), "its tab to 41, its kicker at 12");
    }

    /// The bug's picture at 85 by 48, as `s` has it, and the corner it's in: what of the picture's outside it.
    fn corner(px: &[u8]) -> Vec<Rgb> {
        (0..48).flat_map(|y| (0..85).map(move |x| (x, y))).filter(|(x, y)| *x >= 46 || *y < 30).map(|(x, y)| at(px, 85, x, y)).collect()
    }

    #[test]
    fn each_of_the_bugs_moves_moves_it_and_keeps_to_its_corner() {
        let moves = [Move::Shine, Move::Flip, Move::Fill, Move::Hop, Move::Float, Move::Skins, Move::Drip, Move::WalkOff, Move::Headbang, Move::Worm];
        for level in [8.0, 61.0, 100.0] {
            let rest = drawn(&live(level), 85, 48);
            for mv in moves {
                let lengths = mv.lengths(level);
                let pictures: Vec<Vec<u8>> = (0..lengths.len()).map(|f| drawn(&Scene { bug: Bug { mv: Some((mv, f as u8)), ..Bug::default() }, ..live(level) }, 85, 48)).collect();
                assert_ne!(pictures[0], rest, "{mv:?} at {level}: it moves at once");
                // Each frame a new picture, but where it's walked off the edge, or nodded back as it was.
                for (f, pair) in pictures.windows(2).enumerate() {
                    assert!(pair[0] != pair[1] || mv == Move::WalkOff || (mv == Move::Headbang && f % 2 == 0), "{mv:?} at {level}: frames {f} and {}", f + 1);
                }
                for (f, px) in pictures.iter().enumerate() {
                    assert_eq!(corner(px), corner(&rest), "{mv:?} at {level}, frame {f}: never out of its corner");
                }
                // A few seconds at most, and most of it under three: rare and short, as people put up with. The partnership's a
                // quarter of a minute, and the rarest.
                let long: i64 = lengths.iter().sum();
                assert!(long <= match mv { Move::WalkOff => 6_000, Move::Worm => 15_000, _ => 2_700 }, "{mv:?}: {long} ms");
            }
        }
        // The flip's other side is the level as the HUD says it; filling stops at the level.
        let back = drawn(&Scene { bug: Bug { mv: Some((Move::Flip, 3)), ..Bug::default() }, ..live(61.0) }, 85, 48);
        assert!(back.chunks(4).filter(|p| [p[2], p[1], p[0]] == PEE).count() > 20, "61% in pee");
        let pee = |level: f32| drawn(&Scene { bug: Bug { mv: Some((Move::Fill, 9)), ..Bug::default() }, ..live(level) }, 85, 48).chunks(4).skip(40 * 85).filter(|p| [p[2], p[1], p[0]] == PEE).count();
        assert!(pee(100.0) > pee(30.0), "fuller, more of the P");
        assert_eq!((fill_rows(0.0), fill_rows(61.0), fill_rows(100.0)), (1, 4, 6));
        assert_eq!(Move::Fill.lengths(61.0).len(), 6);
    }

    #[test]
    fn the_mystery_ship_and_the_iss_leave_the_bug_its_corner_and_each_step_is_a_picture() {
        // The bug's corner at 85 by 48 (look at `corner`, the other way round): what of the picture is the bug's.
        let bugs = |px: &[u8]| -> Vec<Rgb> { (36..48).flat_map(|y| (0..30).map(move |x| (x, y))).map(|(x, y)| at(px, 85, x, y)).collect() };
        for level in [8.0, 61.0, 100.0] {
            let rest = drawn(&live(level), 85, 48);
            // The ship: in the picture from its fourth step to its fifteenth (it comes in from past the edge of a set this wide,
            // and leaves past the other), most of its steps a picture of their own (its sample's too small to show on its way up
            // the beam, at this size); its beam on, and off; and never in the bug's corner.
            let ship: Vec<Vec<u8>> = (0..UFO_STEPS.len() as u8 - 1).map(|k| drawn(&Scene { ufo: Some(k), ..live(level) }, 85, 48)).collect();
            let away: Vec<usize> = (0..ship.len()).filter(|k| ship[*k] == rest).collect();
            let held: Vec<usize> = (1..ship.len()).filter(|k| ship[*k] == ship[*k - 1]).collect();
            assert!(away.iter().all(|k| !(3..15).contains(k)) && held.len() <= 6, "the ship at {level}: out of the picture at {away:?}, as the step before at {held:?}");
            assert!(ship[6] != ship[5] && ship[10] != ship[9], "the ship at {level}: its beam");
            assert!(ship.iter().all(|px| bugs(px) == bugs(&rest)), "the ship at {level}: the bug's corner");
            // The ISS: a light across the top of the sky, a step at a time, in from past one edge and out past the other; over the
            // bug's corner, its light on the bug and nowhere else there.
            let pass: Vec<Vec<u8>> = (0..PASS_STEPS).map(|k| drawn(&Scene { pass: Some(k), ..live(level) }, 85, 48)).collect();
            let away: Vec<usize> = (0..pass.len()).filter(|k| pass[*k] == rest).collect();
            let held: Vec<usize> = (1..pass.len()).filter(|k| pass[*k] == pass[*k - 1]).collect();
            assert!(away.iter().all(|k| !(1..pass.len() - 1).contains(k)) && held.iter().all(|k| !(2..pass.len() - 1).contains(k)), "the pass at {level}: out of the picture at {away:?}, as the step before at {held:?}");
            for px in &pass {
                assert!(bugs(px).iter().zip(bugs(&rest)).all(|(a, b)| *a == b || *a == SHEEN), "the pass at {level}: the bug's corner");
            }
        }
        // Gone off the picture by its last step, at every size.
        for (w, h) in [(64, 48), (85, 48), (170, 96)] {
            assert_eq!(drawn(&Scene { ufo: Some(UFO_STEPS.len() as u8 - 1), ..live(30.0) }, w, h), drawn(&live(30.0), w, h), "{w}x{h}");
        }
    }

    #[test]
    fn the_arrow_by_the_number_is_a_tickers_and_not_with_the_signal_lost() {
        // The HUD's arrows (skate/hud.rs's): green up, red down.
        const TICK_UP: Rgb = [70, 226, 96];
        const TICK_DOWN: Rgb = [236, 56, 56];
        let has = |px: &[u8], c: Rgb| px.chunks(4).any(|p| [p[2], p[1], p[0]] == c);
        for (w, h) in [(64, 48), (85, 48), (170, 96)] {
            let up = drawn(&Scene { trend: Some(Trend::Up), ..live(57.0) }, w, h);
            let down = drawn(&Scene { trend: Some(Trend::Down), ..live(57.0) }, w, h);
            assert!(has(&up, TICK_UP) && !has(&up, TICK_DOWN) && has(&down, TICK_DOWN), "{w}x{h}");
            // A hundred percent and its arrow still fit in the picture's left, clear of the skater.
            let full = Scene { trend: Some(Trend::Up), ..live(100.0) };
            let px = drawn(&Scene { words: "100%".into(), ..full }, w, h);
            let p = Paint::on(&mut Canvas { w, h, px: &mut vec![0; w * h * 4] }).px(W / 2.0);
            assert!((0..h).all(|y| (p..w as i64).all(|x| at(&px, w, x as usize, y) != TICK_UP)), "{w}x{h}");
        }
        // Lost, there's none: the arrow would be grey, and says nothing.
        let lost = Scene { trend: Some(Trend::Up), lost: true, ..live(57.0) };
        assert_eq!(drawn(&lost, 85, 48), drawn(&Scene { trend: None, ..lost.clone() }, 85, 48));
    }

    /// The bottom line, filled in as long as it can be said.
    fn longest_stats() -> Stats {
        Stats { waste: Some(100), drink: Some(100), processor: Some((8, Span::Hours(99))), signal: Some(false), flush: Some(Flush::Ago(Span::Hours(99))), miles: None, clock: Some(23 * 60 + 59), spot: Some(Stat::Processor) }
    }

    /// `s` as the Media Pimper's card draws it, its graphics in title safe.
    fn on_the_card(s: &Scene) -> Vec<u8> {
        let mut px = vec![0; 640 * 480 * 4];
        super::super::fine::drawing(None, || draw_within(&mut Canvas { w: 640, h: 480, px: &mut px }, s, (64, 48, 512, 384)));
        px
    }

    #[test]
    fn the_bottom_line_is_the_cards_alone_and_the_bottom_left_sits_on_it() {
        let plain = live(57.0);
        let lined = Scene { stats: longest_stats(), ..plain.clone() };
        assert!(lined != plain && lined.same_on_a_set(&plain) && !Scene { level: 58.0, ..lined.clone() }.same_on_a_set(&plain));
        // A set has no room for it, at any size: the same picture, which isn't another to send.
        for (w, h) in [(64, 48), (85, 48), (107, 60), (128, 96), (170, 96)] {
            assert_eq!(drawn(&lined, w, h), drawn(&plain, w, h), "{w}x{h}");
        }
        // On the card, a band right across along the foot of title safe, and the bug lifted onto it (its rows: last, below).
        let (a, b) = (on_the_card(&plain), on_the_card(&lined));
        assert_ne!(a, b);
        for x in [2, 637] {
            // Its glass, the package's dark blue, over the picture.
            let (plain, band) = (at(&a, 640, x, 420), at(&b, 640, x, 420));
            assert!(band != plain && band[2] > band[0] && band.iter().all(|v| *v < 130), "out to the edges: {band:?} over {plain:?} at {x}");
        }
        // In every language, said as long as it can be, it fits title safe, the other tanks', the processor's and the flush's at
        // least; as it's usually said, all five, the time and the signal at the right end.
        let d = 4;
        let usual = Stats { waste: Some(81), drink: Some(67), processor: Some((16, Span::Hours(5))), signal: Some(true), flush: Some(Flush::Ago(Span::Hours(3))), miles: None, clock: Some(16 * 60 + 40), spot: None };
        super::super::fine::drawing(None, || {
            for language in 0..crate::lang::LANGUAGES.len() {
                for (stats, least) in [(longest_stats(), 4), (usual.clone(), 5)] {
                    let ch = chips(&stats, language);
                    let laid = line_up(&ch, d, 512).unwrap_or_else(|| panic!("{}", crate::lang::LANGUAGES[language].code));
                    assert!(laid.len() >= least, "{}: {laid:?}", crate::lang::LANGUAGES[language].code);
                    for (i, words, x) in laid {
                        assert!(x >= 0 && x + chip_width(&ch[i], &words, d) <= 512, "{words}");
                    }
                }
            }
        });
        // And laid out as the card has it, polished (glow.rs): the same, in its own face.
        super::super::fine::drawing(None, || {
            for language in 0..crate::lang::LANGUAGES.len() {
                for (stats, least) in [(longest_stats(), 4), (usual.clone(), 5)] {
                    let ch = chips(&stats, language);
                    let (cap, laid) = super::super::glow::line_up(&ch, d, 512).unwrap_or_else(|| panic!("{}", crate::lang::LANGUAGES[language].code));
                    assert!(laid.len() >= least && cap >= 13.0, "{}: {cap} {laid:?}", crate::lang::LANGUAGES[language].code);
                    for (i, words, x) in laid {
                        assert!(x >= 0 && x + super::super::glow::chip_width(&ch[i], &words, d, cap) <= 512, "{words}");
                    }
                }
            }
        });
        // The reading a lower third's saying is lit, in the package's light blue.
        let lit = on_the_card(&Scene { stats: Stats { spot: Some(Stat::Waste), ..longest_stats() }, ..plain.clone() });
        let blue = |px: &[u8]| (400..432).flat_map(|y| (64..576).map(move |x| (x, y))).map(|(x, y)| at(px, 640, x, y)).filter(|c| c[2] > 150 && i32::from(c[2]) > i32::from(c[0]) + 70).count();
        assert!(blue(&lit) > 100 && blue(&lit) != blue(&b), "{} {}", blue(&lit), blue(&b));
        // With nothing to say, no line.
        assert_eq!(on_the_card(&Scene { stats: Stats::default(), ..plain.clone() }), a);
        // The bug, in the bottom right on the card (badge.rs), on the band: its rows, where the picture differs from the same with it
        // walked off. Last, as a move brings its color in.
        let gone = |s: &Scene| on_the_card(&Scene { bug: Bug { mv: Some((Move::WalkOff, 12)), ..Bug::default() }, ..s.clone() });
        let rows = |px: &[u8], none: &[u8]| {
            let ys: Vec<usize> = (0..480).filter(|y| (440..640).any(|x| at(px, 640, x, *y) != at(none, 640, x, *y))).collect();
            (ys.first().copied().unwrap_or(0), ys.last().copied().unwrap_or(0))
        };
        let ((at_top, at_foot), (lifted_top, lifted_foot)) = (rows(&a, &gone(&plain)), rows(&b, &gone(&lined)));
        // Lifted by the band's height, which is the package's (5 px a dot on 480 lines).
        assert!(at_foot >= 420 && at_top >= 360 && lifted_foot + 24 <= at_foot && lifted_top >= 320, "{at_top}..{at_foot}, lifted {lifted_top}..{lifted_foot}");
    }

    #[test]
    fn on_the_card_the_hud_keeps_out_of_the_bugs_corner() {
        // The HUD with as little on it as it ever has, and as much (the tank's number, its arrow, a drop, its small line; the
        // session's score, BANKED), over the same moment of the skater's.
        let little = Scene { level: 0.0, words: "0%".into(), ..Scene::default() };
        let score = super::super::skate::Moment { score: 88_888_888, banked: Some((88_888_888, 0)), ..Default::default() };
        let much = Scene { level: 100.0, words: "100%".into(), small: Some("FLUSH!".into()), trend: Some(Trend::Up), drop: Some(2), skate: score, ..Scene::default() };
        let (l, t, r, f) = super::super::fine::drawing(None, || super::super::fine::bug_corner(480, (64 + 512, 48 + 384))).expect("the card has one");
        // With the bottom line under it, the bug's lifted the band's height.
        for (stats, lift) in [(Stats::default(), 0), (longest_stats(), 9 * 4)] {
            let (a, b) = (on_the_card(&Scene { stats: stats.clone(), ..little.clone() }), on_the_card(&Scene { stats, ..much.clone() }));
            assert_ne!(a, b);
            for y in t - lift..f {
                for x in l..r {
                    assert_eq!(at(&a, 640, x as usize, y as usize), at(&b, 640, x as usize, y as usize), "({x}, {y}), the bug's corner from ({l}, {}) to ({r}, {f})", t - lift);
                }
            }
        }
    }

    #[test]
    fn what_the_signal_lost_says_under_the_level_is_never_a_reason_for_a_picture() {
        let a = Scene { lost: true, aside: Aside(Some("LOST 0:10".into())), ..live(13.0) };
        let b = Scene { aside: Aside(Some("PAUSED".into())), ..a.clone() };
        assert_eq!(a, b);
        assert_ne!(drawn(&a, 64, 48), drawn(&b, 64, 48), "but it's in the picture when it's drawn");
        // What's `small` comes first: FLUSH! and the tour's names aren't pushed out.
        let small = Scene { small: Some("WASTE".into()), ..a.clone() };
        assert_eq!(drawn(&small, 64, 48), drawn(&Scene { aside: Aside(None), ..small.clone() }, 64, 48));
    }

    #[test]
    fn the_rating_and_the_slide_say_their_lines_at_every_size() {
        for (w, h) in [(64, 48), (85, 48), (107, 60), (128, 96), (170, 96), (3, 2)] {
            let mut px = vec![0; w * h * 4];
            slate(&mut Canvas { w, h, px: &mut px }, &["THE FOLLOWING", "PROGRAM IS", "RATED P"]);
            if w >= 64 {
                let white = px.chunks(4).filter(|p| [p[2], p[1], p[0]] == WHITE).count();
                let black = px.chunks(4).filter(|p| [p[2], p[1], p[0]] == BLACK).count();
                assert!(white > 60 && black > white, "{w}x{h}: {white} white");
            }
            let slid = drawn(&Scene { slide: Some(["TECHNICAL".into(), "DIFFICULTIES".into()]), ..live(40.0) }, w, h);
            assert_eq!(slid.len(), w * h * 4);
        }
        // The boxed line has room, in every language, at the smallest size.
        use crate::lang::ptv as t;
        for l in 0..crate::lang::LANGUAGES.len() {
            for id in [t::RATED_3, t::DISCRETION_4] {
                assert!(text_width(id.of(l), 1) + 4 <= W as i64, "{}", id.of(l));
            }
        }
    }

    #[test]
    fn the_bug_does_what_the_channel_does() {
        let rest = drawn(&live(61.0), 85, 48);
        let bug = |px: &[u8]| (38..48).flat_map(|y| (8..30).map(move |x| (x, y))).map(|(x, y)| at(px, 85, x, y)).collect::<Vec<Rgb>>();
        let looks = [
            ("filling", Scene { bug: Bug { rise: Some(3), ..Bug::default() }, ..live(61.0) }),
            ("crossed", Scene { crossed: true, ..live(61.0) }),
            ("lost", Scene { lost: true, ..live(61.0) }),
            ("flushed", Scene { bug: Bug { flush: Some(7), ..Bug::default() }, ..live(61.0) }),
            ("back", Scene { bug: Bug { back: Some((0, false)), ..Bug::default() }, ..live(61.0) }),
            ("out of the drain", Scene { bug: Bug { back: Some((0, true)), ..Bug::default() }, ..live(61.0) }),
            ("santa", Scene { bug: Bug { season: Some(Season::Santa), ..Bug::default() }, ..live(61.0) }),
            ("pumpkin", Scene { bug: Bug { season: Some(Season::Pumpkin), ..Bug::default() }, ..live(61.0) }),
        ];
        let mut seen = vec![bug(&rest)];
        for (what, s) in &looks {
            let b = bug(&drawn(s, 85, 48));
            assert!(!seen.contains(&b), "{what}");
            seen.push(b);
        }
        // Filling with the tank: pee from the P's foot up, as many rows as it's had.
        let rows = |n: u8| bug(&drawn(&Scene { bug: Bug { rise: Some(n), ..Bug::default() }, ..live(61.0) }, 85, 48)).iter().filter(|c| **c == PEE).count();
        assert!(rows(1) < rows(2) && rows(2) < rows(4));
        // Lost, it's grey and has no shadow: darker than at rest, and nothing as dark as a shadow under it.
        let lost = drawn(&Scene { lost: true, ..live(61.0) }, 85, 48);
        assert!(at(&lost, 85, 12, 40)[0] < at(&rest, 85, 12, 40)[0] && at(&lost, 85, 13, 41) == at(&drawn(&Scene { lost: true, bug: Bug { flush: Some(7), ..Bug::default() }, ..live(61.0) }, 85, 48), 85, 13, 41));
        // The ISS going over lights the cells under it, left to right: the P, then the t, then the v.
        let lit = |step: u8| bug(&drawn(&Scene { pass: Some(step), ..live(61.0) }, 85, 48)).iter().position(|c| *c == SHEEN);
        let (p, t, v) = (lit(5), lit(6), lit(8));
        assert!(p.is_some() && t.is_some() && v.is_some() && lit(20).is_none(), "{p:?} {t:?} {v:?}");
        // Down the drain and back: its frames, a flush's three seconds.
        assert_eq!([0, 550, 600, 700, 2399, 2400, 2550, 2700, 2900, 5000].map(flushing), [0, 5, 6, 6, 7, 10, 11, 12, 13, 13]);
    }

    #[test]
    fn it_draws_at_any_size_with_more_detail_not_bigger_pixels() {
        for (w, h) in [(64, 48), (80, 60), (96, 72), (112, 84), (128, 96), (85, 48), (107, 60), (170, 96), (3, 2), (1, 1), (256, 256)] {
            let busy = Scene {
                bubbles: true,
                small: Some("FLUSH!".into()),
                bar: Some("SEE SETTINGS"),
                crossed: true,
                pass: Some(PASS_STEPS - 1),
                drop: Some(4),
                trend: Some(Trend::Down),
                bug: Bug { mv: Some((Move::Drip, 1)), ..Bug::default() },
                onair: Some(OnAir { words: "TAPE DELAY".into(), tone: Tone::Delay, dot: true }),
                lower: Some(Card { kicker: Some("UP NEXT".into()), line: "HEADBANGERS BOWL".into(), bug: true }),
                call: Some(4),
                ..live(50.0)
            };
            let px = drawn(&busy, w, h);
            assert_eq!(px.len(), w * h * 4);
            // The mystery ship at each part of its visit, and the picture grey, nearly full, with its line under the level.
            for ufo in [0, 8, 16] {
                assert_eq!(drawn(&Scene { ufo: Some(ufo), aside: Aside(Some("LOST 9:50".into())), small: None, lost: true, full: true, ..busy.clone() }, w, h).len(), w * h * 4);
            }
            let px = drawn(&Scene { credit: Some(vec!["A".into(), "B".into(), "C".into(), "D".into()]), ..busy }, w, h);
            assert_eq!(px.len(), w * h * 4);
            let mut over = vec![0; w * h * 4];
            credit_over(&mut Canvas { w, h, px: &mut over }, &["DIRE STRAINS".into()]);
            let mut glitched = vec![0; w * h * 4];
            tracking(&mut Canvas { w, h, px: &mut glitched }, &px, 1);
        }
        // A bigger picture has more in it (the HUD's glass at twice the size is `the_hud_says_the_level_and_its_sight_glass_fills_to_it`'s).
        let colors = |px: &[u8]| px.chunks(4).map(|p| [p[0], p[1], p[2]]).collect::<std::collections::HashSet<_>>().len();
        assert!(colors(&drawn(&live(29.0), 112, 84)) >= colors(&drawn(&live(29.0), 64, 48)) - 2);
    }

    #[test]
    fn right_back_is_cream_letters_in_the_upper_left_with_a_shadow_and_a_blank_line_left_out() {
        for (w, h) in [(64, 48), (85, 48), (128, 96), (3, 2)] {
            let mut px = drawn(&live(40.0), w, h);
            right_back(&mut Canvas { w, h, px: &mut px }, &["WE'LL", "BE", "RIGHT", "BACK."]);
            assert_eq!(px.len(), w * h * 4);
        }
        let mut px = drawn(&live(40.0), 64, 48);
        let before = px.clone();
        right_back(&mut Canvas { w: 64, h: 48, px: &mut px }, &["WE'LL", "BE", "RIGHT", "BACK."]);
        let cream = |px: &[u8], y0: usize, y1: usize| (y0..y1).flat_map(|y| (0..64).map(move |x| (x, y))).filter(|(x, y)| at(px, 64, *x, *y) == CREAM).count();
        assert!(cream(&px, 0, 24) > 30 && cream(&px, 35, 48) == 0, "up top, flush left");
        assert!((0..32).all(|x| at(&px, 64, x, 2) == at(&before, 64, x, 2)), "and under the LIVE box, not over it");
        let darker = px.chunks(4).zip(before.chunks(4)).filter(|(a, b)| a[..3].iter().map(|v| u32::from(*v)).sum::<u32>() < b[..3].iter().map(|v| u32::from(*v)).sum::<u32>()).count();
        assert!(darker > 20, "the shadow: {darker}");
        let mut three = drawn(&live(40.0), 64, 48);
        right_back(&mut Canvas { w: 64, h: 48, px: &mut three }, &["BE", "RIGHT", "BACK,", " "]);
        assert!(cream(&three, 0, 48) < cream(&px, 0, 48));
    }

    #[test]
    fn tracking_pushes_rows_about_and_keeps_the_picture() {
        let still = drawn(&live(40.0), 85, 48);
        let mut a = vec![0; still.len()];
        let mut b = vec![0; still.len()];
        tracking(&mut Canvas { w: 85, h: 48, px: &mut a }, &still, 0);
        tracking(&mut Canvas { w: 85, h: 48, px: &mut b }, &still, 1);
        assert!(a != still && b != still && a != b);
        let same = a.chunks(4).zip(still.chunks(4)).filter(|(x, y)| x == y).count();
        assert!(same > still.len() / 4 / 3, "still the picture, mostly: {same}");
    }

    #[test]
    fn every_word_it_says_has_letters() {
        for word in ["0123456789%", "LOS", "FLUSH!", "??", "...", "OFF", "SEE SETTINGS", "WASTE", "DRINK", "'\"#+><&=*"] {
            for ch in word.chars().filter(|c| *c != ' ') {
                assert_ne!(glyph(ch), [0; 5], "{ch}");
            }
        }
        assert!(text_width("SEE SETTINGS", 1) + 6 <= W as i64);
        assert!(fits("WE'LL BE #1 +2%>") && !fits("SEVENTEEN LETTERS") && !fits("LOWER case"));
    }

    #[test]
    fn the_new_glyphs_are_each_their_own() {
        let new = ['\'', '"', '#', '+', '>', '<', '&', '=', '*'];
        let old: Vec<char> = ('A'..='Z').chain('0'..='9').chain("$.,:/?%!;()_-[]".chars()).collect();
        for (i, a) in new.iter().enumerate() {
            assert_ne!(glyph(*a), [0; 5], "{a}");
            for b in new[i + 1..].iter().chain(&old) {
                assert_ne!(glyph(*a), glyph(*b), "{a} and {b}");
            }
        }
    }
}
