//! Noise `KK` of the connector channel (yccg-cloud adrs.md §d.2.2): one fixed protocol, prologue
//! and payload over the `snow` crate, with the entropy passed in.
//!
//! The initiator (an app) and the responder (the connector) know each other's static X25519
//! key from the machine room keyring before the first byte; the relay frame never supplies one.
//! A handshake message carries the payload `0x01` (channel version 1) and nothing else; any
//! other payload, length or tag fails. Transport messages are opened strictly in order: a
//! replayed, reordered, dropped or altered message fails, and so does every message after it.

#[cfg(test)]
mod handshake_tests;
mod resolver;
#[cfg(test)]
mod vectors;

use snow::params::NoiseParams;
use snow::{Builder, HandshakeState, TransportState};
use zeroize::Zeroizing;

use crate::{DocumentId, Identity, IdentityKeys};
use resolver::ChannelResolver;

/// The one protocol the channel speaks (32 bytes, so the initial `h` is the name itself).
pub const NOISE_PROTOCOL_NAME: &str = "Noise_KK_25519_ChaChaPoly_SHA256";
/// The first bytes of the prologue: `label ‖ room id [16] ‖ relay URL text`.
pub const CHANNEL_PROLOGUE_LABEL: &[u8; 27] = b"curvyo-connector-channel-v1";
/// The payload of both handshake messages: channel version 1. There is no negotiation; a
/// later version is a new label.
pub const CHANNEL_VERSION: u8 = 0x01;
/// The longest Noise message (Noise revision 34 §3).
pub const NOISE_MAX_MESSAGE: usize = 65_535;
/// The AEAD tag of every transport message.
pub const NOISE_TAG_LEN: usize = 16;
/// The longest plaintext of one transport message.
pub const NOISE_MAX_PLAINTEXT: usize = NOISE_MAX_MESSAGE - NOISE_TAG_LEN;
/// The length of each handshake message: the ephemeral key (32), the payload (1), its tag (16).
pub const NOISE_HANDSHAKE_LEN: usize = 32 + 1 + NOISE_TAG_LEN;

/// Why a channel handshake or transport message failed. Every failure ends the channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NoiseError {
    /// A handshake message has another length, tag, key or payload than this channel expects.
    #[error("the channel handshake failed")]
    Handshake,
    /// The caller's entropy was asked for a second time or in another size.
    #[error("the channel entropy was drawn twice")]
    Entropy,
    /// A plaintext over [`NOISE_MAX_PLAINTEXT`] or a message over [`NOISE_MAX_MESSAGE`].
    #[error("the channel message is too large")]
    TooLarge,
    /// A transport message failed authentication (altered, replayed, reordered or after a
    /// dropped one), or the transport failed before.
    #[error("the channel message failed authentication")]
    Unauthentic,
}

/// The prologue both ends mix in: [`CHANNEL_PROLOGUE_LABEL`] ‖ room id ‖ the canonical relay URL
/// both sides stored at enrolment, byte for byte (security document C15).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prologue(Vec<u8>);

impl Prologue {
    /// The prologue of the machine room `room` on the relay `relay_url`.
    #[must_use]
    pub fn new(room: &DocumentId, relay_url: &str) -> Self {
        let mut bytes = Vec::with_capacity(CHANNEL_PROLOGUE_LABEL.len() + 16 + relay_url.len());
        bytes.extend_from_slice(CHANNEL_PROLOGUE_LABEL);
        bytes.extend_from_slice(&room.0);
        bytes.extend_from_slice(relay_url.as_bytes());
        Self(bytes)
    }

    /// The bytes mixed into the handshake hash.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// The opening side after its first message, waiting for the responder's.
pub struct Initiator(Handshake);

impl Initiator {
    /// Starts a channel to `peer` and returns the first message (`-> e, es, ss`, payload
    /// `0x01`).
    ///
    /// # Errors
    /// [`NoiseError::Handshake`] when a key is unusable, [`NoiseError::Entropy`] when the
    /// entropy is drawn twice.
    pub fn start(
        own: &IdentityKeys,
        peer: &Identity,
        prologue: &Prologue,
        ephemeral: [u8; 32],
    ) -> Result<(Self, Vec<u8>), NoiseError> {
        let mut handshake = Handshake::build(
            own.agreement_secret(),
            &peer.agreement,
            prologue.as_bytes(),
            Zeroizing::new(ephemeral),
            true,
        )?;
        let first = handshake.write(&[CHANNEL_VERSION])?;
        Ok((Self(handshake), first))
    }

