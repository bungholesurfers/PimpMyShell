//! The shadows of whoever's on a board (him and the crew), cast by the lights round them: the Sun or Earth, and the park's lamps
//! that light them most (gi.rs's), each light's picture of their limbs (rig.rs's capsules) darkening what's drawn behind them, pixel
//! by pixel (solid's `Shades`, and the graphics card's the same). Each as dark as its light is of all the light round them, so that
//! what's bounced and the other lights still show in it; as soft at its edge as the light is big and the ground's far from the limb;
//! none from a light they're in the shade of already. The rails near the camera cast theirs the same way (park.rs's `THIN`): they're
//! too thin for the baked light's texels, which leaves them out. A rail's long, and some of it can be in the shade of a light while
//! the rest isn't: what of it each light sees is found along it, and kept while the light and the bake are the same (`RAILS`).

use std::cell::RefCell;
use std::rc::Rc;

use pms_draw::light::{EARTH, Light, SUN};
use pms_draw::solid::{CASTS, Cam, Cast, Ctx, Effect, LIMBS, Limb, SHADE_GAMMA, Shades, V3, add, cross, dot, lit, mul, norm, sub};

use super::gi::{self, Lightmaps};
use super::park::{THIN, Thin};

/// Somebody who casts a shadow: their limbs (rig.rs's `limbs`: ends, radius), where their middle is, and the ground under it.
pub(super) struct Body {
    pub limbs: Vec<(V3, V3, f32)>,
    pub mid: V3,
    pub ground: V3,
}

impl Body {
    /// `limbs`, whose middle's at `mid`, standing on whatever's under that.
    pub(super) fn of(limbs: Vec<(V3, V3, f32)>, mid: V3) -> Body {
        let ground = pms_skate::park::PARK.look(mid, [mid[0], mid[1] - 14.0, mid[2]]).map_or([mid[0], 0.0, mid[2]], |h| h.at);
        Body { limbs, mid, ground }
    }
}

/// How many lights each body casts a shadow from, at the most, the nearest first (whoever's past these, one); and how many shadows
/// they've all together, so that the rails' have room. How many lights each rail does; and how much of the light round it one has to
/// be to cast one.
const EACH: [usize; 5] = [3, 3, 3, 2, 2];
const BODIES: usize = 18;
const RAIL_EACH: usize = 2;
const LEAST: f32 = 0.08;
/// How dark a shadow gets at its darkest, of what was there: where the lights' shares come to all of it, overlapping.
const FLOOR: f32 = 0.2;

/// How much of the lamps' light round a place is off something else, at the least.
const BOUNCED: f32 = 0.2;
/// How far round the middle of a shadow it's looked at whether its light gets there (m).
const ROUND: f32 = 0.9;

/// A picture's numbers of light (as the park's drawn, or its probes have it) as light.
fn light_of(x: f32) -> f32 {
    x.max(0.0).powf(SHADE_GAMMA)
}
/// How far past whoever casts it a shadow goes, at the most: a lamp's; the Sun's and Earth's, which are low over the park and throw it a
/// long way; a floodlight's mast's, 18 m tall.
const REACH: f32 = 30.0;
const LOW_REACH: f32 = 90.0;
const MAST_REACH: f32 = 80.0;
/// How far a look from a floodlight's mast starts out from its middle: past the corners of the game's pillar for it.
const MAST_CLEAR: f32 = 0.5;
/// How wide the Sun's and Earth's discs look, from their middles to their edges, as tangents: the Sun's half a degree across, and
/// Earth's, from the Moon, near enough two.
const SUN_WIDE: f32 = 0.0047;
const EARTH_WIDE: f32 = 0.0166;

