//! Bytes written by loro 1.20.0 (`tests/fixtures/loro_1_20_*.bin`) are read and merged by the
//! current build (`specs/tqjr-loro-1-21`, criteria 8 to 10). The fixtures were written once on the
//! 1.20.0 lock with `CURVYO_WRITE_LORO_1_20_FIXTURES=1 cargo nextest run -E 'test(loro_1_20_bytes)'`;
//! the test only rewrites them under that variable, so a build never replaces them by accident.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

use curvyo_document_core::{Document, Length, LibraryKind, LibraryList, Point, RectBounds};

const MACHINE: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";
const MATERIAL: &str = "5d4e3f2a-1b0c-4a9d-8e7f-2c3b4a596875";
const MACHINE_TEXT: &str = "{\"id\":\"6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f\",\"name\":\"M\"}";
const MATERIAL_TEXT: &str = "{\"id\":\"5d4e3f2a-1b0c-4a9d-8e7f-2c3b4a596875\",\"name\":\"T\"}";

fn path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn read(name: &str) -> Vec<u8> {
    std::fs::read(path(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn rect(d: &Document, x: f64) {
    let _ = d.create_rect(RectBounds {
        origin: Point::new(x, 10.0),
        width: Length::from_mm(10.0),
        height: Length::from_mm(10.0),
    });
}

/// Whether the fixtures are rewritten now (only on the 1.20.0 lock).
fn writing() -> bool {
    std::env::var_os("CURVYO_WRITE_LORO_1_20_FIXTURES").is_some()
}

fn write_document_fixtures() {
    let d = Document::new(1);
    rect(&d, 0.0);
    let base = d.version();
    std::fs::write(
        path("loro_1_20_document_snapshot.bin"),
        d.export_loro_snapshot().unwrap(),
    )
    .unwrap();
    rect(&d, 20.0);
    std::fs::write(
        path("loro_1_20_document_updates.bin"),
        d.export_updates(&base).unwrap(),
    )
    .unwrap();
}

fn write_library_fixtures() {
    let list = LibraryList::new(1);
    list.set(LibraryKind::Machine, MACHINE, MACHINE_TEXT)
        .unwrap();
    let before = list.version();
    list.set(LibraryKind::Material, MATERIAL, MATERIAL_TEXT)
        .unwrap();
    std::fs::write(
        path("loro_1_20_library_updates.bin"),
        list.export_updates(&before).unwrap(),
    )
    .unwrap();
    std::fs::write(
        path("loro_1_20_library_state.bin"),
        list.snapshot_state().unwrap(),
    )
    .unwrap();
}

#[test]
fn a_document_of_1_20_opens_and_merges_with_a_new_edit_in_either_order() {
    if writing() {
        write_document_fixtures();
    }
    let snapshot = read("loro_1_20_document_snapshot.bin");
    let updates = read("loro_1_20_document_updates.bin");

    let first = Document::from_snapshot(2, &snapshot).unwrap();
    assert_eq!(first.object_ids().len(), 1);
    rect(&first, 40.0);
    first.import_updates(&updates).unwrap();
    assert_eq!(first.object_ids().len(), 3);

    // The delta first, then the own edit.
    let second = Document::from_snapshot(3, &snapshot).unwrap();
    second.import_updates(&updates).unwrap();
    rect(&second, 40.0);
    assert_eq!(second.object_ids().len(), 3);

    // Both edits exchanged: the replicas converge.
    let a = first.export_updates(&second.version()).unwrap();
    let b = second.export_updates(&first.version()).unwrap();
    second.import_updates(&a).unwrap();
    first.import_updates(&b).unwrap();
    assert_eq!(first.export_json().unwrap(), second.export_json().unwrap());
    assert_eq!(first.object_ids().len(), 4);
}

#[test]
fn a_state_only_library_snapshot_of_1_20_is_taken_by_a_device_with_its_own_history() {
    if writing() {
        write_library_fixtures();
    }
    let state = read("loro_1_20_library_state.bin");
    let updates = read("loro_1_20_library_updates.bin");

    // A device that holds its own history: the snapshot is taken, not refused.
    let mut own = LibraryList::new(7);
    own.set(LibraryKind::Machine, MACHINE, MACHINE_TEXT)
        .unwrap();
    own.import_snapshot(8, &state).unwrap();
    assert_eq!(own.entries(LibraryKind::Machine).len(), 1);
    assert_eq!(own.entries(LibraryKind::Material).len(), 1);

    // A device without history starts from the state and then takes the later delta.
    let fresh = LibraryList::from_snapshot(9, &state).unwrap();
    fresh.import_updates(&updates).unwrap();
    assert_eq!(fresh.entries(LibraryKind::Material).len(), 1);
}
