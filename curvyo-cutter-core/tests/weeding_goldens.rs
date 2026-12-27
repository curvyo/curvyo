//! The weeding goldens of `specs/0159-cutting-plotter` criteria 107, 108, 110 (`adrs.md` PL34,
//! PL35): two designs with Box and weed lines Both, one Cut through, written as HPGL, GPGL and a
//! Design Space SVG to `tests/fixtures/cutter_*_weeding.*` and read back. `CURVYO_UPDATE_GOLDEN=1`
//! rewrites the files natively (run with `--test all weeding` only); review the diff.

#![allow(clippy::unwrap_used, clippy::missing_panics_doc, missing_docs)]

#[path = "support/gpgl_read.rs"]
mod gpgl_read;

#[path = "support/writers.rs"]
mod writers;

use curvyo_cutter_core::{
    CRICUT_MAKER_3, CutterJob, CutterSettings, CutterValues, Depth, GENERIC_HPGL_CUTTER,
    Hundredths, ItemOutline, JobItem, JobOperation, OpKind, PathOptions, PressurePct,
    SILHOUETTE_CAMEO_4, WeedDirection, Weeding, build_job, design_space_sheet, page_to_sheet,
};
use curvyo_document_core::{DocumentSize, Point, Vec2};
use curvyo_geometry_core::PointUm;
use gpgl_read::read_gpgl;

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

const WEEDING: Weeding = Weeding {
    boxed: true,
    margin: Hundredths::new(500),
    lines: true,
    direction: WeedDirection::Both,
    spacing: Hundredths::new(1_500),
    gap: Hundredths::new(100),
};

/// Two designs on `values`' page, shifted by `at`: a 30 mm square with a 10 mm square in it (one
/// group), and a 20 mm square apart; a Cut 1 with weeding at Kiss cut and a Cut 2 of the same
/// two designs moved down at Cut through, Pressure 40 % and Through pressure 90 %.
fn weeding_job(values: &CutterValues, at: impl Fn(Point) -> Point) -> Vec<JobOperation> {
    let moved = |o: ItemOutline| ItemOutline {
        anchors: o
            .anchors
            .into_iter()
            .map(|(p, a, b)| (at(p), a, b))
            .collect(),
        closed: o.closed,
    };
    let op = |name: &str, y: f64, depth: Depth| {
        let mut settings = CutterSettings::defaults(values);
        settings.pressure = PressurePct::new(40).unwrap();
        let mut options = PathOptions {
            weeding: WEEDING,
            ..PathOptions::default()
        };
        options.depth.depth = depth;
        options.depth.through = PressurePct::new(90).unwrap();
        let items = [
            (square(20.0, y, 30.0), 0),
            (square(30.0, y + 10.0, 10.0), 0),
            (square(80.0, y + 5.0, 20.0), 1),
        ];
        JobOperation {
            name: name.to_owned(),
            kind: OpKind::Cut,
            settings,
            options,
            items: items
                .into_iter()
                .enumerate()
                .map(|(n, (outline, design))| JobItem {
                    outlines: vec![moved(outline)],
                    stacking: u32::try_from(n).unwrap(),
                    design,
                })
                .collect(),
            material: None,
        }
    };
    vec![
        op("Cut 1", 20.0, Depth::Kiss),
        op("Cut 2", 80.0, Depth::Through),
    ]
}

/// The HPGL pieces of `text` in µm (plotter units of 25 µm, the bottom-left origin of a page
/// `height_um` high), with each operation's force.
fn read_hpgl(text: &str, height_um: i64) -> Vec<(u16, Vec<Vec<PointUm>>)> {
    let mut out: Vec<(u16, Vec<Vec<PointUm>>)> = Vec::new();
    let mut start = PointUm::new(0, 0);
    let point = |pair: &[&str]| {
        let (x, y): (i64, i64) = (pair[0].parse().unwrap(), pair[1].parse().unwrap());
        PointUm::new(x * 25, height_um - y * 25)
    };
    for command in text.split(';').map(str::trim).filter(|c| !c.is_empty()) {
        let (name, args) = command.split_at(2);
        let numbers: Vec<&str> = args.split(',').filter(|a| !a.is_empty()).collect();
        match name {
            "FS" => out.push((args.parse().unwrap(), Vec::new())),
            "PU" if numbers.len() == 2 => start = point(&numbers),
            "PD" => {
                let mut piece = vec![start];
                piece.extend(numbers.chunks(2).map(point));
                out.last_mut().unwrap().1.push(piece);
            }
            _ => {}
        }
    }
    out
}

