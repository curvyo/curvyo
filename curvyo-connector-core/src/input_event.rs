//! A Linux `input_event` record decoded, and what a jog dial, button box or D-pad means as jogs
//! (`specs/3q0n` S6-C1, S6-C3; ADR 2sak decision 7). Pure: the hook program reads the bytes.
//!
//! The record is `struct timeval` (two longs), `u16` type, `u16` code, `i32` value: 24 bytes
//! where `long` is 64 bits, 16 bytes on 32-bit userland (a Raspberry Pi running a 32-bit OS).
//! The byte order is the machine's own.

use crate::jog::{JogAxis, JogDirection, JogStep};

/// `EV_KEY`.
pub const EV_KEY: u16 = 0x01;
/// `EV_REL`.
pub const EV_REL: u16 = 0x02;
/// `EV_ABS`.
pub const EV_ABS: u16 = 0x03;
/// `REL_DIAL`: a jog dial's ticks.
pub const REL_DIAL: u16 = 0x07;
/// `REL_WHEEL`: a wheel's ticks (many dials report this).
pub const REL_WHEEL: u16 = 0x08;
/// `ABS_HAT0X`: the D-pad's left (-1) and right (1).
pub const ABS_HAT0X: u16 = 0x10;
/// `ABS_HAT0Y`: the D-pad's up (-1) and down (1).
pub const ABS_HAT0Y: u16 = 0x11;
/// `BTN_0` and `BTN_SOUTH`: the next axis.
pub const AXIS_BUTTONS: [u16; 2] = [0x100, 0x130];
/// `BTN_1` and `BTN_EAST`: the next step.
pub const STEP_BUTTONS: [u16; 2] = [0x101, 0x131];
/// The most steps one report of a fast dial turns into: the machine takes one more step while one
/// runs and drops the rest, so more would only be noise.
pub const MAX_TICKS: i32 = 4;
/// The steps the step button cycles through.
pub const STEPS: [JogStep; 5] = [
    JogStep::Hundredth,
    JogStep::Tenth,
    JogStep::One,
    JogStep::Ten,
    JogStep::Fifty,
];
/// The axes the axis button cycles through; Z needs a machine the hook cannot tell.
pub const AXES: [JogAxis; 2] = [JogAxis::X, JogAxis::Y];

/// How big the kernel's record is on the machine the hook runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// 64-bit userland: 24 bytes.
    Bits64,
    /// 32-bit userland (32-bit ARM): 16 bytes.
    Bits32,
}

impl Layout {
    /// The layout of the target this is built for.
    #[cfg(target_pointer_width = "64")]
    pub const NATIVE: Self = Self::Bits64;
    /// The layout of the target this is built for.
    #[cfg(not(target_pointer_width = "64"))]
    pub const NATIVE: Self = Self::Bits32;

    /// Bytes per record.
    #[must_use]
    pub const fn size(self) -> usize {
        match self {
            Self::Bits64 => 24,
            Self::Bits32 => 16,
        }
    }

    /// Where the `u16` type starts (after the timestamp).
    const fn body(self) -> usize {
        self.size() - 8
    }
}

/// One decoded event: type, code and value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputEvent {
    /// `EV_*`.
    pub kind: u16,
    /// The code (`REL_*`, `ABS_*`, `BTN_*`).
    pub code: u16,
    /// The value.
    pub value: i32,
}

/// Decodes one record; `None` when `bytes` is not exactly one record of `layout`.
#[must_use]
pub fn decode(layout: Layout, bytes: &[u8]) -> Option<InputEvent> {
    if bytes.len() != layout.size() {
        return None;
    }
    let at = layout.body();
    let word = |from: usize| Some([*bytes.get(from)?, *bytes.get(from + 1)?]);
    let value = [
        *bytes.get(at + 4)?,
        *bytes.get(at + 5)?,
        *bytes.get(at + 6)?,
        *bytes.get(at + 7)?,
    ];
    Some(InputEvent {
        kind: u16::from_ne_bytes(word(at)?),
        code: u16::from_ne_bytes(word(at + 2)?),
        value: i32::from_ne_bytes(value),
    })
}

