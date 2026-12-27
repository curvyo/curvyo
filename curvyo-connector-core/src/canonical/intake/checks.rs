//! The intake's checks of what a family's controller cannot take: outputs and the change guide's
//! measuring scenarios (ADR fmbs, `specs/bkdk` S3j-C5, S3j-C6).

use machine_formats_core::gcode::canonical::{self, Family, Instruction};
use machine_formats_core::gcode::{MachineConfig, Measure};

use super::super::family::row;
use super::{Refused, change_lines, refused_at};

/// A family that takes no output word and no add-on marker yet (`LinuxCNC`, Smoothieware, Duet)
/// refuses the first one with its line (S2-C7, S3j-C6, S3j-C13, the sharper words of S1-C10, and
/// no marker becomes a comment there, Frage r4q1).
pub(super) fn check_no_outputs(parsed: &canonical::Parsed, family: Family) -> Result<(), Refused> {
    let row = row(family);
    if row.outputs {
        return Ok(());
    }
    let first = parsed
        .program
        .body
        .iter()
        .zip(&parsed.lines)
        .find(|(instruction, _)| {
            matches!(
                instruction,
                Instruction::Output { .. } | Instruction::Addon { .. }
            )
        });
    let (what, word, line) = match first {
        Some((Instruction::Output { word, .. }, &line)) => {
            ("outputs", format!("M{}", word.code()), line)
        }
        Some((Instruction::Addon { id, .. }, &line)) => {
            ("add-on switches", format!("(curvyo addon {id})"), line)
        }
        _ => return Ok(()),
    };
    let mut refused = refused_at(
        line,
        format!("Line {line}: {} takes no {what} yet", row.name),
    );
    if let Some(detail) = refused.detail.as_mut() {
        detail.word = word;
    }
    Err(refused)
}

/// The label the Set up tab shows for a way to learn a tool's length (scenarios B to D), or
/// `None` for the operator zeroing Z (scenario A), which needs no guide.
fn guide_scenario(measure: &Measure) -> Option<&'static str> {
    match measure {
        Measure::None => None,
        Measure::Plate { .. } => Some("Touch plate"),
        Measure::Sensor { .. } => Some("Tool length sensor"),
        Measure::PlateOnStock { .. } => Some("Plate on the workpiece"),
    }
}

/// A family with no change guide that refuses instead of ignoring (Smoothieware, Duet) cannot run
/// a described change that measures the tool (a plate or a sensor): the job is refused at its first tool change, never run without the measurement
/// (S3j-C5, Frage r4q1). A job with no change, or a config whose change is the operator's own
/// zeroing (scenario A), is not affected.
pub(super) fn check_guide(
    parsed: &canonical::Parsed,
    config: Option<&MachineConfig>,
    family: Family,
) -> Result<(), Refused> {
    let row = row(family);
    let scenario = config
        .filter(|_| {
            row.refuses_measuring_change && parsed.program.mode == canonical::JobMode::Spindle
        })
        .and_then(|c| c.spindle.as_ref()?.change.as_ref())
        .and_then(|change| guide_scenario(&change.measure));
    let (Some(scenario), Some(&line)) = (scenario, change_lines(parsed).first()) else {
        return Ok(());
    };
    let mut refused = refused_at(
        line,
        format!(
            "Line {line}: the {scenario} change is not for {} yet",
            row.name
        ),
    );
    if let Some(detail) = refused.detail.as_mut() {
        "M6".clone_into(&mut detail.word);
    }
    Err(refused)
}
