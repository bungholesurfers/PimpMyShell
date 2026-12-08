//! `cargo xtask room`: the room Jetsung Wang's jacket reflects (pms-livinginabox), traced here as a user's PC traces it, for looking at:
//! Lena fetched as the daemon fetches her (pinned, into target/room-src, never kept in the repository), and the map and a
//! picture of its faces and its photograph written beside her there. What users see is traced on their own PCs (pms/src/novideo.rs).

use crate::rock::{Pinned, fetch, sha256};
use crate::{Result, root, step};
use pms_livinginabox::cube::code;
use std::sync::atomic::Ordering;

const LENNA: Pinned = Pinned { name: pms_livinginabox::LENA_NAME, url: pms_livinginabox::LENA_URL, bytes: pms_livinginabox::LENA_BYTES, sha256: pms_livinginabox::LENA_SHA256 };

pub fn task() -> Result {
    step("The room Jetsung's jacket reflects, traced here (target/room-src)");
    let dir = root().join("target").join("room-src");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join(LENNA.name);
    if sha256(&path).ok() != Some((LENNA.bytes, LENNA.sha256.to_string())) {
        fetch(&LENNA, &path)?;
    }
    let tiff = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let lena = pms_livinginabox::lena(&tiff)?;
    let progress = pms_livinginabox::Progress::default();
    let started = std::time::Instant::now();
    let pms_livinginabox::Traced { levels, room: file, photo, lena } = pms_livinginabox::render(lena, pms_livinginabox::Effort::quiet(), &progress, &|_, _, _| {});
    let took = started.elapsed().as_secs_f64();
    let rays = progress.rays.load(Ordering::Relaxed);
    println!("traced in {took:.1} s on {} threads: {:.1} M rays, {:.1} M a second", pms_livinginabox::threads(), rays as f64 / 1e6, rays as f64 / took / 1e6);
    let mut sorted: Vec<f32> = levels[0].clone();
    sorted.sort_by(f32::total_cmp);
    let at = |part: f64| sorted[((sorted.len() - 1) as f64 * part) as usize];
    println!("its light, as kept: a quarter under {:.3}, half under {:.3}, three quarters under {:.3}, 99% under {:.3}", at(0.25), at(0.5), at(0.75), at(0.99));
    let out = dir.join("room.dds");
    std::fs::write(&out, &file).map_err(|e| format!("{}: {e}", out.display()))?;
    println!("{}: {} bytes, SHA-256 {}", out.display(), file.len(), sha256(&out)?.1);
    preview(&levels[0], &dir.join("room.png"))?;
    let mut sorted: Vec<u8> = photo.clone();
    sorted.sort_unstable();
    let at = |part: f64| sorted[((sorted.len() - 1) as f64 * part) as usize];
    println!("the photograph, as sRGB: a quarter under {}, half under {}, three quarters under {}, 99% under {}", at(0.25), at(0.5), at(0.75), at(0.99));
    // And as the daemon keeps them (novideo.rs), for P&D's tests to show (interview.rs's `jacket_previews`).
    for (name, bytes) in [("photo.rgb", &photo), ("lena.rgb", &lena)] {
        std::fs::write(dir.join(name), bytes).map_err(|e| format!("{name}: {e}"))?;
    }
    png_file(&photo, pms_livinginabox::PHOTO_W, pms_livinginabox::PHOTO_H, &dir.join("photo.png"))
}

/// Three bytes a pixel, `w` by `h`, as a PNG.
fn png_file(rgb: &[u8], w: usize, h: usize, path: &std::path::Path) -> Result {
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut png = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    png.set_color(png::ColorType::Rgb);
    png.set_depth(png::BitDepth::Eight);
    png.write_header().and_then(|mut wr| wr.write_image_data(rgb)).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("{}: to look at", path.display());
    Ok(())
}

/// The biggest size's six faces, for looking at: three across (+x, -x, +y), three under them (-y, +z, -z), as Direct3D numbers
/// them.
fn preview(px: &[f32], path: &std::path::Path) -> Result {
    let size = pms_livinginabox::SIZE_ACROSS;
    let (w, h) = (size * 3, size * 2);
    let mut rgb = vec![0u8; w * h * 3];
    for face in 0..6 {
        let (fx, fy) = (face % 3 * size, face / 3 * size);
        for y in 0..size {
            for x in 0..size {
                for c in 0..3 {
                    rgb[((fy + y) * w + fx + x) * 3 + c] = code(px[((face * size + y) * size + x) * 3 + c]).round() as u8;
                }
            }
        }
    }
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut png = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    png.set_color(png::ColorType::Rgb);
    png.set_depth(png::BitDepth::Eight);
    png.write_header().and_then(|mut wr| wr.write_image_data(&rgb)).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("{}: to look at", path.display());
    Ok(())
}
