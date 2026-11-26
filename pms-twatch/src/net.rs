//! What fetches for it.

use crate::R;

/// What fetches through the proxy: HTTPS only, nobody's certificates but its own, and never without the proxy.
pub(crate) fn proxied(address: &str) -> R<ureq::Agent> {
    use std::time::Duration;
    let proxy = ureq::Proxy::new(address).map_err(|e| format!("the proxy: {e}"))?;
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::WebPki).build();
    Ok(ureq::Agent::config_builder()
        .https_only(true)
        .tls_config(tls)
        .proxy(Some(proxy))
        .max_redirects(3)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .into())
}
