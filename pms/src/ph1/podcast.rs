//! THE PODCAST: a mouse with a mullet, a red quilted vest and a microphone sings whatever's on, at his desk, and means it. His guest has never
//! said a word. His producer's behind glass, and there's a caller on a bad line.
//!
//! The microphone's on a sprung arm that won't stay where it's put: it sinks between the kicks, and he goes down after it; when his head goes back
//! it's to come up after him. The bulbs on the curtain are the song's own bands. At the back of the den, behind the curtain, it's noon, and there's
//! a hillside that's being dug.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use pms_draw::solid::{Cam, Ctx, Face, Frame, Mat, Mesh, Rgb, Sheet, V3, add, color, cross, dot, lerp as lerp3, mul, shade, sub, turn};

use super::live::{self, Camera, Cuts, Shot, blob, lamp, looks, onto, quad, slab};
use super::look::{CREAM, INK, LOUD, cast_for, logo, wrapped};
use super::moves::Move;
use super::place::{Go, Place, dennis, dot as producer, walt};
use crate::feed::fonts::{Cast, Cut, NORMAL};
use crate::feed::motion::ease::{chance, lerp, past, smooth, span, wiggle};
use crate::feed::motion::ink::{Path, put};
use crate::feed::motion::letters::{Set, word};
use crate::feed::motion::{Paint, Stage, faint, light, lit};
use crate::feed::pic::mix;
use crate::feed::shape::Map;
use crate::lang::ph1 as t;
use crate::mice::cast::{Level, Xf, built};
use crate::mice::paws::{self, DOWNISH, FIST, FLAT as PALM_DOWN, HEADPHONE, OPEN, POINT, Paw, paw};
use crate::mice::worn::{self, Tailor, Worn, frame};
use crate::mice::{Detail, Leg, Mouse, Prop, Squeak, rest};

// --- Where things are ------------------------------------------------------------------------------------------------------------------------

/// Where he is, and his guest's chair; the desk, from corner to corner; the curtain, how far back and from where to where.
const HIS: V3 = [-0.12, 0.0, 0.10];
const GUEST: V3 = [1.38, 0.0, 0.40];
const DESK: (V3, V3) = ([-1.02, 0.0, -0.64], [0.62, 0.36, -0.16]);
const BACK: f32 = 1.05;
const CURTAIN: (f32, f32) = (-1.08, 2.42);
const HIGH: f32 = 2.36;
/// Where the microphone's arm is fixed, and how long each half of it is.
const FOOT: V3 = [0.53, 0.40, -0.26];
const ARM: f32 = 0.56;
/// The sign: its middle, and half how wide and how high it is.
const SIGN: (V3, f32, f32) = ([-0.73, 0.985, 0.90], 0.38, 0.19);
/// The producer's window.
const WINDOW: [f32; 4] = [-1.80, -1.16, 0.62, 1.26];
/// The laptop: where its hinge's middle is.
const LAPTOP: V3 = [-0.66, 0.36, -0.36];

/// When each shot ends, in seconds; the last one doesn't.
static ENDS: [f32; 7] = [4.4, 7.6, 10.4, 12.7, 15.5, 18.0, 20.4];
const PORTRAIT: usize = 0;
const DEN: usize = 1;
const UP: usize = 2;
const CALLER: usize = 3;
const CAP: usize = 4;
const NOON: usize = 5;
const SUN: usize = 6;
const LAST: usize = 7;
/// Where it goes when the song stops dead: any of those but the last.
const QUIET: usize = 8;

// --- The place ---------------------------------------------------------------------------------------------------------------------------------

pub(super) struct Podcast {
    small: bool,
    /// The sheet it's all painted on, made for the song; the den; and it as it's seen against the noon outside, with that.
    painted: Option<Sheet>,
    den: Mesh,
    noon: Mesh,
    /// The sky, painted once for a picture of this size.
    sky: Vec<u8>,
    yard: Mesh,
    cuts: Cuts,
    paced: Option<(f32, f32)>,
    /// What count it was when the song stopped.
    held: Option<f32>,
    /// When the last kicks and snares fell, and how many snares.
    kicks: [f32; 4],
    snaps: [f32; 4],
    snapped: u32,
    kicked: Option<u32>,
    snap: f32,
    was: f32,
    level: [f32; 8],
    voice: f32,
    /// When his cap went.
    gone: Option<f32>,
    hair: Sprung,
    mic: Sprung,
}

pub(super) fn new(small: bool) -> Podcast {
    let (den, yard) = (den(small), hillside(small));
    Podcast { noon: against(&den).into_iter().chain(yard.iter().copied()).collect(), den, yard, ..empty(small) }
}

/// It, with nothing built.
fn empty(small: bool) -> Podcast {
    Podcast {
        small,
        painted: None,
        den: Mesh::new(),
        noon: Mesh::new(),
        sky: Vec::new(),
        yard: Mesh::new(),
        cuts: Cuts::new(&ENDS),
        paced: None,
        held: None,
        kicks: [-9.0; 4],
        snaps: [-9.0; 4],
        snapped: 0,
        kicked: None,
        snap: 1.0,
        was: 0.0,
        level: [0.0; 8],
        voice: 0.0,
        gone: None,
        hair: Sprung::default(),
        mic: Sprung::default(),
    }
}

impl Place for Podcast {
    fn begin(&mut self, _: u32) {
        let (den, noon, yard) = (std::mem::take(&mut self.den), std::mem::take(&mut self.noon), std::mem::take(&mut self.yard));
        *self = Podcast { den, noon, yard, ..empty(self.small) };
    }

    fn draw(&mut self, s: &mut Stage, camera: &mut Camera, go: &Go) -> f32 {
        if self.painted.is_none() {
            self.painted = Some(paint(go, self.small));
        }
        self.felt(go);
        let now = self.now(go);
        match now.shot {
            PORTRAIT => self.portrait(s, camera, &now),
            DEN => self.whole(s, camera, &now),
            UP => self.head_back(s, camera, &now),
            CALLER => self.caller(s, camera, &now),
            CAP => self.blown(s, camera, &now),
            NOON => self.noon(s, camera, &now),
            SUN => self.in_the_sun(s, camera, &now),
            QUIET => self.quiet(s, camera, &now),
            _ => self.last(s, camera, &now),
        }
        if now.shot == NOON { smooth(span(now.into, 0.3, 0.6)) } else { 0.0 }
    }
}

/// The lamps in the den: one on him, warm, from in front and above; one behind him that's the bulbs'; the curtain's own; the guest's; hers.
fn lamps(now: &Now) -> Vec<pms_draw::solid::Spot> {
    let bright = now.level.iter().sum::<f32>() / 8.0;
    vec![
        lamp([-1.35, 2.05, -2.05], add(HIS, [0.0, 0.62, 0.0]), [255, 234, 204], 0.64, 34.0, 9.0),
        lamp([0.55, 2.25, -0.35], [0.4, 0.95, BACK], [150, 170, 255], 0.68 + 0.32 * now.thump(), 60.0, 5.0),
        lamp([0.95, 1.75, 0.92], add(HIS, [0.0, 0.7, 0.0]), [255, 158, 78], 0.55 + 0.75 * bright, 52.0, 5.0),
        lamp([1.0, 2.2, -1.7], [1.30, 0.7, 0.35], [255, 214, 160], 0.75, 30.0, 6.0),
        lamp([-1.05, 1.60, 0.86], add(HIS, [0.0, 0.7, 0.0]), [110, 160, 255], 0.85, 50.0, 5.0),
        lamp([-0.75, 2.25, -0.25], SIGN.0, [255, 210, 150], 0.50, 24.0, 5.0),
        lamp([-1.48, 1.55, BACK + 0.30], [-1.48, 0.6, BACK + 0.62], [170, 255, 226], 1.5, 80.0, 3.0),
    ]
}

/// The light there is anyway, by night: blue from the curtain, brown from the floor.
const INDOORS: [[f32; 3]; 6] = [[0.17, 0.13, 0.16], [0.11, 0.14, 0.22], [0.15, 0.14, 0.18], [0.13, 0.09, 0.08], [0.09, 0.12, 0.26], [0.20, 0.17, 0.17]];

impl Podcast {
    /// What's been heard: when the kicks and the snares fell, how loud each band is, and which shot it is by now.
    fn felt(&mut self, go: &Go) {
        let (cue, at) = (go.cue, go.at);
        if at < self.cuts.began - 0.5 || at < self.was - 0.5 {
            // Back to an earlier part of it.
            self.cuts = Cuts { long: self.cuts.long, ..Cuts::new(&ENDS) };
            (self.kicks, self.snaps, self.held, self.gone, self.paced) = ([-9.0; 4], [-9.0; 4], None, None, None);
        }
        while self.cuts.shot < ENDS.len() && at > ENDS[self.cuts.shot] + 2.0 {
            // And on past the end of this one.
            self.cuts.shot += 1;
            self.cuts.began = ENDS[self.cuts.shot - 1];
        }
        let every = if self.cuts.long > 0.62 { 1 } else if self.cuts.long < 0.36 { 4 } else { 2 };
        if self.cuts.goes(cue.beat, at, every) {
            (self.held, self.gone) = (None, None);
            (self.hair.at, self.mic.at) = (None, None);
        }
        if self.kicked != Some(cue.kicks) {
            if self.kicked.is_some() {
                self.kicks = [at, self.kicks[0], self.kicks[1], self.kicks[2]];
                // It shakes the desk, and what's fixed to it.
                self.mic.v = add(self.mic.v, [0.10, -0.42, 0.0]);
            } else {
                // As good as a kick, for what it's to begin from.
                self.kicks[0] = at;
            }
            self.kicked = Some(cue.kicks);
        }
        if cue.snap > self.snap + 0.3 && at - self.snaps[0] > 0.30 {
            self.snaps = [at, self.snaps[0], self.snaps[1], self.snaps[2]];
            self.snapped = self.snapped.wrapping_add(1);
        }
        self.snap = cue.snap;
        let gone = (at - self.was).clamp(0.0, 0.5);
        let each = cue.bands.len() / 8;
        for (i, l) in self.level.iter_mut().enumerate() {
            let b = cue.bands.iter().skip(i * each).take(each).copied().fold(0.0f32, f32::max);
            *l = b.max(*l - 2.6 * gone);
        }
        // What there is of a voice in it: its middle bands, as loud as it all is.
        let (from, to) = (cue.bands.len() / 4, cue.bands.len() * 3 / 4);
        let middle = cue.bands.iter().skip(from).take(to - from).sum::<f32>() / (to - from).max(1) as f32;
        let sung = (0.35 * cue.loud + 0.95 * middle).clamp(0.0, 1.0);
        self.voice += (sung - self.voice) * (1.0 - (-gone * 14.0).exp());
        self.was = at;
    }

    fn now<'a>(&mut self, go: &'a Go<'a>) -> Now<'a> {
        let into = (go.at - self.cuts.began).max(0.0);
        let long = go.beat.clamp(0.2, 2.0);
        // Counted as the shot's first picture had it, unless it's really another tempo.
        let same = |per: f32| [0.5, 1.0, 2.0].iter().any(|k| (long * k / per - 1.0).abs() < 0.03);
        let per = match self.paced {
            Some((began, per)) if began == self.cuts.began && same(per) => per,
            _ => if long < 0.36 { long * 2.0 } else if long > 0.95 { long / 2.0 } else { long },
        };
        self.paced = Some((self.cuts.began, per));
        let still = go.stopped.filter(|_| self.cuts.shot < LAST);
        self.held = match (still, self.held) {
            (Some(_), None) => Some(into / per),
            (Some(_), held) => held,
            (None, _) => None,
        };
        let c = self.held.unwrap_or(into / per);
        let ago = |v: f32| if (0.0..9.0).contains(&(go.at - v)) { go.at - v } else { 9.0 };
        let kick = ago(self.kicks[0]);
        let heart = 1.0 - span(kick, go.beat * 2.5, 0.8);
        let t = go.clock();
        // Words, more or less: open and shut twice a beat, more open the more there is to sing; slow vowels when there's no telling where a beat is.
        let words = lerp(0.60 + 0.40 * (t * 1.7).sin(), 0.62 + 0.38 * (c * TAU + 0.8).sin() * (c * PI * 0.5 + 0.3).sin().signum(), heart);
        let voice = (lerp(0.42, 0.10 + 1.05 * self.voice, smooth(span(self.voice, 0.04, 0.2)).max(heart)) * words).clamp(0.03, 1.0);
        // The bulbs, with no song to go by, breathe.
        let level = std::array::from_fn(|i| self.level[i].max((1.0 - heart) * (0.34 + 0.30 * (t * 0.9 - i as f32 * 0.8).sin())));
        let shot = if still.is_some() { QUIET } else { self.cuts.shot.min(LAST) };
        let into = still.unwrap_or(into);
        Now { go, shot, into, c, per, kick, snap: ago(self.snaps[0]), snaps: self.snapped, t, heart, voice: if still.is_some() { 0.0 } else { voice }, stopped: f32::from(u8::from(still.is_some())), level: if still.is_some() { [0.0; 8] } else { level } }
    }

    /// Him, dressed; and the microphone, wherever that's got to after him: where it is and how it points.
    fn him(&mut self, now: &Now, act: &Act, detail: Detail) -> (Mouse, V3, V3) {
        // What his hair's on: the back of his head, and how it's turned.
        let j = worn::joints(&act.q);
        let from = j.head.p([0.0, 0.62, 0.30]);
        let hung = self.hair.goes(from, now.go.at, 90.0, 6.5);
        let swing = into(&Xf { t: [0.0; 3], ..j.torso }, sub(hung, from));
        let most = 0.16;
        let l = live::length(swing);
        let swing = if l > most { mul(swing, most / l) } else { swing };
        let (to, way) = mouth(&act.q);
        let sunk = now.sunk();
        let to = add(to, [0.02 * wiggle(4, now.t, 0.4), -0.15 * sunk + 0.008 * wiggle(5, now.t, 0.5), -0.03 * sunk]);
        let mic = self.mic.goes(to, now.go.at, 130.0, 9.0);
        (act.dressed(swing, detail), mic, way)
    }

    /// What there always is on the desk and over it, but the microphone: the bulbs, the curtain, the can and the lead.
    fn about(&self, now: &Now, out: &mut Mesh, up: f32, hit: f32) {
        curtain(out, MOVES, up, now.t, now.thump() + hit * 14.0, self.small);
        bulbs(out, MOVES + 1, &now.level, now.t, 0.80 * up, self.small);
        let hop = (0.055 * (span(now.kick, 0.0, 0.26) * PI).sin().max(0.0) * now.heart).max(hit);
        can(out, MOVES + 5, [0.07, DESK.1[1], -0.52], hop, self.small);
        can(out, MOVES + 6, [-0.02, DESK.1[1], -0.57], hop * 0.6, self.small);
    }

    /// Everything that's indoors, filmed.
    fn film(&self, s: &mut Stage, camera: &mut Camera, now: &Now, cam: Cam, moving: Mesh, mice: Vec<Mouse>) {
        s.ground([12, 10, 18]);
        // What a bulb can be behind: his head, his ears, and a cap that's off it.
        let mut before: Vec<(V3, f32)> = Vec::new();
        for m in &mice {
            let head = worn::joints(&m.pose).head;
            before.extend([([0.0, 0.80, 0.0], 0.21), ([0.15, 0.985, 0.01], 0.12), ([-0.15, 0.985, 0.01], 0.12)].map(|(p, r)| (head.p(p), r * m.pose.scale)));
            before.extend(m.props.iter().filter_map(|p| match p { Prop::Worn(w) if w.id == 305 => Some((add(head.p(CROWN.0), [w.with[0], w.with[1], w.with[2]].map(|v| f32::from(v) / 100.0)), 0.21)), _ => None }));
        }
        let shot = Shot {
            cam,
            fixed: &self.den,
            moving,
            mice,
            around: INDOORS,
            sun: None,
            front: [0.10, 0.085, 0.07],
            floor: None,
            shadow: None,
            lamps: lamps(now),
            beams: 0,
            haze: 0.0,
            fog: None,
            screens: [self.painted.as_ref(), None],
            dots: Vec::new(),
        };
        camera.film(s, &shot);
        if !self.small {
            self.shine(s, &cam, now, 0.0, &before);
            s.corners(0.34);
        }
    }

    /// What shines: the bulbs.
    fn shine(&self, s: &mut Stage, cam: &Cam, now: &Now, up: f32, before: &[(V3, f32)]) {
        let before: Vec<((f32, f32), f32)> = before.iter().filter_map(|(p, r)| onto(cam, s, *p).map(|(p, m)| (p, r * m))).collect();
        for i in 0..BULBS {
            let k = lit_by(i, &now.level);
            if let Some((p, m)) = onto(cam, s, add(bulb(i, now.t, 0.80 * up), [0.0, -0.016, 0.0])) {
                let seen = before.iter().map(|(q, r)| span((p.0 - q.0).hypot(p.1 - q.1) / r.max(1.0), 0.85, 0.35)).fold(1.0f32, f32::min);
                s.glow.spot(p, m * 0.115, light([255, 168, 74], 0.62 * k * k * seen));
            }
        }
        s.develop();
    }

    /// Him, at his desk, as he always is: his sign behind him with the song's name in it, and he's singing it.
    fn portrait(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let mut act = Act::singing(now, HIS, 0.0);
        let at = now.c.rem_euclid(8.0);
        act.back(during(at, 4.0, 7.4, 0.55) * lerp(0.5, 1.0, now.heart));
        // One paw on his headphones to hear himself; the other's for whoever's there.
        let hear = during(at, 0.2, 4.2, 0.5);
        let points = self.points(now) * f32::from(u8::from(now.snaps % 2 == 1));
        act.paws(ON_IT.toward(HEADPHONE, hear), ON_IT.toward(AT_US, points));
        let k = smooth(now.into / 5.0);
        let (mouse, mic, way) = self.him(now, &act, Detail::Face);
        let mut moving = Mesh::new();
        self.about(now, &mut moving, 0.0, 0.0);
        laptop(&mut moving, MOVES + 20, PI + 0.25, LAPTOP, |_, _| {});
        microphone(&mut moving, MOVES + 10, FOOT, mic, way, self.small);
        let cam = if self.small { looks([-0.12, 0.80, -2.3], [-0.12, 0.72, 0.0], 24.0) } else { looks([lerp(-0.34, -0.26, k), 0.80, lerp(-2.72, -2.40, k)], [lerp(-0.27, -0.22, k), lerp(0.60, 0.64, k), 0.10], 26.0) };
        self.film(s, camera, now, cam, moving, vec![mouse]);
    }

    /// How much he's pointing: at once as a snare falls, held, and down.
    fn points(&self, now: &Now) -> f32 {
        smooth(span(now.snap, 0.0, 0.08)) * (1.0 - smooth(span(now.snap, 0.34, 0.22)))
    }
}

impl Podcast {
    /// The whole den: he's pointing at everybody in it, one a snare.
    fn whole(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let mut act = Act::singing(now, HIS, 0.0);
        let k = self.points(now);
        let (l, r) = match now.snaps % 3 {
            0 => (ON_IT.toward(TO_GUEST, k), ON_IT),
            1 => (ON_IT, ON_IT.toward(TO_HER, k)),
            _ => (ON_IT, ON_IT.toward(AT_US, k)),
        };
        act.paws(l, r);
        act.q.yaw = lerp(act.q.yaw, [-0.75, 0.72, 0.0][(now.snaps % 3) as usize], k);
        act.q.twist += [-0.20, 0.20, 0.0][(now.snaps % 3) as usize] * k;
        let (mouse, mic, way) = self.him(now, &act, Detail::Hero);
        let mut moving = Mesh::new();
        self.about(now, &mut moving, 0.0, 0.0);
        self.never_used(now, &mut moving, 0.0);
        laptop(&mut moving, MOVES + 20, PI + 0.25, LAPTOP, |_, _| {});
        microphone(&mut moving, MOVES + 10, FOOT, mic, way, self.small);
        let dot = her(now, &mut moving, Detail::Face, false);
        let slide = smooth(now.into / 4.0);
        let cam = if self.small { looks([0.30, 1.05, -3.3], [0.22, 0.66, 0.2], 40.0) } else { looks([lerp(0.34, 0.12, slide), 0.98, lerp(-3.50, -3.32, slide)], [lerp(0.14, 0.13, slide), 0.72, 0.2], 39.0) };
        self.film(s, camera, now, cam, moving, vec![mouse, guest(now, 0.0, 0.10 * (now.t * 0.4).sin(), Detail::Face), dot]);
        self.web(s, &cam, now, 0.0, 0.0);
    }

    /// His guest's microphone, on its stand, just where it was put; and who lives on it now, and how far down that's let itself (metres).
    fn never_used(&self, now: &Now, out: &mut Mesh, down: f32) {
        let id = MOVES + 40;
        let n = if self.small { 6 } else { 12 };
        let ([foot, top, hold, body, tip], way) = unused();
        lathe(out, id, foot, [0.0, 1.0, 0.0], &[(0.15, 0.0), (0.15, 0.012), (0.03, 0.03), (0.012, 0.05), (0.012, 0.94), (0.020, 0.945), (0.020, 0.985), (0.0, 0.99)], n, |r, _| color(if r > 4 { [120, 124, 136] } else { [58, 60, 70] }));
        tube(out, id, &[(top, 0.009), (hold, 0.009)], if self.small { 4 } else { 7 }, |_| color([88, 92, 104]));
        lathe(out, id + 1, body, way, &[(0.0, 0.0), (0.030, 0.003), (0.038, 0.02), (0.040, 0.14), (0.044, 0.144), (0.044, 0.158), (0.042, 0.16)], n, |r, _| color(if r == 4 { [206, 172, 96] } else { [46, 46, 54] }));
        lathe(out, id + 2, body, way, &[(0.042, 0.16), (0.050, 0.178), (0.052, 0.205), (0.040, 0.232), (0.020, 0.242), (0.0, 0.243)], n, |r, i| color(shade([40, 40, 46], 0.92 + 0.2 * chance(r as u32, i as u32 + 60))));
        if self.small {
            return;
        }
        let at = spider(now, tip, down)[1];
        out.extend(owned(blob(at, [0.013, 0.012, 0.012], 8, [24, 22, 28]), id + 4));
        out.extend(owned(blob(add(at, [0.0, -0.013, -0.004]), [0.007, 0.007, 0.007], 6, [40, 36, 44]), id + 4));
        for i in 0..8 {
            let side = if i < 4 { 1.0 } else { -1.0 };
            let k = (i % 4) as f32 / 3.0 - 0.5;
            let knee = add(at, [side * 0.021, 0.013 + 0.004 * (now.t * 7.0 + i as f32).sin(), k * 0.03]);
            tube(out, id + 4, &[(at, 0.0022), (knee, 0.0020), (add(at, [side * 0.030, -0.014 + 0.012 * k, k * 0.05]), 0.0014)], 3, |_| color([24, 22, 28]));
        }
        for x in [-0.003f32, 0.003] {
            out.extend(owned(blob(add(at, [x, -0.015, -0.0105]), [0.0022, 0.0022, 0.0015], 4, [250, 250, 250]), id + 5).map(|f| Face { mat: f.mat.unlit(), ..f }));
        }
    }

