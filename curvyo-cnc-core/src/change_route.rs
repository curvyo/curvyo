//! The route check of a changer (`specs/3q0n` slice 9, ADR qyhc decision 4): the legs of a
//! change in machine X and Y, and which of them cross a fixture's keep-out at the safe Z. It is
//! pure and never refuses: a leg is flagged, the job is still written (permit over refuse).
//! Fixtures have no height until slice 15, so an unknown top is flagged as such and never
//! offers a raise.

use crate::change_setup::{MachineXy, MachineZ};
use crate::changer_setup::{ChangerSetup, Pocket};

/// A known fixture top closer than this (mm) below the safe Z is flagged (S9-C4).
pub const TOP_CLEARANCE_MM: f64 = 5.0;

/// A fixture's keep-out in machine X and Y, grown by the tool's radius and its margin.
#[derive(Debug, Clone, PartialEq)]
pub struct Obstacle {
    /// The fixture's name.
    pub name: String,
    /// The outline as a polygon in machine mm.
    pub outline: Vec<[f64; 2]>,
    /// The machine Z of its top; `None` until the fixture has a height (slice 15).
    pub top: Option<MachineZ>,
}

impl Obstacle {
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

fn orient(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn segments_cross(p: [f64; 2], q: [f64; 2], a: [f64; 2], b: [f64; 2]) -> bool {
    let (d1, d2) = (orient(a, b, p), orient(a, b, q));
    let (d3, d4) = (orient(p, q, a), orient(p, q, b));
    ((d1 > 0.0) != (d2 > 0.0) && (d3 > 0.0) != (d4 > 0.0))
        || [(d1, p), (d2, q)]
            .iter()
            .any(|(d, pt)| d.abs() < 1e-9 && on_segment(a, b, *pt))
        || [(d3, a), (d4, b)]
            .iter()
            .any(|(d, pt)| d.abs() < 1e-9 && on_segment(p, q, *pt))
}

fn on_segment(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> bool {
    p[0] >= a[0].min(b[0]) - 1e-9
        && p[0] <= a[0].max(b[0]) + 1e-9
        && p[1] >= a[1].min(b[1]) - 1e-9
        && p[1] <= a[1].max(b[1]) + 1e-9
}

fn contains(outline: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut inside = false;
    for (i, a) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()];
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
    }
    inside
}

/// Whether the segment `from` to `to` touches the polygon.
fn crosses(from: [f64; 2], to: [f64; 2], outline: &[[f64; 2]]) -> bool {
    if outline.len() < 3 {
        return false;
    }
    contains(outline, from)
        || contains(outline, to)
        || (0..outline.len())
            .any(|i| segments_cross(from, to, outline[i], outline[(i + 1) % outline.len()]))
}

/// The flags of `legs` run at `safe_z` past `obstacles`; `None` obstacles (no work offset) is
/// [`RouteCheck::NotChecked`]. A leg without a start is not checked (the head comes from the
/// cut, which no description knows).
#[must_use]
pub fn check(legs: &[Leg], safe_z: MachineZ, obstacles: Option<&[Obstacle]>) -> RouteCheck {
    let Some(obstacles) = obstacles else {
        return RouteCheck::NotChecked;
    };
    let mut flags = Vec::new();
    for (i, leg) in legs.iter().enumerate() {
        let Some(from) = leg.from else { continue };
        let (a, b) = ([from.x(), from.y()], [leg.to.x(), leg.to.y()]);
        for o in obstacles.iter().filter(|o| crosses(a, b, &o.outline)) {
            let kind = match o.top {
                None => Some(FlagKind::HeightUnknown),
                Some(top) if safe_z.get() < top.get() + TOP_CLEARANCE_MM => {
                    Some(FlagKind::TooLow { top: top.get() })
                }
                Some(_) => None,
            };
            if let Some(kind) = kind {
                flags.push(LegFlag {
                    leg: i,
                    fixture: o.name.clone(),
                    kind,
                });
            }
        }
    }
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
