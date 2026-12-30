//! P&D's feed, in the Media Pimper's card beside a TV's remote (crate::feed): BAD MONEY's screen as the channel drew it, 640 by 480
//! and 4:3 (which crate::feed sends as NTSC and a tuner card captures), drawn for that size. It's the set's show, in step with the set at every moment, and drawn by the same run-down (show.rs): each part
//! of it, the studio in 3D and every graphic over it, is drawn for the feed's moment, which is the set's, by the same code the
//! set's picture is, at the feed's size and with its letters (draw.rs's `fine_letters`: smooth, condensed for the package and
//! heavy for the titles). So it can't drift: what slams or slides, the studio's camera and Max's pose, the ticker's place and
//! words, the stocks' numbers, all come from the one moment, which the set decides (`Money::frame`, which keeps the 60th of a
//! second it last showed) and the feed reads.
//!
//! Laid out as broadcast graphics were (crate::feed::safe): the package's words and the titles inside the title safe area, the
//! ticker's going by in its width and fading at its sides; its bars, the studio and the backgrounds out to the frame's edges.
//! What's composed on the screen (the titles, the slams, the herds) is the set's composition at the feed's size; the package (the
//! ticker, the top bar, the lower thirds, the bug) is at its own, smaller, as a 2000s business channel's was at 480 lines
//! (`Lay::feed`). The ticker is the set's, followed (ticker.rs's `follow`), with as many bands.
//!
//! It's drawn on the feeds' thread (crate::feed), never a set's, from the moments the set gives it (`Money::moment`): what it needs
//! besides, the loop's episode and the set's own ticker, it makes for itself, as both are the same for the same moment wherever
//! they're made (`Feeder`). It costs only while the card's open, and only as often as the set's picture changes: the part's picture
//! as often as its pace (60 a second while something slams or slides, the studio 30 at most), the ticker every frame it moves; a
//! moment it's too late for, it never draws, as it draws the set's latest. What changes is only the rows that did (`dirty`).
//! With the studio on the graphics card, what moves at all moves at 60 a second (show.rs's `sixty`). Drawn by the processor, or for a while
//! after too many 60ths are missed (`Keeps`: some of every picture is the processor's work), it keeps to the set's pace: an even 20 or 30
//! looks better than a 60 with holes in it.

use std::time::{Duration, Instant};

use super::draw::{Img, fine_letters};
#[cfg(test)]
use super::draw::chrome_extent;
use super::package::{self, Lay};
use super::show::{self, Episode, Plates, Seg};
use super::ticker::{NAVY, Ticker};
use super::{LOOP_TICKS, Moment, SLOW_FPS, TICKER_FROM, TICKS, bar_items, moment};
use crate::feed::Rect;
#[cfg(test)]
use crate::feed::{SCREEN_H, SCREEN_W};

/// The feed: how big it is (crate::feed's size, but for trying it), what it last drew, and for which of the set's moments.
pub(super) struct Feed {
    w: usize,
    h: usize,
    /// The studio, filmed at the feed's size, kept from one picture to the next as the set's is.
    plates: Plates,
    /// What the part of the show last drew, and for which moment of it.
    upper: Img,
    upper_for: Option<(i64, Seg, i64, Lay, bool)>,
    /// The ticker, following the set's: for which loop, and the set laid out as it was.
    ticker: Option<(i64, Lay, Ticker)>,
    /// The picture as it's put together, as it went out, and which rows of it changed since the one before.
    out: Img,
    shown: Img,
    dirty: Vec<Rect>,
    /// The set's moment (its 60th of a second) and its layout, as the feed last drew them.
    drawn: Option<(i64, Lay)>,
    /// How far along its lap the ticker's main band was, as it was last drawn, if it was: for measuring how evenly it goes.
    ticker_at: Option<i64>,
    /// Whether its pictures are done in time to move at 60.
    keeps: Keeps,
    /// For trying it without a graphics card: at 60 all the same.
    #[cfg(test)]
    always_smooth: bool,
}

