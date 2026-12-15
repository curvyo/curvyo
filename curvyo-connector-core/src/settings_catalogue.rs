//! The names, groups, units and editors of the GRBL family's `$` settings (ADR fv64 decision 7):
//! const data, no I/O. A number that is not here belongs to the group Other.

use crate::axis_values::Acceleration;
use crate::jog::Feed;
use crate::millimetres::Millimetres;
use crate::settings_table::{SettingKey, SettingText, WriteValue};
use crate::settings_units::{AxisMask, Microseconds, Milliseconds, Rpm, SettingValue, StepsPerMm};

/// The groups of the Settings tab, in the order they are drawn (`ux-notes.md` 1.3). The group of
/// the program lines (slice 3) and Other are the pane's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// Rates, accelerations, junction deviation, arc tolerance.
    Motion,
    /// Soft and hard limits, homing.
    LimitsAndHoming,
    /// Travel of the axes.
    Travel,
    /// Spindle range and laser mode.
    SpindleAndLaser,
    /// Steps per millimetre, step pulse and idle delay.
    MotorsAndSteps,
    /// Direction, limit pin and probe pin inversion.
    DirectionsAndInputs,
    /// The status report.
    StatusReport,
    /// Every number the catalogue has no name for.
    Other,
}

impl Group {
    /// The group's heading.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Motion => "Motion",
            Self::LimitsAndHoming => "Limits and homing",
            Self::Travel => "Travel",
            Self::SpindleAndLaser => "Spindle and laser",
            Self::MotorsAndSteps => "Motors and steps",
            Self::DirectionsAndInputs => "Directions and inputs",
            Self::StatusReport => "Status report",
            Self::Other => "Other $ settings",
        }
    }

    /// The heading of the group Other for the table of `source`.
    #[must_use]
    pub const fn other_name(source: crate::settings_source::SettingsSource) -> &'static str {
        if source.is_file() {
            "Other keys"
        } else {
            "Other $ settings"
        }
    }
}

/// The unit of a setting's number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// mm/min.
    MmPerMin,
    /// mm/s (a `LinuxCNC` velocity, per second).
    MmPerS,
    /// mm/s².
    MmPerS2,
    /// mm.
    Mm,
    /// steps/mm.
    StepsPerMm,
    /// rpm.
    Rpm,
    /// ms.
    Ms,
    /// µs.
    Us,
    /// No unit.
    None,
}

impl Unit {
    /// The unit as printed after the number.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::MmPerMin => "mm/min",
            Self::MmPerS => "mm/s",
            Self::MmPerS2 => "mm/s²",
            Self::Mm => "mm",
            Self::StepsPerMm => "steps/mm",
            Self::Rpm => "rpm",
            Self::Ms => "ms",
            Self::Us => "µs",
            Self::None => "",
        }
    }
}

/// How a setting is edited.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Editor {
    /// A number from `min` to `max`.
    Number {
        /// The lowest value.
        min: f64,
        /// The highest value.
        max: f64,
    },
    /// 0 or 1.
    Switch,
    /// One bit per axis.
    Mask,
}

/// One named setting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CatalogueEntry {
    /// The `$` number.
    pub number: u16,
    /// The name in words.
    pub name: &'static str,
    /// The group.
    pub group: Group,
    /// The unit.
    pub unit: Unit,
    /// The editor.
    pub editor: Editor,
    /// Shown even when the controller did not answer (GRBL's own numbers); a grblHAL axis beyond Z
    /// is listed only when answered.
    pub always: bool,
    /// Curvyo may write it. `$10` and `$13` change what the connector's status parser reads, so
    /// they are written only when the parser copes with every value (ADR fv64, Risk).
    pub writable: bool,
}

