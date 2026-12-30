//! The output group's view of the gate (`specs/0029` criteria 1 to 7, 10, 25, 38, 39; UX notes §6;
//! ADR 0064 §8, §10); the
//! shared fixtures in `curvyo-editor-wasm/tests/fixtures/output_view/` pin its JSON.

use curvyo_document_core::NodeId;
use curvyo_laser_core::job::{
    Cause, CheckText, Issue, Names, NumbersLine, RunFacts, Severity, Start, Targets, check_text,
    duration_text, estimate_text, extension, lengths_text, machine_line, numbers_text,
    read_output_settings, start_text,
};
use curvyo_laser_core::operations::Summary;
use serde::Serialize;

use super::super::Session;
use super::job_cache::PageJob;

/// The output group of the Operations tab of the active laser page (UX notes §6.3 to §6.6).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OutputGroupView {
    /// "Diode 10 W · GRBL", " · air assist" when on; "Machine profile damaged" (P30).
    pub machine: String,
    /// The Start pick; absent on a family page, which has none (ADR 0098 decision 3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<StartView>,
    /// The Reference marks row after the Start pick (`specs/x0k2-continue-job` criterion 35);
    /// absent on a family page.
    #[serde(rename = "referenceMarks", skip_serializing_if = "Option::is_none")]
    pub reference_marks: Option<super::reference_marks::ReferenceMarksView>,
    /// The Page points block (`specs/0140-laser-positioning` LP12); absent on a family page.
    #[serde(rename = "pagePoints", skip_serializing_if = "Option::is_none")]
    pub page_points: Option<super::page_points::PagePointsView>,
    /// The checks: blocks first, then warns; empty when there is none.
    pub checks: Vec<CheckView>,
    /// The total, `None` when nothing runs.
    pub total: Option<TotalView>,
    /// The Export button.
    pub export: ExportView,
    /// The Send to machine button; absent without a connector (`0125` S1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub send: Option<super::send::SendView>,
    /// Whether the page's Toolpath view is pressed.
    pub toolpath_view: bool,
    /// The Frame button (`specs/0118` 2b); absent on a plotter and an embroidery page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<super::frame::FrameView>,
    /// The Machine controls footer's control set (`specs/0161` criterion 95): `full` (all of
    /// `0118`), `cnc` (without Focus point and Set origin here) or `job` (Start / Resume, Pause
    /// and Stop on a plotter or embroidery page).
    pub controls: &'static str,
    /// The fabric line heading an embroidery page's group (`specs/0160` criterion 99): "Fabric:
    /// Knit (T-shirt). Cut-away stabiliser."; absent without a fabric. Not a check.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fabric: Option<String>,
    /// A CNC job's tools while it uses two or more (`specs/0161` criteria 73, 74, 76): Group by
    /// tool, the Tool order and the stick-out line; absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<crate::session::cnc::tool_order::ToolOrderView>,
    /// A CNC page's Raise over fixtures switch (`specs/3q0n` S15-C7): absent without a fixture.
    #[serde(rename = "raiseOver", skip_serializing_if = "Option::is_none")]
    pub raise_over: Option<bool>,
    /// The You rows the workholding adds to Start (S15-C6, S15-C10): "The toolpath enters Clamp
    /// 3." and "Fixtures not checked: no work offset is known."
    #[serde(rename = "youRows", skip_serializing_if = "Vec::is_empty")]
    pub you_rows: Vec<String>,
    /// An embroidery page's Trim over in mm (`specs/0160` criterion 111, `ux-notes.md` 23.6);
    /// absent on every other page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trim_over: Option<f64>,
    /// Plain lines under the machine line (`specs/0161` criterion 140: "Pocket 1: Plunge, 214
    /// holes, finish engagement at most 40 %"); absent when there are none. Not checks.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// The Start pick (criterion 38; UX P29; `specs/0118` W42, W43): one value of three, User origin
