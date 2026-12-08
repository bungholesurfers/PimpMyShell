// solid.rs's 3D on the graphics card (gpu3d.rs), the drawing every program shares. Before this come the constants (gpu3d.rs's
// HEADER, which has to match its `DrawConsts`, `FrameConsts` and `PassConsts`) and the program's own part: its helpers, its
// textures' twins and `texel`, the texture a face has, by its number; and `backdrop`, what it paints behind everything itself.
//
// A picture is drawn at twice the screen's size, in what solid's `Frame` holds: each pixel's color, which outlined thing it is, and
// how far its surface is. What's behind everything comes first (`start_ps`: what solid painted, a picture the screen's size, or the
// program's backdrop); then, in the order they were asked for, faces (`face_vs`, `face_ps`), spots and balls (`spot_vs`,
// `spot_ps`), outlines (`outline_ps`) and passes over all of it (`effect_ps`); and last it's halved (`halve_ps`), through a
// fisheye if it's asked for one, into the picture that's read back.
//
// A color is a float3 of whole numbers from 0 to 255, as solid's `Rgb` is.

// --- Faces --------------------------------------------------------------------------------------------------------------------

struct Corner {
    float3 p : POSITION;
    // u and v across its face, and the point in its thing's own space (x, y here, z with how lit its face is).
    float4 uvo : TEXCOORD0;
    float2 ok : TEXCOORD1;
    // Which way its face faces, and its face's first corner: for culling, as solid culls.
    float3 n : NORMAL;
    float3 first : TEXCOORD2;
    // Its face's color, lit (0xRRGGBB); its texture (0, none); the id of the outline round it.
    uint4 info : TEXCOORD3;
    // Its material's own two numbers, for its texture.
    int2 param : TEXCOORD4;
    // Its face's light, in each of red, green and blue: what its texture's multiplied by.
    float3 k3 : TEXCOORD6;
};

struct Lit {
    float4 at : SV_Position;
    float4 uvo : TEXCOORD0;
    float oz : TEXCOORD1;
    // How far it is, as the camera has it: carried across the face as solid carries it, so it comes out 1 / (the sum of each
    // corner's share of 1 / its distance), solid's z.
    float far : TEXCOORD5;
    nointerpolation float k : TEXCOORD2;
    nointerpolation uint4 info : TEXCOORD3;
    nointerpolation int2 param : TEXCOORD4;
    nointerpolation float3 k3 : TEXCOORD6;
    // Which way its face faces, for the helmet lamps.
    nointerpolation float3 n : NORMAL;
};

struct Drawn {
    float4 c : SV_Target0;
    uint id : SV_Target1;
    // Where there's nothing to keep it in (no picture of this one's wants it), it goes nowhere.
    float z : SV_Target2;
};

Lit face_vs(Corner c) {
    Lit o;
    float3 d = c.p - Eye.xyz;
    float3 q = float3(dot(d, Right.xyz), dot(d, Up.xyz), dot(d, Ahead.xyz));
    // A face is culled as solid culls it, by the way it says it faces, not by the order of its corners: turned away, each of its
    // corners is the same point, and it covers nothing.
    if (dot(c.n, c.first - Eye.xyz) >= 0)
        o.at = float4(2, 2, 2, 1);
    // Depth the other way round (reversed Z): 1 at the near plane, 0 at the far, so a float's precision goes where it's needed. The
    // usual way, a face 150 m off was only known to 2.7 cm, and what stands a centimetre or two out from a far building's wall
    // fought with it; this way, to a hundredth of a millimetre. The depth's cleared to 0 and nearer is greater (gpu3d.rs).
    else
        o.at = float4(q.x * Proj.x + Shift.x * q.z, q.y * Proj.y + Shift.y * q.z, Proj.z * (Proj.w - q.z) / (Proj.w - Proj.z), q.z);
    o.uvo = c.uvo;
    o.oz = c.ok.x;
    o.far = q.z;
    o.k = c.ok.y;
    o.info = c.info;
    o.param = c.param;
    o.k3 = c.k3;
    o.n = c.n;
    return o;
}

// The skate park's global illumination (skate/gi.rs): its lightmaps' texels in an atlas (each the light over 4), and each tile's
// place in it and size (x, y, across, down), by its number.
Texture2D<float4> GiAtlas : register(t10);
Buffer<float4> GiTiles : register(t11);
SamplerState GiSmooth : register(s2);

