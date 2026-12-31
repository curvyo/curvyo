//! The DST golden files of `specs/0160-embroidery` criteria 12, 14 to 18 (`tests/fixtures/
//! embroidery_*.dst`): fixed designs on the EU7 page (work-area centre at 95, 145 mm), written, read
//! back by the crate's own reader and compared. `CURVYO_UPDATE_GOLDEN=1` rewrites the files
//! natively; review the diff. The goldens are embedded with `include_bytes!`, so the same
//! comparison runs in Node on `wasm32-unknown-unknown` (`adrs.md` EM9):
//!
//! ```text
//! cargo test --target wasm32-unknown-unknown -p curvyo-embroidery-core --test dst_goldens
//! ```

#![allow(
    clippy::unwrap_used,
    clippy::missing_panics_doc,
    clippy::items_after_statements,
    clippy::type_complexity,
    missing_docs
)]

use curvyo_document_core::own_entries::{Direction, Entry};
use curvyo_document_core::own_tabs::PathFraction;
use curvyo_document_core::{Point, Vec2};
use curvyo_embroidery_core::{
    DST_MAX_STITCH, EmbroiderySettings, Extents, FillPatternInput, ItemOutline, KNIT, Mm, OpKind,
    Order, PatternMode, PlanItem, PlanOperation, SettStripe, StitchKind, StitchPlan,
    StitchesPerMin, TRIM_ABOVE, TenthMm, ThreadColour, TrimAfter, apply_fabric, assign_guides,
    build_plan, edit_setting, extents, read_dst, summarise, write_dst,
};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

#[path = "text_items/mod.rs"]
mod text_items;

const CENTRE: Point = Point { x: 95.0, y: 145.0 };

fn line(points: &[(f64, f64)], closed: bool) -> ItemOutline {
    ItemOutline {
        anchors: points
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed,
    }
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    line(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)], true)
}

fn op(kind: OpKind, thread: &str, items: Vec<(Vec<ItemOutline>, f64)>) -> PlanOperation {
    PlanOperation {
        kind,
        settings: EmbroiderySettings::default(),
        thread: ThreadColour::parse(thread).unwrap(),
        items: items
            .into_iter()
            .enumerate()
            .map(|(i, (outlines, stroke))| PlanItem {
                outlines,
                stroke_width: Mm::new(stroke).unwrap(),
                width_points: Vec::new(),
                stacking: u32::try_from(i).unwrap(),
                guide: None,
                centre: None,
                sewing: curvyo_embroidery_core::ItemSewing::default(),
                lettering: None,
            })
            .collect(),
        sewing: curvyo_embroidery_core::SewingOrder::default(),
        pattern: curvyo_embroidery_core::PatternInput::default(),
    }
}

const RED: &str = "#C8102E";
const BLUE: &str = "#1F4E9C";

fn running() -> Vec<PlanOperation> {
    vec![op(
        OpKind::Running,
        RED,
        vec![(vec![rect(75.0, 130.0, 40.0, 30.0)], 0.3)],
    )]
}

fn tatami() -> Vec<PlanOperation> {
    vec![op(
        OpKind::Tatami,
        RED,
        vec![(vec![rect(80.0, 135.0, 30.0, 20.0)], 0.3)],
    )]
}

fn satin() -> Vec<PlanOperation> {
    let column = line(&[(75.0, 145.0), (115.0, 145.0)], false);
    vec![op(OpKind::Satin, BLUE, vec![(vec![column], 3.0)])]
}

/// The design of criterion 19: a running outline with the 10 mm centre cross of `adrs.md` EM10,
/// a tatami fill inside it, both red, and a blue satin line.
fn mvp_two_colours() -> Vec<PlanOperation> {
    let cross_h = line(&[(90.0, 145.0), (100.0, 145.0)], false);
    let cross_v = line(&[(95.0, 140.0), (95.0, 150.0)], false);
    vec![
        op(
            OpKind::Running,
            RED,
            vec![
                (vec![rect(65.0, 115.0, 60.0, 60.0)], 0.3),
                (vec![cross_h], 0.3),
                (vec![cross_v], 0.3),
            ],
        ),
        op(
            OpKind::Tatami,
            RED,
            vec![(vec![rect(75.0, 120.0, 40.0, 15.0)], 0.3)],
        ),
        op(
            OpKind::Satin,
            BLUE,
            vec![(vec![line(&[(75.0, 165.0), (115.0, 165.0)], false)], 3.0)],
        ),
    ]
}

