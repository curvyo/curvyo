//! The registry of G-code dialects: the stored id, its list and the one table of each dialect's
//! facts (ADR g7d3, `docs/guides/adding-a-machine-type.md` recipe A).

mod duet;
mod generic;
mod grbl;
mod grblhal;
mod grblm3;
mod grblstm;
mod linuxcnc;
mod mach3;
mod mach4;
mod masso;
mod smoothie;
mod uccnc;

use machine_formats_core::gcode::Dialect as Key;

/// What one dialect is, in data: its stored key, its words, its file and its rules. Every
/// capability a caller needs is a field here, never a comparison with a dialect.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Dialect {
    /// The stored spelling.
    pub key: &'static str,
    /// The controller key the machine database writes for this dialect (`specs/cac8` MS14); `None`
    /// until someone decides the dialect may be picked from the database.
    pub database_key: Option<&'static str>,
    /// The Output row's word.
    pub label: &'static str,
    /// The save dialog's file type (UX 8, 22.3).
    pub file_type: &'static str,
    /// The file extension, without the dot (criteria 12, 84).
    pub extension: &'static str,
    /// The extension with its dot, the Output pick's detail (`PickRowView.detail` is `&'static
    /// str`); a table test checks it equals `.` plus `extension`.
    pub pick_detail: &'static str,
    /// Whether Send to machine is offered: the controllers that speak GRBL's serial protocol
    /// (criterion 92).
    pub can_send: bool,
    /// Whether the controller has no `M6` of its own, so Curvyo writes the tool change as a
    /// pause and offers the stick-out line and the probe (criteria 75, 76, `ux-notes.md` 22.3).
    pub manual_change: bool,
    /// Whether the controller itself runs the job's tool changes and the connector reads its wait
    /// (`LinuxCNC`'s `M6`, `specs/bkdk` S1-C31): the Machines tab says "Controller does this".
    pub controller_changes: bool,
    /// The proof of a real test: `None` is "Untested on hardware" (criteria 30, 31); `Some` names
    /// the controller, machine, date and PR of the test.
    pub hardware: Option<&'static str>,
    /// The spelling of the dialect's writer (`mill-<dialect>`), which lives in `machine-formats-core`.
    pub spelling: Key,
}

/// What Export job file writes for a profile: a closed list of G-code dialects (criterion 84).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OutputFormat {
    /// GRBL 1.1 G-code (criterion 12).
    Grbl,
    /// GRBL with the spindle always `M3` (Frage 58ma A).
    GrblM3,
    /// grblHAL G-code (criterion 84).
    GrblHal,
    /// GRBL on STM32 boards.
    GrblStm,
    /// Mach3 G-code.
    Mach3,
    /// Mach4 G-code.
    Mach4,
    /// `LinuxCNC` G-code.
    LinuxCnc,
    /// UCCNC G-code.
    Uccnc,
    /// Masso G-code.
    Masso,
    /// Smoothie G-code.
    Smoothie,
    /// Duet / `RepRapFirmware` in CNC mode.
    Duet,
    /// Plain G-code any controller reads.
    Generic,
}

impl OutputFormat {
    /// Every format, in the Output pick's order.
    pub const ALL: [Self; 12] = [
        Self::Grbl,
        Self::GrblM3,
        Self::GrblHal,
        Self::GrblStm,
        Self::Mach3,
        Self::Mach4,
        Self::LinuxCnc,
        Self::Uccnc,
        Self::Masso,
        Self::Smoothie,
        Self::Duet,
        Self::Generic,
    ];

    /// The dialect's facts: the one exhaustive match over the formats.
    pub(crate) const fn facts(self) -> &'static Dialect {
        match self {
            Self::Grbl => &grbl::FACTS,
            Self::GrblM3 => &grblm3::FACTS,
            Self::GrblHal => &grblhal::FACTS,
            Self::GrblStm => &grblstm::FACTS,
            Self::Mach3 => &mach3::FACTS,
            Self::Mach4 => &mach4::FACTS,
            Self::LinuxCnc => &linuxcnc::FACTS,
            Self::Uccnc => &uccnc::FACTS,
            Self::Masso => &masso::FACTS,
            Self::Smoothie => &smoothie::FACTS,
            Self::Duet => &duet::FACTS,
            Self::Generic => &generic::FACTS,
        }
    }

    /// The spelling of the dialect's writer in `machine-formats-core`: the key `mill-<dialect>`.
    #[must_use]
    pub const fn dialect(self) -> Key {
        self.facts().spelling
    }

    /// The stored spelling.
    #[must_use]
    pub const fn key(self) -> &'static str {
        self.facts().key
    }

    /// The format the machine database's controller key names, `None` for any other key.
    #[must_use]
    pub fn from_database_key(controller: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|format| format.facts().database_key == Some(controller))
    }

    /// The format a stored spelling names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|format| format.key() == key)
    }

    /// The Output row's word.
    #[must_use]
    pub const fn label(self) -> &'static str {
        self.facts().label
    }

    /// The save dialog's file type (UX 8, 22.3).
    #[must_use]
    pub const fn file_type(self) -> &'static str {
        self.facts().file_type
    }

    /// The file extension, without the dot (criteria 12, 84).
    #[must_use]
    pub const fn extension(self) -> &'static str {
        self.facts().extension
    }

    /// The extension with its dot, as the Output pick shows it.
    #[must_use]
    pub const fn pick_detail(self) -> &'static str {
        self.facts().pick_detail
    }

    /// Whether Send to machine is offered: the controllers that speak GRBL's serial protocol
    /// (criterion 92).
    #[must_use]
    pub const fn can_send(self) -> bool {
        self.facts().can_send
    }

    /// Whether the tool change is a manual pause, which brings the stick-out line and the probe
    /// (criteria 75, 76, `ux-notes.md` 22.3).
    #[must_use]
    pub const fn manual_change(self) -> bool {
        self.facts().manual_change
    }

    /// Whether the controller runs the tool changes itself and the connector reads its wait.
    #[must_use]
    pub const fn controller_changes(self) -> bool {
        self.facts().controller_changes
    }

    /// Whether a Drill is written as a canned cycle (`G98` with `G81` or `G83`): the controller
    /// then travels between the holes at the initial height, and the job's own rapids between
    /// them are not written (`specs/3q0n` S15-C8).
    #[must_use]
    pub fn writes_canned_drills(self) -> bool {
        self.dialect().writes_canned_drills()
    }

    /// Whether a tool-change description is written: the GRBL family, GRBL and grblHAL with
    /// their twins (`specs/3q0n` S7-C21). Every other dialect ignores it.
    #[must_use]
    pub const fn uses_change_setup(self) -> bool {
        matches!(
            self,
            Self::Grbl | Self::GrblM3 | Self::GrblHal | Self::GrblStm
        )
    }

    /// Whether the controller runs `T<n> M6` as its own changer (grblHAL's ATC, `specs/3q0n` slice
    /// 9, path 2). An assumption until the machine simulator shows it (issue #55).
    #[must_use]
    pub const fn has_controller_changer(self) -> bool {
        matches!(self, Self::GrblHal)
    }

    /// Whether the manual change offers the probe: the controller reads GRBL's probe words
    /// (criterion 19). The stick-out line and the probe fields follow it.
    #[must_use]
    pub const fn probe(self) -> bool {
        self.dialect().probe()
    }

    /// Whether a real test of the controller is on record (criterion 31); false shows "Untested
    /// on hardware".
    #[must_use]
    pub const fn hardware_tested(self) -> bool {
        self.facts().hardware.is_some()
    }
}

#[cfg(test)]
mod tests;
