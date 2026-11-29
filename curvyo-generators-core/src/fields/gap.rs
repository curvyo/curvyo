//! The Layout row every box shows: the gap between the laid-out parts.

use curvyo_extension_core::Curve::Linear;
use curvyo_extension_core::{Param, ParamGroup};

use crate::schema::{length, tracked};

/// The Gap row.
pub(crate) fn row() -> Param {
    tracked(
        length("gap", "Gap", (0.0, 100.0), 5.0, (1.0, 2)),
        0.0,
        50.0,
        Linear,
    )
}

/// The Layout group.
pub(crate) fn group() -> ParamGroup {
    ParamGroup {
        label: "Layout",
        params: vec![row()],
    }
}
