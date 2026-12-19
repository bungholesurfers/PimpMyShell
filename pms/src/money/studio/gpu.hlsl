// BAD MONEY's studio on the graphics card (gpu.rs, pms-draw's gpu3d.rs): the room behind everything (stage.rs's `room`, the drawing's
// `backdrop`) and the textures of the set and the people (stage.rs's, interview.rs's `sheen`), each as solid's does it, to the
// same arithmetic as far as a graphics card's floats go. What's above this, gpu.rs writes from stage.rs's own numbers: the room's
// colors, lit, and its walls; the textures' named colors; the letters. Keep each as the Rust it's ported from: a test draws every
// camera both ways and compares. What's after it, the drawing, is the one PTV's 3D has too (gpu3d.hlsl).

// The room Jetsung's jacket reflects (iss/earth.rs's `room_maps`, a Cornell box with the Utah teapot in it), and how it's sampled:
// between the four texels round a point, at the one size asked for (gpu3d.rs's `mapped`).
TextureCube<float4> Room : register(t5);
// The arena, as the jacket reflects it after the box's walls fall (studio.rs's `jacket_maps`): none till NOVIDEO's traced it.
TextureCube<float4> Arena : register(t6);
SamplerState RoomSmooth : register(s0);

// --- Helpers ------------------------------------------------------------------------------------------------------------------

// The whole number at or below x, for one not far from 0 (stage.rs's `below`).
int below(float x) {
    int t = (int)x;
    return t - (x < (float)t ? 1 : 0);
}

// A color k as bright, and no brighter than white (solid's `shade`).
float3 shaded(float3 c, float k) {
    return floor(clamp(c * k, 0, 255));
}

// From a to b, t of the way (solid's `mix`).
float3 mixed(float3 a, float3 b, float t) {
    t = saturate(t);
    return floor(a + (b - a) * t);
}

// market.rs's `hash` and `hash2`.
uint hashed(uint x) {
    x ^= x >> 16;
    x *= 0x7feb352du;
    x ^= x >> 15;
    x *= 0x846ca68bu;
    return x ^ (x >> 16);
}

uint hash2(uint a, uint b) {
    return hashed((a * 0x9e3779b9u) ^ hashed(b));
}

// The TVs' letters (tv.rs's `glyph`), each five rows of three dots, a row's three bits after the one above's. Words: 0, P&D; 1,
// the dollar sign; 2, the ring's ON AIR, as it's said in the language that's on (Words[0].x letters, from Words[1]).
uint letters(uint word) {
    if (word == 0) return 3;
    if (word == 1) return 1;
    return Words[0].x;
}

uint glyph(uint word, uint ch) {
    if (word == 0) return PD[min(ch, 2u)];
    if (word == 1) return DOLLAR;
    return Words[1 + (ch >> 2)][ch & 3];
}

// Whether (u, v) of a face (v up from its bottom) is on a lit dot of `word`, laid across the middle of it with a margin of m
// (kit.rs's `lettered`).
bool lettered(uint word, float u, float v, float m) {
    uint n = letters(word);
    if (n == 0) return false;
    float cols = n * 4.0 - 1.0, rows = 5.0;
    float x = (u - m) / (1.0 - 2.0 * m) * cols;
    float y = (1.0 - v - m) / (1.0 - 2.0 * m) * rows;
    if (x < 0 || y < 0 || x >= cols || y >= rows) return false;
    uint cx = (uint)x, cy = (uint)y;
    uint ch = cx / 4, rx = cx % 4;
    if (rx >= 3) return false;
    return ((glyph(word, ch) >> (cy * 3)) & (4u >> rx)) != 0;
}

// --- The room -----------------------------------------------------------------------------------------------------------------

// Which of the back wall's bands a height is in (stage.rs's `wall_band`).
uint wall_band(float y) {
    return (uint)clamp((int)clamp(y * (8.0 / 3.6), -1.0, 9.0), 0, 7);
}

// Whether a point of the walls round the room, `along` them and `up`, is on a gold dollar sign (stage.rs's `dollar`).
bool dollar(float along, float up) {
    up = up * (1.0 / 0.42);
    int row = below(up);
    float a = along * (1.0 / 0.42) + ((row % 2 == 0) ? 0.0 : 0.5);
    float fx = a - below(a), fy = up - row;
    float x = (fx - 0.3) * 7.5, y = (0.8 - fy) * (5.0 / 0.6);
    if (x < 0 || x >= 3 || y < 0 || y >= 5) return false;
    return ((DOLLAR >> ((uint)y * 3)) & (4u >> (uint)x)) != 0;
}

