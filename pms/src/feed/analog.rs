//! Which signal a broadcast feed comes in through, the Media Pimper's choice (config.rs's `pimper_signal`, the settings' TV page
//! and the card's View menu): today's subtle one (signal.rs), the one there's always been and the usual; or the composite signal
//! (composite.rs), colour on its subcarrier and taken apart again by one of the decoders a tuner card of the day had, a notch
//! (the Bt878's, 1998) or a comb (the 2000s'). The console's feed, on its component cable (component.rs), has none of them.
//!
//! A feed's `Chain` goes the way the setting says, each time it's drawn, and draws the composite signal on the graphics card where
//! it can (composite/gpu.rs), on the processor where it can't. It's drawn on the card's own clock, 60 times a second whatever the
//! channel's rate (thread.rs), and each output frame is a field's time: the composite signal's raster changes with every one even
//! while the screen holds still, its fields going through NTSC's four-field sequence by the clock's own count (composite.rs's
//! `parities`), so the dots crawl as they did on a set; a still screen's four rasters are each made once, and take turns. Today's
//! signal has nothing in it that changes with time: a still screen's raster would be the same to the byte each time, so it's
//! kept, not made again, and not put up again (60 a second in effect).
//!
//! Only the twin that draws is kept: the processor's (~9 MB) goes once the graphics card's has drawn, and both go while today's
//! signal is on (the graphics card's ~20 MB of its memory with it). Either is made again when it's next wanted, from the latest
//! screen, whole: neither keeps anything the screen's changed under it since.
//!
//! The processor's twin, drawing a picture that moves, can take more than a whole core. So when the composite signal is on the
//! processor (no graphics card, a software one, its shaders compiling, a failure, or `PMS_SOLID=cpu`) *and* it's taking more of
//! a core than it should, it goes down a ladder of cheaper ways (`Ladder`): the same signal and the same
//! fields at 60 a second, but fewer of the channel's screens taken in, and at the very last the subtle signal; and back up the
//! ladder, a step at a time, when there's room. On the graphics card it never does.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use super::composite::{Composite, Decoder, Tuner, gpu::GpuSignal, rows_of};
use super::pic::Rect;
use super::signal::Signal;
use super::{FEED_H, FEED_W, SCREEN_H, SCREEN_W};
use crate::config::PIMPER_SIGNALS;
use crate::lang::pimper as t;
use crate::straight::Frame;

/// The signal, by its place in `PIMPER_SIGNALS`: what the settings say, or the card's View menu said since. Till they're read,
/// the usual one (config.rs's `USUAL_PIMPER_SIGNAL`, the older tuner's: a test holds the two together).
static SIGNAL: AtomicU32 = AtomicU32::new(3);
/// What the settings said when last followed: a change there is followed, the same again isn't (the View menu may have said
/// otherwise since, and the settings are being told).
static FOLLOWED: Mutex<Option<String>> = Mutex::new(None);
/// A signal picked from a card's View menu, not yet in the settings (its place, plus one; nought, none).
static ASKED: AtomicU32 = AtomicU32::new(0);

/// The setting's value `s` as its place in `PIMPER_SIGNALS`: the usual for one that isn't.
fn place(s: &str) -> u32 {
    PIMPER_SIGNALS.iter().position(|v| *v == s).unwrap_or(0) as u32
}

/// The settings as they are now (the daemon's loop, each second): the signal they say, if that's changed since they last said.
pub(crate) fn follow(config: &crate::config::Config) {
    let mut followed = FOLLOWED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if followed.as_deref() != Some(config.pimper_signal.as_str()) {
        SIGNAL.store(place(&config.pimper_signal), Ordering::Relaxed);
        *followed = Some(config.pimper_signal.clone());
    }
}

/// A signal picked from a card's View menu (its set's screen says, pms_screen's `ask_signal`, and the feeds' thread hears it):
/// every feed's at once, and the settings' when the daemon next looks (`take_asked`).
pub(crate) fn asked(which: u32) {
    if (which as usize) < PIMPER_SIGNALS.len() {
        SIGNAL.store(which, Ordering::Relaxed);
        ASKED.store(which + 1, Ordering::Relaxed);
    }
}

/// The signal picked from a card's View menu since this was last asked, for the settings.
pub(crate) fn take_asked() -> Option<&'static str> {
    ASKED.swap(0, Ordering::Relaxed).checked_sub(1).and_then(|i| PIMPER_SIGNALS.get(i as usize).copied())
}

/// The signal now.
fn current() -> Which {
    match PIMPER_SIGNALS.get(SIGNAL.load(Ordering::Relaxed) as usize).copied() {
        Some("notch") => Which::Composite(Tuner::Matched, Decoder::Notch),
        Some("notch_comb") => Which::Composite(Tuner::Matched, Decoder::NotchComb),
        Some("old_tuner") => Which::Composite(Tuner::Old, Decoder::Notch),
        Some("comb") => Which::Composite(Tuner::Matched, Decoder::Comb),
        _ => Which::Subtle,
    }
}

/// What the card's View menu says (`pimper\tview\t<the one that's on>\t<each, as it's called>`), for the TAP's pimper.rs: the
/// signals, in the settings' order, the one that's on by its place.
pub(crate) fn card_words() -> String {
    let names = PIMPER_SIGNALS.map(|s| name(s).t()).join("\t");
    format!("pimper\tview\t{}\t{names}\n", SIGNAL.load(Ordering::Relaxed))
}

