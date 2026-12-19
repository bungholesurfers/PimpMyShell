// The stage's bake as the graphics card does it (stage.rs's `Bake::direct` and `Bake::gather`), a group of 64 threads a
// receiver (a texel's middle, or a probe's way), its sums added up at the end. What's smoothed and filled and scaled between
// the passes, the processor does. Each thread's share of a receiver's rays is counted in steps the whole group takes together,
// so that every thread comes to the sums at once.

struct Job {
    first: u32,
    count: u32,
    bounce: u32,
    side: u32,
    emitters: u32,
    _a: u32,
    _b: u32,
    _c: u32,
}

@group(0) @binding(0) var<uniform> JOB: Job;
// Each face rays meet, three vec4s: what it gives back and what it is (as bits); the part of its tile it's over (from u, v, to
// u, v); the way it faces, and its tile (as bits).
@group(0) @binding(3) var<storage, read> HITS: array<vec4<f32>>;
// Each tile: its first texel, its texels across and down.
@group(0) @binding(4) var<storage, read> TILES: array<vec4<u32>>;
// Each receiver, two vec4s: where it is, and the way it faces.
@group(0) @binding(5) var<storage, read> RECEIVERS: array<vec4<f32>>;
// Each light's part, four vec4s: its first corner and which light (as bits); its edges, each with how many points along it (as
// bits); the way it faces, and its area.
@group(0) @binding(6) var<storage, read> EMITTERS: array<vec4<f32>>;
// Each texel's light the time before: each light's, red, green and blue.
@group(0) @binding(7) var<storage, read> LIGHT: array<f32>;
// Each receiver's sums: each light's straight light (`direct`), or each light's gathered and the rays met from behind (`gather`).
@group(0) @binding(8) var<storage, read_write> OUT: array<f32>;

var<workgroup> GOT: array<array<f32, 16>, 64>;

// The texel a face's (u, v) falls in (stage.rs's `texel_of`).
fn texel_of(face: u32, uv: vec2<f32>) -> u32 {
    let part = HITS[face * 3u + 1u];
    let tile = TILES[bitcast<u32>(HITS[face * 3u + 2u].w)];
    let tu = part.x + (part.z - part.x) * uv.x;
    let tv = part.y + (part.w - part.y) * uv.y;
    let x = clamp(i32(tu * f32(tile.y)), 0, i32(tile.y) - 1);
    let y = clamp(i32(tv * f32(tile.z)), 0, i32(tile.z) - 1);
    return tile.x + u32(y) * tile.y + u32(x);
}

// Point `s` of light part `e` as receiver `r` (at `at`, facing `n`) has it: its share of the light, or nothing if it's behind
// either or something's in the way.
fn point(r: u32, at: vec3<f32>, n: vec3<f32>, e: u32, s: u32) -> f32 {
    let o = EMITTERS[e * 4u].xyz;
    let u = EMITTERS[e * 4u + 1u];
    let v = EMITTERS[e * 4u + 2u];
    let en = EMITTERS[e * 4u + 3u].xyz;
    let nu = bitcast<u32>(u.w);
    let nv = bitcast<u32>(v.w);
    let i = s % nu;
    let j = s / nu;
    let id = (e << 12u) | s;
    let q = o + u.xyz * ((f32(i) + dice(r, id, 1u)) / f32(nu)) + v.xyz * ((f32(j) + dice(r, id, 2u)) / f32(nv));
    let d = q - at;
    let dd = dot(d, d);
    let dist = sqrt(dd);
    let way = d / dist;
    let cr = dot(n, way);
    let ce = -dot(en, way);
    if (cr <= 0.0 || ce <= 0.0) {
        return 0.0;
    }
    if (walk(at, way, dist - 2e-3, true).t > 0.0) {
        return 0.0;
    }
    return cr * ce / dd;
}

// Ray `ray` of receiver `r`'s gathering, added to `sum`: what the face it meets gives back of the light it had, each light's;
// or, met from behind, one more to the last.
fn ray_of(r: u32, at: vec3<f32>, n: vec3<f32>, ray: u32, sum: ptr<function, array<f32, 16>>) {
    let side = JOB.side;
    let way = out_of(n, ray % side, ray / side, side, dice(r, ray, 16u + 2u * JOB.bounce), dice(r, ray, 17u + 2u * JOB.bounce));
    let m = walk(at, way, 100.0, false);
    if (m.t <= 0.0) {
        return;
    }
    let what = what_of(m.tri);
    let face = what / 2u;
    let head = HITS[face * 3u];
    if (dot(HITS[face * 3u + 2u].xyz, way) > 0.0) {
        (*sum)[15] += 1.0;
        return;
    }
    if (bitcast<u32>(head.w) != BAKED) {
        return;
    }
    let t = texel_of(face, on_face(m, what));
    for (var s = 0u; s < 15u; s++) {
        (*sum)[s] += head[s % 3u] * LIGHT[t * 15u + s];
    }
}

// The group's sums, each `scale` times but the last, written for receiver `r` by its first thread once every thread's in.
fn summed(k: u32, r: u32, scale: f32) {
    workgroupBarrier();
    if (k == 0u) {
        for (var c = 0u; c < 16u; c++) {
            var total = 0.0;
            for (var t = 0u; t < 64u; t++) {
                total += GOT[t][c];
            }
            OUT[r * 16u + c] = select(total * scale, total, c == 15u);
        }
    }
}

@compute @workgroup_size(64)
fn direct(@builtin(workgroup_id) g: vec3<u32>, @builtin(local_invocation_index) k: u32) {
    let r = JOB.first + g.x;
    let at = RECEIVERS[r * 2u].xyz;
    let n = RECEIVERS[r * 2u + 1u].xyz;
    var sum: array<f32, 16>;
    for (var e = 0u; e < JOB.emitters; e++) {
        let points = bitcast<u32>(EMITTERS[e * 4u + 1u].w) * bitcast<u32>(EMITTERS[e * 4u + 2u].w);
        var got = 0.0;
        for (var base = 0u; base < points; base += 64u) {
            if (base + k < points) {
                got += point(r, at, n, e, base + k);
            }
        }
        let source = bitcast<u32>(EMITTERS[e * 4u].w);
        sum[source] += got * EMITTERS[e * 4u + 3u].w / f32(points) / 3.1415927;
    }
    GOT[k] = sum;
    summed(k, r, 1.0);
}

@compute @workgroup_size(64)
fn gather(@builtin(workgroup_id) g: vec3<u32>, @builtin(local_invocation_index) k: u32) {
    let r = JOB.first + g.x;
    let at = RECEIVERS[r * 2u].xyz;
    let n = RECEIVERS[r * 2u + 1u].xyz;
    let rays = JOB.side * JOB.side;
    var sum: array<f32, 16>;
    for (var base = 0u; base < rays; base += 64u) {
        if (base + k < rays) {
            ray_of(r, at, n, base + k, &sum);
        }
    }
    GOT[k] = sum;
    summed(k, r, 1.0 / f32(rays));
}
