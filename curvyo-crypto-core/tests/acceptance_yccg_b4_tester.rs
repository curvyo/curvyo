//! Acceptance tests of the yccg epic's sub-slice b4a, the pure points of the recovery code
//! (`specs/yccg-cloud/specification.md` criterion 31 a and d (ii): the code's text and its
//! grouping, the typed reading, the derived keys, a record that opens only with its own code).
//! Written from the specification and `docs/security/cloud-cryptography-and-data.md` P1 and E6,
//! before the implementation was read (`docs/playbooks/tester.md`).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_crypto_core::{DocumentId, RecoveryCode};

fn code(n: u8) -> RecoveryCode {
    let mut entropy = [n; 16];
    entropy[0] = n.wrapping_mul(29).wrapping_add(5);
    entropy[9] = n.wrapping_mul(7).wrapping_add(11);
    RecoveryCode::from_entropy(entropy)
}

const CROCKFORD: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// 31 a: the code is 26 characters of the Crockford alphabet, shown in groups of 5, 5, 5, 5 and 6
/// joined by `-`; its first symbol is `0` to `7` (the 128 bits, big endian in 5-bit symbols).
#[test]
fn c31a_the_code_is_26_symbols_in_groups_of_5_5_5_5_6() {
    for n in 1..=200_u8 {
        let c = code(n);
        let text = c.text().to_string();
        assert_eq!(text.chars().count(), 26);
        assert!(text.chars().all(|ch| CROCKFORD.contains(ch)), "{text}");
        assert!(
            text.as_bytes()[0] <= b'7',
            "the first symbol carries 3 bits or fewer: {text}"
        );
        let grouped = c.grouped().to_string();
        let parts: Vec<&str> = grouped.split('-').collect();
        let lengths: Vec<usize> = parts.iter().map(|p| p.len()).collect();
        assert_eq!(lengths, vec![5, 5, 5, 5, 6], "{grouped}");
        let plain: String = grouped.chars().filter(|ch| *ch != '-').collect();
        assert_eq!(plain, text);
    }
}

/// 31 a: the typed code reads back to the same bytes with the separators, the case, and the
/// look-alike symbols of the alphabet (`O` as `0`, `I` and `L` as `1`); white space and `.`/`_`
/// are dropped anywhere.
#[test]
fn c31a_typing_the_code_reads_it_back_with_separators_case_and_lookalikes() {
    let c = code(42);
    let grouped = c.grouped().to_string();
    let back = RecoveryCode::parse(&grouped).unwrap();
    assert_eq!(back.bytes(), c.bytes());

    let lower = grouped.to_lowercase();
    assert_eq!(RecoveryCode::parse(&lower).unwrap().bytes(), c.bytes());

    let spaced = format!("  {}\n", grouped.replace('-', " . "));
    assert_eq!(RecoveryCode::parse(&spaced).unwrap().bytes(), c.bytes());

    let typed = grouped.replace('0', "O").replace('1', "l");
    assert_eq!(RecoveryCode::parse(&typed).unwrap().bytes(), c.bytes());
}

/// 31 a: text that is not a code is refused as one error that never says where: a wrong length,
/// a character outside the alphabet (`U`), a first symbol above `7`, and nothing at all.
#[test]
fn c31a_a_mistyped_code_is_refused_without_a_position() {
    let good = code(7).text().to_string();
    assert!(RecoveryCode::parse(&good[..25]).is_err(), "25 symbols");
    assert!(
        RecoveryCode::parse(&format!("{good}0")).is_err(),
        "27 symbols"
    );
    let with_u = format!("U{}", &good[1..]);
    assert!(
        RecoveryCode::parse(&with_u).is_err(),
        "a U is no symbol of the alphabet"
    );
    assert!(RecoveryCode::parse("").is_err());
    let high = format!("8{}", &good[1..]);
    assert!(
        RecoveryCode::parse(&high).is_err(),
        "a first symbol above 7"
    );
}

/// 31 d (ii) and the record: a code derives its record id, its wrap key and its write key; the
/// same code derives the same ones, another code derives other ones, and the record a code seals
/// opens with that code and with no other.
#[test]
fn c31d_each_code_derives_its_own_record_and_only_its_own_code_opens_it() {
    let a = code(1);
    let b = code(2);
    assert_eq!(a.keys().backup().id(), code(1).keys().backup().id());
    assert_ne!(a.keys().backup().id(), b.keys().backup().id());
    assert_ne!(
        a.keys().identity().to_entropy().as_slice(),
        b.keys().identity().to_entropy().as_slice()
    );
    let record = a
        .keys()
        .seal_record(DocumentId([5; 16]), "https://cloud.test", &[8; 24])
        .unwrap();
    let opened = a.keys().open_record(&record).unwrap();
    assert_eq!(opened.group_room, DocumentId([5; 16]));
    assert_eq!(opened.label, "Recovery code");
    assert!(
        b.keys().open_record(&record).is_err(),
        "another code opened the record"
    );
    // The record is not the code: its bytes carry no identity entropy in the clear.
    let entropy = a.keys().identity().to_entropy();
    assert!(!record.windows(32).any(|w| w == &entropy[..32]));
}
