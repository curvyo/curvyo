//! The add-on calls of one connection (ADR gy9m R8; criteria 43, 44, 52): the first `GetAddons`
//! makes the connection follow the add-ons and see the pause cause in `Status`; any other
//! connection never gets an `Addons` push and its statuses leave the cause out.

use curvyo_connector_core::Message;

use super::{MachinePart, Socket, send};

impl MachinePart {
    /// `GetAddons`: the add-ons as they are, then every change.
    pub(super) fn on_get_addons(&mut self, socket: &mut Socket) -> bool {
        let (answer, updates) = self.hub.subscribe_addons();
        self.addon_updates = Some(updates);
        send(socket, answer)
    }

    /// Sends the pushes of the add-ons this connection follows.
    pub(super) fn flush_addons(&mut self, socket: &mut Socket) -> bool {
        let Some(updates) = &self.addon_updates else {
            return true;
        };
        let mut last = None;
        while let Ok(message) = updates.try_recv() {
            last = Some(message);
        }
        last.is_none_or(|message| send(socket, message))
    }

    /// `message` as this connection reads it: a `Status` keeps the add-on pause cause only for
    /// a connection that asked for add-ons.
    pub(super) fn addon_form(&self, message: Message) -> Message {
        if self.addon_updates.is_some() {
            message
        } else {
            curvyo_connector_core::addon::with_failure(message, None)
        }
    }
}
