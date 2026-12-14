//! The probe legs against fixtures (S16-C10): the one crossing check of slice 15 asked for a
//! leg before it is written, so the press names the fixture and nothing is sent.

use super::{Mm, Point};
use crate::keep_out::{Clearance, CrossKind, KeepOut, PathLeg, Tolerance, Xyz, crossings};

/// What the check says of one leg.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LegCheck {
    /// No keep-out is entered.
    Clear,
    /// The leg enters this fixture's keep-out below its top plus clearance.
    Crosses(String),
    /// No work offset is known, so fixtures (in work coordinates) cannot be placed.
    NotChecked,
}

/// Checks the straight leg `from` to `to` (machine coordinates) against `keep`, which is in work
/// coordinates: `work_offset` is the work zero in machine coordinates, `None` when unknown. The
/// tip's radius widens the keep-out like a tool's.
#[must_use]
pub fn check_leg(
    from: Point,
    to: Point,
    work_offset: Option<[Mm; 3]>,
    keep: &[KeepOut],
    tip_radius: Mm,
) -> LegCheck {
    let Some(offset) = work_offset else {
        return LegCheck::NotChecked;
    };
    let work = |p: Point| {
        Xyz::new(
            p[0].get() - offset[0].get(),
            p[1].get() - offset[1].get(),
            p[2].get() - offset[2].get(),
        )
    };
    let (Some(a), Some(b)) = (work(from), work(to)) else {
        return LegCheck::NotChecked;
    };
    let leg = PathLeg {
        from: a,
        to: b,
        arc: None,
        kind: CrossKind::Rapid,
    };
    let found = crossings(
        &[leg],
        keep,
        Clearance::for_tool(tip_radius.get()),
        Tolerance::DEFAULT,
    );
    found
        .first()
        .map_or(LegCheck::Clear, |c| LegCheck::Crosses(c.name.clone()))
}
