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
