//! The GPGL goldens of `specs/0159-cutting-plotter` criteria 69 to 71 (`adrs.md` PL26): fixed jobs
//! on the Silhouette Cameo 4 and the Graphtec CE6000-60 Plus, written to
//! `tests/fixtures/cutter_*gpgl` and read back by the test-only reader into moves equal to the
//! job's within half a plotter step. `CURVYO_UPDATE_GOLDEN=1` rewrites the files natively (run it
//! with `--test gpgl_goldens` only); review the diff.

#![allow(clippy::unwrap_used, clippy::missing_panics_doc, missing_docs)]

#[path = "support/gpgl_read.rs"]
mod gpgl_read;

#[path = "support/writers.rs"]
mod writers;

use curvyo_cutter_core::{
    Carriage, CutterJob, CutterSettings, CutterValues, GRAPHTEC_CE6000_60_PLUS, Hundredths,
    ItemOutline, JobItem, JobOperation, OpKind, PathOptions, SILHOUETTE_CAMEO_4, build_job,
};
use curvyo_document_core::{Point, Vec2};
use gpgl_read::{ReadOperation, read_gpgl};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn square(x: f64, y: f64, size: f64) -> ItemOutline {
    let p = |x, y| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO);
    ItemOutline {
        anchors: vec![
            p(x, y),
            p(x + size, y),
            p(x + size, y + size),
            p(x, y + size),
        ],
        closed: true,
    }
}

fn stroke(points: &[(f64, f64)]) -> ItemOutline {
    ItemOutline {
        anchors: points
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: false,
    }
}

fn operation(values: &CutterValues, kind: OpKind, outline: ItemOutline) -> JobOperation {
    JobOperation {
        name: format!("{kind:?} 1"),
        kind,
        settings: CutterSettings::defaults(values),
        options: PathOptions::default(),
        items: vec![JobItem {
            outlines: vec![outline],
            stacking: 0,
            design: 0,
        }],
        material: None,
    }
}

fn check(name: &str, golden: &str, actual: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name);
        std::fs::write(path, actual).unwrap();
        return;
    }
    assert_eq!(actual, golden, "{name} differs from its golden");
}

/// Criterion 71: the file reads back into the job's operations and moves within half a step.
fn reads_back(text: &str, job: &CutterJob, values: &CutterValues) -> Vec<ReadOperation> {
    let step = i64::from(values.gpgl.step_um());
    let read = read_gpgl(text, step);
    let running: Vec<_> = job
        .operations
        .iter()
        .filter(|r| !r.paths.is_empty())
        .collect();
    assert_eq!(read.len(), running.len());
    for (op, run) in read.iter().zip(running) {
        assert_eq!(op.force, values.force.force_of(run.settings.pressure));
        assert_eq!(
            op.speed,
            values
                .gpgl
                .speed_level(run.settings.speed, values.max_speed)
        );
        let pieces: Vec<_> = run.runs().flat_map(|p| &p.pieces).collect();
        assert_eq!(op.pieces.len(), pieces.len(), "{}", run.name);
        for (got, want) in op.pieces.iter().zip(pieces) {
            // Every written point is a job point within half a step, in order.
            let mut want = want.iter().peekable();
            for p in got {
                let near = |q: &&curvyo_geometry_core::PointUm| {
                    (q.x - p.x).abs() <= step / 2 && (q.y - p.y).abs() <= step / 2
                };
                while want.peek().is_some_and(|q| !near(q)) {
                    want.next();
                }
                assert!(want.next().is_some(), "{p:?} is no job point");
            }
        }
    }
    read
}

/// Criterion 70: a 50 mm square at the origin of a Cameo 4 page has its corners at 0 and 1,000
/// (0.05 mm steps), Cut 40 % as force 14 of 1 to 33 and 200 of 300 mm/s as level 7.
#[test]
fn c70_gpgl_of_a_50_mm_square_at_the_origin() {
    let values = SILHOUETTE_CAMEO_4.profile().values;
    let job = build_job(&[operation(&values, OpKind::Cut, square(0.0, 0.0, 50.0))]);
    let page = values.page_size();
    let gpgl = writers::gpgl(&job, page, &values);
    check(
        "cutter_gpgl_square.gpgl",
        include_str!("fixtures/cutter_gpgl_square.gpgl"),
        &gpgl,
    );
    assert!(
        gpgl.starts_with(
            "FN0\u{3}\\0,0\u{3}Z6096,6096\u{3}J1\u{3}!7,1\u{3}FX14,1\u{3}FC0,1,1\u{3}M0,0\u{3}"
        ),
        "{gpgl:?}"
    );
    assert!(
        gpgl.contains("D0,1000,1000,1000,1000,0,0,0\u{3}"),
        "{gpgl:?}"
    );
    assert!(gpgl.ends_with("M0,0\u{3}"));
    assert_eq!(writers::gpgl(&job, page, &values), gpgl, "byte-identical");
    let read = reads_back(&gpgl, &job, &values);
    assert!(read[0].compensation_off, "FC0 on every operation");
}

/// The axis order (`plan.md` P6 sources): a point 10 mm right of and 40 mm below the corner is
/// written feed first, `800,200`.
#[test]
fn the_feed_coordinate_comes_first() {
    let values = SILHOUETTE_CAMEO_4.profile().values;
    let job = build_job(&[operation(
        &values,
        OpKind::Cut,
        stroke(&[(10.0, 40.0), (20.0, 40.0)]),
    )]);
    let gpgl = writers::gpgl(&job, values.page_size(), &values);
    assert!(gpgl.contains("M800,200\u{3}D800,400\u{3}"), "{gpgl:?}");
}

