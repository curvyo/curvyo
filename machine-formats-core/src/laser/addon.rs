//! The add-on lines of a job file (`specs/qg91-machine-heads` adrs H15; criteria 38 to 41): an
//! Air pump's flow at each operation boundary, as grblHAL `M67` or as connector markers.

use crate::job_input::BlockInput;
use crate::machine_profile::ProfileValues;
use crate::machine_profile_addons::{AnalogOutput, Drive, FlowPercent, HookAddonId, air_pump};
use crate::operation_settings::SettingsRead;

/// How a job sets the Air pump's flow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AirOut {
    /// `M67 E<output> Q<flow>`, queued with motion (grblHAL).
    Analog {
        /// The analog output.
        output: AnalogOutput,
    },
    /// `G4 P0` and `(curvyo addon <id> <value>)` for the connector's hook.
    Marker {
        /// The connector add-on.
        id: HookAddonId,
        /// Whether the add-on takes percent steps; else any flow above 0 is 100 (criterion 41).
        flow_capable: bool,
    },
}

impl AirOut {
    /// The flow lines of an exported file of a machine of `values` (criteria 38, 39, 42): the
    /// Controller drive writes `M67` only on a dialect with analog outputs; the Hook drive writes
    /// markers whenever it names an add-on (the file does not know the connector).
    #[must_use]
    pub fn for_export(values: &ProfileValues) -> Option<Self> {
        let pump = air_pump(&values.addons)?;
        match pump.drive {
            Drive::Controller => values
                .output_format
                .has_analog_output()
                .then_some(Self::Analog {
                    output: pump.output,
                }),
            Drive::Hook => pump.hook.clone().map(|id| Self::Marker {
                id,
                flow_capable: true,
            }),
        }
    }

    /// The value written for `flow`.
    #[must_use]
    pub const fn value(&self, flow: FlowPercent) -> u8 {
        match self {
            Self::Marker {
                flow_capable: false,
                ..
            } => {
                if flow.get() > 0 {
                    100
                } else {
                    0
                }
            }
            _ => flow.get(),
        }
    }

    /// The lines that set `flow` before an operation, laser off.
    #[must_use]
    pub fn set_lines(&self, flow: FlowPercent) -> Vec<String> {
        let value = self.value(flow);
        match self {
            Self::Analog { output } => vec![format!("M67 E{} Q{value}", output.get())],
            Self::Marker { id, .. } => {
                vec!["G4 P0".to_owned(), marker_line(id, value)]
            }
        }
    }

    /// The lines after the last operation: the analog output to 0; a marker job writes none (the
    /// connector's `end` event stops the pump, ADR gy9m decision 2).
    #[must_use]
    pub fn end_lines(&self) -> Vec<String> {
        match self {
            Self::Analog { output } => vec![format!("M67 E{} Q0", output.get())],
            Self::Marker { .. } => Vec::new(),
        }
    }
}

/// The marker line of add-on `id` at `value`, in the grammar of `curvyo-connector-core`'s
/// `addon::marker` (ADR gy9m R5).
#[must_use]
pub fn marker_line(id: &HookAddonId, value: u8) -> String {
    format!("(curvyo addon {} {value})", id.as_str())
}

/// The flow of the operation block `block` on a machine of `values`: its own `air_flow_pct`, else
/// the Air pump's Default flow; `None` without an Air pump (fixture blocks take the default).
#[must_use]
pub fn block_flow(block: &BlockInput, values: &ProfileValues) -> Option<FlowPercent> {
    let pump = air_pump(&values.addons)?;
    let own = match &block.source {
        crate::job_input::BlockSource::Operation {
            settings: SettingsRead::Stored(stored),
            ..
        } => stored.air_flow_pct,
        _ => None,
    };
    Some(own.unwrap_or(pump.default_flow))
}

/// What the writer tracks of the flow lines: the last value written.
#[derive(Debug, Default)]
pub(crate) struct FlowState {
    last: Option<u8>,
}

impl FlowState {
    /// The lines before a block of `flow`: written when the value differs from the previous
    /// operation's, always for the first.
    pub(crate) fn before(&mut self, air: &AirOut, flow: FlowPercent) -> Vec<String> {
        let value = air.value(flow);
        if self.last == Some(value) {
            return Vec::new();
        }
        self.last = Some(value);
        air.set_lines(flow)
    }

    /// Whether any flow line was written.
    pub(crate) const fn wrote(&self) -> bool {
        self.last.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id() -> HookAddonId {
        HookAddonId::parse("air").unwrap()
    }

    #[test]
    fn an_on_off_hook_writes_0_or_100() {
        let air = AirOut::Marker {
            id: id(),
            flow_capable: false,
        };
        assert_eq!(air.value(FlowPercent::new(1).unwrap()), 100);
        assert_eq!(air.value(FlowPercent::OFF), 0);
        assert_eq!(
            air.set_lines(FlowPercent::new(40).unwrap()),
            ["G4 P0", "(curvyo addon air 100)"]
        );
    }

    #[test]
    fn the_state_writes_only_changes() {
        let air = AirOut::Analog {
            output: AnalogOutput::new(2).unwrap(),
        };
        let mut state = FlowState::default();
        let forty = FlowPercent::new(40).unwrap();
        assert_eq!(state.before(&air, forty), ["M67 E2 Q40"]);
        assert_eq!(state.before(&air, forty), Vec::<String>::new());
        assert_eq!(state.before(&air, FlowPercent::OFF), ["M67 E2 Q0"]);
        assert_eq!(air.end_lines(), ["M67 E2 Q0"]);
        let marker = AirOut::Marker {
            id: id(),
            flow_capable: true,
        };
        assert_eq!(marker.end_lines(), Vec::<String>::new());
    }
}
