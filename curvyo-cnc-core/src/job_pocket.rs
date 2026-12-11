//! The moves of a Pocket (`specs/0161-cnc-output` criteria 36, 39, 137 to 139 and 142, `adrs.md`
//! CN15, CN51, CN55): its items nearest-next, each in its levels: the Rings' rings outside in, or
//! an Adaptive's or Plunge's holes as plain `G1 Z` plunges at the plunge feed, then per level
//! the entry helix and the paths, linked at depth where the material between is cleared.

use curvyo_document_core::Point;
use curvyo_geometry_core::PointUm;

use crate::clearing::{Cleared, Helix};
use crate::drill::PECK_CLEAR_MM;
use crate::job::{Emit, level_at};
use crate::job::{OperationLoops, directed};
use crate::job_moves::MoveKind;
use crate::job_passes::nearest;
use crate::operation::Side;
use crate::operation_options::OperationSettings;
use crate::pocket::PocketRings;
use crate::profile_toolpath::FLATTEN_TOLERANCE_MM;
use crate::profile_toolpath::ItemLoops;
use crate::work::WorkPoint;

/// The helix's descent per unit of its length (about 3 degrees).
const HELIX_SLOPE: f64 = 0.05;

/// Where the head stands first on `item`: its first hole, its entry or its first path.
pub(crate) fn first_point(item: &Cleared) -> Option<Point> {
    item.holes
        .first()
        .copied()
        .or_else(|| {
            item.entry
                .map(|h| Point::new(h.centre.x + h.radius, h.centre.y))
        })
        .or_else(|| item.paths.first().map(|p| p.points[0]))
}

/// The helix of `h` from `from` mm down to `to` mm (both negative or 0), ending on its start
/// with one full turn at `to`: descending plunges, then cuts.
fn helix(emit: &mut Emit<'_>, h: Helix, from: f64, to: f64, pass: u32) {
    let start = Point::new(h.centre.x + h.radius, h.centre.y);
    emit.push(MoveKind::Plunge, emit.work(start).at_z(from), pass);
    if h.radius <= 0.0 {
        emit.push(MoveKind::Plunge, emit.work(start).at_z(to), pass);
        return;
    }
    let step = 2.0 * libm::acos(1.0 - (FLATTEN_TOLERANCE_MM / h.radius).min(1.0));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: at least 8 and a few hundred segments per turn
    let per_turn = (std::f64::consts::TAU / step.max(1e-3)).ceil().max(8.0) as u32;
    let drop = from - to;
    let turn_drop = std::f64::consts::TAU * h.radius * HELIX_SLOPE;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: a bounded depth over a positive drop per turn
    let turns = (drop / turn_drop).ceil().max(1.0) as u32;
    let at = |k: u32| {
        let a = f64::from(k % per_turn) * std::f64::consts::TAU / f64::from(per_turn);
        Point::new(
            h.centre.x + h.radius * libm::cos(a),
            h.centre.y + h.radius * libm::sin(a),
        )
    };
    let total = turns * per_turn;
    for k in 1..=total {
        let z = from - drop * f64::from(k) / f64::from(total);
        emit.push(MoveKind::Plunge, emit.work(at(k)).at_z(z), pass);
    }
    for k in 1..=per_turn {
        emit.push(MoveKind::Cut, emit.work(at(k)).at_z(to), pass);
    }
}

