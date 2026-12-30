//! For looking at PTV's whole schedule as the Media Pimper's card has it, frame by frame: every show and its episodes, every ad,
//! ident and homage (with its credit), the cards (RATED P, viewer discretion, WE'LL BE RIGHT BACK, the alarm, the tape's tracking)
//! and the main program in its states, each drawn as the feed draws it (feed.rs: its graphics in title safe and drawn for its size,
//! in step with a set 170 by 96), at moments across the whole of it. The station's clock, the PC's and the readings are pinned, so
//! every run draws the same pictures.
//!
//! `PMS_PTV_SHEETS` names a folder: each group's frames go there half size, two across and four down a page (`<group>-<page>.png`),
//! with what moment each is in `<group>.txt`. `PMS_PTV_FULL` (any value) writes each frame whole too (`full/<group>-<ms>.png`),
//! and `PMS_PTV_SIGNAL` each through the broadcast signal, as the card shows it (`signal/<group>-<ms>.png`). `PMS_PTV_ONLY` keeps
//! to the groups whose names start with one of its comma-separated words. `PMS_PTV_GPU` draws the 3D on the graphics card (WARP
//! if there's none), as the card does; without it solid draws it, which the graphics card is held to (gpu.rs's tests).
//!
//! `cargo test --release -p pms --lib -- --ignored ptv_contact_sheets --nocapture --test-threads=1`

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::feed::{Feeder, Front, Moment, Recipe};
use super::look::{self, Bug, Card, Fill, Flush, Move, OnAir, Scene, Span, Stat, Stats, Tone, Trend};
use super::{Alarm, Alert, Bump, DISTILLING, Due, Now, Playing, Reading, When, ads, bumps, crib, news, rated, show, throne};
use crate::feed::{Rect, SCREEN_H, SCREEN_W};
use crate::lang::ptv as p;
use crate::tv::Canvas;

/// The moment everything's pinned to: 15:25 and ten seconds, the feature's slot, on a day in December 2026.
const AT: i64 = 1_796_225_110;
const DAY: i64 = AT / 86_400;
/// The set the feed's in step with.
const SET: (usize, usize) = (170, 96);

/// The clock pinned, for the shows and the ads, which deal by it.
fn pin() {
    let second = AT.rem_euclid(3600);
    super::TEST_NOW.with(|t| t.set(Some(When { day: DAY, hour: 15, second, often: 0, seen: true, back: (0, 0), now_ms: AT as u64 * 1000 })));
    super::TEST_UNIX.with(|t| t.set(Some(AT)));
}

fn unpin() {
    super::TEST_NOW.with(|t| t.set(None));
    super::TEST_UNIX.with(|t| t.set(None));
}

/// The station as the shows see it: the tank `level` full, last up 40 minutes ago, distilling for five hours, the other tanks, the
/// signal, flushed three hours ago.
fn now_at(level: f32) -> Now {
    let reading = Reading { urine: Some(level), urine_at: Some(AT - 40 * 60), processor: Some(DISTILLING), processor_at: Some(AT - 5 * 3600), waste: Some(81.0), drinking: Some(67.0), signal: Some(true), orbit: None };
    Now { online: true, reading: Some(reading), checked: Some(AT - 20), seq: 3, flushed: Some(AT - 3 * 3600), moved: Some((true, AT - 40 * 60)), ..Now::default() }
}

/// What the news has heard since this morning: a few rises in the day, one in the station's night, and a fall.
fn hear() {
    for (ago, level) in [(20 * 3600, 30.0), (17 * 3600, 34.0), (9 * 3600, 33.0), (7 * 3600, 41.0), (3 * 3600, 48.0), (2 * 3600, 52.0), (40 * 60, 57.0), (20, 57.0)] {
        news::heard(AT - ago, level, Some(DISTILLING));
    }
}

type Make = Box<dyn Fn() -> Box<dyn Bump>>;

/// A group of pictures: its frames, each with the ms it's at (or the scene it is, for the main program).
struct Group {
    name: String,
    frames: Vec<(String, Vec<u8>)>,
}

/// `b`, played as the feed plays it, a picture every `every` ms from its start till it's over (or `most` ms): BGRA, the feed's size.
fn played(b: &mut Box<dyn Bump>, every: i64, most: i64, gpu: &mut Option<Box<super::gpu::Renderer>>) -> Vec<(String, Vec<u8>)> {
    let mut px = vec![0u8; SCREEN_W * SCREEN_H * 4];
    let mut out = Vec::new();
    let (mut ms, mut step) = (0, 0);
    while ms <= most {
        let drew = super::fine::drawing(Some(SET), || super::gpu::drawing_with(gpu, || bumps::graphics_within(80, || b.frame(step, &mut Canvas { w: SCREEN_W, h: SCREEN_H, px: &mut px }))));
        if drew.is_none() {
            break;
        }
        out.push((format!("{ms}"), px.clone()));
        step = every;
        ms += every;
    }
    out
}

