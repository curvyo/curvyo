//! The moves of a CNC job (`specs/0161-cnc-output` criteria 8, 9, 38 and 39, `adrs.md` CN3,
//! CN14 to CN19): each operation in list order in work coordinates; a Profile's tool loops holes
//! before their outline then nearest-next, each loop in its passes at equal depth steps, lifted
//! over its tabs below the tab top; a Pocket's items nearest-next, each item's rings per pass
//! outside in; a Drill's points nearest-next in their pecks; a V-carve's paths nearest-next, each
//! in its passes clamped at the step-down.

use curvyo_document_core::{Length, Point};
use curvyo_geometry_core::{MeasuredPolyline, OrderPath, PointUm, order_paths, signed_area_mm2};

use crate::arc_fit::{ArcFits, Fitter};
use crate::bore::{bore_item, bore_moves};
use crate::chamfer::chamfer_item;
use crate::clearing::pocket_item;
use crate::dogbone::{dogbone_item, dogbone_moves};
use crate::drill::{PECK_CLEAR_MM, drill_point};
use crate::face::{face_item, face_moves};
use crate::job_moves::{ArcTo, CncJob, DrillCycle, Move, MoveKind, OperationReport};
use crate::job_passes::{Tabs, drill_moves, push_loop, vcarve_moves};
use crate::job_pocket::pocket_moves;
use crate::operation::{Direction, OpKind, Side};
use crate::operation_options::OperationSettings;
use crate::pocket_units::edge_item;
use crate::profile_tabs::{
    OwnMillTabs, ProfileTabs, TabLift, cut_pieces, lift_stretches, place_tabs,
};
use crate::profile_toolpath::{ItemLoops, ItemOutline, ToolLoop, profile_loops};
use crate::tool_runs::tool_runs;
use crate::tools::Tool;
use crate::units::FeedMmMin;
use crate::vcarve::vcarve;
use crate::work::{WorkPoint, page_to_work, work_to_page};
use machine_formats_core::gcode::Mm;

/// What an operation of `settings` with `tool` makes of the item of `outlines` with its own
/// tabs `own`: a Profile's loops with their tab lifts, a Pocket's rings, a Drill's point, a
/// V-carve's paths, a Face's raster, a Bore's or a Dogbone slot's rings or a Chamfer's loops.
#[must_use]
pub fn item_loops(
    outlines: &[ItemOutline],
    settings: &OperationSettings,
    tool: &Tool,
    own: &OwnMillTabs,
) -> ItemLoops {
    match settings.kind {
        // A damaged own-tabs register: the item runs nothing (`0139` criterion 11).
        OpKind::Profile if matches!(own, OwnMillTabs::Damaged) => ItemLoops::Loops(Vec::new()),
        OpKind::Profile => {
            let mut loops = profile_loops(outlines, settings.side, tool.radius_mm());
            if let ItemLoops::Loops(loops) = &mut loops {
                let tabs = ProfileTabs {
                    count: settings.tab_count,
                    width: settings.tab_width,
                    skip_inner: settings.tab_skip_inner,
                };
                if tabs.count.get() > 0 || matches!(own, OwnMillTabs::Own(_)) {
                    place_tabs(outlines, loops, &tabs, own, tool.diameter.get());
                }
            }
            loops
        }
        OpKind::Pocket if settings.unit.is_some_and(|u| u.edge) => {
            edge_item(outlines, settings.pocket.offset.get(), tool.radius_mm())
        }
        OpKind::Pocket => pocket_item(
            outlines,
            &settings
                .pocket
                .plan(tool.diameter, settings.direction == Direction::Climb),
        ),
        OpKind::Drill => drill_point(outlines, tool.diameter.get()),
        // Only a V-bit carves; the page's check asks for one.
        OpKind::VCarve if tool.kind != crate::tools::ToolKind::VBit => ItemLoops::Loops(Vec::new()),
        OpKind::VCarve => vcarve(outlines, tool, settings.depth),
        OpKind::Face => face_item(
            outlines,
            tool.radius_mm(),
            settings.pocket.step_over.of(tool.diameter),
            settings.flat.angle,
        ),
        OpKind::Bore => bore_item(
            outlines,
            tool.radius_mm(),
            settings.pocket.step_over.of(tool.diameter),
            settings.pocket.leave,
        ),
        OpKind::Dogbone => dogbone_item(
            outlines,
            tool.radius_mm(),
            settings.pocket.step_over.of(tool.diameter),
            settings.flat.style,
        ),
        // Only a V-bit chamfers; the page's check asks for one.
        OpKind::Chamfer if tool.kind != crate::tools::ToolKind::VBit => {
            ItemLoops::Loops(Vec::new())
        }
        OpKind::Chamfer => chamfer_item(outlines, settings.side, tool.tip.get() / 2.0),
    }
}

