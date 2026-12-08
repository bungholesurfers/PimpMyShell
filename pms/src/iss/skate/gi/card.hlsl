// The skate park's light, baked on the graphics card (card.rs): what gi.rs's bake does on the processor, ray for ray where it can
// be (the same tree, the same dice, the same ways out of a surface), with more of it: every texel gathers, three bounces, more
// rays each, the lamps' shadows soft.

struct Tri { float4 v0f; float4 e1; float4 e2; float4 uv01; float4 uv2; };
struct Node4 { float4 b[6]; uint4 kid; uint4 count; };

StructuredBuffer<Tri> Tris : register(t0);
StructuredBuffer<Node4> Nodes : register(t1);
// Each face: what it gives back or off (rgb), and what it is (0 gives, 1 glows, 2 gone).
StructuredBuffer<float4> Stuff : register(t2);
// Each face's map: tiles across, down, its first tile, and whether it has one.
StructuredBuffer<uint4> Maps : register(t3);
// Each tile: texels across, down, its first texel.
StructuredBuffer<uint4> Tiles : register(t4);
// Each texel, two: where (and its tile, as bits), which way it faces.
StructuredBuffer<float4> Texels : register(t5);
// Each lamp, three: where and its spot's edge, its way and its full middle, its light.
StructuredBuffer<float4> Lamps : register(t6);
// Each tile's lamps: where each tile's list begins (one more than there are tiles), then the lists.
StructuredBuffer<uint> LampsFor : register(t7);
StructuredBuffer<float4> Before : register(t8);
StructuredBuffer<float4> First : register(t9);
RWStructuredBuffer<float4> Out : register(u0);

cbuffer Bake : register(b0) {
    float4 Sun;      // its way, and how much (gi.rs's SUN times how much it's up)
    float4 Earth;
    float Sky;       // the sky's, where a ray meets nothing
    float NoMap;     // a face with no map: about as lit as one facing the light there
    uint LampsOn;
    uint Count;      // how many of what this pass works on
    uint From;       // the first, this dispatch
    uint RaysA;      // strata round, and out
    uint RaysB;
    uint Bounce;
    uint TileCount;
    uint LampCount;
    uint Soft;       // shadow rays to each lamp's head
    uint ProbeW;     // probes across
    float4 ProbeAt;  // the first probe's x, their height, the first's z, the step between
};

static const float TAU = 6.28318530718;

float dice(uint a, uint b, uint c) {
    uint h = (a * 0x9E3779B9u) ^ (b * 0x85EBCA6Bu) ^ (c * 0xC2B2AE35u);
    h ^= h >> 16;
    h *= 0x7FEB352Du;
    h ^= h >> 15;
    h *= 0x846CA68Bu;
    h ^= h >> 16;
    return (float)(h >> 8) / 16777216.0;
}

float3 out_of(float3 n, uint i, uint j, uint a, uint b, float r1, float r2) {
    float3 other = abs(n.x) > 0.9 ? float3(0.0, 1.0, 0.0) : float3(1.0, 0.0, 0.0);
    float3 t = normalize(cross(other, n));
    float3 s = cross(n, t);
    float phi = TAU * ((float)i + r1) / (float)a;
    float r = sqrt(((float)j + r2) / (float)b);
    float z = sqrt(max(1.0 - r * r, 0.0));
    return normalize(t * (r * cos(phi)) + s * (r * sin(phi)) + n * z);
}

// What the ray from o along d meets first before most: the triangle (or 0xffffffff), how far, where on its face. `any`: the first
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
            float3 q = cross(d, tr.e2.xyz);
            float det = dot(tr.e1.xyz, q);
            if (abs(det) < 1e-12) {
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
    uint x = min((uint)((fu - (float)a) * (float)tile.x), tile.x - 1);
    uint y = min((uint)((fv - (float)b) * (float)tile.y), tile.y - 1);
    return Before[tile.z + y * tile.x + x].rgb;
}

// The light coming to `at` along `d`: what it meets gives back of the light on it (Before), or gives off; the sky's, if nothing.
float3 seen(float3 at, float3 d) {
    Met m = meet(at, d, 5000.0, false);
    if (m.tri == 0xffffffffu) {
        return Sky.xxx;
    }
    uint face = asuint(Tris[m.tri].v0f.w);
    float4 stuff = Stuff[face];
    if (stuff.w > 1.5) {
        return Sky.xxx;
    }
    if (stuff.w > 0.5) {
        return LampsOn != 0 ? stuff.rgb : 0.0.xxx;
    }
    uint4 map = Maps[face];
    float3 there = map.w != 0 ? nearest(map, m.u, m.v) : NoMap.xxx;
    return stuff.rgb * there;
}

// One lamp's light at `at`, facing `n`; `who` and `which` deal its soft shadow's rays.
float3 lamp_light(uint li, float3 at, float3 n, uint who) {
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
    if (cs <= 0.0) {
        return 0.0.xxx;
    }
    float spot = saturate((dot(-l, w.xyz) - p.w) / (w.w - p.w));
    float k = spot * spot * (3.0 - 2.0 * spot) * cs / max(d2, 0.5);
    if (k * bright < 0.003) {
        return 0.0.xxx;
    }
    // Its shadow: rays to points across its head as seen from here (a disc three tenths of a metre across, square to the way to
    // it, so that none is behind the head's own housing), as many as Soft says, and what share get there.
    uint rays = max(Soft, 1u);
    float clear = 0.0;
    float3 other = abs(l.x) > 0.9 ? float3(0.0, 1.0, 0.0) : float3(1.0, 0.0, 0.0);
    float3 ta = normalize(cross(other, l));
    float3 tb = cross(l, ta);
    for (uint s = 0; s < rays; s++) {
        float3 j = rays > 1 ? (ta * (dice(who, li * 16 + s, 90) - 0.5) + tb * (dice(who, li * 16 + s, 91) - 0.5)) * 0.3 : 0.0.xxx;
        float3 to_j = p.xyz + j - at;
        float dj = length(to_j);
        // Stopped short of it, as the processor's single ray is (by more, the disc's edge: what's within a little of a lamp's head
        // is its own housing, not what shades the park).
        Met m = meet(at, to_j / max(dj, 1e-6), dj - (rays > 1 ? 0.7 : 0.25), true);
        clear += m.tri == 0xffffffffu ? 1.0 : 0.0;
    }
    return c.rgb * (k * clear / (float)rays);
}

