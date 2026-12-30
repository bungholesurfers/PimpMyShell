//! The crab gets out: the one who bounces round channel 3 climbs out of his TV, walks along the taskbar to whichever meter's busiest,
//! sits on it for a while (awake, asleep if there's nothing on, or hopping if it's hot), and goes home. The pointer on the meter he's
//! on frightens him home at a run. UI thread only.
//!
//! The meter reader that H$N sells (pms's shop/reader.rs) goes the same way about it, in a picture of his own: along the floor to each
//! meter there is, where he shines his torch at it and writes down what it says. The pointer doesn't frighten him: he lifts his hat.
//!
//!   crab out <the TV's screen> left|right <ms> [reader]
//!                       out he comes, in that long, by that side of the picture's bottom corner, where the TV last showed him
//!   crab read           what the reader wrote down, a line for each: the meter's name, and its percentage
//!   crab state          `in`, `out`, or `home <ms>`: on his way, and in the TV in that long
//!   crab home | off     home at a run | gone at once
//!
//! He's one picture, every pose of his side by side (pms-art's crab.rs draws it, the daemon puts it in PimpMyShell's data folder), in a
//! frame a pose wide that lies over the meters. Where he goes is worked out beforehand (`Walk`: where he is when, and in which pose), and
//! handed to Windows' compositor as keyframes, so that nothing here runs while he walks: one job on this thread at each end of it. His
//! legs go by how far he's gone, not by the clock, so his feet don't slide. The compositor's clock isn't this one, and can be a few percent
//! slow: so each walk ends with him standing still for longer than that (`catch_up`), and his jump back into the TV, which has to be in
//! time, is a walk of its own.
//!
//! He's built when he comes out and taken apart once he's in. A notification that takes the meters' place sends him off, and so does
//! whatever takes the meters down; and where they move under him, he goes after the one he was going to, or along with the one he's on.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use pms_xaml::{ElementCompositionPreview, UIElement};
use windows::Foundation::{Rect, TimeSpan};
use windows::UI::Composition::{CompositionPropertySet, Compositor};
use windows_core::{HSTRING, Interface};
use windows_numerics::Vector3;

use crate::commands::R;
use crate::{Ctx, layout, meters};

/// His picture's file, and how big one pose of it is shown, in DIPs.
const FILE: &str = "crab-walk.png";
const READERS_FILE: &str = "reader-walk.png";
const WIDE: f32 = 36.0;
const TALL: f32 = 24.0;
/// How many poses there are in it; and how much of a pose's height he takes up.
const POSES: f32 = 17.0;
const FILLS: f32 = 0.92;
/// How tall he is on a TV, of its picture's height, and how much wider than tall (pms's tv.rs draws him there).
const ON_A_SET: f32 = 0.4;
const SHAPE: f32 = 1.5;
/// How fast he goes, in DIPs a second: walking, climbing, and frightened; and how far one of the four steps of his legs takes him.
const WALKS: f32 = 48.0;
const CLIMBS: f32 = 26.0;
const RUNS: f32 = 210.0;
const STEP: f32 = 3.0;
/// How long he takes over the TV's edge, in seconds.
const JUMPS: f32 = 0.42;
/// A meter this busy is too hot to sit on, and one this quiet puts him to sleep.
const HOT: f64 = 0.7;
const DULL: f64 = 0.08;
/// The most meters he calls at; and the most the reader reads.
const CALLS: u32 = 2;
const READS: usize = 8;
/// How big the reader is in a TV, where nobody's seen him before: he comes from further off.
const FAR_OFF: f32 = 0.12;

/// Who's out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Who {
    Crab,
    Reader,
}

/// His poses, by where they are in the picture. The reader's has as many: his torch up where the crab's claws are out, his hat up where the
/// crab's startled, and the last two, writing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pose {
    /// Four steps each.
    Left = 0,
    Right = 4,
    Sits = 8,
    Shut = 9,
    LooksLeft = 10,
    LooksRight = 11,
    Open = 12,
    Closed = 13,
    Startled = 14,
    Snores = 15,
    SnoresOn = 16,
}

/// Which side of the TV he comes out by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    Left,
    Right,
}

/// Where he is: the middle of his feet, in the taskbar window's DIPs; how big, of his usual; and how far he's walked.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Spot {
    x: f32,
    y: f32,
    size: f32,
    gone: f32,
}

/// Where he is at a moment (seconds), and his pose from then to the next.
#[derive(Clone, Copy, Debug)]
struct Key {
    at: f32,
    spot: Spot,
    pose: Pose,
}

/// Where he goes, straight from each key to the next.
#[derive(Clone, Debug)]
struct Walk(Vec<Key>);

impl Walk {
    fn from(spot: Spot) -> Walk {
        Walk(vec![Key { at: 0.0, spot, pose: Pose::Sits }])
    }

    fn last(&self) -> Key {
        *self.0.last().expect("a walk has where it starts")
    }

