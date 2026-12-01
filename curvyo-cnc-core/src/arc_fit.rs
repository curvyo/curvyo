//! Arcs in a CNC job's flattened toolpath (`specs/0161-cnc-output` criteria 88 and 90, `adrs.md`
//! CN34): runs of cutting moves at constant Z that lie on a circle become `G2`/`G3` moves, fitted
//! on the numbers the writer will write. Only `+ - * /` and `sqrt` decide, so wasm and native
//! fit alike.

use std::collections::HashMap;
use std::sync::Arc;

use crate::gcode::written;
use crate::job_moves::{ArcTo, Move, MoveKind};
use crate::work::WorkPoint;

/// How far a vertex may lie off the fitted circle in mm.
pub const VERTEX_TOLERANCE_MM: f64 = 0.009;
/// How far a segment's chord may lie off the arc in mm.
pub const CHORD_TOLERANCE_MM: f64 = 0.01;
/// How far the written radii to start and end may differ in mm.
pub const RADIUS_TOLERANCE_MM: f64 = 0.002;
/// The smallest and largest radius fitted in mm.
pub const RADIUS_MM: (f64, f64) = (0.5, 5_000.0);
/// The fewest segments an arc replaces.
const MIN_SEGMENTS: usize = 3;
/// Two Z values this close are one level.
const Z_TOLERANCE_MM: f64 = 0.000_5;

type P2 = (f64, f64);

fn xy(p: WorkPoint) -> P2 {
    (p.x(), p.y())
}

fn sub(a: P2, b: P2) -> P2 {
    (a.0 - b.0, a.1 - b.1)
}

fn cross(a: P2, b: P2) -> f64 {
    a.0 * b.1 - a.1 * b.0
}

fn len(a: P2) -> f64 {
    (a.0 * a.0 + a.1 * a.1).sqrt()
}

/// The centre of the circle through `a`, `b` and `c`; `None` when they lie on a line.
fn circumcentre(a: P2, b: P2, c: P2) -> Option<P2> {
    let (b, c) = (sub(b, a), sub(c, a));
    let d = 2.0 * cross(b, c);
    let (bb, cc) = (b.0 * b.0 + b.1 * b.1, c.0 * c.0 + c.1 * c.1);
    let scale = bb.max(cc);
    if d.abs() <= 1e-12 * scale {
        return None;
    }
    Some((
        a.0 + (c.1 * bb - b.1 * cc) / d,
        a.1 + (b.0 * cc - c.0 * bb) / d,
    ))
}

/// One arc piece as the writer writes it.
#[derive(Debug, Clone)]
struct Piece {
    end: P2,
    centre: P2,
}

/// The fitted arc of `points` (at least [`MIN_SEGMENTS`] segments): its pieces of at most 180
/// degrees and its sense; `None` when they do not lie on one circle within the tolerances.
#[allow(clippy::many_single_char_names)] // points, centre and radius by their usual letters
fn fit(points: &[P2]) -> Option<(Vec<Piece>, bool)> {
    let n = points.len() - 1;
    let (first, last) = (points[0], points[n]);
    let (b, c) = if len(sub(first, last)) < 1e-6 {
        // A closed run: the first and last point are one.
        (points[n / 3], points[2 * n / 3])
    } else {
        (points[n / 2], last)
    };
    let centre = circumcentre(first, b, c)?;
    let r = len(sub(first, centre));
    if !(RADIUS_MM.0..=RADIUS_MM.1).contains(&r) {
        return None;
    }
    let from = |p: P2| sub(p, centre);
    let start = from(first);
    let sense = cross(from(points[0]), from(points[1])).signum();
    // Half turns passed: the start vector is crossed again after 180 and after 360 degrees.
    let mut past_half = false;
    for (k, &p) in points.iter().enumerate() {
        let v = from(p);
        if (len(v) - r).abs() > VERTEX_TOLERANCE_MM {
            return None;
        }
        if k == 0 {
            continue;
        }
        let turn = cross(from(points[k - 1]), v);
        if turn * sense <= 0.0 {
            return None;
        }
        let chord = len(sub(p, points[k - 1]));
        let half = chord / 2.0;
        if half > r || r - (r * r - half * half).sqrt() > CHORD_TOLERANCE_MM {
            return None;
        }
        let side = cross(start, v) * sense;
        if !past_half && side < 0.0 {
            past_half = true;
        } else if past_half && side > 0.0 {
            return None;
        }
    }
    let ends = if past_half {
        // Over 180 degrees: two equal halves, split on the bisector.
        let u = |v: P2| (v.0 / len(v), v.1 / len(v));
        let d = sub(u(start), u(from(last)));
        // The bisector of the sweep: `d` turned a quarter in the arc's sense.
        let mid = if len(d) < 1e-9 {
            (-u(start).0, -u(start).1)
        } else {
            let p = if sense > 0.0 {
                (-d.1, d.0)
            } else {
                (d.1, -d.0)
            };
            u(p)
        };
        vec![(centre.0 + r * mid.0, centre.1 + r * mid.1), last]
    } else {
        vec![last]
    };
    let mut pieces = Vec::with_capacity(ends.len());
    let mut at = first;
    for end in ends {
        let s = (written(at.0), written(at.1));
        let e = (written(end.0), written(end.1));
        let ij = (written(centre.0 - s.0), written(centre.1 - s.1));
        let c = (s.0 + ij.0, s.1 + ij.1);
        if (len(sub(s, c)) - len(sub(e, c))).abs() > RADIUS_TOLERANCE_MM {
            return None;
        }
        pieces.push(Piece { end, centre: c });
        at = end;
    }
    Some((pieces, sense < 0.0))
}

