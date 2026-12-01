//! The checks of a CNC Export (`specs/0161-cnc-output` criteria 7, 10 and 37, `adrs.md` CN8,
//! CN14): items outside the page and a toolpath outside the work area block it; holes larger
//! than the drill and V-carve areas wider than the bit reaches only warn. Several tools no
//! longer block (criterion 71).

use curvyo_document_core::{DocumentSize, Tolerance};
use curvyo_geometry_core::flatten_outline;

use crate::job_moves::{CncJob, Move};
use crate::profile_toolpath::{FLATTEN_TOLERANCE_MM, ItemOutline};
use crate::work::{WorkPoint, work_to_page};

/// The distance a point may lie beyond an edge and still count as inside, in mm.
pub const EDGE_TOLERANCE_MM: f64 = 0.01;

fn inside(x: f64, y: f64, width: f64, height: f64) -> bool {
    let t = EDGE_TOLERANCE_MM;
    (-t..=width + t).contains(&x) && (-t..=height + t).contains(&y)
}

/// Whether an item of `outlines` (page mm) has a point outside the page of size `page`, the
/// machine's work area (criterion 10).
#[must_use]
pub fn outside_page(outlines: &[ItemOutline], page: DocumentSize) -> bool {
    let (w, h) = (page.width.as_mm(), page.height.as_mm());
    outlines.iter().any(|o| {
        flatten_outline(
            &o.anchors,
            o.closed,
            Tolerance::from_mm(FLATTEN_TOLERANCE_MM),
        )
        .iter()
        .any(|p| !inside(p.x, p.y, w, h))
    })
}

/// Whether `m` from `from` reaches a point for which `outside` holds: its end and, along an arc,
/// each of the arc's north, south, east and west points it passes (criterion 88: an arc bulges
/// past its ends). Allocates nothing: the check reads every move of the job.
fn reaches(from: WorkPoint, m: &Move, outside: impl Fn(WorkPoint) -> bool) -> bool {
    if outside(m.to) {
        return true;
    }
    let Some(arc) = m.arc else {
        return false;
    };
    let (cx, cy) = (arc.centre.x(), arc.centre.y());
    let r = (from.x() - cx).hypot(from.y() - cy);
    let z = m.to.z();
    let pole = |dx: f64, dy: f64| WorkPoint::mm(cx + dx, cy + dy, z);
    // The whole circle inside: so is the arc (most arcs; no angles read).
    if ![pole(r, 0.0), pole(0.0, r), pole(-r, 0.0), pole(0.0, -r)]
        .into_iter()
        .any(&outside)
    {
        return false;
    }
    let tau = std::f64::consts::TAU;
    let a0 = (from.y() - cy).atan2(from.x() - cx);
    let a1 = (m.to.y() - cy).atan2(m.to.x() - cx);
    // Angles turned from the start in the arc's sense.
    let turned = |a: f64| {
        if arc.clockwise {
            (a0 - a).rem_euclid(tau)
        } else {
            (a - a0).rem_euclid(tau)
        }
    };
    let sweep = turned(a1);
    [0.0, 0.25, 0.5, 0.75].into_iter().any(|q: f64| {
        let a = q * tau;
        turned(a) <= sweep && outside(pole(r * a.cos(), r * a.sin()))
    })
}

/// The operations of `job` with a move outside the page's `work_area` (criterion 10), an arc by
/// its farthest points.
#[must_use]
pub fn outside_work_area(job: &CncJob, work_area: DocumentSize) -> Vec<usize> {
    let (w, h) = (work_area.width.as_mm(), work_area.height.as_mm());
    let mut out: Vec<usize> = Vec::new();
    let mut from = WorkPoint::mm(0.0, 0.0, 0.0);
    for m in &job.moves {
        if !out.contains(&m.operation)
            && reaches(from, m, |to| {
                let p = work_to_page(to, h);
                !inside(p.x, p.y, w, h)
            })
        {
            out.push(m.operation);
        }
        from = m.to;
    }
    out
}

/// The warn check of a V-carve's `n` items wider than the bit reaches (criterion 53): "1 item is
/// wider than the V-bit reaches; its middle stays."
#[must_use]
pub fn uncut_middle_text(n: usize) -> String {
    if n == 1 {
        "1 item is wider than the V-bit reaches; its middle stays.".to_owned()
    } else {
        format!("{n} items are wider than the V-bit reaches; their middles stay.")
    }
}

/// The warn line of a Profile's `n` tool paths covered by their tabs (criterion 51, `0139`
/// criterion 10): "1 path is covered by tabs and cuts nothing."
#[must_use]
pub fn covered_paths_text(n: usize) -> String {
    if n == 1 {
        "1 path is covered by tabs and cuts nothing.".to_owned()
    } else {
        format!("{n} paths are covered by tabs and cut nothing.")
    }
}

/// The warn check of a Drill's `n` items larger than the drill (criterion 37, UX M10): "3 holes
/// are larger than the drill; drilled at their centre only."
#[must_use]
pub fn larger_holes_text(n: usize) -> String {
    if n == 1 {
        "1 hole is larger than the drill; drilled at its centre only.".to_owned()
    } else {
        format!("{n} holes are larger than the drill; drilled at their centre only.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job_moves::{ArcTo, MoveKind};

    #[test]
    fn c10_c88_an_arc_that_bulges_past_the_work_area_between_its_ends_is_outside() {
        let arc = |x: f64, y: f64| Move {
            kind: MoveKind::Cut,
            to: WorkPoint::mm(x, y, -1.0),
            feed: None,
            operation: 0,
            pass: 1,
            arc: Some(ArcTo {
                centre: WorkPoint::mm(50.0, 50.0, -1.0),
                clockwise: false,
            }),
        };
        let start = Move {
            arc: None,
            kind: MoveKind::Plunge,
            ..arc(60.0, 50.0)
        };
        // A circle of radius 10 around (50, 50): its ends at Y 50, its north point at Y 60.
        let job = CncJob {
            moves: vec![start, arc(40.0, 50.0), arc(60.0, 50.0)],
            ..CncJob::default()
        };
        let area = |h: f64| DocumentSize::from_mm(100.0, h);
        assert_eq!(outside_work_area(&job, area(55.0)), [0]);
        assert_eq!(outside_work_area(&job, area(60.0)), Vec::<usize>::new());
        let mut clockwise = job.clone();
        for m in &mut clockwise.moves[1..] {
            m.arc = m.arc.map(|a| ArcTo {
                clockwise: true,
                ..a
            });
        }
        // Clockwise from the east the first half runs south, the second north: both bulge.
        assert_eq!(outside_work_area(&clockwise, area(55.0)), [0]);
    }
}
