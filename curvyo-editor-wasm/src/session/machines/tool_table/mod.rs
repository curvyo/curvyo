//! Keeps in memory the connected machines' tool tables as the connectors hold them, with the
//! offline copy in the CNC record (`specs/cac8` slice 4, criteria 21 to 24, MS21, MS22).
//! A table write is no History step: the connector's table is not the project's.

mod edit;
mod numbers;
#[cfg(test)]
mod tests;
mod view;
#[cfg(test)]
mod view_tests;

use std::collections::HashMap;

use curvyo_library_core::LibraryWrite;
use serde_json::Value;

use crate::session::Session;
pub(in crate::session) use numbers::Numbering;
pub(in crate::session::machines) use numbers::Source;

/// The connector's answer of one machine, as the last `ToolTable` said it.
#[derive(Debug, Clone)]
pub(super) struct Link {
    /// The table the connector holds, `None` when it holds none.
    pub(super) raw: Option<Value>,
    /// The SHA-256 of that file.
    pub(super) base: Option<String>,
    /// The connector predates the table (`UnknownType`, criterion 21).
    pub(super) unsupported: bool,
    /// This app is an owner of the connector.
    pub(super) owner: bool,
    /// The connector's name, for "Edit while connected to workshop-pi".
    pub(super) connector: String,
    /// The `base` a stored answer named, while its push has not arrived yet.
    awaiting: Option<String>,
}

/// A write on its way to the connector, once.
#[derive(Debug, Clone, PartialEq)]
struct Outgoing {
    id: String,
    table: Value,
    base: Option<String>,
}

/// Where the last write of a machine stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum WriteState {
    Writing,
    Invalid(String),
    Changed,
    Lost,
}

/// The last write of a machine: what it did and where it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Write {
    /// `set`, `add` or `delete`.
    pub(super) op: &'static str,
    /// The row and field it touched, `7.feed_mm_min`, for the field that waits for the answer.
    pub(super) key: String,
    pub(super) state: WriteState,
    /// When the answer put the write in its state; 0 while it is on its way.
    pub(super) at_ms: i64,
}

/// The tables the connected connectors hold, by machine record id.
#[derive(Debug, Default)]
pub(in crate::session) struct TableLinks {
    pub(super) links: HashMap<String, Link>,
    outgoing: Option<Outgoing>,
    pub(super) writes: HashMap<String, Write>,
    /// Edits made while a write waited, per machine, in the order made.
    queued: HashMap<String, Vec<edit::Command>>,
    /// The connector name a machine was last connected to, shown while it is offline (11.2).
    names: HashMap<String, String>,
}

impl Session {
    /// The connector's answer for machine `id` (a `ToolTable` message as JSON, or the word
    /// `unsupported`), taken as this connection's current word: the table is shown at once and the
    /// record's copy takes it when it differs (criterion 24). A connector that holds none clears
    /// the copy **(Proposal)**: a connected table is the truth, and no later job reads a stale one.
    /// Whether the copy changed.
    pub fn connector_tool_table_take(
        &mut self,
        id: &str,
        answer: &str,
        owner: bool,
        connector: &str,
        now_ms: i64,
    ) -> bool {
        if self.manufacturing.cnc.find(id).is_none() {
            return false;
        }
        let (raw, base, unsupported) = if answer == "unsupported" {
            (None, None, true)
        } else {
            let Ok(message) = serde_json::from_str::<Value>(answer) else {
                return false;
            };
            (
                message.get("table").filter(|t| t.is_object()).cloned(),
                message
                    .get("base")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                false,
            )
        };
        let link = self
            .tool_tables
            .links
            .entry(id.to_owned())
            .or_insert_with(|| Link {
                raw: None,
                base: None,
                unsupported: false,
                owner,
                connector: connector.to_owned(),
                awaiting: None,
            });
        link.raw.clone_from(&raw);
        link.base = base;
        if link.awaiting == link.base {
            link.awaiting = None;
        }
        link.unsupported = unsupported;
        link.owner = owner;
        connector.clone_into(&mut link.connector);
        // An older connector keeps the copy as stored (criterion 24).
        let changed = !unsupported && self.tool_table_set_copy(id, raw, now_ms);
        self.tool_table_run_queue(id, now_ms);
        changed
    }

