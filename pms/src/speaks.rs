//! What PimpMyShell tells you itself, made in every language it speaks. The language is one for the whole process, so this test
//! runs in a process of its own: the tests' own program again, with only `alone` in it. Changing it here changes nothing for the
//! other tests, which read English, and nothing runs beside it there. Not in pms/tests, as it was: an integration test has `cargo
//! test` build pms's exes into target/release, as the ones you'd run, with what the tests switch on in their dependencies.

use std::path::Path;

use crate::notices::{self, Notice};

/// Every notice there is, each way it can be made.
fn every_notice() -> Vec<Notice> {
    let names = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let file = Path::new(r"C:\nowhere\pms.toml");
    vec![
        notices::favorite_live(&names(&["crab"]), None),
        notices::favorite_live(&names(&["crab", "lobster"]), None),
        notices::favorite_live(&names(&["crab", "lobster", "shrimp"]), None),
        notices::console_spared(),
        notices::claim(),
        notices::upgrayedd(notices::Upgrayedd::Ready("9.9.9")),
        notices::upgrayedd(notices::Upgrayedd::Out("9.9.9")),
        notices::upgrayedd(notices::Upgrayedd::Stuck("9.9.9")),
        notices::upgrayedd(notices::Upgrayedd::UpToDate { newest: "9.9.9", latest: false }),
        notices::upgrayedd(notices::Upgrayedd::UpToDate { newest: "9.9.9", latest: true }),
        notices::upgrayedd(notices::Upgrayedd::Been("9.9.9")),
        notices::microwave(crate::lang::microwave::DING.t(), crate::lang::microwave::POPCORN_DONE.t(), None),
        notices::explorer_heavy(44, 360),
        notices::watchlist(Path::new(r"C:\nowhere\watchlist.txt"), &(1..=8).map(|n| (n, "not a channel!".to_string())).collect::<Vec<_>>()),
        notices::settings_issues(file, &names(&["unknown field `x`, expected `y`", "a", "b", "c", "d", "e", "f"])),
        notices::network_settings(Path::new(r"C:\nowhere\pms-network.toml"), "TOML parse error at line 1, column 1"),
        notices::notification_access(),
        notices::newer_streamlink("9.9.9", "8.6.3-1"),
        notices::no_streamlink(),
        notices::missing_part(crate::parts::TWATCH),
        notices::missing_part(crate::parts::POOM),
        notices::problem("The meters couldn't start", "error: no meter #3"),
        notices::taskbar_replaced(Some("StartAllBack")),
        notices::taskbar_replaced(None),
        notices::toasts_refused("no Grid", &["Windhawk", "TranslucentTB"]),
        notices::toasts_refused("no Grid", &[]),
        notices::toasts_failed("access denied"),
        notices::config(file, "TOML parse error at line 3", true),
        notices::config(file, "TOML parse error at line 3", false),
    ]
}

/// A `{name}` left in what's said: a placeholder nothing filled in.
fn unfilled(text: &str) -> Option<&str> {
    let at = text.find('{')?;
    let rest = &text[at + 1..];
    let end = rest.find('}')?;
    rest[..end].chars().all(|c| c.is_ascii_lowercase() || c == '_').then(|| &text[at..at + end + 2])
}

#[test]
fn every_notice_is_said_whole_in_every_language() {
    let me = std::env::current_exe().expect("the tests' own program");
    let status = std::process::Command::new(me).args(["speaks::alone", "--exact", "--ignored", "--test-threads=1"]).env("PMS_SPEAKS_ALONE", "1").status().expect("the tests' own program, again");
    assert!(status.success(), "in a process of its own, it failed: run speaks::alone --ignored with PMS_SPEAKS_ALONE=1 to see why");
}

#[test]
#[ignore = "every_notice_is_said_whole_in_every_language runs it, in a process of its own"]
fn alone() {
    assert!(std::env::var_os("PMS_SPEAKS_ALONE").is_some(), "this changes the language for the whole process: run it on its own, with PMS_SPEAKS_ALONE=1");
    for (at, language) in crate::lang::LANGUAGES.iter().enumerate() {
        crate::lang::set(at);
        assert_eq!(crate::lang::current(), at);
        for n in every_notice() {
            let said = [&n.title, &n.body, &n.heading, &n.detail, &n.hint];
            assert!(!n.title.is_empty() && !n.body.is_empty() && !n.hint.is_empty(), "{}: {} has nothing to say", language.code, n.key);
            for text in said {
                assert_eq!(unfilled(text), None, "{}: {}: {text}", language.code, n.key);
                assert!(!text.contains("  "), "{}: {}: a gap in {text:?}", language.code, n.key);
            }
            assert!(n.fix.as_ref().is_none_or(|(label, _)| !label.is_empty()), "{}: {}'s fix has no words", language.code, n.key);
        }
        // And the rest of what's said: why Explorer wasn't restarted, what can't work without a part, the Network page.
        for why in [crate::lang::explorer::COPYING, crate::lang::explorer::FOLDER_OPEN, crate::lang::explorer::DIALOG_OPEN] {
            assert!(!crate::explorer::why_not(why).is_empty());
        }
        for part in [crate::parts::TWATCH, crate::parts::PIMPBOX, crate::parts::POOM, "nothing.exe"] {
            assert!(!crate::parts::without(part).is_empty());
        }
        assert_eq!(unfilled(&crate::update::addresses()), None, "{}", language.code);
        assert!(crate::net::USES.iter().all(|(_, title, part, about)| !title.t().is_empty() && !part.t().is_empty() && !about.t().is_empty()));
        assert!(crate::net::check("http://nope").is_err_and(|e| !e.is_empty()));
    }
    // And a change is heard at once, by whatever's said next.
    let last = crate::lang::LANGUAGES.len() - 1;
    let theirs = notices::console_spared().title;
    crate::lang::set(0);
    let ours = notices::console_spared().title;
    assert_eq!(ours, "The PIMPBOX is still running, though memory is low");
    if last > 0 {
        assert_ne!(theirs, ours, "{} says it its own way", crate::lang::LANGUAGES[last].code);
    }
}