/// What there is to look at, by group: each show (with what's ahead of it) and episode, each ad and the break, each bump, the
/// cards. The main program's apart (`mains`).
fn makes() -> Vec<(String, i64, Make)> {
    let mut out: Vec<(String, i64, Make)> = Vec::new();
    let now = now_at(57.0);
    let with = |now: &Now, f: fn(&Now) -> Box<dyn Bump>| -> Make {
        let now = now.clone();
        Box::new(move || f(&now))
    };
    // PTV NEWS: the regular edition, TANK WATCH, the premiere, the weather, and the flash with its alarm.
    out.push(("news".into(), 1000, with(&now, |n| news::news_as(n, Some(news::Edition::News)))));
    out.push(("news-watch".into(), 1000, with(&now_at(93.0), |n| news::news_as(n, Some(news::Edition::Watch)))));
    let draining = Now { empty_at: Some(AT + 14 * 60), moved: Some((false, AT - 120)), ..now_at(12.0) };
    out.push(("news-premiere".into(), 1000, with(&draining, |n| news::news_as(n, Some(news::Edition::Premiere)))));
    out.push(("news-weather".into(), 1000, with(&now, |n| news::weather_news(n).0)));
    out.push(("news-flash".into(), 400, with(&now, |n| Box::new(Alarm { words: Alert::Went.words(), ms: 0, drawn: None, then: news::news_flash(n) }))));
    // The shows with their cards ahead of them, and each episode.
    for name in ["metal", "unflushed"] {
        let now = now.clone();
        out.push((name.into(), 1000, Box::new(move || rated(name, show(name, &now).unwrap()))));
    }
    for i in 0..3 {
        let (a, b) = (now.clone(), now.clone());
        out.push((format!("crib{i}"), 1000, Box::new(move || if i == 0 { rated("crib", crib::every_episode(&a).remove(0)) } else { crib::every_episode(&a).remove(i) })));
        out.push((format!("throne{i}"), 1000, Box::new(move || if i == 0 { rated("throne", throne::every_episode(&b).remove(0)) } else { throne::every_episode(&b).remove(i) })));
    }
    // The ads, each, and a break as the clock has it.
    for ad in &ads::ADS {
        let now = now.clone();
        out.push((format!("ad-{}", ad.name), 750, Box::new(move || (ad.play)(&ads::Spot::of(&now)))));
    }
    out.push(("break".into(), 1000, with(&now, ads::pod)));
    // The bumps, the idents and the homages (their credits after them).
    for kind in bumps::Kind::ALL {
        let every = if kind.is_homage() { 600 } else { 400 };
        out.push((kind.name().into(), every, Box::new(move || Box::new(Playing::new(kind, 0.57)))));
    }
    out
}

/// The main program's base: the tank 57% and going up, the urine processor distilling, everything live.
fn base() -> Scene {
    let stats = Stats { waste: Some(81), drink: Some(67), processor: Some((DISTILLING, Span::Hours(5))), signal: Some(true), flush: Some(Flush::Ago(Span::Hours(3))), miles: None, clock: Some(15 * 60 + 25), spot: None };
    let live = OnAir { words: p::LIVE.t().into(), tone: Tone::Live, dot: true };
    Scene { level: 57.0, words: "57%".into(), bubbles: true, trend: Some(Trend::Up), onair: Some(live), stats, ..Scene::default() }
}

