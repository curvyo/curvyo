//! The rows of the global history: what the History tab reads (`specs/0020-undo-redo` criteria 32
//! to 38, 60). A row is derived from the log, never stored: its kind and its touched objects come
//! from the step's operations, its status from the stacks the commits tell.

use super::branches::{HistoryBranch, Listed, derive};
use super::report::{ObjectShape, Role};
use super::restore::kind_of;
use super::stack_machine::Status;
use super::step_header::{
    KEY_OBJECT_REDONE, KEY_OBJECT_UNDONE, LABEL_OBJECT_REDO, LABEL_OBJECT_UNDO,
};
use super::step_id::StepRef;
use super::step_index::{StepIndex, is_row};
use super::touched::Touched;
use crate::document::Document;
use crate::path_model::NodeId;
use crate::units::Timestamp;

/// What a step did, derived from its operations and not from its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepKind {
    /// Only created objects.
    Create,
    /// Only deleted objects.
    Delete,
    /// Created and deleted objects, or objects moved to another parent.
    Replace,
    /// Only changed objects.
    Change,
    /// No object: the document's own settings, or a wipe.
    Document,
}

/// Who made a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Author {
    /// This session.
    You,
    /// Any other peer, an earlier session of this file included.
    Earlier,
}

/// An object a step touched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TouchedObject {
    /// The object.
    pub id: NodeId,
    /// What it is (read from the object, which stays readable after a delete).
    pub shape: ObjectShape,
    /// What the step did to it.
    pub role: Role,
}

/// One row of the history list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryRow {
    /// The step's identity.
    pub step: StepRef,
    /// The short id shown on the row, at least seven characters, unique in the document.
    pub shown_id: String,
    /// The commit label (`translate_objects`), or the whole message of an old file.
    pub label: String,
    /// The peer's session that made the step.
    pub author: Author,
    /// The peer id (the tooltip names it as "Earlier session").
    pub peer: u64,
    /// When the step was made; unknown for a step from a file written before steps had times.
    pub time: Timestamp,
    /// What the step did.
    pub kind: StepKind,
    /// The objects it touched, in the order of its operations.
    pub objects: Vec<TouchedObject>,
    /// Whether the step is in effect, undone, or replaced on a branch.
    pub status: Status,
    /// For an object undo or redo: the step it took back or applied again.
    pub reverts: Option<RowRevert>,
    /// Who took the step back with an object undo, when that took back the step as a whole
    /// (`specs/0041-object-history` criterion 8). Only set while `status` is applied.
    pub undone_by: Option<Author>,
    /// For a go to version or a clone of a version: the step whose version it named
    /// (`specs/0042-history-branches` criteria 10 and 22).
    pub version: Option<RowVersion>,
}

/// The step whose version a go to or a clone named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowVersion {
    /// The step.
    pub step: StepRef,
    /// Its shown id.
    pub shown_id: String,
    /// Its commit label.
    pub label: String,
}

/// The version a go to or a clone step names, read from its header.
pub(super) fn version_of(
    header: Option<&super::step_header::StepHeader>,
    index: &StepIndex,
) -> Option<RowVersion> {
    let header = header?;
    if !matches!(
        header.label.as_str(),
        super::step_header::LABEL_GO_TO_VERSION | super::step_header::LABEL_CLONE_VERSION
    ) {
        return None;
    }
    let step = StepRef::decode(header.extra_value(super::step_header::KEY_VERSION)?)?;
    Some(RowVersion {
        step,
        shown_id: index.shown().get(&step).cloned().unwrap_or_default(),
        label: index.get(step).map(|t| t.label.clone()).unwrap_or_default(),
    })
}

/// The step an object undo or redo named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowRevert {
    /// The step.
    pub step: StepRef,
    /// Its shown id.
    pub shown_id: String,
    /// Its commit label.
    pub label: String,
    /// Whether the row is an object redo.
    pub redo: bool,
}

