//! The joiner's side of a pairing (device B, ADR 0040 decision 4): it joins the slot the code
//! names, runs `CPace` as initiator, sends its confirmation and sealed hello, shows the check
//! words and waits for the opener's Pair, which names the group room.

use curvyo_crypto_core::{
    DocumentId, IdentityKeys, PairChannel, PairCode, PairContext, PairMessage, PairRole,
    PairSecret, PairStart,
};

use super::{
    PairEvent, PairFailure, PairOutput, PairingError, check_label, close, closed_by_peer,
    send_frame, send_message, words,
};
use crate::frame::{ClientFrame, PairCloseReason, RelayFrame};
use crate::server_address::{check_encrypted, normalize_server_address};

/// Where the joiner stands.
enum Stage {
    /// Created; `start` not called.
    Idle,
    /// `PairJoin` sent, waiting for the relay.
    Joining,
    /// Share sent, waiting for the opener's share.
    Sharing { start: Box<PairStart> },
    /// Confirmation sent, waiting for the opener's.
    Confirming { channel: Box<PairChannel> },
    /// Words shown, waiting for the opener's Pair.
    Waiting {
        channel: Box<PairChannel>,
        peer: curvyo_crypto_core::Identity,
        label: String,
    },
    /// Paired, cancelled or failed.
    Ended,
}

/// The joiner's state machine: a device that joins a group, or an app that enrols a connector
/// ([`PairJoiner::machine`]).
pub struct PairJoiner {
    context: PairContext,
    /// In an enrolment, the connector's TLS key hash its hello carried.
    peer_lan_spki: Option<[u8; 32]>,
    server: String,
    slot: u16,
    secret: PairSecret,
    identity: IdentityKeys,
    label: String,
    entropy: [u8; 32],
    stage: Stage,
}

impl PairJoiner {
    /// A joiner for the code `code` (as typed) on the relay at `server` (normalised before it is
    /// bound into the channel), with this device's own keys and name; `entropy` is 32 fresh
    /// bytes for the `CPace` scalar.
    ///
    /// # Errors
    /// `ServerAddress`, `Label`, `Crypto(Malformed)` for a text that is not a code.
    pub fn new(
        server: &str,
        code: &str,
        identity: IdentityKeys,
        label: &str,
        entropy: [u8; 32],
    ) -> Result<Self, PairingError> {
        Self::in_context(PairContext::Device, server, code, identity, label, entropy)
    }

    /// The app's side of a connector's enrolment (`specs/yccg-cloud` adrs.md §d.2.4): it joins
    /// the connector's code, shows the words and the connector's fingerprint, and after the
    /// maker's Pair founds the machine room and calls [`Self::enrol`].
    ///
    /// # Errors
    /// As [`Self::new`].
    pub fn machine(
        server: &str,
        code: &str,
        identity: IdentityKeys,
        label: &str,
        entropy: [u8; 32],
    ) -> Result<Self, PairingError> {
        Self::in_context(PairContext::Machine, server, code, identity, label, entropy)
    }

    fn in_context(
        context: PairContext,
        server: &str,
        code: &str,
        identity: IdentityKeys,
        label: &str,
        entropy: [u8; 32],
    ) -> Result<Self, PairingError> {
        let server = normalize_server_address(server).ok_or(PairingError::ServerAddress)?;
        check_encrypted(&server)?;
        check_label(label)?;
        let code = PairCode::parse(code)?;
        Ok(Self {
            context,
            peer_lan_spki: None,
            server,
            slot: code.slot(),
            secret: code.secret(),
            identity,
            label: label.to_owned(),
            entropy,
            stage: Stage::Idle,
        })
    }

    /// Joins the code's slot; call once the pairing connection is open.
    ///
    /// # Errors
    /// `NotNow` after the first call.
    pub fn start(&mut self) -> Result<Vec<PairOutput>, PairingError> {
        if !matches!(self.stage, Stage::Idle) {
            return Err(PairingError::NotNow);
        }
        self.stage = Stage::Joining;
        let mut out = Vec::new();
        send_frame(&ClientFrame::PairJoin { slot: self.slot }, &mut out);
        Ok(out)
    }

    /// In an enrolment, the SHA-256 of the connector's TLS SPKI its hello carried, once the
    /// comparison is shown; `None` when it does not listen on the local network.
    #[must_use]
    pub fn peer_lan_spki(&self) -> Option<[u8; 32]> {
        self.peer_lan_spki
    }

    /// The maker pressed Pair in an enrolment and the app founded `room` with the genesis entry
    /// `genesis_hash`, added the connector and waited for the relay: the machine welcome goes to
    /// the connector and the enrolment ends here (criterion 67).
    ///
    /// # Errors
    /// `NotNow` before the comparison or in a device pairing; `Crypto` if sealing fails.
    pub fn enrol(
        &mut self,
        room: DocumentId,
        genesis_hash: [u8; 32],
    ) -> Result<Vec<PairOutput>, PairingError> {
        if !matches!(self.stage, Stage::Waiting { .. }) || self.context != PairContext::Machine {
            return Err(PairingError::NotNow);
        }
        let Stage::Waiting {
            mut channel,
            peer,
            label,
        } = std::mem::replace(&mut self.stage, Stage::Ended)
        else {
            return Err(PairingError::NotNow);
        };
        let welcome = channel.machine_welcome_message(room, genesis_hash)?;
        let mut out = Vec::new();
        send_message(&welcome, &mut out);
        send_frame(
            &ClientFrame::PairClose {
                reason: PairCloseReason::Done,
            },
            &mut out,
        );
        out.push(PairOutput::Close);
        out.push(PairOutput::Event(PairEvent::Paired {
            peer,
            label,
            group_room: room,
        }));
        Ok(out)
    }

