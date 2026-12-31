//! The plotter job: one builder for the Toolpath view and both writers (`specs/0159-cutting-plotter`
//! criteria 9, 10, 14, 15, 33 to 35, 39, `adrs.md` PL5, PL13): items flattened to µm with
//! Perforate's dashes, ordered by `path_order`, run through the knife path and repeated per pass.

use curvyo_document_core::Tolerance;
use curvyo_geometry_core::{OutlineTriple, PointUm, flatten_outline};

pub use crate::job_assemble::{PathOperation, build_job, order_job};
use crate::operation::{CutterSettings, OpKind};
use crate::operation_options::{DashLengths, PathOptions};
use crate::perforate::dashes;

/// The flattening tolerance: with the 0.0005 mm of µm rounding a written point stays within
/// 0.01 mm of the curve (criterion 15, as the laser's).
pub const FLATTEN_MM: f64 = 0.0095;

/// One outline of an item in page mm, Y down from the mat origin.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemOutline {
    /// The anchors with their handles.
    pub anchors: Vec<OutlineTriple>,
    /// Whether it is closed.
    pub closed: bool,
}

/// One item of an operation: its outlines (Cut and Draw both follow the item's own path,
/// `adrs.md` PL8) and its stacking order.
#[derive(Debug, Clone, PartialEq)]
pub struct JobItem {
    /// The outlines.
    pub outlines: Vec<ItemOutline>,
    /// The stacking order, the order's tie-breaker.
    pub stacking: u32,
    /// The design it belongs to, the key of its top-level item or group (criterion 105).
    pub design: u32,
}

/// One operation of the job, in run order.
#[derive(Debug, Clone, PartialEq)]
pub struct JobOperation {
    /// The operation's name ("Cut 1").
    pub name: String,
    /// Its kind.
    pub kind: OpKind,
    /// Its numbers.
    pub settings: CutterSettings,
    /// Its path options, the knife's as the page applies them ([`PathOptions::for_output`]).
    pub options: PathOptions,
    /// Its items.
    pub items: Vec<JobItem>,
    /// The linked material's Design Space setting (else its name) the group label gains
    /// (criterion 60); `None` without a material.
    pub material: Option<String>,
}

/// One operation as built: its paths in run order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationRun {
    /// The name.
    pub name: String,
    /// The kind.
    pub kind: OpKind,
    /// The numbers.
    pub settings: CutterSettings,
    /// The path options.
    pub options: PathOptions,
    /// The paths in run order, each once.
    pub paths: Vec<RunPath>,
    /// The linked material's Design Space text (criterion 60).
    pub material: Option<String>,
}

/// One path of an operation as the holder runs it: its tool-down pieces in order, one for a
/// whole path, one per dash for Perforate (criterion 41).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunPath {
    /// The pieces; a closed whole path ends on its start.
    pub pieces: Vec<Vec<PointUm>>,
}

impl RunPath {
    /// A path cut in one piece.
    #[must_use]
    pub fn whole(points: Vec<PointUm>) -> Self {
        Self {
            pieces: vec![points],
        }
    }
}

impl OperationRun {
    /// Whether it cuts through: a Cut with Depth Cut through (criterion 108).
    #[must_use]
    pub fn cuts_through(&self) -> bool {
        self.kind == OpKind::Cut && self.options.depth.depth == crate::Depth::Through
    }

    /// The pressure written: the Through pressure on Cut through, else Pressure (criterion 108).
    #[must_use]
    pub fn pressure(&self) -> crate::PressurePct {
        if self.kind == OpKind::Cut {
            self.options.depth.pressure(self.settings.pressure)
        } else {
            self.settings.pressure
        }
    }

    /// How often each path runs in a row: the passes, one for Draw (criteria 14, 33).
    #[must_use]
    pub fn passes(&self) -> usize {
        if self.kind.has_passes() {
            usize::from(self.settings.passes.get())
        } else {
            1
        }
    }