/// Criteria 69, 71: a Draw in Tool 2 and a Cut in Tool 1 on a two-carriage page.
#[test]
fn c71_gpgl_of_a_draw_in_tool_2_and_a_cut_in_tool_1() {
    let values = SILHOUETTE_CAMEO_4.profile().values;
    let mut draw = operation(
        &values,
        OpKind::Draw,
        stroke(&[(40.0, 40.0), (60.0, 80.0), (80.0, 40.0)]),
    );
    draw.settings.pressure = curvyo_cutter_core::PressurePct::new(10).unwrap();
    let cut = operation(&values, OpKind::Cut, square(30.0, 30.0, 60.0));
    let job = build_job(&[draw, cut]);
    let gpgl = writers::gpgl(&job, values.page_size(), &values);
    check(
        "cutter_gpgl_two_carriages.gpgl",
        include_str!("fixtures/cutter_gpgl_two_carriages.gpgl"),
        &gpgl,
    );
    let read = reads_back(&gpgl, &job, &values);
    assert_eq!(
        read.iter().map(|op| op.tool).collect::<Vec<_>>(),
        [2, 1],
        "Draw in Tool 2, Cut in Tool 1"
    );
    assert_eq!(read[0].force, 4, "10 % of 1 to 33");
    // A pick moves the Draw into Tool 1.
    let mut ops = vec![operation(
        &values,
        OpKind::Draw,
        stroke(&[(0.0, 0.0), (5.0, 0.0)]),
    )];
    ops[0].options.carriage = Some(Carriage::Tool1);
    let gpgl = writers::gpgl(&build_job(&ops), values.page_size(), &values);
    assert!(
        gpgl.contains("\u{3}J1\u{3}!7,1\u{3}FX14,1\u{3}FC0,1,1\u{3}"),
        "{gpgl:?}"
    );
}

/// Criteria 34, 35, 70: a 50 mm square with Blade offset 0.25 mm and Overcut 1 mm; the machine's
/// own compensation is switched off.
#[test]
fn c71_gpgl_of_a_square_with_blade_offset_and_overcut() {
    let values = SILHOUETTE_CAMEO_4.profile().values;
    let mut cut = operation(&values, OpKind::Cut, square(20.0, 20.0, 50.0));
    cut.options.knife.blade_offset = Hundredths::new(25);
    cut.options.knife.overcut = Hundredths::new(100);
    let job = build_job(&[cut]);
    let gpgl = writers::gpgl(&job, values.page_size(), &values);
    check(
        "cutter_gpgl_blade_offset.gpgl",
        include_str!("fixtures/cutter_gpgl_blade_offset.gpgl"),
        &gpgl,
    );
    let read = reads_back(&gpgl, &job, &values);
    assert!(read[0].compensation_off);
    assert!(gpgl.contains("\u{3}FC0,1,1\u{3}"));
}

/// Criteria 67, 70: the Graphtec's 0.1 mm step puts the 50 mm square's corners at 500, one
/// carriage writes Tool 1, force 40 % of 1 to 38 is 16 and 200 of 900 mm/s is level 2.
#[test]
fn c71_graphtec_gpgl_of_a_50_mm_square() {
    let values = GRAPHTEC_CE6000_60_PLUS.profile().values;
    let mut draw = operation(&values, OpKind::Draw, stroke(&[(5.0, 5.0), (45.0, 5.0)]));
    draw.options.carriage = Some(Carriage::Tool2);
    let job = build_job(&[
        operation(&values, OpKind::Cut, square(0.0, 0.0, 50.0)),
        draw,
    ]);
    let gpgl = writers::gpgl(&job, values.page_size(), &values);
    check(
        "cutter_graphtec_square.gpgl",
        include_str!("fixtures/cutter_graphtec_square.gpgl"),
        &gpgl,
    );
    assert!(
        gpgl.contains("Z10000,5840\u{3}J1\u{3}!2,1\u{3}FX16,1\u{3}FC0,1,1\u{3}"),
        "{gpgl:?}"
    );
    assert!(gpgl.contains("D0,500,500,500,500,0,0,0\u{3}"), "{gpgl:?}");
    let read = reads_back(&gpgl, &job, &values);
    assert_eq!(read[1].tool, 1, "one carriage: a pick is not written");
}

/// Slice 5 (bkdk) S5-C3, pinned from main before the writer moves: two Cuts of different force,
/// speed and passes on the Graphtec's single carriage.
#[test]
fn c71_graphtec_gpgl_of_two_cuts_with_their_own_force_speed_and_passes() {
    let values = GRAPHTEC_CE6000_60_PLUS.profile().values;
    let mut first = operation(&values, OpKind::Cut, square(0.0, 0.0, 30.0));
    first.name = "Cut 1".to_owned();
    let mut second = operation(&values, OpKind::Cut, square(40.0, 0.0, 20.0));
    second.name = "Cut 2".to_owned();
    second.settings.pressure = curvyo_cutter_core::PressurePct::new(70).unwrap();
    second.settings.speed = curvyo_cutter_core::SpeedMmS::new(100).unwrap();
    second.settings.passes = curvyo_cutter_core::Passes::new(2).unwrap();
    let job = build_job(&[first, second]);
    let gpgl = writers::gpgl(&job, values.page_size(), &values);
    check(
        "cutter_graphtec_two_cuts.gpgl",
        include_str!("fixtures/cutter_graphtec_two_cuts.gpgl"),
        &gpgl,
    );
    let read = reads_back(&gpgl, &job, &values);
    assert_eq!(read.len(), 2);
}
