//! What's behind the counter (mod.rs), in the daemon, which has the settings: what each thing sold does to them, what's been bought, and
//! what was there before, so that RETURN IT puts that back, however long after. Only what's here can be bought: whatever asks.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Mutex, PoisonError};

use super::{Item, Stock, Thing, When};
use crate::config::{Config, MeterSpec, ShowWhen};

/// What's asked for and not done yet, by a set drawn in the daemon: the thing, and whether it's bought or sent back.
static ASKED: Mutex<Vec<(Item, bool)>> = Mutex::new(Vec::new());

pub(crate) fn ask(item: Item, buy: bool) {
    ASKED.lock().unwrap_or_else(PoisonError::into_inner).push((item, buy));
}

pub(crate) fn take_asked() -> Vec<(Item, bool)> {
    std::mem::take(&mut ASKED.lock().unwrap_or_else(PoisonError::into_inner))
}

const COMB: &str = "comb";
const MANY: &str = "many";
const REDNECK: &str = "en_RN";
const GOLDEN: &str = "pimped";
const PALE: &str = "standard";
/// The keys that are sold: what the settings suggest.
const KEYS: &str = "Ctrl+Alt+T";

/// Whether somebody's in the middle of something the taskbar's for, as the daemon last saw: talking into a microphone, listening to a TwaTV,
/// playing the console, or cooking. There's no peace to be had meanwhile.
static BUSY: AtomicBool = AtomicBool::new(false);
/// When the last minute of peace was over: ms on the wall clock, 0 where there's been none.
static PEACE_OVER: AtomicI64 = AtomicI64::new(0);

pub(crate) fn busy(is: bool) {
    BUSY.store(is, Ordering::Relaxed);
}

pub(crate) fn peace_is_over() {
    PEACE_OVER.store(pms_screen::now_ms() as i64, Ordering::Relaxed);
}

/// The meter for the PC's RAM: the first that's measured against how much there is.
fn ram(config: &Config) -> Option<usize> {
    use crate::config::Max;
    let said = |m: &MeterSpec| matches!(&m.max, Some(Max::Expr(e)) if e.contains("ram_total")) || m.expr.as_ref().is_some_and(|e| e.list().iter().any(|e| e.contains("ram_total")));
    config.meters.iter().position(said)
}

/// `config` with a second meter for the same RAM, right beside the first, where that's been bought: made as the strip is, and not one of yours.
pub(crate) fn counted_twice(config: &Config) -> Option<Config> {
    let at = ram(config).filter(|_| super::bought(config, Item::MoreRam))?;
    let mut out = config.clone();
    out.meters.insert(at + 1, config.meters[at].clone());
    Some(out)
}

/// The pagefile's pie: the meter that's measured against how much there is of that.
fn swap(config: &Config) -> Option<usize> {
    use crate::config::Max;
    config.meters.iter().position(|m| m.style == crate::config::Style::Pie && matches!(&m.max, Some(Max::Expr(e)) if e.contains("swap_total")))
}

/// When it's to be out, as it comes.
fn in_need() -> ShowWhen {
    ShowWhen { expr: "1 - mem_avail / ram_total".into(), at: 0.85, until: Some(0.8) }
}

/// Whether there's a pagefile at all, for there to be a pie of.
fn has_pagefile() -> bool {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // (Windows counts the RAM in with it.)
    unsafe { GlobalMemoryStatusEx(&raw mut m) }.is_ok() && m.ullTotalPageFile > m.ullTotalPhys
}

/// Whether Windows moves its windows about (Settings > Accessibility > Visual effects).
fn windows_move() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW};
    let mut on = windows_core::BOOL(1);
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut on).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    on.as_bool()
}

