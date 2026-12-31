//! How the hub ties a leased frame to the one connection that started it (ADR zc4t decision 3):
//! only that connection keeps, ends or replaces the loop or the powered frame, and its close is
//! the frame stop.

use std::sync::PoisonError;
use std::time::Instant;

use curvyo_connector_core::{ErrorCode, Event, JobKind, Machine, Message, Peer, Uuid};

use super::Hub;

/// The holder of the leased frame in `machine`'s slot: kept while the frame is leased, taken
/// from the connection that sent a frame to run once when that frame turned out powered, and
/// none without a lease.
fn holder_now(machine: &Machine, holder: &mut Option<u64>, sender: Option<(u64, Uuid)>) {
    let Some(leased) = machine.frame_loop_id() else {
        *holder = None;
        return;
    };
    if holder.is_none()
        && let Some((connection, _)) = sender.filter(|(_, id)| *id == leased)
    {
        *holder = Some(connection);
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
        holder_now(&inner.machine, &mut holder, self.sender());
        let starts = matches!(
            message,
            Message::SubmitJob {
                looped: true,
                replaces: None,
                ..
            }
        );
        if !starts && holder.is_some_and(|h| h != connection) {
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
        let live = inner.machine.frame_loop_id();
        if started.is_some() && live == started {
            *holder = Some(connection);
        } else if live.is_none() {
            *holder = None;
        }
        direct
    }

    /// A frame to run once was sent on `connection`: should it light the laser, that
    /// connection holds it under the lease.
    pub fn note_frame(&self, connection: u64, job_id: Uuid) {
        *self
            .frame_sender
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some((connection, job_id));
    }

    fn sender(&self) -> Option<(u64, Uuid)> {
        *self
            .frame_sender
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The connection `connection` closed: when it holds the leased frame, the frame stop (or
    /// the waiting frame is discarded).
    pub fn frame_loop_gone(&self, connection: u64, now: Instant) {
        let mut inner = self.lock();
        let mut holder = self
            .frame_holder
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        holder_now(&inner.machine, &mut holder, self.sender());
        if *holder != Some(connection) {
            return;
        }
        *holder = None;
        if inner.machine.frame_loop_id().is_some() {
            self.turn(&mut inner, &[], now);
            self.apply(&mut inner, Event::FrameLoopGone, now, &mut Vec::new());
        }
    }
}
