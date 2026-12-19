// PTV's skater on the graphics card (iss/gpu.rs): the textures of iss/skate, each as solid.rs draws it, to the same arithmetic as
// far as a graphics card's floats go. helpers.hlsl comes before this, with the draw's `Ctx` in its constants (Ct and the rest).
// Keep each as the Rust it's ported from: a test draws the flag both ways and compares (skate/flag.rs).

// --- skate/flag.rs: the flag's cloth, and its logotype ----------------------------------------------------------------------------
// The same numbers as flag.rs has, by the same names: the cloth in metres, the logotype in cap heights (x from a letter's left, y
// up from the baseline), a letter the middle line of its stroke.

static const float3 SKATE_LINEN = float3(240, 240, 244);
static const float3 SKATE_INK = float3(224, 48, 36);
static const float SKATE_WIDE = 1.5;
static const float SKATE_HIGH = 0.9;
static const float SKATE_BEHIND_POLE = 0.035;
static const float SKATE_BEHIND_ROD = 0.02;
static const float SKATE_CAP = 0.27;
static const float SKATE_HALF = 0.1;
static const float SKATE_TOP = 1.0 - SKATE_HALF;
static const float SKATE_NOWHERE = 1e9;
// M, and W, which is M upside down.
static const float SKATE_TURN = 0.13;
static const float2 SKATE_LEAN = float2(0.96, 0.28);
static const float2 SKATE_M_TURN = float2(SKATE_HALF + SKATE_TURN, SKATE_TOP - SKATE_TURN);
static const float SKATE_M_MID = SKATE_HALF + SKATE_TURN + 2.0 * SKATE_TURN * SKATE_LEAN.x + SKATE_LEAN.y / SKATE_LEAN.x * (1.0 - 2.0 * SKATE_HALF - 2.0 * SKATE_TURN + 2.0 * SKATE_TURN * SKATE_LEAN.y);
static const float2 SKATE_M_VALLEY = float2(SKATE_M_MID, SKATE_HALF + SKATE_TURN);
static const float2 SKATE_M_FROM = SKATE_M_TURN + SKATE_TURN * SKATE_LEAN;
static const float2 SKATE_M_TO = SKATE_M_VALLEY - SKATE_TURN * SKATE_LEAN;
static const float SKATE_M_WIDE = 2.0 * SKATE_M_MID;
// O.
static const float SKATE_O_WIDE = 1.06;
static const float SKATE_O_ROUND = 0.4;
// R.
static const float SKATE_R_WIDE = 0.9;
static const float SKATE_R_TOP = 0.14;
static const float SKATE_R_BOWL = 0.21;
static const float SKATE_R_BOWL_X = SKATE_R_WIDE - SKATE_HALF - SKATE_R_BOWL;
static const float SKATE_R_LOW = SKATE_TOP - 2.0 * SKATE_R_BOWL;
static const float2 SKATE_R_LEG_FROM = float2(0.44, SKATE_R_LOW);
static const float2 SKATE_R_LEG_TO = float2(1.12, -SKATE_R_LOW);
// Where each letter's left is, how wide it all is, and where on the cloth its left and its baseline are.
static const float SKATE_X_O = SKATE_M_WIDE + 0.055;
static const float SKATE_X_R = SKATE_X_O + SKATE_O_WIDE + 0.055;
static const float SKATE_X_M = SKATE_X_R + SKATE_R_WIDE + 0.07;
static const float SKATE_LOGO_WIDE = SKATE_X_M + SKATE_M_WIDE;
static const float SKATE_LEFT = (SKATE_WIDE - SKATE_BEHIND_POLE - SKATE_LOGO_WIDE * SKATE_CAP) / 2.0;
static const float SKATE_BASE = (SKATE_HIGH - SKATE_BEHIND_ROD - SKATE_CAP) / 2.0;
static const float SKATE_REACH = 0.2;

// flag.rs's `line`: how far p is from the line from a to b.
float skate_line(float2 p, float2 a, float2 b) {
    float2 d = b - a, q = p - a;
    float t = clamp01((q.x * d.x + q.y * d.y) / (d.x * d.x + d.y * d.y));
    float x = q.x - d.x * t, y = q.y - d.y * t;
    return sqrt(x * x + y * y);
}

