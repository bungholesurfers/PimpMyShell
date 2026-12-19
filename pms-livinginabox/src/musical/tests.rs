use super::jacket::Arena;
use super::stage::*;
use super::*;
use crate::Progress;
use std::time::Instant;

/// A face's area, as a vector the way it faces.
fn area(f: &SetFace) -> V {
    let p = f.pts;
    mul(cross(sub(p[3], p[1]), sub(p[2], p[0])), 0.5)
}

/// What a piece's faces close round: the sum of their areas as vectors (nothing, if they close), and the volume inside.
fn closure(faces: &[SetFace]) -> (V, f32) {
    let mut sum = [0.0; 3];
    let mut volume = 0.0;
    for f in faces {
        let a = area(f);
        sum = add(sum, a);
        let mid = mul(add(add(f.pts[0], f.pts[1]), add(f.pts[2], f.pts[3])), 0.25);
        volume += dot(mid, a) / 3.0;
    }
    (sum, volume)
}

fn polygon_area(c: &[[f32; 2]]) -> f32 {
    (0..c.len()).map(|i| c[i][0] * c[(i + 1) % c.len()][1] - c[(i + 1) % c.len()][0] * c[i][1]).sum::<f32>().abs() / 2.0
}

#[test]
fn every_id_has_its_piece_and_its_own_number() {
    let mut seen = std::collections::HashSet::new();
    for p in sets() {
        assert!(seen.insert(p.id), "{:?} twice", p.id);
        assert!(!p.faces.is_empty(), "{:?} has no faces", p.id);
        for f in &p.faces {
            assert!(f.pts.iter().flatten().all(|c| c.is_finite()), "{:?}", p.id);
            assert!((dot(f.n, f.n) - 1.0).abs() < 1e-3, "{:?}'s normal {:?}", p.id, f.n);
        }
    }
    assert_eq!(piece(Id::Organ).id, Id::Organ);
    assert_eq!(seen.len(), Id::Organ as usize, "a piece for each Id, numbered from 1");
}

#[test]
fn the_pieces_are_closed_where_they_must_be() {
    let trap = (TRAP[1] - TRAP[0]) * (TRAP[3] - TRAP[2]) * WALL;
    let side = HIGH * DEEP * WALL - trap;
    let back = (2.0 * (HALF + WALL)) * HIGH * WALL;
    let ceiling = (2.0 * (HALF + WALL)) * WALL * (DEEP + WALL);
    let tall = polygon_area(&[[-1.45, 2.47], [0.13, 2.96], [-0.36, 4.56], [-1.94, 4.06]]) * 3.3;
    let short = polygon_area(&[[-0.12, 1.14], [1.48, 0.65], [1.96, 2.25], [0.38, 2.72]]) * 1.65;
    for (id, volume) in [(Id::RedWall, side), (Id::GreenWall, side), (Id::LidRed, trap), (Id::LidGreen, trap), (Id::BackWall, back), (Id::Ceiling, ceiling), (Id::TallBlock, tall), (Id::ShortBlock, short)] {
        let (sum, inside) = closure(&piece(id).faces);
        assert!(dot(sum, sum).sqrt() < 1e-3, "{id:?} isn't closed: {sum:?}");
        assert!((inside - volume).abs() < 1e-3 * volume.max(1.0), "{id:?} holds {inside}, not {volume}");
    }
    // Every face of the box's solids faces out of it.
    for id in [Id::TallBlock, Id::ShortBlock] {
        let faces = &piece(id).faces;
        let mid = mul(faces.iter().flat_map(|f| f.pts).fold([0.0; 3], add), 1.0 / (4 * faces.len()) as f32);
        for f in faces {
            let at = mul(add(add(f.pts[0], f.pts[1]), add(f.pts[2], f.pts[3])), 0.25);
            assert!(dot(sub(at, mid), f.n) > 0.0, "{id:?} has a face facing in");
        }
    }
    // The box inside is closed but for its front: its tiles' areas, as vectors, sum to the opening's, facing out.
    let walls = [Id::RedWall, Id::GreenWall, Id::BackWall, Id::Ceiling, Id::Floor];
    let mut sum = [0.0; 3];
    for t in tiles().iter().filter(|t| walls.contains(&t.id) && t.w == 24) {
        sum = add(sum, mul(cross(sub(t.pts[3], t.pts[1]), sub(t.pts[2], t.pts[0])), 0.5));
    }
    assert!(dot(add(sum, [0.0, 0.0, HIGH * 2.0 * HALF]), add(sum, [0.0, 0.0, HIGH * 2.0 * HALF])).sqrt() < 1e-3, "{sum:?}");
}

