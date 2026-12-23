//! Tester's acceptance tests of spec `cac8` slice 3 in the connector core: the vendored copy and
//! `PIN` (criterion 29), every entry parses and every bad-entry fixture fails with its file and field
//! (criterion 30), the variant combinations (criterion 32). Written from the specification and
//! ADR qhxy / 5wxg / cac8 MS10 and MS13 before the implementation was read.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    missing_docs
)]

use std::fs;
use std::path::{Path, PathBuf};

use curvyo_connector_core::machine_db::{load, parse};

fn copy_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("machine-database")
}

/// Every file of `data/machines/`, as (file name, text), sorted.
fn entry_files() -> Vec<(String, String)> {
    let dir = copy_root().join("data").join("machines");
    let mut out: Vec<(String, String)> = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let text = fs::read_to_string(e.path()).unwrap();
            (name, text)
        })
        .collect();
    out.sort();
    out
}

/// The `PIN` file's `key = "value"` pairs.
fn pin_pairs() -> Vec<(String, String)> {
    let text = fs::read_to_string(copy_root().join("PIN")).unwrap();
    text.lines()
        .filter_map(|l| {
            let (k, v) = l.split_once('=')?;
            Some((k.trim().to_owned(), v.trim().trim_matches('"').to_owned()))
        })
        .collect()
}

fn pin(key: &str) -> String {
    pin_pairs()
        .into_iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v)
        .unwrap_or_default()
}

// ---- Criterion 29: the copy, PIN, the entry list ----

#[test]
fn c29_the_copy_holds_license_readme_entries_and_pin() {
    for f in ["LICENSE", "README.md", "PIN"] {
        assert!(copy_root().join(f).is_file(), "{f} is in the copy");
    }
    let license = fs::read_to_string(copy_root().join("LICENSE")).unwrap();
    assert!(license.contains("CC0"), "the copy's LICENSE is CC0 1.0");
    let files = entry_files();
    assert_eq!(files.len(), 53, "53 entry files in data/machines/");
    assert!(
        files
            .iter()
            .all(|(n, _)| Path::new(n).extension().is_some_and(|e| e == "toml")),
        "only .toml files in data/machines/"
    );
}

#[test]
fn c29_pin_has_tag_a_full_commit_sha_and_a_sha256() {
    let tag = pin("tag");
    assert!(
        tag == "main" || tag == "v1",
        "tag is main (until the pin PR) or v1, got {tag:?}"
    );
    let commit = pin("commit");
    assert_eq!(commit.len(), 40, "commit is a full SHA");
    assert!(commit.chars().all(|c| c.is_ascii_hexdigit()));
    let sha = pin("sha256");
    assert_eq!(sha.len(), 64, "sha256 is 64 hex digits");
    assert!(sha.chars().all(|c| c.is_ascii_hexdigit()));
}

#[test]
fn c29_the_release_entry_list_is_all_53_and_every_entry_is_listed_once() {
    let loaded = load();
    assert_eq!(loaded.len(), 53, "load() lists every entry of the copy");
    let files = entry_files();
    for (name, text) in &files {
        assert!(
            parse(name, text).is_ok(),
            "{name} parses on its own as well"
        );
    }
}

// ---- Criterion 30: every entry parses; each bad fixture fails with its file and field ----

#[test]
fn c30_every_entry_of_the_vendored_copy_parses_without_error() {
    let bad: Vec<String> = load()
        .iter()
        .filter_map(|r| r.as_ref().err())
        .map(|e| format!("{}: {} ({})", e.file, e.field, e.why))
        .collect();
    assert!(bad.is_empty(), "no entry may fail: {bad:?}");
}

#[test]
fn c30_each_bad_fixture_fails_with_its_field_named_in_its_header() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/machine_db_bad");
    let mut checked = 0;
    let mut names: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    names.sort();
    for path in names {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let text = fs::read_to_string(&path).unwrap();
        let want = text
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("# field:"))
            .map_or_else(
                || panic!("{name} has a `# field:` header"),
                |s| s.trim().to_owned(),
            );
        // The entry's file name is the id of the fixture (acme-l10), so only id_is_not_the_file_name
        // fails on its id.
        match parse("acme-l10.toml", &text) {
            Ok(_) => panic!("{name} must not parse"),
            Err(err) => {
                assert_eq!(err.field, want, "{name}: wrong field; why = {}", err.why);
                assert_eq!(
                    err.file, "acme-l10.toml",
                    "{name}: the error names the file"
                );
                assert!(!err.why.is_empty(), "{name}: the error says why");
            }
        }
        checked += 1;
    }
    assert!(checked >= 10, "one fixture per rule, got {checked}");
}

#[test]
fn c30_every_rule_of_adr_mapping_has_a_fixture() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/machine_db_bad");
    let names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    for rule in [
        "unknown_top_key",
        "unknown_table_key",
        "unknown_variant_key",
        "value_without_at",
        "src_names_no_source",
        "extent_is_too_large",
        "id_is_not_the_file_name",
        "placeholder_without_note",
        "no_kind",
        "no_controller",
        "no_work_area",
        "laser_table_on_a_mill",
        "axis_with_one_variant",
        "schema_is_two",
    ] {
        assert!(
            names.iter().any(|n| n == &format!("{rule}.toml")),
            "a bad fixture for {rule}"
        );
    }
}

// ---- Criterion 32 (parser side): variants, first choice, disagreement ----

#[test]
fn c32_the_variant_entry_has_axes_and_its_combinations_are_the_product_of_the_choices() {
    let (name, text) = entry_files()
        .into_iter()
        .find(|(n, _)| n == "ortur-laser-master-3.toml")
        .unwrap();
    let entry = parse(&name, &text).expect("the variant entry parses");
    let axes = entry.axes();
    assert!(!axes.is_empty(), "the entry has at least one axis");
    let product: usize = axes.iter().map(|a| a.choices.len()).product();
    assert_eq!(
        entry.combinations().len(),
        product,
        "one combination per choice tuple"
    );
}

#[test]
fn c32_the_first_variant_of_every_axis_is_a_valid_combination() {
    let (name, text) = entry_files()
        .into_iter()
        .find(|(n, _)| n == "ortur-laser-master-3.toml")
        .unwrap();
    let entry = parse(&name, &text).unwrap();
    let first: Vec<String> = entry
        .axes()
        .iter()
        .map(|a| a.choices[0].id.clone())
        .collect();
    let refs: Vec<&str> = first.iter().map(String::as_str).collect();
    assert!(
        entry.combination(&refs).is_ok(),
        "the preselected choice is valid"
    );
}

#[test]
fn c32_an_unknown_variant_id_is_refused() {
    let (name, text) = entry_files()
        .into_iter()
        .find(|(n, _)| n == "ortur-laser-master-3.toml")
        .unwrap();
    let entry = parse(&name, &text).unwrap();
    assert!(
        entry.combination(&["no-such-variant"]).is_err(),
        "a variant id the entry does not have is refused"
    );
}

#[test]
fn c32_a_plain_entry_has_no_axes_and_one_combination() {
    let (name, text) = entry_files()
        .into_iter()
        .find(|(n, _)| n == "atomstack-a5-pro.toml")
        .unwrap();
    let entry = parse(&name, &text).unwrap();
    assert!(entry.axes().is_empty(), "no variants, no axes");
    assert_eq!(
        entry.combinations().len(),
        1,
        "one combination: the entry itself"
    );
    assert!(entry.combination(&[]).is_ok());
}