// flag.rs's `arc`: how far p is from an arc r round about c, counter-clockwise from the way a to the way b; past its ends, nowhere
// near.
float skate_arc(float2 p, float2 c, float r, float2 a, float2 b) {
    float x = p.x - c.x, y = p.y - c.y;
    if (a.x * y - a.y * x >= 0.0 && x * b.y - y * b.x >= 0.0)
        return abs(sqrt(x * x + y * y) - r);
    return SKATE_NOWHERE;
}

// flag.rs's `letter_m`.
float skate_letter_m(float x, float y) {
    float2 p = float2(SKATE_M_MID - abs(x - SKATE_M_MID), y);
    float d = skate_line(p, float2(SKATE_HALF, -1.0), float2(SKATE_HALF, SKATE_M_TURN.y));
    d = min(d, skate_arc(p, SKATE_M_TURN, SKATE_TURN, SKATE_LEAN, float2(-1.0, 0.0)));
    d = min(d, skate_line(p, SKATE_M_FROM, SKATE_M_TO));
    d = min(d, skate_arc(p, SKATE_M_VALLEY, SKATE_TURN, -SKATE_LEAN, float2(0.0, -1.0)));
    return d;
}

// flag.rs's `letter_o`.
float skate_letter_o(float x, float y) {
    float qx = abs(x - SKATE_O_WIDE / 2.0) - (SKATE_O_WIDE / 2.0 - SKATE_HALF - SKATE_O_ROUND), qy = abs(y - 0.5) - (0.5 - SKATE_HALF - SKATE_O_ROUND);
    float ox = max(qx, 0.0), oy = max(qy, 0.0);
    return abs(sqrt(ox * ox + oy * oy) + min(max(qx, qy), 0.0) - SKATE_O_ROUND);
}

// flag.rs's `letter_r`.
float skate_letter_r(float x, float y) {
    float2 p = float2(x, y);
    float d = skate_line(p, float2(SKATE_HALF, -1.0), float2(SKATE_HALF, SKATE_TOP - SKATE_R_TOP));
    d = min(d, skate_arc(p, float2(SKATE_HALF + SKATE_R_TOP, SKATE_TOP - SKATE_R_TOP), SKATE_R_TOP, float2(0.0, 1.0), float2(-1.0, 0.0)));
    d = min(d, skate_line(p, float2(SKATE_HALF + SKATE_R_TOP, SKATE_TOP), float2(SKATE_R_BOWL_X, SKATE_TOP)));
    d = min(d, skate_arc(p, float2(SKATE_R_BOWL_X, SKATE_TOP - SKATE_R_BOWL), SKATE_R_BOWL, float2(0.0, -1.0), float2(0.0, 1.0)));
    d = min(d, skate_line(p, float2(SKATE_R_BOWL_X, SKATE_R_LOW), float2(SKATE_HALF, SKATE_R_LOW)));
    d = min(d, skate_line(p, SKATE_R_LEG_FROM, SKATE_R_LEG_TO));
    return d;
}

// flag.rs's `strokes`: how far (x, y), in cap heights from the logotype's left and its baseline, is from the nearest stroke's
// middle line: W, O, R, M.
float skate_strokes(float x, float y) {
    float d = SKATE_NOWHERE;
    if (x < SKATE_M_WIDE + SKATE_REACH)
        d = min(d, skate_letter_m(x, 1.0 - y));
    if (x > SKATE_X_O - SKATE_REACH && x < SKATE_X_O + SKATE_O_WIDE + SKATE_REACH)
        d = min(d, skate_letter_o(x - SKATE_X_O, y));
    if (x > SKATE_X_R - SKATE_REACH && x < SKATE_X_R + SKATE_R_WIDE + SKATE_REACH)
        d = min(d, skate_letter_r(x - SKATE_X_R, y));
    if (x > SKATE_X_M - SKATE_REACH)
        d = min(d, skate_letter_m(x - SKATE_X_M, y));
    return d;
}

