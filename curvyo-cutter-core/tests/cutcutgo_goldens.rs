//! The `CutcutGo` goldens of `specs/0159-cutting-plotter` criteria 86 and 87 (`adrs.md` PL28):
//! fixed jobs on the Cricut Maker (`CutcutGo`) written to `tests/fixtures/cutter_cutcutgo_*.nc`,
//! checked by the connector's line check and run on the pure virtual GRBL of
//! `curvyo-connector-core` with the Cricut's soft limits, its traced positions equal to the job's
//! moves within 0.001 mm. `CURVYO_UPDATE_GOLDEN=1` rewrites the files natively (run it with
//! `--test cutcutgo_goldens` only); review the diff.

#![allow(
    clippy::unwrap_used,
    clippy::missing_panics_doc,
    clippy::cast_precision_loss,
    missing_docs
)]

use curvyo_connector_core::gcode_line::{prepare, strip};
use curvyo_connector_core::virtual_grbl::{GrblSettings, VirtualGrbl};
use curvyo_cutter_core::{
    CRICUT_MAKER_CUTCUTGO, CutterJob, CutterSettings, CutterValues, Hundredths, ItemOutline,
    JobItem, JobOperation, MoveKind, OpKind, PathOptions, build_job, plotter_job, plotter_machine,
};
use curvyo_document_core::{Point, Vec2};
use machine_formats_core::gcode::MAX_LINE;
use machine_formats_core::plotter::{PointUm, cutcutgo_point, write_cutcutgo as write};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// The file of `job` written as the app does, through the builder's conversion.
fn write_cutcutgo(job: &CutterJob, name: &str, values: &CutterValues) -> String {
    let size = values.page_size();
    write(
        &plotter_job(job, values, size, name),
        &plotter_machine(values),
    )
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

fn square(x: f64, y: f64, size: f64) -> ItemOutline {
    ItemOutline {
        closed: true,
        ..stroke(&[(x, y), (x + size, y), (x + size, y + size), (x, y + size)])
    }
}

fn operation(kind: OpKind, outline: ItemOutline) -> JobOperation {
    let values = CRICUT_MAKER_CUTCUTGO.profile().values;
    JobOperation {
        name: format!("{kind:?} 1"),
        kind,
        settings: CutterSettings::defaults(&values),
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

/// The virtual GRBL with the Cricut's settings (criterion 87): homing on so soft limits may be
/// on, X travel the work area plus the Left margin, Y the work area, Z 10 mm, laser mode off,
/// unlocked, the work origin at the soft-limit box's corner (X the box's far end, Y and Z 0).
fn cricut_grbl(values: &CutterValues) -> (VirtualGrbl, f64) {
    let page = values.page_size();
    let x_travel = page.width.as_mm() + values.cutcutgo.left_margin_mm();
    let mut settings = GrblSettings::default();
    for (n, v) in [
        (22, "1".to_owned()),
        (20, "1".to_owned()),
        (130, format!("{x_travel:.3}")),
        (131, format!("{:.3}", page.height.as_mm())),
        (132, "10".to_owned()),
        (32, "0".to_owned()),
    ] {
        settings.set(n, &v).unwrap();
    }
    let mut g = VirtualGrbl::new(settings);
    g.take_output();
    for line in ["$X".to_owned(), format!("G10 L2 P1 X-{x_travel:.3} Y0 Z0")] {
        let replies = stream(&mut g, &line);
        assert_eq!(replies, ["ok"], "{line}");
    }
    g.executed.clear();
    (g, x_travel)
}

/// Streams `job` with character counting, as the connector does; the replies.
fn stream(g: &mut VirtualGrbl, job: &str) -> Vec<String> {
    const RX: usize = 128;
    let lines: Vec<String> = job.lines().map(strip).collect();
    let mut in_flight = std::collections::VecDeque::new();
    let (mut next, mut replies, mut pending) = (0, Vec::new(), String::new());
    for _ in 0..10_000_000 {
        while next < lines.len() && in_flight.iter().sum::<usize>() + lines[next].len() < RX {
            g.receive(format!("{}\n", lines[next]).as_bytes());
            in_flight.push_back(lines[next].len() + 1);
            next += 1;
        }
        pending += &String::from_utf8_lossy(&g.advance(0.05));
        while let Some(at) = pending.find("\r\n") {
            let line: String = pending.drain(..at + 2).collect();
            let line = line.trim_end().to_owned();
            if line == "ok" || line.starts_with("error:") || line.starts_with("ALARM") {
                in_flight.pop_front();
                replies.push(line);
            }
        }
        if next == lines.len() && in_flight.is_empty() && !g.moving() {
            break;
        }
    }
    replies
}

/// Criteria 86, 87: every line keeps the connector's rule; the virtual GRBL runs the file without
/// an error, and its traced XY positions, back in the file's frame, are the job's moves (each
/// move's end, travel and lifts included, then the return to X0 Y0) within 0.001 mm.
fn runs_on_the_virtual_grbl(text: &str, job: &CutterJob, values: &CutterValues) {
    assert!(prepare(text).is_ok());
    assert!(text.lines().all(|l| l.len() <= MAX_LINE));
    let (mut g, x_travel) = cricut_grbl(values);
    let replies = stream(&mut g, text);
    assert!(replies.iter().all(|r| r == "ok"), "{replies:?}");
    assert!(g.faults.is_empty() && !g.alarmed(), "{:?}", g.faults);
    let mut traced: Vec<(f64, f64)> = Vec::new();
    for e in &g.executed {
        let p = (e.target[0] + x_travel, e.target[1]);
        if traced.last() != Some(&p) {
            traced.push(p);
        }
    }
    let mut want: Vec<(f64, f64)> = Vec::new();
    for m in job.moves() {
        if m.kind == MoveKind::Travel && m.from == m.to {
            continue;
        }
        let (x, y) = cutcutgo_point(
            PointUm {
                x: m.to.x,
                y: m.to.y,
            },
            &plotter_machine(values),
        );
        let p = (x as f64 / 1000.0, y as f64 / 1000.0);
        if want.last() != Some(&p) {
            want.push(p);
        }
    }
    want.push((0.0, 0.0));
    assert_eq!(traced.len(), want.len());
    for (t, w) in traced.iter().zip(&want) {
        assert!(
            (t.0 - w.0).abs() <= 0.001 && (t.1 - w.1).abs() <= 0.001,
            "{t:?} {w:?}"
        );
    }
}

/// Criteria 85 to 87: a Draw in clamp A (`T0`) and a Cut in clamp B (`T1`) with Blade offset.
#[test]
fn c87_cutcutgo_of_a_draw_in_clamp_a_and_a_cut_in_clamp_b() {
    let values = CRICUT_MAKER_CUTCUTGO.profile().values;
    let mut cut = operation(OpKind::Cut, square(30.0, 30.0, 60.0));
    cut.options.knife.blade_offset = Hundredths::new(25);
    let job = build_job(&[
        operation(
            OpKind::Draw,
            stroke(&[(40.0, 40.0), (60.0, 80.0), (80.0, 40.0)]),
        ),
        cut,
    ]);
    let nc = write_cutcutgo(&job, "cut draw", &values);
    check(
        "cutter_cutcutgo_cut_draw.nc",
        include_str!("fixtures/cutter_cutcutgo_cut_draw.nc"),
        &nc,
    );
    assert_eq!(
        write_cutcutgo(&job, "cut draw", &values),
        nc,
        "byte-identical"
    );
    let lines: Vec<&str> = nc.lines().collect();
    assert_eq!(lines[2..4], ["G21 G90", "G1 Z0 F10"]);
    let t0 = lines.iter().position(|l| *l == "T0").unwrap();
    let t1 = lines.iter().position(|l| *l == "T1").unwrap();
    assert!(t0 < t1, "Draw in clamp A first");
    // The Draw's start 40 mm right of the corner plus the 40 mm margin, 40 mm down.
    assert_eq!(
        lines[t0 + 1..t0 + 4],
        ["G0 X80 Y-40", "G1 Z-10 F10", "G1 X100 Y-80 F1500"]
    );
    assert_eq!(lines[lines.len() - 2..], ["G0 X0 Y0", "M30"]);
    assert!(
        nc.lines()
            .all(|l| !l.starts_with("G2 ") && !l.starts_with("G3 ")),
        "no arcs"
    );
    runs_on_the_virtual_grbl(&nc, &job, &values);
}

/// Criteria 41, 84, 86, 87: every Perforate dash is a lowered piece of its own, two passes, on an
/// own copy whose Z feed is 600 mm/min and Left margin 30 mm (the fields are written as set).
#[test]
fn c87_cutcutgo_of_a_perforated_line() {
    let mut values = CRICUT_MAKER_CUTCUTGO.profile().values;
    values.cutcutgo = curvyo_cutter_core::CutcutgoSettings::new(0.0, -10.0, 600, 30.0).unwrap();
    let mut perforate = operation(OpKind::Perforate, stroke(&[(20.0, 20.0), (40.0, 20.0)]));
    perforate.settings.passes = curvyo_cutter_core::Passes::new(2).unwrap();
    let job = build_job(&[perforate]);
    let nc = write_cutcutgo(&job, "perforate", &values);
    check(
        "cutter_cutcutgo_perforate.nc",
        include_str!("fixtures/cutter_cutcutgo_perforate.nc"),
        &nc,
    );
    let downs = nc.lines().filter(|l| l.starts_with("G1 Z-10")).count();
    let dashes: usize = job.operations[0].paths.iter().map(|p| p.pieces.len()).sum();
    assert_eq!(downs, 2 * dashes, "every dash in both passes");
    assert!(nc.lines().any(|l| l == "T1"));
    assert!(nc.contains("G1 Z-10 F600\n") && nc.contains("G0 X50 Y-20\n"));
    runs_on_the_virtual_grbl(&nc, &job, &values);
}

/// Slice 5 (bkdk) S5-C3, pinned from main before the writer moves: a Cut through lowers Tool down
/// Z by 0.5 mm (criterion 108), written next to a Kiss cut of the same job.
#[test]
fn c108_cutcutgo_of_a_cut_through() {
    let values = CRICUT_MAKER_CUTCUTGO.profile().values;
    let mut through = operation(OpKind::Cut, square(30.0, 30.0, 40.0));
    through.options.depth = through
        .options
        .depth
        .edit(curvyo_cutter_core::KEY_DEPTH, "through")
        .unwrap()
        .unwrap();
    let job = build_job(&[through, operation(OpKind::Cut, square(80.0, 30.0, 40.0))]);
    let nc = write_cutcutgo(&job, "cut through", &values);
    check(
        "cutter_cutcutgo_cut_through.nc",
        include_str!("fixtures/cutter_cutcutgo_cut_through.nc"),
        &nc,
    );
    assert!(nc.lines().any(|l| l == "G1 Z-10.5 F10"), "{nc}");
    // Not run on the virtual GRBL: its Z travel ($132 = 10) stops short of the 0.5 mm deeper
    // cut, as main behaves today (noted in the plan, not changed by a move).
}