/// Whether pictures are done in time for there to be 60 a second.
struct Keeps {
    /// The last 60th of a second one was drawn for; and how many are missed for each that's drawn, going by the last hundred or so.
    last: Option<i64>,
    missed: f32,
    /// They weren't: not at 60 again before then, and how long that is the next time.
    till: Option<Instant>,
    wait: Duration,
}

impl Keeps {
    /// How many missed is too many: with one in six, it shows.
    const MOST: f32 = 0.2;

    fn new() -> Keeps {
        Keeps { last: None, missed: 0.0, till: None, wait: Duration::from_secs(30) }
    }

    /// (And there aren't while something else wants all of the PC.)
    fn up(&self, now: Instant) -> bool {
        crate::pressure::way() < crate::others::Way::Small && self.till.is_none_or(|till| now >= till)
    }

    /// One's drawn for the `tick`th 60th of a second, all that moves moving at that. A lot missed at once is the set's doing (it's
    /// been still, or put on by hand), and a few now and then are nothing.
    fn drew(&mut self, tick: i64, now: Instant) {
        let missed = self.last.replace(tick).map_or(0, |last| tick - last - 1);
        if (0..=6).contains(&missed) {
            self.missed += (missed as f32 - self.missed) / 100.0;
        }
        if self.missed > Self::MOST {
            (self.last, self.missed, self.till) = (None, 0.0, Some(now + self.wait));
            self.wait = (self.wait * 2).min(Duration::from_secs(300));
        }
    }
}

