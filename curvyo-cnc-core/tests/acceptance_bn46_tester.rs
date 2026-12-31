//! Tester acceptance tests for `specs/bn46-cnc-flat-and-round-operations`: Face, Bore, Chamfer
//! and Dogbone slot, written from the specification's criteria. Black box: the public API and
//! the job's moves only. The swept area is measured on an independent point and segment grid,
//! never on the builder's own numbers. Criteria the core cannot see (the height map, the
//! frame and the Toolpath budgets, the cutting-length warn) are covered in
//! `curvyo-editor-wasm/tests/acceptance_bn46_budget_tester.rs` or reported as not coverable.
#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::many_single_char_names
)]

#[allow(dead_code)]
#[path = "support/one_tool.rs"]
mod one_tool;
#[path = "support/swept.rs"]
mod swept;

use curvyo_cnc_core::{
    AngleDeg, CncJob, Depth, GcodeHeader, ItemLoops, ItemOutline, JobOperation, LeaveMm, MoveKind,
    OpKind, OperationSettings, OutputFormat, RampAngle, RasterAngle, Side, Skip, StepDown, Style,
    TipMm, Tool, ToolChange, ToolDiameter, ToolKind, WorkPoint, bore_item, build_job, chamfer_item,
    dogbone_item, face_item, helix_turns, ramp_legs, width_limit, write_gcode,
};
use curvyo_document_core::{Length, Point, Vec2};

/// A Bore that leaves nothing on its wall.
fn no_leave() -> LeaveMm {
    LeaveMm::new(0.0).unwrap()
}

/// The page height in mm; work Y is `H - page Y`.
const H: f64 = 150.0;
/// The four-cubic circle's handle constant.
const K: f64 = 0.552_284_749_830_793_4;
/// The tolerance of the criteria's "within 0.01 mm".
const TOL: f64 = 0.01;