    /// Its web, from the stand to the microphone, and the thread it's down on: silk, over what's filmed. `shakes`, as somebody near it breathes.
    fn web(&self, s: &mut Stage, cam: &Cam, now: &Now, down: f32, shakes: f32) {
        if self.small {
            return;
        }
        let ([foot, top, hold, _, tip], _) = unused();
        let corner = add(top, [0.0, -0.03, 0.0]);
        let spoke = |i: usize, k: f32| -> V3 {
            let a = i as f32 / 5.0;
            let to = lerp3(add(foot, [0.0, 0.55, 0.0]), add(hold, [0.02, -0.040, 0.0]), a);
            let trembles = [0.0, 0.006 * shakes * (now.t * 40.0 + (k + a) * 9.0).sin(), 0.004 * shakes * (now.t * 33.0 + (k + a) * 5.0).cos()];
            add(add(corner, mul(sub(to, corner), k * (1.0 - 0.30 * (a * PI).sin()))), trembles)
        };
        let mut runs: Vec<Vec<V3>> = (0..=5).map(|i| vec![corner, spoke(i, 1.0)]).collect();
        for r in 1..=5 {
            let k = r as f32 / 5.4;
            for i in 0..5 {
                let mid = lerp3(spoke(i, k), spoke(i + 1, k), 0.5);
                runs.push(vec![spoke(i, k), lerp3(mid, corner, 0.09), spoke(i + 1, k)]);
            }
        }
        runs.push(spider(now, tip, down).to_vec());
        let mut all = Path::default();
        for run in runs {
            let run: Vec<(f32, f32)> = run.iter().filter_map(|p| onto(cam, s, *p)).map(|(p, _)| p).collect();
            if run.len() > 1 {
                all = all.and(Path::ribbon(&run, |_| 1.0));
            }
        }
        s.fill(&all, &Map::ID, faint([226, 232, 246], 0.72));
    }

    /// From down on the desk: his head goes back, and the microphone's to come up after it.
    fn head_back(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let mut act = Act::singing(now, HIS, 0.0);
        let k = during(now.c.rem_euclid(8.0), 0.8, 7.0, 0.5);
        act.back(k);
        // He goes up with it, on his toes; and shakes at the top of it.
        act.q.squash += 0.07 * k;
        act.q.hop += 0.05 * k;
        act.q.tilt += 0.10 * k * (now.c * PI).sin();
        act.q.yaw += 0.16 * k * (now.c * PI / 2.0).sin();
        if k > 0.5 {
            act.q.jaw = (act.q.jaw * 0.6 + 0.40 + 0.06 * (now.t * 34.0).sin()).min(1.0);
        }
        act.cap = Some(([0.0; 3], 0.0));
        act.paws(ON_IT.toward(FLUNG, k), ON_IT.toward(FLUNG, k));
        let (mouse, mic, way) = self.him(now, &act, Detail::Face);
        let mut moving = Mesh::new();
        self.about(now, &mut moving, 0.0, 0.0);
        laptop(&mut moving, MOVES + 20, PI + 0.25, LAPTOP, |_, _| {});
        microphone(&mut moving, MOVES + 10, FOOT, mic, way, self.small);
        let round = smooth(now.into / 3.2);
        let cam = looks([lerp(-0.62, -0.30, round), 0.46, -1.62], [lerp(0.02, 0.04, round), lerp(0.80, 0.88, round), 0.10], if self.small { 36.0 } else { 38.0 });
        self.film(s, camera, now, cam, moving, vec![mouse]);
    }

    /// The laptop's turned round for us to see who's on it: he's called in, on the worst line there is, and he's singing too, some way behind.
    fn caller(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let at = [-0.50, DESK.1[1], -0.36];
        let mut act = Act::singing(now, [-0.02, 0.0, 0.02], 0.0);
        // Leaning in by it, cheek to cheek, near enough.
        act.q.sway = 0.10 + 0.03 * (now.c * PI / 2.0).sin();
        act.q.tilt = 0.12 + 0.05 * (now.c * PI / 2.0).sin();
        act.q.bend = 0.10;
        act.q.yaw = lerp(0.42, 0.10, during(now.c, 2.2, 4.6, 0.4));
        let k = self.points(now);
        // An arm round it.
        act.paws(ON_IT.toward(AT_US, k), paw([0.60, 0.665, -0.24], [0.8, 0.6, 0.3], PALM_DOWN));
        let (mouse, mic, way) = self.him(now, &act, Detail::Face);
        let mut moving = Mesh::new();
        self.about(now, &mut moving, 0.0, 0.0);
        laptop(&mut moving, MOVES + 20, 0.10, at, |out, on| self.on_the_line(now, out, on));
        microphone(&mut moving, MOVES + 10, FOOT, mic, way, self.small);
        self.never_used(now, &mut moving, 0.0);
        let k = smooth(now.into / 3.0);
        let cam = looks([lerp(-0.42, -0.36, k), 0.66, lerp(-1.62, -1.46, k)], [lerp(-0.26, -0.27, k), lerp(0.655, 0.645, k), 0.0], 34.0);
        self.film(s, camera, now, cam, moving, vec![mouse, guest(now, 0.0, 0.30, Detail::Hero)]);
    }

    /// What's on the laptop's screen: a picture of the caller every so often, some of it late, some of it somewhere else, and at times none of it at all.
    fn on_the_line(&self, now: &Now, out: &mut Mesh, on: &dyn Fn(f32, f32, f32) -> V3) {
        let id = MOVES + 22;
        let toward = sub(on(0.0, 0.1, 1.0), on(0.0, 0.1, 0.0));
        // Six pictures a second, when it's going well; and every few seconds it isn't, and it stops where it was.
        let clock = now.t * 6.0;
        let round = clock.rem_euclid(17.0);
        let stuck = round > 11.0;
        let n = if stuck { (clock - round + 11.0) as u32 } else { clock as u32 };
        let bad = if stuck { 1.0 } else { 0.25 };
        let (w, h) = (0.178, 0.246);
        const ROWS: usize = 12;
        for r in 0..ROWS {
            let slip = if chance(n + r as u32 * 7, 31) < 0.30 * bad + 0.04 { (chance(n + r as u32, 32) - 0.5) * 0.16 * bad } else { 0.0 };
            let which = (n as usize + if chance(n * 3 + r as u32, 33) < 0.35 * bad { CALLS - 3 } else { 0 }) % CALLS;
            let [x, y, rw, rh] = on_call(which);
            let tall = rh / ROWS as u16;
            // Slid over, it's cut off at the screen's edge, and what's left behind it's the picture's own edge.
            let cut = (slip.abs() * f32::from(rw)) as u16;
            let (x0, u0, u1) = if slip >= 0.0 { (x, -w + 2.0 * w * slip, w) } else { (x + cut, -w, w + 2.0 * w * slip) };
            let (v1, v0) = (h - (h - 0.012) * r as f32 / ROWS as f32, h - (h - 0.012) * (r + 1) as f32 / ROWS as f32);
            out.push(Face { id, ..quad([on(u0, v0, 0.0015), on(u1, v0, 0.0015), on(u1, v1, 0.0015), on(u0, v1, 0.0015)], toward, color([40, 60, 70]).unlit().shows(0, [x0, y + tall * r as u16, rw - cut, tall], false)) });
        }
        // How good the line is; and while there's none, what goes round and round.
        out.push(Face { id, ..quad([on(0.112, 0.196, 0.003), on(0.168, 0.196, 0.003), on(0.168, 0.236, 0.003), on(0.112, 0.236, 0.003)], toward, color([20, 24, 34]).unlit().shows(0, ON_LINE, false)) });
        if stuck {
            for i in 0..8 {
                let a = TAU * i as f32 / 8.0;
                let k = ((now.t * 9.0).floor() - i as f32).rem_euclid(8.0) / 8.0;
                let (x, y, r) = (0.036 * a.sin(), 0.128 + 0.036 * a.cos(), 0.0078);
                let p = |b: f32| on(x + r * b.sin(), y + r * b.cos(), 0.0045);
                for j in 0..3 {
                    let b = TAU * j as f32 / 6.0;
                    let q = [p(b), p(b + TAU / 6.0), p(b + PI), p(b + PI + TAU / 6.0)];
                    out.push(Face { id: id + 1, ..quad(q, toward, color(mix([236, 240, 248], [70, 84, 104], k)).unlit()) });
                }
            }
        }
    }

    /// Straight at him, and still, in his other shirt and his cap; and then the biggest kick there is.
    fn blown(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        // It goes on the first kick after he's had time to be seen in it. With no kicks at all it goes anyway, slowly, like a balloon.
        let due = 0.8f32.max(now.per * 1.5);
        if self.gone.is_none() && now.into > due && (now.kick < 0.06 || now.into > due + 1.3) {
            self.gone = Some(now.into);
        }
        let since = self.gone.map_or(-1.0, |v| now.into - v);
        let mut act = Act::singing(now, HIS, 0.0);
        (act.loud, act.blue) = (true, true);
        act.q.yaw *= 0.4;
        let mut hit = 0.0;
        let mut off = [0.0; 3];
        let mut over = 0.0;
        if since >= 0.0 {
            let k = if now.heart > 0.3 { since } else { since * 0.35 };
            // Up off his head, over, and there it stays a moment to be looked at; and then it's away.
            let away = span(k, 0.42, 1.0);
            off = [0.05 * past(span(k, 0.0, 0.2), 1.5) + 3.0 * away, 0.02 + 0.235 * past(span(k, 0.0, 0.20), 2.2) + 5.0 * away, 0.02];
            over = -0.9 * smooth(span(k, 0.0, 0.40)) - 9.0 * away;
            // Nothing else of him's moved: not a hair. He sings on, and it's a while before he's sure something's changed.
            hit = (-since * 9.0).exp();
            act.q.squash -= 0.10 * hit;
            act.brows = lerp(act.brows, 1.0, span(since, 0.55, 0.2));
            let late = since - 1.0;
            let up = smooth(span(late, 0.0, 0.07));
            act.blown = up * (1.0 - 0.85 * smooth(span(late, 0.55, 0.7))) * (1.0 + 0.10 * (late * 26.0).sin() * (-late.max(0.0) * 3.0).exp());
            act.q.nod += 0.12 * up * (1.0 - span(late, 0.3, 0.4));
            act.q.ears = lerp(act.q.ears, -1.0, up * (1.0 - span(late, 0.5, 0.5)));
            act.q.jaw = lerp(act.q.jaw, 0.12, during(since, 0.35, 1.02, 0.15));
        }
        act.cap = Some((off, over));
        act.paws(ON_IT, ON_IT);
        let (mut mouse, mic, way) = self.him(now, &act, Detail::Face);
        if (0.0..1.0).contains(&since) {
            // It hangs exactly as it did.
            for p in &mut mouse.props {
                if let Prop::Worn(w) = p && w.id == 300 {
                    w.with = [0, 0, 0, LOOSE];
                }
            }
        }
        let mut moving = Mesh::new();
        self.about(now, &mut moving, 0.0, if since >= 0.0 { 0.17 * (span(since, 0.0, 0.42) * PI).sin().max(0.0) } else { 0.0 });
        laptop(&mut moving, MOVES + 20, PI + 0.25, LAPTOP, |_, _| {});
        microphone(&mut moving, MOVES + 10, FOOT, mic, way, self.small);
        let shake = 0.030 * hit * (since * 90.0).sin();
        let cam = looks([-0.13, 0.82 + shake, -2.26], [-0.13, 0.785 + shake, 0.10], 26.0);
        self.film(s, camera, now, cam, moving, vec![mouse]);
    }

    /// The curtain goes up, and it's noon.
    fn noon(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let up = smooth(span(now.into, 0.05, 0.85));
        // It's too bright, at first; and then it isn't.
        let bright = lerp(1.85, 1.16, smooth(span(now.into, 0.3, 1.2)));
        let gone = span(now.into, 0.25, 9.0) * 9.0;
        let step = now.t * 7.0;
        let at = [0.10 + 0.06 * (gone * 0.8).sin(), 0.0, 1.58 + 0.72 * gone];
        let mut act = Act::singing(now, at, PI);
        act.sees = 1;
        act.pick = true;
        act.q.jaw = now.voice;
        walks(&mut act.q, step);
        act.q.nod = -0.10 - 0.5 * during(now.c, 3.0, 5.5, 0.6);
        let shouldered = paw([0.42, 0.56, -0.04], [1.0, -0.6, 0.4], FIST);
        act.paws(FLUNG.toward(paw([0.34, 0.40, -0.10], [1.0, 0.0, 0.5], OPEN), 0.5 + 0.5 * step.sin()), shouldered);
        let (mouse, _, _) = self.him(now, &act, Detail::Hero);
        let cup = worn::joints(&act.q).head.p(pad(1.0));
        let mut moving = Mesh::new();
        let mut inside = Mesh::new();
        self.about(now, &mut inside, up, 0.0);
        laptop(&mut inside, MOVES + 20, PI + 0.25, LAPTOP, |_, _| {});
        // It's looking the other way, where he was.
        microphone(&mut inside, MOVES + 10, FOOT, [0.50, 0.60 - 0.09 * smooth(now.into / 2.0), -0.36], [-0.5, -0.8, -0.2], self.small);
        self.never_used(now, &mut inside, 0.0);
        moving.extend(against(&inside).into_iter().zip(&inside).map(|(f, was)| if was.mat.lit { f } else { *was }));
        let walt = guest(now, 0.0, -0.5, Detail::Hero);
        moving.extend(against(&built(&walt, if self.small { Level::Low } else { Level::Hero }, true)).into_iter().map(|f| Face { id: MOVES + 70, ..f }));
        lead(&mut moving, MOVES + 71, cup, [0.05, DESK.1[1] + 0.02, -0.30], at, 0.017, self.small);
        let k = smooth(now.into / 3.0);
        let cam = looks([lerp(0.26, 0.20, k), 0.86, lerp(-2.30, -1.95, k)], [lerp(0.28, 0.22, k), lerp(0.92, 0.95, k), 2.0], 34.0);
        self.sky(s);
        let mut mice = vec![mouse];
        diggers(&mut mice, now, self.small, false);
        self.outside(s, camera, cam, moving, mice, bright, true);
        if !self.small {
            self.shine(s, &cam, now, up, &[]);
        }
    }

    /// Out in it, from the den's door: he's never been so sure of anything, and the microphone's found him.
    fn in_the_sun(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let at = [0.10, 0.0, 3.30];
        let mut act = Act::singing(now, at, 0.10);
        (act.sees, act.pick) = (1, true);
        let comes = now.per * 2.0;
        let k = during(now.c.rem_euclid(8.0), 2.6, 7.6, 0.5);
        act.back(k * 0.9);
        act.paws(HEART.toward(FLUNG, k), paw([0.38, 0.46, -0.10], [1.0, -0.6, 0.5], FIST));
        let (mouse, mic, way) = self.him(now, &act, Detail::Face);
        let cup = worn::joints(&act.q).head.p(pad(1.0));
        let mut moving = Mesh::new();
        // It comes over our heads, elbow after elbow of it, and stops at his mouth, all but.
        let k = past(span(now.into, comes - 0.45, 0.5), 1.4);
        let tip = lerp3([1.7, 2.6, 0.4], mic, k);
        reaching(&mut moving, MOVES + 10, tip, way, self.small);
        lead(&mut moving, MOVES + 71, cup, [0.62, 0.05, 1.3], at, 0.0, self.small);
        let slow = smooth(now.into / 3.2);
        let cam = if self.small { looks([0.10, 0.62, 1.10], [0.10, 0.74, 3.3], 34.0) } else { looks([lerp(-0.30, -0.12, slow), 0.44, 1.18], [0.10, lerp(0.76, 0.80, slow), 3.3], 34.0) };
        self.sky(s);
        let mut mice = vec![mouse];
        diggers(&mut mice, now, self.small, true);
        self.outside(s, camera, cam, moving, mice, 1.10, false);
    }

    /// The sky, on the stage.
    fn sky(&mut self, s: &mut Stage) {
        if self.sky.len() != s.pixels().len() {
            noon_sky(s);
            self.sky = s.pixels().to_vec();
        }
        s.pixels_mut().copy_from_slice(&self.sky);
    }

    /// Everything that's outdoors, filmed; from inside the den, that's round the edges of it.
    #[allow(clippy::too_many_arguments)]
    fn outside(&self, s: &mut Stage, camera: &mut Camera, cam: Cam, moving: Mesh, mice: Vec<Mouse>, bright: f32, from_in: bool) {
        let k = |c: [f32; 3]| c.map(|v| v * bright);
        let shot = Shot {
            cam,
            fixed: if from_in { &self.noon } else { &self.yard },
            moving,
            mice,
            around: [k([0.42, 0.40, 0.38]), k([0.30, 0.34, 0.44]), k([0.44, 0.50, 0.62]), k([0.34, 0.27, 0.18]), k([0.30, 0.36, 0.46]), k([0.36, 0.33, 0.30])],
            sun: Some((live::unit(NOON_SUN), 0.86 * bright)),
            front: if from_in { [0.0; 3] } else { [0.14, 0.12, 0.10] },
            floor: None,
            shadow: if from_in { Some(([84, 72, 62], &|p| ground(p[2]))) } else { None },
            lamps: Vec::new(),
            beams: 0,
            haze: 0.0,
            fog: None,
            screens: [self.painted.as_ref(), None],
            dots: Vec::new(),
        };
        camera.film(s, &shot);
    }

    /// The song's stopped, and he can't bear it: he gives it to his guest. Everybody waits. His guest draws breath; and that's all. It's the best
    /// answer he's ever had.
    fn quiet(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let t = now.into;
        let turns = smooth(span(t, 0.75, 0.35));
        let gives = smooth(span(t, 1.15, 0.30)) * (1.0 - smooth(span(t, 4.7, 0.35)));
        let breath = smooth(span(t, 2.3, 1.0)) * (1.0 - smooth(span(t, 3.75, 0.30)));
        let moved = smooth(span(t, 4.75, 0.45));
        let mut act = Act::singing(now, HIS, 0.0);
        act.q.jaw = 0.10 * (1.0 - span(t, 0.0, 0.3)) + 0.16 * gives * (1.0 - moved);
        act.q.yaw = lerp(0.0, -0.95, turns);
        act.q.twist = lerp(0.0, -0.30, turns);
        act.q.sway = -0.16 * gives * (1.0 + 0.4 * breath);
        act.q.bend = 0.06 + 0.10 * gives + 0.05 * breath;
        // Then: a hand to his heart, and slowly up and down with his head, for as long as it takes.
        act.q.nod = lerp(-0.02 - 0.05 * gives, 0.10 + 0.13 * (t * 2.6).sin(), moved);
        act.q.tilt = lerp(0.12 * gives, -0.16, moved);
        act.q.ears = lerp(0.8, -0.5, moved);
        act.brows = lerp(0.5 + 0.5 * gives, 1.0, moved);
        let offers = paw([0.50, 0.52, -0.30], [0.4, -1.0, 0.2], OPEN);
        act.paws(ON_IT.toward(offers, gives), ON_IT.toward(HEART, moved));
        let (mouse, mic, way) = self.him(now, &act, Detail::Face);
        let mut moving = Mesh::new();
        self.about(now, &mut moving, 0.0, 0.0);
        laptop(&mut moving, MOVES + 20, PI + 0.25, LAPTOP, |_, _| {});
        microphone(&mut moving, MOVES + 10, FOOT, mic, way, self.small);
        let down = 0.16 * smooth(span(t, 1.7, 1.6)) * (1.0 - smooth(span(t, 3.9, 0.5)));
        self.never_used(now, &mut moving, down);
        let mut walt = guest(now, breath, 0.34 * smooth(span(t, 1.5, 0.6)), Detail::Face);
        // One blink, when it's all over.
        walt.pose.blink = 1.0 - (span(t, 4.15, 0.30) * 2.0 - 1.0).abs();
        let slow = smooth(t / 6.0);
        let cam = looks([lerp(0.42, 0.52, slow), 0.86, lerp(-2.50, -2.25, slow)], [lerp(0.60, 0.68, slow), 0.74, 0.2], if self.small { 38.0 } else { 36.5 });
        self.film(s, camera, now, cam, moving, vec![mouse, walt]);
        self.web(s, &cam, now, down, breath);
    }

