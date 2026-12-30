// The skate park's light, baked on the graphics card (card.rs): what gi.rs's bake does on the processor, number for number (the same
// tree, the same dice, the same rounds), with more of them.

// A triangle (gi.rs's `Tri`): its first corner with its face, its edges (the first with whether it's too thin to shadow), its corners'
// places across its face.
struct Tri { float4 v0f; float4 e1; float4 e2; float4 uv01; float4 uv2; };
struct Node4 { float4 b[6]; uint4 kid; uint4 count; };
// A tile on its face: the face's corners, with which of its tiles it is (across, down) of how many in their w; the way it faces.
struct Patch { float4 p[4]; float4 n; };
// A bit of what glows: a triangle (its area and those before it's in v0's w), and the way it faces.
struct Bit { float4 v0; float4 e1; float4 e2; float4 n; };
// What glows, as one light: what it gives off and its area; its first bit and how many.
struct Glow { float4 rgb_area; uint4 bits; };

StructuredBuffer<Tri> Tris : register(t0);
StructuredBuffer<Node4> Nodes : register(t1);
// Each face: what it gives back (rgb, as light) or off (as it's drawn), and what it is (0 gives, 1 glows, 2 gone, 3 glows and is
// looked at as a light).
StructuredBuffer<float4> Stuff : register(t2);
// Each face's map: tiles across, down, its first tile, and whether it has one.
StructuredBuffer<uint4> Maps : register(t3);
// Each tile: texels across, down, its first texel.
StructuredBuffer<uint4> Tiles : register(t4);
StructuredBuffer<Patch> Patches : register(t5);
// Each texel: which way it faces, and its tile, as bits.
StructuredBuffer<float4> Texels : register(t6);
// Each lamp, three: where and its spot's edge, its way and its full middle, its light.
StructuredBuffer<float4> Lamps : register(t7);
// Each tile's lamps: where each tile's list begins (one more than there are tiles), then the lists.
StructuredBuffer<uint> LampsFor : register(t8);
StructuredBuffer<Bit> Bits : register(t9);
StructuredBuffer<Glow> Glows : register(t10);
// Each tile's glowing lights, as its lamps are: each which, and how likely it and those before it are, as bits.
StructuredBuffer<uint2> GlowsFor : register(t11);
// The texels in the order they're worked through.
StructuredBuffer<uint> Order : register(t12);
// What a pass reads: the light so far (round_cs, probe_cs), or what it adds up or smooths; and where each probe stands.
StructuredBuffer<float4> Lit : register(t13);
StructuredBuffer<float4> Other : register(t14);
// The light there was before, as it's drawn (packed): what pack_cs shows the new over.
StructuredBuffer<uint> Old : register(t15);
RWStructuredBuffer<float4> Out : register(u0);
RWStructuredBuffer<float4> Bounced : register(u1);
// The light as it's drawn, packed (pack_cs).
RWStructuredBuffer<uint> Packed : register(u2);

cbuffer Bake : register(b0) {
    float4 Sun;      // its way, and how much (gi.rs's SUN times how much it's up)
    float4 Earth;
    float Sky;       // the sky's, where a ray meets nothing, as light
    float NoMap;     // a face with no map: about as lit as one facing the light there, as light
    float Lamplight; // how much of the lamps' light shows (gi.rs's lamplight)
    uint Count;      // how many of what this pass works on
    uint From;       // the first, this dispatch
    uint Till;       // and the one after its last
    uint Round;
    uint Rays;       // ways each looks: none, the lights' own only
    uint TileCount;
    uint LampCount;
    float Much;      // how much this round's counts, of what comes straight and of what's bounced (gi.rs's counts)
    float More;
    uint Over;       // pack_cs: whether it's over the light there was (Old), Much of the way to the new
    uint3 Pad;
};

static const float TAU = 6.28318530718;
// How far from a texel's middle the light it holds is found, in texels (gi.rs's `TENT`).
static const float TENT = 1.2;

