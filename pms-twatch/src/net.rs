//! What fetches for it: HTTPS only (but for a build made to try it against a stand-in on this PC, `plain-http`, and an
//! instrumented one, PGO training's, which plays a stand-in on this PC and fetches plain HTTP from nowhere else: `allowed`),
//! nobody's certificates but its own (WebPKI's), and through the proxy when it's given one, never around it.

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
    let body = response.into_body().with_config().limit(limit).read_to_vec().map_err(|e| e.to_string())?;
    Ok((body, began.elapsed()))
}
