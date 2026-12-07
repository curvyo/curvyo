//! The job of the active plotter page (`specs/0159-cutting-plotter` criteria 6, 7, 9, 10, 24,
//! `adrs.md` PL5, PL8, PL9, OV6): each operation's items by the nearest rule in page mm, the
//! cutter-core job ordered from the effect cache (built from scratch for Export), and the items
//! outside the cut area.

use std::sync::Arc;

use curvyo_cutter_core::{
    CutterJob, CutterSettings, ItemOutline, ItemPath, JobItem, JobOperation, OpKind, OutputFormat,
    PathOperation, PathOptions, build_job, order_job, outside_cut_area,
};
use curvyo_document_core::{NodeId, Point};
use curvyo_laser_core::job::{LeafGeometry, LeafOutline};

use super::super::Session;
use super::super::operations::family_effects::family_members;
use super::PlotterPage;

/// The job of a plotter page and what its checks read.
pub(in crate::session) struct PlotterJob {
    /// How many stored numbers of its operations read as their default (criterion 17).
    pub(in crate::session) damaged: usize,
    /// The built job (held between views while its effects hold, `held_job.rs`).
    pub(in crate::session) job: Arc<CutterJob>,
    /// For each operation of the job, its index in the page's list.
    pub(in crate::session) list_index: Vec<usize>,
    /// The nodes of the items outside the cut area (criterion 6).
    pub(in crate::session) outside: Vec<NodeId>,
    /// How many items each operation holds, in list order.
    pub(in crate::session) counts: Vec<usize>,
    /// The operations with Output on whose tool the machine lacks, left out (criterion 50): their
    /// list index and the tool.
    pub(in crate::session) missing: Vec<(usize, curvyo_cutter_core::Tool)>,
}

/// Where a plotter job's paths come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::session) enum JobBuild {
    /// From the effect cache, in page mm: the Toolpath view, play, the summary and the checks
    /// (`adrs.md` OV6).
    Cached,
    /// From scratch for the file: on a Design Space profile on its sheet, as the writer counts
    /// (ADR 0098 decision 1), else in page mm.
    Export,
}

/// The operations of a job with their list index, and the leaves they run with their bounds.
type Collected = (Vec<(usize, JobOperation)>, Vec<(NodeId, (Point, Point))>);

/// The leaves of a plotter page with their geometry, to turn an operation's members into items.
struct LeafItems<'a> {
    page: &'a PlotterPage,
    source: JobBuild,
    leaves: &'a [super::super::operations::index::IndexedLeaf],
    geometry: &'a [Option<LeafGeometry>],
    designs: &'a [u32],
}

impl LeafItems<'_> {
    /// The job items of `members` (indices into the leaves) that have outlines. With `seen` (the
    /// operation runs), every leaf's node and bounds are noted there once, for the cut-area check.
    fn of(
        &self,
        members: &[usize],
        mut seen: Option<&mut Vec<(NodeId, (Point, Point))>>,
    ) -> Vec<JobItem> {
        let mut job_items = Vec::new();
        for &stacking in members {
            let leaf = &self.leaves[stacking];
            let Some(outlines) = self.geometry[stacking].as_ref().map(outlines_of) else {
                continue;
            };
            if outlines.is_empty() {
                continue;
            }
            if let (Some(node), Some(bounds), Some(items)) = (
                super::super::output::select_id(leaf),
                bounds_of(&outlines),
                seen.as_deref_mut(),
            ) && !items.iter().any(|(n, _)| *n == node)
            {
                items.push((node, bounds));
            }
            job_items.push(JobItem {
                outlines: in_file_frame(self.page, self.source, outlines),
                stacking: u32::try_from(stacking).unwrap_or(u32::MAX),
                design: self.designs[stacking],
            });
        }
        job_items
    }
}

