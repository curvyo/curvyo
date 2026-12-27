//! The G-code of a spindle job in every dialect (`specs/0161-cnc-output` criteria 12 to 14, 75, 76
//! and 84 to 88, `adrs.md` CN4, CN27, CN33; `specs/bkdk-canonical-machine-interface` S1-C1): a
//! comment header, the dialect's preamble, the spindle on, the moves as `G0`, `G1`, `G2` and `G3`
//! with only the changed axes, each tool change and each Drill as the dialect's rules say, the
//! spindle off and the dialect's end. One move loop and one line rule for all of them.

mod canned;
pub mod canonical;
mod change_steps;
mod changer_write;
mod chords;
mod config;
mod dialects;
mod header;
mod m6_change;
mod manual_change;
mod pass_starts;
mod program;
mod rules;
mod setup_change;
mod switch;
pub(crate) mod text;
mod writer;

use crate::units::{FeedMmMin, Rpm};

pub use canned::{PECK_CLEAR_MM, PECK_REENTRY_MM};
pub use change_steps::{
    ChangeStep, DEFAULT_CHANGE_HEIGHT_MM, DEFAULT_SPIN_UP_S, REMOVE_CLIP, change_steps, change_text,
};
pub use changer_write::SET_Z_AGAIN;
pub use chords::CHORD_TOLERANCE;
pub use config::{
    AirChoice, AirFlow, AirOutput, ChangeDescription, Changer, ChangerPath, ConfigHeader, Coord,
    Drawbar, DrawbarWord, FORMAT_NEWEST, FormatError, HookId, LaserSection, MAX_OUTPUTS,
    MachineConfig, Measure, OutputEntry, OutputKind, OutputName, OutputNo, OutputTarget,
    PauseProbe, PinNo, Pocket, Sensor, SpindleSection, WorkXy, Xy, check_format,
};
pub use dialects::{Dialect, KEY_PREFIX};
pub use pass_starts::{PassStart, pass_starts};
pub use program::{
    ArcTo, Block, ChangeNumbers, ChangePlan, DrillCycle, Extra, Header, HoldKind, HoldText,
    JobMarks, JobTool, Mm, Move, MoveKind, Origins, Program, Step, ToolRun, WorkPoint, Written,
    WrittenHold, arc_length,
};
pub use rules::CommentStyle;
pub use switch::{OutputWord, Switch};
pub use text::{MAX_LINE, comment, number, written};

use header::header_lines;
use rules::{ArcWords, ChangeStyle, DrillStyle, Rules};
use writer::Writer;

