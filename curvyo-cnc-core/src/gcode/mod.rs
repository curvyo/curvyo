//! The G-code of a CNC job in every dialect (`specs/0161-cnc-output` criteria 12 to 14, 75, 76
//! and 84 to 88, `adrs.md` CN4, CN27, CN33): a comment header, the dialect's preamble, the
//! spindle on, the moves as `G0`, `G1`, `G2` and `G3` with only the changed axes, each tool
//! change and each Drill as the dialect's rules say, the spindle off and the dialect's end. One move loop
//! and one line rule for all of them.

mod canned;
mod changer_write;
mod chords;
mod dialects;
mod frame;
mod m6_change;
mod manual_change;
mod rules;
mod setup_change;
mod text;

use std::collections::BTreeMap;

use curvyo_document_core::Length;
use curvyo_library_core::{ProgramLines, fill};

use crate::change_sequence::Occasion;
use crate::change_setup::{ChangeSetup, MachineZ, Scenario, StockTop};
use crate::changer_setup::{ChangerError, ChangerPath, ChangerSetup};

use crate::job_moves::{CncJob, MoveKind};
use crate::tool_change::ToolChange;
use crate::tool_runs::ToolRun;
use crate::tools::{Tool, ToolKind};
use crate::units::{FeedMmMin, Rpm};
use crate::work::WorkPoint;

pub use dialects::OutputFormat;
pub use frame::{FRAME_FEED_MM_MIN, FrameHeader, FrameShape, frame_outline, write_frame};
use rules::{ArcWords, ChangeStyle, DrillStyle, DwellUnit, Rules, rules};
pub use setup_change::{SetupWrite, WrittenHold};
pub use text::{MAX_LINE, number, written};

/// What the header names.
#[derive(Debug, Clone, Copy)]
pub struct GcodeHeader<'a> {
    /// The page's name.
    pub page: &'a str,
    /// The job's tool when it runs one (a job of several names each run's).
    pub tool: &'a Tool,
    /// The safe height above the top of the material.
    pub safe: Length,
    /// The profile's tool change and probe values.
    pub change: &'a ToolChange,
    /// The profile's header and footer lines (ADR hg07); none writes today's file.
    pub program: &'a ProgramLines,
}

/// How the header describes `tool`.
fn tool_text(tool: &Tool) -> String {
    match tool.kind {
        ToolKind::Flat | ToolKind::Ball => {
            format!("{}, {} flutes", tool.name(), tool.flutes.get())
        }
        ToolKind::Drill => tool.name(),
        // The degree sign is no plain ASCII: the header spells it out.
        ToolKind::VBit => format!(
            "V-bit {} deg, {} mm, tip {} mm",
            tool.angle.get(),
            tool.diameter.get(),
            number(tool.tip.get())
        ),
    }
}

fn header_lines(
    h: &GcodeHeader<'_>,
    runs: &[ToolRun],
    rules: &Rules,
    planned: bool,
    out: &mut String,
) {
    let mut lines = vec![format!("Curvyo CNC job: {}", h.page)];
    if runs.len() > 1 {
        // One line per tool in run order (CN27).
        let mut named: Vec<usize> = Vec::new();
        for run in runs {
            if !named.contains(&run.number) {
                named.push(run.number);
                lines.push(format!("T{}: {}", run.number, tool_text(&run.tool)));
            }
        }
    } else {
        lines.push(format!("Tool: {}", tool_text(h.tool)));
    }
    lines.push("Work zero: front left corner of the page, Z 0 on top of the material".to_owned());
    lines.extend(rules.note.map(str::to_owned));
    if planned {
        lines.push(setup_change::HOMED_NOTE.to_owned());
    }
    for line in lines {
        out.push_str(&text::comment(rules.comment, &line));
        out.push('\n');
    }
}

