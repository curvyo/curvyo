//! Independent acceptance tests of `specs/0161-cnc-output` criteria 137, 138, 147 and 137 to 139
//! edge cases (slices 13 and 14), written from the spec before the implementation was read. The
//! gouge check samples the tool-centre path on its own (the walls and the island are analytic
//! shapes here, not the implementation's outlines). The swept area is the test raster of
//! `support/swept.rs`.
#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::many_single_char_names
)]

#[path = "support/one_tool.rs"]
#[allow(dead_code)]
mod one_tool;
#[path = "support/swept.rs"]
mod swept;

use curvyo_cnc_core::{
    Clearing, CncJob, Depth, GcodeHeader, ItemOutline, JobOperation, MoveKind, OpKind,
    OperationSettings, OutputFormat, Pattern, StepDown, Tool, ToolChange, ToolDiameter, build_job,
    write_gcode,
};
use curvyo_document_core::{Length, Point, Vec2};
use swept::{Fine, level_cuts, sweep};

/// The page height: page y maps to work y = 150 - y.
const H: f64 = 150.0;
const K: f64 = 0.552_284_749_830_793_4;

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    let p = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
    ItemOutline {
        anchors: p
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

fn circle(cx: f64, cy: f64, r: f64) -> ItemOutline {
    let k = K * r;
    let at = |x: f64, y: f64, h: Vec2| (Point::new(x, y), Vec2::new(-h.x, -h.y), h);
    ItemOutline {
        anchors: vec![
            at(cx + r, cy, Vec2::new(0.0, k)),
            at(cx, cy + r, Vec2::new(-k, 0.0)),
            at(cx - r, cy, Vec2::new(0.0, -k)),
            at(cx, cy - r, Vec2::new(k, 0.0)),
        ],
        closed: true,
    }
}

/// A 6 mm flat end mill cutting `step_down` mm per level.
fn mill(step_down: f64) -> Tool {
    let mut tool = Tool::default_with_id("default");
    tool.diameter = ToolDiameter::new(6.0).unwrap();
    tool.step_down = StepDown::new(step_down).unwrap();
    tool
}

/// A Pocket of `clearing`, `depth` deep, with the `key` = `value` edit of the panel applied.
fn pocket(
    items: Vec<Vec<ItemOutline>>,
    clearing: Clearing,
    depth: f64,
    tool: Tool,
    edit: Option<(&str, &str)>,
) -> JobOperation {
    let mut settings = OperationSettings::new(OpKind::Pocket, &tool, 60.0);
    settings.depth = Depth::new(depth).unwrap();
    settings.pocket.clearing = clearing;
    if let Some((key, value)) = edit {
        settings = settings
            .edit(key, value, std::slice::from_ref(&tool), 60.0)
            .unwrap();
    }
    JobOperation {
        settings,
        tool,
        items,
        own_tabs: Vec::new(),
    }
}

fn job(op: &JobOperation) -> CncJob {
    build_job(
        std::slice::from_ref(op),
        Length::from_mm(H),
        Length::from_mm(5.0),
    )
}

/// The work-coordinate box `(x0, y0, x1, y1)` of a page box `(x, y, w, h)`.
fn work_box(x: f64, y: f64, w: f64, h: f64) -> (f64, f64, f64, f64) {
    (x, H - y - h, x + w, H - y)
}

/// The page centre `(cx, cy)` in work coordinates.
fn work_at(cx: f64, cy: f64) -> (f64, f64) {
    (cx, H - cy)
}

/// Every cut and plunge point of `j` in work mm, the chords sampled every 0.1 mm.
fn path_points(j: &CncJob) -> Vec<(f64, f64)> {
    let chorded = one_tool::chords(&j.moves);
    let mut out = Vec::new();
    let mut from: Option<(f64, f64)> = None;
    for m in &chorded {
        let to = (m.to.x(), m.to.y());
        if let Some(a) = from.filter(|_| m.kind == MoveKind::Cut || m.kind == MoveKind::Plunge) {
            let len = libm::hypot(to.0 - a.0, to.1 - a.1);
            let n = (len / 0.1).ceil().max(1.0) as usize;
            for k in 1..=n {
                let t = k as f64 / n as f64;
                out.push((a.0 + (to.0 - a.0) * t, a.1 + (to.1 - a.1) * t));
            }
        }
        from = Some(to);
    }
    out
}

/// The distance from `p` to the nearest side of the box, negative outside it.
fn wall_distance(p: (f64, f64), b: (f64, f64, f64, f64)) -> f64 {
    (p.0 - b.0).min(b.2 - p.0).min(p.1 - b.1).min(b.3 - p.1)
}

/// Gouge check (criteria 36 (a), 137): every tool-centre point keeps `r + leave` from the
/// outline's walls (inside them) and `island_r + r + leave` from each island's centre.
fn assert_gouge_free(
    name: &str,
    j: &CncJob,
    walls: (f64, f64, f64, f64),
    islands: &[((f64, f64), f64)],
    r: f64,
    leave: f64,
) -> usize {
    let pts = path_points(j);
    let mut worst_wall = f64::INFINITY;
    let mut worst_island = f64::INFINITY;
    for &p in &pts {
        worst_wall = worst_wall.min(wall_distance(p, walls) - (r + leave));
        for &(c, rad) in islands {
            let d = libm::hypot(p.0 - c.0, p.1 - c.1) - (rad + r + leave);
            worst_island = worst_island.min(d);
        }
    }
    assert!(
        worst_wall >= -0.01,
        "{name}: a tool centre {worst_wall:.4} mm inside the wall's reach (gouge)"
    );
    assert!(
        worst_island >= -0.01,
        "{name}: a tool centre {worst_island:.4} mm inside the island's reach (gouge)"
    );
    pts.len()
}

/// The area `op` sweeps on a raster of `cell` mm over the page box `(x, y, w, h)`.
fn swept_area(op: &JobOperation, area: (f64, f64, f64, f64), cell: f64) -> Fine {
    let j = job(op);
    let z = -op.settings.depth.get();
    let (x, y, w, h) = area;
    let mut fine = Fine::new(x - 1.0, H - y - h - 1.0, w + 2.0, h + 2.0, cell);
    let flat = one_tool::chords(&j.moves);
    let chorded = CncJob { moves: flat, ..j };
    sweep(
        &mut fine,
        &chorded,
        &level_cuts(&chorded, z),
        op.tool.diameter.get() / 2.0,
        z,
    );
    fine
}

fn island_pocket() -> Vec<Vec<ItemOutline>> {
    vec![vec![rect(20.0, 20.0, 60.0, 40.0), circle(50.0, 40.0, 6.0)]]
}

const BOX60: (f64, f64, f64, f64) = (20.0, 20.0, 60.0, 40.0);

// --- criterion 137: Adaptive stays inside the walls and the island (gouge, independent) -------

#[test]
fn c137_adaptive_and_rings_never_gouge_the_walls_or_the_island() {
    let walls = work_box(BOX60.0, BOX60.1, BOX60.2, BOX60.3);
    let island = [(work_at(50.0, 40.0), 6.0)];
    for clearing in [Clearing::Adaptive, Clearing::Rings] {
        let op = pocket(island_pocket(), clearing, 1.0, mill(1.0), None);
        let j = job(&op);
        let n = assert_gouge_free(&format!("{clearing:?}"), &j, walls, &island, 3.0, 0.0);
        assert!(n > 100, "{clearing:?}: only {n} path points sampled");
    }
}

#[test]
fn c137_tiny_engagement_of_5_percent_clears_as_rings_within_0_05_mm() {
    // A 30 x 20 mm pocket with a 4 mm island (the 60 x 40 one takes 30 s in a debug build).
    let small = || vec![vec![rect(20.0, 20.0, 30.0, 20.0), circle(35.0, 30.0, 4.0)]];
    let rings = pocket(small(), Clearing::Rings, 1.0, mill(1.0), None);
    let tiny = pocket(
        small(),
        Clearing::Adaptive,
        1.0,
        mill(1.0),
        Some(("engagement_percent", "5")),
    );
    let box30 = (20.0, 20.0, 30.0, 20.0);
    let a = swept_area(&tiny, box30, 0.02);
    let b = swept_area(&rings, box30, 0.02);
    let off = a.farthest_from(&b, 0.2);
    assert!(off <= 0.05, "5 % Adaptive is {off} mm off Rings");
    let off_back = b.farthest_from(&a, 0.2);
    assert!(off_back <= 0.05, "Rings is {off_back} mm off 5 % Adaptive");
}

// --- criterion 138: Plunge holes and their spacing ----------------------------------------------

#[test]
fn c138_plunge_holes_keep_the_tool_radius_from_walls_and_island_grid_and_staggered() {
    let walls = work_box(BOX60.0, BOX60.1, BOX60.2, BOX60.3);
    let island = [(work_at(50.0, 40.0), 6.0)];
    for pattern in [Pattern::Grid, Pattern::Staggered] {
        let mut op = pocket(island_pocket(), Clearing::Plunge, 4.0, mill(2.0), None);
        op.settings.pocket.finish = false;
        op.settings.pocket.pattern = pattern;
        let j = job(&op);
        let holes = j.reports[0].holes;
        assert!(holes > 0, "{pattern:?}: no holes");
        let plunges: Vec<(f64, f64)> = j
            .moves
            .iter()
            .filter(|m| m.kind == MoveKind::Plunge)
            .map(|m| (m.to.x(), m.to.y()))
            .collect();
        assert_eq!(plunges.len(), holes, "{pattern:?}: one plunge per hole");
        assert_gouge_free(&format!("{pattern:?} holes"), &j, walls, &island, 3.0, 0.0);
    }
}

#[test]
fn c138_a_wider_spacing_makes_fewer_holes_and_the_range_is_50_to_100() {
    let tight = job(&pocket(
        island_pocket(),
        Clearing::Plunge,
        4.0,
        mill(2.0),
        Some(("spacing_percent", "50")),
    ));
    let wide = job(&pocket(
        island_pocket(),
        Clearing::Plunge,
        4.0,
        mill(2.0),
        Some(("spacing_percent", "100")),
    ));
    assert!(tight.reports[0].holes > wide.reports[0].holes);
    for bad in ["49", "101"] {
        let tools = vec![mill(2.0)];
        let s = OperationSettings::new(OpKind::Pocket, &tools[0], 60.0);
        assert!(
            s.edit("spacing_percent", bad, &tools, 60.0).is_err(),
            "spacing {bad} accepted"
        );
    }
}

// --- criterion 147: the signed Offset moves the island the other way (outline offset rule) ---------------------------

#[test]
fn c147_offset_grows_the_island_for_plus_and_shrinks_it_for_minus() {
    // A 40 mm square with a 5 mm island at its centre, 6 mm tool: the tool centre keeps 3 mm off
    // the island's edge, so the nearest cut to its centre is 5 + 3 mm away with Offset 0. The
    // area is the outline offset by Offset (criterion 147), so +1 mm shrinks the island to 4 mm
    // (7 mm) and -1 mm grows it to 6 mm (9 mm). The spec's parenthesis "a hole gets bigger when
    // the area grows" contradicts that rule; the rule is tested here (see the report).
    let centre = work_at(50.0, 50.0);
    let nearest = |offset: &str| {
        let op = pocket(
            vec![vec![rect(30.0, 30.0, 40.0, 40.0), circle(50.0, 50.0, 5.0)]],
            Clearing::Rings,
            1.0,
            mill(1.0),
            Some(("offset_mm", offset)),
        );
        let j = job(&op);
        path_points(&j)
            .iter()
            .map(|p| libm::hypot(p.0 - centre.0, p.1 - centre.1))
            .fold(f64::INFINITY, f64::min)
    };
    let plus = nearest("1");
    let minus = nearest("-1");
    let zero = nearest("0");
    assert!((zero - 8.0).abs() <= 0.05, "Offset 0: {zero}");
    assert!(
        (plus - 7.0).abs() <= 0.05,
        "Offset +1 mm: island 4 mm, centre path {plus}"
    );
    assert!(
        (minus - 9.0).abs() <= 0.05,
        "Offset -1 mm: island 6 mm, centre path {minus}"
    );
}

// --- edge cases ----------------------------------------------------------------------------------

#[test]
fn edge_a_pocket_narrower_than_the_tool_cuts_nothing_for_any_clearing() {
    for clearing in [Clearing::Rings, Clearing::Adaptive, Clearing::Plunge] {
        let op = pocket(
            vec![vec![rect(20.0, 20.0, 5.0, 40.0)]],
            clearing,
            1.0,
            mill(1.0),
            None,
        );
        let j = job(&op);
        assert!(
            j.is_empty(),
            "{clearing:?} cut a 5 mm strip with a 6 mm tool"
        );
    }
}

#[test]
fn edge_a_tool_as_wide_as_the_pocket_stays_on_the_centre_line() {
    let walls = work_box(20.0, 20.0, 6.0, 40.0);
    for clearing in [Clearing::Rings, Clearing::Adaptive, Clearing::Plunge] {
        let op = pocket(
            vec![vec![rect(20.0, 20.0, 6.0, 40.0)]],
            clearing,
            1.0,
            mill(1.0),
            None,
        );
        let j = job(&op);
        // The centre line x = 23 mm: nothing further from it than the 0.01 mm tolerance, and
        // nothing outside the walls. Empty output is also a valid reading of "too narrow".
        let pts = path_points(&j);
        for p in &pts {
            assert!(
                wall_distance(*p, walls) >= -0.01,
                "{clearing:?}: a point {p:?} outside the strip"
            );
            assert!(
                (p.0 - 23.0).abs() <= 0.01,
                "{clearing:?}: {p:?} is off the centre line x = 23 mm"
            );
        }
    }
}

#[test]
fn edge_an_island_touching_the_wall_clears_as_rings_does() {
    // The island's rim touches the pocket's right wall at x = 80 mm.
    let touching = vec![vec![rect(20.0, 20.0, 60.0, 40.0), circle(74.0, 40.0, 6.0)]];
    let rings = pocket(touching.clone(), Clearing::Rings, 1.0, mill(1.0), None);
    let adaptive = pocket(touching, Clearing::Adaptive, 1.0, mill(1.0), None);
    let a = swept_area(&adaptive, BOX60, 0.02);
    let b = swept_area(&rings, BOX60, 0.02);
    let off = a.farthest_from(&b, 0.2);
    assert!(off <= 0.05, "touching island: Adaptive {off} mm off Rings");
    let walls = work_box(BOX60.0, BOX60.1, BOX60.2, BOX60.3);
    assert_gouge_free(
        "touching island",
        &job(&adaptive),
        walls,
        &[(work_at(74.0, 40.0), 6.0)],
        3.0,
        0.0,
    );
}

#[test]
fn edge_the_same_adaptive_job_is_byte_identical_in_one_process() {
    let op = pocket(island_pocket(), Clearing::Adaptive, 2.0, mill(1.0), None);
    let safe = Length::from_mm(5.0);
    let text = || {
        let change = ToolChange::default_for(safe, Length::from_mm(60.0));
        let header = GcodeHeader {
            page: "Generic",
            tool: &op.tool,
            safe,
            change: &change,
            program: &curvyo_library_core::ProgramLines::default(),
        };
        write_gcode(&job(&op), &header, OutputFormat::Grbl, op.tool.rpm)
    };
    let first = text();
    let second = text();
    assert_ne!(first.len(), 0);
    assert!(first == second, "two builds of one job differ");
}
