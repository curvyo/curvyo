//! The reference spots a mill job cuts before its first pass (`specs/x0k2-continue-job` criterion 39,
//! adrs X14).

use curvyo_geometry_core::PointUm;
use serde_json::Value;

use crate::job_moves::{CncJob, JobMarks, Move, MoveKind};
use crate::keep_out::KeepOut;
use crate::stock_region::StockRegion;
use crate::tool_kind::ToolKind;
use crate::units::FeedMmMin;
use crate::work::WorkPoint;
use curvyo_document_core::{Length, Point};

/// The page register holding the Reference marks: `{"on": true}`, with `"at_um": [[x, y], [x, y]]`
/// (page µm, Y down) once the operator moved them.
pub const REFERENCE_MARKS_FIELD: &str = "reference_marks";
/// How far below Z 0 a spot plunges, in mm (Proposal).
pub const SPOT_DEPTH_MM: f64 = 0.3;
/// How far beyond the tool's radius a default spot lies outside the toolpath box, in mm.
pub(crate) const GAP_MM: f64 = 2.0;
/// The least distance between the two default spots, in mm.
pub(crate) const MIN_DEFAULT_APART_MM: f64 = 14.0;
/// The least distance between the centres of the two spots, in mm: the connector's `MIN_SPREAD`
/// of 10 mm plus 10 µm for its float check, so a pair never falls back to one point.
pub(crate) const MIN_APART_MM: f64 = 10.01;
/// How many moves one spot is: a rapid over it, the plunge, a rapid up.
const SPOT_MOVES: usize = 3;

/// The page's Reference marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReferenceMarks {
    /// No marks: the register is absent, off or damaged (a page saved before this build).
    #[default]
    Off,
    /// Two spots at the default places.
    On,
    /// Two spots where the operator moved them, in page µm.
    Moved([PointUm; 2]),
}

impl ReferenceMarks {
    /// Whether the job makes marks (the places may still not fit).
    #[must_use]
    pub const fn on(self) -> bool {
        !matches!(self, Self::Off)
    }

    /// The marks `value` holds and whether it was damaged (read as off).
    #[must_use]
    pub fn read(value: Option<&Value>) -> (Self, bool) {
        let Some(value) = value else {
            return (Self::Off, false);
        };
        match Self::parse(value) {
            Some(marks) => (marks, false),
            None => (Self::Off, true),
        }
    }

    fn parse(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        if !object.get("on")?.as_bool()? {
            return Some(Self::Off);
        }
        let Some(at) = object.get("at_um") else {
            return Some(Self::On);
        };
        let [a, b] = at.as_array()?.as_slice() else {
            return None;
        };
        let point = |v: &Value| {
            let [x, y] = v.as_array()?.as_slice() else {
                return None;
            };
            Some(PointUm::new(x.as_i64()?, y.as_i64()?))
        };
        Some(Self::Moved([point(a)?, point(b)?]))
    }
}

/// Whether a tool of `kind` leaves a mark: a pointed or flat one does, a ball nose marks nothing (customer).
#[must_use]
pub(crate) const fn can_mark(kind: ToolKind) -> bool {
    !matches!(kind, ToolKind::Ball)
}

/// Why a job with the switch on makes no marks, in the order the page names them (ux-notes X50).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoMarks {
    /// The first tool is a ball nose.
    BallNose,
    /// The page has no stock and the marks were not moved.
    NoStock,
    /// No place for both marks.
    NoRoom,
}

impl NoMarks {
    /// The reason line.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::BallNose => "No marks: the first tool is a ball nose",
            Self::NoStock => "No marks: no stock on the page",
            Self::NoRoom => "No marks: no room beside the work",
        }
    }

    /// The reason whose line is `text`, `None` for any other text.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        [Self::BallNose, Self::NoStock, Self::NoRoom]
            .into_iter()
            .find(|r| r.text() == text)
    }
}

/// What the places of the marks are chosen from.
#[derive(Debug, Clone, Copy)]
pub struct Site<'a> {
    /// The first tool's kind.
    pub kind: ToolKind,
    /// The first tool's radius.
    pub radius: Length,
    /// The largest tool radius of the job: a later, wider cut must not reach a default spot.
    pub widest_radius: Length,
    /// The box of the cutting moves in work mm, `None` when nothing is cut.
    pub bounds: Option<(WorkPoint, WorkPoint)>,
    /// The page's stock, if it has one.
    pub region: Option<&'a StockRegion>,
    /// The fixtures' keep-out zones in work mm.
    pub keep_outs: &'a [KeepOut],
    /// The page (the work area) in mm: width, height.
    pub page: (Length, Length),
}

