//! The add-ons of a laser machine profile, their edits and their stored shapes
//! (`specs/qg91-machine-heads` adrs H13; criteria 34 to 37): one Air pump with its flow.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The most add-ons one machine holds: one Air pump (criterion 34).
pub const MAX_ADDONS: usize = 1;

/// The longest id of a connector add-on (ADR gy9m R1).
const MAX_HOOK_ID: usize = 32;

/// An air flow in whole percent, 0 to 100 (0 stops the pump).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FlowPercent(u8);

impl FlowPercent {
    /// Full flow, the default of a new Air pump.
    pub const FULL: Self = Self(100);
    /// No flow.
    pub const OFF: Self = Self(0);

    /// The flow of `percent`, `None` above 100.
    #[must_use]
    pub const fn new(percent: u64) -> Option<Self> {
        if percent <= 100 {
            #[allow(clippy::cast_possible_truncation)] // at most 100
            Some(Self(percent as u8))
        } else {
            None
        }
    }

    /// A typed or stored number: a whole number 0 to 100.
    #[must_use]
    pub fn from_number(value: f64) -> Option<Self> {
        if !value.is_finite() || value.fract() != 0.0 || !(0.0..=100.0).contains(&value) {
            return None;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // whole, 0 to 100
        Self::new(value as u64)
    }

    /// The percent.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// A grblHAL analog output number, 0 to 15 (criterion 35, Proposal).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct AnalogOutput(u8);

impl AnalogOutput {
    /// The highest output number.
    pub const MAX: u8 = 15;

    /// The output `n`, `None` above 15.
    #[must_use]
    pub const fn new(n: u64) -> Option<Self> {
        if n <= Self::MAX as u64 {
            #[allow(clippy::cast_possible_truncation)] // at most 15
            Some(Self(n as u8))
        } else {
            None
        }
    }

    /// A typed or stored number: a whole number 0 to 15.
    #[must_use]
    pub fn from_number(value: f64) -> Option<Self> {
        if !value.is_finite() || value.fract() != 0.0 || value < 0.0 {
            return None;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // whole, >= 0
        Self::new(value.min(1e6) as u64)
    }

    /// The number.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// The id of an add-on a connector announced, `[a-z0-9-]{1,32}` (ADR gy9m R1; the same check as
/// `curvyo-connector-core`'s `AddonId`, a test in `curvyo-editor-wasm` compares the two).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HookAddonId(String);

impl HookAddonId {
    /// `text` as an id, `None` unless it is 1 to 32 of `a-z`, `0-9` and `-`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let valid = (1..=MAX_HOOK_ID).contains(&text.len())
            && text
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        valid.then(|| Self(text.to_owned()))
    }

    /// The id.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// How an Air pump's flow is set (criterion 35).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Drive {
    /// `M67` on a grblHAL analog output.
    Controller,
    /// A connector hook, by marker lines in the job.
    Hook,
}

impl Drive {
    /// The stored spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Controller => "controller",
            Self::Hook => "hook",
        }
    }

    /// The drive a stored spelling names.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        [Self::Controller, Self::Hook]
            .into_iter()
            .find(|d| d.as_str() == text)
    }
}

/// The Air pump: both drives' values are kept, so switching the strip back restores the other.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AirPump {
    /// The flow of an operation without its own.
    pub default_flow: FlowPercent,
    /// Which drive sets the flow.
    pub drive: Drive,
    /// The analog output of the Controller drive.
    pub output: AnalogOutput,
    /// The connector add-on of the Hook drive; `None` until one is chosen.
    pub hook: Option<HookAddonId>,
}

impl AirPump {
    /// A new Air pump: Connector hook, 100 %, output 0, the hook `hook` (UX 14.1).
    #[must_use]
    pub const fn new(hook: Option<HookAddonId>) -> Self {
        Self {
            default_flow: FlowPercent::FULL,
            drive: Drive::Hook,
            output: AnalogOutput(0),
            hook,
        }
    }

    /// The Default flow field: a whole number 0 to 100.
    ///
    /// # Errors
    /// [`AddonError::Flow`]; nothing changes.
    pub fn set_default_flow(&mut self, typed: f64) -> Result<(), AddonError> {
        self.default_flow = FlowPercent::from_number(typed).ok_or(AddonError::Flow)?;
        Ok(())
    }

    /// The Output field: a whole number 0 to 15.
    ///
    /// # Errors
    /// [`AddonError::Output`]; nothing changes.
    pub fn set_output(&mut self, typed: f64) -> Result<(), AddonError> {
        self.output = AnalogOutput::from_number(typed).ok_or(AddonError::Output)?;
        Ok(())
    }
}

/// One add-on of a machine; one kind today.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Addon {
    /// The air pump.
    AirPump(AirPump),
}

/// Why an add-on edit was refused; the text is the field's chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AddonError {
    /// The flow is no whole number 0 to 100.
    #[error("Default flow is 0 to 100 %.")]
    Flow,
    /// The output is no whole number 0 to 15.
    #[error("Output is 0 to 15.")]
    Output,
    /// The machine has its Air pump already.
    #[error("A machine has one air pump.")]
    TooMany,
}

/// Adds an Air pump to `addons`.
///
/// # Errors
/// [`AddonError::TooMany`] when the machine has one.
pub fn add_air_pump(addons: &mut Vec<Addon>, hook: Option<HookAddonId>) -> Result<(), AddonError> {
    if addons.len() >= MAX_ADDONS {
        return Err(AddonError::TooMany);
    }
    addons.push(Addon::AirPump(AirPump::new(hook)));
    Ok(())
}

