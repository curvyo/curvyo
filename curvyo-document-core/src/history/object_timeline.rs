//! The timeline of one object: the steps that touched it, the rows it inherited from the object it
//! was copied from, what its history was cut at, and which step an object undo or redo would act
//! on (`specs/0041-object-history` criteria 1, 8, 11, 24 to 26, 30, 41).
//!
//! Nothing here is stored. The entries are read from the per-object index; the floor comes from
//! the object's wipe step; the inherited entries are the source's entries in the causal past of the
//! version at the copy. Which step is the latest applied one comes from the stack machine of
//! `0020`, run over the entries oldest first with the object undo and redo marks as events.

use std::collections::HashMap;

use loro::{LoroDoc, TreeID, VersionVector};

use super::lineage::{clone_origin, decode_node};
use super::object_index::ObjectIndex;
use super::rows::is_document_level_label;
use super::stack_machine::{BranchMark, Event, StackMachine, Status};
use super::step_header::{
    KEY_OBJECT, KEY_OBJECT_REDONE, KEY_OBJECT_UNDONE, LABEL_ALIGN_FIXTURE_SETS,
    LABEL_MARK_TEST_GRID_LASERED, LABEL_MIGRATE_FORMAT, LABEL_NEW_DOCUMENT, LABEL_OBJECT_REDO,
    LABEL_OBJECT_UNDO, LABEL_PROJECT_COLOURS, LABEL_REDO, LABEL_REFRESH_MATERIAL_NUMBERS,
    LABEL_UNDO, LABEL_WIPE, LABEL_WIPE_OBJECT,
};
use super::step_id::StepRef;
use super::step_index::{Position, StepIndex};

/// How many copies of copies the lineage follows: a guard against a damaged file, not a limit a
/// maker meets.
const MAX_LINEAGE_DEPTH: usize = 64;

/// What an entry of a timeline is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EntryClass {
    /// A step an interaction made.
    Do,
    /// An object undo or redo of the step `target`.
    Reverts {
        /// The step it took back or applied again.
        target: StepRef,
        /// Whether it is a redo.
        redo: bool,
    },
    /// The wipe of this object's history: the floor.
    Floor,
}

/// One step in a timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Entry {
    pub step: StepRef,
    pub class: EntryClass,
    /// The object whose own timeline the step belongs to, for a step inherited from the object a
    /// copy was made from; `None` for the object's own steps.
    pub from: Option<TreeID>,
}

/// What reads the three indexes; the indexes must be current.
pub(crate) struct Reader<'a> {
    pub doc: &'a LoroDoc,
    pub steps: &'a StepIndex,
    pub objects: &'a ObjectIndex,
}

/// The entries of one object, oldest first, and the stacks they tell.
pub(crate) struct Timeline {
    pub entries: Vec<Entry>,
    machine: StackMachine,
    /// The object undo that took a step back, by the step.
    undone_by: HashMap<StepRef, StepRef>,
    /// The step that made the object, which is no target of an object undo when the object has
    /// inherited rows to go back into.
    creation_skipped: Option<StepRef>,
}

/// The entries an object undo and an object redo would act on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Targets {
    pub undo: Option<Entry>,
    /// How many steps an object undo could take back, the first one included.
    pub undo_candidates: usize,
    pub redo: Option<Entry>,
    /// The object undo that took the redo target back.
    pub redo_mark: Option<StepRef>,
}

