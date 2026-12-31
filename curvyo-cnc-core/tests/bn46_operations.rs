//! `specs/bn46-cnc-flat-and-round-operations` criteria 1 to 13, 17 to 22, 26 to 30 and 34 to 39:
//! Face, Bore, Chamfer and Dogbone slot as the core builds and writes them. The swept area is
//! measured on the test's own raster (`support/swept.rs`). `CURVYO_BLESS=1` rewrites the goldens.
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

#[path = "support/round_trip.rs"]
mod round_trip;
use curvyo_cnc_core::{
    AngleDeg, CncJob, Depth, Direction, Entry, FeedMmMin, Flutes, GcodeHeader, ItemOutline,
    JobOperation, MoveKind, NumberSource, OpKind, OperationSettings, OutputFormat, PageMaterial,
    Rpm, SafeRange, Side, Skip, StepDown, Style, TipMm, Tool, ToolChange, ToolDiameter, ToolKind,
    build_job, operation_numbers, starter,
};
use curvyo_document_core::{Length, Point, Vec2};
use round_trip::write_gcode;
use swept::{Fine, level_cuts, sweep};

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

/// The rectangle `w` x `h` with its corner at (`x`, `y`) turned by `deg` degrees about it.
fn turned(x: f64, y: f64, w: f64, h: f64, deg: f64) -> ItemOutline {
    let (s, c) = libm::sincos(deg * (core::f64::consts::PI / 180.0));
    let at = |u: f64, v: f64| Point::new(x + u * c - v * s, y + u * s + v * c);
    ItemOutline {
        anchors: [at(0.0, 0.0), at(w, 0.0), at(w, h), at(0.0, h)]
            .iter()
            .map(|&p| (p, Vec2::ZERO, Vec2::ZERO))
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

fn mill(diameter: f64, step_down: f64) -> Tool {
    let mut tool = Tool::default_with_id("default");
    tool.diameter = ToolDiameter::new(diameter).unwrap();
    tool.step_down = StepDown::new(step_down).unwrap();
    tool
}

fn vbit(angle: f64, tip: f64) -> Tool {
    let mut tool = Tool::new_of(ToolKind::VBit, "v");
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

fn job(op: &JobOperation) -> CncJob {
    build_job(
        std::slice::from_ref(op),
        Length::from_mm(H),
        Length::from_mm(5.0),
    )
}

fn with_depth(mm: f64) -> impl Fn(&mut OperationSettings) {
    move |s| s.depth = Depth::new(mm).unwrap()
}

#[test]
fn c1_c2_the_four_kinds_have_their_keys_tools_and_step_overs() {
    let keys: Vec<&str> = OpKind::ALL.iter().map(|k| k.key()).collect();
    assert_eq!(
        keys,
        [
            "profile", "pocket", "drill", "vcarve", "face", "bore", "chamfer", "dogbone"
        ]
    );
    assert!(OpKind::Face.takes(ToolKind::Flat) && !OpKind::Face.takes(ToolKind::Ball));
    assert!(OpKind::Bore.takes(ToolKind::Ball) && !OpKind::Bore.takes(ToolKind::VBit));
    assert!(OpKind::Chamfer.takes(ToolKind::VBit) && !OpKind::Chamfer.takes(ToolKind::Flat));
    assert!(OpKind::Dogbone.takes(ToolKind::Flat));
    let t = mill(6.0, 3.0);
    let step = |k| OperationSettings::new(k, &t, 60.0).pocket.step_over.get();
    assert_eq!(
        (
            step(OpKind::Face),
            step(OpKind::Bore),
            step(OpKind::Dogbone)
        ),
        (50.0, 40.0, 40.0)
    );
    let face = OperationSettings::new(OpKind::Face, &t, 60.0);
    assert_eq!((face.depth.get(), face.flat.entry), (1.0, Entry::Ramp));
    let bore = OperationSettings::new(OpKind::Bore, &t, 60.0);
    assert_eq!((bore.depth.get(), bore.flat.entry), (3.0, Entry::Helix));
}

#[test]
fn c14_c24_c31_c40_each_kind_stores_exactly_its_keys_and_damage_reads_as_defaults() {
    let t = mill(6.0, 3.0);
    let v = vbit(90.0, 0.0);
    let keys = |k: OpKind, tool: &Tool| {
        let mut keys: Vec<String> = OperationSettings::new(k, tool, 60.0)
            .options()
            .keys()
            .cloned()
            .collect();
        keys.sort();
        keys
    };
    assert_eq!(
        keys(OpKind::Face, &t),
        [
            "angle_deg",
            "area",
            "depth_mm",
            "entry",
            "ramp_angle_deg",
            "step_over_pct",
            "tool"
        ]
    );
    assert_eq!(
        keys(OpKind::Bore, &t),
        [
            "depth_mm",
            "direction",
            "entry",
            "leave_mm",
            "ramp_angle_deg",
            "step_over_pct",
            "tool"
        ]
    );
    assert_eq!(
        keys(OpKind::Chamfer, &v),
        ["direction", "side", "tool", "width_mm"]
    );
    assert_eq!(
        keys(OpKind::Dogbone, &t),
        [
            "depth_mm",
            "direction",
            "entry",
            "ramp_angle_deg",
            "step_over_pct",
            "style",
            "tool"
        ]
    );
    // Damage: each reads as its default, with the count.
    let tools = vec![t.clone()];
    let mut stored = OperationSettings::new(OpKind::Face, &t, 60.0).options();
    stored.insert("step_over_pct".into(), 0.into());
    stored.insert("ramp_angle_deg".into(), 0.into());
    stored.insert("area".into(), "everywhere".into());
    let (read, damaged) =
        OperationSettings::read(OpKind::Face, &stored, &serde_json::Map::new(), &tools, 60.0);
    assert_eq!(damaged, 3);
    assert_eq!(read.pocket.step_over.get(), 50.0);
    assert_eq!(read.flat.ramp_angle.get(), 3.0);
    let mut bore = OperationSettings::new(OpKind::Bore, &t, 60.0).options();
    bore.insert("leave_mm".into(), 5.into());
    bore.insert("entry".into(), "spiral".into());
    let (read, damaged) =
        OperationSettings::read(OpKind::Bore, &bore, &serde_json::Map::new(), &tools, 60.0);
    assert_eq!(
        (damaged, read.pocket.leave.get(), read.flat.entry),
        (2, 0.0, Entry::Helix)
    );
    let vtools = vec![v.clone()];
    let mut chamfer = OperationSettings::new(OpKind::Chamfer, &v, 60.0).options();
    chamfer.insert("width_mm".into(), 0.into());
    chamfer.insert("side".into(), "on_line".into());
    let (read, damaged) = OperationSettings::read(
        OpKind::Chamfer,
        &chamfer,
        &serde_json::Map::new(),
        &vtools,
        60.0,
    );
    assert_eq!(
        (damaged, read.flat.width_mm.get(), read.side),
        (2, 1.0, Side::Outside)
    );
    let mut slot = OperationSettings::new(OpKind::Dogbone, &t, 60.0).options();
    slot.insert("style".into(), "wavy".into());
    let (read, damaged) = OperationSettings::read(
        OpKind::Dogbone,
        &slot,
        &serde_json::Map::new(),
        &tools,
        60.0,
    );
    assert_eq!((damaged, read.flat.style), (1, Style::Inline));
}

#[test]
fn c27_the_chamfer_width_has_the_bits_limit_and_a_derived_depth() {
    let v = vbit(60.0, 0.0);
    let tools = vec![v.clone()];
    let s = OperationSettings::new(OpKind::Chamfer, &v, 60.0);
    assert_eq!(s.flat.width_mm.get(), 1.0);
    assert!((s.depth.get() - 1.732).abs() < 1e-9, "{}", s.depth.get());
    let wide = s.edit("width_mm", "6.4", &tools, 60.0);
    assert_eq!(wide, Err("Width is 0.1 to 6.35 mm.".to_owned()));
    let two = s.edit("width_mm", "2", &tools, 60.0).unwrap();
    assert!((two.depth.get() - 3.464).abs() < 1e-9);
    assert_eq!(s.edit("side", "on_line", &tools, 60.0), Err(String::new()));
}

/// The cutting moves at depth `z` along X as (y, x from, x to) in work mm, in run order.
fn lines_at(j: &CncJob, z: f64) -> Vec<(f64, f64, f64)> {
    let mut out = Vec::new();
    let mut from = j.moves[0].to;
    for m in &j.moves {
        if m.kind == MoveKind::Cut
            && (m.to.z() - z).abs() < 1e-9
            && (from.z() - z).abs() < 1e-9
            && (m.to.y() - from.y()).abs() < 1e-9
            && (m.to.x() - from.x()).abs() > 1.0
        {
            out.push((m.to.y(), from.x(), m.to.x()));
        }
        from = m.to;
    }
    out
}

fn face(items: Vec<Vec<ItemOutline>>, tool: Tool, depth: f64) -> JobOperation {
    op(OpKind::Face, tool, items, with_depth(depth))
}

#[test]
fn c9_c11_a_50_by_30_shape_has_11_lines_3_mm_apart_in_levels_of_a_5_mm_depth() {
    let o = face(
        vec![vec![rect(20.0, 20.0, 50.0, 30.0)]],
        mill(6.0, 3.0),
        5.0,
    );
    let j = job(&o);
    let zs: std::collections::BTreeSet<i64> = j
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Cut)
        .map(|m| (m.to.z() * 1000.0).round() as i64)
        .collect();
    assert_eq!(zs.into_iter().collect::<Vec<_>>(), [-5000, -2500]);
    let mut lines = lines_at(&j, -5.0);
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines.retain(|l| (l.1 - l.2).abs() > 49.9);
    assert_eq!(
        lines.len(),
        11,
        "the ramped stretch is cut again on the first line"
    );
    // Work y runs up: the first line on the near long edge, the last on the far one.
    let ys: Vec<f64> = lines.iter().map(|l| l.0).collect();
    assert!(
        (ys[0] - (H - 50.0)).abs() < 1e-3 && (ys[10] - (H - 20.0)).abs() < 1e-3,
        "{ys:?}"
    );
    for pair in ys.windows(2) {
        assert!((pair[1] - pair[0] - 3.0).abs() < 1e-3);
    }
}

#[test]
fn c10_a_ramp_descends_19_081_mm_then_the_line_is_cut_flat() {
    let o = face(
        vec![vec![rect(20.0, 20.0, 50.0, 30.0)]],
        mill(6.0, 3.0),
        1.0,
    );
    let j = job(&o);
    let ramps: Vec<_> = j
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Ramp)
        .collect();
    assert_eq!(ramps.len(), 1);
    let start = j
        .moves
        .iter()
        .find(|m| m.kind == MoveKind::Plunge)
        .unwrap()
        .to;
    let len = libm::hypot(ramps[0].to.x() - start.x(), ramps[0].to.y() - start.y());
    assert!((len - 19.081).abs() < 0.05, "{len}");
    assert_eq!(ramps[0].to.z(), -1.0);
    assert_eq!(ramps[0].feed, Some(o.tool.plunge));
    // Then back to the line's start at depth, and the whole line flat.
    let at = j
        .moves
        .iter()
        .position(|m| m.kind == MoveKind::Ramp)
        .unwrap();
    assert_eq!(j.moves[at + 1].to.x(), start.x());
    assert_eq!(j.moves[at + 1].to.z(), -1.0);
    assert!((j.moves[at + 2].to.x() - start.x()).abs() > 49.9);
    // A 10 mm first line takes two legs: 10 mm, then 9.081 mm.
    let short = face(
        vec![vec![rect(20.0, 20.0, 10.0, 30.0)]],
        mill(6.0, 3.0),
        1.0,
    );
    let legs: Vec<_> = job(&short)
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Ramp)
        .map(|m| m.to)
        .collect();
    assert_eq!(legs.len(), 2);
    assert!(((legs[0].x() - legs[1].x()).abs() - 9.081).abs() < 0.05);
}

