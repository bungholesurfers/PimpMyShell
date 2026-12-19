// What PTV paints behind everything itself (bumps.rs's `Paint`, as `Paint::at` paints it): its `backdrop`, for the drawing that
// comes after this (gpu3d.hlsl). The frame's Paint constants say which and with what (gpu.rs's `backdrop`).

// solid's `norm`.
float3 norm3(float3 a) {
    float l = sqrt(dot(a, a));
    return a * (l > 0 ? 1.0 / l : 1.0);
}

// Space through a camera (PaintR, PaintU and PaintA: which ways its picture's across, up and ahead, with its width, height and
// how far the picture is from it in its pixels): stars (unless PaintI.z).
float3 sky_at(float fx, float fy) {
    float rw = PaintR.w, rh = PaintU.w, big_f = PaintA.w;
    float across = (fx + 0.5 - rw / 2.0) / big_f;
    float up = (rh / 2.0 - fy - 0.5) / big_f;
    float3 d = norm3(PaintA.xyz + PaintR.xyz * across + PaintU.xyz * up);
    int n = noise3((int)(d.x * 70.0 + 300.0), (int)(d.y * 70.0 + 300.0), (int)(d.z * 70.0 + 300.0));
    // bumps.rs's `set_star`: where a pixel's finer than a cell, the star only within a pixel of its cell's middle, never a flake.
    float near = 70.0 / big_f * (n > 252 ? 1.5 : 1.0);
    if (near < 0.34) {
        float3 cc = d * 70.0 + 300.0;
        float3 g = cc - floor(cc) - 0.5;
        float3 off = g - d * dot(g, d);
        if (dot(off, off) >= near * near)
            n = 0;
    }
    if (PaintI.z != 0)
        n = 0;
    return n > 252 ? float3(230, 230, 245) : (n > 249 ? float3(110, 112, 140) : float3(4, 6, 16));
}

// The sky as the feed draws it (bumps.rs's `FineSky`, to the same arithmetic): soft stars in their cells of a cube's faces; none, if
// PaintI.z.
float3 fine_sky_at(float fx, float fy) {
    float rw = PaintR.w, rh = PaintU.w, big_f = PaintA.w;
    float across = (fx + 0.5 - rw / 2.0) / big_f;
    float up = (rh / 2.0 - fy - 0.5) / big_f;
    float3 d = norm3(PaintA.xyz + PaintR.xyz * across + PaintU.xyz * up);
    float px = 1.0 / big_f;
    float3 c = float3(4, 6, 16);
    const float cells = 60.0;
    float ax = abs(d.x), ay = abs(d.y), az = abs(d.z);
    int face;
    float u, v;
    if (ax >= ay && ax >= az) {
        face = d.x <= 0.0 ? 1 : 0; u = d.y / ax; v = d.z / ax;
    } else if (ay >= az) {
        face = d.y <= 0.0 ? 3 : 2; u = d.x / ay; v = d.z / ay;
    } else {
        face = d.z <= 0.0 ? 5 : 4; u = d.x / az; v = d.y / az;
    }
    float cu = min(floor((u + 1.0) * 0.5 * cells), cells - 1.0), cv = min(floor((v + 1.0) * 0.5 * cells), cells - 1.0);
    int iu = (int)cu, iv = (int)cv;
    int n = PaintI.z != 0 ? 0 : noise4(face, iu, iv, 61);
    if (n > 238) {
        float su = (cu + 0.2 + 0.6 * (noise4(face, iu, iv, 62) / 255.0)) / cells * 2.0 - 1.0;
        float sv = (cv + 0.2 + 0.6 * (noise4(face, iu, iv, 63) / 255.0)) / cells * 2.0 - 1.0;
        float out_s = (face & 1) == 0 ? 1.0 : -1.0;
        float3 s = face < 2 ? float3(out_s, su, sv) : (face < 4 ? float3(su, out_s, sv) : float3(su, sv, out_s));
        s = norm3(s);
        bool bright = n > 250;
        float r = min((bright ? 2.6 : 1.8) * px, 0.15 / cells);
        float3 gap = d - s;
        float k = exp(-dot(gap, gap) / (r * r)) * (bright ? 1.0 : 0.65) * (0.65 + 0.35 * (noise4(face, iu, iv, 64) / 255.0));
        c = c + ((bright ? float3(236, 238, 252) : float3(176, 182, 214)) - c) * k;
    }
    return c;
}

