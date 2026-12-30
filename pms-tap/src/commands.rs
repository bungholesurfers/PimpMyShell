//! Command interpreter. Runs on the pipe thread; anything touching XAML hops to the UI thread.

use std::fmt::Write as _;
use std::mem::transmute_copy;

use windows_core::{BSTR, HSTRING, PCWSTR};

use crate::xamlom::*;
use crate::{Ctx, TREE, dfs_order, lock, props, render_tree, run_on_ui};

const HELP: &str = r#"commands:
  ping                              is anybody home
  tree [elem]                       mirrored visual tree (optionally just a subtree)
  find <elem>                       list elements matching a selector
  props <target> [filter]           effective property values (non-default unless filtered)
  set <target> <Prop> <value> [Type]
                                    create a value from a string and assign it; Type defaults to
                                    the property's current value type. value `ref:0x..` assigns
                                    an existing object handle instead.
  clear <target> <Prop>             reset to the styled/default value
  new <Type> [value]                create an object, prints its handle
  add <parent> <child> [index]      insert child (handle or selector) into a collection; a panel
                                    means its Children. index defaults to the end.
  remove <parent> <index>           remove the collection's (or panel's) child at index
  detach                            unsubscribe and go inert (`pms inject` does this for you)
  status                            `tap=<copy id> build=<DLL hash> taskbar=<BackgroundFill handle|none>
                                    backdrop=.. alert=.. meters=N toast=.. dressed=yes|no looking=<n>`; the daemon
                                    re-applies when tap/taskbar change, or dressed=no (the TAP took it
                                    all down, the daemon gone quiet), and swaps in its own TAP when build
                                    differs
  reset                             remove everything PimpMyShell added (backdrop, alert, meters,
                                    toasts, tooltips, ripple, button glows); stop layout tracking
  batch "<cmd>" "<cmd>" ..          run them all in one UI-thread job (one layout pass)
  theme light|dark                  the shell's mode; our ink follows it
  pace <fps>                        frame rate of the long-running animations; 0 = smooth
  lang <code>                       the language what's on screen says (en_US, en_RN, ...)
  dwm hostbackdrop on|off           the taskbar windows' DWM host backdrop brush

  pimpbox show [<tv>] | hide        the remote over the TV called <tv> (TV), and the PIMPBOX card beside it on channel 304,
                                    without the pointer; until hidden, or the pointer's been on the TV and left
  pimpbox open|close program|game   the card's drop-downs, as if clicked; `hot program|game <n>` the pointer on line n (0
                                    the first) of an open list, `pick program|game <n>` a click on it; `green|plastic` the
                                    card's colors; `state` how they are
  pimper show <tv> | hide           the Media Pimper's card over the TV called <tv>, playing its channel's feed (THC's or
                                    P&D's), without the pointer, until hidden; `play|pause|stop` its keys (`thc` is the same)
  pimper window <tv>                the same in a window of its own, as its pin has it: until it's closed
  remote at <x> <y> <tv>            the TV's remote at that point of the screen, for as long as the pointer's on it
  remote show [<tv>] | hide         the remote over the TV called <tv> (TV), with the card that goes with its channel, without the pointer
  motif show [<tv>] | hide          the remote over the TV called <tv> (TV), on channel 5 (asked for, if it isn't), and THC's
                                    card beside it, without the pointer; `press` its crash key (pressed and let go of on it),
                                    `arm|disarm` it pressed or not, `state` what it says

  alert broad <#AARRGGBB> [ms] [low] [high]
                                    wash the whole taskbar (below meters and buttons) in a color
                                    breathing between low and high opacity; ms 0 = steady.
                                    (`alert <#AARRGGBB> ..` without `broad` works too.)
  alert local                       shrink the wash into a pill around the mic label
  alert level <0..1> [tide 0..1]    mic loudness: flicker (and tide) strength
  alert muted 0|1 | alert off | alert status

  buttonglow start <#color> <hover> <press> <open> <hover_ms> <press_ms> <hover_radius> <press_radius>
  buttonglow apps <hover> <press> <hover_ms> <press_ms> <hover_radius> <press_radius>
  buttonglow off                    glows behind Start and the app buttons (opacities 0..1, DIPs)

  toast show [id=<n>] ms=<n> [title= body= app= attribution= icon= logo= circle=1 image=
             b=<label>.. progress=<0..1>]
                                    slide the tray away and show a notification card in its
                                    place, counting down over ms; while cards show, a new one goes
                                    on top of them (a deck). Normally driven by the daemon.
  toast front id=<n> ms=<n>         the card that came forward (its predecessor was clicked or
                                    swiped away)
                                    counts down over ms
  toast drop id=<n> [ms=<n>]        take a card away; the next front one counts down over ms
  toast hide | status
  toast events                      clicks and swipes since last asked, one per line:
                                    <id> open | <id> action <i> | <id> close | <id> swipe

  backdrop on|off|status            swap the stock acrylic for PimpMyShell's composition backdrop
  backdrop tint <#AARRGGBB>         tint over the blurred backdrop (alpha = opacity)
  backdrop grain <0..1>             grain strength; 0 is off
  backdrop layer <#AARRGGBB>        solid color on our layer (between tint and grain)
  backdrop pulse <#AARRGGBB> [ms] [low] | pulse off
                                    breathe the layer's opacity between low and 1
  backdrop gaps <#AARRGGBB> | gaps off
                                    paint the free space between buttons; follows layout live

  meters add label=.. style=history|bar|pie|cores|engines|bars|devices color=#.. [colors=#..,#..]
             [max=N] [wide=..] ..   add a meter cell (all its key=value fields: pms-tap/src/meters.rs)
  meters push <i> <text> [<v> ..]   one sample for meter i
  meters sep | presence <i> on|off | height compact|tall|full [<bars>] | mic <apps>|off | micmute 0|1
  meters bars <i> <name>.. | gpustate <i> .. | tip|bartips|devtips <i> <text>..   (tooltips)
  meters toptips on|off | tops <n> <head> <rows> <note> <head> <rows> <note>
                                    who's using it, above a built-in meter's tooltip
  looking                           what the pointer's rested on for that: `looking <n> <meter> <bar|-> <device|->`
  meters clear|off | status         (normally driven by the daemon, from pms.toml)

  crab out <tv> left|right <ms>     channel 3's crab climbs out of the TV called <tv>, in that long, and calls on the busiest
                                    meter; `state` whether he's `in`, `out` or `home <ms>` (on his way), `home` sends him home
                                    at a run, `off` he's gone (normally driven by the daemon)
  bug out <tv>                      a moth comes out of the TV called <tv> and settles on the busiest meter, or moves on to
                                    it; `state` whether it's `in` or `out`, `home` sends it back, `off` it's gone (the same)
  places                            where each screen's picture is, in the screen's pixels: a line each,
                                    `<left> <top> <width> <height> <source>` (Twaterama flies them from there)
  layout                            button bounds + free intervals (DIPs, taskbar-relative);
                                    starts live tracking. `layout stop` ends it.
                                    (`pms layout watch` re-prints on every change)

selectors:
  elem    = Name | Type#Name | Type | 0xHANDLE, optional `:N` for the Nth match (tree order).
            Type may be a suffix: Rectangle#BackgroundFill, TaskListButton:2
  target  = elem[/Prop[/Prop..]]   follows object-valued properties, e.g. BackgroundFill/Fill
"#;

pub(crate) type R<T> = Result<T, String>;

pub fn execute(line: &str) -> String {
    /// What's worth a line in the log: most of this runs on the taskbar's own thread, and this long is a stutter you can see.
    const SLOW: std::time::Duration = std::time::Duration::from_millis(100);
    let args = crate::ipc::tokenize(line);
    let began = std::time::Instant::now();
    let result = std::panic::catch_unwind(|| dispatch(&args)).unwrap_or_else(|_| Err("command panicked".into()));
    // What only looks, or takes it all down, doesn't dress the taskbar; anything else may have (`DRESSED`).
    const LOOKS: [&str; 14] = ["crab", "bug", "help", "?", "ping", "status", "tree", "find", "props", "layout", "detach", "reset", "looking", "places"];
    if args.first().is_some_and(|c| !LOOKS.contains(&c.as_str())) {
        crate::DRESSED.store(true, std::sync::atomic::Ordering::Release);
    }
    if began.elapsed() >= SLOW {
        // What's out on the taskbar may have been bought, and that isn't said in the logs.
        let out = args.first().is_some_and(|c| ["crab", "bug", "pixel"].contains(&c.as_str()));
        let what = if out { "for something out on the taskbar".into() } else { format!("`{}`", line.chars().take(48).collect::<String>()) };
        crate::log(format!("slow command: {what} took {} ms", began.elapsed().as_millis()));
    }
    match result {
        Ok(s) => s,
        Err(e) => format!("error: {e}"),
    }
}

fn arg<'a>(args: &'a [String], i: usize, what: &str) -> R<&'a str> {
    args.get(i).map(String::as_str).ok_or_else(|| format!("missing <{what}>"))
}

