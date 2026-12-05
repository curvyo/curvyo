//! The box's parameter groups (UX notes of `0141` §5).

use curvyo_extension_core::{ChoiceOption, ParamGroup};

use crate::fields::joints::{JointSize, advanced, clearance};
use crate::fields::{gap, material, size};
use crate::schema::choice;

pub(crate) const LID: &[ChoiceOption] = &[
    ChoiceOption {
        id: "none",
        label: "None",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "flat",
        label: "Flat",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "fingers",
        label: "Fingers",
        detail: None,
        group: None,
    },
];

pub(crate) fn groups() -> Vec<ParamGroup> {
    vec![
        ParamGroup {
            label: "Size",
            params: size::rows(),
        },
        material::group(),
        ParamGroup {
            label: "Joints",
            params: vec![clearance()],
        },
        ParamGroup {
            label: "Lid",
            params: vec![choice("lid", "Lid", LID, "none")],
        },
        gap::group(),
        advanced(JointSize::Finger),
    ]
}
