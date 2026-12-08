// NOVIDEO's tracer on the graphics card (gpu.rs, pms-novideo-gpu): the room as lib.rs traces it, path for path, in 32-bit
// numbers. Before this come the room's numbers (gpu.rs's `constants`) and how the teapot's met (`pot`, pot_query.wgsl's or
// pot_tree.wgsl's). A function here is lib.rs's of the same name, unless it says whose it is.
//
// Two entry points, a thread for each path, a group of them for a few of what it's given (`JOB`): `room`, a look more at
// texels of the cube map (`PATHS` paths each, as lib.rs's `looked`), added to what's there (its fourth number counting the
// looks); `photo`, `PHOTO_PATHS_A_ROUND` paths more through pixels of the photograph, added up as light.

const PI: f32 = 3.14159265358979;
const TAU: f32 = 6.28318530717959;
const HALF_PI: f32 = 1.5707963267949;
// How far off a surface a ray starts from it, and the nearest a hit counts: further than lib.rs's, for 32-bit numbers in a room
// 11 m across.
const OFF: f32 = 2e-4;
const NEAR: f32 = 2e-5;
// Further than anything.
const FAR: f32 = 3.0e38;

// What a surface does with light (lib.rs's `Kind`).
const MATTE: u32 = 0u;
const MIRROR: u32 = 1u;
const GLASS: u32 = 2u;

// A wall Lena hangs on (lib.rs's `Wall`, `out` as `outward`).
struct Wall {
    side: i32,
    axis: i32,
    at: f32,
    outward: f32,
    along: i32,
    mid: f32,
    right: f32,
}

// A box of a picture light's brass: its foot's middle, its halves along x and z, its height.
struct FixBox {
    foot: vec3<f32>,
    half: vec2<f32>,
    high: f32,
}

// One of the room's sides (lib.rs's `SIDES`): the axis square to it, where along it, which way it faces, the two axes its cells
// are laid out by, how many cells across and up, and where in `CAUSTICS` its cells start.
struct Side {
    axis: i32,
    at: f32,
    n: vec3<f32>,
    a: i32,
    b: i32,
    across: i32,
    up: i32,
    offset: i32,
}

// What a ray meets (lib.rs's `Met`): whether it meets anything, how far, the normal there (toward the ray), what it does with
// light (a mirror's, what it gives back and how rough; glass's, whether the ray's inside it), what it gives back if matte, the
// light it gives off, and which of the room's sides it's on (-1, none).
struct Met {
    hit: bool,
    along: f32,
    n: vec3<f32>,
    kind: u32,
    gives: vec3<f32>,
    rough: f32,
    inside: bool,
    albedo: vec3<f32>,
    glow: vec3<f32>,
    side: i32,
}

// What a dispatch is to do: which texels or pixels (from `start`, `count` of them), which round it is, and where in each texel
// this round looks (`a` across, `b` down).
struct Job {
    start: u32,
    count: u32,
    round: u32,
    _p: u32,
    a: f32,
    b: f32,
    _q: u32,
    _r: u32,
}

@group(0) @binding(0) var<uniform> JOB: Job;
@group(0) @binding(1) var<storage, read_write> CUBE: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> PHOTO: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> CAST: array<atomic<u32>>;
@group(0) @binding(4) var<storage, read> LENA: array<vec4<f32>>;
@group(0) @binding(5) var<storage, read> GLOWS: array<vec4<f32>>;
@group(0) @binding(6) var<storage, read> DEALT: array<f32>;
@group(0) @binding(7) var<storage, read> CAUSTICS: array<f32>;
@group(0) @binding(8) var<storage, read> TRIS: array<vec4<f32>>;

// Its front wall off, for the photograph; rays cast so far; the dice.
var<private> OPEN: bool;
var<private> RAYS: u32;
var<private> DICE: u32;

// --- Dice ---------------------------------------------------------------------------------------------------------------------

// A word stirred: Chris Wellons's.
fn hash(x: u32) -> u32 {
    var h = x;
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    h ^= h >> 16u;
    return h;
}

// A number from 0 to 1 (PCG's).
fn roll() -> f32 {
    DICE = DICE * 747796405u + 2891336453u;
    var w = ((DICE >> ((DICE >> 28u) + 4u)) ^ DICE) * 277803737u;
    w = (w >> 22u) ^ w;
    return f32(w >> 8u) * (1.0 / 16777216.0);
}

