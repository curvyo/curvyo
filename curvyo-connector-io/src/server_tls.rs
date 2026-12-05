//! The connector's TLS configuration: TLS 1.3 only, no client authentication, its one key.

use std::sync::Arc;

use rustls::ServerConfig;
use rustls::crypto::{CryptoProvider, ring};

use crate::identity::Identity;

/// The `ring` crypto provider of every connection (ADR 0035 pins `ring`). rustls 0.23.48
/// deprecated it because it has no post-quantum key exchange; the pinned key and the one-time
/// pairing code carry the trust here, and moving to `aws-lc-rs` is a separate ADR.
#[must_use]
#[allow(deprecated)]
pub fn ring_provider() -> CryptoProvider {
    ring::default_provider()
}

/// The server side of every connection. The version list is explicit, so TLS 1.3 only holds even
/// if feature unification ever turned `tls12` on.
///
/// # Errors
/// `rustls::Error` when the key does not fit the certificate.
pub fn server_config(identity: &Identity) -> Result<Arc<ServerConfig>, rustls::Error> {
    let config = ServerConfig::builder_with_provider(Arc::new(ring_provider()))
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_no_client_auth()
        .with_single_cert(
            vec![identity.certificate.clone()],
            identity.key.clone_key().into(),
        )?;
    Ok(Arc::new(config))
}