    fn long(&self) -> f32 {
        self.last().at
    }

    /// On to `spot` over `secs`, in `pose`.
    fn then(&mut self, secs: f32, spot: Spot, pose: Pose) {
        let last = self.0.last_mut().expect("a walk has where it starts");
        last.pose = pose;
        let at = last.at + secs.max(0.001);
        self.0.push(Key { at, spot, pose });
    }

    /// He walks to `x`, `y`, at `speed`.
    fn go(&mut self, x: f32, y: f32, speed: f32) {
        let was = self.last();
        let far = (x - was.spot.x).hypot(y - was.spot.y);
        if far < 0.1 {
            return;
        }
        let pose = if x < was.spot.x { Pose::Left } else { Pose::Right };
        self.then(far / speed, Spot { x, y, gone: was.spot.gone + far, ..was.spot }, pose);
    }

    fn stay(&mut self, secs: f32, pose: Pose) {
        let spot = self.last().spot;
        self.then(secs, spot, pose);
    }

    /// He jumps to `x`, `y`, `high` above the straight line there, and is `size` when he lands.
    fn hop(&mut self, x: f32, y: f32, size: f32, high: f32, secs: f32, pose: Pose) {
        const PIECES: usize = 8;
        let was = self.last().spot;
        for i in 1..=PIECES {
            let t = i as f32 / PIECES as f32;
            let on = |a: f32, b: f32| a + (b - a) * t;
            self.then(secs / PIECES as f32, Spot { x: on(was.x, x), y: on(was.y, y) - high * 4.0 * t * (1.0 - t), size: on(was.size, size), ..was }, pose);
        }
    }

    /// Where he is `at` seconds in.
    fn at(&self, at: f32) -> Spot {
        let next = self.0.iter().position(|k| k.at > at);
        match next {
            Some(0) => self.0[0].spot,
            None => self.last().spot,
            Some(i) => {
                let (a, b) = (self.0[i - 1], self.0[i]);
                let t = (at - a.at) / (b.at - a.at);
                let on = |a: f32, b: f32| a + (b - a) * t;
                Spot { x: on(a.spot.x, b.spot.x), y: on(a.spot.y, b.spot.y), size: on(a.spot.size, b.spot.size), gone: on(a.spot.gone, b.spot.gone) }
            }
        }
    }
}

/// Still for long enough, at the end of a walk, for the compositor to have got him there.
fn catch_up(w: &mut Walk, pose: Pose) {
    w.stay(0.05 + w.long() * 0.06, pose);
}

/// Where he stands in the TV's picture as he leaves it, and is as he comes back: its bottom corner, as big as he is there.
fn in_the_set(tv: Rect, side: Side) -> Spot {
    let tall = tv.Height * ON_A_SET;
    let half = tall * SHAPE / 2.0;
    let x = match side {
        Side::Left => tv.X + half,
        Side::Right => tv.X + tv.Width - half,
    };
    Spot { x, y: tv.Y + tv.Height, size: tall / (TALL * FILLS), gone: 0.0 }
}

/// The same, whoever it is.
fn inside(who: Who, tv: Rect, side: Side) -> Spot {
    let spot = in_the_set(tv, side);
    if who == Who::Reader { Spot { y: tv.Y + tv.Height * 0.8, size: FAR_OFF, ..spot } } else { spot }
}

/// Where he stands beside the TV, on the taskbar's floor.
fn beside(tv: Rect, side: Side, floor: f32) -> (f32, f32) {
    match side {
        Side::Left => (tv.X - WIDE * 0.42, floor),
        Side::Right => (tv.X + tv.Width + WIDE * 0.42, floor),
    }
}

/// Where he sits on a meter: a little under half way down it, all of him on the taskbar.
fn perch(meter: Rect) -> (f32, f32) {
    (meter.X + meter.Width / 2.0, (meter.Y + meter.Height * 0.58).max(TALL + 1.0))
}

/// Out of the TV: a look at what's out there, and a jump.
fn comes_out(who: Who, tv: Rect, side: Side, floor: f32) -> Walk {
    let mut w = Walk::from(inside(who, tv, side));
    let looks = if side == Side::Left { Pose::LooksLeft } else { Pose::LooksRight };
    w.stay(0.35, looks);
    let (x, y) = beside(tv, side, floor);
    w.hop(x, y, 1.0, 9.0, JUMPS, Pose::Open);
    w.stay(0.7, looks);
    w.stay(0.5, Pose::Sits);
    w
}

/// Down to the floor from wherever he is, if he's up on something, and along it to `x`.
fn along(w: &mut Walk, x: f32, floor: f32, speed: f32) {
    let was = w.last().spot;
    if was.y < floor - 0.5 {
        // Down the side he's going to.
        let off = (x - was.x).clamp(-12.0, 12.0);
        w.go(was.x + off, floor, speed.max(CLIMBS));
    }
    w.go(x, floor, speed);
}

