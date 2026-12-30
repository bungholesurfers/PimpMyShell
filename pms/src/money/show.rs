//! BAD MONEY's run-down: a loop of nearly four minutes on the wall clock, one for every set, so that two sets on 401 show the same
//! moment. The open (a gold coin, BAD MONEY slammed in a letter at a time, a herd of bulls, the disclaimer); the desk rant (the
//! fisheye Steadicam, lower thirds, the sound board's buttons as words on screen, a bull thrown at the lens); THE STAMPEDE
//! (every camera in turn, each crash-zooming into Max, faster and faster, to ARE YOU READY?); THE FRIGHTNING ROUND (callers,
//! the source's call struck out and the opposite stamped, and I'D BUY THAT FOR A DOLLAR! on the day's cheapest stock); AM I
//! DIVERSIFRIED? (always NO.); BEAR STIR-FRY; THE INTERVIEW, over a video link and then in the studio (interview.rs); THE MARKET
//! WRAP, as a scoreboard; and the bumper. Which stocks each part talks about, and what's said of them, is dealt (calls.rs).
//! Between the bits, three runs of cutaways, as the real thing has while its host talks: slow push-ins on Max from cameras all
//! round the studio. And since: BAD MAIL (mail.rs), OFF HIS CHARTS (charts.rs), THE DARTBOARD (darts.rs); round it all, two
//! commercial breaks a loop, squeezed above the ticker (breaks.rs, ads.rs), each followed by one of P&D's idents, and the bump
//! BREAKING NOISE before the interview (idents.rs). Those written since keep their timing in one list each (cue.rs).
//!
//! Each segment is drawn from how far into it the loop is, and nothing else: `pace` says how often what it shows changes (60 a
//! second while something slams or slides, 30 for the studio, four while it holds), and a picture is made only that often. The
//! studio is drawn in 3D, through a camera that moves in the room (`Shot`), at `STUDIO_FPS` at most whatever moves over it; Max
//! goes from pose to pose a frame at a time (`moving`).

use super::draw::{Img, Rgb, Role, Sprite, chrome_width, mix, role, text, text_edged, width};
use super::calls::{Says, deal, says, shuffled};
use super::market::{NOVID, Snapshot, Way, change_text, hash, hash2, index_change, index_level, price_text, snapshot};
use super::mograph::{
    Beast, FRAME, INK, WHITE, beast, bolt, burst, coin, ease_back, ease_expo, ease_out, flare, flash, glint, herd, in_star, shake, stripes, sunburst, through, whip,
};
use super::package::{self as pk, Lay, Tab};
use super::studio::{self, Arms, Body, Lens, Mouth, Pose, Prop, Scene, Set, Studio, View};
use crate::lang::money as t;

/// The run-down, and how long each part is, in ms.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(super) enum Seg {
    Open,
    Rant,
    Stampede,
    Fright,
    Diversifried,
    StirFry,
    Interview,
    Wrap,
    Bumper,
    /// Slow push-ins on Max from cameras round the studio, as he talks: the first, second or third run of them.
    Cutaways(u8),
    /// BAD MAIL (mail.rs).
    Mail,
    /// OFF HIS CHARTS (charts.rs).
    Charts,
    /// THE DARTBOARD (darts.rs).
    Darts,
    /// HOSTILE TAKEOVERS (takeover.rs).
    Takeovers,
    /// BREAKING NOISE, the bump (idents.rs).
    Noise,
    /// A commercial break, the loop's first or second (breaks.rs).
    Break(u8),
    /// P&D's ident after the loop's first or second break (idents.rs deals which).
    Ident(u8),
}

pub(super) const RUNDOWN: [(Seg, i64); 22] = [
    (Seg::Open, 8000),
    (Seg::Rant, 40_000),
    (Seg::Stampede, 3000),
    (Seg::Fright, 45_000),
    (Seg::Cutaways(0), CUTAWAYS_MS),
    (Seg::Diversifried, 25_000),
    (Seg::Mail, super::mail::LONG),
    (Seg::Bumper, 6000),
    (Seg::Break(0), super::breaks::LONG),
    (Seg::Ident(0), super::idents::LONG),
    (Seg::Cutaways(1), CUTAWAYS_MS),
    (Seg::StirFry, 15_000),
    (Seg::Charts, super::charts::LONG),
    (Seg::Takeovers, super::takeover::LONG),
    (Seg::Cutaways(2), CUTAWAYS_MS),
    (Seg::Noise, super::idents::NOISE_LONG),
    (Seg::Interview, super::interview::LONG),
    (Seg::Darts, super::darts::LONG),
    (Seg::Wrap, 20_000),
    (Seg::Bumper, 6000),
    (Seg::Break(1), super::breaks::LONG),
    (Seg::Ident(1), super::idents::LONG),
];

/// How long each run of cutaways is.
const CUTAWAYS_MS: i64 = 10_000;

pub(super) const LOOP_MS: i64 = {
    let (mut all, mut i) = (0, 0);
    while i < RUNDOWN.len() {
        all += RUNDOWN[i].1;
        i += 1;
    }
    all
};

/// Which part `ms` into the loop is in, how far into it, and when it began.
pub(super) fn segment(ms: i64) -> (Seg, i64, i64) {
    let mut start = 0;
    for (seg, long) in RUNDOWN {
        if ms < start + long {
            return (seg, ms - start, start);
        }
        start += long;
    }
    let (last, long) = RUNDOWN[RUNDOWN.len() - 1];
    (last, ms - (LOOP_MS - long), LOOP_MS - long)
}

/// When the parts start, by name.
pub(super) fn starts(seg: Seg) -> i64 {
    RUNDOWN.iter().take_while(|(s, _)| *s != seg).map(|(_, l)| l).sum()
}

/// What the source said of a stock; Max says the opposite.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Said {
    Buy,
    Sell,
    Hold,
}

impl Said {
    fn word(self) -> &'static str {
        match self {
            Said::Buy => t::SAID_BUY.t(),
            Said::Sell => t::SAID_SELL.t(),
            Said::Hold => t::SAID_HOLD.t(),
        }
    }

    /// Max's verdict, stamped a line at a time: the opposite (and HOLD, he can't, so TRIPLE BUY).
    fn verdict(self) -> &'static str {
        match self {
            Said::Buy => t::VERDICT_SELL.t(),
            Said::Sell => t::VERDICT_BUY.t(),
            Said::Hold => t::VERDICT_TRIPLE.t(),
        }
    }

    /// Whether Max is buying.
    pub fn max_buys(self) -> bool {
        self != Said::Buy
    }
}

/// A call in the round: who, about which stock, from which source, and what that said.
#[derive(Clone, Copy, Debug)]
pub(super) struct Call {
    pub caller: usize,
    pub stock: usize,
    pub source: usize,
    pub said: Said,
}

pub(super) const CALLERS: [t::Id; 12] =
    [t::CALLER_1, t::CALLER_2, t::CALLER_3, t::CALLER_4, t::CALLER_5, t::CALLER_6, t::CALLER_7, t::CALLER_8, t::CALLER_9, t::CALLER_10, t::CALLER_11, t::CALLER_12];
const SOURCES: [t::Id; 3] = [t::SAID_TV, t::SAID_EXPERTS, t::SAID_NET];

/// The rant's cameras.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Angle {
    Close,
    Wide,
    Dutch,
}

/// A loop of the show: its number, the market as it was when it began, and what's to be said in it.
pub(super) struct Episode {
    pub n: i64,
    pub seed: u32,
    pub snap: Snapshot,
    pub calls: [Call; 6],
    /// The rant's inverse call: a stock, and what the source said of it.
    pub inverse: (usize, Said),
    pub picks: [usize; 5],
    pub same: bool,
    pub div_caller: usize,
    cuts: Vec<(i64, Angle)>,
    /// What's said of the loop's stocks (calls.rs deals them).
    pub says: Says,
}

impl Episode {
    pub fn new(n: i64) -> Episode {
        let seed = hash((n as u32) ^ ((n >> 32) as u32) ^ 0x0bad_0401);
        let snap = Snapshot { deals: super::deals::of_loop(n), ..snapshot(n * LOOP_MS) };
        // The loop's stocks, dealt from the whole exchange: no stock twice in a loop, and the next loop goes on with the rest.
        let deal = deal(n, &snap);
        let (cheap, stocks) = (deal.dollar, deal.stocks);
        let callers = shuffled((0..CALLERS.len()).collect(), seed ^ 2);
        let calls = std::array::from_fn(|i| {
            let said = match hash2(seed ^ 4, i as u32) % 3 {
                _ if i == 5 => Said::Sell,
                0 => Said::Buy,
                1 => Said::Sell,
                _ => Said::Hold,
            };
            Call { caller: callers[i], stock: if i == 5 { cheap } else { stocks[i] }, source: (hash2(seed ^ 3, i as u32) % 3) as usize, said }
        });
        let pick = stocks[5];
        // The TV guy buys whatever's going up: so Max sells it.
        let inverse = (pick, if snap.quotes[pick].change >= 0.0 { Said::Buy } else { Said::Sell });
        let same = hash2(seed, 77).is_multiple_of(2);
        let picks = if same { [stocks[6]; 5] } else { [stocks[6], stocks[7], stocks[8], stocks[9], stocks[10]] };
        let mut cuts = Vec::new();
        let (mut at, mut i) = (0, 0u32);
        let angles = [Angle::Close, Angle::Wide, Angle::Dutch];
        while at < 40_000 {
            let mut angle = angles[(hash2(seed ^ 5, i) % 3) as usize];
            if cuts.last().is_some_and(|(_, last)| *last == angle) {
                angle = angles[(angles.iter().position(|a| *a == angle).unwrap_or(0) + 1) % 3];
            }
            cuts.push((at, angle));
            at += 2000 + i64::from(hash2(seed ^ 6, i) % 2000);
            i += 1;
        }
        let call = match inverse.1 {
            Said::Buy => t::CALL_SELL.t(),
            Said::Sell => t::CALL_BUY.t(),
            Said::Hold => t::CALL_TRIPLE.t(),
        };
        let verdicts = calls.map(|c| (c.stock, c.said.max_buys(), c.said == Said::Hold));
        let says = says(n, &snap, &deal, (pick, call), &verdicts);
        Episode { n, seed, snap, calls, inverse, picks, same, div_caller: callers[6], cuts, says }
    }

    /// Max's calls, for the ticker: which stock, and whether he's buying; NOVID among them, as he buys it in the interview.
    pub fn ticker_calls(&self) -> Vec<(usize, bool)> {
        let mut out: Vec<(usize, bool)> = self.calls.iter().map(|c| (c.stock, c.said.max_buys())).collect();
        out.push((self.inverse.0, self.inverse.1.max_buys()));
        out.push((NOVID, true));
        out
    }
}

/// What a part wants around it: the ticker, the top bar, LIVE?, the bug; and the jolt it gives the whole screen. The ticker may be
/// on its way up into its place or down out of it (going into a break and out: breaks.rs): `sink` is how far below its place it
/// is, a percent of the rows under it; the part's picture goes down behind it, to the foot of the screen, until it's in place.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Look {
    pub ticker: bool,
    pub top_bar: bool,
    pub live: bool,
    pub bug: bool,
    pub shake: (i32, i32),
    pub sink: u8,
}

impl Look {
    /// The rows of the screen a part's picture fills, laid out as `lay`: those above the ticker, if it's up and in its place; or
    /// all of them.
    pub fn rows(&self, lay: &Lay) -> i32 {
        if self.ticker && self.sink == 0 { lay.view } else { lay.h }
    }

    /// Where the ticker's top is, if it's up.
    pub fn ticker_y(&self, lay: &Lay) -> i32 {
        lay.view + (lay.h - lay.view) * i32::from(self.sink.min(100)) / 100
    }
}

/// The studio as it was last drawn, kept from one picture to the next.
pub(super) type Plates = Studio;

/// The most pictures a second the studio moves at on a set, whatever moves over it: Max and the cameras. In the Media Pimper's
/// card, 60 (`sixty`).
pub(super) const STUDIO_FPS: i64 = 30;
/// The cutaways' slow push-ins: slow enough that half as many pictures don't show it.
const PUSH_FPS: i64 = 15;

