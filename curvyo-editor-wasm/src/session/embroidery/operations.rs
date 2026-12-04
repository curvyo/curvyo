//! The operations of an embroidery page (`specs/0160-embroidery` criteria 5, 6): the three kinds
//! take the selection into the last operation of their kind or a new one with the thread of its
//! first item, and the numbers and the thread are edited one at a time, each one history step.

use curvyo_document_core::{NewOperation, NodeId, OperationSnapshot, SettingsStep, SettingsWrite};
use curvyo_embroidery_core::{
    EmbroiderySettings, Field, OpKind, OpPatterns, SewingOrder, ThreadColour, edit_pattern,
    edit_setting, fabric_fields, motif_repeat_length, write_overrides,
};

use super::super::Session;
use super::EmbroideryPage;

/// The notice of a selection with nothing to assign.
const NOTHING_TO_ASSIGN: &str = "Select items to assign.";

/// An operation's own stored state, for an edit.
struct OwnOp {
    kind: OpKind,
    settings: EmbroiderySettings,
    thread: ThreadColour,
    overrides: Vec<Field>,
    fabric: bool,
    /// Order, Travel, Trim after and Ties (criteria 109 to 111), carried by every write.
    sewing: SewingOrder,
    /// The motif, sett and fill pattern (criteria 147, 149, 151), carried by every write.
    patterns: OpPatterns,
}

/// The stored settings of a new operation of `kind` (criterion 110: a new fill travels).
pub(in crate::session) fn new_settings(
    kind: OpKind,
    thread: ThreadColour,
) -> serde_json::Map<String, serde_json::Value> {
    let mut settings = EmbroiderySettings::default().write(kind, thread);
    OpPatterns::new_of(kind).write_into(kind, &mut settings);
    write_sewing(
        &mut settings,
        SewingOrder {
            travel: kind.is_fill(),
            ..SewingOrder::default()
        },
    );
    settings
}

/// Writes `sewing` into `settings` unless it is the default, so an operation stored without
/// them keeps its file (a stored operation without Travel reads off, criterion 110).
fn write_sewing(settings: &mut serde_json::Map<String, serde_json::Value>, sewing: SewingOrder) {
    if sewing != SewingOrder::default() {
        sewing.write_into(settings);
    }
}

impl EmbroideryPage {
    /// The numbers and thread of operation `op` of `kind` as read, with how many were damaged.
    pub(in crate::session) fn settings_of(
        kind: OpKind,
        op: &OperationSnapshot,
    ) -> (EmbroiderySettings, ThreadColour, usize) {
        let empty = serde_json::Map::new();
        let stored = op
            .settings
            .as_ref()
            .and_then(serde_json::Value::as_object)
            .unwrap_or(&empty);
        EmbroiderySettings::read(kind, stored)
    }

    /// The next free name "`<Kind> <N>`".
    pub(in crate::session) fn next_name(&self, kind: OpKind) -> String {
        let taken: Vec<&str> = self.operations.iter().map(|op| op.name.as_str()).collect();
        (1..=taken.len() + 1)
            .map(|n| format!("{} {n}", kind.label()))
            .find(|name| !taken.contains(&name.as_str()))
            .unwrap_or_default()
    }
}

impl Session {
    /// The thread of a new operation of `kind` (criterion 5, Proposal): the first selected item's
    /// fill colour for a Tatami fill and its stroke colour for a line, the other one when that
    /// paint is off, black without an item.
    fn first_thread(&self, kind: OpKind, targets: &[NodeId]) -> ThreadColour {
        targets
            .first()
            .and_then(|&id| self.document.object(id))
            .map(|object| {
                let style = object.style();
                let fill = if kind == OpKind::Tatami {
                    style.fill.enabled || !style.stroke.enabled
                } else {
                    !style.stroke.enabled && style.fill.enabled
                };
                let c = if fill {
                    style.fill.color
                } else {
                    style.stroke.color
                };
                ThreadColour::rgb(c.r, c.g, c.b)
            })
            .unwrap_or_default()
    }

