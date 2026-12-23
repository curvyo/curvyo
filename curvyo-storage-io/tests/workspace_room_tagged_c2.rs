//! The marker's `room-tagged` file (`specs/yccg-cloud` c2, architect review 1 should 7): absent
//! means unknown, marking twice does no harm, nothing but the marker folder holds it, and the end
//! of a share forgets it.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use curvyo_storage_io::{
    MARKER_DIR, MARKER_TAGGED_FILE, MarkerShare, mark_room_tagged, open_workspace,
    read_room_tagged, remove_marker_share, write_marker_share,
};

fn workspace() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    open_workspace(dir.path(), [7; 16]).unwrap();
    dir
}

#[test]
fn absent_is_unknown_and_marking_twice_keeps_one_empty_file() {
    let dir = workspace();
    assert!(!read_room_tagged(dir.path()));
    mark_room_tagged(dir.path()).unwrap();
    mark_room_tagged(dir.path()).unwrap();
    assert!(read_room_tagged(dir.path()));
    let file = dir.path().join(MARKER_DIR).join(MARKER_TAGGED_FILE);
    assert_eq!(fs::read(file).unwrap(), b"");
    let mut names: Vec<String> = fs::read_dir(dir.path().join(MARKER_DIR))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert!(names.contains(&MARKER_TAGGED_FILE.to_owned()));
    assert!(
        !names.iter().any(|n| n.contains(".tmp")),
        "no temp file left: {names:?}"
    );
}

#[test]
fn a_folder_without_a_marker_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    assert!(mark_room_tagged(dir.path()).is_err());
    assert!(!read_room_tagged(dir.path()));
}

#[test]
fn the_end_of_a_share_forgets_it() {
    let dir = workspace();
    write_marker_share(
        dir.path(),
        &MarkerShare {
            share_json: b"{\"format_version\":1}".to_vec(),
            keyring_log: vec![1],
            list: vec![2],
        },
    )
    .unwrap();
    mark_room_tagged(dir.path()).unwrap();
    remove_marker_share(dir.path()).unwrap();
    assert!(!read_room_tagged(dir.path()));
}
