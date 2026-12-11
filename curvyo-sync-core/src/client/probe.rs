//! Tells whether a server holds a room this device is a member of, without being able to create
//! one (ADR 7xv5 decision 4, the same-cloud check of "Change address...").
//!
//! The probe is the handshake of a current member and no more: `Hello` with a cursor past any
//! record, the `Proof`, one `Ping`. [`ProbeFrame`] has exactly those three variants, so the probe
//! cannot encode a `Keyring`, `Push`, `Snapshot` or claim frame, and a room is only ever created by
//! such a keyring frame. Sans-I/O: the caller opens the socket (after `check_encrypted`), sends the
//! bytes that come out and feeds what arrives.

use curvyo_crypto_core::IdentityKeys;
use curvyo_crypto_core::keyring::{Entry, EntryHash, decode_log};

use crate::frame::{ClientFrame, RefusalReason, RelayFrame, RoomId};
use crate::relay::relay_proof_message;

/// The protocol the probe names in its `Hello`: its three frames are protocol 3's, which every
/// relay since `0096` admits, so it needs no fallback from protocol 4 (plan task A6, Proposal).
pub const PROBE_PROTOCOL_VERSION: u16 = 3;

/// What a probe sends: the only three frames it can build (no `Keyring`, `Push`, `Snapshot` or
/// claim frame exists here).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProbeFrame {
    /// `Hello` for the room, cursor `u64::MAX` (no snapshot, no record comes back).
    Hello,
    /// The `Proof` over the relay's challenge.
    Proof([u8; 64]),
    /// The `Ping` that ends the admission.
    Ping,
}

/// What the probe found out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeVerdict {
    /// The server holds the room with the keyring this device holds: the same cloud.
    SameCloud,
    /// The server does not hold this device in the room (another cloud, a typo): a refusal
    /// `NotAMember`, or a room with another genesis.
    NotHeld,
    /// The server holds the room and removed this device: nothing is rewritten.
    Removed,
    /// Not a Curvyo relay: no `Challenge`, a `Protocol` refusal, or a close before it.
    NotCurvyo,
    /// A relay that would not say: another refusal, or a close after the challenge.
    Unanswered,
}

/// Why a probe cannot be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProbeError {
    /// The stored keyring is empty or damaged, so there is no genesis to compare.
    #[error("the stored keyring has no genesis entry")]
    NoGenesis,
}

/// One room probe against one server.
pub struct RoomProbe {
    room: RoomId,
    identity: IdentityKeys,
    genesis: EntryHash,
    challenged: bool,
    welcomed: bool,
    matched: bool,
    verdict: Option<ProbeVerdict>,
}

impl RoomProbe {
    /// A probe for `room`, with this device's `identity` and the `keyring.log` bytes it stores for
    /// the room (the first entry is the genesis the server must hold).
    ///
    /// # Errors
    /// `NoGenesis` for an empty or damaged log.
    pub fn new(
        room: RoomId,
        identity: IdentityKeys,
        keyring_log: &[u8],
    ) -> Result<Self, ProbeError> {
        let genesis = decode_log(keyring_log)
            .ok()
            .and_then(|entries| entries.into_iter().next())
            .and_then(|entry| entry.try_hash().ok())
            .ok_or(ProbeError::NoGenesis)?;
        Ok(Self {
            room,
            identity,
            genesis,
            challenged: false,
            welcomed: false,
            matched: false,
            verdict: None,
        })
    }

    fn encode(&self, frame: ProbeFrame) -> Vec<u8> {
        match frame {
            ProbeFrame::Hello => ClientFrame::Hello {
                protocol: PROBE_PROTOCOL_VERSION,
                room: self.room,
                since_seq: u64::MAX,
                identity: self.identity.identity().member,
            },
            ProbeFrame::Proof(signature) => ClientFrame::Proof { signature },
            ProbeFrame::Ping => ClientFrame::Ping,
        }
        .encode()
    }

    /// The first message, once the socket is open.
    #[must_use]
    pub fn first_frame(&self) -> Vec<u8> {
        self.encode(ProbeFrame::Hello)
    }

