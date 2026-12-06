//! The registry of G-code dialects: the stored id, its list and the one table of each dialect's
//! facts (ADR g7d3, `docs/guides/adding-a-machine-type.md` recipe A).

mod grbl;
mod grblhal;
mod linuxcnc;
mod mach3;
mod mach4;

use super::rules::Rules;

/// What one dialect is, in data: its stored key, its words, its file and its rules. Every
/// capability a caller needs is a field here, never a comparison with a dialect.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Dialect {
    /// The stored spelling.
    pub key: &'static str,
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
    /// What the dialect writes differently (criteria 85 to 87).
    pub rules: Rules,
}

/// What Export job file writes for a profile: a closed list of G-code dialects (criterion 84).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OutputFormat {
    /// GRBL 1.1 G-code (criterion 12).
    Grbl,
    /// grblHAL G-code (criterion 84).
    GrblHal,
    /// Mach3 G-code.
    Mach3,
    /// Mach4 G-code.
    Mach4,
    /// `LinuxCNC` G-code.
    LinuxCnc,
}

impl OutputFormat {
    /// Every format, in the Output pick's order.
    pub const ALL: [Self; 5] = [
        Self::Grbl,
        Self::GrblHal,
        Self::Mach3,
        Self::Mach4,
        Self::LinuxCnc,
    ];

    /// The dialect's facts: the one exhaustive match over the formats.
    pub(crate) const fn facts(self) -> &'static Dialect {
        match self {
            Self::Grbl => &grbl::FACTS,
            Self::GrblHal => &grblhal::FACTS,
            Self::Mach3 => &mach3::FACTS,
            Self::Mach4 => &mach4::FACTS,
            Self::LinuxCnc => &linuxcnc::FACTS,
        }
    }

    /// The stored spelling.
    #[must_use]
    pub const fn key(self) -> &'static str {
        self.facts().key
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
}

#[cfg(test)]
mod tests {
    use super::super::rules::ChangeStyle;
    use super::*;

    #[test]
    fn c84_c92_five_dialects_with_their_extensions_and_send_for_grbl_and_grblhal() {
        let keys: Vec<&str> = OutputFormat::ALL.iter().map(|f| f.key()).collect();
        assert_eq!(keys, ["grbl", "grblhal", "mach3", "mach4", "linuxcnc"]);
        let ext: Vec<&str> = OutputFormat::ALL.iter().map(|f| f.extension()).collect();
        assert_eq!(ext, ["nc", "nc", "tap", "tap", "ngc"]);
        let send: Vec<bool> = OutputFormat::ALL.iter().map(|f| f.can_send()).collect();
        assert_eq!(send, [true, true, false, false, false]);
        for f in OutputFormat::ALL {
            assert_eq!(OutputFormat::parse(f.key()), Some(f));
        }
        assert!(OutputFormat::parse("fanuc").is_none());
    }

    #[test]
    fn the_manual_change_flag_is_the_manual_pause_style_and_the_pick_detail_the_dotted_extension() {
        let manual: Vec<bool> = OutputFormat::ALL
            .iter()
            .map(|f| f.manual_change())
            .collect();
        assert_eq!(manual, [true, false, false, false, false]);
        for f in OutputFormat::ALL {
            assert_eq!(
                f.manual_change(),
                f.facts().rules.change == ChangeStyle::ManualPause,
                "{f:?}"
            );
            assert_eq!(f.pick_detail(), format!(".{}", f.extension()), "{f:?}");
        }
    }
}