/// Whether there's one of `item` already, by `config`; none for what isn't a setting.
fn has(item: Item, config: &Config) -> bool {
    match item {
        Item::Pot => !config.crab_gets_out,
        Item::Toaster => config.toasts.as_ref().is_some_and(|t| t.style == GOLDEN),
        Item::Peace => false,
        Item::Hold | Item::Cooker | Item::Shirts | Item::Chain | Item::Bug | Item::Before | Item::MoreRam | Item::Hydraulics | Item::TallRat | Item::Film | Item::Reader | Item::Miles | Item::Pixel => super::bought(config, item),
        Item::Pie => swap(config).is_some_and(|i| config.meters[i].show_when.is_none()),
        Item::Comb => config.pimper_signal == COMB,
        Item::Microwave => crate::microwave::out(),
        Item::Rings => config.toasts.as_ref().is_some_and(|t| t.pimped_rings == MANY),
        Item::Redneck => config.language == REDNECK,
        Item::Keys => config.twatch.as_ref().is_some_and(|t| t.twaterama_key == KEYS),
        Item::For(thing) => config.iss.as_ref().is_some_and(|i| i.bought.iter().any(|b| b == thing.name())),
    }
}

/// Whether there's a Twatch TV, for Twaterama to open from.
fn twatches(config: &Config) -> bool {
    config.meters.iter().any(|m| m.style == crate::config::Style::Screen && m.set.as_deref() == Some("twatch"))
}

/// Whether it's no good to anybody just now: rings with no golden cards to go round, gold with no cards, keys with no Twatch TVs, a second
/// meter with no first one, a chain for somebody who's in a pot, and a window that's to jump about where none do.
fn out(item: Item, config: &Config) -> bool {
    match item {
        Item::Rings => config.toasts().is_none_or(|t| t.style != GOLDEN),
        Item::Toaster => config.toasts().is_none(),
        Item::Keys => !twatches(config),
        Item::Peace => BUSY.load(Ordering::Relaxed),
        Item::Chain => !config.crab_gets_out,
        Item::MoreRam => ram(config).is_none(),
        Item::Pie => swap(config).is_none() || !has_pagefile(),
        // Nobody to go up in it.
        Item::Miles => config.iss.as_ref().is_some_and(|i| !i.online),
        Item::Hydraulics => !windows_move(),
        _ => false,
    }
}

/// How the shelf is, for the channel (`super::stocked`).
pub(crate) fn stock(config: &Config) -> Stock {
    let bits = |is: fn(Item, &Config) -> bool| Item::ALL.iter().filter(|i| is(**i, config)).fold(0, |bits, i| bits | 1 << i.number());
    let mut when = [0; 5];
    for (what, item) in DATED {
        when[what as usize] = dated(item, has(item, config));
    }
    when[When::Peace as usize] = PEACE_OVER.load(Ordering::Relaxed);
    when[When::Read as usize] = super::reader::times();
    Stock { has: bits(has), out: bits(out), when }
}

/// What goes by how long it's been since it was bought.
const DATED: [(When, Item); 3] = [(When::Hold, Item::Hold), (When::Cover, Item::For(Thing::LawnChair)), (When::Miles, Item::Miles)];
/// When each of them was, as its receipt says, once that's been read; none, where there's none of it.
static BOUGHT_AT: Mutex<[Option<Option<i64>>; 3]> = Mutex::new([None; 3]);

/// When `item` was bought, in ms on the wall clock; 0 where there's none (`has`). One that's there with no receipt was put in the settings by
/// hand, or its receipt's been lost: it's from now on, then, and has one.
fn dated(item: Item, has: bool) -> i64 {
    let Some(i) = DATED.iter().position(|(_, of)| *of == item) else { return 0 };
    let mut kept = BOUGHT_AT.lock().unwrap_or_else(PoisonError::into_inner);
    let at = *kept[i].get_or_insert_with(|| read_receipts().into_iter().find(|(n, _)| *n == item.number()).and_then(|(_, at)| at.split(' ').next()?.parse().ok()));
    match (has, at) {
        (false, _) => {
            // Its receipt's handed in as it's sent back; one sent back in the settings has left it here.
            if at.is_some() {
                hand_in(item);
            }
            kept[i] = Some(None);
            0
        }
        (true, Some(at)) => at,
        (true, None) => {
            let now = pms_screen::now_ms() as i64;
            keep_receipt(item, now.to_string());
            kept[i] = Some(Some(now));
            now
        }
    }
}

