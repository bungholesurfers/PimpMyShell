// The room's solid things met by the graphics card's ray tracing cores (gpu.rs's `POT_BY_QUERY`): their triangles in
// acceleration structures the card built, three, by their masks (the teapot alone, for the probe; the tall block, the TV, the
// chain and the picture lights; the front wall's picture light, which the photograph leaves out with that wall), each knowing
// where its triangles start in `TRIS` (its instance's custom data). One ray query through them all.

@group(0) @binding(9) var SHAPES: acceleration_structure;

const POT_MASK: u32 = 4u;
const SOLID_MASK: u32 = 1u;
const FRONT_MASK: u32 = 2u;

// The query for the ray from `o` along `d` before `most` through what `mask` says: what it met first (or, `any`, the first it
// found), as the card has it.
fn queried(o: vec3<f32>, d: vec3<f32>, most: f32, any: bool, mask: u32) -> RayIntersection {
    var flags = RAY_FLAG_FORCE_OPAQUE;
    if (any) {
        flags = RAY_FLAG_FORCE_OPAQUE | RAY_FLAG_TERMINATE_ON_FIRST_HIT;
    }
    var q: ray_query;
    rayQueryInitialize(&q, SHAPES, RayDesc(flags, mask, NEAR, most, o, d));
    while (rayQueryProceed(&q)) {}
    return rayQueryGetCommittedIntersection(&q);
}

// Where the ray from `o` along `d` meets the teapot before `most`, and its triangle's normal there (w, how far; less than 0, it
// doesn't): the nearest, or, `any`, the first the card finds. The teapot alone: for the probe (pot_tree.wgsl's `pot`).
fn pot(o: vec3<f32>, d: vec3<f32>, most: f32, any: bool) -> vec4<f32> {
    if (most <= NEAR) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    let h = queried(o, d, most, any, POT_MASK);
    if (h.kind != RAY_QUERY_INTERSECTION_TRIANGLE) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    let t = 3u * h.primitive_index;
    return vec4<f32>(normalize(cross(TRIS[t + 1u].xyz, TRIS[t + 2u].xyz)), h.t);
}

// What of the room's solid things the ray from `o` along `d` meets first before `limit` (or, `any`, the first it finds), as
// solids_by_shapes.wgsl and the teapot's tree have them: one query through every one, the front wall's picture light left out
// with the wall.
fn solids(o: vec3<f32>, d: vec3<f32>, limit: f32, any: bool) -> Met {
    if (limit <= NEAR) {
        return missed(limit);
    }
    let h = queried(o, d, limit, any, select(POT_MASK | SOLID_MASK | FRONT_MASK, POT_MASK | SOLID_MASK, OPEN));
    if (h.kind != RAY_QUERY_INTERSECTION_TRIANGLE) {
        return missed(limit);
    }
    let i = 3u * (h.instance_custom_data + h.primitive_index);
    return solid_met(TRIS[i].w, o, d, h.t, normalize(cross(TRIS[i + 1u].xyz, TRIS[i + 2u].xyz)));
}
