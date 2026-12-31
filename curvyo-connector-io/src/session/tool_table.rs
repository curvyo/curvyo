//! The tool table calls of one connection (`specs/cac8` slice 4 criteria 22 and 23): what `GetToolTable`,
//! `SetToolTable` and a push of another connection's change send down the socket, in order.

use curvyo_connector_core::{Message, Peer};

use super::{MachinePart, Socket, send};

impl MachinePart {
    /// `GetToolTable` and `SetToolTable` of a logged-in client (the access table has judged the role).
    pub(super) fn on_tool_table(
        &mut self,
        socket: &mut Socket,
        message: Message,
        peer: &Peer,
    ) -> bool {
        // A push queued before this call is older than the answer: it goes first.
        if !self.flush_tool_table(socket) {
            return false;
        }
        if let Message::SetToolTable { table, base } = message {
            let answers = self
                .hub
                .set_tool_table(&table, base.as_deref(), peer, self.connection);
            return answers.into_iter().all(|answer| send(socket, answer));
        }
        let answer = if self.tool_table_updates.is_some() {
            self.hub.tool_table()
        } else {
            let (answer, updates) = self.hub.subscribe_tool_table(self.connection);
            self.tool_table_updates = Some(updates);
            answer
        };
        send(socket, answer)
    }

    /// Sends the changes of the table other connections made, the last one only.
    pub(super) fn flush_tool_table(&mut self, socket: &mut Socket) -> bool {
        let Some(updates) = &self.tool_table_updates else {
            return true;
        };
        let mut last = None;
        while let Ok(message) = updates.try_recv() {
            last = Some(message);
        }
        last.is_none_or(|message| send(socket, message))
    }
}
