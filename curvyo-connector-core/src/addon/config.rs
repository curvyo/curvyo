//! The `[[addons]]` entries of `connector.toml` and their checks (ADR gy9m R1; criterion 45).

use serde::{Deserialize, Serialize};

use crate::config::ConfigError;

/// The most add-ons one connector enables (two 5 s `end` calls fit the unit's 15 s stop).
pub const MAX_ADDONS: usize = 2;
/// The most integer arguments of one hook.
pub const MAX_HOOK_ARGS: usize = 4;
/// The largest integer argument.
pub const MAX_HOOK_ARG: u64 = 1_000_000;
/// The longest add-on id and hook name, in bytes.
const MAX_NAME: usize = 32;
/// The kind of a PWM or flow driven add-on.
const KIND_AIR_PUMP: &str = "air-pump";
/// The kind of an on/off add-on: a relay or a light (`specs/bkdk` S2-C13).
pub const KIND_SWITCH: &str = "switch";

/// One enabled add-on. The values are checked by [`check_addons`], so a refusal names its field
/// (`addons[1].hook`) instead of failing to decode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddonConfig {
    /// `[a-z0-9-]{1,32}`: the id the job's markers name.
    pub id: String,
    /// `air-pump` or `switch`.
    pub kind: String,
    /// Percent steps; `false`: only 0 and 100. A `switch` is always `false`.
    pub flow: bool,
    /// An installed hook's file name, `[a-z0-9-]{1,32}` (no `/`, no `.`).
    pub hook: String,
    /// At most 4 integers 0 to 1,000,000.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<u64>,
}

/// Whether `text` is 1 to 32 of `a-z`, `0-9` and `-`.
fn is_name(text: &str) -> bool {
    (1..=MAX_NAME).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Whether `text` is a valid add-on id (the same check as `curvyo-laser-core`'s `HookAddonId`).
#[must_use]
pub fn is_addon_id(text: &str) -> bool {
    is_name(text)
}

/// Whether `text` is a valid hook name: never a path.
#[must_use]
pub fn is_hook_name(text: &str) -> bool {
    is_name(text)
}

fn fault(index: usize, key: &str, reason: String) -> ConfigError {
    ConfigError {
        field: format!("addons[{index}].{key}"),
        reason,
    }
}

/// Whether any add-on is a `switch`: the file needs format 11.
#[must_use]
pub fn has_switch(addons: &[AddonConfig]) -> bool {
    addons.iter().any(|a| a.kind == KIND_SWITCH)
}

/// Checks every `[[addons]]` rule except "installed", which the connector checks in its folders.
///
/// # Errors
/// The first field that breaks a rule.
pub fn check_addons(addons: &[AddonConfig]) -> Result<(), ConfigError> {
    if addons.len() > MAX_ADDONS {
        return Err(ConfigError {
            field: format!("addons[{MAX_ADDONS}]"),
            reason: format!("at most {MAX_ADDONS} add-ons"),
        });
    }
    for (index, addon) in addons.iter().enumerate() {
        if !is_addon_id(&addon.id) {
            return Err(fault(
                index,
                "id",
                format!("{:?} is not 1 to 32 of a-z, 0-9, -", addon.id),
            ));
        }
        if addons[..index].iter().any(|other| other.id == addon.id) {
            return Err(fault(index, "id", format!("{} is used twice", addon.id)));
        }
        if addon.kind != KIND_AIR_PUMP && addon.kind != KIND_SWITCH {
            return Err(fault(
                index,
                "kind",
                format!("{:?} is not air-pump or switch", addon.kind),
            ));
        }
        if addon.kind == KIND_SWITCH && addon.flow {
            return Err(fault(
                index,
                "flow",
                "a switch takes no flow steps (set flow = false)".to_owned(),
            ));
        }
        if !is_hook_name(&addon.hook) {
            return Err(fault(
                index,
                "hook",
                format!("{:?} is not a hook name", addon.hook),
            ));
        }
        if addon.args.len() > MAX_HOOK_ARGS {
            return Err(fault(
                index,
                "args",
                format!("at most {MAX_HOOK_ARGS} numbers"),
            ));
        }
        if let Some(arg) = addon.args.iter().find(|a| **a > MAX_HOOK_ARG) {
            return Err(fault(
                index,
                "args",
                format!("{arg} is not from 0 to 1,000,000"),
            ));
        }
    }
    Ok(())
}
