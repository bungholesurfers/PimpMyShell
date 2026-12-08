//! The room as a graphics card traces it (pms-novideo-gpu): the same room, the same paths and the same rounds as `render`'s,
//! in WGSL (trace.wgsl), each texel's look and each pixel's paths a thread of the card's. What the shader knows of the room
//! it's told here, from this crate's own numbers (`constants`), never written twice; what's found by tracing ahead of it, the
//! caustics, is found on the processor, as `render` finds them, and handed over. The teapot's met by the card's ray tracing
//! cores where it has them (a ray query, pot_query.wgsl), or by walking its tree where it hasn't (pot_tree.wgsl).
//!
//! It isn't the same to the byte as the processor's: the card's numbers are 32-bit, and its dice are its own. It's the same
//! room, as bright, its paths as many a round.

use super::*;

/// The tracer: what both kinds share, and the teapot met by a ray query or by walking its tree. `source` puts them together.
pub const SHADER: &str = include_str!("trace.wgsl");
pub const POT_BY_QUERY: &str = include_str!("pot_query.wgsl");
pub const POT_BY_TREE: &str = include_str!("pot_tree.wgsl");

/// How many rounds the card takes at least (each as `render`'s: a look more at every texel, `PHOTO_PATHS_A_ROUND` paths more
/// through every pixel): its quality wanted, more than the processor's (`crate::ROUNDS`), as it's so much quicker.
pub const ROUNDS: usize = 16;

/// How many texels a group of the card's threads takes, a thread for each of a look's paths; and how many of the photograph's
/// pixels, a thread for each of its paths a round. Each group a whole number of 32 threads, as the card runs them together.
pub const TEXELS_A_GROUP: usize = 4;
pub const PIXELS_A_GROUP: usize = 16;

/// The room as the shader's told it: its numbers, and what its buffers hold.
pub struct ForGpu {
    /// WGSL: the room's numbers, as constants, and as functions that pick one of a few (a wall, a side, a bar of PTV's).
    pub constants: String,
    /// Every triangle of the room's solid things, the teapot's first (in its tree's order), then the rest's (`solid_tris`), then
    /// the front wall's picture light's: each its first corner and its two edges from it, four numbers each, the fourth of the
    /// first what it is (`solid_met` in trace.wgsl: its kind, and a picture light's wall, times 256), for the shader. And each
    /// lot's corners, three a triangle, for the card's acceleration structures, and how many triangles before each lot.
    pub tris: Vec<[f32; 4]>,
    pub corners: [Vec<[f32; 3]>; 3],
    pub firsts: [u32; 3],
    /// Its tree, each node as the shader's `Node` has it: its least corner and its first, its most corner and how many, its
    /// second and the axis it's split along, and two words of nothing.
    pub nodes: Vec<u32>,
    /// What the balls throw onto the room's sides: each side's cells, three numbers each (`side`'s `offset` says where its start).
    pub caustics: Vec<f32>,
    /// The TV's screen's cells: each where it is, then its light; and how bright they are, each added to those before it.
    pub glows: Vec<[f32; 4]>,
    pub dealt: Vec<f32>,
    /// Lena, as each of her pixels gives back light.
    pub lena: Vec<[f32; 4]>,
    /// The room itself, for the processor to race the card on (`race`).
    scene: Scene,
}

impl ForGpu {
    /// The processor racing the card: the room traced as the processor traces it, on `threads` threads, till `progress.stop`
    /// says (lib.rs's `race`), each thread told which it is by `pin` as it starts. Only `progress` says how far it got, and the
    /// rays it took.
    pub fn race(&self, threads: usize, progress: &Progress, pin: &(dyn Fn(usize) + Sync)) {
        super::race(&self.scene, threads, progress, pin);
    }
}

/// The boxes and picture lights by their shapes, for `meet` on a card whose ray tracing cores don't trace.
const SOLIDS_BY_SHAPES: &str = include_str!("solids_by_shapes.wgsl");
/// What `meet` asks past the balls: the teapot's tree, or every solid thing through the ray tracing cores.
const POT_AFTER: &str = "    let t = pot(o, d, best.along, any);\n    if (t.w > 0.0) {\n        best = matte(t.w, select(t.xyz, -t.xyz, dot(t.xyz, d) > 0.0), POT);\n    }\n";
const SOLIDS_AFTER: &str = "    let solid = solids(o, d, best.along, any);\n    if (solid.hit) {\n        best = solid;\n    }\n";
/// Where in trace.wgsl's `meet` they go.
const BEFORE_THE_BALLS: &str = "    // {solids before the balls}\n";
const AFTER_THE_BALLS: &str = "    // {solids after the balls}\n";

