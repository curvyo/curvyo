//! The two ticks of a laser's Calibrate Mark as a G-code job (`specs/3q0n` S11-C5 and C6, ADR
//! p4a3 decision 3).
//!
//! Two short lines across the axis, the commanded length apart, burned from where the head
//! stands (relative moves), the laser off on every travel and at the end (`M5`, `S0`). A pure
//! function of its numbers; the caller checks the room inside the travel before it sends the job.

use std::fmt::Write as _;

/// The length of one tick across the axis, mm (a **Proposal** of UX 15.4).
pub const TICK_MM: f64 = 5.0;

/// The fastest feed a tick is burned at, mm/min: the catalogue's highest max rate (`$110`). A
/// typed speed above it is clamped, so the `F` word stays a plain number the controller reads.
pub const MAX_TICK_FEED: f64 = 1_000_000.0;

/// The axis the two ticks are apart on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TickAxis {
    /// The ticks lie along X and run toward +Y.
    X,
    /// The ticks lie along Y and run toward +X.
    Y,
}

/// Why no ticks are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TickError {
    /// The length is not a positive number.
    #[error("A positive number")]
    Length,
    /// The power is not above 0 and at most 100 percent.
    #[error("A power from above 0 to 100 %")]
    Power,
    /// The speed is not a positive number.
    #[error("A positive speed")]
    Speed,
    /// The profile's maximum `S` is zero.
    #[error("The maximum power is not known")]
    SMax,
}

/// The job of two ticks `length` mm apart at `power_percent` of `s_max` and `feed` mm/min (at
/// most `MAX_TICK_FEED`, whole numbers).
///
/// # Errors
/// [`TickError`] for a number that is not one; nothing is written.
pub fn calibration_ticks(
    axis: TickAxis,
    length: f64,
    power_percent: f64,
    s_max: u32,
    feed: f64,
) -> Result<String, TickError> {
    if !(length.is_finite() && length > 0.0) {
        return Err(TickError::Length);
    }
    if !(power_percent.is_finite() && power_percent > 0.0 && power_percent <= 100.0) {
        return Err(TickError::Power);
    }
    if !(feed.is_finite() && feed > 0.0) {
        return Err(TickError::Speed);
    }
    let feed = feed.min(MAX_TICK_FEED);
    if s_max == 0 {
        return Err(TickError::SMax);
    }
    // invariant: percent is in (0, 100] and `s_max` fits `f64`, so the product fits a `u32`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let s = ((f64::from(s_max) * power_percent / 100.0).round() as u32).max(1);
    let (along, across) = match axis {
        TickAxis::X => ('X', 'Y'),
        TickAxis::Y => ('Y', 'X'),
    };
    let mut out = String::new();
    let _ = writeln!(
        out,
        "; Curvyo calibration ticks: {along} {length:.3} mm at {power_percent} % and {feed:.0} mm/min"
    );
    out.push_str("G21\nG91\nM5\nM4 S0\n");
    let _ = writeln!(out, "G1 {across}{TICK_MM:.3} F{feed:.0} S{s}");
    let _ = writeln!(out, "G0 {across}-{TICK_MM:.3}");
    let _ = writeln!(out, "G0 {along}{length:.3}");
    let _ = writeln!(out, "G1 {across}{TICK_MM:.3} S{s}");
    let _ = writeln!(out, "G0 {across}-{TICK_MM:.3}");
    out.push_str("M5\nS0\nG90\n");
    Ok(out)
}

#[cfg(test)]
mod tests;
