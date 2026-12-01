//! The operations of a plotter page (`specs/0159-cutting-plotter` criteria 7 to 9, 31 to 37): each
//! kind takes the selection into the last operation of its kind or a new one, the marking kinds
//! before the cutting ones, and the numbers and options are edited field by field, each one
//! history step.

use curvyo_cutter_core::{
    CutterSettings, Field, OpKind, PathOptions, Tool, edit_setting, kind_offered, missing_tool,
};
use curvyo_document_core::{NewOperation, NodeId, SettingsStep, SettingsWrite};

use super::super::Session;
use super::PlotterPage;

/// The notice of a selection with nothing to assign.
pub(in crate::session) const NOTHING_TO_ASSIGN: &str = "Select items to assign.";

impl PlotterPage {
    /// The numbers of operation `op` of `kind` as read, with how many were damaged.
    pub(in crate::session) fn settings_of(
        &self,
        kind: OpKind,
        op: &curvyo_document_core::OperationSnapshot,
    ) -> (CutterSettings, usize) {
        let empty = serde_json::Map::new();
        let stored = op
            .settings
            .as_ref()
            .and_then(serde_json::Value::as_object)
            .unwrap_or(&empty);
        CutterSettings::read(kind, stored, &self.copy.values)
    }

    /// The path options of operation `op` of `kind` as read, with how many were damaged.
    pub(in crate::session) fn options_of(
        kind: OpKind,
        op: &curvyo_document_core::OperationSnapshot,
    ) -> (PathOptions, usize) {
        let empty = serde_json::Map::new();
        let stored = op
            .options
            .as_ref()
            .and_then(serde_json::Value::as_object)
            .unwrap_or(&empty);
        PathOptions::read(kind, stored)
    }

    /// The tool the page's machine lacks for operation `op` (criterion 50), `None` when it has it
    /// or the kind is unknown.
    pub(in crate::session) fn missing_tool(
        &self,
        op: &curvyo_document_core::OperationSnapshot,
    ) -> Option<Tool> {
        let kind = Self::kind_of(op)?;
        let (options, _) = Self::options_of(kind, op);
        missing_tool(kind, &options, &self.copy.values)
    }

    /// The page with each operation that lacks its tool read as Output off, for the Operations
    /// view's look and chips (criterion 50); the stored Output is never written.
    pub(in crate::session) fn gated(mut self) -> Self {
        let lacking: Vec<bool> = self
            .operations
            .iter()
            .map(|op| self.missing_tool(op).is_some())
            .collect();
        for (op, lacks) in self.operations.iter_mut().zip(lacking) {
            op.output &= !lacks;
        }
        self
    }

    /// The next free name "`<Kind> <N>`".
    pub(in crate::session) fn next_name(&self, kind: OpKind) -> String {
        let taken: Vec<&str> = self.operations.iter().map(|op| op.name.as_str()).collect();
        (1..=taken.len() + 1)
            .map(|n| format!("{} {n}", kind.label()))
            .find(|name| !taken.contains(&name.as_str()))
            .unwrap_or_default()
    }

    /// Where a new operation of `kind` goes: with Cuts last on a marking kind (Draw, Score)
    /// before every cutting one (Cut, Perforate), else and for a cutting kind at the end
    /// (criteria 9, 37, UX C12).
    fn insert_index(&self, kind: OpKind) -> usize {
        if self.cuts_last && !kind.is_cutting() {
            return self
                .operations
                .iter()
                .position(|op| Self::kind_of(op).is_some_and(OpKind::is_cutting))
                .unwrap_or(self.operations.len());
        }
        self.operations.len()
    }
}