// The light at (u, v) on a face whose map is `map` (gi.rs's `FaceLight::packed`): its tile's, between the four texels nearest, never
// past the tile's edge.
float3 gi_light(uint map, float u, float v) {
    uint first = (map >> 12) - 1;
    uint tx = ((map >> 6) & 63) + 1;
    uint ty = (map & 63) + 1;
    float fu = clamp(u, 0, 0.9999) * tx;
    float fv = clamp(v, 0, 0.9999) * ty;
    uint a = (uint)fu;
    uint b = (uint)fv;
    float4 t = GiTiles.Load(first + b * tx + a);
    float x = clamp((fu - a) * t.z, 0.5, t.z - 0.5);
    float y = clamp((fv - b) * t.w, 0.5, t.w - 0.5);
    float w, h;
    GiAtlas.GetDimensions(w, h);
    return GiAtlas.SampleLevel(GiSmooth, (t.xy + float2(x, y)) / float2(w, h), 0).rgb * 4;
}

float smooth01(float e0, float e1, float x) {
    float t = saturate((x - e0) / (e1 - e0));
    return t * t * (3 - 2 * t);
}

// The light of lights that move at `p` on a face facing `n` (solid.rs's `Lamps::light`, the same numbers): each spot four rows of
// `Spots`, where it is and its reach, which way it points and its edge, its light and where it's full, how fast it fades.
float3 lamp_light(float3 p, float3 n) {
    float3 sum = 0;
    for (int j = 0; j < SpotN.x; j++) {
        float4 a = Spots[j * 4], w = Spots[j * 4 + 1], l = Spots[j * 4 + 2];
        float3 d = p - a.xyz;
        float far2 = dot(d, d);
        if (far2 < 1e-6 || far2 >= a.w * a.w)
            continue;
        float far = sqrt(far2);
        float3 dn = d / far;
        float c = dot(dn, w.xyz);
        if (c <= w.w)
            continue;
        sum += l.xyz * (smooth01(w.w, l.w, c) * max(-dot(n, dn), 0) * (1 - smooth01(0.6 * a.w, a.w, far)) / (1 + Spots[j * 4 + 3].x * far2));
    }
    return sum;
}

Drawn face_ps(Lit i) {
    Drawn o;
    float3 c;
    if (i.info.w != 0) {
        float3 base = i.info.y == 0 ? unpacked(i.info.x) : texel(i.info.y, i.param, i.uvo.x, i.uvo.y, float3(i.uvo.zw, i.oz));
        float3 light = gi_light(i.info.w, i.uvo.x, i.uvo.y);
        // In the reach of lights that move (gpu3d.rs's `LAMPED`): a face's own space is the world's.
        if ((i.info.z >> 31) != 0)
            light += lamp_light(float3(i.uvo.zw, i.oz), i.n);
        c = floor(clamp(base * light, 0, 255));
    } else if ((i.info.z >> 31) != 0) {
        float3 base = i.info.y == 0 ? unpacked(i.info.x) : texel(i.info.y, i.param, i.uvo.x, i.uvo.y, float3(i.uvo.zw, i.oz));
        c = floor(clamp(base * (i.k3 + lamp_light(float3(i.uvo.zw, i.oz), i.n)), 0, 255));
    } else if (i.info.y == 0)
        c = unpacked(i.info.x);
    else
        c = floor(clamp(texel(i.info.y, i.param, i.uvo.x, i.uvo.y, float3(i.uvo.zw, i.oz)) * i.k3, 0, 255));
    o.c = float4(c / 255, 1);
    o.id = i.info.z & 0xFFFF;
    o.z = i.far;
    return o;
}

// --- The whole picture --------------------------------------------------------------------------------------------------------

// One triangle over all of it.
float4 whole_vs(uint i : SV_VertexID) : SV_Position {
    float2 p = float2((i << 1) & 2, i & 2);
    return float4(p.x * 2 - 1, 1 - p.y * 2, 0, 1);
}

Texture2D<float4> Colour : register(t0);
Texture2D<uint> Ids : register(t1);
Texture2D<float> Zs : register(t2);
// What solid painted behind it all, three bytes a pixel (R, G, B), as its `Rgb`s lie in memory.
Texture2D<uint> Bytes : register(t3);
// A picture the screen's size, a pixel of it four of the frame's.
Texture2D<float4> Picture : register(t4);

