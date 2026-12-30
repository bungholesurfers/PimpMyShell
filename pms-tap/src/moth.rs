//! One Bug, as H$N sells it (pms's shop): a small moth that comes out of a TV, goes to whatever's brightest on the taskbar, which is the
//! busiest meter, and settles on it; and moves on when something else is. The pointer on what it's on sends it back into the TV. UI thread
//! only.
//!
//!   bug out <the TV's screen>     out it comes, or moves on, if there's somewhere brighter
//!   bug state                     `in` or `out`
//!   bug home | off                back into the TV | gone at once
//!
//! It's one picture, its poses side by side (pms-art's moth.rs draws it, the daemon puts it in PimpMyShell's data folder), in a frame a pose
//! wide that lies over the meters, as the crab's is (crab.rs). Each flight's worked out beforehand and handed to Windows' compositor as
//! keyframes, its wings' beat with it: nothing here runs while it flies, and nothing at all moves while it sits.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use pms_xaml::{ElementCompositionPreview, UIElement};
use windows::Foundation::{Rect, TimeSpan};
use windows::UI::Composition::{CompositionPropertySet, Compositor};
use windows_core::{HSTRING, Interface};

use crate::commands::R;
use crate::{Ctx, layout, meters};

/// Its picture's file, and how big one pose of it is shown, in DIPs.
const FILE: &str = "one-bug.png";
const WIDE: f32 = 14.0;
const TALL: f32 = 10.0;
/// How many poses there are: its wings', going round; then sat down, and sat down with them moved a little.
const POSES: f32 = 6.0;
const BEATS: f32 = 4.0;
const SITS: f32 = 4.0;
/// How long each of its wings' poses is, in seconds; and how fast it goes, in DIPs a second.
const BEAT: f32 = 0.034;
const FLIES: f32 = 95.0;
/// How many places a second of its way is worked out at.
const FINE: f32 = 14.0;

/// Where it is, its middle, in the taskbar window's DIPs, `at` seconds into a flight.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Key {
    at: f32,
    x: f32,
    y: f32,
}

/// A number from 0 to 1, always the same for the same `n` and `seed`.
fn chance(n: u32, seed: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B1) ^ seed.wrapping_mul(0x85EB_CA77);
    x = (x ^ x >> 15).wrapping_mul(0x2C1B_3C6D);
    x = (x ^ x >> 12).wrapping_mul(0x297A_2D39);
    (x ^ x >> 15) as f32 / u32::MAX as f32
}

/// The way from `from` to `to`, on a taskbar `floor` high: nowhere near straight, and `round` what it's come for a couple of times before it
/// settles there. Another way for each `seed`.
fn flight(from: (f32, f32), to: (f32, f32), floor: f32, round: bool, seed: u32) -> Vec<Key> {
    let far = (to.0 - from.0).hypot(to.1 - from.1);
    let secs = (far / FLIES).clamp(1.1, 7.0);
    let circles = if round { 1.5 } else { 0.0 };
    let all = secs + circles;
    let n = (all * FINE).ceil() as usize;
    let phase = |i: u32| chance(i, seed) * std::f32::consts::TAU;
    let wave = |t: f32, i: u32, per: f32| (t * std::f32::consts::TAU / per + phase(i)).sin();
    let way = if chance(9, seed) < 0.5 { -1.0 } else { 1.0 };
    let mut out: Vec<Key> = (0..=n)
        .map(|i| {
            let at = all * i as f32 / n as f32;
            let k = (at / secs).min(1.0);
            let on = k * k * (3.0 - 2.0 * k);
            // It strays the most half way, and not at all by the end of it.
            let strays = (k * std::f32::consts::PI).sin().max(0.0).sqrt();
            let (mut x, mut y) = (from.0 + (to.0 - from.0) * on, from.1 + (to.1 - from.1) * on);
            x += strays * (wave(at, 1, 0.83) * 9.0 + wave(at, 2, 0.37) * 4.0);
            y += strays * (wave(at, 3, 0.61) * 10.0 + wave(at, 4, 0.29) * 4.0);
            if round {
                // Round it, closer each time.
                let left = ((all - at) / (circles + secs * 0.25)).clamp(0.0, 1.0);
                let a = way * at * std::f32::consts::TAU / 0.75 + phase(5);
                let near = left * (1.0 - left) * 4.0;
                x += a.cos() * 11.0 * near;
                y += a.sin() * 7.0 * near;
            }
            Key { at, x, y: y.clamp(TALL / 2.0 + 1.0, (floor - TALL / 2.0).max(TALL)) }
        })
        .collect();
    // Exactly from where it was, to where it's going.
    if let Some(first) = out.first_mut() {
        (first.x, first.y) = from;
    }
    if let Some(last) = out.last_mut() {
        (last.x, last.y) = to;
    }
    out
}