/// The main program's states, its graphics, the skater at a few moments and the sky's visitors, each a scene, by name.
fn mains() -> Vec<(&'static str, Vec<(String, Scene)>)> {
    let b = base();
    let card = |line: String| Card { kicker: None, line, bug: false };
    let lost = Scene { lost: true, bubbles: false, trend: None, onair: Some(OnAir { words: p::LOS.t().into(), tone: Tone::Lost, dot: false }), aside: look::Aside(Some(p::LOS_FOR.with(&[("time", &"2:10")]))), stats: Stats { signal: Some(false), ..b.stats.clone() }, ..b.clone() };
    let full = Scene { level: 92.0, words: "92%".into(), full: true, crossed: true, ..b.clone() };
    let up_next = Card { kicker: Some(p::UP_NEXT.t().into()), line: p::SHOW_THRONE.t().into(), bug: true };
    let named = |v: Vec<(&str, Scene)>| v.into_iter().map(|(n, s)| (n.to_string(), s)).collect::<Vec<_>>();
    vec![
        (
            "main-states",
            named(vec![
                ("idle", b.clone()),
                ("rise-drop1", Scene { drop: Some(1), ..b.clone() }),
                ("rise-drop4", Scene { drop: Some(4), bug: Bug { rise: Some(3), ..Bug::default() }, ..b.clone() }),
                ("rise-splash", Scene { drop: Some(5), level: 58.0, words: "58%".into(), ..b.clone() }),
                ("flush-start", Scene { level: 30.0, words: "30%".into(), trend: Some(Trend::Down), small: Some(p::FLAG_FLUSH.t().into()), bug: Bug { flush: Some(3), ..Bug::default() }, stats: Stats { flush: Some(Flush::Now), ..b.stats.clone() }, ..b.clone() }),
                ("flush-gone", Scene { level: 4.0, words: "4%".into(), trend: Some(Trend::Down), small: Some(p::FLAG_FLUSH.t().into()), bug: Bug { flush: Some(8), ..Bug::default() }, stats: Stats { flush: Some(Flush::Now), ..b.stats.clone() }, ..b.clone() }),
                ("draining", Scene { level: 23.0, words: "23%".into(), trend: Some(Trend::Down), lower: Some(card(p::EMPTY.with(&[("time", &"15:39")]))), stats: Stats { flush: Some(Flush::Empty(15 * 60 + 39)), spot: Some(Stat::Flush), ..b.stats.clone() }, ..b.clone() }),
                ("full", full.clone()),
                ("crossed", Scene { level: 88.0, words: "88%".into(), full: false, ..full.clone() }),
                ("los-slide", Scene { slide: Some([p::STANDBY_1.t().into(), p::STANDBY_2.t().into()]), ..b.clone() }),
                ("los-standby", Scene { lower: Some(card(p::STAND_BY.t().into())), ..lost.clone() }),
                ("off", Scene { words: p::OFF.t().into(), bar: Some(p::SEE_SETTINGS.t()), ..Scene::default() }),
                ("tour-water", Scene { fill: Fill::Water, level: 67.0, words: "67%".into(), small: Some(p::FLAG_DRINK.t().into()), trend: None, bubbles: false, ..b.clone() }),
                ("tour-waste", Scene { fill: Fill::Waste, level: 81.0, words: "81%".into(), small: Some(p::FLAG_WASTE.t().into()), trend: None, bubbles: false, ..b.clone() }),
                ("delay", Scene { onair: Some(OnAir { words: p::DELAY.t().into(), tone: Tone::Delay, dot: false }), ..b.clone() }),
            ]),
        ),
        (
            "main-package",
            named(vec![
                ("lower-waste", Scene { lower: Some(card(p::WASTE.with(&[("level", &81)]))), stats: Stats { spot: Some(Stat::Waste), ..b.stats.clone() }, ..b.clone() }),
                ("lower-drink", Scene { lower: Some(card(p::DRINK.with(&[("level", &67)]))), stats: Stats { spot: Some(Stat::Drink), ..b.stats.clone() }, ..b.clone() }),
                ("lower-processor", Scene { lower: Some(card(p::DISTILLING.with(&[("time", &"5H")]))), stats: Stats { spot: Some(Stat::Processor), ..b.stats.clone() }, ..b.clone() }),
                ("lower-flushed", Scene { lower: Some(card(p::FLUSHED_AGO.with(&[("time", &"3H")]))), stats: Stats { spot: Some(Stat::Flush), ..b.stats.clone() }, ..b.clone() }),
                ("lower-number-one", Scene { lower: Some(Card { kicker: Some(p::NUMBER_ONE.t().into()), line: p::FROM_ORBIT.t().into(), bug: false }), ..b.clone() }),
                ("lower-at", Scene { lower: Some(Card { kicker: Some(p::AT.with(&[("time", &"15:37")])), line: p::SHOW_NEWS.t().into(), bug: false }), ..b.clone() }),
                ("call-0", Scene { lower: Some(up_next.clone()), call: Some(0), ..b.clone() }),
                ("call-1", Scene { lower: Some(up_next.clone()), call: Some(1), ..b.clone() }),
                ("call-2", Scene { lower: Some(up_next.clone()), call: Some(2), ..b.clone() }),
                ("call-3", Scene { lower: Some(up_next.clone()), call: Some(3), ..b.clone() }),
                ("call-4", Scene { lower: Some(up_next.clone()), call: Some(4), ..b.clone() }),
                ("up-next", Scene { lower: Some(up_next.clone()), call: Some(look::CALL_FRAMES - 1), ..b.clone() }),
                ("rotation", Scene { credit: Some(super::ambient::rotation(Some(57.0), 0)), ..b.clone() }),
                ("rotation-2", Scene { credit: Some(super::ambient::rotation(Some(57.0), 1)), ..b.clone() }),
                ("brew", Scene { lower: Some(card(p::BREW.t().into())), ..b.clone() }),
                ("ufo-taken", Scene { ufo: Some(look::UFO_TAKEN + 1), lower: Some(card(p::UFO.t().into())), ..b.clone() }),
            ]),
        ),
        (
            "main-sky",
            named(vec![
                ("skater-20s", Scene { skate: super::skate::Moment { ms: 20_000, ..Default::default() }, ..b.clone() }),
                ("skater-40s", Scene { skate: super::skate::Moment { ms: 40_000, ..Default::default() }, ..b.clone() }),
                ("skater-60s", Scene { skate: super::skate::Moment { ms: 60_000, ..Default::default() }, ..b.clone() }),
                ("ufo-in", Scene { ufo: Some(3), ..b.clone() }),
                ("ufo-beam", Scene { ufo: Some(8), ..b.clone() }),
                ("pass", Scene { pass: Some(12), ..b.clone() }),
            ]),
        ),
        (
            "main-bug",
            named(vec![
                ("shine", Scene { bug: Bug { mv: Some((Move::Shine, 3)), ..Bug::default() }, ..b.clone() }),
                ("flip", Scene { bug: Bug { mv: Some((Move::Flip, 3)), ..Bug::default() }, ..b.clone() }),
                ("fill", Scene { bug: Bug { mv: Some((Move::Fill, 4)), ..Bug::default() }, ..b.clone() }),
                ("hop", Scene { bug: Bug { mv: Some((Move::Hop, 3)), ..Bug::default() }, ..b.clone() }),
                ("skins", Scene { bug: Bug { mv: Some((Move::Skins, 2)), ..Bug::default() }, ..b.clone() }),
                ("walk-off", Scene { bug: Bug { mv: Some((Move::WalkOff, 16)), ..Bug::default() }, ..full.clone() }),
                ("santa", Scene { bug: Bug { season: Some(look::Season::Santa), ..Bug::default() }, ..b.clone() }),
                ("back", Scene { bug: Bug { back: Some((1, false)), ..Bug::default() }, ..b.clone() }),
            ]),
        ),
    ]
}

