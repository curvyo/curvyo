//! The typed canonical program: instructions that name what the machine does, never which word says it.

/// What `S`, `M3` and `M4` mean for the whole job (spec bkdk E1, E2): required, never guessed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobMode {
    /// A laser: power in per mille of the machine's maximum.
    Laser,
    /// A spindle: revolutions per minute.
    Spindle,
}

/// A length in millimetres (spike: one newtype for every axis value).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Mm(pub f64);

/// A feed in millimetres per minute.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct MmMin(pub f64);

/// Laser power in per mille (tenths of a percent) of the machine's maximum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerMille(pub u16);

/// The target of a straight move: an axis left `None` stays where it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Axes {
    /// X.
    pub x: Option<Mm>,
    /// Y.
    pub y: Option<Mm>,
    /// Z.
    pub z: Option<Mm>,
}

impl Axes {
    /// All three axes.
    #[must_use]
    pub const fn xyz(x: f64, y: f64, z: f64) -> Self {
        Self {
            x: Some(Mm(x)),
            y: Some(Mm(y)),
            z: Some(Mm(z)),
        }
    }

    /// X and Y only.
    #[must_use]
    pub const fn xy(x: f64, y: f64) -> Self {
        Self {
            x: Some(Mm(x)),
            y: Some(Mm(y)),
            z: None,
        }
    }

    /// Z only.
    #[must_use]
    pub const fn z(z: f64) -> Self {
        Self {
            x: None,
            y: None,
            z: Some(Mm(z)),
        }
    }
}

/// How coordinates are given to the controller.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Positioning {
    /// Absolute work coordinates (`G90`).
    Absolute,
    /// Relative to where the head stands at the start, which is at `from` in the program's
    /// coordinates (`G91`; spec 0118 criterion 38, "starts at the head position").
    RelativeFrom {
        /// The head's start in program coordinates.
        x: Mm,
        /// The head's start in program coordinates.
        y: Mm,
    },
}

/// A logical output (spec bkdk E3): the machine config maps it to a controller word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogicalOutput {
    /// The air pump.
    AirPump,
}

/// One stretch of a raster line at one power.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RasterRun {
    /// Where the stretch ends.
    pub x: Mm,
    /// Where the stretch ends.
    pub y: Mm,
    /// The power along it (0: dark).
    pub power: PerMille,
}

/// A drill cycle: plain or peck (RS274/NGC `G81`/`G83` with `G98`).
#[derive(Debug, Clone, PartialEq)]
pub struct DrillCycle {
    /// The holes in order.
    pub holes: Vec<(Mm, Mm)>,
    /// The hole bottom (negative Z).
    pub bottom: Mm,
    /// The peck; `None` drills in one plunge (`G81`).
    pub peck: Option<Mm>,
    /// The retract plane `R`.
    pub retract: Mm,
    /// The initial level the head returns to between holes (`G98`).
    pub clear: Mm,
    /// The plunge feed.
    pub feed: Option<MmMin>,
    /// SPIKE FINDING: the generator's own expansion of the cycle into moves (only
    /// `Traverse`/`Feed`). A dialect without canned cycles writes these; the writer cannot
    /// expand the cycle itself without the generator's peck pattern and keep-out routing.
    pub expanded: Vec<Instruction>,
}