/// The shadows of `bodies`, and of `rails` (`THIN`'s, each with how much of its shadow there is: less, as it fades out far off), in
/// `light`, `baked` as the park's lit, as seen by `cam`: none, if there's no light to cast one.
pub(super) fn shades(cam: &Cam, light: &Light, baked: Option<&Lightmaps>, bodies: &[Body], rails: &[(usize, f32)]) -> Option<Effect> {
    let (eye, r, u, f, big_f) = cam.basis();
    let mut s = Shades { eye, r, u, f, big_f, floor: FLOOR, block: 2, casts: [Cast::default(); CASTS], n: 0, limbs: [Limb::default(); LIMBS], nl: 0 };
    'all: {
        for (k, b) in bodies.iter().enumerate() {
            let mut ons = lights(light, baked, b.mid);
            ons.sort_by(|x, y| y.share.total_cmp(&x.share));
            // (Whether each gets to the ground there is looked at only for those it comes to: it's most of what a shadow costs.)
            for on in ons.iter().filter_map(landed).take(EACH.get(k).copied().unwrap_or(1).min(BODIES.saturating_sub(s.n))) {
                if s.n == CASTS {
                    break 'all;
                }
                // No room for all these limbs may leave room for something with fewer.
                put(&mut s, &b.limbs, b.mid, (b.mid[1] - b.ground[1] + 2.5, farthest(on.point)), &on, false);
            }
        }
        if let Some(lm) = baked {
            for &(i, fade) in rails {
                for seen in rail_lights(i, light, lm).iter() {
                    let on = On { share: seen.on.share * fade, ..seen.on };
                    let t = &THIN[i];
                    let top = t.limbs.iter().map(|(a, b, _)| a[1].max(b[1])).fold(t.mid[1], f32::max);
                    if !put(&mut s, &seen.limbs, seen.mid, (top - t.ground[1] + 2.5, reach(t, on.point)), &on, true) {
                        break 'all;
                    }
                }
            }
        }
    }
    (s.n > 0).then_some(Effect::Shades(s))
}

/// `limbs`' shadow from the light `on` onto `s`, if there's room for it (`reach`: how high they stand over the ground under them, with
/// some to spare, and how far past them it goes at the most); `drawn` in the park it falls on (a rail's).
fn put(s: &mut Shades, limbs: &[(V3, V3, f32)], mid: V3, reach: (f32, f32), on: &On, drawn: bool) -> bool {
    if s.n == CASTS || s.nl + limbs.len() > LIMBS {
        return false;
    }
    s.casts[s.n] = Cast { drawn, ..cast(limbs, mid, reach, on, &mut s.limbs, s.nl) };
    s.nl += limbs.len();
    s.n += 1;
    true
}

/// A light that casts a shadow: the way to it and whether it's a lamp (there) or as far off as the Sun (that way), its share of the
/// light where the shadow lands and how big it looks (a lamp's head, or a tangent).
#[derive(Clone, Copy)]
struct On {
    at: V3,
    point: bool,
    share: f32,
    size: f32,
    /// Where the shadow of the middle of it lands and the way that faces, till it's been looked at whether the light gets there
    /// (`landed`); with baked light, that knows of what's in its way.
    land: Option<(V3, V3)>,
}

/// How near a lamp has to be to light them enough to cast a shadow: the floodlights light the park from across it.
const LAMP_NEAR: f32 = 70.0;

/// The lights that could cast a shadow of what's at `p`, lighting it: the Sun and Earth, up; the lamps near enough. And which lamp.
fn lighting(light: &Light, baked: Option<&Lightmaps>, p: V3) -> Vec<(V3, bool, Option<usize>, f32)> {
    let mut from: Vec<(V3, bool, Option<usize>, f32)> = [(light.sun, SUN_WIDE), (light.earth, EARTH_WIDE)].into_iter().filter(|((way, much), _)| *much > 0.002 && way[1] > 0.0).map(|((way, _), wide)| (way, false, None, wide)).collect();
    if baked.is_some() {
        for (i, at) in gi::lamps().enumerate() {
            let to = sub(at, p);
            if dot(to, to) < LAMP_NEAR * LAMP_NEAR && gi::lamp_on(i, p, norm(to), light).iter().any(|c| *c > 0.02) {
                from.push((at, true, Some(i), gi::LAMP_HEAD));
            }
        }
    }
    from
}