/// Slice 3 (criterion 42): a Bean line, a Manual zigzag path and a Zigzag line, at the defaults.
fn bean() -> Vec<PlanOperation> {
    let l = line(&[(75.0, 145.0), (115.0, 145.0)], false);
    vec![op(OpKind::Bean, RED, vec![(vec![l], 0.3)])]
}

fn manual() -> Vec<PlanOperation> {
    let path = line(
        &[(75.0, 150.0), (80.0, 140.0), (85.0, 150.0), (115.0, 150.0)],
        false,
    );
    vec![op(OpKind::Manual, BLUE, vec![(vec![path], 0.3)])]
}

fn zigzag() -> Vec<PlanOperation> {
    let l = line(&[(75.0, 145.0), (95.0, 135.0), (115.0, 145.0)], false);
    vec![op(OpKind::Zigzag, BLUE, vec![(vec![l], 0.3)])]
}

/// Slice 4 (criterion 52): an E-stitch line and a Ripple square, at the defaults.
fn e_stitch() -> Vec<PlanOperation> {
    let l = line(&[(75.0, 145.0), (115.0, 145.0)], false);
    vec![op(OpKind::EStitch, RED, vec![(vec![l], 0.3)])]
}

fn ripple() -> Vec<PlanOperation> {
    vec![op(
        OpKind::Ripple,
        BLUE,
        vec![(vec![rect(80.0, 130.0, 30.0, 30.0)], 0.3)],
    )]
}

/// Slice 5 (criterion 65): Satin columns.
fn rails_with_rungs() -> Vec<ItemOutline> {
    let mut outlines = vec![
        line(&[(75.0, 143.5), (115.0, 143.5)], false),
        line(&[(75.0, 146.5), (115.0, 146.5)], false),
    ];
    for x in [85.0, 95.0, 105.0] {
        outlines.push(line(&[(x, 142.5), (x, 147.5)], false));
    }
    outlines
}

fn satin_column_rails() -> Vec<PlanOperation> {
    vec![op(
        OpKind::SatinColumn,
        BLUE,
        vec![(rails_with_rungs(), 0.3)],
    )]
}

fn satin_column_width() -> Vec<PlanOperation> {
    let mut ops = vec![op(
        OpKind::SatinColumn,
        BLUE,
        vec![(vec![line(&[(75.0, 145.0), (115.0, 145.0)], false)], 5.0)],
    )];
    ops[0].items[0].width_points = vec![
        curvyo_geometry_core::WidthPoint::new(1, 0.0, 0.2, false).unwrap(),
        curvyo_geometry_core::WidthPoint::new(2, 1.0, 1.0, false).unwrap(),
    ];
    ops
}

/// A circle of diameter `d` about the work-area centre, four cubic quarters.
fn circle(d: f64) -> ItemOutline {
    let r = d / 2.0;
    let k = r * 0.552_284_749_830_793_6;
    let at = |x: f64, y: f64, hx: f64, hy: f64| {
        (
            Point::new(CENTRE.x + x, CENTRE.y + y),
            Vec2::new(-hx, -hy),
            Vec2::new(hx, hy),
        )
    };
    ItemOutline {
        anchors: vec![
            at(r, 0.0, 0.0, k),
            at(0.0, r, -k, 0.0),
            at(-r, 0.0, 0.0, -k),
            at(0.0, -r, k, 0.0),
        ],
        closed: true,
    }
}

fn satin_column_ring() -> Vec<PlanOperation> {
    vec![op(
        OpKind::SatinColumn,
        RED,
        vec![(vec![circle(12.0), circle(2.0)], 0.3)],
    )]
}

