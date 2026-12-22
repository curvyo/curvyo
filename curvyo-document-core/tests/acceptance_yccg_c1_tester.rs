//! Acceptance tests of the yccg c1 summary rules (`specs/yccg-cloud/specification.md` criteria
//! 45 a to c, the summary the File tab's row takes its size, time and count from).
//!
//! Written from the specification before the production code was read. Runs against: the pure
//! core (`WorkspaceList` and `WorkspaceSummary::of`), no server, no clock, no I/O.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{Created, WorkspaceList, WorkspaceSummary};

fn created(at: i64, id: u8) -> Created {
    Created { at, id: [id; 16] }
}

/// Criterion 45 a: the summary counts the workspace's documents, one row each.
#[test]
fn c1_45a_summary_counts_the_documents_of_a_workspace() {
    let list = WorkspaceList::new(1);
    list.create_document(None, "Lid kit", [1; 16], created(1_700_000_000, 1))
        .unwrap();
    list.create_document(None, "Box job", [2; 16], created(1_700_000_001, 2))
        .unwrap();
    let summary = WorkspaceSummary::of(&list);
    assert_eq!(summary.documents, Some(2), "{summary:?}");
}

/// Criterion 45 c: a workspace nobody has saved since the summary began has no time and no size
/// in its summary: absent, not zero.
#[test]
fn c1_45c_a_workspace_nobody_saved_has_no_time_and_no_size() {
    let list = WorkspaceList::new(1);
    list.create_document(None, "Lid kit", [3; 16], created(1_700_000_000, 3))
        .unwrap();
    let summary = WorkspaceSummary::of(&list);
    assert_eq!(summary.documents, Some(1));
    assert_eq!(
        summary.modified, None,
        "a time with nothing saved: {summary:?}"
    );
    assert_eq!(
        summary.bytes, None,
        "a size with nothing saved: {summary:?}"
    );
}

/// Criterion 56 d: renaming a document leaves the count of the summary as it was.
#[test]
fn c1_56d_renaming_keeps_the_document_count() {
    let list = WorkspaceList::new(1);
    let node = list
        .create_document(None, "Lid kit", [4; 16], created(1_700_000_000, 4))
        .unwrap();
    list.rename(node, "Lid kit v2").unwrap();
    assert_eq!(WorkspaceSummary::of(&list).documents, Some(1));
}