thread_local! {
    /// Whether this thread's drawing at 60 (`sixty`).
    static SIXTY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Puts that back as it was, once dropped.
pub(super) struct Sixty(bool);

impl Drop for Sixty {
    fn drop(&mut self) {
        SIXTY.set(self.0);
    }
}

/// Everything that moves in what's drawn on this thread moves at 60 pictures a second, if `on`, until what this gives back is
/// dropped: the cameras, Max, the people, the backgrounds going round. The Media Pimper's, where the graphics card draws the
/// studio; a set's, and a feed's drawn by the processor, keep to the paces the parts give.
pub(super) fn sixty(on: bool) -> Sixty {
    Sixty(SIXTY.replace(on))
}

/// How many 66 ms steps `ms` is, for what goes round or by a step at a time: whole ones, 15 a second; or where it goes at 60
/// (`sixty`), as far into the next as it is.
pub(super) fn steps(ms: i64) -> f32 {
    let steps = ms as f32 / 66.0;
    if SIXTY.get() { steps } else { steps.floor() }
}

/// `ms` held back to the last of `fps` pictures a second (of 60, where it all moves at that: `sixty`), as the loop's 60ths fall:
/// the moment the studio's drawn for, so that a graphic moving over it at 60 doesn't have it drawn again.
pub(super) fn held(ms: i64, fps: i64) -> i64 {
    let fps = if SIXTY.get() { 60 } else { fps };
    let step = (60 / fps.clamp(1, 60)).max(1);
    let t = ms * 60 / 1000;
    let t = t - t.rem_euclid(step);
    (t * 1000 + 59).div_euclid(60)
}

/// A camera on the studio, in the room: what's in front of it, and from which of the show's cameras it starts (the set's view);
/// Max as he moves (or, none, standing in the set's pose); how much bigger he is than from there (`zoom`, `optical` of it the
/// lens's and the rest the camera moved in), how far it's turned to his face (0 not at all, 1 dead on), its roll (a dutch
/// angle), a fisheye; how far it's gone round him (radians) and up (m); and how much it's held by hand (m of drift), `ms` into
/// whatever it's doing.
pub(super) struct Shot {
    pub set: Set,
    pub body: Option<Body>,
    pub zoom: f32,
    pub optical: f32,
    pub toward: f32,
    pub turn: f32,
    pub fish: f32,
    pub orbit: f32,
    pub crane: f32,
    pub hand: f32,
    pub ms: i64,
    pub seed: u32,
}

impl Shot {
    pub(super) fn wide(set: Set) -> Shot {
        Shot { set, body: None, zoom: 1.0, optical: 0.3, toward: 0.0, turn: 0.0, fish: 0.0, orbit: 0.0, crane: 0.0, hand: 0.0, ms: 0, seed: 0 }
    }

    /// Max as he is in the shot.
    fn scene(&self) -> Scene {
        let s = &self.set;
        Scene { body: self.body.unwrap_or_else(|| studio::body(&s.pose)), lit: s.lit, bear: s.bear, wok: s.wok }
    }

    /// Where it's looking: toward his face as his pose has it, not as he bobs and turns about it, as a camera operator frames a
    /// man who won't keep still (and a camera locked off stays so, keeping the set it drew).
    fn lens(&self) -> Lens {
        let face = studio::face(&studio::body(&self.set.pose), self.set.view);
        let z = self.zoom.max(0.05);
        let lens = Lens::of(self.set.view).orbit(self.orbit).crane(self.crane).aim(face, self.toward).dolly(z.powf(self.optical - 1.0)).zoom(z.powf(self.optical));
        Lens { fish: self.fish, ..lens.rolled(self.turn).by_hand(self.ms, self.hand, self.seed) }
    }
}

/// The studio through `shot`, in the rows above `rows`.
pub(super) fn film(img: &mut Img, lay: &Lay, studio: &mut Studio, shot: &Shot, rows: i32) {
    if lay.w < 2 || rows < 2 {
        return;
    }
    let scene = shot.scene();
    studio.film(&scene, &shot.lens(), img, rows);
}

/// Max at `ms` as `key` poses him (the pose that's on at any moment): each part on its way from the pose before to this one,
/// fast, past it and back for his arms and lean, quicker for his mouth; and never quite still, his head going as he talks.
pub(super) fn moving(ms: i64, seed: u32, key: impl Fn(i64) -> Pose) -> Body {
    const ARMS_MS: i64 = 230;
    const MOUTH_MS: i64 = 80;
    const STEP: i64 = 10;
    let now = key(ms);
    let settled = studio::body(&now);
    let same = |p: &Pose| (p.arms, p.lean, p.nod, p.prop) == (now.arms, now.lean, now.nod, now.prop);
    // When each last changed, looked for back a little at a time, and what it was before.
    let (mut arms, mut mouth) = (None, None);
    let mut back = STEP;
    while back <= ARMS_MS && (arms.is_none() || (mouth.is_none() && back <= MOUTH_MS)) {
        let p = key(ms - back);
        if arms.is_none() && !same(&p) {
            arms = Some((back - STEP / 2, p));
        }
        if mouth.is_none() && back <= MOUTH_MS && p.mouth != now.mouth {
            mouth = Some((back - STEP / 2, p.mouth));
        }
        back += STEP;
    }
    let mut body = match arms {
        Some((since, was)) => {
            let k = ease_back(since as f32 / ARMS_MS as f32);
            Body::mix(&studio::body(&was), &settled, k, 1.0, k)
        }
        None => settled,
    };
    if let Some((since, was)) = mouth {
        let from = Body { mouth: studio::MouthShape::of(was), ..body };
        body = Body::mix(&from, &body, 1.0, ease_out(since as f32 / MOUTH_MS as f32), 1.0);
    }
    // His head bobs as he talks, turns a little this way and that, and he bounces on his heels.
    let talking = !matches!(now.mouth, Mouth::Shut);
    let t = ms as f32;
    if talking {
        body.nod += 0.7 * (t / 47.0).sin();
    }
    body.turn += 0.12 * wave(seed ^ 0x7e, t / 900.0);
    body.bounce += 0.008 * (1.0 + (t / 70.0).sin());
    body
}

/// A smooth wave through `x`, -1 to 1, the same every time.
fn wave(seed: u32, x: f32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let at = |n: f32| (hash2(seed, n as i32 as u32) % 1000) as f32 / 500.0 - 1.0;
    let k = f * f * (3.0 - 2.0 * f);
    at(i) + (at(i + 1.0) - at(i)) * k
}

/// The drawing of a part: where it is and what it has.
pub(super) struct Ctx<'a> {
    pub lay: Lay,
    pub ep: &'a Episode,
    pub plates: &'a mut Plates,
}

/// How often a part that holds is looked at.
const HOLDING: u32 = 4;

/// How many times a second what a part shows changes, `ms` into it: `set_pace`, or 60 under `sixty` (the bumper to its end, as its
/// sunburst goes on turning).
pub(super) fn pace(seg: Seg, ms: i64, ep: &Episode) -> u32 {
    let set = set_pace(seg, ms, ep);
    if SIXTY.get() && (set > HOLDING || seg == Seg::Bumper) { 60 } else { set }
}

/// How often what a part shows changes on a set, `ms` into it: 60 a second, 15, or `HOLDING` (a look now and then).
fn set_pace(seg: Seg, ms: i64, ep: &Episode) -> u32 {
    let busy = |spans: &[(i64, i64)]| spans.iter().any(|(a, b)| (*a..*b).contains(&ms));
    match seg {
        Seg::Open => {
            if ms < 6500 {
                60
            } else {
                4
            }
        }
        Seg::Rant => {
            let cut = ep.cuts.iter().any(|(at, _)| (*at..at + 40).contains(&ms));
            let slides = [(1000, 1100), (6900, 7000), (12_000, 12_100), (17_900, 18_000), (24_000, 24_100), (29_900, 30_000)];
            let gags = GAGS.iter().any(|(at, _)| (*at..at + 650).contains(&ms));
            if cut || busy(&slides) || gags || busy(&[(35_400, 36_600)]) { 60 } else { STUDIO_FPS as u32 }
        }
        Seg::Stampede => 60,
        Seg::Fright => {
            if ms < 3000 {
                return 60;
            }
            let (call, c, _) = fright_call(ms);
            if call == 5 {
                return match c {
                    ..2800 => call_pace(c),
                    2800..3800 => STUDIO_FPS as u32,
                    3800..3900 | 5300..9500 => 15,
                    _ => 60,
                };
            }
            if call == 4 && c >= 4800 {
                return 60;
            }
            call_pace(c)
        }
        Seg::Diversifried => {
            if ms < 2500 || busy(&[(2600, 2700), (4400, 4500), (12_000, 21_000), (21_600, 21_700)]) || (4500..7300).contains(&ms) {
                60
            } else if (4500..19_000).contains(&ms) {
                4
            } else {
                STUDIO_FPS as u32
            }
        }
        Seg::StirFry => {
            if ms < 2500 || busy(&[(6000, 7600), (12_500, 13_500)]) {
                60
            } else {
                STUDIO_FPS as u32
            }
        }
        Seg::Cutaways(_) => {
            // The straps sliding in and out at 60; otherwise the pushes, slow.
            let (a, b) = cutaway_straps();
            let edges = [a.0, a.0 + a.1 - 100, b.0, b.0 + b.1 - 100];
            if edges.iter().any(|e| (*e..e + 100).contains(&ms)) { 60 } else { PUSH_FPS as u32 }
        }
        Seg::Interview => super::interview::pace(ms),
        Seg::Wrap => {
            // The slams, the numbers rolling, the stingers, the cards flipping, the movers sliding in and the stamp, at 60; the
            // lamps chasing round the board between them at 15.
            let moving = [(0, 2500), (2500, 4300), (6500, 7000), (7000, 9400), (11_000, 11_500), (11_500, 12_400), (13_200, 14_100), (15_000, 15_600), (17_100, 17_200)];
            if busy(&moving) { 60 } else if ms >= 17_000 { STUDIO_FPS as u32 } else { 15 }
        }
        Seg::Bumper => {
            if ms < 3600 {
                60
            } else {
                4
            }
        }
        Seg::Mail => super::mail::pace(ms),
        Seg::Charts => super::charts::pace(ms),
        Seg::Darts => super::darts::pace(ms),
        Seg::Takeovers => super::takeover::pace(ms),
        Seg::Noise => super::idents::noise_pace(ms),
        Seg::Break(k) => super::breaks::pace(ms, ep, k),
        Seg::Ident(k) => super::idents::pace(super::idents::dealt(ep.n, k), ms),
    }
}

fn call_pace(c: i64) -> u32 {
    if c < 400 || (500..600).contains(&c) || (2200..2300).contains(&c) || (2800..3800).contains(&c) || (3600..5400).contains(&c) || c >= 5600 {
        60
    } else if c < 2800 {
        STUDIO_FPS as u32
    } else {
        15
    }
}

/// The sound board's buttons in the rant: when, and what they say.
const GAGS: [(i64, t::Id); 4] = [(4500, t::GAG_KACHING), (9000, t::GAG_WRECK), (20_000, t::GAG_DOLLAR), (31_000, t::GAG_MOO)];

/// When the rant's lower thirds are up, and which.
const RANT_BARS: [(i64, i64); 3] = [(1000, 7000), (12_000, 18_000), (24_000, 30_000)];

/// Which call of the round `ms` into it is in (after its title), how far into that, and when it began.
fn fright_call(ms: i64) -> (usize, i64, i64) {
    let n = ((ms - 3000).max(0) / 6000).min(5) as usize;
    let start = 3000 + n as i64 * 6000;
    (n, ms - start, start)
}

/// The dollar card and the buzzer: when, in the round.
const DOLLAR: (i64, i64) = (33_000 + 3800, 33_000 + 9500);

pub(super) fn look(seg: Seg, ms: i64, ep: &Episode, lay: &Lay) -> Look {
    let jolt = |at: &[i64], amp: i32| at.iter().map(|a| shake(ms - a, amp * lay.u, 140, ep.seed ^ *a as u32)).find(|s| *s != (0, 0)).unwrap_or((0, 0));
    match seg {
        Seg::Open => Look { shake: jolt(&open_slams(), 2), ..Look::default() },
        Seg::Rant => {
            let bar = RANT_BARS.iter().any(|(a, b)| (*a..*b).contains(&ms));
            let gag = GAGS.iter().any(|(a, _)| (*a..a + 1000).contains(&ms));
            let gag_at: Vec<i64> = GAGS.iter().map(|(a, _)| *a).chain([35_900]).collect();
            Look { ticker: true, top_bar: lay.two || !bar, live: ms < 4000, bug: !gag, shake: jolt(&gag_at, 2), sink: 0 }
        }
        Seg::Stampede => Look { ticker: true, bug: true, shake: jolt(&[40, 2620, 2860], 2), ..Look::default() },
        Seg::Fright => {
            let card = (DOLLAR.0..DOLLAR.1).contains(&ms);
            let (call, c, _) = fright_call(ms);
            let stamps: Vec<i64> = (0..3).map(|j| 2850 + j * 300).collect();
            let shake = if ms < 3000 || card || (call == 5 && c >= 2800) { jolt(&[200, 600, 9600 + 33_000], 2) } else { jolt(&stamps.iter().map(|s| s + 3000 + call as i64 * 6000).collect::<Vec<_>>(), 2) };
            Look { ticker: !card, top_bar: false, live: ms < 3000, bug: ms < 3000 || ms >= DOLLAR.1, shake, sink: 0 }
        }
        Seg::Diversifried => {
            let studio = (2500..4500).contains(&ms) || ms >= 21_500;
            Look { ticker: true, top_bar: studio && lay.two, live: false, bug: studio, shake: jolt(&[100, 500, 19_000], 2), sink: 0 }
        }
        Seg::StirFry => Look { ticker: true, top_bar: (2500..12_500).contains(&ms) && lay.two, live: false, bug: true, shake: jolt(&[100, 400, 6000, 12_500, 12_800], 2), sink: 0 },
        Seg::Cutaways(_) => {
            let (a, b) = cutaway_straps();
            let strap = [a, b].iter().any(|(from, long)| (*from..from + long).contains(&ms));
            Look { ticker: true, top_bar: lay.two || !strap, live: false, bug: true, shake: (0, 0), sink: 0 }
        }
        Seg::Interview => super::interview::look(ms, ep, lay),
        Seg::Wrap => Look { ticker: true, top_bar: false, live: false, bug: ms >= 17_000, shake: jolt(&[100, 400, 15_000, 15_300], 2), sink: 0 },
        Seg::Bumper => Look::default(),
        Seg::Mail => super::mail::look(ms, ep, lay),
        Seg::Charts => super::charts::look(ms, ep, lay),
        Seg::Darts => super::darts::look(ms, ep, lay),
        Seg::Takeovers => super::takeover::look(ms, ep, lay),
        Seg::Noise => super::idents::noise_look(ms, lay, ep.seed),
        Seg::Break(_) => super::breaks::look(ms),
        Seg::Ident(k) => super::idents::look(super::idents::dealt(ep.n, k), ms, lay, ep.seed),
    }
}