const RATE: Editor = Editor::Number {
    min: 0.0,
    max: 1_000_000.0,
};
const ACCEL: Editor = Editor::Number {
    min: 0.0,
    max: 100_000.0,
};
const LENGTH: Editor = Editor::Number {
    min: 0.0,
    max: 100_000.0,
};
const STEPS: Editor = Editor::Number {
    min: 0.0,
    max: 100_000.0,
};
const SPEED: Editor = Editor::Number {
    min: 0.0,
    max: 1_000_000.0,
};
const TIME: Editor = Editor::Number {
    min: 0.0,
    max: 65_535.0,
};
const SMALL: Editor = Editor::Number {
    min: 0.0,
    max: 1_000.0,
};

const fn entry(
    number: u16,
    name: &'static str,
    group: Group,
    unit: Unit,
    editor: Editor,
) -> CatalogueEntry {
    CatalogueEntry {
        number,
        name,
        group,
        unit,
        editor,
        always: true,
        writable: true,
    }
}

const fn extra(
    number: u16,
    name: &'static str,
    group: Group,
    unit: Unit,
    editor: Editor,
) -> CatalogueEntry {
    CatalogueEntry {
        always: false,
        ..entry(number, name, group, unit, editor)
    }
}

use Group::{
    DirectionsAndInputs as Dir, LimitsAndHoming as Home, Motion, MotorsAndSteps as Motors,
    SpindleAndLaser as Spindle, StatusReport as Report, Travel,
};
use Unit::{Mm, MmPerMin, MmPerS2};

/// Every named setting, in the order of the Settings tab (group by group, row by row).
pub const CATALOGUE: &[CatalogueEntry] = &[
    entry(110, "X max rate", Motion, MmPerMin, RATE),
    entry(111, "Y max rate", Motion, MmPerMin, RATE),
    entry(112, "Z max rate", Motion, MmPerMin, RATE),
    extra(113, "A max rate", Motion, MmPerMin, RATE),
    extra(114, "B max rate", Motion, MmPerMin, RATE),
    extra(115, "C max rate", Motion, MmPerMin, RATE),
    entry(120, "X acceleration", Motion, MmPerS2, ACCEL),
    entry(121, "Y acceleration", Motion, MmPerS2, ACCEL),
    entry(122, "Z acceleration", Motion, MmPerS2, ACCEL),
    extra(123, "A acceleration", Motion, MmPerS2, ACCEL),
    extra(124, "B acceleration", Motion, MmPerS2, ACCEL),
    extra(125, "C acceleration", Motion, MmPerS2, ACCEL),
    entry(11, "Junction deviation", Motion, Mm, SMALL),
    entry(12, "Arc tolerance", Motion, Mm, SMALL),
    entry(20, "Soft limits", Home, Unit::None, Editor::Switch),
    entry(21, "Hard limits", Home, Unit::None, Editor::Switch),
    entry(22, "Homing cycle", Home, Unit::None, Editor::Switch),
    entry(
        23,
        "Homing direction invert",
        Home,
        Unit::None,
        Editor::Mask,
    ),
    entry(24, "Homing feed", Home, MmPerMin, RATE),
    entry(25, "Homing seek", Home, MmPerMin, RATE),
    entry(26, "Homing debounce", Home, Unit::Ms, TIME),
    entry(27, "Homing pull-off", Home, Mm, LENGTH),
    entry(130, "X max travel", Travel, Mm, LENGTH),
    entry(131, "Y max travel", Travel, Mm, LENGTH),
    entry(132, "Z max travel", Travel, Mm, LENGTH),
    extra(133, "A max travel", Travel, Mm, LENGTH),
    extra(134, "B max travel", Travel, Mm, LENGTH),
    extra(135, "C max travel", Travel, Mm, LENGTH),
    entry(30, "Spindle max", Spindle, Unit::Rpm, SPEED),
    entry(31, "Spindle min", Spindle, Unit::Rpm, SPEED),
    entry(32, "Laser mode", Spindle, Unit::None, Editor::Switch),
    entry(100, "X steps per mm", Motors, Unit::StepsPerMm, STEPS),
    entry(101, "Y steps per mm", Motors, Unit::StepsPerMm, STEPS),
    entry(102, "Z steps per mm", Motors, Unit::StepsPerMm, STEPS),
    extra(103, "A steps per mm", Motors, Unit::StepsPerMm, STEPS),
    extra(104, "B steps per mm", Motors, Unit::StepsPerMm, STEPS),
    extra(105, "C steps per mm", Motors, Unit::StepsPerMm, STEPS),
    entry(0, "Step pulse", Motors, Unit::Us, TIME),
    entry(1, "Step idle delay", Motors, Unit::Ms, TIME),
    entry(4, "Step enable invert", Motors, Unit::None, Editor::Switch),
    entry(2, "Step pulse invert", Motors, Unit::None, Editor::Mask),
    entry(3, "Direction invert", Dir, Unit::None, Editor::Mask),
    entry(5, "Limit pins invert", Dir, Unit::None, Editor::Switch),
    entry(6, "Probe pin invert", Dir, Unit::None, Editor::Switch),
    entry(10, "Status report", Report, Unit::None, TIME),
    entry(13, "Report in inches", Report, Unit::None, Editor::Switch),
];

