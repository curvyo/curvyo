//! `specs/bkdk-canonical-machine-interface` S5-C4: no writer text stays in this crate. The
//! plotter writers live in `machine-formats-core`; a string literal in `src/` that carries the
//! text of one of their formats means a writer was copied back.

#![allow(clippy::unwrap_used, missing_docs)]

use std::path::Path;

/// What only a writer says: HPGL's init and pen words, GP-GL's end of text, DXF's entity and the
/// SVG root.
const WRITER_TEXT: [&str; 6] = ["IN;", "PU", "PD", "\\u{3}", "POLYLINE", "<svg"];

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
fn no_writer_text_stays_in_src() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    assert!(!files.is_empty(), "src/ has files");
    let mut found = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for (number, line) in text.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            // The text between quotes: the odd parts of a split at `"`, and the char literals
            // (GP-GL's ETX is `'\u{3}'`) between single quotes.
            let strings = line.split('"').skip(1).step_by(2);
            let chars = line.split('\'').skip(1).step_by(2);
            for literal in strings.chain(chars) {
                if let Some(word) = WRITER_TEXT.iter().find(|w| literal.contains(**w)) {
                    found.push(format!("{}:{}: {word}", file.display(), number + 1));
                }
            }
        }
    }
    assert!(found.is_empty(), "writer text in src/: {found:#?}");
}
