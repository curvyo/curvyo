//! The entry points an interrupted job offers, from its text, its job map and its change plan
//! (`specs/x0k2-continue-job` adrs X2, X3).

use uuid::Uuid;

use crate::change_guide::ChangePlan;
use crate::gcode_words::{number, strip, words};
use crate::job_list::Item;
use crate::job_map::JobMap;
use crate::message::EntryPoint;
use crate::millimetres::Millimetres;
use crate::modal::{self, Modal, Scope};
use crate::restart;

/// The cause when a change lies between the restart line and the line the controller reached.
const STOPPED_AT_CHANGE: &str = "Stopped at a tool change";

/// How many pass starts of the operation the controller is in are released, newest first: the
/// answer travels in one frame (`MAX_FRAME_BYTES`), so thousands of passes must not all go out.
/// Each earlier operation of the same tool run adds one point, its first.
const MAX_CURRENT_POINTS: usize = 100;

/// A pass start named by the job map.
#[derive(Debug, Clone)]
pub(super) struct Label {
    operation: String,
    pass: u32,
    passes: u32,
}

/// One released entry point: its line and the state before it.
#[derive(Debug, Clone)]
pub(super) struct Point {
    pub(super) line: u32,
    pub(super) modal: Modal,
    label: Option<Label>,
}

/// The entry points of one interrupted entry.
#[derive(Debug, Clone)]
pub(super) struct Plan {
    pub(super) job_id: Uuid,
    /// The proposed line, or the ceiling when no point is released.
    pub(super) line: u32,
    /// The released points, the proposed one first, then each earlier one.
    pub(super) points: Vec<Point>,
    /// A tool change lies before the earliest released point: Earlier ends at the first cut of
    /// this tool, not at the start of the job.
    after_change: bool,
    /// Why no point is released, in words.
    pub(super) cause: Option<String>,
}

/// What a mill job's entries are computed from.
pub(super) struct Source<'a> {
    pub(super) map: Option<&'a JobMap>,
    pub(super) change: Option<&'a ChangePlan>,
    pub(super) mill: bool,
}

impl Plan {
    /// The plan of `item`; `None` for a job that was not interrupted or whose line is gone.
    pub(super) fn of(item: &Item, blocks: u32, source: &Source<'_>) -> Option<Self> {
        let acked = item.entry.interrupted_at?;
        let run_from = item.entry.stop.as_ref().map_or(1, |s| s.run_from);
        let ceiling = restart::restart_line(&item.text, acked, run_from, blocks);
        if ceiling > item.entry.lines {
            return None;
        }
        let job_id = item.entry.job_id;
        let mapped = match (source.mill, source.map) {
            (true, Some(map)) => from_map(job_id, &item.text, (ceiling, acked), map, source.change),
            _ => None,
        };
        Some(mapped.unwrap_or_else(|| ceiling_only(job_id, &item.text, ceiling)))
    }

    /// The point at `line`, with its place in the list (0 is the proposed one).
    pub(super) fn point(&self, line: u32) -> Option<(usize, &Point)> {
        self.points.iter().enumerate().find(|(_, p)| p.line == line)
    }

    /// The points as the app sees them.
    pub(super) fn shown(&self) -> Vec<EntryPoint> {
        let last = self.points.len().saturating_sub(1);
        self.points
            .iter()
            .enumerate()
            .map(|(i, p)| EntryPoint {
                line: p.line,
                at: [p.modal.position[0], p.modal.position[1]]
                    .map(|v| Millimetres(v.unwrap_or_default())),
                operation: p.label.as_ref().map(|l| l.operation.clone()),
                pass: p.label.as_ref().map(|l| l.pass),
                passes: p.label.as_ref().map(|l| l.passes),
                after_change: self.after_change && i == last,
            })
            .collect()
    }
}

/// Today's restart: the ceiling alone, rebuilt strictly.
fn ceiling_only(job_id: Uuid, text: &str, ceiling: u32) -> Plan {
    match modal::before(text, ceiling) {
        Ok(modal) => Plan {
            job_id,
            line: ceiling,
            points: vec![Point {
                line: ceiling,
                modal,
                label: None,
            }],
            after_change: false,
            cause: None,
        },
        Err(e) => Plan {
            job_id,
            line: ceiling,
            points: Vec::new(),
            after_change: false,
            cause: Some(e.text(ceiling)),
        },
    }
}

/// Whether a line carries a change word: `M0`, `M6` or a tool number.
fn changes_tool(line: &str) -> bool {
    let stripped = strip(line);
    words(&stripped).is_some_and(|w| {
        w.iter().any(|(letter, value)| {
            *letter == 'T' || (*letter == 'M' && matches!(number(value), Some(0.0 | 6.0)))
        })
    })
}