/// One operation to run.
#[derive(Debug, Clone, PartialEq)]
pub struct JobOperation {
    /// Its numbers.
    pub settings: OperationSettings,
    /// Its tool.
    pub tool: Tool,
    /// Its items' outlines in page mm, in stacking order.
    pub items: Vec<Vec<ItemOutline>>,
    /// A Profile's items' own tabs by item index; an item past its end follows the operation.
    pub own_tabs: Vec<OwnMillTabs>,
}

/// Whether a loop should run with positive area in work coordinates: the region-positive
/// orientation (shape on its left) is conventional milling outside and climb milling inside, as
/// the finished wall is on the tool's right in climb milling with the spindle clockwise. On the
/// line runs as Outside (Proposal).
fn work_positive(side: Side, direction: Direction, outer: bool) -> bool {
    let outside = matches!(side, Side::Outside | Side::OnLine);
    let region_positive = outside == (direction == Direction::Conventional);
    region_positive == outer
}

/// `l` in the page direction that gives the wanted work direction (the Y flip mirrors it); with
/// `keep_start` it still starts at its first point; an open path as drawn.
pub(crate) fn directed(
    l: &ToolLoop,
    side: Side,
    direction: Direction,
    keep_start: bool,
) -> Vec<Point> {
    let mut points = l.points.clone();
    if !l.closed {
        return points;
    }
    let page_positive = !work_positive(side, direction, l.outer);
    if (signed_area_mm2(&points) > 0.0) != page_positive {
        if keep_start && points.len() > 1 {
            points[1..].reverse();
        } else {
            points.reverse();
        }
    }
    points
}

/// The Z of level `k` of `n` from `top` mm down to `floor` mm (both depths below Z 0), the last
/// exactly at the floor; from a top of 0 the depth of [`pass_depth`] (CN58).
pub(crate) fn level_at(top: f64, floor: f64, k: u32, n: u32) -> f64 {
    -(top + pass_depth(floor - top, k, n))
}

/// The depth of pass `k` of `n` to `depth_mm`, the last exactly at the depth.
pub(crate) fn pass_depth(depth_mm: f64, k: u32, n: u32) -> f64 {
    if k == n {
        depth_mm
    } else {
        depth_mm * f64::from(k) / f64::from(n)
    }
}

/// The top and the floor of level `k` of `n` to `depth_mm`, as Z (below 0): the floor of the level
/// before, 0 for the first.
pub(crate) fn level_z(depth_mm: f64, k: u32, n: u32) -> (f64, f64) {
    let top = if k == 1 {
        0.0
    } else {
        -pass_depth(depth_mm, k - 1, n)
    };
    (top, -pass_depth(depth_mm, k, n))
}

/// One operation with what [`item_loops`] made of each of its items.
#[derive(Debug, Clone, Copy)]
pub struct OperationLoops<'a> {
    /// Its numbers.
    pub settings: &'a OperationSettings,
    /// Its tool.
    pub tool: &'a Tool,
    /// Each item's loops, in stacking order.
    pub items: &'a [&'a ItemLoops],
}

