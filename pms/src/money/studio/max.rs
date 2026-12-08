//! MAX BULLION in 3D, as a 1985 video would have built a loudmouth: a huge boxy head with a cut jaw, a silver pompadour swept
//! up in a faceted wave and curling over to his left, angry brows, red-rimmed eyes, a headset's boom at his mouth; a white shirt,
//! sleeves rolled to the elbow, red suspenders, a yellow power tie; chunky hands. Each arm is three boxes, from where the pose
//! puts its shoulder, elbow and hand. An archetype, not anybody's likeness; the art is ours.
//!
//! He's built from a `Body`: his pose as numbers (where each elbow and hand is, how far he leans, nods and turns his head, how
//! open his mouth is), so that one pose goes to the next a frame at a time, past it and back (show.rs's `moving`).
//!
//! In his own space: his feet at y 0, facing -z, his middle at x 0, z 0.

use super::kit::{beam, block, ided, loft, prism, quad, tri};
use super::{Arms, Mouth, Pose, Prop};
use crate::iss::solid::{Mesh, Rgb, V3, add, color, lerp, mul, norm, place, sub, turn};

pub(in crate::money) const SKIN: Rgb = [255, 196, 150];
const SKIN_DARK: Rgb = [222, 150, 112];
const SILVER: Rgb = [196, 204, 230];
const SILVER_LIGHT: Rgb = [250, 252, 255];
const SILVER_DARK: Rgb = [118, 124, 152];
const SHIRT: Rgb = [250, 250, 255];
const SHIRT_SHADE: Rgb = [206, 210, 226];
const SUSPENDERS: Rgb = [226, 24, 32];
const TIE: Rgb = [255, 216, 30];
const TIE_DARK: Rgb = [214, 160, 10];
const TROUSERS: Rgb = [60, 62, 84];
const SHOE: Rgb = [30, 26, 30];
const BROW: Rgb = [60, 52, 60];
const RIM: Rgb = [236, 50, 50];
const EYE: Rgb = [16, 12, 20];
const MOUTH: Rgb = [96, 14, 26];
const TONGUE: Rgb = [230, 90, 100];
const TEETH: Rgb = [255, 255, 250];
const HEADSET: Rgb = [28, 28, 34];
const BULL: Rgb = [236, 36, 30];
const HORN: Rgb = [255, 226, 60];
const BLADE: Rgb = [214, 222, 238];
const HANDLE: Rgb = [96, 58, 32];

/// Where his shoulders are, and the top of his neck (where his head turns).
const SHOULDER: V3 = [0.3, 1.26, 0.0];
const NECK: V3 = [0.0, 1.36, 0.0];
/// The middle of his face, from the top of his neck: between his eyes, on its front.
const FACE: V3 = [0.0, 0.24, -0.21];
/// Where he bends when he leans: his belt.
const BELT: V3 = [0.0, 0.78, 0.0];

/// An arm: where its elbow and its hand are.
type Arm = (V3, V3);

/// His pose as numbers, for going from one to the next: where his elbows and hands are (left then right, as the front camera
/// sees them), how far each hand's finger is out, how far he leans (in steps of about 4 cm) and nods (a step a nod), his head
/// turned (radians, to his left), how high he's bounced (m), his mouth, and what's in his hand.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::money) struct Body {
    pub arms: [Arm; 2],
    pub point: [f32; 2],
    pub lean: f32,
    pub nod: f32,
    pub turn: f32,
    pub bounce: f32,
    pub mouth: MouthShape,
    pub prop: Prop,
}

/// A mouth as numbers: the top and bottom of its dark, how wide it is at each (half, from the middle), and how much of each of
/// its insides shows: the top teeth (yelling), the tongue, and the grin's whole row.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::money) struct MouthShape {
    pub top: f32,
    pub bottom: f32,
    pub wide_top: f32,
    pub wide_bottom: f32,
    pub teeth: f32,
    pub tongue: f32,
    pub grin: f32,
}