    /// The first picture again, nearer. His glasses go up for the first time, and he's got the kindest eyes there are. When it may be said, it is; when
    /// it mayn't, he thinks better of it and goes on singing.
    fn last(&mut self, s: &mut Stage, camera: &mut Camera, now: &Now) {
        let t = now.into;
        let over = now.go.over;
        let mut act = Act::singing(now, HIS, 0.0);
        let calm = smooth(span(t, 0.10, 0.35)) * if over { 1.0 } else { 1.0 - smooth(span(t, 2.45, 0.35)) };
        let up = smooth(span(t, 0.40, 0.26)) * if over { 1.0 } else { 1.0 - smooth(span(t, 2.25, 0.16)) };
        let smile = if over { smooth(span(t, 0.80, 0.5)) } else { 0.0 };
        let q = &mut act.q;
        q.jaw = lerp(q.jaw, 0.0, calm);
        q.nod = lerp(q.nod, 0.05, calm);
        q.tilt = lerp(q.tilt, 0.10, calm);
        q.yaw = lerp(q.yaw, 0.0, calm);
        q.sway = lerp(q.sway, 0.0, calm);
        q.ears = lerp(q.ears, 0.35, calm);
        q.bend = lerp(q.bend, 0.03, calm);
        act.brows = lerp(act.brows, 0.6, calm);
        if !over {
            // The breath he'd say it with; held; and let go, looking at the floor.
            let breath = smooth(span(t, 1.15, 0.45)) * (1.0 - smooth(span(t, 1.95, 0.25)));
            act.q.jaw += 0.34 * breath;
            act.q.nod -= 0.12 * breath;
            act.q.squash += 0.045 * breath;
            act.brows += 0.4 * breath;
            let thinks = during(t, 1.95, 2.45, 0.16);
            act.q.yaw += 0.16 * thinks;
            act.q.nod += 0.12 * thinks;
            act.back(smooth(span(t, 2.6, 0.35)) * 0.55);
        }
        act.up = up;
        act.smile = smile;
        act.lids = 0.35 * up;
        // His paw takes them up; and down.
        let near = |k: f32| paw([0.17, lerp(0.86, 1.0, k), lerp(-0.27, -0.21, k)], [1.0, -0.3, 0.0], OPEN);
        let hand = during(t, 0.15, 0.88, 0.22) + if over { 0.0 } else { during(t, 2.0, 2.65, 0.2) };
        act.paws(ON_IT, ON_IT.toward(near(up), hand.min(1.0)));
        let (mouse, mic, way) = self.him(now, &act, Detail::Face);
        let mut moving = Mesh::new();
        self.about(now, &mut moving, 0.0, 0.0);
        laptop(&mut moving, MOVES + 20, PI + 0.25, LAPTOP, |_, _| {});
        // It's out of his way: it's his face we're to see.
        microphone(&mut moving, MOVES + 10, FOOT, add(mic, mul([0.20, -0.16, 0.0], calm)), way, self.small);
        let k = smooth(span(t, 0.0, 1.1));
        let cam = looks([-0.13, lerp(0.80, 0.74, k), lerp(-2.05, -1.46, k)], [-0.13, lerp(0.74, 0.745, k), 0.10], if self.small { 26.0 } else { 25.0 });
        self.film(s, camera, now, cam, moving, vec![mouse]);
        // One beat after he's got it all the way there.
        if over && !self.small && t > 1.30 + now.per.min(0.7) {
            let text = t::ITS_OVER.t();
            let w = word(cast_for(text, &LOUD), text, 0.02);
            let (x, y, cap) = (s.middle().0, 398.0, 50.0);
            for i in 0..12 {
                let (dy, dx) = (TAU * i as f32 / 12.0).sin_cos();
                s.say(&w, (x + 3.6 * dx, y + 3.6 * dy), cap, Set::Middle, INK);
            }
            s.say(&w, (x, y), cap, Set::Middle, [252, 251, 246]);
        }
    }
}

/// The guest's microphone: its stand's foot and top, where it's held, its back end and the end that's to be talked into; and the way it points.
fn unused() -> ([V3; 5], V3) {
    let (foot, tip) = ([0.70, 0.0, -0.46], [1.03, 0.80, -0.36]);
    let way = live::unit([0.80, 0.12, 0.56]);
    ([foot, add(foot, [0.0, 0.965, 0.0]), sub(tip, mul(way, 0.15)), sub(tip, mul(way, 0.24)), tip], way)
}

/// Where the thread's fixed, under the microphone, and where whoever's on it is.
fn spider(now: &Now, tip: V3, down: f32) -> [V3; 2] {
    let from = add(tip, [-0.04, -0.055, -0.01]);
    [from, add(from, [0.012 * (now.t * 1.9).sin() * down * 6.0, -0.012 - down, 0.0])]
}

/// His legs, walking.
fn walks(q: &mut Squeak, a: f32) {
    let leg = |a: f32| Leg { swing: 0.55 * a.sin(), splay: 0.06, knee: 0.35 + 0.35 * (a + 0.9).cos().max(0.0), tap: 0.0 };
    q.legs = [leg(a), leg(a + PI)];
    (q.sway, q.twist, q.list) = (0.05 * a.sin(), 0.14 * a.cos(), 0.03 * a.sin());
    q.hop = 0.018 * (a * 2.0).cos().abs();
    q.tail = 0.6 * a.sin();
}

/// His headphones' lead, all the way back: from the pad to the ground behind him, over it, and up to the desk; the most of it curled.
fn lead(out: &mut Mesh, id: u16, cup: V3, desk: V3, at: V3, curled: f32, small: bool) {
    let down = [cup[0] + 0.06, 0.02, lerp(at[2], desk[2], 0.16)];
    let door = [0.24, 0.02, lerp(at[2], desk[2], 0.55)];
    let points = [cup, add(cup, [0.05, -0.16, 0.0]), lerp3(cup, down, 0.62), down, lerp3(down, door, 0.5), door, [0.12, 0.02, desk[2] + 0.42], desk];
    let through = |k: f32| -> V3 {
        let u = k.clamp(0.0, 0.9999) * (points.len() - 1) as f32;
        let i = u as usize;
        let (p, a, b, q) = (points[i.saturating_sub(1)], points[i], points[(i + 1).min(points.len() - 1)], points[(i + 2).min(points.len() - 1)]);
        let u = u - i as f32;
        std::array::from_fn(|j| 0.5 * (2.0 * a[j] + (b[j] - p[j]) * u + (2.0 * p[j] - 5.0 * a[j] + 4.0 * b[j] - q[j]) * u * u + (3.0 * a[j] - p[j] - 3.0 * b[j] + q[j]) * u * u * u))
    };
    let n = if small { 24 } else if curled > 0.0 { 330 } else { 48 };
    let run: Vec<(V3, f32)> = (0..=n).map(|i| {
        let k = i as f32 / n as f32;
        let p = through(k);
        let curl = if small { 0.0 } else { curled * during(k, 0.10, 0.96, 0.08) };
        let (s, c) = (k * TAU * 40.0).sin_cos();
        ([p[0] + curl * c, (p[1] + curl * s).max(0.012), p[2]], if small { 0.014 } else { 0.0085 })
    }).collect();
    tube(out, id, &run, 4, |_| color([34, 32, 40]));
}

/// The microphone, a long way from its desk: elbow after elbow of its arm, from over our heads.
fn reaching(out: &mut Mesh, id: u16, tip: V3, way: V3, small: bool) {
    let from = [2.2, 1.2, -1.6];
    let neck = add(sub(tip, mul(live::unit(way), 0.14)), [0.0, -0.105, 0.0]);
    let elbows = 5;
    let at = |i: usize| -> V3 {
        let k = i as f32 / elbows as f32;
        let high = if i % 2 == 1 { 0.42 } else { -0.02 };
        add(lerp3(from, neck, k), [0.10 * (i % 2) as f32, 0.55 * (k * PI).sin() + high * (1.0 - 0.35 * k), 0.0])
    };
    for i in 0..elbows - 1 {
        sprung(out, id, at(i), at(i + 1), small);
        lathe(out, id + 1, add(at(i + 1), [0.0, 0.0, -0.030]), [0.0, 0.0, 1.0], &[(0.0, 0.0), (0.022, 0.001), (0.026, 0.006), (0.026, 0.054), (0.022, 0.059), (0.0, 0.060)], if small { 6 } else { 12 }, |r, _| color(if r == 0 || r == 4 { [196, 60, 50] } else { [70, 72, 82] }));
    }
    microphone(out, id, at(elbows - 1), tip, way, small);
}

/// Whoever's on the hill with a pick: down on the beat, all of them. `near` leaves out those that'd be before him.
fn diggers(mice: &mut Vec<Mouse>, now: &Now, small: bool, near: bool) {
    use super::moves::Dancer;
    let b = now.go.beats();
    let mut one = |n: u32, at: V3, facing: f32, detail: Detail| {
        let mut who = Dancer::new(n, at, facing);
        who.props = vec![Prop::HardHat, Prop::Pickaxe];
        who.late = 0.05 * chance(n, 14);
        let slow = if now.heart > 0.2 { b } else { now.t * 0.45 };
        mice.push(who.moved(Move::Dig, slow, now.t, detail));
    };
    if !near {
        for (i, (x, z)) in [(-1.55f32, 5.0f32), (3.1, 4.6), (-2.6, 6.7), (4.6, 6.3)].into_iter().enumerate() {
            one(i as u32 + 1, [x, 0.0, z], PI + if x < 0.5 { -0.9 } else { 0.9 }, Detail::Hero);
        }
    }
    for j in 0..BENCHES {
        let n = if small { 5 } else { 5 + j / 2 };
        for i in 0..n {
            let who = (j * 20 + i) as u32 + 10;
            let x = lerp(-5.4 - 1.3 * j as f32, 8.2 + 1.5 * j as f32, (i as f32 + 0.5 + 0.5 * (chance(who, 4) - 0.5)) / n as f32);
            let z = BENCH.0 + BENCH.1 * j as f32 - 0.95;
            if j == 0 && ((x - 2.7).abs() < 1.2 || (near && x.abs() < 1.6)) {
                continue;
            }
            one(who, [x, ground(z), z], PI + if chance(who, 6) < 0.5 { 0.85 } else { -0.85 }, if j < 2 && !near { Detail::Front } else { Detail::Crowd });
        }
    }
}

// --- What he does ------------------------------------------------------------------------------------------------------------------------------

/// Something hung on a spring: where it is, how fast it's going, what it's after, and when that was.
#[derive(Default)]
struct Sprung {
    p: V3,
    v: V3,
    to: V3,
    at: Option<f32>,
}

impl Sprung {
    /// On to `at` seconds, after `to` all the way there: `stiff` and `slow` a second. If time's jumped, it's there and still.
    fn goes(&mut self, to: V3, at: f32, stiff: f32, slow: f32) -> V3 {
        let gone = self.at.map_or(-1.0, |was| at - was);
        if !(0.0..0.5).contains(&gone) {
            *self = Sprung { p: to, v: [0.0; 3], to, at: Some(at) };
            return self.p;
        }
        let steps = (gone * 240.0).ceil() as usize;
        for i in 0..steps {
            let h = gone / steps as f32;
            let to = lerp3(self.to, to, (i + 1) as f32 / steps as f32);
            self.v = add(self.v, mul(sub(mul(sub(to, self.p), stiff), mul(self.v, slow)), h));
            self.p = add(self.p, mul(self.v, h));
        }
        (self.to, self.at) = (to, Some(at));
        self.p
    }
}

/// What a picture goes by.
struct Now<'a> {
    go: &'a Go<'a>,
    shot: usize,
    /// Seconds into the shot, and beats into it at the pace it began with; how long one of those is.
    into: f32,
    c: f32,
    per: f32,
    /// Seconds since the last kick and the last snare, and how many of those there've been.
    kick: f32,
    snap: f32,
    snaps: u32,
    /// Seconds, on a clock that doesn't stop.
    t: f32,
    /// How much of a beat there is (0, none), and how he's singing (0 to 1).
    heart: f32,
    voice: f32,
    /// 1, if the song's stopped dead.
    stopped: f32,
    level: [f32; 8],
}

impl Now<'_> {
    /// 1 as a kick falls and gone before the next.
    fn thump(&self) -> f32 {
        (-self.kick * 6.5).exp() * self.heart
    }

    /// How far down the microphone's sunk since something last shook it up.
    fn sunk(&self) -> f32 {
        // With no kicks at all to do that, it thinks of it by itself, now and then.
        let round = self.t.rem_euclid(7.0);
        let alone = smooth(span(round, 0.8, 4.4)) * (1.0 - smooth(span(round, 6.0, 0.4)));
        lerp(alone, 1.0, self.stopped) * smooth(span(self.kick, self.per * 1.3, 4.5))
    }
}

/// Him, as he is now: how he stands, and what's on him.
struct Act {
    q: Squeak,
    /// His glasses: how far up; whether they're the blue ones; what's in them.
    up: f32,
    blue: bool,
    sees: i16,
    smile: f32,
    lids: f32,
    brows: f32,
    /// His cap: how far off he's lost it, and how far over it's gone; none, if he hasn't got it on today.
    cap: Option<(V3, f32)>,
    /// The other shirt; and how far up his hair's been blown.
    loud: bool,
    blown: f32,
    pick: bool,
}

/// Where his paws go: on the desk, at whoever it is, wide, on his heart.
const ON_IT: Paw = paw([0.33, 0.45, -0.27], [1.0, -0.2, 0.2], PALM_DOWN);
const AT_US: Paw = paw([0.37, 0.70, -0.34], [0.7, -1.0, 0.1], POINT);
const TO_GUEST: Paw = paw([0.58, 0.64, -0.12], [0.0, -1.0, 0.3], POINT);
const TO_HER: Paw = paw([0.54, 0.76, 0.10], [0.0, -1.0, 0.3], POINT);
const FLUNG: Paw = paw([0.53, 0.82, -0.08], [0.2, -1.0, 0.3], OPEN);
const HEART: Paw = paw([0.03, 0.55, -0.31], DOWNISH, OPEN);

/// From 0 up to 1 and back over `[from, to]`, quickly at each end.
fn during(v: f32, from: f32, to: f32, quick: f32) -> f32 {
    smooth(span(v, from, quick)) * (1.0 - smooth(span(v, to - quick, quick)))
}

impl Act {
    /// Him, singing, with nothing else to do: it's what everything he does begins from.
    fn singing(now: &Now, at: V3, facing: f32) -> Act {
        let mut q = rest(at, facing);
        let c = now.c;
        // He's down with the kick, and over from side to side every two beats. With no beat it's all slow, and further.
        let dip = now.thump();
        let lazy = 1.0 - now.heart;
        let side = (c * PI / 2.0 + 0.4).sin();
        q.bend = 0.03 + 0.05 * dip + 0.05 * lazy * (now.t * 0.5).sin();
        q.squash = 1.0 - 0.035 * dip;
        q.sway = 0.045 * side + 0.05 * lazy * (now.t * 0.62).sin();
        q.twist = 0.07 * side;
        q.tilt = -0.07 * side + 0.10 * lazy * (now.t * 0.55 + 1.0).sin();
        q.yaw = 0.09 * (c * PI / 4.0).sin();
        q.jaw = now.voice;
        q.nod = -0.05 - 0.13 * now.voice + 0.09 * dip;
        q.ears = 0.25 - 0.5 * dip;
        // Down after the microphone, as it sinks.
        let sunk = now.sunk();
        q.nod += 0.30 * sunk;
        q.bend += 0.20 * sunk;
        paws::arms_of(&mut q, [ON_IT, ON_IT]);
        Act { q, up: 0.0, blue: false, sees: 0, smile: 0.0, lids: 0.0, brows: 0.35 + 0.5 * now.voice, cap: None, loud: false, blown: 0.0, pick: false }
    }

    /// His whole head back, `k` of the way.
    fn back(&mut self, k: f32) {
        self.q.nod = lerp(self.q.nod, -0.78, k);
        self.q.bend = lerp(self.q.bend, -0.13, k);
        self.q.jaw = lerp(self.q.jaw, self.q.jaw.max(0.62), k);
        self.q.tilt *= 1.0 - 0.5 * k;
        self.q.ears = lerp(self.q.ears, -0.6, k);
    }

    fn paws(&mut self, left: Paw, right: Paw) {
        paws::arms_of(&mut self.q, [left, right]);
    }

    /// Him, with all he has on: his hair's ends `swing` from where they'd hang.
    fn dressed(&self, swing: V3, detail: Detail) -> Mouse {
        let mill = |v: f32| (v * 1000.0).clamp(-400.0, 400.0) as i16;
        let on = self.cap.is_some_and(|(off, _)| live::length(off) < 0.01);
        let mut props = vec![
            if self.loud { loud() } else { vest() },
            hair(mill(swing[0]), mill(swing[2]), (self.blown * 100.0) as i16, if on { CAPPED } else if self.up > 0.5 { PUSHED } else { LOOSE }),
            shades((self.up * 100.0) as i16, self.sees, self.blue, (self.q.yaw * 100.0) as i16),
            phones(),
            goatee(self.q.jaw, self.smile, self.brows),
        ];
        if let Some((off, over)) = self.cap {
            props.push(cap(off.map(|v| (v * 100.0) as i16), over.to_degrees() as i16));
        }
        if self.smile > 0.0 {
            props.push(Prop::Smile);
            props.push(Prop::Cheeks((self.smile * 90.0) as u8));
        }
        if self.lids > 0.0 {
            props.push(Prop::Lids((self.lids * 100.0) as u8));
        }
        if self.pick {
            props.push(Prop::Pickaxe);
        }
        Mouse { pose: self.q, fur: HIS_FUR, detail, props }
    }
}

/// Where the end of the microphone's to be for his mouth, and the way it points.
fn mouth(q: &Squeak) -> (V3, V3) {
    let head = worn::joints(q).head;
    // Nearer his chin, when that's in the air.
    let back = span(-q.nod, 0.25, 0.5);
    let to = head.p([lerp(0.072, 0.110, back), lerp(0.650, 0.585, back), lerp(-0.420, -0.365, back)]);
    // Up at him from in front and to his left, however he's holding his head.
    let from = add(mul(head.v([0.62, -0.34, -0.60]), 0.7), [0.20, -0.26, -0.10]);
    (to, mul(live::unit(from), -1.0))
}

/// His guest, in his chair: he fills it, he looks at whoever's talking, and he's never once said anything. `breath` is how near he is to it.
fn guest(now: &Now, breath: f32, looks: f32, detail: Detail) -> Mouse {
    let who = walt([GUEST[0], -0.24, GUEST[2] - 0.02], GUEST_WAY);
    let mut m = who.moved(Move::Stand, 0.0, now.t, detail);
    let q = &mut m.pose;
    paws::arms_of(q, [paw([0.43, 0.605, -0.20], [1.0, -0.3, 0.3], PALM_DOWN), paw([0.43, 0.605, -0.20], [1.0, -0.3, 0.3], PALM_DOWN)]);
    q.bend = -0.03 - 0.05 * breath;
    q.squash = 1.0 + 0.012 * (now.t * 1.3).sin() + 0.035 * breath;
    q.jaw = 0.34 * breath;
    q.ears = -0.15 + 0.55 * breath;
    q.nod = 0.06 - 0.10 * breath;
    q.yaw = looks;
    q.tail = 0.2 * (now.t * 0.7).sin();
    m
}

/// His producer, behind her glass, with her sticks: on her desk's edge on the beat, or up in the air and stuck there.
fn her(now: &Now, out: &mut Mesh, detail: Detail, stuck: bool) -> Mouse {
    let (x, z) = ((WINDOW[0] + WINDOW[1]) / 2.0, BACK + 0.46);
    let who = producer([x, 0.34, z], -0.20);
    let mut m = who.moved(Move::Stand, 0.0, now.t, detail);
    let q = &mut m.pose;
    let hits = |late: f32| { let u = (now.c + late).rem_euclid(1.0); if stuck { 1.0 } else { (u * PI).sin().max(0.0).powf(0.7) * lerp(0.25, 1.0, now.heart) } };
    let at = |k: f32| paw([0.20, 0.52 + 0.34 * k, -0.30 + 0.06 * k], [1.0, -0.8, 0.2], FIST);
    paws::arms_of(q, [at(hits(0.5)), at(hits(0.0))]);
    q.nod = if stuck { -0.12 } else { 0.10 * now.thump() - 0.05 };
    q.hop = 0.0;
    q.ears = if stuck { 0.9 } else { 0.3 - 0.5 * now.thump() };
    q.jaw = if stuck { 0.16 } else { 0.0 };
    let j = worn::joints(q);
    for (hand, side) in j.hands.iter().zip([1.0f32, -1.0]) {
        let d = j.torso.v([-0.35 * side, 0.55 + if stuck { 0.6 } else { 0.0 }, -0.80]);
        tube(out, MOVES + 60, &[(sub(hand.t, mul(d, 0.05)), 0.0075), (add(hand.t, mul(d, 0.24)), 0.0060), (add(hand.t, mul(d, 0.26)), 0.0100), (add(hand.t, mul(d, 0.275)), 0.0)], 6, |_| color([236, 200, 142]));
    }
    m.props.push(Prop::Headphones);
    m
}

// --- Him -------------------------------------------------------------------------------------------------------------------------------------

/// How his hair is: which way its ends have swung (to his left, and behind him, in thousandths of his height), how far it's been blown up (percent),
/// and how it lies on top (`TOP`).
fn hair(left: i16, back: i16, blown: i16, top: i16) -> Prop {
    Prop::Worn(Worn { id: 300, with: [left, back, blown, top], sew: sew_hair })
}

/// On top: as it falls, under a cap, and pushed up by what's on his forehead.
const LOOSE: i16 = 0;
const CAPPED: i16 = 1;
const PUSHED: i16 = 2;

/// His vest, and the undershirt it's open over.
fn vest() -> Prop {
    Prop::Worn(Worn { id: 301, with: [0; 4], sew: sew_vest })
}

/// His dark glasses: how far up his forehead (percent), what's in them (0 his den, 1 a hillside at noon), whether their rims are blue, and how far
/// round what's in them has gone (percent).
fn shades(up: i16, sees: i16, blue: bool, round: i16) -> Prop {
    Prop::Worn(Worn { id: 302, with: [up, sees, i16::from(blue), round], sew: sew_shades })
}

/// His headphones.
fn phones() -> Prop {
    Prop::Worn(Worn { id: 303, with: [0; 4], sew: sew_phones })
}

/// What he has on his chin, which goes where his jaw does (percent open, and percent of a smile); and his eyebrows, how far up (percent).
fn goatee(jaw: f32, smile: f32, brows: f32) -> Prop {
    Prop::Worn(Worn { id: 304, with: [(jaw * 100.0) as i16, (smile * 100.0) as i16, (brows * 100.0) as i16, 0], sew: sew_goatee })
}

/// His cap, back to front: how far off his head it is (to his left, up, and behind him, in hundredths of a metre), and how far over it's turned (degrees).
fn cap(off: [i16; 3], over: i16) -> Prop {
    Prop::Worn(Worn { id: 305, with: [off[0], off[1], off[2], over], sew: sew_cap })
}