#[test]
fn every_lightmapped_face_lies_over_its_tile() {
    let corners = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let mut texels = 0;
    for p in sets() {
        for f in &p.faces {
            let (Paint::Baked { map, .. } | Paint::Lena { map, .. }) = f.paint else { continue };
            let t = &tiles()[usize::from(map.tile)];
            assert!(dot(t.n, f.n) > 0.999, "{:?}'s face faces otherwise than its tile", p.id);
            for (i, [u, v]) in corners.into_iter().enumerate() {
                let [tu, tv] = map.uv(u, v);
                let at = cornell_at(t, tu, tv);
                let off = sub(at, f.pts[i]);
                // The light's rim hangs a centimetre under the ceiling, over which it's lit.
                assert!(dot(off, off).sqrt() < 0.011, "{:?}'s corner {i} is {off:?} off its tile", p.id);
            }
        }
    }
    for t in tiles() {
        texels += usize::from(t.w) * usize::from(t.h);
    }
    assert!((5000..7000).contains(&texels), "{texels} texels");
    assert_eq!(firsts().1, texels);
}

fn cornell_at(t: &Tile, u: f32, v: f32) -> V {
    let p = t.pts;
    add(add(mul(p[0], (1.0 - u) * (1.0 - v)), mul(p[1], u * (1.0 - v))), add(mul(p[2], u * v), mul(p[3], (1.0 - u) * v)))
}

