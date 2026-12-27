//! The hub's tool table (`specs/cac8` slice 4 criteria 22, 23, 28 and 36, ADR nht4): the stored file in
//! memory, the connections that follow it, a `SetToolTable` stored under one lock so that two owners never
//! overwrite each other unseen.

use std::sync::mpsc::{Receiver, Sender, channel};

use curvyo_connector_core::tool_table::{self, HeldTable};
use curvyo_connector_core::{ErrorCode, LogLevel, Message, Peer};
use serde_json::Value;

use super::Hub;
use crate::admin_log::AdminEvent;
use crate::record_store::{self, TOOL_TABLE};

/// The stored table and the connections that follow it.
pub(super) struct TableState {
    held: Option<HeldTable>,
    /// The connections that asked with `GetToolTable`, by connection number.
    subscribers: Vec<(u64, Sender<Message>)>,
}

/// Reads the stored file at the start; the state, and why a file was dropped.
pub(super) fn start(state_dir: &std::path::Path) -> (TableState, Option<String>) {
    let loaded = record_store::load(state_dir, TOOL_TABLE, tool_table::load);
    let state = TableState {
        held: loaded.held,
        subscribers: Vec::new(),
    };
    (state, loaded.dropped)
}

impl TableState {
    /// The answer and push form: both fields `null` while there is no file.
    fn message(&self) -> Message {
        Message::ToolTable {
            table: self.held.as_ref().map(|h| h.value.clone()),
            base: self.held.as_ref().map(|h| h.base.clone()),
        }
    }
}

fn error(code: ErrorCode, message: impl Into<String>) -> Message {
    Message::Error {
        code,
        message: message.into(),
    }
}

impl Hub {
    /// The answer to `GetToolTable`, and the receiver of every change after it that another connection makes.
    pub fn subscribe_tool_table(&self, connection: u64) -> (Message, Receiver<Message>) {
        let mut inner = self.lock();
        let (sender, receiver) = channel();
        inner.tool_table.subscribers.push((connection, sender));
        (inner.tool_table.message(), receiver)
    }

    /// The table as stored now.
    #[must_use]
    pub fn tool_table(&self) -> Message {
        self.lock().tool_table.message()
    }

    /// An owner's `SetToolTable` (the access table judged the role already): the messages to send back in
    /// order. The table is read (format, fields, ranges), compared with the stored file's `base`, then
    /// written before the answer; the other connections that follow the table get the same `ToolTable`,
    /// the caller gets it as the answer only.
    pub fn set_tool_table(
        &self,
        table: &Value,
        base: Option<&str>,
        peer: &Peer,
        connection: u64,
    ) -> Vec<Message> {
        let mut inner = self.lock();
        let invalid = |text: String| vec![error(ErrorCode::InvalidConfig, text)];
        let typed = match tool_table::read(table) {
            Ok(typed) => typed,
            Err(r) => return invalid(r.0),
        };
        if let Some(found) = inner.tool_table.held.as_ref().and_then(|h| h.newer) {
            // The file stays as it is: a downgraded connector never rewrites what it cannot read.
            return invalid(tool_table::stored_newer(found).0);
        }
        let stored = inner.tool_table.held.as_ref().map(|h| h.base.as_str());
        if stored != base {
            return vec![
                error(ErrorCode::ConfigChanged, "Changed by another owner"),
                inner.tool_table.message(),
            ];
        }
        let (text, held) = match tool_table::file_text(&typed) {
            Ok(done) => done,
            Err(r) => return invalid(r.0),
        };
        if let Err(e) = record_store::write(&self.settings.state_dir, TOOL_TABLE, &text) {
            let _ = inner
                .notices
                .send_at(LogLevel::Error, format!("Cannot store the tool table: {e}"));
            return vec![error(
                ErrorCode::WrongState,
                "The tool table was not stored.",
            )];
        }
        let before = inner
            .tool_table
            .held
            .as_ref()
            .and_then(|h| tool_table::read(&h.value).ok());
        self.append_admin(
            &inner,
            &peer.name,
            &AdminEvent::ToolTableSet {
                base: held.base.clone(),
                changes: tool_table::changes(before.as_ref(), &typed),
            },
        );
        inner.tool_table.held = Some(held);
        let answer = inner.tool_table.message();
        inner
            .tool_table
            .subscribers
            .retain(|(from, sender)| *from == connection || sender.send(answer.clone()).is_ok());
        vec![answer]
    }

    /// What a start found: a dropped `tool-table.json` is named in `admin.log`.
    pub(super) fn log_tool_table_restore(&self, dropped: Option<&str>) {
        let Ok(inner) = self.inner.lock() else { return };
        if let Some(detail) = dropped {
            let event = AdminEvent::ToolTableDropped {
                detail: detail.to_owned(),
            };
            self.append_admin(&inner, "", &event);
        }
    }
}