/// When the open's letters slam.
fn open_slams() -> Vec<i64> {
    let bad = t::TITLE_1.t().chars().count() as i64;
    let money = t::TITLE_2.t().chars().count() as i64;
    (0..bad).map(|i| 1500 + i * 180).chain((0..money).map(|i| 2250 + i * 150)).collect()
}

/// Draws `seg`, `ms` into it, into the rows above `rows` of `img`.
pub(super) fn draw(seg: Seg, ms: i64, c: &mut Ctx, img: &mut Img, rows: i32) {
    match seg {
        Seg::Open => open(c, img, ms),
        Seg::Rant => rant(c, img, ms, rows),
        Seg::Stampede => stampede(c, img, ms, rows),
        Seg::Fright => fright(c, img, ms, rows),
        Seg::Diversifried => diversifried(c, img, ms, rows),
        Seg::StirFry => stir_fry(c, img, ms, rows),
        Seg::Cutaways(n) => cutaways(c, img, ms, rows, n),
        Seg::Interview => interview(c, img, ms, rows),
        Seg::Wrap => wrap(c, img, ms, rows),
        Seg::Bumper => bumper(c, img, ms),
        Seg::Mail => super::mail::draw(c, img, ms, rows),
        Seg::Charts => super::charts::draw(c, img, ms, rows),
        Seg::Darts => super::darts::draw(c, img, ms, rows),
        Seg::Takeovers => super::takeover::draw(c, img, ms, rows),
        Seg::Noise => super::idents::noise(c, img, ms),
        Seg::Break(k) => super::breaks::draw(c, img, ms, k),
        Seg::Ident(k) => super::idents::draw(super::idents::dealt(c.ep.n, k), c, img, ms),
    }
}

/// A word's letters slammed one at a time, from `at` (ms) and `gap` apart, `du` pixels a dot, in the middle across, its top at `y`.
#[allow(clippy::too_many_arguments)]
fn slam_letters(img: &mut Img, lay: &Lay, word: &str, du: i32, y: i32, ms: i64, at: i64, gap: i64) {
    let _title = role(Role::Title);
    let x0 = lay.centered_px(word, du);
    let fine = super::draw::fine_now();
    for (i, ch) in word.chars().enumerate() {
        let letter = ch.to_string();
        // Each letter where it is in the word: a set's all as wide, a feed's each as wide as it is.
        let cx = if fine { x0 + width(&word.chars().take(i + 1).collect::<String>(), du) - width(&letter, du) / 2 } else { x0 + i as i32 * 4 * du + 3 * du / 2 };
        pk::slam_title(img, &letter, du, cx, y + 5 * du / 2, ms - at - i as i64 * gap, i64::MAX);
    }
}

fn open(c: &mut Ctx, img: &mut Img, ms: i64) {
    let lay = c.lay;
    let (w, h, u) = (lay.w, lay.h, lay.u);
    if ms >= 6400 {
        img.fill(INK);
        pk::caption(img, &lay, h / 2 - 7 * u, &[t::WRONG_1.t(), t::WRONG_2.t()], WHITE, u);
        super::draw::chrome_text(img, "P&D", lay.right - chrome_width("P&D", u) - 2 * u, lay.bottom - 7 * u, u, INK);
        img.wash(WHITE, flash(ms - 6400));
        return;
    }
    let mid = h as f32 * 0.42;
    sunburst(img, w as f32 / 2.0, mid, 16.0, ms as f32 * 0.0006, [255, 196, 40], [232, 112, 20], 0, h);
    if ms >= 300 {
        let k = ease_back(through(ms - 300, 400));
        coin(img, w as f32 / 2.0, mid, h as f32 * 0.36 * k, ms as f32 * 0.008, u);
    }
    let (bad, money) = (t::TITLE_1.t(), t::TITLE_2.t());
    let du = lay.fits(money, 3).min(lay.fits(bad, 3));
    let (mut y1, y2) = (h * 22 / 100 - 5 * du / 2, h * 55 / 100 - 5 * du / 2);
    // THE BEST OF over it, out of hours: on a feed at the top of its title safe area, the size of what's said, the title under it.
    let best = (!c.ep.snap.open).then(|| t::BEST_OF.t());
    if best.is_some() && lay.fine() {
        y1 = y1.max(lay.top + 7 * lay.said());
    }
    if let Some(best) = best.filter(|_| ms >= 1200) {
        let (d, y) = if lay.fine() { (lay.said(), lay.top) } else { (u, (y1 - 7 * u).max(u)) };
        let _words = role(Role::Words);
        text_edged(img, best, lay.centered_px(best, d), y, d, [255, 230, 120], INK);
    }
    slam_letters(img, &lay, bad, du, y1, ms, 1500, 180);
    slam_letters(img, &lay, money, du, y2, ms, 2250, 150);
    // Once they're all down, the glint goes across both words, and a flare on the last letter.
    if (3300..3700).contains(&ms) {
        let _title = role(Role::Title);
        for (word, y) in [(bad, y1), (money, y2)] {
            let s = Sprite::chrome(word, du, INK);
            let e = (du / 2).max(1);
            glint(img, &s, lay.centered_px(word, du) - e, y - e, through(ms - 3300, 400));
        }
    }
    if (3600..4200).contains(&ms) {
        let _title = role(Role::Title);
        let x = lay.centered_px(money, du) + width(money, du) - du;
        flare(img, x, y2 + du, u, 1.0 - through(ms - 3600, 600));
    }
    herd(img, Beast::Bull, ms - 4000, 1600, h - u, u, 5, 1, c.ep.seed);
    if ms >= 5600 {
        let k = pk::slide(ms - 5600, 10_000).unwrap_or((1.0, 0.0));
        let with = t::WITH_HOST.t();
        let p = lay.t;
        let y = lay.bottom - 9 * p;
        let mut strap = Img::new(w.max(0) as usize, (7 * p) as usize);
        strap.fill(super::ticker::NAVY);
        strap.rect(0, 0, w, p, super::ticker::GOLD);
        let _words = role(Role::Words);
        text(&mut strap, with, lay.centered_t(with), p + p / 2, p, WHITE);
        let shift = -((w as f32) * (1.0 - ease_out(k.0))) as i32;
        for yy in 0..7 * p {
            for x in 0..w {
                if x - shift < w {
                    let px = strap.get(x - shift, yy);
                    img.set(x, y + yy, px);
                }
            }
        }
    }
    img.wash(WHITE, flash(ms).max(pk::flashes(&open_slams(), ms) * 0.6));
}

/// The rant's camera at `ms`: its angle, and when it cut to it.
fn rant_angle(ep: &Episode, ms: i64) -> (Angle, i64) {
    ep.cuts.iter().rev().find(|(at, _)| *at <= ms).map_or((Angle::Wide, 0), |(at, a)| (*a, *at))
}

/// Max in the rant at `ms`: a pose every 400 ms or so, his mouth going, a smack of the button for each of the board's words, and
/// a bull wound up and thrown.
fn rant_pose(ep: &Episode, ms: i64) -> (Pose, bool) {
    if let Some((at, _)) = GAGS.iter().find(|(at, _)| (*at - 150..at + 500).contains(&ms)) {
        return (Pose { lean: 1, ..Pose::of(Arms::Smack, Mouth::Yell) }, ms >= *at - 50);
    }
    if (35_000..35_500).contains(&ms) {
        return (Pose { prop: Prop::Bull, ..Pose::of(Arms::WindUp, Mouth::Grin) }, false);
    }
    if (35_500..37_000).contains(&ms) {
        return (Pose::of(Arms::PointYou, Mouth::Yell), false);
    }
    if ms >= 39_300 {
        return (Pose { lean: 1, ..Pose::of(Arms::Smack, Mouth::Yell) }, ms >= 39_700);
    }
    const ALL: [Arms; 8] = [Arms::Up, Arms::PointYou, Arms::Cross, Arms::Wide, Arms::PointLeft, Arms::Up, Arms::Shrug, Arms::PointYou];
    let beat = (ms / 400) as u32;
    let arms = ALL[(hash2(ep.seed ^ 11, beat) % ALL.len() as u32) as usize];
    const MOUTHS: [Mouth; 4] = [Mouth::Talk, Mouth::Yell, Mouth::Talk, Mouth::Shut];
    let mouth = MOUTHS[(hash2(ep.seed ^ 12, (ms / 133) as u32) % 4) as usize];
    let lean = (hash2(ep.seed ^ 13, beat) % 3) as i8 - 1;
    (Pose { lean, ..Pose::of(arms, mouth) }, false)
}

/// The studio at the desk in the rant, through its camera at `ms`: the wide locked off on its tripod; the close on a Steadicam
/// with a fisheye, drifting round him; the dutch arcing slowly round him as it pushes in. Each way round as its cut deals it.
fn rant_shot(ep: &Episode, ms: i64, set: Set, body: Body) -> Shot {
    let (angle, cut) = rant_angle(ep, ms);
    let since = (ms - cut) as f32;
    let side = if hash2(ep.seed ^ 21, cut as u32).is_multiple_of(2) { 1.0 } else { -1.0 };
    let base = Shot { body: Some(body), ms, seed: ep.seed ^ cut as u32, ..Shot::wide(set) };
    match angle {
        Angle::Close => Shot { zoom: 1.7, toward: 0.85, fish: 0.3, turn: 0.05 * side, hand: 0.03, orbit: side * (0.1 - since / 25_000.0), ..base },
        Angle::Wide => base,
        Angle::Dutch => Shot { zoom: 1.12 + since / 20_000.0, turn: 0.12 * side, toward: 0.3, orbit: side * (since / 18_000.0 - 0.12), ..base },
    }
}