// flag.rs's `ink`: how much of the logotype's red there is at (x, y) of the cloth, in metres.
float skate_ink(float x, float y, float soft, float bold) {
    float lx = (x - SKATE_LEFT) / SKATE_CAP, ly = (y - SKATE_BASE) / SKATE_CAP;
    bool close = lx > -SKATE_REACH && lx < SKATE_LOGO_WIDE + SKATE_REACH && ly > -SKATE_REACH && ly < 1.0 + SKATE_REACH;
    if (!close)
        return 0.0;
    float d = max(max(skate_strokes(lx, ly) - SKATE_HALF - bold / SKATE_CAP, -ly), ly - 1.0);
    return clamp01(0.5 - d * SKATE_CAP / soft);
}

// flag.rs's `folds`: how bright the cloth is at (x, y) at t seconds.
float skate_folds(float x, float y, float t) {
    float a = sin(11.0 * x + 1.3 * sin(2.2 * y + 6.2831855 * fract_rs(t / 180.0)) + 0.5);
    float b = sin(5.3 * x - 3.1 * y - 6.2831855 * fract_rs(t / 300.0) + 2.0);
    float k = 1.0 - (0.05 + 0.06 * (1.0 - y / SKATE_HIGH)) * (0.5 + 0.5 * a) - 0.035 * (0.5 + 0.5 * b);
    return k - 0.07 * clamp01(1.0 - abs(min(x, y) - 0.035) / 0.012);
}

// `worm`: the flag's cloth, white with its folds, and the logotype in red; `param` is how soft a stroke's edge is and how much
// heavier the stroke, in tenths of a millimetre.
float3 skate_worm(int2 param, float u, float v, float3 o) {
    float x = u * SKATE_WIDE, y = v * SKATE_HIGH;
    float soft = (float)max(param.x, 1) * 1e-4, bold = (float)param.y * 1e-4;
    return shaded(mixed(SKATE_LINEN, SKATE_INK, skate_ink(x, y, soft, bold)), skate_folds(x, y, Ct));
}

// --- skate/yard.rs: the containers ---------------------------------------------------------------------------------------------------
// Their two numbers: the colour (its low three bits), which face (side, doors, end, roof), forty foot or twenty, the line's mark; and
// the box's own number, for its rust. The height up a face is the world's, a box's worth at a time.

static const float3 SKATE_BOXES[8] = { float3(180, 56, 42), float3(40, 98, 160), float3(212, 164, 40), float3(56, 128, 84), float3(212, 212, 216), float3(218, 108, 38), float3(34, 50, 96), float3(124, 80, 58) };
static const float3 SKATE_MARK_LIGHT = float3(236, 236, 238);
static const float3 SKATE_MARK_DARK = float3(34, 40, 64);
static const float3 SKATE_RUSTED = float3(132, 72, 40);
static const float3 SKATE_LOCKS = float3(150, 152, 160);
static const float SKATE_LOCK_AT[4] = { 0.42, 0.86, 1.58, 2.02 };
static const float SKATE_BOX_LONG = 12.19;
static const float SKATE_BOX_SHORT = 6.06;
static const float SKATE_BOX_WIDE = 2.44;
static const float SKATE_BOX_HIGH = 2.59;

// `container`: a set's, its colour, its ends and roof a little darker.
float3 skate_container(int2 param, float u, float v, float3 o) {
    int of = (param.x >> 3) & 3;
    float k = of == 0 ? 1.0 : (of == 1 ? 0.8 : (of == 2 ? 0.9 : 0.94));
    return shaded(SKATE_BOXES[param.x & 7], k);
}

// `in_mark`: whether (x, y), from the middle of a side, is in line `mark`'s mark, `s` as big as a forty-footer's.
bool skate_in_mark(int mark, float x, float y, float s) {
    x /= s;
    y /= s;
    if (mark == 1) {
        float d1 = sqrt((x + 2.2) * (x + 2.2) + y * y), d2 = sqrt((x + 1.85) * (x + 1.85) + (y - 0.12) * (y - 0.12));
        if (d1 < 0.85 && d2 > 0.68)
            return true;
        return (x > -1.1 && x < -1.1 + 3.4 && abs(y - 0.32) < 0.09) || (x > -1.1 && x < -1.1 + 2.8 && abs(y) < 0.09) || (x > -1.1 && x < -1.1 + 2.2 && abs(y + 0.32) < 0.09);
    }
    if (mark == 2) {
        float s2 = x - 0.6 * y + 1.5;
        return abs(y) < 0.95 && s2 >= 0.0 && s2 < 3.0 && rem(s2, 1.0) < 0.42;
    }
    if (mark == 3) {
        float dd = abs(x + 2.0) + abs(y);
        return (dd < 1.0 && dd > 0.72) || dd < 0.36 || (x > -0.7 && x < 3.2 && abs(y) < 0.12);
    }
    if (mark == 4)
        return (sqrt((x + 2.0) * (x + 2.0) + y * y) < 0.95 && abs(y - 0.22 * sin(x * 3.0)) > 0.09) || (x > -0.8 && x < 3.0 && abs(y + 0.5) < 0.08);
    return false;
}

