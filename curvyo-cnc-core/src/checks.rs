//! The checks of a CNC Export (`specs/0161-cnc-output` criteria 7, 10, 37, 126 and 127,
//! `adrs.md` CN8, CN14, CN48): items outside the page, a toolpath outside the work area and a
//! Depth past the stock's allowance block it; holes larger than the drill, V-carve areas wider
//! than the bit reaches and cuts outside the stock only warn. Several tools no longer block
//! (criterion 71).

use curvyo_document_core::{DocumentSize, Point, Tolerance};
use curvyo_geometry_core::flatten_outline;

use crate::gcode::CHORD_TOLERANCE;
use crate::job_moves::{ArcTo, CncJob, Move, MoveKind};
use crate::profile_toolpath::{FLATTEN_TOLERANCE_MM, ItemOutline};
use crate::stock::Stock;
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
    let r = libm::hypot(from.x() - cx, from.y() - cy);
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
    let a0 = libm::atan2(from.y() - cy, from.x() - cx);
    let a1 = libm::atan2(m.to.y() - cy, m.to.x() - cx);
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
        turned(a) <= sweep && outside(pole(r * libm::cos(a), r * libm::sin(a)))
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

/// Calls `chord` with each chord of the arc of `m` from `from` (XY, work mm), flattened within
/// [`CHORD_TOLERANCE`] as the G-code writer flattens it, until one returns `false`; whether
/// every chord returned `true`. Allocates nothing.
fn all_chords(
    from: WorkPoint,
    m: &Move,
    arc: ArcTo,
    mut chord: impl FnMut(Point, Point) -> bool,
) -> bool {
    let tau = std::f64::consts::TAU;
    let (cx, cy) = (arc.centre.x(), arc.centre.y());
    let radius = libm::hypot(from.x() - cx, from.y() - cy);
    let a0 = libm::atan2(from.y() - cy, from.x() - cx);
    let a1 = libm::atan2(m.to.y() - cy, m.to.x() - cx);
    let mut sweep = if arc.clockwise {
        -(a0 - a1).rem_euclid(tau)
    } else {
        (a1 - a0).rem_euclid(tau)
    };
    // A start on the end is a full circle.
    if sweep.abs() < 1e-9 && radius > 0.0 {
        sweep = if arc.clockwise { -tau } else { tau };
    }
    let step = 2.0 * libm::acos(1.0 - CHORD_TOLERANCE / radius.max(CHORD_TOLERANCE));
    // invariant: the count is a small positive whole number
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = (sweep.abs() / step.max(1e-6)).ceil().max(1.0) as usize;
    let mut start = Point::new(from.x(), from.y());
    for index in 1..=count {
        #[allow(clippy::cast_precision_loss)] // a small count
        let angle = a0 + sweep * index as f64 / count as f64;
        let end = if index == count {
            Point::new(m.to.x(), m.to.y())
        } else {
            Point::new(
                cx + radius * libm::cos(angle),
                cy + radius * libm::sin(angle),
            )
        };
        if !chord(start, end) {
            return false;
        }
        start = end;
    }
    true
}

/// The operations of `job` with a cutting move whose tool of radius `radius[operation]` leaves
/// `stock`'s outline (`0161` criterion 127, `specs/5mrn-cnc-stock-on-canvas` `adrs.md` ST6): a
/// straight move by its swept disc, an arc by the swept discs of its chords, each grown by the
/// flattening tolerance so the arc between them is covered.
#[must_use]
pub fn outside_stock(job: &CncJob, stock: &Stock, radius: &[f64]) -> Vec<usize> {
    let region = &stock.region;
    let mut out: Vec<usize> = Vec::new();
    let mut from = WorkPoint::mm(0.0, 0.0, 0.0);
    // Whether `from` lies inside, while known: a move that stays clear of the outline ends on the
    // same side, so a chain of moves reads the winding once.
    let mut inside_from: Option<bool> = None;
    for m in &job.moves {
        let r = radius.get(m.operation).copied().unwrap_or(0.0);
        let (a, b) = (
            Point::new(from.x(), from.y()),
            Point::new(m.to.x(), m.to.y()),
        );
        let mut clear = false;
        if m.kind != MoveKind::Rapid && !out.contains(&m.operation) {
            let inside = *inside_from.get_or_insert_with(|| region.contains(a));
            clear = match m.arc {
                None => region.holds_sweep(a, b, r, inside),
                Some(arc) => all_chords(from, m, arc, |p, q| {
                    region.holds_sweep(p, q, r + CHORD_TOLERANCE, inside)
                }),
            };
            if !clear {
                out.push(m.operation);
            }
        }
        // The side of the end is known only when the move did not cross the outline.
        inside_from = match (m.arc, inside_from) {
            (_, Some(inside)) if clear => Some(inside),
            (None, Some(inside)) if region.holds_sweep(a, b, 0.0, true) => Some(inside),
            _ => None,
        };
        from = m.to;
    }
    out
}

