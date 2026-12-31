//! The drag knife's holder path (`specs/0159-cutting-plotter` criteria 34, 35, `adrs.md` PL13):
//! the knife-tip path with its overcut, shifted forward by the blade offset with an arc of that
//! radius at every turning node.

use curvyo_geometry_core::{MeasuredPolyline, PointUm};

use crate::operation_options::Knife;

/// A node turns when its direction changes by more than this, in degrees (Proposal).
pub const TURN_ABOVE_DEG: f64 = 15.0;

/// How far a written arc point may lie inside the arc, in µm (criterion 34).
const ARC_CHORD_UM: f64 = 10.0;

fn as_f64(um: i64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    // exact: page coordinates in µm are far below 2^53
    let value = um as f64;
    value
}

fn rounded(x: f64, y: f64) -> PointUm {
    #[allow(clippy::cast_possible_truncation)]
    // invariant: `as` saturates; page coordinates are far inside the range
    PointUm::new(x.round() as i64, y.round() as i64)
}

/// The path the holder runs for the knife-tip run `tip` (a closed run ends on its start) with
/// `knife`: first the overcut on a closed run, then the blade offset. With neither the run comes
/// back unchanged (criterion 42).
#[must_use]
pub fn knife_path(tip: &[PointUm], knife: Knife) -> Vec<PointUm> {
    let closed = tip.len() > 2 && tip.first() == tip.last();
    let mut path = tip.to_vec();
    let mut still_closed = closed;
    if closed && knife.overcut.get() > 0 {
        path = overcut(tip, knife.overcut.um());
        still_closed = false;
    }
    if knife.blade_offset.get() > 0 {
        path = offset(&path, still_closed, knife.blade_offset.um());
    }
    path
}

/// The closed run `tip` cut on past its start by `length` µm, never beyond one full path length.
fn overcut(tip: &[PointUm], length: f64) -> Vec<PointUm> {
    let ring = MeasuredPolyline::new(tip[..tip.len() - 1].to_vec(), true);
    let extra = length.min(ring.length());
    let mut out = tip.to_vec();
    for (&arc, &p) in ring.vertex_arcs().iter().zip(ring.points()).skip(1) {
        if arc >= extra {
            break;
        }
        out.push(p);
    }
    out.push(ring.point_um(extra));
    out.dedup();
    out
}

/// The unit direction from `a` to `b`, `None` for one point.
fn direction(a: PointUm, b: PointUm) -> Option<(f64, f64)> {
    let (dx, dy) = (as_f64(b.x - a.x), as_f64(b.y - a.y));
    let norm = (dx * dx + dy * dy).sqrt();
    (norm > 0.0).then(|| (dx / norm, dy / norm))
}

/// The holder path of `path` (a closed one ends on its start) for the offset `b` µm.
fn offset(path: &[PointUm], closed: bool, b: f64) -> Vec<PointUm> {
    let mut points = path.to_vec();
    points.dedup();
    let dirs: Vec<(f64, f64)> = points
        .windows(2)
        .filter_map(|w| direction(w[0], w[1]))
        .collect();
    if dirs.len() + 1 != points.len() || dirs.is_empty() {
        return points;
    }
    let shifted = |p: PointUm, d: (f64, f64)| (as_f64(p.x) + b * d.0, as_f64(p.y) + b * d.1);
    let mut out: Vec<PointUm> = Vec::new();
    let mut push = |(x, y): (f64, f64)| {
        let p = rounded(x, y);
        if out.last() != Some(&p) {
            out.push(p);
        }
    };
    push(shifted(points[0], dirs[0]));
    for j in 1..points.len() {
        let incoming = dirs[j - 1];
        push(shifted(points[j], incoming));
        let outgoing = if j < dirs.len() {
            dirs[j]
        } else if closed {
            dirs[0]
        } else {
            break;
        };
        // The arc ends on the next segment's shifted start; without one the line goes there.
        let mut arc = turn_arc(points[j], incoming, outgoing, b);
        arc.pop();
        for p in arc {
            push(p);
        }
        push(shifted(points[j], outgoing));
    }
    out
}

/// The arc points of radius `b` around `node` from `incoming` to `outgoing`, turning the way the
/// path turns, the last one at the next segment's shifted start; none when the node does not
/// turn by more than [`TURN_ABOVE_DEG`].
fn turn_arc(node: PointUm, incoming: (f64, f64), outgoing: (f64, f64), b: f64) -> Vec<(f64, f64)> {
    let cross = incoming.0 * outgoing.1 - incoming.1 * outgoing.0;
    let dot = incoming.0 * outgoing.0 + incoming.1 * outgoing.1;
    let turn = libm::atan2(cross, dot);
    if turn.abs() * (180.0 / core::f64::consts::PI) <= TURN_ABOVE_DEG {
        return Vec::new();
    }
    let step = 2.0 * libm::acos((1.0 - ARC_CHORD_UM / b).clamp(-1.0, 1.0));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: a turn of at most pi over a step of at least 2 acos(1 - 10 / 2000)
    let count = (turn.abs() / step).ceil().max(1.0) as u32;
    let start = libm::atan2(incoming.1, incoming.0);
    let (cx, cy) = (as_f64(node.x), as_f64(node.y));
    (1..=count)
        .map(|i| {
            let angle = start + turn * f64::from(i) / f64::from(count);
            (cx + b * libm::cos(angle), cy + b * libm::sin(angle))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation_options::Hundredths;

    fn square_run() -> Vec<PointUm> {
        vec![
            PointUm::new(0, 0),
            PointUm::new(50_000, 0),
            PointUm::new(50_000, 50_000),
            PointUm::new(0, 50_000),
            PointUm::new(0, 0),
        ]
    }

    fn knife(blade: u32, over: u32) -> Knife {
        Knife {
            blade_offset: Hundredths::new(blade),
            overcut: Hundredths::new(over),
        }
    }

    #[test]
    fn without_offset_or_overcut_the_run_is_unchanged() {
        assert_eq!(knife_path(&square_run(), Knife::NONE), square_run());
    }

    #[test]
    fn the_blade_offset_shifts_each_side_and_rounds_each_corner() {
        let path = knife_path(&square_run(), knife(25, 0));
        assert_eq!(path[0], PointUm::new(250, 0));
        assert_eq!(path[1], PointUm::new(50_250, 0), "criterion 34");
        let next = path
            .iter()
            .position(|&p| p == PointUm::new(50_000, 250))
            .expect("the next side's start");
        for p in &path[2..=next] {
            let r = p.distance_mm(PointUm::new(50_000, 0));
            assert!((r - 0.25).abs() <= 0.0125, "arc point at {r}");
        }
        assert_eq!(path.last(), path.first(), "the closing node gets its arc");
    }

    #[test]
    fn the_overcut_runs_on_past_the_start() {
        let path = knife_path(&square_run(), knife(0, 200));
        assert_eq!(path.last(), Some(&PointUm::new(2_000, 0)), "criterion 35");
        let whole = knife_path(&square_run(), knife(0, 500));
        assert_eq!(whole.last(), Some(&PointUm::new(5_000, 0)));
    }

    #[test]
    fn a_small_turn_gets_no_arc() {
        let line = [
            PointUm::new(0, 0),
            PointUm::new(10_000, 0),
            PointUm::new(20_000, 1_000),
        ];
        assert_eq!(knife_path(&line, knife(25, 0)).len(), 4);
    }
}
