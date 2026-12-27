//! The DXF goldens of `specs/0159-cutting-plotter` criteria 78 and 79 (`adrs.md` PL27): fixed
//! jobs on the Brother `ScanNCut` SDX written to `tests/fixtures/cutter_scanncut_*.dxf` and read
//! back by the test-only reader into layers and points equal to the job's within 0.001 mm.
//! `CURVYO_UPDATE_GOLDEN=1` rewrites the files natively (run it with `--test dxf_goldens` only);
//! review the diff.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::missing_panics_doc,
    clippy::cast_possible_truncation,
    missing_docs
)]

#[path = "support/dxf_read.rs"]
mod dxf_read;
#[path = "support/writers.rs"]
mod writers;

use curvyo_cutter_core::{
    BROTHER_SCANNCUT_SDX, CutterJob, CutterSettings, CutterValues, ItemOutline, JobItem,
    JobOperation, OpKind, PathOptions, build_job,
};
use curvyo_document_core::{Point, Vec2};
use dxf_read::read_dxf;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn stroke(points: &[(f64, f64)]) -> ItemOutline {
    ItemOutline {
        anchors: points
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: false,
    }
}

fn square(x: f64, y: f64, size: f64) -> ItemOutline {
    ItemOutline {
        closed: true,
        ..stroke(&[(x, y), (x + size, y), (x + size, y + size), (x, y + size)])
    }
}

/// A circle of radius `r` around `(cx, cy)` as four cubics.
fn circle(cx: f64, cy: f64, r: f64) -> ItemOutline {
    let k = 0.552_284_749_830_793_4 * r;
    let a = |x: f64, y: f64, hx: f64, hy: f64| {
        (Point::new(x, y), Vec2::new(-hx, -hy), Vec2::new(hx, hy))
    };
    ItemOutline {
        anchors: vec![
            a(cx + r, cy, 0.0, k),
            a(cx, cy + r, -k, 0.0),
            a(cx - r, cy, 0.0, -k),
            a(cx, cy - r, k, 0.0),
        ],
        closed: true,
    }
}

/// "Hi" as single-line strokes (a single-line font's letters are open paths).
fn single_line_text(x: f64, y: f64) -> Vec<ItemOutline> {
    vec![
        stroke(&[(x, y), (x, y + 20.0)]),
        stroke(&[(x, y + 10.0), (x + 12.0, y + 10.0)]),
        stroke(&[(x + 12.0, y), (x + 12.0, y + 20.0)]),
        stroke(&[(x + 20.0, y + 8.0), (x + 20.0, y + 20.0)]),
        stroke(&[(x + 20.0, y + 3.0), (x + 20.0, y + 4.0)]),
    ]
}

fn operation(name: &str, kind: OpKind, outlines: Vec<ItemOutline>) -> JobOperation {
    let values = BROTHER_SCANNCUT_SDX.profile().values;
    JobOperation {
        name: name.to_owned(),
        kind,
        settings: CutterSettings::defaults(&values),
        options: PathOptions::default().for_output(true),
        items: vec![JobItem {
            outlines,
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

/// Criterion 79: the file reads back into one layer per operation and polylines whose points are
/// the job's pieces (a closed one without its repeated end) within 0.001 mm.
fn reads_back(text: &str, job: &CutterJob, values: &CutterValues) -> dxf_read::ReadDxf {
    let read = read_dxf(text);
    assert_eq!(read.version, "AC1009");
    let page = values.page_size();
    let w = (page.width.as_mm() * 1000.0).round() as i64;
    let h = (page.height.as_mm() * 1000.0).round() as i64;
    assert_eq!(read.extents, [(0, 0), (w, h)]);
    let runs: Vec<_> = job
        .operations
        .iter()
        .filter(|r| !r.paths.is_empty())
        .collect();
    assert_eq!(read.layers.len(), runs.len());
    let mut polylines = read.polylines.iter();
    for (run, (layer, _)) in runs.iter().zip(&read.layers) {
        for piece in run.paths.iter().flat_map(|p| &p.pieces) {
            let got = polylines.next().unwrap();
            assert_eq!(&got.layer, layer);
            let closed = piece.len() > 2 && piece.first() == piece.last();
            assert_eq!(got.closed, closed);
            let want = if closed {
                &piece[..piece.len() - 1]
            } else {
                &piece[..]
            };
            assert_eq!(got.points.len(), want.len());
            for (g, w) in got.points.iter().zip(want) {
                assert!(
                    (g.x - w.x).abs() <= 1 && (g.y - w.y).abs() <= 1,
                    "{g:?} {w:?}"
                );
            }
        }
    }
    assert!(polylines.next().is_none());
    read
}

/// Criteria 78, 79: a Draw with single-line text and a Cut with a circle; layers named after the
/// operations, Cut red (1) and Draw 7; Y up from the bottom-left corner.
#[test]
fn c79_dxf_of_a_draw_and_a_cut_with_a_circle_and_single_line_text() {
    let values = BROTHER_SCANNCUT_SDX.profile().values;
    let job = build_job(&[
        operation("Draw 1", OpKind::Draw, single_line_text(30.0, 30.0)),
        operation("Cut 1", OpKind::Cut, vec![circle(150.0, 150.0, 40.0)]),
    ]);
    let dxf = writers::dxf(&job, values.page_size(), &values);
    check(
        "cutter_scanncut_cut_draw.dxf",
        include_str!("fixtures/cutter_scanncut_cut_draw.dxf"),
        &dxf,
    );
    assert_eq!(
        writers::dxf(&job, values.page_size(), &values),
        dxf,
        "byte-identical"
    );
    let read = reads_back(&dxf, &job, &values);
    assert_eq!(
        read.layers,
        [("Draw_1".to_owned(), 7), ("Cut_1".to_owned(), 1)]
    );
    // The H's first stroke starts 30 mm right and 30 mm below the top: Y 266 of 296.
    assert!(dxf.contains(" 10\r\n30.000\r\n 20\r\n266.000\r\n"), "Y up");
    assert!(!dxf.contains("-0.000"));
    assert!(
        dxf.split("\r\n").all(|l| !l.contains('\n')),
        "CRLF line ends"
    );
}

/// Criteria 41, 78: every Perforate dash is its own open polyline on a layer of colour 6.
#[test]
fn c79_dxf_of_a_perforated_square() {
    let values = BROTHER_SCANNCUT_SDX.profile().values;
    let job = build_job(&[operation(
        "Perforate 1",
        OpKind::Perforate,
        vec![square(20.0, 20.0, 40.0)],
    )]);
    let dxf = writers::dxf(&job, values.page_size(), &values);
    check(
        "cutter_scanncut_perforate.dxf",
        include_str!("fixtures/cutter_scanncut_perforate.dxf"),
        &dxf,
    );
    let read = reads_back(&dxf, &job, &values);
    assert_eq!(read.layers, [("Perforate_1".to_owned(), 6)]);
    assert!(read.polylines.len() > 4, "one polyline per dash");
    assert!(read.polylines.iter().all(|p| !p.closed));
}
