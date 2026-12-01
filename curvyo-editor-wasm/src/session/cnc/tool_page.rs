//! A CNC page's tools as its operations run them (`specs/0161-cnc-output` criteria 64 to 66, 69,
//! `adrs.md` CN24): the built-ins, the library's tools (live) and the page's stored copies, each
//! with the row of the page's Material, and the copies kept in step with the library.

use curvyo_cnc_core::{
    DEFAULT_TOOL_ID, MATERIAL_FIELD, PROCESS_ID, TOOLS_FIELD, Tool, builtin_tool, builtin_tools,
    no_feeds_text, read_tools, write_tools,
};
use curvyo_document_core::{ManufacturingSnapshot, NodeId};
use serde_json::Value;

use super::super::Session;
use super::{CncPage, ToolLibrary};

/// The register key of the page's Material.
pub(in crate::session) fn material_key() -> String {
    format!("x.{PROCESS_ID}.{MATERIAL_FIELD}")
}

/// The page's Material as stored, `None` for Default (an absent or empty register).
pub(in crate::session) fn page_material(manufacturing: &ManufacturingSnapshot) -> Option<String> {
    manufacturing
        .process_values
        .get(&material_key())
        .and_then(Value::as_str)
        .filter(|m| !m.trim().is_empty())
        .map(str::to_owned)
}

/// The tool copies the page stores (`x.curvyo.cnc.tools`), none without the register, with how
/// many values were damaged.
pub(in crate::session) fn stored_copies(
    manufacturing: &ManufacturingSnapshot,
) -> (Vec<Tool>, usize) {
    let key = format!("x.{PROCESS_ID}.{TOOLS_FIELD}");
    let Some(stored) = manufacturing.process_values.get(&key) else {
        return (Vec::new(), 0);
    };
    if stored.as_array().is_some_and(Vec::is_empty) {
        return (Vec::new(), 0);
    }
    let max = curvyo_cnc_core::Rpm::new(u64::from(curvyo_cnc_core::Rpm::MAX));
    let max = max.unwrap_or_else(|| unreachable!("invariant: Rpm::MAX is in range"));
    read_tools(Some(stored), max)
}

/// The tools a page's operations can name, in pick order: the built-ins, the library's own
/// tools by name (live), then the stored copies the library lacks; the id `default` of slices 1
/// to 3 without a copy is the built-in Flat 3.175 mm (criterion 65).
pub(in crate::session) fn page_tools(library: &ToolLibrary, copies: &[Tool]) -> Vec<Tool> {
    let mut tools = builtin_tools();
    tools.extend(library.sorted().into_iter().map(|t| t.tool.clone()));
    for copy in copies {
        if !tools.iter().any(|t| t.id == copy.id) {
            tools.push(copy.clone());
        }
    }
    if !tools.iter().any(|t| t.id == DEFAULT_TOOL_ID)
        && let Some(mut flat) = builtin_tool(DEFAULT_TOOL_ID)
    {
        DEFAULT_TOOL_ID.clone_into(&mut flat.id);
        tools.push(flat);
    }
    tools
}

impl CncPage {
    /// The tool ids the page's operations use, in list order without repeats.
    pub(in crate::session) fn used_tool_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = Vec::new();
        for op in &self.operations {
            if Self::kind_of(op).is_none() {
                continue;
            }
            let id = self.settings_of(op).0.tool;
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        ids
    }

    /// The warn checks of the page's Material (criterion 64): one line per used tool without a
    /// row of it, and one per used tool whose spindle speed is over the machine's maximum
    /// (CN22, finding 2; Proposal).
    pub(in crate::session) fn tool_checks(&self) -> Vec<String> {
        let mut out = Vec::new();
        let max = self.copy.values.spindle_max;
        for id in self.used_tool_ids() {
            let tool = self.tool(&id);
            if let Some(material) = &self.material
                && tool.for_material(Some(material)).1
            {
                out.push(no_feeds_text(&tool.name(), material));
            }
            if tool.rpm > max {
                out.push(format!(
                    "{} runs at {} rpm, over the machine's {} rpm.",
                    tool.name(),
                    tool.rpm.get(),
                    max.get()
                ));
            }
        }
        out
    }
}