// `container_fine`: the card's, u along the face from its left seen from outside, v up it (a roof's across).
float3 skate_container_fine(int2 param, float u, float v, float3 o) {
    int c = param.x & 7, of = (param.x >> 3) & 3, mark = (param.x >> 6) & 7, seed = param.y;
    bool forty = ((param.x >> 5) & 1) != 0;
    float3 base = SKATE_BOXES[c];
    float l = forty ? SKATE_BOX_LONG : SKATE_BOX_SHORT;
    float wide = (of == 0 || of == 3) ? l : SKATE_BOX_WIDE;
    float x = u * wide;
    if (of == 3) {
        float y = v * SKATE_BOX_WIDE;
        float k = (y < 0.08 || y > SKATE_BOX_WIDE - 0.08 || x < 0.12 || x > l - 0.12) ? 0.78 : (rem(x / 0.5, 1.0) < 0.82 ? 1.0 : 0.9);
        float3 col = shaded(base, k);
        return noise4(seed, ifloor(x / 0.4), ifloor(y / 0.4), 5) > 246 ? mixed(col, SKATE_RUSTED, 0.55) : col;
    }
    float y = rem(o.y, SKATE_BOX_HIGH);
    float grime = 0.84 + 0.16 * clamp01(y / 1.4);
    if (y < 0.16)
        return shaded(base, 0.55 * grime);
    if (y > SKATE_BOX_HIGH - 0.1)
        return shaded(base, 0.8);
    if (x < 0.14 || x > wide - 0.14)
        return shaded(base, 0.68 * grime);
    if (of == 1) {
        if (abs(x - wide / 2.0) < 0.015)
            return shaded(base, 0.35);
        for (int i = 0; i < 4; i++) {
            float bx = SKATE_LOCK_AT[i];
            if (abs(x - bx) < 0.024 || (abs(x - bx - 0.07) < 0.05 && abs(y - 1.25) < 0.035))
                return SKATE_LOCKS;
        }
        if (y > 2.3)
            return shaded(base, 0.78);
        return shaded(base, rem(x / 0.18, 1.0) < 0.5 ? grime : 0.92 * grime);
    }
    float t = rem(x / 0.3, 1.0);
    float k = t < 0.4 ? 1.0 : (t < 0.5 ? 0.84 : (t < 0.9 ? 0.93 : 0.96));
    float3 col = shaded(base, k * grime);
    if (of == 0 && mark != 0 && skate_in_mark(mark, x - wide / 2.0, y - 1.35, forty ? 1.0 : 0.62))
        col = shaded((c == 2 || c == 4) ? SKATE_MARK_DARK : SKATE_MARK_LIGHT, k);
    int rib = ifloor(x / 0.3);
    if (noise3(seed, rib, 7) > 226 && y > SKATE_BOX_HIGH - 0.1 - (float)noise3(seed, rib, 8) / 255.0 * 1.8)
        col = mixed(col, SKATE_RUSTED, 0.45);
    return col;
}

// The city's faces (skate/city.rs): each style's wall, glass, floor, bay, window across and up, the light in its windows and the rest,
// as assets/skate/city.toml has them, are SKATE_CITY_* in the constants before this (skate/data.rs's `hlsl`).

float3 skate_city_blend(float3 a, float3 b, float k) {
    return a + (b - a) * k;
}