// Either (the feed's, if PaintI.y), and Earth over it (earth.hlsl's, if PaintI.w): asked for here alone, as the compiler writes Earth
// out again, and takes a second over it, everywhere it's asked for.
float3 space_at(float fx, float fy) {
    bool fine = PaintI.y != 0;
    float3 c;
    if (fine)
        c = fine_sky_at(fx, fy);
    else
        c = sky_at(fx, fy);
    if (PaintI.w != 0)
        c = earth_over(c, earth_way(fx, fy), 1.0 / PaintA.w, 2.0);
    // (To the nearest whole number, as solid has it.)
    return fine || PaintI.w != 0 ? floor(clamp(c + 0.5, 0.0, 255.0)) : c;
}

// bumps.rs's `striped`: how much of the span from a to b is in a stripe, the stripes from each whole number to `duty` past it.
float striped(float a, float b, float duty) {
    float base = floor(a);
    a -= base;
    b -= base;
    if (b - a < 1e-6)
        return (a - floor(a)) < duty ? 1.0 : 0.0;
    float ua = floor(a) * duty + min(a - floor(a), duty), ub = floor(b) * duty + min(b - floor(b), duty);
    return clamp((ub - ua) / (b - a), 0.0, 1.0);
}

// The same as the feed draws it (bumps.rs's `fine_synthwave`): the sun's edge smooth, the grid each pixel's share of its lines.
float3 fine_synthwave_at(float fx, float fy) {
    float t = PaintF.x, rw = PaintF.y, rh = PaintF.z;
    float hz = rh * 0.58, sun_r = rh * 0.3;
    if (fy < hz) {
        float3 sky = float3(70, 10, 110) + (float3(20, 4, 40) - float3(70, 10, 110)) * (1.0 - fy / hz);
        float dx = fx + 0.5 - rw / 2.0, dy = fy + 0.5 - hz;
        float inside = clamp(sun_r - sqrt(dx * dx + dy * dy) + 0.5, 0.0, 1.0);
        float band = (hz - fy) / sun_r;
        float3 sun = (band < 0.55 && ((int)(fy / (rh * 0.035)) & 1) == 0) ? float3(40, 10, 70) : float3(255, 70, 150) + (float3(255, 220, 60) - float3(255, 70, 150)) * clamp(band, 0.0, 1.0);
        return floor(clamp(sky + (sun - sky) * inside, 0.0, 255.0));
    }
    float depth = (rh * 0.6) / (fy - hz + 1.0);
    float down = depth * depth / (rh * 0.6), across = depth * 1.8 / rw;
    float z = depth + t * 3.0;
    float along = striped(z - down / 2.0, z + down / 2.0, min(0.08 * pow(abs(depth), 0.3), 1.0));
    float rule = min(0.06 * min(depth, 3.0), 0.5);
    float off = (fx + 0.5 - rw / 2.0) / rw * 1.8;
    float x = off * depth + rule, span = across + abs(off * down);
    float rails = striped(x - span / 2.0, x + span / 2.0, 2.0 * rule);
    float k = 1.0 - (1.0 - along) * (1.0 - rails);
    return floor(clamp(float3(24, 6, 44) + (float3(255, 60, 200) - float3(24, 6, 44)) * k, 0.0, 255.0));
}

// A striped sunset over a neon grid rolling toward us, PaintF.x along, on a picture PaintF.y by PaintF.z.
float3 synthwave_at(float fx, float fy) {
    float t = PaintF.x, rw = PaintF.y, rh = PaintF.z;
    float hz = rh * 0.58, sun_r = rh * 0.3;
    float3 out_c;
    if (fy < hz) {
        float dx = fx + 0.5 - rw / 2.0, dy = fy + 0.5 - hz;
        float band = (hz - fy) / sun_r;
        if (!(dx * dx + dy * dy < sun_r * sun_r))
            out_c = mixed(float3(70, 10, 110), float3(20, 4, 40), 1.0 - fy / hz);
        else if (band < 0.55 && ((int)(fy / (rh * 0.035)) & 1) == 0)
            out_c = float3(40, 10, 70);
        else
            out_c = mixed(float3(255, 70, 150), float3(255, 220, 60), band);
    } else {
        // Below the horizon, fy - hz + 1 is above 0, and so's depth.
        float depth = (rh * 0.6) / (fy - hz + 1.0);
        float gz = rem(depth + t * 3.0, 1.0);
        float gx = rem((fx + 0.5 - rw / 2.0) / rw * depth * 1.8, 1.0);
        float rule = 0.06 * min(depth, 3.0);
        out_c = (gz < 0.08 * pow(abs(depth), 0.3) || gx < rule || gx > 1.0 - rule) ? float3(255, 60, 200) : float3(24, 6, 44);
    }
    return out_c;
}