float3 colour_at(int2 p) {
    return round(Colour.Load(int3(p, 0)).rgb * 255);
}

// What's behind everything at pixel p: Behind.x says which (0, what solid painted; 1, the picture; 2, the program's backdrop).
float3 behind(int2 p) {
    if (Behind.x == 1)
        return round(Picture.Load(int3(uint2(p) / 2, 0)).rgb * 255);
    if (Behind.x == 2)
        return backdrop(p);
    return float3(Bytes.Load(int3(p.x * 3, p.y, 0)), Bytes.Load(int3(p.x * 3 + 1, p.y, 0)), Bytes.Load(int3(p.x * 3 + 2, p.y, 0)));
}

// What's behind everything; nothing outlined there, and nothing in front of it.
Drawn start_ps(float4 at : SV_Position) {
    Drawn o;
    o.c = float4(behind(int2(at.xy)) / 255, 1);
    o.id = 0;
    o.z = 3.402823466e+38;
    return o;
}

// --- Spots and balls ----------------------------------------------------------------------------------------------------------

struct Spot {
    // Its middle and how far across (the frame's pixels), and how far it is, for a ball hidden by what's nearer (below 0: never).
    float4 mid : POSITION;
    // Its color (0xRRGGBB), the pixel its middle's in, and whether each of its pixels is hidden where what's drawn is nearer than
    // it (the Sun's, solid's `sun`: then not by what's at its middle).
    uint4 info : TEXCOORD0;
};

struct Spotted {
    float4 at : SV_Position;
    nointerpolation float3 mid : TEXCOORD0;
    nointerpolation float3 c : TEXCOORD1;
    // How far it is, and whether each pixel's hidden by what's nearer.
    nointerpolation float2 zf : TEXCOORD2;
};

// A square round the spot, four corners a spot: or nothing, for a ball behind what's at its middle (solid's `blob`).
Spotted spot_vs(Spot s, uint v : SV_VertexID) {
    Spotted o;
    float r = s.mid.z + 1.5;
    float2 px = s.mid.xy + (float2(v & 1, v >> 1) * 2 - 1) * r;
    o.at = float4(px.x / Size.x * 2 - 1, 1 - px.y / Size.y * 2, 0, 1);
    if (s.info.w == 0 && s.mid.w >= 0 && Zs.Load(int3(s.info.yz, 0)) < s.mid.w)
        o.at = float4(2, 2, 2, 1);
    o.mid = s.mid.xyz;
    o.zf = float2(s.mid.w, s.info.w);
    o.c = unpacked(s.info.x);
    return o;
}

// Each pixel whose middle is within its reach, as solid's `disc` has them.
float4 spot_ps(Spotted i) : SV_Target {
    float dx = i.at.x - i.mid.x, dy = i.at.y - i.mid.y;
    if (dx * dx + dy * dy > i.mid.z * i.mid.z)
        discard;
    if (i.zf.y > 0.5 && Zs.Load(int3(int2(i.at.xy), 0)) < i.zf.x)
        discard;
    return float4(i.c / 255, 1);
}

// --- Outlines -----------------------------------------------------------------------------------------------------------------

// Whether pixel p is where one outlined thing meets another, or what isn't outlined, as solid's outline finds them: what's right
// of it, or below it, is another.
bool edge(int2 p, int2 size) {
    if (p.x < 0 || p.y < 0 || p.x >= size.x - 1 || p.y >= size.y - 1)
        return false;
    uint a = Ids.Load(int3(p, 0));
    return a != Ids.Load(int3(p.x + 1, p.y, 0)) || a != Ids.Load(int3(p.x, p.y + 1, 0));
}

// Ink a block PassI.x across, down and right from each edge, in PassI.y's color; and nothing else.
float4 outline_ps(float4 at : SV_Position) : SV_Target {
    int2 p = int2(at.xy), size = int2(Size.xy);
    int t = PassI.x;
    [loop] for (int dy = 0; dy < t; dy++) {
        [loop] for (int dx = 0; dx < t; dx++) {
            if (edge(p - int2(dx, dy), size))
                return float4(unpacked((uint)PassI.y) / 255, 1);
        }
    }
    discard;
    return 0;
}

// --- Passes over all of it (solid's `Effect`) ---------------------------------------------------------------------------------

