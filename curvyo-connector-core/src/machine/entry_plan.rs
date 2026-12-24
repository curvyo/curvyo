//! The entry points an interrupted job offers, from its text, its job map and its change plan
//! (`specs/x0k2-continue-job` adrs X2, X3).

use uuid::Uuid;

use crate::change_guide::ChangePlan;
use crate::gcode_words::{number, strip, words};
use crate::job_list::Item;
use crate::job_map::JobMap;
use crate::message::EntryPoint;
use crate::millimetres::Millimetres;
use crate::modal::{self, Modal, Reader, Scope};
use crate::restart;

/// The cause when a change lies between the restart line and the line the controller reached.
pub(super) const STOPPED_AT_CHANGE: &str = "Stopped at a tool change";

/// The cause of a `LinuxCNC` continue that the connector cannot take (UX 1.5): a stop inside a tool
/// change, where another controller's Tool step would ask for a measurement.
pub(super) const NOT_FOR_LINUXCNC: &str = "Not for LinuxCNC yet";

/// The cause when a mill entry on a machine that cannot home has no rapid before it to give the
/// retract height (`specs/x0k2-continue-job` criterion 21, adrs X8).
pub(super) const RETRACT_UNKNOWN: &str = "Retract height unknown";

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
    /// A laser job: the work XY of the start of its first burning move (adrs X11).
    pub(super) reference: Option<[f64; 2]>,
    /// The interruption lies inside a tool change: the Tool step opens by itself, and the points
    /// of a measured new tool replace the missing ones (adrs X7).
    pub(super) stopped_at_change: bool,
}

/// What a mill job's entries are computed from.
pub(super) struct Source<'a> {
    pub(super) map: Option<&'a JobMap>,
    pub(super) change: Option<&'a ChangePlan>,
    pub(super) mill: bool,
    /// A Z write or a contact came since the stop: a new tool was measured (adrs X7).
    pub(super) measured: bool,
    /// The machine cannot home: a mill entry retracts in work coordinates to the highest Z of the
    /// rapids before it, so a point without one is not released (adrs X8).
    pub(super) work_retract: bool,
    /// The output lines of the tool-change blocks of a canonical job (ADR 3vpj decision 7): no
    /// entry candidate lies inside one, and a stop inside one is a stop at a tool change.
    pub(super) change_blocks: Vec<(u32, u32)>,
    /// Whose words the rebuild reads: the controller family's (ADR 3vpj decision 8).
    pub(super) reader: Reader,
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
            (true, Some(map)) => from_map(job_id, &item.text, (ceiling, acked), map, source),
            _ => None,
        };
        let mut plan =
            mapped.unwrap_or_else(|| ceiling_only(job_id, &item.text, ceiling, source.reader));
        if !source.mill {
            plan.reference = modal::first_burn(&item.text);
        } else if source.work_retract {
            plan.require_retract();
        }
        Some(plan)
    }

    /// Keeps the points that have a retract height; none left gives [`RETRACT_UNKNOWN`] (a stop at
    /// a tool change keeps its own cause). The proposal stays the first point: a point later in the
    /// text has every rapid an earlier one has.
    fn require_retract(&mut self) {
        self.points.retain(|p| p.modal.rapid_z.is_some());
        match self.points.first() {
            Some(first) => self.line = first.line,
            None if self.cause.is_none() => self.cause = Some(RETRACT_UNKNOWN.to_owned()),
            None => {}
        }
    }

    /// The work X and Y a laser job's reference marker stands at for an entry at `line`: the start
    /// of its first burning move, else (nothing burns, or the text cannot be followed) the
    /// entry's own place (Proposal, adrs X11).
    pub(super) fn reference_point(&self, line: u32) -> Option<[f64; 2]> {
        self.reference.or_else(|| {
            let [x, y, _] = self.point(line)?.1.modal.position;
            Some([x?, y?])
        })
    }

    /// The point at `line`, with its place in the list (0 is the proposed one).
    pub(super) fn point(&self, line: u32) -> Option<(usize, &Point)> {
        self.points.iter().enumerate().find(|(_, p)| p.line == line)
    }

    /// The points as the app sees them.
    pub(super) fn shown(&self, blocks: Option<&crate::canonical::Blocks>) -> Vec<EntryPoint> {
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
                // Only a pass start of the map names its block; the ceiling alone is today's line.
                block: p.label.as_ref().and_then(|_| blocks?.block_of(p.line)),
            })
            .collect()
    }
}

