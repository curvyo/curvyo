//! The schema snapshot (ADR 0106 Amendment 1): every kind's groups and rows, row by row, so a
//! shared field group cannot change a shipped schema unseen.

#![allow(clippy::unwrap_used)]

use std::fmt::Write as _;

use curvyo_extension_core::Contribution;
use curvyo_generators_core::manifest;

fn snapshot() -> String {
    let mut text = String::new();
    for contribution in manifest().contributions {
        let Contribution::Generator(kind) = contribution else {
            continue;
        };
        writeln!(text, "kind {} \"{}\"", kind.id, kind.label).unwrap();
        for group in &kind.groups {
            writeln!(text, "  group \"{}\"", group.label).unwrap();
            for param in &group.params {
                writeln!(text, "    {param:?}").unwrap();
            }
        }
    }
    text
}

#[test]
fn every_generator_schema_matches_the_snapshot() {
    let path = format!(
        "{}/tests/fixtures/generator_schemas.txt",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = snapshot();
    if std::env::var_os("UPDATE_GOLDENS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let stored = std::fs::read_to_string(&path).unwrap();
    assert!(
        stored == text,
        "generator schemas differ; rerun with UPDATE_GOLDENS=1 after review"
    );
}
