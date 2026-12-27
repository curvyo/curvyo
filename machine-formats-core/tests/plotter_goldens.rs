//! `specs/bkdk-canonical-machine-interface` S5-C2, S5-C3: HPGL and GP-GL written from a
//! hand-written `PlotterJob`, byte for byte against `tests/fixtures/plotter/`. The numbers in the
//! fixtures are worked out by hand from the job below (25 µm HPGL units, GP-GL steps of 50 and
//! 100 µm), so the crate's own repository can check them without any Curvyo type.
#![allow(clippy::unwrap_used, missing_docs)]

use std::path::PathBuf;

use machine_formats_core::plotter::{
    CUT_COLOURS, Carriage, Clamp, Cutcutgo, Force, Kind, MAX_LAYER_CHARS, Mm, Origin, Passes,
    PlotterJob, PlotterMachine, PlotterOperation, PlotterPath, PointUm, Size, Speed, SpeedLevel,
    cutcutgo_point, write_cutcutgo, write_design_space, write_dxf, write_gpgl, write_hpgl,
};
use machine_formats_core::units::{Length, MmPerMin};

fn fixture(name: &str) -> String {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plotter");
    std::fs::read_to_string(dir.join(name)).unwrap()
}

fn pt(x: i64, y: i64) -> PointUm {
    PointUm { x, y }
}

fn operation(kind: Kind, paths: Vec<PlotterPath>) -> PlotterOperation {
    PlotterOperation {
        name: "op".to_owned(),
        kind,
        speed: Speed(200),
        level: SpeedLevel(7),
        force: Force(32),
        passes: Passes(2),
        cut_through: false,
        tool: None,
        material: None,
        depth: None,
        carriage: Carriage::One,
        clamp: Clamp::B,
        paths,
    }
}

/// A Cut run twice with a closed square (one repeated point) and a dashed path, then a Draw with
/// a point that rounds onto its neighbour, then an operation with no path.
fn job() -> PlotterJob {
    let square = PlotterPath {
        pieces: vec![vec![
            pt(0, 0),
            pt(10_000, 0),
            pt(10_000, 0),
            pt(10_000, 10_000),
            pt(0, 10_000),
            pt(0, 0),
        ]],
    };
    let dashed = PlotterPath {
        pieces: vec![
            vec![pt(20_000, 5_000), pt(25_000, 5_000)],
            vec![pt(30_000, 5_000), pt(35_000, 5_000)],
        ],
    };
    let mut draw = operation(
        Kind::Draw,
        vec![PlotterPath {
            pieces: vec![vec![
                pt(5_000, 40_000),
                pt(5_012, 40_000),
                pt(15_000, 40_000),
            ]],
        }],
    );
    draw.speed = Speed(25);
    draw.level = SpeedLevel(3);
    draw.force = Force(10);
    draw.passes = Passes(1);
    draw.carriage = Carriage::Two;
    PlotterJob {
        title: "Curvyo CutcutGo job: page".to_owned(),
        size: Size {
            width: Mm(100.0),
            height: Mm(50.0),
        },
        operations: vec![
            operation(Kind::Cut, vec![square, dashed]),
            draw,
            operation(Kind::Cut, Vec::new()),
        ],
    }
}

fn machine(origin: Origin, step: u16) -> PlotterMachine {
    PlotterMachine {
        name: "Machine".to_owned(),
        origin,
        gpgl_step_um: Length(i64::from(step)),
        cutcutgo: Cutcutgo {
            tool_up_um: Length(0),
            tool_down_um: Length(-10_000),
            z_feed: MmPerMin(10),
            left_margin_um: Length(40_000),
            through_um: Length(500),
        },
    }
}

#[test]
fn hpgl_from_the_bottom_left() {
    let text = write_hpgl(&job(), &machine(Origin::BottomLeft, 50));
    assert_eq!(text, fixture("hpgl_bottom_left.plt"));
}

