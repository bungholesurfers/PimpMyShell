//! The words, over the picture: the karaoke (up dim, a group of words lighting on its beat), the mice's chants (stamped big,
//! a group a box, as Max's BUY is), the preachers' lower thirds and the video's credit. The texts are lang/'s; a `|` in one
//! ends a group of words lit together and moves on a step (a beat, or half of one), and is never shown.
//!
//! A set shows one at a time; the pop-out, the chants over the karaoke too.

use super::{BAR, BEAT, Place};
use crate::lang::money as t;
use crate::money::draw::{Img, Rgb, Role, chrome_extent, role, text_edged};
use crate::money::market::hash2;
use crate::money::mograph::INK;
use crate::money::package::{self as pk, Lay};

/// Who's singing: for the colour their words light in, and for whose mouth moves (`mouth`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::money) enum Who {
    Jetsung,
    Samuel,
    Darius,
    Singers,
    Mice,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Up dim from `up`, a group lighting a step at a time from `lit`.
    Karaoke,
    /// Up and lit at once at `lit`.
    Whole,
    /// Stamped: a group slammed in a step at a time from `lit`, nothing before.
    Stamp,
    /// A preacher's lower third: his name and his company.
    Super(t::Id),
}

/// A caption: when it's up, when its first group lights, how long a step is, when it goes; who, what, how; and whether only
/// the pop-out has it, and whether it glitches (the bridge's skipping record).
struct Cue {
    up: i64,
    lit: i64,
    step: i64,
    until: i64,
    who: Who,
    kind: Kind,
    said: t::Id,
    fine_only: bool,
    glitch: bool,
    spot: Spot,
}

/// Where a chant's stamped in the pop-out: in the middle, its lines one over another; or all on one line at the top or the bottom,
/// where what the mice are doing is in the middle. (A set has room for it in one place only.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Middle,
    High,
    Low,
}

const fn sung(at: i64, who: Who, said: t::Id) -> Cue {
    Cue { up: at, lit: at, step: BEAT, until: at + BAR, who, kind: Kind::Karaoke, said, fine_only: false, glitch: false, spot: Spot::Middle }
}

const fn chant(at: i64, until: i64, who: Who, said: t::Id) -> Cue {
    Cue { up: at, lit: at, step: BEAT, until, who, kind: Kind::Stamp, said, fine_only: false, glitch: false, spot: Spot::Middle }
}

const fn whole(at: i64, until: i64, who: Who, said: t::Id) -> Cue {
    Cue { up: at, lit: at, step: BEAT, until, who, kind: Kind::Whole, said, fine_only: false, glitch: false, spot: Spot::Middle }
}

const fn halves(c: Cue) -> Cue {
    Cue { step: BEAT / 2, ..c }
}

const fn glitched(c: Cue) -> Cue {
    Cue { glitch: true, ..c }
}

const fn popout(c: Cue) -> Cue {
    Cue { fine_only: true, ..c }
}

const fn high(c: Cue) -> Cue {
    Cue { spot: Spot::High, ..c }
}

const fn low(c: Cue) -> Cue {
    Cue { spot: Spot::Low, ..c }
}

const fn upto(c: Cue, until: i64) -> Cue {
    Cue { until, ..c }
}

use Who::{Darius, Jetsung, Mice, Samuel, Singers};