fn dispatch(args: &[String]) -> R<String> {
    let Some(cmd) = args.first() else { return Ok(String::new()) };
    let rest = &args[1..];
    let owned = |i: usize, what: &str| arg(rest, i, what).map(str::to_string);
    match cmd.as_str() {
        "help" | "?" => Ok(HELP.into()),
        "ping" => Ok(format!("pong from explorer pid {}", std::process::id())),
        "detach" => crate::detach(),
        "status" => status(),
        // looking: what the pointer's resting on, for who's using it (tooltip.rs); answered here, with no hop to the UI thread.
        "looking" => Ok(crate::tooltip::looking()),
        // remote at <x> <y> <tv>: a TV's remote where the pointer is, away from the taskbar, as Twaterama asks for it; remote show [<tv>], over
        // the TV, without the pointer; remote hide.
        "remote" => match (rest.first().map(String::as_str), rest.get(1).and_then(|x| x.parse().ok()), rest.get(2).and_then(|y| y.parse().ok()), rest.get(3)) {
            (Some("at"), Some(x), Some(y), Some(tv)) => {
                let tv = tv.clone();
                crate::run_on_ui(move |_| crate::remote::show_at(&tv, x, y))?.map(|()| String::new())
            }
            (Some("show"), ..) => {
                let tv = rest.get(1).cloned().unwrap_or_else(|| "TV".into());
                crate::run_on_ui(move |_| crate::remote::show_by_hand(&tv))?.map(|()| String::new())
            }
            (Some("hide"), ..) => crate::run_on_ui(|_| crate::remote::close()).map(|()| String::new()),
            _ => Err("remote at <x> <y> <tv> | show [<tv>] | hide".into()),
        },
        // pimper ...: the Media Pimper's card, THC's and P&D's feed, without the pointer (pimper.rs); `thc`, as it was first.
        "pimper" | "thc" => crate::pimper::command(rest),
        // pimpbox ...: the PIMPBOX card and its drop-downs, without the pointer (pimpbox.rs).
        "pimpbox" => crate::pimpbox::command(rest),
        // motif ...: THC's card and its crash key, without the pointer (motif.rs).
        "motif" => crate::motif::command(rest),
        // pgo-dump: an instrumented build (cargo xtask pgo) writes what it recorded so far.
        #[cfg(pms_pgo)]
        "pgo-dump" => {
            unsafe extern "C" {
                fn __llvm_profile_write_file() -> i32;
            }
            Ok(format!("pgo-dump: {}", unsafe { __llvm_profile_write_file() }))
        }
        // buttonglow start ..| apps ..| off: glows behind Start and the app buttons (glow.rs).
        "buttonglow" => {
            let rest = rest.to_vec();
            ui(move |ctx| crate::glow::command(ctx, &rest))
        }
        // pace <fps>: the long-running animations' frame rate (pace.rs).
        "pace" => crate::pace::command(rest),
        // lang <code>: what's on screen is said in that language (said.rs).
        "lang" => crate::said::command(rest),
        // theme light|dark: the shell's mode; our ink follows it.
        "theme" => {
            let light = rest.first().map(String::as_str) == Some("light");
            crate::LIGHT.store(light, std::sync::atomic::Ordering::Relaxed);
            ui(crate::meters::retheme)
        }
        // batch "<command>" "<command>" ..: one UI-thread job (one layout pass) for all of them.
        "batch" => {
            let subs = rest.to_vec();
            run_on_ui(move |_| subs.iter().map(|s| execute(s)).filter(|r| !r.is_empty()).collect::<Vec<_>>().join("
"))
        }
        "reset" => run_on_ui(crate::reset).map(|s| format!("reset; {s}")),
        // crab out ..| state | home | off: channel 3's crab, out for a walk (crab.rs).
        "crab" => {
            let rest = rest.to_vec();
            ui(move |ctx| crate::crab::command(ctx, &rest))
        }
        // pixel on | off: the one that's stuck (pixel.rs).
        "pixel" => {
            let rest = rest.to_vec();
            ui(move |ctx| crate::pixel::command(ctx, &rest))
        }
        // bug out <tv> | state | home | off: the moth that H$N sells (moth.rs).
        "bug" => {
            let rest = rest.to_vec();
            ui(move |ctx| crate::moth::command(ctx, &rest))
        }
        // places: where each screen's picture is on the screen (screen.rs).
        "places" => run_on_ui(|_| crate::screen::places()).and_then(|r| r),
        "alert" => {
            let rest = rest.to_vec();
            ui(move |ctx| crate::alert::command(ctx, &rest))
        }
        "toast" if rest.first().map(String::as_str) == Some("events") => Ok(crate::toast::drain_events()),
        "toast" => {
            let rest = rest.to_vec();
            ui(move |ctx| crate::toast::command(ctx, &rest))
        }
        "dwm" => crate::dwm::command(rest),
        "meters" => {
            let rest = rest.to_vec();
            ui(move |ctx| crate::meters::command(ctx, &rest))
        }
        "layout" => {
            let rest = rest.to_vec();
            ui(move |ctx| crate::layout::command(ctx, &rest))
        }
        "backdrop" => {
            let rest = rest.to_vec();
            ui(move |ctx| crate::backdrop::command(ctx, &rest))
        }
        "tree" => {
            let root = rest.first().map(|s| resolve_elem(s)).transpose()?;
            Ok(render_tree(root))
        }
        "find" => find(arg(rest, 0, "elem")?),
        "props" => {
            let target = owned(0, "target")?;
            let filter = rest.get(1).cloned();
            ui(move |ctx| {
                let h = resolve_target(ctx, &target)?;
                let body = props::dump(&ctx.service, h, filter.as_deref()).map_err(|e| e.to_string())?;
                Ok(format!("{target} [{h:#x}]\n{body}"))
            })
        }
        "set" => {
            let (target, prop, value) = (owned(0, "target")?, owned(1, "Prop")?, owned(2, "value")?);
            let ty = rest.get(3).cloned();
            ui(move |ctx| {
                let h = resolve_target(ctx, &target)?;
                let index = prop_index(ctx, h, &prop)?;
                let value_handle = match value.strip_prefix("ref:") {
                    Some(r) => parse_handle(r)?,
                    None => {
                        let ty = match ty {
                            Some(t) => t,
                            None => infer_type(ctx, h, &prop)?,
                        };
                        create_instance(ctx, &ty, &value)?
                    }
                };
                hr(unsafe { ctx.service.SetProperty(h, value_handle, index) }, "SetProperty")?;
                Ok(format!("{target}.{prop} = {value}"))
            })
        }
        "clear" => {
            let (target, prop) = (owned(0, "target")?, owned(1, "Prop")?);
            ui(move |ctx| {
                let h = resolve_target(ctx, &target)?;
                let index = prop_index(ctx, h, &prop)?;
                hr(unsafe { ctx.service.ClearProperty(h, index) }, "ClearProperty")?;
                Ok(format!("{target}.{prop} cleared"))
            })
        }
        "new" => {
            let ty = owned(0, "Type")?;
            let value = rest.get(1).cloned().unwrap_or_default();
            ui(move |ctx| Ok(format!("{:#x}", create_instance(ctx, &ty, &value)?)))
        }
        "add" => {
            let (parent, child) = (owned(0, "parent")?, owned(1, "child")?);
            let index = rest.get(2).map(|i| i.parse::<u32>().map_err(|e| e.to_string())).transpose()?;
            ui(move |ctx| {
                let p = children_of(ctx, resolve_target(ctx, &parent)?)?;
                let c = resolve_target(ctx, &child)?;
                let index = match index {
                    Some(i) => i,
                    None => collection_count(ctx, p)?,
                };
                hr(unsafe { ctx.service.AddChild(p, c, index) }, "AddChild")?;
                Ok(format!("added {c:#x} to {p:#x} at {index}"))
            })
        }
        "remove" => {
            let parent = owned(0, "parent")?;
            let index: u32 = arg(rest, 1, "index")?.parse().map_err(|e: std::num::ParseIntError| e.to_string())?;
            ui(move |ctx| {
                let p = children_of(ctx, resolve_target(ctx, &parent)?)?;
                hr(unsafe { ctx.service.RemoveChild(p, index) }, "RemoveChild")?;
                Ok(format!("removed child {index} of {p:#x}"))
            })
        }
        other => Err(format!("unknown command `{other}`; try `help`")),
    }
}

fn ui(f: impl FnOnce(&Ctx) -> R<String> + Send + 'static) -> R<String> {
    run_on_ui(f)?
}

pub(crate) fn hr(hr: windows_core::HRESULT, what: &str) -> R<()> {
    hr.ok().map_err(|e| format!("{what}: {e}"))
}

pub(crate) fn parse_handle(s: &str) -> R<InstanceHandle> {
    match s.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16).map_err(|e| format!("bad handle `{s}`: {e}")),
        None => s.parse().map_err(|e| format!("bad handle `{s}`: {e}")),
    }
}