/// How far an operation of `depth` mm cuts into the bed below `stock`, when it passes the
/// stock's allowance (criterion 126): `None` within Thickness plus Into the bed.
#[must_use]
pub fn into_bed_mm(depth: f64, stock: &Stock) -> Option<f64> {
    (depth > stock.depth_limit().as_mm() + 1e-9).then(|| depth - stock.thickness.as_mm())
}

/// The block check of an operation `name` that cuts `by` mm into the bed (criterion 126):
/// "Profile 2 cuts 1.7 mm into the bed."
#[must_use]
pub fn into_bed_text(name: &str, by: f64) -> String {
    format!("{name} cuts {by:.1} mm into the bed.")
}

/// The warn check of an operation `name` that cuts outside the stock (criterion 127).
#[must_use]
pub fn outside_stock_text(name: &str) -> String {
    format!("{name} cuts outside the stock.")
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

/// The warn check of a V-carve `name` whose Max depth `depth` mm is deeper than its bit cuts
/// (`limit` mm, the cutting length; criteria 133 and 134): with "Go deeper than the bit" on it
/// says the exception stands, off it says the stored value is too deep for the bit.
#[must_use]
pub fn deeper_than_bit_text(name: &str, depth: f64, limit: f64, go_deeper: bool) -> String {
    let mm = |v: f64| format!("{}", (v * 1000.0).round() / 1000.0);
    if go_deeper {
        format!("{name} goes deeper than the bit cuts ({} mm).", mm(limit))
    } else {
        format!(
            "{name}: Max depth {} mm is deeper than the bit cuts ({} mm).",
            mm(depth),
            mm(limit)
        )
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

/// The warn check of a Pocket `name` whose Offset leaves nothing of `n` items (criterion 147, UX
/// 29.2): "Pocket 1: 1 item is gone at this offset."
#[must_use]
pub fn gone_text(name: &str, n: usize) -> String {
    if n == 1 {
        format!("{name}: 1 item is gone at this offset.")
    } else {
        format!("{name}: {n} items are gone at this offset.")
    }
}

/// The output group's line of a Plunge Pocket `name` (criterion 140, UX 28.2): "Pocket 1: Plunge,
/// 214 holes, finish engagement at most 40 %", without the finish part when it has none.
#[must_use]
pub fn plunge_line(name: &str, holes: usize, finish_pct: Option<u32>) -> String {
    let noun = if holes == 1 { "hole" } else { "holes" };
    match finish_pct {
        Some(pct) => {
            format!("{name}: Plunge, {holes} {noun}, finish engagement at most {pct} %")
        }
        None => format!("{name}: Plunge, {holes} {noun}"),
    }
}

/// The warn line of an Edge radius pass `pass` of Pocket `name` whose tool is no ball end mill
/// (criterion 153, UX 30.4): "Pocket 1, Edge: needs a ball end mill."
#[must_use]
pub fn needs_ball_text(name: &str, pass: &str) -> String {
    format!("{name}, {pass}: needs a ball end mill.")
}

/// The warn line of a Clear pass `pass` of Pocket `name` that cuts into an earlier Edge radius
/// pass's round of `r` mm (UX N65): "Pocket 1, Floor cuts into the 3 mm edge radius."
#[must_use]
pub fn into_edge_text(name: &str, pass: &str, r: f64) -> String {
    let mm = (r * 1000.0).round() / 1000.0;
    format!("{name}, {pass} cuts into the {mm} mm edge radius.")
}

/// The output group's line of a Pocket `name` of `passes` passes on `tools` tools (criterion
/// 154, UX 30.4): "Pocket 1: 3 passes, 2 tools".
#[must_use]
pub fn passes_line(name: &str, passes: usize, tools: usize) -> String {
    let noun = if tools == 1 { "tool" } else { "tools" };
    format!("{name}: {passes} passes, {tools} {noun}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c153_c154_n65_the_pass_lines_read_as_the_ux_notes_say() {
        assert_eq!(
            needs_ball_text("Pocket 1", "Edge"),
            "Pocket 1, Edge: needs a ball end mill."
        );
        assert_eq!(
            into_edge_text("Pocket 1", "Floor", 3.0),
            "Pocket 1, Floor cuts into the 3 mm edge radius."
        );
        assert_eq!(passes_line("Pocket 1", 3, 2), "Pocket 1: 3 passes, 2 tools");
        assert_eq!(passes_line("Pocket 1", 2, 1), "Pocket 1: 2 passes, 1 tool");
    }

    #[test]
    fn c140_c147_the_plunge_line_and_the_gone_check_read_as_the_ux_notes_say() {
        assert_eq!(
            plunge_line("Pocket 1", 214, Some(40)),
            "Pocket 1: Plunge, 214 holes, finish engagement at most 40 %"
        );
        assert_eq!(plunge_line("Pocket 2", 1, None), "Pocket 2: Plunge, 1 hole");
        assert_eq!(
            gone_text("Pocket 1", 1),
            "Pocket 1: 1 item is gone at this offset."
        );
    }
    use crate::job_moves::ArcTo;
    use curvyo_document_core::Length;

    /// A stock `degrees` turned about `(x, y)`, `w` by `h` mm, 10 mm thick.
    fn board(x: f64, y: f64, width: f64, length: f64, degrees: f64) -> Stock {
        let (sin, cos) = libm::sincos(degrees * (core::f64::consts::PI / 180.0));
        let at = |u: f64, v: f64| Point::new(x + u * cos - v * sin, y + u * sin + v * cos);
        let (w, h) = (width, length);
        Stock {
            region: crate::StockRegion::from_rings(vec![vec![
                at(0.0, 0.0),
                at(w, 0.0),
                at(w, h),
                at(0.0, h),
            ]])
            .unwrap(),
            thickness: Length::from_mm(10.0),
            into_bed: Length::from_mm(0.3),
        }
    }

    fn cut_at(x: f64, y: f64, op: usize) -> Move {
        Move {
            kind: MoveKind::Cut,
            to: WorkPoint::mm(x, y, -1.0),
            feed: None,
            operation: op,
            pass: 1,
            arc: None,
        }
    }

    #[test]
    fn c126_c127_a_depth_past_the_allowance_and_a_cut_outside_the_stock() {
        let stock = board(0.0, 0.0, 200.0, 150.0, 0.0);
        assert_eq!(into_bed_mm(10.3, &stock), None);
        let by = into_bed_mm(11.7, &stock).unwrap();
        assert_eq!(
            into_bed_text("Profile 2", by),
            "Profile 2 cuts 1.7 mm into the bed."
        );
        let rapid = Move {
            kind: MoveKind::Rapid,
            ..cut_at(100.0, 50.0, 0)
        };
        let job = CncJob {
            moves: vec![
                rapid,
                Move {
                    kind: MoveKind::Plunge,
                    ..cut_at(100.0, 50.0, 0)
                },
                cut_at(150.0, 50.0, 0),
                cut_at(198.0, 50.0, 1),
            ],
            ..CncJob::default()
        };
        // Operation 1's 3 mm tool at X 198 reaches 199.5 mm: inside; a 6 mm tool reaches 201.
        assert_eq!(
            outside_stock(&job, &stock, &[1.5, 1.5]),
            Vec::<usize>::new()
        );
        assert_eq!(outside_stock(&job, &stock, &[1.5, 3.0]), [1]);
        assert_eq!(
            outside_stock_text("Pocket 1"),
            "Pocket 1 cuts outside the stock."
        );
    }

    #[test]
    fn c4_a_rotated_stock_warns_a_cut_leaving_its_outline_and_not_one_inside() {
        // 200 x 150 turned 30 degrees about (100, 20): its unturned back-left corner area is off it.
        let stock = board(100.0, 20.0, 200.0, 150.0, 30.0);
        let job = |points: &[(f64, f64)]| CncJob {
            moves: std::iter::once(Move {
                kind: MoveKind::Rapid,
                ..cut_at(points[0].0, points[0].1, 0)
            })
            .chain(points.iter().map(|&(x, y)| cut_at(x, y, 0)))
            .collect(),
            ..CncJob::default()
        };
        // A small square around the board's centre stays inside.
        let (s, c) = libm::sincos(30_f64 * (core::f64::consts::PI / 180.0));
        let (cx, cy) = (100.0 + 100.0 * c - 75.0 * s, 20.0 + 100.0 * s + 75.0 * c);
        let inside = job(&[
            (cx - 10.0, cy - 10.0),
            (cx + 10.0, cy - 10.0),
            (cx + 10.0, cy + 10.0),
        ]);
        assert_eq!(outside_stock(&inside, &stock, &[1.5]), Vec::<usize>::new());
        // A pass along the unturned rectangle's front edge leaves the turned outline.
        let leaving = job(&[(110.0, 25.0), (290.0, 25.0)]);
        assert_eq!(outside_stock(&leaving, &stock, &[1.5]), [0]);
    }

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

    #[test]
    fn review6_an_arc_through_a_notch_between_its_poles_leaves_the_stock() {
        // 100 x 100 mm with a slot from the right edge, X 60 to 100, Y 60 to 68.
        let notched = |slot: bool| Stock {
            region: crate::StockRegion::from_rings(vec![if slot {
                [
                    (0.0, 0.0),
                    (100.0, 0.0),
                    (100.0, 60.0),
                    (60.0, 60.0),
                    (60.0, 68.0),
                    (100.0, 68.0),
                    (100.0, 100.0),
                    (0.0, 100.0),
                ]
                .map(|(x, y)| Point::new(x, y))
                .to_vec()
            } else {
                [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)]
                    .map(|(x, y)| Point::new(x, y))
                    .to_vec()
            }])
            .unwrap(),
            thickness: Length::from_mm(10.0),
            into_bed: Length::from_mm(0.3),
        };
        // Clockwise about (50, 50) from (30, 50) over the north to (70, 50): its ends and its
        // four poles lie on the board, its 45 degree point (64.1, 64.1) in the slot.
        let job = CncJob {
            moves: vec![
                Move {
                    kind: MoveKind::Rapid,
                    ..cut_at(30.0, 50.0, 0)
                },
                Move {
                    kind: MoveKind::Plunge,
                    ..cut_at(30.0, 50.0, 0)
                },
                Move {
                    arc: Some(ArcTo {
                        centre: WorkPoint::mm(50.0, 50.0, -1.0),
                        clockwise: true,
                    }),
                    ..cut_at(70.0, 50.0, 0)
                },
            ],
            ..CncJob::default()
        };
        assert_eq!(outside_stock(&job, &notched(true), &[1.0]), [0]);
        assert_eq!(
            outside_stock(&job, &notched(false), &[1.0]),
            Vec::<usize>::new()
        );
    }

    /// The chords of a counter-clockwise quarter arc of `radius` from (radius, 0) to (0, radius),
    /// as `all_chords` predicts them and as the Generic writer writes them as `G1` lines.
    fn chords_predicted_and_written(radius: f64) -> (usize, usize) {
        use crate::gcode::{GcodeHeader, OutputFormat, write_gcode};
        use crate::tool_builtins::builtin_tool;
        use crate::tool_change::ToolChange;
        use curvyo_document_core::Length;
        use curvyo_library_core::ProgramLines;

        let at = |kind, x: f64, y: f64| Move {
            kind,
            to: WorkPoint::mm(x, y, -1.0),
            feed: None,
            operation: 0,
            pass: 1,
            arc: None,
        };
        let start = [
            at(MoveKind::Rapid, radius, 0.0),
            at(MoveKind::Plunge, radius, 0.0),
        ];
        let arc = ArcTo {
            centre: WorkPoint::mm(0.0, 0.0, -1.0),
            clockwise: false,
        };
        let quarter = Move {
            arc: Some(arc),
            ..at(MoveKind::Cut, 0.0, radius)
        };
        let tool = builtin_tool("builtin-flat-3-175").unwrap();
        let safe = Length::from_mm(5.0);
        let change = ToolChange::default_for(safe, Length::from_mm(60.0));
        let header = GcodeHeader {
            page: "chords",
            tool: &tool,
            safe,
            change: &change,
            program: &ProgramLines::default(),
        };
        let lines = |moves: &[Move]| {
            let job = CncJob {
                moves: moves.to_vec(),
                ..CncJob::default()
            };
            write_gcode(&job, &header, OutputFormat::Generic, tool.rpm)
                .lines()
                .filter(|l| l.starts_with("G1"))
                .count()
        };
        let written = lines(&[start[0], start[1], quarter]) - lines(&start);
        let mut predicted = 0;
        all_chords(WorkPoint::mm(radius, 0.0, -1.0), &quarter, arc, |_, _| {
            predicted += 1;
            true
        });
        (predicted, written)
    }

    #[test]
    fn s1_c5_the_predicted_chord_count_of_an_arc_equals_the_written_count() {
        for radius in [3.0, 40.0] {
            let (predicted, written) = chords_predicted_and_written(radius);
            assert!(predicted > 4, "radius {radius}: {predicted} chords");
            assert_eq!(predicted, written, "radius {radius}");
        }
        // The two radii need different counts, so the test would notice a wrong tolerance.
        assert_ne!(
            chords_predicted_and_written(3.0).0,
            chords_predicted_and_written(40.0).0
        );
        // The writer's tolerance is a constant of its own, not the generator's.
        assert!((CHORD_TOLERANCE - FLATTEN_TOLERANCE_MM).abs() < f64::EPSILON);
    }
}

#[cfg(test)]
mod depth_tests {
    use super::deeper_than_bit_text;

    /// Criteria 133 and 134: the two words of the warn check, at most 70 characters.
    #[test]
    fn c133_the_deeper_than_bit_checks_read_as_the_spec_says() {
        let stored = deeper_than_bit_text("V-carve 1", 20.0, 12.7, false);
        assert_eq!(
            stored,
            "V-carve 1: Max depth 20 mm is deeper than the bit cuts (12.7 mm)."
        );
        let allowed = deeper_than_bit_text("V-carve 1", 20.0, 12.7, true);
        assert_eq!(
            allowed,
            "V-carve 1 goes deeper than the bit cuts (12.7 mm)."
        );
        assert!(stored.len() <= 70 && allowed.len() <= 70);
    }
}

/// The warn line of `count` items of the operation `name` skipped for `reason`, at most 70
/// characters, a long name cut first (`specs/bn46-cnc-flat-and-round-operations` criterion 3,
/// `ux-notes.md` 5).
#[must_use]
pub fn skip_text(name: &str, reason: crate::job_moves::Skip, count: usize) -> String {
    use crate::job_moves::Skip;
    let one = count == 1;
    let tail = match reason {
        Skip::OpenPath => format!(
            "{count} open {} not milled.",
            if one { "path is" } else { "paths are" }
        ),
        Skip::NotCircle => format!(
            "{count} {}; skipped.",
            if one {
                "item is not a circle"
            } else {
                "items are not circles"
            }
        ),
        Skip::NoRoom => format!(
            "{count} {} no wider than the tool; use Drill.",
            if one { "hole is" } else { "holes are" }
        ),
        Skip::TooSmall => format!(
            "{count} {} too narrow for this tool.",
            if one { "item is" } else { "items are" }
        ),
        Skip::NotRectangle => format!(
            "{count} {}; skipped.",
            if one {
                "item is not a rectangle"
            } else {
                "items are not rectangles"
            }
        ),
        Skip::Narrow => format!(
            "{count} {} narrower than the tool.",
            if one { "slot is" } else { "slots are" }
        ),
    };
    let room = 70usize.saturating_sub(tail.chars().count() + 2);
    let name: String = if name.chars().count() > room {
        let cut: String = name.chars().take(room.saturating_sub(1)).collect();
        format!("{cut}\u{2026}")
    } else {
        name.to_owned()
    };
    format!("{name}: {tail}")
}
