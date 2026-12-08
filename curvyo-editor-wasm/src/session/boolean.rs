//! The session's boolean command: what the rail buttons show, the one write
//! (`Document::replace_with_path`) and the red outline of the objects a refusal names
//! (`specs/0016-boolean-operations`).

use curvyo_ui_core::{
    BooleanAvailability, BooleanOp, BooleanRefusal, ObjectSelection, boolean_availability,
    plan_boolean, plan_boolean_grouped, plan_difference_on_units,
};

use super::refusal::RefusalMarks;
use super::{Session, Tool};

/// What [`Session::apply_boolean`] did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum BooleanOutcome {
    /// Nothing: the Select tool is not active, a drag is in flight or a typed entry is open (the
    /// entry is not discarded), or the objects went away.
    #[default]
    Ignored,
    /// The operands were replaced by one object.
    Applied {
        /// How many objects took part.
        operands: usize,
        /// Whether the result is a compound path.
        compound: bool,
        /// How many open outlines were closed with a straight line.
        closed_open: usize,
        /// How many open outlines enclosed no area and were removed.
        removed_open: usize,
    },
    /// Refused; nothing was changed. The offending objects, if any, are outlined until the
    /// selection or the tool changes or the host clears them.
    Refused(BooleanRefusal),
}

impl Session {
    /// The selection the buttons act on: the object selection while the Select tool is active,
    /// otherwise none (the selection is not drawn then, and a command must act only on a
    /// selection the maker can see).
    pub(super) fn boolean_selection(&self) -> ObjectSelection {
        if self.tool == Tool::Select {
            self.selection.clone()
        } else {
            ObjectSelection::new()
        }
    }

    /// Whether a rail command may run now: the Select tool is active, no drag is in flight and no
    /// typed entry is open (the entry is not discarded).
    pub(super) fn rail_command_ready(&self) -> bool {
        // Booleans, Combine, Stroke to path and Create clone act on the stored code, which for a QR
        // series is its first row: they refuse until the series is converted (`0170` criterion 61).
        self.tool == Tool::Select
            && !self.selection_has_series()
            && !self.select.drag_in_flight()
            && self.move_entry().is_none()
            && self.transform_entry().is_none()
    }

    /// What the Boolean toolbox of the tool rail shows now. Read it after every pointer release
    /// and tool or selection change.
    #[must_use]
    pub fn boolean_availability(&self) -> BooleanAvailability {
        boolean_availability(&self.objects(), &self.boolean_selection())
    }

    /// Runs `op` on the selected objects: plans it, then replaces the operands by the result in
    /// one commit labelled `boolean_<op>`, and selects the result alone. The tool stays Select.
    /// A refusal changes nothing (no commit, same selection) and outlines its offenders.
    pub fn apply_boolean(&mut self, op: BooleanOp) -> BooleanOutcome {
        self.recording(|this| -> BooleanOutcome {
            if !this.rail_command_ready() {
                return BooleanOutcome::Ignored;
            }
            this.flush_select_bar_preview();
            this.end_colour_pick();
            let objects = this.objects();
            let selection = this.boolean_selection();
            // A group is read as its leaves. Difference and Reverse difference cut the
            // bottom-most (top-most) unit leaf by leaf; the other operations take the leaves
            // as ordinary operands (`specs/0016-boolean-operations`, addendum "Booleans on groups").
            if matches!(op, BooleanOp::Difference | BooleanOp::ReverseDifference)
                && !this.selected_group_leaves().is_empty()
            {
                return this.apply_boolean_cut_units(op, &objects, &selection);
            }
            // Intersection and Exclusion take a group as ONE operand, the union of its leaves.
            let groups: Vec<Vec<curvyo_document_core::NodeId>> =
                if matches!(op, BooleanOp::Intersection | BooleanOp::Exclusion) {
                    this.units()
                        .selected(selection.ids())
                        .into_iter()
                        .filter(|unit| unit.is_group)
                        .map(|unit| unit.leaves)
                        .collect()
                } else {
                    Vec::new()
                };
            let plan =
                match plan_boolean_grouped(&objects, &selection, op, &groups, &mut this.minter) {
                    Ok(plan) => plan,
                    Err(refusal) => {
                        this.command_refusal = match &refusal {
                            BooleanRefusal::ExtendedPath { offenders, .. }
                            | BooleanRefusal::NoArea { offenders, .. }
                            | BooleanRefusal::OutOfRange { offenders, .. }
                            | BooleanRefusal::Groups { offenders }
                            | BooleanRefusal::Texts(curvyo_ui_core::TextRefusal {
                                offenders,
                                ..
                            }) => Some(RefusalMarks::new(offenders.clone(), &selection)),
                            BooleanRefusal::NeedsTwo | BooleanRefusal::Empty => None,
                        };
                        return BooleanOutcome::Refused(refusal);
                    }
                };
            let replaced = this.document.replace_with_path(
                &plan.operands,
                plan.base,
                &plan.outlines,
                op.commit_label(),
            );
            let Ok(result) = replaced else {
                // invariant: the plan was made from the objects just read, with a base among the
                // operands, at least one outline and fresh anchor ids, so the write cannot fail.
                debug_assert!(false, "a planned boolean operation could not be written");
                return BooleanOutcome::Ignored;
            };
            this.command_refusal = None;
            // The operands are gone, and so are the nodes a Node-tool selection held.
            this.node.clear_selection();
            this.selection.select_single(result);
            this.hovered_object = None;
            BooleanOutcome::Applied {
                operands: plan.operands.len(),
                compound: plan.compound,
                closed_open: plan.closed_open,
                removed_open: plan.removed_open,
            }
        })
    }
}