// A picture's numbers as light (gi.rs's decode): what comes straight is as it's drawn; it bounces as light.
float3 decode(float3 x) {
    return pow(max(x, 0.0), 2.2);
}

float dice(uint a, uint b, uint c) {
    uint h = (a * 0x9E3779B9u) ^ (b * 0x85EBCA6Bu) ^ (c * 0xC2B2AE35u);
    h ^= h >> 16;
    h *= 0x7FEB352Du;
    h ^= h >> 15;
    h *= 0x846CA68Bu;
    h ^= h >> 16;
    return (float)(h >> 8) / 16777216.0;
}

// r (0 to 1, evenly) spread round a texel's middle as a tent is: most near it, none TENT texels off (gi.rs's `tent`).
float tent(float r) {
    return TENT * (r < 0.5 ? sqrt(2.0 * r) - 1.0 : 1.0 - sqrt(2.0 - 2.0 * r));
}

// Numbers from 0 to 1 spread evenly however many are taken (gi.rs's spread1 and on).
float spread1(float from, uint k) {
    return frac(from + (float)(k + 1) * 0.618034);
}
float2 spread2(float2 from, uint k) {
    return frac(from + (float)(k + 1) * float2(0.7548777, 0.5698403));
}
// Eight together, in two fours: all that a texel's round picks at once (gi.rs's spread8).
float4 spread8a(float4 from, uint k) {
    return frac(from + (float)(k + 1) * float4(0.9215993, 0.8493453, 0.7827561, 0.7213874));
}
float4 spread8b(float4 from, uint k) {
    return frac(from + (float)(k + 1) * float4(0.6648302, 0.612707, 0.5646704, 0.5203999));
}

void square_to(float3 n, out float3 t, out float3 s) {
    float3 other = abs(n.x) > 0.9 ? float3(0.0, 1.0, 0.0) : float3(1.0, 0.0, 0.0);
    t = normalize(cross(other, n));
    s = cross(n, t);
}

float3 out_of(float3 n, float2 r) {
    float3 t, s;
    square_to(n, t, s);
    float phi = TAU * r.x;
    float o = sqrt(r.y);
    float z = sqrt(max(1.0 - r.y, 0.0));
    return normalize(t * (o * cos(phi)) + s * (o * sin(phi)) + n * z);
}

// What the ray from o along d meets the front of first before most: the triangle (or 0xffffffff), how far, where on its face. `any`: the first
// found will do.
struct Met { uint tri; float t; float u; float v; };

