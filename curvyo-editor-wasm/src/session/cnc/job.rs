//! The job of the active CNC page (`specs/0161-cnc-output` criteria 4 to 12, 18, 37 to 40,
//! `adrs.md` CN5, CN8): each operation's items from the output page's leaf index, the cnc-core
//! moves built from them with the planner's time, and the checks that block Export. Only
//! Export and Send write G-code (`export.rs`).

use std::sync::{Arc, OnceLock};

use curvyo_cnc_core::{
    CncJob, CncValues, FeedMmMin, ItemOutline, JobOperation, MoveKind, OpKind, OperationLoops,
    OwnMillTabs, build_job, job_from_loops, outside_page, outside_work_area, placed_text,
};
use curvyo_connector_core::virtual_grbl::{GrblSettings, Seconds};
use curvyo_document_core::{DocumentSize, NodeId};
use curvyo_laser_core::job::LeafGeometry;

use super::super::Session;
use super::super::operations::family_effects::{PlacedEffect, family_members};
use super::CncPage;
use super::effect::CutEffect;
use super::pass_job::{JobLists, UnitAt, first_each};

/// A Face of the work area holds no items: the page rectangle is its one item.
fn work_area_item_of(
    page: &CncPage,
    op: &curvyo_document_core::OperationSnapshot,
) -> Option<Vec<ItemOutline>> {
    (CncPage::kind_of(op) == Some(OpKind::Face)
        && page.settings_of(op).0.flat.area == curvyo_cnc_core::Area::WorkArea)
        .then(|| curvyo_cnc_core::work_area_item(page.page.size))
}

/// The nodes of `items` outside `size` added to `outside` (criterion 10).
fn outside_nodes(
    items: &[Vec<ItemOutline>],
    nodes: &[Option<NodeId>],
    size: DocumentSize,
    outside: &mut Vec<NodeId>,
) {
    for (item, node) in items.iter().zip(nodes) {
        if let Some(node) = node
            && outside_page(item, size)
            && !outside.contains(node)
        {
            outside.push(*node);
        }
    }
}

/// How many items have a damaged own-tabs register.
fn damaged_tabs(own_tabs: &[OwnMillTabs]) -> usize {
    own_tabs
        .iter()
        .filter(|t| matches!(t, OwnMillTabs::Damaged))
        .count()
}

/// The job of a CNC page and what its checks read.
pub(in crate::session) struct CncJobView {
    /// How many stored numbers of its operations read as their default.
    pub(in crate::session) damaged: usize,
    /// The moves.
    pub(in crate::session) job: Arc<CncJob>,
    /// The planner's time of the job (criterion 18); zero for Export, which reads no time.
    pub(in crate::session) total: Seconds,
    /// When each move of the job ends, in seconds of the planner's time.
    pub(in crate::session) move_end: Arc<[f64]>,
    /// What the views read off the moves, each once per run.
    facts: Arc<RunFacts>,
    /// For each operation of the job, its index in the page's list.
    pub(in crate::session) list_index: Vec<usize>,
    /// For each operation of the job, its kind.
    pub(in crate::session) kinds: Vec<OpKind>,
    /// For each operation of the job, its tool's id.
    pub(in crate::session) tool_ids: Vec<String>,
    /// For each operation of the job, its items' nodes (what a check selects).
    pub(in crate::session) item_nodes: Vec<Vec<Option<NodeId>>>,
    /// For each operation of the job, the name of the pass it runs: "Pocket 1, Edge"
    /// (criterion 154); `None` for an operation run whole.
    pub(in crate::session) labels: Vec<Option<String>>,
    /// How many items each operation of the list holds.
    pub(in crate::session) counts: Vec<usize>,
    /// The items outside the page, the machine's work area (criterion 10).
    pub(in crate::session) outside_page: Vec<NodeId>,
    /// List operations whose toolpath leaves the work area (criterion 10).
    pub(in crate::session) outside_area: Vec<usize>,
    /// List operations of a kind without a tool it takes: a V-carve on a page without a V-bit.
    pub(in crate::session) no_tool: Vec<usize>,
    /// For each operation of the list, a Profile's "Placed: 3 per path" while fewer tabs fit.
    pub(in crate::session) placed: Vec<Option<String>>,
    /// List operations whose Depth passes the stock's allowance, with how far they cut into
    /// the bed (criterion 126).
    pub(in crate::session) into_bed: Vec<(usize, f64)>,
    /// List operations with a cutting move outside the stock (criterion 127).
    pub(in crate::session) outside_stock: Vec<usize>,
}

