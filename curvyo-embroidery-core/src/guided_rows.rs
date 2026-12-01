//! A Guided fill's rows of the Parallel offset strategy (`specs/0160-embroidery` criterion 82,
//! `adrs.md` EM21): one-sided parallels of the extended guide through geometry-core, each a whole
//! number of row spacings away, in order across the area.

use curvyo_document_core::{Length, Tolerance};
use curvyo_geometry_core::{OffsetJoin, open_parallel};
use curvyo_inkstitch_core::{Mm, extend_guide};

use crate::fill_area::Ring;
use crate::plan::FLATTEN_MM;

/// The parallels of `guide` (extended across the area of `rings`) at every whole multiple of
/// `row_spacing`, the guide itself among them, from the farthest on its right to the farthest on
/// its left.
pub(crate) fn parallel_rows(rings: &[Ring], guide: &[kurbo::Point], row_spacing: Mm) -> Vec<Ring> {
    let spacing = row_spacing.get().max(0.1);
    let line: Vec<curvyo_document_core::Point> = extend_guide(guide, rings)
        .into_iter()
        .map(|p| curvyo_document_core::Point::new(p.x, p.y))
        .collect();
    let all: Vec<kurbo::Point> = rings
        .iter()
        .flatten()
        .copied()
        .chain(guide.iter().copied())
        .collect();
    let (lo, hi) = all.iter().fold(
        (
            kurbo::Point::new(f64::MAX, f64::MAX),
            kurbo::Point::new(f64::MIN, f64::MIN),
        ),
        |(lo, hi), p| {
            (
                kurbo::Point::new(lo.x.min(p.x), lo.y.min(p.y)),
                kurbo::Point::new(hi.x.max(p.x), hi.y.max(p.y)),
            )
        },
    );
    #[allow(clippy::cast_possible_truncation)] // the area's diagonal over the spacing
    let reach = (lo.distance(hi) / spacing).ceil() as i64;
    let tolerance = Tolerance::from_mm(FLATTEN_MM);
    #[allow(clippy::cast_precision_loss)] // row numbers
    (-reach..=reach)
        .map(|k| {
            open_parallel(
                &line,
                Length::from_mm(k as f64 * spacing),
                OffsetJoin::Round,
                tolerance,
            )
            .into_iter()
            .map(|p| kurbo::Point::new(p.x, p.y))
            .collect()
        })
        .collect()
}