/// The labels of the commands about the document and not about its objects.
const DOCUMENT_LEVEL_LABELS: &[&str] = &[
    "resize_document",
    "fit_document_to_content",
    "add_page",
    "add_sketch_page",
    "add_output_page",
    // ADR 0097 §1: Add page of the other machine families (`curvyo-*-core` `ADD_PAGE_COMMIT_LABEL`).
    "add_plotter_page",
    "add_embroidery_page",
    "add_cnc_page",
    "delete_placement",
    "place_page",
    "delete_page",
    "delete_sketch_page",
    "convert_sketch_page",
    "rename_page",
    "resize_page",
    "move_page",
    "reorder_pages",
    "add_manufacturing",
    "delete_manufacturing",
    "set_work_area",
    "add_grid",
    "add_holder",
    "add_clamp",
    "add_stop",
    "add_screw",
    "add_fixture_set",
    "rename_fixture_set",
    "remove_fixture_set",
    "move_fixture_set",
    "set_fixture_set_on_page",
    "set_fixture_set_off_page",
    "add_fixture",
    "add_job_fixture",
    "lock_fixture",
    "unlock_fixture",
    "apply_page_fixtures",
    "resize_fixture",
    "set_grid_spacing",
    "set_grid_major",
    "set_tape_edge",
    "set_grid_origin",
    "set_grid_padding",
    "rename_slot",
    "set_slot_shape",
    "set_slot_position",
    "set_slot_size",
    "delete_fixture",
    "rename_fixture",
    "set_fixture_visible",
    "set_fixture_active",
    "set_fixture_inactive",
    "set_fixture_params",
    "move_fixture",
    "rotate_fixture",
    "add_slot",
    "remove_slot",
    "set_slot",
    "pick_profile",
    "reset_profile",
    "save_as_profile",
    "edit_profile_name",
    "edit_origin_corner",
    "edit_max_feed",
    "edit_max_power",
    // `specs/0150-operation-always-has-numbers` criteria 1 and 22.
    "edit_default_power",
    "edit_default_speed",
    // The work-area pick of a plotter or embroidery page (lead decision 2026-11-28).
    "pick_work_area",
    "update_pages",
    "edit_machine",
    "add_machine",
    "duplicate_machine",
    "rename_machine",
    "delete_machine",
    "edit_embroidery_speed",
    // `specs/0161-cnc-output`: the CNC page's tools and machine fields.
    "add_tool",
    "edit_tool",
    "remove_tool",
    "edit_z_travel",
    "edit_spindle_max",
    "edit_safe_height",
    "edit_default_pressure",
    "edit_max_speed",
    "edit_laser_mode",
    "motorised_z_on",
    "motorised_z_off",
    // `specs/0029-laser-job-preview-and-output`: the page's machine and its output registers.
    "air_assist_on",
    "air_assist_off",
    "use_machine_size",
    "take_from_machine",
    "set_fixture_material",
    "set_start_machine_origin",
    "set_start_head_position",
    "set_start_home_then_origin",
    "set_start_user_origin",
    "set_start_stored_point",
    "set_start_point",
    "set_anchor_top_left",
    "set_anchor_top_centre",
    "set_anchor_top_right",
    "set_anchor_left_middle",
    "set_anchor_centre",
    "set_anchor_right_middle",
    "set_anchor_bottom_left",
    "set_anchor_bottom_centre",
    "set_anchor_bottom_right",
    "set_anchor_none",
    "set_user_origin",
    "type_user_origin",
    "add_page_point",
    "store_page_point",
    "rename_page_point",
    "set_page_point",
    "delete_page_point",
    "use_fixture_point",
    // `specs/x0k2-continue-job` slice 7: the laser page's Reference marks.
    "reference_marks_on",
    "reference_marks_off",
    "move_reference_mark",
    // `specs/0118` slice 2d: the profile copy's focus pulse.
    "focus_pulse_on",
    "focus_pulse_off",
    "edit_pulse_power",
    "edit_pulse_length",
    // `specs/qg91-machine-heads`: the page picks its head.
    "pick_head",
];