impl MouthShape {
    pub fn of(mouth: Mouth) -> MouthShape {
        let m = |top, bottom, wide_top, wide_bottom, teeth, tongue, grin| MouthShape { top, bottom, wide_top, wide_bottom, teeth, tongue, grin };
        match mouth {
            Mouth::Shut => m(0.09, 0.065, 0.09, 0.09, 0.0, 0.0, 0.0),
            Mouth::Talk => m(0.12, 0.045, 0.095, 0.09, 0.0, 0.3, 0.0),
            Mouth::Yell => m(0.165, 0.012, 0.13, 0.095, 1.0, 1.0, 0.0),
            Mouth::Grin => m(0.15, 0.05, 0.155, 0.1, 0.0, 0.0, 1.0),
        }
    }

    fn mix(a: &MouthShape, b: &MouthShape, k: f32) -> MouthShape {
        let l = |x: f32, y: f32| x + (y - x) * k;
        let top = l(a.top, b.top);
        MouthShape {
            top,
            bottom: l(a.bottom, b.bottom).min(top - 0.012),
            wide_top: l(a.wide_top, b.wide_top),
            wide_bottom: l(a.wide_bottom, b.wide_bottom),
            teeth: l(a.teeth, b.teeth).clamp(0.0, 1.0),
            tongue: l(a.tongue, b.tongue).clamp(0.0, 1.0),
            grin: l(a.grin, b.grin).clamp(0.0, 1.0),
        }
    }
}

impl Body {
    /// `pose` as numbers; `smack_at` is where the hand that smacks comes down, in his own space.
    pub fn of(pose: &Pose, smack_at: V3) -> Body {
        let (mut sides, points) = arms(pose.arms);
        let lean = f32::from(pose.lean);
        if matches!(pose.arms, Arms::Smack) {
            let (roll, step) = lean_of(lean);
            // Back from his leant space to where it has to land, so that leaning doesn't miss the button.
            let target = add(turn(sub(sub(smack_at, [step, 0.0, 0.0]), BELT), [0.0, 0.0, -roll]), BELT);
            sides[1].1 = target;
            sides[1].0 = lerp(add(SHOULDER, [0.12, -0.08, 0.0]), target, 0.42);
        }
        let point = [f32::from(u8::from(points == Some(0))), f32::from(u8::from(points == Some(1)))];
        Body { arms: sides, point, lean, nod: f32::from(pose.nod), turn: 0.0, bounce: 0.0, mouth: MouthShape::of(pose.mouth), prop: pose.prop }
    }

    /// From `a` toward `b`: his arms (and what's in his hand) `arms` of the way, his mouth `mouth` of it, and his lean, nod and
    /// head `lean` of it. Past 1 is past `b`: an overshoot, for a pose that lands.
    pub fn mix(a: &Body, b: &Body, arms: f32, mouth: f32, lean: f32) -> Body {
        let l = |x: f32, y: f32, k: f32| x + (y - x) * k;
        let arm = |i: usize| (lerp(a.arms[i].0, b.arms[i].0, arms), lerp(a.arms[i].1, b.arms[i].1, arms));
        Body {
            arms: [arm(0), arm(1)],
            point: [l(a.point[0], b.point[0], arms.min(1.0)), l(a.point[1], b.point[1], arms.min(1.0))],
            lean: l(a.lean, b.lean, lean),
            nod: l(a.nod, b.nod, lean),
            turn: l(a.turn, b.turn, lean),
            bounce: l(a.bounce, b.bounce, lean),
            mouth: MouthShape::mix(&a.mouth, &b.mouth, mouth.clamp(0.0, 1.0)),
            prop: if arms >= 0.5 { b.prop } else { a.prop },
        }
    }
}

