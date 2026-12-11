//! The maintenance calls of one connection (`specs/zxzg-machine-maintenance` MM4): the first
//! `GetServiceTasks` makes the connection follow the tasks; the four calls are answered with the
//! tasks as they are afterwards.

use std::time::Instant;

use curvyo_connector_core::{Message, Peer};

use super::{Session, Socket, send};

impl Session {
    /// `GetServiceTasks` and the four task calls of a logged-in client.
    pub(super) fn on_service(
        &mut self,
        socket: &mut Socket,
        message: Message,
        peer: &Peer,
    ) -> bool {
        if message == Message::GetServiceTasks {
            let answer = if self.service_updates.is_some() {
                self.hub
                    .service_call(Message::GetServiceTasks, peer, Instant::now())
            } else {
                let (answer, updates) = self.hub.subscribe_service();
                self.service_updates = Some(updates);
                answer
            };
            return send(socket, answer);
        }
        let answer = self.hub.service_call(message, peer, Instant::now());
        send(socket, answer)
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
        last.is_none_or(|message| send(socket, message))
    }
}
