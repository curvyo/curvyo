//! Generator presets in the maker's library list (`specs/0151-generator-ui-polish` slice 3, ADR
//! 0105 decision 4): a fourth map `generator_presets` in the same list, the list format unchanged,
//! a replica that never touches the map keeps it through snapshots and machine edits.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{
    LIBRARY_LIST_FORMAT_VERSION, LibraryKind, LibraryList, LibraryListError, MAX_PRESET_TEXT_BYTES,
};

const MACHINE: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";
const PRESET: &str = "0b6c3f1e-2a4d-4b8e-9c7f-1d2e3f4a5b6c";
const PRESET_TEXT: &str = "{\"format_version\": 1, \"name\": \"ZQX-PRESET-7731\"}";

/// The map survives `snapshot_state`, `from_snapshot` and machine edits of replicas that only
/// ever write machines, and the list format stays the base version without fonts.
#[test]
fn presets_survive_replicas_that_never_touch_them() {
    let a = LibraryList::new(1);
    a.set(LibraryKind::GeneratorPreset, PRESET, PRESET_TEXT)
        .unwrap();
    let b = LibraryList::from_snapshot(2, &a.snapshot_state().unwrap()).unwrap();
    b.set(LibraryKind::Machine, MACHINE, "{}").unwrap();
    b.remove(LibraryKind::Machine, MACHINE).unwrap();
    let c = LibraryList::from_snapshot(3, &b.snapshot_state().unwrap()).unwrap();
    let entry = c.entry(LibraryKind::GeneratorPreset, PRESET).unwrap();
    assert!(entry.sync);
    assert_eq!(entry.text.as_deref(), Some(PRESET_TEXT));
    assert_eq!(c.entries(LibraryKind::Machine), Vec::new());
    // Another replica that held the list before still reads it: the format did not move.
    let old = LibraryList::new(4);
    old.import_updates(&c.export_updates(&old.version()).unwrap())
        .unwrap();
    assert_eq!(LIBRARY_LIST_FORMAT_VERSION, 2);
}

/// ADR 0105 decision 4: a preset entry holds at most 64 KiB of text.
#[test]
fn a_preset_text_over_64_kib_is_refused() {
    let list = LibraryList::new(1);
    let over = "x".repeat(MAX_PRESET_TEXT_BYTES + 1);
    assert_eq!(
        list.set(LibraryKind::GeneratorPreset, PRESET, &over),
        Err(LibraryListError::TooLarge)
    );
    assert_eq!(list.entries(LibraryKind::GeneratorPreset), Vec::new());
}
