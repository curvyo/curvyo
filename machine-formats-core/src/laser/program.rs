//! The typed program of a laser job as the GRBL writer reads it (`specs/bkdk-canonical-machine-interface`
//! S1-C2, ADR g155): the moves in machine micrometres with every number resolved, the blocks with
//! their air, the raster sweeps and the header's facts. The laser generator makes it; nothing in
//! it names a dialect.

use crate::gcode::Switch;

/// A point in machine micrometres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Um {
    /// X.
    pub x: i64,
    /// Y.
    pub y: i64,
}

impl Um {
    /// The point `(x, y)`.
    #[must_use]
    pub const fn new(x: i64, y: i64) -> Self {
        Self { x, y }
    }
}

/// `um` micrometres in millimetres.
#[must_use]
pub fn mm_of_um(um: i64) -> f64 {
    #[allow(clippy::cast_precision_loss)] // invariant: coordinates are far below 2^53 µm
    let mm = um as f64 / 1000.0;
    mm
}

/// One run of a raster sweep: where it ends and its power in tenths of a percent (0 for laser
/// off). The generator resolves the image level to a power with [`run_power`]; the canonical
/// program (E5) carries the power, so no level is lost on the way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SweepRun {
    /// Where the run ends, in machine micrometres.
    pub to: Um,
    /// Its power in tenths of a percent.
    pub tenths: u16,
}

/// The power of a run of level `level` between the lowest and the set power:
/// `lowest + (set − lowest) · level / 255` rounded half up with `lowest` capped at `set`
/// (Proposal), so a binary level 255 burns at the set's power.
#[must_use]
pub fn run_power(level: u8, set_tenths: u16, lowest_tenths: u16) -> u16 {
    if level == 0 {
        return 0;
    }
    let set = u32::from(set_tenths);
    let lowest = u32::from(lowest_tenths).min(set);
    let power = lowest + ((set - lowest) * u32::from(level) * 2 + 255) / 510;
    u16::try_from(power).unwrap_or(set_tenths)
}

/// What a move does on the way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveKind {
    /// Laser on along a path at `feed` and the power `tenths`.
    Burn {
        /// The burn feed, mm/min.
        feed: u32,
        /// The power in tenths of a percent.
        tenths: u16,
    },
    /// One raster sweep: the head runs along the sweep's runs at their power.
    Sweep {
        /// The sweep's index in [`LaserProgram::sweeps`].
        sweep: usize,
        /// The burn feed, mm/min.
        feed: u32,
    },
    /// Laser on along an arm of a reference cross, at the block's main numbers.
    Mark {
        /// The burn feed, mm/min.
        feed: u32,
        /// The power in tenths of a percent.
        tenths: u16,
    },
    /// Laser off at the machine's maximum feed.
    Travel,
    /// Laser off at the burn feed: an overscan or a joined gap.
    RunOut {
        /// The burn feed, mm/min.
        feed: u32,
    },
    /// Laser off to the height `z` µm (absolute), at `feed`; X and Y stay.
    Z {
        /// The height in µm.
        z: i64,
        /// The block's main feed, mm/min.
        feed: u32,
    },
}

/// One move: to a machine point, of a kind, in a block (an index past the blocks for the job's
/// first and last travel).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaserMove {
    /// Where the head goes, in machine µm.
    pub to: Um,
    /// What it does on the way.
    pub kind: MoveKind,
    /// The block's index in [`LaserProgram::blocks`].
    pub block: usize,
}

/// One change a laser block or the job's end carries, in the order the file has them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockChange {
    /// An output change written as it stands.
    Output(Switch),
    /// The air pump's flow in percent: the writer writes it as the machine's air drive says (a
    /// marker, or `M67`), so it keeps its place among the other changes.
    Flow(u8),
}

/// One operation block as the writer reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaserBlock {
    /// The block's name, as the header lists it.
    pub name: String,
    /// Whether the block runs with air assist.
    pub air: bool,
    /// The Air pump's flow in percent; `None` without an Air pump.
    pub flow: Option<u8>,
    /// The output changes written before the block's first move, laser off, after its air lines.
    pub switches: Vec<BlockChange>,
}

/// The typed program of a laser job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaserProgram {
    /// The job's title, the header's first comment as given (the generator owns the words).
    pub title: String,
    /// The machine's name.
    pub machine_name: String,
    /// Whether the job homes first (`$H`).
    pub homes: bool,
    /// Whether coordinates count from the head's position at the start (`G91`).
    pub relative: bool,
    /// Whether the laser runs under constant power (`M3`); else dynamic (`M4`).
    pub constant_power: bool,
    /// The machine's maximum `S`.
    pub max_power: u16,
    /// The maker's header lines (`{s_max}` filled).
    pub header_lines: Vec<String>,
    /// The maker's footer lines (`{s_max}` filled).
    pub footer_lines: Vec<String>,
    /// Where the head stands when the job starts, in machine µm.
    pub home: Um,
    /// The blocks that run, in run order.
    pub blocks: Vec<LaserBlock>,
    /// The moves; the last one is the travel back home when any move exists.
    pub moves: Vec<LaserMove>,
    /// The centres of the two reference crosses, in machine µm; `None` without marks.
    pub marks: Option<[Um; 2]>,
    /// The raster sweeps the `Sweep` moves point into.
    pub sweeps: Vec<Vec<SweepRun>>,
    /// The header's comment lines when the program brings them (a canonical job's comments);
    /// `None` writes the title, the machine's name and the blocks' names as the generator's.
    pub notes: Option<Vec<String>>,
    /// The output changes written after the last block, after the air pump's closing lines.
    pub end_switches: Vec<BlockChange>,
    /// Per move, the 1-based index of the canonical instruction it came from; empty for a
    /// generator's program.
    pub origins: Vec<u32>,
}
