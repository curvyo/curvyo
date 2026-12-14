//! The rules for a provider's signing keys that are ours: which keys are used at all and how
//! often the key set is fetched again.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

use crate::time::{Seconds, UnixTime};

/// The key set is fetched again for an unknown `kid` at most this often (ADR k68q decision 8
/// item 7).
pub const JWKS_REFRESH_MIN: Seconds = Seconds(300);
/// The smallest RSA modulus used, in bits.
pub const RSA_BITS_MIN: usize = 2048;

/// Whether a key of a JWKS is used: an RSA key with a modulus of at least 2,048 bits after its
/// leading zero bytes, or an EC key on P-256. Every other key type is dropped.
#[must_use]
pub fn jwk_allowed(key: &serde_json::Value) -> bool {
    let text = |name: &str| key.get(name).and_then(serde_json::Value::as_str);
    match text("kty") {
        Some("RSA") => text("n")
            .and_then(|n| URL_SAFE_NO_PAD.decode(n).ok())
            .is_some_and(|n| modulus_bits(&n) >= RSA_BITS_MIN),
        Some("EC") => text("crv") == Some("P-256"),
        _ => false,
    }
}

/// The bits of a big-endian number without its leading zero bytes.
fn modulus_bits(n: &[u8]) -> usize {
    match n.iter().position(|b| *b != 0) {
        Some(first) => (n.len() - first - 1) * 8 + (8 - n[first].leading_zeros() as usize),
        None => 0,
    }
}

/// When a provider's key set was last fetched.
#[derive(Debug, Clone, Copy, Default)]
pub struct JwksRefresh {
    last: Option<UnixTime>,
}

impl JwksRefresh {
    /// Whether an unknown `kid` may cause a fetch at `now`; when it may, the fetch is noted.
    pub fn allow(&mut self, now: UnixTime) -> bool {
        let allowed = self
            .last
            .is_none_or(|last| now.since(last) >= JWKS_REFRESH_MIN);
        if allowed {
            self.last = Some(now);
        }
        allowed
    }
}
