//! The app's side of a connector's enrolment (`specs/yccg-cloud` plan D3.1, adrs.md §d.2.4,
//! criterion 67): the joiner of the connector's one-time code, the comparison it shows, and the
//! machine room the maker's Pair founds (genesis, the connector's `AddMember`, the sealed
//! machine record) before the machine welcome goes to the connector.
//!
//! Pure: the caller carries [`EnrolEvent::Send`] to the pairing socket and the [`Founding`] to a
//! [`MachineRoom`](crate::machine_room::MachineRoom) on its own socket, and calls
//! [`MachineEnrol::welcome`] once that room took the record.

use curvyo_crypto_core::keyring::{Entry, Payload, RecipientWrap, Role};
use curvyo_crypto_core::{
    EnvelopeKind, EpochKey, Identity, IdentityKeys, Sealing, seal, wrap_epoch_key,
};
use curvyo_sync_core::machine_record::MachineRecord;
use curvyo_sync_core::{
    PAIR_WRONG_TRIES, PairEvent, PairFailure, PairJoiner, PairOutput, RefusalReason, RoomId,
};

use crate::machine_room::Founding;

/// What the joiner shows and sends, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnrolEvent {
    /// Bytes for the pairing socket.
    Send(Vec<u8>),
    /// The pairing socket is to be closed.
    Close,
    /// Compare: the connector's name as it sent it, its identity's fingerprint (16 characters
    /// in four groups) and the four check words.
    Compare {
        /// The connector's name.
        name: String,
        /// Its cloud identity's fingerprint.
        fingerprint: String,
        /// The check words.
        words: [&'static str; 4],
    },
    /// The code was wrong; `tries_left` more tries before it locks.
    WrongCode {
        /// Tries left.
        tries_left: u8,
    },
    /// The welcome went to the connector: the enrolment is done on this side.
    Enrolled,
    /// The enrolment ended without one; the word names why (ux-notes 22.3's table).
    Failed(&'static str),
}

/// Fresh entropy for founding the room (from `crypto.getRandomValues` in the page); its
/// secrets are overwritten on drop (review S9; in wasm best effort, as every key holder here).
pub struct FoundingEntropy {
    /// The machine room's id.
    pub room: [u8; 16],
    /// The epoch 0 key.
    pub epoch_key: [u8; 32],
    /// The ephemeral secret of this device's wrap.
    pub wrap: [u8; 32],
    /// The record's nonce.
    pub nonce: [u8; 24],
}

impl FoundingEntropy {
    /// Overwrites the epoch key and the wrap's ephemeral secret.
    fn wipe(&mut self) {
        use zeroize::Zeroize as _;
        self.epoch_key.zeroize();
        self.wrap.zeroize();
    }
}

impl Drop for FoundingEntropy {
    fn drop(&mut self) {
        self.wipe();
    }
}

/// The room founded at Pair, for the caller's [`MachineRoom::found`](crate::machine_room::MachineRoom::found).
pub struct Founded {
    /// The machine room.
    pub room: RoomId,
    /// What the room session writes.
    pub founding: Founding,
    /// The record it holds.
    pub record: MachineRecord,
    /// The epoch 0 key this device keeps for the room, overwritten on drop (review S9).
    pub epoch_key: zeroize::Zeroizing<[u8; 32]>,
}

enum Stage {
    Joining,
    Compared { peer: Identity, name: String },
    Founded { room: RoomId, genesis: [u8; 32] },
    Over,
}

/// One enrolment, from the code to the welcome.
pub struct MachineEnrol {
    joiner: PairJoiner,
    keys: IdentityKeys,
    stage: Stage,
    /// The connector's slot the code names.
    slot: u16,
    /// Wrong codes this device already typed for that slot (the connector counts every try,
    /// criterion 67 b; the joiner hears only "wrong", UX review M2).
    wrong_before: u8,
}

/// The word of a pairing failure (ux-notes 22.3's failure table).
#[must_use]
pub fn failure_word(failure: PairFailure) -> &'static str {
    match failure {
        PairFailure::Refused(
            RefusalReason::Expired | RefusalReason::Unknown | RefusalReason::Used,
        ) => "expired",
        PairFailure::Refused(RefusalReason::Locked) | PairFailure::Locked => "locked",
        PairFailure::Refused(_) => "refused",
        PairFailure::WrongCode => "wrong-code",
        PairFailure::Cancelled => "stopped",
        PairFailure::Gone => "lost",
        PairFailure::Unauthentic | PairFailure::Protocol => "protocol",
    }
}

impl MachineEnrol {
    /// Joins `code` on the cloud `server` as `keys` named `label`; the first events join the
    /// slot. `None` for a code or address that is not one (the field greys Connect before).
    #[must_use]
    pub fn join(
        server: &str,
        code: &str,
        keys: IdentityKeys,
        label: &str,
        entropy: [u8; 32],
    ) -> Option<(Self, Vec<EnrolEvent>)> {
        let slot = curvyo_crypto_core::PairCode::parse(code).ok()?.slot();
        let mut joiner = PairJoiner::machine(server, code, keys.clone(), label, entropy).ok()?;
        let out = joiner.start().ok()?;
        let mut me = Self {
            joiner,
            keys,
            stage: Stage::Joining,
            slot,
            wrong_before: 0,
        };
        let events = me.carry(out);
        Some((me, events))
    }

    /// The connector's slot the code names: the caller counts wrong codes per slot.
    #[must_use]
    pub fn slot(&self) -> u16 {
        self.slot
    }

    /// `wrong` codes this device typed for this slot before this try: a wrong code then says
    /// the tries the connector still allows, never more than it does.
    pub fn count_wrong_before(&mut self, wrong: u8) {
        self.wrong_before = wrong;
    }