// Down into a toilet bowl on a picture PaintF.x by PaintF.y, its tiles PaintF.z across, its water turned PaintR.x and PaintR.y
// settled.
float3 bowl_at(float fx, float fy) {
    float rw = PaintF.x, rh = PaintF.y, tile = PaintF.z, spin = PaintR.x, calm = PaintR.y;
    float dx = (fx + 0.5 - rw / 2.0) / (rw * 0.47), dy = (fy + 0.5 - rh / 2.0) / (rh * 0.47);
    float r = sqrt(dx * dx + dy * dy);
    if (r > 1.0)
        return (((int)(fx / tile) + (int)(fy / tile)) & 1) != 0 ? float3(196, 218, 230) : float3(168, 192, 208);
    if (r > 0.9)
        return float3(240, 242, 246);
    if (r > 0.84)
        return float3(196, 198, 208);
    float swirl = sin(atan2(dy, dx) * 3.0 + r * 10.0 * (1.0 - calm) - spin);
    if (r < 0.1 * (1.0 - calm))
        return float3(150, 110, 10);
    return swirl > 0.6 ? float3(196, 150, 18) : float3(246, 210, 46);
}

// What's behind it all at pixel p: PaintI.x says which (1, flat; 2, a gradient; 3, a sunburst; 4, the sky; 5, synthwave; 6, the
// bowl; 7, round a point; 8, a stage's glow; 9, a haze; 10, Sal's tartan; 11, rays), and its colors are PaintI.y and .z.
float3 backdrop(int2 p) {
    float fx = p.x, fy = p.y;
    float3 c1 = unpacked((uint)PaintI.y), c2 = unpacked((uint)PaintI.z);
    switch (PaintI.x) {
    case 7: {
        // Round (PaintF.x, PaintF.y) of the picture (PaintR.y by PaintR.z), stretched PaintF.z and .w, PaintR.x of it.
        float dx = (fx / PaintR.y - PaintF.x) * PaintF.z, dy = (fy / PaintR.z - PaintF.y) * PaintF.w;
        return mixed(c1, c2, sqrt(dx * dx + dy * dy) * PaintR.x);
    }
    case 8: {
        // Round (PaintF.x, PaintF.y), squashed a fifth up and down, out to PaintF.z.
        float dx = fx - PaintF.x, dy = (fy - PaintF.y) * 1.2;
        return mixed(c1, c2, sqrt(dx * dx + dy * dy) / PaintF.z);
    }
    case 9:
        return mixed(c1, c2, (fy / PaintF.y + fx / PaintF.x) * 0.6);
    case 10:
        // ads.hlsl's twin of the plaid, a check every PaintF.x pixels.
        return ads_plaid(int2(0, 0), 0.0, 0.0, float3(fx / PaintF.x, fy / PaintF.x, 0.0));
    case 11: {
        // Rays out from (PaintF.x, PaintF.y), PaintF.z long.
        float dx = fx - PaintF.x, dy = fy - PaintF.y;
        return (sin(atan2(dy, dx) * 6.0) > 0.3 && sqrt(dx * dx + dy * dy) < PaintF.z) ? c1 : c2;
    }
    case 1:
        return unpacked((uint)PaintI.y);
    case 2:
        return mixed(unpacked((uint)PaintI.y), unpacked((uint)PaintI.z), fy / PaintF.x);
    case 3: {
        float a = atan2(fy - PaintF.w, fx - PaintF.z) + PaintF.x;
        return ((int)((a / (2.0 * 3.14159265)) * PaintF.y + 100.0) & 1) != 0 ? unpacked((uint)PaintI.y) : unpacked((uint)PaintI.z);
    }
    case 4:
        return space_at(fx, fy);
    case 5:
        return PaintI.y != 0 ? fine_synthwave_at(fx, fy) : synthwave_at(fx, fy);
    case 6:
        return bowl_at(fx, fy);
    default:
        return float3(255, 0, 255);
    }
}
