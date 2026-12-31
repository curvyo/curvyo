//! A session's part in the machines (ADR r7rs): the list, the start of the event stream, the
//! edits.

use std::sync::Arc;
use std::time::{Duration, Instant};

use curvyo_connector_core::{ConfigEdit, Message, Peer};

use super::{MachinePart, Session, Socket, send};

/// How often a logged-in session looks for a change.
const LOOK: Duration = Duration::from_millis(200);
/// The shortest time between two `Machines` (criterion 22).
const BETWEEN: Duration = Duration::from_secs(1);

impl Session {
    /// The list as it is now.
    pub(super) fn send_machines(&mut self, socket: &mut Socket, now: Instant) -> bool {
        let machines = self.connector.machines(self.peer.as_ref());
        self.machines_sent = Some(machines.clone());
        self.machines_due = now + BETWEEN;
        send(socket, Message::Machines { machines })
    }

    /// Sends the list again when it changed, at most once a second.
    pub(super) fn flush_machines(&mut self, socket: &mut Socket, now: Instant) -> bool {
        if self.peer.is_none() || now < self.machines_due {
            return true;
        }
        self.machines_due = now + LOOK;
        let machines = self.connector.machines(self.peer.as_ref());
        let changed = self.machines_sent.as_ref().is_none_or(|sent| {
            sent.len() != machines.len()
                || sent.iter().zip(&machines).any(|(a, b)| a.changed_from(b))
        });
        !changed || self.send_machines(socket, now)
    }

    /// A part for each machine that was added since the last look.
    pub(super) fn meet_new_machines(&mut self) {
        for hub in self.connector.hubs() {
            if !self.machines.iter().any(|p| Arc::ptr_eq(&p.hub, &hub)) {
                self.machines.push(MachinePart::new(hub, self.connection));
            }
        }
    }

    /// `EditConfig` of an owner (the gate checked the role).
    pub(super) fn on_edit(
        &mut self,
        socket: &mut Socket,
        edits: &[ConfigEdit],
        peer: &Peer,
    ) -> bool {
        match self.connector.edit_config(edits, peer, self.origin) {
            Ok(applied) => send(
                socket,
                Message::ConfigApplied {
                    token: None,
                    added: applied.added,
                },
            ),
            Err(refused) => send(socket, refused.message()),
        }
    }
}