    /// The maker cancelled on this device.
    pub fn cancel(&mut self) -> Vec<PairOutput> {
        let mut out = Vec::new();
        if !matches!(self.stage, Stage::Ended) {
            self.stage = Stage::Ended;
            close(
                Some(PairCloseReason::Cancelled),
                PairFailure::Cancelled,
                &mut out,
            );
        }
        out
    }

    /// The pairing connection closed under the joiner.
    pub fn closed(&mut self) -> Vec<PairOutput> {
        let mut out = Vec::new();
        if !matches!(self.stage, Stage::Ended) {
            self.stage = Stage::Ended;
            out.push(PairOutput::Event(PairEvent::Failed(PairFailure::Gone)));
        }
        out
    }

    /// Handles one message from the relay.
    pub fn receive(&mut self, bytes: &[u8]) -> Vec<PairOutput> {
        if matches!(self.stage, Stage::Ended) {
            return Vec::new();
        }
        let Ok(frame) = RelayFrame::decode(bytes) else {
            return self.fail(Some(PairCloseReason::Cancelled), PairFailure::Protocol);
        };
        match frame {
            RelayFrame::PairJoined { sid } if matches!(self.stage, Stage::Joining) => {
                self.joined(sid)
            }
            RelayFrame::PairMsg { bytes } => self.on_message(&bytes),
            RelayFrame::PairClose { reason } => self.fail(None, closed_by_peer(reason)),
            RelayFrame::Refused { reason } => self.fail(None, PairFailure::Refused(reason)),
            _ => self.fail(Some(PairCloseReason::Cancelled), PairFailure::Protocol),
        }
    }

    fn joined(&mut self, sid: [u8; 16]) -> Vec<PairOutput> {
        match PairStart::in_context(
            self.context,
            PairRole::Joiner,
            self.secret,
            &self.server,
            sid,
            &self.entropy,
        ) {
            Ok(start) => {
                let mut out = Vec::new();
                send_message(&start.share_message(), &mut out);
                self.stage = Stage::Sharing {
                    start: Box::new(start),
                };
                out
            }
            Err(_) => self.fail(Some(PairCloseReason::Cancelled), PairFailure::Protocol),
        }
    }

    fn on_message(&mut self, bytes: &[u8]) -> Vec<PairOutput> {
        let Ok(message) = PairMessage::parse(bytes) else {
            return self.fail(Some(PairCloseReason::Cancelled), PairFailure::Protocol);
        };
        match (std::mem::replace(&mut self.stage, Stage::Ended), message) {
            (Stage::Sharing { start }, PairMessage::Share(share)) => self.confirm(*start, &share),
            (Stage::Confirming { mut channel }, confirm @ PairMessage::Confirm { .. }) => {
                let Ok(hello) = channel.open_confirm(&confirm) else {
                    return self.fail(Some(PairCloseReason::Cancelled), PairFailure::Unauthentic);
                };
                self.peer_lan_spki = hello.lan_spki_sha256;
                let Ok(indices) = channel.check_words(&self.identity.identity()) else {
                    return self.fail(Some(PairCloseReason::Cancelled), PairFailure::Protocol);
                };
                let out = vec![PairOutput::Event(PairEvent::Compare {
                    peer: hello.identity,
                    label: hello.label.clone(),
                    words: words::check_words(indices),
                })];
                self.stage = Stage::Waiting {
                    channel,
                    peer: hello.identity,
                    label: hello.label,
                };
                out
            }
            (
                Stage::Waiting {
                    channel,
                    peer,
                    label,
                },
                welcome @ PairMessage::Welcome { .. },
            ) if self.context == PairContext::Device => match channel.open_welcome(&welcome) {
                Ok(group_room) => vec![
                    PairOutput::Close,
                    PairOutput::Event(PairEvent::Paired {
                        peer,
                        label,
                        group_room,
                    }),
                ],
                Err(_) => self.fail(Some(PairCloseReason::Cancelled), PairFailure::Unauthentic),
            },
            _ => self.fail(Some(PairCloseReason::Cancelled), PairFailure::Protocol),
        }
    }

    /// Completes `CPace` with the opener's share and sends the confirmation and sealed hello.
    fn confirm(&mut self, start: PairStart, opener_share: &[u8; 32]) -> Vec<PairOutput> {
        let confirm = start.finish(opener_share).and_then(|mut channel| {
            let message = channel.confirm_message(&self.identity, &self.label)?;
            Ok((channel, message))
        });
        let Ok((channel, message)) = confirm else {
            return self.fail(Some(PairCloseReason::Cancelled), PairFailure::Unauthentic);
        };
        let mut out = Vec::new();
        send_message(&message, &mut out);
        self.stage = Stage::Confirming {
            channel: Box::new(channel),
        };
        out
    }

    fn fail(&mut self, reason: Option<PairCloseReason>, failure: PairFailure) -> Vec<PairOutput> {
        self.stage = Stage::Ended;
        let mut out = Vec::new();
        close(reason, failure, &mut out);
        out
    }
}