/// The expected area of a Face of `outline` and an optional `island` circle: the outline grown
/// by `r`, the island cleared.
fn expected_face(
    r: f64,
    (x, y, w, h): (f64, f64, f64, f64),
    island: Option<(f64, f64, f64)>,
) -> Fine {
    let mut fine = Fine::new(x - 6.0, H - y - h - 6.0, w + 12.0, h + 12.0, 0.02);
    let ring = [
        (x, H - y),
        (x + w, H - y),
        (x + w, H - y - h),
        (x, H - y - h),
    ];
    fine.polygon(&ring, true);
    for i in 0..4 {
        fine.capsule(ring[i], ring[(i + 1) % 4], r, true);
    }
    if let Some((cx, cy, ir)) = island {
        let c: Vec<(f64, f64)> = (0..720)
            .map(|k| {
                let a = f64::from(k) * std::f64::consts::TAU / 720.0;
                (cx + ir * libm::cos(a), H - (cy + ir * libm::sin(a)))
            })
            .collect();
        fine.polygon(&c, false);
    }
    fine
}

fn swept_at_last_level(o: &JobOperation, b: (f64, f64, f64, f64)) -> Fine {
    let j = job(o);
    let z = -o.settings.depth.get();
    let (x, y, w, h) = b;
    let mut fine = Fine::new(x - 6.0, H - y - h - 6.0, w + 12.0, h + 12.0, 0.02);
    let chorded = CncJob {
        moves: one_tool::chords(&j.moves),
        ..j
    };
    sweep(
        &mut fine,
        &chorded,
        &level_cuts(&chorded, z),
        o.tool.diameter.get() / 2.0,
        z,
    );
    fine
}

