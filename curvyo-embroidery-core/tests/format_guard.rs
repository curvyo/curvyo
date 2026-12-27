//! bkdk slice 5, S5-C8: no embroidery file format's bytes are written or recognised in this crate;
//! the writers and readers live in `machine-formats-core`. A magic string of a format in `src/`
//! (the DST label field, the PES and PEC headers, VP3's producer text), readers included, fails.

#![allow(clippy::unwrap_used, clippy::missing_panics_doc, missing_docs)]

use std::path::Path;

const MAGIC: [&str; 4] = ["LA:", "#PES", "#PEC", "%vsm%"];

fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn no_format_magic_is_left_in_the_embroidery_crates_source() {
    let mut files = Vec::new();
    rust_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert_ne!(files.len(), 0);
    let mut found = Vec::new();
    for file in files {
        for (n, line) in std::fs::read_to_string(&file).unwrap().lines().enumerate() {
            if MAGIC
                .iter()
                .any(|m| line.contains(&format!("\"{m}")) || line.contains(&format!("b\"{m}")))
            {
                found.push(format!("{}:{}", file.display(), n + 1));
            }
        }
    }
    assert!(found.is_empty(), "format literals in src/: {found:?}");
}
