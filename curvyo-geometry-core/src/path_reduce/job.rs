//! The stepped job that builds the removal order of one path (ADR 0110 decisions 3 to 5).

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use curvyo_document_core::{Point, Tolerance, Vec2};

use super::order::{OrderRing, ReductionOrder, Removal};
use super::span_fit::{eval, span_fit};
use super::span_grid::SpanGrid;
use crate::flatten_outline;
use crate::node_turn::{arriving_direction, leaving_direction, node_turn};
use crate::path_simplify::{
    KEPT_CORNER_DEGREES, Progress, SimplifyOutline, corner_flags, scan_piece, through,
};

/// Samples per original segment when a stretch is costed.
const SAMPLES_PER_SEGMENT: usize = 8;
/// Points of a fitted span in the crossing grid: per merged segment, within these limits.
const SPAN_POINTS: (usize, usize) = (8, 64);
/// The flattening of the readout, in millimetres.
const MEASURE_MM: f64 = 0.001;
/// The longest stretch one removal may merge, in source segments: a removal costs its stretch, so
/// this keeps a step of the stepped job within a frame on a path of 100 000 nodes. The slider then
/// stops where the stretches reach it, as at a crossing.
const MAX_STRETCH_SEGMENTS: usize = 6000;
/// Units a cost evaluation spends beyond its samples.
const EVALUATION_UNITS: usize = 8;

/// The step the removal cost is rounded to for ordering, in mm²: far below any real difference of
/// two stretches and far above the rounding noise two platforms' maths can disagree by, so costs
/// equal up to that noise tie and the node index decides.
const COST_STEP: f64 = 1e-9;

fn quantize(area: f64) -> i64 {
    // Saturating cast: a NaN or huge area sorts last.
    #[allow(clippy::cast_possible_truncation)]
    {
        (area / COST_STEP).round() as i64
    }
}

/// What to reduce with.
#[derive(Debug, Clone, Copy)]
pub struct ReductionOptions {
    /// A node turning by at least this many degrees is a corner: its tangents stay one-sided and,
    /// with `keep_corners`, it goes only after every other node.
    pub corner_degrees: f64,
    /// Take corners last.
    pub keep_corners: bool,
}

/// One heap entry; the smallest key pops first.
struct Entry {
    class: u8,
    /// The cost in units of `COST_STEP`: the order must not follow the last bits of the area.
    cost: i64,
    ring: u32,
    node: u32,
    generation: u32,
    handle_out: kurbo::Vec2,
    handle_in: kurbo::Vec2,
}

impl Entry {
    fn key(&self, other: &Self) -> Ordering {
        self.class
            .cmp(&other.class)
            .then(self.cost.cmp(&other.cost))
            .then(self.ring.cmp(&other.ring))
            .then(self.node.reverse_bits().cmp(&other.node.reverse_bits()))
    }
}

impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        self.key(other) == Ordering::Equal
    }
}
impl Eq for Entry {}
impl PartialOrd for Entry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Entry {
    fn cmp(&self, other: &Self) -> Ordering {
        // BinaryHeap is a max-heap: reverse so the smallest key is on top.
        other.key(self)
    }
}

struct Ring {
    outline: SimplifyOutline,
    corner: Vec<bool>,
    kind: Vec<bool>,
    tan_out: Vec<Option<kurbo::Vec2>>,
    tan_in: Vec<Option<kurbo::Vec2>>,
    next: Vec<usize>,
    prev: Vec<usize>,
    alive: Vec<bool>,
    generation: Vec<u32>,
    count: usize,
    floor: usize,
    span: Vec<u32>,
    removable: Vec<bool>,
}

fn k_point(p: Point) -> kurbo::Point {
    kurbo::Point::new(p.x, p.y)
}

fn k_vec(v: Vec2) -> kurbo::Vec2 {
    kurbo::Vec2::new(v.x, v.y)
}