impl CncJobView {
    /// Whether nothing is milled.
    pub(in crate::session) fn is_empty(&self) -> bool {
        self.job.is_empty()
    }

    /// Whether a check blocks Export.
    pub(in crate::session) fn blocked(&self) -> bool {
        self.is_empty()
            || !self.outside_page.is_empty()
            || !self.outside_area.is_empty()
            || !self.no_tool.is_empty()
            || !self.into_bed.is_empty()
            || self.job.reports.iter().any(|r| r.too_narrow > 0)
    }

    /// The cutting (plunges included) and the rapid lengths in mm.
    pub(in crate::session) fn lengths(&self) -> (f64, f64) {
        *self.facts.lengths.get_or_init(|| self.job.lengths())
    }

    /// The planner's seconds of the cutting moves of job operation `op` (passes, not the
    /// rapids between them); zero for a job without time.
    pub(in crate::session) fn operation_seconds(&self, op: usize) -> f64 {
        let seconds = self.facts.seconds.get_or_init(|| {
            let mut seconds = vec![0.0; self.job.reports.len()];
            if self.move_end.len() != self.job.moves.len() {
                return seconds;
            }
            let mut start = 0.0;
            for (m, &end) in self.job.moves.iter().zip(self.move_end.iter()) {
                if m.pass > 0
                    && let Some(slot) = seconds.get_mut(m.operation)
                {
                    *slot += end - start;
                }
                start = end;
            }
            seconds
        });
        seconds.get(op).copied().unwrap_or(0.0)
    }
}

/// What the views read off a run's moves, each read once per run: the moves are many (about
/// 830,000 for 1,000 Profile items, `specs/0161-cnc-output` criterion 32 (b)).
#[derive(Debug, Default)]
pub(in crate::session) struct RunFacts {
    /// The operations leaving the work area of the page size it was read for (criterion 10).
    outside: OnceLock<(DocumentSize, Vec<usize>)>,
    /// The cutting and the rapid lengths.
    lengths: OnceLock<(f64, f64)>,
    /// Per operation of the job, the planner's seconds of its cutting moves.
    seconds: OnceLock<Vec<f64>>,
}

impl RunFacts {
    /// The operations of `job` with a move outside a work area of `size`.
    fn outside(&self, job: &CncJob, size: DocumentSize) -> Vec<usize> {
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
    job: Arc<CncJob>,
    total: Seconds,
    move_end: Arc<[f64]>,
    facts: Arc<RunFacts>,
}

/// What a CNC run is assembled from beside its effects: the page and its name, per running
/// operation its list index, numbers, tool and items' leaves, and the machine's numbers.
pub(in crate::session) type CncRunParams = (
    NodeId,
    String,
    Vec<(usize, JobOperationNumbers, Vec<usize>)>,
    CncValues,
    curvyo_document_core::Length,
);

/// An operation's numbers and tool as the job reads them.
pub(in crate::session) type JobOperationNumbers =
    (curvyo_cnc_core::OperationSettings, curvyo_cnc_core::Tool);

/// Where a CNC job's loops come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::session) enum CncBuild {
    /// From the cut cache: the Toolpath view, play and the checks (`0159` `adrs.md` OV6).
    Cached,
    /// From scratch, for the file.
    Export,
}