/// Every caption, in the order they come (s is ms into it: the song's clock, 120 a minute, a bar every 2 s).
static CUES: &[Cue] = &[
    // The cold open.
    sung(2000, Jetsung, t::SONG_OPEN_1),
    sung(4000, Jetsung, t::SONG_OPEN_2),
    chant(6000, 8000, Jetsung, t::SONG_COUNT),
    // Verse 1: ray tracing.
    sung(8000, Jetsung, t::SONG_V1_1),
    sung(10_000, Jetsung, t::SONG_V1_2),
    sung(12_000, Singers, t::SONG_V1_3),
    sung(14_000, Jetsung, t::SONG_V1_4),
    sung(16_000, Jetsung, t::SONG_V1_5),
    sung(18_000, Singers, t::SONG_V1_6),
    sung(20_000, Jetsung, t::SONG_V1_7),
    sung(22_000, Jetsung, t::SONG_V1_8),
    sung(24_000, Singers, t::SONG_V1_9),
    halves(sung(26_000, Jetsung, t::SONG_V1_10)),
    sung(28_000, Jetsung, t::SONG_V1_11),
    sung(30_000, Jetsung, t::SONG_V1_12),
    // The hook.
    sung(32_000, Jetsung, t::SONG_HOOK),
    sung(34_000, Singers, t::SONG_RED),
    sung(36_000, Jetsung, t::SONG_HOOK),
    sung(38_000, Singers, t::SONG_GREEN),
    sung(40_000, Jetsung, t::SONG_GI_1),
    sung(42_000, Jetsung, t::SONG_GI_2),
    sung(44_000, Jetsung, t::SONG_HOOK),
    sung(46_000, Singers, t::SONG_TOP),
    // Verse 2: Monte Carlo.
    sung(48_000, Jetsung, t::SONG_V2_1),
    sung(50_000, Jetsung, t::SONG_V2_2),
    sung(52_000, Singers, t::SONG_V2_3),
    sung(54_000, Jetsung, t::SONG_V2_4),
    sung(56_000, Jetsung, t::SONG_V2_5),
    sung(58_000, Singers, t::SONG_V2_6),
    sung(60_000, Jetsung, t::SONG_V2_7),
    sung(62_000, Jetsung, t::SONG_V2_8),
    whole(64_000, 66_000, Singers, t::SONG_V2_9),
    sung(66_000, Jetsung, t::SONG_V2_10),
    sung(68_000, Jetsung, t::SONG_V2_11),
    sung(70_000, Jetsung, t::SONG_V2_12),
    // The hook again, betting.
    sung(72_000, Jetsung, t::SONG_HOOK),
    sung(74_000, Singers, t::SONG_RED),
    sung(76_000, Jetsung, t::SONG_HOOK),
    sung(78_000, Singers, t::SONG_GREEN),
    sung(80_000, Jetsung, t::SONG_BET_1),
    sung(82_000, Jetsung, t::SONG_BET_2),
    sung(84_000, Jetsung, t::SONG_HOOK),
    sung(86_000, Singers, t::SONG_TOP),
    // The bridge: the record skips, and GEMM takes over.
    glitched(halves(sung(88_000, Jetsung, t::SONG_GLITCH_1))),
    glitched(sung(90_000, Jetsung, t::SONG_GLITCH_2)),
    sung(92_000, Jetsung, t::SONG_GLITCH_3),
    sung(94_000, Jetsung, t::SONG_GLITCH_4),
    sung(96_000, Jetsung, t::SONG_GLITCH_5),
    sung(98_000, Jetsung, t::SONG_GLITCH_6),
    // The drop, the walls down: AI AI AI.
    chant(100_000, 102_000, Mice, t::SONG_AI),
    chant(102_000, 104_000, Mice, t::SONG_SI),
    sung(104_000, Jetsung, t::SONG_DROP_1),
    sung(106_000, Jetsung, t::SONG_DROP_2),
    chant(108_000, 110_000, Mice, t::SONG_AI),
    high(chant(110_000, 112_000, Mice, t::SONG_SI)),
    // The preachers rise.
    Cue { up: 112_000, lit: 112_000, step: BEAT, until: 114_000, who: Samuel, kind: Kind::Super(t::SERMON_FROM_1), said: t::SERMON_WHO_1, fine_only: false, glitch: false, spot: Spot::Middle },
    Cue { up: 114_000, lit: 114_000, step: BEAT, until: 116_000, who: Darius, kind: Kind::Super(t::SERMON_FROM_2), said: t::SERMON_WHO_2, fine_only: false, glitch: false, spot: Spot::Middle },
    // The sermons, and the mice answering.
    sung(116_000, Samuel, t::SERMON_BETA),
    upto(sung(118_000, Samuel, t::SERMON_AMEN), 119_000),
    low(chant(119_000, 120_000, Mice, t::MICE_OVER)),
    sung(120_000, Darius, t::SERMON_TREMBLE),
    low(chant(122_000, 123_000, Mice, t::MICE_HOLE_1)),
    low(chant(123_000, 124_000, Mice, t::MICE_HOLE_2)),
    sung(124_000, Samuel, t::SERMON_JOBS),
    chant(126_000, 127_000, Mice, t::MICE_COAL_1),
    chant(127_000, 128_000, Mice, t::MICE_COAL_2),
    sung(128_000, Darius, t::SERMON_GIVE),
    chant(130_000, 132_000, Mice, t::MICE_SMOOVE),
    upto(sung(132_000, Samuel, t::SERMON_FASTER), 133_000),
    upto(sung(133_000, Darius, t::SERMON_SAFER), 134_000),
    sung(134_000, Samuel, t::SERMON_NEIGHBOR),
    low(chant(136_000, 137_000, Mice, t::MICE_BROTHA)),
    low(chant(137_000, 138_000, Mice, t::MICE_OVER)),
    chant(138_000, 139_000, Mice, t::MICE_HOLE_1),
    chant(139_000, 140_000, Mice, t::MICE_HOLES_2),
    // The finale.
    sung(140_000, Jetsung, t::SONG_END_1),
    popout(chant(141_000, 142_500, Mice, t::MICE_SMOOOVE)),
    sung(142_000, Jetsung, t::SONG_END_2),
    sung(144_000, Jetsung, t::SONG_END_3),
    sung(146_000, Jetsung, t::SONG_END_4),
    popout(chant(147_000, 148_000, Mice, t::MICE_STILL)),
    low(chant(148_000, 150_000, Mice, t::SONG_OVER)),
    whole(151_500, 152_000, Jetsung, t::SONG_BUY),
];

