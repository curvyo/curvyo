//! The tool-change strategies of the GRBL family as typed steps (`specs/bkdk-canonical-machine-interface`
//! S1-C4, `specs/3q0n` slices 7, 9): the steps of [`crate::change_sequence`] and
//! [`crate::changer_sequence`] become the steps `machine-formats-core` writes, one block per
//! change. The writer never reads a description; it writes what these steps say.

use std::collections::BTreeMap;

use machine_formats_core::gcode::{
    Block, ChangePlan, DrawbarWord as FmWord, HoldKind, HoldText, Mm, Step,
};
use machine_formats_core::units::Seconds;

use crate::change_sequence::{Approach, Occasion, StepKind, sequence};
use crate::change_setup::{ChangeSetup, MachineZ, Scenario, StockTop};
use crate::changer_sequence::{ChangerStep, changer_sequence};
use crate::changer_setup::{ChangerSetup, DrawbarWord};
use crate::job_moves::CncJob;

/// The steps of a description's change to the run `run` (or its reference run).
fn described_block(
    setup: &ChangeSetup,
    stock: Option<&StockTop>,
    occasion: Occasion,
    run: &crate::tool_runs::ToolRun,
    old_tool: Option<usize>,
) -> Block {
    let scenario = setup.scenario();
    let clipped = matches!(scenario, Scenario::Plate | Scenario::PlateOnStock);
    let mut steps = Vec::new();
    for step in &sequence(setup, occasion, stock).steps {
        match &step.kind {
            StepKind::SpindleOff => steps.push(Step::SpindleOff),
            StepKind::SpinDown(s) => steps.push(Step::Dwell(Seconds(s.get()))),
            StepKind::RetractSafe => steps.push(Step::MachineZ(Mm(setup.safe_z.get()))),
            StepKind::ToChangeAt(at) => steps.push(Step::MachineXy(Mm(at.x()), Mm(at.y()))),
            StepKind::Hold(kind) => {
                let text = match kind {
                    HoldKind::Change => HoldText::ToolChange { clip: clipped },
                    HoldKind::Measure if scenario == Scenario::Sensor => HoldText::SetZAgain,
                    HoldKind::Measure => HoldText::RemoveClip,
                    HoldKind::Reference | HoldKind::ToolOut | HoldKind::ToolIn => {
                        HoldText::SetZAgain
                    }
                };
                steps.push(Step::Hold {
                    kind: *kind,
                    text,
                    measuring: *kind != HoldKind::Change || occasion == Occasion::Reference,
                });
            }
            StepKind::Approach(Approach::Machine { route, to }) => {
                for p in route.iter().chain(std::iter::once(to)) {
                    steps.push(Step::MachineXy(Mm(p.x()), Mm(p.y())));
                }
            }
            StepKind::Approach(Approach::Work(p)) => steps.push(Step::WorkXy(Mm(p.x()), Mm(p.y()))),
            StepKind::Probe(probe) => steps.push(Step::Probe {
                travel: Mm(probe.travel().as_mm()),
                feed: probe.feed(),
            }),
            StepKind::SetWorkZ(plate) => steps.push(Step::SetWorkZ(*plate)),
            StepKind::SpindleOn => steps.push(Step::SpindleOn),
            StepKind::SpinUp => steps.push(Step::SpinUp),
            StepKind::Return => steps.push(Step::Return),
            _ => {}
        }
    }
    Block {
        tool: run.number,
        name: run.tool.name(),
        old_tool,
        rpm: run.tool.rpm,
        reference: occasion == Occasion::Reference,
        steps,
    }
}

/// The plan of a description: a reference run for a sensor, then a block per change.
#[must_use]
pub fn described(job: &CncJob, setup: &ChangeSetup, stock: Option<&StockTop>) -> ChangePlan {
    let reference = (setup.scenario() == Scenario::Sensor)
        .then(|| job.runs.first())
        .flatten()
        .map(|run| described_block(setup, stock, Occasion::Reference, run, None));
    let blocks = job
        .runs
        .iter()
        .enumerate()
        .skip(1)
        .map(|(i, run)| {
            described_block(
                setup,
                stock,
                Occasion::Change,
                run,
                Some(job.runs[i - 1].number),
            )
        })
        .collect();
    ChangePlan {
        reference,
        changes: blocks,
    }
}