impl Session {
    /// The job of `page`: its operations in list order, each with the leaves it holds by the
    /// nearest rule (`adrs.md` OV2), both Cut and Draw following the leaf's own outlines (PL8).
    /// The checks read page mm either way.
    pub(in crate::session) fn plotter_job(
        &self,
        page: &PlotterPage,
        source: JobBuild,
    ) -> PlotterJob {
        let mut built = PlotterJob {
            damaged: 0,
            job: Arc::default(),
            list_index: Vec::new(),
            outside: Vec::new(),
            counts: vec![0; page.operations.len()],
            missing: Vec::new(),
        };
        let Some(manufacturing) = self.document.manufacturing(page.id) else {
            return built;
        };
        let leaves = self.output_leaves(&manufacturing);
        let geometry = self.leaf_geometries(&manufacturing, &leaves);
        let members = family_members(&page.operations, &leaves);
        let designs = design_keys(&leaves);
        let mut operations = Vec::new();
        let mut items: Vec<(NodeId, (Point, Point))> = Vec::new();
        let mut test_cuts = false;
        for (list, (op, members)) in page.operations.iter().zip(&members).enumerate() {
            if super::test_cut::is_test_cut(op) {
                // Criterion 61: each cell runs at its own pressure, one Cut per cell.
                let cells = self.test_cut_job(page, op, members, &leaves, &geometry, source);
                built.counts[list] = cells.iter().map(|c| c.items.len()).sum();
                if op.output {
                    test_cuts = true;
                    let (_, bad) = page.test_cut_fields(op);
                    built.damaged += bad;
                    operations.extend(cells.into_iter().map(|cell| (list, cell)));
                }
                continue;
            }
            let Some(kind) = PlotterPage::kind_of(op) else {
                continue;
            };
            let missing = page.missing_tool(op);
            if let Some(tool) = missing.filter(|_| op.output) {
                built.missing.push((list, tool));
            }
            let runs = op.output && missing.is_none();
            let job_items = LeafItems {
                page,
                source,
                leaves: &leaves,
                geometry: &geometry,
                designs: &designs,
            }
            .of(members, runs.then_some(&mut items));
            built.counts[list] = job_items.len();
            // Output off, or the machine lacks the tool: Export writes nothing for it and is not
            // blocked by it (criterion 50).
            if !runs {
                continue;
            }
            let (operation, bad) = self.run_operation(page, kind, op, job_items);
            built.damaged += bad;
            operations.push((list, operation));
        }
        self.settle_job(page, source, built, (operations, items), test_cuts)
    }

    /// The job operation of `op` running `items`, and how many of its stored values were damaged.
    fn run_operation(
        &self,
        page: &PlotterPage,
        kind: OpKind,
        op: &curvyo_document_core::OperationSnapshot,
        items: Vec<JobItem>,
    ) -> (JobOperation, usize) {
        let (settings, bad) = self.plotter_run_settings(page, kind, op);
        let (options, bad_options) = PlotterPage::options_of(kind, op);
        let material = self.job_material(page, kind, op);
        // The knife numbers run on HPGL only; Design Space does its own (criteria 34, 40).
        let options = options.for_output(page.copy.values.output_format.sets_numbers());
        let operation = JobOperation {
            name: op.name.clone(),
            kind,
            settings,
            options,
            items,
            material,
        };
        (operation, bad + bad_options)
    }

    /// `built` with the leaves outside the cut area, the list index of each operation and the job
    /// itself filled in from the `operations` and `items` collected.
    fn settle_job(
        &self,
        page: &PlotterPage,
        source: JobBuild,
        mut built: PlotterJob,
        (operations, items): Collected,
        test_cuts: bool,
    ) -> PlotterJob {
        let area = page.cut_area();
        let bounds: Vec<(Point, Point)> = items.iter().map(|(_, b)| *b).collect();
        built.outside = outside_cut_area(&bounds, area)
            .into_iter()
            .map(|index| items[index].0)
            .collect();
        built.list_index = operations.iter().map(|(list, _)| *list).collect();
        built.job = match source {
            // A test cut's cells are not in the effect cache: the page builds from scratch
            // while one runs (Proposal; 10 cells are 20 small paths).
            JobBuild::Cached if !test_cuts => self.plotter_job_from_cache(page, &operations),
            JobBuild::Export | JobBuild::Cached => {
                let ops: Vec<JobOperation> = operations.into_iter().map(|(_, op)| op).collect();
                Arc::new(build_job(&ops))
            }
        };
        built
    }

    /// The text a linked group's Design Space label gains (criterion 60), `None` on HPGL or
    /// without a material.
    fn job_material(
        &self,
        page: &PlotterPage,
        kind: OpKind,
        op: &curvyo_document_core::OperationSnapshot,
    ) -> Option<String> {
        if page.copy.values.output_format != OutputFormat::DesignSpaceSvg {
            return None;
        }
        self.op_material(page, kind, op)
            .0
            .map(|m| m.design_space_text())
    }

