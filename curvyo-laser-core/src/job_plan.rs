//! The ordered burn paths of one block, by kind (ADR 0064 §4, §5, ADR 0069 §2; criteria 13 to
//! 18, 22): what each leaf runs, flattened at 0.0095 mm and rounded to µm, hatched, rastered and
//! ordered.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use curvyo_document_core::{AssetHash, NodeId, Tolerance};
use curvyo_geometry_core::Outline;

use crate::job_fingerprint::plan_fingerprint;
pub use crate::job_flatten::FLATTEN_MM;
use crate::job_flatten::dedupe;
use crate::job_input::{BlockInput, LeafOutline, PointUm};
use crate::job_motion::Motion;
use crate::job_numbers::BlockNumbers;
use crate::job_order::{Unit, order_all};
pub use crate::job_plan_cuts::{CutMark, CutStart};
use crate::job_plan_cuts::{Cuts, cut_out_units};
pub use crate::job_plan_leaf::cut_outlines;
use crate::job_plan_leaf::{Sinks, leaf_units};
use crate::job_raster_items::{RasterCaches, RasterLeaf, prepare_raster, raster_sweeps};
use crate::job_raster_rows::Sweep;
use crate::job_raster_work::SweepCache;
use crate::job_sweep::Area;
use crate::job_sweep_order::{HatchRun, order_hatch};
use crate::operation_burn::stroke_outline;
use crate::operation_cut_out::cut_out_contours;
use crate::operation_kind::OperationKind;
use crate::operation_options::hatches;
use crate::operation_settings::Role;

/// One burn path of a plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedPath {
    /// Its points in run order; a closed path ends on its first point.
    pub points: Vec<PointUm>,
    /// Whether it is a hatch span (gets the run-out of Overscanning).
    pub hatch: bool,
    /// The leaf (or Cut-out item) it belongs to.
    pub node: NodeId,
    /// The head runs on from the previous path's end at the burn feed with the laser off: no
    /// run-out before it, no run-in (`specs/0174` J6).
    pub joined: bool,
    /// The overscan at each end of its piece in µm (Optimise ON, J7); `None` is the Overscanning
    /// percent of the block.
    pub overscan_um: Option<i64>,
}

/// One sweep of a raster item in a plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedSweep {
    /// The image or gradient-filled leaf it belongs to.
    pub node: NodeId,
    /// That leaf's stacking place in the block ([`crate::job::LeafInput::stacking`]): leaves of
    /// one clone share their node.
    pub stacking: u32,
    /// The sweep.
    pub sweep: Arc<Sweep>,
}

/// The paths one set of a block runs, once per pass (every pass in the plan for the Engrave
/// kinds, `specs/0174` J10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedRun {
    /// The set the paths run with.
    pub role: Role,
    /// The paths in run order.
    pub paths: Vec<PlannedPath>,
    /// Whether `paths` already holds every pass, so the moves run them once.
    pub passes_planned: bool,
    /// The raster items' sweeps, after the paths: items in stacking order, bottom first
    /// (`specs/0123` criterion 14).
    pub sweeps: Vec<PlannedSweep>,
}

/// The plan of one block.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    /// The runs in order (Engrave + Outline: the hatch, then the outlines).
    pub runs: Vec<PlannedRun>,
    /// Where the head stands after the block.
    pub exit: PointUm,
    /// The Cut-out items that gave no closed contour (they run nothing; a warn).
    pub no_contour: Vec<NodeId>,
    /// The marks of every cut outline that takes the cut path step (`specs/0139` criteria 7,
    /// 14, 15, 19).
    pub marks: Vec<CutMark>,
    /// The leaf (or item) of each outline its tabs cover whole (criterion 10), once per outline.
    pub covered: Vec<NodeId>,
    /// The leaves (or items) whose own tabs are damaged: they run nothing (criterion 11).
    pub damaged: Vec<NodeId>,
    /// How many automatic tabs each outline that follows the operation gets (criterion 2).
    pub placed: Vec<usize>,
    /// Where the job enters each closed outline of a Cut or Cut-out block (criterion 19, C7).
    pub starts: Vec<CutStart>,
    /// The leaf (or item) of each lead or overcut that touches a cut (criterion 18).
    pub leads_touch: Vec<NodeId>,
}

