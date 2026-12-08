// CRIB IN ORBIT's textures on the graphics card (crib.rs): the station's rooms, the hatch, the fridge, the Soyuz's wings, Riki's
// booth and crypt, Mellow's closet. Each is crib.rs's texture of the same name, to the same arithmetic as far as a graphics
// card's floats go, with solid.rs's helpers from helpers.hlsl. A test draws every show both ways and compares: keep each as its
// Rust is.

// --- crib.rs's colors ---------------------------------------------------------------------------------------------------------

static const float3 CRIB_TILE = float3(124, 198, 172);
static const float3 CRIB_GROUT = float3(228, 230, 222);
static const float3 CRIB_PANEL = float3(214, 214, 206);
static const float3 CRIB_SEAM = float3(160, 160, 154);
static const float3 CRIB_RAIL = float3(96, 112, 160);
// bumps.rs's WHITE and PEE, throne.rs's MAUVE.
static const float3 CRIB_WHITE = float3(255, 255, 255);
static const float3 CRIB_PEE = float3(246, 210, 46);
static const float3 CRIB_MAUVE = float3(196, 122, 162);

// What's stowed on the station's walls, by its noise (module_wall).
static const float3 CRIB_STOWED[4] = { float3(206, 128, 64), float3(70, 110, 170), float3(150, 150, 96), float3(190, 190, 200) };

// The shoulder pads' pastels (pads' PASTELS).
static const float3 CRIB_PASTELS[6] = { float3(246, 170, 200), float3(170, 220, 236), float3(250, 226, 150), float3(196, 176, 236), float3(170, 230, 196), float3(250, 196, 160) };

// --- Helpers ------------------------------------------------------------------------------------------------------------------

// Rust's `x.signum() as i64`: -1 for a negative number and for -0.0, 1 for the rest (HLSL's sign gives 0 for a zero).
int crib_signum(float x) {
    return asint(x) < 0 ? -1 : 1;
}

// --- The textures -------------------------------------------------------------------------------------------------------------

// The station's walls inside (module_wall): off-white panels, their seams, a handrail, and here and there something stowed.
float3 crib_module_wall(int2 param, float u, float v, float3 o) {
    float a = (o.x + o.z) / 0.6, b = o.y / 0.55;
    float fa = rem(a, 1.0), fb = rem(b, 1.0);
    if (fa < 0.04 || fb < 0.05)
        return CRIB_SEAM;
    if (abs(o.y - 1.1) < 0.035)
        return CRIB_RAIL;
    uint n = (uint)noise4(ifloor(a), ifloor(b), crib_signum(o.x), 3);
    if (n > 196 && within(fa, 0.25, 0.75) && within(fb, 0.25, 0.7))
        return CRIB_STOWED[n % 4u];
    return CRIB_PANEL;
}

// An 80s bathroom's (tiles): seafoam tiles, a mauve border, flashing pee while Cspray is over a half.
float3 crib_tiles(int2 param, float u, float v, float3 o) {
    float a = (o.x + o.z) / 0.22, b = o.y / 0.22;
    if (rem(a, 1.0) < 0.1 || rem(b, 1.0) < 0.1)
        return CRIB_GROUT;
    if (within(b, 4.0, 5.0))
        return Cspray > 0.5 ? CRIB_PEE : CRIB_MAUVE;
    return CRIB_TILE;
}

// The bathroom's floor (checks): black and white squares.
float3 crib_checks(int2 param, float u, float v, float3 o) {
    return ((ifloor(o.x / 0.3) + ifloor(o.z / 0.3)) & 1) != 0 ? float3(40, 40, 46) : float3(226, 226, 230);
}

// The hatch's door (hatch_face): a round window with a glint, a handle.
float3 crib_hatch_face(int2 param, float u, float v, float3 o) {
    if (!within(u, 0.05, 0.95) || !within(v, 0.04, 0.96))
        return float3(130, 132, 142);
    float dx = (u - 0.5) * 1.3, dy = v - 0.66;
    float r = sqrt(dx * dx + dy * dy);
    if (r < 0.16)
        return (within(dx, 0.04, 0.08) && within(dy, 0.04, 0.09)) ? CRIB_WHITE : float3(36, 54, 90);
    if (r < 0.2)
        return float3(120, 122, 132);
    if (within(u, 0.7, 0.86) && within(v, 0.3, 0.46))
        return float3(60, 60, 70);
    return float3(200, 202, 210);
}

