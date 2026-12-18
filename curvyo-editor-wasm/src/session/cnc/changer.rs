//! The tool changer at the editor (`specs/3q0n` slice 9, ADR qyhc): the job written through the
//! magazine, the plan the guide runs from, and the words of the refusals. The only mapping from
//! `curvyo-cnc-core`'s changer steps to the connector's rows is `row_of`, one exhaustive `match`.

use std::collections::BTreeMap;

use curvyo_cnc_core::{
    ChangerPath, ChangerSequence, ChangerSetup, ChangerStep, CncJob, GcodeHeader, HoldKind,
    MachineTravel, MachineZ, Occasion, OutputFormat, Rpm, SetupWrite, StockTop, changer_sequence,
    sequence, write_gcode_changer_within,
};
use curvyo_connector_core::Millimetres;
use curvyo_connector_core::change_guide::{
    ChangePlan, MeasureKind, MeasurePlan, PlannedChange, PlannedHold, Row,
};

use super::CncPage;
use super::tool_change::ChangeWritten;

/// The tool numbers of the job's runs, in order.
fn tools(job: &CncJob) -> Vec<u32> {
    job.runs
        .iter()
        .map(|r| u32::try_from(r.number).unwrap_or(u32::MAX))
        .collect()
}

/// The changer of `page` when its dialect can use it.
pub(in crate::session) fn of(page: &CncPage) -> Option<&ChangerSetup> {
    page.copy.values.changer.as_deref()
}

/// Why the page's changer is refused, in words for the Output check; `None` when it holds
/// together or there is none. Nothing is written from a changer that is refused (S9-C1).
pub(in crate::session) fn refusal(
    page: &CncPage,
    travel: &MachineTravel,
    job: &CncJob,
) -> Option<String> {
    let changer = of(page)?;
    let format = page.copy.values.output_format;
    let unsupported = match changer.path {
        ChangerPath::ControllerMacro if !format.has_controller_changer() => {
            Some("The controller's changer macro needs grblHAL.")
        }
        ChangerPath::Written if !format.uses_change_setup() => {
            Some("Curvyo writes the changer's moves for GRBL and grblHAL only.")
        }
        ChangerPath::ControllerMacro | ChangerPath::Written => None,
    };
    if let Some(words) = unsupported {
        return Some(words.to_owned());
    }
    changer
        .check(travel)
        .and_then(|()| match changer.path {
            ChangerPath::Written => changer.check_tools(&tools(job)),
            ChangerPath::ControllerMacro => Ok(()),
        })
        .err()
        .map(|e| e.to_string())
}

/// The job of `page` written through its changer on the written moves, `None` without a usable
/// changer or on the controller's macro (whose `T<n> M6` is the plain job text).
pub(in crate::session) fn written(
    page: &CncPage,
    travel: &MachineTravel,
    job: &CncJob,
    header: &GcodeHeader<'_>,
    raised: &BTreeMap<usize, MachineZ>,
    format: OutputFormat,
    rpm: Rpm,
) -> Option<ChangeWritten> {
    let changer = of(page).filter(|c| c.path == ChangerPath::Written)?;
    if refusal(page, travel, job).is_some() {
        return None;
    }
    let out = write_gcode_changer_within(
        job,
        header,
        changer,
        None,
        (raised, travel.max[2]),
        format,
        rpm,
    )
    .ok()?;
    Some(ChangeWritten {
        plan: plan_of(changer, &tools(job), &out, raised),
        move_lines: out.move_lines,
        text: out.text,
    })
}