/// The plan of `block` with `numbers` on a machine of `motion`, entered from `entry`.
#[must_use]
pub fn plan_block(
    block: &BlockInput,
    numbers: &BlockNumbers,
    entry: PointUm,
    motion: &Motion,
) -> Plan {
    plan_with(block, numbers, entry, motion, &mut RasterCaches::default())
}

/// The plan of `block` with the grey pyramids and sweeps of `caches`.
fn plan_with(
    block: &BlockInput,
    numbers: &BlockNumbers,
    entry: PointUm,
    motion: &Motion,
    caches: &mut RasterCaches,
) -> Plan {
    let mut raster = Vec::new();
    let mut no_contour = Vec::new();
    let mut cuts = Cuts::of(block, numbers);
    let Sinks {
        main,
        outline,
        areas,
        ..
    } = sinks_of(block, numbers, &mut raster, &mut no_contour, &mut cuts);
    let mut head = entry;
    let mut runs = Vec::new();
    let mut paths = optimised_hatch(&areas, numbers, motion, &mut head);
    paths.extend(set_paths(main, Role::Main, numbers, &mut head, &mut cuts));
    let sweeps: Vec<PlannedSweep> = raster_sweeps(&mut raster, numbers, caches)
        .into_iter()
        .map(|(node, stacking, sweep)| PlannedSweep {
            node,
            stacking,
            sweep,
        })
        .collect();
    if let Some(last) = sweeps.last() {
        head = last.sweep.end;
    }
    push_run(&mut runs, Role::Main, paths, sweeps, numbers);
    let paths = set_paths(outline, Role::Outline, numbers, &mut head, &mut cuts);
    push_run(&mut runs, Role::Outline, paths, Vec::new(), numbers);
    Plan {
        runs,
        exit: head,
        no_contour,
        marks: cuts.marks,
        covered: cuts.covered,
        damaged: cuts.damaged,
        placed: cuts.placed,
        starts: cuts.starts,
        leads_touch: cuts.leads_touch,
    }
}

/// The units of every leaf (or Cut-out item) of `block`; with Optimise ON on an Engrave kind the
/// hatch areas go into the sinks' `areas` (`specs/0174` J5).
fn sinks_of<'a>(
    block: &'a BlockInput,
    numbers: &BlockNumbers,
    raster: &mut Vec<RasterLeaf<'a>>,
    no_contour: &mut Vec<NodeId>,
    cuts: &mut Cuts,
) -> Sinks {
    let kind = numbers.kind;
    let mut sinks = Sinks {
        optimise: hatches(kind) && numbers.options.optimise,
        ..Sinks::default()
    };
    if kind == OperationKind::CutOut {
        cut_out_units(block, &mut sinks.main, no_contour, cuts);
    } else {
        for leaf in &block.leaves {
            leaf_units(leaf, numbers, &mut sinks, raster, cuts);
        }
    }
    sinks
}

/// The paths of the units of `list` run with the set of `role`, ordered from `head`; with every
/// pass, object-major, for the Engrave kinds (`specs/0174` criterion 16).
fn set_paths(
    list: Units,
    role: Role,
    numbers: &BlockNumbers,
    head: &mut PointUm,
    cuts: &mut Cuts,
) -> Vec<PlannedPath> {
    let paths = ordered(list, head, numbers.options.bidirectional, cuts);
    if hatches(numbers.kind) {
        object_major(paths, u32::from(numbers.of(role).passes.get()))
    } else {
        paths
    }
}

/// Adds the run of `role` to `runs` when it runs anything.
fn push_run(
    runs: &mut Vec<PlannedRun>,
    role: Role,
    paths: Vec<PlannedPath>,
    sweeps: Vec<PlannedSweep>,
    numbers: &BlockNumbers,
) {
    if !paths.is_empty() || !sweeps.is_empty() {
        runs.push(PlannedRun {
            role,
            paths,
            passes_planned: hatches(numbers.kind),
            sweeps,
        });
    }
}

