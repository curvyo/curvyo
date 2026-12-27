//! The Tools tab of the Machine pane as JSON (`specs/cac8` `ux-notes.md` 11.2 to 11.7): the state
//! of the tab, the rows with their pockets and doubtful marks, the add list and the last write.

use curvyo_cnc_core::{CncValues, Tool};
use curvyo_connector_core::tool_table::{self, MAX_ROWS, TableTool, ToolTable};
use serde_json::{Value, json};

use super::numbers::Source;
use super::{Write, WriteState};
use crate::session::Session;

/// `18000` as "18,000".
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A rate as the notes say it: whole mm/min grouped, else as it is.
fn rate(mm_min: f64) -> String {
    if (mm_min.fract()).abs() < f64::EPSILON && mm_min >= 0.0 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = mm_min as u64;
        grouped(whole)
    } else {
        mm_min.to_string()
    }
}

/// What a value beyond the machine's record says (`ux-notes.md` 11.4, a mark and no refusal).
fn doubts(row: &TableTool, values: &CncValues) -> Value {
    let mut flags = serde_json::Map::new();
    let xy = values.max_rate[0].get().min(values.max_rate[1].get());
    if let Some(feed) = row.feed_mm_min
        && feed.get() > xy
    {
        flags.insert(
            "feed_mm_min".to_owned(),
            json!(format!("Above the machine's max rate {} mm/min", rate(xy))),
        );
    }
    let z = values.max_rate[2].get();
    if let Some(plunge) = row.plunge_mm_min
        && plunge.get() > z
    {
        flags.insert(
            "plunge_mm_min".to_owned(),
            json!(format!("Above the machine's Z max rate {} mm/min", rate(z))),
        );
    }
    if let Some(rpm) = row.spindle_rpm {
        let (min, max) = (values.spindle_min.get(), values.spindle_max.get());
        if rpm.get() > max {
            flags.insert(
                "spindle_rpm".to_owned(),
                json!(format!(
                    "Above the spindle's {} rpm",
                    grouped(u64::from(max))
                )),
            );
        } else if rpm.get() < min {
            flags.insert(
                "spindle_rpm".to_owned(),
                json!(format!(
                    "Below the spindle's {} rpm",
                    grouped(u64::from(min))
                )),
            );
        }
    }
    Value::Object(flags)
}

/// The words of the last write (`ux-notes.md` 11.8): `line` for the tab's failure line, `target`
/// when the connector's path names a row and field on screen.
fn write_json(write: &Write, table: Option<&ToolTable>) -> Value {
    let verb = if write.op == "delete" {
        "Not deleted"
    } else {
        "Not saved"
    };
    let (state, text, line) = match &write.state {
        WriteState::Writing => ("writing", None, None),
        WriteState::Invalid(text) => (
            "invalid",
            Some(text.clone()),
            Some(format!("{verb}: {text}")),
        ),
        WriteState::Changed => (
            "changed",
            None,
            (write.op != "set").then(|| "Changed by another owner. Nothing was stored.".to_owned()),
        ),
        WriteState::Lost => ("lost", None, Some(format!("{verb}: Connection lost"))),
    };
    let target = text.as_deref().and_then(|t| target_of(t, table));
    json!({
        "op": write.op,
        "key": write.key,
        "state": state,
        "text": text,
        // A refusal that names a field on screen shows there, under it, and not in the line.
        "line": if target.is_some() { None } else { line },
        "target": target,
        "atMs": write.at_ms,
    })
}

/// The row and field a refusal's leading `tools[1].number:` names.
fn target_of(text: &str, table: Option<&ToolTable>) -> Option<Value> {
    let rest = text.strip_prefix("tools[")?;
    let (index, rest) = rest.split_once("].")?;
    let (field, _) = rest.split_once(':')?;
    let row = table?.tools.get(index.parse::<usize>().ok()?)?;
    Some(json!({ "number": row.number.get(), "field": field }))
}

impl Session {
    /// The Tools tab of machine `id` as JSON (`ux-notes.md` 11.2); `null` where the tab is absent:
    /// not a CNC machine of the maker's, or one without a connector address. The browser build
    /// never reaches it. `connected` words are the connector's, kept apart from `state`.
    pub fn machine_tool_table_view_json(&self, id: &str) -> String {
        self.tool_table_view(id).unwrap_or(Value::Null).to_string()
    }

