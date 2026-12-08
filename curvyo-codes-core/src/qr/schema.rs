//! The QR code's parameter groups (UX notes of `0144` §3; the keys are file format, ADR 0034 §5).

use curvyo_extension_core::{
    ChoiceOption, Curve, ParamGroup, ParamKind, ParamValue, ShownWhen, TextInput,
};

use crate::rows::{choice, length, percent, row, shown, switch, tracked};

/// The module size range in mm.
pub(crate) const MODULE_RANGE: (f64, f64) = (0.1, 20.0);
/// The quiet zone range in modules.
pub(crate) const QUIET_RANGE: (u32, u32) = (0, 10);
/// The default content (a visible, harmless placeholder).
pub(crate) const DEFAULT_CONTENT: &str = "https://example.com";

const SHAPES: &[ChoiceOption] = &[
    ChoiceOption {
        id: "square",
        label: "Square",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "rounded",
        label: "Rounded square",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "dot",
        label: "Dot",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "diamond",
        label: "Diamond",
        detail: None,
        group: None,
    },
];
const FINDERS: &[ChoiceOption] = &[
    ChoiceOption {
        id: "square",
        label: "Square",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "rounded",
        label: "Rounded",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "circle",
        label: "Circle",
        detail: None,
        group: None,
    },
];
/// The outer ring has no Circle in slice 1: the independent decoder cannot read it (spec 0144 criterion 6).
const FINDERS_OUTER: &[ChoiceOption] = &[
    ChoiceOption {
        id: "square",
        label: "Square",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "rounded",
        label: "Rounded",
        detail: None,
        group: None,
    },
];
const LEVELS: &[ChoiceOption] = &[
    ChoiceOption {
        id: "l",
        label: "L 7 %",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "m",
        label: "M 15 %",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "q",
        label: "Q 25 %",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "h",
        label: "H 30 %",
        detail: None,
        group: None,
    },
];
const OUTPUTS: &[ChoiceOption] = &[
    ChoiceOption {
        id: "merged",
        label: "Merged",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "separate",
        label: "Separate",
        detail: None,
        group: None,
    },
];

const LOGO_ON: ShownWhen = ShownWhen::On { key: "logo" };

pub(crate) fn groups() -> Vec<ParamGroup> {
    let mut groups = crate::content::schema::groups();
    groups.extend([
        size(29.0),
        modules(),
        finder(),
        ParamGroup {
            label: "Error correction",
            params: vec![choice("ec", "Error correction", LEVELS, "m")],
        },
        logo(),
        colours(true),
        advanced(4),
    ]);
    groups
}

/// The Colours group: Inverted, the Finder colour (QR only) and the Background.
pub(crate) fn colours(finder: bool) -> ParamGroup {
    ParamGroup {
        label: "Colours",
        params: crate::paint::rows(finder),
    }
}

pub(crate) fn content() -> ParamGroup {
    ParamGroup {
        label: "Content",
        params: vec![crate::rows::text(
            "content",
            "Content",
            (true, TextInput::Plain),
            DEFAULT_CONTENT,
        )],
    }
}

/// The Size group; `width` is the default outer width in mm (derived, so only the default).
pub(crate) fn size(width: f64) -> ParamGroup {
    ParamGroup {
        label: "Size",
        params: vec![
            tracked(
                length("module_size", "Module size", MODULE_RANGE, 1.0, 0.05),
                0.2,
                5.0,
                Curve::Log,
            ),
            // Derived: the outer width including the quiet zone (the Pitch diameter rule).
            tracked(
                length("width", "Width", (2.1, 4000.0), width, 1.0),
                5.0,
                300.0,
                Curve::Log,
            ),
        ],
    }
}

pub(crate) fn modules() -> ParamGroup {
    ParamGroup {
        label: "Modules",
        params: vec![
            choice("module_shape", "Module shape", SHAPES, "square"),
            shown(
                percent("rounding", "Rounding", (0, 50), 30),
                ShownWhen::Is {
                    key: "module_shape",
                    choice: "rounded",
                },
            ),
            percent("module_fill", "Module fill", (50, 100), 100),
        ],
    }
}

fn finder() -> ParamGroup {
    ParamGroup {
        label: "Finder",
        params: vec![
            choice("finder_outer", "Outer", FINDERS_OUTER, "square"),
            choice("finder_inner", "Inner", FINDERS, "square"),
        ],
    }
}

fn logo() -> ParamGroup {
    ParamGroup {
        label: "Logo",
        params: vec![
            switch("logo", "Clear area"),
            shown(
                percent("logo_rounding", "Corner rounding", (0, 100), 100),
                LOGO_ON,
            ),
            shown(percent("logo_size", "Size", (5, 35), 20), LOGO_ON),
            shown(
                row(
                    "logo_margin",
                    "Margin",
                    ParamKind::Count {
                        min: 0,
                        max: 2,
                        automatic: false,
                    },
                    ParamValue::Count(1),
                ),
                LOGO_ON,
            ),
        ],
    }
}

/// The Advanced group; `quiet` is the default Quiet zone in modules.
pub(crate) fn advanced(quiet: u32) -> ParamGroup {
    ParamGroup {
        label: "Advanced",
        params: vec![
            row(
                "quiet_zone",
                "Quiet zone",
                ParamKind::Count {
                    min: QUIET_RANGE.0,
                    max: QUIET_RANGE.1,
                    automatic: false,
                },
                ParamValue::Count(quiet),
            ),
            shown(
                choice("output", "Output", OUTPUTS, "merged"),
                ShownWhen::All {
                    conditions: &[
                        ShownWhen::Any {
                            conditions: &[
                                ShownWhen::Is {
                                    key: "module_shape",
                                    choice: "square",
                                },
                                ShownWhen::Is {
                                    key: "module_shape",
                                    choice: "rounded",
                                },
                            ],
                        },
                        ShownWhen::Full { key: "module_fill" },
                    ],
                },
            ),
        ],
    }
}