/// One instruction of the canonical program.
#[derive(Debug, Clone, PartialEq)]
pub enum Instruction {
    /// A comment line.
    Comment(String),
    /// SPIKE FINDING: a line the maker typed into the profile (header and footer program
    /// lines, placeholders already filled), written as typed.
    Verbatim(String),
    /// A rapid move (`G0`).
    Traverse(Axes),
    /// SPIKE FINDING: a rapid in Z that is always written, even when Z is already there (the
    /// CNC end's `G0 Z<safe>`).
    Retract(Mm),
    /// A feed move (`G1`); `power` is the laser's while it moves, `None` with the laser off.
    Feed {
        /// The target.
        to: Axes,
        /// The feed.
        feed: Option<MmMin>,
        /// The laser power; `None`: laser off (or a spindle job).
        power: Option<PerMille>,
    },
    /// An arc in the XY plane (`G2`/`G3`), with a helical Z when `to.z` differs.
    Arc {
        /// The end.
        to: Axes,
        /// The centre X.
        cx: Mm,
        /// The centre Y.
        cy: Mm,
        /// Clockwise.
        clockwise: bool,
        /// The feed.
        feed: Option<MmMin>,
    },
    /// SPIKE FINDING: a raster line: one feed move whose power changes along the way. The
    /// stretches of equal *controller* power merge, which only the writer knows (S scale).
    RasterLine {
        /// The feed.
        feed: MmMin,
        /// The stretches in order.
        runs: Vec<RasterRun>,
    },
    /// A dwell.
    Dwell(f64),
    /// A drill cycle.
    Drill(DrillCycle),
    /// "This tool next" (spec bkdk E4); the strategy is the machine config's. `clear` is the
    /// height the head retracts to around the change.
    ToolChange {
        /// The job tool table's number.
        tool: u32,
        /// The retract height.
        clear: Mm,
    },
    /// The spindle on clockwise at `rpm`.
    SpindleOn(u32),
    /// The spindle (or laser) off.
    SpindleOff,
    /// SPIKE: the laser armed at power 0, constant (`M3`) or dynamic (`M4`) power.
    LaserArm {
        /// Dynamic power (GRBL laser mode `M4`).
        dynamic: bool,
    },
    /// SPIKE FINDING: air assist wanted with the burns that follow: switched on before the
    /// next burn, off at once when no longer wanted (today's `M8`/`M9` of a laser block).
    AirAssist(bool),
    /// A logical output set to a percent.
    Output {
        /// Which output.
        output: LogicalOutput,
        /// The percent.
        percent: u8,
    },
    /// Every output this program set goes back to off (the spelling may be nothing).
    OutputsOff,
    /// A pause with a comment.
    Pause(String),
    /// The program's end.
    End,
}

/// A canonical program.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    /// The job mode (required).
    pub mode: JobMode,
    /// SPIKE FINDING: home the machine before the program (GRBL `$H`); not RS274/NGC.
    pub home: bool,
    /// How coordinates are written.
    pub positioning: Positioning,
    /// The header comment lines.
    pub header: Vec<String>,
    /// The instructions.
    pub body: Vec<Instruction>,
}

/// One tool of the job's tool table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobTool {
    /// Its T number.
    pub number: u32,
    /// Its description (the change pause names it).
    pub description: String,
    /// Its spindle speed in rpm.
    pub speed: u32,
}

/// The numbers of the tool-change strategy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChangeNumbers {
    /// Where Z waits for a manual change.
    pub change_height: Mm,
    /// The dwell after the spindle starts again, seconds.
    pub spin_up: f64,
    /// The probe after a manual change, when the machine has one and it is on.
    pub probe: Option<ProbeNumbers>,
}

/// The probe of a manual change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProbeNumbers {
    /// How far down at most.
    pub distance: Mm,
    /// The probe feed.
    pub feed: MmMin,
    /// The plate's thickness.
    pub plate: Mm,
}

/// How the air pump's output is driven.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AirDrive {
    /// `M67 E<output> Q<flow>` (grblHAL).
    Analog {
        /// The analog output.
        output: u8,
    },
    /// `G4 P0` and `(curvyo addon <id> <value>)` for the connector's hook.
    Marker {
        /// The connector add-on id.
        id: String,
        /// Whether the add-on takes percent steps; else any flow above 0 is 100.
        flow_capable: bool,
    },
}

/// The machine config: data, never a Curvyo document type.
#[derive(Debug, Clone, PartialEq)]
pub struct MachineConfig {
    /// The dialect's key (`grbl`, `linuxcnc`, ...); read per job mode.
    pub dialect: String,
    /// The tool-change numbers.
    pub change: ChangeNumbers,
    /// The logical output map: the air pump's drive, if any.
    pub air: Option<AirDrive>,
    /// The controller's `S` at full laser power.
    pub laser_s_max: u16,
}