/// The line of the last tool change at or before `acked`, from the text alone (the map and the
/// plan may be wrong); 0 when there is none.
fn last_change_before(text: &str, acked: u32) -> u32 {
    let take = usize::try_from(acked).unwrap_or(usize::MAX);
    text.lines()
        .take(take)
        .enumerate()
        .filter(|(_, line)| changes_tool(line))
        .last()
        .map_or(0, |(i, _)| u32::try_from(i + 1).unwrap_or(u32::MAX))
}

/// The lines of every tool change of the job as `(first, last)`: the plan's spans and, between two
/// operations of different tools, from the first change word after the last pass of the one to
/// the line before the first pass of the other. A zone may be empty (`last < first`) when the
/// text writes no change word there.
fn change_zones(text: &str, map: &JobMap, change: Option<&ChangePlan>) -> Vec<(u32, u32)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut zones: Vec<(u32, u32)> = change.map(|c| c.spans().collect()).unwrap_or_default();
    for pair in map.operations.windows(2) {
        let [old, new] = pair else { continue };
        let (Some(&from), Some(&to)) = (old.passes.last(), new.passes.first()) else {
            continue;
        };
        if old.tool == new.tool {
            continue;
        }
        let at = |l: u32| usize::try_from(l.saturating_sub(1)).unwrap_or(usize::MAX);
        let first = (from..to)
            .find(|&l| lines.get(at(l)).is_some_and(|text| changes_tool(text)))
            .unwrap_or(to);
        zones.push((first, to.saturating_sub(1)));
    }
    zones
}

/// The released pass starts of a mill job with a map; `None` when the ceiling lies before the
/// first pass or no start is released (the caller falls back to the ceiling alone).
fn from_map(
    job_id: Uuid,
    text: &str,
    (ceiling, acked): (u32, u32),
    map: &JobMap,
    change: Option<&ChangePlan>,
) -> Option<Plan> {
    let current = map.operation_at(ceiling)?;
    let zones = change_zones(text, map, change);
    if zones
        .iter()
        .any(|&(first, last)| first <= acked && last >= ceiling)
    {
        return Some(Plan {
            job_id,
            line: ceiling,
            points: Vec::new(),
            after_change: false,
            cause: Some(STOPPED_AT_CHANGE.to_owned()),
        });
    }
    let (points, after_change) = released_points(text, (ceiling, acked), (map, current), &zones);
    let line = points.first()?.line;
    Some(Plan {
        job_id,
        line,
        points,
        after_change,
        cause: None,
    })
}

/// The pass starts at or before `ceiling` within the run of the tool of operation `current`,
/// outside every change, whose state the scoped rebuild gives with X, Y and Z: every pass of the
/// current operation newest first, then the first of each earlier operation of the run.
fn released_points(
    text: &str,
    (ceiling, acked): (u32, u32),
    (map, current): (&JobMap, usize),
    zones: &[(u32, u32)],
) -> (Vec<Point>, bool) {
    // A change word in the text between a pass start and the acknowledged line releases nothing,
    // whatever the map and the plan say.
    let changed_at = last_change_before(text, acked);
    let inside = |l: u32| {
        l < changed_at
            || zones
                .iter()
                .any(|&(first, last)| (first..=last).contains(&l))
    };
    let run = map.run_start(current);
    // A change precedes the earliest point when the run follows another tool's, or a pass of the
    // run lies before a change.
    let after_change = run > 0
        || (run..=current)
            .flat_map(|i| map.operations[i].passes.iter())
            .any(|&l| l <= ceiling && inside(l));
    let mut candidates: Vec<u32> = map.operations[current]
        .passes
        .iter()
        .copied()
        .filter(|&l| l <= ceiling && !inside(l))
        .collect();
    let skip = candidates.len().saturating_sub(MAX_CURRENT_POINTS);
    candidates.drain(..skip);
    let kept = candidates.clone();
    for earlier in &map.operations[run..current] {
        candidates.extend(
            earlier
                .passes
                .iter()
                .copied()
                .find(|&l| l <= ceiling && !inside(l)),
        );
    }
    let rebuilt = modal::before_each(text, &candidates, Scope::PassStart);
    let point = |op: usize, line: u32| {
        let at = candidates.iter().position(|&l| l == line)?;
        let modal = rebuilt[at].as_ref().ok()?;
        modal.position[2]?;
        let operation = &map.operations[op];
        let pass = operation.passes.iter().position(|&l| l == line)?;
        Some(Point {
            line,
            modal: modal.clone(),
            label: Some(Label {
                operation: operation.name.clone(),
                pass: u32::try_from(pass + 1).unwrap_or(u32::MAX),
                passes: u32::try_from(operation.passes.len()).unwrap_or(u32::MAX),
            }),
        })
    };
    let mut points: Vec<Point> = map.operations[current]
        .passes
        .iter()
        .rev()
        .filter(|l| kept.contains(l))
        .filter_map(|&l| point(current, l))
        .collect();
    for op in (run..current).rev() {
        points.extend(map.operations[op].passes.iter().find_map(|&l| point(op, l)));
    }
    (points, after_change)
}