/// Whether `m` may join a run that started with `head` at Z level `z`.
fn joins(m: &Move, head: &Move, z: f64) -> bool {
    m.kind == MoveKind::Cut
        && m.arc.is_none()
        && m.operation == head.operation
        && m.pass == head.pass
        && m.feed == head.feed
        && (m.to.z() - z).abs() <= Z_TOLERANCE_MM
}

/// The longest fit of `points` from `s` on: its end index and the fit; galloping out, then
/// bisecting back (O(n log n) per run).
fn longest(points: &[P2], s: usize) -> Option<(usize, (Vec<Piece>, bool))> {
    let n = points.len() - 1;
    let mut ok = s + MIN_SEGMENTS;
    if ok > n {
        return None;
    }
    let mut best = fit(&points[s..=ok])?;
    let mut step = 1;
    loop {
        let next = (ok + step).min(n);
        if next == ok {
            break;
        }
        if let Some(f) = fit(&points[s..=next]) {
            (ok, best, step) = (next, f, step * 2);
            continue;
        }
        let mut bad = next;
        while bad - ok > 1 {
            let mid = ok + (bad - ok) / 2;
            match fit(&points[s..=mid]) {
                Some(f) => (ok, best) = (mid, f),
                None => bad = mid,
            }
        }
        break;
    }
    Some((ok, best))
}

/// What the fit makes of one run's points: a straight move to point `k`, or arcs to point `k`.
#[derive(Debug, Clone)]
enum Fitted {
    Line(usize),
    Arcs(usize, Vec<Piece>, bool),
}

/// The fit of the run through `points`: arcs where they fit, the other moves straight.
fn fit_run(points: &[P2]) -> Vec<Fitted> {
    let mut out = Vec::new();
    let mut s = 0;
    while s + 1 < points.len() {
        if let Some((e, (pieces, clockwise))) = longest(points, s) {
            out.push(Fitted::Arcs(e, pieces, clockwise));
            s = e;
        } else {
            s += 1;
            out.push(Fitted::Line(s));
        }
    }
    out
}

/// The runs fitted by their point count and end points, held from one job to the next: a deeper
/// pass of a loop runs through the same points as its first, and an edit leaves most loops as
/// they were, so each takes the fit it had instead of fitting again. Only the runs of the last
/// job are kept.
#[derive(Debug, Default)]
pub struct ArcFits {
    /// The runs of the job being fitted.
    now: HashMap<RunKey, Vec<HeldFit>>,
    /// The runs of the job before.
    before: HashMap<RunKey, Vec<HeldFit>>,
    /// How many runs were fitted afresh.
    #[cfg(test)]
    fitted: usize,
}

/// A run's point count and the bits of its first and last point.
type RunKey = (usize, [u64; 4]);
/// A run's points and their fit.
type HeldFit = (Vec<P2>, Arc<[Fitted]>);

impl ArcFits {
    /// Starts a job: the runs of the last one become the ones before.
    fn begin(&mut self) {
        self.before = std::mem::take(&mut self.now);
    }