/// Builds the moves of `operations` on a page `page_height` high with rapids at `safe`: each
/// item's [`item_loops`], then [`job_from_loops`] (arcs fitted, criterion 88).
#[must_use]
pub fn build_job(operations: &[JobOperation], page_height: Length, safe: Length) -> CncJob {
    with_loops(operations, |ops| {
        job_from_loops(ops, page_height, safe, &mut ArcFits::default())
    })
}

/// As [`build_job`] without the arc fit: every cut a straight move, as before slice 7 (the
/// comparison of criterion 88).
#[must_use]
pub fn build_job_flat(operations: &[JobOperation], page_height: Length, safe: Length) -> CncJob {
    with_loops(operations, |ops| {
        emit_job(ops, page_height.as_mm(), safe.as_mm(), None).0
    })
}

/// `build` run on each operation of `operations` with its items' [`item_loops`].
fn with_loops(
    operations: &[JobOperation],
    build: impl FnOnce(&[OperationLoops<'_>]) -> CncJob,
) -> CncJob {
    let loops: Vec<Vec<ItemLoops>> = operations
        .iter()
        .map(|op| {
            op.items
                .iter()
                .enumerate()
                .map(|(i, outlines)| {
                    let own = op.own_tabs.get(i).unwrap_or(&OwnMillTabs::Operation);
                    item_loops(outlines, &op.settings, &op.tool, own)
                })
                .collect()
        })
        .collect();
    let refs: Vec<Vec<&ItemLoops>> = loops.iter().map(|items| items.iter().collect()).collect();
    let ops: Vec<OperationLoops<'_>> = operations
        .iter()
        .zip(&refs)
        .map(|(op, items)| OperationLoops {
            settings: &op.settings,
            tool: &op.tool,
            items,
        })
        .collect();
    build(&ops)
}

/// Where the moves of one operation go and what they read.
pub(crate) struct Emit<'a> {
    moves: &'a mut Fitter,
    operation: usize,
    /// Whether the operation's cuts are fitted with arcs (Profiles and Pockets, `adrs.md` CN34).
    fitted: bool,
    page_height: f64,
    /// The safe height in mm.
    pub(crate) safe: f64,
    feed: FeedMmMin,
    plunge: FeedMmMin,
}

impl Emit<'_> {
    pub(crate) fn work(&self, p: Point) -> WorkPoint {
        page_to_work(p, 0.0, self.page_height)
    }

    pub(crate) fn push(&mut self, kind: MoveKind, to: WorkPoint, pass: u32) {
        let feed = match kind {
            MoveKind::Rapid => None,
            MoveKind::Plunge | MoveKind::Ramp | MoveKind::Mark => Some(self.plunge),
            MoveKind::Cut => Some(self.feed),
        };
        self.moves.push(
            Move {
                kind,
                to,
                feed,
                operation: self.operation,
                pass,
                arc: None,
            },
            self.fitted,
        );
    }

    /// A move of `kind` along the arc `arc` to `to` (a helix's half turn): never fitted.
    pub(crate) fn push_arc(&mut self, kind: MoveKind, to: WorkPoint, arc: ArcTo, pass: u32) {
        let feed = if kind == MoveKind::Cut {
            self.feed
        } else {
            self.plunge
        };
        self.moves.push(
            Move {
                kind,
                to,
                feed: Some(feed),
                operation: self.operation,
                pass,
                arc: Some(arc),
            },
            false,
        );
    }
}

