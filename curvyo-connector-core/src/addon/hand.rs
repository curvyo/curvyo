//! Whether the owner may switch one output by hand, a hook or a pin, and what the hub is then
//! asked to do (`specs/bkdk` S2-C12, S2b-C10, S2b-C11, Frage 4bxh): the rules of `SetOutput`, with no I/O.

use machine_formats_core::gcode::{
    MachineConfig, OutputEntry, OutputKind, OutputTarget, OutputWord, PinNo, Switch,
};

use super::{AddonEntry, PinValue};
use crate::message::{ErrorCode, JobMode, State};

/// What a permitted `SetOutput` asks of the hub.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandSwitch {
    /// Run the add-on's `set` with `value`.
    Hook {
        /// The add-on the output runs on.
        addon: String,
        /// 0 to 100 (0 or 100 for an on/off output).
        value: u8,
    },
    /// Write `line` to the controller (`SetPin`): the immediate word of the dialect.
    Pin {
        /// The logical output.
        output: u16,
        /// The word: `M64 P3`, `M65 P3` or `M68 E1 Q40`.
        line: String,
    },
}

/// Why a `SetOutput` is refused: the code and the words, which name the field (`output`, `value`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandRefusal {
    /// The error code (no code is added for outputs).
    pub code: ErrorCode,
    /// The sentence.
    pub message: String,
}

impl HandRefusal {
    fn new(code: ErrorCode, message: String) -> Self {
        Self { code, message }
    }
}

/// What the machine is doing when a `SetOutput` arrives (S2b-C10, S2b-C11).
#[derive(Debug, Clone, Copy)]
pub struct HandNow<'a> {
    /// The job machine's state.
    pub state: &'a State,
    /// An add-on call is in flight or being served, or the job waits on a failed add-on: the
    /// connector speaks to a hook one call at a time.
    pub call_busy: bool,
    /// The mode of the held job, when one is held; it picks the dialect key of a pin word.
    pub held_mode: Option<JobMode>,
}

/// Why the machine's state keeps a hand switch out, in words; `None` when it allows one: no
/// controller, nothing running (Idle, Receiving, Ready, Done) or a job that is held (Paused).
#[must_use]
pub const fn hand_busy_cause(state: &State) -> Option<&'static str> {
    Some(match state {
        State::NoController
        | State::Idle
        | State::Receiving
        | State::Ready
        | State::Paused
        | State::Done { .. } => return None,
        State::AwaitingLocalStart => "A job is waiting for the button",
        State::Homing => "Homing",
        State::Jogging => "Jogging",
        State::Framing => "Framing",
        State::Focusing => "Focus point",
        State::Pulsing => "Pulse",
        State::Running => "A job is running",
        State::Alarm => "Alarm",
    })
}

/// The dialect key a pin word is written for: the held job's mode, else the config's laser
/// section, else its spindle section; and whether that dialect lists pin words.
fn pin_dialect(config: &MachineConfig, held: Option<JobMode>) -> Option<(&'static str, bool)> {
    let spindle = config
        .spindle
        .as_ref()
        .map(|s| (s.dialect.key(), s.dialect.pin_outputs()));
    let laser = config
        .laser
        .as_ref()
        .map(|l| (l.dialect.key(), l.dialect.pin_outputs()));
    if held == Some(JobMode::Spindle) {
        spindle.or(laser)
    } else {
        laser.or(spindle)
    }
}

/// The pin branch of [`hand_switch`]: the word the dialect writes, or why none is written.
fn pin_switch(
    config: &MachineConfig,
    entry: &OutputEntry,
    number: PinNo,
    value: u8,
    now: &HandNow<'_>,
    busy: impl Fn() -> Result<(), HandRefusal>,
) -> Result<HandSwitch, HandRefusal> {
    let output = entry.output.get();
    let analog = entry.kind == OutputKind::Analog;
    let word = match (analog, value) {
        (true, _) => OutputWord::AnalogNow,
        (false, 0) => OutputWord::OffNow,
        (false, 100) => OutputWord::OnNow,
        (false, _) => {
            return Err(HandRefusal::new(
                ErrorCode::InvalidConfig,
                format!("value {value}: output {output} takes 0 or 100"),
            ));
        }
    };
    if matches!(now.state, State::NoController) {
        return Err(HandRefusal::new(
            ErrorCode::WrongState,
            "No controller is connected".to_owned(),
        ));
    }
    match pin_dialect(config, now.held_mode) {
        Some((_, true)) => {}
        Some((key, false)) => {
            return Err(HandRefusal::new(
                ErrorCode::NotForController,
                format!(
                    "output {output} is a pin and {key} writes no {}",
                    word.code()
                ),
            ));
        }
        None => {
            return Err(HandRefusal::new(
                ErrorCode::NotForController,
                format!(
                    "output {output} is a pin and the config names no mill or laser dialect that writes {}",
                    word.code()
                ),
            ));
        }
    }
    busy()?;
    let switch = Switch::Pin {
        word,
        pin: number,
        level: analog.then_some(value),
    };
    Ok(HandSwitch::Pin {
        output,
        // invariant: a pin switch writes exactly one line
        line: switch.lines().into_iter().next().unwrap_or_default(),
    })
}

