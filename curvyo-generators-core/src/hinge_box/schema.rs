//! The hinge box's parameter groups (UX notes of `0167` §3, §4; ADR 0106 decisions 2 and 6; keys
//! are file format).

use curvyo_extension_core::Curve::{Linear, Log};
use curvyo_extension_core::{ChoiceOption, ParamGroup, ParamKind, ParamValue, ShownWhen};

use super::side::SIDES;
use crate::fields::joints::{JointSize, advanced, clearance};
use crate::fields::{gap, hollow, material, seat, size, slits};
use crate::schema::{angle, automatic, choice, length, switch, tracked, when};

/// The three hinges (Frage 481 C; In wall from ADR 0106 Amendment 3); the ids are file format.
pub(crate) const HINGE: &[ChoiceOption] = &[
    ChoiceOption {
        id: "pin",
        label: "Pin",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "band",
        label: "Band",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "wall",
        label: "In wall",
        detail: None,
        group: None,
    },
];

/// The rows only the Band hinge shows.
const BAND: ShownWhen = ShownWhen::Is {
    key: "hinge",
    choice: "band",
};
/// The Opening angle: the hinges with a stop (In wall opens freely).
const STOPPED: ShownWhen = ShownWhen::Any {
    conditions: &[
        ShownWhen::Is {
            key: "hinge",
            choice: "pin",
        },
        ShownWhen::Is {
            key: "hinge",
            choice: "band",
        },
    ],
};
/// The rows the Pin and In wall hinges share (the axle hole).
const PIVOT: ShownWhen = ShownWhen::Any {
    conditions: &[
        ShownWhen::Is {
            key: "hinge",
            choice: "pin",
        },
        ShownWhen::Is {
            key: "hinge",
            choice: "wall",
        },
    ],
};
/// Slit rows: the Band hinge with the Offset pattern.
const BAND_OFFSET: ShownWhen = ShownWhen::All {
    conditions: &[
        BAND,
        ShownWhen::Is {
            key: "slit_pattern",
            choice: "offset",
        },
    ],
};
const HOLLOW_ON: ShownWhen = ShownWhen::On {
    key: "finger_hollow",
};
const CATCH_ON: ShownWhen = ShownWhen::On { key: "catch" };
const SEATED: ShownWhen = ShownWhen::On { key: "lid_seat" };

/// The Hinge group: the choice, the side, the Opening angle of every hinge, then the Band's radius and
/// slit rows (the slit rows sit here, not under Slits: criterion 16's named exemption).
fn hinge() -> ParamGroup {
    let mut opening = angle("hinge_angle", "Opening angle", (45.0, 180.0), 120.0);
    if let ParamKind::Angle { step, .. } = &mut opening.kind {
        *step = 1.0;
    }
    let mut params = vec![
        choice("hinge", "Hinge", HINGE, "wall"),
        choice("hinge_side", "Hinge side", SIDES, "back"),
        when(tracked(opening, 45.0, 180.0, Linear), STOPPED),
        when(
            tracked(
                automatic(length(
                    "hinge_hole",
                    "Axle hole",
                    (2.0, 1000.0),
                    0.0,
                    (0.5, 2),
                )),
                4.0,
                30.0,
                Log,
            ),
            PIVOT,
        ),
        when(
            tracked(
                automatic(length(
                    "hinge_radius",
                    "Hinge radius",
                    (1.0, 1000.0),
                    0.0,
                    (0.5, 2),
                )),
                3.0,
                80.0,
                Log,
            ),
            BAND,
        ),
    ];
    let mut slit_rows = slits::rows(false, false, Some((BAND, BAND_OFFSET)));
    // Offset is this kind's default pattern (spec criterion 1, a per-kind default).
    slit_rows[0].default = ParamValue::Choice("offset".to_owned());
    params.extend(slit_rows);
    ParamGroup {
        label: "Hinge",
        params,
    }
}

/// The Lid group: the finger hollow of the catch wall, the lid seat frame and the catch, all
/// always shown.
fn lid() -> ParamGroup {
    let mut params = hollow::rows(None, HOLLOW_ON);
    let mut seat_rows = seat::rows(None, SEATED);
    // The frame's width sits next to the seat switch, ahead of its material thickness.
    seat_rows.insert(
        1,
        when(
            tracked(
                automatic(length(
                    "ring_width",
                    "Ring width",
                    (0.5, 500.0),
                    0.0,
                    (0.5, 2),
                )),
                2.0,
                30.0,
                Linear,
            ),
            SEATED,
        ),
    );
    params.extend(seat_rows);
    params.push(switch("catch", "Catch"));
    params.push(when(
        tracked(
            automatic(length(
                "catch_inset",
                "Catch position",
                (1.0, 1000.0),
                0.0,
                (0.5, 2),
            )),
            10.0,
            60.0,
            Linear,
        ),
        CATCH_ON,
    ));
    ParamGroup {
        label: "Lid",
        params,
    }
}

pub(crate) fn groups() -> Vec<ParamGroup> {
    vec![
        ParamGroup {
            label: "Size",
            params: size::rows(),
        },
        material::group(),
        hinge(),
        lid(),
        ParamGroup {
            label: "Joints",
            params: vec![clearance()],
        },
        gap::group(),
        advanced(JointSize::Finger),
    ]
}
