//! The embroidery machine profile body (`specs/0160-embroidery` criterion 2, `adrs.md` EM2): output
//! format, work areas, maximum stitch and speed.

use curvyo_document_core::DocumentSize;

use crate::stitch::TenthMm;
use curvyo_library_core::{MIN_SIDE_MM, NamedArea, areas_valid};

/// The longest profile name.
pub const MAX_NAME_CHARS: usize = 60;
/// The DST limit of one record, 12.1 mm (criterion 15).
pub const DST_MAX_STITCH: TenthMm = TenthMm::new(121);
/// The shortest maximum stitch a profile may name, 1 mm.
pub const MIN_MAX_STITCH: TenthMm = TenthMm::new(10);

/// What Export job file writes for a profile.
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
    /// Every format.
    pub const ALL: [Self; 7] = [
        Self::Dst,
        Self::Jef,
        Self::Exp,
        Self::Pes,
        Self::Vp3,
        Self::Xxx,
        Self::U01,
    ];

    /// The stored spelling.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Dst => "dst",
            Self::Jef => "jef",
            Self::Exp => "exp",
            Self::Pes => "pes",
            Self::Vp3 => "vp3",
            Self::Xxx => "xxx",
            Self::U01 => "u01",
        }
    }

    /// The format a stored spelling names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|format| format.key() == key)
    }

    /// The Output row's word ("DST").
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Dst => "DST",
            Self::Jef => "JEF",
            Self::Exp => "EXP",
            Self::Pes => "PES",
            Self::Vp3 => "VP3",
            Self::Xxx => "XXX",
            Self::U01 => "U01",
        }
    }

    /// The save dialog's file type (UX 7: "Tajima DST").
    #[must_use]
    pub const fn file_type(self) -> &'static str {
        match self {
            Self::Dst => "Tajima DST",
            Self::Jef => "Janome JEF",
            Self::Exp => "Melco EXP",
            Self::Pes => "Brother PES",
            Self::Vp3 => "Pfaff VP3",
            Self::Xxx => "Singer XXX",
            Self::U01 => "Barudan U01",
        }
    }

    /// The file extension, without the dot.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        self.key()
    }

    /// The machine maker the Output pick names after the format (UX 24.1: "Janome").
    #[must_use]
    pub const fn maker(self) -> &'static str {
        match self {
            Self::Dst => "Tajima",
            Self::Jef => "Janome",
            Self::Exp => "Melco",
            Self::Pes => "Brother",
            Self::Vp3 => "Pfaff",
            Self::Xxx => "Singer",
            Self::U01 => "Barudan",
        }
    }
}

/// A machine speed in whole stitches per minute, 100 to 1 500 (UX 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StitchesPerMin(u16);

impl StitchesPerMin {
    /// The lowest speed.
    pub const MIN: u16 = 100;
    /// The highest speed.
    pub const MAX: u16 = 1_500;

    /// `n` when it is within 100 to 1 500.
    #[must_use]
    pub fn new(n: u64) -> Option<Self> {
        u16::try_from(n)
            .ok()
            .filter(|n| (Self::MIN..=Self::MAX).contains(n))
            .map(Self)
    }

    /// The speed.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

/// The values of an embroidery profile and of its copy on a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbroideryValues {
    /// The profile's name.
    pub name: String,
    /// What Export job file writes.
    pub output_format: OutputFormat,
    /// The named work areas the machine offers (its hoops, say), the first the default (lead
    /// decision 2026-11-28); a page is one of them, centred on the DST origin.
    pub work_areas: Vec<NamedArea>,
    /// The longest stitch, at most the DST limit.
    pub max_stitch: TenthMm,
    /// The machine speed: the simulation's 1x and the time.
    pub speed: StitchesPerMin,
}

impl EmbroideryValues {
    /// Whether the values hold together: a name of 1 to 60 characters, 1 to 16 named work areas,
    /// a maximum stitch of 1 to 12.1 mm.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let chars = self.name.trim().chars().count();
        (1..=MAX_NAME_CHARS).contains(&chars)
            && areas_valid(&self.work_areas)
            && (MIN_MAX_STITCH..=DST_MAX_STITCH).contains(&self.max_stitch)
    }

    /// The work area at `index`, the first for an index past the list.
    #[must_use]
    pub fn work_area(&self, index: usize) -> Option<&NamedArea> {
        self.work_areas
            .get(index)
            .or_else(|| self.work_areas.first())
    }

    /// The page size of a page on the work area at `index` (the first past the list).
    #[must_use]
    pub fn page_size_of(&self, index: usize) -> DocumentSize {
        self.work_area(index).map_or_else(
            || DocumentSize::from_mm(MIN_SIDE_MM, MIN_SIDE_MM),
            |a| DocumentSize::from_mm(a.area.width_mm(), a.area.height_mm()),
        )
    }

    /// The page size of a new page: the first work area (ADR 0098 decision 1).
    #[must_use]
    pub fn page_size(&self) -> DocumentSize {
        self.page_size_of(0)
    }
}

/// An embroidery profile record: its id, when it was last changed and its values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbroideryProfile {
    /// The record id (a UUID, or a built-in's id).
    pub id: String,
    /// Milliseconds since the Unix epoch of the last change.
    pub modified: i64,
    /// The values.
    pub values: EmbroideryValues,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_speed_has_its_range() {
        assert!(StitchesPerMin::new(99).is_none());
        assert_eq!(StitchesPerMin::new(600).map(StitchesPerMin::get), Some(600));
        assert!(StitchesPerMin::new(1_501).is_none());
        assert_eq!(OutputFormat::parse("dst"), Some(OutputFormat::Dst));
        assert_eq!(OutputFormat::parse("pes"), Some(OutputFormat::Pes));
        assert_eq!(OutputFormat::Jef.extension(), "jef");
        assert_eq!(OutputFormat::parse("vp3"), Some(OutputFormat::Vp3));
        assert_eq!(OutputFormat::U01.file_type(), "Barudan U01");
        assert_eq!(OutputFormat::parse("hus"), None);
    }
}
