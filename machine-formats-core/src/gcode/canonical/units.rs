//! The canonical text's numbers (ADR bw87 decision 5): whole micrometres, feeds on the same 0.001 grid,
//! dwells on it, laser power in whole per mille. Every value is an integer, so a written
//! program parses back equal without a tolerance, and a foreign decimal is rounded once, on the
//! way in, from its digits (never through a float).

use std::fmt::Write as _;

/// A length in whole micrometres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Length(pub i64);

/// A feed in thousandths of a millimetre per minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Feed(pub i64);

/// A dwell in whole milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Dwell(pub i64);

/// The level of an output (`Q` of `M67` and `M68`) in thousandths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Level(pub i64);

/// A spindle speed in whole revolutions per minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Speed(pub u32);

/// A laser power in whole per mille of the machine's maximum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct PerMille(pub u16);

/// A tool number, 1 to 9999.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ToolNo(pub u16);

/// The largest value a number may have, on the grid: 10^12 thousandths (a million metres).
const LIMIT: i64 = 1_000_000_000_000;

/// Appends `grid` thousandths as a decimal with at most three decimals, no trailing zeros, no
/// `+`, no `-0` and the leading `0` kept (`0.5`).
pub(super) fn push_grid(out: &mut String, grid: i64) {
    super::super::text::push_micrometres(out, grid);
}

/// `grid` thousandths spelled as `push_grid` does.
#[must_use]
pub fn spell(grid: i64) -> String {
    let mut out = String::new();
    push_grid(&mut out, grid);
    out
}

/// The grid value of a number `[+-]digits[.digits]`, rounded half away from zero to thousandths
/// from its digits; `None` for anything else (an exponent, `.5`, `5.`, no digits) and for a value
/// beyond ten million metres.
#[must_use]
pub fn parse_grid(text: &str) -> Option<i64> {
    let (negative, digits) = match text.as_bytes().first()? {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    let (whole, fraction) = match digits.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (digits, None),
    };
    let all_digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !all_digits(whole) || fraction.is_some_and(|f| !all_digits(f)) {
        return None;
    }
    let mut value: i64 = 0;
    for b in whole.bytes() {
        value = value.checked_mul(10)?.checked_add(i64::from(b - b'0'))?;
        if value > LIMIT / 1000 {
            return None;
        }
    }
    value *= 1000;
    if let Some(fraction) = fraction {
        let mut places = fraction.bytes().map(|b| i64::from(b - b'0'));
        for scale in [100, 10, 1] {
            value += places.next().unwrap_or(0) * scale;
        }
        // half away from zero: the fourth digit decides, the rest cannot
        if places.next().is_some_and(|d| d >= 5) {
            value += 1;
        }
    }
    Some(if negative { -value } else { value })
}

/// The whole number nearest `grid` thousandths, half away from zero.
#[must_use]
pub const fn whole_of(grid: i64) -> i64 {
    if grid >= 0 {
        (grid + 500) / 1000
    } else {
        -((-grid + 500) / 1000)
    }
}

/// `value` written into `out` as ` <letter><spelling>`.
pub(super) fn word(out: &mut String, letter: char, grid: i64) {
    out.push(' ');
    out.push(letter);
    push_grid(out, grid);
}

/// ` <letter><whole number>`.
pub(super) fn whole_word(out: &mut String, letter: char, value: i64) {
    let _ = write!(out, " {letter}{value}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s1_c7_spelling_has_no_trailing_zeros_and_no_negative_zero() {
        assert_eq!(spell(12_500), "12.5");
        assert_eq!(spell(0), "0");
        assert_eq!(spell(-1_250), "-1.25");
        assert_eq!(spell(500), "0.5");
        assert_eq!(spell(-5), "-0.005");
        assert_eq!(spell(7), "0.007");
    }

    #[test]
    fn s1_c7_a_foreign_decimal_is_rounded_once_half_away_from_zero() {
        assert_eq!(parse_grid("1.0004"), Some(1_000));
        assert_eq!(parse_grid("1.0005"), Some(1_001));
        assert_eq!(parse_grid("-1.0005"), Some(-1_001));
        assert_eq!(parse_grid("-1.0004"), Some(-1_000));
        assert_eq!(parse_grid("0.9995"), Some(1_000));
        assert_eq!(parse_grid("2.3455"), Some(2_346));
        assert_eq!(parse_grid("2.34549999"), Some(2_345));
        assert_eq!(parse_grid("-0"), Some(0));
        assert_eq!(parse_grid("+3.5"), Some(3_500));
        assert_eq!(parse_grid("007"), Some(7_000));
    }

    #[test]
    fn s1_c41_a_number_is_sign_digits_and_one_optional_fraction() {
        for bad in [
            "1e3", ".5", "5.", "", "-", "+", "1.2.3", "--1", "1,5", "0x10", "1e", "e3",
        ] {
            assert_eq!(parse_grid(bad), None, "{bad:?}");
        }
        assert_eq!(parse_grid("99999999999999999999"), None);
        assert_eq!(whole_of(12_499), 12);
        assert_eq!(whole_of(12_500), 13);
        assert_eq!(whole_of(-12_500), -13);
    }

    #[test]
    fn every_grid_value_reads_back_from_its_spelling() {
        for v in (-5_000..=5_000).chain([123_456_789, -987_654_321, 1_000_000_000]) {
            assert_eq!(parse_grid(&spell(v)), Some(v), "{v}");
        }
    }
}
