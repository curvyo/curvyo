//! `specs/yccg-cloud` PR c1 (plan C1.1, C1.2; criteria 45, 56): a document's summary registers in
//! the workspace list and a workspace's summary in the devices list's `summaries` map, both in
//! `format_version` 1, both kept under concurrent writes of other devices.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{
    ByteCount, Created, DEVICES_LIST_FORMAT_VERSION, DevicesList, DocumentSummary, EntryKind,
    ListError, UnixMillis, WORKSPACE_LIST_FORMAT_VERSION, WorkspaceList, WorkspaceSummary,
};
use loro::{LoroDoc, LoroValue, ValueOrContainer};

const W1: [u8; 16] = [0x11; 16];
const W2: [u8; 16] = [0x22; 16];
const A: [u8; 32] = [0xa1; 32];

fn fixture(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn created(at: i64, tag: u8) -> Created {
    Created { at, id: [tag; 16] }
}

fn doc_summary(modified: i64, bytes: u64, pages: u32) -> DocumentSummary {
    DocumentSummary {
        modified: UnixMillis::new(modified),
        bytes: ByteCount(bytes),
        pages,
    }
}

fn sync_lists(a: &WorkspaceList, b: &WorkspaceList) {
    let to_b = a.export_updates(&b.version()).unwrap();
    let to_a = b.export_updates(&a.version()).unwrap();
    b.import_updates(&to_b).unwrap();
    a.import_updates(&to_a).unwrap();
}

fn sync_devices(a: &DevicesList, b: &DevicesList) {
    let to_b = a.export_updates(&b.version()).unwrap();
    let to_a = b.export_updates(&a.version()).unwrap();
    b.import_updates(&to_b).unwrap();
    a.import_updates(&to_a).unwrap();
}

fn summary_at(list: &WorkspaceList, path: &str) -> Option<DocumentSummary> {
    list.entries()
        .into_iter()
        .find(|entry| entry.path.join("/") == path)
        .unwrap_or_else(|| panic!("{path}"))
        .summary
}

/// A saved document carries its summary; a folder and an unsaved document none.
#[test]
fn a_document_summary_is_written_and_read() {
    let list = WorkspaceList::new(1);
    let sides = list.create_folder(None, "Sides", created(1, 1)).unwrap();
    let lid = list
        .create_document(Some(sides), "Lid", [0xd1; 16], created(2, 2))
        .unwrap();
    list.create_document(None, "Old", [0xd2; 16], created(3, 3))
        .unwrap();
    list.set_document_summary(lid, doc_summary(1_765_000_000_000, 4_200, 3))
        .unwrap();
    assert_eq!(
        summary_at(&list, "Sides/Lid"),
        Some(doc_summary(1_765_000_000_000, 4_200, 3))
    );
    assert_eq!(summary_at(&list, "Old"), None);
    assert_eq!(summary_at(&list, "Sides"), None);
    assert_eq!(
        list.set_document_summary(sides, doc_summary(1, 1, 1)),
        Err(ListError::NotFound),
        "a folder has no summary"
    );
    list.delete(lid, "ana", 9).unwrap();
    assert_eq!(
        list.set_document_summary(lid, doc_summary(1, 1, 1)),
        Err(ListError::NotFound)
    );
    assert_eq!(
        list.set_document_summary(
            list.find_document([0xd2; 16]).unwrap(),
            doc_summary(1, u64::MAX, 1)
        ),
        Err(ListError::Encode),
        "a size that does not fit"
    );
}

/// Criterion 56b: a rename on one device and a save on another of the same document within one
/// second keep both the new name and the new summary.
#[test]
fn a_concurrent_rename_keeps_the_summary() {
    let a = WorkspaceList::new(1);
    let lid = a
        .create_document(None, "Lid", [0xd1; 16], created(1, 1))
        .unwrap();
    a.set_document_summary(lid, doc_summary(1_000, 10, 1))
        .unwrap();
    let b = WorkspaceList::new(2);
    sync_lists(&a, &b);
    a.rename(lid, "Top").unwrap();
    b.set_document_summary(lid, doc_summary(2_000, 20, 2))
        .unwrap();
    sync_lists(&a, &b);
    for list in [&a, &b] {
        assert_eq!(summary_at(list, "Top"), Some(doc_summary(2_000, 20, 2)));
    }
    // A move keeps them too.
    let box_ = a.create_folder(None, "Box", created(3, 3)).unwrap();
    a.move_to(lid, Some(box_)).unwrap();
    sync_lists(&a, &b);
    assert_eq!(summary_at(&b, "Box/Top"), Some(doc_summary(2_000, 20, 2)));
}

/// Criterion 56a: two devices saving two documents at once keep both summaries.
#[test]
fn two_devices_saving_two_documents_keep_both() {
    let a = WorkspaceList::new(1);
    let lid = a
        .create_document(None, "Lid", [0xd1; 16], created(1, 1))
        .unwrap();
    let side = a
        .create_document(None, "Side", [0xd2; 16], created(2, 2))
        .unwrap();
    let b = WorkspaceList::new(2);
    sync_lists(&a, &b);
    a.set_document_summary(lid, doc_summary(5_000, 100, 1))
        .unwrap();
    b.set_document_summary(side, doc_summary(5_001, 200, 2))
        .unwrap();
    sync_lists(&a, &b);
    for list in [&a, &b] {
        assert_eq!(summary_at(list, "Lid"), Some(doc_summary(5_000, 100, 1)));
        assert_eq!(summary_at(list, "Side"), Some(doc_summary(5_001, 200, 2)));
        assert_eq!(
            WorkspaceSummary::of(list),
            WorkspaceSummary {
                modified: Some(UnixMillis::new(5_001)),
                bytes: Some(ByteCount(300)),
                documents: Some(2),
            }
        );
    }
}

/// The A1 rule: `documents` always, `bytes` only when every visible document has its registers,
/// `modified` the newest; deleted documents do not count.
#[test]
fn a_workspace_summary_shows_only_values_it_has() {
    let list = WorkspaceList::new(1);
    // An empty workspace: no document lacks a size, so the sum is a true zero.
    assert_eq!(
        WorkspaceSummary::of(&list),
        WorkspaceSummary {
            modified: None,
            bytes: Some(ByteCount(0)),
            documents: Some(0),
        }
    );
    let folder = list.create_folder(None, "Sides", created(1, 1)).unwrap();
    let lid = list
        .create_document(Some(folder), "Lid", [0xd1; 16], created(2, 2))
        .unwrap();
    let old = list
        .create_document(None, "Old", [0xd2; 16], created(3, 3))
        .unwrap();
    list.set_document_summary(lid, doc_summary(7_000, 50, 1))
        .unwrap();
    assert_eq!(
        WorkspaceSummary::of(&list),
        WorkspaceSummary {
            modified: Some(UnixMillis::new(7_000)),
            bytes: None,
            documents: Some(2),
        },
        "Old has no size yet: no partial sum"
    );
    list.delete(old, "ana", 9).unwrap();
    assert_eq!(
        WorkspaceSummary::of(&list),
        WorkspaceSummary {
            modified: Some(UnixMillis::new(7_000)),
            bytes: Some(ByteCount(50)),
            documents: Some(1),
        }
    );
}

/// The read rule of today's list reader for the visible entries: `kind`, `name`, `document`,
/// `created`, `deleted`; every other key is ignored.
fn old_reader_entries(bytes: &[u8]) -> Vec<(String, Option<Vec<u8>>)> {
    let doc = LoroDoc::new();
    doc.import(bytes).unwrap();
    assert!(
        matches!(
            doc.get_map("workspace").get("format_version"),
            Some(ValueOrContainer::Value(LoroValue::I64(1)))
        ),
        "the format stays 1"
    );
    let tree = doc.get_tree("list");
    let mut out = Vec::new();
    for id in tree.nodes() {
        let LoroValue::Map(meta) = tree.get_meta(id).unwrap().get_value() else {
            continue;
        };
        let Some(LoroValue::String(name)) = meta.get("name") else {
            continue;
        };
        let document = match meta.get("document") {
            Some(LoroValue::Binary(id)) => Some(id.to_vec()),
            _ => None,
        };
        out.push((name.to_string(), document));
    }
    out.sort();
    out
}

/// The golden `list_v1_summaries.loro` (regenerate with `UPDATE_C1_FIXTURES=1`): format 1 with
/// summary registers; the reader of a build before c1 reads the same entries, this build reads
/// the summaries too.
#[test]
fn golden_list_v1_summaries() {
    let path = fixture("list_v1_summaries.loro");
    if std::env::var_os("UPDATE_C1_FIXTURES").is_some() {
        let list = WorkspaceList::new(1);
        let sides = list.create_folder(None, "Sides", created(1, 1)).unwrap();
        let lid = list
            .create_document(Some(sides), "Lid", [0xd1; 16], created(2, 2))
            .unwrap();
        list.create_document(None, "Plain", [0xd3; 16], created(3, 3))
            .unwrap();
        list.set_document_summary(lid, doc_summary(1_765_000_000_000, 4_200_000, 3))
            .unwrap();
        std::fs::write(&path, list.snapshot().unwrap()).unwrap();
    }
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(WORKSPACE_LIST_FORMAT_VERSION, 1);
    assert_eq!(
        old_reader_entries(&bytes),
        vec![
            ("Lid".to_owned(), Some(vec![0xd1; 16])),
            ("Plain".to_owned(), Some(vec![0xd3; 16])),
            ("Sides".to_owned(), None),
        ]
    );
    let list = WorkspaceList::from_snapshot(5, &bytes).unwrap();
    let rows: Vec<(String, EntryKind, Option<DocumentSummary>)> = list
        .entries()
        .into_iter()
        .map(|e| (e.path.join("/"), e.kind, e.summary))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("Sides".to_owned(), EntryKind::Folder, None),
            (
                "Sides/Lid".to_owned(),
                EntryKind::Document,
                Some(doc_summary(1_765_000_000_000, 4_200_000, 3))
            ),
            ("Plain".to_owned(), EntryKind::Document, None),
        ]
    );
    // A list written before c1 reads with no summaries.
    let old =
        WorkspaceList::from_snapshot(5, &std::fs::read(fixture("list_v1.loro")).unwrap()).unwrap();
    assert!(old.entries().iter().all(|e| e.summary.is_none()));
}