/// What the View menu calls the signal `s` (one of `PIMPER_SIGNALS`).
fn name(s: &str) -> t::Id {
    match s {
        "notch" => t::VIEW_NOTCH,
        "notch_comb" => t::VIEW_NOTCH_COMB,
        "old_tuner" => t::VIEW_OLD_TUNER,
        "comb" => t::VIEW_COMB,
        _ => t::VIEW_SUBTLE,
    }
}

/// A signal: the subtle one, or composite through a tuner and one of the decoders.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Which {
    Subtle,
    Composite(Tuner, Decoder),
}

/// How much of a core the composite signal on the processor may take, over a window, before it goes down the ladder (`Ladder`);
/// and how little before it goes back up a step. The graphics card's draws a picture that moves for 3 to 4 M cycles a tick, 5 to 6%
/// of a core, all told, the screen's drawing with it; the subtle signal's takes a picture that moves whole for 25 M, 40% of a core
/// at 60 (its screen's drawing included); and the processor's composite one takes 70 to 80 M for the crab, 170 M for static, or
/// all of a core and more. A quarter of a core is about what the subtle signal costs a set that moves in part, and leaves the rest
/// of a four-core PC to everything else; a step up roughly doubles what it costs, so it's tried only below a tenth.
const BUDGET: f64 = 0.25;
const ROOM: f64 = 0.10;
/// How many of the card's ticks a window is (a second); how many windows in a row with room it waits before a step up, at first
/// and at most (each step up that didn't hold doubles it, each that did halves it again).
const WINDOW: u32 = 60;
const CALM: u32 = 3;
const CALM_MOST: u32 = 48;

/// The ladder's steps, dearest first: how many of the card's ticks at least go between the channel's screens taken in (between
/// them the chain shows what it made of the last, its fields going round as ever), and whether it's the composite signal still,
/// or, at the very last, the subtle one (a seventh of the processor's work for a screen).
const STEPS: [(u64, bool); 6] = [(1, true), (2, true), (4, true), (8, true), (16, true), (4, false)];

/// The composite signal's ladder on the processor: which step it's on, and how it judges a window of its work (`judge`). Down as
/// many steps as it's over its budget twice over, at once; up one step after a few windows in a row with room, and longer after a
/// step up that didn't hold, so it doesn't go back and forth.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ladder {
    step: usize,
    /// Windows in a row with room; how many it wants before a step up; and how many since the last step up, while it's on trial.
    calm: u32,
    wait: u32,
    trial: Option<u32>,
}

impl Ladder {
    fn new() -> Ladder {
        Ladder { step: 0, calm: 0, wait: CALM, trial: None }
    }

    /// A window's work: `spent` of the chain's own cycles, over `elapsed` of the processor's counter's (a core's whole), the
    /// figures the processor keeps. The step it's gone to, if it's gone to another.
    fn judge(&mut self, spent: u64, elapsed: u64) -> Option<usize> {
        let share = spent as f64 / elapsed.max(1) as f64;
        let on_trial = self.trial.is_some();
        self.trial = self.trial.map(|w| w + 1);
        if share > BUDGET {
            // A step up that didn't hold: longer before the next.
            if on_trial {
                self.wait = (self.wait * 2).min(CALM_MOST);
            }
            (self.trial, self.calm) = (None, 0);
            // Each step costs about half the one above: down as many as it's over twice over.
            let down = ((share / BUDGET).log2().ceil() as usize).max(1);
            let to = (self.step + down).min(STEPS.len() - 1);
            return (to != self.step).then(|| {
                self.step = to;
                to
            });
        }
        if self.trial.is_some_and(|w| w >= CALM) {
            (self.trial, self.wait) = (None, (self.wait / 2).max(CALM));
        }
        if share < ROOM && self.step > 0 {
            self.calm += 1;
            if self.calm >= self.wait {
                (self.step, self.calm, self.trial) = (self.step - 1, 0, Some(0));
                return Some(self.step);
            }
        } else {
            self.calm = 0;
        }
        None
    }

    /// What step `step` does, for the log.
    fn says(step: usize) -> String {
        match STEPS[step] {
            (1, true) => "every screen taken in, its fields at 60 a second".into(),
            (every, true) => format!("a screen taken in every {every} ticks ({:.1} a second), its fields at 60 a second all the same", 60.0 / every as f64),
            (every, false) => format!("the subtle signal instead, a screen every {every} ticks ({:.1} a second), till there's room again", 60.0 / every as f64),
        }
    }
}

/// Which of the composite chain's twins drew what's up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum By {
    Processor,
    GraphicsCard,
}

/// A broadcast feed's signal, from the channel's screen to the raster that's up: whichever the setting says, switched when it
/// changes, the raster then made again whole from the latest screen. A change to the screen is taken as it comes (`encode`), and
/// sent and captured on the card's clock (`output`).
pub(crate) struct Chain {
    which: Which,
    subtle: Signal,
    /// The latest screen, whole, as each change left it: what a field, or another signal, is made from; and what's changed of it
    /// since the raster was last made.
    screen: Vec<u8>,
    changed: Vec<Rect>,
    /// The composite signal's twins: the processor's, only while it's the one that draws; the graphics card's, while it can and
    /// the signal's a composite one.
    composite: Option<Composite>,
    gpu: GpuSignal,
    /// What's up: whose raster, of which phase of the four-field sequence; and the output frame last made.
    shown: Option<(By, u64)>,
    frame: u64,
    /// The ladder, while the composite signal's on the processor; the output frame it last took in a screen at; and its window:
    /// ticks counted, the chain's own cycles in them, and the processor's counter when it began.
    ladder: Ladder,
    taken: Option<u64>,
    window: (u32, u64, u64),
    /// The signal a test has it follow, not the setting (which is the whole process's).
    #[cfg(test)]
    pinned: Option<Which>,
}