/// `item` bought: what there was instead of it, for its receipt. Nothing's done where there's one, or it's sold out.
fn buy(item: Item, config: &mut Config) -> Option<String> {
    if has(item, config) || out(item, config) {
        return None;
    }
    match item {
        Item::Pot => Some(std::mem::replace(&mut config.crab_gets_out, false).to_string()),
        Item::Toaster => config.toasts.as_mut().map(|t| std::mem::replace(&mut t.style, GOLDEN.into())),
        Item::Peace => None,
        Item::Hold | Item::Cooker | Item::Shirts | Item::Chain | Item::Bug | Item::Before | Item::MoreRam | Item::Hydraulics | Item::TallRat | Item::Film | Item::Reader | Item::Miles | Item::Pixel => {
            config.shop.get_or_insert_default().bought.push(item.setting()?.into());
            Some(receipt(item))
        }
        Item::Pie => {
            let i = swap(config)?;
            let was = config.meters[i].show_when.take()?;
            Some(format!("{} {} {}", was.at, was.until.unwrap_or(was.at), was.expr))
        }
        Item::Comb => Some(std::mem::replace(&mut config.pimper_signal, COMB.into())),
        Item::Microwave => None,
        Item::Rings => config.toasts.as_mut().map(|t| std::mem::replace(&mut t.pimped_rings, MANY.into())),
        Item::Redneck => Some(std::mem::replace(&mut config.language, REDNECK.into())),
        Item::Keys => Some(std::mem::replace(&mut config.twatch.get_or_insert_default().twaterama_key, KEYS.into())),
        Item::For(thing) => {
            config.iss.get_or_insert_default().bought.push(thing.name().into());
            Some(receipt(item))
        }
    }
}

/// What's on the receipt of one there was nothing instead of: when it was bought, for what goes by that.
fn receipt(item: Item) -> String {
    if DATED.iter().any(|(_, of)| *of == item) { pms_screen::now_ms().to_string() } else { String::new() }
}

/// `item` sent back: `was` is what its receipt says there was; with none (bought in the settings, say), what it comes with.
fn send_back(item: Item, config: &mut Config, was: Option<String>) {
    match item {
        Item::Pot => config.crab_gets_out = true,
        Item::Toaster => {
            if let Some(t) = &mut config.toasts {
                t.style = PALE.into();
            }
        }
        Item::Peace => {}
        Item::Hold | Item::Cooker | Item::Shirts | Item::Chain | Item::Bug | Item::Before | Item::MoreRam | Item::Hydraulics | Item::TallRat | Item::Film | Item::Reader | Item::Miles | Item::Pixel => {
            if let Some(shop) = &mut config.shop {
                shop.bought.retain(|b| Some(b.as_str()) != item.setting());
            }
        }
        Item::Pie => {
            if let Some(i) = swap(config) {
                config.meters[i].show_when = Some(was.and_then(|w| still_when(&w)).unwrap_or_else(in_need));
            }
        }
        Item::Comb => config.pimper_signal = was.filter(|w| crate::config::PIMPER_SIGNALS.contains(&w.as_str())).unwrap_or_else(|| crate::config::USUAL_PIMPER_SIGNAL.into()),
        Item::Microwave => {}
        Item::Rings => {
            if let Some(t) = &mut config.toasts {
                t.pimped_rings = was.filter(|w| ["some", "off"].contains(&w.as_str())).unwrap_or_else(|| "some".into());
            }
        }
        Item::Redneck => config.language = was.filter(|w| *w != REDNECK && crate::lang::LANGUAGES.iter().any(|l| l.code == w)).unwrap_or_else(|| crate::lang::AUTO.into()),
        Item::Keys => {
            if let Some(t) = &mut config.twatch {
                t.twaterama_key = was.filter(|w| crate::tray::keys_ok(w)).unwrap_or_default();
            }
        }
        Item::For(thing) => {
            if let Some(iss) = &mut config.iss {
                iss.bought.retain(|b| b != thing.name());
            }
        }
    }
}

/// When the pie was to be out, as its receipt says.
fn still_when(was: &str) -> Option<ShowWhen> {
    let mut words = was.splitn(3, ' ');
    let (at, until) = (words.next()?.parse::<f64>().ok()?, words.next()?.parse::<f64>().ok()?);
    let expr = words.next().filter(|e| !e.trim().is_empty())?.to_string();
    (at.is_finite() && until.is_finite()).then_some(ShowWhen { expr, at, until: Some(until) })
}

