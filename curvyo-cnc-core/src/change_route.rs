//! The route check of a changer (`specs/3q0n` slice 9, ADR qyhc decision 4): the legs of a
//! change in machine X and Y, and which of them cross a fixture's keep-out at the safe Z. It is
//! pure and never refuses: a leg is flagged, the job is still written (permit over refuse).
//! The geometry is [`crate::keep_out::crossings`], the one check of the route and the toolpath
//! (slice 15, ADR eaet); a fixture without a typed height is flagged as unknown and never offers
//! a raise.

use crate::change_setup::{MachineXy, MachineZ};
use crate::changer_setup::{ChangerSetup, Pocket};
use crate::keep_out::{
    Clearance, CrossKind, KeepOut, PathLeg, Reach, Tolerance, Top, Xyz, crossings,
};

/// A known fixture top closer than this (mm) below the safe Z is flagged (S9-C4).
pub const TOP_CLEARANCE_MM: f64 = 5.0;

/// A fixture's keep-out in machine X and Y, grown by the tool's radius and its margin.
#[derive(Debug, Clone, PartialEq)]
pub struct Obstacle {
    /// The fixture's name.
    pub name: String,
    /// The outline as a convex polygon in machine mm, grown by [`Self::grow`].
    pub outline: Vec<[f64; 2]>,
    /// How far the keep-out reaches around the outline (the tool's radius and its margin); 0 for
    /// an outline that is grown already.
    pub grow: f64,
    /// The machine Z of its top; `None` until the fixture has a height (slice 15).
    pub top: Option<MachineZ>,
}

impl Obstacle {
    /// The outline grown by [`Self::grow`]: the keep-out as it is drawn.
    #[must_use]
    pub fn grown_outline(&self) -> Vec<[f64; 2]> {
        crate::keep_out::grow_polygon(&self.outline, self.grow)
    }

    /// The keep-out of an axis-aligned fixture box `min` to `max` grown by `by` mm.
    #[must_use]
    pub fn boxed(name: &str, min: [f64; 2], max: [f64; 2], by: f64, top: Option<MachineZ>) -> Self {
        Self {
            name: name.to_owned(),
            outline: vec![
                [min[0] - by, min[1] - by],
                [max[0] + by, min[1] - by],
                [max[0] + by, max[1] + by],
                [min[0] - by, max[1] + by],
            ],
            grow: 0.0,
            top,
        }
    }

    /// The keep-out of the convex polygon `outline` (a fixture's rotated footprint) grown by
    /// `by` mm all round.
    #[must_use]
    pub fn polygon(name: &str, outline: Vec<[f64; 2]>, by: f64, top: Option<MachineZ>) -> Self {
        Self {
            name: name.to_owned(),
            outline,
            grow: by,
            top,
        }
    }
}

/// What a leg goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegKind {
    /// To the pocket of the tool in the spindle (it goes back there).
    BackToPocket(u32),
    /// To the pocket of the tool that is picked.
    ToPocket(u32),
    /// To a waypoint of the route, 1-based.
    Waypoint(usize),
    /// To the sensor.
    ToSensor,
    /// Back along the route towards the cut, 1-based from the sensor.
    Back(usize),
}

/// One XY leg of a change, made at the safe Z.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leg {
    /// What it goes to.
    pub kind: LegKind,
    /// Where it starts; `None` for the first leg (the head comes from the cut).
    pub from: Option<MachineXy>,
    /// Where it ends.
    pub to: MachineXy,
}

impl Leg {
    /// Whether the leg is a row of the step list (the way back runs after Release and is not).
    #[must_use]
    pub fn is_row(&self) -> bool {
        !matches!(self.kind, LegKind::Back(_))
    }
}