fn satin_column_underlays() -> Vec<PlanOperation> {
    let mut ops = vec![op(
        OpKind::SatinColumn,
        BLUE,
        vec![(rails_with_rungs()[..2].to_vec(), 0.3)],
    )];
    for (key, text) in [
        ("centre_walk", "true"),
        ("contour", "true"),
        ("zigzag_underlay", "true"),
        ("pull_comp_mm", "0.2"),
    ] {
        ops[0].settings = edit_setting(OpKind::SatinColumn, ops[0].settings, key, text).unwrap();
    }
    ops
}

/// `ops[0]` with each `key` typed as `text`.
fn edited(mut ops: Vec<PlanOperation>, edits: &[(&str, &str)]) -> Vec<PlanOperation> {
    for (key, text) in edits {
        ops[0].settings = edit_setting(ops[0].kind, ops[0].settings, key, text).unwrap();
    }
    ops
}

fn contour_inner() -> Vec<PlanOperation> {
    let ops = vec![op(
        OpKind::Contour,
        RED,
        vec![(vec![rect(75.0, 125.0, 40.0, 40.0)], 0.3)],
    )];
    edited(ops, &[("row_spacing_mm", "1")])
}

fn contour_spiral() -> Vec<PlanOperation> {
    let ops = vec![op(OpKind::Contour, BLUE, vec![(vec![circle(40.0)], 0.3)])];
    edited(
        ops,
        &[("row_spacing_mm", "1"), ("strategy", "single_spiral")],
    )
}

fn contour_hole() -> Vec<PlanOperation> {
    let ops = vec![op(
        OpKind::Contour,
        RED,
        vec![(vec![rect(70.0, 120.0, 50.0, 50.0), circle(20.0)], 0.3)],
    )];
    edited(ops, &[("row_spacing_mm", "1")])
}

fn tatami_underlay() -> Vec<PlanOperation> {
    let ops = vec![op(
        OpKind::Tatami,
        BLUE,
        vec![(vec![rect(70.0, 130.0, 50.0, 30.0)], 0.3)],
    )];
    edited(ops, &[("underlay", "true")])
}

fn tatami_end_rows() -> Vec<PlanOperation> {
    let ops = vec![op(
        OpKind::Tatami,
        RED,
        vec![(vec![rect(70.0, 130.0, 50.0, 30.0)], 0.3)],
    )];
    edited(
        ops,
        &[
            ("end_row_spacing_mm", "true"),
            ("end_row_spacing_mm", "0.5"),
        ],
    )
}

/// Criterion 82's design: a 50 x 30 mm rectangle and a 60 mm arc of radius 40 through it as its
/// guide, with the guide assigned.
fn guided(strategy: &str) -> Vec<PlanOperation> {
    let (r, sweep) = (40.0, 60.0 / 40.0);
    let arc: Vec<(f64, f64)> = (0..=60)
        .map(|k| {
            let a = -std::f64::consts::FRAC_PI_2 - sweep / 2.0 + sweep * f64::from(k) / 60.0;
            (95.0 + r * libm::cos(a), 185.0 + r * libm::sin(a))
        })
        .collect();
    let mut ops = vec![op(
        OpKind::Guided,
        BLUE,
        vec![
            (vec![rect(70.0, 130.0, 50.0, 30.0)], 0.3),
            (vec![line(&arc, false)], 0.3),
        ],
    )];
    let _ = assign_guides(&mut ops[0].items, &[vec![], vec![]]);
    edited(ops, &[("strategy", strategy)])
}

fn guided_copy() -> Vec<PlanOperation> {
    guided("copy")
}

fn guided_offset() -> Vec<PlanOperation> {
    guided("parallel_offset")
}

fn meander() -> Vec<PlanOperation> {
    vec![op(
        OpKind::Meander,
        RED,
        vec![(vec![rect(65.0, 125.0, 60.0, 40.0)], 0.3)],
    )]
}

