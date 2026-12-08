// PTV's 3D on the graphics card (iss/gpu.rs): solid.rs's helpers, to the same arithmetic as far as a graphics card's floats go,
// for the textures' twins after this (bumps.hlsl and the rest). Before this, gpu.rs writes the constants: the draw's `Ctx` (Ct,
// Cf, Cfill, Cwave, Cspray, Cdrips, Ctank; Cshadow, 1 if there's a shadow, at Cshadow_x, Cshadow_r big), the frame's words, and
// the glyphs the textures spell with.
//
// A color is a float3 of whole numbers from 0 to 255, as solid's `Rgb` is.

// --- solid.rs's helpers -------------------------------------------------------------------------------------------------------

// solid's `noise`: FNV-1a over each number's low 32 bits, then mixed; a whole number from 0 to 255.
uint noise_step(uint h, int v) {
    return (h ^ asuint(v)) * 16777619u;
}

int noise_end(uint h) {
    h ^= h >> 13;
    h *= 0x5BD1E995u;
    return (int)((h ^ (h >> 15)) & 255u);
}

int noise1(int a) {
    return noise_end(noise_step(2166136261u, a));
}

int noise2(int a, int b) {
    return noise_end(noise_step(noise_step(2166136261u, a), b));
}

int noise3(int a, int b, int c) {
    return noise_end(noise_step(noise_step(noise_step(2166136261u, a), b), c));
}

int noise4(int a, int b, int c, int d) {
    return noise_end(noise_step(noise_step(noise_step(noise_step(2166136261u, a), b), c), d));
}

// Rust's f32 `rem_euclid`: what's left of x after whole m's, never below 0.
float rem(float x, float m) {
    float r = fmod(x, m);
    return r < 0 ? r + abs(m) : r;
}

// Rust's f32 `fract`: x less its whole part toward 0 (so below 0 for x below 0; HLSL's frac is x - floor(x), which isn't it).
float fract_rs(float x) {
    return x - trunc(x);
}

// `x.floor() as i64`.
int ifloor(float x) {
    return (int)floor(x);
}

// Rust's i64 `%` (the remainder toward 0, its sign the dividend's), `/` (toward 0), `rem_euclid` and `div_euclid`: for b above 0.
int irem(int a, int b) {
    uint r = (uint)abs(a) % (uint)b;
    return a < 0 ? -(int)r : (int)r;
}

int idiv(int a, int b) {
    uint q = (uint)abs(a) / (uint)b;
    return a < 0 ? -(int)q : (int)q;
}

int irem_euclid(int a, int b) {
    int r = irem(a, b);
    return r < 0 ? r + b : r;
}

int idiv_euclid(int a, int b) {
    return (a - irem_euclid(a, b)) / b;
}

// `(lo..hi).contains(&x)` and `(lo..=hi).contains(&x)`.
bool within(float x, float lo, float hi) {
    return lo <= x && x < hi;
}

bool within_inclusive(float x, float lo, float hi) {
    return lo <= x && x <= hi;
}

float clamp01(float t) {
    return clamp(t, 0.0, 1.0);
}

// solid's `ease`: slow in, slow out, from 0 to 1.
float ease(float t) {
    t = clamp01(t);
    return t * t * (3.0 - 2.0 * t);
}

// solid's `shade`: a color k as bright, and no brighter than white.
float3 shaded(float3 c, float k) {
    return floor(clamp(c * k, 0.0, 255.0));
}

// solid's `mix`: from a to b, t of the way (held to 0..1).
float3 mixed(float3 a, float3 b, float t) {
    t = clamp01(t);
    return floor(clamp(a + (b - a) * t, 0.0, 255.0));
}

// solid's `hue`: 0 to 1 round the wheel.
float3 hue(float h) {
    h = rem(h, 1.0) * 6.0;
    uint i = min((uint)max(h, 0.0), 5u);
    float f = fract_rs(h);
    float up = floor(clamp(255.0 * f, 0.0, 255.0)), down = floor(clamp(255.0 * (1.0 - f), 0.0, 255.0));
    if (i == 0) return float3(255, up, 0);
    if (i == 1) return float3(down, 255, 0);
    if (i == 2) return float3(0, 255, up);
    if (i == 3) return float3(0, down, 255);
    if (i == 4) return float3(up, 0, 255);
    return float3(255, 0, down);
}

// --- Letters ------------------------------------------------------------------------------------------------------------------

// Whether dot rx (0 to 2, left to right) of row ry (0 to 4, top down) of a glyph is lit: a glyph is tv.rs's `glyph` packed, each
// row's three bits after the row above's (GLYPH_DOLLAR and the rest, from gpu.rs), as `glyph(ch)[ry] & (4 >> rx) != 0`.
bool glyph_lit(uint g, int ry, int rx) {
    if (ry < 0 || ry > 4 || rx < 0 || rx > 2) return false;
    return ((g >> (uint)(ry * 3)) & (4u >> (uint)rx)) != 0;
}

// The frame's words, as gpu.rs hands them over (translated, so not known here): how many letters word `w` has, and its letter i.
uint word_len(uint w) {
    return Words[0][w];
}

uint word_glyph(uint w, uint i) {
    uint at = 1 + w * 4 + (i >> 2);
    return at < 9 ? Words[at][i & 3] : 0;
}

// bumps.rs's `P_SMALL`, the little P on the TVs once they've turned: whether its cell (gx across, gy down) is lit.
static const uint P_SMALL_ROWS[7] = { 30u, 27u, 27u, 30u, 24u, 24u, 24u };

bool p_small(int gx, int gy) {
    if (gx < 0 || gx > 4 || gy < 0 || gy > 6) return false;
    return ((P_SMALL_ROWS[gy] >> (uint)(4 - gx)) & 1u) != 0;
}