Met meet(float3 o, float3 d, float most, bool any) {
    Met m;
    m.tri = 0xffffffffu;
    m.t = most;
    m.u = 0.0;
    m.v = 0.0;
    float3 inv = float3(abs(d.x) < 1e-12 ? 1e12 * sign(d.x + 1e-30) : 1.0 / d.x, abs(d.y) < 1e-12 ? 1e12 * sign(d.y + 1e-30) : 1.0 / d.y, abs(d.z) < 1e-12 ? 1e12 * sign(d.z + 1e-30) : 1.0 / d.z);
    bool3 flip = inv < 0.0;
    uint kids[48];
    uint counts[48];
    float ats[48];
    uint top = 1;
    kids[0] = 0;
    counts[0] = 0;
    ats[0] = 0.0;
    float b1 = 0.0, b2 = 0.0;
    [loop]
    while (top > 0) {
        top--;
        uint kid = kids[top];
        uint count = counts[top];
        if (ats[top] > m.t) {
            continue;
        }
        if (count == 0) {
            Node4 n = Nodes[kid];
            float4 nx = flip.x ? n.b[3] : n.b[0], fx = flip.x ? n.b[0] : n.b[3];
            float4 ny = flip.y ? n.b[4] : n.b[1], fy = flip.y ? n.b[1] : n.b[4];
            float4 nz = flip.z ? n.b[5] : n.b[2], fz = flip.z ? n.b[2] : n.b[5];
            float4 t0 = max(max((nx - o.x) * inv.x, (ny - o.y) * inv.y), max((nz - o.z) * inv.z, 0.0));
            float4 t1 = min(min((fx - o.x) * inv.x, (fy - o.y) * inv.y), min((fz - o.z) * inv.z, m.t));
            uint from = top;
            [unroll]
            for (uint c = 0; c < 4; c++) {
                if (t0[c] <= t1[c] && top < 48) {
                    // In order, the nearest last (on top).
                    uint i = top;
                    while (i > from && ats[i - 1] < t0[c]) {
                        kids[i] = kids[i - 1];
                        counts[i] = counts[i - 1];
                        ats[i] = ats[i - 1];
                        i--;
                    }
                    kids[i] = n.kid[c];
                    counts[i] = n.count[c];
                    ats[i] = t0[c];
                    top++;
                }
            }
            continue;
        }
        bool found = false;
        for (uint k = kid; k < kid + count; k++) {
            Tri tr = Tris[k];
            // What's too thin to shadow (gi.rs's `Tri::thin`) is in nothing's way to a light.
            if (any && tr.e1.w > 0.5) {
                continue;
            }
            float3 q = cross(d, tr.e2.xyz);
            float det = dot(tr.e1.xyz, q);
            if (det < 1e-12) {
                continue;
            }
            float3 s = o - tr.v0f.xyz;
            float c1 = dot(s, q) / det;
            if (c1 < 0.0 || c1 > 1.0) {
                continue;
            }
            float3 r = cross(s, tr.e1.xyz);
            float c2 = dot(d, r) / det;
            if (c2 < 0.0 || c1 + c2 > 1.0) {
                continue;
            }
            float along = dot(tr.e2.xyz, r) / det;
            if (along > 1e-4 && along < m.t) {
                m.t = along;
                m.tri = k;
                b1 = c1;
                b2 = c2;
                found = true;
                if (any) {
                    break;
                }
            }
        }
        if (any && found) {
            break;
        }
    }
    if (m.tri != 0xffffffffu) {
        Tri tr = Tris[m.tri];
        m.u = tr.uv01.x + b1 * (tr.uv01.z - tr.uv01.x) + b2 * (tr.uv2.x - tr.uv01.x);
        m.v = tr.uv01.y + b1 * (tr.uv01.w - tr.uv01.y) + b2 * (tr.uv2.y - tr.uv01.y);
    }
    return m;
}

float3 nearest(uint4 map, float u, float v) {
    float fu = clamp(u, 0.0, 0.9999) * (float)map.x;
    float fv = clamp(v, 0.0, 0.9999) * (float)map.y;
    uint a = (uint)fu, b = (uint)fv;
    uint4 tile = Tiles[map.z + b * map.x + a];
    uint x = min((uint)((fu - (float)a) * (float)(tile.x - 1) + 0.5), tile.x - 1);
    uint y = min((uint)((fv - (float)b) * (float)(tile.y - 1) + 0.5), tile.y - 1);
    return Lit[tile.z + y * tile.x + x].rgb;
}

// The light coming to `at` along `d`: what it meets gives back of the light on it (Lit), or gives off; the sky's, if nothing. What's
// looked at as a light (glowing) isn't counted again here, but `all`.
float3 seen(float3 at, float3 d, bool all) {
    Met m = meet(at, d, 5000.0, false);
    if (m.tri == 0xffffffffu) {
        return Sky.xxx;
    }
    uint face = asuint(Tris[m.tri].v0f.w);
    float4 stuff = Stuff[face];
    if (stuff.w > 2.5) {
        return !all && m.t >= 1.2 ? 0.0.xxx : decode(stuff.rgb * Lamplight);
    }
    if (stuff.w > 1.5) {
        return Sky.xxx;
    }
    if (stuff.w > 0.5) {
        return decode(stuff.rgb * Lamplight);
    }
    uint4 map = Maps[face];
    float3 there = map.w != 0 ? nearest(map, m.u, m.v) : NoMap.xxx;
    return stuff.rgb * there;
}