/// Where it sits on what's at `at`: up on it, to one side, not over its number.
fn perch(at: Rect, floor: f32) -> (f32, f32) {
    let x = at.X + (at.Width * 0.78).max(at.Width - 16.0);
    (x, (at.Y + at.Height * 0.32).clamp(TALL / 2.0 + 1.0, (floor - TALL).max(TALL)))
}

/// The middle of a TV's picture, which is where it comes from.
fn inside(tv: Rect) -> (f32, f32) {
    (tv.X + tv.Width / 2.0, tv.Y + tv.Height / 2.0)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Doing {
    /// To meter `.0`, and on it.
    Going(usize),
    Sitting(usize),
    Home,
}

struct Out {
    host: UIElement,
    picture: UIElement,
    props: CompositionPropertySet,
    compositor: Compositor,
    source: String,
    way: Vec<Key>,
    began: Instant,
    doing: Doing,
    /// Where what it's on, or going to, was.
    on: Rect,
}

thread_local! {
    static OUT: RefCell<Option<Out>> = const { RefCell::new(None) };
}

/// Which flight it's on, of all there've been.
static TURN: AtomicU64 = AtomicU64::new(0);

fn w(e: windows_core::Error) -> String {
    e.message()
}

pub fn command(ctx: &Ctx, args: &[String]) -> R<String> {
    match args.first().map(String::as_str) {
        Some("out") => out(ctx, args.get(1).ok_or("missing <the TV's screen>")?),
        Some("state") => Ok(if OUT.with_borrow(Option::is_some) { "out" } else { "in" }.into()),
        Some("home") => {
            home();
            Ok("back it goes".into())
        }
        Some("off") => {
            gone();
            Ok("gone".into())
        }
        _ => Err("bug out|state|home|off".into()),
    }
}

fn floor() -> f32 {
    crate::lock(&layout::SNAPSHOT).height.max(32.0) - 1.0
}

fn seed() -> u32 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos() ^ d.as_secs() as u32)
}

/// Out of the TV called `source`, to the busiest meter; or from the one it's on, if that's another by now.
fn out(ctx: &Ctx, source: &str) -> R<String> {
    if crate::toast::is_shown() {
        return Err("a notification's up".into());
    }
    let brightest = meters::busiest().ok_or("there's no meter for it to go to")?;
    let moved = OUT.with_borrow_mut(|o| {
        let o = o.as_mut()?;
        Some(match o.doing {
            Doing::Sitting(i) if i != brightest => to_meter(o, brightest),
            _ => false,
        })
    });
    if let Some(moved) = moved {
        return Ok(if moved { "on it goes" } else { "it's where it was" }.into());
    }
    let tv = meters::screen_rect(source).ok_or("that TV isn't on the taskbar")?;
    let host = crate::stage::canvas()?;
    host.SetWidth(f64::from(WIDE)).map_err(w)?;
    host.SetHeight(f64::from(TALL)).map_err(w)?;
    host.SetIsHitTestVisible(false).map_err(w)?;
    let px = host.XamlRoot().or_else(|_| meters::root().ok_or_else(windows_core::Error::empty)).and_then(|r| r.RasterizationScale()).unwrap_or(1.0).max(0.5);
    let file = crate::data_dir().join(FILE);
    let picture: UIElement = crate::toast::picture(&file.to_string_lossy(), f64::from(WIDE * POSES), f64::from(TALL), crate::toast::Clip::None, px)?.cast().map_err(w)?;
    host.Children().map_err(w)?.Append(&picture).map_err(w)?;
    let host: UIElement = host.cast().map_err(w)?;
    crate::stage::stage(ctx)?.Children().map_err(w)?.Append(&host).map_err(w)?;
    let from = inside(tv);
    let made = (|| -> R<Out> {
        let v = ElementCompositionPreview::GetElementVisual(&host).map_err(w)?;
        let compositor = v.Compositor().map_err(w)?;
        v.SetClip(&compositor.CreateInsetClip().map_err(w)?).map_err(w)?;
        let props = compositor.CreatePropertySet().map_err(w)?;
        for (name, value) in [("X", from.0), ("Y", from.1), ("Beat", 0.0), ("Sat", 0.0)] {
            props.InsertScalar(&HSTRING::from(name), value).map_err(w)?;
        }
        let expression = |what: &str| -> R<_> {
            let e = compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(what)).map_err(w)?;
            e.SetReferenceParameter(&HSTRING::from("p"), &props).map_err(w)?;
            Ok(e)
        };
        let origin = crate::crab::origin(&host)?;
        ElementCompositionPreview::SetIsTranslationEnabled(&host, true).map_err(w)?;
        ElementCompositionPreview::SetIsTranslationEnabled(&picture, true).map_err(w)?;
        let px = px as f32;
        let at = expression(&format!("Vector3(Round((p.X - {}) * {px}) / {px}, Round((p.Y - {}) * {px}) / {px}, 0)", origin.0 + WIDE / 2.0, origin.1 + TALL / 2.0))?;
        v.StartAnimation(&HSTRING::from("Translation"), &at).map_err(w)?;
        let along = ElementCompositionPreview::GetElementVisual(&picture).map_err(w)?;
        along.StartAnimation(&HSTRING::from("Translation"), &expression(&format!("Vector3(-{WIDE} * (p.Sat > 0.5 ? {SITS} : Mod(Floor(p.Beat), {BEATS})), 0, 0)"))?).map_err(w)?;
        Ok(Out { host: host.clone(), picture: picture.clone(), props, compositor, source: source.to_string(), way: vec![Key { at: 0.0, x: from.0, y: from.1 }], began: Instant::now(), doing: Doing::Home, on: tv })
    })();
    match made {
        Ok(mut o) => {
            let there = to_meter(&mut o, brightest);
            OUT.set(Some(o));
            if !there {
                gone();
                return Err("that meter isn't there".into());
            }
            Ok(format!("out of {source}"))
        }
        Err(e) => {
            crate::crab::take_out(&host);
            Err(e)
        }
    }
}

