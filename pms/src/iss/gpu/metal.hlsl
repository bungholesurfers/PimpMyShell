// HEADBLADDERS BALL's textures on the graphics card (metal.rs): the amps' grilles, the stage's floor and the DISTILLATOR's plates,
// each as metal.rs does it, to the same arithmetic as far as a graphics card's floats go. Of the draw's Ctx (helpers.hlsl), only
// the plates' boiling pee uses the frame (Cf). Keep each as the Rust it's ported from: a test draws every show both ways and
// compares.

// --- The colors -----------------------------------------------------------------------------------------------------------------

// metal.rs's own, and news.rs's pee, as metal.rs takes it.
static const float3 METAL_STEEL = float3(168, 174, 190);
static const float3 METAL_PEE = float3(246, 210, 46);

// --- The textures ---------------------------------------------------------------------------------------------------------------

// An amp's front: two speakers, one over the other (`grille`).
float3 metal_grille(int2 param, float u, float v, float3 o) {
    float fu = u - 0.5, fv = rem(v * 2.0, 1.0) - 0.5;
    float r = fu * fu + fv * fv;
    if (!within(u, 0.06, 0.94) || !within(v, 0.04, 0.96))
        return float3(60, 58, 64);
    if (r < 0.012)
        return float3(70, 70, 78);
    if (r < 0.13)
        return float3(14, 14, 16);
    return float3(34, 34, 38);
}

// The stage's floor, in squares (`stage_top`).
float3 metal_stage_top(int2 param, float u, float v, float3 o) {
    return ((ifloor(o.x / 0.4) + ifloor(o.z / 0.4)) & 1) != 0 ? float3(40, 10, 12) : float3(16, 14, 18);
}

// A plate of the DISTILLATOR's drum, which it is in param.x: every other one a window on the pee, boiling with the frame; the rest
// steel, with rivets top and bottom (`facet`). The tank beside it is plate 1, a window.
float3 metal_facet(int2 param, float u, float v, float3 o) {
    if (irem(param.x, 2) == 1) {
        if (within(u, 0.08, 0.92) && within(v, 0.15, 0.85)) {
            int b = noise3((int)(u * 9.0), (int)(v * 5.0), Cf);
            return b > 225 ? float3(255, 244, 170) : METAL_PEE;
        }
        return float3(90, 94, 106);
    }
    return (rem(u * 6.0, 1.0) < 0.1 && (v < 0.15 || v > 0.85)) ? float3(220, 224, 236) : METAL_STEEL;
}
