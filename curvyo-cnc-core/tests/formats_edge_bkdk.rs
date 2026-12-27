//! `specs/bkdk-canonical-machine-interface` S1-C1 and S1-C3 for the CNC family: every format names
//! the writer of `machine-formats-core` by its key `mill-<dialect>`, and this crate holds no
//! dialect table and no writer any more (an API listing). The byte-for-byte parity with every
//! fixture is the golden tests' (`slice3_goldens` to `t049_goldens`), unedited except for the one
//! sentence of S1-C4.
#![allow(clippy::unwrap_used)]

use std::path::Path;

use curvyo_cnc_core::OutputFormat;
use machine_formats_core::gcode::Dialect;

#[test]
fn s1_c1_every_format_names_the_writer_of_its_own_key() {
    let mut keys = Vec::new();
    for format in OutputFormat::ALL {
        let key = format!("mill-{}", format.key());
        assert_eq!(format.dialect().key(), key, "{format:?}");
        assert_eq!(Dialect::parse(&key), Some(format.dialect()), "{format:?}");
        keys.push(key);
    }
    // Twelve formats, twelve writers: no two formats share one.
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), OutputFormat::ALL.len());
}

/// The text of every `.rs` file under `dir`, with its path.
fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            out.push((path.display().to_string(), text));
        }
    }
}

#[test]
fn s1_c3_the_crate_holds_no_dialect_table_and_no_writer() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    // What a dialect table or a writer is made of: the closed lists of spellings and the loop.
    let writer_words = [
        "ChangeStyle",
        "DrillStyle",
        "DwellUnit",
        "ArcWords",
        "struct Writer",
        "\"M30\"",
        "\"G98 G",
        "\"G53 G0",
    ];
    for (path, text) in &files {
        if path.ends_with("gcode/frame.rs") {
            // The frame writer stays until 1n95 slice D (ADR g155 decision 3).
            continue;
        }
        for word in writer_words {
            assert!(!text.contains(word), "{path} holds {word}");
        }
    }
    // The writer files are gone; what is left of `gcode/` is the adapter, the canonical translation (and an operation's output words) and the frame.
    let mut names: Vec<String> = std::fs::read_dir(root.join("gcode"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "canonical.rs",
            "canonical_outputs.rs",
            "canonical_outputs_tests.rs",
            "dialects",
            "frame.rs",
            "mod.rs",
            "plan.rs"
        ]
    );
    // `OutputFormat` stays as the stored pick and its product facts.
    assert_eq!(OutputFormat::ALL.len(), 12);
    // LinuxCNC takes jobs by the file run (`specs/bkdk` S1-C27); Mach3 and Mach4 still load files themselves.
    assert!(OutputFormat::Grbl.can_send() && OutputFormat::LinuxCnc.can_send());
    assert!(!OutputFormat::Mach3.can_send() && !OutputFormat::Mach4.can_send());
}