/// The credit's time, bottom left, as a 1980s video had one.
const CREDIT: (i64, i64) = (2500, 6000);

fn all() -> impl Iterator<Item = &'static Cue> {
    CUES.iter()
}

/// A caption's words, in groups lit together, each with its step (from the first) and its line.
struct Group {
    step: i64,
    line: usize,
    words: String,
}

fn groups(said: &str) -> Vec<Group> {
    let mut out = Vec::new();
    let (mut step, mut line, mut words) = (0i64, 0usize, String::new());
    let flush = |step: i64, line: usize, words: &mut String, out: &mut Vec<Group>| {
        let w = words.trim();
        if !w.is_empty() {
            out.push(Group { step, line, words: w.to_string() });
        }
        words.clear();
    };
    for c in said.chars() {
        match c {
            '|' => {
                flush(step, line, &mut words, &mut out);
                step += 1;
            }
            '\n' => {
                flush(step, line, &mut words, &mut out);
                line += 1;
            }
            _ => words.push(c),
        }
    }
    flush(step, line, &mut words, &mut out);
    out
}

/// A caption's lines as shown.
fn shown(said: &str) -> Vec<String> {
    said.split('\n').map(|l| l.replace('|', " ").split_whitespace().collect::<Vec<_>>().join(" ")).collect()
}

/// Whether a stamp's slamming in, `s` ms in (drawn at 30 a second then).
pub(in crate::money) fn slamming(s: i64) -> bool {
    all().filter(|c| c.kind == Kind::Stamp && (c.up..c.until).contains(&s)).any(|c| {
        groups(c.said.t()).iter().any(|g| (0..120).contains(&(s - c.lit - g.step * c.step)))
    })
}

