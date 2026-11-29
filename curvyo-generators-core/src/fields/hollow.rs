//! The finger hollow fields of a lid or front, from the rows to the limits of its size.

use curvyo_document_core::Length;
use curvyo_extension_core::Curve::Linear;
use curvyo_extension_core::{Param, ParamValue, ShownWhen};

use crate::schema::{length, switch_on, tracked, when};
use crate::values::Values;
use crate::wall_plates::Hollow;

/// The three hollow rows: the switch drawn while `switch` holds (always for `None`), the width
/// and the depth while `size` holds.
pub(crate) fn rows(switch: Option<ShownWhen>, size: ShownWhen) -> Vec<Param> {
    let mut on = switch_on("finger_hollow", "Finger hollow");
    on.shown_when = switch;
    vec![
        on,
        when(
            tracked(
                length("hollow_width", "Hollow width", (5.0, 200.0), 16.0, (1.0, 2)),
                5.0,
                60.0,
                Linear,
            ),
            size,
        ),
        when(
            tracked(
                length("hollow_depth", "Hollow depth", (2.0, 100.0), 8.0, (0.5, 2)),
                2.0,
                30.0,
                Linear,
            ),
            size,
        ),
    ]
}

/// The hollow the stored values ask for while `shown`, else none.
pub(crate) fn read(v: &Values<'_>, shown: bool) -> Option<Hollow> {
    (shown && v.switch("finger_hollow")).then(|| Hollow {
        width: v.mm("hollow_width"),
        depth: v.mm("hollow_depth"),
    })
}

/// Moves the hollow's width into 5 mm..`widest` and its depth from half the width up to
/// `deepest(half)`, each change reported. Returns the depth bound used. The caller computes
/// `widest` and `deepest` from its own geometry.
pub(crate) fn limit(v: &mut Values<'_>, widest: f64, deepest: impl Fn(f64) -> f64) -> f64 {
    v.limit_mm("hollow_width", 5.0, widest);
    let half = v.mm("hollow_width") / 2.0;
    let bound = deepest(half);
    v.limit_mm("hollow_depth", half, bound);
    bound
}

/// The hollow's two limits as the values `Generated::limits` lists.
pub(crate) fn limits(widest: f64, deepest: f64) -> [(&'static str, ParamValue); 2] {
    let mm = |value: f64| ParamValue::Length(Length::from_mm(value));
    [("hollow_width", mm(widest)), ("hollow_depth", mm(deepest))]
}