/// Whether the light at `at` (`point`: a lamp there; or that way) is in nothing's way from `p`.
fn sees(p: V3, at: V3, point: bool) -> bool {
    let toward = if point { at } else { add(p, mul(at, 80.0)) };
    pms_skate::park::PARK.look(p, toward).is_none()
}

/// The lights that can see what's at `p` and cast its shadow on something, with their shares of the light where its shadow lands.
fn lights(light: &Light, baked: Option<&Lightmaps>, p: V3) -> Vec<On> {
    lighting(light, baked, p).into_iter().filter(|(at, point, ..)| sees(p, *at, *point)).filter_map(|(at, point, lamp, size)| on(light, baked, p, at, point, lamp, size, farthest(point))).collect()
}

/// How much of the ground round `q` (facing `n`) the light at `at` gets to, of its middle and four points round it: where a ramp's in
/// its way already, a shadow of it more would be a shadow twice over.
fn lands(q: V3, n: V3, at: V3, point: bool) -> f32 {
    let along = norm(cross(n, if n[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] }));
    let other = cross(n, along);
    let round = [(0.0, 0.0), (ROUND, 0.0), (-ROUND, 0.0), (0.0, ROUND), (0.0, -ROUND)];
    round.iter().filter(|(a, b)| sees(add(q, add(mul(along, *a), mul(other, *b))), at, point)).count() as f32 / round.len() as f32
}

/// The light at `at` casting the shadow of what's at `p`: how much of the light where that lands (`reach` past it at the most; as
/// light) it is there, if it's enough to show.
#[allow(clippy::too_many_arguments)]
fn on(light: &Light, baked: Option<&Lightmaps>, p: V3, at: V3, point: bool, lamp: Option<usize>, size: f32, reach: f32) -> Option<On> {
    let park = &*pms_skate::park::PARK;
    let away = if point { norm(sub(p, at)) } else { mul(at, -1.0) };
    let land = park.look(p, add(p, mul(away, reach)))?;
    let (q, n) = (add(land.at, mul(land.n, 0.05)), norm(land.n));
    let share = match baked {
        Some(lm) => {
            // As a bake adds it up: what's straight from the lights as a picture's numbers, and as light with what's bounced. The probe
            // has all but the Sun's and Earth's: the lamps' there as much as they'd come to with nothing in their way, but for some of
            // it that's always bounced.
            let heaven = |way: V3, much: f32, k: f32| k * much * gi::slant(dot(n, way).max(0.0));
            let of_lamp = |i: usize| gi::lamp_on(i, q, n, light).iter().sum::<f32>() / 3.0;
            let this = match lamp {
                Some(i) => of_lamp(i),
                None if at == light.sun.0 => heaven(at, light.sun.1, gi::EXPOSED * SUN),
                None => heaven(at, light.earth.1, EARTH),
            };
            if this < 0.01 {
                return None;
            }
            let probe = lm.probe_at(add(q, mul(n, 0.25)));
            let around: f32 = (0..3).map(|k| n[k] * n[k] * probe[2 * k + usize::from(n[k] < 0.0)].iter().map(|c| light_of(*c)).sum::<f32>() / 3.0).sum();
            let lamps = (0..gi::lamps().count()).map(of_lamp).sum::<f32>().min(((1.0 - BOUNCED) * around).powf(1.0 / SHADE_GAMMA));
            let straight = lamps + heaven(light.sun.0, light.sun.1, gi::EXPOSED * SUN) + heaven(light.earth.0, light.earth.1, EARTH);
            let all = around - light_of(lamps) + light_of(straight);
            (light_of(straight) - light_of(straight - this)) / all.max(1e-4)
        }
        // Drawn by the Sun and Earth alone, as a picture's numbers: a share of those, made a share of the light.
        None => {
            let much = if at == light.sun.0 { light.sun.1 } else { light.earth.1 };
            let all = lit(n, light.ambient, &Ctx { light: Some(*light), ..Ctx::default() }).max(1e-3);
            let of = ((1.0 - light.ambient) * much * dot(n, at).max(0.0) / all).min(1.0);
            1.0 - (1.0 - of).powf(SHADE_GAMMA)
        }
    };
    (share >= LEAST).then_some(On { at, point, share, size, land: baked.map(|_| (q, n)) })
}

