//! Criteria 35 to 49 of `specs/0170-qr-studio` beyond the golden vectors: the checksum functions with
//! their published example numbers and one-digit-changed negatives (criterion 48), the EPC limits
//! counted in characters and in bytes, the calendar's deterministic UID and its offsets, and the
//! JSON compactor. The published numbers are from the standards' examples as known (the EPC text was
//! fetched; the BIP, IBAN and GS1 examples are from memory and are confirmed by their checksums).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_codes_core::content::{
    Calendar, CalendarZone, Content, Crypto, EPC_MAX_BYTES, Payment, Remittance, build,
    compact_json, gtin_check_holds, iban_checksum_holds, json_error, unfold,
};
use proptest::prelude::*;

const IBANS: [&str; 7] = [
    "DE89370400440532013000",
    "GB82WEST12345698765432",
    "FR1420041010050500013M02606",
    "NL91ABNA0417164300",
    "AT611904300234573201",
    "CH9300762011623852957",
    "BE72000000001616",
];

/// `text` with the character at `at` replaced by the next one of the same kind.
fn bumped(text: &str, at: usize) -> String {
    text.chars()
        .enumerate()
        .map(|(i, c)| match (i == at, c) {
            (true, '9') => '0',
            (true, c) if c.is_ascii_digit() => char::from(c as u8 + 1),
            (true, 'Z') => 'A',
            (true, c) if c.is_ascii_uppercase() => char::from(c as u8 + 1),
            (_, c) => c,
        })
        .collect()
}

#[test]
fn published_ibans_pass_and_every_one_character_change_fails() {
    for iban in IBANS {
        assert!(iban_checksum_holds(iban), "{iban}");
        for at in 0..iban.len() {
            assert!(!iban_checksum_holds(&bumped(iban, at)), "{iban} at {at}");
        }
    }
    // A swapped pair of different neighbours.
    assert!(!iban_checksum_holds(
        "DE89370400440532013000".replace("0532", "5032").as_str()
    ));
}

#[test]
fn published_gtins_pass_and_every_one_digit_change_fails() {
    for gtin in [
        "4006381333931",
        "036000291452",
        "96385074",
        "04006381333931",
        "10614141000415",
    ] {
        assert!(gtin_check_holds(gtin), "{gtin}");
        for at in 0..gtin.len() {
            assert!(!gtin_check_holds(&bumped(gtin, at)), "{gtin} at {at}");
        }
    }
}

fn link(address: &str) -> Result<String, Vec<&'static str>> {
    build(&Content::Crypto(Crypto {
        address: address.to_owned(),
        amount: String::new(),
        label: String::new(),
        message: String::new(),
    }))
    .map(|payload| payload.text)
    .map_err(|problems| problems.iter().map(|p| p.id).collect())
}

#[test]
fn published_bitcoin_addresses_pass_and_every_one_character_change_fails() {
    for address in [
        "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2",
        "3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy",
        "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa",
        "BC1QW508D6QEJXTDG4Y5R3ZARVARY0C5XW7KV8F3T4",
        "bc1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3qccfmv3",
        "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqzk5jj0",
        "BC1SW50QGDZ25J",
        "bc1zw508d6qejxtdg4y5r3zarvaryvaxxpcs",
    ] {
        assert!(link(address).is_ok(), "{address}");
        // The prefix is the scheme and the version, not a checksum character.
        for at in 3..address.chars().count() {
            let changed: String = address
                .chars()
                .enumerate()
                .map(|(i, c)| {
                    if i != at {
                        c
                    } else if c.is_ascii_digit() {
                        if c == '2' { '3' } else { '2' }
                    } else if c.eq_ignore_ascii_case(&'q') {
                        if c.is_ascii_uppercase() { 'P' } else { 'p' }
                    } else if c.is_ascii_uppercase() {
                        'Q'
                    } else {
                        'q'
                    }
                })
                .collect();
            assert!(link(&changed).is_err(), "{changed}");
        }
    }
}

#[test]
fn testnet_and_regtest_addresses_are_refused_by_name() {
    for address in [
        "tb1qw508d6qejxtdg4y5r3zarvary0c5xw7kxpjzsx",
        "bcrt1qw508d6qejxtdg4y5r3zarvary0c5xw7kygt080",
        "mipcBbFg9gMiCh81Kj8tqqdgoZub1ZJRfn",
        "2MzQwSSnBHWHqSAqtTVQ6v47XtaisrJa1Vc",
    ] {
        assert_eq!(link(address).unwrap_err(), ["crypto_testnet"], "{address}");
    }
}

fn payment(name: &str, remit: &str, info: &str) -> Payment {
    let mut transfer = Payment::empty();
    name.clone_into(&mut transfer.name);
    "DE89370400440532013000".clone_into(&mut transfer.iban);
    transfer.remittance = Remittance::Message;
    remit.clone_into(&mut transfer.remit);
    info.clone_into(&mut transfer.info);
    transfer
}

#[test]
fn a_payload_of_331_bytes_builds_and_one_more_is_refused_while_limits_count_characters() {
    // 70 characters of name, 140 of message and 70 of information are 323 bytes; each two-byte
    // character in the name adds one.
    let at = |umlauts: usize| {
        let name = format!("{}{}", "\u{e4}".repeat(umlauts), "a".repeat(70 - umlauts));
        payment(&name, &"m".repeat(140), &"i".repeat(70))
    };
    let fits = build(&Content::Payment(Box::new(at(8)))).unwrap();
    assert_eq!(fits.text.len(), EPC_MAX_BYTES);
    let over = build(&Content::Payment(Box::new(at(9)))).unwrap_err();
    assert_eq!(over.len(), 1);
    assert_eq!(
        (over[0].key, over[0].id, over[0].limit),
        ("content", "payment_too_long", Some(331))
    );
    // 71 characters are over the name's limit whatever their bytes.
    let long = build(&Content::Payment(Box::new(payment(
        &"a".repeat(71),
        "",
        "",
    ))))
    .unwrap_err();
    assert_eq!(long[0].id, "payment_name_long");
}

