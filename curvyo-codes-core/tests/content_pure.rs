//! Criterion 11 (S1) of `specs/0170-qr-studio`: the content module is pure. It names no network,
//! file system, clock or random source, and writes no float; `cargo tree -e normal` shows no
//! network crate. Five types build and render with no network by construction.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

const FORBIDDEN: [&str; 14] = [
    "std::net",
    "std::fs",
    "std::time",
    "std::env",
    "std::thread",
    "std::process",
    "SystemTime",
    "Instant",
    "rand::",
    "getrandom",
    "TcpStream",
    "{:.",
    "f64",
    "f32",
];

fn sources(dir: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn no_content_source_names_the_network_the_file_system_a_clock_randomness_or_a_float() {
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src/content"),
        &mut files,
    );
    assert!(files.len() >= 6, "{files:?}");
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        // The unit tests of a file may name anything; the product code is what is above them.
        let product = text.split("#[cfg(test)]").next().unwrap();
        for line in product
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
        {
            for word in FORBIDDEN {
                assert!(
                    !line.contains(word),
                    "{} names `{word}`: {line}",
                    file.display()
                );
            }
        }
    }
}
