//! The links file's text (plan task B2.3): the golden file, the round trip, what the reader refuses.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_account_core::AccountId;
use curvyo_account_core::links_file::{
    LINKS_FORMAT, Link, LinkKind, LinksFileError, RoomRef, decode, encode,
};

const TWO: &str = include_str!("fixtures/links_v1_two.json");
const MARC: &str = "00112233445566778899aabbccddeeff";

fn link(room: &str, kind: LinkKind) -> Link {
    Link {
        room: RoomRef::parse(room).unwrap(),
        account: AccountId::parse(MARC).unwrap(),
        kind,
    }
}

#[test]
fn two_links_are_the_golden_file_sorted_by_room() {
    assert_eq!(LINKS_FORMAT, 1);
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
    assert_eq!(
        decode(&with("\"format\": 1", "\"format\": 2")),
        Err(LinksFileError::Format(2))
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