// --- Shapes -------------------------------------------------------------------------------------------------------------------

fn turned(p: vec3<f32>, a: f32) -> vec3<f32> {
    let s = sin(a);
    let c = cos(a);
    return vec3<f32>(p.x * c + p.z * s, p.y, -p.x * s + p.z * c);
}

fn missed(limit: f32) -> Met {
    return Met(false, limit, vec3<f32>(0.0), MATTE, vec3<f32>(0.0), 0.0, false, vec3<f32>(0.0), vec3<f32>(0.0), -1);
}

fn matte(along: f32, n: vec3<f32>, albedo: vec3<f32>) -> Met {
    return Met(true, along, n, MATTE, vec3<f32>(0.0), 0.0, false, albedo, vec3<f32>(0.0), -1);
}

fn glowing(along: f32, n: vec3<f32>, glow: vec3<f32>) -> Met {
    var m = matte(along, n, vec3<f32>(0.0));
    m.glow = glow;
    return m;
}

fn mirror(along: f32, n: vec3<f32>, gives: vec3<f32>, rough: f32) -> Met {
    var m = matte(along, n, vec3<f32>(0.0));
    m.kind = MIRROR;
    m.gives = gives;
    m.rough = rough;
    return m;
}

// PTV's bars at (`u` across, `v` down) the screen, as the light the screen gives off.
fn bars(u: f32, v: f32) -> vec3<f32> {
    let k = clamp(i32(u * 7.0), 0, 6);
    if (v < 2.0 / 3.0) {
        return bar(k);
    }
    if (v < 0.75) {
        return bar_back(k);
    }
    for (var i = 0; i < 7; i++) {
        let d = dark(i);
        if (u < d.w) {
            return d.xyz;
        }
    }
    return DARK_REST;
}

// Where a ray meets a box (lib.rs's `boxed`): whether it does, how far, and the normal and the point there in the box's own
// (unturned) space.
struct Boxed {
    hit: bool,
    along: f32,
    n: vec3<f32>,
    p: vec3<f32>,
}

fn boxed(o: vec3<f32>, d: vec3<f32>, foot: vec3<f32>, half: vec2<f32>, high: f32, turn: f32) -> Boxed {
    let bo = turned(o - foot, -turn);
    let bd = turned(d, -turn);
    let lo = vec3<f32>(-half.x, 0.0, -half.y);
    let hi = vec3<f32>(half.x, high, half.y);
    var t0 = -FAR;
    var t1 = FAR;
    var axis0 = 0;
    var inside = true;
    for (var k = 0; k < 3; k++) {
        if (abs(bd[k]) < 1e-12) {
            inside = inside && bo[k] >= lo[k] && bo[k] <= hi[k];
            continue;
        }
        let a = (lo[k] - bo[k]) / bd[k];
        let b = (hi[k] - bo[k]) / bd[k];
        if (min(a, b) > t0) {
            t0 = min(a, b);
            axis0 = k;
        }
        t1 = min(t1, max(a, b));
    }
    var r: Boxed;
    r.hit = inside && t0 <= t1 && t0 > NEAR;
    if (!r.hit) {
        return r;
    }
    var n = vec3<f32>(0.0);
    n[axis0] = -sign(bd[axis0]);
    r.along = t0;
    r.n = n;
    r.p = bo + bd * t0;
    return r;
}

// Where a ray first meets a ball, and the ball's outward normal there (w, how far; less than 0, it doesn't).
fn ball(o: vec3<f32>, d: vec3<f32>, c: vec3<f32>, r: f32) -> vec4<f32> {
    let oc = o - c;
    let b = dot(oc, d);
    let under = b * b - (dot(oc, oc) - r * r);
    if (under < 0.0) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    let root = sqrt(under);
    var along = -b - root;
    if (along <= NEAR) {
        along = -b + root;
    }
    if (along <= NEAR) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    return vec4<f32>((o + d * along - c) / r, along);
}

