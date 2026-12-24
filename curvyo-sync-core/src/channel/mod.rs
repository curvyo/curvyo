//! One end of a connector channel inside Noise `KK` (yccg-cloud adrs.md §d.2.3), the same pure
//! state machine for the app and the connector.
//!
//! Each Noise plaintext is one record (`record.rs`). Data records carry the parts of a
//! `curvyo-connector-core` JSON frame and are bound by credit: each side may have at most
//! [`CHANNEL_WINDOW`] data records in flight until the other grants more, which it does as it
//! hands frames on at the pace of `pace.rs`. A priority record (Stop, Pause) needs no credit and is
//! handed on before every queued frame. Every failure ends the channel for good; the caller
//! closes it at the relay with [`ChannelFailure::reason`]. The caller passes the time and the
//! entropy; nothing here reads a clock or draws a random byte.

mod pace;
mod record;

use std::collections::VecDeque;

use curvyo_crypto_core::noise::{Initiator, NoiseError, Prologue, Responder, Transport};
use curvyo_crypto_core::{Identity, IdentityKeys};

use crate::{ChannelReason, Millis};
use record::Record;

pub use pace::{
    CHANNEL_FRAME_BURST, CHANNEL_FRAMES_PER_SECOND, CHANNEL_QUEUE_BYTES, CHANNEL_QUEUE_RECORDS,
};
pub use record::{
    CHANNEL_RECORD_BODY_MAX, RECORD_CREDIT, RECORD_LAST, RECORD_MORE, RECORD_PRIORITY,
};

/// Data records each side may send before the other grants more.
pub const CHANNEL_WINDOW: u16 = 4;
/// The time from the start of a channel to the initiator's first transport message.
pub const CHANNEL_HANDSHAKE_MS: u64 = 10_000;
/// The longest reassembled frame: `MAX_FRAME_BYTES` of `curvyo-connector-core`'s codec (1 MiB).
pub const CHANNEL_FRAME_MAX: usize = 1024 * 1024;

/// Why a channel ended at this end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelFailure {
    /// The handshake or a transport message failed: a swapped key, another prologue, a replayed,
    /// reordered, dropped or altered message ("could not be verified").
    Unverified,
    /// The handshake and the initiator's first transport message took over
    /// [`CHANNEL_HANDSHAKE_MS`].
    HandshakeTimeout,
    /// A frame grew over [`CHANNEL_FRAME_MAX`].
    TooLarge,
    /// The peer sent past the receive queue's bounds.
    Rate,
    /// A record of an unknown kind, an empty plaintext or a frame that is not UTF-8.
    Protocol,
}

impl ChannelFailure {
    /// The reason the caller sends in `ChannelClose`.
    #[must_use]
    pub fn reason(self) -> ChannelReason {
        match self {
            Self::TooLarge => ChannelReason::TooLarge,
            Self::Rate => ChannelReason::Rate,
            Self::Unverified | Self::HandshakeTimeout | Self::Protocol => ChannelReason::Protocol,
        }
    }
}

/// What a received message or the passing time produced, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelEvent {
    /// A Noise message for the relay (`ChannelMsg`): a credit grant or data that was waiting.
    Send(Vec<u8>),
    /// The channel is authenticated: at the initiator when the answer verified, at the responder
    /// at the initiator's first transport message.
    Ready,
    /// A whole frame, in order.
    Frame(String),
    /// A priority frame, handed on before every queued frame.
    Priority(String),
    /// The channel ended; nothing more comes out of it.
    Ended(ChannelFailure),
}

/// Why a send was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ChannelError {
    /// The channel has ended.
    #[error("the channel has ended")]
    Ended,
    /// The frame is over [`CHANNEL_FRAME_MAX`], or a priority frame over one record.
    #[error("the frame is too large for the channel")]
    TooLarge,
}

enum Phase {
    /// The initiator waits for the responder's answer.
    Answer(Box<Initiator>),
    Open(Transport),
    Ended,
}

/// One end of a channel.
pub struct ChannelEnd {
    phase: Phase,
    ready: bool,
    started: Millis,
    /// Data records this end may still send.
    credit: u32,
    /// Data records waiting for credit (or, at the initiator, for the answer).
    outbox: VecDeque<Record>,
    /// Priority records waiting for the answer (initiator only).
    priority_out: VecDeque<Record>,
    queue: pace::Queue,
    bucket: pace::Bucket,
    assembling: Vec<u8>,
}

impl ChannelEnd {
    fn new(phase: Phase, ready: bool, now: Millis) -> Self {
        Self {
            phase,
            ready,
            started: now,
            credit: u32::from(CHANNEL_WINDOW),
            outbox: VecDeque::new(),
            priority_out: VecDeque::new(),
            queue: pace::Queue::default(),
            bucket: pace::Bucket::full(now),
            assembling: Vec::new(),
        }
    }

