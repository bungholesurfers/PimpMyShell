// PTV's ads' textures on the graphics card (ads.rs): the lawyer's books and desk, Madame P's cloth, Sal's plaid and pouches,
// Recyclo-ade's pouch, DON'T GO!'s board and lid. Each is ads.rs's texture of the same name, to the same arithmetic as far as a
// graphics card's floats go, with solid.rs's helpers from helpers.hlsl. The lid spells the frame's words (GO_BIG_1 and GO_BIG_2,
// translated, so gpu.rs hands them over); the pouch's price is GLYPH_DOLLAR and GLYPH_1. A test draws every ad both ways and
// compares: keep each as its Rust is.

// --- ads.rs's colors ----------------------------------------------------------------------------------------------------------

// bumps.rs's WHITE, PEE and RED.
static const float3 ADS_WHITE = float3(255, 255, 255);
static const float3 ADS_PEE = float3(246, 210, 46);
static const float3 ADS_RED = float3(200, 32, 42);

// The law books' spines, by their noise (books).
static const float3 ADS_SPINES[5] = { float3(112, 34, 30), float3(86, 48, 28), float3(122, 66, 32), float3(64, 26, 36), float3(98, 32, 46) };

// The board's squares round its edge (board).
static const float3 ADS_SQUARES[4] = { float3(230, 60, 60), float3(60, 140, 230), float3(250, 210, 50), float3(80, 190, 90) };

// --- Helpers ------------------------------------------------------------------------------------------------------------------

// Which of plaid's stripes x is in, across or up: 2 the wide, 1 the narrow, 0 neither (plaid's `band`).
int ads_band(float x) {
    float f = rem(x, 4.0);
    if (f < 1.2)
        return 2;
    if (f < 1.6)
        return 1;
    return 0;
}

// --- The textures -------------------------------------------------------------------------------------------------------------

// The lawyer's law books (books): spines in browns and maroons, gold bands, on shelves.
float3 ads_books(int2 param, float u, float v, float3 o) {
    float shelf = 0.42;
    int row = ifloor(o.y / shelf);
    float fy = rem(o.y / shelf, 1.0);
    if (fy < 0.1)
        return float3(62, 40, 24);
    float x = o.x * 11.0 + (float)row * 3.7;
    int spine = ifloor(x);
    float fx = rem(x, 1.0);
    uint n = (uint)noise3(spine, row, 13);
    float tall = 0.62 + (float)(n % 5u) * 0.06;
    if (fx < 0.07 || fy > tall)
        return float3(30, 18, 12);
    if (abs(fy - 0.3) < 0.035 || abs(fy - (tall - 0.12)) < 0.035)
        return float3(206, 164, 70);
    return shaded(ADS_SPINES[n % 5u], 0.85 + (float)(n % 3u) * 0.08);
}

// A wooden desk's front (law_desk): panels.
float3 ads_law_desk(int2 param, float u, float v, float3 o) {
    float inset = rem(u * 4.0, 1.0);
    return (v > 0.9 || v < 0.08 || !within(inset, 0.1, 0.9)) ? float3(74, 44, 26) : float3(98, 60, 34);
}

// Madame P's tablecloth (cloth): deep purple, a gold fringe at its foot.
float3 ads_cloth(int2 param, float u, float v, float3 o) {
    if (v < 0.12)
        return rem(u * 40.0, 1.0) < 0.5 ? float3(214, 168, 60) : float3(150, 110, 40);
    return sin(u * 9.0 + v * 2.0) > 0.7 ? float3(70, 20, 90) : float3(54, 14, 70);
}

// Sal's sport coat (plaid): red and mustard tartan. ads.rs also paints his end card's whole picture with it, off any face.
float3 ads_plaid(int2 param, float u, float v, float3 o) {
    int across = ads_band((o.x + o.z) * 13.0), up = ads_band(o.y * 13.0);
    if (across == 2 && up == 2)
        return float3(120, 20, 24);
    if (across == 2 || up == 2)
        return float3(214, 164, 40);
    if (across == 1 || up == 1)
        return float3(40, 18, 18);
    return float3(192, 30, 38);
}

