//! The time and id types: days, texts, tokens and the refusal reference (plan task B1.1).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_account_core::{
    AccountId, Day, ProviderId, REFERENCE_ALPHABET, Reference, Seconds, Secret, TokenHash, UnixTime,
};

#[test]
fn a_day_is_a_civil_utc_date_and_round_trips() {
    assert_eq!(UnixTime(0).day().to_string(), "1970-01-01");
    assert_eq!(UnixTime(1_797_235_200).day().to_string(), "2026-12-14");
    assert_eq!(UnixTime(1_709_251_199).day().to_string(), "2024-02-29");
    assert_eq!(UnixTime(951_782_400).day().to_string(), "2000-02-29");
    for text in ["1970-01-01", "2000-02-29", "2026-12-14", "2100-03-01"] {
        assert_eq!(Day::parse(text).unwrap().to_string(), text);
    }
    assert_eq!(
        Day::parse("2026-12-14"),
        Some(UnixTime(1_797_235_200).day())
    );
}

#[test]
fn text_that_is_not_a_real_date_is_not_a_day() {
    for bad in [
        "",
        "2026-12-1",
        "2026-1-14",
        "2026/12/14",
        "2026-13-01",
        "2026-00-10",
        "2026-02-30",
        "2100-02-29",
        "1969-12-31",
        "2026-12-14 ",
        "+026-12-14",
        "2026-12-1x",
    ] {
        assert_eq!(Day::parse(bad), None, "{bad:?}");
    }
}

#[test]
fn a_time_is_the_audit_text_and_arithmetic_saturates() {
    assert_eq!(UnixTime(1_797_235_200).utc_text(), "2026-12-14T08:00:00Z");
    assert_eq!(UnixTime(1_797_238_925).utc_text(), "2026-12-14T09:02:05Z");
    assert_eq!(UnixTime(5).since(UnixTime(9)), Seconds(0));
    assert_eq!(UnixTime(u64::MAX).plus(Seconds(1)), UnixTime(u64::MAX));
    assert_eq!(UnixTime(7_199).floor(Seconds(3_600)), UnixTime(3_600));
    assert_eq!(UnixTime(7).floor(Seconds(0)), UnixTime(7));
}

#[test]
fn an_account_id_is_32_lower_case_hex_digits() {
    let id = AccountId::parse("00112233445566778899aabbccddeeff").unwrap();
    assert_eq!(id.0[1], 0x11);
    assert_eq!(id.to_string(), "00112233445566778899aabbccddeeff");
    for bad in [
        "",
        "00112233445566778899AABBCCDDEEFF",
        "00112233445566778899aabbccddee",
        "00112233445566778899aabbccddeegg",
    ] {
        assert_eq!(AccountId::parse(bad), None, "{bad:?}");
    }
}

/// The cookie is base64url without padding, 43 characters; only the canonical text is a token.
#[test]
fn a_secret_is_43_characters_of_base64url_and_stores_only_its_hash() {
    let secret = Secret(std::array::from_fn(|i| u8::try_from(i).unwrap()));
    let text = secret.to_text();
    assert_eq!(text, "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8");
    assert_eq!(Secret::from_text(&text), Some(secret.clone()));
    assert!(secret.matches_text(&text));
    assert!(!secret.matches_text("AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh9"));
    for bad in [
        "",
        "AAEC",
        &format!("{text}="),
        &text.replace('A', "+"),
        &text[..42],
    ] {
        assert_eq!(Secret::from_text(bad), None, "{bad:?}");
    }
    // The last character carries only 2 bits; another character with the same bits is no token.
    let loose = format!("{}9", &text[..42]);
    assert_eq!(Secret::from_text(&loose), None);
    let hash = secret.hash();
    assert_eq!(
        hash.to_string(),
        "630dcd2966c4336691125448bbb25b4ff412a49c732db2c8abc1b8581bd710dd"
    );
    assert_eq!(TokenHash::parse(&hash.to_string()), Some(hash));
    assert_eq!(format!("{secret:?}"), "[secret]", "a secret never prints");
}

#[test]
fn a_provider_id_is_1_to_32_of_a_z_0_9_and_dash() {
    for ok in ["keycloak", "a", "my-idp-2", &"a".repeat(32)] {
        assert_eq!(ProviderId::new(ok).unwrap().as_str(), ok);
    }
    for bad in [
        "",
        "Keycloak",
        "key_cloak",
        "key cloak",
        "é",
        &"a".repeat(33),
    ] {
        assert_eq!(ProviderId::new(bad), None, "{bad:?}");
    }
}

/// 20 bits of 3 random bytes in four 5-bit groups of the 32-letter alphabet.
#[test]
fn a_reference_is_four_letters_from_the_top_20_bits() {
    assert_eq!(REFERENCE_ALPHABET.len(), 32);
    assert_eq!(Reference::from_entropy([0, 0, 0]).to_string(), "0000");
    assert_eq!(
        Reference::from_entropy([0xff, 0xff, 0xff]).to_string(),
        "ZZZZ"
    );
    // 0b00000_00001_00010_00011 then 4 ignored bits.
    assert_eq!(
        Reference::from_entropy([0x00, 0x44, 0x3f]).to_string(),
        "0123"
    );
    // The low 4 bits of the third byte are not used.
    assert_eq!(
        Reference::from_entropy([0x12, 0x34, 0x50]),
        Reference::from_entropy([0x12, 0x34, 0x5f])
    );
    for letter in ["I", "L", "O", "U"] {
        assert!(
            !REFERENCE_ALPHABET.contains(&letter.as_bytes()[0]),
            "{letter}"
        );
    }
}

#[test]
fn a_reference_is_read_in_either_case() {
    let reference = Reference::from_entropy([0xab, 0xcd, 0xef]);
    let text = reference.to_string();
    assert_eq!(Reference::parse(&text), Some(reference));
    assert_eq!(
        Reference::parse(&text.to_ascii_lowercase()),
        Some(reference)
    );
    for bad in ["", "K7Q", "K7QDX", "K7QI", "K7Q-"] {
        assert_eq!(Reference::parse(bad), None, "{bad:?}");
    }
}