/// Where his elbows and hands are, left then right as the front camera sees them (his right, then his left), for each pose; in
/// his own space. The last says which hand points, if one does.
fn arms(arms: Arms) -> ([Arm; 2], Option<usize>) {
    let mirror = |(e, h): Arm| ([-e[0], e[1], e[2]], [-h[0], h[1], h[2]]);
    let down: Arm = ([-0.4, 1.06, -0.14], [-0.36, 1.04, -0.46]);
    match arms {
        Arms::Up => {
            let up = ([-0.5, 1.5, -0.06], [-0.56, 1.8, -0.1]);
            ([up, mirror(up)], None)
        }
        Arms::PointYou => ([([-0.46, 1.1, -0.15], [-0.33, 1.04, -0.46]), ([0.36, 1.22, -0.32], [0.2, 1.36, -0.8])], Some(1)),
        Arms::PointLeft => ([([-0.55, 1.3, -0.1], [-0.78, 1.36, -0.22]), mirror(down)], Some(0)),
        Arms::Smack => ([([-0.48, 1.46, -0.06], [-0.5, 1.68, -0.06]), ([0.48, 1.14, -0.14], [0.52, 1.1, -0.52])], None),
        Arms::WindUp => ([([-0.41, 1.14, -0.2], [-0.26, 1.16, -0.4]), ([0.47, 1.52, 0.06], [0.36, 1.82, 0.16])], None),
        Arms::Wide => {
            let wide = ([-0.55, 1.32, -0.06], [-0.8, 1.48, -0.16]);
            ([wide, mirror(wide)], None)
        }
        Arms::Cross => ([([-0.36, 1.08, -0.2], [0.17, 1.13, -0.27]), ([0.36, 1.1, -0.21], [-0.17, 1.16, -0.29])], None),
        Arms::Chop => ([down, ([0.48, 1.48, -0.1], [0.44, 1.74, -0.16])], None),
        Arms::Ear => ([down, ([0.45, 1.24, -0.1], [0.31, 1.56, -0.06])], None),
        Arms::Shrug => {
            let shrug = ([-0.5, 1.13, -0.1], [-0.6, 1.3, -0.27]);
            ([shrug, mirror(shrug)], None)
        }
    }
}

/// How far he leans (`lean`, in the stand-in's units, about 4 cm each), as a turn about his belt and a step sideways.
fn lean_of(lean: f32) -> (f32, f32) {
    (-lean * 0.05, lean * 0.044)
}

/// His upper body's point `p` (his own space), leant and bounced as `body` has him.
fn leant(body: &Body, p: V3) -> V3 {
    let (roll, step) = lean_of(body.lean);
    add(add(turn(sub(p, BELT), [0.0, 0.0, roll]), BELT), [step, body.bounce, 0.0])
}

/// How his head's turned: down for a nod, and round to his left.
fn head_turn(body: &Body) -> V3 {
    [body.nod * 0.03, -body.turn, 0.0]
}

/// Where the middle of his face is, in his own space, and the middle of his head.
pub(super) fn face_at(body: &Body) -> (V3, V3) {
    let t = head_turn(body);
    (leant(body, add(NECK, turn(FACE, t))), leant(body, add(NECK, turn([0.0, 0.24, 0.0], t))))
}