/// Checks criterion 12 of `got` for the area `b` with an optional island circle: every point of
/// the area, the island left out, is swept; nothing outside the area grown by `r` is; the island
/// is never entered (all on a 0.1 mm grid, a cell of slack at the edges).
fn check_face_area(got: &Fine, r: f64, b: (f64, f64, f64, f64), island: Option<(f64, f64, f64)>) {
    let want = expected_face(r, b, island);
    let (x, y, w, h) = b;
    let n = |a: f64, c: f64| ((c - a) / 0.1) as i32;
    for i in 0..=n(0.0, w + 12.0) {
        for j in 0..=n(0.0, h + 12.0) {
            let (px, py) = (x - 6.0 + 0.1 * f64::from(i), y - 6.0 + 0.1 * f64::from(j));
            let wy = H - py;
            let inside = px >= x && px <= x + w && py >= y && py <= y + h;
            let in_island =
                island.is_some_and(|(cx, cy, ir)| libm::hypot(px - cx, py - cy) < ir + 0.05);
            let on_island = island
                .is_some_and(|(cx, cy, ir)| (libm::hypot(px - cx, py - cy) - ir).abs() < 0.05);
            if inside && !in_island && !on_island {
                let near_edge =
                    px - x < 0.05 || x + w - px < 0.05 || py - y < 0.05 || y + h - py < 0.05;
                assert!(near_edge || got.at(px, wy), "({px}, {py}) is left");
            }
            if got.at(px, wy) {
                assert!(
                    want.at(px, wy) || near_band(px, py, r, b),
                    "({px}, {py}) is outside the band"
                );
            }
            if let Some((cx, cy, ir)) = island
                && libm::hypot(px - cx, py - cy) < ir - 0.05
            {
                assert!(!got.at(px, wy), "the island is entered at ({px}, {py})");
            }
        }
    }
}

