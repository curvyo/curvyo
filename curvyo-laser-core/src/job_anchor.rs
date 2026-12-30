//! The page vector that puts a job's anchor on the user origin (`specs/0118` criterion 31,
//! `adrs.md` O5): the burn box, its corner at the profile's origin corner, the shift and the
//! placement built from them.

use curvyo_document_core::BoxAnchor;

use crate::job_input::PointUm;
use crate::job_moves::Frame;
use crate::machine_profile::OriginCorner;

/// Where an absolute job stands on the bed (`specs/0118` O5): the page point it starts and ends
/// at and the page vector its moves are placed by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Placement {
    /// The start and end in page µm (the machine origin, or the anchor with User origin).
    pub home: PointUm,
    /// The shift (zero but for User origin and Stored point).
    pub shift: PointUm,
    /// Head position with a pressed anchor (`specs/0140` criterion 11): the job starts and ends
    /// at `home`, the pressed point of its box, and the first move travels from there.
    pub head_anchored: bool,
}

impl Placement {
    /// At the machine origin of `frame`, unshifted.
    #[must_use]
    pub const fn at_origin(frame: Frame) -> Self {
        Self {
            home: frame.origin(),
            shift: PointUm::new(0, 0),
            head_anchored: false,
        }
    }
}

/// The box of a job's burn points in page µm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BurnBox {
    /// The smallest X and Y.
    pub lo: PointUm,
    /// The largest X and Y.
    pub hi: PointUm,
}

/// The box of `points`, `None` without a point.
#[must_use]
pub fn burn_box(points: impl IntoIterator<Item = PointUm>) -> Option<BurnBox> {
    let mut points = points.into_iter();
    let first = points.next()?;
    Some(points.fold(
        BurnBox {
            lo: first,
            hi: first,
        },
        |b, p| BurnBox {
            lo: PointUm::new(b.lo.x.min(p.x), b.lo.y.min(p.y)),
            hi: PointUm::new(b.hi.x.max(p.x), b.hi.y.max(p.y)),
        },
    ))
}

/// The page point of the corner of `b` at `corner` (the bottom-left box corner for a
/// bottom-left machine): in machine coordinates always the box's min corner.
#[must_use]
pub const fn anchor(b: BurnBox, corner: OriginCorner) -> PointUm {
    PointUm::new(
        if corner.is_right() { b.hi.x } else { b.lo.x },
        if corner.is_bottom() { b.hi.y } else { b.lo.y },
    )
}

/// The page point of the pressed anchor `pressed` of `b` (centres rounded down to whole µm), the
/// corner at `corner` when none is pressed (`specs/0140` criterion 11).
#[must_use]
pub fn anchor_of(b: BurnBox, pressed: Option<BoxAnchor>, corner: OriginCorner) -> PointUm {
    let Some(pressed) = pressed else {
        return anchor(b, corner);
    };
    let at = pressed.index();
    let pick = |lo: i64, hi: i64, step: usize| match step {
        0 => lo,
        1 => (lo + hi).div_euclid(2),
        _ => hi,
    };
    PointUm::new(pick(b.lo.x, b.hi.x, at % 3), pick(b.lo.y, b.hi.y, at / 3))
}

/// The page vector that moves the point `from` of the job onto the target `origin` (machine µm of
/// `frame`): `frame.page_point(origin) - from`.
#[must_use]
pub const fn shift_from(frame: Frame, from: PointUm, origin: PointUm) -> PointUm {
    let at = frame.page_point(origin);
    PointUm::new(at.x - from.x, at.y - from.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: i64, y: i64) -> PointUm {
        PointUm::new(x, y)
    }

    #[test]
    fn the_anchor_is_the_box_corner_at_the_origin_corner_and_the_machine_min_corner() {
        let b = burn_box([p(10, 20), p(60, 40), p(30, 70)]).unwrap();
        assert_eq!((b.lo, b.hi), (p(10, 20), p(60, 70)));
        for (corner, expected) in [
            (OriginCorner::BottomLeft, p(10, 70)),
            (OriginCorner::BottomRight, p(60, 70)),
            (OriginCorner::TopLeft, p(10, 20)),
            (OriginCorner::TopRight, p(60, 20)),
        ] {
            assert_eq!(anchor(b, corner), expected, "{corner:?}");
            let frame = Frame {
                corner,
                width: 400,
                height: 300,
            };
            let machine =
                [b.lo, b.hi, p(b.lo.x, b.hi.y), p(b.hi.x, b.lo.y)].map(|q| frame.machine_point(q));
            let min = p(
                machine.iter().map(|q| q.x).min().unwrap(),
                machine.iter().map(|q| q.y).min().unwrap(),
            );
            assert_eq!(frame.machine_point(expected), min, "{corner:?}");
        }
    }

    #[test]
    fn the_shift_puts_the_anchor_on_the_user_origin() {
        let b = burn_box([p(10, 20), p(60, 70)]).unwrap();
        for corner in OriginCorner::ALL {
            let frame = Frame {
                corner,
                width: 400,
                height: 300,
            };
            let origin = p(150, 100);
            let d = shift_from(frame, anchor(b, corner), origin);
            let a = anchor(b, corner);
            assert_eq!(frame.machine_point(p(a.x + d.x, a.y + d.y)), origin);
        }
        assert_eq!(burn_box([]), None);
    }

    #[test]
    fn a_pressed_anchor_is_that_point_of_the_box_and_none_keeps_the_origin_corner() {
        let b = burn_box([p(10, 20), p(60, 71)]).unwrap();
        let corner = OriginCorner::BottomLeft;
        assert_eq!(anchor_of(b, None, corner), anchor(b, corner));
        let expected = [
            (BoxAnchor::TopLeft, p(10, 20)),
            (BoxAnchor::TopCentre, p(35, 20)),
            (BoxAnchor::TopRight, p(60, 20)),
            (BoxAnchor::LeftMiddle, p(10, 45)),
            (BoxAnchor::Centre, p(35, 45)),
            (BoxAnchor::RightMiddle, p(60, 45)),
            (BoxAnchor::BottomLeft, p(10, 71)),
            (BoxAnchor::BottomCentre, p(35, 71)),
            (BoxAnchor::BottomRight, p(60, 71)),
        ];
        for (pressed, at) in expected {
            assert_eq!(anchor_of(b, Some(pressed), corner), at, "{pressed:?}");
        }
        assert_eq!(
            anchor_of(
                burn_box([p(-3, 0), p(0, 0)]).unwrap(),
                Some(BoxAnchor::Centre),
                corner
            )
            .x,
            -2,
            "centres round down, also below zero"
        );
    }

    #[test]
    fn shift_from_puts_any_point_on_the_target() {
        for corner in OriginCorner::ALL {
            let frame = Frame {
                corner,
                width: 400,
                height: 300,
            };
            let from = p(35, 45);
            let d = shift_from(frame, from, p(150, 100));
            assert_eq!(
                frame.machine_point(p(from.x + d.x, from.y + d.y)),
                p(150, 100)
            );
        }
    }
}
