//! The maker's CNC tool library inside a session (`specs/0161-cnc-output` criteria 61 to 63, 65,
//! 67, `adrs.md` CN22, CN23): the records of `tools/`, the damaged and newer ones listed, and the
//! host writes queued for the frontend.

use curvyo_cnc_core::{LibraryTool, ToolError, read_tool_record, write_tool_record};
use curvyo_laser_core::LibraryWrite;
use curvyo_library_core::{record_file_name, record_id};
use serde_json::{Value, json};

use super::super::Session;

/// A tool record that did not read: listed once as "Damaged tool", never offered in a pick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::session) struct SkippedTool {
    /// The record id.
    pub(in crate::session) id: String,
    /// The reason line: the damage, or "Needs a newer Curvyo".
    pub(in crate::session) reason: String,
}

/// The maker's tools as read, the ones skipped and the host writes not yet taken.
#[derive(Debug, Default)]
pub(in crate::session) struct ToolLibrary {
    /// The tools that read, in file order.
    pub(in crate::session) own: Vec<LibraryTool>,
    /// The damaged and newer records.
    pub(in crate::session) skipped: Vec<SkippedTool>,
    /// The host writes in order.
    pub(in crate::session) outbox: Vec<LibraryWrite>,
}

impl ToolLibrary {
    /// Reads every tool of the host's `(file name, text)` pairs of `tools/`; a conflict copy
    /// (`<uuid>.conflict.json`) is not a record and is skipped silently.
    pub(in crate::session) fn load(files: &[(String, String)]) -> Self {
        let mut records: Vec<&(String, String)> = files
            .iter()
            .filter(|(name, _)| record_id(name).is_some())
            .collect();
        records.sort_by(|a, b| a.0.cmp(&b.0));
        let mut library = Self::default();
        for (name, text) in records {
            match read_tool_record(name, text) {
                Ok(tool) => library.own.push(tool),
                Err(error) => library.skipped.push(SkippedTool {
                    id: record_id(name).unwrap_or_default().to_owned(),
                    reason: match error {
                        ToolError::Newer => "Needs a newer Curvyo".to_owned(),
                        ToolError::Damaged(reason) => reason,
                    },
                }),
            }
        }
        library
    }

    /// The tool `id`.
    pub(in crate::session) fn find(&self, id: &str) -> Option<&LibraryTool> {
        self.own.iter().find(|t| t.tool.id == id)
    }

    /// The tools by name without case, then id: the own tools' order (criterion 61).
    pub(in crate::session) fn sorted(&self) -> Vec<&LibraryTool> {
        let mut own: Vec<&LibraryTool> = self.own.iter().collect();
        own.sort_by_cached_key(|t| (t.tool.name().to_lowercase(), t.tool.id.clone()));
        own
    }

    /// Adds or replaces the tool of its id and queues its record; a skipped record of that id
    /// goes.
    pub(in crate::session) fn put(&mut self, tool: LibraryTool) {
        let id = tool.tool.id.clone();
        let text = write_tool_record(&tool);
        self.skipped.retain(|s| s.id != id);
        match self.own.iter_mut().find(|t| t.tool.id == id) {
            Some(slot) => *slot = tool,
            None => self.own.push(tool),
        }
        self.outbox.push(LibraryWrite::Write { id, text });
    }

    /// Takes the tool `id` out (a skipped record too) and queues the removal; whether it was
    /// there.
    pub(in crate::session) fn remove(&mut self, id: &str) -> bool {
        let before = self.own.len() + self.skipped.len();
        self.own.retain(|t| t.tool.id != id);
        self.skipped.retain(|s| s.id != id);
        let gone = before != self.own.len() + self.skipped.len();
        if gone {
            self.outbox.push(LibraryWrite::Remove { id: id.to_owned() });
        }
        gone
    }

    /// The record text of the tool `id`.
    pub(in crate::session) fn text(&self, id: &str) -> Option<String> {
        self.find(id).map(write_tool_record)
    }

    /// The ids and texts of every tool.
    pub(in crate::session) fn texts(&self) -> Vec<(String, String)> {
        self.own
            .iter()
            .map(|t| (t.tool.id.clone(), write_tool_record(t)))
            .collect()
    }

    /// Writes the record text `text` back as the tool `id` with a `modified` at least `now` and
    /// above its own (undo, redo, a sync arrival); `false` for a damaged text.
    pub(in crate::session) fn restore(&mut self, id: &str, text: &str, now: i64) -> bool {
        let Ok(mut tool) = read_tool_record(&record_file_name(id), text) else {
            return false;
        };
        let old = self.find(id).map_or(0, |t| t.modified);
        tool.modified = tool.modified.max(now).max(old.saturating_add(1));
        self.put(tool);
        true
    }
}

impl Session {
    /// The host's list of `tools/` (`[{name, text}]`) read into the library; an unreadable list
    /// means none.
    pub fn load_cnc_tools_json(&mut self, json: &str) {
        #[derive(serde::Deserialize)]
        struct Listed {
            name: String,
            text: String,
        }
        let files: Vec<(String, String)> = serde_json::from_str::<Vec<Listed>>(json)
            .unwrap_or_default()
            .into_iter()
            .map(|listed| (listed.name, listed.text))
            .collect();
        let outbox = std::mem::take(&mut self.manufacturing.cnc.tools.outbox);
        self.manufacturing.cnc.tools = ToolLibrary::load(&files);
        self.manufacturing.cnc.tools.outbox = outbox;
    }

    /// The host writes made since the last call, in order, as JSON `[{"op": "write", "id",
    /// "text"} | {"op": "remove", "id"}]`, tapped for the device group's list (criterion 67).
    pub fn take_cnc_tool_writes_json(&mut self) -> String {
        let writes = std::mem::take(&mut self.manufacturing.cnc.tools.outbox);
        let kind = curvyo_document_core::LibraryKind::Tool;
        let out: Vec<Value> = writes
            .iter()
            .map(|write| match write {
                LibraryWrite::Write { id, text } => {
                    if !id.ends_with(curvyo_laser_core::CONFLICT_SUFFIX) {
                        self.library.tap_write(kind, id, text);
                    }
                    json!({"op": "write", "id": id, "text": text})
                }
                LibraryWrite::Remove { id } => {
                    self.library.tap_remove(kind, id);
                    json!({"op": "remove", "id": id})
                }
            })
            .collect();
        Value::Array(out).to_string()
    }
}
