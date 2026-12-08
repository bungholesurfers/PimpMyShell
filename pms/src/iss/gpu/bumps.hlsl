// PTV's bumps on the graphics card (iss/gpu.rs): the textures of bumps.rs, each as solid.rs draws it, to the same arithmetic as
// far as a graphics card's floats go. helpers.hlsl comes before this, with the draw's `Ctx` in its constants (Ct, Cf, Cfill,
// Cwave, Cspray, Cdrips, Ctank, and the shadow as Cshadow, Cshadow_x, Cshadow_r). Keep each as the Rust it's ported from: a test
// draws every bump both ways and compares.

// --- bumps.rs's colors ------------------------------------------------------------------------------------------------------------

static const float3 BUMPS_PEE = float3(246, 210, 46);
static const float3 BUMPS_PEE_DARK = float3(196, 150, 18);
static const float3 BUMPS_EMPTY = float3(232, 232, 238);
static const float3 BUMPS_WHITE = float3(255, 255, 255);
static const float3 BUMPS_NAVY = float3(28, 34, 82);
static const float3 BUMPS_SUIT = float3(232, 232, 238);
static const float3 BUMPS_GOLD = float3(214, 152, 36);
static const float3 BUMPS_GLINT = float3(255, 240, 200);
static const float3 BUMPS_CABINET = float3(86, 94, 130);
static const float3 BUMPS_TEAL = float3(38, 128, 124);
static const float3 BUMPS_DROP = float3(236, 200, 60);
static const float3 BUMPS_CHECK_DARK = float3(34, 34, 40);
static const float3 BUMPS_CHECK_LIGHT = float3(214, 214, 222);
static const float3 BUMPS_SEAT = float3(26, 26, 30);

// --- The P's boxes ----------------------------------------------------------------------------------------------------------------

// bumps.rs's `P_BOXES`, in object units: each box's left, bottom, right and top, as `lx` and `ly` make them of its x0, y1, x1 and
// y0. Worked out here as Rust's f32 arithmetic does it, step by step, and written to nine figures, so that each is the very same
// float Rust compares against (a compiler folding `lx(330.0)` its own way could be a last bit off).
static const float BUMPS_LX_120 = -0.675000012;
static const float BUMPS_LX_330 = -0.312931061;
static const float BUMPS_LX_496 = -0.0267241597;
static const float BUMPS_LX_640 = 0.221551716;
static const float BUMPS_LY_60 = 0.5;
static const float BUMPS_LY_166 = 0.317241371;
static const float BUMPS_LY_304 = 0.0793103576;
static const float BUMPS_LY_410 = -0.103448272;
static const float BUMPS_LY_640 = -0.5;

static const float4 BUMPS_P_BOXES[4] = {
    float4(BUMPS_LX_120, BUMPS_LY_640, BUMPS_LX_330, BUMPS_LY_60),
    float4(BUMPS_LX_330, BUMPS_LY_166, BUMPS_LX_640, BUMPS_LY_60),
    float4(BUMPS_LX_496, BUMPS_LY_410, BUMPS_LX_640, BUMPS_LY_166),
    float4(BUMPS_LX_330, BUMPS_LY_410, BUMPS_LX_496, BUMPS_LY_304),
};

// bumps.rs's `in_p`: whether (x, y) of the P's front is inside one of its boxes, edges and all.
bool bumps_in_p(float x, float y) {
    bool inside = false;
    [unroll] for (int i = 0; i < 4; i++) {
        float4 b = BUMPS_P_BOXES[i];
        if (b.x <= x && x <= b.z && b.y <= y && y <= b.w)
            inside = true;
    }
    return inside;
}

// bumps.rs's `droplets`: drops on teal, as the showroom's wallpaper, across a, up b, each `size` apart; every other row half a
// drop along.
float3 bumps_droplets(float a, float b, float size) {
    float tz = a / size, ty = b / size;
    int row = ifloor(ty);
    float fu = rem(tz + ((row & 1) != 0 ? 0.5 : 0.0), 1.0), fv = rem(ty, 1.0);
    float dx = fu - 0.5, dy = fv - 0.36;
    if (dx * dx + dy * dy < 0.016 || (within(fv, 0.36, 0.64) && abs(dx) < 0.127 * (0.64 - fv) / 0.28))
        return BUMPS_DROP;
    return BUMPS_TEAL;
}

// --- The textures -----------------------------------------------------------------------------------------------------------------

