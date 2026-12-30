use super::*;
use crate::feed::motion::Stage;
use pms_ears::hear::Ear;

const RATE: f64 = 48_000.0;

fn noise(seed: &mut u32) -> f64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    f64::from(*seed) / f64::from(u32::MAX) * 2.0 - 1.0
}

/// A song nobody wrote: a drum machine, a bass line and a few chords, `seconds` of it, louder as it goes on.
fn a_song(bpm: f64, seconds: f64) -> Vec<f32> {
    use std::f64::consts::TAU;
    let every = 60.0 / bpm;
    let mut seed = 7;
    let bass = [55.0, 55.0, 65.4, 73.4, 55.0, 82.4, 73.4, 65.4];
    let chords = [[220.0, 261.6, 329.6], [174.6, 220.0, 261.6], [196.0, 246.9, 293.7], [164.8, 196.0, 246.9]];
    (0..(seconds * RATE) as usize)
        .map(|i| {
            let t = i as f64 / RATE;
            let (n, into) = ((t / every) as usize, t % every);
            let hiss = noise(&mut seed);
            let kick = (TAU * (48.0 * into + 6.0 * (1.0 - (-into * 30.0).exp()))).sin() * (-into * 12.0).exp();
            let snare = if n % 2 == 1 { hiss * (-into * 18.0).exp() } else { 0.0 };
            let half = (t % (every / 2.0), (t / (every / 2.0)) as usize);
            let hat = hiss * (-half.0 * 70.0).exp();
            let note = (TAU * bass[half.1 % 8] * t).sin() * (-half.0 * 5.0).exp();
            let chord: f64 = chords[n / 4 % 4].iter().map(|f| (TAU * f * t).sin() + 0.4 * (TAU * f * 4.0 * t).sin()).sum::<f64>() * (0.5 + 0.5 * (t * 0.9).sin());
            let up = 0.5 + 0.5 * (t / seconds);
            ((kick * 0.7 + snare * 0.35 + hat * 0.12 + note * 0.3 + chord * 0.06) * up * 0.6) as f32
        })
        .collect()
}

fn a_named(title: &str, artist: &str, long: i64) -> Song {
    Song { title: title.into(), artist: artist.into(), album: "Songs in the Key of pH".into(), player: "Some Player".into(), playing: true, began: 0, long: long * 1000 }
}

/// Songs nobody's written, by people there aren't.
const TITLES: [&str; 16] = ["Warm Side Of The Pillow", "Nobody Told The Bass Player", "I Left The Oven On", "Moth To A Microwave", "The Last Good Spoon", "Please Hold", "Good Morning, Carpet", "Elevator To The Basement", "Two Left Hands", "Ninety Nine Percent", "Half Of Everything", "Wet Cement Waltz", "Goodbye, Extended Warranty", "Low Battery Lullaby", "Somebody's In My Parking Spot", "Slow Leak"];
const ARTISTS: [&str; 9] = ["The Alkalines", "Barnaby Quill", "Marge & The Invoices", "Night Shift Choir", "Cousin Terry", "The Second Opinions", "Lorna Dent", "Ohm's Lawyers", "Deep Fryer"];

/// A picture four times as big, or as it is, as raw RGB.
fn rgb(px: &[u8], w: usize, times: usize) -> Vec<u8> {
    let h = px.len() / 4 / w;
    (0..h * times).flat_map(|y| (0..w * times).map(move |x| (x, y))).flat_map(|(x, y)| px[(y / times * w + x / times) * 4..][..3].iter().rev().copied().collect::<Vec<_>>()).collect()
}

