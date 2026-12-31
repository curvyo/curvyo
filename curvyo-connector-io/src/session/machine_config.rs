//! The machine config calls of one connection (`specs/bkdk-canonical-machine-interface` S1b-C2,
//! S1b-C3): what `GetMachineConfig`, `SetMachineConfig` and a push of another connection's
//! change send down the socket, in order.

use curvyo_connector_core::{Message, Peer};

use super::{MachinePart, Socket, send};

impl MachinePart {
    /// `GetMachineConfig` and `SetMachineConfig` of a logged-in client (the access table has
    /// judged the role).
    pub(super) fn on_machine_config(
        &mut self,
        socket: &mut Socket,
        message: Message,
        peer: &Peer,
    ) -> bool {
        // A push queued before this call is older than the answer: it goes first.
        if !self.flush_machine_config(socket) {
            return false;
        }
        if let Message::SetMachineConfig { config, base } = message {
            let answers =
                self.hub
                    .set_machine_config(&config, base.as_deref(), peer, self.connection);
            return answers.into_iter().all(|answer| send(socket, answer));
        }
        let answer = if self.config_updates.is_some() {
            self.hub.machine_config()
        } else {
            let (answer, updates) = self.hub.subscribe_machine_config(self.connection);
            self.config_updates = Some(updates);
            answer
        };
        send(socket, answer)
    }

    /// Sends the changes of the config other connections made, the last one only.
    pub(super) fn flush_machine_config(&mut self, socket: &mut Socket) -> bool {
        let Some(updates) = &self.config_updates else {
            return true;
        };
        let mut last = None;
        while let Ok(message) = updates.try_recv() {
            last = Some(message);
        }
        last.is_none_or(|message| send(socket, message))
    }
}
