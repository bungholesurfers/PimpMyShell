// PIMP MY THRONE's textures on the graphics card (throne.rs): the toilet as it came and as it's done up, its gauge, the station's
// bathroom, the garage, the suit's candy paint and the Soyuz's flames, each as throne.rs does it, to the same arithmetic as far as
// a graphics card's floats go. What they're told besides where they are is the draw's Ctx (helpers.hlsl): only the gauge (Ctank)
// and the garage's floor (Cspray) use it. Keep each as the Rust it's ported from: a test draws every show both ways and compares.

// --- The colors -----------------------------------------------------------------------------------------------------------------

// throne.rs's own.
static const float3 THRONE_BEIGE = float3(200, 186, 150);
static const float3 THRONE_GRIME = float3(150, 132, 96);
static const float3 THRONE_MAUVE = float3(196, 122, 162);
static const float3 THRONE_SEAFOAM = float3(112, 210, 178);
static const float3 THRONE_CHROME = float3(214, 218, 228);
static const float3 THRONE_NEON = float3(200, 60, 255);
static const float3 THRONE_GLINT = float3(255, 244, 200);

// bumps.rs's, as throne.rs takes them.
static const float3 THRONE_GOLD = float3(214, 152, 36);
static const float3 THRONE_PEE = float3(246, 210, 46);
static const float3 THRONE_PEE_DARK = float3(196, 150, 18);
static const float3 THRONE_WHITE = float3(255, 255, 255);
static const float3 THRONE_RED = float3(200, 32, 42);

// --- The textures ---------------------------------------------------------------------------------------------------------------

// Sad beige, grimy, and cracked down the tank (`busted`).
float3 throne_busted(int2 param, float u, float v, float3 o) {
    if (within(o.y, 0.62, 1.26) && o.z < 0.25) {
        float zig = 0.05 + 0.05 * abs(fract_rs(o.y * 9.0) - 0.5) * 2.0;
        if (abs(o.x - zig) < 0.014)
            return float3(70, 56, 40);
    }
    return noise3((int)(o.x * 18.0 + 99.0), (int)(o.y * 18.0 + 99.0), (int)(o.z * 18.0 + 99.0)) < 40 ? THRONE_GRIME : THRONE_BEIGE;
}

// Candy paint: mauve fading to seafoam up it, with flake in it and a gold pinstripe round the tank (`candy`).
float3 throne_candy(int2 param, float u, float v, float3 o) {
    if (abs(o.y - 1.22) < 0.016)
        return THRONE_GOLD;
    if (noise3((int)(o.x * 70.0 + 300.0), (int)(o.y * 70.0 + 300.0), (int)(o.z * 70.0 + 300.0)) > 247)
        return THRONE_GLINT;
    return mixed(THRONE_MAUVE, THRONE_SEAFOAM, (o.y - 0.15) / 1.1);
}

// Gold flake, round the pee (`gold_seat`).
float3 throne_gold_seat(int2 param, float u, float v, float3 o) {
    float a = o.x / 0.16, b = (o.z + 0.1) / 0.21;
    if (a * a + b * b < 1.0)
        return THRONE_PEE;
    int n = noise3((int)(o.x * 60.0 + 200.0), (int)(o.z * 60.0 + 200.0), 5);
    if (n > 215)
        return THRONE_GLINT;
    if (n < 50)
        return shaded(THRONE_GOLD, 0.8);
    return THRONE_GOLD;
}

// The tank's gauge, chrome round a window, full to Ctank (`gauge`).
float3 throne_gauge(int2 param, float u, float v, float3 o) {
    if (!within_inclusive(u, 0.14, 0.86) || !within_inclusive(v, 0.08, 0.92))
        return THRONE_CHROME;
    float level = (v - 0.08) / 0.84;
    if (u > 0.68 && fract_rs(level * 10.0) < 0.14)
        return THRONE_WHITE;
    if (level < Ctank - 0.04)
        return THRONE_PEE;
    if (level < Ctank)
        return THRONE_PEE_DARK;
    return float3(34, 38, 56);
}

// The station's bathroom floor, in squares (`loo_floor`).
float3 throne_loo_floor(int2 param, float u, float v, float3 o) {
    return ((ifloor(o.x / 0.32) + ifloor(o.z / 0.32)) & 1) != 0 ? float3(150, 146, 134) : float3(132, 128, 120);
}

// The station's wall: off-white panels, their seams, a handrail (`loo_wall`).
float3 throne_loo_wall(int2 param, float u, float v, float3 o) {
    float along = o.x + o.z;
    if (rem(along / 0.7, 1.0) < 0.03 || abs(o.y - 1.5) < 0.02)
        return float3(150, 150, 144);
    if (abs(o.y - 0.95) < 0.035)
        return float3(96, 112, 160);
    return float3(208, 206, 196);
}

// The garage's floor, diamond plate, with the underglow's pool (Cspray) round the middle (`bay_floor`).
float3 throne_bay_floor(int2 param, float u, float v, float3 o) {
    float3 plate = (rem((o.x + o.z) * 7.0, 1.0) < 0.12 || rem((o.x - o.z) * 7.0, 1.0) < 0.12) ? float3(92, 94, 106) : float3(64, 66, 78);
    float a = o.x / 0.85, b = (o.z - 0.0) / 0.75;
    float d = a * a + b * b;
    if (Cspray > 0.0 && d < 1.0)
        return mixed(plate, THRONE_NEON, Cspray * sqrt(1.0 - d));
    return plate;
}

// Its walls, corrugated, with a neon strip (`bay_wall`).
float3 throne_bay_wall(int2 param, float u, float v, float3 o) {
    if (abs(o.y - 2.0) < 0.035)
        return float3(255, 90, 210);
    return rem((o.x + o.z) * 9.0, 1.0) < 0.5 ? float3(40, 36, 58) : float3(50, 46, 72);
}

// Candy paint on a suit: each panel mauve to seafoam, with flake in it (`candy_suit`).
float3 throne_candy_suit(int2 param, float u, float v, float3 o) {
    if (noise3((int)(o.x * 70.0 + 300.0), (int)(o.y * 70.0 + 300.0), (int)(o.z * 70.0 + 300.0)) > 246)
        return THRONE_GLINT;
    return mixed(THRONE_MAUVE, THRONE_SEAFOAM, v);
}

// The Soyuz's service module, done with flames: red off its front, licking back to pee (`flames`).
float3 throne_flames(int2 param, float u, float v, float3 o) {
    float along = (o.x + 0.25) / 0.95;
    float reach = 0.5 + 0.22 * abs(sin((o.y + o.z) * 13.0));
    if (along < reach)
        return mixed(THRONE_RED, THRONE_PEE, along / reach);
    return float3(44, 22, 74);
}
