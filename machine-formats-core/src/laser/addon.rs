//! The add-on lines of a job file (`specs/qg91-machine-heads` adrs H15; criteria 38 to 41): an
//! Air pump's flow at each operation boundary, as grblHAL `M67` or as connector markers.

use crate::program::AirDrive;

/// The value written for `flow` percent.
#[must_use]
pub const fn value(air: &AirDrive, flow: u8) -> u8 {
    match air {
        AirDrive::Marker {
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
pub fn set_lines(air: &AirDrive, flow: u8) -> Vec<String> {
    let value = value(air, flow);
    match air {
        AirDrive::Analog { output } => vec![format!("M67 E{output} Q{value}")],
        AirDrive::Marker { id, .. } => {
            vec!["G4 P0".to_owned(), marker_line(id, value)]
        }
    }
}

/// The lines after the last operation: the analog output to 0; a marker job writes none (the
/// connector's `end` event stops the pump, ADR gy9m decision 2).
#[must_use]
pub fn end_lines(air: &AirDrive) -> Vec<String> {
    match air {
        AirDrive::Analog { output } => vec![format!("M67 E{output} Q0")],
        AirDrive::Marker { .. } => Vec::new(),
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
        let value = value(air, flow);
        if self.last == Some(value) {
            return Vec::new();
        }
        self.last = Some(value);
        set_lines(air, flow)
    }

    /// Whether any flow line was written.
    pub(crate) const fn wrote(&self) -> bool {
        self.last.is_some()
    }
}

