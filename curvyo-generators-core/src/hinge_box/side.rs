//! The hinge frame of a hinge box: which wall the lid hinges on, mapped to the size keys the
//! frame's width and depth are stored under (ADR 0106 Amendment 2 decision 6).
//!
//! The generator builds every part as for a lid hinged on the back, in a frame whose back is the
//! hinge wall; this map is the only place that knows the physical side.

use curvyo_extension_core::{ChoiceOption, Warning};

use crate::values::Values;

/// The four sides (Frage 475 B, Frage 482 A); the ids are file format.
pub(crate) const SIDES: &[ChoiceOption] = &[
    ChoiceOption {
        id: "back",
        label: "Back",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "left",
        label: "Left",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "right",
        label: "Right",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "front",
        label: "Front",
        detail: None,
        group: None,
    },
];

/// The wall the lid hinges on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    Back,
    Left,
    Right,
    Front,
}

impl Side {
    /// The stored side; an absent or unknown id reads Back.
    pub(crate) fn read(v: &Values<'_>) -> Self {
        match v.choice("hinge_side").as_str() {
            "left" => Self::Left,
            "right" => Self::Right,
            "front" => Self::Front,
            _ => Self::Back,
        }
    }

    /// The keys the frame's width (along the hinge and the catch wall) and depth (across them)
    /// are stored under.
    pub(crate) fn keys(self) -> (&'static str, &'static str) {
        match self {
            Self::Back | Self::Front => ("inner_width", "inner_depth"),
            Self::Left | Self::Right => ("inner_depth", "inner_width"),
        }
    }

    /// The quarter turns (each `(x, y)` to `(-y, x)` on screen) that bring the bottom from the
    /// frame into the page axes, width along x.
    pub(crate) fn quarters(self) -> u8 {
        match self {
            Self::Back => 0,
            Self::Left => 1,
            Self::Front => 2,
            Self::Right => 3,
        }
    }
}

/// The notice of an unknown side, which reads Back (ADR 0106 Amendment 2 decision 6).
pub(crate) fn warnings(v: &Values<'_>) -> Option<Warning> {
    v.unknown_choice("hinge_side").then(|| Warning {
        id: "unknown_hinge_side",
        pieces: Vec::new(),
        value: None,
        limit: None,
        param: None,
        subject: None,
    })
}
