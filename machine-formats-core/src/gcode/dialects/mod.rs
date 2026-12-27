//! The twelve dialects' spellings: the one table of what each controller writes differently
//! (ADR g7d3's descriptor table, moved here with the writer; the product facts of a dialect stay in
//! `curvyo-cnc-core`). A dialect key names one writer: `mill-<dialect>`.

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

use super::rules::{ChangeStyle, DrillStyle, Rules};

/// The prefix of the CNC writer's dialect keys.
pub const KEY_PREFIX: &str = "mill-";

/// The twelve spindle-mode dialects the writer spells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dialect {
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

impl Dialect {
    /// Every dialect, in the Output pick's order.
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

    /// What the dialect writes differently: the one exhaustive match over the dialects.
    pub(crate) const fn rules(self) -> Rules {
        match self {
            Self::Grbl => grbl::RULES,
            Self::GrblM3 => grblm3::RULES,
            Self::GrblHal => grblhal::RULES,
            Self::GrblStm => grblstm::RULES,
            Self::Mach3 => mach3::RULES,
            Self::Mach4 => mach4::RULES,
            Self::LinuxCnc => linuxcnc::RULES,
            Self::Uccnc => uccnc::RULES,
            Self::Masso => masso::RULES,
            Self::Smoothie => smoothie::RULES,
            Self::Duet => duet::RULES,
            Self::Generic => generic::RULES,
        }
    }

    /// The key that names this dialect's writer: `mill-grbl`, `mill-linuxcnc`, ...
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Grbl => "mill-grbl",
            Self::GrblM3 => "mill-grblm3",
            Self::GrblHal => "mill-grblhal",
            Self::GrblStm => "mill-grblstm",
            Self::Mach3 => "mill-mach3",
            Self::Mach4 => "mill-mach4",
            Self::LinuxCnc => "mill-linuxcnc",
            Self::Uccnc => "mill-uccnc",
            Self::Masso => "mill-masso",
            Self::Smoothie => "mill-smoothie",
            Self::Duet => "mill-duet",
            Self::Generic => "mill-generic",
        }
    }

    /// The dialect a key names; `None` for a key this crate's writers do not know.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|dialect| dialect.key() == key)
    }

    /// Whether a Drill is written as a canned cycle (`G98` with `G81` or `G83`): the controller
    /// then travels between the holes at the initial height, and the job's own rapids between
    /// them are not written (`specs/3q0n` S15-C8).
    #[must_use]
    pub const fn writes_canned_drills(self) -> bool {
        matches!(self.rules().drill, DrillStyle::Canned)
    }

    /// Whether the tool change is a manual pause (the controller has no `M6` of its own).
    #[must_use]
    pub const fn manual_pause(self) -> bool {
        matches!(self.rules().change, ChangeStyle::ManualPause { .. })
    }

    /// Whether the dialect has `M4`, the spindle counter-clockwise.
    #[must_use]
    pub const fn has_reverse(self) -> bool {
        self.rules().words.reverse
    }

    /// Whether the controller reads `M62` to `M68` with pin numbers: grblHAL only (S2-C4).
    #[must_use]
    pub const fn pin_outputs(self) -> bool {
        self.rules().words.pin_outputs
    }

    /// Whether the dialect has `M7`, `M8` and `M9`.
    #[must_use]
    pub const fn has_coolant(self) -> bool {
        self.rules().words.coolant
    }

    /// Whether a tool-change description and the changer's written moves are taken: the GRBL
    /// family, GRBL and grblHAL with their twins (`specs/3q0n` S7-C21). Every other dialect
    /// ignores a description.
    #[must_use]
    pub const fn uses_change_setup(self) -> bool {
        matches!(
            self,
            Self::Grbl | Self::GrblM3 | Self::GrblHal | Self::GrblStm
        )
    }

    /// Whether the controller runs `T<n> M6` as its own changer (grblHAL's ATC, `specs/3q0n`
    /// slice 9, path 2). An assumption until the machine simulator shows it (issue #55).
    #[must_use]
    pub const fn has_controller_changer(self) -> bool {
        matches!(self, Self::GrblHal)
    }

    /// Whether the manual change offers the probe: the controller reads GRBL's probe words
    /// (criterion 19).
    #[must_use]
    pub const fn probe(self) -> bool {
        matches!(
            self.rules().change,
            ChangeStyle::ManualPause { probe: true, .. }
        )
    }
}

#[cfg(test)]
mod tests;
