//! The canonical program (ADR bw87, `specs/bkdk-canonical-machine-interface` "The canonical
//! form"): a list of instructions that name what the machine does, never which word says it. The
//! text is its spelling; a written program parses back equal.
//!
//! Coordinates are absolute from the start (the head at 0, 0, 0). Under `G91` the text spells
//! the differences, the program keeps the absolute values.

use super::units::{Dwell, Feed, Length, Level, PerMille, Speed, ToolNo};

/// What `S`, `M3`, `M4` and `M7` to `M9` mean for the whole job (E1, E2): required, never guessed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JobMode {
    /// A laser: `S` is per mille of the machine's maximum.
    Laser,
    /// A spindle: `S` is revolutions per minute.
    Spindle,
}

impl JobMode {
    /// The word of the E1 line.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Laser => "laser",
            Self::Spindle => "spindle",
        }
    }
}

/// The target of a move: an axis left `None` stays where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Axes {
    /// X.
    pub x: Option<Length>,
    /// Y.
    pub y: Option<Length>,
    /// Z.
    pub z: Option<Length>,
}

impl Axes {
    /// All three axes.
    #[must_use]
    pub const fn xyz(x: Length, y: Length, z: Length) -> Self {
        Self {
            x: Some(x),
            y: Some(y),
            z: Some(z),
        }
    }

    /// X and Y only.
    #[must_use]
    pub const fn xy(x: Length, y: Length) -> Self {
        Self {
            x: Some(x),
            y: Some(y),
            z: None,
        }
    }

    /// Z only.
    #[must_use]
    pub const fn z(z: Length) -> Self {
        Self {
            x: None,
            y: None,
            z: Some(z),
        }
    }

    /// The three values in order X, Y, Z.
    #[must_use]
    pub const fn array(self) -> [Option<Length>; 3] {
        [self.x, self.y, self.z]
    }

    /// The axes of `values`.
    #[must_use]
    pub const fn from_array(values: [Option<Length>; 3]) -> Self {
        Self {
            x: values[0],
            y: values[1],
            z: values[2],
        }
    }
}

/// Where the head stands: the three coordinates in micrometres.
pub type Head = [i64; 3];

/// One stretch of a raster line (E5): where it ends and its power.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RasterRun {
    /// Where the stretch ends in X and Y.
    pub to: [Length; 2],
    /// Its power; 0 is dark.
    pub power: PerMille,
}

/// One hole of a drill cycle (`G98 G81` or `G98 G83`, one block per hole).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrillHole {
    /// The hole's X and Y.
    pub at: [Length; 2],
    /// The hole's bottom (`Z`, negative below the material).
    pub bottom: Length,
    /// The retract plane `R`.
    pub retract: Length,
    /// The peck `Q` of a `G83`; `None` is a `G81`.
    pub peck: Option<Length>,
    /// The plunge feed in force for the hole.
    pub feed: Option<Feed>,
}

impl DrillHole {
    /// Whether `other` belongs to the same cycle: the same depth, plane, peck and feed.
    #[must_use]
    pub fn same_cycle(&self, other: &Self) -> bool {
        self.bottom == other.bottom
            && self.retract == other.retract
            && self.peck == other.peck
            && self.feed == other.feed
    }
}

/// What `M7`, `M8` and `M9` set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coolant {
    /// `M7`: mist (a spindle job only).
    Mist,
    /// `M8`: flood, or the laser's air assist.
    Flood,
    /// `M9`: off.
    Off,
}

/// The word of a logical output (E3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputWord {
    /// `M62 P<n>`: digital on, with the motion.
    OnWithMotion,
    /// `M63 P<n>`: digital off, with the motion.
    OffWithMotion,
    /// `M64 P<n>`: digital on, at once.
    On,
    /// `M65 P<n>`: digital off, at once.
    Off,
    /// `M67 E<n> Q<level>`: analog, with the motion.
    AnalogWithMotion,
    /// `M68 E<n> Q<level>`: analog, at once.
    Analog,
}

impl OutputWord {
    /// The number after the `M`.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::OnWithMotion => 62,
            Self::OffWithMotion => 63,
            Self::On => 64,
            Self::Off => 65,
            Self::AnalogWithMotion => 67,
            Self::Analog => 68,
        }
    }

    /// The word for `code`, `None` for any other number.
    #[must_use]
    pub const fn of_code(code: u8) -> Option<Self> {
        Some(match code {
            62 => Self::OnWithMotion,
            63 => Self::OffWithMotion,
            64 => Self::On,
            65 => Self::Off,
            67 => Self::AnalogWithMotion,
            68 => Self::Analog,
            _ => return None,
        })
    }

    /// Whether the word is analog (`E` and `Q`), else digital (`P`).
    #[must_use]
    pub const fn analog(self) -> bool {
        matches!(self, Self::AnalogWithMotion | Self::Analog)
    }
}

