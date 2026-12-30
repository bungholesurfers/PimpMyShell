//! Channel 401, P&D ("PUMP & DUMP"): business news of the 2000s, crazier, and its show BAD MONEY, with MAX BULLION, who's wrong
//! on purpose. Its market is the PIMPMYSHELL EXCHANGE, made up (market.rs): nothing's fetched, nothing goes online. Its source
//! to say the opposite of is made up too: THE TV GUY SAYS BUY, struck out, and SELL SELL SELL stamped over it.
//!
//! It runs on the wall clock, one show for every set, as THC does (show.rs has the run-down). The picture is two layers: what a
//! part of the show draws (the studio, seen through a camera, and its graphics: show.rs, studio.rs, package.rs, mograph.rs),
//! made again only as often as it changes (`show::pace`: 60 a second while something slams or slides, 30 for the studio, four
//! while it holds; the studio's 3D no more than 30 a second whatever moves over it. All of that at 60 in the Media Pimper's card,
//! where the graphics card draws it: feed.rs); and over it, every frame, the ticker, the
//! top bar and the bug (ticker.rs, package.rs). The ticker is what moves all the time, by design: at 60 frames a second where
//! the set's pictures go straight to the taskbar on the GPU (they cost Explorer nothing there), and at 20 where they go through
//! Explorer, each one a frame of XAML for the whole taskbar (`set_straight`). Nobody at the PC for ten minutes, the display off
//! or the session locked, and the picture holds, sending nothing (`here`); never while the Media Pimper's card is up (tv.rs).
//!
//! With the remote up on a set showing it, the whole show plays in the card beside it, the Media Pimper (crate::feed), as a tuner
//! card captured it: feed.rs draws its 640 by 480 screen by the same run-down, at the set's moment (`moment`), on the feeds'
//! thread, only while the card's open.

mod ads;
mod breaks;
mod calls;
mod charts;
mod cue;
mod darts;
pub(crate) mod deals;
mod draw;
mod feed;
mod idents;
mod interview;
mod mail;
mod market;
mod mograph;
mod musical;
mod package;
mod raysex;
mod show;
mod studio;
mod takeover;
mod ticker;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::tv::Canvas;
use draw::{Img, Rgb};
use package::Lay;
use show::{Episode, Plates, Seg};

/// P&D's channel: a 401(k).
pub const CHANNEL: u32 = 401;
/// The clock the show runs on, in frames a second: the ticker steps on it.
const TICKS: i64 = 60;
const LOOP_TICKS: i64 = show::LOOP_MS * TICKS / 1000;
/// Where the pictures go through Explorer, the most a second they change.
const SLOW_FPS: i64 = 20;
/// The open's over, and the ticker's up, from here.
const TICKER_FROM: i64 = 8000 * TICKS / 1000;
/// Somebody who hasn't touched the keyboard or mouse for this long has gone, as PTV has it (iss's `AWAY_MS`). Not a minute:
/// watching TV is just when nobody touches the mouse.
const AWAY_MS: u64 = 10 * 60_000;

/// The channel, on one set.
pub struct Money {
    straight: bool,
    here: bool,
    episode: Option<Episode>,
    ticker: Option<(i64, Lay, ticker::Ticker)>,
    plates: Plates,
    /// What the part of the show last drew, and for which moment of it, at which size.
    upper: Img,
    upper_for: Option<(i64, Seg, i64, Lay, bool)>,
    /// The picture as it's put together, and as it last went out, with the channel's number up or not.
    out: Img,
    sent: Vec<u8>,
    sent_number: bool,
    /// The 60th of a second last looked at: a set that wakes twice in one has nothing new the second time. The feed shows the
    /// same one, as the set laid it out (`lay`).
    looked: Option<i64>,
    lay: Option<Lay>,
    /// The part of the show it last drew, to tell when Jetsung Wang's interview starts (`take_interview_began`).
    seg_was: Option<Seg>,
}

pub(crate) use feed::Feeder;

/// NOVIDEO's mark, `h` pixels tall, in its maker's manner of today, cut out where the eye's in the square (its installer's
/// window has it): how wide, and its pixels, BGRA, premultiplied.
pub(crate) fn novideo_mark(h: usize) -> (usize, Vec<u8>) {
    interview::mark_cut(h)
}

/// What the feed kept on this thread, its sprites, let go: no card's up.
pub(crate) fn forget() {
    draw::forget();
}

/// The 3D's share of what a picture costs the thread drawing it (the studio, the interview's people and their room), kept only
/// by a test build, for `tests::stages` to tell it from the 2D round it: by the clock, and in the thread's own cycles
/// (QueryThreadCycleTime: waiting on the graphics card costs none).
#[cfg(test)]
mod spent {
    use std::cell::Cell;

    thread_local! {
        static THREE_D: Cell<(u64, f64)> = const { Cell::new((0, 0.0)) };
    }

    pub fn three_d<T>(f: impl FnOnce() -> T) -> T {
        let (c0, t0) = (cycles(), std::time::Instant::now());
        let out = f();
        let (c, t) = (cycles() - c0, t0.elapsed().as_secs_f64() * 1000.0);
        THREE_D.with(|s| s.set((s.get().0 + c, s.get().1 + t)));
        out
    }

    /// What the 3D's cost since this was last asked: cycles, and ms.
    pub fn take() -> (u64, f64) {
        THREE_D.with(|s| s.replace((0, 0.0)))
    }

    pub fn cycles() -> u64 {
        use windows::Win32::System::{Threading::GetCurrentThread, WindowsProgramming::QueryThreadCycleTime};
        let mut c = 0u64;
        let _ = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c) };
        c
    }
}

#[cfg(not(test))]
mod spent {
    #[inline(always)]
    pub fn three_d<T>(f: impl FnOnce() -> T) -> T {
        f()
    }
}

/// The set's moment, for its feed: the 60th of a second it last showed, how big it is, and whether its pictures go straight.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Moment {
    tick: i64,
    w: usize,
    h: usize,
    straight: bool,
}

impl Default for Money {
    fn default() -> Self {
        Money {
            straight: false,
            here: true,
            episode: None,
            ticker: None,
            plates: Plates::default(),
            upper: Img::default(),
            upper_for: None,
            out: Img::default(),
            sent: Vec::new(),
            sent_number: false,
            seg_was: None,
            looked: None,
            lay: None,
        }
    }
}

impl Moment {
    /// When it is, in ms since 1970: its 60th of a second's first.
    pub(crate) fn ms(&self) -> u64 {
        (self.tick.max(0) as u64 * 1000).div_ceil(TICKS as u64)
    }

    /// Its 60th of a second since 1970.
    pub(crate) fn tick(&self) -> i64 {
        self.tick
    }

    /// The same set's moment at its 60th `tick` instead, laid out as it is now: what it shows then. P&D's picture is the clock's
    /// alone, every part of it, so a feed can draw each 60th of a second on its own clock's tick whenever the set's thread got to
    /// its own, which a busy one does late now and then (crate::feed's thread).
    pub(crate) fn at(self, tick: i64) -> Moment {
        Moment { tick, ..self }
    }
}

/// Which 60th of a second since 1970 `now` (in ms) is, as the sets' frames fall on them (pms_screen::tick); a frame a little
/// late is still its own. Where the pictures go through Explorer, only every third counts.
fn tick(now: u64, straight: bool) -> i64 {
    let t = ((now + 2) * TICKS as u64 / 1000) as i64;
    if straight { t } else { t - t.rem_euclid(TICKS / SLOW_FPS) }
}

/// When tick `k` is, in ms: as pms_screen::tick has it, whole milliseconds rounded up.
fn tick_ms(k: i64) -> i64 {
    (k * 1000).div_euclid(TICKS) + i64::from((k * 1000).rem_euclid(TICKS) != 0)
}