    /// The connection of machine `id` ended or never was: the copy shows read-only, and a write
    /// that was on its way fails with the connection (criterion 24).
    pub fn connector_tool_table_lost(&mut self, id: &str, now_ms: i64) {
        if let Some(link) = self.tool_tables.links.remove(id) {
            self.tool_tables.names.insert(id.to_owned(), link.connector);
        }
        self.tool_tables.queued.remove(id);
        if let Some(write) = self.tool_tables.writes.get_mut(id)
            && write.state == WriteState::Writing
        {
            write.state = WriteState::Lost;
            write.at_ms = now_ms;
        }
        if self
            .tool_tables
            .outgoing
            .as_ref()
            .is_some_and(|o| o.id == id)
        {
            self.tool_tables.outgoing = None;
        }
    }

    /// The record of machine `id` keeps `raw` as its copy, written only when the content changed
    /// and never to a page (MS22). Whether it changed.
    fn tool_table_set_copy(&mut self, id: &str, raw: Option<Value>, now_ms: i64) -> bool {
        let Some(mut profile) = self.manufacturing.cnc.find(id).cloned() else {
            return false;
        };
        if profile.tool_table == raw {
            return false;
        }
        profile.tool_table = raw;
        profile.modified = now_ms;
        let text = crate::session::cnc::write_record(&profile);
        self.manufacturing.cnc.put(profile);
        self.manufacturing.machine.queue(LibraryWrite::Write {
            id: id.to_owned(),
            text,
        });
        true
    }

    /// Whether a write of machine `id`'s table waits for the connector's answer, or its push.
    pub(super) fn tool_table_in_flight(&self, id: &str) -> bool {
        self.tool_tables
            .writes
            .get(id)
            .is_some_and(|w| w.state == WriteState::Writing)
            || self
                .tool_tables
                .links
                .get(id)
                .is_some_and(|l| l.awaiting.is_some())
    }

    /// The Tools tab of machine `id` is closed: the failure it told (a table write that did not
    /// end well, a pocket pick that did not) is forgotten, so it does not come back with the tab
    /// (`ux-notes.md` 11.8). A write on its way stays.
    pub fn machine_tool_failure_forget(&mut self, id: &str) {
        if self
            .tool_tables
            .writes
            .get(id)
            .is_some_and(|w| w.state != WriteState::Writing)
        {
            self.tool_tables.writes.remove(id);
        }
        self.config_pocket_failure_forget(id);
    }

    /// The write that waits to go to the connector, once, as JSON `{"profileId", "table",
    /// "base"}`; empty when none waits.
    pub fn machine_tool_table_outgoing_json(&mut self) -> String {
        self.tool_tables
            .outgoing
            .take()
            .map_or_else(String::new, |o| {
                serde_json::json!({ "profileId": o.id, "table": o.table, "base": o.base })
                    .to_string()
            })
    }

    /// The connector's answer to a write of machine `id` (the host's answer as JSON, in the
    /// words of the config's: `stored` with the `ToolTable` message, `invalid` with its words,
    /// `changed`, `ownerRequired`, `unsupported`, anything else a connection that failed). It sets
    /// the write's state only: the table and its `base` come from the watcher's push, which is
    /// ordered, so a late answer never puts an older table back.
    pub fn machine_tool_table_answer(&mut self, id: &str, answer: &str, now_ms: i64) {
        let Ok(answer) = serde_json::from_str::<Value>(answer) else {
            return;
        };
        let Some(held) = self
            .tool_tables
            .writes
            .get(id)
            .filter(|w| w.state == WriteState::Writing)
            .cloned()
        else {
            return;
        };
        let state = match answer.get("kind").and_then(Value::as_str) {
            Some("stored") => None,
            Some("invalid") => Some(WriteState::Invalid(
                answer
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            )),
            Some("changed") => Some(WriteState::Changed),
            Some("ownerRequired") => {
                // The connector says this app is no owner: the tab turns to the member row
                // (`ux-notes.md` 11.8).
                if let Some(link) = self.tool_tables.links.get_mut(id) {
                    link.owner = false;
                }
                Some(WriteState::Invalid("Owner required".to_owned()))
            }
            Some("unsupported") => Some(WriteState::Invalid(
                "This machine needs a newer connector".to_owned(),
            )),
            _ => Some(WriteState::Lost),
        };
        if let Some(state) = state {
            self.tool_tables.queued.remove(id);
            self.tool_tables.writes.insert(
                id.to_owned(),
                Write {
                    state,
                    at_ms: now_ms,
                    ..held
                },
            );
            return;
        }
        self.tool_tables.writes.remove(id);
        let stored = answer
            .get("config")
            .and_then(|m| m.get("base"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        if let Some(link) = self.tool_tables.links.get_mut(id) {
            link.awaiting = stored.filter(|b| link.base.as_deref() != Some(b));
        }
    }
}