fn split_nth(sel: &str) -> (&str, usize) {
    match sel.rsplit_once(':') {
        Some((s, n)) if !s.is_empty() && n.parse::<usize>().is_ok() => (s, n.parse().unwrap()),
        _ => (sel, 0),
    }
}

fn type_matches(actual: &str, wanted: &str) -> bool {
    wanted.is_empty() || actual == wanted || actual.ends_with(&format!(".{wanted}"))
}

/// All elements matching `sel` (ignoring any `:N`), in tree order.
/// Which of the tree's roots is the primary taskbar's, as of the tree's `TREE_CHANGES`th change: its first value, none yet.
static PRIMARY: std::sync::Mutex<Option<(u64, Option<InstanceHandle>)>> = std::sync::Mutex::new(None);

/// The tree's root that's the primary taskbar's: the XAML island in `Shell_TrayWnd`, not a second screen's taskbar
/// (`Shell_SecondaryTrayWnd`) nor anything else Explorer hosts (there are two islands with one screen). Asked of the islands on the
/// UI thread only, and again when the tree's changed; elsewhere, what it last found. None if it can't tell.
pub(crate) fn primary_root() -> Option<InstanceHandle> {
    let changes = crate::TREE_CHANGES.load(std::sync::atomic::Ordering::Acquire);
    let known = *lock(&PRIMARY);
    if let Some((at, root)) = known
        && at == changes
    {
        return root;
    }
    let ctx = crate::CTX.get()?;
    if !ctx.dispatcher.HasThreadAccess().unwrap_or(false) {
        return known.and_then(|(_, root)| root);
    }
    let roots: Vec<InstanceHandle> = lock(&TREE).iter().filter(|(_, n)| n.parent == 0).map(|(h, _)| *h).collect();
    let found = roots.into_iter().find(|h| in_primary_taskbar(ctx, *h));
    *lock(&PRIMARY) = Some((changes, found));
    found
}

