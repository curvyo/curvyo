//! Tester acceptance cases for `specs/tqjr-loro-1-21/specification.md` (loro 1.20.0 to 1.21.2),
//! written from the criteria before the implementation was read: the state-only library snapshot
//! of a replica with its own history, machines, materials and fonts (criteria 3, 4), a newer
//! format and garbage still refused (criteria 3, 4), the plain save of every golden project file
//! keeping its document bytes (criteria 5, 6), a migrated open, an undo and a history wipe (criteria
//! 5, 11), and the committed 1.20.0 fixtures read and merged in both orders (criteria 8, 9).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::similar_names,
    missing_docs
)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{Cursor, Read};
use std::path::PathBuf;

use curvyo_document_core::{
    AssetHash, CuttableChoice, Document, FontDetails, FontEntryKind, Length, LibraryKind,
    LibraryList, LibraryListError, NodeId, Point, RectBounds, StepRef, pack, unpack,
};
use loro::{ExportMode, LoroDoc};

const MACHINE: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";
const OTHER_MACHINE: &str = "0b6c3f1e-2a4d-4b8e-9c7f-1d2e3f4a5b6c";
const MATERIAL: &str = "5d4e3f2a-1b0c-4a9d-8e7f-2c3b4a596875";

const MACHINE_TEXT: &str = "{
  \"format_version\": 4,
  \"id\": \"6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f\",
  \"kind\": \"laser\",
  \"modified\": 1765000000000,
  \"name\": \"ZQX-MACH-7731\",
  \"work_area_mm\": { \"width\": 600.0, \"height\": 400.0 },
  \"origin\": \"top_left\",
  \"max_feed_mm_per_min\": 12000,
  \"max_power\": 255,
  \"laser_mode\": false,
  \"motorised_z\": false,
  \"connection\": {
    \"connector_address\": \"192.168.1.40:8080\",
    \"controller_port\": \"/dev/ttyUSB0\",
    \"baud_rate\": 115200
  },
  \"fixtures\": []
}";
const MATERIAL_TEXT: &str = "{
  \"format_version\": 2,
  \"id\": \"5d4e3f2a-1b0c-4a9d-8e7f-2c3b4a596875\",
  \"kind\": \"laser\",
  \"modified\": 1765000000000,
  \"name\": \"ZQX-MAT-7731\",
  \"thickness_mm\": 3.0,
  \"lasers\": [],
  \"tests\": [],
  \"history\": []
}";

const MARKERS: [&str; 4] = [
    "ZQX-FONT-7731",
    "ZQX-MACH-7731",
    "ZQX-MAT-7731",
    "ZQX-TAG-7731",
];

// ---- helpers --------------------------------------------------------------------------------

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(fixture_path(name)).unwrap_or_else(|e| panic!("reading {name}: {e}"))
}

/// The `.curvyo` files of the fixtures folder, sorted by name.
fn curvyo_files() -> Vec<(String, Vec<u8>)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut out: Vec<(String, Vec<u8>)> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("curvyo"))
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read(&p).unwrap(),
            )
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn members(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|i| {
            let mut file = archive.by_index(i).unwrap();
            let mut content = Vec::new();
            file.read_to_end(&mut content).unwrap();
            (file.name().unwrap().to_string(), content)
        })
        .collect()
}

/// The `document.loro` member: the document bytes that a plain save must keep (criterion 5).
fn document_loro(bytes: &[u8]) -> Vec<u8> {
    members(bytes)
        .remove("document.loro")
        .expect("a .curvyo file holds document.loro")
}

fn rect(d: &Document, x: f64) -> NodeId {
    d.create_rect(RectBounds {
        origin: Point::new(x, 10.0),
        width: Length::from_mm(10.0),
        height: Length::from_mm(10.0),
    })
}

fn last_step(d: &Document) -> StepRef {
    d.own_steps().last().unwrap().step
}

fn sync_docs(from: &Document, to: &Document) {
    let bytes = from.export_updates(&to.version()).unwrap();
    to.import_updates(&bytes).unwrap();
}

fn hash(seed: u8) -> AssetHash {
    AssetHash::of(&[seed; 32])
}