/// How open `who`'s mouth is, `s` ms in (0.1 between words, 0.85 as one starts): each group's time shared among its words; a
/// word held a beat or more sung open, with a vibrato.
pub(in crate::money) fn mouth(who: Who, s: i64) -> f32 {
    let Some(c) = all().find(|c| c.who == who && !matches!(c.kind, Kind::Super(_)) && (c.lit..c.until).contains(&s)) else {
        return 0.1;
    };
    let gs = groups(c.said.t());
    let at = |k: usize| if k < gs.len() { c.lit + gs[k].step * c.step } else { c.until };
    let Some(k) = (0..gs.len()).rev().find(|k| at(*k) <= s) else { return 0.1 };
    let words = gs[k].words.split_whitespace().count().max(1) as i64;
    let span = (at(k + 1) - at(k)).max(1);
    let each = (span / words).max(1);
    let into = (s - at(k)) % each;
    if each >= BEAT {
        let held = into as f32 / 1000.0;
        return 0.6 + 0.1 * (held * 5.0 * std::f32::consts::TAU).sin();
    }
    let k = into as f32 / each as f32;
    if k < 0.6 { 0.85 - (0.85 - 0.3) * k / 0.6 } else { 0.3 - 0.2 * (k - 0.6) / 0.4 }
}

fn lit_color(who: Who) -> Rgb {
    match who {
        Jetsung => [255, 214, 60],
        Singers => [255, 150, 210],
        Samuel => [255, 244, 208],
        Darius => [255, 118, 64],
        Mice => [200, 230, 255],
    }
}

const DIM: Rgb = [150, 152, 176];

/// Draws the captions up `s` ms in over the rows above `rows`, the karaoke where the shot has it.
pub(in crate::money) fn over(img: &mut Img, lay: &Lay, s: i64, rows: i32, place: Place) {
    let fine = lay.fine();
    let up: Vec<&Cue> = all().filter(|c| (c.up..c.until).contains(&s) && (fine || !c.fine_only)).collect();
    credit(img, lay, s, rows);
    // A set shows one: a super, or a chant, or the karaoke, in that order.
    let first = |k: fn(&Kind) -> bool| up.iter().copied().find(|c| k(&c.kind));
    let supers = first(|k| matches!(k, Kind::Super(_)));
    let stamps = first(|k| *k == Kind::Stamp);
    let words = first(|k| matches!(k, Kind::Karaoke | Kind::Whole));
    if let Some(c) = supers {
        lower_third(img, lay, c, s, rows);
        if !fine {
            return;
        }
    }
    if let Some(c) = stamps {
        stamped(img, lay, c, s, rows);
        if !fine {
            return;
        }
    }
    if let Some(c) = words {
        karaoke(img, lay, c, s, rows, place);
    }
}

fn karaoke(img: &mut Img, lay: &Lay, c: &Cue, s: i64, rows: i32, place: Place) {
    if place == Place::Hidden || (c.kind == Kind::Whole && s < c.lit) {
        return;
    }
    let _caption = role(Role::Caption);
    let said = c.said.t();
    let lines = shown(said);
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let d = lay.fit(&refs, lay.said());
    let n = lines.len() as i32;
    let tall = (n - 1) * 7 * d + 5 * d;
    let foot = rows.min(lay.bottom);
    let top = match place {
        Place::Top => lay.top + 9 * lay.t,
        Place::At(k) => ((k * rows as f32) as i32 - tall / 2).min(foot - tall).max(lay.top),
        _ => foot - lay.said() - tall,
    };
    // How much of each line's lit: its groups lit by now, as the words before the last of them.
    let gs = groups(said);
    let lit_steps = if c.kind == Kind::Whole { i64::MAX } else { (s - c.lit).div_euclid(c.step) };
    let jitter = if c.glitch && (s / 66) % 3 != 0 { (hash2(s as u32 / 66, 5) % 5) as i32 - 2 } else { 0 };
    for (i, line) in lines.iter().enumerate() {
        let x = lay.centered_px(line, d) + jitter * d;
        let y = top + i as i32 * 7 * d;
        if jitter != 0 {
            text_edged(img, line, x - d, y, d, [255, 40, 80], INK);
            text_edged(img, line, x + d, y, d, [40, 220, 255], INK);
        }
        text_edged(img, line, x, y, d, DIM, INK);
        let words: usize = gs.iter().filter(|g| g.line == i && g.step <= lit_steps).map(|g| g.words.split_whitespace().count()).sum();
        if words == 0 {
            continue;
        }
        let lit: String = line.split_whitespace().take(words).collect::<Vec<_>>().join(" ");
        // A group just lit is drawn white for a moment, then in its singer's colour.
        let newest = gs.iter().filter(|g| g.line == i && g.step <= lit_steps).map(|g| g.step).max().unwrap_or(0);
        let fresh = c.kind != Kind::Whole && s - c.lit - newest * c.step < 90;
        text_edged(img, &lit, x, y, d, if fresh { [255, 255, 255] } else { lit_color(c.who) }, INK);
    }
}