    /// Reads the responder's message (`<- e, ee, se`) and returns the transport.
    ///
    /// # Errors
    /// [`NoiseError::Handshake`] for any other length, a failed tag (another static key, another
    /// prologue) or another payload than `0x01`.
    pub fn finish(mut self, second: &[u8]) -> Result<Transport, NoiseError> {
        if second.len() != NOISE_HANDSHAKE_LEN {
            return Err(NoiseError::Handshake);
        }
        let payload = self.0.read(second)?;
        if payload.as_slice() != [CHANNEL_VERSION] {
            return Err(NoiseError::Handshake);
        }
        self.0.into_transport()
    }
}

/// The answering side: it reads the first message and answers it in one step.
pub struct Responder {
    _private: (),
}

impl Responder {
    /// Reads the initiator's first message and returns the transport and the answer
    /// (`<- e, ee, se`, payload `0x01`). A replayed first message gets an answer the replayer
    /// cannot read, so the first message carries no command (adrs.md §d.2.2).
    ///
    /// # Errors
    /// [`NoiseError::Handshake`] for any other length, a failed tag (another static key, another
    /// prologue) or another payload than `0x01`; [`NoiseError::Entropy`] when the entropy is
    /// drawn twice.
    pub fn accept(
        own: &IdentityKeys,
        peer: &Identity,
        prologue: &Prologue,
        ephemeral: [u8; 32],
        first: &[u8],
    ) -> Result<(Transport, Vec<u8>), NoiseError> {
        if first.len() != NOISE_HANDSHAKE_LEN {
            return Err(NoiseError::Handshake);
        }
        let mut handshake = Handshake::build(
            own.agreement_secret(),
            &peer.agreement,
            prologue.as_bytes(),
            Zeroizing::new(ephemeral),
            false,
        )?;
        let payload = handshake.read(first)?;
        if payload.as_slice() != [CHANNEL_VERSION] {
            return Err(NoiseError::Handshake);
        }
        let second = handshake.write(&[CHANNEL_VERSION])?;
        Ok((handshake.into_transport()?, second))
    }
}

/// The two cipher states after `Split()`: `c1` initiator to responder, `c2` back. No rekey; a
/// channel lives one app session.
pub struct Transport {
    state: TransportState,
    failed: bool,
}

impl Transport {
    /// Seals one plaintext of at most [`NOISE_MAX_PLAINTEXT`] bytes.
    ///
    /// # Errors
    /// [`NoiseError::TooLarge`] for a longer plaintext; [`NoiseError::Unauthentic`] once the
    /// transport has failed or its counter is used up.
    pub fn seal(&mut self, plaintext: &[u8]) -> Result<Vec<u8>, NoiseError> {
        if self.failed {
            return Err(NoiseError::Unauthentic);
        }
        if plaintext.len() > NOISE_MAX_PLAINTEXT {
            return Err(NoiseError::TooLarge);
        }
        let mut message = vec![0; plaintext.len() + NOISE_TAG_LEN];
        if let Ok(len) = self.state.write_message(plaintext, &mut message) {
            message.truncate(len);
            Ok(message)
        } else {
            self.failed = true;
            Err(NoiseError::Unauthentic)
        }
    }

    /// Opens the next message in order. Any failure fails the transport for good: there is no
    /// retry with another nonce.
    ///
    /// # Errors
    /// [`NoiseError::TooLarge`] for a message over [`NOISE_MAX_MESSAGE`],
    /// [`NoiseError::Unauthentic`] for anything that does not open as the next message.
    pub fn open(&mut self, message: &[u8]) -> Result<Vec<u8>, NoiseError> {
        if self.failed {
            return Err(NoiseError::Unauthentic);
        }
        if message.len() > NOISE_MAX_MESSAGE {
            self.failed = true;
            return Err(NoiseError::TooLarge);
        }
        if message.len() < NOISE_TAG_LEN {
            self.failed = true;
            return Err(NoiseError::Unauthentic);
        }
        let mut plaintext = vec![0; message.len()];
        if let Ok(len) = self.state.read_message(message, &mut plaintext) {
            plaintext.truncate(len);
            Ok(plaintext)
        } else {
            self.failed = true;
            Err(NoiseError::Unauthentic)
        }
    }

    /// Whether a message failed: the caller tears the channel down.
    #[must_use]
    pub fn has_failed(&self) -> bool {
        self.failed
    }
}

/// `snow`'s handshake state of exactly [`NOISE_PROTOCOL_NAME`], with raw payloads (the vector
/// tests run the published payloads through it; the public types fix `0x01`).
struct Handshake(HandshakeState);

impl Handshake {
    fn build(
        own_secret: &[u8; 32],
        peer_public: &[u8; 32],
        prologue: &[u8],
        ephemeral: Zeroizing<[u8; 32]>,
        initiator: bool,
    ) -> Result<Self, NoiseError> {
        let params: NoiseParams = NOISE_PROTOCOL_NAME
            .parse()
            .map_err(|_| NoiseError::Handshake)?;
        let builder = Builder::with_resolver(params, Box::new(ChannelResolver::new(ephemeral)))
            .local_private_key(own_secret)
            .and_then(|b| b.remote_public_key(peer_public))
            .and_then(|b| b.prologue(prologue))
            .map_err(|_| NoiseError::Handshake)?;
        let state = if initiator {
            builder.build_initiator()
        } else {
            builder.build_responder()
        };
        state.map(Self).map_err(|_| NoiseError::Handshake)
    }

    fn write(&mut self, payload: &[u8]) -> Result<Vec<u8>, NoiseError> {
        let mut message = vec![0; NOISE_MAX_MESSAGE];
        let len = self.0.write_message(payload, &mut message).map_err(map)?;
        message.truncate(len);
        Ok(message)
    }

    fn read(&mut self, message: &[u8]) -> Result<Vec<u8>, NoiseError> {
        if message.len() > NOISE_MAX_MESSAGE {
            return Err(NoiseError::Handshake);
        }
        let mut payload = vec![0; message.len()];
        let len = self.0.read_message(message, &mut payload).map_err(map)?;
        payload.truncate(len);
        Ok(payload)
    }

    fn into_transport(self) -> Result<Transport, NoiseError> {
        let state = self
            .0
            .into_transport_mode()
            .map_err(|_| NoiseError::Handshake)?;
        Ok(Transport {
            state,
            failed: false,
        })
    }
}

#[allow(clippy::needless_pass_by_value)] // the shape `map_err` takes
fn map(error: snow::Error) -> NoiseError {
    match error {
        snow::Error::Rng => NoiseError::Entropy,
        _ => NoiseError::Handshake,
    }
}