    /// The paths as the machine runs them: each path [`Self::passes`] times in a row.
    pub fn runs(&self) -> impl Iterator<Item = &RunPath> {
        self.paths
            .iter()
            .flat_map(|path| std::iter::repeat_n(path, self.passes()))
    }
}

/// What a move does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveKind {
    /// The tool is down for operation `op` (its index in the job).
    Work {
        /// The operation's index.
        op: usize,
    },
    /// The tool is up between two paths.
    Travel,
    /// The tool is up between two dashes of one path of operation `op`: on the path, so neither
    /// drawn as travel nor counted in a length, but timed (criterion 39).
    Lift {
        /// The operation's index.
        op: usize,
    },
}

/// One straight move of the job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobMove {
    /// What it does.
    pub kind: MoveKind,
    /// Where it starts.
    pub from: PointUm,
    /// Where it ends.
    pub to: PointUm,
}

/// The built job.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CutterJob {
    /// The operations with paths, in run order.
    pub operations: Vec<OperationRun>,
}

impl CutterJob {
    /// Every move from the mat origin: travel to each path's start, a lift to each further
    /// dash of it in every pass, then the pieces' segments.
    #[must_use]
    pub fn moves(&self) -> Vec<JobMove> {
        let mut out = Vec::new();
        let mut head = PointUm::new(0, 0);
        for (op, run) in self.operations.iter().enumerate() {
            for path in &run.paths {
                // Between the dashes of one path, its passes included, the knife lifts.
                let pieces = std::iter::repeat_n(&path.pieces, run.passes()).flatten();
                for (index, piece) in pieces.enumerate() {
                    let Some(&start) = piece.first() else {
                        continue;
                    };
                    if start != head {
                        out.push(JobMove {
                            kind: if index == 0 || path.pieces.len() == 1 {
                                MoveKind::Travel
                            } else {
                                MoveKind::Lift { op }
                            },
                            from: head,
                            to: start,
                        });
                    }
                    for pair in piece.windows(2) {
                        out.push(JobMove {
                            kind: MoveKind::Work { op },
                            from: pair[0],
                            to: pair[1],
                        });
                    }
                    head = piece.last().copied().unwrap_or(head);
                }
            }
        }
        out
    }

    /// The tool-down lengths, the blade's (Cut, Perforate) and the pen's and scoring tool's
    /// (Draw, Score, Proposal), and the travel length, in mm; lifts count in none.
    #[must_use]
    pub fn lengths_mm(&self) -> Lengths {
        let mut lengths = Lengths::default();
        for m in self.moves() {
            let d = m.from.distance_mm(m.to);
            match m.kind {
                MoveKind::Travel => lengths.travel += d,
                MoveKind::Lift { .. } => {}
                MoveKind::Work { op } if self.operations[op].kind.is_cutting() => lengths.cut += d,
                MoveKind::Work { .. } => lengths.draw += d,
            }
        }
        lengths
    }

    /// The time in seconds: every move at the speed of the operation it belongs to, a travel at
    /// the speed of the operation it leads into (Proposal; HPGL `VS` sets one speed for both).
    #[must_use]
    pub fn seconds(&self) -> f64 {
        self.axis_total(crate::PlayAxis::Seconds)
    }

    /// Whether the job runs nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.operations.iter().all(|run| run.paths.is_empty())
    }
}

/// The lengths of a job in mm.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Lengths {
    /// Cut and Perforate, blade down.
    pub cut: f64,
    /// Draw and Score, pen or scoring tool down.
    pub draw: f64,
    /// Travel, tool up.
    pub travel: f64,
}

