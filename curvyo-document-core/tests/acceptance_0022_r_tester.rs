//! Independent acceptance tests of `specs/0022-color-management` for the document side of the
//! rescope: the project colour history (R5, criteria 60 to 63), the project palette copies (R7,
//! criteria 68 and 69 limits) and the `format_version` golden (R5, R7, R9 bump to 110).
//! Written from the specification before the implementation was read. Thread links, SVG round
//! trip and `thread_uses` (R9, criteria 77 to 82) need a public object-and-paint setter that the
//! public surface used here does not offer: NOT TESTED at this level.

#![allow(clippy::expect_used)]

use std::collections::BTreeMap;

use curvyo_document_core::{CURRENT_FORMAT_VERSION, Document};

fn history_entry(i: usize) -> String {
    format!("#{i:02X}0000FF")
}

#[test]
fn format_version_golden_is_111() {
    // Superseded by `qg91` slices 2 and 3: 111.
    assert_eq!(CURRENT_FORMAT_VERSION, 111);
}

#[test]
fn a_new_document_is_written_with_format_version_111() {
    let doc = Document::new(1);
    let bytes = doc.export_json().expect("export");
    let value: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(value["format_version"], 111);
}

#[test]
fn c62_a_project_without_history_reads_as_an_empty_history() {
    let doc = Document::new(1);
    assert_eq!(doc.project_colour_history(), Vec::<String>::new());
}

#[test]
fn c60_project_history_holds_at_most_24_entries_newest_first() {
    let doc = Document::new(1);
    let list: Vec<String> = (0..30).map(history_entry).collect();
    assert!(doc.set_project_colour_history(&list));
    let read = doc.project_colour_history();
    assert_eq!(read.len(), 24, "{read:?}");
    assert_eq!(
        read,
        list[..24].to_vec(),
        "newest first, the 25th and later dropped"
    );
}

#[test]
fn c60_project_history_dedupes_equal_entries_and_keeps_the_first() {
    let doc = Document::new(1);
    let list = vec![
        "#FF0000FF".to_owned(),
        "#00FF00FF".to_owned(),
        "#FF0000FF".to_owned(),
    ];
    assert!(doc.set_project_colour_history(&list));
    assert_eq!(
        doc.project_colour_history(),
        vec!["#FF0000FF".to_owned(), "#00FF00FF".to_owned()]
    );
}

#[test]
fn c60_project_history_never_shows_an_entry_that_is_not_8_digit_hex() {
    let doc = Document::new(1);
    let list = vec![
        "#FF0000".to_owned(),
        "zzzzzzzz".to_owned(),
        "#FF0000FF".to_owned(),
    ];
    let _ = doc.set_project_colour_history(&list);
    let read = doc.project_colour_history();
    assert!(
        read.iter().all(|e| e.len() == 9 && e.starts_with('#')),
        "{read:?}"
    );
    assert!(read.contains(&"#FF0000FF".to_owned()));
}

#[test]
fn c68_69_project_copies_hold_at_most_200_palettes() {
    let doc = Document::new(1);
    let mut copies: BTreeMap<String, String> = BTreeMap::new();
    for i in 0..200 {
        copies.insert(format!("id-{i:03}"), "GIMP Palette\n".to_owned());
    }
    assert!(
        doc.set_project_palette_copies(&copies),
        "200 copies are allowed"
    );
    assert_eq!(doc.project_palette_copies().len(), 200);

    copies.insert("id-200".to_owned(), "GIMP Palette\n".to_owned());
    assert!(
        !doc.set_project_palette_copies(&copies),
        "the 201st copy is refused"
    );
}

#[test]
fn c69_a_project_copy_over_512_kib_is_refused() {
    let doc = Document::new(1);
    let mut copies: BTreeMap<String, String> = BTreeMap::new();
    copies.insert("big".to_owned(), "x".repeat(512 * 1024 + 1));
    assert!(!doc.set_project_palette_copies(&copies));
    assert_eq!(doc.project_palette_copies(), Vec::<(String, String)>::new());
}