/// His other shirt.
fn loud() -> Prop {
    Prop::Worn(Worn { id: 306, with: [0; 4], sew: sew_loud })
}

const HIS_FUR: Rgb = [214, 176, 142];
/// His hair: in the light, as it is, and in its own shade.
const FAIR: Rgb = [206, 150, 92];
const SANDY: Rgb = [146, 94, 54];
const DEEP: Rgb = [84, 50, 30];
const RED: Rgb = [214, 24, 34];
const STRIPE: Rgb = [236, 230, 214];
const TEE: Rgb = [168, 170, 178];
const JET: Rgb = [24, 24, 29];

/// His skull, for what lies on it: its middle, and how far it is out each way.
const SKULL: (V3, V3) = ([0.0, 0.80, -0.01], [0.20, 0.17, 0.18]);

/// `p`, in his head's space, brought out to `off` over his skull if it's nearer.
fn over_skull(p: V3, off: f32) -> V3 {
    let (c, r) = SKULL;
    let q: V3 = std::array::from_fn(|i| (p[i] - c[i]) / (r[i] + off));
    let l = dot(q, q).sqrt();
    if l < 1.0 && l > 1e-4 { add(c, mul(sub(p, c), 1.0 / l)) } else { p }
}

/// Where on his skull it is `round` (degrees from in front of him, to his left) and `up` (degrees), `off` over it.
fn on_skull(round: f32, up: f32, off: f32) -> V3 {
    let (c, r) = SKULL;
    let ((s, k), (u, w)) = (round.to_radians().sin_cos(), up.to_radians().sin_cos());
    [c[0] + (r[0] + off) * w * s, c[1] + (r[1] + off) * u, c[2] - (r[2] + off) * w * k]
}

/// `p` in the space that `x` takes to the world.
fn into(x: &Xf, p: V3) -> V3 {
    let q = sub(p, x.t);
    let c = [cross(x.m[1], x.m[2]), cross(x.m[2], x.m[0]), cross(x.m[0], x.m[1])];
    let d = dot(x.m[0], c[0]);
    let d = if d.abs() > 1e-9 { 1.0 / d } else { 0.0 };
    std::array::from_fn(|i| (c[0][i] * q[0] + c[1][i] * q[1] + c[2][i] * q[2]) * d)
}

/// How far out his clothes are at that height, before they're any thicker than his fur.
fn girth(y: f32) -> f32 {
    const AT: [(f32, f32); 11] = [(0.18, 0.226), (0.22, 0.246), (0.28, 0.268), (0.34, 0.280), (0.40, 0.283), (0.46, 0.276), (0.52, 0.258), (0.57, 0.232), (0.61, 0.200), (0.64, 0.166), (0.67, 0.138)];
    let Some(i) = AT.windows(2).position(|w| y < w[1].0) else { return AT[10].1 };
    let (a, b) = (AT[i], AT[i + 1]);
    lerp(a.1, b.1, ((y - a.0) / (b.0 - a.0)).max(0.0))
}

/// How deep he is for how wide.
const FLAT: f32 = 0.93;

/// A lock of hair along `path` (in the world), so wide at each point of it and not half so thick, its broad side away from `heart`.
fn tress(t: &mut Tailor, path: &[V3], wide: &[f32], heart: V3, n: usize, c: impl Fn(usize, f32) -> Rgb) {
    let last = path.len().saturating_sub(1);
    let rows: Vec<Vec<V3>> = path.iter().zip(wide).enumerate().map(|(k, (p, w))| {
        let d = sub(path[(k + 1).min(last)], path[k.saturating_sub(1)]);
        let d = if dot(d, d) > 1e-12 { live::unit(d) } else { [0.0, -1.0, 0.0] };
        let o = sub(*p, heart);
        let o = live::unit(sub(o, mul(d, dot(o, d))));
        let side = cross(o, d);
        (0..n).map(|i| { let (s, k) = (TAU * i as f32 / n as f32).sin_cos(); add(*p, add(mul(side, k * w), mul(o, s * w * 0.62))) }).collect()
    }).collect();
    t.cloth(&rows, true, |r, i| c(r, (TAU * (i as f32 + 0.5) / n as f32).sin()));
}

/// Hair's color: `k` of the way along it, `out` as it's on the outside of its lock (1) or under it (-1), and its lock's own shade.
fn hue(k: f32, out: f32, own: f32) -> Rgb {
    // It shines where it turns over his head, and it's fairer toward its end, where the Sun's been at it.
    let bell = |at: f32, wide: f32| { let v = ((k - at) / wide).abs().min(1.0); 1.0 - v * v * (3.0 - 2.0 * v) };
    let c = mix(DEEP, SANDY, (0.28 + 0.36 * out + 0.22 * k + 0.62 * own).clamp(0.0, 1.0));
    mix(c, FAIR, ((0.55 * bell(0.26, 0.26) + 0.62 * bell(0.86, 0.38)) * (0.35 + 0.65 * out) * (0.35 + 0.65 * own)).clamp(0.0, 0.8))
}

/// His hair: short and any way it likes on top, over his forehead in front, and as long as it'll go behind.
fn sew_hair(t: &mut Tailor) {
    let [left, back, blown, top] = t.with;
    let (left, back, blown) = (f32::from(left) / 1000.0, f32::from(back) / 1000.0, f32::from(blown) / 100.0);
    let (head, torso, s) = (t.j.head, t.j.torso, t.j.s);
    let (n, lengths, few) = match t.level { Level::Face => (6, (10, 5), 1), Level::Hero => (5, (7, 4), 1), Level::Mid => (4, (5, 3), 2), _ => (4, (3, 2), 3) };
    let thick = [1.0, 1.35, 1.9][few - 1];
    // What's under it all: so that it isn't fur that's seen between.
    let round = t.round().max(8);
    let shell: Vec<Vec<V3>> = (0..=6).map(|r| (0..round).map(|i| {
        let a = 360.0 * i as f32 / round as f32;
        let front = a.to_radians().cos();
        let low = lerp(lerp(8.0, -30.0, span(-front, 0.0, 0.8)), 50.0, smooth(span(front, 0.0, 0.9)));
        head.p(on_skull(a, lerp(89.0, low, r as f32 / 6.0), 0.010))
    }).collect()).collect();
    t.cloth(&shell, true, |_, _| mix(DEEP, SANDY, 0.35));
    let mut lock = |who: u32, path: &[V3], wide: f32, long: bool| {
        // Through its points, evenly.
        let at = |k: f32| {
            let u = k * (path.len() - 1) as f32;
            let i = (u as usize).min(path.len() - 2);
            let (p, a, b, q) = (path[i.saturating_sub(1)], path[i], path[i + 1], path[(i + 2).min(path.len() - 1)]);
            let u = u - i as f32;
            let v: V3 = std::array::from_fn(|j| 0.5 * (2.0 * a[j] + (b[j] - p[j]) * u + (2.0 * p[j] - 5.0 * a[j] + 4.0 * b[j] - q[j]) * u * u + (3.0 * a[j] - p[j] - 3.0 * b[j] + q[j]) * u * u * u));
            v
        };
        let own = chance(who, 301);
        let steps = if long { lengths.0 } else { lengths.1 };
        let root = head.p(path[0]);
        let pts: Vec<V3> = (0..=steps).map(|i| {
            let k = i as f32 / steps as f32;
            let p = at(k);
            if !long {
                return head.p(over_skull(p, 0.004));
            }
            // It hangs from his head: the further down it the less it's his head's business which way that's turned. And it waves.
            let wave = 0.017 * (k * 9.5 + who as f32 * 1.3).sin() * smooth(k * 1.8);
            let d = sub(p, path[0]);
            let side = [d[2], 0.0, -d[0]];
            let l = live::length(side).max(1e-3);
            let d = add(d, mul(side, wave / l));
            let hang = smooth(k * 1.3);
            let mut to = add(root, lerp3(head.v(d), torso.v(d), hang));
            let k2 = k * k * (1.6 - 0.6 * k);
            to = add(to, torso.v([left * k2, 0.10 * (left.abs() + back.abs()) * k2, back * k2]));
            if blown > 0.0 {
                // Straight up off him, and back.
                let up = add(root, torso.v([d[0] * 1.5 + 0.05 * (who as f32 * 2.1).sin(), live::length(d) * 0.72, 0.10 + 0.55 * live::length(d)]));
                to = lerp3(to, up, (blown * (0.25 + 0.75 * k)).min(1.0));
            }
            // Never through what he has on.
            let mut q = into(&torso, to);
            let far = q[0].hypot(q[2] / FLAT);
            let least = girth(q[1]) + if q[1] > 0.10 && q[1] < 0.69 { 0.052 } else { -9.0 };
            if far < least && far > 1e-3 {
                (q[0], q[2]) = (q[0] * least / far, q[2] * least / far);
                to = torso.p(q);
            }
            to
        }).collect();
        let wides: Vec<f32> = (0..=steps).map(|i| {
            let k = i as f32 / steps as f32;
            let w = if long { (0.80 + 0.40 * (k * 2.6).sin()) * (1.0 - span(k, 0.45, 0.55).powf(1.7)) } else { (0.70 + 0.55 * (k * PI).sin()) * (1.0 - k.powi(3)) };
            (wide * thick * s * w).max(0.0006)
        }).collect();
        let heart = head.p(if long { [0.0, 0.70, 0.0] } else { [0.0, 0.80, -0.02] });
        tress(t, &pts, &wides, heart, n, |r, out| hue((r as f32 + 0.5) / steps as f32, out, own));
    };
    // Behind: two rows of it from before one shoulder round to before the other, out over his collar and up at its ends.
    for (row, (up, low, out, count, wide)) in [(26.0f32, 0.430f32, 0.325f32, 16u32, 0.031f32), (4.0, 0.515, 0.310, 18, 0.032)].into_iter().enumerate() {
        for i in (0..count).step_by(few) {
            let who = 20 * row as u32 + i;
            let k = i as f32 / (count - 1) as f32 * 2.0 - 1.0;
            // It comes down behind the pads; and under them the nearest of it's before his shoulders.
            let a = 180.0 - k * [82.0, 80.0][row];
            let b = 180.0 - k * [98.0, 124.0][row] + 12.0 * (chance(who, 5) - 0.5);
            let ((sa, ca), (sb, cb)) = (a.to_radians().sin_cos(), b.to_radians().sin_cos());
            let low = low + 0.050 * k * k + 0.060 * (chance(who, 6) - 0.5);
            let out = out + 0.020 * (chance(who, 7) - 0.5) + 0.030 * k * k;
            let at = |r: f32, y: f32, u: f32| [r * lerp(sa, sb, u), y, -r * FLAT * lerp(ca, cb, u)];
            let path = [on_skull(a, up, 0.004), on_skull(a, up - 20.0, 0.030), at(0.228, 0.705, 0.25), at(lerp(0.240, out, 0.42), lerp(0.715, low, 0.42), 0.5), at(out - 0.004, low + 0.034, 0.9), at(out + 0.030, low, 1.0)];
            lock(who, &path, wide, true);
        }
    }
    // Before his ears, and under the pads.
    for side in [1.0f32, -1.0] {
        for i in (0..4u32).step_by(few) {
            let k = i as f32 / 3.0;
            let (a, b) = (on_skull(side * (34.0 + 40.0 * k), 47.0, 0.010), on_skull(side * (50.0 + 34.0 * k), 24.0, 0.018));
            lock(60 + i + if side > 0.0 { 10 } else { 0 }, &[a, b, on_skull(side * (58.0 + 32.0 * k), 2.0, 0.012), on_skull(side * (60.0 + 32.0 * k), -13.0 - 6.0 * k, 0.006)], 0.022, false);
        }
    }
    if top == CAPPED {
        // What there is of it before the cap, out from under its edge and through the gap in it.
        for i in (0..7u32).step_by(few) {
            let k = i as f32 / 3.0 - 1.0;
            let (a, b) = (on_skull(-20.0 * k, 62.0, 0.012), on_skull(-30.0 * k + 6.0, 44.0, 0.020));
            lock(80 + i, &[a, b, on_skull(-36.0 * k + 12.0, 31.0 + 4.0 * chance(i, 8), 0.018)], 0.022, false);
        }
        return;
    }
    // Over his forehead, from a parting to one side of the middle.
    for i in (0..11u32).step_by(few) {
        let k = i as f32 / 10.0 * 2.0 - 1.0;
        let (a, b) = (chance(i, 21), chance(i, 27));
        let from = over_skull([0.085 * k, 0.955, -0.040 - 0.02 * (1.0 - k * k)], 0.006);
        let out = 31.0 * k + if k > -0.35 { 7.0 } else { -9.0 };
        let path = if top == PUSHED {
            [on_skull(30.0 * k, 45.0 + 4.0 * k * k, 0.002), on_skull(27.0 * k, 58.0, 0.026), add(from, [0.030 * k, 0.050 + 0.012 * a, 0.020]), add(from, [0.055 * k, 0.050 + 0.02 * b, 0.075])]
        } else {
            [from, on_skull(25.0 * k, 56.0, 0.030), on_skull(out, 42.0, 0.036), on_skull(out + 14.0 * (b - 0.35), 27.0 + 11.0 * a, 0.018 + 0.012 * b)]
        };
        lock(120 + i, &path, if top == PUSHED { 0.028 } else { 0.0245 }, false);
    }
    // Over the roots of those, a shorter layer; and what won't lie down.
    for i in (0..9u32).step_by(few) {
        let k = i as f32 / 8.0 * 2.0 - 1.0;
        let (a, b) = (chance(i, 31), chance(i, 32));
        let from = over_skull([0.060 * k + 0.01, 0.97, 0.030], 0.004);
        let path = if top == PUSHED {
            [from, add(from, [0.02 * k, 0.034 + 0.01 * a, 0.03]), add(from, [0.06 * k, 0.020 + 0.02 * b, 0.075]), add(from, [0.09 * k, -0.02, 0.105])]
        } else {
            [from, add(from, [0.030 * k, 0.030 + 0.008 * a, -0.030]), on_skull(27.0 * k + 6.0, 66.0 - 8.0 * k * k, 0.050), on_skull(36.0 * k + 10.0 * (b - 0.3), 52.0 - 6.0 * k * k + 7.0 * a, 0.047 + 0.010 * b)]
        };
        lock(140 + i, &path, 0.026, false);
    }
    for (i, (x, z, to)) in [(-0.05f32, -0.005f32, [-0.075f32, 0.040f32, -0.030f32]), (0.045, 0.0, [0.085, 0.046, -0.020]), (0.0, 0.01, [0.035, 0.064, -0.012]), (-0.02, 0.02, [-0.030, 0.056, 0.030])].into_iter().enumerate() {
        let from = over_skull([x, 0.972, z], 0.010);
        lock(160 + i as u32, &[from, add(from, [to[0] * 0.35, to[1] * 0.75, to[2] * 0.4]), add(from, to)], 0.019, false);
    }
}

/// How the vest's quilted: where its seams are, from his neck to its hem, and which of what's between them are white on his right.
const SEAMS: [f32; 8] = [0.645, 0.556, 0.498, 0.456, 0.398, 0.336, 0.270, 0.205];
const HEM: f32 = SEAMS[7];
const STRIPES: [usize; 2] = [1, 3];

/// Down in channels, round him and shut nearly as far as his chest; two white stripes over the right of it, a collar he could hide in, and what's under it.
fn sew_vest(t: &mut Tailor) {
    let (torso, s) = (t.j.torso, t.j.s);
    let (each, round) = match t.level { Level::Face => (5, 38), Level::Hero => (4, 26), Level::Mid => (2, 14), _ => (1, 12) };
    let ring = |y: f32, a: f32, off: f32| { let r = girth(y) + off; let (si, k) = a.sin_cos(); [r * si, y, -r * FLAT * k] };
    // The undershirt, where it shows.
    let under: Vec<Vec<V3>> = (0..=6).map(|r| (0..=8).map(|i| torso.p(ring(lerp(0.640, 0.24, r as f32 / 6.0), lerp(-0.62, 0.62, i as f32 / 8.0) * if each > 1 { 1.0 } else { 0.5 }, if each > 1 { 0.012 } else { 0.004 }))).collect()).collect();
    t.cloth(&under, false, |r, _| shade(TEE, if r == 0 { 0.80 } else { 0.94 }));
    // How far from the middle of his front it starts, at a height: it's done up from the third button down.
    let gap = |y: f32| lerp(0.035, 0.50, smooth(span(y, 0.44, 0.21)));
    let rows = (SEAMS.len() - 1) * each;
    let cells: Vec<Vec<V3>> = (0..=rows).map(|r| {
        let (chan, k) = ((r / each).min(SEAMS.len() - 2), (r - (r / each).min(SEAMS.len() - 2) * each) as f32 / each as f32);
        // Its points crowd up to the seams, where it turns in the most.
        let k = lerp(k, smooth(k), 0.55);
        let y = lerp(SEAMS[chan], SEAMS[chan + 1], k);
        let puffed = (k * PI).sin().max(0.0).powf(0.55) * ((SEAMS[chan] - SEAMS[chan + 1]) / 0.065).min(1.1);
        (0..=round).map(|i| {
            let u = i as f32 / round as f32;
            let a = lerp(gap(y), TAU - gap(y), u);
            // Flat along its edges, where its buttons are.
            let edge = smooth((u.min(1.0 - u) * round as f32 - 0.6) / 1.4);
            // The thread draws it up, so it's never even.
            let pucker = (a * 13.0 + chan as f32 * 2.3 + 1.6 * (a * 3.0 + chan as f32).sin()).sin() * (1.0 - 0.75 * puffed);
            torso.p(ring(y, a, 0.026 + (0.021 * puffed + 0.0030 * pucker) * lerp(0.25, 1.0, edge) + 0.004 * edge))
        }).collect()
    }).collect();
    let white = |r: usize, i: usize| {
        // On his right: that's past half way round.
        let (chan, u) = (r / each, (i as f32 + 0.5) / round as f32);
        u > 0.735 && STRIPES.contains(&chan)
    };
    t.cloth(&cells, false, |r, i| {
        let c = if white(r, i) { STRIPE } else { RED };
        // It's darker down in the seams, and under his chin.
        let deep = if each > 1 { let k = (r % each) as f32 + 0.5; (k.min(each as f32 - k) / each as f32 * 2.0).min(1.0) } else { 1.0 };
        shade(c, lerp(0.74, 1.03, smooth(deep * 1.3)) * lerp(0.52, 1.0, smooth(span(r as f32 / each as f32, 0.35, 0.95))))
    });
    // Its edges, turned in to him.
    for (i, a) in [(0usize, 1usize), (round, round - 1)] {
        let edge: Vec<(V3, f32)> = cells.iter().map(|r| (add(mul(r[i], 0.82), mul(r[a], 0.18)), 0.0085 * s)).collect();
        t.limb(&edge, 6, |_| shade(RED, 0.92));
    }
    let hem: Vec<(V3, f32)> = (0..=round).map(|i| (torso.p(ring(HEM + 0.004, lerp(gap(HEM), TAU - gap(HEM), i as f32 / round as f32), 0.020)), 0.017 * s)).collect();
    t.limb(&hem, 6, |i| shade(if (i as f32 + 0.5) / round as f32 > 9.0 { STRIPE } else { RED }, 0.90));
    // Where his arms come out, bound.
    for side in 0..2 {
        let [sh, el, _] = t.j.arms[side];
        let x = frame(add(sh, mul(live::unit(sub(el, sh)), 0.030 * s)), sub(el, sh), torso.v([0.0, 0.0, 1.0]), s);
        t.turned(&x, &[(0.050, 0.010), (0.064, 0.006), (0.074, -0.004), (0.074, -0.018), (0.064, -0.026), (0.050, -0.022)], t.round() / 2 + 4, |_, _| shade(RED, 0.80));
    }
    // Its sleeves are the undershirt's, and short.
    for side in 0..2 {
        let [sh, el, _] = t.j.arms[side];
        let (d, long) = (live::unit(sub(el, sh)), live::length(sub(el, sh)));
        let path: Vec<(V3, f32)> = [(-0.10f32, 0.052f32), (0.10, 0.060), (0.40, 0.062), (0.66, 0.067), (0.72, 0.066), (0.72, 0.056), (0.60, 0.054)].iter().map(|(k, r)| (add(sh, mul(d, k * long)), r * s)).collect();
        t.limb(&path, t.round() / 2 + 2, |r| shade(TEE, [0.92, 1.02, 1.04, 0.90, 0.80, 0.55][r.min(5)]));
    }
    if t.level > Level::Mid {
        return;
    }
    // The collar: up off his neck, over, and down on his shoulders, wide open in front.
    let wide = t.round();
    let collar: Vec<Vec<V3>> = [(0.150f32, 0.650f32, 0.0f32), (0.152, 0.694, 0.10), (0.172, 0.716, 0.16), (0.206, 0.704, 0.20), (0.246, 0.668, 0.24), (0.276, 0.628, 0.30), (0.279, 0.612, 0.31), (0.262, 0.604, 0.31)].iter().map(|(r, y, lean)| (0..=wide).map(|i| {
        let u = i as f32 / wide as f32;
        let a = lerp(0.56 - 0.45 * lean, TAU - 0.56 + 0.45 * lean, u);
        let front = a.cos().max(0.0);
        // It comes to a point each side, in front.
        let point = smooth(1.0 - u.min(1.0 - u) * 7.0) * lean * 3.2;
        torso.p([(r + 0.012 * point) * a.sin(), y - 0.030 * front - 0.052 * point, -(r + 0.030 * point) * FLAT * a.cos()])
    }).collect()).collect();
    t.both_sides(&collar, false, |r, _| shade(RED, [0.62, 0.78, 1.0, 1.08, 1.06, 0.98, 0.80][r.min(6)]), shade(RED, 0.50));
    let bound: Vec<(V3, f32)> = collar[6].iter().map(|p| (*p, 0.0072 * s)).collect();
    t.limb(&bound, 6, |_| shade(RED, 0.74));
    if !t.close() {
        return;
    }
    // Buttons: down its edge, and one on each point of the collar.
    let mut stud = |p: V3, way: V3, r: f32| {
        let x = frame(p, way, torso.v([0.0, 1.0, 0.0]), s);
        t.turned(&x, &[(0.0, -0.0045), (r * 0.45, -0.0045), (r * 0.62, -0.0030), (r * 0.85, -0.0050), (r, -0.0018), (r, 0.003)], 9, |k, _| [[190, 192, 198], [236, 238, 242], [150, 152, 160], [226, 228, 234], [120, 122, 130]][k.min(4)]);
    };
    for y in [0.300f32, 0.375, 0.450, 0.52] {
        let a = -gap(y) - 0.045;
        let p = ring(y, a, 0.047);
        stud(torso.p(p), torso.v([p[0], 0.0, p[2]]), 0.0125);
    }
    for side in [1.0f32, -1.0] {
        let a = 0.50 * side;
        stud(torso.p([0.282 * a.sin(), 0.592, -0.282 * FLAT * a.cos() - 0.016]), torso.v([a.sin(), 0.35, -a.cos()]), 0.0115);
    }
    // A patch over his heart, with a drop on it.
    let spot = |x: f32, y: f32, off: f32| { let (yy, a) = (0.492 + y, 0.80 + x / 0.29); torso.p(ring(yy, a, 0.056 + off)) };
    let badge = |t: &mut Tailor, w: f32, h: f32, off: f32, c: Rgb| {
        let rows: Vec<Vec<V3>> = (0..=2).map(|r| (0..=6).map(|i| { let x = i as f32 / 6.0 * 2.0 - 1.0; let y = 1.0 - r as f32; spot(x * w * if y == 0.0 { 1.0 } else { 0.96 }, y * h, off) }).collect()).collect();
        t.cloth(&rows, false, |_, _| c);
    };
    badge(t, 0.058, 0.026, 0.0, [176, 14, 26]);
    badge(t, 0.053, 0.021, 0.0012, STRIPE);
    let drop: Vec<V3> = (0..12).map(|i| { let a = TAU * i as f32 / 12.0; let up = a.cos(); let w = 0.0105 * a.sin() * if up > 0.0 { (1.0 - up).powf(0.7) } else { 1.0 }; spot(w, if up > 0.0 { up * 0.0165 } else { up * 0.0105 } - 0.002, 0.0026) }).collect();
    for i in (1..11).step_by(2) {
        t.flat([drop[0], drop[i], drop[i + 1], drop[i + 1]], torso.p([0.0, 0.49, 0.0]), color(RED));
        t.flat([drop[0], drop[i + 1], drop[(i + 2).min(11)], drop[(i + 2).min(11)]], torso.p([0.0, 0.49, 0.0]), color(RED));
    }
}