/// The hatch of an Engrave block with Optimise ON (`specs/0174` J5 to J8, J10): path areas, then
/// stroke areas (Frage 467 B: never merged, Proposal), each group on its grid in the cheaper
/// order with every pass; the line units after them run object-major.
fn optimised_hatch(
    areas: &[Area],
    numbers: &BlockNumbers,
    motion: &Motion,
    head: &mut PointUm,
) -> Vec<PlannedPath> {
    if areas.is_empty() {
        return Vec::new();
    }
    let main = numbers.of(Role::Main);
    let run = HatchRun {
        feed: main.feed,
        interval_um: i64::from(numbers.interval.hundredths()) * 10,
        angle_deg: numbers.options.scan_angle.degrees(),
        crosshatch: numbers.options.crosshatch,
        bidirectional: numbers.options.bidirectional,
        passes: u32::from(main.passes.get()),
        overscan: numbers.options.overscan,
    };
    let (strokes, paths): (Vec<Area>, Vec<Area>) = areas
        .iter()
        .cloned()
        .partition(|area| area.outline >= stroke_outline(0));
    let mut out = order_hatch(&paths, &run, motion, head);
    out.extend(order_hatch(&strokes, &run, motion, head));
    out
}

/// `paths` with each object (consecutive paths of one node) run `passes` times in a row
/// (`specs/0174` criterion 16); the same paths for one pass.
fn object_major(paths: Vec<PlannedPath>, passes: u32) -> Vec<PlannedPath> {
    if passes <= 1 {
        return paths;
    }
    let mut out = Vec::with_capacity(paths.len() * passes as usize);
    for object in paths.chunk_by(|a, b| a.node == b.node) {
        for _ in 0..passes {
            out.extend_from_slice(object);
        }
    }
    out
}

/// The units of `list` ordered from `head` (ADR 0064 §5), `head` moved to where they end, their
/// tab gaps and covered outlines into `cuts`.
fn ordered(
    list: Units,
    head: &mut PointUm,
    bidirectional: bool,
    cuts: &mut Cuts,
) -> Vec<PlannedPath> {
    if list.is_empty() {
        return Vec::new();
    }
    let (nodes, units): (Vec<NodeId>, Vec<Unit>) = list.into_iter().unzip();
    let ordered = order_all(&units, *head, bidirectional);
    *head = ordered.exit;
    let mut ends = ordered.ends;
    cuts.marks
        .extend(ordered.gaps.into_iter().map(|(unit, gaps)| {
            let end = ends
                .iter_mut()
                .find(|(at, _)| *at == unit)
                .map(|(_, end)| std::mem::take(end))
                .unwrap_or_default();
            CutMark {
                node: nodes[unit],
                outline: units[unit].outline,
                gaps,
                lead_in: end.lead_in,
                overcut: end.overcut,
                lead_out: end.lead_out,
                start: end.start,
            }
        }));
    if cuts.settings.is_some() {
        cuts.starts
            .extend(ordered.starts.iter().map(|&(unit, at)| CutStart {
                node: nodes[unit],
                outline: units[unit].outline,
                at,
            }));
    }
    cuts.leads_touch
        .extend(ordered.touching.iter().map(|&unit| nodes[unit]));
    cuts.covered
        .extend(ordered.covered.iter().map(|&unit| nodes[unit]));
    cuts.placed.extend(ordered.placed);
    ordered
        .paths
        .into_iter()
        .map(|path| PlannedPath {
            points: path.points,
            hatch: path.hatch,
            node: nodes[path.unit],
            joined: false,
            overscan_um: None,
        })
        .collect()
}

pub(crate) type Units = Vec<(NodeId, Unit)>;