/// A whole song on the channel, or some of it, onto `PMS_PH1_OUT`: `song.rgb`, the pop-out's 640 by 480 raw RGB, and `song-set.rgb`, a set's 64 by
/// 48 four times as big, `PMS_PH1_FPS` a second (30), from `PMS_PH1_FROM` seconds into it (0) for `PMS_PH1_SECS` (20). Which song it is:
/// `PMS_PH1_TITLE`, `PMS_PH1_ARTIST`, `PMS_PH1_LONG` (200 s), and how many times it's been on before, `PMS_PH1_TIMES`; or, for one of a house's,
/// `PMS_PH1_HOUSE` (0 to 13; `PMS_PH1_NTH` to look for it further on). `PMS_PH1_SCENE`, the place that's its own (`Mud`). `PMS_PH1_BPM`; `PMS_PH1_CPU` for no graphics card; `PMS_PH1_DRY` to
/// write nothing, for what it costs; `PMS_PH1_SHIRTS` for the crowd in what the shop sells them, and `PMS_PH1_TALL`
/// for somebody tall in front of it. The sound's analysed and never played.
#[test]
#[ignore = "writes films to PMS_PH1_OUT"]
fn films() {
    use std::io::Write;
    let var = |n: &str| std::env::var(format!("PMS_PH1_{n}")).ok();
    let num = |n: &str, or: f64| var(n).and_then(|s| s.parse().ok()).unwrap_or(or);
    let Some(out) = var("OUT").map(std::path::PathBuf::from) else { return };
    let (from, secs, fps, long) = (num("FROM", 0.0), num("SECS", 20.0), num("FPS", 30.0), num("LONG", 200.0));
    let dry = var("DRY").is_some();
    let artist = var("ARTIST").unwrap_or_else(|| "The Alkalines".into());
    let house = var("HOUSE").and_then(|s| s.parse::<usize>().ok());
    let of = |title: String| a_named(&title, &artist, long as i64);
    let song = match (var("TITLE"), house) {
        (Some(title), None) => of(title),
        (None, None) => of("Down To The Coal Again".into()),
        (title, Some(h)) => (0..TITLES.len() * ARTISTS.len()).map(|i| {
            let (name, whose) = (TITLES[i % TITLES.len()], ARTISTS[(i / TITLES.len() + i) % ARTISTS.len()]);
            title.as_ref().map_or_else(|| a_named(name, var("ARTIST").as_deref().unwrap_or(whose), long as i64), |t| of(format!("{i} {t}")))
        }).skip(num("NTH", 0.0) as usize).find(|s| begun(s).lock().unwrap().brief(s, 0, 0.0, None).house == h).unwrap(),
    };
    let desk = begun(&song);
    for _ in 0..num("TIMES", 0.0) as u32 {
        desk.lock().unwrap().goes(None, 0, 0.0);
        desk.lock().unwrap().goes(Some(song.clone()), 0, 0.0);
    }
    if let Some(scene) = var("SCENE") {
        desk.lock().unwrap().at_home(super::cue::Scene::ALL.into_iter().find(|s| format!("{s:?}") == scene).expect("a place"));
    }
    let sound = a_song(num("BPM", 118.0), 40.0);
    let mut ear = Ear::new(RATE);
    let mut feeder = Feeder::new();
    if var("CPU").is_some() {
        feeder.room.video = Video::default();
    } else if let Ok(gpu) = pms_draw::straight::hardware() {
        feeder.room.video = Video::on(gpu);
    }
    if var("TALL").is_some() {
        crate::shop::stands_in_front();
    }
    if var("SHIRTS").is_some() {
        // Others were on before.
        crate::shop::dresses_them();
        for (i, act) in ["Marge", "Half Past", "The Other Ones"].into_iter().enumerate() {
            let was = a_named("Before", act, long as i64);
            desk.lock().unwrap().goes(Some(was.clone()), 0, 0.0);
            feeder.draw_at(&desk, &Moment { song: Some(Arc::new(was)), board: None }, 0, i as f64, None);
        }
        desk.lock().unwrap().goes(Some(song.clone()), 0, 0.0);
    }
    let mut set = Room::new(64, 48);
    // Into a file, or down a pipe that's there already, to whoever makes a film of them.
    let pipes = out.to_string_lossy().starts_with(r"\\.\pipe\");
    let to = |n: &str| std::io::BufWriter::new(std::fs::OpenOptions::new().write(true).create(!pipes).truncate(!pipes).open(out.join(n)).unwrap());
    let (mut big, mut small) = (to("song.rgb"), to("song-set.rgb"));
    let m = Moment { song: Some(Arc::new(song.clone())), board: None };
    let (mut spent, mut most, mut n) = (0.0, (0.0f64, 0.0), 0u32);
    let mut last = String::new();
    // As it's heard from its start: sixty pieces a second, and a picture now and then until the film begins.
    let every = (60.0 / fps).round().max(1.0) as u64;
    for i in 0..((from + secs) * 60.0) as u64 {
        let into = i as f64 / 60.0;
        let at = 1000.0 + into;
        let piece = (i * 800) as usize % (sound.len() - 800);
        ear.hear(&sound[piece..piece + 800], at);
        let filmed = into >= from && i.is_multiple_of(every);
        if !filmed && (into >= from || !i.is_multiple_of(if from - into < 1.0 { 2 } else { 12 })) {
            continue;
        }
        let heard = Some(Some(ear.figures()));
        let ms = (into * 1000.0).round() as i64;
        let began = std::time::Instant::now();
        feeder.draw_at(&desk, &m, ms, at, heard);
        let took = began.elapsed().as_secs_f64() * 1000.0;
        let shown = set.play(&desk, &song, ms, at, heard).unwrap();
        let b = desk.lock().unwrap().brief(&song, ms, at, heard);
        let what = format!("{} for {:?}, ident {} of {}'s", houses::name(b.house), b.video.map(|v| v.1.scene), b.ident, houses::name(b.theirs));
        if what != last {
            println!("{into:.1} s: {what}, {:?}", desk.lock().unwrap().shown());
            last = what;
        }
        if filmed {
            (spent, n) = (spent + took, n + 1);
            most = if took > most.0 { (took, into) } else { most };
            if dry {
                continue;
            }
            big.write_all(&rgb(feeder.pixels(), SCREEN_W, 1)).unwrap();
            let mut px = set.stage.pixels().to_vec();
            if shown.plain {
                words::on_a_set(&mut Canvas { w: 64, h: 48, px: &mut px }, &song, shown.credits, &mut [false; 2]);
            }
            small.write_all(&rgb(&px, 64, 4)).unwrap();
        }
    }
    println!("{:.2} ms a picture in the pop-out, {:.1} at the most, {:.1} s in", spent / f64::from(n), most.0, most.1);
}

/// A desk that's just been told `song`'s on.
fn begun(song: &Song) -> Mutex<Desk> {
    let mut desk = Desk::default();
    desk.goes(Some(song.clone()), 0, 0.0);
    Mutex::new(desk)
}

/// What it holds after each of `PMS_PH1_SONGS` (24) songs of 200 s, one after another through the same rooms, as an evening's: the pop-out's picture and
/// a set's, six a second (what's kept on the graphics card goes by pictures, ten seconds of them at 60). With `PMS_PH1_SETS`, only the set's; with `PMS_PH1_CPU`, no graphics card.
#[test]
#[ignore = "some minutes of songs, for a look at the memory"]
fn an_evening() {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
    let holds = || {
        let mut c = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
        let _ = unsafe { GetProcessMemoryInfo(windows::Win32::System::Threading::GetCurrentProcess(), (&raw mut c).cast::<PROCESS_MEMORY_COUNTERS>(), c.cb) };
        c.PrivateUsage as f64 / 1048576.0
    };
    let sets = std::env::var_os("PMS_PH1_SETS").is_some();
    let songs = std::env::var("PMS_PH1_SONGS").ok().and_then(|n| n.parse().ok()).unwrap_or(24);
    let desk = Mutex::new(Desk::default());
    let mut feeder = Feeder::new();
    if std::env::var_os("PMS_PH1_CPU").is_some() {
        feeder.room.video = Video::default();
    } else if let Ok(gpu) = pms_draw::straight::hardware() {
        feeder.room.video = Video::on(gpu);
    }
    let mut set = Room::new(64, 48);
    let (sound, mut ear) = (a_song(118.0, 40.0), Ear::new(RATE));
    let mut at = 0i64;
    println!("to begin with {:.0} MB", holds());
    for n in 0..songs {
        let song = Song { began: at, ..a_named(TITLES[n % TITLES.len()], ARTISTS[(n * 5 + n / 16) % ARTISTS.len()], 200) };
        desk.lock().unwrap().goes(Some(song.clone()), at, at as f64 / 1000.0);
        let m = Moment { song: Some(Arc::new(song.clone())), board: None };
        for i in 0..200 * 60 {
            let (now, secs) = (at + i * 1000 / 60, at as f64 / 1000.0 + i as f64 / 60.0);
            let piece = (i * 800) as usize % (sound.len() - 800);
            ear.hear(&sound[piece..piece + 800], secs);
            if i % 10 == 0 {
                let heard = Some(Some(ear.figures()));
                if !sets {
                    feeder.draw_at(&desk, &m, now, secs, heard);
                }
                set.play(&desk, &song, now, secs, heard);
            }
        }
        println!("{:2}: {:.0} MB, in {}", n + 1, holds(), houses::name(desk.lock().unwrap().brief(&song, at, 0.0, None).house));
        at += 200_000;
    }
}

/// The boards there are when nothing plays, onto `PMS_PH1_OUT`: `board<n>.rgb`, the pop-out's at `PMS_PH1_FPS` (30) a second for `PMS_PH1_SECS` (5) of
/// each, and `board-set.rgb`, a set's (64 by 48) and a wider set's (85 by 48) once they've drawn themselves up; and what they cost.
#[test]
#[ignore = "writes films to PMS_PH1_OUT"]
fn boards() {
    let Some(out) = std::env::var_os("PMS_PH1_OUT").map(std::path::PathBuf::from) else { return };
    let of = |name: &str, usual: f64| std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(usual);
    let (secs, fps) = (of("PMS_PH1_SECS", 5.0), of("PMS_PH1_FPS", 30.0));
    let mut feeder = Feeder::new();
    if let Ok(gpu) = pms_draw::straight::hardware() {
        feeder.room.video = Video::on(gpu);
    }
    let desk = Mutex::<Desk>::default();
    desk.lock().unwrap().since = 1;
    let mut sets = Vec::new();
    for turn in 0..boards::ALL as i64 {
        let (mut film, mut most, mut all, frames) = (Vec::new(), 0.0f64, 0.0, (secs * fps) as i64);
        for f in 0..frames {
            let began = std::time::Instant::now();
            feeder.draw_at(&desk, &Moment::default(), 1 + turn * boards::UP_MS + (f as f64 * 1000.0 / fps) as i64, 0.0, None);
            let took = began.elapsed().as_secs_f64() * 1000.0;
            (most, all) = (most.max(took), all + took);
            film.extend(rgb(feeder.pixels(), SCREEN_W, 1));
        }
        std::fs::write(out.join(format!("board{turn}.rgb")), film).unwrap();
        println!("board {turn}: {:.2} ms a picture, {most:.2} at the most", all / frames as f64);
        for w in [64, 85] {
            let px = a_board(1 + turn * boards::UP_MS + boards::SET_UP_MS, w);
            let wide: Vec<u8> = (0..48).flat_map(|y| px[y * w * 4..][..w * 4].iter().copied().chain(std::iter::repeat_n(0, (86 - w) * 4)).collect::<Vec<_>>()).collect();
            sets.extend(rgb(&wide, 86, 4));
        }
    }
    std::fs::write(out.join("board-set.rgb"), sets).unwrap();
}

/// A set's board, as it is at `now`, the last song having stopped at 1 ms: having drawn itself up to then.
fn a_board(now: i64, w: usize) -> Vec<u8> {
    let (mut room, mut px) = (Room::for_a_set(w, 48), vec![0; w * 48 * 4]);
    let (turn, up) = boards::Turn::at(now, 1);
    for ms in (0..=up).step_by(50).chain([up]) {
        room.board(turn, ms as f32 / 1000.0);
    }
    px.copy_from_slice(room.seen(48));
    words::board_on_a_set(&mut Canvas { w, h: 48, px: &mut px }, turn);
    px
}

/// How many of a picture's pixels show what was there before, once `draw` has drawn over it, and the corners of where they are. It's drawn over
/// black, white, and both again: what has moved on by itself in the meantime, as a clock's hands do, isn't what was there before.
fn shows_through(w: usize, h: usize, mut draw: impl FnMut(&mut Stage)) -> (usize, [usize; 4]) {
    let mut over = |c: [u8; 4]| {
        let mut s = Stage::new(w, h);
        s.pixels_mut().as_chunks_mut::<4>().0.fill(c);
        draw(&mut s);
        s.pixels().to_vec()
    };
    let (a, b, a2, b2) = (over([0, 0, 0, 255]), over([255, 255, 255, 255]), over([0, 0, 0, 255]), over([255, 255, 255, 255]));
    let differ = |a: &[u8], b: &[u8]| a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > 3);
    let through = (0..w * h).map(|i| (i, i * 4..i * 4 + 4)).filter(|(_, i)| differ(&a[i.clone()], &b[i.clone()]) && !differ(&a[i.clone()], &a2[i.clone()]) && !differ(&b[i.clone()], &b2[i.clone()]));
    through.fold((0, [w, h, 0, 0]), |(n, [x0, y0, x1, y1]), (i, _)| (n + 1, [x0.min(i % w), y0.min(i / w), x1.max(i % w), y1.max(i / w)]))
}