// Straight from the Sun and Earth (hard: they're far, and small) and the lamps in `lamps` (from `l0` to `l1` of LampsFor, or all).
float3 direct(float3 at, float3 n, uint l0, uint l1, bool all, uint who) {
    float3 sum = 0.0.xxx;
    float c = dot(n, Sun.xyz);
    if (Sun.w > 0.002 && c > 0.0 && meet(at, Sun.xyz, 5000.0, true).tri == 0xffffffffu) {
        sum += Sun.w * c;
    }
    c = dot(n, Earth.xyz);
    if (Earth.w > 0.002 && c > 0.0 && meet(at, Earth.xyz, 5000.0, true).tri == 0xffffffffu) {
        sum += Earth.w * c;
    }
    if (LampsOn != 0) {
        uint n_lamps = all ? LampCount : l1 - l0;
        for (uint k = 0; k < n_lamps; k++) {
            sum += lamp_light(all ? k : LampsFor[l0 + k], at, n, who);
        }
    }
    return sum;
}

[numthreads(64, 1, 1)]
void direct_cs(uint3 id : SV_DispatchThreadID) {
    uint i = From + id.x;
    if (i >= Count) {
        return;
    }
    float4 a = Texels[i * 2], b = Texels[i * 2 + 1];
    uint tile = asuint(a.w);
    uint l0 = LampsFor[tile] + TileCount + 1, l1 = LampsFor[tile + 1] + TileCount + 1;
    Out[i] = float4(direct(a.xyz, b.xyz, l0, l1, false, i), 0.0);
}

[numthreads(64, 1, 1)]
void gather_cs(uint3 id : SV_DispatchThreadID) {
    uint i = From + id.x;
    if (i >= Count) {
        return;
    }
    float4 a = Texels[i * 2], b = Texels[i * 2 + 1];
    float3 sum = 0.0.xxx;
    for (uint ra = 0; ra < RaysA; ra++) {
        for (uint rb = 0; rb < RaysB; rb++) {
            uint k = ra * RaysB + rb;
            float3 d = out_of(b.xyz, ra, rb, RaysA, RaysB, dice(i, k, Bounce * 2), dice(i, k, Bounce * 2 + 1));
            sum += seen(a.xyz, d);
        }
    }
    Out[i] = float4(First[i].rgb + sum / (float)(RaysA * RaysB), 0.0);
}

// Each texel the middle of its own (twice) and its four neighbours' in its tile.
[numthreads(64, 1, 1)]
void smooth_cs(uint3 id : SV_DispatchThreadID) {
    uint i = From + id.x;
    if (i >= Count) {
        return;
    }
    uint4 tile = Tiles[asuint(Texels[i * 2].w)];
    uint here = i - tile.z;
    int x = (int)(here % tile.x), y = (int)(here / tile.x);
    float3 sum = Before[i].rgb * 2.0;
    float n = 2.0;
    int2 ways[4] = { int2(-1, 0), int2(1, 0), int2(0, -1), int2(0, 1) };
    [unroll]
    for (uint k = 0; k < 4; k++) {
        int nx = x + ways[k].x, ny = y + ways[k].y;
        if (nx >= 0 && nx < (int)tile.x && ny >= 0 && ny < (int)tile.y) {
            sum += Before[tile.z + (uint)ny * tile.x + (uint)nx].rgb;
            n += 1.0;
        }
    }
    Out[i] = float4(sum / n, 0.0);
}

static const float3 AXES[6] = { float3(1, 0, 0), float3(-1, 0, 0), float3(0, 1, 0), float3(0, -1, 0), float3(0, 0, 1), float3(0, 0, -1) };

// A probe's light from one of its six ways: one thread each probe and way.
[numthreads(64, 1, 1)]
void probe_cs(uint3 id : SV_DispatchThreadID) {
    uint i = From + id.x;
    if (i >= Count) {
        return;
    }
    uint k = i / 6, axis = i % 6;
    float3 at = float3(ProbeAt.x + (float)(k % ProbeW) * ProbeAt.w, ProbeAt.y, ProbeAt.z + (float)(k / ProbeW) * ProbeAt.w);
    float3 n = AXES[axis];
    float3 sum = 0.0.xxx;
    uint a = 4, b = RaysA * RaysB / 4;
    for (uint ra = 0; ra < a; ra++) {
        for (uint rb = 0; rb < b; rb++) {
            uint r = ra * b + rb;
            float3 d = out_of(n, ra, rb, a, b, dice(k, r, 40 + axis), dice(k, r, 50 + axis));
            sum += seen(at, d);
        }
    }
    sum /= (float)(a * b);
    // The lamps' straight, as a face facing that way has it (the Sun's and Earth's are in what it sees).
    float3 lamps = 0.0.xxx;
    if (LampsOn != 0) {
        for (uint l = 0; l < LampCount; l++) {
            lamps += lamp_light(l, at, n, 0x80000000u + i);
        }
    }
    Out[i] = float4(sum + lamps, 0.0);
}
