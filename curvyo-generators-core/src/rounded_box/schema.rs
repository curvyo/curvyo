//! The rounded box's parameter groups (UX notes of `0147` §3, §4; keys are file format).

use curvyo_extension_core::Curve::{Linear, Log};
use curvyo_extension_core::{ChoiceOption, ParamGroup, ShownWhen};

use crate::fields::joints::{JointSize, advanced};
use crate::fields::material::following;
use crate::fields::{gap, hollow, material, seat, size, slits};
use crate::schema::{choice, length, switch_on, tracked, when};

pub(crate) const TOP_SHAPE: &[ChoiceOption] = &[
    ChoiceOption {
        id: "flat",
        label: "Flat",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "curved",
        label: "Curved",
        detail: None,
        group: None,
    },
];

fn size() -> ParamGroup {
    let mut params = size::rows();
    params.extend([
        tracked(
            length(
                "corner_radius",
                "Corner radius",
                (1.0, 1000.0),
                15.0,
                (0.5, 2),
            ),
            1.0,
            100.0,
            Log,
        ),
        choice("top_shape", "Top shape", TOP_SHAPE, "flat"),
    ]);
    ParamGroup {
        label: "Size",
        params,
    }
}

pub(crate) fn base() -> ParamGroup {
    ParamGroup {
        label: "Base",
        params: vec![
            following("plate_thickness", "Inner base thickness"),
            tracked(
                length("base_inset", "Base inset", (0.0, 50.0), 0.0, (0.5, 2)),
                0.0,
                50.0,
                Linear,
            ),
            switch_on("base_cover", "Base cover"),
            when(
                following("cover_thickness", "Cover thickness"),
                ShownWhen::On { key: "base_cover" },
            ),
        ],
    }
}

/// The Lid rows' conditions, which the curved top's rows build on.
const LID_ON: ShownWhen = ShownWhen::On { key: "lid" };
const SEATED: ShownWhen = ShownWhen::AllOn {
    keys: &["lid", "lid_seat"],
};
const HOLLOW_ON: ShownWhen = ShownWhen::AllOn {
    keys: &["lid", "lid_seat", "finger_hollow"],
};

pub(crate) fn lid() -> ParamGroup {
    let mut params = vec![
        switch_on("lid", "Lid"),
        when(following("lid_thickness", "Lid thickness"), LID_ON),
    ];
    params.extend(seat::rows(Some(LID_ON), SEATED));
    params.extend(hollow::rows(Some(SEATED), HOLLOW_ON));
    ParamGroup {
        label: "Lid",
        params,
    }
}

/// The rounded box's Material: Thickness, then the two plates only the curved top has.
fn rounded_material() -> ParamGroup {
    let mut group = material::group();
    let mut extra = vec![
        when(
            following("end_plate_thickness", "End plate thickness"),
            CURVED,
        ),
        when(following("front_thickness", "Front thickness"), CURVED),
    ];
    group.params.splice(1..1, extra.drain(..));
    group
}

const FLAT: ShownWhen = ShownWhen::Is {
    key: "top_shape",
    choice: "flat",
};
const CURVED: ShownWhen = ShownWhen::Is {
    key: "top_shape",
    choice: "curved",
};
const FLAT_COVER: ShownWhen = ShownWhen::All {
    conditions: &[ShownWhen::On { key: "base_cover" }, FLAT],
};
const FLAT_LID: ShownWhen = ShownWhen::All {
    conditions: &[LID_ON, FLAT],
};
const FLAT_RING: ShownWhen = ShownWhen::All {
    conditions: &[SEATED, FLAT],
};
const HOLLOW_SWITCH: ShownWhen = ShownWhen::Any {
    conditions: &[SEATED, CURVED],
};
const HOLLOW_SIZE: ShownWhen = ShownWhen::Any {
    conditions: &[
        HOLLOW_ON,
        ShownWhen::All {
            conditions: &[
                CURVED,
                ShownWhen::On {
                    key: "finger_hollow",
                },
            ],
        },
    ],
};

/// `group` with the conditions of the curved top on the rows `rules` name (ADR 0082 §11): only the
/// rounded box's groups carry them, so the path box's manifest does not change.
fn conditioned(mut group: ParamGroup, rules: &[(&str, ShownWhen)]) -> ParamGroup {
    for param in &mut group.params {
        if let Some((_, condition)) = rules.iter().find(|(key, _)| *key == param.key) {
            param.shown_when = Some(*condition);
        }
    }
    group
}

pub(crate) fn groups() -> Vec<ParamGroup> {
    vec![
        size(),
        rounded_material(),
        conditioned(
            slits::group(true, true),
            &[("wall_slits", FLAT), ("bend_tabs", FLAT)],
        ),
        conditioned(
            base(),
            &[
                ("base_inset", FLAT),
                ("base_cover", FLAT),
                ("cover_thickness", FLAT_COVER),
            ],
        ),
        conditioned(
            lid(),
            &[
                ("lid", FLAT),
                ("lid_thickness", FLAT_LID),
                ("lid_seat", FLAT_LID),
                ("ring_thickness", FLAT_RING),
                ("finger_hollow", HOLLOW_SWITCH),
                ("hollow_width", HOLLOW_SIZE),
                ("hollow_depth", HOLLOW_SIZE),
            ],
        ),
        gap::group(),
        advanced(JointSize::Tab),
    ]
}
