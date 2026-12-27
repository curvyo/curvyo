//! The typed program the writers read (`specs/bkdk-canonical-machine-interface` S1-C1, ADR g155):
//! the moves of a job in work coordinates, its tool runs, its drill cycles, and what a tool
//! change is written from. Everything here is data; no type of a Curvyo crate is used.

use std::ops::RangeInclusive;

use crate::units::{Depth, FeedMmMin, Peck, PlateMm, ProbeFeedMmMin, Rpm, SpinUpS};

/// A point in work coordinates, in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkPoint {
    x: f64,
    y: f64,
    z: f64,
}

impl WorkPoint {
    /// The point `(x, y, z)` in mm.
    #[must_use]
    pub const fn mm(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// X in mm.
    #[must_use]
    pub const fn x(self) -> f64 {
        self.x
    }

    /// Y in mm.
    #[must_use]
    pub const fn y(self) -> f64 {
        self.y
    }

    /// Z in mm (0 on top of the material).
    #[must_use]
    pub const fn z(self) -> f64 {
        self.z
    }

    /// The same point at height `z`.
    #[must_use]
    pub const fn at_z(self, z: f64) -> Self {
        Self { z, ..self }
    }

    /// The distance to `other` in mm.
    #[must_use]
    pub fn distance(self, other: Self) -> f64 {
        let (dx, dy, dz) = (other.x - self.x, other.y - self.y, other.z - self.z);
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

/// What a move is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveKind {
    /// `G0` at the machine's rates.
    Rapid,
    /// `G1` down into the material at the plunge feed.
    Plunge,
    /// `G1` along the loop at the cutting feed.
    Cut,
    /// `G1`, `G2` or `G3` with XY motion and a falling Z at the plunge feed: a ramp leg or a half
    /// turn of a helix (`specs/bn46-cnc-flat-and-round-operations` FR5).
    Ramp,
    /// `G1` down into the material at the plunge feed: the spot of a reference mark
    /// (`specs/x0k2-continue-job` criterion 39). It is no pass of an operation.
    Mark,
}

/// A cutting move's circular arc in the XY plane (criterion 88): written as `G2` or `G3`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArcTo {
    /// The centre in work coordinates, on the written 3-decimal numbers (`adrs.md` CN34).
    pub centre: WorkPoint,
    /// Clockwise in work coordinates (`G2`), else counter-clockwise (`G3`).
    pub clockwise: bool,
}

/// One move to a work point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Move {
    /// What it is.
    pub kind: MoveKind,
    /// Where it ends.
    pub to: WorkPoint,
    /// The feed of a `G1`; `None` for a rapid.
    pub feed: Option<FeedMmMin>,
    /// The operation's index in the job's list.
    pub operation: usize,
    /// The pass it belongs to, from 1; 0 for a rapid between passes.
    pub pass: u32,
    /// The arc it runs along from the move before; `None`: a straight line.
    pub arc: Option<ArcTo>,
}

impl Move {
    /// Its length in mm from `from`: along its arc, else straight.
    #[must_use]
    pub fn length_from(&self, from: WorkPoint) -> f64 {
        match self.arc {
            Some(arc) => arc_length(from, self.to, arc),
            None => from.distance(self.to),
        }
    }
}

/// What a Drill operation drills (criterion 87): written as a canned cycle where the dialect has
/// one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrillCycle {
    /// How deep each hole goes.
    pub depth: Depth,
    /// The peck; 0 drills in one plunge.
    pub peck: Peck,
    /// The retract plane `R` above Z 0 (the generator's is [`super::PECK_CLEAR_MM`]).
    pub retract: Mm,
}

/// Where the two reference spots are in a job's moves and where their centres lie
/// (`specs/x0k2-continue-job` criterion 39, adrs X14).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JobMarks {
    /// The index of the first move of the first spot.
    pub first: usize,
    /// The index of the last move of the second spot.
    pub last: usize,
    /// The centres in work coordinates: mark 1, then mark 2.
    pub centres: [WorkPoint; 2],
}

/// The length in mm of the arc `arc` from `from` to `to`.
#[must_use]
pub fn arc_length(from: WorkPoint, to: WorkPoint, arc: ArcTo) -> f64 {
    let c = (arc.centre.x(), arc.centre.y());
    let (a, b) = (
        (from.x() - c.0, from.y() - c.1),
        (to.x() - c.0, to.y() - c.1),
    );
    let mut sweep = (a.0 * b.1 - a.1 * b.0).atan2(a.0 * b.0 + a.1 * b.1);
    if arc.clockwise {
        sweep = -sweep;
    }
    if sweep < 0.0 {
        sweep += std::f64::consts::TAU;
    }
    let r = (a.0 * a.0 + a.1 * a.1).sqrt();
    let dz = to.z() - from.z();
    ((r * sweep).powi(2) + dz * dz).sqrt()
}

