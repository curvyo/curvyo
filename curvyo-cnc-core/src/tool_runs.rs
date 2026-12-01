//! The tools of a CNC job in run order (`specs/0161-cnc-output` criteria 72 to 74, `adrs.md`
//! CN26): the operations' run order (list order, or grouped by tool in the Tool order), the
//! stored Tool order resolved against the job, and the runs of one tool with their T numbers.

use crate::job_moves::{Move, MoveKind};
use crate::tools::Tool;

/// The page register of Group by tool (`x.curvyo.cnc.group_by_tool`, a bool; absent is off).
pub const GROUP_BY_TOOL_FIELD: &str = "group_by_tool";
/// The page register of the Tool order (`x.curvyo.cnc.tool_order`, tool ids).
pub const TOOL_ORDER_FIELD: &str = "tool_order";

/// The Tool order of a job whose operations use `tools` (tool ids in list order): the stored
/// ids the job uses, in their stored order, then each tool new to the job in the order of its
/// first operation (criterion 74). Stored ids the job does not use are left out.
#[must_use]
pub fn tool_order(tools: &[&str], stored: &[String]) -> Vec<String> {
    let mut order: Vec<String> = Vec::new();
    for id in stored {
        if tools.contains(&id.as_str()) && !order.contains(id) {
            order.push(id.clone());
        }
    }
    for id in tools {
        if !order.iter().any(|o| o == id) {
            order.push((*id).to_owned());
        }
    }
    order
}

/// The run order of operations whose tools are `tools` (list order): the list itself, or with
/// `group` the operations grouped by tool in the Tool order `stored` resolves to, each group in
/// list order (criterion 73).
#[must_use]
pub fn run_order(tools: &[&str], group: bool, stored: &[String]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..tools.len()).collect();
    if group {
        let rank = tool_order(tools, stored);
        let rank_of = |i: &usize| rank.iter().position(|id| id == tools[*i]);
        order.sort_by_key(rank_of);
    }
    order
}

/// One run of a tool: from the move that starts its first operation to the next change.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolRun {
    /// Its T number: 1 for the first tool that runs, numbered in order of first run.
    pub number: usize,
    /// The tool.
    pub tool: Tool,
    /// The job operation it starts with.
    pub operation: usize,
    /// The index of the job's move it starts at.
    pub first_move: usize,
}

/// The runs of `moves` whose operations use `tools` (by job operation index): a run starts at
/// the first move of an operation that mills or drills with another tool than the run before.
/// Operations that run nothing start no run and take no number.
#[must_use]
pub fn tool_runs(moves: &[Move], tools: &[&Tool]) -> Vec<ToolRun> {
    let mut runs: Vec<ToolRun> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    let mut flush = |first: Option<(usize, usize)>, runs: &mut Vec<ToolRun>| {
        let Some((op, at)) = first else {
            return;
        };
        let tool = tools[op];
        if runs.last().is_some_and(|r| r.tool.id == tool.id) {
            return;
        }
        let number = if let Some(i) = seen.iter().position(|id| *id == tool.id) {
            i + 1
        } else {
            seen.push(&tool.id);
            seen.len()
        };
        runs.push(ToolRun {
            number,
            tool: tool.clone(),
            operation: op,
            // The first run starts with the job: its first move rises to the safe height.
            first_move: if runs.is_empty() { 0 } else { at },
        });
    };
    let mut start: Option<(usize, usize)> = None;
    let mut mills = false;
    for (i, m) in moves.iter().enumerate().skip(1) {
        if start.is_none_or(|(op, _)| op != m.operation) {
            if mills {
                flush(start, &mut runs);
            }
            start = Some((m.operation, i));
            mills = false;
        }
        mills |= m.kind != MoveKind::Rapid;
    }
    if mills {
        flush(start, &mut runs);
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouping_runs_each_tool_s_operations_together_in_the_tool_order() {
        let tools = ["flat", "drill", "flat"];
        assert_eq!(run_order(&tools, false, &[]), [0, 1, 2]);
        assert_eq!(run_order(&tools, true, &[]), [0, 2, 1]);
        let dragged = vec!["drill".to_owned(), "flat".to_owned()];
        assert_eq!(run_order(&tools, true, &dragged), [1, 0, 2]);
        let stale = vec!["gone".to_owned(), "drill".to_owned()];
        assert_eq!(tool_order(&tools, &stale), ["drill", "flat"]);
    }
}