#[test]
fn the_sets_move_as_the_set_says() {
    let down = Motion { sides: 1.0, back: 1.0, ceiling: 1.0, blocks: 1.0, booth: 1.0, pulpits: [1.0, 1.0], cracks: 1.0 };
    // The side walls lie face up on the deck, their insides 0.12 up, out to 8.25 either way.
    for (id, side) in [(Id::RedWall, -1.0f32), (Id::GreenWall, 1.0)] {
        let faces = piece(id).placed(&down);
        let insides: Vec<&SetFace> = faces.iter().filter(|f| matches!(f.paint, Paint::Baked { .. })).collect();
        assert!(!insides.is_empty());
        for f in insides {
            assert!(f.n[1] > 0.999, "{id:?} faces {:?}", f.n);
            for p in f.pts {
                assert!((p[1] - WALL).abs() < 1e-4 && p[0] * side >= HALF - 1e-4 && p[0] * side <= HALF + HIGH + 1e-4, "{id:?} at {p:?}");
            }
        }
    }
    // Lena's red picture lies at x -6.85 to -5.25, z 0.8 to 2.4.
    let lena = piece(Id::LenaRed).placed(&down);
    let picture = lena.iter().find(|f| matches!(f.paint, Paint::Lena { .. })).expect("her picture");
    let xs: Vec<f32> = picture.pts.iter().map(|p| p[0]).collect();
    assert!((xs.iter().copied().fold(f32::MAX, f32::min) + 6.85).abs() < 0.02 && (xs.iter().copied().fold(f32::MIN, f32::max) + 5.25).abs() < 0.02, "{xs:?}");
    // The lid comes up with Samuel's lift: its top 0.6 over the flat; under the deck when his lift's down its shaft.
    let top = |m: &Motion| piece(Id::LidRed).placed(m).iter().filter(|f| f.n[1] > 0.99).map(|f| f.pts[0][1]).fold(f32::MIN, f32::max);
    assert!((top(&down) - (WALL + LIFT_RISE)).abs() < 1e-4, "{}", top(&down));
    assert!(top(&Motion { pulpits: [-5.0, 1.0], ..down }) < -2.5);
    let lectern_foot = |m: &Motion| piece(Id::PulpitSamuel).placed(m).iter().flat_map(|f| f.pts).map(|p| p[1]).fold(f32::MAX, f32::min);
    assert!((lectern_foot(&down) - (WALL + LIFT_RISE)).abs() < 1e-4);
    // The back wall and the ceiling fly 14 m; the blocks sink 3.5; the booth's top comes up to 1.06.
    let low = |id: Id, m: &Motion| piece(id).placed(m).iter().flat_map(|f| f.pts).map(|p| p[1]).fold(f32::MAX, f32::min);
    let high = |id: Id, m: &Motion| piece(id).placed(m).iter().flat_map(|f| f.pts).map(|p| p[1]).fold(f32::MIN, f32::max);
    assert!((low(Id::BackWall, &down) - FLY).abs() < 1e-3);
    assert!((low(Id::Ceiling, &down) - HIGH - FLY).abs() < 1e-3);
    assert!((high(Id::TallBlock, &down) - (3.3 - SINK)).abs() < 1e-3);
    assert!((high(Id::Booth, &Motion::default()) - (BOOTH_SIZE[2] + 0.3 - BOOTH_FROM)).abs() < 0.2);
    let body = piece(Id::Booth).placed(&down);
    assert!(body.iter().any(|f| f.n[1] > 0.99 && (f.pts[0][1] - BOOTH_SIZE[2]).abs() < 1e-4), "the booth's top at 1.06");
    // The teapot sinks with the block, and comes up behind the booth.
    let pot = |m: &Motion| {
        let faces = piece(Id::Teapot).placed(m);
        let n = (faces.len() * 4) as f32;
        mul(faces.iter().flat_map(|f| f.pts).fold([0.0; 3], add), 1.0 / n)
    };
    assert!(pot(&Motion::default())[1] > 1.65 && pot(&Motion { blocks: 0.5, ..Motion::default() })[1] < 0.2);
    assert!((pot(&down)[2] - TEAPOT_ON_BOOTH[2]).abs() < 0.2 && pot(&down)[1] > 0.0);
    // The seams open from 0.02 to 0.06 across.
    let wide = |m: &Motion| {
        let f = piece(Id::Seam0).placed(m)[0];
        let xs = f.pts.map(|p| p[0]);
        xs.iter().copied().fold(f32::MIN, f32::max) - xs.iter().copied().fold(f32::MAX, f32::min)
    };
    assert!((wide(&Motion::default()) - SEAM_SHUT).abs() < 1e-4 && (wide(&down) - SEAM_OPEN).abs() < 1e-4);
    // Halfway down, a side wall's top is 45 degrees out.
    let half = Motion { sides: 0.5, ..Motion::default() };
    let tip = piece(Id::GreenWall).placed(&half).iter().flat_map(|f| f.pts).fold([0.0f32; 3], |a, p| if p[1] > a[1] { p } else { a });
    assert!((tip[0] - HALF - (tip[1] - WALL * (std::f32::consts::FRAC_PI_4).sin())).abs() < 0.2, "{tip:?}");
}

#[test]
fn the_teapot_is_as_big_as_art_has_it_and_its_spout_toward_minus_x() {
    let faces = teapot(4, [206, 206, 203]);
    let pts: Vec<V> = faces.iter().flat_map(|f| f.pts).map(|p| sub(p, TEAPOT_ON_BLOCK)).collect();
    let (lo, hi) = pts.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| (std::array::from_fn(|k| lo[k].min(p[k])), std::array::from_fn(|k| hi[k].max(p[k]))));
    assert!((hi[1] - lo[1] - 0.38).abs() < 0.02, "{} tall", hi[1] - lo[1]);
    assert!((hi[0] - lo[0] - 0.77).abs() < 0.03, "{} long", hi[0] - lo[0]);
    assert!(-lo[0] > hi[0], "its spout toward -x: {lo:?} {hi:?}");
    assert!(lo[1].abs() < 1e-3, "it stands on the block");
}