/// The `$` settings of a machine of `values`: the GRBL defaults with its rates, accelerations,
/// spindle and travel (the planner's machine, CN5).
pub(in crate::session) fn grbl_settings(values: &CncValues) -> GrblSettings {
    let mut s = GrblSettings::default();
    let travel = [
        values.work_area.width.as_mm(),
        values.work_area.height.as_mm(),
        values.z_travel.as_mm(),
    ];
    for (n, ((rate, accel), travel)) in
        (0_u16..).zip(values.max_rate.iter().zip(&values.acceleration).zip(travel))
    {
        let _ = s.set(110 + n, &rate.get().to_string());
        let _ = s.set(120 + n, &accel.get().to_string());
        let _ = s.set(130 + n, &travel.to_string());
    }
    let _ = s.set(30, &values.spindle_max.get().to_string());
    s
}

/// A leaf's outlines: a path's own outlines, nothing of an image.
pub(super) fn outlines_of(geometry: &LeafGeometry) -> Vec<ItemOutline> {
    match geometry {
        LeafGeometry::Outlines(outlines) | LeafGeometry::Gradient { outlines, .. } => outlines
            .iter()
            .map(|o| ItemOutline {
                anchors: o.anchors.clone(),
                closed: o.closed,
            })
            .collect(),
        LeafGeometry::Image { .. } => Vec::new(),
    }
}

impl Session {
    /// The items of operation `op` (the leaves at `members`) with their nodes and, on a Profile,
    /// their own tabs.
    fn cnc_items(
        &self,
        op: &curvyo_document_core::OperationSnapshot,
        members: &[usize],
        leaves: &[super::super::operations::index::IndexedLeaf],
        geometry: &[Option<LeafGeometry>],
    ) -> (Vec<Vec<ItemOutline>>, Vec<Option<NodeId>>, Vec<OwnMillTabs>) {
        let records = if CncPage::is_profile(op) {
            self.document.operation_tabs(op.id).unwrap_or_default()
        } else {
            std::collections::BTreeMap::new()
        };
        let mut items = Vec::new();
        let mut nodes = Vec::new();
        let mut own = Vec::new();
        for &index in members {
            let Some(g) = geometry[index].as_ref() else {
                continue;
            };
            let outlines = outlines_of(g);
            if outlines.is_empty() {
                continue;
            }
            items.push(outlines);
            nodes.push(super::super::output::select_id(&leaves[index]));
            own.push(if records.is_empty() {
                OwnMillTabs::Operation
            } else {
                super::tabs::own_tabs_of(&leaves[index], &op.members, &records, g)
            });
        }
        (items, nodes, own)
    }

