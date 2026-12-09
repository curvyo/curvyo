//! The palette list's side of the sync (`specs/0022-color-management` R6, ADR 09q8): the merge by
//! `modified`, the conflict name, an arriving winner, a removal.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::Color;
use curvyo_library_core::{MergeReason, RecordMerge};
use curvyo_ui_core::colour_swatch::Swatch;
use curvyo_ui_core::palette_record::{PaletteEntry, PaletteRecord};
use curvyo_ui_core::palette_store::{merge_palette_record, write_store};
use curvyo_ui_core::palettes::PaletteLibrary;

const A: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";
const B: &str = "0b6c3f1e-2a4d-4b8e-9c7f-1d2e3f4a5b6c";
const FRESH: &str = "5d4e3f2a-1b0c-4a9d-8e7f-2c3b4a596875";

fn record(id: &str, name: &str, modified: u64) -> PaletteRecord {
    PaletteRecord {
        id: id.to_owned(),
        created: 1,
        modified,
        name: name.to_owned(),
        entries: vec![PaletteEntry::plain(Swatch {
            color: Color { r: 1, g: 2, b: 3 },
            alpha: 255,
        })],
    }
}

fn text(id: &str, name: &str, modified: u64) -> String {
    write_store(&record(id, name, modified))
}

#[test]
fn the_newest_modified_wins_and_ties_break_bytewise() {
    let older = text(A, "Old", 5);
    let newer = text(A, "New", 9);
    assert_eq!(
        merge_palette_record(A, &newer, Some(&older)),
        RecordMerge::IncomingWins {
            loser: Some(older.clone())
        }
    );
    assert_eq!(
        merge_palette_record(A, &older, Some(&newer)),
        RecordMerge::LocalWins {
            conflict: older.clone()
        }
    );
    assert_eq!(
        merge_palette_record(A, &newer, Some(&newer)),
        RecordMerge::Same
    );
    assert_eq!(
        merge_palette_record(A, &newer, None),
        RecordMerge::IncomingWins { loser: None }
    );
    // Equal `modified`: the bytewise-greater text wins on every device.
    let one = text(A, "Aaa", 7);
    let two = text(A, "Bbb", 7);
    let (greater, lesser) = if one > two {
        (&one, &two)
    } else {
        (&two, &one)
    };
    assert!(matches!(
        merge_palette_record(A, greater, Some(lesser)),
        RecordMerge::IncomingWins { .. }
    ));
    assert!(matches!(
        merge_palette_record(A, lesser, Some(greater)),
        RecordMerge::LocalWins { .. }
    ));
}

#[test]
fn a_newer_or_damaged_text_is_skipped_and_the_id_must_be_the_key() {
    let local = text(A, "Local", 5);
    let newer = text(A, "x", 9).replace("format_version=2", "format_version=3");
    assert_eq!(
        merge_palette_record(A, &newer, Some(&local)),
        RecordMerge::SkipIncoming {
            reason: MergeReason::Newer
        }
    );
    assert_eq!(
        merge_palette_record(A, "GIMP Palette\n", Some(&local)),
        RecordMerge::SkipIncoming {
            reason: MergeReason::Damaged
        }
    );
    // A text of another id than its key is damage.
    assert_eq!(
        merge_palette_record(B, &local, None),
        RecordMerge::SkipIncoming {
            reason: MergeReason::Damaged
        }
    );
}

fn library(records: &[PaletteRecord]) -> PaletteLibrary {
    let files: Vec<(String, String)> = records
        .iter()
        .map(|r| (format!("{}.gpl", r.id), write_store(r)))
        .collect();
    PaletteLibrary::load(&files, 0, None)
}

#[test]
fn the_conflict_name_is_cut_to_32_characters_and_made_unique() {
    let mut lib = library(&[record(A, "Workshop", 1)]);
    assert_eq!(lib.conflict_name("Workshop"), "Workshop (conflict)");
    let (edit, original) = lib
        .add_conflict_copy(A, FRESH, &text(A, "Workshop", 3), 50)
        .unwrap();
    assert_eq!(original, "Workshop");
    assert_eq!(edit.writes.len(), 1);
    assert_eq!(lib.palette(FRESH).unwrap().name, "Workshop (conflict)");
    assert_eq!(lib.conflict_name("Workshop"), "Workshop (conflict) 2");
    let long = "x".repeat(32);
    let name = lib.conflict_name(&long);
    assert_eq!(name.chars().count(), 32);
    assert!(name.ends_with(" (conflict)"));
    let long_lib = library(&[record(A, &long, 1)]);
    assert!(long_lib.conflict_name(&long).chars().count() <= 32);
    // The copy does not change the active palette and keeps the loser's entries.
    assert_eq!(lib.active_id(), None);
    assert_eq!(lib.palette(FRESH).unwrap().entries.len(), 1);
    assert!(lib.add_conflict_copy(A, B, "not a palette", 60).is_none());
}

#[test]
fn an_arriving_winner_replaces_or_adds_without_touching_the_active_palette() {
    let choice = r#"{"format_version":1,"active":"6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f"}"#;
    let files = vec![(format!("{A}.gpl"), text(A, "One", 1))];
    let mut lib = PaletteLibrary::load(&files, 0, Some(choice));
    assert!(lib.put_text(A, &text(A, "One renamed", 9)));
    assert_eq!(lib.palette(A).unwrap().name, "One renamed");
    assert!(lib.put_text(B, &text(B, "Two", 9)));
    assert_eq!(lib.active_id(), Some(A));
    assert_eq!(lib.texts().len(), 2);
    assert!(
        !lib.put_text(B, "garbage"),
        "an unreadable text is left alone"
    );
    assert_eq!(lib.text(B), Some(text(B, "Two", 9)));
}

#[test]
fn a_removal_picks_the_next_palette_when_the_active_one_goes() {
    let choice = r#"{"format_version":1,"active":"6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f"}"#;
    let files = vec![
        (format!("{A}.gpl"), text(A, "One", 1)),
        (format!("{B}.gpl"), write_store(&record(B, "Two", 2))),
    ];
    let mut lib = PaletteLibrary::load(&files, 0, Some(choice));
    let edit = lib.remove_synced(A).unwrap();
    assert_eq!(edit.writes.len(), 1);
    assert_eq!(lib.active_id(), Some(B));
    assert!(lib.remove_synced(A).is_none());
}
