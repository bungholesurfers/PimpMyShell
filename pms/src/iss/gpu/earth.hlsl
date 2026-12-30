// PTV's Earth, as the graphics card draws it behind a frame (iss/earth.rs's `Globe`, to the same arithmetic): the real one,
// from NASA's maps (assets/earth, handed over as they are: gpu3d.rs's `Map`), turned to where the station is over it and lit by
// where the Sun is. PaintE.xyz is the way to its middle and PaintE.w its angle from there to its limb; PaintG, PaintH and PaintJ
// turn a direction of the scene's into its own frame; PaintF.xyz is the Sun there.
//
// Ringworld, the ring over Illinois, is earth.rs's too (`ring_half`), and drawn here the same.
//
// One thing of solid's has no twin here: a set's small Earth, told in a set's few colors (earth.rs's `Drawing::small`). A set's
// picture is never the graphics card's, and where a test has it paint a sky as a set would, Earth is too big in it for that.

// The land's colors, the sea's, how much of each texel is land, and the lights at night (the square root of how bright).
TextureCube<float4> EarthLand : register(t5);
TextureCube<float4> EarthSea : register(t6);
TextureCube<float> EarthShore : register(t7);
TextureCube<float> EarthLights : register(t8);
// Between texels, and between sizes.
SamplerState EarthSmooth : register(s0);
// The clouds this hour, how much over each place, from 72 degrees north to 72 south (iss/clouds.rs: gpu3d.rs's `Live`), if
// they've come (none bound reads as none), and their sampler, which wraps round across.
Texture2D<float> EarthClouds : register(t9);
SamplerState EarthRound : register(s1);

static const float3 EARTH_SUNLIGHT = float3(255, 246, 226);
static const float3 EARTH_AIR = float3(104, 164, 255);
static const float3 EARTH_SUNSETS_LOW = float3(255, 172, 96);
static const float3 EARTH_SUNSETS_HIGH = float3(196, 34, 10);
static const float3 EARTH_CITY = float3(255, 206, 132);
static const float3 EARTH_NIGHT = float3(2, 3, 8);
static const float EARTH_EXPOSE = 1.25;
static const float3 EARTH_CLOUD = float3(232, 236, 242);