    /// Opens a channel to `peer` (the app's side) and returns the handshake for `ChannelOpen`.
    ///
    /// # Errors
    /// [`ChannelFailure::Unverified`] when the keys or the entropy are unusable.
    pub fn initiate(
        own: &IdentityKeys,
        peer: &Identity,
        prologue: &Prologue,
        ephemeral: [u8; 32],
        now: Millis,
    ) -> Result<(Self, Vec<u8>), ChannelFailure> {
        let (initiator, first) = Initiator::start(own, peer, prologue, ephemeral)
            .map_err(|_| ChannelFailure::Unverified)?;
        Ok((
            Self::new(Phase::Answer(Box::new(initiator)), false, now),
            first,
        ))
    }

    /// Answers a `ChannelIncoming` from `peer` (the connector's side) and returns the answer for
    /// `ChannelMsg`. The channel is [`ChannelEvent::Ready`] only at the initiator's first transport
    /// message: a replayed handshake gets an answer and never becomes ready.
    ///
    /// # Errors
    /// [`ChannelFailure::Unverified`] for a handshake that does not verify.
    pub fn accept(
        own: &IdentityKeys,
        peer: &Identity,
        prologue: &Prologue,
        ephemeral: [u8; 32],
        first: &[u8],
        now: Millis,
    ) -> Result<(Self, Vec<u8>), ChannelFailure> {
        let (transport, second) = Responder::accept(own, peer, prologue, ephemeral, first)
            .map_err(|_| ChannelFailure::Unverified)?;
        Ok((Self::new(Phase::Open(transport), false, now), second))
    }