/// Today's restart: the ceiling alone, rebuilt strictly.
fn ceiling_only(job_id: Uuid, text: &str, ceiling: u32, reader: Reader) -> Plan {
    match modal::before_each_for(reader, text, &[ceiling], Scope::Strict).remove(0) {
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
            reference: None,
            stopped_at_change: false,
        },
        Err(e) => Plan {
            job_id,
            line: ceiling,
            points: Vec::new(),
            after_change: false,
            cause: Some(e.text(ceiling)),
            reference: None,
            stopped_at_change: false,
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

/// The lines of every tool change of the job as `(first, last)`: the plan's spans, the change
/// blocks of a canonical job and, between two
/// operations of different tools, from the first change word after the last pass of the one to
/// the line before the first pass of the other. A zone may be empty (`last < first`) when the
/// text writes no change word there.
fn change_zones(
    text: &str,
    map: &JobMap,
    change: Option<&ChangePlan>,
    blocks: &[(u32, u32)],
) -> Vec<(u32, u32)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut zones: Vec<(u32, u32)> = change.map(|c| c.spans().collect()).unwrap_or_default();
    zones.extend_from_slice(blocks);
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
    source: &Source<'_>,
) -> Option<Plan> {
    let current = map.operation_at(ceiling)?;
    let zones = change_zones(text, map, source.change, &source.change_blocks);
    let stopped = zones
        .iter()
        .find(|&&(first, last)| first <= acked && last >= ceiling);
    if let Some(&(_, last)) = stopped {
        if source.reader == Reader::LinuxCnc {
            // No measurement step on `LinuxCNC` (the operator changes the tool at the controller): a
            // step that waits for one would be a dead end, so Continue is greyed on this row
            // (`specs/bkdk` UX 1.5).
            return Some(Plan {
                job_id,
                line: ceiling,
                points: Vec::new(),
                after_change: false,
                cause: Some(NOT_FOR_LINUXCNC.to_owned()),
                reference: None,
                stopped_at_change: false,
            });
        }
        // A rebuild that fails keeps the stop at the change: never the ceiling before it, which
        // would release tool 1's code for whatever tool is in the spindle (adrs X7).
        let after = source
            .measured
            .then(|| after_new_tool(job_id, text, map, last, source.reader))
            .flatten();
        return Some(after.unwrap_or(Plan {
            job_id,
            line: ceiling,
            points: Vec::new(),
            after_change: false,
            cause: Some(STOPPED_AT_CHANGE.to_owned()),
            reference: None,
            stopped_at_change: true,
        }));
    }
    let (points, after_change) = released_points(
        (text, source.reader),
        (ceiling, acked),
        (map, current),
        &zones,
    );
    let line = points.first()?.line;
    Some(Plan {
        job_id,
        line,
        points,
        after_change,
        cause: None,
        reference: None,
        stopped_at_change: false,
    })
}

/// A measured new tool after a stop inside the change that ends at `last`: the first pass of the
/// run that follows it is the one point released (adrs X7); `None` when the map names no
/// operation after the change or the rebuild cannot give its place.
fn after_new_tool(
    job_id: Uuid,
    text: &str,
    map: &JobMap,
    last: u32,
    reader: Reader,
) -> Option<Plan> {
    let op = map
        .operations
        .iter()
        .find(|o| o.passes.first().is_some_and(|&l| l > last))?;
    let line = *op.passes.first()?;
    // invariant: `before_each` returns one result per requested line.
    let modal = modal::before_each_for(reader, text, &[line], Scope::PassStart)
        .into_iter()
        .next()?
        .ok()?;
    modal.position[2]?;
    let point = Point {
        line,
        modal,
        label: Some(Label {
            operation: op.name.clone(),
            pass: 1,
            passes: u32::try_from(op.passes.len()).unwrap_or(u32::MAX),
        }),
    };
    Some(Plan {
        job_id,
        line,
        points: vec![point],
        after_change: true,
        cause: None,
        reference: None,
        stopped_at_change: true,
    })
}

/// The pass starts at or before `ceiling` within the run of the tool of operation `current`,
/// outside every change, whose state the scoped rebuild gives with X, Y and Z: every pass of the
/// current operation newest first, then the first of each earlier operation of the run.
fn released_points(
    (text, reader): (&str, Reader),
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
    let rebuilt = modal::before_each_for(reader, text, &candidates, Scope::PassStart);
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
