// The composite signal on the graphics card (gpu.rs): composite.rs's chain, the same filters and the same sums in the same order,
// a pass for each stage, each a pixel shader over a line's samples (a texel a sample, a row a raster line). Before this come the
// sizes and levels (gpu.rs's DEFINES, from composite.rs's constants), and the constants each frame's drawn with (`Signal`).
//
//   sample    the screen to the line at 4fsc: the flicker filter, YIQ, Catmull-Rom, its blanking shaped      -> Four (Y, I, Q)
//   modulate  I and Q low-passed and onto the subcarrier                                                     -> Two (Y, C)
//   channel   modulator, IF, trap and anti-alias filter, as one                                              -> Rx (Y, C): kept
//   bands     its field's colour frame's sign, the chip's ADC, and the bands its separation works from        -> Four (v, b, c)
//   separate  brightness and colour apart: the notch, or the comb (a field's neighbours, two rows away)        -> Two (Y, C)
//   demod     the colour demodulated on the I and Q axes, low-passed, its burst's gain and phase put right    -> Four (Y, I, Q)
//   output    the scaler to 720, 4:2:2 YCrCb, and the player's RGB                                            -> a colour frame's raster
//
// Every loop's bounds are constants of the frame's: [loop], not unrolled.

cbuffer Signal : register(b0) {
    // Each filter's place in K: where its taps start, how many, which is the middle (the scaler's: where, how many a place, and
    // how many samples before the one at or before the place it starts).
    int4 EncI;
    int4 EncQ;
    int4 Channel;
    int4 LumaBand;
    int4 ChromaBand;
    int4 ChromaLow;
    int4 Scaler;
    int4 ScalerC;
    // What puts the colour's gain and phase right: I' = x·I + y·Q, Q' = z·I + w·Q.
    float4 Fix;
    // The ADC: its levels, its lowest's IRE, its highest's, a step's.
    float4 Adc;
    // The sign of the colour frame field 2's lines (the raster's even ones) are in, the decoder (0: the notch, 1: the comb, 2: the
    // notch with the chip's chroma comb), and the sign of the colour frame field 1's lines (the odd ones) are in.
    float4 Frame;
};

Buffer<float> K : register(t4);
Texture2D<float4> Screen : register(t0);
Texture2D<float4> Four : register(t1);
Texture2D<float2> Two : register(t2);
Texture2D<float2> Rx : register(t3);

static const float PI = 3.14159265358979;

float4 whole_vs(uint i : SV_VertexID) : SV_Position {
    float2 p = float2((i << 1) & 2, i & 2);
    return float4(p.x * 2 - 1, 1 - p.y * 2, 0, 1);
}

// Where sample k is, in the capture's samples.
float at(float k) {
    return (k - K0) * 33.0 / 35.0;
}

float line_sign(int y) {
    return ((y / 2) % 2 == 0) ? -1.0 : 1.0;
}

// The sign of the colour frame line y's field is in, this output frame.
float field_sign(int y) {
    return (y % 2 == 1) ? Frame.z : Frame.x;
}

// Whether sample k carries I (or Q), and which way.
bool carries_i(int k) {
    return (k % 2) == 0;
}

float carries_way(int k) {
    return (k % 4) < 2 ? 1.0 : -1.0;
}

float ramp(float d) {
    float t = clamp(d / EDGE + 0.5, 0.0, 1.0);
    return 0.5 - 0.5 * cos(PI * t);
}

float picture(float u, int y) {
    float left = (y == 0) ? FEED_W / 2 : LEFT;
    return min(ramp(u - left), ramp(RIGHT - u));
}

// Whether the decoder's the comb; and whether it's the notch with its chroma comb.
bool combing() {
    return abs(Frame.y - 1.0) < 0.5;
}

bool chroma_comb() {
    return Frame.y > 1.5;
}

float tap(int4 f, int i) {
    return K.Load(f.x + i);
}

// --- The box, and the channel --------------------------------------------------------------------------------------------------