/// The catalogue entry of `key`.
#[must_use]
pub fn entry_of(key: &SettingKey) -> Option<&'static CatalogueEntry> {
    let number = key.number()?;
    CATALOGUE.iter().find(|e| e.number == number)
}

impl CatalogueEntry {
    /// The setting's key.
    #[must_use]
    pub fn key(&self) -> SettingKey {
        SettingKey::of(self.number)
    }

    /// The largest value the editor takes, or 1 for a switch and 255 for a mask.
    #[must_use]
    fn range(&self) -> (f64, f64) {
        match self.editor {
            Editor::Number { min, max } => (min, max),
            Editor::Switch => (0.0, 1.0),
            Editor::Mask => (0.0, 255.0),
        }
    }

    /// Zero is no value of this key: steps per mm (`$100`-`$105`), max rates (`$110`-`$115`) and
    /// accelerations (`$120`-`$125`) divide or scale every move, so 0 stalls or ruins the machine.
    #[must_use]
    pub fn above_zero(&self) -> bool {
        matches!(self.number, 100..=105 | 110..=115 | 120..=125)
    }

    /// The value `text` the maker typed, as a value a write carries.
    ///
    /// # Errors
    /// The sentence the editor shows: "Between 0 and 65,535", "Whole numbers only" or "Not a number".
    pub fn check(&self, text: &str) -> Result<WriteValue, String> {
        let text = text.trim();
        let value = WriteValue::new(text).map_err(|_| "Not a number".to_owned())?;
        let number: f64 = text.parse().map_err(|_| "Not a number".to_owned())?;
        let (min, max) = self.range();
        if self.above_zero() {
            if !(number > 0.0 && number <= max) {
                return Err(format!("More than 0 and up to {}", grouped(max)));
            }
        } else if !(min..=max).contains(&number) {
            return Err(format!("Between {} and {}", grouped(min), grouped(max)));
        }
        let whole = !matches!(self.editor, Editor::Number { .. });
        if whole && number.fract() != 0.0 {
            return Err("Whole numbers only".to_owned());
        }
        Ok(value)
    }

    /// A read value as its typed value; `None` for text that is no number.
    #[must_use]
    pub fn typed(&self, text: &SettingText) -> Option<SettingValue> {
        let v = text.number()?;
        Some(match (self.editor, self.unit) {
            (Editor::Switch, _) => SettingValue::Switch(v != 0.0),
            // invariant: a mask is read as 0 to 255; the cast saturates and drops the fraction.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            (Editor::Mask, _) => SettingValue::Mask(AxisMask(v.clamp(0.0, 255.0) as u8)),
            (_, Unit::MmPerMin) => SettingValue::Feed(Feed(v)),
            (_, Unit::MmPerS2) => SettingValue::Acceleration(Acceleration(v)),
            (_, Unit::Mm) => SettingValue::Millimetres(Millimetres(v)),
            (_, Unit::StepsPerMm) => SettingValue::StepsPerMm(StepsPerMm(v)),
            (_, Unit::Rpm) => SettingValue::Rpm(Rpm(v)),
            (_, Unit::Ms) => SettingValue::Milliseconds(Milliseconds(v)),
            (_, Unit::Us) => SettingValue::Microseconds(Microseconds(v)),
            (_, Unit::MmPerS | Unit::None) => SettingValue::Plain(v),
        })
    }
}

