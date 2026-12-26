//! The typed steps of a described tool change or of the changer, made from the spindle section of
//! the machine config (`specs/bkdk-canonical-machine-interface` S1b-C10, ADR x7wr decision 5).
//!
//! The step order is the one `curvyo-cnc-core`'s `change_sequence` and `changer_sequence` give
//! the app's Export. These are two copies: the round-trip test of `curvyo-cnc-core` compares the
//! bytes they write (S1b-C20) and skips a job the connector cannot know the numbers of (see
//! `tests/support/round_trip.rs`), so a change to one needs the other by hand (a debt, plan.md).

use crate::gcode::{
    Block, ChangeDescription, ChangePlan, Changer, ChangerPath, Coord, Dialect, DrawbarWord,
    HoldKind, HoldText, Measure, Pocket, SpindleSection, Step, ToolRun, Xy,
};
use crate::units::ProbeFeedMmMin;

/// Why a plan cannot be made: the run (by index in the job's runs) that needs it, and the words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PlanError {
    /// The index of the run whose change cannot be written; `None` for the whole job.
    pub run: Option<usize>,
    /// The sentence, after `Line n: `.
    pub text: String,
}

fn xy(p: Xy) -> Step {
    Step::MachineXy(p.x.get(), p.y.get())
}

fn probe(travel: Coord, feed: ProbeFeedMmMin) -> Option<Step> {
    (travel.get() > 0.0).then(|| Step::Probe {
        travel: travel.get(),
        feed,
    })
}

/// The plan of `section` for a job of `runs` written in `dialect`: the changer's, else the
/// description's (only when there is no changer), else none (the dialect's own change).
///
/// # Errors
/// [`PlanError`] for what the app's Export refuses too: a changer the dialect cannot use, a tool
/// with no pocket, a plate on the workpiece with no touch point.
pub(super) fn plan(
    section: &SpindleSection,
    dialect: Dialect,
    runs: &[ToolRun],
) -> Result<Option<ChangePlan>, PlanError> {
    if let Some(changer) = &section.changer {
        match changer.path {
            ChangerPath::ControllerMacro if !dialect.has_controller_changer() => {
                return Err(PlanError {
                    run: None,
                    text: "the controller's changer macro needs grblHAL".to_owned(),
                });
            }
            ChangerPath::Written if !dialect.uses_change_setup() => {
                return Err(PlanError {
                    run: None,
                    text: "the changer's written moves are for GRBL and grblHAL only".to_owned(),
                });
            }
            ChangerPath::Written => return changer_plan(changer, runs).map(Some),
            // the controller runs `T<n> M6` itself: a description is not written whenever a
            // changer exists, as in the app's Export
            ChangerPath::ControllerMacro => return Ok(None),
        }
    }
    match &section.change {
        Some(change) if dialect.uses_change_setup() => described_plan(change, runs).map(Some),
        _ => Ok(None),
    }
}

/// The steps of one change under a description, or of the sensor's reference run.
fn described_block(
    change: &ChangeDescription,
    run: &ToolRun,
    old_tool: Option<usize>,
    reference: bool,
) -> Result<Block, PlanError> {
    let safe = change.safe_z_mm.get();
    let mut steps = Vec::new();
    let travel = probe(change.max_probe_travel_mm, change.probe_feed_mm_min);
    let approach = |steps: &mut Vec<Step>| -> Result<(), PlanError> {
        match &change.measure {
            Measure::None => {}
            Measure::Plate { at_mm, .. } | Measure::Sensor { at_mm, .. } => {
                steps.extend(change.route_mm.iter().copied().map(xy));
                steps.push(xy(*at_mm));
            }
            Measure::PlateOnStock { at_mm, .. } => {
                // the stock's centre is job data the connector never gets; a guessed touch point
                // would put the probe over nothing
                let at = at_mm.ok_or_else(|| PlanError {
                    run: Some(0),
                    text: "a plate on the workpiece needs its touch point in the machine config"
                        .to_owned(),
                })?;
                steps.push(Step::WorkXy(at.x.get(), at.y.get()));
            }
        }
        Ok(())
    };
    if reference {
        steps.push(Step::MachineZ(safe));
        approach(&mut steps)?;
        steps.extend(travel);
        steps.push(Step::MachineZ(safe));
        steps.push(Step::Hold {
            kind: HoldKind::Reference,
            text: HoldText::SetZAgain,
            measuring: true,
        });
        return Ok(block(run, old_tool, true, steps));
    }
    let (clipped, plate) = match &change.measure {
        Measure::Plate { thickness_mm, .. } | Measure::PlateOnStock { thickness_mm, .. } => {
            (true, Some(*thickness_mm))
        }
        Measure::None | Measure::Sensor { .. } => (false, None),
    };
    steps.push(Step::SpindleOff);
    steps.push(Step::Dwell(change.spin_down_s.get()));
    steps.push(Step::MachineZ(safe));
    if let Some(at) = change.change_at_mm {
        steps.push(xy(at));
    }
    steps.push(Step::Hold {
        kind: HoldKind::Change,
        text: HoldText::ToolChange { clip: clipped },
        measuring: false,
    });
    if !matches!(change.measure, Measure::None) {
        approach(&mut steps)?;
        steps.extend(travel);
        steps.extend(plate.map(Step::SetWorkZ));
        steps.push(Step::MachineZ(safe));
        steps.push(Step::Hold {
            kind: HoldKind::Measure,
            text: if matches!(change.measure, Measure::Sensor { .. }) {
                HoldText::SetZAgain
            } else {
                HoldText::RemoveClip
            },
            measuring: true,
        });
    }
    steps.extend([Step::SpindleOn, Step::SpinUp, Step::Return]);
    Ok(block(run, old_tool, false, steps))
}