/// His head, from the top of his neck: the head itself, ears, brows, eyes, nose, mouth, headset and the pompadour.
fn head(mouth: &MouthShape) -> Mesh {
    let skin = color(SKIN);
    let unlit = |c: Rgb| color(c).unlit();
    // Boxy, a jaw cut at its corners: the outline from the front, 0.44 across and 0.48 tall.
    let mut h = prism(&[(-0.22, 0.17), (-0.15, 0.0), (0.15, 0.0), (0.22, 0.17), (0.22, 0.48), (-0.22, 0.48)], -0.21, 0.21, skin, skin, skin);
    for (a, b) in [(-0.255, -0.22), (0.22, 0.255)] {
        h.extend(block([a, 0.17, -0.04], [b, 0.3, 0.05], color(SKIN_DARK)));
    }
    // Brows down, in toward the nose: he's never calm.
    for x in [-1.0f32, 1.0] {
        h.extend(beam([0.19 * x, 0.34, -0.215], [0.045 * x, 0.3, -0.215], 0.045, 0.02, [0.0, 0.0, -1.0], color(BROW)));
    }
    // Red-rimmed eyes.
    for x in [-1.0f32, 1.0] {
        let (a, b) = ((0.04 * x).min(0.18 * x), (0.04 * x).max(0.18 * x));
        h.extend(block([a, 0.195, -0.222], [b, 0.285, -0.205], unlit(RIM)));
        let (c, d) = ((0.075 * x).min(0.145 * x), (0.075 * x).max(0.145 * x));
        h.extend(block([c, 0.21, -0.23], [d, 0.27, -0.22], unlit(EYE)));
    }
    // The nose: a wedge.
    let (a, b, c, d) = ([-0.035, 0.21, -0.21], [0.035, 0.21, -0.21], [0.035, 0.1, -0.21], [-0.035, 0.1, -0.21]);
    let (e, f) = ([-0.035, 0.1, -0.27], [0.035, 0.1, -0.27]);
    let inside = [0.0, 0.14, -0.22];
    let nose = color(SKIN_DARK);
    h.push(quad([a, b, f, e], inside, skin));
    h.push(quad([d, c, f, e], inside, nose));
    h.push(tri(a, e, d, inside, nose));
    h.push(tri(b, f, c, inside, nose));
    // The mouth, as open as it is: its dark, and what shows in it.
    let z = (-0.222, -0.208);
    let m = mouth;
    let (top, bottom, wt, wb) = (m.top, m.bottom, m.wide_top, m.wide_bottom);
    h.extend(prism(&[(-wt, top), (wt, top), (wb, bottom), (-wb, bottom)], z.0, z.1, unlit(MOUTH), unlit(MOUTH), unlit(MOUTH)));
    let room = top - bottom;
    if m.teeth > 0.05 && room > 0.04 {
        h.extend(block([-(wt - 0.02), top - 0.03 * m.teeth, -0.226], [wt - 0.02, top - 0.005, -0.21], unlit(TEETH)));
    }
    if m.tongue > 0.05 && room > 0.05 {
        h.extend(block([-0.06, bottom + 0.005, -0.226], [0.06, bottom + 0.005 + 0.045 * m.tongue, -0.21], unlit(TONGUE)));
    }
    if m.grin > 0.05 && room > 0.03 {
        let (gt, gb) = (top - 0.005, top - 0.005 - (room - 0.01).min(0.045) * m.grin);
        let gw = |y: f32| wb + (wt - wb) * (y - bottom) / room - 0.015;
        h.extend(prism(&[(-gw(gt), gt), (gw(gt), gt), (gw(gb), gb), (-gw(gb), gb)], -0.226, -0.21, unlit(TEETH), unlit(TEETH), unlit(TEETH)));
    }
    // The headset: the earpiece at his left ear, its boom to his mouth, the mic at its end.
    h.extend(block([0.215, 0.16, -0.06], [0.27, 0.31, 0.07], color(HEADSET)));
    h.extend(beam([0.25, 0.19, -0.06], [0.14, 0.09, -0.235], 0.022, 0.022, [0.0, 1.0, 0.0], color(HEADSET)));
    h.extend(block([0.1, 0.065, -0.255], [0.15, 0.11, -0.225], color(HEADSET)));
    h.extend(pompadour());
    h
}