impl Session {
    /// A press on a kind (`cut`, `wavy`, `perforate`, `score`, `deboss`, `engrave_line`, `foil`,
    /// `draw`) on a plotter page (criteria 7, 31, 46):
    /// the selection goes into the last operation of that kind, or a new "`<Kind> <N>`" with the
    /// profile's default numbers and the default options when there is none or `shift` is held,
    /// in one step "Assign to `<name>`". The operation written to; `None` when nothing changes.
    pub fn press_plotter_kind(&mut self, kind: &str, shift: bool) -> Option<NodeId> {
        let kind = OpKind::parse(kind)?;
        let active = self.active_plotter()?;
        // A kind whose tool the machine lacks is not offered (criterion 46).
        if !kind_offered(kind, &active.copy.values) {
            return None;
        }
        let selection = self.selection_targets();
        if selection.targets.is_empty() {
            self.operations.notice = Some(NOTHING_TO_ASSIGN.to_owned());
            return None;
        }
        let keys: Vec<Vec<NodeId>> = selection.targets.iter().map(|&id| vec![id]).collect();
        let reuse = if shift {
            None
        } else {
            active
                .operations
                .iter()
                .rev()
                .find(|op| PlotterPage::kind_of(op) == Some(kind))
        };
        if let Some(op) = reuse {
            let (id, name) = (op.id, op.name.clone());
            let changed =
                self.recording_named_counting(format!("Assign to {name}"), None, |this| {
                    this.document
                        .set_operation_members(id, &keys, true)
                        .unwrap_or(false)
                });
            return changed.then_some(id);
        }
        let name = active.next_name(kind);
        let settings = CutterSettings::defaults(&active.copy.values).write(kind);
        let options = PathOptions::default().write(kind);
        let new = NewOperation {
            kind: kind.key(),
            name: &name,
            settings: Some(&settings),
        };
        let index = active.insert_index(kind);
        self.recording_named_counting(format!("Assign to {name}"), None, |this| {
            this.document.batch("add_operation", |d| {
                let id = d.add_operation(active.id, &new, index, &keys).ok()?;
                // New keys are always written on the kinds that have them (`adrs.md` S1).
                if !options.is_empty() {
                    d.write_operation_options(id, &options).ok()?;
                }
                Some(id)
            })
        })
    }

    /// Sets the field `field` (`pressure`, `speed`, `passes`, or an option: `cut_length_mm`,
    /// `gap_length_mm`, `blade_offset_mm`, `overcut_mm`, `tool`, `blade`, `size`, `carriage`) of operation `id` to the typed
    /// `text` (criteria 8, 32 to 36), one step "Edit settings". A Design Space row does not offer
    /// the numbers it does not write (criterion 36, the row's `unfolds` and fields).
    ///
    /// # Errors
    /// The field message for a value that does not read or is out of its range.
    pub fn edit_plotter_setting(
        &mut self,
        id: NodeId,
        field: &str,
        text: &str,
    ) -> Result<bool, String> {
        let active = self.active_plotter().ok_or_else(String::new)?;
        let op = active
            .operations
            .iter()
            .find(|op| op.id == id)
            .ok_or_else(String::new)?;
        let kind = PlotterPage::kind_of(op).ok_or_else(String::new)?;
        let Some(field) = Field::parse(field) else {
            // Criterion 69: only a two-carriage page offers the Carriage pick.
            if field == curvyo_cutter_core::KEY_CARRIAGE && !active.copy.values.two_carriages() {
                return Err(String::new());
            }
            let (options, _) = PlotterPage::options_of(kind, op);
            let Some(edited) = options.edit(kind, field, text)? else {
                return Err(String::new());
            };
            let map = edited.write(kind);
            return Ok(self.recording_unguarded(|this| {
                this.document
                    .write_operation_options(id, &map)
                    .unwrap_or(false)
            }));
        };
        // A linked operation starts from the numbers it runs with; the typed field becomes an
        // override and the link stays (criterion 59, `0028` criterion 24).
        let (settings, _) = self.plotter_run_settings(&active, kind, op);
        let edited = edit_setting(kind, settings, field, text, active.copy.values.max_speed)?;
        let mut map = edited.write(kind);
        if let (Some(mut link), _) =
            curvyo_cutter_core::MaterialLink::read(&super::material_ops::stored_settings(op))
        {
            link.override_field(field);
            map.insert(curvyo_cutter_core::KEY_MATERIAL.to_owned(), link.write());
        }
        let write = SettingsWrite {
            operation: id,
            value: Some(map),
        };
        Ok(self.recording_unguarded(|this| {
            this.document
                .write_operation_settings(SettingsStep::EditSettings, &[write])
                .unwrap_or(false)
        }))
    }
}