/// To the meter that's at `meter`, and up it.
fn goes_to(from: Spot, meter: Rect, floor: f32) -> Walk {
    let mut w = Walk::from(from);
    let (x, y) = perch(meter);
    let near = if from.x < x { x - 10.0 } else { x + 10.0 };
    along(&mut w, near, floor, WALKS);
    w.go(x, y, CLIMBS);
    catch_up(&mut w, Pose::Sits);
    w
}

/// What he does on it, `busy` as it is (0 to 1).
fn sits(at: Spot, busy: f64) -> Walk {
    let mut w = Walk::from(at);
    if busy >= HOT {
        // It's hot: from foot to foot, till he can't stand it.
        w.stay(0.4, Pose::Startled);
        for i in 0..20 {
            w.hop(at.x + if i % 2 == 0 { 3.0 } else { -3.0 }, at.y, 1.0, 4.0, 0.24, if i % 6 < 3 { Pose::Startled } else { Pose::Open });
        }
        return w;
    }
    let clack = |w: &mut Walk, times: usize| {
        for _ in 0..times {
            w.stay(0.13, Pose::Closed);
            w.stay(0.15, Pose::Open);
        }
    };
    w.stay(1.0, Pose::Sits);
    w.stay(0.14, Pose::Shut);
    w.stay(1.0, Pose::LooksLeft);
    w.stay(1.1, Pose::LooksRight);
    if busy <= DULL {
        // Nothing on.
        w.stay(0.9, Pose::Sits);
        w.stay(0.5, Pose::Shut);
        w.stay(0.5, Pose::Sits);
        w.stay(0.9, Pose::Shut);
        for _ in 0..7 {
            w.stay(1.0, Pose::Snores);
            w.stay(1.0, Pose::SnoresOn);
        }
        w.stay(0.4, Pose::Shut);
        w.stay(0.3, Pose::Startled);
        w.stay(0.8, Pose::Sits);
        return w;
    }
    clack(&mut w, 3);
    w.stay(1.4, Pose::Sits);
    w.stay(0.14, Pose::Shut);
    w.stay(0.9, Pose::Sits);
    clack(&mut w, 2);
    w.stay(1.2, Pose::LooksRight);
    w.stay(1.0, Pose::LooksLeft);
    w.stay(0.14, Pose::Shut);
    w.stay(1.0, Pose::Sits);
    w
}

/// The reader, along the floor to the meter that's at `meter`.
fn calls_at(from: Spot, meter: Rect, floor: f32) -> Walk {
    let mut w = Walk::from(from);
    along(&mut w, perch(meter).0, floor, WALKS);
    catch_up(&mut w, Pose::Sits);
    w
}

/// What he does there: a good look at it, and it's down.
fn reads(at: Spot) -> Walk {
    let mut w = Walk::from(at);
    w.stay(0.12, Pose::Sits);
    w.stay(0.55, Pose::Open);
    for _ in 0..3 {
        w.stay(0.13, Pose::Snores);
        w.stay(0.13, Pose::SnoresOn);
    }
    w.stay(0.15, Pose::Sits);
    w
}

/// Somebody's come to see what he's doing: his hat's off to them, and on with it.
fn lifts_his_hat(at: Spot) -> Walk {
    let mut w = Walk::from(at);
    w.stay(0.9, Pose::Startled);
    w.stay(0.3, Pose::Sits);
    w
}

/// Which meters he goes to, of those whose middles are at these places along the taskbar, and in what order: the ones on his side of the TV,
/// which is at `tv`, the nearest first; and then the ones on the other.
fn his_round(tv: f32, side: Side, meters: &[(usize, f32)]) -> Vec<usize> {
    let mut all = meters.to_vec();
    let his = |x: f32| (x > tv) == (side == Side::Right);
    all.sort_by(|a, b| his(b.1).cmp(&his(a.1)).then((a.1 - tv).abs().total_cmp(&(b.1 - tv).abs())));
    all.into_iter().map(|(i, _)| i).take(READS).collect()
}

/// Home, as far as the TV: at a walk, or frightened, at a run.
fn goes_home(from: Spot, tv: Rect, side: Side, floor: f32, frightened: bool) -> Walk {
    let mut w = Walk::from(from);
    if frightened {
        w.hop(from.x, from.y, from.size, 5.0, 0.26, Pose::Startled);
    }
    let (x, y) = beside(tv, side, floor);
    along(&mut w, x, y, if frightened { RUNS } else { WALKS });
    if frightened {
        catch_up(&mut w, Pose::Startled);
    } else {
        // One look back.
        catch_up(&mut w, if side == Side::Left { Pose::LooksLeft } else { Pose::LooksRight });
        w.stay(0.4, if side == Side::Left { Pose::LooksLeft } else { Pose::LooksRight });
        w.stay(0.3, Pose::Sits);
    }
    w
}

