//! Fewer nodes for existing paths within a tolerance, as a job a caller steps (ADR 0110 decision 2).

use std::collections::BTreeSet;

use curvyo_document_core::{Point, Tolerance, Vec2};
use kurbo::{BezPath, PathEl};

use crate::cubic_fit::{anchors_of, fit_piece_between};
use crate::node_turn::{arriving_direction, is_corner, leaving_direction, node_turn};
use crate::offset::OffsetAnchor;
use crate::outline_refit::crossings::crossing_nodes_pass;
use crate::{OutlineTriple, flatten_outline, signed_area_mm2};

/// The longest run fitted in one unit, in source segments; a longer run is cut with a seam node.
const MAX_SEGMENTS: usize = 1024;
/// How often a run that does not fit is cut at its middle before it keeps its nodes.
const MAX_CUTS: u32 = 3;
/// The source is flattened to this fraction of the tolerance.
const SOURCE_FLATTEN: f64 = 0.05;
/// The fit is asked for these fractions of the tolerance in turn (the rest is flattening error and
/// the faceting of a polygon source).
const FIT_FRACTIONS: [f64; 3] = [0.8, 0.45, 0.25];
/// The fit is accepted within this fraction of the tolerance, both ways.
const CHECK_FRACTION: f64 = 0.88;
/// The fitted curves are flattened to this fraction of the tolerance for the check.
const FIT_FLATTEN: f64 = 0.02;
/// The flattening of the readout and the area guard, in millimetres.
const MEASURE_MM: f64 = 0.001;
/// Segments looked at behind and ahead of the best one when measuring a distance.
const LOOK: usize = 32;
/// A kept source node turning by more than this (degrees) is a corner of the result.
pub(crate) const KEPT_CORNER_DEGREES: f64 = 0.1;

/// One outline to simplify: its anchors in document space and whether it is closed.
#[derive(Debug, Clone, PartialEq)]
pub struct SimplifyOutline {
    /// The anchors, handles relative to the point.
    pub anchors: Vec<OutlineTriple>,
    /// Whether the outline returns to its first node.
    pub closed: bool,
}

/// What to simplify to.
#[derive(Debug, Clone, Copy)]
pub struct SimplifyOptions {
    /// The largest distance between the old and the new outline, either way.
    pub tolerance: Tolerance,
    /// A node turning by at least this many degrees is a corner and stays where it is.
    pub corner_degrees: f64,
}

/// One node of a simplified outline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SimplifiedNode {
    /// The index of the source node this is, when it is one (kept in place).
    pub source: Option<usize>,
    /// The node.
    pub point: Point,
    /// The handle towards the previous node, relative to `point`.
    pub handle_in: Vec2,
    /// The handle towards the next node, relative to `point`.
    pub handle_out: Vec2,
    /// A corner: the node keeps its kind Corner, every other node is Asymmetric.
    pub corner: bool,
}

/// The result for one outline.
#[derive(Debug, Clone, PartialEq)]
pub enum Simplified {
    /// The outline stays as it is: it could not lose nodes, or the result would cross, turn over or
    /// move its area too far.
    Unchanged,
    /// The new nodes, always fewer than the old ones.
    Nodes {
        /// The nodes in path order; a closed outline keeps its first node first.
        nodes: Vec<SimplifiedNode>,
        /// The largest distance between old and new outline, either way, in millimetres.
        deviation_mm: f64,
    },
}

/// Why an outline stayed as it is (`0172` criterion 95).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnchangedReason {
    /// It could not lose a node (too few nodes, or every node is protected).
    NothingToRemove,
    /// The simplified shape would have moved the area too far.
    AreaGuard,
    /// The simplified shape would have crossed itself.
    Crossing,
}

/// Whether a job has more to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// Call [`SimplifyJob::step`] again.
    Working,
    /// [`SimplifyJob::finish`] has the result.
    Done,
}