// The light on a face facing `n` (solid's `Rig::at`).
float3 skate_city_light(float3 n) {
    float3 pp = max(n, 0), mm = max(-n, 0);
    pp *= pp;
    mm *= mm;
    float3 light = RigCube[0].rgb * pp.x + RigCube[1].rgb * mm.x + RigCube[2].rgb * pp.y + RigCube[3].rgb * mm.y + RigCube[4].rgb * pp.z + RigCube[5].rgb * mm.z;
    return light + RigKey[0].w * max(dot(n, RigKey[0].xyz), 0) + RigKey[1].w * max(dot(n, RigKey[1].xyz), 0);
}

float skate_city_glow() {
    return 1.0 - 0.85 * clamp(RigKey[0].w * 2.5, 0.0, 1.0);
}

// `Lit::far`: a face of style `st` facing `a` round from +z, `lit` of 15 of its building lit, from far off.
float3 skate_city_far(int st, float a, int lit) {
    float3 light = skate_city_light(float3(sin(a), 0.0, cos(a)));
    float litf = 0.06 + 0.035 * (float)lit;
    float4 g = SKATE_CITY_GRID[st];
    return skate_city_blend(SKATE_CITY_WALL[st] * light, SKATE_CITY_GLASS[st] * light + SKATE_CITY_GLOW[st] * ((litf * 0.85 + (1.0 - litf) * 0.06) * 0.775 * skate_city_glow()), g.z * g.w);
}

// `neighbour`: who's in the square of the city over (x, z), round a building of style `own` where it's about `tall`; none where it's
// a street or a square, or past the city's near edge.
bool skate_city_neighbour(float x, float z, float tall, int own, out float high, out int st, out int lit) {
    high = 0.0;
    st = own;
    lit = 0;
    if (z > -SKATE_CITY_NEAR)
        return false;
    int i = (int)floor(x / SKATE_CITY_CELL), j = (int)floor(z / SKATE_CITY_CELL);
    if (noise4(i, j, 0, 82) < 64)
        return false;
    float r = (float)noise4(i, j, 0, 81) / 255.0;
    int side = x < SKATE_CITY_WEST ? 0 : (x < SKATE_CITY_EAST ? 1 : 2);
    st = noise4(i, j, 0, 83) < 128 ? own : SKATE_CITY_SIDES[side * 4 + (noise4(i, j, 0, 84) & 3)];
    lit = (int)(noise4(i, j, 0, 85) & 15);
    high = tall * (0.3 + 1.1 * r * r);
    return true;
}

// `shaded`: how much of the Sun what's round it takes off a face at `o`.
float skate_city_shaded(float sunOn, int st, float3 o, float base, float tall, float soft) {
    float3 sun = RigKey[0].xyz;
    float level = length(sun.xz);
    if (sunOn <= 0.0 || level < 0.05)
        return 0.0;
    float high;
    int their, lit;
    if (!skate_city_neighbour(o.x + sun.x / level * SKATE_CITY_SHADE_FROM, o.z + sun.z / level * SKATE_CITY_SHADE_FROM, tall, st, high, their, lit))
        return 0.0;
    float top = base + high - SKATE_CITY_SHADE_FROM * sun.y / level;
    return clamp((top - o.y) / soft + 0.5, 0.0, 1.0);
}

