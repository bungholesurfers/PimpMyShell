//! Timing in one place. A piece of P&D's (an ad, an ident, a bump, a segment written since) is a list of cues: from when, what's
//! drawn, how often that changes, and how it comes in (a cut, a flash, a slam). Its drawing, its jolts and its pace are all read
//! from that one list, so that a slam moved is moved everywhere: what's drawn (`shot`, and where its words slam, `hits`), how the
//! screen jolts (`jolt`), how white it flashes (`flashed`), and how often its picture's made (`pace`: 60 a second while something
//! comes in, the cue's own the rest of the time).
//!
//! And the title card, which every segment opens with: two lines slammed in chrome, one under the other (`title_card`), at the
//! slams its cues say.

use super::draw::Img;
use super::mograph::{WHITE, flash, shake};
use super::package::{self as pk, Lay};

/// How a cue comes in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Hit {
    /// Nothing of its own: what's drawn goes on, at the cue's pace.
    Calm,
    /// A cut: its first picture on the frame it starts.
    Cut,
    /// A cut on a white flash frame.
    Flash,
    /// A slam: a word or a thing lands, three times its size down to its own, with a flash, and the screen jolts.
    Slam,
}

/// A cue: from when (ms into its piece), what's drawn, how many pictures a second that changes at once it's come in, and how it
/// comes in.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cue<S> {
    pub at: i64,
    pub shot: S,
    pub fps: u32,
    pub hit: Hit,
}

pub(super) const fn cue<S>(at: i64, shot: S, fps: u32, hit: Hit) -> Cue<S> {
    Cue { at, shot, fps, hit }
}

/// How long a cue's coming in wants 60 pictures a second: a slam lands in five frames, flashes in two and jolts the screen for
/// 140 ms; a flash is two frames, a cut one.
const fn busy(hit: Hit) -> i64 {
    match hit {
        Hit::Calm => 0,
        Hit::Cut => 17,
        Hit::Flash => 34,
        Hit::Slam => 150,
    }
}

/// How long a slam jolts the screen, in ms.
const JOLT: i64 = 140;

/// Which cue `ms` is in (the first, before it starts).
pub(super) fn index<S>(cues: &[Cue<S>], ms: i64) -> usize {
    cues.iter().rposition(|c| c.at <= ms).unwrap_or(0)
}

/// What's drawn `ms` in, and how long it's been on: since the first of the cues before this one, running into it, that draw it.
pub(super) fn shot<S: Copy + PartialEq>(cues: &[Cue<S>], ms: i64) -> (S, i64) {
    let i = index(cues, ms);
    let from = first_of(cues, i);
    (cues[i].shot, ms - cues[from].at)
}

/// The first of the run of cues that draw what cue `i` draws.
fn first_of<S: Copy + PartialEq>(cues: &[Cue<S>], i: usize) -> usize {
    let mut from = i;
    while from > 0 && cues[from - 1].shot == cues[i].shot {
        from -= 1;
    }
    from
}

/// When what's drawn `ms` in has had hits of `kind`, in ms from its start (`shot`'s): where its words slam, one after another.
pub(super) fn hits<S: Copy + PartialEq>(cues: &[Cue<S>], ms: i64, kind: Hit) -> Vec<i64> {
    let i = index(cues, ms);
    let from = first_of(cues, i);
    let mut end = i;
    while end + 1 < cues.len() && cues[end + 1].shot == cues[i].shot {
        end += 1;
    }
    cues[from..=end].iter().filter(|c| c.hit == kind).map(|c| c.at - cues[from].at).collect()
}

/// How often the picture changes `ms` in: 60 a second while any cue comes in, and the cue's own pace the rest of the time.
pub(super) fn pace<S>(cues: &[Cue<S>], ms: i64) -> u32 {
    if cues.iter().any(|c| (c.at..c.at + busy(c.hit)).contains(&ms)) {
        return 60;
    }
    cues[index(cues, ms)].fps.clamp(1, 60)
}

/// Where the screen's jolted `ms` in, by the slams, `amp` pixels at most: a different way each frame, the same every time.
pub(super) fn jolt<S>(cues: &[Cue<S>], ms: i64, amp: i32, seed: u32) -> (i32, i32) {
    cues.iter().filter(|c| c.hit == Hit::Slam).map(|c| shake(ms - c.at, amp, JOLT, seed ^ c.at as u32)).find(|s| *s != (0, 0)).unwrap_or((0, 0))
}

/// How white the screen goes `ms` in, by the flashes and the slams (a slam's less).
pub(super) fn flashed<S>(cues: &[Cue<S>], ms: i64) -> f32 {
    cues.iter()
        .map(|c| match c.hit {
            Hit::Flash => flash(ms - c.at) * 0.8,
            Hit::Slam => flash(ms - c.at) * 0.6,
            Hit::Calm | Hit::Cut => 0.0,
        })
        .fold(0.0, f32::max)
}

/// A title card: `lines` (each with the most dots of the screen it may be) slammed in chrome, the first at about three tenths
/// down the rows above `rows`, the second under it, each at its slam of `slams` (ms into the card, as its cues have them), the
/// second with a glint across it a second after; on a feed, under the bug. Over whatever the caller drew behind; the slams'
/// flashes are the cues' (`flashed`).
pub(super) fn title_card(img: &mut Img, lay: &Lay, rows: i32, t: i64, lines: [(&str, i32); 2], slams: &[i64]) {
    let [(a, ma), (b, mb)] = lines;
    let (da, db) = (lay.fits(a, ma), lay.fits(b, mb));
    let (ya, yb) = super::show::under(lay, false, (rows * 3 / 10, da), (rows * 62 / 100, db));
    let at = |i: usize| slams.get(i).copied().unwrap_or(0);
    pk::slam_title(img, a, da, lay.w / 2, ya, t - at(0), i64::MAX);
    pk::slam_title(img, b, db, lay.w / 2, yb, t - at(1), 1000);
}