fn font(name: &str) -> FontDetails {
    FontDetails {
        file_name: name.to_owned(),
        folder: None,
        size: 12_345,
        tags: vec!["ZQX-TAG-7731".to_owned()],
        favourite: true,
        cuttable: CuttableChoice::Yes,
        documents: Vec::new(),
        kind: FontEntryKind::File,
        stitch: None,
        origin: None,
    }
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w == needle.as_bytes())
}

fn sync_lists(a: &LibraryList, b: &LibraryList) {
    let to_b = a.export_updates(&b.version()).unwrap();
    let to_a = b.export_updates(&a.version()).unwrap();
    b.import_updates(&to_b).unwrap();
    a.import_updates(&to_a).unwrap();
}

/// Every machine, material, font and other record of a list, as read back.
fn everything(list: &LibraryList) -> String {
    let mut out = String::new();
    for kind in [
        LibraryKind::Machine,
        LibraryKind::Material,
        LibraryKind::GeneratorPreset,
        LibraryKind::Tool,
        LibraryKind::Palette,
    ] {
        let _ = write!(out, "{kind:?}={:?};", list.entries(kind));
    }
    let _ = write!(out, "fonts={:?}", list.font_entries());
    out
}

// ---- criteria 3, 4: the state-only library snapshot --------------------------------------------

/// Criterion 3: two replicas, each with its own history, take each other's state-only snapshot of
/// the library list (machines, materials, fonts); a third device gets the state of both.
#[test]
fn c3_two_replicas_with_own_history_take_a_state_snapshot_of_machines_materials_and_fonts() {
    let mut a = LibraryList::new(1);
    a.set(LibraryKind::Machine, MACHINE, MACHINE_TEXT).unwrap();
    a.font_set(&hash(1), &font("ZQX-FONT-7731.ttf")).unwrap();
    a.set(LibraryKind::Machine, OTHER_MACHINE, MACHINE_TEXT)
        .unwrap();
    let mut b = LibraryList::new(2);
    b.set(LibraryKind::Material, MATERIAL, MATERIAL_TEXT)
        .unwrap();
    b.font_set(&hash(2), &font("second.ttf")).unwrap();

    a.import_snapshot(1, &b.snapshot_state().unwrap())
        .expect("a state-only snapshot onto own history imports");
    assert_eq!(a.entries(LibraryKind::Material).len(), 1);
    assert_eq!(
        a.font_entries().len(),
        1,
        "the start-over takes the peer font list"
    );

    b.import_snapshot(2, &a.snapshot_state().unwrap())
        .expect("the other direction imports too");
    assert_eq!(
        everything(&a),
        everything(&b),
        "both replicas hold the same state"
    );

    let c = LibraryList::from_snapshot(3, &b.snapshot_state().unwrap())
        .expect("a third device starts from the state snapshot");
    assert_eq!(everything(&c), everything(&a));
    // Criterion 4: the state snapshot starts from the current state; a later update still merges.
    a.set(LibraryKind::Material, MATERIAL, MATERIAL_TEXT)
        .unwrap();
    sync_lists(&a, &c);
    assert_eq!(everything(&a), everything(&c));
}

/// Criterion 3 with the font variant on its own: a replica whose only own history is a font
/// takes the state snapshot of another list that has a font the first lacks.
#[test]
fn c3_a_font_list_with_unrelated_history_takes_a_state_snapshot() {
    let mut a = LibraryList::new(11);
    a.font_set(&hash(1), &font("one.ttf")).unwrap();
    let b = LibraryList::new(12);
    b.font_set(&hash(2), &font("two.ttf")).unwrap();
    b.font_set(&hash(3), &font("three.ttf")).unwrap();
    a.import_snapshot(11, &b.snapshot_state().unwrap()).unwrap();
    assert_eq!(a.font_entries().len(), 2);
    assert_eq!(a.font_entries(), b.font_entries());
}