/// And into it, in `JUMPS` seconds.
fn jumps_in(who: Who, from: Spot, tv: Rect, side: Side) -> Walk {
    let mut w = Walk::from(from);
    let set = inside(who, tv, side);
    w.hop(set.x, set.y, set.size, 9.0, JUMPS, Pose::Open);
    w
}

/// What he's at.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Doing {
    /// Built, and still in the TV.
    Waiting,
    Coming,
    /// To meter `.0`, and on it.
    Going(usize),
    Sitting(usize),
    Home,
    JumpingIn,
}

struct Out {
    who: Who,
    /// The meters the reader hasn't got to yet; and whether he's lifted his hat to anybody at this one.
    round: Vec<usize>,
    greeted: bool,
    /// What holds him, in the stage, and his picture in it, which is moved along to the pose.
    host: UIElement,
    picture: UIElement,
    props: CompositionPropertySet,
    compositor: Compositor,
    source: String,
    side: Side,
    walk: Walk,
    began: Instant,
    /// How far the meter he's sitting on has taken him along since he set off on this walk.
    ride: f32,
    doing: Doing,
    /// How many meters he's called at.
    calls: u32,
    /// Where the TV and the meter were when his walk was worked out.
    tv: Rect,
    meter: Option<Rect>,
}

thread_local! {
    static OUT: RefCell<Option<Out>> = const { RefCell::new(None) };
    /// What the reader wrote down, the last time he was out.
    static READ: RefCell<Vec<(String, u32)>> = const { RefCell::new(Vec::new()) };
}

/// Which walk he's on, of all there've been: the end of one that was cut short lets the next be.
static TURN: AtomicU64 = AtomicU64::new(0);

fn w(e: windows_core::Error) -> String {
    e.message()
}

fn time(secs: f32) -> TimeSpan {
    TimeSpan { Duration: (f64::from(secs) * 1e7) as i64 }
}

pub fn command(ctx: &Ctx, args: &[String]) -> R<String> {
    let arg = |i: usize| args.get(i).map(String::as_str);
    match arg(0) {
        Some("out") => {
            let source = arg(1).ok_or("missing <the TV's screen>")?;
            let side = match arg(2) {
                Some("left") => Side::Left,
                Some("right") => Side::Right,
                _ => return Err("which side: left or right".into()),
            };
            let wait = arg(3).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0).min(60_000);
            let who = if arg(4) == Some("reader") { Who::Reader } else { Who::Crab };
            out(ctx, who, source, side, wait)
        }
        Some("read") => Ok(READ.with_borrow(|r| r.iter().map(|(name, n)| format!("{name} {n}")).collect::<Vec<_>>().join("\n"))),
        Some("state") => Ok(OUT.with_borrow(|o| match o {
            None => "in".to_string(),
            Some(o) if matches!(o.doing, Doing::Home | Doing::JumpingIn) => {
                let left = (o.walk.long() - o.began.elapsed().as_secs_f32()).max(0.0) + if o.doing == Doing::Home { JUMPS } else { 0.0 };
                format!("home {}", (left * 1000.0) as u64)
            }
            Some(_) => "out".to_string(),
        })),
        Some("home") => {
            home(true);
            Ok("home he goes".into())
        }
        Some("off") => {
            gone();
            Ok("gone".into())
        }
        _ => Err("crab out|state|read|home|off".into()),
    }
}