/// `on`, by how much of where its shadow lands it gets to, if that's still enough to show.
fn landed(on: &On) -> Option<On> {
    let share = on.share * on.land.map_or(1.0, |(q, n)| lands(q, n, on.at, on.point));
    (share >= LEAST).then_some(On { share, land: None, ..*on })
}

/// A light a rail casts a shadow from: what of it the light sees (its limbs: the stretches of its bar, its posts), the middle of
/// that, and the light.
struct Seen {
    limbs: Vec<(V3, V3, f32)>,
    mid: V3,
    on: On,
}

/// How far apart a rail's bar is looked at from (each of its stretches in or out of a light's shade).
const ALONG: f32 = 0.75;

/// The lights rail `i` casts its shadow from (`RAIL_EACH` at the most, the most of the light first), each with what of it the light
/// sees: from what's kept, if the light and the bake are the same as when they were found.
fn rail_lights(i: usize, light: &Light, lm: &Lightmaps) -> Rc<Vec<Seen>> {
    let kept = RAILS.with_borrow_mut(|kept| {
        let key = (light.key(), lm.number);
        if kept.0 != key {
            *kept = (key, vec![None; THIN.len()]);
        }
        kept.1[i].clone()
    });
    kept.unwrap_or_else(|| {
        let found = Rc::new(rail_seen(i, light, lm));
        RAILS.with_borrow_mut(|kept| kept.1[i] = Some(found.clone()));
        found
    })
}

/// The lights each rail casts its shadow from, for the light and the bake they were found for (`Light::key`, `Lightmaps::number`).
type RailsKept = ((u64, u32), Vec<Option<Rc<Vec<Seen>>>>);
/// What of a rail a light sees (`rail_sees`); and what of each rail each light sees, for the light alone (`Light::key`: the lamps
/// never move, and the Sun and Earth a step at a time), by the rail and the light (its place or way, as bits, and whether it's a lamp).
type Sees = Rc<(Vec<(V3, V3, f32)>, Option<V3>)>;
type SeesKept = (u64, std::collections::HashMap<(usize, [u32; 3], bool), Sees>);

thread_local! {
    static RAILS: RefCell<RailsKept> = const { RefCell::new(((0, u32::MAX), Vec::new())) };
    static SEES: RefCell<SeesKept> = RefCell::new((0, std::collections::HashMap::new()));
}

/// The lights rail `i` casts its shadow from, found: the lights that light its ends or middle, the most of the light where its shadow
/// lands first, each that sees any of it with the stretches of its bar and the posts that see it, and its share where the shadow of
/// the middle of the longest stretch lands; till there are `RAIL_EACH`.
fn rail_seen(i: usize, light: &Light, lm: &Lightmaps) -> Vec<Seen> {
    let t = &THIN[i];
    let mut from: Vec<(V3, bool, Option<usize>, f32)> = Vec::new();
    for p in [t.bar[0], t.mid, t.bar[1]] {
        for l in lighting(light, Some(lm), p) {
            if !from.iter().any(|f| f.0 == l.0 && f.1 == l.1) {
                from.push(l);
            }
        }
    }
    let mut ons: Vec<(On, Option<usize>)> = from.into_iter().filter_map(|(at, point, lamp, size)| on(light, Some(lm), past(t, t.mid, at, point, false), at, point, lamp, size, reach(t, point)).and_then(|o| landed(&o)).map(|o| (o, lamp))).collect();
    ons.sort_by(|x, y| y.0.share.total_cmp(&x.0.share));
    let mut found = Vec::new();
    for (o, lamp) in ons {
        if found.len() == RAIL_EACH {
            break;
        }
        let seen = SEES.with_borrow_mut(|sees| {
            if sees.0 != light.key() {
                *sees = (light.key(), std::collections::HashMap::new());
            }
            sees.1.get(&(i, o.at.map(f32::to_bits), o.point)).cloned()
        });
        let seen = seen.unwrap_or_else(|| {
            let seen = Rc::new(rail_sees(t, o.at, o.point));
            SEES.with_borrow_mut(|sees| sees.1.insert((i, o.at.map(f32::to_bits), o.point), seen.clone()));
            seen
        });
        let Some(mid) = seen.1 else { continue };
        // Its share where the shadow of what sees it lands, if that's not its middle.
        let Some(o) = (if mid == t.mid { Some(o) } else { on(light, Some(lm), past(t, mid, o.at, o.point, false), o.at, o.point, lamp, o.size, reach(t, o.point)).and_then(|o| landed(&o)) }) else { continue };
        found.push(Seen { limbs: seen.0.clone(), mid, on: o });
    }
    found
}