    /// A press on an embroidery kind (`kind`: `running`, `bean`, `manual`, `zigzag`, `e_stitch`,
    /// `ripple`, `tatami`, `satin`) on an embroidery page (criteria 5, 34, 46): the selection goes into the last operation of that kind, or a new "`<Kind> <N>`" at the
    /// end of the list with the defaults and its first item's thread when there is none or
    /// `shift` is held, in one step "Assign to `<name>`". The operation written to; `None` when
    /// nothing changes.
    pub fn press_embroidery_kind(&mut self, kind: &str, shift: bool) -> Option<NodeId> {
        let kind = OpKind::parse(kind)?;
        let active = self.active_embroidery()?;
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
                .find(|op| EmbroideryPage::kind_of(op) == Some(kind))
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
        let thread = self.first_thread(kind, &selection.targets);
        let settings = new_settings(kind, thread);
        let new = NewOperation {
            kind: kind.key(),
            name: &name,
            settings: Some(&settings),
        };
        let index = active.operations.len();
        self.recording_named_counting(format!("Assign to {name}"), None, |this| {
            this.document
                .add_operation(active.id, &new, index, &keys)
                .ok()
        })
    }

    /// Operation `id` of the active page: its kind, own settings, thread, overrides and whether
    /// the page has a fabric.
    fn embroidery_op(&self, id: NodeId) -> Result<OwnOp, String> {
        let active = self.active_embroidery().ok_or_else(String::new)?;
        let op = active
            .operations
            .iter()
            .find(|op| op.id == id)
            .ok_or_else(String::new)?;
        let kind = EmbroideryPage::kind_of(op).ok_or_else(String::new)?;
        let (settings, thread, _) = EmbroideryPage::settings_of(kind, op);
        Ok(OwnOp {
            kind,
            settings,
            thread,
            overrides: EmbroideryPage::overrides_of(kind, op),
            fabric: active.fabric.is_some(),
            sewing: EmbroideryPage::sewing_of(op).0,
            patterns: EmbroideryPage::patterns_of(kind, op).0,
        })
    }

    /// Writes the own `settings`, `thread` and `overrides` of operation `id` (overrides are
    /// carried by every write, `adrs.md` EM24).
    fn write_own_op(&mut self, id: NodeId, op: &OwnOp) -> bool {
        let mut value = op.settings.write(op.kind, op.thread);
        write_overrides(&mut value, &op.overrides);
        write_sewing(&mut value, op.sewing);
        // `adrs.md` EM52: a motif id that names no item is dropped at the next settings write.
        let mut patterns = op.patterns.clone();
        let gone = |motif: Option<NodeId>| motif.is_some_and(|m| self.document.object(m).is_none());
        if gone(patterns.motif) {
            patterns.motif = None;
        }
        if gone(patterns.fill.motif) {
            patterns.fill.motif = None;
        }
        patterns.write_into(op.kind, &mut value);
        self.write_embroidery_op(id, value)
    }

    fn write_embroidery_op(
        &mut self,
        id: NodeId,
        value: serde_json::Map<String, serde_json::Value>,
    ) -> bool {
        let write = SettingsWrite {
            operation: id,
            value: Some(value),
        };
        self.document
            .write_operation_settings(SettingsStep::EditSettings, &[write])
            .unwrap_or(false)
    }

