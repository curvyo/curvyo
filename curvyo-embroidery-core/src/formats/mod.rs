//! The registry of embroidery file formats: the stored id, its list and the one table of each
//! format's product facts and its [`Format`] in `machine-formats-core` (ADR g7d3,
//! `docs/guides/adding-a-machine-type.md` recipe C).

use machine_formats_core::embroidery::Format;

/// What one embroidery file format is, in data: its stored key, its words, the first record
/// format that may name it and the formats crate's writer and reader.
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
    /// The writer and the reader.
    pub format: Format,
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

const fn row(
    key: &'static str,
    label: &'static str,
    file_type: &'static str,
    maker: &'static str,
    first_record_version: u64,
    format: Format,
) -> FileFormat {
    FileFormat {
        key,
        label,
        file_type,
        maker,
        first_record_version,
        format,
    }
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
    pub(crate) const fn facts(self) -> FileFormat {
        match self {
            Self::Dst => row("dst", "DST", "Tajima DST", "Tajima", 9, Format::Dst),
            Self::Jef => row("jef", "JEF", "Janome JEF", "Janome", 11, Format::Jef),
            Self::Exp => row("exp", "EXP", "Melco EXP", "Melco", 11, Format::Exp),
            Self::Pes => row("pes", "PES", "Brother PES", "Brother", 11, Format::Pes),
            Self::Vp3 => row("vp3", "VP3", "Pfaff VP3", "Pfaff", 12, Format::Vp3),
            Self::Xxx => row("xxx", "XXX", "Singer XXX", "Singer", 12, Format::Xxx),
            Self::U01 => row("u01", "U01", "Barudan U01", "Barudan", 12, Format::U01),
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

    /// The format of a file named `file_name` that can be imported, by its extension in any
    /// case; `None` for another.
    #[must_use]
    pub fn of_file_name(file_name: &str) -> Option<Self> {
        let (_, extension) = file_name.rsplit_once('.')?;
        Self::ALL
            .into_iter()
            .find(|f| f.extension().eq_ignore_ascii_case(extension))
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
        }
        assert_eq!(OutputFormat::parse("hus"), None);
    }

    #[test]
    fn the_extension_names_the_format_in_any_case() {
        assert_eq!(
            OutputFormat::of_file_name("poster.DST"),
            Some(OutputFormat::Dst)
        );
        assert_eq!(
            OutputFormat::of_file_name("a.b.u01"),
            Some(OutputFormat::U01)
        );
        assert_eq!(OutputFormat::of_file_name("poster.svg"), None);
        assert_eq!(OutputFormat::of_file_name("dst"), None);
    }
}
