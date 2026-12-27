//! The add-on lines of a job file (`specs/qg91-machine-heads` adrs H15; criteria 38 to 41): an
//! Air pump's flow at each operation boundary, as grblHAL `M67` or as connector markers.

/// How a job sets the Air pump's flow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AirDrive {
    /// `M67 E<output> Q<flow>`, queued with motion (grblHAL).
    Analog {
        /// The analog output.
        output: u8,
    },
    /// `G4 P0` and `(curvyo addon <id> <value>)` for the connector's hook.
    Marker {
        /// The connector add-on.
        id: String,
        /// Whether the add-on takes percent steps; else any flow above 0 is 100 (criterion 41).
        flow_capable: bool,
    },
}

impl AirDrive {
    /// The value written for `flow` (percent).
    #[must_use]
    pub const fn value(&self, flow: u8) -> u8 {
        match self {
            Self::Marker {
                flow_capable: false,
                ..
            } => {
                if flow > 0 {
                    100
                } else {
                    0
                }
            }
            _ => flow,
        }
    }

    /// The lines that set `flow` before an operation, laser off.
    #[must_use]
    pub fn set_lines(&self, flow: u8) -> Vec<String> {
        let value = self.value(flow);
        match self {
            Self::Analog { output } => vec![format!("M67 E{output} Q{value}")],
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
            Self::Analog { output } => vec![format!("M67 E{output} Q0")],
            Self::Marker { .. } => Vec::new(),
        }
    }
}

/// The marker line of add-on `id` at `value`, in the grammar of `curvyo-connector-core`'s
/// `addon::marker` (ADR gy9m R5).
#[must_use]
pub fn marker_line(id: &str, value: u8) -> String {
    format!("(curvyo addon {id} {value})")
}

/// What the writer tracks of the flow lines: the last value written.
#[derive(Debug, Default)]
pub(crate) struct FlowState {
    last: Option<u8>,
}

impl FlowState {
    /// The lines before a block of `flow`: written when the value differs from the previous
    /// operation's, always for the first.
    pub(crate) fn before(&mut self, air: &AirDrive, flow: u8) -> Vec<String> {
        let value = air.value(flow);
        if self.last == Some(value) {
            return Vec::new();
        }
        self.last = Some(value);
        air.set_lines(flow)
    }

    /// Records that the closing lines set the flow to `flow`, so a trailing change to it writes
    /// nothing twice.
    pub(crate) fn closed(&mut self, air: &AirDrive, flow: u8) {
        self.last = Some(air.value(flow));
    }

    /// Whether any flow line was written.
    pub(crate) const fn wrote(&self) -> bool {
        self.last.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_on_off_hook_writes_0_or_100() {
        let air = AirDrive::Marker {
            id: "air".to_owned(),
            flow_capable: false,
        };
        assert_eq!(air.value(1), 100);
        assert_eq!(air.value(0), 0);
        assert_eq!(air.set_lines(40), ["G4 P0", "(curvyo addon air 100)"]);
    }

    #[test]
    fn the_state_writes_only_changes() {
        let air = AirDrive::Analog { output: 2 };
        let mut state = FlowState::default();
        assert_eq!(state.before(&air, 40), ["M67 E2 Q40"]);
        assert_eq!(state.before(&air, 40), Vec::<String>::new());
        assert_eq!(state.before(&air, 0), ["M67 E2 Q0"]);
        assert_eq!(air.end_lines(), ["M67 E2 Q0"]);
        let marker = AirDrive::Marker {
            id: "air".to_owned(),
            flow_capable: true,
        };
        assert_eq!(marker.end_lines(), Vec::<String>::new());
    }
}