/// One run between two cuts, or a part of a long one: source nodes `from..=to` (indices past the
/// end wrap, for the last run of a closed outline).
struct Chunk {
    outline: usize,
    from: usize,
    to: usize,
    start: Option<Vec2>,
    end: Option<Vec2>,
}

/// The simplify of a set of outlines, in runs a caller steps with a budget per frame. The result does not depend on how the units are spent.
pub struct SimplifyJob {
    outlines: Vec<SimplifyOutline>,
    corners: Vec<Vec<bool>>,
    options: SimplifyOptions,
    chunks: Vec<Chunk>,
    fitted: Vec<Vec<SimplifiedNode>>,
    /// Per outline, the index of its first run in `chunks` (one more entry ends the last).
    runs: Vec<usize>,
    next: usize,
    /// The outlines joined so far, in order.
    joined: Vec<Simplified>,
    /// The outline being joined and measured, in stages.
    tail: Option<Tail>,
    /// The crossing guard, in stages.
    guard: Option<Guard>,
    result: Option<Vec<Simplified>>,
    /// Why each outline would stay, by outline; read only for the unchanged ones.
    reasons: Vec<UnchangedReason>,
}

/// The stages after an outline's runs are joined: the area guard of a closed outline, the two
/// polylines, and the two distance scans in pieces, so no call of a stepped job costs more than
/// one of them (ADR 0110 decision 8).
struct Tail {
    index: usize,
    nodes: Vec<SimplifiedNode>,
    stage: TailStage,
    old: Vec<kurbo::Point>,
    new: Vec<kurbo::Point>,
    /// The scan in progress: next point, the walk's hint and the worst distance so far.
    at: usize,
    hint: usize,
    worst: f64,
    /// The result of the first scan.
    forward: f64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TailStage {
    Area,
    OldPolyline,
    NewPolyline,
    /// Old points against the new polyline.
    Forward,
    /// New points against the old polyline.
    Backward,
}

/// Points one scan piece covers.
const SCAN_PIECE: usize = 8192;

/// The crossing guard's phases; the crossings of the old outlines are found once.
struct Guard {
    old: Vec<Vec<OffsetAnchor>>,
    closed: Vec<bool>,
    new: Vec<Vec<OffsetAnchor>>,
    before: BTreeSet<(usize, usize)>,
    after: BTreeSet<(usize, usize)>,
    before_found: bool,
    phase: GuardPhase,
    nodes: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GuardPhase {
    Build,
    Before(bool),
    BuildNew,
    After(bool),
    Apply,
}

impl SimplifyJob {
    /// A job over `outlines`; nothing is computed until [`step`](Self::step). A tolerance that is
    /// not finite and above zero leaves every outline unchanged.
    #[must_use]
    pub fn new(outlines: Vec<SimplifyOutline>, options: SimplifyOptions) -> Self {
        let valid = options.tolerance.as_mm().is_finite() && options.tolerance.as_mm() > 0.0;
        let corners: Vec<Vec<bool>> = outlines
            .iter()
            .map(|o| corner_flags(o, options.corner_degrees))
            .collect();
        let outline_count = outlines.len();
        let mut chunks = Vec::new();
        let mut runs = Vec::new();
        for (index, outline) in outlines.iter().enumerate() {
            runs.push(chunks.len());
            if valid {
                plan_chunks(index, outline, &corners[index], &mut chunks);
            }
        }
        runs.push(chunks.len());
        Self {
            outlines,
            corners,
            options,
            chunks,
            fitted: Vec::new(),
            runs,
            next: 0,
            joined: Vec::new(),
            tail: None,
            guard: None,
            result: None,
            reasons: vec![UnchangedReason::NothingToRemove; outline_count],
        }
    }