// solid's `shade` (a color k as bright, and no brighter than white) and `mix` (from a to b, t of the way, held to 0..1), and Rust's
// i64 `%` for b above 0: as each program's own are, under names of the drawing's.
// How much of beam j's light (PassH's) a way from o along d gathers before far: solid's `beam_haze`, by the same sums.
float beam_haze(int j, float3 o, float3 d, float far) {
    float3 at = PassH[4 + 4 * j].xyz, way = PassH[5 + 4 * j].xyz;
    float reach = PassH[4 + 4 * j].w, edge = PassH[5 + 4 * j].w, full = PassH[6 + 4 * j].w, fall = PassH[7 + 4 * j].x;
    if (fall <= 0.0)
        return 0.0;
    float3 co = o - at;
    float dw = dot(d, way), cw = dot(co, way), dc = dot(d, co), cc = dot(co, co);
    float k2 = edge * edge;
    float a = dw * dw - k2, b = dw * cw - k2 * dc, c = cw * cw - k2 * cc;
    float big = 1e30;
    float2 p0 = float2(0.0, -1.0), p1 = float2(0.0, -1.0);
    if (abs(a) < 1e-6) {
        if (abs(b) < 1e-9)
            return 0.0;
        float r = -c / (2.0 * b);
        p0 = b > 0.0 ? float2(r, big) : float2(-big, r);
    } else {
        float disc = b * b - a * c;
        if (disc < 0.0) {
            if (a < 0.0)
                return 0.0;
            p0 = float2(-big, big);
        } else {
            float q = sqrt(disc);
            float r1 = (-b - q) / a, r2 = (-b + q) / a;
            float lo = min(r1, r2), hi = max(r1, r2);
            if (a < 0.0)
                p0 = float2(lo, hi);
            else {
                p0 = float2(-big, lo);
                p1 = float2(hi, big);
            }
        }
    }
    float from = 0.0, to = far;
    if (abs(dw) > 1e-6) {
        float ta = -cw / dw, tb = (reach - cw) / dw;
        from = max(from, min(ta, tb));
        to = min(to, max(ta, tb));
    } else if (cw < 0.0 || cw > reach)
        return 0.0;
    float k = sqrt(max(cc - dc * dc + 1.0 / fall, 1e-6));
    float sum = 0.0;
    [unroll] for (int i = 0; i < 2; i++) {
        float2 pc = i == 0 ? p0 : p1;
        float t0 = max(pc.x, from), t1 = min(pc.y, to);
        if (t1 <= t0)
            continue;
        float gathered = (atan((t1 + dc) / k) - atan((t0 + dc) / k)) / (fall * k);
        float3 mid = co + d * (0.5 * (t0 + t1));
        float dist = max(length(mid), 1e-4);
        float cone = smoothstep(edge, full, dot(mid, way) / dist);
        float end = 1.0 - smoothstep(0.6 * reach, reach, dist);
        sum += gathered * cone * end;
    }
    return sum;
}

float3 pass_shaded(float3 c, float k) {
    return floor(clamp(c * k, 0.0, 255.0));
}

float3 pass_mixed(float3 a, float3 b, float t) {
    t = clamp(t, 0.0, 1.0);
    return floor(clamp(a + (b - a) * t, 0.0, 255.0));
}

int pass_rem(int a, int b) {
    uint r = (uint)abs(a) % (uint)b;
    return a < 0 ? -(int)r : (int)r;
}

// What was there before the pass (a copy of it, in Colour), at p held to the picture.
float3 before(int2 p) {
    int2 size = int2(Size.xy);
    return colour_at(clamp(p, int2(0, 0), size - 1));
}