/// The video isn't drawn while an ident says it's all that can be seen: so it has to be. And the cut's never seen.
#[test]
fn an_ident_covers_the_picture_when_it_says_so() {
    let cue = begun(&a_named("Song", "", 200)).lock().unwrap().brief(&a_named("Song", "", 200), 5_000, 5.0, None).cue;
    let faults = Mutex::new(Vec::new());
    std::thread::scope(|all| {
        for n in 0..houses::ALL {
            let (cue, faults) = (&cue, &faults);
            all.spawn(move || {
                for ident in 0..house::IDENTS {
                    let seed = 77 + ident as u32;
                    let mut house = houses::open(n);
                    house.begin(seed);
                    let span = house.ident(ident);
                    let name = houses::name(n);
                    let fits = span.before <= house::BEFORE && span.after <= house::AFTER + 0.1 && span.covers.0 >= -span.before && span.covers.1 <= span.after;
                    if !fits || !span.covered(0.002) {
                        faults.lock().unwrap().push(format!("{name}'s {ident}: {span:?}"));
                    }
                    let (a, b) = (span.covers.0 + 0.017, span.covers.1 - 0.017);
                    for (w, h) in [(SCREEN_W, SCREEN_H), (64, 48), (85, 64)] {
                        // It's come this far a picture at a time, with whatever it makes ready on the way.
                        let mut before = Stage::new(w, h);
                        for i in (1..=12).rev() {
                            let air = house::Air { cue, beat: 0.5, heat: 0.5, seed, still: None, heads: &[], bare: 0.0, song: None };
                            house.lay(&mut before, ident, a - i as f32 / 60.0, &air);
                        }
                        for t in [a, a + 0.1, 0.0, (a + b) / 2.0, b - 0.1, b] {
                            let air = house::Air { cue, beat: 0.5, heat: 0.5, seed, still: None, heads: &[], bare: 0.0, song: None };
                            let (through, at) = shows_through(w, h, |s| house.lay(s, ident, t, &air));
                            // What's under it is its own last picture: so on a set, whose pixels don't fall where its edges do, a seam's nothing.
                            if through * if h == SCREEN_H { 1000 } else { 16 } > w * h {
                                faults.lock().unwrap().push(format!("{name}'s {ident} at {t:.3} s of {:?} on {w}x{h}: {through} pixels show through, {at:?}", span.covers));
                            }
                        }
                    }
                }
            });
        }
    });
    let faults = faults.into_inner().unwrap();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A fact with a figure in it stays up, and where it is, as the figure changes.
#[test]
fn a_fact_that_counts_stays_where_it_is() {
    let cue = begun(&a_named("Song", "", 200)).lock().unwrap().brief(&a_named("Song", "", 200), 5_000, 5.0, None).cue;
    let faults = Mutex::new(Vec::new());
    std::thread::scope(|all| {
        for n in 0..houses::ALL {
            let (cue, faults) = (&cue, &faults);
            all.spawn(move || {
                let mut house = houses::open(n);
                house.begin(77);
                let heads = [((200.0, 180.0), 90.0)];
                // The corners of what's of the fact, and how much of it there is.
                let mut shown = |text: &str, i: i32| {
                    let mut s = Stage::new(SCREEN_W, SCREEN_H);
                    s.pixels_mut().as_chunks_mut::<4>().0.fill([90, 90, 90, 255]);
                    let air = house::Air { cue, beat: 0.5, heat: 0.5, seed: 77, still: None, heads: &heads, bare: 0.0, song: None };
                    house.fact(&mut s, text, i as f32 / 60.0, 6.0 - i as f32 / 60.0, &air);
                    let on = s.pixels().as_chunks::<4>().0.iter().enumerate().filter(|(_, p)| (0..3).any(|c| p[c].abs_diff(90) > 24)).map(|(i, _)| [i % SCREEN_W, i / SCREEN_W]);
                    on.fold((0usize, [SCREEN_W, SCREEN_H, 0, 0]), |(n, [x0, y0, x1, y1]), [x, y]| (n + 1, [x0.min(x), y0.min(y), x1.max(x), y1.max(y)]))
                };
                let was = (0..=150).map(|i| shown("That's 41 kicks since it began.", i)).last().unwrap_or_default();
                let now = shown("That's 42 kicks since it began.", 151);
                let moved = was.1.iter().zip(now.1).map(|(a, b)| a.abs_diff(b)).max().unwrap_or(0);
                if was.0 < 2000 || now.0 * 10 < was.0 * 8 || moved > 24 {
                    faults.lock().unwrap().push(format!("{}: {was:?}, and then {now:?}", houses::name(n)));
                }
            });
        }
    });
    let faults = faults.into_inner().unwrap();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// So does a show; and with everything known, any of them can be on.
#[test]
fn a_show_covers_the_picture_when_it_says_so() {
    use crate::feed::motion::sheet::Sheet;
    let cue = begun(&a_named("Song", "", 200)).lock().unwrap().brief(&a_named("Song", "", 200), 130_000, 5.0, None).cue;
    let faults = Mutex::new(Vec::new());
    std::thread::scope(|all| {
        for kind in shows::Kind::ALL {
            let (cue, faults) = (&cue, &faults);
            all.spawn(move || {
                let kicks: Vec<f32> = (0..240).map(|i| i as f32 * 0.5).collect();
                let stills: Vec<_> = (0..4u8).map(|n| (std::rc::Rc::new(Sheet::new(160, 120, |x, y| ([x as u8, y as u8, n * 60], 1.0))), f32::from(n) * 24.0 + 16.0)).collect();
                let bands = std::array::from_fn(|i| 0.2 + 0.6 * ((i as f32 * 0.7).sin() * 0.5 + 0.5));
                let days = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday"];
                for (w, h) in [(SCREEN_W, SCREEN_H), (64, 48), (85, 64)] {
                    for (seed, title) in [(3, "Down To The Coal Again"), (77, "夜に駆ける"), (4_000_000_000, "")] {
                        let news = |t: f32| show::News { cue, beat: 0.5, heat: 0.5, seed, title, into: 130.0 + t, long: Some(200.0), tempo: Some(118.0), bands, kicks: &kicks, stills: &stills, takes: stills.len(), silence: Some(1.4), days };
                        let mut show = shows::open(kind, h < 200);
                        let span = show.span(&news(0.0));
                        if !show.can(&news(0.0)) || span.covers.0 < -span.before || span.covers.1 > span.after {
                            faults.lock().unwrap().push(format!("{kind:?}: {span:?}"));
                        }
                        let (a, b) = (span.covers.0 + 0.017, span.covers.1 - 0.017);
                        let mut camera = live::Camera::default();
                        for i in 0..5 {
                            let t = a + (b - a) * i as f32 / 4.0;
                            let (through, at) = shows_through(w, h, |s| show.draw(s, &mut camera, t, &news(t)));
                            if through * if h == SCREEN_H { 1000 } else { 16 } > w * h {
                                faults.lock().unwrap().push(format!("{kind:?} ({seed}) at {t:.3} s of {:?} on {w}x{h}: {through} pixels show through, {at:?}", span.covers));
                            }
                        }
                    }
                }
            });
        }
    });
    let faults = faults.into_inner().unwrap();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// And so do the boards, once they've come over the one before.
#[test]
fn a_board_covers_the_picture() {
    for nth in 0..boards::ALL as i64 {
        for (w, h) in [(SCREEN_W, SCREEN_H), (64, 48), (85, 64)] {
            for ms in [500, 1000, 3450, 8900] {
                let turn = boards::Turn::at(1 + nth * boards::UP_MS, 1).0;
                let through = shows_through(w, h, |s| boards::Boards::default().draw(s, &mut live::Camera::default(), turn, ms as f32 / 1000.0));
                assert_eq!(through.0, 0, "board {nth} at {ms} ms on {w}x{h}");
            }
        }
    }
}

/// A set's board is drawn until it's up, and then not again until the next.
#[test]
fn a_sets_board_comes_to_rest() {
    for turn in 0..boards::ALL as i64 {
        let at = 1 + turn * boards::UP_MS;
        let (up, last) = (a_board(at + boards::SET_UP_MS, 64), a_board(at + boards::UP_MS - 1, 64));
        let moved = up.iter().zip(&last).filter(|(a, b)| a.abs_diff(**b) > 2).count();
        assert_eq!(moved, 0, "board {turn}: {:?}", boards::Turn::at(at, 1).0);
    }
}

/// Whatever a song's called, however long it is or isn't, and wherever it's put, there's a picture of it: on a set all the way, and in the
/// pop-out at its worst moments.
#[test]
fn any_song_can_be_on() {
    let songs = [
        a_named("", "", 0),
        a_named("A", "B", 3),
        a_named(&"The Very Long Name Of A Song That Doesn't Know When To Stop ".repeat(6), &"And Friends, ".repeat(30), 5000),
        a_named("أغنية طويلة", "المطرب", 180),
        a_named("🎵🎶🎵", "👩‍🎤", 100),
        a_named("夜に駆ける", "ずっと真夜中", 65),
        a_named("\u{202e}\u{0301}\u{200b}", "\t\n", 61),
    ];
    std::thread::scope(|all| {
        for (n, song) in songs.iter().enumerate() {
            all.spawn(move || {
                let desk = begun(song);
                let mut set = Room::new(64, 48);
                let mut big = Room::pop_out(Video::default());
                let last = song.long.clamp(30_000, 200_000) + 5_000;
                // On; then put back to its middle, paused there, and gone on with.
                let on = (0..last).step_by(330).map(|ms| (ms, true));
                let then = (0..4).map(|i| (last / 2, i % 2 == 1)).chain((last / 2..last / 2 + 3_000).step_by(330).map(|ms| (ms, true)));
                for (i, (ms, playing)) in on.chain(then).enumerate() {
                    let song = Song { playing, began: if playing { 0 } else { ms }, ..song.clone() };
                    let at = 10.0 + i as f64 / 3.0;
                    set.play(&desk, &song, ms, at, None);
                    if (i + n).is_multiple_of(23) || !playing {
                        big.play(&desk, &song, ms, at, None);
                    }
                }
            });
        }
    });
}

#[test]
fn a_paused_song_rests_and_goes_on() {
    let mut p = Paused::default();
    let on = a_named("Song", "", 200);
    let off = Song { playing: false, ..on.clone() };
    assert_eq!(p.long(&on, 5.0), None);
    assert_eq!(p.long(&off, 6.0), Some(0.0));
    assert_eq!(p.long(&off, 8.5), Some(2.5));
    assert_eq!(p.long(&on, 9.0), None);
    assert_eq!(p.long(&off, 10.0), Some(0.0), "paused again");
    assert_eq!(p.long(&Song { title: "Another".into(), ..off }, 11.0), Some(0.0), "and another's its own");
}

/// The pop-out goes by what a set last said, and can be a picture behind: the song before isn't begun again for that, nor the one that's on.
#[test]
fn a_song_that_isnt_on_any_more_leaves_the_last_picture() {
    let (one, two) = (a_named("One", "A", 200), Song { began: 200_000, ..a_named("Two", "B", 200) });
    let desk = begun(&one);
    let mut room = Room::new(64, 48);
    assert!(room.play(&desk, &one, 5_000, 5.0, None).is_some());
    let was = room.stage.pixels().to_vec();
    desk.lock().unwrap().goes(Some(two.clone()), 200_000, 200.0);
    let on = |at: f64| {
        let b = desk.lock().unwrap().brief(&two, 0, at, None);
        (b.play, b.house, b.facts.plays)
    };
    let before = on(200.0);
    assert!(room.play(&desk, &one, 200_016, 200.016, None).is_none());
    assert!(room.stage.pixels() == was, "the last picture stays");
    assert_eq!(on(200.033), before, "and what's on is the same play of it");
    assert!(room.play(&desk, &two, 50, 200.05, None).is_some());
    // Nor is where it was before it was put somewhere else.
    desk.lock().unwrap().goes(Some(Song { began: 100_000, ..two.clone() }), 201_000, 201.0);
    assert!(room.play(&desk, &two, 1_000, 201.0, None).is_none());
    assert!(room.play(&desk, &Song { began: 100_000, ..two }, 101_000, 201.0, None).is_some());
}

/// A place whose light comes up picture by picture: what never moves in it is drawn in each picture's own light, as a renderer that's never seen it in
/// any other draws it, for longer than it's handed over for each picture instead of kept (gpu3d.rs's `KEPT_LONG`).
#[test]
fn a_light_that_comes_up_is_drawn_as_it_is() {
    use pms_draw::gpu3d::{Back, Gpu3d, Job, Out, Step};
    use pms_draw::solid::{Cam, Ctx, color, cube};
    let Ok(warp) = pms_draw::straight::warp() else { return };
    let (w, h) = (64, 48);
    let faces = cube([-1.0; 3], [1.0; 3], |_| Some(color([200, 120, 60])), true);
    let cam = Cam::new([2.0, 2.0, -4.0], [0.0; 3], 45.0, w * 2, h * 2);
    let under = vec![9u8; w * h * 4];
    let picture = |g: &mut Gpu3d, strong: f32| {
        let light = pms_draw::light::Light { ambient: 0.1, sun: (live::unit([0.4, 0.6, -0.7]), strong), earth: ([0.0, 1.0, 0.0], 0.0) };
        let steps = vec![Step::Faces { faces: &faces, cam: &cam, ambient: 0.0, ctx: Box::new(Ctx { light: Some(light), ..Ctx::default() }), kept: true }];
        let mut px = vec![0u8; w * h * 4];
        g.job(&Job { rw: w * 2, rh: h * 2, w, h, back: Back::Picture(&under), steps, bend: 0.0, words: [[0; 4]; 9], far: 100.0, maps: false }, Out::Bgra(&mut px));
        px
    };
    let mut g = Gpu3d::on(live::program(), warp.clone(), None);
    let mut last = Vec::new();
    for n in 0..70 {
        let strong = n as f32 / 70.0;
        let px = picture(&mut g, strong);
        assert_ne!(px, last, "picture {n}: a little brighter");
        if n % 9 == 1 {
            assert_eq!(px, picture(&mut Gpu3d::on(live::program(), warp.clone(), None), strong), "picture {n}");
        }
        last = px;
    }
}

/// A pair of songs whose letters are all others, as wide: what differs between two pictures of them is what's written.
fn letters_swapped(s: &str) -> String {
    s.chars().map(|c| match c { 'n' => 'u', 'u' => 'n', 'N' => 'U', 'U' => 'N', c => c }).collect()
}

/// The corners of what differs between two pictures, if anything does.
fn differs(a: &Stage, b: &Stage) -> Option<[usize; 4]> {
    let at = a.pixels().as_chunks::<4>().0.iter().zip(b.pixels().as_chunks::<4>().0).enumerate().filter(|(_, (a, b))| (0..3).any(|c| a[c].abs_diff(b[c]) > 40)).map(|(i, _)| [i % a.w, i / a.w]);
    at.fold(None, |was: Option<[usize; 4]>, [x, y]| Some(was.map_or([x, y, x + 1, y + 1], |[x0, y0, x1, y1]| [x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1)])))
}

/// A part of a house's drawing, into a picture: with the one set of letters or the other, and so many seconds in.
type Drawing<'a> = &'a mut dyn FnMut(&mut Stage, &mut dyn house::House, bool, f32, &house::Air);

/// What each house has to be read is in title safe: its credits, its facts, its mark and its pause. (`--nocapture` for where each is.)
#[test]
fn the_words_are_in_title_safe() {
    // What moves with the words without being any: a glint on a letter's corner, the folded paper the mark's written on, and a floor that shines.
    let beside = |n: usize, what: &str| match (n, what) {
        (3, "closing") => 5,
        (6, "mark") | (11, "closing") => 64,
        // A mark swells a little on a kick.
        (_, "mark") => 2,
        _ => 0,
    };
    let faults = Mutex::new(Vec::new());
    let cue = begun(&a_named("Song", "", 200)).lock().unwrap().brief(&a_named("Song", "", 200), 5_000, 5.0, None).cue;
    let safe = crate::feed::safe::title(SCREEN_W, SCREEN_H);
    let out = Mutex::new(vec![String::new(); houses::ALL]);
    std::thread::scope(|all| {
        for n in 0..houses::ALL {
            let (cue, out, faults) = (&cue, &out, &faults);
            all.spawn(move || {
                let mut said = format!("{:<28}", houses::name(n));
                let mut told = |what: &str, at: Option<[usize; 4]>| {
                    said += &match at {
                        None => format!(" {what}: none;"),
                        Some([x0, y0, x1, y1]) => {
                            let past = [safe.x as i32 - x0 as i32, safe.y as i32 - y0 as i32, x1 as i32 - safe.right() as i32, y1 as i32 - safe.bottom() as i32].map(|p| p.max(0));
                            if past.iter().any(|p| *p > beside(n, what)) {
                                faults.lock().unwrap().push(format!("{}: its {what} is {past:?} past title safe (left, top, right, bottom), at {at:?}", houses::name(n)));
                            }
                            if past == [0; 4] { format!(" {what} ok;") } else { format!(" {what} L{} T{} R{} B{};", past[0], past[1], past[2], past[3]) }
                        }
                    };
                };
                let grown = |a: Option<[usize; 4]>, b: Option<[usize; 4]>| match (a, b) {
                    (Some(a), Some(b)) => Some([a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]),
                    (a, b) => a.or(b),
                };
                let gray = || {
                    let mut s = Stage::new(SCREEN_W, SCREEN_H);
                    s.pixels_mut().as_chunks_mut::<4>().0.fill([90, 90, 90, 255]);
                    s
                };
                // Each picture as it is a few seconds in, having come that far a sixth of a second at a time.
                let both = |what: Drawing, secs: f32, seed: u32, heads: &[(crate::feed::shape::P, f32)]| {
                    let mut pictures = [false, true].map(|other| {
                        let mut house = houses::open(n);
                        house.begin(seed);
                        let mut last = gray();
                        for i in (0..=(secs * 30.0) as i32).step_by(5) {
                            let cue = super::cue::Cue { t: cue.t + f64::from(i) / 30.0, ..*cue };
                            let air = house::Air { cue: &cue, beat: 0.5, heat: 0.5, seed, still: None, heads, bare: 0.0, song: Some((5.0 + i as f32 / 30.0, 200.0)) };
                            last = gray();
                            what(&mut last, house.as_mut(), other, i as f32 / 30.0, &air);
                        }
                        last
                    });
                    let (a, b) = pictures.split_at_mut(1);
                    differs(&a[0], &b[0])
                };
                for closing in [false, true] {
                    let mut at = None;
                    for (title, artist) in [("Nun", "Nu Un"), ("Unun Nunu Unnu", "Nunun & The Ununs"), ("Unun Nunu Unnu Nunun Unun Nunu Nun Unnunu", "Unun Nunu Featuring Nunnun Unnu Nun")] {
                        for seed in [77, 1234] {
                            let (other, whose) = (letters_swapped(title), letters_swapped(artist));
                            at = grown(at, both(&mut |s, h, o, t, air| {
                                let lines = house::Lines { title: if o { &other } else { title }, artist: if o { &whose } else { artist }, source: if o { "Nunu Un / Nunun" } else { "Unun Nu / Ununu" }, by: if o { "Nunun unu nunu nun" } else { "Ununu nun unun unu" }, closing };
                                h.credits(s, &lines, t, 8.0 - t, air);
                            }, 4.0, seed, &[]));
                        }
                    }
                    told(if closing { "closing" } else { "opening" }, at);
                }
                let mut at = None;
                for heads in [&[][..], &[((160.0, 200.0), 120.0)][..], &[((480.0, 200.0), 120.0)][..], &[((320.0, 380.0), 160.0)][..], &[((320.0, 120.0), 160.0)][..]] {
                    for text in ["Nunun unu nun.", "Unun nunu unnu nunun unun nunu nun unnunu nunun unu nunu unun nun unu nunnun."] {
                        let other = letters_swapped(text);
                        at = grown(at, both(&mut |s, h, o, t, air| h.fact(s, if o { &other } else { text }, t, 6.5 - t, air), 3.5, 77, heads));
                    }
                }
                told("fact", at);
                let mut at = None;
                for seed in [77, 78, 1234] {
                    at = grown(at, both(&mut |s, h, o, _, air| h.bug(s, if o { 0.0 } else { 1.0 }, air), 1.0, seed, &[]));
                }
                told("mark", at);
                told("pause", both(&mut |s, h, o, _, air| h.paused(s, if o { "NUNUN" } else { "UNUNU" }, air), 3.0, 77, &[]));
                out.lock().unwrap()[n] = said;
            });
        }
    });
    println!("{}", out.into_inner().unwrap().join("\n"));
    let faults = faults.into_inner().unwrap();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// Every ident, show and board onto `PMS_PH1_OUT` as raw RGB, `PMS_PH1_AT` pictures of each (5) while it's whole, with title safe and action safe drawn over them.
#[test]
#[ignore = "writes pictures to PMS_PH1_OUT"]
fn in_the_safe_area() {
    let Some(out) = std::env::var_os("PMS_PH1_OUT").map(std::path::PathBuf::from) else { return };
    let many = std::env::var("PMS_PH1_AT").ok().and_then(|s| s.parse().ok()).unwrap_or(5usize);
    let boxed = |s: &mut Stage| {
        for (r, c) in [(crate::feed::safe::title(SCREEN_W, SCREEN_H), [0, 255, 0, 255]), (crate::feed::safe::action(SCREEN_W, SCREEN_H), [0, 0, 255, 255])] {
            let px = s.pixels_mut().as_chunks_mut::<4>().0;
            for x in r.x..r.right() {
                (px[r.y * SCREEN_W + x], px[(r.bottom() - 1) * SCREEN_W + x]) = (c, c);
            }
            for y in r.y..r.bottom() {
                (px[y * SCREEN_W + r.x], px[y * SCREEN_W + r.right() - 1]) = (c, c);
            }
        }
    };
    let cue = begun(&a_named("Song", "", 200)).lock().unwrap().brief(&a_named("Song", "", 200), 5_000, 5.0, None).cue;
    std::thread::scope(|all| {
        for n in 0..houses::ALL {
            let (cue, out) = (&cue, &out);
            all.spawn(move || {
                let mut film = Vec::new();
                for ident in 0..house::IDENTS {
                    let mut house = houses::open(n);
                    house.begin(77);
                    let span = house.ident(ident);
                    let (a, b) = (-span.before, span.after);
                    let frames = ((b - a) * 30.0) as usize;
                    // From when it's all there is to see until it's nearly gone.
                    let from = ((span.covers.0 - a) * 30.0) as usize;
                    let taken: Vec<usize> = (0..many).map(|i| from + (frames - from) * (i + 1) / (many + 1)).collect();
                    for f in 0..frames {
                        let mut s = Stage::new(SCREEN_W, SCREEN_H);
                        s.pixels_mut().as_chunks_mut::<4>().0.fill([60, 60, 60, 255]);
                        let air = house::Air { cue, beat: 0.5, heat: 0.5, seed: 77, still: None, heads: &[], bare: 0.0, song: Some((5.0, 200.0)) };
                        house.lay(&mut s, ident, a + f as f32 / 30.0, &air);
                        if taken.contains(&f) {
                            boxed(&mut s);
                            film.extend(rgb(s.pixels(), SCREEN_W, 1));
                        }
                    }
                }
                std::fs::write(out.join(format!("house{n:02}.rgb")), film).unwrap();
            });
        }
        for kind in shows::Kind::ALL {
            let (cue, out) = (&cue, &out);
            all.spawn(move || {
                let kicks: Vec<f32> = (0..240).map(|i| i as f32 * 0.5).collect();
                let sheet = |n: u8| crate::feed::motion::sheet::Sheet::new(160, 120, move |x, y| ([x as u8, y as u8, n * 60], 1.0));
                let stills: Vec<_> = (0..4u8).map(|n| (std::rc::Rc::new(sheet(n)), f32::from(n) * 24.0 + 16.0)).collect();
                let days = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday"];
                let news = |t: f32| show::News { cue, beat: 0.5, heat: 0.5, seed: 77, title: "Down To The Coal Again", into: 130.0 + t, long: Some(200.0), tempo: Some(118.0), bands: [0.5; 20], kicks: &kicks, stills: &stills, takes: stills.len(), silence: Some(1.4), days };
                let mut show = shows::open(kind, false);
                let (from, to) = show.span(&news(0.0)).covers;
                let (mut camera, mut film, mut s) = (live::Camera::default(), Vec::new(), Stage::new(SCREEN_W, SCREEN_H));
                let many = many * 2;
                for i in 0..many {
                    let t = from + (to - from) * (i as f32 + 0.5) / many as f32;
                    show.draw(&mut s, &mut camera, t, &news(t));
                    boxed(&mut s);
                    film.extend(rgb(s.pixels(), SCREEN_W, 1));
                }
                std::fs::write(out.join(format!("show{:02}-{kind:?}.rgb", kind as usize)), film).unwrap();
            });
        }
        for nth in 0..boards::ALL {
            let out = &out;
            all.spawn(move || {
                let (mut board, mut camera, mut film) = (boards::Boards::default(), live::Camera::default(), Vec::new());
                let turn = boards::Turn::at(1 + nth as i64 * boards::UP_MS, 1).0;
                for i in 0..many {
                    let mut s = Stage::new(SCREEN_W, SCREEN_H);
                    board.draw(&mut s, &mut camera, turn, (0.9 + 7.8 * i as f32 / many as f32).min(8.9));
                    boxed(&mut s);
                    film.extend(rgb(s.pixels(), SCREEN_W, 1));
                }
                std::fs::write(out.join(format!("board{nth:02}.rgb")), film).unwrap();
            });
        }
    });
}