fn rant(c: &mut Ctx, img: &mut Img, ms: i64, rows: i32) {
    let lay = c.lay;
    let (w, u) = (lay.w, lay.u);
    let ep = c.ep;
    // The studio as it was at its last picture, but never from before a cut.
    let at = held(ms, STUDIO_FPS).max(rant_angle(ep, ms).1);
    let (pose, lit) = rant_pose(ep, at);
    let body = moving(at, ep.seed, |t| rant_pose(ep, t).0);
    film(img, &lay, c.plates, &rant_shot(ep, at, Set { lit, ..Set::front(pose) }, body), rows);
    // The bull, thrown at the lens: it grows to fill the screen, and cracks the glass.
    if (35_500..35_900).contains(&ms) {
        let k = through(ms - 35_500, 400);
        let bull = beast(Beast::Bull, u, (ms / 66) as usize);
        bull.draw_scaled(img, w / 2 + (8.0 * u as f32 * (1.0 - k)) as i32, rows / 3 + (rows as f32 * 0.2 * k) as i32, 1.0 + k * k * 9.0);
    }
    if (35_900..36_600).contains(&ms) {
        let fade = 1.0 - through(ms - 35_900, 700);
        let (cx, cy) = (w / 2, rows / 2);
        for spoke in 0..9 {
            let a = spoke as f32 / 9.0 * std::f32::consts::TAU + (hash2(ep.seed, spoke) % 50) as f32 / 100.0;
            let long = (w.max(rows) as f32) * (0.3 + (hash2(ep.seed ^ 1, spoke) % 40) as f32 / 100.0);
            for r in 0..long as i32 {
                img.mix(cx + (a.cos() * r as f32) as i32, cy + (a.sin() * r as f32) as i32, WHITE, 0.9 * fade);
            }
        }
        img.wash(WHITE, flash(ms - 35_900));
    }
    // The sound board's buttons, as words: a burst, the word stamped, under the top bar if it's up.
    let bar_up = lay.two || !RANT_BARS.iter().any(|(a, b)| (*a..*b).contains(&ms));
    let top = if bar_up { lay.bar } else { 0 };
    for (at, said) in GAGS {
        if (at..at + 1000).contains(&ms) {
            let words = pk::lines(said.t());
            let mid = top + (rows - top) * 2 / 5;
            burst(img, w as f32 / 2.0, mid as f32, rows as f32 * 0.22, rows as f32 * 0.42, 9, [255, 214, 40], ep.seed ^ at as u32);
            burst(img, w as f32 / 2.0, mid as f32, rows as f32 * 0.16, rows as f32 * 0.32, 9, [240, 60, 20], ep.seed ^ at as u32 ^ 5);
            for (i, word) in words.iter().enumerate() {
                let du = lay.fits(word, 2);
                let y = mid - (words.len() as i32 * 6 * du) / 2 + i as i32 * 6 * du + 5 * du / 2;
                pk::slam_title(img, word, du, w / 2, y, ms - at - i as i64 * 120, 300);
            }
            img.wash(WHITE, flash(ms - at) * 0.7);
        }
    }
    // The lower thirds: who he is (or a take on a stock), the inverse call, and a take on another (calls.rs deals them).
    let tall = pk::headline_tall(&lay);
    for (i, (from, to)) in RANT_BARS.iter().enumerate() {
        let Some(k) = pk::slide(ms - from, to - from) else { continue };
        let lines = &ep.says.bars[i];
        pk::headline(img, &lay, rows - tall - lay.t, [&lines[0], &lines[1]], k, ep.seed ^ i as u32);
    }
    let (_, cut) = rant_angle(ep, ms);
    img.wash(WHITE, flash(ms - cut) * 0.5);
}

/// THE STAMPEDE's cameras, in turn: which view, its dutch angle, how long it's held (ms), and Max's arms in it.
const CAMERAS: [(View, f32, i64, Arms); 8] = [
    (View::Front, 0.0, 450, Arms::Up),
    (View::Overhead, 0.0, 380, Arms::Up),
    (View::Front, -0.436, 320, Arms::PointYou),
    (View::Front, 0.436, 270, Arms::Wide),
    (View::Profile, 0.0, 230, Arms::PointYou),
    (View::Behind, 0.0, 200, Arms::Up),
    (View::Floor, 0.0, 170, Arms::Up),
    (View::Front, 0.0, 600, Arms::Wide),
];

/// Which camera `ms` into a stampede of `cams` (in order, from `from` ms) is on, and how long it's been on it.
fn camera(cams: &[usize], durations: &[i64], from: i64, ms: i64) -> Option<(usize, i64)> {
    let mut at = from;
    for (i, cam) in cams.iter().enumerate() {
        let long = durations[i];
        if ms < at + long {
            return (ms >= at).then_some((*cam, ms - at));
        }
        at += long;
    }
    None
}

/// How long a stampede's shot holds its wide before the zoom, in ms: a picture of the studio's.
const HOLD: i64 = 33;

/// Max in the stampede at `ms`: smacking the button for its slam, then each camera's arms, yelling (and talking, on the last).
fn stampede_pose(ms: i64) -> Pose {
    if ms < 380 {
        return Pose { lean: 1, ..Pose::of(Arms::Smack, Mouth::Yell) };
    }
    const ORDER: [usize; 8] = [0, 1, 2, 3, 4, 5, 6, 7];
    match camera(&ORDER, &CAMERAS.map(|c| c.2), 380, ms) {
        Some((cam, s)) => Pose::of(CAMERAS[cam].3, if cam == 7 && (s / 133) % 2 == 1 { Mouth::Talk } else { Mouth::Yell }),
        None => Pose::of(Arms::Wide, Mouth::Yell),
    }
}

/// One of the stampede's shots, `s` ms into it, on camera `cam` (0 to 7), Max as `body` has him: cut in on a wide, crash zoom
/// to his face five times as close in 140 ms, a frame past it and back, hold. A crash zoom is the lens's: the camera only
/// lurches in a little as it goes. The fisheye starts closer.
fn crash(c: &mut Ctx, img: &mut Img, cam: usize, s: i64, rows: i32, body: Body) {
    let (view, turn, _, arms) = CAMERAS[cam];
    let set = Set { view, ..Set::front(Pose::of(arms, Mouth::Yell)) };
    let last = cam == 7;
    let s = held(s, STUDIO_FPS);
    // Five times as close, from a wide that's wider than the desk's; the dutch angles and the fisheye start a little closer.
    let (wide, tight): (f32, f32) = match cam {
        7 => (1.3, 3.0),
        2 | 3 => (0.7, 2.8),
        4..=6 => (0.6, 2.8),
        _ => (0.55, 2.75),
    };
    // A picture on the wide, so that each camera's seen for what it is; then the zoom, a picture past it and back.
    let z = s - HOLD;
    let k = if z < 0 { 0.0 } else { ease_expo(z as f32 / 140.0) };
    let mut zoom = wide * (tight / wide).powf(k);
    if (140..174).contains(&z) {
        zoom *= 1.08;
    }
    let shot = Shot { body: Some(body), zoom, optical: 0.85, toward: k, turn, fish: if last { 0.4 } else { 0.0 }, ms: s, ..Shot::wide(set) };
    film(img, &c.lay, c.plates, &shot, rows);
}

/// The switcher's readout, top left: CAM and its number, and a red tally light.
fn readout(img: &mut Img, lay: &Lay, n: usize) {
    let u = lay.t;
    let (x, y) = (lay.left + u, lay.top + u);
    let said = t::CAM.with(&[("n", &n)]);
    let w = width(&said, u) + 6 * u;
    img.rect(x, y, w, 7 * u, INK);
    img.rect(x + u, y + 2 * u, 2 * u, 2 * u, [255, 30, 30]);
    text(img, &said, x + 4 * u, y + u, u, WHITE);
}

fn stampede(c: &mut Ctx, img: &mut Img, ms: i64, rows: i32) {
    let lay = c.lay;
    let w = lay.w;
    let body = moving(held(ms, STUDIO_FPS), c.ep.seed, stampede_pose);
    if ms < 380 {
        let set = Set { lit: true, ..Set::front(stampede_pose(ms)) };
        film(img, &lay, c.plates, &Shot { body: Some(body), zoom: 1.5, toward: 0.6, ..Shot::wide(set) }, rows);
        let word = t::STAMPEDE.t();
        pk::slam_title(img, word, lay.fits(word, 2), w / 2, rows / 2, ms - 40, 200);
        img.wash(WHITE, flash(ms).max(flash(ms - 40)));
        return;
    }
    let order: Vec<usize> = (0..8).collect();
    let long: Vec<i64> = CAMERAS.iter().map(|c| c.2).collect();
    let Some((cam, s)) = camera(&order, &long, 380, ms) else { return };
    crash(c, img, cam, s, rows, body);
    readout(img, &lay, cam + 1);
    if cam == 7 {
        let (a, b) = (t::READY_1.t(), t::READY_2.t());
        let (da, db) = (lay.fits(a, 2), lay.fits(b, 2));
        let (ya, yb) = under(&lay, false, (rows / 3, da), (rows * 2 / 3, db));
        pk::slam_title(img, a, da, w / 2, ya, s - 60, i64::MAX);
        pk::slam_title(img, b, db, w / 2, yb, s - 300, 400);
        img.wash(WHITE, flash(s - 60).max(flash(s - 300)) * 0.6);
    }
    img.wash(WHITE, flash(s) * 0.5);
}

/// A quote as the card at the top shows it: symbol, price, and change, in their colors.
pub(super) fn quote_card(img: &mut Img, lay: &Lay, q: &super::market::Quote, y: i32) {
    let u = lay.t;
    img.rect(0, y, lay.w, 7 * u, super::ticker::NAVY);
    img.rect(0, y, lay.w, u, super::ticker::NAVY_TOP);
    img.rect(0, y + 6 * u, lay.w, u, super::ticker::GOLD);
    let (way, color) = match q.way() {
        Way::Up => (format!("▲{}", change_text(q.change)), [40, 230, 80]),
        Way::Down => (format!("▼{}", change_text(q.change)), [255, 70, 60]),
        Way::Unch => (t::UNCH.t().to_string(), [160, 166, 180]),
    };
    let parts = [(q.sym.to_string(), WHITE), (price_text(q.price), [200, 210, 230]), (way, color)];
    let whole: i32 = parts.iter().map(|(s, _)| width(s, u) + 4 * u).sum::<i32>() - 4 * u;
    let mut x = (lay.left + lay.right - whole) / 2;
    for (s, col) in parts {
        text(img, &s, x, y + u, u, col);
        x += width(&s, u) + 4 * u;
    }
}

fn fright(c: &mut Ctx, img: &mut Img, ms: i64, rows: i32) {
    let lay = c.lay;
    let (w, u) = (lay.w, lay.u);
    let ep = c.ep;
    if ms < 3000 {
        // The title: a storm, and lightning.
        img.rect_v(0, 0, w, rows, [16, 20, 60], [2, 2, 10]);
        for (at, x) in [(300, 0.25), (1500, 0.75), (2300, 0.5)] {
            if (at..at + 150).contains(&ms) {
                bolt(img, (w as f32 * x, 0.0), (w as f32 * (1.0 - x * 0.6), rows as f32), u, ep.seed ^ at as u32);
                img.wash([200, 210, 255], 0.3);
            }
        }
        let (a, b) = (t::FRIGHT_1.t(), t::FRIGHT_2.t());
        let (da, db) = (lay.fits(a, 1), lay.fits(b, 2));
        let (ya, yb) = under(&lay, false, (rows * 3 / 10, da), (rows * 6 / 10, db));
        pk::slam_title(img, a, da, w / 2, ya, ms - 200, 1200);
        pk::slam_title(img, b, db, w / 2, yb, ms - 600, 1200);
        img.wash(WHITE, pk::flashes(&[200, 600], ms) * 0.6);
        return;
    }
    let (n, cl, start) = fright_call(ms);
    let call = ep.calls[n];
    let q = ep.snap.quotes[call.stock];
    let body = moving(held(ms, STUDIO_FPS), ep.seed, fright_pose);
    // Before the last call, a short stampede.
    if n == 4 && cl >= 4800 {
        if let Some((cam, s)) = camera(&MINI, &[300, 300, 300, 300], 4800, cl) {
            crash(c, img, cam, s, rows, body);
            readout(img, &lay, cam + 1);
            img.wash(WHITE, flash(s) * 0.5);
        }
        return;
    }
    if n == 5 && cl >= 2800 {
        return dollar(c, img, ms - start, rows, &q, body);
    }
    if cl < 2800 {
        // A slow push in as he listens, drifting a little round him.
        let held_cl = held(ms, STUDIO_FPS) - start;
        let k = ease_out(held_cl as f32 / 2600.0);
        let side = if n % 2 == 0 { 1.0 } else { -1.0 };
        let shot = Shot { body: Some(body), zoom: 1.0 + 0.25 * k, toward: 0.4, orbit: side * 0.1 * (k - 0.5), ..Shot::wide(Set::front(fright_pose(ms))) };
        film(img, &lay, c.plates, &shot, rows);
        if let Some(k) = pk::slide(cl - 300, 2500) {
            pk::lower_third(img, &lay, rows - 8 * lay.t, Tab::Bolt, CALLERS[call.caller].t(), k, ep.seed ^ n as u32);
        }
        if (500..1500).contains(&cl) {
            quote_card(img, &lay, &q, lay.top);
        }
        if cl >= 1500 {
            pk::struck(img, &lay, lay.top, SOURCES[call.source].t(), call.said.word(), through(cl - 2200, 100));
        }
        if cl < 250 {
            whip(img, 1.0 - cl as f32 / 250.0, -1);
        }
        return;
    }
    // The verdict: stripes, the call struck out above, and Max's words stamped one on another.
    let off = (steps(cl) * (3 * u) as f32) as i32;
    stripes(img, 9 * u, off, [214, 24, 20], [255, 200, 30], 0, rows);
    pk::struck(img, &lay, lay.top, SOURCES[call.source].t(), call.said.word(), 1.0);
    let words = pk::lines(call.said.verdict());
    let mid = lay.bar + (rows - lay.bar) / 2;
    let now = (0..words.len()).rev().find(|j| cl >= 2850 + *j as i64 * 300);
    if let Some(j) = now {
        let last = j + 1 == words.len();
        let du = lay.stamp_fits(words[j], if last { 3 } else { 2 });
        pk::stamp(img, &lay, words[j], du, w / 2, mid, cl - 2850 - j as i64 * 300);
    }
    // And what he makes of it, under the source's call, once the last word's down.
    if cl >= 2850 + words.len() as i64 * 300 {
        let quip = &ep.says.quips[n];
        let p = lay.t;
        let _words = role(Role::Words);
        img.rect_mix(0, lay.top + 7 * p, w, 7 * p, INK, 0.7);
        text_edged(img, quip, lay.centered_t(quip), lay.top + 8 * p, p, [255, 236, 120], INK);
    }
    // Bulls for a buy, bears for a sell, and for TRIPLE BUY, pigs: hogs get fried.
    let beast_kind = match call.said {
        Said::Buy => Beast::Bear,
        Said::Sell => Beast::Bull,
        Said::Hold => Beast::Pig,
    };
    herd(img, beast_kind, cl - 3600, 1800, rows - u, u, 4, if call.said.max_buys() { 1 } else { -1 }, ep.seed ^ n as u32);
    img.wash(WHITE, flash(cl - 2800).max(pk::flashes(&[2850, 3150, 3450], cl) * 0.5));
    if cl >= 5600 {
        whip(img, through(cl - 5600, 400), 1);
    }
}

