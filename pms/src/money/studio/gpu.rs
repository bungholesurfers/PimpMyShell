//! The studio on the graphics card, for P&D's feed (pms_draw::gpu3d draws it, as it draws PTV's 3D): the shaders' part that's the
//! studio's own (gpu.hlsl: the room, and the set's and the people's textures, ported from stage.rs and interview.rs), the numbers
//! it's written from (stage.rs's `gpu_header`), which texture is which, and the words on the textures that are said in the
//! language that's on.

use pms_draw::gpu3d::{EXTRA, Program};

/// What the graphics card draws the studio and the interview's people with.
pub(super) fn program() -> Program {
    let mut textures = super::stage::gpu_textures();
    textures.extend(super::super::interview::gpu_textures());
    Program { name: "studio", who: "the feed's studio", hlsl: super::stage::gpu_header(super::AMBIENT) + include_str!("gpu.hlsl"), textures }
}

/// The shader's own numbers for a picture: the ring's ON AIR, as many letters and each of them (gpu.hlsl's `glyph`). None if
/// there are more than it has room for, which solid draws.
pub(super) fn words() -> Option<[[u32; 4]; EXTRA]> {
    let said: Vec<char> = crate::lang::money::ON_AIR.t().chars().collect();
    if said.len() > (EXTRA - 1) * 4 {
        return None;
    }
    let mut out = [[0u32; 4]; EXTRA];
    out[0][0] = said.len() as u32;
    for (i, c) in said.iter().enumerate() {
        out[1 + i / 4][i % 4] = packed(crate::tv::glyph(*c));
    }
    Some(out)
}

/// One of the TVs' letters as the shader has it: its five rows of three dots, each row's bits after the one above's.
pub(super) fn packed(glyph: [u8; 5]) -> u32 {
    glyph.iter().enumerate().fold(0, |all, (row, dots)| all | u32::from(*dots & 7) << (3 * row))
}

#[cfg(test)]
mod tests {
    use super::super::{Arms, Body, Lens, Mouth, Pose, Prop, ROUND, Scene, Studio, View, body, face, max, stage};
    use super::*;
    use crate::money::draw::Img;

    /// Every texture the studio and the interview's people are drawn with: on its set, its cast in every pose and with everything
    /// it holds, the button lit and not, the bear whole and flying, the wok with and without its flames; and the people.
    fn every_texture() -> Vec<pms_draw::solid::Tex> {
        let mut faces: Vec<pms_draw::solid::Face> = stage::STAGE.clone();
        for arms in [Arms::Up, Arms::PointYou, Arms::PointLeft, Arms::Smack, Arms::WindUp, Arms::Wide, Arms::Cross, Arms::Chop, Arms::Ear, Arms::Shrug] {
            for prop in [Prop::None, Prop::Bull, Prop::Cleaver] {
                faces.extend(max::figure(&body(&Pose { prop, ..Pose::of(arms, Mouth::Yell) }), 1));
            }
        }
        for lit in [false, true] {
            faces.extend(stage::button(lit));
        }
        for chop in [-1, 0, 5, 13] {
            faces.extend(stage::bear(chop));
        }
        faces.extend(stage::wok(0));
        faces.extend(stage::wok(3));
        faces.extend(crate::money::interview::people());
        let mut out: Vec<pms_draw::solid::Tex> = Vec::new();
        for t in faces.iter().filter_map(|f| f.mat.tex) {
            if !out.iter().any(|o| std::ptr::fn_addr_eq(*o, t)) {
                out.push(t);
            }
        }
        out
    }

    #[test]
    fn every_texture_the_studio_draws_with_has_its_twin_on_the_graphics_card() {
        let program = program();
        let all = every_texture();
        assert!(all.len() >= 8, "{} textures", all.len());
        for t in &all {
            assert!(program.textures.iter().any(|(known, _)| std::ptr::fn_addr_eq(*known, *t)), "a texture the shader hasn't: give gpu.hlsl's `texel` a twin of it, and the registry its number");
        }
        let mut numbers: Vec<u32> = program.textures.iter().map(|(_, n)| *n).collect();
        numbers.sort_unstable();
        numbers.dedup();
        assert_eq!(numbers.len(), program.textures.len(), "each its own number");
        assert!(words().is_some(), "ON AIR fits");
        assert_eq!(packed([7, 5, 7, 5, 5]), 7 | 5 << 3 | 7 << 6 | 5 << 9 | 5 << 12);
    }

