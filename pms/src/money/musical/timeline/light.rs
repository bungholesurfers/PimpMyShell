//! The light's cues: in the box, the six baked layers' levels and tints (the key's direct light and its bounce, the two halves of
//! the footlights, the back wall's cracks and the sides'); in the arena, the rig's 24 spots (beams, washes, follow spots, hair
//! lights, the LED walls' spill, blinders, the chorus's backlights), which of them show in the haze, how thick it is, and the LED
//! walls. Levels: a layer's 1 is its light as baked, a spot's 1 a white face square to it as lit as it gets.

use super::super::{Led, LedShow, Light};
use super::{ms, since_beat, smooth, span, tail};
use pms_draw::solid::{Spot, V3, add, norm, sub};
use crate::lang::money as t;

type Rgb = [f32; 3];

const WHITE: Rgb = [1.0, 1.0, 1.0];
const AMBER: Rgb = [1.0, 0.70, 0.35];
const GEMM: Rgb = [0.60, 1.0, 0.15];
const VIOLET: Rgb = [0.85, 0.80, 1.0];
const GOLD: Rgb = [1.0, 0.86, 0.62];
const ICE: Rgb = [0.45, 0.80, 1.0];
const EMBER: Rgb = [1.0, 0.45, 0.20];
const TUNGSTEN: Rgb = [1.0, 0.72, 0.40];
const MAGENTA: Rgb = [1.0, 0.2, 0.8];
const CHURCH: Rgb = [0.15, 0.20, 1.0];
const PURPLE: Rgb = [0.6, 0.2, 1.0];
const DOOM: Rgb = [1.0, 0.12, 0.08];
const COOL: Rgb = [0.9, 0.95, 1.0];
const HERO: Rgb = [1.0, 0.92, 0.75];
const RED: Rgb = [1.0, 0.15, 0.1];
/// The LED walls' words: the business news's red for the warning, NOVID's lime for Jetsung's own.
const WARNING: [u8; 3] = [255, 36, 28];
const NOVID_LIME: [u8; 3] = [150, 214, 44];
const GREEN: Rgb = [0.2, 1.0, 0.25];

/// The layers, in order.
const KD: usize = 0;
const KB: usize = 1;
const FL: usize = 2;
const FR: usize = 3;
const CB: usize = 4;
const CS: usize = 5;

fn tint(c: Rgb, k: f32) -> Rgb {
    c.map(|v| v * k)
}