// `p_front`: the P's front, filling to `Ctx::fill`, its surface a wave, darker just under it.
float3 bumps_p_front(int2 param, float u, float v, float3 o) {
    float surface = Cfill + 0.035 * sin(o.x * 15.0 + Ct * 11.0);
    if (o.y < surface - 0.03)
        return BUMPS_PEE;
    if (o.y < surface)
        return BUMPS_PEE_DARK;
    return BUMPS_EMPTY;
}

// `pad_top`: the launch pad, hazard stripes round its edge.
float3 bumps_pad_top(int2 param, float u, float v, float3 o) {
    if (abs(o.x) > 0.78 || abs(o.z) > 0.33)
        return (ifloor((o.x + o.z) * 9.0) & 1) != 0 ? float3(235, 190, 30) : float3(30, 30, 34);
    return float3(140, 140, 150);
}

// `zebra`, a skin.
float3 bumps_zebra(int2 param, float u, float v, float3 o) {
    return sin(o.x * 30.0 + sin(o.y * 9.0) * 2.4) > 0.15 ? float3(18, 18, 18) : float3(245, 245, 245);
}

// `checks`, a skin (not crib.rs's `checks`, the bathroom's floor).
float3 bumps_checks(int2 param, float u, float v, float3 o) {
    return ((ifloor(o.x * 11.0) + ifloor(o.y * 11.0)) & 1) != 0 ? float3(255, 40, 180) : float3(40, 230, 240);
}

// `rainbow`, a skin, going round with the time.
float3 bumps_rainbow(int2 param, float u, float v, float3 o) {
    return hue(o.y * 1.2 + o.x * 0.4 + Ct * 0.9);
}

// `tv_static`, a skin: new snow every frame.
float3 bumps_tv_static(int2 param, float u, float v, float3 o) {
    int g = noise3((int)(o.x * 40.0 + 99.0), (int)(o.y * 40.0 + 99.0), Cf);
    return float3(g, g, g);
}

// `leopard`, a skin: a spot in each cell, somewhere near its middle, ringed darker.
float3 bumps_leopard(int2 param, float u, float v, float3 o) {
    float gx = floor(o.x / 0.13), gy = floor(o.y / 0.13);
    float cx = (gx + 0.3 + (float)noise3((int)gx, (int)gy, 1) / 255.0 * 0.4) * 0.13;
    float cy = (gy + 0.3 + (float)noise3((int)gx, (int)gy, 2) / 255.0 * 0.4) * 0.13;
    float dx = o.x - cx, dy = o.y - cy;
    float d = sqrt(dx * dx + dy * dy);
    if (d > 0.026 && d < 0.042)
        return float3(70, 36, 12);
    if (d <= 0.026)
        return float3(170, 100, 30);
    return float3(236, 176, 76);
}

// `polka`, a skin: white dots on red, every other row half a dot along.
float3 bumps_polka(int2 param, float u, float v, float3 o) {
    int gy = ifloor(o.y / 0.11);
    float off = (gy & 1) != 0 ? 0.055 : 0.0;
    float dx = rem(o.x - off, 0.11) - 0.055, dy = rem(o.y, 0.11) - 0.055;
    return sqrt(dx * dx + dy * dy) < 0.03 ? BUMPS_WHITE : float3(220, 30, 50);
}

// `drops`, a skin: the showroom's wallpaper.
float3 bumps_drops(int2 param, float u, float v, float3 o) {
    return bumps_droplets(o.x, o.y, 0.16);
}

// `moon_top`: the moon, grey squares with a crater in some, and the falling P's shadow when there is one (`Ctx::shadow`).
float3 bumps_moon_top(int2 param, float u, float v, float3 o) {
    if (Cshadow != 0) {
        float sx = (o.x - Cshadow_x) / (Cshadow_r * 1.6), sz = o.z / Cshadow_r;
        if (sx * sx + sz * sz < 1.0)
            return float3(60, 60, 68);
    }
    float gx = floor(o.x / 0.5), gz = floor(o.z / 0.5);
    int n = noise3((int)gx, (int)gz, 9);
    float dx = o.x - (gx + 0.5) * 0.5, dz = o.z - (gz + 0.5) * 0.5;
    float d = sqrt(dx * dx + dz * dz);
    if (n > 200 && d < 0.16)
        return d < 0.12 ? float3(96, 96, 106) : float3(160, 160, 170);
    return (n & 1) != 0 ? float3(128, 128, 138) : float3(136, 136, 146);
}