/// the fourth while a point is stored, no disabled state.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StartView {
    /// The stored value's spelling; `None` while it is damaged (no option checked).
    pub value: Option<&'static str>,
    /// Whether the stored value is one this build does not read (the check `StartDamaged`).
    pub damaged: bool,
    /// The options in order.
    pub options: Vec<StartOptionView>,
    /// The User origin row, while User origin is picked (`specs/0118` W43).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_origin: Option<super::user_origin::UserOriginView>,
    /// The point pick while Stored point is picked (`specs/0140` LP19, LP20).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub point: Option<super::start_point::StartPointView>,
    /// The Anchor row for the values that take one (LP21).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<super::start_point::AnchorView>,
}

/// One option of the Start pick.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StartOptionView {
    /// Its spelling, sent back by `set_start`.
    pub value: &'static str,
    /// Its words ("Home, then machine origin").
    pub label: &'static str,
}

/// One numbers line ("35 %, 6,000 mm/min, 1 ×, 0.25 mm"; "typed" after each typed number).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NumbersLineView {
    /// The line.
    pub text: String,
    /// The typed fields (`power`, `speed`, `passes`).
    pub typed: Vec<&'static str>,
}

/// What a check's button does (UX P15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CheckTargetView {
    /// The line has no button.
    None,
    /// Selects these items on the canvas.
    Items {
        /// The items.
        ids: Vec<NodeId>,
        /// The operation whose row unfolds too (the line of `specs/0123` criterion 48), if any.
        unfold: Option<NodeId>,
    },
    /// Selects these operations; one unfolds and scrolls its row.
    Operations {
        /// The operations.
        ids: Vec<NodeId>,
        /// The field of the unfolded row the line focuses (`dither`, `lowest_power`;
        /// `specs/0123` UX notes 4), `None` for the row itself.
        focus: Option<&'static str>,
    },
    /// Expands the Fixture jobs section and focuses its pick.
    FixturePick,
    /// Opens the Start pick.
    StartPick,
    /// Moves the play slider to a CNC job's move (`specs/0161` criterion 110).
    Move {
        /// The move.
        index: usize,
    },
}

/// One check line (criteria 4, 5; UX notes §6.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckView {
    /// `block` (`OctagonX`) or `warn` (`TriangleAlert`).
    pub severity: &'static str,
    /// The whole text.
    pub text: String,
    /// The text before the button.
    pub before: String,
    /// The button's words (a name or a count), empty when the line has no button.
    pub button: String,
    /// The text after the button.
    pub after: String,
    /// The count.
    pub count: usize,
    /// What the button does.
    pub target: CheckTargetView,
    /// A trailing text button that acts instead of navigating (`specs/qg91-machine-heads`
    /// criteria 19, 20: Scale power, Scale all); absent on every other line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<CheckActionView>,
}

/// The acting button of a check line: its words and the operations it acts on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckActionView {
    /// "Scale power" or "Scale all".
    pub label: &'static str,
    /// The operations it scales.
    pub operations: Vec<NodeId>,
}

/// The total (criterion 10; UX notes §6.5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TotalView {
    /// "About 9 min 51 s"; `None` where the format has no time (Design Space).
    pub time: Option<String>,
    /// "Runs 3 operations, 16 items." (the `0101` summary's words), `None` when no work
    /// operation runs (`0103` criterion 17, lead decision J7).
    pub runs: Option<RunsLineView>,
    /// "1 fixture job runs." (`0103` criterion 17), `None` when no fixture job runs.
    pub fixtures: Option<FixtureLineView>,
    /// "Burn 38.29 m · travel 2.26 m".
    pub lengths: String,
}

/// The work line of the total: "Runs 3 operations, 16 items.", its item count a button that
/// selects the running items (`specs/0101` criterion 17; `select_operation_items("running")`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunsLineView {
    /// The whole text.
    pub text: String,
    /// The text before the button: "Runs 3 operations, ".
    pub before: String,
    /// The button's words: "16 items".
    pub button: String,
    /// The text after the button: ".".
    pub after: String,
}

