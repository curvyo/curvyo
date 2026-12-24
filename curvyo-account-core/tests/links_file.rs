//! The links file's text (plan task B2.3): the golden file, the round trip, what the reader refuses.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_account_core::AccountId;
use curvyo_account_core::links_file::{
    BackupLink, BackupRef, LINKS_FORMAT, Link, LinkKind, LinksFile, LinksFileError, RoomRef,
    decode, decode_file, encode, encode_file,
};

const TWO: &str = include_str!("fixtures/links_v1_two.json");
const MARC: &str = "00112233445566778899aabbccddeeff";

fn link(room: &str, kind: LinkKind) -> Link {
    Link {
        room: RoomRef::parse(room).unwrap(),
        account: AccountId::parse(MARC).unwrap(),
        kind,
        old: false,
    }
}

#[test]
fn two_links_are_the_golden_file_sorted_by_room() {
    assert_eq!(LINKS_FORMAT, 2);
    let links = decode(TWO).unwrap();
    assert_eq!(links.len(), 2);
    assert_eq!(links[0].kind, LinkKind::Group);
    assert_eq!(encode(&links), TWO);
    let backwards = [
        link("a0a1a2a3a4a5a6a7a8a9aaabacadaeaf", LinkKind::Room),
        link("0102030405060708090a0b0c0d0e0f10", LinkKind::Group),
    ];
    assert_eq!(encode(&backwards), TWO, "written sorted by room");
    assert_eq!(encode(&[]), "{\n  \"format\": 1,\n  \"links\": []\n}\n");
    assert_eq!(decode(&encode(&[])).unwrap(), Vec::new());
}

fn with(replaced: &str, by: &str) -> String {
    assert!(TWO.contains(replaced), "{replaced}");
    TWO.replacen(replaced, by, 1)
}

#[test]
fn what_is_not_a_links_file_is_refused() {
    for text in [
        String::new(),
        "{".to_owned(),
        with("\"kind\": \"group\"", "\"kind\": \"both\""),
        with("\"kind\": \"group\"", "\"kind\": \"group\", \"x\": 1"),
        with("0102030405060708090a0b0c0d0e0f10", "0102"),
        with(
            "0102030405060708090a0b0c0d0e0f10",
            "0102030405060708090A0B0C0D0E0F10",
        ),
        with(MARC, "zz"),
        with("\"links\": [", "\"extra\": 1, \"links\": ["),
        // The same room twice.
        with(
            "a0a1a2a3a4a5a6a7a8a9aaabacadaeaf",
            "0102030405060708090a0b0c0d0e0f10",
        ),
        // Two group rooms of one account.
        with("\"kind\": \"room\"", "\"kind\": \"group\""),
    ] {
        assert!(
            matches!(decode(&text), Err(LinksFileError::Damaged(_))),
            "{text}"
        );
    }
    // Format 2 reads the same links; `machine` is a word of format 2 only.
    assert_eq!(
        decode(&with("\"format\": 1", "\"format\": 2")).unwrap(),
        decode(TWO).unwrap()
    );
    assert!(matches!(
        decode(&with("\"kind\": \"room\"", "\"kind\": \"machine\"")),
        Err(LinksFileError::Damaged(_))
    ));
    for newer in [0, 3] {
        assert_eq!(
            decode(&with("\"format\": 1", &format!("\"format\": {newer}"))),
            Err(LinksFileError::Format(newer))
        );
    }
}

const MACHINE: &str = include_str!("fixtures/links_v2_machine.json");

/// yccg-cloud adrs.md §d.2.1 (criterion 86): a machine link is written as format 2, the golden
/// file reads back to the same bytes, and the file goes back to format 1 once no machine link is
/// left.
#[test]
fn a_machine_link_is_written_as_format_2_and_only_then() {
    let links = decode(MACHINE).unwrap();
    assert_eq!(links[1].kind, LinkKind::Machine);
    assert_eq!(LinkKind::Machine.word(), "machine");
    assert_eq!(encode(&links), MACHINE);
    let without: Vec<Link> = links
        .iter()
        .copied()
        .filter(|l| l.kind != LinkKind::Machine)
        .collect();
    assert!(encode(&without).starts_with("{\n  \"format\": 1,\n"));
    assert_eq!(
        LinksFileError::Format(3).to_string(),
        "the links file has format 3, this build reads 1 and 2"
    );
}

#[test]
fn two_group_rooms_of_different_accounts_are_fine() {
    let text = with(
        "\"account\": \"00112233445566778899aabbccddeeff\", \"kind\": \"room\"",
        "\"account\": \"ffeeddccbbaa99887766554433221100\", \"kind\": \"group\"",
    );
    assert_eq!(decode(&text).unwrap().len(), 2);
}

const BACKUPS: &str = include_str!("fixtures/links_v1_backups.json");