impl Feed {
    pub fn new(w: usize, h: usize) -> Feed {
        Feed { w, h, plates: Plates::on_gpu(), upper: Img::default(), upper_for: None, ticker: None, out: Img::default(), shown: Img::new(w, h), dirty: Vec::new(), drawn: None, ticker_at: None, keeps: Keeps::new(), #[cfg(test)] always_smooth: false }
    }

    /// Whether what moves moves at 60 a second: while the graphics card draws the studio, in time. What it needs for that is seen to
    /// if it isn't there yet, whatever's on: a part with no studio in it moves at 60 too.
    fn smooth(&mut self) -> bool {
        #[cfg(test)]
        if self.always_smooth {
            return true;
        }
        self.plates.gpu_now() && self.keeps.up(Instant::now())
    }

    pub fn pixels(&self) -> &[u8] {
        &self.shown.px
    }

    /// The parts of the picture the last frame changed.
    pub fn dirty(&self) -> &[Rect] {
        &self.dirty
    }

    /// The feed at the set's moment, `tick` (its 60th of a second since 1970), in `ep`, its loop: the set laid out as `set`, its
    /// ticker `set_ticker` (if it's up), its pictures at most `most` a second (the set's: 60 where they go straight, 20 where
    /// they go through Explorer), all that moves at 60 a second if it's `smooth`. Whether anything changed: what did is in
    /// `dirty`.
    pub fn draw(&mut self, tick: i64, ep: &Episode, set: &Lay, set_ticker: Option<&Ticker>, most: i64, smooth: bool) -> bool {
        self.dirty.clear();
        if self.drawn == Some((tick, *set)) {
            return false;
        }
        // Its first picture goes up whole, whatever was on the surface before (THC's, if the set was there).
        let first = self.drawn.is_none();
        self.drawn = Some((tick, *set));
        self.ticker_at = None;
        let _fine = fine_letters();
        let _sixty = show::sixty(smooth);
        let (n, f) = (tick.div_euclid(LOOP_TICKS), tick.rem_euclid(LOOP_TICKS));
        let lay = Lay::feed(self.w, self.h, set.two);
        // The part's own picture, for the set's moment of it, as often as it changes; what's up round it, as the set has it.
        let (seg, at, _, _) = moment(f, ep, most);
        let look = show::look(seg, at, ep, set);
        let key = (n, seg, at, lay, look.ticker);
        if self.upper_for != Some(key) {
            self.upper.resize(self.w, self.h);
            show::draw(seg, at, &mut show::Ctx { lay, ep, plates: &mut self.plates }, &mut self.upper, look.rows(&lay));
            self.upper_for = Some(key);
        }
        self.out.resize(self.w, self.h);
        self.out.px.copy_from_slice(&self.upper.px);
        // Over it, the package: the ticker (the set's, followed), the top bar, the bug, LIVE?.
        let mut jolt = (0, 0);
        if look.ticker
            && let Some(set_ticker) = set_ticker
        {
            if self.ticker.as_ref().is_none_or(|(tn, tl, _)| *tn != n || tl != set) {
                let t = Ticker::follow(set_ticker, &ep.snap, &ep.ticker_calls(), ep.seed, lay.w, lay.t, (lay.left, lay.right));
                self.ticker = Some((n, *set, t));
            }
            if let Some((.., t)) = &self.ticker {
                let fine_from = (show::starts(Seg::Wrap) + 13_000) * TICKS / 1000;
                let fine = (fine_from..fine_from + set_ticker.fine_frames()).contains(&f).then_some(fine_from);
                let y = look.ticker_y(&lay);
                t.draw(&mut self.out, y, f, fine);
                self.ticker_at = Some(t.at(f));
                // Under the ticker, navy out to the foot of the frame, going dark.
                let foot = y + lay.tick;
                self.out.rect_v(0, foot, lay.w, lay.h - foot, NAVY, [3, 6, 22]);
            }
            jolt = set_ticker.jolt(f, ep.seed);
        }
        let clock = crate::lang::money::CLOCK.with(&[("time", &ep.snap.clock())]);
        let mut y = lay.top;
        if look.top_bar {
            package::top_bar(&mut self.out, &lay, &bar_items(ep, &clock), f);
            y = lay.bar + lay.t;
        }
        if look.bug {
            package::bug(&mut self.out, &lay, y, f, &clock);
        }
        if look.live {
            package::live(&mut self.out, &lay, y);
        }
        // The set's jolt, as far across the feed as it goes across the set.
        let k = lay.u as f32 / set.u.max(1) as f32;
        let (dx, dy) = (((look.shake.0 + jolt.0) as f32 * k).round() as i32, ((look.shake.1 + jolt.1) as f32 * k).round() as i32);
        if (dx, dy) != (0, 0) {
            let mut moved = Img::default();
            moved.copy_moved(&self.out, dx, dy);
            self.out = moved;
        }
        self.dirty = if first { vec![Rect::new(0, 0, self.w, self.h)] } else { changed_rows(&self.shown, &self.out, self.w, self.h) };
        if self.dirty.is_empty() {
            return false;
        }
        std::mem::swap(&mut self.shown, &mut self.out);
        true
    }
}

#[cfg(test)]
impl Feed {
    /// The set's moment it last drew: its 60th of a second.
    pub fn drawn_at(&self) -> Option<i64> {
        self.drawn.map(|(t, _)| t)
    }

    /// The part it last drew, and how far into it: its loop, the part, and the ms.
    pub fn part(&self) -> Option<(i64, Seg, i64)> {
        self.upper_for.map(|(n, s, ms, ..)| (n, s, ms))
    }

    /// Its ticker, if it's had one up.
    pub fn ticker(&self) -> Option<&Ticker> {
        self.ticker.as_ref().map(|(.., t)| t)
    }
}

/// P&D's feed on the feeds' thread: its screen, and what it makes for itself to draw the set's moments: the loop's episode, and
/// the set's ticker, laid out in the TVs' dots as the set's is, for the feed's to follow.
pub(crate) struct Feeder {
    feed: Feed,
    episode: Option<Episode>,
    set_ticker: Option<(i64, Lay, Ticker)>,
}

impl Feeder {
    /// A screen `w` by `h` (crate::feed's `SCREEN_W` by `SCREEN_H`, but for trying it).
    pub fn new(w: usize, h: usize) -> Feeder {
        Feeder { feed: Feed::new(w, h), episode: None, set_ticker: None }
    }