/// The row a changer step is, `None` for a step that writes lines and no row. Exhaustive.
fn row_of(step: &ChangerStep) -> Option<Row> {
    match step {
        ChangerStep::Stopped => Some(Row::Stopped),
        ChangerStep::AtPocketOut => Some(Row::AtPocketOut),
        ChangerStep::ToolOutOfHolder => Some(Row::ToolOutOfHolder),
        ChangerStep::AtPocketIn => Some(Row::AtPocketIn),
        ChangerStep::ToolInHolder => Some(Row::ToolInHolder),
        ChangerStep::ProbeTouched => Some(Row::ProbeTouched),
        ChangerStep::LengthStored => Some(Row::LengthStored),
        ChangerStep::Release => Some(Row::Release),
        ChangerStep::SpindleOff
        | ChangerStep::SpinDown(_)
        | ChangerStep::RetractSafe
        | ChangerStep::ToPocket(_)
        | ChangerStep::PickHeight(_)
        | ChangerStep::DrawbarOpen(_)
        | ChangerStep::DrawbarClose(_)
        | ChangerStep::Hold(_)
        | ChangerStep::ToSensor { .. }
        | ChangerStep::Probe(_)
        | ChangerStep::BackAlongRoute(_)
        | ChangerStep::SpindleOn
        | ChangerStep::SpinUp
        | ChangerStep::Return => None,
    }
}

fn rows_of(seq: &ChangerSequence, hold: usize) -> Vec<Row> {
    seq.rows_of_hold(hold)
        .into_iter()
        .filter_map(row_of)
        .collect()
}

fn mm(p: curvyo_cnc_core::MachineXy) -> [Millimetres; 2] {
    [Millimetres(p.x()), Millimetres(p.y())]
}

/// The plan of the written file: the reference run of the first tool, then for each change its
/// three holds (tool out, tool in, measure) with their rows and the measuring lines.
pub(in crate::session) fn plan_of(
    changer: &ChangerSetup,
    runs: &[u32],
    written: &SetupWrite,
    raised: &BTreeMap<usize, MachineZ>,
) -> ChangePlan {
    let sensor = changer.as_sensor_setup();
    let stock: Option<&StockTop> = None;
    let reference = sequence(&sensor, Occasion::Reference, stock);
    let mut planned: Vec<PlannedChange> = Vec::new();
    let mut previous = runs.first().copied().unwrap_or(0);
    for hold in &written.holds {
        let tool = u32::try_from(hold.tool).unwrap_or(u32::MAX);
        if hold.kind == HoldKind::Reference {
            let on_sensor = reference
                .rows_of_hold(0)
                .iter()
                .filter_map(|s| super::tool_change::row_of_step(&s.kind))
                .collect();
            planned.push(PlannedChange {
                tool,
                reference: true,
                change_at: None,
                holds: vec![PlannedHold {
                    line: hold.line,
                    rows: on_sensor,
                }],
                measure: hold.measure.as_ref().map(|r| MeasurePlan {
                    first: *r.start(),
                    last: *r.end(),
                    kind: MeasureKind::Sensor,
                }),
            });
            continue;
        }
        let (Some((_, old)), Some((_, new))) =
            (changer.pocket_of(previous), changer.pocket_of(tool))
        else {
            continue;
        };
        if hold.index == 0 {
            planned.push(PlannedChange {
                tool,
                reference: false,
                change_at: None,
                holds: Vec::new(),
                measure: None,
            });
        }
        let seq = changer_sequence(changer, *old, *new);
        let Some(planned) = planned.last_mut() else {
            continue;
        };
        planned.holds.push(PlannedHold {
            line: hold.line,
            rows: rows_of(&seq, hold.index),
        });
        if let Some(range) = &hold.measure {
            planned.measure = Some(MeasurePlan {
                first: *range.start(),
                last: *range.end(),
                kind: MeasureKind::ChangerSensor {
                    out: mm(old.at),
                    into: mm(new.at),
                    sensor: mm(changer.sensor.at),
                },
            });
        }
        if hold.kind == HoldKind::Measure {
            previous = tool;
        }
    }
    ChangePlan {
        // A retry goes to the highest safe Z any change was written at.
        safe_z: Millimetres(
            raised
                .values()
                .map(|z| z.get())
                .fold(changer.safe_z.get(), f64::max),
        ),
        changes: planned,
    }
}
