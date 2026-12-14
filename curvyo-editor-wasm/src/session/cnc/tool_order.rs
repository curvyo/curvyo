//! A CNC page's tools in run order (`specs/0161-cnc-output` criteria 72 to 74, 76 and 77,
//! `adrs.md` CN26, CN31): Group by tool and the Tool order as stored and their steps, the T
//! numbers of the job's tools, the output group's tool list and the play bar's tool line.

use curvyo_cnc_core::{
    CncJob, GROUP_BY_TOOL_FIELD, PROCESS_ID, TOOL_ORDER_FIELD, change_text, stick_out_text,
    tool_order,
};
use curvyo_connector_core::change_guide::GuideView;
use curvyo_document_core::ManufacturingSnapshot;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::super::Session;
use super::CncPage;
use super::job::CncJobView;

/// The commit label of Group by tool ("Group by tool").
const GROUP_LABEL: &str = "group_by_tool";
/// The commit label of a Tool order drag ("Tool order").
const ORDER_LABEL: &str = "cnc_tool_order";
/// Play positions closer than this in seconds are one place.
const SAME_TIME_S: f64 = 1e-6;

/// The page's Group by tool and how many stored values did not read (0 or 1): absent is off.
pub(in crate::session) fn page_group(manufacturing: &ManufacturingSnapshot) -> (bool, usize) {
    match manufacturing
        .process_values
        .get(&format!("x.{PROCESS_ID}.{GROUP_BY_TOOL_FIELD}"))
    {
        None => (false, 0),
        Some(Value::Bool(on)) => (*on, 0),
        Some(_) => (false, 1),
    }
}

/// The page's stored Tool order (tool ids) and how many stored values did not read.
pub(in crate::session) fn page_tool_order(
    manufacturing: &ManufacturingSnapshot,
) -> (Vec<String>, usize) {
    let Some(stored) = manufacturing
        .process_values
        .get(&format!("x.{PROCESS_ID}.{TOOL_ORDER_FIELD}"))
    else {
        return (Vec::new(), 0);
    };
    let Some(items) = stored.as_array() else {
        return (Vec::new(), 1);
    };
    let ids: Vec<String> = items
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    (ids.clone(), items.len() - ids.len())
}

/// The T number of each tool of `job`, by tool id, in run order; empty for a job of one tool,
/// whose rows name no number (criterion 72, UX N33).
pub(in crate::session) fn tool_numbers(job: &CncJob) -> Vec<(String, usize)> {
    let mut numbers: Vec<(String, usize)> = Vec::new();
    for run in &job.runs {
        if !numbers.iter().any(|(id, _)| *id == run.tool.id) {
            numbers.push((run.tool.id.clone(), run.number));
        }
    }
    if numbers.len() < 2 {
        numbers.clear();
    }
    numbers
}

/// One row of the output group's tool list (UX 21.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolOrderRow {
    /// The tool's id, sent back by `move_cnc_tool`.
    pub id: String,
    /// Its T number.
    pub number: usize,
    /// Its name.
    pub name: String,
    /// Its kind's key (the glyph).
    pub kind: String,
    /// "T1 Flat 3.175 mm · 2 operations".
    pub text: String,
}

/// The output group's tools of a job of two or more (criteria 73, 74, 76): Group by tool, the
/// tools in run order and the stick-out line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolOrderView {
    /// Whether Group by tool is on (the rows then reorder).
    pub group: bool,
    /// The tools in run order.
    pub rows: Vec<ToolOrderRow>,
    /// "2 tool changes without probe: tools need the same stick-out."; absent with the probe.
    pub stick_out: Option<String>,
}

/// The tool list of `job` on `page`; `None` for a job of one tool (hidden, UX N34).
pub(in crate::session) fn tool_order_view(
    page: &CncPage,
    job: &CncJobView,
) -> Option<ToolOrderView> {
    let numbers = tool_numbers(&job.job);
    if numbers.is_empty() {
        return None;
    }
    let rows = numbers
        .iter()
        .filter_map(|(id, number)| {
            let run = job.job.runs.iter().find(|r| r.tool.id == *id)?;
            // A multi-pass Pocket's units count as its passes (UX 30.4): "1 pass, 1 operation".
            let mut lists: Vec<usize> = Vec::new();
            let mut passes: Vec<(usize, String)> = Vec::new();
            for ((t, &list), label) in job.tool_ids.iter().zip(&job.list_index).zip(&job.labels) {
                if t != id {
                    continue;
                }
                if !lists.contains(&list) {
                    lists.push(list);
                }
                if let Some(label) = label
                    && !passes.iter().any(|p| p.0 == list && p.1 == *label)
                {
                    passes.push((list, label.clone()));
                }
            }
            let count = lists.len();
            let noun = if count == 1 {
                "operation"
            } else {
                "operations"
            };
            let noun = match passes.len() {
                0 => noun.to_owned(),
                1 => format!("1 pass, {count} {noun}"),
                n => format!("{n} passes, {count} {noun}"),
            };
            Some(ToolOrderRow {
                id: id.clone(),
                number: *number,
                name: run.tool.name(),
                kind: run.tool.kind.key().to_owned(),
                text: if noun.contains("pass") {
                    format!("T{number} {} · {noun}", run.tool.name())
                } else {
                    format!("T{number} {} · {count} {noun}", run.tool.name())
                },
            })
        })
        .collect();
    let v = &page.copy.values;
    // The stick-out line where the probe fields are (a manual change with GRBL's probe words): the
    // other controllers keep their own tool lengths (`ux-notes.md` 22.3, criterion 86;
    // t049 ux-notes M4 default).
    let manual = v.output_format.probe();
    Some(ToolOrderView {
        group: page.group_by_tool,
        rows,
        stick_out: if v.change.probe || !manual {
            None
        } else {
            stick_out_text(job.job.changes())
        },
    })
}