// Which way the disco ball's tile at `m` faces (w, 1); w 0 in the grout between tiles.
fn facet(m: vec3<f32>) -> vec4<f32> {
    let tall = PI / DISCO_BANDS;
    let lat = asin(clamp(m.y, -1.0, 1.0)) + HALF_PI;
    let band = min(floor(lat / tall), DISCO_BANDS - 1.0);
    let mid = (band + 0.5) * tall - HALF_PI;
    let many = max(round(2.0 * DISCO_BANDS * cos(mid)), 1.0);
    let wide = TAU / many;
    let lon = atan2(m.z, m.x) + PI;
    let fu = fract(lon / wide);
    let fv = clamp(lat / tall - band, 0.0, 1.0);
    if (fu < 0.07 || fu >= 0.93 || fv < 0.07 || fv >= 0.93) {
        return vec4<f32>(0.0);
    }
    let across = (floor(lon / wide) + 0.5) * wide - PI;
    return vec4<f32>(cos(mid) * cos(across), sin(mid), cos(mid) * sin(across), 1.0);
}

fn passes(o: vec3<f32>, d: vec3<f32>, lo: vec3<f32>, hi: vec3<f32>, most: f32) -> bool {
    var t0 = 0.0;
    var t1 = most;
    for (var k = 0; k < 3; k++) {
        if (abs(d[k]) < 1e-12) {
            if (o[k] < lo[k] || o[k] > hi[k]) {
                return false;
            }
            continue;
        }
        let a = (lo[k] - o[k]) / d[k];
        let b = (hi[k] - o[k]) / d[k];
        t0 = max(t0, min(a, b));
        t1 = min(t1, max(a, b));
        if (t0 > t1) {
            return false;
        }
    }
    return true;
}

// Where a ray first meets a rod along axis `a` (x or z), its middle `c` (w, how far; less than 0, it doesn't), and its outward
// normal there.
fn rod(o: vec3<f32>, d: vec3<f32>, c: vec3<f32>, a: i32, r: f32, half: f32) -> vec4<f32> {
    var p = 1;
    var q = 2;
    if (a != 0) {
        p = 0;
        q = 1;
    }
    let op = o[p] - c[p];
    let oq = o[q] - c[q];
    var best = vec4<f32>(0.0, 0.0, 0.0, -1.0);
    let aa = d[p] * d[p] + d[q] * d[q];
    if (aa > 1e-12) {
        let b = op * d[p] + oq * d[q];
        let under = b * b - aa * (op * op + oq * oq - r * r);
        if (under >= 0.0) {
            let root = sqrt(under);
            for (var i = 0; i < 2; i++) {
                let t = select((-b + root) / aa, (-b - root) / aa, i == 0);
                if (t > NEAR && abs(o[a] + t * d[a] - c[a]) <= half) {
                    var n = vec3<f32>(0.0);
                    n[p] = (op + t * d[p]) / r;
                    n[q] = (oq + t * d[q]) / r;
                    best = vec4<f32>(n, t);
                    break;
                }
            }
        }
    }
    if (abs(d[a]) > 1e-12) {
        for (var i = 0; i < 2; i++) {
            let end = select(1.0, -1.0, i == 0);
            let t = (c[a] + end * half - o[a]) / d[a];
            let ep = op + t * d[p];
            let eq = oq + t * d[q];
            if (t > NEAR && (best.w < 0.0 || t < best.w) && ep * ep + eq * eq <= r * r) {
                var n = vec3<f32>(0.0);
                n[a] = end;
                best = vec4<f32>(n, t);
            }
        }
    }
    return best;
}

fn beamed(t: f32) -> f32 {
    if (t < BEAM_TOP) {
        return clamp((t - 1.5 * BEAM_TOP) / (-0.5 * BEAM_TOP), 0.0, 1.0);
    }
    if (t > BEAM_FOOT) {
        return clamp((0.75 * BEAM_FOOT - t) / (-0.25 * BEAM_FOOT), 0.0, 1.0);
    }
    return 1.0;
}

// --- The room -----------------------------------------------------------------------------------------------------------------