/// `{name}` of `line` replaced by each value: the maker's header and footer lines.
pub(crate) fn fill(line: &str, values: &[(&str, String)]) -> String {
    let mut out = line.to_owned();
    for (name, value) in values {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

/// The text of `program` in `dialect` with the header `header` and the spindle at `rpm` at the
/// start. With a `plan` the changes are written from its typed steps (a described change or the
/// changer); without one each change is the dialect's own. The same program writes the same bytes
/// (criterion 14).
#[must_use]
pub fn write(
    program: &Program,
    header: &Header<'_>,
    dialect: Dialect,
    rpm: Rpm,
    plan: Option<&ChangePlan>,
) -> Written {
    let rules = dialect.rules();
    let planned =
        plan.is_some() && (program.changes() > 0 || plan.is_some_and(|p| p.reference.is_some()));
    let mut w = Writer::new(rules);
    let mut ctx = setup_change::Ctx {
        spin_up: header.change.spin_up,
        holds: Vec::new(),
    };
    let safe = header.safe.0;
    let mut i = write_start(
        &mut w,
        program,
        header,
        rpm,
        plan.map(|p| (p, &mut ctx)),
        planned,
    );
    let values = [
        (
            "tool",
            program.runs.first().map_or(1, |run| run.number).to_string(),
        ),
        ("rpm", rpm.get().to_string()),
    ];
    let mut changes = program.runs.iter().enumerate().skip(1).peekable();
    let mut extras = program.extras.iter().enumerate().peekable();
    let origins = &program.origins;
    let origin_of = |list: &[u32], k: usize| list.get(k).copied().unwrap_or(0);
    let mut changes_done = 0;
    // The speed the spindle runs at (`None`: it is off) and the operation the last move belonged
    // to (`adrs.md` MR7).
    let mut running = Some(rpm);
    let mut last_operation = None;
    let (mut counted, mut line_count) = (0, 0);
    let mut lines: Vec<usize> = Vec::with_capacity(program.moves.len());
    while i < program.moves.len() {
        while let Some((k, (_, extra))) = extras.next_if(|(_, (before, _))| *before <= i) {
            w.own(origin_of(&origins.extras, k));
            w.extra(extra, &mut running);
        }
        let new_operation = last_operation != Some(program.moves[i].operation);
        last_operation = Some(program.moves[i].operation);
        let due = changes.next_if(|(_, r)| r.first_move == i);
        if let Some((_, run)) = due {
            running = Some(run.tool.rpm);
        } else if new_operation
            && let Some(&speed) = program.speeds.get(program.moves[i].operation)
            && running != Some(speed)
        {
            // Two operations of one tool at different speeds: `M3 S` while the spindle runs. No
            // dwell: the file of one tool stays the same whatever the change fields say
            // (`specs/0161-cnc-output` criterion 81).
            running = Some(speed);
            w.own(origin_of(&origins.operations, program.moves[i].operation));
            w.line(&format!("M3 S{}", speed.get()));
        }
        if let Some((k, run)) = due {
            w.own(origin_of(&origins.runs, k));
            let at = ChangeAt {
                header,
                run,
                first: program.moves.get(i),
                safe,
            };
            let block = plan.and_then(|p| p.changes.get(changes_done));
            write_due_change(&mut w, block.map(|b| (b, &mut ctx)), &at);
            changes_done += 1;
        }
        w.own(origin_of(&origins.moves, i));
        i = write_move(&mut w, program, i);
        line_count += w.out[counted..].matches('\n').count();
        counted = w.out.len();
        lines.resize(i, line_count);
    }
    for (k, (_, extra)) in extras {
        w.own(origin_of(&origins.extras, k));
        w.extra(extra, &mut running);
    }
    w.own(origins.off);
    w.line("M5");
    w.own(origins.retract);
    w.line(&format!("G0 Z{}", number(safe)));
    w.own(0);
    for line in header.footer_lines {
        w.line(&fill(line, &values));
    }
    w.own(origins.end);
    for line in rules.end {
        w.line(line);
    }
    let line_origins = w.line_origins();
    Written {
        text: w.out,
        holds: ctx.holds,
        move_lines: lines,
        line_origins,
    }
}

/// The lines of the move at `i` (a Drill's whole canned cycle with it); the index of the next.
fn write_move(w: &mut Writer, program: &Program, mut i: usize) -> usize {
    let rules = w.rules;
    let m = &program.moves[i];
    // The start and the spots of the reference marks are plain moves, also when the first
    // operation drills: its cycle begins after them. The start names every axis it moves (the
    // writer holds no position yet), so a translated program and a generated one write alike.
    let in_marks = i == 0 || program.marks.is_some_and(|k| i <= k.last);
    let cycle = program
        .drills
        .get(m.operation)
        .copied()
        .flatten()
        .filter(|_| !in_marks);
    if let (DrillStyle::Canned, Some(cycle)) = (rules.drill, cycle) {
        i = canned::write(w, &program.moves, i, cycle);
    } else {
        let feed = m.feed.map(FeedMmMin::get);
        if let Some(arc) = m.arc {
            let climbs = w.at[2] != Some(text::micrometres(m.to.z()));
            match rules.arcs {
                ArcWords::Helical => w.arc(m.to, arc.centre, arc.clockwise, feed),
                ArcWords::FlatArcs if !climbs => w.arc(m.to, arc.centre, arc.clockwise, feed),
                ArcWords::FlatArcs | ArcWords::Chords => {
                    w.chords(m.to, arc.centre, arc.clockwise, feed);
                }
            }
        } else {
            let to = [Some(m.to.x()), Some(m.to.y()), Some(m.to.z())];
            w.motion(m.kind == MoveKind::Rapid, to, feed);
        }
        i += 1;
    }
    i
}

/// The file's start: the header comment, the dialect's preamble, the program header lines, the
/// first tool's load and, for a sensor, the reference run before the spindle starts (ADR 5r7c
/// decision 6). The index of the first move the loop writes.
fn write_start(
    w: &mut Writer,
    program: &Program,
    header: &Header<'_>,
    rpm: Rpm,
    plan: Option<(&ChangePlan, &mut setup_change::Ctx)>,
    planned: bool,
) -> usize {
    let rules = w.rules;
    header_lines(header, &program.runs, &rules, planned, &mut w.out);
    for line in rules.preamble {
        w.line(line);
    }
    if program.work_offset {
        w.line("G54");
    }
    // The header lines: after the dialect's own start-up lines, before the first tool load or
    // spindle word (ADR hg07, S3-C1); `{tool}` and `{rpm}` are the first run's (S3-C6).
    let first_tool = program.runs.first().map_or(1, |run| run.number);
    let values = [
        ("tool", first_tool.to_string()),
        ("rpm", rpm.get().to_string()),
    ];
    for line in header.header_lines {
        w.line(&fill(line, &values));
    }
    if plan.is_none()
        && let ChangeStyle::M6(offset) = rules.change
    {
        let first = program.runs.first().map_or(1, |run| run.number);
        w.own(program.origins.runs.first().copied().unwrap_or(0));
        m6_change::load(w, first, offset);
        w.own(0);
    }
    let safe = header.safe.0;
    // Scenario C: a stale offset is cleared, and the first tool is the reference, probed before
    // the spindle starts.
    let mut i = 0;
    if let Some((plan, ctx)) = plan
        && let Some(reference) = &plan.reference
        && !program.runs.is_empty()
    {
        w.line("G49");
        let first = program.moves.get(1);
        setup_change::write_block(w, ctx, reference, first, safe);
        if first.is_some() {
            i = 1;
        }
    }
    w.own(program.origins.start);
    let word = if program.start_reverse { "M4" } else { "M3" };
    w.line(&format!("{word} S{}", rpm.get()));
    w.own(0);
    i
}

/// Where a change happens: the run it picks and the move the cut resumes with.
#[derive(Clone, Copy)]
struct ChangeAt<'a> {
    header: &'a Header<'a>,
    run: &'a ToolRun,
    first: Option<&'a Move>,
    safe: f64,
}

/// The lines of one tool change: from the typed steps of the plan's block, or as the dialect's
/// manual pause or `M6` says. The block's change writes its own return and spin-up.
fn write_due_change(
    w: &mut Writer,
    block: Option<(&Block, &mut setup_change::Ctx)>,
    at: &ChangeAt<'_>,
) {
    let ChangeAt {
        header,
        run,
        first,
        safe,
        ..
    } = *at;
    if let Some((block, ctx)) = block {
        setup_change::write_block(w, ctx, block, first, safe);
        return;
    }
    match w.rules.change {
        ChangeStyle::ManualPause { .. } => manual_change::write(w, &header.change, run, safe),
        ChangeStyle::M6(offset) => m6_change::write(w, &header.change, run, safe, offset),
    }
}