// One lamp's light at `at`, facing `n`, looked at somewhere across its head (dealt by r) as it's seen from here.
float3 lamp_light(uint li, float3 at, float3 n, float2 r) {
    float4 p = Lamps[li * 3], w = Lamps[li * 3 + 1], c = Lamps[li * 3 + 2];
    float3 to = p.xyz - at;
    float d2 = dot(to, to);
    float bright = max(c.r, max(c.g, c.b));
    if (dot(n, to) <= 0.0 || max(d2, 0.5) * 0.003 > bright) {
        return 0.0.xxx;
    }
    float d = sqrt(d2);
    if (-dot(to, w.xyz) <= p.w * d) {
        return 0.0.xxx;
    }
    float3 l = to / max(d, 1e-6);
    float cs = dot(n, l);
    float spot = saturate((-dot(l, w.xyz) - p.w) / (w.w - p.w));
    float k = spot * spot * (3.0 - 2.0 * spot) * cs / max(d2, 0.5);
    if (cs <= 0.0 || k * bright < 0.003) {
        return 0.0.xxx;
    }
    float3 t, s;
    square_to(l, t, s);
    float a = TAU * spread1(r.x, li), o = 0.22 * sqrt(r.y);
    to += t * (o * cos(a)) + s * (o * sin(a));
    d = length(to);
    return meet(at, to / max(d, 1e-6), d - 0.25, true).tri == 0xffffffffu ? c.rgb * k * Lamplight : 0.0.xxx;
}

// The Sun's or Earth's, `from` its way and how much, as it looks on a face at a slant to it (gi.rs's slant).
float3 heaven(float4 from, float3 at, float3 n, float2 r) {
    if (from.w <= 0.002 || dot(n, from.xyz) <= 0.0) {
        return 0.0.xxx;
    }
    float3 t, s;
    square_to(from.xyz, t, s);
    float a = TAU * r.x, o = 0.007 * sqrt(r.y);
    float3 way = normalize(from.xyz + t * (o * cos(a)) + s * (o * sin(a)));
    float c = dot(n, way);
    return c > 0.0 && meet(at, way, 5000.0, true).tri == 0xffffffffu ? (from.w * pow(c, 1.0 / 2.2)).xxx : 0.0.xxx;
}

// What's lit at `at`, facing `n`, by one of the tile's glowing lights, dealt by `which`: somewhere on it, dealt by `r`.
float3 glowing(uint tile, float3 at, float3 n, float which, float3 r) {
    uint first = GlowsFor[tile].x + TileCount + 1, count = GlowsFor[tile + 1].x - GlowsFor[tile].x;
    if (count == 0) {
        return 0.0.xxx;
    }
    uint lo = 0, hi = count;
    while (lo < hi) {
        uint mid = (lo + hi) / 2;
        if (asfloat(GlowsFor[first + mid].y) <= which) { lo = mid + 1; } else { hi = mid; }
    }
    uint k = min(lo, count - 1);
    uint2 one = GlowsFor[first + k];
    float likely = asfloat(one.y) - (k > 0 ? asfloat(GlowsFor[first + k - 1].y) : 0.0);
    Glow g = Glows[one.x];
    float area = g.rgb_area.w;
    lo = 0;
    hi = g.bits.y;
    while (lo < hi) {
        uint mid = (lo + hi) / 2;
        if (Bits[g.bits.x + mid].v0.w <= r.x * area) { lo = mid + 1; } else { hi = mid; }
    }
    Bit bit = Bits[g.bits.x + min(lo, g.bits.y - 1)];
    float2 ab = r.y + r.z > 1.0 ? 1.0 - r.yz : r.yz;
    float3 to = bit.v0.xyz + bit.e1.xyz * ab.x + bit.e2.xyz * ab.y - at;
    float d2 = dot(to, to);
    float d = sqrt(d2);
    if (d < 1.2 || likely <= 0.0) {
        return 0.0.xxx;
    }
    float3 l = to / d;
    float c = dot(n, l), from = -dot(bit.n.xyz, l);
    if (c <= 0.0 || from <= 0.0 || meet(at, l, d - 0.02, true).tri != 0xffffffffu) {
        return 0.0.xxx;
    }
    return g.rgb_area.rgb * (Lamplight * c * from * area / (3.14159265 * d2 * likely));
}