// What one of the room's sides gives back at `p` (lib.rs's `Scene::side_at`): Lena on each wall, framed; the rug on the floor.
fn side_at(k: i32, p: vec3<f32>) -> vec3<f32> {
    if (k == 2) {
        let dx = p.x - RUG_AT.x + RUG_HALF;
        let dz = p.z - RUG_AT.z + RUG_HALF;
        if (dx < 0.0 || dx >= 2.0 * RUG_HALF || dz < 0.0 || dz >= 2.0 * RUG_HALF) {
            return WHITE;
        }
        if ((i32(dx / RUG_CHECK) + i32(dz / RUG_CHECK)) % 2 == 0) {
            return RUG_RED;
        }
        return RUG_YELLOW;
    }
    var bare = WHITE;
    if (k == 0) {
        bare = RED;
    } else if (k == 1) {
        bare = GREEN;
    }
    let on = wall_on(k);
    if (on < 0) {
        return bare;
    }
    let w = wall(on);
    let dy = p.y - LENA_HIGH;
    let da = p[w.along] - w.mid;
    let half = LENA_SIZE / 2.0;
    if (abs(dy) > half + LENA_FRAME || abs(da) > half + LENA_FRAME) {
        return bare;
    }
    if (abs(dy) > half || abs(da) > half) {
        return FRAME;
    }
    let n = LENA_PIXELS;
    let across = w.right * da;
    let u = clamp(i32((across / LENA_SIZE + 0.5) * f32(n)), 0, n - 1);
    let v = clamp(i32((0.5 - dy / LENA_SIZE) * f32(n)), 0, n - 1);
    return LENA[v * n + u].xyz;
}

// What one of the room's solid things is where a ray from `o` along `d` meets it, `t` along, its triangle's normal `tn` (the
// card's ray tracing cores meet them as triangles: pot_query.wgsl): by what it is (gpu.rs's `SOLID_*`), as `solids` in
// pot_tree.wgsl has it by their shapes.
fn solid_met(what: f32, o: vec3<f32>, d: vec3<f32>, t: f32, tn: vec3<f32>) -> Met {
    let n = select(tn, -tn, dot(tn, d) > 0.0);
    let p = o + d * t;
    let code = u32(what);
    let w = i32(code >> 8u);
    switch code & 255u {
        case 0u: {
            return matte(t, n, POT);
        }
        case 1u: {
            return matte(t, n, WHITE);
        }
        case 2u: {
            return matte(t, n, WOOD);
        }
        case 3u: {
            // The set, its screen on its front, showing PTV's bars.
            var m = matte(t, n, PLASTIC);
            let lp = turned(p - (TV_AT + vec3<f32>(0.0, CABINET.z, 0.0)), -TV_TURN);
            let ln = turned(n, -TV_TURN);
            if (ln.z > 0.5 && abs(lp.x) <= SCREEN.x && lp.y >= SCREEN.y && lp.y <= SCREEN.z) {
                m.glow = bars((lp.x + SCREEN.x) / (2.0 * SCREEN.x), (SCREEN.z - lp.y) / (SCREEN.z - SCREEN.y));
            }
            return m;
        }
        case 4u: {
            return matte(t, n, vec3<f32>(0.35));
        }
        case 5u: {
            return mirror(t, n, BRASS, BRUSHED);
        }
        default: {
            // A picture light's tube: the true round's normal (or its end's), and glowing underneath, as `rod` has it.
            let wl = wall(w);
            let c = fix_tube(w);
            var v = p - c;
            var rn = vec3<f32>(0.0);
            if (abs(v[wl.along]) >= TUBE_HALF - 1e-4) {
                rn[wl.along] = sign(v[wl.along]);
            } else {
                v[wl.along] = 0.0;
                rn = normalize(v);
            }
            if (rn.y < -1e-9 && abs(atan2(-wl.outward * rn[wl.axis], -rn.y) - AIM) <= SPREAD && abs(p[wl.along] - wl.mid) <= GLOW_HALF) {
                return glowing(t, rn, PICTURE_GLOW);
            }
            return mirror(t, rn, BRASS, BRUSHED);
        }
    }
}

