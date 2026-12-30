//! What fetches for it: HTTPS only (but for a build made to try it against a stand-in on this PC, `plain-http`, and an
//! instrumented one, PGO training's, which plays a stand-in on this PC and fetches plain HTTP from nowhere else: `allowed`),
//! nobody's certificates but its own (WebPKI's), and through the proxy when it's given one, never around it.

use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::R;

/// What fetches: the rest of the player names it by this, so that all that reaches the network is here.
pub(crate) type Agent = ureq::Agent;

/// What fetches through the proxy, and never without it.
pub(crate) fn proxied(address: &str) -> R<ureq::Agent> {
    let proxy = ureq::Proxy::new(address).map_err(|e| format!("the proxy: {e}"))?;
    Ok(agent(Some(proxy)))
}

/// What fetches with no proxy: for the player that fetches its own segments (engine.rs) when the settings send the video
/// straight.
pub(crate) fn direct() -> ureq::Agent {
    agent(None)
}

fn agent(proxy: Option<ureq::Proxy>) -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::WebPki).build();
    ureq::Agent::config_builder()
        .https_only(!cfg!(feature = "plain-http") && !cfg!(pms_pgo))
        .tls_config(tls)
        .proxy(proxy)
        // Said in the settings, on the Network page: one place has it.
        .user_agent(pms_screen::PLAYER_AGENT)
        .max_redirects(3)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(15)))
        // One that stops coming partway is given up on well before the whole of it would be: what a stream has in hand is seconds.
        .timeout_per_read(Some(Duration::from_secs(5)))
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .into()
}

/// Whether `url` may be fetched: in an instrumented build, which takes plain HTTP for the training's stand-in stream, plain HTTP
/// only from this PC. (Any other build has HTTPS alone from the agent itself.)
pub(crate) fn allowed(url: &str) -> R<()> {
    if cfg!(pms_pgo) && !cfg!(feature = "plain-http") && !url.starts_with("https://") && !url.starts_with("http://127.0.0.1:") {
        return Err("not HTTPS, and not from this PC".into());
    }
    Ok(())
}

/// What `url` has, at most `limit` bytes, and how long it took to come: an answer that isn't a success is an error, which
/// says its status.
pub(crate) fn get(agent: &ureq::Agent, url: &str, limit: u64) -> R<(Vec<u8>, Duration)> {
    allowed(url)?;
    let began = Instant::now();
    let response = agent.get(url).call().map_err(|e| e.to_string())?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!("HTTP {status}"));
    }
    let body = whole(response.into_body().with_config().limit(limit).reader()).map_err(|e| e.to_string())?;
    Ok((body, began.elapsed()))
}

/// `line` with each address in it cut to its host, and one that isn't the web's, or may have a login in it, left out whole: what's said may
/// go in the log, which has nothing in it of who's watched (Twitch's addresses do) or of the proxy. pms-fetch's main.rs has the same.
pub(crate) fn without_addresses(line: &str) -> String {
    let cut = |word: &str| {
        let Some((before, rest)) = word.split_once("://") else { return word.to_string() };
        let scheme = before.rsplit(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or_default();
        let before = &before[..before.len() - scheme.len()];
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        if !matches!(scheme, "http" | "https") || rest.contains('@') {
            return format!("{before}(an address)");
        }
        format!("{before}{scheme}://{host}{}", if rest.len() > host.len() { "/…" } else { "" })
    };
    line.split(' ').map(cut).collect::<Vec<_>>().join(" ")
}

/// How many bytes have come since that was last said: the answers' own, as they come.
static CAME: AtomicU64 = AtomicU64::new(0);

/// `count` more bytes have come.
pub(crate) fn came(count: u64) {
    CAME.fetch_add(count, Ordering::Relaxed);
}

/// All that `from` has, counted as it comes rather than once it's whole, so that a long segment isn't one big lump.
pub(crate) fn whole(mut from: impl Read) -> std::io::Result<Vec<u8>> {
    let (mut all, mut part) = (Vec::new(), vec![0; 64 << 10]);
    loop {
        match from.read(&mut part) {
            Ok(0) => return Ok(all),
            Ok(n) => {
                came(n as u64);
                all.extend_from_slice(&part[..n]);
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}

/// Says how much has come, each second that anything has: `traffic <bytes>`, for Twaterama to show how fast it's coming.
pub(crate) fn tally() -> R<()> {
    let says = || loop {
        std::thread::sleep(Duration::from_secs(1));
        let count = CAME.swap(0, Ordering::Relaxed);
        if count > 0 {
            crate::say(&format!("traffic {count}"));
        }
    };
    std::thread::Builder::new().name("twatch-traffic".into()).spawn(says).map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Comes a few bytes at a time, with an interruption, as a socket may.
    struct Bits(Vec<u8>, bool);

    impl Read for Bits {
        fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
            self.1 = !self.1;
            if self.1 {
                return Err(std::io::ErrorKind::Interrupted.into());
            }
            let n = self.0.len().min(into.len()).min(7);
            into[..n].copy_from_slice(&self.0[..n]);
            self.0.drain(..n);
            Ok(n)
        }
    }

    #[test]
    fn no_address_is_said_but_for_its_host() {
        assert_eq!(without_addresses("3 failed its playlist: configured for https only: http://usher.example/api/channel/hls/crab.m3u8?token=1"), "3 failed its playlist: configured for https only: http://usher.example/…");
        assert_eq!(without_addresses("note (https://a.example?channel=crab) and \"https://b.example\""), "note (https://a.example/… and \"https://b.example\"");
        assert_eq!(without_addresses("failed the proxy: socks5h://crab:secret@127.0.0.1:9050 isn't one"), "failed the proxy: (an address) isn't one");
        assert_eq!(without_addresses("failed url=https://crab:secret@a.example/x"), "failed url=(an address)");
        for line in ["3 surface 1234 0 0 85 48 348 50", "note decoder: 30 a second: 1/2", "traffic 12"] {
            assert_eq!(without_addresses(line), line);
        }
    }

    #[test]
    fn what_comes_is_whole_and_counted() {
        let sent: Vec<u8> = (0..200).collect();
        let before = CAME.load(Ordering::Relaxed);
        assert_eq!(whole(Bits(sent.clone(), false)).unwrap(), sent);
        assert!(CAME.load(Ordering::Relaxed) >= before + 200);
    }
}