fn blend(a: Rgb, b: Rgb, k: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// The rig, in order (the sets' plan hangs it): B1-B8 the beams under the upstage truss, W1-W4 the washes, F1-F3 the follow
/// spots (Samuel's, Darius's, his), H1-H2 the preachers' hair lights, L1-L3 the LED walls' spill, A1-A2 the crowd's blinders,
/// X1-X2 the chorus's backlights.
use pms_livinginabox::musical::RIG;

const B1: usize = 0;
const W1: usize = 8;
const F1: usize = 12;
const F2: usize = 13;
const F3: usize = 14;
const H1: usize = 15;
const H2: usize = 16;
const L1: usize = 17;
const A1: usize = 20;
const X1: usize = 22;

/// Where the beams point (B1-B8, each by its x): fanned out over the house, up as a cathedral's vault, down on the crowd, crossed
/// over the apron, all on one point, on the vanished box's corners.
#[derive(Clone, Copy, PartialEq)]
enum Preset {
    FanOut,
    FanUp,
    DownCrowd,
    Cross,
    Focus(V3),
    Corners,
}

fn aimed(p: Preset, k: usize) -> Option<V3> {
    let x = RIG[B1 + k].at[0];
    Some(match p {
        Preset::FanOut => [3.0 * x, 12.0, -20.0],
        Preset::FanUp => [0.3 * x, 20.0, 6.0],
        Preset::DownCrowd => [x, -1.0, -5.0 - x.abs()],
        Preset::Cross => [-x, -1.0, if k.is_multiple_of(2) { -3.0 } else { -7.0 }],
        Preset::Focus(at) => at,
        Preset::Corners => match k {
            0 => [-2.75, 0.0, 5.5],
            2 => [2.75, 0.0, 5.5],
            5 => [-2.75, 0.0, 0.0],
            7 => [2.75, 0.0, 0.0],
            _ => return None,
        },
    })
}

/// The rig as it's being cued: each lamp's level, color and aim (None, its own).
struct Rig {
    level: [f32; 24],
    color: [Rgb; 24],
    aim: [Option<V3>; 24],
    edge: [Option<f32>; 24],
}

impl Rig {
    fn dark() -> Rig {
        Rig { level: [0.0; 24], color: [WHITE; 24], aim: [None; 24], edge: [None; 24] }
    }

    fn set(&mut self, k: usize, level: f32, color: Rgb) {
        self.level[k] = level;
        self.color[k] = color;
    }

    /// The beams at `level` and `color`, pointed as `preset` says (off where it points a beam nowhere), swung across by `sway`.
    fn beams(&mut self, level: f32, color: Rgb, preset: Preset, sway: Option<f32>) {
        for k in 0..8 {
            self.set(B1 + k, level, color);
            let aim = aimed(preset, k);
            if aim.is_none() {
                self.level[B1 + k] = 0.0;
            }
            self.aim[B1 + k] = aim.map(|a| add(a, [sway.unwrap_or(0.0), 0.0, 0.0]));
        }
    }

    fn spots(&self) -> Vec<Spot> {
        let mut out = Vec::with_capacity(24);
        for (k, l) in RIG.iter().enumerate() {
            let aim = self.aim[k].unwrap_or(l.aim);
            let d = sub(aim, l.at);
            let far = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            // A level is the light on what it's aimed at, so the lamp itself is brighter by how much it falls off on the way.
            let k_far = self.level[k] * (1.0 + l.fall * far * far);
            let edge = self.edge[k].unwrap_or(l.edge);
            let full = l.full.min(edge * 0.6);
            out.push(Spot {
                at: l.at,
                way: norm(d),
                rgb: self.color[k].map(|c| c * k_far),
                reach: l.reach,
                edge: edge.to_radians().cos(),
                full: full.to_radians().cos(),
                fall: l.fall,
            });
        }
        out
    }
}

/// The light at `s`: the box's layers until the turn, the arena's rig after.
pub(super) fn light(s: i64, fine: bool) -> Light {
    let t = s as f32 / 1000.0;
    if s < super::TURN {
        return Light { layers: in_the_box(s, t, fine), ..Light::default() };
    }
    let mut light = in_the_arena(s, t, fine);
    // The box's two lights (KD, KB) stay on past the turn as its walls fall, fading out between 100.0 and 100.75.
    let fade = 1.0 - span(t, 100.0, 100.75);
    if fade > 0.0 {
        light.layers[KD] = tint(WHITE, fade);
        light.layers[KB] = tint(WHITE, fade);
    }
    light
}

/// A bridge bar's flicker: one letter a 16th note, a (0) to m (1).
fn flicker(pattern: &str, t: f32, from: f32) -> f32 {
    let k = ((t - from) / 0.125).floor().max(0.0) as usize;
    let c = pattern.as_bytes()[k % pattern.len()];
    f32::from(c.saturating_sub(b'a')) / 12.0
}

/// The box's six layers at `s` (`t` in s).
fn in_the_box(s: i64, t: f32, fine: bool) -> [[f32; 3]; 6] {
    let mut l = [[0.0; 3]; 6];
    // The cold open: dark; the tube strikes once on 2.0 and catches on 2.5, its direct light alone (hard shadows, black
    // corners); then the bounces arrive, a step a half beat, the red and green creeping over the white.
    if t < 8.0 {
        let kd = if (2.0..2.05).contains(&t) {
            0.8
        } else if t >= 2.5 {
            1.0
        } else {
            0.0
        };
        const STEPS: [f32; 6] = [0.5, 0.75, 0.875, 0.94, 0.97, 1.0];
        let kb = if t < 3.0 { 0.0 } else { STEPS[(((t - 3.0) / 0.5) as usize).min(5)] };
        l[KD] = tint(WHITE, kd);
        l[KB] = tint(WHITE, kb);
        let fill = 0.15 * span(t, 4.0, 6.0);
        l[FL] = tint(AMBER, fill);
        l[FR] = tint(AMBER, fill);
        return l;
    }
    let bar = ((t / 2.0).floor() as i32) + 1;
    let in_bar = t - 2.0 * (bar - 1) as f32;
    let beat_hit = |on: &[u32], tau: f32, lag: f32| tail(since_beat(s - ms(lag), on), tau);
    // Verse 1 and verse 2: pure Cornell, a breath on beats 1 and 3 (the bounce a 16th behind), the footlights low as a front fill,
    // and a turnaround swell on some bars' last beat.
    let verse = |l: &mut [[f32; 3]; 6], turnarounds: &[i32]| {
        let breath = if fine { 1.0 + 0.05 * beat_hit(&[1, 3], 0.25, 0.0) } else { 1.0 };
        let bounce = if fine { 1.0 + 0.05 * beat_hit(&[1, 3], 0.25, 0.125) } else { 1.0 };
        l[KD] = tint(WHITE, breath);
        l[KB] = tint(WHITE, bounce);
        let swell = if turnarounds.contains(&bar) && in_bar >= 1.5 { 0.35 * (std::f32::consts::PI * (in_bar - 1.5) / 0.5).sin() } else { 0.0 };
        l[FL] = tint(AMBER, 0.15 + swell);
        l[FR] = tint(AMBER, 0.15 + swell);
    };
    match bar {
        5..=16 => verse(&mut l, &[8, 12, 16]),
        // Hook 1: showtime, the warm light swinging left and right on 1 and 3, the key hitting.
        17..=24 => {
            let kd = 1.1 + 0.2 * beat_hit(&[1, 3], 0.25, 0.0);
            let kb = if fine { 1.0 + 0.2 * beat_hit(&[1, 3], 0.25, 0.125) } else { 1.0 };
            l[KD] = tint(WHITE, kd);
            l[KB] = tint(WHITE, kb);
            let (mut fl, mut fr) = (0.5 + 0.4 * beat_hit(&[1], 0.4, 0.0), 0.5 + 0.4 * beat_hit(&[3], 0.4, 0.0));
            if bar == 24 && in_bar >= 1.5 {
                let k = 1.0 - span(in_bar, 1.5, 2.0);
                fl = 0.15 + 0.85 * k;
                fr = fl;
            }
            l[FL] = tint(AMBER, fl);
            l[FR] = tint(AMBER, fr);
        }
        25..=36 => verse(&mut l, &[28, 32]),
        // Hook 2: the key hit on every beat, the bounce pumped on 1 and 3 (the red and green flooding the room), the footlights
        // alternating; GEMM's green blipping into the key at the end of bars 42 and 44.
        37..=44 => {
            let kd = 1.1 + 0.25 * beat_hit(&[1, 2, 3, 4], 0.2, 0.0);
            let kb = 1.0 + 0.7 * beat_hit(&[1, 3], 0.3, 0.0);
            let amp = 0.4 + 0.5 * span(t, 72.0, 86.0);
            let gemm = (bar == 42 && in_bar >= 1.875) || (bar == 44 && ((0.875..1.0).contains(&in_bar) || in_bar >= 1.875));
            let key = if gemm { GEMM } else { WHITE };
            l[KD] = tint(key, kd);
            l[KB] = tint(key, kb);
            l[FL] = tint(AMBER, amp * beat_hit(&[1, 3], 0.3, 0.0));
            l[FR] = tint(AMBER, amp * beat_hit(&[2, 4], 0.3, 0.0));
        }
        // The bridge: GEMM's green creeping into the key, the light flickering on its patterns, the cracks' light coming in.
        45..=50 => {
            const BRIDGE: [(f32, f32, f32, f32, f32, &str); 6] = [
                (0.10, 1.0, 0.1, 0.10, 0.0, "mmmmmmmmmmmmmmgm"),
                (0.25, 0.95, 0.05, 0.35, 0.0, "mmlmmkmmgmmmlmkm"),
                (0.40, 0.90, 0.0, 0.60, 0.20, "mlmkmgmmlmkmamlm"),
                (0.55, 0.80, 0.0, 0.90, 0.50, "kmamlmkmgmmkamlk"),
                (0.75, 0.65, 0.0, 1.20, 1.00, "lkamkmmglkamkmmg"),
                (0.90, 0.50, 0.0, 2.00, 2.00, "amlkamlkamlk"),
            ];
            let (gemm, key, foot, cb, cs, pattern) = BRIDGE[(bar - 45) as usize];
            let from = 2.0 * (bar - 1) as f32;
            if bar == 50 && in_bar >= 1.75 {
                // The last beat's off-beat: black, a quarter of a second of nothing before the drop.
                return l;
            }
            if bar == 50 && in_bar >= 1.5 {
                // Cracks only: the box lit by nothing but the green leaking in.
                l[CB] = tint(GEMM, 2.5);
                l[CS] = tint(GEMM, 2.5);
                return l;
            }
            let k = key * flicker(pattern, t, from);
            let c = blend(WHITE, GEMM, gemm);
            l[KD] = tint(c, k);
            l[KB] = tint(c, k);
            l[FL] = tint(AMBER, foot);
            l[FR] = tint(AMBER, foot);
            l[CB] = tint(GEMM, cb);
            l[CS] = tint(GEMM, cs);
        }
        _ => verse(&mut l, &[]),
    }
    l
}

/// The arena at `s` (`t` in s): the rig, the haze and the LED walls, cued on the song's bars (AI, SI, the preachers' rises), the
/// sermon's floor (whoever has it) and the finale.
fn in_the_arena(s: i64, t: f32, fine: bool) -> Light {
    let mut rig = Rig::dark();
    let mut beams: Vec<usize> = Vec::new();
    let mut haze = 0.045;
    let mut led = Led { level: 1.0, show: LedShow::Face, tint: [0, 0, 0] };
    let on_beat = |tau: f32| tail(since_beat(s, &[1, 2, 3, 4]), tau);
    let sway = Some(1.5 * (std::f32::consts::TAU * t / 8.0).sin());
    let all_beams = |beams: &mut Vec<usize>| beams.extend(B1..B1 + 8);
    // The washes, the blinders' hit at the turn, the LED walls pulsing on the beat through the drop.
    match t {
        t if t < 116.0 => {
            let pulse = 0.75 + 0.25 * on_beat(0.3);
            led.level = if t < 108.0 { pulse } else { 1.0 };
            let ai = (100.0..102.0).contains(&t) || (108.0..110.0).contains(&t);
            let si = (102.0..104.0).contains(&t) || (110.0..112.0).contains(&t);
            let between = (104.0..108.0).contains(&t);
            if ai {
                // AI AI AI: the beams fanned out over the house, hit on the beat; the washes green and magenta by turns; the
                // pairs chasing in and out.
                let hit = if t < 101.0 { 1.0 } else { 0.55 + 0.45 * on_beat(0.3) };
                let green = (super::beats(s) as i64) % 2 == 0;
                let color = blend(WHITE, GEMM, span(t, 100.0, 102.0).max(f32::from(u8::from(t >= 108.0))));
                rig.beams(hit, color, Preset::FanOut, sway);
                if t >= 108.0 {
                    let eighth = ((t - 108.0) / 0.25) as usize % 8;
                    let pair = if eighth < 4 { eighth } else { 7 - eighth };
                    for k in 0..8 {
                        let lit = k == pair || k == 7 - pair;
                        rig.level[B1 + k] = if lit { 1.0 } else { 0.2 };
                    }
                }
                for k in 0..4 {
                    rig.set(W1 + k, 0.8, if green || t < 102.0 { GEMM } else { MAGENTA });
                }
            } else if si {
                // SI SI SI: the blinders hit, the beams rising into the cathedral, violet; the walls' matrices.
                let up = span(t, if t < 104.0 { 102.0 } else { 110.0 }, if t < 104.0 { 102.5 } else { 110.5 });
                rig.beams(0.6 + 0.4 * tail(since_beat(s, &[1, 3]), 0.3), VIOLET, if up < 1.0 { Preset::FanOut } else { Preset::FanUp }, None);
                if up < 1.0 {
                    for k in 0..8 {
                        let a = aimed(Preset::FanOut, k).unwrap_or([0.0; 3]);
                        let b = aimed(Preset::FanUp, k).unwrap_or([0.0; 3]);
                        rig.aim[B1 + k] = Some(pms_draw::solid::lerp(a, b, smooth(up)));
                    }
                }
                for k in 0..4 {
                    rig.set(W1 + k, 0.6, VIOLET);
                }
                led.show = LedShow::Matrix;
            } else if between {
                // FAKE FRAMES, IT LOVES YOU: the beams swaying white, washes green, the face pulsing.
                rig.beams(0.7, blend(WHITE, GEMM, 0.5), Preset::FanOut, sway);
                for k in 0..4 {
                    rig.set(W1 + k, 0.6, if k % 2 == 0 { GEMM } else { MAGENTA });
                }
            } else {
                // The preachers rise: the beams crossed, then the rig hitting on every beat; their follow spots and halos.
                let quarter = t >= 114.0;
                let level = if quarter { 0.3 + 0.7 * on_beat(0.12) } else { 0.8 };
                rig.beams(level, WHITE, Preset::Cross, None);
                for k in 0..4 {
                    rig.set(W1 + k, if quarter { level * 0.6 } else { 0.3 }, GEMM);
                }
                // (Samuel's all white, suit and all: lit lower, or he's one bright blank.)
                rig.set(F1, 0.62 * span(t, 112.6, 113.0), GOLD);
                rig.set(H1, 1.0 * span(t, 112.6, 113.0), ICE);
                if t >= 114.0 {
                    rig.set(F2, 0.95 * span(t, 114.2, 114.5), GOLD);
                    rig.set(H2, 1.0 * span(t, 114.2, 114.5), EMBER);
                }
                if t >= 115.5 {
                    // The wall cut to red with its warning.
                    led.show = LedShow::Words(t::SERMON_WARNING.t().to_string());
                    led.tint = WARNING;
                }
            }
            // The blinders: hit at the turn, on SI's first beats, on the jumps.
            let blind = tail(t - 100.0, 0.6).max(tail(t - 102.0, 0.4)).max(tail(t - 110.0, 0.4));
            rig.set(A1, blind, TUNGSTEN);
            rig.set(A1 + 1, blind, TUNGSTEN);
            all_beams(&mut beams);
        }
        t if t < 140.0 => sermon(s, t, &mut rig, &mut led, &mut beams),
        t => finale(s, t, &mut rig, &mut led, &mut beams, &mut haze),
    }
    // The LED walls' light on everything, as bright as they are.
    if led.level > 0.0 && led.show != LedShow::Off {
        let c = match led.show {
            LedShow::Words(_) if led.tint == NOVID_LIME => GEMM,
            LedShow::Words(_) => RED,
            LedShow::Matrix => GEMM,
            _ => WHITE,
        };
        rig.set(L1, 0.6 * led.level, c);
        rig.set(L1 + 1, 0.4 * led.level, c);
        rig.set(L1 + 2, 0.4 * led.level, c);
    }
    if !fine {
        // On a set: beams don't read; the light's in the colors and the walls.
        beams.retain(|&k| k == X1 || k == X1 + 1);
    }
    Light { layers: [[0.0; 3]; 6], spots: rig.spots(), beams, haze, led }
}

/// Who has the sermon's floor at `t`: Samuel, Darius, both, or the mice.
#[derive(Clone, Copy, PartialEq)]
enum Floor {
    Samuel,
    Darius,
    Both,
    Mice,
}

fn floor(t: f32) -> Floor {
    match t {
        t if t < 119.0 => Floor::Samuel,
        t if t < 120.0 => Floor::Mice,
        t if t < 122.0 => Floor::Darius,
        t if t < 124.0 => Floor::Mice,
        t if t < 126.0 => Floor::Samuel,
        t if t < 128.0 => Floor::Mice,
        t if t < 130.0 => Floor::Darius,
        t if t < 132.0 => Floor::Mice,
        t if t < 136.0 => Floor::Both,
        _ => Floor::Mice,
    }
}

/// The sermon, 116 to 140: the preacher with the floor bright in the dark under a church's blue vault of beams, the other dim and
/// jeering; the mice's answers lit as a crowd hit, the deacon pinned; Samuel's floor going hotter toward the red, and both at once
/// at the end of it.
fn sermon(s: i64, t: f32, rig: &mut Rig, led: &mut Led, beams: &mut Vec<usize>) {
    let bar_start = (t / 2.0).floor() * 2.0;
    let bump = 1.0 + 0.25 * tail(t - bar_start, 0.5) / 1.1;
    let breath = 1.0 + 0.1 * (std::f32::consts::TAU * (t - 116.0) / 4.0).sin();
    let hot = span(t, 124.0, 126.0);
    let vault = blend(CHURCH, PURPLE, hot);
    let doom = if t >= 132.0 { 0.3 } else { 0.0 };
    let gold = blend(GOLD, DOOM, doom);
    led.show = LedShow::Face;
    match floor(t) {
        Floor::Samuel | Floor::Darius | Floor::Both => {
            rig.beams(0.45 * breath, vault, if t >= 132.0 { Preset::Focus([4.0, 1.8, 0.9]) } else { Preset::FanUp }, None);
            let (on, off) = match floor(t) {
                Floor::Samuel => ((F1, H1, ICE), (F2, H2, EMBER)),
                _ => ((F2, H2, EMBER), (F1, H1, ICE)),
            };
            let both = floor(t) == Floor::Both;
            let on_him = if on.0 == F1 && !both { 0.72 } else { 1.1 };
            rig.set(on.0, (on_him + 0.1 * hot) * bump, gold);
            rig.set(on.1, 1.0, if on.0 == F1 { blend(ICE, DOOM, span(t, 124.0, 128.0)) } else { on.2 });
            rig.set(off.0, if both { 0.72 } else { 0.25 }, gold);
            if both {
                // Followed down off their pulpits to the front of the stage.
                let down = span(t, 133.7, 135.0);
                rig.aim[F1] = Some(pms_draw::solid::lerp([-4.0, 2.05, 1.25], [-0.56, 1.5, 0.06], down));
                rig.aim[F2] = Some(pms_draw::solid::lerp([4.0, 2.05, 1.25], [0.53, 1.4, 0.1], down));
            }
            rig.set(off.1, if both { 1.0 } else { 0.0 }, off.2);
            led.level = if (124.0..132.0).contains(&t) { 0.5 } else { 0.35 };
            beams.extend(B1..B1 + 8);
            beams.push(F1);
            beams.push(F2);
        }
        Floor::Mice => {
            // The crowd hit on the answer's first beat: blinders, beams down on the crowd, the walls white; the deacon pinned.
            let start = match t {
                t if t < 120.0 => 119.0,
                _ => bar_start,
            };
            let hit = tail(t - start, 1.2);
            rig.set(A1, hit, TUNGSTEN);
            rig.set(A1 + 1, hit, TUNGSTEN);
            rig.beams(0.8, WHITE, Preset::DownCrowd, None);
            rig.set(F1, 0.3, GOLD);
            rig.set(F2, 0.3, GOLD);
            if t - start < 1.0 {
                rig.set(F3, 1.0, COOL);
                rig.aim[F3] = Some([0.0, 0.8, 0.25]);
                rig.edge[F3] = Some(2.0);
            }
            led.level = if t - start < 0.5 { 1.0 } else { 0.8 };
            if (130.0..132.0).contains(&t) {
                led.level = 0.6 + 0.4 * tail(since_beat(s, &[1, 2, 3, 4]), 0.25);
            }
            beams.extend(B1..B1 + 8);
        }
    }
    // The walls' words: Jetsung's, as the sermon's jokes land.
    if (116.0..117.0).contains(&t) {
        led.show = LedShow::Words(t::SERMON_WARNING.t().to_string());
        led.tint = WARNING;
        led.level = 1.0;
    } else if (126.0..128.0).contains(&t) {
        led.show = LedShow::Words(t::JET_MINER.t().to_string());
        led.tint = NOVID_LIME;
        led.level = 1.0;
    } else if t >= 139.5 {
        led.show = LedShow::Words(t::JET_CUSTOMERS.t().to_string());
        led.tint = NOVID_LIME;
        led.level = 1.0;
    }
}

/// The finale, 140 to 152: the chorus line in silhouette against a white wall and its two backlights; the box rebuilt in live
/// light (a red wash where the red wall stood, a green one where the green did); IT'S OVER in red, the rig hitting; everything
/// off but his follow spot, narrowing to the glint on his shades as the walls collapse to a line and a dot; the spot swinging to
/// the late mouse; black.
fn finale(s: i64, t: f32, rig: &mut Rig, led: &mut Led, beams: &mut Vec<usize>, haze: &mut f32) {
    let hits = |s: i64| 0.4 + 0.6 * tail(since_beat(s, &[1, 2, 3, 4]), 0.25);
    match t {
        t if t < 144.0 => {
            *haze = 0.06;
            let pulse = 0.75 - 0.15 * (1.0 - tail(since_beat(s, &[1, 3]), 0.4));
            rig.set(X1, pulse, HERO);
            rig.set(X1 + 1, pulse, HERO);
            rig.beams(0.6, WHITE, Preset::FanUp, None);
            led.level = 1.0;
            beams.extend([X1, X1 + 1]);
            beams.extend(B1..B1 + 8);
        }
        t if t < 148.0 => {
            rig.set(W1, 0.9, RED);
            rig.set(W1 + 3, 0.9, GREEN);
            rig.set(W1 + 1, 0.7, WHITE);
            rig.set(W1 + 2, 0.7, WHITE);
            rig.aim[W1] = Some([-2.75, 0.0, 2.75]);
            rig.aim[W1 + 3] = Some([2.75, 0.0, 2.75]);
            rig.beams(0.8, WHITE, Preset::Corners, None);
            rig.set(F3, 0.8, COOL);
            led.level = 0.8;
            beams.extend(B1..B1 + 8);
            beams.extend([W1, W1 + 3]);
        }
        t if t < 149.5 => {
            let him = [0.0, 1.35, 2.0];
            let k = if t < 148.5 { 1.0 } else { hits(s) };
            rig.beams(k, DOOM, Preset::Focus(him), None);
            let blind = tail(t - 148.0, 0.6);
            rig.set(A1, blind, TUNGSTEN);
            rig.set(A1 + 1, blind, TUNGSTEN);
            rig.set(F3, 1.0, COOL);
            led.level = 1.0;
            beams.extend(B1..B1 + 8);
        }
        t if t < 151.0 => {
            // All off but his follow spot; it irises down to the glint on his shades.
            rig.set(F3, 1.2, COOL);
            rig.aim[F3] = Some([0.0, 1.62, 2.0]);
            rig.edge[F3] = Some(4.5 + (0.6 - 4.5) * span(t, 150.0, 151.0));
            led.level = if t < 150.0 { 0.3 } else { 0.3 * (1.0 - span(t, 150.0, 151.0)) };
            beams.push(F3);
        }
        t if t < 151.5 => {
            // The spot swings to find the late mouse, alone in the front row.
            let k = smooth(span(t, 151.0, 151.2));
            rig.set(F3, 1.0 + 2.2 * k, COOL);
            rig.aim[F3] = Some(pms_draw::solid::lerp([0.0, 1.62, 2.0], [-3.5, 0.1, -1.5], k));
            rig.edge[F3] = Some(2.6);
            led.level = 0.0;
            led.show = LedShow::Off;
            beams.push(F3);
        }
        _ => {
            led.level = 0.0;
            led.show = LedShow::Off;
            *haze = 0.0;
        }
    }
}