/// The pompadour: silver, big, a wave swept up and back off his forehead, faceted; its front curling over to his left; a light
/// streak along its crest; darker at his temples and the back of his head.
fn pompadour() -> Mesh {
    let (silver, dark, light) = (color(SILVER), color(SILVER_DARK), color(SILVER_LIGHT).unlit());
    // The wave, through outlines of it from the side across him: each where it is across, how low it starts (down his temples
    // at the sides), how far out its front comes, and how high it goes. Wider than his head, and rounded: low at his right
    // temple, highest a little left of the middle, and out past his left temple, where it overhangs, its underside in shadow.
    let sections = [
        (-0.272, 0.32, -0.17, 0.48),
        (-0.23, 0.4, -0.215, 0.6),
        (-0.11, 0.44, -0.24, 0.7),
        (0.05, 0.44, -0.275, 0.755),
        (0.2, 0.44, -0.3, 0.735),
        (0.3, 0.4, -0.28, 0.65),
        (0.322, 0.38, -0.225, 0.54),
    ];
    let outline = |low: f32, fz: f32, top: f32| {
        let up = |k: f32| low + k * (top - low);
        [(-0.21, low), (fz, up(0.25)), (fz + 0.02, up(0.7)), (fz + 0.11, top), (0.03, top - 0.025), (0.17, top - 0.1), (0.235, low + 0.04)]
    };
    let rings: Vec<Vec<V3>> = sections.iter().map(|&(x, low, fz, top)| outline(low, fz, top).iter().map(|(z, y)| [x, *y, *z]).collect()).collect();
    let mut m = loft(&rings, dark, silver);
    // Light along its crest, and a streak up across its front the way it's swept.
    for w in rings.windows(2).skip(1).take(4) {
        m.extend(beam(add(w[0][3], [0.0, 0.01, -0.012]), add(w[1][3], [0.0, 0.01, -0.012]), 0.026, 0.02, [0.0, 0.5, -1.0], light));
    }
    let (a, b) = (lerp(rings[1][1], rings[1][2], 0.5), lerp(rings[4][2], rings[4][3], 0.5));
    m.extend(beam(add(a, [0.0, 0.0, -0.014]), add(b, [0.0, 0.0, -0.014]), 0.026, 0.02, [0.0, 0.3, -1.0], light));
    // The back of his head and his temples: these 2 mm proud of it, or where they meet, a face of each in one plane, the two
    // fight over every pixel (the graphics card's rounding shows it in stripes).
    m.extend(block([-0.235, 0.12, 0.13], [0.235, 0.52, 0.235], silver));
    for x in [-1.0f32, 1.0] {
        let (a, b) = ((0.215 * x).min(0.237 * x), (0.215 * x).max(0.237 * x));
        m.extend(block([a, 0.3, -0.12], [b, 0.5, 0.2], dark));
    }
    m
}

/// An arm from `shoulder`: the shirt to the elbow, the sleeve rolled there, the forearm, the hand, and its finger as far out as
/// `point` (0 to 1).
fn arm(shoulder: V3, (elbow, hand): Arm, point: f32) -> Mesh {
    let fwd = [0.0, 0.0, -1.0];
    let mut m = beam(shoulder, elbow, 0.14, 0.14, fwd, color(SHIRT));
    let cuff = lerp(elbow, hand, 0.16);
    m.extend(beam(lerp(elbow, hand, -0.04), cuff, 0.16, 0.16, fwd, color(SHIRT_SHADE)));
    m.extend(beam(cuff, hand, 0.1, 0.1, fwd, color(SKIN)));
    let along = norm(sub(hand, elbow));
    m.extend(beam(sub(hand, mul(along, 0.02)), add(hand, mul(along, 0.09)), 0.12, 0.08, [0.0, 1.0, 0.0], color(SKIN)));
    if point > 0.1 {
        m.extend(beam(add(hand, mul(along, 0.08)), add(hand, mul(along, 0.08 + 0.1 * point.min(1.0))), 0.04, 0.04, [0.0, 1.0, 0.0], color(SKIN)));
    }
    m
}