// `tank_wall`: the urine tank's side, PTV sprayed on through the P's stencil as far as `Ctx::spray`, its paint running down
// from the stem's foot as far as `Ctx::drips`; a band top and bottom, and rivets.
float3 bumps_tank_wall(int2 param, float u, float v, float3 o) {
    float x = o.x, y = o.y;
    if (bumps_in_p(x, y) && (float)noise2((int)(x * 80.0) + 500, (int)(y * 80.0) + 500) < Cspray * 256.0)
        return BUMPS_PEE;
    if (Cdrips > 0.0 && y < BUMPS_LY_640 && BUMPS_LX_120 <= x && x <= BUMPS_LX_330) {
        int col = (int)((x - BUMPS_LX_120) * 30.0);
        if (noise2(col, 7) > 140 && rem((x - BUMPS_LX_120) * 30.0, 1.0) < 0.55 && y > BUMPS_LY_640 - ((float)noise2(col, 8) / 255.0 * 0.35 + 0.05) * Cdrips)
            return BUMPS_PEE;
    }
    if (abs(y) > 0.82)
        return float3(196, 198, 208);
    // Rivets, near enough.
    if (rem(abs(x) * 10.0, 1.0) < 0.06 && abs(y) > 0.7)
        return float3(150, 152, 160);
    return float3(230, 232, 238);
}

// `tv_screen`: a TV's screen, its column and row in the wall in `param`: static, until the wave of PTV (`Ctx::wave`) gets to its
// column; then the little P (helpers.hlsl's `p_small`) on navy.
float3 bumps_tv_screen(int2 param, float u, float v, float3 o) {
    int col = param.x, row = param.y;
    if (!within_inclusive(u, 0.1, 0.9) || !within_inclusive(v, 0.12, 0.88))
        return BUMPS_CABINET;
    float su = (u - 0.1) / 0.8, sv = (v - 0.12) / 0.76;
    if (Ct >= Cwave + (float)col * 0.07) {
        int gx = (int)(su * 9.0) - 2, gy = (int)((1.0 - sv) * 9.0) - 1;
        if (p_small(gx, gy))
            return BUMPS_PEE;
        return BUMPS_NAVY;
    }
    int g = 40 + idiv(noise4((int)(su * 10.0), (int)(sv * 8.0), Cf, col * 7 + row * 13) * 3, 4);
    // Never above 231, so `as u8` keeps it whole; the blue's `saturating_add`.
    return float3(g, g, min(g + 12, 255));
}

// `tv_screen_fine`: the same, as the feed has it, for its size: finer static, a glow toward the middle, the logo's P inked.
float3 bumps_tv_screen_fine(int2 param, float u, float v, float3 o) {
    int col = param.x, row = param.y;
    if (!within_inclusive(u, 0.1, 0.9) || !within_inclusive(v, 0.12, 0.88))
        return BUMPS_CABINET;
    float su = (u - 0.1) / 0.8, sv = (v - 0.12) / 0.76;
    float gu = (su - 0.5) * 2.0, gv = (sv - 0.5) * 2.0;
    float glow = 1.0 - 0.35 * gu * gu - 0.35 * gv * gv;
    if (Ct >= Cwave + (float)col * 0.07) {
        float x = 120.0 + (su - 2.0 / 9.0) / (5.0 / 9.0) * 520.0, y = 60.0 + ((1.0 - sv) - 1.0 / 9.0) / (7.0 / 9.0) * 580.0;
        const float4 boxes[4] = { float4(120, 60, 330, 640), float4(330, 60, 640, 166), float4(496, 166, 640, 410), float4(330, 304, 496, 410) };
        float out_d = 3.4e38;
        for (int i = 0; i < 4; i++) {
            float4 b = boxes[i];
            out_d = min(out_d, max(max(b.x - x, x - b.z), max(b.y - y, y - b.w)));
        }
        float k = clamp(glow, 0.0, 1.0);
        if (out_d <= 0.0)
            return shaded(BUMPS_PEE, 0.8 + 0.2 * k);
        if (out_d <= 22.0)
            return float3(12, 14, 30);
        return shaded(BUMPS_NAVY, 0.75 + 0.45 * k);
    }
    float g = 40.0 + noise4((int)(su * 40.0), (int)(sv * 32.0), Cf, col * 7 + row * 13) * 0.75;
    g = floor(min(g * (0.7 + 0.3 * glow), 255.0));
    return float3(g, g, min(g + 12, 255));
}

// `wallpaper`: the showroom's wall, drops across z.
float3 bumps_wallpaper(int2 param, float u, float v, float3 o) {
    return bumps_droplets(o.z, o.y, 0.42);
}

