//! The power ramp as a G-code job (`specs/3q0n` S12-C3, ADR p4a3 decision 9).
//!
//! One square outline per column of the ramp, each burned at its own `S` in laser mode (`M4`
//! under `G1`, `G0` between squares), moves relative from where the head stands, `M5` and `S0` at
//! the end. A pure function of the recipe and numbers; it holds no file and no clock.

use std::fmt::Write as _;

use crate::test_recipe::{Side, TestRecipe};

/// Why no ramp job is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RampJobError {
    /// The recipe is not a ramp (one row).
    #[error("Not a power ramp")]
    NotARamp,
    /// The profile's maximum `S` is zero.
    #[error("The maximum power is not known")]
    SMax,
    /// The gap is not a finite number of at least 0.
    #[error("A gap of 0 mm or more")]
    Gap,
    /// The controller's laser mode (`$32`) is off or was not read: the squares are joined by
    /// `G0` travels with `M4` on, which only stays dark in laser mode.
    #[error("Laser mode is off or not known")]
    LaserMode,
}

/// The `S` of `power_pct` percent of `s_max`, at least 1 and at most `s_max`.
fn s_of(power_pct: f64, s_max: u32) -> u32 {
    // invariant: the percent is at most 100 and finite, so the product fits a `u32`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let s = (f64::from(s_max) * power_pct / 100.0).round() as u32;
    s.clamp(1, s_max)
}

/// [`ramp_job`] for a machine whose read settings say `laser_mode` (`$32`): only `Some(true)`
/// writes the job.
///
/// # Errors
/// [`RampJobError::LaserMode`] for `Some(false)` and `None`, else those of [`ramp_job`].
pub fn ramp_job_on(
    recipe: &TestRecipe,
    s_max: u32,
    gap: f64,
    laser_mode: Option<bool>,
) -> Result<String, RampJobError> {
    if laser_mode != Some(true) {
        return Err(RampJobError::LaserMode);
    }
    ramp_job(recipe, s_max, gap)
}

/// The job of the ramp `recipe`: its squares `gap` mm apart along X, each at its column's power
/// of `s_max`, burned at the ramp's speed.
///
/// # Errors
/// [`RampJobError`] for a recipe that is not a ramp, an `S` maximum of 0 or a bad gap.
pub fn ramp_job(recipe: &TestRecipe, s_max: u32, gap: f64) -> Result<String, RampJobError> {
    if !recipe.is_ramp() {
        return Err(RampJobError::NotARamp);
    }
    if s_max == 0 {
        return Err(RampJobError::SMax);
    }
    if !(gap.is_finite() && gap >= 0.0) {
        return Err(RampJobError::Gap);
    }
    let columns = recipe.axis(Side::Columns);
    let cell = recipe.cell().as_mm();
    let speed = recipe.cell_values(0, 0).settings.speed.get();
    let first = columns.value(0).number();
    let last = columns.value(columns.count() - 1).number();
    let mut out = String::new();
    let _ = writeln!(
        out,
        "; Curvyo power ramp: {} squares of {cell:.3} mm, {first} to {last} % at {speed} mm/min",
        columns.count()
    );
    out.push_str("G21\nG91\nM5\nM4 S0\n");
    for column in 0..columns.count() {
        let s = s_of(columns.value(column).number(), s_max);
        let _ = writeln!(out, "G1 X{cell:.3} F{speed} S{s}");
        let _ = writeln!(out, "G1 Y{cell:.3}");
        let _ = writeln!(out, "G1 X-{cell:.3}");
        let _ = writeln!(out, "G1 Y-{cell:.3}");
        if column + 1 < columns.count() {
            let _ = writeln!(out, "G0 X{:.3}", cell + gap);
        }
    }
    out.push_str("M5\nS0\nG90\n");
    Ok(out)
}

#[cfg(test)]
#[path = "job_write_ramp_tests.rs"]
mod tests;
