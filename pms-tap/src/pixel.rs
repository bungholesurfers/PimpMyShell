//! One pixel of the taskbar, stuck on green, as H$N sells it (pms's shop): exactly one, half way up, and 14 to the left of the clock. UI
//! thread only.
//!
//!   pixel on | off

use std::cell::RefCell;

use pms_xaml::{Canvas, FrameworkElement, SolidColorBrush, UIElement};
use windows::UI::Color;
use windows_core::Interface;

use crate::commands::{R, resolve_elem};
use crate::{Ctx, layout};

/// How far from the clock, in the display's own pixels.
const FROM: f64 = 14.0;
/// The clock's two lines, of which the wider's the one that counts.
const CLOCK: [&str; 2] = ["TimeInnerTextBlock", "DateInnerTextBlock"];

/// Where it was put: its corner and its size, in DIPs.
type Put = (f64, f64, f64);
/// Nowhere yet, or not where it was: wherever it goes next, it's put there afresh.
const NOWHERE: Put = (-1.0, 0.0, 0.0);

thread_local! {
    /// It, and where it was put.
    static ON: RefCell<Option<(Canvas, Put)>> = const { RefCell::new(None) };
}

fn w(e: windows_core::Error) -> String {
    e.message()
}

pub fn command(ctx: &Ctx, args: &[String]) -> R<String> {
    match args.first().map(String::as_str) {
        Some("on") => {
            if ON.with_borrow(Option::is_none) {
                let it = crate::stage::canvas()?;
                it.SetBackground(&SolidColorBrush::CreateInstanceWithColor(Color { A: 255, R: 0, G: 255, B: 0 }).map_err(w)?).map_err(w)?;
                it.SetOpacity(0.0).map_err(w)?;
                crate::stage::stage(ctx)?.Children().map_err(w)?.Append(&it.cast::<UIElement>().map_err(w)?).map_err(w)?;
                ON.set(Some((it, NOWHERE)));
            }
            // With no meters nothing else may be watching where the clock goes.
            layout::ensure_tracking(ctx)?;
            place(ctx)?;
            Ok("one pixel, stuck".into())
        }
        Some("off") => {
            gone();
            Ok("not stuck".into())
        }
        _ => Err("pixel on|off".into()),
    }
}

/// Its corner and its size in DIPs, where the clock begins at `clock` on a taskbar `tall` high, at `scale`: on the display's own pixels.
fn corner(clock: f64, tall: f64, scale: f64) -> Put {
    let scale = scale.max(0.5);
    (((clock * scale).floor() - FROM) / scale, (tall * scale / 2.0).floor() / scale, 1.0 / scale)
}

/// Where it goes, by where the clock is now; out of sight, where there's no clock.
fn place(ctx: &Ctx) -> R<()> {
    let Some((it, was)) = ON.with_borrow(Clone::clone) else { return Ok(()) };
    let clock = CLOCK.iter().filter_map(|name| {
        let e: FrameworkElement = layout::element(ctx, resolve_elem(name).ok()?).ok()?;
        let (wide, high) = (e.ActualWidth().ok()?, e.ActualHeight().ok()?);
        (wide > 1.0).then(|| layout::bounds(&e.cast().ok()?, wide, high).ok()).flatten().map(|r| f64::from(r.X))
    }).min_by(f64::total_cmp);
    let put = |to: Put| ON.with_borrow_mut(|on| on.iter_mut().for_each(|on| on.1 = to));
    let Some(clock) = clock else {
        put(NOWHERE);
        return it.SetOpacity(0.0).map_err(w);
    };
    let scale = it.XamlRoot().and_then(|r| r.RasterizationScale()).unwrap_or(1.0);
    let tall = f64::from(crate::lock(&layout::SNAPSHOT).height);
    let to = corner(clock, tall, scale);
    if to == was {
        return Ok(());
    }
    let e: UIElement = it.cast().map_err(w)?;
    let from = crate::crab::origin(&e)?;
    Canvas::SetLeft(&e, to.0 - f64::from(from.0)).map_err(w)?;
    Canvas::SetTop(&e, to.1 - f64::from(from.1)).map_err(w)?;
    it.SetWidth(to.2).map_err(w)?;
    it.SetHeight(to.2).map_err(w)?;
    it.SetOpacity(1.0).map_err(w)?;
    put(to);
    Ok(())
}

/// Something on the taskbar's moved: the clock, perhaps.
pub(crate) fn follow(ctx: &Ctx) {
    if let Err(e) = place(ctx) {
        // (What's bought isn't said in the logs.)
        crate::log(format!("something out on the taskbar: {e}"));
    }
}

pub(crate) fn gone() {
    if let Some((it, _)) = ON.take()
        && let Ok(e) = it.cast()
    {
        crate::crab::take_out(&e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_one_whole_pixel_fourteen_to_the_left() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let (x, y, size) = corner(1000.4, 48.0, scale);
            let on = |v: f64| (v * scale - (v * scale).round()).abs() < 1e-9;
            assert!(on(x) && on(y) && (size * scale - 1.0).abs() < 1e-12, "{scale}: {x} {y} {size}");
            assert_eq!(((1000.4 * scale).floor() - x * scale).round(), 14.0);
            assert!((y - 24.0).abs() <= 1.0);
        }
    }
}
