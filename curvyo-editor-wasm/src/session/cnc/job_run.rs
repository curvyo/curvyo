//! A CNC page's run (`specs/0161-cnc-output` criteria 32, 70, `0159` criterion 55): its moves
//! with the planner's time, held between views while its effects hold, from the cut cache.

use std::sync::{Arc, OnceLock};

use curvyo_cnc_core::{
    CncJob, CncValues, FeedMmMin, JobOperation, MoveKind, OpKind, OperationLoops, build_job,
    job_from_loops, outside_work_area, placed_text,
};
use curvyo_connector_core::virtual_grbl::Seconds;
use curvyo_document_core::{DocumentSize, NodeId};

use super::super::Session;
use super::super::operations::family_effects::PlacedEffect;
use super::CncPage;
use super::effect::CutEffect;
use super::job::grbl_settings;
use super::pass_job::UnitAt;

/// What the views read off a run's moves, each read once per run: the moves are many (about
/// 830,000 for 1,000 Profile items, `specs/0161-cnc-output` criterion 32 (b)).
#[derive(Debug, Default)]
pub(in crate::session) struct RunFacts {
    /// The operations leaving the work area of the page size it was read for (criterion 10).
    pub(super) outside: OnceLock<(DocumentSize, Vec<usize>)>,
    /// The cutting and the rapid lengths.
    pub(super) lengths: OnceLock<(f64, f64)>,
    /// Per operation of the job, the planner's seconds of its cutting moves.
    pub(super) seconds: OnceLock<Vec<f64>>,
}

impl RunFacts {
    /// The operations of `job` with a move outside a work area of `size`.
    pub(super) fn outside(&self, job: &CncJob, size: DocumentSize) -> Vec<usize> {
        let (read_for, ops) = self
            .outside
            .get_or_init(|| (size, outside_work_area(job, size)));
        if *read_for == size {
            ops.clone()
        } else {
            outside_work_area(job, size)
        }
    }
}

/// A CNC job's moves with the planner's time, held between views while its effects hold
/// (`held_job.rs`).
#[derive(Debug, Clone)]
pub(in crate::session) struct CncRun {
    pub(super) job: Arc<CncJob>,
    pub(super) total: Seconds,
    pub(super) move_end: Arc<[f64]>,
    pub(super) facts: Arc<RunFacts>,
}

/// What a CNC run is assembled from beside its effects: the page and its name, per running
/// operation its list index, numbers, tool and items' leaves, and the machine's numbers.
pub(in crate::session) type CncRunParams = (
    NodeId,
    String,
    Vec<(usize, JobOperationNumbers, Vec<usize>)>,
    CncValues,
    curvyo_document_core::Length,
    // The machine's tool table as the numbering reads it: a pushed table rebuilds the job.
    crate::session::machines::Numbering,
);

/// An operation's numbers and tool as the job reads them.
pub(in crate::session) type JobOperationNumbers =
    (curvyo_cnc_core::OperationSettings, curvyo_cnc_core::Tool);

impl Session {
    /// The run of `operations` (at `list_index` in the page's list) from the cut cache: the held
    /// one while every item's cut and every number holds (`0159` criterion 55).
    pub(super) fn cnc_run_from_cache(
        &self,
        page: &CncPage,
        (operations, list_index, units): (&[JobOperation], &[usize], &[Option<UnitAt>]),
        placed: &mut [Option<String>],
    ) -> Arc<CncRun> {
        let height = page.page.size.height;
        let safe = page.copy.values.safe_height;
        let Some(checked) = self.cnc_effects(page, None) else {
            return Arc::new(self.cnc_run(build_job(operations, height, safe), page));
        };
        for (op, &list) in operations.iter().zip(list_index) {
            let per_path: Vec<usize> = checked.ops[list]
                .iter()
                .flat_map(|p| p.effect.placed.iter().copied())
                .collect();
            if op.settings.kind == OpKind::Profile && !per_path.is_empty() {
                placed[list] = placed_text(op.settings.tab_count, &per_path);
            }
        }
        // The placed effects each job operation runs: all of its list operation's, or one item's.
        let placed_of = |list: usize, unit: Option<UnitAt>| -> Vec<&PlacedEffect<CutEffect>> {
            let all = checked.ops[list].iter();
            match unit.and_then(|u| u.1) {
                Some(item) => all.skip(item).take(1).collect(),
                None => all.collect(),
            }
        };
        let params: CncRunParams = (
            page.id,
            page.page.name.clone(),
            operations
                .iter()
                .zip(list_index)
                .zip(units)
                .map(|((op, &list), &unit)| {
                    let leaves = placed_of(list, unit).iter().map(|p| p.leaf).collect();
                    (list, (op.settings.clone(), op.tool.clone()), leaves)
                })
                .collect(),
            page.copy.values.clone(),
            height,
            self.tool_numbering(page.copy.id.as_deref()),
        );
        let effects = list_index
            .iter()
            .zip(units)
            .flat_map(|(&list, &unit)| {
                placed_of(list, unit)
                    .into_iter()
                    .map(|p| Arc::clone(&p.effect))
            })
            .collect();
        // A Material pick or a feed edit moves no path: the held moves take the new feeds and
        // only the time is planned again (CN25, criterion 70 (b)).
        let patch = |held: &CncRun| self.cnc_run(refed(&held.job, operations), page);
        self.manufacturing
            .effects
            .cnc_run
            .job_patched(params, effects, same_paths, patch, || {
                let items: Vec<Vec<&curvyo_cnc_core::ItemLoops>> = list_index
                    .iter()
                    .zip(units)
                    .map(|(&list, &unit)| {
                        placed_of(list, unit)
                            .into_iter()
                            .filter_map(|p| match unit {
                                Some((u, _)) => p.effect.unit_loops.get(u),
                                None => Some(&p.effect.loops),
                            })
                            .collect()
                    })
                    .collect();
                let ops: Vec<OperationLoops<'_>> = operations
                    .iter()
                    .zip(&items)
                    .map(|(op, items)| OperationLoops {
                        settings: &op.settings,
                        tool: &op.tool,
                        items,
                    })
                    .collect();
                let fits = &mut self.manufacturing.effects.cnc_fits.borrow_mut();
                self.cnc_run(job_from_loops(&ops, height, safe, fits), page)
            })
    }