// `seen_in`: what's seen in glass at `o` facing `n`, from the eye's way `v`, as blurred as `blur`; the building across, in a pane,
// its windows and wall.
float3 skate_city_seen(float3 v, float3 n, float3 o, float base, float tall, int st, float blur, bool pane) {
    float vn = dot(v, n);
    float3 r = v - 2.0 * vn * n;
    float level = length(r.xz);
    [unroll] for (int k = 0; k < 3 && level > 0.05; k++) {
        float away = SKATE_CITY_SEEN_IN[k];
        float x = o.x + r.x / level * away, z = o.z + r.z / level * away, y = o.y + r.y / level * away;
        float high;
        int their, lit;
        if (skate_city_neighbour(x, z, tall, st, high, their, lit) && y < base + high) {
            int facing = abs(r.z) > abs(r.x) ? (r.z < 0.0 ? 0 : 512) : (r.x < 0.0 ? 256 : 768);
            float fa = (float)facing * (6.2831853 / 1024.0);
            if (!pane)
                return skate_city_far(their, fa, lit);
            float3 tn = float3(sin(fa), 0.0, cos(fa));
            float3 light = skate_city_light(tn);
            float4 g = SKATE_CITY_GRID[their];
            float fi = (y - base) / g.x, fj = (x * tn.z - z * tn.x) / g.y;
            float fli = floor(fi), flj = floor(fj);
            float ui = fi - fli, uj = fj - flj;
            if (abs(uj - 0.5) >= g.z * 0.5 || abs(ui - 0.55) >= g.w * 0.5)
                return SKATE_CITY_WALL[their] * light;
            int who = noise4((int)floor(x / SKATE_CITY_CELL), (int)floor(z / SKATE_CITY_CELL), 0, 86);
            bool on = (float)noise4(who, (int)fli, (int)flj, 72) / 255.0 < 0.06 + 0.035 * (float)lit;
            return SKATE_CITY_GLASS[their] * light + SKATE_CITY_GLOW[their] * (on ? 0.775 * skate_city_glow() : 0.0);
        }
    }
    float3 c = 0.0;
    if (r.y < 0.0)
        c = float3(92.0, 92.0, 102.0) * skate_city_light(float3(0.0, 1.0, 0.0)) * (1.0 / 255.0 * min(-r.y / 0.02, 1.0));
    float we = 0.0166 * 0.0166 + blur * blur, ws = 0.0047 * 0.0047 + blur * blur;
    float earth = exp(-2.0 * (1.0 - dot(r, RigKey[1].xyz)) / we) * 0.0166 * 0.0166 / we * RigKey[1].w / 0.42;
    float sun = exp(-2.0 * (1.0 - dot(r, RigKey[0].xyz)) / ws) * 0.0047 * 0.0047 / ws * RigKey[0].w * 255.0 / (0.0047 * 0.0047);
    return c + float3(120.0, 150.0, 205.0) * earth + sun;
}

// `sheen`: the Sun in brushed metal facing `n`.
float skate_city_sheen(float3 v, float3 n) {
    float3 r = v - 2.0 * dot(v, n) * n;
    float w = SKATE_CITY_BRUSHED * SKATE_CITY_BRUSHED;
    return exp(-2.0 * (1.0 - dot(r, RigKey[0].xyz)) / w) * RigKey[0].w * 255.0 * SKATE_CITY_SHEEN / w;
}

float skate_city_fresnel(float f0, float c) {
    return f0 + (1.0 - f0) * pow(max(1.0 - c, 0.0), 5.0);
}