    /// Fits runs until about `budget` source segments are spent (at least one run per call), and,
    /// after the last run, joins them and checks the result; says whether more is left. A run is
    /// at most 1024 segments, so a call costs at most about one run over the budget.
    pub fn step(&mut self, budget: usize) -> Progress {
        let mut spent = 0_usize;
        while self.next < self.chunks.len() {
            let chunk = &self.chunks[self.next];
            let cost = chunk.to - chunk.from;
            if spent > 0 && spent.saturating_add(cost) > budget {
                break;
            }
            let nodes = self.fit_chunk(chunk);
            self.fitted.push(nodes);
            self.next += 1;
            spent = spent.saturating_add(cost);
        }
        if self.next < self.chunks.len() {
            return Progress::Working;
        }
        // Joining the runs of an outline costs its nodes, and so does each stage after it.
        loop {
            if let Some(tail) = &self.tail {
                let cost = tail.cost(&self.outlines[tail.index]);
                if spent > 0 && spent.saturating_add(cost) > budget {
                    return Progress::Working;
                }
                spent = spent.saturating_add(cost);
                self.advance_tail();
                continue;
            }
            if self.joined.len() < self.outlines.len() {
                let index = self.joined.len();
                let cost = self.outlines[index].anchors.len();
                if spent > 0 && spent.saturating_add(cost) > budget {
                    return Progress::Working;
                }
                spent = spent.saturating_add(cost);
                match self.join_nodes(index) {
                    Some(nodes) => {
                        self.tail = Some(Tail::new(index, nodes, self.outlines[index].closed));
                    }
                    None => self.joined.push(Simplified::Unchanged),
                }
                continue;
            }
            break;
        }
        if self.result.is_none() {
            if self.guard.is_none() {
                if self.joined.iter().all(|r| *r == Simplified::Unchanged) {
                    self.result = Some(std::mem::take(&mut self.joined));
                    return Progress::Done;
                }
                self.guard = Some(Guard::new(&self.outlines));
            }
            while let Some(guard) = &self.guard {
                let cost = guard.cost();
                if spent > 0 && spent.saturating_add(cost) > budget {
                    return Progress::Working;
                }
                spent = spent.saturating_add(cost);
                if self.advance_guard() {
                    let results = std::mem::take(&mut self.joined);
                    self.guard = None;
                    self.result = Some(results);
                    break;
                }
            }
        }
        Progress::Done
    }

    /// The result, one entry per outline given; `None` before [`step`](Self::step) said `Done`.
    #[must_use]
    pub fn finish(self) -> Option<Vec<Simplified>> {
        self.result
    }

    /// The result and, per outline, why it stayed as it is (meaningful for `Unchanged` ones).
    #[must_use]
    pub fn finish_with_reasons(self) -> Option<(Vec<Simplified>, Vec<UnchangedReason>)> {
        let reasons = self.reasons;
        self.result.map(|result| (result, reasons))
    }

    /// The tangent through node `k` of outline `o`: the arriving and leaving directions averaged.
    fn tangent(&self, o: usize, k: usize) -> Option<Vec2> {
        through(&self.outlines[o], k)
    }

    fn fit_chunk(&self, chunk: &Chunk) -> Vec<SimplifiedNode> {
        let outline = &self.outlines[chunk.outline];
        let n = outline.anchors.len();
        let tol = self.options.tolerance.as_mm();
        // Source points per segment, and where each node starts in them.
        let mut points: Vec<kurbo::Point> = Vec::new();
        let mut at: Vec<usize> = Vec::new();
        for k in chunk.from..chunk.to {
            let pair = [outline.anchors[k % n], outline.anchors[(k + 1) % n]];
            let flat = flatten_outline(&pair, false, Tolerance::from_mm(SOURCE_FLATTEN * tol));
            at.push(points.len());
            let count = flat.len().saturating_sub(1);
            points.extend(flat.iter().take(count).map(|p| kurbo::Point::new(p.x, p.y)));
        }
        at.push(points.len());
        let last = outline.anchors[chunk.to % n].0;
        points.push(kurbo::Point::new(last.x, last.y));
        let range = Range {
            job: self,
            chunk,
            points: &points,
            at: &at,
        };
        range.fit(chunk.from, chunk.to, 0, chunk.start, chunk.end, false)
    }