    /// The run of `job` on `page`: the planner's time of its moves and when each ends, each
    /// operation's plan held while its moves hold (`plan.rs`).
    pub(super) fn cnc_run(&self, job: CncJob, page: &CncPage) -> CncRun {
        let job = Arc::new(self.cnc_numbered(job, page));
        let (total, move_end) = self
            .manufacturing
            .effects
            .cnc_plans
            .time(&job, &grbl_settings(&page.copy.values));
        CncRun {
            job,
            total: Seconds::new(total),
            move_end,
            facts: Arc::default(),
        }
    }
}

/// Whether operation numbers `next` move the same paths as `held`: equal but for the feeds,
/// the spindle speed, the safe-range position, the tool's name and its material rows (a row's step-down reaches the job
/// through the tool's own).
fn same_numbers(held: &JobOperationNumbers, next: &JobOperationNumbers) -> bool {
    let (mut settings, mut tool) = next.clone();
    settings.feed = held.0.feed;
    settings.plunge = held.0.plunge;
    settings.rpm = held.0.rpm;
    settings.safe_range = held.0.safe_range;
    tool.feed = held.1.feed;
    tool.plunge = held.1.plunge;
    tool.rpm = held.1.rpm;
    tool.named.clone_from(&held.1.named);
    tool.feeds.clone_from(&held.1.feeds);
    (settings, tool) == *held
}

/// Whether the runs of `held` and `next` have the same moves: the same page, machine and items,
/// each operation's numbers equal but for its feeds and spindle speed.
fn same_paths(held: &CncRunParams, next: &CncRunParams) -> bool {
    held.0 == next.0
        && held.1 == next.1
        && held.3 == next.3
        && held.4 == next.4
        && held.2.len() == next.2.len()
        && held
            .2
            .iter()
            .zip(&next.2)
            .all(|(a, b)| a.0 == b.0 && a.2 == b.2 && same_numbers(&a.1, &b.1))
}

/// `job` with each operation's cuts and plunges at the feeds of `operations`, the typed ones
/// over the tool's.
fn refed(job: &CncJob, operations: &[JobOperation]) -> CncJob {
    let feeds: Vec<(FeedMmMin, FeedMmMin)> = operations
        .iter()
        .map(|op| {
            let s = &op.settings;
            (
                s.feed.unwrap_or(op.tool.feed),
                s.plunge.unwrap_or(op.tool.plunge),
            )
        })
        .collect();
    let mut moves = job.moves.clone();
    for m in &mut moves {
        if let Some(&(cut, plunge)) = feeds.get(m.operation) {
            m.feed = match m.kind {
                MoveKind::Rapid => None,
                MoveKind::Plunge | MoveKind::Ramp | MoveKind::Mark => Some(plunge),
                MoveKind::Cut => Some(cut),
            };
        }
    }
    // The runs start where they started; each takes its operation's tool as it reads now.
    let runs = job
        .runs
        .iter()
        .map(|run| {
            let mut run = run.clone();
            if let Some(op) = operations.get(run.operation) {
                run.tool.clone_from(&op.tool);
            }
            run
        })
        .collect();
    CncJob {
        moves,
        reports: job.reports.clone(),
        runs,
        drills: job.drills.clone(),
        speeds: operations.iter().map(|op| op.tool.rpm).collect(),
        marks: job.marks,
    }
}