// The drinking water's bag (water_bag), its level Ctank.
float3 crib_water_bag(int2 param, float u, float v, float3 o) {
    if (!within(u, 0.08, 0.92) || !within(v, 0.06, 0.94))
        return float3(210, 222, 236);
    float level = (v - 0.06) / 0.88;
    if (level < Ctank)
        return sin(u * 7.0 + level * 3.0) > 0.85 ? float3(120, 180, 250) : float3(40, 110, 220);
    return float3(196, 212, 232);
}

// The fridge's door (fridge_door): white, with a PTV magnet (bumps.rs's P_SMALL) and a handle.
float3 crib_fridge_door(int2 param, float u, float v, float3 o) {
    int gx = (int)((u - 0.12) * 40.0), gy = (int)((0.86 - v) * 40.0);
    if (p_small(gx, gy))
        return CRIB_PEE;
    if (within(u, 0.84, 0.9) && within(v, 0.4, 0.7))
        return float3(170, 172, 182);
    return float3(236, 236, 240);
}

// The Soyuz's wings (solar): blue cells in a gold frame.
float3 crib_solar(int2 param, float u, float v, float3 o) {
    return (rem(u * 3.0, 1.0) < 0.08 || rem(v * 8.0, 1.0) < 0.1) ? float3(190, 160, 70) : float3(30, 44, 116);
}

// Riki's band's poster on her booth's wall (poster): red, a black lightning stripe down it, the wall round it.
float3 crib_poster(int2 param, float u, float v, float3 o) {
    float pu = (o.z - 0.45) / 0.55, pv = (1.85 - o.y) / 0.75;
    if (!within(pu, 0.0, 1.0) || !within(pv, 0.0, 1.0))
        return float3(70, 66, 78);
    if (!within(pu, 0.06, 0.94) || !within(pv, 0.05, 0.95))
        return float3(236, 230, 220);
    float zig = 0.5 + 0.36 * abs(fract_rs(pv * 3.0) - 0.5) - 0.09;
    return abs(pu - zig) < 0.08 ? float3(14, 12, 16) : float3(196, 24, 34);
}

// Riki's sleeping bag (bag): black, a red stripe down it, the zip, and the hood at its top.
float3 crib_bag(int2 param, float u, float v, float3 o) {
    if (v > 0.86)
        return (within(u, 0.25, 0.75) && v < 0.97) ? float3(12, 10, 14) : float3(44, 40, 48);
    if (within(u, 0.42, 0.58))
        return float3(150, 20, 30);
    return abs(u - 0.78) < 0.02 ? float3(130, 130, 140) : float3(34, 32, 38);
}

// A crypt's tiles (crypt_tiles): slate, red grout, a border of black.
float3 crib_crypt_tiles(int2 param, float u, float v, float3 o) {
    float a = (o.x + o.z) / 0.22, b = o.y / 0.22;
    if (rem(a, 1.0) < 0.1 || rem(b, 1.0) < 0.1)
        return float3(110, 18, 26);
    return within(b, 4.0, 5.0) ? float3(12, 10, 14) : float3(44, 42, 52);
}

// Mellow's wall of shoulder pads (pads): shelves of them, each a pastel dome with a shine on top.
float3 crib_pads(int2 param, float u, float v, float3 o) {
    float a = o.z / 0.3, b = (o.y - 0.2) / 0.27;
    float cu = rem(a, 1.0), cv = rem(b, 1.0);
    if (cv < 0.12)
        return float3(120, 116, 128);
    float dx = (cu - 0.5) / 0.42, dy = (cv - 0.12) / 0.7;
    if (dx * dx + dy * dy < 1.0) {
        float3 col = CRIB_PASTELS[(uint)noise3(ifloor(a), ifloor(b), 61) % 6u];
        return (dy > 0.75 && abs(dx) < 0.3) ? shaded(col, 1.08) : col;
    }
    return float3(236, 232, 238);
}