    /// One received message; the messages to send in answer (the `Proof` and the `Ping` after the
    /// `Challenge`, nothing otherwise).
    pub fn receive(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        if self.verdict.is_some() {
            return Vec::new();
        }
        let Ok(frame) = RelayFrame::decode(bytes) else {
            return Vec::new();
        };
        match frame {
            RelayFrame::Challenge { nonce } if !self.challenged => {
                self.challenged = true;
                let signature = self.identity.sign(&relay_proof_message(self.room, &nonce));
                vec![
                    self.encode(ProbeFrame::Proof(signature)),
                    self.encode(ProbeFrame::Ping),
                ]
            }
            RelayFrame::Welcome { .. } if self.challenged => {
                self.welcomed = true;
                Vec::new()
            }
            RelayFrame::Keyring { entry } if self.welcomed => {
                let hash = Entry::decode(&entry).ok().and_then(|e| e.try_hash().ok());
                self.matched |= hash == Some(self.genesis);
                Vec::new()
            }
            RelayFrame::Pong if self.welcomed => {
                self.verdict = Some(if self.matched {
                    ProbeVerdict::SameCloud
                } else {
                    ProbeVerdict::NotHeld
                });
                Vec::new()
            }
            RelayFrame::Refused { reason } => {
                self.verdict = Some(match reason {
                    RefusalReason::NotAMember => ProbeVerdict::NotHeld,
                    RefusalReason::Removed => ProbeVerdict::Removed,
                    RefusalReason::Protocol => ProbeVerdict::NotCurvyo,
                    _ => ProbeVerdict::Unanswered,
                });
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    /// The socket closed or did not open.
    pub fn closed(&mut self) {
        if self.verdict.is_none() {
            self.verdict = Some(if self.challenged {
                ProbeVerdict::Unanswered
            } else {
                ProbeVerdict::NotCurvyo
            });
        }
    }

    /// The verdict, once there is one (after the `Pong`, a refusal or the close). While it is
    /// `None` the caller waits; the 30 s limit is the caller's.
    #[must_use]
    pub fn verdict(&self) -> Option<ProbeVerdict> {
        self.verdict
    }
}

#[cfg(test)]
mod tests {
    use curvyo_crypto_core::keyring::encode_log;

    use super::*;
    use crate::client::{ClientOutput, ClientSession, SessionConfig, SessionStart};
    use crate::frame::ConnectionId;
    use crate::time::Millis;

    const ROOM: RoomId = RoomId([0x31; 16]);

    fn identity() -> IdentityKeys {
        IdentityKeys::from_entropy(&[7; 64])
    }

    /// The genesis of `ROOM` by the device with entropy byte `n`, as a keyring log and as an entry:
    /// the first `Keyring` frame a sharing session sends.
    fn genesis(n: u8) -> (Vec<u8>, Entry) {
        let now = Millis(1_000);
        let mut session = ClientSession::new(
            SessionConfig {
                room: ROOM,
                identity: IdentityKeys::from_entropy(&[n; 64]),
                peer_id: 1,
                nonce_seed: [n; 32],
                entropy_seed: [n.wrapping_add(1); 32],
                since_seq: 0,
                start: SessionStart::Share,
            },
            now,
        )
        .unwrap();
        session.connected(now);
        session.received(&challenge(), now);
        let entry = session
            .drain()
            .into_iter()
            .find_map(|output| match output {
                ClientOutput::Send(bytes) => match ClientFrame::decode(&bytes).ok()? {
                    ClientFrame::Keyring { entry } => Entry::decode(&entry).ok(),
                    _ => None,
                },
                _ => None,
            })
            .expect("a sharing session sends its genesis");
        (encode_log(std::slice::from_ref(&entry)).unwrap(), entry)
    }

    fn log() -> (Vec<u8>, Entry) {
        genesis(7)
    }

    fn challenge() -> Vec<u8> {
        RelayFrame::Challenge { nonce: [5; 32] }.encode()
    }

    fn welcome() -> Vec<u8> {
        RelayFrame::Welcome {
            head_seq: 9,
            snapshot_seq: 0,
            connection: ConnectionId(1),
        }
        .encode()
    }

    fn sent_kinds(frames: &[Vec<u8>]) -> Vec<&'static str> {
        frames
            .iter()
            .map(|bytes| match ClientFrame::decode(bytes).unwrap() {
                ClientFrame::Hello { .. } => "hello",
                ClientFrame::Proof { .. } => "proof",
                ClientFrame::Ping => "ping",
                _ => "FORBIDDEN",
            })
            .collect()
    }

    #[test]
    fn it_says_hello_past_every_record_then_proof_and_ping_and_nothing_else() {
        let (log, _) = log();
        let mut probe = RoomProbe::new(ROOM, identity(), &log).unwrap();
        let first = probe.first_frame();
        let ClientFrame::Hello {
            protocol,
            room,
            since_seq,
            identity: who,
        } = ClientFrame::decode(&first).unwrap()
        else {
            panic!("not a Hello");
        };
        assert_eq!(
            (protocol, room, since_seq, who),
            (
                PROBE_PROTOCOL_VERSION,
                ROOM,
                u64::MAX,
                identity().identity().member
            )
        );
        let answer = probe.receive(&challenge());
        assert_eq!(sent_kinds(&answer), ["proof", "ping"]);
        // Whatever the relay says afterwards, nothing more is ever sent.
        let (_, held) = genesis(7);
        for frame in [
            welcome(),
            RelayFrame::Keyring {
                entry: held.encode().unwrap(),
            }
            .encode(),
            RelayFrame::Record {
                seq: 1,
                kind: crate::frame::RecordKind::Update,
                envelope: vec![1],
            }
            .encode(),
            RelayFrame::Peer {
                connection: ConnectionId(2),
                identity: None,
            }
            .encode(),
            RelayFrame::Pong.encode(),
            challenge(),
        ] {
            assert_eq!(probe.receive(&frame), Vec::<Vec<u8>>::new());
        }
        assert_eq!(probe.verdict(), Some(ProbeVerdict::SameCloud));
    }

    #[test]
    fn a_room_with_another_genesis_is_not_held() {
        let (log, _) = log();
        let (_, foreign) = genesis(9);
        let mut probe = RoomProbe::new(ROOM, identity(), &log).unwrap();
        probe.receive(&challenge());
        probe.receive(&welcome());
        probe.receive(
            &RelayFrame::Keyring {
                entry: foreign.encode().unwrap(),
            }
            .encode(),
        );
        probe.receive(&RelayFrame::Pong.encode());
        assert_eq!(probe.verdict(), Some(ProbeVerdict::NotHeld));
    }

    #[test]
    fn a_pong_without_a_welcome_decides_nothing() {
        let (log, _) = log();
        let mut probe = RoomProbe::new(ROOM, identity(), &log).unwrap();
        probe.receive(&challenge());
        probe.receive(&RelayFrame::Pong.encode());
        assert_eq!(probe.verdict(), None);
    }

    #[test]
    fn each_refusal_and_close_has_its_verdict() {
        let (log, _) = log();
        let run = |script: &[Vec<u8>], close: bool| {
            let mut probe = RoomProbe::new(ROOM, identity(), &log).unwrap();
            for frame in script {
                probe.receive(frame);
            }
            if close {
                probe.closed();
            }
            probe.verdict()
        };
        let refused = |reason| RelayFrame::Refused { reason }.encode();
        assert_eq!(
            run(&[challenge(), refused(RefusalReason::NotAMember)], false),
            Some(ProbeVerdict::NotHeld)
        );
        assert_eq!(
            run(&[challenge(), refused(RefusalReason::Removed)], false),
            Some(ProbeVerdict::Removed)
        );
        assert_eq!(
            run(&[refused(RefusalReason::Protocol)], false),
            Some(ProbeVerdict::NotCurvyo)
        );
        assert_eq!(run(&[], true), Some(ProbeVerdict::NotCurvyo));
        assert_eq!(run(&[challenge()], true), Some(ProbeVerdict::Unanswered));
        assert_eq!(
            run(&[challenge(), refused(RefusalReason::Busy)], false),
            Some(ProbeVerdict::Unanswered)
        );
        assert_eq!(
            run(&[challenge()], false),
            None,
            "waiting: the limit is the caller's"
        );
        assert_eq!(run(&[b"garbage".to_vec()], false), None);
    }

    #[test]
    fn a_missing_or_damaged_genesis_is_no_probe() {
        assert!(matches!(
            RoomProbe::new(ROOM, identity(), &[]),
            Err(ProbeError::NoGenesis)
        ));
        assert!(RoomProbe::new(ROOM, identity(), b"junk").is_err());
    }
}
