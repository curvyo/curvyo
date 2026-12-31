//! The connector's side of pairing and login: the pairing codes, the attempts and the paired clients.

use std::time::Instant;

use curvyo_connector_core::Role;
use time::OffsetDateTime;

use super::Connector;
use crate::admin_log::AdminEvent;
use crate::clients::ClientsError;
use crate::pairing_code::{Password, Refusal};

/// The start of the name `curvyoctl login` pairs under.
const CTL_PREFIX: &str = "curvyoctl@";

impl Connector {
    /// Whether `token` belongs to a paired app. The list is read from the file every time.
    #[must_use]
    pub fn accepts(&self, token: &str) -> bool {
        self.common.clients.accepts(token).unwrap_or(false)
    }

    /// The name of the paired app `token` belongs to.
    #[must_use]
    pub fn client_name(&self, token: &str) -> Option<String> {
        self.common.clients.name_of(token).ok().flatten()
    }

    /// Whether any app is paired.
    ///
    /// # Errors
    /// [`ClientsError`] for a damaged list.
    pub fn has_clients(&self) -> Result<bool, ClientsError> {
        Ok(!self.common.clients.list()?.is_empty())
    }

    /// Issues a new code, replacing a valid one.
    pub fn issue_code(&self, now: Instant) -> Option<String> {
        self.common.access().codes.issue(now)
    }

    /// The valid code as printed.
    #[must_use]
    pub fn current_code(&self, now: Instant) -> Option<String> {
        self.common.access().codes.current(now)
    }

    /// Begins a pairing attempt.
    ///
    /// # Errors
    /// [`Refusal`] when there is no valid code or an exchange is running.
    pub fn begin_pair(&self, now: Instant) -> Result<Password, Refusal> {
        self.common.access().codes.begin(now)
    }

    /// A refused pairing attempt from `peer`, in `admin.log` with the reason, never the code
    /// (`specs/yccg-cloud` criterion 81).
    pub fn log_pair_failed(&self, peer: std::net::IpAddr, reason: &'static str) {
        self.common
            .append_admin("", &AdminEvent::PairFailed { peer, reason });
    }

    /// The running attempt failed or was abandoned: the attempts left.
    pub fn pair_failed(&self) -> u8 {
        self.common.access().codes.failed()
    }

    /// The running attempt verified: the code is spent and the client is stored under the name
    /// and role the code was issued for, else under `app_name` as a member (addendum D7).
    /// Returns the name and role it is stored under.
    ///
    /// # Errors
    /// [`ClientsError`] when the list cannot be written; the code stays spent.
    pub fn pair_succeeded(
        &self,
        app_name: &str,
        token_sha256: &str,
    ) -> Result<(String, Role), ClientsError> {
        let mut access = self.common.access();
        // `curvyoctl login` names itself `curvyoctl@<host>` (A35); an owner code gives it the role.
        let (name, role) = access.codes.grant().map_or_else(
            || (app_name.to_owned(), Role::Member),
            |g| {
                let own = g.role == Role::Owner && app_name.starts_with(CTL_PREFIX);
                (if own { app_name.to_owned() } else { g.name }, g.role)
            },
        );
        access.codes.succeeded();
        self.common
            .clients
            .add(&name, role, token_sha256, OffsetDateTime::now_utc())?;
        self.common
            .append_admin(&name, &AdminEvent::Paired { role });
        Ok((name, role))
    }
}