/// The shader, whole: the card's ray queries (`query`) or the tree. On a card whose ray tracing cores don't trace, the boxes and
/// picture lights are met by their shapes in `meet` itself, as they always were (in a function of their own, the card's compiler
/// made them half as quick); with the cores, everything solid is one query.
pub fn source(query: bool, constants: &str) -> String {
    let (enable, pot, before, after) = if query { ("enable wgpu_ray_query;\n", POT_BY_QUERY, "", SOLIDS_AFTER) } else { ("", POT_BY_TREE, SOLIDS_BY_SHAPES, POT_AFTER) };
    // Its lines as Git on Windows checks them out end in \r\n: the markers are found in it with \n's.
    let shader = SHADER.replace("\r\n", "\n").replace(BEFORE_THE_BALLS, before).replace(AFTER_THE_BALLS, after);
    format!("{enable}{constants}\n{pot}\n{shader}")
}

/// Lena as the walls show her, as sRGB bytes (`lena_rgb`'s, which the TIFF's reader hands over), as each of her pixels gives
/// back light. None for anything not as long as she is.
pub fn lena_of_shown(shown: &[u8]) -> Option<Vec<V>> {
    (shown.len() == LENA_PIXELS * LENA_PIXELS * 3).then(|| shown.chunks(3).map(|p| [0, 1, 2].map(|c| f64::from(cube::light(f32::from(p[c]))) * PRINT)).collect())
}

/// The room with Lena as `shown` has her, for the card: its caustics found first (`progress` counting their photons).
pub fn scene(shown: &[u8], progress: &Progress) -> Result<ForGpu, String> {
    let lena = lena_of_shown(shown).ok_or_else(|| format!("Lena of {} bytes, not {}", shown.len(), LENA_PIXELS * LENA_PIXELS * 3))?;
    let patches = patches(TEAPOT)?;
    let scene = Scene::new(Tree::of(teapot(&patches, CUTS)), lena);
    let scene = Scene { caustics: caustics(&scene, progress), ..scene };
    progress.photons.store(PHOTONS, Ordering::Relaxed);
    // The teapot's, then the rest of the solid things', then the front wall's picture light's: each with what it is.
    let pot: Vec<([V; 3], u32)> = scene.pot.tris.iter().map(|t| ([t[0], add(t[0], t[1]), add(t[0], t[2])], SOLID_POT)).collect();
    let (front, rest): (Vec<_>, Vec<_>) = solid_tris(&scene).into_iter().partition(|(_, _, front)| *front);
    let lots: [Vec<([V; 3], u32)>; 3] = [pot, rest.into_iter().map(|(t, w, _)| (t, w)).collect(), front.into_iter().map(|(t, w, _)| (t, w)).collect()];
    let firsts = [0, lots[0].len() as u32, (lots[0].len() + lots[1].len()) as u32];
    let four = |v: V, w: f64| [v[0] as f32, v[1] as f32, v[2] as f32, w as f32];
    let tris: Vec<[f32; 4]> = lots.iter().flatten().flat_map(|(t, what)| [four(t[0], f64::from(*what)), four(sub(t[1], t[0]), 0.0), four(sub(t[2], t[0]), 0.0)]).collect();
    let corners = lots.each_ref().map(|lot| lot.iter().flat_map(|(t, _)| t.map(|v| v.map(|c| c as f32))).collect());
    let word = |x: f64| (x as f32).to_bits();
    let nodes = scene.pot.nodes.iter().flat_map(|n| [word(n.lo[0]), word(n.lo[1]), word(n.lo[2]), n.first as u32, word(n.hi[0]), word(n.hi[1]), word(n.hi[2]), n.count as u32, n.second as u32, n.axis as u32, 0, 0]).collect();
    let caustics = scene.caustics.sides.iter().flatten().flatten().copied().collect();
    let glows = scene.glows.iter().flat_map(|g| [[g.p[0] as f32, g.p[1] as f32, g.p[2] as f32, 0.0], [g.light[0] as f32, g.light[1] as f32, g.light[2] as f32, 0.0]]).collect();
    let dealt = scene.dealt.iter().map(|d| *d as f32).collect();
    let lena = scene.lena.iter().map(|p| [p[0] as f32, p[1] as f32, p[2] as f32, 0.0]).collect();
    Ok(ForGpu { constants: constants(&scene), tris, corners, firsts, nodes, caustics, glows, dealt, lena, scene })
}

