//! The session's boolean command: what the rail buttons show, the one write
//! (`Document::replace_with_path`) and the red outline of the objects a refusal names
//! (`specs/0016-boolean-operations`).

use curvyo_document_core::{NewAnchor, ViewTransform};
use curvyo_render_core::DrawList;
use curvyo_ui_core::{
    BooleanAvailability, BooleanOp, BooleanRefusal, ObjectSelection, UnitDifferencePlan,
    boolean_availability, plan_boolean_grouped, plan_difference_on_units,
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
    /// A preview was set (`specs/0016-boolean-operations` addendum "Preview"): nothing was written.
    Previewed {
        /// How many objects take part.
        operands: usize,
        /// Whether the result would be a compound path.
        compound: bool,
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

    /// Plans `op` on the selected objects, or records the refusal (outlining its offenders).
    fn plan_boolean_command(&mut self, op: BooleanOp) -> Result<PlannedBoolean, BooleanRefusal> {
        let objects = self.objects();
        let selection = self.boolean_selection();
        // A group is read as its leaves. Difference and Reverse difference cut the
        // bottom-most (top-most) unit leaf by leaf; Intersection and Exclusion take a group as one
        // unit, the union of its leaves; Union takes the leaves as ordinary operands
        // (`specs/0016-boolean-operations`, addendum "Booleans on groups").
        if matches!(op, BooleanOp::Difference | BooleanOp::ReverseDifference)
            && !self.selected_group_leaves().is_empty()
        {
            return self.plan_cut_units(op, &objects, &selection);
        }
        let groups: Vec<Vec<curvyo_document_core::NodeId>> =
            if matches!(op, BooleanOp::Intersection | BooleanOp::Exclusion) {
                self.units()
                    .selected(selection.ids())
                    .into_iter()
                    .filter(|unit| unit.is_group)
                    .map(|unit| unit.leaves)
                    .collect()
            } else {
                Vec::new()
            };
        match plan_boolean_grouped(&objects, &selection, op, &groups, &mut self.minter) {
            Ok(plan) => Ok(PlannedBoolean::Whole(plan)),
            Err(refusal) => {
                self.mark_refusal(&refusal, &selection);
                Err(refusal)
            }
        }
    }

    /// Outlines the objects a refusal names.
    fn mark_refusal(&mut self, refusal: &BooleanRefusal, selection: &ObjectSelection) {
        self.command_refusal = match refusal {
            BooleanRefusal::ExtendedPath { offenders, .. }
            | BooleanRefusal::NoArea { offenders, .. }
            | BooleanRefusal::OutOfRange { offenders, .. }
            | BooleanRefusal::Groups { offenders }
            | BooleanRefusal::Texts(curvyo_ui_core::TextRefusal { offenders, .. }) => {
                Some(RefusalMarks::new(offenders.clone(), selection))
            }
            BooleanRefusal::NeedsTwo | BooleanRefusal::Empty => None,
        };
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
            match this.plan_boolean_command(op) {
                Ok(PlannedBoolean::Cut(plan, all_leaves)) => {
                    this.write_cut_units(op, &plan, &all_leaves)
                }
                Ok(PlannedBoolean::Whole(plan)) => this.write_whole(op, &plan),
                Err(refusal) => BooleanOutcome::Refused(refusal),
            }
        })
    }

    /// Shows what `op` would make as a hollow outline on the canvas and writes nothing
    /// (`specs/0016-boolean-operations` addendum "Preview"). With `reverse` the stacking order of
    /// the operands is read the other way round: Difference shows what Reverse difference
    /// makes and the other way round; the other operations show the same outline.
    /// The outline stays until Escape, a pointer press on the canvas, any write, a change of the
    /// selection or the tool, or a new preview.
    pub fn preview_boolean(&mut self, op: BooleanOp, reverse: bool) -> BooleanOutcome {
        self.boolean_preview = None;
        if !self.rail_command_ready() {
            return BooleanOutcome::Ignored;
        }
        self.end_colour_pick();
        let op = if reverse { mirrored(op) } else { op };
        let planned = match self.plan_boolean_command(op) {
            Ok(planned) => planned,
            Err(refusal) => return BooleanOutcome::Refused(refusal),
        };
        let (operands, compound, outlines): (usize, bool, Vec<Vec<NewAnchor>>) = match &planned {
            PlannedBoolean::Whole(plan) => (
                plan.operands.len(),
                plan.compound,
                plan.outlines.iter().map(|(a, _)| a.clone()).collect(),
            ),
            PlannedBoolean::Cut(plan, leaves) => (
                leaves.len(),
                plan.compound,
                plan.minuend
                    .iter()
                    .filter_map(|(_, outlines)| outlines.as_ref())
                    .flatten()
                    .map(|(a, _)| a.clone())
                    .collect(),
            ),
        };
        self.command_refusal = None;
        self.boolean_preview = Some(BooleanPreview {
            selection: self.selection.ids().to_vec(),
            outlines: outlines
                .iter()
                .map(|anchors| (anchors.iter().map(|a| a.point).collect(), true))
                .collect(),
        });
        BooleanOutcome::Previewed { operands, compound }
    }

    /// The hollow outline of the preview set by [`Session::preview_boolean`], while its selection
    /// and the Select tool are unchanged.
    pub(super) fn boolean_preview_list(&self, view: ViewTransform) -> DrawList {
        let Some(preview) = &self.boolean_preview else {
            return DrawList::default();
        };
        if self.tool != Tool::Select || self.selection.ids() != preview.selection.as_slice() {
            return DrawList::default();
        }
        let Some(&id) = preview.selection.first() else {
            return DrawList::default();
        };
        super::clips::pieces_path(id, preview.outlines.clone())
            .map_or_else(DrawList::default, |path| {
                curvyo_render_core::build_live_edit_preview(&[path], view)
            })
    }

    /// Drops the preview (Escape, a press on the canvas); whether there was one.
    pub(super) fn end_boolean_preview(&mut self) -> bool {
        self.boolean_preview.take().is_some()
    }

    fn write_whole(&mut self, op: BooleanOp, plan: &curvyo_ui_core::BooleanPlan) -> BooleanOutcome {
        let replaced = self.document.replace_with_path(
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
        self.command_refusal = None;
        // The operands are gone, and so are the nodes a Node-tool selection held.
        self.node.clear_selection();
        self.selection.select_single(result);
        self.hovered_object = None;
        BooleanOutcome::Applied {
            operands: plan.operands.len(),
            compound: plan.compound,
            closed_open: plan.closed_open,
            removed_open: plan.removed_open,
        }
    }
}

