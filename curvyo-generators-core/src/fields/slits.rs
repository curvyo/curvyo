//! The slit fields every slit-bent box shows, from row to used value.

use curvyo_document_core::Length;
use curvyo_extension_core::Curve::{Linear, Log};
use curvyo_extension_core::{ChoiceOption, Param, ParamGroup, ParamValue, ShownWhen};

use crate::schema::{automatic, choice, count, initial, length, tracked, when};
use crate::slit_bend::{SlitKind, SlitPattern};
use crate::values::Values;

const PATTERN: &[ChoiceOption] = &[
    ChoiceOption {
        id: "straight",
        label: "Straight",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "offset",
        label: "Offset",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "wave",
        label: "Wave",
        detail: None,
        group: None,
    },
];

const WALL_SLITS: &[ChoiceOption] = &[
    ChoiceOption {
        id: "corners",
        label: "Corners only",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "all",
        label: "All round",
        detail: None,
        group: None,
    },
];

/// How a tab on a bend meets the wall's slits (ADR 0089 decision 2).
const BEND_TABS: &[ChoiceOption] = &[
    ChoiceOption {
        id: "window",
        label: "Flat window",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "curve",
        label: "Curve",
        detail: None,
        group: None,
    },
];

/// The Slits group; `wall_slits` and `bend_tabs` say whether it holds those two rows.
pub(crate) fn group(wall_slits: bool, bend_tabs: bool) -> ParamGroup {
    ParamGroup {
        label: "Slits",
        params: rows(wall_slits, bend_tabs, None),
    }
}

/// The slit rows; `wall_slits` and `bend_tabs` say whether they hold those two rows. With `when`
/// `(every, rows)`, every row is drawn while `every` holds and Slit rows while `rows` holds (the
/// caller joins its own condition to the Offset rule), else each row keeps its own condition.
pub(crate) fn rows(
    wall_slits: bool,
    bend_tabs: bool,
    when_shown: Option<(ShownWhen, ShownWhen)>,
) -> Vec<Param> {
    let mut params = vec![choice("slit_pattern", "Slit pattern", PATTERN, "straight")];
    if wall_slits {
        params.push(choice("wall_slits", "Wall slits", WALL_SLITS, "corners"));
    }
    if bend_tabs {
        params.push(initial(
            choice("bend_tabs", "Bend through tabs", BEND_TABS, "window"),
            "curve",
        ));
    }
    params.extend([
        tracked(
            automatic(length(
                "slit_width",
                "Slit width",
                (0.2, 5.0),
                0.0,
                (0.05, 3),
            )),
            0.2,
            2.0,
            Linear,
        ),
        tracked(
            automatic(length(
                "slit_spacing",
                "Slit spacing",
                (0.5, 50.0),
                0.0,
                (0.1, 2),
            )),
            0.5,
            20.0,
            Log,
        ),
        when(
            tracked(
                automatic(count("slit_rows", "Slit rows", 1, 20, 0)),
                1.0,
                10.0,
                Linear,
            ),
            ShownWhen::Is {
                key: "slit_pattern",
                choice: "offset",
            },
        ),
    ]);
    if let Some((every, rows)) = when_shown {
        for param in &mut params {
            param.shown_when = Some(if param.key == "slit_rows" {
                rows
            } else {
                every
            });
        }
    }
    params
}

/// The least spacing of two slits of `width`: Wave slots lean 28 degrees, so neighbours need
/// (width + 1 mm) / 0.88 (ADR 0082 §5).
pub(crate) fn least_spacing(kind: SlitKind, width: f64) -> f64 {
    if kind == SlitKind::Wave {
        (width + 1.0) / 0.88
    } else {
        width + 1.0
    }
}

/// The slit values the generator used where the maker stored 0 (width, spacing, rows); `spacing`
/// is the spacing it used, which a path box takes from its own bends.
pub(crate) fn used(
    v: &Values<'_>,
    pattern: &SlitPattern,
    spacing: f64,
) -> Vec<(&'static str, ParamValue)> {
    let length = |mm: f64| ParamValue::Length(Length::from_mm(mm));
    let mut used = Vec::new();
    if v.mm("slit_width") == 0.0 {
        used.push(("slit_width", length(pattern.width.as_mm())));
    }
    if v.mm("slit_spacing") == 0.0 {
        used.push(("slit_spacing", length(spacing)));
    }
    if v.count("slit_rows") == 0 {
        used.push(("slit_rows", ParamValue::Count(pattern.rows)));
    }
    used
}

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
    let least = least_spacing(kind, width);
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
