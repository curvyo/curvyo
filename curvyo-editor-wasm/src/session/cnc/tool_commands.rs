//! The Tools tab's commands on the maker's CNC tool library (`specs/0161-cnc-output` criteria
//! 61 to 65, `ux-notes.md` 20): add, edit, rename, Duplicate, delete, the Feeds rows, Save to
//! library and the page's Material, each one step whose record texts the library journal keeps
//! (`0028` criterion 32).

use curvyo_cnc_core::{
    DEFAULT_MATERIAL, FeedRow, LibraryTool, MATERIAL_FIELD, MAX_FEED_ROWS, Rpm, Tool, ToolKind,
    builtin_tool, read_tool_record, tool_name,
};
use curvyo_document_core::{Direction, MachineStep, NodeId};
use curvyo_laser_core::new_record_id;
use curvyo_library_core::{is_record_id, record_file_name};
use serde_json::{Map, Value};

use super::super::Session;
use super::super::library_journal::{RecordKind, RecordTexts};
use super::super::materials::now_ms;
use super::CncPage;

/// The step names (`ux-notes.md` 20).
const ADD_TOOL: &str = "Add tool";
const EDIT_TOOL: &str = "Edit tool";
const RENAME_TOOL: &str = "Rename tool";
const DUPLICATE_TOOL: &str = "Duplicate tool";
const DELETE_TOOL: &str = "Delete tool";
const SAVE_TO_LIBRARY: &str = "Save to library";
const USE_MATERIAL: &str = "Use material";
const USE_MATERIAL_LABEL: &str = "use_cnc_material";
const SAVE_TO_LIBRARY_LABEL: &str = "save_tool_to_library";

/// The page writes of Save to library of a tool that is no record: the page, its operations'
/// new options and the new tools register.
type Remap = (NodeId, Vec<(NodeId, Map<String, Value>)>, Value);

/// The records `before` and `after` differ in, as the journal keeps them.
fn changed_records(before: &[(String, String)], after: &[(String, String)]) -> Vec<RecordTexts> {
    let find = |list: &[(String, String)], id: &str| {
        list.iter().find(|(i, _)| i == id).map(|(_, t)| t.clone())
    };
    let mut ids: Vec<&String> = before.iter().chain(after).map(|(id, _)| id).collect();
    ids.dedup();
    let mut out: Vec<RecordTexts> = Vec::new();
    for id in ids {
        if out.iter().any(|r| r.id == *id) {
            continue;
        }
        let (was, now) = (find(before, id), find(after, id));
        if was != now {
            let text = now.as_deref().or(was.as_deref());
            let name = text
                .and_then(|t| read_tool_record(&record_file_name(id), t).ok())
                .map(|t| t.tool.name())
                .unwrap_or_default();
            out.push(RecordTexts {
                id: id.clone(),
                name,
                before: was,
                after: now,
            });
        }
    }
    out
}

impl Session {
    /// The `modified` a tool edit stores now.
    fn tool_now(&self) -> i64 {
        i64::try_from(now_ms(self)).unwrap_or(i64::MAX)
    }

    /// Runs `body`, a record edit of the Tools tab, as one step `name` (the plotter Materials
    /// tab's mechanism); `remap` are page writes made in the same step (Save to library of a
    /// tool that is not a record). Nothing is recorded when no record changed.
    fn cnc_tool_step<R>(
        &mut self,
        step: MachineStep,
        name: &str,
        remap: Option<Remap>,
        body: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let before = self.manufacturing.cnc.tools.texts();
        let result = body(self);
        let records = changed_records(&before, &self.manufacturing.cnc.tools.texts());
        let Some(last) = records.last().map(|r| r.id.clone()) else {
            return result;
        };
        let modified = now_ms(self);
        self.recording_named(name.to_owned(), |this| {
            match remap {
                Some((page, ops, register)) => this.keeping_read(|this| {
                    let _ = this.document.batch(SAVE_TO_LIBRARY_LABEL, |d| {
                        for (op, options) in &ops {
                            let _ = d.write_operation_options(*op, options);
                        }
                        d.set_process_register(
                            page,
                            curvyo_cnc_core::TOOLS_FIELD,
                            Some(&register),
                            SAVE_TO_LIBRARY_LABEL,
                        )
                        .ok()
                    });
                }),
                None => this.keeping_read(|this| {
                    this.document.commit_machine_edit(step, &last, modified);
                }),
            }
            // The copies follow inside the command; no write here touches a node (an operation
            // is no node of the drawing), so the drawing is not read again (criterion 70 (c)).
            this.keeping_read(Self::refresh_cnc_tool_copies);
        });
        if let Some(target) = self.history.stack.undo_target() {
            self.library_journal
                .record(target.step, RecordKind::CncTool, records, Vec::new());
        }
        result
    }