/// The fixture line of the total: "1 fixture job runs.", its count a button that selects the
/// fixtures of the running jobs (`specs/0103` criterion 17).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FixtureLineView {
    /// The whole text.
    pub text: String,
    /// The button's words: "1 fixture job", "2 fixture jobs".
    pub button: String,
    /// The text after the button: " runs." or " run.".
    pub after: String,
    /// The fixtures the button selects.
    pub ids: Vec<NodeId>,
}

/// The Export button (criteria 1, 4, 27).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportView {
    /// Whether it is enabled: no block.
    pub enabled: bool,
    /// The first block's text: the tooltip and description of the disabled button.
    pub tooltip: Option<String>,
    /// The save dialog's file type ("GRBL G-code", then ", untested on hardware" where it applies).
    pub file_type: String,
    /// The extension without its dot ("gcode").
    pub extension: &'static str,
}

/// The stored word of a typed field.
const fn field_word(field: curvyo_laser_core::settings::Field) -> &'static str {
    use curvyo_laser_core::settings::Field;
    match field {
        Field::Power => "power",
        Field::Speed => "speed",
        Field::Passes => "passes",
    }
}

/// The view of numbers lines.
pub(in crate::session) fn numbers_view(lines: &[NumbersLine]) -> Vec<NumbersLineView> {
    lines
        .iter()
        .map(|line| NumbersLineView {
            text: numbers_text(line),
            typed: line.typed.iter().map(|&f| field_word(f)).collect(),
        })
        .collect()
}

/// The time words of a run while its job is still being built (ADR 0069 §12; UX notes E5).
pub(in crate::session) const STALE_TIME: &str = "…";

/// The total of a stale job: its time and lengths in the words of [`STALE_TIME`].
fn stale_total(total: TotalView) -> TotalView {
    TotalView {
        time: Some(format!("About {STALE_TIME}")),
        lengths: format!("Burn {STALE_TIME} · travel {STALE_TIME}"),
        ..total
    }
}

/// A run's time text: "–" for a fixture run with No settings (an operation always has numbers).
pub(super) fn time_text(run: &RunFacts) -> String {
    run.time_s.map_or_else(|| "–".to_owned(), duration_text)
}

/// The field of the unfolded row a line of `cause` focuses (`specs/0123` UX notes 4, P28).
const fn focus_of(cause: &Cause) -> Option<&'static str> {
    match cause {
        Cause::GreyNeedsM4 { .. } => Some("dither"),
        Cause::LowestPowerAbovePower { .. } => Some("lowest_power"),
        _ => None,
    }
}

fn target_view(issue: &Issue) -> CheckTargetView {
    match &issue.targets {
        Targets::None => CheckTargetView::None,
        Targets::Items(ids) => CheckTargetView::Items {
            ids: ids.clone(),
            unfold: match issue.cause {
                Cause::NotPictures { op } => Some(op),
                _ => None,
            },
        },
        Targets::Operations(ids) => CheckTargetView::Operations {
            ids: ids.clone(),
            focus: focus_of(&issue.cause),
        },
        Targets::FixturePick => CheckTargetView::FixturePick,
        Targets::StartPick => CheckTargetView::StartPick,
    }
}

fn check_view(issue: &Issue, names: &Names) -> CheckView {
    let CheckText {
        before,
        button,
        after,
    } = check_text(issue, names);
    CheckView {
        severity: match issue.cause.severity() {
            Severity::Block => "block",
            Severity::Warn => "warn",
        },
        text: format!("{before}{button}{after}"),
        target: if button.is_empty() {
            CheckTargetView::None
        } else {
            target_view(issue)
        },
        before,
        button,
        after,
        count: issue.count,
        action: None,
    }
}

/// The reason line of Export job file and Send while the document is view only.
const VIEW_ONLY_OUTPUT: &str = "Made with a newer Curvyo. Output is off.";