/// A length in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Mm(pub f64);

/// One tool of the job as the writer needs it: its names and its speed.
#[derive(Debug, Clone, PartialEq)]
pub struct JobTool {
    /// The tool's name, as the change pause names it ("Tool change: T2 Drill 3 mm").
    pub name: String,
    /// The header's description of it ("Flat 3 mm, 2 flutes").
    pub description: String,
    /// Its spindle speed.
    pub rpm: Rpm,
}

/// A run of one tool, from its first move on.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolRun {
    /// The T number.
    pub number: usize,
    /// The index of the run's first move.
    pub first_move: usize,
    /// The tool.
    pub tool: JobTool,
}

/// A word of a canonical program that the typed moves do not carry: written before the move
/// `before` (the moves' count: after the last), in the dialect's spelling.
#[derive(Debug, Clone, PartialEq)]
pub enum Extra {
    /// `G4`: a dwell of this many seconds.
    Dwell(f64),
    /// `M0`: the program's own pause (a change's pause is the change's).
    Pause,
    /// `M5` inside the job.
    SpindleOff,
    /// `M3 S` or `M4 S` inside the job, written as it stands.
    SpindleOn {
        /// `M4`: counter-clockwise.
        reverse: bool,
        /// The speed.
        rpm: Rpm,
    },
    /// `M7`, `M8` or `M9`.
    Coolant(super::canonical::Coolant),
    /// An output change: a pin word with the pin's number, or a hook's dwell and marker.
    Switch(super::switch::Switch),
}

/// Where each line of a written program comes from: the 1-based index of the canonical
/// instruction that asked for it, or 0 for what the writer adds (the typed program of a generator
/// carries none, and every line then names 0).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Origins {
    /// Per move.
    pub moves: Vec<u32>,
    /// Per tool run: its `T<n> M6`.
    pub runs: Vec<u32>,
    /// Per operation: the spindle word that set its speed.
    pub operations: Vec<u32>,
    /// Per extra.
    pub extras: Vec<u32>,
    /// The first spindle word, written before the first move.
    pub start: u32,
    /// The `M5` the job ends with.
    pub off: u32,
    /// The raise to the safe height the job ends with.
    pub retract: u32,
    /// The program's end.
    pub end: u32,
}

/// The typed program of a spindle job: the moves in work coordinates and what the writer needs
/// to give them words. The CNC generator makes it; nothing in it names a dialect.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Program {
    /// The moves from the start, the head at work zero.
    pub moves: Vec<Move>,
    /// The runs of one tool in run order.
    pub runs: Vec<ToolRun>,
    /// Per operation, a Drill's cycle; `None` for the other kinds.
    pub drills: Vec<Option<DrillCycle>>,
    /// Per operation, the spindle speed it runs at.
    pub speeds: Vec<Rpm>,
    /// The two reference spots the job makes first, `None` for a job without marks.
    pub marks: Option<JobMarks>,
    /// The words of a canonical program between the moves, each with the index of the move it
    /// precedes, in order.
    pub extras: Vec<(usize, Extra)>,
    /// Whether the spindle starts counter-clockwise (`M4`).
    pub start_reverse: bool,
    /// Whether the text selects the first work offset (`G54`).
    pub work_offset: bool,
    /// Where the lines come from.
    pub origins: Origins,
}

impl Program {
    /// How many tool changes the program makes.
    #[must_use]
    pub fn changes(&self) -> usize {
        self.runs.len().saturating_sub(1)
    }
}

/// The values of a tool change that the dialect's own change is written from (the manual pause
/// and the probe).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChangeNumbers {
    /// Where Z waits for the change, above Z = 0.
    pub change_height: Mm,
    /// The dwell after the spindle starts again.
    pub spin_up: SpinUpS,
    /// Whether each change re-zeroes Z on a probe plate.
    pub probe: bool,
    /// The plate's thickness.
    pub plate: PlateMm,
    /// The probe's feed.
    pub probe_feed: ProbeFeedMmMin,
    /// How far the probe moves down at most.
    pub probe_distance: Mm,
}

/// What a file's start and end say besides the moves.
#[derive(Debug, Clone, Copy)]
pub struct Header<'a> {
    /// The job's title line (data of the program: the generator words it).
    pub title: &'a str,
    /// The job's tool when it runs one (a job of several names each run's).
    pub tool: &'a JobTool,
    /// The safe height above the top of the material.
    pub safe: Mm,
    /// The tool change and probe values.
    pub change: ChangeNumbers,
    /// The maker's lines after the dialect's start-up lines (`{tool}` and `{rpm}` are filled).
    pub header_lines: &'a [String],
    /// The maker's lines before the dialect's end.
    pub footer_lines: &'a [String],
}