impl Chain {
    pub fn new() -> Chain {
        Chain { which: current(), subtle: Signal::new(), screen: vec![0; SCREEN_W * SCREEN_H * 4], changed: Vec::new(), composite: None, gpu: GpuSignal::new(), shown: None, frame: 0, ladder: Ladder::new(), taken: None, window: (0, 0, 0), #[cfg(test)] pinned: None }
    }

    /// The screen (`SCREEN_W` by `SCREEN_H`, BGRA), of which `changed` changed: kept, for the next output frame.
    pub fn encode(&mut self, screen: &[u8], changed: &[Rect]) {
        for r in changed {
            for y in r.y..(r.y + r.h).min(SCREEN_H) {
                let (from, to) = ((y * SCREEN_W + r.x.min(SCREEN_W)) * 4, (y * SCREEN_W + (r.x + r.w).min(SCREEN_W)) * 4);
                self.screen[from..to].copy_from_slice(&screen[from..to]);
            }
        }
        self.changed.extend_from_slice(changed);
        // Many changes not yet taken in (the ladder's lower steps): all the rows they're on, as one.
        if self.changed.len() > 64 {
            let (top, bottom) = self.changed.iter().fold((SCREEN_H, 0), |(t, b), r| (t.min(r.y), b.max(r.y + r.h)));
            self.changed = vec![Rect::new(0, top, SCREEN_W, bottom.saturating_sub(top))];
        }
    }

    /// Whether output frame `n` takes in what's changed of the screen: every one does, but down the ladder, where only those
    /// enough ticks after the last one that did.
    pub fn takes_at(&self, n: u64) -> bool {
        let every = STEPS[self.ladder.step].0;
        every == 1 || self.taken.is_none_or(|t| n < t || n - t >= every)
    }

    /// Whether the raster changes by itself, the screen holding still: a composite signal's does, field by field; one the setting's
    /// just been changed to is made, whole; and one down the ladder is still being judged, to go back up when there's room.
    pub fn moves(&self) -> bool {
        let now = self.effective();
        matches!(now, Which::Composite(..)) || now != self.which || self.ladder.step > 0
    }

    /// Output frame `n` of the card's clock: the raster made up to date, from the latest screen, in the fields that frame has (a
    /// composite signal's); and the rows of it that changed since the last, all of it for a raster to put up whole, or none
    /// (`None`) if it's as it was, to the byte.
    pub fn output(&mut self, n: u64) -> Option<Vec<Rect>> {
        if self.switched() {
            (self.changed, self.taken) = (Vec::new(), Some(n));
            return Some(self.whole(n));
        }
        // What's changed of the screen, taken in now, or, down the ladder, only once enough ticks have gone since the last.
        let changed = if !self.changed.is_empty() && self.takes_at(n) {
            self.taken = Some(n);
            #[cfg(test)]
            TAKEN.fetch_add(1, Ordering::Relaxed);
            std::mem::take(&mut self.changed)
        } else {
            Vec::new()
        };
        let parts = match self.which {
            Which::Subtle => {
                self.shown = Some((By::Processor, 0));
                if changed.is_empty() {
                    return None;
                }
                self.subtle.encode(&self.screen, &changed).to_vec()
            }
            Which::Composite(tuner, decoder) => {
                if !changed.is_empty() {
                    let rows = rows_of(&changed);
                    self.gpu.mark(&rows, decoder.reach());
                    if let Some(c) = &mut self.composite {
                        c.mark(&rows);
                    }
                }
                self.composite(tuner, decoder, n)
            }
        };
        (!parts.is_empty()).then_some(parts)
    }

    /// The raster that's up, for the card's surface.
    pub fn frame(&self) -> Frame<'_> {
        match (self.which, self.shown) {
            (Which::Composite(..), Some((By::GraphicsCard, _))) => match self.gpu.raster(self.frame) {
                Some((gpu, texture)) => Frame::Texture(gpu, texture),
                None => Frame::Pixels(self.subtle.raster()),
            },
            (Which::Composite(..), _) => match &self.composite {
                Some(c) => Frame::Pixels(c.raster(self.frame)),
                None => Frame::Pixels(self.subtle.raster()),
            },
            (Which::Subtle, _) => Frame::Pixels(self.subtle.raster()),
        }
    }

