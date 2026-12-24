//! The owner's switch-over of a rotated connector (`specs/yccg-cloud` criterion 80 v, adrs.md
//! §d.2.9, ux-notes 22.9): an admin of the machine room adds the connector's next identity, writes
//! the record naming it, and removes the old identity, so the relay refuses the old one and the
//! group's devices open their next channel to the new one.

use curvyo_crypto_core::keyring::{Entry, Payload, Role};
use curvyo_crypto_core::{EnvelopeKind, Identity, Sealing, seal};
use curvyo_sync_core::machine_record::MachineRecord;
use curvyo_sync_core::{ClientFrame, RecordKind};

use super::{MachineRoom, RoomEvent};

/// The push id of a switched-over record (1 is the founding record's, whose `Ack` is
/// [`RoomEvent::RecordStored`]).
pub(super) const MOVE_PUSH: u64 = 2;

impl MachineRoom {
    /// Moves the room to the connector's `next` identity with its new TLS key hash `lan_spki`
    /// (`None` for a connector without a LAN listener), the record sealed with `nonce`. Nothing
    /// happens unless this device is an admin of the room, holds the record and an epoch key,
    /// and `next` is not already the record's connector.
    pub fn move_connector(
        &mut self,
        next: Identity,
        lan_spki: Option<[u8; 32]>,
        nonce: [u8; 24],
    ) -> Vec<RoomEvent> {
        let mut out = Vec::new();
        if !self.is_admitted() || self.role() != Some(Role::Admin) {
            return out;
        }
        let Some(old) = self.record.clone() else {
            return out;
        };
        if old.connector == next {
            return out;
        }
        let Some((epoch, key)) = self.epoch_keys().into_iter().next_back() else {
            return out;
        };
        let record = MachineRecord {
            connector: next,
            lan_spki_sha256: lan_spki,
            ..old.clone()
        };
        let Ok(plain) = record.encode() else {
            return out;
        };
        let Ok(sealed) = seal(
            &Sealing {
                kind: EnvelopeKind::Asset,
                epoch,
                key: &key,
                document_id: self.room.document_id(),
                sender_peer: 0,
                signer: Some(&self.keys),
            },
            nonce,
            &plain,
        ) else {
            return out;
        };
        let heads = self
            .keyring
            .as_ref()
            .map(curvyo_crypto_core::keyring::Keyring::heads)
            .unwrap_or_default();
        let Ok(add) = Entry::sign(
            heads,
            &self.keys,
            Payload::AddMember {
                identity: next,
                role: Role::Member,
                wraps: Vec::new(),
            },
        ) else {
            return out;
        };
        let Ok(added) = add.try_hash() else {
            return out;
        };
        let Ok(remove) = Entry::sign(
            vec![added],
            &self.keys,
            Payload::RemoveMember {
                member: old.connector.member,
            },
        ) else {
            return out;
        };
        self.write_entry(&mut out, add);
        self.write_entry(&mut out, remove);
        // The record push goes last: the relay answers a connection's frames in order, so its
        // `Ack` says the relay holds the two entries, and their heads become this device's pin
        // (it is never served its own). A keepalive `Pong` says nothing of that.
        Self::send(
            &mut out,
            &ClientFrame::Push {
                client_id: MOVE_PUSH,
                kind: RecordKind::Asset,
                envelope: sealed,
            },
        );
        self.heads_at_ack = true;
        self.record = Some(record.clone());
        out.push(RoomEvent::Record(record));
        out
    }
}
