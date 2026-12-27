//! The golden files of `specs/0159-cutting-plotter` criteria 11, 13, 14, 16, 40 to 42: the Design Space
//! SVG and HPGL of fixed jobs (`tests/fixtures/cutter_*`). `CURVYO_UPDATE_GOLDEN=1` rewrites the
//! files natively; review the diff. The goldens are embedded with `include_str!`, so the same
//! comparison runs in Node on `wasm32-unknown-unknown` (`adrs.md` PL7):
//!
//! ```text
//! cargo test --target wasm32-unknown-unknown -p curvyo-cutter-core --test writer_goldens
//! ```

#![allow(clippy::unwrap_used, clippy::missing_panics_doc, missing_docs)]

#[path = "support/writers.rs"]
mod writers;

use curvyo_cutter_core::{
    CRICUT_MAKER_3, CutterSettings, GENERIC_HPGL_CUTTER, Hundredths, ItemOutline, JobItem,
    JobOperation, OpKind, Passes, PathOptions, PressurePct, SpeedMmS, TestCutFields, TestMark,
    build_job, cell_operations, cell_shapes, design_space_sheet,
};
use curvyo_document_core::{DocumentSize, Point, Vec2};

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

/// A circle of radius `r` around `(cx, cy)` as four cubics.
fn circle(cx: f64, cy: f64, r: f64) -> ItemOutline {
    let k = 0.552_284_749_830_793_4 * r;
    ItemOutline {
        anchors: vec![
            (
                Point::new(cx + r, cy),
                Vec2::new(0.0, -k),
                Vec2::new(0.0, k),
            ),
            (
                Point::new(cx, cy + r),
                Vec2::new(k, 0.0),
                Vec2::new(-k, 0.0),
            ),
            (
                Point::new(cx - r, cy),
                Vec2::new(0.0, k),
                Vec2::new(0.0, -k),
            ),
            (
                Point::new(cx, cy - r),
                Vec2::new(-k, 0.0),
                Vec2::new(k, 0.0),
            ),
        ],
        closed: true,
    }
}

/// An open stroke, as a single-line font letter gives it.
fn stroke(points: &[(f64, f64)]) -> ItemOutline {
    ItemOutline {
        anchors: points
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: false,
    }
}

fn operation(name: &str, kind: OpKind, passes: u64, outlines: Vec<ItemOutline>) -> JobOperation {
    let mut settings = CutterSettings::defaults(&GENERIC_HPGL_CUTTER.profile().values);
    settings.passes = Passes::new(passes).unwrap();
    JobOperation {
        name: name.to_owned(),
        kind,
        settings,
        options: PathOptions::default(),
        items: outlines
            .into_iter()
            .enumerate()
            .map(|(n, outline)| JobItem {
                outlines: vec![outline],
                stacking: u32::try_from(n).unwrap(),
                design: u32::try_from(n).unwrap(),
            })
            .collect(),
        material: None,
    }
}