// What the ray from `o` along `d` meets first before `limit` (lib.rs's `Scene::meet_within`); or, `any`, the first thing it
// finds there.
fn meet(o: vec3<f32>, d: vec3<f32>, limit: f32, any: bool) -> Met {
    RAYS += 1u;
    var best = missed(limit);
    let low = LOW;
    let top = LOW + SPAN;
    // The room's sides, from inside.
    for (var k = 0; k < 6; k++) {
        let s = side(k);
        if (abs(d[s.axis]) < 1e-12 || (OPEN && k == 5)) {
            continue;
        }
        let along = (s.at - o[s.axis]) / d[s.axis];
        if (along <= NEAR || along >= best.along) {
            continue;
        }
        let p = o + d * along;
        if (all(p >= low - vec3<f32>(1e-3)) && all(p <= top + vec3<f32>(1e-3))) {
            best = matte(along, s.n, side_at(k, p));
            best.side = k;
            if (any) {
                return best;
            }
        }
    }
    // The light, just under the ceiling, facing down.
    if (d.y > 1e-12) {
        let along = (LAMP_C.y - o.y) / d.y;
        let p = o + d * along;
        if (along > NEAR && along < best.along && abs(p.x - LAMP_C.x) <= LAMP_HX && abs(p.z - LAMP_C.z) <= LAMP_HZ) {
            best = glowing(along, vec3<f32>(0.0, -1.0, 0.0), LAMP_GLOW);
            if (any) {
                return best;
            }
        }
    }
    // The pin spots, each a disc facing the disco ball, glowing on that side.
    for (var k = 0; k < 2; k++) {
        let at = pin(k);
        let n = normalize(DISCO_C - at);
        let dn = dot(d, n);
        if (abs(dn) < 1e-12) {
            continue;
        }
        let along = dot(at - o, n) / dn;
        let p = o + d * along;
        if (along > NEAR && along < best.along && dot(p - at, p - at) <= PIN_SIZE * PIN_SIZE) {
            best = glowing(along, n * -sign(dn), select(vec3<f32>(0.0), vec3<f32>(PIN_GLOW), dn < 0.0));
            if (any) {
                return best;
            }
        }
    }
    // The boxes and the picture lights, if the card's ray tracing cores don't trace (gpu.rs's `source` puts them here).
    // {solids before the balls}
    // Whitted's balls, and the disco ball.
    let g = ball(o, d, GLASS_C, GLASS_R);
    if (g.w > NEAR && g.w < best.along) {
        let inside = dot(d, g.xyz) > 0.0;
        best = matte(g.w, select(g.xyz, -g.xyz, inside), vec3<f32>(0.0));
        best.kind = GLASS;
        best.inside = inside;
        if (any) {
            return best;
        }
    }
    let c = ball(o, d, CHROME_C, CHROME_R);
    if (c.w > NEAR && c.w < best.along) {
        best = mirror(c.w, c.xyz, CHROME_GIVES, 0.0);
        if (any) {
            return best;
        }
    }
    let disco = ball(o, d, DISCO_C, DISCO_R);
    if (disco.w > NEAR && disco.w < best.along) {
        // A tile turned so far that the ray would bounce back into the ball is the grout's, as near as matters.
        let tile = facet(disco.xyz);
        if (tile.w > 0.5 && dot(d, tile.xyz) < 0.0) {
            best = mirror(disco.w, tile.xyz, DISCO_GIVES, 0.0);
        } else {
            best = matte(disco.w, disco.xyz, vec3<f32>(0.03));
        }
        if (any) {
            return best;
        }
    }
    // The teapot, or every solid thing through the card's ray tracing cores (gpu.rs's `source` puts which here).
    // {solids after the balls}
    return best;
}