/// `value` as a whole number: half away from zero, never negative.
fn whole(value: f64) -> String {
    // invariant: dwells are small non-negative numbers of seconds
    #[allow(clippy::cast_possible_truncation)]
    let n = value.round().max(0.0) as i64;
    n.to_string()
}

/// The text written so far and what the controller holds: the last X, Y and Z and feed written
/// in micrometres (`None`: unknown, as after a probe or a canned cycle).
struct Writer {
    out: String,
    at: [Option<i64>; 3],
    feed: Option<i64>,
    rules: Rules,
}

impl Writer {
    fn line(&mut self, text: &str) {
        self.out.push_str(text);
        self.out.push('\n');
    }

    /// Appends ` <letter><value>`.
    fn word(&mut self, letter: char, um: i64) {
        self.out.push(' ');
        self.out.push(letter);
        text::push_micrometres(&mut self.out, um);
    }

    /// Appends the feed word when `feed` differs from the one the controller holds.
    fn feed_word(&mut self, feed: Option<f64>) {
        if let Some(f) = feed.map(text::micrometres)
            && Some(f) != self.feed
        {
            self.feed = Some(f);
            self.word('F', f);
        }
    }

    /// A `G0` or `G1` to `to` with only the changed axes, and the feed when it changed; nothing
    /// when no axis changes.
    fn motion(&mut self, rapid: bool, to: [Option<f64>; 3], feed: Option<f64>) {
        let start = self.out.len();
        self.out.push_str(if rapid { "G0" } else { "G1" });
        let mut moved = false;
        for (i, axis) in ['X', 'Y', 'Z'].into_iter().enumerate() {
            if let Some(v) = to[i].map(text::micrometres)
                && Some(v) != self.at[i]
            {
                self.word(axis, v);
                self.at[i] = Some(v);
                moved = true;
            }
        }
        if moved {
            self.feed_word(feed);
            self.out.push('\n');
        } else {
            self.out.truncate(start);
        }
    }

    /// A `G2` or `G3` to `to` around `centre` (criterion 88): X and Y always, I and J from the
    /// written start to the centre.
    fn arc(&mut self, to: WorkPoint, centre: WorkPoint, clockwise: bool, feed: Option<f64>) {
        let um = text::micrometres;
        let start = [self.at[0].unwrap_or(0), self.at[1].unwrap_or(0)];
        #[allow(clippy::cast_precision_loss)] // exact: micrometres far below 2^53
        let mm = |v: i64| v as f64 / 1000.0;
        let end = [um(to.x()), um(to.y())];
        let offset = [um(centre.x() - mm(start[0])), um(centre.y() - mm(start[1]))];
        self.out.push_str(if clockwise { "G2" } else { "G3" });
        self.word('X', end[0]);
        self.word('Y', end[1]);
        self.word('I', offset[0]);
        self.word('J', offset[1]);
        let z = um(to.z());
        if Some(z) != self.at[2] {
            self.word('Z', z);
            self.at[2] = Some(z);
        }
        self.feed_word(feed);
        self.out.push('\n');
        self.at[0] = Some(end[0]);
        self.at[1] = Some(end[1]);
    }

    /// `G4` for `seconds` in the dialect's unit.
    fn dwell(&mut self, seconds: f64) {
        let line = match self.rules.dwell {
            DwellUnit::Seconds => format!("G4 P{}", number(seconds)),
            DwellUnit::SecondsWithPoint => {
                let p = number(seconds);
                let point = if p.contains('.') { "" } else { ".0" };
                format!("G4 P{p}{point}")
            }
            DwellUnit::Milliseconds => format!("G4 P{}", whole(seconds * 1000.0)),
            DwellUnit::SecondsWord => format!("G4 S{}", whole(seconds.ceil())),
        };
        self.line(&line);
    }
}