impl Out {
    fn at(&self) -> (f32, f32) {
        let t = self.began.elapsed().as_secs_f32();
        let i = self.way.iter().position(|k| k.at > t).unwrap_or(self.way.len());
        let (a, b) = (self.way[i.max(1) - 1], self.way[i.min(self.way.len() - 1)]);
        let k = if b.at > a.at { ((t - a.at) / (b.at - a.at)).clamp(0.0, 1.0) } else { 1.0 };
        (a.x + (b.x - a.x) * k, a.y + (b.y - a.y) * k)
    }

    /// Off along `way`, `doing` that.
    fn fly(&mut self, way: Vec<Key>, doing: Doing) {
        let long = way.last().map_or(0.0, |k| k.at).max(0.05);
        let r = (|| -> R<()> {
            let linear = self.compositor.CreateLinearEasingFunction().map_err(w)?;
            let start = |name: &str, keys: &mut dyn Iterator<Item = (f32, f32)>| -> R<()> {
                let a = self.compositor.CreateScalarKeyFrameAnimation().map_err(w)?;
                for (at, value) in keys {
                    a.InsertKeyFrameWithEasingFunction((at / long).clamp(0.0, 1.0), value, &linear).map_err(w)?;
                }
                a.SetDuration(TimeSpan { Duration: (f64::from(long) * 1e7) as i64 }).map_err(w)?;
                self.props.StartAnimation(&HSTRING::from(name), &a).map_err(w)
            };
            self.props.InsertScalar(&HSTRING::from("Sat"), 0.0).map_err(w)?;
            start("X", &mut way.iter().map(|k| (k.at, k.x)))?;
            start("Y", &mut way.iter().map(|k| (k.at, k.y)))?;
            start("Beat", &mut [(0.0, 0.0), (long, (long / BEAT).round())].into_iter())
        })();
        if let Err(e) = r {
            crate::log(format!("something out on the taskbar: {e}"));
        }
        (self.way, self.began, self.doing) = (way, Instant::now(), doing);
        // The compositor's clock may be a little slow (crab.rs): it's sat down once it's there by that too.
        let turn = TURN.fetch_add(1, Ordering::Relaxed) + 1;
        let there = crate::later::after(Duration::from_secs_f32(long * 1.05 + 0.05), move || {
            meters::on_ui(move || {
                if TURN.load(Ordering::Relaxed) == turn {
                    arrived();
                }
            });
        });
        if !there {
            meters::on_ui(gone);
        }
    }
}

/// To meter `i`: whether there's such a meter.
fn to_meter(o: &mut Out, i: usize) -> bool {
    let Some(at) = meters::cell_rect(i) else { return false };
    o.on = at;
    let way = flight(o.at(), perch(at, floor()), floor(), true, seed());
    o.fly(way, Doing::Going(i));
    true
}

