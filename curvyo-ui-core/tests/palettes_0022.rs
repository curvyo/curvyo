//! Format 1 palette records (read for the migration), colour history and choice file in core (`specs/0022-color-management` criteria 8, 12 to 21,
//! ADR 54aq): the record text and its goldens, every damage case, the history file and the choice file.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use curvyo_document_core::Color;
use curvyo_ui_core::colour_history::{HistoryLoad, merge_stored, read_history, write_history};
use curvyo_ui_core::colour_swatch::Swatch;
use curvyo_ui_core::palette_record::{
    BASIC_ID, ChoiceLoad, PaletteEntry, PaletteReadError, PaletteRecord, read_choice, read_palette,
    write_choice, write_palette,
};

const ID: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/palettes")
        .join(name)
}

fn text(name: &str) -> String {
    std::fs::read_to_string(fixture(name)).unwrap()
}

fn golden(name: &str, text: &str) {
    let path = fixture(name);
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        text,
        "{name} differs"
    );
}

fn swatch(n: u8, alpha: u8) -> Swatch {
    Swatch {
        color: Color { r: n, g: 10, b: 20 },
        alpha,
    }
}

fn record(name: &str, entries: usize) -> PaletteRecord {
    PaletteRecord {
        id: ID.to_owned(),
        created: 1_765_190_400_000,
        modified: 1_765_190_400_000,
        name: name.to_owned(),
        entries: (0..entries)
            .map(|n| {
                PaletteEntry::plain(swatch(
                    u8::try_from(n).unwrap() * 10,
                    255 - u8::try_from(n).unwrap(),
                ))
            })
            .collect(),
    }
}

fn file() -> String {
    format!("{ID}.json")
}

#[test]
fn a_full_and_an_empty_record_are_goldens_and_read_back_identically() {
    for (name, rec) in [
        ("record_full.json", record("Workshop", 20)),
        ("record_empty.json", record("Empty", 0)),
    ] {
        let written = write_palette(&rec);
        golden(name, &written);
        let read = read_palette(&file(), &text(name)).unwrap();
        assert_eq!(read, rec);
        // read, write, read is the identity.
        assert_eq!(write_palette(&read), text(name));
    }
}

#[test]
fn each_damage_case_is_damaged_and_a_newer_format_is_newer() {
    for name in [
        "damaged_bad_hex.json",
        "damaged_kind_key.json",
        "damaged_unknown_key.json",
        "damaged_name_untrimmed.json",
        "damaged_name_long.json",
        "damaged_id_mismatch.json",
        "damaged_not_json.json",
        "damaged_too_many_entries.json",
    ] {
        assert_eq!(
            read_palette(&file(), &text(name)),
            Err(PaletteReadError::Damaged),
            "{name}"
        );
    }
    assert_eq!(
        read_palette(&file(), &text("newer_format2.json")),
        Err(PaletteReadError::Newer)
    );
}

#[test]
fn the_history_file_goldens_and_the_three_loads() {
    let entries: Vec<Swatch> = (0..24).map(|n| swatch(n, 255)).collect();
    let full = write_history(&entries);
    golden("history_full.json", &full);
    assert_eq!(
        read_history(&text("history_full.json")),
        HistoryLoad::Read(entries)
    );
    assert_eq!(
        read_history(&text("history_damaged.json")),
        HistoryLoad::Damaged
    );
    assert_eq!(
        read_history(&text("history_newer.json")),
        HistoryLoad::Newer
    );
    // The merge keeps 24 and puts the new one first; a newer file is not written.
    let merged = merge_stored(Some(&full), swatch(99, 255)).unwrap();
    let HistoryLoad::Read(read) = read_history(&merged) else {
        panic!("readable");
    };
    assert_eq!(read.len(), 24);
    assert_eq!(read[0], swatch(99, 255));
    assert_eq!(
        merge_stored(Some(&text("history_newer.json")), swatch(1, 1)),
        None
    );
}

#[test]
fn the_choice_file_goldens_and_the_loads() {
    golden("choice_basic.json", &write_choice(Some(BASIC_ID)));
    assert_eq!(
        read_choice(&text("choice_basic.json")),
        ChoiceLoad::Read("basic".into())
    );
    assert_eq!(
        read_choice(&text("choice_damaged.json")),
        ChoiceLoad::Damaged
    );
    assert_eq!(read_choice(&text("choice_newer.json")), ChoiceLoad::Newer);
}

#[test]
fn an_oversize_text_of_a_newer_format_is_newer_and_never_damage() {
    let big = text("newer_oversize.json");
    assert!(big.len() > 4096);
    assert_eq!(read_palette(&file(), &big), Err(PaletteReadError::Newer));
    // The reader cuts a file at its limit plus one byte: still newer.
    let cut = &big[..4097];
    assert_eq!(read_palette(&file(), cut), Err(PaletteReadError::Newer));
    let history = text("history_newer_oversize.json");
    assert!(history.len() > 4096);
    assert_eq!(read_history(&history), HistoryLoad::Newer);
    assert_eq!(read_history(&history[..4097]), HistoryLoad::Newer);
    assert_eq!(merge_stored(Some(&history[..4097]), swatch(1, 1)), None);
    // An oversize text of the current format is damage.
    assert_eq!(
        read_palette(&file(), &text("damaged_oversize.json")),
        Err(PaletteReadError::Damaged)
    );
}

#[test]
fn a_type_error_is_damage() {
    assert_eq!(
        read_palette(&file(), &text("damaged_type_error.json")),
        Err(PaletteReadError::Damaged)
    );
}
