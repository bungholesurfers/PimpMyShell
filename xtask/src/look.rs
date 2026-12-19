//! `cargo xtask look`: PTV's park and city from where it's asked, drawn as the pop-out's card would draw them, by night and by day,
//! and drawn again whenever a file in `assets/skate` changes. What's set by hand there is read afresh by the test that draws them
//! (pms's `skate/data.rs`, pms-skate's `park::plan`), so a change to it shows in seconds without building anything; a change to code
//! wants this run again. The light's kept and the shaders too, each until what it's made from changes: a change to the park (its
//! level, its floodlights) has the light baked again, and to the city's look, the shaders compiled again.

use crate::{JSON, Result, cargo, root, run};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// Where it looks from unless it's told: the park and the city over its rim, the city through a long lens, among its towers, and
/// from high over it all. Each `name=eye x,y,z,looking at x,y,z,field of view`.
const VIEWS: &str = "park=0,3,30,0,150,-3000,62;tele=0,3,30,300,250,-3000,22;close=150,60,-900,250,150,-1700,30;fly=600,900,1500,0,0,-3000,50";

pub const USAGE: &str = "\
  look [--views V] [--when W] [--out DIR] [--rough] [--once]
                       PTV's park and city drawn as the pop-out's card draws them (the graphics card's light and
                       picture), into DIR (default target/look) as view-NAME-WHEN.png; then again each time a file in
                       assets/skate is saved, without building anything, until Ctrl+C (--once: just the once). V is
                       NAME=EX,EY,EZ,LX,LY,LZ,FOV[;...] (an eye, what it looks at, the field of view; metres, the city to
                       minus z); W night, day or both (default night,day). The light's kept in DIR/light and baked again
                       for a change to the park; --rough bakes it in an eighth of the rounds, for where things are
";

/// `cargo xtask look`.
pub fn task(args: &[&str]) -> Result {
    let option = |name: &str| args.iter().position(|a| *a == name).and_then(|i| args.get(i + 1)).copied();
    let views = option("--views").unwrap_or(VIEWS);
    let when = option("--when").unwrap_or("night,day");
    let rough = args.contains(&"--rough");
    let out = option("--out").map_or_else(|| root().join("target").join("look"), PathBuf::from);
    for kept in ["light", "shaders"] {
        std::fs::create_dir_all(out.join(kept)).map_err(|e| format!("{}: {e}", out.display()))?;
    }
    run(cargo().args(["test", "--release", "-p", "pms", "--lib", "--no-run", JSON]))?;
    let (exe, dir) = crate::sweep::tests().into_iter().find(|(exe, _)| exe.file_name().is_some_and(|n| n.to_string_lossy().starts_with("pms-"))).ok_or("cargo built no test program of pms's")?;
    let assets = root().join("assets").join("skate");
    loop {
        draw(&exe, &dir, views, when, &out, rough)?;
        if args.contains(&"--once") {
            return Ok(());
        }
        println!("watching {} (Ctrl+C to stop)", assets.display());
        let seen = latest(&assets);
        while latest(&assets) == seen {
            std::thread::sleep(Duration::from_millis(250));
        }
    }
}

/// The views drawn once, by the test that draws them (pms's `skate::tests::views`).
fn draw(exe: &Path, dir: &Path, views: &str, when: &str, out: &Path, rough: bool) -> Result {
    let began = Instant::now();
    let mut test = std::process::Command::new(exe);
    if rough {
        test.env("PMS_GI_ROUNDS", "12");
    }
    let status = test
        .current_dir(dir)
        .args(["iss::skate::tests::views", "--exact", "--ignored", "--nocapture", "--quiet"])
        .env("PMS_SKATE_VIEWS", views)
        .env("PMS_SKATE_WHEN", when)
        .env("PMS_SKATE_OUT", out)
        .env("PMS_GI_KEEP", out.join("light"))
        .env("PMS_SKATE_LEVEL", root().join("assets").join("skate").join("level.toml"))
        .env("PMS_SHADERS", out.join("shaders"))
        .env("PMS_GI_CARD", "1")
        .env("PMS_SKATE_CARD", "1")
        .status()
        .map_err(|e| format!("{}: {e}", exe.display()))?;
    if !status.success() {
        // A file that can't be read says why above; it's looked at again when it's saved.
        println!("not drawn: {status}");
        return Ok(());
    }
    println!("drawn into {} in {:.1} s", out.display(), began.elapsed().as_secs_f64());
    Ok(())
}

/// When the last file in `folder` was saved.
fn latest(folder: &Path) -> Option<SystemTime> {
    std::fs::read_dir(folder).ok()?.filter_map(|e| e.ok()?.metadata().ok()?.modified().ok()).max()
}
