//! The edits of the Tools tab: one field, an added row, a deleted row, each one `SetToolTable` of
//! the whole table on the table's `base` (criteria 22, 26, 35, 38).

use curvyo_connector_core::tool_table::{self, MAX_ROWS};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{Outgoing, Write, WriteState};
use crate::session::Session;

/// An edit as the tab sends it.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub(super) enum Command {
    /// A field of the row with `number`, from the typed text; an empty text clears an optional field.
    Set {
        number: u32,
        field: String,
        text: String,
    },
    /// A row at the end, from a library tool (`tool_id`) or blank.
    Add { tool_id: Option<String> },
    /// The row with `number`.
    Delete { number: u32 },
}

/// The fields that may be empty, and the only others a row has.
const OPTIONAL: [&str; 5] = [
    "length_mm",
    "feed_mm_min",
    "plunge_mm_min",
    "spindle_rpm",
    "step_down_mm",
];

/// The typed text as the JSON number of a field: a whole number as one, else a decimal.
fn number_of(text: &str) -> Result<Value, String> {
    let text = text.trim();
    if let Ok(n) = text.parse::<u64>() {
        return Ok(json!(n));
    }
    text.parse::<f64>()
        .ok()
        .and_then(serde_json::Number::from_f64)
        .map(Value::Number)
        .ok_or_else(|| format!("{text} is not a number"))
}

fn rows_of(table: &mut Value) -> Option<&mut Vec<Value>> {
    table.get_mut("tools")?.as_array_mut()
}

fn position(table: &Value, number: u32) -> Option<usize> {
    table
        .get("tools")?
        .as_array()?
        .iter()
        .position(|r| r.get("number").and_then(Value::as_u64) == Some(u64::from(number)))
}

impl Session {
    /// An edit of the tool table of machine `id` (`{"op":"set","number","field","text"}`,
    /// `{"op":"add","toolId"}`, `{"op":"delete","number"}`): one `SetToolTable` waits in
    /// [`Session::machine_tool_table_outgoing_json`], with no History step. An edit that leaves
    /// the table as it is sends nothing.
    ///
    /// # Errors
    /// The words when the edit is not made: no connection, a member, an older connector, a table
    /// of a newer format, or the refusal of the new table led by its path. An edit made while
    /// the last write waits for its answer or push is not refused: it waits and goes out on the
    /// new base once the push has arrived, in the order it was made (ux-notes 11.12).
    pub fn machine_tool_table_edit(&mut self, id: &str, command: &str) -> Result<(), String> {
        let command: Command = serde_json::from_str(command).map_err(|e| e.to_string())?;
        if self.tool_table_in_flight(id) && self.tool_tables.links.contains_key(id) {
            self.tool_table_check_editable(id)?;
            // An add that the held table already refuses (a library tool twice, 99 rows) says so
            // at once; what depends on an edit still waiting is judged when its turn comes.
            if let Command::Add { tool_id } = &command {
                let held = self.tool_tables.links.get(id).and_then(|l| l.raw.clone());
                let held = held.unwrap_or_else(|| json!({ "format": 1, "tools": [] }));
                self.add_row(&held, tool_id.as_deref())?;
            }
            self.tool_tables
                .queued
                .entry(id.to_owned())
                .or_default()
                .push(command);
            return Ok(());
        }
        self.tool_table_apply(id, command)
    }

    /// Why machine `id`'s table is not editable now, if it is not.
    fn tool_table_check_editable(&self, id: &str) -> Result<(), String> {
        let link = self
            .tool_tables
            .links
            .get(id)
            .ok_or_else(|| "Not connected".to_owned())?;
        if link.unsupported {
            return Err("This machine needs a newer connector".to_owned());
        }
        if !link.owner {
            return Err("Only an owner changes the tool table.".to_owned());
        }
        if link.raw.as_ref().is_some_and(super::numbers::is_newer) {
            return Err("Needs a newer Curvyo to edit".to_owned());
        }
        Ok(())
    }

    /// Sends the edits that waited behind a write, now that its push has arrived: the first one
    /// goes out on the new base, the rest after its push. An edit the new table refuses ends the
    /// queue and shows as the write's refusal.
    pub(super) fn tool_table_run_queue(&mut self, id: &str, now_ms: i64) {
        if self.tool_table_in_flight(id) {
            return;
        }
        let Some(queue) = self.tool_tables.queued.get_mut(id) else {
            return;
        };
        if queue.is_empty() {
            self.tool_tables.queued.remove(id);
            return;
        }
        let command = queue.remove(0);
        if let Err(why) = self.tool_table_apply(id, command) {
            self.tool_tables.queued.remove(id);
            self.tool_tables.writes.insert(
                id.to_owned(),
                Write {
                    op: "set",
                    key: String::new(),
                    state: WriteState::Invalid(why),
                    at_ms: now_ms,
                },
            );
        }
    }