    /// What the chain's own work cost on an output frame's tick: `cycles` of the feeds' thread's (its signal and its present), the
    /// processor's counter being `counter` after (None: a processor that has none, and no ladder). Each window, the ladder judges
    /// what the composite signal on the processor took; anywhere else (on the graphics card, or the subtle signal chosen), it's
    /// back at its top.
    pub fn spent(&mut self, name: &str, cycles: u64, counter: Option<u64>) {
        let Some(counter) = counter.filter(|_| self.on_processor()) else {
            if self.ladder.step > 0 {
                crate::log(format!("TV `{name}`: the feed's composite signal is drawn by the graphics card again, or not wanted: {}", Ladder::says(0)));
            }
            (self.ladder, self.window) = (Ladder::new(), (0, 0, 0));
            #[cfg(test)]
            STEP.store(0, Ordering::Relaxed);
            return;
        };
        let (ticks, spent, began) = &mut self.window;
        if *ticks == 0 {
            // A window begins after this tick.
            (*ticks, *spent, *began) = (1, 0, counter);
            return;
        }
        (*ticks, *spent) = (*ticks + 1, *spent + cycles);
        if *ticks <= WINDOW {
            return;
        }
        let (spent, elapsed) = (*spent, counter.saturating_sub(*began));
        self.window = (1, 0, counter);
        let share = 100.0 * spent as f64 / elapsed.max(1) as f64;
        match self.ladder.judge(spent, elapsed) {
            Some(to) => {
                let (than, mark) = if share > 100.0 * BUDGET { ("more than", BUDGET) } else { ("less than", ROOM) };
                crate::log(format!("TV `{name}`: the feed's composite signal, on the processor, took {share:.0}% of a core over its last {WINDOW} ticks, {than} {:.0}%: {}", 100.0 * mark, Ladder::says(to)));
            }
            // The subtle signal in its stead, and a graphics card that can draw now (a failure's minutes over, its shaders compiled):
            // back to the composite signal, which it draws.
            None if !STEPS[self.ladder.step].1 && self.gpu.ready() => {
                crate::log(format!("TV `{name}`: the graphics card can draw the feed's composite signal now: {}", Ladder::says(0)));
                (self.ladder, self.window) = (Ladder::new(), (0, 0, 0));
            }
            None => {}
        }
        #[cfg(test)]
        STEP.store(self.ladder.step, Ordering::Relaxed);
    }

    /// Whether the composite signal's chosen and the processor's drawing it, or the subtle signal in its stead, down the ladder.
    fn on_processor(&self) -> bool {
        matches!(self.wanted(), Which::Composite(..)) && (self.which == Which::Subtle || matches!(self.shown, Some((By::Processor, _))))
    }

    /// The signal the setting says.
    fn wanted(&self) -> Which {
        #[cfg(test)]
        if let Some(pinned) = self.pinned {
            return pinned;
        }
        current()
    }

    /// The signal it draws: the setting's, or at the ladder's last step the subtle one.
    fn effective(&self) -> Which {
        match self.wanted() {
            Which::Composite(..) if !STEPS[self.ladder.step].1 => Which::Subtle,
            wanted => wanted,
        }
    }

    /// Whether the signal it draws has changed since the last raster: it's followed if so.
    fn switched(&mut self) -> bool {
        let now = self.effective();
        if now == self.which {
            return false;
        }
        if now == self.wanted() {
            crate::log(format!("TV: the feed's signal is now {now:?}"));
        }
        self.which = now;
        true
    }

    /// The whole raster of output frame `n`, made again from the latest screen: another signal's.
    fn whole(&mut self, n: u64) -> Vec<Rect> {
        let all = [Rect::new(0, 0, SCREEN_W, SCREEN_H)];
        self.shown = None;
        match self.which {
            Which::Subtle => {
                // Neither twin of the composite signal's wanted now: made again, whole, if one comes back.
                self.composite = None;
                self.gpu.let_go();
                self.subtle.encode(&self.screen, &all);
                self.shown = Some((By::Processor, 0));
            }
            Which::Composite(tuner, decoder) => {
                // All of it sent again: what was received while another signal was on is what the screen was then.
                let rows = rows_of(&all);
                self.gpu.resend();
                if let Some(c) = &mut self.composite {
                    c.set(tuner, decoder);
                    c.mark(&rows);
                }
                self.composite(tuner, decoder, n);
            }
        }
        vec![Rect::new(0, 0, FEED_W, FEED_H)]
    }

    /// Output frame `n` made up to date by the graphics card, or by the processor where it can't: the rows that changed of what's
    /// up (all of them, if what's up now is another phase's, or the other twin's). The processor's twin goes once the graphics
    /// card's draws, and is made again (from the latest screen, whole) if it has to draw again.
    fn composite(&mut self, tuner: Tuner, decoder: Decoder, n: u64) -> Vec<Rect> {
        let (by, parts) = match self.gpu.draw(&self.screen, tuner, decoder, n) {
            Some(parts) => {
                self.composite = None;
                (By::GraphicsCard, parts)
            }
            None => {
                let c = self.composite.get_or_insert_with(|| Composite::new(tuner, decoder));
                c.set(tuner, decoder);
                (By::Processor, c.draw(&self.screen, n))
            }
        };
        let up = Some((by, n % 4));
        self.frame = n;
        if self.shown != up {
            self.shown = up;
            return vec![Rect::new(0, 0, FEED_W, FEED_H)];
        }
        parts
    }
}