/// Builds him, and has him out in `wait` ms.
fn out(ctx: &Ctx, who: Who, source: &str, side: Side, wait: u64) -> R<String> {
    if crate::toast::is_shown() {
        return Err("a notification's up".into());
    }
    if OUT.with_borrow(|o| o.as_ref().is_some_and(|o| o.who != who)) {
        return Err("there's somebody out already".into());
    }
    let tv = meters::screen_rect(source).ok_or("that TV isn't on the taskbar")?;
    gone();
    if who == Who::Reader {
        READ.set(Vec::new());
    }
    let host = crate::stage::canvas()?;
    host.SetWidth(f64::from(WIDE)).map_err(w)?;
    host.SetHeight(f64::from(TALL)).map_err(w)?;
    host.SetOpacity(0.0).map_err(w)?;
    let px = host.XamlRoot().or_else(|_| meters::root().ok_or_else(windows_core::Error::empty)).and_then(|r| r.RasterizationScale()).unwrap_or(1.0).max(0.5);
    let file = crate::data_dir().join(if who == Who::Reader { READERS_FILE } else { FILE });
    let picture: UIElement = crate::toast::picture(&file.to_string_lossy(), f64::from(WIDE * POSES), f64::from(TALL), crate::toast::Clip::None, px)?.cast().map_err(w)?;
    host.Children().map_err(w)?.Append(&picture).map_err(w)?;
    let host: UIElement = host.cast().map_err(w)?;
    crate::stage::stage(ctx)?.Children().map_err(w)?.Append(&host).map_err(w)?;
    let made = (|| -> R<Out> {
        let v = ElementCompositionPreview::GetElementVisual(&host).map_err(w)?;
        let compositor = v.Compositor().map_err(w)?;
        // Only the pose that's in his frame.
        v.SetClip(&compositor.CreateInsetClip().map_err(w)?).map_err(w)?;
        v.SetCenterPoint(Vector3 { X: WIDE / 2.0, Y: TALL, Z: 0.0 }).map_err(w)?;
        let props = compositor.CreatePropertySet().map_err(w)?;
        let walk = Walk::from(inside(who, tv, side));
        for (name, value) in values(&walk.0[0]).into_iter().chain([("Ride", 0.0)]) {
            props.InsertScalar(&HSTRING::from(name), value).map_err(w)?;
        }
        let expression = |what: &str| -> R<_> {
            let e = compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(what)).map_err(w)?;
            e.SetReferenceParameter(&HSTRING::from("p"), &props).map_err(w)?;
            Ok(e)
        };
        let origin = origin(&host)?;
        ElementCompositionPreview::SetIsTranslationEnabled(&host, true).map_err(w)?;
        ElementCompositionPreview::SetIsTranslationEnabled(&picture, true).map_err(w)?;
        // On whole pixels, so that he's sharp wherever he stops.
        let px = px as f32;
        let at = expression(&format!("Vector3(Round((p.X + p.Ride - {}) * {px}) / {px}, Round((p.Y - {}) * {px}) / {px}, 0)", origin.0 + WIDE / 2.0, origin.1 + TALL))?;
        v.StartAnimation(&HSTRING::from("Translation"), &at).map_err(w)?;
        v.StartAnimation(&HSTRING::from("Scale"), &expression("Vector3(p.Size, p.Size, 1)")?).map_err(w)?;
        let along = ElementCompositionPreview::GetElementVisual(&picture).map_err(w)?;
        along.StartAnimation(&HSTRING::from("Translation"), &expression(&format!("Vector3(-{WIDE} * (p.Pose + p.Steps * Mod(Floor(p.Gone / {STEP}), 4)), 0, 0)"))?).map_err(w)?;
        Ok(Out { who, round: Vec::new(), greeted: false, host: host.clone(), picture: picture.clone(), props, compositor, source: source.to_string(), side, walk, began: Instant::now(), ride: 0.0, doing: Doing::Waiting, calls: 0, tv, meter: None })
    })();
    match made {
        Ok(o) => OUT.set(Some(o)),
        Err(e) => {
            take_out(&host);
            return Err(e);
        }
    }
    if !in_a_while(wait, comes) {
        gone();
        return Err("nothing to wait with".into());
    }
    Ok(format!("out of {source} in {wait} ms"))
}

/// Where the stage's corner is, in the taskbar window's DIPs: his places are the window's, his translation the stage's.
pub(crate) fn origin(host: &UIElement) -> R<(f32, f32)> {
    let stage: UIElement = host.cast::<pms_xaml::FrameworkElement>().and_then(|h| h.Parent()).and_then(|p| p.cast()).map_err(w)?;
    let r = layout::bounds(&stage, 0.0, 0.0)?;
    Ok((r.X, r.Y))
}