#[test]
fn hpgl_from_the_top_left() {
    let text = write_hpgl(&job(), &machine(Origin::TopLeft, 50));
    assert_eq!(text, fixture("hpgl_top_left.plt"));
}

#[test]
fn gpgl_with_two_carriages_from_the_bottom_left() {
    let text = write_gpgl(&job(), &machine(Origin::BottomLeft, 50));
    assert_eq!(text, fixture("gpgl_two_carriages.gpgl"));
}

#[test]
fn gpgl_on_a_graphtec_step_from_the_top_left() {
    let mut cut = operation(
        Kind::Cut,
        vec![PlotterPath {
            pieces: vec![vec![
                pt(0, 0),
                pt(10_000, 0),
                pt(10_000, 10_000),
                pt(0, 10_000),
            ]],
        }],
    );
    cut.level = SpeedLevel(10);
    cut.force = Force(20);
    cut.passes = Passes(1);
    let job = PlotterJob {
        title: "Curvyo CutcutGo job: page".to_owned(),
        size: Size {
            width: Mm(100.0),
            height: Mm(50.0),
        },
        operations: vec![cut],
    };
    let text = write_gpgl(&job, &machine(Origin::TopLeft, 100));
    assert_eq!(text, fixture("gpgl_graphtec_one.gpgl"));
}

/// S5-C3: a Draw in clamp A, a Cut through run twice in clamp B (0.5 mm deeper, a point off the
/// whole millimetre) and an empty operation that is skipped, with the 40 mm Left margin.
#[test]
fn cutcutgo_of_a_draw_and_a_cut_through() {
    let mut draw = operation(
        Kind::Draw,
        vec![PlotterPath {
            pieces: vec![vec![pt(40_000, 40_000), pt(60_000, 80_000)]],
        }],
    );
    draw.name = "Draw 1".to_owned();
    draw.speed = Speed(25);
    draw.passes = Passes(1);
    draw.clamp = Clamp::A;
    let mut cut = operation(
        Kind::Cut,
        vec![PlotterPath {
            pieces: vec![vec![pt(1_234, 5_678), pt(2_000, 5_678)]],
        }],
    );
    cut.name = "Cut 1".to_owned();
    cut.speed = Speed(25);
    cut.cut_through = true;
    let empty = operation(Kind::Cut, Vec::new());
    let mut job = job();
    job.operations = vec![draw, cut, empty];
    let machine = machine(Origin::TopLeft, 50);
    assert_eq!(
        write_cutcutgo(&job, &machine),
        fixture("cutcutgo_draw_and_cut_through.nc")
    );
    assert_eq!(cutcutgo_point(pt(1_234, 5_678), &machine), (41_234, -5_678));
}

/// An operation named `name` of `kind` with one open path of two points at `y`.
fn line_operation(name: &str, kind: Kind, y: i64) -> PlotterOperation {
    let mut op = operation(
        kind,
        vec![PlotterPath {
            pieces: vec![vec![pt(1_000, y), pt(21_500, y)]],
        }],
    );
    name.clone_into(&mut op.name);
    op
}

/// With `UPDATE_GOLDEN=1` the file is written first; review the diff.
fn check(name: &str, actual: &str) {
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plotter");
        std::fs::write(dir.join(name), actual).unwrap();
    }
    assert_eq!(actual, fixture(name), "{name} differs from its golden");
}