/// One Tools tab row (`ux-notes.md` 20.1): `section` is `builtin`, `own` or `project`.
fn tool_row(tool: &Tool, section: &str) -> Value {
    let feeds: Vec<Value> = tool.feeds.iter().map(|r| r.to_json(tool.kind)).collect();
    serde_json::json!({
        "id": tool.id,
        "name": tool.name(),
        "line2": super::view_json::tool_line(tool),
        "numbers": tool.to_json(),
        "section": section,
        "feeds": feeds,
    })
}

impl Session {
    /// The Tools tab's rows (criteria 61, 65, 67): the built-ins, the own tools by name, the
    /// page's copies the library lacks ("In this project"), then the damaged records.
    pub(in crate::session) fn cnc_tool_rows(&self, page: &CncPage) -> Vec<Value> {
        let library = &self.manufacturing.cnc.tools;
        let mut rows: Vec<Value> = builtin_tools()
            .iter()
            .map(|t| tool_row(t, "builtin"))
            .collect();
        rows.extend(
            library
                .sorted()
                .into_iter()
                .map(|t| tool_row(&t.tool, "own")),
        );
        for copy in &page.copies {
            if library.find(&copy.id).is_none() && !curvyo_cnc_core::is_builtin_tool(&copy.id) {
                rows.push(tool_row(copy, "project"));
            }
        }
        rows.extend(library.skipped.iter().map(|s| {
            serde_json::json!({
                "id": s.id,
                "name": if s.reason == "Needs a newer Curvyo" { "Needs a newer Curvyo" } else { "Damaged tool" },
                "line2": s.reason,
                "numbers": {"kind": "flat"},
                "section": "damaged",
                "feeds": [],
            })
        }));
        rows
    }

    /// The Material pick of the active CNC page (criterion 64, UX 20.3), `None` off one: its
    /// value and the names of the library's and the page's Feeds rows.
    pub(in crate::session) fn cnc_material_pick(&self) -> Option<Value> {
        let page = self.active_cnc()?;
        let library = &self.manufacturing.cnc.tools;
        let names = curvyo_cnc_core::material_names(
            library.own.iter().map(|t| &t.tool).chain(&page.copies),
        );
        Some(serde_json::json!({
            "value": page.material.as_deref().unwrap_or(curvyo_cnc_core::DEFAULT_MATERIAL),
            "names": names,
        }))
    }

    /// Sets `page`'s tools to the ones its operations run with (criteria 64, 65): the library,
    /// the stored copies and the built-ins, each with its row of the page's Material.
    pub(in crate::session) fn resolve_cnc_tools(&self, page: &mut CncPage) {
        let material = page.material.as_deref();
        page.tools = page_tools(&self.manufacturing.cnc.tools, &page.copies)
            .into_iter()
            .map(|t| t.for_material(material).0)
            .collect();
    }

    /// The stored copies of every CNC page follow the library (`adrs.md` CN24, L5): a copy the
    /// library holds takes its numbers, a library tool an operation uses gains a copy; copies
    /// are never dropped. One reserved commit, no step; at a tool step and at a save.
    pub(in crate::session) fn refresh_cnc_tool_copies(&mut self) {
        let library = &self.manufacturing.cnc.tools;
        let mut writes: Vec<(NodeId, &str, Value)> = Vec::new();
        for m in self.document.manufacturings() {
            if m.process != PROCESS_ID {
                continue;
            }
            let Some(mut page) = super::cnc_page(&m) else {
                continue;
            };
            page.operations = self.document.operations(m.id).unwrap_or_default();
            let (copies, _) = stored_copies(&m);
            page.tools = page_tools(library, &copies);
            let mut next = copies.clone();
            for slot in &mut next {
                if let Some(live) = library.find(&slot.id) {
                    slot.clone_from(&live.tool);
                }
            }
            for id in page.used_tool_ids() {
                if let Some(live) = library.find(&id)
                    && !next.iter().any(|t| t.id == id)
                {
                    next.push(live.tool.clone());
                }
            }
            if next != copies {
                writes.push((m.id, TOOLS_FIELD, write_tools(&next)));
            }
        }
        if !writes.is_empty() {
            let _ = self.document.refresh_process_registers(&writes);
        }
    }
}