/// Whether a command is about the document and not about its objects: the objects only follow the
/// page (a resize or a fit moves them to keep their place on it), so the maker sees no object
/// changed, and a row lists none.
#[must_use]
pub fn is_document_level_label(label: &str) -> bool {
    DOCUMENT_LEVEL_LABELS.contains(&label)
}

/// Who took the step back as a whole with an object undo, if anybody did. A Replace step is taken
/// back whole by one object undo; any other step only when every object it touched was.
fn undone_by(index: &StepIndex, step: StepRef, touched: &Touched, me: u64) -> Option<Author> {
    let mut marks: Vec<_> = index
        .marks_on(step)
        .iter()
        .filter(|mark| index.status(mark.by) == Status::Applied)
        .filter_map(|mark| Some((index.position(mark.by)?, *mark)))
        .collect();
    marks.sort_unstable_by_key(|(position, _)| *position);
    let latest_undo = |objects: Option<loro::TreeID>| {
        marks
            .iter()
            .rev()
            .find(|(_, mark)| objects.is_none() || mark.object == objects)
            .filter(|(_, mark)| !mark.redo)
            .map(|(_, mark)| mark.by)
    };
    let by = if kind_of_touched(touched) == StepKind::Replace {
        latest_undo(None)?
    } else {
        let mut nodes = touched.nodes().peekable();
        nodes.peek()?;
        nodes
            .map(|node| latest_undo(Some(node)))
            .collect::<Option<Vec<_>>>()?
            .into_iter()
            .next()?
    };
    Some(if by.peer() == me {
        Author::You
    } else {
        Author::Earlier
    })
}

/// The kind of a step: from what it touched, except the wipe of one object's history, which
/// changes no object (`specs/0041-object-history` criterion 30).
pub(super) fn kind_of_step(label: &str, touched: &Touched) -> StepKind {
    if label == super::step_header::LABEL_WIPE_OBJECT {
        StepKind::Document
    } else {
        kind_of_touched(touched)
    }
}

/// The kind of a step from what it touched.
pub(super) fn kind_of_touched(touched: &Touched) -> StepKind {
    let created = !touched.created.is_empty();
    let deleted = !touched.deleted.is_empty();
    let moved = !touched.moved.is_empty();
    let changed = !touched.changed.is_empty();
    match (created, deleted, moved, changed) {
        (true, true, _, _) | (_, _, true, _) => StepKind::Replace,
        (true, false, false, _) => StepKind::Create,
        (false, true, false, _) => StepKind::Delete,
        (false, false, false, true) => StepKind::Change,
        (false, false, false, false) => StepKind::Document,
    }
}

impl Document {
    /// The number of steps in the history: every step of every peer, not the undo and redo
    /// commits and not a new document's setup.
    #[must_use]
    pub fn history_len(&self) -> usize {
        let doc = self.loro();
        self.assert_outside_batch();
        doc.commit();
        let mut index = self.step_index.borrow_mut();
        index.extend(doc);
        index.steps().filter(|step| is_row(step)).count()
    }

    /// The objects `step` touched (created, deleted, changed), for the hover link of a row.
    #[must_use]
    pub fn touched_objects(&self, step: StepRef) -> Vec<NodeId> {
        let doc = self.loro();
        self.assert_outside_batch();
        doc.commit();
        self.container_index.borrow_mut().extend(doc);
        let Some(log) = super::step_log::find_step(doc, step) else {
            return Vec::new();
        };
        let changes = doc.export_json_in_id_span(log.span());
        let touched = self.container_index.borrow().touched(doc, &changes);
        touched
            .created
            .iter()
            .chain(&touched.deleted)
            .chain(&touched.changed)
            .map(|id| NodeId::from_parts(id.peer, id.counter))
            .collect()
    }