/// What a command plans: one replacement of all operands, or a cut leaf by leaf.
enum PlannedBoolean {
    Whole(curvyo_ui_core::BooleanPlan),
    Cut(UnitDifferencePlan, Vec<curvyo_document_core::NodeId>),
}

/// The preview a Shift+click leaves: the selection it was made for and the outlines it draws.
pub(super) struct BooleanPreview {
    pub(super) selection: Vec<curvyo_document_core::NodeId>,
    pub(super) outlines: Vec<(Vec<curvyo_document_core::Point>, bool)>,
}

/// The operation with the stacking order read the other way round.
fn mirrored(op: BooleanOp) -> BooleanOp {
    match op {
        BooleanOp::Difference => BooleanOp::ReverseDifference,
        BooleanOp::ReverseDifference => BooleanOp::Difference,
        other => other,
    }
}

impl Session {
    /// Plans Difference or Reverse difference with a group in the selection: each leaf of the cut
    /// unit becomes what is left of it, everything it was cut by goes.
    fn plan_cut_units(
        &mut self,
        op: BooleanOp,
        objects: &[curvyo_document_core::ObjectSnapshot],
        selection: &ObjectSelection,
    ) -> Result<PlannedBoolean, BooleanRefusal> {
        let units: Vec<Vec<curvyo_document_core::NodeId>> = self
            .units()
            .selected(selection.ids())
            .into_iter()
            .map(|unit| unit.leaves)
            .collect();
        let all_leaves: Vec<_> = units.iter().flatten().copied().collect();
        let mut leaf_selection = ObjectSelection::new();
        leaf_selection.set(&all_leaves);
        match plan_difference_on_units(objects, op, &units, &mut self.minter) {
            Ok(plan) => Ok(PlannedBoolean::Cut(plan, all_leaves)),
            Err(refusal) => {
                self.mark_refusal(&refusal, &leaf_selection);
                Err(refusal)
            }
        }
    }

    /// Writes a planned cut: each cut leaf is replaced in place by what is left of it,
    /// everything it was cut by is removed. One undo step, the selection is the surviving results.
    fn write_cut_units(
        &mut self,
        op: BooleanOp,
        plan: &UnitDifferencePlan,
        all_leaves: &[curvyo_document_core::NodeId],
    ) -> BooleanOutcome {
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