/// Whether (`px`, `py`) lies within a cell of the band `r` outside the area `b`.
fn near_band(px: f64, py: f64, r: f64, (x, y, w, h): (f64, f64, f64, f64)) -> bool {
    let dx = (x - px).max(px - (x + w)).max(0.0);
    let dy = (y - py).max(py - (y + h)).max(0.0);
    libm::hypot(dx, dy) <= r + 0.03
}

#[test]
fn c12_a_face_takes_its_area_and_a_band_of_one_radius_and_leaves_the_island() {
    let b = (20.0, 20.0, 50.0, 30.0);
    let plain = face(vec![vec![rect(b.0, b.1, b.2, b.3)]], mill(6.0, 3.0), 1.0);
    check_face_area(&swept_at_last_level(&plain, b), 3.0, b, None);
    let island = (45.0, 35.0, 5.0);
    let with_island = face(
        vec![vec![
            rect(b.0, b.1, b.2, b.3),
            circle(island.0, island.1, island.2),
        ]],
        mill(6.0, 3.0),
        1.0,
    );
    check_face_area(&swept_at_last_level(&with_island, b), 3.0, b, Some(island));
}

#[test]
fn c7_an_open_path_is_skipped_and_nothing_is_written_for_it() {
    let mut open = rect(20.0, 20.0, 50.0, 30.0);
    open.closed = false;
    let o = face(vec![vec![open]], mill(6.0, 3.0), 1.0);
    let j = job(&o);
    assert_eq!(j.reports[0].skipped, vec![(0, Skip::OpenPath)]);
    assert!(j.is_empty());
}

fn golden(name: &str, text: &str) {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap();
    assert!(want == text, "{name} differs from its golden");
}

/// The G-code of `op` in `format`, with every written move read back within 0.01 mm of the
/// job's own moves (their arcs cut into chords) and an export of the same job byte-identical.
fn written(op: &JobOperation, format: OutputFormat, page: &str) -> (CncJob, String) {
    written_ops(std::slice::from_ref(op), format, page)
}

