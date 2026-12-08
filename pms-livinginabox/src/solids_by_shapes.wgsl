    // (solids_by_shapes.wgsl, put here by gpu.rs's `source` on a card whose ray tracing cores don't trace: as lib.rs's
    // `Scene::meet_within` meets them, by their shapes' own sums, in `meet` itself, where the card's compiler keeps it quickest.)
    // The boxes: the tall block, the TV's cabinet and its set (the screen on the set's front), the disco ball's chain.
    for (var k = 0; k < 4; k++) {
        var foot = BLOCK_FOOT;
        var half = vec2<f32>(BLOCK_HALF);
        var high = BLOCK_HIGH;
        var turn = BLOCK_TURN;
        var albedo = WHITE;
        if (k == 1) {
            foot = TV_AT;
            half = CABINET.xy;
            high = CABINET.z;
            turn = TV_TURN;
            albedo = WOOD;
        } else if (k == 2) {
            foot = TV_AT + vec3<f32>(0.0, CABINET.z, 0.0);
            half = TV_SET.xy;
            high = TV_SET.z;
            turn = TV_TURN;
            albedo = PLASTIC;
        } else if (k == 3) {
            foot = CHAIN_AT;
            half = vec2<f32>(0.012);
            high = HIGH - CHAIN_AT.y;
            turn = 0.0;
            albedo = vec3<f32>(0.35);
        }
        let h = boxed(o, d, foot, half, high, turn);
        if (h.hit && h.along < best.along) {
            var glow = vec3<f32>(0.0);
            if (k == 2 && h.n.z > 0.5 && abs(h.p.x) <= SCREEN.x && h.p.y >= SCREEN.y && h.p.y <= SCREEN.z) {
                glow = bars((h.p.x + SCREEN.x) / (2.0 * SCREEN.x), (SCREEN.z - h.p.y) / (SCREEN.z - SCREEN.y));
            }
            best = matte(h.along, turned(h.n, turn), albedo);
            best.glow = glow;
            if (any) {
                return best;
            }
        }
    }
    // The picture lights: their brass, and their tubes, glowing underneath; only for a ray that comes as high as they are.
    let most = min(best.along, 1e3);
    let y0 = o.y;
    let y1 = o.y + d.y * most;
    if (max(y0, y1) >= FIX_BOTTOM && min(y0, y1) <= FIX_TOP) {
        for (var w = 0; w < 4; w++) {
            let wl = wall(w);
            if ((OPEN && wl.side == 5) || !passes(o, d, fix_lo(w), fix_hi(w), most)) {
                continue;
            }
            for (var j = 0; j < 3; j++) {
                let b = fix_box(w * 3 + j);
                let h = boxed(o, d, b.foot, b.half, b.high, 0.0);
                if (h.hit && h.along < best.along) {
                    best = mirror(h.along, h.n, BRASS, BRUSHED);
                    if (any) {
                        return best;
                    }
                }
            }
            let r = rod(o, d, fix_tube(w), wl.along, TUBE_R, TUBE_HALF);
            if (r.w > NEAR && r.w < best.along) {
                let p = o + d * r.w;
                let n = r.xyz;
                if (n.y < -1e-9 && abs(atan2(-wl.outward * n[wl.axis], -n.y) - AIM) <= SPREAD && abs(p[wl.along] - wl.mid) <= GLOW_HALF) {
                    best = glowing(r.w, n, PICTURE_GLOW);
                } else {
                    best = mirror(r.w, n, BRASS, BRUSHED);
                }
                if (any) {
                    return best;
                }
            }
        }
    }
