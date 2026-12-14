//! How the hub takes `FireTest` (ADR p4a3 decision 10): one step at a time, the answer
//! `FireEnded` goes to the connection that asked, and a closing connection stops its step.

use std::sync::mpsc::channel;
use std::time::Instant;

use curvyo_connector_core::{ErrorCode, Event, Message, Peer, State};

use crate::admin_log::AdminEvent;

use super::{FireStart, Hub, Inner};

impl Hub {
    /// `FireTest` from the client `peer` on `connection`: refused with its cause at once, or
    /// the channel on which `FireEnded` comes when the laser is off again.
    pub fn fire_test(
        &self,
        connection: u64,
        message: Message,
        peer: &Peer,
        now: Instant,
    ) -> FireStart {
        let mut inner = self.lock();
        self.turn(&mut inner, &[], now);
        let at = self.at(now);
        self.apply(&mut inner, Event::Clock(at), now, &mut Vec::new());
        if inner.fire_waiter.is_some() {
            return FireStart::Answer(Box::new(Message::Error {
                code: ErrorCode::WrongState,
                message: "Not idle.".to_owned(),
            }));
        }
        let fired = match &message {
            Message::FireTest { s, dwell_ms } => Some((*s, *dwell_ms)),
            _ => None,
        };
        let (sender, receiver) = channel();
        inner.fire_waiter = Some((connection, sender));
        let mut direct = Vec::new();
        self.apply(
            &mut inner,
            Event::Message(message, peer.clone()),
            now,
            &mut direct,
        );
        if inner.machine.state() == State::Pulsing {
            // One `admin.log` line per step that fires (who, how strong, how long), written
            // when the step ends and did not end refused at the wire.
            if let Some((s, dwell_ms)) = fired {
                inner.fire_log = Some((peer.name.clone(), AdminEvent::FireTest { s, dwell_ms }));
            }
            return FireStart::Wait(receiver);
        }
        inner.fire_waiter = None;
        inner.fire_log = None;
        let answer = receiver
            .try_recv()
            .ok()
            .or_else(|| direct.into_iter().next())
            .unwrap_or_else(|| inner.machine.status());
        FireStart::Answer(Box::new(answer))
    }

    /// The connection `connection` closed: a fire step it asked for is stopped at once, and
    /// the controller side writes `M5` as every stop does.
    pub fn fire_gone(&self, connection: u64, peer: &Peer, now: Instant) {
        let mut inner = self.lock();
        if inner.fire_waiter.as_ref().map(|(c, _)| *c) != Some(connection) {
            return;
        }
        self.turn(&mut inner, &[], now);
        let event = Event::Message(Message::Stop, peer.clone());
        self.apply(&mut inner, event, now, &mut Vec::new());
        inner.fire_waiter = None;
    }

    /// `FireEnded` of the machine: to the connection that waits for it.
    pub(super) fn route_fire_ended(inner: &mut Inner, message: Message) -> Option<Message> {
        match inner.fire_waiter.take() {
            Some((_, sender)) => {
                let _ = sender.send(message);
                None
            }
            None => Some(message),
        }
    }
}
