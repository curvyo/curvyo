//! Acceptance tests of `specs/bkdk-canonical-machine-interface` slice 1, steps 1 and 2 (adrs.md
//! C20), laser side: S1-C2 (the laser goldens keep their bytes, the frame stays in Curvyo) and
//! S1-C3 (no laser writer left in the laser crate). Written from the specification before the
//! implementation was read.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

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

#[test]
fn s1_c2_the_grbl_addon_and_program_line_goldens_exist_and_are_not_renamed() {
    let out = crate_dir().join("tests/fixtures/output");
    for sub in ["grbl", "addons", "program_lines"] {
        let files: Vec<_> = files_below(&out.join(sub));
        assert!(!files.is_empty(), "output/{sub} has no goldens");
    }
    assert!(
        out.join("grbl/laser_power_ramp.nc").exists()
            || out.join("laser_power_ramp.nc").exists()
            || crate_dir()
                .join("tests/fixtures/output/laser_power_ramp.nc")
                .exists()
    );
}

#[test]
fn s1_c2_no_laser_golden_names_the_curvyo_connector() {
    let out = crate_dir().join("tests/fixtures/output");
    for path in files_below(&out) {
        let text = fs::read_to_string(&path).unwrap_or_default();
        assert!(
            !text.contains("Curvyo connector"),
            "{} names the connector",
            path.display()
        );
    }
}

#[test]
fn s1_c2_the_frame_writer_and_its_goldens_stay_in_curvyo() {
    // The frame fixtures are not part of S1-C2: their writers stay in Curvyo until 1n95 slice D.
    let frame = crate_dir().join("tests/fixtures/output/grbl_frame");
    assert!(
        !files_below(&frame).is_empty(),
        "grbl_frame goldens are gone"
    );
    assert!(
        crate_dir().join("src/job_write_frame.rs").exists(),
        "the frame writer must stay"
    );
}

#[test]
fn s1_c3_laser_core_holds_no_grbl_or_addon_writer_any_more() {
    // The entry point (`job_write.rs`) and the air decision (`job_write_addon.rs`) may stay as
    // glue; no line of GRBL or add-on text may be written here any more.
    let src = crate_dir().join("src");
    let mut hits = Vec::new();
    for path in files_below(&src) {
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        // The ramp, the ticks and the frame stay in Curvyo (plan step 2, S1-C2 note).
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let test_file = name.contains("tests") || path.to_string_lossy().contains("/tests/");
        if test_file
            || [
                "job_write_frame.rs",
                "job_write_ramp.rs",
                "job_write_ticks.rs",
            ]
            .contains(&name.as_str())
        {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        for line in text.lines() {
            if line.starts_with("#[cfg(test)]") {
                break;
            }
            let t = line.trim_start();
            if t.starts_with("//") {
                continue;
            }
            for word in [
                "\"G21",
                "\"G90",
                "\"$H",
                "\"M67",
                "\"G4 P0",
                "\"(curvyo addon",
            ] {
                if t.contains(word) {
                    hits.push(format!("{}: {}", path.display(), t));
                }
            }
        }
    }
    assert!(
        hits.is_empty(),
        "laser-core writes output text:\n{}",
        hits.join("\n")
    );
}

#[test]
fn s1_c3_laser_core_keeps_ramp_ticks_and_frame() {
    let src = crate_dir().join("src");
    let names: Vec<String> = files_below(&src)
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert!(names.iter().any(|n| n.contains("ramp")), "no ramp module");
    assert!(names.iter().any(|n| n.contains("tick")), "no ticks module");
    assert!(
        names.iter().any(|n| n == "job_write_frame.rs"),
        "no frame writer"
    );
}