/// A lens's outline: how far out from its middle and how far up, the way they were always cut.
const LENS: [(f32, f32); 14] = [(-0.050, 0.026), (-0.030, 0.034), (0.0, 0.038), (0.034, 0.040), (0.062, 0.043), (0.069, 0.036), (0.066, 0.016), (0.058, -0.010), (0.043, -0.031), (0.020, -0.041), (-0.006, -0.042), (-0.030, -0.034), (-0.046, -0.016), (-0.052, 0.006)];

fn sew_shades(t: &mut Tailor) {
    let [up, sees, blue, round] = t.with;
    let (up, round) = (f32::from(up) / 100.0, f32::from(round) / 100.0);
    let (head, s) = (t.j.head, t.j.s);
    let rim = if blue != 0 { [34, 62, 148] } else { [20, 20, 25] };
    let fine = t.level <= Level::Hero;
    let mut inner = [[0.0; 3]; 2];
    for (k, side) in [1.0f32, -1.0].into_iter().enumerate() {
        // Down, it's before his eye, wrapped a little round his face; up, it lies back on his hair.
        let way = live::unit([lerp(0.30, 0.20, up) * side, lerp(0.02, 0.80, up), -1.0 + 0.35 * up]);
        let at = [lerp(0.080, 0.076, up) * side, lerp(0.860, 0.992, up), lerp(-0.212, -0.158, up)];
        let x = frame(head.p(at), head.v(way), head.v([0.0, 1.0, 0.0]), s);
        let p = |u: f32, v: f32, k: f32, off: f32| { let bulge = 0.010 * (1.0 - k * k); x.p([u * side * k, v * k, -bulge - off]) };
        let inside = x.p([0.0, 0.0, 0.3]);
        // The glass: what's before him, dim in it; sky over ground, when he's out.
        let glass = |v: f32| -> Rgb {
            let h = (v / 0.043).clamp(-1.0, 1.0);
            if sees == 1 {
                if h > 0.0 { mix([150, 176, 196], [40, 74, 128], h) } else { mix([128, 98, 64], [26, 20, 20], -h * 1.2) }
            } else {
                mix([7, 7, 11], [70, 80, 104], (h * 0.75 + 0.10).max(0.0).powf(1.4))
            }
        };
        let n = LENS.len();
        let mid = |a: (f32, f32), b: (f32, f32), j: f32, k: f32| ((a.1 + b.1) / 2.0) * (j + k) / 2.0;
        for i in 0..n {
            let (a, b) = (LENS[i], LENS[(i + 1) % n]);
            let ks: &[f32] = if fine { &[0.0, 0.35, 0.7, 1.0] } else { &[0.0, 1.0] };
            for w in ks.windows(2) {
                t.light([p(a.0, a.1, w[0], 0.0), p(b.0, b.1, w[0], 0.0), p(b.0, b.1, w[1], 0.0), p(a.0, a.1, w[1], 0.0)], inside, glass(mid(a, b, w[0], w[1])));
            }
        }
        if fine {
            // A window's worth of light across it, which goes the other way when he turns; and his string of bulbs, along the top.
            let slide = (round * 0.030).clamp(-0.030, 0.030) * side;
            for (x0, w, c) in [(-0.020f32, 0.020f32, [62, 74, 98]), (0.006, 0.006, [54, 64, 86])] {
                let q = |u: f32, v: f32| p((u + slide + v * 0.55).clamp(-0.046, 0.055), v, 1.0, 0.0085 * (1.0 - ((u + slide) / 0.07).powi(2)).max(0.0) + 0.0015);
                t.light([q(x0, -0.026), q(x0 + w, -0.026), q(x0 + w, 0.030), q(x0, 0.030)], inside, if sees == 1 { mix(c, [230, 238, 246], 0.5) } else { c });
            }
        }
        // Its rim, heaviest along the top.
        let edge: Vec<(V3, f32)> = (0..=n).map(|i| { let (u, v) = LENS[i % n]; (p(u, v, 1.0, 0.001), (0.0062 + 0.0036 * span(v, 0.0, 0.034)) * s) }).collect();
        t.limb(&edge, if fine { 7 } else { 4 }, |i| if (2..5).contains(&i) { mix(rim, [150, 158, 178], 0.35) } else { rim });
        inner[k] = p(-0.050, 0.020, 1.0, 0.002);
        // Its arm, back to under the pads.
        let hinge = p(0.066, 0.036, 1.0, 0.0);
        let to = head.p([lerp(0.212, 0.150, up) * side, lerp(0.862, 0.968, up), lerp(-0.03, -0.018, up)]);
        t.limb(&[(hinge, 0.0095 * s), (lerp3(hinge, add(to, head.v([0.012 * side, 0.004, 0.0])), 0.5), 0.0082 * s), (to, 0.007 * s)], if fine { 6 } else { 4 }, |_| rim);
    }
    let up = add(lerp3(inner[0], inner[1], 0.5), head.v([0.0, 0.006, -0.004]));
    t.limb(&[(inner[0], 0.0078 * s), (up, 0.0068 * s), (inner[1], 0.0078 * s)], if fine { 7 } else { 4 }, |_| rim);
}

/// The middle of a pad, on his left (+1) or his right (-1).
fn pad(side: f32) -> V3 {
    [0.212 * side, 0.798, -0.012]
}

/// The band over his head, `x` and `y` of the way round it: behind his ears, and up over his hair.
fn band(x: f32, y: f32) -> V3 {
    [-0.226 * x, 0.880 + 0.172 * y.powf(0.85), 0.022 + 0.034 * smooth(y * 1.6)]
}

fn sew_phones(t: &mut Tailor) {
    let (head, s, n) = (t.j.head, t.j.s, t.round());
    let over: Vec<(V3, f32)> = (0..=16).map(|i| {
        let a = PI * i as f32 / 16.0;
        let (y, x) = a.sin_cos();
        (head.p(band(x, y)), 0.0085 * s)
    }).collect();
    t.limb(&over, if n > 12 { 8 } else { 4 }, |_| [52, 52, 60]);
    // What's soft on it, over the top.
    let soft: Vec<(V3, f32)> = (0..=10).map(|i| {
        let a = lerp(0.20, 0.80, i as f32 / 10.0) * PI;
        let (y, x) = a.sin_cos();
        (sub(head.p(band(x, y)), head.v([0.0, 0.006, 0.0])), if i == 0 || i == 10 { 0.006 * s } else { 0.0185 * s })
    }).collect();
    t.limb(&soft, if n > 12 { 10 } else { 4 }, |i| if i == 4 || i == 5 { [52, 52, 60] } else { JET });
    for side in [1.0f32, -1.0] {
        let x = frame(head.p(pad(side)), head.v([side, 0.04, -0.10]), head.v([0.0, 1.0, 0.0]), s);
        // The pad against him, the cup, a ring of steel, and the flat of it.
        let round = [(0.0, -0.056), (0.036, -0.056), (0.041, -0.052), (0.063, -0.052), (0.070, -0.048), (0.079, -0.040), (0.085, -0.028), (0.086, -0.014), (0.079, -0.009), (0.094, -0.002), (0.099, 0.014), (0.094, 0.030), (0.070, 0.036)];
        t.turned(&x, &round, n, |r, _| match r { 0 | 1 => [58, 60, 70], 2 | 3 => [34, 34, 40], 4 => [168, 172, 182], 5..=7 => JET, _ => [36, 34, 40] });
        if t.close() {
            // The fork that holds it.
            for k in [1.0f32, -1.0] {
                let fork: Vec<(V3, f32)> = [(0.0f32, 0.116f32, 0.002f32), (0.054, 0.108, -0.006), (0.093, 0.064, -0.016), (0.095, 0.0, -0.018)].iter().map(|(u, v, z)| (x.p([u * k, *v, *z]), 0.0062 * s)).collect();
                t.limb(&fork, 6, |_| [150, 154, 164]);
            }
            t.limb(&[(x.p([0.0, 0.110, 0.002]), 0.0085 * s), (lerp3(x.p([0.0, 0.116, 0.002]), head.p(band(-side, 0.0)), 0.6), 0.0085 * s), (head.p(band(-0.98 * side, 0.2)), 0.0100 * s)], 7, |_| [120, 124, 134]);
        }
    }
}

/// How far his jaw's round when it's this far open and he's smiling this much, and what goes with it: as his face has them.
fn with_jaw(p: V3, jaw: f32, smile: f32) -> V3 {
    const HINGE: V3 = [0.0, 0.722, -0.140];
    let open = 0.52 * jaw + 0.15 * smile * (1.0 - jaw);
    add(HINGE, turn(sub(p, HINGE), [-open, 0.0, 0.0]))
}

fn sew_goatee(t: &mut Tailor) {
    let [jaw, smile, brows, _] = t.with.map(|v| f32::from(v) / 100.0);
    let (head, s) = (t.j.head, t.j.s);
    if t.level > Level::Mid {
        return;
    }
    let (n, steps) = if t.close() { (5, 4) } else { (4, 3) };
    let mut tuft = |who: u32, a: V3, m: V3, b: V3, wide: f32, heart: V3, own: f32| {
        let at = |k: f32| { let (p, q) = (lerp3(a, m, k), lerp3(m, b, k)); lerp3(p, q, k) };
        let pts: Vec<V3> = (0..=steps).map(|i| head.p(at(i as f32 / steps as f32))).collect();
        let wides: Vec<f32> = (0..=steps).map(|i| { let k = i as f32 / steps as f32; (wide * s * (0.8 + 0.5 * (k * PI).sin()) * (1.0 - k.powi(3))).max(0.0005) }).collect();
        tress(t, &pts, &wides, head.p(heart), n, |r, out| shade(hue(0.10 + 0.25 * r as f32 / steps as f32, out, own + 0.2 * chance(who, 9)), 0.92));
    };
    // On his chin, and a dab under his lip.
    for i in 0..7u32 {
        let x = (i as f32 / 3.0 - 1.0) * 0.020;
        let j = |p: V3| with_jaw(p, jaw, smile);
        tuft(i, j([x, 0.690, -0.258 + 6.0 * x * x]), j([x * 1.15, 0.673, -0.272 + 8.0 * x * x]), j([x * 0.75, 0.646 + 9.0 * x * x, -0.262 + 5.0 * x * x]), 0.0088, [0.0, 0.70, -0.18], 0.25);
    }
    for side in [1.0f32, -1.0] {
        for i in 0..4u32 {
            let k = i as f32 / 3.0;
            let y = 0.908 + 0.020 * brows - 0.014 * k * k + 0.022 * brows * (1.0 - k);
            let p = |k: f32, y: f32| over_skull([side * lerp(0.046, 0.140, k), y, -0.145 + 0.075 * k * k], 0.006);
            tuft(20 + i, p(k * 0.8, y - 0.002), p(k * 0.8 + 0.14, y + 0.007), p(k * 0.8 + 0.30, y - 0.003), 0.0115, [0.0, 0.80, 0.0], -0.2);
        }
    }
}

/// How the cap sits: where its middle is on his head, and how far it is out from there each way.
const CROWN: (V3, V3) = ([0.0, 0.880, 0.002], [0.213, 0.158, 0.205]);

fn sew_cap(t: &mut Tailor) {
    const CLOTH: Rgb = [38, 37, 45];
    let [x, y, z, over] = t.with.map(f32::from);
    let (head, s, n) = (t.j.head, t.j.s, t.round());
    let off = [x / 100.0, y / 100.0, z / 100.0];
    let (c, r) = CROWN;
    // Off his head it goes up in the air, not up his head.
    let on = Xf::about([0.0; 3], [0.10 + over.to_radians(), 0.0, over.to_radians() * 0.32]).then(Xf { t: [0.0; 3], ..head });
    let at = add(head.p(c), t.j.root.v(off));
    let put = |a: f32, up: f32, out: f32| { let ((si, k), (u, w)) = (a.sin_cos(), up.sin_cos()); add(at, on.v([(r[0] + out) * w * si, (r[1] + out) * u, -(r[2] + out) * w * k])) };
    // The gap in front, that it's done up under: how high it is so far round.
    let gap = |a: f32| { let a = (a + PI).rem_euclid(TAU) - PI; if a.abs() < 0.50 { 0.62 * (1.0 - (a / 0.50).powi(2)).sqrt() } else { 0.0 } };
    let round = n.max(8) * 3 / 2;
    let rows = if t.level <= Level::Hero { 7 } else { 3 };
    let dome: Vec<Vec<V3>> = (0..=rows).map(|j| (0..round).map(|i| { let a = TAU * (i as f32 + 0.5) / round as f32; put(a, lerp(FRAC_PI_2 * 0.985, gap(a), j as f32 / rows as f32), 0.0) }).collect()).collect();
    t.both_sides(&dome, true, |r, i| {
        // Mesh behind and cloth before, stitched where they meet.
        let six = (i * 6 / round) % 2;
        shade(CLOTH, if r == rows - 1 { 0.85 } else { 1.0 + 0.10 * six as f32 })
    }, [22, 21, 26]);
    if t.level > Level::Mid {
        let peak: Vec<Vec<V3>> = [0.0f32, 0.115].iter().map(|o| (0..=4).map(|i| { let a = PI + (i as f32 / 4.0 - 0.5) * 1.5; add(put(a, 0.0, *o), on.v([0.0, -o * 0.35, 0.0])) }).collect()).collect();
        t.both_sides(&peak, false, |_, _| CLOTH, CLOTH);
        return;
    }
    // Round the gap, and along its foot.
    let arch: Vec<(V3, f32)> = (0..=16).map(|i| { let a = lerp(-0.50, 0.50, i as f32 / 16.0); (put(a, gap(a), 0.002), 0.0075 * s) }).collect();
    t.limb(&arch, 6, |_| shade(CLOTH, 1.35));
    let foot: Vec<(V3, f32)> = (0..=28).map(|i| (put(lerp(0.50, TAU - 0.50, i as f32 / 28.0), 0.0, 0.002), 0.0070 * s)).collect();
    t.limb(&foot, 6, |_| shade(CLOTH, 0.8));
    // The strap, and its holes.
    let strap: Vec<Vec<V3>> = [(0.10f32, 0.004f32), (0.09, 0.009), (-0.045, 0.009), (-0.055, 0.004)].iter().map(|(u, o)| (0..=12).map(|i| put(lerp(0.56, -0.56, i as f32 / 12.0), *u, *o)).rev().collect()).collect();
    t.both_sides(&strap, false, |_, _| shade(CLOTH, 1.22), CLOTH);
    if t.close() {
        for i in 0..9 {
            let a = (i as f32 / 8.0 - 0.5) * 0.82;
            let p = put(a, 0.022, 0.0105);
            let x = frame(p, on.v([a.sin(), 0.0, -a.cos()]), on.v([0.0, 1.0, 0.0]), s);
            t.turned(&x, &[(0.0, -0.002), (0.0050, -0.002), (0.0075, -0.0005), (0.0082, 0.002)], 8, |r, _| if r == 0 { [12, 12, 15] } else { [92, 92, 104] });
        }
        let top = frame(put(0.0, FRAC_PI_2, 0.0), on.v([0.0, 1.0, 0.0]), on.v([0.0, 0.0, 1.0]), s);
        t.turned(&top, &[(0.0, -0.010), (0.010, -0.008), (0.015, -0.002), (0.016, 0.004)], 12, |_, _| shade(CLOTH, 1.3));
    }
    // And its peak, down his back.
    let peak = |low: f32| -> Vec<Vec<V3>> { (0..=5).map(|j| { let o = j as f32 / 5.0; (0..=12).map(|i| {
        let u = i as f32 / 12.0 * 2.0 - 1.0;
        let a = PI + u * lerp(0.80, 0.62, o);
        let p = put(a, 0.02, 0.150 * o * (1.0 - 0.30 * u * u));
        add(p, on.v([0.0, -0.050 * o - 0.030 * u * u * (0.4 + 0.6 * o) + low, 0.0]))
    }).collect() }).collect() };
    t.both_sides(&peak(0.0), false, |_, _| shade(CLOTH, 1.08), shade(CLOTH, 0.7));
}