    /// Joins the runs of one outline; `None` when it stays as it is.
    fn join_nodes(&self, index: usize) -> Option<Vec<SimplifiedNode>> {
        let outline = &self.outlines[index];
        let mut nodes: Vec<SimplifiedNode> = Vec::new();
        for fitted in &self.fitted[self.runs[index]..self.runs[index + 1]] {
            let mut run = fitted.clone();
            if let (Some(previous), Some(first)) = (nodes.last_mut(), run.first()) {
                previous.handle_out = first.handle_out;
                run.remove(0);
            }
            nodes.extend(run);
        }
        if nodes.is_empty() {
            return None;
        }
        if outline.closed {
            // The last node of the last run is the first node again.
            if let Some(end) = nodes.pop()
                && let Some(first) = nodes.first_mut()
            {
                first.handle_in = end.handle_in;
            }
        } else {
            let source = &outline.anchors;
            if let Some(first) = nodes.first_mut() {
                first.handle_in = source[0].1;
            }
            if let Some(end) = nodes.last_mut() {
                end.handle_out = source[source.len() - 1].2;
            }
        }
        let minimum = if outline.closed { 3 } else { 2 };
        if nodes.len() >= outline.anchors.len() || nodes.len() < minimum {
            return None;
        }
        Some(nodes)
    }

    /// Runs the next stage of the outline being measured; when its last stage is done the outline
    /// joins `joined`.
    fn advance_tail(&mut self) {
        let Some(mut tail) = self.tail.take() else {
            return;
        };
        let outline = &self.outlines[tail.index];
        let tol = self.options.tolerance.as_mm();
        match tail.stage {
            TailStage::Area => {
                if keeps_area(outline, &tail.nodes, tol) {
                    tail.stage = TailStage::OldPolyline;
                } else {
                    self.reasons[tail.index] = UnchangedReason::AreaGuard;
                    self.joined.push(Simplified::Unchanged);
                    return;
                }
            }
            TailStage::OldPolyline => {
                tail.old = polyline(&outline.anchors, outline.closed, MEASURE_MM);
                tail.stage = TailStage::NewPolyline;
            }
            TailStage::NewPolyline => {
                tail.new = polyline(&triples(&tail.nodes), outline.closed, MEASURE_MM);
                tail.stage = TailStage::Forward;
                tail.start_scan();
            }
            TailStage::Forward | TailStage::Backward => {
                let forward = tail.stage == TailStage::Forward;
                let (points, poly) = if forward {
                    (&tail.old, &tail.new)
                } else {
                    (&tail.new, &tail.old)
                };
                let end = (tail.at + SCAN_PIECE).min(points.len());
                let (hint, worst) = scan_piece(&points[tail.at..end], poly, tail.hint, tail.worst);
                tail.at = end;
                tail.hint = hint;
                tail.worst = worst;
                if end == points.len() {
                    if forward {
                        tail.forward = tail.worst;
                        tail.stage = TailStage::Backward;
                        tail.start_scan();
                    } else {
                        let deviation_mm = tail.forward.max(tail.worst);
                        self.joined.push(Simplified::Nodes {
                            nodes: tail.nodes,
                            deviation_mm,
                        });
                        return;
                    }
                }
            }
        }
        self.tail = Some(tail);
    }

