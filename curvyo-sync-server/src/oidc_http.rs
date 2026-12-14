//! The HTTP transport of the `OpenID` library (ADR k68q note 2026-12-14 decision 8, R-SYS-015): one
//! `ureq` agent, a rule for every address, 10 seconds a call, no redirect, 1 MiB an answer.

use std::sync::OnceLock;
use std::time::Duration;

use curvyo_sync_core::is_loopback_host;
use ureq::http::{Request, Response, Uri};

/// Every call, connect to the last byte of the answer, ends within this long.
pub(crate) const CALL_TIMEOUT: Duration = Duration::from_secs(10);
/// The most bytes of an answer that are read.
pub(crate) const BODY_MAX: u64 = 1024 * 1024;

/// Why a call did not give an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(crate) enum HttpError {
    /// The address is not `https`, or `http` to this computer under a loopback `http` issuer.
    #[error("the address is not https")]
    NotHttps,
    /// No answer within 10 s.
    #[error("timed out after 10 s")]
    Timeout,
    /// Nothing listens there.
    #[error("connection refused")]
    Refused,
    /// The TLS handshake or the certificate failed.
    #[error("TLS failed")]
    Tls,
    /// Another failure of the connection.
    #[error("the connection failed")]
    Connection,
    /// The answer is longer than 1 MiB.
    #[error("the answer is too large")]
    TooLarge,
}

/// The shared agent: native roots, 10 s, no redirect, no proxy; the `https` rule is ours, below.
fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        // `ureq` finds the `ring` provider this crate enables on `rustls`; a second install is
        // refused and harmless (as in `curvyo-storage-io`).
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let _ = provider.install_default();
        let roots: Vec<ureq::tls::Certificate<'static>> = rustls_native_certs::load_native_certs()
            .certs
            .iter()
            .map(|der| ureq::tls::Certificate::from_der(der.as_ref()).to_owned())
            .collect();
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::Rustls)
            .root_certs(ureq::tls::RootCerts::from(roots))
            .build();
        ureq::Agent::config_builder()
            .https_only(false)
            .max_redirects(0)
            .http_status_as_error(false)
            .proxy(None)
            .timeout_global(Some(CALL_TIMEOUT))
            .user_agent("Curvyo")
            .tls_config(tls)
            .build()
            .new_agent()
    })
}

/// Whether `uri` may be called: `https`, or `http` to a loopback host when `loopback_http` (the
/// issuer itself is a loopback `http` issuer).
pub(crate) fn address_ok(uri: &Uri, loopback_http: bool) -> bool {
    match uri.scheme_str() {
        Some("https") => true,
        Some("http") => loopback_http && uri.host().is_some_and(is_loopback_host),
        _ => false,
    }
}

/// The calls of one provider.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Transport {
    loopback_http: bool,
}

impl Transport {
    /// The transport of a provider; `loopback_http` is true for a loopback `http` issuer.
    pub(crate) fn new(loopback_http: bool) -> Self {
        Self { loopback_http }
    }

    /// Whether `url` may be called by this transport.
    pub(crate) fn allows(self, url: &str) -> bool {
        url.parse::<Uri>()
            .is_ok_and(|uri| address_ok(&uri, self.loopback_http))
    }

    /// One call: the answer whatever its status (a redirect is an answer, not followed).
    ///
    /// # Errors
    /// [`HttpError`].
    pub(crate) fn call(self, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, HttpError> {
        if !address_ok(request.uri(), self.loopback_http) {
            return Err(HttpError::NotHttps);
        }
        let mut response = agent().run(request).map_err(classify)?;
        let body = response
            .body_mut()
            .with_config()
            .limit(BODY_MAX)
            .read_to_vec()
            .map_err(classify)?;
        let (parts, _) = response.into_parts();
        Ok(Response::from_parts(parts, body))
    }
}

/// What a `ureq` error means for the operator's line.
fn classify(error: ureq::Error) -> HttpError {
    match error {
        ureq::Error::Timeout(_) => HttpError::Timeout,
        ureq::Error::BodyExceedsLimit(_) => HttpError::TooLarge,
        ureq::Error::Io(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => {
            HttpError::Refused
        }
        ureq::Error::Io(e) if e.kind() == std::io::ErrorKind::TimedOut => HttpError::Timeout,
        ureq::Error::Tls(_) | ureq::Error::Rustls(_) | ureq::Error::Pem(_) => HttpError::Tls,
        _ => HttpError::Connection,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allowed(url: &str, loopback_http: bool) -> bool {
        Transport::new(loopback_http).allows(url)
    }

    /// R-SYS-015: nothing leaves the machine unencrypted, and a loopback test issuer is the one
    /// exception, and only for loopback addresses.
    #[test]
    fn only_https_or_loopback_http_under_a_loopback_issuer() {
        assert!(allowed("https://id.example.org/token", false));
        assert!(allowed("https://id.example.org/token", true));
        assert!(!allowed("http://id.example.org/token", false));
        assert!(!allowed("http://id.example.org/token", true));
        assert!(!allowed("http://127.0.0.1:9/token", false));
        assert!(allowed("http://127.0.0.1:9/token", true));
        assert!(allowed("http://localhost:9/token", true));
        assert!(allowed("http://[::1]:9/token", true));
        assert!(!allowed("ftp://127.0.0.1/token", true));
        assert!(!allowed("/token", true));
    }

    #[test]
    fn a_plain_call_to_another_host_is_refused_before_anything_is_sent() {
        let request = Request::get("http://id.example.org/")
            .body(Vec::new())
            .unwrap();
        assert_eq!(
            Transport::new(true).call(request).unwrap_err(),
            HttpError::NotHttps
        );
    }
}
