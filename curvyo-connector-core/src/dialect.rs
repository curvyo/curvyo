//! The command language of a job and of a controller: its spelling, its command end and the count
//! of its commands.

use serde::{Deserialize, Serialize};

/// The command language of a job and of a controller (`specs/0159` criterion 94, adrs PL29).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dialect {
    /// G-code, one command per line (GRBL).
    Gcode,
    /// HPGL, one command per line.
    Hpgl,
    /// GP-GL, each command ended by ETX (0x03).
    Gpgl,
}

impl Dialect {
    /// Every dialect.
    pub const ALL: [Self; 3] = [Self::Gcode, Self::Hpgl, Self::Gpgl];

    /// The protocol's spelling of the dialect, as serde writes it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Gcode => "gcode",
            Self::Hpgl => "hpgl",
            Self::Gpgl => "gpgl",
        }
    }

    /// The dialect a protocol spelling names; `None` for an unknown or empty one.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.word() == word)
    }

    /// What a job of another dialect is told about a connector whose controller speaks this one
    /// (`ux-notes.md` 25.3).
    #[must_use]
    pub const fn controller_cause(self) -> &'static str {
        match self {
            Self::Gcode => "This connector drives a GRBL machine",
            Self::Hpgl => "This connector drives an HPGL cutter",
            Self::Gpgl => "This connector drives a GPGL cutter",
        }
    }

    /// The byte that ends one command: LF, or ETX for GP-GL.
    #[must_use]
    pub const fn command_end(self) -> u8 {
        match self {
            Self::Gcode | Self::Hpgl => b'\n',
            Self::Gpgl => 0x03,
        }
    }

    /// The commands of `text`: each ended by [`Dialect::command_end`], and a last one without it.
    #[must_use]
    pub fn command_count(self, text: &str) -> u32 {
        let end = self.command_end();
        let ended = text.bytes().filter(|&b| b == end).count();
        let open = usize::from(!text.is_empty() && text.as_bytes().last() != Some(&end));
        u32::try_from(ended + open).unwrap_or(u32::MAX)
    }
}
