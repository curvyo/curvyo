//! The joint fields of a box, from the rows of the Joints group to the fitted finger layout.

use curvyo_extension_core::Curve::{Linear, Log};
use curvyo_extension_core::{ChoiceOption, Param, ParamGroup, ShownWhen};

use crate::fingers::Split;
use crate::joint_layout::{self, Fitted, Joints};
use crate::schema::{automatic, choice, count, length, tracked, when};
use crate::values::Values;

/// How the tabs of an edge are spread (spec `0155` criterion 19).
pub(crate) const JOINT_PATTERN: &[ChoiceOption] = &[
    ChoiceOption {
        id: "even",
        label: "Even",
        detail: None,
        group: None,
    },
    ChoiceOption {
        id: "centred",
        label: "Centred",
        detail: None,
        group: None,
    },
];

/// The condition of the gap and the spread: the pattern is Centred.
pub(crate) const CENTRED: ShownWhen = ShownWhen::Is {
    key: "joint_pattern",
    choice: "centred",
};

/// Which joint the Joint size row sizes: the Box's fingers (key `finger_width`) or the tabs of a
/// slit-bent wall (key `joint_width`); the keys are file format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum JointSize {
    Finger,
    Tab,
}

/// The Clearance row.
pub(crate) fn clearance() -> Param {
    tracked(
        length("clearance", "Clearance", (0.0, 2.0), 0.0, (0.01, 3)),
        0.0,
        0.5,
        Linear,
    )
}

/// The Joint size row of `size`.
fn joint_size(size: JointSize) -> Param {
    match size {
        JointSize::Finger => tracked(
            length("finger_width", "Joint size", (0.5, 200.0), 6.0, (0.5, 2)),
            0.5,
            50.0,
            Log,
        ),
        JointSize::Tab => tracked(
            automatic(length(
                "joint_width",
                "Joint size",
                (1.0, 200.0),
                0.0,
                (0.5, 2),
            )),
            1.0,
            30.0,
            Linear,
        ),
    }
}

/// The Advanced group: the joint layout of the tabs (spec `0155` criteria 18 to 20) with the Joint
/// size of `size`.
pub(crate) fn advanced(size: JointSize) -> ParamGroup {
    ParamGroup {
        label: "Advanced",
        params: vec![
            choice("joint_pattern", "Joint pattern", JOINT_PATTERN, "even"),
            tracked(
                automatic(count("joint_count", "Joint count", 1, 200, 0)),
                1.0,
                20.0,
                Linear,
            ),
            joint_size(size),
            when(
                tracked(
                    automatic(length(
                        "joint_gap",
                        "Joint gap",
                        (1.0, 400.0),
                        0.0,
                        (0.5, 2),
                    )),
                    1.0,
                    60.0,
                    Linear,
                ),
                CENTRED,
            ),
            when(
                tracked(
                    count("joint_spread", "Joint spread", 0, 100, 0),
                    0.0,
                    100.0,
                    Linear,
                ),
                CENTRED,
            ),
        ],
    }
}

/// Moves the Box's Joint size, Clearance and Kerf into their ranges, with `smallest` the least
/// inner size and the thickness already clamped: j <= smallest, c <= 0.4 j, k <= min(t, 0.4 j).
/// Returns the Joint size.
pub(crate) fn clamp_fingers(v: &mut Values<'_>, smallest: f64) -> f64 {
    v.limit_mm("finger_width", 0.0, smallest);
    let width = v.mm("finger_width");
    v.limit_mm("clearance", 0.0, 0.4 * width);
    v.limit_mm("kerf", 0.0, v.mm("thickness").min(0.4 * width));
    width
}

/// The finger layout of a box: the fitted joints and the pieces along each inner size.
pub(crate) struct FingerFit {
    pub(crate) fitted: Fitted,
    /// The pieces of the joint edges along the width, the depth and the height.
    pub(crate) finger: (Split, Split, Split),
}

/// Fits the typed count, gap and spread to the three inner `spans` for fingers of `width`, moves
/// the stored values that do not fit and splits each span.
pub(crate) fn fit_fingers(v: &mut Values<'_>, spans: [f64; 3], width: f64) -> FingerFit {
    let (fitted, [along_width, along_depth, along_height]) = fit_finger_spans(v, spans, width);
    FingerFit {
        fitted,
        finger: (along_width, along_depth, along_height),
    }
}

/// Fits the typed count, gap and spread to every span of `spans` for fingers of `width` (the
/// hinge box's In wall adds a fourth, ADR 0106 Amendment 3 decision 4), moves the stored values
/// that do not fit and returns the pieces of each span in order.
pub(crate) fn fit_finger_spans<const N: usize>(
    v: &mut Values<'_>,
    spans: [f64; N],
    width: f64,
) -> (Fitted, [Split; N]) {
    // Finger width is the Joint size: its own clamps stay, the layout fits count, gap and spread.
    let asked = Joints::read(v, "finger_width");
    let mut fitted = joint_layout::fit_fingers(
        &spans,
        width,
        Joints {
            width: None,
            ..asked
        },
    );
    joint_layout::apply(v, &fitted.limits, "finger_width");
    let joints = Joints {
        width: Some(width),
        ..fitted.joints
    };
    let splits = spans.map(|span| joint_layout::finger_split(span, width, &joints));
    fitted.used_count = splits.iter().map(Split::fingers).max();
    (fitted, splits)
}
