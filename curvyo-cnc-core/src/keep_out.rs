//! The one pure check of where a path enters a fixture's keep-out (`specs/3q0n` slice 15, ADR
//! eaet decision 3): the toolpath, the ATC route and later the probe legs all ask [`crossings`].
//! Everything is in one frame (work or machine, the caller says) and in mm; nothing is rewritten,
//! a crossing is only reported (permit over refuse).

use crate::change_setup::MachineZ;

/// The tolerance every boundary of the check is read with, in mm (S15-C4).
pub const TOLERANCE_MM: f64 = 0.01;

/// How far a keep-out reaches around a footprint and above a top: the tool radius plus 2 mm and
/// 5 mm (the constants of S8-C10 and S9-C4).
pub const ABOVE_MM: f64 = 5.0;
/// The 2 mm the keep-out grows by besides the tool's radius.
pub const SIDE_MARGIN_MM: f64 = 2.0;

/// A tolerance in mm, never negative.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Tolerance(f64);

impl Tolerance {
    /// The tolerance of S15-C4, 0.01 mm.
    pub const DEFAULT: Self = Self(TOLERANCE_MM);

    /// `mm` when it is finite and not negative.
    #[must_use]
    pub fn new(mm: f64) -> Option<Self> {
        (mm.is_finite() && mm >= 0.0).then_some(Self(mm))
    }

    /// The value in mm.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }
}

/// A height in the frame of the legs (work Z with 0 on the stock's top, or machine Z), in mm.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Level(f64);

impl Level {
    /// `mm` when it is finite.
    #[must_use]
    pub fn new(mm: f64) -> Option<Self> {
        mm.is_finite().then_some(Self(mm))
    }

    /// The height in mm.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }
}

impl From<MachineZ> for Level {
    fn from(z: MachineZ) -> Self {
        Self(z.get())
    }
}

/// A length in mm, never negative.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Reach(f64);

impl Reach {
    /// No reach.
    pub const ZERO: Self = Self(0.0);

    /// `mm` when it is finite and not negative.
    #[must_use]
    pub fn new(mm: f64) -> Option<Self> {
        (mm.is_finite() && mm >= 0.0).then_some(Self(mm))
    }

    /// The length in mm.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }
}

/// How far the keep-out reaches around a footprint (`side`) and above a top (`above`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clearance {
    /// Around the footprint: the tool's radius plus 2 mm.
    pub side: Reach,
    /// Above the top: 5 mm.
    pub above: Reach,
}

impl Clearance {
    /// The clearance of a tool of `radius_mm`: its radius plus 2 mm around, 5 mm above.
    #[must_use]
    pub fn for_tool(radius_mm: f64) -> Self {
        Self {
            side: Reach::new(radius_mm.max(0.0) + SIDE_MARGIN_MM).unwrap_or(Reach::ZERO),
            above: Reach::new(ABOVE_MM).unwrap_or(Reach::ZERO),
        }
    }
}

/// A point in the frame of the legs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Xyz {
    x: f64,
    y: f64,
    z: Level,
}

impl Xyz {
    /// Work zero.
    pub const ORIGIN: Self = Self {
        x: 0.0,
        y: 0.0,
        z: Level(0.0),
    };

    /// The point, `None` unless all three are finite.
    #[must_use]
    pub fn new(x: f64, y: f64, z: f64) -> Option<Self> {
        (x.is_finite() && y.is_finite()).then_some(Self {
            x,
            y,
            z: Level::new(z)?,
        })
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

    /// Z.
    #[must_use]
    pub const fn z(self) -> Level {
        self.z
    }
}

/// What a leg is: a cutting move or a rapid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossKind {
    /// A cutting move (plunge, cut, ramp): a collision.
    Cut,
    /// A rapid, which Raise over fixtures may lift.
    Rapid,
}

/// A circular arc a leg runs along from its start to its end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LegArc {
    /// The centre in the frame of the legs.
    pub centre: [f64; 2],
    /// Clockwise in that frame.
    pub clockwise: bool,
}

/// One move of a path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathLeg {
    /// Where it starts.
    pub from: Xyz,
    /// Where it ends.
    pub to: Xyz,
    /// The arc it runs along; `None`: a straight line.
    pub arc: Option<LegArc>,
    /// Cut or rapid.
    pub kind: CrossKind,
}

/// How far up a keep-out reaches.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Top {
    /// The fixture's typed height.
    Known(Level),
    /// No typed height (none, or a default): it reaches to the top of the Z travel.
    Unknown,
}

/// A fixture's keep-out: its footprint (a convex polygon: a rectangle, rotated or not) and top.
#[derive(Debug, Clone, PartialEq)]
pub struct KeepOut {
    /// The fixture's id, as the caller names it.
    pub id: String,
    /// The fixture's name, for the words.
    pub name: String,
    /// The footprint's corners in the frame of the legs.
    pub footprint: Vec<[f64; 2]>,
    /// Its top.
    pub top: Top,
}