    /// The fit of the run from `start` through the ends of `run`.
    fn of(&mut self, start: P2, run: &[Move]) -> Arc<[Fitted]> {
        let last = run.last().map_or(start, |m| xy(m.to));
        let key = (
            run.len() + 1,
            [
                start.0.to_bits(),
                start.1.to_bits(),
                last.0.to_bits(),
                last.1.to_bits(),
            ],
        );
        let same = |held: &HeldFit| {
            held.0[0] == start && held.0[1..].iter().zip(run).all(|(&p, m)| p == xy(m.to))
        };
        if let Some(held) = self.now.get(&key).and_then(|h| h.iter().find(|h| same(h))) {
            return Arc::clone(&held.1);
        }
        let reused = self.before.get_mut(&key).and_then(|h| {
            let at = h.iter().position(same)?;
            Some(h.swap_remove(at))
        });
        let held = reused.unwrap_or_else(|| {
            #[cfg(test)]
            {
                self.fitted += 1;
            }
            let points: Vec<P2> = std::iter::once(start)
                .chain(run.iter().map(|m| xy(m.to)))
                .collect();
            let fitted = fit_run(&points).into();
            (points, fitted)
        });
        let fitted = Arc::clone(&held.1);
        self.now.entry(key).or_default().push(held);
        fitted
    }
}

/// `moves` with every run of cutting moves at constant Z of an operation that `fits` replaced by
/// arcs where they fit (criterion 88); plunges, rapids and moves that change Z stay as they are.
#[must_use]
pub fn fit_arcs(moves: &[Move], fits: impl Fn(usize) -> bool) -> Vec<Move> {
    fit_arcs_held(moves, fits, &mut ArcFits::default())
}

/// As [`fit_arcs`], each run taking its fit from `runs` when the job before or an earlier pass
/// had the same run.
#[must_use]
pub fn fit_arcs_held(
    moves: &[Move],
    fits: impl Fn(usize) -> bool,
    runs: &mut ArcFits,
) -> Vec<Move> {
    let mut fitter = Fitter::new(Some(std::mem::take(runs)), moves.len());
    for m in moves {
        fitter.push(*m, fits(m.operation));
    }
    let (out, held) = fitter.finish();
    if let Some(held) = held {
        *runs = held;
    }
    out
}

/// The moves of a job as they are made, each run of cuts fitted as it ends (as [`fit_arcs_held`]),
/// so the job's straight moves are never all held at once.
#[derive(Debug)]
pub(crate) struct Fitter {
    /// The moves so far, the runs before the open one fitted.
    out: Vec<Move>,
    /// The open run: cuts at the Z of the move before it.
    run: Vec<Move>,
    /// The Z the open run cuts at.
    run_z: f64,
    /// The held fits; `None`: every cut stays straight.
    fits: Option<ArcFits>,
}

impl Fitter {
    /// A fitter with room for `capacity` moves; `fits` the runs held from the job before, `None`
    /// fits nothing.
    pub(crate) fn new(mut fits: Option<ArcFits>, capacity: usize) -> Self {
        if let Some(f) = fits.as_mut() {
            f.begin();
        }
        Self {
            out: Vec::with_capacity(capacity),
            run: Vec::new(),
            run_z: f64::NAN,
            fits,
        }
    }

    /// Adds `m`, a move of an operation whose cuts are fitted when `fitted`.
    pub(crate) fn push(&mut self, m: Move, fitted: bool) {
        if let Some(head) = self.run.first() {
            if joins(&m, head, self.run_z) {
                self.run.push(m);
                return;
            }
            self.close();
        }
        if fitted
            && self.fits.is_some()
            && let Some(before) = self.out.last()
            && joins(&m, &m, before.to.z())
        {
            self.run_z = before.to.z();
            self.run.push(m);
            return;
        }
        self.out.push(m);
    }

    /// The moves, and the fits to hold for the next job.
    pub(crate) fn finish(mut self) -> (Vec<Move>, Option<ArcFits>) {
        self.close();
        (self.out, self.fits)
    }

    /// Fits the open run into the moves.
    fn close(&mut self) {
        let (Some(fits), Some(before)) = (self.fits.as_mut(), self.out.last()) else {
            self.out.append(&mut self.run);
            return;
        };
        let z = self.run_z;
        let run = &self.run;
        for fitted in fits.of(xy(before.to), run).iter() {
            match fitted {
                Fitted::Line(k) => self.out.push(run[k - 1]),
                Fitted::Arcs(k, pieces, clockwise) => {
                    let last = run[k - 1];
                    self.out.extend(pieces.iter().map(|piece| Move {
                        to: WorkPoint::mm(piece.end.0, piece.end.1, last.to.z()),
                        arc: Some(ArcTo {
                            centre: WorkPoint::mm(piece.centre.0, piece.centre.1, z),
                            clockwise: *clockwise,
                        }),
                        ..last
                    }));
                }
            }
        }
        self.run.clear();
    }
}