float4 effect_ps(float4 at : SV_Position) : SV_Target {
    int2 p = int2(at.xy);
    float w = Size.x, h = Size.y;
    float3 c;
    int kind = PassI.z;
    if (kind == 1) {
        // A fisheye: the middle swollen, PassF.x of it, the corners as they were and darkened.
        float k = PassF.x;
        float cx = w / 2.0, cy = h / 2.0;
        float r0 = sqrt(cx * cx + cy * cy);
        float dx = (p.x + 0.5 - cx) / r0, dy = (p.y + 0.5 - cy) / r0;
        float r2 = dx * dx + dy * dy;
        float m = 1.0 - k + k * r2;
        c = pass_shaded(before(int2((int)(cx + dx * m * r0), (int)(cy + dy * m * r0))), 1.0 - 0.55 * r2 * r2);
    } else if (kind == 2 || kind == 3) {
        // A whip's blur: the average of the PassI.w up to it from the left (2) or from above (3), in whole numbers.
        int n = max(PassI.w, 1);
        int2 step = kind == 2 ? int2(1, 0) : int2(0, 1);
        int along = kind == 2 ? p.x : p.y;
        int over = min(along + 1, n);
        uint3 sum = 0;
        [loop] for (int i = 0; i < over; i++)
            sum += (uint3)before(p - step * i);
        c = float3(sum / (uint)over);
    } else if (kind == 4) {
        // The station's wall round a window: PassF the box (its middle, then how far to its sides), PassG.x its corners' reach,
        // PassG.y the screen's scale; its wall's colors in PassI.x and .y.
        float cx = PassF.x, cy = PassF.y, hw = PassF.z, hh = PassF.w, r = PassG.x, s = PassG.y;
        float dx = max(abs(p.x + 0.5 - cx) - (hw - r), 0.0), dy = max(abs(p.y + 0.5 - cy) - (hh - r), 0.0);
        float d = sqrt(dx * dx + dy * dy) - r;
        if (!(d > 0.0))
            discard;
        float3 wall;
        if (d < 3.0 * s)
            wall = float3(60, 62, 72);
        else if (d < 7.0 * s)
            wall = float3(150, 152, 162);
        else if (pass_rem((int)(p.y / s), 30) < 2 || pass_rem((int)(p.x / s), 44) < 2)
            wall = unpacked((uint)PassI.x);
        else
            wall = unpacked((uint)PassI.y);
        c = pass_shaded(wall, 0.85);
    } else if (kind == 6) {
        // The helmet lamps' beams in the dust, seen: solid's `Effect::Haze`, by the same sums. PassH: the camera (where, across with
        // the dust's thickness, up, ahead with how far its picture is), then each beam's four.
        float3 eye = PassH[0].xyz, r = PassH[1].xyz, u = PassH[2].xyz, f = PassH[3].xyz;
        float big_f = PassH[0].w, thick = PassH[1].w;
        float3 d = normalize(f + r * ((p.x + 0.5 - Size.x / 2) / big_f) + u * ((Size.y / 2 - p.y - 0.5) / big_f));
        float far = Zs.Load(int3(p, 0)) / max(dot(d, f), 1e-4);
        float3 add = 0;
        [unroll] for (int j = 0; j < 2; j++)
            add += PassH[6 + 4 * j].xyz * (beam_haze(j, eye, d, far) * thick * 255.0);
        c = floor(min(before(p) + add, 255.0));
    } else {
        // Fog of PassI.x, PassF.x of it a unit, by how far each pixel's surface is.
        float z = Zs.Load(int3(p, 0));
        float k = 1.0 - exp(-min(z, 40.0) * PassF.x);
        c = pass_mixed(before(p), unpacked((uint)PassI.x), k);
    }
    return float4(c / 255, 1);
}

// --- Halved -------------------------------------------------------------------------------------------------------------------

// Where pixel p takes its color from, through a fisheye that swells the middle to 1 / (1 - Finish.x) times as big and leaves the
// corners where they were (P&D's lens: studio.rs's `fisheye`).
int2 bent(int2 p, int2 size) {
    float k = Finish.x;
    if (k <= 0)
        return p;
    float mx = size.x / 2.0, my = size.y / 2.0;
    float reach2 = max(mx * mx + my * my, 1.0);
    float dx = p.x + 0.5 - mx, dy = p.y + 0.5 - my;
    float bend = 1.0 - k * (1.0 - (dx * dx + dy * dy) / reach2);
    float2 s = max(float2(mx + dx * bend, my + dy * bend), 0);
    return min(int2(s), size - 1);
}

// The picture's pixel: the four of the frame's it covers, bent, evened out (each channel's sum, a quarter of it, rounded down, as
// solid halves).
float4 halve_ps(float4 at : SV_Position) : SV_Target {
    int2 size = int2(Size.xy);
    int2 q = int2(at.xy) * 2;
    uint3 sum = 0;
    [unroll] for (int i = 0; i < 4; i++)
        sum += (uint3)colour_at(bent(min(q + int2(i & 1, i >> 1), size - 1), size));
    return float4(float3(sum / 4u) / 255, 1);
}