/// Criterion 4: after a switch-off and a removal, the state snapshot holds none of the marker
/// strings, and a replica that starts from it has no record of the items.
#[test]
fn c4_a_state_snapshot_after_switch_off_and_removal_holds_no_marker_text() {
    let a = LibraryList::new(1);
    a.set(LibraryKind::Machine, MACHINE, MACHINE_TEXT).unwrap();
    a.set(LibraryKind::Material, MATERIAL, MATERIAL_TEXT)
        .unwrap();
    a.font_set(&hash(1), &font("ZQX-FONT-7731.ttf")).unwrap();
    // A second replica with its own history takes the snapshot first, so history is involved.
    let mut b = LibraryList::new(2);
    let mut own_font = font("own.ttf");
    own_font.tags.clear();
    b.font_set(&hash(9), &own_font).unwrap();
    b.import_snapshot(2, &a.snapshot_state().unwrap()).unwrap();
    a.switch_off(LibraryKind::Machine, MACHINE).unwrap();
    a.remove(LibraryKind::Material, MATERIAL).unwrap();
    a.font_switch_off(&hash(1)).unwrap();
    b.import_updates(&a.export_updates(&b.version()).unwrap())
        .unwrap();

    let state = a.snapshot_state().unwrap();
    for marker in MARKERS {
        assert!(!contains(&state, marker), "state snapshot holds {marker}");
    }
    let fresh = LibraryList::from_snapshot(3, &state).unwrap();
    for marker in MARKERS {
        assert!(!contains(&fresh.snapshot_state().unwrap(), marker));
    }
    assert!(fresh.entry(LibraryKind::Material, MATERIAL).is_none());
}

/// Criterion 3 and the format: a newer `format_version` in a state-only snapshot is still refused,
/// for a device with its own history too, and the refused import changes nothing.
#[test]
fn c3_a_newer_format_in_a_state_only_snapshot_is_refused_and_merges_nothing() {
    let newer = LoroDoc::new();
    newer.set_peer_id(9).unwrap();
    newer
        .get_map("library")
        .insert("format_version", 3)
        .unwrap();
    newer.commit();
    let bytes = newer.export(ExportMode::state_only(None)).unwrap();

    assert_eq!(
        LibraryList::from_snapshot(1, &bytes).map(|_| ()),
        Err(LibraryListError::FormatTooNew)
    );
    let mut own = LibraryList::new(2);
    own.set(LibraryKind::Machine, MACHINE, MACHINE_TEXT)
        .unwrap();
    let before = everything(&own);
    assert_eq!(
        own.import_snapshot(2, &bytes).map(|_| ()),
        Err(LibraryListError::FormatTooNew)
    );
    assert_eq!(
        everything(&own),
        before,
        "the refused snapshot changed nothing"
    );
}

/// Criterion 3: garbage bytes stay `Malformed`, for a fresh replica and for one with history, and
/// a cut-off state snapshot is refused rather than accepted.
#[test]
fn c3_garbage_and_a_cut_off_state_snapshot_stay_malformed() {
    let mut own = LibraryList::new(2);
    own.set(LibraryKind::Machine, MACHINE, MACHINE_TEXT)
        .unwrap();
    assert_eq!(
        LibraryList::from_snapshot(1, b"garbage bytes").map(|_| ()),
        Err(LibraryListError::Malformed)
    );
    assert_eq!(
        own.import_snapshot(2, b"garbage bytes").map(|_| ()),
        Err(LibraryListError::Malformed)
    );
    let source = LibraryList::new(3);
    source
        .set(LibraryKind::Material, MATERIAL, MATERIAL_TEXT)
        .unwrap();
    let state = source.snapshot_state().unwrap();
    let cut = &state[..state.len() / 2];
    assert!(
        own.import_snapshot(2, cut).is_err(),
        "a cut-off snapshot is refused"
    );
    assert_eq!(own.entries(LibraryKind::Material).len(), 0);
}

// ---- criteria 5, 6: the plain save keeps the document bytes ------------------------------------