/// How many screens chains have taken in, and the step the last judged is on: for a bench.
#[cfg(test)]
pub(crate) static TAKEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
#[cfg(test)]
pub(crate) static STEP: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn till_the_settings_are_read_its_the_usual_signal() {
        assert_eq!(PIMPER_SIGNALS.iter().position(|s| *s == crate::config::USUAL_PIMPER_SIGNAL), Some(3), "SIGNAL starts at the usual one's place");
    }

    /// A screen painted by `paint` (x, y to r, g, b), BGRA as a channel draws it.
    pub(crate) fn screen(paint: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
        let mut px = vec![0u8; SCREEN_W * SCREEN_H * 4];
        for y in 0..SCREEN_H {
            for x in 0..SCREEN_W {
                let [r, g, b] = paint(x, y);
                px[(y * SCREEN_W + x) * 4..][..4].copy_from_slice(&[b, g, r, 255]);
            }
        }
        px
    }

    /// A number from a place, the same every time.
    pub(crate) fn hash(x: usize, y: usize, salt: u32) -> u32 {
        let mut h = (x as u32).wrapping_mul(0x9e37_79b9) ^ (y as u32).wrapping_mul(0x85eb_ca6b) ^ salt.wrapping_mul(0xc2b2_ae35);
        h ^= h >> 16;
        h = h.wrapping_mul(0x7feb_352d);
        h ^= h >> 15;
        h = h.wrapping_mul(0x846c_a68b);
        h ^ (h >> 16)
    }

    /// Colour bars over the top two thirds, and under them a sweep of finer and finer stripes, a zone plate and a little text-like
    /// pattern: what shows a signal's every edge.
    pub(crate) fn bars(x: usize, y: usize) -> [u8; 3] {
        const BARS: [[u8; 3]; 7] = [[191, 191, 191], [191, 191, 0], [0, 191, 191], [0, 191, 0], [191, 0, 191], [191, 0, 0], [0, 0, 191]];
        if y < 320 {
            return BARS[x * 7 / SCREEN_W];
        }
        if y < 380 {
            // Stripes getting finer to the right: a sweep from 0.5 to about 6 MHz as the line's sampled.
            let t = x as f32 / SCREEN_W as f32;
            let phase = std::f32::consts::PI * (0.05 * x as f32 + 0.6 * t * x as f32);
            let v = (127.5 + 127.5 * phase.sin()) as u8;
            return [v, v, v];
        }
        if y < 440 {
            let (dx, dy) = (x as f32 - 320.0, y as f32 - 410.0);
            let v = (127.5 + 127.5 * ((dx * dx + dy * dy * 4.0) * 0.004).cos()) as u8;
            return if x < 320 { [v, v / 2, 255 - v] } else { [v, v, v] };
        }
        // White letters, a pixel wide, on blue.
        if (x / 2 + y).is_multiple_of(7) || x.is_multiple_of(9) && !y.is_multiple_of(3) { [255, 255, 255] } else { [16, 32, 160] }
    }

    fn fnv(bytes: &[u8]) -> u64 {
        bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
    }

    /// Today's signal, as it was before any other was added (hashes taken 2026-11-30, before composite.rs): byte for byte the
    /// same rasters for the same screens, whole and changed in parts.
    #[test]
    fn todays_signal_is_byte_for_byte_as_it_was() {
        let all = [Rect::new(0, 0, SCREEN_W, SCREEN_H)];
        let mut s = Signal::new();
        let mut got = Vec::new();
        s.encode(&screen(bars), &all);
        got.push(fnv(s.raster()));
        s.encode(&screen(|x, y| {
            let h = hash(x, y, 7);
            [h as u8, (h >> 8) as u8, (h >> 16) as u8]
        }), &all);
        got.push(fnv(s.raster()));
        // Some rows changed, on top of the last.
        let mut changed = screen(bars);
        for y in 100..140 {
            for x in 200..400 {
                changed[(y * SCREEN_W + x) * 4..][..3].copy_from_slice(&[255, 0, 255]);
            }
        }
        let dirty = s.encode(&changed, &[Rect::new(200, 100, 200, 40)]).to_vec();
        got.push(fnv(s.raster()));
        got.push(dirty.iter().map(|r| (r.y * 1000 + r.h) as u64).sum());
        s.encode(&screen(|x, y| if x == 300 || y == 240 { [255; 3] } else { [0; 3] }), &all);
        got.push(fnv(s.raster()));
        assert_eq!(got, [0x4a88_27ad_2b9b_c8dd, 0x96b3_ff8e_a0c2_ece3, 0x38ec_f039_4761_aaee, 0x182e2, 0xae1a_bc86_b9e5_c3f3], "{got:x?}");
    }

    /// The View menu's words: the signals in the settings' order, and the one that's on; a pick from it is every feed's at once,
    /// and the settings' once; the settings, when they change, win. And a chain through the composite signal: the setting followed,
    /// a still screen's fields taking turns on the card's clock (the whole raster each, and nothing more when the same comes round
    /// again), and back to today's signal, whose raster is then today's own, and kept while the screen holds still. One test, as the
    /// setting's the whole process's.
    #[test]
    fn a_pick_from_the_view_menu_is_every_feeds_and_a_chain_follows_it() {
        let mut config = crate::config::parse("config_version = 2\n").unwrap();
        follow(&config);
        // The usual one, the older tuner's, by its place.
        assert!(card_words().starts_with("pimper\tview\t3\t") && card_words().trim_end().split('\t').count() == 3 + PIMPER_SIGNALS.len());
        let comb = PIMPER_SIGNALS.iter().position(|s| *s == "comb").unwrap() as u32;
        asked(comb);
        assert_eq!((current(), take_asked(), take_asked()), (Which::Composite(Tuner::Matched, Decoder::Comb), Some("comb"), None));
        // Each signal there is is one of its own.
        let all: Vec<Which> = (0..PIMPER_SIGNALS.len() as u32).map(|i| {
            SIGNAL.store(i, Ordering::Relaxed);
            current()
        }).collect();
        assert!(all.iter().enumerate().all(|(i, w)| !all[..i].contains(w)), "{all:?}");
        SIGNAL.store(comb, Ordering::Relaxed);
        // The settings as they were (not yet saved): what was picked stays; then changed elsewhere, which wins.
        follow(&config);
        assert_eq!(current(), Which::Composite(Tuner::Matched, Decoder::Comb));
        config.pimper_signal = "notch".into();
        follow(&config);
        assert_eq!(current(), Which::Composite(Tuner::Matched, Decoder::Notch));
        asked(99);
        assert_eq!((current(), take_asked()), (Which::Composite(Tuner::Matched, Decoder::Notch), None), "no such signal");

        let s = screen(bars);
        let all = [Rect::new(0, 0, SCREEN_W, SCREEN_H)];
        let mut c = Chain::new();
        let whole = Some(vec![Rect::new(0, 0, FEED_W, FEED_H)]);
        c.encode(&s, &all);
        assert!(c.moves(), "a composite signal's raster changes by itself");
        assert_eq!(c.output(0), whole);
        assert_eq!(c.output(1), whole, "the next field, whole");
        assert_eq!(c.output(5), None, "the same phase of the sequence again, the screen still: nothing new");
        assert_eq!(c.output(6), whole);
        assert!(matches!(c.frame(), Frame::Pixels(_)), "with no graphics card in a test, the processor's");
        config.pimper_signal = "subtle".into();
        follow(&config);
        assert!(c.moves(), "until it's followed");
        assert_eq!(c.output(7), whole);
        let mut today = Signal::new();
        today.encode(&s, &all);
        match c.frame() {
            Frame::Pixels(px) => assert_eq!(px, today.raster()),
            Frame::Texture(..) => panic!("today's signal is the processor's"),
        }
        assert!(!c.moves());
        assert_eq!((c.output(8), c.output(9)), (None, None), "still: the same to the byte, kept");
        // A change in part: those rows, and one either side, as today's signal has always sent them.
        let mut changed = s.clone();
        changed[(200 * SCREEN_W + 7) * 4..][..3].copy_from_slice(&[1, 2, 3]);
        c.encode(&changed, &[Rect::new(7, 200, 1, 1)]);
        assert_eq!(c.output(10), Some(vec![Rect::new(0, 199, FEED_W, 3)]));
        assert_eq!(c.output(11), None);
    }

    /// A second of a core, in the processor's counter's cycles, and so much of it.
    const CORE: u64 = 3_500_000_000;
    fn of_core(share: f64) -> u64 {
        (share * CORE as f64) as u64
    }

    /// The ladder, judging windows of figures fed to it: down as many steps as it's over its budget twice over, and no further than
    /// its last; up a step only after a few windows in a row with room; and after a step up that didn't hold, longer before the
    /// next, so that content that's dear at a step and cheap below it costs a step up now and then, not every few seconds.
    #[test]
    fn the_ladder_goes_down_as_far_as_its_over_and_up_with_room_but_not_back_and_forth() {
        let mut l = Ladder::new();
        assert_eq!(l.judge(of_core(0.2), CORE), None, "within its budget");
        assert_eq!(l.judge(of_core(0.3), CORE), Some(1), "a little over: a step");
        assert_eq!(l.judge(of_core(1.0), CORE), Some(3), "four times over: two more");
        assert_eq!(l.judge(of_core(9.0), CORE), Some(STEPS.len() - 1));
        assert_eq!(l.judge(of_core(0.9), CORE), None, "and no further than its last");
        // Room: a step up after `CALM` windows in a row, not before; a window between room and budget starts the count again.
        let mut l = Ladder::new();
        l.judge(of_core(0.3), CORE);
        assert_eq!([l.judge(of_core(0.05), CORE), l.judge(of_core(0.15), CORE), l.judge(of_core(0.05), CORE), l.judge(of_core(0.05), CORE)], [None; 4]);
        assert_eq!(l.judge(of_core(0.05), CORE), Some(0));
        assert_eq!(l.judge(of_core(0.0), CORE), None, "at the top already");
        // A step up that didn't hold: back down, and twice as long before the next; one that held, the usual wait again.
        let mut l = Ladder::new();
        l.judge(of_core(0.3), CORE);
        let ups = (0..CALM).filter_map(|_| l.judge(of_core(0.05), CORE)).collect::<Vec<_>>();
        assert_eq!((ups, l.judge(of_core(0.3), CORE), l.wait), (vec![0], Some(1), 2 * CALM));
        assert!((1..2 * CALM).all(|_| l.judge(of_core(0.05), CORE).is_none()));
        assert_eq!(l.judge(of_core(0.05), CORE), Some(0));
        assert!((0..CALM).all(|_| l.judge(of_core(0.0), CORE).is_none()) && l.wait == CALM, "{l:?}");
        // Content that takes 40% of a core at the top and 8% a step down, for 200 windows: a handful of tries at the top, not one
        // every four windows.
        let mut l = Ladder::new();
        let (mut ups, mut over) = (0, 0);
        for _ in 0..200 {
            let share = if l.step == 0 { 0.4 } else { 0.08 };
            over += usize::from(share > BUDGET);
            if l.judge(of_core(share), CORE) == Some(0) {
                ups += 1;
            }
        }
        assert!(ups <= 8 && over <= 9, "{ups} tries, {over} windows over its budget");
    }

    /// A chain with the composite signal on the processor (a test has no graphics card) and the ladder fed what each tick cost: over
    /// its budget, down the ladder, taking in a screen only every so many ticks, its fields going round all the same; at the last
    /// step the subtle signal, the latest screen through it; with room again, back up; and on the graphics card (WARP, a test's own),
    /// at the top whatever it costs.
    #[test]
    fn down_the_ladder_a_chain_on_the_processor_takes_in_fewer_screens_and_at_last_the_subtle_signal() {
        let notch = Which::Composite(Tuner::Matched, Decoder::Notch);
        let mut c = Chain::new();
        c.pinned = Some(notch);
        let mut s = screen(bars);
        c.encode(&s, &[Rect::new(0, 0, SCREEN_W, SCREEN_H)]);
        let tick = CORE / 60;
        let (mut n, mut counter) = (0u64, 1_000_000u64);
        // A window of ticks, each having cost `share` of a tick, the screen changing in a row or two each tick if `moving`: the ticks
        // a screen was taken in at.
        let mut window = |c: &mut Chain, share: f64, ticks: u32, moving: bool| -> Vec<u64> {
            let mut took = Vec::new();
            for _ in 0..ticks {
                if moving {
                    s[(300 * SCREEN_W + 5) * 4] = (n % 251) as u8;
                    c.encode(&s, &[Rect::new(5, 300, 1, 1)]);
                }
                let before = c.taken;
                c.output(n);
                if c.taken != before {
                    took.push(n);
                }
                counter += tick;
                c.spent("test", (share * tick as f64) as u64, Some(counter));
                n += 1;
            }
            took
        };
        // Within its budget: every screen, every tick.
        window(&mut c, 0.2, WINDOW + 1, false);
        assert_eq!((c.ladder.step, window(&mut c, 0.2, 6, true).len()), (0, 6));
        // 40% of a core: a step down, a screen every other tick, the fields going round every tick as ever.
        window(&mut c, 0.4, WINDOW, false);
        assert_eq!(c.ladder.step, 1);
        let took = window(&mut c, 0.4, 8, true);
        assert!(took.len() == 4 && took.windows(2).all(|w| w[1] - w[0] == 2), "{took:?}");
        assert!(!c.takes_at(took[3] + 1) && c.takes_at(took[3] + 2), "the feeds' thread draws the channel's screen only for those");
        assert!(c.moves() && matches!(c.which, Which::Composite(..)));
        // All of a core and more: down to the last step, the subtle signal, made whole from the latest screen.
        window(&mut c, 1.0, WINDOW - 8, false);
        window(&mut c, 1.0, WINDOW + 1, false);
        assert_eq!(c.ladder.step, STEPS.len() - 1);
        window(&mut c, 0.3, 1, false);
        let mut today = Signal::new();
        today.encode(&c.screen, &[Rect::new(0, 0, SCREEN_W, SCREEN_H)]);
        assert!(c.which == Which::Subtle && matches!(c.frame(), Frame::Pixels(px) if px == today.raster()), "the subtle signal's, to the byte");
        assert!(c.moves() && c.on_processor(), "still judged, to go back up when there's room");
        // Room again: after a few windows (the first still has some of the dear ones in it), back up a step, to the composite signal.
        let mut windows = 0u32;
        while c.ladder.step == STEPS.len() - 1 && windows < 10 {
            window(&mut c, 0.0, WINDOW, false);
            windows += 1;
        }
        assert!((CALM..=CALM + 1).contains(&windows), "{windows} windows");
        window(&mut c, 0.0, 1, false);
        assert!(c.ladder.step == STEPS.len() - 2 && matches!(c.which, Which::Composite(..)), "{:?} {:?}", c.ladder, c.which);
        // On the graphics card: at the top, whatever it costs.
        let Ok(warp) = crate::straight::warp() else { return };
        c.gpu = GpuSignal::on(warp);
        window(&mut c, 5.0, 2 * WINDOW, true);
        assert!(c.ladder.step == 0 && matches!(c.frame(), Frame::Texture(..)), "{:?}", c.ladder);
    }

    /// The twins of the composite signal, let go of and made again as a feed goes: the processor's is never made while the graphics
    /// card draws; neither is kept under today's signal; and whichever's made again, mid-stream, draws what one that was never let go
    /// of draws, whole and changed in parts, in each colour frame. On WARP, a test's own device.
    #[test]
    fn a_twin_let_go_of_and_made_again_draws_what_one_kept_does() {
        let Ok(warp) = crate::straight::warp() else { return };
        let comb = Which::Composite(Tuner::Matched, Decoder::Comb);
        let mut c = Chain::new();
        (c.pinned, c.which, c.gpu) = (Some(comb), comb, GpuSignal::on(warp.clone()));
        assert!(c.gpu.is_ready(), "its shaders compile, and it's made");
        let whole = [Rect::new(0, 0, FEED_W, FEED_H)];
        let all = [Rect::new(0, 0, SCREEN_W, SCREEN_H)];
        let near = |cpu: &[u8], gpu: &[u8], what: &str| {
            let diffs: Vec<i32> = cpu.iter().zip(gpu).map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs()).collect();
            let (worst, mean) = (diffs.iter().max().copied().unwrap_or(0), diffs.iter().map(|d| f64::from(*d)).sum::<f64>() / diffs.len() as f64);
            assert!(worst <= 3 && mean < 0.05, "{what}: worst {worst}, mean {mean}");
        };
        let whole = Some(whole.to_vec());
        let first = screen(bars);
        c.encode(&first, &all);
        assert_eq!(c.output(0), whole);
        assert!(c.composite.is_none() && matches!(c.frame(), Frame::Texture(..)), "the graphics card's, and no processor's twin");

        // Today's signal: both twins go, and its raster is today's own.
        c.pinned = Some(Which::Subtle);
        assert_eq!(c.output(1), whole);
        assert!(c.composite.is_none() && !c.gpu.holds(), "neither twin kept");
        let mut today = Signal::new();
        today.encode(&first, &all);
        assert!(matches!(c.frame(), Frame::Pixels(px) if px == today.raster()));
        // The screen changes meanwhile.
        let second = screen(|x, y| {
            let h = hash(x, y, 5);
            [h as u8, (h >> 8) as u8, (h >> 16) as u8]
        });
        c.encode(&second, &all);
        assert!(c.output(2).is_some());

        // The composite signal again: the graphics card's twin made again, and drawn whole from the latest screen.
        c.pinned = Some(comb);
        let next = 3;
        assert_eq!(c.output(next), whole);
        assert!(c.gpu.holds() && c.composite.is_none());
        let mut kept = Composite::new(Tuner::Matched, Decoder::Comb);
        kept.mark(&rows_of(&all));
        kept.draw(&first, 0);
        kept.mark(&rows_of(&all));
        kept.draw(&second, next);
        near(kept.raster(next), &c.gpu.read_back(next), "made again");
        // A change in part: the same lines as one that was never let go of, and the same raster.
        let mut third = second.clone();
        for y in 200..230 {
            for x in 100..300 {
                third[(y * SCREEN_W + x) * 4..][..3].copy_from_slice(&[40, 200, 90]);
            }
        }
        let part = [Rect::new(100, 200, 200, 30)];
        kept.mark(&rows_of(&part));
        // The same phase of the sequence again, four frames on: only what changed.
        let want = kept.draw(&third, next + 4);
        c.encode(&third, &part);
        assert_eq!(c.output(next + 4), Some(want), "the lines that changed");
        near(kept.raster(next + 4), &c.gpu.read_back(next + 4), "changed in part");

        // The graphics card gone mid-stream: the processor's twin made again, whole, from the latest screen, in the next field.
        c.gpu.give(None);
        let later = next + 5;
        assert_eq!(c.output(later), whole);
        kept.draw(&third, later);
        assert!(matches!(c.frame(), Frame::Pixels(px) if px == kept.raster(later)), "the processor's, to the byte");
        // And back: the graphics card's made again, and the processor's goes.
        c.gpu.give(Some(warp));
        let again = later + 1;
        assert_eq!(c.output(again), whole);
        assert!(c.composite.is_none() && matches!(c.frame(), Frame::Texture(..)));
        kept.draw(&third, again);
        near(kept.raster(again), &c.gpu.read_back(again), "back on the graphics card");
    }

    /// Writes what the composite signal makes of some screens, for looking at: each of `PMS_PIMPER_SCREENS`' P&D screens
    /// (`feed-*.rgb`, as money's `previews` writes them), the test card and `bars`, through each signal and four fields running
    /// (the four-field sequence), at 4:3 (the 720 samples a line scaled to 640, as the card shows them), RGB, into `PMS_PIMPER_OUT`; and how long
    /// the processor took for each.
    #[test]
    #[ignore = "writes pictures, for looking at"]
    fn previews() {
        let Some(out) = std::env::var_os("PMS_PIMPER_OUT").map(std::path::PathBuf::from) else { return };
        let mut screens: Vec<(String, Vec<u8>)> = Vec::new();
        if let Some(dir) = std::env::var_os("PMS_PIMPER_SCREENS") {
            let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("feed-"))).collect();
            files.sort();
            for f in files {
                let rgb = std::fs::read(&f).unwrap();
                let bgra: Vec<u8> = rgb.chunks(3).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
                screens.push((format!("pd{}", f.file_stem().unwrap().to_string_lossy().trim_start_matches("feed")), bgra));
            }
        }
        let mut card = crate::tv::feed::Feeder::new();
        card.draw(crate::tv::feed::Moment::Bars);
        screens.push(("testcard".into(), card.pixels().to_vec()));
        screens.push(("bars".into(), screen(bars)));
        // A red block on a gray as bright: where the color lags, nothing else shows it.
        screens.push(("lag".into(), screen(|x, y| if (200..440).contains(&x) && (100..380).contains(&y) { [200, 40, 40] } else { [92, 92, 92] })));
        let all = [Rect::new(0, 0, SCREEN_W, SCREEN_H)];
        let shown = |raster: &[u8]| -> Vec<u8> {
            let mut rgb = Vec::with_capacity(SCREEN_W * SCREEN_H * 3);
            for y in 0..FEED_H {
                for x in 0..SCREEN_W {
                    let at = (x as f32 + 0.5) * FEED_W as f32 / SCREEN_W as f32 - 0.5;
                    let (i, t) = (at.floor() as usize, at - at.floor());
                    for c in [2, 1, 0] {
                        let a = f32::from(raster[(y * FEED_W + i) * 4 + c]);
                        let b = f32::from(raster[(y * FEED_W + (i + 1).min(FEED_W - 1)) * 4 + c]);
                        rgb.push((a + (b - a) * t).round() as u8);
                    }
                }
            }
            rgb
        };
        for (name, px) in &screens {
            let mut today = Signal::new();
            today.encode(px, &all);
            std::fs::write(out.join(format!("{name}-subtle.rgb")), shown(today.raster())).unwrap();
            for ((tuner, decoder), called) in super::super::composite::tests::CHOICES.into_iter().zip(["notch", "comb", "notch_comb", "old_tuner"]) {
                let mut c = Composite::new(tuner, decoder);
                for frame in 0..4u64 {
                    let began = std::time::Instant::now();
                    c.mark(&rows_of(&all));
                    c.draw(px, frame);
                    println!("{name} {called} frame {frame}: {:.1} ms", began.elapsed().as_secs_f64() * 1000.0);
                    std::fs::write(out.join(format!("{name}-{called}-{frame}.rgb")), shown(c.raster(frame))).unwrap();
                }
            }
        }
    }
}