/// The G-code of `job` in `format` with the header `header` and the spindle at `rpm` at the
/// start; each tool change and Drill as the dialect's rules say (criteria 75, 76, 86, 87). The
/// same job writes the same bytes (criterion 14); a GRBL job of one tool writes what slice 1
/// wrote, arcs aside (criteria 81, 88).
#[must_use]
pub fn write_gcode(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    format: OutputFormat,
    rpm: Rpm,
) -> String {
    write(job, header, format, rpm, None, None)
}

/// The G-code of `job` written with the tool-change description `setup` (`specs/3q0n` slice 7,
/// ADR 5r7c): the change of each tool and, for a sensor, the reference run of the first tool, as
/// [`crate::sequence`] says. A format outside the GRBL family ignores the description and writes
/// [`write_gcode`]'s text (S7-C21). `stock` gives scenario D its touch point. The holds name the
/// `M0` lines for the guide's plan.
#[must_use]
pub fn write_gcode_setup(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    setup: &ChangeSetup,
    stock: Option<&StockTop>,
    format: OutputFormat,
    rpm: Rpm,
) -> SetupWrite {
    if !format.uses_change_setup() {
        return SetupWrite {
            text: write_gcode(job, header, format, rpm),
            holds: Vec::new(),
            move_lines: move_lines(job, header, format, rpm),
        };
    }
    let mut ctx = setup_change::Ctx {
        setup,
        changer: None,
        raised: &NO_RAISE,
        z_top: 0.0,
        changes_done: 0,
        stock,
        spin_up: header.change.spin_up,
        holds: Vec::new(),
    };
    let mut lines = Vec::with_capacity(job.moves.len());
    let text = write(job, header, format, rpm, Some(&mut lines), Some(&mut ctx));
    SetupWrite {
        text,
        holds: ctx.holds,
        move_lines: lines,
    }
}

/// The G-code of `job` written through the changer `changer` (`specs/3q0n` slice 9, ADR qyhc):
/// path 1 writes the moves of S9-C2 for each change and the first tool's reference run on the
/// sensor; path 2 (the controller's macro) and a format outside the GRBL family write
/// [`write_gcode`]'s text, whose `T<n> M6` the controller runs (S9-C8).
///
/// # Errors
/// [`ChangerError::NoPocket`] naming the first tool of the job that no pocket holds; nothing is
/// written then (a position is never invented).
pub fn write_gcode_changer(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    changer: &ChangerSetup,
    stock: Option<&StockTop>,
    format: OutputFormat,
    rpm: Rpm,
) -> Result<SetupWrite, ChangerError> {
    write_gcode_changer_raised(job, header, changer, stock, &NO_RAISE, format, rpm)
}

/// No change has a raised safe Z.
static NO_RAISE: BTreeMap<usize, MachineZ> = BTreeMap::new();

/// [`write_gcode_changer`] with the safe Z of some changes raised (`raised`, by the change's index,
/// 0 is the first change; S9-C4): that change's XY moves, pocket approach and probe start use the
/// higher Z, and its probe may go as much further down. A raise never goes above Z 0, the top
/// of GRBL's machine space; [`write_gcode_changer_within`] names another top.
///
/// # Errors
/// As [`write_gcode_changer`].
pub fn write_gcode_changer_raised(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    changer: &ChangerSetup,
    stock: Option<&StockTop>,
    raised: &BTreeMap<usize, MachineZ>,
    format: OutputFormat,
    rpm: Rpm,
) -> Result<SetupWrite, ChangerError> {
    write_gcode_changer_within(job, header, changer, stock, (raised, 0.0), format, rpm)
}

