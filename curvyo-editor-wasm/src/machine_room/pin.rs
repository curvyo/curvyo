//! What anchors the app's replay of a machine room's member list (`specs/yccg-cloud` review M1,
//! 2026-12-24): the pinned genesis from the sealed devices list and the heads accepted last.

use curvyo_crypto_core::Identity;
use curvyo_crypto_core::keyring::{EntryHash, Keyring};

use super::{ChannelEndWord, MachineRoom, RoomEvent};

/// What anchors this device's replay of a machine room's member list: the room's genesis entry
/// hash from the devices list (`None` for an entry written without one: no channel opens) and
/// the heads it accepted last (empty at the first open).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RoomPin {
    /// The hash of the room's genesis entry.
    pub genesis: Option<EntryHash>,
    /// The heads a served member list must still hold.
    pub heads: Vec<EntryHash>,
}

impl MachineRoom {
    /// The connector's full identity as the keyring lists it, when it equals the record's byte
    /// for byte (the Noise static key comes from the member list, adrs.md §d.2.2 point 4).
    pub(super) fn connector_of_keyring(&self) -> Option<Identity> {
        let record = self.record.as_ref()?;
        let listed = self
            .keyring
            .as_ref()?
            .participants()
            .into_iter()
            .find(|p| p.identity.member == record.connector.member)?
            .identity;
        (listed == record.connector).then_some(listed)
    }

    /// Whether the replayed member list is anchored: its root is the pinned genesis (the replay
    /// takes no other, [`Self::learn`]) and it holds every head this device accepted before.
    pub(super) fn anchored(&self) -> bool {
        let Some(keyring) = self.keyring.as_ref() else {
            return false;
        };
        self.pin.genesis.is_some() && self.pin.heads.iter().all(|h| keyring.is_accepted(h))
    }

    /// Says once per session, at the first record, that the room could not be verified.
    pub(super) fn unverified(&mut self, out: &mut Vec<RoomEvent>) {
        if !self.said_unverified {
            self.said_unverified = true;
            out.push(RoomEvent::ChannelEnded(ChannelEndWord::NotVerified));
        }
    }

    /// At a verified channel: the heads of the member list as the relay served it, when it
    /// served any (the page keeps them as the next pin).
    pub(super) fn verified_heads(&self, out: &mut Vec<RoomEvent>) {
        if !self.served.is_empty() {
            out.push(RoomEvent::Heads(self.served_heads()));
        }
    }

    /// At the `Ack` of this device's switch-over: its own entries count as served from now on, so
    /// the heads of the full replay are this session's pin, also at a reopen of the channel (the
    /// relay never serves a device its own entries; architect review 2 M1).
    pub(super) fn confirmed_heads(&mut self, out: &mut Vec<RoomEvent>) {
        self.heads_at_ack = false;
        self.served = self.entries.clone();
        out.push(RoomEvent::Heads(self.heads_hex()));
    }

    /// The heads of this device's replay of the keyring, 64 hex each, ascending.
    #[must_use]
    pub fn heads_hex(&self) -> Vec<String> {
        let mut heads: Vec<String> = self
            .keyring
            .as_ref()
            .map(Keyring::heads)
            .unwrap_or_default()
            .iter()
            .map(|h: &EntryHash| crate::session::hex(&h.0))
            .collect();
        heads.sort();
        heads
    }

    /// Every accepted entry, encoded as hex, for `KeyringEntries` when the connector is behind
    /// (criterion 75).
    #[must_use]
    pub fn entries_hex(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter_map(|e| e.encode().ok())
            .map(|b| crate::session::hex(&b))
            .collect()
    }

    /// The heads of the member list as the relay served it, 64 hex each, ascending.
    fn served_heads(&self) -> Vec<String> {
        let mut heads: Vec<String> = Keyring::replay(&self.served)
            .map(|k| k.heads())
            .unwrap_or_default()
            .iter()
            .map(|h| crate::session::hex(&h.0))
            .collect();
        heads.sort();
        heads
    }
}