    /// The own library tool `id`, cloned.
    fn own_tool(&self, id: &str) -> Result<LibraryTool, String> {
        self.manufacturing
            .cnc
            .tools
            .find(id)
            .cloned()
            .ok_or_else(String::new)
    }

    /// Writes `tool`, edited from `before`, as one step `name`. Whether it changed.
    fn put_tool_step(
        &mut self,
        before: &LibraryTool,
        mut tool: LibraryTool,
        step: MachineStep,
        name: &str,
    ) -> bool {
        if tool == *before {
            return false;
        }
        tool.modified = self.tool_now().max(before.modified.saturating_add(1));
        self.cnc_tool_step(step, name, None, |this| {
            this.manufacturing.cnc.tools.put(tool);
        });
        true
    }

    /// A button of the Tools tab's add bar (criteria 61, 4, 35): an own library tool of `kind`
    /// (`flat`, `ball`, `v_bit`, `drill`) with its defaults, one step "Add tool". The new id.
    pub fn add_cnc_tool(&mut self, kind: &str, random: [u8; 16]) -> Option<String> {
        let kind = ToolKind::parse(kind)?;
        self.active_cnc()?;
        let tool = LibraryTool {
            modified: self.tool_now(),
            tool: Tool::new_of(kind, &new_record_id(random)),
        };
        let id = tool.tool.id.clone();
        self.cnc_tool_step(MachineStep::Add, ADD_TOOL, None, |this| {
            this.manufacturing.cnc.tools.put(tool);
        });
        Some(id)
    }

    /// A field of own tool `id` (criterion 61; ranges as criteria 4, 35, 48, the spindle 1 to
    /// 100,000 rpm, machine-free), one step "Edit tool"; built-ins and copies are read-only.
    ///
    /// # Errors
    /// The field message; empty for an unknown tool or field.
    pub fn edit_cnc_tool(&mut self, id: &str, field: &str, text: &str) -> Result<bool, String> {
        let before = self.own_tool(id)?;
        let mut tool = before.clone();
        let max = Rpm::new(u64::from(Rpm::MAX)).ok_or_else(String::new)?;
        tool.tool = tool.tool.edit(field, text, max).map_err(|e| {
            if field == "rpm" && !e.is_empty() {
                "Spindle is 1 to 100,000 rpm.".to_owned()
            } else {
                e
            }
        })?;
        if tool.tool.rpm.get() == 0 {
            return Err("Spindle is 1 to 100,000 rpm.".to_owned());
        }
        Ok(self.put_tool_step(&before, tool, MachineStep::Edit, EDIT_TOOL))
    }

    /// F2 or a double-click on own tool `id` (criterion 62): its own name from now on, one step
    /// "Rename tool"; an empty text reverts (no step).
    ///
    /// # Errors
    /// The name message; empty for an unknown tool.
    pub fn rename_cnc_tool(&mut self, id: &str, text: &str) -> Result<bool, String> {
        let before = self.own_tool(id)?;
        if text.trim().is_empty() {
            return Ok(false);
        }
        let mut tool = before.clone();
        tool.tool.named = Some(tool_name(text)?);
        Ok(self.put_tool_step(&before, tool, MachineStep::Rename, RENAME_TOOL))
    }