float earth_smooth(float e0, float e1, float x) {
    float t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

float3 earth_unit(float3 a) {
    float l = sqrt(dot(a, a));
    return a * (l > 0 ? 1.0 / l : 1.0);
}

// A direction of the scene's, in the Earth's own frame.
float3 earth_turned(float3 d) {
    return float3(dot(PaintG.xyz, d), dot(PaintH.xyz, d), dot(PaintJ.xyz, d));
}

// How much cloud is over the point n of the Earth (clouds.rs's `at`), where a look spans `foot` of a radian of it across.
float earth_clouds(float3 n, float foot) {
    float lat = degrees(asin(clamp(n.z, -1.0, 1.0)));
    float thin = 1.0 - clamp((abs(lat) - 64.0) / (72.0 - 64.0), 0.0, 1.0);
    uint w, h, levels;
    EarthClouds.GetDimensions(0, w, h, levels);
    if (thin <= 0.0 || w == 0)
        return 0.0;
    float lon = degrees(atan2(n.y, n.x));
    float level = round(log2(max(foot * w / 6.28318531, 1.0)));
    return EarthClouds.SampleLevel(EarthRound, float2((lon + 180.0) / 360.0, (72.0 - lat) / 144.0), level) * thin;
}

// The Earth at a point of it (earth.rs's `lit`): n straight up there, sun the way to the Sun and eye the way to whoever's
// looking, all in its own frame; where a look spans `foot` of a radian of it across.
float3 earth_ground(float3 n, float3 sun, float3 eye, float foot) {
    float span = log2(max(foot, 1e-9));
    uint w, h, levels;
    EarthLand.GetDimensions(0, w, h, levels);
    float3 land = EarthLand.SampleLevel(EarthSmooth, n, max(span + log2(w * 0.5), 0.0)).rgb * 255.0;
    EarthSea.GetDimensions(0, w, h, levels);
    float3 sea = EarthSea.SampleLevel(EarthSmooth, n, max(span + log2(w * 0.5), 0.0)).rgb * 255.0;
    EarthShore.GetDimensions(0, w, h, levels);
    float shore = EarthShore.SampleLevel(EarthSmooth, n, max(span + log2(w * 0.5), 0.0));
    float bigger = clamp(1.0 / (max(foot, 1e-9) * w * 0.5), 1.0, 8.0);
    float is_land = clamp(0.5 + (shore - 0.5) * bigger, 0.0, 1.0);
    float cloud = earth_clouds(n, foot);
    float to_sun = dot(n, sun), up = max(dot(n, eye), 0.0);
    float day = earth_smooth(-0.1, 0.2, to_sun);
    float light = day * (0.3 + 0.7 * sqrt(max(to_sun, 0.0))) * EARTH_EXPOSE;
    float3 c = (sea + (land - sea) * is_land) * light;
    float mirror = max(dot(n, earth_unit(sun + eye)), 0.0);
    float m8 = mirror * mirror * mirror * mirror;
    m8 = m8 * m8;
    float m64 = m8 * m8 * m8 * m8;
    m64 = m64 * m64;
    float glint = (m64 * m64 * 0.85 + m8 * m8 * 0.12) * (1.0 - is_land) * day * (1.0 - cloud);
    c += EARTH_SUNLIGHT * glint;
    c = c + (EARTH_CLOUD * light - c) * (cloud * 0.92);
    float air = (1.0 - up) * (1.0 - up) * (1.0 - up);
    c = c + (EARTH_AIR * min(light, 1.0) - c) * (0.12 + 0.58 * air);
    float dark = 1.0 - earth_smooth(-0.2, 0.0, to_sun);
    EarthLights.GetDimensions(0, w, h, levels);
    float l = EarthLights.SampleLevel(EarthSmooth, n, max(span + log2(w * 0.5), 0.0));
    return c + EARTH_NIGHT * (1.0 - day) + EARTH_CITY * (l * l * dark * 1.5 * (1.0 - 0.85 * cloud));
}

// The way the middle of the two by two of the frame's pixels that (fx, fy) is one of looks, through the sky's camera (paint.hlsl
// says what PaintR, PaintU and PaintA are). Earth is looked at once for the four, as solid looks at it: the frame's halved to
// the picture, and four the same lose nothing to that, where four that differ each lose a part of a level.
float3 earth_way(float fx, float fy) {
    float cx = floor(fx / 2.0) * 2.0 + 1.0, cy = floor(fy / 2.0) * 2.0 + 1.0;
    return earth_unit(PaintA.xyz + PaintR.xyz * ((cx - PaintR.w / 2.0) / PaintA.w) + PaintU.xyz * ((PaintU.w / 2.0 - cy) / PaintA.w));
}

// The look along d (one long) with c behind it, of Earth and its air alone (earth.rs's `Drawing::globe_through`), on a picture
// whose pixels each span `px` of a radian of the sky across, a look for every `each` of them across.
float3 earth_globe(float3 c, float3 d, float px, float each) {
    float3 e = PaintE.xyz, sun = PaintF.xyz;
    float erad = PaintE.w;
    float sin_r = sin(erad), cos_r = cos(erad);
    float far = 1.0 / sin_r;
    float behind = erad > 0.1 ? 0.0 : earth_smooth(0.99977, 0.999925, dot(earth_turned(e), sun));
    float reach = max((0.02 + 0.04 * behind) * tan(erad), 3.0 * px);
    float look = px * each, span = px * sqrt(each);
    float along = dot(d, e);
    if (along < cos(min(erad + reach + 2.0 * look, 3.14159265)))
        return c;
    float aside = sqrt(max(1.0 - along * along, 0.0));
    float past = aside * cos_r - along * sin_r;
    float b = far * along;
    if (past > 0.0 && past < reach) {
        float3 near = earth_turned(earth_unit(d * b - e * far));
        float thin = 1.0 - past / reach;
        float k = thin * thin * (0.04 + 0.66 * earth_smooth(-0.3, 0.3, dot(near, sun)));
        c = c * (1.0 - k) + EARTH_AIR * k;
    }
    float cover = clamp(0.5 - past / look, 0.0, 1.0);
    if (cover > 0.0) {
        float t = b - sqrt(max(b * b - (far * far - 1.0), 0.0));
        float3 n = earth_turned(earth_unit(d * t - e * far));
        float3 eye = earth_turned(-d);
        float foot = span * t / sqrt(max(dot(n, eye), 0.05));
        c = c + (earth_ground(n, sun, eye, foot) - c) * cover;
    }
    if (behind > 0.0) {
        float thin = clamp(1.0 - max(past, 0.0) / reach, 0.0, 1.0);
        float near = clamp(1.0 - (1.0 - dot(earth_turned(d), sun)) / (2.0 * sin_r * sin_r), 0.0, 1.0);
        float k = behind * thin * (0.25 + 0.75 * near) * (1.0 - cover);
        c = c * (1.0 - k) + (EARTH_SUNSETS_HIGH + (EARTH_SUNSETS_LOW - EARTH_SUNSETS_HIGH) * (thin * thin)) * k;
    }
    return c;
}

// --- Ringworld (earth.rs's, to the same arithmetic) -----------------------------------------------------------------------------
// Halo's lore figures for its rings (10,000 km across, 318 km wide, 22.3 km thick) in the Earth's radii, over Illinois.

static const float RING_RADIUS = 5000.0 / 6371.0;
static const float RING_WIDTH = 318.0 / 6371.0;
static const float RING_DEEP = 2.0 * 22.3 / 6371.0;
static const float3 RING_AXIS = float3(0.0106957, -0.7659698, 0.6427876);
static const float3 RING_EAST = float3(0.9999025, 0.0139622, 0.0);
static const float3 RING_NORTH = float3(-0.0089747, 0.642725, 0.7660444);
static const float RING_HIGH = 1.2;
static const float3 RING_MIDDLE = RING_AXIS * (1.0 + RING_HIGH);
static const int RING_CELLS = 720;
static const float3 RING_MEAN = float3(104.55, 133.31, 117.23);
static const float3 RING_WATER = float3(38, 84, 150);
static const float3 RING_GRASS = float3(72, 130, 60);
static const float3 RING_FOREST = float3(40, 88, 48);
static const float3 RING_DRY = float3(156, 132, 88);
static const float3 RING_ROCK = float3(176, 172, 164);
static const float3 RING_CLOUD = float3(236, 238, 242);
static const float3 RING_HULL = float3(132, 136, 148);
static const float3 RING_WALL = float3(176, 178, 188);
static const int RING_STEPS = 4;
static const float RING_DIM = 0.1;
static const float RING_FAINT = 0.3;

// A patch of its land (earth.rs's `ring_cell`).
float3 ring_cell(int i) {
    i = ((i % RING_CELLS) + RING_CELLS) % RING_CELLS;
    int n = noise2(i, 0x5249);
    float3 ground = n < 64 ? RING_WATER : (n < 150 ? RING_GRASS : (n < 196 ? RING_FOREST : (n < 236 ? RING_DRY : RING_ROCK)));
    return noise2(i, 0x4E47) > 190 ? ground + (RING_CLOUD - ground) * 0.6 : ground;
}

// One half of it along dd from eye (earth.rs's `ring_half`): x its cover, yzw its color; depth and phi how far along the look it
// is and where round.
float4 ring_half(float3 eye, float3 dd, float3 u, float3 v, float seed, float3 sun, float look, out float depth, out float phi) {
    float r = RING_RADIUS;
    float3 w = RING_MIDDLE - eye;
    depth = 0.0;
    phi = seed;
    float s, co, dk;
    float3 k, k1, sig, sig1;
    [unroll] for (int step = 0; step <= RING_STEPS; step++) {
        sincos(phi, s, co);
        k = w + r * (co * u + s * v);
        k1 = r * (co * v - s * u);
        dk = dot(dd, k);
        if (dk <= 1e-3)
            return float4(0, 0, 0, 0);
        sig = k / dk - dd;
        float dk1 = dot(dd, k1) / dk;
        sig1 = (k1 - k * dk1) / dk;
        if (step < RING_STEPS)
            phi -= clamp(dot(sig, sig1) / max(dot(sig1, sig1), 1e-12), -0.5, 0.5);
    }
    float3 o = co * u + s * v;
    float run = max(sqrt(dot(sig1, sig1)), 1e-9);
    float3 tt = sig1 / run;
    float3 perp = sig - tt * dot(sig, tt);
    float across = sqrt(dot(perp, perp));
    float3 m = across > 1e-9 ? perp / across : earth_unit(cross(dd, tt));
    float off = sqrt(dot(sig, sig));
    float3 a = RING_AXIS;
    float ka = dot(dd, a) / dk, ko = dot(dd, o) / dk;
    float3 ga = (a - k * ka) / dk, go = (o - k * ko) / dk;
    float half_w = 0.5 * (RING_WIDTH * abs(dot(ga, m)) + RING_DEEP * abs(dot(go, m)));
    float cover = clamp((min(off + 0.5 * look, half_w) - max(off - 0.5 * look, -half_w)) / look, 0.0, 1.0);
    cover = max(cover, RING_FAINT * max(1.0 - off / look, 0.0));
    if (cover <= 0.0)
        return float4(0, 0, 0, 0);
    float far = sqrt(dot(k, k));
    float3 kh = k / far;
    float3 p = RING_MIDDLE + r * o;
    float toward = dot(p, sun);
    float lit = toward < 0.0 ? earth_smooth(0.97, 1.03, sqrt(max(dot(p, p) - toward * toward, 0.0))) : 1.0;
    float facing = dot(o, kh);
    float3 band;
    if (facing > 0.0) {
        float round_ = atan2(dot(o, RING_NORTH), dot(o, RING_EAST));
        float x = (round_ / 6.28318531 + 0.5) * RING_CELLS;
        float fl = floor(x);
        int i = (int)fl;
        float f = x - fl;
        float3 g0 = ring_cell(i), g1 = ring_cell(i + 1);
        float3 ground = g0 + (g1 - g0) * (f * f * (3.0 - 2.0 * f));
        float spans = look / run * RING_CELLS / 6.28318531;
        ground = ground + (RING_MEAN - ground) * earth_smooth(0.6, 2.5, spans);
        band = ground * (RING_DIM + 1.1 * max(-dot(o, sun), 0.0) * lit);
    } else {
        float on = max(dot(o, sun), 0.0) * lit;
        float g = max(dot(o, earth_unit(sun - kh)), 0.0);
        float g2 = g * g, g4 = g2 * g2;
        float g16 = g4 * g4 * g4 * g4;
        float glint = g16 * g16 * g2 * 0.6 * (on > 0.0 ? 1.0 : 0.0) * lit;
        band = RING_HULL * (RING_DIM + 0.95 * on) + EARTH_SUNLIGHT * glint;
    }
    float3 wall_n = dot(a, kh) < 0.0 ? a : -a;
    float wall_light = RING_DIM + 0.95 * max(dot(wall_n, sun), 0.0) * lit;
    float wb = RING_WIDTH * abs(facing), ww = RING_DEEP * abs(dot(a, kh));
    float sum = max(wb + ww, 1e-9);
    depth = dk;
    return float4(cover, (band * wb + RING_WALL * wall_light * ww) / sum);
}

// Whether a look passes nowhere near it (earth.rs's `ring_far_from`; what's behind Earth is worked out here all the same, and
// covered by it).
bool ring_far_from(float3 w, float3 dd, float da, float look) {
    float r = RING_RADIUS;
    float furthest = sqrt(dot(w, w)) + r + RING_WIDTH;
    float near_ = 0.5 * RING_WIDTH + RING_DEEP + 1.5 * look * furthest;
    float up = -dot(w, RING_AXIS);
    float from_, to_;
    if (abs(da) < 1e-6) {
        if (abs(up) > near_)
            return true;
        from_ = 0.0;
        to_ = furthest;
    } else {
        float t1 = (-near_ - up) / da, t2 = (near_ - up) / da;
        from_ = min(t1, t2);
        to_ = max(t1, t2);
    }
    from_ = max(from_, 0.0);
    to_ = min(to_, furthest);
    if (from_ > to_)
        return true;
    float3 flat_eye = -w - RING_AXIS * up, flat_dd = dd - RING_AXIS * da;
    float nearest = -dot(flat_eye, flat_dd) / max(dot(flat_dd, flat_dd), 1e-12);
    float3 pl = flat_eye + flat_dd * clamp(nearest, from_, to_);
    float3 pa = flat_eye + flat_dd * from_, pb = flat_eye + flat_dd * to_;
    float low = dot(pl, pl), high = max(dot(pa, pa), dot(pb, pb));
    float inner = max(r - near_, 0.0), outer = r + near_;
    return low > outer * outer || high < inner * inner;
}

// c under one half of it, x its cover and yzw its color.
float3 ring_layer(float3 c, float4 h) {
    return c * (1.0 - h.x) + h.yzw * h.x;
}

// The look along d (one long) with c behind it (earth.rs's `Drawing::through`): Earth and its air, and Ringworld's two halves,
// the furthest first.
float3 earth_over(float3 c, float3 d, float px, float each) {
    float3 e = PaintE.xyz, sun = PaintF.xyz;
    float far = 1.0 / sin(PaintE.w);
    float look = px * each;
    float3 eye = -earth_turned(e) * far;
    float3 to = RING_MIDDLE - eye;
    float gap = sqrt(dot(to, to)), reach_ring = RING_RADIUS + RING_WIDTH;
    float3 way = earth_unit(PaintG.xyz * to.x + PaintH.xyz * to.y + PaintJ.xyz * to.z);
    float ring_cos = gap > reach_ring * 1.01 ? cos(min(asin(reach_ring / gap) + 2.0 * look, 3.14159265)) : -2.0;
    float3 dd = earth_turned(d), a = RING_AXIS;
    float da = dot(dd, a);
    // The ring's two halves, where the look's near it (none: Earth alone). Each half, and Earth, asked for in one place, as the compiler
    // writes them out again everywhere they're asked for.
    float4 h0 = float4(0, 0, 0, 0), h1 = float4(0, 0, 0, 0);
    float t0 = 0.0, t1 = 0.0, p0, p1;
    if (!(dot(d, way) < ring_cos) && !ring_far_from(to, dd, da, look)) {
        bool along = abs(da) > 0.7;
        float3 u, v;
        float seed;
        if (along) {
            float t = dot(to, a) / da;
            float3 q = eye + dd * t - RING_MIDDLE;
            float3 flat_ = q - a * dot(q, a);
            u = dot(flat_, flat_) > 1e-12 ? earth_unit(flat_) : RING_EAST;
            v = cross(a, u);
            seed = 0.0;
        } else {
            v = earth_unit(dd - a * da);
            u = cross(v, a);
            float t = dot(to, v) / dot(dd, v);
            float x = dot(eye + dd * t - RING_MIDDLE, u);
            seed = acos(clamp(x / RING_RADIUS, -1.0, 1.0));
        }
        h0 = ring_half(eye, dd, u, v, -seed, sun, look, t0, p0);
        if (!along) {
            h1 = ring_half(eye, dd, u, v, seed, sun, look, t1, p1);
            float apart = rem(p1 - p0 + 3.14159265, 6.28318531) - 3.14159265;
            if (h0.x > 0.0 && abs(apart) * RING_RADIUS < look * t0)
                h1 = float4(0, 0, 0, 0);
        }
        if (h1.x > 0.0 && t1 > t0) {
            float4 hs = h0; h0 = h1; h1 = hs;
            float ts = t0; t0 = t1; t1 = ts;
        }
    }
    float middle = far * dot(d, e);
    if (h0.x > 0.0 && t0 > middle)
        c = ring_layer(c, h0);
    if (h1.x > 0.0 && t1 > middle)
        c = ring_layer(c, h1);
    c = earth_globe(c, d, px, each);
    if (h0.x > 0.0 && t0 <= middle)
        c = ring_layer(c, h0);
    if (h1.x > 0.0 && t1 <= middle)
        c = ring_layer(c, h1);
    return c;
}