fn stamped(img: &mut Img, lay: &Lay, c: &Cue, s: i64, rows: i32) {
    let said = c.said.t();
    let fine = lay.fine();
    let spot = if fine { c.spot } else { Spot::Middle };
    let (mut lines, mut gs) = (shown(said), groups(said));
    if spot != Spot::Middle {
        lines = vec![lines.join(" ")];
        gs.iter_mut().for_each(|g| g.line = 0);
    }
    let lit = |g: &Group| s - c.lit - g.step * c.step;
    // A set shows the line being stamped; the pop-out, all of them.
    let newest = gs.iter().filter(|g| lit(g) >= 0).map(|g| g.line).max();
    let Some(newest) = newest else { return };
    let showing: Vec<usize> = if fine { (0..lines.len()).collect() } else { vec![newest] };
    let longest = showing.iter().map(|i| lines[*i].as_str()).max_by_key(|l| l.len()).unwrap_or("");
    // Each group has a box of its own: a line's as wide as they come to.
    let boxes = |i: usize, du: i32| {
        let here: Vec<i32> = gs.iter().filter(|g| g.line == i).map(|g| chrome_extent(&g.words, du) + 4 * lay.u).collect();
        here.iter().sum::<i32>() + 2 * lay.u * (here.len() as i32 - 1).max(0)
    };
    let mut du = lay.stamp_fits(longest, if spot == Spot::Middle { 4 } else { 3 });
    while spot != Spot::Middle && du > lay.t && boxes(0, du) > lay.room() {
        du -= 1;
    }
    let u = lay.u;
    let tall = 5 * du + 4 * u;
    let gap = 2 * u;
    let block = showing.len() as i32 * (tall + gap) - gap;
    let top = match spot {
        Spot::Middle => (rows * 2 / 5 - block / 2).max(lay.top),
        Spot::High => lay.top,
        Spot::Low => rows.min(lay.bottom) - block,
    };
    for (row, i) in showing.iter().enumerate() {
        let here: Vec<&Group> = gs.iter().filter(|g| g.line == *i).collect();
        let wide = |g: &Group| chrome_extent(&g.words, du) + 4 * u;
        let total: i32 = here.iter().map(|g| wide(g)).sum::<i32>() + gap * (here.len() as i32 - 1).max(0);
        let mut x = (lay.left + lay.right - total) / 2;
        let cy = top + row as i32 * (tall + gap) + tall / 2;
        for g in here {
            let w = wide(g);
            pk::stamp(img, lay, &g.words, du, x + w / 2, cy, lit(g));
            x += w + gap;
        }
    }
}