/// A small bake, the same every time.
fn small() -> Stage {
    static SMALL: std::sync::OnceLock<Stage> = std::sync::OnceLock::new();
    SMALL.get_or_init(|| bake(Numbers::SMALL, 4, &Progress::default()).expect("not stopped")).clone()
}

#[test]
#[allow(clippy::needless_range_loop)]
fn the_layers_add_up() {
    let stage = small();
    let texels = stage.layers[0].len();
    assert_eq!(texels, firsts().1);
    // Each layer alone, at weight 1, is itself; all at once their sum; tinted, each color its own.
    let mut out = Vec::new();
    for l in 0..LAYERS {
        let mut w = [[0.0; 3]; LAYERS];
        w[l] = [1.0; 3];
        stage.blend(&w, &mut out);
        assert_eq!(out, stage.layers[l]);
    }
    let tint = [[1.0, 0.5, 0.25], [2.0, 2.0, 2.0], [0.0, 1.0, 0.0], [1.0, 1.0, 1.0], [0.3, 0.3, 0.3], [1.0, 0.0, 1.0]];
    stage.blend(&tint, &mut out);
    for t in 0..texels {
        for c in 0..3 {
            let sum: f32 = (0..LAYERS).map(|l| tint[l][c] * stage.layers[l][t][c]).sum();
            assert!((out[t][c] - sum).abs() <= 1e-5 * sum.abs().max(1.0));
        }
    }
    // The probes blend as the texels do, and between them as near as each is.
    let p = probe_at(10);
    let at = stage.probe(p, &tint);
    for a in 0..6 {
        for c in 0..3 {
            let sum: f32 = (0..LAYERS).map(|l| tint[l][c] * stage.probes[10][l][a][c]).sum();
            assert!((at[a][c] - sum).abs() <= 1e-5 * sum.abs().max(1.0));
        }
    }
    // The key's light, straight and bounced, lights the floor under it 1.0; it's white straight, and bounced it's colored by the
    // walls: a red wall's light is redder near it.
    let floor = tiles().iter().position(|t| t.id == Id::Floor).unwrap();
    let (firsts, _) = firsts();
    let under = firsts[floor] + 11 * 24 + 11;
    let key = |i: usize| (0..3).map(|c| stage.layers[0][i][c] + stage.layers[1][i][c]).sum::<f32>() / 3.0;
    assert!((key(under) - 1.0).abs() < 0.1, "{}", key(under));
    assert!(stage.layers[0].iter().all(|c| c[0] == c[1] && c[1] == c[2] && c[0] >= 0.0), "the key's straight light is white");
    let near_red = firsts[floor] + 12 * 24;
    assert!(stage.layers[1][near_red][0] > stage.layers[1][near_red][1], "{:?}", stage.layers[1][near_red]);
    // Every layer has light in it, and none is less than none.
    for (l, layer) in stage.layers.iter().enumerate() {
        assert!(layer.iter().flatten().all(|c| *c >= -1e-6 && c.is_finite()), "{}", LAYER_NAMES[l]);
        assert!(layer.iter().map(|c| c[1]).sum::<f32>() > 0.0, "{} is dark", LAYER_NAMES[l]);
    }
}

#[test]
fn a_bake_is_the_same_whatever_the_threads() {
    let one = bake(Numbers::SMALL, 1, &Progress::default()).expect("not stopped");
    assert!(one == small(), "one thread's bake isn't four's");
}

#[test]
fn a_bake_told_to_stop_stops() {
    let progress = Progress::default();
    progress.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(bake(Numbers::SMALL, 2, &progress).is_none());
}