float4 sample_ps(float4 pos : SV_Position) : SV_Target {
    int k = int(pos.x), y = int(pos.y);
    float u = at(float(k));
    float w = picture(u, y);
    if (w <= 0.0)
        return float4(0, 0, 0, 0);
    float p = (u - LEFT) * (SCREEN_W / (RIGHT - LEFT)) - 0.5;
    float base = floor(p);
    float t = p - base;
    float wt[4] = { 0.5 * (-t * t * t + 2.0 * t * t - t), 0.5 * (3.0 * t * t * t - 5.0 * t * t + 2.0), 0.5 * (-3.0 * t * t * t + 4.0 * t * t + t), 0.5 * (t * t * t - t * t) };
    int up = max(y - 1, 0), mid = min(y, SCREEN_H - 1), down = min(y + 1, SCREEN_H - 1);
    float3 v = float3(0, 0, 0);
    [unroll] for (int n = 0; n < 4; n++) {
        int x = clamp(int(base) - 1 + n, 0, SCREEN_W - 1);
        float3 c = (round(Screen.Load(int3(x, up, 0)).rgb * 255.0) + 6.0 * round(Screen.Load(int3(x, mid, 0)).rgb * 255.0) + round(Screen.Load(int3(x, down, 0)).rgb * 255.0)) / 8.0;
        float3 yiq = float3(0.299 * c.r + 0.587 * c.g + 0.114 * c.b, 0.596 * c.r - 0.274 * c.g - 0.322 * c.b, 0.211 * c.r - 0.523 * c.g + 0.312 * c.b);
        v += wt[n] * yiq;
    }
    return float4(w * (SETUP + SPAN * v.x / 255.0), w * SPAN * v.y / 255.0, w * SPAN * v.z / 255.0, 0);
}

float2 modulate_ps(float4 pos : SV_Position) : SV_Target {
    int k = int(pos.x), y = int(pos.y);
    bool is_i = carries_i(k);
    int4 f = is_i ? EncI : EncQ;
    float acc = 0;
    [loop] for (int i = 0; i < f.y; i++) {
        int j = k + i - f.z;
        if (j >= 0 && j < N4) {
            float4 s = Four.Load(int3(j, y, 0));
            acc += tap(f, i) * (is_i ? s.y : s.z);
        }
    }
    return float2(Four.Load(int3(k, y, 0)).x, line_sign(y) * carries_way(k) * acc);
}

float2 channel_ps(float4 pos : SV_Position) : SV_Target {
    int k = int(pos.x), y = int(pos.y);
    float2 acc = float2(0, 0);
    [loop] for (int i = 0; i < Channel.y; i++) {
        int j = k + i - Channel.z;
        if (j >= 0 && j < N4)
            acc += tap(Channel, i) * Two.Load(int3(j, y, 0));
    }
    return acc;
}

// --- The capture chip ----------------------------------------------------------------------------------------------------------

float quantize(float v) {
    return clamp(floor((v - Adc.y) / Adc.w + 0.5), 0.0, Adc.x - 1.0) * Adc.w + Adc.y;
}

// Sample k of line y as the chip's ADC had it, in its field's colour frame: nought past the line's ends.
float sampled(int k, int y) {
    if (k < 0 || k >= N4)
        return 0.0;
    float2 r = Rx.Load(int3(k, y, 0));
    return quantize(r.x + field_sign(y) * r.y);
}

float4 bands_ps(float4 pos : SV_Position) : SV_Target {
    int k = int(pos.x), y = int(pos.y);
    float b = 0, c = 0;
    [loop] for (int i = 0; i < LumaBand.y; i++)
        b += tap(LumaBand, i) * sampled(k + i - LumaBand.z, y);
    if (!combing()) {
        [loop] for (int i = 0; i < ChromaBand.y; i++)
            c += tap(ChromaBand, i) * sampled(k + i - ChromaBand.z, y);
    }
    return float4(sampled(k, y), b, c, 0);
}

// Line y's sample at i as the chip had it, and its band, for the comb: nought off the picture's top or bottom.
float2 vb(int i, int y) {
    return (y < 0 || y >= FEED_H) ? float2(0, 0) : Four.Load(int3(i, y, 0)).xy;
}

float2 separate_ps(float4 pos : SV_Position) : SV_Target {
    int k = int(pos.x), y = int(pos.y);
    float4 m = Four.Load(int3(k, y, 0));
    if (!combing())
        return float2(m.x - m.y, m.z);
    // composite.rs's `comb`, as it is there.
    float su = 0, sd = 0, au = 0, am = 0, ad = 0;
    [unroll] for (int d = 0; d < 4; d++) {
        int i = min(max(k + d - 1, 0), N4 - 1);
        float2 u = vb(i, y - 2), h = vb(i, y), w = vb(i, y + 2);
        float low = h.x - h.y;
        su += abs(low - (u.x - u.y));
        sd += abs(low - (w.x - w.y));
        au += abs(u.y);
        am += abs(h.y);
        ad += abs(w.y);
    }
    su += abs(am - au);
    sd += abs(am - ad);
    float wu = clamp(1.0 - su / LIKE, 0.0, 1.0);
    float wd = clamp(1.0 - sd / LIKE, 0.0, 1.0);
    float here = m.y;
    float combed = (wu + wd > 0.0) ? (wu * (here - vb(k, y - 2).y) + wd * (here - vb(k, y + 2).y)) / (2.0 * (wu + wd)) : here;
    float trust = max(wu, wd);
    float c = trust * combed + (1.0 - trust) * here;
    return float2(m.x - c, c);
}