/// What's in his hand at `hand`, the arm coming from `elbow`: the bull, or the cleaver.
fn prop(prop: Prop, elbow: V3, hand: V3) -> Mesh {
    let along = norm(sub(hand, elbow));
    match prop {
        Prop::None => Vec::new(),
        Prop::Bull => {
            let mut bull = block([-0.17, -0.06, -0.09], [0.1, 0.09, 0.09], color(BULL));
            bull.extend(block([0.07, 0.0, -0.075], [0.21, 0.14, 0.075], color(BULL)));
            for z in [-1.0f32, 1.0] {
                bull.extend(beam([0.15, 0.13, 0.05 * z], [0.18, 0.21, 0.12 * z], 0.035, 0.035, [1.0, 0.0, 0.0], color(HORN)));
            }
            place(&bull, [1.0; 3], [0.3, 0.6, 0.2], add(hand, mul(along, 0.1)))
        }
        Prop::Cleaver => {
            let grip = add(hand, mul(along, 0.04));
            let mut m = beam(sub(grip, [0.0, 0.07, 0.0]), add(grip, [0.0, 0.1, 0.0]), 0.04, 0.04, [0.0, 0.0, -1.0], color(HANDLE));
            m.extend(block([grip[0] - 0.012, grip[1] + 0.1, grip[2] - 0.02], [grip[0] + 0.012, grip[1] + 0.32, grip[2] + 0.17], color(BLADE)));
            m.extend(block([grip[0] - 0.014, grip[1] + 0.1, grip[2] - 0.035], [grip[0] + 0.014, grip[1] + 0.32, grip[2] - 0.02], color([255, 255, 255]).unlit()));
            m
        }
    }
}