/// The contours a Cut-out item with `leaves` runs with `margin`, in µm as the job writes them
/// (`None` for one that gives fewer than three points).
#[must_use]
pub fn cut_out_outlines(
    leaves: &[Vec<LeafOutline>],
    margin: curvyo_document_core::Length,
) -> Vec<Option<Vec<PointUm>>> {
    let outlines: Vec<Vec<Outline<'_>>> = leaves
        .iter()
        .map(|leaf| {
            leaf.iter()
                .map(|o| Outline::new(&o.anchors, o.closed))
                .collect()
        })
        .collect();
    let refs: Vec<&[Outline<'_>]> = outlines.iter().map(Vec::as_slice).collect();
    cut_out_contours(&refs, margin, Tolerance::from_mm(FLATTEN_MM))
        .unwrap_or_default()
        .iter()
        .map(|contour| {
            let points = dedupe(contour.iter().map(|&p| PointUm::of_mm(p)), true);
            (points.len() >= 3).then_some(points)
        })
        .collect()
}

pub(crate) fn index_u32(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

/// The plans of the blocks of one page, reused while a block's fingerprint and entry point stay
/// the same (ADR 0064 §9). Lookups only: nothing iterates the map into output.
#[derive(Debug, Default)]
pub struct PlanCache {
    entries: HashMap<NodeId, (u64, PointUm, Arc<Plan>)>,
    raster: RasterCaches,
}

impl PlanCache {
    /// The plan of `block` on a machine of `motion`, from the cache when its key matches.
    pub fn plan(
        &mut self,
        block: &BlockInput,
        numbers: &BlockNumbers,
        entry: PointUm,
        motion: &Motion,
    ) -> Arc<Plan> {
        let key = plan_fingerprint(block, numbers, motion);
        if let Some((cached, at, plan)) = self.entries.get(&block.id)
            && *cached == key
            && *at == entry
        {
            return Arc::clone(plan);
        }
        let plan = Arc::new(plan_with(block, numbers, entry, motion, &mut self.raster));
        self.entries
            .insert(block.id, (key, entry, Arc::clone(&plan)));
        plan
    }

    /// Advances the raster sweeps the plan of `block` with `numbers` needs by about `dots` dots,
    /// `dots` lessened by the dots worked; whether its plan is cached or all of them are finished,
    /// so [`PlanCache::plan`] builds no dot.
    pub fn prepare(
        &mut self,
        block: &BlockInput,
        numbers: &BlockNumbers,
        motion: &Motion,
        dots: &mut u64,
    ) -> bool {
        let key = plan_fingerprint(block, numbers, motion);
        if self
            .entries
            .get(&block.id)
            .is_some_and(|(cached, _, _)| *cached == key)
        {
            return true;
        }
        prepare_raster(block, numbers, &mut self.raster, dots)
    }

    /// Drops the plans of blocks not in `ids`, the grey pyramids of assets not in `assets` and the
    /// sweeps of raster items not in `items`.
    pub fn retain(&mut self, ids: &[NodeId], assets: &[&AssetHash], items: &[NodeId]) {
        let ids: HashSet<&NodeId> = ids.iter().collect();
        self.entries.retain(|id, _| ids.contains(id));
        self.raster.pyramids.retain(assets);
        self.raster.sweeps.retain(items);
    }

    /// An empty cache that shares the grey pyramids of this one (one pyramid per asset for the
    /// job and the Operations view's preview, ADR 0069 §5).
    #[must_use]
    pub fn sharing_pyramids(&self) -> Self {
        Self {
            entries: HashMap::new(),
            raster: RasterCaches {
                pyramids: self.raster.pyramids.clone(),
                sweeps: SweepCache::default(),
            },
        }
    }

    /// The grey pyramids and adjusted pictures this cache shares (a clone shares its maps).
    #[must_use]
    pub fn pictures(&self) -> crate::image_adjust_cache::PyramidCache {
        self.raster.pyramids.clone()
    }

    /// How many grey pyramids are kept.
    #[must_use]
    pub fn pyramids(&self) -> usize {
        self.raster.pyramids.len()
    }

    /// How many plans are cached.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no plan is cached.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