/// The cards that come in over the main program: WE'LL BE RIGHT BACK over it frozen (and the tape's tracking after it), and the
/// tracking alone ahead of a bump.
fn fronts() -> Vec<(String, Front, i64)> {
    // As mod.rs's `right_back` freezes it: no lower third, his HUD dropped for the words.
    let frozen = Scene { skate: super::skate::Moment { bare: true, ..Default::default() }, ..base() };
    vec![("right-back".into(), Front::RightBack(frozen.clone()), 250), ("glitch".into(), Front::Glitch(base()), 33)]
}

/// Pictures, BGRA at the feed's size, half as big, two across and four down a page, on dark grey: PNG pages.
fn sheet(dir: &Path, name: &str, frames: &[(String, Vec<u8>)]) {
    let (tw, th, gap) = (SCREEN_W / 2, SCREEN_H / 2, 4);
    for (page, eight) in frames.chunks(8).enumerate() {
        let rows = eight.len().div_ceil(2);
        let (w, h) = (2 * tw + 3 * gap, rows * (th + gap) + gap);
        let mut out = vec![30u8; w * h * 3];
        for (k, (_, px)) in eight.iter().enumerate() {
            let (x0, y0) = (gap + (k % 2) * (tw + gap), gap + (k / 2) * (th + gap));
            for y in 0..th {
                for x in 0..tw {
                    let at = ((y0 + y) * w + x0 + x) * 3;
                    for c in 0..3 {
                        let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(dx, dy)| u32::from(px[((2 * y + dy) * SCREEN_W + 2 * x + dx) * 4 + 2 - c])).sum();
                        out[at + c] = (sum / 4) as u8;
                    }
                }
            }
        }
        png(&dir.join(format!("{name}-{page}.png")), w, h, &out);
    }
    let said: Vec<String> = frames.iter().enumerate().map(|(i, (at, _))| format!("{}-{}: {at}", i / 8, i % 8)).collect();
    std::fs::write(dir.join(format!("{name}.txt")), said.join("\n") + "\n").unwrap();
}

fn png(path: &Path, w: usize, h: usize, rgb: &[u8]) {
    let file = std::fs::File::create(path).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(rgb).unwrap();
}

/// A BGRA picture as RGB.
pub(super) fn rgb(px: &[u8]) -> Vec<u8> {
    px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]).collect()
}

/// A BGRA picture through the broadcast signal, back to square pixels, 640 by 480: RGB.
pub(super) fn through_signal(px: &[u8]) -> Vec<u8> {
    let mut s = crate::feed::signal::Signal::new();
    s.encode(px, &[Rect::new(0, 0, SCREEN_W, SCREEN_H)]);
    let r = s.raster();
    let (rw, rh) = (crate::feed::FEED_W, crate::feed::FEED_H);
    let mut out = Vec::with_capacity(SCREEN_W * SCREEN_H * 3);
    for y in 0..SCREEN_H.min(rh) {
        for x in 0..SCREEN_W {
            let fx = (x as f32 + 0.5) * rw as f32 / SCREEN_W as f32 - 0.5;
            let (x0, k) = (fx.floor().max(0.0) as usize, fx - fx.floor());
            let x1 = (x0 + 1).min(rw - 1);
            let at = |x: usize, c: usize| f32::from(r[(y * rw + x) * 4 + c]);
            out.extend([2, 1, 0].map(|c| (at(x0, c) * (1.0 - k) + at(x1, c) * k).round() as u8));
        }
    }
    out
}

