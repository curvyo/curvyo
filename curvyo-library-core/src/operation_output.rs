//! The output an operation names and its value, as the project file stores it and as the canonical
//! words that switch it (`specs/bkdk-canonical-machine-interface` S2b-C2, ADR 0hq1 decision 1).

use machine_formats_core::gcode::canonical::{Instruction, Level, OutputWord};
use machine_formats_core::gcode::{OutputEntry, OutputKind, OutputNo, OutputTarget};
use serde_json::{Map, Value, json};

/// The key an operation's `op_settings` holds it under.
pub const KEY: &str = "output";

/// The level an analog output without a stored value is switched to.
const FULL_PCT: LevelPct = LevelPct(100);

/// The level of an analog output in whole percent, 0 to 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelPct(u8);

impl LevelPct {
    /// The highest level.
    pub const MAX: u8 = 100;

    /// The level `percent`, `None` above 100.
    #[must_use]
    pub const fn new(percent: u8) -> Option<Self> {
        if percent <= Self::MAX {
            Some(Self(percent))
        } else {
            None
        }
    }

    /// The percent.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// One logical output an operation switches on for its moves and back to its safe value after them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperationOutput {
    /// The logical output (the connector's config says what it drives).
    pub output: OutputNo,
    /// The level of an analog output; `None` for a digital one.
    pub pct: Option<LevelPct>,
}

/// The output the operation names is not in the machine's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("output {} is not in the machine's list", .0.get())]
pub struct Missing(pub OutputNo);

impl OperationOutput {
    /// The output `output` (1 to 999) with the level `pct` (0 to 100) of an analog one; `None`
    /// when a number is out of range.
    #[must_use]
    pub fn new(output: u16, pct: Option<u8>) -> Option<Self> {
        let pct = match pct {
            None => None,
            Some(p) => Some(LevelPct::new(p)?),
        };
        Some(Self {
            output: OutputNo::new(u32::from(output))?,
            pct,
        })
    }

    /// Reads the stored `output` value; `None` when it is damaged (not a map, an unknown key, a
    /// number outside 1 to 999, a level outside 0 to 100).
    #[must_use]
    pub fn read(value: &Value) -> Option<Self> {
        let map = value.as_object()?;
        if map.keys().any(|k| k != "n" && k != "pct") {
            return None;
        }
        let output = u16::try_from(map.get("n")?.as_u64()?).ok()?;
        let pct = match map.get("pct") {
            None => None,
            Some(v) => Some(u8::try_from(v.as_u64()?).ok()?),
        };
        Self::new(output, pct)
    }

    /// The value to store; [`Self::read`] reads it back equal. `pct` is left out when `None`.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let mut map = Map::new();
        map.insert("n".to_owned(), json!(self.output.get()));
        if let Some(pct) = self.pct {
            map.insert("pct".to_owned(), json!(pct.get()));
        }
        Value::Object(map)
    }

    /// The canonical words that switch the output on for an operation and back to its safe value
    /// after it, looked up in the machine's `outputs` (the on word, then the off word).
    ///
    /// A hook is written with the words that act at once (`M64`, `M65`, `M68`), a pin with the
    /// words queued with the motion (`M62`, `M63`, `M67`). The off word of a hook is its `safe`
    /// level (a digital hook with `safe` above 0 is switched on again), of a pin 0. An analog
    /// output without a stored level is switched to 100 %.
    ///
    /// # Errors
    /// `Missing` when no entry of `outputs` has this number.
    pub fn words(&self, outputs: &[OutputEntry]) -> Result<[Instruction; 2], Missing> {
        let entry = outputs
            .iter()
            .find(|e| e.output == self.output)
            .ok_or(Missing(self.output))?;
        let level = |pct: u8| Some(Level(i64::from(pct) * 1000));
        let at = |word, level| Instruction::Output {
            word,
            index: self.output.get(),
            level,
        };
        let value = self.pct.unwrap_or(FULL_PCT);
        Ok(match (&entry.target, entry.kind) {
            (OutputTarget::Hook { safe, .. }, OutputKind::Digital) => [
                at(OutputWord::On, None),
                at(
                    if safe.get() > 0 {
                        OutputWord::On
                    } else {
                        OutputWord::Off
                    },
                    None,
                ),
            ],
            (OutputTarget::Hook { safe, .. }, OutputKind::Analog) => [
                at(OutputWord::Analog, level(value.get())),
                at(OutputWord::Analog, level(safe.get())),
            ],
            (OutputTarget::Pin { .. }, OutputKind::Digital) => [
                at(OutputWord::OnWithMotion, None),
                at(OutputWord::OffWithMotion, None),
            ],
            (OutputTarget::Pin { .. }, OutputKind::Analog) => [
                at(OutputWord::AnalogWithMotion, level(value.get())),
                at(OutputWord::AnalogWithMotion, level(0)),
            ],
        })
    }
}

#[cfg(test)]
#[path = "operation_output_tests.rs"]
mod tests;