impl Session {
    /// The Start pick with its point pick and anchor row (`specs/0140` LP18 to LP21).
    fn start_view(&self, settings: &curvyo_laser_core::job::OutputSettings) -> StartView {
        StartView {
            value: (!settings.start_damaged).then(|| settings.start.as_str()),
            damaged: settings.start_damaged,
            options: Start::ALL
                .into_iter()
                .filter(|&start| match start {
                    Start::UserOrigin => {
                        settings.user_origin.is_some() || self.stores_user_origin_start()
                    }
                    Start::StoredPoint => {
                        self.has_start_points() || settings.start == Start::StoredPoint
                    }
                    _ => true,
                })
                .map(|start| StartOptionView {
                    value: start.as_str(),
                    label: start_text(start),
                })
                .collect(),
            user_origin: self.user_origin_view(),
            point: self.start_point_view(settings),
            anchor: Self::anchor_view(settings),
        }
    }
}

impl Session {
    /// The output group of the active output page of any family (ADR 0098 decision 3), `None` on
    /// another page or with its extension off.
    #[must_use]
    pub fn output_group_view(&self) -> Option<OutputGroupView> {
        if let Some(family) = self.active_family() {
            return Some(self.family_output_group(&family));
        }
        let (job, stale) = self.job_with_facts(None)?;
        let facts = job.tab.get()?;
        let manufacturing = self.document.manufacturing(job.manufacturing)?;
        let settings = read_output_settings(&manufacturing);
        let gate = &job.gate;
        let names = &facts.names;
        let format = job.input.machine.values.output_format;
        let view_only = self.document.is_view_only();
        let first_block = if view_only {
            Some(VIEW_ONLY_OUTPUT.to_owned())
        } else {
            gate.first_block().map(|i| check_text(i, names).whole())
        };
        // A config this Curvyo cannot read greys Export beside the other checks (S1b-C23); Send
        // is the connector's and stays as it is.
        let config_cause = self.page_config_export_cause();
        // What the dialect cannot write of this job: Export's cause beside the other checks, and Send's.
        let dialect_refusal = super::send::dialect_refusal(&job);
        let output_refusal = self.laser_output_refusal(&job, false);
        let dialect_cause = dialect_refusal.clone().or_else(|| output_refusal.clone());
        // one line per operation and cause (UX 11.4); the dialect's own refusal is one line
        let cause_lines: Vec<String> = match (dialect_refusal, output_refusal) {
            (Some(text), _) => vec![text],
            (None, Some(text)) => match self.active_copy().and_then(|c| c.read.copy.id) {
                Some(id) => self.output_refusal_lines(&id, &Self::laser_output_uses(&job), text),
                None => vec![text],
            },
            (None, None) => Vec::new(),
        };
        let mut send = self.send_view(&job, first_block.clone());
        if view_only && let Some(send) = send.as_mut() {
            send.enabled = false;
            send.starts = false;
            send.cause = Some("blocked");
            send.text = Some(VIEW_ONLY_OUTPUT.to_owned());
        }
        Some(OutputGroupView {
            machine: head_line(&gate.machine, self.active_head_name()),
            start: Some(self.start_view(&settings)),
            reference_marks: Some(Self::reference_marks_view(&job)),
            page_points: self.page_points_view(),
            checks: gate
                .issues
                .iter()
                .map(|i| check_view(i, names))
                .chain(self.head_mismatch_checks())
                .chain(self.addon_checks())
                .chain(self.operation_output_checks(&job))
                .chain(config_cause.map(crate::session::machines::config_check))
                .chain(
                    cause_lines
                        .iter()
                        .map(|text| crate::session::machines::config_check(text)),
                )
                .collect(),
            total: self
                .total_view(&job, facts.summary.as_ref())
                .map(|total| if stale { stale_total(total) } else { total }),
            export: ExportView {
                enabled: gate.export_allowed()
                    && !view_only
                    && config_cause.is_none()
                    && dialect_cause.is_none(),
                tooltip: first_block
                    .or_else(|| config_cause.map(str::to_owned))
                    .or(dialect_cause),
                file_type: super::export::file_type_line(format),
                extension: extension(format),
            },
            send,
            toolpath_view: self.toolpath_view_pressed(job.manufacturing),
            frame: Some(self.frame_view(&job)),
            controls: "full",
            fabric: None,
            tools: None,
            raise_over: None,
            you_rows: Vec::new(),
            trim_over: None,
            notes: Vec::new(),
        })
    }

