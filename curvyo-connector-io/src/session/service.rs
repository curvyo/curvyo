//! The maintenance calls of one connection (`specs/zxzg-machine-maintenance` MM4, MM11): the first
//! `GetServiceTasks` makes the connection follow the tasks; the four calls are answered with the
//! tasks as they are afterwards; a connection that sent `units` on any call gets the units form,
//! every other the form of slice 1 with its Job hours tasks only.

use std::time::Instant;

use curvyo_connector_core::{Message, Peer, legacy_form};

use super::{MachinePart, Socket, send};

/// Whether a service call asks for the units form.
fn asks_units(message: &Message) -> bool {
    match message {
        Message::GetServiceTasks { units }
        | Message::AddServiceTask { units, .. }
        | Message::EditServiceTask { units, .. }
        | Message::RemoveServiceTask { units, .. }
        | Message::MarkServiceDone { units, .. } => *units,
        _ => false,
    }
}

impl MachinePart {
    /// `GetServiceTasks` and the four task calls of a logged-in client.
    pub(super) fn on_service(
        &mut self,
        socket: &mut Socket,
        message: Message,
        peer: &Peer,
    ) -> bool {
        self.service_units |= asks_units(&message);
        let answer = if matches!(message, Message::GetServiceTasks { .. }) {
            if self.service_updates.is_some() {
                self.hub.service_call(message, peer, Instant::now())
            } else {
                let (answer, updates) = self.hub.subscribe_service();
                self.service_updates = Some(updates);
                answer
            }
        } else {
            self.hub.service_call(message, peer, Instant::now())
        };
        send(socket, self.service_form(answer))
    }

    /// `message` in the form this connection reads.
    fn service_form(&self, message: Message) -> Message {
        if self.service_units {
            message
        } else {
            legacy_form(message)
        }
    }

    /// Sends the pushes of the tasks this connection follows.
    pub(super) fn flush_service(&mut self, socket: &mut Socket) -> bool {
        let Some(updates) = &self.service_updates else {
            return true;
        };
        let mut last = None;
        while let Ok(message) = updates.try_recv() {
            last = Some(message);
        }
        last.is_none_or(|message| send(socket, self.service_form(message)))
    }
}