impl KeepOut {
    /// Whether the point `p` (in the frame of the footprint) lies within `reach` mm of the footprint.
    #[must_use]
    pub fn within(&self, p: [f64; 2], reach: f64) -> bool {
        !self.footprint.is_empty() && distance(&self.footprint, p) <= reach
    }
}

/// One leg that enters one keep-out.
#[derive(Debug, Clone, PartialEq)]
pub struct Crossing {
    /// The leg's index in the legs checked.
    pub leg: usize,
    /// The fixture's id.
    pub id: String,
    /// The fixture's name.
    pub name: String,
    /// The lowest Z of the leg inside the keep-out's sides.
    pub lowest_z: Level,
    /// The keep-out's top.
    pub top: Top,
    /// Whether the leg cuts or is a rapid.
    pub kind: CrossKind,
}

fn dist_to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    libm::hypot(p[0] - (a[0] + t * dx), p[1] - (a[1] + t * dy))
}

fn inside(poly: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut odd = false;
    for (i, a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            odd = !odd;
        }
    }
    odd
}

/// The distance from `p` to the polygon: 0 inside it.
fn distance(poly: &[[f64; 2]], p: [f64; 2]) -> f64 {
    if inside(poly, p) {
        return 0.0;
    }
    (0..poly.len())
        .map(|i| dist_to_segment(p, poly[i], poly[(i + 1) % poly.len()]))
        .fold(f64::INFINITY, f64::min)
}