/// The Air pump of `addons`, `None` without one.
#[must_use]
pub fn air_pump(addons: &[Addon]) -> Option<&AirPump> {
    addons.iter().map(|Addon::AirPump(pump)| pump).next()
}

/// The Air pump of `addons` to edit.
pub fn air_pump_mut(addons: &mut [Addon]) -> Option<&mut AirPump> {
    addons.iter_mut().map(|Addon::AirPump(pump)| pump).next()
}

/// An add-on as a record and a page copy store it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AddonJson {
    kind: String,
    default_flow_pct: u64,
    drive: String,
    output: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hook_id: Option<String>,
}

const KIND_AIR_PUMP: &str = "air-pump";

/// The stored shape of `addons`.
pub(crate) fn write_addons(addons: &[Addon]) -> Vec<AddonJson> {
    addons
        .iter()
        .map(|Addon::AirPump(pump)| AddonJson {
            kind: KIND_AIR_PUMP.to_owned(),
            default_flow_pct: u64::from(pump.default_flow.get()),
            drive: pump.drive.as_str().to_owned(),
            output: u64::from(pump.output.get()),
            hook_id: pump.hook.as_ref().map(|id| id.as_str().to_owned()),
        })
        .collect()
}

fn addon_of(json: &AddonJson) -> Option<Addon> {
    let hook = match &json.hook_id {
        None => None,
        Some(id) => Some(HookAddonId::parse(id)?),
    };
    (json.kind == KIND_AIR_PUMP).then_some(())?;
    Some(Addon::AirPump(AirPump {
        default_flow: FlowPercent::new(json.default_flow_pct)?,
        drive: Drive::parse(&json.drive)?,
        output: AnalogOutput::new(json.output)?,
        hook,
    }))
}

/// The add-ons of a record: every one valid, at most [`MAX_ADDONS`]; `None` for any damage.
pub(crate) fn read_addons(stored: &[AddonJson]) -> Option<Vec<Addon>> {
    if stored.len() > MAX_ADDONS {
        return None;
    }
    stored.iter().map(addon_of).collect()
}

/// The add-ons of a page copy and how many entries were damaged: an entry that does not read
/// (an unknown kind or drive, a flow above 100, an output above 15) is skipped and counted.
pub(crate) fn read_addons_lenient(stored: &Value) -> (Vec<Addon>, usize) {
    let Some(list) = stored.as_array() else {
        return (Vec::new(), 1);
    };
    let mut addons = Vec::new();
    let mut damaged = 0;
    for entry in list {
        match serde_json::from_value::<AddonJson>(entry.clone())
            .ok()
            .and_then(|json| addon_of(&json))
        {
            Some(addon) if addons.len() < MAX_ADDONS => addons.push(addon),
            _ => damaged += 1,
        }
    }
    (addons, damaged)
}

/// The JSON list a page copy stores for `addons`.
pub(crate) fn addons_value(addons: &[Addon]) -> Value {
    // invariant: `AddonJson` holds only strings and numbers, which always serialise
    serde_json::to_value(write_addons(addons)).unwrap_or(Value::Null)
}

/// The stored operation flow `air_flow_pct`: a whole number 0 to 100.
pub(crate) fn read_flow(value: &Value) -> Option<FlowPercent> {
    value.as_f64().and_then(FlowPercent::from_number)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ranges_and_chips() {
        let mut pump = AirPump::new(None);
        assert_eq!(pump.set_default_flow(101.0), Err(AddonError::Flow));
        assert_eq!(pump.set_default_flow(40.5), Err(AddonError::Flow));
        assert_eq!(pump.default_flow, FlowPercent::FULL);
        pump.set_default_flow(0.0).unwrap();
        assert_eq!(pump.default_flow, FlowPercent::OFF);
        assert_eq!(pump.set_output(16.0), Err(AddonError::Output));
        pump.set_output(15.0).unwrap();
        assert_eq!(pump.output.get(), 15);
        assert_eq!(AddonError::Flow.to_string(), "Default flow is 0 to 100 %.");
        assert_eq!(AddonError::Output.to_string(), "Output is 0 to 15.");
    }

    #[test]
    fn hook_ids_are_lowercase_digits_and_dashes() {
        for good in ["air", "a", "pump-2", &"a".repeat(32)] {
            assert!(HookAddonId::parse(good).is_some(), "{good}");
        }
        for bad in ["", "Air", "a/b", "..", "a.b", "a b", &"a".repeat(33)] {
            assert!(HookAddonId::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn one_air_pump_per_machine() {
        let mut addons = Vec::new();
        add_air_pump(&mut addons, HookAddonId::parse("air")).unwrap();
        assert_eq!(add_air_pump(&mut addons, None), Err(AddonError::TooMany));
        assert_eq!(air_pump(&addons).unwrap().drive, Drive::Hook);
    }

    #[test]
    fn a_lenient_read_skips_and_counts_damage() {
        let stored = json!([
            {"kind": "air-pump", "default_flow_pct": 101, "drive": "hook", "output": 0},
            {"kind": "air-pump", "default_flow_pct": 60, "drive": "controller", "output": 3},
        ]);
        let (addons, damaged) = read_addons_lenient(&stored);
        assert_eq!(damaged, 1);
        assert_eq!(air_pump(&addons).unwrap().output.get(), 3);
        assert_eq!(read_addons_lenient(&json!("x")).1, 1);
        let bad_drive =
            json!([{"kind": "air-pump", "default_flow_pct": 1, "drive": "usb", "output": 0}]);
        assert_eq!(read_addons_lenient(&bad_drive), (Vec::new(), 1));
    }
}