    /// The total, `None` while nothing runs.
    fn total_view(&self, job: &PageJob, summary: Option<&Summary>) -> Option<TotalView> {
        if job.gate.has(&Cause::NothingRuns) || job.built.job.moves.is_empty() {
            return None;
        }
        let summary = summary?;
        let fixtures = self.running_fixture_jobs();
        Some(TotalView {
            time: Some(estimate_text(job.timeline.total_s())),
            runs: (summary.operations > 0).then(|| runs_line(summary.operations, summary.running)),
            fixtures: (fixtures > 0).then(|| fixture_line(fixtures, self.running_fixture_ids())),
            lengths: lengths_text(job.timeline.burn_mm(), job.timeline.travel_mm()),
        })
    }

    /// The output group as JSON, `null` on another page.
    #[must_use]
    pub fn output_group_json(&self) -> String {
        serde_json::to_string(&self.output_group_view()).unwrap_or_else(|_| "null".to_owned())
    }
}

/// The machine line with the active head's name after the profile's (`specs/qg91-machine-heads`
/// criterion 23): "Ortur LM3 · LU3-40A 40 W · GRBL"; as built without a head or for a damaged copy.
fn head_line(machine: &curvyo_laser_core::job::MachineFacts, head: Option<String>) -> String {
    let line = machine_line(machine);
    match head {
        Some(head) if !machine.damaged && line.starts_with(&machine.name) => {
            let rest = &line[machine.name.len()..];
            format!("{} · {head}{rest}", machine.name)
        }
        _ => line,
    }
}

/// "Runs 3 operations, 16 items." (`specs/0101` criterion 17's words), "16 items" the button.
fn runs_line(operations: usize, items: usize) -> RunsLineView {
    let plural = |n: usize, one: &str, many: &str| {
        if n == 1 {
            format!("1 {one}")
        } else {
            format!("{n} {many}")
        }
    };
    let before = format!("Runs {}, ", plural(operations, "operation", "operations"));
    let button = plural(items, "item", "items");
    RunsLineView {
        text: format!("{before}{button}."),
        before,
        button,
        after: ".".to_owned(),
    }
}

/// "1 fixture job runs." or "<F> fixture jobs run." (`specs/0103` criterion 17's words).
fn fixture_line(count: usize, ids: Vec<NodeId>) -> FixtureLineView {
    let (button, after) = if count == 1 {
        ("1 fixture job".to_owned(), " runs.")
    } else {
        (format!("{count} fixture jobs"), " run.")
    };
    FixtureLineView {
        text: format!("{button}{after}"),
        button,
        after: after.to_owned(),
        ids,
    }
}

#[cfg(test)]
mod tests {
    use super::{fixture_line, runs_line};

    #[test]
    fn the_fixture_line_keeps_the_0103_words() {
        assert_eq!(fixture_line(1, Vec::new()).text, "1 fixture job runs.");
        assert_eq!(fixture_line(3, Vec::new()).text, "3 fixture jobs run.");
    }

    #[test]
    fn the_runs_line_keeps_the_summary_words_and_its_item_count_is_the_button() {
        let line = runs_line(3, 16);
        assert_eq!(line.text, "Runs 3 operations, 16 items.");
        assert_eq!(
            (
                line.before.as_str(),
                line.button.as_str(),
                line.after.as_str()
            ),
            ("Runs 3 operations, ", "16 items", ".")
        );
        assert_eq!(runs_line(1, 1).text, "Runs 1 operation, 1 item.");
    }
}