fn lerp(a: [f64; 2], b: [f64; 2], t: f64) -> [f64; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// The parameters `[t0, t1]` of the chord `a` to `b` where it lies within `reach` of the convex
/// polygon (the distance to a convex set is convex along a line, so the set is one interval);
/// `None` when it never does.
fn inside_interval(poly: &[[f64; 2]], a: [f64; 2], b: [f64; 2], reach: f64) -> Option<(f64, f64)> {
    let g = |t: f64| distance(poly, lerp(a, b, t)) - reach;
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for _ in 0..48 {
        let (m1, m2) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
        if g(m1) <= g(m2) {
            hi = m2;
        } else {
            lo = m1;
        }
    }
    let best = f64::midpoint(lo, hi);
    if g(best) > 0.0 {
        return None;
    }
    let edge = |mut out: f64, mut inn: f64| {
        // `inn` is within reach, `out` is not: the boundary between them.
        for _ in 0..48 {
            let mid = f64::midpoint(out, inn);
            if g(mid) <= 0.0 {
                inn = mid;
            } else {
                out = mid;
            }
        }
        inn
    };
    let t0 = if g(0.0) <= 0.0 { 0.0 } else { edge(0.0, best) };
    let t1 = if g(1.0) <= 0.0 { 1.0 } else { edge(1.0, best) };
    Some((t0, t1))
}

/// The chords a leg is checked as: its own line, or its arc cut so no chord strays more than
/// 0.005 mm from the arc; each with its two endpoints' Z.
#[allow(clippy::many_single_char_names)] // the geometry's own letters
fn chords(leg: &PathLeg) -> Vec<([f64; 2], [f64; 2], f64, f64)> {
    let (a, b) = ([leg.from.x, leg.from.y], [leg.to.x, leg.to.y]);
    let (za, zb) = (leg.from.z.0, leg.to.z.0);
    let Some(arc) = leg.arc else {
        return vec![(a, b, za, zb)];
    };
    let (ra, rb) = (
        libm::hypot(a[0] - arc.centre[0], a[1] - arc.centre[1]),
        libm::hypot(b[0] - arc.centre[0], b[1] - arc.centre[1]),
    );
    let r = ra.max(rb);
    if r < 1e-9 {
        return vec![(a, b, za, zb)];
    }
    let angle = |p: [f64; 2]| libm::atan2(p[1] - arc.centre[1], p[0] - arc.centre[0]);
    let mut sweep = angle(b) - angle(a);
    let full = libm::hypot(a[0] - b[0], a[1] - b[1]) < 1e-9;
    let tau = std::f64::consts::TAU;
    if arc.clockwise {
        while sweep >= 0.0 {
            sweep -= tau;
        }
        if full {
            sweep = -tau;
        }
    } else {
        while sweep <= 0.0 {
            sweep += tau;
        }
        if full {
            sweep = tau;
        }
    }
    let step = 2.0 * libm::acos(1.0 - (0.005 / r).min(1.0)).max(0.01);
    // invariant: the count is positive and bounded by the sweep over the step, far below 10^6
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = ((sweep.abs() / step).ceil() as usize).clamp(1, 100_000);
    #[allow(clippy::cast_precision_loss)]
    let at = |i: usize| {
        let t = i as f64 / n as f64;
        let ang = angle(a) + sweep * t;
        // The radius runs from ra to rb, as a helix or a spiral does.
        let rad = ra + (rb - ra) * t;
        (
            [
                arc.centre[0] + rad * libm::cos(ang),
                arc.centre[1] + rad * libm::sin(ang),
            ],
            za + (zb - za) * t,
        )
    };
    (0..n)
        .map(|i| {
            let (p, zp) = at(i);
            let (q, zq) = at(i + 1);
            (p, q, zp, zq)
        })
        .collect()
}

fn bounds(points: &[[f64; 2]]) -> ([f64; 2], [f64; 2]) {
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for p in points {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    }
    (lo, hi)
}

/// The lowest Z of `leg` where it lies within `reach` of `footprint`; `None` when it never does.
fn lowest_inside(leg: &PathLeg, footprint: &[[f64; 2]], reach: f64) -> Option<f64> {
    let (flo, fhi) = bounds(footprint);
    let reach_box = |lo: [f64; 2], hi: [f64; 2]| {
        hi[0] < flo[0] - reach
            || lo[0] > fhi[0] + reach
            || hi[1] < flo[1] - reach
            || lo[1] > fhi[1] + reach
    };
    let mut lowest: Option<f64> = None;
    for (a, b, za, zb) in chords(leg) {
        let (lo, hi) = bounds(&[a, b]);
        if reach_box(lo, hi) {
            continue;
        }
        if let Some((t0, t1)) = inside_interval(footprint, a, b, reach) {
            let z = (za + (zb - za) * t0).min(za + (zb - za) * t1);
            lowest = Some(lowest.map_or(z, |l| l.min(z)));
        }
    }
    lowest
}

/// Every leg of `legs` that enters a keep-out of `keep`: its footprint grown by `clearance.side`
/// (touching counts, within `tol`) while the leg is lower than the top plus `clearance.above`
/// (an unknown top reaches the top of the Z travel, so any entry counts). One [`Crossing`] per
/// leg and keep-out, in leg order. A footprint of fewer than three corners is no keep-out.
#[must_use]
pub fn crossings(
    legs: &[PathLeg],
    keep: &[KeepOut],
    clearance: Clearance,
    tol: Tolerance,
) -> Vec<Crossing> {
    let reach = clearance.side.get() + tol.get();
    let mut out = Vec::new();
    for (i, leg) in legs.iter().enumerate() {
        for k in keep.iter().filter(|k| k.footprint.len() >= 3) {
            let Some(lowest) = lowest_inside(leg, &k.footprint, reach) else {
                continue;
            };
            let hit = match k.top {
                Top::Unknown => true,
                Top::Known(top) => lowest < top.get() + clearance.above.get() - tol.get(),
            };
            if let (true, Some(lowest_z)) = (hit, Level::new(lowest)) {
                out.push(Crossing {
                    leg: i,
                    id: k.id.clone(),
                    name: k.name.clone(),
                    lowest_z,
                    top: k.top,
                    kind: leg.kind,
                });
            }
        }
    }
    out
}

/// The convex polygon `corners` moved outwards by `by` mm on every side, its corners mitred:
/// what the keep-out of a footprint looks like when it is drawn.
#[must_use]
pub fn grow_polygon(corners: &[[f64; 2]], by: f64) -> Vec<[f64; 2]> {
    let n = corners.len();
    let area: f64 = (0..n)
        .map(|i| {
            let (a, b) = (corners[i], corners[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    let side = if area >= 0.0 { 1.0 } else { -1.0 };
    let normal = |a: [f64; 2], b: [f64; 2]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = libm::hypot(dx, dy).max(f64::MIN_POSITIVE);
        [dy / len * side, -dx / len * side]
    };
    (0..n)
        .map(|i| {
            let (prev, v, next) = (corners[(i + n - 1) % n], corners[i], corners[(i + 1) % n]);
            let (n1, n2) = (normal(prev, v), normal(v, next));
            let k = by / (1.0 + n1[0] * n2[0] + n1[1] * n2[1]).max(0.2);
            [v[0] + (n1[0] + n2[0]) * k, v[1] + (n1[1] + n2[1]) * k]
        })
        .collect()
}

/// The height a fixture of the stored kind `kind` starts with (S15-C2, ADR eaet decision 2,
/// **Proposal**): clamp 20, screw 8, pin 0, stop 10 mm; a holder, a grid and an unknown kind have
/// none. A default is shown as one and counts as unknown for every check.
#[must_use]
pub fn default_height(kind: &str) -> Option<f64> {
    match kind.rsplit('/').next().unwrap_or(kind) {
        "clamp" => Some(20.0),
        "screw" => Some(8.0),
        "pin" => Some(0.0),
        "stop" => Some(10.0),
        _ => None,
    }
}

/// The most a fixture's height may be, in mm above the stock's top (S15-C1).
pub const MAX_HEIGHT_MM: f64 = 500.0;

#[cfg(test)]
#[path = "keep_out_tests.rs"]
mod tests;