fn circular() -> Vec<PlanOperation> {
    let ops = vec![op(OpKind::Circular, BLUE, vec![(vec![circle(40.0)], 0.3)])];
    edited(ops, &[("row_spacing_mm", "1")])
}

fn gradient_blend() -> Vec<PlanOperation> {
    let area = || vec![(vec![rect(70.0, 130.0, 50.0, 30.0)], 0.3)];
    let mut ops = vec![
        op(OpKind::Gradient, RED, area()),
        op(OpKind::Gradient, BLUE, area()),
    ];
    for (key, text) in [("from_pct", "0"), ("to_pct", "100")] {
        ops[1].settings = edit_setting(OpKind::Gradient, ops[1].settings, key, text).unwrap();
    }
    ops
}

/// Slice 8 (criterion 102): the design of criterion 19 plus one Satin column (rails 3 mm apart
/// with three rungs), every operation on Knit (T-shirt).
fn fabric_knit() -> Vec<PlanOperation> {
    let mut ops = mvp_two_colours();
    let mut column = rails_with_rungs();
    for outline in &mut column {
        for anchor in &mut outline.anchors {
            anchor.0.y += 5.0;
        }
    }
    ops.push(op(OpKind::SatinColumn, BLUE, vec![(column, 0.3)]));
    for o in &mut ops {
        o.settings = apply_fabric(o.kind, o.settings, &[], Some(&KNIT.values));
    }
    ops
}

/// Slice 9 (criterion 114): an open line Reversed and a closed line with a set start point.
fn direction() -> Vec<PlanOperation> {
    let open = line(&[(75.0, 140.0), (115.0, 140.0)], false);
    let mut ops = vec![op(
        OpKind::Running,
        RED,
        vec![
            (vec![open], 0.3),
            (vec![rect(75.0, 150.0, 40.0, 10.0)], 0.3),
        ],
    )];
    ops[0].items[0].sewing.entries = vec![Entry::new(None, Some(Direction::Reversed))];
    ops[0].items[1].sewing.entries = vec![Entry::new(PathFraction::new(375_000_000), None)];
    ops
}

/// Slice 9 (criterion 108): a 50 x 30 mm Tatami from its bottom-left to its top-right corner.
fn fill_start_end() -> Vec<PlanOperation> {
    let mut ops = vec![op(
        OpKind::Tatami,
        RED,
        vec![(vec![rect(70.0, 130.0, 50.0, 30.0)], 0.3)],
    )];
    ops[0].items[0].sewing.fill_start = Some(Point::new(70.0, 160.0));
    ops[0].items[0].sewing.fill_end = Some(Point::new(120.0, 130.0));
    ops
}

/// Slice 9 (criterion 110): a 50 mm square with a 20 mm round hole, Tatami with Travel on.
fn travel_hole() -> Vec<PlanOperation> {
    let mut ops = vec![op(
        OpKind::Tatami,
        RED,
        vec![(vec![rect(70.0, 120.0, 50.0, 50.0), circle(20.0)], 0.3)],
    )];
    ops[0].sewing.travel = true;
    ops
}

/// A closed 24-gon of radius `r` round `(x, y)`.
fn ring24(x: f64, y: f64, r: f64) -> ItemOutline {
    let points: Vec<(f64, f64)> = (0..24)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::TAU / 24.0;
            (x + r * libm::cos(a), y + r * libm::sin(a))
        })
        .collect();
    line(&points, true)
}

/// Slice 9 (criterion 109): three circles in a row, Right to left.
fn right_to_left() -> Vec<PlanOperation> {
    let items = [80.0, 95.0, 110.0]
        .map(|x| (vec![ring24(x, 145.0, 5.0)], 0.3))
        .to_vec();
    let mut ops = vec![op(OpKind::Running, RED, items)];
    ops[0].sewing.order = Order::RightToLeft;
    ops
}