    /// Handles one message of the pairing socket.
    pub fn receive(&mut self, bytes: &[u8]) -> Vec<EnrolEvent> {
        let out = self.joiner.receive(bytes);
        self.carry(out)
    }

    /// The pairing socket closed.
    pub fn closed(&mut self) -> Vec<EnrolEvent> {
        let out = self.joiner.closed();
        self.carry(out)
    }

    /// Words differ, Escape or Close: the enrolment stops on both sides.
    pub fn cancel(&mut self) -> Vec<EnrolEvent> {
        self.stage = Stage::Over;
        let out = self.joiner.cancel();
        self.carry(out)
    }

    /// The maker pressed Pair: the machine room with this device its one admin, the connector a
    /// member, and the record naming it, sealed under the epoch 0 key and signed. `None` before
    /// the comparison.
    pub fn pair(&mut self, entropy: &FoundingEntropy) -> Option<Founded> {
        let Stage::Compared { peer, name } = &self.stage else {
            return None;
        };
        let (peer, name) = (*peer, name.clone());
        let room = RoomId(entropy.room);
        let document = room.document_id();
        let key = EpochKey::from_bytes(entropy.epoch_key);
        let me = self.keys.identity();
        let genesis = Entry::sign(
            Vec::new(),
            &self.keys,
            Payload::Genesis {
                document_id: document,
                admins: vec![me],
                epoch0_wraps: vec![RecipientWrap {
                    member: me.member,
                    wrap: wrap_epoch_key(&key, 0, document, &me, entropy.wrap).ok()?,
                }],
            },
        )
        .ok()?;
        let genesis_hash = genesis.try_hash().ok()?;
        let add = Entry::sign(
            vec![genesis_hash],
            &self.keys,
            Payload::AddMember {
                identity: peer,
                role: Role::Member,
                wraps: Vec::new(),
            },
        )
        .ok()?;
        let record = MachineRecord {
            name,
            connector: peer,
            lan_spki_sha256: self.joiner.peer_lan_spki(),
            workspaces: Vec::new(),
        };
        let sealed = seal(
            &Sealing {
                kind: EnvelopeKind::Asset,
                epoch: 0,
                key: &key,
                document_id: document,
                sender_peer: 0,
                signer: Some(&self.keys),
            },
            entropy.nonce,
            &record.encode().ok()?,
        )
        .ok()?;
        self.stage = Stage::Founded {
            room,
            genesis: genesis_hash.0,
        };
        Some(Founded {
            room,
            founding: Founding {
                genesis,
                entries: vec![add],
                sealed,
                record: record.clone(),
            },
            record,
            epoch_key: zeroize::Zeroizing::new(entropy.epoch_key),
        })
    }

    /// The founded room took the record: the machine welcome goes to the connector.
    pub fn welcome(&mut self) -> Vec<EnrolEvent> {
        let Stage::Founded { room, genesis } = self.stage else {
            return Vec::new();
        };
        self.stage = Stage::Over;
        match self.joiner.enrol(room.document_id(), genesis) {
            Ok(out) => self.carry(out),
            Err(_) => vec![EnrolEvent::Failed("protocol")],
        }
    }

    fn carry(&mut self, outputs: Vec<PairOutput>) -> Vec<EnrolEvent> {
        let mut events = Vec::new();
        for output in outputs {
            match output {
                PairOutput::Send(bytes) => events.push(EnrolEvent::Send(bytes)),
                PairOutput::Close => events.push(EnrolEvent::Close),
                PairOutput::Event(event) => self.on_event(event, &mut events),
            }
        }
        events
    }

    fn on_event(&mut self, event: PairEvent, events: &mut Vec<EnrolEvent>) {
        match event {
            PairEvent::Compare { peer, label, words } => {
                events.push(EnrolEvent::Compare {
                    name: label.clone(),
                    fingerprint: peer.fingerprint(),
                    words,
                });
                self.stage = Stage::Compared { peer, name: label };
            }
            PairEvent::WrongCode { tries_left } => {
                events.push(EnrolEvent::WrongCode { tries_left });
            }
            PairEvent::Paired { .. } => events.push(EnrolEvent::Enrolled),
            PairEvent::Failed(PairFailure::WrongCode) => {
                // The connector's slot allows `PAIR_WRONG_TRIES` wrong codes in a row; this try is
                // one more of this device's (UX review M2: never "0 attempts left" at the first).
                let tries_left =
                    PAIR_WRONG_TRIES.saturating_sub(self.wrong_before.saturating_add(1));
                events.push(EnrolEvent::WrongCode { tries_left });
                self.stage = Stage::Over;
            }
            PairEvent::Failed(failure) => {
                if !matches!(self.stage, Stage::Over) || failure != PairFailure::Cancelled {
                    events.push(EnrolEvent::Failed(failure_word(failure)));
                }
                self.stage = Stage::Over;
            }
            PairEvent::Code { .. } | PairEvent::JoinerLeft | PairEvent::Enrolled { .. } => {}
        }
    }
}

#[cfg(test)]
mod wipe_tests {
    use super::FoundingEntropy;

    /// Review S9 (2026-12-24): the founding secrets are overwritten (on drop, by `wipe`); the
    /// founded epoch key is a `Zeroizing` holder.
    #[test]
    fn s9_the_founding_secrets_are_wiped() {
        let mut entropy = FoundingEntropy {
            room: [1; 16],
            epoch_key: [2; 32],
            wrap: [3; 32],
            nonce: [4; 24],
        };
        entropy.wipe();
        assert_eq!(entropy.epoch_key, [0; 32]);
        assert_eq!(entropy.wrap, [0; 32]);
        let held: fn(&super::Founded) -> &zeroize::Zeroizing<[u8; 32]> = |f| &f.epoch_key;
        let _ = held;
    }
}
