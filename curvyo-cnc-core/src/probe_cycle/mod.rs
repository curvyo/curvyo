//! The probing cycles of slice 16 as pure state machines (`specs/3q0n` S16-C3, C6 to C11, ADR
//! 658s decision 2): a cycle yields one leg at a time, takes the controller's answer as an event
//! and ends in an [`Offer`] or in a failure that never continues. Nothing here talks to a
//! controller; the app drives it and writes the legs.

mod cycle;
mod geometry;
mod keep;
mod plan;
#[cfg(test)]
mod tests;

pub use cycle::{Cycle, CycleAction, CycleEvent, EndCause, Failure, FailureKind};
pub use geometry::{edge_zero, hole_centre};
pub use keep::{LegCheck, check_leg};
pub use plan::{LegPlan, plan};

/// A length in mm in the machine frame, always finite.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Mm(f64);

impl Mm {
    /// `mm` when it is finite.
    #[must_use]
    pub fn new(mm: f64) -> Option<Self> {
        mm.is_finite().then_some(Self(mm))
    }

    /// The value in mm.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }
}

/// A machine position, X Y Z.
pub type Point = [Mm; 3];

/// The contact a back-off leaves, in mm: the probe is open again before any other move (S16-C6).
pub const BACK_OFF_MM: f64 = 1.0;
/// How far the slow touch may travel, in mm: the back-off plus 1 mm.
pub const SLOW_TRAVEL_MM: f64 = BACK_OFF_MM + 1.0;
/// The slow touch runs at this share of the feed (S16-C6).
pub const SLOW_SHARE: f64 = 0.2;
/// The shortest travel a leg may have, in mm (safety rule 1).
pub const MIN_TRAVEL_MM: f64 = 1.0;
/// The soft travel limit is kept this far, in mm (safety rule 1).
pub const LIMIT_MARGIN_MM: f64 = 1.0;
/// How far Z goes up after a Z touch, in mm (UX 18.5).
pub const Z_LIFT_MM: f64 = 2.0;
/// The default repeatability tolerance, in mm (S16-C6).
pub const DEFAULT_TOLERANCE_MM: f64 = 0.05;
/// The default maximum travel of an XY leg, in mm (safety rule 1).
pub const DEFAULT_XY_TRAVEL_MM: f64 = 20.0;
/// How much farther than the hole's radius the first leg of a centre may go, in mm.
pub const HOLE_MARGIN_MM: f64 = 2.0;

/// A direction along an axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    /// Towards larger values.
    Plus,
    /// Towards smaller values.
    Minus,
}

impl Sign {
    /// 1 or -1.
    #[must_use]
    pub const fn factor(self) -> f64 {
        match self {
            Self::Plus => 1.0,
            Self::Minus => -1.0,
        }
    }

    /// The other direction.
    #[must_use]
    pub const fn flip(self) -> Self {
        match self {
            Self::Plus => Self::Minus,
            Self::Minus => Self::Plus,
        }
    }

    /// "+" or the true minus sign.
    #[must_use]
    pub const fn glyph(self) -> &'static str {
        match self {
            Self::Plus => "+",
            Self::Minus => "\u{2212}",
        }
    }
}

/// An axis a probe leg moves on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeAxis {
    /// X.
    X,
    /// Y.
    Y,
    /// Z.
    Z,
}

impl ProbeAxis {
    /// 0, 1 or 2.
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Z => 2,
        }
    }

    /// The letter.
    #[must_use]
    pub const fn letter(self) -> char {
        match self {
            Self::X => 'X',
            Self::Y => 'Y',
            Self::Z => 'Z',
        }
    }
}

/// What a Z touch rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZOn {
    /// A touch plate of the profile's thickness (ADR 658s `ZTouch`).
    Plate,
    /// The stock's top (ADR 658s `Top`): no thickness.
    StockTop,
}

/// Which cycle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CycleKind {
    /// One edge on X or Y.
    Edge {
        /// The axis probed.
        axis: ProbeAxis,
        /// The direction the probe moves.
        sign: Sign,
    },
    /// Z on a plate or the stock's top.
    ZTouch(ZOn),
    /// Two edges, X then Y, from one start.
    Corner {
        /// The direction of the X leg.
        x: Sign,
        /// The direction of the Y leg.
        y: Sign,
    },
    /// The centre of a hole from four contacts; a boss needs Z moves and is not built.
    Centre {
        /// The typed approximate diameter.
        approx_diameter: Mm,
        /// A hole (`true`) or a boss.
        inside: bool,
    },
}

/// The numbers a cycle runs with; the maker typed the tip, the profile gave the rest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    /// The probe's ball or the edge finder's radius; `None` until typed (never guessed).
    pub tip_radius: Option<Mm>,
    /// The longest a probing leg travels, in mm.
    pub max_travel: Mm,
    /// The probe feed in mm/min.
    pub feed: Mm,
    /// How far the two touches of one contact may differ, in mm.
    pub tolerance: Mm,
    /// The touch plate's thickness, in mm.
    pub plate: Mm,
    /// The soft travel limits per axis `(min, max)` in machine coordinates, when known.
    pub limits: Option<[(Mm, Mm); 3]>,
}

/// Why a cycle is not started: nothing was sent.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum Refusal {
    /// A cycle that needs the tip's radius has none typed.
    #[error("Type the tip diameter")]
    NoTip,
    /// A leg would travel less than 1 mm.
    #[error("Less than 1 mm to the travel limit")]
    TravelTooShort,
    /// The hole is larger than the maximum travel.
    #[error("\u{00d8} {diameter:.3} mm is more than the max travel allows ({max:.3} mm).")]
    DiameterTooLarge {
        /// The typed diameter.
        diameter: f64,
        /// The maximum travel.
        max: f64,
    },
    /// A boss needs Z moves over the workpiece; no cycle for it yet.
    #[error("Boss is not built yet")]
    BossNotBuilt,
    /// A number is not usable (feed, travel or tolerance not positive).
    #[error("A number is not usable")]
    BadNumber,
}

/// One probing leg for the connector: `G91 G38.2 <axis><sign><travel> F<feed>`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProbeLeg {
    /// The axis.
    pub axis: ProbeAxis,
    /// The direction.
    pub direction: Sign,
    /// The longest travel in mm.
    pub max_travel: Mm,
    /// The feed in mm/min.
    pub feed: Mm,
}

/// A move to a machine position, never a probe (one `MovePath` leg).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Retract {
    /// Where the head goes, in machine coordinates.
    pub to: Point,
}

/// A work zero the cycle found on one axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AxisZero {
    /// The axis.
    pub axis: ProbeAxis,
    /// The machine coordinate that becomes the work zero.
    pub at: Mm,
}

/// One contact as shown: the fast touch, the slow one and the value used.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContactLine {
    /// The axis.
    pub axis: ProbeAxis,
    /// The direction probed.
    pub direction: Sign,
    /// The first (fast) touch, when there were two.
    pub first: Option<Mm>,
    /// The touch the value comes from.
    pub second: Mm,
}

/// The result of a finished cycle: a proposal, never written by the core.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    /// One zero per axis.
    pub zeros: Vec<AxisZero>,
    /// The diameter found by a centre cycle.
    pub diameter: Option<Mm>,
    /// The repeatability the contacts were held to.
    pub repeatability: Mm,
    /// Every contact read.
    pub contacts: Vec<ContactLine>,
}