/// Slice 9 (criterion 111), sewn with Trim over 10 mm: two circles with an 8 mm travel, Trim after
/// Always, then two Trim after Never with Ties off, all red.
fn trims() -> Vec<PlanOperation> {
    let pair = |y: f64| {
        vec![
            (vec![ring24(85.0, y, 3.0)], 0.3),
            (vec![ring24(93.0, y, 3.0)], 0.3),
        ]
    };
    let mut ops = vec![
        op(OpKind::Running, RED, pair(135.0)),
        op(OpKind::Running, RED, pair(155.0)),
    ];
    ops[0].sewing.trim_after = TrimAfter::Always;
    ops[1].sewing.trim_after = TrimAfter::Never;
    ops[1].sewing.ties = false;
    ops
}

/// The Trim over a golden is sewn with: 10 mm for the trims design (criterion 114), else the
/// default.
fn trim_over(name: &str) -> TenthMm {
    if name == "embroidery_trims.dst" {
        TenthMm::new(100)
    } else {
        TRIM_ABOVE
    }
}

/// Slice 13 (criterion 154): a Pattern stitch with a "V" motif along a bent line.
fn pattern_stitch() -> Vec<PlanOperation> {
    let l = line(&[(75.0, 145.0), (95.0, 135.0), (115.0, 145.0)], false);
    let mut ops = vec![op(OpKind::PatternStitch, RED, vec![(vec![l], 0.3)])];
    ops[0].pattern.motif = Some(vec![
        kurbo::Point::new(0.0, 0.0),
        kurbo::Point::new(2.0, -2.0),
        kurbo::Point::new(4.0, 0.0),
    ]);
    ops
}

/// A 10 mm circle tiled at 12 mm over two Tatami areas, Add and Shift.
fn fill_pattern() -> Vec<PlanOperation> {
    let circle: Vec<kurbo::Point> = (0..=48)
        .map(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / 48.0;
            kurbo::Point::new(5.0 + 5.0 * libm::cos(a), 5.0 + 5.0 * libm::sin(a))
        })
        .collect();
    let mut ops = vec![
        op(
            OpKind::Tatami,
            RED,
            vec![(vec![rect(70.0, 125.0, 24.0, 40.0)], 0.3)],
        ),
        op(
            OpKind::Tatami,
            BLUE,
            vec![(vec![rect(96.0, 125.0, 24.0, 40.0)], 0.3)],
        ),
    ];
    for (op, mode) in ops.iter_mut().zip([PatternMode::Add, PatternMode::Shift]) {
        op.pattern.fill = Some(FillPatternInput {
            lines: vec![circle.clone()],
            spacing: (12.0, 12.0),
            mode,
        });
    }
    ops
}

/// Full X and Half crosses at the defaults (Cell 3 mm, grid at the page origin).
fn cross_stitch() -> Vec<PlanOperation> {
    let mut ops = vec![
        op(
            OpKind::CrossStitch,
            RED,
            vec![(vec![rect(75.0, 130.0, 24.0, 18.0)], 0.3)],
        ),
        op(
            OpKind::CrossStitch,
            BLUE,
            vec![(vec![rect(101.0, 130.0, 15.0, 15.0)], 0.3)],
        ),
    ];
    ops[1].settings = edit_setting(OpKind::CrossStitch, ops[1].settings, "method", "half").unwrap();
    ops
}

/// A Tartan of three colours, Symmetric on.
fn tartan() -> Vec<PlanOperation> {
    let mut ops = vec![op(
        OpKind::Tartan,
        RED,
        vec![(vec![rect(70.0, 125.0, 50.0, 40.0)], 0.3)],
    )];
    ops[0].pattern.sett = [(RED, 6.0), ("#1A1A1A", 3.0), ("#F2C400", 1.5)]
        .into_iter()
        .map(|(hex, width_mm)| SettStripe {
            thread: ThreadColour::parse(hex).unwrap(),
            width_mm,
        })
        .collect();
    ops
}