/// Whether root `h` is a XAML island whose window is in the primary taskbar's.
fn in_primary_taskbar(ctx: &Ctx, h: InstanceHandle) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, GetClassNameW};
    use windows_core::{IInspectable, Interface};
    let mut found: Option<IInspectable> = None;
    if unsafe { ctx.diag.GetIInspectableFromHandle(h, &mut found) }.is_err() {
        return false;
    }
    let Some(native) = found.and_then(|i| i.cast::<IDesktopWindowXamlSourceNative>().ok()) else { return false };
    let mut window = HWND::default();
    if unsafe { native.get_WindowHandle(&mut window) }.is_err() || window.is_invalid() {
        return false;
    }
    let top = unsafe { GetAncestor(window, GA_ROOT) };
    let mut class = [0u16; 64];
    let n = unsafe { GetClassNameW(top, &mut class) } as usize;
    String::from_utf16_lossy(&class[..n]) == "Shell_TrayWnd"
}

/// Whether `h` is in the tree under `root`.
pub(crate) fn under(tree:&std::collections::HashMap<InstanceHandle, crate::Node>, mut h: InstanceHandle, root: InstanceHandle) -> bool {
    for _ in 0..256 {
        if h == root {
            return true;
        }
        match tree.get(&h) {
            Some(n) if n.parent != 0 => h = n.parent,
            _ => return false,
        }
    }
    false
}

