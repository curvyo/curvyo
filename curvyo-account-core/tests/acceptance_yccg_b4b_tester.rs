//! Acceptance tests of the yccg sub-slice b4b at the file level: criteria 32 d 2 and 38 as the
//! links file holds them. A link of the old cloud space carries `"old": true`; a file without old
//! links keeps its bytes; `"old": false` and `"old": null` are damaged. Written from
//! `specs/yccg-cloud/specification.md` and the golden `tests/fixtures/links_v1_old_space.json`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_account_core::AccountId;
use curvyo_account_core::links_file::{
    BackupLink, BackupRef, Link, LinkKind, LinksFile, RoomRef, decode_file, encode_file,
};

const ACCOUNT: [u8; 16] = [
    0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff,
];

fn fixture() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/links_v1_old_space.json"
    ))
    .unwrap()
}

/// 32 d 2: the golden file with old links reads and writes back to the same bytes.
#[test]
fn c32d_2_the_old_space_file_round_trips_to_its_golden_bytes() {
    let text = fixture();
    let file = decode_file(&text).expect("the golden file is refused");
    assert_eq!(
        encode_file(&file),
        text,
        "the old-space file does not round trip"
    );
    assert_eq!(file.rooms.iter().filter(|l| l.old).count(), 2);
    assert_eq!(file.backups.iter().filter(|b| b.old).count(), 1);
}

/// 32 d 2 and 38: a current link is written without an `old` key, so a file with no old links
/// keeps its bytes (the marker is written only when true).
#[test]
fn c32d_2_a_current_link_is_written_without_an_old_key() {
    let file = LinksFile {
        rooms: vec![Link {
            room: RoomRef([0x1a; 16]),
            account: AccountId(ACCOUNT),
            kind: LinkKind::Group,
            old: false,
        }],
        backups: vec![BackupLink {
            backup: BackupRef([0xc3; 16]),
            account: AccountId(ACCOUNT),
            old: false,
        }],
    };
    let text = encode_file(&file);
    assert!(
        !text.contains("\"old\""),
        "a current link carries an old key:\n{text}"
    );
}

/// 32 d 2 and the damaged-file rule: `"old": false` and `"old": null` are refused, not read as
/// current or as old.
#[test]
fn c32d_2_old_false_and_old_null_are_damaged_files() {
    let base = fixture();
    let false_marker = base.replacen("\"old\": true", "\"old\": false", 1);
    let null_marker = base.replacen("\"old\": true", "\"old\": null", 1);
    assert!(decode_file(&false_marker).is_err(), "old false was read");
    assert!(decode_file(&null_marker).is_err(), "old null was read");
}