/// "Curvyo" in a lettering operation of `kind` (criterion 166): Source Sans 3 (shipped with the
/// app) at 15 mm, or the single-line EMS Readability; fills with Travel on.
fn lettering(kind: OpKind, font: &[u8]) -> Vec<PlanOperation> {
    let item = text_items::text_item(font, "Curvyo", 15.0, (68.0, 152.0));
    let mut ops = vec![op(kind, BLUE, Vec::new())];
    ops[0].items = vec![item];
    ops[0].sewing.travel = kind == OpKind::Tatami;
    ops
}

fn lettering_tatami() -> Vec<PlanOperation> {
    lettering(OpKind::Tatami, text_items::SANS)
}

fn lettering_satin() -> Vec<PlanOperation> {
    lettering(OpKind::SatinColumn, text_items::SANS)
}

fn lettering_single_line() -> Vec<PlanOperation> {
    lettering(OpKind::Running, text_items::SINGLE_LINE)
}

/// "HILO" in the Ink/Stitch-format test font added as a maker adds it (criterion 166, Frage
/// 513 B), in a Tatami operation: sewn as the font's digitiser made it (criterion 163).
fn lettering_inkstitch() -> Vec<PlanOperation> {
    let item = text_items::text_item(text_items::STITCH, "HILO", 15.0, (68.0, 152.0));
    let mut ops = vec![op(OpKind::Tatami, BLUE, Vec::new())];
    ops[0].items = vec![item];
    ops
}

fn plan(ops: &[PlanOperation]) -> StitchPlan {
    plan_over(ops, TRIM_ABOVE)
}

fn plan_over(ops: &[PlanOperation], over: TenthMm) -> StitchPlan {
    build_plan(ops, CENTRE, DST_MAX_STITCH, over)
}