/// Flowers on dark water, a collar, short sleeves; nobody could say it was quiet.
fn sew_loud(t: &mut Tailor) {
    const SEA: Rgb = [22, 62, 74];
    const LEAF: Rgb = [196, 214, 204];
    const FLOWER: Rgb = [228, 36, 40];
    let (torso, s) = (t.j.torso, t.j.s);
    let round = match t.level { Level::Face => 36, Level::Hero => 24, Level::Mid => 14, _ => 12 };
    let ring = |y: f32, a: f32, off: f32| { let r = girth(y) + off + 0.004 * (a * 7.0 + y * 20.0).sin(); let (si, k) = a.sin_cos(); [r * si, y, -r * FLAT * k] };
    let gap = |y: f32| lerp(0.0, 0.42, smooth(span(y, 0.50, 0.15)));
    let under: Vec<Vec<V3>> = (0..=3).map(|r| (0..=6).map(|i| torso.p(ring(lerp(0.640, 0.46, r as f32 / 3.0), lerp(-0.55, 0.55, i as f32 / 6.0) * if round > 14 { 1.0 } else { 0.55 }, if round > 14 { 0.015 } else { 0.012 }))).collect()).collect();
    t.cloth(&under, false, |_, _| [196, 194, 196]);
    let rows = if t.level <= Level::Hero { 14 } else { 5 };
    let cloth: Vec<Vec<V3>> = (0..=rows).map(|r| { let y = lerp(0.648, 0.185, r as f32 / rows as f32); (0..=round).map(|i| torso.p(ring(y, lerp(gap(y), TAU - gap(y), i as f32 / round as f32), 0.020 + 0.012 * r as f32 / rows as f32))).collect() }).collect();
    t.both_sides(&cloth, false, |r, _| shade(SEA, lerp(0.78, 1.0, span(r as f32, 0.0, 3.0))), shade(SEA, 0.5));
    // Its sleeves: as far as his elbows, and wide there.
    let mut sleeves = Vec::new();
    for side in 0..2 {
        let [sh, el, _] = t.j.arms[side];
        let d = live::unit(sub(el, sh));
        let long = live::length(sub(el, sh));
        let path: Vec<(V3, f32)> = [(-0.30f32, 0.030f32), (-0.14, 0.056), (0.08, 0.066), (0.35, 0.069), (0.66, 0.074), (0.86, 0.079), (0.86, 0.070), (0.70, 0.062)].iter().map(|(k, r)| (add(sh, mul(d, k * long)), r * s)).collect();
        t.limb(&path, (round / 2).max(6), |r| if r > 5 { shade(SEA, 0.5) } else { shade(SEA, 0.98) });
        sleeves.push((sh, d, long));
    }
    if t.level > Level::Mid {
        return;
    }
    // What's printed on it, each thing laid on the cloth where it is.
    let heart = torso.p([0.0, 0.42, 0.0]);
    let mut print = |at: &dyn Fn(f32, f32, f32) -> V3, inside: V3, who: u32, size: f32| {
        let turn = TAU * chance(who, 41);
        let on = |r: f32, a: f32, off: f32| at(r * (a + turn).cos() * size, r * (a + turn).sin() * size, off);
        // Leaves: a stem's worth of them to each side, pale.
        for (i, a) in [0.5f32, 2.4, 4.4].into_iter().enumerate() {
            for k in 0..5 {
                let (r0, w) = (0.55 + 0.34 * k as f32, 0.26 * (1.0 - 0.13 * k as f32));
                for up in [1.0f32, -1.0] {
                    let tip = on(r0 + 0.42, a + up * 0.62 / (r0 + 0.4) * 1.1, 0.0016);
                    t.flat([on(r0, a, 0.0014), on(r0 + w, a, 0.0014), tip, tip], inside, color(if i == 1 { [116, 158, 150] } else { LEAF }));
                }
            }
        }
        for i in 0..5 {
            let a = TAU * i as f32 / 5.0;
            let p = |r: f32, d: f32| on(r, a + d, 0.0030);
            let c = shade(FLOWER, 0.90 + 0.05 * i as f32);
            t.flat([p(0.0, 0.0), p(0.62, -0.60), p(1.0, -0.30), p(1.05, 0.0)], inside, color(c));
            t.flat([p(0.0, 0.0), p(1.05, 0.0), p(1.0, 0.30), p(0.62, 0.60)], inside, color(shade(c, 0.86)));
        }
        for i in 0..3 {
            let a = TAU * i as f32 / 3.0;
            t.flat([on(0.0, 0.0, 0.0042), on(0.26, a, 0.0042), on(0.30, a + 1.0, 0.0042), on(0.26, a + TAU / 3.0, 0.0042)], inside, color([252, 198, 60]));
        }
    };
    let front = [(0.62f32, 0.520f32, 0.042f32), (1.30, 0.44, 0.047), (0.50, 0.345, 0.050), (-0.70, 0.455, 0.050), (-1.40, 0.53, 0.040), (-0.40, 0.300, 0.044), (-1.30, 0.330, 0.048), (1.20, 0.27, 0.044)];
    let behind = [(2.0, 0.52, 0.046), (2.6, 0.38, 0.050), (3.4, 0.50, 0.048), (-2.2, 0.42, 0.050), (3.1, 0.28, 0.046)];
    for (i, (a, y, size)) in front.into_iter().chain(behind).enumerate() {
        let at = |x: f32, v: f32, off: f32| torso.p(ring(y + v, a + x / 0.29, 0.030 + off));
        print(&at, heart, i as u32, size);
    }
    for (i, (sh, d, long)) in sleeves.into_iter().enumerate() {
        let x = frame(sh, d, torso.v([0.0, 0.0, -1.0]), s);
        for (j, (a, k)) in [(0.3f32, 0.22f32), (-1.0, 0.58), (1.7, 0.60), (2.9, 0.30)].into_iter().enumerate() {
            let at = |u: f32, v: f32, off: f32| { let b = a + u / 0.070; let z = k * long / s + v; let r = lerp(0.067, 0.078, (z * s / long).clamp(0.0, 1.0)) + off + 0.001; x.p([r * b.sin(), r * b.cos(), -z]) };
            print(&at, add(sh, mul(d, long * k)), 40 + 4 * i as u32 + j as u32, 0.034);
        }
    }
    // Its collar, laid flat, and four buttons.
    for side in [1.0f32, -1.0] {
        let lapel: Vec<Vec<V3>> = [(0.655f32, 0.152f32, 0.42f32), (0.676, 0.186, 0.34), (0.650, 0.236, 0.30), (0.596, 0.278, 0.40)].iter().map(|(y, r, a)| (0..=8).map(|i| {
            let k = i as f32 / 8.0;
            let a = side * lerp(*a, PI * 0.98, k);
            let point = (1.0 - k * 5.0).max(0.0);
            torso.p([(r + 0.01 * point) * a.sin(), y - 0.025 * a.cos().max(0.0) - 0.050 * point * (0.67 - y) * 12.0, -(r + 0.028 * point) * FLAT * a.cos()])
        }).collect()).collect();
        let lapel = if side > 0.0 { lapel } else { lapel.into_iter().map(|r| r.into_iter().rev().collect()).collect() };
        t.both_sides(&lapel, false, |r, _| shade(SEA, [0.8, 1.1, 1.22][r.min(2)]), shade(SEA, 0.6));
    }
    for y in [0.24f32, 0.32, 0.40, 0.47] {
        let p = ring(y, -0.03, 0.036);
        let x = frame(torso.p(p), torso.v([p[0], 0.0, p[2]]), torso.v([0.0, 1.0, 0.0]), s);
        t.turned(&x, &[(0.0, -0.002), (0.006, -0.003), (0.0095, -0.002), (0.0095, 0.002)], 10, |_, _| [240, 232, 214]);
    }
}

// --- The den -----------------------------------------------------------------------------------------------------------------------------------

/// Paint under everything he owns, numbers for the line round each: what's still, what moves, and what's outside.
const STILL: u16 = 1;
const MOVES: u16 = 200;
const OUTSIDE: u16 = 500;
const SIGN_IS: u16 = STILL + 40;
const SIGN_CHAINS: u16 = STILL + 41;

/// All that stays where it is indoors.
fn den(small: bool) -> Mesh {
    let mut out = Mesh::new();
    let n = if small { 8 } else { 18 };
    // The floor, its boards going away from us, and a rug.
    for i in 0..14 {
        let x = -3.2 + 0.5 * i as f32;
        let c = mix([92, 56, 36], [70, 42, 28], chance(i, 3));
        for z in [-4.4f32, -2.6, -0.8] {
            out.push(Face { id: STILL, ..quad([[x + 0.006, 0.0, z], [x + 0.494, 0.0, z], [x + 0.494, 0.0, z + 1.8], [x + 0.006, 0.0, z + 1.8]], [0.0, 1.0, 0.0], color(shade(c, 0.9 + 0.2 * chance(i, (z * 9.0) as u32)))) });
        }
    }
    let (at, w, h) = ([0.50, 0.006, -0.95], 1.55, 0.95);
    let [ux, uy, uw, uh] = ON_RUG.map(f32::from);
    for k in 0..5 {
        // It's round, or near it: laid in strips as wide as it is there.
        let (v0, v1) = (-1.0 + 0.4 * k as f32, -0.6 + 0.4 * k as f32);
        let wide = (1.0f32 - (v0.abs().min(v1.abs())).powi(2)).max(0.0).sqrt().max(0.05);
        let part = [(ux + uw * (0.5 - 0.5 * wide)) as u16, (uy + uh * (0.5 - 0.5 * v1)) as u16, (uw * wide) as u16, (uh * 0.2) as u16];
        out.push(Face { id: STILL + 1, ..quad([add(at, [-w * wide, 0.0, h * v0]), add(at, [w * wide, 0.0, h * v0]), add(at, [w * wide, 0.0, h * v1]), add(at, [-w * wide, 0.0, h * v1])], [0.0, 1.0, 0.0], color([150, 72, 44]).shows(0, part, false)) });
    }
    // The wall on the left, with the window in it, and the ceiling's edge over the curtain.
    let [x0, x1, y0, y1] = WINDOW;
    let wall = |a: V3, b: V3| {
        // A piece of it, its boards as wide everywhere.
        let (u0, u1) = (((a[0] + 3.6) * 0.42).rem_euclid(1.0), (b[0] - a[0]) * 0.42);
        let (w, h) = (ON_WALL[2] as f32, ON_WALL[3] as f32);
        let r = [ON_WALL[0] + (u0 * w * 0.3) as u16, ON_WALL[1], (u1 * w).clamp(8.0, w * 0.7) as u16, (h * ((b[1] - a[1]) / HIGH)).clamp(8.0, h) as u16];
        Face { id: STILL + 2, ..quad([[a[0], a[1], a[2]], [b[0], a[1], a[2]], [b[0], b[1], b[2]], [a[0], b[1], b[2]]], [0.0, 0.0, -1.0], color([104, 64, 40]).shows(0, r, false)) }
    };
    let z = BACK + 0.02;
    out.push(wall([-3.6, 0.0, z], [x0, HIGH, z]));
    out.push(wall([x0, 0.0, z], [x1, y0, z]));
    out.push(wall([x0, y1, z], [x1, HIGH, z]));
    out.push(wall([x1, 0.0, z], [CURTAIN.0 + 0.10, HIGH, z]));
    out.push(Face { id: STILL + 3, ..quad([[-3.6, HIGH, -3.6], [3.6, HIGH, -3.6], [3.6, HIGH, z], [-3.6, HIGH, z]], [0.0, -1.0, 0.0], color([46, 34, 40])) });
    // The window's frame, and the room behind it: hers, and tidy.
    for (a, b) in [([x0 - 0.05, y0 - 0.05, z - 0.05], [x1 + 0.05, y0, z + 0.03]), ([x0 - 0.05, y1, z - 0.05], [x1 + 0.05, y1 + 0.05, z + 0.03]), ([x0 - 0.05, y0, z - 0.05], [x0, y1, z + 0.03]), ([x1, y0, z - 0.05], [x1 + 0.05, y1, z + 0.03])] {
        block(&mut out, STILL + 4, a, b, [186, 134, 84]);
    }
    let far = z + 0.85;
    let teal = [36, 128, 120];
    let (l, r) = (x0 - 0.2, x1 + 0.2);
    let wall = |(ax, az): (f32, f32), (bx, bz): (f32, f32)| [[ax, 0.2, az], [bx, 0.2, bz], [bx, 1.6, bz], [ax, 1.6, az]];
    for (q, way) in [(wall((l, far), (r, far)), [0.0, 0.0, -1.0]), (wall((l, z), (l, far)), [1.0, 0.0, 0.0]), (wall((r, z), (r, far)), [-1.0, 0.0, 0.0])] {
        out.push(Face { id: STILL + 5, ..quad(q, way, color(teal)) });
    }
    // What's on her back wall: foam, in squares.
    for i in 0..if small { 0 } else { 24 } {
        let (a, b) = (x0 - 0.1 + 0.15 * (i % 6) as f32, 0.95 + 0.15 * (i / 6) as f32);
        let mid = [a + 0.07, b + 0.07, far - 0.05];
        for (p, q) in [([a, b], [a + 0.14, b]), ([a + 0.14, b], [a + 0.14, b + 0.14]), ([a + 0.14, b + 0.14], [a, b + 0.14]), ([a, b + 0.14], [a, b])] {
            out.push(Face { id: STILL + 6, ..quad([[p[0], p[1], far - 0.004], [q[0], q[1], far - 0.004], mid, mid], [(p[0] + q[0]) / 2.0 - mid[0], (p[1] + q[1]) / 2.0 - mid[1], -0.07], color([28, 74, 78])) });
        }
    }
    // Her desk of faders, against the glass.
    block(&mut out, STILL + 7, [x0 + 0.04, 0.40, z + 0.05], [x1 - 0.04, 0.68, z + 0.30], [52, 54, 64]);
    // His desk: planks, two trestles, and brown paper that hangs over the front of it.
    let (a, b) = DESK;
    block(&mut out, STILL + 8, [a[0], b[1] - 0.045, a[2] + 0.02], [b[0], b[1] - 0.003, b[2]], [150, 98, 58]);
    for x in [a[0] + 0.12, b[0] - 0.12] {
        for (dx, z) in [(-0.09f32, a[2] + 0.10), (0.09, a[2] + 0.10), (-0.09, b[2] - 0.06), (0.09, b[2] - 0.06)] {
            out.extend(owned(live::rod([x + dx, 0.0, z], [x + dx * 0.2, b[1] - 0.04, z], 0.018, color([124, 78, 46])), STILL + 9));
        }
    }
    let top = color([206, 164, 112]).shows(0, ON_DESK, false);
    let (px0, px1) = (a[0] + 0.05, b[0] - 0.05);
    out.push(Face { id: STILL + 10, ..quad([[px0, b[1], a[2]], [px1, b[1], a[2]], [px1, b[1], b[2] - 0.02], [px0, b[1], b[2] - 0.02]], [0.0, 1.0, 0.0], top) });
    let [ox, oy, ow, oh] = ON_DESK;
    out.push(Face { id: STILL + 10, ..quad([[px0, b[1] - 0.17, a[2] - 0.012], [px1, b[1] - 0.17, a[2] - 0.012], [px1, b[1], a[2]], [px0, b[1], a[2]]], [0.0, 0.2, -1.0], color([206, 164, 112]).shows(0, [ox, oy, ow, oh / 3], false)) });
    // What the arm's fixed with.
    lathe(&mut out, STILL + 11, [FOOT[0], b[1], FOOT[2]], [0.0, 1.0, 0.0], &[(0.055, 0.0), (0.055, 0.012), (0.026, 0.018), (0.022, 0.05), (0.0, 0.052)], n, |r, _| color(if r == 0 { [40, 40, 46] } else { [92, 94, 104] }));
    chair(&mut out, STILL + 12, small);
    junk(&mut out, STILL + 20, small);
    sign_up(&mut out, STILL + 40, small);
    out
}

/// The guest's chair: corduroy, mustard, and just wide enough.
fn chair(out: &mut Mesh, id: u16, small: bool) {
    const CORD: Rgb = [170, 112, 34];
    let from = out.len();
    let n = if small { 8 } else { 16 };
    // Its back, buttoned; its arms, rolled; its seat, up in front of whoever's in it.
    let rows: Vec<Vec<V3>> = (0..=6).map(|r| { let v = r as f32 / 6.0; (0..=10).map(|i| {
        let u = i as f32 / 10.0 * 2.0 - 1.0;
        let y = lerp(1.24 - 0.16 * u * u * u * u, 0.30, v);
        let dent = if r % 2 == 1 && i % 3 == 2 && !small { 0.05 } else { 0.0 };
        [0.62 * u, y, 0.30 - 0.10 * (1.0 - u * u) * (v * PI).sin() + dent]
    }).collect() }).collect();
    cloth(out, id, &rows, false, |_, i| color(shade(CORD, 0.94 + 0.08 * (i % 2) as f32)));
    let edge: Vec<(V3, f32)> = (0..=16).map(|i| { let u = i as f32 / 8.0 - 1.0; ([0.62 * u, 1.24 - 0.16 * u * u * u * u, 0.33], 0.075) }).collect();
    tube(out, id, &edge, n, |_| color(shade(CORD, 1.08)));
    for x in [-0.62f32, 0.62] {
        tube(out, id, &[([x, 0.30, 0.33], 0.075), ([x, 0.90, 0.33], 0.080), ([x, 1.08, 0.33], 0.075)], n, |_| color(CORD));
        tube(out, id + 1, &[([x, 0.50, -0.47], 0.0), ([x, 0.50, -0.465], 0.095), ([x, 0.50, -0.44], 0.112), ([x, 0.50, 0.30], 0.108)], n, |r| color(if r < 1 { shade(CORD, 0.72) } else { shade(CORD, 1.04) }));
        block(out, id + 1, [x - 0.085, 0.06, -0.43], [x + 0.085, 0.50, 0.30], shade(CORD, 0.86));
    }
    block(out, id + 2, [-0.55, 0.08, -0.40], [0.55, 0.34, 0.30], shade(CORD, 0.78));
    tube(out, id + 2, &[([-0.53, 0.35, -0.38], 0.0), ([-0.52, 0.35, -0.38], 0.075), ([0.52, 0.35, -0.38], 0.075), ([0.53, 0.35, -0.38], 0.0)], n, |_| color(CORD));
    let to = Xf::about([0.0; 3], [0.0, GUEST_WAY, 0.0]);
    for f in &mut out[from..] {
        f.pts = f.pts.map(|p| add(to.v(p), GUEST));
        f.n = to.v(f.n);
        f.obj = f.pts;
    }
}

/// How the guest's turned: to him, more or less.
const GUEST_WAY: f32 = 0.42;

/// What he keeps: a lump of coal on a cushion, a skittle, a road cone on a loudspeaker, a duck with headphones on.
fn junk(out: &mut Mesh, id: u16, small: bool) {
    let n = if small { 8 } else { 16 };
    let on = DESK.1[1];
    // The coal, on velvet.
    let at = [0.30, on, -0.46];
    lathe(out, id, at, [0.0, 1.0, 0.0], &[(0.070, 0.0), (0.082, 0.012), (0.084, 0.026), (0.070, 0.040), (0.040, 0.044), (0.0, 0.040)], n, |r, _| color(shade([110, 40, 132], [0.7, 0.95, 1.15, 1.1, 0.9][r.min(4)])));
    coal(out, id + 1, add(at, [0.0, 0.068, 0.0]), 0.052, 5);
    // The duck.
    let at = [-0.15, on, -0.55];
    for (c, r, col) in [([0.0, 0.034, 0.0], [0.052, 0.034, 0.040], [252, 200, 40]), ([-0.030, 0.080, -0.004], [0.028, 0.027, 0.026], [252, 206, 52]), ([-0.060, 0.076, -0.006], [0.013, 0.006, 0.010], [240, 110, 30])] {
        out.extend(owned(blob(add(at, c), r, n, col), id + 2));
    }
    tube(out, id + 2, &(0..=8).map(|i| { let a = PI * i as f32 / 8.0; (add(at, [-0.030, 0.082 + 0.031 * a.sin(), -0.004 + 0.031 * a.cos()]), 0.0035) }).collect::<Vec<_>>(), 6, |_| color(JET));
    for z in [-0.030f32, 0.030] {
        out.extend(owned(blob(add(at, [-0.030, 0.080, z - 0.004]), [0.013, 0.013, 0.007], 8, JET), id + 2));
    }
    // A loudspeaker as tall as he is, and a road cone on it.
    let (x, z) = (0.46, 0.76);
    block(out, id + 3, [x - 0.20, 0.0, z - 0.16], [x + 0.20, 0.70, z + 0.16], [44, 38, 42]);
    for (y, r) in [(0.22f32, 0.145f32), (0.54, 0.075)] {
        lathe(out, id + 4, [x, y, z - 0.162], [0.0, 0.0, 1.0], &[(0.0, 0.0), (r * 0.30, -0.004), (r * 0.36, 0.016), (r * 0.86, 0.0), (r * 0.94, -0.012), (r, -0.006), (r, 0.01)], n + 4, |k, _| color([[96, 98, 108], [60, 60, 68], [34, 34, 40], [58, 58, 66], [108, 110, 120], [80, 82, 90]][k.min(5)]));
    }
    let at = [x, 0.70, z];
    block(out, id + 5, add(at, [-0.13, 0.0, -0.13]), add(at, [0.13, 0.025, 0.13]), [226, 84, 20]);
    let cone = |y: f32| lerp(0.100, 0.024, y / 0.32);
    for (a, b, c) in [(0.02f32, 0.11f32, [244, 96, 24]), (0.11, 0.19, [244, 240, 230]), (0.19, 0.32, [244, 96, 24])] {
        lathe(out, id + 5, at, [0.0, 1.0, 0.0], &[(cone(a), a), (cone(b), b)], n + 4, |_, _| color(c));
    }
    // Her favorite skittle, by the window. Nobody's asked.
    let at = [CURTAIN.0 - 0.02, 0.0, 0.70];
    lathe(out, id + 6, at, [0.0, 1.0, 0.0], &[(0.050, 0.0), (0.075, 0.06), (0.095, 0.16), (0.080, 0.27), (0.045, 0.37), (0.042, 0.41), (0.058, 0.47), (0.050, 0.53), (0.0, 0.555)], n + 2, |r, _| color(if r == 3 || r == 5 { RED } else { [246, 240, 226] }));
}

/// A lump of coal, so big, its faces as they broke.
fn coal(out: &mut Mesh, id: u16, at: V3, r: f32, who: u32) {
    let p = |i: usize, j: usize| -> V3 {
        let (n, m) = (7, 5);
        let (i, j) = (i % n, j.min(m));
        let k = if j == 0 || j == m { 0.8 } else { 0.78 + 0.34 * chance(who, (i + j * n) as u32) };
        let ((sa, ca), (sb, cb)) = ((TAU * (i as f32 + 0.5 * (j % 2) as f32) / n as f32).sin_cos(), (PI * j as f32 / m as f32 - FRAC_PI_2).sin_cos());
        add(at, mul([cb * sa * 1.12, sb * 0.86, cb * ca], r * k))
    };
    for j in 0..5 {
        for i in 0..7 {
            let pts = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)];
            let mid = mul(add(pts[0], pts[2]), 0.5);
            out.push(Face { id, ..quad(pts, sub(mid, at), color(mix([30, 30, 38], [96, 102, 124], chance(who, (90 + i + j * 7) as u32).powi(3)))) });
        }
    }
}

/// The sign, on two chains from the ceiling.
fn sign_up(out: &mut Mesh, id: u16, small: bool) {
    let (at, w, h) = SIGN;
    block(out, id, add(at, [-w, -h, 0.0]), add(at, [w, h, 0.045]), shade(OAK, 0.8));
    out.push(Face { id, ..quad([add(at, [-w + 0.004, -h + 0.004, -0.001]), add(at, [w - 0.004, -h + 0.004, -0.001]), add(at, [w - 0.004, h - 0.004, -0.001]), add(at, [-w + 0.004, h - 0.004, -0.001])], [0.0, 0.0, -1.0], color(OAK).shows(0, ON_SIGN, false)) });
    for x in [-w + 0.08, w - 0.08] {
        let top = HIGH - at[1];
        if small {
            continue;
        }
        let links = ((top - h) / 0.036) as usize;
        for i in 0..links {
            let y = h + 0.018 + 0.036 * i as f32;
            let k = if i % 2 == 0 { [0.010, 0.0, 0.0] } else { [0.0, 0.0, 0.010] };
            for s in [-1.0, 1.0] {
                out.extend(owned(live::rod(add(at, add([x, y - 0.018, 0.02], mul(k, s))), add(at, add([x, y + 0.018, 0.02], mul(k, s))), 0.0032, color([176, 160, 120])), id + 1));
            }
        }
    }
}

