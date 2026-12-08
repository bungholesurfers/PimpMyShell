//! The studio on the graphics card, for P&D's feed (crate::gpu3d draws it, as it draws PTV's 3D): the shaders' part that's the
//! studio's own (gpu.hlsl: the room, and the set's and the people's textures, ported from stage.rs and interview.rs), the numbers
//! it's written from (stage.rs's `gpu_header`), which texture is which, and the words on the textures that are said in the
//! language that's on.

use crate::gpu3d::{EXTRA, Program};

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
    fn every_texture() -> Vec<crate::iss::solid::Tex> {
        let mut faces: Vec<crate::iss::solid::Face> = stage::STAGE.clone();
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
        let mut out: Vec<crate::iss::solid::Tex> = Vec::new();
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
        let Ok(gpu) = crate::straight::warp() else { return };
        let first = crate::gpu3d::Gpu3d::on(program(), gpu.clone(), Some(kept.clone()));
        assert!(first.is_ready(), "compiled, and ready to draw");
        let files: Vec<_> = std::fs::read_dir(&kept).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        assert!(files.len() == 1 && files[0].starts_with("studio-") && files[0].ends_with(".bin"), "{files:?}");
        let again = crate::gpu3d::Gpu3d::on(program(), gpu, Some(kept.clone()));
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
        let Ok(warp) = crate::straight::warp() else { return };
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

    #[test]
    fn a_frame_the_graphics_card_fails_is_drawn_by_solid_and_it_waits_a_while() {
        let Ok(warp) = crate::straight::warp() else { return };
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
