//! The names, groups, units and ranges of the keys a file source writes, one lookup for all of
//! them (ADR rgmg decision 4, ADR xc9v): `LinuxCNC` INI keys, Smoothieware config keys and Duet
//! `config.g` parameters. Const data, no I/O. Only a key mapped here is ever written, and only
//! when its value in the file is a plain number; every other key of a file is a read-only row.
//!
//! Sources of the names (all **unverified** against a running firmware until the machine
//! simulator, issue 58, shows them): Smoothieware's configuration options page
//! (smoothieware.org/configuring-smoothie, `alpha_*` is X, `beta_*` is Y, `gamma_*` is Z on a
//! Cartesian machine) and `RepRapFirmware`'s G-code dictionary (docs.duet3d.com, `M92`, `M201`,
//! `M203`, `M208`, `M566`). Pin keys (`alpha_step_pin 2.0`) read like numbers and are **not**
//! mapped on purpose: changing one is not a setting but a wiring change.

use crate::settings_catalogue::{Editor, Group, Unit, grouped};
use crate::settings_catalogue_ini::{IniCatalogueEntry, ini_entry_of};
use crate::settings_source::KeyKind;
use crate::settings_table::{SettingKey, WriteValue};

/// One named key of a file source.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FileEntry {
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

impl FileEntry {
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

impl From<&IniCatalogueEntry> for FileEntry {
    fn from(e: &IniCatalogueEntry) -> Self {
        Self {
            words: e.words,
            group: e.group,
            unit: e.unit,
            editor: e.editor,
            above_zero: e.above_zero,
        }
    }
}

const POSITIVE: Editor = Editor::Number {
    min: 0.0,
    max: 1_000_000.0,
};
const TRAVEL: Editor = Editor::Number {
    min: -100_000.0,
    max: 100_000.0,
};

const fn entry(
    words: &'static str,
    group: Group,
    unit: Unit,
    editor: Editor,
    above: bool,
) -> FileEntry {
    FileEntry {
        words,
        group,
        unit,
        editor,
        above_zero: above,
    }
}

const fn positive(words: &'static str, group: Group, unit: Unit) -> FileEntry {
    entry(words, group, unit, POSITIVE, true)
}

/// The mapped Smoothieware keys, in the order a table draws them.
pub const SMOOTHIE_CATALOGUE: &[(&str, FileEntry)] = &[
    (
        "default_feed_rate",
        positive("Default feed rate", Group::Motion, Unit::MmPerMin),
    ),
    (
        "default_seek_rate",
        positive("Default seek rate", Group::Motion, Unit::MmPerMin),
    ),
    (
        "acceleration",
        positive("Acceleration", Group::Motion, Unit::MmPerS2),
    ),
    (
        "z_acceleration",
        positive("Z acceleration", Group::Motion, Unit::MmPerS2),
    ),
    (
        "junction_deviation",
        positive("Junction deviation", Group::Motion, Unit::Mm),
    ),
    (
        "z_junction_deviation",
        entry(
            "Z junction deviation",
            Group::Motion,
            Unit::Mm,
            POSITIVE,
            false,
        ),
    ),
    (
        "mm_max_arc_error",
        positive("Arc tolerance", Group::Motion, Unit::Mm),
    ),
    (
        "x_axis_max_speed",
        positive("X max speed", Group::Motion, Unit::MmPerMin),
    ),
    (
        "y_axis_max_speed",
        positive("Y max speed", Group::Motion, Unit::MmPerMin),
    ),
    (
        "z_axis_max_speed",
        positive("Z max speed", Group::Motion, Unit::MmPerMin),
    ),
    (
        "alpha_max_rate",
        positive("X max rate", Group::Motion, Unit::MmPerMin),
    ),
    (
        "beta_max_rate",
        positive("Y max rate", Group::Motion, Unit::MmPerMin),
    ),
    (
        "gamma_max_rate",
        positive("Z max rate", Group::Motion, Unit::MmPerMin),
    ),
    (
        "alpha_steps_per_mm",
        positive("X steps per mm", Group::MotorsAndSteps, Unit::StepsPerMm),
    ),
    (
        "beta_steps_per_mm",
        positive("Y steps per mm", Group::MotorsAndSteps, Unit::StepsPerMm),
    ),
    (
        "gamma_steps_per_mm",
        positive("Z steps per mm", Group::MotorsAndSteps, Unit::StepsPerMm),
    ),
    (
        "alpha_fast_homing_rate_mm_s",
        positive("X fast homing rate", Group::LimitsAndHoming, Unit::MmPerS),
    ),
    (
        "beta_fast_homing_rate_mm_s",
        positive("Y fast homing rate", Group::LimitsAndHoming, Unit::MmPerS),
    ),
    (
        "gamma_fast_homing_rate_mm_s",
        positive("Z fast homing rate", Group::LimitsAndHoming, Unit::MmPerS),
    ),
    (
        "alpha_slow_homing_rate_mm_s",
        positive("X slow homing rate", Group::LimitsAndHoming, Unit::MmPerS),
    ),
    (
        "beta_slow_homing_rate_mm_s",
        positive("Y slow homing rate", Group::LimitsAndHoming, Unit::MmPerS),
    ),
    (
        "gamma_slow_homing_rate_mm_s",
        positive("Z slow homing rate", Group::LimitsAndHoming, Unit::MmPerS),
    ),
    (
        "alpha_homing_retract_mm",
        entry(
            "X homing retract",
            Group::LimitsAndHoming,
            Unit::Mm,
            POSITIVE,
            false,
        ),
    ),
    (
        "beta_homing_retract_mm",
        entry(
            "Y homing retract",
            Group::LimitsAndHoming,
            Unit::Mm,
            POSITIVE,
            false,
        ),
    ),
    (
        "gamma_homing_retract_mm",
        entry(
            "Z homing retract",
            Group::LimitsAndHoming,
            Unit::Mm,
            POSITIVE,
            false,
        ),
    ),
    (
        "alpha_min",
        entry("X lower limit", Group::Travel, Unit::Mm, TRAVEL, false),
    ),
    (
        "beta_min",
        entry("Y lower limit", Group::Travel, Unit::Mm, TRAVEL, false),
    ),
    (
        "gamma_min",
        entry("Z lower limit", Group::Travel, Unit::Mm, TRAVEL, false),
    ),
    (
        "alpha_max",
        entry("X upper limit", Group::Travel, Unit::Mm, TRAVEL, false),
    ),
    (
        "beta_max",
        entry("Y upper limit", Group::Travel, Unit::Mm, TRAVEL, false),
    ),
    (
        "gamma_max",
        entry("Z upper limit", Group::Travel, Unit::Mm, TRAVEL, false),
    ),
];

/// The mapped Duet parameters as `(code, letter, entry)`; `M208` has one block per limit kind
/// (`M208S1`, and `M208` for `S0` or no `S`) because the `S` word says which limit the line sets.
pub const DUET_CATALOGUE: &[(&str, char, FileEntry)] = &[
    (
        "M92",
        'X',
        positive("X steps per mm", Group::MotorsAndSteps, Unit::StepsPerMm),
    ),
    (
        "M92",
        'Y',
        positive("Y steps per mm", Group::MotorsAndSteps, Unit::StepsPerMm),
    ),
    (
        "M92",
        'Z',
        positive("Z steps per mm", Group::MotorsAndSteps, Unit::StepsPerMm),
    ),
    (
        "M203",
        'X',
        positive("X max speed", Group::Motion, Unit::MmPerMin),
    ),
    (
        "M203",
        'Y',
        positive("Y max speed", Group::Motion, Unit::MmPerMin),
    ),
    (
        "M203",
        'Z',
        positive("Z max speed", Group::Motion, Unit::MmPerMin),
    ),
    (
        "M201",
        'X',
        positive("X max acceleration", Group::Motion, Unit::MmPerS2),
    ),
    (
        "M201",
        'Y',
        positive("Y max acceleration", Group::Motion, Unit::MmPerS2),
    ),
    (
        "M201",
        'Z',
        positive("Z max acceleration", Group::Motion, Unit::MmPerS2),
    ),
    (
        "M566",
        'X',
        entry(
            "X max instantaneous speed change",
            Group::Motion,
            Unit::MmPerMin,
            POSITIVE,
            false,
        ),
    ),
    (
        "M566",
        'Y',
        entry(
            "Y max instantaneous speed change",
            Group::Motion,
            Unit::MmPerMin,
            POSITIVE,
            false,
        ),
    ),
    (
        "M566",
        'Z',
        entry(
            "Z max instantaneous speed change",
            Group::Motion,
            Unit::MmPerMin,
            POSITIVE,
            false,
        ),
    ),
    (
        "M208S1",
        'X',
        entry("X axis limit (S1)", Group::Travel, Unit::Mm, TRAVEL, false),
    ),
    (
        "M208S1",
        'Y',
        entry("Y axis limit (S1)", Group::Travel, Unit::Mm, TRAVEL, false),
    ),
    (
        "M208S1",
        'Z',
        entry("Z axis limit (S1)", Group::Travel, Unit::Mm, TRAVEL, false),
    ),
    (
        "M208",
        'X',
        entry("X axis limit (S0)", Group::Travel, Unit::Mm, TRAVEL, false),
    ),
    (
        "M208",
        'Y',
        entry("Y axis limit (S0)", Group::Travel, Unit::Mm, TRAVEL, false),
    ),
    (
        "M208",
        'Z',
        entry("Z axis limit (S0)", Group::Travel, Unit::Mm, TRAVEL, false),
    ),
];

/// The codes whose lines a Duet `config.g` reader makes rows of: every parameter of such a line
/// is a row, mapped or not. Other lines are kept and have no row.
pub const DUET_CODES: [&str; 5] = ["M92", "M201", "M203", "M208", "M566"];

/// The catalogue entry of a file `key`; `None` for a GRBL key or an unmapped name.
#[must_use]
pub fn file_entry_of(key: &SettingKey) -> Option<FileEntry> {
    match key.kind() {
        KeyKind::Ini { .. } => ini_entry_of(key).map(FileEntry::from),
        KeyKind::Smoothie(name) => SMOOTHIE_CATALOGUE
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, e)| *e),
        KeyKind::Duet { code, letter } => DUET_CATALOGUE
            .iter()
            .find(|(c, l, _)| *c == code && *l == letter)
            .map(|(_, _, e)| *e),
        _ => None,
    }
}

/// Where a key stands in its source's catalogue, for drawing the rows in the catalogue's order.
#[must_use]
pub fn file_position(key: &SettingKey) -> usize {
    match key.kind() {
        KeyKind::Ini { .. } => ini_entry_of(key).and_then(|e| {
            crate::settings_catalogue_ini::INI_CATALOGUE
                .iter()
                .position(|c| c == e)
        }),
        KeyKind::Smoothie(name) => SMOOTHIE_CATALOGUE.iter().position(|(k, _)| *k == name),
        KeyKind::Duet { code, letter } => DUET_CATALOGUE
            .iter()
            .position(|(c, l, _)| *c == code && *l == letter),
        _ => None,
    }
    .unwrap_or(usize::MAX)
}

/// A Duet row's secondary text: the code and parameter as the file writes them (`M92 X`,
/// `M208 S1 X`).
#[must_use]
pub fn duet_words(code: &str, letter: char) -> String {
    match code.split_once('S') {
        Some((base, s)) => format!("{base} S{s} {letter}"),
        None => format!("{code} {letter}"),
    }
}
