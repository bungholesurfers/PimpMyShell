//! What P&D's HOSTILE TAKEOVERS are about (takeover.rs): the PC's own programs as companies, their memory as what they own. The daemon
//! looks at them once a minute (`Watch`), only while there's a TV on and somebody there to see it: one list, which Windows hands over whole in
//! a millisecond or so, without opening any of them. What's changed since the look some minutes before is the news: who's grown, who's shrunk,
//! who's new and who's gone; and with less than three of those, who holds the most.
//!
//! The figures are the programs' private working sets, as Task Manager's Memory has them. Their names go to the studio, for the TVs, and
//! nowhere else: not to the logs, nor to any file.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How often it looks, and how far back the look is that it's held against.
const EVERY: Duration = Duration::from_secs(60);
const BACK: Duration = Duration::from_secs(6 * 60);
/// The least that's a deal, in bytes, and the least a company has to have (or have had) to be known for coming or going.
const DEAL: u64 = 64 << 20;
const KNOWN: u64 = 48 << 20;
/// How many deals a show has.
pub(crate) const DEALS: usize = 3;
/// The longest a company's name is, in letters.
const NAME: usize = 18;

/// What a company's done.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) enum How {
    Acquires,
    Divests,
    /// It wasn't running, and is.
    Public,
    /// It was, and isn't.
    Liquidated,
    /// Nothing: it just has the most.
    Holds,
}

impl How {
    const ALL: [(How, &'static str); 5] = [(How::Acquires, "acquires"), (How::Divests, "divests"), (How::Public, "public"), (How::Liquidated, "liquidated"), (How::Holds, "holds")];
}

/// A deal: whose, what it is, and how many MB it comes to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Deal {
    pub who: String,
    pub how: How,
    pub mb: u32,
}

/// Programs whose file is called something nobody knows them by, and what they're known as; two of one name are one company.
const KNOWN_AS: [(&str, &str); 6] =
    [("MSMPENG", "DEFENDER"), ("DWM", "WINDOWS DESKTOP"), ("MSEDGE", "EDGE"), ("MSEDGEWEBVIEW2", "EDGE WEBVIEW"), ("STEAMWEBHELPER", "STEAM"), ("CODE", "VS CODE")];

/// A program's name as a company's: by what it's known as, or without its `.exe`, in capitals, cut to fit; none for one with letters P&D hasn't got.
fn company(program: &str) -> Option<String> {
    let program = program.trim();
    let bare = program.len().checked_sub(4).filter(|n| program.is_char_boundary(*n) && program[*n..].eq_ignore_ascii_case(".exe")).map_or(program, |n| &program[..n]);
    let name: String = bare.replace(['_', '.'], " ").to_uppercase();
    let name = KNOWN_AS.iter().find(|(file, _)| *file == name).map_or(name, |(_, known)| known.to_string());
    (!name.trim().is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '+'))).then(|| name.chars().take(NAME).collect::<String>().trim().to_string())
}

/// What each company has, from each process's number, name and bytes: `ours` are PimpMyShell's, and one company. Windows' services aren't in it:
/// there are dozens of them behind one name.
fn holdings<'a>(all: impl Iterator<Item = (u32, &'a str, u64)>, ours: &HashSet<u32>) -> HashMap<String, u64> {
    let mut out = HashMap::new();
    for (pid, name, bytes) in all {
        let who = if ours.contains(&pid) { Some("PIMPMYSHELL".to_string()) } else if name.eq_ignore_ascii_case("svchost.exe") { None } else { company(name) };
        if let Some(who) = who {
            *out.entry(who).or_insert(0) += bytes;
        }
    }
    out
}

