//! The connector's credentials on the local network (`specs/yccg-cloud` criterion 80, ADR m3wr
//! decision 6): login with token expiry and renewal, and Rotate credentials.

use std::net::IpAddr;
use std::sync::Arc;

use curvyo_connector_core::{Role, Unpaired};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::{Connector, locked};
use crate::admin_log::AdminEvent;
use crate::clients::{ClientsError, Login};
use crate::identity::{self, IdentityError};
use crate::spki::SpkiHash;
use crate::token::Token;

/// How long an unused successor token keeps a second one from being made.
const SUCCESSOR_WAIT: time::Duration = time::Duration::seconds(60);

/// What `Auth` gets.
#[derive(Debug)]
pub enum AuthAnswer {
    /// Logged in as `name` with `role` (`hook`: the connector's input hook); `renewed` is the
    /// successor token to send in `TokenRenewed`.
    Accepted {
        /// The client's name.
        name: String,
        /// Its role.
        role: Role,
        /// It is the connector's input hook.
        hook: bool,
        /// A successor token, sent once.
        renewed: Option<Token>,
    },
    /// The token is 90 days or older.
    Expired,
    /// No client holds it.
    Unknown,
}

/// Why Rotate credentials did nothing.
#[derive(Debug, thiserror::Error)]
pub enum RotateError {
    /// The new key could not be made or written; the old one stays.
    #[error(transparent)]
    Identity(#[from] IdentityError),
    /// The client list could not be written.
    #[error(transparent)]
    Clients(#[from] ClientsError),
    /// The new TLS configuration.
    #[error("TLS setup failed: {0}")]
    Tls(#[from] rustls::Error),
    /// No random bytes for the caller's token.
    #[error("no random bytes are available")]
    Random,
}

/// The result of a rotation for the caller.
#[derive(Debug)]
pub struct Rotation {
    /// The caller's fresh token, when it rotated on the local network.
    pub token: Option<Token>,
    /// The new key's hash.
    pub spki: SpkiHash,
    /// The clients whose pairing ended, the caller excluded.
    pub unpaired: Vec<Unpaired>,
}

impl Connector {
    /// The listener's current TLS configuration.
    #[must_use]
    pub fn tls(&self) -> Option<Arc<rustls::ServerConfig>> {
        locked(&self.tls).0.clone()
    }

    /// Hash of the connector's key.
    #[must_use]
    pub fn spki(&self) -> SpkiHash {
        locked(&self.tls).1
    }

    /// Sets the listener's TLS configuration (at start).
    pub fn set_tls(&self, config: Arc<rustls::ServerConfig>) {
        locked(&self.tls).0 = Some(config);
    }

    /// `Auth` with `token` from `peer`: expiry and renewal by the host's UTC clock, the only
    /// wall-clock rule of the connector, never on the job path (J14). Failures are logged with
    /// the address and the reason, never the token.
    pub fn login(&self, token: &str, peer: IpAddr) -> AuthAnswer {
        let now = OffsetDateTime::now_utc();
        let _one_at_a_time = self.common.access();
        let refused = |reason| {
            self.common
                .append_admin("", &AdminEvent::AuthFailed { peer, reason });
        };
        match self.common.clients.login(token, now) {
            Ok(Login::Accepted { record, renew }) => {
                // An unused successor is not replaced at once: a second login with the old
                // token must not kill the one the first is about to store (`specs/0177` MM12).
                let pending = record.next_sha256.is_some()
                    && record
                        .next_issued
                        .as_deref()
                        .and_then(|at| OffsetDateTime::parse(at, &Rfc3339).ok())
                        .is_some_and(|at| now - at < SUCCESSOR_WAIT);
                let renewed = (renew && !pending)
                    .then(Token::generate)
                    .flatten()
                    .filter(|t| {
                        self.common
                            .clients
                            .set_next(&record.name, &t.sha256_hex(), now)
                            .is_ok()
                    });
                if renewed.is_some() {
                    self.common
                        .append_admin(&record.name, &AdminEvent::TokenRenewed);
                }
                AuthAnswer::Accepted {
                    hook: record.hook.is_some(),
                    role: record.role.into(),
                    name: record.name,
                    renewed,
                }
            }
            Ok(Login::Expired { .. }) => {
                refused("expired");
                AuthAnswer::Expired
            }
            Ok(Login::Unknown) | Err(_) => {
                refused("unknown-token");
                AuthAnswer::Unknown
            }
        }
    }

    /// Rotate credentials by the owner `by` (Frage yhjb A: allowed while a job runs, J12): a new
    /// TLS key, every token removed, every other connection closed by the caller's session.
    /// The job is not touched. A caller on the local network (`lan`) gets a fresh token under its
    /// own name and role and is not listed as unpaired.
    ///
    /// # Errors
    /// [`RotateError`]; a failure before the client list is written leaves the old tokens.
    pub fn rotate(&self, by: &str, role: Role, lan: bool) -> Result<Rotation, RotateError> {
        let mut access = self.common.access();
        let identity = identity::replace(&self.common.state_dir)?;
        let config = crate::server_tls::server_config(&identity)?;
        *locked(&self.tls) = (Some(config), identity.spki);
        let removed = self.common.clients.remove_all()?;
        let token = if lan {
            let token = Token::generate().ok_or(RotateError::Random)?;
            self.common
                .clients
                .add(by, role, &token.sha256_hex(), OffsetDateTime::now_utc())?;
            Some(token)
        } else {
            None
        };
        let unpaired: Vec<Unpaired> = removed
            .into_iter()
            .filter(|c| !(lan && c.name == by))
            .map(|c| Unpaired {
                name: c.name,
                role: c.role.into(),
            })
            .collect();
        self.common.append_admin(
            by,
            &AdminEvent::Rotated {
                unpaired: unpaired.len(),
            },
        );
        // Every connection but the caller's closes at its next turn; the job goes on.
        for session in &access.sessions {
            if let Some(close) = session.close.upgrade()
                && !(lan && session.name == by)
            {
                close.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        access.sessions.retain(|s| s.close.strong_count() > 0);
        let _ = self.common.notices.send(format!(
            "Rotated the credentials: new key fingerprint {}",
            identity.spki.fingerprint()
        ));
        Ok(Rotation {
            token,
            spki: identity.spki,
            unpaired,
        })
    }
}
