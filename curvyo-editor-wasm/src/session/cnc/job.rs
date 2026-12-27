//! The job of the active CNC page (`specs/0161-cnc-output` criteria 4 to 12, 18, 37 to 40,
//! `adrs.md` CN5, CN8): each operation's items from the output page's leaf index, the cnc-core
//! moves built from them with the planner's time, and the checks that block Export. Only
//! Export and Send write G-code (`export.rs`).

use std::sync::Arc;

use curvyo_cnc_core::{
    CncJob, CncValues, ItemOutline, JobOperation, OpKind, OwnMillTabs, build_job, outside_page,
};
use curvyo_connector_core::virtual_grbl::{GrblSettings, Seconds};
use curvyo_document_core::{DocumentSize, NodeId};
use curvyo_laser_core::job::LeafGeometry;

use super::super::Session;
use super::super::operations::family_effects::family_members;
use super::CncPage;
use super::job_run::RunFacts;
pub(in crate::session) use super::job_run::{CncRun, CncRunParams};
use super::pass_job::{JobLists, first_each};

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
    /// What the page's reference marks came to (`specs/x0k2-continue-job` criterion 39).
    pub(in crate::session) marks: super::reference_marks::MarksFacts,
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

    /// The run Export writes: the job of `operations` with the machine's table numbers, its time
    /// not planned.
    fn cnc_export_run(&self, page: &CncPage, operations: &[JobOperation]) -> Arc<CncRun> {
        let job = build_job(
            operations,
            page.page.size.height,
            page.copy.values.safe_height,
        );
        Arc::new(CncRun {
            job: Arc::new(self.cnc_numbered(job, page)),
            total: Seconds::default(),
            move_end: Arc::from([]),
            facts: Arc::default(),
        })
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
            CncBuild::Export => self.cnc_export_run(page, &operations),
            CncBuild::Cached => {
                self.cnc_run_from_cache(page, (&operations, &list_index, &unit_at), &mut placed)
            }
        };
        let (run, marks) = self.cnc_marked(page, run, &operations, source);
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
        CncJobView {
            marks,
            into_bed: first_each(into_bed, |b| b.0),
            outside_stock: first_each(outside_stock, |l| *l),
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