/// The knife-tip paths of one item (`adrs.md` PL12, PL13): each outline flattened and rounded to
/// µm with repeats removed, an outline with fewer than two distinct points left out, cut into
/// Perforate's dashes when `dash` is given. The job and the Operations view both read it, so the
/// view draws exactly the job's work moves.
#[must_use]
pub fn item_paths(item: &JobItem, dash: Option<DashLengths>) -> Vec<ItemPath> {
    item.outlines
        .iter()
        .filter_map(|outline| {
            let points = flat(outline)?;
            Some(ItemPath {
                dashes: dash.map_or_else(Vec::new, |d| dashes(&points, outline.closed, d)),
                points,
                closed: outline.closed,
            })
        })
        .collect()
}

/// One knife-tip path of an item in µm, page frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemPath {
    /// The points; a closed path does not repeat its first point.
    pub points: Vec<PointUm>,
    /// Whether the tool returns to the first point.
    pub closed: bool,
    /// Perforate's dashes in the path's drawn direction; empty when the path is cut whole.
    pub dashes: Vec<Vec<PointUm>>,
}

/// The outline flattened and rounded to µm with repeats removed, `None` with fewer than two
/// distinct points.
fn flat(outline: &ItemOutline) -> Option<Vec<PointUm>> {
    let points = flatten_outline(
        &outline.anchors,
        outline.closed,
        Tolerance::from_mm(FLATTEN_MM),
    );
    let mut out: Vec<PointUm> = Vec::new();
    for point in points.into_iter().map(PointUm::of_mm) {
        if out.last() != Some(&point) {
            out.push(point);
        }
    }
    if outline.closed && out.len() > 1 && out.first() == out.last() {
        out.pop();
    }
    (out.len() >= 2).then_some(out)
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::{Point, Vec2};

    use super::*;
    use crate::builtins::GENERIC_HPGL_CUTTER;
    use crate::numbers::Passes;

    pub(crate) fn square(x: f64, y: f64, size: f64) -> ItemOutline {
        let p = |x, y| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO);
        ItemOutline {
            anchors: vec![
                p(x, y),
                p(x + size, y),
                p(x + size, y + size),
                p(x, y + size),
            ],
            closed: true,
        }
    }

    fn op(kind: OpKind, passes: u64, outlines: Vec<ItemOutline>) -> JobOperation {
        let mut settings = CutterSettings::defaults(&GENERIC_HPGL_CUTTER.profile().values);
        settings.passes = Passes::new(passes).unwrap();
        JobOperation {
            name: kind.label().to_owned(),
            kind,
            settings,
            options: PathOptions::default(),
            items: vec![JobItem {
                outlines,
                stacking: 0,
                design: 0,
            }],
            material: None,
        }
    }

    #[test]
    fn passes_repeat_each_cut_path_in_a_row_on_the_same_points() {
        let job = build_job(&[op(OpKind::Cut, 2, vec![square(10.0, 10.0, 50.0)])]);
        let paths: Vec<_> = job.operations[0].runs().collect();
        assert_eq!(paths.len(), 2, "criterion 14");
        assert_eq!(paths[0], paths[1]);
        let piece = &paths[0].pieces[0];
        assert_eq!(piece.first(), piece.last(), "closed");
        assert_eq!(
            piece[0],
            PointUm::new(10_000, 10_000),
            "nearest to the origin"
        );
    }

    #[test]
    fn the_moves_and_lengths_follow_the_paths() {
        let job = build_job(&[
            op(OpKind::Draw, 1, vec![square(0.0, 0.0, 10.0)]),
            op(OpKind::Cut, 1, vec![square(20.0, 0.0, 10.0)]),
        ]);
        let lengths = job.lengths_mm();
        assert!((lengths.draw - 40.0).abs() < 1e-9);
        assert!((lengths.cut - 40.0).abs() < 1e-9);
        assert!((lengths.travel - 20.0).abs() < 1e-9);
        let seconds = job.seconds();
        assert!((seconds - 100.0 / 200.0).abs() < 1e-9, "{seconds}");
        assert_eq!(job.moves().len(), 9);
    }

    #[test]
    fn perforate_runs_each_dash_with_a_lift_between_and_counts_only_the_dashes() {
        let mut perforate = op(OpKind::Perforate, 2, vec![square(0.0, 0.0, 40.0)]);
        perforate.settings.speed = crate::SpeedMmS::new(100).unwrap();
        let job = build_job(&[perforate]);
        let path = &job.operations[0].paths[0];
        assert_eq!(path.pieces.len(), 53, "criterion 33, on the job's µm moves");
        assert_eq!(path.pieces[0][0], PointUm::new(0, 0));
        for piece in &path.pieces {
            let d: f64 = piece.windows(2).map(|w| w[0].distance_mm(w[1])).sum();
            assert!((d - 2.013).abs() <= 0.005, "{d}");
        }
        let moves = job.moves();
        let lifts = moves
            .iter()
            .filter(|m| matches!(m.kind, MoveKind::Lift { .. }))
            .count();
        assert_eq!(
            lifts,
            2 * 53 - 1,
            "two passes of the dash run, lifts between"
        );
        let lengths = job.lengths_mm();
        assert!((lengths.cut - 2.0 * 53.0 * 160.0 / 159.0 * 2.0).abs() < 0.01);
        assert!(
            lengths.travel.abs() < 1e-9,
            "lifts are no travel (criterion 39)"
        );
        assert!(
            job.seconds() > lengths.cut / 100.0 + 1.0,
            "the lifts are timed at the operation's speed"
        );
    }

    #[test]
    fn a_cut_with_blade_offset_runs_the_holder_path() {
        let mut cut = op(OpKind::Cut, 1, vec![square(0.0, 0.0, 50.0)]);
        cut.options.knife.blade_offset = crate::Hundredths::new(25);
        let job = build_job(&[cut]);
        let piece = &job.operations[0].paths[0].pieces[0];
        assert_eq!(piece[1], PointUm::new(50_250, 0), "criterion 34");
        let corner = piece
            .iter()
            .position(|&p| p == PointUm::new(50_000, 250))
            .unwrap();
        for p in &piece[2..=corner] {
            let r = p.distance_mm(PointUm::new(50_000, 0));
            assert!((r - 0.25).abs() <= 0.0125, "{r}");
        }
    }

    #[test]
    #[allow(clippy::many_single_char_names)]
    fn a_flattened_curve_stays_within_a_hundredth_of_a_millimetre() {
        // A quarter circle of radius 50 mm from (0, 50) to (50, 0) as one cubic.
        let k = 0.552_284_749_8 * 50.0;
        let outline = ItemOutline {
            anchors: vec![
                (Point::new(0.0, 50.0), Vec2::ZERO, Vec2::new(0.0, -k)),
                (Point::new(50.0, 0.0), Vec2::new(-k, 0.0), Vec2::ZERO),
            ],
            closed: false,
        };
        let points = flat(&outline).unwrap();
        assert!(points.len() > 10);
        let cubic = |t: f64| {
            let (a, b, c, d) = ((0.0, 50.0), (0.0, 50.0 - k), (50.0 - k, 0.0), (50.0, 0.0));
            let u = 1.0 - t;
            let f = |p0: f64, p1: f64, p2: f64, p3: f64| {
                u * u * u * p0 + 3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t * p3
            };
            (f(a.0, b.0, c.0, d.0), f(a.1, b.1, c.1, d.1))
        };
        let samples: Vec<(f64, f64)> = (0..=20_000)
            .map(|i| cubic(f64::from(i) / 20_000.0))
            .collect();
        for p in &points {
            let p = p.to_mm();
            let d = samples
                .iter()
                .map(|s| ((s.0 - p.x) * (s.0 - p.x) + (s.1 - p.y) * (s.1 - p.y)).sqrt())
                .fold(f64::MAX, f64::min);
            assert!(d <= 0.01, "criterion 15: {d}");
        }
    }
}