    /// The nodes `step` created: a subset of [`Document::touched_objects`]. The Object history's
    /// wipe counts a layer the step created with the object (the Initial Layer of
    /// `specs/0050-layers-and-objects-panel` criterion 35) as part of that object's own step.
    #[must_use]
    pub fn created_objects(&self, step: StepRef) -> Vec<NodeId> {
        let doc = self.loro();
        self.assert_outside_batch();
        doc.commit();
        self.container_index.borrow_mut().extend(doc);
        let Some(log) = super::step_log::find_step(doc, step) else {
            return Vec::new();
        };
        let changes = doc.export_json_in_id_span(log.span());
        let touched = self.container_index.borrow().touched(doc, &changes);
        touched
            .created
            .iter()
            .map(|id| NodeId::from_parts(id.peer, id.counter))
            .collect()
    }

    /// The shown id of the newest step that is in effect: what the pinned "Now" row names.
    #[must_use]
    pub fn history_newest_applied_id(&self) -> Option<String> {
        let doc = self.loro();
        self.assert_outside_batch();
        doc.commit();
        let mut index = self.step_index.borrow_mut();
        index.extend(doc);
        index.ensure_shown();
        let newest = index
            .steps()
            .rev()
            .filter(|step| is_row(step))
            .find(|step| index.status(step.step) == Status::Applied)?
            .step;
        index.shown().get(&newest).cloned()
    }

    /// The shown id of `step` (`specs/0020-undo-redo` criterion 33), for a step that is a row.
    #[must_use]
    pub fn history_shown_id(&self, step: StepRef) -> Option<String> {
        let doc = self.loro();
        self.assert_outside_batch();
        doc.commit();
        let mut index = self.step_index.borrow_mut();
        index.extend(doc);
        index.ensure_shown();
        index.shown().get(&step).cloned()
    }

    /// The branches of the global history, newest first (`specs/0042-history-branches` criteria 1
    /// to 3, 5). Each peer's branches come from that peer's own take-backs; row indices count like
    /// [`Document::history_page`].
    #[must_use]
    pub fn history_branches(&self) -> Vec<HistoryBranch> {
        let doc = self.loro();
        self.assert_outside_batch();
        doc.commit();
        let mut index = self.step_index.borrow_mut();
        index.extend(doc);
        let list: Vec<Listed> = index
            .steps()
            .filter(|step| is_row(step))
            .map(|log| Listed {
                step: log.step,
                position: index.position(log.step).unwrap_or_default(),
                mark: index.branch_of(log.step),
            })
            .collect();
        derive(&list, |step| index.position(step))
    }