// A pouch of the station's water on Sal's lot (pouch_front): pale, its water pee yellow, and $1 stuck on it in red.
float3 ads_pouch_front(int2 param, float u, float v, float3 o) {
    // One way out, not a return inside the price's block: fxc warns of an uninitialized variable for that, with glyph_lit in it.
    float3 c;
    if (within(u, 0.16, 0.84) && within(v, 0.56, 0.88)) {
        int gx = (int)((u - 0.16) / 0.68 * 9.0) - 1, gy = (int)((0.88 - v) / 0.32 * 7.0) - 1;
        bool lit = gy >= 0 && gy < 5 && ((gx >= 0 && gx < 3 && glyph_lit(GLYPH_DOLLAR, gy, gx)) || (gx >= 4 && gx < 7 && glyph_lit(GLYPH_1, gy, gx - 4)));
        c = lit ? ADS_RED : ADS_WHITE;
    } else if (v < 0.5) {
        c = sin(u * 5.0 + v * 3.0) > 0.9 ? float3(255, 236, 130) : ADS_PEE;
    } else {
        c = float3(236, 234, 210);
    }
    return c;
}

// How much of a texel at k (its distance to an outline, from ads.rs's distance fields) is inside it, grown `by` texels: ads.rs's
// `edge`.
float typed_edge(float k, float by) {
    float d = (k - 128.0) / 32.0 + by;
    return smoothstep(-0.35, 0.35, d);
}

// The same on the feed (pouch_fine): its price set in type, sampled from the field gpu.rs hands over (`price_at`).
float3 ads_pouch_fine(int2 param, float u, float v, float3 o) {
    if (within(u, 0.16, 0.84) && within(v, 0.56, 0.88))
        return mixed(ADS_WHITE, ADS_RED, typed_edge(price_at((u - 0.16) / 0.68 * PRICE_W, (0.88 - v) / 0.32 * PRICE_H), 0.0));
    return ads_pouch_front(param, u, v, o);
}

// Recyclo-ade's pouch (bottle): clear, its drink up to Ctank, a label.
float3 ads_bottle(int2 param, float u, float v, float3 o) {
    if (within(v, 0.3, 0.46))
        return within(v, 0.36, 0.4) ? ADS_WHITE : float3(30, 160, 90);
    if (within(u, 0.14, 0.24))
        return float3(250, 252, 255);
    if (v < 0.06 + 0.9 * Ctank)
        return sin(u * 6.0 + v * 4.0) > 0.88 ? float3(255, 240, 150) : ADS_PEE;
    return float3(196, 222, 240);
}

// DON'T GO!'s board (board): a path of colored squares round its edge, and the middle blank.
float3 ads_board(int2 param, float u, float v, float3 o) {
    bool edge = !within(u, 0.16, 0.84) || !within(v, 0.16, 0.84);
    if (!edge)
        return float3(236, 232, 214);
    return ADS_SQUARES[irem_euclid(ifloor(u * 7.0) + ifloor(v * 7.0) * 7, 4)];
}

// DON'T GO!'s box lid (lid): its two words (word 0, GO_BIG_1; word 1, GO_BIG_2), each in the middle of its line, in yellow block
// letters on red, as wide as the longer word.
float3 ads_lid(int2 param, float u, float v, float3 o) {
    float rows = 13.0, cols = (float)max(word_len(0), word_len(1)) * 4.0 + 1.0;
    int gy = (int)((1.0 - v) * rows) - 1;
    float x = u * cols - 1.0;
    // Rust takes gy's div_euclid and rem_euclid by 7 for its word and row, but only uses them where gy >= 0: there, unsigned
    // division is the same.
    bool lit = false;
    if (gy >= 0) {
        uint word = (uint)gy / 7u, ry = (uint)gy % 7u;
        if (word < 2 && ry < 5) {
            uint len = word_len(word);
            float start = (cols - 1.0 - ((float)len * 4.0 - 1.0)) / 2.0;
            int cx = ifloor(x - start);
            if (cx >= 0) {
                uint i = (uint)cx / 4u, rx = (uint)cx % 4u;
                lit = i < len && rx < 3 && glyph_lit(word_glyph(word, i), (int)ry, (int)rx);
            }
        }
    }
    return lit ? ADS_PEE : float3(200, 30, 40);
}

// The same on the feed (lid_fine): its words set in type, from the field gpu.rs hands over (`lid_at`): yellow, edged dark red.
float3 ads_lid_fine(int2 param, float u, float v, float3 o) {
    float k = lid_at(u * LID_W, (1.0 - v) * LID_H);
    return mixed(mixed(float3(200, 30, 40), float3(96, 8, 16), typed_edge(k, 0.8)), ADS_PEE, typed_edge(k, 0.0));
}