    /// Runs the next phase of the crossing guard; `true` when it is finished.
    fn advance_guard(&mut self) -> bool {
        let Some(guard) = self.guard.as_mut() else {
            return true;
        };
        match guard.phase {
            GuardPhase::Build => {
                guard.old = self
                    .outlines
                    .iter()
                    .map(|o| anchors_of_outline(&o.anchors))
                    .collect();
                guard.closed = self.outlines.iter().map(|o| o.closed).collect();
                guard.phase = GuardPhase::BuildNew;
            }
            GuardPhase::BuildNew => {
                guard.new = self
                    .joined
                    .iter()
                    .zip(&guard.old)
                    .map(|(r, old)| match r {
                        Simplified::Unchanged => old.clone(),
                        Simplified::Nodes { nodes, .. } => nodes
                            .iter()
                            .map(|n| OffsetAnchor {
                                point: n.point,
                                handle_in: n.handle_in,
                                handle_out: n.handle_out,
                                smooth: false,
                            })
                            .collect(),
                    })
                    .collect();
                guard.after.clear();
                // The old outlines' crossings are found once.
                guard.phase = if guard.before.is_empty() && !guard.before_found {
                    GuardPhase::Before(false)
                } else {
                    GuardPhase::After(false)
                };
            }
            GuardPhase::Before(uniform) => {
                guard
                    .before
                    .extend(crossing_nodes_pass(&guard.old, &guard.closed, uniform));
                if uniform {
                    guard.before_found = true;
                    guard.phase = GuardPhase::After(false);
                } else {
                    guard.phase = GuardPhase::Before(true);
                }
            }
            GuardPhase::After(uniform) => {
                guard
                    .after
                    .extend(crossing_nodes_pass(&guard.new, &guard.closed, uniform));
                guard.phase = if uniform {
                    GuardPhase::Apply
                } else {
                    GuardPhase::After(true)
                };
            }
            GuardPhase::Apply => {
                let before = per_ring(&guard.before, guard.old.len());
                let after = per_ring(&guard.after, guard.new.len());
                let mut changed = false;
                for (i, result) in self.joined.iter_mut().enumerate() {
                    if *result != Simplified::Unchanged && after[i] > before[i] {
                        *result = Simplified::Unchanged;
                        self.reasons[i] = UnchangedReason::Crossing;
                        changed = true;
                    }
                }
                if !changed || self.joined.iter().all(|r| *r == Simplified::Unchanged) {
                    return true;
                }
                guard.phase = GuardPhase::BuildNew;
            }
        }
        false
    }
}

impl Tail {
    fn new(index: usize, nodes: Vec<SimplifiedNode>, closed: bool) -> Self {
        Self {
            index,
            nodes,
            stage: if closed {
                TailStage::Area
            } else {
                TailStage::OldPolyline
            },
            old: Vec::new(),
            new: Vec::new(),
            at: 0,
            hint: 0,
            worst: 0.0,
            forward: 0.0,
        }
    }

    fn start_scan(&mut self) {
        self.at = 0;
        self.hint = 0;
        self.worst = 0.0;
    }

    /// What the next stage costs, in the units of a step's budget.
    fn cost(&self, outline: &SimplifyOutline) -> usize {
        match self.stage {
            TailStage::Area | TailStage::OldPolyline => outline.anchors.len(),
            TailStage::NewPolyline => self.nodes.len(),
            TailStage::Forward => SCAN_PIECE.min(self.old.len() - self.at),
            TailStage::Backward => SCAN_PIECE.min(self.new.len() - self.at),
        }
    }
}

impl Guard {
    fn new(outlines: &[SimplifyOutline]) -> Self {
        Self {
            old: Vec::new(),
            closed: Vec::new(),
            new: Vec::new(),
            before: BTreeSet::new(),
            before_found: false,
            after: BTreeSet::new(),
            phase: GuardPhase::Build,
            nodes: outlines.iter().map(|o| o.anchors.len()).sum(),
        }
    }