/// The card's bottom line as it moves, for looking at: its foot, a picture every `PMS_PTV_STEP` ms (150), stacked, into
/// `PMS_PTV_SHEETS` as `bottom-line.png`; the flask distilling, and the lower third on it.
#[test]
#[ignore = "writes pictures somewhere to look at"]
fn bottom_line_moving() {
    let Some(dir) = std::env::var_os("PMS_PTV_SHEETS").map(PathBuf::from) else { return };
    std::fs::create_dir_all(&dir).unwrap();
    pin();
    let step: i64 = std::env::var("PMS_PTV_STEP").ok().and_then(|s| s.parse().ok()).unwrap_or(150);
    let from: i64 = std::env::var("PMS_PTV_FROM").ok().and_then(|s| s.parse().ok()).unwrap_or(4_800);
    let scene = Scene { stats: Stats { spot: Some(Stat::Processor), ..base().stats }, ..base() };
    let mut f = Feeder::new();
    let (y0, rows): (usize, usize) = (std::env::var("PMS_PTV_Y").ok().and_then(|s| s.parse().ok()).unwrap_or(SCREEN_H - 44), 44);
    if std::env::var_os("PMS_PTV_WHOLE").is_some() {
        f.draw(&Moment::Main(Box::new(scene.clone()), 3_600_000 * 400 + from));
        png(&dir.join("bottom-line-whole.png"), SCREEN_W, SCREEN_H, &rgb(f.pixels()));
    }
    let mut out = Vec::new();
    for k in 0..10 {
        f.draw(&Moment::Main(Box::new(scene.clone()), 3_600_000 * 400 + from + k * step));
        let rgb = rgb(f.pixels());
        out.extend_from_slice(&rgb[y0 * SCREEN_W * 3..(y0 + rows) * SCREEN_W * 3]);
        out.extend(std::iter::repeat_n(30u8, SCREEN_W * 3 * 3));
    }
    png(&dir.join("bottom-line.png"), SCREEN_W, out.len() / (SCREEN_W * 3), &out);
}

#[test]
#[ignore = "writes pictures somewhere to look at"]
fn ptv_contact_sheets() {
    let Some(dir) = std::env::var_os("PMS_PTV_SHEETS").map(PathBuf::from) else { return };
    let only: Vec<String> = std::env::var("PMS_PTV_ONLY").unwrap_or_default().split(',').filter(|s| !s.is_empty()).map(String::from).collect();
    let wanted = |name: &str| only.is_empty() || only.iter().any(|o| name.starts_with(o.as_str()));
    let (full, signal) = (std::env::var_os("PMS_PTV_FULL").is_some(), std::env::var_os("PMS_PTV_SIGNAL").is_some());
    std::fs::create_dir_all(&dir).unwrap();
    if full {
        std::fs::create_dir_all(dir.join("full")).unwrap();
    }
    if signal {
        std::fs::create_dir_all(dir.join("signal")).unwrap();
    }
    pin();
    hear();
    let mut gpu = std::env::var_os("PMS_PTV_GPU").map(|_| {
        let mut r = Box::new(super::gpu::renderer());
        if !r.warm() {
            r = Box::new(super::gpu::renderer_on(pms_draw::straight::warp().expect("WARP")));
        }
        r
    });
    let mut groups: Vec<Group> = Vec::new();
    for (name, every, make) in makes().into_iter().filter(|(n, ..)| wanted(n)) {
        let began = std::time::Instant::now();
        let frames = played(&mut make(), every, 120_000, &mut gpu);
        println!("{name}: {} frames, {:.1} s", frames.len(), began.elapsed().as_secs_f32());
        groups.push(Group { name, frames });
    }
    for (name, scenes) in mains().into_iter().filter(|(n, _)| wanted(n)) {
        let mut f = Feeder::new();
        let frames = scenes
            .into_iter()
            .map(|(what, scene)| {
                f.draw(&Moment::Main(Box::new(scene), AT * 1000));
                (what, f.pixels().to_vec())
            })
            .collect();
        groups.push(Group { name: name.into(), frames });
    }
    for (name, front, every) in fronts().into_iter().filter(|(n, ..)| wanted(n)) {
        // A bump coming in over it, as the set's clock has it: its frames till the bump's own begin, and one of the bump.
        let recipe = Arc::new(Recipe { due: Due::Bump(bumps::Kind::Tumble), now: now_at(57.0), alert: None, front, twin: Mutex::new(None), dealt: None });
        let mut f = Feeder::new();
        let mut frames = Vec::new();
        for ms in (0..).map(|k| k * every).take_while(|ms| *ms <= if name == "right-back" { 2500 } else { 200 }) {
            f.draw(&Moment::Bump { serial: 1, recipe: recipe.clone(), ms, set: SET });
            if frames.last().is_none_or(|(_, px): &(String, Vec<u8>)| px.as_slice() != f.pixels()) {
                frames.push((format!("{ms}"), f.pixels().to_vec()));
            }
        }
        groups.push(Group { name, frames });
    }
    // The cards ahead of the shows, alone: RATED P, and viewer discretion ahead of the metal show.
    if wanted("slate") {
        let mut frames = Vec::new();
        for (what, lines) in [("rated", vec![p::RATED_1.t(), p::RATED_2.t(), p::RATED_3.t()]), ("discretion", vec![p::DISCRETION_1.t(), p::DISCRETION_2.t(), p::DISCRETION_3.t(), p::DISCRETION_4.t()])] {
            let mut b = super::Slate::of(lines, 1000);
            frames.push((what.to_string(), played(&mut b, 500, 0, &mut gpu).remove(0).1));
        }
        groups.push(Group { name: "slate".into(), frames });
    }
    for g in &groups {
        sheet(&dir, &g.name, &g.frames);
        for (at, px) in &g.frames {
            if full {
                png(&dir.join("full").join(format!("{}-{at}.png", g.name)), SCREEN_W, SCREEN_H, &rgb(px));
            }
            if signal {
                png(&dir.join("signal").join(format!("{}-{at}.png", g.name)), SCREEN_W, SCREEN_H, &through_signal(px));
            }
        }
    }
    let all: usize = groups.iter().map(|g| g.frames.len()).sum();
    println!("{} groups, {all} frames", groups.len());
    unpin();
}