fn lower_third(img: &mut Img, lay: &Lay, c: &Cue, s: i64, rows: i32) {
    let Kind::Super(from) = c.kind else { return };
    let Some(k) = pk::slide(s - c.up, c.until - c.up) else { return };
    let y = rows.min(lay.bottom) - pk::headline_tall(lay) - lay.t;
    pk::headline(img, lay, y, [c.said.t(), from.t()], k, 0x50_7a + c.up as u32);
}

fn credit(img: &mut Img, lay: &Lay, s: i64, rows: i32) {
    if !(CREDIT.0..CREDIT.1).contains(&s) {
        return;
    }
    let _words = role(Role::Words);
    let d = lay.t;
    let lines: &[t::Id] = if lay.fine() { &[t::SONG_CREDIT_1, t::SONG_CREDIT_2, t::SONG_CREDIT_3] } else { &[t::SONG_CREDIT_1, t::SONG_CREDIT_2] };
    // Above the karaoke's two lines, at the bottom left.
    let foot = rows.min(lay.bottom) - lay.said() - 14 * lay.said() - 2 * d;
    let top = foot - lines.len() as i32 * 7 * d;
    let x = lay.left + 2 * d;
    for (i, id) in lines.iter().enumerate() {
        let c = if i == 0 { [255, 255, 255] } else { [210, 214, 228] };
        text_edged(img, id.t(), x, top + i as i32 * 7 * d, d, c, INK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_split_on_bars_and_lines() {
        let g = groups("I'M A LIVIN'|\nIN A|CORNELL|BOX");
        let got: Vec<(i64, usize, &str)> = g.iter().map(|g| (g.step, g.line, g.words.as_str())).collect();
        assert_eq!(got, [(0, 0, "I'M A LIVIN'"), (1, 1, "IN A"), (2, 1, "CORNELL"), (3, 1, "BOX")]);
        let g = groups("(PEW...|||PEW)");
        assert_eq!(g.iter().map(|g| g.step).collect::<Vec<_>>(), [0, 3]);
        assert_eq!(shown("THAT'S MY|BVH,||\nBABY!"), ["THAT'S MY BVH,", "BABY!"]);
    }

    /// Every caption, in every language, fits as P&D's do: karaoke two lines of 16, stamps eight a line; its groups light
    /// before it goes; and no two cues of a kind overlap.
    #[test]
    fn every_caption_fits_and_lights_in_time() {
        for lang in 0..crate::lang::LANGUAGES.len() {
            for c in all() {
                let said = c.said.of(lang);
                let lines = shown(said);
                let most = if c.kind == Kind::Stamp { 8 } else { 16 };
                assert!(lines.len() <= 2, "{said}");
                for l in &lines {
                    assert!(l.chars().count() <= most, "{l:?} is {} long", l.chars().count());
                }
                let last = groups(said).iter().map(|g| g.step).max().unwrap_or(0);
                assert!(c.lit + last * c.step < c.until, "{said} lights after it's gone");
            }
        }
        let mut ups: Vec<(i64, i64, bool)> = all().map(|c| (c.up, c.until, c.kind == Kind::Stamp)).collect();
        ups.sort();
        for kind in [false, true] {
            let these: Vec<_> = ups.iter().filter(|u| u.2 == kind).collect();
            for w in these.windows(2) {
                assert!(w[0].1 <= w[1].0, "{:?} overlaps {:?}", w[0], w[1]);
            }
        }
    }

    #[test]
    fn mouths_open_on_words_and_shut_between() {
        assert!(mouth(Who::Jetsung, 32_000) > 0.8);
        assert!(mouth(Who::Jetsung, 1000) < 0.2);
        assert!(mouth(Who::Samuel, 116_000) > 0.8);
        assert!(mouth(Who::Darius, 116_000) < 0.2);
        for s in (0..152_000).step_by(17) {
            for who in [Jetsung, Samuel, Darius, Singers, Mice] {
                let m = mouth(who, s);
                assert!((0.0..=0.9).contains(&m), "{who:?} at {s}: {m}");
            }
        }
    }
}