/// The news between `before` (if there's been a look to hold it against) and `now`: the biggest deals first, and then whoever holds the most.
fn news(before: Option<&HashMap<String, u64>>, now: &HashMap<String, u64>) -> Vec<Deal> {
    let deal = |who: &String, how, bytes: u64| Deal { who: who.clone(), how, mb: (bytes >> 20) as u32 };
    let mut deals = Vec::new();
    if let Some(before) = before {
        for (who, has) in now {
            match before.get(who) {
                None if *has >= KNOWN => deals.push(deal(who, How::Public, *has)),
                Some(had) if *has >= had + DEAL => deals.push(deal(who, How::Acquires, has - had)),
                Some(had) if *had >= has + DEAL => deals.push(deal(who, How::Divests, had - has)),
                _ => {}
            }
        }
        deals.extend(before.iter().filter(|(who, had)| **had >= KNOWN && !now.contains_key(*who)).map(|(who, had)| deal(who, How::Liquidated, *had)));
    }
    let biggest = |a: &Deal, b: &Deal| b.mb.cmp(&a.mb).then_with(|| a.who.cmp(&b.who));
    deals.sort_by(biggest);
    deals.truncate(DEALS);
    let mut rest: Vec<Deal> = now.iter().filter(|(who, has)| **has >= KNOWN && !deals.iter().any(|d| d.who == **who)).map(|(who, has)| deal(who, How::Holds, *has)).collect();
    rest.sort_by(biggest);
    deals.extend(rest.into_iter().take(DEALS - deals.len()));
    deals
}

/// The daemon's looks.
#[derive(Default)]
pub(crate) struct Watch {
    looks: VecDeque<(Instant, HashMap<String, u64>)>,
}

impl Watch {
    /// Looks, if it's time to and there's anybody to tell; with nobody, what it knew goes.
    pub fn look(&mut self, wanted: bool) {
        if !wanted {
            self.looks.clear();
            return;
        }
        let at = Instant::now();
        if self.looks.back().is_some_and(|(last, _)| at - *last < EVERY) {
            return;
        }
        let look = crate::procs::Look::new();
        let ours: HashSet<u32> = look.ours().iter().map(|p| p.pid).collect();
        self.take(at, holdings(look.all().iter().map(|p| (p.pid, p.name.as_str(), p.private)), &ours));
    }

    fn take(&mut self, at: Instant, now: HashMap<String, u64>) {
        while self.looks.front().is_some_and(|(then, _)| at - *then > BACK) {
            self.looks.pop_front();
        }
        if !now.is_empty() {
            tell(news(self.looks.front().map(|(_, had)| had), &now));
            self.looks.push_back((at, now));
        }
    }
}

/// What's in the news, and which news it is, counting from the start of this process.
static NEWS: Mutex<(u64, Vec<Deal>)> = Mutex::new((0, Vec::new()));

pub(crate) fn tell(deals: Vec<Deal>) {
    let mut n = NEWS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if n.1 != deals {
        *n = (n.0 + 1, deals);
    }
}

pub(crate) fn told() -> (u64, Vec<Deal>) {
    NEWS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
}

/// The deals of loop `n` of the show: what was in the news when it was first asked for, even if that was nothing, and the same on every set and
/// in the Media Pimper until it's over: their tickers go in step, entry by entry.
pub(crate) fn of_loop(n: i64) -> Vec<Deal> {
    static KEPT: Mutex<Kept> = Mutex::new(Kept(VecDeque::new()));
    KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner).of(n, || told().1)
}

/// The last few loops' deals: a set may still be on the one before.
struct Kept(VecDeque<(i64, Vec<Deal>)>);

impl Kept {
    fn of(&mut self, n: i64, news: impl FnOnce() -> Vec<Deal>) -> Vec<Deal> {
        if let Some((_, deals)) = self.0.iter().find(|(of, _)| *of == n) {
            return deals.clone();
        }
        let deals = news();
        self.0.push_back((n, deals.clone()));
        if self.0.len() > 4 {
            self.0.pop_front();
        }
        deals
    }
}

/// The deals as they go to the studio, and as they come out there: a line each.
pub(crate) fn said(deals: &[Deal]) -> String {
    let name = |how| How::ALL.iter().find(|(h, _)| *h == how).map_or("", |(_, n)| n);
    deals.iter().map(|d| format!("{} {} {}\n", name(d.how), d.mb, d.who)).collect()
}

