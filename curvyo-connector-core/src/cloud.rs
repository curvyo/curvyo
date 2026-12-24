//! The words of the connector's cloud link as its messages carry them (`specs/yccg-cloud`
//! adrs.md §d.2.4 and §d.2.7): the link's state, why an enrolment ended, and the machine room's
//! facts `Welcome` adds on a channel.

use serde::{Deserialize, Serialize};

/// The most keyring entries one `KeyringEntries` carries.
pub const KEYRING_ENTRIES_MAX: usize = 256;

/// Where the connector's cloud link stands, as `Cloud.state`, `curvyoctl cloud` and `admin.log`
/// write it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CloudState {
    /// Not enrolled.
    None,
    /// Enrolled; dialling or waiting to dial again.
    Connecting,
    /// Admitted to the machine room.
    Linked,
    /// The room's account on the cloud is disabled: remote use is off, the LAN works.
    OwnerDisabled,
    /// The cloud deleted the machine room: no more dials.
    Deleted,
    /// The connector was removed from its machine room: no more dials.
    Removed,
    /// The cloud speaks a relay protocol below 6.
    CloudTooOld,
    /// The cloud address is plain and not loopback (criterion 125).
    NotEncrypted,
    /// A rotation waits for an owner's app to move the machine room to the next identity.
    RotationPending,
    /// The cloud's TLS certificate did not verify; retried with the backoff.
    Certificate,
    /// The cloud asks for a login and the room is not linked to an account yet.
    LoginRequired,
}

impl CloudState {
    /// The word, as the JSON writes it.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Connecting => "connecting",
            Self::Linked => "linked",
            Self::OwnerDisabled => "owner-disabled",
            Self::Deleted => "deleted",
            Self::Removed => "removed",
            Self::CloudTooOld => "cloud-too-old",
            Self::NotEncrypted => "not-encrypted",
            Self::RotationPending => "rotation-pending",
            Self::Certificate => "certificate",
            Self::LoginRequired => "login-required",
        }
    }
}

impl CloudState {
    /// The state a word names; `None` for another word.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        [
            Self::None,
            Self::Connecting,
            Self::Linked,
            Self::OwnerDisabled,
            Self::Deleted,
            Self::Removed,
            Self::CloudTooOld,
            Self::NotEncrypted,
            Self::RotationPending,
            Self::Certificate,
            Self::LoginRequired,
        ]
        .into_iter()
        .find(|s| s.word() == word)
    }
}

/// Why an enrolment ended without one (`EnrolFailed.reason`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EnrolFailure {
    /// The code's five minutes passed.
    Expired,
    /// Five wrong tries locked the code.
    WrongCode,
    /// The machine room did not match the welcome (genesis, admin or membership).
    Mismatch,
    /// A plain address to another computer (criterion 125).
    NotEncrypted,
    /// The cloud speaks a relay protocol below 6.
    CloudTooOld,
    /// The owner cancelled, or the asking connection closed.
    Cancelled,
    /// A job is held, running or paused (J10).
    JobRunning,
    /// The connector is enrolled already; `--replace` moves it.
    AlreadyEnrolled,
    /// The cloud could not be reached, or refused the pairing connection.
    Unreachable,
}

/// What a connector enrolled in a machine room adds to `Welcome` (`specs/yccg-cloud` adrs.md
/// §d.2.7 and §d.2.9); absent outside a machine room.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WelcomeCloud {
    /// The heads of the connector's replay of the machine room's keyring, 64 hex each,
    /// ascending.
    pub keyring_heads: Vec<String>,
    /// The connector's next cloud identity (128 hex: signing key then agreement key) while a
    /// rotation waits for an owner's app.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_next: Option<String>,
    /// The SHA-256 of the connector's TLS SPKI when it listens on the local network, 64 hex.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lan_spki_sha256: Option<String>,
}

/// Whether `text` is 64 lower-case hex characters (an entry hash or a member id).
#[must_use]
pub fn is_hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The oldest connector an app reaches through the cloud with jobs; an older one gets status,
/// Stop and Pause only ("Update the connector", `specs/yccg-cloud` criterion 83). The first
/// connector that speaks the cloud is of this version.
pub const CONNECTOR_MIN_VERSION: &str = "0.1.0";

/// Whether the dotted version `has` (`major.minor.patch`, a missing part counted 0, anything
/// after a `-` or `+` ignored) is at least `needs`; a version that does not read as numbers is
/// not.
#[must_use]
pub fn version_at_least(has: &str, needs: &str) -> bool {
    fn parts(text: &str) -> Option<[u64; 3]> {
        let core = text.split(['-', '+']).next()?;
        let mut out = [0; 3];
        for (i, part) in core.split('.').enumerate() {
            *out.get_mut(i)? = part.parse().ok()?;
        }
        Some(out)
    }
    match (parts(has), parts(needs)) {
        (Some(has), Some(needs)) => has >= needs,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn d3_83_versions_compare_by_their_numbers() {
        assert!(version_at_least("0.5.0", "0.5.0"));
        assert!(version_at_least("0.10.0", "0.9.3"));
        assert!(version_at_least("1.0.0-rc1", "0.5"));
        assert!(!version_at_least("0.4.2", "0.5.0"));
        assert!(!version_at_least("banana", "0.1.0"));
        assert!(!version_at_least("1.2.3.4", "0.1.0"));
        assert!(version_at_least(
            env!("CARGO_PKG_VERSION"),
            CONNECTOR_MIN_VERSION
        ));
    }

    #[test]
    fn the_state_words_are_the_json_words() {
        for state in [
            CloudState::None,
            CloudState::OwnerDisabled,
            CloudState::CloudTooOld,
            CloudState::RotationPending,
            CloudState::LoginRequired,
        ] {
            assert_eq!(
                serde_json::to_string(&state).unwrap(),
                format!("\"{}\"", state.word())
            );
        }
        assert!(is_hex64(&"a0".repeat(32)));
        assert!(!is_hex64(&"A0".repeat(32)));
        assert!(!is_hex64("a0"));
    }
}
