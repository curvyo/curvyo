//! The tool-change description at the editor (`specs/3q0n` slice 7, ADR 5r7c, bnmk): the job
//! written from the page's description, the plan the guide runs from, and the one string table
//! of the guide's rows (S7-C11, C15, C18). The only mapping from `curvyo-cnc-core`'s steps to the
//! connector's rows is `row_of`, one exhaustive `match`.

use curvyo_cnc_core::{
    ChangeSetup, CncJob, GcodeHeader, HoldKind, MachineTravel, Measure, Occasion, OutputFormat,
    Rpm, SetupError, SetupWrite, StepKind, StockTop, WorkXy, sequence, write_gcode_setup,
};
use curvyo_connector_core::Millimetres;
use curvyo_connector_core::change_guide::{
    ChangePlan, Failure, GuideView, MeasureKind, MeasurePlan, PlannedChange, PlannedHold, Row,
};
use serde::Serialize;

use super::CncPage;

/// The job text written from a description and the plan to send with it.
#[derive(Debug, Clone)]
pub(in crate::session) struct ChangeWritten {
    /// The file's text.
    pub text: String,
    /// The plan for the connector's guide.
    pub plan: ChangePlan,
    /// Per move of the job, the line of `text` that writes it.
    pub move_lines: Vec<usize>,
}

/// The stock's top in work coordinates, for scenario D.
pub(super) fn stock_top(page: &CncPage) -> Option<StockTop> {
    let stock = page.stock.as_deref()?;
    let (min, max) = stock.region.bounds();
    Some(StockTop {
        min: WorkXy::new(min.x, min.y)?,
        max: WorkXy::new(max.x, max.y)?,
    })
}

/// The description of `page` when its dialect writes one and it holds together.
///
/// # Errors
/// The first [`SetupError`] of its check against the machine's travel and the page's stock;
/// no job file is written from a description that fails (S7-C4).
pub(in crate::session) fn checked<'a>(
    page: &'a CncPage,
    travel: &MachineTravel,
) -> Result<Option<&'a ChangeSetup>, SetupError> {
    let v = &page.copy.values;
    // A changer replaces the manual description (slice 9).
    let Some(setup) = v.change_setup.as_ref().filter(|_| v.changer.is_none()) else {
        return Ok(None);
    };
    if !v.output_format.uses_change_setup() {
        return Ok(None);
    }
    setup.check(travel, stock_top(page).as_ref())?;
    Ok(Some(setup))
}

/// The job of `page` written from its description, `None` without a usable one.
pub(in crate::session) fn written(
    page: &CncPage,
    travel: &MachineTravel,
    job: &CncJob,
    header: &GcodeHeader<'_>,
    format: OutputFormat,
    rpm: Rpm,
) -> Option<ChangeWritten> {
    let setup = checked(page, travel).ok().flatten()?;
    let stock = stock_top(page);
    let out = write_gcode_setup(job, header, setup, stock.as_ref(), format, rpm);
    Some(ChangeWritten {
        plan: plan_of(setup, stock.as_ref(), &out),
        move_lines: out.move_lines,
        text: out.text,
    })
}

/// The row a step is, `None` for a step that writes lines and no row. Exhaustive: a new step
/// kind must say what it is here.
pub(super) fn row_of_step(kind: &StepKind) -> Option<Row> {
    match kind {
        StepKind::Stopped => Some(Row::Stopped),
        StepKind::ZAtSafe => Some(Row::ZSafe),
        StepKind::AtChangePosition => Some(Row::AtChangePosition),
        StepKind::ProbeTouched => Some(Row::ProbeTouched),
        StepKind::WorkZSet => Some(Row::ZSet),
        StepKind::LengthStored { .. } => Some(Row::LengthStored),
        StepKind::SpindleIsOff => Some(Row::SpindleOff),
        StepKind::MotorsHeld => Some(Row::MotorsHeld),
        StepKind::ToolIn => Some(Row::ToolIn),
        StepKind::ClipOn => Some(Row::ClipOn),
        StepKind::PlateInPlace => Some(Row::PlateInPlace),
        StepKind::ZIsSet => Some(Row::ZIsSet),
        StepKind::MeasureTool => Some(Row::Measure),
        StepKind::ClipOff => Some(Row::ClipOff),
        StepKind::Release => Some(Row::Release),
        StepKind::SpindleOff
        | StepKind::SpinDown(_)
        | StepKind::RetractSafe
        | StepKind::ToChangeAt(_)
        | StepKind::Hold(_)
        | StepKind::Approach(_)
        | StepKind::Probe(_)
        | StepKind::SetWorkZ(_)
        | StepKind::SpindleOn
        | StepKind::SpinUp
        | StepKind::Return => None,
    }
}

