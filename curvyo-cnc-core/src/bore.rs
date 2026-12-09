//! A Bore's rings on one circle and its moves: the wall ring first, entered by a helix of half
//! turns as helical arcs, then the inner rings inward, each a full circle at the level
//! (`specs/bn46-cnc-flat-and-round-operations` criteria 17 to 23, `adrs.md` FR3).

#![allow(clippy::many_single_char_names)] // the geometry's own letters

use curvyo_document_core::Point;
use curvyo_geometry_core::PointUm;

use std::f64::consts::TAU;

use crate::entry::{Entry, HalfTurn, helix};
use crate::item_form::round_form;
use crate::job::{Emit, OperationLoops, level_z};
use crate::job_moves::{ArcTo, MoveKind, Skip};
use crate::job_passes::nearest;
use crate::operation::Direction;
use crate::operation_options::OperationSettings;
use crate::profile_toolpath::{ItemLoops, ItemOutline};
use crate::units::LeaveMm;
use crate::work::WorkPoint;

/// The least room a Bore's wall ring needs, mm (criterion 17).
pub const MIN_ROOM_MM: f64 = 0.05;
/// A ring under this radius is cut as straight moves, mm (`adrs.md` FR3).
const SMALL_RING_MM: f64 = 0.5;
/// The sagitta of a small ring's chords, mm.
const CHORD_MM: f64 = 0.01;

/// A Bore's rings on one circle.
#[derive(Debug, Clone, PartialEq)]
pub struct BoreRings {
    /// The circle's centre, page mm.
    pub centre: Point,
    /// The tool centre's ring radii, the wall ring first.
    pub radii: Vec<f64>,
}

/// The rings of a Bore on `outlines` with a tool of radius `radius_mm`, `step_mm` between rings
/// and `leave` left on the wall: a circle or a regular polygon of 16 or more sides, with room.
#[must_use]
pub fn bore_item(
    outlines: &[ItemOutline],
    radius_mm: f64,
    step_mm: f64,
    leave: LeaveMm,
) -> ItemLoops {
    let Some(circle) = round_form(outlines) else {
        return ItemLoops::Skipped(Skip::NotCircle);
    };
    let wall = circle.radius - radius_mm - leave.get();
    if wall < MIN_ROOM_MM {
        return ItemLoops::Skipped(Skip::NoRoom);
    }
    let mut radii = vec![wall];
    let mut next = wall - step_mm;
    while next > 1e-3 && radii.len() < 100_000 {
        radii.push(next);
        next -= step_mm;
    }
    // A step-over larger than the radius leaves a last ring at one more radius in (CN15).
    let last = radii[radii.len() - 1];
    if step_mm > radius_mm && last - radius_mm > 1e-3 {
        radii.push(last - radius_mm);
    }
    ItemLoops::Bore(BoreRings {
        centre: circle.centre,
        radii,
    })
}

/// `mm` on the micrometre grid.
fn snap(mm: f64) -> f64 {
    (mm * 1000.0).round() / 1000.0
}

/// Chords along the circle of radius `rho` round `centre` from the angle `from`, `sweep` radians
/// on (negative: clockwise), dropping from `z.0` to `z.1`, the last chord ending exactly on `end`.
fn chords(
    emit: &mut Emit<'_>,
    (centre, rho): (WorkPoint, f64),
    (from, sweep): (f64, f64),
    (kind, z, pass): (MoveKind, (f64, f64), u32),
    end: WorkPoint,
) {
    let step = 2.0 * libm::acos(1.0 - (CHORD_MM / rho).min(1.0));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: a few dozen chords at least for a full turn
    let full = (std::f64::consts::TAU / step.max(1e-3)).ceil().max(8.0) as u32;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: a fraction of a full turn's few dozen chords
    let n = ((f64::from(full) * sweep.abs() / std::f64::consts::TAU).ceil() as u32).max(2);
    for k in 1..n {
        let t = f64::from(k) / f64::from(n);
        let a = from + sweep * t;
        let at = WorkPoint::mm(
            centre.x() + rho * libm::cos(a),
            centre.y() + rho * libm::sin(a),
            z.0 + (z.1 - z.0) * t,
        );
        emit.push(kind, at, pass);
    }
    emit.push(kind, end, pass);
}