fn cut_draw() -> Vec<JobOperation> {
    vec![
        operation(
            "Draw 1",
            OpKind::Draw,
            1,
            vec![stroke(&[(40.0, 40.0), (60.0, 80.0), (80.0, 40.0)])],
        ),
        operation(
            "Cut 1",
            OpKind::Cut,
            1,
            vec![square(30.0, 30.0, 60.0), circle(200.0, 200.0, 25.0)],
        ),
    ]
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

/// The Design Space SVG of `job` on `sheet` for the Cricut Maker 3.
fn write_svg(job: &curvyo_cutter_core::CutterJob, sheet: DocumentSize) -> String {
    writers::design_space(job, sheet, &CRICUT_MAKER_3.profile().values)
}

/// The Design Space sheet of the Cricut Maker 3's work area `index`: its 12 in mat.
fn maker_sheet(index: usize) -> DocumentSize {
    design_space_sheet(CRICUT_MAKER_3.profile().values.page_size_of(index))
}

#[test]
fn design_space_svg_of_cut_and_draw_on_the_12x12_mat() {
    let svg = write_svg(&build_job(&cut_draw()), maker_sheet(0));
    check(
        "cutter_mat12_cut_draw.svg",
        include_str!("fixtures/cutter_mat12_cut_draw.svg"),
        &svg,
    );
    assert!(svg.contains("width=\"12in\" height=\"12in\" viewBox=\"0 0 304.800 304.800\""));
}

#[test]
fn design_space_svg_of_two_cuts_on_the_12x24_mat() {
    let ops = vec![
        operation("Cut", OpKind::Cut, 1, vec![square(10.0, 400.0, 100.0)]),
        operation("Cut", OpKind::Cut, 3, vec![circle(150.0, 150.0, 40.0)]),
    ];
    let svg = write_svg(&build_job(&ops), maker_sheet(1));
    check(
        "cutter_mat24_cut.svg",
        include_str!("fixtures/cutter_mat24_cut.svg"),
        &svg,
    );
    assert!(svg.contains("id=\"Cut-2\""), "unique group ids");
    assert_eq!(
        svg.matches("<path ").count(),
        2,
        "passes are not repeated in SVG"
    );
}

fn hpgl_page() -> DocumentSize {
    DocumentSize::from_mm(600.0, 1000.0)
}

#[test]
fn hpgl_of_a_50_mm_square_at_the_origin() {
    let values = GENERIC_HPGL_CUTTER.profile().values;
    let ops = vec![operation(
        "Cut 1",
        OpKind::Cut,
        1,
        vec![square(0.0, 950.0, 50.0)],
    )];
    let plt = writers::hpgl(&build_job(&ops), hpgl_page(), &values);
    check(
        "cutter_hpgl_square.plt",
        include_str!("fixtures/cutter_hpgl_square.plt"),
        &plt,
    );
    assert!(plt.starts_with("IN;\nVS20;\nFS32;\n"), "{plt}");
    assert!(plt.contains("2000,2000"));
    assert!(plt.ends_with("PU;\nSP0;\n"));
}

#[test]
fn hpgl_passes_two_doubles_the_pen_down_runs() {
    let values = GENERIC_HPGL_CUTTER.profile().values;
    let ops = |passes| {
        vec![operation(
            "Cut 1",
            OpKind::Cut,
            passes,
            vec![square(0.0, 950.0, 50.0)],
        )]
    };
    let one = writers::hpgl(&build_job(&ops(1)), hpgl_page(), &values);
    let two = writers::hpgl(&build_job(&ops(2)), hpgl_page(), &values);
    let pd = |text: &str| text.lines().filter(|l| l.starts_with("PD")).count();
    assert_eq!(pd(&two), 2 * pd(&one), "criterion 14");
    let runs: Vec<&str> = two.lines().filter(|l| l.starts_with("PD")).collect();
    assert_eq!(runs[0], runs[1], "each pass on the same points");
}

#[test]
fn hpgl_of_cut_and_draw() {
    let values = GENERIC_HPGL_CUTTER.profile().values;
    let plt = writers::hpgl(&build_job(&cut_draw()), hpgl_page(), &values);
    check(
        "cutter_hpgl_cut_draw.plt",
        include_str!("fixtures/cutter_hpgl_cut_draw.plt"),
        &plt,
    );
}

#[test]
fn two_exports_of_an_unchanged_job_are_byte_identical() {
    let a = write_svg(&build_job(&cut_draw()), maker_sheet(0));
    let b = write_svg(&build_job(&cut_draw()), maker_sheet(0));
    assert_eq!(a, b, "criterion 16");
}

#[test]
fn consecutive_equal_points_after_rounding_are_dropped() {
    let values = GENERIC_HPGL_CUTTER.profile().values;
    // 10 µm steps round onto the same plotter unit (25 µm).
    let ops = vec![operation(
        "Draw 1",
        OpKind::Draw,
        1,
        vec![stroke(&[(0.0, 0.0), (0.01, 0.0), (0.02, 0.0), (10.0, 0.0)])],
    )];
    let plt = writers::hpgl(&build_job(&ops), hpgl_page(), &values);
    let pd: Vec<&str> = plt.lines().filter(|l| l.starts_with("PD")).collect();
    assert_eq!(pd, ["PD1,40000,400,40000;"], "{plt}");
}

/// Score 1 on an open line, Perforate 1 on a 40 mm square and Cut 1 on a circle (criteria 40, 41).
fn score_perforate() -> Vec<JobOperation> {
    vec![
        operation(
            "Score 1",
            OpKind::Score,
            1,
            vec![stroke(&[(40.0, 150.0), (240.0, 150.0)])],
        ),
        operation(
            "Perforate 1",
            OpKind::Perforate,
            1,
            vec![square(40.0, 40.0, 40.0)],
        ),
        operation("Cut 1", OpKind::Cut, 1, vec![circle(200.0, 220.0, 30.0)]),
    ]
}

#[test]
fn design_space_svg_of_score_perforate_and_cut() {
    let svg = write_svg(&build_job(&score_perforate()), maker_sheet(0));
    check(
        "cutter_mat12_score_perforate.svg",
        include_str!("fixtures/cutter_mat12_score_perforate.svg"),
        &svg,
    );
    assert!(svg.contains("inkscape:label=\"Score 1 - Scoring stylus\""));
    assert!(svg.contains("stroke=\"#17BECF\""), "criterion 40");
    assert!(svg.contains("stroke=\"#E377C2\""));
    assert!(
        svg.contains("stroke=\"#E5352B\""),
        "the Cut keeps the first Cut colour"
    );
    let perforate = svg
        .lines()
        .find(|l| l.contains("<path ") && l.matches(" M ").count() > 0);
    let subpaths = perforate.map_or(0, |l| l.matches('M').count());
    assert_eq!(subpaths, 53, "one path with every dash as its own subpath");
}

#[test]
fn hpgl_of_score_and_perforate() {
    let values = GENERIC_HPGL_CUTTER.profile().values;
    let plt = writers::hpgl(&build_job(&score_perforate()), hpgl_page(), &values);
    check(
        "cutter_hpgl_score_perforate.plt",
        include_str!("fixtures/cutter_hpgl_score_perforate.plt"),
        &plt,
    );
    assert_eq!(
        plt.matches("VS").count(),
        3,
        "each operation sets its speed"
    );
    assert_eq!(plt.matches("SP").count(), 1, "no pen select per operation");
    let pd = plt.lines().filter(|l| l.starts_with("PD")).count();
    assert_eq!(
        pd,
        1 + 53 + 1,
        "every dash its own PU/PD run (criterion 41)"
    );
}

#[test]
fn hpgl_of_a_square_with_blade_offset_and_overcut() {
    let values = GENERIC_HPGL_CUTTER.profile().values;
    let mut ops = vec![operation(
        "Cut 1",
        OpKind::Cut,
        1,
        vec![square(0.0, 950.0, 50.0)],
    )];
    ops[0].options.knife.blade_offset = Hundredths::new(25);
    ops[0].options.knife.overcut = Hundredths::new(100);
    let plt = writers::hpgl(&build_job(&ops), hpgl_page(), &values);
    check(
        "cutter_hpgl_blade_offset.plt",
        include_str!("fixtures/cutter_hpgl_blade_offset.plt"),
        &plt,
    );
}

/// One item of each slice 4 kind and a Rotary Cut, in the Maker 3 bar order (criterion 49).
fn tools2() -> Vec<JobOperation> {
    let mut rotary = operation("Cut 1", OpKind::Cut, 1, vec![square(30.0, 30.0, 40.0)]);
    rotary.options.blade = curvyo_cutter_core::Blade::Rotary;
    let mut foil = operation(
        "Foil 1",
        OpKind::Foil,
        1,
        vec![stroke(&[(40.0, 250.0), (240.0, 250.0)])],
    );
    foil.options.size = curvyo_cutter_core::FoilSize::Bold;
    vec![
        operation(
            "Deboss 1",
            OpKind::Deboss,
            1,
            vec![stroke(&[(40.0, 150.0), (240.0, 150.0)])],
        ),
        operation(
            "Engrave 1",
            OpKind::EngraveLine,
            1,
            vec![stroke(&[(40.0, 200.0), (140.0, 230.0)])],
        ),
        foil,
        rotary,
        operation("Wavy 1", OpKind::Wavy, 1, vec![circle(200.0, 70.0, 30.0)]),
        operation("Cut 2", OpKind::Cut, 1, vec![square(120.0, 30.0, 20.0)]),
    ]
}

#[test]
fn design_space_svg_of_the_slice_4_kinds_and_a_rotary_cut() {
    let svg = write_svg(&build_job(&tools2()), maker_sheet(0));
    check(
        "cutter_mat12_tools2.svg",
        include_str!("fixtures/cutter_mat12_tools2.svg"),
        &svg,
    );
    for label in [
        "Deboss 1 - Debossing tip",
        "Engrave 1 - Engraving tip",
        "Foil 1 - Foil bold",
        "Cut 1 - Rotary blade",
        "Wavy 1 - Wavy blade",
    ] {
        assert!(
            svg.contains(&format!("inkscape:label=\"{label}\"")),
            "{label}"
        );
    }
    assert!(
        svg.contains("inkscape:label=\"Cut 2\""),
        "Fine-point keeps the name"
    );
    for colour in ["#7F7F7F", "#393B79", "#D4AF37", "#BCBD22"] {
        assert!(svg.contains(&format!("stroke=\"{colour}\"")), "{colour}");
    }
    // Criterion 53: the Cut cycle does not move for the new kinds.
    let cut2 = svg.lines().find(|l| l.contains("id=\"Cut_2\"")).unwrap();
    assert!(cut2.contains("stroke=\"#1F6FB4\""), "{cut2}");
}

/// Criterion 60: a Cut linked to "Cardstock" with the setting "Medium Cardstock - 80 lb" is the
/// group "Cut - Medium Cardstock - 80 lb"; the Draw without a material keeps its label.
#[test]
fn c60_a_linked_group_label_gains_the_design_space_setting() {
    let mut ops = cut_draw();
    ops[1].name = "Cut".to_owned();
    ops[1].material = Some("Medium Cardstock - 80 lb".to_owned());
    let svg = write_svg(&build_job(&ops), maker_sheet(0));
    check(
        "cutter_mat12_material.svg",
        include_str!("fixtures/cutter_mat12_material.svg"),
        &svg,
    );
    assert!(svg.contains("inkscape:label=\"Cut - Medium Cardstock - 80 lb\""));
    assert!(svg.contains("inkscape:label=\"Draw 1\""));
}

/// Criteria 59 and 64: a Cut linked to "Vinyl" (Drag knife 40 %, 20 mm/s, 1 pass) with Passes
/// typed to 2 writes `VS2;`, the force of 40 % and each path twice.
#[test]
fn c59_a_linked_cut_writes_its_material_numbers() {
    let mut cut = operation("Cut 1", OpKind::Cut, 2, vec![square(30.0, 30.0, 60.0)]);
    cut.settings.pressure = PressurePct::new(40).unwrap();
    cut.settings.speed = SpeedMmS::new(20).unwrap();
    let profile = GENERIC_HPGL_CUTTER.profile().values;
    let hpgl = writers::hpgl(&build_job(&[cut]), profile.page_size_of(0), &profile);
    check(
        "cutter_hpgl_material.plt",
        include_str!("fixtures/cutter_hpgl_material.plt"),
        &hpgl,
    );
    assert!(hpgl.contains("VS2;"));
    assert!(hpgl.contains(&format!(
        "FS{};",
        profile.force.force_of(PressurePct::new(40).unwrap())
    )));
}

/// Criterion 61: a test cut of 5 cells from 20 to 60 % writes five shapes with forces of 20, 30,
/// 40, 50 and 60 % of the force range.
#[test]
fn c61_a_test_cut_writes_each_cell_at_its_pressure() {
    let profile = GENERIC_HPGL_CUTTER.profile().values;
    let mut first = curvyo_cutter_core::CutterSettings::defaults(&profile);
    first.speed = SpeedMmS::new(20).unwrap();
    let fields = TestCutFields::new(first, "K7Q2M");
    let cells = (0..fields.cells)
        .map(|i| {
            cell_shapes(Point::new(20.0, 20.0), i)
                .into_iter()
                .zip(0u32..)
                .map(|(points, n)| JobItem {
                    outlines: vec![ItemOutline {
                        anchors: points
                            .into_iter()
                            .map(|p| (p, Vec2::ZERO, Vec2::ZERO))
                            .collect(),
                        closed: true,
                    }],
                    stacking: u32::from(i) * 2 + n,
                    design: u32::from(i) * 2 + n,
                })
                .collect()
        })
        .collect();
    let ops = cell_operations("Test cut 1", &fields, cells);
    let hpgl = writers::hpgl(&build_job(&ops), profile.page_size_of(0), &profile);
    check(
        "cutter_hpgl_test_cut.plt",
        include_str!("fixtures/cutter_hpgl_test_cut.plt"),
        &hpgl,
    );
    let forces: Vec<String> = [20, 30, 40, 50, 60]
        .iter()
        .map(|p| {
            format!(
                "FS{};",
                profile.force.force_of(PressurePct::new(*p).unwrap())
            )
        })
        .collect();
    let written: Vec<&str> = hpgl.lines().filter(|l| l.starts_with("FS")).collect();
    assert_eq!(
        written,
        forces.iter().map(String::as_str).collect::<Vec<_>>()
    );
    assert!(fields.marked(TestMark::Best, 2).is_some());
}

/// Slice 5 (bkdk) S5-C3, pinned from main before the writers move: a sheet whose sides have more
/// than three decimals in mm. The header's `viewBox` rounds to `{:.3}`; the inch check takes
/// 304.80001 mm for 12 in (within 1e-6 in) but 100.12345 mm stays millimetres, three places.
#[test]
fn design_space_svg_of_a_sheet_with_more_than_three_decimals() {
    let sheet = DocumentSize::from_mm(304.800_01, 100.123_45);
    let svg = write_svg(&build_job(&cut_draw()), sheet);
    check(
        "cutter_sheet_decimals.svg",
        include_str!("fixtures/cutter_sheet_decimals.svg"),
        &svg,
    );
    assert!(svg.contains("width=\"12in\" height=\"100.123mm\" viewBox=\"0 0 304.800 100.123\""));
}