// Which of the floor's colors a point of it is (stage.rs's `floor`).
uint floor_at(float x, float z) {
    float r2 = x * x + (z - MAX_Z) * (z - MAX_Z);
    if (r2 < 1.62 * 1.62) return 0;
    if (r2 < 1.74 * 1.74) return 1;
    return ((below(x * (1.0 / 0.6)) + below(z * (1.0 / 0.6))) % 2 != 0) ? 2 : 3;
}

float ahead_of(float t) {
    return t > 0 ? t : 3.402823466e+38;
}

// The room at the screen's pixel px: which of its floor, walls and ceiling the look through it meets first (stage.rs's `room`).
// Through the plate's camera (gpu3d.rs's `Plate`): where it is (PaintE), which ways its picture's across, up and ahead (PaintR,
// PaintU, PaintA), and a pixel of the screen's width, as it has it (PaintF.x).
float3 room(uint2 px) {
    float w = Size.z, h = Size.w, pixel = PaintF.x;
    float3 eye = PaintE.xyz;
    float3 across = PaintA.xyz + PaintU.xyz * ((h / 2.0 - px.y - 0.5) * pixel);
    float3 d = across + PaintR.xyz * ((px.x + 0.5 - w / 2.0) * pixel);
    float tx = ahead_of(((d.x >= 0 ? ROOM.y : ROOM.x) - eye.x) / d.x);
    float ty = ahead_of(((d.y >= 0 ? ROOF : 0.0) - eye.y) / d.y);
    float tz = ahead_of(((d.z >= 0 ? ROOM.w : ROOM.z) - eye.z) / d.z);
    if (ty <= tx && ty <= tz) {
        if (d.y >= 0) return CEILING;
        return FLOORS[floor_at(eye.x + d.x * ty, eye.z + d.z * ty)];
    }
    if (tz <= tx) {
        float up = eye.y + d.y * tz;
        if (d.z >= 0) return BACK[wall_band(up)];
        return FRONT[dollar(eye.x + d.x * tz + ROOM.z, up) ? 1 : 0];
    }
    bool inked = dollar((d.x >= 0 ? ROOM.y : ROOM.x) + eye.z + d.z * tx, eye.y + d.y * tx);
    return d.x >= 0 ? RIGHT[inked ? 1 : 0] : LEFT[inked ? 1 : 0];
}

// What's behind everything at the plate's pixel p: the room, a pixel of the screen four of the plate's.
float3 backdrop(int2 p) {
    return room(uint2(p) / 2);
}

// --- The textures -------------------------------------------------------------------------------------------------------------

// A monitor's picture, by its own numbers (which it is, and what it shows): a chart up or down, P&D, or candles (`screen`).
float3 screen(int2 p, float u, float v) {
    float3 base = mixed(float3(24, 44, 120), float3(60, 120, 220), v);
    if (p.y == 1)
        return lettered(0, u, v, 0.18) ? GOLD : float3(30, 30, 90);
    if (p.y == 2) {
        uint i = (uint)max(u * 6.0, 0.0);
        float tall = 0.25 + (hash2((uint)p.x, i) % 50) / 100.0;
        bool rising = hash2((uint)p.x ^ 7u, i) % 2 == 0;
        float x = u * 6.0 - i;
        if (x >= 0.3 && x < 0.7 && v > 0.15 && v < 0.15 + tall * 0.7)
            return rising ? float3(40, 230, 90) : float3(255, 70, 60);
        return float3(16, 20, 40);
    }
    bool rising = p.x % 2 == 0;
    float t = u * 3.0;
    int leg = below(t);
    float f = t - leg;
    float wiggle = (leg % 2 == 0 ? f : 1.0 - f) * 0.18;
    float trace = rising ? 0.18 + u * 0.6 + wiggle : 0.82 - u * 0.6 - wiggle;
    if (abs(v - trace) < 0.07)
        return rising ? float3(60, 255, 110) : float3(255, 80, 70);
    if (v * 4.0 - below(v * 4.0) < 0.06)
        return shaded(base, 0.8);
    return base;
}

