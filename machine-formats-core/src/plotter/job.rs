//! The plotter job type every plotter writer reads, with each number already resolved by the caller.

pub use crate::units::Mm;
use crate::units::{Length, MmPerMin};

/// A point in whole micrometres from the page's top-left corner, Y down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointUm {
    /// X in micrometres from the page's left edge.
    pub x: i64,
    /// Y in micrometres from the page's top edge.
    pub y: i64,
}

/// A page or sheet size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    /// The width.
    pub width: Mm,
    /// The height.
    pub height: Mm,
}

/// What an operation does to the material.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A blade cuts along the outline.
    Cut,
    /// A blade cuts the outline as dashes.
    Perforate,
    /// A scoring tool presses the centre line.
    Score,
    /// A pen follows the centre line.
    Draw,
    /// A wavy blade cuts the outline.
    Wavy,
    /// A debossing tip presses the centre line.
    Deboss,
    /// An engraving tip scratches the centre line.
    EngraveLine,
    /// A foil tool presses foil along the centre line.
    Foil,
}

/// A speed in whole mm/s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Speed(pub u16);

/// A GP-GL speed level, the number `!` takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeedLevel(pub u8);

/// A force in the machine's own units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Force(pub u16);

/// How often each path runs in a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Passes(pub u8);

/// The tool carriage of a GP-GL machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carriage {
    /// Tool 1, GP-GL `J1`.
    One,
    /// Tool 2, GP-GL `J2`.
    Two,
}

impl Carriage {
    /// The tool number GP-GL's `J` selects.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::One => 1,
            Self::Two => 2,
        }
    }
}

/// The clamp of a `CutcutGo` machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clamp {
    /// Clamp A, `T0`.
    A,
    /// Clamp B, `T1`.
    B,
}

/// The corner of the work area a machine counts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Top left, Y down.
    TopLeft,
    /// Bottom left, Y up.
    BottomLeft,
}

/// One path of an operation as the tool runs it: its tool-down pieces in order, one for a whole
/// path and one per dash for a perforated one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlotterPath {
    /// The pieces.
    pub pieces: Vec<Vec<PointUm>>,
}

/// One operation of a job, in run order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlotterOperation {
    /// The operation's name.
    pub name: String,
    /// What it does.
    pub kind: Kind,
    /// Its speed.
    pub speed: Speed,
    /// Its GP-GL speed level.
    pub level: SpeedLevel,
    /// Its force.
    pub force: Force,
    /// How often each path runs in a row; one where the tool does not repeat.
    pub passes: Passes,
    /// Whether it cuts through.
    pub cut_through: bool,
    /// The tool the maker sets in Design Space, worded by the caller ("Deep-point blade");
    /// `None` where the maker needs none. Only the Design Space writer reads it.
    pub tool: Option<String>,
    /// The material setting the maker sets in Design Space, worded by the caller; `None` where
    /// no material is linked. Only the Design Space writer reads it.
    pub material: Option<String>,
    /// The depth the maker sets in Design Space, worded by the caller ("Cut through"); `None`
    /// where the tool does not go through. Only the Design Space writer reads it; `CutcutGo`
    /// reads [`Self::cut_through`].
    pub depth: Option<String>,
    /// The carriage a GP-GL machine runs it with.
    pub carriage: Carriage,
    /// The clamp a `CutcutGo` machine runs it with.
    pub clamp: Clamp,
    /// The paths in run order, each once.
    pub paths: Vec<PlotterPath>,
}

impl PlotterOperation {
    /// The paths as the machine runs them: each path [`Self::passes`] times in a row.
    pub fn runs(&self) -> impl Iterator<Item = &PlotterPath> {
        let times = usize::from(self.passes.0);
        self.paths
            .iter()
            .flat_map(move |path| std::iter::repeat_n(path, times))
    }
}

/// A plotter job: the page and its operations.
#[derive(Debug, Clone, PartialEq)]
pub struct PlotterJob {
    /// The whole header line a writer puts first in its file (the caller words it, like a G-code
    /// title); only the `CutcutGo` writer reads it.
    pub title: String,
    /// The page's size.
    pub size: Size,
    /// The operations in run order.
    pub operations: Vec<PlotterOperation>,
}

/// The Z and margin numbers of a `CutcutGo` machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cutcutgo {
    /// Tool up Z in micrometres.
    pub tool_up_um: Length,
    /// Tool down Z in micrometres.
    pub tool_down_um: Length,
    /// The Z feed.
    pub z_feed: MmPerMin,
    /// The Left margin in micrometres.
    pub left_margin_um: Length,
    /// How much deeper than Tool down a Cut through lowers the tool, in micrometres.
    pub through_um: Length,
}

/// What the writers read of the machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlotterMachine {
    /// The machine's name.
    pub name: String,
    /// The corner it counts from.
    pub origin: Origin,
    /// The GP-GL step in micrometres.
    pub gpgl_step_um: Length,
    /// The `CutcutGo` numbers.
    pub cutcutgo: Cutcutgo,
}