/// The curtain, `up` of the way up (0 down, 1 out of the way), moved by the air and the kick.
fn curtain(out: &mut Mesh, id: u16, up: f32, t: f32, kick: f32, small: bool) {
    let (folds, each) = if small { (11, 2) } else { (19, 6) };
    let rows = if small { 3 } else { 9 };
    let n = folds * each;
    let (x0, x1) = CURTAIN;
    let sheet: Vec<Vec<V3>> = (0..=rows).map(|r| {
        let v = r as f32 / rows as f32;
        (0..=n).map(|i| {
            let u = i as f32 / n as f32;
            let a = TAU * i as f32 / each as f32;
            let which = (i / each) as u32;
            let own = 0.75 + 0.5 * chance(which, 71);
            let stir = 0.020 * ((t * 1.1 + u * 9.0).sin() + (t * 0.7 + u * 17.0 + 2.0).sin()) * v + 0.030 * kick * v * v * (u * 11.0 + 1.0).sin();
            // Going up it's drawn at its cords, in swags, and gathers as it goes.
            let cord = 0.5 - 0.5 * (u * 5.0 * TAU).cos();
            let foot = lerp(0.02, HIGH - 0.12, up) - 0.30 * (1.0 - cord) * (up * PI).sin().max(0.55 * up);
            let y = lerp(HIGH, foot, v);
            let deep = (0.055 + 0.030 * v + 0.05 * up) * own;
            [lerp(x0, x1, u) + 0.030 * (u * 37.0).sin() + 0.022 * own * (a + 1.0).sin(), y.min(HIGH), BACK - 0.04 - deep * a.cos() + stir]
        }).collect()
    }).collect();
    cloth(out, id, &sheet, false, |r, i| {
        // Velvet: it's lightest where it turns away from us, and near black down in the folds.
        let a = TAU * (i as f32 + 0.5) / each as f32;
        let k = 0.5 + 0.5 * a.cos();
        let edge = a.sin().abs();
        let c = mix(mix([14, 26, 92], BLUE, k), [60, 104, 214], 0.30 * edge * edge * k);
        color(shade(c, lerp(1.0, 0.80, r as f32 / rows as f32)))
    });
}

/// How many bulbs there are, and where each hangs: three swags along the curtain.
const BULBS: usize = 24;
fn bulb(i: usize, t: f32, up: f32) -> V3 {
    let (swag, k) = (i / 8, (i % 8) as f32 / 8.0 + 0.0625);
    let (a, b) = [(-1.06f32, 0.06f32), (0.06, 1.20), (1.20, 2.40)][swag.min(2)];
    let u = k * 2.0 - 1.0;
    [lerp(a, b, k) + 0.006 * (t * 1.3 + i as f32).sin(), 1.35 + up - 0.17 * (1.0 - u * u) - 0.030, 0.83 + 0.008 * (t * 1.1 + i as f32 * 2.0).cos()]
}

/// The bulbs, each as bright as its band is, and the wire they're on.
fn bulbs(out: &mut Mesh, id: u16, level: &[f32; 8], t: f32, up: f32, small: bool) {
    for swag in 0..3 {
        let run: Vec<(V3, f32)> = (0..=if small { 4 } else { 12 }).map(|i| {
            let k = i as f32 / if small { 4.0 } else { 12.0 };
            let (a, b) = [(-1.06f32, 0.06f32), (0.06, 1.20), (1.20, 2.40)][swag];
            let u = k * 2.0 - 1.0;
            ([lerp(a, b, k), 1.36 + up - 0.17 * (1.0 - u * u), 0.835], 0.0055)
        }).collect();
        tube(out, id, &run, 4, |_| color([24, 40, 30]));
    }
    for i in 0..BULBS {
        let k = lit_by(i, level);
        let at = bulb(i, t, up);
        let c = mix([92, 48, 22], mix([255, 164, 62], [255, 240, 196], k), smooth(k * 1.4));
        out.extend(owned(blob(add(at, [0.0, -0.016, 0.0]), [0.019, 0.025, 0.019], if small { 4 } else { 8 }, c), id + 1).map(|f| Face { mat: f.mat.unlit(), ..f }));
        if !small {
            out.extend(owned(slab(add(at, [-0.009, 0.006, -0.009]), add(at, [0.009, 0.030, 0.009]), color([30, 44, 34])), id));
        }
    }
}

/// How bright a bulb is: the lowest band's in the middle of each swag, the highest at its ends.
fn lit_by(i: usize, level: &[f32; 8]) -> f32 {
    let from = ((i % 8) as f32 - 3.5).abs() as usize;
    let band = (from * 2 + i / 8 % 2).min(7);
    (0.10 + 1.05 * level[band].clamp(0.0, 1.0).powf(1.3)).min(1.0)
}

/// The laptop, `open` radians, turned `way`: what's on its lid when its back's to us, and on its screen when it isn't.
fn laptop(out: &mut Mesh, id: u16, way: f32, at: V3, screen: impl Fn(&mut Mesh, &dyn Fn(f32, f32, f32) -> V3)) {
    let x = Xf::about([0.0; 3], [0.0, way, 0.0]);
    let p = |q: V3| add(at, x.v(q));
    let from = out.len();
    // Its keys are to whoever it faces: that's -z here, as he is.
    block(out, id, [-0.19, 0.0, -0.25], [0.19, 0.014, 0.0], [120, 124, 136]);
    for r in 0..4 {
        for c in 0..10 {
            let (a, b) = (-0.165 + 0.033 * c as f32, -0.045 - 0.030 * r as f32);
            out.push(Face { id, ..quad([[a + 0.003, 0.0150, b], [a + 0.030, 0.0150, b], [a + 0.030, 0.0150, b - 0.026], [a + 0.003, 0.0150, b - 0.026]], [0.0, 1.0, 0.0], color([40, 42, 50])) });
        }
    }
    for f in &mut out[from..] {
        f.pts = f.pts.map(p);
        f.n = x.v(f.n);
        f.obj = f.pts;
    }
    // The lid leans back.
    let lean = 0.28f32;
    let on = |u: f32, v: f32, off: f32| p([u, 0.014 + v * lean.cos() + off * lean.sin(), v * lean.sin() - off * lean.cos()]);
    let (w, h) = (0.19, 0.262);
    let (front, back) = (x.v([0.0, lean.sin(), -lean.cos()]), x.v([0.0, -lean.sin(), lean.cos()]));
    let edge = color([150, 154, 166]);
    out.push(Face { id: id + 1, ..quad([on(-w, 0.0, 0.0), on(w, 0.0, 0.0), on(w, h, 0.0), on(-w, h, 0.0)], front, color([22, 22, 28])) });
    out.push(Face { id: id + 1, ..quad([on(w, 0.0, -0.010), on(-w, 0.0, -0.010), on(-w, h, -0.010), on(w, h, -0.010)], back, color([80, 84, 96]).shows(0, ON_LID, false)) });
    for (a, b) in [((-w, 0.0), (-w, h)), ((-w, h), (w, h)), ((w, h), (w, 0.0))] {
        out.push(Face { id: id + 1, ..quad([on(a.0, a.1, 0.0), on(b.0, b.1, 0.0), on(b.0, b.1, -0.010), on(a.0, a.1, -0.010)], x.v([a.0 + b.0, 1.0, 0.0]), edge) });
    }
    screen(out, &on);
}

/// The microphone and its arm: from its foot, by an elbow that's up and out, to `tip`, where the end of it he sings into is; that points `way`.
fn microphone(out: &mut Mesh, id: u16, foot: V3, tip: V3, way: V3, small: bool) {
    let n = if small { 6 } else { 14 };
    let way = live::unit(way);
    let hold = sub(tip, mul(way, 0.140));
    // From where it's held, down to the arm.
    let neck = add(hold, [0.0, -0.105, 0.0]);
    let (a, b) = arm(foot, neck);
    for (p, q) in [(foot, a), (a, b)] {
        sprung(out, id, p, q, small);
    }
    // Its joints.
    for p in [a, b] {
        lathe(out, id + 1, add(p, [0.0, 0.0, -0.030]), [0.0, 0.0, 1.0], &[(0.0, 0.0), (0.022, 0.001), (0.026, 0.006), (0.026, 0.054), (0.022, 0.059), (0.0, 0.060)], n, |r, _| color(if r == 0 || r == 4 { [196, 60, 50] } else { [70, 72, 82] }));
    }
    out.extend(owned(live::rod(b, neck, 0.010, color([70, 72, 82])), id + 1));
    // The fork it swings in.
    let side = live::unit(cross(way, [0.0, 1.0, 0.0]));
    let up = cross(side, way);
    let u = |a: f32| add(hold, add(mul(side, 0.068 * a.cos()), mul(up, 0.068 * a.sin())));
    tube(out, id + 1, &(0..=10).map(|i| (u(-PI * i as f32 / 10.0), 0.0085)).collect::<Vec<_>>(), 6, |_| color([112, 116, 128]));
    // And it: black, a ring of steel, its foam.
    lathe(out, id + 2, sub(tip, mul(way, 0.263)), way, &[(0.0, 0.0), (0.027, 0.002), (0.036, 0.010), (0.041, 0.030), (0.043, 0.05), (0.043, 0.140), (0.047, 0.143), (0.047, 0.160), (0.045, 0.163)], n, |r, _| color(match r { 0 | 1 => [52, 54, 62], 6 => [206, 172, 96], _ => [42, 42, 50] }));
    lathe(out, id + 3, sub(tip, mul(way, 0.263)), way, &[(0.045, 0.162), (0.050, 0.176), (0.053, 0.200), (0.051, 0.230), (0.041, 0.252), (0.023, 0.263), (0.0, 0.265)], n, |r, i| color(shade([34, 34, 40], 0.92 + 0.22 * chance(r as u32, 40 + i as u32))));
}

/// Where the elbow is of an arm from `foot` to `to`, and its end, as near there as it reaches; it's drawn out where that's further than it does.
fn arm(foot: V3, to: V3) -> (V3, V3) {
    let d = sub(to, foot);
    let far = live::length(d).max(0.05);
    let each = ARM.max(far * 0.515);
    let along = mul(d, 1.0 / far);
    let up = sub([0.55, 1.0, 0.25], mul(along, dot([0.55, 1.0, 0.25], along)));
    let up = live::unit(up);
    let high = (each * each - far * far / 4.0).max(0.0).sqrt();
    (add(foot, add(mul(d, 0.5), mul(up, high))), to)
}

/// Half an arm: two rods, side by side, and the spring that's to hold it up.
fn sprung(out: &mut Mesh, id: u16, a: V3, b: V3, small: bool) {
    let d = sub(b, a);
    let l = live::length(d).max(0.01);
    let d = mul(d, 1.0 / l);
    let s = live::unit(cross(d, [0.0, 0.2, 1.0]));
    for k in [1.0f32, -1.0] {
        tube(out, id, &[(add(a, mul(s, 0.016 * k)), 0.0075), (add(b, mul(s, 0.016 * k)), 0.0075)], if small { 4 } else { 7 }, |_| color([94, 98, 110]));
    }
    if small {
        return;
    }
    // The spring's as long as that leaves it.
    let (p, q) = (add(a, mul(d, 0.05)), add(a, mul(d, (l * 0.62).max(0.12))));
    let w = cross(d, s);
    let turns = 14.0;
    let coil: Vec<(V3, f32)> = (0..=84).map(|i| { let k = i as f32 / 84.0; let (sa, ca) = (TAU * turns * k).sin_cos(); (add(lerp3(p, q, k), add(mul(s, 0.013 * sa), add(mul(w, 0.013 * ca), mul(w, -0.024)))), 0.0028) }).collect();
    tube(out, id, &coil, 3, |_| color([214, 218, 228]));
}

/// A can of something, hopped so high.
fn can(out: &mut Mesh, id: u16, at: V3, hop: f32, small: bool) {
    let at = add(at, [0.0, hop, 0.0]);
    let lean = [hop * 1.6, 1.0, hop * 0.8];
    lathe(out, id, at, lean, &[(0.0, 0.0), (0.024, 0.0), (0.032, 0.010), (0.032, 0.042), (0.032, 0.072), (0.032, 0.104), (0.025, 0.114), (0.025, 0.117), (0.022, 0.112), (0.0, 0.111)], if small { 6 } else { 16 }, |r, _| color(match r { 2 | 4 => [24, 140, 150], 3 => [250, 238, 212], _ => [196, 200, 208] }));
}

// --- What's behind the curtain -----------------------------------------------------------------------------------------------------------------

/// The way to the Sun: high, over our right shoulder.
const NOON_SUN: V3 = [0.42, 0.78, -0.46];
/// The benches cut in the hill: how far off the first is and how far from one to the next, and how high each is.
const BENCH: (f32, f32, f32) = (8.6, 2.5, 1.22);
const BENCHES: usize = 5;

/// How high the ground is, that far back.
fn ground(z: f32) -> f32 {
    if z < BENCH.0 { 0.0 } else { (((z - BENCH.0) / BENCH.1).floor() + 1.0).min(BENCHES as f32) * BENCH.2 }
}

/// A hillside at noon: benches cut in it, each with a seam of coal along its face, grass on top, a way in with rails coming out of it.
fn hillside(small: bool) -> Mesh {
    let mut out = Mesh::new();
    let id = OUTSIDE;
    let n = if small { 14 } else { 44 };
    let x = |i: usize| lerp(-19.0, 24.0, i as f32 / n as f32);
    let rough = |i: usize, j: u32| (chance(i as u32, 200 + j) - 0.5) * 0.40;
    // The yard: grass, and a wide worn path up the middle of it, black with dust.
    for (k, w) in [1.09f32, 2.0, 3.2, 4.8, 6.8, 8.7].windows(2).enumerate() {
        for i in 0..n {
            let mid = (x(i) + x(i + 1)) / 2.0;
            let worn = 1.0 - span((mid - 0.5).abs(), 1.3 + 0.5 * chance(i as u32, k as u32), 1.6);
            let c = mix(mix([112, 158, 66], [140, 172, 78], chance((i + k * 60) as u32, 5)), mix([188, 156, 108], [120, 100, 78], chance((i + k * 60) as u32, 6) * 0.6), worn.max(span(w[0], 6.0, 1.5)));
            out.push(Face { id, ..quad([[x(i), 0.0, w[0]], [x(i + 1), 0.0, w[0]], [x(i + 1), 0.0, w[1]], [x(i), 0.0, w[1]]], [0.0, 1.0, 0.0], color(c)) });
        }
    }
    for j in 0..BENCHES {
        let (z, y) = (BENCH.0 + BENCH.1 * j as f32, BENCH.2 * j as f32);
        let who = j as u32;
        for i in 0..n {
            // A face of it: earth, the seam, earth. Its edges wander.
            let at = |i: usize, v: usize| -> V3 { [x(i) + rough(i, who * 9 + v as u32) * 0.6, y + BENCH.2 * [0.0, 0.26, 0.70, 1.0][v] + if v == 1 || v == 2 { rough(i, 50 + who * 7 + v as u32) * 0.35 } else { 0.0 }, z + 0.05 * v as f32 + rough(i, 90 + who * 5 + v as u32) * 0.55] };
            for v in 0..3 {
                let k = chance((i * 3 + v + j * 200) as u32, 8);
                let c = match v { 1 => mix([30, 30, 38], [84, 88, 108], k * k * k), 0 => mix([150, 112, 74], [178, 138, 92], k), _ => mix([198, 158, 102], [224, 186, 126], k) };
                out.push(Face { id: id + 1 + (v == 1) as u16, ..quad([at(i, v), at(i + 1, v), at(i + 1, v + 1), at(i, v + 1)], [0.0, 0.3, -1.0], color(c)) });
            }
            let (a, b) = (at(i, 3), at(i + 1, 3));
            let far = z + BENCH.1 + 0.5;
            let c = if j + 1 == BENCHES { mix([104, 162, 62], [132, 184, 74], chance((i + j * 50) as u32, 9)) } else { mix([214, 180, 124], [192, 154, 102], chance((i + j * 50) as u32, 9)) };
            out.push(Face { id: id + 3, ..quad([a, b, [b[0], b[1], far], [a[0], a[1], far]], [0.0, 1.0, 0.0], color(c)) });
        }
    }
    // Over the top of it it's a hill again, and three trees nobody's had the heart to cut.
    let (z, y) = (BENCH.0 + BENCH.1 * BENCHES as f32, BENCH.2 * BENCHES as f32);
    for i in 0..n {
        let up = |i: usize| y + 1.5 * (1.0 - ((x(i) - 6.0) / 15.0).powi(2)).max(0.0);
        out.push(Face { id: id + 4, ..quad([[x(i), y - 0.1, z - 0.4], [x(i + 1), y - 0.1, z - 0.4], [x(i + 1), up(i + 1), z + 6.0], [x(i), up(i), z + 6.0]], [0.0, 1.0, -0.4], color(mix([96, 154, 58], [126, 180, 70], chance(i as u32, 10)))) });
    }
    for (i, (tx, k)) in [(-4.6f32, 1.0f32), (7.4, 1.35), (9.6, 0.9)].into_iter().enumerate() {
        let at = [tx, y + 0.55, z + 2.2];
        out.extend(owned(live::rod(at, add(at, [0.1, 1.5 * k, 0.0]), 0.11, color([112, 76, 48])), id + 5));
        for (c, r) in [([0.0f32, 2.0f32, 0.0f32], 0.95f32), ([-0.65, 1.7, 0.1], 0.66), ([0.72, 1.75, -0.1], 0.70)] {
            out.extend(owned(blob(add(at, mul(c, k)), [r * k, r * k * 0.86, r * k], if small { 6 } else { 10 }, [74 + 8 * i as u8, 136, 52]), id + 6));
        }
    }
    // The way in, and its rails, out to where he'll be.
    let (gx, gz) = (2.7, BENCH.0 - 0.10);
    out.push(Face { id: id + 7, ..quad([[gx - 0.62, 0.0, gz - 0.06], [gx + 0.62, 0.0, gz - 0.06], [gx + 0.54, 1.32, gz - 0.02], [gx - 0.54, 1.32, gz - 0.02]], [0.0, 0.0, -1.0], color([14, 12, 16]).unlit()) });
    for (a, b, r) in [([gx - 0.68, 0.0, gz - 0.12], [gx - 0.58, 1.36, gz - 0.12], 0.075), ([gx + 0.68, 0.0, gz - 0.12], [gx + 0.58, 1.36, gz - 0.12], 0.075), ([gx - 0.86, 1.40, gz - 0.13], [gx + 0.86, 1.40, gz - 0.13], 0.090)] {
        out.extend(owned(live::rod(a, b, r, color([172, 122, 72])), id + 8));
    }
    let along = |k: f32| -> V3 { [lerp(gx, 1.5, smooth(k)), 0.0, lerp(gz, 1.9, k)] };
    for i in 0..if small { 8 } else { 22 } {
        let p = along(i as f32 / if small { 8.0 } else { 22.0 });
        out.extend(owned(slab(add(p, [-0.36, 0.0, -0.05]), add(p, [0.36, 0.035, 0.05]), color([128, 88, 56])), id + 9));
    }
    for side in [-0.24f32, 0.24] {
        for i in 0..8 {
            let (a, b) = (along(i as f32 / 8.0), along((i + 1) as f32 / 8.0));
            out.extend(owned(live::rod(add(a, [side, 0.055, 0.0]), add(b, [side, 0.055, 0.0]), 0.017, color([196, 200, 210])), id + 10));
        }
    }
    // A tub of it on them, heaped.
    let at = along(0.30);
    block(&mut out, id + 11, add(at, [-0.36, 0.16, -0.48]), add(at, [0.36, 0.62, 0.48]), [66, 118, 132]);
    for (dx, dz) in [(-0.30f32, -0.32f32), (0.30, -0.32), (-0.30, 0.32), (0.30, 0.32)] {
        lathe(&mut out, id + 12, add(at, [dx - 0.03, 0.17, dz]), [1.0, 0.0, 0.0], &[(0.0, 0.0), (0.11, 0.0), (0.11, 0.06), (0.0, 0.06)], 10, |_, _| color([58, 58, 66]));
    }
    for i in 0..9 {
        coal(&mut out, id + 13, add(at, [-0.22 + 0.22 * (i % 3) as f32, 0.66 + 0.06 * chance(i, 3), -0.30 + 0.30 * (i / 3) as f32]), 0.15, i + 20);
    }
    out
}

/// The den from inside, with noon behind it: everything's its own shape and next to nothing else, and what's turned to the light has an edge.
fn against(mesh: &[Face]) -> Mesh {
    // But for what would be before him: the sign, and the loudspeaker with what's on it.
    mesh.iter().filter(|f| !matches!(f.id, SIGN_IS | SIGN_CHAINS | 24..=26)).map(|f| {
        let mid = mul(f.pts.iter().fold([0.0; 3], |a, p| add(a, *p)), 0.25);
        let near = 1.0 / (1.0 + 0.9 * (BACK - mid[2]).max(0.0));
        let toward = dot(f.n, live::unit([0.0, 0.42, 0.90])).max(0.0);
        let c = mix([15, 13, 24], [34, 34, 58], f.n[1].max(0.0) * 0.6);
        let own = mix(f.mat.color, [200, 214, 240], 0.25);
        let sheer = if f.id == MOVES { 0.13 } else { 0.05 };
        Face { mat: color(mix(c, own, sheer + 0.42 * toward * near)).unlit(), ..*f }
    }).collect()
}

/// The sky over it, and what clouds there are.
fn noon_sky(s: &mut Stage) {
    let wide = s.wide();
    s.ground(Paint::Along((0.0, 0.0), (0.0, 330.0), &[(0.0, [44, 120, 214]), (0.6, [112, 184, 238]), (1.0, [196, 228, 246])]));
    for (i, (x, y, k)) in [(0.16f32, 74.0f32, 0.9f32), (0.62, 48.0, 0.7), (0.88, 112.0, 1.1)].into_iter().enumerate() {
        for (dy, c) in [(5.0, [176, 206, 232]), (0.0, [250, 252, 255])] {
            for j in 0..6 {
                let u = j as f32 / 5.0 * 2.0 - 1.0;
                let at = (x * wide + u * 56.0 * k, y + dy - 20.0 * k * (1.0 - u * u) * (0.6 + 0.6 * chance(i as u32, j)));
                s.fill(&Path::ellipse(at, (24.0 + 12.0 * (1.0 - u.abs())) * k, (15.0 + 9.0 * (1.0 - u.abs())) * k), &Map::ID, c);
            }
        }
    }
}

// --- What's painted on things ------------------------------------------------------------------------------------------------------------------

/// The one sheet it's all on, and where on it: the sign, the laptop's lid, what's on the desk, the walls' boards, the rug, a picture on the wall, how
/// good the line is, and the caller, picture by picture.
const SHEET: (usize, usize) = (1024, 1024);
const ON_SIGN: [u16; 4] = [0, 0, 768, 384];
const ON_LID: [u16; 4] = [768, 0, 256, 176];
const ON_LINE: [u16; 4] = [768, 176, 64, 48];
const ON_WAIT: [u16; 4] = [832, 176, 64, 48];
const ON_DESK: [u16; 4] = [0, 384, 512, 256];
const ON_WALL: [u16; 4] = [512, 384, 256, 256];
const ON_RUG: [u16; 4] = [768, 384, 256, 256];
const CALLS: usize = 16;
const fn on_call(i: usize) -> [u16; 4] {
    [(i % 8) as u16 * 128, 640 + (i / 8) as u16 * 96, 128, 96]
}

