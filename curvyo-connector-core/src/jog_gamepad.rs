//! How one gamepad snapshot reads as a jog wish: which pad key it holds, whether the step
//! button was pressed and whether everything mapped is at neutral (`specs/3q0n` S5-C3, S5-C4).
//!
//! The snapshot is the W3C "standard" layout of the browser's Gamepad API: axes 0 and 1 the
//! left stick, 2 and 3 the right stick (up is negative); buttons 0 to 3 the face buttons, 6 and 7
//! the triggers, 12 to 15 the D-pad.

use serde::{Deserialize, Serialize};

use crate::jog_devices::PadKey;

/// The deadzone of a mapping that was never changed.
pub const DEFAULT_DEADZONE: f32 = 0.12;
/// The smallest and the largest deadzone a mapping keeps.
pub const DEADZONE_RANGE: (f32, f32) = (0.05, 0.5);
/// How much the other stick axis must exceed the held one before the dominant axis changes.
const AXIS_SWITCH: f32 = 0.15;
/// A button counts as pressed from here.
const PRESSED: f32 = 0.5;

/// Where X and Y come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum XyFrom {
    /// The left stick, the dominant axis only.
    LeftStick,
    /// The D-pad.
    DPad,
}

/// Where Z comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZFrom {
    /// The right trigger up, the left trigger down.
    Triggers,
    /// The right stick, up and down.
    RightStick,
}

/// The face button that takes the next step of the strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepButton {
    /// Button 0.
    A,
    /// Button 1.
    B,
    /// Button 2.
    X,
    /// Button 3.
    Y,
}

impl StepButton {
    fn index(self) -> usize {
        match self {
            Self::A => 0,
            Self::B => 1,
            Self::X => 2,
            Self::Y => 3,
        }
    }
}

/// What one gamepad's inputs mean; kept on this computer, never in the project (S5-C13).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Mapping {
    /// Source of X and Y.
    pub xy: XyFrom,
    /// Source of Z.
    pub z: ZFrom,
    /// Stick and trigger values below this read as neutral.
    pub deadzone: f32,
    /// The step button.
    pub step: StepButton,
}

impl Default for Mapping {
    fn default() -> Self {
        Self {
            xy: XyFrom::LeftStick,
            z: ZFrom::Triggers,
            deadzone: DEFAULT_DEADZONE,
            step: StepButton::A,
        }
    }
}

impl Mapping {
    /// The mapping with its deadzone held to `DEADZONE_RANGE` (a value that is no number reads
    /// as the default).
    #[must_use]
    pub fn clamped(self) -> Self {
        let deadzone = if self.deadzone.is_nan() {
            DEFAULT_DEADZONE
        } else {
            self.deadzone.clamp(DEADZONE_RANGE.0, DEADZONE_RANGE.1)
        };
        Self { deadzone, ..self }
    }
}

/// What a snapshot says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Reading {
    /// The pad key held, X and Y before Z.
    pub want: Option<PadKey>,
    /// The step button is down.
    pub step: bool,
}

impl Reading {
    /// Every mapped input is at neutral.
    pub fn neutral(self) -> bool {
        self.want.is_none() && !self.step
    }
}

fn axis(axes: &[f32], index: usize) -> f32 {
    axes.get(index)
        .copied()
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
}

fn button(buttons: &[f32], index: usize) -> f32 {
    buttons
        .get(index)
        .copied()
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
}

/// The left stick's dominant axis beyond `dz`; `held` keeps its axis until the other one
/// clearly wins, so a stick near the diagonal does not flutter.
fn stick_key(x: f32, y: f32, dz: f32, held: Option<PadKey>) -> Option<PadKey> {
    let (ax, ay) = (x.abs(), y.abs());
    let horizontal = if x > 0.0 { PadKey::Right } else { PadKey::Left };
    let vertical = if y > 0.0 { PadKey::Down } else { PadKey::Up };
    let on_x = ax > dz;
    let on_y = ay > dz;
    match (on_x, on_y) {
        (false, false) => None,
        (true, false) => Some(horizontal),
        (false, true) => Some(vertical),
        (true, true) => {
            let held_x = matches!(held, Some(PadKey::Left | PadKey::Right));
            let held_y = matches!(held, Some(PadKey::Up | PadKey::Down));
            if held_x && ax + AXIS_SWITCH >= ay || !held_y && ax >= ay {
                Some(horizontal)
            } else {
                Some(vertical)
            }
        }
    }
}

fn dpad_key(buttons: &[f32], held: Option<PadKey>) -> Option<PadKey> {
    const KEYS: [(usize, PadKey); 4] = [
        (12, PadKey::Up),
        (13, PadKey::Down),
        (14, PadKey::Left),
        (15, PadKey::Right),
    ];
    let down = |index: usize| button(buttons, index) >= PRESSED;
    if let Some(kept) = held
        && KEYS.iter().any(|&(i, k)| k == kept && down(i))
    {
        return Some(kept);
    }
    KEYS.iter().find(|&&(i, _)| down(i)).map(|&(_, k)| k)
}

fn z_key(mapping: Mapping, axes: &[f32], buttons: &[f32]) -> Option<PadKey> {
    let dz = mapping.deadzone;
    match mapping.z {
        ZFrom::Triggers => {
            let up = button(buttons, 7) > dz;
            let down = button(buttons, 6) > dz;
            match (up, down) {
                (true, false) => Some(PadKey::ZPlus),
                (false, true) => Some(PadKey::ZMinus),
                _ => None,
            }
        }
        ZFrom::RightStick => {
            let y = axis(axes, 3);
            if y < -dz {
                Some(PadKey::ZPlus)
            } else if y > dz {
                Some(PadKey::ZMinus)
            } else {
                None
            }
        }
    }
}

/// Reads a snapshot with `mapping`; `held` is the pad key this device holds now.
pub(crate) fn read(
    mapping: Mapping,
    axes: &[f32],
    buttons: &[f32],
    held: Option<PadKey>,
) -> Reading {
    let xy = match mapping.xy {
        XyFrom::LeftStick => stick_key(axis(axes, 0), axis(axes, 1), mapping.deadzone, held),
        XyFrom::DPad => dpad_key(buttons, held),
    };
    let want = xy.or_else(|| z_key(mapping, axes, buttons));
    Reading {
        want,
        step: button(buttons, mapping.step.index()) >= PRESSED,
    }
}