    /// The job operations of test cut `op`'s cells: its `members` grouped by their cell register.
    fn test_cut_job(
        &self,
        page: &PlotterPage,
        op: &curvyo_document_core::OperationSnapshot,
        members: &[usize],
        leaves: &[super::super::operations::index::IndexedLeaf],
        geometry: &[Option<LeafGeometry>],
        source: JobBuild,
    ) -> Vec<JobOperation> {
        let (fields, _) = page.test_cut_fields(op);
        let cells = self.test_cut_cells(op);
        let mut items: Vec<Vec<JobItem>> = vec![Vec::new(); usize::from(fields.cells)];
        for &stacking in members {
            let Some(node) = super::super::output::select_id(&leaves[stacking]) else {
                continue;
            };
            let Some(&(_, cell)) = cells.iter().find(|(n, _)| *n == node) else {
                continue;
            };
            let Some(outlines) = geometry[stacking].as_ref().map(outlines_of) else {
                continue;
            };
            let outlines = in_file_frame(page, source, outlines);
            if let Some(slot) = items.get_mut(usize::from(cell)) {
                slot.push(JobItem {
                    outlines,
                    stacking: u32::try_from(stacking).unwrap_or(u32::MAX),
                    design: u32::try_from(stacking).unwrap_or(u32::MAX),
                });
            }
        }
        curvyo_cutter_core::cell_operations(&op.name, &fields, items)
    }

    /// The job of `operations` (list index and operation) from the plotter's effect cache: the
    /// held one while every item's effect and every number holds (criterion 55).
    fn plotter_job_from_cache(
        &self,
        page: &PlotterPage,
        operations: &[(usize, JobOperation)],
    ) -> Arc<CutterJob> {
        let Some(checked) = self.plotter_effects(page, None) else {
            return Arc::default();
        };
        let designs = design_keys(&checked.leaves);
        let params: PlotterJobParams = (
            page.id,
            operations
                .iter()
                .map(|(list, op)| {
                    // The designs too: a group or ungroup moves no path but changes the boxes.
                    let leaves = checked.ops[*list]
                        .iter()
                        .map(|p| (u32::try_from(p.leaf).unwrap_or(u32::MAX), designs[p.leaf]))
                        .collect();
                    (
                        *list,
                        op.name.clone(),
                        op.kind,
                        (op.settings, op.material.clone()),
                        op.options,
                        leaves,
                    )
                })
                .collect(),
        );
        let effects = operations
            .iter()
            .flat_map(|(list, _)| checked.ops[*list].iter().map(|p| Arc::clone(&p.effect)))
            .collect();
        // Numbers and the label move no path: a material's set edit restamps the held job
        // (criterion 66, PL25).
        let same_paths = |a: &PlotterJobParams, b: &PlotterJobParams| {
            a.0 == b.0
                && a.1.len() == b.1.len()
                && a.1.iter().zip(&b.1).all(|(x, y)| {
                    x.0 == y.0 && x.1 == y.1 && x.2 == y.2 && x.4 == y.4 && x.5 == y.5
                })
        };
        let patch = |held: &CutterJob| {
            let mut job = held.clone();
            for (run, (_, op)) in job.operations.iter_mut().zip(operations) {
                run.settings = op.settings;
                run.material.clone_from(&op.material);
            }
            job
        };
        self.manufacturing.effects.plotter_job.job_patched(
            params,
            effects,
            same_paths,
            patch,
            || assemble(&checked, operations, &designs),
        )
    }
}

/// What a plotter job is assembled from beside its effects: the page, and per running operation
/// its list index, name, kind, numbers with the material's label text, options and its items'
/// leaves with their designs.
pub(in crate::session) type PlotterJobParams = (
    NodeId,
    Vec<(
        usize,
        String,
        OpKind,
        (CutterSettings, Option<String>),
        PathOptions,
        Vec<(u32, u32)>,
    )>,
);

