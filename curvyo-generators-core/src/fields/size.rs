//! The inner size fields of a box, from the rows to the Scale edit.

use curvyo_document_core::Length;
use curvyo_extension_core::Curve::Log;
use curvyo_extension_core::{Edit, GenerateRequest, Param, ParamValue, StoredParams};

use crate::schema::{length, tracked};
use crate::values::raw_mm;

/// The range of the three inner sizes, in mm.
pub(crate) const INNER: (f64, f64) = (10.0, 2000.0);

const KEYS: [&str; 3] = ["inner_width", "inner_depth", "inner_height"];

fn row(key: &'static str, label: &'static str, default: f64) -> Param {
    tracked(
        length(key, label, INNER, default, (1.0, 2)),
        10.0,
        500.0,
        Log,
    )
}

/// The Inner height row.
pub(crate) fn height() -> Param {
    row("inner_height", "Inner height", 50.0)
}

/// The three inner size rows; the width default differs per kind.
pub(crate) fn rows(width_default: f64) -> Vec<Param> {
    vec![
        row("inner_width", "Inner width", width_default),
        row("inner_depth", "Inner depth", 80.0),
        height(),
    ]
}

/// The stored values of `request` with a Scale edit applied to the three inner sizes before the
/// schema clamps them; a missing size scales its default from `schema`.
pub(crate) fn scaled(request: &GenerateRequest<'_>, schema: &[Param]) -> StoredParams {
    let mut raw = request.params.clone();
    if let Some(Edit::Scale(factor)) = request.edit {
        for key in KEYS {
            let default = schema
                .iter()
                .find(|param| param.key == key)
                .and_then(|param| param.default.length())
                .map_or(0.0, Length::as_mm);
            let scaled = raw_mm(request.params, key, default) * factor.0;
            raw.insert(
                key.to_owned(),
                ParamValue::Length(Length::from_mm(scaled)).to_stored(),
            );
        }
    }
    raw
}
