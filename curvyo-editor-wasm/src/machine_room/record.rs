//! The machine room's keyring and machine record as this device reads them (`specs/yccg-cloud`
//! adrs.md §d.2.4 step 4, §d.7 A1): entries replayed, epoch keys by this device's wraps, the
//! record taken only when an admin of the room signed it. The only root taken is the pinned
//! genesis; any other genesis entry is dropped before the replay (review M1).

use std::collections::BTreeMap;

use curvyo_crypto_core::keyring::{Entry, EntryHash, Keyring, Role};
use curvyo_crypto_core::{EnvelopeHeader, EnvelopeKind, EpochKey, Identity, unwrap_epoch_key};
use curvyo_sync_core::ClientFrame;
use curvyo_sync_core::machine_record::MachineRecord;

use super::{MachineRoom, RoomEvent};

impl MachineRoom {
    pub(super) fn write_entry(&mut self, out: &mut Vec<RoomEvent>, entry: Entry) {
        if let Ok(bytes) = entry.encode() {
            Self::send(out, &ClientFrame::Keyring { entry: bytes });
        }
        self.learn(entry);
    }

    /// An entry the relay served: learned, and kept for the served heads.
    pub(super) fn learn_served(&mut self, entry: Entry) {
        let Ok(hash) = entry.try_hash() else {
            return;
        };
        if self.is_foreign_root(&entry, hash) {
            return;
        }
        if !self
            .served
            .iter()
            .any(|e| e.try_hash().is_ok_and(|h| h == hash))
        {
            self.served.push(entry.clone());
        }
        self.learn(entry);
    }

    /// Whether `entry` is a genesis other than the pinned one (or any genesis without a pin).
    fn is_foreign_root(&self, entry: &Entry, hash: EntryHash) -> bool {
        entry.parents.is_empty() && self.pin.genesis != Some(hash)
    }

    pub(super) fn learn(&mut self, entry: Entry) {
        let Ok(hash) = entry.try_hash() else {
            return;
        };
        if self.is_foreign_root(&entry, hash) {
            return;
        }
        if self
            .entries
            .iter()
            .any(|e| e.try_hash().is_ok_and(|h| h == hash))
        {
            return;
        }
        self.entries.push(entry);
        self.keyring = Keyring::replay(&self.entries).ok();
    }

    /// The epoch keys this device holds by its wraps in the keyring.
    pub(super) fn epoch_keys(&self) -> BTreeMap<u32, EpochKey> {
        let Some(keyring) = self.keyring.as_ref() else {
            return BTreeMap::new();
        };
        let me = self.keys.identity().member;
        keyring
            .wraps_for(&me)
            .into_iter()
            .filter_map(|(epoch, wrap)| {
                unwrap_epoch_key(&wrap, epoch.number, keyring.document_id(), &self.keys)
                    .ok()
                    .map(|key| (epoch.number, key))
            })
            .collect()
    }

    /// Opens a stored record as the machine record: sealed under an epoch key this device holds
    /// and signed by an admin of the room; anything else is ignored.
    /// A member list that is not anchored by the pin reads no record and says so once.
    pub(super) fn read_record(&mut self, envelope: &[u8], out: &mut Vec<RoomEvent>) {
        if !self.anchored() {
            self.unverified(out);
            return;
        }
        let Some(keyring) = self.keyring.as_ref() else {
            return;
        };
        let Ok(header) = EnvelopeHeader::parse(envelope) else {
            return;
        };
        let keys = self.epoch_keys();
        let Some(key) = keys.get(&header.epoch) else {
            return;
        };
        let Ok(opened) =
            curvyo_crypto_core::open(envelope, key, self.room.document_id(), EnvelopeKind::Asset)
        else {
            return;
        };
        let admin = opened
            .signer
            .is_some_and(|signer| keyring.role(&signer) == Some(Role::Admin));
        if !admin {
            return;
        }
        if let Ok(record) = MachineRecord::decode(&opened.plaintext)
            && self.record.as_ref() != Some(&record)
        {
            self.record = Some(record.clone());
            out.push(RoomEvent::Record(record));
        }
    }

    /// Whether the connector of the record is still a participant of the room (it leaves the
    /// keyring when another owner enrolled it with `--replace`, criterion 77).
    #[must_use]
    pub fn connector_in_room(&self) -> bool {
        match (&self.record, &self.keyring) {
            (Some(record), Some(keyring)) => keyring.role(&record.connector.member).is_some(),
            _ => false,
        }
    }

    /// The connector's identity as the record names it.
    #[must_use]
    pub fn connector(&self) -> Option<Identity> {
        self.record.as_ref().map(|r| r.connector)
    }
}
