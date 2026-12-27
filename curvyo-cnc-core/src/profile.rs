//! The CNC machine profile body (`specs/0161-cnc-output` criterion 2, `adrs.md` CN1): output
//! format, work area, Z travel, spindle, rates and accelerations per axis, safe height, the tool
//! change values and the connection.

use curvyo_document_core::{DocumentSize, Length};
use curvyo_library_core::Connection;

use crate::gcode::OutputFormat;
use crate::tool_change::ToolChange;
use crate::units::{AccelMmS2, FeedMmMin, Rpm};

/// The longest profile name.
pub const MAX_NAME_CHARS: usize = 60;
/// The smallest and largest side of a work area in mm.
pub const WORK_AREA_MM: (f64, f64) = (10.0, 5_000.0);
/// The smallest and largest Z travel in mm.
pub const Z_TRAVEL_MM: (f64, f64) = (1.0, 1_000.0);
/// The smallest safe height in mm.
pub const MIN_SAFE_HEIGHT_MM: f64 = 0.5;
/// GRBL's default junction deviation, `$11` (criterion 18).
pub const JUNCTION_DEVIATION_MM: f64 = 0.01;

/// The values of a CNC profile and of its copy on a page.
#[derive(Debug, Clone, PartialEq)]
pub struct CncValues {
    /// The profile's name.
    pub name: String,
    /// What Export job file writes.
    pub output_format: OutputFormat,
    /// The work area: the page size.
    pub work_area: DocumentSize,
    /// How far Z can travel.
    pub z_travel: Length,
    /// The lowest spindle speed (`$31`): 0 never limits (`specs/hhhm-cnc-materials` criterion 10).
    pub spindle_min: Rpm,
    /// The highest spindle speed (`$30`).
    pub spindle_max: Rpm,
    /// The maximum rate of X, Y and Z (`$110` to `$112`): G0 runs at it, feeds are clamped to it.
    pub max_rate: [FeedMmMin; 3],
    /// The acceleration of X, Y and Z (`$120` to `$122`).
    pub acceleration: [AccelMmS2; 3],
    /// Rapids run this far above the top of the material.
    pub safe_height: Length,
    /// The tool change and probe values (criteria 75, 76).
    pub change: ToolChange,
    /// How the profile reaches its machine (stored on the record only).
    pub connection: Connection,
    /// The header and footer lines of the job file (record format 16, ADR hg07).
    pub program: curvyo_library_core::ProgramLines,
    /// How a tool is changed on this machine (record format 18, `specs/3q0n` slice 7); `None`
    /// writes the job exactly as before the description existed.
    pub change_setup: Option<crate::change_setup::ChangeSetup>,
    /// The tool changer of this machine (record format 19, `specs/3q0n` slice 9); `None` writes
    /// as before it existed. A changer replaces the manual description when both are there.
    pub changer: Option<Box<crate::changer_setup::ChangerSetup>>,
}

impl CncValues {
    /// Whether the values hold together: a name of 1 to 60 characters, a spindle minimum at most
    /// its maximum, a work area of 10 to 5 000 mm a side, a Z travel of 1 to 1 000 mm, a safe height from 0.5 mm to the Z travel,
    /// change values within their ranges and a valid connection.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let chars = self.name.trim().chars().count();
        let side = |l: Length| (WORK_AREA_MM.0..=WORK_AREA_MM.1).contains(&l.as_mm());
        let z = self.z_travel.as_mm();
        (1..=MAX_NAME_CHARS).contains(&chars)
            && self.spindle_min <= self.spindle_max
            && side(self.work_area.width)
            && side(self.work_area.height)
            && (Z_TRAVEL_MM.0..=Z_TRAVEL_MM.1).contains(&z)
            && (MIN_SAFE_HEIGHT_MM..=z).contains(&self.safe_height.as_mm())
            && self.change.is_valid(self.safe_height, self.z_travel)
            && self.connection.is_valid()
    }
}

/// A CNC profile record: its id, when it was last changed, its values and its fixture sets.
#[derive(Debug, Clone, PartialEq)]
pub struct CncProfile {
    /// The record id (a UUID, or a built-in's id).
    pub id: String,
    /// Milliseconds since the Unix epoch of the last change.
    pub modified: i64,
    /// The values.
    pub values: CncValues,
    /// What the maker told the setup assistant (record format 15): on the record only, never
    /// copied to a page (ADR s0nm).
    pub shape: curvyo_library_core::MachineShape,
    /// The named points of the machine (record format 17): on the record only, never copied to a
    /// page (`specs/3q0n` slice 4c).
    pub points: curvyo_library_core::ReferencePoints,
    /// The travel the last Take from machine put into the profile (record format 20): on the
    /// record only, never copied to a page, and kept out of `CncValues` so a page does not
    /// differ from its profile by it (`specs/cac8` MS3).
    pub travel_taken: Option<DocumentSize>,
    /// The copy of the machine's tool table the connector last held (record format 21), kept
    /// as the JSON object it arrived as: on the record only, never copied to a page, and read
    /// by the editor, which knows the table's rules (`specs/cac8` MS22).
    pub tool_table: Option<serde_json::Value>,
    /// The named fixture sets, as a laser profile holds them (`specs/0161-cnc-output` criterion
    /// 22, ADR 0060); never on a built-in.
    pub fixture_sets: Vec<curvyo_document_core::FixtureSetRecord>,
}