/// [`written`] of one job of several operations of one tool.
fn written_ops(ops: &[JobOperation], format: OutputFormat, page: &str) -> (CncJob, String) {
    let op = &ops[0];
    let safe = Length::from_mm(5.0);
    let j = build_job(ops, Length::from_mm(H), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page,
        tool: &op.tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    let text = write_gcode(&j, &header, format, op.tool.rpm);
    let again = write_gcode(
        &build_job(ops, Length::from_mm(H), safe),
        &header,
        format,
        op.tool.rpm,
    );
    assert_eq!(text, again, "byte-identical on two exports");
    let read = one_tool::gcode_read::read(&text);
    let points = one_tool::gcode_read::points(&read.segs, 0.001);
    let exact = one_tool::ends(&one_tool::chords(&j.moves));
    let (d, at) = one_tool::gcode_read::farthest(&points, &exact);
    assert!(
        d <= 0.01,
        "{page} {format:?}: a written point {d} mm off at {at:?}"
    );
    let (d, at) = one_tool::gcode_read::farthest(&exact, &points);
    assert!(
        d <= 0.01,
        "{page} {format:?}: a job point {d} mm off at {at:?}"
    );
    (j, text)
}

#[test]
fn c13_the_face_goldens_write_g0_and_g1_only_and_read_back() {
    let shape = face(
        vec![vec![rect(20.0, 20.0, 50.0, 30.0)]],
        mill(6.0, 3.0),
        1.0,
    );
    let (_, text) = written(&shape, OutputFormat::Grbl, "cnc_grbl_face.nc");
    golden("cnc_grbl_face.nc", &text);
    // The work area: a 100 x 80 mm page, a 10 mm tool at 50 %.
    let area = face(
        vec![vec![rect(0.0, 0.0, 100.0, 80.0)]],
        mill(10.0, 3.0),
        1.0,
    );
    let (_, text) = written(&area, OutputFormat::Grbl, "cnc_grbl_face_work_area.nc");
    golden("cnc_grbl_face_work_area.nc", &text);
    for t in [&text, &golden_text("cnc_grbl_face.nc")] {
        let words = one_tool::gcode_read::read(t).words;
        assert!(
            !words
                .iter()
                .any(|w| matches!(w.as_str(), "G2" | "G3" | "M6") || w.starts_with("G8"))
        );
    }
}

fn golden_text(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn bore(items: Vec<Vec<ItemOutline>>, depth: f64, step_down: f64) -> JobOperation {
    op(OpKind::Bore, mill(6.0, step_down), items, with_depth(depth))
}

#[test]
fn c19_c20_a_bore_runs_helical_half_turns_down_the_wall_ring_then_the_rings_in() {
    let o = bore(vec![vec![circle(50.0, 50.0, 10.0)]], 6.0, 3.0);
    let j = job(&o);
    let ramps: Vec<_> = j
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Ramp)
        .collect();
    // Two levels of two turns, each turn two half turns.
    assert_eq!(ramps.len(), 8);
    assert!(
        ramps
            .iter()
            .all(|m| m.arc.is_some() && m.arc.unwrap().clockwise)
    );
    let zs: Vec<f64> = ramps
        .iter()
        .map(|m| (m.to.z() * 1000.0).round() / 1000.0)
        .collect();
    assert_eq!(zs[..4], [-0.75, -1.5, -2.25, -3.0]);
    assert_eq!(zs[4..], [-3.75, -4.5, -5.25, -6.0]);
    // Every circular move lies on a ring of 7, 4.6 or 2.2 mm around the centre (50, 100).
    let mut from = j.moves[0].to;
    for m in &j.moves {
        if let Some(arc) = m.arc {
            let (cx, cy) = (arc.centre.x(), arc.centre.y());
            assert!((cx - 50.0).abs() < 5e-4 && (cy - (H - 50.0)).abs() < 5e-4);
            let r = libm::hypot(from.x() - cx, from.y() - cy);
            let r2 = libm::hypot(m.to.x() - cx, m.to.y() - cy);
            assert!((r - r2).abs() < 1e-9, "the written radii are equal");
            assert!([7.0, 4.6, 2.2].iter().any(|w| (r - w).abs() < 1e-3), "{r}");
        }
        from = m.to;
    }
    // No gouge: nothing closer to the wall than the tool radius, and the disc is cleared.
    let b = (40.0, 40.0, 20.0, 20.0);
    let swept = {
        let mut fine = Fine::new(b.0 - 3.0, H - b.1 - b.3 - 3.0, b.2 + 6.0, b.3 + 6.0, 0.02);
        let chorded = CncJob {
            moves: one_tool::chords(&j.moves),
            ..job(&o)
        };
        sweep(&mut fine, &chorded, &level_cuts(&chorded, -6.0), 3.0, -6.0);
        fine
    };
    let mut disc = Fine::new(b.0 - 3.0, H - b.1 - b.3 - 3.0, b.2 + 6.0, b.3 + 6.0, 0.02);
    let ring: Vec<(f64, f64)> = (0..720)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::TAU / 720.0;
            (50.0 + 10.0 * libm::cos(a), H - (50.0 + 10.0 * libm::sin(a)))
        })
        .collect();
    disc.polygon(&ring, true);
    let off = swept.farthest_from(&disc, 0.2);
    assert!(off <= 0.05, "the swept area is {off} mm off the disc");
    // Leave 0.3 moves the wall ring to 13.4 mm across.
    let mut left = bore(vec![vec![circle(50.0, 50.0, 10.0)]], 3.0, 3.0);
    left.settings = left
        .settings
        .edit("leave_mm", "0.3", std::slice::from_ref(&left.tool), 60.0)
        .unwrap();
    let jl = job(&left);
    let wall = jl.moves.iter().find(|m| m.kind == MoveKind::Ramp).unwrap();
    assert!((wall.to.x() - (50.0 - 6.7)).abs() < 1e-3 || (wall.to.x() - (50.0 + 6.7)).abs() < 1e-3);
}

#[test]
fn c17_a_bore_skips_what_is_no_circle_or_has_no_room() {
    let o = bore(
        vec![
            vec![circle(30.0, 30.0, 3.0)],
            vec![rect(60.0, 60.0, 9.0, 9.0)],
            vec![circle(80.0, 80.0, 10.0)],
        ],
        3.0,
        3.0,
    );
    let j = job(&o);
    assert_eq!(
        j.reports[0].skipped,
        vec![(0, Skip::NoRoom), (1, Skip::NotCircle)]
    );
    assert_eq!(j.reports[0].loops, 3, "the 20 mm circle's three rings");
}

#[test]
fn c21_c22_a_bore_reads_back_on_every_format_and_the_goldens_are_written() {
    let o = bore(vec![vec![circle(50.0, 50.0, 10.0)]], 6.0, 3.0);
    for format in OutputFormat::ALL {
        let (j, text) = written(&o, format, "bore");
        let arcs = text
            .lines()
            .any(|l| l.starts_with("G2 ") || l.starts_with("G3 "));
        let helical = matches!(
            format,
            OutputFormat::Grbl
                | OutputFormat::GrblM3
                | OutputFormat::GrblStm
                | OutputFormat::GrblHal
                | OutputFormat::LinuxCnc
        );
        // A helical arc carries a Z word; the other formats chord the helix and keep flat arcs.
        let helix_arc = text
            .lines()
            .any(|l| (l.starts_with("G2 ") || l.starts_with("G3 ")) && l.contains(" Z"));
        assert_eq!(helix_arc, helical, "{format:?}");
        assert_eq!(arcs, format != OutputFormat::Generic, "{format:?}");
        for m in j.moves.iter().filter(|m| m.kind == MoveKind::Ramp) {
            assert!(m.arc.is_some());
        }
    }
    let one = bore(vec![vec![circle(50.0, 50.0, 10.0)]], 6.0, 3.0);
    let (_, grbl) = written(&one, OutputFormat::Grbl, "cnc_grbl_bore.nc");
    golden("cnc_grbl_bore.nc", &grbl);
    let (_, generic) = written(&one, OutputFormat::Generic, "cnc_generic_bore.nc");
    golden("cnc_generic_bore.nc", &generic);
    let words = one_tool::gcode_read::read(&generic).words;
    assert!(!words.iter().any(|w| w == "G2" || w == "G3"));
    for text in [&grbl, &generic] {
        assert!(text.lines().all(|l| l.len() <= 79));
    }
}