/// [`write_gcode_changer_raised`] with the machine's `z_top` (the Z travel's highest machine Z): a
/// raised safe Z above it is written at `z_top` (the editor offers none, a hand-made one is
/// clamped rather than sent to a controller that would refuse the move, S9-C4).
///
/// # Errors
/// As [`write_gcode_changer`].
pub fn write_gcode_changer_within(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    changer: &ChangerSetup,
    stock: Option<&StockTop>,
    (raised, z_top): (&BTreeMap<usize, MachineZ>, f64),
    format: OutputFormat,
    rpm: Rpm,
) -> Result<SetupWrite, ChangerError> {
    if changer.path == ChangerPath::ControllerMacro || !format.uses_change_setup() {
        return Ok(SetupWrite {
            text: write_gcode(job, header, format, rpm),
            holds: Vec::new(),
            move_lines: move_lines(job, header, format, rpm),
        });
    }
    let tools: Vec<u32> = job
        .runs
        .iter()
        .map(|r| u32::try_from(r.number).unwrap_or(u32::MAX))
        .collect();
    changer.check_tools(&tools)?;
    let sensor = changer.as_sensor_setup();
    let mut ctx = setup_change::Ctx {
        setup: &sensor,
        changer: Some(changer),
        raised,
        z_top,
        changes_done: 0,
        stock,
        spin_up: header.change.spin_up,
        holds: Vec::new(),
    };
    let mut lines = Vec::with_capacity(job.moves.len());
    let text = write(job, header, format, rpm, Some(&mut lines), Some(&mut ctx));
    Ok(SetupWrite {
        text,
        holds: ctx.holds,
        move_lines: lines,
    })
}

/// Per move of `job`, the line of [`write_gcode`]'s text (from 1) that writes it: a move that
/// writes nothing reads the line before, a canned cycle's moves its cycle line (the warnings of
/// `specs/0161-cnc-output` criterion 110).
#[must_use]
pub fn move_lines(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    format: OutputFormat,
    rpm: Rpm,
) -> Vec<usize> {
    let mut lines = Vec::with_capacity(job.moves.len());
    let _ = write(job, header, format, rpm, Some(&mut lines), None);
    lines
}

/// The file's start: the header comment, the dialect's preamble, the program header lines, the
/// first tool's load and, for a sensor, the reference run before the spindle starts (ADR 5r7c
/// decision 6). The index of the first move the loop writes.
fn write_start(
    w: &mut Writer,
    job: &CncJob,
    header: &GcodeHeader<'_>,
    rpm: Rpm,
    setup: Option<&mut setup_change::Ctx<'_>>,
    planned: bool,
) -> usize {
    let rules = w.rules;
    let reference = setup
        .as_deref()
        .is_some_and(|c| c.setup.scenario() == Scenario::Sensor);
    header_lines(header, &job.runs, &rules, planned, &mut w.out);
    for line in rules.preamble {
        w.line(line);
    }
    // The header lines: after the dialect's own start-up lines, before the first tool load or
    // spindle word (ADR hg07, S3-C1); `{tool}` and `{rpm}` are the first run's (S3-C6).
    let first_tool = job.runs.first().map_or(1, |run| run.number);
    let values = [
        ("tool", first_tool.to_string()),
        ("rpm", rpm.get().to_string()),
    ];
    for line in &header.program.header {
        w.line(&fill(line, &values));
    }
    if setup.is_none()
        && let ChangeStyle::M6(offset) = rules.change
    {
        let first = job.runs.first().map_or(1, |run| run.number);
        m6_change::load(w, first, offset);
    }
    let safe = header.safe.as_mm();
    // Scenario C: a stale offset is cleared, and the first tool is the reference, probed before
    // the spindle starts.
    let mut i = 0;
    if let Some(ctx) = setup.filter(|_| reference)
        && let Some(run) = job.runs.first()
    {
        w.line("G49");
        let first = job.moves.get(1);
        setup_change::write_change(w, ctx, Occasion::Reference, run, first, safe);
        if first.is_some() {
            i = 1;
        }
    }
    w.line(&format!("M3 S{}", rpm.get()));
    i
}

/// Where a change happens: the run before it and the run it picks, the move the cut resumes with.
#[derive(Clone, Copy)]
struct ChangeAt<'a> {
    header: &'a GcodeHeader<'a>,
    previous: &'a ToolRun,
    run: &'a ToolRun,
    first: Option<&'a crate::job_moves::Move>,
    safe: f64,
}

