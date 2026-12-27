//! The canonical program of a laser job as the typed program the GRBL writer reads, in both
//! directions (ADR bw87, S1-C6, S1-C13, S1-C15 to S1-C17).

use crate::gcode::OutputNo;

mod from_laser;
mod to_laser;

pub use from_laser::from_laser_program;
pub use to_laser::to_laser_program;
pub(crate) use to_laser::to_laser_program_with;

/// The id of the air pump's flow marker, `(curvyo addon air <flow>)`: slice 1 sends the flow as
/// the add-on marker, whatever the machine's drive; a config with an air output reads it as that output's flow (slice 2).
pub const AIR_PUMP_ADDON: &str = "air";

/// How a laser job carries the air pump's flow at each block (S2-C8, ADR 57jb decision 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AirWord {
    /// The machine has no air pump: the flow is not written.
    None,
    /// `(curvyo addon air <flow>)`, the format-1 air choice and slice 1's text.
    Marker,
    /// An output word of the section's air output: `M68 E<n> Q<flow>` for a hook, `M67 E<n> Q<flow>`
    /// for a pin.
    Output {
        /// The logical output number.
        output: OutputNo,
        /// Whether the output is a connector hook (`M68`), else a controller pin (`M67`).
        on_hook: bool,
    },
}

impl AirWord {
    /// The marker for a machine with an air pump, else none.
    #[must_use]
    pub const fn marker_if(air_pump: bool) -> Self {
        if air_pump { Self::Marker } else { Self::None }
    }
}

/// What the canonical program does not say about a laser job: the controller's `S` range, the
/// maker's lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaserContext {
    /// The controller's `S` at full power.
    pub max_power: u16,
    /// The maker's header lines.
    pub header_lines: Vec<String>,
    /// The maker's footer lines.
    pub footer_lines: Vec<String>,
    /// Whether the machine has an air pump the flow output reaches.
    pub air_pump: bool,
}
