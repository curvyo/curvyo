//! Criterion 11 of `specs/0170-qr-studio`: every vector of `tests/fixtures/content/<type>/{valid,
//! invalid}/` builds the payload byte for byte (`<name>.payload`, `<name>.notes`) or names the field
//! problems (`<name>.problem`). A new vector is a new file; this test walks every folder.
//!
//! `.in` holds one `key=<JSON string>` per stored key; `.problem` and `.notes` hold one
//! `<key> <id> [<entry>]` per line.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use curvyo_codes_core::content::{Content, ContentType, FieldProblem, build, content_from};
use curvyo_extension_core::ParamValue;

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/content")
}

/// One vector: its stored fields and the folder it lives in.
pub struct Vector {
    pub ty: ContentType,
    pub name: String,
    pub content: Content,
    pub path: PathBuf,
}

/// The stored value of every line: a JSON string is text (or a choice id), `true` or `false` a
/// switch, an array a list of entries (`[{"type": "work", "number": "..."}]`).
pub fn fields_of_file(path: &Path) -> BTreeMap<String, ParamValue> {
    let text = std::fs::read_to_string(path).unwrap();
    text.lines()
        .filter(|line| !line.is_empty())
        .map(|line| {
            let (key, json) = line.split_once('=').expect("key=value");
            let value: serde_json::Value = serde_json::from_str(json).expect("JSON");
            let stored = match value {
                serde_json::Value::String(text) => ParamValue::Text(text),
                serde_json::Value::Bool(on) => ParamValue::Switch(on),
                list @ serde_json::Value::Array(_) => {
                    ParamValue::from_stored(&serde_json::json!({ "entries": list }))
                        .expect("a list of entries")
                }
                other => panic!("{key}: {other}"),
            };
            (key.to_owned(), stored)
        })
        .collect()
}

/// Every vector of `kind` (`valid` or `invalid`) of every type, sorted by type and name.
pub fn vectors(kind: &str) -> Vec<Vector> {
    let mut found = Vec::new();
    for ty in ContentType::ALL {
        let dir = root().join(ty.id()).join(kind);
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "in") {
                continue;
            }
            let fields = fields_of_file(&path);
            let content = content_from(ty, &|key| fields.get(key).cloned());
            found.push(Vector {
                ty,
                name: path.file_stem().unwrap().to_string_lossy().into_owned(),
                content,
                path,
            });
        }
    }
    found.sort_by(|a, b| (a.ty.id(), &a.name).cmp(&(b.ty.id(), &b.name)));
    found
}

fn lines(problems: &[FieldProblem]) -> Vec<String> {
    problems
        .iter()
        .map(|p| match p.entry {
            Some(entry) => format!("{} {} {entry}", p.key, p.id),
            None => format!("{} {}", p.key, p.id),
        })
        .collect()
}

fn expected(vector: &Vector, extension: &str) -> Vec<String> {
    std::fs::read_to_string(vector.path.with_extension(extension))
        .map(|text| text.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

#[test]
fn every_valid_vector_builds_its_payload_and_notes_byte_for_byte() {
    let all = vectors("valid");
    assert!(all.len() >= 30, "{} valid vectors", all.len());
    for vector in &all {
        let payload = std::fs::read_to_string(vector.path.with_extension("payload")).unwrap();
        let built = build(&vector.content)
            .unwrap_or_else(|problems| panic!("{}/{}: {problems:?}", vector.ty.id(), vector.name));
        assert_eq!(built.text, payload, "{}/{}", vector.ty.id(), vector.name);
        assert_eq!(
            lines(&built.notes),
            expected(vector, "notes"),
            "{}/{} notes",
            vector.ty.id(),
            vector.name
        );
    }
}

#[test]
fn every_invalid_vector_names_its_field_problems() {
    for vector in &vectors("invalid") {
        let problems = build(&vector.content).expect_err(&format!(
            "{}/{} must fail",
            vector.ty.id(),
            vector.name
        ));
        assert_eq!(
            lines(&problems),
            expected(vector, "problem"),
            "{}/{}",
            vector.ty.id(),
            vector.name
        );
    }
}

#[test]
fn every_type_has_valid_vectors_and_at_least_three_invalid_ones_besides_text() {
    for ty in ContentType::ALL {
        let valid = vectors("valid").iter().filter(|v| v.ty == ty).count();
        let invalid = vectors("invalid").iter().filter(|v| v.ty == ty).count();
        assert!(valid >= 1, "{}: {valid} valid", ty.id());
        // Text has one build error (an empty text); its two other invalid cases are the capacity
        // ones in `content_decoder.rs` (exact capacity builds, one byte over is refused).
        let least = if ty == ContentType::Text { 1 } else { 3 };
        assert!(invalid >= least, "{}: {invalid} invalid", ty.id());
    }
}

#[test]
fn the_vectors_cover_unicode_line_breaks_and_an_empty_optional_field() {
    let valid = vectors("valid");
    let has = |needle: &str| {
        valid.iter().any(|v| {
            std::fs::read_to_string(v.path.with_extension("payload"))
                .unwrap()
                .contains(needle)
        })
    };
    // German umlauts, an emoji and CJK appear in a payload, as percent bytes or as text.
    assert!(has("Gr\u{fc}\u{df}e") || has("%C3%BC"));
    assert!(has("\u{1f44b}") || has("%F0%9F"));
    assert!(has("\u{4f60}\u{597d}") || has("%E4%BD%A0") || has("%E6%97%A5"));
    assert!(has("%0D%0A") && has('\n'.to_string().as_str()));
    assert!(
        valid
            .iter()
            .any(|v| matches!(&v.content, Content::Email { cc, .. } if cc.is_empty()))
    );
}