    /// What the next phase costs: the nodes of all outlines.
    const fn cost(&self) -> usize {
        self.nodes
    }
}

/// Simplifies `outlines` in one go; see [`SimplifyJob`] for the stepped form.
#[must_use]
pub fn simplify_outlines(
    outlines: &[SimplifyOutline],
    options: SimplifyOptions,
) -> Vec<Simplified> {
    let mut job = SimplifyJob::new(outlines.to_vec(), options);
    while job.step(usize::MAX) == Progress::Working {}
    // invariant: step returned Done, so the result is there.
    job.finish().unwrap_or_default()
}

fn per_ring(found: &BTreeSet<(usize, usize)>, rings: usize) -> Vec<usize> {
    let mut counts = vec![0; rings];
    for &(ring, _) in found {
        counts[ring] += 1;
    }
    counts
}

fn anchors_of_outline(anchors: &[OutlineTriple]) -> Vec<OffsetAnchor> {
    anchors
        .iter()
        .map(|a| OffsetAnchor {
            point: a.0,
            handle_in: a.1,
            handle_out: a.2,
            smooth: false,
        })
        .collect()
}

/// The unit tangent through node `k`: arriving and leaving directions averaged.
pub(crate) fn through(outline: &SimplifyOutline, index: usize) -> Option<Vec2> {
    let count = outline.anchors.len();
    let before = outline.anchors[(index + count - 1) % count].0;
    let node = outline.anchors[index];
    let after = outline.anchors[(index + 1) % count].0;
    let arriving = arriving_direction(before, node.0, node.1);
    let leaving = leaving_direction(node.0, node.2, after);
    let (dx, dy) = match (arriving, leaving) {
        (Some(inward), Some(outward)) => (inward.x + outward.x, inward.y + outward.y),
        (Some(only), None) | (None, Some(only)) => (only.x, only.y),
        (None, None) => return None,
    };
    let length = libm::hypot(dx, dy);
    (length > 1e-12).then(|| Vec2::new(dx / length, dy / length))
}

pub(crate) fn corner_flags(outline: &SimplifyOutline, degrees: f64) -> Vec<bool> {
    let n = outline.anchors.len();
    (0..n)
        .map(|k| {
            let interior = outline.closed || (k > 0 && k + 1 < n);
            if !interior || n < 3 {
                return false;
            }
            let (p, a, q) = (
                outline.anchors[(k + n - 1) % n].0,
                outline.anchors[k],
                outline.anchors[(k + 1) % n].0,
            );
            is_corner(node_turn(p, a.0, a.1, a.2, q), degrees)
        })
        .collect()
}

/// Cuts the outline at its ends, corners and (closed) first node, and each run at the segment cap.
fn plan_chunks(index: usize, outline: &SimplifyOutline, corners: &[bool], out: &mut Vec<Chunk>) {
    let n = outline.anchors.len();
    if n < 2 || (outline.closed && n < 3) {
        return;
    }
    let mut cuts: Vec<usize> = vec![0];
    cuts.extend((1..n).filter(|&k| corners[k]));
    if !outline.closed && cuts.last() != Some(&(n - 1)) {
        cuts.push(n - 1);
    }
    let end = if outline.closed { n } else { n - 1 };
    if cuts.last() != Some(&end) {
        cuts.push(end);
    }
    let tangent_at = |k: usize| -> Option<Vec2> {
        let fixed = !outline.closed && (k == 0 || k == n - 1);
        (!fixed && !corners[k % n])
            .then(|| through(outline, k % n))
            .flatten()
    };
    for pair in cuts.windows(2) {
        let (mut from, to) = (pair[0], pair[1]);
        while from < to {
            let stop = (from + MAX_SEGMENTS).min(to);
            out.push(Chunk {
                outline: index,
                from,
                to: stop,
                start: tangent_at(from),
                end: tangent_at(stop),
            });
            from = stop;
        }
    }
}

struct Range<'a> {
    job: &'a SimplifyJob,
    chunk: &'a Chunk,
    points: &'a [kurbo::Point],
    at: &'a [usize],
}

impl Range<'_> {
    /// The nodes `lo..=hi` (unrolled source indices) as fitted, cut at the middle while the fit
    /// misses the tolerance, else the source's own nodes.
    fn fit(
        &self,
        lo: usize,
        hi: usize,
        depth: u32,
        start: Option<Vec2>,
        end: Option<Vec2>,
        split: bool,
    ) -> Vec<SimplifiedNode> {
        let tol = self.job.options.tolerance.as_mm();
        let piece = &self.points[self.at[lo - self.chunk.from]..=self.at[hi - self.chunk.from]];
        let kurbo_dir = |v: Option<Vec2>| v.map(|v| kurbo::Vec2::new(v.x, v.y));
        let limit = CHECK_FRACTION * tol;
        // A polygon source is faceted: the smooth fit bulges past its chords, so a miss is
        // first answered with a tighter fit of the same run, then by cutting it.
        // A closed run that starts and ends at the same node must keep three nodes once joined
        // (four here, the first twice), so a coarser fit of the whole loop is not accepted.
        let whole_loop = hi - lo == self.job.outlines[self.chunk.outline].anchors.len();
        let enough = if whole_loop { 4 } else { 2 };
        for fraction in FIT_FRACTIONS.iter().take(if split { 0 } else { 3 }) {
            let path = fit_piece_between(piece, *fraction * tol, kurbo_dir(start), kurbo_dir(end));
            let flat = flatten_bez(&path, FIT_FLATTEN * tol);
            if all_within(piece, &flat, limit) && all_within(&flat, piece, limit) {
                let nodes = nodes_of(&path, lo, hi, self.job, self.chunk.outline);
                if nodes.len() < enough {
                    continue;
                }
                if nodes.len() < hi - lo + 1 {
                    return nodes;
                }
                return self.original(lo, hi);
            }
        }
        if depth < MAX_CUTS && hi - lo >= 2 {
            let mid = usize::midpoint(lo, hi);
            let seam = self.job.tangent(
                self.chunk.outline,
                mid % self.job.outlines[self.chunk.outline].anchors.len(),
            );
            let right = self.fit(mid, hi, depth + 1, seam, end, false);
            let mut left = self.fit(lo, mid, depth + 1, start, seam, false);
            if whole_loop && left.len() + right.len() < enough + 1 && mid - lo >= 2 {
                left = self.fit(lo, mid, depth + 1, start, seam, true);
            }
            if let (Some(joint), Some(first)) = (left.last_mut(), right.first()) {
                joint.handle_out = first.handle_out;
            }
            left.extend(right.into_iter().skip(1));
            return left;
        }
        self.original(lo, hi)
    }

