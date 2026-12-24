//! The canonical program of a laser job as the typed program the GRBL writer reads, in both
//! directions (ADR bw87, S1-C6, S1-C13, S1-C15 to S1-C17).

mod from_laser;
mod to_laser;

pub use from_laser::from_laser_program;
pub use to_laser::to_laser_program;

/// The id of the air pump's flow marker, `(curvyo addon air <flow>)`: slice 1 sends the flow as
/// the add-on marker, whatever the machine's drive; the outputs map it in slice 2 (Proposal).
pub const AIR_PUMP_ADDON: &str = "air";

/// What the canonical program does not say about a laser job: the controller's `S` range, the
/// maker's lines and whether the job homes (the machine config's, ADR x7wr).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaserContext {
    /// The controller's `S` at full power.
    pub max_power: u16,
    /// Whether the job homes first.
    pub homes: bool,
    /// The maker's header lines.
    pub header_lines: Vec<String>,
    /// The maker's footer lines.
    pub footer_lines: Vec<String>,
    /// Whether the machine has an air pump the flow output reaches.
    pub air_pump: bool,
}
