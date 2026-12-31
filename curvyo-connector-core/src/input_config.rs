//! The `[[inputs]]` of `connector.toml`: the input hook of a connector, at most one
//! (`specs/3q0n` S6-C1, ADR 2sak decision 2).

use serde::{Deserialize, Serialize};

use crate::addon::{MAX_HOOK_ARG, MAX_HOOK_ARGS, is_addon_id, is_hook_name};
use crate::config::ConfigError;
use crate::machine_id::MachineId;

/// The most input hooks one machine has.
pub const MAX_INPUTS: usize = 1;

/// One enabled input hook. The values are checked by [`check_inputs`], so a refusal names its
/// field (`inputs[0].hook`) instead of failing to decode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputConfig {
    /// `[a-z0-9-]{1,32}`: the hook's client is called `hook-<id>`.
    pub id: String,
    /// An installed hook's file name, `[a-z0-9-]{1,32}` (no `/`, no `.`).
    pub hook: String,
    /// At most 4 integers 0 to 1,000,000 (the jog hook reads the first step's index).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<u64>,
}

impl InputConfig {
    /// The name of the client the connector mints for this hook.
    #[must_use]
    pub fn client_name(&self) -> String {
        format!("hook-{}", self.id)
    }
}

/// The whole environment of an input hook (ADR 2sak decision 3), in a fixed order; the token is
/// not in it: it is the first line of the hook's stdin.
#[must_use]
pub fn input_environment(
    input: &InputConfig,
    connector: &str,
    pin: &str,
    machine: MachineId,
) -> Vec<(&'static str, String)> {
    let args: Vec<String> = input.args.iter().map(u64::to_string).collect();
    vec![
        ("PATH", crate::addon::HOOK_PATH.to_owned()),
        (
            "CURVYO_HOOK_PROTOCOL",
            crate::addon::HOOK_PROTOCOL.to_string(),
        ),
        ("CURVYO_HOOK_KIND", "input".to_owned()),
        ("CURVYO_INPUT", input.id.clone()),
        ("CURVYO_ARGS", args.join(" ")),
        ("CURVYO_CONNECTOR", connector.to_owned()),
        ("CURVYO_CONNECTOR_PIN", pin.to_owned()),
        ("CURVYO_MACHINE", machine.to_string()),
    ]
}

fn fault(index: usize, key: &str, reason: String) -> ConfigError {
    ConfigError {
        field: format!("inputs[{index}].{key}"),
        reason,
    }
}

/// Checks every `[[inputs]]` rule except "installed", which the connector checks in its folders.
///
/// # Errors
/// The first field that breaks a rule.
pub fn check_inputs(inputs: &[InputConfig]) -> Result<(), ConfigError> {
    if inputs.len() > MAX_INPUTS {
        return Err(ConfigError {
            field: format!("inputs[{MAX_INPUTS}]"),
            reason: format!("at most {MAX_INPUTS} input hook per machine"),
        });
    }
    for (index, input) in inputs.iter().enumerate() {
        if !is_addon_id(&input.id) {
            let reason = format!("{:?} is not 1 to 32 of a-z, 0-9, -", input.id);
            return Err(fault(index, "id", reason));
        }
        if !is_hook_name(&input.hook) {
            let reason = format!("{:?} is not a hook name", input.hook);
            return Err(fault(index, "hook", reason));
        }
        if input.args.len() > MAX_HOOK_ARGS {
            let reason = format!("at most {MAX_HOOK_ARGS} numbers");
            return Err(fault(index, "args", reason));
        }
        if let Some(arg) = input.args.iter().find(|a| **a > MAX_HOOK_ARG) {
            let reason = format!("{arg} is not from 0 to 1,000,000");
            return Err(fault(index, "args", reason));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(id: &str, hook: &str, args: Vec<u64>) -> InputConfig {
        InputConfig {
            id: id.into(),
            hook: hook.into(),
            args,
        }
    }

    #[test]
    fn s6_c01_the_environment_is_fixed_and_carries_no_token() {
        let env = input_environment(
            &input("dial", "jog-input", vec![2, 7]),
            "127.0.0.1:7421",
            "ab",
            MachineId::new(uuid::Uuid::from_u128(7)),
        );
        let names: Vec<&str> = env.iter().map(|(k, _)| *k).collect();
        assert_eq!(
            names,
            [
                "PATH",
                "CURVYO_HOOK_PROTOCOL",
                "CURVYO_HOOK_KIND",
                "CURVYO_INPUT",
                "CURVYO_ARGS",
                "CURVYO_CONNECTOR",
                "CURVYO_CONNECTOR_PIN",
                "CURVYO_MACHINE"
            ]
        );
        assert_eq!(env[2].1, "input");
        assert_eq!(env[4].1, "2 7");
        assert!(env.iter().all(|(k, _)| !k.contains("TOKEN")));
    }

    #[test]
    fn s6_c01_at_most_one_input_with_a_name_and_small_integers() {
        assert_eq!(check_inputs(&[input("dial", "jog-input", vec![2])]), Ok(()));
        let table = [
            (
                vec![input("a", "x", vec![]), input("b", "x", vec![])],
                "inputs[1]",
            ),
            (vec![input("Dial", "x", vec![])], "inputs[0].id"),
            (vec![input("d", "../x", vec![])], "inputs[0].hook"),
            (vec![input("d", "x", vec![1, 2, 3, 4, 5])], "inputs[0].args"),
            (vec![input("d", "x", vec![1_000_001])], "inputs[0].args"),
        ];
        for (inputs, field) in table {
            assert_eq!(
                check_inputs(&inputs).unwrap_err().field,
                field,
                "{inputs:?}"
            );
        }
        assert_eq!(input("dial", "x", vec![]).client_name(), "hook-dial");
    }
}
