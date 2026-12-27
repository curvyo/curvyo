//! The numbers a laser writer prints: `S` values and millimetre coordinates (`specs/bkdk-canonical-machine-interface` S4-C1).

use std::fmt::Write as _;

use super::dialects::Scale;

/// GRBL's S of a power in tenths of a percent: `round(power × S-max / 100)` in integers.
#[must_use]
pub fn s_value(power_tenths: u16, max_power: u16) -> u32 {
    (u32::from(power_tenths) * u32::from(max_power) + 500) / 1000
}

/// Appends the `S` value `s` as the scale writes it: an integer, or a fraction of three decimals for a per mille.
pub(super) fn push_s(out: &mut String, scale: Scale, s: u32) {
    let _ = match scale {
        Scale::Controller | Scale::Fixed(_) => write!(out, "{s}"),
        Scale::Fraction => write!(out, "{}.{:03}", s / 1000, s % 1000),
    };
}

/// `um` as millimetres with three decimals, never `-0.000`.
#[must_use]
pub fn coordinate(um: i64) -> String {
    let mut out = String::with_capacity(12);
    push_coordinate(&mut out, um);
    out
}

/// Appends [`coordinate`] of `um` to `out`.
pub(super) fn push_coordinate(out: &mut String, um: i64) {
    if um < 0 {
        out.push('-');
    }
    let abs = um.unsigned_abs();
    let _ = write!(out, "{}.", abs / 1000);
    let frac = abs % 1000;
    for digit in [frac / 100, frac / 10 % 10, frac % 10] {
        out.push(char::from(b'0' + u8::try_from(digit).unwrap_or(0)));
    }
}