    /// The screen at the set's moment `m`, if anything in it changed: the parts that did.
    pub fn draw(&mut self, m: Moment) -> Option<&[Rect]> {
        #[cfg(test)]
        let m = m.at(m.tick + super::shots::MOVED.load(std::sync::atomic::Ordering::Relaxed));
        let n = m.tick.div_euclid(LOOP_TICKS);
        if self.episode.as_ref().is_none_or(|e| e.n != n) {
            self.episode = Some(Episode::new(n));
        }
        let ep = self.episode.as_ref()?;
        let smooth = self.feed.smooth();
        let _sixty = show::sixty(smooth);
        let set = Lay::new(m.w, m.h);
        // The set's pictures may be going through Explorer, which takes fewer: the card's don't.
        let most = if m.straight || smooth { TICKS } else { SLOW_FPS };
        // The set's ticker, as the set lays it out (in its dots: this isn't the feed's drawing), while it's up there.
        let (seg, at, _, _) = moment(m.tick.rem_euclid(LOOP_TICKS), ep, most);
        if show::look(seg, at, ep, &set).ticker && self.set_ticker.as_ref().is_none_or(|(tn, tl, _)| *tn != n || *tl != set) {
            let t = Ticker::new(&ep.snap, &ep.ticker_calls(), ep.seed, set.w, set.u, set.two, TICKER_FROM, LOOP_TICKS);
            self.set_ticker = Some((n, set, t));
        }
        let set_ticker = self.set_ticker.as_ref().filter(|(tn, tl, _)| *tn == n && *tl == set).map(|(.., t)| t);
        if smooth {
            self.feed.keeps.drew(m.tick, Instant::now());
        }
        if self.feed.draw(m.tick, ep, &set, set_ticker, most, smooth) { Some(self.feed.dirty()) } else { None }
    }

    /// The screen as it was last drawn, BGRA.
    pub fn pixels(&self) -> &[u8] {
        self.feed.pixels()
    }

    /// How far along its lap the ticker was, as it was last drawn: for measuring how evenly it goes (crate::feed's thread).
    pub fn ticker_at(&self) -> Option<i64> {
        self.feed.ticker_at
    }

    /// What the card says about what's on at the set's moment `m` (crate::feed's `about`): the show, or the part of it with a
    /// name of its own.
    pub fn about(m: Moment) -> String {
        let (n, f) = (m.tick.div_euclid(LOOP_TICKS), m.tick.rem_euclid(LOOP_TICKS));
        let ms = super::tick_ms(f);
        crate::feed::about(&clip(n, ms))
    }
}

#[cfg(test)]
impl Feeder {
    pub(super) fn feed(&self) -> &Feed {
        &self.feed
    }

    /// At 60 a second from here on, as with a graphics card, without one.
    pub(super) fn smooth(mut self) -> Feeder {
        self.feed.always_smooth = true;
        self
    }