// `checker`: the showroom's floor.
float3 bumps_checker(int2 param, float u, float v, float3 o) {
    return ((ifloor(o.x / 0.45) + ifloor(o.z / 0.45)) & 1) != 0 ? BUMPS_CHECK_DARK : BUMPS_CHECK_LIGHT;
}

// `solar_panel`: the station's arrays, cells in a gold grid.
float3 bumps_solar_panel(int2 param, float u, float v, float3 o) {
    return (rem(u * 6.0, 1.0) < 0.07 || rem(v * 16.0, 1.0) < 0.08) ? float3(190, 160, 70) : float3(30, 44, 116);
}

// `visor`: the helmet's front, a gold visor with a glint.
float3 bumps_visor(int2 param, float u, float v, float3 o) {
    if (0.14 < u && u < 0.86 && 0.2 < v && v < 0.8)
        return (0.6 < u && u < 0.74 && 0.58 < v && v < 0.7) ? BUMPS_GLINT : BUMPS_GOLD;
    return BUMPS_SUIT;
}

// `chest`: the suit's front, its panel and PTV's patch.
float3 bumps_chest(int2 param, float u, float v, float3 o) {
    if (0.24 < u && u < 0.76 && 0.52 < v && v < 0.8)
        return u < 0.5 ? float3(60, 90, 170) : float3(200, 50, 50);
    // PTV's patch.
    if (0.6 < u && u < 0.82 && 0.2 < v && v < 0.4)
        return BUMPS_PEE;
    return BUMPS_SUIT;
}

// `tank_face`: the tank he carries, its window as full as `Ctx::tank`.
float3 bumps_tank_face(int2 param, float u, float v, float3 o) {
    if (0.34 < u && u < 0.66 && 0.14 < v && v < 0.86)
        return v < 0.14 + 0.72 * Ctank ? BUMPS_PEE : float3(206, 210, 220);
    return float3(242, 242, 246);
}

// `paper_tex`: the newspaper, its masthead, a photo of the tank, and lines of print.
float3 bumps_paper_tex(int2 param, float u, float v, float3 o) {
    if (v > 0.8 && 0.08 < u && u < 0.92)
        return rem(u * 9.0, 1.0) < 0.8 ? float3(30, 30, 30) : float3(236, 232, 220);
    // A photo of the tank, on the front page.
    if (0.08 < u && u < 0.42 && 0.36 < v && v < 0.74)
        return BUMPS_PEE;
    if (0.08 < u && u < 0.92 && 0.1 < v && v < 0.76 && rem(v * 16.0, 1.0) < 0.45 && !(u < 0.46 && v > 0.34))
        return float3(130, 130, 130);
    return float3(236, 232, 220);
}

// `seat_top`: the toilet's black seat round its bowl of pee (throne.rs's `Kit::plain` seats use it too).
float3 bumps_seat_top(int2 param, float u, float v, float3 o) {
    float a = o.x / 0.16, b = (o.z + 0.1) / 0.21;
    return a * a + b * b < 1.0 ? BUMPS_PEE : BUMPS_SEAT;
}

// `windows`: a tower's windows downtown, the tower's number in `param.x`, lit by noise; while `Ctx::spray` is over 0 (the P
// landing) they flicker every third frame.
float3 bumps_windows(int2 param, float u, float v, float3 o) {
    float fx = (o.x + o.z) * 9.0, fy = o.y * 9.0;
    if (rem(fx, 1.0) < 0.35 || rem(fy, 1.0) < 0.35)
        return float3(16, 20, 46);
    int n = noise4(param.x, ifloor(fy), ifloor(fx), idiv(Cf, 3) * (Cspray > 0.0 ? 1 : 0));
    return n > 150 ? float3(255, 214, 90) : float3(26, 32, 70);
}

// `street`: the street through downtown, its middle line, and the river of pee down it as far as `Ctx::drips`.
float3 bumps_street(int2 param, float u, float v, float3 o) {
    if (abs(o.x) < 0.55 && o.z < Cdrips)
        return sin(o.z * 3.0 + o.x * 5.0 + Ct * 6.0) > 0.7 ? float3(255, 236, 120) : BUMPS_PEE;
    if (abs(o.x) < 0.03 && rem(o.z, 0.6) < 0.3)
        return float3(200, 190, 120);
    return abs(o.x) < 0.8 ? float3(34, 34, 40) : float3(22, 22, 28);
}