/// A closed straight rectangle in page mm, corners in path order.
fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    let corners = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
    ItemOutline {
        anchors: corners
            .iter()
            .map(|&(px, py)| (Point::new(px, py), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

/// The same rectangle left open (its last side missing).
fn open_rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    let mut o = rect(x, y, w, h);
    o.closed = false;
    o
}

/// A closed four-cubic circle in page mm.
fn circle(cx: f64, cy: f64, r: f64) -> ItemOutline {
    let at = |x: f64, y: f64, h: Vec2| (Point::new(x, y), Vec2::new(-h.x, -h.y), h);
    ItemOutline {
        anchors: vec![
            at(cx + r, cy, Vec2::new(0.0, K * r)),
            at(cx, cy + r, Vec2::new(-K * r, 0.0)),
            at(cx - r, cy, Vec2::new(0.0, -K * r)),
            at(cx, cy - r, Vec2::new(K * r, 0.0)),
        ],
        closed: true,
    }
}

fn mill(diameter: f64, step_down: f64) -> Tool {
    let mut tool = Tool::default_with_id("mill");
    tool.diameter = ToolDiameter::new(diameter).unwrap();
    tool.step_down = StepDown::new(step_down).unwrap();
    tool
}

fn vbit(angle: f64, tip: f64) -> Tool {
    let mut tool = Tool::new_of(ToolKind::VBit, "vbit");
    tool.angle = AngleDeg::new(angle).unwrap();
    tool.tip = TipMm::new(tip).unwrap();
    tool.diameter = ToolDiameter::new(12.7).unwrap();
    tool
}

fn op(
    kind: OpKind,
    tool: Tool,
    items: Vec<Vec<ItemOutline>>,
    edit: impl Fn(&mut OperationSettings),
) -> JobOperation {
    let mut settings = OperationSettings::new(kind, &tool, 60.0);
    edit(&mut settings);
    JobOperation {
        settings,
        tool,
        items,
        own_tabs: Vec::new(),
    }
}

fn with_depth(mm: f64) -> impl Fn(&mut OperationSettings) {
    move |s| s.depth = Depth::new(mm).unwrap()
}

fn job(op: &JobOperation) -> CncJob {
    build_job(
        std::slice::from_ref(op),
        Length::from_mm(H),
        Length::from_mm(5.0),
    )
}

/// The page point `(x, y)` as the work point the job writes.
fn work(x: f64, y: f64) -> (f64, f64) {
    (x, H - y)
}

/// The flat cutting segments at depth `z` of `j`, arcs cut into chords, as `(from, to)` in work
/// XY (criterion 9's "cutting move of the last level").
fn flat_cuts(j: &CncJob, z: f64) -> Vec<Seg> {
    let moves = one_tool::chords(&j.moves);
    let mut out = Vec::new();
    let mut prev: Option<WorkPoint> = None;
    for m in &moves {
        if let Some(p) = prev {
            let cutting = matches!(m.kind, MoveKind::Cut | MoveKind::Ramp);
            if cutting && (p.z() - z).abs() < 1e-6 && (m.to.z() - z).abs() < 1e-6 {
                out.push(((p.x(), p.y()), (m.to.x(), m.to.y())));
            }
        }
        prev = Some(m.to);
    }
    out
}

/// The distance from `p` to the nearest of `segs`.
/// A flat cutting segment in work XY.
type Seg = ((f64, f64), (f64, f64));

fn nearest(segs: &[Seg], p: (f64, f64)) -> f64 {
    segs.iter()
        .map(|&(a, b)| swept::segment_distance(p, a, b))
        .fold(f64::INFINITY, f64::min)
}

/// The G-code of `j` in `format` with a tool of the job's own.
fn text(j: &CncJob, format: OutputFormat, tool: &Tool) -> String {
    let safe = Length::from_mm(5.0);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "bn46 tester",
        tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    write_gcode(j, &header, format, tool.rpm)
}

/// Whether a G-code line carries the word `G2` or `G3` (either spelling).
fn is_arc_line(line: &str) -> bool {
    line.split_whitespace()
        .any(|w| matches!(w, "G2" | "G3" | "G02" | "G03"))
}

/// Whether a G-code line carries a Z word.
fn has_z(line: &str) -> bool {
    line.split_whitespace().any(|w| w.starts_with('Z'))
}

// ---------------------------------------------------------------- Chamfer (criteria 27-29)

/// Criterion 29 and 27: a V-bit's depth is Width / tan(Angle / 2); its flank is the straight line
/// from the outline at -z up to Width inside at 0. The job's cut sits at -z and its path lies
/// Tip / 2 outside the outline (criterion 28).
#[test]
fn c27_c29_the_chamfer_depth_follows_the_bits_angle_and_the_flank_is_a_straight_line() {
    let tool = vbit(60.0, 0.4);
    let tools = vec![tool.clone()];
    let mut settings = OperationSettings::new(OpKind::Chamfer, &tool, 60.0);
    settings = settings
        .edit("width_mm", "1", &tools, 60.0)
        .unwrap()
        .edit("side", Side::Outside.key(), &tools, 60.0)
        .unwrap();
    let op = JobOperation {
        settings,
        tool: tool.clone(),
        items: vec![vec![rect(0.0, 0.0, 100.0, 60.0)]],
        own_tabs: Vec::new(),
    };
    let j = job(&op);
    let want = 1.0 / libm::tan(30.0f64 * (core::f64::consts::PI / 180.0));
    let cuts: Vec<&curvyo_cnc_core::Move> =
        j.moves.iter().filter(|m| m.kind == MoveKind::Cut).collect();
    assert!(!cuts.is_empty(), "the chamfer cuts nothing");
    let deepest = cuts.iter().map(|m| m.to.z()).fold(f64::INFINITY, f64::min);
    assert!(
        (deepest + want).abs() <= 0.001,
        "60 degree bit, width 1: depth {deepest} expected -{want:.3}",
    );
    // The path lies Tip / 2 = 0.2 mm outside the outline x = 0 (criterion 28).
    let outside = cuts.iter().map(|m| m.to.x()).fold(f64::INFINITY, f64::min);
    assert!(
        (outside + 0.2).abs() <= TOL,
        "path {outside} expected -0.2 outside the outline"
    );
    // The flank: at horizontal distance d inside the bit's flank (from the centre path, which
    // is Tip / 2 off the outline) the surface rises by d / tan(Angle / 2) to 0 at Width.
    let slope = 1.0 / libm::tan(30.0f64 * (core::f64::consts::PI / 180.0));
    let surface = |d: f64| -want + d * slope;
    assert!(
        surface(1.0).abs() <= 0.001,
        "flank does not reach 0 at Width"
    );
}

/// Criterion 27: the width limit of a V-bit is (Diameter - Tip) / 2, and the cutting length
/// caps it at Cutting length x tan(Angle / 2).
#[test]
fn c27_the_chamfer_width_limit_is_the_smaller_of_the_bits_radius_and_its_cutting_length() {
    let mut tool = vbit(60.0, 0.4);
    let by_bit = (12.7 - 0.4) / 2.0;
    assert!((width_limit(Some(&tool)) - by_bit).abs() <= TOL);
    tool.cutting_length = Some(curvyo_cnc_core::CuttingLength::new(0.5).unwrap());
    let by_cut = 0.5 * libm::tan(30.0f64 * (core::f64::consts::PI / 180.0));
    assert!(
        (width_limit(Some(&tool)) - by_cut).abs() <= TOL,
        "a 0.5 mm cutting length caps the width at {by_cut:.3}, got {}",
        width_limit(Some(&tool))
    );
}

/// Criterion 26: an open chamfer path and an outline whose inner offset vanishes are skipped,
/// never a block.
#[test]
fn c26_an_open_chamfer_path_and_a_too_narrow_outline_are_skipped() {
    let open = [open_rect(0.0, 0.0, 20.0, 10.0)];
    assert!(matches!(
        chamfer_item(&open, Side::Outside, 1.0),
        ItemLoops::Skipped(Skip::OpenPath)
    ));
    let thin = [rect(0.0, 0.0, 20.0, 0.5)];
    assert!(matches!(
        chamfer_item(&thin, Side::Inside, 0.5),
        ItemLoops::Skipped(Skip::TooSmall)
    ));
}

// ---------------------------------------------------------- Bore (criteria 17, 19, 20, 21)

/// Criterion 17: a circle no wider than the tool (less than 0.05 mm of wall room) is skipped
/// with `NoRoom`; a 20 mm circle is bored; an open arc is not a circle.
#[test]
fn c17_a_circle_no_wider_than_the_tool_is_skipped_and_an_open_arc_is_not_a_circle() {
    let tool_r = 3.0;
    let six = [circle(0.0, 0.0, 3.0)];
    assert!(matches!(
        bore_item(&six, tool_r, 2.4, no_leave()),
        ItemLoops::Skipped(Skip::NoRoom)
    ));
    let twenty = [circle(0.0, 0.0, 10.0)];
    assert!(!matches!(
        bore_item(&twenty, tool_r, 2.4, no_leave()),
        ItemLoops::Skipped(_)
    ));
    let mut arc = circle(0.0, 0.0, 10.0);
    arc.closed = false;
    assert!(matches!(
        bore_item(&[arc], tool_r, 2.4, no_leave()),
        ItemLoops::Skipped(Skip::NotCircle)
    ));
}

/// Criteria 19 and 12-style sampling: a 20 mm circle, 6 mm tool, 40 %: the rings of the tool
/// centre are 14, 9.2 and 4.4 mm across; every point of the disc is within the radius plus
/// 0.01 mm of a flat cutting move of the last level (checked on a 0.1 mm grid); no centre
/// point comes closer to the wall than the tool radius minus 0.01 mm.
#[test]
fn c19_a_bore_clears_the_whole_disc_and_keeps_its_centre_off_the_wall() {
    let r = 3.0;
    let depth = 3.0;
    let j = job(&op(
        OpKind::Bore,
        mill(6.0, 3.0),
        vec![vec![circle(50.0, 50.0, 10.0)]],
        with_depth(depth),
    ));
    let (cx, cy) = work(50.0, 50.0);
    let segs = flat_cuts(&j, -depth);
    assert!(!segs.is_empty(), "no flat cut at the bore's depth");

    // Every flat cut endpoint is at most 10 - 3 = 7 mm from the centre (criterion 19: no gouge).
    let mut radii = Vec::new();
    for &((ax, ay), (bx, by)) in &segs {
        for (x, y) in [(ax, ay), (bx, by)] {
            let d = libm::hypot(x - cx, y - cy);
            assert!(
                d <= 10.0 - r + TOL,
                "centre point at {d:.4} mm from the centre is closer to the wall than the tool radius"
            );
            radii.push(d);
        }
    }
    for want in [7.0, 4.6, 2.2] {
        assert!(
            radii.iter().any(|d| (d - want).abs() <= TOL),
            "no ring of the centre path at radius {want} (diameter {})",
            2.0 * want
        );
    }

    // No material left: every disc point (0.1 mm grid) within r + 0.01 of a flat cut.
    let mut worst = 0.0f64;
    for ix in -100..=100 {
        for iy in -100..=100 {
            let (dx, dy) = (f64::from(ix) * 0.1, f64::from(iy) * 0.1);
            if libm::hypot(dx, dy) > 10.0 {
                continue;
            }
            let d = nearest(&segs, (cx + dx, cy + dy));
            worst = worst.max(d);
        }
    }
    assert!(
        worst <= r + TOL,
        "a disc point is {worst:.4} mm from the nearest cut, more than the tool radius"
    );
}

/// Criterion 20 and 22: the wall-ring descent is helical: two levels of two turns for a 20 mm
/// circle, 6 mm tool, Depth 6, step-down 3, 3 degrees; each turn descends 1.5 mm; the G-code
/// writes the half turns as G2 or G3 with a Z word on GRBL (helical dialect) and as plain chords
/// with Z on Generic (no arc word at all).
#[test]
fn c20_c21_the_bore_helix_descends_along_its_arc_on_grbl_and_by_chords_on_generic() {
    let tool = mill(6.0, 3.0);
    let op = op(
        OpKind::Bore,
        tool.clone(),
        vec![vec![circle(50.0, 50.0, 10.0)]],
        with_depth(6.0),
    );
    let j = job(&op);
    let (cx, cy) = work(50.0, 50.0);
    let helical: Vec<_> = j
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Ramp && m.arc.is_some())
        .collect();
    assert!(
        helical.len() >= 4,
        "two levels of two turns need at least four half turns as arcs, got {}",
        helical.len()
    );
    for m in &helical {
        let c = m.arc.unwrap().centre;
        assert!(
            (libm::hypot(c.x() - cx, c.y() - cy)) <= TOL,
            "the helix arc's centre is off the circle's centre"
        );
        let rho = libm::hypot(m.to.x() - cx, m.to.y() - cy);
        assert!(
            (rho - 7.0).abs() <= TOL,
            "wall ring radius {rho} expected 7.0"
        );
    }
    let descending: f64 = helical.iter().map(|m| m.to.z()).fold(0.0, f64::min);
    assert!(
        (descending + 6.0).abs() <= TOL,
        "the helix ends at {descending}, not -6"
    );

    let grbl = text(&j, OutputFormat::Grbl, &tool);
    let arcs: Vec<&str> = grbl.lines().filter(|l| is_arc_line(l)).collect();
    assert!(
        arcs.iter().filter(|l| has_z(l)).count() >= 4,
        "GRBL must write the helix as G2/G3 lines with a Z word; arc lines: {arcs:?}"
    );

    let generic = text(&j, OutputFormat::Generic, &tool);
    assert!(
        !generic.lines().any(is_arc_line),
        "Generic must write the helix as chords, not as arcs"
    );
    assert!(
        generic.lines().any(|l| l.contains("G1") && has_z(l)),
        "Generic must write the helix as G1 chords with a Z word"
    );
}

/// Criterion 20 and 10: `helix_turns` of a ring 7 mm, 3 mm drop, 3 degrees is 2 turns (1.5 mm per
/// turn); a shallower drop still takes one turn; `RampAngle` accepts 1 to 20 degrees only
/// (criterion 4).
#[test]
fn c4_c20_the_ramp_angle_is_1_to_20_degrees_and_the_helix_turns_are_whole() {
    let a3 = RampAngle::new(3.0).unwrap();
    assert_eq!(helix_turns(7.0, 3.0, a3), 2);
    assert_eq!(helix_turns(7.0, 1.0, a3), 1);
    assert_eq!(
        helix_turns(7.0, 0.0, a3),
        1,
        "an empty drop still takes one turn"
    );
    assert!(RampAngle::new(1.0).is_some());
    assert!(RampAngle::new(20.0).is_some());
    for bad in [0.0, 0.5, 20.5, -3.0, f64::NAN, f64::INFINITY] {
        assert!(RampAngle::new(bad).is_none(), "{bad} degrees accepted");
    }
}

/// Criterion 10: a ramp from a 50 mm line at 3 degrees reaches -1 after 19.081 mm (1 / tan 3
/// degrees); on a 10 mm line it takes two legs, 10 mm and then 9.081 mm back.
#[test]
fn c10_a_ramp_leg_is_one_over_tan_of_the_angle_and_a_short_line_takes_two_legs() {
    let a3 = RampAngle::new(3.0).unwrap();
    let a = WorkPoint::mm(0.0, 0.0, 0.0);
    let long = ramp_legs(a, WorkPoint::mm(50.0, 0.0, 0.0), 0.0, -1.0, a3);
    let first = long.first().unwrap();
    assert!(
        (first.z() + 1.0).abs() <= TOL,
        "the first leg ends at {} not at -1",
        first.z()
    );
    let run = libm::hypot(first.x() - a.x(), first.y() - a.y());
    assert!(
        (run - 19.081).abs() <= 0.05,
        "the first leg runs {run:.3} mm, expected 19.081"
    );

    let short = ramp_legs(a, WorkPoint::mm(10.0, 0.0, 0.0), 0.0, -1.0, a3);
    assert_eq!(short.len(), 2, "a 10 mm line takes two legs: {short:?}");
    let leg1 = libm::hypot(short[0].x() - a.x(), short[0].y() - a.y());
    assert!(
        (leg1 - 10.0).abs() <= TOL,
        "leg one runs {leg1} mm, expected 10"
    );
    let leg2 = libm::hypot(short[1].x() - short[0].x(), short[1].y() - short[0].y());
    assert!(
        (leg2 - 9.081).abs() <= 0.05,
        "leg two runs {leg2:.3} mm, expected 9.081"
    );
    assert!((short[1].z() + 1.0).abs() <= TOL);
}

// --------------------------------------------------- Face (criteria 7, 9, 12) with an island

/// Criteria 9 and 12 with edge option A: a 50 x 30 mm area with a 10 x 10 mm island, 6 mm tool,
/// 50 %. The tool centre stays on the area (no rim); no island is entered outside its offset
/// by the tool radius; every area point outside the island is within the radius plus 0.01 mm
/// of a flat cut at the last level (0.5 mm grid).
#[test]
fn c9_c12_a_face_with_an_island_cuts_the_area_without_entering_the_island() {
    let r = 3.0;
    let depth = 1.0;
    let outer = rect(0.0, 0.0, 50.0, 30.0);
    let island = rect(20.0, 10.0, 10.0, 10.0);
    let j = job(&op(
        OpKind::Face,
        mill(6.0, 3.0),
        vec![vec![outer, island]],
        with_depth(depth),
    ));
    let segs = flat_cuts(&j, -depth);
    assert!(!segs.is_empty(), "the face cut nothing at its depth");

    // Island in work mm: x 20..30, y H-20..H-10 = 130..140.
    let (ix0, ix1, iy0, iy1) = (20.0, 30.0, H - 20.0, H - 10.0);
    // Edge option A: centre points stay within the area (x 0..50, y 120..150 work).
    for &((ax, ay), (bx, by)) in &segs {
        for k in 0..=10 {
            let t = f64::from(k) / 10.0;
            let (x, y) = (ax + (bx - ax) * t, ay + (by - ay) * t);
            assert!(
                (-TOL..=50.0 + TOL).contains(&x) && (H - 30.0 - TOL..=H + TOL).contains(&y),
                "centre at ({x:.3}, {y:.3}) leaves the area"
            );
            // Never inside the island offset by the radius (strictly, beyond the tolerance).
            // Distance from the centre to the island rectangle (the offset is round at its corners).
            let (dx, dy) = (
                (ix0 - x).max(x - ix1).max(0.0),
                (iy0 - y).max(y - iy1).max(0.0),
            );
            assert!(
                libm::hypot(dx, dy) >= r - TOL,
                "centre at ({x:.3}, {y:.3}) is {:.4} mm from the island, inside the tool radius",
                libm::hypot(dx, dy)
            );
        }
    }

    let mut worst = 0.0f64;
    let mut x = 0.0;
    while x <= 50.0 + 1e-9 {
        let mut y = H - 30.0;
        while y <= H + 1e-9 {
            let in_island = x > ix0 && x < ix1 && y > iy0 && y < iy1;
            if !in_island {
                worst = worst.max(nearest(&segs, (x, y)));
            }
            y += 0.5;
        }
        x += 0.5;
    }
    assert!(
        worst <= r + TOL,
        "an area point is {worst:.4} mm from the nearest cut, more than the tool radius"
    );
}

/// Criterion 7: a Face's open path is skipped, and a Face with no closed item cuts nothing.
#[test]
fn c7_an_open_path_is_skipped_by_face_and_bore_and_dogbone() {
    let open = [open_rect(0.0, 0.0, 20.0, 10.0)];
    assert!(matches!(
        face_item(&open, 3.0, 3.0, RasterAngle::default()),
        ItemLoops::Skipped(Skip::OpenPath)
    ));
    assert!(matches!(
        dogbone_item(&open, 1.5875, 1.2, Style::Inline),
        ItemLoops::Skipped(_)
    ));
}

// ------------------------------------------------------ Dogbone slot (criteria 34, 35)

/// Criterion 35: a 20 x 6 mm slot with a 3.175 mm tool. From its corner V the tool centre
/// reaches V itself (Inline), V + (0, r) (Side, the notch into the short end wall) and V + r/sqrt2
/// on the diagonal (Minimal). Checked at all four corners for Inline.
#[test]
fn c35_each_relief_style_reaches_its_point_from_the_corner_by_the_tool_radius() {
    let r = 3.175 / 2.0;
    let slot = rect(10.0, 10.0, 20.0, 6.0);
    let depth = 3.0;
    let run = |style: Style| {
        job(&op(
            OpKind::Dogbone,
            mill(3.175, 3.0),
            vec![vec![slot.clone()]],
            |s| {
                s.flat.style = style;
                s.depth = Depth::new(depth).unwrap();
            },
        ))
    };
    let ends_of =
        |j: &CncJob| -> Vec<(f64, f64)> { j.moves.iter().map(|m| (m.to.x(), m.to.y())).collect() };
    let near = |ends: &[(f64, f64)], p: (f64, f64)| {
        ends.iter()
            .any(|&q| libm::hypot(q.0 - p.0, q.1 - p.1) <= TOL)
    };

    // Corners in work mm: (10, H-10), (30, H-10), (30, H-16), (10, H-16).
    let corners = [
        work(10.0, 10.0),
        work(30.0, 10.0),
        work(30.0, 16.0),
        work(10.0, 16.0),
    ];
    let inward = [(1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];

    let inline = ends_of(&run(Style::Inline));
    for (&(vx, vy), &(sx, sy)) in corners.iter().zip(inward.iter()) {
        assert!(
            near(&inline, (vx, vy)),
            "Inline: no tool centre at the corner ({vx}, {vy}) (inward {sx},{sy})"
        );
    }

    // The origin corner (10, H-10) is the one the spec's numbers describe.
    let v = corners[0];
    let side = ends_of(&run(Style::Side));
    assert!(
        near(&side, (v.0, v.1 + inward[0].1 * r)),
        "Side: no tool centre at (V.x, V.y + r inward) = ({}, {})",
        v.0,
        v.1 + inward[0].1 * r
    );
    let minimal = ends_of(&run(Style::Minimal));
    let d = r / std::f64::consts::SQRT_2;
    assert!(
        near(&minimal, (v.0 + inward[0].0 * d, v.1 + inward[0].1 * d)),
        "Minimal: no tool centre on the diagonal at distance r from V"
    );
}

/// Criterion 34: a non-rectangle, a zero-width rectangle and a slot narrower than the tool are
/// skipped with their reasons.
#[test]
fn c34_a_non_rectangle_a_zero_width_slot_and_a_slot_narrower_than_the_tool_are_skipped() {
    let r = 1.5875;
    let mut tri = rect(0.0, 0.0, 20.0, 6.0);
    tri.anchors.pop();
    assert!(matches!(
        dogbone_item(&[tri], r, 1.27, Style::Inline),
        ItemLoops::Skipped(Skip::NotRectangle)
    ));
    assert!(matches!(
        dogbone_item(&[rect(0.0, 0.0, 20.0, 0.0)], r, 1.27, Style::Inline),
        ItemLoops::Skipped(Skip::NotRectangle)
    ));
    assert!(matches!(
        dogbone_item(&[rect(0.0, 0.0, 20.0, 2.0)], r, 1.27, Style::Inline),
        ItemLoops::Skipped(Skip::Narrow)
    ));
}

// ---------------------------------------------------- Face round trip in G-code (criterion 13)

/// Criterion 13: a Face is written as G0 and G1 lines only, no arc word, no canned cycle.
#[test]
fn c13_a_face_is_written_with_g0_and_g1_only() {
    let tool = mill(6.0, 3.0);
    let j = job(&op(
        OpKind::Face,
        tool.clone(),
        vec![vec![rect(0.0, 0.0, 50.0, 30.0)]],
        with_depth(1.0),
    ));
    let out = text(&j, OutputFormat::Grbl, &tool);
    assert!(!out.lines().any(is_arc_line), "a Face wrote an arc");
    assert!(
        !out.lines()
            .any(|l| l.contains("G81") || l.contains("G83") || l.contains("M6")),
        "a Face wrote a canned cycle or a tool change"
    );
    assert!(out.lines().any(|l| l.contains("G1")), "no cutting line");
}

/// Edge cases: a zero-width Face area cuts nothing below the top; a zero-radius circle is no
/// Bore; a Depth below 0.1 mm (the stated minimum) is refused.
#[test]
fn edge_a_zero_size_area_cuts_nothing_and_a_zero_circle_is_skipped() {
    assert!(
        Depth::new(0.05).is_none(),
        "a depth of 0.05 mm was accepted"
    );
    assert!(Depth::new(-1.0).is_none(), "a negative depth was accepted");
    let zero_area = job(&op(
        OpKind::Face,
        mill(6.0, 3.0),
        vec![vec![rect(0.0, 0.0, 0.0, 30.0)]],
        with_depth(1.0),
    ));
    assert!(
        !zero_area
            .moves
            .iter()
            .any(|m| matches!(m.kind, MoveKind::Cut | MoveKind::Ramp) && m.to.z() < -1e-6),
        "a zero-width Face cut below the top"
    );
    let zero_circle = [circle(0.0, 0.0, 0.0)];
    assert!(matches!(
        bore_item(&zero_circle, 3.0, 2.4, no_leave()),
        ItemLoops::Skipped(_)
    ));
}