/// What the compositor's told of a key.
fn values(k: &Key) -> [(&'static str, f32); 6] {
    let steps = if matches!(k.pose, Pose::Left | Pose::Right) { 1.0 } else { 0.0 };
    [("X", k.spot.x), ("Y", k.spot.y), ("Size", k.spot.size), ("Gone", k.spot.gone), ("Pose", k.pose as u8 as f32), ("Steps", steps)]
}

/// Runs `job` on this thread in `ms`, unless he's on another walk by then. Whether it's to run.
fn in_a_while(ms: u64, job: fn()) -> bool {
    let turn = TURN.fetch_add(1, Ordering::Relaxed) + 1;
    crate::later::after(Duration::from_millis(ms), move || {
        meters::on_ui(move || {
            if TURN.load(Ordering::Relaxed) == turn {
                job();
            }
        });
    })
}

/// The floor he walks on: the taskbar's bottom, a hair up.
fn floor() -> f32 {
    crate::lock(&layout::SNAPSHOT).height.max(32.0) - 1.0
}

/// Sets him off on `walk`, `doing` that; the end of it is `arrived`'s.
fn set_off(o: &mut Out, walk: Walk, doing: Doing) {
    let long = walk.long().max(0.02);
    let r = (|| -> R<()> {
        // Where he'd been taken along to is where this walk begins.
        o.props.InsertScalar(&HSTRING::from("Ride"), 0.0).map_err(w)?;
        let linear = o.compositor.CreateLinearEasingFunction().map_err(w)?;
        for i in 0..6 {
            let a = o.compositor.CreateScalarKeyFrameAnimation().map_err(w)?;
            let name = values(&walk.0[0])[i].0;
            let mut was: Option<f32> = None;
            for k in &walk.0 {
                let (at, value) = ((k.at / long).clamp(0.0, 1.0), values(k)[i].1);
                // A pose is held till the next one; everything else goes evenly from one to the other.
                if i >= 4
                    && let Some(was) = was.filter(|was| *was != value)
                {
                    a.InsertKeyFrameWithEasingFunction((at - 1e-5).max(0.0), was, &linear).map_err(w)?;
                }
                a.InsertKeyFrameWithEasingFunction(at, value, &linear).map_err(w)?;
                was = Some(value);
            }
            a.SetDuration(time(long)).map_err(w)?;
            o.props.StartAnimation(&HSTRING::from(name), &a).map_err(w)?;
        }
        Ok(())
    })();
    if let Err(e) = r {
        crate::log(format!("the crab: {e}"));
    }
    (o.walk, o.began, o.ride, o.doing) = (walk, Instant::now(), 0.0, doing);
    if !in_a_while((long * 1000.0) as u64, arrived) {
        // Nobody'd say he'd got there.
        meters::on_ui(gone);
    }
}

impl Out {
    fn spot(&self) -> Spot {
        let spot = self.walk.at(self.began.elapsed().as_secs_f32());
        Spot { x: spot.x + self.ride, ..spot }
    }

    /// He's sitting on a meter that's now at `at`: he goes along with it.
    fn rides(&mut self, at: Rect) {
        let was = self.meter.replace(at).unwrap_or(at);
        self.ride += perch(at).0 - perch(was).0;
        let _ = self.props.InsertScalar(&HSTRING::from("Ride"), self.ride);
    }
}

/// Out of the TV.
fn comes() {
    OUT.with_borrow_mut(|o| {
        let Some(o) = o.as_mut() else { return };
        if let Some(tv) = meters::screen_rect(&o.source) {
            o.tv = tv;
        }
        let _ = o.host.SetOpacity(1.0);
        let walk = comes_out(o.who, o.tv, o.side, floor());
        if o.who == Who::Reader {
            o.round = his_round(o.tv.X + o.tv.Width / 2.0, o.side, &meters::readable());
        }
        set_off(o, walk, Doing::Coming);
    });
}

/// To meter `i`: whether there's such a meter to go to.
fn to_meter(o: &mut Out, i: usize) -> bool {
    let Some(at) = meters::cell_rect(i) else { return false };
    o.meter = Some(at);
    let walk = if o.who == Who::Reader { calls_at(o.spot(), at, floor()) } else { goes_to(o.spot(), at, floor()) };
    o.greeted = false;
    set_off(o, walk, Doing::Going(i));
    true
}

/// Home he goes: false if his TV's gone.
fn to_the_tv(o: &mut Out, frightened: bool) -> bool {
    let Some(tv) = meters::screen_rect(&o.source) else { return false };
    (o.tv, o.meter) = (tv, None);
    let walk = goes_home(o.spot(), tv, o.side, floor(), frightened);
    set_off(o, walk, Doing::Home);
    true
}

/// He's got to the end of his walk: what's next.
fn arrived() {
    let over = OUT.with_borrow_mut(|o| {
        let Some(o) = o.as_mut() else { return false };
        match o.doing {
            Doing::Waiting => false,
            Doing::JumpingIn => true,
            Doing::Home => {
                let walk = jumps_in(o.who, o.spot(), o.tv, o.side);
                set_off(o, walk, Doing::JumpingIn);
                false
            }
            Doing::Going(i) if o.who == Who::Reader => {
                if let Some(said) = meters::reading(i) {
                    READ.with_borrow_mut(|r| r.push(said));
                }
                let walk = reads(o.spot());
                set_off(o, walk, Doing::Sitting(i));
                false
            }
            Doing::Coming | Doing::Sitting(_) if o.who == Who::Reader => {
                // One that's gone since is one less.
                while !o.round.is_empty() {
                    let next = o.round.remove(0);
                    if to_meter(o, next) {
                        return false;
                    }
                }
                !to_the_tv(o, false)
            }
            Doing::Going(i) => {
                o.calls += 1;
                let walk = sits(o.spot(), meters::busy_of(i).unwrap_or(0.0));
                set_off(o, walk, Doing::Sitting(i));
                false
            }
            Doing::Coming | Doing::Sitting(_) => {
                let was = if let Doing::Sitting(i) = o.doing { Some(i) } else { None };
                let next = meters::busiest().filter(|i| Some(*i) != was && o.calls < CALLS);
                !(next.is_some_and(|i| to_meter(o, i)) || to_the_tv(o, false))
            }
        }
    });
    if over {
        gone();
    }
}

fn home(frightened: bool) {
    let lost = OUT.with_borrow_mut(|o| o.as_mut().is_some_and(|o| !matches!(o.doing, Doing::Home | Doing::JumpingIn) && !to_the_tv(o, frightened)));
    if lost {
        gone();
    }
}

/// The pointer's come onto meter `i`: if that's the one he's on, he's off. The reader's civil about it, once a meter.
pub(crate) fn pointer_on(i: usize) {
    let civil = OUT.try_with(|o| o.try_borrow_mut().is_ok_and(|mut o| o.as_mut().is_some_and(|o| {
        let his = o.who == Who::Reader;
        if his && o.doing == Doing::Sitting(i) && !std::mem::replace(&mut o.greeted, true) {
            let walk = lifts_his_hat(o.spot());
            set_off(o, walk, Doing::Sitting(i));
        }
        his
    }))).unwrap_or(false);
    if civil {
        return;
    }
    let his = OUT.try_with(|o| o.try_borrow().is_ok_and(|o| o.as_ref().is_some_and(|o| o.doing == Doing::Sitting(i)))).unwrap_or(false);
    if his {
        home(true);
    }
}

/// The meters have moved, perhaps: he goes after what he was going to, if that has, and along with what he's sitting on.
pub(crate) fn follow() {
    let moved = |a: Rect, b: Rect| (a.X - b.X).abs() > 1.0 || (a.Width - b.Width).abs() > 1.0;
    let lost = OUT.with_borrow_mut(|o| {
        let Some(o) = o.as_mut() else { return false };
        match o.doing {
            Doing::Waiting | Doing::Coming | Doing::JumpingIn => false,
            // One that's gone is no reason for the reader to go home: he's there till the end of this walk, and then on to the next.
            Doing::Going(i) | Doing::Sitting(i) if o.who == Who::Reader && meters::cell_rect(i).is_none() => false,
            Doing::Going(i) | Doing::Sitting(i) => match (meters::cell_rect(i), o.meter) {
                (Some(now), Some(was)) if moved(now, was) => {
                    if matches!(o.doing, Doing::Sitting(_)) {
                        o.rides(now);
                        return false;
                    }
                    !to_meter(o, i)
                }
                (Some(_), _) => false,
                (None, _) => !to_the_tv(o, false),
            },
            Doing::Home => match meters::screen_rect(&o.source) {
                Some(now) if moved(now, o.tv) => !to_the_tv(o, false),
                Some(_) => false,
                None => true,
            },
        }
    });
    if lost {
        gone();
    }
}

/// He's in, or he isn't to be out: taken off the taskbar, and apart.
pub(crate) fn gone() {
    TURN.fetch_add(1, Ordering::Relaxed);
    let Some(o) = OUT.take() else { return };
    for name in ["Translation", "Scale"] {
        if let Ok(v) = ElementCompositionPreview::GetElementVisual(&o.host) {
            let _ = v.StopAnimation(&HSTRING::from(name));
        }
    }
    if let Ok(v) = ElementCompositionPreview::GetElementVisual(&o.picture) {
        let _ = v.StopAnimation(&HSTRING::from("Translation"));
    }
    take_out(&o.host);
}

pub(crate) fn take_out(host: &UIElement) {
    crate::stage::unbuild(host);
    let r = (|| -> windows_core::Result<()> {
        let stage: pms_xaml::Panel = host.cast::<pms_xaml::FrameworkElement>()?.Parent()?.cast()?;
        let (children, mut at) = (stage.Children()?, 0);
        if children.IndexOf(host, &mut at)? {
            children.RemoveAt(at)?;
        }
        Ok(())
    })();
    if let Err(e) = r {
        crate::log(format!("taking what was out for a walk off the taskbar: {}", e.message()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TV: Rect = Rect { X: 800.0, Y: 0.0, Width: 64.0, Height: 48.0 };
    const METER: Rect = Rect { X: 420.0, Y: 3.0, Width: 60.0, Height: 42.0 };
    const FLOOR: f32 = 47.0;

    /// He never jumps from one place to another, is never off the taskbar's top or under its bottom, and never still while he walks.
    fn goes_well(w: &Walk) {
        for t in w.0.windows(2) {
            assert!(t[1].at > t[0].at, "{t:?}");
            let far = (t[1].spot.x - t[0].spot.x).hypot(t[1].spot.y - t[0].spot.y);
            assert!(far / (t[1].at - t[0].at) <= RUNS + 60.0, "too fast: {t:?}");
            if matches!(t[0].pose, Pose::Left | Pose::Right) {
                assert!(((t[1].spot.gone - t[0].spot.gone) - far).abs() < 0.01 && far > 0.0, "his feet slide: {t:?}");
            }
        }
        for i in 0..=400 {
            let s = w.at(w.long() * i as f32 / 400.0);
            assert!(s.y <= 48.0 && s.y - TALL * FILLS * s.size >= -0.5, "off the taskbar: {s:?}");
        }
    }

    #[test]
    fn he_goes_out_to_a_meter_and_home_without_a_jump() {
        for (side, meter) in [(Side::Left, METER), (Side::Right, Rect { X: 1200.0, ..METER })] {
            let out = comes_out(Who::Crab, TV, side, FLOOR);
            goes_well(&out);
            assert_eq!(out.0[0].spot, in_the_set(TV, side));
            let there = goes_to(out.last().spot, meter, FLOOR);
            goes_well(&there);
            assert_eq!((there.last().spot.x, there.last().spot.y), perch(meter));
            for busy in [0.0, 0.3, 0.9] {
                let on = sits(there.last().spot, busy);
                goes_well(&on);
                assert!((4.0..25.0).contains(&on.long()), "{busy}: {}", on.long());
                for frightened in [false, true] {
                    let back = goes_home(on.last().spot, TV, side, FLOOR, frightened);
                    goes_well(&back);
                    let into = jumps_in(Who::Crab, back.last().spot, TV, side);
                    goes_well(&into);
                    assert!((into.long() - JUMPS).abs() < 0.01);
                    let (end, set) = (into.last().spot, in_the_set(TV, side));
                    assert!((end.x - set.x).abs() < 0.01 && (end.y - set.y).abs() < 0.01 && (end.size - set.size).abs() < 0.01);
                    assert!(!frightened || back.long() < 4.0, "{}", back.long());
                }
            }
        }
    }

    #[test]
    fn he_sleeps_on_a_quiet_meter_and_hops_on_a_hot_one() {
        let at = Spot { x: 450.0, y: 27.0, size: 1.0, gone: 0.0 };
        let has = |busy: f64, pose: Pose| sits(at, busy).0.iter().any(|k| k.pose == pose);
        assert!(has(0.01, Pose::Snores) && !has(0.3, Pose::Snores) && !has(0.95, Pose::Snores));
        assert!(has(0.3, Pose::Closed) && !has(0.01, Pose::Closed));
        assert!(sits(at, 0.95).0.iter().any(|k| k.spot.y < at.y - 3.0), "hopping");
        assert!(sits(at, 0.3).0.iter().all(|k| k.spot.y == at.y));
    }

    /// A compositor whose clock's five percent slow has still got him where each walk ends by the time the next begins.
    #[test]
    fn he_stands_still_at_the_end_of_each_walk() {
        let there = goes_to(comes_out(Who::Crab, TV, Side::Left, FLOOR).last().spot, METER, FLOOR);
        for w in [&there, &goes_home(there.last().spot, TV, Side::Left, FLOOR, false), &goes_home(there.last().spot, TV, Side::Left, FLOOR, true)] {
            let (end, late) = (w.last().spot, w.at(w.long() * 0.95));
            assert!((end.x - late.x).abs() < 0.01 && (end.y - late.y).abs() < 0.01, "{late:?}, and then {end:?}");
        }
    }

    /// Cut short anywhere on his way, he goes on from where he is.
    #[test]
    fn he_can_be_turned_round_anywhere() {
        let w = goes_to(comes_out(Who::Crab, TV, Side::Left, FLOOR).last().spot, METER, FLOOR);
        for i in 0..20 {
            let here = w.at(w.long() * i as f32 / 20.0);
            let back = goes_home(here, TV, Side::Left, FLOOR, true);
            assert_eq!(back.0[0].spot, here);
            goes_well(&back);
        }
    }

    #[test]
    fn the_reader_goes_to_each_along_the_floor() {
        let out = comes_out(Who::Reader, TV, Side::Left, FLOOR);
        goes_well(&out);
        let there = calls_at(out.last().spot, METER, FLOOR);
        goes_well(&there);
        assert_eq!((there.last().spot.x, there.last().spot.y), (450.0, FLOOR));
        for w in [reads(there.last().spot), lifts_his_hat(there.last().spot)] {
            goes_well(&w);
            assert!((0.8..2.0).contains(&w.long()));
        }
        let back = goes_home(there.last().spot, TV, Side::Left, FLOOR, false);
        let into = jumps_in(Who::Reader, back.last().spot, TV, Side::Left);
        goes_well(&into);
        assert!(into.last().spot.size < 0.2, "as far off as he came from");
    }

    #[test]
    fn his_round_is_the_nearest_first_and_his_own_side_before_the_other() {
        let meters = [(0, 100.0), (1, 300.0), (3, 900.0), (4, 700.0), (7, 480.0)];
        assert_eq!(his_round(500.0, Side::Right, &meters), [4, 3, 7, 1, 0]);
        assert_eq!(his_round(500.0, Side::Left, &meters), [7, 1, 0, 4, 3]);
        let many: Vec<(usize, f32)> = (0..20).map(|i| (i, i as f32)).collect();
        assert_eq!(his_round(-1.0, Side::Right, &many).len(), READS);
    }

    /// The picture that ships has as many poses as there are here, each the shape he's shown in.
    #[test]
    fn his_picture_has_every_pose() {
        for png in [&include_bytes!("../../assets/toast/crab-walk.png")[..], include_bytes!("../../assets/toast/reader-walk.png")] {
            let info = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap().info().size();
            assert_eq!(info.0 as f32 / POSES / info.1 as f32, WIDE / TALL);
        }
        assert_eq!(Pose::SnoresOn as u8 as f32 + 1.0, POSES);
    }
}
