//! The slit values a slit-bent box reads from its rows.

use curvyo_document_core::Length;

use crate::slit_bend::{SlitKind, SlitPattern};
use crate::values::Values;

/// The slit values for a wall of thickness `wall`, kerf `kerf` and bends of `radius` (the radius
/// the automatic spacing is derived from).
pub(crate) fn read(
    v: &mut Values<'_>,
    (wall, kerf, radius): (f64, f64, f64),
    strip_height: f64,
) -> (SlitPattern, bool) {
    if v.own("slit_width").is_some() {
        v.limit_mm("slit_width", kerf + 0.2, f64::MAX);
    }
    let width = v.own("slit_width").unwrap_or(kerf + 0.3);
    let kind = match v.choice("slit_pattern").as_str() {
        "offset" => SlitKind::Offset,
        "wave" => SlitKind::Wave,
        _ => SlitKind::Straight,
    };
    // Wave slots lean 28 degrees: neighbours need (width + 1 mm) / 0.88 (ADR 0082 §5).
    let least = if kind == SlitKind::Wave {
        (width + 1.0) / 0.88
    } else {
        width + 1.0
    };
    if v.own("slit_spacing").is_some() {
        if kind == SlitKind::Wave {
            v.limit_min_for("slit_spacing", least, "Wave pattern");
        } else {
            v.limit_mm("slit_spacing", least, f64::MAX);
        }
    }
    let spacing = v.own("slit_spacing").unwrap_or((0.22 * radius).max(least));
    let rows = match v.count("slit_rows") {
        0 => {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let rows = (strip_height / (10.0 * wall)).round().max(1.0) as u32;
            rows
        }
        typed => typed,
    };
    (
        SlitPattern {
            kind,
            width: Length::from_mm(width),
            spacing: Length::from_mm(spacing),
            bridge: Length::from_mm(wall),
            rows,
        },
        v.choice("wall_slits") == "all",
    )
}