    /// Whether its studio's drawn on the graphics card now.
    pub(super) fn gpu_ready(&self) -> bool {
        self.feed.plates.gpu_ready()
    }
}

/// The rows of `now` that aren't as they are in `was` (both `w` by `h`), as runs of whole rows.
fn changed_rows(was: &Img, now: &Img, w: usize, h: usize) -> Vec<Rect> {
    let row = w * 4;
    let mut out: Vec<Rect> = Vec::new();
    for y in 0..h {
        if was.px[y * row..(y + 1) * row] != now.px[y * row..(y + 1) * row] {
            match out.last_mut() {
                Some(r) if r.bottom() == y => r.h += 1,
                _ => out.push(Rect::new(0, y, w, 1)),
            }
        }
    }
    out
}

/// What the card's title bar says is on, `ms` into loop `n`: the show, or the part of it that has a name of its own, as the
/// show's own titles say it; in a break, the ad that's on, or the network.
pub(super) fn clip(n: i64, ms: i64) -> String {
    use crate::lang::money as t;
    let (seg, at, _) = show::segment(ms);
    let [a, b] = match seg {
        Seg::Break(k) => return super::breaks::clip(n, k, at).unwrap_or_else(|| "P&D".to_string()),
        Seg::Ident(_) => return "P&D".to_string(),
        Seg::Noise => [t::NOISE_1, t::NOISE_2],
        Seg::Mail => [t::MAIL_1, t::MAIL_2],
        Seg::Charts => [t::CHARTS_1, t::CHARTS_2],
        Seg::Darts => [t::DARTS_1, t::DARTS_2],
        Seg::Takeovers => [t::TAKEOVER_1, t::TAKEOVER_2],
        Seg::Stampede => return t::STAMPEDE.t().to_string(),
        Seg::Fright => [t::FRIGHT_1, t::FRIGHT_2],
        Seg::Diversifried => [t::DIV_1, t::DIV_2],
        Seg::StirFry => [t::BEAR_1, t::BEAR_2],
        Seg::Interview => [t::INTERVIEW_1, t::INTERVIEW_2],
        Seg::Wrap => [t::WRAP_1, t::WRAP_2],
        Seg::Open | Seg::Rant | Seg::Cutaways(_) | Seg::Bumper => [t::TITLE_1, t::TITLE_2],
    };
    format!("{} {}", a.t(), b.t())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_too_slow_for_60_a_second_go_back_to_the_set_s_pace_for_a_while() {
        let (mut keeps, now) = (Keeps::new(), Instant::now());
        // Nearly every one, with a few missed now and then, and the set still for a minute.
        let mut tick = 0;
        for i in 0..600 {
            tick += if i == 300 { 3600 } else if i % 50 == 0 { 5 } else { 1 };
            keeps.drew(tick, now);
        }
        assert!(keeps.up(now), "{}", keeps.missed);
        // Every other one missed: not for half a minute, then again, and then for twice as long.
        for wait in [30, 60, 120, 240, 300, 300] {
            let from = now + Duration::from_secs(10_000);
            keeps.till = None;
            let n = (0..200)
                .take_while(|_| {
                    tick += 2;
                    keeps.drew(tick, from);
                    keeps.up(from)
                })
                .count();
            assert!((10..60).contains(&n), "{n} pictures to tell");
            assert!(!keeps.up(from + Duration::from_secs(wait - 1)) && keeps.up(from + Duration::from_secs(wait)), "{wait}");
        }
    }

    #[test]
    fn only_the_rows_that_changed_are_sent() {
        let (a, mut b) = (Img::new(SCREEN_W, SCREEN_H), Img::new(SCREEN_W, SCREEN_H));
        assert!(changed_rows(&a, &b, SCREEN_W, SCREEN_H).is_empty());
        b.rect(10, 20, 5, 3, [255, 0, 0]);
        b.rect(0, 100, 1, 1, [0, 255, 0]);
        assert_eq!(changed_rows(&a, &b, SCREEN_W, SCREEN_H), [Rect::new(0, 20, SCREEN_W, 3), Rect::new(0, 100, SCREEN_W, 1)]);
    }

    /// Each pixel of `img` outside `safe` that isn't black (nothing drawn) nor one of `bars` (what may go out to the edges), as
    /// where it is and its color.
    fn outside(img: &Img, safe: Rect, bars: &[[u8; 3]]) -> Vec<(i32, i32, [u8; 3])> {
        let mut out = Vec::new();
        for y in 0..img.h as i32 {
            for x in 0..img.w as i32 {
                let inside = safe.holds(Rect::new(x as usize, y as usize, 1, 1));
                let c = img.get(x, y);
                if !inside && c != [0, 0, 0] && !bars.contains(&c) {
                    out.push((x, y, c));
                }
            }
        }
        out
    }

    #[test]
    fn the_package_and_the_titles_are_laid_out_inside_the_safe_areas() {
        use super::super::package::{self as pk, Item, Tab};
        use super::super::ticker::{GOLD, NAVY, NAVY_TOP, ORANGE};
        use crate::lang::money as t;
        let safe = crate::feed::safe::title(SCREEN_W, SCREEN_H);
        let action = crate::feed::safe::action(SCREEN_W, SCREEN_H);
        // The set's ticker, laid out in the TVs' dots, to follow.
        let snap = super::super::market::snapshot(1_764_340_200_000);
        let set_lay = Lay::new(64, 48);
        let set = Ticker::new(&snap, &[(3, true)], 7, set_lay.w, set_lay.u, set_lay.two, 480, 12_000);
        let _fine = fine_letters();
        for two in [false, true] {
            let lay = Lay::feed(SCREEN_W, SCREEN_H, two);
            assert_eq!((lay.left, lay.top, lay.right, lay.bottom), (safe.x as i32, safe.y as i32, safe.right() as i32, safe.bottom() as i32), "words go in the title safe area");
            assert_eq!(lay.view + lay.tick, lay.bottom, "the ticker's rows end at its foot");
            let blank = || Img::new(SCREEN_W, SCREEN_H);
            // The top bar: its words inside, its band out to the edges.
            let items: Vec<Item> = ["DOH", "S&PEE", "PMX", "NASTY"].iter().map(|n| Item { name: n.to_string(), rest: vec![("12,345.67".into(), [255, 255, 255]), ("▲1.23".into(), [40, 230, 80])] }).collect();
            let mut img = blank();
            pk::top_bar(&mut img, &lay, &items, 10);
            assert_eq!(outside(&img, safe, &[NAVY, NAVY_TOP, GOLD]), [], "the top bar");
            // LIVE?, the bug, the camera's readout: wholly inside.
            let mut img = blank();
            pk::live(&mut img, &lay, lay.bar + lay.t);
            pk::bug(&mut img, &lay, lay.bar + lay.t, 10, "12:59 ET");
            pk::bug(&mut img, &lay, lay.bar + lay.t, 330, "12:59 ET");
            assert_eq!(outside(&img, safe, &[]), [], "LIVE? and the bug");
            // A lower third, the headline bar, the struck call, at rest: their words inside, their bars out to the edges.
            let mut img = blank();
            pk::lower_third(&mut img, &lay, lay.view - 8 * lay.t, Tab::Bolt, "BUBBA, MOBILE", (1.0, 0.0), 1);
            assert_eq!(outside(&img, safe, &[ORANGE, [255, 160, 90], [240, 242, 248], [150, 160, 190]]), [], "a lower third");
            let mut img = blank();
            pk::headline(&mut img, &lay, lay.view - pk::headline_tall(&lay) - lay.t, ["THAT WAS LUNCH", "BUY IT ANYWAY"], (1.0, 0.0), 1);
            assert_eq!(outside(&img, safe, &[NAVY, GOLD, [20, 90, 210], [90, 150, 240], [10, 40, 120]]), [], "the headline bar");
            let mut img = blank();
            pk::struck(&mut img, &lay, lay.top, t::SAID_EXPERTS.t(), t::SAID_HOLD.t(), 1.0);
            assert_eq!(outside(&img, safe, &[[8, 12, 30], [60, 64, 90]]), [], "the struck call");
            // The ticker, cruising, revving and stopped on a mover: its words go by inside, fading out at its sides.
            let follows = Ticker::follow(&set, &snap, &[(3, true)], 7, lay.w, lay.t, (lay.left, lay.right));
            for frame in (500..6000).step_by(37) {
                let mut img = blank();
                follows.draw(&mut img, lay.view, frame, None);
                let band: Vec<[u8; 3]> = (lay.view..lay.view + lay.tick).flat_map(|y| [img.get(0, y), img.get(lay.w - 1, y)]).collect();
                assert_eq!(outside(&img, Rect::new(safe.x, 0, safe.w, SCREEN_H), &band), [], "the ticker at frame {frame}");
            }
        }
        // Every title, slam and stamp of the show fits across the safe area, its edge and its stamp's box and all, at the smallest
        // the show draws it, in every language; and that's no smaller than what's said is.
        let lay = Lay::feed(SCREEN_W, SCREEN_H, false);
        for language in 0..crate::lang::LANGUAGES.len() {
            for id in t::all() {
                let key = id.key();
                let big = ["title_", "fright_", "div_", "bear_", "wrap_1", "wrap_2", "interview_", "ready_", "back_", "dollar_", "order_", "verdict_", "mood_", "gag_", "reply_", "pattern_", "mail_1", "mail_2", "charts_1", "charts_2", "darts_1", "darts_2", "noise_1", "noise_2"].iter().any(|k| key.starts_with(k))
                    || ["stampede", "no", "chop", "buzzer", "wrong_1", "wrong_2", "best_of", "noise_nothing", "charts_verdict", "darts_win", "darts_lose", "darts_miss"].contains(&key);
                if !big {
                    continue;
                }
                let said = crate::lang::fill(id.of(language), &[("sector", &"WWWWW")]);
                for line in said.split('\n') {
                    let du = lay.stamp_fits(line, 1);
                    assert!(chrome_extent(line, du) + 4 * lay.u <= lay.room() && du >= lay.said(), "{}: {key}: {line:?} is too wide for the safe area", crate::lang::LANGUAGES[language].code);
                }
            }
        }
        // And everything that moves stays in action safe: the bug and LIVE? (as above, in title safe) and the jolt's furthest.
        assert!(action.holds(safe));
    }

    #[test]
    fn every_text_has_its_letters_in_the_feeds_faces_in_every_language() {
        use crate::lang::money as t;
        for language in 0..crate::lang::LANGUAGES.len() {
            for id in t::all() {
                let said: String = id.of(language).split('{').enumerate().map(|(i, part)| if i == 0 { part } else { part.split_once('}').map_or(part, |(_, rest)| rest) }).collect();
                for line in said.split('\n') {
                    assert!(crate::feed::sans::has_all(line), "{} [money] {}: {line:?} has a letter the feed's faces haven't", crate::lang::LANGUAGES[language].code, id.key());
                }
            }
        }
        // What the market fills in: the symbols, the prices, the arrows, the block trades' sizes, the bug.
        for s in &super::super::market::STOCKS {
            assert!(crate::feed::sans::has_all(s.sym), "{}", s.sym);
        }
        assert!(crate::feed::sans::has_all("0123456789.,%+-▲▼$&@ P&D"));
    }

    #[test]
    fn the_cards_clip_is_the_show_or_the_part_with_a_name() {
        let both = |a: crate::lang::money::Id, b: crate::lang::money::Id| format!("{} {}", a.t(), b.t());
        assert_eq!(clip(3, 0), both(crate::lang::money::TITLE_1, crate::lang::money::TITLE_2));
        assert_eq!(clip(3, show::starts(Seg::Fright) + 10), both(crate::lang::money::FRIGHT_1, crate::lang::money::FRIGHT_2));
        assert_eq!(clip(3, show::starts(Seg::Wrap)), both(crate::lang::money::WRAP_1, crate::lang::money::WRAP_2));
        // In a break, the ad that's on, each its own clip.
        let first = show::starts(Seg::Break(0)) + super::super::breaks::IN + 100;
        let second = first + super::super::ads::LONG + super::super::breaks::GAP;
        assert_eq!(clip(3, first), super::super::ads::name(super::super::breaks::dealt(3, 0, 0)));
        assert_ne!(clip(3, first), clip(3, second));
        assert_eq!(clip(3, show::starts(Seg::Ident(0)) + 10), "P&D");
    }
}

/// What the feed's parts cost, each alone, for measuring (built optimized, as `costs` in mod.rs says): the studio, at the set's
/// twice finer and as it's shown, its camera still and moving; the full-frame wipes; the slams' letters; a beast.
#[cfg(test)]
mod parts_cost {
    use super::super::draw::{Img, Sprite, fine_letters};
    use super::super::mograph::{Beast, beast, sunburst};
    use super::super::studio::{self, Arms, Lens, Mouth, Pose, Scene, Studio, View};