// The light coming straight to `at` (on something matte facing `n`) from the room's lights (lib.rs's `Scene::lit`).
fn lit(at: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var on = vec3<f32>(0.0);
    // A point of the ceiling's light.
    {
        let lx = LAMP_C.x + (2.0 * roll() - 1.0) * LAMP_HX;
        let lz = LAMP_C.z + (2.0 * roll() - 1.0) * LAMP_HZ;
        let to = vec3<f32>(lx, LAMP_C.y, lz) - at;
        let far = length(to);
        let w = to / far;
        let here = dot(n, w);
        let there = w.y;
        if (here > 0.0 && there > 0.0 && !meet(at, w, far - 1e-3, true).hit) {
            on += LAMP_GLOW * (here * there * 4.0 * LAMP_HX * LAMP_HZ / (far * far));
        }
    }
    // A point of each picture light's glow, as much as its reflector lets come this way.
    for (var k = 0; k < 4; k++) {
        let wl = wall(k);
        if (OPEN && wl.side == 5) {
            continue;
        }
        let a = AIM + SPREAD * (2.0 * roll() - 1.0);
        var gn = vec3<f32>(0.0);
        gn[wl.axis] = -wl.outward * sin(a);
        gn.y = -cos(a);
        var p = fix_tube(k) + gn * TUBE_R;
        p[wl.along] += GLOW_HALF * (2.0 * roll() - 1.0);
        let to = p - at;
        let far = length(to);
        let w = to / far;
        let here = dot(n, w);
        let there = -dot(gn, w);
        let outward = -w[wl.axis] * wl.outward;
        var let_by = 0.0;
        if (w.y > 0.0) {
            let_by = beamed(outward / w.y);
        }
        if (here > 0.0 && there > 0.0 && let_by > 0.0 && !meet(at, w, far - 1e-3, true).hit) {
            on += PICTURE_GLOW * (let_by * here * there * GLOW_AREA / (far * far));
        }
    }
    // A cell of the TV's screen, dealt as likely as it's bright.
    let total = DEALT[SCREEN_CELLS - 1u];
    if (total <= 0.0) {
        return on;
    }
    let pick = roll() * total;
    var lo = 0u;
    var hi = SCREEN_CELLS;
    while (lo < hi) {
        let mid = (lo + hi) / 2u;
        if (DEALT[mid] < pick) {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    let i = min(lo, SCREEN_CELLS - 1u);
    var before = 0.0;
    if (i > 0u) {
        before = DEALT[i - 1u];
    }
    let chance = (DEALT[i] - before) / total;
    let to = GLOWS[2u * i].xyz - at;
    let far = length(to);
    let w = to / far;
    let here = dot(n, w);
    let there = -dot(GLOW_N, w);
    if (here > 0.0 && there > 0.0 && chance > 0.0 && !meet(at, w, far - 1e-3, true).hit) {
        let got = GLOWS[2u * i + 1u].xyz * (here * there * GLOW_CELL / (far * far) / chance);
        let most = max(max(got.x, got.y), got.z);
        if (most > GLOW_MOST) {
            on += got * (GLOW_MOST / most);
        } else {
            on += got;
        }
    }
    return on;
}

// What the balls throw onto side `k` of the room at `p` (lib.rs's `Caustics::at`).
fn caustic(k: i32, p: vec3<f32>) -> vec3<f32> {
    let s = side(k);
    let low = LOW;
    let u = min(i32(max((p[s.a] - low[s.a]) / CELL, 0.0)), s.across - 1);
    let v = min(i32(max((p[s.b] - low[s.b]) / CELL, 0.0)), s.up - 1);
    let i = s.offset + (v * s.across + u) * 3;
    return vec3<f32>(CAUSTICS[i], CAUSTICS[i + 1], CAUSTICS[i + 2]);
}

// --- Paths --------------------------------------------------------------------------------------------------------------------

fn bounce(n: vec3<f32>) -> vec3<f32> {
    let a = TAU * roll();
    let r = sqrt(roll());
    let z = sqrt(max(1.0 - r * r, 0.0));
    var other = vec3<f32>(1.0, 0.0, 0.0);
    if (abs(n.x) > 0.9) {
        other = vec3<f32>(0.0, 1.0, 0.0);
    }
    let t = normalize(cross(other, n));
    let b = cross(n, t);
    return normalize(t * (r * cos(a)) + b * (r * sin(a)) + n * z);
}

fn mirrored(d: vec3<f32>, n: vec3<f32>, rough: f32) -> vec3<f32> {
    let r = d - n * (2.0 * dot(d, n));
    if (rough <= 0.0) {
        return r;
    }
    // A point in the ball of radius 1, dealt evenly.
    var s = vec3<f32>(0.0);
    for (var i = 0; i < 16; i++) {
        s = vec3<f32>(2.0 * roll() - 1.0, 2.0 * roll() - 1.0, 2.0 * roll() - 1.0);
        if (dot(s, s) <= 1.0) {
            break;
        }
    }
    let way = normalize(r + s * rough);
    let off = dot(way, n);
    if (off > 0.0) {
        return way;
    }
    return way - n * (2.0 * off);
}

// The way on through glass, and which way off the surface the ray goes on from (lib.rs's `through_glass`).
struct Way {
    d: vec3<f32>,
    off: vec3<f32>,
}

fn through_glass(d: vec3<f32>, n: vec3<f32>, inside: bool) -> Way {
    var eta = 1.0 / GLASS_INDEX;
    if (inside) {
        eta = GLASS_INDEX;
    }
    let cos_in = -dot(d, n);
    let sin_out = eta * eta * (1.0 - cos_in * cos_in);
    let r0 = ((1.0 - GLASS_INDEX) / (1.0 + GLASS_INDEX)) * ((1.0 - GLASS_INDEX) / (1.0 + GLASS_INDEX));
    if (sin_out > 1.0 || roll() < r0 + (1.0 - r0) * pow(max(1.0 - cos_in, 0.0), 5.0)) {
        return Way(d - n * (2.0 * dot(d, n)), n);
    }
    let cos_out = sqrt(1.0 - sin_out);
    return Way(normalize(d * eta + n * (eta * cos_in - cos_out)), -n);
}

// The light coming along `dir` to `start`, by one path.
fn light_along(start: vec3<f32>, dir: vec3<f32>) -> vec3<f32> {
    var o = start;
    var d = dir;
    var carried = vec3<f32>(1.0);
    var got = vec3<f32>(0.0);
    // Whether it's come straight, or by mirrors and glass only: then what glows is seen as it is.
    var straight = true;
    for (var k = 0u; k < BOUNCES; k++) {
        let met = meet(o, d, FAR, false);
        if (!met.hit) {
            break;
        }
        if (straight) {
            got += carried * met.glow;
        }
        let at = o + d * met.along;
        if (met.kind == MIRROR) {
            carried *= met.gives;
            d = mirrored(d, met.n, met.rough);
            o = at + met.n * OFF;
        } else if (met.kind == GLASS) {
            let w = through_glass(d, met.n, met.inside);
            d = w.d;
            o = at + w.off * OFF;
        } else {
            if (all(met.albedo == vec3<f32>(0.0))) {
                break;
            }
            let off = at + met.n * OFF;
            var on = lit(off, met.n);
            if (met.side >= 0) {
                on += caustic(met.side, at);
            }
            got += carried * met.albedo * on * (1.0 / PI);
            carried *= met.albedo;
            straight = false;
            o = off;
            d = bounce(met.n);
        }
    }
    return got;
}

// A light kept from going wrong: nothing for what isn't a number, and nothing unbounded.
fn kept(l: vec3<f32>) -> vec3<f32> {
    return select(vec3<f32>(0.0), min(l, vec3<f32>(1e6)), l == l);
}

// The direction out of the middle for a point of a face (cube.rs's `way`).
fn way(face: u32, u: f32, v: f32) -> vec3<f32> {
    switch face {
        case 0u: { return vec3<f32>(1.0, -v, -u); }
        case 1u: { return vec3<f32>(-1.0, -v, u); }
        case 2u: { return vec3<f32>(u, 1.0, v); }
        case 3u: { return vec3<f32>(u, -1.0, -v); }
        case 4u: { return vec3<f32>(u, -v, 1.0); }
        default: { return vec3<f32>(-u, -v, -1.0); }
    }
}

// --- Entry points -------------------------------------------------------------------------------------------------------------

// Each path's light, for its group to add up; and the rays its threads cast, for one count of the group's.
var<workgroup> GOT: array<vec3<f32>, MOST_A_GROUP>;
var<workgroup> CAST_HERE: atomic<u32>;

// A look more at `TEXELS_A_GROUP` texels of the cube map (lib.rs's `looked`), a thread for each of a look's `PATHS` paths: their
// light added up, kept as light, 0 to 1, rolled off toward white.
@compute @workgroup_size(ROOM_GROUP)
fn room(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) l: u32) {
    let k = l / PATHS;
    let path = l % PATHS;
    let n = group.x * TEXELS_A_GROUP + k;
    let i = JOB.start + n;
    if (n < JOB.count) {
        OPEN = false;
        RAYS = 0u;
        DICE = hash(hash(i) ^ hash(JOB.round * 2654435769u + path * 1664525u + 1u));
        let face = i / (SIZE * SIZE);
        let u = (f32(i % SIZE) + JOB.a) / f32(SIZE) * 2.0 - 1.0;
        let v = (f32((i / SIZE) % SIZE) + JOB.b) / f32(SIZE) * 2.0 - 1.0;
        GOT[l] = kept(light_along(FROM, normalize(way(face, u, v))));
        atomicAdd(&CAST_HERE, RAYS);
    }
    workgroupBarrier();
    if (path == 0u && n < JOB.count) {
        var sum = vec3<f32>(0.0);
        for (var p = 0u; p < PATHS; p++) {
            sum += GOT[l + p];
        }
        let lit = sum / f32(PATHS) * EXPOSE;
        CUBE[i] += vec4<f32>(min(lit / (1.0 + lit * 0.25), vec3<f32>(1.0)), 1.0);
    }
    if (l == 0u) {
        atomicAdd(&CAST[0], atomicLoad(&CAST_HERE));
    }
}

// `PHOTO_PATHS_A_ROUND` paths more through each of `PIXELS_A_GROUP` pixels of the photograph (lib.rs's `Photo::round`), a thread
// a path, each through a point of the pixel dealt at random, the room's front wall off; added up as light.
@compute @workgroup_size(PHOTO_GROUP)
fn photo(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) l: u32) {
    let k = l / PHOTO_PATHS_A_ROUND;
    let path = l % PHOTO_PATHS_A_ROUND;
    let n = group.x * PIXELS_A_GROUP + k;
    let i = JOB.start + n;
    if (n < JOB.count) {
        OPEN = true;
        RAYS = 0u;
        DICE = hash(hash(i) ^ hash(JOB.round * 2654435769u + path * 1664525u + 2u));
        let sx = (f32(i % PHOTO_W) + roll()) / f32(PHOTO_W);
        let sy = (f32(i / PHOTO_W) + roll()) / f32(PHOTO_H);
        let d = normalize(vec3<f32>((2.0 * sx - 1.0) * WIDE, (1.0 - 2.0 * sy) * TALL, -1.0));
        GOT[l] = kept(light_along(EYE, d));
        atomicAdd(&CAST_HERE, RAYS);
    }
    workgroupBarrier();
    if (path == 0u && n < JOB.count) {
        var sum = vec3<f32>(0.0);
        for (var p = 0u; p < PHOTO_PATHS_A_ROUND; p++) {
            sum += GOT[l + p];
        }
        PHOTO[i] += vec4<f32>(sum, 0.0);
    }
    if (l == 0u) {
        atomicAdd(&CAST[0], atomicLoad(&CAST_HERE));
    }
}