/// The receipts, beside the settings: what was there before each thing that's been bought, a line each, its number and that.
fn receipts() -> PathBuf {
    // In the tests, one of their own: never yours.
    if cfg!(test) {
        return std::env::temp_dir().join(format!("pms-receipts-tests-{}.txt", std::process::id()));
    }
    crate::config::beside_config("receipts.txt")
}

fn read_receipts() -> Vec<(usize, String)> {
    let text = std::fs::read_to_string(receipts()).unwrap_or_default();
    text.lines().filter_map(|l| l.split_once('=')).filter_map(|(name, was)| Some((named(name)?.number(), was.to_string()))).collect()
}

/// What each is called on its receipt.
fn name(item: Item) -> &'static str {
    match item {
        Item::Comb => "comb",
        Item::Microwave => "microwave",
        Item::Rings => "rings",
        Item::Redneck => "redneck",
        Item::Keys => "keys",
        Item::Pot => "crab_pot",
        Item::Peace => "peace",
        Item::Toaster => "golden_toaster",
        Item::Pie => "emergency_pie",
        Item::For(thing) => thing.name(),
        Item::Hold | Item::Cooker | Item::Shirts | Item::Chain | Item::Bug | Item::Before | Item::MoreRam | Item::Hydraulics | Item::TallRat | Item::Film | Item::Reader | Item::Miles | Item::Pixel => item.setting().unwrap_or_default(),
    }
}

fn named(said: &str) -> Option<Item> {
    Item::ALL.into_iter().find(|i| name(*i) == said)
}

fn write_receipts(all: &[(usize, String)]) {
    let text: String = all.iter().filter_map(|(n, was)| Some(format!("{}={was}\n", name(Item::of_number(*n)?)))).collect();
    let done = if text.is_empty() { std::fs::remove_file(receipts()).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }).map_err(|e| e.to_string()) } else { crate::config::write_whole(&receipts(), text) };
    if let Err(e) = done {
        crate::log(format!("H$N: couldn't keep a receipt: {e}"));
    }
}

/// What `item`'s receipt says; and something else for it to say, while there is one.
pub(super) fn on_the_receipt(item: Item) -> String {
    read_receipts().into_iter().find(|(n, _)| *n == item.number()).map(|(_, was)| was).unwrap_or_default()
}

pub(super) fn write_on_the_receipt(item: Item, says: String) {
    keep_receipt(item, says);
}

/// `item`'s receipt, `was` on it, in place of any there was.
fn keep_receipt(item: Item, was: String) {
    let mut all = read_receipts();
    all.retain(|(n, _)| *n != item.number());
    // A line each: what's of several is as good on one.
    all.push((item.number(), was.replace(['\r', '\n'], " ")));
    write_receipts(&all);
}

/// How far something that's come to by the time since `item` was bought is `now` (none, where there's none of it), if that's further than its
/// owner's been told of: they're told now, then. How far they've been is `told`, and after when it was bought on its receipt, for next time.
pub(crate) fn come_to(told: &mut Option<usize>, now: Option<usize>, item: Item) -> Option<usize> {
    let Some(now) = now else {
        *told = None;
        return None;
    };
    let was = told.unwrap_or_else(|| on_the_receipt(item).split(' ').nth(1).and_then(|n| n.parse().ok()).unwrap_or(0));
    *told = Some(was.max(now));
    if now <= was {
        return None;
    }
    let bought = on_the_receipt(item).split(' ').next().unwrap_or_default().to_string();
    keep_receipt(item, format!("{bought} {now}"));
    Some(now)
}

/// `item` put out or taken away by whoever has it, if it's no setting: there's nothing to save.
pub(crate) fn by_itself(item: Item, bought: bool) -> bool {
    match item {
        Item::Microwave => crate::microwave::ask(if bought { crate::microwave::Ask::Out } else { crate::microwave::Ask::Away }),
        // The daemon's own to do (`Daemon::be_quiet_a_minute`).
        Item::Peace => {}
        _ => return false,
    }
    true
}

