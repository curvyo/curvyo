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

/// The run order of job units `(operation, step, tool id)` in list order with Group by tool on
/// (criterion 152, CN57): a unit is ready when every unit of its operation with a smaller step
/// has run; the first tool in the Tool order `stored` resolves to with a ready unit runs every
/// ready unit of its own, in list order, until none is left; then again. Units of one step each
/// group exactly as [`run_order`] does.
#[must_use]
pub fn grouped_order(units: &[(usize, usize, &str)], stored: &[String]) -> Vec<usize> {
    let tools: Vec<&str> = units.iter().map(|u| u.2).collect();
    let rank = tool_order(&tools, stored);
    let mut done = vec![false; units.len()];
    let mut order = Vec::with_capacity(units.len());
    let ready = |i: usize, done: &[bool]| {
        !done[i]
            && units
                .iter()
                .zip(done)
                .all(|(u, &d)| d || u.0 != units[i].0 || u.1 >= units[i].1)
    };
    while order.len() < units.len() {
        let Some(tool) = rank
            .iter()
            .find(|t| (0..units.len()).any(|i| units[i].2 == t.as_str() && ready(i, &done)))
        else {
            break;
        };
        loop {
            let before = order.len();
            for i in 0..units.len() {
                if units[i].2 == tool.as_str() && ready(i, &done) {
                    done[i] = true;
                    order.push(i);
                }
            }
            if order.len() == before {
                break;
            }
        }
    }
    // Every tool is ranked and each operation's smallest step is always ready: all units run.
    debug_assert_eq!(order.len(), units.len());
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

/// Gives the runs the numbers a machine's tool table asks for (`specs/cac8` criterion 27, MS22):
/// a tool in `linked` (tool id, its row's number) takes that number; every other tool takes the
/// next number, counting from 1 in order of first run, that no row (`taken`, blank rows
/// included) and no linked tool uses. Every run of one tool keeps one number. With no pairs and
/// nothing taken the numbers are those [`tool_runs`] gave.
pub fn renumber(runs: &mut [ToolRun], linked: &[(&str, u32)], taken: &[u32]) {
    let mut given: Vec<(String, usize)> = Vec::new();
    let mut next = 0_usize;
    for run in runs.iter_mut() {
        if let Some((_, number)) = given.iter().find(|(id, _)| *id == run.tool.id) {
            run.number = *number;
            continue;
        }
        let number = if let Some((_, row)) = linked.iter().find(|(id, _)| *id == run.tool.id) {
            *row as usize
        } else {
            let used = |n: usize| {
                taken
                    .iter()
                    .chain(linked.iter().map(|(_, row)| row))
                    .any(|t| *t as usize == n)
            };
            next += 1;
            while used(next) {
                next += 1;
            }
            next
        };
        given.push((run.tool.id.clone(), number));
        run.number = number;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(id: &str, number: usize) -> ToolRun {
        ToolRun {
            number,
            tool: Tool::default_with_id(id),
            operation: 0,
            first_move: 0,
        }
    }

    fn numbers(runs: &[ToolRun]) -> Vec<usize> {
        runs.iter().map(|r| r.number).collect()
    }

    #[test]
    fn c27_a_linked_tool_takes_its_row_s_number_and_the_others_skip_the_rows() {
        // Flat is in the table as T7, Drill is not: T7 and T1.
        let mut runs = vec![run("flat", 1), run("drill", 2), run("flat", 1)];
        renumber(&mut runs, &[("flat", 7)], &[7]);
        assert_eq!(numbers(&runs), [7, 1, 7]);
        // A blank T1 row: the one unlinked tool is T2.
        let mut runs = vec![run("drill", 1)];
        renumber(&mut runs, &[], &[1]);
        assert_eq!(numbers(&runs), [2]);
        // Numbers need not ascend with the run order; rows a linked tool uses are skipped too.
        let mut runs = vec![run("a", 1), run("b", 2), run("c", 3)];
        renumber(&mut runs, &[("b", 1), ("c", 3)], &[]);
        assert_eq!(numbers(&runs), [2, 1, 3]);
    }

    #[test]
    fn c27_no_pairs_and_no_rows_leave_the_numbers_as_they_were() {
        let mut runs = vec![run("a", 1), run("b", 2), run("a", 1), run("c", 3)];
        let before = numbers(&runs);
        renumber(&mut runs, &[], &[]);
        assert_eq!(numbers(&runs), before);
    }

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

    #[test]
    fn c152_grouping_by_tool_never_runs_a_pass_before_an_earlier_pass_of_its_item() {
        // Single-pass operations group exactly as before.
        let singles = [(0, 0, "flat"), (1, 0, "drill"), (2, 0, "flat")];
        assert_eq!(
            grouped_order(&singles, &[]),
            run_order(&["flat", "drill", "flat"], true, &[])
        );
        let dragged = vec!["drill".to_owned(), "flat".to_owned()];
        assert_eq!(grouped_order(&singles, &dragged), [1, 0, 2]);
        // Rough with a 10 mm mill, Floor with a 6 mm mill: both Rough passes, then both Floor
        // passes (each unit holds both items).
        let two = [(0, 0, "t10"), (0, 1, "t6")];
        assert_eq!(grouped_order(&two, &[]), [0, 1]);
        // Rough T1, Floor T2, Edge T1: Edge never runs before Floor, two changes.
        let three = [(0, 0, "t1"), (0, 1, "t2"), (0, 2, "t1"), (1, 0, "t1")];
        assert_eq!(grouped_order(&three, &[]), [0, 3, 1, 2]);
        // T2 first in the Tool order: nothing of T2 is ready before Rough has run.
        let t2_first = vec!["t2".to_owned(), "t1".to_owned()];
        assert_eq!(grouped_order(&three, &t2_first), [0, 3, 1, 2]);
    }
}
