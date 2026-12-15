//! The names, groups, units and ranges of `LinuxCNC`'s INI keys (ADR rgmg decision 4): const
//! data, no I/O. Units are the file's own (units per second, not per minute). Only these keys
//! are written; every other key of the file is a read-only row in the group Other.
//! Which of `[AXIS_x]` and `[JOINT_n]` `LinuxCNC` enforces is **unverified** (ADR rgmg, Risks):
//! both are listed under their own section name.

use crate::settings_catalogue::{Editor, Group, Unit, grouped};
use crate::settings_source::KeyKind;
use crate::settings_table::{SettingKey, WriteValue};

/// One named INI key, valid in every section whose name starts with `section`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IniCatalogueEntry {
    /// The section name or its prefix (`AXIS` for `AXIS_X`).
    pub section: &'static str,
    /// The key's name.
    pub name: &'static str,
    /// The name in words.
    pub words: &'static str,
    /// The group.
    pub group: Group,
    /// The unit as the file holds it.
    pub unit: Unit,
    /// The editor's range.
    pub editor: Editor,
    /// Zero is no value of this key.
    pub above_zero: bool,
}

const RANGE: Editor = Editor::Number {
    min: -1_000_000.0,
    max: 1_000_000.0,
};
const POSITIVE: Editor = Editor::Number {
    min: 0.0,
    max: 1_000_000.0,
};

const fn entry(
    section: &'static str,
    name: &'static str,
    words: &'static str,
    group: Group,
    unit: Unit,
    editor: Editor,
    above_zero: bool,
) -> IniCatalogueEntry {
    IniCatalogueEntry {
        section,
        name,
        words,
        group,
        unit,
        editor,
        above_zero,
    }
}

/// The mapped keys, in the order a section draws them.
pub const INI_CATALOGUE: &[IniCatalogueEntry] = &[
    entry(
        "TRAJ",
        "DEFAULT_LINEAR_VELOCITY",
        "Default speed",
        Group::Motion,
        Unit::MmPerS,
        POSITIVE,
        true,
    ),
    entry(
        "TRAJ",
        "MAX_LINEAR_VELOCITY",
        "Top speed",
        Group::Motion,
        Unit::MmPerS,
        POSITIVE,
        true,
    ),
    entry(
        "TRAJ",
        "DEFAULT_LINEAR_ACCELERATION",
        "Default acceleration",
        Group::Motion,
        Unit::MmPerS2,
        POSITIVE,
        true,
    ),
    entry(
        "TRAJ",
        "MAX_LINEAR_ACCELERATION",
        "Top acceleration",
        Group::Motion,
        Unit::MmPerS2,
        POSITIVE,
        true,
    ),
    entry(
        "AXIS",
        "MAX_VELOCITY",
        "Max speed",
        Group::Motion,
        Unit::MmPerS,
        POSITIVE,
        true,
    ),
    entry(
        "AXIS",
        "MAX_ACCELERATION",
        "Max acceleration",
        Group::Motion,
        Unit::MmPerS2,
        POSITIVE,
        true,
    ),
    entry(
        "AXIS",
        "MIN_LIMIT",
        "Lower limit",
        Group::Travel,
        Unit::Mm,
        RANGE,
        false,
    ),
    entry(
        "AXIS",
        "MAX_LIMIT",
        "Upper limit",
        Group::Travel,
        Unit::Mm,
        RANGE,
        false,
    ),
    entry(
        "JOINT",
        "MAX_VELOCITY",
        "Max speed",
        Group::Motion,
        Unit::MmPerS,
        POSITIVE,
        true,
    ),
    entry(
        "JOINT",
        "MAX_ACCELERATION",
        "Max acceleration",
        Group::Motion,
        Unit::MmPerS2,
        POSITIVE,
        true,
    ),
    entry(
        "JOINT",
        "MIN_LIMIT",
        "Lower limit",
        Group::Travel,
        Unit::Mm,
        RANGE,
        false,
    ),
    entry(
        "JOINT",
        "MAX_LIMIT",
        "Upper limit",
        Group::Travel,
        Unit::Mm,
        RANGE,
        false,
    ),
    entry(
        "JOINT",
        "HOME",
        "Home position",
        Group::LimitsAndHoming,
        Unit::Mm,
        RANGE,
        false,
    ),
    entry(
        "JOINT",
        "HOME_OFFSET",
        "Home offset",
        Group::LimitsAndHoming,
        Unit::Mm,
        RANGE,
        false,
    ),
    entry(
        "JOINT",
        "HOME_SEARCH_VEL",
        "Home search speed",
        Group::LimitsAndHoming,
        Unit::MmPerS,
        RANGE,
        false,
    ),
    entry(
        "JOINT",
        "HOME_LATCH_VEL",
        "Home latch speed",
        Group::LimitsAndHoming,
        Unit::MmPerS,
        RANGE,
        false,
    ),
    entry(
        "JOINT",
        "SCALE",
        "Steps per unit",
        Group::MotorsAndSteps,
        Unit::StepsPerMm,
        RANGE,
        false,
    ),
    entry(
        "SPINDLE",
        "MAX_FORWARD_VELOCITY",
        "Highest spindle speed",
        Group::SpindleAndLaser,
        Unit::Rpm,
        POSITIVE,
        false,
    ),
    entry(
        "SPINDLE",
        "MIN_FORWARD_VELOCITY",
        "Lowest spindle speed",
        Group::SpindleAndLaser,
        Unit::Rpm,
        POSITIVE,
        false,
    ),
];

