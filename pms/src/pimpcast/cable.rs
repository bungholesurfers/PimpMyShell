//! The cable company's logo on THC's feed (feed.rs), in its own box in the left column under the little radar, as the local cable
//! company's sat on the weather channels' local screens of the 2000s: Uptown Cable, a made-up company, its logo our own in that
//! decade's cable-company manner. A red crescent cradles the start of its name, set in heavy geometric small letters, "uptown" dark
//! and "cable" lighter, on a white box edged in navy: as the cable companies' marks of the late 1990s had a swoosh round their first
//! letter.
//!
//! Drawn with the feeds' shapes (crate::feed's shape.rs): the small letters are drawn here, geometric (a circle for each bowl, stems
//! cut square), as Windows' faces aren't set in small letters on the feeds (sans.rs). It fits whatever box it's given, so the same
//! drawing is the box on the channel and a big one to look at. Its name's a proper noun: the same in every language.

use super::pic::{Pic, Rect, Rgb, mix};
use crate::feed::shape::{Layer, Map, Shape, lay, render};

/// The box, in the feed's screen: under the little radar, a row under its shadow, three over the crawl; 144 by 20, room for a
/// real logo. The list of panes beside it (feed.rs's `RUNDOWN`) is as tall, level with it.
pub(super) const BOX: Rect = Rect::new(64, 341, 144, 20);

const NAVY_INK: Rgb = [16, 24, 64];
const SLATE: Rgb = [70, 84, 118];
const CRESCENT_TOP: Rgb = [236, 40, 40];
const CRESCENT_FOOT: Rgb = [176, 12, 24];

/// The logo, its box and all, in `r` of `p`.
pub(super) fn draw(p: &mut Pic, r: Rect) {
    // Pixels a unit: the box is 144 by 20 of them on the channel.
    let k = r.w as f32 / BOX.w as f32;
    light_box(p, r, k);
    // Laid out in the box's units: the small letters 8.6 tall, so that the t's top and the p's tail fit.
    let s = 0.86;
    let (name, name_w) = small("uptown", 2.9, 1.3);
    let (trade, trade_w) = small("cable", 2.1, 1.1);
    let space = 4.6;
    let wide = (name_w + space + trade_w) * s;
    let left = 14.0;
    let x0 = left + (BOX.w as f32 - 4.0 - left - wide) / 2.0;
    let top = 4.0;
    let place = Map::scale(s, s).then(Map::shift(x0, top)).then(Map::scale(k, k)).then(Map::shift(r.x as f32, r.y as f32));
    let mut layers: Vec<Layer<u8>> = Vec::new();
    // The crescent: round the u from its top left to under its right.
    layers.push(Layer { shape: crescent(((4.6, 5.4), 9.0), ((6.8, 2.9), 9.3)), tag: 0, group: 0 });
    layers.extend(name.into_iter().map(|shape| Layer { shape, tag: 1, group: 0 }));
    layers.extend(trade.into_iter().map(|shape| Layer { shape: shape.moved(Map::shift(name_w + space, 0.0)), tag: 2, group: 0 }));
    let foot = r.y as f32 + (top + 14.0 * s) * k;
    let sprite = render(&layers, &[place], |tag, _, px| match tag {
        0 => (mix(CRESCENT_TOP, CRESCENT_FOOT, ((px.1 - r.y as f32) / (foot - r.y as f32)).clamp(0.0, 1.0)), 1.0),
        1 => (NAVY_INK, 1.0),
        _ => (SLATE, 1.0),
    });
    lay(p, &sprite, None, None);
}

/// A light box, as the column's others are: white to a pale blue-gray, edged in navy, lit along its top; all of it inside `r`.
fn light_box(p: &mut Pic, r: Rect, k: f32) {
    let (x, y, w, h) = (r.x as i32, r.y as i32, r.w as i32, r.h as i32);
    p.vgradient(x, y, w, h, [255, 255, 255], [212, 220, 236]);
    let t = k.round().max(1.0) as i32;
    p.bevel(x, y, w, h, t, ([20, 34, 92], [8, 14, 52]));
    p.bevel(x + t, y + t, w - 2 * t, h - 2 * t, t, ([255, 255, 255], [96, 112, 150]));
}

// --- Small letters ------------------------------------------------------------------------------------------------------------------
// Geometric, as the cable companies' marks set their names: a circle for each bowl, straight stems cut square, in units where the
// small letters are 10 tall (0 their top, 10 the baseline), ascenders to -4 and descenders to 14.