impl Reader<'_> {
    /// The timeline of `id`: its own entries after its floor, with the entries it inherited
    /// before them.
    pub(crate) fn timeline(&self, id: TreeID) -> Timeline {
        let entries = self.entries_of(id, None, 0);
        let inherited = entries.iter().any(|entry| entry.from.is_some());
        let (machine, undone_by) = self.run(&entries);
        Timeline {
            entries,
            machine,
            undone_by,
            creation_skipped: inherited
                .then(|| self.steps.step_at(id.peer, id.counter))
                .flatten(),
        }
    }

    /// The entries of `id` visible at `within` (everything when `None`), oldest first, preceded by
    /// the inherited ones unless the object's history was wiped.
    fn entries_of(&self, id: TreeID, within: Option<&VersionVector>, depth: usize) -> Vec<Entry> {
        let (own, wiped) = self.own_entries(id, within);
        let mut out = Vec::new();
        if !wiped
            && depth < MAX_LINEAGE_DEPTH
            && let Some((source, version)) = clone_origin(self.doc, id)
            && let Some(vv) = self.doc.frontiers_to_vv(&version)
        {
            out = self.entries_of(source, Some(&vv), depth + 1);
        }
        out.extend(own.into_iter().map(|mut entry| {
            if depth > 0 {
                entry.from = Some(id);
            }
            entry
        }));
        out
    }

    /// The steps that touched `id` at `within`, oldest first, after the object's floor. The flag
    /// says a floor cut the history.
    fn own_entries(&self, id: TreeID, within: Option<&VersionVector>) -> (Vec<Entry>, bool) {
        let mut listed: Vec<(Position, StepRef)> = self
            .objects
            .steps_of(id)
            .iter()
            .filter_map(|step| Some((self.steps.position(*step)?, *step)))
            .collect();
        listed.sort_unstable();
        listed.dedup();
        let seen_in = |vv: &VersionVector, step: StepRef| {
            self.steps
                .get(step)
                .is_some_and(|log| vv.get(&step.peer()).is_some_and(|end| *end >= log.end))
        };
        if let Some(vv) = within {
            listed.retain(|(_, step)| seen_in(vv, *step));
            // Inherited rows follow the path that led to the version: a step its author had taken
            // back by then is on another branch (`specs/0042-history-branches` criterion 23).
            let mut machines: HashMap<u64, StackMachine> = HashMap::new();
            listed.retain(|(_, step)| {
                machines
                    .entry(step.peer())
                    .or_insert_with(|| self.steps.machine_within(step.peer(), vv))
                    .status(*step)
                    == Status::Applied
            });
        }
        let mut entries: Vec<Entry> = listed
            .iter()
            .filter_map(|(_, step)| {
                Some(Entry {
                    step: *step,
                    class: self.class_of(*step, id)?,
                    from: None,
                })
            })
            .collect();
        // Every wipe hides what lies in its causal past: with two concurrent wipes the steps either
        // of them hid stay hidden after the merge.
        let floors: Vec<VersionVector> = entries
            .iter()
            .filter(|entry| entry.class == EntryClass::Floor)
            .filter_map(|entry| self.steps.get(entry.step))
            .filter_map(|log| self.doc.frontiers_to_vv(&log.before))
            .collect();
        entries.retain(|entry| !floors.iter().any(|floor| seen_in(floor, entry.step)));
        (entries, !floors.is_empty())
    }

    /// What a step is in the timeline of `id`; `None` for a step that is no row of it.
    fn class_of(&self, step: StepRef, id: TreeID) -> Option<EntryClass> {
        let log = self.steps.get(step)?;
        let Some(header) = &log.header else {
            return Some(EntryClass::Do);
        };
        let target = |key: &str| header.extra_value(key).and_then(StepRef::decode);
        match header.label.as_str() {
            LABEL_NEW_DOCUMENT
            | LABEL_MIGRATE_FORMAT
            | LABEL_REFRESH_MATERIAL_NUMBERS
            | LABEL_ALIGN_FIXTURE_SETS
            | LABEL_MARK_TEST_GRID_LASERED
            | LABEL_PROJECT_COLOURS
            | LABEL_UNDO
            | LABEL_REDO
            | LABEL_WIPE => None,
            label if is_document_level_label(label) => None,
            LABEL_OBJECT_UNDO => Some(EntryClass::Reverts {
                target: target(KEY_OBJECT_UNDONE)?,
                redo: false,
            }),
            LABEL_OBJECT_REDO => Some(EntryClass::Reverts {
                target: target(KEY_OBJECT_REDONE)?,
                redo: true,
            }),
            LABEL_WIPE_OBJECT => (header.extra_value(KEY_OBJECT).and_then(decode_node) == Some(id))
                .then_some(EntryClass::Floor),
            _ => Some(EntryClass::Do),
        }
    }

    /// Runs the stack machine over `entries`: an ordinary step is done, an object undo or redo that
    /// is itself in effect takes its target back or brings it again.
    fn run(&self, entries: &[Entry]) -> (StackMachine, HashMap<StepRef, StepRef>) {
        let mut machine = StackMachine::new(usize::MAX);
        let mut undone_by = HashMap::new();
        for entry in entries {
            match entry.class {
                EntryClass::Do => machine.apply(Event::Do(entry.step)),
                EntryClass::Reverts { target, redo }
                    if self.steps.status(entry.step) == Status::Applied =>
                {
                    if redo {
                        machine.apply(Event::Redo(target));
                        undone_by.remove(&target);
                    } else {
                        machine.apply(Event::Undo(target));
                        undone_by.insert(target, entry.step);
                    }
                }
                EntryClass::Reverts { .. } | EntryClass::Floor => {}
            }
        }
        (machine, undone_by)
    }
}