/// The legs of the change from the pocket `old` to the pocket `new` under `setup`, in order.
#[must_use]
pub fn legs(setup: &ChangerSetup, old: &Pocket, new: &Pocket) -> Vec<Leg> {
    let mut out = vec![
        Leg {
            kind: LegKind::BackToPocket(old.tool),
            from: None,
            to: old.at,
        },
        Leg {
            kind: LegKind::ToPocket(new.tool),
            from: Some(old.at),
            to: new.at,
        },
    ];
    let mut at = new.at;
    for (i, p) in setup.route.iter().enumerate() {
        out.push(Leg {
            kind: LegKind::Waypoint(i + 1),
            from: Some(at),
            to: *p,
        });
        at = *p;
    }
    out.push(Leg {
        kind: LegKind::ToSensor,
        from: Some(at),
        to: setup.sensor.at,
    });
    let mut at = setup.sensor.at;
    for (i, p) in setup.route.iter().rev().enumerate() {
        out.push(Leg {
            kind: LegKind::Back(i + 1),
            from: Some(at),
            to: *p,
        });
        at = *p;
    }
    out
}

/// Why a leg is flagged.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FlagKind {
    /// The fixture's top is not known: nothing says the safe Z clears it (S9-C4).
    HeightUnknown,
    /// The top is known and the safe Z is less than 5 mm above it.
    TooLow {
        /// The fixture's top in machine Z.
        top: f64,
    },
}

/// One flagged leg.
#[derive(Debug, Clone, PartialEq)]
pub struct LegFlag {
    /// The index in the legs checked.
    pub leg: usize,
    /// The fixture's name.
    pub fixture: String,
    /// Why.
    pub kind: FlagKind,
}

/// The outcome of a route check.
#[derive(Debug, Clone, PartialEq)]
pub enum RouteCheck {
    /// No work offset is known: the fixtures cannot be placed on the machine (ADR qyhc note 33).
    NotChecked,
    /// Every flagged leg (none when the route is clear).
    Checked(Vec<LegFlag>),
}

/// The flags of `legs` run at `safe_z` past `obstacles`; `None` obstacles (no work offset) is
/// [`RouteCheck::NotChecked`]. A leg without a start is not checked (the head comes from the
/// cut, which no description knows).
#[must_use]
pub fn check(legs: &[Leg], safe_z: MachineZ, obstacles: Option<&[Obstacle]>) -> RouteCheck {
    let Some(obstacles) = obstacles else {
        return RouteCheck::NotChecked;
    };
    // A leg without a start is not checked (the head comes from the cut, which no description
    // knows).
    let z = safe_z.get();
    let (indexes, path): (Vec<usize>, Vec<PathLeg>) = legs
        .iter()
        .enumerate()
        .filter_map(|(i, leg)| {
            let from = leg.from?;
            Some((
                i,
                PathLeg {
                    from: Xyz::new(from.x(), from.y(), z)?,
                    to: Xyz::new(leg.to.x(), leg.to.y(), z)?,
                    arc: None,
                    kind: CrossKind::Rapid,
                },
            ))
        })
        .unzip();
    let above = Reach::new(TOP_CLEARANCE_MM).unwrap_or(Reach::ZERO);
    let mut flags: Vec<LegFlag> = obstacles
        .iter()
        .flat_map(|o| {
            let keep = KeepOut {
                id: o.name.clone(),
                name: o.name.clone(),
                footprint: o.outline.clone(),
                top: o.top.map_or(Top::Unknown, |z| Top::Known(z.into())),
            };
            let clearance = Clearance {
                side: Reach::new(o.grow).unwrap_or(Reach::ZERO),
                above,
            };
            crossings(&path, &[keep], clearance, Tolerance::DEFAULT)
        })
        .map(|c| LegFlag {
            leg: indexes[c.leg],
            fixture: c.name,
            kind: match c.top {
                Top::Unknown => FlagKind::HeightUnknown,
                Top::Known(top) => FlagKind::TooLow { top: top.get() },
            },
        })
        .collect();
    flags.sort_by_key(|f| f.leg);
    RouteCheck::Checked(flags)
}

/// The safe Z that clears every known top among `flags` by 5 mm; `None` when no flag has a known
/// top (an unknown top is never raised over, S9-C4).
#[must_use]
pub fn raised_safe_z(flags: &[LegFlag]) -> Option<f64> {
    flags
        .iter()
        .filter_map(|f| match f.kind {
            FlagKind::TooLow { top } => Some(top + TOP_CLEARANCE_MM),
            FlagKind::HeightUnknown => None,
        })
        .reduce(f64::max)
}