    /// The job of `page`: its CNC operations with Output on in list order, each with the leaves
    /// it holds by the nearest rule (`0159` `adrs.md` OV2).
    pub(in crate::session) fn cnc_job(&self, page: &CncPage, source: CncBuild) -> CncJobView {
        let n = page.operations.len();
        let mut counts = vec![0; n];
        let mut lists = JobLists::default();
        let mut outside = Vec::new();
        let mut damaged = 0;
        if let Some(manufacturing) = self.document.manufacturing(page.id) {
            let leaves = self.output_leaves(&manufacturing);
            let geometry = self.leaf_geometries(&manufacturing, &leaves);
            let members = family_members(&page.operations, &leaves);
            for (list, (op, members)) in page.operations.iter().zip(&members).enumerate() {
                if CncPage::kind_of(op).is_none() {
                    continue;
                }
                let (mut items, mut nodes, mut own_tabs) =
                    self.cnc_items(op, members, &leaves, &geometry);
                counts[list] = items.len();
                if let Some(area) = work_area_item_of(page, op).filter(|_| items.is_empty()) {
                    (items, nodes, own_tabs) = (vec![area], vec![None], Vec::new());
                }
                if !op.output {
                    continue;
                }
                outside_nodes(&items, &nodes, page.page.size, &mut outside);
                let (settings, bad) = page.settings_of(op);
                // A damaged own-tabs register: the item runs nothing, with the notice.
                damaged += bad + damaged_tabs(&own_tabs);
                // Its numbers at its own safe-range position, a typed spindle speed over them.
                let tool = page.operation_numbers(&settings).tool;
                let units = page.units_of(&settings);
                let whole = JobOperation {
                    settings,
                    tool,
                    items,
                    own_tabs,
                };
                lists.push((list, &op.name), whole, nodes, &units, page.group_by_tool);
            }
        }
        if page.group_by_tool {
            lists.group_by_tool(&page.tool_order);
        }
        let JobLists {
            operations,
            list_index,
            item_nodes,
            unit_at,
            labels,
        } = lists;
        let mut placed = vec![None; n];
        let run = match source {
            CncBuild::Export => Arc::new(CncRun {
                job: Arc::new(build_job(
                    &operations,
                    page.page.size.height,
                    page.copy.values.safe_height,
                )),
                total: Seconds::default(),
                move_end: Arc::from([]),
                facts: Arc::default(),
            }),
            CncBuild::Cached => {
                self.cnc_run_from_cache(page, (&operations, &list_index, &unit_at), &mut placed)
            }
        };
        let CncRun {
            job,
            total,
            move_end,
            facts,
        } = (*run).clone();
        // A multi-pass Pocket runs as several job operations: each list operation is named once.
        let to_list =
            |ops: Vec<usize>| first_each(ops.into_iter().map(|i| list_index[i]).collect(), |l| *l);
        let (into_bed, outside_stock) = stock_checks(page, &operations, &list_index, &job);
        let into_bed = first_each(into_bed, |b| b.0);
        let outside_stock = first_each(outside_stock, |l| *l);
        CncJobView {
            into_bed,
            outside_stock,
            kinds: operations.iter().map(|op| op.settings.kind).collect(),
            tool_ids: operations.iter().map(|op| op.tool.id.clone()).collect(),
            item_nodes,
            labels,
            damaged,
            outside_area: to_list(facts.outside(&job, page.page.size)),
            no_tool: to_list(
                operations
                    .iter()
                    .enumerate()
                    .filter(|(_, op)| !op.settings.takes(op.tool.kind))
                    .map(|(i, _)| i)
                    .collect(),
            ),
            job,
            total,
            move_end,
            facts,
            list_index,
            counts,
            outside_page: outside,
            placed,
        }
    }

    /// The run of `operations` (at `list_index` in the page's list) from the cut cache: the held
    /// one while every item's cut and every number holds (`0159` criterion 55).
    fn cnc_run_from_cache(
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
    fn cnc_run(&self, job: CncJob, page: &CncPage) -> CncRun {
        let job = Arc::new(job);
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
                MoveKind::Plunge | MoveKind::Ramp => Some(plunge),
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
    }
}

/// The stock's checks of the job of `operations` (at `list_index` in the page's list): the
/// operations whose Depth passes its allowance with how far, and those cutting outside it
/// (criteria 126, 127). The stock only checks; the moves are the same with it.
fn stock_checks(
    page: &CncPage,
    operations: &[JobOperation],
    list_index: &[usize],
    job: &CncJob,
) -> (Vec<(usize, f64)>, Vec<usize>) {
    let Some(stock) = page.stock.as_ref() else {
        return (Vec::new(), Vec::new());
    };
    let into_bed = operations
        .iter()
        .zip(list_index)
        .filter_map(|(op, &list)| {
            curvyo_cnc_core::into_bed_mm(op.settings.depth.get(), stock).map(|by| (list, by))
        })
        .collect();
    let radius: Vec<f64> = operations
        .iter()
        .map(|op| op.tool.diameter.get() / 2.0)
        .collect();
    let outside = curvyo_cnc_core::outside_stock(job, stock, &radius)
        .into_iter()
        .map(|i| list_index[i])
        .collect();
    (into_bed, outside)
}
