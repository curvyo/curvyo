//! The hub's view of the cloud link for its sessions (`specs/yccg-cloud` adrs.md §d.2.5,
//! §d.2.7): the state `GetCloud` answers, the keyring entries queued for the link thread.

use curvyo_connector_core::Message;
use curvyo_connector_core::cloud::{CloudState, KEYRING_ENTRIES_MAX};
use time::format_description::well_known::Rfc3339;

use super::Hub;

/// The machine room's entries the link holds and its heads, for `KeyringBehind` and `Welcome`.
pub(crate) type Known = (std::collections::BTreeSet<[u8; 32]>, Vec<[u8; 32]>);

/// The link as `GetCloud` answers it.
#[derive(Debug, Clone)]
pub(crate) struct CloudView {
    url: Option<String>,
    room_short: Option<String>,
    owner: Option<String>,
    state: CloudState,
    since: Option<String>,
    rotation_next: Option<String>,
}

impl Default for CloudView {
    fn default() -> Self {
        Self {
            url: None,
            room_short: None,
            owner: None,
            state: CloudState::None,
            since: None,
            rotation_next: None,
        }
    }
}

/// Why handed-over entries were refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandOver {
    /// Queued for the link.
    Queued,
    /// More than [`KEYRING_ENTRIES_MAX`] entries, or one is not hex.
    Malformed,
    /// The connector is not enrolled, or its link is off.
    NoLink,
}

fn now_text() -> String {
    time::OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .ok()
        .and_then(|t| t.format(&Rfc3339).ok())
        .unwrap_or_default()
}

impl Hub {
    /// The link of `url` and room starts (state `connecting`).
    pub fn cloud_enrolled(&self, url: &str, room: &[u8; 16]) {
        let mut view = self.lock_cloud();
        view.url = Some(url.to_owned());
        view.room_short = Some(crate::hex::encode(&room[..4]));
        view.state = CloudState::Connecting;
        view.since = Some(now_text());
    }

    /// The link's state word changed.
    pub fn cloud_state(&self, word: &str) {
        let Some(state) = CloudState::from_word(word) else {
            return;
        };
        let mut view = self.lock_cloud();
        if view.state != state {
            view.state = state;
            view.since = Some(now_text());
        }
    }

    /// The cloud named the room's account.
    pub fn cloud_owner(&self, name: &str) {
        self.lock_cloud().owner = Some(name.to_owned());
    }

    /// The next cloud identity (128 hex) while a rotation waits for an owner's app.
    #[must_use]
    pub fn rotation_next(&self) -> Option<String> {
        self.lock_cloud().rotation_next.clone()
    }

    /// A rotation starts to wait (`Some`) or is done (`None`).
    pub fn set_rotation_next(&self, next: Option<String>) {
        self.lock_cloud().rotation_next = next;
    }

    /// The owner the cloud last named; empty when it named none.
    #[must_use]
    pub fn cloud_owner_name(&self) -> String {
        self.lock_cloud().owner.clone().unwrap_or_default()
    }

    /// The link's state now.
    #[must_use]
    pub fn cloud_link_state(&self) -> CloudState {
        self.lock_cloud().state
    }

    /// The enrolment ended or the connector left its room: `GetCloud` answers `none`.
    pub fn cloud_forgotten(&self) {
        *self.lock_cloud() = CloudView::default();
    }

    /// The entries the link's keyring holds now (after each admission and each append).
    pub(crate) fn cloud_known(&self, ring: &curvyo_sync_core::machine_member::MemberKeyring) {
        let known = ring.stored().iter().map(|h| h.0).collect();
        let heads = ring.heads().iter().map(|h| h.0).collect();
        *self
            .cloud_known
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = (known, heads);
    }

    /// What a channel's `Welcome` adds (§d.2.7, §d.2.9): the link's keyring heads, ascending,
    /// and the SHA-256 of the TLS SPKI when the connector listens on the local network.
    #[must_use]
    pub fn welcome_cloud(&self) -> curvyo_connector_core::cloud::WelcomeCloud {
        let heads = self
            .cloud_known
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .1
            .iter()
            .map(|h| crate::hex::encode(h))
            .collect();
        let lan = self
            .config()
            .and_then(|c| c.listen_addr())
            .is_none_or(|a| !a.ip().is_loopback());
        curvyo_connector_core::cloud::WelcomeCloud {
            keyring_heads: heads,
            rotation_next: self.rotation_next(),
            lan_spki_sha256: lan.then(|| self.spki().to_hex()),
        }
    }

    /// Whether the link holds every entry of `heads` (a channel peer's `Hello.keyring_heads`):
    /// otherwise a start from that peer waits with `KeyringBehind` (§d.2.7, criterion 75).
    #[must_use]
    pub fn cloud_holds(&self, heads: &[[u8; 32]]) -> bool {
        let known = self
            .cloud_known
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        heads.iter().all(|h| known.0.contains(h))
    }

    /// The runtime of configured mode (`cloud::start`).
    pub(crate) fn set_cloud_runtime(&self, runtime: crate::cloud::runtime::Runtime) {
        *self
            .cloud_runtime
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(runtime);
    }

    /// `GetCloud`'s answer.
    #[must_use]
    pub fn cloud(&self) -> Message {
        let view = self.lock_cloud().clone();
        Message::Cloud {
            url: view.url,
            room_short: view.room_short,
            owner: view.owner,
            state: view.state,
            since: view.since,
        }
    }

    /// `KeyringEntries` from any authenticated client: hex-decoded and queued for the link,
    /// which checks every signature before anything takes effect.
    pub fn hand_keyring(&self, entries: &[String]) -> HandOver {
        if entries.len() > KEYRING_ENTRIES_MAX {
            return HandOver::Malformed;
        }
        let Some(decoded) = entries
            .iter()
            .map(|e| crate::hex::decode(e))
            .collect::<Option<Vec<_>>>()
        else {
            return HandOver::Malformed;
        };
        if matches!(
            self.lock_cloud().state,
            CloudState::None | CloudState::Deleted | CloudState::Removed
        ) {
            return HandOver::NoLink;
        }
        if let Ok(mut queue) = self.cloud_learn.lock() {
            queue.push(decoded);
        }
        HandOver::Queued
    }

    /// The handed-over batches since the last call, for the link thread.
    pub fn take_keyring(&self) -> Vec<Vec<Vec<u8>>> {
        self.cloud_learn
            .lock()
            .map(|mut q| std::mem::take(&mut *q))
            .unwrap_or_default()
    }

    fn lock_cloud(&self) -> std::sync::MutexGuard<'_, CloudView> {
        // invariant: a panic while the view was held left plain data; it stays usable.
        self.cloud_view
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}