/// The round's mini-stampede, before its last call: its cameras.
const MINI: [usize; 4] = [2, 4, 6, 7];

/// Max in the round at `ms`: an ear to the caller, talking now and then, then arms crossed as the call's struck out; a camera's
/// arms each in the mini-stampede; and arms wide, grinning, for the dollar.
fn fright_pose(ms: i64) -> Pose {
    let (n, cl, _) = fright_call(ms);
    if n == 4
        && cl >= 4800
        && let Some((cam, _)) = camera(&MINI, &[300, 300, 300, 300], 4800, cl)
    {
        return Pose::of(CAMERAS[cam].3, Mouth::Yell);
    }
    if n == 5 && cl >= 2800 {
        return Pose::of(Arms::Wide, Mouth::Grin);
    }
    if cl < 1500 { Pose::of(Arms::Ear, if (cl / 133) % 3 == 0 { Mouth::Talk } else { Mouth::Shut }) } else { Pose::of(Arms::Cross, Mouth::Shut) }
}

/// The last call's end, `cl` ms into it: Max arms wide, grinning (as `body` has him); I'D BUY THAT FOR A DOLLAR!, on a card of
/// 1987 (pink and cyan, a starburst, chrome, two dollar bills dancing); then the buzzer.
fn dollar(c: &mut Ctx, img: &mut Img, cl: i64, rows: i32, q: &super::market::Quote, body: Body) {
    let lay = c.lay;
    let (w, u) = (lay.w, lay.u);
    if cl >= 9500 {
        // The buzzer.
        let on = (cl / 133) % 2 == 0;
        img.rect_v(0, 0, w, rows, if on { [230, 20, 20] } else { [90, 0, 0] }, [40, 0, 0]);
        let word = t::BUZZER.t();
        pk::stamp(img, &lay, word, lay.stamp_fits(word, 2), w / 2, rows / 2, cl - 9600);
        img.wash(WHITE, flash(cl - 9600) * 0.6);
        return;
    }
    let grin = Set::front(Pose::of(Arms::Wide, Mouth::Grin));
    let h = lay.h;
    if cl < 3800 {
        film(img, &lay, c.plates, &Shot { body: Some(body), zoom: 1.2, toward: 0.5, ..Shot::wide(grin) }, rows);
        img.wash(WHITE, flash(cl - 2800));
        return;
    }
    // The card fills the whole screen, the ticker off; revealed through a growing star.
    let card_ms = cl - 3800;
    let mut card = Img::new(w.max(0) as usize, h.max(0) as usize);
    sunburst(&mut card, w as f32 / 2.0, h as f32 * 0.45, 12.0, steps(card_ms) * 0.05, [255, 110, 200], [40, 220, 240], 0, h);
    let (a, b) = (t::DOLLAR_1.t(), t::DOLLAR_2.t());
    let du = lay.fits(a, 2).min(lay.fits(b, 2));
    let band = 10 * du + 6 * u;
    let top = h / 2 - band / 2 - 2 * u;
    card.rect_mix(0, top, w, band, [40, 0, 70], 0.75);
    pk::slam_title(&mut card, a, du, w / 2, top + band / 4 + u, card_ms - 200, 900);
    pk::slam_title(&mut card, b, du, w / 2, top + band * 3 / 4 - u, card_ms - 500, 1100);
    // The bills, dancing either side.
    if card_ms >= 700 {
        let step = (card_ms / 133) as usize;
        let bill = beast(Beast::Bill, u, step);
        let bob = |i: usize| ((step + i) % 4) as i32 * u - 2 * u;
        bill.draw(&mut card, 2 * u, top - bill.h - u + bob(0));
        bill.draw(&mut card, w - bill.w - 2 * u, top - bill.h - u + bob(2));
        bill.draw(&mut card, 2 * u, top + band + u - bob(1));
        bill.draw(&mut card, w - bill.w - 2 * u, top + band + u - bob(3));
    }
    // And what he'd buy for a dollar.
    let said = format!("{} {}", q.sym, price_text(q.price));
    let _caption = role(Role::Caption);
    let d = lay.fit(&[&said], u);
    text_edged(&mut card, &said, lay.centered_px(&said, d), lay.bottom - 7 * u + 5 * (u - d), d, WHITE, INK);
    let r = (w.max(h) as f32) * 1.6 * ease_out(through(card_ms, 300));
    for y in 0..h {
        for x in 0..w {
            if in_star(x as f32 + 0.5, y as f32 + 0.5, w as f32 / 2.0, h as f32 / 2.0, r) {
                let px = card.get(x, y);
                img.set(x, y, px);
            }
        }
    }
}

fn diversifried(c: &mut Ctx, img: &mut Img, ms: i64, rows: i32) {
    let lay = c.lay;
    let (w, u) = (lay.w, lay.u);
    let ep = c.ep;
    const SLICES: [Rgb; 5] = [[214, 32, 28], [255, 200, 30], [40, 180, 80], [40, 110, 230], [170, 60, 200]];
    if ms < 2500 {
        // A pie chart, turning, under the title.
        let turn = steps(ms) * 0.04;
        let (cx, cy, r) = (w as f32 / 2.0, rows as f32 / 2.0, rows as f32 * 0.7);
        img.fill(INK);
        for y in 0..rows {
            for x in 0..w {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                if dx * dx + dy * dy < r * r {
                    let a = (super::mograph::angle(dy, dx) + turn).rem_euclid(std::f32::consts::TAU);
                    img.set(x, y, mix(SLICES[(a / std::f32::consts::TAU * 5.0) as usize % 5], INK, 0.35));
                }
            }
        }
        let (a, b) = (t::DIV_1.t(), t::DIV_2.t());
        pk::slam_title(img, a, lay.fits(a, 2), w / 2, rows * 3 / 10, ms - 100, i64::MAX);
        pk::slam_title(img, b, lay.fits(b, 1), w / 2, rows * 65 / 100, ms - 500, 1100);
        img.wash(WHITE, pk::flashes(&[100, 500], ms) * 0.6);
        return;
    }
    if !(4500..21_500).contains(&ms) {
        let key = |t: i64| if t < 4500 { Pose::of(Arms::PointYou, if (t / 133) % 2 == 0 { Mouth::Talk } else { Mouth::Yell }) } else { Pose::of(Arms::Shrug, Mouth::Talk) };
        let at = held(ms, STUDIO_FPS);
        let body = moving(at, ep.seed, key);
        // Craning down onto him as the caller's named; and after the wheel, round and in as he shrugs.
        let shot = if ms < 4500 {
            let k = ease_out(through(at - 2500, 2000));
            Shot { crane: 0.45 * (1.0 - k), orbit: -0.18 + 0.1 * k, zoom: 1.0 + 0.1 * k, toward: 0.3, ..Shot::wide(Set::front(key(at))) }
        } else {
            let k = through(at - 21_500, 3500);
            Shot { orbit: 0.16 - 0.14 * k, zoom: 1.05 + 0.2 * k, toward: 0.4, ..Shot::wide(Set::front(key(at))) }
        };
        film(img, &lay, c.plates, &Shot { body: Some(body), ..shot }, rows);
        if ms < 4500 {
            if let Some(k) = pk::slide(ms - 2600, 1900) {
                pk::lower_third(img, &lay, rows - 8 * lay.t, Tab::Bolt, CALLERS[ep.div_caller].t(), k, ep.seed);
            }
        } else if let Some(k) = pk::slide(ms - 21_600, 3400) {
            let lines = if ep.same { [t::ONCE_1.t(), t::ONCE_2.t()] } else { [t::LOTTO_1.t(), t::LOTTO_2.t()] };
            pk::headline(img, &lay, rows - pk::headline_tall(&lay) - lay.t, lines, k, ep.seed);
        }
        return;
    }
    if ms < 12_000 {
        // The board: the caller's five, one after another.
        img.fill(super::ticker::NAVY);
        let _ticker = role(Role::Ticker);
        let first = lay.top.max(u);
        let pitch = ((rows - first - u) / 5).max(6 * u);
        for (j, stock) in ep.picks.iter().enumerate() {
            let at = 4700 + j as i64 * 500;
            if ms < at {
                continue;
            }
            let y = first + j as i32 * pitch;
            let q = ep.snap.quotes[*stock];
            let shift = (w as f32 * (1.0 - ease_out(through(ms - at, 100)))) as i32;
            img.rect(shift, y, w, pitch - u, if j % 2 == 0 { [28, 52, 128] } else { [20, 40, 104] });
            let (way, col) = match q.way() {
                Way::Up => (format!("▲{}", change_text(q.change)), [40, 230, 80]),
                Way::Down => (format!("▼{}", change_text(q.change)), [255, 70, 60]),
                Way::Unch => (t::UNCH.t().to_string(), [160, 166, 180]),
            };
            let ty = y + (pitch - u - 5 * u) / 2;
            text(img, &format!("{}", j + 1), shift + lay.left + u, ty, u, super::ticker::GOLD);
            text(img, q.sym, shift + lay.left + 6 * u, ty, u, WHITE);
            let right = lay.right - u + shift;
            text(img, &way, right - width(&way, u), ty, u, col);
            let price = price_text(q.price);
            text(img, &price, right - width(&way, u) - 2 * u - width(&price, u), ty, u, [200, 210, 230]);
            if ms - at < 100 {
                super::mograph::whoosh(img, shift + w, y, pitch - u, -1, 1.0 - through(ms - at, 100), ep.seed ^ j as u32);
            }
        }
        return;
    }
    // The wheel, spun; it lands on NO.
    img.rect_v(0, 0, w, rows, [30, 10, 50], [6, 2, 14]);
    let (cx, cy, r) = (w as f32 / 2.0, rows as f32 / 2.0 + u as f32, rows as f32 * 0.42);
    let spin = 5.0 * std::f32::consts::TAU * ease_out(through(ms - 12_000, 6500));
    for y in 0..rows {
        for x in 0..w {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let d2 = dx * dx + dy * dy;
            if d2 < r * r {
                let a = (super::mograph::angle(dy, dx) + std::f32::consts::FRAC_PI_2 - spin).rem_euclid(std::f32::consts::TAU);
                let slice = (a / std::f32::consts::TAU * 10.0) as usize;
                let rim = d2 > (r - u as f32) * (r - u as f32);
                img.set(x, y, if rim { [236, 186, 44] } else { SLICES[slice % 5] });
            }
        }
    }
    let tip = (cy - r - u as f32) as i32;
    for i in 0..3 * u {
        img.rect(cx as i32 - (3 * u - i), tip + i, 2 * (3 * u - i), 1, WHITE);
    }
    if ms >= 19_000 {
        burst(img, cx, rows as f32 / 2.0, rows as f32 * 0.24, rows as f32 * 0.46, 11, [214, 24, 20], ep.seed);
        let no = t::NO.t();
        pk::stamp(img, &lay, no, lay.stamp_fits(no, 3), w / 2, rows / 2, ms - 19_000);
        img.wash(WHITE, flash(ms - 19_000) * 0.7);
    } else {
        text_edged(img, "?", cx as i32 - u, cy as i32 - 2 * u, u, WHITE, INK);
    }
}

/// The cutaways' two straps: when each slides in, and how long it stays.
fn cutaway_straps() -> ((i64, i64), (i64, i64)) {
    ((900, CUTAWAYS_MS / 2 - 1100), (CUTAWAYS_MS / 2 + 300, CUTAWAYS_MS / 2 - 1100))
}

/// What the straps say in each run of cutaways: two of two lines.
const CUTAWAY_SAYS: [[[t::Id; 2]; 2]; 3] = [
    [[t::PITCH_1, t::PITCH_2], [t::PITCH_3, t::PITCH_4]],
    [[t::GUT_1, t::GUT_2], [t::GUT_3, t::GUT_4]],
    [[t::HOMEWORK_1, t::HOMEWORK_2], [t::HOMEWORK_3, t::HOMEWORK_4]],
];