/// Criteria 107, 110: parts first, then the weed lines, then the boxes, each of the job read back
/// within half a plotter unit, Cut through at the force of its Through pressure (criterion 108).
fn reads_back_in_order(read: &[(u16, Vec<Vec<PointUm>>)], job: &CutterJob, half: i64) {
    assert_eq!(read.len(), job.operations.len());
    for ((_, pieces), run) in read.iter().zip(&job.operations) {
        let want: Vec<&Vec<PointUm>> = run.runs().flat_map(|p| &p.pieces).collect();
        assert_eq!(pieces.len(), want.len(), "{}", run.name);
        for (got, want) in pieces.iter().zip(want) {
            assert_eq!(got.len(), want.len());
            for (a, b) in got.iter().zip(want) {
                assert!((a.x - b.x).abs() <= half && (a.y - b.y).abs() <= half);
            }
        }
    }
}

/// The paths of `run` after its three parts: two-point weed lines, then four-corner boxes.
fn weeding_tail(job: &CutterJob) {
    for run in &job.operations {
        let tail = &run.paths[3..];
        let lines = tail.iter().take_while(|p| p.pieces[0].len() == 2).count();
        assert!(lines > 0, "weed lines follow the parts");
        let boxes = &tail[lines..];
        assert_eq!(boxes.len(), 2, "one box per design, the box last");
        assert!(boxes.iter().all(|p| p.pieces[0].len() == 5));
    }
}

#[test]
fn c110_hpgl_of_two_designs_with_box_weed_lines_and_cut_through() {
    let values = GENERIC_HPGL_CUTTER.profile().values;
    let page = DocumentSize::from_mm(600.0, 1000.0);
    let job = build_job(&weeding_job(&values, |p| p));
    weeding_tail(&job);
    let plt = writers::hpgl(&job, page, &values);
    check(
        "cutter_hpgl_weeding.plt",
        include_str!("fixtures/cutter_hpgl_weeding.plt"),
        &plt,
    );
    let read = read_hpgl(&plt, 1_000_000);
    reads_back_in_order(&read, &job, 13);
    let forty = values.force.force_of(PressurePct::new(40).unwrap());
    let ninety = values.force.force_of(PressurePct::new(90).unwrap());
    assert_eq!((read[0].0, read[1].0), (forty, ninety));
    let again = writers::hpgl(&build_job(&weeding_job(&values, |p| p)), page, &values);
    assert_eq!(again, plt, "byte-identical");
}

#[test]
fn c110_gpgl_of_two_designs_with_box_weed_lines_and_cut_through() {
    let values = SILHOUETTE_CAMEO_4.profile().values;
    let page = values.page_size();
    let job = build_job(&weeding_job(&values, |p| p));
    let gpgl = writers::gpgl(&job, page, &values);
    check(
        "cutter_gpgl_weeding.gpgl",
        include_str!("fixtures/cutter_gpgl_weeding.gpgl"),
        &gpgl,
    );
    let step = i64::from(values.gpgl.step_um());
    let read = read_gpgl(&gpgl, step);
    assert_eq!(read.len(), 2);
    assert_eq!(
        read[1].force,
        values.force.force_of(PressurePct::new(90).unwrap()),
        "Cut through writes its Through pressure"
    );
    assert_eq!(
        read[0].force,
        values.force.force_of(PressurePct::new(40).unwrap())
    );
    for (op, run) in read.iter().zip(&job.operations) {
        let want: Vec<_> = run.runs().flat_map(|p| &p.pieces).collect();
        assert_eq!(op.pieces.len(), want.len(), "{}", run.name);
    }
    assert_eq!(
        writers::gpgl(&build_job(&weeding_job(&values, |p| p)), page, &values),
        gpgl
    );
}

#[test]
fn c110_design_space_svg_writes_box_and_lines_in_the_cut_group() {
    let values = CRICUT_MAKER_3.profile().values;
    let sheet = design_space_sheet(values.page_size_of(0));
    let job = build_job(&weeding_job(&values, page_to_sheet));
    let svg = writers::design_space(&job, sheet, &values);
    check(
        "cutter_mat12_weeding.svg",
        include_str!("fixtures/cutter_mat12_weeding.svg"),
        &svg,
    );
    assert!(
        svg.contains("inkscape:label=\"Cut 2 - Cut through\""),
        "{svg}"
    );
    assert!(svg.contains("inkscape:label=\"Cut 1\""));
    // Each group holds one path per run path: its parts, weed lines and boxes.
    for (name, run) in [
        ("Cut 1", &job.operations[0]),
        ("Cut 2 - Cut through", &job.operations[1]),
    ] {
        let group = svg
            .split("<g ")
            .find(|g| g.contains(&format!("inkscape:label=\"{name}\"")))
            .unwrap();
        assert_eq!(group.matches("<path").count(), run.paths.len(), "{name}");
    }
    assert_eq!(
        writers::design_space(
            &build_job(&weeding_job(&values, page_to_sheet)),
            sheet,
            &values
        ),
        svg
    );
}