impl Timeline {
    /// How an entry stands: applied, taken back by its author's undo, or by an object undo.
    pub(crate) fn status(&self, entry: &Entry, steps: &StepIndex) -> TimelineStatus {
        match steps.status(entry.step) {
            Status::OnBranch => return TimelineStatus::OnBranch,
            Status::Undone => return TimelineStatus::Undone,
            Status::Applied => {}
        }
        match entry.class {
            EntryClass::Do => match self.machine.status(entry.step) {
                Status::Applied => TimelineStatus::Applied,
                Status::OnBranch => TimelineStatus::OnBranch,
                Status::Undone => self
                    .undone_by
                    .get(&entry.step)
                    .map_or(TimelineStatus::Undone, |by| TimelineStatus::UndoneBy(*by)),
            },
            _ => TimelineStatus::Applied,
        }
    }

    /// The branch an entry is on: the one its author's Ctrl+Z and next step left it on, else the
    /// one an object undo and the object's next step left it on (`specs/0042-history-branches`
    /// criterion 1).
    pub(crate) fn branch_mark(&self, entry: &Entry, steps: &StepIndex) -> Option<BranchMark> {
        match steps.status(entry.step) {
            Status::OnBranch => steps.branch_of(entry.step),
            Status::Undone => None,
            Status::Applied => match entry.class {
                EntryClass::Do => self.machine.branch_of(entry.step),
                _ => None,
            },
        }
    }

    /// The steps an object undo may take back, newest first: the applied steps on the stack,
    /// without the creation step of a copy that has inherited rows to go back into.
    pub(crate) fn undo_candidates(&self, steps: &StepIndex) -> Vec<Entry> {
        self.machine
            .undo_stack()
            .iter()
            .rev()
            .filter(|step| {
                steps.status(**step) == Status::Applied && Some(**step) != self.creation_skipped
            })
            .filter_map(|step| self.entries.iter().rev().find(|e| e.step == *step).copied())
            // The step that made the original (or an ancestor) is the start of the lineage:
            // taking it back would remove the copy, which only Ctrl+Z does.
            .filter(|entry| {
                entry
                    .from
                    .is_none_or(|from| steps.step_at(from.peer, from.counter) != Some(entry.step))
            })
            .collect()
    }

    /// The steps an object undo and an object redo would act on now.
    pub(crate) fn targets(&self, steps: &StepIndex) -> Targets {
        let applied = |step: &StepRef| steps.status(*step) == Status::Applied;
        let candidates = self.undo_candidates(steps);
        let redo = self
            .machine
            .top_redo()
            .filter(applied)
            .and_then(|step| self.entries.iter().rev().find(|e| e.step == step).copied());
        let redo_mark = redo.and_then(|entry| self.undone_by.get(&entry.step).copied());
        Targets {
            undo: candidates.first().copied(),
            undo_candidates: candidates.len(),
            redo,
            redo_mark,
        }
    }
}

/// How a row of a timeline stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TimelineStatus {
    /// In effect.
    Applied,
    /// Taken back by its author's Ctrl+Z, or by an object undo nobody is named for.
    Undone,
    /// Taken back and then left by a newer step (`specs/0042-history-branches`).
    OnBranch,
    /// Taken back by this object undo.
    UndoneBy(StepRef),
}