impl Session {
    /// Difference or Reverse difference with a group in the selection: each leaf of the cut unit
    /// is replaced in place by what is left of it, everything it was cut by is removed. One undo
    /// step, the selection is the surviving results.
    fn apply_boolean_cut_units(
        &mut self,
        op: BooleanOp,
        objects: &[curvyo_document_core::ObjectSnapshot],
        selection: &ObjectSelection,
    ) -> BooleanOutcome {
        let units: Vec<Vec<curvyo_document_core::NodeId>> = self
            .units()
            .selected(selection.ids())
            .into_iter()
            .map(|unit| unit.leaves)
            .collect();
        let all_leaves: Vec<_> = units.iter().flatten().copied().collect();
        let mut leaf_selection = ObjectSelection::new();
        leaf_selection.set(&all_leaves);
        let plan = match plan_difference_on_units(objects, op, &units, &mut self.minter) {
            Ok(plan) => plan,
            Err(refusal) => {
                self.command_refusal = match &refusal {
                    BooleanRefusal::ExtendedPath { offenders, .. }
                    | BooleanRefusal::NoArea { offenders, .. }
                    | BooleanRefusal::OutOfRange { offenders, .. }
                    | BooleanRefusal::Groups { offenders }
                    | BooleanRefusal::Texts(curvyo_ui_core::TextRefusal { offenders, .. }) => {
                        Some(RefusalMarks::new(offenders.clone(), &leaf_selection))
                    }
                    BooleanRefusal::NeedsTwo | BooleanRefusal::Empty => None,
                };
                return BooleanOutcome::Refused(refusal);
            }
        };
        // One commit for every replacement and the removal: one undo step.
        let written = self.document.batch(op.commit_label(), |document| {
            let mut results = Vec::new();
            let mut gone = plan.subtrahend.clone();
            for (leaf, outlines) in &plan.minuend {
                match outlines {
                    Some(outlines) => results.push(document.replace_with_path(
                        &[*leaf],
                        *leaf,
                        outlines,
                        op.commit_label(),
                    )?),
                    None => gone.push(*leaf),
                }
            }
            document.delete_objects(&gone)?;
            Ok::<_, curvyo_document_core::ObjectEditError>(results)
        });
        let Ok(results) = written else {
            // invariant: the plan was made from the objects just read, so the write cannot fail.
            debug_assert!(false, "a planned boolean operation could not be written");
            return BooleanOutcome::Ignored;
        };
        self.command_refusal = None;
        self.node.clear_selection();
        self.selection.set(&results);
        self.hovered_object = None;
        BooleanOutcome::Applied {
            operands: all_leaves.len(),
            compound: plan.compound,
            closed_open: 0,
            removed_open: 0,
        }
    }
}