/// The plan of the written file: its holds' lines, their rows and the measuring lines.
pub(in crate::session) fn plan_of(
    setup: &ChangeSetup,
    stock: Option<&StockTop>,
    written: &SetupWrite,
) -> ChangePlan {
    let change = sequence(setup, Occasion::Change, stock);
    let reference = sequence(setup, Occasion::Reference, stock);
    let kind = match setup.measure {
        Measure::None => None,
        Measure::Plate { thickness, .. } => Some(MeasureKind::Plate {
            thickness_mm: Millimetres(thickness.get()),
        }),
        Measure::Sensor { .. } => Some(MeasureKind::Sensor),
        Measure::OnStock { thickness, .. } => Some(MeasureKind::OnStock {
            thickness_mm: Millimetres(thickness.get()),
        }),
    };
    let mut changes: Vec<PlannedChange> = Vec::new();
    for hold in &written.holds {
        let is_reference = hold.kind == HoldKind::Reference;
        if hold.index == 0 {
            changes.push(PlannedChange {
                tool: u32::try_from(hold.tool).unwrap_or(u32::MAX),
                reference: is_reference,
                change_at: setup
                    .change_at
                    .filter(|_| !is_reference)
                    .map(|p| [Millimetres(p.x()), Millimetres(p.y())]),
                holds: Vec::new(),
                measure: None,
            });
        }
        let Some(planned) = changes.last_mut() else {
            continue;
        };
        let seq = if is_reference { &reference } else { &change };
        planned.holds.push(PlannedHold {
            line: hold.line,
            rows: seq
                .rows_of_hold(hold.index)
                .iter()
                .filter_map(|s| row_of_step(&s.kind))
                .collect(),
        });
        if let (Some(range), Some(kind)) = (&hold.measure, kind) {
            planned.measure = Some(MeasurePlan {
                first: *range.start(),
                last: *range.end(),
                kind,
            });
        }
    }
    ChangePlan {
        safe_z: Millimetres(setup.safe_z.get()),
        changes,
    }
}

/// The label of a row (`ux-notes.md` 11.5), the one table of the guide, the Play bar's line and
/// the Tool change pane.
#[must_use]
pub fn row_label(row: Row) -> &'static str {
    match row {
        Row::Stopped => "Stopped",
        Row::ZSafe => "Z at safe height",
        Row::AtChangePosition => "At change position",
        Row::ProbeTouched => "Probe touched",
        Row::ZSet => "Work Z set",
        Row::LengthStored => "Length stored",
        Row::SpindleOff => "Spindle is off",
        Row::MotorsHeld => "Motors are held",
        Row::ToolIn => "Tool is in",
        Row::ClipOn => "Probe clip is on the tool",
        Row::PlateInPlace => "Plate is in place",
        Row::ZIsSet => "Z is set",
        Row::Measure => "Measure the tool",
        Row::ClipOff => "Probe clip is off",
        Row::Release => "Release",
        Row::AtPocketOut => "At the old tool's pocket",
        Row::ToolOutOfHolder => "Tool is out of the holder",
        Row::AtPocketIn => "At the new tool's pocket",
        Row::ToolInHolder => "Tool is in the holder",
    }
}

/// The failure's words: what happened and what to do (`ux-notes.md` 11.7); one per code (S9-C20).
#[must_use]
pub fn failure_text(failure: &Failure) -> [String; 2] {
    match failure {
        Failure::ProbeNoContact { text } => [
            "Probe did not touch.".to_owned(),
            format!("{text} Check the clip and the plate, then Retry probe or Stop."),
        ],
        Failure::ProbeClosed => [
            "Probe is already closed.".to_owned(),
            "Open the probe, then Measure again.".to_owned(),
        ],
        Failure::NoReference => [
            "The reference tool was not measured.".to_owned(),
            "Stop, then start the job again.".to_owned(),
        ],
        Failure::SensorNotTriggered { text, at } => [
            format!(
                "Sensor not triggered at X {:.3} Y {:.3}. Jog to check the sensor, then Retry or Stop.",
                at[0].0, at[1].0
            ),
            text.clone(),
        ],
        Failure::PocketEmpty { tool } => [
            format!("Pocket T{tool} is empty. Put the tool in the pocket, then Retry or Stop"),
            String::new(),
        ],
        Failure::ToolNotReleased => [
            "The old tool did not leave the spindle. Do not resume. Check the drawbar, then Stop"
                .to_owned(),
            String::new(),
        ],
        Failure::ChangerStopped { text } => [
            "The tool changer stopped. Check the changer, then Stop.".to_owned(),
            text.clone(),
        ],
        Failure::LengthNotStored => [
            "The length was not stored.".to_owned(),
            "The controller's offset differs from the one sent. Stop and check the controller."
                .to_owned(),
        ],
    }
}