    fn original(&self, lo: usize, hi: usize) -> Vec<SimplifiedNode> {
        let outline = &self.job.outlines[self.chunk.outline];
        let n = outline.anchors.len();
        (lo..=hi)
            .map(|k| {
                let a = outline.anchors[k % n];
                let corner = self.job.corners[self.chunk.outline][k % n]
                    || (k > lo && k < hi && {
                        let (p, q) = (
                            outline.anchors[(k + n - 1) % n].0,
                            outline.anchors[(k + 1) % n].0,
                        );
                        node_turn(p, a.0, a.1, a.2, q) > KEPT_CORNER_DEGREES
                    });
                SimplifiedNode {
                    source: Some(k % n),
                    point: a.0,
                    handle_in: a.1,
                    handle_out: a.2,
                    corner,
                }
            })
            .collect()
    }
}

/// The fitted path as nodes; the first and last are the source nodes `lo` and `hi`.
fn nodes_of(
    path: &BezPath,
    lo: usize,
    hi: usize,
    job: &SimplifyJob,
    outline: usize,
) -> Vec<SimplifiedNode> {
    let n = job.outlines[outline].anchors.len();
    let triples = anchors_of(path, false);
    let count = triples.len();
    triples
        .into_iter()
        .enumerate()
        .map(|(i, (point, handle_in, handle_out))| {
            let source = if i == 0 {
                Some(lo % n)
            } else if i + 1 == count {
                Some(hi % n)
            } else {
                None
            };
            let corner = source.is_some_and(|s| job.corners[outline][s]);
            SimplifiedNode {
                source,
                point,
                handle_in,
                handle_out,
                corner,
            }
        })
        .collect()
}