fn arrived() {
    let over = OUT.with_borrow_mut(|o| {
        let Some(o) = o.as_mut() else { return false };
        match o.doing {
            Doing::Home => true,
            Doing::Going(i) | Doing::Sitting(i) => {
                o.doing = Doing::Sitting(i);
                let _ = o.props.InsertScalar(&HSTRING::from("Sat"), 1.0);
                false
            }
        }
    });
    if over {
        gone();
    }
}

/// Back into the TV it came out of, or off, if that's gone.
fn home() {
    let lost = OUT.with_borrow_mut(|o| {
        let Some(o) = o.as_mut().filter(|o| o.doing != Doing::Home) else { return false };
        let Some(tv) = meters::screen_rect(&o.source) else { return true };
        let way = flight(o.at(), inside(tv), floor(), false, seed());
        o.fly(way, Doing::Home);
        false
    });
    if lost {
        gone();
    }
}

/// The pointer's come onto meter `i`: if that's the one it's on, it's off.
pub(crate) fn pointer_on(i: usize) {
    let its = OUT.try_with(|o| o.try_borrow().is_ok_and(|o| o.as_ref().is_some_and(|o| o.doing == Doing::Sitting(i)))).unwrap_or(false);
    if its {
        home();
    }
}

/// The meters have moved, perhaps: it goes after the one it was on.
pub(crate) fn follow() {
    let moved = |a: Rect, b: Rect| (a.X - b.X).abs() > 1.0 || (a.Width - b.Width).abs() > 1.0;
    let lost = OUT.with_borrow_mut(|o| {
        let Some(o) = o.as_mut() else { return false };
        match o.doing {
            Doing::Going(i) | Doing::Sitting(i) => match meters::cell_rect(i) {
                Some(now) if moved(now, o.on) => !to_meter(o, i),
                Some(_) => false,
                None => true,
            },
            Doing::Home => false,
        }
    });
    if lost {
        gone();
    }
}

/// It's in, or it isn't to be out: taken off the taskbar, and apart.
pub(crate) fn gone() {
    TURN.fetch_add(1, Ordering::Relaxed);
    let Some(o) = OUT.take() else { return };
    for of in [&o.host, &o.picture] {
        if let Ok(v) = ElementCompositionPreview::GetElementVisual(of) {
            let _ = v.StopAnimation(&HSTRING::from("Translation"));
        }
    }
    crate::crab::take_out(&o.host);
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLOOR: f32 = 47.0;

    /// It's never off the taskbar, never in two places at once, and always ends where it was going.
    #[test]
    fn it_gets_there_by_no_straight_way_and_never_leaves_the_taskbar() {
        for seed in 0..60 {
            for (from, to) in [((900.0, 24.0), (300.0, 16.0)), ((300.0, 16.0), (380.0, 20.0)), ((300.0, 16.0), (1700.0, 16.0))] {
                for round in [false, true] {
                    let way = flight(from, to, FLOOR, round, seed);
                    let (first, last) = (way[0], *way.last().unwrap());
                    assert_eq!(((first.x, first.y), (last.x, last.y)), (from, to));
                    assert!((1.0..9.0).contains(&last.at), "{}", last.at);
                    for t in way.windows(2) {
                        assert!(t[1].at > t[0].at);
                        let far = (t[1].x - t[0].x).hypot(t[1].y - t[0].y);
                        assert!(far < 40.0, "a jump of {far} in {:?}, seed {seed}", t);
                    }
                    assert!(way.iter().all(|k| k.y >= TALL / 2.0 && k.y <= FLOOR), "off the taskbar, seed {seed}");
                    let strays = way.iter().map(|k| (k.y - (from.1 + to.1) / 2.0).abs()).fold(0.0, f32::max);
                    assert!(strays > 4.0, "as the crow flies, seed {seed}");
                }
            }
        }
    }

    #[test]
    fn it_sits_on_a_meter_and_not_beside_it() {
        for at in [Rect { X: 420.0, Y: 3.0, Width: 60.0, Height: 42.0 }, Rect { X: 420.0, Y: 3.0, Width: 24.0, Height: 42.0 }] {
            let (x, y) = perch(at, FLOOR);
            assert!(x > at.X && x + 1.0 < at.X + at.Width && y > at.Y && y < at.Y + at.Height, "{x}, {y}");
        }
    }

    /// The picture that ships has as many poses as there are here, each the shape it's shown in.
    #[test]
    fn its_picture_has_every_pose() {
        let png = include_bytes!("../../assets/toast/one-bug.png");
        let info = png::Decoder::new(std::io::Cursor::new(&png[..])).read_info().unwrap().info().size();
        assert_eq!(info.0 as f32 / POSES / info.1 as f32, WIDE / TALL);
    }
}
