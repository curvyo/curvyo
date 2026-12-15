//! `curvyoctl settings calibrate` (S11-C11, ADR p4a3 decision 6): the proposal of the panel's
//! Calibrate step for one axis, from `curvyo-library-core`'s one `correct`, printed; written only
//! with `--write`, as the same `WriteSettings` with `base` and `reason: calibration`.

use std::fmt::Write as _;

use curvyo_connector_core::{SettingKey, SettingWrite, WriteReason, WriteValue};
use curvyo_library_core::{
    Correction, LengthMm, MeasureError, Measurement, Outcome, StepsPerMm, correct, percent_text,
    second_entry, steps_text,
};

use crate::connect::Owner;
use crate::error::CtlError;
use crate::settings::{read, send};

/// What `settings calibrate` takes.
#[derive(Debug, Clone, PartialEq)]
pub struct CalibrateArgs {
    /// X, Y or Z.
    pub axis: char,
    /// The length the head was told to move, mm.
    pub commanded: f64,
    /// The length the maker measured, mm.
    pub measured: f64,
    /// The second measurement of a correction above 5 %, mm.
    pub again: Option<f64>,
    /// Send the correction.
    pub write: bool,
}

impl CalibrateArgs {
    /// The key of the axis: `$100` to `$102`.
    #[must_use]
    pub fn key(&self) -> SettingKey {
        SettingKey::of(match self.axis {
            'X' => 100,
            'Y' => 101,
            _ => 102,
        })
    }
}

fn measure_error(e: MeasureError) -> CtlError {
    CtlError::refused(e.to_string())
}

/// The lines of one proposal (golden): key and name, old, new, percent.
fn proposal_text(args: &CalibrateArgs, p: &Correction) -> String {
    let (old, new) = p.steps().unwrap_or_default();
    let percent = p.percent();
    let mut text = format!(
        "{} {} steps per mm\nold     {}\nnew     {}\nchange  {}\n",
        args.key(),
        args.axis,
        steps_text(old),
        steps_text(new),
        percent_text(percent),
    );
    if p.far {
        let _ = writeln!(
            text,
            "{:.3} mm is far from what was commanded ({:.3} mm).",
            p.measured.0, p.commanded.0
        );
    }
    text
}

/// Prints the proposal and, with `--write`, sends it.
pub(crate) fn run(
    owner: &mut Owner,
    args: &CalibrateArgs,
) -> Result<(String, Option<CtlError>), CtlError> {
    let table = read(owner)?;
    let key = args.key();
    let old = table
        .get(&key)
        .ok_or_else(|| CtlError::refused(format!("{} does not list {key}", owner.entry.name)))?;
    let number = old
        .number()
        .ok_or_else(|| CtlError::refused(format!("{key} is not a number")))?;
    let measurement = |measured: f64| {
        Measurement::typed_steps(
            StepsPerMm(number),
            LengthMm(args.commanded),
            LengthMm(measured),
        )
    };
    let mut proposal = match correct(&measurement(args.measured)).map_err(measure_error)? {
        Outcome::WithinTolerance { .. } => {
            return Ok(("Within tolerance, no change proposed\n".to_owned(), None));
        }
        Outcome::Propose(p) => p,
    };
    let mut text = proposal_text(args, &proposal);
    if proposal.needs_second_entry {
        let agreed = args
            .again
            .map(|again| second_entry(&proposal, &measurement(again)));
        match agreed {
            Some(Ok(p)) => proposal = p,
            Some(Err(e)) => return Ok((text, Some(CtlError::refused(e.to_string())))),
            None => {
                text.push_str("Over 5 %: measure a second time and pass --again <mm>.\n");
                let failure = args.write.then(|| CtlError::refused("not written"));
                return Ok((text, failure));
            }
        }
    }
    if !args.write {
        return Ok((text, None));
    }
    let (_, new) = proposal
        .steps()
        .ok_or_else(|| CtlError::refused("not a steps proposal"))?;
    let value = WriteValue::new(&steps_text(new))
        .map_err(|_| CtlError::refused("the proposal is not a number"))?;
    let row = SettingWrite {
        key,
        value,
        base: Some(old.clone()),
    };
    let (written, failure) = send(
        owner,
        vec![row],
        &[],
        Some(WriteReason::calibration_of(args.measured)),
        None,
    )?;
    text.push_str(&written);
    Ok((text, failure))
}