/// What the drawing for the feed costs the feeds' thread, each thing as it was (the set's drawing at the feed's size, which
/// is what the feed drew) and as it is now: this thread's cycles (`QueryThreadCycleTime`), the best of a few. Built optimized:
/// `cargo test --release -p pms --lib -- --ignored what_the_feeds_drawing_costs --nocapture --test-threads=1`.
#[test]
#[ignore = "measures"]
fn what_the_feeds_drawing_costs() {
    use super::bumps::{Rows, Sc};
    use pms_draw::solid::Background;
    let cycles = super::gpu::cycles;
    // The best of five, in M cycles.
    let best = |f: &mut dyn FnMut()| (0..5).map(|_| {
        let c = cycles();
        f();
        cycles() - c
    }).min().unwrap_or(0) as f64 / 1e6;
    let fine = |f: &mut dyn FnMut()| super::fine::drawing(Some(SET), || bumps::graphics_within(80, f));
    let report = |what: &str, was: f64, now: f64| println!("{what:34} {was:7.2} M cycles as it was, {now:7.2} now");
    pin();
    let sc = Sc::new(SCREEN_W, SCREEN_H);
    let rows = || Rows { px: vec![[60, 70, 90]; SCREEN_W * SCREEN_H], w: SCREEN_W as i64, h: SCREEN_H as i64 };
    // The sky, as solid paints it at twice the feed's size when the graphics card can't (its picture on the card: the graphics card's).
    let cam = sc.cam([0.0, 0.4, -3.0], [0.0, -0.2, 0.0], 50.0);
    let earth = Some(pms_draw::solid::norm([0.1, -0.9, 0.38]));
    let mut out = Vec::new();
    let was = best(&mut || {
        out.clear();
        bumps::sky(&cam, earth, 0.95).fill(sc.rw, sc.rh, &mut out);
    });
    let now = best(&mut || fine(&mut || {
        out.clear();
        bumps::sky(&cam, earth, 0.95).fill(sc.rw, sc.rh, &mut out);
    }));
    report("the sky with Earth (solid's)", was, now);
    let was = best(&mut || {
        out.clear();
        bumps::synthwave(&sc, 1.3).fill(sc.rw, sc.rh, &mut out);
    });
    let now = best(&mut || fine(&mut || {
        out.clear();
        bumps::synthwave(&sc, 1.3).fill(sc.rw, sc.rh, &mut out);
    }));
    report("the synthwave grid (solid's)", was, now);
    let was = best(&mut || {
        let _ = super::alarm("PEE ALERT", 3, SCREEN_W, SCREEN_H);
    });
    let now = best(&mut || fine(&mut || {
        let _ = super::alarm("PEE ALERT", 3, SCREEN_W, SCREEN_H);
    }));
    report("the alarm, a picture", was, now);
    let mut r = rows();
    let was = best(&mut || super::reel::porthole(&mut r, &sc, 0.9, [196, 198, 208]));
    let now = best(&mut || fine(&mut || super::reel::porthole(&mut r, &sc, 0.9, [196, 198, 208])));
    report("a porthole", was, now);
    let was = best(&mut || super::reel::stamp(&mut r, &sc, "BEFORE", [200, 32, 42], 1, 460, 320));
    let now = best(&mut || fine(&mut || super::reel::stamp(&mut r, &sc, "BEFORE", [200, 32, 42], 1, 460, 320)));
    report("a stamp (BEFORE)", was, now);
    let was = best(&mut || super::reel::bubble(&mut r, &sc, "OBJECTION!", 200, 20));
    let now = best(&mut || fine(&mut || super::reel::bubble(&mut r, &sc, "OBJECTION!", 200, 20)));
    report("a speech bubble", was, now);
    let was = best(&mut || (0..6).for_each(|i| super::reel::glint(&mut r, 100 + i * 70, 200, 30, [255, 250, 230])));
    let now = best(&mut || fine(&mut || (0..6).for_each(|i| super::reel::glint(&mut r, 100 + i * 70, 200, 30, [255, 250, 230]))));
    report("six glints", was, now);
    // The box over the news's shoulder: the tank's graphic in the TVs' dots, against the card's own, made afresh and then as kept.
    let scene = Scene { onair: None, ..base() };
    let was = best(&mut || {
        let _ = news::tank_picture(&scene, 240, 180, news::PANEL, 1.0);
    });
    let fresh = best(&mut || fine(&mut || {
        news::forget();
        let _ = news::tank_picture(&scene, 240, 180, news::PANEL, 1.0);
    }));
    let kept = best(&mut || fine(&mut || {
        let _ = news::tank_picture(&scene, 240, 180, news::PANEL, 1.0);
    }));
    report("the news's box, made afresh", was, fresh);
    report("the news's box, kept", was, kept);
    // The technical difficulties slide, the whole picture.
    let slide = Scene { slide: Some([p::STANDBY_1.t().into(), p::STANDBY_2.t().into()]), ..base() };
    let mut px = vec![0u8; SCREEN_W * SCREEN_H * 4];
    let was = best(&mut || super::glow::unpolished(|| fine(&mut || look::draw(&mut Canvas { w: SCREEN_W, h: SCREEN_H, px: &mut px }, &slide))));
    let now = best(&mut || fine(&mut || look::draw(&mut Canvas { w: SCREEN_W, h: SCREEN_H, px: &mut px }, &slide)));
    report("the technical difficulties slide", was, now);
    unpin();
}