/// Criteria 5 and 6: every golden project file opens with no step added, a plain save keeps the
/// document bytes byte for byte (except the migrating one), a save of the saved file is the same
/// again, and the content and history length are unchanged.
#[test]
fn c5_c6_every_golden_file_opens_quietly_and_a_plain_save_keeps_its_document_bytes() {
    let mut kept = 0;
    let mut not_saved = Vec::new();
    let mut migrated_on_open = Vec::new();
    let mut refused = Vec::new();
    for (name, bytes) in curvyo_files() {
        let Ok(d) = unpack(2, &bytes) else {
            refused.push(name);
            continue;
        };
        assert_eq!(d.own_step_count(), 0, "{name}: opening writes no step");
        let json = d.export_json().unwrap();
        let history = d.history_len();
        let saved = match pack(&d, "tqjr-tester") {
            Ok(saved) => saved,
            Err(err) => {
                assert!(d.is_view_only(), "{name}: a plain save failed: {err:?}");
                not_saved.push(name);
                continue;
            }
        };
        let reopened =
            unpack(3, &saved).unwrap_or_else(|e| panic!("{name}: saved file refused: {e:?}"));
        assert_eq!(
            reopened.export_json().unwrap(),
            json,
            "{name}: content changed"
        );
        assert_eq!(
            reopened.history_len(),
            history,
            "{name}: history length changed"
        );
        let again = pack(&reopened, "tqjr-tester").unwrap();
        assert_eq!(
            document_loro(&again),
            document_loro(&saved),
            "{name}: a second plain save changed the document bytes"
        );
        if document_loro(&saved) == document_loro(&bytes) {
            kept += 1;
            continue;
        }
        // The bytes differ: allowed only if the open itself wrote changes (a migration on open, no
        // step). Same frontiers with other bytes is a re-encoding, the failure to catch.
        let before = LoroDoc::new();
        before.import(&document_loro(&bytes)).unwrap();
        let after = LoroDoc::new();
        after.import(&document_loro(&saved)).unwrap();
        assert_ne!(
            before.oplog_frontiers(),
            after.oplog_frontiers(),
            "{name}: a plain save of an unchanged file re-encodes the document"
        );
        migrated_on_open.push(name);
    }
    eprintln!("tqjr: migrated on open: {migrated_on_open:?}");
    eprintln!("tqjr: refused by the reader: {refused:?}");
    eprintln!(
        "tqjr: {kept} golden files kept byte identical; not saved (view only): {not_saved:?}"
    );
    assert!(
        kept >= 100,
        "only {kept} golden files were checked byte for byte"
    );
}

/// Criterion 5, migration on open: a file migrated on open (page kinds) saves and reopens with the
/// migrated content, and the saved document bytes are not the opened ones (the migration is kept).
#[test]
fn c5_a_file_migrated_on_open_saves_with_the_migration() {
    let bytes = fixture("page_kinds_migration_v36.curvyo");
    let d = unpack(2, &bytes).unwrap();
    assert_eq!(d.own_step_count(), 0);
    let json = d.export_json().unwrap();
    let saved = pack(&d, "tqjr-tester").unwrap();
    let reopened = unpack(3, &saved).unwrap();
    assert_eq!(reopened.export_json().unwrap(), json);
    assert_ne!(
        document_loro(&saved),
        document_loro(&bytes),
        "the migrated document is saved; the pre-migration bytes must not come back"
    );
    let again = pack(&reopened, "tqjr-tester").unwrap();
    assert_eq!(document_loro(&again), document_loro(&saved));
}

/// Criterion 5 and 11, undo: an edit undone back to the opened state saves, reopens, and shows the
/// same content and history length as the open document.
#[test]
fn c5_c11_an_undo_back_to_the_opened_state_saves_and_reopens_the_same() {
    for name in ["valid.curvyo", "page_kinds_migration_v36.curvyo"] {
        let bytes = fixture(name);
        let d = unpack(2, &bytes).unwrap();
        rect(&d, 50.0);
        d.undo_step(last_step(&d)).unwrap();
        let saved = pack(&d, "tqjr-tester").unwrap();
        let reopened = unpack(3, &saved).unwrap();
        assert_eq!(
            reopened.export_json().unwrap(),
            d.export_json().unwrap(),
            "{name}: the saved undo state differs from the open one"
        );
        assert_eq!(
            reopened.history_len(),
            d.history_len(),
            "{name}: history differs"
        );
        let again = pack(&reopened, "tqjr-tester").unwrap();
        assert_eq!(
            document_loro(&again),
            document_loro(&saved),
            "{name}: re-save changed bytes"
        );
    }
}