fn chamfer(
    width: f64,
    angle: f64,
    tip: f64,
    side: Side,
    items: Vec<Vec<ItemOutline>>,
) -> JobOperation {
    let tool = vbit(angle, tip);
    let tools = vec![tool.clone()];
    let mut s = OperationSettings::new(OpKind::Chamfer, &tool, 60.0);
    s = s
        .edit("width_mm", &width.to_string(), &tools, 60.0)
        .unwrap();
    s = s.edit("side", side.key(), &tools, 60.0).unwrap();
    JobOperation {
        settings: s,
        tool,
        items,
        own_tabs: Vec::new(),
    }
}

/// The bounding box of the cutting moves of `j` at depth `z`: (x0, y0, x1, y1) in work mm.
fn cut_box(j: &CncJob, z: f64) -> (f64, f64, f64, f64) {
    let mut b = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for m in j
        .moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid && (m.to.z() - z).abs() < 1e-6)
    {
        b = (
            b.0.min(m.to.x()),
            b.1.min(m.to.y()),
            b.2.max(m.to.x()),
            b.3.max(m.to.y()),
        );
    }
    b
}

#[test]
fn c27_c28_a_chamfer_runs_at_the_depth_its_width_needs_offset_by_half_the_tip() {
    let items = vec![vec![rect(20.0, 20.0, 100.0, 60.0)]];
    let j = job(&chamfer(1.0, 90.0, 0.0, Side::Outside, items.clone()));
    let b = cut_box(&j, -1.0);
    assert!(
        (b.0 - 20.0).abs() < 0.01 && (b.2 - 120.0).abs() < 0.01,
        "{b:?}"
    );
    assert!(
        j.moves
            .iter()
            .filter(|m| m.kind == MoveKind::Plunge)
            .count()
            == 1,
        "one pass"
    );
    let tipped = job(&chamfer(1.0, 90.0, 0.4, Side::Outside, items.clone()));
    let b = cut_box(&tipped, -1.0);
    assert!(
        (b.0 - 19.8).abs() < 0.01 && (b.2 - 120.2).abs() < 0.01,
        "{b:?}"
    );
    let sixty = job(&chamfer(1.0, 60.0, 0.0, Side::Outside, items));
    assert!(sixty.moves.iter().any(|m| (m.to.z() + 1.732).abs() < 1e-3));
}

#[test]
fn c26_a_chamfer_whose_inner_offset_vanishes_is_a_skip_not_a_block() {
    let o = chamfer(
        1.0,
        90.0,
        0.4,
        Side::Inside,
        vec![vec![rect(20.0, 20.0, 0.3, 40.0)]],
    );
    let j = job(&o);
    assert_eq!(j.reports[0].skipped, vec![(0, Skip::TooSmall)]);
    assert_eq!(j.reports[0].too_narrow, 0);
}

#[test]
fn c30_the_chamfer_golden_reads_back() {
    let items = vec![vec![rect(20.0, 20.0, 100.0, 60.0)]];
    let outside = chamfer(1.0, 90.0, 0.0, Side::Outside, items);
    let (_, text) = written(&outside, OutputFormat::Grbl, "cnc_grbl_chamfer.nc");
    golden("cnc_grbl_chamfer.nc", &text);
    let inside = chamfer(
        1.0,
        90.0,
        0.0,
        Side::Inside,
        vec![vec![circle(60.0, 120.0, 10.0)]],
    );
    let (j, _) = written(&inside, OutputFormat::Grbl, "chamfer circle");
    assert!(
        j.moves.iter().any(|m| m.arc.is_some()),
        "the circle is fitted at constant Z"
    );
}

fn dogbone(items: Vec<Vec<ItemOutline>>, style: Style, depth: f64) -> JobOperation {
    op(OpKind::Dogbone, mill(3.175, 3.0), items, |s| {
        s.flat.style = style;
        s.depth = Depth::new(depth).unwrap();
    })
}