/// Where the show is at tick `f` of its loop: the part, how far into it (ms) as its pace rounds down to, the frames a second
/// that pace is (no more than `most`), and the first tick of the next step of it.
fn moment(f: i64, ep: &Episode, most: i64) -> (Seg, i64, i64, i64) {
    let (seg, ms, start) = show::segment(tick_ms(f));
    let first = start * TICKS / 1000;
    let fps = i64::from(show::pace(seg, ms, ep)).min(most).max(1);
    let step = (TICKS / fps).max(1);
    let local = f - first;
    let held = local - local.rem_euclid(step);
    (seg, tick_ms(held), fps, first + held + step)
}

impl Money {
    /// Tuned in, or away: the next frame is drawn whole, from nothing. What it kept (the plate, and the set it was drawn on, the
    /// ticker's laps, the pictures) goes, rather than staying as long as the TV does on a channel nobody's watching.
    pub fn restart(&mut self) {
        *self = Money { straight: self.straight, here: self.here, ..Money::default() };
    }

    /// Whether the set's pictures go straight to the taskbar on the GPU: then the ticker runs at 60 frames a second; otherwise
    /// 20, as each picture costs Explorer's taskbar a frame.
    pub fn set_straight(&mut self, straight: bool) {
        if self.straight != straight {
            self.straight = straight;
            self.upper_for = None;
        }
    }

    /// Whether anybody's at the PC: nobody, and the picture holds.
    pub fn set_here(&mut self, here: bool) {
        self.here = here;
    }

    /// Draws the frame for `now` (ms since 1970) into `c`, if there's anything new, with the channel's number up or not (it's the
    /// set's to draw, over this).
    pub fn frame(&mut self, now: u64, c: &mut Canvas, number_up: bool) -> bool {
        if c.w == 0 || c.h == 0 {
            return false;
        }
        let lay = Lay::new(c.w, c.h);
        let same_size = self.out.w == c.w && self.out.h == c.h && !self.sent.is_empty();
        if !self.here && same_size && number_up == self.sent_number {
            return false;
        }
        let tick = tick(now, self.straight);
        if same_size && number_up == self.sent_number && self.looked == Some(tick) {
            return false;
        }
        self.looked = Some(tick);
        self.lay = Some(lay);
        let (n, f) = (tick.div_euclid(LOOP_TICKS), tick.rem_euclid(LOOP_TICKS));
        if self.episode.as_ref().is_none_or(|e| e.n != n) {
            self.episode = Some(Episode::new(n));
            self.upper_for = None;
        }
        let Some(ep) = self.episode.as_ref() else { return false };
        // The part's own picture, as often as it changes: drawn for the moment its pace rounds down to.
        let (seg, at, _, _) = moment(f, ep, if self.straight { TICKS } else { SLOW_FPS });
        // Jetsung Wang's interview starting, on a set or a feed somebody may be watching: for NOVIDEO's nag (novideo.rs).
        if seg == Seg::Interview && self.seg_was.is_some_and(|was| was != Seg::Interview) && here() {
            INTERVIEW_BEGAN.store(true, Ordering::Relaxed);
        }
        self.seg_was = Some(seg);
        let look = show::look(seg, at, ep, &lay);
        let key = (n, seg, at, lay, look.ticker);
        if self.upper_for != Some(key) {
            self.upper.resize(c.w, c.h);
            show::draw(seg, at, &mut show::Ctx { lay, ep, plates: &mut self.plates }, &mut self.upper, look.rows(&lay));
            self.upper_for = Some(key);
        }
        // Over it, the package: the ticker, the top bar, the bug, LIVE?.
        self.out.resize(c.w, c.h);
        self.out.px.copy_from_slice(&self.upper.px);
        let mut jolt = (0, 0);
        if look.ticker {
            if self.ticker.as_ref().is_none_or(|(tn, tl, _)| *tn != n || *tl != lay) {
                let t = ticker::Ticker::new(&ep.snap, &ep.ticker_calls(), ep.seed, lay.w, lay.u, lay.two, TICKER_FROM, LOOP_TICKS);
                self.ticker = Some((n, lay, t));
            }
            if let Some((.., t)) = &self.ticker {
                let fine_from = (show::starts(Seg::Wrap) + 13_000) * TICKS / 1000;
                let fine = (fine_from..fine_from + t.fine_frames()).contains(&f).then_some(fine_from);
                t.draw(&mut self.out, look.ticker_y(&lay), f, fine);
                jolt = t.jolt(f, ep.seed);
            }
        }
        let clock = crate::lang::money::CLOCK.with(&[("time", &ep.snap.clock())]);
        let mut y = lay.u;
        if look.top_bar {
            package::top_bar(&mut self.out, &lay, &bar_items(ep, &clock), f);
            y = lay.bar + lay.u;
        }
        if look.bug {
            package::bug(&mut self.out, &lay, y, f, &clock);
        }
        if look.live {
            package::live(&mut self.out, &lay, y);
        }
        let (dx, dy) = (look.shake.0 + jolt.0, look.shake.1 + jolt.1);
        let picture: &[u8] = if (dx, dy) == (0, 0) {
            &self.out.px
        } else {
            let mut moved = Img::default();
            moved.copy_moved(&self.out, dx, dy);
            self.out = moved;
            &self.out.px
        };
        if same_size && picture == self.sent.as_slice() && number_up == self.sent_number {
            return false;
        }
        c.px.copy_from_slice(picture);
        self.sent.clear();
        self.sent.extend_from_slice(picture);
        self.sent_number = number_up;
        true
    }

    /// How long until the picture next changes, in ms from `now`, after a frame that had nothing new: the next frame while the
    /// ticker's up (the next of the 20 a second, where pictures go through Explorer); otherwise when the part next moves.
    pub fn due(&self, now: u64) -> Option<i64> {
        if !self.here {
            return None;
        }
        let tick = tick(now, self.straight);
        let (base, f) = (tick - tick.rem_euclid(LOOP_TICKS), tick.rem_euclid(LOOP_TICKS));
        let ep = self.episode.as_ref()?;
        let most = if self.straight { TICKS } else { SLOW_FPS };
        let (seg, at, _, next) = moment(f, ep, most);
        let until = |k: i64| (tick_ms(k) - now as i64).max(0);
        if show::look(seg, at, ep, &Lay::new(64, 48)).ticker {
            return Some(until(tick + TICKS / most));
        }
        Some(until(base + next))
    }

    /// The moment the set last showed, for its feed to show the same (feed.rs's `Feeder`): none before its first picture (the
    /// snow of tuning in), and the same one while it holds (nobody there).
    pub(crate) fn moment(&self) -> Option<Moment> {
        let (tick, lay) = (self.looked?, self.lay?);
        Some(Moment { tick, w: lay.w as usize, h: lay.h as usize, straight: self.straight })
    }
}

/// For measuring the feed on its own threads, in real time (crate::feed's thread.rs): a shot of each kind, and the show put on by
/// so much that one's on now.
#[cfg(test)]
pub(crate) mod shots {
    use super::*;

    /// How many 60ths of a second the feed's show is put on by.
    pub(super) static MOVED: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

