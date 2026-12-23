//! `specs/yccg-cloud` PR c2 stage 4 (plan C2.3; criteria 46, 48): a document node's `thumb`
//! register, the 16-byte hash of its sealed thumbnail blob, written with the save's summary in one
//! commit; the list's `format_version` stays 1 and an older reader ignores it.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{
    ByteCount, Created, DocumentSummary, UnixMillis, WORKSPACE_LIST_FORMAT_VERSION, WorkspaceList,
};

const HASH: [u8; 16] = [0x7c; 16];

fn fixture(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn created(at: i64, tag: u8) -> Created {
    Created { at, id: [tag; 16] }
}

fn summary(modified: i64) -> DocumentSummary {
    DocumentSummary {
        modified: UnixMillis::new(modified),
        bytes: ByteCount(4_200),
        pages: 1,
    }
}

fn thumbs(list: &WorkspaceList) -> Vec<(String, Option<[u8; 16]>)> {
    list.entries()
        .into_iter()
        .filter(|e| e.document.is_some())
        .map(|e| (e.path.join("/"), e.thumb))
        .collect()
}

#[test]
fn a_save_writes_its_thumb_with_the_summary_and_one_without_keeps_the_earlier() {
    let list = WorkspaceList::new(1);
    let lid = list
        .create_document(None, "Lid", [0xd1; 16], created(1, 1))
        .unwrap();
    assert_eq!(thumbs(&list), vec![("Lid".to_owned(), None)]);
    let before = list.version();
    list.set_document_saved(lid, summary(10), Some(HASH))
        .unwrap();
    let after_first = list.version();
    assert_ne!(before, after_first);
    assert_eq!(thumbs(&list), vec![("Lid".to_owned(), Some(HASH))]);
    // A save that made no thumbnail (an older build's, or none drawn) leaves the register.
    list.set_document_saved(lid, summary(20), None).unwrap();
    list.set_document_summary(lid, summary(30)).unwrap();
    assert_eq!(thumbs(&list), vec![("Lid".to_owned(), Some(HASH))]);
    // A rename keeps it (each key is its own register).
    list.rename(lid, "Lid 2").unwrap();
    assert_eq!(thumbs(&list), vec![("Lid 2".to_owned(), Some(HASH))]);
}

#[test]
fn an_all_zero_hash_is_a_hash_like_any_other() {
    let list = WorkspaceList::new(1);
    let lid = list
        .create_document(None, "Lid", [0xd1; 16], created(1, 1))
        .unwrap();
    list.set_document_saved(lid, summary(10), Some([0; 16]))
        .unwrap();
    assert_eq!(thumbs(&list), vec![("Lid".to_owned(), Some([0; 16]))]);
}

/// The golden `list_v1_thumb.loro` (regenerate with `UPDATE_C2_FIXTURES=1`): format 1 with a
/// `thumb` register beside the summary, which reads as before; a list of c1 reads with none.
#[test]
fn golden_list_v1_thumb() {
    let path = fixture("list_v1_thumb.loro");
    if std::env::var_os("UPDATE_C2_FIXTURES").is_some() {
        let list = WorkspaceList::new(1);
        let lid = list
            .create_document(None, "Lid", [0xd1; 16], created(2, 2))
            .unwrap();
        list.create_document(None, "Plain", [0xd3; 16], created(3, 3))
            .unwrap();
        list.set_document_saved(lid, summary(1_765_000_000_000), Some(HASH))
            .unwrap();
        std::fs::write(&path, list.snapshot().unwrap()).unwrap();
    }
    assert_eq!(WORKSPACE_LIST_FORMAT_VERSION, 1);
    let list = WorkspaceList::from_snapshot(5, &std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        thumbs(&list),
        vec![("Lid".to_owned(), Some(HASH)), ("Plain".to_owned(), None)]
    );
    let lid = list
        .entries()
        .into_iter()
        .find(|e| e.path == ["Lid"])
        .unwrap();
    assert_eq!(lid.summary, Some(summary(1_765_000_000_000)));
    // A list written before c2 reads with no thumb.
    let old = WorkspaceList::from_snapshot(
        5,
        &std::fs::read(fixture("list_v1_summaries.loro")).unwrap(),
    )
    .unwrap();
    assert!(old.entries().iter().all(|e| e.thumb.is_none()));
}
