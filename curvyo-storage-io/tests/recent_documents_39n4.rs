//! The recent documents list (`specs/39n4-recent-documents` criteria 2 to 8, 11): text, order,
//! dedupe by canonical path, cap, remove, clear and the missing flag, on real files.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::Path;

use curvyo_storage_io::{MAX_RECENT_DOCUMENTS, RecentDocuments, RecentDocumentsError};

fn fixture(name: &str) -> String {
    fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name),
    )
    .unwrap()
}

#[test]
fn the_golden_reads_and_writes_back() {
    let text = fixture("recent-documents_v1.toml");
    let list = RecentDocuments::parse(&text).unwrap();
    assert_eq!(
        list.path(0),
        Some(Path::new("/home/maker/Box job/lid.curvyo"))
    );
    assert_eq!(list.path(1), Some(Path::new("/home/maker/Sign.curvyo")));
    assert_eq!(list.to_text(), text);
}

#[test]
fn a_newer_file_is_refused_and_junk_is_damaged() {
    assert_eq!(
        RecentDocuments::parse("format = 2\npaths = []\n"),
        Err(RecentDocumentsError::Newer)
    );
    assert_eq!(
        RecentDocuments::parse("not toml ="),
        Err(RecentDocumentsError::Damaged)
    );
}

#[test]
fn the_latest_is_first_without_duplicates_and_ten_are_kept() {
    let mut list = RecentDocuments::default();
    for n in 0..12 {
        list.opened(Path::new(&format!("/d/{n}.curvyo")));
    }
    list.opened(Path::new("/d/5.curvyo"));
    let rows = list.rows();
    assert_eq!(rows.len(), MAX_RECENT_DOCUMENTS);
    assert_eq!(rows[0].path, Path::new("/d/5.curvyo"));
    assert_eq!(rows[1].path, Path::new("/d/11.curvyo"));
    assert_eq!(
        rows.iter()
            .filter(|r| r.path == Path::new("/d/5.curvyo"))
            .count(),
        1
    );
    assert!(rows.iter().all(|r| r.path != Path::new("/d/0.curvyo")));
}

#[test]
fn two_spellings_of_one_file_are_one_entry() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("sub")).unwrap();
    let file = dir.path().join("a.curvyo");
    fs::write(&file, b"x").unwrap();
    let mut list = RecentDocuments::default();
    list.opened(&file);
    list.opened(&dir.path().join("sub").join("..").join("a.curvyo"));
    assert_eq!(list.rows().len(), 1);
}

#[test]
fn rows_name_file_and_folder_and_say_which_files_exist() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("lid.curvyo");
    fs::write(&file, b"x").unwrap();
    let mut list = RecentDocuments::default();
    list.opened(Path::new("/no/such/Sign.curvyo"));
    list.opened(&file);
    let rows = list.rows();
    assert_eq!(rows[0].name, "lid.curvyo");
    assert_eq!(rows[0].folder, dir.path().canonicalize().unwrap());
    assert!(rows[0].found);
    assert_eq!(rows[1].name, "Sign.curvyo");
    assert_eq!(rows[1].folder, Path::new("/no/such"));
    assert!(!rows[1].found, "a folder is not a document");
}

#[test]
fn remove_and_clear_touch_no_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("lid.curvyo");
    fs::write(&file, b"x").unwrap();
    let mut list = RecentDocuments::default();
    list.opened(&file);
    list.opened(Path::new("/d/b.curvyo"));
    list.remove(9);
    assert_eq!(list.rows().len(), 2);
    list.remove(1);
    assert_eq!(list.rows().len(), 1);
    list.clear();
    assert_eq!(list.rows(), Vec::new());
    assert!(file.exists());
}