/// The transitions (mograph.rs), frame by frame on both sides of each cut, as the card draws them (640 by 480) and as
/// a set does (128 by 96): each show's open into its first seconds, with its rating; a show back from its act break; the main
/// program back from a bump. PNGs in `PMS_PTV_CUTS`/<group>/<card|set>-<ms>.png, for looking at and for GIFs.
/// `cargo test --release -p pms --lib -- --ignored ptv_cuts --nocapture --test-threads=1`
#[test]
#[ignore = "writes pictures somewhere to look at"]
fn ptv_cuts() {
    let Some(dir) = std::env::var_os("PMS_PTV_CUTS").map(PathBuf::from) else { return };
    let only: Vec<String> = std::env::var("PMS_PTV_ONLY").unwrap_or_default().split(',').filter(|s| !s.is_empty()).map(String::from).collect();
    let wanted = |name: &str| only.is_empty() || only.iter().any(|o| name.starts_with(o.as_str()));
    pin();
    hear();
    let now = now_at(57.0);
    let mut gpu = std::env::var_os("PMS_PTV_GPU").map(|_| {
        let mut r = Box::new(super::gpu::renderer());
        if !r.warm() {
            r = Box::new(super::gpu::renderer_on(pms_draw::straight::warp().expect("WARP")));
        }
        r
    });
    const SET_SIZE: (usize, usize) = (128, 96);
    // A bump played on a canvas that had `before` on it, from `from` ms to `to`, a picture every `every`: at the card's size (fine,
    // title safe) and at a set's.
    let mut run = |name: &str, make: &dyn Fn() -> Box<dyn Bump>, before: &dyn Fn(usize, usize) -> Vec<u8>, (from, to, every): (i64, i64, i64)| {
        if !wanted(name) {
            return;
        }
        let out = dir.join(name);
        std::fs::create_dir_all(&out).unwrap();
        for (what, (w, h)) in [("card", (SCREEN_W, SCREEN_H)), ("set", SET_SIZE)] {
            let card = what == "card";
            let mut b = make();
            let mut px = before(w, h);
            let (mut ms, mut step, mut n) = (0, 0, 0);
            loop {
                let mut c = Canvas { w, h, px: &mut px };
                let drew = if card { super::fine::drawing(Some(SET), || super::gpu::drawing_with(&mut gpu, || bumps::graphics_within(80, || b.frame(step, &mut c)))) } else { b.frame(step, &mut c) };
                if drew.is_none() || ms > to {
                    break;
                }
                if ms >= from {
                    png(&out.join(format!("{what}-{ms:06}.png")), w, h, &rgb(&px));
                    n += 1;
                }
                step = every;
                ms += every;
            }
            println!("{name} {what}: {n} pictures");
        }
    };
    let main_at = |w: usize, h: usize| -> Vec<u8> {
        let mut px = vec![0u8; w * h * 4];
        let mut c = Canvas { w, h, px: &mut px };
        if (w, h) == (SCREEN_W, SCREEN_H) {
            super::fine::drawing(Some(SET), || look::draw_within(&mut c, &base(), (super::feed::TITLE.x, super::feed::TITLE.y, super::feed::TITLE.w, super::feed::TITLE.h)));
        } else {
            look::draw(&mut c, &base());
        }
        px
    };
    for name in ["throne", "crib", "unflushed", "metal", "news"] {
        let now = now.clone();
        let until = if name == "news" { 3_000 } else { 9_000 };
        run(&format!("open-{name}"), &move || rated(name, show(name, &now).unwrap()), &main_at, (0, until, 67));
    }
    {
        let now = now.clone();
        let ad = move || -> Box<dyn Bump> { super::Chain::of(vec![(ads::ADS[0].play)(&ads::Spot::of(&now)), super::mograph::Dressed::back(Some("throne"), throne::after_break(&now))]) };
        run("act-back", &ad, &main_at, (5_000, 13_000, 67));
    }
    // The main program back from a bump: an ident's last picture, PTV's bands pushing the main program in over it.
    if wanted("back-main") {
        let out = dir.join("back-main");
        std::fs::create_dir_all(&out).unwrap();
        let kind = bumps::Kind::Tumble;
        let frames = kind.frames();
        for (what, (w, h)) in [("card", (SCREEN_W, SCREEN_H)), ("set", SET_SIZE)] {
            let card = what == "card";
            let last: Vec<u8> = super::fine::drawing(if card { Some(SET) } else { None }, || {
                let draw = || bumps::picture(kind, frames - 1, w, h, 0.57);
                if card { bumps::graphics_within(80, draw) } else { draw() }
            })
            .iter()
            .flat_map(|c| [c[2], c[1], c[0], 255])
            .collect();
            png(&out.join(format!("{what}-0000-bump.png")), w, h, &rgb(&last));
            let mut f = Feeder::new();
            for (k, step) in (1..).zip((0..super::mograph::PUSH_STEPS).map(Some).chain([None])) {
                let scene = Scene { wipe: step, ..base() };
                let px = if card {
                    // The feed, as it is when its bump's just ended: the bump's last picture on its screen.
                    if step == Some(0) {
                        f.draw(&Moment::Bump { serial: 1, recipe: Arc::new(Recipe { due: Due::Bump(kind), now: now.clone(), alert: None, front: Front::Nothing, twin: Mutex::new(None), dealt: None }), ms: frames as i64 * 1000 / 15 - 10, set: SET });
                    }
                    f.draw(&Moment::Main(Box::new(scene), AT * 1000));
                    f.pixels().to_vec()
                } else {
                    let mut px = vec![0u8; w * h * 4];
                    let mut c = Canvas { w, h, px: &mut px };
                    look::draw(&mut c, &scene);
                    if let Some(s) = step {
                        super::mograph::push(&mut c, &last, super::mograph::push_at(s, 0.0), super::mograph::LIGHT);
                    }
                    px
                };
                png(&out.join(format!("{what}-{:04}.png", k * 67)), w, h, &rgb(&px));
            }
        }
    }
    unpin();
}

