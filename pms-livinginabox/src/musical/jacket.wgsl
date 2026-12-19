// The arena's cube map as the graphics card traces it (jacket.rs's `Arena::look`): a thread a texel, a look at it each dispatch,
// added to its sums.

struct Job {
    first: u32,
    count: u32,
    a: f32,
    b: f32,
    size: u32,
    spots: u32,
    _a: u32,
    _b: u32,
}

@group(0) @binding(0) var<uniform> JOB: Job;
// Each face, four vec4s: its color and what it is (as bits); the way it faces; its LEDs (where its screen's start in LEDS, how
// many across the screen, its first across and down, as bits); how many each way (as bits).
@group(0) @binding(3) var<storage, read> SURFACES: array<vec4<f32>>;
// Each spot that's on, four vec4s: where it is and its cone's edge (a cosine); which way and its full middle; its light and its
// reach; its fall and how far its aim is.
@group(0) @binding(4) var<storage, read> SPOTS: array<vec4<f32>>;
@group(0) @binding(5) var<storage, read> LEDS: array<vec4<f32>>;
// Each texel's sums: its light's, and how many looks.
@group(0) @binding(6) var<storage, read_write> SUMS: array<vec4<f32>>;

// The way out of the middle for a point of a cube map's face (pms-livinginabox's cube.rs's `way`).
fn way(face: u32, u: f32, v: f32) -> vec3<f32> {
    switch face {
        case 0u: {
            return vec3<f32>(1.0, -v, -u);
        }
        case 1u: {
            return vec3<f32>(-1.0, -v, u);
        }
        case 2u: {
            return vec3<f32>(u, 1.0, v);
        }
        case 3u: {
            return vec3<f32>(u, -1.0, -v);
        }
        case 4u: {
            return vec3<f32>(u, -v, 1.0);
        }
        default: {
            return vec3<f32>(-u, -v, -1.0);
        }
    }
}

// The spots' light on a face at `p` facing `n`, each where nothing's in its way.
fn lit(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < JOB.spots; i++) {
        let a = SPOTS[i * 4u];
        let w = SPOTS[i * 4u + 1u];
        let c = SPOTS[i * 4u + 2u];
        let f = SPOTS[i * 4u + 3u];
        let to = a.xyz - p;
        let dist = length(to);
        if (dist > c.w) {
            continue;
        }
        let toward = to / dist;
        let facing = dot(n, toward);
        if (facing <= 0.0) {
            continue;
        }
        let off = -dot(toward, w.xyz);
        if (off <= a.w) {
            continue;
        }
        let k0 = clamp((off - a.w) / max(w.w - a.w, 1e-6), 0.0, 1.0);
        let k = k0 * k0 * (3.0 - 2.0 * k0);
        if (walk(p, toward, dist - 0.05, true).t > 0.0) {
            continue;
        }
        sum += c.xyz * ((1.0 + f.x * f.y * f.y) / (1.0 + f.x * dist * dist) * k * facing);
    }
    return sum;
}

// The light seen along `d` from where he stands.
fn seen(d: vec3<f32>) -> vec3<f32> {
    let m = walk(FROM, d, 200.0, false);
    if (m.t <= 0.0) {
        return NAVY * 0.5;
    }
    let what = what_of(m.tri);
    let s = what / 2u;
    let head = SURFACES[s * 4u];
    let kind = bitcast<u32>(head.w);
    if (kind == GLOWS) {
        return head.xyz;
    }
    if (kind == LEDS_KIND) {
        let uv = on_face(m, what);
        let led = bitcast<vec4<u32>>(SURFACES[s * 4u + 2u]);
        let wh = bitcast<vec4<u32>>(SURFACES[s * 4u + 3u]);
        let col = led.z + min(u32(max(uv.x * f32(wh.x), 0.0)), wh.x - 1u);
        let row = led.w + (wh.y - 1u - min(u32(max(uv.y * f32(wh.y), 0.0)), wh.y - 1u));
        return LEDS[led.x + row * led.y + col].xyz;
    }
    let p = FROM + d * m.t;
    var albedo = head.xyz;
    if (kind == STRIPES) {
        let k = floor((p.x + p.y + p.z) / 0.12);
        if (k - 2.0 * floor(k / 2.0) >= 1.0) {
            albedo = STRIPE_DARK;
        }
    }
    var n = SURFACES[s * 4u + 1u].xyz;
    if (dot(n, d) > 0.0) {
        n = -n;
    }
    return albedo * (NAVY + lit(p + n * 1e-3, n));
}

@compute @workgroup_size(64)
fn look(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= JOB.count) {
        return;
    }
    let i = JOB.first + id.x;
    let s = JOB.size;
    let face = i / (s * s);
    let y = (i / s) % s;
    let x = i % s;
    let u = (f32(x) + JOB.a) / f32(s) * 2.0 - 1.0;
    let v = (f32(y) + JOB.b) / f32(s) * 2.0 - 1.0;
    SUMS[i] = SUMS[i] + vec4<f32>(seen(normalize(way(face, u, v))), 1.0);
}
