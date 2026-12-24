//! The hub's credentials on the local network (`specs/yccg-cloud` criterion 80, ADR m3wr
//! decision 6): login with token expiry and renewal, and Rotate credentials.

use std::net::IpAddr;
use std::sync::{Arc, PoisonError};

use curvyo_connector_core::{Role, Unpaired};
use time::OffsetDateTime;

use super::Hub;
use crate::admin_log::AdminEvent;
use crate::clients::{ClientsError, Login};
use crate::identity::{self, IdentityError};
use crate::spki::SpkiHash;
use crate::token::Token;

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

impl Hub {
    /// The listener's current TLS configuration.
    #[must_use]
    pub fn tls(&self) -> Option<Arc<rustls::ServerConfig>> {
        self.tls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .0
            .clone()
    }

    /// Sets the listener's TLS configuration (at start).
    pub fn set_tls(&self, config: Arc<rustls::ServerConfig>) {
        self.tls.lock().unwrap_or_else(PoisonError::into_inner).0 = Some(config);
    }

    /// `Auth` with `token` from `peer`: expiry and renewal by the host's UTC clock, the only
    /// wall-clock rule of the connector, never on the job path (J14). Failures are logged with
    /// the address and the reason, never the token.
    pub fn login(&self, token: &str, peer: IpAddr) -> AuthAnswer {
        let now = OffsetDateTime::now_utc();
        let _one_at_a_time = self
            .credentials
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let refused = |reason| {
            let inner = self.lock();
            self.append_admin(&inner, "", &AdminEvent::AuthFailed { peer, reason });
        };
        match self.clients.login(token, now) {
            Ok(Login::Accepted { record, renew }) => {
                let renewed = renew.then(Token::generate).flatten().filter(|t| {
                    self.clients
                        .set_next(&record.name, &t.sha256_hex(), now)
                        .is_ok()
                });
                if renewed.is_some() {
                    let inner = self.lock();
                    self.append_admin(&inner, &record.name, &AdminEvent::TokenRenewed);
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
        let _one_at_a_time = self
            .credentials
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let identity = identity::replace(&self.settings.state_dir)?;
        let config = crate::server_tls::server_config(&identity)?;
        {
            let mut tls = self.tls.lock().unwrap_or_else(PoisonError::into_inner);
            *tls = (Some(config), identity.spki);
        }
        let removed = self.clients.remove_all()?;
        let token = if lan {
            let token = Token::generate().ok_or(RotateError::Random)?;
            self.clients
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
        let mut inner = self.lock();
        self.append_admin(
            &inner,
            by,
            &AdminEvent::Rotated {
                unpaired: unpaired.len(),
            },
        );
        // Every connection but the caller's closes at its next turn; the job goes on.
        for session in &inner.sessions {
            if let Some(close) = session.close.upgrade()
                && !(lan && session.name == by)
            {
                close.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        inner.sessions.retain(|s| s.close.strong_count() > 0);
        let _ = inner.notices.send(format!(
            "Rotated the credentials: new key fingerprint {}",
            identity.spki.fingerprint()
        ));
        drop(inner);
        Ok(Rotation {
            token,
            spki: identity.spki,
            unpaired,
        })
    }
}