/// One full circle of radius `rho` around `centre` at `z`, from its start on +X, as two half
/// turns, or chords for a small ring.
fn full_turn(emit: &mut Emit<'_>, centre: WorkPoint, rho: f64, clockwise: bool, pass: u32) {
    let z = centre.z();
    let start = WorkPoint::mm(centre.x() + rho, centre.y(), z);
    if rho < SMALL_RING_MM {
        let sweep = if clockwise { -TAU } else { TAU };
        chords(
            emit,
            (centre, rho),
            (0.0, sweep),
            (MoveKind::Cut, (z, z), pass),
            start,
        );
        return;
    }
    let far = WorkPoint::mm(centre.x() - rho, centre.y(), z);
    for to in [far, start] {
        emit.push_arc(MoveKind::Cut, to, ArcTo { centre, clockwise }, pass);
    }
}

/// The helix of the wall ring at `centre`: from the ring's start at `above` down to `z`, half
/// turns as helical arcs, or as straight chords for a small ring (below the controller's arc
/// limit).
fn helix_entry(
    emit: &mut Emit<'_>,
    s: &OperationSettings,
    (centre, rho): (WorkPoint, f64),
    clockwise: bool,
    (above, z, k): (f64, f64, u32),
) {
    let start = WorkPoint::mm(centre.x() + rho, centre.y(), above);
    emit.push(MoveKind::Plunge, start, k);
    let turns = helix(
        centre.at_z(z),
        start,
        above,
        z,
        s.flat.ramp_angle,
        clockwise,
    );
    let mut from_z = above;
    for (index, HalfTurn { to, .. }) in turns.into_iter().enumerate() {
        if rho < SMALL_RING_MM {
            let sign = if clockwise { -1.0 } else { 1.0 };
            #[allow(clippy::cast_precision_loss)]
            let from = sign * std::f64::consts::PI * index as f64;
            let sweep = sign * std::f64::consts::PI;
            chords(
                emit,
                (centre, rho),
                (from, sweep),
                (MoveKind::Ramp, (from_z, to.z()), k),
                to,
            );
        } else {
            let arc = ArcTo {
                centre: centre.at_z(to.z()),
                clockwise,
            };
            emit.push_arc(MoveKind::Ramp, to, arc, k);
        }
        from_z = to.z();
    }
}

/// One level of a Bore ring set: the entry of the wall ring, its circle, then the inner rings.
fn level_moves(
    emit: &mut Emit<'_>,
    s: &OperationSettings,
    (centre, radii): (WorkPoint, &[f64]),
    clockwise: bool,
    level: (f64, f64, u32),
) {
    let (_, z, k) = level;
    let start = WorkPoint::mm(centre.x() + radii[0], centre.y(), z);
    emit.push(MoveKind::Rapid, start.at_z(emit.safe), 0);
    if s.flat.entry == Entry::Helix {
        helix_entry(emit, s, (centre, radii[0]), clockwise, level);
    } else {
        emit.push(MoveKind::Plunge, start, k);
    }
    full_turn(emit, centre.at_z(z), radii[0], clockwise, k);
    for &rho in &radii[1..] {
        emit.push(
            MoveKind::Cut,
            WorkPoint::mm(centre.x() + rho, centre.y(), z),
            k,
        );
        full_turn(emit, centre.at_z(z), rho, clockwise, k);
    }
    let last = radii[radii.len() - 1];
    emit.push(
        MoveKind::Rapid,
        WorkPoint::mm(centre.x() + last, centre.y(), emit.safe),
        0,
    );
}

