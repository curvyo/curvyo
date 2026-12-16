//! A press on one of the six kind buttons of the Select bar (`specs/0111-laser-operation-tools`
//! criteria 1 to 7 and 9; ADR 0056 §3): the selection goes into the last operation of that kind,
//! or into a new "`<Kind> <N>`" when there is none or Shift is held, in one step; a new one has
//! the copy's default numbers from that step on (`specs/0150` criteria 4, 20).

use curvyo_document_core::{NewOperation, NodeId};
use curvyo_laser_core::operations::{
    KindRead, OperationKind, OperationList, insert_index, last_of_kind, next_operation_name,
};
use curvyo_ui_core::Scope;
use serde::Serialize;

use super::super::Session;
use super::ActiveOperations;
use super::assign::target_keys;
use super::auto_start::write_auto_starts;
use super::view_json::{KindView, kind_view};

/// The six kinds in bar order (criterion 1; `specs/0123` criterion 47: Image last).
const BAR_ORDER: [OperationKind; 6] = OperationKind::ALL;

/// One kind button of the Select bar (criterion 2; UX notes §3.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KindButtonView {
    /// The kind.
    pub kind: KindView,
    /// What a press does, the accessible description: "Assigns to Engrave 1" or "Creates Cut 3".
    pub description: String,
    /// The button sits in the bar's second row, opened by the Operation group's expander
    /// (`specs/0160` criterion 55); not written while false.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub second_row: bool,
}

impl Session {
    /// A press on the kind button `kind` (`cut`, `score`, `engrave`, `engrave_outline`,
    /// `cut_out`, `image`), with `shift` held or not (criteria 3 to 5): the selection is assigned to the
    /// last operation of that kind, or to a new one at the end of its section (Show and Output
    /// on), in one step `Assign to <name>`; a group by the group rule (criterion 9). Guides, dimensions
    /// and test grid items are skipped with the notice of `0101` criterion 10. The operation
    /// written to; `None` when nothing changes (no step), for an unknown kind, another page, or a
    /// selection with no target.
    pub fn press_operation_kind(&mut self, kind: &str, shift: bool) -> Option<NodeId> {
        self.operations.notice = None;
        self.operations.status = None;
        // A family page presses its own kinds (ADR 0098 decision 3).
        if let Some(pressed) = self.press_family_kind(kind, shift) {
            return pressed;
        }
        let kind = OperationKind::parse(kind)?;
        let active = self.active_operations()?;
        let selection = self.selection_targets();
        if self.refuse_no_targets(&selection, true) {
            return None;
        }
        let list = OperationList::new(&active.operations, active.cuts_last);
        let leaves = self.active_leaves();
        let reuse = if shift {
            None
        } else {
            last_of_kind(&active.operations, kind)
        };
        // A picture at default adjustments entering an Image operation starts on Laser (auto)
        // in the same step (`specs/cb8k` criterion 48).
        let starts = self.auto_starts(&selection, Some(kind.as_str()));
        let written = if let Some(at) = reuse {
            let keys = target_keys(&selection, &list, at, &leaves, true);
            let (id, name) = (active.operations[at].id, active.operations[at].name.clone());
            let summary = self.targets_summary(&selection.targets);
            let changed =
                self.recording_named_counting(format!("Assign to {name}"), summary, |this| {
                    this.document.batch(
                        curvyo_document_core::ASSIGN_TO_OPERATION_COMMIT_LABEL,
                        |d| {
                            let done = d.set_operation_members(id, &keys, true).unwrap_or(false);
                            if done {
                                write_auto_starts(d, &starts);
                            }
                            done
                        },
                    )
                });
            if !changed {
                return None;
            }
            self.operations.status = Some(format!("Assigned to {name}."));
            id
        } else {
            // A position no operation has: every key is new to it.
            let keys = target_keys(&selection, &list, active.operations.len(), &leaves, true);
            let name =
                next_operation_name(kind, active.operations.iter().map(|op| op.name.as_str()));
            let index = insert_index(&active.kinds(), kind.section(), active.cuts_last);
            let numbers = self.new_operation_settings(kind);
            let new = NewOperation {
                kind: kind.as_str(),
                name: &name,
                settings: numbers.as_ref(),
            };
            let summary = self.targets_summary(&selection.targets);
            let added =
                self.recording_named_counting(format!("Assign to {name}"), summary, |this| {
                    this.document.batch(
                        curvyo_document_core::ASSIGN_TO_OPERATION_COMMIT_LABEL,
                        |d| {
                            let added = d
                                .add_operation(active.manufacturing, &new, index, &keys)
                                .ok();
                            if added.is_some() {
                                write_auto_starts(d, &starts);
                            }
                            added
                        },
                    )
                });
            let Some(id) = added else {
                // Never silently nothing (`specs/0028` UX review).
                self.operations.notice = Some(super::ADD_REFUSED_NOTICE.to_owned());
                return None;
            };
            self.operations.status = Some(format!("{name} added."));
            id
        };
        self.note_skipped(&selection, true);
        Some(written)
    }

    /// The kind buttons of the Select bar (criteria 1, 2), in bar order; `None` (absent) with no
    /// selection, a selection that holds an out-of-context object or a test grid's item. `active` is the active laser
    /// page's operations.
    pub(super) fn select_bar_kinds(
        &self,
        active: &ActiveOperations,
    ) -> Option<Vec<KindButtonView>> {
        if self.selection.ids().is_empty() || self.edit_scope() != Scope::Edit {
            return None;
        }
        // A grid selection has the Test grid bar, not the kind buttons (`specs/0112` UX G4).
        if self.selection.ids().iter().any(|&id| self.in_test_grid(id)) {
            return None;
        }
        let names = || active.operations.iter().map(|op| op.name.as_str());
        Some(
            BAR_ORDER
                .iter()
                .map(|&kind| KindButtonView {
                    kind: kind_view(KindRead::Known(kind)),
                    description: match last_of_kind(&active.operations, kind) {
                        Some(at) => format!("Assigns to {}", active.operations[at].name),
                        None => format!("Creates {}", next_operation_name(kind, names())),
                    },
                    second_row: false,
                })
                .collect(),
        )
    }
}