/// Criterion 5: a real change is never answered with the opened bytes; the saved file holds it.
#[test]
fn c5_a_real_change_is_saved_and_the_opened_bytes_are_not_reused() {
    for name in [
        "valid.curvyo",
        "operation_defaults_v59.curvyo",
        "page_kinds_migration_v36.curvyo",
    ] {
        let bytes = fixture(name);
        let d = unpack(2, &bytes).unwrap();
        let before = d.export_json().unwrap();
        rect(&d, 60.0);
        let saved = pack(&d, "tqjr-tester").unwrap();
        let reopened = unpack(3, &saved).unwrap();
        assert_eq!(
            reopened.export_json().unwrap(),
            d.export_json().unwrap(),
            "{name}"
        );
        assert_ne!(
            reopened.export_json().unwrap(),
            before,
            "{name}: the change is missing"
        );
        assert_ne!(
            document_loro(&saved),
            document_loro(&bytes),
            "{name}: opened bytes reused"
        );
    }
}

/// Criteria 5 and 11, history wipe: a wiped open document saves the wiped log, never the opened
/// bytes, reopens with the same content and history, and saves again the same.
#[test]
fn c5_c11_a_history_wipe_is_saved_and_never_reuses_the_opened_bytes() {
    let with_history = {
        let d = unpack(2, &fixture("valid.curvyo")).unwrap();
        rect(&d, 70.0);
        pack(&d, "tqjr-tester").unwrap()
    };
    let mut d = unpack(2, &with_history).unwrap();
    assert!(d.history_len() > 0, "the input has history to wipe");
    let json = d.export_json().unwrap();
    d.wipe_history().unwrap();
    assert_eq!(d.export_json().unwrap(), json, "a wipe keeps the content");
    let saved = pack(&d, "tqjr-tester").unwrap();
    let reopened = unpack(4, &saved).unwrap();
    assert_eq!(
        reopened.history_len(),
        d.history_len(),
        "wiped history length"
    );
    assert_eq!(reopened.export_json().unwrap(), json);
    assert_ne!(
        document_loro(&saved),
        document_loro(&with_history),
        "the wiped file must not hold the unwiped log"
    );
    let again = pack(&reopened, "tqjr-tester").unwrap();
    assert_eq!(document_loro(&again), document_loro(&saved));
}

// ---- criteria 8, 9: the committed 1.20.0 fixtures are read and merged, both orders ----------

/// Criteria 8 and 9: a project document written by loro 1.20.0 (`loro_1_20_document_*.bin`) reads
/// from a cold start, its delta applies, and a local edit made before or after the delta converges
/// to the same content in both directions.
#[test]
fn c8_c9_a_document_written_by_loro_1_20_merges_in_both_orders() {
    let snapshot = fixture("loro_1_20_document_snapshot.bin");
    let updates = fixture("loro_1_20_document_updates.bin");

    let x = Document::from_snapshot(2, &snapshot).expect("1.20 snapshot reads");
    x.import_updates(&updates)
        .expect("1.20 delta applies after the snapshot");
    rect(&x, 80.0);

    let y = Document::from_snapshot(3, &snapshot).unwrap();
    rect(&y, 90.0);
    y.import_updates(&updates)
        .expect("1.20 delta applies after a local edit");

    sync_docs(&x, &y);
    sync_docs(&y, &x);
    assert_eq!(x.export_json().unwrap(), y.export_json().unwrap());

    let reopened = unpack(5, &pack(&x, "tqjr-tester").unwrap()).unwrap();
    assert_eq!(reopened.export_json().unwrap(), x.export_json().unwrap());
}

/// Criteria 8 and 9: the library list written by loro 1.20.0 reads from a cold start, its delta
/// applies, and two replicas that merge it agree in both orders, with the entries it carries.
#[test]
fn c8_c9_a_library_list_written_by_loro_1_20_merges_in_both_orders() {
    let state = fixture("loro_1_20_library_state.bin");
    let updates = fixture("loro_1_20_library_updates.bin");

    let p = LibraryList::from_snapshot(1, &state).expect("1.20 library state reads");
    p.import_updates(&updates)
        .expect("1.20 library delta applies");
    let carried = p.entries(LibraryKind::Machine).len()
        + p.entries(LibraryKind::Material).len()
        + p.font_entries().len();
    assert!(carried > 0, "the 1.20 fixture carries library entries");

    let q = LibraryList::from_snapshot(2, &state).unwrap();
    q.set(LibraryKind::Material, MATERIAL, MATERIAL_TEXT)
        .unwrap();
    q.import_updates(&updates).unwrap();
    sync_lists(&p, &q);
    assert_eq!(everything(&p), everything(&q));
    assert_eq!(p.entries(LibraryKind::Material).len(), 1);
}