/// Elements matching `sel` in tree order, those of the primary taskbar first: with a taskbar on each screen, what's shown on
/// "the taskbar" goes on the main one, not whichever's tree happens to come first.
pub(crate) fn matches(sel: &str) -> Vec<(InstanceHandle, String)> {
    let primary = primary_root();
    let tree = lock(&TREE);
    let mut order = dfs_order(&tree);
    if let Some(root) = primary {
        // Stable: the primary's first, each part in tree order.
        order.sort_by_key(|h| !under(&tree, *h, root));
    }
    let label = |h: &InstanceHandle| {
        let n = &tree[h];
        if n.name.is_empty() { n.ty.clone() } else { format!("{}#{}", n.ty, n.name) }
    };
    let found: Vec<InstanceHandle> = match sel.split_once('#') {
        Some((ty, name)) => order.into_iter().filter(|h| tree[h].name == name && type_matches(&tree[h].ty, ty)).collect(),
        None => {
            let by_name: Vec<_> = order.iter().copied().filter(|h| tree[h].name == sel).collect();
            if by_name.is_empty() { order.into_iter().filter(|h| type_matches(&tree[h].ty, sel)).collect() } else { by_name }
        }
    };
    found.iter().map(|h| (*h, label(h))).collect()
}

pub(crate) fn resolve_elem(sel: &str) -> R<InstanceHandle> {
    if sel.starts_with("0x") || sel.chars().all(|c| c.is_ascii_digit()) {
        return parse_handle(sel);
    }
    let (base, nth) = split_nth(sel);
    let found = matches(base);
    found
        .get(nth)
        .map(|(h, _)| *h)
        .ok_or_else(|| format!("`{sel}` matched {} element(s)", found.len()))
}