#[test]
fn backup_links_are_the_golden_file_sorted_by_record_and_a_file_without_them_is_unchanged() {
    let file = decode_file(BACKUPS).unwrap();
    assert_eq!(file.rooms.len(), 1);
    assert_eq!(file.backups.len(), 2);
    assert_eq!(encode_file(&file), BACKUPS);
    let backwards = LinksFile {
        rooms: file.rooms.clone(),
        backups: vec![file.backups[1], file.backups[0]],
    };
    assert_eq!(encode_file(&backwards), BACKUPS, "written sorted by record");
    assert_eq!(decode(BACKUPS).unwrap(), file.rooms, "rooms read as before");
    // No backups: no key, so the older golden file keeps its bytes.
    let two = decode_file(TWO).unwrap();
    assert_eq!(two.backups, []);
    assert_eq!(encode_file(&two), TWO);
}

#[test]
fn a_damaged_backup_entry_is_refused() {
    let one = BackupLink {
        backup: BackupRef([1; 16]),
        account: AccountId::parse(MARC).unwrap(),
        old: false,
    };
    let text = encode_file(&LinksFile {
        rooms: Vec::new(),
        backups: vec![one],
    });
    assert_eq!(decode_file(&text).unwrap().backups, [one]);
    let twice = text.replace(
        "    { \"backup\": \"01010101010101010101010101010101\"",
        "    { \"backup\": \"01010101010101010101010101010101\", \"account\": \"00112233445566778899aabbccddeeff\" },\n    { \"backup\": \"01010101010101010101010101010101\"",
    );
    for bad in [
        twice,
        text.replace("01010101010101010101010101010101", "0101"),
        text.replace(MARC, "zz"),
        text.replace("\"backup\":", "\"x\": 1, \"backup\":"),
    ] {
        assert!(
            matches!(decode_file(&bad), Err(LinksFileError::Damaged(_))),
            "{bad}"
        );
    }
}

const OLD_SPACE: &str = include_str!("fixtures/links_v1_old_space.json");

/// Criteria 32d and 38 (b4b): a link of the old cloud space carries `"old": true` after its other
/// keys, written only when true; any number of old groups beside one current group.
#[test]
fn old_links_are_the_golden_file_and_the_older_files_keep_their_bytes() {
    let file = decode_file(OLD_SPACE).unwrap();
    let old: Vec<bool> = file.rooms.iter().map(|l| l.old).collect();
    assert_eq!(old, [true, true, false, false]);
    assert_eq!(file.rooms[0].kind, LinkKind::Group);
    assert_eq!(file.rooms[2].kind, LinkKind::Group);
    let old: Vec<bool> = file.backups.iter().map(|l| l.old).collect();
    assert_eq!(old, [true, false]);
    assert_eq!(encode_file(&file), OLD_SPACE);
    for older in [TWO, BACKUPS] {
        let file = decode_file(older).unwrap();
        assert!(file.rooms.iter().all(|l| !l.old));
        assert!(file.backups.iter().all(|l| !l.old));
        assert_eq!(
            encode_file(&file),
            older,
            "no `old` key without an old link"
        );
    }
}

#[test]
fn two_old_groups_of_one_account_are_fine_but_two_current_ones_are_not() {
    let second_old = OLD_SPACE.replacen(
        "\"kind\": \"room\", \"old\": true",
        "\"kind\": \"group\", \"old\": true",
        1,
    );
    assert_ne!(second_old, OLD_SPACE);
    let file = decode_file(&second_old).unwrap();
    assert_eq!(
        file.rooms
            .iter()
            .filter(|l| l.kind == LinkKind::Group && l.old)
            .count(),
        2
    );
    let two_current = OLD_SPACE.replacen(
        "\"1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b\", \"account\": \"00112233445566778899aabbccddeeff\", \"kind\": \"room\"",
        "\"1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b\", \"account\": \"00112233445566778899aabbccddeeff\", \"kind\": \"group\"",
        1,
    );
    assert_ne!(two_current, OLD_SPACE);
    assert!(matches!(
        decode_file(&two_current),
        Err(LinksFileError::Damaged(_))
    ));
}

#[test]
fn old_false_null_and_an_old_that_is_not_a_flag_are_damaged() {
    for (from, to) in [
        (
            "\"kind\": \"group\", \"old\": true",
            "\"kind\": \"group\", \"old\": null",
        ),
        (
            "\"00112233445566778899aabbccddeeff\", \"old\": true }",
            "\"00112233445566778899aabbccddeeff\", \"old\": null }",
        ),
        (
            "\"kind\": \"group\", \"old\": true",
            "\"kind\": \"group\", \"old\": false",
        ),
        (
            "\"kind\": \"group\", \"old\": true",
            "\"kind\": \"group\", \"old\": 1",
        ),
        (
            "\"00112233445566778899aabbccddeeff\", \"old\": true }",
            "\"00112233445566778899aabbccddeeff\", \"old\": false }",
        ),
    ] {
        let text = OLD_SPACE.replacen(from, to, 1);
        assert_ne!(text, OLD_SPACE, "{from}");
        assert!(
            matches!(decode_file(&text), Err(LinksFileError::Damaged(_))),
            "{text}"
        );
    }
}