/// `item` bought or sent back, in `config`. Its receipt's written as it's bought, and still there once it's sent back, until that's
/// saved (`hand_in`): a save that fails leaves it to be sent back again.
pub(crate) fn serve(item: Item, bought: bool, config: &mut Config) {
    // It's so already: a key pressed twice, or both of them within a moment. What the receipt says there was before it stays, and
    // so does what there is.
    if has(item, config) == bought {
        return;
    }
    // Never what: that's nobody's business, and logs get sent to people.
    crate::log(if bought { "H$N: something's bought" } else { "H$N: something's sent back" });
    if bought {
        if let Some(was) = buy(item, config) {
            keep_receipt(item, was);
        }
    } else {
        send_back(item, config, read_receipts().into_iter().find(|(n, _)| *n == item.number()).map(|(_, was)| was));
    }
    // When it was bought is read again: it's another time, or none.
    if let Some(i) = DATED.iter().position(|(_, of)| *of == item) {
        BOUGHT_AT.lock().unwrap_or_else(PoisonError::into_inner)[i] = None;
    }
}

/// `item`'s receipt handed in, now that what it was for is back as it says and saved.
pub(crate) fn hand_in(item: Item) {
    let mut all = read_receipts();
    let had = all.len();
    all.retain(|(n, _)| *n != item.number());
    if all.len() != had {
        write_receipts(&all);
    }
}