/// One instruction: one block of the text (a raster line is its marker and its stretch blocks).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Instruction {
    /// A comment line.
    Comment(String),
    /// A rapid move (`G0`).
    Traverse(Axes),
    /// A feed move (`G1`); `power` is the laser's in force (`None` in a spindle job).
    Feed {
        /// The target.
        to: Axes,
        /// The feed in force; `None` while none was given.
        feed: Option<Feed>,
        /// The power in force.
        power: Option<PerMille>,
    },
    /// An arc in the XY plane (`G2`, `G3`), helical when `to.z` is given.
    Arc {
        /// The end; an axis left out stays.
        to: Axes,
        /// The centre in X and Y, absolute.
        centre: [Length; 2],
        /// Clockwise (`G2`), else counter-clockwise (`G3`).
        clockwise: bool,
        /// The feed in force.
        feed: Option<Feed>,
    },
    /// E5: a raster line, laser mode only.
    RasterLine {
        /// The feed in force.
        feed: Option<Feed>,
        /// The stretches in order, at least one.
        runs: Vec<RasterRun>,
    },
    /// A dwell (`G4 P`).
    Dwell(Dwell),
    /// One hole of a drill cycle.
    Drill(DrillHole),
    /// `T<n> M6`: this tool next (E4).
    ToolChange(ToolNo),
    /// `M3 S` or `M4 S` in a spindle job.
    SpindleOn {
        /// `M4`: counter-clockwise.
        reverse: bool,
        /// The speed.
        speed: Speed,
    },
    /// `M3 S0` or `M4 S0` in a laser job: arms the laser (E2).
    LaserArm {
        /// `M4`: dynamic power, else constant (`M3`).
        dynamic: bool,
    },
    /// `M5`.
    SpindleOff,
    /// `M7`, `M8` or `M9` (in a laser job `M8` and `M9` are air assist).
    Coolant(Coolant),
    /// A logical output change (E3).
    Output {
        /// The word.
        word: OutputWord,
        /// The output's number (`P` or `E`).
        index: u16,
        /// The level of an analog word.
        level: Option<Level>,
    },
    /// `(curvyo addon <id> <value>)` (ADR gy9m).
    Addon {
        /// The add-on's id.
        id: String,
        /// The value.
        value: u8,
    },
    /// `M0`.
    Pause,
    /// `M2` (read from `M30` too).
    End,
}

/// A canonical program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    /// The job mode (E1), required.
    pub mode: JobMode,
    /// Whether coordinates are written as differences (`G91`).
    pub relative: bool,
    /// Whether the text selects the first work offset (`G54`).
    pub work_offset: bool,
    /// The comment lines between the E1 line and the preamble (the job's title and notes).
    pub header: Vec<String>,
    /// The instructions.
    pub body: Vec<Instruction>,
}

impl Program {
    /// An empty program of `mode` in absolute coordinates.
    #[must_use]
    pub const fn new(mode: JobMode) -> Self {
        Self {
            mode,
            relative: false,
            work_offset: false,
            header: Vec::new(),
            body: Vec::new(),
        }
    }
}

/// The head after `instruction` (the one shared rule of the writer, the parser and the builders):
/// an arc or a move takes the axes it names, a hole its X and Y and, as `G98` says, the retract
/// plane when that is higher than where the head stood.
#[must_use]
pub fn head_after(head: Head, instruction: &Instruction) -> Head {
    let mut at = head;
    let mut take = |to: Axes| {
        for (k, v) in to.array().into_iter().enumerate() {
            if let Some(v) = v {
                at[k] = v.0;
            }
        }
    };
    match instruction {
        Instruction::Traverse(to) | Instruction::Feed { to, .. } | Instruction::Arc { to, .. } => {
            take(*to);
        }
        Instruction::RasterLine { runs, .. } => {
            if let Some(last) = runs.last() {
                take(Axes::xy(last.to[0], last.to[1]));
            }
        }
        Instruction::Drill(hole) => {
            take(Axes::xy(hole.at[0], hole.at[1]));
            at[2] = at[2].max(hole.retract.0);
        }
        _ => {}
    }
    at
}