/// Whether a device's `capabilities/rel` (the kernel's hexadecimal words, the highest first) names
/// a jog dial: `REL_DIAL` and no `REL_X`, which a mouse has.
#[must_use]
pub fn is_dial(rel_capabilities: &str) -> bool {
    let low = rel_capabilities
        .split_whitespace()
        .last()
        .and_then(|word| u64::from_str_radix(word, 16).ok())
        .unwrap_or(0);
    low & (1 << REL_DIAL) != 0 && low & 1 == 0
}

/// What an event asks the connector to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JogIntent {
    /// One step of `step` on `axis`.
    Step {
        /// The axis.
        axis: JogAxis,
        /// The direction.
        direction: JogDirection,
        /// The distance.
        step: JogStep,
    },
    /// A continuous jog that lives on keep-alives, until [`JogIntent::Release`].
    Hold {
        /// The axis.
        axis: JogAxis,
        /// The direction.
        direction: JogDirection,
        /// The step whose feed it runs at.
        step: JogStep,
    },
    /// The D-pad is back in the middle.
    Release,
}

/// The mapping state of one device: the selected axis and step, and the D-pad's held jog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialMap {
    axis: usize,
    step: usize,
    held: Option<JogAxis>,
}

impl DialMap {
    /// A map starting at X and the step with index `first_step` (clamped to the last).
    #[must_use]
    pub fn new(first_step: u64) -> Self {
        let step = usize::try_from(first_step).map_or(STEPS.len() - 1, |s| s.min(STEPS.len() - 1));
        Self {
            axis: 0,
            step,
            held: None,
        }
    }

    /// The selected dial axis.
    #[must_use]
    pub fn axis(&self) -> JogAxis {
        AXES[self.axis % AXES.len()]
    }

    /// The selected step.
    #[must_use]
    pub fn step(&self) -> JogStep {
        STEPS[self.step % STEPS.len()]
    }

    /// Whether a D-pad jog is held.
    #[must_use]
    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    /// What `event` asks for; most events (reports, key releases, sticks) ask for nothing.
    pub fn on_event(&mut self, event: InputEvent) -> Vec<JogIntent> {
        match (event.kind, event.code) {
            (EV_REL, REL_DIAL | REL_WHEEL) => self.ticks(event.value),
            (EV_KEY, code) if event.value == 1 && AXIS_BUTTONS.contains(&code) => {
                self.axis = (self.axis + 1) % AXES.len();
                Vec::new()
            }
            (EV_KEY, code) if event.value == 1 && STEP_BUTTONS.contains(&code) => {
                self.step = (self.step + 1) % STEPS.len();
                Vec::new()
            }
            (EV_ABS, ABS_HAT0X) => self.hat(JogAxis::X, event.value),
            // The D-pad's up reports -1, and up is towards larger Y.
            (EV_ABS, ABS_HAT0Y) => self.hat(JogAxis::Y, event.value.saturating_neg()),
            _ => Vec::new(),
        }
    }

    /// The D-pad's hold was not sent (the device was not armed): forget it, so the next press
    /// starts a hold again once armed.
    pub fn forget_hold(&mut self) {
        self.held = None;
    }

    fn ticks(&self, value: i32) -> Vec<JogIntent> {
        let direction = if value > 0 {
            JogDirection::Plus
        } else {
            JogDirection::Minus
        };
        let count = value.unsigned_abs().min(MAX_TICKS.unsigned_abs());
        (0..count)
            .map(|_| JogIntent::Step {
                axis: self.axis(),
                direction,
                step: self.step(),
            })
            .collect()
    }