impl Ring {
    fn new(outline: SimplifyOutline, degrees: f64) -> Self {
        let n = outline.anchors.len();
        let corner = corner_flags(&outline, degrees);
        let mut kind = vec![false; n];
        let mut tan_out = vec![None; n];
        let mut tan_in = vec![None; n];
        for k in 0..n {
            let (prev, a, next) = (
                outline.anchors[(k + n - 1) % n].0,
                outline.anchors[k],
                outline.anchors[(k + 1) % n].0,
            );
            let interior = outline.closed || (k > 0 && k + 1 < n);
            kind[k] = corner[k]
                || (interior && node_turn(prev, a.0, a.1, a.2, next) > KEPT_CORNER_DEGREES);
            let smooth = if interior && !corner[k] {
                through(&outline, k)
            } else {
                None
            };
            tan_out[k] = smooth
                .or_else(|| leaving_direction(a.0, a.2, next))
                .map(k_vec);
            tan_in[k] = smooth
                .or_else(|| arriving_direction(prev, a.0, a.1))
                .map(k_vec);
        }
        let floor = if outline.closed { 3 } else { 2 };
        let workable = n > floor;
        let removable = (0..n)
            .map(|k| {
                workable
                    && if outline.closed {
                        k != 0
                    } else {
                        k != 0 && k + 1 != n
                    }
            })
            .collect();
        Self {
            outline,
            corner,
            kind,
            tan_out,
            tan_in,
            next: (0..n).map(|k| (k + 1) % n).collect(),
            prev: (0..n).map(|k| (k + n - 1) % n).collect(),
            alive: vec![true; n],
            generation: vec![0; n],
            count: n,
            floor,
            span: vec![0; n],
            removable,
        }
    }

    fn n(&self) -> usize {
        self.outline.anchors.len()
    }

    /// Source segments between the live nodes `p` and `q`.
    fn segments(&self, p: usize, q: usize) -> usize {
        if q > p { q - p } else { q + self.n() - p }
    }

    /// The control points of source segment `from -> from + 1`.
    fn segment(&self, from: usize) -> [Point; 4] {
        let n = self.n();
        let (a, b) = (
            self.outline.anchors[from % n],
            self.outline.anchors[(from + 1) % n],
        );
        [
            a.0,
            Point::new(a.0.x + a.2.x, a.0.y + a.2.y),
            Point::new(b.0.x + b.1.x, b.0.y + b.1.y),
            b.0,
        ]
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Spans,
    Costs,
    Run,
    Done,
}

/// The removal order of one path (all its outlines), built in steps a caller runs with a budget per
/// frame. The result does not depend on how the units are spent.
pub struct ReductionJob {
    rings: Vec<Ring>,
    options: ReductionOptions,
    grid: SpanGrid,
    heap: BinaryHeap<Entry>,
    removals: Vec<Removal>,
    phase: Phase,
    offsets: Vec<usize>,
    cursor: usize,
    class0_alive: usize,
    class0_total: usize,
    scratch: Vec<kurbo::Point>,
}

fn cubic_points(p: [Point; 4], count: usize) -> Vec<kurbo::Point> {
    let c = [k_point(p[0]), k_point(p[1]), k_point(p[2]), k_point(p[3])];
    (0..=count)
        .map(|j| {
            if j == count {
                c[3]
            } else {
                #[allow(clippy::cast_precision_loss)]
                eval(c, j as f64 / count as f64)
            }
        })
        .collect()
}

impl ReductionJob {
    /// A job over the outlines of one path; nothing is computed until [`step`](Self::step).
    #[must_use]
    pub fn new(outlines: Vec<SimplifyOutline>, options: ReductionOptions) -> Self {
        let rings: Vec<Ring> = outlines
            .into_iter()
            .map(|o| Ring::new(o, options.corner_degrees))
            .collect();
        let mut offsets = vec![0];
        let mut bounds = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for ring in &rings {
            offsets.push(offsets[offsets.len() - 1] + ring.n());
            for a in &ring.outline.anchors {
                for p in [
                    a.0,
                    Point::new(a.0.x + a.1.x, a.0.y + a.1.y),
                    Point::new(a.0.x + a.2.x, a.0.y + a.2.y),
                ] {
                    bounds[0] = bounds[0].min(p.x);
                    bounds[1] = bounds[1].min(p.y);
                    bounds[2] = bounds[2].max(p.x);
                    bounds[3] = bounds[3].max(p.y);
                }
            }
        }
        let total = offsets[offsets.len() - 1];
        if total == 0 || !bounds.iter().all(|b| b.is_finite()) {
            bounds = [0.0; 4];
        }
        let mut class0_total = 0;
        for ring in &rings {
            for k in 0..ring.n() {
                if ring.removable[k] && !(options.keep_corners && ring.corner[k]) {
                    class0_total += 1;
                }
            }
        }
        Self {
            rings,
            options,
            grid: SpanGrid::new(bounds, total),
            heap: BinaryHeap::new(),
            removals: Vec::new(),
            phase: Phase::Spans,
            offsets,
            cursor: 0,
            class0_alive: class0_total,
            class0_total,
            scratch: Vec::new(),
        }
    }

