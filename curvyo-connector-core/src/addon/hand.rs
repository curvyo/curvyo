//! Whether the owner may switch one hook output by hand and what the add-on is then told
//! (`specs/bkdk` S2-C12, Frage 4bxh): the rules of `SetOutput`, with no I/O.

use machine_formats_core::gcode::{MachineConfig, OutputKind, OutputTarget};

use super::AddonEntry;
use crate::message::{ErrorCode, State};

/// What a permitted `SetOutput` asks of the hub: the add-on to call `set` on and its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandSwitch {
    /// The add-on the output runs on.
    pub addon: String,
    /// 0 to 100 (0 or 100 for an on/off output).
    pub value: u8,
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

/// Whether the machine's state keeps a hand switch out: a job runs, is paused (held) or the
/// controller is busy with a move of its own (the connector has one thing to say to the hook at
/// a time). A job that is only waiting for `Start` does not.
#[must_use]
pub const fn job_blocks_hand_switch(state: &State) -> bool {
    !matches!(
        state,
        State::NoController | State::Idle | State::Receiving | State::Ready | State::Done { .. }
    )
}

/// Decides `SetOutput { output, value }` against the stored config and the announced add-ons.
///
/// # Errors
/// `NotForController` for a pin, `InvalidConfig` naming `output` or `value` for an output the
/// config does not hold, an add-on this connector does not have, or a value the output cannot
/// take, and `Busy` while `busy`.
pub fn hand_switch(
    config: Option<&MachineConfig>,
    addons: &[AddonEntry],
    output: u16,
    value: u8,
    busy: bool,
) -> Result<HandSwitch, HandRefusal> {
    let entry = config
        .and_then(|c| c.outputs.iter().find(|e| e.output.get() == output))
        .ok_or_else(|| {
            HandRefusal::new(
                ErrorCode::InvalidConfig,
                format!("output {output} is not mapped on this machine"),
            )
        })?;
    let OutputTarget::Hook { id, .. } = &entry.target else {
        return Err(HandRefusal::new(
            ErrorCode::NotForController,
            format!("output {output} is a pin: the controller switches it, not the connector"),
        ));
    };
    if value > 100 {
        return Err(HandRefusal::new(
            ErrorCode::InvalidConfig,
            format!("value {value} is outside 0 to 100"),
        ));
    }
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
    if busy {
        return Err(HandRefusal::new(
            ErrorCode::Busy,
            "A job is running or held: switch the output when it has ended".to_owned(),
        ));
    }
    Ok(HandSwitch {
        addon: addon.id.clone(),
        value,
    })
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
}