fn ws_summary(modified: i64, bytes: u64, documents: u32) -> WorkspaceSummary {
    WorkspaceSummary {
        modified: Some(UnixMillis::new(modified)),
        bytes: Some(ByteCount(bytes)),
        documents: Some(documents),
    }
}

/// A summary is written once per change and read back; each field may be absent.
#[test]
fn a_workspace_summary_round_trips_in_the_devices_list() {
    let list = DevicesList::new(1);
    assert_eq!(list.summary(&W1), None);
    assert!(list.set_summary(W1, &ws_summary(9_000, 4_200, 6)).unwrap());
    assert!(
        !list.set_summary(W1, &ws_summary(9_000, 4_200, 6)).unwrap(),
        "the same values are not written again"
    );
    let partial = WorkspaceSummary {
        modified: None,
        bytes: None,
        documents: Some(2),
    };
    assert!(list.set_summary(W2, &partial).unwrap());
    assert_eq!(
        list.summaries(),
        vec![(W1, ws_summary(9_000, 4_200, 6)), (W2, partial)]
    );
    assert_eq!(list.summary(&W2), Some(partial));
    assert!(
        list.workspaces().is_empty(),
        "a summary switches nothing on"
    );
}

/// A1: the first summary is written only when there is none.
#[test]
fn a_missing_summary_is_written_once_from_the_list() {
    let devices = DevicesList::new(1);
    let workspace = WorkspaceList::new(2);
    let lid = workspace
        .create_document(None, "Lid", [0xd1; 16], created(1, 1))
        .unwrap();
    workspace
        .set_document_summary(lid, doc_summary(3_000, 70, 1))
        .unwrap();
    assert!(devices.write_missing_summary(W1, &workspace).unwrap());
    assert_eq!(devices.summary(&W1), Some(ws_summary(3_000, 70, 1)));
    workspace
        .set_document_summary(lid, doc_summary(4_000, 80, 1))
        .unwrap();
    assert!(
        !devices.write_missing_summary(W1, &workspace).unwrap(),
        "only a missing one"
    );
    assert_eq!(devices.summary(&W1), Some(ws_summary(3_000, 70, 1)));
}