    fn tool_table_apply(&mut self, id: &str, command: Command) -> Result<(), String> {
        let link = self
            .tool_tables
            .links
            .get(id)
            .ok_or_else(|| "Not connected".to_owned())?;
        if link.unsupported {
            return Err("This machine needs a newer connector".to_owned());
        }
        if !link.owner {
            return Err("Only an owner changes the tool table.".to_owned());
        }
        let held = link.raw.clone();
        if held.as_ref().is_some_and(super::numbers::is_newer) {
            return Err("Needs a newer Curvyo to edit".to_owned());
        }
        let before = held.unwrap_or_else(|| json!({ "format": 1, "tools": [] }));
        let (after, op, key) = match command {
            Command::Set {
                number,
                field,
                text,
            } => {
                let after = set_field(&before, number, &field, &text)?;
                (after, "set", format!("{number}.{field}"))
            }
            Command::Add { tool_id } => {
                let (after, number) = self.add_row(&before, tool_id.as_deref())?;
                (after, "add", format!("{number}"))
            }
            Command::Delete { number } => {
                (delete_row(&before, number)?, "delete", number.to_string())
            }
        };
        if after == before {
            return Ok(());
        }
        tool_table::read(&after).map_err(|refusal| refusal.0)?;
        let base = self.tool_tables.links.get(id).and_then(|l| l.base.clone());
        self.tool_tables.outgoing = Some(Outgoing {
            id: id.to_owned(),
            table: after,
            base,
        });
        self.config_pocket_failure_forget(id);
        self.tool_tables.writes.insert(
            id.to_owned(),
            Write {
                op,
                key,
                state: WriteState::Writing,
                at_ms: 0,
            },
        );
        Ok(())
    }

    /// The table with a new row at its end: the lowest number from 1 that no row uses
    /// (criterion 22), and for a library tool its name and Default row as a copy, the link in
    /// `tool_id` (criterion 26); blank, "Tool <n>".
    fn add_row(&self, table: &Value, tool_id: Option<&str>) -> Result<(Value, u32), String> {
        let rows = table
            .get("tools")
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice);
        if rows.len() >= MAX_ROWS {
            return Err("99 tools at most".to_owned());
        }
        let used = |n: u32| position(table, n).is_some();
        let number = (1..=99_u32).find(|n| !used(*n)).ok_or("99 tools at most")?;
        let mut row = Map::new();
        row.insert("number".to_owned(), json!(number));
        if let Some(tool_id) = tool_id {
            if let Some(at) = rows
                .iter()
                .find(|r| r.get("tool_id").and_then(Value::as_str) == Some(tool_id))
            {
                let held = at.get("number").and_then(Value::as_u64).unwrap_or_default();
                return Err(format!("In the table as T{held}"));
            }
            let tool = self
                .library_tool(tool_id)
                .ok_or_else(|| "Not in your library".to_owned())?;
            row.insert("name".to_owned(), json!(tool.name()));
            row.insert("tool_id".to_owned(), json!(tool.id));
            row.insert("feed_mm_min".to_owned(), json!(tool.feed.get()));
            row.insert("plunge_mm_min".to_owned(), json!(tool.plunge.get()));
            row.insert("spindle_rpm".to_owned(), json!(tool.rpm.get()));
            row.insert("step_down_mm".to_owned(), json!(tool.step_down.get()));
        } else {
            row.insert("name".to_owned(), json!(format!("Tool {number}")));
        }
        let mut after = table.clone();
        let format = after.get("format").cloned().unwrap_or_else(|| json!(1));
        after["format"] = format;
        if after.get("tools").is_none() {
            after["tools"] = json!([]);
        }
        rows_of(&mut after)
            .ok_or("The table has no tools")?
            .push(Value::Object(row));
        Ok((after, number))
    }

    /// The library tool `id` the tab may place: a built-in or one of the maker's own.
    pub(super) fn library_tool(&self, id: &str) -> Option<curvyo_cnc_core::Tool> {
        curvyo_cnc_core::builtin_tool(id).or_else(|| {
            self.manufacturing
                .cnc
                .tools
                .find(id)
                .map(|t| t.tool.clone())
        })
    }
}

/// The table with `field` of the row `number` set from `text`.
fn set_field(table: &Value, number: u32, field: &str, text: &str) -> Result<Value, String> {
    let at = position(table, number).ok_or_else(|| format!("T{number} is not in the table"))?;
    let mut after = table.clone();
    let row = rows_of(&mut after)
        .and_then(|rows| rows.get_mut(at))
        .and_then(Value::as_object_mut)
        .ok_or("The table has no tools")?;
    match field {
        "name" => {
            row.insert("name".to_owned(), json!(text));
        }
        "number" => {
            row.insert("number".to_owned(), number_of(text)?);
        }
        f if OPTIONAL.contains(&f) => {
            if text.trim().is_empty() {
                row.remove(f);
            } else {
                row.insert(f.to_owned(), number_of(text)?);
            }
        }
        _ => return Err(format!("{field} is not a field of a tool")),
    }
    Ok(after)
}

/// The table without the row `number`.
fn delete_row(table: &Value, number: u32) -> Result<Value, String> {
    let at = position(table, number).ok_or_else(|| format!("T{number} is not in the table"))?;
    let mut after = table.clone();
    rows_of(&mut after)
        .ok_or("The table has no tools")?
        .remove(at);
    Ok(after)
}