    /// `count` rows of the history from the `start`-th newest, newest first.
    #[must_use]
    pub fn history_page(&self, start: usize, count: usize) -> Vec<HistoryRow> {
        let doc = self.loro();
        self.assert_outside_batch();
        doc.commit();
        self.container_index.borrow_mut().extend(doc);
        let mut guard = self.step_index.borrow_mut();
        guard.extend(doc);
        guard.ensure_shown();
        let index = &*guard;
        let shown = index.shown();
        let me = doc.peer_id();
        let chunk: Vec<_> = index
            .steps()
            .rev()
            .filter(|step| is_row(step))
            .skip(start)
            .take(count)
            .cloned()
            .collect();
        let containers = self.container_index.borrow();
        chunk
            .into_iter()
            .map(|log| {
                let changes = doc.export_json_in_id_span(log.span());
                let touched = containers.touched(doc, &changes);
                let objects = touched
                    .created
                    .iter()
                    .map(|id| (id, Role::Created))
                    .chain(touched.deleted.iter().map(|id| (id, Role::Deleted)))
                    .chain(touched.changed.iter().map(|id| (id, Role::Changed)))
                    .map(|(id, role)| TouchedObject {
                        id: NodeId::from_parts(id.peer, id.counter),
                        shape: kind_of(doc, *id),
                        role,
                    })
                    .collect();
                let document_level = is_document_level_label(&log.label);
                let objects = if document_level { Vec::new() } else { objects };
                HistoryRow {
                    step: log.step,
                    shown_id: shown.get(&log.step).cloned().unwrap_or_default(),
                    label: log.label.clone(),
                    author: if log.step.peer() == me {
                        Author::You
                    } else {
                        Author::Earlier
                    },
                    peer: log.step.peer(),
                    time: log.header.as_ref().map_or(Timestamp::UNKNOWN, |h| h.time),
                    kind: if document_level {
                        StepKind::Document
                    } else {
                        kind_of_step(&log.label, &touched)
                    },
                    objects,
                    status: index.status(log.step),
                    reverts: log.header.as_ref().and_then(|header| {
                        let (key, redo) = match header.label.as_str() {
                            LABEL_OBJECT_UNDO => (KEY_OBJECT_UNDONE, false),
                            LABEL_OBJECT_REDO => (KEY_OBJECT_REDONE, true),
                            _ => return None,
                        };
                        let step = StepRef::decode(header.extra_value(key)?)?;
                        Some(RowRevert {
                            step,
                            shown_id: shown.get(&step).cloned().unwrap_or_default(),
                            label: index.get(step).map(|t| t.label.clone()).unwrap_or_default(),
                            redo,
                        })
                    }),
                    undone_by: if index.status(log.step) == Status::Applied {
                        undone_by(index, log.step, &touched, me)
                    } else {
                        None
                    },
                    version: version_of(log.header.as_ref(), index),
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kind_follows_what_the_step_did() {
        let id = loro::TreeID::new(1, 1);
        let with = |created: bool, deleted: bool, moved: bool, changed: bool| Touched {
            created: if created { vec![id] } else { vec![] },
            deleted: if deleted { vec![id] } else { vec![] },
            moved: if moved { vec![id] } else { vec![] },
            changed: if changed { vec![id] } else { vec![] },
            root: false,
            keys: std::collections::BTreeMap::new(),
        };
        assert_eq!(
            kind_of_touched(&with(true, false, false, false)),
            StepKind::Create
        );
        assert_eq!(
            kind_of_touched(&with(false, true, false, false)),
            StepKind::Delete
        );
        assert_eq!(
            kind_of_touched(&with(true, true, false, false)),
            StepKind::Replace
        );
        assert_eq!(
            kind_of_touched(&with(false, false, true, false)),
            StepKind::Replace
        );
        assert_eq!(
            kind_of_touched(&with(false, false, false, true)),
            StepKind::Change
        );
        assert_eq!(
            kind_of_touched(&with(false, false, false, false)),
            StepKind::Document
        );
    }

    #[test]
    fn adjacent_commits_with_one_label_of_an_old_file_are_one_row() {
        // A document written the way earlier builds wrote: plain labels, no header, and the root
        // setup riding in the first commit.
        let loro = loro::LoroDoc::new();
        loro.set_peer_id(7).unwrap();
        loro.get_map("root").insert("format_version", 9).unwrap();
        loro.commit_with(loro::CommitOptions::new().commit_msg("create_rect"));
        loro.get_map("root").insert("size_width_mm", 100.0).unwrap();
        loro.commit_with(loro::CommitOptions::new().commit_msg("create_rect"));
        loro.get_map("root")
            .insert("size_height_mm", 100.0)
            .unwrap();
        loro.commit_with(loro::CommitOptions::new().commit_msg("something_new"));
        let snapshot = loro.export(loro::ExportMode::Snapshot).unwrap();
        let document = Document::from_loro_snapshot(1, &snapshot).unwrap();
        let rows = document.history_page(0, document.history_len());
        assert_eq!(
            rows.len(),
            2,
            "the two adjacent create_rect commits are one row"
        );
        assert_eq!(rows[0].label, "something_new");
        assert_eq!(rows[1].label, "create_rect");
    }
}