/// What `op` made of its items, before its moves: skips, narrows, holes and the like.
fn report_of(op: &OperationLoops<'_>) -> OperationReport {
    let s = op.settings;
    let mut report = OperationReport {
        passes: s.passes(op.tool),
        ..OperationReport::default()
    };
    for (item, loops) in op.items.iter().enumerate() {
        match loops {
            ItemLoops::OpenPath => report.open += 1,
            ItemLoops::TooNarrow => report.too_narrow += 1,
            ItemLoops::Gone => report.gone.push(item),
            ItemLoops::Skipped(skip) => report.skipped.push((item, *skip)),
            ItemLoops::Cleared(c) if !c.holes.is_empty() => {
                report.holes += c.holes.len();
                if !c.paths.is_empty() {
                    report.finish_engagement =
                        Some(report.finish_engagement.unwrap_or(0).max(c.engagement_pct));
                }
            }
            ItemLoops::Point(p) if p.larger => report.larger.push(item),
            ItemLoops::Carve(c) if c.uncut => report.uncut.push(item),
            ItemLoops::Loops(loops) => report.covered.extend(
                loops
                    .iter()
                    .filter(|l| !l.lifts.is_empty() && cut_pieces(l).is_empty())
                    .map(|_| item),
            ),
            _ => {}
        }
    }
    report
}