pub(crate) fn heard(said: &str) -> Vec<Deal> {
    said.lines()
        .filter_map(|l| {
            let mut words = l.splitn(3, ' ');
            let (how, mb, who) = (words.next()?, words.next()?, words.next()?);
            Some(Deal { how: How::ALL.iter().find(|(_, n)| *n == how)?.0, mb: mb.parse().ok()?, who: company(who)? })
        })
        .take(DEALS)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loop_of_the_show_keeps_the_deals_it_began_with() {
        let mut kept = Kept(VecDeque::new());
        assert!(kept.of(7, Vec::new).is_empty());
        let later = vec![deal("CHROME", How::Acquires, 412)];
        assert!(kept.of(7, || later.clone()).is_empty(), "none is what it began with");
        assert_eq!(kept.of(8, || later.clone()), later);
        for n in 9..20 {
            kept.of(n, Vec::new);
        }
        assert_eq!(kept.0.len(), 4);
    }

    const MB: u64 = 1 << 20;

    fn of(all: &[(&str, u64)]) -> HashMap<String, u64> {
        all.iter().map(|(n, mb)| (n.to_string(), mb * MB)).collect()
    }

    fn deal(who: &str, how: How, mb: u32) -> Deal {
        Deal { who: who.into(), how, mb }
    }

    #[test]
    fn a_program_is_a_company_and_all_of_its_processes_are_one() {
        assert_eq!(company("MsMpEng.exe").as_deref(), Some("DEFENDER"));
        assert!(KNOWN_AS.iter().all(|(_, known)| company(known).as_deref() == Some(*known)), "a name the studio's told is a company's already");
        assert_eq!(company("chrome.exe").as_deref(), Some("CHROME"));
        assert_eq!(company("Notepad++.EXE").as_deref(), Some("NOTEPAD++"));
        assert_eq!(company("Memory Compression").as_deref(), Some("MEMORY COMPRESSION"));
        assert_eq!(company("микро.exe"), None);
        assert_eq!(company(".exe"), None);
        let all = [(1, "chrome.exe", 5), (2, "Chrome.exe", 7), (3, "svchost.exe", 900), (4, "pmsd.exe", 2), (5, "pms-studio.exe", 3)];
        let has = holdings(all.into_iter(), &[4, 5].into());
        assert_eq!(has, HashMap::from([("CHROME".to_string(), 12), ("PIMPMYSHELL".to_string(), 5)]));
    }

    #[test]
    fn the_biggest_deals_are_the_news_and_whoever_holds_the_most_is_the_rest() {
        let before = of(&[("CHROME", 900), ("CODE", 700), ("NOTEPAD", 60), ("EXPLORER", 200), ("TINY", 4)]);
        let now = of(&[("CHROME", 1312), ("CODE", 500), ("PAINT", 88), ("EXPLORER", 210), ("TINY", 9)]);
        assert_eq!(news(Some(&before), &now), [deal("CHROME", How::Acquires, 412), deal("CODE", How::Divests, 200), deal("PAINT", How::Public, 88)]);
        // Nothing much happened: whoever's biggest. Nobody's in it twice.
        assert_eq!(news(Some(&now), &now), [deal("CHROME", How::Holds, 1312), deal("CODE", How::Holds, 500), deal("EXPLORER", How::Holds, 210)]);
        assert_eq!(news(None, &now).len(), DEALS);
        let closed = of(&[("CHROME", 1312), ("CODE", 500)]);
        assert_eq!(news(Some(&now), &closed)[0], deal("EXPLORER", How::Liquidated, 210));
        assert!(news(None, &HashMap::new()).is_empty());
    }

    #[test]
    fn deals_come_out_of_the_pipe_as_they_went_in() {
        let deals = vec![deal("CHROME", How::Acquires, 412), deal("MEMORY COMPRESSION", How::Holds, 2048), deal("A-B C", How::Liquidated, 50)];
        assert_eq!(heard(&said(&deals)), deals);
        assert!(heard("acquires lots CHROME\nmerges 5 X\nholds 5\n").is_empty());
    }

    #[test]
    fn this_pcs_programs_can_be_looked_at_and_with_nobody_there_nothings_kept() {
        let mut w = Watch::default();
        w.look(true);
        assert_eq!(w.looks.len(), 1);
        w.look(true);
        assert_eq!(w.looks.len(), 1, "once a minute");
        w.look(false);
        assert!(w.looks.is_empty());
    }
}