    /// The shaders compile, are kept, and are taken from where they're kept the second time.
    #[test]
    fn the_shaders_compile_and_are_kept() {
        let kept = std::env::temp_dir().join(format!("pms-gpu3d-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&kept);
        let Ok(gpu) = pms_draw::straight::warp() else { return };
        let first = pms_draw::gpu3d::Gpu3d::on(program(), gpu.clone(), Some(kept.clone()));
        assert!(first.is_ready(), "compiled, and ready to draw");
        let files: Vec<_> = std::fs::read_dir(&kept).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        assert!(files.len() == 1 && files[0].starts_with("studio-") && files[0].ends_with(".bin"), "{files:?}");
        let again = pms_draw::gpu3d::Gpu3d::on(program(), gpu, Some(kept.clone()));
        assert!(again.is_ready());
        let _ = std::fs::remove_dir_all(&kept);
    }

    /// The same shot drawn by solid and by the graphics card (WARP, made for the test, so it runs where there's none): how many of
    /// the picture's pixels differ by more than `much` in any channel, and the mean difference of all.
    fn compare(a: &Img, b: &Img, much: i32) -> (f64, f64) {
        let (mut over, mut sum) = (0usize, 0i64);
        for (x, y) in a.px.chunks(4).zip(b.px.chunks(4)) {
            let d = (0..3).map(|i| (i32::from(x[i]) - i32::from(y[i])).abs()).max().unwrap_or(0);
            over += usize::from(d > much);
            sum += i64::from(d);
        }
        let n = (a.px.len() / 4).max(1) as f64;
        (over as f64 / n, sum as f64 / n)
    }

    fn both(scene: &Scene, lens: &Lens, w: usize, h: usize, gpu: &mut Studio) -> (Img, Img) {
        let (mut cpu, mut on) = (Img::new(w, h), Img::new(w, h));
        Studio::default().film(scene, lens, &mut cpu, h as i32);
        gpu.film(scene, lens, &mut on, h as i32);
        (cpu, on)
    }

    #[test]
    fn the_graphics_card_draws_the_studio_as_solid_does() {
        let Ok(warp) = pms_draw::straight::warp() else { return };
        let mut gpu = Studio::on(warp);
        assert!(gpu.gpu.as_ref().is_some_and(|g| g.is_ready()), "the shaders compiled");
        let b: Body = body(&Pose::of(Arms::Wide, Mouth::Talk));
        let lenses = [View::Front, View::Overhead, View::Profile, View::Behind, View::Floor].into_iter().chain(ROUND).map(|v| Lens::of(v).aim(face(&b, v), 0.5));
        let extra = [Lens { fish: 0.3, ..Lens::of(View::Front) }, Lens::of(View::Front).rolled(0.2).zoom(1.8), Lens::of(View::Grid).dolly(0.4)];
        let scenes = [Scene::of(b), Scene { lit: true, bear: Some(4), wok: Some(3), ..Scene::of(body(&Pose { prop: Prop::Cleaver, ..Pose::of(Arms::Chop, Mouth::Yell) })) }];
        let (w, h) = (320, 216);
        for (i, lens) in lenses.chain(extra).enumerate() {
            let scene = &scenes[i % 2];
            let (cpu, on) = both(scene, &lens, w, h, &mut gpu);
            let (over, mean) = compare(&cpu, &on, 60);
            println!("camera {i}: {:.3}% of its pixels off by more than 60, {mean:.3} on average", over * 100.0);
            assert!(over < 0.005 && mean < 1.0, "camera {i}: {:.2}% of its pixels are off by more than 60, {mean:.2} on average", over * 100.0);
        }
        // solid's kept set and picture go while the graphics card draws.
        assert!(gpu.bare.is_none() && gpu.work.is_none());
    }

    /// What the musical's faces take besides (solid's `Takes`), its bodies' light and its beams in the haze, on the graphics card
    /// as solid has them: a floor lit by a lightmap sheet and by spots where it stands, an LED wall's dots and a picture beside it,
    /// smooth balls lit as a whole by the spots where they are, outlined, and three beams through the haze.
    #[test]
    fn the_graphics_card_draws_what_the_musical_takes_as_solid_does() {
        use pms_draw::gpu3d::Step;
        use pms_draw::solid::{Beams, Cam, Ctx, Effect, Face, Frame, Lamps, Mesh, Sheet, Sheets, Spot, V3, color, cross, norm, sub};
        let Ok(warp) = pms_draw::straight::warp() else { return };
        let mut gpu = Studio::on(warp);
        let quad = |pts: [V3; 4], mat, id| {
            let n = norm(cross(sub(pts[3], pts[0]), sub(pts[1], pts[0])));
            Face { pts, n, mat, obj: pts, id }
        };
        // The sheets: a picture, an LED wall's 20 by 10, and a light that runs from dark to bright across the floor's tile.
        let pic = Sheet::of_colors(7, 64, 64, (0..64 * 64).map(|i| [(i % 64 * 4) as u8, (i / 64 * 4) as u8, 120]));
        let leds = Sheet::of_colors(8, 20, 10, (0..200).map(|i| [((i * 37) % 255) as u8, ((i * 91) % 255) as u8, ((i * 53) % 255) as u8]));
        let light: Vec<[f32; 3]> = (0..32 * 16).map(|i| [0.2 + (i % 32) as f32 / 24.0, 0.3 + (i / 32) as f32 / 12.0, 0.5]).collect();
        let lit = Sheet::of_light(9, 32, 16, &light);
        let sheets: Sheets<'_> = [Some(&pic), Some(&leds), Some(&lit)];
        let mut set: Mesh = vec![
            quad([[-3.0, 0.0, 0.0], [3.0, 0.0, 0.0], [3.0, 0.0, 6.0], [-3.0, 0.0, 6.0]], color([200, 200, 200]).mapped([0, 0, 32, 16]), 1),
            quad([[-2.5, 0.2, 5.0], [0.5, 0.2, 5.0], [0.5, 2.0, 5.0], [-2.5, 2.0, 5.0]], color([0, 0, 0]).unlit().shows(1, [0, 0, 20, 10], true), 2),
            quad([[1.0, 0.5, 4.5], [2.5, 0.5, 4.5], [2.5, 2.0, 4.5], [1.0, 2.0, 4.5]], color([0, 0, 0]).shows(0, [0, 0, 64, 64], false), 3),
        ];
        // The two upright sheets face the camera.
        for f in &mut set[1..] {
            f.n = [0.0, 0.0, -1.0];
        }
        // A ball of quads, smooth, its normals bent across each.
        let ball = |c: V3, r: f32, rgb, id| -> Mesh {
            let (around, bands) = (10, 6);
            let at = |i: usize, j: usize| {
                let (a, b) = (std::f32::consts::PI * i as f32 / bands as f32 - std::f32::consts::FRAC_PI_2, std::f32::consts::TAU * j as f32 / around as f32);
                [c[0] + r * a.cos() * b.sin(), c[1] + r * a.sin(), c[2] - r * a.cos() * b.cos()]
            };
            let k = |n: usize| 2.0 * (std::f32::consts::PI / n as f32).tan();
            let mut out = Vec::new();
            for i in 1..bands - 1 {
                for j in 0..around {
                    let pts = [at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)];
                    let mid = [0, 1, 2].map(|a| pts.iter().map(|p| p[a]).sum::<f32>() / 4.0);
                    let n = norm(sub(mid, c));
                    out.push(Face { pts, n, mat: color(rgb).bent([k(around), k(2 * bands)]), obj: pts, id });
                }
            }
            out
        };
        let spots = [
            Spot { at: [-2.0, 4.0, 1.0], way: norm([0.6, -1.0, 0.8]), rgb: [1.4, 0.4, 0.3], reach: 12.0, edge: 0.85, full: 0.95, fall: 0.02 },
            Spot { at: [2.0, 4.0, 1.0], way: norm([-0.5, -1.0, 1.0]), rgb: [0.3, 0.5, 1.6], reach: 12.0, edge: 0.88, full: 0.96, fall: 0.02 },
            Spot { at: [0.0, 5.0, 6.0], way: norm([0.0, -1.0, -1.2]), rgb: [1.0, 1.0, 0.8], reach: 14.0, edge: 0.9, full: 0.97, fall: 0.01 },
        ];
        let mut lamps = Lamps::default();
        for s in spots {
            lamps.add(s);
        }
        let navy = [[0.03, 0.035, 0.06]; 6];
        let body = |at: V3| {
            let mut cube = navy;
            lamps.onto(at, &mut cube);
            Ctx { probe: Some(cube), ..Ctx::default() }
        };
        let balls = [([-1.0, 0.8, 2.5], [134, 126, 122]), ([1.2, 0.6, 3.0], [226, 160, 164])];
        let bodies: Vec<(Mesh, Ctx)> = balls.iter().enumerate().map(|(i, (c, rgb))| (ball(*c, 0.5, *rgb, 10 + i as u16), body(*c))).collect();
        for (k, (w, h)) in [(320usize, 240usize), (128, 96)].into_iter().enumerate() {
            let cam = Cam::new([0.3, 2.2, -3.5], [0.0, 0.8, 3.0], 45.0, w * 2, h * 2);
            let set_ctx = Ctx { eye: cam.basis().0, probe: Some(navy), lamps: Some(lamps), ..Ctx::default() };
            let mut draws: Vec<(&[Face], Ctx)> = vec![(&set, set_ctx)];
            draws.extend(bodies.iter().map(|(m, c)| (m.as_slice(), Ctx { eye: cam.basis().0, ..*c })));
            let beams = Beams::through(&cam, &spots, 0.045);
            let back = |img: &mut Img| img.rect(0, 0, w as i32, h as i32, [8, 8, 12]);
            let (mut cpu, mut on) = (Img::new(w, h), Img::new(w, h));
            back(&mut cpu);
            back(&mut on);
            let mut steps: Vec<Step<'_>> = draws.iter().map(|(faces, ctx)| Step::Faces { faces, cam: &cam, ambient: 0.5, ctx: Box::new(*ctx), kept: false }).collect();
            steps.push(Step::Outline { t: 2, col: [0, 0, 0] });
            steps.push(Step::Effect(Effect::Beams(beams)));
            assert!(gpu.staged(&mut on, 0, h, steps, &sheets), "the graphics card drew it");
            let back: Vec<_> = (0..w * h * 4).map(|i| cpu.get(((i % (w * 2)) / 2) as i32, ((i / (w * 2)) / 2) as i32)).collect();
            let mut fr = Frame::of(w * 2, h * 2, back, vec![f32::MAX; w * h * 4], vec![0; w * h * 4]);
            for (faces, ctx) in &draws {
                fr.draw_with(faces, &cam, 0.5, ctx, &sheets);
            }
            fr.outline(1.0);
            fr.effect(Effect::Beams(beams));
            for (i, c) in fr.halved(w, h).into_iter().enumerate() {
                cpu.set((i % w) as i32, (i / w) as i32, c);
            }
            let (over, mean) = compare(&cpu, &on, 60);
            println!("picture {k}: {:.3}% of its pixels off by more than 60, {mean:.3} on average", over * 100.0);
            assert!(over < 0.005 && mean < 1.5, "picture {k}: {:.2}% of its pixels are off by more than 60, {mean:.2} on average", over * 100.0);
            // And it's not all dark: the spots, the LEDs and the beams are there.
            let bright = cpu.px.chunks(4).filter(|p| p[0].max(p[1]).max(p[2]) > 100).count();
            assert!(bright * 10 > w * h, "{bright} bright pixels");
        }
    }

    /// His jacket told to reflect the arena reflects the room while there's no arena, on the graphics card as on the processor,
    /// whatever maps another picture left on the same device (Earth's four, where the arena's would be).
    #[test]
    fn the_jacket_in_the_arena_reflects_nothing_another_picture_left() {
        use pms_draw::gpu3d::{Back, Drawn, Gpu3d, Job, Out, ROOM_FAR, Step};
        use pms_draw::solid::{Cam, Ctx, Frame, add};
        use crate::money::interview::{JETSUNG, in_the_arena, person, walk};
        let Ok(warp) = pms_draw::straight::warp() else { return };
        // A picture with Earth's maps, drawn first on the same device.
        let mut earth = Gpu3d::on(program(), warp.clone(), None).with_maps(crate::iss::earth::maps());
        let (ew, eh) = (32usize, 24usize);
        let (under, mut px) = (vec![0u8; ew * eh * 4], vec![0u8; ew * eh * 4]);
        let job = Job { rw: ew * 2, rh: eh * 2, w: ew, h: eh, back: Back::Picture(&under), steps: Vec::new(), bend: 0.0, words: [[0; 4]; 9], far: ROOM_FAR, maps: true };
        assert!(earth.job(&job, Out::Bgra(&mut px)) == Drawn::Fresh, "Earth's maps were bound");
        let mut gpu = Studio::on(warp);
        let mut him = person(&JETSUNG, &walk(0.3, 1.0, 0.0), 1, 1.0, true);
        in_the_arena(&mut him);
        let (lo, hi) = him.iter().flat_map(|f| f.pts).fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
        let mid = [0, 1, 2].map(|i| (lo[i] + hi[i]) / 2.0);
        let (w, h) = (192usize, 256usize);
        let cam = Cam::new(add(mid, [0.6, 0.2, -2.6]), mid, 45.0, w * 2, h * 2);
        let ctx = Ctx { eye: cam.basis().0, ..Ctx::default() };
        let (mut cpu, mut on) = (Img::new(w, h), Img::new(w, h));
        for img in [&mut cpu, &mut on] {
            img.rect(0, 0, w as i32, h as i32, [8, 8, 12]);
        }
        let steps = vec![Step::Faces { faces: &him, cam: &cam, ambient: 0.6, ctx: Box::new(ctx), kept: false }, Step::Outline { t: 2, col: [0, 0, 0] }];
        assert!(gpu.staged(&mut on, 0, h, steps, &[None; 3]), "the graphics card drew him");
        let mut fr = Frame::of(w * 2, h * 2, vec![[8, 8, 12]; w * h * 4], vec![f32::MAX; w * h * 4], vec![0; w * h * 4]);
        fr.draw(&him, &cam, 0.6, &ctx);
        fr.outline(1.0);
        for (i, c) in fr.halved(w, h).into_iter().enumerate() {
            cpu.set((i % w) as i32, (i / w) as i32, c);
        }
        let (over, mean) = compare(&cpu, &on, 40);
        println!("the jacket in the arena: {:.3}% of its pixels off by more than 40, {mean:.3} on average", over * 100.0);
        assert!(over < 0.005 && mean < 1.0, "{:.2}% of its pixels are off by more than 40, {mean:.2} on average", over * 100.0);
    }

    /// The arena's cube map is taken as the room's is: a DDS of six faces of BC1 blocks, every size; anything else isn't one.
    #[test]
    fn the_arenas_map_is_a_cube_of_bc1_blocks() {
        let (size, levels) = (8u32, 4u32);
        let face: usize = (0..levels).map(|l| ((size >> l).max(1).div_ceil(4) as usize).pow(2) * 8).sum();
        let mut file = vec![0u8; 148 + 6 * face];
        for (at, v) in [(0, 0x2053_4444u32), (12, size), (16, size), (28, levels), (84, u32::from_le_bytes(*b"DX10")), (128, 71)] {
            file[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        let file: &'static [u8] = Box::leak(file.into_boxed_slice());
        let map = super::super::cube_map(file).expect("a cube map");
        assert_eq!((map.size, map.levels, map.bytes.len()), (8, 4, 6 * face));
        assert!(super::super::cube_map(&file[..file.len() - 1]).is_none(), "short");
    }

    #[test]
    fn a_frame_the_graphics_card_fails_is_drawn_by_solid_and_it_waits_a_while() {
        let Ok(warp) = pms_draw::straight::warp() else { return };
        let mut gpu = Studio::on(warp);
        let (scene, lens) = (Scene::of(body(&Pose::of(Arms::Up, Mouth::Yell))), Lens::of(View::Front));
        if let Some(g) = gpu.gpu.as_mut() {
            g.fail_next();
        }
        let (cpu, on) = both(&scene, &lens, 160, 108, &mut gpu);
        assert!(cpu.px == on.px, "that frame's solid's, to the pixel");
        assert!(gpu.gpu.as_ref().is_some_and(|g| g.backing_off() && !g.is_ready()), "and solid's for a while");
        let lens = lens.dolly(0.9);
        let (cpu, on) = both(&scene, &lens, 160, 108, &mut gpu);
        assert!(cpu.px == on.px, "the next too");
    }
}