/// The catalogue entry of an INI `key`; `None` for another kind of key or an unmapped name.
#[must_use]
pub fn ini_entry_of(key: &SettingKey) -> Option<&'static IniCatalogueEntry> {
    let KeyKind::Ini { section, name } = key.kind() else {
        return None;
    };
    INI_CATALOGUE.iter().find(|e| {
        e.name == name
            && (section == e.section
                || section
                    .strip_prefix(e.section)
                    .is_some_and(|rest| rest.starts_with('_')))
    })
}

/// The section in words: `AXIS_X` is "X axis", `JOINT_0` "Joint 0", `TRAJ` "Trajectory".
#[must_use]
pub fn ini_section_words(section: &str) -> String {
    match section.split_once('_') {
        Some(("AXIS", axis)) => format!("{axis} axis"),
        Some(("JOINT", n)) => format!("Joint {n}"),
        Some(("SPINDLE", n)) => format!("Spindle {n}"),
        _ => match section {
            "TRAJ" => "Trajectory".to_owned(),
            "SPINDLE" => "Spindle".to_owned(),
            "DISPLAY" => "Display".to_owned(),
            other => other.to_owned(),
        },
    }
}

impl IniCatalogueEntry {
    /// The value `text` the maker typed, as a value a write carries.
    ///
    /// # Errors
    /// The sentence the editor shows: "Between 0 and 1,000,000", "More than 0 ..." or "Not a number".
    pub fn check(&self, text: &str) -> Result<WriteValue, String> {
        let text = text.trim();
        let value = WriteValue::new(text).map_err(|_| "Not a number".to_owned())?;
        let number: f64 = text.parse().map_err(|_| "Not a number".to_owned())?;
        let Editor::Number { min, max } = self.editor else {
            return Ok(value);
        };
        if self.above_zero {
            if !(number > 0.0 && number <= max) {
                return Err(format!("More than 0 and up to {}", grouped(max)));
            }
        } else if !(min..=max).contains(&number) {
            return Err(format!("Between {} and {}", signed(min), grouped(max)));
        }
        Ok(value)
    }
}

fn signed(value: f64) -> String {
    if value < 0.0 {
        format!("-{}", grouped(-value))
    } else {
        grouped(value)
    }
}