/// S5-C3: DXF layers named after the operations (cleaned, cut at `MAX_LAYER_CHARS`, made unique
/// ignoring case), colours 1, 6 and 7 by kind, a closed path flagged closed without its repeated
/// point, a dash each its own open polyline, an operation with no path left out, Y up from the
/// bottom, CRLF.
#[test]
fn dxf_layers_colours_and_polylines() {
    let long = "L".repeat(MAX_LAYER_CHARS + 9);
    let mut job = job();
    job.operations = vec![
        line_operation("Cut 1", Kind::Cut, 5_000),
        line_operation("cut 1", Kind::Cut, 6_000),
        line_operation(&long, Kind::Draw, 7_000),
        line_operation("Perf", Kind::Perforate, 8_000),
        line_operation("Empty", Kind::Cut, 9_000),
    ];
    job.operations[3].paths[0].pieces = vec![
        vec![pt(0, 0), pt(2_000, 0)],
        vec![pt(4_000, 0), pt(6_000, 0)],
    ];
    job.operations[4].paths.clear();
    let square = vec![pt(0, 0), pt(10_000, 0), pt(10_000, 10_000), pt(0, 0)];
    job.operations[0].paths.push(PlotterPath {
        pieces: vec![square],
    });
    let text = write_dxf(&job);
    check("dxf_layers.dxf", &text);
    assert!(text.contains("\r\nCut_1\r\n") && text.contains("\r\ncut_1_2\r\n"));
    assert!(text.contains(&format!("\r\n{}\r\n", "L".repeat(MAX_LAYER_CHARS))));
    assert!(!text.contains("Empty") && !text.contains("-0.000"));
    assert_eq!(
        text.matches("POLYLINE").count(),
        6,
        "each path and dash once"
    );
}

/// S5-C3: the Design Space SVG groups: ids made unique, the label with the tool, the material
/// and Cut through, the Cut groups on the `CUT_COLOURS` cycle and Draw black, an operation with no
/// path left out, sides in whole inches or mm.
#[test]
fn design_space_groups_labels_and_colours() {
    let mut job = job();
    job.size = Size {
        width: Mm(304.8),
        height: Mm(100.5),
    };
    let mut deep = line_operation("Cut 1", Kind::Cut, 5_000);
    deep.tool = Some("Deep-point blade".to_owned());
    deep.material = Some("Medium Cardstock".to_owned());
    deep.cut_through = true;
    deep.depth = Some("Cut through".to_owned());
    let mut score = line_operation("Score & \"fold\"", Kind::Score, 6_000);
    score.tool = Some("Scoring stylus".to_owned());
    score.material = Some(String::new());
    let mut empty = line_operation("Empty", Kind::Cut, 9_000);
    empty.paths.clear();
    job.operations = vec![
        deep,
        line_operation("Cut 1", Kind::Cut, 7_000),
        score,
        line_operation("Pen", Kind::Draw, 8_000),
        empty,
    ];
    let text = write_design_space(&job);
    check("design_space.svg", &text);
    assert!(text.contains("width=\"12in\" height=\"100.500mm\" viewBox=\"0 0 304.800 100.500\""));
    assert!(
        text.contains(
            "inkscape:label=\"Cut 1 - Deep-point blade - Medium Cardstock - Cut through\""
        )
    );
    assert!(text.contains("id=\"Cut_1-2\""));
    assert!(text.contains("inkscape:label=\"Score &amp; &quot;fold&quot; - Scoring stylus\""));
    assert!(text.contains(&format!("stroke=\"{}\"", CUT_COLOURS[0])));
    assert!(text.contains(&format!("stroke=\"{}\"", CUT_COLOURS[1])));
    assert!(text.contains("stroke=\"#000000\""));
    assert!(!text.contains("Empty"));
}

/// The depth word of a label is the caller's: a Cut through with no word writes none (the
/// writer holds no label text of its own), and the word the caller gives is written as given.
#[test]
fn the_design_space_depth_word_is_the_callers() {
    let mut job = job();
    let mut cut = line_operation("Cut 1", Kind::Cut, 7_000);
    cut.cut_through = true;
    job.operations = vec![cut.clone()];
    assert!(write_design_space(&job).contains("inkscape:label=\"Cut 1\""));
    cut.depth = Some("Zorp depth".to_owned());
    job.operations = vec![cut];
    assert!(write_design_space(&job).contains("inkscape:label=\"Cut 1 - Zorp depth\""));
}