const GOLDENS: [(&str, &[u8], fn() -> Vec<PlanOperation>); 37] = [
    (
        "embroidery_running.dst",
        include_bytes!("fixtures/embroidery_running.dst"),
        running,
    ),
    (
        "embroidery_tatami.dst",
        include_bytes!("fixtures/embroidery_tatami.dst"),
        tatami,
    ),
    (
        "embroidery_satin.dst",
        include_bytes!("fixtures/embroidery_satin.dst"),
        satin,
    ),
    (
        "embroidery_mvp_two_colours.dst",
        include_bytes!("fixtures/embroidery_mvp_two_colours.dst"),
        mvp_two_colours,
    ),
    (
        "embroidery_bean.dst",
        include_bytes!("fixtures/embroidery_bean.dst"),
        bean,
    ),
    (
        "embroidery_manual.dst",
        include_bytes!("fixtures/embroidery_manual.dst"),
        manual,
    ),
    (
        "embroidery_zigzag.dst",
        include_bytes!("fixtures/embroidery_zigzag.dst"),
        zigzag,
    ),
    (
        "embroidery_estitch.dst",
        include_bytes!("fixtures/embroidery_estitch.dst"),
        e_stitch,
    ),
    (
        "embroidery_ripple.dst",
        include_bytes!("fixtures/embroidery_ripple.dst"),
        ripple,
    ),
    (
        "embroidery_satin_column_rails.dst",
        include_bytes!("fixtures/embroidery_satin_column_rails.dst"),
        satin_column_rails,
    ),
    (
        "embroidery_satin_column_width.dst",
        include_bytes!("fixtures/embroidery_satin_column_width.dst"),
        satin_column_width,
    ),
    (
        "embroidery_satin_column_ring.dst",
        include_bytes!("fixtures/embroidery_satin_column_ring.dst"),
        satin_column_ring,
    ),
    (
        "embroidery_satin_column_underlays.dst",
        include_bytes!("fixtures/embroidery_satin_column_underlays.dst"),
        satin_column_underlays,
    ),
    (
        "embroidery_contour_inner.dst",
        include_bytes!("fixtures/embroidery_contour_inner.dst"),
        contour_inner,
    ),
    (
        "embroidery_contour_spiral.dst",
        include_bytes!("fixtures/embroidery_contour_spiral.dst"),
        contour_spiral,
    ),
    (
        "embroidery_contour_hole.dst",
        include_bytes!("fixtures/embroidery_contour_hole.dst"),
        contour_hole,
    ),
    (
        "embroidery_tatami_underlay.dst",
        include_bytes!("fixtures/embroidery_tatami_underlay.dst"),
        tatami_underlay,
    ),
    (
        "embroidery_tatami_end_rows.dst",
        include_bytes!("fixtures/embroidery_tatami_end_rows.dst"),
        tatami_end_rows,
    ),
    (
        "embroidery_guided_copy.dst",
        include_bytes!("fixtures/embroidery_guided_copy.dst"),
        guided_copy,
    ),
    (
        "embroidery_guided_offset.dst",
        include_bytes!("fixtures/embroidery_guided_offset.dst"),
        guided_offset,
    ),
    (
        "embroidery_meander.dst",
        include_bytes!("fixtures/embroidery_meander.dst"),
        meander,
    ),
    (
        "embroidery_circular.dst",
        include_bytes!("fixtures/embroidery_circular.dst"),
        circular,
    ),
    (
        "embroidery_gradient_blend.dst",
        include_bytes!("fixtures/embroidery_gradient_blend.dst"),
        gradient_blend,
    ),
    (
        "embroidery_fabric_knit.dst",
        include_bytes!("fixtures/embroidery_fabric_knit.dst"),
        fabric_knit,
    ),
    (
        "embroidery_direction.dst",
        include_bytes!("fixtures/embroidery_direction.dst"),
        direction,
    ),
    (
        "embroidery_fill_start_end.dst",
        include_bytes!("fixtures/embroidery_fill_start_end.dst"),
        fill_start_end,
    ),
    (
        "embroidery_right_to_left.dst",
        include_bytes!("fixtures/embroidery_right_to_left.dst"),
        right_to_left,
    ),
    (
        "embroidery_trims.dst",
        include_bytes!("fixtures/embroidery_trims.dst"),
        trims,
    ),
    (
        "embroidery_travel_hole.dst",
        include_bytes!("fixtures/embroidery_travel_hole.dst"),
        travel_hole,
    ),
    (
        "embroidery_pattern_stitch.dst",
        include_bytes!("fixtures/embroidery_pattern_stitch.dst"),
        pattern_stitch,
    ),
    (
        "embroidery_fill_pattern.dst",
        include_bytes!("fixtures/embroidery_fill_pattern.dst"),
        fill_pattern,
    ),
    (
        "embroidery_cross_stitch.dst",
        include_bytes!("fixtures/embroidery_cross_stitch.dst"),
        cross_stitch,
    ),
    (
        "embroidery_tartan.dst",
        include_bytes!("fixtures/embroidery_tartan.dst"),
        tartan,
    ),
    (
        "embroidery_lettering_tatami.dst",
        include_bytes!("fixtures/embroidery_lettering_tatami.dst"),
        lettering_tatami,
    ),
    (
        "embroidery_lettering_satin.dst",
        include_bytes!("fixtures/embroidery_lettering_satin.dst"),
        lettering_satin,
    ),
    (
        "embroidery_lettering_single_line.dst",
        include_bytes!("fixtures/embroidery_lettering_single_line.dst"),
        lettering_single_line,
    ),
    (
        "embroidery_lettering_inkstitch.dst",
        include_bytes!("fixtures/embroidery_lettering_inkstitch.dst"),
        lettering_inkstitch,
    ),
];

fn written(name: &str, design: fn() -> Vec<PlanOperation>) -> Vec<u8> {
    let label = name
        .trim_start_matches("embroidery_")
        .trim_end_matches(".dst");
    write_dst(label, &plan_over(&design(), trim_over(name)).stitches).unwrap()
}

#[test]
fn criterion_14_16_42_52_65_77_90_102_154_the_designs_write_their_golden_files() {
    for (name, golden, design) in GOLDENS {
        let bytes = written(name, design);
        #[cfg(not(target_arch = "wasm32"))]
        if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(name);
            std::fs::write(path, &bytes).unwrap();
            continue;
        }
        assert_eq!(bytes, golden, "{name}");
    }
}

