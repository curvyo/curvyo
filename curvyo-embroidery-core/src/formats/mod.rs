//! The registry of embroidery file formats: the stored id, its list and the one table of each
//! format's facts, writer and reader (ADR g7d3, `docs/guides/adding-a-machine-type.md` recipe C).

pub(crate) mod dst;
pub(crate) mod exp;
pub(crate) mod jef;
pub(crate) mod pes;
pub(crate) mod u01;
pub(crate) mod vp3;
pub(crate) mod xxx;

use crate::formats::dst::write::DstError;
use crate::operation::ThreadColour;
use crate::read::EmbroideryRead;
use crate::stitch::Stitch;

/// What a writer receives: the label and stitch list of the job, the thread of each colour
/// block in sewing order and the name of each colour block (VP3 writes them).
#[derive(Debug, Clone, Copy)]
pub(crate) struct WriteInput<'a> {
    /// The page name.
    pub label: &'a str,
    /// The stitch list.
    pub stitches: &'a [Stitch],
    /// The thread of each colour block.
    pub threads: &'a [ThreadColour],
    /// The name of each colour block.
    pub names: &'a [String],
}

/// A writer: the file's bytes, or why the stitch list cannot be written.
pub(crate) type Writer = fn(&WriteInput) -> Result<Vec<u8>, DstError>;
/// A reader: a damaged file gives what was read before the damage.
pub(crate) type Reader = fn(&[u8]) -> EmbroideryRead;

/// What one embroidery file format is, in data: its stored key, its words, the first record
/// format that may name it and its writer and reader, each absent for a one-way format.
#[derive(Clone, Copy)]
pub(crate) struct FileFormat {
    /// The stored spelling, which is also the file extension without its dot.
    pub key: &'static str,
    /// The Output row's word ("DST").
    pub label: &'static str,
    /// The save dialog's file type (UX 7: "Tajima DST").
    pub file_type: &'static str,
    /// The machine maker the Output pick names after the format (UX 24.1: "Janome").
    pub maker: &'static str,
    /// The first record format that may name this format (`profile_file.rs`).
    pub first_record_version: u64,
    /// The writer.
    pub write: Option<Writer>,
    /// The reader: a file that is damaged gives what was read before the damage.
    pub read: Option<Reader>,
}

/// What Export job file writes for a profile, and what an import reads: a closed list of
/// embroidery file formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OutputFormat {
    /// Tajima DST (criterion 14).
    Dst,
    /// Janome JEF (criterion 120).
    Jef,
    /// Melco EXP (criterion 121).
    Exp,
    /// Brother PES version 1 with its PEC block (criterion 122).
    Pes,
    /// Pfaff VP3 (criterion 129).
    Vp3,
    /// Singer XXX (criterion 130).
    Xxx,
    /// Barudan U01 (criterion 130).
    U01,
}

impl OutputFormat {
    /// Every format, in the order of the Output pick and of the import picker's filter
    /// (criterion 134).
    pub const ALL: [Self; 7] = [
        Self::Dst,
        Self::Jef,
        Self::Exp,
        Self::Pes,
        Self::Vp3,
        Self::Xxx,
        Self::U01,
    ];

    /// The format's facts: the one exhaustive match over the formats.
    pub(crate) const fn facts(self) -> &'static FileFormat {
        match self {
            Self::Dst => &dst::FACTS,
            Self::Jef => &jef::FACTS,
            Self::Exp => &exp::FACTS,
            Self::Pes => &pes::FACTS,
            Self::Vp3 => &vp3::FACTS,
            Self::Xxx => &xxx::FACTS,
            Self::U01 => &u01::FACTS,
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

    /// The Output row's word ("DST").
    #[must_use]
    pub const fn label(self) -> &'static str {
        self.facts().label
    }

    /// The save dialog's file type (UX 7: "Tajima DST").
    #[must_use]
    pub const fn file_type(self) -> &'static str {
        self.facts().file_type
    }

    /// The file extension, without the dot.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        self.facts().key
    }

    /// The machine maker the Output pick names after the format (UX 24.1: "Janome").
    #[must_use]
    pub const fn maker(self) -> &'static str {
        self.facts().maker
    }

    /// Whether the format can be imported.
    #[must_use]
    pub const fn can_read(self) -> bool {
        self.facts().read.is_some()
    }

    /// The format of a file named `file_name` that can be imported, by its extension in any
    /// case; `None` for another.
    #[must_use]
    pub fn of_file_name(file_name: &str) -> Option<Self> {
        let (_, extension) = file_name.rsplit_once('.')?;
        Self::ALL
            .into_iter()
            .find(|f| f.can_read() && f.extension().eq_ignore_ascii_case(extension))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_holds_each_format_once_with_its_words() {
        let keys: Vec<&str> = OutputFormat::ALL.iter().map(|f| f.key()).collect();
        assert_eq!(keys, ["dst", "jef", "exp", "pes", "vp3", "xxx", "u01"]);
        for f in OutputFormat::ALL {
            assert_eq!(OutputFormat::parse(f.key()), Some(f));
            assert!(f.facts().write.is_some() && f.can_read(), "{f:?}");
        }
        assert_eq!(OutputFormat::parse("hus"), None);
    }
}