/// What the motion graphics cost the thread that draws them, a picture each, at the card's size (fine) and a set's: this
/// thread's cycles (`QueryThreadCycleTime`), the best of five. Built optimized:
/// `cargo test --release -p pms --lib -- --ignored what_the_motion_graphics_cost --nocapture --test-threads=1`.
#[test]
#[ignore = "measures"]
fn what_the_motion_graphics_cost() {
    let cycles = super::gpu::cycles;
    let best = |f: &mut dyn FnMut()| (0..5).map(|_| {
        let c = cycles();
        f();
        cycles() - c
    }).min().unwrap_or(0) as f64 / 1e6;
    pin();
    for (what, (w, h), fine) in [("card", (SCREEN_W, SCREEN_H), true), ("set 128x96", (128, 96), false), ("set 64x48", (64, 48), false)] {
        let on = |f: &mut dyn FnMut()| if fine { super::fine::drawing(Some(SET), || bumps::graphics_within(80, f)) } else { f() };
        let old = vec![90u8; w * h * 4];
        let mut px = vec![30u8; w * h * 4];
        let push = best(&mut || on(&mut || super::mograph::push(&mut Canvas { w, h, px: &mut px }, &old, 0.5, super::mograph::LIGHT)));
        let r = super::mograph::rating("throne").unwrap();
        let rating = best(&mut || on(&mut || super::mograph::rating_box(&mut Canvas { w, h, px: &mut px }, &r)));
        let title = super::mograph::title_lines("PIMP MY\nTHRONE");
        let card = best(&mut || on(&mut || {
            let _ = super::mograph::card_for_bench(w, h, &title, 1.0);
        }));
        let ground = best(&mut || on(&mut || {
            let _ = super::mograph::card_for_bench(w, h, &[], 1.0);
        }));
        println!("{what:12} push {push:6.2} M cycles, the rating {rating:6.2}, the open's card {card:6.2} (its ground and slab {ground:6.2})");
    }
    unpin();
}