// Rays to prove the card's ray tracing cores by (pms-novideo-gpu's `probe`), `JOB.count` of them, each counted in CAST[0] if it
// meets something; met by the cores (a ray query) or by the shaders' own sums, whichever this shader was made with. With `JOB.a`
// naught, the teapot alone, from all round it toward points in its box: the cores meeting triangles, and meeting them as the
// shaders do. With it 1, everything in the room, from anywhere in it any way: how much quicker the cores make `meet`.
@compute @workgroup_size(64)
fn probe(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i >= JOB.count) {
        return;
    }
    DICE = hash(i ^ hash(JOB.round + 7u));
    let z = roll() * 2.0 - 1.0;
    let a = roll() * TAU;
    let r = sqrt(max(0.0, 1.0 - z * z));
    let round = vec3<f32>(r * cos(a), z, r * sin(a));
    var met = false;
    if (JOB.a < 0.5) {
        let mid = (POT_LO + POT_HI) * 0.5;
        let half = (POT_HI - POT_LO) * 0.5;
        let o = mid + round * (length(half) * 3.0);
        let to = mid + (vec3<f32>(roll(), roll(), roll()) * 2.0 - 1.0) * half;
        met = pot(o, normalize(to - o), FAR, false).w > 0.0;
    } else {
        OPEN = false;
        met = meet(LOW + vec3<f32>(roll(), roll(), roll()) * SPAN, round, FAR, false).hit;
    }
    if (met) {
        atomicAdd(&CAST[0], 1u);
    }
}