// A texel's round (gi.rs's round): the light straight to it into Out, what's bounced to it into Bounced, each among those before.
[numthreads(64, 1, 1)]
void round_cs(uint3 id : SV_DispatchThreadID) {
    if (From + id.x >= Till) {
        return;
    }
    uint i = Order[From + id.x];
    float4 texel = Texels[i];
    float3 n = texel.xyz;
    uint t = asuint(texel.w);
    uint4 tile = Tiles[t];
    Patch on = Patches[t];
    uint here = i - tile.z;
    float4 sa = spread8a(float4(dice(i, 0, 7), dice(i, 1, 7), dice(i, 2, 7), dice(i, 3, 7)), Round);
    float4 sb = spread8b(float4(dice(i, 4, 7), dice(i, 5, 7), dice(i, 6, 7), dice(i, 7, 7)), Round);
    float2 in_it = sa.xy;
    float2 most = float2(tile.xy) - 1.0;
    float2 xy = clamp(float2(here % tile.x, here / tile.x) + float2(tent(in_it.x), tent(in_it.y)), 0.02, most - 0.02);
    float u = (on.p[0].w + xy.x / most.x) / on.p[2].w, v = (on.p[1].w + xy.y / most.y) / on.p[3].w;
    float3 p0 = on.p[0].xyz;
    float3 at = p0 + (v <= u ? (on.p[1].xyz - p0) * (u - v) + (on.p[2].xyz - p0) * v : (on.p[2].xyz - p0) * u + (on.p[3].xyz - p0) * (v - u)) + on.n.xyz * 0.01;
    float2 r = sa.zw;
    float3 straight = heaven(Sun, at, n, r) + heaven(Earth, at, n, r);
    uint l0 = LampsFor[t] + TileCount + 1, l1 = LampsFor[t + 1] + TileCount + 1;
    for (uint k = l0; k < l1; k++) {
        straight += lamp_light(LampsFor[k], at, n, r);
    }
    straight += glowing(t, at, n, sb.x, sb.yzw);
    Out[i] = float4(lerp(Out[i].rgb, straight, Much), 0.0);
    if (Rays > 0) {
        float2 ways = float2(dice(i, 8, 7), dice(i, 9, 7));
        float3 sum = 0.0.xxx;
        for (uint w = 0; w < Rays; w++) {
            sum += seen(at, out_of(n, spread2(ways, Round * Rays + w)), false);
        }
        Bounced[i] = float4(lerp(Bounced[i].rgb, sum / (float)Rays, More), 0.0);
    }
}

// The light so far, as light (gi.rs's lit_of): what comes straight, as it's drawn, and what's bounced.
[numthreads(64, 1, 1)]
void sum_cs(uint3 id : SV_DispatchThreadID) {
    if (From + id.x >= Till) {
        return;
    }
    uint i = Order[From + id.x];
    Out[i] = float4(decode(Lit[i].rgb) + Other[i].rgb, 0.0);
}