/// The length in mm of the arc `arc` from `from` to `to`.
#[must_use]
pub fn arc_length(from: WorkPoint, to: WorkPoint, arc: ArcTo) -> f64 {
    let c = xy(arc.centre);
    let (a, b) = (sub(xy(from), c), sub(xy(to), c));
    let mut sweep = cross(a, b).atan2(a.0 * b.0 + a.1 * b.1);
    if arc.clockwise {
        sweep = -sweep;
    }
    if sweep < 0.0 {
        sweep += std::f64::consts::TAU;
    }
    let r = len(a);
    let dz = to.z() - from.z();
    ((r * sweep).powi(2) + dz * dz).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::FeedMmMin;

    fn cut(x: f64, y: f64) -> Move {
        Move {
            kind: MoveKind::Cut,
            to: WorkPoint::mm(x, y, -1.0),
            feed: FeedMmMin::new(600.0),
            operation: 0,
            pass: 1,
            arc: None,
        }
    }

    /// A circle of radius `r` around (50, 50) in `n` chords, counter-clockwise, from its east
    /// point, after a plunge there.
    fn circle(r: f64, n: usize) -> Vec<Move> {
        let mut moves = vec![Move {
            kind: MoveKind::Plunge,
            ..cut(50.0 + r, 50.0)
        }];
        for k in 1..=n {
            #[allow(clippy::cast_precision_loss)]
            let a = std::f64::consts::TAU * k as f64 / n as f64;
            moves.push(cut(50.0 + r * a.cos(), 50.0 + r * a.sin()));
        }
        moves
    }

    #[test]
    fn a_circle_becomes_two_half_circles() {
        let fitted = fit_arcs(&circle(8.4, 120), |_| true);
        assert_eq!(fitted.len(), 3, "{fitted:?}");
        for m in &fitted[1..] {
            let arc = m.arc.unwrap();
            assert!(!arc.clockwise);
            assert!((arc.centre.x() - 50.0).abs() < 0.002);
        }
        let back = fitted[2].to;
        assert!((back.x() - 58.4).abs() < 1e-9 && (back.y() - 50.0).abs() < 1e-9);
        let length: f64 = fitted.windows(2).map(|w| w[1].length_from(w[0].to)).sum();
        assert!(
            (length - std::f64::consts::TAU * 8.4).abs() < 0.05,
            "{length}"
        );
    }

    #[test]
    fn lines_corners_other_operations_and_z_changes_stay() {
        let square = [
            cut(0.0, 0.0),
            cut(10.0, 0.0),
            cut(10.0, 10.0),
            cut(0.0, 10.0),
        ];
        let fitted = fit_arcs(&square, |_| true);
        assert!(fitted.iter().all(|m| m.arc.is_none()));
        assert!(
            fit_arcs(&circle(8.4, 120), |_| false)
                .iter()
                .all(|m| m.arc.is_none())
        );
        let mut ramp = circle(8.4, 120);
        for (k, m) in ramp.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let z = -0.01 * k as f64;
            m.to = WorkPoint::mm(m.to.x(), m.to.y(), z);
        }
        assert!(fit_arcs(&ramp, |_| true).iter().all(|m| m.arc.is_none()));
    }

    #[test]
    fn too_small_or_too_coarse_arcs_stay_lines() {
        assert!(
            fit_arcs(&circle(0.3, 40), |_| true)
                .iter()
                .all(|m| m.arc.is_none())
        );
        // A 12-gon of radius 20: chords 0.68 mm off the circle.
        assert!(
            fit_arcs(&circle(20.0, 12), |_| true)
                .iter()
                .all(|m| m.arc.is_none())
        );
    }

    /// Two circles, the second `shift` mm east of the first, each after a rapid and a plunge.
    fn two_circles(shift: f64) -> Vec<Move> {
        let mut moves = vec![Move {
            kind: MoveKind::Rapid,
            ..cut(0.0, 0.0)
        }];
        moves.extend(circle(8.4, 120));
        moves.push(Move {
            kind: MoveKind::Rapid,
            ..cut(0.0, 0.0)
        });
        moves.extend(circle(8.4, 120).into_iter().map(|m| Move {
            to: WorkPoint::mm(m.to.x() + 30.0 + shift, m.to.y(), m.to.z()),
            ..m
        }));
        moves
    }

    #[test]
    fn a_moved_run_is_fitted_again_and_the_others_keep_their_fit() {
        let mut held = ArcFits::default();
        let first = fit_arcs_held(&two_circles(0.0), |_| true, &mut held);
        assert_eq!(held.fitted, 2);
        held.fitted = 0;
        let moved = fit_arcs_held(&two_circles(0.25), |_| true, &mut held);
        assert_eq!(held.fitted, 1, "only the moved circle");
        assert_eq!(moved, fit_arcs(&two_circles(0.25), |_| true));
        assert_eq!(moved[..4], first[..4], "the unmoved circle as before");
    }
}
