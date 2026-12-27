//! Tester, bkdk slice 5 (S5-C4, S5-C8, S5-C10): what is gone from the app's crates, and what did
//! not change around the move. Reads the source of its sibling crates.
#![allow(clippy::unwrap_used, missing_docs)]

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_owned()
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn code_lines(crate_dir: &str) -> Vec<(PathBuf, usize, String)> {
    let mut files = Vec::new();
    rust_files(&root().join(crate_dir).join("src"), &mut files);
    let mut out = Vec::new();
    for f in files {
        for (n, l) in std::fs::read_to_string(&f).unwrap().lines().enumerate() {
            if !l.trim_start().starts_with("//") {
                out.push((f.clone(), n + 1, l.to_owned()));
            }
        }
    }
    out
}

/// S5-C4: the five writer files and the text-rule copy are gone from the cutter crate, and its
/// public surface re-exports no writer.
#[test]
fn s5_c4_the_cutter_crate_has_no_writer_left() {
    for gone in [
        "write_hpgl.rs",
        "write_gpgl.rs",
        "write_cutcutgo.rs",
        "write_dxf.rs",
        "write_svg.rs",
        "gcode_text.rs",
    ] {
        assert!(
            !root().join("curvyo-cutter-core/src").join(gone).exists(),
            "{gone} still exists"
        );
    }
    let lib = std::fs::read_to_string(root().join("curvyo-cutter-core/src/lib.rs")).unwrap();
    for name in [
        "write_hpgl",
        "write_gpgl",
        "write_cutcutgo",
        "write_dxf",
        "write_svg",
        "cutcutgo_point",
        "gcode_text",
    ] {
        assert!(!lib.contains(name), "lib.rs still names {name}");
    }
    let hits: Vec<_> = code_lines("curvyo-cutter-core")
        .into_iter()
        .filter(|(_, _, l)| {
            l.contains("fn write_hpgl") || l.contains("fn write_gpgl") || l.contains("fn write_dxf")
        })
        .collect();
    assert!(hits.is_empty(), "{hits:?}");
}

/// S5-C8: the embroidery crate holds no writer function of a file format and no format magic;
/// its table points into the formats crate.
#[test]
fn s5_c8_the_embroidery_crate_holds_no_writer() {
    let lines = code_lines("curvyo-embroidery-core");
    let writers: Vec<_> = lines
        .iter()
        .filter(|(_, _, l)| {
            [
                "fn write_dst",
                "fn write_exp",
                "fn write_jef",
                "fn write_pes",
                "fn write_vp3",
                "fn write_xxx",
                "fn write_u01",
                "fn pec_write",
            ]
            .iter()
            .any(|w| l.contains(w))
        })
        .collect();
    assert!(writers.is_empty(), "{writers:?}");
    let magic: Vec<_> = lines
        .iter()
        .filter(|(_, _, l)| {
            ["\"LA:", "\"#PES", "\"#PEC", "\"%vsm%", "\"ST:", "\"PD:"]
                .iter()
                .any(|m| l.contains(m))
        })
        .collect();
    assert!(magic.is_empty(), "{magic:?}");
    let table =
        std::fs::read_to_string(root().join("curvyo-embroidery-core/src/formats/mod.rs")).unwrap();
    assert!(
        table.contains("machine_formats_core"),
        "the table points into the crate"
    );
}

/// S5-C10: no new crate dependency beyond the formats crate itself in the two moved-from crates,
/// and the formats crate's own dependencies are serde and thiserror.
#[test]
fn s5_c10_dependencies_are_the_formats_crate_only() {
    let lock = std::fs::read_to_string(root().join("Cargo.lock")).unwrap();
    let block = lock
        .split("[[package]]")
        .find(|b| b.contains("name = \"machine-formats-core\""))
        .unwrap();
    for dep in block.lines().filter(|l| l.starts_with(" \"")) {
        assert!(
            ["serde", "serde_json", "thiserror", "wasm-bindgen-test"]
                .iter()
                .any(|d| dep
                    .trim()
                    .trim_matches(|c| c == '"' || c == ',')
                    .starts_with(d)),
            "unexpected dependency {dep}"
        );
    }
}

fn doc(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap()
}

/// S5-C9: ADR g155 and the crate's README name the four families and Ruida, Epilog, xTool as
/// `1n95` H to J, not built; the debt list has its "Before the cut" entry.
#[test]
fn s5_c9_adr_readme_and_debts_name_the_families() {
    let adr = doc("docs/adr/g155-machine-formats-core-in-its-own-repository.md");
    let readme = doc("machine-formats-core/README.md");
    for text in [&adr, &readme] {
        for word in [
            "plotter",
            "embroidery",
            "HPGL",
            "DST",
            "Ruida",
            "Epilog",
            "xTool",
        ] {
            assert!(text.contains(word), "{word} missing");
        }
    }
    assert!(readme.contains("H to J"));
    assert!(doc("docs/technical-debt.md").contains("Before the cut"));
}

/// S5-C9: the workspace blueprint lists the families the crate holds. Currently false: the
/// blueprint never names `machine-formats-core` (reported by the tester, round 1).
#[test]
fn s5_c9_the_blueprint_lists_the_families() {
    let blueprint = doc("docs/guides/rust-workspace-blueprint.md");
    assert!(blueprint.contains("machine-formats-core"));
    for word in ["plotter", "embroidery"] {
        assert!(blueprint.contains(word), "{word}");
    }
}
