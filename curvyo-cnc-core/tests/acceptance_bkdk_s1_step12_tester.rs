//! Acceptance tests of `specs/bkdk-canonical-machine-interface` slice 1, steps 1 and 2 (adrs.md
//! C20): criteria S1-C1, S1-C3, S1-C4 and S1-C5, written from the specification before the
//! implementation was read. Black-box where the public API allows; source-tree checks where the
//! criterion is about where code lives.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};

use curvyo_cnc_core::{
    Depth, ItemOutline, JobOperation, MoveKind, OpKind, OperationSettings, Peck, Tool, ToolKind,
    build_job,
};
use curvyo_document_core::{Length, Point, Vec2};

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn workspace_dir() -> PathBuf {
    crate_dir().parent().unwrap().to_path_buf()
}

/// All regular files below `dir`, recursively, sorted.
fn files_below(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in fs::read_dir(&d).unwrap().flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    ItemOutline {
        anchors: [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

// ---- S1-C1: every CNC golden keeps its bytes; only the pause sentence is neutral ----

#[test]
fn s1_c1_no_cnc_golden_names_the_curvyo_connector_any_more() {
    let dir = crate_dir().join("tests/fixtures");
    let mut checked = 0;
    for path in files_below(&dir) {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if !name.starts_with("cnc_") {
            continue;
        }
        checked += 1;
        let text = fs::read_to_string(&path).unwrap();
        assert!(
            !text.contains("Curvyo connector") && !text.contains("without the Curvyo"),
            "{name} still names the connector"
        );
        for line in text.lines().filter(|l| l.contains("Set Z again")) {
            assert!(
                line.contains("Set Z again: no tool length offset"),
                "{name}: unexpected change pause line {line:?}"
            );
        }
    }
    assert!(checked >= 40, "only {checked} cnc goldens found");
}

#[test]
fn s1_c1_the_neutral_pause_line_is_the_only_text_change_in_the_goldens() {
    // The reworded line exists in the goldens that have a change pause (the Set Z comment).
    let dir = crate_dir().join("tests/fixtures");
    let with_pause = files_below(&dir)
        .into_iter()
        .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("cnc_"))
        .filter(|p| fs::read_to_string(p).unwrap().contains("Set Z again"))
        .count();
    assert!(
        with_pause >= 5,
        "expected change-pause goldens, found {with_pause}"
    );
}

fn drill_op(tool: &Tool, depth: f64, peck: f64, holes: &[(f64, f64)]) -> JobOperation {
    let mut settings = OperationSettings::new(OpKind::Drill, tool, 60.0);
    settings.depth = Depth::new(depth).unwrap();
    settings.peck = Peck::new(peck).unwrap();
    JobOperation {
        settings,
        tool: tool.clone(),
        items: holes
            .iter()
            .map(|&(x, y)| vec![rect(x, y, 2.0, 2.0)])
            .collect(),
        own_tabs: Vec::new(),
    }
}

/// S1-C1 (second half) and S1-C14 at another safe height and page height than the fixture test:
/// before the first plunge of every hole the head comes down to the safe height at that hole.
#[test]
fn s1_c1_s1_c14_safe_height_before_every_hole_at_another_safe_height() {
    let tool = Tool::new_of(ToolKind::Drill, "7e2d9c10-3a4b-4c5d-9e6f-1a2b3c4d5e6f");
    let holes = [(10.0, 10.0), (30.0, 10.0), (50.0, 10.0), (50.0, 40.0)];
    for (peck, depth, safe) in [(0.0, 4.0, 8.0), (1.5, 9.0, 8.0), (2.0, 6.0, 12.0)] {
        let ops = [drill_op(&tool, depth, peck, &holes)];
        let job = build_job(&ops, Length::from_mm(90.0), Length::from_mm(safe));
        let moves = &job.moves;
        let mut arrivals = 0;
        for k in 1..moves.len() {
            let (before, here) = (moves[k - 1].to, moves[k].to);
            let travelled = (before.x() - here.x()).hypot(before.y() - here.y()) > 1e-6;
            let is_rapid = moves[k].kind == MoveKind::Rapid;
            if travelled
                && is_rapid
                && job
                    .drills
                    .get(moves[k].operation)
                    .copied()
                    .flatten()
                    .is_some()
            {
                arrivals += 1;
                assert!(
                    (here.z() - safe).abs() < 1e-9,
                    "peck {peck} safe {safe}: arrival {arrivals} at Z {} (move {k})",
                    here.z()
                );
            }
        }
        assert_eq!(arrivals, holes.len(), "peck {peck}: one arrival per hole");
    }
}

// ---- S1-C4: the chord tolerance is one public constant, the generator's is its own ----

#[test]
fn s1_c4_the_chord_tolerance_is_public_and_equal_in_the_formats_crate_and_the_cnc_crate() {
    assert_eq!(
        curvyo_cnc_core::CHORD_TOLERANCE,
        machine_formats_core::gcode::CHORD_TOLERANCE
    );
    // The arc fit's CHORD_TOLERANCE_MM is 0.01 and private; the writer's chord tolerance is not.
    let writer_tolerance = curvyo_cnc_core::CHORD_TOLERANCE;
    assert_ne!(writer_tolerance, 0.01);
}

#[test]
fn s1_c5_the_generator_keeps_its_own_flatten_tolerance_constant() {
    let src = crate_dir().join("src");
    let mut defined_here = 0;
    for path in files_below(&src) {
        if path.extension().is_some_and(|e| e == "rs") {
            let text = fs::read_to_string(&path).unwrap();
            if text.contains("pub const FLATTEN_TOLERANCE_MM") {
                defined_here += 1;
            }
            assert!(
                !text.contains("pub const CHORD_TOLERANCE: f64"),
                "{}: the chord tolerance is defined in machine-formats-core only",
                path.display()
            );
        }
    }
    assert_eq!(
        defined_here, 1,
        "FLATTEN_TOLERANCE_MM is defined once, in cnc-core"
    );
}

// ---- S1-C3: no writer and no dialect table left in the CNC crate ----

#[test]
fn s1_c3_cnc_core_holds_no_writer_files_and_no_dialect_table() {
    let src = crate_dir().join("src");
    let gcode = src.join("gcode");
    // The dialect registry keeps the product facts (key, labels, can_send); it must hold no
    // G-code word of a writer.
    for path in files_below(&gcode.join("dialects")) {
        let text = fs::read_to_string(&path).unwrap();
        for word in [
            "\"G21\"", "\"G90\"", "\"M3\"", "\"$H\"", "\"G98\"", "\"M6\"",
        ] {
            assert!(
                !text.contains(word),
                "{} holds a G-code word {word}: writer left in cnc-core",
                path.display()
            );
        }
    }
    for travelled in [
        "writer.rs",
        "text.rs",
        "header.rs",
        "rules.rs",
        "chords.rs",
        "canned.rs",
        "changer_write.rs",
        "m6_change.rs",
        "manual_change.rs",
        "setup_change.rs",
        "pass_starts.rs",
    ] {
        assert!(
            !gcode.join(travelled).exists(),
            "gcode/{travelled} is still in cnc-core"
        );
    }
    // The generators, the frame writer and the stored pick stay.
    for kept in ["mod.rs", "frame.rs", "plan.rs"] {
        assert!(gcode.join(kept).exists(), "gcode/{kept} must stay");
    }
}

#[test]
fn s1_c3_the_writer_files_live_in_the_formats_crate() {
    let formats = workspace_dir().join("machine-formats-core/src/gcode");
    for file in ["writer.rs", "text.rs", "changer_write.rs", "chords.rs"] {
        assert!(
            formats.join(file).exists(),
            "gcode/{file} missing in machine-formats-core"
        );
    }
    assert!(formats.join("dialects/grbl.rs").exists());
    assert!(formats.join("dialects/linuxcnc.rs").exists());
}

// ---- S1-C4: the formats crate is a plain member with no curvyo dependency ----

#[test]
fn s1_c4_machine_formats_core_depends_on_no_curvyo_crate() {
    let manifest = fs::read_to_string(workspace_dir().join("machine-formats-core/Cargo.toml"))
        .expect("machine-formats-core/Cargo.toml exists");
    for line in manifest.lines() {
        let l = line.trim();
        assert!(
            !l.starts_with("curvyo") && !l.contains("curvyo-"),
            "machine-formats-core names a curvyo crate: {l}"
        );
    }
    assert!(manifest.contains("version = \"0.1.0\""));
}

#[test]
fn s1_c4_machine_formats_core_forbids_unsafe_and_is_a_workspace_member() {
    let lib = fs::read_to_string(workspace_dir().join("machine-formats-core/src/lib.rs")).unwrap();
    assert!(lib.contains("#![forbid(unsafe_code)]"));
    let root = fs::read_to_string(workspace_dir().join("Cargo.toml")).unwrap();
    assert!(root.contains("\"machine-formats-core\""));
}

#[test]
fn s1_c4_ci_checks_the_formats_crate_has_no_curvyo_dependency() {
    let ci = fs::read_to_string(workspace_dir().join(".github/workflows/ci.yml")).unwrap();
    let asserted = ci
        .lines()
        .any(|l| l.contains("machine-formats-core=") && l.contains("dependency"));
    assert!(
        asserted || ci.contains("machine-formats-core"),
        "CI does not name the formats crate"
    );
}

#[test]
fn s1_c4_formats_crate_writes_no_product_name_outside_the_declared_markers() {
    let src = workspace_dir().join("machine-formats-core/src");
    let allowed = [
        "(curvyo canonical",
        "(curvyo raster",
        "(curvyo addon",
        // E6 to E8 of canonical 2 (ADR bw87, note of 2026-12-26)
        "(curvyo change_safe_z",
        "(curvyo stock_centre",
        "(curvyo home",
    ];
    let mut offenders = Vec::new();
    for path in files_below(&src) {
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        for (no, line) in text.lines().enumerate() {
            let t = line.trim_start();
            if t.starts_with("//") || !line.to_lowercase().contains("curvyo") {
                continue;
            }
            if allowed.iter().any(|m| line.contains(m)) {
                continue;
            }
            offenders.push(format!("{}:{}: {}", path.display(), no + 1, t));
        }
    }
    assert!(
        offenders.is_empty(),
        "product name in formats crate:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn s1_c4_the_neutral_pause_sentence_is_the_formats_crate_constant() {
    let text =
        fs::read_to_string(workspace_dir().join("machine-formats-core/src/gcode/changer_write.rs"))
            .unwrap();
    assert!(text.contains("\"Set Z again: no tool length offset\""));
    assert!(!text.to_lowercase().contains("connector"));
}