fn block(run: &ToolRun, old_tool: Option<usize>, reference: bool, steps: Vec<Step>) -> Block {
    Block {
        tool: run.number,
        name: run.tool.name.clone(),
        old_tool,
        rpm: run.tool.rpm,
        reference,
        steps,
    }
}

/// A reference run for a sensor, then a block per change.
fn described_plan(change: &ChangeDescription, runs: &[ToolRun]) -> Result<ChangePlan, PlanError> {
    let reference = match (&change.measure, runs.first()) {
        (Measure::Sensor { .. }, Some(first)) => Some(described_block(change, first, None, true)?),
        _ => None,
    };
    let changes = runs
        .iter()
        .enumerate()
        .skip(1)
        .map(|(i, run)| {
            described_block(change, run, Some(runs[i - 1].number), false).map_err(|mut e| {
                e.run = Some(i);
                e
            })
        })
        .collect::<Result<_, _>>()?;
    Ok(ChangePlan { reference, changes })
}

/// The pocket of tool `number`.
fn pocket_of(changer: &Changer, number: usize) -> Option<&Pocket> {
    let number = u32::try_from(number).ok()?;
    changer.pockets.iter().find(|p| p.tool == number)
}

/// The changer's plan: the sensor's reference run, then a block per change through the magazine.
fn changer_plan(changer: &Changer, runs: &[ToolRun]) -> Result<ChangePlan, PlanError> {
    if let Some((i, run)) = runs
        .iter()
        .enumerate()
        .find(|(_, r)| pocket_of(changer, r.number).is_none())
    {
        return Err(PlanError {
            run: Some(i),
            text: format!("T{} is in no pocket of the magazine", run.number),
        });
    }
    let sensor = ChangeDescription {
        safe_z_mm: changer.safe_z_mm,
        change_at_mm: None,
        spin_down_s: changer.spin_down_s,
        measure: Measure::Sensor {
            at_mm: changer.sensor.at_mm,
            top_z_mm: changer.sensor.top_z_mm,
        },
        probe_feed_mm_min: changer.probe_feed_mm_min,
        max_probe_travel_mm: changer.max_probe_travel_mm,
        route_mm: changer.route_mm.clone(),
    };
    let reference = runs
        .first()
        .map(|first| described_block(&sensor, first, None, true))
        .transpose()?;
    let per_change = runs
        .iter()
        .enumerate()
        .skip(1)
        .map(|(i, run)| changer_block(changer, &runs[i - 1], run))
        .collect();
    Ok(ChangePlan {
        reference,
        changes: per_change,
    })
}

/// The steps of the change from `old`'s tool (back to its pocket) to `run`'s (picked, then
/// measured on the sensor).
fn changer_block(changer: &Changer, old: &ToolRun, run: &ToolRun) -> Block {
    let safe = changer.safe_z_mm.get();
    let word = match changer.drawbar.word {
        DrawbarWord::M7 => "M7",
        DrawbarWord::M8 => "M8",
    };
    let dwell = changer.drawbar.dwell_s.get();
    // invariant: the caller found a pocket for every run
    let (Some(from), Some(to)) = (
        pocket_of(changer, old.number),
        pocket_of(changer, run.number),
    ) else {
        return block(run, Some(old.number), false, Vec::new());
    };
    let mut steps = vec![
        Step::SpindleOff,
        Step::Dwell(changer.spin_down_s.get()),
        Step::MachineZ(safe),
        xy(from.at_mm),
        Step::MachineZ(from.pick_z_mm.get()),
        Step::DrawbarOpen { word, dwell },
        Step::Hold {
            kind: HoldKind::ToolOut,
            text: HoldText::ToolOut,
            measuring: false,
        },
        Step::MachineZ(safe),
        xy(to.at_mm),
        Step::MachineZ(to.pick_z_mm.get()),
        Step::DrawbarClose { dwell },
        Step::Hold {
            kind: HoldKind::ToolIn,
            text: HoldText::ToolIn,
            measuring: false,
        },
        Step::MachineZ(safe),
    ];
    steps.extend(changer.route_mm.iter().copied().map(xy));
    steps.push(xy(changer.sensor.at_mm));
    steps.extend(probe(
        changer.max_probe_travel_mm,
        changer.probe_feed_mm_min,
    ));
    steps.push(Step::MachineZ(safe));
    steps.push(Step::Hold {
        kind: HoldKind::Measure,
        text: HoldText::SetZAgain,
        measuring: true,
    });
    steps.extend(changer.route_mm.iter().rev().copied().map(xy));
    steps.extend([Step::SpindleOn, Step::SpinUp, Step::Return]);
    block(run, Some(old.number), false, steps)
}
