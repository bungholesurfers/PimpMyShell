// Rays among the sets' faces, as musical/tracer.rs casts them on the processor: the same triangles, the same tree, the same
// dice. Each box of the tree two vec4s (its least corner and its first, as bits; its most corner and how many, as bits: a leaf's
// triangles, or a branch's second child and 0, its first the next box); each triangle three (its first corner and what it is,
// as bits; its two edges).

@group(0) @binding(1) var<storage, read> NODES: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> TRIS: array<vec4<f32>>;

// What a ray met: how far along (NOWHERE if nothing), which triangle, where on it (its edges' shares).
struct Met {
    t: f32,
    tri: u32,
    u: f32,
    v: f32,
}

const NOWHERE: f32 = -1.0;

// A number from 0 to 1 that's always the same for the same three (tracer.rs's `dice`).
fn dice(a: u32, b: u32, c: u32) -> f32 {
    var h = (a * 0x9E3779B9u) ^ (b * 0x85EBCA6Bu) ^ (c * 0xC2B2AE35u);
    h = h ^ (h >> 16u);
    h = h * 0x7FEB352Du;
    h = h ^ (h >> 15u);
    h = h * 0x846CA68Bu;
    h = h ^ (h >> 16u);
    return f32(h >> 8u) / 16777216.0;
}

fn hits_box(o: vec3<f32>, inv: vec3<f32>, lo: vec3<f32>, hi: vec3<f32>, far: f32) -> bool {
    let a = (lo - o) * inv;
    let b = (hi - o) * inv;
    let near = max(max(max(min(a.x, b.x), min(a.y, b.y)), min(a.z, b.z)), 0.0);
    let end = min(min(min(max(a.x, b.x), max(a.y, b.y)), max(a.z, b.z)), far);
    return near <= end;
}

// Where the ray meets triangle `i`, if it does nearer than `far` and further than a hair: how far, and where on it; NOWHERE
// first if it doesn't.
fn hit(i: u32, o: vec3<f32>, d: vec3<f32>, far: f32) -> vec3<f32> {
    let a = TRIS[i * 3u].xyz;
    let e1 = TRIS[i * 3u + 1u].xyz;
    let e2 = TRIS[i * 3u + 2u].xyz;
    let p = cross(d, e2);
    let det = dot(e1, p);
    if (abs(det) < 1e-10) {
        return vec3<f32>(NOWHERE, 0.0, 0.0);
    }
    let inv = 1.0 / det;
    let s = o - a;
    let u = dot(s, p) * inv;
    if (u < 0.0 || u > 1.0) {
        return vec3<f32>(NOWHERE, 0.0, 0.0);
    }
    let q = cross(s, e1);
    let v = dot(d, q) * inv;
    if (v < 0.0 || u + v > 1.0) {
        return vec3<f32>(NOWHERE, 0.0, 0.0);
    }
    let t = dot(e2, q) * inv;
    if (t > 1e-4 && t < far) {
        return vec3<f32>(t, u, v);
    }
    return vec3<f32>(NOWHERE, 0.0, 0.0);
}

// The nearest triangle along `d` (of length 1) from `o` nearer than `far`; with `any`, the first found.
fn walk(o: vec3<f32>, d: vec3<f32>, far: f32, any: bool) -> Met {
    var best = Met(NOWHERE, 0u, 0.0, 0.0);
    var limit = far;
    let big = select(vec3<f32>(-1e12), vec3<f32>(1e12), d >= vec3<f32>(0.0));
    let inv = select(big, vec3<f32>(1.0) / d, abs(d) > vec3<f32>(1e-12));
    var stack: array<u32, 50>;
    stack[0] = 0u;
    var top = 1u;
    loop {
        if (top == 0u) {
            break;
        }
        top -= 1u;
        let at = stack[top];
        let lo = NODES[at * 2u];
        let hi = NODES[at * 2u + 1u];
        if (!hits_box(o, inv, lo.xyz, hi.xyz, limit)) {
            continue;
        }
        let first = bitcast<u32>(lo.w);
        let count = bitcast<u32>(hi.w);
        if (count > 0u) {
            for (var i = first; i < first + count; i++) {
                let h = hit(i, o, d, limit);
                if (h.x > 0.0) {
                    best = Met(h.x, i, h.y, h.z);
                    if (any) {
                        return best;
                    }
                    limit = h.x;
                }
            }
        } else if (top + 2u <= 50u) {
            stack[top] = first;
            stack[top + 1u] = at + 1u;
            top += 2u;
        }
    }
    return best;
}

// What triangle `tri` is part of (tracer.rs's `halves`: its face's number times 2, and which half).
fn what_of(tri: u32) -> u32 {
    return bitcast<u32>(TRIS[tri * 3u].w);
}

// Where on its face a ray met a triangle: its (u, v) as the face's corners have them (tracer.rs's `on_face`).
fn on_face(m: Met, what: u32) -> vec2<f32> {
    if ((what & 1u) == 0u) {
        return vec2<f32>(m.u + m.v, m.v);
    }
    return vec2<f32>(m.u, m.u + m.v);
}

// The way out of a surface facing `n` for stratum (`i`, `j`) of `side` by `side`, at (`r1`, `r2`) in it, cosine-weighted
// (tracer.rs's `out_of`).
fn out_of(n: vec3<f32>, i: u32, j: u32, side: u32, r1: f32, r2: f32) -> vec3<f32> {
    let other = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(n.x) > 0.9);
    let t = normalize(cross(other, n));
    let s = cross(n, t);
    let phi = 6.2831855 * (f32(i) + r1) / f32(side);
    let r = sqrt((f32(j) + r2) / f32(side));
    let z = sqrt(max(1.0 - r * r, 0.0));
    return normalize(t * (r * cos(phi)) + s * (r * sin(phi)) + n * z);
}