/// Why the connector refuses to send `value` for `key`, in the editor's words ("Between 0 and
/// 65,535"), or `None` when it may go. A key outside the catalogue (a grblHAL extra) is never
/// refused here: the controller judges it.
#[must_use]
pub fn out_of_range(key: &SettingKey, value: &WriteValue) -> Option<String> {
    if key.kind().source().is_file() {
        // Only the numeric keys the catalogue maps are written; any other key of a file is read-only.
        return match crate::settings_catalogue_ini::ini_entry_of(key) {
            Some(entry) => entry.check(value.as_str()).err(),
            None => Some(crate::ini::NOT_NUMERIC.to_owned()),
        };
    }
    entry_of(key)?.check(value.as_str()).err()
}

/// A whole number with thousands commas, "65,535".
#[must_use]
#[allow(clippy::cast_possible_truncation)] // the ranges are whole numbers well inside i64
pub fn grouped(value: f64) -> String {
    let digits = (value as i64).to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_number_is_named_once() {
        let mut numbers: Vec<u16> = CATALOGUE.iter().map(|e| e.number).collect();
        numbers.sort_unstable();
        numbers.dedup();
        assert_eq!(numbers.len(), CATALOGUE.len());
    }

    #[test]
    fn the_editor_refuses_with_its_range_and_takes_a_number_in_range() {
        let rate = entry_of(&SettingKey::of(110)).unwrap();
        assert_eq!(rate.check("500").unwrap().as_str(), "500");
        assert_eq!(
            rate.check("-1").unwrap_err(),
            "More than 0 and up to 1,000,000"
        );
        let travel = entry_of(&SettingKey::of(130)).unwrap();
        assert_eq!(travel.check("-1").unwrap_err(), "Between 0 and 100,000");
        assert_eq!(rate.check("abc").unwrap_err(), "Not a number");
        let switch = entry_of(&SettingKey::of(32)).unwrap();
        assert_eq!(switch.check("2").unwrap_err(), "Between 0 and 1");
        assert_eq!(switch.check("0.5").unwrap_err(), "Whole numbers only");
    }

    /// Every known key: below its lowest, its lowest, its highest, above its highest.
    #[test]
    fn every_catalogue_row_takes_its_range_edges_and_refuses_one_beyond() {
        for e in CATALOGUE {
            let (min, max) = e.range();
            let step = if matches!(e.editor, Editor::Number { .. }) {
                0.001
            } else {
                1.0
            };
            let text = |v: f64| format!("{v:.3}");
            let lowest = if e.above_zero() { step } else { min };
            assert!(e.check(&text(lowest)).is_ok(), "${} lowest", e.number);
            assert!(e.check(&text(max)).is_ok(), "${} highest", e.number);
            let below = if e.above_zero() { 0.0 } else { min - step };
            assert!(e.check(&text(below)).is_err(), "${} below", e.number);
            assert!(e.check(&text(max + step)).is_err(), "${} above", e.number);
        }
    }

    #[test]
    fn a_read_value_has_the_unit_of_its_entry() {
        let text = |t| SettingText::new(t).unwrap();
        let rate = entry_of(&SettingKey::of(110)).unwrap();
        assert_eq!(
            rate.typed(&text("5000.000")),
            Some(SettingValue::Feed(Feed(5000.0)))
        );
        let mask = entry_of(&SettingKey::of(23)).unwrap();
        assert_eq!(
            mask.typed(&text("3")),
            Some(SettingValue::Mask(AxisMask(3)))
        );
        assert_eq!(rate.typed(&text("Ortur")), None);
        assert!(entry_of(&SettingKey::of(300)).is_none());
    }

    #[test]
    fn thousands_get_commas() {
        assert_eq!(grouped(65_535.0), "65,535");
        assert_eq!(grouped(0.0), "0");
        assert_eq!(grouped(1_000.0), "1,000");
    }
}