    fn tool_table_view(&self, id: &str) -> Option<Value> {
        let record = self.manufacturing.cnc.find(id)?;
        let link = self.tool_tables.links.get(id);
        let address = record.values.connection.connector_address.trim().to_owned();
        if address.is_empty() && link.is_none() {
            return None;
        }
        let source = self.tool_table_source(id);
        let connected = link.filter(|l| !l.unsupported);
        let editable_link = connected.filter(|l| l.owner && source != Source::Newer);
        let (state, note): (&str, Option<String>) = match (link, &source) {
            (Some(l), _) if l.unsupported => ("older", None),
            (Some(_), Source::Newer) => ("newer", Some("Needs a newer Curvyo to edit".to_owned())),
            (Some(l), _) if !l.owner => (
                "member",
                Some("Only an owner changes the tool table.".to_owned()),
            ),
            (Some(_), _) => ("owner", None),
            (None, _) => (
                "offline",
                Some(format!("Edit while connected to {address}")),
            ),
        };
        let connector = link.map_or(address, |l| l.connector.clone());
        let table = match &source {
            Source::Rows(table) => Some(table.as_ref()),
            _ => None,
        };
        let pockets = self.config_pockets(id);
        let rows: Vec<Value> = table
            .map(|t| {
                t.tools
                    .iter()
                    .map(|row| self.tool_row_json(row, t, pockets.as_deref(), &record.values))
                    .collect()
            })
            .unwrap_or_default();
        let count = rows.len();
        let add = if editable_link.is_some() {
            let greyed = (count >= MAX_ROWS).then_some("99 tools at most");
            Some(json!({ "greyed": greyed, "library": self.add_list(table) }))
        } else if state == "older" {
            Some(json!({ "greyed": "This machine needs a newer connector", "library": [] }))
        } else {
            None
        };
        Some(json!({
            "state": state,
            "line": note,
            "connector": connector,
            "editable": editable_link.is_some(),
            "count": count,
            "hasChanger": pockets.is_some(),
            "rows": rows,
            "add": add,
            "write": self.tool_tables.writes.get(id).map(|w| write_json(w, table)),
        }))
    }

    fn tool_row_json(
        &self,
        row: &TableTool,
        table: &ToolTable,
        pockets: Option<&[u32]>,
        values: &CncValues,
    ) -> Value {
        let number = row.number.get();
        let held = pockets.and_then(|p| p.iter().position(|t| *t == number));
        let library = row.tool_id.as_deref().map(|id| self.library_tool(id));
        let name_of = |n: u32| {
            table
                .tools
                .iter()
                .find(|r| r.number.get() == n)
                .map(|r| format!("T{n} {}", r.name))
        };
        let pocket_list: Vec<Value> = pockets
            .unwrap_or_default()
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let label = format!("Pocket {}", i + 1);
                if *t == number {
                    json!({ "index": i, "label": label, "state": "holds", "line": null })
                } else if let Some(other) = name_of(*t) {
                    json!({ "index": i, "label": label, "state": "taken", "line": other })
                } else {
                    json!({ "index": i, "label": label, "state": "free", "line": format!("Holds T{t}") })
                }
            })
            .collect();
        json!({
            "number": number,
            "name": row.name,
            "toolId": row.tool_id,
            // `library` the link stands, `missing` the library no longer has the tool.
            "link": library.as_ref().map(|t| if t.is_some() { "library" } else { "missing" }),
            "libraryName": library.flatten().map(|t| t.name()),
            "pocket": held,
            "pocketLabel": pockets.map(|_| held.map_or_else(|| "No pocket".to_owned(), |i| format!("Pocket {}", i + 1))),
            "pockets": pocket_list,
            "length": row.length_mm.map(tool_table::ToolLength::get),
            "feed": row.feed_mm_min.map(curvyo_cnc_core::FeedMmMin::get),
            "plunge": row.plunge_mm_min.map(curvyo_cnc_core::FeedMmMin::get),
            "spindle": row.spindle_rpm.map(tool_table::TableRpm::get),
            "stepDown": row.step_down_mm.map(tool_table::StepDownMm::get),
            "doubts": doubts(row, values),
        })
    }

    /// The library tools "+ Tool" offers: the built-ins, then the maker's own, each with the
    /// number it already has in the table (criterion 26: at most once).
    fn add_list(&self, table: Option<&ToolTable>) -> Vec<Value> {
        let mut tools: Vec<Tool> = curvyo_cnc_core::builtin_tools();
        tools.extend(
            self.manufacturing
                .cnc
                .tools
                .sorted()
                .into_iter()
                .map(|t| t.tool.clone()),
        );
        tools
            .iter()
            .map(|tool| {
                let at = table.and_then(|t| {
                    t.tools
                        .iter()
                        .find(|r| r.tool_id.as_deref() == Some(tool.id.as_str()))
                        .map(|r| r.number.get())
                });
                json!({
                    "id": tool.id,
                    "name": tool.name(),
                    "line": crate::session::cnc::tool_line(tool),
                    "kind": tool.kind.key(),
                    "inTable": at,
                })
            })
            .collect()
    }
}