#[test]
fn criterion_17_the_goldens_read_back_to_the_stitch_list_and_its_extents() {
    for (name, golden, design) in GOLDENS {
        let read = read_dst(golden).unwrap();
        let stitches = plan_over(&design(), trim_over(name)).stitches;
        assert_eq!(read.stitches, stitches, "{name}: every needle point");
        assert_eq!(read.extents, extents(&read.stitches), "{name}");
        assert_eq!(read.extents, extents(&stitches), "{name}");
        assert_eq!(read.records * 3 + 512, golden.len(), "{name}");
    }
}

#[test]
fn criterion_12_the_summary_of_the_golden_design_equals_its_read_back() {
    let speed = StitchesPerMin::new(600).unwrap();
    let stitches = plan(&mvp_two_colours()).stitches;
    let read = read_dst(GOLDENS[3].1).unwrap();
    let ours = summarise(&stitches, speed);
    assert_eq!(ours, summarise(&read.stitches, speed));
    assert_eq!(ours.colours, 2, "one colour stop (criterion 19)");
    assert_eq!(read.colour_changes, 1);
}

#[test]
fn criterion_14_a_10_mm_square_centred_in_the_hoop_reaches_50_each_way() {
    let ops = vec![op(
        OpKind::Running,
        RED,
        vec![(vec![rect(90.0, 140.0, 10.0, 10.0)], 0.3)],
    )];
    let all = Extents {
        plus_x: 50,
        minus_x: 50,
        plus_y: 50,
        minus_y: 50,
    };
    assert_eq!(extents(&plan(&ops).stitches), all);
}

#[test]
fn criterion_14_an_off_centre_square_counts_up_and_right_from_the_centre() {
    // 5 to 15 mm right of the centre and 5 to 15 mm above it (the page's Y points down).
    let ops = vec![op(
        OpKind::Running,
        RED,
        vec![(vec![rect(100.0, 130.0, 10.0, 10.0)], 0.3)],
    )];
    let e = extents(&plan(&ops).stitches);
    assert_eq!(
        e,
        Extents {
            plus_x: 150,
            minus_x: 0,
            plus_y: 150,
            minus_y: 0
        }
    );
}

#[test]
fn criterion_15_a_30_mm_travel_is_three_jumps() {
    let ops = vec![op(
        OpKind::Running,
        RED,
        vec![(vec![line(&[(125.0, 145.0), (135.0, 145.0)], false)], 0.3)],
    )];
    let stitches = plan(&ops).stitches;
    let kinds: Vec<StitchKind> = stitches.iter().take(4).map(|s| s.kind).collect();
    assert_eq!(
        kinds,
        [
            StitchKind::Jump,
            StitchKind::Jump,
            StitchKind::Jump,
            StitchKind::Normal
        ]
    );
    let bytes = write_dst("Travel", &stitches).unwrap();
    assert_eq!(
        &bytes[512..515],
        [0b0000_1001, 0b0000_0100, 0b1000_0111],
        "+100 = 81 + 27 - 9 + 1, a jump"
    );
}

#[test]
fn criterion_18_two_writes_are_byte_identical() {
    for (name, _, design) in GOLDENS {
        assert_eq!(written(name, design), written(name, design), "{name}");
    }
}

#[test]
fn criterion_83_the_same_seed_writes_the_same_file_and_another_seed_another() {
    let with_seed = |seed: &str| {
        let ops = edited(meander(), &[("seed", seed)]);
        write_dst("meander", &plan(&ops).stitches).unwrap()
    };
    assert_eq!(with_seed("0"), with_seed("0"));
    assert_ne!(with_seed("0"), with_seed("1"));
    // One block: no jump or trim inside it.
    let stitches = plan(&meander()).stitches;
    let first = stitches
        .iter()
        .position(|s| s.kind == StitchKind::Normal)
        .unwrap();
    assert!(
        stitches[first..]
            .iter()
            .all(|s| matches!(s.kind, StitchKind::Normal | StitchKind::End))
    );
}
