//! The extra input of one translation, the job's setup: a machine config section plus a tool table (`specs/bkdk-canonical-machine-interface` S1b-C9, S1b-C10, ADR x7wr
//! decision 5).

use super::units::ToolNo;
use crate::gcode::{Coord, LaserSection, MachineConfig, SpindleSection};

/// One tool of the job's table (`SubmitJob.tools`): what the header and the change pause say of
/// it. A tool the table does not list is named `T<n>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolEntry {
    /// The T number.
    pub number: ToolNo,
    /// The name the change pause words ("Tool change: T2 Flat 3.175 mm").
    pub name: Option<String>,
    /// The description the header words ("T2: Flat 3.175 mm, 2 flutes").
    pub description: Option<String>,
}

/// The config and the tool table of one translation. [`Setup::default`] is a machine nobody set
/// up: the kind's defaults and tools named `T<n>`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Setup<'a> {
    /// The machine config the connector holds, when it holds one.
    pub config: Option<&'a MachineConfig>,
    /// The job's tool table.
    pub tools: &'a [ToolEntry],
    /// The lowest and the highest machine Z of the travel the controller reported, when it
    /// reported one: a raised change (E6) is checked against its top.
    pub z_travel: Option<[Coord; 2]>,
}

impl Setup<'_> {
    /// The mill's section, when the config has one.
    pub(super) fn spindle(&self) -> Option<&SpindleSection> {
        self.config.and_then(|c| c.spindle.as_ref())
    }

    /// The laser's section, when the config has one.
    pub(super) fn laser(&self) -> Option<&LaserSection> {
        self.config.and_then(|c| c.laser.as_ref())
    }

    /// The table's entry of tool `number`.
    pub(super) fn tool(&self, number: usize) -> Option<&ToolEntry> {
        let number = ToolNo(u16::try_from(number).ok()?);
        self.tools.iter().find(|t| t.number == number)
    }
}
