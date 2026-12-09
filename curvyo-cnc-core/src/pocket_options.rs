//! A Pocket's own options (`specs/0161-cnc-output` criterion 36, `adrs.md` CN49): their
//! defaults, their keys in `op_options` and the ranges a field edit checks.

use serde_json::{Map, Value};

use crate::units::StepOverPct;

/// A new Pocket's step-over, % of the tool diameter (criterion 36, Proposal).
pub const DEFAULT_STEP_OVER_PCT: f64 = 40.0;

/// The options only a Pocket has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PocketOptions {
    /// The step-over between rings.
    pub step_over: StepOverPct,
}

impl Default for PocketOptions {
    fn default() -> Self {
        Self {
            // invariant: the default lies within the range
            step_over: StepOverPct::new(DEFAULT_STEP_OVER_PCT).unwrap_or_else(|| unreachable!()),
        }
    }
}

impl PocketOptions {
    /// Whether `field` is a Pocket's own field.
    pub(crate) fn has(field: &str) -> bool {
        field == "step_over_pct"
    }

    /// Reads the options `options` holds over the defaults; how many were damaged (each reads
    /// as its default).
    pub(crate) fn read(&mut self, options: &Map<String, Value>) -> usize {
        let mut damaged = 0;
        if let Some(v) = options.get("step_over_pct") {
            match v.as_f64().and_then(StepOverPct::new) {
                Some(s) => self.step_over = s,
                None => damaged += 1,
            }
        }
        damaged
    }

    /// Writes every option into `map`.
    pub(crate) fn write(self, map: &mut Map<String, Value>) {
        map.insert("step_over_pct".into(), Value::from(self.step_over.get()));
    }

    /// The options with `field` set to `text` (already trimmed).
    ///
    /// # Errors
    /// The field message for a value out of its range; an empty message for another field.
    pub(crate) fn edit(self, field: &str, text: &str) -> Result<Self, String> {
        let mut out = self;
        let number = text.parse::<f64>().ok();
        match field {
            "step_over_pct" => {
                out.step_over = number
                    .and_then(StepOverPct::new)
                    .ok_or("Step-over is 10 to 90 %.")?;
            }
            _ => return Err(String::new()),
        }
        Ok(out)
    }
}
