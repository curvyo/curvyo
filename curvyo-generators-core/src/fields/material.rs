//! The Material fields of a box, from the wall rows to the part thicknesses that follow them.

use curvyo_document_core::Length;
use curvyo_extension_core::Curve::Linear;
use curvyo_extension_core::{Param, ParamGroup, ParamValue};

use crate::schema::{automatic, length, tracked};
use crate::values::Values;

/// The range of a thickness, in mm.
const THICKNESS: (f64, f64) = (0.1, 50.0);

/// A plate part's thickness that follows the wall: stored 0 means automatic.
pub(crate) const FOLLOWING: [&str; 4] = [
    "plate_thickness",
    "cover_thickness",
    "ring_thickness",
    "lid_thickness",
];

/// The wall thickness row under `label`.
pub(crate) fn thickness(label: &'static str) -> Param {
    tracked(
        length("thickness", label, THICKNESS, 3.0, (0.1, 2)),
        0.1,
        12.0,
        Linear,
    )
}

/// The Kerf compensation row.
pub(crate) fn kerf() -> Param {
    tracked(
        length("kerf", "Kerf compensation", (0.0, 2.0), 0.0, (0.01, 3)),
        0.0,
        0.5,
        Linear,
    )
}

/// The Material group: the thickness under `label`, then the kerf.
pub(crate) fn group(label: &'static str) -> ParamGroup {
    ParamGroup {
        label: "Material",
        params: vec![thickness(label), kerf()],
    }
}

/// A thickness that follows the wall thickness while stored 0.
pub(crate) fn following(key: &'static str, label: &'static str) -> Param {
    tracked(
        automatic(length(key, label, THICKNESS, 0.0, (0.1, 2))),
        0.1,
        12.0,
        Linear,
    )
}

/// The thickness of the part `key`: its own value, else the wall's.
pub(crate) fn used(v: &Values<'_>, key: &str, wall: f64) -> f64 {
    v.own(key).unwrap_or(wall)
}

/// The part thicknesses of [`FOLLOWING`] the generator used where the maker stored 0, given the
/// values in the order base, cover, ring, lid.
pub(crate) fn used_parts(v: &Values<'_>, values: [f64; 4]) -> Vec<(&'static str, ParamValue)> {
    FOLLOWING
        .into_iter()
        .zip(values)
        .filter(|(key, _)| v.mm(key) == 0.0)
        .map(|(key, value)| (key, ParamValue::Length(Length::from_mm(value))))
        .collect()
}