    /// Sets the field `field` (`stitch_length_mm`, `repeats`, `angle_deg`, `row_spacing_mm`,
    /// `max_stitch_mm`, `zigzag_spacing_mm`, `width_mm`, `spacing_mm`, `lines`) of operation `id`
    /// to the typed `text`, or the pick `side` or `direction` to its word (criteria 6, 39, 50),
    /// one step "Edit settings".
    ///
    /// # Errors
    /// The field message for a value that does not read or is out of its range.
    pub fn edit_embroidery_setting(
        &mut self,
        id: NodeId,
        field: &str,
        text: &str,
    ) -> Result<bool, String> {
        let mut op = self.embroidery_op(id)?;
        // `specs/0160` criterion 88: the Re-roll seed button sets the next Seed, one step "New
        // seed".
        if op.kind == OpKind::Meander && field == "seed" && text == "next" {
            op.settings = op.settings.next_seed();
            return Ok(
                self.recording_named_counting("New seed".to_owned(), None, |this| {
                    this.write_own_op(id, &op)
                }),
            );
        }
        // Criterion 98: Reset to fabric clears the overrides in one step.
        if field == "reset_to_fabric" {
            if op.overrides.is_empty() {
                return Ok(false);
            }
            op.overrides.clear();
            return Ok(
                self.recording_named_counting("Reset to fabric".to_owned(), None, |this| {
                    this.write_own_op(id, &op)
                }),
            );
        }
        // Criteria 109 to 111: Order, Travel, Trim after and Ties, one step "Edit settings".
        if let Some(sewing) = op.sewing.edited(field, text) {
            if sewing == op.sewing {
                return Ok(false);
            }
            op.sewing = sewing;
            return Ok(self.recording_unguarded(|this| this.write_own_op(id, &op)));
        }
        // Criteria 147 and 149: Set motif and Clear motif, each its own step.
        if matches!(field, "motif" | "fill_pattern.motif") {
            return self.set_embroidery_motif(id, op, text == "set");
        }
        // Criteria 149 and 151: a fill pattern's values ("Edit settings") and the sett ("Edit
        // sett").
        if let Some(edited) = edit_pattern(&op.patterns, field, text) {
            let edited = edited?;
            if edited == op.patterns {
                return Ok(false);
            }
            op.patterns = edited;
            if field.starts_with("sett.") {
                return Ok(
                    self.recording_named_counting("Edit sett".to_owned(), None, |this| {
                        this.write_own_op(id, &op)
                    }),
                );
            }
            return Ok(self.recording_unguarded(|this| this.write_own_op(id, &op)));
        }
        op.settings = edit_setting(op.kind, op.settings, field, text)?;
        // A value typed while a fabric applies is the operation's override (criterion 98).
        if op.fabric
            && let Some(f) = Field::of(op.kind, field)
            && fabric_fields(op.kind).contains(&f)
            && !op.overrides.contains(&f)
        {
            op.overrides.push(f);
        }
        Ok(self.recording_unguarded(|this| this.write_own_op(id, &op)))
    }

    /// Sets operation `id`'s motif to the one selected path (`set`), or clears it, as one step
    /// "Set motif" or "Clear motif" (`ux-notes.md` 26.3): a path that runs in this operation
    /// leaves it, and a Pattern stitch's Repeat length takes the motif's length, in the same step.
    fn set_embroidery_motif(
        &mut self,
        id: NodeId,
        mut op: OwnOp,
        set: bool,
    ) -> Result<bool, String> {
        if !set {
            if op.patterns.motif_of(op.kind).is_none() {
                return Ok(false);
            }
            op.patterns.set_motif(op.kind, None);
            return Ok(
                self.recording_named_counting("Clear motif".to_owned(), None, |this| {
                    this.write_own_op(id, &op)
                }),
            );
        }
        let targets = self.selection_targets().targets;
        let [motif] = targets.as_slice() else {
            return Err("Not one path selected".to_owned());
        };
        let motif = *motif;
        if let Some(cause) = self.motif_cause(op.kind, motif) {
            return Err(cause.to_owned());
        }
        if op.kind == OpKind::PatternStitch {
            let manufacturing = self
                .active_embroidery()
                .and_then(|page| self.document.manufacturing(page.id));
            let length = manufacturing
                .and_then(|m| self.motif_outlines(&m, motif))
                .and_then(|o| motif_repeat_length(&o));
            if let Some(mm) = length {
                op.settings =
                    edit_setting(op.kind, op.settings, "repeat_length_mm", &mm.to_string())?;
            }
        }
        op.patterns.set_motif(op.kind, Some(motif));
        Ok(
            self.recording_named_counting("Set motif".to_owned(), None, |this| {
                // A motif is not sewn by its own operation: it leaves it in the same step.
                let left = this
                    .document
                    .set_operation_members(id, &[vec![motif]], false)
                    .unwrap_or(false);
                this.write_own_op(id, &op) || left
            }),
        )
    }

    /// Sets the thread of operation `id` to `hex` ("#RRGGBB"), one step "Set thread colour"
    /// (UX 5.3).
    pub fn set_embroidery_thread(&mut self, id: NodeId, hex: &str) -> bool {
        let (Ok(mut op), Some(thread)) = (self.embroidery_op(id), ThreadColour::parse(hex)) else {
            return false;
        };
        op.thread = thread;
        self.recording_named_counting("Set thread colour".to_owned(), None, |this| {
            this.write_own_op(id, &op)
        })
    }
}
