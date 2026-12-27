//! `specs/bkdk-canonical-machine-interface` S1-C2 and S1-C3 for the laser family: each output
//! format names the writer of `machine-formats-core` by its key (`laser-grbl`, `laser-grblhal`),
//! and this crate holds no writer of the GRBL text any more (an API listing). The byte parity with
//! every fixture under `tests/fixtures/output` is the golden tests'.
#![allow(clippy::unwrap_used)]

use std::path::Path;

use curvyo_laser_core::OutputFormat;
use curvyo_laser_core::job::dialect;
use machine_formats_core::laser::Dialect;

#[test]
fn s1_c2_every_output_format_names_the_writer_of_its_own_key() {
    for format in OutputFormat::ALL {
        let key = format!("laser-{}", format.as_str());
        assert_eq!(dialect(*format).key(), key, "{format:?}");
        assert_eq!(Dialect::parse(&key), Some(dialect(*format)));
    }
    assert!(Dialect::parse("mill-grbl").is_none());
}

#[test]
fn s1_c3_the_crate_holds_no_writer_of_the_grbl_text() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut names: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| {
            n.starts_with("job_write") && Path::new(n).extension().is_some_and(|e| e == "rs")
        })
        .collect();
    names.sort();
    // The writers (`job_write_grbl`) moved; the dispatch, the add-on facts, the adapter, its canonical translation, the
    // frame writer (until 1n95 slice D), the operation outputs' words (2b), the ramp and the ticks stay.
    assert_eq!(
        names,
        [
            "job_write.rs",
            "job_write_addon.rs",
            "job_write_canonical.rs",
            "job_write_frame.rs",
            "job_write_lacks.rs",
            "job_write_outputs.rs",
            "job_write_outputs_tests.rs",
            "job_write_program.rs",
            "job_write_ramp.rs",
            "job_write_ramp_tests.rs",
            "job_write_ticks.rs"
        ]
    );
    for name in &names {
        if name == "job_write_frame.rs" || name.ends_with("_tests.rs") {
            continue;
        }
        let text = std::fs::read_to_string(root.join(name)).unwrap();
        for word in ["\"M3 S0\"", "\"M4 S0\"", "struct Writer", "\"$H\""] {
            assert!(!text.contains(word), "{name} holds {word}");
        }
    }
}

/// S4-C14, moved here by the cut (ADR g155 decision 6): the guide has its section for the three
/// laser dialects and names the goldens by their place in the formats crate's own repository, not
/// by a workspace path that no longer exists; the crate's CI compares those goldens.
#[test]
fn s4_c14_the_guide_has_its_section_and_names_the_goldens_of_the_crate_repository() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let guide =
        std::fs::read_to_string(root.join("docs/guides/connector-without-a-machine.md")).unwrap();
    assert!(guide.contains("## Laser dialects without hardware (bkdk slice 4)"));
    assert!(guide.contains("https://github.com/curvyo/machine-formats"));
    for g in ["smoothie", "fluidnc", "marlin"] {
        assert!(guide.contains(&format!("laser_{g}_dynamic.gcode")), "{g}");
    }
    assert!(
        !guide.contains("machine-formats-core/tests"),
        "the crate's tests are no workspace path since the cut"
    );
    assert!(!root.join("machine-formats-core").exists());
    assert!(guide.contains("not from firmware") && guide.contains("is not FluidNC"));
}