#[test]
fn the_stage_file_comes_back_as_it_went_and_a_damaged_one_is_refused() {
    let stage = small();
    let file = stage.file();
    assert_eq!(Stage::read(&file).as_ref(), Some(&stage));
    assert!(Stage::read(&file[..file.len() - 1]).is_none(), "cut short");
    assert!(Stage::read(&[file.as_slice(), &[0]].concat()).is_none(), "too long");
    for at in [0, 9, 13, 17, 30, file.len() / 2, file.len() - 2] {
        let mut bad = file.clone();
        bad[at] ^= 0x20;
        assert!(Stage::read(&bad).is_none(), "a byte changed at {at}");
    }
    assert!(Stage::read(&[]).is_none());
}

#[test]
fn the_arena_glows_where_its_walls_are_and_its_file_is_the_rooms_form() {
    let arena = Arena::new();
    assert!(arena.faces() > 2000, "{} faces", arena.faces());
    // Straight ahead from the decks, toward the house: the crowd, lit a little. Behind him, the main LED wall's face.
    let toward = |to: V| arena.look(norm(sub(to, jacket::FROM)));
    let wall = toward([0.0, 5.2, 8.0]);
    assert!(wall.iter().sum::<f32>() > 0.3, "{wall:?}");
    let deck = toward([0.0, 0.0, 6.0]);
    assert!(deck.iter().all(|c| c.is_finite() && *c >= 0.0), "{deck:?}");
    let checks = crate::checkers();
    assert!(jacket::is_whole(&checks));
    assert!(!jacket::is_whole(&checks[..checks.len() - 1]));
    let mut bad = checks.clone();
    bad[100] ^= 1;
    assert!(!jacket::is_whole(&bad));
}

#[test]
#[ignore = "a bench: the bake and the arena at their real sizes, on the processor"]
fn bench_the_bake_and_the_arena() {
    let threads = crate::threads();
    let progress = Progress::default();
    let started = Instant::now();
    let stage = bake(Numbers::FULL, threads, &progress).expect("not stopped");
    let took = started.elapsed();
    let rays = progress.rays.load(std::sync::atomic::Ordering::Relaxed);
    println!("the stage's bake: {took:?} on {threads} threads, {rays} rays, {:.1} M a second", rays as f64 / took.as_secs_f64() / 1e6);
    let (firsts, _) = firsts();
    let tile = |id: Id| tiles().iter().position(|t| t.id == id).unwrap();
    let key = |i: usize| (0..3).map(|c| stage.layers[0][i][c] + stage.layers[1][i][c]).sum::<f32>() / 3.0;
    println!("the floor under the light {:.3}; the back wall's middle {:.3}", key(firsts[tile(Id::Floor)] + 11 * 24 + 11), key(firsts[tile(Id::BackWall)] + 11 * 24 + 11));
    let progress = Progress::default();
    let started = Instant::now();
    let file = jacket::trace(threads, &progress, &|_, _, _| {}).expect("not stopped");
    let took = started.elapsed();
    let rays = progress.rays.load(std::sync::atomic::Ordering::Relaxed);
    println!("the arena: {took:?}, {rays} rays, {:.1} M a second", rays as f64 / took.as_secs_f64() / 1e6);
    assert!(jacket::is_whole(&file));
    if let Ok(dir) = std::env::var("PMS_STAGE_PREVIEWS") {
        let (w, h, px) = stage.picture();
        write_png(&std::path::Path::new(&dir).join("stage-layers.png"), w, h, &px);
        let unfolded = crate::cube::unfolded(&file, crate::SIZE).expect("a whole cube map");
        write_png(&std::path::Path::new(&dir).join("arena-cube.png"), 4 * crate::SIZE, 3 * crate::SIZE, &unfolded);
    }
}

fn write_png(path: &std::path::Path, w: usize, h: usize, rgba: &[u8]) {
    let file = std::io::BufWriter::new(std::fs::File::create(path).expect("made"));
    let mut png = png::Encoder::new(file, w as u32, h as u32);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header().and_then(|mut w| w.write_image_data(rgba)).expect("written");
}
