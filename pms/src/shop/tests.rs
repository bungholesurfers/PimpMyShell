use super::*;

/// A day's worth of the channel, in ms.
const DAY: i64 = 86_400_000;

#[test]
fn everything_comes_round_before_anything_comes_again() {
    for day in 0..10 {
        let from = day * DAY + 7 * SLOT_MS;
        let shown: Vec<Item> = (0..Item::ALL.len() as i64).map(|n| on_at(from + n * SLOT_MS).0).collect();
        for item in Item::ALL {
            assert_eq!(shown.iter().filter(|i| **i == item).count(), 1, "{item:?} on day {day}");
        }
        // Nothing for the park after something for the park, nor for the host after something for him, from the last round into this one too.
        for i in 0..shown.len() {
            let two = [shown[i], shown[(i + 1) % shown.len()]];
            assert!(!two.iter().all(|i| matches!(i, Item::For(_))) && !two.iter().all(|i| matches!(i, Item::Pot | Item::Chain)), "{two:?} on day {day}");
        }
    }
    assert_eq!(on_at(3 * SLOT_MS + 1234).1, 1234);
}

#[test]
fn a_key_a_moment_late_is_for_what_somebody_was_reaching_for() {
    let turned = 100 * SLOT_MS;
    assert_eq!(meant(turned + 500), on_at(turned - 1).0);
    assert_eq!(meant(turned + LATE_MS), on_at(turned).0);
}

#[test]
fn every_line_fits_where_it_goes_in_every_language() {
    for (language, l) in crate::lang::LANGUAGES.iter().enumerate() {
        for item in Item::ALL {
            let p = item.pitch();
            let name = p.name.of(language).to_uppercase();
            // A set's own letters: capitals, figures and a few signs.
            assert!(name.chars().all(|c| c == ' ' || crate::tv::glyph(c) != [0; 5]), "{}: {name}", l.code);
            // And the pop-out's: the panel's name, what's under the stage, and what the host says under what hangs over him.
            // With as much as is ever filled in.
            let full = |id: Id| id.of(language).replace("{n}", "4096").replace("{time}", &t::TIME_MINUTES.of(language).replace("{n}", "59"));
            for says in [p.why, p.yours, t::HURRY_1, t::HURRY_2, t::HURRY_3, t::COOKER_FRESH, item.how_out()] {
                assert!(panels::fits(p.name.of(language), [&full(p.before), &full(p.after)], &full(says)), "{}: {name}: {}", l.code, full(says));
            }
        }
        for id in [t::SOLD, t::RETURNED, t::HAD, t::NOT_YOURS, t::SOLD_OUT, t::YOURS, t::BUY_NOW, t::PEACE_OVER_SET, t::POT_OVER] {
            let said = id.of(language);
            assert!(said.chars().count() <= 15 && said.chars().all(|c| c == ' ' || crate::tv::glyph(c) != [0; 5]), "{}: {said}", l.code);
        }
    }
}

#[test]
fn the_wheel_rolls_by_whenever_what_is_up_changes() {
    let turned = 100 * SLOT_MS;
    assert_eq!(wipe(turned - 100, None), Some(-100));
    assert_eq!(wipe(turned + 300, None), Some(300));
    assert_eq!(wipe(turned + 5_000, None), None);
    // A sale just before the end holds what was sold up past it, and it's when that's over that the wheel goes by.
    let (sold, at) = (on_at(turned - 1).0, turned - 2_000);
    let deal = |now: i64| Some((sold, Deal::Sold, now - at));
    assert_eq!(wipe(turned, deal(turned)), None);
    let over = at + DEAL_MS;
    assert_eq!(wipe(over - 100, deal(over - 100)), Some(-100));
    assert_eq!(wipe(over + 400, deal(over + 400)), Some(400));
    // One early in its time changes nothing.
    let at = turned - 20_000;
    assert_eq!(wipe(at + DEAL_MS, Some((sold, Deal::Sold, DEAL_MS))), None);
}

