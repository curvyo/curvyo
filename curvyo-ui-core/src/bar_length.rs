//! The text of a length in an operation bar field and what typed text means there
//! (`specs/0172-node-edit-overhaul` criterion 99): shown in the display unit, stored in mm.

use curvyo_document_core::{DisplayUnit, Length};

use crate::display_unit_text::{decimal_text, parse_length};

/// A typed bar length after the range check, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarLength {
    /// The value kept, millimetres, inside the range.
    pub mm: f64,
    /// The typed value was outside the range and was moved onto its end.
    pub limited: bool,
}

/// `length` as the field shows it: mm and cm 3 decimals, inches 4, no trailing zeros, no unit
/// symbol.
#[must_use]
pub fn format_bar_length(length: Length, unit: DisplayUnit) -> String {
    let decimals = match unit {
        DisplayUnit::Mm | DisplayUnit::Cm => 3,
        DisplayUnit::In => 4,
    };
    decimal_text(length.in_unit(unit), decimals)
}

/// Typed `text` in `unit` ("0.01in", "1,5", "2 cm") read as millimetres and kept inside
/// `min_mm` to `max_mm`; `None` when it is not a number.
#[must_use]
pub fn parse_bar_length(
    text: &str,
    unit: DisplayUnit,
    min_mm: f64,
    max_mm: f64,
) -> Option<BarLength> {
    let mm = parse_length(text, unit)?.as_mm();
    if !mm.is_finite() {
        return None;
    }
    let kept = mm.clamp(min_mm, max_mm);
    Some(BarLength {
        mm: kept,
        limited: (kept - mm).abs() > 1e-12,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Criterion 99: the Simplify default shows in inches with the field's 4 decimals.
    #[test]
    fn the_default_tolerance_shows_in_the_display_unit() {
        let tolerance = Length::from_mm(0.1);
        assert_eq!(format_bar_length(tolerance, DisplayUnit::Mm), "0.1");
        assert_eq!(format_bar_length(tolerance, DisplayUnit::Cm), "0.01");
        assert_eq!(format_bar_length(tolerance, DisplayUnit::In), "0.0039");
    }

    #[test]
    fn typed_text_is_parsed_in_the_display_unit() {
        let kept = |text, unit| parse_bar_length(text, unit, 0.001, 10.0).unwrap();
        assert!((kept("0.01in", DisplayUnit::In).mm - 0.254).abs() < 1e-9);
        assert!((kept("0.01", DisplayUnit::In).mm - 0.254).abs() < 1e-9);
        assert!((kept("1,5", DisplayUnit::Mm).mm - 1.5).abs() < 1e-9);
        assert!((kept("0.5 cm", DisplayUnit::Mm).mm - 5.0).abs() < 1e-9);
        assert!(!kept("0.5 cm", DisplayUnit::Mm).limited);
        assert!(parse_bar_length("abc", DisplayUnit::Mm, 0.001, 10.0).is_none());
        assert!(parse_bar_length("", DisplayUnit::Mm, 0.001, 10.0).is_none());
    }

    #[test]
    fn a_value_outside_the_range_is_clamped_and_says_so() {
        let low = parse_bar_length("0", DisplayUnit::Mm, 0.001, 10.0).unwrap();
        assert_eq!((low.mm, low.limited), (0.001, true));
        let high = parse_bar_length("1 in", DisplayUnit::Cm, 0.001, 10.0).unwrap();
        assert_eq!((high.mm, high.limited), (10.0, true));
    }
}