fn find(sel: &str) -> R<String> {
    let (base, _) = split_nth(sel);
    let mut out = String::new();
    for (i, (h, label)) in matches(base).iter().enumerate() {
        let _ = writeln!(out, "{i:>3}  {h:#x}  {label}");
    }
    Ok(out)
}

/// `elem/Prop/Prop`: hop through object-valued properties.
fn resolve_target(ctx: &Ctx, target: &str) -> R<InstanceHandle> {
    let mut parts = target.split('/');
    let mut h = resolve_elem(parts.next().unwrap_or_default())?;
    for prop in parts {
        let p = props::find_prop(&ctx.service, h, prop)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("{h:#x} has no property `{prop}`"))?;
        if p.is_null() || !p.is_handle() {
            return Err(format!("{h:#x}.{prop} is not an object (= {})", if p.is_null() { "null" } else { &p.value }));
        }
        h = parse_handle(&p.value)?;
    }
    Ok(h)
}

pub(crate) fn prop_index(ctx: &Ctx, h: InstanceHandle, prop: &str) -> R<u32> {
    // The property chain carries indices; GetPropertyIndex only knows some names (fails on brushes).
    if let Some(p) = props::find_prop(&ctx.service, h, prop).map_err(|e| e.to_string())? {
        return Ok(p.index);
    }
    let name = HSTRING::from(prop);
    let mut index = 0;
    hr(unsafe { ctx.service.GetPropertyIndex(h, PCWSTR(name.as_ptr()), &mut index) }, &format!("GetPropertyIndex({prop})"))?;
    Ok(index)
}

