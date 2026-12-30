//! One Bug (`Item::Bug`), the daemon's half: when it's to be out, and when it's to see whether there's somewhere brighter by now. The taskbar
//! has the rest (pms-tap's moth.rs).

use std::time::{Duration, Instant};

/// How soon after it's bought it's out, and how long between one look at what's brightest and the next, in seconds; which is how long it stays
/// in the TV too, once it's been shooed.
const SOON: Duration = Duration::from_secs(2);
const LOOKS: (u64, u64) = (45, 140);

#[derive(Default)]
pub(crate) struct Watch {
    due: Option<Instant>,
    /// It's been sent out, and not been called back since.
    out: bool,
}

impl Watch {
    /// Has it out of the TV called `set`, if there's one for it and it may be: there's somebody to see it, nobody's playing a game, there's
    /// power to spare, and the crab's not about. `tell` is the taskbar.
    pub fn look(&mut self, bought: bool, set: Option<&str>, may: bool, tell: impl Fn(&str) -> Result<String, String>) {
        let (true, Some(set), true) = (bought, set, may) else {
            if std::mem::take(&mut self.out) {
                let _ = tell("bug home");
            }
            self.due = None;
            return;
        };
        let now = Instant::now();
        if now < *self.due.get_or_insert(now + SOON) {
            return;
        }
        self.due = Some(now + Duration::from_secs(crate::update::random_secs(LOOKS)));
        crate::tray::bug_art();
        match tell(&format!("bug out {}", pms_tap::ipc::quote(set))) {
            Ok(said) if !said.starts_with("error") => self.out = true,
            // (What's bought isn't said in the logs.)
            Ok(e) | Err(e) => crate::log(format!("H$N: something couldn't get out: {}", e.trim_start_matches("error: "))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn it_is_out_while_it_may_be_and_goes_home_when_it_may_not() {
        let said = RefCell::new(Vec::new());
        let tell = |line: &str| {
            said.borrow_mut().push(line.to_string());
            Ok("out of TV".to_string())
        };
        let mut w = Watch::default();
        w.look(false, Some("TV"), true, tell);
        w.look(true, None, true, tell);
        w.look(true, Some("TV"), true, tell);
        assert!(said.borrow().is_empty(), "in a moment");
        w.due = Some(Instant::now());
        w.look(true, Some("TV"), true, tell);
        w.look(true, Some("TV"), true, tell);
        assert_eq!(*said.borrow(), ["bug out TV"], "and not again till it's time to look round");
        w.look(true, Some("TV"), false, tell);
        w.look(true, Some("TV"), false, tell);
        assert_eq!(*said.borrow(), ["bug out TV", "bug home"]);
    }
}
