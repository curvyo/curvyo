//! The box's parameter groups (UX notes of `0141` §5).

use curvyo_extension_core::{ChoiceOption, ParamGroup};

use crate::fields::joints::{JointSize, advanced, clearance};
use crate::fields::{gap, material, size};
use crate::schema::choice;

pub(crate) const LID: &[ChoiceOption] = &[
    ChoiceOption {
        id: "none",
        label: "None",
    },
    ChoiceOption {
        id: "flat",
        label: "Flat",
    },
    ChoiceOption {
        id: "fingers",
        label: "Fingers",
    },
];

pub(crate) fn groups() -> Vec<ParamGroup> {
    vec![
        ParamGroup {
            label: "Size",
            params: size::rows(100.0),
        },
        material::group("Thickness"),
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