/// The lines of one tool change: through the changer's magazine, from the description's steps, or
/// as the dialect's manual pause or `M6` says. The description's change writes its own return and
/// spin-up.
fn write_due_change(w: &mut Writer, setup: Option<&mut setup_change::Ctx<'_>>, at: &ChangeAt<'_>) {
    let ChangeAt {
        header,
        previous,
        run,
        first,
        safe,
    } = *at;
    if let Some(ctx) = setup {
        if ctx.changer.is_some() {
            changer_write::write_changer_change(w, ctx, previous, run, first, safe);
        } else {
            setup_change::write_change(w, ctx, Occasion::Change, run, first, safe);
        }
        return;
    }
    match w.rules.change {
        ChangeStyle::ManualPause { .. } => manual_change::write(w, header.change, run, safe),
        ChangeStyle::M6(offset) => m6_change::write(w, header.change, run, safe, offset),
    }
}

fn write(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    format: OutputFormat,
    rpm: Rpm,
    mut lines: Option<&mut Vec<usize>>,
    mut setup: Option<&mut setup_change::Ctx<'_>>,
) -> String {
    let rules = rules(format);
    let reference = setup
        .as_deref()
        .is_some_and(|c| c.setup.scenario() == Scenario::Sensor);
    let planned = setup.is_some() && (job.changes() > 0 || reference);
    let mut w = Writer {
        out: String::new(),
        at: [Some(0); 3],
        feed: None,
        rules,
    };
    let safe = header.safe.as_mm();
    let mut i = write_start(&mut w, job, header, rpm, setup.as_deref_mut(), planned);
    let values = [
        (
            "tool",
            job.runs.first().map_or(1, |run| run.number).to_string(),
        ),
        ("rpm", rpm.get().to_string()),
    ];
    let mut changes = job.runs.iter().skip(1).peekable();
    // The speed the spindle runs at and the operation the last move belonged to (`adrs.md` MR7).
    let mut running = rpm;
    let mut last_operation = None;
    let (mut counted, mut line_count) = (0, 0);
    while i < job.moves.len() {
        let new_operation = last_operation != Some(job.moves[i].operation);
        last_operation = Some(job.moves[i].operation);
        let due = changes.next_if(|r| r.first_move == i);
        if let Some(run) = due {
            running = run.tool.rpm;
        } else if new_operation
            && let Some(&speed) = job.speeds.get(job.moves[i].operation)
            && speed != running
        {
            // Two operations of one tool at different speeds: `M3 S` while the spindle runs. No
            // dwell: the file of one tool stays the same whatever the change fields say
            // (`specs/0161-cnc-output` criterion 81).
            running = speed;
            w.line(&format!("M3 S{}", speed.get()));
        }
        if let Some(run) = due {
            let previous = &job.runs[job
                .runs
                .iter()
                .position(|r| r.first_move == run.first_move)
                .map_or(0, |n| n.saturating_sub(1))];
            let at = ChangeAt {
                header,
                previous,
                run,
                first: job.moves.get(i),
                safe,
            };
            write_due_change(&mut w, setup.as_deref_mut(), &at);
        }
        let m = &job.moves[i];
        let cycle = job.drills.get(m.operation).copied().flatten();
        if let (DrillStyle::Canned, Some(cycle)) = (rules.drill, cycle) {
            i = canned::write(&mut w, &job.moves, i, cycle, safe);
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
        if let Some(lines) = lines.as_deref_mut() {
            line_count += w.out[counted..].matches('\n').count();
            counted = w.out.len();
            lines.resize(i, line_count);
        }
    }
    w.line("M5");
    w.line(&format!("G0 Z{}", number(safe)));
    for line in &header.program.footer {
        w.line(&fill(line, &values));
    }
    for line in rules.end {
        w.line(line);
    }
    w.out
}