    fn total(&self) -> usize {
        self.offsets[self.offsets.len() - 1]
    }

    fn locate(&self, flat: usize) -> (usize, usize) {
        let ring = self.offsets.partition_point(|&o| o <= flat) - 1;
        (ring, flat - self.offsets[ring])
    }

    fn class_of(&self, ring: usize, node: usize) -> u8 {
        u8::from(self.options.keep_corners && self.rings[ring].corner[node])
    }

    /// Does up to about `budget` units of work (at least one item per call) and says whether more
    /// is left. A unit is a sample of a stretch.
    pub fn step(&mut self, budget: usize) -> Progress {
        let mut spent = 0_usize;
        while spent == 0 || spent < budget {
            match self.phase {
                Phase::Spans => {
                    if self.cursor >= self.total() {
                        self.phase = Phase::Costs;
                        self.cursor = 0;
                        continue;
                    }
                    let (r, k) = self.locate(self.cursor);
                    let ring = &self.rings[r];
                    if ring.closed_or_has_segment(k) {
                        let seg = ring.segment(k);
                        let straight = seg[1] == seg[0] && seg[2] == seg[3];
                        let poly = if straight {
                            vec![k_point(seg[0]), k_point(seg[3])]
                        } else {
                            cubic_points(seg, SAMPLES_PER_SEGMENT)
                        };
                        let id = self.grid.add(poly);
                        self.rings[r].span[k] = id;
                    }
                    self.cursor += 1;
                    spent += SAMPLES_PER_SEGMENT;
                }
                Phase::Costs => {
                    if self.cursor >= self.total() {
                        self.phase = Phase::Run;
                        continue;
                    }
                    let (r, k) = self.locate(self.cursor);
                    spent += self.push_candidate(r, k);
                    self.cursor += 1;
                }
                Phase::Run => spent += self.remove_next(),
                Phase::Done => return Progress::Done,
            }
        }
        if self.phase == Phase::Done {
            Progress::Done
        } else {
            Progress::Working
        }
    }

    /// The order; `None` before [`step`](Self::step) said `Done`.
    #[must_use]
    pub fn finish(self) -> Option<ReductionOrder> {
        (self.phase == Phase::Done).then(|| ReductionOrder {
            rings: self
                .rings
                .into_iter()
                .map(|ring| OrderRing {
                    outline: ring.outline,
                    kind: ring.kind,
                    corner: ring.corner,
                })
                .collect(),
            removals: self.removals,
            non_corner_nodes: self.class0_total,
            keep_corners: self.options.keep_corners,
        })
    }