fn infer_type(ctx: &Ctx, h: InstanceHandle, prop: &str) -> R<String> {
    let p = props::find_prop(&ctx.service, h, prop)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("{h:#x} has no property `{prop}`"))?;
    if p.value_type == "Windows.Foundation.Object" {
        return Err(format!("{prop} is currently untyped ({}); pass a Type", p.value));
    }
    Ok(p.value_type)
}

pub(crate) fn create_instance(ctx: &Ctx, ty: &str, value: &str) -> R<InstanceHandle> {
    // BSTR is a transparent pointer; an empty BSTR is null, which is what the API wants for "no value".
    let (ty_b, value_b) = (BSTR::from(ty), BSTR::from(value));
    let raw = |b: &BSTR| unsafe { transmute_copy::<BSTR, *const u16>(b) };
    let mut out = 0;
    hr(unsafe { ctx.service.CreateInstance(raw(&ty_b), raw(&value_b), &mut out) }, &format!("CreateInstance({ty}, {value:?})"))?;
    Ok(out)
}

/// AddChild/RemoveChild operate on collections; let panels stand in for their `Children`.
pub(crate) fn children_of(ctx: &Ctx, h: InstanceHandle) -> R<InstanceHandle> {
    match props::find_prop(&ctx.service, h, "Children").map_err(|e| e.to_string())? {
        Some(p) if p.is_handle() && !p.is_null() => parse_handle(&p.value),
        _ => Ok(h),
    }
}

fn collection_count(ctx: &Ctx, collection: InstanceHandle) -> R<u32> {
    let mut n = 0;
    hr(unsafe { ctx.service.GetCollectionCount(collection, &mut n) }, "GetCollectionCount")?;
    Ok(n)
}

/// One line for the daemon: which TAP copy, which taskbar tree, and what we currently show.
fn status() -> R<String> {
    // The UI hop doubles as a liveness check of the taskbar thread; and it's where the islands can be asked which is the
    // primary taskbar's, before the taskbar's named.
    let (primary, backdrop, alert, meters, toast) =
        run_on_ui(|_| (primary_root().is_some(), crate::backdrop::is_on(), crate::alert::is_on(), crate::meters::count(), crate::toast::is_shown()))?;
    let taskbar = resolve_elem("BackgroundFill").map_or("none".to_string(), |h| format!("{h:#x}"));
    // Which screen's taskbar that is: the primary's, or it couldn't tell (none found in Shell_TrayWnd).
    let screen = if primary { "primary" } else { "unknown" };
    let on = |b: bool| if b { "on" } else { "off" };
    let toast = if toast { "shown" } else { "hidden" };
    let dressed = if crate::DRESSED.load(std::sync::atomic::Ordering::Acquire) { "yes" } else { "no" };
    Ok(format!(
        "tap={} build={} taskbar={taskbar} screen={screen} backdrop={} alert={} meters={meters} toast={toast} dressed={dressed} looking={}",
        *crate::TAP_ID,
        *crate::BUILD,
        on(backdrop),
        on(alert),
        crate::tooltip::looking_seq()
    ))
}