/// Criterion 56 and the architect's correction of ADR 17n3 decision 3: a summary written after
/// a save never undoes a switch-off another device wrote at the same time.
#[test]
fn a_concurrent_switch_off_is_never_undone_by_a_summary() {
    let a = DevicesList::new(1);
    let b = DevicesList::new(2);
    a.switch_workspace(W1, "Box job", true).unwrap();
    sync_devices(&a, &b);
    a.switch_workspace(W1, "Box job", false).unwrap();
    b.set_summary(W1, &ws_summary(5_000, 10, 1)).unwrap();
    sync_devices(&a, &b);
    for list in [&a, &b] {
        let workspace = list.workspace(&W1).unwrap();
        assert!(!workspace.on, "still switched off");
        assert_eq!(list.summary(&W1), Some(ws_summary(5_000, 10, 1)));
    }
}

/// Criterion 56a: two devices saving two workspaces within one second: both rows show their own
/// values on every device.
#[test]
fn two_workspaces_summaries_written_at_once_keep_both() {
    let a = DevicesList::new(1);
    let b = DevicesList::new(2);
    a.set_summary(W1, &ws_summary(5_000, 10, 1)).unwrap();
    b.set_summary(W2, &ws_summary(5_500, 20, 2)).unwrap();
    sync_devices(&a, &b);
    for list in [&a, &b] {
        assert_eq!(
            list.summaries(),
            vec![
                (W1, ws_summary(5_000, 10, 1)),
                (W2, ws_summary(5_500, 20, 2))
            ]
        );
    }
}