const BLUE: Rgb = [26, 62, 170];
const OAK: Rgb = [156, 100, 56];

static CARVED: Cast = Cast { role: "the podcast's carved letters", cuts: &[Cut::new("Rockwell", 700, NORMAL), Cut::new("Georgia", 700, NORMAL), Cut::new("Arial", 900, NORMAL)], track: 0.0 };

fn paint(go: &Go, small: bool) -> Sheet {
    let mut px = vec![[0u8; 3]; SHEET.0 * SHEET.1];
    let mut lay = |[x, y, w, h]: [u16; 4], of: &mut dyn Iterator<Item = Rgb>| {
        for (i, c) in of.take(usize::from(w) * usize::from(h)).enumerate() {
            if let Some(to) = px.get_mut((usize::from(y) + i / usize::from(w)) * SHEET.0 + usize::from(x) + i % usize::from(w)) {
                *to = c;
            }
        }
    };
    type Paints<'a> = &'a dyn Fn(&mut Stage);
    let made: [([u16; 4], Paints); 7] = [
        (ON_SIGN, &|s| sign(s, go, small)),
        (ON_LID, &|s| lid(s)),
        (ON_LINE, &|s| {
            // Four bars, and one of them lit.
            s.ground([12, 16, 26]);
            for i in 0..4 {
                let tall = 90.0 + 80.0 * i as f32;
                s.fill(&Path::rect(80.0 + 125.0 * i as f32, 400.0 - tall, 88.0, tall), &Map::ID, if i == 0 { [255, 74, 60] } else { [70, 78, 98] });
            }
        }),
        (ON_WAIT, &|s| s.ground([70, 78, 98])),
        (ON_DESK, &|s| papered(s)),
        (ON_WALL, &|s| boards(s)),
        (ON_RUG, &|s| rug(s)),
    ];
    for (r, of) in made {
        let mut s = Stage::new(usize::from(r[2]), usize::from(r[3]));
        of(&mut s);
        lay(r, &mut s.pixels().as_chunks::<4>().0.iter().map(|p| [p[2], p[1], p[0]]));
    }
    for i in 0..CALLS {
        lay(on_call(i), &mut call(i).into_iter());
    }
    live::sheet(SHEET.0, SHEET.1, px)
}

/// Wood, from end to end: its ground and its grain.
fn grained(s: &mut Stage, c: Rgb, who: u32, lines: u32) {
    let wide = s.wide();
    s.ground(Paint::Along((0.0, 0.0), (0.0, 480.0), &[(0.0, lit(c, 0.10)), (0.5, c), (1.0, lit(c, -0.16))]));
    for i in 0..lines {
        let (y, k) = (480.0 * (i as f32 + chance(who, i)) / lines as f32, chance(who, i + 90));
        let run: Vec<(f32, f32)> = (0..=16).map(|j| { let x = j as f32 / 16.0; (x * wide, y + (6.0 + 10.0 * k) * (x * (3.0 + 5.0 * k) + k * 9.0).sin()) }).collect();
        s.fill(&Path::ribbon(&run, |x| (1.5 + 5.0 * k) * (0.6 + 0.4 * (x * 9.0 + k * 7.0).sin())), &Map::ID, faint(if i % 3 == 0 { lit(c, 0.30) } else { lit(c, -0.45) }, 0.34));
    }
}

/// The sign: the song's name, cut in a slab of oak by somebody who took his time.
fn sign(s: &mut Stage, go: &Go, small: bool) {
    let wide = s.wide();
    grained(s, OAK, 3, 34);
    // A knot or two.
    for (x, y, r) in [(0.09f32, 390.0f32, 26.0f32), (0.93, 86.0, 20.0)] {
        for k in 0..4 {
            s.fill(&Path::ellipse((x * wide, y), r * (1.7 - 0.4 * k as f32), r * (1.0 - 0.22 * k as f32)), &Map::ID, faint(if k % 2 == 0 { [92, 52, 26] } else { [176, 116, 66] }, 0.7));
        }
    }
    // A line gouged all round it.
    let line = |s: &mut Stage, d: f32, c: Rgb| {
        for r in [[34.0, 34.0, wide - 68.0, 7.0], [34.0, 439.0, wide - 68.0, 7.0], [34.0, 34.0, 7.0, 412.0], [wide - 41.0, 34.0, 7.0, 412.0]] {
            s.fill(&Path::rect(r[0] + d, r[1] + d, r[2], r[3]), &Map::ID, c);
        }
    };
    line(s, 3.0, [206, 150, 96]);
    line(s, 0.0, [74, 40, 20]);
    let text = [go.title, go.artist].into_iter().map(str::trim).find(|v| !v.is_empty()).unwrap_or(t::MOTTO.t()).to_uppercase();
    let (most, tall) = (wide - 150.0, 340.0);
    // What has no spaces in it, in letters that don't mind, is broken wherever it's best.
    let letters: Vec<char> = text.chars().collect();
    let broken = |n: usize| if letters.iter().any(|c| c.is_whitespace() || (*c as u32) < 0x2e80) { text.clone() } else { letters.chunks(n).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join(" ") };
    let set = [3.0f32, 4.0, 5.0, 7.0, 9.0, 12.0, 16.0, 22.0].into_iter().map(|w| wrapped(&CARVED, &broken(w as usize), w, 0.03)).filter(|l| !l.is_empty()).map(|l| {
        let widest = l.iter().map(|w| w.wide).fold(0.1, f32::max);
        let cap = (most / widest).min(tall / (l.len() as f32 * 1.34 - 0.34)).min(150.0);
        (l, cap)
    }).max_by(|a, b| a.1.total_cmp(&b.1));
    let Some((lines, cap)) = set else { return };
    let top = 240.0 - cap * (lines.len() as f32 * 1.34 - 0.34) / 2.0;
    for (i, l) in lines.iter().enumerate() {
        let path = l.path().moved(&put((wide - l.wide * cap) / 2.0, top + cap * 1.34 * i as f32, cap, 0.0));
        // Cut in: the light's from above, so it's dark down from its top edge and bright along its lowest.
        let d = cap * 0.050;
        s.fill(&path.moved(&Map::shift(d * 0.7, d)), &Map::ID, [224, 170, 116]);
        s.fill(&path, &Map::ID, [58, 30, 14]);
        if !small {
            s.fill(&path.moved(&Map([0.996, 0.0, wide * 0.002 + d * 0.35, 0.0, 1.0, d * 0.9])), &Map::ID, Paint::Along((0.0, top), (0.0, 480.0 - top), &[(0.0, [250, 236, 204]), (1.0, [232, 208, 164])]).much(0.94));
        } else {
            s.fill(&path, &Map::ID, [246, 230, 196]);
        }
    }
}

/// A laptop's lid, and what he's stuck on it: the channel's name, a star, a pick and a flash.
fn lid(s: &mut Stage) {
    let wide = s.wide();
    s.ground(Paint::Along((0.0, 0.0), (wide, 480.0), &[(0.0, [96, 100, 112]), (0.5, [66, 70, 82]), (1.0, [50, 53, 64])]));
    let stuck = |s: &mut Stage, path: &Path, c: Rgb| {
        for (dx, dy) in [(-7.0, 0.0), (7.0, 0.0), (0.0, -7.0), (0.0, 7.0), (5.0, 5.0), (-5.0, 5.0), (5.0, -5.0), (-5.0, -5.0)] {
            s.fill(&path.moved(&Map::shift(dx, dy)), &Map::ID, CREAM);
        }
        s.fill(path, &Map::ID, c);
    };
    let mark = &logo().all;
    let [x0, y0, x1, y1] = mark.bounds();
    let k = 190.0;
    stuck(s, &mark.moved(&Map([k, 0.0, wide * 0.50 - (x0 + x1) / 2.0 * k, 0.0, k, 236.0 - (y0 + y1) / 2.0 * k])), [214, 24, 34]);
    stuck(s, &Path::star((92.0, 104.0), 58.0, 25.0, 5, 0.2), [252, 188, 32]);
    stuck(s, &Path::svg("M34 0L6 44H26L16 84L54 32H32L46 0Z").moved(&Map([1.5, 0.0, wide - 150.0, 0.0, 1.5, 300.0])), [252, 188, 32]);
    stuck(s, &Path::ribbon(&[(90.0, 420.0), (170.0, 310.0)], |_| 15.0).and(Path::ribbon(&[(106.0, 300.0), (160.0, 296.0), (206.0, 344.0)], |k| 5.0 + 20.0 * (1.0 - (k * 2.0 - 1.0).abs()))), [16, 146, 128]);
}

/// The desk's top: brown paper, printed in red with picks, lamps and drops.
fn papered(s: &mut Stage) {
    let wide = s.wide();
    s.ground([172, 132, 88]);
    let drop = &logo().drop;
    let [x0, y0, x1, y1] = drop.bounds();
    for j in 0..7 {
        for i in 0..14 {
            let (x, y) = ((i as f32 + 0.5 + 0.5 * (j % 2) as f32) * wide / 14.0, (j as f32 + 0.5) * 480.0 / 7.0);
            let c = [164, 30, 28];
            match (i + 2 * j) % 3 {
                0 => {
                    s.fill(&Path::ribbon(&[(x - 14.0, y + 20.0), (x + 10.0, y - 10.0)], |_| 6.0), &Map::ID, c);
                    s.fill(&Path::ribbon(&[(x - 9.0, y - 18.0), (x + 9.0, y - 13.0), (x + 21.0, y + 6.0)], |k| 2.0 + 8.0 * (1.0 - (k * 2.0 - 1.0).abs())), &Map::ID, c);
                }
                1 => s.fill(&drop.moved(&Map([90.0, 0.0, x - (x0 + x1) * 45.0, 0.0, 90.0, y - (y0 + y1) * 45.0])), &Map::ID, c),
                _ => {
                    s.fill(&Path::rect(x - 9.0, y - 8.0, 18.0, 20.0), &Map::ID, c);
                    s.fill(&Path::ring((x, y - 9.0), 11.0, 4.0, -PI, 0.0), &Map::ID, c);
                }
            }
        }
    }
    // Where cups have stood.
    for (x, y) in [(0.44f32, 210.0f32), (0.71, 330.0)] {
        s.fill(&Path::ring((x * wide, y), 34.0, 6.0, 0.0, TAU), &Map::ID, faint([116, 72, 40], 0.55));
    }
}

/// The walls: boards, side by side.
fn boards(s: &mut Stage) {
    let wide = s.wide();
    s.ground([98, 60, 38]);
    for i in 0..6 {
        let (x, w) = (wide * i as f32 / 6.0, wide / 6.0);
        let c = mix([112, 70, 42], [84, 50, 32], chance(i, 17));
        s.fill(&Path::rect(x + 3.0, 0.0, w - 6.0, 480.0), &Map::ID, Paint::Along((x, 0.0), (x + w, 0.0), &[(0.0, lit(c, 0.12)), (0.2, c), (1.0, lit(c, -0.2))]));
        for j in 0..5 {
            let k = chance(i * 7 + j, 23);
            let run: Vec<(f32, f32)> = (0..=8).map(|n| { let y = n as f32 / 8.0; (x + w * (0.15 + 0.7 * k) + 7.0 * (y * (5.0 + 4.0 * k) + k * 8.0).sin(), y * 480.0) }).collect();
            s.fill(&Path::ribbon(&run, |_| 2.0 + 2.5 * k), &Map::ID, faint(lit(c, -0.4), 0.5));
        }
    }
}

/// The rug: round upon round of somebody's old jumpers.
fn rug(s: &mut Stage) {
    let wide = s.wide();
    s.ground([60, 36, 26]);
    const WOOL: [Rgb; 7] = [[150, 72, 44], [214, 168, 108], [42, 104, 98], [188, 96, 48], [226, 196, 148], [92, 50, 44], [204, 140, 60]];
    for k in 0..14 {
        let r = 1.0 - k as f32 / 14.0;
        s.fill(&Path::ellipse((wide / 2.0, 240.0), wide * 0.497 * r, 238.0 * r), &Map::ID, WOOL[(k * 5 + k / 3) % 7]);
        // Its plaits.
        for i in 0..64 {
            let (sa, ca) = (TAU * i as f32 / 64.0).sin_cos();
            let (r0, r1) = (r - 0.006, r - 0.064);
            s.fill(&Path::ribbon(&[(wide * (0.5 + 0.497 * r0 * ca), 240.0 + 238.0 * r0 * sa), (wide * (0.5 + 0.497 * r1 * (ca - 0.05 * sa)), 240.0 + 238.0 * r1 * (sa + 0.05 * ca))], |_| 2.4), &Map::ID, faint([40, 24, 20], 0.35));
        }
    }
}

/// The caller, as his line has him: a picture of him small enough to count, in a room with the light behind him.
fn call(i: usize) -> Vec<Rgb> {
    let (w, h) = (128usize, 96usize);
    let back = (0..w * h).map(|j| {
        let (x, y) = ((j % w) as f32 / w as f32, (j / w) as f32 / h as f32);
        let lampish = (1.0 - ((x - 0.80).hypot((y - 0.22) * 0.8) / 0.34)).max(0.0);
        mix(mix([64, 128, 140], [34, 70, 96], y), [255, 224, 150], lampish * lampish * 0.9)
    }).collect();
    let b = i as f32;
    let mut m = dennis([0.0, -0.02, 0.0], 0.10).moved(Move::Stand, 0.0, 1.0, Detail::Hero);
    let q = &mut m.pose;
    q.jaw = [0.1, 0.9, 0.5, 1.0, 0.2, 0.8, 1.0, 0.4][i % 8];
    q.nod = -0.16 - 0.22 * f32::from(u8::from(i % 8 == 3 || i % 8 == 6));
    (q.tilt, q.yaw, q.sway) = (0.16 * (b * 1.7).sin(), 0.22 * (b * 1.1).cos(), 0.06 * (b * 0.9).sin());
    q.blink = if i % 5 == 3 { 1.0 } else { 0.0 };
    // One paw at his ear, as if that'd help.
    paws::arms_of(q, [paw([0.40, 0.74 + 0.06 * (b * 2.2).sin(), -0.20], [0.7, -1.0, 0.2], OPEN), if i % 8 < 4 { HEADPHONE } else { paw([0.30, 0.62, -0.30], DOWNISH, POINT) }]);
    let cam = looks([0.0, 0.80, -1.62], [0.0, 0.76, 0.0], 27.0).sized(w, h);
    let mut f = Frame::of(w, h, back, vec![f32::MAX; w * h], vec![0; w * h]);
    let around = [[0.90, 0.80, 0.60], [0.40, 0.55, 0.66], [0.70, 0.70, 0.74], [0.30, 0.30, 0.34], [0.3, 0.3, 0.3], [0.86, 0.92, 0.94]];
    f.draw_with(&built(&m, Level::Hero, true), &cam, 0.0, &Ctx { probe: Some(around), ..Ctx::default() }, &[None, None, None]);
    // What a bad line does: few colors, and each square of eight as near the next as it'll go.
    let c = f.c;
    (0..w * h).map(|j| {
        let (x, y) = (j % w, j / w);
        let bad = chance((x / 8 + y / 8 * 16) as u32, 60 + i as u32) < 0.10;
        let at = if bad { (y / 8 * 8 + 4) * w + x / 8 * 8 + 4 } else { y / 2 * 2 * w + x / 2 * 2 };
        c.get(at).copied().unwrap_or([0; 3]).map(|v| (v / 14).min(17) * 15)
    }).collect()
}

// --- Things with smooth sides -----------------------------------------------------------------------------------------------------------------

/// A facet between four corners in order round it, each with the way it faces, lit as if it were round.
fn facet(out: &mut Mesh, q: [(V3, V3); 4], mat: Mat, id: u16) {
    let all = q.iter().fold([0.0; 3], |a, k| add(a, k.1));
    let (lies, across) = (cross(sub(q[2].0, q[0].0), sub(q[3].0, q[1].0)), sub(q[1].0, q[0].0));
    if dot(all, all) < 1e-6 || dot(lies, lies) < 1e-16 {
        return;
    }
    let n = live::unit(all);
    let flat = sub(across, mul(n, dot(across, n)));
    let t = if dot(flat, flat) > 1e-14 { live::unit(flat) } else { live::unit(cross(n, sub(q[3].0, q[0].0))) };
    let v = cross(n, t);
    let v = if dot(v, sub(q[3].0, q[0].0)) < 0.0 { mul(v, -1.0) } else { v };
    let lean = |a: usize, b: usize, w: V3| { let m = add(q[a].1, q[b].1); dot(m, w) / dot(m, n).max(0.2) };
    let bend = [lean(1, 2, t) - lean(0, 3, t), lean(3, 2, v) - lean(0, 1, v)];
    let pts = q.map(|k| k.0);
    out.push(Face { pts, n, mat: if mat.lit { mat.bent(bend) } else { mat }, obj: pts, id });
}

/// A cloth of rows of points, a row's ends joined if it goes `round`: it faces whoever sees a row run left to right and the next one under it.
fn cloth(out: &mut Mesh, id: u16, rows: &[Vec<V3>], round: bool, mat: impl Fn(usize, usize) -> Mat) {
    let at = |r: usize, i: isize| -> V3 {
        let row = &rows[r.min(rows.len() - 1)];
        let n = row.len() as isize;
        row[if round { i.rem_euclid(n) } else { i.clamp(0, n - 1) } as usize]
    };
    if rows.len() < 2 || rows.iter().any(|r| r.len() < 2) {
        return;
    }
    let faces: Vec<Vec<(V3, V3)>> = rows.iter().enumerate().map(|(r, row)| (0..row.len() as isize).map(|i| {
        let n = cross(sub(at(r, i + 1), at(r, i - 1)), sub(at(r + 1, i), at(r.saturating_sub(1), i)));
        (at(r, i), if dot(n, n) > 1e-18 { live::unit(n) } else { [0.0; 3] })
    }).collect()).collect();
    for r in 0..rows.len() - 1 {
        let n = faces[r].len().min(faces[r + 1].len());
        for i in 0..if round { n } else { n - 1 } {
            let j = (i + 1) % n;
            facet(out, [faces[r][i], faces[r][j], faces[r + 1][j], faces[r + 1][i]], mat(r, i), id);
        }
    }
}

/// A tube along `path`, each point of it so thick, `n` round.
fn tube(out: &mut Mesh, id: u16, path: &[(V3, f32)], n: usize, mat: impl Fn(usize) -> Mat) {
    let last = path.len().saturating_sub(1);
    let mut side = [0.31f32, 0.17, 0.93];
    let rows: Vec<Vec<V3>> = path.iter().enumerate().map(|(k, (p, r))| {
        let d = sub(path[(k + 1).min(last)].0, path[k.saturating_sub(1)].0);
        let d = if dot(d, d) > 1e-14 { live::unit(d) } else { [0.0, 1.0, 0.0] };
        let mut s = sub(side, mul(d, dot(side, d)));
        if dot(s, s) < 1e-3 {
            s = cross(d, [1.0, 0.0, 0.1]);
        }
        side = live::unit(s);
        let u = cross(d, side);
        (0..n).map(|i| { let (s, c) = (TAU * i as f32 / n as f32).sin_cos(); add(*p, add(mul(side, c * r), mul(u, s * r))) }).collect()
    }).collect();
    cloth(out, id, &rows, true, |r, _| mat(r));
}

/// Something turned on a lathe about the line from `at` along `way`: rings, each so wide and so far along.
fn lathe(out: &mut Mesh, id: u16, at: V3, way: V3, rings: &[(f32, f32)], n: usize, mat: impl Fn(usize, usize) -> Mat) {
    let d = live::unit(way);
    let s = live::unit(cross(d, if d[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
    let u = cross(d, s);
    let rows: Vec<Vec<V3>> = rings.iter().map(|(r, k)| (0..n).map(|i| { let (a, c) = (TAU * i as f32 / n as f32).sin_cos(); add(add(at, mul(d, *k)), add(mul(s, c * r.max(1e-4)), mul(u, a * r.max(1e-4)))) }).collect()).collect();
    cloth(out, id, &rows, true, mat);
}

/// `mesh`, all of it one thing's.
fn owned(mesh: Mesh, id: u16) -> impl Iterator<Item = Face> {
    mesh.into_iter().map(move |f| Face { id, ..f })
}

/// A box, with its edges off.
fn block(out: &mut Mesh, id: u16, lo: V3, hi: V3, c: Rgb) {
    let r = (0..3).map(|i| hi[i] - lo[i]).fold(f32::MAX, f32::min) * 0.14;
    let ring = |y: f32, d: f32| -> Vec<V3> {
        let (x0, x1, z0, z1) = (lo[0] + d, hi[0] - d, lo[2] + d, hi[2] - d);
        [[x1 - r, y, z0], [x0 + r, y, z0], [x0, y, z0 + r], [x0, y, z1 - r], [x0 + r, y, z1], [x1 - r, y, z1], [x1, y, z1 - r], [x1, y, z0 + r]].to_vec()
    };
    let rows = [ring(hi[1], r), ring(hi[1] - r, 0.0), ring(lo[1] + r, 0.0), ring(lo[1], r)];
    for w in 0..3 {
        for i in 0..8 {
            let j = (i + 1) % 8;
            let pts = [rows[w][i], rows[w][j], rows[w + 1][j], rows[w + 1][i]];
            let mid = mul(add(lo, hi), 0.5);
            out.push(Face { id, ..quad(pts, sub(mul(add(pts[0], pts[2]), 0.5), mid), color(c)) });
        }
    }
    let top = &rows[0];
    for q in [[0, 1, 2, 7], [7, 2, 3, 6], [6, 3, 4, 5]] {
        out.push(Face { id, ..quad(q.map(|i| top[i]), [0.0, 1.0, 0.0], color(c)) });
    }
}