/// Decides `SetOutput { output, value }` against the stored config, the announced add-ons and
/// what the machine is doing.
///
/// # Errors
/// `InvalidConfig` naming `output` or `value` for an output the config does not hold, an add-on
/// this connector does not have, or a value the output cannot take; `NotForController` for a pin
/// whose dialect writes no pin word; `WrongState` for a pin with no controller; `Busy` while the
/// state, or an add-on call, keeps the switch out.
pub fn hand_switch(
    config: Option<&MachineConfig>,
    addons: &[AddonEntry],
    output: u16,
    value: u8,
    now: &HandNow<'_>,
) -> Result<HandSwitch, HandRefusal> {
    let (config, entry) = config
        .and_then(|c| Some((c, c.outputs.iter().find(|e| e.output.get() == output)?)))
        .ok_or_else(|| {
            HandRefusal::new(
                ErrorCode::InvalidConfig,
                format!("output {output} is not mapped on this machine"),
            )
        })?;
    if value > 100 {
        return Err(HandRefusal::new(
            ErrorCode::InvalidConfig,
            format!("value {value} is outside 0 to 100"),
        ));
    }
    let busy = || {
        if let Some(cause) = hand_busy_cause(now.state) {
            return Err(HandRefusal::new(ErrorCode::Busy, cause.to_owned()));
        }
        if now.call_busy {
            return Err(HandRefusal::new(
                ErrorCode::Busy,
                "An add-on call is still running".to_owned(),
            ));
        }
        Ok(())
    };
    match &entry.target {
        OutputTarget::Hook { id, .. } => {
            let addon = addons.iter().find(|a| a.id == id.as_str()).ok_or_else(|| {
                HandRefusal::new(
                    ErrorCode::InvalidConfig,
                    format!(
                        "output {output}: add-on {} is not configured on this connector",
                        id.as_str()
                    ),
                )
            })?;
            let on_off = entry.kind == OutputKind::Digital || !addon.flow;
            if on_off && value != 0 && value != 100 {
                return Err(HandRefusal::new(
                    ErrorCode::InvalidConfig,
                    format!("value {value}: output {output} takes 0 or 100"),
                ));
            }
            busy()?;
            Ok(HandSwitch::Hook {
                addon: addon.id.clone(),
                value,
            })
        }
        OutputTarget::Pin { number } => pin_switch(config, entry, *number, value, now, busy),
    }
}

/// The level each add-on is left at when a job ends (S2-C10): every hook output of the config
/// whose `safe` is above 0, in the config's order (a hook drives one output at most). A 0 needs
/// nothing, `end` turns it off.
#[must_use]
pub fn hook_safe_values(config: Option<&MachineConfig>) -> Vec<(String, u8)> {
    let mut safe: Vec<(String, u8)> = Vec::new();
    for entry in config.map_or(&[][..], |c| c.outputs.as_slice()) {
        if let OutputTarget::Hook { id, safe: level } = &entry.target
            && level.get() > 0
        {
            safe.push((id.as_str().to_owned(), level.get()));
        }
    }
    safe
}

/// The pins the controller holds (its own pin number and percent), as the outputs of `config` that
/// name those pins, by output number (`Addons.pins`, S2b-C13). A pin no output names is left out.
#[must_use]
pub fn pin_values(config: Option<&MachineConfig>, known: &[(u32, u8)]) -> Vec<PinValue> {
    let mut pins: Vec<PinValue> = config
        .map_or(&[][..], |c| c.outputs.as_slice())
        .iter()
        .filter_map(|entry| {
            let OutputTarget::Pin { number } = entry.target else {
                return None;
            };
            let (_, value) = known.iter().find(|(n, _)| *n == u32::from(number.get()))?;
            Some(PinValue {
                output: entry.output.get(),
                value: *value,
            })
        })
        .collect();
    pins.sort_by_key(|p| p.output);
    pins
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod safe_tests {
    use super::*;

    #[test]
    fn only_hook_outputs_with_a_level_above_zero_have_a_safe_value() {
        let text = r#"{"format":2,"outputs":[
            {"output":1,"kind":"digital","target":{"pin":{"number":3}}},
            {"output":2,"kind":"digital","target":{"hook":{"id":"relay","safe":100}}},
            {"output":3,"kind":"analog","target":{"hook":{"id":"light"}}}]}"#;
        let config: MachineConfig = serde_json::from_str(text).unwrap();
        assert_eq!(hook_safe_values(Some(&config)), [("relay".to_owned(), 100)]);
        assert_eq!(hook_safe_values(None), []);
    }

    #[test]
    fn known_pins_are_named_by_the_outputs_that_hold_them() {
        let text = r#"{"format":2,"outputs":[
            {"output":2,"kind":"digital","target":{"pin":{"number":3}}},
            {"output":1,"kind":"analog","target":{"pin":{"number":1}}},
            {"output":4,"kind":"digital","target":{"hook":{"id":"relay","safe":100}}},
            {"output":5,"kind":"digital","target":{"pin":{"number":7}}}]}"#;
        let config: MachineConfig = serde_json::from_str(text).unwrap();
        let known = [(1, 40), (3, 100), (9, 100)];
        assert_eq!(
            pin_values(Some(&config), &known),
            [
                PinValue {
                    output: 1,
                    value: 40
                },
                PinValue {
                    output: 2,
                    value: 100
                }
            ]
        );
        assert_eq!(pin_values(None, &known), []);
    }
}