    fn time(name: &str, n: u32, mut f: impl FnMut(u32)) {
        let t = std::time::Instant::now();
        for i in 0..n {
            f(i);
        }
        println!("{name:40} {:8.2} ms", t.elapsed().as_secs_f64() * 1000.0 / f64::from(n));
    }

    #[test]
    #[ignore = "measures"]
    fn parts() {
        let _fine = fine_letters();
        let mut img = Img::new(crate::feed::SCREEN_W, crate::feed::SCREEN_H);
        let poses = [Pose::of(Arms::Up, Mouth::Yell), Pose::of(Arms::Cross, Mouth::Shut), Pose::of(Arms::Wide, Mouth::Talk)];
        let lens = Lens::of(View::Front);
        for k in [2, 1] {
            let mut s = Studio::drawn_finer(k);
            time(&format!("studio at {k}x, camera still, new pose"), 12, |i| s.film(&Scene::of(studio::body(&poses[i as usize % 3])), &lens, &mut img, 448));
            time(&format!("studio at {k}x, camera moving"), 12, |i| s.film(&Scene::of(studio::body(&poses[0])), &lens.dolly(0.9 - i as f32 * 0.01), &mut img, 448));
            let close = Lens::of(View::Front).aim(studio::face(&studio::body(&poses[0]), View::Front), 0.85).zoom(1.7);
            time(&format!("studio at {k}x, close, still, new pose"), 12, |i| s.film(&Scene::of(studio::body(&poses[i as usize % 3])), &close, &mut img, 448));
        }
        time("sunburst, the whole screen", 20, |i| sunburst(&mut img, 320.0, 200.0, 16.0, i as f32 * 0.01, [255, 196, 40], [232, 112, 20], 0, 480));
        time("wash", 20, |_| img.wash([255, 255, 255], 0.3));
        let from = img.clone();
        time("copy_moved", 20, |i| img.copy_moved(&from, 1 + i as i32 % 3, 2));
        time("chrome MONEY d=20", 20, |_| drop(Sprite::chrome("MONEY", 20, [8, 12, 30])));
        let s1 = Sprite::chrome("MONEY", 20, [8, 12, 30]);
        time("draw_scaled 1.5x", 20, |_| s1.draw_scaled(&mut img, 360, 240, 1.5));
        time("beast bull d=10", 20, |i| drop(beast(Beast::Bull, 10, i as usize)));
        // The signal: a whole screen sent and captured, and a ticker's rows of it.
        let (screen, mut signal) = (vec![90u8; crate::feed::SCREEN_W * crate::feed::SCREEN_H * 4], crate::feed::signal::Signal::new());
        let all = [crate::feed::Rect::new(0, 0, crate::feed::SCREEN_W, crate::feed::SCREEN_H)];
        time("signal, the whole screen", 20, |_| {
            signal.encode(&screen, &all);
        });
        let band = [crate::feed::Rect::new(0, 400, crate::feed::SCREEN_W, 32)];
        time("signal, a ticker's 32 rows", 20, |_| {
            signal.encode(&screen, &band);
        });
    }
}