/// What each of the room's solid things is, for the shader (trace.wgsl's `solid_met`): the teapot; the tall block; the TV's
/// cabinet, and its set (the screen on the set's front); the disco ball's chain; a picture light's brass, and its tube (each
/// plus its wall's number times 256).
const SOLID_POT: u32 = 0;
const SOLID_BLOCK: u32 = 1;
const SOLID_CABINET: u32 = 2;
const SOLID_SET: u32 = 3;
const SOLID_CHAIN: u32 = 4;
const SOLID_BRASS: u32 = 5;
const SOLID_TUBE: u32 = 6;
/// How many sides a picture light's tube has, as triangles: its shape off the true round by a fraction of a millimetre at most,
/// and its normal is the true round's (`solid_met`).
const TUBE_SIDES: usize = 24;

/// The room's solid things but the teapot, as triangles for the card's ray tracing cores (lib.rs's, as `Scene::meet_within`
/// meets them): each its corners, what it is, and whether it's the front wall's picture light's (which the photograph, taken
/// with that wall off, leaves out).
fn solid_tris(scene: &Scene) -> Vec<([V; 3], u32, bool)> {
    let mut out = Vec::new();
    // A box, its foot's middle at `foot`, `half` across and deep, `high`, turned about the upright by `turn`: its six faces.
    let boxed = |out: &mut Vec<([V; 3], u32, bool)>, foot: V, half: (f64, f64), high: f64, turn: f64, what: u32, front: bool| {
        let c = |x: f64, y: f64, z: f64| add(foot, turned([x, y, z], turn));
        let (hx, hz) = half;
        let p = [c(-hx, 0.0, -hz), c(hx, 0.0, -hz), c(hx, 0.0, hz), c(-hx, 0.0, hz), c(-hx, high, -hz), c(hx, high, -hz), c(hx, high, hz), c(-hx, high, hz)];
        for [a, b, cc, d] in [[0, 1, 2, 3], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]] {
            out.push(([p[a], p[b], p[cc]], what, front));
            out.push(([p[a], p[cc], p[d]], what, front));
        }
    };
    let (foot, half, high, turn) = BLOCK;
    boxed(&mut out, foot, (half, half), high, turn, SOLID_BLOCK, false);
    boxed(&mut out, TV_AT, (CABINET.0, CABINET.1), CABINET.2, scene.tv_turn, SOLID_CABINET, false);
    boxed(&mut out, add(TV_AT, [0.0, CABINET.2, 0.0]), (SET.0, SET.1), SET.2, scene.tv_turn, SOLID_SET, false);
    let chain = [DISCO.0[0], DISCO.0[1] + DISCO.1, DISCO.0[2]];
    boxed(&mut out, chain, (0.012, 0.012), HIGH - chain[1], 0.0, SOLID_CHAIN, false);
    for (w, (fixture, wall)) in scene.fixtures.iter().zip(&WALLS).enumerate() {
        let front = wall.side == 5;
        let on = (w as u32) << 8;
        for (foot, half, high) in fixture.boxes {
            boxed(&mut out, foot, half, high, 0.0, SOLID_BRASS | on, front);
        }
        // The tube: round its axis (along the wall), its ends closed.
        let (a, (p, q)) = (wall.along, if wall.along == 0 { (1, 2) } else { (0, 1) });
        let ring = |k: usize, end: f64| {
            let t = std::f64::consts::TAU * k as f64 / TUBE_SIDES as f64;
            let mut v = fixture.tube;
            v[a] += end * TUBE_HALF;
            v[p] += TUBE_R * t.cos();
            v[q] += TUBE_R * t.sin();
            v
        };
        let mut ends = [fixture.tube; 2];
        ends[0][a] -= TUBE_HALF;
        ends[1][a] += TUBE_HALF;
        for k in 0..TUBE_SIDES {
            let (l0, l1, r0, r1) = (ring(k, -1.0), ring(k + 1, -1.0), ring(k, 1.0), ring(k + 1, 1.0));
            out.push(([l0, l1, r1], SOLID_TUBE | on, front));
            out.push(([l0, r1, r0], SOLID_TUBE | on, front));
            out.push(([ends[0], l1, l0], SOLID_TUBE | on, front));
            out.push(([ends[1], r0, r1], SOLID_TUBE | on, front));
        }
    }
    out
}

/// A number as WGSL writes one: 32-bit, as the card has it.
fn f(x: f64) -> String {
    format!("{:?}", x as f32)
}