pub(crate) fn flatten_bez(path: &BezPath, tolerance: f64) -> Vec<kurbo::Point> {
    let mut points: Vec<kurbo::Point> = Vec::new();
    kurbo::flatten(path.iter(), tolerance, |el| match el {
        PathEl::MoveTo(p) | PathEl::LineTo(p) => points.push(p),
        _ => {}
    });
    points
}

fn distance_to_segment(p: kurbo::Point, a: kurbo::Point, b: kurbo::Point) -> f64 {
    let ab = b - a;
    let length2 = ab.hypot2();
    let t = if length2 > 0.0 {
        ((p - a).dot(ab) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p - (a + ab * t)).hypot()
}

/// The nearest distance of each of `points` to the polyline `poly`, found walking along it (an
/// upper bound of the true distance), the largest first. `hint` is where the walk starts and
/// `worst` the largest distance so far; returns the walk's new hint and the new largest distance,
/// so a long list can be scanned in pieces.
pub(crate) fn scan_piece(
    points: &[kurbo::Point],
    poly: &[kurbo::Point],
    mut hint: usize,
    mut worst: f64,
) -> (usize, f64) {
    let segments = poly.len().saturating_sub(1);
    if segments == 0 {
        return (hint, f64::INFINITY);
    }
    for &p in points {
        let (mut best, mut best_at) = (f64::INFINITY, hint.saturating_sub(LOOK));
        let mut k = best_at;
        while k < segments {
            let d = distance_to_segment(p, poly[k], poly[k + 1]);
            if d < best {
                (best, best_at) = (d, k);
            }
            if k > best_at + LOOK {
                break;
            }
            k += 1;
        }
        worst = worst.max(best);
        hint = best_at;
    }
    (hint, worst)
}

/// The largest nearest distance of `points` to `poly`; stops early once it passes `limit`.
fn max_distance(points: &[kurbo::Point], poly: &[kurbo::Point], limit: f64) -> f64 {
    let (mut hint, mut worst) = (0, 0.0_f64);
    for piece in points.chunks(SCAN_PIECE) {
        (hint, worst) = scan_piece(piece, poly, hint, worst);
        if worst > limit {
            break;
        }
    }
    worst
}

fn all_within(points: &[kurbo::Point], poly: &[kurbo::Point], limit: f64) -> bool {
    max_distance(points, poly, limit) <= limit
}

fn polyline(anchors: &[OutlineTriple], closed: bool, mm: f64) -> Vec<kurbo::Point> {
    let mut flat = flatten_outline(anchors, closed, Tolerance::from_mm(mm));
    if closed && let Some(&first) = flat.first() {
        flat.push(first);
    }
    flat.iter().map(|p| kurbo::Point::new(p.x, p.y)).collect()
}

fn triples(nodes: &[SimplifiedNode]) -> Vec<OutlineTriple> {
    nodes
        .iter()
        .map(|n| (n.point, n.handle_in, n.handle_out))
        .collect()
}

/// Whether the new closed outline keeps the orientation and the area within tolerance times length.
fn keeps_area(outline: &SimplifyOutline, nodes: &[SimplifiedNode], tolerance: f64) -> bool {
    let flat = |a: &[OutlineTriple]| {
        flatten_outline(
            a,
            true,
            Tolerance::from_mm(MEASURE_MM.max(SOURCE_FLATTEN * tolerance)),
        )
    };
    let (old, new) = (flat(&outline.anchors), flat(&triples(nodes)));
    let (before, after) = (signed_area_mm2(&old), signed_area_mm2(&new));
    let length: f64 = (0..old.len())
        .map(|i| {
            let (a, b) = (old[i], old[(i + 1) % old.len()]);
            libm::hypot(b.x - a.x, b.y - a.y)
        })
        .sum();
    before.signum() == after.signum() && (after - before).abs() <= tolerance * length
}