float4 demod_ps(float4 pos : SV_Position) : SV_Target {
    int k = int(pos.x), y = int(pos.y);
    float sign = line_sign(y) * field_sign(y);
    float il = 0, ql = 0;
    [loop] for (int i = 0; i < ChromaLow.y; i++) {
        int j = k + i - ChromaLow.z;
        if (j >= 0 && j < N4) {
            float c = 2.0 * sign * carries_way(j) * Two.Load(int3(j, y, 0)).y;
            float t = tap(ChromaLow, i);
            if (carries_i(j))
                il += t * c;
            else
                ql += t * c;
        }
    }
    return float4(Two.Load(int3(k, y, 0)).x, Fix.x * il + Fix.y * ql, Fix.z * il + Fix.w * ql, 0);
}

// The scaler's Y, I and Q at the capture's sample j: the brightness's taps, and the colour's.
float3 scaled(int j, int y) {
    float p = float(K0) + (float(j) + 0.5) * 35.0 / 33.0;
    int base = int(floor(p)) - Scaler.z;
    int phase = j % 33;
    float3 acc = float3(0, 0, 0);
    [loop] for (int t = 0; t < Scaler.y; t++) {
        float3 s = Four.Load(int3(min(base + t, N4 - 1), y, 0)).xyz;
        acc.x += K.Load(Scaler.x + phase * Scaler.y + t) * s.x;
        float c = K.Load(ScalerC.x + phase * ScalerC.y + t);
        acc.y += c * s.y;
        acc.z += c * s.z;
    }
    return acc;
}

// composite.rs's `ycbcr`.
float3 ycbcr(float3 s) {
    float yv = (s.x - SETUP) * 255.0 / SPAN, iv = s.y * 255.0 / SPAN, qv = s.z * 255.0 / SPAN;
    float r = yv + 0.956 * iv + 0.621 * qv;
    float b = yv - 1.106 * iv + 1.703 * qv;
    return float3(clamp(floor(16.0 + yv * 219.0 / 255.0 + 0.5), 1.0, 254.0), clamp(floor(128.0 + (b - yv) / 1.772 * 224.0 / 255.0 + 0.5), 1.0, 254.0), clamp(floor(128.0 + (r - yv) / 1.402 * 224.0 / 255.0 + 0.5), 1.0, 254.0));
}

// The scaler's Y, I and Q at the capture's sample j of line y, the colour evened out with the line's before it in its field if
// the chip's chroma comb is on (none before a field's first line: the vertical interval's has no colour).
float3 combed(int j, int y) {
    float3 s = scaled(j, y);
    if (chroma_comb()) {
        float2 before = (y >= 2) ? scaled(j, y - 2).yz : float2(0, 0);
        s.yz = float2(0.5 * (s.y + before.x), 0.5 * (s.z + before.y));
    }
    return s;
}

float4 output_ps(float4 pos : SV_Position) : SV_Target {
    int j = int(pos.x), y = int(pos.y);
    float3 here = ycbcr(combed(j, y));
    float2 chroma = here.yz;
    if (j % 2 == 1) {
        float3 before = ycbcr(combed(j - 1, y));
        float3 next = (j + 1 < FEED_W) ? ycbcr(combed(j + 1, y)) : before;
        chroma = float2((before.y + next.y) / 2.0, (before.z + next.z) / 2.0);
    }
    // composite.rs's `rgb`.
    float yv = (here.x - 16.0) * 255.0 / 219.0;
    float u = (chroma.x - 128.0) * 255.0 / 224.0, v = (chroma.y - 128.0) * 255.0 / 224.0;
    float3 c = float3(yv + 1.402 * v, yv - 0.344136 * u - 0.714136 * v, yv + 1.772 * u);
    return float4(floor(clamp(c, 0.0, 255.0) + 0.5) / 255.0, 1.0);
}