// Each texel the middle of its own (twice) and its four neighbours' in its tile.
[numthreads(64, 1, 1)]
void smooth_cs(uint3 id : SV_DispatchThreadID) {
    uint i = From + id.x;
    if (i >= Till) {
        return;
    }
    uint4 tile = Tiles[asuint(Texels[i].w)];
    uint here = i - tile.z;
    int x = (int)(here % tile.x), y = (int)(here / tile.x);
    float3 sum = Lit[i].rgb * 2.0;
    float n = 2.0;
    int2 ways[4] = { int2(-1, 0), int2(1, 0), int2(0, -1), int2(0, 1) };
    [unroll]
    for (uint k = 0; k < 4; k++) {
        int nx = x + ways[k].x, ny = y + ways[k].y;
        if (nx >= 0 && nx < (int)tile.x && ny >= 0 && ny < (int)tile.y) {
            sum += Lit[tile.z + (uint)ny * tile.x + (uint)nx].rgb;
            n += 1.0;
        }
    }
    Out[i] = float4(sum / n, 0.0);
}

static const float3 AXES[6] = { float3(1, 0, 0), float3(-1, 0, 0), float3(0, 1, 0), float3(0, -1, 0), float3(0, 0, 1), float3(0, 0, -1) };

// A probe's light from one of its six ways (gi.rs's probe): one thread each probe and way. Where each stands is in Other.
[numthreads(64, 1, 1)]
void probe_cs(uint3 id : SV_DispatchThreadID) {
    uint i = From + id.x;
    if (i >= Till) {
        return;
    }
    uint k = i / 6, axis = i % 6;
    float3 at = Other[k].xyz;
    float3 n = AXES[axis];
    float2 ways = float2(dice(k, axis, 40), dice(k, axis, 50));
    float3 sum = 0.0.xxx;
    for (uint w = 0; w < Rays; w++) {
        sum += seen(at, out_of(n, spread2(ways, w)), true);
    }
    sum /= (float)max(Rays, 1u);
    // The lamps' straight, as a face facing that way has it (the Sun's and Earth's are on top of a probe's).
    float3 lamps = 0.0.xxx;
    for (uint l = 0; l < LampCount; l++) {
        lamps += lamp_light(l, at, n, 0.0.xx);
    }
    Out[i] = float4(decode(lamps) + sum, 0.0);
}

// Light as the drawing keeps it, nine bits a channel under an exponent the three share (pms-draw's light.rs `pack`, bit for bit).
uint pack9(float3 c) {
    c = clamp(c == c ? c : 0.0, 0.0, 65408.0);
    float most = max(c.r, max(c.g, c.b));
    int e = (most < 1.0 / 65536.0 ? -16 : (int)((asuint(most) >> 23) & 0xff) - 127) + 16;
    float k = asfloat((uint)(151 - e) << 23);
    if (floor(most * k + 0.5) >= 512.0) {
        e += 1;
        k = asfloat((uint)(151 - e) << 23);
    }
    uint3 q = min((uint3)floor(c * k + 0.5), 511u);
    return q.r | (q.g << 9) | (q.b << 18) | ((uint)e << 27);
}

float3 unpack9(uint p) {
    float k = asfloat((103u + (p >> 27)) << 23);
    return float3(p & 511u, (p >> 9) & 511u, (p >> 18) & 511u) * k;
}

// Light near white and past it brought in under it (gi.rs's film and SHOULDER).
float3 film(float3 x) {
    return x <= 0.8 ? x : 0.8 + 0.3 * (1.0 - exp(-(x - 0.8) / 0.3));
}

// Each texel's light so far as it's drawn (gi.rs's encode and film), packed: what's shown while the bake's on; over the light there was, if
// there was (Over), Much of the way from it.
[numthreads(64, 1, 1)]
void pack_cs(uint3 id : SV_DispatchThreadID) {
    uint i = From + id.x;
    if (i >= Till) {
        return;
    }
    float3 c = film(pow(max(Lit[i].rgb, 0.0), 1.0 / 2.2));
    if (Over != 0) {
        float3 o = unpack9(Old[i]);
        c = o + (c - o) * Much;
    }
    Packed[i] = pack9(c);
}