// `facade`: a building's face, lit as a lit face is (RigCube, RigKey), in the shade of what's round it or not, what its glass shows
// over it, its windows' own light at night; seen close, each window, and each pane.
float3 skate_city_facade_at(int2 param, float3 o, bool fine) {
    int p = param.x, seed = param.y, st = p & 7;
    float a = (float)((p >> 3) & 1023) * (6.2831853 / 1024.0);
    float3 n = float3(sin(a), 0.0, cos(a));
    float litf = 0.06 + 0.035 * (float)((p >> 13) & 15);
    float3 light = skate_city_light(n);
    float sunOn = RigKey[0].w * max(dot(n, RigKey[0].xyz), 0);
    float glow = skate_city_glow();
    float4 g = SKATE_CITY_GRID[st];
    float3 shine = SKATE_CITY_GLOW[st];
    float cover = g.z * g.w;
    float b = 0.88 + 0.24 * (float)noise4(seed, 0, 0, 78) / 255.0;
    float3 tn = SKATE_CITY_TINTS[st * 4 + (int)(noise4(seed, 0, 0, 79) & 3)];
    float shareLit = litf * 0.85 + (1.0 - litf) * 0.06;
    if (!fine)
        return clamp(skate_city_blend(SKATE_CITY_WALL[st] * light * b, SKATE_CITY_GLASS[st] * light * tn + shine * (shareLit * 0.775 * glow), cover), 0.0, 255.0);
    float3 d = o - Eye.xyz;
    float dist = max(length(d), 1.0);
    float3 v = d / dist;
    float cosv = abs(dot(n, v));
    float facing = max(cosv, 0.2);
    float across = 0.0018 * dist / facing, up = 0.0018 * dist;
    float past = max(length(o.xz) - 3400.0, 0.0);
    float base = -past * past / (2.0 * 1737400.0);
    float tall = (float)((p >> 17) & 511) * 4.0;
    float shade = skate_city_shaded(sunOn, st, o, base, tall, max(up, 2.0));
    float canyon = SKATE_CITY_CANYON + (1.0 - SKATE_CITY_CANYON) * ease((o.y - base) / (0.6 * tall + 10.0));
    float3 wall = SKATE_CITY_WALL[st] * ((light - sunOn) * canyon + sunOn * (1.0 - shade)) * b;
    float3 glass = SKATE_CITY_GLASS[st] * ((light - sunOn) * canyon + sunOn * (1.0 - shade)) * tn;
    float metal = SKATE_CITY_METAL[st];
    float3 seen = skate_city_seen(v, n, o, base, tall, st, SKATE_CITY_TILT, false) * tn;
    float3 metalC = (seen + skate_city_sheen(v, n)) * metal;
    float k = skate_city_fresnel(SKATE_CITY_MIRROR[st], cosv);
    float3 shown = seen * (cover * k) + metalC * (1.0 - cover);
    float3 farOff = skate_city_blend(wall, glass + shine * (shareLit * 0.775 * glow * (1.0 - k)), cover) + shown;
    float groups = ease((max(across / (4.0 * g.y), up / (2.0 * g.x)) - 0.5) / 1.0);
    if (groups >= 1.0)
        return clamp(farOff, 0.0, 255.0);
    float s = o.x * cos(a) - o.z * sin(a);
    float fi = o.y / g.x, fj = s / g.y;
    float fli = floor(fi), flj = floor(fj);
    float ui = fi - fli, uj = fj - flj;
    int i = (int)fli, j = (int)flj;
    float group = (float)noise4(seed, idiv_euclid(i, 2), idiv_euclid(j, 4), 71) / 255.0 < litf ? 0.85 : 0.06;
    bool plant = g.x < 8.0 && irem_euclid(i + irem_euclid(seed, 7), 18) == 17;
    bool lobby = i == 0;
    float3 mid = plant ? wall + metalC : skate_city_blend(wall, glass + shine * ((lobby ? 0.95 / 0.775 : group) * 0.775 * glow * (1.0 - k)), cover) + shown;
    float windows = ease((max(across / g.y, up / g.x) - 0.3) / 0.7);
    float3 exact;
    if (windows >= 1.0)
        exact = mid;
    else if (plant || abs(uj - 0.5) >= g.z * 0.5 || abs(ui - 0.55) >= (lobby ? 0.4 : g.w * 0.5))
        exact = wall * (0.95 + 0.1 * (float)noise4(seed, i, idiv_euclid(j, 2), 77) / 255.0) + metalC;
    else {
        int bi = (int)((float)noise4(seed, i, j, 74) / 255.0 * 2.99);
        float behind = bi == 0 ? 0.55 : (bi == 1 ? 1.0 : 1.7);
        float lit = (lobby || (float)noise4(seed, i, j, 72) / 255.0 < group) ? (0.55 + 0.45 * (float)noise4(seed, i, j, 73) / 255.0) * glow : 0.0;
        float3 t = float3(n.z, 0.0, -n.x);
        float dx = ((float)noise4(seed, i, j, 75) / 255.0 - 0.5) * 2.0 * SKATE_CITY_TILT, dy = ((float)noise4(seed, i, j, 76) / 255.0 - 0.5) * 2.0 * SKATE_CITY_TILT;
        float3 tipped = normalize(float3(n.x + t.x * dx, dy, n.z + t.z * dx));
        float3 pane = skate_city_seen(v, tipped, o, base, tall, st, 0.002, true) * tn;
        exact = glass * behind + shine * (lit * (1.0 - k)) + pane * k;
    }
    return clamp(skate_city_blend(skate_city_blend(exact, mid, windows), farOff, groups), 0.0, 255.0);
}

float3 skate_city_facade(int2 param, float u, float v, float3 o) {
    return floor(skate_city_facade_at(param, o, false));
}

float3 skate_city_facade_fine(int2 param, float u, float v, float3 o) {
    return floor(skate_city_facade_at(param, o, true));
}