/// The three kinds of `M0` hold of a described tool change, and the changer's two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldKind {
    /// The change hold: the tool is changed here; its last You row is Measure (Release in A).
    Change,
    /// The measure hold after the probe: its last You row is Release.
    Measure,
    /// The hold after the reference run of scenario C: its Resume is Release.
    Reference,
    /// The changer's first hold: the old tool is out of the holder (slice 9).
    ToolOut,
    /// The changer's second hold: the new tool is in the holder (slice 9).
    ToolIn,
}

/// The comment of a hold: the writer words it from the block's tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldText {
    /// `"Tool change: T<n> <name>"`, with ". Fit the probe clip." when `clip`.
    ToolChange {
        /// Whether the change is measured on a plate with the clip.
        clip: bool,
    },
    /// "Remove the probe clip."
    RemoveClip,
    /// "Set Z again: no tool length offset".
    SetZAgain,
    /// `"Tool is out of the holder: T<old>"`.
    ToolOut,
    /// `"Tool is in the holder: T<new>"`.
    ToolIn,
}

/// One step of a described or changer change: a typed step, written as the lines of its dialect.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// The spindle stops.
    SpindleOff,
    /// A dwell in seconds.
    Dwell(f64),
    /// `G53 G0 X Y`: a rapid to a machine position.
    MachineXy(f64, f64),
    /// `G53 G0 Z`: a rapid in machine Z.
    MachineZ(f64),
    /// The drawbar word, then its dwell: the tool is let go.
    DrawbarOpen {
        /// The controller's word.
        word: &'static str,
        /// The dwell in seconds.
        dwell: f64,
    },
    /// `M9`, then its dwell: the tool is clamped.
    DrawbarClose {
        /// The dwell in seconds.
        dwell: f64,
    },
    /// The comment and `M0`.
    Hold {
        /// Which hold of the change.
        kind: HoldKind,
        /// What the comment says.
        text: HoldText,
        /// Whether the lines since the last hold are the measuring a retry writes again.
        measuring: bool,
    },
    /// `G0 X Y` in work coordinates, above the stock.
    WorkXy(f64, f64),
    /// `G91 G38.2 Z-<travel> F<feed>` and `G90`.
    Probe {
        /// The longest travel in mm.
        travel: f64,
        /// The feed.
        feed: ProbeFeedMmMin,
    },
    /// `G10 L20 P0 Z<plate>`.
    SetWorkZ(PlateMm),
    /// `M3 S` at the block's tool speed.
    SpindleOn,
    /// The spin-up dwell of the header's change values.
    SpinUp,
    /// XY at the safe Z, then Z down to the cut.
    Return,
}

/// The steps of one change, or of the reference run.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    /// The tool the change picks (its T number).
    pub tool: usize,
    /// That tool's name, as the change pause names it.
    pub name: String,
    /// The tool it replaces; the reference run has none.
    pub old_tool: Option<usize>,
    /// The speed the tool runs at.
    pub rpm: Rpm,
    /// Whether the block is the reference run, which ends at the first cut by itself.
    pub reference: bool,
    /// The steps in order.
    pub steps: Vec<Step>,
}

/// The steps a strategy gives the changes of a job: the lines of the dialect's own change are
/// not written then.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChangePlan {
    /// The reference run before the spindle starts (a sensor).
    pub reference: Option<Block>,
    /// One block per change, in run order.
    pub changes: Vec<Block>,
}

/// One `M0` hold of the written file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenHold {
    /// The 1-based line of the `M0`.
    pub line: u32,
    /// Which hold of a change it is.
    pub kind: HoldKind,
    /// The T number of the change (of the first tool for the reference run).
    pub tool: usize,
    /// For a measure or reference hold: the lines of the measuring, which a retry writes again.
    pub measure: Option<RangeInclusive<u32>>,
    /// Which hold of the change this is: 0 is the first.
    pub index: usize,
}

/// A written file.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    /// The file's text.
    pub text: String,
    /// The holds in file order.
    pub holds: Vec<WrittenHold>,
    /// Per move, the line that writes it: a move that writes nothing reads the line before, a
    /// canned cycle's moves their cycle line.
    pub move_lines: Vec<usize>,
    /// Per line of the text, the origin it names (the program's [`Origins`]; 0 for a line the
    /// writer adds).
    pub line_origins: Vec<u32>,
}
