// The teapot met by walking its tree (gpu.rs's `POT_BY_TREE`), on a graphics card whose ray tracing cores don't trace (it has
// none, or they didn't prove themselves): lib.rs's `Tree::hit`, node for node.

// A node of the tree (gpu.rs's `nodes`): a leaf's triangles (`start`, `count`), or its first child (`start`, `count` 0) and its
// second, and the axis its children were split along.
struct Node {
    lo: vec3<f32>,
    start: u32,
    hi: vec3<f32>,
    count: u32,
    second: u32,
    axis: u32,
    _a: u32,
    _b: u32,
}

@group(0) @binding(9) var<storage, read> NODES: array<Node>;

// Where the ray from `o` along `d` meets the teapot before `most`, and its triangle's normal there (w, how far; less than 0, it
// doesn't): the nearest, or, `any`, the first it finds.
fn pot(o: vec3<f32>, d: vec3<f32>, most: f32, any: bool) -> vec4<f32> {
    // A way that's square to an axis goes as near square as makes no odds, rather than dividing by nothing.
    let safe = select(d, vec3<f32>(1e-20), abs(d) < vec3<f32>(1e-20));
    let inv = 1.0 / safe;
    var best = most;
    var normal = vec3<f32>(0.0);
    var found = false;
    var stack: array<u32, 32>;
    var top = 1u;
    stack[0] = 0u;
    while (top > 0u) {
        top -= 1u;
        let n = NODES[stack[top]];
        let a = (n.lo - o) * inv;
        let b = (n.hi - o) * inv;
        let t0 = max(max(max(min(a.x, b.x), min(a.y, b.y)), min(a.z, b.z)), 0.0);
        let t1 = min(min(min(max(a.x, b.x), max(a.y, b.y)), max(a.z, b.z)), best);
        if (t0 > t1) {
            continue;
        }
        if (n.count == 0u) {
            // The nearer child looked in first (pushed last).
            var near = n.start;
            var far = n.second;
            if (d[n.axis] < 0.0) {
                near = n.second;
                far = n.start;
            }
            if (top + 2u <= 32u) {
                stack[top] = far;
                stack[top + 1u] = near;
                top += 2u;
            }
            continue;
        }
        for (var i = n.start; i < n.start + n.count; i++) {
            // Möller and Trumbore's.
            let v0 = TRIS[3u * i].xyz;
            let e1 = TRIS[3u * i + 1u].xyz;
            let e2 = TRIS[3u * i + 2u].xyz;
            let p = cross(d, e2);
            let det = dot(e1, p);
            if (abs(det) < 1e-12) {
                continue;
            }
            let s = o - v0;
            let u = dot(s, p) / det;
            if (u < 0.0 || u > 1.0) {
                continue;
            }
            let q = cross(s, e1);
            let v = dot(d, q) / det;
            if (v < 0.0 || u + v > 1.0) {
                continue;
            }
            let along = dot(e2, q) / det;
            if (along > NEAR && along < best) {
                best = along;
                normal = normalize(cross(e1, e2));
                found = true;
                if (any) {
                    return vec4<f32>(normal, best);
                }
            }
        }
    }
    if (!found) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    return vec4<f32>(normal, best);
}