/// Max, as `body` has him, in his own space, every face of him `id` (for the outline round him).
pub(super) fn figure(body: &Body, id: u16) -> Mesh {
    let mut lower = Vec::new();
    // His legs, belt and shoes: only the cameras behind and below see them.
    for x in [-1.0f32, 1.0] {
        let (a, b) = ((0.03 * x).min(0.19 * x), (0.03 * x).max(0.19 * x));
        lower.extend(block([a, 0.08, -0.09], [b, 0.8, 0.09], color(TROUSERS)));
        lower.extend(block([a - 0.01, 0.0, -0.17], [b + 0.01, 0.08, 0.1], color(SHOE)));
    }
    let mut upper = block([-0.26, 0.74, -0.155], [0.26, 0.81, 0.155], color(SHOE));
    // His shirt: wider at the shoulders than the belt.
    let shirt = color(SHIRT);
    upper.extend(prism(&[(-0.25, 0.8), (0.25, 0.8), (0.31, 1.22), (0.27, 1.32), (-0.27, 1.32), (-0.31, 1.22)], -0.15, 0.15, shirt, shirt, shirt));
    // The suspenders: up his front, over his shoulders, and down his back in a Y.
    let red = color(SUSPENDERS);
    for x in [-1.0f32, 1.0] {
        upper.extend(beam([0.13 * x, 0.8, -0.158], [0.16 * x, 1.32, -0.158], 0.06, 0.012, [0.0, 0.0, -1.0], red));
        upper.extend(beam([0.16 * x, 1.325, -0.16], [0.16 * x, 1.325, 0.16], 0.06, 0.012, [0.0, 1.0, 0.0], red));
        upper.extend(beam([0.16 * x, 1.32, 0.158], [0.0, 1.0, 0.158], 0.06, 0.012, [0.0, 0.0, 1.0], red));
    }
    upper.extend(beam([0.0, 1.0, 0.158], [0.0, 0.8, 0.158], 0.06, 0.012, [0.0, 0.0, 1.0], red));
    // The collar, and the tie: its knot and its blade.
    for x in [-1.0f32, 1.0] {
        upper.push(tri([0.0, 1.27, -0.152], [0.12 * x, 1.33, -0.152], [0.1 * x, 1.24, -0.155], [0.0, 1.3, 0.0], color(SHIRT_SHADE)));
    }
    upper.extend(block([-0.04, 1.235, -0.17], [0.04, 1.3, -0.15], color(TIE_DARK)));
    let tie = color(TIE);
    upper.extend(prism(&[(-0.035, 1.24), (0.035, 1.24), (0.06, 0.97), (0.0, 0.91), (-0.06, 0.97)], -0.166, -0.152, tie, tie, tie));
    upper.extend(block([-0.08, 1.3, -0.08], [0.08, 1.4, 0.08], color(SKIN_DARK)));
    upper.extend(place(&head(&body.mouth), [1.0; 3], head_turn(body), NECK));
    let sides = body.arms;
    for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let shoulder = [SHOULDER[0] * side, SHOULDER[1], SHOULDER[2]];
        upper.extend(arm(shoulder, sides[i], body.point[i]));
    }
    upper.extend(prop(body.prop, sides[1].0, sides[1].1));
    let (roll, step) = lean_of(body.lean);
    let upper = place(&place(&upper, [1.0; 3], [0.0; 3], mul(BELT, -1.0)), [1.0; 3], [0.0, 0.0, roll], add(BELT, [step, body.bounce, 0.0]));
    lower.extend(upper);
    ided(lower, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pose_builds_and_his_face_is_where_it_says() {
        for arms in [Arms::Up, Arms::PointYou, Arms::PointLeft, Arms::Smack, Arms::WindUp, Arms::Wide, Arms::Cross, Arms::Chop, Arms::Ear, Arms::Shrug] {
            for mouth in [Mouth::Shut, Mouth::Talk, Mouth::Yell, Mouth::Grin] {
                let pose = Pose { lean: 1, ..Pose::of(arms, mouth) };
                let m = figure(&Body::of(&pose, [0.5, 1.1, -0.5]), 1);
                assert!(m.len() > 100 && m.iter().all(|f| f.id == 1));
            }
        }
        let body = |pose: Pose| Body::of(&pose, [0.5, 1.1, -0.5]);
        let (face, head) = face_at(&body(Pose::of(Arms::Up, Mouth::Yell)));
        assert!((face[1] - 1.6).abs() < 0.01 && face[2] < head[2], "{face:?} {head:?}");
        let (leant, _) = face_at(&body(Pose { lean: 1, ..Pose::of(Arms::Up, Mouth::Yell) }));
        assert!(leant[0] > 0.05, "leaning, his face goes with him");
    }

    #[test]
    fn a_pose_goes_to_the_next_through_every_one_between() {
        let body = |pose: Pose| Body::of(&pose, [0.5, 1.1, -0.5]);
        let (a, b) = (body(Pose::of(Arms::Cross, Mouth::Shut)), body(Pose::of(Arms::Up, Mouth::Yell)));
        let near = |x: &Body, y: &Body| (0..2).all(|i| (0..3).all(|j| (x.arms[i].1[j] - y.arms[i].1[j]).abs() < 1e-5)) && (x.mouth.top - y.mouth.top).abs() < 1e-5 && (x.mouth.bottom - y.mouth.bottom).abs() < 1e-5;
        assert!(near(&Body::mix(&a, &b, 0.0, 0.0, 0.0), &a));
        assert!(near(&Body::mix(&a, &b, 1.0, 1.0, 1.0), &b));
        let half = Body::mix(&a, &b, 0.5, 0.5, 0.5);
        let y = |b: &Body| b.arms[0].1[1];
        assert!(y(&a) < y(&half) && y(&half) < y(&b), "his hand halfway up");
        assert!(y(&Body::mix(&a, &b, 1.1, 1.0, 1.0)) > y(&b), "and past it, for the overshoot");
        assert!(half.mouth.top > a.mouth.top && half.mouth.top < b.mouth.top);
        // Every mouth between two builds.
        for k in 0..=10 {
            assert!(figure(&Body::mix(&a, &b, 1.0, k as f32 / 10.0, 1.0), 1).len() > 100);
        }
    }
}