/// Entries of another shape hide only themselves; fields of another shape read as absent.
#[test]
fn odd_summary_entries_read_as_absent() {
    let list = DevicesList::new(1);
    list.set_summary(W1, &ws_summary(5_000, 10, 1)).unwrap();
    let bytes = list.snapshot().unwrap();
    let doc = LoroDoc::new();
    doc.import(&bytes).unwrap();
    let summaries = doc.get_map("summaries");
    summaries.insert("not-hex", LoroValue::from(1_i64)).unwrap();
    let mut odd = std::collections::HashMap::new();
    odd.insert("modified".to_owned(), LoroValue::from("soon"));
    odd.insert("bytes".to_owned(), LoroValue::from(-5_i64));
    odd.insert("documents".to_owned(), LoroValue::from(3_i64));
    summaries
        .insert(&"22".repeat(16), LoroValue::from(odd))
        .unwrap();
    doc.commit();
    let read =
        DevicesList::from_snapshot(3, &doc.export(loro::ExportMode::Snapshot).unwrap()).unwrap();
    assert_eq!(
        read.summaries(),
        vec![
            (W1, ws_summary(5_000, 10, 1)),
            (
                W2,
                WorkspaceSummary {
                    modified: None,
                    bytes: None,
                    documents: Some(3),
                }
            )
        ]
    );
}

/// The read rule of a build before c1 (`devices_list.rs` before this PR): `devices` and
/// `workspaces`; every other map is ignored.
fn workspaces_before_c1(bytes: &[u8]) -> Vec<(String, bool)> {
    let doc = LoroDoc::new();
    doc.import(bytes).unwrap();
    assert!(
        matches!(
            doc.get_map("group").get("format_version"),
            Some(ValueOrContainer::Value(LoroValue::I64(1)))
        ),
        "the format stays 1"
    );
    let mut out = Vec::new();
    doc.get_map("workspaces").for_each(|key, value| {
        if let ValueOrContainer::Value(LoroValue::Map(fields)) = value
            && let Some(LoroValue::Bool(on)) = fields.get("on")
        {
            out.push((key.to_owned(), *on));
        }
    });
    out.sort();
    out
}

/// The golden `devices_list_v1_summaries.loro` (regenerate with `UPDATE_C1_FIXTURES=1`): format 1
/// with a `summaries` map; a build before c1 reads its devices and workspaces unchanged.
#[test]
fn golden_devices_list_v1_summaries() {
    let path = fixture("devices_list_v1_summaries.loro");
    if std::env::var_os("UPDATE_C1_FIXTURES").is_some() {
        let list = DevicesList::new(1);
        list.set_label(A, "Workshop").unwrap();
        list.switch_workspace(W1, "Box job", true).unwrap();
        list.switch_workspace(W2, "Poster", false).unwrap();
        list.set_summary(W1, &ws_summary(1_765_000_000_000, 4_200_000, 6))
            .unwrap();
        list.set_summary(
            W2,
            &WorkspaceSummary {
                modified: None,
                bytes: None,
                documents: Some(1),
            },
        )
        .unwrap();
        std::fs::write(&path, list.snapshot().unwrap()).unwrap();
    }
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(DEVICES_LIST_FORMAT_VERSION, 1);
    assert_eq!(
        workspaces_before_c1(&bytes),
        vec![("11".repeat(16), true), ("22".repeat(16), false)]
    );
    let list = DevicesList::from_snapshot(5, &bytes).unwrap();
    assert_eq!(list.label(&A).as_deref(), Some("Workshop"));
    assert_eq!(list.switched_on(), vec![W1]);
    assert_eq!(
        list.summary(&W1),
        Some(ws_summary(1_765_000_000_000, 4_200_000, 6))
    );
    assert_eq!(list.summary(&W2).unwrap().documents, Some(1));
    // A list written before c1 has none.
    let old =
        DevicesList::from_snapshot(5, &std::fs::read(fixture("devices_list_v1.loro")).unwrap())
            .unwrap();
    assert_eq!(old.summaries(), Vec::new());
}