/// What of `t` the light at `at` (`point`: a lamp there; or that way) sees: the stretches of its bar from each look that sees it to
/// the next that doesn't, halfway between, and its posts that do three quarters of the way up; and the middle of its longest
/// stretch, if any of it does.
fn rail_sees(t: &Thin, at: V3, point: bool) -> (Vec<(V3, V3, f32)>, Option<V3>) {
    let ([a, b], bar_r) = (t.bar, t.limbs[0].2);
    let long = dot(sub(b, a), sub(b, a)).sqrt();
    let steps = (long / ALONG).ceil().max(1.0) as usize;
    let at_k = |k: f32| add(a, mul(sub(b, a), k));
    let lit: Vec<bool> = (0..=steps).map(|k| at_k(k as f32 / steps as f32)).map(|p| sees(past(t, p, at, point, true), at, point)).collect();
    let mut limbs = Vec::new();
    let mut longest = (0.0f32, None);
    let mut k = 0;
    while k <= steps {
        if !lit[k] {
            k += 1;
            continue;
        }
        let first = k;
        while k < steps && lit[k + 1] {
            k += 1;
        }
        let half = 0.5 / steps as f32;
        let (ka, kb) = (if first == 0 { 0.0 } else { first as f32 / steps as f32 - half }, if k == steps { 1.0 } else { k as f32 / steps as f32 + half });
        limbs.push((at_k(ka), at_k(kb), bar_r));
        if kb - ka > longest.0 {
            // All of it: its middle, as the rail's.
            longest = (kb - ka, Some(if ka == 0.0 && kb == 1.0 { t.mid } else { at_k((ka + kb) / 2.0) }));
        }
        k += 1;
    }
    if longest.1.is_some() {
        limbs.extend(t.limbs[1..].iter().filter(|(foot, top, _)| sees(add(*foot, mul(sub(*top, *foot), 0.75)), at, point)).copied());
    }
    (limbs, longest.1)
}

/// How far past somebody their shadow goes, at the most, from a lamp (`point`), or the Sun or Earth.
fn farthest(point: bool) -> f32 {
    if point { REACH } else { LOW_REACH }
}

/// How far past a thin thing its shadow goes, at the most.
fn reach(t: &Thin, point: bool) -> f32 {
    if t.mast { MAST_REACH } else { farthest(point) }
}

/// `p`, on `t`, moved out of what the game has standing there (a floodlight's mast is a pillar 0.6 m across to him, `props`) toward
/// the light at `at` (`point`: a lamp there; or that way), or away from it: a look from inside it meets it.
fn past(t: &Thin, p: V3, at: V3, point: bool, toward: bool) -> V3 {
    if !t.mast {
        return p;
    }
    let way = if point { norm(sub(at, p)) } else { at };
    add(p, mul(way, if toward { MAST_CLEAR } else { -MAST_CLEAR }))
}