    /// The tool `id` as the Tools tab lists it: an own tool, a built-in or a page's copy.
    fn listed_tool(&self, id: &str) -> Option<Tool> {
        if let Some(own) = self.manufacturing.cnc.tools.find(id) {
            return Some(own.tool.clone());
        }
        let page = self.active_cnc()?;
        page.copies
            .iter()
            .find(|t| t.id == id)
            .cloned()
            .or_else(|| builtin_tool(id).filter(|_| id != curvyo_cnc_core::DEFAULT_TOOL_ID))
    }

    /// Duplicate (Ctrl+D, criterion 61, UX M13): an own tool "`<name>` copy" of any listed tool,
    /// one step "Duplicate tool". The new id.
    pub fn duplicate_cnc_tool(&mut self, id: &str, random: [u8; 16]) -> Option<String> {
        let mut tool = self.listed_tool(id)?;
        let name: String = format!("{} copy", tool.name()).chars().take(40).collect();
        tool.id = new_record_id(random);
        tool.named = Some(name);
        let new = tool.id.clone();
        let tool = LibraryTool {
            modified: self.tool_now(),
            tool,
        };
        self.cnc_tool_step(MachineStep::Duplicate, DUPLICATE_TOOL, None, |this| {
            this.manufacturing.cnc.tools.put(tool);
        });
        Some(new)
    }

    /// The armed trash's second press (criterion 61, UX M14): own tool `id` (a damaged record
    /// too) leaves the library, one step "Delete tool"; pages that use it keep their copy.
    pub fn remove_cnc_tool(&mut self, id: &str) -> bool {
        // The copies take the tool before it goes; a write of no node keeps the drawing read.
        self.keeping_read(Self::refresh_cnc_tool_copies);
        if self.manufacturing.cnc.tools.find(id).is_none() {
            return self.manufacturing.cnc.tools.remove(id);
        }
        self.cnc_tool_step(MachineStep::Delete, DELETE_TOOL, None, |this| {
            this.manufacturing.cnc.tools.remove(id)
        })
    }

    /// "+ Material" (criterion 63, UX N31): a row of own tool `id` copied from Default, named
    /// after the page's Material when it can, one step "Edit tool". The row's index.
    pub fn add_cnc_tool_feed(&mut self, id: &str) -> Option<usize> {
        let before = self.own_tool(id).ok()?;
        if before.tool.feeds.len() >= MAX_FEED_ROWS {
            return None;
        }
        let material = self.active_cnc().and_then(|p| p.material);
        let mut tool = before.clone();
        let name = tool.tool.new_row_name(material.as_deref());
        tool.tool.feeds.push(FeedRow::of_tool(&tool.tool, &name));
        let index = tool.tool.feeds.len() - 1;
        self.put_tool_step(&before, tool, MachineStep::Edit, EDIT_TOOL)
            .then_some(index)
    }

    /// A field of material row `index` of own tool `id` (`material` renames it), one step
    /// "Edit tool".
    ///
    /// # Errors
    /// The field message; empty for an unknown tool, row or field.
    pub fn edit_cnc_tool_feed(
        &mut self,
        id: &str,
        index: usize,
        field: &str,
        text: &str,
    ) -> Result<bool, String> {
        let before = self.own_tool(id)?;
        let mut tool = before.clone();
        tool.tool = tool.tool.edit_feed_row(index, field, text)?;
        Ok(self.put_tool_step(&before, tool, MachineStep::Edit, EDIT_TOOL))
    }

    /// A material row's armed trash: row `index` of own tool `id` goes, one step "Edit tool".
    pub fn remove_cnc_tool_feed(&mut self, id: &str, index: usize) -> bool {
        let Ok(before) = self.own_tool(id) else {
            return false;
        };
        let mut tool = before.clone();
        if index >= tool.tool.feeds.len() {
            return false;
        }
        tool.tool.feeds.remove(index);
        self.put_tool_step(&before, tool, MachineStep::Edit, EDIT_TOOL)
    }