    /// What each is, and when in the loop (ms).
    pub(crate) fn each() -> Vec<(&'static str, i64)> {
        [
            ("open: sunburst, slams (2D)", Seg::Open, 2600),
            ("rant: Max, camera still", Seg::Rant, 12_000),
            ("stampede: crash zooms", Seg::Stampede, 1500),
            ("round: the caller's push-in", Seg::Fright, 4000),
            ("cutaways: a push-in", Seg::Cutaways(0), 4000),
            ("interview: the call", Seg::Interview, 8000),
            ("interview: the strut", Seg::Interview, 32_000),
            ("interview: RAY SEX off", Seg::Interview, interview::SONG_FROM - 12_000),
            ("interview: RAY SEX on", Seg::Interview, interview::SONG_FROM - 6000),
            ("musical: 4 s in", Seg::Interview, interview::SONG_FROM + 4000),
            ("musical: 20 s in", Seg::Interview, interview::SONG_FROM + 20_000),
            ("musical: 40 s in", Seg::Interview, interview::SONG_FROM + 40_000),
            ("musical: 60 s in", Seg::Interview, interview::SONG_FROM + 60_000),
            ("musical: 110 s in", Seg::Interview, interview::SONG_FROM + 110_000),
            ("musical: 131 s in", Seg::Interview, interview::SONG_FROM + 131_000),
        ]
        .into_iter()
        .map(|(name, seg, ms)| (name, show::starts(seg) + ms))
        .collect()
    }

    /// The feed's show put on so that `ms` into a loop comes `wait` ms from now.
    pub(crate) fn put_on(ms: i64, wait: i64) {
        let now = tick(pms_screen::now_ms(), true);
        let to = (now.div_euclid(LOOP_TICKS) + 1) * LOOP_TICKS + (ms - wait) * TICKS / 1000;
        MOVED.store(to - now, Ordering::Relaxed);
    }

    /// The moment a set 64 by 48 would say now.
    pub(crate) fn now() -> Moment {
        Moment { tick: tick(pms_screen::now_ms(), true), w: 64, h: 48, straight: true }
    }
}

/// What the top bar says, a page at a time: New York's clock, that it's simulated, that it's shut if it is, and the indexes.
fn bar_items(ep: &Episode, clock: &str) -> Vec<package::Item> {
    use crate::lang::money as t;
    const WHITE: Rgb = [255, 255, 255];
    let mut items = vec![
        package::Item { name: String::new(), rest: vec![(clock.to_string(), WHITE)] },
        package::Item { name: String::new(), rest: vec![(t::SIMULATED.t().to_string(), ticker::ORANGE)] },
    ];
    if !ep.snap.open {
        items.push(package::Item { name: String::new(), rest: vec![(t::CLOSED.t().to_string(), [255, 90, 80])] });
    }
    for q in &ep.snap.indices {
        let (way, c) = match q.way() {
            market::Way::Up => (format!("▲{}", market::index_change(q.change)), [40, 230, 80]),
            market::Way::Down => (format!("▼{}", market::index_change(q.change)), [255, 70, 60]),
            market::Way::Unch => (t::UNCH.t().to_string(), [160, 166, 180]),
        };
        items.push(package::Item { name: q.sym.to_string(), rest: vec![(market::index_level(q.price), WHITE), (way, c)] });
    }
    items
}

/// For tests elsewhere (tv.rs's): the wall clock, at `ms` or after, that's `into` ms into the charts, where P&D's picture moves
/// every frame. Taken from the rundown, so that it's there however long the loop gets.
#[cfg(test)]
pub(crate) fn in_the_charts(ms: u64, into: i64) -> u64 {
    ms.div_ceil(show::LOOP_MS as u64) * show::LOOP_MS as u64 + (show::starts(show::Seg::Charts) + into) as u64
}

/// Whether Jetsung Wang's interview has started on a set or a feed since this was last asked.
static INTERVIEW_BEGAN: AtomicBool = AtomicBool::new(false);

/// Whether Jetsung Wang's interview has started on a set or a feed, with somebody there to see it, since this was last asked.
pub(crate) fn take_interview_began() -> bool {
    INTERVIEW_BEGAN.swap(false, Ordering::Relaxed)
}

/// Whether anybody may be watching, looked at once a second at most, for every set.
static LOOKED: AtomicU64 = AtomicU64::new(0);
static HERE: AtomicBool = AtomicBool::new(true);

/// Whether anybody may be watching: somebody's touched the keyboard or mouse in the last ten minutes, the display's on, and the
/// session isn't locked.
pub fn here() -> bool {
    let now = pms_screen::now_ms();
    if now.saturating_sub(LOOKED.load(Ordering::Relaxed)) >= 1000 {
        LOOKED.store(now, Ordering::Relaxed);
        // Trying it out (`PMS_ISS_HERE`, as PTV takes it, and the PGO training sets it): somebody's taken to be at the PC.
        let here = std::env::var_os("PMS_ISS_HERE").is_some() || watching(idle_ms(), crate::daemon::DISPLAY_OFF.load(Ordering::Relaxed), locked());
        HERE.store(here, Ordering::Relaxed);
    }
    HERE.load(Ordering::Relaxed)
}