/// A run of cutaways' shots: when each starts (ms into it), from which camera, and which way round it drifts as it pushes in.
/// The cameras dealt round the room, a different deal each run and each loop, none twice in a run; each held 2.6 to 3.4 s.
fn cutaway_shots(ep: &Episode, n: u8) -> Vec<(i64, View, f32)> {
    let seed = ep.seed ^ 0x00c0_ffee ^ u32::from(n).wrapping_mul(7919);
    let cams = shuffled(studio::ROUND.to_vec(), seed);
    let (mut out, mut at, mut i) = (Vec::new(), 0, 0u32);
    while at < CUTAWAYS_MS - 1500 {
        let side = if hash2(seed ^ 1, i).is_multiple_of(2) { 1.0 } else { -1.0 };
        out.push((at, cams[i as usize % cams.len()], side));
        at += 2600 + i64::from(hash2(seed ^ 2, i) % 800);
        i += 1;
    }
    out
}

/// Max as he talks through the cutaways: a pose every 650 ms or so, as wild as the rant's; his mouth going.
fn cutaway_pose(seed: u32, ms: i64) -> Pose {
    const ALL: [Arms; 8] = [Arms::Wide, Arms::PointYou, Arms::Shrug, Arms::Up, Arms::PointLeft, Arms::Cross, Arms::Shrug, Arms::Wide];
    const MOUTHS: [Mouth; 6] = [Mouth::Talk, Mouth::Talk, Mouth::Yell, Mouth::Shut, Mouth::Talk, Mouth::Grin];
    let beat = (ms.div_euclid(650)) as u32;
    let arms = ALL[(hash2(seed ^ 31, beat) % ALL.len() as u32) as usize];
    let mouth = MOUTHS[(hash2(seed ^ 32, ms.div_euclid(140) as u32) % MOUTHS.len() as u32) as usize];
    let lean = (hash2(seed ^ 33, beat) % 3) as i8 - 1;
    let nod = (hash2(seed ^ 34, beat) % 2) as i8;
    Pose { lean, nod, ..Pose::of(arms, mouth) }
}

/// A cutaway's camera, `k` of the way through its push in (mostly the camera moving, a little the lens), drifting round him to
/// `side`; Max as `body` has him, in `pose`.
fn cutaway_shot(view: View, side: f32, k: f32, body: Body, pose: Pose) -> Shot {
    Shot { body: Some(body), zoom: 1.0 + 0.32 * k, optical: 0.2, toward: 0.85, orbit: side * (0.09 * k - 0.03), ..Shot::wide(Set { view, ..Set::front(pose) }) }
}

/// A run of cutaways, `ms` into it: Max talking, and the show cutting slowly round the room between cameras each pushing in on
/// him, drifting a little round him as it comes, keeping him in the middle as he moves; two straps of what he's on about.
fn cutaways(c: &mut Ctx, img: &mut Img, ms: i64, rows: i32, n: u8) {
    let lay = c.lay;
    let ep = c.ep;
    let shots = cutaway_shots(ep, n);
    let at = held(ms, PUSH_FPS);
    let i = shots.iter().rposition(|(from, ..)| *from <= ms).unwrap_or(0);
    let (from, view, side) = shots[i];
    let until = shots.get(i + 1).map_or(CUTAWAYS_MS, |s| s.0);
    let at = at.max(from);
    let seed = ep.seed ^ (u32::from(n) << 8);
    let body = moving(at, seed, |t| cutaway_pose(seed, t));
    // Slow and steady, easing in at the start; never stopping before the cut.
    let k = through(at - from, until - from);
    let k = 0.35 * k + 0.65 * k * k * (3.0 - 2.0 * k);
    film(img, &lay, c.plates, &cutaway_shot(view, side, k, body, cutaway_pose(seed, at)), rows);
    let (a, b) = cutaway_straps();
    for (j, (from, long)) in [a, b].into_iter().enumerate() {
        if let Some(k) = pk::slide(ms - from, long) {
            let says = CUTAWAY_SAYS[usize::from(n) % 3][j];
            pk::headline(img, &lay, rows - pk::headline_tall(&lay) - lay.t, [says[0].t(), says[1].t()], k, ep.seed ^ j as u32);
        }
    }
}

fn stir_fry(c: &mut Ctx, img: &mut Img, ms: i64, rows: i32) {
    let lay = c.lay;
    let (w, u) = (lay.w, lay.u);
    let frame = (ms / 66) as u32;
    if ms < 2500 {
        img.rect_v(0, 0, w, rows, [20, 4, 4], [90, 20, 0]);
        // Flames along the bottom, flickering.
        for i in 0..(w / (3 * u)).max(1) + 1 {
            let x = i * 3 * u;
            let tall = rows / 4 + (hash2(frame, i as u32) % (rows as u32 / 4).max(1)) as i32;
            for y in 0..tall {
                let k = y as f32 / tall.max(1) as f32;
                img.rect(x + (k * u as f32) as i32, rows - y, (3 * u) - (k * 2.0 * u as f32) as i32, 1, mix([255, 230, 80], [230, 60, 10], k));
            }
        }
        let (a, b) = (t::BEAR_1.t(), t::BEAR_2.t());
        let (da, db) = (lay.fits(a, 2), lay.fits(b, 2));
        let (ya, yb) = under(&lay, false, (rows * 3 / 10, da), (rows * 62 / 100, db));
        pk::slam_title(img, a, da, w / 2, ya, ms - 100, i64::MAX);
        pk::slam_title(img, b, db, w / 2, yb, ms - 400, 1000);
        img.wash(WHITE, pk::flashes(&[100, 400], ms) * 0.6);
        return;
    }
    let at = held(ms, STUDIO_FPS);
    let chop = ((at - 6000) as f32 / FRAME / 4.0).floor() as i32;
    let key = |t: i64| {
        let frame = (t / 66) as u32;
        match t {
            ..6000 => Pose { prop: Prop::Cleaver, ..Pose::of(Arms::Chop, if frame.is_multiple_of(3) { Mouth::Talk } else { Mouth::Grin }) },
            6000..9000 => Pose { prop: Prop::Cleaver, ..Pose::of(Arms::Smack, Mouth::Yell) },
            _ => Pose::of(Arms::Up, if frame.is_multiple_of(2) { Mouth::Yell } else { Mouth::Grin }),
        }
    };
    let flames = if at >= 7500 { 1 + (at / 66) as u32 } else { 0 };
    let set = Set { bear: Some(if at < 6000 { -1 } else { chop }), wok: Some(flames), ..Set::front(key(at)) };
    film(img, &lay, c.plates, &Shot { body: Some(moving(at, c.ep.seed, key)), zoom: 1.25, toward: 0.15, ..Shot::wide(set) }, rows);
    // The stamps, on a feed under the corner bug (and the top bar, while it's up), one under the other.
    let clear = under_bug(&lay, (2500..12_500).contains(&ms) && lay.two);
    let boxed = |du: i32| 6 * du + 4 * lay.u;
    if (6000..7000).contains(&ms) {
        let word = t::CHOP.t();
        let du = lay.stamp_fits(word, 2);
        let cy = if lay.fine() { (rows / 4).max(clear + boxed(du) / 2) } else { rows / 4 };
        pk::stamp(img, &lay, word, du, w / 2, cy, ms - 6000);
        img.wash(WHITE, flash(ms - 6000));
    }
    if ms >= 12_500 {
        let (a, b) = (t::ORDER_1.t(), t::ORDER_2.t());
        let (mut da, mut db) = (lay.stamp_fits(a, 2), lay.stamp_fits(b, 2));
        let (mut ya, mut yb) = (rows * 3 / 10, rows * 65 / 100);
        if lay.fine() {
            let most = ((rows - clear) / 2 - 4 * lay.u) / 6;
            (da, db) = (da.min(most), db.min(most));
            ya = ya.max(clear + boxed(da) / 2);
            yb = yb.max(ya + boxed(da) / 2 + boxed(db) / 2);
        }
        pk::stamp(img, &lay, a, da, w / 2, ya, ms - 12_500);
        pk::stamp(img, &lay, b, db, w / 2, yb, ms - 12_800);
        img.wash(WHITE, pk::flashes(&[12_500, 12_800], ms) * 0.6);
    }
}

/// Where a word stamped or slammed may start down a feed's screen, under the corner bug, LIVE? and the switcher's readout (and the
/// top bar, if it's up): its letters are as big as the screen's dots, and would be over them.
pub(super) fn under_bug(lay: &Lay, top_bar: bool) -> i32 {
    (if top_bar { lay.bar + lay.t } else { lay.top }) + 14 * lay.t
}

/// Where two titles' middles go down the screen, slammed `da` and `db` pixels a dot: at `ya` and `yb`, as the set has them; on a
/// feed, the first no higher than under the corner bug (`under_bug`) and the second no higher than under the first.
pub(super) fn under(lay: &Lay, top_bar: bool, (ya, da): (i32, i32), (yb, db): (i32, i32)) -> (i32, i32) {
    if !lay.fine() {
        return (ya, yb);
    }
    // A title's sprite is six of its dots tall, its edge and all.
    let ya = ya.max(under_bug(lay, top_bar) + 3 * da);
    (ya, yb.max(ya + 3 * da + 3 * db))
}

/// Max at the desk, for the parts written since (mail.rs, charts.rs, darts.rs): posed as `key` has him at each moment, `at` ms
/// into the shot (held to the studio's pictures), the camera pushing in from the wide to `push` times as close over `long`,
/// held by hand.
pub(super) fn desk(c: &mut Ctx, img: &mut Img, rows: i32, at: i64, long: i64, push: f32, key: impl Fn(i64) -> Pose) {
    let at = held(at, STUDIO_FPS);
    let pose = key(at);
    let set = Set { lit: pose.arms == Arms::Smack, ..Set::front(pose) };
    let k = ease_out(through(at, long));
    let shot = Shot { body: Some(moving(at, c.ep.seed, &key)), zoom: 1.05 + (push - 1.05) * k, toward: 0.5, orbit: 0.06 * (1.0 - k), hand: 0.03, ms: at, seed: c.ep.seed, ..Shot::wide(set) };
    film(img, &c.lay, c.plates, &shot, rows);
}

/// THE INTERVIEW (interview.rs); and once the strut's over, before NOVID tanks, Max at the desk losing his mind.
fn interview(c: &mut Ctx, img: &mut Img, ms: i64, rows: i32) {
    use super::interview::{MAX_FROM, MAX_TO};
    if (MAX_FROM..MAX_TO).contains(&ms) {
        let key = |t: i64| {
            let beat = t.div_euclid(200);
            let arms = [Arms::Up, Arms::Wide, Arms::Up, Arms::Smack][beat.rem_euclid(4) as usize];
            Pose { lean: beat.rem_euclid(3) as i8 - 1, ..Pose::of(arms, if (t / 133) % 2 == 0 { Mouth::Yell } else { Mouth::Grin }) }
        };
        let at = held(ms, STUDIO_FPS);
        let pose = key(at);
        let set = Set { lit: pose.arms == Arms::Smack, ..Set::front(pose) };
        let push = 1.1 + 0.6 * ease_out(through(at - MAX_FROM, MAX_TO - MAX_FROM));
        let shot = Shot { body: Some(moving(at, c.ep.seed, key)), zoom: push, toward: 0.6, hand: 0.04, ms: at, seed: c.ep.seed, ..Shot::wide(set) };
        film(img, &c.lay, c.plates, &shot, rows);
    }
    super::interview::draw(&c.lay, c.ep, img, ms, rows, c.plates);
}

/// A number rolling up to `said` as an odometer does, its left at `x`, `d` pixels a dot: each digit's wheel turning through
/// once and on to its own, the rightmost last; `k` of the way (0 to 1). What isn't a digit stands still.
#[allow(clippy::too_many_arguments)]
pub(super) fn rolled(img: &mut Img, said: &str, x: i32, y: i32, d: i32, c: Rgb, k: f32) {
    let chars: Vec<char> = said.chars().collect();
    let n = chars.len().max(1) as f32;
    let tall = 5 * d;
    // A figure's wheel as wide as a figure is (the figures are all as wide as each other).
    let wide = width("0", d);
    let mut cell = Img::new(wide.max(1) as usize, (tall * 2 + d).max(1) as usize);
    for (i, ch) in chars.iter().enumerate() {
        let cx = x + width(&chars[..=i].iter().collect::<String>(), d) - width(&ch.to_string(), d);
        let Some(to) = ch.to_digit(10) else {
            text(img, &ch.to_string(), cx, y, d, c);
            continue;
        };
        // The wheels settle left to right, each a little after the one before.
        let own = ((k - i as f32 / n * 0.4) / 0.6).clamp(0.0, 1.0);
        let at = (10.0 + to as f32) * ease_out(own);
        let (now, frac) = (at.floor() as u32 % 10, at - at.floor());
        cell.fill([0, 0, 0]);
        text(&mut cell, &now.to_string(), 0, 0, d, c);
        text(&mut cell, &((now + 1) % 10).to_string(), 0, tall + d, d, c);
        let off = (frac * (tall + d) as f32) as i32;
        for yy in 0..tall {
            for xx in 0..wide {
                let p = cell.get(xx, yy + off);
                if p != [0, 0, 0] {
                    img.set(cx + xx, y + yy, p);
                }
            }
        }
    }
}