/// The receipts handed in of what `config`, just read, has no more of: it was changed in the settings, or by hand. Kept, one would have what's
/// there next sent back to what there was long before it. What goes by when it was bought is seen to by itself (`dated`).
pub(crate) fn hand_in_whats_gone(config: &Config) {
    // Settings with something wrong in them can say less than they were meant to: they're for whoever's writing them to put right first.
    if !config.issues.is_empty() {
        return;
    }
    let mut all = read_receipts();
    let had = all.len();
    all.retain(|(n, _)| Item::of_number(*n).is_some_and(|item| DATED.iter().any(|(_, of)| *of == item) || has(item, config)));
    if all.len() != had {
        write_receipts(&all);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::Thing;
    use super::*;

    /// The tests that write receipts take turns: there's one file of them.
    pub(in crate::shop) static RECEIPTS: Mutex<()> = Mutex::new(());

    fn settings(text: &str) -> Config {
        crate::config::parse(text).unwrap()
    }

    #[test]
    fn what_is_bought_is_there_and_sent_back_is_as_it_was() {
        let mut config = settings("language = \"en_US\"\npimper_signal = \"notch\"\n[toasts]\npimped_rings = \"off\"\n[twatch]\ntwaterama_key = \"Ctrl+Alt+Y\"\n[iss]\ngi = false\n[[meter]]\nlabel = \"TwaTV\"\nstyle = \"screen\"\nset = \"twatch\"\n[[meter]]\nlabel = \"RAM\"\nexpr = \"ram_total - mem_avail\"\nmax = \"ram_total\"\n[[meter]]\nlabel = \"SWAP\"\nstyle = \"pie\"\nexpr = \"swap_used\"\nmax = \"swap_total\"\nshow_when = { expr = \"1 - mem_avail / ram_total\", at = 0.9, until = 0.7 }\n");
        // Not what's over in a minute; nor what needs Windows' windows to move, on a PC where they don't.
        for item in Item::ALL.into_iter().filter(|i| ![Item::Microwave, Item::Peace].contains(i) && (*i != Item::Hydraulics || windows_move())) {
            // The rings go round gold cards, so there have to be some.
            if let Some(t) = &mut config.toasts {
                t.style = if item == Item::Rings { "pimped" } else { "standard" }.into();
            }
            let before = crate::config::to_toml(&config).unwrap();
            assert!(!has(item, &config), "{item:?}");
            let was = buy(item, &mut config);
            assert!(was.is_some() && has(item, &config), "{item:?}");
            assert!(buy(item, &mut config).is_none(), "{item:?}: one's enough");
            // It's still settings that load.
            crate::config::parse(&crate::config::to_toml(&config).unwrap()).unwrap();
            send_back(item, &mut config, was);
            assert_eq!(crate::config::to_toml(&config).unwrap(), before, "{item:?}");
        }
        // Two of what's only bought, and the one sent back is the one that goes.
        buy(Item::Chain, &mut config);
        buy(Item::Bug, &mut config);
        send_back(Item::Chain, &mut config, None);
        assert_eq!(config.shop.as_ref().map(|s| s.bought.clone()), Some(vec!["one_bug".to_string()]));
    }

    #[test]
    fn whats_only_bought_has_a_name_the_settings_know() {
        for name in super::super::settings() {
            let config = settings(&format!("[shop]\nbought = [\"{name}\"]"));
            assert!(config.issues.is_empty(), "{:?}", config.issues);
            assert!(named(name).is_some_and(|item| has(item, &config)), "{name}");
        }
        assert!(!settings("[shop]\nbought = [\"a boat\"]").issues.is_empty());
    }

    #[test]
    fn a_second_meter_for_the_same_ram_is_beside_the_first_and_is_nobodys() {
        let text = "[[meter]]\nlabel = \"CPU\"\nexpr = \"1\"\nmax = 1\n[[meter]]\nlabel = \"RAM\"\nexpr = \"ram_total - mem_avail\"\nmax = \"ram_total\"\n[[meter]]\nlabel = \"TV\"\nstyle = \"screen\"";
        let mut config = settings(text);
        assert!(counted_twice(&config).is_none());
        let yours = config.meters.len();
        buy(Item::MoreRam, &mut config);
        let labels: Vec<String> = counted_twice(&config).unwrap().meters.into_iter().map(|m| m.label).collect();
        assert_eq!((labels.join(" ").as_str(), config.meters.len()), ("CPU RAM RAM TV", yours));
    }

    #[test]
    fn a_key_pressed_twice_loses_nothing() {
        let _turn = RECEIPTS.lock().unwrap_or_else(PoisonError::into_inner);
        let mut config = settings("language = \"en_US\"\n[twatch]\n");
        let yours = crate::config::to_toml(&config).unwrap();
        // Sent back when there's none, as of both keys within a moment only the last is heard: nothing's touched.
        serve(Item::Redneck, false, &mut config);
        assert_eq!(crate::config::to_toml(&config).unwrap(), yours);
        // Bought twice: the receipt's still for what there was first.
        serve(Item::Redneck, true, &mut config);
        serve(Item::Redneck, true, &mut config);
        // Sent back, but not saved: sent back again, it's still as it was.
        let bought = config.clone();
        serve(Item::Redneck, false, &mut config);
        assert_eq!(crate::config::to_toml(&config).unwrap(), yours);
        let mut again = bought;
        serve(Item::Redneck, false, &mut again);
        assert_eq!(crate::config::to_toml(&again).unwrap(), yours);
        hand_in(Item::Redneck);
        assert!(read_receipts().is_empty() && !receipts().exists());
    }

    /// What's come to while PimpMyShell wasn't running is told of when it is, and nothing's told of twice.
    #[test]
    fn whats_come_to_is_told_of_once() {
        let _turn = RECEIPTS.lock().unwrap_or_else(PoisonError::into_inner);
        keep_receipt(Item::Miles, "1800000000000".into());
        let mut told = None;
        assert_eq!(come_to(&mut told, Some(0), Item::Miles), None);
        assert_eq!((come_to(&mut told, Some(1), Item::Miles), come_to(&mut told, Some(1), Item::Miles)), (Some(1), None));
        // Another time PimpMyShell's run: told of already; and then, two further on since.
        assert_eq!(come_to(&mut None, Some(1), Item::Miles), None);
        assert_eq!((come_to(&mut None, Some(3), Item::Miles), come_to(&mut None, Some(3), Item::Miles)), (Some(3), None));
        assert_eq!(on_the_receipt(Item::Miles), "1800000000000 3");
        // Sent back, and bought again.
        assert_eq!(come_to(&mut told, None, Item::Miles), None);
        keep_receipt(Item::Miles, "1800000900000".into());
        assert_eq!((come_to(&mut told, Some(0), Item::Miles), come_to(&mut told, Some(1), Item::Miles)), (None, Some(1)));
        // And what's of several lines is one line on a receipt, and still a condition.
        keep_receipt(Item::Pie, "0.9 0.7 1 -\r\n mem_avail / ram_total".into());
        assert_eq!(still_when(&on_the_receipt(Item::Pie)).map(|w| w.expr), Some("1 -   mem_avail / ram_total".into()));
        hand_in(Item::Miles);
        hand_in(Item::Pie);
    }

    #[test]
    fn a_receipt_goes_with_what_it_was_for() {
        let _turn = RECEIPTS.lock().unwrap_or_else(PoisonError::into_inner);
        let mut config = settings("pimper_signal = \"notch\"\nlanguage = \"en_US\"");
        serve(Item::Comb, true, &mut config);
        serve(Item::Redneck, true, &mut config);
        hand_in_whats_gone(&config);
        assert_eq!(read_receipts().len(), 2, "both still there");
        // Something else picked in the settings, and the comb again later, but not here: what was there before the first one's long gone.
        config.pimper_signal = "subtle".into();
        hand_in_whats_gone(&config);
        assert_eq!(read_receipts(), [(Item::Redneck.number(), "en_US".to_string())]);
        config.pimper_signal = COMB.into();
        serve(Item::Comb, false, &mut config);
        assert_eq!(config.pimper_signal, crate::config::USUAL_PIMPER_SIGNAL);
        serve(Item::Redneck, false, &mut config);
        assert_eq!(config.language, "en_US");
        // Settings that didn't all load say nothing of what's gone.
        hand_in_whats_gone(&settings("[shop]\nbought = [\"a boat\"]"));
        assert_eq!(read_receipts().len(), 1);
        hand_in(Item::Redneck);
    }

    #[test]
    fn a_receipt_is_no_way_to_set_something_else() {
        let mut config = settings("pimper_signal = \"comb\"\nlanguage = \"en_RN\"\n[twatch]\ntwaterama_key = \"Ctrl+Alt+T\"");
        for item in [Item::Comb, Item::Redneck, Item::Keys] {
            send_back(item, &mut config, Some("anything".into()));
        }
        let as_it_comes = settings("[twatch]");
        assert_eq!(crate::config::to_toml(&config).unwrap(), crate::config::to_toml(&as_it_comes).unwrap());
    }

    #[test]
    fn what_goes_with_nothing_is_sold_out() {
        let mut config = settings("");
        let bits = |of: &[Item]| of.iter().fold(0u32, |bits, i| bits | 1 << i.number());
        // (Whether windows move is this PC's to say, and whether there's a pagefile.)
        let out = |config: &Config| stock(config).out & !bits(&[Item::Hydraulics]) & !if has_pagefile() { 0 } else { bits(&[Item::Pie]) };
        assert_eq!(out(&config), bits(&[Item::Rings, Item::Keys, Item::Toaster, Item::MoreRam]) | if has_pagefile() { bits(&[Item::Pie]) } else { 0 });
        // Cards, but pale ones: gold's to be had, and the rings that go round it aren't yet.
        let mut cards = settings("[toasts]\nstyle = \"standard\"\n[[meter]]\nlabel = \"RAM\"\nexpr = \"mem_avail\"\nmax = \"ram_total\"\n[[meter]]\nlabel = \"SWAP\"\nstyle = \"pie\"\nexpr = \"swap_used\"\nmax = \"swap_total\"\nshow_when = { expr = \"cpu\", at = 0.9 }");
        assert_eq!(out(&cards), bits(&[Item::Rings, Item::Keys]));
        buy(Item::Toaster, &mut cards);
        assert_eq!(out(&cards), bits(&[Item::Keys]));
        // A pot's no place for a chain.
        buy(Item::Pot, &mut cards);
        assert_eq!(out(&cards), bits(&[Item::Keys, Item::Chain]));
        assert!(buy(Item::Rings, &mut config).is_none() && config.toasts.is_none(), "it switches on nothing else");
        assert!(buy(Item::Keys, &mut config).is_none() && config.twatch.is_none());
        for thing in Thing::ALL {
            assert_eq!(named(thing.name()), Some(Item::For(thing)));
        }
    }
}