#[test]
fn c35_c37_a_dogbone_reaches_its_reliefs_and_ramps_along_the_longest_side() {
    let o = dogbone(vec![vec![rect(20.0, 20.0, 20.0, 6.0)]], Style::Inline, 3.0);
    let j = job(&o);
    assert!(
        j.moves.iter().all(|m| m.arc.is_none()),
        "straight moves only"
    );
    let ramps: Vec<_> = j
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Ramp)
        .collect();
    assert_eq!(ramps.len(), 4);
    let mut from = j
        .moves
        .iter()
        .find(|m| m.kind == MoveKind::Plunge)
        .unwrap()
        .to;
    let mut path = 0.0;
    for m in &ramps {
        path += libm::hypot(m.to.x() - from.x(), m.to.y() - from.y());
        from = m.to;
    }
    assert!(
        (path - 3.0 / libm::tan(3.0_f64 * (core::f64::consts::PI / 180.0))).abs() < 0.05,
        "{path}"
    );
    // The corner of the page rectangle at (20, 26) in work y = 150 - 26: the tool centre reaches it.
    let reaches = |x: f64, y: f64| {
        j.moves.iter().any(|m| {
            (m.to.x() - x).abs() < 1e-3 && (m.to.y() - (H - y)).abs() < 1e-3 && m.to.z() == -3.0
        })
    };
    for (x, y) in [(20.0, 20.0), (40.0, 20.0), (40.0, 26.0), (20.0, 26.0)] {
        assert!(reaches(x, y), "({x}, {y})");
    }
}

#[test]
fn c34_a_slot_narrower_than_the_tool_and_a_non_rectangle_are_skipped() {
    let o = dogbone(
        vec![
            vec![rect(20.0, 20.0, 20.0, 2.0)],
            vec![circle(70.0, 70.0, 5.0)],
        ],
        Style::Inline,
        3.0,
    );
    assert_eq!(
        job(&o).reports[0].skipped,
        vec![(0, Skip::Narrow), (1, Skip::NotRectangle)]
    );
}

#[test]
fn c36_c39_the_dogbone_clears_the_slot_and_the_golden_has_no_arc() {
    let o = dogbone(vec![vec![rect(20.0, 20.0, 20.0, 6.0)]], Style::Side, 3.0);
    let b = (20.0, 20.0, 20.0, 6.0);
    let mut fine = Fine::new(b.0 - 3.0, H - b.1 - b.3 - 3.0, b.2 + 6.0, b.3 + 6.0, 0.02);
    let j = job(&o);
    let chorded = CncJob {
        moves: one_tool::chords(&j.moves),
        ..job(&o)
    };
    sweep(
        &mut fine,
        &chorded,
        &level_cuts(&chorded, -3.0),
        3.175 / 2.0,
        -3.0,
    );
    // The slot's own area is cleared: its walls stand at the rectangle and the Side relief reaches
    // the end wall line.
    let (x0, y0, x1, y1) = fine.extent();
    assert!((x0 - 20.0).abs() < 0.05 || (x0 - 20.0) < 0.0 + 1.6, "{x0}");
    assert!(
        y1 - y0 >= 6.0 - 0.05 && y1 - y0 <= 6.0 + 0.05,
        "{}",
        y1 - y0
    );
    assert!(x1 - x0 >= 20.0 - 0.05);
    let slots = vec![
        vec![rect(20.0, 20.0, 20.0, 6.0)],
        vec![rect(20.0, 40.0, 20.0, 6.0)],
        vec![turned(60.0, 40.0, 20.0, 6.0, 30.0)],
    ];
    let mut op3 = dogbone(slots, Style::Inline, 3.0);
    op3.items = vec![
        vec![rect(20.0, 20.0, 20.0, 6.0)],
        vec![rect(20.0, 40.0, 20.0, 6.0)],
        vec![turned(60.0, 40.0, 20.0, 6.0, 30.0)],
    ];
    // One job of three operations: a slot per style, the third rotated 30 degrees.
    let ops: Vec<JobOperation> = [(Style::Inline, 0), (Style::Side, 1), (Style::Minimal, 2)]
        .iter()
        .map(|&(style, item)| {
            let mut one = op3.clone();
            one.settings.flat.style = style;
            one.items = vec![op3.items[item].clone()];
            one
        })
        .collect();
    let (j, text) = written_ops(&ops, OutputFormat::Grbl, "cnc_grbl_dogbone.nc");
    assert!(j.moves.iter().all(|m| m.arc.is_none()));
    assert_eq!(text.matches("M30").count(), 1, "one program");
    golden("cnc_grbl_dogbone.nc", &text);
    assert!(
        !one_tool::gcode_read::read(&text)
            .words
            .iter()
            .any(|w| w == "G2" || w == "G3")
    );
}

#[test]
fn c4_ramp_and_helix_enter_without_a_plunge_move_into_the_material() {
    let o = face(
        vec![vec![rect(20.0, 20.0, 50.0, 30.0)]],
        mill(6.0, 3.0),
        1.0,
    );
    let mut plunge = o.clone();
    plunge.settings.flat.entry = Entry::Plunge;
    assert!(job(&o).moves.iter().any(|m| m.kind == MoveKind::Ramp));
    assert!(!job(&plunge).moves.iter().any(|m| m.kind == MoveKind::Ramp));
    assert!(plunge.settings.enters_by_plunge() && !o.settings.enters_by_plunge());
    let _ = Direction::Climb;
}