/// The work point of a page point `p` (µm, Y down) on a page `height` mm high.
#[must_use]
pub(crate) fn work_of(p: PointUm, height_mm: f64) -> WorkPoint {
    WorkPoint::mm(p.to_mm().x, height_mm - p.to_mm().y, 0.0)
}

/// The page point (µm, Y down) of the work point `p` on a page `height` mm high.
#[must_use]
pub fn page_um_of(p: WorkPoint, height_mm: f64) -> PointUm {
    PointUm::of_mm(Point::new(p.x(), height_mm - p.y()))
}

/// How far a distance may fall short of [`MIN_APART_MM`] and still count (a nanometre).
const TOLERANCE_MM: f64 = 1e-6;
/// Beyond the least distance a dragged mark is stopped, in mm, so that its place rounded to whole
/// micrometres still keeps it.
const STOP_MARGIN_MM: f64 = 0.002;

fn too_close(a: WorkPoint, b: WorkPoint) -> bool {
    apart(a, b) < MIN_APART_MM - TOLERANCE_MM
}

fn apart(a: WorkPoint, b: WorkPoint) -> f64 {
    libm::hypot(a.x() - b.x(), a.y() - b.y())
}

impl Site<'_> {
    /// The spots' centres, mark 1 then mark 2 (work mm, Z 0); `Err(Some(why))` names the reason
    /// the job makes none, `Err(None)` that there is nothing to mark (nothing is cut). Checked in
    /// the order of ux-notes X50: ball nose, no stock, no room.
    ///
    /// # Errors
    /// As above.
    pub fn marks(&self, setting: ReferenceMarks) -> Result<[WorkPoint; 2], Option<NoMarks>> {
        if !setting.on() {
            return Err(None);
        }
        let Some((lo, hi)) = self.bounds else {
            return Err(None);
        };
        if !can_mark(self.kind) {
            return Err(Some(NoMarks::BallNose));
        }
        let pair = match setting {
            ReferenceMarks::Off => return Err(None),
            ReferenceMarks::Moved(at) => at.map(|p| self.clamped(work_of(p, self.page.1.as_mm()))),
            ReferenceMarks::On => {
                let region = self.region.ok_or(Some(NoMarks::NoStock))?;
                let gap = self.radius.as_mm().max(self.widest_radius.as_mm()) + GAP_MM;
                let pair = [
                    WorkPoint::mm(lo.x() - gap, lo.y() - gap, 0.0),
                    WorkPoint::mm(hi.x() + gap, hi.y() + gap, 0.0),
                ];
                let on_page = |p: WorkPoint| {
                    let r = self.radius.as_mm();
                    p.x() - r >= 0.0
                        && p.y() - r >= 0.0
                        && p.x() + r <= self.page.0.as_mm()
                        && p.y() + r <= self.page.1.as_mm()
                };
                let fits = |p: WorkPoint| {
                    on_page(p)
                        && region.holds_disc(Point::new(p.x(), p.y()), self.radius.as_mm())
                        && !self
                            .keep_outs
                            .iter()
                            .any(|k| k.within([p.x(), p.y()], self.radius.as_mm() + GAP_MM))
                };
                if !pair.iter().all(|p| fits(*p)) || apart(pair[0], pair[1]) < MIN_DEFAULT_APART_MM
                {
                    return Err(Some(NoMarks::NoRoom));
                }
                pair
            }
        };
        if too_close(pair[0], pair[1]) {
            return Err(Some(NoMarks::NoRoom));
        }
        Ok(pair)
    }

    /// `p` kept inside the page and, with a stock, inside the stock's box inset by the tool's radius.
    fn clamped(&self, p: WorkPoint) -> WorkPoint {
        let (mut lo, mut hi) = (
            [0.0_f64, 0.0_f64],
            [self.page.0.as_mm(), self.page.1.as_mm()],
        );
        if let Some(region) = self.region {
            let (a, b) = region.bounds();
            lo = [
                lo[0].max(a.x + self.radius.as_mm()),
                lo[1].max(a.y + self.radius.as_mm()),
            ];
            hi = [
                hi[0].min(b.x - self.radius.as_mm()),
                hi[1].min(b.y - self.radius.as_mm()),
            ];
        }
        let clamp = |v: f64, lo: f64, hi: f64| if lo <= hi { v.clamp(lo, hi) } else { v };
        WorkPoint::mm(clamp(p.x(), lo[0], hi[0]), clamp(p.y(), lo[1], hi[1]), 0.0)
    }

    /// `centres` with mark `index` dragged to `to`: kept inside the work area (and the stock inset
    /// by the radius) and 10 mm (`MIN_APART_MM`) from the other mark; it stops at that distance.
    #[must_use]
    pub fn moved(&self, centres: [WorkPoint; 2], index: usize, to: WorkPoint) -> [WorkPoint; 2] {
        let other = centres[1 - index.min(1)];
        let mut at = self.clamped(to);
        let d = apart(at, other);
        if too_close(at, other) {
            // Pushed out along the line from the other mark, clamped again; a point on the other
            // mark leaves along +X.
            let (dx, dy) = if d > 1e-9 {
                ((at.x() - other.x()) / d, (at.y() - other.y()) / d)
            } else {
                (1.0, 0.0)
            };
            at = self.clamped(WorkPoint::mm(
                other.x() + dx * (MIN_APART_MM + STOP_MARGIN_MM),
                other.y() + dy * (MIN_APART_MM + STOP_MARGIN_MM),
                0.0,
            ));
            if too_close(at, other) {
                return centres;
            }
        }
        let mut out = centres;
        out[index.min(1)] = at;
        out
    }
}