/// A Bore's items nearest-next, each in its levels; how many rings, and where the head ends.
pub(crate) fn bore_moves(
    op: &OperationLoops<'_>,
    head: PointUm,
    emit: &mut Emit<'_>,
) -> (usize, PointUm) {
    let s = op.settings;
    let items: Vec<&BoreRings> = op
        .items
        .iter()
        .filter_map(|l| match l {
            ItemLoops::Bore(b) => Some(b),
            _ => None,
        })
        .collect();
    let starts: Vec<Point> = items
        .iter()
        .map(|b| Point::new(b.centre.x + b.radii[0], b.centre.y))
        .collect();
    let n = s.passes(op.tool);
    // Conventional milling inside runs clockwise in work coordinates (`directed`, Inside).
    let clockwise = s.direction == Direction::Conventional;
    let (mut end, mut count) = (head, 0);
    for index in nearest(&starts, head) {
        let b = items[index];
        let c = emit.work(b.centre);
        let centre = WorkPoint::mm(snap(c.x()), snap(c.y()), 0.0);
        let radii: Vec<f64> = b.radii.iter().map(|&r| snap(r)).collect();
        for k in 1..=n {
            let (above, z) = level_z(s.depth.get(), k, n);
            level_moves(emit, s, (centre, &radii), clockwise, (above, z, k));
        }
        count += radii.len();
        end = PointUm::of_mm(Point::new(
            b.centre.x + b.radii[b.radii.len() - 1],
            b.centre.y,
        ));
    }
    (count, end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_document_core::{KAPPA, Vec2};

    fn circle(r: f64) -> Vec<ItemOutline> {
        let k = KAPPA * r;
        vec![ItemOutline {
            anchors: vec![
                (Point::new(r, 0.0), Vec2::new(0.0, -k), Vec2::new(0.0, k)),
                (Point::new(0.0, r), Vec2::new(k, 0.0), Vec2::new(-k, 0.0)),
                (Point::new(-r, 0.0), Vec2::new(0.0, k), Vec2::new(0.0, -k)),
                (Point::new(0.0, -r), Vec2::new(-k, 0.0), Vec2::new(k, 0.0)),
            ],
            closed: true,
        }]
    }

    fn leave(mm: f64) -> LeaveMm {
        LeaveMm::new(mm).unwrap()
    }

    fn radii(l: ItemLoops) -> Vec<f64> {
        match l {
            ItemLoops::Bore(b) => b.radii,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn c19_a_20_mm_circle_with_a_6_mm_tool_at_40_percent_has_rings_of_14_9_2_and_4_4_mm() {
        let r = radii(bore_item(&circle(10.0), 3.0, 2.4, leave(0.0)));
        let d: Vec<f64> = r.iter().map(|x| 2.0 * x).collect();
        assert_eq!(d.len(), 3);
        for (got, want) in d.iter().zip([14.0, 9.2, 4.4]) {
            assert!((got - want).abs() < 1e-9, "{d:?}");
        }
        let leave = radii(bore_item(&circle(10.0), 3.0, 2.4, leave(0.3)));
        assert!((2.0 * leave[0] - 13.4).abs() < 1e-9);
    }

    #[test]
    fn c17_a_circle_no_wider_than_the_tool_has_no_room_and_a_square_is_no_circle() {
        assert_eq!(
            bore_item(&circle(3.0), 3.0, 2.4, leave(0.0)),
            ItemLoops::Skipped(Skip::NoRoom)
        );
        let square = vec![ItemOutline {
            anchors: [(0.0, 0.0), (9.0, 0.0), (9.0, 9.0), (0.0, 9.0)]
                .iter()
                .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
                .collect(),
            closed: true,
        }];
        assert_eq!(
            bore_item(&square, 1.0, 1.0, leave(0.0)),
            ItemLoops::Skipped(Skip::NotCircle)
        );
    }
}