/// The scoreboard's lamps round its edge, chasing: every fourth lit, a step every `step` ms.
pub(super) fn lamps(img: &mut Img, w: i32, rows: i32, u: i32, ms: i64, lit: Rgb) {
    let pitch = 2 * u;
    let (across, down) = ((w / pitch).max(1), (rows / pitch).max(1));
    let round = 2 * (across + down);
    let at = (ms / 66) as i32;
    for i in 0..round {
        let (x, y) = if i < across {
            (i * pitch, 0)
        } else if i < across + down {
            ((across - 1) * pitch, (i - across) * pitch)
        } else if i < 2 * across + down {
            ((2 * across + down - 1 - i) * pitch, (down - 1) * pitch)
        } else {
            (0, (round - 1 - i) * pitch)
        };
        let on = (i + at).rem_euclid(4) == 0;
        img.rect(x, y, u, u, if on { lit } else { [40, 34, 30] });
    }
}

/// The scoreboard's dark, its unlit lamps in rows.
pub(super) fn board(img: &mut Img, w: i32, rows: i32, u: i32) {
    img.fill([10, 10, 14]);
    for y in (3 * u..rows - 2 * u).step_by((2 * u) as usize) {
        for x in (2 * u..w - 2 * u).step_by((2 * u) as usize) {
            img.rect(x, y, u, u, [22, 22, 28]);
        }
    }
}

/// The sports stinger between the wrap's boards, `k` of the way through: a band of gold and navy stripes swept across on the
/// diagonal, wiping one board off and the next on, P&D in chrome at its middle.
fn stinger(img: &mut Img, lay: &Lay, rows: i32, k: f32) {
    let (w, u) = (lay.w, lay.u);
    let span = (w + rows) as f32;
    let (lead, tail) = (span * 2.0 * k, span * (2.0 * k - 1.0));
    for y in 0..rows {
        for x in 0..w {
            let p = (x + rows - y) as f32;
            if p < lead && p > tail {
                let band = ((p - tail) as i32 / (3 * u)) % 3;
                let edge = lead - p < u as f32 || p - tail < u as f32;
                img.set(x, y, if edge { WHITE } else { [super::ticker::GOLD, super::ticker::NAVY, super::ticker::NAVY_TOP][band as usize] });
            }
        }
    }
    if (0.35..0.65).contains(&k) {
        let s = Sprite::chrome("P&D", lay.fits("P&D", 3), INK);
        let sk = 1.0 + 0.3 * (1.0 - (k - 0.35) / 0.3);
        s.draw_scaled(img, w / 2, rows / 2, sk);
    }
}

/// A row of the wrap's boards drawn into a picture of its own, `tall` high and the screen's width.
fn card_img(lay: &Lay, tall: i32, draw: impl FnOnce(&mut Img)) -> Img {
    let mut own = Img::new(lay.w.max(0) as usize, tall.max(0) as usize);
    draw(&mut own);
    own
}

/// A card flipped in about its middle row, `k` of the way (0 its edge on; it shows its back, navy, until it's half over), its
/// top at `y`.
fn flip(img: &mut Img, card: &Img, y: i32, k: f32) {
    let tall = card.h as i32;
    let turn = (k * std::f32::consts::PI).cos();
    let seen = ((tall as f32) * turn.abs()).round() as i32;
    if seen <= 0 {
        return;
    }
    let mid = y + tall / 2;
    let top = mid - seen / 2;
    for yy in 0..seen {
        let from = (yy * tall / seen).min(tall - 1);
        for x in 0..card.w as i32 {
            let c = if turn > 0.0 { if yy == 0 { super::ticker::GOLD } else { super::ticker::NAVY } } else { card.get(x, from) };
            img.set(x, top + yy, c);
        }
    }
}

/// A quote's change for the wrap: an arrow and its percentage, in its colors.
fn pct_text(q: &super::market::Quote) -> (String, Rgb) {
    let pct = q.pct().abs();
    let said = if pct >= 10.0 { format!("{pct:.0}%") } else { format!("{pct:.1}%") };
    match q.way() {
        _ if q.halted => (t::HALTED.t().to_string(), super::ticker::ORANGE),
        Way::Up => (format!("▲{said}"), [40, 230, 80]),
        Way::Down => (format!("▼{said}"), [255, 70, 60]),
        Way::Unch => (t::UNCH.t().to_string(), [160, 166, 180]),
    }
}

/// THE MARKET WRAP, as a sports scoreboard that never stands still: the title; BULLS against BEARS, the score rolling up as
/// odometers do, the lamps chasing round the board; a stinger; the indexes on cards flipped in one after another, their levels
/// rolling; a stinger; the day's winners sliding in from the left, the top dog on a comet, and its losers from the right; what
/// kind of day it was, stamped; and Max, signing off.
fn wrap(c: &mut Ctx, img: &mut Img, ms: i64, rows: i32) {
    let lay = c.lay;
    let (w, u) = (lay.w, lay.u);
    let ep = c.ep;
    let amber = [255, 180, 30];
    if ms < 2500 {
        board(img, w, rows, u);
        lamps(img, w, rows, u, ms, amber);
        let (a, b) = (t::WRAP_1.t(), t::WRAP_2.t());
        pk::slam_title(img, a, lay.fits(a, 1), w / 2, rows * 3 / 10, ms - 100, i64::MAX);
        pk::slam_title(img, b, lay.fits(b, 2), w / 2, rows * 62 / 100, ms - 400, 1000);
        img.wash(WHITE, pk::flashes(&[100, 400], ms) * 0.6);
        return;
    }
    if ms >= 17_000 {
        // Pushing in as he signs off.
        let key = |t: i64| Pose::of(Arms::PointYou, if (t / 133) % 3 == 0 { Mouth::Talk } else { Mouth::Grin });
        let at = held(ms, STUDIO_FPS);
        let k = ease_out(through(at - 17_000, 3000));
        let shot = Shot { body: Some(moving(at, ep.seed, key)), zoom: 1.05 + 0.25 * k, toward: 0.5, orbit: 0.08 * (1.0 - k), ..Shot::wide(Set::front(key(at))) };
        film(img, &lay, c.plates, &shot, rows);
        if let Some(k) = pk::slide(ms - 17_100, 2900) {
            pk::headline(img, &lay, rows - pk::headline_tall(&lay) - lay.t, [&ep.says.bye[0], &ep.says.bye[1]], k, ep.seed);
        }
        return;
    }
    let snap = &ep.snap;
    match ms {
        // BULLS against BEARS.
        ..7000 => {
            board(img, w, rows, u);
            lamps(img, w, rows, u, ms, amber);
            let _ticker = role(Role::Ticker);
            let (bulls, bears) = snap.score();
            let k = through(ms - 2500, 1600);
            let (lb, lr) = (t::BULLS.t(), t::BEARS.t());
            let half = w / 2;
            // Each side's words in the middle of its half of where words go (a set's halves, as wide as each other).
            let (left_half, right_half) = (half - lay.left, if lay.fine() { lay.right - half } else { half });
            let at_left = |s: &str, d: i32| lay.left + (left_half - width(s, d)) / 2;
            let at_right = |s: &str, d: i32| half + (right_half - width(s, d)) / 2;
            let top = (lay.top + u).max(3 * u);
            text(img, lb, at_left(lb, u), top, u, [40, 230, 80]);
            text(img, lr, at_right(lr, u), top, u, [255, 70, 60]);
            let d = if lay.two { 3 } else { 2 } * u;
            let (nb, nr) = (format!("{bulls:02}"), format!("{bears:02}"));
            let y = top + 7 * u;
            rolled(img, &nb, at_left(&nb, d), y, d, amber, k);
            rolled(img, &nr, at_right(&nr, d), y, d, amber, k);
            img.rect(half, 3 * u, u.max(1), rows - 6 * u, [60, 60, 70]);
            // Who's winning, lit when the wheels have stopped.
            if ms >= 4300 {
                let lead = if bulls >= bears { half / 2 } else { half + half / 2 };
                let (glow, at) = (if bulls >= bears { [40, 230, 80] } else { [255, 70, 60] }, y + 5 * d + 2 * u);
                if at + u <= rows - 2 * u {
                    img.rect(lead - 4 * u, at, 8 * u, u, glow);
                }
            }
            if ms >= 6500 {
                stinger(img, &lay, rows, through(ms - 6500, 500));
            }
        }
        // The indexes, on cards.
        7000..11_500 => {
            board(img, w, rows, u);
            lamps(img, w, rows, u, ms, [120, 200, 255]);
            let _ticker = role(Role::Ticker);
            let first = lay.top.max(2 * u);
            let pitch = ((rows - first - 2 * u) / 3).clamp(7 * u, 12 * u);
            for (j, q) in snap.indices.iter().enumerate() {
                let at = 7000 + j as i64 * 300;
                if ms < at {
                    continue;
                }
                let y = first + j as i32 * pitch;
                let level = index_level(q.price);
                let (way, col) = match q.way() {
                    Way::Up => (format!("▲{}", index_change(q.change)), [40, 230, 80]),
                    Way::Down => (format!("▼{}", index_change(q.change)), [255, 70, 60]),
                    Way::Unch => (t::UNCH.t().to_string(), [160, 166, 180]),
                };
                let roll = through(ms - at - 600, 900);
                // Its name, its level and its change, as big as the screen's dots, or smaller where they wouldn't fit between.
                let d = lay.fit(&[&format!("{}  {level}  {way}", q.sym)], u);
                let card = card_img(&lay, pitch - u, |own| {
                    own.fill(if j % 2 == 0 { [28, 52, 128] } else { [20, 40, 104] });
                    own.rect(0, 0, lay.w, u, super::ticker::NAVY_TOP);
                    let ty = (pitch - u - 5 * d) / 2;
                    text(own, q.sym, lay.left + u, ty, d, [255, 222, 40]);
                    text(own, &way, lay.right - u - width(&way, d), ty, d, col);
                    rolled(own, &level, lay.right - u - width(&way, d) - 2 * d - width(&level, d), ty, d, WHITE, roll);
                });
                flip(img, &card, y, through(ms - at, 600));
            }
            if ms >= 11_000 {
                stinger(img, &lay, rows, through(ms - 11_000, 500));
            }
        }
        // The winners, then the losers.
        11_500..15_000 => {
            let up = ms < 13_200;
            let from = if up { 11_500 } else { 13_200 };
            board(img, w, rows, u);
            lamps(img, w, rows, u, ms, if up { [40, 230, 80] } else { [255, 70, 60] });
            let head = if up { t::WRAP_WINNERS.t() } else { t::WRAP_LOSERS.t() };
            let tab = if up { [20, 150, 50] } else { [190, 30, 30] };
            let tab_y = lay.top.max(u);
            img.rect(0, tab_y, w, 7 * u, tab);
            text(img, head, lay.centered(head, 1), tab_y + u, u, WHITE);
            let _ticker = role(Role::Ticker);
            let leaders = snap.leaders(3, up);
            let pitch = ((rows - tab_y - 9 * u) / 3).clamp(6 * u, 10 * u);
            for (j, i) in leaders.iter().enumerate() {
                let at = from + 200 + j as i64 * 200;
                if ms < at {
                    continue;
                }
                let q = snap.quotes[*i];
                let y = tab_y + 8 * u + j as i32 * pitch;
                let k = ease_out(through(ms - at, 150));
                let shift = ((w as f32) * (1.0 - k)) as i32 * if up { -1 } else { 1 };
                img.rect(shift, y, w, pitch - u, if j % 2 == 0 { [28, 52, 128] } else { [20, 40, 104] });
                let ty = y + (pitch - u - 5 * u) / 2;
                let (pct, col) = pct_text(&q);
                text(img, &format!("{}", j + 1), shift + lay.left + u, ty, u, super::ticker::GOLD);
                text(img, q.sym, shift + lay.left + 5 * u, ty, u, WHITE);
                text(img, &pct, shift + lay.right - u - width(&pct, u), ty, u, col);
                if up && j == 0 && ms - at >= 150 {
                    super::mograph::comet(img, shift, y, w, pitch - u, q.pct().abs() > 5.0, u);
                }
                if ms - at < 150 {
                    super::mograph::whoosh(img, if up { shift + w } else { shift }, y, pitch - u, if up { 1 } else { -1 }, 1.0 - k, ep.seed ^ j as u32);
                }
            }
            if leaders.is_empty() {
                let none = t::UNCH.t();
                text(img, none, lay.centered(none, 1), rows / 2, u, [160, 166, 180]);
            }
        }
        // What kind of day it was, stamped.
        _ => {
            let (c1, c2) = match snap.mood {
                super::market::Mood::Rally | super::market::Mood::Up(_) => ([40, 200, 80], [10, 90, 30]),
                super::market::Mood::Crash | super::market::Mood::Down(_) => ([230, 40, 30], [90, 10, 10]),
                super::market::Mood::Flat => ([120, 124, 140], [50, 52, 64]),
                super::market::Mood::Squeeze(_) => ([200, 60, 220], [60, 10, 90]),
                _ => ([255, 196, 40], [200, 90, 20]),
            };
            sunburst(img, w as f32 / 2.0, rows as f32 / 2.0, 14.0, steps(ms) * 0.03, c1, c2, 0, rows);
            let said = super::calls::mood_stamp(snap.mood);
            let words = pk::lines(&said);
            for (j, word) in words.iter().enumerate() {
                let du = lay.stamp_fits(word, 2);
                let y = rows / 2 + (j as i32 * 2 - words.len() as i32 + 1) * 4 * du;
                pk::stamp(img, &lay, word, du, w / 2, y, ms - 15_000 - j as i64 * 300);
            }
            let kind = match snap.mood {
                super::market::Mood::Crash | super::market::Mood::Down(_) => Beast::Bear,
                super::market::Mood::Flat => Beast::Pig,
                _ => Beast::Bull,
            };
            herd(img, kind, ms - 15_400, 1600, rows - u, u, 4, 1, ep.seed ^ 17);
            img.wash(WHITE, pk::flashes(&[15_000, 15_300], ms) * 0.6);
        }
    }
}