/// The box of the cutting moves of `job` in work mm, with the bulge of its fitted arcs; `None`
/// when it cuts nothing.
#[must_use]
pub fn cutting_bounds(job: &CncJob) -> Option<(WorkPoint, WorkPoint)> {
    let mut points: Vec<Point> = Vec::new();
    let mut at = WorkPoint::mm(0.0, 0.0, 0.0);
    for m in &job.moves {
        if !matches!(m.kind, MoveKind::Rapid | MoveKind::Mark) {
            points.push(Point::new(m.to.x(), m.to.y()));
            crate::gcode::arc_extremes(at, m, &mut points);
        }
        at = m.to;
    }
    let first = points.first()?;
    let (mut lo, mut hi) = ([first.x, first.y], [first.x, first.y]);
    for p in &points {
        lo = [lo[0].min(p.x), lo[1].min(p.y)];
        hi = [hi[0].max(p.x), hi[1].max(p.y)];
    }
    Some((
        WorkPoint::mm(lo[0], lo[1], 0.0),
        WorkPoint::mm(hi[0], hi[1], 0.0),
    ))
}

/// How far under `safe` a rapid still counts as at safe height (mm): rounding only.
const SAFE_TOLERANCE_MM: f64 = 1e-6;

/// `job` with the two spots at `centres` put after the first rapid at or above `safe` height: for
/// each, a rapid over it at `safe`, a plunge of [`SPOT_DEPTH_MM`] at `plunge`, a rapid back up. A
/// job that never rises to `safe` by a rapid comes back as it is, so a spot never starts from a
/// head that is down in the work. They belong to the first run's operation, so the first tool cuts
/// them with its own spindle speed; the runs after the spots move on by the six moves.
#[must_use]
pub fn with_marks(
    job: &CncJob,
    centres: [WorkPoint; 2],
    safe: Length,
    plunge: FeedMmMin,
) -> CncJob {
    let safe_mm = safe.as_mm();
    let Some(after) = job
        .moves
        .iter()
        .position(|m| m.kind == MoveKind::Rapid && m.to.z() >= safe_mm - SAFE_TOLERANCE_MM)
        .map(|i| i + 1)
    else {
        return job.clone();
    };
    let operation = job.runs.first().map_or(0, |run| run.operation);
    let spot = |c: WorkPoint, kind: MoveKind, z: f64, feed: Option<FeedMmMin>| Move {
        kind,
        to: WorkPoint::mm(c.x(), c.y(), z),
        feed,
        operation,
        pass: 0,
        arc: None,
    };
    let mut made = Vec::with_capacity(2 * SPOT_MOVES);
    for c in centres {
        made.push(spot(c, MoveKind::Rapid, safe_mm, None));
        made.push(spot(c, MoveKind::Mark, -SPOT_DEPTH_MM, Some(plunge)));
        made.push(spot(c, MoveKind::Rapid, safe_mm, None));
    }
    let added = made.len();
    let mut out = job.clone();
    out.moves.splice(after..after, made);
    for run in out.runs.iter_mut().filter(|r| r.first_move >= after) {
        run.first_move += added;
    }
    out.marks = Some(JobMarks {
        first: after,
        last: after + added - 1,
        centres,
    });
    out
}

#[cfg(test)]
#[path = "job_reference_marks_tests.rs"]
mod tests;