/// The ordered job of `operations` from `checked`'s effects.
fn assemble(
    checked: &super::super::operations::family_effects::Checked<Vec<ItemPath>>,
    operations: &[(usize, JobOperation)],
    designs: &[u32],
) -> CutterJob {
    let keys: Vec<Vec<u32>> = operations
        .iter()
        .map(|(list, _)| checked.ops[*list].iter().map(|p| designs[p.leaf]).collect())
        .collect();
    let items: Vec<Vec<(u32, &[ItemPath])>> = operations
        .iter()
        .map(|(list, _)| {
            checked.ops[*list]
                .iter()
                .map(|p| {
                    (
                        u32::try_from(p.leaf).unwrap_or(u32::MAX),
                        p.effect.as_slice(),
                    )
                })
                .collect()
        })
        .collect();
    let ops: Vec<PathOperation<'_>> = operations
        .iter()
        .zip(items.iter().zip(&keys))
        .map(|((_, op), (items, designs))| PathOperation {
            name: &op.name,
            kind: op.kind,
            settings: op.settings,
            options: op.options,
            items,
            designs,
            material: op.material.as_deref(),
        })
        .collect();
    order_job(&ops)
}

/// Each leaf's design key (criterion 105): the leaf's top-level item or group, numbered in the
/// order the leaves first name it, so the key is the same for every leaf of one design.
pub(super) fn design_keys(leaves: &[super::super::operations::index::IndexedLeaf]) -> Vec<u32> {
    // Keys are given in leaf order, so a lookup map does not change them.
    let mut tops: std::collections::HashMap<NodeId, u32> = std::collections::HashMap::new();
    let mut next = 0_u32;
    leaves
        .iter()
        .map(|leaf| {
            let top = leaf.chain.last().and_then(|key| key.first().copied());
            let fresh = |next: &mut u32| {
                *next += 1;
                *next - 1
            };
            match top {
                Some(top) => *tops.entry(top).or_insert_with(|| fresh(&mut next)),
                None => fresh(&mut next),
            }
        })
        .collect()
}

/// `outlines` in the frame `source` builds in: on the Design Space sheet for a Design Space
/// Export, else as they are in page mm.
fn in_file_frame(
    page: &PlotterPage,
    source: JobBuild,
    outlines: Vec<ItemOutline>,
) -> Vec<ItemOutline> {
    if source == JobBuild::Export && page.copy.values.output_format == OutputFormat::DesignSpaceSvg
    {
        outlines.into_iter().map(onto_sheet).collect()
    } else {
        outlines
    }
}

/// `outline` on the Design Space sheet: moved by the sheet's margin.
fn onto_sheet(outline: ItemOutline) -> ItemOutline {
    ItemOutline {
        anchors: outline
            .anchors
            .into_iter()
            .map(|(p, a, b)| (curvyo_cutter_core::page_to_sheet(p), a, b))
            .collect(),
        closed: outline.closed,
    }
}

/// A leaf's outlines as the plotter follows them: a path's own outlines, an image's frame.
pub(super) fn outlines_of(geometry: &LeafGeometry) -> Vec<ItemOutline> {
    let convert = |o: &LeafOutline| ItemOutline {
        anchors: o.anchors.clone(),
        closed: o.closed,
    };
    match geometry {
        LeafGeometry::Outlines(outlines) | LeafGeometry::Gradient { outlines, .. } => {
            outlines.iter().map(convert).collect()
        }
        LeafGeometry::Image { frame, .. } => vec![ItemOutline {
            anchors: frame
                .iter()
                .map(|&p| {
                    (
                        p,
                        curvyo_document_core::Vec2::ZERO,
                        curvyo_document_core::Vec2::ZERO,
                    )
                })
                .collect(),
            closed: true,
        }],
    }
}

/// The bounds of `outlines` in page mm, from the curve flattened as the job flattens it.
fn bounds_of(outlines: &[ItemOutline]) -> Option<(Point, Point)> {
    let tolerance = curvyo_document_core::Tolerance::from_mm(curvyo_cutter_core::FLATTEN_MM);
    let mut points = outlines
        .iter()
        .flat_map(|o| curvyo_geometry_core::flatten_outline(&o.anchors, o.closed, tolerance));
    let first = points.next()?;
    Some(points.fold((first, first), |(lo, hi), p| {
        (
            Point::new(lo.x.min(p.x), lo.y.min(p.y)),
            Point::new(hi.x.max(p.x), hi.y.max(p.y)),
        )
    }))
}