    fn hat(&mut self, axis: JogAxis, value: i32) -> Vec<JogIntent> {
        if value == 0 {
            return if self.held == Some(axis) {
                self.held = None;
                vec![JogIntent::Release]
            } else {
                Vec::new()
            };
        }
        if self.held.is_some() {
            return Vec::new();
        }
        self.held = Some(axis);
        let direction = if value > 0 {
            JogDirection::Plus
        } else {
            JogDirection::Minus
        };
        vec![JogIntent::Hold {
            axis,
            direction,
            step: self.step(),
        }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(layout: Layout, kind: u16, code: u16, value: i32) -> Vec<u8> {
        let mut bytes = vec![0xAA; layout.body()];
        bytes.extend(kind.to_ne_bytes());
        bytes.extend(code.to_ne_bytes());
        bytes.extend(value.to_ne_bytes());
        bytes
    }

    fn nothing() -> Vec<JogIntent> {
        Vec::new()
    }

    fn ev(kind: u16, code: u16, value: i32) -> InputEvent {
        InputEvent { kind, code, value }
    }

    #[test]
    fn s6_c03_a_record_decodes_in_both_layouts_and_nothing_else_does() {
        for layout in [Layout::Bits64, Layout::Bits32] {
            for (kind, code, value) in [
                (EV_REL, REL_DIAL, -3),
                (EV_KEY, 0x130, 1),
                (EV_ABS, ABS_HAT0X, 1),
            ] {
                let bytes = record(layout, kind, code, value);
                assert_eq!(bytes.len(), layout.size());
                assert_eq!(
                    decode(layout, &bytes),
                    Some(ev(kind, code, value)),
                    "{layout:?}"
                );
            }
            let short = record(layout, EV_KEY, 1, 1);
            assert_eq!(decode(layout, &short[1..]), None);
            let mut long = short.clone();
            long.push(0);
            assert_eq!(decode(layout, &long), None);
        }
        // A 24-byte record is not a 32-bit record and the other way round.
        assert_eq!(
            decode(Layout::Bits32, &record(Layout::Bits64, EV_KEY, 1, 1)),
            None
        );
        assert_eq!(Layout::Bits64.size(), 24);
        assert_eq!(Layout::Bits32.size(), 16);
        // The record of the layout this build runs on is the size the kernel hands out.
        assert_eq!(
            Layout::NATIVE.size(),
            if cfg!(target_pointer_width = "64") {
                24
            } else {
                16
            }
        );
    }

    #[test]
    fn s6_c03_a_dial_has_rel_dial_and_no_rel_x() {
        // REL_DIAL is bit 7; a mouse has REL_X (bit 0), REL_Y and the wheel.
        for (text, dial) in [
            ("80", true),
            ("c0", true),
            ("143", false),
            ("0", false),
            ("", false),
            ("zz", false),
            ("1 80", true),
        ] {
            assert_eq!(is_dial(text), dial, "{text:?}");
        }
    }

    #[test]
    fn s6_c03_a_dial_tick_is_one_step_on_the_selected_axis_and_buttons_change_axis_and_step() {
        let mut map = DialMap::new(2);
        let step = |axis, direction, step| JogIntent::Step {
            axis,
            direction,
            step,
        };
        assert_eq!(
            map.on_event(ev(EV_REL, REL_DIAL, 1)),
            [step(JogAxis::X, JogDirection::Plus, JogStep::One)]
        );
        assert_eq!(
            map.on_event(ev(EV_REL, REL_WHEEL, -2)),
            [step(JogAxis::X, JogDirection::Minus, JogStep::One); 2]
        );
        assert_eq!(
            map.on_event(ev(EV_REL, REL_DIAL, 9)).len(),
            MAX_TICKS as usize
        );
        assert_eq!(map.on_event(ev(EV_REL, REL_DIAL, 0)), nothing());
        // A button press changes the step; its release and its key repeat do not.
        assert_eq!(map.on_event(ev(EV_KEY, 0x131, 1)), nothing());
        assert_eq!(map.on_event(ev(EV_KEY, 0x131, 0)), nothing());
        assert_eq!(map.on_event(ev(EV_KEY, 0x131, 2)), nothing());
        assert_eq!(map.step(), JogStep::Ten);
        assert_eq!(map.on_event(ev(EV_KEY, 0x100, 1)), nothing());
        assert_eq!(map.axis(), JogAxis::Y);
        assert_eq!(
            map.on_event(ev(EV_REL, REL_DIAL, 1)),
            [step(JogAxis::Y, JogDirection::Plus, JogStep::Ten)]
        );
        // The steps and axes wrap, and the first step's index is clamped.
        for _ in 0..STEPS.len() {
            map.on_event(ev(EV_KEY, 0x101, 1));
        }
        assert_eq!(map.step(), JogStep::Ten);
        assert_eq!(DialMap::new(99).step(), JogStep::Fifty);
        // An analog stick is not mapped.
        assert_eq!(map.on_event(ev(EV_ABS, 0x00, 20_000)), nothing());
    }

    #[test]
    fn s6_c03_the_d_pad_holds_a_jog_until_it_returns_to_the_middle() {
        let mut map = DialMap::new(1);
        let hold = |axis, direction| JogIntent::Hold {
            axis,
            direction,
            step: JogStep::Tenth,
        };
        assert_eq!(
            map.on_event(ev(EV_ABS, ABS_HAT0X, -1)),
            [hold(JogAxis::X, JogDirection::Minus)]
        );
        assert!(map.is_held());
        // A second direction while one is held changes nothing; the middle of the other axis too.
        assert_eq!(map.on_event(ev(EV_ABS, ABS_HAT0Y, -1)), nothing());
        assert_eq!(map.on_event(ev(EV_ABS, ABS_HAT0Y, 0)), nothing());
        assert_eq!(map.on_event(ev(EV_ABS, ABS_HAT0X, 0)), [JogIntent::Release]);
        assert!(!map.is_held());
        assert_eq!(map.on_event(ev(EV_ABS, ABS_HAT0X, 0)), nothing());
        // Up is towards larger Y.
        assert_eq!(
            map.on_event(ev(EV_ABS, ABS_HAT0Y, -1)),
            [hold(JogAxis::Y, JogDirection::Plus)]
        );
        assert_eq!(map.on_event(ev(EV_ABS, ABS_HAT0Y, 0)), [JogIntent::Release]);
    }

    #[test]
    fn s6_c03_no_value_of_a_device_event_panics_or_wraps_the_map() {
        let codes = [
            (EV_REL, REL_DIAL),
            (EV_REL, REL_WHEEL),
            (EV_REL, 0x00),
            (EV_KEY, 0x100),
            (EV_KEY, 0x101),
            (EV_KEY, 0x130),
            (EV_KEY, 0x131),
            (EV_ABS, ABS_HAT0X),
            (EV_ABS, ABS_HAT0Y),
            (EV_ABS, 0x00),
            (0, 0),
            (u16::MAX, u16::MAX),
        ];
        for (kind, code) in codes {
            for value in [i32::MIN, i32::MAX, -1, 0, 1] {
                let mut map = DialMap::new(0);
                let intents = map.on_event(ev(kind, code, value));
                assert!(
                    intents.len() <= MAX_TICKS as usize,
                    "{kind:#x} {code:#x} {value}"
                );
            }
        }
        // The extremes mean their sign: a hat at i32::MIN is "up" (towards larger Y), at i32::MAX "down".
        let hold = |axis, direction| JogIntent::Hold {
            axis,
            direction,
            step: JogStep::Hundredth,
        };
        assert_eq!(
            DialMap::new(0).on_event(ev(EV_ABS, ABS_HAT0Y, i32::MIN)),
            [hold(JogAxis::Y, JogDirection::Plus)]
        );
        assert_eq!(
            DialMap::new(0).on_event(ev(EV_ABS, ABS_HAT0Y, i32::MAX)),
            [hold(JogAxis::Y, JogDirection::Minus)]
        );
        assert_eq!(
            DialMap::new(0)
                .on_event(ev(EV_REL, REL_DIAL, i32::MIN))
                .len(),
            4
        );
        assert_eq!(
            DialMap::new(0)
                .on_event(ev(EV_REL, REL_DIAL, i32::MAX))
                .len(),
            4
        );
    }
}