    /// Whether the channel is authenticated.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.ready && !self.is_ended()
    }

    /// Whether the channel has ended.
    #[must_use]
    pub fn is_ended(&self) -> bool {
        matches!(self.phase, Phase::Ended)
    }

    /// Handles one message the relay delivered (`ChannelData`).
    pub fn receive(&mut self, message: &[u8], now: Millis) -> Vec<ChannelEvent> {
        let mut events = Vec::new();
        if self.check_deadline(now, &mut events) {
            return events;
        }
        match std::mem::replace(&mut self.phase, Phase::Ended) {
            Phase::Ended => {}
            Phase::Answer(initiator) => match (*initiator).finish(message) {
                Ok(transport) => {
                    self.phase = Phase::Open(transport);
                    self.ready = true;
                    events.push(ChannelEvent::Ready);
                    // The first transport message, so the responder is ready before the first
                    // command.
                    self.seal_into(&Record::Credit(0), &mut events);
                    while let Some(priority) = self.priority_out.pop_front() {
                        self.seal_into(&priority, &mut events);
                    }
                    self.flush_into(&mut events);
                }
                Err(_) => self.fail(ChannelFailure::Unverified, &mut events),
            },
            Phase::Open(mut transport) => {
                let opened = transport.open(message);
                self.phase = Phase::Open(transport);
                match opened {
                    Ok(plaintext) => self.handle(&plaintext, now, &mut events),
                    Err(NoiseError::TooLarge) => self.fail(ChannelFailure::TooLarge, &mut events),
                    Err(_) => self.fail(ChannelFailure::Unverified, &mut events),
                }
            }
        }
        events
    }

    /// Hands on what the pace allows by `now` and ends a channel past its handshake time.
    pub fn tick(&mut self, now: Millis) -> Vec<ChannelEvent> {
        let mut events = Vec::new();
        if !self.check_deadline(now, &mut events) && self.ready {
            self.drain(now, &mut events);
        }
        events
    }

    /// When [`tick`](Self::tick) has something to do: the handshake deadline while not ready,
    /// else the time the pace allows the next queued frame; `None` when nothing waits.
    #[must_use]
    pub fn wake_at(&self) -> Option<Millis> {
        if self.is_ended() {
            return None;
        }
        if !self.ready {
            return Some(self.started.plus(CHANNEL_HANDSHAKE_MS));
        }
        if self.queue.is_empty() {
            return None;
        }
        Some(self.bucket.at().plus(self.bucket.wait_ms()))
    }

    /// The Noise messages that carry `frame` now; parts beyond the credit wait and come out of a
    /// later [`receive`](Self::receive) as [`ChannelEvent::Send`].
    ///
    /// # Errors
    /// [`ChannelError::Ended`], or [`ChannelError::TooLarge`] for a frame over
    /// [`CHANNEL_FRAME_MAX`].
    pub fn send(&mut self, frame: &str) -> Result<Vec<Vec<u8>>, ChannelError> {
        if self.is_ended() {
            return Err(ChannelError::Ended);
        }
        if frame.len() > CHANNEL_FRAME_MAX {
            return Err(ChannelError::TooLarge);
        }
        self.outbox.extend(Record::parts(frame.as_bytes()));
        let mut events = Vec::new();
        self.flush_into(&mut events);
        Self::messages(events)
    }

    /// The Noise message of a priority frame (Stop or Pause), sent at once without credit.
    ///
    /// # Errors
    /// [`ChannelError::Ended`], or [`ChannelError::TooLarge`] for a frame over one record.
    pub fn send_priority(&mut self, frame: &str) -> Result<Vec<Vec<u8>>, ChannelError> {
        if self.is_ended() {
            return Err(ChannelError::Ended);
        }
        if frame.is_empty() || frame.len() > CHANNEL_RECORD_BODY_MAX {
            return Err(ChannelError::TooLarge);
        }
        let record = Record::Priority(frame.as_bytes().to_vec());
        if matches!(self.phase, Phase::Answer(_)) {
            self.priority_out.push_back(record);
            return Ok(Vec::new());
        }
        let mut events = Vec::new();
        self.seal_into(&record, &mut events);
        Self::messages(events)
    }

    fn messages(events: Vec<ChannelEvent>) -> Result<Vec<Vec<u8>>, ChannelError> {
        let mut out = Vec::new();
        for event in events {
            match event {
                ChannelEvent::Send(message) => out.push(message),
                ChannelEvent::Ended(_) => return Err(ChannelError::Ended),
                _ => {}
            }
        }
        Ok(out)
    }

    /// Ends a channel whose handshake time passed; `true` when it has ended.
    fn check_deadline(&mut self, now: Millis, events: &mut Vec<ChannelEvent>) -> bool {
        if self.is_ended() {
            return true;
        }
        if !self.ready && now.since(self.started) >= CHANNEL_HANDSHAKE_MS {
            self.fail(ChannelFailure::HandshakeTimeout, events);
            return true;
        }
        false
    }

    fn handle(&mut self, plaintext: &[u8], now: Millis, events: &mut Vec<ChannelEvent>) {
        let Some(record) = Record::decode(plaintext) else {
            self.fail(ChannelFailure::Protocol, events);
            return;
        };
        if !self.ready {
            self.ready = true;
            events.push(ChannelEvent::Ready);
        }
        match record {
            Record::Credit(n) => {
                self.credit = self.credit.saturating_add(u32::from(n));
                self.flush_into(events);
            }
            Record::Priority(body) => match String::from_utf8(body) {
                Ok(frame) => events.push(ChannelEvent::Priority(frame)),
                Err(_) => self.fail(ChannelFailure::Protocol, events),
            },
            Record::Part { last, body } => {
                if self.queue.push(last, body) {
                    self.drain(now, events);
                } else {
                    self.fail(ChannelFailure::Rate, events);
                }
            }
        }
    }

    /// Hands queued parts on while the pace allows and grants one credit per part handed on.
    fn drain(&mut self, now: Millis, events: &mut Vec<ChannelEvent>) {
        self.bucket.refill(now);
        let mut handed: u16 = 0;
        while let Some(last) = self.queue.front_is_last() {
            if last && !self.bucket.has_one() {
                break;
            }
            let Some((last, body)) = self.queue.pop() else {
                break;
            };
            handed = handed.saturating_add(1);
            if self.assembling.len() + body.len() > CHANNEL_FRAME_MAX {
                self.fail(ChannelFailure::TooLarge, events);
                return;
            }
            self.assembling.extend_from_slice(&body);
            if last {
                self.bucket.take_one();
                if let Ok(frame) = String::from_utf8(std::mem::take(&mut self.assembling)) {
                    events.push(ChannelEvent::Frame(frame));
                } else {
                    self.fail(ChannelFailure::Protocol, events);
                    return;
                }
            }
        }
        if handed > 0 {
            self.seal_into(&Record::Credit(handed), events);
        }
    }

    /// Seals the data records the credit allows.
    fn flush_into(&mut self, events: &mut Vec<ChannelEvent>) {
        if !matches!(self.phase, Phase::Open(_)) {
            return;
        }
        while self.credit > 0 {
            let Some(record) = self.outbox.pop_front() else {
                break;
            };
            self.credit -= 1;
            self.seal_into(&record, events);
        }
    }

    fn seal_into(&mut self, record: &Record, events: &mut Vec<ChannelEvent>) {
        let Phase::Open(transport) = &mut self.phase else {
            return;
        };
        match transport.seal(&record.encode()) {
            Ok(message) => events.push(ChannelEvent::Send(message)),
            Err(_) => self.fail(ChannelFailure::Unverified, events),
        }
    }

    fn fail(&mut self, failure: ChannelFailure, events: &mut Vec<ChannelEvent>) {
        self.phase = Phase::Ended;
        self.outbox.clear();
        self.priority_out.clear();
        self.queue = pace::Queue::default();
        self.assembling = Vec::new();
        events.push(ChannelEvent::Ended(failure));
    }
}