/// Whether anybody may be watching, `idle` ms since the keyboard or mouse was last touched, the display off or not, the session
/// locked or not.
pub(crate) fn watching(idle: u64, dark: bool, locked: bool) -> bool {
    idle < AWAY_MS && !dark && !locked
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

/// Whether the session's locked (or the secure desktop's up, a moment, for a UAC prompt): the desktop that takes the input then
/// is Winlogon's, which isn't ours to open. In the studio, as the daemon last said: a sandboxed one can't open the input desktop
/// even when it's ours.
pub(crate) fn locked() -> bool {
    if crate::studio::inside() {
        return crate::studio::locked();
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenInputDesktop(flags: u32, inherit: i32, access: u32) -> *mut core::ffi::c_void;
        fn CloseDesktop(desktop: *mut core::ffi::c_void) -> i32;
    }
    const DESKTOP_SWITCHDESKTOP: u32 = 0x0100;
    // SAFETY: no pointers go in; what comes back is closed here, once.
    let desktop = unsafe { OpenInputDesktop(0, 0, DESKTOP_SWITCHDESKTOP) };
    if desktop.is_null() {
        return true;
    }
    unsafe { CloseDesktop(desktop) };
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::money as t;

    /// Whether it's one of the musical's (musical/captions.rs).
    fn sung(key: &str) -> bool {
        ["SONG_", "SERMON_", "MICE_", "JET_"].iter().any(|p| key.starts_with(p)) || key == "STAGE_UNBAKED"
    }

    /// How long a caption may be, by its key: the big ones are twice the size (eight across a set) or three times (five).
    fn most(key: &str) -> Option<usize> {
        match key {
            "FINE_PRINT" => None,
            k if k.starts_with("FLASH_") || k.starts_with("TICK_") || k.starts_with("NEWS_") => None,
            k if k.starts_with("MOOD_") => Some(8),
            "TITLE_1" | "TITLE_2" | "STAMPEDE" | "READY_1" | "READY_2" | "FRIGHT_2" | "DIV_1" | "BEAR_1" | "BEAR_2" | "CHOP" | "ORDER_1" | "ORDER_2" | "WRAP_2" | "BUZZER" => Some(8),
            k if k.starts_with("GAG_") => Some(8),
            "NO" => Some(5),
            k if k.starts_with("CALLER_") => Some(14),
            // The ads': in a box 40 dots across on a set, nine letters a line, eight stamped; what's only on a feed, as long as it likes.
            k if k.starts_with("AD_") && (k.ends_with("_FINE") || k.ends_with("_CALL") || k == "AD_PILL_SIDE") => None,
            k if k.starts_with("AD_") && k.ends_with("_NAME") => Some(18),
            "AD_TUB_DEAL" | "AD_REV_3" | "AD_PILL_3" => Some(8),
            k if k.starts_with("AD_") => Some(9),
            k if k.starts_with("REPLY_") => Some(8),
            k if k.starts_with("LETTER_") => Some(14),
            k if k.starts_with("PATTERN_") => Some(9),
            k if k.starts_with("TOLD_") || k == "RECORD_ONLY" => None,
            k if k.starts_with("QUIET_") => Some(8),
            k if k.starts_with("STAMP_") => Some(12),
            "TAKEOVER_BUY" => Some(14),
            "TAKEOVER_1" | "TAKEOVER_2" => Some(10),
            "CHARTS_VERDICT" | "DARTS_WIN" | "DARTS_LOSE" => Some(9),
            "DARTS_DARTS" | "DARTS_EXPERTS" => Some(8),
            k if sung(k) => None,
            "NOISE_1" | "NOISE_2" | "MAIL_1" | "MAIL_2" | "CHARTS_1" | "CHARTS_2" | "DARTS_1" | "DARTS_2" => Some(10),
            _ => Some(16),
        }
    }

    #[test]
    fn every_caption_fits_and_has_its_letters_in_every_language() {
        for (language, l) in crate::lang::LANGUAGES.iter().enumerate() {
            for id in t::all() {
                let said = crate::lang::fill(id.of(language), &[("sym", &"WWWWW"), ("who", &"WWWWWWWW"), ("pct", &99), ("n", &8), ("time", &"12:59"), ("sector", &"WWWWW"), ("from", &"WWWWW"), ("to", &"WWWWW")]);
                assert!(!said.trim().is_empty(), "{}: {}", l.code, id.key());
                let key = id.key().to_uppercase();
                // The musical's: their `|`s mark what lights together, and aren't shown (its own test sees that they fit).
                let said = if sung(&key) { said.replace('|', " ") } else { said };
                for (i, line) in said.split('\n').enumerate() {
                    assert!(line.chars().all(|c| c == ' ' || crate::tv::glyph(c) != [0; 5]), "{}: {key}: {line:?} has a letter the font hasn't", l.code);
                    // A verdict's last line is three times the size; the others twice.
                    let limit = if key.starts_with("VERDICT_") { Some(if i + 1 == said.split('\n').count() { 5 } else { 8 }) } else { most(&key) };
                    if let Some(limit) = limit {
                        assert!(line.chars().count() <= limit, "{}: {key}: {line:?} is over {limit}", l.code);
                    }
                }
            }
            // The source and its call go on one line.
            for source in [t::SAID_TV, t::SAID_EXPERTS, t::SAID_NET] {
                for call in [t::SAID_BUY, t::SAID_SELL, t::SAID_HOLD] {
                    let line = format!("{} {}", source.of(language), call.of(language));
                    assert!(line.chars().count() <= 16, "{}: {line}", l.code);
                }
            }
            for id in [t::LIVE, t::SIM] {
                assert!(id.of(language).chars().count() <= 5, "{}: {}", l.code, id.key());
            }
        }
    }

    const NOON: u64 = 1_764_349_200_000;

    /// The channel on a set `w` by `h`, frames at `fps` from `from` for `ms`: how many it sent, and each picture.
    fn watch(m: &mut Money, w: usize, h: usize, from: u64, ms: u64, fps: u64) -> Vec<Vec<u8>> {
        let mut px = vec![0u8; w * h * 4];
        let mut sent = Vec::new();
        let mut now = from;
        while now < from + ms {
            if m.frame(now, &mut Canvas { w, h, px: &mut px }, false) {
                sent.push(px.clone());
            }
            now += 1000 / fps;
        }
        sent
    }

    /// The loop's start, at or after `ms`.
    fn loop_at(ms: u64) -> u64 {
        ms.div_ceil(show::LOOP_MS as u64) * show::LOOP_MS as u64
    }

    #[test]
    fn the_ticker_moves_every_frame_where_pictures_go_straight_and_twenty_a_second_where_they_dont() {
        let rant = loop_at(NOON) + 20_000;
        let mut m = Money { straight: true, ..Money::default() };
        let sent = watch(&mut m, 64, 48, rant, 1000, 60);
        assert!(sent.len() >= 57, "{} frames in a second", sent.len());
        let mut slow = Money::default();
        let sent = watch(&mut slow, 64, 48, rant, 1000, 60);
        assert!((18..=21).contains(&sent.len()), "{} frames in a second", sent.len());
    }

    #[test]
    fn a_part_that_holds_still_sends_nothing_and_nobody_there_holds_it_all() {
        // The open's disclaimer card holds still: once drawn, nothing more.
        let card = loop_at(NOON) + 7000;
        let mut m = Money { straight: true, ..Money::default() };
        let sent = watch(&mut m, 64, 48, card, 900, 60);
        assert!(sent.len() <= 3, "{} frames", sent.len());
        assert!(m.due(card + 500).is_some_and(|d| d > 0));
        // Nobody at the PC: the rant holds too.
        let mut away = Money { straight: true, ..Money::default() };
        watch(&mut away, 64, 48, card + 15_000, 100, 60);
        away.set_here(false);
        assert!(watch(&mut away, 64, 48, card + 15_200, 2000, 60).is_empty());
        assert_eq!(away.due(card + 17_000), None);
        away.set_here(true);
        assert!(!watch(&mut away, 64, 48, card + 17_200, 100, 60).is_empty(), "and back, it moves");
    }

    #[test]
    fn in_a_break_the_ticker_rolls_on_where_it_would_have_been_under_the_squeezed_ad() {
        // Through the middle of each break, at 60 a second: the rows under the ad are the ticker's at that frame, as it draws
        // itself, whatever the break draws above them; and the ad's box is 4:3 above the ticker.
        for k in 0..2u8 {
            for (w, h) in [(64, 48), (85, 48), (96, 72)] {
                let lay = Lay::new(w, h);
                let from = loop_at(NOON) + (show::starts(Seg::Break(k)) + breaks::IN + 1000) as u64;
                let mut m = Money { straight: true, ..Money::default() };
                let mut px = vec![0u8; w * h * 4];
                let mut checked = 0;
                for now in (from..from + 3000).step_by(17) {
                    m.frame(now, &mut Canvas { w, h, px: &mut px }, false);
                    let (tick, ep) = (m.looked.unwrap_or(0), m.episode.as_ref().expect("its episode"));
                    let f = tick.rem_euclid(LOOP_TICKS);
                    let (.., t) = m.ticker.as_ref().expect("the ticker's up in a break");
                    // Not while it brakes: then the whole screen jolts, ticker and all.
                    if t.jolt(f, ep.seed) != (0, 0) {
                        continue;
                    }
                    let mut own = draw::Img::new(w, h);
                    t.draw(&mut own, lay.view, f, None);
                    let row = w * 4;
                    assert_eq!(&px[lay.view as usize * row..], &own.px[lay.view as usize * row..], "{w}x{h}, break {k}, at {now}: the ticker's rows");
                    checked += 1;
                }
                assert!(checked > 100, "{w}x{h}: {checked} frames");
                let f = breaks::frame(&lay);
                assert!(f.ad.3 > 0 && f.ad.2 * 3 == f.ad.3 * 4 && f.ad.1 + f.ad.3 <= lay.view);
            }
        }
    }

    #[test]
    fn two_sets_show_the_same_moment() {
        let at = loop_at(NOON) + 50_000;
        let (mut a, mut b) = (Money { straight: true, ..Money::default() }, Money { straight: true, ..Money::default() });
        watch(&mut a, 85, 48, at - 30_000, 200, 10);
        let x = watch(&mut a, 85, 48, at, 17, 60);
        let y = watch(&mut b, 85, 48, at, 17, 60);
        assert_eq!(x, y);
    }

    #[test]
    fn nobody_watching_is_ten_minutes_away_the_display_off_or_the_session_locked() {
        assert!(watching(0, false, false));
        assert!(watching(5 * 60_000, false, false), "five minutes of watching without touching the mouse is watching");
        assert!(!watching(10 * 60_000, false, false));
        assert!(!watching(0, true, false), "the display's off");
        assert!(!watching(0, false, true), "the session's locked");
    }

    #[test]
    fn every_sectors_name_fits_a_stamp_and_every_symbol_five_letters() {
        for s in super::market::SECTORS {
            assert!(calls::sector_name(s).chars().count() <= 5, "{s:?}");
        }
        for stock in &super::market::STOCKS {
            assert!(stock.sym.len() <= 5 && stock.sym.chars().all(|c| crate::tv::glyph(c) != [0; 5]), "{}", stock.sym);
        }
        let syms: std::collections::HashSet<&str> = super::market::STOCKS.iter().map(|s| s.sym).collect();
        assert_eq!(syms.len(), super::market::STOCKS.len(), "no symbol twice");
    }

    #[test]
    fn it_draws_at_any_size() {
        for (w, h) in [(64, 48), (85, 48), (96, 72), (128, 96), (170, 96), (7, 5), (1, 1)] {
            let mut m = Money { straight: true, ..Money::default() };
            for s in (0..show::LOOP_MS as u64).step_by(4_100) {
                watch(&mut m, w, h, NOON + s, 34, 60);
            }
        }
    }

    /// A frame of a set and its feed, as each drew it: when, the set's moment (its 60th of a second) and the feed's; the part and
    /// how far into it each drew it; and each one's ticker at that moment, what it's doing and the entry in its middle (and how
    /// far into its share of the lap, and how long that is), if it's up.
    #[derive(Debug)]
    struct Both {
        now: u64,
        set: (Option<i64>, Option<(i64, Seg, i64)>),
        feed: (Option<i64>, Option<(i64, Seg, i64)>),
        set_ticker: Option<(ticker::Phase, (usize, i32), i32)>,
        feed_ticker: Option<(ticker::Phase, (usize, i32), i32)>,
    }

    /// A set `w` by `h`, its pictures straight or not, with its feed open, a frame every `dt` ms from `from` for `ms`. The feed's
    /// a small one, as it's drawn by the same code at any size, and a loop of the real one's frames would take a while here.
    fn watch_both(w: usize, h: usize, straight: bool, from: u64, ms: u64, dt: u64) -> Vec<Both> {
        let mut m = Money { straight, ..Money::default() };
        let mut feeder = Feeder::new(120, 80);
        let mut px = vec![0u8; w * h * 4];
        let mut out = Vec::new();
        let mut now = from;
        while now < from + ms {
            m.frame(now, &mut Canvas { w, h, px: &mut px }, false);
            if let Some(moment) = m.moment() {
                feeder.draw(moment);
            }
            let f = m.looked.map_or(0, |t| t.rem_euclid(LOOP_TICKS));
            let on = |t: &ticker::Ticker| {
                let mid = t.middle(f);
                (t.phase(f), mid, t.share(mid.0))
            };
            let feed = feeder.feed();
            let ticker_up = m.upper_for.is_some_and(|k| k.4);
            out.push(Both {
                now,
                set: (m.looked, m.upper_for.map(|(n, s, ms, ..)| (n, s, ms))),
                feed: (feed.drawn_at(), feed.part()),
                set_ticker: m.ticker.as_ref().filter(|_| ticker_up).map(|(.., t)| on(t)),
                feed_ticker: feed.ticker().filter(|_| ticker_up).map(on),
            });
            now += dt;
        }
        out
    }

    /// A whole loop, from before it starts, at 60 a second.
    #[test]
    fn the_feed_shows_the_sets_moment_and_its_ticker_the_same_entries_doing_the_same() {
        feed_is_as_the_set(64, 48, true, 16, show::LOOP_MS as u64 + 4000);
    }

    /// And at 30 where the pictures go through Explorer, which moves the ticker 20 times a second; and the first minute of one on a
    /// set with two bands of ticker.
    #[test]
    fn the_feed_shows_the_sets_moment_through_explorer_and_with_two_bands_of_ticker() {
        std::thread::scope(|s| {
            s.spawn(|| feed_is_as_the_set(85, 48, false, 33, show::LOOP_MS as u64 + 4000));
            s.spawn(|| feed_is_as_the_set(96, 72, true, 16, 60_000));
        });
    }

    /// On a set `w` by `h`, for `ms` a frame every `dt`: the feed at the set's moment at every frame, its ticker showing the same
    /// entries doing the same.
    fn feed_is_as_the_set(w: usize, h: usize, straight: bool, dt: u64, ms: u64) {
        let frames = watch_both(w, h, straight, loop_at(NOON) - 2000, ms, dt);
        let mut middles = 0;
        for b in &frames {
            assert_eq!(b.set, b.feed, "{w}x{h} at {}: the set's moment and the feed's", b.now);
            if let (Some(s), Some(f)) = (b.set_ticker, b.feed_ticker) {
                assert_eq!(s.0, f.0, "{w}x{h} at {}: what the ticker's doing", b.now);
                // The same entry in the middle of both, as far into it (but where the set's middle is on the very edge of
                // one, which a pixel's rounding may tip either way).
                let (edge, share) = ((s.1).1, s.2);
                if edge >= 1 && edge < share - 1 {
                    assert_eq!((s.1).0, (f.1).0, "{w}x{h} at {}: the entry in the middle", b.now);
                    let (at_set, at_feed) = (edge as f32 / share as f32, (f.1).1 as f32 / f.2 as f32);
                    assert!((at_set - at_feed).abs() < 0.05, "{w}x{h} at {}: {at_set} into it on the set, {at_feed} on the feed", b.now);
                    middles += 1;
                }
            } else {
                assert_eq!(b.set_ticker.is_some(), b.feed_ticker.is_some(), "{w}x{h} at {}: the ticker's up on both or neither", b.now);
            }
        }
        assert!(middles > frames.len() / 2, "{w}x{h}: the ticker's up most of the time: {middles} of {}", frames.len());
        // Every change starts on the same frame on both: the part's moment, and the ticker's entry in the middle.
        let changes = |pick: &dyn Fn(&Both) -> String| frames.windows(2).filter(|p| pick(&p[0]) != pick(&p[1])).map(|p| p[1].now).collect::<Vec<_>>();
        let (set, feed) = (changes(&|b| format!("{:?}", b.set.1)), changes(&|b| format!("{:?}", b.feed.1)));
        assert!(set.len() > ms as usize / 250, "{w}x{h}: {} changes of the part's picture", set.len());
        assert_eq!(set, feed, "{w}x{h}");
        let (set, feed) = (changes(&|b| format!("{:?}", b.set_ticker.map(|t| ((t.1).0, t.0)))), changes(&|b| format!("{:?}", b.feed_ticker.map(|t| ((t.1).0, t.0)))));
        assert!(set.iter().filter(|at| !feed.contains(at)).count() <= set.len() / 100, "{w}x{h}: the ticker's entries change on the feed when they do on the set");
    }

    #[test]
    fn the_feed_draws_only_what_the_set_shows_and_holds_when_it_does() {
        use crate::feed::{Rect, SCREEN_H, SCREEN_W};
        let at = loop_at(NOON) + 20_000;
        let mut m = Money { straight: true, ..Money::default() };
        let mut feeder = Feeder::new(SCREEN_W, SCREEN_H);
        let mut px = vec![0u8; 64 * 48 * 4];
        // Before the set's first picture (the snow of tuning in), no moment to show.
        assert_eq!(m.moment(), None);
        m.frame(at, &mut Canvas { w: 64, h: 48, px: &mut px }, false);
        let first = m.moment().expect("the set's moment");
        assert_eq!(feeder.draw(first).map(<[Rect]>::to_vec), Some(vec![Rect::new(0, 0, SCREEN_W, SCREEN_H)]), "all of it, the first time");
        assert!(feeder.draw(first).is_none(), "the same moment: nothing new");
        // The ticker's next step: its rows, not the whole picture (the rant's studio holds a frame of the 60).
        m.frame(at + 17, &mut Canvas { w: 64, h: 48, px: &mut px }, false);
        let next = m.moment().expect("the next");
        assert_ne!(next, first);
        if let Some(dirty) = feeder.draw(next) {
            assert!(dirty.iter().all(|r| r.w == SCREEN_W));
        }
        // Nobody there: the set holds, and so does its moment.
        m.set_here(false);
        m.frame(at + 500, &mut Canvas { w: 64, h: 48, px: &mut px }, false);
        assert_eq!(m.moment(), Some(next));
    }

    /// What the feed costs, for each kind of shot: a second of it at 60 frames a second where the pictures go straight, as the
    /// set's moments come, the feed drawing each of them and sending what changed through the signal (crate::feed::signal); how
    /// many it drew, what each cost the thread, by the clock and in the thread's own cycles (QueryThreadCycleTime: waiting costs
    /// none), and what of that was the signal's. For measuring, built optimized (`--config profile.dev.package.pms.opt-level=3`),
    /// and with nothing else running.
    #[test]
    #[ignore = "measures, for looking at"]
    fn costs() {
        use windows::Win32::System::{Threading::GetCurrentThread, WindowsProgramming::QueryThreadCycleTime};
        let cycles = || {
            let mut c = 0u64;
            let _ = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c) };
            c
        };
        let shots: Vec<(&str, i64)> = [
            ("open: sunburst, coin, slams", Seg::Open, 2600),
            ("open: the herd", Seg::Open, 4600),
            ("rant: the studio, Max", Seg::Rant, 12_000),
            ("stampede: crash zoom", Seg::Stampede, 1500),
            ("round: the caller, studio", Seg::Fright, 4000),
            ("round: the verdict, stamped", Seg::Fright, 6500),
            ("round: the dollar card", Seg::Fright, 37_800),
            ("cutaways: a push in", Seg::Cutaways(0), 4000),
            ("diversifried: the wheel", Seg::Diversifried, 15_000),
            ("stir-fry: the wok", Seg::StirFry, 7000),
            ("interview: the call", Seg::Interview, 8000),
            ("interview: the strut", Seg::Interview, 32_000),
            ("wrap: the board", Seg::Wrap, 4000),
            ("bumper", Seg::Bumper, 1000),
        ]
        .into_iter()
        .map(|(name, seg, ms)| (name, show::starts(seg) + ms))
        .collect();
        let extra = extra_shots();
        let shots: Vec<(&str, i64)> = shots.into_iter().chain(extra.iter().map(|(n, ms)| (n.as_str(), *ms))).collect();
        let (w, h) = (64, 48);
        let mut px = vec![0u8; w * h * 4];
        // With `PMS_FONTS_OFF`, in P&D's own letters, as it was before Windows' faces.
        if std::env::var_os("PMS_FONTS_OFF").is_some() {
            crate::feed::fonts::off();
        }
        println!("{:32} {:>6} {:>9} {:>9} {:>9} {:>9} {:>8} {:>10}", "shot", "drawn", "ms avg", "ms max", "Mcyc avg", "Mcyc max", "core %", "signal ms");
        for (name, ms) in shots {
            let mut m = Money { straight: true, ..Money::default() };
            let mut feeder = Feeder::new(crate::feed::SCREEN_W, crate::feed::SCREEN_H);
            let mut signal = crate::feed::signal::Signal::new();
            let from = loop_at(NOON) + ms as u64;
            // Into it a little first, as a set comes to it, the feed's caches warm.
            for t in (from - 300..from).step_by(17) {
                m.frame(t, &mut Canvas { w, h, px: &mut px }, false);
                if let Some(parts) = m.moment().and_then(|mo| feeder.draw(mo)).map(<[crate::feed::Rect]>::to_vec) {
                    signal.encode(feeder.pixels(), &parts);
                }
            }
            let (mut n, mut all_ms, mut max_ms, mut all_c, mut max_c, mut sent) = (0, 0.0f64, 0.0f64, 0u64, 0u64, 0.0f64);
            let mut t = from;
            while t < from + 1000 {
                m.frame(t, &mut Canvas { w, h, px: &mut px }, false);
                let (began, c0) = (std::time::Instant::now(), cycles());
                let parts = m.moment().and_then(|mo| feeder.draw(mo)).map(<[crate::feed::Rect]>::to_vec);
                let drawn = began.elapsed().as_secs_f64() * 1000.0;
                if let Some(parts) = &parts {
                    signal.encode(feeder.pixels(), parts);
                }
                let (took, c) = (began.elapsed().as_secs_f64() * 1000.0, cycles() - c0);
                if parts.is_some() {
                    n += 1;
                    (all_ms, all_c, sent) = (all_ms + took, all_c + c, sent + took - drawn);
                    (max_ms, max_c) = (max_ms.max(took), max_c.max(c));
                }
                t += 1000 / 60 + u64::from(t.is_multiple_of(3));
            }
            let n1 = f64::from(n.max(1));
            println!("{name:32} {n:>6} {:>9.2} {:>9.2} {:>9.2} {:>9.2} {:>8.1} {:>10.2}", all_ms / n1, max_ms, all_c as f64 / n1 / 1e6, max_c as f64 / 1e6, all_ms / 10.0, sent / n1);
        }
    }

    /// What the set's own picture costs its thread, for a shot of each kind (`PMS_SET_SHOT` for some of them): a second at 60 frames
    /// a second where the pictures go straight, from a little before, on a set 64 by 48 and one 85 by 48; how many pictures it
    /// sent, and the thread's own cycles (QueryThreadCycleTime) a frame on average, at the most, and in all over the second. Built
    /// optimized (`--config profile.dev.package.pms.opt-level=3`), with nothing else running.
    #[test]
    #[ignore = "measures, for looking at"]
    fn set_costs() {
        let mut shots: Vec<(String, i64)> = [
            ("open: sunburst, coin, slams", Seg::Open, 2600),
            ("rant: the studio, Max", Seg::Rant, 12_000),
            ("stampede: crash zoom", Seg::Stampede, 1500),
            ("round: the verdict, stamped", Seg::Fright, 6500),
            ("diversifried: the wheel", Seg::Diversifried, 15_000),
            ("interview: the call", Seg::Interview, 8000),
            ("wrap: the board", Seg::Wrap, 4000),
            ("bumper", Seg::Bumper, 1000),
        ]
        .into_iter()
        .map(|(name, seg, ms)| (name.to_string(), show::starts(seg) + ms))
        .collect();
        shots.extend(extra_shots());
        let pick = std::env::var("PMS_SET_SHOT").unwrap_or_default();
        println!("{:36} {:>7} {:>6} {:>10} {:>10} {:>10}", "shot", "set", "sent", "Kcyc avg", "Kcyc max", "Mcyc/s");
        for (name, ms) in shots.iter().filter(|(n, _)| n.contains(pick.as_str())) {
            for (w, h) in [(64, 48), (85, 48)] {
                let mut m = Money { straight: true, ..Money::default() };
                let mut px = vec![0u8; w * h * 4];
                let from = loop_at(NOON) + *ms as u64;
                for t in (from - 300..from).step_by(17) {
                    m.frame(t, &mut Canvas { w, h, px: &mut px }, false);
                }
                let (mut n, mut sent, mut all, mut most) = (0u32, 0u32, 0u64, 0u64);
                let mut t = from;
                while t < from + 1000 {
                    let c0 = spent::cycles();
                    sent += u32::from(m.frame(t, &mut Canvas { w, h, px: &mut px }, false));
                    let c = spent::cycles() - c0;
                    (n, all, most) = (n + 1, all + c, most.max(c));
                    t += 1000 / 60 + u64::from(t.is_multiple_of(3));
                }
                println!("{name:36} {:>7} {sent:>6} {:>10.1} {:>10.1} {:>10.2}", format!("{w}x{h}"), all as f64 / f64::from(n.max(1)) / 1e3, most as f64 / 1e3, all as f64 / 1e6);
            }
        }
    }

    /// What moves on the card moves at 60 a second where the graphics card draws the studio, and as on a set where it doesn't.
    #[test]
    fn the_card_s_cameras_and_people_move_at_60_and_the_set_s_as_they_did() {
        let shots = [("the rant's studio", Seg::Rant, 12_000), ("a cutaway's push in", Seg::Cutaways(0), 4000), ("the interview's call", Seg::Interview, 8000), ("the musical", Seg::Interview, interview::SONG_FROM + 20_000)];
        for (name, seg, ms) in shots {
            let from = tick(loop_at(NOON) + (show::starts(seg) + ms) as u64, true);
            // Small, as only when it moves matters here.
            let moves = |mut feeder: Feeder| {
                let mut parts = std::collections::BTreeSet::new();
                for t in from..from + 60 {
                    feeder.draw(Moment { tick: t, w: 64, h: 48, straight: true });
                    parts.extend(feeder.feed().part().map(|(n, _, ms)| (n, ms)));
                }
                parts.len()
            };
            let (card, without) = (moves(Feeder::new(160, 120).smooth()), moves(Feeder::new(160, 120)));
            assert!(card >= 59, "{name}: {card} a second on the graphics card");
            // The rant's has a graphic sliding in at 60 for some of it.
            assert!(without < 45, "{name}: {without} a second drawn by the processor, as on the set");
        }
    }

    /// The shots of what came after the first measures (the breaks and their ads, the idents, the bump, BAD MAIL, OFF HIS
    /// CHARTS, THE DARTBOARD), for `costs`, `set_costs` and `stages` to measure as well: ms after the loop at `NOON`'s start,
    /// later loops for the ads that loop hasn't.
    fn extra_shots() -> Vec<(String, i64)> {
        let n0 = (loop_at(NOON) / show::LOOP_MS as u64) as i64;
        let mut out: Vec<(String, i64)> = vec![("break: the squeeze in".into(), show::starts(Seg::Break(0)) + 200)];
        for (i, _) in ads::DECK.iter().enumerate() {
            let at = (0..3i64).flat_map(|l| (0..2u8).flat_map(move |k| (0..2usize).map(move |j| (l, k, j)))).find(|(l, k, j)| breaks::dealt(n0 + l, *k, *j) == i);
            if let Some((l, k, j)) = at {
                let start = l * show::LOOP_MS + show::starts(Seg::Break(k)) + breaks::IN + j as i64 * (ads::LONG + breaks::GAP);
                out.push((format!("ad: {:?}", ads::DECK[i]), start + 3000));
            }
        }
        out.extend([
            ("break: the squeeze out".to_string(), show::starts(Seg::Break(1)) + breaks::LONG - 300),
            ("ident".to_string(), show::starts(Seg::Ident(0)) + 1000),
            ("bump: breaking noise".to_string(), show::starts(Seg::Noise) + 1000),
            ("mail: the letter".to_string(), show::starts(Seg::Mail) + 3500),
            ("mail: Max".to_string(), show::starts(Seg::Mail) + 8000),
            ("charts: the pen".to_string(), show::starts(Seg::Charts) + 4400),
            ("darts: a dart in".to_string(), show::starts(Seg::Darts) + 3100),
            ("takeovers: a deal".to_string(), show::starts(Seg::Takeovers) + 5500),
            ("takeovers: Max".to_string(), show::starts(Seg::Takeovers) + 17_000),
        ]);
        out
    }

    /// What each stage of the feeds' thread costs it, for a shot of each kind: the 3D (the studio, the interview's people and
    /// their room), the 2D round it (the show's graphics, the package, the ticker, the rows that changed), the signal, and the
    /// present to the card's surface (straight.rs; left out on a machine without a graphics card). First every moment of a second
    /// at 60 a second, each drawn: by the clock, and in the thread's own cycles. Then three seconds in real time, as the thread
    /// has them, a moment drawn only if it's the latest when the one before is done: how many it drew a second, and what the
    /// thread spent a second. Built optimized (`--config profile.dev.package.pms.opt-level=3`), with nothing else running.
    #[test]
    #[ignore = "measures, for looking at"]
    fn stages() {
        use crate::feed::{FEED_H, FEED_W, Rect, SCREEN_H, SCREEN_W};
        use std::time::{Duration, Instant};
        let (shots, extra) = (super::shots::each(), extra_shots());
        let shots: Vec<(&str, i64)> = shots.into_iter().chain(extra.iter().map(|(n, ms)| (n.as_str(), *ms))).collect();
        let thread_ms = || {
            use windows::Win32::{Foundation::FILETIME, System::Threading::{GetCurrentThread, GetThreadTimes}};
            let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
            let _ = unsafe { GetThreadTimes(GetCurrentThread(), &mut a, &mut b, &mut k, &mut u) };
            let t = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime)) as f64 / 10_000.0;
            t(k) + t(u)
        };
        let mut straight = pms_draw::straight::Straight::new(FEED_W as u32, FEED_H as u32).map_err(|e| println!("no surface, so no present: {e}")).ok();
        let moment = |now: u64| Moment { tick: tick(now, true), w: 64, h: 48, straight: true };
        // The studio on the graphics card, as the feeds' thread has it (the device the feed's surface is presented with), and by
        // solid; `PMS_FEED_ONLY=cpu` or `gpu` for one of them.
        let only = std::env::var("PMS_FEED_ONLY").unwrap_or_default();
        let modes: Vec<bool> = [false, true].into_iter().filter(|g| only.is_empty() || (only == "gpu") == *g).filter(|g| !g || straight.is_some()).collect();
        println!("{:30} {:>6} | {:>13} {:>13} {:>13} {:>13} {:>13} | {:>7} {:>9} {:>9}", "shot", "drawn", "3D ms/Mcyc", "2D ms/Mcyc", "signal", "present", "all", "real/s", "cpu ms/s", "Mcyc/s");
        let pick = std::env::var("PMS_FEED_SHOT").unwrap_or_default();
        for ((name, ms), on_gpu) in shots.iter().filter(|(n, _)| n.contains(pick.as_str())).flat_map(|s| modes.iter().map(move |g| (*s, *g))) {
            pms_draw::gpu::give(if on_gpu { pms_draw::straight::held() } else { None });
            let name = format!("{name}{}", if on_gpu { " (GPU)" } else { "" });
            let mut feeder = Feeder::new(SCREEN_W, SCREEN_H);
            let mut signal = crate::feed::signal::Signal::new();
            let from = loop_at(NOON) + ms as u64;
            // On the graphics card, its shaders compiled first, drawing a little before the shot meanwhile.
            let warm = Instant::now();
            while on_gpu && !feeder.gpu_ready() && warm.elapsed() < Duration::from_secs(20) {
                feeder.draw(moment(from - 2000 + warm.elapsed().as_millis() as u64 % 1700));
            }
            // A moment drawn, as the thread draws it: what each stage cost, in cycles and ms, if anything changed.
            let mut frame = |now: u64| -> Option<[(u64, f64); 4]> {
                spent::take();
                let (c0, t0) = (spent::cycles(), Instant::now());
                let parts = feeder.draw(moment(now)).map(<[Rect]>::to_vec);
                let (c1, t1) = (spent::cycles(), Instant::now());
                let three_d = spent::take();
                let parts = parts?;
                let sent = signal.encode(feeder.pixels(), &parts).to_vec();
                let (c2, t2) = (spent::cycles(), Instant::now());
                if let Some(s) = straight.as_mut() {
                    s.present_parts(FEED_W as u32, FEED_H as u32, signal.raster(), &sent).expect("presented");
                }
                let (c3, t3) = (spent::cycles(), Instant::now());
                let ms = |a: Instant, b: Instant| (b - a).as_secs_f64() * 1000.0;
                Some([three_d, (c1 - c0 - three_d.0, ms(t0, t1) - three_d.1), (c2 - c1, ms(t1, t2)), (c3 - c2, ms(t2, t3))])
            };
            // Into it a little first, as a set comes to it, the feed's caches warm.
            for t in (from - 300..from).step_by(17) {
                frame(t);
            }
            let (mut n, mut sum) = (0u32, [(0u64, 0.0f64); 4]);
            let mut t = from;
            while t < from + 1000 {
                if let Some(stages) = frame(t) {
                    n += 1;
                    for (s, add) in sum.iter_mut().zip(stages) {
                        (s.0, s.1) = (s.0 + add.0, s.1 + add.1);
                    }
                }
                t += 1000 / 60 + u64::from(t.is_multiple_of(3));
            }
            // In real time: the latest moment, whenever the last is done.
            let (began, cpu0, cyc0) = (Instant::now(), thread_ms(), spent::cycles());
            let (mut drawn, mut last) = (0u32, None);
            while began.elapsed() < Duration::from_secs(3) {
                let now = from + began.elapsed().as_millis() as u64;
                let m = moment(now);
                if last == Some(m.tick) {
                    std::thread::sleep(Duration::from_millis(1));
                    continue;
                }
                last = Some(m.tick);
                frame(now);
                drawn += 1;
            }
            let (cpu, cyc) = ((thread_ms() - cpu0) / 3.0, (spent::cycles() - cyc0) as f64 / 3.0 / 1e6);
            let n1 = f64::from(n.max(1));
            let cell = |s: (u64, f64)| format!("{:6.2}/{:6.2}", s.1 / n1, s.0 as f64 / n1 / 1e6);
            let all = sum.iter().fold((0, 0.0), |a, s| (a.0 + s.0, a.1 + s.1));
            println!("{name:30} {n:>6} | {} {} {} {} {} | {:>7.1} {cpu:>9.1} {cyc:>9.1}", cell(sum[0]), cell(sum[1]), cell(sum[2]), cell(sum[3]), cell(all), f64::from(drawn) / 3.0);
        }
    }

    /// What the feed's letters hold through a whole loop, for measuring: the feed drawn every half second of it, from cold, as a card
    /// opened at its start would be; the most its letters' pictures (crate::feed::fonts) held at once.
    #[test]
    #[ignore = "measures"]
    fn letters_held() {
        let mut feeder = Feeder::new(crate::feed::SCREEN_W, crate::feed::SCREEN_H);
        let (mut most, began) = (0, std::time::Instant::now());
        for ms in (0..show::LOOP_MS as u64).step_by(500) {
            feeder.draw(Moment { tick: tick(loop_at(NOON) + ms, true), w: 64, h: 48, straight: true });
            most = most.max(crate::feed::fonts::held());
        }
        println!("a loop's letters: {:.2} MB at the most ({:.1} s)", most as f64 / 1048576.0, began.elapsed().as_secs_f64());
    }

    /// The feed's previews, for looking at: at each of the moments in `PMS_FEED_MOMENTS` (ms into the loop, by commas), the set
    /// (`PMS_FEED_SET`, `64x48` unless it says) and its feed, each as raw RGB in `PMS_FEED_PREVIEW` (a folder), named for the
    /// moment; with `PMS_FEED_GPU`, its studio drawn on the graphics card. Nothing without the folder.
    #[test]
    #[ignore = "writes pictures, for looking at"]
    fn previews() {
        let Some(dir) = std::env::var_os("PMS_FEED_PREVIEW") else { return };
        let dir = std::path::PathBuf::from(dir);
        if std::env::var_os("PMS_FONTS_OFF").is_some() {
            crate::feed::fonts::off();
        }
        let (w, h) = std::env::var("PMS_FEED_SET").ok().and_then(|s| s.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).unwrap_or((64, 48));
        // Or, `ads`, each of the ads a second and a half, three and six seconds in, named for where in their loop they are.
        let asked = std::env::var("PMS_FEED_MOMENTS").unwrap_or_default();
        let moments: Vec<u64> = if asked == "ads" {
            let ads: Vec<(String, i64)> = extra_shots().into_iter().filter(|(n, _)| n.starts_with("ad: ")).collect();
            for (name, ms) in &ads {
                println!("{name}: {ms}");
            }
            ads.iter().flat_map(|(_, ms)| [ms - 1500, *ms, ms + 3000].map(|ms| ms as u64)).collect()
        } else {
            asked.split(',').filter_map(|s| s.trim().parse().ok()).collect()
        };
        // `PMS_DEALS`: made-up deals for the takeovers, as they go to the studio (deals.rs's `said`), split by `;`.
        if let Ok(deals) = std::env::var("PMS_DEALS") {
            deals::tell(deals::heard(&deals.replace(';', "\n")));
        }
        println!("the takeovers start at {}", show::starts(Seg::Takeovers));
        let rgb = |px: &[u8]| px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]).collect::<Vec<u8>>();
        let mut m = Money { straight: true, ..Money::default() };
        // With `PMS_FEED_GPU`, its studio on the graphics card, as the feeds' thread draws it: on the device a surface of the
        // feed's size has, its shaders compiled first.
        let surface = std::env::var_os("PMS_FEED_GPU").and_then(|_| pms_draw::straight::Straight::new(crate::feed::FEED_W as u32, crate::feed::FEED_H as u32).ok());
        pms_draw::gpu::give(surface.as_ref().and_then(|_| pms_draw::straight::held()));
        let mut feeder = Feeder::new(crate::feed::SCREEN_W, crate::feed::SCREEN_H);
        let warm = std::time::Instant::now();
        while surface.is_some() && !feeder.gpu_ready() && warm.elapsed() < std::time::Duration::from_secs(20) {
            feeder.draw(Moment { tick: tick(loop_at(NOON) + 20_000 + warm.elapsed().as_millis() as u64 % 1700, true), w, h, straight: true });
        }
        assert!(surface.is_none() || feeder.gpu_ready(), "the studio on the graphics card");
        let mut signal = crate::feed::signal::Signal::new();
        let mut px = vec![0u8; w * h * 4];
        for ms in moments {
            let now = loop_at(NOON) + ms;
            // From a little before, as a set would come to it.
            for back in [100u64, 50, 17, 0] {
                m.frame(now - back, &mut Canvas { w, h, px: &mut px }, false);
                if let Some(mo) = m.moment() {
                    feeder.draw(mo);
                }
            }
            signal.encode(feeder.pixels(), &[crate::feed::Rect::new(0, 0, crate::feed::SCREEN_W, crate::feed::SCREEN_H)]);
            std::fs::write(dir.join(format!("set-{ms:06}.rgb")), rgb(&px)).unwrap();
            std::fs::write(dir.join(format!("feed-{ms:06}.rgb")), rgb(feeder.pixels())).unwrap();
            std::fs::write(dir.join(format!("raster-{ms:06}.rgb")), rgb(signal.raster())).unwrap();
        }
    }
}