/// `c`'s strokes at weight `w` (its pen's middle, each a path drawn along `w` wide, cut square), and how wide it is.
fn small_letter(c: char, w: f32) -> (Vec<String>, f32) {
    let h = w / 2.0;
    let r = 5.0 - h;
    let (l, rr) = (h, 10.0 - h);
    let ring = |cx: f32| format!("M{} 5 A{r} {r} 0 1 0 {} 5 A{r} {r} 0 1 0 {} 5 Z", cx - r, cx + r, cx - r);
    let at = |deg: f32| {
        let (s, c) = deg.to_radians().sin_cos();
        (5.0 + r * c, 5.0 + r * s)
    };
    match c {
        'u' => (vec![format!("M{l} 0 L{l} 5 A{r} {r} 0 0 0 {rr} 5"), format!("M{rr} 0 L{rr} 10")], 10.0),
        'n' => (vec![format!("M{l} 10 L{l} 0"), format!("M{l} 5 A{r} {r} 0 0 1 {rr} 5 L{rr} 10")], 10.0),
        'p' => (vec![format!("M{l} 0 L{l} 14"), ring(5.0)], 10.0),
        'b' => (vec![format!("M{l} -4 L{l} 10"), ring(5.0)], 10.0),
        'o' => (vec![ring(5.0)], 10.0),
        'a' => (vec![format!("M{rr} 0 L{rr} 10"), ring(5.0)], 10.0),
        'l' => (vec![format!("M{l} -4 L{l} 10")], w),
        't' => (vec!["M2.6 -3 L2.6 10".to_string(), format!("M0 {h} L5.6 {h}")], 5.6),
        'w' => (vec![format!("M{} 0 L3.6 {} L6.6 2 L9.6 {} L{} 0", h * 0.6, 10.0 - h * 0.2, 10.0 - h * 0.2, 13.2 - h * 0.6)], 13.2),
        'c' => {
            let (a, b) = (at(-42.0), at(42.0));
            (vec![format!("M{} {} A{r} {r} 0 1 0 {} {}", a.0, a.1, b.0, b.1)], 10.0)
        }
        'e' => {
            let b = at(38.0);
            (vec![format!("M{} 5 L{rr} 5 A{r} {r} 0 1 0 {} {}", h * 0.4, b.0, b.1)], 10.0)
        }
        _ => (Vec::new(), 4.0),
    }
}

/// `text` in the small letters, weight `w`, `gap` between letters: each stroke as a shape (from the text's left at 0), and how wide.
fn small(text: &str, w: f32, gap: f32) -> (Vec<Shape>, f32) {
    let (mut out, mut x) = (Vec::new(), 0.0);
    for c in text.chars() {
        let (strokes, wide) = small_letter(c, w);
        for s in strokes {
            out.push(Shape::butt(&s, w).moved(Map::shift(x, 0.0)));
        }
        x += wide + gap;
    }
    (out, (x - gap).max(0.0))
}