    /// The span cubic and cost of removing `node`, pushed on the heap; returns the units spent.
    fn push_candidate(&mut self, r: usize, node: usize) -> usize {
        let ring = &self.rings[r];
        if !ring.alive[node] || !ring.removable[node] || ring.count <= ring.floor {
            return 1;
        }
        let (p, q) = (ring.prev[node], ring.next[node]);
        if ring.segments(p, q) > MAX_STRETCH_SEGMENTS {
            return 1;
        }
        let mut samples = std::mem::take(&mut self.scratch);
        self.gather(r, p, q, &mut samples);
        let ring = &self.rings[r];
        let fit = span_fit(&samples, ring.tan_out[p], ring.tan_in[q]);
        let units = samples.len() + EVALUATION_UNITS;
        self.scratch = samples;
        let ring = &self.rings[r];
        self.heap.push(Entry {
            class: self.class_of(r, node),
            cost: quantize(fit.area),
            ring: u32::try_from(r).unwrap_or(u32::MAX),
            node: u32::try_from(node).unwrap_or(u32::MAX),
            generation: ring.generation[node],
            handle_out: fit.handle_out,
            handle_in: fit.handle_in,
        });
        units
    }

    /// The samples of the source stretch from `p` to `q`.
    fn gather(&self, r: usize, p: usize, q: usize, out: &mut Vec<kurbo::Point>) {
        out.clear();
        let ring = &self.rings[r];
        for s in 0..ring.segments(p, q) {
            let seg = ring.segment(p + s);
            let straight = seg[1] == seg[0] && seg[2] == seg[3];
            for j in 0..SAMPLES_PER_SEGMENT {
                #[allow(clippy::cast_precision_loss)]
                let t = j as f64 / SAMPLES_PER_SEGMENT as f64;
                if straight {
                    out.push(kurbo::Point::new(
                        seg[0].x + (seg[3].x - seg[0].x) * t,
                        seg[0].y + (seg[3].y - seg[0].y) * t,
                    ));
                } else {
                    out.push(eval(
                        [
                            k_point(seg[0]),
                            k_point(seg[1]),
                            k_point(seg[2]),
                            k_point(seg[3]),
                        ],
                        t,
                    ));
                }
            }
        }
        out.push(k_point(ring.outline.anchors[q].0));
    }

    /// The polyline of the fitted cubic from `p` to `q` for the crossing grid.
    fn span_poly(
        &self,
        r: usize,
        p: usize,
        q: usize,
        h_out: kurbo::Vec2,
        h_in: kurbo::Vec2,
    ) -> Vec<kurbo::Point> {
        let ring = &self.rings[r];
        let (a, b) = (ring.outline.anchors[p].0, ring.outline.anchors[q].0);
        let count = (ring.segments(p, q) * 4).clamp(SPAN_POINTS.0, SPAN_POINTS.1);
        cubic_points(
            [
                a,
                Point::new(a.x + h_out.x, a.y + h_out.y),
                Point::new(b.x + h_in.x, b.y + h_in.y),
                b,
            ],
            count,
        )
    }

    /// Pops until one removal is taken (or the sequence ends); returns the units spent.
    fn remove_next(&mut self) -> usize {
        let mut spent = 1;
        loop {
            let Some(entry) = self.heap.pop() else {
                self.phase = Phase::Done;
                return spent;
            };
            let (r, i) = (entry.ring as usize, entry.node as usize);
            let ring = &self.rings[r];
            if !ring.alive[i] || ring.generation[i] != entry.generation || ring.count <= ring.floor
            {
                spent += 1;
                continue;
            }
            if entry.class == 1 && self.class0_alive > 0 {
                // Only blocked ordinary nodes are left: corners wait for every other node.
                self.heap.clear();
                self.phase = Phase::Done;
                return spent;
            }
            let (p, q) = (ring.prev[i], ring.next[i]);
            let poly = self.span_poly(r, p, q, entry.handle_out, entry.handle_in);
            let skip = [
                ring.span[ring.prev[p]],
                ring.span[p],
                ring.span[i],
                ring.span[q],
            ];
            let (span_p, span_i) = (ring.span[p], ring.span[i]);
            spent += poly.len() * 2;
            let new = self.grid.crossings(&poly, &skip);
            if new > 0 {
                let before = self.grid.poly(span_p).to_vec();
                let after = self.grid.poly(span_i).to_vec();
                let old = self.grid.crossings(&before, &skip) + self.grid.crossings(&after, &skip);
                if new > old {
                    continue;
                }
            }
            let deviation_mm = self.deviation(r, p, q, entry.handle_out, entry.handle_in);
            spent += poly.len() * 4;
            self.removals.push(Removal {
                outline: entry.ring,
                node: entry.node,
                prev: u32::try_from(p).unwrap_or(u32::MAX),
                next: u32::try_from(q).unwrap_or(u32::MAX),
                handle_out: Vec2::new(entry.handle_out.x, entry.handle_out.y),
                handle_in: Vec2::new(entry.handle_in.x, entry.handle_in.y),
                deviation_mm,
                corner: entry.class == 1,
            });
            self.grid.remove(span_p);
            self.grid.remove(span_i);
            let id = self.grid.add(poly);
            let ring = &mut self.rings[r];
            ring.span[p] = id;
            ring.next[p] = q;
            ring.prev[q] = p;
            ring.alive[i] = false;
            ring.count -= 1;
            ring.generation[p] += 1;
            ring.generation[q] += 1;
            if entry.class == 0 {
                self.class0_alive -= 1;
            }
            spent += self.push_candidate(r, p);
            spent += self.push_candidate(r, q);
            return spent;
        }
    }