/// `limbs` (whose middle's at `mid`, standing `reach.0` over the ground under them, with some to spare, and casting a shadow `reach.1`
/// at the most) as the light `on` sees it (a lamp there, `size` its head's radius; or that way, as far off as the Sun, `size` a
/// tangent), its limbs onto `out` from `first`.
fn cast(limbs: &[(V3, V3, f32)], mid: V3, (high, most): (f32, f32), on: &On, out: &mut [Limb; LIMBS], first: usize) -> Cast {
    let On { at, point, share, size, .. } = *on;
    let ez = if point { norm(sub(mid, at)) } else { at };
    let ex = norm(cross(if ez[1].abs() < 0.95 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }, ez));
    let ey = cross(ez, ex);
    let mut c = Cast { at, point, size, ex, ey, ez, share, first, count: limbs.len(), ..Cast::default() };
    let mut least = f32::MAX;
    for (k, (a, z, r)) in limbs.iter().enumerate() {
        let ((qa, da), (qb, db)) = (c.seen(*a), c.seen(*z));
        let depth = (da + db) / 2.0;
        out[first + k] = Limb { a: qa, b: qb, r: if point { r / depth.max(0.1) } else { *r }, da, db };
        least = least.min(da.min(db) - r);
    }
    // Round them in the light's picture: a capsule along the longest of them (a rail's bar), as far round as the furthest of them
    // goes; or round their middle, if that's less.
    let these = &out[first..first + limbs.len()];
    let n = (2 * these.len()).max(1) as f32;
    let middle = these.iter().fold([0.0f32; 2], |m, l| [m[0] + (l.a[0] + l.b[0]) / n, m[1] + (l.a[1] + l.b[1]) / n]);
    let far = these.iter().map(|l| (l.a[0] - middle[0]).hypot(l.a[1] - middle[1]).max((l.b[0] - middle[0]).hypot(l.b[1] - middle[1])) + l.r).fold(0.0f32, f32::max);
    let long = |l: &Limb| (l.b[0] - l.a[0]).hypot(l.b[1] - l.a[1]);
    let spine = these.iter().copied().max_by(|x, y| long(x).total_cmp(&long(y))).unwrap_or_default();
    let from = |p: [f32; 2]| {
        let (ab, ap) = ([spine.b[0] - spine.a[0], spine.b[1] - spine.a[1]], [p[0] - spine.a[0], p[1] - spine.a[1]]);
        let t = ((ap[0] * ab[0] + ap[1] * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-12)).clamp(0.0, 1.0);
        (ap[0] - ab[0] * t).hypot(ap[1] - ab[1] * t)
    };
    let along = these.iter().map(|l| from(l.a).max(from(l.b)) + l.r).fold(0.0f32, f32::max);
    (c.round, c.spine) = if along < far { ([spine.a[0], spine.a[1], along], spine.b) } else { ([middle[0], middle[1], far], middle) };
    c.depth = least;
    // As far as the ground under them, and further where it falls away (a ramp's bottom, a bowl's), the way the light goes.
    let away = if point { ez } else { mul(ez, -1.0) };
    c.reach = if away[1] < -0.05 { (high / -away[1]).min(most) } else { most };
    // A box round all of it: a ball round them, and one as far as it goes, as much bigger as the light spreads and softens.
    let big = limbs.iter().map(|(a, z, r)| (dot(sub(*a, mid), sub(*a, mid)).sqrt().max(dot(sub(*z, mid), sub(*z, mid)).sqrt())) + r).fold(0.0f32, f32::max) + 0.2;
    let end = add(mid, mul(away, c.reach));
    let end_big = if point {
        let d = dot(sub(mid, at), sub(mid, at)).sqrt().max(0.5);
        big * (d + c.reach) / d + size * c.reach / d
    } else {
        big + size * c.reach
    };
    c.space = [std::array::from_fn(|k| (mid[k] - big).min(end[k] - end_big)), std::array::from_fn(|k| (mid[k] + big).max(end[k] + end_big))];
    c
}