fn bumper(c: &mut Ctx, img: &mut Img, ms: i64) {
    let lay = c.lay;
    let (w, h, u) = (lay.w, lay.h, lay.u);
    let spin = steps(ms) * 0.02;
    sunburst(img, w as f32 / 2.0, h as f32 * 0.4, 14.0, spin, super::ticker::NAVY, [24, 44, 110], 0, h);
    let (a, b) = (t::TITLE_1.t(), t::TITLE_2.t());
    let (da, db) = (lay.fits(a, 2), lay.fits(b, 2));
    // Down the screen as the set has them; on a feed, from the top of its title safe area down, one under another, and what's
    // said under them the size of what's said, so that the herd goes by under it all.
    let (ya, yb, yc, dc) = if lay.fine() {
        let ya = (h * 18 / 100).max(lay.top + 3 * da);
        let yb = (h * 40 / 100).max(ya + 3 * da + 3 * db);
        (ya, yb, yb + 3 * db + u, lay.said())
    } else {
        (h * 18 / 100, h * 40 / 100, h * 56 / 100, u)
    };
    pk::slam_title(img, a, da, w / 2, ya, ms - 100, i64::MAX);
    pk::slam_title(img, b, db, w / 2, yb, ms - 250, 700);
    if ms >= 600 {
        pk::caption(img, &lay, yc, &[t::BACK_1.t(), t::BACK_2.t()], WHITE, dc);
    }
    herd(img, Beast::Bull, ms - 1500, 2000, h - u, u, 6, -1, c.ep.seed ^ 3);
    img.wash(WHITE, flash(ms).max(pk::flashes(&[100, 250], ms) * 0.6));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_run_down_adds_up_to_the_loop() {
        assert_eq!(RUNDOWN.iter().map(|(_, l)| l).sum::<i64>(), LOOP_MS);
        assert_eq!(segment(0).0, Seg::Open);
        assert_eq!(segment(8000), (Seg::Rant, 0, 8000));
        assert_eq!(segment(LOOP_MS - 1).0, Seg::Ident(1));
        assert_eq!(segment(LOOP_MS + 5).0, Seg::Ident(1), "past the end, the last");
        // What was there before the breaks is where it was: the loop's first half-minute and a bit.
        assert_eq!(starts(Seg::Diversifried), 106_000);
        // Each break comes after BAD MONEY WILL BE RIGHT BACK, and an ident after it.
        for k in 0..2u8 {
            let i = RUNDOWN.iter().position(|(s, _)| *s == Seg::Break(k)).unwrap_or(0);
            assert_eq!((RUNDOWN[i - 1].0, RUNDOWN[i + 1].0), (Seg::Bumper, Seg::Ident(k)));
        }
        // A loop's a whole number of the clock's 60ths.
        assert_eq!(LOOP_MS * 60 % 1000, 0);
        assert_eq!(starts(Seg::Stampede), 48_000);
        // The stampede's shots, after its slam, fill it to the end, each shorter than the last until ARE YOU READY? holds.
        let shots: i64 = CAMERAS.iter().map(|c| c.2).sum();
        assert_eq!(380 + shots, RUNDOWN[2].1);
        assert!(CAMERAS.windows(2).take(6).all(|w| w[1].2 < w[0].2));
    }

    #[test]
    fn an_episode_has_six_different_calls_ending_on_a_cheap_one() {
        for n in 1000..1040 {
            let ep = Episode::new(n);
            let stocks: std::collections::HashSet<usize> = ep.calls.iter().map(|c| c.stock).collect();
            assert_eq!(stocks.len(), 6);
            assert!(ep.snap.cheap().contains(&ep.calls[5].stock));
            let callers: std::collections::HashSet<usize> = ep.calls.iter().map(|c| c.caller).chain([ep.div_caller]).collect();
            assert_eq!(callers.len(), 7, "nobody calls twice");
            assert!(ep.cuts.windows(2).all(|w| w[0].1 != w[1].1 && (2000..4000).contains(&(w[1].0 - w[0].0))));
        }
        assert!(!Said::Buy.max_buys());
        assert!(Said::Hold.max_buys() && Said::Sell.max_buys());
    }

    #[test]
    fn every_part_draws_at_every_size_without_falling_over() {
        let ep = Episode::new(1_088_000);
        let mut plates = Plates::default();
        for (w, h) in [(64, 48), (85, 48), (96, 72), (128, 96), (170, 96), (12, 9), (2, 1)] {
            let lay = Lay::new(w, h);
            let mut img = Img::new(w, h);
            for ms in (0..LOOP_MS).step_by(733) {
                let (seg, at, _) = segment(ms);
                let look = look(seg, at, &ep, &lay);
                draw(seg, at, &mut Ctx { lay, ep: &ep, plates: &mut plates }, &mut img, look.rows(&lay));
                assert!(pace(seg, at, &ep) >= 4);
            }
        }
    }

    #[test]
    fn max_goes_from_pose_to_pose_through_the_frames_between_and_lands() {
        let ep = Episode::new(1_088_000);
        let key = |t: i64| rant_pose(&ep, t).0;
        // A beat where his arms change in the rant, and hold for a while after.
        let change = (2..90).map(|b| b * 400).find(|ms| key(*ms).arms != key(ms - 1).arms && key(ms + 350) == key(*ms) && key(ms - 1).arms == key(ms - 300).arms).unwrap();
        let hand = |ms: i64| moving(ms, ep.seed, key).arms[0].1;
        let (from, to) = (studio::body(&key(change - 1)).arms[0].1, studio::body(&key(change)).arms[0].1);
        assert_eq!(hand(change - 1), from, "settled before it");
        let between = hand(change + 66);
        assert!(between != from && between != to, "on its way, two frames in");
        assert_eq!(hand(change + 300), to, "and landed");
        // Past it and back: somewhere on the way it's further from where it was than where it lands.
        let d = |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>();
        assert!((0..230).step_by(10).any(|t| d(hand(change + t), from) > d(to, from) + 1e-6), "an overshoot");
        // The studio's moment holds still between its pictures, and is never later than the moment.
        assert!((0..2000).all(|ms| held(ms, STUDIO_FPS) <= ms && ms - held(ms, STUDIO_FPS) < 34));
        assert_eq!((0..1000).map(|ms| held(ms, STUDIO_FPS)).collect::<std::collections::BTreeSet<_>>().len(), 30);
        assert_eq!((0..1000).map(|ms| held(ms, PUSH_FPS)).collect::<std::collections::BTreeSet<_>>().len(), 15);
        // Where it all moves at 60, whatever each part's own pace, and only while that's held.
        {
            let _sixty = sixty(true);
            assert_eq!((0..1000).map(|ms| held(ms, PUSH_FPS)).collect::<std::collections::BTreeSet<_>>().len(), 60);
            assert!(steps(100) > steps(83), "what goes round goes on between its steps");
        }
        assert_eq!((held(1033, PUSH_FPS), steps(100)), (held(1000, PUSH_FPS), 1.0), "a set's own again");
    }

    #[test]
    fn what_moves_at_all_moves_at_60_in_the_card_and_what_holds_still_holds() {
        let ep = Episode::new(1_088_000);
        let (mut moving, mut slower) = (0, 0);
        for ms in (0..LOOP_MS).step_by(50) {
            let (seg, at, _) = segment(ms);
            let set = pace(seg, at, &ep);
            let card = {
                let _sixty = sixty(true);
                pace(seg, at, &ep)
            };
            // (The bumper holds on a set, but for its sunburst.)
            assert_eq!(card, if set == HOLDING && seg != Seg::Bumper { HOLDING } else { 60 }, "{seg:?} {at}");
            (moving, slower) = (moving + i32::from(set != HOLDING), slower + i32::from(set != HOLDING && set < 60));
        }
        assert!(slower * 2 > moving, "most of the show's slower than that on a set: {slower} of {moving}");
    }

    #[test]
    fn what_holds_in_the_card_is_the_same_picture_a_60th_on_and_the_bumper_isnt() {
        let ep = Episode::new(1_088_000);
        let lay = Lay::new(170, 96);
        let _sixty = sixty(true);
        let mut plates = Plates::default();
        let mut picture = |seg: Seg, at: i64| {
            let mut img = Img::new(170, 96);
            let rows = look(seg, at, &ep, &lay).rows(&lay);
            draw(seg, at, &mut Ctx { lay, ep: &ep, plates: &mut plates }, &mut img, rows);
            img.px
        };
        let (mut held, mut changed) = (0, Vec::new());
        for ms in (0..LOOP_MS).step_by(250) {
            let (seg, at, _) = segment(ms);
            let next = segment(ms + 17);
            if (pace(seg, at, &ep) == HOLDING || (seg == Seg::Bumper && at > 1000)) && next.0 == seg && next.1 > at {
                let same = picture(seg, at) == picture(seg, at + 17);
                if seg == Seg::Bumper {
                    assert!(!same, "the bumper's sunburst goes on turning, {at} ms in");
                } else {
                    held += 1;
                    if !same {
                        changed.push((seg, at));
                    }
                }
            }
        }
        // One of them now and then is just as something else comes up, which is what it's looked at for.
        assert!(held > 20 && changed.len() * 20 <= held, "{} of {held} aren't holding: {changed:?}", changed.len());
    }

    #[test]
    fn the_cutaways_cut_slowly_round_the_room_and_every_camera_sees_his_face() {
        let him = |c: Rgb| [studio::SKIN, [120, 84, 64], [236, 50, 50], [16, 12, 20], [206, 212, 232], [132, 138, 160], [250, 250, 255]].iter().any(|m| (0..3).all(|i| (i32::from(c[i]) - i32::from(m[i])).abs() < 90));
        let mut seen = std::collections::HashSet::new();
        for n in 1_088_000..1_088_003 {
            let ep = Episode::new(n);
            for run in 0..3u8 {
                let shots = cutaway_shots(&ep, run);
                assert!(shots.len() >= 3, "{} shots", shots.len());
                let views: std::collections::HashSet<View> = shots.iter().map(|s| s.1).collect();
                assert_eq!(views.len(), shots.len(), "no camera twice in a run");
                for (i, (from, view, side)) in shots.iter().enumerate() {
                    seen.insert(*view);
                    let until = shots.get(i + 1).map_or(CUTAWAYS_MS, |s| s.0);
                    assert!((2600..3400).contains(&(until - from)) || i + 1 == shots.len(), "{}", until - from);
                    // At the start of its push and at its end, his face is on screen, and it's him there.
                    for t in [*from, until - 1] {
                        let seed = ep.seed ^ (u32::from(run) << 8);
                        let body = moving(t, seed, |t| cutaway_pose(seed, t));
                        let k = if t == *from { 0.0 } else { 1.0 };
                        let shot = cutaway_shot(*view, *side, k, body, cutaway_pose(seed, t));
                        let scene = shot.scene();
                        let lens = shot.lens();
                        let mut img = Img::new(64, 40);
                        Studio::default().film(&scene, &lens, &mut img, 40);
                        let [x, y, _] = studio::on_screen(&lens, 64, 40, studio::face(&body, *view));
                        assert!((4.0..60.0).contains(&x) && (2.0..38.0).contains(&y), "{view:?}: {x}, {y}");
                        let c = img.get(x as i32, y as i32);
                        assert!(him(c), "{view:?}: {c:?}");
                    }
                }
            }
        }
        assert!(seen.len() >= 10, "{} of the cameras", seen.len());
    }
}