/// Where words stamped or slammed over the whole screen may start down it: the top on a set; on a feed, under the bug.
pub(super) fn clear(lay: &Lay) -> i32 {
    if lay.fine() { super::show::under_bug(lay, false) } else { 0 }
}

/// `said`'s lines stamped one under another (package.rs's `stamp`), each `beat` ms after the one before, from `since` the first:
/// all as big, to `most` dots, as fits across and down the rows from `top` to `rows`; their middle at `cy`, or as near as that
/// allows.
#[allow(clippy::too_many_arguments)]
pub(super) fn stamps(img: &mut Img, lay: &Lay, top: i32, rows: i32, said: &str, cy: i32, most: i32, since: i64, beat: i64) {
    let lines = pk::lines(said);
    let n = lines.len() as i32;
    // A stamp's box: its letters, their edge, and its pad.
    let boxed = |du: i32| 6 * du + 4 * lay.u;
    let step = if lay.fine() { 1 } else { lay.u };
    let mut du = lines.iter().map(|l| lay.stamp_fits(l, most)).min().unwrap_or(lay.u);
    while du > step && n * boxed(du) > rows - top - 2 * lay.u {
        du -= step;
    }
    let block = n * boxed(du);
    let y0 = (cy - block / 2).min(rows - block - lay.u).max(top + lay.u);
    for (i, word) in lines.iter().enumerate() {
        let y = y0 + i as i32 * boxed(du) + boxed(du) / 2;
        pk::stamp(img, lay, word, du, lay.w / 2, y, since - i as i64 * beat);
    }
}

/// The piece's flashes over `img`, `ms` in, as its cues have them.
pub(super) fn wash<S>(img: &mut Img, cues: &[Cue<S>], ms: i64) {
    img.wash(WHITE, flashed(cues, ms));
}

#[cfg(test)]
pub(super) mod check {
    //! What every cue list is held to (each piece's tests call `cues`): its cues in order, inside the piece, each pace one that
    //! goes into 60 as whole frames; whatever comes in is drawn at 60, and only a slam jolts.
    use super::*;

    pub fn cues<S: Copy + PartialEq + std::fmt::Debug>(name: &str, cues: &[Cue<S>], long: i64) {
        assert!(!cues.is_empty() && cues[0].at == 0, "{name}: it starts with a cue");
        assert!(cues.windows(2).all(|w| w[0].at < w[1].at), "{name}: its cues in order");
        assert!(cues.iter().all(|c| c.at < long), "{name}: every cue inside it");
        for c in cues {
            assert!(60 % c.fps.clamp(1, 60) == 0 && c.fps >= 1,"{name}: {:?} at {} is {} a second, which isn't whole frames of 60", c.shot, c.at, c.fps);
            if c.hit != Hit::Calm {
                assert_eq!(pace(cues, c.at), 60, "{name}: {:?} at {} comes in at 60", c.shot, c.at);
            }
            let after_slam = cues.iter().any(|o| o.hit == Hit::Slam && (o.at..o.at + JOLT).contains(&c.at));
            assert_eq!(jolt(cues, c.at, 2, 1) != (0, 0), c.hit == Hit::Slam || after_slam, "{name}: only a slam jolts ({:?} at {})", c.shot, c.at);
        }
        // Between them, the shot's own time goes on from its first cue.
        for w in cues.windows(2) {
            if w[0].shot == w[1].shot {
                let (_, a) = shot(cues, w[1].at - 1);
                let (_, b) = shot(cues, w[1].at);
                assert_eq!(b, a + 1, "{name}: {:?} goes on through its cue at {}", w[1].shot, w[1].at);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Shot {
        Card,
        Board,
    }

    const CUES: [Cue<Shot>; 5] = [cue(0, Shot::Card, 60, Hit::Calm), cue(100, Shot::Card, 60, Hit::Slam), cue(400, Shot::Card, 4, Hit::Slam), cue(2500, Shot::Board, 15, Hit::Flash), cue(4000, Shot::Board, 4, Hit::Calm)];

    #[test]
    fn one_list_says_what_is_drawn_when_it_jolts_and_how_often() {
        check::cues("test", &CUES, 5000);
        assert_eq!(shot(&CUES, 50), (Shot::Card, 50));
        assert_eq!(shot(&CUES, 450), (Shot::Card, 450), "the card goes on through its slams");
        assert_eq!(shot(&CUES, 2600), (Shot::Board, 100));
        assert_eq!(shot(&CUES, 4100), (Shot::Board, 1600));
        assert_eq!(hits(&CUES, 450, Hit::Slam), [100, 400]);
        assert!(hits(&CUES, 3000, Hit::Slam).is_empty());
        assert_eq!(pace(&CUES, 450), 60, "a slam's jolt is drawn at 60");
        assert_eq!(pace(&CUES, 600), 4, "then the cue's own");
        assert_eq!(pace(&CUES, 2510), 60);
        assert_eq!(pace(&CUES, 2600), 15);
        assert_ne!(jolt(&CUES, 110, 2, 1), (0, 0));
        assert_eq!(jolt(&CUES, 2510, 2, 1), (0, 0), "a flash doesn't jolt");
        assert!(flashed(&CUES, 2500) > flashed(&CUES, 100) && flashed(&CUES, 100) > 0.0);
        assert_eq!(flashed(&CUES, 300), 0.0);
    }
}
