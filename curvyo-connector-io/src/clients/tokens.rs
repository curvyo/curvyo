//! A token's age, its renewal and the upgrade to format 3 (`specs/yccg-cloud` criterion 80).

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::{
    ClientRecord, Clients, ClientsError, TOKEN_LIFETIME_DAYS, TOKEN_RENEW_AFTER_DAYS, same,
};
use crate::token::Token;

/// What `Auth` with a token finds (criterion 80; checked at `Auth` only, ADR m3wr J4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Login {
    /// A paired client; `renew` when its token is 45 days or older and no successor waits.
    Accepted {
        /// The client.
        record: ClientRecord,
        /// Send it a successor (`TokenRenewed`).
        renew: bool,
    },
    /// A paired client whose token is 90 days or older.
    Expired {
        /// Its name.
        name: String,
    },
    /// No client holds this token.
    Unknown,
}

/// What a token of `issued` is at `now`: expired, due for renewal, or neither. A clock before
/// the issue date counts as age 0 (a Raspberry Pi without a clock, criterion 80 iii); a record
/// without a date (before [`Clients::upgrade`]) counts as new.
#[must_use]
pub fn token_age(issued: Option<&str>, now: OffsetDateTime) -> (bool, bool) {
    let Some(issued) = issued.and_then(|t| OffsetDateTime::parse(t, &Rfc3339).ok()) else {
        return (false, false);
    };
    let age = (now - issued).max(time::Duration::ZERO);
    (
        age >= time::Duration::days(TOKEN_LIFETIME_DAYS),
        age >= time::Duration::days(TOKEN_RENEW_AFTER_DAYS),
    )
}

impl Clients {
    /// A format 1 or 2 file is written as format 3, every token issued `now` (the first start
    /// of this connector, criterion 80 iv); true when it wrote.
    ///
    /// # Errors
    /// [`ClientsError`].
    pub fn upgrade(&self, now: OffsetDateTime) -> Result<bool, ClientsError> {
        let clients = self.list()?;
        if !clients.iter().any(|c| c.issued.is_none()) {
            return Ok(false);
        }
        let at = now.format(&Rfc3339).unwrap_or_default();
        let clients = clients
            .into_iter()
            .map(|c| ClientRecord {
                issued: c.issued.or_else(|| Some(at.clone())),
                ..c
            })
            .collect();
        self.save(clients)?;
        Ok(true)
    }

    /// `Auth` with `token` at `now`: a match of a waiting successor makes it the current token
    /// (written at once); then the age decides.
    ///
    /// # Errors
    /// [`ClientsError`] for a damaged list or a failed write.
    pub fn login(&self, token: &str, now: OffsetDateTime) -> Result<Login, ClientsError> {
        let Some(token) = Token::from_hex(token) else {
            return Ok(Login::Unknown);
        };
        let hash = token.sha256_hex();
        let mut clients = self.list()?;
        let mut found = None;
        for (i, client) in clients.iter().enumerate() {
            let current = same(client.token_sha256.as_bytes(), hash.as_bytes());
            let next = client
                .next_sha256
                .as_ref()
                .is_some_and(|n| same(n.as_bytes(), hash.as_bytes()));
            if current || next {
                found = Some((i, next));
            }
        }
        let Some((i, promoted)) = found else {
            return Ok(Login::Unknown);
        };
        if promoted {
            let client = &mut clients[i];
            client.token_sha256 = client.next_sha256.take().unwrap_or_default();
            client.issued = client.next_issued.take();
            let record = client.clone();
            self.save(clients)?;
            return Ok(Login::Accepted {
                record,
                renew: false,
            });
        }
        let record = clients.swap_remove(i);
        let (expired, due) = token_age(record.issued.as_deref(), now);
        // An input hook's token never leaves the host and is made new at each start: it does not
        // expire (**Proposal**).
        if expired && record.hook.is_none() {
            return Ok(Login::Expired { name: record.name });
        }
        let renew = due && record.next_sha256.is_none() && record.hook.is_none();
        Ok(Login::Accepted { record, renew })
    }
}