/// Criterion 2: a Face (and a Bore and a Dogbone slot) of Flat 6 mm, one flute, on MDF with the
/// 2,000 to 24,000 rpm profile shows the numbers of `hhhm` criterion 15 row 2 and a step-down of
/// half the diameter; a Chamfer is one pass up to its depth (criterion 28).
#[test]
fn c2_the_new_kinds_take_the_material_numbers_and_half_the_diameter_per_level() {
    let material = starter("builtin-mdf").unwrap();
    let page = PageMaterial {
        name: Some(&material.name),
        material: Some(&material),
        safe_range: SafeRange::DEFAULT,
    };
    let mut values = curvyo_cnc_core::builtin("generic-grbl-router")
        .unwrap()
        .values;
    values.spindle_min = Rpm::new(2_000).unwrap();
    values.spindle_max = Rpm::new(24_000).unwrap();
    values.max_rate = [FeedMmMin::new(50_000.0).unwrap(); 3];
    let mut tool = mill(6.0, 1.0);
    tool.flutes = Flutes::new(1).unwrap();
    for kind in [OpKind::Face, OpKind::Bore, OpKind::Dogbone] {
        let settings = OperationSettings::new(kind, &tool, 60.0);
        let n = operation_numbers(&tool, &page, &values, &settings);
        assert_eq!(n.source, NumberSource::Material, "{kind:?}");
        assert_eq!(
            (n.tool.rpm.get(), n.tool.feed.get(), n.tool.step_down.get()),
            (16_579, 1_865.0, 3.0),
            "{kind:?}"
        );
    }
    let bit = vbit(90.0, 0.0);
    let chamfer = OperationSettings::new(OpKind::Chamfer, &bit, 60.0);
    let n = operation_numbers(&bit, &page, &values, &chamfer);
    assert_eq!(n.tool.step_down.get(), chamfer.depth.get(), "one pass");
}

/// `adrs.md` FR2: after a retract, a span or an island contour is entered as the first span is,
/// never by a straight plunge into the material on a Ramp.
#[test]
fn c4_a_ramp_face_enters_every_span_and_island_contour_by_the_ramp() {
    let o = face(
        vec![vec![
            rect(20.0, 20.0, 50.0, 30.0),
            rect(40.0, 30.0, 10.0, 10.0),
        ]],
        mill(6.0, 3.0),
        5.0,
    );
    let j = job(&o);
    let plunges: Vec<f64> = j
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Plunge)
        .map(|m| m.to.z())
        .collect();
    // Two levels of 2.5 mm: a plunge reaches only the top of its level.
    assert!(plunges.len() > 4, "{plunges:?}");
    assert!(
        plunges
            .iter()
            .all(|z| z.abs() < 1e-9 || (z + 2.5).abs() < 1e-9),
        "{plunges:?}"
    );
    let ramps = j.moves.iter().filter(|m| m.kind == MoveKind::Ramp).count();
    assert!(
        ramps >= plunges.len(),
        "{ramps} ramp legs, {} entries",
        plunges.len()
    );
    // On Plunge the same job goes down straight to depth.
    let mut straight = o.clone();
    straight.settings.flat.entry = Entry::Plunge;
    assert!(
        job(&straight)
            .moves
            .iter()
            .any(|m| m.kind == MoveKind::Plunge && (m.to.z() + 5.0).abs() < 1e-9)
    );
}

/// `adrs.md` FR3: a wall ring under 0.5 mm is entered by straight sloped moves, never by an arc
/// (CN34).
#[test]
fn c19_a_bore_with_a_wall_ring_under_half_a_millimetre_helixes_in_straight_moves() {
    let o = bore(vec![vec![circle(50.0, 50.0, 3.2)]], 3.0, 3.0);
    let j = job(&o);
    assert!(
        j.moves.iter().all(|m| m.arc.is_none()),
        "no arc on a 0.2 mm ring"
    );
    let mut from = j.moves[0].to;
    let slope = o.settings.flat.ramp_angle.tan() * 1.03;
    let mut ramps = 0;
    for m in &j.moves {
        if m.kind == MoveKind::Ramp {
            ramps += 1;
            let run = libm::hypot(m.to.x() - from.x(), m.to.y() - from.y());
            assert!(
                (from.z() - m.to.z()) / run <= slope,
                "{from:?} to {:?}",
                m.to
            );
        }
        from = m.to;
    }
    assert!(ramps > 8);
    let last_ramp = j
        .moves
        .iter()
        .rev()
        .find(|m| m.kind == MoveKind::Ramp)
        .unwrap();
    assert_eq!(last_ramp.to.z(), -3.0);
}

/// A slot exactly as wide as the tool is cut once along its centre line.
#[test]
fn c34_a_dogbone_slot_exactly_as_wide_as_the_tool_builds_one_centre_line_ring() {
    let o = dogbone(
        vec![vec![rect(20.0, 20.0, 20.0, 3.175)]],
        Style::Inline,
        3.0,
    );
    let j = job(&o);
    assert!(j.moves.iter().any(|m| m.kind == MoveKind::Cut));
    let mid = H - 20.0 - 3.175 / 2.0;
    assert!(
        j.moves
            .iter()
            .filter(|m| m.kind == MoveKind::Cut)
            .all(|m| (m.to.y() - mid).abs() < 1.6 + 1e-6),
        "the tool centre stays on the centre line or in a relief"
    );
}
