// PTV NEWS's textures on the graphics card (news.rs): the desk's front and the wall of record sleeves behind it, each as news.rs
// does it, to the same arithmetic as far as a graphics card's floats go. Neither uses the draw's Ctx. Keep each as the Rust it's
// ported from: a test draws every show both ways and compares.

// --- The colors -----------------------------------------------------------------------------------------------------------------

static const float3 NEWS_PEE = float3(246, 210, 46);
static const float3 NEWS_PINK = float3(246, 120, 176);
static const float3 NEWS_WALL = float3(18, 16, 44);

// The sleeves' colors, of 1985 (`sleeves`'s COLORS).
static const float3 NEWS_SLEEVE_COLORS[7] = {
    float3(220, 60, 150), float3(40, 190, 200), float3(240, 200, 60), float3(140, 70, 200), float3(240, 110, 60), float3(60, 120, 220),
    float3(230, 230, 236)
};

// --- The textures ---------------------------------------------------------------------------------------------------------------

// The desk's front: a pale top edge, a band of pee between pink lines, on navy (`desk_front`).
float3 news_desk_front(int2 param, float u, float v, float3 o) {
    if (v > 0.93)
        return float3(200, 204, 216);
    if (within(v, 0.5, 0.7))
        return NEWS_PEE;
    if (within(v, 0.42, 0.45) || within(v, 0.76, 0.79))
        return NEWS_PINK;
    return float3(26, 32, 78);
}

// The wall behind the desk: record sleeves, in the colors of 1985, a record peeking out of some (`sleeves`).
float3 news_sleeves(int2 param, float u, float v, float3 o) {
    float size = 0.46;
    int gx = ifloor(o.x / size), gy = ifloor(o.y / size);
    float fx = rem(o.x / size, 1.0), fy = rem(o.y / size, 1.0);
    if (!within(fx, 0.08, 0.92) || !within(fy, 0.08, 0.92))
        return NEWS_WALL;
    int n = noise3(gx, gy, 7);
    float3 c = NEWS_SLEEVE_COLORS[(uint)n % 7u];
    float dx = fx - 0.5, dy = fy - 0.5;
    if ((uint)n % 3u == 0 && dx * dx + dy * dy < 0.09)
        return dx * dx + dy * dy < 0.012 ? shaded(c, 0.5) : float3(24, 24, 28);
    return shaded(c, 0.34);
}