/// The plan of a changer: the sensor's reference run, then a block per change through the
/// magazine, its safe Z raised where the maker raised it (S9-C4).
#[must_use]
pub fn changer(
    job: &CncJob,
    changer: &ChangerSetup,
    stock: Option<&StockTop>,
    raised: &BTreeMap<usize, MachineZ>,
    z_top: f64,
) -> ChangePlan {
    let sensor = changer.as_sensor_setup();
    let reference = job
        .runs
        .first()
        .map(|run| described_block(&sensor, stock, Occasion::Reference, run, None));
    let blocks = job
        .runs
        .iter()
        .enumerate()
        .skip(1)
        .map(|(i, run)| {
            changer_block(
                changer,
                &job.runs[i - 1],
                run,
                raised.get(&(i - 1)).copied(),
                z_top,
            )
        })
        .collect();
    ChangePlan {
        reference,
        changes: blocks,
    }
}

/// The steps of the change from `old`'s tool to `run`'s through `base`.
fn formats_word(word: DrawbarWord) -> FmWord {
    match word {
        DrawbarWord::Mist => FmWord::M7,
        DrawbarWord::Flood => FmWord::M8,
    }
}

fn changer_block(
    base: &ChangerSetup,
    old: &crate::tool_runs::ToolRun,
    run: &crate::tool_runs::ToolRun,
    raised: Option<MachineZ>,
    z_top: f64,
) -> Block {
    let mut block = Block {
        tool: run.number,
        name: run.tool.name(),
        old_tool: Some(old.number),
        rpm: run.tool.rpm,
        reference: false,
        steps: Vec::new(),
    };
    // The writer's own limit: a raise above the Z travel's top is written at the top.
    let local = raised
        .and_then(|z| base.raised_safe_z(z, MachineZ::new(z_top)?))
        .map(|z| base.with_safe_z(z));
    let changer = local.as_ref().unwrap_or(base);
    let pocket = |r: &crate::tool_runs::ToolRun| changer.pocket_of(u32::try_from(r.number).ok()?);
    let (Some((_, from)), Some((_, to))) = (pocket(old), pocket(run)) else {
        // invariant: the writer's entry checked every tool has a pocket
        return block;
    };
    for step in &changer_sequence(changer, *from, *to).steps {
        match step {
            ChangerStep::SpindleOff => block.steps.push(Step::SpindleOff),
            ChangerStep::SpinDown(s) => block.steps.push(Step::Dwell(Seconds(s.get()))),
            ChangerStep::RetractSafe => block.steps.push(Step::MachineZ(Mm(changer.safe_z.get()))),
            ChangerStep::ToPocket(p) => block
                .steps
                .push(Step::MachineXy(Mm(p.at.x()), Mm(p.at.y()))),
            ChangerStep::PickHeight(p) => block.steps.push(Step::MachineZ(Mm(p.pick_z.get()))),
            ChangerStep::DrawbarOpen(d) => block.steps.push(Step::DrawbarOpen {
                word: formats_word(d.word),
                dwell: Seconds(d.dwell.get()),
            }),
            ChangerStep::DrawbarClose(d) => block.steps.push(Step::DrawbarClose {
                dwell: Seconds(d.dwell.get()),
            }),
            ChangerStep::Hold(kind) => block.steps.push(Step::Hold {
                kind: *kind,
                text: match kind {
                    HoldKind::ToolOut => HoldText::ToolOut,
                    HoldKind::ToolIn => HoldText::ToolIn,
                    _ => HoldText::SetZAgain,
                },
                measuring: *kind == HoldKind::Measure,
            }),
            ChangerStep::ToSensor { route, to } => {
                for p in route.iter().chain(std::iter::once(to)) {
                    block.steps.push(Step::MachineXy(Mm(p.x()), Mm(p.y())));
                }
            }
            ChangerStep::Probe(probe) => block.steps.push(Step::Probe {
                travel: Mm(probe.travel().as_mm()),
                feed: probe.feed(),
            }),
            ChangerStep::BackAlongRoute(route) => {
                for p in route {
                    block.steps.push(Step::MachineXy(Mm(p.x()), Mm(p.y())));
                }
            }
            ChangerStep::SpindleOn => block.steps.push(Step::SpindleOn),
            ChangerStep::SpinUp => block.steps.push(Step::SpinUp),
            ChangerStep::Return => block.steps.push(Step::Return),
            _ => {}
        }
    }
    block
}