/// The Play bar's tool line for `view` among `of` changes: "Tool change 1 of 2 · T1 → T2: Stopped ·
/// Z at safe height · ..." with the step labels of the guide in the same order (S7-C18).
#[must_use]
pub fn play_line(view: &GuideView, of: usize, from_tool: Option<u32>) -> String {
    let steps: Vec<&str> = view.rows.iter().map(|r| row_label(r.row)).collect();
    let tools = match (from_tool, view.reference) {
        (_, true) => format!("Reference tool · T{}", view.tool),
        (Some(from), false) => format!("T{from} → T{}", view.tool),
        (None, false) => format!("T{}", view.tool),
    };
    format!(
        "Tool change {} of {of} · {tools}: {}",
        view.change + 1,
        steps.join(" · ")
    )
}

/// One row of the string table the frontend reads.
#[derive(Serialize)]
struct RowText {
    row: Row,
    label: &'static str,
    chip: &'static str,
}

/// The guide's string table as JSON: every row's label and chip.
#[must_use]
pub fn strings_json() -> String {
    use curvyo_connector_core::change_guide::Actor;
    const ALL: [Row; 19] = [
        Row::Stopped,
        Row::ZSafe,
        Row::AtChangePosition,
        Row::SpindleOff,
        Row::MotorsHeld,
        Row::ToolIn,
        Row::ClipOn,
        Row::PlateInPlace,
        Row::ZIsSet,
        Row::Measure,
        Row::ProbeTouched,
        Row::ZSet,
        Row::LengthStored,
        Row::ClipOff,
        Row::Release,
        Row::AtPocketOut,
        Row::ToolOutOfHolder,
        Row::AtPocketIn,
        Row::ToolInHolder,
    ];
    let rows: Vec<RowText> = ALL
        .into_iter()
        .map(|row| RowText {
            row,
            label: row_label(row),
            chip: match row.actor() {
                Actor::Automatic => "Automatic",
                Actor::You => "You",
            },
        })
        .collect();
    serde_json::to_string(&rows).unwrap_or_else(|_| "[]".to_owned())
}

/// The guide's string table for the bridge.
#[must_use]
pub fn tool_change_strings_json() -> String {
    strings_json()
}

/// The failure of a status as JSON, as its two lines; `[]` when it does not read.
#[must_use]
pub fn tool_change_failure_json(failure_json: &str) -> String {
    serde_json::from_str::<Failure>(failure_json)
        .map(|f| failure_text(&f))
        .ok()
        .and_then(|lines| serde_json::to_string(&lines).ok())
        .unwrap_or_else(|| "[]".to_owned())
}

/// The Play bar's tool line of a view as JSON; empty when it does not read.
#[must_use]
pub fn tool_change_play_line(view_json: &str, of: u32, from_tool: Option<u32>) -> String {
    serde_json::from_str::<GuideView>(view_json)
        .map(|v| play_line(&v, usize::try_from(of).unwrap_or(usize::MAX), from_tool))
        .unwrap_or_default()
}

impl super::super::Session {
    /// The machine's travel for the checks of `page`'s description: the controller's read
    /// `$130` to `$132` of its profile when they were read, else GRBL's negative space from the
    /// profile's work area and Z travel (ADR 5r7c decision 3).
    #[must_use]
    pub(in crate::session) fn cnc_travel(&self, page: &CncPage) -> MachineTravel {
        let v = &page.copy.values;
        let grbl = MachineTravel::grbl(v.work_area, v.z_travel);
        page.copy
            .id
            .as_deref()
            .map_or(grbl, |id| self.read_travel(id, grbl))
    }

    /// Why the active CNC page's description is refused, in words for the Output check; `None`
    /// when it holds together or there is none (S7-C4, S7-C7).
    #[must_use]
    pub fn cnc_change_refusal(&self) -> Option<String> {
        let page = self.active_cnc()?;
        let travel = self.cnc_travel(&page);
        let job = self.cnc_job(&page, super::job::CncBuild::Cached);
        if let Some(text) = super::changer::refusal(&page, &travel, &job.job) {
            return Some(text);
        }
        let error = checked(&page, &travel).err()?;
        Some(match &error {
            SetupError::Position { what, .. } => format!("{what}: {error}"),
            _ => error.to_string(),
        })
    }

    /// The rows of every change of the active CNC page's job, each Waiting; empty without a
    /// description.
    #[must_use]
    pub(in crate::session) fn cnc_change_views(&self) -> Vec<GuideView> {
        self.cnc_export()
            .and_then(|export| export.plan)
            .map(|plan| curvyo_connector_core::change_guide::offline(&plan))
            .unwrap_or_default()
    }

    /// The rows of every change of the active CNC page's job as JSON, each Waiting.
    #[must_use]
    pub fn cnc_change_views_json(&self) -> String {
        serde_json::to_string(&self.cnc_change_views()).unwrap_or_else(|_| "[]".to_owned())
    }
}