/// Raw pictures of each thing's pop-out (640 by 480) and set, for looking at, onto `PMS_SHOP_OUT`, and what each costs. `PMS_SHOP_SET`: the
/// set's size (64x48), shown as many times as big as comes to 192 down. `PMS_SHOP_SECS` (2), `PMS_SHOP_FPS` (15), `PMS_SHOP_FROM`: ms into its
/// time (1000; below 0 or past its time, the wheel rolls by). `PMS_SHOP_LANGUAGE`; `PMS_SHOP_ONLY`: things by number. `PMS_SHOP_DEAL`, a third
/// of the way in: `sold`, `returned`, `had`, `not_yours`, `sold_out`, or nothing.
#[test]
#[ignore = "writes films to PMS_SHOP_OUT"]
fn films() {
    use std::io::Write;
    let Some(out) = std::env::var_os("PMS_SHOP_OUT").map(std::path::PathBuf::from) else { return };
    let number = |name: &str, usual: i64| std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(usual);
    let (secs, start, fps) = (number("PMS_SHOP_SECS", 2), number("PMS_SHOP_FROM", 1_000), number("PMS_SHOP_FPS", 15));
    let only = std::env::var("PMS_SHOP_ONLY").ok();
    let (w, h) = std::env::var("PMS_SHOP_SET").ok().and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))).unwrap_or((64usize, 48usize));
    if let Some(language) = std::env::var("PMS_SHOP_LANGUAGE").ok().and_then(|code| crate::lang::find(&code)) {
        crate::lang::set(language);
    }
    let deal = match std::env::var("PMS_SHOP_DEAL").as_deref() {
        Ok("sold") => Some(Deal::Sold),
        Ok("returned") => Some(Deal::Returned),
        Ok("had") => Some(Deal::Had),
        Ok("not_yours") => Some(Deal::NotYours),
        Ok("sold_out") => Some(Deal::SoldOut),
        _ => None,
    };
    let began = std::time::Instant::now();
    let mut stage = stage::Stage::new();
    println!("made in {:.1} ms", began.elapsed().as_secs_f64() * 1000.0);
    for item in Item::ALL.into_iter().filter(|i| only.as_ref().is_none_or(|o| o.split(',').any(|n| n.parse() == Ok(i.number())))) {
        let mut big = std::io::BufWriter::new(std::fs::File::create(out.join(format!("{}.rgb", item.number()))).unwrap());
        let mut small = std::io::BufWriter::new(std::fs::File::create(out.join(format!("{}-set.rgb", item.number()))).unwrap());
        let (mut spent, mut spent_small, mut most) = (Vec::new(), std::time::Duration::ZERO, 0.0f64);
        for k in 0..secs * fps {
            let at = start + k * 1000 / fps;
            let (shown, into) = (Item::ALL[(item.number() as i64 + at.div_euclid(SLOT_MS)).rem_euclid(Item::ALL.len() as i64) as usize], at.rem_euclid(SLOT_MS));
            let ago = at - start - secs * 1000 / 3;
            let had = ago >= 0 && matches!(deal, Some(Deal::Sold | Deal::Had)) || ago < 0 && matches!(deal, Some(Deal::Returned | Deal::Had));
            let deal = deal.filter(|_| (0..DEAL_MS).contains(&ago)).map(|how| (how, ago));
            let wipe = [into, into - SLOT_MS].into_iter().find(|at| (WIPE_MS.0..WIPE_MS.1).contains(at)).filter(|_| deal.is_none());
            let show = Show { item: shown, into, left: SLOT_MS - into, has: had, out: false, deal, alone: shown == Item::Rings, potted: had && shown == Item::Pot, chained: had && shown == Item::Chain, asks: None, wipe };
            let now = 5_000_000 * SLOT_MS + at;
            let from = std::time::Instant::now();
            stage.draw(&show, now);
            let took = from.elapsed().as_secs_f64() * 1000.0;
            if k > 0 {
                most = most.max(took);
            }
            spent.push(took);
            let mut tiny = vec![0; w * h * 4];
            let from = std::time::Instant::now();
            stage::on_a_set(&mut Canvas { w, h, px: &mut tiny }, &show, now, false);
            spent_small += from.elapsed();
            let set: Vec<u8> = (0..192usize).flat_map(|y| (0..w * (192 / h)).map(move |x| (y / (192 / h) * w + x / (192 / h)) * 4)).flat_map(|i| [tiny[i + 2], tiny[i + 1], tiny[i]]).collect();
            small.write_all(&set).unwrap();
            let rgb: Vec<u8> = stage.pixels().as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0]]).collect();
            big.write_all(&rgb).unwrap();
        }
        let n = spent.len() as f64;
        spent.sort_by(f64::total_cmp);
        println!("{item:?}: {:.2} ms a picture in the pop-out, half of them under {:.2}, {most:.2} at the most, {:.2} ms on a set", spent.iter().sum::<f64>() / n, spent[spent.len() / 2], spent_small.as_secs_f64() * 1000.0 / n);
    }
}

/// The pop-out's title and all it says after it are lines of their own, with the channel on.
#[test]
fn whats_on_the_wheel_is_the_pop_outs_title() {
    for item in Item::ALL {
        let said = about(Moment { item });
        assert!(said.starts_with("pimper\tclip\t") && said.ends_with('\n') && said.lines().count() == 1 && said.contains(&item.pitch().name.t().to_string()), "{said:?}");
    }
}