    /// The deviation of the stretch `p..q` replaced by the cubic with these handles.
    fn deviation(
        &self,
        r: usize,
        p: usize,
        q: usize,
        h_out: kurbo::Vec2,
        h_in: kurbo::Vec2,
    ) -> f64 {
        let ring = &self.rings[r];
        let n = ring.n();
        let triples: Vec<_> = (p..=p + ring.segments(p, q))
            .map(|k| ring.outline.anchors[k % n])
            .collect();
        stretch_deviation(
            &triples,
            Vec2::new(h_out.x, h_out.y),
            Vec2::new(h_in.x, h_in.y),
        )
    }
}

/// The largest two-sided distance between the source stretch `triples` (anchors with their
/// handles, first to last) and the cubic from its first to its last anchor with the handles
/// `h_out` and `h_in`, both flattened to 0.001 mm (an upper bound: the distances are found
/// walking along the polylines).
pub(crate) fn stretch_deviation(triples: &[(Point, Vec2, Vec2)], h_out: Vec2, h_in: Vec2) -> f64 {
    let source: Vec<kurbo::Point> = flatten_outline(triples, false, Tolerance::from_mm(MEASURE_MM))
        .iter()
        .map(|pt| k_point(*pt))
        .collect();
    let (a, b) = (triples[0].0, triples[triples.len() - 1].0);
    // The kernel's own flattening, not `kurbo::flatten`: that one calls `powf`, which platform
    // math libraries round differently, and the removal order must not depend on the platform.
    let fitted: Vec<kurbo::Point> = flatten_outline(
        &[(a, Vec2::ZERO, h_out), (b, h_in, Vec2::ZERO)],
        false,
        Tolerance::from_mm(MEASURE_MM),
    )
    .iter()
    .map(|pt| k_point(*pt))
    .collect();
    if source.len() < 2 || fitted.len() < 2 {
        return 0.0;
    }
    let (_, forward) = scan_piece(&source, &fitted, 0, 0.0);
    let (_, both) = scan_piece(&fitted, &source, 0, forward);
    // The polylines are within the flattening of their curves: add it, so the readout stays an
    // upper bound of the true distance (and a straight, exact stretch says 0).
    if both < 1e-9 {
        0.0
    } else {
        both + 2.0 * MEASURE_MM
    }
}

impl Ring {
    /// Whether source segment `k` exists (an open outline has none after its last node).
    fn closed_or_has_segment(&self, k: usize) -> bool {
        self.outline.closed || k + 1 < self.n()
    }
}

/// The order of one path in one go; see [`ReductionJob`] for the stepped form.
#[must_use]
pub fn reduce_order(outlines: Vec<SimplifyOutline>, options: ReductionOptions) -> ReductionOrder {
    let mut job = ReductionJob::new(outlines, options);
    while job.step(usize::MAX) == Progress::Working {}
    // invariant: step returned Done, so the order is there.
    job.finish().unwrap_or_default()
}
