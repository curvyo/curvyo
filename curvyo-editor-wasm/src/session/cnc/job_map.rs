//! The job map of a sent CNC job: operations with their names, tools and pass start lines
//! (`specs/x0k2-continue-job` adrs X1).

use curvyo_cnc_core::{CncJob, PassStart, pass_starts};
use curvyo_connector_core::{JobMap, MapOperation, Millimetres};

use super::CncPage;
use super::job::CncJobView;

/// The map of `moves` written as the text whose per-move lines are `lines`; `None` when no
/// operation cuts. `view` names the operations (the pass label, else the list's operation name).
pub(in crate::session) fn job_map(
    page: &CncPage,
    view: &CncJobView,
    moves: &CncJob,
    lines: &[usize],
) -> Option<JobMap> {
    job_map_of(page, view, moves, &pass_starts(&moves.moves, lines), lines)
}

/// [`job_map`] for the pass `starts` already found, over the same `lines` (the lines of a text
/// are the blocks of a canonical job's text, S1b-C20).
pub(in crate::session) fn job_map_of(
    page: &CncPage,
    view: &CncJobView,
    moves: &CncJob,
    starts: &[PassStart],
    lines: &[usize],
) -> Option<JobMap> {
    let mut operations: Vec<(usize, MapOperation)> = Vec::new();
    for start in starts {
        if operations
            .last()
            .is_none_or(|(op, _)| *op != start.operation)
        {
            let operation = MapOperation {
                name: operation_name(page, view, start.operation),
                tool: tool_number(moves, start.operation),
                passes: Vec::new(),
            };
            operations.push((start.operation, operation));
        }
        if let Some((_, operation)) = operations.last_mut() {
            operation.passes.push(start.line);
        }
    }
    // The spots of the reference marks: their centres as the text writes them, and their lines.
    let marks = moves.marks.and_then(|m| {
        let line = |i: usize| u32::try_from(*lines.get(i)?).ok();
        Some((m.centres, [line(m.first)?, line(m.last)?]))
    });
    (!operations.is_empty()).then(|| JobMap {
        references: marks.map(|(c, _)| c.map(|p| [Millimetres(p.x()), Millimetres(p.y())])),
        marks: marks.map(|(_, lines)| lines),
        operations: operations.into_iter().map(|(_, o)| o).collect(),
    })
}

/// The name of job operation `op`: its pass label ("Pocket 1, Edge"), else its list name.
fn operation_name(page: &CncPage, view: &CncJobView, op: usize) -> String {
    view.labels
        .get(op)
        .cloned()
        .flatten()
        .or_else(|| {
            let list = *view.list_index.get(op)?;
            page.operations.get(list).map(|o| o.name.clone())
        })
        .unwrap_or_default()
}

/// The T number of the run job operation `op` belongs to: the last run that starts at or before
/// the operation's first move.
fn tool_number(job: &CncJob, op: usize) -> u32 {
    let first = job
        .moves
        .iter()
        .position(|m| m.operation == op)
        .unwrap_or(0);
    job.runs
        .iter()
        .rev()
        .find(|r| r.first_move <= first)
        .or(job.runs.first())
        .map_or(1, |r| u32::try_from(r.number).unwrap_or(u32::MAX))
}
