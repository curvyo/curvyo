//! How the hub ties a leased frame to the one connection that started it (ADR zc4t decision 3):
//! only that connection keeps, ends or replaces the loop or the powered frame, and its close is
//! the frame stop.

use std::sync::PoisonError;
use std::time::Instant;

use curvyo_connector_core::{ErrorCode, Event, JobKind, Machine, Message, Peer, Uuid};

use super::Hub;

/// The connection that holds the leased frame in `machine`'s slot: the holder stays only while
/// its frame id is the slot's leased frame, so a frame that ended holds nothing of the next.
fn holder_now(machine: &Machine, holder: &mut Option<(u64, Uuid)>) -> Option<u64> {
    if holder.is_some_and(|(_, id)| machine.frame_loop_id() != Some(id)) {
        *holder = None;
    }
    holder.map(|(connection, _)| connection)
}

/// The frame a message of `connection` may make leased: a frame `SubmitJob` or a `JobChunk`.
fn frame_of(message: &Message) -> Option<Uuid> {
    match message {
        Message::SubmitJob {
            job_id,
            kind: JobKind::Frame,
            ..
        }
        | Message::JobChunk { job_id, .. } => Some(*job_id),
        _ => None,
    }
}

/// Whether `message` belongs to a looped frame: a looped `SubmitJob`, a replacement, a
/// keep-alive or the end of the loop.
#[must_use]
pub(crate) fn is_frame_loop(message: &Message) -> bool {
    match message {
        Message::SubmitJob {
            kind: JobKind::Frame,
            looped,
            replaces,
            ..
        } => *looped || replaces.is_some(),
        Message::FrameKeep { .. } | Message::FrameLoopEnd { .. } => true,
        _ => false,
    }
}

impl Hub {
    /// A message of a looped frame (see `is_frame_loop`) from the client `peer` on the
    /// connection `connection`. The machine's clock is set to now first, so the lease counts
    /// from this message. While a loop is held, another connection's keep-alive, end or
    /// replacement is refused and changes nothing, even under the same client name.
    pub fn frame_loop_on(
        &self,
        connection: u64,
        message: Message,
        peer: &Peer,
        now: Instant,
    ) -> Vec<Message> {
        let mut inner = self.lock();
        self.turn(&mut inner, &[], now);
        let at = self.at(now);
        self.apply(&mut inner, Event::Clock(at), now, &mut Vec::new());
        let mut holder = self
            .frame_holder
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let held = holder_now(&inner.machine, &mut holder);
        let starts = matches!(
            message,
            Message::SubmitJob {
                looped: true,
                replaces: None,
                ..
            }
        );
        if !starts && held.is_some_and(|h| h != connection) {
            return vec![Message::Error {
                code: ErrorCode::WrongState,
                message: "Another client holds the frame.".to_owned(),
            }];
        }
        let started = match &message {
            Message::SubmitJob { job_id, .. } if starts => Some(*job_id),
            _ => None,
        };
        let mut direct = Vec::new();
        self.apply(
            &mut inner,
            Event::Message(message, peer.clone()),
            now,
            &mut direct,
        );
        if let Some(id) = started.filter(|id| inner.machine.frame_loop_id() == Some(*id)) {
            *holder = Some((connection, id));
        }
        holder_now(&inner.machine, &mut holder);
        direct
    }

    /// A message of the client `peer` on the connection `connection`, as
    /// [`Hub::handle_message`]: when it is the `SubmitJob` or the chunk that makes its own frame
    /// the leased one (a frame that lights the laser and runs once), that connection holds it,
    /// claimed under the same lock as the message.
    pub fn handle_message_on(
        &self,
        connection: u64,
        message: Message,
        peer: &Peer,
        now: Instant,
    ) -> Vec<Message> {
        let claim = frame_of(&message).map(|id| (connection, id));
        self.handle_message_claiming(message, peer, now, claim)
    }

    /// Makes `connection` the holder of the frame `job_id` when that frame is now the leased
    /// one and nobody holds it.
    pub(super) fn claim_frame(&self, machine: &Machine, (connection, job_id): (u64, Uuid)) {
        let mut holder = self
            .frame_holder
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if holder_now(machine, &mut holder).is_none() && machine.frame_loop_id() == Some(job_id) {
            *holder = Some((connection, job_id));
        }
    }

    /// The connection `connection` closed: when it holds the leased frame, the frame stop (or
    /// the waiting frame is discarded).
    pub fn frame_loop_gone(&self, connection: u64, now: Instant) {
        // Asked without the machine's lock first: the close of a connection that holds no frame
        // here never waits for this machine (`specs/0177` MM7).
        let holds = self
            .frame_holder
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some_and(|(holder, _)| holder == connection);
        if !holds {
            return;
        }
        let mut inner = self.lock();
        let mut holder = self
            .frame_holder
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if holder_now(&inner.machine, &mut holder) != Some(connection) {
            return;
        }
        *holder = None;
        if inner.machine.frame_loop_id().is_some() {
            self.turn(&mut inner, &[], now);
            self.apply(&mut inner, Event::FrameLoopGone, now, &mut Vec::new());
        }
    }
}