#[test]
fn a_line_break_in_a_one_line_field_is_refused() {
    let broken = build(&Content::Payment(Box::new(payment("A\nB", "", "")))).unwrap_err();
    assert_eq!(broken[0].id, "payment_line_break");
}

fn event() -> Calendar {
    let mut event = Calendar::empty();
    "Open day".clone_into(&mut event.title);
    "2026-09-12".clone_into(&mut event.start_date);
    "10:00".clone_into(&mut event.start_time);
    event.zone = CalendarZone::Utc;
    event
}

fn text(event: &Calendar) -> String {
    build(&Content::Calendar(Box::new(event.clone())))
        .unwrap()
        .text
}

#[test]
fn same_fields_give_the_same_payload_and_a_changed_field_changes_the_uid() {
    let uid = |event: &Calendar| {
        text(event)
            .lines()
            .find(|line| line.starts_with("UID:"))
            .unwrap()
            .to_owned()
    };
    assert_eq!(text(&event()), text(&event()));
    let mut moved = event();
    "11:00".clone_into(&mut moved.start_time);
    let mut renamed = event();
    "Open days".clone_into(&mut renamed.title);
    assert_ne!(uid(&event()), uid(&moved));
    assert_ne!(uid(&event()), uid(&renamed));
    assert!(uid(&event()).ends_with("@curvyo.invalid"));
    // Fields that are not in the event (shell state, the typed forms) do not change it.
    let mut typed = event();
    "12.09.2026".clone_into(&mut typed.start_date);
    "10am".clone_into(&mut typed.start_time);
    "Europe/Berlin".clone_into(&mut typed.zone_name);
    assert_eq!(text(&event()), text(&typed));
}

#[test]
fn the_stored_offset_converts_a_named_zone_and_the_payload_never_depends_on_the_machine() {
    let mut berlin = event();
    berlin.zone = CalendarZone::Local;
    "+02:00".clone_into(&mut berlin.start_offset);
    let payload = text(&berlin);
    assert!(payload.contains("DTSTART:20260912T080000Z\r\n"));
    assert!(payload.contains("DTSTAMP:20260912T080000Z\r\n"));
    // Winter time on the same wall clock reads an hour later in UTC.
    "+01:00".clone_into(&mut berlin.start_offset);
    assert!(text(&berlin).contains("DTSTART:20260912T090000Z\r\n"));
}

#[test]
fn the_payload_unfolds_to_lines_that_all_fit_75_octets_when_folded() {
    let mut long = event();
    long.description = "\u{4f60}\u{597d}".repeat(60);
    let payload = text(&long);
    assert!(payload.split("\r\n").all(|line| line.len() <= 75));
    assert!(unfold(&payload).contains(&format!("DESCRIPTION:{}", "\u{4f60}\u{597d}".repeat(60))));
    assert!(payload.ends_with("END:VCALENDAR\r\n"));
}

#[test]
fn compact_strips_white_space_outside_strings_and_nothing_else() {
    let typed = "{ \"b\" : [ 1.50 , 1e3, \"a  b\\\" c\" ],\n  \"a\": { } }";
    let compacted = compact_json(typed).unwrap();
    assert_eq!(compacted, "{\"b\":[1.50,1e3,\"a  b\\\" c\"],\"a\":{}}");
    assert_eq!(compact_json("not json"), None);
    assert_eq!(compact_json("{\"a\": }"), None);
}

#[test]
fn a_json_error_names_line_and_column() {
    assert_eq!(json_error("{\n  \"a\": 1,\n  b: 2\n}"), Some((3, 3)));
    assert_eq!(json_error("[1, 2]"), None);
}

proptest! {
    #[test]
    fn compact_is_idempotent_parses_and_keeps_every_string(
        keys in proptest::collection::vec("[a-z ]{0,6}", 0..5),
        gap in "[ \\t\\n]{0,3}",
    ) {
        let members: Vec<String> = keys
            .iter()
            .enumerate()
            .map(|(at, key)| format!("{gap}\"{key}{at}\"{gap}:{gap}\"{key} x\"{gap}"))
            .collect();
        let typed = format!("{{{}}}", members.join(","));
        let once = compact_json(&typed).unwrap();
        prop_assert_eq!(compact_json(&once).unwrap(), once.clone());
        prop_assert!(json_error(&once).is_none());
        for (at, key) in keys.iter().enumerate() {
            let needle = format!("\"{key}{at}\":\"{key} x\"");
            prop_assert!(once.contains(&needle), "{} lacks {}", once, needle);
        }
    }

    #[test]
    fn every_one_digit_change_of_a_generated_gtin_fails(body in "[0-9]{7,13}", at in 0usize..14) {
        let digits: Vec<u32> = body.chars().filter_map(|c| c.to_digit(10)).collect();
        let sum: u32 = digits.iter().rev().enumerate().map(|(i, d)| d * if i % 2 == 0 { 3 } else { 1 }).sum();
        let gtin = format!("{body}{}", (10 - sum % 10) % 10);
        prop_assert!(gtin_check_holds(&gtin));
        let at = at % gtin.len();
        prop_assert!(!gtin_check_holds(&bumped(&gtin, at)));
    }
}