/// When each tool change of `job` starts, in seconds of the planner's time.
pub(in crate::session) fn change_times(job: &CncJobView) -> Vec<f64> {
    job.job
        .runs
        .iter()
        .skip(1)
        .map(|run| {
            run.first_move
                .checked_sub(1)
                .and_then(|i| job.move_end.get(i).copied())
                .unwrap_or(0.0)
        })
        .collect()
}

/// The change (0-based) whose start is `t` seconds of the planner's time, if one is.
pub(in crate::session) fn change_at(job: &CncJobView, t: f64) -> Option<usize> {
    change_times(job)
        .iter()
        .position(|start| (start - t).abs() <= SAME_TIME_S)
}

/// The play bar's second line at `t` seconds (`None`: before Play): "Load: T1 Flat 3.175 mm."
/// before Play or at the start, "Tool change: put in T2 Drill 3 mm." at a change (", then
/// probe." with the probe), else empty; `None` for a job without a change (criterion 77).
pub(in crate::session) fn tool_line(
    page: &CncPage,
    job: &CncJobView,
    t: Option<f64>,
    guide: impl FnOnce() -> Vec<GuideView>,
) -> Option<String> {
    let first = job.job.runs.first()?;
    if job.job.changes() == 0 {
        return None;
    }
    let Some(t) = t.filter(|t| *t > SAME_TIME_S) else {
        return Some(format!("Load: T{} {}.", first.number, first.tool.name()));
    };
    // "then probe" on a manual tool change only (`ux-notes.md` 22.3): the probe fields are GRBL's.
    let v = &page.copy.values;
    let probe = v.change.probe && v.output_format.probe();
    let at = change_at(job, t);
    // With a tool-change description the line is the guide's: the same step names in the same
    // order as the Operations tab (`specs/3q0n` S7-C18).
    let described = page.copy.values.change_setup.is_some() || page.copy.values.changer.is_some();
    if let (Some(i), true) = (at, described) {
        let views: Vec<GuideView> = guide().into_iter().filter(|v| !v.reference).collect();
        if let Some(view) = views.get(i) {
            return Some(super::tool_change::play_line(
                view,
                views.len(),
                u32::try_from(job.job.runs[i].number).ok(),
            ));
        }
    }
    Some(at.map_or_else(String::new, |i| {
        let run = &job.job.runs[i + 1];
        let text = change_text(run.number, &run.tool, false);
        let put = text.replacen("Tool change: ", "Tool change: put in ", 1);
        if probe {
            format!("{put}, then probe.")
        } else {
            format!("{put}.")
        }
    }))
}

impl Session {
    /// The fractions of the active CNC page's job time where Play stops: one per tool change
    /// (criterion 77); empty on another page or without a change.
    pub(in crate::session) fn cnc_play_stops(&self) -> Vec<f64> {
        let Some(page) = self.active_cnc() else {
            return Vec::new();
        };
        let job = self.cnc_job(&page, super::job::CncBuild::Cached);
        let total = job.total.get();
        if total <= 0.0 {
            return Vec::new();
        }
        change_times(&job).iter().map(|t| t / total).collect()
    }

    /// Group by tool on the active CNC page (criterion 73): one step "Group by tool". Whether
    /// it changed.
    pub fn set_cnc_group_by_tool(&mut self, on: bool) -> bool {
        let Some(page) = self.active_cnc() else {
            return false;
        };
        if page.group_by_tool == on {
            return false;
        }
        let value = on.then_some(Value::Bool(true));
        self.cnc_register_step(
            "Group by tool",
            GROUP_BY_TOOL_FIELD,
            value.as_ref(),
            GROUP_LABEL,
            page.id,
        )
    }

    /// Moves tool `id` to place `to` of the active CNC page's Tool order (criterion 74): one
    /// step "Tool order", only while Group by tool is on. Whether it changed.
    pub fn move_cnc_tool(&mut self, id: &str, to: usize) -> bool {
        let Some(page) = self.active_cnc() else {
            return false;
        };
        if !page.group_by_tool {
            return false;
        }
        let job = self.cnc_job(&page, super::job::CncBuild::Cached);
        let mut ids: Vec<&str> = Vec::new();
        for list in job
            .list_index
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
        {
            // Every pass's tool of a multi-pass Pocket (criterion 152).
            for pass in page.settings_of(&page.operations[list]).0.pass_list() {
                let tool = page.tool(&pass.tool);
                if !ids.contains(&tool.id.as_str()) {
                    ids.push(&tool.id);
                }
            }
        }
        let mut order = tool_order(&ids, &page.tool_order);
        let Some(from) = order.iter().position(|t| t == id) else {
            return false;
        };
        let moved = order.remove(from);
        order.insert(to.min(order.len()), moved);
        if order == page.tool_order {
            return false;
        }
        let value = Value::Array(order.into_iter().map(Value::String).collect());
        self.cnc_register_step(
            "Tool order",
            TOOL_ORDER_FIELD,
            Some(&value),
            ORDER_LABEL,
            page.id,
        )
    }

    /// Writes the page register `field` in one step `name`; a register touches no node, so the
    /// drawing is not read again (criterion 83).
    pub(super) fn cnc_register_step(
        &mut self,
        name: &str,
        field: &str,
        value: Option<&Value>,
        label: &str,
        page: curvyo_document_core::NodeId,
    ) -> bool {
        self.recording_named(name.to_owned(), |this| {
            this.keeping_read(|this| {
                this.document
                    .set_process_register(page, field, value, label)
                    .unwrap_or(false)
            })
        })
    }
}