/// Builds the moves of `operations` from their items' loops (`adrs.md` CN12): per kind, from
/// the head where the operation before left it; then the cuts of Profiles and Pockets that lie
/// on circles become arcs (`adrs.md` CN34).
/// `fits` holds the runs fitted for the last job, so a caller that rebuilds the job after an
/// edit fits only the runs that changed.
#[must_use]
pub fn job_from_loops(
    operations: &[OperationLoops<'_>],
    page_height: Length,
    safe: Length,
    fits: &mut ArcFits,
) -> CncJob {
    let held = std::mem::take(fits);
    let (job, held) = emit_job(operations, page_height.as_mm(), safe.as_mm(), Some(held));
    if let Some(held) = held {
        *fits = held;
    }
    job
}

/// The moves of `operations` on a page `h` mm high with rapids at `safe` mm: the cuts of
/// Profiles and Pockets fitted with arcs as they are made when `fits` holds the runs fitted
/// before (handed back for the next job), every cut straight when it is `None`.
fn emit_job(
    operations: &[OperationLoops<'_>],
    h: f64,
    safe: f64,
    fits: Option<ArcFits>,
) -> (CncJob, Option<ArcFits>) {
    let mut job = CncJob::default();
    // About one move per point and pass, and four more per loop and pass.
    let estimate: usize = operations
        .iter()
        .map(|op| {
            let points: usize = op
                .items
                .iter()
                .map(|loops| match loops {
                    ItemLoops::Loops(loops) => loops.iter().map(|l| l.points.len() + 4).sum(),
                    ItemLoops::Rings(r) => r.rings.iter().map(|l| l.points.len() + 4).sum(),
                    ItemLoops::Point(_) => 4,
                    ItemLoops::Carve(c) => c.paths.iter().map(|p| p.points.len() + 4).sum(),
                    ItemLoops::Cleared(c) => {
                        c.paths.iter().map(|p| p.points.len() + 4).sum::<usize>()
                            + c.holes.len() * 4
                    }
                    ItemLoops::Raster(r) => r.spans.len() * 2 + r.contours.len() * 8,
                    ItemLoops::Bore(b) => b.radii.len() * 4,
                    ItemLoops::Slot(r) => r.rings.len() * 8 + 16,
                    ItemLoops::OpenPath
                    | ItemLoops::TooNarrow
                    | ItemLoops::Gone
                    | ItemLoops::Skipped(_) => 0,
                })
                .sum();
            points * usize::try_from(op.settings.passes(op.tool)).unwrap_or(1)
        })
        .sum();
    let mut moves = Fitter::new(fits, estimate + 1);
    moves.push(
        Move {
            kind: MoveKind::Rapid,
            to: WorkPoint::mm(0.0, 0.0, safe),
            feed: None,
            operation: 0,
            pass: 0,
            arc: None,
        },
        false,
    );
    let mut head = PointUm::of_mm(work_to_page(WorkPoint::mm(0.0, 0.0, 0.0), h));
    for (index, op) in operations.iter().enumerate() {
        let s = op.settings;
        let mut report = report_of(op);
        let mut emit = Emit {
            moves: &mut moves,
            operation: index,
            fitted: matches!(s.kind, OpKind::Profile | OpKind::Pocket | OpKind::Chamfer),
            page_height: h,
            safe,
            feed: s.feed.unwrap_or(op.tool.feed),
            plunge: s.plunge.unwrap_or(op.tool.plunge),
        };
        let (loops, end) = match s.kind {
            OpKind::Profile | OpKind::Chamfer => profile_moves(op, head, &mut emit),
            OpKind::Face => face_moves(op, head, &mut emit),
            OpKind::Bore => bore_moves(op, head, &mut emit),
            OpKind::Dogbone => dogbone_moves(op, head, &mut emit),
            OpKind::Pocket => pocket_moves(op, head, &mut emit),
            OpKind::Drill => drill_moves(op, head, &mut emit),
            OpKind::VCarve => vcarve_moves(op, head, &mut emit),
        };
        report.loops = loops;
        head = end;
        job.reports.push(report);
        job.speeds.push(op.tool.rpm);
        job.drills
            .push((s.kind == OpKind::Drill).then_some(DrillCycle {
                depth: s.depth,
                peck: s.peck,
                retract: Mm(PECK_CLEAR_MM),
            }));
    }
    let (moves, fits) = moves.finish();
    job.moves = moves;
    let tools: Vec<&Tool> = operations.iter().map(|op| op.tool).collect();
    job.runs = tool_runs(&job.moves, &tools);
    (job, fits)
}

/// A Profile's loops, holes before their outline then nearest-next; how many, and where the
/// head ends.
fn profile_moves(op: &OperationLoops<'_>, head: PointUm, emit: &mut Emit<'_>) -> (usize, PointUm) {
    let s = op.settings;
    let mut paths = Vec::new();
    let mut lifts: Vec<&[TabLift]> = Vec::new();
    for (item, loops) in op.items.iter().enumerate() {
        if let ItemLoops::Loops(loops) = loops {
            for l in loops {
                let points = directed(l, s.side, s.direction, false);
                paths.push(OrderPath {
                    points: points.into_iter().map(PointUm::of_mm).collect(),
                    closed: l.closed,
                    rank: (u32::try_from(item).unwrap_or(u32::MAX), 0),
                });
                lifts.push(&l.lifts);
            }
        }
    }
    let (runs, end) = order_paths(&paths, head);
    let n = s.passes(op.tool);
    let top = -s.depth.get() + s.tab_height.get();
    for run in runs {
        let points: Vec<WorkPoint> = run.points.iter().map(|p| emit.work(p.to_mm())).collect();
        let stretches = if lifts[run.index].is_empty() {
            Vec::new()
        } else {
            let measured = MeasuredPolyline::new(run.points.clone(), false);
            lift_stretches(&measured, lifts[run.index], paths[run.index].closed)
        };
        push_loop(emit, &points, n, s.depth.get(), &Tabs::new(stretches, top));
    }
    (paths.len(), end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pass_depths_are_equal_steps_ending_exactly_at_the_depth() {
        let depths: Vec<f64> = (1..=4).map(|k| pass_depth(10.0, k, 4)).collect();
        assert_eq!(depths, [2.5, 5.0, 7.5, 10.0]);
    }

    #[test]
    fn conventional_outside_runs_counter_clockwise_in_work_coordinates() {
        assert!(work_positive(Side::Outside, Direction::Conventional, true));
        assert!(!work_positive(Side::Outside, Direction::Climb, true));
        assert!(work_positive(Side::Inside, Direction::Climb, true));
        assert!(!work_positive(
            Side::Outside,
            Direction::Conventional,
            false
        ));
    }
}