// The room as a panel of Jetsung's reflects it (interview.rs's `reflected`), seen from the camera: p.y the face's normal, p.x
// which way its u runs (and its v, in bit 30), o where it is; bulging `bulge`, the room's size `level`. In w, how near the edge of
// the panel's look it is, 0 square on to 1 edge on.
float4 reflected(int2 p, float u, float v, float3 o, float bulge, float level) {
    float3 flat = normalize(float3(p.y & 1023, (p.y >> 10) & 1023, (p.y >> 20) & 1023) / 511.5 - 1.0);
    float3 t = normalize(float3(p.x & 1023, (p.x >> 10) & 1023, (p.x >> 20) & 1023) / 511.5 - 1.0);
    float3 b = cross(flat, t) * (((p.x >> 30) & 1) == 1 ? -1.0 : 1.0);
    float3 n = normalize(flat + (t * (u - 0.5) + b * (v - 0.5)) * bulge);
    float3 d = normalize(o - Eye.xyz);
    float along = dot(d, n);
    // The arena's, where the face says so (interview.rs's `in_the_arena`: bit 30 of its second number) and it's there; the room's.
    uint aw, ah, al;
    Arena.GetDimensions(0, aw, ah, al);
    float3 r = d - n * (2.0 * along);
    float3 seen = (((p.y >> 30) & 1) == 1 && aw > 0 ? Arena.SampleLevel(RoomSmooth, r, level).rgb : Room.SampleLevel(RoomSmooth, r, level).rgb) * 255.0;
    return float4(seen, 1.0 - saturate(-along));
}

float3 texel(uint tex, int2 p, float u, float v, float3 o) {
    switch (tex) {
    // The back wall (`wall`), and P&D painted big on it (`wall_letters`).
    case 1:
        return BANDS[wall_band(o.y)];
    case 2:
        return lettered(0, u, v, 0.06) ? float3(255, 150, 70) : BANDS[wall_band(o.y)];
    case 3:
        return screen(p, u, v);
    // The desk's middle panel, a part of it of four (`desk_logo`).
    case 4: {
        float across = (p.x + u) / max(p.y, 1);
        if (lettered(0, across, (v - 0.2) / 0.8, 0.12) || (v >= 0.18 && v < 0.24 && across >= 0.16 && across < 0.84))
            return GOLD;
        return DESK_RED;
    }
    // Frosted glass (`frosted`).
    case 5:
        return mixed(shaded(FROSTED, 0.8), FROSTED, v);
    // The giant coin's face (`coin_face`).
    case 6: {
        float r2 = o.x * o.x + o.y * o.y;
        if (r2 > 0.62 * 0.62)
            return COIN_RIM;
        return lettered(1, (o.x / 0.62 + 1.0) / 2.0, (o.y / 0.62 + 1.0) / 2.0, 0.24) ? COIN_RIM : GOLD;
    }
    // The arrow board's face (`board_face`).
    case 7: {
        float gu = u * 8.0, gv = v * 6.0;
        return (gu - below(gu) > 0.94 || gv - below(gv) > 0.92) ? float3(52, 70, 150) : float3(16, 24, 72);
    }
    // The ring's band, a part of it of eight round the front: ON AIR (`on_air`).
    case 8:
        if (!(v >= 0.18 && v < 0.82))
            return STEEL;
        if (p.y > 0 && lettered(2, (p.x + u) / p.y, (v - 0.18) / 0.64, 0.08))
            return float3(255, 255, 255);
        return float3(236, 34, 30);
    // The shine on Jetsung's black jacket, the room it reflects (interview.rs's `sheen`): p.y its face's normal, p.x which way its
    // u runs (and its v, in bit 30), o where it is; each panel bulging (JACKET_BULGE).
    case 9: {
        // JACKET_BULGE, JACKET_BLUR's size of it.
        float4 seen = reflected(p, u, v, o, 1.4, 1);
        float k = 0.3 + 0.6 * seen.w * seen.w * seen.w;
        float base = 14.0 + 10.0 * v;
        return floor(clamp(base + float3(0, 0, 6) + seen.rgb * k, 0, 255));
    }
    // His mirrored shades (interview.rs's `lenses`): the same, bulging LENS_BULGE, the room at its sharpest.
    case 10: {
        float4 seen = reflected(p, u, v, o, 0.5, 0);
        float k = 0.75 + 0.2 * seen.w * seen.w * seen.w;
        return floor(clamp(float3(8, 10, 16) + seen.rgb * k, 0, 255));
    }
    default:
        return float3(255, 0, 255);
    }
}