/// The moves of `item` to `depth` mm, its paths in `n` levels from `top` down to `floor` mm,
/// from the head at `head`; how many paths and holes, and where the head ends.
pub(crate) fn cleared_moves(
    item: &Cleared,
    depth: f64,
    (top, floor): (f64, f64),
    n: u32,
    head: PointUm,
    emit: &mut Emit<'_>,
) -> (usize, PointUm) {
    let mut end = head;
    for index in nearest(&item.holes, head) {
        let at = emit.work(item.holes[index]);
        emit.push(MoveKind::Rapid, at.at_z(emit.safe), 0);
        emit.push(MoveKind::Rapid, at.at_z(PECK_CLEAR_MM), 0);
        emit.push(MoveKind::Plunge, at.at_z(-depth), 1);
        emit.push(MoveKind::Rapid, at.at_z(emit.safe), 0);
        end = PointUm::of_mm(item.holes[index]);
    }
    for k in 1..=n {
        let z = level_at(top, floor, k, n);
        let above = if k == 1 {
            -top
        } else {
            level_at(top, floor, k - 1, n)
        };
        if let Some(h) = item.entry {
            let start = Point::new(h.centre.x + h.radius, h.centre.y);
            emit.push(MoveKind::Rapid, emit.work(start).at_z(emit.safe), 0);
            helix(emit, h, above, z, k);
        }
        // Where the tool stands at depth, if it does.
        let mut here = item
            .entry
            .map(|h| Point::new(h.centre.x + h.radius, h.centre.y));
        for path in &item.paths {
            let start = emit.work(path.points[0]);
            match here {
                Some(_) if path.linked => emit.push(MoveKind::Cut, start.at_z(z), k),
                _ => {
                    if let Some(p) = here {
                        emit.push(MoveKind::Rapid, emit.work(p).at_z(emit.safe), 0);
                    }
                    emit.push(MoveKind::Rapid, start.at_z(emit.safe), 0);
                    emit.push(MoveKind::Plunge, start.at_z(z), k);
                }
            }
            for &p in &path.points[1..] {
                emit.push(MoveKind::Cut, emit.work(p).at_z(z), k);
            }
            let last = path.points[path.points.len() - 1];
            here = Some(last);
            end = PointUm::of_mm(last);
        }
        if let Some(last) = item.paths.last() {
            let p = last.points[last.points.len() - 1];
            emit.push(MoveKind::Rapid, emit.work(p).at_z(emit.safe), 0);
        }
    }
    (item.paths.len() + item.holes.len(), end)
}

/// A Pocket's items nearest-next, entered at their first ring's start or first hole
/// (Proposal), every item's rings or paths in its levels before the next item (criterion 39).
pub(crate) fn pocket_moves(
    op: &OperationLoops<'_>,
    head: PointUm,
    emit: &mut Emit<'_>,
) -> (usize, PointUm) {
    let s = op.settings;
    let items: Vec<&ItemLoops> = op
        .items
        .iter()
        .copied()
        .filter(|l| match l {
            ItemLoops::Rings(r) => !r.rings.is_empty(),
            ItemLoops::Cleared(c) => first_point(c).is_some(),
            _ => false,
        })
        .collect();
    let starts: Vec<Point> = items
        .iter()
        .filter_map(|l| match l {
            ItemLoops::Rings(r) => Some(r.rings[0].points[0]),
            ItemLoops::Cleared(c) => first_point(c),
            _ => None,
        })
        .collect();
    let n = s.passes(op.tool);
    // A pass's part runs from its top (CN58); an operation as stored from Z 0.
    let levels = s.unit.map_or((0.0, s.pocket.floor_mm(s.depth.get())), |u| {
        (u.top_mm, u.bottom_mm)
    });
    let mut end = head;
    let mut count = 0;
    for index in nearest(&starts, end) {
        let (made, at) = match items[index] {
            ItemLoops::Rings(rings) => ring_moves(rings, s, levels, n, emit),
            ItemLoops::Cleared(c) => cleared_moves(c, s.depth.get(), levels, n, end, emit),
            _ => (0, end),
        };
        count += made;
        end = at;
    }
    (count, end)
}

/// The rings of one Pocket item in `n` levels from `top` down to `floor` mm: how many, and where
/// the head ends.
fn ring_moves(
    rings: &PocketRings,
    s: &OperationSettings,
    (top, floor): (f64, f64),
    n: u32,
    emit: &mut Emit<'_>,
) -> (usize, PointUm) {
    let paths: Vec<Vec<WorkPoint>> = rings
        .rings
        .iter()
        .map(|l| {
            directed(l, Side::Inside, s.direction, true)
                .into_iter()
                .map(|p| emit.work(p))
                .collect()
        })
        .collect();
    for k in 1..=n {
        let z = level_at(top, floor, k, n);
        for (i, ring) in paths.iter().enumerate() {
            let start = ring[0];
            if i > 0 && rings.links[i - 1] {
                emit.push(MoveKind::Cut, start.at_z(z), k);
            } else {
                if i > 0 {
                    let last = paths[i - 1][0];
                    emit.push(MoveKind::Rapid, last.at_z(emit.safe), 0);
                }
                emit.push(MoveKind::Rapid, start.at_z(emit.safe), 0);
                emit.push(MoveKind::Plunge, start.at_z(z), k);
            }
            for p in ring[1..].iter().chain(std::iter::once(&start)) {
                emit.push(MoveKind::Cut, p.at_z(z), k);
            }
        }
        if let Some(last) = paths.last() {
            emit.push(MoveKind::Rapid, last[0].at_z(emit.safe), 0);
        }
    }
    let end = rings
        .rings
        .last()
        .map_or(PointUm::of_mm(Point::new(0.0, 0.0)), |last| {
            PointUm::of_mm(last.points[0])
        });
    (rings.rings.len(), end)
}