fn v3(v: V) -> String {
    format!("vec3<f32>({}, {}, {})", f(v[0]), f(v[1]), f(v[2]))
}

/// A function of WGSL's that gives the `k`th of `cases` (the last for any past them).
fn pick(name: &str, of: &str, cases: &[String]) -> String {
    let mut s = format!("fn {name}(k: i32) -> {of} {{\n    switch k {{\n");
    for (i, c) in cases.iter().enumerate() {
        if i + 1 == cases.len() {
            s += &format!("        default: {{ return {c}; }}\n");
        } else {
            s += &format!("        case {i}: {{ return {c}; }}\n");
        }
    }
    s + "    }\n}\n"
}

/// The room's numbers as the shader has them: every one it uses, from this crate's own.
fn constants(scene: &Scene) -> String {
    let mut s = String::from("// The room's numbers, written from pms-livinginabox's own (gpu.rs's `constants`).\n");
    let mut c = |name: &str, ty: &str, value: String| s += &format!("const {name}: {ty} = {value};\n");
    c("SIZE", "u32", format!("{SIZE}u"));
    // The box the teapot's in (its tree's root's): a ray that misses it never asks the card's ray tracing cores.
    let root = &scene.pot.nodes[0];
    c("POT_LO", "vec3<f32>", v3(root.lo));
    c("POT_HI", "vec3<f32>", v3(root.hi));
    c("PATHS", "u32", format!("{PATHS}u"));
    c("BOUNCES", "u32", format!("{BOUNCES}u"));
    c("EXPOSE", "f32", f(EXPOSE));
    c("HIGH", "f32", f(HIGH));
    c("FROM", "vec3<f32>", v3(FROM));
    c("LOW", "vec3<f32>", v3(LOW));
    c("SPAN", "vec3<f32>", v3(SPAN));
    let (lamp, hx, hz) = LAMP;
    c("LAMP_C", "vec3<f32>", v3(lamp));
    c("LAMP_HX", "f32", f(hx));
    c("LAMP_HZ", "f32", f(hz));
    c("LAMP_GLOW", "vec3<f32>", v3(GLOW));
    c("WHITE", "vec3<f32>", v3(WHITE));
    c("RED", "vec3<f32>", v3(RED));
    c("GREEN", "vec3<f32>", v3(GREEN));
    c("POT", "vec3<f32>", v3(POT));
    let (foot, half, high, turn) = BLOCK;
    c("BLOCK_FOOT", "vec3<f32>", v3(foot));
    c("BLOCK_HALF", "f32", f(half));
    c("BLOCK_HIGH", "f32", f(high));
    c("BLOCK_TURN", "f32", f(turn));
    let (at, half, check) = RUG;
    c("RUG_AT", "vec3<f32>", v3(at));
    c("RUG_HALF", "f32", f(half));
    c("RUG_CHECK", "f32", f(check));
    c("RUG_RED", "vec3<f32>", v3(RUG_RED));
    c("RUG_YELLOW", "vec3<f32>", v3(RUG_YELLOW));
    c("GLASS_C", "vec3<f32>", v3(GLASS.0));
    c("GLASS_R", "f32", f(GLASS.1));
    c("GLASS_INDEX", "f32", f(GLASS_INDEX));
    c("CHROME_C", "vec3<f32>", v3(CHROME.0));
    c("CHROME_R", "f32", f(CHROME.1));
    c("CHROME_GIVES", "vec3<f32>", v3(CHROME_GIVES));
    c("DISCO_C", "vec3<f32>", v3(DISCO.0));
    c("DISCO_R", "f32", f(DISCO.1));
    c("DISCO_BANDS", "f32", f(DISCO_BANDS as f64));
    c("DISCO_GIVES", "vec3<f32>", v3(DISCO_GIVES));
    c("CHAIN_AT", "vec3<f32>", v3([DISCO.0[0], DISCO.0[1] + DISCO.1, DISCO.0[2]]));
    c("PIN_SIZE", "f32", f(PIN_SIZE));
    c("PIN_GLOW", "f32", f(PIN_GLOW));
    c("GLOW_MOST", "f32", f(GLOW_MOST));
    c("TV_AT", "vec3<f32>", v3(TV_AT));
    c("CABINET", "vec3<f32>", v3([CABINET.0, CABINET.1, CABINET.2]));
    c("TV_SET", "vec3<f32>", v3([SET.0, SET.1, SET.2]));
    c("SCREEN", "vec3<f32>", v3([SCREEN.0, SCREEN.1, SCREEN.2]));
    c("WOOD", "vec3<f32>", v3(WOOD));
    c("PLASTIC", "vec3<f32>", v3(PLASTIC));
    c("TV_TURN", "f32", f(scene.tv_turn));
    c("DARK_REST", "vec3<f32>", v3([19u8; 3].map(|b| linear(b) * TV_GLOW)));
    c("LENA_PIXELS", "i32", format!("{LENA_PIXELS}"));
    c("LENA_SIZE", "f32", f(LENA_SIZE));
    c("LENA_FRAME", "f32", f(LENA_FRAME));
    c("LENA_HIGH", "f32", f(LENA_HIGH));
    c("FRAME", "vec3<f32>", v3(FRAME));
    c("TUBE_R", "f32", f(TUBE_R));
    c("TUBE_HALF", "f32", f(TUBE_HALF));
    c("FIX_BOTTOM", "f32", f(TUBE_HIGH - TUBE_R - 0.01));
    c("FIX_TOP", "f32", f(TUBE_HIGH + PLATE.3 + PLATE.1 + 0.01));
    c("AIM", "f32", f(AIM));
    c("SPREAD", "f32", f(SPREAD));
    c("GLOW_HALF", "f32", f(GLOW_HALF));
    c("GLOW_AREA", "f32", f(GLOW_AREA));
    c("PICTURE_GLOW", "vec3<f32>", v3(PICTURE_GLOW));
    c("BEAM_TOP", "f32", f(BEAM_TOP));
    c("BEAM_FOOT", "f32", f(BEAM_FOOT));
    c("BRASS", "vec3<f32>", v3(BRASS));
    c("BRUSHED", "f32", f(BRUSHED));
    c("CELL", "f32", f(CELL));
    let g = &scene.glows[0];
    debug_assert!(scene.glows.iter().all(|o| o.n == g.n && o.area == g.area), "every cell of the screen faces the same way, as big");
    c("GLOW_N", "vec3<f32>", v3(g.n));
    c("GLOW_CELL", "f32", f(g.area));
    c("SCREEN_CELLS", "u32", format!("{}u", scene.glows.len()));
    c("PHOTO_W", "u32", format!("{PHOTO_W}u"));
    c("PHOTO_H", "u32", format!("{PHOTO_H}u"));
    c("PHOTO_PATHS_A_ROUND", "u32", format!("{PHOTO_PATHS_A_ROUND}u"));
    c("TEXELS_A_GROUP", "u32", format!("{TEXELS_A_GROUP}u"));
    c("PIXELS_A_GROUP", "u32", format!("{PIXELS_A_GROUP}u"));
    c("ROOM_GROUP", "u32", format!("{}u", TEXELS_A_GROUP * PATHS));
    c("PHOTO_GROUP", "u32", format!("{}u", PIXELS_A_GROUP * PHOTO_PATHS_A_ROUND));
    c("MOST_A_GROUP", "u32", format!("{}u", (TEXELS_A_GROUP * PATHS).max(PIXELS_A_GROUP * PHOTO_PATHS_A_ROUND)));
    let (eye, _, fov) = photo_camera();
    let tall = (fov.to_radians() / 2.0).tan();
    c("EYE", "vec3<f32>", v3(eye));
    c("TALL", "f32", f(tall));
    c("WIDE", "f32", f(tall * PHOTO_W as f64 / PHOTO_H as f64));
    let bar = |b: [u8; 3]| v3(b.map(|c| linear(c) * TV_GLOW));
    s += &pick("pin", "vec3<f32>", &PINS.map(v3));
    s += &pick("bar", "vec3<f32>", &BARS.map(bar));
    s += &pick("bar_back", "vec3<f32>", &REVERSE.map(bar));
    s += &pick("dark", "vec4<f32>", &DARK.map(|(b, end)| format!("vec4<f32>({}, {})", bar(b), f(end))));
    s += &pick("wall", "Wall", &WALLS.each_ref().map(|w| format!("Wall({}, {}, {}, {}, {}, {}, {})", w.side, w.axis, f(w.at), f(w.out), w.along, f(w.mid), f(w.right))));
    // Which of `WALLS` is on each of the room's sides, -1 for none.
    s += &pick("wall_on", "i32", &(0..6).map(|k| WALLS.iter().position(|w| w.side == k).map_or("-1".to_string(), |i| i.to_string())).collect::<Vec<_>>());
    s += &pick("fix_box", "FixBox", &scene.fixtures.iter().flat_map(|x| x.boxes.map(|(foot, half, high)| format!("FixBox({}, vec2<f32>({}, {}), {})", v3(foot), f(half.0), f(half.1), f(high)))).collect::<Vec<_>>());
    s += &pick("fix_tube", "vec3<f32>", &scene.fixtures.each_ref().map(|x| v3(x.tube)));
    s += &pick("fix_lo", "vec3<f32>", &scene.fixtures.each_ref().map(|x| v3(x.lo)));
    s += &pick("fix_hi", "vec3<f32>", &scene.fixtures.each_ref().map(|x| v3(x.hi)));
    let mut offset = 0;
    let sides: Vec<String> = SIDES
        .iter()
        .enumerate()
        .map(|(k, (axis, at, n, a, b))| {
            let (across, up) = cells(k);
            let side = format!("Side({axis}, {}, {}, {a}, {b}, {across}, {up}, {offset})", f(*at), v3(*n));
            offset += across * up * 3;
            side
        })
        .collect();
    s += &pick("side", "Side", &sides);
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_numbers_are_the_rooms_and_lena_comes_back_as_shown() {
        let progress = Progress::default();
        let shown: Vec<u8> = (0..LENA_PIXELS * LENA_PIXELS * 3).map(|i| (i * 7 % 256) as u8).collect();
        let lena = lena_of_shown(&shown).unwrap();
        // As the walls show her, she's as she was handed over.
        assert_eq!(lena_rgb(&lena), shown);
        assert!(lena_of_shown(&shown[1..]).is_none());
        let s = scene(&shown, &progress).unwrap();
        // Three rows of the shader's a triangle, three corners of the card's: the teapot's (all but the few a pole squeezes away),
        // then the other solid things', then the front wall's picture light's, each lot where `firsts` says.
        assert_eq!(s.tris.len(), s.corners.iter().map(Vec::len).sum::<usize>());
        let pot = s.corners[0].len() / 3;
        assert!(pot <= TRIANGLES && pot > TRIANGLES * 9 / 10);
        assert_eq!(s.firsts, [0, pot as u32, (pot + s.corners[1].len() / 3) as u32]);
        // Four boxes, three of brass and a tube to each of four picture lights; the front wall's one of them.
        let light = 3 * 12 + 4 * TUBE_SIDES;
        assert_eq!((s.corners[1].len() / 3, s.corners[2].len() / 3), (4 * 12 + 3 * light, light));
        // Each knows what it is: the teapot's teapot, the front's the front wall's brass and tube.
        let what = |i: usize| s.tris[3 * i][3] as u32;
        assert!((0..pot).all(|i| what(i) == SOLID_POT));
        let front = WALLS.iter().position(|w| w.side == 5).unwrap() as u32;
        assert!((s.firsts[2] as usize..s.tris.len() / 3).all(|i| what(i) >> 8 == front && [SOLID_BRASS, SOLID_TUBE].contains(&(what(i) & 255))));
        assert_eq!(s.nodes.len() % 12, 0);
        assert_eq!(s.caustics.len(), (0..6).map(|k| cells(k).0 * cells(k).1 * 3).sum::<usize>());
        assert_eq!(s.glows.len(), 2 * s.dealt.len());
        assert_eq!(progress.photons.load(Ordering::Relaxed), PHOTONS);
        for name in ["const SIZE: u32 = 256u;", "fn wall(k: i32) -> Wall", "fn side(k: i32) -> Side", "fn fix_box(k: i32) -> FixBox"] {
            assert!(s.constants.contains(name), "{name}");
        }
        for group in [TEXELS_A_GROUP * PATHS, PIXELS_A_GROUP * PHOTO_PATHS_A_ROUND] {
            assert!(group % 32 == 0 && group <= 256, "{group} threads a group");
        }
        assert!(source(true, &s.constants).starts_with("enable wgpu_ray_query;"));
        // Each way, `meet` has its solids, and no marker's left.
        for query in [true, false] {
            let all = source(query, &s.constants);
            let lf = SHADER.replace("\r\n", "\n");
            assert!(!all.contains("{solids") && lf.contains(BEFORE_THE_BALLS) && lf.contains(AFTER_THE_BALLS));
            assert!(all.replace("\r\n", "\n").contains(if query { SOLIDS_AFTER } else { POT_AFTER }), "what goes past the balls is in");
            assert_eq!(all.contains("let solid = solids("), query);
        }
        assert!(!source(false, &s.constants).contains("enable"));
    }
}