    /// Save to library (criterion 65) of the page's copy `id`: an own tool of the same id, or,
    /// for an id that is no record id (`default`), of a fresh id with the page's operations and
    /// copy moved to it in the same step (CN24). The library id.
    pub fn save_cnc_tool_to_library(&mut self, id: &str, random: [u8; 16]) -> Option<String> {
        let page = self.active_cnc()?;
        if self.manufacturing.cnc.tools.find(id).is_some() {
            return None;
        }
        let mut tool = page.copies.iter().find(|t| t.id == id)?.clone();
        let remap = if is_record_id(id) {
            None
        } else {
            tool.id = new_record_id(random);
            Some(remap_of(&page, id, &tool))
        };
        let new = tool.id.clone();
        let tool = LibraryTool {
            modified: self.tool_now(),
            tool,
        };
        self.cnc_tool_step(MachineStep::Add, SAVE_TO_LIBRARY, remap, |this| {
            this.manufacturing.cnc.tools.put(tool);
        });
        Some(new)
    }

    /// The page's Material pick (criterion 64): `name` (empty or "Default" for Default), one step
    /// "Use material". Whether it changed.
    pub fn set_cnc_material(&mut self, name: &str) -> bool {
        let Some(page) = self.active_cnc() else {
            return false;
        };
        let name = name.trim();
        let value = (!name.is_empty() && !name.eq_ignore_ascii_case(DEFAULT_MATERIAL))
            .then(|| Value::from(name));
        if value.as_ref().and_then(Value::as_str) == page.material.as_deref() {
            return false;
        }
        // A register write touches no node: the drawing is not read again (criterion 70 (b)).
        self.recording_named(USE_MATERIAL.to_owned(), |this| {
            this.keeping_read(|this| {
                this.document
                    .set_process_register(
                        page.id,
                        MATERIAL_FIELD,
                        value.as_ref(),
                        USE_MATERIAL_LABEL,
                    )
                    .unwrap_or(false)
            })
        })
    }

    /// The tool records of an undone or redone Tools-tab step written back, each when it still
    /// is what the step left; else the notice (the materials rule).
    pub(in crate::session) fn revert_cnc_tool_records(
        &mut self,
        direction: Direction,
        name: &str,
        records: &mut [RecordTexts],
    ) -> Option<String> {
        let undo = direction == Direction::Undo;
        let library = &self.manufacturing.cnc.tools;
        // The tool, not its `modified`: an undo or redo of a later step bumps the clock.
        let tool_of = |id: &str, text: Option<&str>| {
            text.and_then(|t| read_tool_record(&record_file_name(id), t).ok())
                .map(|t| t.tool)
        };
        let current = records.iter().all(|r| {
            let expected = if undo { &r.after } else { &r.before };
            tool_of(&r.id, library.text(&r.id).as_deref()) == tool_of(&r.id, expected.as_deref())
        });
        if !current {
            let done = if undo { "undone" } else { "redone" };
            return Some(format!("{name} changed since; the tool was not {done}."));
        }
        let now = self.tool_now();
        for record in records.iter_mut() {
            let earlier = if undo { &record.before } else { &record.after };
            match earlier {
                Some(text) => {
                    self.manufacturing.cnc.tools.restore(&record.id, text, now);
                }
                None => {
                    self.manufacturing.cnc.tools.remove(&record.id);
                }
            }
            let text = self.manufacturing.cnc.tools.text(&record.id);
            if undo {
                record.before = text;
            } else {
                record.after = text;
            }
        }
        self.keeping_read(Self::refresh_cnc_tool_copies);
        None
    }
}

/// The page writes of Save to library of copy `from` as `tool`: every operation that uses it
/// points to the new id, and the copy is renamed with it.
fn remap_of(page: &CncPage, from: &str, tool: &Tool) -> Remap {
    let ops = page
        .operations
        .iter()
        .filter(|op| CncPage::kind_of(op).is_some())
        .filter_map(|op| {
            let (mut s, _) = page.settings_of(op);
            (s.tool == from).then(|| {
                s.tool.clone_from(&tool.id);
                (op.id, s.options())
            })
        })
        .collect();
    let mut copies = page.copies.clone();
    for copy in &mut copies {
        if copy.id == from {
            copy.clone_from(tool);
        }
    }
    if !copies.iter().any(|t| t.id == tool.id) {
        copies.push(tool.clone());
    }
    (page.id, ops, curvyo_cnc_core::write_tools(&copies))
}