/// A crescent: the part of the circle round `outer` (its middle, and how far across from it) outside the one round `inner`, from
/// where they cross on the one side round to the other, the way away from the inner one.
fn crescent((c1, r1): ((f32, f32), f32), (c2, r2): ((f32, f32), f32)) -> Shape {
    let (dx, dy) = (c2.0 - c1.0, c2.1 - c1.1);
    let d = (dx * dx + dy * dy).sqrt().max(1e-4);
    let a = (r1 * r1 - r2 * r2 + d * d) / (2.0 * d);
    let h = (r1 * r1 - a * a).max(0.0).sqrt();
    let (ux, uy) = (dx / d, dy / d);
    let mid = (c1.0 + a * ux, c1.1 + a * uy);
    let (p, q) = ((mid.0 - h * uy, mid.1 + h * ux), (mid.0 + h * uy, mid.1 - h * ux));
    // Round a circle from one crossing to the other, whichever way passes the side away from the inner one.
    let away = (-dy).atan2(-dx);
    let tau = std::f32::consts::TAU;
    let round = |(cx, cy): (f32, f32), r: f32, from: (f32, f32), to: (f32, f32)| -> Vec<(f32, f32)> {
        let (a0, a1) = ((from.1 - cy).atan2(from.0 - cx), (to.1 - cy).atan2(to.0 - cx));
        let ahead = (a1 - a0).rem_euclid(tau);
        let span = if (away - a0).rem_euclid(tau) < ahead { ahead } else { ahead - tau };
        (0..=48).map(|i| a0 + span * i as f32 / 48.0).map(|t| (cx + r * t.cos(), cy + r * t.sin())).collect()
    };
    let mut points = round(c1, r1, p, q);
    points.extend(round(c2, r2, q, p));
    let d = points.iter().enumerate().map(|(i, (x, y))| format!("{}{x} {y}", if i == 0 { "M" } else { " L" })).collect::<String>() + " Z";
    Shape::fill(&d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feed::sans::Face;
    use std::sync::Arc;

    #[test]
    fn the_logo_fills_its_box_and_keeps_inside_it() {
        let mut p = Pic::new(240, 60);
        p.rect(0, 0, 240, 60, [40, 80, 160]);
        let r = Rect::new(40, 20, BOX.w, BOX.h);
        draw(&mut p, r);
        // All of it inside its box.
        let out = (0..60).flat_map(|y| (0..240).map(move |x| (x, y))).filter(|&(x, y)| p.get(x, y) != [40, 80, 160]).all(|(x, y)| (r.x..r.right()).contains(&x) && (r.y..r.bottom()).contains(&y));
        assert!(out);
        // Its crescent's red, its name's dark: both there.
        let all: Vec<Rgb> = (r.y..r.bottom()).flat_map(|y| (r.x..r.right()).map(move |x| (x, y))).map(|(x, y)| p.get(x, y)).collect();
        assert!(all.iter().filter(|c| c[0] > 160 && c[1] < 80 && c[2] < 80).count() > 15);
        assert!(all.iter().filter(|c| c.iter().all(|v| *v < 90)).count() > 150);
    }
    /// A screen as the card shows it: through the subtle signal, back to square pixels.
    fn as_card(p: &Pic) -> Pic {
        let (sw, sh) = (crate::feed::SCREEN_W, crate::feed::SCREEN_H);
        let mut s = crate::feed::signal::Signal::new();
        s.encode(&p.px, &[Rect::new(0, 0, sw, sh)]);
        let r = s.raster();
        let rw = crate::feed::FEED_W;
        let mut out = Pic::new(sw, sh);
        for y in 0..sh {
            for x in 0..sw {
                let fx = (x as f32 + 0.5) * rw as f32 / sw as f32 - 0.5;
                let (x0, k) = (fx.floor().max(0.0) as usize, fx - fx.floor());
                let x1 = (x0 + 1).min(rw - 1);
                let at = |x: usize, c: usize| f32::from(r[(y * rw + x) * 4 + c]);
                out.set(x as i32, y as i32, [2, 1, 0].map(|c| (at(x0, c) * (1.0 - k) + at(x1, c) * k).round() as u8));
            }
        }
        out
    }

    fn crop(p: &Pic, r: Rect) -> Pic {
        let mut out = Pic::new(r.w, r.h);
        out.blit(p, r, 0, 0);
        out
    }

    fn zoomed(p: &Pic, k: usize) -> Pic {
        let mut out = Pic::new(p.w * k, p.h * k);
        for y in 0..out.h {
            for x in 0..out.w {
                out.set(x as i32, y as i32, p.get(x / k, y / k));
            }
        }
        out
    }

    /// For looking at: the logo big on its own, and in its box on THC's screen (the programme's, as feed.rs draws it) at 1:1
    /// as drawn and through the subtle signal, and that twice as big, into `PMS_LOGO_MOCKUPS` (a folder): `logo-cable-in-place.png`.
    #[test]
    #[ignore = "writes pictures, for looking at"]
    fn cable_mockups() {
        let Some(out) = std::env::var_os("PMS_LOGO_MOCKUPS").map(std::path::PathBuf::from) else { return };
        let mut f = super::super::feed::Feed::new();
        let w = Arc::new(crate::weather::Weather::fixture());
        for t in [0, 30_000] {
            f.draw(t, super::super::Phase::Forecast(t), Some((w.clone(), false)));
        }
        let mut screen = Pic::new(crate::feed::SCREEN_W, crate::feed::SCREEN_H);
        screen.px.copy_from_slice(f.pixels());
        let card = as_card(&screen);
        let mut big = Pic::new(456, 64);
        big.vgradient(0, 0, 456, 64, [70, 110, 190], [96, 140, 212]);
        draw(&mut big, Rect::new(12, 2, 432, 60));
        let around = Rect::new(40, 262, 420, 132);
        let parts = [
            (big, "THREE TIMES AS BIG"),
            (crop(&screen, around), "IN PLACE, 1:1, AS DRAWN (THE LIST OF PANES LEVEL WITH IT)"),
            (crop(&card, around), "THROUGH THE SUBTLE SIGNAL, 1:1"),
            (zoomed(&crop(&card, Rect::new(56, 330, 220, 40)), 2), "THROUGH THE SIGNAL, TWICE AS BIG"),
        ];
        let caption = Face::new(9.0, 1.6);
        let (gap, wide) = (6, parts.iter().map(|p| p.0.w).max().unwrap_or(1) + 12);
        let tall = parts.iter().map(|p| p.0.h + gap + 15).sum::<usize>() + gap;
        let mut sheet = Pic::new(wide, tall);
        sheet.rect(0, 0, wide as i32, tall as i32, [30, 30, 34]);
        let mut y = gap;
        for (p, said) in &parts {
            caption.draw(&mut sheet, said, gap as i32, y as i32 + 2, [220, 220, 210]);
            y += 15;
            sheet.put(p, gap as i32, y as i32);
            y += p.h + gap;
        }
        assert!(sheet.w <= 500);
        let rgb: Vec<u8> = (0..sheet.h).flat_map(|y| (0..sheet.w).map(move |x| (x, y))).flat_map(|(x, y)| sheet.get(x, y)).collect();
        let file = std::fs::File::create(out.join("logo-cable-in-place.png")).unwrap();
        let mut e = png::Encoder::new(file, sheet.w as u32, sheet.h as u32);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&rgb).unwrap();
    }
}
